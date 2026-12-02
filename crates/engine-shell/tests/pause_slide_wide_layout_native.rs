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
//! What is pinned, at 16:9 under Wide Large, opening the Status screen and
//! backing out: every chrome quad drawn mid-slide is either a whole piece
//! (one a settled frame draws) or trimmed only where another drawn quad
//! covers the part it lost, or past the surface's edge.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_shell::window::HeadlessPlayWindow;
use std::collections::HashSet;

const SURFACE: (u32, u32) = (1708, 960);
const TRIANGLE: u16 = 0x1000;
const DOWN: u16 = 0x0040;
const CROSS: u16 = 0x4000;
const CIRCLE: u16 = 0x2000;

type Quad = ([i32; 4], [u32; 4]);

fn chrome(w: &HeadlessPlayWindow) -> Vec<Quad> {
    w.overlay_chrome_quads(SURFACE.0, SURFACE.1)
        .into_iter()
        .filter(|(d, _)| d[2] > 0 && d[3] > 0)
        .collect()
}

/// Pixels a trimmed quad lost that no other quad covers, inside the surface.
/// A quad is trimmed when its source rect is no whole piece of `whole`; its
/// whole piece is the smallest that holds its source rect.
fn holes(frame: &[Quad], whole: &HashSet<[u32; 4]>) -> i64 {
    let (w, h) = (SURFACE.0 as i64, SURFACE.1 as i64);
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
            for x in full[0].max(0)..(full[0] + full[2]).min(w) {
                let inside = x >= d[0] && x < d[0] + d[2] && y >= d[1] && y < d[1] + d[3];
                if !inside && cover[(y * w + x) as usize] == 0 {
                    lost += 1;
                }
            }
        }
    }
    lost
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
    let press = |w: &mut HeadlessPlayWindow, pad: u16, settle: usize| {
        for _ in 0..4 {
            w.display_frame(pad, 1);
        }
        for _ in 0..settle {
            w.display_frame(0, 1);
        }
    };
    press(&mut w, TRIANGLE, 90);
    assert!(!chrome(&w).is_empty(), "the pause menu draws its chrome");
    // The root list's fourth row is Status; then back out to the root.
    for _ in 0..3 {
        press(&mut w, DOWN, 12);
    }
    for (pad, name) in [(CROSS, "open Status"), (CIRCLE, "back out")] {
        let mut settled: Vec<Vec<Quad>> = Vec::new();
        for _ in 0..12 {
            w.display_frame(0, 1);
            settled.push(chrome(&w));
        }
        let mut slide = Vec::new();
        for f in 0..30 {
            w.display_frame(if f < 4 { pad } else { 0 }, 1);
            slide.push(chrome(&w));
        }
        for _ in 0..30 {
            w.display_frame(0, 1);
            settled.push(chrome(&w));
        }
        let moving = slide.windows(2).filter(|p| p[0] != p[1]).count();
        assert!(moving >= 8, "{name}: the windows slide ({moving} frames)");
        let whole: HashSet<[u32; 4]> = settled.iter().flatten().map(|(_, s)| *s).collect();
        let lost: Vec<(usize, i64)> = slide
            .iter()
            .enumerate()
            .map(|(f, q)| (f, holes(q, &whole)))
            .filter(|&(_, n)| n > 16)
            .collect();
        assert!(
            lost.is_empty(),
            "{name}: chrome lost mid-slide with nothing over it, (frame, pixels): {lost:?}"
        );
    }
}
