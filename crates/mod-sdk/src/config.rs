//! `mod.toml`: the project's SDK settings. Source only - never bundled,
//! never read by the engine.
//!
//! ```toml
//! [build]
//! out = "build"          # where `legaia-mod build` writes the .lxpack
//!
//! [disc_patch]           # what the pack cannot do at runtime
//! delilas_party = "gi,lu,che"
//! ```

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The project file's name.
pub const MOD_FILE: &str = "mod.toml";

/// `mod.toml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ModConfig {
    pub build: BuildConfig,
    /// A disc patch the mod needs beside its pack: content the port does
    /// not yet take from a pack at runtime. `legaia-mod patch-disc` runs
    /// the patcher with it on a copy of the player's disc.
    pub disc_patch: Option<DiscPatch>,
}

/// `[build]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct BuildConfig {
    /// The output directory, relative to the project (`build`).
    pub out: String,
}

impl Default for BuildConfig {
    fn default() -> Self {
        Self {
            out: "build".into(),
        }
    }
}

/// `[disc_patch]`: the patcher's play-as-Delilas mod
/// (`legaia-patcher randomize --delilas-party`), the one character mod
/// the project ships. A party swap rewrites battle models, field rigs, art
/// streams, voices and names on the disc, so it is a disc patch, not pack
/// content.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct DiscPatch {
    /// The Delilas siblings mapped onto Vahn, Noa and Gala in that order:
    /// any order of `gi`, `lu`, `che` (`"lu,gi,che"` puts Lu on Vahn).
    pub delilas_party: Option<String>,
    /// How much of each hero's Tactical Arts become the sibling's.
    pub delilas_moves: Option<MoveMode>,
    /// What the Tactical Arts shout banks carry.
    pub delilas_arts_voice: Option<ArtsVoice>,
    /// Keep Che's welded hammer on his swapped mesh.
    pub delilas_che_hammer: bool,
}

/// `--delilas-moves`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MoveMode {
    /// Every art keeps the hero's animation; one Hyper becomes the
    /// sibling's signature special.
    Hybrid,
    /// The art set is rebuilt from the sibling's own motions.
    Delilas,
}

/// `--delilas-arts-voice`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ArtsVoice {
    Original,
    Adjusted,
    Removed,
}

impl DiscPatch {
    /// Problems with the settings, each a message for `mod.toml`.
    pub fn check(&self) -> Vec<String> {
        let mut out = Vec::new();
        match &self.delilas_party {
            Some(m) => {
                let mut names: Vec<&str> = m.split(',').map(str::trim).collect();
                names.sort_unstable();
                if names != ["che", "gi", "lu"] {
                    out.push(format!(
                        "disc_patch.delilas_party {m:?} is not an order of gi, lu, che (e.g. \"gi,lu,che\")"
                    ));
                }
            }
            None => {
                if self.delilas_moves.is_some()
                    || self.delilas_arts_voice.is_some()
                    || self.delilas_che_hammer
                {
                    out.push(
                        "disc_patch sets Delilas options without `delilas_party`; they do nothing"
                            .into(),
                    );
                }
            }
        }
        out
    }

    /// Whether the patch changes anything.
    pub fn is_empty(&self) -> bool {
        self.delilas_party.is_none()
    }

    /// The patcher's arguments after `legaia-patcher randomize`, writing the
    /// PPF and the patched image to the paths given (never beside the input
    /// disc).
    pub fn patcher_args(&self, disc: &str, ppf: &str, image: &str) -> Vec<String> {
        let mut a: Vec<String> = vec![
            "randomize".into(),
            "--input".into(),
            disc.into(),
            "--seed".into(),
            "0".into(),
            "--patch".into(),
            ppf.into(),
            "--output".into(),
            image.into(),
        ];
        if let Some(m) = &self.delilas_party {
            a.push("--delilas-party".into());
            a.push(m.replace(' ', ""));
        }
        if let Some(m) = self.delilas_moves {
            a.push("--delilas-moves".into());
            a.push(enum_word(&m));
        }
        if let Some(v) = self.delilas_arts_voice {
            a.push("--delilas-arts-voice".into());
            a.push(enum_word(&v));
        }
        if self.delilas_che_hammer {
            a.push("--delilas-che-hammer".into());
        }
        a
    }
}

fn enum_word<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_party_mapping_is_checked_and_passed_through() {
        let p: ModConfig = toml::from_str(
            "[disc_patch]\ndelilas_party = \"lu, gi, che\"\ndelilas_moves = \"delilas\"\n",
        )
        .unwrap();
        let d = p.disc_patch.unwrap();
        assert!(d.check().is_empty());
        let a = d.patcher_args("in.bin", "out/x.ppf", "out/x.bin");
        let s = a.join(" ");
        assert!(s.contains("--delilas-party lu,gi,che"), "{s}");
        assert!(s.contains("--delilas-moves delilas"), "{s}");
        assert!(s.contains("--patch out/x.ppf"), "{s}");
        let bad = DiscPatch {
            delilas_party: Some("gi,gi,che".into()),
            ..Default::default()
        };
        assert_eq!(bad.check().len(), 1);
        assert!(toml::from_str::<ModConfig>("[disc_patch]\nparty = 1\n").is_err());
    }
}
