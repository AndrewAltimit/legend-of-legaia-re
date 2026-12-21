//! What a layout preset did to a frame, checked quad by quad: the test side
//! of the placement.
//!
//! [`record`] keeps every placement a frame's build makes, before and after,
//! index for index. [`faults`] compares the two. A quad pair the builders
//! drew as one piece - two chrome quads that share an edge, two glyphs of a
//! line, a glyph on its plate - has to come out as one piece, whatever rule
//! claimed it; two windows that stood apart have to stand apart; and what
//! was on the stage has to be in the picture. None of it names a window, so
//! a window nobody declared to the layout is caught by its own draws.

use super::{Glide, LayoutFrame, STAGE_H, STAGE_W, UiGroup, WindowElement};
use crate::TextDraw;
use std::cell::RefCell;

/// One call of the layout: a group's lists before it and after it.
#[derive(Debug, Clone)]
pub struct Placement {
    pub group: UiGroup,
    pub frame: LayoutFrame,
    /// Per layer (sprites first, then texts), index for index.
    pub before: Vec<Vec<TextDraw>>,
    pub after: Vec<Vec<TextDraw>>,
    /// Per layer, the named glide each draw is a member of.
    pub glide: Vec<Vec<Option<usize>>>,
    /// The windows the host listed, as drawn this frame.
    pub windows: Vec<[i32; 4]>,
    /// The ones among them that open over the screen.
    pub modal: Vec<[i32; 4]>,
}

thread_local! {
    static RECORDER: RefCell<Option<Vec<Placement>>> = const { RefCell::new(None) };
}

/// Run `f` and return every placement it made on this thread.
pub fn record<R>(f: impl FnOnce() -> R) -> (R, Vec<Placement>) {
    RECORDER.with(|r| *r.borrow_mut() = Some(Vec::new()));
    let out = f();
    let got = RECORDER.with(|r| r.borrow_mut().take()).unwrap_or_default();
    (out, got)
}

/// Run `f` with no [`record`] seeing it: the layout trying a placement out.
pub(super) fn unseen<R>(f: impl FnOnce() -> R) -> R {
    let held = RECORDER.with(|r| r.borrow_mut().take());
    let out = f();
    RECORDER.with(|r| *r.borrow_mut() = held);
    out
}

/// Place `layers` by `f`, noting it when a [`record`] is running.
pub(super) fn observe(
    group: UiGroup,
    frame: &LayoutFrame,
    layers: &mut [&mut [TextDraw]],
    glides: &[Glide],
    windows: &[WindowElement],
    f: impl FnOnce(&mut [&mut [TextDraw]]),
) {
    let copy = |l: &[&mut [TextDraw]]| l.iter().map(|d| d.to_vec()).collect::<Vec<_>>();
    if !RECORDER.with(|r| r.borrow().is_some()) {
        return f(layers);
    }
    let before = copy(layers);
    let member = |d: &TextDraw| {
        glides
            .iter()
            .position(|g| g.members.contains(&(d.dst, d.src)))
    };
    let glide = before
        .iter()
        .map(|l| l.iter().map(member).collect())
        .collect();
    f(layers);
    let after = copy(layers);
    RECORDER.with(|r| {
        if let Some(r) = r.borrow_mut().as_mut() {
            r.push(Placement {
                group,
                frame: *frame,
                before,
                after,
                glide,
                windows: windows.iter().map(|w| w.drawn).collect(),
                modal: windows
                    .iter()
                    .filter(|w| w.role.is_modal())
                    .map(|w| w.drawn)
                    .collect(),
            });
        }
    });
}

/// What went wrong with a placement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FaultKind {
    /// Two quads of one piece landed apart (or over each other).
    Torn,
    /// Two windows that stood apart now overlap.
    Overlap,
    /// A piece that stood on the stage stands past the picture's edge.
    OffPicture,
}

/// One fault, with the two rects concerned before (stage pixels) and after
/// (surface pixels).
#[derive(Debug, Clone, PartialEq)]
pub struct Fault {
    pub kind: FaultKind,
    pub group: UiGroup,
    pub before: [[f32; 4]; 2],
    pub after: [[i32; 4]; 2],
}

/// A visible draw: its layer, stage rect `[x0, y0, x1, y1]` before and
/// surface rect after.
#[derive(Clone, Copy)]
struct Quad {
    layer: usize,
    at: [f32; 4],
    to: [i32; 4],
    glide: Option<usize>,
}

impl Quad {
    fn w(&self) -> f32 {
        self.at[2] - self.at[0]
    }
    fn h(&self) -> f32 {
        self.at[3] - self.at[1]
    }
}

/// The gap between two spans (negative where they overlap).
fn gap(a: (f32, f32), b: (f32, f32)) -> f32 {
    a.0.max(b.0) - a.1.min(b.1)
}

fn quads(p: &Placement) -> Vec<Vec<Quad>> {
    let s = p.frame.scale as f32;
    let (ox, oy) = (p.frame.origin.0 as f32, p.frame.origin.1 as f32);
    p.before
        .iter()
        .zip(&p.after)
        .enumerate()
        .map(|(layer, (before, after))| {
            before
                .iter()
                .zip(after)
                .zip(&p.glide[layer])
                .filter(|((b, a), _)| b.dst.2 > 0 && b.dst.3 > 0 && a.dst.2 > 0 && a.dst.3 > 0)
                .map(|((b, a), &glide)| {
                    let (x, y) = ((b.dst.0 as f32 - ox) / s, (b.dst.1 as f32 - oy) / s);
                    let d = a.dst;
                    Quad {
                        layer,
                        at: [x, y, x + b.dst.2 as f32 / s, y + b.dst.3 as f32 / s],
                        to: [d.0, d.1, d.0 + d.2 as i32, d.1 + d.3 as i32],
                        glide,
                    }
                })
                // A backdrop is no window's.
                .filter(|q: &Quad| {
                    q.w() < STAGE_W * super::BACKDROP_FRACTION
                        || q.h() < STAGE_H * super::BACKDROP_FRACTION
                })
                .collect()
        })
        .collect()
}

/// Whether `b`, drawn right after `a` in the same list, is part of the same
/// piece: chrome quads that share an edge, or glyphs of one line (a gap of
/// up to two spaces between them).
fn drawn_as_one(a: &Quad, b: &Quad) -> bool {
    let gx = gap((a.at[0], a.at[2]), (b.at[0], b.at[2]));
    let gy = gap((a.at[1], a.at[3]), (b.at[1], b.at[3]));
    if a.layer == 0 {
        // Edge to edge along the whole of a side. Two pieces that merely
        // cross are two pieces passing.
        let along = |g: f32, p: f32, q: f32| -g >= p.max(q) - 0.01;
        (gx.abs() <= 0.01 && along(gy, a.h(), b.h()))
            || (gy.abs() <= 0.01 && along(gx, a.w(), b.w()))
    } else {
        gx <= 10.0 && gy < -4.0
    }
}

/// How far `b` landed from where `a`'s own move puts it, in surface pixels.
fn stray(a: &Quad, b: &Quad) -> f32 {
    let mut worst = 0.0f32;
    for axis in 0..2 {
        let size = (a.at[axis + 2] - a.at[axis]) + (b.at[axis + 2] - b.at[axis]);
        let placed = (a.to[axis + 2] - a.to[axis]) + (b.to[axis + 2] - b.to[axis]);
        let k = placed as f32 / size.max(0.01);
        let want = (b.at[axis] - a.at[axis]) * k;
        // The scale read off two short sides is a rounding out.
        let slack = (b.at[axis] - a.at[axis]).abs() * 1.0 / size.max(0.01);
        let off = ((b.to[axis] - a.to[axis]) as f32 - want).abs() - slack;
        worst = worst.max(off);
    }
    worst
}

fn overlaps(a: [f32; 4], b: [f32; 4]) -> (f32, f32) {
    (
        -gap((a[0], a[2]), (b[0], b[2])),
        -gap((a[1], a[3]), (b[1], b[3])),
    )
}

fn joined(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

/// The faults of `placement`. `settled`: nothing is sliding this frame, so
/// what stands on what, and what stands apart, is the screen's own
/// arrangement and not two pieces passing.
pub fn faults(placement: &Placement, settled: bool) -> Vec<Fault> {
    let layers = quads(placement);
    let group = placement.group;
    let mut out = Vec::new();
    // A rounding each side of a seam, on each axis.
    let tolerance = 2.0;
    let fault = |kind, a: &Quad, b: &Quad| Fault {
        kind,
        group,
        before: [a.at, b.at],
        after: [a.to, b.to],
    };
    // Pieces, as union-find over every visible quad.
    let all: Vec<Quad> = layers.iter().flatten().copied().collect();
    let starts: Vec<usize> = layers
        .iter()
        .scan(0, |n, l| {
            let at = *n;
            *n += l.len();
            Some(at)
        })
        .collect();
    let mut parent: Vec<usize> = (0..all.len()).collect();
    let link = |parent: &mut Vec<usize>, a: usize, b: usize| {
        let (ra, rb) = (super::root(parent, a), super::root(parent, b));
        parent[ra] = rb;
    };
    for (l, start) in layers.iter().zip(&starts) {
        for i in 1..l.len() {
            let (a, b) = (&l[i - 1], &l[i]);
            // Two named pieces that meet in passing.
            let passing = !settled && a.glide.is_some() && b.glide.is_some() && a.glide != b.glide;
            // One in a listed window, the other wholly past its edge: two
            // windows side by side.
            let parted = placement.windows.iter().any(|w| {
                let w = super::stage_rect(*w);
                let part = |q: &Quad| {
                    let (x, y) = overlaps(q.at, w);
                    (x > 0.01 && y > 0.01, x >= q.w() - 0.01 && y >= q.h() - 0.01)
                };
                let (pa, pb) = (part(a), part(b));
                (pa.1 && !pb.0) || (pb.1 && !pa.0)
            });
            if passing || parted || !drawn_as_one(a, b) {
                continue;
            }
            link(&mut parent, start + i - 1, start + i);
            // A shared edge stays shared: no seam between the two.
            let seam = a.layer == 0
                && (0..2).any(|x| {
                    let along = gap((a.at[1 - x], a.at[3 - x]), (b.at[1 - x], b.at[3 - x]));
                    let shared = along < -0.5
                        && ((a.at[x + 2] - b.at[x]).abs() < 0.01
                            || (b.at[x + 2] - a.at[x]).abs() < 0.01);
                    shared && (a.to[x].max(b.to[x]) - a.to[x + 2].min(b.to[x + 2])) > 0
                });
            if seam || stray(a, b) > tolerance {
                out.push(fault(FaultKind::Torn, a, b));
            }
        }
    }
    if settled {
        // Each glyph stands on the last plate drawn under it.
        for (l, start) in layers.iter().zip(&starts).skip(1) {
            for (i, g) in l.iter().enumerate() {
                let (cx, cy) = ((g.at[0] + g.at[2]) / 2.0, (g.at[1] + g.at[3]) / 2.0);
                let plate = layers[0].iter().rposition(|p| {
                    p.w() >= 12.0
                        && p.h() >= 8.0
                        && p.at[0] <= cx
                        && cx < p.at[2]
                        && p.at[1] <= cy
                        && cy < p.at[3]
                });
                let Some(pi) = plate else { continue };
                link(&mut parent, starts[0] + pi, start + i);
                if stray(&layers[0][pi], g) > tolerance {
                    out.push(fault(FaultKind::Torn, &layers[0][pi], g));
                }
            }
        }
        // A label cell stands on the plate drawn before it.
        for (i, q) in layers[0].iter().enumerate() {
            let under = layers[0][..i].iter().rposition(|p| {
                p.h() >= 8.0
                    && p.w() * p.h() > 2.0 * q.w() * q.h()
                    && p.at[0] <= q.at[0]
                    && p.at[1] <= q.at[1]
                    && p.at[2] >= q.at[2]
                    && p.at[3] >= q.at[3]
            });
            if let Some(pi) = under {
                link(&mut parent, starts[0] + pi, starts[0] + i);
                if stray(&layers[0][pi], q) > tolerance {
                    out.push(fault(FaultKind::Torn, &layers[0][pi], q));
                }
            }
        }
        out.extend(window_faults(placement, &all, &mut parent));
    }
    out
}

/// The faults between whole pieces: windows newly over each other, and ones
/// standing past the picture.
fn window_faults(placement: &Placement, all: &[Quad], parent: &mut [usize]) -> Vec<Fault> {
    let group = placement.group;
    let mut boxes: std::collections::BTreeMap<usize, ([f32; 4], [f32; 4])> = Default::default();
    for (i, q) in all.iter().enumerate() {
        let r = super::root(parent, i);
        let to = q.to.map(|v| v as f32);
        boxes
            .entry(r)
            .and_modify(|b| *b = (joined(b.0, q.at), joined(b.1, to)))
            .or_insert((q.at, to));
    }
    // A frame's corners and border strips join nothing by their edges; what
    // they frame does.
    let boxes: Vec<_> = boxes
        .into_values()
        .filter(|b| b.0[2] - b.0[0] >= 12.0 && b.0[3] - b.0[1] >= 8.0)
        .collect();
    let fault = |kind, a: &([f32; 4], [f32; 4]), b: &([f32; 4], [f32; 4])| Fault {
        kind,
        group,
        before: [a.0, b.0],
        after: [a.1.map(|v| v as i32), b.1.map(|v| v as i32)],
    };
    let s = placement.frame.scale as f32;
    let (left, right) = placement.frame.picture_columns();
    let (top, bottom) = (
        placement.frame.origin.1 as f32 + placement.frame.bounds[1] * s,
        placement.frame.origin.1 as f32 + placement.frame.bounds[3] * s,
    );
    let mut out = Vec::new();
    for (i, a) in boxes.iter().enumerate() {
        let on_stage = a.0[0] >= 0.0 && a.0[1] >= 0.0 && a.0[2] <= STAGE_W && a.0[3] <= STAGE_H;
        if on_stage
            && (a.1[0] < left as f32 - 1.0
                || a.1[2] > right as f32 + 1.0
                || a.1[1] < top - 1.0
                || a.1[3] > bottom + 1.0)
        {
            out.push(fault(FaultKind::OffPicture, a, a));
        }
        for b in &boxes[i + 1..] {
            let (wx, wy) = overlaps(a.0, b.0);
            let (px, py) = overlaps(a.1, b.1);
            // Borders that cross by a row are one composition's; a pair that
            // already overlapped may overlap a scale's worth more.
            // A window opened over the screen covers what it covers.
            let within = |r: [f32; 4]| {
                placement.modal.iter().any(|m| {
                    let (x, y) = overlaps(r, super::stage_rect(*m));
                    x > (r[2] - r[0]) / 2.0 && y > (r[3] - r[1]) / 2.0
                })
            };
            if within(a.0) || within(b.0) {
                continue;
            }
            let was = wx > 0.5 && wy > 0.5;
            if !was && px > 2.0 * s && py > 2.0 * s {
                out.push(fault(FaultKind::Overlap, a, b));
            }
        }
    }
    out
}

/// Columns or rows of background left between two quads of a finished list
/// that the builders drew edge to edge: a gap narrower than a stage pixel,
/// between consecutive quads of one row (or column). At a fractional scale
/// this is what rounding a piece's place and its size apart leaves.
/// `px` is the surface pixels to a stage pixel, at the smallest.
pub fn seams(quads: &[[i32; 4]], px: f32) -> Vec<[[i32; 4]; 2]> {
    let mut out = Vec::new();
    for p in quads.windows(2) {
        let (a, b) = (p[0], p[1]);
        if a[2] <= 0 || a[3] <= 0 || b[2] <= 0 || b[3] <= 0 {
            continue;
        }
        for x in 0..2 {
            let y = 1 - x;
            let same_row = (a[y] - b[y]).abs() <= 1 && (a[y + 2] - b[y + 2]).abs() <= 1;
            let (lo, hi) = if a[x] <= b[x] { (a, b) } else { (b, a) };
            let g = hi[x] - (lo[x] + lo[x + 2]);
            let long = a[x + 2].max(b[x + 2]) as f32 >= 8.0 * px;
            if long && same_row && g > 0 && (g as f32) < px.floor() {
                out.push([a, b]);
            }
        }
    }
    out
}
