//! Leaving out what stands wholly outside the picture.
//!
//! A scene submits every mesh it placed, and the blend pass draws one run per
//! semi-transparent primitive, so a large map spends most of its frame on
//! geometry the GPU then clips away. The tests here drop a mesh, or one
//! semi-transparent primitive, only when all of its corners lie outside the
//! same edge of the picture, so the pixels are the same with and without them.
//!
//! PSX mode is left alone: its vertex stage moves corners (the GTE's register
//! limits, the snap), so a corner's clip position is not known here.

use super::*;
use glam::{Mat4, Vec4};

/// Slack on an edge, as a share of `w`: more than a temporal frame's jitter.
const SLACK: f32 = 0.02;

/// Which edges of the picture a frame's corners are tested against.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ViewCull {
    on: bool,
    /// Test the top and bottom edges too. Off where the vertex stage moves a
    /// corner up or down (the overworld's bend).
    rows: bool,
}

/// One draw's place against the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Seen {
    /// Wholly outside one edge.
    Out,
    /// Across an edge: its primitives are worth a test each.
    Part,
    /// Wholly inside every tested edge.
    Whole,
}

impl ViewCull {
    /// Per tested edge, whether `c` lies outside it.
    fn outside(&self, c: Vec4) -> [bool; 5] {
        let edge = c.w + c.w.abs() * SLACK;
        [
            c.w <= 0.0,
            c.x > edge,
            -c.x > edge,
            self.rows && c.y > edge,
            self.rows && -c.y > edge,
        ]
    }

    /// Where the model-space box `(lo, hi)` stands under `mvp`.
    pub(super) fn draw(&self, mvp: &Mat4, (lo, hi): &([f32; 3], [f32; 3])) -> Seen {
        if !self.on {
            return Seen::Whole;
        }
        let mut all = [true; 5];
        let mut any = false;
        for i in 0..8usize {
            let at = |k: usize| if i >> k & 1 == 0 { lo[k] } else { hi[k] };
            let out = self.outside(*mvp * Vec4::new(at(0), at(1), at(2), 1.0));
            for (a, o) in all.iter_mut().zip(out) {
                *a &= o;
                any |= o;
            }
        }
        match (all.contains(&true), any) {
            (true, _) => Seen::Out,
            (false, true) => Seen::Part,
            (false, false) => Seen::Whole,
        }
    }

    /// Whether a primitive of a draw that stands `seen` can reach the picture.
    pub(super) fn prim(&self, seen: Seen, mvp: &Mat4, corners: &[[f32; 3]; 4]) -> bool {
        match seen {
            Seen::Out => false,
            Seen::Whole => true,
            Seen::Part => {
                let mut all = [true; 5];
                for &[x, y, z] in corners {
                    let out = self.outside(*mvp * Vec4::new(x, y, z, 1.0));
                    for (a, o) in all.iter_mut().zip(out) {
                        *a &= o;
                    }
                }
                !all.contains(&true)
            }
        }
    }
}

impl Renderer {
    /// The frame's test, off in PSX mode.
    pub(super) fn view_cull(&self) -> ViewCull {
        ViewCull {
            on: !self.psx_mode.get(),
            rows: self.overworld_curve.get() == 0.0 && self.overworld_curve_bias.get() == 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> Mat4 {
        glam::camera::rh::proj::directx::perspective(1.0, 1.0, 1.0, 100.0)
    }

    const FLAT: ViewCull = ViewCull {
        on: true,
        rows: true,
    };

    #[test]
    fn a_box_is_out_only_past_one_edge() {
        let m = view();
        let t = |c: ViewCull, lo, hi| c.draw(&m, &(lo, hi));
        assert_eq!(t(FLAT, [-1.0, -1.0, -20.0], [1.0, 1.0, -10.0]), Seen::Whole);
        assert_eq!(t(FLAT, [0.0, 0.0, -20.0], [90.0, 1.0, -10.0]), Seen::Part);
        assert_eq!(t(FLAT, [80.0, 0.0, -20.0], [90.0, 1.0, -10.0]), Seen::Out);
        assert_eq!(t(FLAT, [-1.0, -1.0, 5.0], [1.0, 1.0, 9.0]), Seen::Out);
        // The picture stands inside a box no corner of which is in it.
        assert_eq!(
            t(FLAT, [-90.0, -90.0, -20.0], [90.0, 90.0, 5.0]),
            Seen::Part
        );
        // A bent frame says nothing about the rows, PSX mode about nothing.
        let above = ([-1.0, 80.0, -20.0], [1.0, 90.0, -10.0]);
        assert_eq!(FLAT.draw(&m, &above), Seen::Out);
        let bent = ViewCull {
            rows: false,
            ..FLAT
        };
        assert_eq!(bent.draw(&m, &above), Seen::Whole);
        let off = ViewCull { on: false, ..FLAT };
        assert_eq!(off.draw(&m, &above), Seen::Whole);
    }

    #[test]
    fn a_primitive_across_the_picture_stays() {
        let m = view();
        let quad = |x0: f32, x1: f32| {
            [
                [x0, 0.0, -10.0],
                [x1, 0.0, -10.0],
                [x0, 1.0, -10.0],
                [x1, 1.0, -10.0],
            ]
        };
        assert!(FLAT.prim(Seen::Part, &m, &quad(-90.0, 90.0)));
        assert!(!FLAT.prim(Seen::Part, &m, &quad(80.0, 90.0)));
        assert!(FLAT.prim(Seen::Whole, &m, &quad(80.0, 90.0)));
        assert!(!FLAT.prim(Seen::Out, &m, &quad(-1.0, 1.0)));
    }
}
