//! Disc + library-gated: the audio sweep's `ambient` channel on PCSX-Redux
//! states (`legaia_parity::audio_sweep`, `docs/subsystems/audio/state-sweep.md`, "A
//! PCSX-Redux state vouches only for its looping cues").
//!
//! - `garmel_zeto_defeat_pre_line` holds stager record 4's emitter (cue
//!   `0x20C`, voices 19 / 20, a looping sample) beside `P2[14]`'s `0x20F`
//!   one-shots. `P2[12]` installed the emitter before the fight and a card
//!   load replays neither, so the seed spawns it from retail's part
//!   (`World::seat_missing_emitters`) and the engine's own arm keys it.
//! - `minigame_fishing_retail_shore`'s three cue voices are one-shots keyed
//!   before the state it was played forward from, still `on` in PCSX-Redux's
//!   SPU thread: no looping cue, so the channel is unscored.
//!
//! Skip-pass: `LEGAIA_DISC_BIN` unset, the save library or `extracted/`
//! missing.

use std::path::{Path, PathBuf};

use legaia_parity::audio_sweep::run_sweep;
use legaia_parity::retail_compare::resolve_dirs;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn a_pcsx_state_scores_its_looping_cues_and_the_seed_keys_the_missing_emitter() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let (_, library, extracted) = resolve_dirs();
    let (Some(library), Some(extracted)) = (library, extracted) else {
        eprintln!("[skip] save library or extracted disc not found");
        return;
    };
    let manifest =
        psx_ram_image::ScenarioManifest::from_path(repo().join("scripts/scenarios.toml"))
            .expect("scenario manifest");
    let rows = run_sweep(
        &manifest,
        &library,
        &extracted,
        Some("=garmel_zeto_defeat_pre_line,=minigame_fishing_retail_shore"),
        2,
    )
    .expect("sweep");
    let row = |label: &str| rows.iter().find(|r| r.label == label);
    let Some(garmel) = row("garmel_zeto_defeat_pre_line") else {
        eprintln!("[skip] garmel_zeto_defeat_pre_line not in the library");
        return;
    };
    assert_eq!(
        garmel.retail.cue_loop_sounds,
        Some(2),
        "{:?}",
        garmel.retail.cue_voices
    );
    let engine = garmel.engine.as_ref().expect("seeded");
    assert!(
        engine.sfx_loop_voices_peak >= 2,
        "the seated emitter keys both its voices: {}",
        garmel.detail.get("ambient").map_or("", String::as_str)
    );
    assert_eq!(garmel.channels.get("ambient"), Some(&1.0));
    if let Some(fish) = row("minigame_fishing_retail_shore") {
        assert_eq!(fish.retail.cue_voices.len(), 3);
        assert_eq!(fish.retail.cue_loop_sounds, Some(0));
        assert!(!fish.channels.contains_key("ambient"));
    }
}
