//! A pack's `party.toml` applied at boot: the heroes wear other models.
//!
//! The play-as-Delilas swap is the patcher's (`legaia_delilas_party`), and
//! it is written against a disc. Here it runs over a disc built in memory
//! from the three files it touches - the boot source's `PROT.DAT`,
//! `SCUS_942.54` and `CDNAME.TXT` (`legaia_disc_patch::disc::synth`) - and
//! the session boots from the files it hands back. Nothing is written to
//! the player's disc or to the file system, and both hosts take the same
//! path: the native one from its disc image, the browser from the files it
//! already holds.
//!
//! What the swap would write outside those files - the XA shout, grunt,
//! bark and fanfare banks - stays as on the disc (`skip_xa`); every PROT
//! edit lands: the battle and field models, the duel monsters wearing the
//! heroes, victory poses and voice clips, the SPU grunts, the signature art
//! and its cast route, the save portraits, the sibling-name dialogue and
//! the new-game names.

use anyhow::{Context, Result, bail};
use legaia_delilas_party::delilas_party::{
    CastRoutePolicy, DelilasMoveMode, DelilasPartyOptions, PartyMapping, Sibling,
    apply_delilas_party_with,
};
use legaia_disc_patch::disc::{DiscPatcher, synth::synth_disc_files};
use legaia_expansion_format::party::{PartyMoves, PartySection};

/// The boot files after the override.
#[derive(Debug, Clone)]
pub struct PartyFiles {
    pub prot: Vec<u8>,
    pub scus: Vec<u8>,
    /// What the swap did and left, one line each.
    pub notes: Vec<String>,
}

/// The executable's name on the NA disc.
const SCUS: &str = "SCUS_942.54";

fn sibling(id: u16) -> Result<Sibling> {
    Ok(match id {
        162 => Sibling::Gi,
        163 => Sibling::Che,
        164 => Sibling::Lu,
        other => bail!("monster {other} is not a Delilas sibling"),
    })
}

/// Apply `party` to the boot files. `party` must have passed the validator
/// (three heroes, each wearing a distinct sibling).
pub fn apply_party(
    prot: Vec<u8>,
    scus: Vec<u8>,
    cdname: Option<&str>,
    party: &PartySection,
) -> Result<PartyFiles> {
    let worn = party
        .worn()
        .context("party.toml needs vahn, noa and gala each wearing a Delilas sibling")?;
    let mapping = PartyMapping {
        vahn: sibling(worn[0])?,
        noa: sibling(worn[1])?,
        gala: sibling(worn[2])?,
    };
    let mut files: Vec<(&str, &[u8])> = vec![(SCUS, &scus)];
    if let Some(c) = cdname {
        files.push(("CDNAME.TXT", c.as_bytes()));
    }
    // PROT.DAT last: a relayout grows it into the end of the disc.
    files.push(("PROT.DAT", &prot));
    let image = synth_disc_files(&files);
    drop(prot);
    let mut patcher = DiscPatcher::open(image).context("the in-memory boot disc")?;
    let report = apply_delilas_party_with(
        &mut patcher,
        &mapping,
        legaia_delilas_party::delilas_voice_fx::ArtsVoiceMode::Original,
        match party.moves {
            PartyMoves::Hybrid => DelilasMoveMode::Hybrid,
            PartyMoves::Delilas => DelilasMoveMode::Delilas,
        },
        CastRoutePolicy::Install,
        DelilasPartyOptions {
            keep_che_hammer: party.che_hammer,
            skip_xa: true,
        },
    )
    .context("the party swap")?;
    let mut notes = report.notes;
    // Names the pack sets in place of the siblings' (the new-game template's
    // 10-byte fields, as the swap writes them).
    let names = party.names();
    if names.iter().any(Option::is_some) {
        let exe = patcher.read_named_file(SCUS).context("SCUS_942.54")?;
        let tmpl = legaia_game_tables::new_game::party_template_file_offset(&exe)
            .context("the starting-party template")? as u64;
        for (slot, name) in names.iter().enumerate() {
            let Some(name) = name else { continue };
            let mut field = vec![0u8; legaia_game_tables::new_game::NAME_LEN];
            let n = name.len().min(field.len() - 1);
            field[..n].copy_from_slice(&name.as_bytes()[..n]);
            let off = tmpl + (slot * legaia_game_tables::new_game::RECORD_STRIDE) as u64 + 16;
            patcher.patch_named_file(SCUS, off, &field)?;
            notes.push(format!("slot {slot}: new-game name {name:?}"));
        }
    }
    let prot = patcher
        .read_named_file("PROT.DAT")
        .context("PROT.DAT after the swap")?;
    let scus = patcher
        .read_named_file(SCUS)
        .context("SCUS after the swap")?;
    Ok(PartyFiles { prot, scus, notes })
}
