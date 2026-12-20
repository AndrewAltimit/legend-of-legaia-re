//! Disc-gated: the native window's pause menu slides whole under the
//! widescreen UI layout, as the page's does (`web-play`'s
//! `pause_slide_wide_layout`).
//!
//! The window builds the same menu through its own overlay path
//! (`build_overlay_draws`: the pause chrome clipped by window,
//! `pause_menu::clip_to_stage_by_window`, placed, then cut where the
//! windows overlap in the frame, `pause_menu::occlude_placed`). Trimmed at
//! the stage before the layout moved it, a window sliding in showed the
//! trimmed part as a cutout inside the wide frame.
//!
//! What is pinned, under Wide Large at 1708x960, 1280x720 and 2560x1080,
//! opening the Items, Magic, Equip, Status and Load screens and backing out
//! of each (Load back out is the Save -> root direction): every chrome quad drawn mid-slide is either a whole piece (one a
//! settled frame draws) or trimmed only where another drawn quad covers the
//! part it lost, or past the surface's edge.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_shell::window::HeadlessPlayWindow;
use std::collections::HashSet;

const SURFACE: (u32, u32) = (1708, 960);
const TRIANGLE: u16 = 0x1000;
const DOWN: u16 = 0x0040;
const UP: u16 = 0x0010;
const CROSS: u16 = 0x4000;
const CIRCLE: u16 = 0x2000;

type Quad = ([i32; 4], [u32; 4]);

fn chrome(w: &HeadlessPlayWindow, surface: (u32, u32)) -> Vec<Quad> {
    w.overlay_chrome_quads(surface.0, surface.1)
        .into_iter()
        .filter(|(d, _)| d[2] > 0 && d[3] > 0)
        .collect()
}

/// Pixels a trimmed quad lost that no other quad covers, inside the surface
/// (to the 16:9 view's columns, whatever wider view the frame has).
/// A quad is trimmed when its source rect is no whole piece of `whole`; its
/// whole piece is the smallest that holds its source rect.
fn holes(frame: &[Quad], whole: &HashSet<[u32; 4]>, surface: (u32, u32)) -> i64 {
    let (w, h) = (surface.0 as i64, surface.1 as i64);
    // The 16:9 view's columns on the stage's whole-pixel rows: past them the
    // surface shows bars, and a piece on its way there is cut.
    let lines = h / 240 * 240;
    let bar = (w - lines * 16 / 9).max(0) / 2;
    let (view_l, view_r) = (bar, w - bar);
    let mut cover = vec![0u16; (w * h) as usize];
    for (d, _) in frame {
        let d = d.map(i64::from);
        for y in d[1].max(0)..(d[1] + d[3]).min(h) {
            for x in d[0].max(0)..(d[0] + d[2]).min(w) {
                cover[(y * w + x) as usize] += 1;
            }
        }
    }
    let mut lost = 0;
    for (d, s) in frame {
        if whole.contains(s) || s[2] == 0 || s[3] == 0 {
            continue;
        }
        let Some(piece) = whole
            .iter()
            .filter(|c| {
                c[0] <= s[0]
                    && c[1] <= s[1]
                    && c[0] + c[2] >= s[0] + s[2]
                    && c[1] + c[3] >= s[1] + s[3]
            })
            .min_by_key(|c| c[2] * c[3])
        else {
            continue;
        };
        let d = d.map(i64::from);
        let (kx, ky) = (d[2] as f64 / s[2] as f64, d[3] as f64 / s[3] as f64);
        let full = [
            (d[0] as f64 - f64::from(s[0] - piece[0]) * kx).round() as i64,
            (d[1] as f64 - f64::from(s[1] - piece[1]) * ky).round() as i64,
            (f64::from(piece[2]) * kx).round() as i64,
            (f64::from(piece[3]) * ky).round() as i64,
        ];
        for y in full[1].max(0)..(full[1] + full[3]).min(h) {
            for x in full[0].max(view_l)..(full[0] + full[2]).min(view_r) {
                let inside = x >= d[0] && x < d[0] + d[2] && y >= d[1] && y < d[1] + d[3];
                if !inside && cover[(y * w + x) as usize] == 0 {
                    lost += 1;
                }
            }
        }
    }
    lost
}

/// Open the root list's `row`th screen and back out, on a `surface` frame:
/// the failures, each `(screen, press, frame, pixels)`.
fn slide_failures(
    w: &mut HeadlessPlayWindow,
    surface: (u32, u32),
    row: usize,
    screen: &str,
) -> Vec<String> {
    let press = |w: &mut HeadlessPlayWindow, pad: u16, settle: usize| {
        for _ in 0..4 {
            w.display_frame(pad, 1);
        }
        for _ in 0..settle {
            w.display_frame(0, 1);
        }
    };
    for _ in 0..row {
        press(w, DOWN, 12);
    }
    let mut failures = Vec::new();
    for (pad, name) in [(CROSS, "open"), (CIRCLE, "back out")] {
        let mut settled: Vec<Vec<Quad>> = Vec::new();
        for _ in 0..12 {
            w.display_frame(0, 1);
            settled.push(chrome(w, surface));
        }
        let mut slide = Vec::new();
        for f in 0..30 {
            w.display_frame(if f < 4 { pad } else { 0 }, 1);
            slide.push(chrome(w, surface));
        }
        for _ in 0..30 {
            w.display_frame(0, 1);
            settled.push(chrome(w, surface));
        }
        let moving = slide.windows(2).filter(|p| p[0] != p[1]).count();
        assert!(
            moving >= 8,
            "{screen} {name}: the windows slide ({moving} frames)"
        );
        let whole: HashSet<[u32; 4]> = settled.iter().flatten().map(|(_, s)| *s).collect();
        let lost: Vec<(usize, i64)> = slide
            .iter()
            .enumerate()
            .map(|(f, q)| (f, holes(q, &whole, surface)))
            .filter(|&(_, n)| n > 16)
            .collect();
        // Until a window moves, the screen the press left stays whole (the
        // Load screen's leaves at once: an empty frame).
        let before: HashSet<Quad> = settled[11].iter().copied().collect();
        for (f, frame) in slide.iter().enumerate() {
            let some = !frame.is_empty() && frame.len() < before.len();
            if some && frame.iter().all(|q| before.contains(q)) {
                failures.push(format!(
                    "{screen} {name} {}x{}: frame {f} draws {} of the {} quads standing",
                    surface.0,
                    surface.1,
                    frame.len(),
                    before.len()
                ));
            }
        }
        if !lost.is_empty() {
            failures.push(format!(
                "{screen} {name} {}x{}: chrome lost mid-slide with nothing over it, (frame, pixels): {lost:?}",
                surface.0, surface.1
            ));
        }
    }
    // Back on the root list's first row.
    for _ in 0..row {
        press(w, UP, 12);
    }
    failures
}

#[test]
fn native_wide_layout_menu_windows_slide_whole_or_skip() {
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
    for _ in 0..4 {
        w.display_frame(TRIANGLE, 1);
    }
    for _ in 0..90 {
        w.display_frame(0, 1);
    }
    assert!(
        !chrome(&w, SURFACE).is_empty(),
        "the pause menu draws its chrome"
    );
    let mut failures = Vec::new();
    // Items, Magic, Equip (its main window over the item list's lower
    // span) and Status, each at 16:9 (the stage's scale at 720 lines, the
    // larger one at 960) and 21:9.
    for surface in [SURFACE, (1280, 720), (2560, 1080)] {
        for (row, screen) in [
            (0, "Items"),
            (1, "Magic"),
            (2, "Equip"),
            (3, "Status"),
            (5, "Load"),
        ] {
            failures.extend(slide_failures(&mut w, surface, row, screen));
        }
    }
    // A picture wide enough for the Items and Magic lists' second column:
    // the list then stands past the stage's right edge, where the windows of
    // the screen a press opens are parked.
    w.set_widescreen(
        legaia_engine_camera::widescreen::ViewAspect::Wide21x9,
        legaia_engine_camera::widescreen::UiLayoutPreset::WideLarge,
    );
    for (row, screen) in [(0, "Items"), (1, "Magic"), (2, "Equip")] {
        failures.extend(slide_failures(&mut w, (2240, 960), row, screen));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A window over the Items screen leaves the screen under it where it is:
/// the Incense confirm and the Hyper-Art book's notice open over both
/// columns, and the Door of Wind's list closes the tab. Placed with them, the
/// confirm pulled both columns inward, the notice was torn in two between the
/// columns, and the list without its tab drew everything an eighth larger.
#[test]
fn native_items_columns_hold_under_the_windows_over_them_or_skip() {
    let Some(disc) = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .filter(|d| std::path::Path::new(d).is_file())
    else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    const SURFACE: (u32, u32) = (1280, 720);
    // The command window's frame on that surface: up through all three.
    const COMMAND: [i32; 4] = [160, 108, 448, 270];
    const INCENSE: u8 = 0x8A;
    const DOOR_OF_WIND: u8 = 0x89;
    const FIRE_BOOK: u8 = 0x8F;
    for item in [INCENSE, DOOR_OF_WIND, FIRE_BOOK] {
        // Rim Elm's region shuts the Door of Wind; the overworld opens it.
        let scene = if item == DOOR_OF_WIND {
            "map01"
        } else {
            "town01"
        };
        let mut w = HeadlessPlayWindow::open(std::path::Path::new(&disc), scene).expect("open");
        w.set_widescreen(
            legaia_engine_camera::widescreen::ViewAspect::Wide16x9,
            legaia_engine_camera::widescreen::UiLayoutPreset::WideLarge,
        );
        let world = &mut w.session_mut().host.world;
        world.party.inventory.clear();
        world.grant_item_id(item, 1);
        let press = |w: &mut HeadlessPlayWindow, pad: u16, settle: usize| -> Vec<Vec<Quad>> {
            (0..4 + settle)
                .map(|f| {
                    w.display_frame(if f < 4 { pad } else { 0 }, 1);
                    chrome(w, SURFACE)
                })
                .collect()
        };
        press(&mut w, 0, 0x80);
        press(&mut w, TRIANGLE, 90);
        press(&mut w, CROSS, 40);
        let list = press(&mut w, CROSS, 40).pop().expect("a frame");
        let command: Vec<Quad> = list
            .iter()
            .copied()
            .filter(|(d, _)| {
                d[0] >= COMMAND[0]
                    && d[1] >= COMMAND[1]
                    && d[0] + d[2] <= COMMAND[2]
                    && d[1] + d[3] <= COMMAND[3]
            })
            .collect();
        assert!(command.len() > 8, "the command window draws: {command:?}");
        let mut presses = vec![press(&mut w, CROSS, 60)];
        if item == FIRE_BOOK {
            presses.push(press(&mut w, CROSS, 60));
        }
        let open = presses.last().and_then(|f| f.last()).cloned().unwrap();
        assert_ne!(open, list, "item {item:#x}: a window opens");
        presses.push(press(&mut w, CIRCLE, 60));
        for (p, frames) in presses.iter().enumerate() {
            for (f, frame) in frames.iter().enumerate() {
                let gone = command.iter().filter(|q| !frame.contains(q)).count();
                assert_eq!(
                    gone, 0,
                    "item {item:#x} press {p} frame {f}: the command window moved"
                );
            }
        }
        if item != DOOR_OF_WIND {
            // The window itself is one piece about the middle of the frame.
            let mut spans: Vec<(i32, i32)> = open
                .iter()
                .filter(|q| !list.contains(q) && q.0[3] > 0)
                .filter(|(d, _)| d[0] < 760 && d[0] + d[2] > 500)
                .map(|(d, _)| (d[0], d[0] + d[2]))
                .collect();
            spans.sort_unstable();
            let mut end = 500;
            for (x0, x1) in spans {
                assert!(x0 <= end, "item {item:#x}: a gap from {end} to {x0}");
                end = end.max(x1);
            }
            assert!(end >= 760, "item {item:#x}: the window ends at {end}");
        }
    }
}
