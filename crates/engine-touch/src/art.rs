//! The controls' picture: one small atlas, drawn by distance so it is sharp
//! at any density, and the quads that show it.

use crate::layout::{Control, Layout, Rect};
use legaia_engine_system::pad::PadButton;

/// One atlas cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cell {
    Of(Control),
    /// An arm of the d-pad, by its button.
    Arm(PadButton),
}

/// White-on-dark RGBA with straight alpha.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Atlas {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    cells: Vec<(Cell, [u32; 4])>,
}

/// A textured rectangle in window pixels. The tint's colour is added to the
/// atlas, its alpha multiplies it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quad {
    pub dst: Rect,
    /// `x, y, w, h` in atlas pixels.
    pub src: [u32; 4],
    pub tint: [f32; 4],
}

const ARMS: [(PadButton, f32, f32); 4] = [
    (PadButton::Up, 0.0, -1.0),
    (PadButton::Right, 1.0, 0.0),
    (PadButton::Down, 0.0, 1.0),
    (PadButton::Left, -1.0, 0.0),
];

/// Letters as strokes in a box 1 wide and 2 tall.
fn strokes(c: char) -> &'static [[f32; 4]] {
    match c {
        'L' => &[[0., 0., 0., 2.], [0., 2., 1., 2.]],
        'R' => &[
            [0., 0., 0., 2.],
            [0., 0., 0.9, 0.],
            [0.9, 0., 0.9, 1.],
            [0.9, 1., 0., 1.],
            [0.4, 1., 1., 2.],
        ],
        '1' => &[[0.2, 0.4, 0.6, 0.], [0.6, 0., 0.6, 2.]],
        '2' => &[
            [0., 0., 1., 0.],
            [1., 0., 1., 1.],
            [1., 1., 0., 1.],
            [0., 1., 0., 2.],
            [0., 2., 1., 2.],
        ],
        'S' => &[
            [1., 0., 0., 0.],
            [0., 0., 0., 1.],
            [0., 1., 1., 1.],
            [1., 1., 1., 2.],
            [1., 2., 0., 2.],
        ],
        'E' => &[
            [1., 0., 0., 0.],
            [0., 0., 0., 2.],
            [0., 1., 0.8, 1.],
            [0., 2., 1., 2.],
        ],
        'C' => &[[1., 0., 0., 0.], [0., 0., 0., 2.], [0., 2., 1., 2.]],
        'T' => &[[0., 0., 1., 0.], [0.5, 0., 0.5, 2.]],
        'A' => &[[0., 2., 0.5, 0.], [0.5, 0., 1., 2.], [0.25, 1.2, 0.75, 1.2]],
        _ => &[],
    }
}

fn segment(px: f32, py: f32, [ax, ay, bx, by]: [f32; 4]) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let t = (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
    (px - ax - t * dx).hypot(py - ay - t * dy)
}

/// Distance to a word centred in a `w` x `h` cell, its letters `cap` tall.
fn word(text: &str, x: f32, y: f32, w: f32, h: f32, cap: f32) -> f32 {
    let u = cap / 2.0;
    let pitch = u * 1.7;
    let n = text.chars().count() as f32;
    let x0 = (w - (n * pitch - (pitch - u))) / 2.0;
    let y0 = (h - cap) / 2.0;
    text.chars()
        .enumerate()
        .flat_map(|(i, c)| {
            let ox = x0 + i as f32 * pitch;
            strokes(c).iter().map(move |s| {
                segment(
                    x,
                    y,
                    [ox + s[0] * u, y0 + s[1] * u, ox + s[2] * u, y0 + s[3] * u],
                )
            })
        })
        .fold(f32::MAX, f32::min)
}

/// Signed distance to a rounded box filling a `w` x `h` cell less one pixel.
fn rounded(x: f32, y: f32, w: f32, h: f32, radius: f32) -> f32 {
    let qx = (x - w / 2.0).abs() - (w / 2.0 - 1.0 - radius);
    let qy = (y - h / 2.0).abs() - (h / 2.0 - 1.0 - radius);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius
}

/// `(shape distance, line distance, line half-width)` at a cell's pixel.
fn sample(cell: Cell, x: f32, y: f32, w: f32, h: f32) -> (f32, f32, f32) {
    let line = (h * 0.035).max(1.0);
    match cell {
        Cell::Of(Control::Dpad) => (rounded(x, y, w, h, w / 2.0 - 1.0), f32::MAX, 0.0),
        Cell::Arm(b) => {
            let (_, dx, dy) = ARMS.iter().copied().find(|a| a.0 == b).unwrap();
            // An arrowhead pointing outward.
            let (cx, cy) = (w / 2.0, h / 2.0);
            let s = w.min(h) * 0.2;
            let p = |along: f32, across: f32| {
                (
                    cx + dx * along * s - dy * across * s,
                    cy + dy * along * s + dx * across * s,
                )
            };
            let (t, l, r) = (p(0.6, 0.0), p(-0.5, 1.0), p(-0.5, -1.0));
            let d = segment(x, y, [l.0, l.1, t.0, t.1]).min(segment(x, y, [r.0, r.1, t.0, t.1]));
            (rounded(x, y, w, h, w.min(h) * 0.16), d, line * 1.4)
        }
        Cell::Of(Control::Button(b)) => {
            let text = match b {
                PadButton::L1 => "L1",
                PadButton::L2 => "L2",
                PadButton::R1 => "R1",
                PadButton::R2 => "R2",
                PadButton::Select => "SELECT",
                PadButton::Start => "START",
                _ => "",
            };
            if !text.is_empty() {
                let cap = if text.len() > 2 { h * 0.3 } else { h * 0.36 };
                return (
                    rounded(x, y, w, h, h * if text.len() > 2 { 0.48 } else { 0.25 }),
                    word(text, x, y, w, h, cap),
                    line,
                );
            }
            let (cx, cy, s) = (w / 2.0, h / 2.0, w * 0.2);
            let d =
                match b {
                    PadButton::Circle => ((x - cx).hypot(y - cy) - s).abs(),
                    PadButton::Cross => segment(x, y, [cx - s, cy - s, cx + s, cy + s])
                        .min(segment(x, y, [cx - s, cy + s, cx + s, cy - s])),
                    PadButton::Square => {
                        let s = s * 0.92;
                        let (dx, dy) = ((x - cx).abs() - s, (y - cy).abs() - s);
                        (dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0)).abs()
                    }
                    _ => {
                        let (t, l, r) = (
                            (cx, cy - s * 1.15),
                            (cx - s * 1.1, cy + s * 0.8),
                            (cx + s * 1.1, cy + s * 0.8),
                        );
                        segment(x, y, [t.0, t.1, l.0, l.1])
                            .min(segment(x, y, [l.0, l.1, r.0, r.1]))
                            .min(segment(x, y, [r.0, r.1, t.0, t.1]))
                    }
                };
            (rounded(x, y, w, h, w / 2.0 - 1.0), d, line * 1.2)
        }
        Cell::Of(Control::Menu) => {
            let d = [-0.16f32, 0.0, 0.16]
                .iter()
                .map(|o| segment(x, y, [w * 0.3, h * (0.5 + o), w * 0.7, h * (0.5 + o)]))
                .fold(f32::MAX, f32::min);
            (rounded(x, y, w, h, h * 0.25), d, line * 1.2)
        }
    }
}

/// An arm's rectangle inside the d-pad's, as the page's CSS places it.
fn arm_rect(pad: Rect, b: PadButton) -> Rect {
    let (long, wide) = (pad.w * 0.36, pad.w * 0.30);
    let mid = (pad.w - wide) / 2.0;
    let far = pad.w - long;
    let (x, y, w, h) = match b {
        PadButton::Up => (mid, 0.0, wide, long),
        PadButton::Down => (mid, far, wide, long),
        PadButton::Left => (0.0, mid, long, wide),
        _ => (far, mid, long, wide),
    };
    Rect {
        x: pad.x + x,
        y: pad.y + y,
        w,
        h,
    }
}

impl Atlas {
    /// Draw the atlas for `layout`, each cell at the size it is shown.
    pub fn new(layout: &Layout) -> Self {
        let mut want: Vec<(Cell, Rect)> = Vec::new();
        for (c, r) in &layout.controls {
            want.push((Cell::Of(*c), *r));
            if *c == Control::Dpad {
                want.extend(ARMS.iter().map(|a| (Cell::Arm(a.0), arm_rect(*r, a.0))));
            }
        }
        // Shelves, a pixel apart.
        let size = |r: &Rect| (r.w.round().max(4.0) as u32, r.h.round().max(4.0) as u32);
        let width = want
            .iter()
            .map(|(_, r)| size(r).0)
            .max()
            .unwrap_or(4)
            .max(64)
            * 3;
        want.sort_by_key(|(_, r)| std::cmp::Reverse(size(r).1));
        let (mut x, mut y, mut shelf) = (0, 0, 0);
        let mut cells = Vec::new();
        for (c, r) in &want {
            let (w, h) = size(r);
            if x + w > width {
                (x, y, shelf) = (0, y + shelf + 1, 0);
            }
            cells.push((*c, [x, y, w, h]));
            x += w + 1;
            shelf = shelf.max(h);
        }
        let height = y + shelf;
        let mut rgba = vec![0u8; (width * height * 4) as usize];
        for (c, [cx, cy, w, h]) in &cells {
            for py in 0..*h {
                for px in 0..*w {
                    let (body, line, half) =
                        sample(*c, px as f32 + 0.5, py as f32 + 0.5, *w as f32, *h as f32);
                    let cover = |d: f32| (0.5 - d).clamp(0.0, 1.0);
                    let fill = cover(body);
                    let rim = cover(body.abs() - (*h as f32 * 0.012).max(0.8)) * 0.75;
                    let ink = cover(line - half).max(rim);
                    // Dark glass under white ink.
                    let glass = fill
                        * match c {
                            Cell::Of(Control::Dpad) => 0.28,
                            _ => 0.5,
                        };
                    let a = ink + glass * (1.0 - ink);
                    let mix = |dark: f32| {
                        if a > 0.0 {
                            (245.0 * ink + dark * glass * (1.0 - ink)) / a
                        } else {
                            0.0
                        }
                    };
                    let o = (((cy + py) * width + cx + px) * 4) as usize;
                    rgba[o] = mix(20.0) as u8;
                    rgba[o + 1] = mix(26.0) as u8;
                    rgba[o + 2] = mix(40.0) as u8;
                    rgba[o + 3] = (a * 255.0).round() as u8;
                }
            }
        }
        Self {
            width,
            height,
            rgba,
            cells,
        }
    }

    fn src(&self, c: Cell) -> [u32; 4] {
        self.cells
            .iter()
            .find(|(k, _)| *k == c)
            .map_or([0; 4], |(_, r)| *r)
    }

    /// The controls of `layout` with the buttons in `held` lit, at `opacity`
    /// percent.
    pub fn quads(&self, layout: &Layout, held: u16, opacity: u8) -> Vec<Quad> {
        let a = f32::from(opacity.min(100)) / 100.0;
        let tint = |on: bool| {
            if on {
                // The page's pressed blue.
                [0.39, 0.53, 0.75, (a * 1.5 + 0.2).min(1.0)]
            } else {
                [0.0, 0.0, 0.0, a]
            }
        };
        let mut out = Vec::new();
        for (c, r) in &layout.controls {
            let on = matches!(c, Control::Button(b) if held & b.mask() != 0);
            out.push(Quad {
                dst: *r,
                src: self.src(Cell::Of(*c)),
                tint: tint(on),
            });
            if *c == Control::Dpad {
                for (b, _, _) in ARMS {
                    out.push(Quad {
                        dst: arm_rect(*r, b),
                        src: self.src(Cell::Arm(b)),
                        tint: tint(held & b.mask() != 0),
                    });
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Insets;

    #[test]
    fn every_quad_shows_ink_from_its_own_cell() {
        let l = Layout::new(1280.0, 720.0, Insets::default(), 2.0, 100);
        let atlas = Atlas::new(&l);
        assert_eq!(atlas.rgba.len() as u32, atlas.width * atlas.height * 4);
        let quads = atlas.quads(&l, PadButton::Cross.mask(), 60);
        assert_eq!(quads.len(), 16, "12 controls and the d-pad's arms");
        for q in &quads {
            let [x, y, w, h] = q.src;
            assert!(w > 0 && x + w <= atlas.width && y + h <= atlas.height);
            let ink = (y..y + h)
                .flat_map(|py| (x..x + w).map(move |px| (px, py)))
                .filter(|(px, py)| atlas.rgba[((py * atlas.width + px) * 4) as usize] > 200)
                .count();
            assert!(ink > 20, "{:?}", q.src);
        }
        let lit = quads.iter().filter(|q| q.tint[3] > 0.9).count();
        assert_eq!(lit, 1, "the held button alone");
    }
}
