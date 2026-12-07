//! Disc-gated: a door's field init holds longer where the destination
//! streams a pack the floor cannot hide.
//!
//! The init reads the scene block's `+4` entry when the asset table carries a
//! `Flag(0x14)` / `Flag(0x0A)` descriptor (`FUN_8002541C`, `0x801D6C18`),
//! before its `0x7E`-vsync floor test. Cycle-stamped on PCSX-Redux, `map01`
//! -> `town01` (`s2_rimelm_town01`) spends `86` vsyncs in that read
//! (town01's `180`-sector pack) and holds mode `2` for `256` vsyncs, where
//! `tunnela` -> `rayman2`, with no pack and the same step, holds `241`.
//! `doman`'s and `balden2`'s packs are read under the floor.
//!
//! Skips (and passes) when `LEGAIA_DISC_BIN` or `extracted/` is missing.

use std::path::PathBuf;

use legaia_engine_scene::scene::Scene;
use legaia_engine_scene_host::scene_host::{SceneHost, streamed_pack_read_vsyncs};
use legaia_engine_system::mode_entry_init::{DoorFieldInit, door_field_init_mode2_vsyncs};

fn extracted_dir() -> Option<PathBuf> {
    ["extracted", "../../extracted"]
        .into_iter()
        .map(PathBuf::from)
        .find(|p| p.join("PROT.DAT").exists() && p.join("CDNAME.TXT").exists())
}

#[test]
fn the_door_hold_follows_the_destinations_streamed_pack() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing");
        return;
    };
    let host = SceneHost::open_extracted(&extracted).expect("open SceneHost");
    let pack = |name: &str| {
        let scene = Scene::load(&host.index, name).expect(name);
        streamed_pack_read_vsyncs(&host.index, &scene)
    };
    // The measured mode-2 vsyncs (PCSX-Redux door hops, per vsync): the
    // door's music, the outgoing source and the departing frame's step.
    for (scene, keeps_music, source_open, step, measured) in [
        ("town01", false, true, 2, 256),
        ("rayman2", false, true, 2, 241),
        ("jagaroom", false, true, 2, 241),
        ("doman", false, true, 3, 242),
        ("rugi", false, false, 3, 240),
        ("balden2", true, true, 2, 184),
        ("son", true, true, 3, 185),
    ] {
        let got = door_field_init_mode2_vsyncs(DoorFieldInit {
            keeps_music,
            source_open,
            departure_step: step,
            pack_read_vsyncs: pack(scene),
            player_pack_read: false,
            seeking: false,
        });
        assert_eq!(got, measured, "{scene}");
    }
    assert!(pack("town01") > 80, "town01 streams its 180-sector pack");
    assert_eq!(pack("stone"), 0, "stone streams no pack");
}
