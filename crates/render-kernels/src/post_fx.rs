//! The spatial post-processing enhancement's response (NOT retail): what the
//! anti-aliasing, sharpening and colour-grade passes run on, shared by both
//! play hosts.
//!
//! The passes are host code - the native renderer's `renderer/post_fx.rs`
//! and the play page's `site/js/webgl-post-fx.js`, a GLSL transcription the
//! `post_fx_parity` test holds to the WGSL - but the numbers come from here:
//! the grade preset's shader words ([`GradeParams`]), the sharpening
//! strength's RCAS weight ([`rcas_sharpness`]), and the two lookup tables
//! SMAA's blend-weight pass reads ([`smaa_area_tex`], [`smaa_search_tex`]),
//! generated rather than embedded.
//!
//! The chain runs on the resolved 3D frame, after bloom and temporal AA and
//! before the screen-space layers: anti-aliasing first, then sharpening, then the
//! grade. With every knob at its default ([`PostFx::active`] false) no pass
//! runs and the frame is the one drawn without the feature.

use legaia_engine_camera::post_fx::{ColorGrade, SHARPEN_MAX, SpatialAa};

/// The luma weights the grade and the edge detectors read (Rec. 709).
pub const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];

/// One frame's spatial post-processing settings, as the persisted options
/// carry them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PostFx {
    pub aa: SpatialAa,
    /// Sharpening strength, `0..=100` percent; `0` runs no sharpening.
    pub sharpen: u8,
    pub grade: ColorGrade,
}

impl PostFx {
    /// Whether any pass runs. `false` is the frame without the feature.
    pub fn active(&self) -> bool {
        self.aa != SpatialAa::Off || self.sharpen > 0 || self.grade != ColorGrade::Off
    }

    /// The settings a frame draws with under the PlayStation pixel look
    /// (`psx_mode`): it never runs the anti-aliasing, which would smooth
    /// the retail picture's own pixel edges (as it never runs temporal AA).
    /// Sharpening and the grade are the player's explicit choices and stay.
    pub fn under_psx(self, psx_mode: bool) -> Self {
        if psx_mode {
            Self {
                aa: SpatialAa::Off,
                ..self
            }
        } else {
            self
        }
    }

    /// Whether the closing pass (sharpening and / or the grade) runs.
    pub fn finishes(&self) -> bool {
        self.sharpen > 0 || self.grade != ColorGrade::Off
    }

    /// The page's packet (`play_post_fx_params`): `[aa mode (0 off, 1 FXAA,
    /// 2 SMAA), RCAS sharpness, grade on (0 / 1), 0, the four tint words,
    /// the four look words]` ([`GradeParams::words`]).
    pub fn page_words(&self) -> [f32; 12] {
        let g = GradeParams::for_preset(self.grade).words();
        [
            match self.aa {
                SpatialAa::Off => 0.0,
                SpatialAa::Fxaa => 1.0,
                SpatialAa::Smaa => 2.0,
            },
            rcas_sharpness(self.sharpen),
            if self.grade == ColorGrade::Off {
                0.0
            } else {
                1.0
            },
            0.0,
            g[0],
            g[1],
            g[2],
            g[3],
            g[4],
            g[5],
            g[6],
            g[7],
        ]
    }
}

/// The RCAS lobe weight for a sharpening strength: `0` (no sharpening) at
/// `0`, then AMD's `exp2(-stops)` with the stops falling from 2 (gentle) at
/// the first notch to 0 (the strongest RCAS draws) at [`SHARPEN_MAX`].
pub fn rcas_sharpness(sharpen: u8) -> f32 {
    if sharpen == 0 {
        return 0.0;
    }
    let s = f32::from(sharpen.min(SHARPEN_MAX)) / f32::from(SHARPEN_MAX);
    (-2.0 * (1.0 - s)).exp2()
}

/// A colour grade's response. Applied in display space (the frame is
/// UNORM, gamma-encoded) in this order: `pow(c, gamma)`, the white-balance
/// tint, vibrance and saturation about the pixel's luma, then a smoothstep
/// contrast S blended in by `s_curve`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradeParams {
    /// Per-channel gain, normalised so a grey keeps its luma.
    pub tint: [f32; 3],
    /// Display-response exponent (`1` = none).
    pub gamma: f32,
    /// Extra saturation for muted colours, falling to none for a fully
    /// saturated one.
    pub vibrance: f32,
    /// Saturation gain (`1` = none).
    pub saturation: f32,
    /// How much of the smoothstep S-curve replaces the identity, `0..=1`.
    pub s_curve: f32,
}

impl GradeParams {
    /// The identity grade.
    pub const IDENTITY: Self = Self {
        tint: [1.0, 1.0, 1.0],
        gamma: 1.0,
        vibrance: 0.0,
        saturation: 1.0,
        s_curve: 0.0,
    };

    /// The response for a preset ([`ColorGrade::Off`] is the identity).
    pub fn for_preset(g: ColorGrade) -> Self {
        let tinted = |t: [f32; 3]| {
            let l = t[0] * LUMA[0] + t[1] * LUMA[1] + t[2] * LUMA[2];
            [t[0] / l, t[1] / l, t[2] / l]
        };
        match g {
            ColorGrade::Off => Self::IDENTITY,
            ColorGrade::Vivid => Self {
                vibrance: 0.45,
                saturation: 1.05,
                s_curve: 0.2,
                ..Self::IDENTITY
            },
            ColorGrade::Warm => Self {
                tint: tinted([1.07, 1.0, 0.86]),
                vibrance: 0.1,
                ..Self::IDENTITY
            },
            ColorGrade::Cool => Self {
                tint: tinted([0.90, 0.98, 1.10]),
                ..Self::IDENTITY
            },
            ColorGrade::CrtGamma => Self {
                gamma: 2.5 / 2.2,
                ..Self::IDENTITY
            },
        }
    }

    /// The two shader words: `[tint.rgb, gamma]` and `[vibrance,
    /// saturation, s_curve, 0]`.
    pub fn words(&self) -> [f32; 8] {
        [
            self.tint[0],
            self.tint[1],
            self.tint[2],
            self.gamma,
            self.vibrance,
            self.saturation,
            self.s_curve,
            0.0,
        ]
    }

    /// The grade of one display-space colour - the law the passes run, for
    /// the tests and any CPU-side preview.
    pub fn apply(&self, c: [f32; 3]) -> [f32; 3] {
        let mut x = c.map(|v| v.max(0.0).powf(self.gamma));
        for (v, t) in x.iter_mut().zip(self.tint) {
            *v *= t;
        }
        let l = x[0] * LUMA[0] + x[1] * LUMA[1] + x[2] * LUMA[2];
        let sat = x[0].max(x[1]).max(x[2]) - x[0].min(x[1]).min(x[2]);
        let k = self.saturation * (1.0 + self.vibrance * (1.0 - sat.clamp(0.0, 1.0)));
        x.map(|v| {
            let v = (l + (v - l) * k).clamp(0.0, 1.0);
            let s = v * v * (3.0 - 2.0 * v);
            v + (s - v) * self.s_curve
        })
    }
}

/// SMAA's area texture size (`SMAA_AREATEX_*`): 160 x 560 texels, two
/// channels.
pub const SMAA_AREA_SIZE: (usize, usize) = (160, 560);
/// SMAA's search texture size (`SMAA_SEARCHTEX_PACKED_SIZE`): 64 x 16
/// texels, one channel.
pub const SMAA_SEARCH_SIZE: (usize, usize) = (64, 16);

/// SMAA's area lookup texture, `RG8` rows top to bottom: the coverage on
/// each side of an edge for every crossing-edge pattern and pair of
/// distances to the line's ends.
///
/// Generated here by a port of the reference generator (`Scripts/AreaTex.py`
/// of Jorge Jimenez et al.'s SMAA, MIT licence: Copyright (C) 2013 Jorge
/// Jimenez, Jose I. Echevarria, Belen Masia, Fernando Navarro, Diego
/// Gutierrez) instead of embedding its 175 KB table. Only subsample slice 0,
/// the one SMAA 1x reads, is filled; the temporal / multisample slices below
/// it stay zero.
pub fn smaa_area_tex() -> &'static [u8] {
    static TEX: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    TEX.get_or_init(smaa_tables::area_tex)
}

/// SMAA's search lookup texture, `R8` rows top to bottom: how far the last
/// step of a line search overshot, from one bilinear fetch of the edges.
/// Ported from the reference `Scripts/SearchTex.py` (same licence as
/// [`smaa_area_tex`]).
pub fn smaa_search_tex() -> &'static [u8] {
    static TEX: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    TEX.get_or_init(smaa_tables::search_tex)
}

mod smaa_tables {
    //! Ports of SMAA's lookup-texture generators (`Scripts/AreaTex.py`,
    //! `Scripts/SearchTex.py`; MIT, Copyright (C) 2013 Jorge Jimenez, Jose
    //! I. Echevarria, Belen Masia, Fernando Navarro, Diego Gutierrez). The
    //! arithmetic is the scripts' own, in `f64` as Python runs it, and each
    //! texel is stored as their `int(255 * a)`.

    use super::{SMAA_AREA_SIZE, SMAA_SEARCH_SIZE};

    const SIZE_ORTHO: usize = 16;
    const SIZE_DIAG: usize = 20;
    const SAMPLES_DIAG: usize = 30;
    const SMOOTH_MAX_DISTANCE: f64 = 32.0;

    const EDGES_ORTHO: [(usize, usize); 16] = [
        (0, 0),
        (3, 0),
        (0, 3),
        (3, 3),
        (1, 0),
        (4, 0),
        (1, 3),
        (4, 3),
        (0, 1),
        (3, 1),
        (0, 4),
        (3, 4),
        (1, 1),
        (4, 1),
        (1, 4),
        (4, 4),
    ];
    const EDGES_DIAG: [(usize, usize); 16] = [
        (0, 0),
        (1, 0),
        (0, 2),
        (1, 2),
        (2, 0),
        (3, 0),
        (2, 2),
        (3, 2),
        (0, 1),
        (1, 1),
        (0, 3),
        (1, 3),
        (2, 1),
        (3, 1),
        (2, 3),
        (3, 3),
    ];

    type V2 = (f64, f64);

    fn add(a: V2, b: V2) -> V2 {
        (a.0 + b.0, a.1 + b.1)
    }

    fn lerp(a: f64, b: f64, p: f64) -> f64 {
        a + (b - a) * p
    }

    fn to_byte(a: f64) -> u8 {
        (255.0 * a) as u8
    }

    /// The area under the line `p1 -> p2` for the pixel `x..x + 1`, as
    /// `(below, above)`.
    fn ortho_line(p1: V2, p2: V2, x: f64) -> V2 {
        let d = (p2.0 - p1.0, p2.1 - p1.1);
        let x1 = x;
        let x2 = x + 1.0;
        let y1 = p1.1 + d.1 * (x1 - p1.0) / d.0;
        let y2 = p1.1 + d.1 * (x2 - p1.0) / d.0;
        let inside = (x1 >= p1.0 && x1 < p2.0) || (x2 > p1.0 && x2 <= p2.0);
        if !inside {
            return (0.0, 0.0);
        }
        let trapezoid =
            1f64.copysign(y1) == 1f64.copysign(y2) || y1.abs() < 1e-4 || y2.abs() < 1e-4;
        if trapezoid {
            let a = (y1 + y2) / 2.0;
            if a < 0.0 {
                (a.abs(), 0.0)
            } else {
                (0.0, a.abs())
            }
        } else {
            let xc = -p1.1 * d.0 / d.1 + p1.0;
            let fr = xc.fract();
            let a1 = if xc > p1.0 { y1 * fr / 2.0 } else { 0.0 };
            let a2 = if xc < p2.0 {
                y2 * (1.0 - fr) / 2.0
            } else {
                0.0
            };
            let a = if a1.abs() > a2.abs() { a1 } else { -a2 };
            if a < 0.0 {
                (a1.abs(), a2.abs())
            } else {
                (a2.abs(), a1.abs())
            }
        }
    }

    fn smooth_area(d: f64, a1: V2, a2: V2) -> (V2, V2) {
        let b1 = ((a1.0 * 2.0).sqrt() * 0.5, (a1.1 * 2.0).sqrt() * 0.5);
        let b2 = ((a2.0 * 2.0).sqrt() * 0.5, (a2.1 * 2.0).sqrt() * 0.5);
        let p = (d / SMOOTH_MAX_DISTANCE).clamp(0.0, 1.0);
        (
            (lerp(b1.0, a1.0, p), lerp(b1.1, a1.1, p)),
            (lerp(b2.0, a2.0, p), lerp(b2.1, a2.1, p)),
        )
    }

    /// `areaortho(pattern, left, right, 0.0)` - subsample offset 0 only, so
    /// the offset-blended arms of patterns 6 and 9 take their plain branch.
    fn area_ortho(pattern: usize, left: f64, right: f64) -> V2 {
        let d = left + right + 1.0;
        let o1 = 0.5;
        let o2 = 0.5 - 1.0;
        let h = d / 2.0;
        let line = |p1: V2, p2: V2| ortho_line(p1, p2, left);
        match pattern {
            1 if left <= right => line((0.0, o2), (h, 0.0)),
            2 if left >= right => line((h, 0.0), (d, o2)),
            3 => {
                let (a1, a2) = smooth_area(d, line((0.0, o2), (h, 0.0)), line((h, 0.0), (d, o2)));
                (a1.0 + a2.0, a1.1 + a2.1)
            }
            4 if left <= right => line((0.0, o1), (h, 0.0)),
            6 | 14 => line((0.0, o1), (d, o2)),
            7 => line((0.0, o1), (d, o2)),
            8 if left >= right => line((h, 0.0), (d, o1)),
            9 | 11 | 13 => line((0.0, o2), (d, o1)),
            12 => {
                let (a1, a2) = smooth_area(d, line((0.0, o1), (h, 0.0)), line((h, 0.0), (d, o1)));
                (a1.0 + a2.0, a1.1 + a2.1)
            }
            _ => (0.0, 0.0),
        }
    }

    /// The share of the pixel at `p` above the line `p1 -> p2`, by brute
    /// force sampling.
    fn diag_cover(p1: V2, p2: V2, p: V2) -> f64 {
        let inside = |q: V2| {
            if p1 != p2 {
                let (xm, ym) = ((p1.0 + p2.0) / 2.0, (p1.1 + p2.1) / 2.0);
                let a = p2.1 - p1.1;
                let b = p1.0 - p2.0;
                a * (q.0 - xm) + b * (q.1 - ym) > 0.0
            } else {
                true
            }
        };
        let mut n = 0u32;
        let step = (SAMPLES_DIAG - 1) as f64;
        for x in 0..SAMPLES_DIAG {
            for y in 0..SAMPLES_DIAG {
                if inside(add(p, (x as f64 / step, y as f64 / step))) {
                    n += 1;
                }
            }
        }
        f64::from(n) / (SAMPLES_DIAG * SAMPLES_DIAG) as f64
    }

    /// `areadiag(pattern, left, right, (0, 0))`.
    fn area_diag(pattern: usize, left: f64, right: f64) -> V2 {
        let d = left + right + 1.0;
        let dd = (d, d);
        let area = |p1: V2, p2: V2| {
            let a1 = diag_cover(p1, p2, (1.0 + left, left));
            let a2 = diag_cover(p1, p2, (1.0 + left, 1.0 + left));
            (1.0 - a1, a2)
        };
        let avg = |a: V2, b: V2| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        let (o00, o10, o11) = ((0.0, 0.0), (1.0, 0.0), (1.0, 1.0));
        match pattern {
            0 => avg(area(o11, add(o11, dd)), area(o10, add(o10, dd))),
            1 => avg(area(o10, add(o00, dd)), area(o10, add(o10, dd))),
            2 => avg(area(o00, add(o10, dd)), area(o10, add(o10, dd))),
            3 => area(o10, add(o10, dd)),
            4 => avg(area(o11, add(o00, dd)), area(o11, add(o10, dd))),
            5 => avg(area(o11, add(o00, dd)), area(o10, add(o10, dd))),
            6 => area(o11, add(o10, dd)),
            7 => avg(area(o11, add(o10, dd)), area(o10, add(o10, dd))),
            8 => avg(area(o00, add(o11, dd)), area(o10, add(o11, dd))),
            9 => area(o10, add(o11, dd)),
            10 => avg(area(o00, add(o11, dd)), area(o10, add(o10, dd))),
            11 => avg(area(o10, add(o11, dd)), area(o10, add(o10, dd))),
            12 => area(o11, add(o11, dd)),
            13 => avg(area(o11, add(o11, dd)), area(o10, add(o11, dd))),
            14 => avg(area(o11, add(o11, dd)), area(o11, add(o10, dd))),
            _ => avg(area(o11, add(o11, dd)), area(o10, add(o10, dd))),
        }
    }

    pub(super) fn area_tex() -> Vec<u8> {
        let (w, h) = SMAA_AREA_SIZE;
        let mut tex = vec![0u8; w * h * 2];
        let mut put = |x: usize, y: usize, a: V2| {
            let i = (y * w + x) * 2;
            tex[i] = to_byte(a.0);
            tex[i + 1] = to_byte(a.1);
        };
        for (pattern, &(ex, ey)) in EDGES_ORTHO.iter().enumerate() {
            for left in 0..SIZE_ORTHO {
                for right in 0..SIZE_ORTHO {
                    // The ortho distances are stored quadratically compressed.
                    let a = area_ortho(pattern, (left * left) as f64, (right * right) as f64);
                    put(left + SIZE_ORTHO * ex, right + SIZE_ORTHO * ey, a);
                }
            }
        }
        for (pattern, &(ex, ey)) in EDGES_DIAG.iter().enumerate() {
            for left in 0..SIZE_DIAG {
                for right in 0..SIZE_DIAG {
                    let a = area_diag(pattern, left as f64, right as f64);
                    put(
                        5 * SIZE_ORTHO + left + SIZE_DIAG * ex,
                        right + SIZE_DIAG * ey,
                        a,
                    );
                }
            }
        }
        tex
    }

    /// `[e0, e1, e2, e3]` -> the bilinear fetch SearchTex.py keys on.
    fn bilinear(e: [f64; 4]) -> f64 {
        let a = lerp(e[0], e[1], 1.0 - 0.25);
        let b = lerp(e[2], e[3], 1.0 - 0.25);
        lerp(a, b, 1.0 - 0.125)
    }

    fn edges_for(v: f64) -> Option<[f64; 4]> {
        (0..16u32)
            .map(|i| {
                [
                    f64::from((i >> 3) & 1),
                    f64::from((i >> 2) & 1),
                    f64::from((i >> 1) & 1),
                    f64::from(i & 1),
                ]
            })
            .find(|&e| bilinear(e) == v)
    }

    fn delta_left(left: [f64; 4], top: [f64; 4]) -> u8 {
        let mut d = 0;
        if top[3] == 1.0 {
            d += 1;
        }
        if d == 1 && top[2] == 1.0 && left[1] != 1.0 && left[3] != 1.0 {
            d += 1;
        }
        d
    }

    fn delta_right(left: [f64; 4], top: [f64; 4]) -> u8 {
        let mut d = 0;
        if top[3] == 1.0 && left[1] != 1.0 && left[3] != 1.0 {
            d += 1;
        }
        if d == 1 && top[2] == 1.0 && left[0] != 1.0 && left[2] != 1.0 {
            d += 1;
        }
        d
    }

    pub(super) fn search_tex() -> Vec<u8> {
        // The script's 66 x 33 image, then its crop to rows 17..33 and its
        // vertical flip.
        let mut full = [[0u8; 66]; 33];
        for (y, row) in full.iter_mut().enumerate() {
            for x in 0..33 {
                let (Some(l), Some(t)) =
                    (edges_for(0.03125 * x as f64), edges_for(0.03125 * y as f64))
                else {
                    continue;
                };
                row[x] = 127 * delta_left(l, t);
                row[33 + x] = 127 * delta_right(l, t);
            }
        }
        let (w, h) = SMAA_SEARCH_SIZE;
        let mut tex = vec![0u8; w * h];
        for r in 0..h {
            let src = &full[17 + (h - 1 - r)];
            tex[r * w..(r + 1) * w].copy_from_slice(&src[..w]);
        }
        tex
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// PSX mode drops the anti-aliasing alone: SMAA (the persisted default)
    /// runs no pass there, and the player's sharpening and grade stay.
    #[test]
    fn psx_mode_never_anti_aliases() {
        let smaa = PostFx {
            aa: SpatialAa::Smaa,
            ..PostFx::default()
        };
        assert!(smaa.active());
        assert!(!smaa.under_psx(true).active());
        assert_eq!(smaa.under_psx(false), smaa);
        let graded = PostFx {
            aa: SpatialAa::Fxaa,
            sharpen: 40,
            grade: ColorGrade::Warm,
        };
        assert_eq!(
            graded.under_psx(true),
            PostFx {
                aa: SpatialAa::Off,
                ..graded
            }
        );
    }

    #[test]
    fn defaults_run_no_pass() {
        assert!(!PostFx::default().active());
        assert_eq!(
            GradeParams::for_preset(ColorGrade::Off),
            GradeParams::IDENTITY
        );
        assert_eq!(rcas_sharpness(0), 0.0);
        assert_eq!(rcas_sharpness(100), 1.0);
        assert!(rcas_sharpness(20) > 0.0 && rcas_sharpness(20) < rcas_sharpness(60));
    }

    #[test]
    fn grades_keep_grey_and_identity_is_identity() {
        for g in ColorGrade::ALL {
            let p = GradeParams::for_preset(g);
            for v in [0.0, 0.25, 0.5, 1.0] {
                let out = p.apply([v, v, v]);
                // A tint is normalised on luma, so a grey stays (near) grey
                // in luma; gamma and the S-curve move it on purpose.
                let l = out[0] * LUMA[0] + out[1] * LUMA[1] + out[2] * LUMA[2];
                if g == ColorGrade::Warm || g == ColorGrade::Cool {
                    assert!((l - v).abs() < 0.02, "{g:?} {v} -> {out:?}");
                }
            }
        }
        let c = [0.3, 0.6, 0.9];
        assert_eq!(GradeParams::IDENTITY.apply(c), c);
        let warm = GradeParams::for_preset(ColorGrade::Warm).apply([0.5; 3]);
        assert!(warm[0] > warm[2]);
        let crt = GradeParams::for_preset(ColorGrade::CrtGamma).apply([0.5; 3]);
        assert!(crt[0] < 0.5, "the CRT response darkens the midtones");
    }

    /// Spot values of the generated tables against the reference
    /// generators' published output (`AreaTex.h` / `SearchTex.h`).
    #[test]
    fn smaa_tables_match_the_reference_generators() {
        let search = smaa_search_tex();
        assert_eq!(search.len(), 64 * 16);
        // The reference SearchTex.h's first row.
        let row0: Vec<u8> = search[..14].to_vec();
        assert_eq!(
            row0,
            [
                0xfe, 0xfe, 0x00, 0x7f, 0x7f, 0x00, 0x00, 0xfe, 0xfe, 0x00, 0x7f, 0x7f, 0x00, 0x00
            ]
        );
        let area = smaa_area_tex();
        assert_eq!(area.len(), 160 * 560 * 2);
        // Pattern 0 (no crossing edge) and 15 (crossed both ends) carry no
        // area; the L pattern 1 at distance (0, 0) does.
        assert_eq!(&area[..2], &[0, 0]);
        let at = |x: usize, y: usize| {
            let i = (y * 160 + x) * 2;
            (area[i], area[i + 1])
        };
        assert_eq!(at(64 + 1, 64 + 1), (0, 0));
        assert_ne!(at(48, 0), (0, 0), "pattern 1 at (0, 0)");
        // Nothing past the 1x slice.
        assert!(area[160 * 80 * 2..].iter().all(|&b| b == 0));
    }

    /// The generated tables byte for byte against the reference repository's
    /// `Textures/AreaTex.h` and `Textures/SearchTex.h` (MIT; not vendored
    /// here), when `SMAA_REFERENCE_DIR` names a directory holding them. The
    /// area texture is compared over the 1x slice: the orthogonal rows
    /// `0..80` in the left half and the diagonal rows `0..80` in the right.
    #[test]
    fn smaa_tables_match_the_reference_headers_when_given() {
        let Some(dir) = std::env::var_os("SMAA_REFERENCE_DIR") else {
            return;
        };
        let bytes = |file: &str, array: &str| -> Vec<u8> {
            let text = std::fs::read_to_string(std::path::Path::new(&dir).join(file))
                .unwrap_or_else(|e| panic!("{file}: {e}"));
            let body = text.split(array).nth(1).expect("array");
            body.split("0x")
                .skip(1)
                .map(|h| u8::from_str_radix(&h[..2], 16).expect("hex byte"))
                .collect()
        };
        assert_eq!(bytes("SearchTex.h", "searchTexBytes"), smaa_search_tex());
        let want = bytes("AreaTex.h", "areaTexBytes");
        let got = smaa_area_tex();
        assert_eq!(want.len(), got.len());
        let mut bad = Vec::new();
        for y in 0..80 {
            for x in 0..160 {
                let i = (y * 160 + x) * 2;
                for c in 0..2 {
                    if want[i + c] != got[i + c] {
                        bad.push((x, y, c, want[i + c], got[i + c]));
                    }
                }
            }
        }
        assert!(
            bad.is_empty(),
            "{} texels differ, first {:?}",
            bad.len(),
            &bad[..bad.len().min(8)]
        );
    }
}
