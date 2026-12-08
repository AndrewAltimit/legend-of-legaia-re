//! Disc-gated: the browser play page stages op `4C 81` draw tints on the
//! overworld landmarks and on field NPCs, off the same world tables the
//! native play-window reads (`World::object_draw_tints`,
//! `World::field_npc_draw_tint`).
//!
//! 1. A kingdom MAN's partition-0 records tint their landmark actors in
//!    their spawn prologue (map02's records 2.., black at a flag-picked
//!    blend). The overworld resolves its landmarks without binds, so the
//!    page used to key no landmark to a record and drew none of them tinted.
//! 2. `kor`'s NPC 12 runs `4C 81 .. 00 10 ..` in its own record: the page's
//!    per-NPC tint export carries it.
//! 3. `korb3`'s electric arc goes dark when the party uses a gate's stone and
//!    comes back on as it passes the band behind the gate (the engine side is
//!    `engine-session/tests/object_tint_one_store_disc.rs`).
//!
//! No Sony bytes are asserted. Skips + passes when `LEGAIA_DISC_BIN` is unset.

#![cfg(not(target_arch = "wasm32"))]

use legaia_web_play::runtime::LegaiaRuntime;

fn runtime() -> Option<LegaiaRuntime> {
    let disc = std::env::var("LEGAIA_DISC_BIN").ok()?;
    let bytes = std::fs::read(&disc).ok()?;
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(bytes, String::new()).ok()?;
    Some(rt)
}

#[test]
fn overworld_landmarks_carry_their_actor_tint() {
    let Some(mut rt) = runtime() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    rt.enter_field("map02").expect("enter map02");
    let tints = rt.field_placement_tints();
    assert!(!tints.is_empty(), "map02's landmark tints reach the page");
    let tinted = tints.chunks(4).filter(|c| c[3] > 0.0).count();
    let deco = rt.field_decoration_start() as usize;
    assert!(tinted > 0, "at least one landmark draws tinted");
    assert!(
        tints.chunks(4).skip(deco).all(|c| c[3] == 0.0),
        "a decoration has no actor to tint"
    );
    eprintln!("[ran] map02: {tinted} tinted landmark draws of {deco}");
}

#[test]
fn a_field_npc_tint_reaches_the_page() {
    let Some(mut rt) = runtime() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    rt.enter_field("kor").expect("enter kor");
    for _ in 0..30 {
        rt.tick_frame().expect("tick");
    }
    let tints = rt.play_npc_tints();
    let full = tints.chunks(4).filter(|c| c[3] >= 1.0).count();
    assert!(
        full > 0,
        "kor's black-tinted NPC carries its tint: {tints:?}"
    );
    assert!(
        rt.play_player_tint().is_empty(),
        "nothing tints the player on entry"
    );
    eprintln!("[ran] kor: {full} NPC(s) tinted at full blend");
}

/// Walked with the page's own pad: the stone P0[3] from the corridor beside
/// it, then through its gate over the band P2[5].
#[test]
fn a_gates_arc_goes_dark_and_comes_back_on_the_page() {
    use legaia_engine_system::input::PadButton;
    let Some(mut rt) = runtime() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    rt.enter_field("korb3").expect("enter korb3");
    let hold = |rt: &mut LegaiaRuntime, pad: u16, frames: usize| {
        for _ in 0..frames {
            rt.set_pad(pad);
            rt.tick_frame().expect("tick");
        }
    };
    let dark = |rt: &LegaiaRuntime| {
        let t = rt.field_placement_tints();
        t.chunks(4).filter(|c| c[3] >= 1.0).count()
    };
    // The arrival's lines, then the seat.
    let held = |rt: &LegaiaRuntime| {
        let w = &rt.debug_session().expect("session").host.world;
        w.dialogue_owns_input() || w.script_context_engages_player()
    };
    let mut free = 0;
    for t in 0..6000 {
        free = if held(&rt) { 0 } else { free + 1 };
        if free > 60 {
            break;
        }
        let press = free == 0 && t % 10 < 2;
        hold(&mut rt, if press { PadButton::Cross.mask() } else { 0 }, 1);
    }
    assert!(free > 60, "the arrival hands over the pad");
    assert!(rt.debug_seat_player(6064, 3888));
    assert_eq!(dark(&rt), 0, "every arc is lit");
    // Lean into the stone, press, and wait its record out.
    hold(&mut rt, PadButton::Left.mask() | PadButton::Up.mask(), 6);
    hold(&mut rt, 0, 4);
    hold(&mut rt, PadButton::Cross.mask(), 2);
    hold(&mut rt, 0, 90);
    assert_eq!(dark(&rt), 1, "the stone puts its arc out");
    assert!(rt.debug_seat_player(47 * 128 + 64, 29 * 128 + 64));
    hold(&mut rt, 0, 4);
    assert_eq!(dark(&rt), 1, "still out with the party in the gate");
    hold(&mut rt, PadButton::Down.mask(), 24);
    hold(&mut rt, 0, 30);
    assert!(
        rt.field_placement_tints().is_empty(),
        "the arc is back on behind the party"
    );
}
