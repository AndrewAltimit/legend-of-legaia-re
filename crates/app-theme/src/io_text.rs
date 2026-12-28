//! What the system says about a file it would not read or write, in a
//! player's words.
//!
//! A failed write reaches the screen as "writing PNG image data: No space
//! left on device (os error 28)", in the system's own language and with its
//! number. The number is the same however the rest is worded, so both
//! programs pass a message through here on its way to the screen.

use std::format;
use std::io;
use std::string::{String, ToString};

const MARK: &str = " (os error ";

/// The kind of the system error `msg` quotes, with the byte range of its
/// words and number in `msg`.
fn quoted(msg: &str) -> Option<(io::ErrorKind, std::ops::Range<usize>)> {
    let at = msg.find(MARK)?;
    let rest = &msg[at + MARK.len()..];
    let close = rest.find(')')?;
    let code: i32 = rest[..close].parse().ok()?;
    let end = at + MARK.len() + close + 1;
    let error = io::Error::from_raw_os_error(code);
    // The system's words end where the mark starts; they are what this
    // system says for that number, when the message is from this system.
    let words = error.to_string();
    let words = words.split(MARK).next().unwrap_or_default();
    let start = if msg[..at].ends_with(words) {
        at - words.len()
    } else {
        at
    };
    Some((error.kind(), start..end))
}

fn words(kind: io::ErrorKind) -> Option<&'static str> {
    Some(match kind {
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => "the disk is full",
        io::ErrorKind::PermissionDenied => "the system does not allow it",
        io::ErrorKind::ReadOnlyFilesystem => "the drive is read-only",
        io::ErrorKind::NotFound => "it is not there",
        io::ErrorKind::IsADirectory => "it is a folder",
        _ => return None,
    })
}

/// `msg` with a quoted system error in plain words, and without its number.
pub fn plain(msg: &str) -> String {
    let Some((kind, at)) = quoted(msg) else {
        return msg.to_string();
    };
    let (before, after) = (&msg[..at.start], &msg[at.end..]);
    match words(kind).filter(|_| at.len() > MARK.len() + 4) {
        Some(w) => format!("{before}{w}{after}"),
        None => {
            let said = &msg[at.clone()];
            let said = said.split(MARK).next().unwrap_or_default();
            format!("{before}{said}{after}")
        }
    }
}

/// What to do about the system error `msg` quotes, for a message that does
/// not say.
pub fn advice(msg: &str) -> Option<&'static str> {
    Some(match quoted(msg)?.0 {
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => {
            "Free some space on that drive, or choose another folder, then try again."
        }
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => {
            "Choose a folder you can write in, then try again."
        }
        io::ErrorKind::NotFound => "Check that the drive is connected and the file is still there.",
        _ => return None,
    })
}

/// [`plain`], then [`advice`] when there is some.
pub fn explain(msg: &str) -> String {
    let mut out = plain(msg);
    if let Some(a) = advice(msg) {
        if !out.trim_end().ends_with(['.', '!', '?']) {
            out.push('.');
        }
        out.push(' ');
        out.push_str(a);
    }
    out
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn os(code: i32) -> String {
        io::Error::from_raw_os_error(code).to_string()
    }

    #[test]
    fn a_system_error_reads_in_plain_words() {
        let full = format!("PNG export failed: writing PNG image data: {}", os(28));
        assert_eq!(
            explain(&full),
            "PNG export failed: writing PNG image data: the disk is full. Free some space on \
             that drive, or choose another folder, then try again."
        );
        let inside = format!("The copy could not be written ({}).", os(13));
        assert_eq!(
            plain(&inside),
            "The copy could not be written (the system does not allow it)."
        );
    }

    #[test]
    fn an_error_without_words_of_its_own_only_loses_its_number() {
        let e = os(110);
        assert_eq!(plain(&e), e.split(MARK).next().unwrap());
        assert_eq!(advice(&e), None);
        // Worded by another system: its words stay.
        assert_eq!(plain("Kein Platz (os error 28)"), "Kein Platz");
        for same in ["All good.", "odd (os error x)", ""] {
            assert_eq!(explain(same), same);
        }
    }
}
