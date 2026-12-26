//! Disc-gated: what the loading window takes from the player.
//!
//! A failed load stands until a press takes it back to the title, and a
//! controller's press is one. Until then no hotkey reaches the scene behind
//! the window, and closing the program asks nothing: the question would be
//! drawn under it.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_engine_system::input::PadButton;

fn failed_window() -> Option<HeadlessPlayWindow> {
    let Some(disc) = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .filter(|d| std::path::Path::new(d).is_file())
    else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return None;
    };
    let mut w = HeadlessPlayWindow::open(std::path::Path::new(&disc), "town01").expect("open");
    for _ in 0..10 {
        w.frame_after(std::time::Duration::from_micros(16_667));
    }
    w.fail_load("a reason");
    // A press held over from before it, and its first half second, are not
    // the answer to it.
    for _ in 0..40 {
        assert!(w.load_screen_frame(), "it stays up by itself");
    }
    Some(w)
}

#[test]
fn a_controller_press_closes_a_failed_load_or_skip() {
    let Some(mut w) = failed_window() else { return };
    w.set_controller(PadButton::Cross.mask());
    assert!(!w.load_screen_frame(), "the press closes it");
    assert!(w.boot_ui_active(), "on the title");
}

#[test]
fn a_key_press_closes_a_failed_load_or_skip() {
    let Some(mut w) = failed_window() else { return };
    assert!(w.press_key("Z"));
    assert!(!w.load_screen_frame());
    assert!(w.boot_ui_active());
}

#[test]
fn nothing_reaches_the_scene_behind_the_window_or_skip() {
    let Some(mut w) = failed_window() else { return };
    assert!(
        w.quick_save().is_err(),
        "no quick save of a game not loaded"
    );
    let before = w.session().host.world.name_entry_active();
    assert!(w.press_key("Ctrl+KeyN"));
    assert_eq!(w.session().host.world.name_entry_active(), before);
    assert!(w.close_request(), "the first close closes");
}

/// The music on when the loading window comes up plays on under it: its frames
/// run no tick, and the mix took that for a window that draws none.
#[test]
fn the_music_plays_on_under_the_window_or_skip() {
    use legaia_engine_audio::AudioSink as _;
    let Some(mut w) = failed_window() else { return };
    let mut heard = |frames: u32| {
        let mut loud = 0;
        for _ in 0..frames {
            assert!(w.load_screen_frame());
            let out = w.session().audio.as_ref().expect("audio");
            loud += out.with_core(|s| (0..735).filter(|_| s.next_frame() != (0, 0)).count());
        }
        loud
    };
    // town01's track, a second and a half in and three seconds on.
    assert!(heard(90) > 0);
    assert!(heard(90) > 40 * 735, "silent under the window");
}
