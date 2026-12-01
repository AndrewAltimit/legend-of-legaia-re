//! The event script's line lexer: one line into words, `key=value` pairs
//! and `->` arrows, with quotes and brackets kept whole.

/// One lexed piece of a line.
#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    /// A value or a word, as written (quotes kept).
    Word(String),
    /// `key=value`, the value as written.
    Pair(String, String),
    /// `->`.
    Arrow,
}

impl Tok {
    /// The word, when the token is one.
    pub fn word(&self) -> Option<&str> {
        match self {
            Tok::Word(w) => Some(w),
            _ => None,
        }
    }
}

/// Split `line` into tokens. A `#` outside a string starts a comment.
pub fn lex(line: &str) -> Result<Vec<Tok>, String> {
    let mut raw: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' | '\'' => {
                cur.push(c);
                let mut closed = false;
                while let Some(d) = chars.next() {
                    cur.push(d);
                    if c == '"' && d == '\\' {
                        if let Some(e) = chars.next() {
                            cur.push(e);
                        }
                        continue;
                    }
                    if d == c {
                        closed = true;
                        break;
                    }
                }
                if !closed {
                    return Err(format!("a string opened with {c} is not closed"));
                }
            }
            '#' => break,
            // A brace standing alone opens or closes a block, not a value.
            '{' | '}'
                if depth == 0
                    && cur.is_empty()
                    && chars.peek().is_none_or(|n| n.is_whitespace() || *n == '#') =>
            {
                raw.push(c.to_string());
            }
            '[' | '{' => {
                depth += 1;
                cur.push(c);
            }
            ']' | '}' => {
                depth -= 1;
                if depth < 0 {
                    return Err(format!("`{c}` closes nothing"));
                }
                cur.push(c);
            }
            c if c.is_whitespace() && depth == 0 => {
                if !cur.is_empty() {
                    raw.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(c),
        }
    }
    if depth != 0 {
        return Err("a `[` or `{` is not closed on this line".into());
    }
    if !cur.is_empty() {
        raw.push(cur);
    }
    // Join `key = value`, `key= value` and `key =value` into one piece.
    let mut joined: Vec<String> = Vec::new();
    let mut i = 0;
    while i < raw.len() {
        let w = &raw[i];
        if w == "=" {
            let (Some(prev), Some(next)) = (joined.pop(), raw.get(i + 1)) else {
                return Err("`=` needs a key before it and a value after it".into());
            };
            joined.push(format!("{prev}={next}"));
            i += 2;
        } else if w.ends_with('=') && is_key(&w[..w.len() - 1]) {
            let Some(next) = raw.get(i + 1) else {
                return Err(format!("`{w}` has no value"));
            };
            joined.push(format!("{w}{next}"));
            i += 2;
        } else if let Some(rest) = w.strip_prefix('=') {
            let Some(prev) = joined.pop() else {
                return Err("`=` needs a key before it".into());
            };
            joined.push(format!("{prev}={rest}"));
            i += 1;
        } else {
            joined.push(w.clone());
            i += 1;
        }
    }
    Ok(joined
        .into_iter()
        .map(|w| {
            if w == "->" {
                return Tok::Arrow;
            }
            if let Some((k, v)) = w.split_once('=')
                && is_key(k)
                && !v.is_empty()
            {
                return Tok::Pair(k.to_string(), v.to_string());
            }
            Tok::Word(w)
        })
        .collect())
}

/// Whether `s` is a bare key (`[a-z_][a-z0-9_]*`).
pub fn is_key(s: &str) -> bool {
    let mut c = s.chars();
    matches!(c.next(), Some(f) if f.is_ascii_lowercase() || f == '_')
        && c.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
}

/// Whether `s` reads as a bare word an id may be written as: letters,
/// digits and `_ : . -`, not starting with a digit or a sign.
pub fn is_bare(s: &str) -> bool {
    let mut c = s.chars();
    matches!(c.next(), Some(f) if f.is_ascii_alphabetic() || f == '_')
        && c.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | ':' | '.' | '-'))
}

/// Read one written value: TOML (`12`, `true`, `"text"`, `[7, 9]`,
/// `{ kind = "map", map = "deck" }`), or a bare word as a string.
pub fn value(raw: &str) -> Result<toml::Value, String> {
    let doc = format!("v = {raw}");
    match toml::from_str::<toml::Table>(&doc) {
        Ok(mut t) => Ok(t.remove("v").unwrap_or(toml::Value::Boolean(false))),
        Err(_) if is_bare(raw) => Ok(toml::Value::String(raw.to_string())),
        Err(e) => Err(format!(
            "cannot read the value `{raw}`: {}",
            e.message().trim()
        )),
    }
}

/// Whether a written word is a quoted string.
pub fn is_quoted(raw: &str) -> bool {
    raw.starts_with('"') || raw.starts_with('\'')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexes_words_pairs_and_arrows() {
        let t = lex(r#"move warden to = [7, 9] run  # walk"#).unwrap();
        assert_eq!(
            t,
            vec![
                Tok::Word("move".into()),
                Tok::Word("warden".into()),
                Tok::Pair("to".into(), "[7, 9]".into()),
                Tok::Word("run".into()),
            ]
        );
        let t = lex(r#"ask "Go? # not a comment" "Yes" -> yes"#).unwrap();
        assert_eq!(t[1], Tok::Word("\"Go? # not a comment\"".into()));
        assert_eq!(t[3], Tok::Arrow);
        let t = lex(r#"camera focus={ tile = [7, 2] } frames=30"#).unwrap();
        assert_eq!(t[1], Tok::Pair("focus".into(), "{ tile = [7, 2] }".into()));
    }

    #[test]
    fn reads_values() {
        assert_eq!(value("12").unwrap(), toml::Value::Integer(12));
        assert_eq!(value("black").unwrap(), toml::Value::String("black".into()));
        assert_eq!(
            value("retail:3").unwrap(),
            toml::Value::String("retail:3".into())
        );
        assert!(value("[1, ").is_err());
        assert!(lex("say \"open").is_err());
    }
}
