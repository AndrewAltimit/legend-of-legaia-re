//! The GPU's line primitive (GP0 `0x40..=0x5F`) as the pixels it lights.
//!
//! A line packet carries two integer endpoints (a polyline, a run of them),
//! and the GPU steps between them one pixel along the longer axis, both
//! endpoints included. The host pipelines draw quads, so PSX mode stands a
//! line in as the runs of one row it lights ([`line_runs`]), each a
//! one-row flat quad ([`line_run_prims`]): the pixels are the GPU's, and a
//! semi-transparent line blends each of them once.
//!
//! Two rules step the minor axis, and they part only where the ideal line
//! crosses a pixel boundary exactly half way:
//!
//! - [`LineRule::Console`]: the hardware's fixed-point walk. Both endpoints
//!   are ordered left to right, the step is the delta over the major length
//!   in 32.32 with the division rounded away from zero, and the walk starts
//!   half a pixel in (less one unit of 2^-22 on an axis that steps down), so a
//!   minor coordinate rounds half up toward the far end. A zero-length line
//!   lights its one pixel. This is the rule the accuracy emulators document
//!   from hardware tests; no console capture in the corpus pins it.
//! - [`LineRule::PcsxRedux`]: the PCSX-Redux software GPU's (the emulator
//!   the slot machine's stills were captured with; `drawSoftwareLineFlat` in
//!   its `src/gpu/soft/soft.cc`): a midpoint Bresenham per octant that keeps
//!   the minor coordinate on a tie, and draws nothing for a zero-length
//!   line. An instrument for that emulator's captures, as its span rules are.

use crate::screen_prim::{FlatQuad, ScreenPrim};

/// Which stepping a line's minor axis takes; see the module docs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineRule {
    /// The console GPU's.
    Console,
    /// The PCSX-Redux software GPU's (an instrument for its captures).
    PcsxRedux,
}

/// The pixels a line from `a` to `b` lights, in stepping order.
///
/// The GPU skips a line whose horizontal extent reaches `1024` or vertical
/// extent `512`; so does this.
pub fn line_pixels(a: (i32, i32), b: (i32, i32), rule: LineRule) -> Vec<(i32, i32)> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    if dx.abs() >= 1024 || dy.abs() >= 512 {
        return Vec::new();
    }
    match rule {
        LineRule::Console => console_pixels(a, b),
        LineRule::PcsxRedux => pcsx_pixels(a, b),
    }
}

/// The hardware walk: `k + 1` points, `k` the longer extent.
fn console_pixels(mut a: (i32, i32), mut b: (i32, i32)) -> Vec<(i32, i32)> {
    let k = (b.0 - a.0).abs().max((b.1 - a.1).abs());
    if k > 0 && a.0 > b.0 {
        std::mem::swap(&mut a, &mut b);
    }
    // 32.32 fixed point; the step's division rounds away from zero.
    let step = |d: i32| -> i64 {
        if k == 0 {
            return 0;
        }
        let num = i64::from(d) << 32;
        let k = i64::from(k);
        let biased = match num.signum() {
            1 => num + (k - 1),
            -1 => num - (k - 1),
            _ => 0,
        };
        biased / k
    };
    let (sx, sy) = (step(b.0 - a.0), step(b.1 - a.1));
    // Half a pixel in, less a hair on an axis walking toward smaller values.
    let start = |p: i32, s: i64| -> i64 {
        let v = (i64::from(p) << 32) | (1 << 31);
        if s < 0 { v - 1024 } else { v }
    };
    let (mut x, mut y) = (start(a.0, sx), start(a.1, sy));
    let mut out = Vec::with_capacity(k as usize + 1);
    for _ in 0..=k {
        out.push(((x >> 32) as i32, (y >> 32) as i32));
        x += sx;
        y += sy;
    }
    out
}

/// The PCSX-Redux software GPU's walk: a straight run on an axis, else the
/// endpoints put left to right and one of four midpoint loops, keyed on the
/// slope, each keeping the minor coordinate while its decision is `<= 0`.
fn pcsx_pixels(a: (i32, i32), b: (i32, i32)) -> Vec<(i32, i32)> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let mut out = Vec::new();
    if dx == 0 && dy == 0 {
        return out;
    }
    if dx == 0 {
        let (lo, hi) = (a.1.min(b.1), a.1.max(b.1));
        out.extend((lo..=hi).map(|y| (a.0, y)));
        return out;
    }
    if dy == 0 {
        let (lo, hi) = (a.0.min(b.0), a.0.max(b.0));
        out.extend((lo..=hi).map(|x| (x, a.1)));
        return out;
    }
    let (p, q) = if dx < 0 { (b, a) } else { (a, b) };
    let (dx, dy) = (q.0 - p.0, q.1 - p.1);
    // The minor axis steps `ys` (down `+1`, up `-1`); `major_x` when the
    // slope's magnitude is at most one.
    let ys = if dy > 0 { 1 } else { -1 };
    let ady = dy.abs();
    let major_x = ady <= dx;
    let (major, minor) = if major_x { (dx, ady) } else { (ady, dx) };
    let mut d = 2 * minor - major;
    let (inc_keep, inc_step) = (2 * minor, 2 * (minor - major));
    let (mut x, mut y) = p;
    out.push((x, y));
    for _ in 0..major {
        let side = d > 0;
        d += if side { inc_step } else { inc_keep };
        if major_x {
            x += 1;
            if side {
                y += ys;
            }
        } else {
            y += ys;
            if side {
                x += 1;
            }
        }
        out.push((x, y));
    }
    out
}

/// A line's pixels as runs of one row: `(x, y, len)`, each the columns
/// `x..x + len` of row `y`, in stepping order.
pub fn line_runs(a: (i32, i32), b: (i32, i32), rule: LineRule) -> Vec<(i32, i32, i32)> {
    let mut runs: Vec<(i32, i32, i32)> = Vec::new();
    for (x, y) in line_pixels(a, b, rule) {
        if let Some(r) = runs.last_mut()
            && r.1 == y
        {
            if x == r.0 + r.2 {
                r.2 += 1;
                continue;
            }
            if x == r.0 - 1 {
                r.0 = x;
                r.2 += 1;
                continue;
            }
        }
        runs.push((x, y, 1));
    }
    runs
}

/// A flat line packet as one-row flat quads, one per run of
/// [`line_runs`]: corners on whole pixels, so the fill rule lights exactly
/// the run. `semi_transparent` and `abr_mode` are the packet's and the
/// texpage's in effect.
pub fn line_run_prims(
    a: (i32, i32),
    b: (i32, i32),
    rule: LineRule,
    color: [u8; 4],
    semi_transparent: bool,
    abr_mode: u8,
    ot_index: u32,
) -> Vec<ScreenPrim> {
    line_runs(a, b, rule)
        .into_iter()
        .map(|(x, y, n)| {
            let (x0, x1, y0, y1) = (x as i16, (x + n) as i16, y as i16, (y + 1) as i16);
            ScreenPrim::Flat(FlatQuad {
                xy: [(x0, y0), (x1, y0), (x0, y1), (x1, y1)],
                color,
                gouraud: None,
                semi_transparent,
                abr_mode,
                ot_index,
                depth: None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_endpoints_are_lit_and_axis_lines_run_whole() {
        for rule in [LineRule::Console, LineRule::PcsxRedux] {
            let h = line_pixels((430, 141), (76, 141), rule);
            assert_eq!(h.len(), 355);
            assert!(h.contains(&(76, 141)) && h.contains(&(430, 141)));
            assert_eq!(line_runs((430, 141), (76, 141), rule), vec![(76, 141, 355)]);
            let v = line_pixels((5, 9), (5, 2), rule);
            assert_eq!(v.len(), 8);
            assert!(v.iter().all(|p| p.0 == 5));
        }
    }

    /// A single point: the console lights it, the emulator returns early.
    #[test]
    fn a_zero_length_line() {
        assert_eq!(line_pixels((7, 7), (7, 7), LineRule::Console), vec![(7, 7)]);
        assert!(line_pixels((7, 7), (7, 7), LineRule::PcsxRedux).is_empty());
    }

    /// The slot machine's diagonal paylines cross a row boundary exactly half
    /// way at step 177 of 354: the console steps on, the emulator keeps the
    /// row. Everywhere else the two agree.
    #[test]
    fn the_rules_part_on_an_exact_half() {
        for (a, b) in [((76, 70), (430, 159)), ((76, 159), (430, 70))] {
            let c = line_pixels(a, b, LineRule::Console);
            let p = line_pixels(a, b, LineRule::PcsxRedux);
            assert_eq!(c.len(), 355);
            assert_eq!(p.len(), 355);
            assert_eq!(c[0], a);
            assert_eq!(*c.last().unwrap(), b);
            assert_eq!(p[0], a);
            assert_eq!(*p.last().unwrap(), b);
            let parted: Vec<usize> = (0..355).filter(|&i| c[i] != p[i]).collect();
            assert_eq!(parted, vec![177], "{a:?}");
            let (down, i) = (b.1 > a.1, 177);
            assert_eq!(c[i].1 - p[i].1, if down { 1 } else { -1 });
        }
    }

    /// Every column of an x-major line holds one pixel, on the row nearest
    /// the ideal line.
    #[test]
    fn an_x_major_line_lights_one_pixel_a_column_nearest_the_line() {
        for rule in [LineRule::Console, LineRule::PcsxRedux] {
            let (a, b) = ((3, 10), (40, 23));
            let px = line_pixels(a, b, rule);
            assert_eq!(px.len(), 38);
            for (i, &(x, y)) in px.iter().enumerate() {
                assert_eq!(x, 3 + i as i32);
                let ideal = 10.0 + i as f64 * 13.0 / 37.0;
                assert!((f64::from(y) - ideal).abs() <= 0.5, "{rule:?} {i}");
            }
        }
    }

    #[test]
    fn runs_cover_the_pixels_once() {
        for rule in [LineRule::Console, LineRule::PcsxRedux] {
            for (a, b) in [((0, 0), (17, 5)), ((17, 5), (0, 0)), ((2, 30), (9, 0))] {
                let px = line_pixels(a, b, rule);
                let lit: usize = line_runs(a, b, rule).iter().map(|r| r.2 as usize).sum();
                assert_eq!(lit, px.len());
            }
        }
        let prims = line_run_prims((0, 0), (3, 0), LineRule::Console, [1; 4], true, 0, 2);
        let [ScreenPrim::Flat(q)] = prims.as_slice() else {
            panic!("one run");
        };
        assert_eq!(q.xy, [(0, 0), (4, 0), (0, 1), (4, 1)]);
    }

    #[test]
    fn an_overlong_line_draws_nothing() {
        assert!(line_pixels((0, 0), (1024, 0), LineRule::Console).is_empty());
        assert!(line_pixels((0, 0), (0, 512), LineRule::PcsxRedux).is_empty());
    }
}
