//! Disc-gated: under the widescreen UI layout, a pause-menu window slides
//! whole - no part of it vanishes while it moves.
//!
//! The layout moves each window to its place in the wide frame, so the
//! stage's edges and the stage-space overlaps of two windows are no longer
//! where the frame shows them. Trimmed at the stage
//! (`pause_menu::clip_to_stage_with`) or cut where a lower window covered it
//! on the stage (`PauseScreenCarry::frame`), a sliding window showed the
//! trimmed part as a cutout. The menu now clips by window
//! (`clip_to_stage_by_window`) and cuts the overlap where the layout placed
//! both windows (`occlude_placed`).
//!
//! What is pinned, at 16:9 under Wide Large, opening the Status screen and
//! backing out: every chrome quad drawn mid-slide is either a whole piece
//! (one some settled frame draws) or trimmed only where another drawn quad
//! covers the part it lost, or past the surface's edge. The original layout's
//! stage clip is pinned by `pause_window_slide.rs`.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

#![cfg(not(target_arch = "wasm32"))]

use legaia_engine_system::input::PadButton;
use legaia_web_play::runtime::LegaiaRuntime;

const SURFACE: (u32, u32) = (1708, 960);

type Quad = ([i64; 4], [i64; 4]);

/// The frame's visible chrome quads, `(dst, src)`.
fn sprites(rt: &LegaiaRuntime) -> Vec<Quad> {
    let json: serde_json::Value =
        serde_json::from_str(&rt.play_menu_draws_json(SURFACE.0, SURFACE.1)).expect("json");
    let rect =
        |v: &serde_json::Value| -> [i64; 4] { [0, 1, 2, 3].map(|i| v[i].as_i64().expect("int")) };
    json["sprites"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|q| (rect(&q["dst"]), rect(&q["src"])))
                .filter(|(d, _)| d[2] > 0 && d[3] > 0)
                .collect()
        })
        .unwrap_or_default()
}

/// Pixels a trimmed quad lost that no other quad covers, inside the surface.
/// A quad is trimmed when its source rect is no whole piece of `whole`; its
/// whole piece is the smallest that holds its source rect.
fn holes(frame: &[Quad], whole: &std::collections::HashSet<[i64; 4]>) -> i64 {
    let (w, h) = (SURFACE.0 as i64, SURFACE.1 as i64);
    let mut cover = vec![0u16; (w * h) as usize];
    let fill = |cover: &mut Vec<u16>, r: [i64; 4], add: i32| {
        for y in r[1].max(0)..(r[1] + r[3]).min(h) {
            for x in r[0].max(0)..(r[0] + r[2]).min(w) {
                let c = &mut cover[(y * w + x) as usize];
                *c = (*c as i32 + add) as u16;
            }
        }
    };
    for (d, _) in frame {
        fill(&mut cover, *d, 1);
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
        let (kx, ky) = (d[2] as f64 / s[2] as f64, d[3] as f64 / s[3] as f64);
        let full = [
            (d[0] as f64 - (s[0] - piece[0]) as f64 * kx).round() as i64,
            (d[1] as f64 - (s[1] - piece[1]) as f64 * ky).round() as i64,
            (piece[2] as f64 * kx).round() as i64,
            (piece[3] as f64 * ky).round() as i64,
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
fn wide_layout_menu_windows_slide_whole_or_skip() {
    let Ok(disc) = std::env::var("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(std::fs::read(&disc).expect("read disc"), String::new())
        .expect("load disc");
    rt.enter_field("town01").expect("enter town01");
    rt.set_ui_layout_session("wide-large");
    for _ in 0..60 {
        rt.play_frame_ticks(1, 0, 0).expect("tick");
    }
    let start = PadButton::Start.mask();
    rt.play_frame_ticks(1, start, start).expect("Start");
    for _ in 0..60 {
        rt.play_frame_ticks(1, 0, 0).expect("tick");
    }
    // The root list's fourth row is Status; then back out to the root.
    let down = PadButton::Down.mask();
    for _ in 0..3 {
        rt.play_frame_ticks(1, down, down).expect("Down");
        for _ in 0..8 {
            rt.play_frame_ticks(1, 0, 0).expect("tick");
        }
    }
    for (press, name) in [
        (PadButton::Cross, "open Status"),
        (PadButton::Circle, "back out"),
    ] {
        let mut settled: Vec<Vec<Quad>> = Vec::new();
        for _ in 0..12 {
            rt.play_frame_ticks(1, 0, 0).expect("tick");
            settled.push(sprites(&rt));
        }
        let m = press.mask();
        rt.play_frame_ticks(1, m, m).expect("press");
        let mut slide = vec![sprites(&rt)];
        for _ in 0..22 {
            rt.play_frame_ticks(1, 0, 0).expect("tick");
            slide.push(sprites(&rt));
        }
        for _ in 0..16 {
            rt.play_frame_ticks(1, 0, 0).expect("tick");
            settled.push(sprites(&rt));
        }
        assert!(
            settled.iter().all(|f| !f.is_empty()),
            "{name}: the menu draws"
        );
        let moving = slide.windows(2).filter(|w| w[0] != w[1]).count();
        assert!(moving >= 8, "{name}: the windows slide ({moving} frames)");
        let whole: std::collections::HashSet<[i64; 4]> =
            settled.iter().flatten().map(|(_, s)| *s).collect();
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

/// At 16:9 on a 720-line surface the sub-screens have no room for the larger
/// scale. The Equip page's steps change windows under one tab, and the step
/// sliding out, measured without the tab, grew by an eighth on the press.
#[test]
fn the_equip_steps_keep_their_scale_or_skip() {
    let Ok(disc) = std::env::var("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(std::fs::read(&disc).expect("read disc"), String::new())
        .expect("load disc");
    rt.enter_field("town01").expect("enter town01");
    rt.set_ui_layout_session("wide-large");
    let mut press = |pad: u16, settle: usize| {
        let mut texts = Vec::new();
        for n in 0..=settle {
            let m = if n == 0 { pad } else { 0 };
            rt.play_frame_ticks(1, m, m).expect("tick");
            let json: serde_json::Value =
                serde_json::from_str(&rt.play_menu_draws_json(1280, 720)).expect("json");
            let empty = Vec::new();
            for q in json["texts"].as_array().unwrap_or(&empty) {
                let (d, s) = (q["dst"][3].as_i64().unwrap(), q["src"][3].as_i64().unwrap());
                if d > 0 && s > 0 {
                    texts.push((n, d as f64 / s as f64));
                }
            }
        }
        texts
    };
    press(0, 60);
    press(PadButton::Start.mask(), 60);
    for _ in 0..2 {
        press(PadButton::Down.mask(), 10);
    }
    press(PadButton::Cross.mask(), 40);
    for (name, pad) in [
        ("the slot browse", PadButton::Cross),
        ("the candidates", PadButton::Cross),
        ("back out", PadButton::Circle),
    ] {
        let glyphs = press(pad.mask(), 40);
        assert!(!glyphs.is_empty(), "{name}: the menu draws");
        let odd: Vec<_> = glyphs.iter().filter(|(_, k)| *k > 3.2).collect();
        assert!(
            odd.is_empty(),
            "{name}: text rescaled, (frame, scale): {odd:?}"
        );
    }
}
