//! Disc-gated: the gold shop's windows slide whole under the widescreen UI
//! layout, as the pause menu's do (`pause_slide_wide_layout_native`).
//!
//! The shop family is placed by window (`ui_layout::UiGroup::Shop`, the
//! pause menu's two columns). What is pinned, under Wide Large at 1708x960,
//! 1280x720 and 2560x1080, opening Bylon's first shop's Buy list and backing
//! out to its command row: every chrome quad drawn mid-slide is a whole piece
//! (one a settled frame draws) or trimmed only where another drawn quad
//! covers the part it lost, or past the surface's edge.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_shell::window::HeadlessPlayWindow;
use std::collections::HashSet;

const CROSS: u16 = 0x4000;
const CIRCLE: u16 = 0x2000;

type Quad = ([i32; 4], [u32; 4]);

fn chrome(w: &HeadlessPlayWindow, surface: (u32, u32)) -> Vec<Quad> {
    w.overlay_chrome_quads(surface.0, surface.1)
        .into_iter()
        .filter(|(d, _)| d[2] > 0 && d[3] > 0)
        .collect()
}

/// Pixels a trimmed quad lost that no other quad covers, inside the surface.
/// A quad is trimmed when its source rect is no whole piece of `whole`; its
/// whole piece is the smallest that holds its source rect.
fn holes(
    frame: &[Quad],
    whole: &HashSet<[u32; 4]>,
    surface: (u32, u32),
    aspect: (i64, i64),
) -> i64 {
    let (w, h) = (surface.0 as i64, surface.1 as i64);
    // The view's columns on the stage's whole-pixel rows: past them the
    // surface shows bars, and a piece on its way there is cut.
    let lines = h / 240 * 240;
    let bar = (w - lines * aspect.0 / aspect.1).max(0) / 2;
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

#[test]
fn native_wide_layout_shop_windows_slide_whole_or_skip() {
    let Some(disc) = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .filter(|d| std::path::Path::new(d).is_file())
    else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut failures = Vec::new();
    use legaia_engine_camera::widescreen::ViewAspect::{Wide16x9, Wide21x9};
    for (surface, aspect, ratio) in [
        ((1708, 960), Wide16x9, (16, 9)),
        ((1280, 720), Wide16x9, (16, 9)),
        ((2560, 1080), Wide16x9, (16, 9)),
        ((2560, 1080), Wide21x9, (21, 9)),
    ] {
        let mut w = HeadlessPlayWindow::open(std::path::Path::new(&disc), "bylon").expect("open");
        w.set_widescreen(
            aspect,
            legaia_engine_camera::widescreen::UiLayoutPreset::WideLarge,
        );
        for _ in 0..30 {
            w.display_frame(0, 1);
        }
        assert!(
            w.session_mut().host.world.debug_arm_scene_shop(0),
            "scene shop 0 stages"
        );
        for _ in 0..90 {
            w.display_frame(0, 1);
        }
        assert!(!chrome(&w, surface).is_empty(), "the shop draws its chrome");
        for (pad, name) in [(CROSS, "Buy"), (CIRCLE, "back out")] {
            let mut settled: Vec<Vec<Quad>> = Vec::new();
            for _ in 0..12 {
                w.display_frame(0, 1);
                settled.push(chrome(&w, surface));
            }
            let mut slide = Vec::new();
            for f in 0..30 {
                w.display_frame(if f < 4 { pad } else { 0 }, 1);
                slide.push(chrome(&w, surface));
            }
            for _ in 0..30 {
                w.display_frame(0, 1);
                settled.push(chrome(&w, surface));
            }
            let moving = slide.windows(2).filter(|p| p[0] != p[1]).count();
            assert!(moving >= 4, "{name}: the windows move ({moving} frames)");
            let whole: HashSet<[u32; 4]> = settled.iter().flatten().map(|(_, s)| *s).collect();
            let lost: Vec<(usize, i64)> = slide
                .iter()
                .enumerate()
                .map(|(f, q)| (f, holes(q, &whole, surface, ratio)))
                .filter(|&(_, n)| n > 16)
                .collect();
            if !lost.is_empty() {
                failures.push(format!(
                    "{name} {}x{}: chrome lost mid-slide with nothing over it, (frame, pixels): {lost:?}",
                    surface.0, surface.1
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
