//! Disc-gated: a button let go and pressed again between two frames of the
//! desktop window is a press of its own, from a key and from a controller.
//! The game compares the pad's levels, so one tick has to read the button up.
//! The play page's rows are `crates/web-play/tests/page_pad_taps.rs`.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_engine_system::input::PadButton;

#[test]
fn a_repress_within_one_frame_reaches_the_game_or_skip() {
    let Some(disc) = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .filter(|d| std::path::Path::new(d).is_file())
    else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut w = HeadlessPlayWindow::open(std::path::Path::new(&disc), "town01").expect("open");
    for _ in 0..30 {
        w.input_frame(1);
    }
    // Square opens nothing in the field, so the word is all that moves.
    let square = PadButton::Square.mask();
    let key = w
        .mapping_mut()
        .bindings
        .iter()
        .find(|(_, b)| *b == "Square")
        .map(|(k, _)| k.clone())
        .expect("a key for Square");
    let word = |w: &mut HeadlessPlayWindow, ticks| w.input_frame(ticks) & square;

    assert!(w.key(&key, true));
    assert_eq!(word(&mut w, 1), square, "the key is down");
    assert!(w.key(&key, false));
    assert!(w.key(&key, true));
    assert_eq!(
        word(&mut w, 0),
        square,
        "a redraw without a tick moves nothing"
    );
    assert_eq!(word(&mut w, 2), 0, "both ticks of the frame read it up");
    assert_eq!(
        word(&mut w, 1),
        square,
        "and the next frame reads the press"
    );
    assert_eq!(word(&mut w, 1), square, "still held");
    // The system's auto-repeat is no press.
    assert!(w.key(&key, true));
    assert_eq!(word(&mut w, 1), square);
    assert!(w.key(&key, false));
    assert_eq!(word(&mut w, 1), 0, "let go");

    // The controller's Square, the left face button.
    w.set_controller_buttons(1 << 2, (0.0, 0.0));
    assert_eq!(word(&mut w, 1), square);
    w.repress_controller_buttons(1 << 2);
    assert_eq!(word(&mut w, 1), 0, "up for a frame");
    assert_eq!(word(&mut w, 1), square, "then pressed");
    // The same button on a second device joins the press.
    assert!(w.key(&key, true));
    assert_eq!(word(&mut w, 1), square, "no second press");
    assert!(w.key(&key, false));
    assert_eq!(word(&mut w, 1), square, "the controller still holds it");
}
