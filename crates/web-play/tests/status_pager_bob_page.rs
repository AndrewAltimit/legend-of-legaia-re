//! Disc-gated: the Status screen's pager triangles bob on retail's offset
//! table on every frame of the loop, under the original layout and the
//! widescreen one alike.
//!
//! The cursor primitive `FUN_8002B994` bobs kinds 2 / 3 (the left / right
//! triangle beside "Condition") by the table at `0x80073D78`
//! (`legaia_engine_dialog::cursor_sprite::CURSOR_BOB`), four vsyncs an entry,
//! added in X for kind 2 and subtracted for kind 3 (`0x8002BB14..0x8002BB7C`).
//! Under Wide Large the right triangle's farthest step put its centre on the
//! main window's frame, so the UI layout moved it with the main window's
//! column for those four vsyncs: a jump of about a third of the screen once
//! a loop. Each triangle now belongs to the Condition window wherever its bob
//! has it (`WindowElement::reach`).
//!
//! What is pinned: over two full loops, each triangle's X is its rest X plus
//! the table's offset at the stage scale the layout draws it at, give or
//! take the layout's one-pixel rounding, on every frame.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

#![cfg(not(target_arch = "wasm32"))]

use legaia_engine_dialog::cursor_sprite::CURSOR_BOB;
use legaia_engine_system::input::PadButton;
use legaia_web_play::runtime::LegaiaRuntime;

const SURFACE: (u32, u32) = (1708, 960);

/// The two triangles' primitive quads this frame, left then right: `(x,
/// width)` of each, its two draws (`cursor_prim_texels`) joined; the left one
/// may be trimmed.
fn triangles(rt: &LegaiaRuntime) -> Option<[(i64, i64); 2]> {
    let json: serde_json::Value =
        serde_json::from_str(&rt.play_menu_draws_json(SURFACE.0, SURFACE.1)).expect("json");
    let mut parts: Vec<(i64, i64, i64)> = json["sprites"]
        .as_array()?
        .iter()
        // A quad's draws are at most nine texels wide and sixteen tall; one
        // the stage clip trimmed keeps fewer.
        .filter(|q| {
            let w = q["src"][2].as_i64().unwrap_or(0);
            (1..=9).contains(&w)
                && q["src"][3].as_i64() == Some(16)
                && q["dst"][2].as_i64().unwrap_or(0) > 0
        })
        .map(|q| {
            let d = &q["dst"];
            (
                d[1].as_i64().unwrap_or(0),
                d[0].as_i64().unwrap_or(0),
                d[2].as_i64().unwrap_or(0),
            )
        })
        .collect();
    parts.sort();
    // A quad's second draw starts where its first ends.
    let mut quads: Vec<(i64, i64, i64)> = Vec::new();
    for (y, x, w) in parts {
        match quads.last_mut() {
            Some(q) if q.0 == y && q.1 + q.2 == x => q.2 += w,
            _ => quads.push((y, x, w)),
        }
    }
    // The pair on one row, far apart: the hand stands on its own row.
    quads.windows(2).find_map(|w| {
        let ((ya, xa, wa), (yb, xb, wb)) = (w[0], w[1]);
        (ya == yb && xb - xa > 150).then_some([(xa, wa), (xb, wb)])
    })
}

/// Whether `xs` (one X a vsync) is a rest X plus `sign` times the bob table
/// at `k` surface pixels a stage pixel, at some phase, within a pixel.
fn follows_the_table(xs: &[i64], sign: i32, k: f64) -> bool {
    (0..32).any(|phase| {
        let rest: Vec<f64> = xs
            .iter()
            .enumerate()
            .map(|(f, &x)| {
                let (bx, _) = CURSOR_BOB[((f + phase) / 4) % 8];
                x as f64 - f64::from(sign * bx) * k
            })
            .collect();
        let mut sorted = rest.clone();
        sorted.sort_by(f64::total_cmp);
        let mid = sorted[sorted.len() / 2];
        rest.iter().all(|r| (r - mid).abs() <= 1.5)
    })
}

#[test]
fn status_pager_triangles_bob_on_the_table_or_skip() {
    let Ok(disc) = std::env::var("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    for preset in ["original", "wide-large"] {
        let mut rt = LegaiaRuntime::new();
        rt.load_disc(std::fs::read(&disc).expect("read disc"), String::new())
            .expect("load disc");
        rt.enter_field("town01").expect("enter town01");
        rt.set_ui_layout_session(preset);
        for _ in 0..60 {
            rt.play_frame_ticks(1, 0, 0).expect("tick");
        }
        let press = |rt: &mut LegaiaRuntime, b: PadButton, settle: usize| {
            let m = b.mask();
            rt.play_frame_ticks(1, m, m).expect("press");
            for _ in 0..settle {
                rt.play_frame_ticks(1, 0, 0).expect("tick");
            }
        };
        press(&mut rt, PadButton::Start, 60);
        // The root list's fourth row is Status.
        for _ in 0..3 {
            press(&mut rt, PadButton::Down, 8);
        }
        press(&mut rt, PadButton::Cross, 60);
        let mut left = Vec::new();
        let mut right = Vec::new();
        let mut k = 0.0;
        for _ in 0..64 {
            rt.play_frame_ticks(1, 0, 0).expect("tick");
            let [(lx, lw), (rx, rw)] = triangles(&rt).expect("the Status pager draws");
            // The left triangle by its right edge: the original layout trims
            // it at the stage's left edge as it bobs out.
            left.push(lx + lw);
            right.push(rx);
            k = rw as f64 / 16.0;
        }
        let span = |xs: &[i64]| xs.iter().max().unwrap() - xs.iter().min().unwrap();
        assert!(
            span(&right) as f64 <= 4.0 * k + 1.0,
            "{preset}: the right triangle stays within its four-pixel bob: {right:?}"
        );
        assert!(
            follows_the_table(&right, -1, k),
            "{preset}: the right triangle follows the mirrored table: {right:?}"
        );
        assert!(
            follows_the_table(&left, 1, k),
            "{preset}: the left triangle follows the table: {left:?}"
        );
    }
}
