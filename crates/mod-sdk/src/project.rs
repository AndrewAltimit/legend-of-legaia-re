//! Reading a mod project off disk (or out of a bundle) into its parts.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};
use legaia_expansion_format::{PackFiles, is_known_path};

use crate::config::{MOD_FILE, ModConfig};
use crate::diag::{Diagnostic, toml_position};

/// The event-script directory.
pub const EVENT_DIR: &str = "events";
/// An event script's extension.
pub const EVENT_EXT: &str = "event";
/// Directories a project walk skips: build output, generated schemas,
/// version control.
pub const SKIP_DIRS: &[&str] = &["build", "schema", "target", "node_modules"];

/// A mod project.
#[derive(Debug, Clone, Default)]
pub struct Project {
    /// The pack's own files: everything in the pack layout.
    pub pack: PackFiles,
    /// Event scripts, by project path (`events/intro.event`).
    pub events: BTreeMap<String, String>,
    /// `mod.toml`.
    pub config: ModConfig,
    /// Problems found while reading (an unreadable `mod.toml`, a misspelt
    /// section file).
    pub notes: Vec<Diagnostic>,
}

impl Project {
    /// Read the project at `dir`.
    pub fn open(dir: &Path) -> Result<Self> {
        let mut files = PackFiles::new();
        walk(dir, dir, &mut files)?;
        Ok(Self::from_files(files))
    }

    /// Sort a project's files into pack, events and settings.
    pub fn from_files(files: PackFiles) -> Self {
        let mut p = Project::default();
        for (path, bytes) in files {
            if path == MOD_FILE {
                let text = String::from_utf8_lossy(&bytes);
                match toml::from_str::<ModConfig>(&text) {
                    Ok(c) => {
                        if let Some(d) = &c.disc_patch {
                            for m in d.check() {
                                p.notes.push(Diagnostic::error(MOD_FILE, None, m));
                            }
                        }
                        p.config = c;
                    }
                    Err(e) => {
                        let msg = e.to_string();
                        let mut d = Diagnostic::error(MOD_FILE, None, first_line(&msg));
                        if let Some((l, c)) = toml_position(&msg) {
                            d.line = Some(l);
                            d.column = Some(c);
                        }
                        p.notes.push(d);
                    }
                }
            } else if let Some(name) = path.strip_prefix(&format!("{EVENT_DIR}/")) {
                if name.ends_with(&format!(".{EVENT_EXT}")) {
                    match String::from_utf8(bytes) {
                        Ok(t) => {
                            p.events.insert(path, t);
                        }
                        Err(_) => p
                            .notes
                            .push(Diagnostic::error(path, None, "not UTF-8 text")),
                    }
                }
            } else if is_known_path(&path) {
                p.pack.insert(path, bytes);
            } else if path.ends_with(".toml") && !path.contains('/') || path.starts_with("maps/") {
                p.notes.push(Diagnostic::warning(
                    path,
                    None,
                    "not a pack file the loader reads (a misspelt section name?); the build leaves it out",
                ));
            }
        }
        p
    }
}

/// The first line of a (possibly multi-line) TOML error.
pub fn first_line(msg: &str) -> String {
    let lines: Vec<&str> = msg.lines().filter(|l| !l.trim().is_empty()).collect();
    // toml's errors are "TOML parse error at line N, column M", a source
    // excerpt, then the reason on the last line.
    match lines.as_slice() {
        [] => msg.to_string(),
        [one] => one.to_string(),
        [.., last] => last.trim().to_string(),
    }
}

fn walk(root: &Path, dir: &Path, out: &mut PackFiles) -> Result<()> {
    for entry in std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let path = entry?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            if dir == root && SKIP_DIRS.contains(&name.as_ref()) {
                continue;
            }
            walk(root, &path, out)?;
        } else {
            let rel = path
                .strip_prefix(root)?
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            out.insert(
                rel,
                std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?,
            );
        }
    }
    Ok(())
}
