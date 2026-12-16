//! The table renderer's slab clip in retail's integers: what a battle body
//! whose node `+0x42` is raised draws, corner for corner.
//!
//! `FUN_80048A08` hands such a body's objects to `FUN_8001C204` and the table
//! renderer `FUN_8002735C`. The first composes the object's **effect
//! transform** at `0x1F800314`: the base `0x1F8002F4` (the identity, scaled by
//! the node's `+0x72` when that is not `0x1000`), turned by the object-effect
//! row's angles (`+4` Z, `+2` Y, `+0` X), which `MVMVA`s the node position
//! `+0x14`; then turned by the node's angles (`+0x28` Z, `+0x26` Y, `+0x24`
//! X), which `MVMVA`s the object's keyframe translation `0x1F8002C0`; the two
//! products summed are the translation, and the keyframe's angles turn the
//! matrix last (`0x8001C224..0x8001C34C`). Every step is the GTE's: each
//! product floors (`sf = 1`).
//!
//! The renderer `MVMVA`s each corner of a primitive through that transform and
//! keeps the effect `Y` (`MAC2`, `0x800275B0..0x800275E8`); `FUN_80027F00` walks
//! the ring (`v0, v1, v3, v2` for a quad) against the row's bounds and, for a
//! corner past one, writes the crossing on each edge whose other end lies
//! inside (`FUN_80029724`): the fraction `((y_other - bound) << 12) /
//! (y_other - y_here)` (`div`, toward zero), and each of the object-local
//! vertex halfwords, the texel bytes and the colour bytes moved from the
//! other end by `((here - other) * t) >> 12` (`sra`, floored). The kept ring
//! is fanned from its first corner (`FUN_80027C6C`) and every corner,
//! synthesised or not, is projected through the draw transform as an object
//! vertex. A fragment discard against the same plane keeps nearly the same
//! pixels, but not the texels: the synthesised corners carry rounded texels
//! and stand on whole vertex units, and the GPU maps each new triangle by its
//! own corners.
//!
//! REF: FUN_8001C204, FUN_8002735C, FUN_80027F00, FUN_80029724, FUN_80027C6C

use super::{GteMat3, mvmva};

/// The effect transform `FUN_8001C204` composes for one object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectTransform {
    pub rot: GteMat3,
    pub tr: [i32; 3],
}

impl EffectTransform {
    /// `scale` the node's `+0x72` (q12), `row` the object-effect row's
    /// angles `[+0, +2, +4]` (X, Y, Z), `pos` the node position `+0x14`,
    /// `node` its angles `[+0x24, +0x26, +0x28]` (X, Y, Z), and `key` the
    /// object's keyframe translation and angles `(t, [x, y, z])`.
    pub fn compose(
        scale: u16,
        row: [i16; 3],
        pos: [i16; 3],
        node: [i16; 3],
        key: ([i16; 3], [i16; 3]),
    ) -> Self {
        let a = |v: i16| (v as u16) & 0xFFF;
        let turn = |m: GteMat3, r: [i16; 3]| {
            m.mul(&GteMat3::rot_z_psx(a(r[2])))
                .mul(&GteMat3::rot_y_psx(a(r[1])))
                .mul(&GteMat3::rot_x_psx(a(r[0])))
        };
        let base = if scale == 0x1000 {
            GteMat3::IDENTITY
        } else {
            super::scale_matrix_columns(&GteMat3::IDENTITY, [i32::from(scale); 3])
        };
        let m = turn(base, row);
        let p = mvmva(&m, [0; 3], pos);
        let m = turn(m, node);
        let t = mvmva(&m, [0; 3], key.0);
        let rot = turn(m, key.1);
        Self {
            rot,
            tr: [p[0] + t[0], p[1] + t[1], p[2] + t[2]],
        }
    }

    /// The effect `Y` of object vertex `v` (`MAC2`).
    pub fn y(&self, v: [i16; 3]) -> i32 {
        mvmva(&self.rot, self.tr, v)[1]
    }
}

/// One corner of a clipped ring: the object-local vertex, its texel and
/// colour, and its effect `Y`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipCorner {
    pub v: [i16; 3],
    pub uv: [u8; 2],
    pub rgb: [u8; 3],
    pub y: i32,
}

/// `FUN_80029724`: `other` moved toward `here` by the q12 fraction `t`.
/// Texels and colours move only when the primitive carries them per corner
/// (`textured`, `gouraud`); a flat colour is `here`'s word.
fn crossing(
    here: &ClipCorner,
    other: &ClipCorner,
    t: i32,
    textured: bool,
    gouraud: bool,
) -> ClipCorner {
    let half = |h: i16, o: i16| (o as i32 + (((h as i32 - o as i32) * t) >> 12)) as i16;
    let byte = |h: u8, o: u8| (o as i32 + (((h as i32 - o as i32) * t) >> 12)) as u8;
    ClipCorner {
        v: std::array::from_fn(|i| half(here.v[i], other.v[i])),
        uv: if textured {
            std::array::from_fn(|i| byte(here.uv[i], other.uv[i]))
        } else {
            here.uv
        },
        rgb: if gouraud {
            std::array::from_fn(|i| byte(here.rgb[i], other.rgb[i]))
        } else {
            here.rgb
        },
        // Not read again: the walk tests the ring's own corners only.
        y: 0,
    }
}

/// `FUN_80027F00` over one ring: each corner in order either stays
/// (`lo <= y <= hi`) or gives way to the crossings on its edge from the
/// corner before it, then on its edge to the corner after it, each made only
/// when that neighbour lies strictly inside the bound it passed. Each kept
/// corner comes with the ring index of the corner it is or replaced.
pub fn clip_ring(
    ring: &[ClipCorner],
    lo: i32,
    hi: i32,
    textured: bool,
    gouraud: bool,
) -> Vec<(usize, ClipCorner)> {
    let n = ring.len();
    let mut out = Vec::with_capacity(n + 2);
    for k in 0..n {
        let here = &ring[k];
        let prev = &ring[(k + n - 1) % n];
        let next = &ring[(k + 1) % n];
        let mut outside = false;
        let frac = |o: &ClipCorner, b: i32| (((o.y - b) as i64) << 12) / i64::from(o.y - here.y);
        if here.y < lo {
            outside = true;
            if lo < prev.y {
                out.push((
                    k,
                    crossing(here, prev, frac(prev, lo) as i32, textured, gouraud),
                ));
            }
            if lo < next.y {
                out.push((
                    k,
                    crossing(here, next, frac(next, lo) as i32, textured, gouraud),
                ));
            }
        }
        if hi < here.y {
            outside = true;
            if prev.y < hi {
                out.push((
                    k,
                    crossing(here, prev, frac(prev, hi) as i32, textured, gouraud),
                ));
            }
            if next.y < hi {
                out.push((
                    k,
                    crossing(here, next, frac(next, hi) as i32, textured, gouraud),
                ));
            }
        }
        if !outside {
            out.push((k, *here));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(v: [i16; 3], uv: [u8; 2], y: i32) -> ClipCorner {
        ClipCorner {
            v,
            uv,
            rgb: [128; 3],
            y,
        }
    }

    /// A triangle with two corners past the low bound keeps its inside
    /// corner and the two crossings, each moved from the inside end.
    #[test]
    fn two_corners_past_the_bound() {
        let ring = [
            c([0, 100, 0], [10, 10], 100),
            c([0, -50, 0], [10, 70], -50),
            c([30, -60, 0], [40, 70], -60),
        ];
        let out: Vec<_> = clip_ring(&ring, 0, 1000, true, false)
            .into_iter()
            .map(|(_, c)| c)
            .collect();
        assert_eq!(out.len(), 3);
        assert_eq!(out[0].v, [0, 100, 0]);
        // t = (100 << 12) / 150 = 2730: 100 + (-150 * 2730 >> 12) = 0.
        assert_eq!(out[1].v, [0, 0, 0]);
        assert_eq!(out[1].uv, [10, 49]);
        // From the third corner's own edge to the first: t = 2560.
        assert_eq!(out[2].v[1], 0);
    }

    /// A ring wholly inside comes back as it went in.
    #[test]
    fn a_ring_inside_stays() {
        let ring = [
            c([0, 0, 0], [0, 0], 5),
            c([1, 0, 0], [1, 0], 6),
            c([0, 1, 0], [0, 1], 7),
        ];
        let out: Vec<_> = clip_ring(&ring, 0, 10, true, true)
            .into_iter()
            .map(|(_, c)| c)
            .collect();
        assert_eq!(out, ring.to_vec());
    }

    /// An unscaled, unturned transform is the vertex plus the translations.
    #[test]
    fn the_plain_transform_adds_the_translations() {
        let e = EffectTransform::compose(0x1000, [0; 3], [5, -7, 9], [0; 3], ([1, 2, 3], [0; 3]));
        assert_eq!(e.tr, [6, -5, 12]);
        assert_eq!(e.y([0, 10, 0]), 5);
    }
}
