//! Disc-gated: closing the play window during a game asks first, as `Esc`
//! does and as the play page asks before a tab close (`beforeunload`).
//!
//! The first close request (the title bar's close, `Alt+F4`) arms a prompt
//! the HUD shows; a second inside the confirm window closes.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_shell::window::HeadlessPlayWindow;

#[test]
fn closing_mid_game_asks_once_then_closes_or_skip() {
    let Some(disc) = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .filter(|d| std::path::Path::new(d).is_file())
    else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut w = HeadlessPlayWindow::open(std::path::Path::new(&disc), "town01").expect("open");
    for _ in 0..10 {
        w.display_frame(0, 1);
    }
    assert!(
        !w.close_request(),
        "the first close during a game only asks"
    );
    assert!(w.close_request(), "a second one closes");
}

/// A window still on its first loading screen has run nothing: one close
/// closes it, where the question would stand behind the loading picture.
#[test]
fn a_window_that_has_run_nothing_closes_at_once() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        return;
    };
    let dir = tempfile::tempdir().expect("tempdir");
    let mut w = HeadlessPlayWindow::open_in(std::path::Path::new(&disc), "town01", dir.path())
        .expect("open");
    assert_eq!(w.session().frames, 0);
    assert!(w.close_request());
}
