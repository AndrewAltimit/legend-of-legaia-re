//! Disc-gated: under the widescreen UI layout the pause menu's Load screen
//! comes in where it settles.
//!
//! The Load / Save screen is placed whole by the Save group's rule
//! (`ui_layout::UiGroup::Save`). While the root menu's windows slide out it
//! shares the frame with them, and the window used to hand its tab, location
//! bar and pills to the menu's rules for those frames: they stood where the
//! menu's columns put them, at the menu's scale, and jumped to the screen's
//! place as the slide ended (and the pieces sliding in from past the stage
//! dropped the menu's scale for the press frame).
//!
//! What is pinned, at 1280x720 under Wide Large (the stage's scale for the
//! Save screen, the larger one for the root menu): each quad of the Load
//! screen's own art (a source rect the settled root menu never draws) stands,
//! on every frame of the slide, at an x the settled Load screen draws that
//! art at.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_shell::window::HeadlessPlayWindow;
use std::collections::{HashMap, HashSet};

const SURFACE: (u32, u32) = (1280, 720);
const TRIANGLE: u16 = 0x1000;
const DOWN: u16 = 0x0040;
const CROSS: u16 = 0x4000;

type Quad = ([i32; 4], [u32; 4]);

fn chrome(w: &HeadlessPlayWindow) -> Vec<Quad> {
    w.overlay_chrome_quads(SURFACE.0, SURFACE.1)
        .into_iter()
        .filter(|(d, _)| d[2] > 0 && d[3] > 0)
        .collect()
}

#[test]
fn native_wide_layout_load_screen_enters_in_place_or_skip() {
    let Some(disc) = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .filter(|d| std::path::Path::new(d).is_file())
    else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut w = HeadlessPlayWindow::open(std::path::Path::new(&disc), "town01").expect("open");
    w.set_widescreen(
        legaia_engine_camera::widescreen::ViewAspect::Wide16x9,
        legaia_engine_camera::widescreen::UiLayoutPreset::WideLarge,
    );
    for _ in 0..0x80 {
        w.display_frame(0, 1);
    }
    let press = |w: &mut HeadlessPlayWindow, pad: u16, settle: usize| {
        for _ in 0..4 {
            w.display_frame(pad, 1);
        }
        for _ in 0..settle {
            w.display_frame(0, 1);
        }
    };
    press(&mut w, TRIANGLE, 90);
    // The root list's sixth row is Load.
    for _ in 0..5 {
        press(&mut w, DOWN, 12);
    }
    let root: HashSet<[u32; 4]> = (0..8)
        .flat_map(|_| {
            w.display_frame(0, 1);
            chrome(&w)
        })
        .map(|(_, s)| s)
        .collect();
    assert!(!root.is_empty(), "the root menu draws its chrome");
    let mut slide = Vec::new();
    for f in 0..30 {
        w.display_frame(if f < 4 { CROSS } else { 0 }, 1);
        slide.push(chrome(&w));
    }
    // The settled Load screen: where each of its own pieces stands.
    let mut settled: HashMap<[u32; 4], HashSet<i32>> = HashMap::new();
    for _ in 0..40 {
        w.display_frame(0, 1);
        for (d, s) in chrome(&w) {
            settled.entry(s).or_default().insert(d[0]);
        }
    }
    let own: HashSet<[u32; 4]> = settled
        .keys()
        .filter(|s| !root.contains(*s))
        .copied()
        .collect();
    assert!(!own.is_empty(), "the Load screen draws art of its own");
    let mut strays = Vec::new();
    for (f, quads) in slide.iter().enumerate() {
        for (d, s) in quads {
            if own.contains(s) && !settled[s].contains(&d[0]) {
                strays.push((f, d[0], d[1]));
            }
        }
    }
    assert!(
        strays.is_empty(),
        "the Load screen's pieces stand apart from where it settles, (frame, x, y): {:?}",
        &strays[..strays.len().min(12)]
    );
}
