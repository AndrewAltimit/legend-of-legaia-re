//! Disc-gated: a player mashing through the title does not begin a run on
//! the New Game rules screen, however late the presses arrive, and one who
//! answers the screen is not held up
//! (`legaia_engine_session::screen_gate`, through the window's own frame
//! path).
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_session::screen_gate::{DECISION_QUIET_TICKS, MASHING_QUIET_TICKS, SEEN_TICKS};
use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_engine_system::input::PadButton;
use legaia_engine_title::title::TitlePhase;

const START: u16 = PadButton::Start.mask();
const CROSS: u16 = PadButton::Cross.mask();
const DOWN: u16 = PadButton::Down.mask();

/// A window at the title, its gates closing as a player's do.
fn player_window() -> Option<HeadlessPlayWindow> {
    let Some(disc) = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .filter(|d| std::path::Path::new(d).is_file())
    else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return None;
    };
    let mut w = HeadlessPlayWindow::open_boot_ui(std::path::Path::new(&disc), "town01", None)
        .expect("open");
    w.gate_as_player();
    Some(w)
}

/// Mash `button` from the logos on until the rules screen comes up.
fn mash_to_rules(w: &mut HeadlessPlayWindow, button: u16) {
    for f in 0..6000 {
        if w.run_rules_up() {
            return;
        }
        w.display_frame(if f % 10 < 3 { button } else { 0 }, 1);
    }
    panic!("the rules screen never opened");
}

fn idle(w: &mut HeadlessPlayWindow, ticks: u32) {
    for _ in 0..ticks {
        w.display_frame(0, 1);
    }
}

#[test]
fn mashing_does_not_begin_a_run_or_skip() {
    let Some(mut w) = player_window() else { return };
    for button in [START, CROSS] {
        mash_to_rules(&mut w, button);
        for f in 0..1200 {
            w.display_frame(if f % 10 < 3 { button } else { 0 }, 1);
            assert!(w.run_rules_up(), "begun by mashing, frame {f}");
        }
        idle(&mut w, MASHING_QUIET_TICKS);
        assert!(w.takes_presses());
        // Back to the title for the other button.
        w.display_frame(PadButton::Circle.mask(), 1);
        assert!(!w.run_rules_up(), "Circle backs out");
        assert!(w.front_end().is_some());
        idle(&mut w, SEEN_TICKS);
    }
}

/// The key hint gives way to why nothing happens, and comes back.
#[test]
fn a_mashed_rules_screen_says_what_it_waits_for_or_skip() {
    let Some(mut w) = player_window() else { return };
    mash_to_rules(&mut w, START);
    for f in 0..60 {
        w.display_frame(if f % 10 < 3 { START } else { 0 }, 1);
    }
    assert!(w.rules_hint_held().is_some_and(|h| !h.is_empty()));
    idle(&mut w, MASHING_QUIET_TICKS + 1);
    assert_eq!(w.rules_hint_held(), None);
}

/// The window system hands over the presses of a blocked frame after it.
#[test]
fn presses_queued_behind_a_slow_open_do_nothing_or_skip() {
    let Some(mut w) = player_window() else { return };
    mash_to_rules(&mut w, START);
    w.display_frame(0, 4);
    for _ in 0..3 {
        assert!(w.press_key("Enter"));
        w.display_frame(0, 4);
        assert!(w.run_rules_up(), "a queued press began the run");
    }
}

#[test]
fn a_controller_button_held_across_the_open_does_nothing_or_skip() {
    let Some(mut w) = player_window() else { return };
    mash_to_rules(&mut w, START);
    w.set_controller(CROSS);
    for _ in 0..300 {
        w.controller_frame(0, 1);
        assert!(w.run_rules_up());
    }
}

#[test]
fn a_deliberate_press_begins_the_run_or_skip() {
    let Some(mut w) = player_window() else { return };
    mash_to_rules(&mut w, START);
    idle(&mut w, DECISION_QUIET_TICKS);
    w.display_frame(START, 1);
    assert!(!w.run_rules_up(), "one press begins the run");
}

/// Both hands on the pad: directions between the presses of Start.
#[test]
fn mashing_the_directions_too_does_not_begin_a_run_or_skip() {
    let Some(mut w) = player_window() else { return };
    mash_to_rules(&mut w, START);
    for f in 0..1200 {
        let button = if f / 10 % 2 == 0 { DOWN } else { START };
        w.display_frame(if f % 10 < 3 { button } else { 0 }, 1);
        assert!(w.run_rules_up(), "begun by mashing, frame {f}");
    }
    idle(&mut w, MASHING_QUIET_TICKS);
    w.display_frame(START, 1);
    assert!(!w.run_rules_up(), "one press begins the run");
}

/// The rules and the title's Options are 2D: on a first start they do not
/// wait for the scene's pipelines, which take the driver many seconds.
#[test]
fn the_front_ends_screens_wait_for_the_2d_pipelines_only_or_skip() {
    let Some(mut w) = player_window() else { return };
    assert!(w.waits_for_2d_only(), "the logos");
    mash_to_rules(&mut w, START);
    assert!(w.waits_for_2d_only(), "the rules screen");
    idle(&mut w, DECISION_QUIET_TICKS);
    w.display_frame(PadButton::Circle.mask(), 1);
    // The title again, and down to Options.
    for row in [DOWN, DOWN, CROSS] {
        idle(&mut w, 8);
        while !w
            .front_end()
            .and_then(|f| f.title_session())
            .is_some_and(|t| matches!(t.phase(), TitlePhase::MainMenu { .. }))
        {
            idle(&mut w, 1);
        }
        w.display_frame(row, 1);
    }
    assert!(w.front_end().is_none(), "Options is up");
    assert!(w.waits_for_2d_only(), "the title's Options");
}

/// Queued presses after Continue do not pick a card or a save.
#[test]
fn presses_queued_behind_continue_do_nothing_or_skip() {
    let Some(mut w) = player_window() else { return };
    mash_to_rules(&mut w, START);
    idle(&mut w, DECISION_QUIET_TICKS);
    w.display_frame(PadButton::Circle.mask(), 1);
    for _ in 0..600 {
        let phase = w
            .front_end()
            .and_then(|f| f.title_session())
            .map(|t| t.phase());
        let press = match phase {
            Some(TitlePhase::MainMenu { cursor: 1 }) => CROSS,
            Some(TitlePhase::MainMenu { .. }) => DOWN,
            Some(_) => START,
            None => break,
        };
        w.display_frame(press, 1);
        if w.continue_screen().is_some() {
            break;
        }
        idle(&mut w, 7);
    }
    let before = w.save_select_phase();
    assert!(w.continue_screen().is_some());
    w.display_frame(CROSS, 0);
    assert!(!w.takes_presses());
    w.display_frame(PadButton::Circle.mask(), 4);
    assert!(w.continue_screen().is_some(), "a queued Circle backed out");
    assert_eq!(
        w.save_select_phase().as_ref().map(std::mem::discriminant),
        before.as_ref().map(std::mem::discriminant)
    );
}
