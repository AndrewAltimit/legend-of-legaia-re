//! The folder listing behind the in-app file finders: the game launcher's
//! disc / memory card / expansion finder and Legaia Explorer's file browser.
//! Both exist because a controller cannot work the desktop's file dialog;
//! each draws the rows its own way and lists them from here, so the two
//! agree on what a folder shows.
//!
//! [`list`] gives a folder's subfolders, then its files with one of the
//! asked-for extensions, each by name ignoring case. Hidden entries (a
//! leading `.`) are left out. [`drive_places`] gives the tops of the
//! computer's drives, for the finders' "places" list (the per-user folders,
//! Downloads and the like, come from the caller, which knows them).

use std::path::{Path, PathBuf};
use std::string::{String, ToString};
use std::vec::Vec;

/// What one row of [`list`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// A folder to open.
    Folder,
    /// A file with one of the asked-for extensions.
    File,
}

/// One row of [`list`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub kind: EntryKind,
}

/// Whether `path`'s extension is one of `extensions` (ignoring case; no
/// leading dot).
pub fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| extensions.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// The subfolders of `dir`, then its files whose extension is one of
/// `extensions` (an empty list: folders only), each group by name ignoring
/// case. Reads at most `limit` directory entries, so a huge folder never
/// stalls a frame.
pub fn list(dir: &Path, extensions: &[&str], limit: usize) -> std::io::Result<Vec<Entry>> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir)?.flatten().take(limit) {
        let path = e.path();
        let Some(name) = path
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_string)
        else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let kind = if path.is_dir() {
            EntryKind::Folder
        } else if has_extension(&path, extensions) {
            EntryKind::File
        } else {
            continue;
        };
        out.push(Entry { path, name, kind });
    }
    out.sort_by(|a, b| {
        (a.kind != EntryKind::Folder, a.name.to_lowercase())
            .cmp(&(b.kind != EntryKind::Folder, b.name.to_lowercase()))
    });
    Ok(out)
}

/// The extensions a raw disc image comes under. The bytes decide whether a
/// file opens (`psx_iso::sniff`): a raw dump named `.img`, `.iso` or `.mdf`
/// is the same file as a `.bin`.
pub const DISC_IMAGES: &[&str] = &["bin", "cue", "img", "iso", "mdf"];

/// What an in-app disc finder lists: [`DISC_IMAGES`] and the packed forms a
/// disc is passed around in. Those do not open, but a player whose copy is
/// one sees the file and, on choosing it, what to do with it, where a list
/// without it reads as an empty folder.
pub const DISC_FILES: &[&str] = &["bin", "cue", "img", "iso", "mdf", "chd", "pbp", "ecm"];

/// [`DISC_FILES`] and the archives a download arrives in, for the desktop's
/// file dialog, whose filter minds the case on Linux.
pub const DISC_DIALOG: &[&str] = &[
    "bin", "cue", "img", "iso", "mdf", "chd", "pbp", "ecm", "ccd", "mds", "zip", "7z", "rar",
    "BIN", "CUE", "IMG", "ISO", "MDF", "CHD", "PBP", "ECM", "CCD", "MDS", "ZIP", "7Z", "RAR",
];

/// `entries` (a [`list`] of disc images) with each `.cue` dropped whose
/// `.bin` of the same name (ignoring case) is listed beside it: a dump's
/// `.cue` and `.bin` are one disc, so a finder shows one row for them, the
/// `.bin` (the raw image the engine reads; a `.cue` only names it). A
/// `.cue` with no `.bin` of its name beside it (a multi-track rip's
/// `Track 1.bin`) keeps its row.
pub fn fold_cue_pairs(entries: Vec<Entry>) -> Vec<Entry> {
    let bins: Vec<std::string::String> = entries
        .iter()
        .filter(|e| e.kind == EntryKind::File && has_extension(&e.path, &["bin"]))
        .filter_map(|e| e.path.file_stem()?.to_str().map(str::to_lowercase))
        .collect();
    entries
        .into_iter()
        .filter(|e| {
            !(e.kind == EntryKind::File
                && has_extension(&e.path, &["cue"])
                && e.path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| bins.contains(&s.to_lowercase())))
        })
        .collect()
}

/// The tops of the computer's drives that exist, labelled for a player:
/// `C:\` and on (*Drive C:*) on Windows; elsewhere the whole file system
/// (*Whole computer*) and the removable drives mounted under `/media/<user>`
/// and `/run/media/<user>` (*Drive NAME*).
pub fn drive_places() -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    if cfg!(windows) {
        for letter in b'C'..=b'Z' {
            let root = PathBuf::from(std::format!("{}:\\", letter as char));
            if root.is_dir() {
                out.push((std::format!("Drive {}:", letter as char), root));
            }
        }
    } else {
        out.push(("Whole computer".to_string(), PathBuf::from("/")));
        let user = std::env::var("USER").unwrap_or_default();
        for base in ["/media", "/run/media"] {
            let base = Path::new(base).join(&user);
            if let Ok(rd) = std::fs::read_dir(&base) {
                for e in rd.flatten().take(16) {
                    let name = e.file_name().to_string_lossy().into_owned();
                    out.push((std::format!("Drive {name}"), e.path()));
                }
            }
        }
    }
    out
}

/// Whether `path` can be a dump of Legend of Legaia by its name: one of
/// [`DISC_IMAGES`] with "legaia" in its own name or in the name of the folder
/// holding it.
pub fn looks_like_legaia_dump(path: &Path) -> bool {
    let legaia = |p: Option<&std::ffi::OsStr>| {
        p.and_then(|n| n.to_str())
            .is_some_and(|n| n.to_ascii_lowercase().contains("legaia"))
    };
    has_extension(path, DISC_IMAGES)
        && (legaia(path.file_name()) || legaia(path.parent().and_then(Path::file_name)))
}

/// How many entries of one folder [`find_dumps`] reads, and how many of a
/// root's subfolders it opens: a bound, so a huge Downloads folder never
/// slows a program's first screen.
pub const FIND_ENTRY_LIMIT: usize = 4096;
const FIND_SUBFOLDER_LIMIT: usize = 256;

/// The files named like a Legend of Legaia dump ([`looks_like_legaia_dump`])
/// in `dirs`, each folder and its direct subfolders, at most `cap` of them;
/// one named for the USA release sorts first (the disc the game is built
/// on, which a folder of PAL dumps beside it would otherwise push past
/// `cap`), and a `.cue` ahead of the `.bin` beside it. What the launcher and
/// Explorer offer on a first run, so a player whose dump sits in Downloads
/// is not sent hunting through a file dialog. Nothing is written.
pub fn find_dumps(dirs: &[PathBuf], cap: usize) -> Vec<PathBuf> {
    fn scan(dir: &Path, out: &mut Vec<PathBuf>, sub: Option<&mut Vec<PathBuf>>) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        let mut sub = sub;
        for e in rd.flatten().take(FIND_ENTRY_LIMIT) {
            let path = e.path();
            if path.is_dir() {
                if let Some(s) = sub.as_deref_mut()
                    && s.len() < FIND_SUBFOLDER_LIMIT
                {
                    s.push(path);
                }
            } else if looks_like_legaia_dump(&path) {
                out.push(path);
            }
        }
    }
    let mut found = Vec::new();
    for dir in dirs {
        let mut sub = Vec::new();
        scan(dir, &mut found, Some(&mut sub));
        for s in &sub {
            scan(s, &mut found, None);
        }
        if found.len() >= cap {
            break;
        }
    }
    let usa = |p: &Path| {
        p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.to_ascii_lowercase().contains("usa"))
    };
    found.sort_by_key(|p| (!usa(p), has_extension(p, &["bin"]), p.clone()));
    found.truncate(cap);
    found
}

/// The file `missing` under its own name in `dirs` (each folder, then each
/// one's direct subfolders, at most [`FIND_ENTRY_LIMIT`] entries of a
/// folder), the first one `accept` takes: a dump moved from Downloads into
/// Documents, or into a folder of its own, is found again without a hunt.
/// The launcher offers its remembered disc back this way, and Explorer the
/// disc it opened last. A renamed file is left to [`find_dumps`].
pub fn find_moved<T>(
    missing: &Path,
    dirs: &[PathBuf],
    accept: impl Fn(&Path) -> Option<T>,
) -> Option<T> {
    let name = missing.file_name()?;
    let try_in = |d: &Path| {
        let p = d.join(name);
        (p != missing && p.is_file()).then(|| accept(&p)).flatten()
    };
    dirs.iter().find_map(|d| {
        try_in(d).or_else(|| {
            std::fs::read_dir(d)
                .ok()?
                .flatten()
                .take(FIND_ENTRY_LIMIT)
                .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                .find_map(|e| try_in(&e.path()))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_first_then_matching_files_by_name() {
        let root = std::env::temp_dir().join(std::format!(
            "legaia-app-theme-folder-list-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        for f in [
            "zeta.CUE",
            "alpha.bin",
            "notes.txt",
            ".hidden.bin",
            "card.mcr",
        ] {
            std::fs::write(root.join(f), b"x").unwrap();
        }
        for d in ["Games", "apps", ".cache"] {
            std::fs::create_dir(root.join(d)).unwrap();
        }
        let names = |exts: &[&str]| -> Vec<(String, EntryKind)> {
            list(&root, exts, 4096)
                .unwrap()
                .into_iter()
                .map(|e| (e.name, e.kind))
                .collect()
        };
        use EntryKind::*;
        assert_eq!(
            names(&["bin", "cue"]),
            [
                ("apps".to_string(), Folder),
                ("Games".to_string(), Folder),
                ("alpha.bin".to_string(), File),
                ("zeta.CUE".to_string(), File),
            ]
        );
        assert_eq!(
            names(&[]),
            [("apps".to_string(), Folder), ("Games".to_string(), Folder)]
        );
        assert_eq!(names(&["mcr"]).last().unwrap().0, "card.mcr");
        assert!(list(&root.join("missing"), &[], 16).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A `.cue` beside its `.bin` folds into the `.bin`'s row; a `.cue`
    /// naming another file, and every folder, stay.
    #[test]
    fn a_cue_beside_its_bin_folds_into_one_row() {
        let e = |name: &str, kind| Entry {
            path: PathBuf::from(std::format!("/d/{name}")),
            name: name.into(),
            kind,
        };
        use EntryKind::*;
        let rows = fold_cue_pairs(std::vec![
            e("Legaia.cue", Folder),
            e("Legend of Legaia (USA).bin", File),
            e("Legend of Legaia (USA).CUE", File),
            e("rip.cue", File),
            e("Track 1.bin", File),
        ]);
        let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Legaia.cue",
                "Legend of Legaia (USA).bin",
                "rip.cue",
                "Track 1.bin"
            ]
        );
    }

    /// The USA dump sorts ahead of the PAL ones beside it, so a small cap
    /// never cuts it; a `.cue` still leads its `.bin`.
    #[test]
    fn find_dumps_puts_the_usa_disc_first() {
        let root = std::env::temp_dir().join(std::format!(
            "legaia-app-theme-find-dumps-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        for n in ["France", "Germany", "Italy", "Spain", "USA"] {
            for ext in ["bin", "cue"] {
                std::fs::write(
                    root.join(std::format!("Legend of Legaia ({n}).{ext}")),
                    b"x",
                )
                .unwrap();
            }
        }
        let found = find_dumps(core::slice::from_ref(&root), 3);
        let names: Vec<_> = found
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            [
                "Legend of Legaia (USA).cue",
                "Legend of Legaia (USA).bin",
                "Legend of Legaia (France).cue",
            ]
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
