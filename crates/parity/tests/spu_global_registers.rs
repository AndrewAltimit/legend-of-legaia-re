//! Disc + library-gated: the SPU's global registers in every retail PCSX-Redux
//! state of the save library, against the values the port runs on.
//!
//! Retail sets its reverb once, at boot, and leaves it: one preset
//! (Studio C), one depth and one work area in every scene, menu, fight and
//! minigame, with the master volume full. No voice is noise or pitch
//! modulated, and nothing comes in on the external input. The disc's own
//! channel feeds the reverb (`SPUCNT` bit 2) only under game mode `25`, the
//! minigame hub, which streams its speech from the disc.
//!
//! One state (`publisher_logos`) is taken during the sound init, with the
//! master volume and the reverb depth both still 0; it is held to that.
//!
//! Skip-pass: `LEGAIA_DISC_BIN` unset or the save library missing.

use std::collections::BTreeSet;
use std::path::PathBuf;

use legaia_engine_audio::spu::reverb::{RETAIL_OUTPUT_VOL, ReverbMode};
use psx_ram_image::ScenarioManifest;
use psx_ram_image::scenarios::library_backup_for;

/// States made on a patched disc.
const PATCHED: [&str; 3] = ["delilas_", "shiny_refactor_", "resident_patch"];

/// Game mode `25`: the minigame hub.
const HUB_MODE: u8 = 25;

#[test]
fn one_reverb_setting_serves_every_retail_state() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(root) = [".", "..", "../.."]
        .iter()
        .map(PathBuf::from)
        .find(|d| d.join("saves/library/pcsx-redux").is_dir())
    else {
        eprintln!("[skip] saves/library/pcsx-redux missing");
        return;
    };
    let manifest = ScenarioManifest::from_path(root.join("scripts/scenarios.toml")).unwrap();
    let lib = root.join("saves/library");
    let (preset, work) = ReverbMode::StudioC.registers().unwrap();

    let mut seen = BTreeSet::new();
    let (mut muted, mut hub) = (Vec::new(), 0usize);
    let mut wrong = Vec::new();
    for scn in &manifest.scenarios {
        let Some(fp) = scn.backup_fingerprint.as_deref() else {
            continue;
        };
        if PATCHED.iter().any(|p| scn.label.starts_with(p)) || !seen.insert(fp.to_owned()) {
            continue;
        }
        let Some(bytes) =
            library_backup_for("pcsx-redux", &lib, fp).and_then(|p| std::fs::read(p).ok())
        else {
            seen.remove(fp);
            continue;
        };
        let payload = psx_pcsx_redux::sstate_payload(&bytes).expect("payload");
        let spu = psx_pcsx_redux::SpuView::from_payload(&payload).expect("SPU");
        let state = psx_pcsx_redux::SaveState::from_sstate_bytes_structural(&bytes).expect("RAM");
        let mode = state.main_ram()[0x7_B83C];
        let reg = |off: u32| spu.port(0x1F80_1C00 + off).expect("SPU port");
        let mut hold = |what: &str, got: u32, want: u32| {
            if got != want {
                wrong.push(format!("{}: {what} {got:#x}, not {want:#x}", scn.label));
            }
        };

        for (i, &want) in preset.iter().enumerate() {
            hold(
                "reverb register",
                u32::from(reg(0x1C0 + i as u32 * 2)),
                want.into(),
            );
        }
        hold("work area", u32::from(reg(0x1A2)) * 8, 0x8_0000 - work);
        for (what, off) in [
            ("noise", 0x194),
            ("pitch modulation", 0x190),
            ("external", 0x1B4),
        ] {
            hold(what, u32::from(reg(off)) | u32::from(reg(off + 2)) << 16, 0);
        }
        let levels = [0x180, 0x182, 0x184, 0x186].map(reg);
        if levels == [0; 4] {
            muted.push(scn.label.clone());
        } else {
            let depth = RETAIL_OUTPUT_VOL as u16;
            for (got, want) in levels.into_iter().zip([0x3FFF, 0x3FFF, depth, depth]) {
                hold("master or reverb level", got.into(), want.into());
            }
        }
        // On, unmuted, reverb on, CD input on; bit 2 is the CD's reverb send.
        let cd_send = u16::from(mode == HUB_MODE && reg(0x1AA) & 4 != 0) << 2;
        hub += usize::from(cd_send != 0);
        hold("SPUCNT", reg(0x1AA).into(), (0xC081 | cd_send).into());
    }
    eprintln!(
        "[ran] {} states, {hub} with the disc channel in the reverb, muted {muted:?}",
        seen.len()
    );
    if seen.is_empty() {
        return;
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(muted.len() <= 1, "{muted:?}");
}
