//! Disc-gated: over the pause menu, the window's start-up key line gives way
//! to the menu's own line in the same rows (a pack's Journal key), which it
//! printed over.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_engine_system::input::PadButton;
use std::path::Path;

/// Whether the key line shows over the field, then over the pause menu.
fn key_line(disc: &str, pack: bool) -> [bool; 2] {
    let mut w = HeadlessPlayWindow::open(Path::new(disc), "dolk").expect("open");
    if pack {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packs/sample");
        let files = legaia_expansion_format::read_files(Path::new(dir)).expect("read");
        let pack = legaia_expansion_format::ExpansionPack::from_files(&files).expect("parses");
        w.session_mut()
            .host
            .world
            .activate_expansion(std::sync::Arc::new(pack))
            .expect("activates");
    }
    w.display_frame(0, 60);
    let field = w.startup_line_shows();
    w.display_frame(PadButton::Start.mask(), 1);
    for _ in 0..120 {
        w.display_frame(0, 1);
    }
    assert!(w.boot_ui_active(), "the pause menu is up");
    [field, w.startup_line_shows()]
}

#[test]
fn the_start_up_line_stays_off_the_journal_hint() {
    let Ok(disc) = std::env::var("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    assert_eq!(key_line(&disc, false), [true, true]);
    assert_eq!(key_line(&disc, true), [true, false]);
}
