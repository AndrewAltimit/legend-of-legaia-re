//! The play page's **party module**: a pack's `party.toml` pass
//! ([`legaia_engine_session::party_override::apply_party`]) as a wasm module
//! of its own.
//!
//! The pass is the patcher's play-as-Delilas swap, and it is most of a patcher:
//! linked into the play bundle it made every player download it. The page
//! loads this module only when a pack it activates names a party
//! (`LegaiaRuntime::load_expansion` answers `party_needed`): it hands the
//! runtime's boot files here and the rewritten ones back to
//! `LegaiaRuntime::install_party_files`.
//!
//! [`disc_patch`] is here for the same reason: an `.xdelta` or a language pack
//! laid over the player's disc, which most players never use.

pub mod disc_patch;

use legaia_expansion_format::party::PartySection;
use wasm_bindgen::prelude::*;

/// The boot files after the pass ([`party_boot_files`]).
#[wasm_bindgen]
pub struct PartyBootFiles {
    prot: Vec<u8>,
    scus: Vec<u8>,
    notes: Vec<String>,
}

#[wasm_bindgen]
impl PartyBootFiles {
    /// The rewritten `PROT.DAT` (moved out: a second call answers empty).
    pub fn take_prot(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.prot)
    }

    /// The rewritten executable (moved out).
    pub fn take_scus(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.scus)
    }

    /// What the swap did and left, as a JSON array of lines.
    pub fn notes_json(&self) -> String {
        serde_json::to_string(&self.notes).unwrap_or_else(|_| "[]".into())
    }
}

/// Run `party_json` (a `party_needed` section) over the boot files `prot`,
/// `scus` and `cdname` (`LegaiaRuntime::party_boot_prot` and its siblings).
pub fn party_boot_files_core(
    prot: Vec<u8>,
    scus: Vec<u8>,
    cdname: Option<String>,
    party_json: &str,
) -> Result<PartyBootFiles, String> {
    let party: PartySection =
        serde_json::from_str(party_json).map_err(|e| format!("party.toml: {e}"))?;
    let files =
        legaia_engine_session::party_override::apply_party(prot, scus, cdname.as_deref(), &party)
            .map_err(|e| format!("party.toml: {e:#}"))?;
    Ok(PartyBootFiles {
        prot: files.prot,
        scus: files.scus,
        notes: files.notes,
    })
}

/// [`party_boot_files_core`] for the page.
#[wasm_bindgen]
pub fn party_boot_files(
    prot: Vec<u8>,
    scus: Vec<u8>,
    cdname: Option<String>,
    party_json: &str,
) -> Result<PartyBootFiles, JsValue> {
    party_boot_files_core(prot, scus, cdname, party_json).map_err(|e| JsValue::from_str(&e))
}
