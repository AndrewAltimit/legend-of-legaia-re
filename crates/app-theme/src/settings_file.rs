//! How the desktop programs treat their own settings files: Explorer's
//! `settings.json` and the launcher's `launcher.toml`.
//!
//! Two rules, shared so the programs cannot drift apart:
//!
//! - A file that exists but does not parse (a hand edit gone wrong, a write
//!   cut off by a crash or a full disk) is never silently replaced by the
//!   defaults. [`set_aside`] renames it to `<name>.broken` (or
//!   `<name>.broken-2`, ... when an older one is still there) before the
//!   program carries on with the defaults, so the next save cannot overwrite
//!   the player's recent list and switches; [`set_aside_notice`] is the
//!   sentence that says so.
//! - [`write_atomic`] writes the new contents beside the file and renames
//!   them over it, so a crash mid-write leaves the old file whole instead of
//!   half of the new one.

use std::format;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::string::{String, ToString};

/// The suffix [`set_aside`] gives a file that did not parse.
pub const BROKEN_SUFFIX: &str = ".broken";

/// How many numbered backups [`set_aside`] tries before it reuses the last.
const MAX_BACKUPS: u32 = 20;

/// `path` with `suffix` appended to its file name.
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}

/// Rename the unreadable settings file at `path` out of the way, to the
/// first free name of `<name>.broken`, `<name>.broken-2`, ... Returns the
/// name it now has.
pub fn set_aside(path: &Path) -> io::Result<PathBuf> {
    let mut target = with_suffix(path, BROKEN_SUFFIX);
    let mut n = 2;
    while target.exists() && n <= MAX_BACKUPS {
        target = with_suffix(path, &format!("{BROKEN_SUFFIX}-{n}"));
        n += 1;
    }
    fs::rename(path, &target)?;
    Ok(target)
}

/// The sentence a program shows once it has set its settings file aside:
/// what happened and where the old contents are. `why` is the parser's
/// reason; `kept` is [`set_aside`]'s result, `None` when even the rename
/// failed (the file then stays where it was and is not written over).
pub fn set_aside_notice(path: &Path, why: &str, kept: Option<&Path>) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let why = why.trim().trim_end_matches('.');
    match kept {
        Some(kept) => format!(
            "Your saved settings ({name}) could not be read ({why}), so this start uses the \
             defaults. The old file was kept as {}.",
            kept.display()
        ),
        None => format!(
            "Your saved settings ({}) could not be read ({why}), so this start uses the \
             defaults and leaves that file as it is.",
            path.display()
        ),
    }
}

/// Write `contents` to `path` without ever leaving it half-written: into
/// `<name>.tmp` beside it first, flushed to disk, then renamed over it (a
/// rename within one folder replaces the old file in one step, on Windows
/// too). The folder must exist.
pub fn write_atomic(path: &Path, contents: &[u8]) -> io::Result<()> {
    replace(path, contents, true)
}

/// [`write_atomic`] without waiting for the disk, for a file written at
/// every step of a control: the wait is seconds on a busy disk. A full disk
/// or a crash of the program still leaves the old file whole; a power cut in
/// that moment may not.
pub fn write_whole(path: &Path, contents: &[u8]) -> io::Result<()> {
    replace(path, contents, false)
}

fn replace(path: &Path, contents: &[u8], sync: bool) -> io::Result<()> {
    let tmp = with_suffix(path, ".tmp");
    let result = (|| {
        // The file closes at the end of its block, ahead of the rename
        // (Windows refuses to rename over an open handle's target). A block
        // and not `drop(f)`: on `wasm32` a `File` has no `Drop`, and the
        // call there is a lint error.
        {
            let mut f = fs::File::create(&tmp)?;
            f.write_all(contents)?;
            if sync {
                f.sync_all()?;
            }
        }
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Whether a file of `bytes` can be written in `dir`, by writing one there
/// and removing it: a folder may exist and still refuse (its permissions, a
/// read-only drive), and a disk may be full. Makes the folder when it is not
/// there.
pub fn can_write(dir: &Path, bytes: usize) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let probe = dir.join(format!(".write-test-{}", std::process::id()));
    let block = [0u8; 4096];
    let result = (|| {
        let mut f = fs::File::create(&probe)?;
        let mut left = bytes;
        while left > 0 {
            let n = left.min(block.len());
            f.write_all(&block[..n])?;
            left -= n;
        }
        // A full disk may say so only once the data has to reach it.
        f.sync_all()
    })();
    let _ = fs::remove_file(&probe);
    result
}

/// Why `dir` could not be written to and what to do about it, for a player.
pub fn write_problem(dir: &Path, error: &io::Error) -> (String, &'static str) {
    let dir = dir.display();
    match error.kind() {
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => (
            format!("The disk is full: {dir}"),
            "Free some space on it, then try again.",
        ),
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => (
            format!("This folder is read-only: {dir}"),
            "Allow writing in the folder's properties, or move the program out of a protected \
             folder.",
        ),
        _ => (
            format!("This folder cannot be used: {dir} ({error})"),
            "Check that the drive is connected.",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "legaia-app-theme-settings-{tag}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A broken file moves aside under a free name, and an older backup is
    /// never overwritten.
    #[test]
    fn set_aside_keeps_every_backup() {
        let dir = scratch("aside");
        let path = dir.join("launcher.toml");
        fs::write(&path, "disc = ").unwrap();
        let first = set_aside(&path).unwrap();
        assert_eq!(first, dir.join("launcher.toml.broken"));
        assert!(!path.exists());
        assert_eq!(fs::read_to_string(&first).unwrap(), "disc = ");
        fs::write(&path, "second").unwrap();
        let second = set_aside(&path).unwrap();
        assert_eq!(second, dir.join("launcher.toml.broken-2"));
        assert_eq!(fs::read_to_string(&first).unwrap(), "disc = ");
        assert_eq!(fs::read_to_string(&second).unwrap(), "second");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_atomic_replaces_and_leaves_no_temp_file() {
        let dir = scratch("atomic");
        let path = dir.join("settings.json");
        write_atomic(&path, b"one").unwrap();
        write_atomic(&path, b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        write_whole(&path, b"three").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"three");
        let names: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, [std::ffi::OsString::from("settings.json")]);
        // A folder that is not there fails cleanly, with nothing left behind.
        assert!(write_atomic(&dir.join("absent").join("x.json"), b"x").is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_is_tried_and_left_as_it_was() {
        let dir = scratch("probe");
        let new = dir.join("saves");
        can_write(&new, 10_000).unwrap();
        assert_eq!(fs::read_dir(&new).unwrap().count(), 0);
        // A file where the folder should be: every platform refuses that.
        let file = dir.join("file");
        fs::write(&file, "x").unwrap();
        assert!(can_write(&file, 1).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "x");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_write_problem_says_what_to_do() {
        let dir = Path::new("/saves");
        let full = write_problem(dir, &io::ErrorKind::StorageFull.into());
        assert!(full.0.contains("full") && full.1.contains("space"));
        let denied = write_problem(dir, &io::ErrorKind::PermissionDenied.into());
        assert!(denied.0.contains("/saves") && denied.1.contains("Allow writing"));
    }

    #[test]
    fn the_notice_names_the_backup_or_says_the_file_stays() {
        let path = Path::new("/home/p/.config/legaia-engine/launcher.toml");
        let kept = Path::new("/home/p/.config/legaia-engine/launcher.toml.broken");
        let s = set_aside_notice(path, "expected `=`, found newline at line 1.", Some(kept));
        assert!(s.contains("(launcher.toml)"), "{s}");
        assert!(s.contains("found newline at line 1)"), "{s}");
        assert!(s.ends_with("launcher.toml.broken."), "{s}");
        let s = set_aside_notice(path, "bad", None);
        assert!(s.contains("leaves that file as it is"), "{s}");
    }
}
