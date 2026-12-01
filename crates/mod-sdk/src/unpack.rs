//! A built pack (an `.lxpack` or a pack folder) back into a project: the
//! TOML files as they are, and each cutscene that reads back exactly as an
//! event script.

use anyhow::{Context, Result};
use legaia_expansion_format::PackFiles;
use legaia_expansion_format::cutscene::CutsceneSection;

use crate::event::decompile;
use crate::project::EVENT_DIR;

/// The script every decompiled cutscene goes to.
pub const UNPACKED_EVENTS: &str = "events/cutscenes.event";

/// What an unpack produced.
#[derive(Debug, Clone, Default)]
pub struct Unpacked {
    /// The project's files.
    pub files: PackFiles,
    /// Cutscenes written as script.
    pub scripted: Vec<String>,
    /// Cutscenes left in `cutscenes.toml`: their script would not compile
    /// back to the same steps.
    pub kept: Vec<String>,
}

/// Unpack `files` (a pack tree). With `events`, cutscenes become script.
pub fn unpack(mut files: PackFiles, events: bool) -> Result<Unpacked> {
    let mut out = Unpacked::default();
    if events && let Some(bytes) = files.get("cutscenes.toml") {
        let text = std::str::from_utf8(bytes).context("cutscenes.toml is not UTF-8")?;
        let section: CutsceneSection = toml::from_str(text).context("parsing cutscenes.toml")?;
        let mut script = String::from(
            "# The pack's cutscenes as event script (`legaia-mod unpack`).\n# `legaia-mod build` compiles this file back into cutscenes.toml.\n",
        );
        let mut kept = CutsceneSection::default();
        for (id, def) in &section.cutscenes {
            match decompile(id, def) {
                Some(t) => {
                    script.push('\n');
                    script += &t;
                    out.scripted.push(id.clone());
                }
                None => {
                    kept.cutscenes.insert(id.clone(), def.clone());
                    out.kept.push(id.clone());
                }
            }
        }
        if !out.scripted.is_empty() {
            files.insert(UNPACKED_EVENTS.into(), script.into_bytes());
            if kept.cutscenes.is_empty() {
                files.remove("cutscenes.toml");
            } else {
                files.insert(
                    "cutscenes.toml".into(),
                    toml::to_string(&kept)
                        .context("writing cutscenes.toml")?
                        .into_bytes(),
                );
            }
        }
    }
    debug_assert!(UNPACKED_EVENTS.starts_with(EVENT_DIR));
    out.files = files;
    Ok(out)
}
