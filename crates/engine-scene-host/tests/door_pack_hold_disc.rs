//! Disc-gated: a door's field init holds longer where the destination
//! streams a pack the floor cannot hide.
//!
//! The init reads the scene block's `+4` entry when the asset table carries a
//! `Flag(0x14)` / `Flag(0x0A)` descriptor (`FUN_8002541C`, `0x801D6C18`),
//! before its `0x7E`-vsync floor test, beside the walk of its main entry and,
//! where the door crosses a kingdom world map's edge, a read of the other
//! field-menu overlay (`FUN_80025BA0`). Cycle-stamped on PCSX-Redux, `map01`
//! -> `town01` (`s2_rimelm_town01`) spends `86` vsyncs in the pack (town01's
//! `180`-sector pack), reads the overlay and holds mode `2` for `256`
//! vsyncs, where `uru` -> `urudre1` (`uru_field_run`), its `168`-sector pack
//! read under the floor, and `tunnela` -> `rayman2`, with no pack, hold
//! `241` on the same step. `doman`'s and `balden2`'s packs are read under
//! the floor.
//!
//! Skips (and passes) when `LEGAIA_DISC_BIN` or `extracted/` is missing.

use std::path::PathBuf;

use legaia_engine_scene::scene::Scene;
use legaia_engine_scene_host::scene_host::{
    SceneHost, main_entry_decode_steps, streamed_pack_read_vsyncs, streamed_pack_walk_cycles,
};
use legaia_engine_system::mode_entry_init::{
    DoorFieldInit, PcsxReturnReads, door_field_init_mode2_vsyncs,
};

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
    let walk = |name: &str| {
        let scene = Scene::load(&host.index, name).expect(name);
        streamed_pack_walk_cycles(&host.index, &scene)
    };
    let decode = |name: &str| {
        let (start, _) = host.index.block_range_extraction(name).expect(name);
        main_entry_decode_steps(&host.index, start + 3)
    };
    // The measured mode-2 vsyncs (PCSX-Redux door hops, per vsync): the
    // door's music, the outgoing source, the departing frame's step and
    // whether it crosses a world map's edge.
    for (scene, keeps_music, source_open, step, swap, measured) in [
        ("town01", false, true, 2, true, 256),
        ("urudre1", false, true, 2, false, 241),
        ("rayman2", false, true, 2, false, 241),
        ("jagaroom", false, true, 2, false, 241),
        ("doman", false, true, 3, false, 242),
        ("rugi", false, false, 3, false, 240),
        ("balden2", true, true, 2, false, 184),
        ("son", true, true, 3, true, 185),
        // Its mesh pack's walk is most of nine vsyncs past the read.
        ("nilboa", false, true, 3, true, 271),
    ] {
        let got = door_field_init_mode2_vsyncs(DoorFieldInit {
            keeps_music,
            source_open,
            departure_step: step,
            pack_read_vsyncs: pack(scene),
            pack_walk_cycles: walk(scene),
            decode_steps: decode(scene),
            overlay_swap: swap,
            player_pack_read: false,
            player_pack_seek: None,
            field_overlay_read: false,
            block_read_vsyncs: 0,
            seeking: false,
            pcsx: None,
        });
        assert_eq!(got, measured, "{scene}");
    }
    // Out of a movie the init reads the scene's main entry itself, ahead of
    // its counter zero, and the player pack and the field-menu overlay again:
    // `garmel` -> `map01`, `town01` -> `town0b`.
    let block = |name: &str| {
        let (start, _) = host.index.block_range_extraction(name).expect(name);
        let entry = &host.index.entries()[start as usize + 3];
        legaia_engine_field::scene_transition_actor::chunk_stream_vsyncs(entry.size_sectors)
    };
    let read = |name: &str, at: usize| {
        let (start, _) = host.index.block_range_extraction(name).expect(name);
        let entry = &host.index.entries()[start as usize + at];
        legaia_engine_battle_vm::battle_cd_drive::pcsx_read_vsyncs_milli(entry.size_sectors)
    };
    for (scene, keeps_music, source_open, measured) in
        [("map01", false, true, 391), ("town0b", true, true, 339)]
    {
        let got = door_field_init_mode2_vsyncs(DoorFieldInit {
            keeps_music,
            source_open,
            departure_step: 2,
            pack_read_vsyncs: pack(scene),
            pack_walk_cycles: walk(scene),
            decode_steps: decode(scene),
            overlay_swap: true,
            player_pack_read: true,
            player_pack_seek: None,
            field_overlay_read: true,
            block_read_vsyncs: block(scene),
            seeking: false,
            pcsx: Some(PcsxReturnReads {
                block: read(scene, 3),
                pack: if pack(scene) > 0 { read(scene, 4) } else { 0 },
            }),
        });
        assert_eq!(got, measured, "{scene}");
    }
    assert!(pack("town01") > 80, "town01 streams its 180-sector pack");
    assert_eq!(pack("stone"), 0, "stone streams no pack");
}
