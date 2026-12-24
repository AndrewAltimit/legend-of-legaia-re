//! What the browse windows remember between runs: where the window was, how
//! large, and the entry last shown of the last archive. Conveniences only: a
//! file that is missing or does not read is a first start.

use legaia_app_theme::placement::{Monitor, restore_physical, restore_size};
use legaia_app_theme::{portable, settings_file};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The size a first start opens at, in logical points.
pub(crate) const DEFAULT_SIZE: [u32; 2] = [1024, 768];
/// The smallest size a window opens at or shrinks to.
pub(crate) const MIN_SIZE: [u32; 2] = [480, 360];

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Remembered {
    /// Outer top-left corner, physical pixels.
    pub(crate) position: Option<[i32; 2]>,
    /// Inner size, logical points, before any maximizing.
    pub(crate) size: Option<[u32; 2]>,
    pub(crate) maximized: bool,
    /// The archive browsed last, and the entry shown.
    pub(crate) archive: Option<PathBuf>,
    pub(crate) entry: u32,
}

fn path() -> Option<PathBuf> {
    portable::dir("legaia-asset-viewer")
        .or_else(|| dirs::config_dir().map(|d| d.join("legaia-asset-viewer")))
        .map(|d| d.join("settings.json"))
}

impl Remembered {
    pub(crate) fn load() -> Self {
        path()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub(crate) fn save(&self) {
        let Some(path) = path() else { return };
        let written = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| Ok(serde_json::to_vec_pretty(self)?))
            .and_then(|b| settings_file::write_atomic(&path, &b));
        if let Err(e) = written {
            log::warn!("could not save {}: {e}", path.display());
        }
    }

    /// The entry to open `archive` at: the one shown last, else the first.
    pub(crate) fn entry_of(&self, archive: &Path) -> u32 {
        let known = self.archive.as_deref() == Some(absolute(archive).as_path());
        if known { self.entry } else { 0 }
    }

    pub(crate) fn note_entry(&mut self, archive: &Path, entry: u32) {
        self.archive = Some(absolute(archive));
        self.entry = entry;
    }

    /// Where and how large the window opens, held to the monitors there are.
    pub(crate) fn window(&self, monitors: &[Monitor]) -> (Option<[i32; 2]>, [u32; 2]) {
        let at = restore_physical(self.position, monitors);
        let size = restore_size(
            Some(self.size.unwrap_or(DEFAULT_SIZE)),
            at,
            monitors,
            MIN_SIZE,
        );
        (at, size.unwrap_or(DEFAULT_SIZE))
    }
}

fn absolute(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Monitor = Monitor {
        x: 0,
        y: 0,
        width: 1280,
        height: 720,
        scale: 1.0,
    };

    #[test]
    fn an_archive_opens_at_its_own_last_entry() {
        let mut r = Remembered::default();
        assert_eq!(r.entry_of(Path::new("a/PROT.DAT")), 0);
        r.note_entry(Path::new("a/PROT.DAT"), 865);
        assert_eq!(r.entry_of(Path::new("a/PROT.DAT")), 865);
        assert_eq!(r.entry_of(Path::new("b/PROT.DAT")), 0);
    }

    #[test]
    fn the_window_comes_back_where_it_still_fits() {
        let mut r = Remembered::default();
        assert_eq!(r.window(&[]), (None, DEFAULT_SIZE));
        // Taller than the screen: held to it.
        assert!(r.window(&[SCREEN]).1[1] < 720);
        r.position = Some([100, 50]);
        r.size = Some([800, 600]);
        assert_eq!(r.window(&[SCREEN]), (Some([100, 50]), [800, 600]));
        // Its monitor is gone.
        r.position = Some([4000, 50]);
        assert_eq!(r.window(&[SCREEN]).0, None);
    }

    #[test]
    fn a_file_from_another_version_still_reads() {
        let r: Remembered = serde_json::from_str(r#"{"entry": 3, "later": true}"#).unwrap();
        assert_eq!(r.entry, 3);
    }
}
