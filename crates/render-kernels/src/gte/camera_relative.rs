//! Camera-relative part placement: what a render node whose `+0x52` word
//! carries a bit of `0x780` looks like under a host camera that always
//! applies the **full** view rotation.
//!
//! Retail's render dispatcher `FUN_8001ADA4` tests `node+0x52 & 0x780` at
//! `0x8001B374`. Clear, it folds the node matrix into the camera matrix
//! (`FUN_8005B3A8(0x1F8003C8, 0x1F8002D4)`, which leaves `a0 * a1` in `a1`),
//! so the node is drawn as `S_b * R * N` with `S_b` the base matrix
//! `0x8007BF10` and `R = Rx(pitch) * Ry(yaw) * Rz(roll)`. Set, it calls
//! [`camera_view_rotation`]'s original `FUN_8001CF50` (`jal` at `0x8001B3A0`)
//! instead, which leaves in the same slot:
//!
//! - bit `0x400` clear: `P * (6 * N)` - `P` the camera rotation with the
//!   flagged axes left out, `6` the literal `0x6000` stored at `0x8001D000`
//!   and applied by `FUN_8005B4E8`. The node's view-space position `+0x2C` is
//!   untouched, so it stays where the full camera put it.
//! - bit `0x400` set: `S_b * N`, after `FUN_8003D1A4` loads the base matrix
//!   block (rotation and its zero translation) and `FUN_8003D344` writes
//!   `+0x2C = S_b * (+0x14)`: the node sits at a fixed eye-space offset, locked
//!   to the camera.
//!
//! Either way the dispatcher then loads the result as the GTE rotation and
//! `+0x2C` as `TR` (`0x8001B3A8..0x8001B414`).
//!
//! The hosts cannot take that branch themselves: every part matrix goes
//! through one view-projection that holds the full `R`. So the kernel
//! expresses the retail result as a **model prefix** the host puts in place of
//! the part's translation - a placement and a basis `K` with `R * S_b * K * N`
//! equal to what retail draws. For the skip arm `K = (6 / S_b) * R^T * P`; for
//! the saved-matrix arm `K = R^T` and the placement is the world point the
//! full camera maps onto the locked eye offset. With no `0x780` bit there is
//! no prefix, and the host draws exactly what it drew before.

use super::{GteMat3, camera_view_rotation, view_rot_flags};
use legaia_engine_camera::projection::BattleCamPose;
use legaia_engine_camera::psx_camera::{FieldCameraView, camera_rotation, camera_rotation_inverse};

/// The `+0x52` bits that route a node through `FUN_8001CF50` (`andi
/// v0,v0,0x780` at `0x8001B374` in the render dispatcher).
pub const CAMERA_RELATIVE_MASK: u16 = 0x0780;

/// The uniform scale `FUN_8001CF50` applies to the node matrix on its skip
/// arm: the literal `0x6000` (`li v0,0x6000` at `0x8001CFFC`, stored into all
/// three lanes of the scale vector), `6.0` in the GTE's `4096 = 1.0`. It is a
/// constant, not the base matrix - in battle, where the base is `4x`, a
/// camera-relative part draws at one and a half times a plain part's size.
pub const CAMERA_RELATIVE_SCALE: f32 = 6.0;

/// Base-matrix scale of the field / cutscene / overworld view
/// (`_DAT_8007BF10 = 24576 * I`).
pub const FIELD_BASE_SCALE: f32 = 6.0;

/// Base-matrix scale of the battle view (`_DAT_8007BF10 = 16384 * I`).
pub const BATTLE_BASE_SCALE: f32 = 4.0;

/// The retail camera a part is drawn against, in the raw retail Y-down world
/// frame, with the eye translation divided by the base scale so that
/// `R * (p - focus) + tr_unit` is the eye-space point over `base_scale`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartCameraPose {
    /// `_DAT_8007B790`, radians.
    pub pitch: f32,
    /// `_DAT_8007B792`, radians.
    pub yaw: f32,
    /// `_DAT_8007B794`, radians.
    pub roll: f32,
    /// The world point the camera orbits.
    pub focus: [f32; 3],
    /// The eye translation trio over [`Self::base_scale`].
    pub tr_unit: [f32; 3],
    /// The base matrix's uniform scale ([`FIELD_BASE_SCALE`] /
    /// [`BATTLE_BASE_SCALE`]).
    pub base_scale: f32,
}

impl PartCameraPose {
    /// A field-frame pose (the follow camera, a cutscene shot, or the
    /// overworld walk through `FieldCameraFrame::field_view`), whose
    /// `tr_eye` is already reduced by the 6x base scale.
    pub fn from_field_view(v: &FieldCameraView) -> Self {
        Self {
            pitch: v.pitch,
            yaw: v.yaw,
            roll: v.roll,
            focus: v.focus,
            tr_unit: v.tr_eye,
            base_scale: FIELD_BASE_SCALE,
        }
    }

    /// The stage-dome battle camera (`battle_cam_script::battle_vp`'s pose):
    /// 12-bit angles (the roll `0` but for PROT 0928's sweep), the eye
    /// translation in retail units under the 4x base.
    pub fn from_battle(pose: &BattleCamPose) -> Self {
        let to_rad = |u: f32| u / 4096.0 * std::f32::consts::TAU;
        Self {
            pitch: to_rad(pose.pitch),
            yaw: to_rad(pose.yaw),
            roll: to_rad(pose.roll),
            focus: pose.focus,
            tr_unit: pose.tr.map(|c| c / BATTLE_BASE_SCALE),
            base_scale: BATTLE_BASE_SCALE,
        }
    }
}

/// The share of its own eye depth a tessellating prim is drawn nearer by.
///
/// Handler bank 3's quad leaf `FUN_80045BB4` splits a quad into sixteen
/// `GT3`s and links each on its own `AVSZ3` (`cop2 0x158002D` at
/// `0x80046000`, `andi v0,v0,0xFFFC` at `0x80046020`), where the opaque quad
/// leaves link on `AVSZ4`. `ZSF3 = 0x555` is a shade under a third, so a
/// sheet at one depth links nearer through the leaf: on a retail table of
/// Iota's arm 5, PROT 0921's two discs on one plane hold the opaque quads in
/// bucket `2048` and the additive `GT3`s in `2046`.
///
/// Retail's order is a bucket's and exact at any depth; the port's is a
/// 32-bit float depth `1 - near / z`, whose step grows with the depth, and two
/// sheets whose model matrices differ by a turn about the view axis round
/// several of those steps apart. Those two discs stand `0x2000` draw units
/// from the eye, where two units nearer is inside that rounding: on whole
/// passes the additive disc fell behind the opaque one's texels and showed
/// only through its holes. A `256`th of the depth is `32` units there, and a
/// film of the cast stops losing the sheet between `8` and `32`.
// REF: FUN_80045BB4
pub const TESSELLATED_LINK_NEARER_SHARE: f32 = 1.0 / 256.0;

impl PartCameraPose {
    /// The eye in the draw frame: `focus - R^-1 * tr_unit`, the frame flip
    /// applied.
    pub fn eye_position(&self, frame_flip: bool) -> [f32; 3] {
        let inv = camera_rotation_inverse(self.pitch, self.yaw, self.roll);
        let e: [f32; 3] = std::array::from_fn(|c| {
            self.focus[c] - (0..3).map(|k| inv[c][k] * self.tr_unit[k]).sum::<f32>()
        });
        [e[0], if frame_flip { -e[1] } else { e[1] }, e[2]]
    }

    /// The draw-frame transform that brings a tessellating node
    /// [`TESSELLATED_LINK_NEARER_SHARE`] of its depth nearer the eye: a
    /// uniform scale about the eye, so every vertex moves along its own view
    /// ray and lands on the pixel it had. On the port's depth buffer that is
    /// what keeps two sheets on one plane in the order their links give; left
    /// equal, the two model matrices round apart and the sheets cross along a
    /// line. An offset along the view axis instead moves a sheet across the
    /// screen as it grows.
    pub fn tessellated_link_nearer(&self, frame_flip: bool) -> [f32; 16] {
        self.nearer_by(TESSELLATED_LINK_NEARER_SHARE, frame_flip)
    }

    /// The draw-frame transform that brings a node `share` of its depth nearer
    /// the eye without moving it on the screen: a uniform scale about the eye.
    pub fn nearer_by(&self, share: f32, frame_flip: bool) -> [f32; 16] {
        let k = 1.0 - share;
        let e = self.eye_position(frame_flip);
        let t = 1.0 - k;
        [
            k,
            0.0,
            0.0,
            0.0, //
            0.0,
            k,
            0.0,
            0.0, //
            0.0,
            0.0,
            k,
            0.0, //
            e[0] * t,
            e[1] * t,
            e[2] * t,
            1.0,
        ]
    }

    /// The GTE's `(IR1, IR2, SZ)` of a point in the draw frame: the frame
    /// flip undone ([`part_model_place`]), then `R * (p - focus) + tr_unit`
    /// over the base scale.
    pub fn eye_point(&self, p: [f32; 3], frame_flip: bool) -> [f32; 3] {
        self.eye_view(frame_flip).point(p)
    }

    /// [`Self::eye_point`] for a run of points: the camera's turn composed
    /// once.
    pub fn eye_view(&self, frame_flip: bool) -> PartEyeView<'_> {
        PartEyeView {
            cam: self,
            turn: camera_rotation(self.pitch, self.yaw, self.roll),
            frame_flip,
        }
    }
}

/// A part camera with its rotation composed ([`PartCameraPose::eye_view`]).
pub struct PartEyeView<'a> {
    cam: &'a PartCameraPose,
    turn: [f32; 16],
    frame_flip: bool,
}

impl PartEyeView<'_> {
    /// [`PartCameraPose::eye_point`] of `p`.
    pub fn point(&self, p: [f32; 3]) -> [f32; 3] {
        let (cam, r) = (self.cam, &self.turn);
        let d = [
            p[0] - cam.focus[0],
            if self.frame_flip { -p[1] } else { p[1] } - cam.focus[1],
            p[2] - cam.focus[2],
        ];
        // Column-major `r[c * 4 + row]`.
        std::array::from_fn(|row| {
            let e = r[row] * d[0] + r[4 + row] * d[1] + r[8 + row] * d[2];
            (e + cam.tr_unit[row]) * cam.base_scale
        })
    }
}

/// The sign test `NCLIP` runs on three corners' `(IR1, IR2, SZ)`, projected as
/// `RTPS` does (`H / SZ` capped at `2`, `SZ` saturated at `0`). `H` scales every
/// corner alike, so only the cap's reach depends on it.
pub fn nclip_area(eye: [[f32; 3]; 3], h: f32) -> f32 {
    let s = eye.map(|e| {
        let k = if e[2] > 0.0 { (h / e[2]).min(2.0) } else { 2.0 };
        [e[0] * k, e[1] * k]
    });
    (s[1][0] - s[0][0]) * (s[2][1] - s[0][1]) - (s[2][0] - s[0][0]) * (s[1][1] - s[0][1])
}

/// A camera-relative node resolved against a host camera: the world point to
/// translate to and the basis to put in front of the node's own rotation,
/// both in the raw retail Y-down frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraRelativePart {
    /// World-space placement.
    pub pos: [f32; 3],
    /// Row-major basis `K`, left-multiplied onto the node's rotation.
    pub basis: [[f32; 3]; 3],
}

fn gte_to_f32(m: &GteMat3) -> [[f32; 3]; 3] {
    m.m.map(|row| row.map(|e| f32::from(e) / 4096.0))
}

fn mul3(a: &[[f32; 3]; 3], b: &[[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let mut out = [[0.0f32; 3]; 3];
    for (r, row) in out.iter_mut().enumerate() {
        for (c, slot) in row.iter_mut().enumerate() {
            *slot = (0..3).map(|k| a[r][k] * b[k][c]).sum();
        }
    }
    out
}

/// `R^-1`, the inverse of the full camera matrix the host's view applies -
/// taken from the same factor the hosts' view-projections are built with
/// (`psx_camera::camera_rotation`), so the undo cancels it to rounding.
fn full_rotation_inverse(cam: &PartCameraPose) -> [[f32; 3]; 3] {
    camera_rotation_inverse(cam.pitch, cam.yaw, cam.roll)
}

/// Resolve a node's `+0x52` word against `cam`.
///
/// `pos` is the node's position in the raw retail frame (its `+0x14` trio).
/// `None` when the word carries no `0x780` bit: the node takes the full
/// camera, and the host's existing composition is already retail's.
pub fn camera_relative_part(
    flags: u16,
    pos: [f32; 3],
    cam: &PartCameraPose,
) -> Option<CameraRelativePart> {
    if flags & CAMERA_RELATIVE_MASK == 0 {
        return None;
    }
    let rt = full_rotation_inverse(cam);
    match camera_view_rotation(flags, cam.pitch, cam.yaw, cam.roll) {
        // Saved-matrix arm: eye = S_b * (pos + N v). Under the host's
        // `S_b * (R (p - focus) + tr_unit)` that is the world point
        // `focus + R^-1 (pos - tr_unit)` and the basis `R^-1`.
        None => {
            let d = [
                pos[0] - cam.tr_unit[0],
                pos[1] - cam.tr_unit[1],
                pos[2] - cam.tr_unit[2],
            ];
            let mut p = cam.focus;
            for (i, pi) in p.iter_mut().enumerate() {
                *pi += (0..3).map(|j| rt[i][j] * d[j]).sum::<f32>();
            }
            Some(CameraRelativePart { pos: p, basis: rt })
        }
        // Skip arm: eye orientation `P * 6 N` against the host's `S_b R K N`.
        Some(partial) => {
            let k = CAMERA_RELATIVE_SCALE / cam.base_scale;
            let basis = mul3(&rt, &gte_to_f32(&partial)).map(|row| row.map(|e| e * k));
            Some(CameraRelativePart { pos, basis })
        }
    }
}

/// The node matrix the render dispatcher builds for a part, with the same
/// matrix kept whole: the angle trio `+0x24..+0x28` through `FUN_80026988`
/// (`Rx * Ry * Rz`), and - when the render scale `+0x72` is not `0x1000` -
/// that rotation behind the scale (`0x8001B240..0x8001B2BC`): identity
/// (`FUN_8003D178`) scaled by the `+0x72` trio (`FUN_8005B4E8`, each lane
/// kept to its low halfword, so a scale past `0x7FFF` turns negative), then
/// `MulMatrix` (`FUN_8005B3A8`, an `MVMVA` whose `IR` lanes saturate).
///
/// PORT: FUN_8001ADA4 (`0x8001B240..0x8001B2CC`, the node matrix at
/// `0x1F8002D4`)
pub fn retail_node_matrix(rot: [u16; 3], scale: u16) -> (GteMat3, [[i64; 3]; 3]) {
    let r = GteMat3::IDENTITY
        .mul(&GteMat3::rot_x_psx(rot[0]))
        .mul(&GteMat3::rot_y_psx(rot[1]))
        .mul(&GteMat3::rot_z_psx(rot[2]));
    let wide =
        r.m.map(|row| row.map(|e| (i64::from(e) * i64::from(scale)) >> 12));
    if scale == 0x1000 {
        return (r, wide);
    }
    let s = i32::from(scale);
    (
        super::scale_matrix_columns(&GteMat3::IDENTITY, [s; 3]).mul(&r),
        wide,
    )
}

/// `a * b` with the lanes kept whole (`b` already in `4096 = 1.0`).
fn mul_wide(a: &GteMat3, b: &[[i64; 3]; 3]) -> [[i64; 3]; 3] {
    std::array::from_fn(|r| {
        std::array::from_fn(|c| (0..3).map(|k| i64::from(a.m[r][k]) * b[k][c]).sum::<i64>() >> 12)
    })
}

/// The basis a node draws with when retail's halfword arithmetic leaves the
/// plain product of its eye matrix: `None` when the eye matrix is the plain
/// product to within the GTE's rounding, which the host's composition (and
/// [`camera_relative_part`]'s basis) already carries.
///
/// Every stage of the eye matrix runs on halfword lanes. `ScaleMatrix`
/// (`FUN_8005B4E8`) keeps each product's low halfword, so a lane past `8.0`
/// wraps to its negative; `MulMatrix` (`FUN_8005B3A8`) saturates it. The eye
/// matrix is, by the dispatcher's `+0x52 & 0x780` test (`0x8001B374`):
///
/// - clear: the camera matrix `0x1F8003C8` (`S_b * R`) times the node matrix,
///   saturating ([`retail_node_matrix`]);
/// - a skip bit: `P * ScaleMatrix(N, 6)` (`FUN_8001CF50`, `0x8001CFF4..
///   0x8001D03C`), where the `6` wraps first. Mule's arm 17 seats its spray at
///   the TR z global `9830` (`2.4`), whose `14.4` lane draws as `-1.6`: a
///   ninth of the plain product's size, turned inside out;
/// - `0x400`: the base matrix `S_b` times the node matrix, saturating.
///
/// Returned row-major in the raw retail frame, in the units of
/// [`CameraRelativePart::basis`]: the `K` with `S_b * R * K * (s * N) = M`, `N`
/// the node rotation the host composes after the prefix and `M` retail's eye
/// matrix.
// PORT: FUN_8001ADA4 (`0x8001B240..0x8001B3A4`) and FUN_8001CF50 on a node
// matrix whose lanes leave the halfword
pub fn wrapped_node_basis(
    flags: u16,
    rot: [f32; 3],
    scale: u16,
    cam: &PartCameraPose,
) -> Option<[[f32; 3]; 3]> {
    if scale == 0 {
        return None;
    }
    let (node, node_wide) = retail_node_matrix(rot.map(super::psx_angle), scale);
    let (m, wide) = if flags & CAMERA_RELATIVE_MASK == 0 {
        let full = camera_view_rotation(0, cam.pitch, cam.yaw, cam.roll)?;
        let sb = (cam.base_scale * 4096.0).round() as i32;
        let c = super::scale_matrix_columns(&GteMat3::IDENTITY, [sb; 3]).mul(&full);
        (c.mul(&node), mul_wide(&c, &node_wide))
    } else {
        match camera_view_rotation(flags, cam.pitch, cam.yaw, cam.roll) {
            Some(partial) => {
                let six = super::scale_matrix_columns(&node, [0x6000; 3]);
                let six_wide = node_wide.map(|row| row.map(|e| e * 6));
                (partial.mul(&six), mul_wide(&partial, &six_wide))
            }
            None => {
                let sb = (cam.base_scale * 4096.0).round() as i32;
                let b = super::scale_matrix_columns(&GteMat3::IDENTITY, [sb; 3]);
                (b.mul(&node), mul_wide(&b, &node_wide))
            }
        }
    };
    // Equal to rounding: no lane left the halfword, and the plain basis
    // stands.
    let wrapped = (0..3).any(|r| (0..3).any(|c| (wide[r][c] - i64::from(m.m[r][c])).abs() > 4));
    if !wrapped {
        return None;
    }
    // K = R^T * M * (s * N)^-1 / S_b, N the host's own rotation (its
    // inverse its transpose).
    let rt = full_rotation_inverse(cam);
    let n = glam::Mat4::from_rotation_x(rot[0])
        * glam::Mat4::from_rotation_y(rot[1])
        * glam::Mat4::from_rotation_z(rot[2]);
    let nt: [[f32; 3]; 3] = std::array::from_fn(|r| std::array::from_fn(|c| n.col(r)[c]));
    let k = 1.0 / (cam.base_scale * f32::from(scale) / 4096.0);
    let mk = mul3(&mul3(&rt, &gte_to_f32(&m)), &nt);
    Some(mk.map(|row| row.map(|e| e * k)))
}

/// The model prefix for a node whose own matrix is known: its angle trio
/// `rot` (radians, the raw retail frame) and render scale `+0x72`. A node
/// whose eye matrix leaves retail's halfword lanes takes
/// [`wrapped_node_basis`] - a camera-relative node in place of its
/// [`camera_relative_part`] basis, a plain node as a basis in front of its
/// rotation at its own point; every other node draws exactly as
/// [`camera_relative_model_prefix`] places it (`None` for a plain node).
pub fn node_model_prefix(
    flags: u16,
    world_pos: [f32; 3],
    rot: [f32; 3],
    scale: u16,
    cam: Option<&PartCameraPose>,
    frame_flip: bool,
) -> Option<[f32; 16]> {
    let c = cam?;
    let wrapped = wrapped_node_basis(flags, rot, scale, c);
    let part = match camera_relative_part(flags, world_pos, c) {
        Some(mut part) => {
            if let Some(b) = wrapped {
                part.basis = b;
            }
            part
        }
        None => CameraRelativePart {
            pos: world_pos,
            basis: wrapped?,
        },
    };
    Some(prefix_of(flags, world_pos, &part, frame_flip))
}

/// The host-side model prefix for a part: `T(pos) * K`, column-major, to put
/// in place of the `T(world_pos)` a host composes a part with.
///
/// `world_pos` is the draw record's position, which is also the node's raw
/// `+0x14` trio - the eye-space offset the `0x400` arm locks the node at.
/// `frame_flip` says the host's model frame is the retail frame with Y
/// negated (the battle passes, whose models and camera each carry one
/// `scale(1,-1,1)`); the field passes compose on the raw retail frame and
/// pass `false`. `None` - no `0x780` bit, or no retail camera pose - means
/// "compose as before": the prefix is only ever a replacement, never an extra
/// factor on a flag-free part, so the retail default draws bit-identically.
///
/// REF: FUN_8001CF50 (the host placement of its result; the rotation itself
/// is the port [`camera_view_rotation`])
pub fn camera_relative_model_prefix(
    flags: u16,
    world_pos: [f32; 3],
    cam: Option<&PartCameraPose>,
    frame_flip: bool,
) -> Option<[f32; 16]> {
    let cam = cam?;
    let part = camera_relative_part(flags, world_pos, cam)?;
    Some(prefix_of(flags, world_pos, &part, frame_flip))
}

fn prefix_of(
    flags: u16,
    world_pos: [f32; 3],
    part: &CameraRelativePart,
    frame_flip: bool,
) -> [f32; 16] {
    let sy = if frame_flip { -1.0 } else { 1.0 };
    // Back into the host frame, `F K F` for the basis. The skip arm keeps the
    // full camera's translation (retail leaves `+0x2C` as the full camera put
    // it) - the node's own world point, which in the host frame is `F p` like
    // any other translation ([`part_model_place`]); the locked arm's
    // placement is a retail-frame point, `F p` here too.
    let p = if flags & view_rot_flags::USE_SAVED_MATRIX != 0 {
        [part.pos[0], part.pos[1] * sy, part.pos[2]]
    } else {
        [world_pos[0], world_pos[1] * sy, world_pos[2]]
    };
    let fl = [1.0, sy, 1.0];
    let b = &part.basis;
    let e = |r: usize, c: usize| fl[r] * b[r][c] * fl[c];
    [
        e(0, 0),
        e(1, 0),
        e(2, 0),
        0.0, //
        e(0, 1),
        e(1, 1),
        e(2, 1),
        0.0, //
        e(0, 2),
        e(1, 2),
        e(2, 2),
        0.0, //
        p[0],
        p[1],
        p[2],
        1.0,
    ]
}

/// The basis a **camera-facing terrain / decoration cell** draws with, put in
/// front of the cell's own rotation: row-major `K = R^T * P` in the raw
/// retail frame, `R` the full camera rotation the host's view applies and `P`
/// the camera rotation with the flagged axes left out. `None` when the record
/// flags carry no `0x380` bit (the cell draws under the full camera, as the
/// host already composes it) or there is no retail camera pose.
///
/// The decoration pass `FUN_801F7088` tests the record's `+0x12 & 0x380`
/// (`0x801F770C..0x801F7718`). Set, it loads the base matrix `0x8007BF10`
/// (`FUN_8005B618`) and post-multiplies the camera's `RotMatrixX(pitch)`
/// unless `0x80` is set, `RotMatrixY(yaw)` unless `0x100`, `RotMatrixZ(roll)`
/// unless `0x200` (the angles `_DAT_8007B790..94`), then the record's own
/// `+0x08 / +0x0A / +0x0C` rotations (`0x801F779C..0x801F77E4`), which the
/// clear arm puts on the full camera matrix instead. Both arms carry the base
/// scale, so unlike a move-VM part's `FUN_8001CF50` skip arm
/// ([`camera_relative_part`]) there is no `6 / S_b` factor.
///
/// PORT: FUN_801F7088 (the `+0x12 & 0x380` arm, `0x801F770C..0x801F779C`)
pub fn decoration_cell_basis(
    record_flags: u16,
    cam: Option<&PartCameraPose>,
) -> Option<[[f32; 3]; 3]> {
    let skip = record_flags & 0x0380;
    if skip == 0 {
        return None;
    }
    let cam = cam?;
    let partial = camera_view_rotation(skip, cam.pitch, cam.yaw, cam.roll)?;
    Some(mul3(&full_rotation_inverse(cam), &gte_to_f32(&partial)))
}

/// The model of a **placed object** whose record turns it to the camera:
/// `model` (the actor's live spawn matrix, raw retail frame) with its linear
/// part behind the dispatcher's skip-arm basis, its point kept. `None` for a
/// record without the bits, or without a retail camera pose.
///
/// The restage `FUN_80020F88` copies the record's `+0x12 & 0x3E8` into the
/// actor's `+0x52` (`0x80021004..0x80021010`), and the static arm of
/// `FUN_8001ADA4` hands an actor with `+0x52 & 0x780` to `FUN_8001CF50` in
/// place of the camera product (`0x8001B36C..0x8001B3A4`), its node matrix
/// carrying the render scale and the angle trio. So a placed object takes the
/// part's arm with its `6 / S_b` factor, not the decoration pass's
/// ([`decoration_cell_basis`]).
///
/// REF: FUN_80020F88, FUN_8001ADA4, FUN_8001CF50
pub fn placed_object_facing_model(
    record_flags: u16,
    model: &[f32; 16],
    cam: Option<&PartCameraPose>,
) -> Option<[f32; 16]> {
    let prefix = camera_relative_model_prefix(
        record_flags & 0x0380,
        [model[12], model[13], model[14]],
        cam,
        false,
    )?;
    let mut linear = *model;
    (linear[12], linear[13], linear[14]) = (0.0, 0.0, 0.0);
    Some(
        (glam::Mat4::from_cols_array(&prefix) * glam::Mat4::from_cols_array(&linear))
            .to_cols_array(),
    )
}

/// The model prefix both play hosts place a move-VM part with: the
/// camera-relative prefix ([`camera_relative_model_prefix`]) for a
/// `+0x52 & 0x780` node, else the plain translation `T(F p)`.
///
/// `frame_flip` is the battle frame, whose view-projection carries the
/// trailing `scale(1,-1,1)` (`psx_camera_vp`) that cancels the per-model
/// Y-flip: a model `T(q) * R * F` reaches the retail camera as the point
/// `F q`, so a node at retail `+0x14 = p` is placed at `q = F p`. Placing it
/// at `p` drew every off-floor battle effect mirrored through the floor -
/// `vera_summon_mid_cast`'s glows, seated at `y = -0x280` over the target's
/// raised hand (PROT 0905 arm 0), rendered under the stage.
pub fn part_model_place(
    flags: u16,
    world_pos: [f32; 3],
    cam: Option<&PartCameraPose>,
    frame_flip: bool,
) -> [f32; 16] {
    part_model_place_node(flags, world_pos, [0.0; 3], 0x1000, cam, frame_flip)
}

/// [`part_model_place`] for a node whose angle trio `rot` (radians, the raw
/// retail frame) and render scale `+0x72` are known, so a camera-relative
/// node whose eye matrix leaves the halfword draws as retail's does
/// ([`node_model_prefix`]).
pub fn part_model_place_node(
    flags: u16,
    world_pos: [f32; 3],
    rot: [f32; 3],
    scale: u16,
    cam: Option<&PartCameraPose>,
    frame_flip: bool,
) -> [f32; 16] {
    node_model_prefix(flags, world_pos, rot, scale, cam, frame_flip).unwrap_or_else(|| {
        let y = if frame_flip {
            -world_pos[1]
        } else {
            world_pos[1]
        };
        [
            1.0,
            0.0,
            0.0,
            0.0,
            0.0,
            1.0,
            0.0,
            0.0,
            0.0,
            0.0,
            1.0,
            0.0,
            world_pos[0],
            y,
            world_pos[2],
            1.0,
        ]
    })
}

/// A move-VM node's model rotation, the matrix both play hosts compose
/// between [`part_model_place`] and the per-model flip.
///
/// The per-actor dispatcher builds the node's rotation from its angle trio
/// `+0x24 / +0x26 / +0x28` with `FUN_80026988` (`0x8001B2A4..0x8001B2CC`
/// in `FUN_8001ADA4`), which is `Rx * Ry * Rz` in retail's frame
/// ([`crate::battle_intro::placement_rotation`] pins the order). `rot` is
/// that trio in radians, X / Y / Z.
///
/// In the battle frame (`frame_flip`) a model `T * R * F` reaches the retail
/// camera as `F * R * F` applied to the retail-frame vertex, so `R` is the
/// retail rotation conjugated by the flip: `Rx(-x) * Ry(y) * Rz(-z)`. The
/// field frame composes on the raw retail frame and takes it as is. The
/// hosts' earlier `Ry * Rx * Rz` with unflipped angles agreed with retail
/// only while at most the yaw was non-zero; a node turned about two axes
/// (`vera_summon_mid_cast`'s flash rays) drew at another angle.
pub fn part_rotation(rot: [f32; 3], frame_flip: bool) -> [f32; 16] {
    let (x, z) = if frame_flip {
        (-rot[0], -rot[2])
    } else {
        (rot[0], rot[2])
    };
    (glam::Mat4::from_rotation_x(x)
        * glam::Mat4::from_rotation_y(rot[1])
        * glam::Mat4::from_rotation_z(z))
    .to_cols_array()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f32 = 2e-3;

    /// Mule's arm 17 spray: a `0x380` node at render scale `9830` (`2.4`).
    /// `ScaleMatrix` by `0x6000` keeps `14.4`'s low halfword, `-1.6`, so the
    /// part draws a ninth of the plain product's size and turned inside out;
    /// a unit-scale node keeps the plain basis.
    #[test]
    fn a_skip_arm_node_past_the_halfword_draws_wrapped() {
        let cam = battle_cam([0.0, 0.0, 0.0]);
        assert!(wrapped_node_basis(0x0380, [0.0; 3], 0x1000, &cam).is_none());
        assert!(wrapped_node_basis(0x0380, [0.0; 3], 0x1400, &cam).is_none());
        let k = wrapped_node_basis(0x0380, [0.0; 3], 9830, &cam).unwrap();
        // S_b * R * K * s = M, so R * K is M / (S_b * s).
        let r = full(&cam);
        let rk = mul3(&r, &k);
        let lane = -6556.0 / 4096.0 / (BATTLE_BASE_SCALE * 9830.0 / 4096.0);
        let want = [[lane, 0.0, 0.0], [0.0, lane, 0.0], [0.0, 0.0, lane]];
        assert_close(&rk, &want);
        // A plain node folds into the camera matrix `S_b * R`, whose `4x`
        // lanes saturate past `2.0` rather than wrap.
        assert!(wrapped_node_basis(0, [0.0; 3], 0x1F00, &cam).is_none());
        let k = wrapped_node_basis(0, [0.0; 3], 9830, &cam).unwrap();
        let rk = mul3(&r, &k);
        let s = BATTLE_BASE_SCALE * 9830.0 / 4096.0;
        assert!(
            rk.iter().flatten().all(|e| e.abs() * s <= 8.0 + EPS),
            "{rk:?}"
        );
        assert!(rk[0][0] * s > 7.9, "{rk:?}");
    }

    /// The battle rotation, applied after the per-model flip, is the retail
    /// `Rx * Ry * Rz` applied before it: `R * F == F * R_psx` for a node
    /// turned about all three axes.
    #[test]
    fn the_battle_part_rotation_is_retails_under_the_flip() {
        let rot = [0.7f32, -1.3, 2.1];
        let f = glam::Mat4::from_scale(glam::Vec3::new(1.0, -1.0, 1.0));
        let retail = glam::Mat4::from_cols_array(&part_rotation(rot, false));
        let battle = glam::Mat4::from_cols_array(&part_rotation(rot, true));
        let lhs = (battle * f).to_cols_array();
        let rhs = (f * retail).to_cols_array();
        for (a, b) in lhs.iter().zip(rhs.iter()) {
            assert!((a - b).abs() < 1e-5, "{lhs:?} vs {rhs:?}");
        }
        // The field frame is retail's own builder.
        let psx = crate::battle_intro::placement_rotation(
            (0.7f32 * 4096.0 / std::f32::consts::TAU).round() as u16,
            0,
            0,
        );
        let mine = glam::Mat4::from_cols_array(&part_rotation([0.7, 0.0, 0.0], false));
        assert!(psx.abs_diff_eq(mine, 2e-3));
    }

    /// A battle part's placement is the retail point under the frame flip,
    /// whether it is a plain node or a skip-bit billboard; a field part keeps
    /// the raw retail point.
    #[test]
    fn a_battle_part_is_placed_at_the_flipped_retail_point() {
        let cam = battle_cam([0.0, 0.0, 0.0]);
        let p = [-365.0, -430.0, -810.0];
        for flags in [0u16, 0x0380] {
            let m = part_model_place(flags, p, Some(&cam), true);
            assert_eq!([m[12], m[13], m[14]], [-365.0, 430.0, -810.0], "{flags:#x}");
        }
        let m = part_model_place(0, p, None, false);
        assert_eq!([m[12], m[13], m[14]], p);
    }

    fn field_cam() -> PartCameraPose {
        PartCameraPose {
            pitch: 0.61,
            yaw: -0.93,
            roll: 0.17,
            focus: [1200.0, -40.0, -400.0],
            tr_unit: [10.0, 85.0, 2730.0],
            base_scale: FIELD_BASE_SCALE,
        }
    }

    fn battle_cam(focus: [f32; 3]) -> PartCameraPose {
        PartCameraPose::from_battle(&BattleCamPose {
            pitch: 32.0,
            yaw: 224.0,
            tr: [0.0, 1280.0, 7680.0],
            focus,
            roll: 0.0,
        })
    }

    /// Row-major full camera rotation, the host's `R`.
    fn full(cam: &PartCameraPose) -> [[f32; 3]; 3] {
        let r = camera_rotation(cam.pitch, cam.yaw, cam.roll);
        [0, 1, 2].map(|row| [0, 1, 2].map(|c| r[c * 4 + row]))
    }

    fn rx(a: f32) -> [[f32; 3]; 3] {
        let (s, c) = a.sin_cos();
        [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
    }

    fn rz(a: f32) -> [[f32; 3]; 3] {
        let (s, c) = a.sin_cos();
        [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
    }

    const ID: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    fn assert_close(a: &[[f32; 3]; 3], b: &[[f32; 3]; 3]) {
        for r in 0..3 {
            for c in 0..3 {
                assert!(
                    (a[r][c] - b[r][c]).abs() < EPS,
                    "[{r}][{c}]: {a:?} vs {b:?}"
                );
            }
        }
    }

    #[test]
    fn a_flag_free_part_gets_no_prefix() {
        let cam = field_cam();
        // Bits outside 0x780 (0x20 is the dispatcher's own draw gate) leave
        // the full-camera composition alone.
        for flags in [0u16, 0x0020, 0x0040, 0x0800, 0x0001] {
            assert!(camera_relative_part(flags, [1.0, 2.0, 3.0], &cam).is_none());
            assert!(
                camera_relative_model_prefix(flags, [1.0, 2.0, 3.0], Some(&cam), false).is_none()
            );
        }
        // No retail pose (a host's own debug vantage): no prefix either.
        assert!(
            camera_relative_model_prefix(view_rot_flags::SKIP_YAW, [0.0; 3], None, false).is_none()
        );
    }

    #[test]
    fn skip_yaw_removes_exactly_the_yaw_factor() {
        let cam = field_cam();
        let pos = [300.0, -20.0, 50.0];
        let part = camera_relative_part(view_rot_flags::SKIP_YAW, pos, &cam).unwrap();
        // The host draws `R * K * N`; retail draws `Rx * Rz * N` (6x under a
        // 6x base, so the scale cancels on the field).
        let drawn = mul3(&full(&cam), &part.basis);
        assert_close(&drawn, &mul3(&rx(cam.pitch), &rz(cam.roll)));
        // The skip arm never moves the part.
        assert_eq!(part.pos, pos);
        // And the host prefix carries the same basis, column-major.
        let m =
            camera_relative_model_prefix(view_rot_flags::SKIP_YAW, pos, Some(&cam), false).unwrap();
        for r in 0..3 {
            for c in 0..3 {
                assert_eq!(m[c * 4 + r], part.basis[r][c]);
            }
        }
        assert_eq!([m[12], m[13], m[14], m[15]], [pos[0], pos[1], pos[2], 1.0]);
    }

    #[test]
    fn all_three_skips_make_a_screen_aligned_billboard() {
        let cam = field_cam();
        let flags =
            view_rot_flags::SKIP_PITCH | view_rot_flags::SKIP_YAW | view_rot_flags::SKIP_ROLL;
        let part = camera_relative_part(flags, [0.0; 3], &cam).unwrap();
        assert_close(&mul3(&full(&cam), &part.basis), &ID);
    }

    #[test]
    fn the_skip_arm_carries_the_literal_six_fold_scale_in_battle() {
        // In battle the base is 4x but `FUN_8001CF50` scales by `0x6000`, so a
        // camera-relative part is 1.5x a plain part.
        let cam = battle_cam([100.0, 0.0, -50.0]);
        let flags =
            view_rot_flags::SKIP_PITCH | view_rot_flags::SKIP_YAW | view_rot_flags::SKIP_ROLL;
        let part = camera_relative_part(flags, [0.0; 3], &cam).unwrap();
        let drawn = mul3(&full(&cam), &part.basis);
        let k = CAMERA_RELATIVE_SCALE / BATTLE_BASE_SCALE;
        assert_close(&drawn, &[[k, 0.0, 0.0], [0.0, k, 0.0], [0.0, 0.0, k]]);
    }

    #[test]
    fn a_tessellated_link_comes_nearer_along_each_view_ray() {
        let cam = battle_cam([100.0, 0.0, -50.0]);
        let k = 1.0 - TESSELLATED_LINK_NEARER_SHARE;
        for flip in [false, true] {
            let m = cam.tessellated_link_nearer(flip);
            // The eye is the fixed point.
            let eye = cam.eye_point(cam.eye_position(flip), flip);
            assert!(eye.iter().all(|c| c.abs() < 1e-2), "{eye:?}");
            for p in [[300.0, -40.0, 900.0], [-2000.0, 500.0, 6000.0]] {
                let q: [f32; 3] = std::array::from_fn(|i| m[i * 5] * p[i] + m[12 + i]);
                let (a, b) = (cam.eye_point(p, flip), cam.eye_point(q, flip));
                // A share nearer, on the same ray.
                for i in 0..3 {
                    assert!((b[i] - a[i] * k).abs() < 2e-2, "{a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn the_saved_matrix_arm_locks_the_part_to_its_eye_offset() {
        let cam = field_cam();
        let offset = [40.0, -12.0, 900.0];
        let part = camera_relative_part(view_rot_flags::USE_SAVED_MATRIX, offset, &cam).unwrap();
        // The host's eye point `R (p - focus) + tr_unit` is the retail
        // `+0x2C = S_b * (+0x14)` over `S_b`: the offset itself.
        let r = full(&cam);
        let d = [0, 1, 2].map(|i| part.pos[i] - cam.focus[i]);
        let eye = [0, 1, 2].map(|i| (0..3).map(|j| r[i][j] * d[j]).sum::<f32>() + cam.tr_unit[i]);
        for i in 0..3 {
            assert!((eye[i] - offset[i]).abs() < 0.05, "{eye:?} vs {offset:?}");
        }
        // And its orientation is the node's own, with no camera rotation.
        assert_close(&mul3(&r, &part.basis), &ID);
        // The saved-matrix bit wins over any skip bit, as the `0x400` test at
        // `0x8001CF7C` runs first.
        let both = view_rot_flags::USE_SAVED_MATRIX | view_rot_flags::SKIP_YAW;
        assert_eq!(camera_relative_part(both, offset, &cam), Some(part));
    }

    #[test]
    fn the_battle_frame_prefix_conjugates_by_the_y_flip() {
        let cam = battle_cam([0.0; 3]);
        let pos = [10.0, 20.0, 30.0];
        let flags = view_rot_flags::SKIP_YAW;
        let raw = camera_relative_part(flags, pos, &cam).unwrap();
        let m = camera_relative_model_prefix(flags, pos, Some(&cam), true).unwrap();
        // Skip arm: the full camera's translation, which in the flipped host
        // frame is `F p` - the frame's VP undoes the flip on the way to the
        // retail camera (`vera_summon_mid_cast`'s glows drew under the floor
        // while this read `p`).
        assert_eq!([m[12], m[13], m[14]], [pos[0], -pos[1], pos[2]]);
        // Basis `F K F`: the Y row and column change sign, the rest do not.
        let sign = [1.0, -1.0, 1.0];
        for r in 0..3 {
            for c in 0..3 {
                assert_eq!(m[c * 4 + r], sign[r] * raw.basis[r][c] * sign[c]);
            }
        }
        // Locked arm: the retail-frame placement comes back Y-negated.
        let locked = view_rot_flags::USE_SAVED_MATRIX;
        let raw = camera_relative_part(locked, pos, &cam).unwrap();
        let m = camera_relative_model_prefix(locked, pos, Some(&cam), true).unwrap();
        assert_eq!([m[12], m[13], m[14]], [raw.pos[0], -raw.pos[1], raw.pos[2]]);
    }

    /// A decoration cell flagged on every axis faces the camera outright:
    /// the full camera rotation times the basis is the identity. A cell with
    /// no `0x380` bit, or no camera, takes no basis.
    #[test]
    fn a_fully_flagged_decoration_cell_faces_the_camera() {
        let cam = field_cam();
        assert!(decoration_cell_basis(0x0013, Some(&cam)).is_none());
        assert!(decoration_cell_basis(0x0380, None).is_none());
        let k = decoration_cell_basis(0x0393, Some(&cam)).expect("flagged");
        let rk = mul3(&full(&cam), &k);
        for (r, row) in rk.iter().enumerate() {
            for (c, &v) in row.iter().enumerate() {
                let want = if r == c { 1.0 } else { 0.0 };
                assert!((v - want).abs() < EPS, "[{r}][{c}] = {v}");
            }
        }
    }

    /// Pitch alone left out (`0x80`, `rugi`'s candle glows) under a camera
    /// with no yaw or roll: the basis undoes exactly the pitch, so the cell's
    /// own vertical plane stays square to the view.
    #[test]
    fn a_pitch_flagged_decoration_cell_undoes_only_the_pitch() {
        let cam = PartCameraPose {
            yaw: 0.0,
            roll: 0.0,
            ..field_cam()
        };
        let k = decoration_cell_basis(0x0080, Some(&cam)).expect("flagged");
        let rk = mul3(&full(&cam), &k);
        for (r, row) in rk.iter().enumerate() {
            for (c, &v) in row.iter().enumerate() {
                let want = if r == c { 1.0 } else { 0.0 };
                assert!((v - want).abs() < EPS, "[{r}][{c}] = {v}");
            }
        }
    }
}
