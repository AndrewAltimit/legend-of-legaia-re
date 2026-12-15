//! Disc-gated: Rogue's Tower (`rugi`) flickers between its brick walls and a
//! rock-and-purple-flame look on a 600-vsync clock, through its ambient tree's
//! `MOVE_IMAGE` palette steps.
//!
//! The walls' 4-bit textures carry both looks; which one shows is CLUT row
//! `508`'s palette 0. Prescript record 34 (installed by `P1[1]`'s `34 30 00`,
//! armed by system flag `0x594`) waits 600 vsyncs, steps palettes `2..15` of
//! the row onto palette 0 (`MoveImage (x, 508, 16, 2) -> (0, 508)`), raises
//! `0x462` for the rock hold, then steps back down and clears it. A retail
//! battle state saved inside the hold (`battle_menu_rugi_barra_retail`)
//! reads `0x462` set and the row's palette 0 equal to its palette 11.
//!
//! Skips silently when `extracted/` or `LEGAIA_DISC_BIN` is missing.

use legaia_engine_scene_host::scene_host::SceneHost;
use std::path::PathBuf;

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
    eprintln!("[skip] extracted/ missing - run `legaia-extract` first");
    None
}

/// The flicker's arming flag and its rock-hold flag.
const ARMED: u16 = 0x594;
const ROCK_HOLD: u16 = 0x462;

fn palette(host: &SceneHost, x0: usize) -> Vec<u16> {
    let vram = &host.resources.as_ref().expect("resources").vram;
    (x0..x0 + 16).map(|x| vram.pixel(x, 508)).collect()
}

#[test]
fn rugi_walls_flicker_to_rock_on_the_600_vsync_clock() {
    let Some(ex) = extracted_dir() else { return };
    let mut host = SceneHost::open_extracted(&ex).expect("open");
    host.world.system_flag_set(ARMED);
    host.enter_field_scene("rugi", 0).expect("enter rugi");
    let brick = palette(&host, 0);
    let rock = palette(&host, 176);
    assert_ne!(brick, rock, "the two looks are different palettes");

    let mut rock_at = None;
    let mut brick_again_at = None;
    for tick in 0..1200u32 {
        host.tick().expect("tick");
        let _ = host.step_headless_frame_tail();
        let now = palette(&host, 0);
        if rock_at.is_none() && now == rock {
            assert!(host.world.system_flag_test(ROCK_HOLD) || tick < 700);
            rock_at = Some(tick);
        }
        if rock_at.is_some() && brick_again_at.is_none() && now == brick {
            assert!(
                !host.world.system_flag_test(ROCK_HOLD),
                "the hold flag drops with the look"
            );
            brick_again_at = Some(tick);
        }
    }
    let rock_at = rock_at.expect("the walls never turned to rock");
    let back = brick_again_at.expect("the walls never came back to brick");
    eprintln!("[rugi] rock from tick {rock_at}, brick again at {back}");
    assert!(
        (600..700).contains(&rock_at),
        "rock lands after the 600-vsync wait"
    );
    assert!(
        back > rock_at + 100,
        "the rock look holds through its loops"
    );
}
