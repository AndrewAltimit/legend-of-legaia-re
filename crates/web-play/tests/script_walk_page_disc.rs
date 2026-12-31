//! Disc-gated: *Walk in scenes* on the page.
//!
//! `noaru` `P2[29]` slides the player to the tree with op `0x41` over the
//! standing clip. The page walks him through it by default; with the option
//! off, and in retail mode, he keeps the standing clip.
//!
//! Skipped (passes) when `LEGAIA_DISC_BIN` is unset.

#![cfg(not(target_arch = "wasm32"))]

use legaia_web_play::runtime::LegaiaRuntime;

/// The beat's walk-on tile.
const TILE: (i16, i16) = (12224, 2112);

/// Ticks of the beat the player moved on, and those of them on the walk clip.
fn slide(rt: &mut LegaiaRuntime) -> (u32, u32) {
    rt.enter_field("noaru").expect("enter noaru");
    assert!(rt.debug_seat_player(TILE.0, TILE.1));
    assert!(rt.debug_play_record(2, 29), "noaru P2[29] resolves");
    let (mut moved, mut walked) = (0, 0);
    let mut last = None;
    for _ in 0..160 {
        let _ = rt.tick_frame();
        let w = &rt.scene_host.host_mut().unwrap().world;
        let m = &w.actors[usize::from(w.player_actor_slot.unwrap())].move_state;
        let at = (m.world_x, m.world_z);
        if last.replace(at).is_some_and(|l| l != at) {
            moved += 1;
            let anim = w.locomotion.player_anim.as_ref().expect("the clips");
            walked += u32::from(anim.playing_clip().1 == 0);
        }
    }
    (moved, walked)
}

#[test]
fn the_page_walks_a_scripted_slide() {
    let Ok(disc) = std::env::var("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    };
    let bytes = std::fs::read(disc).expect("the disc");
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(bytes, String::new()).expect("load");
    assert!(rt.script_walk(), "on by default");
    let on = slide(&mut rt);
    rt.set_script_walk(false);
    let off = slide(&mut rt);
    eprintln!("[ran] moved / walking: on {on:?}, off {off:?}");
    assert!(on.0 > 20 && off.0 > 20, "the beat moves him");
    assert!(on.1 > off.1 + 20, "he walks only with it on");
}
