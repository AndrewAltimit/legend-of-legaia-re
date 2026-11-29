//! Disc-gated: both play hosts sound a pause-menu press on the same vsync,
//! retail's.
//!
//! Retail's menu screens read the edge word the frame before latched
//! (`FUN_8001822C` at the frame body's end): a cursor step reaches the picker
//! `FUN_801D688C` through the window kernel `FUN_80031D00`'s word three
//! vsyncs after the press, and its `0x21` is pushed then. No menu runs until
//! the open wipe spawns it, so a press under the wipe never sounds. A walk
//! film from `town01_field_card_boot` (Triangle, a Down under the wipe, a
//! Down on the root list) reads retail's ring: the open's `0x20`, no `0x21`
//! for the first Down, the second's three vsyncs on.
//!
//! The hosts key the blip themselves (`AudioDirector::queue_ui_cue`) off the
//! edge the menu reads (`BootSession::pause_menu_edge` after the slide gate):
//! the native window's `fire_menu_cues`, the page's `play_menu_edge_blip`.
//! Both are driven a vsync at a time on the same pad, with the retail pad
//! pipeline on (`WorldToggles::immediate_pad` off), and the menu cues their
//! directors fire (`AudioCommand::SfxDue`) are compared.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.
//!
//! REF: FUN_801D688C, FUN_80031D00, FUN_8001822C

use legaia_engine_session::audio_director::AudioCommand;
use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_web_play::runtime::LegaiaRuntime;

const TRIANGLE: u16 = 0x1000;
const DOWN: u16 = 0x0040;
const CURSOR: u16 = 0x21;

/// The commands folded in since `from`, and the new count.
fn new_commands<S: legaia_engine_audio::AudioSink>(
    s: &legaia_engine_session::BootSession<S>,
    from: u64,
) -> (Vec<AudioCommand>, u64) {
    let log = s.bgm.as_ref().expect("a director").commands();
    let n = log.count();
    let fresh = (n - from) as usize;
    let recent: Vec<AudioCommand> = log.recent().cloned().collect();
    let take = fresh.min(recent.len());
    (recent[recent.len() - take..].to_vec(), n)
}

fn pad_at(t: u32) -> u16 {
    [(10u32, 4u32, TRIANGLE), (24, 4, DOWN), (150, 4, DOWN)]
        .iter()
        .filter(|&&(s, n, _)| (s..s + n).contains(&t))
        .fold(0, |a, &(_, _, b)| a | b)
}

#[test]
fn both_hosts_sound_a_menu_cursor_step_on_retails_vsync() {
    let Some(disc) = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .filter(|d| std::path::Path::new(d).is_file())
    else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut w = HeadlessPlayWindow::open(std::path::Path::new(&disc), "town01").expect("open");
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(std::fs::read(&disc).expect("read disc"), String::new())
        .expect("load_disc");
    assert!(rt.debug_attach_audio(), "page audio director");
    rt.enter_field("town01").expect("enter_field");
    // Stand both through the scene load's post-load pad hold.
    for _ in 0..0x80 {
        w.display_frame(0, 1);
        rt.frame_ticks(1, 0, 0).expect("ticks");
    }
    w.session_mut().host.world.toggles.immediate_pad = false;
    rt.debug_session_mut()
        .expect("session")
        .host
        .world
        .toggles
        .immediate_pad = false;

    let mut native_from = new_commands(w.session(), 0).1;
    let mut page_from = new_commands(rt.debug_session().expect("session"), 0).1;
    let (mut native, mut page) = (Vec::new(), Vec::new());
    let mut prev = 0u16;
    for t in 0..200u32 {
        let pad = pad_at(t);
        w.display_frame(pad, 1);
        rt.frame_ticks(1, pad & !prev, pad).expect("ticks");
        prev = pad;
        let (n, at) = new_commands(w.session(), native_from);
        native_from = at;
        native.extend(n.iter().filter_map(|c| match c {
            AudioCommand::SfxDue(id) if *id == CURSOR => Some(t),
            _ => None,
        }));
        let (p, at) = new_commands(rt.debug_session().expect("session"), page_from);
        page_from = at;
        page.extend(p.iter().filter_map(|c| match c {
            AudioCommand::SfxDue(id) if *id == CURSOR => Some(t),
            _ => None,
        }));
    }
    eprintln!("[pause-blip] cursor blips: native {native:?}, page {page:?}");
    assert_eq!(native, page, "both hosts sound the step on one vsync");
    assert_eq!(
        native.len(),
        1,
        "the Down under the open wipe never sounds; the root list's does"
    );
    assert_eq!(
        native[0], 153,
        "the step sounds three vsyncs after its press, as retail's ring push"
    );
}
