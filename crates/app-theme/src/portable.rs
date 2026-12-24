//! Portable mode: a file named [`MARKER`] beside the programs keeps
//! everything they write inside the program folder, and nothing in the
//! per-user folders (`%APPDATA%`, `~/.config`, `~/Library`, ...).
//!
//! The marker's text is not read; an empty file works. The files go into
//! [`DATA_DIR`] beside it, one folder per program, so an update (which
//! writes the archive's own files over the program folder) and a player
//! tidying the folder both leave them alone.
//!
//! *Beside the programs* is the archive's top folder, where the game and
//! Legaia Explorer are ([`program_folder`]). Every program answers the same
//! folder: one in `command-line-tools/` looks one folder up, and a macOS
//! `.app` looks beside the bundle, whose inside is sealed by its signature.
//! No folder further up is searched, so another game's marker in the folder
//! that holds them all does not count.
//!
//! The environment overrides (`LEGAIA_ENGINE_DATA_DIR` and its siblings)
//! are asked first by the callers, and win.

use std::path::{Path, PathBuf};
use std::string::String;

use crate::release_layout::TOOLS_DIR;

/// The file that turns portable mode on.
pub const MARKER: &str = "portable.txt";

/// The folder in the program folder that holds what the programs write.
pub const DATA_DIR: &str = "portable-data";

/// The folder the program at `exe` was unpacked into: the folder of `exe`,
/// or the folder above [`TOOLS_DIR`], or the folder a macOS `.app` sits in.
pub fn program_folder(exe: &Path) -> Option<PathBuf> {
    let mut dir = exe.parent()?;
    if dir.ends_with("Contents/MacOS")
        && let Some(app) = dir.parent().and_then(Path::parent)
        && app.extension().is_some_and(|e| e == "app")
    {
        dir = app.parent()?;
    }
    if dir.file_name().is_some_and(|n| n == TOOLS_DIR) {
        dir = dir.parent()?;
    }
    Some(dir.to_path_buf())
}

/// Whether `dir` holds the marker. The name is matched ignoring case, and
/// `portable.txt.txt` counts: that is what a player gets who types
/// `portable.txt` into File Explorer while it hides file extensions.
fn has_marker(dir: &Path) -> bool {
    let double = std::format!("{MARKER}.txt");
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries.flatten().any(|e| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            (name.eq_ignore_ascii_case(MARKER) || name.eq_ignore_ascii_case(&double))
                && e.path().is_file()
        })
    })
}

/// The program folder of the program at `exe`, when it holds the marker (in
/// the folder itself, or in its [`TOOLS_DIR`] beside `legaia-engine`).
pub fn find_root(exe: &Path) -> Option<PathBuf> {
    let root = program_folder(exe)?;
    (has_marker(&root) || has_marker(&root.join(TOOLS_DIR))).then_some(root)
}

/// The program folder this process is portable in, or `None` when it is
/// not. Looked up once per run: a marker added while a program is open
/// counts from its next start, so one run never splits its files between
/// two places.
pub fn root() -> Option<&'static Path> {
    static ROOT: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| {
        if cfg!(target_os = "android") {
            return None;
        }
        find_root(&std::env::current_exe().ok()?)
    })
    .as_deref()
}

/// `name` in this process's [`DATA_DIR`], when it is portable.
pub fn dir(name: &str) -> Option<PathBuf> {
    root().map(|r| r.join(DATA_DIR).join(name))
}

/// Where the game and the asset viewer keep their Vulkan pipeline cache
/// (`legaia_engine_render::set_pipeline_cache_dir_unguarded`): `platform`,
/// the platform's cache dir, under the game's name
/// (`~/.cache/legaia-engine/pipeline-cache` on Linux,
/// `%LOCALAPPDATA%\legaia-engine\pipeline-cache` on Windows,
/// `~/Library/Caches/legaia-engine/pipeline-cache` on macOS), or
/// `cache/pipeline-cache` in a portable program folder's data, made if
/// missing. One place for both, as they build the same pipelines. Its data is
/// the driver's own, checked against the adapter and driver on load, so a
/// stale file costs a cold start and nothing else.
pub fn pipeline_cache_dir(platform: Option<PathBuf>) -> Option<PathBuf> {
    let dir = dir("cache")
        .or_else(|| platform.map(|d| d.join("legaia-engine")))?
        .join("pipeline-cache");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// Point the Linux graphics drivers' own shader caches (Mesa's and
/// NVIDIA's) into a portable program's data, where they would land in
/// `~/.cache`. A location the player set stays. The drivers on Windows and
/// macOS take none from a program: theirs is a system cache every game on
/// the machine shares.
///
/// Called first thing in `main`, before any thread is started.
pub fn keep_driver_caches() {
    if !cfg!(target_os = "linux") {
        return;
    }
    let Some(dir) = dir("cache").map(|d| d.join("driver")) else {
        return;
    };
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    for var in ["MESA_SHADER_CACHE_DIR", "__GL_SHADER_DISK_CACHE_PATH"] {
        if std::env::var_os(var).is_none() {
            // SAFETY: the program is still single-threaded (see above), so
            // nothing reads the environment meanwhile.
            unsafe { std::env::set_var(var, &dir) };
        }
    }
}

/// Why the files cannot be kept in the program folder `root`: the sentence
/// a program shows before it stops. `None` when they can. The check makes
/// [`DATA_DIR`] and writes and removes one small file in it.
pub fn trouble_in(root: &Path) -> Option<String> {
    let data = root.join(DATA_DIR);
    let probe = data.join(std::format!(".write-test-{}", std::process::id()));
    let why = std::fs::create_dir_all(&data)
        .and_then(|()| std::fs::write(&probe, b"x"))
        .and_then(|()| std::fs::remove_file(&probe))
        .err()?;
    Some(std::format!(
        "Portable mode is on, but nothing can be saved in the program's folder.\n\n\
         {MARKER} is in {}, so settings and saves belong in its {DATA_DIR} folder, and writing \
         there failed: {why}.\n\n\
         Move the whole folder somewhere you can write to (not Program Files), or delete \
         {MARKER} to keep settings and saves in your user folder instead.",
        root.display()
    ))
}

/// [`trouble_in`] for this process: `None` when it is not portable, or is
/// and can write.
pub fn trouble() -> Option<String> {
    trouble_in(root()?)
}

/// `path` as a settings file in `root` stores it: relative to `root` when it
/// is inside it, so the folder can move to another drive (or come back under
/// another drive letter) with the files it names; unchanged otherwise.
pub fn stored_path(root: &Path, path: &Path) -> PathBuf {
    match path.strip_prefix(root) {
        Ok(rel) if !rel.as_os_str().is_empty() => rel.to_path_buf(),
        _ => path.to_path_buf(),
    }
}

/// The path [`stored_path`] stored, whole again.
pub fn loaded_path(root: &Path, stored: &Path) -> PathBuf {
    // `join` answers an absolute `stored` unchanged.
    root.join(stored)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::string::ToString;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(std::format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("Legaia").join(TOOLS_DIR)).unwrap();
        d
    }

    #[test]
    fn every_program_answers_the_folder_with_the_marker() {
        let top = folder("legaia-portable-root");
        let root = top.join("Legaia");
        let exes = [
            root.join("Legend of Legaia"),
            root.join("Legaia Explorer"),
            root.join(TOOLS_DIR).join("legaia-engine"),
            root.join("Legend of Legaia.app/Contents/MacOS/legaia-engine"),
        ];
        for exe in &exes {
            assert_eq!(find_root(exe), None, "{}", exe.display());
        }
        // Another game's marker, in the folder that holds them all.
        std::fs::write(top.join(MARKER), b"").unwrap();
        for exe in &exes {
            assert_eq!(find_root(exe), None, "{}", exe.display());
        }
        for marker in [
            root.join(MARKER),
            root.join("Portable.TXT"),
            root.join("portable.txt.txt"),
            root.join(TOOLS_DIR).join(MARKER),
        ] {
            std::fs::write(&marker, b"").unwrap();
            for exe in &exes {
                assert_eq!(
                    find_root(exe).as_deref(),
                    Some(root.as_path()),
                    "{} with {}",
                    exe.display(),
                    marker.display()
                );
            }
            std::fs::remove_file(&marker).unwrap();
        }
        // A folder of that name is not the marker.
        std::fs::create_dir(root.join(MARKER)).unwrap();
        assert_eq!(find_root(&exes[0]), None);
        let _ = std::fs::remove_dir_all(&top);
    }

    #[test]
    fn a_folder_that_cannot_be_written_is_named() {
        let top = folder("legaia-portable-ro");
        let root = top.join("Legaia");
        assert_eq!(trouble_in(&root), None);
        assert_eq!(std::fs::read_dir(root.join(DATA_DIR)).unwrap().count(), 0);
        std::fs::remove_dir(root.join(DATA_DIR)).unwrap();
        // A file where the folder belongs fails for every user, root too,
        // where a read-only folder would not.
        std::fs::write(root.join(DATA_DIR), b"").unwrap();
        let why = trouble_in(&root).expect("cannot be written");
        assert!(
            why.contains(MARKER) && why.contains(&root.display().to_string()),
            "{why}"
        );
        let _ = std::fs::remove_dir_all(&top);
    }

    #[test]
    fn paths_inside_the_folder_move_with_it() {
        let (old, new) = (Path::new("/a/Legaia"), Path::new("/b/Games/Legaia"));
        let disc = old.join("discs").join("Legaia.bin");
        let kept = stored_path(old, &disc);
        assert_eq!(kept, Path::new("discs/Legaia.bin"));
        assert_eq!(loaded_path(new, &kept), new.join("discs/Legaia.bin"));
        let outside = Path::new("/dumps/Legaia.bin");
        assert_eq!(stored_path(old, outside), outside);
        assert_eq!(loaded_path(new, outside), outside);
    }
}
