//! Disc-gated: a New Game's first scene loads over the title's VRAM on both
//! hosts. The native window keeps its own copy of the scene image and the
//! browser play page samples the scene host's; each must hold the title page's
//! CLUT on row 491, and nothing of the scene the host ran behind its title.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use std::path::Path;

use legaia_engine_scene::scene::title_vram;
use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_web_play::runtime::LegaiaRuntime;

use crate::native_new_game_save_continue::{PadLog, scratch_dir, title_pad};

fn row(v: &psx_tim::Vram, y: usize) -> Vec<u16> {
    (0..320).map(|x| v.pixel(x, y)).collect()
}

/// Rows 476..509 as lit texel counts, the opening's wide palette strip.
fn strip(v: &psx_tim::Vram) -> Vec<usize> {
    (476..510)
        .map(|y| row(v, y).iter().filter(|&&w| w != 0).count())
        .collect()
}

#[test]
fn a_new_game_carries_the_title_on_both_hosts() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let disc = Path::new(&disc);

    // `town01` stands behind the native title.
    let save_dir = scratch_dir("title-vram");
    let mut w = HeadlessPlayWindow::open_boot_ui_in(disc, "town01", None, &save_dir)
        .expect("open the boot-UI window");
    let title = title_vram(&w.session().host.index).expect("the title's pages");
    let mut log = PadLog::default();
    let mut frame = 0u32;
    while w.boot_ui_active() {
        assert!(frame < 6000, "the title never resolved");
        let pad = title_pad(&w, frame, 0);
        log.frame(&mut w, pad);
        frame += 1;
    }
    let native = w.field_vram().expect("the window's image");
    assert_eq!(row(native, 491), row(&title, 491), "the window's copy");
    let session = &w.session().host.resources.as_ref().expect("resources").vram;
    assert_eq!(row(session, 491), row(&title, 491), "the session's image");

    let mut rt = LegaiaRuntime::new();
    rt.load_disc(std::fs::read(disc).expect("read the disc"), String::new())
        .expect("load_disc");
    rt.enter_field("town01").expect("a scene behind the title");
    rt.play_new_game().expect("play_new_game");
    let page = psx_tim::Vram::from_raw(&rt.field_vram_bytes()).expect("the page's image");
    assert_eq!(row(&page, 491), row(&title, 491), "the page's image");

    assert_eq!(strip(native), strip(session), "window against session");
    assert_eq!(strip(native), strip(&page), "window against page");
}
