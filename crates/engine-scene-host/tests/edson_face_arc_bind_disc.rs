//! Disc-gated: a face-at leg reads a bind a scripted arc carries after that
//! frame's arc step.
//!
//! `edson` `P2[0]`, the credits' Soren camp, turns flat `8` onto flat `13`
//! over 150 frames (`CC 08 85 96 00 0D`) in the slice that sends flat `13`
//! from tile `(19, 56)` to `(11, 62)` on a 162-frame arc
//! (`C3 0D 0A 0B 3E ..`). The arc helper is a list-`0` node and flat `8`
//! ticks on the placements' list behind it, so the leg's terminal snap
//! reads the arc `75` game frames in: both retail credits states hold
//! `0x4FD` (`credits_edson_fullscreen_pcsx`, `credits_edson_panel_pcsx`).
//! Read a step behind, the snap lands on `0x4F9`.
//!
//! Skips without `LEGAIA_DISC_BIN` / `extracted/` (disc-gated convention).

use std::path::PathBuf;

use legaia_engine_scene_host::scene_host::SceneHost;

fn extracted_dir() -> Option<PathBuf> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return None;
    }
    for c in ["extracted", "../extracted", "../../extracted"] {
        let d = PathBuf::from(c);
        if d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists() {
            return Some(d);
        }
    }
    eprintln!("[skip] extracted/ missing");
    None
}

#[test]
fn edson_turns_its_villager_onto_the_arc_s_own_frame() {
    let Some(dir) = extracted_dir() else {
        return;
    };
    let mut host = SceneHost::open_extracted(&dir).expect("open the host");
    host.enter_field_scene("edson", 0).expect("enter the scene");
    let slot_of = |host: &SceneHost, id: u8| {
        let view = host.world.channel_view();
        legaia_engine_field::field_channels::resolve_target(view, id)
            .and_then(|ci| u8::try_from(view[ci].placement_index).ok())
    };
    // Run until flat 13 has landed on its drop's tile and the turn with it.
    let mut landed = None;
    for tick in 0..2400 {
        let _ = host.tick();
        let Some(bind) = slot_of(&host, 0x0D) else {
            continue;
        };
        if host.world.npcs.positions.get(&bind) == Some(&(1472, 8000)) {
            landed.get_or_insert(tick);
        }
        if landed.is_some_and(|at| tick > at + 60) {
            break;
        }
    }
    assert!(landed.is_some(), "flat 13 never landed on tile (11, 62)");
    let turner = slot_of(&host, 0x08).expect("flat 8 resolves");
    // The engine's heading word is retail's half a turn round.
    let heading = host
        .world
        .npcs
        .headings
        .get(&turner)
        .copied()
        .unwrap_or(0x800);
    let retail = (heading as u16).wrapping_sub(0x800) & 0x0FFF;
    assert!(
        (0x4FC..=0x4FD).contains(&retail),
        "flat 8 landed on {retail:#05x}, retail's turn on 0x4FD"
    );
}
