//! The retail PSX GTE camera as one view-projection matrix - the projection
//! half every host shares.
//!
//! Retail projects a world point through
//! `screen = H * (R * (v - focus) + tr_eye) / Ez` with
//! `R = Rx(pitch) * Ry(yaw) * Rz(roll)` (the view build `FUN_800172C0` forms
//! it through the Euler kernel `FUN_80026988`) and the GTE control file's screen
//! centre `(OFX, OFY)`. [`psx_camera_vp`] is that transform written as one
//! column-major 4x4, so a host never re-derives it - it feeds the inputs and
//! uploads the matrix.
//!
//! **Frame convention.** Every matrix this module returns is for the **Y-up**
//! render frame: the caller's model matrices carry the PSX `scale(1,-1,1)`
//! (the browser `placementModelScaledY` convention), and the trailing flip
//! factor here cancels it so the retail chain sees the raw Y-down vertex. A
//! host that instead keeps its world state in raw retail Y-down coordinates -
//! the native window's field frame - post-multiplies one more `scale(1,-1,1)`
//! (`FIELD_WORLD_FLIP`) and lands on the same net transform. That one rule
//! covers the field follow camera, the op-`0x45` cutscene shots, the overworld
//! walk view and [`battle_vp`](crate::projection::battle_vp) alike.
//!
//! A scripted shot is the camera globals the op-`0x45` beats and the mover
//! ([`camera_mover`](crate::camera_mover)) write, read by both the native window
//! and the browser play page through `engine-field::frame_step::scripted_view`;
//! neither host arms a glide of its own.
//!
//! REF: FUN_80026988 (the camera's Euler kernel), FUN_800172C0 (the view
//! composition), FUN_801DE084 (the op-`0x45` Configure apply handler).

use crate::projection::{GTE_OFY_NDC_BIAS, PSX_NEAR, SCENE_FAR};

/// Column-major 4x4 multiply: `out = a * b` (the layout WebGL `mat4`,
/// `glam::Mat4::to_cols_array` and this crate's own camera kernels all use).
pub fn mat4_mul(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    let mut out = [0.0f32; 16];
    for c in 0..4 {
        for r in 0..4 {
            let mut s = 0.0;
            for k in 0..4 {
                s += a[k * 4 + r] * b[c * 4 + k];
            }
            out[c * 4 + r] = s;
        }
    }
    out
}

/// Column-major translation matrix.
pub fn mat4_translation(t: [f32; 3]) -> [f32; 16] {
    [
        1.0, 0.0, 0.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        t[0], t[1], t[2], 1.0,
    ]
}

/// Column-major uniform-scale matrix.
pub fn mat4_scale(s: f32) -> [f32; 16] {
    [
        s, 0.0, 0.0, 0.0, //
        0.0, s, 0.0, 0.0, //
        0.0, 0.0, s, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ]
}

/// The single world-space Y negation that converts between the Y-up render
/// frame every kernel here returns and the raw retail Y-down world frame.
/// Its own inverse.
pub const WORLD_FLIP: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, //
    0.0, -1.0, 0.0, 0.0, //
    0.0, 0.0, 1.0, 0.0, //
    0.0, 0.0, 0.0, 1.0,
];

/// The sine of a 12-bit angle as retail's table at `0x80070A2C` holds it:
/// q3.12, truncated toward zero.
fn sin_q12(angle: i32) -> i32 {
    let a = f64::from(angle & 0xFFF) * std::f64::consts::TAU / 4096.0;
    (a.sin() * 4096.0).trunc() as i32
}

/// The Euler matrix `FUN_80026988` builds from three 12-bit angles (pitch,
/// yaw, roll), `[row][column]` in q3.12: `Rx * Ry * Rz` with every product of
/// two table entries floored, the middle two rows' shared products twice.
/// `legaia_render_kernels::battle_intro::euler_rot_psx` is the `i16` matrix
/// the GTE kernels load.
// REF: FUN_80026988
pub fn euler_q12(angles: [i32; 3]) -> [[i32; 3]; 3] {
    let [(sx, cx), (sy, cy), (sz, cz)] = angles.map(|a| (sin_q12(a), sin_q12(a + 0x400)));
    let q = |v: i32| v >> 12;
    let (a, b) = (q(cz * -sy), q(sz * -sy));
    [
        [q(cz * cy), q(-(sz * cy)), sy],
        [
            q(sz * cx) - q(a * sx),
            q(cz * cx) + q(b * sx),
            q(-(cy * sx)),
        ],
        [q(sz * sx) + q(a * cx), q(cz * sx) - q(b * cx), q(cy * cx)],
    ]
}

/// How near a whole 12-bit unit an angle reads as that unit: the round trip
/// through `f32` radians leaves a few ten-thousandths of a unit.
const WHOLE_ANGLE_SLACK: f32 = 0.004;

/// Whether [`camera_rotation`] is the GTE's fixed-point matrix.
static FIXED_POINT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Turn every camera by the GTE's q3.12 matrix ([`camera_rotation_q12`]), for a
/// host drawing PSX mode's 320x240 frame. Off, the camera turns by the exact
/// angles: at a window's resolution the fixed-point matrix's rounding shows as
/// an uneven step in a slow orbit (a tenth of a window pixel from one tick to
/// the next), and no vertex snap is there to want it.
pub fn set_fixed_point(on: bool) {
    FIXED_POINT.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether the camera runs at the GTE's precision ([`set_fixed_point`]).
pub fn fixed_point() -> bool {
    FIXED_POINT.load(std::sync::atomic::Ordering::Relaxed)
}

/// The retail camera rotation `R = Rx(pitch) * Ry(yaw) * Rz(roll)`, the
/// product the Euler kernel `FUN_80026988` forms when `FUN_800172C0` builds
/// the view. Column-major, rotation-only: exact, or in PSX mode the GTE's own
/// ([`set_fixed_point`]).
pub fn camera_rotation(pitch_rad: f32, yaw_rad: f32, roll_rad: f32) -> [f32; 16] {
    if fixed_point() {
        return camera_rotation_q12(pitch_rad, yaw_rad, roll_rad);
    }
    let (sp, cp) = pitch_rad.sin_cos();
    let (sy, cy) = yaw_rad.sin_cos();
    let (sr, cr) = roll_rad.sin_cos();
    let rx: [f32; 16] = [
        1.0, 0.0, 0.0, 0.0, //
        0.0, cp, sp, 0.0, //
        0.0, -sp, cp, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ];
    let ry: [f32; 16] = [
        cy, 0.0, -sy, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        sy, 0.0, cy, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ];
    let rz: [f32; 16] = [
        cr, sr, 0.0, 0.0, //
        -sr, cr, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ];
    mat4_mul(&rx, &mat4_mul(&ry, &rz))
}

/// [`camera_rotation`] as the GTE holds it: the q3.12 matrix [`euler_q12`]
/// builds, over `4096`.
///
/// The table's truncation and the floored products move an element by up to
/// about `2.4 / 4096` against the exact sines, which is a median of a fifth of
/// a pixel on screen and up to three near the eye of a long cutscene shot, so
/// a camera built from exact sines rounds whole rows of corners to the wrong
/// pixel. Retail's angles are whole units. An angle between two (a
/// presentation frame drawn between ticks) takes the blend of the matrices
/// either side of it, so the rotation stays continuous and lands on retail's
/// at each whole unit.
pub fn camera_rotation_q12(pitch_rad: f32, yaw_rad: f32, roll_rad: f32) -> [f32; 16] {
    let (mut lo, mut frac) = ([0i32; 3], [0f32; 3]);
    for (k, rad) in [pitch_rad, yaw_rad, roll_rad].into_iter().enumerate() {
        let units = rad / std::f32::consts::TAU * 4096.0;
        let whole = units.round();
        if (units - whole).abs() <= WHOLE_ANGLE_SLACK {
            lo[k] = whole as i32;
        } else {
            lo[k] = units.floor() as i32;
            frac[k] = units - units.floor();
        }
    }
    let mut m = [[0f32; 3]; 3];
    for corner in 0..8usize {
        let at = |k: usize| (corner >> k) & 1;
        let weight: f32 = (0..3)
            .map(|k| if at(k) == 1 { frac[k] } else { 1.0 - frac[k] })
            .product();
        if weight == 0.0 {
            continue;
        }
        let e = euler_q12(std::array::from_fn(|k| lo[k] + at(k) as i32));
        for (row, er) in m.iter_mut().zip(e) {
            for (v, ev) in row.iter_mut().zip(er) {
                *v += weight * ev as f32 / 4096.0;
            }
        }
    }
    [
        m[0][0], m[1][0], m[2][0], 0.0, //
        m[0][1], m[1][1], m[2][1], 0.0, //
        m[0][2], m[1][2], m[2][2], 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ]
}

/// The inverse of [`camera_rotation`], `[row][column]`. The q3.12 matrix is
/// not quite a rotation (its truncated entries shrink it by up to a
/// thousandth), so its transpose is not its inverse: undone by the transpose,
/// a part locked `4752` units from the eye stands `22` units off.
pub fn camera_rotation_inverse(pitch_rad: f32, yaw_rad: f32, roll_rad: f32) -> [[f32; 3]; 3] {
    let r = camera_rotation(pitch_rad, yaw_rad, roll_rad);
    let m = |row: usize, col: usize| f64::from(r[(col % 3) * 4 + row % 3]);
    // Cyclic indices carry each cofactor's sign.
    let cof = |row: usize, col: usize| {
        m(row + 1, col + 1) * m(row + 2, col + 2) - m(row + 1, col + 2) * m(row + 2, col + 1)
    };
    let det: f64 = (0..3).map(|c| m(0, c) * cof(0, c)).sum();
    std::array::from_fn(|i| std::array::from_fn(|j| (cof(j, i) / det) as f32))
}

/// The PSX perspective onto the 320x240 frame, column-major:
/// `ndc.x = H*Ex/(160*Ez)`, `ndc.y = -H*Ey/(120*Ez) + `[`GTE_OFY_NDC_BIAS`],
/// `clip.w = Ez`, depth mapped `[PSX_NEAR, SCENE_FAR] -> [0, 1]`. `aspect`
/// corrects X so the 4:3 retail framing holds at any viewport size.
pub fn psx_projection(h: f32, aspect: f32) -> [f32; 16] {
    let (near, far) = (PSX_NEAR, SCENE_FAR);
    let a = far / (far - near);
    let b = -near * far / (far - near);
    let aspect_fix = (4.0 / 3.0) / aspect.max(0.01);
    [
        h / 160.0 * aspect_fix,
        0.0,
        0.0,
        0.0, //
        0.0,
        -h / 120.0,
        0.0,
        0.0, //
        0.0,
        GTE_OFY_NDC_BIAS,
        a,
        1.0, //
        0.0,
        0.0,
        b,
        0.0,
    ]
}

/// The full retail GTE view-projection for one camera pose, column-major, in
/// the **Y-up render frame** (see the module docs).
///
/// `focus` is the world point the camera orbits, in raw retail Y-down
/// coordinates - the form the op-`0x45` focus globals decode to and the form
/// the follow camera's player anchor is already in. `tr` is the eye-space
/// translation trio (op-`0x45` slots 3/4/5), `h` the GTE `H` register.
#[allow(clippy::too_many_arguments)]
pub fn psx_camera_vp(
    pitch_rad: f32,
    yaw_rad: f32,
    roll_rad: f32,
    h: f32,
    tr: [f32; 3],
    focus: [f32; 3],
    aspect: f32,
) -> [f32; 16] {
    let r = camera_rotation(pitch_rad, yaw_rad, roll_rad);
    let proj = psx_projection(h, aspect);
    if let Some(folded) = gte_view_translation(pitch_rad, yaw_rad, roll_rad, tr, focus) {
        return mat4_mul(
            &proj,
            &mat4_mul(&mat4_translation(folded), &mat4_mul(&r, &WORLD_FLIP)),
        );
    }
    let t = mat4_translation(tr);
    let neg_focus = mat4_translation([-focus[0], -focus[1], -focus[2]]);
    mat4_mul(
        &proj,
        &mat4_mul(&t, &mat4_mul(&r, &mat4_mul(&neg_focus, &WORLD_FLIP))),
    )
}

/// How near a whole unit a translation or focus component reads as whole.
const WHOLE_UNIT_SLACK: f32 = 0.001;

/// The largest fraction [`gte_view_translation`] leaves on a component, in
/// 4096ths. The mesh vertex stages floor the translation a 64th of a unit up
/// (`GTE_FLOAT_SLACK`, there for the `f32` error on a value that is whole),
/// so a fraction inside that last 64th reads as the next unit; held twelve
/// 4096ths under it, the stages' own `f32` error included, the floor lands
/// on the GTE's. No further down: a fraction the stages already floor right
/// is the ground's to keep.
const FOLD_FRACTION_MAX: i64 = 4096 - 64 - 12;

/// The view translation `tr - R * focus` for a camera at the GTE's precision,
/// held where the vertex stages floor it to the word the GTE holds.
///
/// The view build `FUN_800172C0` loads the rotation and the trio
/// `0x800840B8`, runs the stored focus through `MVMVA` (`cop2 0x480012` in
/// `FUN_8003D344`: `sf = 1`, the rotation matrix, `V0`, plus `TR`) and stores
/// `MAC1..3` back as the translation (`FUN_8005B6A8`). `MVMVA` shifts its
/// sums right by twelve, arithmetically, so each component loses its fraction
/// toward minus infinity: a pose with pitch `93`, yaw `554`,
/// `tr = (0, 768, 4112)` and the battle focus `(163, 0, 186)` holds
/// `(988, 767, 4113)` in a recording's scratchpad matrix, where the exact
/// fold is `(988.99, 767.79, 4113.19)`. The stages floor the fold too, but a
/// 64th of a unit up, which read that `988.99` as `989`: a unit of
/// translation is a twentieth of a pixel at that depth, one corner in twenty
/// on the next pixel.
///
/// The fold keeps its fraction, because the battle ground wants it: its
/// emitter loads the raw eye words and hands over corners relative to the
/// focus, so nothing of the fold is floored there, and its stage reads the
/// whole sum. Only a fraction the stages would floor wrong is pulled back
/// ([`FOLD_FRACTION_MAX`]), which moves the ground by at most a 54th of a
/// unit on those poses and not at all on the rest.
///
/// `Some` only for a camera at the GTE's precision ([`set_fixed_point`])
/// whose angles, translation and focus are all whole units; a pose drawn
/// between two ticks keeps the `f32` fold, which is continuous. `focus` is the
/// engine's un-negated, world-scaled trio, as [`psx_camera_vp`] takes it: the
/// battle's `4 * R` over the raw focus is `R` over four times the focus.
// REF: FUN_800172C0, FUN_8003D344
pub fn gte_view_translation(
    pitch_rad: f32,
    yaw_rad: f32,
    roll_rad: f32,
    tr: [f32; 3],
    focus: [f32; 3],
) -> Option<[f32; 3]> {
    if !fixed_point() {
        return None;
    }
    let whole = |v: f32, slack: f32| ((v - v.round()).abs() <= slack).then(|| v.round() as i64);
    let mut angles = [0i32; 3];
    for (a, rad) in angles.iter_mut().zip([pitch_rad, yaw_rad, roll_rad]) {
        *a = whole(rad / std::f32::consts::TAU * 4096.0, WHOLE_ANGLE_SLACK)? as i32;
    }
    let (mut t, mut f) = ([0i64; 3], [0i64; 3]);
    for k in 0..3 {
        t[k] = whole(tr[k], WHOLE_UNIT_SLACK)?;
        f[k] = whole(focus[k], WHOLE_UNIT_SLACK)?;
    }
    Some(held_fold(view_fold_q12(angles, t, f)))
}

/// A fold in 4096ths as the host carries it, its fraction held under the
/// stages' margin ([`FOLD_FRACTION_MAX`]).
fn held_fold(fold: [i64; 3]) -> [f32; 3] {
    fold.map(|acc| {
        let fraction = (acc & 4095).min(FOLD_FRACTION_MAX);
        ((acc >> 12) as f64 + fraction as f64 / 4096.0) as f32
    })
}

/// `shift` moved by the part of a unit that stands a draw placed at it on the
/// translation the GTE holds for it, when retail builds the draw a matrix of
/// its own: the eye words plus the rotated `shift - focus`, floored once.
///
/// The host composes the frame's fold (`tr - R * focus`, with its fraction,
/// [`gte_view_translation`]) with `shift` under the same matrix. The sum is
/// the exact translation again except where the fold's fraction was pulled
/// back, and the vertex stages read it a 64th of a unit high, so a sum within
/// that 64th of the next unit floored one unit up: the whole draw stood a unit
/// off along that axis. The result lands the sum half a unit past the GTE's
/// word instead, clear of both margins.
///
/// `shift` is in raw units and `scale` the world scale the rotation carries
/// (`4` in battle); `focus` is raw. Off the GTE's precision, or for a pose
/// between two ticks, `shift` comes back as it went in.
// REF: FUN_80026F50, FUN_8003D344
pub fn gte_shift_for_own_matrix(
    angles_rad: [f32; 3],
    tr: [f32; 3],
    focus: [f32; 3],
    scale: i32,
    shift: [i32; 3],
) -> [f32; 3] {
    let plain = shift.map(|s| s as f32);
    let [pitch, yaw, roll] = angles_rad;
    let scaled = focus.map(|f| f * scale as f32);
    if gte_view_translation(pitch, yaw, roll, tr, scaled).is_none() {
        return plain;
    }
    shift_onto_own_word(
        angles_rad.map(|a| (a / std::f32::consts::TAU * 4096.0).round() as i32),
        tr.map(|c| c.round() as i64),
        scaled.map(|c| c.round() as i64),
        scale,
        shift,
    )
}

/// The matrix the GTE holds for a draw retail builds one of its own for: the
/// scaled rotation and the translation floored to whole words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GteOwnMatrix {
    rot: [[i64; 3]; 3],
    tr: [i64; 3],
}

impl GteOwnMatrix {
    /// `MVMVA` / `RTPT`'s `MAC1..3` of a whole vertex: `TR + R * v`, the sum
    /// shifted right by twelve arithmetically.
    pub fn view(&self, v: [i32; 3]) -> [i64; 3] {
        std::array::from_fn(|i| self.row(i, v))
    }

    /// [`Self::view`]'s `MAC3` alone.
    pub fn depth(&self, v: [i32; 3]) -> i64 {
        self.row(2, v)
    }

    fn row(&self, i: usize, v: [i32; 3]) -> i64 {
        let turned: i64 = (0..3).map(|j| self.rot[i][j] * i64::from(v[j])).sum();
        ((self.tr[i] << 12) + turned) >> 12
    }

    /// `RTPT`'s `SXY` of a whole vertex under the battle's projection words
    /// (`H = 256`, `OFX = 160`, `OFY = 114`): `IR1` / `IR2` and `SZ` saturated,
    /// the quotient the UNR divide's ([`crate::gte_divide`]), and the screen
    /// pair saturated to eleven bits.
    pub fn sxy(&self, v: [i32; 3]) -> (i16, i16) {
        use crate::projection::{GTE_H, GTE_OFX, GTE_OFY};
        let [x, y, z] = self.view(v);
        let (quotient, _) = crate::gte_divide::gte_divide(GTE_H as u16, z.clamp(0, 0xFFFF) as u16);
        let screen = |of: f32, m: i64| {
            let at = ((of as i64) << 16) + m.clamp(-0x8000, 0x7FFF) * quotient;
            (at >> 16).clamp(-0x400, 0x3FF) as i16
        };
        (screen(GTE_OFX, x), screen(GTE_OFY, y))
    }
}

/// The own matrix of a draw standing `shift` (raw units) off the world origin,
/// for a camera at the GTE's precision ([`gte_view_translation`]); `None` off
/// it. The same words [`gte_shift_for_own_matrix`] lands a host draw on, for a
/// test that runs on whole registers.
// REF: FUN_80026F50, FUN_8003D344, FUN_8005B3A8
pub fn gte_own_matrix(
    angles_rad: [f32; 3],
    tr: [f32; 3],
    focus: [f32; 3],
    scale: i32,
    shift: [i32; 3],
) -> Option<GteOwnMatrix> {
    let [pitch, yaw, roll] = angles_rad;
    let scaled = focus.map(|f| f * scale as f32);
    gte_view_translation(pitch, yaw, roll, tr, scaled)?;
    let angles = angles_rad.map(|a| (a / std::f32::consts::TAU * 4096.0).round() as i32);
    let e = euler_q12(angles);
    let exact = view_fold_q12(
        angles,
        tr.map(|c| c.round() as i64),
        scaled.map(|c| c.round() as i64),
    );
    let rot = e.map(|row| row.map(|c| i64::from(c) * i64::from(scale)));
    let tr = std::array::from_fn(|i| {
        let turned: i64 = (0..3).map(|j| rot[i][j] * i64::from(shift[j])).sum();
        (exact[i] + turned) >> 12
    });
    Some(GteOwnMatrix { rot, tr })
}

/// [`gte_shift_for_own_matrix`] on whole angles, eye words and scaled focus.
fn shift_onto_own_word(
    angles: [i32; 3],
    tr: [i64; 3],
    focus: [i64; 3],
    scale: i32,
    shift: [i32; 3],
) -> [f32; 3] {
    let e = euler_q12(angles);
    let at = shift.map(|s| i64::from(s) * i64::from(scale));
    let exact = view_fold_q12(angles, tr, focus);
    let fold = held_fold(exact);
    // How far the host's translation stands from the middle of the GTE's unit.
    let off: [f64; 3] = std::array::from_fn(|i| {
        let turned: i64 = (0..3).map(|j| i64::from(e[i][j]) * at[j]).sum();
        let word = (exact[i] + turned) >> 12;
        word as f64 + 0.5 - (f64::from(fold[i]) + turned as f64 / 4096.0)
    });
    // `R` is a rotation to a 4096th, so its transpose takes the step back.
    std::array::from_fn(|j| {
        let back: f64 = (0..3).map(|i| f64::from(e[i][j]) / 4096.0 * off[i]).sum();
        (f64::from(shift[j]) + back / f64::from(scale)) as f32
    })
}

/// `tr - R * focus` in 4096ths of a unit, off the q3.12 Euler matrix. The
/// GTE's word is this shifted right by twelve, arithmetically.
fn view_fold_q12(angles: [i32; 3], tr: [i64; 3], focus: [i64; 3]) -> [i64; 3] {
    let e = euler_q12(angles);
    std::array::from_fn(|i| {
        let turned: i64 = (0..3).map(|j| i64::from(e[i][j]) * focus[j]).sum();
        (tr[i] << 12) - turned
    })
}

/// World-space **eye position** of [`psx_camera_vp`]'s pose, in raw retail
/// Y-down world coordinates.
///
/// The view on raw world coordinates is `R * (v - focus) + tr`, so the eye -
/// the point that maps to the eye-space origin - is `focus - R^-1 * tr`.
/// Consumed by the camera-occlusion fade's visibility gate, which ray-casts
/// eye->player against the static scene geometry in that same frame.
pub fn psx_camera_eye(
    pitch_rad: f32,
    yaw_rad: f32,
    roll_rad: f32,
    tr: [f32; 3],
    focus: [f32; 3],
) -> [f32; 3] {
    let inv = camera_rotation_inverse(pitch_rad, yaw_rad, roll_rad);
    std::array::from_fn(|i| focus[i] - (0..3).map(|j| inv[i][j] * tr[j]).sum::<f32>())
}

/// The inputs one frame of a retail-model camera resolves to: the ten
/// op-`0x45` camera globals reduced to the six the projection reads.
///
/// Both hosts build this from the same `engine-core` resolvers and then do
/// exactly two things with it - [`Self::vp`] for the matrix they upload and
/// [`Self::eye`] for the world-space lens the occlusion gate ray-casts from.
/// Nothing host-side re-derives an angle, a depth or a focal length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FieldCameraView {
    /// The world point the camera orbits, raw retail Y-down.
    pub focus: [f32; 3],
    /// `_DAT_8007B790`, radians.
    pub pitch: f32,
    /// `_DAT_8007B792`, radians.
    pub yaw: f32,
    /// `_DAT_8007B794`, radians.
    pub roll: f32,
    /// GTE `H` (`_DAT_8007B6F4`).
    pub h: f32,
    /// The eye-space translation trio (`_DAT_800840B8/BC/C0`).
    pub tr_eye: [f32; 3],
}

impl FieldCameraView {
    /// A host's own orbit camera as a retail pose: looking at `focus` (raw
    /// retail Y-down) from `distance` away, `pitch` radians above the
    /// horizontal and `yaw` round it, with a vertical field of view of
    /// `fov_y` radians. The effects a host projects itself then share the
    /// matrix its meshes draw through.
    pub fn orbit(focus: [f32; 3], pitch: f32, yaw: f32, distance: f32, fov_y: f32) -> Self {
        Self {
            focus,
            pitch,
            yaw,
            roll: 0.0,
            h: 120.0 / (fov_y * 0.5).tan(),
            tr_eye: [0.0, 0.0, distance],
        }
    }

    /// This pose's view-projection, column-major, Y-up render frame.
    pub fn vp(&self, aspect: f32) -> [f32; 16] {
        psx_camera_vp(
            self.pitch,
            self.yaw,
            self.roll,
            self.h,
            self.tr_eye,
            self.focus,
            aspect,
        )
    }

    /// This pose's world-space eye, raw retail Y-down.
    pub fn eye(&self) -> [f32; 3] {
        psx_camera_eye(self.pitch, self.yaw, self.roll, self.tr_eye, self.focus)
    }

    /// A raw-world point's **eye-space** position under this pose,
    /// `R * (p - focus) + tr` - the vector the GTE divides by to place it on
    /// screen (`H * xy / z`). The screen point of `p` is a function of this
    /// vector's direction only, which is what lets a user knob re-pivot the
    /// pose about `p` (the character) without moving `p` on screen.
    pub fn eye_space(&self, p: [f32; 3]) -> [f32; 3] {
        let r = camera_rotation(self.pitch, self.yaw, self.roll);
        let d = [
            p[0] - self.focus[0],
            p[1] - self.focus[1],
            p[2] - self.focus[2],
        ];
        let mut out = self.tr_eye;
        // Column-major `r[c*4 + row]`: `(R d)_row = sum_c R[row][c] d[c]`.
        for (row, o) in out.iter_mut().enumerate() {
            for (c, &dc) in d.iter().enumerate() {
                *o += r[c * 4 + row] * dc;
            }
        }
        out
    }
}

/// Near / far planes for the synthetic orbit-family cameras (the debug
/// vantages), from the framing distance. The near plane is the only clip that
/// can make close geometry vanish, so it stays at a few units and clamps into
/// `[0.05, 8.0]`.
pub fn orbit_clip_planes(distance: f32) -> (f32, f32) {
    ((distance * 0.005).clamp(0.05, 8.0), SCENE_FAR)
}

/// Right-handed look-at, column-major - the same basis
/// `glam::camera::rh::view::look_at_mat4` and the site's `lookAt` build.
pub fn look_at_rh(eye: [f32; 3], target: [f32; 3], up: [f32; 3]) -> [f32; 16] {
    let mut f = [target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]];
    let fl = (f[0] * f[0] + f[1] * f[1] + f[2] * f[2]).sqrt().max(1e-6);
    for v in &mut f {
        *v /= fl;
    }
    let mut s = [
        f[1] * up[2] - f[2] * up[1],
        f[2] * up[0] - f[0] * up[2],
        f[0] * up[1] - f[1] * up[0],
    ];
    let sl = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt().max(1e-6);
    for v in &mut s {
        *v /= sl;
    }
    let u = [
        s[1] * f[2] - s[2] * f[1],
        s[2] * f[0] - s[0] * f[2],
        s[0] * f[1] - s[1] * f[0],
    ];
    [
        s[0],
        u[0],
        -f[0],
        0.0,
        s[1],
        u[1],
        -f[1],
        0.0,
        s[2],
        u[2],
        -f[2],
        0.0,
        -(s[0] * eye[0] + s[1] * eye[1] + s[2] * eye[2]),
        -(u[0] * eye[0] + u[1] * eye[1] + u[2] * eye[2]),
        f[0] * eye[0] + f[1] * eye[1] + f[2] * eye[2],
        1.0,
    ]
}

/// Right-handed perspective with depth in `[0, 1]`, column-major - the same
/// matrix `glam::camera::rh::proj::directx::perspective` builds.
pub fn perspective_rh(fov_y: f32, aspect: f32, near: f32, far: f32) -> [f32; 16] {
    let (sin_fov, cos_fov) = (0.5 * fov_y).sin_cos();
    let h = cos_fov / sin_fov;
    let w = h / aspect.max(0.01);
    let r = far / (near - far);
    [
        w,
        0.0,
        0.0,
        0.0, //
        0.0,
        h,
        0.0,
        0.0, //
        0.0,
        0.0,
        r,
        -1.0, //
        0.0,
        0.0,
        r * near,
        0.0,
    ]
}

/// The **top-view debug camera** of the world map, column-major, Y-up render
/// frame.
///
/// Not a retail GTE camera: retail's top-view block re-purposes the same four
/// globals (`DAT_801F2B94` mode, `_DAT_80089118/20` scroll, `_DAT_8007B794`
/// azimuth, `_DAT_8007B6F4` zoom) as a survey vantage, and the port frames it
/// as an elevated orbit around the loaded pack. The controller that owns those
/// four values is `legaia_engine_field::world_map::WorldMapController`, live on
/// every host, so both hosts pass the same four numbers here.
///
/// - `aabb_lo` / `aabb_hi` - the scene's **world-space** bounding box (the
///   union of the static env draws under their placement transforms).
/// - `azimuth` - PSX angle units (`4096` = full turn).
/// - `zoom` - positive pulls the camera in, negative pushes it out.
/// - `pan_x` / `pan_z` - the top-view scroll, in world units.
pub fn world_map_top_view_vp(
    aabb_lo: [f32; 3],
    aabb_hi: [f32; 3],
    azimuth: i32,
    zoom: i32,
    pan_x: i32,
    pan_z: i32,
    aspect: f32,
) -> [f32; 16] {
    // The pack draws Y-flipped, so its drawn Y-range is `[-hi.y, -lo.y]`;
    // frame that flipped centre, offset by the top-view pan. (Framing the raw
    // box puts the eye on the opposite Y side and renders the map from
    // underneath.)
    let center = [
        (aabb_lo[0] + aabb_hi[0]) * 0.5 + pan_x as f32,
        -(aabb_lo[1] + aabb_hi[1]) * 0.5,
        (aabb_lo[2] + aabb_hi[2]) * 0.5 + pan_z as f32,
    ];
    let d = [
        aabb_hi[0] - aabb_lo[0],
        aabb_hi[1] - aabb_lo[1],
        aabb_hi[2] - aabb_lo[2],
    ];
    let radius = (((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()) * 0.5).max(1.0);
    let base_distance = radius / 30f32.to_radians().tan() * 1.6;
    // `zoom` accrues in steps of 4, so 512 is a wide usable band; clamp so the
    // player can neither invert the view nor fly infinitely far out.
    let zoom_mult = (1.0 - (zoom as f32) / 512.0).clamp(0.25, 3.0);
    let distance = base_distance * zoom_mult;
    let angle = (azimuth as f32) / 4096.0 * std::f32::consts::TAU;
    let eye = [
        center[0] + distance * angle.cos(),
        center[1] + distance * 0.7,
        center[2] + distance * angle.sin(),
    ];
    let view = look_at_rh(eye, center, [0.0, 1.0, 0.0]);
    let (near, far) = orbit_clip_planes(distance);
    let proj = perspective_rh(60f32.to_radians(), aspect, near, far);
    mat4_mul(&proj, &view)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The battle grid's own matrix (`FUN_80026F50`): the shift lands the
    /// host's sum half a unit past the word the GTE holds, on the pose whose
    /// exact sum stands `4084 / 4096` into its unit (`jou_gala_chain_open`'s
    /// return shot, whose near floor tiles drew a unit off) and over a spread
    /// of others.
    #[test]
    fn a_shift_lands_on_the_translation_word_of_its_own_matrix() {
        let grid = |f: i64| (f + 0x1FF).div_euclid(0x200) as i32 * 0x200;
        let mut poses = vec![([84, 2208, 0], [0, 568, 3640], [168i64, 0, 1161])];
        for n in 0..4000i64 {
            let r = |k: i64, m: i64| (n * k + k / 3).rem_euclid(m);
            poses.push((
                [r(37, 400) as i32, r(401, 4096) as i32, 0],
                [0, r(71, 1500), 2000 + r(577, 6000)],
                [r(613, 4000) - 2000, 0, r(911, 4000) - 2000],
            ));
        }
        let mut near_edge = 0;
        for (angles, tr, focus) in poses {
            let scaled = focus.map(|f| 4 * f);
            let shift = [grid(focus[0]), focus[1] as i32, grid(focus[2])];
            let e = euler_q12(angles);
            let turn = |v: [f64; 3], i: usize| -> f64 {
                (0..3).map(|j| f64::from(e[i][j]) / 4096.0 * v[j]).sum()
            };
            let moved = shift_onto_own_word(angles, tr, scaled, 4, shift);
            let exact = view_fold_q12(angles, tr, scaled);
            let fold = held_fold(exact);
            for i in 0..3 {
                let own: i64 = exact[i]
                    + (0..3)
                        .map(|j| i64::from(e[i][j]) * 4 * i64::from(shift[j]))
                        .sum::<i64>();
                let sum = f64::from(fold[i]) + turn(moved.map(|c| 4.0 * f64::from(c)), i);
                assert!(
                    (sum - 0.5 - (own >> 12) as f64).abs() < 0.02,
                    "{angles:?} {tr:?} {focus:?} axis {i}: {sum} against {}",
                    own >> 12
                );
                near_edge += u32::from(own & 4095 > 4032);
            }
        }
        assert!(near_edge > 50, "{near_edge}");
    }

    /// The view translation is the GTE's floored fold of the focus: a
    /// recording of the Acid Slime's divide holds the matrix
    /// `(10812, 0, 12304; 1752, 16216, -1540; -12180, 2328, 10700)` and the
    /// translation `(988, 767, 4113)` at scratchpad `0x1F8003C8` for pitch
    /// `93`, yaw `554`, `tr = (0, 768, 4112)` and the stored focus
    /// `(163, 0, 186)`. The engine's focus is that trio negated and lifted by
    /// the battle's world scale.
    #[test]
    fn the_view_translation_is_the_gtes_floored_fold() {
        let e = euler_q12([93, 554, 0]);
        assert_eq!(
            e.map(|r| r.map(|v| v * 4)),
            [
                [10812, 0, 12304],
                [1752, 16216, -1540],
                [-12180, 2328, 10700]
            ]
        );
        let fold = view_fold_q12([93, 554, 0], [0, 768, 4112], [-652, 0, -744]);
        assert_eq!(fold.map(|acc| acc >> 12), [988, 767, 4113]);
        // The exact fold is `(988.99, 767.79, 4113.19)`: its `x` stands in
        // the last 64th under `989`, where a floor taken a 64th up reads
        // `989`.
        let exact = fold.map(|acc| acc as f64 / 4096.0);
        assert!((exact[0] - 988.99).abs() < 0.01 && (exact[1] - 767.79).abs() < 0.01);
        assert!((fold[0] & 4095) > FOLD_FRACTION_MAX && (fold[1] & 4095) < FOLD_FRACTION_MAX);
        let held =
            |acc: i64| (acc >> 12) as f64 + (acc & 4095).min(FOLD_FRACTION_MAX) as f64 / 4096.0;
        assert_eq!((held(fold[0]) + 1.0 / 64.0).floor(), 988.0);
        assert_eq!(held(fold[1]), exact[1]);
        // A focus on the origin folds to the translation itself.
        assert_eq!(
            view_fold_q12([93, 554, 0], [0, 768, 4112], [0; 3]),
            [0, 768 << 12, 4112 << 12]
        );
    }

    /// The projection is the retail GTE transform, not an approximation of
    /// one: project a handful of points through the matrix and compare with
    /// `screen = H*(R*(v - focus) + tr)/Ez + (OFX, OFY)` computed by hand.
    #[test]
    fn psx_camera_vp_matches_the_handrolled_retail_projection() {
        use crate::projection::{GTE_OFX, GTE_OFY};
        let (pitch, yaw, roll) = (0.69f32, -0.245f32, 0.0f32);
        let r = camera_rotation(pitch, yaw, roll);
        let tr = [0.0f32, 0.0, 1200.0];
        let focus = [820.0f32, -160.0, 2400.0];
        let h = 512.0f32;
        let vp = psx_camera_vp(pitch, yaw, roll, h, tr, focus, 4.0 / 3.0);
        for v in [
            [900.0f32, -60.0, 2600.0],
            [-300.0, 0.0, 1000.0],
            [820.0, -160.0, 2400.0],
        ] {
            // Hand-rolled retail chain on the raw Y-down vertex.
            let p = [v[0] - focus[0], v[1] - focus[1], v[2] - focus[2]];
            let e: [f32; 3] =
                std::array::from_fn(|k| r[k] * p[0] + r[4 + k] * p[1] + r[8 + k] * p[2]);
            let ez = e[2] + tr[2];
            assert!(ez > 1.0);
            let want = (
                h * (e[0] + tr[0]) / ez + GTE_OFX,
                h * (e[1] + tr[1]) / ez + GTE_OFY,
            );
            // Through the matrix, on the Y-UP vertex (the caller's model
            // matrices carry the flip this vp cancels).
            let m = vp;
            let vu = [v[0], -v[1], v[2]];
            let cx = m[0] * vu[0] + m[4] * vu[1] + m[8] * vu[2] + m[12];
            let cyc = m[1] * vu[0] + m[5] * vu[1] + m[9] * vu[2] + m[13];
            let cw = m[3] * vu[0] + m[7] * vu[1] + m[11] * vu[2] + m[15];
            let got = (160.0 * (1.0 + cx / cw), 120.0 * (1.0 - cyc / cw));
            assert!(
                (got.0 - want.0).abs() < 0.01 + want.0.abs() * 1e-5
                    && (got.1 - want.1).abs() < 0.01 + want.1.abs() * 1e-5,
                "v={v:?} got={got:?} want={want:?}"
            );
        }
    }

    /// The camera matrix is retail's q3.12 one at every whole angle, close to
    /// the exact rotation everywhere, and continuous between units: a
    /// presentation frame drawn between ticks must not step.
    #[test]
    fn the_camera_rotation_is_the_gtes_at_whole_angles() {
        let rad = |u: f32| u / 4096.0 * std::f32::consts::TAU;
        for a in [
            [440, 0, 0],
            [476, -160, 0],
            [210, -2573, 37],
            [4095, 1024, 2048],
        ] {
            let r = camera_rotation_q12(rad(a[0] as f32), rad(a[1] as f32), rad(a[2] as f32));
            let e = euler_q12(a);
            for row in 0..3 {
                for col in 0..3 {
                    assert_eq!(r[col * 4 + row] * 4096.0, e[row][col] as f32, "{a:?}");
                }
            }
        }
        // `karisto_overworld_resident`'s camera words, under the 6x base.
        assert_eq!(
            euler_q12([476, 0, 0]),
            [[4096, 0, 0], [0, 3051, -2732], [0, 2732, 3051]]
        );
        let (mut last, mut u) = (camera_rotation_q12(rad(440.0), rad(7.0), 0.0), 440.0f32);
        while u < 442.0 {
            u += 1.0 / 64.0;
            let r = camera_rotation_q12(rad(u), rad(7.0), 0.0);
            for (a, b) in r.iter().zip(&last) {
                assert!((a - b).abs() < 1.5 / 4096.0 / 16.0, "{u}");
            }
            last = r;
        }
    }

    /// The analytic eye is the point the view maps to the eye-space origin.
    #[test]
    fn psx_camera_eye_inverts_the_view_composition() {
        let (pitch, yaw, roll) = (0.69f32, -0.245f32, 0.31f32);
        let tr = [40.0f32, -90.0, 1200.0];
        let focus = [820.0f32, -160.0, 2400.0];
        let eye = psx_camera_eye(pitch, yaw, roll, tr, focus);
        // R*(eye - focus) + tr should be the origin.
        let r = camera_rotation(pitch, yaw, roll);
        let d = [eye[0] - focus[0], eye[1] - focus[1], eye[2] - focus[2]];
        for row in 0..3 {
            let mut s = tr[row];
            for (c, &dc) in d.iter().enumerate() {
                s += r[c * 4 + row] * dc;
            }
            assert!(s.abs() < 1e-2, "row {row} = {s}");
        }
    }

    /// The orbit pose stands where its angles say - `yaw = 0` on the `-Z`
    /// side, above the focus - and looks at the focus with the vertical
    /// field of view asked for.
    #[test]
    fn an_orbit_pose_looks_at_its_focus_from_above() {
        let focus = [100.0, -40.0, 900.0];
        let (pitch, fov) = (0.7f32, 0.9f32);
        let v = FieldCameraView::orbit(focus, pitch, 0.0, 1000.0, fov);
        let eye = v.eye();
        let want = [
            100.0,
            -40.0 - 1000.0 * pitch.sin(),
            900.0 - 1000.0 * pitch.cos(),
        ];
        for (a, b) in eye.iter().zip(want) {
            assert!((a - b).abs() < 1.5, "{eye:?} {want:?}");
        }
        let e = v.eye_space(focus);
        assert!(e[0].abs() < 1.0 && e[1].abs() < 1.0 && (e[2] - 1000.0).abs() < 1.0);
        // The frame's top edge is half the field of view off the axis.
        assert!((120.0 / v.h - (fov * 0.5).tan()).abs() < 1e-6);
    }

    /// `WORLD_FLIP` is its own inverse, which is what lets one kernel serve a
    /// Y-up host and a raw-Y-down host.
    #[test]
    fn world_flip_is_an_involution() {
        let m = mat4_mul(&WORLD_FLIP, &WORLD_FLIP);
        for (i, v) in m.iter().enumerate() {
            let want = if i % 5 == 0 { 1.0 } else { 0.0 };
            assert_eq!(*v, want, "element {i}");
        }
    }

    #[test]
    fn top_view_zoom_and_pan_move_the_frame() {
        let lo = [-4000.0f32, -300.0, -4000.0];
        let hi = [4000.0f32, 300.0, 4000.0];
        let a = world_map_top_view_vp(lo, hi, 0, 0, 0, 0, 4.0 / 3.0);
        let b = world_map_top_view_vp(lo, hi, 0, 64, 0, 0, 4.0 / 3.0);
        let c = world_map_top_view_vp(lo, hi, 0, 0, 500, 0, 4.0 / 3.0);
        assert!(a.iter().all(|v| v.is_finite()));
        assert!(a != b, "zoom must change the framing");
        assert!(a != c, "pan must change the framing");
    }
}
