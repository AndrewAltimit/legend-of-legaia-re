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
//!
//! A Gouraud line (GP0 `0x50..=0x5F`) steps its colour along the walk, one
//! step a pixel ([`shaded_line_pixels`]):
//!
//! - the console's walk carries each channel in 20.12 fixed point from the
//!   first point's value plus one half, the step the colour delta over the
//!   longer extent truncated toward zero, the ends ordered as the walk orders
//!   them; the pixel takes the integer part, dithered when the draw mode's
//!   dither is up (the rule the accuracy emulators document from hardware
//!   tests);
//! - PCSX-Redux's software GPU (`drawSoftwareLineShade` and its four octant
//!   loops in `soft.cc`) carries each channel in 8.16 from the first point's
//!   value, the step the delta over the longer extent truncated toward zero,
//!   and writes the pixel undithered. A sloped line it walks right to left
//!   is turned round with both colours set to the second point's
//!   (`rgb0 = rgb1; ...; rgb1 = rgb0;`), so it draws flat in that colour; a
//!   vertical or horizontal one keeps its gradient.

use crate::screen_prim::{FlatQuad, ScreenPrim};

/// Which stepping a line's minor axis takes; see the module docs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineRule {
    /// The console GPU's.
    Console,
    /// The PCSX-Redux software GPU's (an instrument for its captures).
    PcsxRedux {
        /// The drawing area's last column and row, `GP0(E4)`'s corner off the
        /// draw environment's first row (`(319, 227)` under `(0, 4)` in
        /// battle). The emulator's sloped walks stop short of both
        /// (`x < drawW`, `y < drawH` in `line_E_SE_Flat` and its siblings), so
        /// a line loses its pixel there; its axis runs, and either GPU's
        /// polygons, reach them.
        last: (i32, i32),
    },
}

impl LineRule {
    /// The emulator's walk on the 320-wide stage.
    pub const PCSX_STAGE: Self = Self::PcsxRedux { last: (319, 223) };
    /// The emulator's walk on the slot machine's 640-wide display.
    pub const PCSX_WIDE: Self = Self::PcsxRedux { last: (639, 223) };

    /// Whether this is the emulator's walk.
    pub fn is_pcsx(self) -> bool {
        matches!(self, Self::PcsxRedux { .. })
    }

    /// Whether the GPU skips the line `a`-`b` for its extent.
    fn drops(self, a: (i32, i32), b: (i32, i32)) -> bool {
        let (dx, dy) = ((b.0 - a.0).abs(), (b.1 - a.1).abs());
        match self {
            Self::Console => dx >= 1024 || dy >= 512,
            Self::PcsxRedux { .. } => {
                (a.0.min(b.0) < 0 && dx > 1024) || (a.1.min(b.1) < 0 && dy > 512)
            }
        }
    }

    /// Whether the GPU writes a walked pixel of the line `a`-`b`: the
    /// emulator leaves the drawing area's last column and row out of a sloped
    /// one.
    fn writes(self, a: (i32, i32), b: (i32, i32), (x, y): (i32, i32)) -> bool {
        match self {
            Self::Console => true,
            Self::PcsxRedux { last } => a.0 == b.0 || a.1 == b.1 || (x < last.0 && y < last.1),
        }
    }
}

/// The pixels a line from `a` to `b` lights, in stepping order.
///
/// The GPU skips a line whose horizontal extent reaches `1024` or vertical
/// extent `512`. The emulator's test (`CheckCoordL`) lets an extent of
/// exactly that much through, and any line whose corner nearer the origin is
/// not negative: it draws a raindrop from `(68, 53)` to `(-179, 817)`.
pub fn line_pixels(a: (i32, i32), b: (i32, i32), rule: LineRule) -> Vec<(i32, i32)> {
    if rule.drops(a, b) {
        return Vec::new();
    }
    match rule {
        LineRule::Console => console_pixels(a, b),
        LineRule::PcsxRedux { .. } => pcsx_pixels(a, b),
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

/// The pixels a Gouraud line from `a` (colour `ca`) to `b` (colour `cb`)
/// lights, in stepping order, each with the 8-bit colour the walk gives it
/// before the write (the console's dither, or the 5-bit truncation, comes
/// after). See the module docs for the two rules.
pub fn shaded_line_pixels(
    a: (i32, i32),
    b: (i32, i32),
    ca: [u8; 3],
    cb: [u8; 3],
    rule: LineRule,
) -> Vec<((i32, i32), [u8; 3])> {
    let px = line_pixels(a, b, rule);
    let n = px.len() as i32;
    if n == 0 {
        return Vec::new();
    }
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    // The walk's first point and its colour, and the far colour.
    let (c0, c1) = match rule {
        LineRule::Console => {
            if n > 1 && a.0 > b.0 {
                (cb, ca)
            } else {
                (ca, cb)
            }
        }
        LineRule::PcsxRedux { .. } => {
            if dx == 0 {
                if dy > 0 { (ca, cb) } else { (cb, ca) }
            } else if dy == 0 {
                if dx > 0 { (ca, cb) } else { (cb, ca) }
            } else if dx < 0 {
                (cb, cb)
            } else {
                (ca, cb)
            }
        }
    };
    // Steps between the first and the last pixel: the longer extent.
    let k = n - 1;
    let colour = |i: i32| -> [u8; 3] {
        std::array::from_fn(|c| {
            let (v0, v1) = (i32::from(c0[c]), i32::from(c1[c]));
            match rule {
                LineRule::Console => {
                    let step = if k == 0 { 0 } else { ((v1 - v0) << 12) / k };
                    (((v0 << 12) | 0x800) + step * i) >> 12
                }
                LineRule::PcsxRedux { .. } => {
                    let step = if k == 0 {
                        v1 - v0
                    } else {
                        ((v1 - v0) << 16) / k
                    };
                    ((v0 << 16) + step * i) >> 16
                }
            }
            .clamp(0, 0xFF) as u8
        })
    };
    px.into_iter()
        .zip(0..)
        .filter(|&(p, _)| rule.writes(a, b, p))
        .map(|(p, i)| (p, colour(i)))
        .collect()
}

/// A line's pixels as runs of one row: `(x, y, len)`, each the columns
/// `x..x + len` of row `y`, in stepping order.
pub fn line_runs(a: (i32, i32), b: (i32, i32), rule: LineRule) -> Vec<(i32, i32, i32)> {
    let mut runs: Vec<(i32, i32, i32)> = Vec::new();
    for (x, y) in line_pixels(a, b, rule) {
        if !rule.writes(a, b, (x, y)) {
            continue;
        }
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

/// A Gouraud line packet as one-row flat quads, one per run of pixels that
/// share a row and a colour ([`shaded_line_pixels`]). Under the console's
/// rule each quad carries its colour on all four corners as a Gouraud quad,
/// so PSX mode dithers it as the GPU dithers the line's shading; under the
/// PCSX-Redux rule it is flat, as that emulator writes a line.
///
/// Each end is its point and its colour.
pub fn shaded_line_run_quads(
    (a, ca): ((i32, i32), [u8; 3]),
    (b, cb): ((i32, i32), [u8; 3]),
    rule: LineRule,
    semi_transparent: bool,
    abr_mode: u8,
    ot_index: u32,
) -> Vec<FlatQuad> {
    let mut runs: Vec<(i32, i32, i32, [u8; 3])> = Vec::new();
    for ((x, y), c) in shaded_line_pixels(a, b, ca, cb, rule) {
        if let Some(r) = runs.last_mut()
            && r.1 == y
            && r.3 == c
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
        runs.push((x, y, 1, c));
    }
    runs.into_iter()
        .map(|(x, y, n, c)| {
            let (x0, x1, y0, y1) = (x as i16, (x + n) as i16, y as i16, (y + 1) as i16);
            let color = [c[0], c[1], c[2], 0xFF];
            FlatQuad {
                xy: [(x0, y0), (x1, y0), (x0, y1), (x1, y1)],
                color,
                gouraud: (rule == LineRule::Console).then_some([color; 4]),
                semi_transparent,
                abr_mode,
                ot_index,
                depth: None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_endpoints_are_lit_and_axis_lines_run_whole() {
        for rule in [LineRule::Console, LineRule::PCSX_STAGE] {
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
        assert!(line_pixels((7, 7), (7, 7), LineRule::PCSX_STAGE).is_empty());
    }

    /// The slot machine's diagonal paylines cross a row boundary exactly half
    /// way at step 177 of 354: the console steps on, the emulator keeps the
    /// row. Everywhere else the two agree.
    #[test]
    fn the_rules_part_on_an_exact_half() {
        for (a, b) in [((76, 70), (430, 159)), ((76, 159), (430, 70))] {
            let c = line_pixels(a, b, LineRule::Console);
            let p = line_pixels(a, b, LineRule::PCSX_STAGE);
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
        for rule in [LineRule::Console, LineRule::PCSX_STAGE] {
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
        for rule in [LineRule::Console, LineRule::PCSX_STAGE] {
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

    /// Both rules reach the far colour on the last pixel of a line whose
    /// delta divides the steps, and pass through the middle on the way.
    #[test]
    fn a_shaded_line_ramps_from_end_to_end() {
        for rule in [LineRule::Console, LineRule::PCSX_STAGE] {
            let px = shaded_line_pixels((0, 0), (16, 4), [0; 3], [0x80; 3], rule);
            assert_eq!(px.len(), 17);
            assert_eq!(px[0].1, [0; 3]);
            assert_eq!(px[16].1, [0x80; 3], "{rule:?}");
            assert_eq!(px[8].1, [0x40; 3], "{rule:?}");
            assert!(px.windows(2).all(|w| w[0].1[0] <= w[1].1[0]));
        }
    }

    /// The console starts half a step in and orders the ends left to right;
    /// the emulator truncates from the first value.
    #[test]
    fn the_rules_round_the_ramp_their_own_way() {
        // 3 steps from 0 to 10: console (0x800 + 10*4096/3 * i) >> 12.
        let c = shaded_line_pixels((0, 0), (3, 0), [0; 3], [10; 3], LineRule::Console);
        let v: Vec<u8> = c.iter().map(|p| p.1[0]).collect();
        assert_eq!(v, vec![0, 3, 7, 10]);
        let p = shaded_line_pixels((0, 0), (3, 0), [0; 3], [10; 3], LineRule::PCSX_STAGE);
        let v: Vec<u8> = p.iter().map(|p| p.1[0]).collect();
        assert_eq!(v, vec![0, 3, 6, 9]);
        // Right to left, the console walks from `b` with `b`'s colour.
        let r = shaded_line_pixels((3, 0), (0, 0), [10; 3], [0; 3], LineRule::Console);
        assert_eq!(r[0], ((0, 0), [0; 3]));
        assert_eq!(r[3], ((3, 0), [10; 3]));
    }

    /// PCSX-Redux turns a sloped right-to-left line round with both colours
    /// set to the second point's; an axis line keeps its ramp.
    #[test]
    fn the_emulator_flattens_a_sloped_line_walked_right_to_left() {
        let p = shaded_line_pixels((20, 5), (0, 0), [0x80; 3], [0x10; 3], LineRule::PCSX_STAGE);
        assert!(p.iter().all(|q| q.1 == [0x10; 3]));
        let h = shaded_line_pixels((20, 5), (0, 5), [0x80; 3], [0x10; 3], LineRule::PCSX_STAGE);
        assert_eq!(h[0], ((0, 5), [0x10; 3]));
        // The truncated 8.16 step falls just short of the far value.
        assert_eq!(h[20].1, [0x7F; 3]);
        let c = shaded_line_pixels((20, 5), (0, 0), [0x80; 3], [0x10; 3], LineRule::Console);
        assert_eq!(c[0].1, [0x10; 3]);
        assert_eq!(c[20].1, [0x80; 3]);
    }

    /// Runs split where the colour changes and cover every pixel once; the
    /// console's carry their colour as Gouraud corners, the emulator's none.
    #[test]
    fn shaded_runs_cover_the_pixels_once() {
        for rule in [LineRule::Console, LineRule::PCSX_STAGE] {
            let (a, b) = ((2, 3), (40, 9));
            let px = shaded_line_pixels(a, b, [0xFF, 0, 0x20], [0, 0x40, 0x20], rule);
            let q =
                shaded_line_run_quads((a, [0xFF, 0, 0x20]), (b, [0, 0x40, 0x20]), rule, true, 1, 9);
            let lit: i32 = q.iter().map(|q| i32::from(q.xy[1].0 - q.xy[0].0)).sum();
            assert_eq!(lit as usize, px.len());
            for quad in &q {
                assert_eq!(quad.xy[2].1 - quad.xy[0].1, 1);
                assert!(quad.semi_transparent && quad.abr_mode == 1 && quad.ot_index == 9);
                assert_eq!(quad.gouraud.is_some(), rule == LineRule::Console);
            }
        }
        assert!(
            shaded_line_run_quads(
                ((4, 4), [1; 3]),
                ((4, 4), [2; 3]),
                LineRule::PCSX_STAGE,
                false,
                0,
                0
            )
            .is_empty()
        );
    }

    /// The emulator's sloped walk leaves the drawing area's last column and
    /// row out, its axis runs do not, and the console draws both.
    #[test]
    fn the_emulators_sloped_line_stops_short_of_the_last_column() {
        let lit = |a, b, rule| {
            let flat: i32 = line_runs(a, b, rule).iter().map(|r| r.2).sum();
            let shaded = shaded_line_pixels(a, b, [64; 3], [0; 3], rule).len();
            assert_eq!(flat as usize, shaded);
            shaded
        };
        let sloped = ((310, 10), (325, 40));
        let past = line_pixels(sloped.0, sloped.1, LineRule::PCSX_STAGE);
        let kept = past.iter().filter(|p| p.0 < 319).count();
        assert_eq!(lit(sloped.0, sloped.1, LineRule::PCSX_STAGE), kept);
        assert_eq!(lit(sloped.0, sloped.1, LineRule::Console), 31);
        assert_eq!(lit((319, 10), (319, 40), LineRule::PCSX_STAGE), 31);
        assert_eq!(lit((100, 223), (120, 223), LineRule::PCSX_STAGE), 21);
        assert_eq!(lit((100, 213), (110, 223), LineRule::PCSX_STAGE), 10);
        // The slot machine's paylines run over column 319 of a display twice
        // as wide.
        assert_eq!(lit((76, 70), (430, 159), LineRule::PCSX_WIDE), 355);
    }

    #[test]
    fn an_overlong_line_draws_nothing() {
        assert!(line_pixels((0, 0), (1024, 0), LineRule::Console).is_empty());
        assert!(line_pixels((0, 0), (0, 512), LineRule::Console).is_empty());
        assert!(line_pixels((0, -1), (0, 512), LineRule::PCSX_STAGE).is_empty());
    }

    /// `slippery_l7_vs_lucifer`'s table links the drop, and the recording
    /// shows it.
    #[test]
    fn the_emulator_draws_an_overlong_line_that_starts_on_screen() {
        let drop = ((-179, 817), (68, 53));
        assert!(line_pixels(drop.0, drop.1, LineRule::Console).is_empty());
        assert!(line_pixels(drop.0, drop.1, LineRule::PCSX_STAGE).contains(&(52, 103)));
    }
}
