//! Disc-gated: when the browser play page's pause menu sounds a press.
//!
//! Retail's menu screens read the edge word the frame before latched
//! (`FUN_8001822C` at the frame body's end), so a confirm reaches the picker
//! `FUN_801D688C` two vsyncs after the press and a cursor step, read through
//! the window kernel `FUN_80031D00`'s word, three; the blip is pushed on that
//! frame. And no menu runs until the wipe spawns it, so a press under the
//! open wipe never sounds. The page keys the blip itself
//! (`play_menu_edge_blip`), off the edge the menu reads
//! (`BootSession::pause_menu_edge`, after the slide gate), as the native
//! window's `fire_menu_cues` does: in the retail-faithful mode a step lands
//! three vsyncs after the press, in the default at once.
//!
//! Drives the page's own frame path (`play_frame_ticks`, one tick a vsync,
//! as `play.html` calls it) from a Triangle on the field. Skips + passes
//! when `LEGAIA_DISC_BIN` is unset.
//!
//! REF: FUN_801D688C, FUN_80031D00, FUN_8001822C

#![cfg(not(target_arch = "wasm32"))]

use legaia_web_play::runtime::LegaiaRuntime;

const TRIANGLE: u16 = 0x1000;
const DOWN: u16 = 0x0040;

fn loaded_in_town(retail: bool) -> Option<LegaiaRuntime> {
    loaded_in("town01", retail)
}

fn loaded_in(scene: &str, retail: bool) -> Option<LegaiaRuntime> {
    let disc = std::env::var("LEGAIA_DISC_BIN").ok()?;
    let bytes = std::fs::read(&disc).ok()?;
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(bytes, String::new()).ok()?;
    rt.set_retail_mode(retail);
    rt.enter_field(scene).ok()?;
    // Stand through the scene load's post-load pad hold.
    for _ in 0..0x80 {
        let held = rt
            .debug_session()
            .is_some_and(|s| s.host.world.field_warp_words().1 != 0);
        if !held {
            break;
        }
        rt.play_frame_ticks(1, 0, 0).ok()?;
    }
    Some(rt)
}

fn queued(rt: &LegaiaRuntime) -> u64 {
    let v: serde_json::Value =
        serde_json::from_str(&rt.play_sfx_state_json()).expect("sfx state json");
    v["queued"].as_u64().unwrap_or(0)
}

/// Run `ticks` vsyncs of the page frame on a pad of `(start, len, button)`
/// presses; returns the ticks a cue was queued on, and the tick the menu's
/// wipe spawned it.
fn film(rt: &mut LegaiaRuntime, ticks: u32, presses: &[(u32, u32, u16)]) -> (Vec<u32>, u32) {
    let mut prev = 0u16;
    let mut cues = Vec::new();
    let mut spawned = None;
    for t in 0..ticks {
        let pad = presses
            .iter()
            .filter(|&&(s, n, _)| (s..s + n).contains(&t))
            .fold(0, |a, &(_, _, b)| a | b);
        let before = queued(rt);
        rt.play_frame_ticks(1, pad & !prev, pad).expect("frame");
        prev = pad;
        if queued(rt) > before {
            cues.push(t);
        }
        if spawned.is_none()
            && rt.play_menu_is_open()
            && rt
                .debug_session()
                .is_some_and(|s| s.pause_wipe().menu_spawned())
        {
            spawned = Some(t);
        }
    }
    (cues, spawned.expect("the wipe spawned the menu"))
}

#[test]
fn the_page_sounds_a_menu_press_on_the_pipeline_and_none_under_the_wipe() {
    for retail in [true, false] {
        let Some(mut rt) = loaded_in_town(retail) else {
            eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
            return;
        };
        // Triangle opens the menu; a Down under the open wipe; a Down on
        // the settled root list.
        let (cues, spawned) = film(
            &mut rt,
            200,
            &[(10, 4, TRIANGLE), (24, 4, DOWN), (150, 4, DOWN)],
        );
        eprintln!("[pause-blip] retail {retail}: spawned t{spawned}, cues {cues:?}");
        assert!(rt.play_menu_is_open(), "the menu stays up");
        assert!(spawned > 24, "the Down at 24 lands under the open wipe");
        assert!(spawned < 150, "the menu is up for the second Down");
        let open = cues.iter().filter(|&&t| t < spawned).count();
        assert_eq!(
            open, 1,
            "under the wipe only the open's confirm sounds, never the Down (cues {cues:?})"
        );
        let step: Vec<u32> = cues.iter().copied().filter(|&t| t >= 150).collect();
        let want = if retail { 153 } else { 150 };
        assert_eq!(
            step,
            vec![want],
            "the root list's Down sounds {} vsyncs after the press",
            want - 150
        );
    }
}

/// The Cross on a card port sounds, though the same press starts the card
/// check: the menu's blip is asked for ahead of the step, as
/// `BootSession` and the window ask it. The check itself reads no pad, so a
/// Cross over "Now checking" is silent.
#[test]
fn the_page_sounds_the_press_on_a_card_port_and_none_over_the_check() {
    const CROSS: u16 = 0x4000;
    let Some(mut rt) = loaded_in("map01", false) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    rt.insert_card(
        0,
        legaia_web_play::cards::formatted_memory_card(),
        "blank".into(),
    )
    .expect("card");
    // Six Downs reach Save, a Cross opens it, a Cross takes the port, a Cross
    // falls on the check.
    let mut presses = vec![(10, 4, TRIANGLE)];
    presses.extend((0..6).map(|i| (150 + i * 15, 4, DOWN)));
    presses.extend([(260, 4, CROSS), (350, 4, CROSS), (380, 4, CROSS)]);
    let (cues, _) = film(&mut rt, 400, &presses);
    eprintln!("[card-port] cues {cues:?}");
    let late: Vec<u32> = cues.into_iter().filter(|&t| t >= 260).collect();
    assert_eq!(late, vec![260, 350]);
}
