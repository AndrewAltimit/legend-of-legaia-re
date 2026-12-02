//! Disc-gated: the overworld map display's place labels and compass letters
//! keep their projected place under the widescreen UI layout.
//!
//! The labels (`FUN_801CE850`: a name and its class-0 box on the place's
//! projected point) and the compass letters (on plates the screen-primitive
//! pass draws) ride the field message layer. Placed by the dialogue rules
//! as if they were message windows, Wide Large scaled them and both presets
//! moved them toward the frame's top and bottom edges: the labels left the
//! points they name and each letter left its plate. What is pinned, with
//! the display open on `map01` at 1280x720, 1920x1080 and 2560x1080: under
//! Wide and Wide Large the message layer's text and chrome are exactly the
//! Original layout's.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_camera::widescreen::{UiLayoutPreset, ViewAspect};
use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_engine_system::input::PadButton;

#[test]
fn native_wide_layout_map_display_labels_stay_projected_or_skip() {
    let Some(disc) = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .filter(|d| std::path::Path::new(d).is_file())
    else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut w = HeadlessPlayWindow::open(std::path::Path::new(&disc), "map01").expect("open");
    for _ in 0..120 {
        w.display_frame(0, 1);
    }
    w.display_frame(PadButton::L1.mask(), 1);
    for _ in 0..200 {
        w.display_frame(0, 1);
    }
    assert!(
        legaia_engine_screens::world_map_labels::map_display_up(&w.session_mut().host.world),
        "L1 opens the map display"
    );
    let mut failures = Vec::new();
    for (sw, sh) in [(1280, 720), (1920, 1080), (2560, 1080)] {
        let mut lists = Vec::new();
        for preset in [
            UiLayoutPreset::Original,
            UiLayoutPreset::Wide,
            UiLayoutPreset::WideLarge,
        ] {
            w.set_widescreen(ViewAspect::MatchWindow, preset);
            lists.push((
                preset,
                w.overlay_text_quads(sw, sh),
                w.overlay_chrome_quads(sw, sh),
            ));
        }
        let (_, text0, chrome0) = &lists[0];
        assert!(!text0.is_empty(), "the compass letters draw");
        for (preset, text, chrome) in &lists[1..] {
            if text != text0 || chrome != chrome0 {
                failures.push(format!(
                    "{preset:?} {sw}x{sh}: the map display's labels moved off their projected place"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
