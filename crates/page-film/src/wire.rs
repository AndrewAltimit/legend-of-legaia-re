//! What crosses between the page and the native runtime.
//!
//! A request carries one call or several, each its name's and its body's
//! length as little-endian `u32`s, the name and the body; the reply holds an
//! answer for each, behind its length. A call's body is a little-endian `u32` length, that many bytes of JSON (the
//! argument list, a typed array as `{"o": offset, "l": bytes}`), then the
//! arrays' bytes. An answer is a tag byte and its bytes: `j` JSON, or the
//! element of the typed array wasm-bindgen would have returned (`B` u8, `H`
//! u16, `h` i16, `I` u32, `i` i32, `f` f32).

use anyhow::{Context, Result};
use serde_json::Value;

/// Cut the next `(name, body)` off a request.
pub fn next_call<'a>(rest: &mut &'a [u8]) -> Result<(&'a str, &'a [u8])> {
    let mut cut = |n: usize| {
        let (head, tail) = rest.split_at_checked(n).context("a short request")?;
        *rest = tail;
        anyhow::Ok(head)
    };
    let mut len = || Ok::<_, anyhow::Error>(u32::from_le_bytes(cut(4)?.try_into()?) as usize);
    let (name, body) = (len()?, len()?);
    Ok((std::str::from_utf8(cut(name)?)?, cut(body)?))
}

/// One call's arguments.
pub struct Args<'a> {
    list: Vec<Value>,
    raw: &'a [u8],
}

impl<'a> Args<'a> {
    pub fn parse(body: &'a [u8]) -> Result<Self> {
        let n = body.first_chunk::<4>().context("a short call")?;
        let n = u32::from_le_bytes(*n) as usize;
        let json = body.get(4..4 + n).context("a short call")?;
        Ok(Self {
            list: serde_json::from_slice(json)?,
            raw: &body[4 + n..],
        })
    }

    pub fn take<T: Arg>(&self, i: usize) -> Result<T> {
        T::read(self.list.get(i).unwrap_or(&Value::Null), self.raw)
            .with_context(|| format!("argument {i}: {:?}", self.list.get(i)))
    }
}

pub trait Arg: Sized {
    fn read(v: &Value, raw: &[u8]) -> Option<Self>;
}

/// A JavaScript number as wasm-bindgen hands it to an integer parameter:
/// truncated and wrapped, `undefined` and NaN zero.
fn int(v: &Value) -> Option<i64> {
    match v {
        Value::Null => Some(0),
        Value::Bool(b) => Some(i64::from(*b)),
        _ => v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)),
    }
}

macro_rules! int_args {
    ($($t:ty)*) => {$(
        impl Arg for $t {
            fn read(v: &Value, _: &[u8]) -> Option<Self> {
                int(v).map(|n| n as $t)
            }
        }
    )*};
}
int_args!(u8 i8 u16 i16 u32 i32 usize);

macro_rules! float_args {
    ($($t:ty)*) => {$(
        impl Arg for $t {
            fn read(v: &Value, _: &[u8]) -> Option<Self> {
                // JSON has no NaN: the page's `undefined` and NaN are null.
                Some(v.as_f64().unwrap_or(f64::NAN) as $t)
            }
        }
    )*};
}
float_args!(f32 f64);

impl Arg for bool {
    fn read(v: &Value, _: &[u8]) -> Option<Self> {
        Some(match v {
            Value::Bool(b) => *b,
            Value::Null => false,
            other => other.as_f64()? != 0.0,
        })
    }
}

impl Arg for String {
    fn read(v: &Value, _: &[u8]) -> Option<Self> {
        v.as_str().map(str::to_string)
    }
}

impl<T: Arg> Arg for Option<T> {
    fn read(v: &Value, raw: &[u8]) -> Option<Self> {
        match v {
            Value::Null => Some(None),
            v => T::read(v, raw).map(Some),
        }
    }
}

/// The answer to one call.
pub struct Answer {
    pub tag: u8,
    pub bytes: Vec<u8>,
}

impl Answer {
    pub fn json(v: &Value) -> Self {
        Self {
            tag: b'j',
            bytes: v.to_string().into_bytes(),
        }
    }

    /// The reply to a request of one answer: its tag, then its bytes.
    pub fn framed(mut self) -> Vec<u8> {
        self.bytes.insert(0, self.tag);
        self.bytes
    }
}

pub trait Return {
    fn answer(self) -> Answer;
}

macro_rules! lanes {
    ($($t:ty, $tag:literal;)*) => {$(
        impl Arg for Vec<$t> {
            fn read(v: &Value, raw: &[u8]) -> Option<Self> {
                let at = |k: &str| v.get(k)?.as_u64().map(|n| n as usize);
                let bytes = raw.get(at("o")?..at("o")? + at("l")?)?;
                Some(bytes.as_chunks().0.iter().map(|c| <$t>::from_le_bytes(*c)).collect())
            }
        }
        impl Return for Vec<$t> {
            fn answer(self) -> Answer {
                Answer { tag: $tag, bytes: self.iter().flat_map(|v| v.to_le_bytes()).collect() }
            }
        }
    )*};
}
lanes! { u8, b'B'; u16, b'H'; i16, b'h'; u32, b'I'; i32, b'i'; f32, b'f'; }

macro_rules! json_returns {
    ($($t:ty)*) => {$(
        impl Return for $t {
            fn answer(self) -> Answer {
                Answer::json(&serde_json::json!(self))
            }
        }
    )*};
}
json_returns!(() bool u8 i8 u16 i16 u32 i32 u64 usize f32 f64 String Option<String> Option<i32>);

/// Off wasm a `JsValue` cannot be read, so an export's error is a failed call.
impl<T: Return, E> Return for Result<T, E> {
    fn answer(self) -> Answer {
        match self {
            Ok(v) => v.answer(),
            Err(_) => Answer {
                tag: b'!',
                bytes: b"the export returned an error".to_vec(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(json: &str, raw: &[u8]) -> Vec<u8> {
        let mut b = (json.len() as u32).to_le_bytes().to_vec();
        b.extend_from_slice(json.as_bytes());
        b.extend_from_slice(raw);
        b
    }

    #[test]
    fn arguments_read_as_wasm_bindgen_converts_them() {
        let raw: Vec<u8> = [1.5f32, -2.0]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let b = body(r#"[-1, 2.9, true, "x", null, {"o":0,"l":8}, null]"#, &raw);
        let a = Args::parse(&b).unwrap();
        assert_eq!(a.take::<u32>(0).unwrap(), u32::MAX);
        assert_eq!(a.take::<i32>(1).unwrap(), 2);
        assert!(a.take::<bool>(2).unwrap());
        assert_eq!(a.take::<String>(3).unwrap(), "x");
        assert_eq!(a.take::<Option<u32>>(4).unwrap(), None);
        assert_eq!(a.take::<Vec<f32>>(5).unwrap(), [1.5, -2.0]);
        assert!(a.take::<f32>(6).unwrap().is_nan());
        assert!(a.take::<String>(0).is_err());
    }

    #[test]
    fn a_typed_array_answers_under_its_element_tag() {
        let a = vec![0x1234u16, 1].answer();
        assert_eq!((a.tag, a.bytes), (b'H', vec![0x34, 0x12, 1, 0]));
        assert_eq!(true.answer().bytes, b"true");
    }
}
