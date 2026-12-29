//! A posed field actor as the GTE holds it, in integers: the per-bone matrix
//! and translation the actor draw walk loads ahead of each object, and the
//! eye-space point one of the object's vertices lands on.
//!
//! `FUN_8001ADA4` (the field actor draw walk) runs `MVMVA` (`sf = 1`) of the
//! actor's world position `+0x14..+0x18` through the camera matrix
//! `FUN_800172C0` left loaded (`cop2 0x480012` at `0x8001AE20`) into the
//! actor's eye-space translation `+0x2C..+0x34`. Its posed arm
//! `FUN_8001B964` then:
//!
//! 1. builds `RotMatrix` of the actor's angle triple `+0x24` (`FUN_80026988`)
//!    and multiplies the camera matrix `0x1F8003C8` into it (`FUN_8005B3A8`);
//! 2. scales the product's columns by the render scale `+0x72` when it is not
//!    `0x1000` (`FUN_8005B4E8`);
//! 3. for each object, `FUN_8001BE80` loads that matrix with the actor's
//!    eye-space translation as `TR` and runs `MVMVA` (`sf = 1`) of the bone's
//!    translation (`cop2 0x480012` at `0x8001C0E0`): the `MAC` result is the
//!    object's `TR` (`0x8001B9F8..` copies `MAC1..3` into control 5..7);
//! 4. turns the matrix by the bone's angles in place, Z then Y then X
//!    (`FUN_8004638C`, `FUN_8004629C`, `FUN_800461A4`: `R * Rz * Ry * Rx`);
//! 5. hands the object to the TMD renderer, whose `RTPS` puts each vertex at
//!    `(TR << 12 + R * v) >> 12`.
//!
//! Every step truncates toward minus infinity (the `sf = 1` shift and each
//! matrix product's `>> 12`), so each translation sits up to one eye unit
//! below the exact value, the actor's and each bone's on top of the vertex's.
//! The `f32` skin and model matrix the hosts draw with carry none of it: at a
//! close-up's depth that is about half a pixel on every edge of a character.
//!
//! REF: FUN_8001ADA4, FUN_8001B964, FUN_8001BE80, FUN_8005B3A8, FUN_8005B4E8

use super::{FieldGteView, GteMat3, mvmva};

/// One object's GTE state: its rotation `RT` and translation `TR`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActorGteBone {
    pub rot: GteMat3,
    pub tr: [i32; 3],
}

impl ActorGteBone {
    /// The eye-space point (`MAC1..3`, before `RTPS`'s divide) a vertex of
    /// this object lands on.
    pub fn eye_point(&self, v: [i16; 3]) -> [i32; 3] {
        mvmva(&self.rot, self.tr, v)
    }
}

/// `ScaleMatrix` (`FUN_8005B4E8`): column `j` of `m` times `s[j]`, each
/// product shifted down 12 and kept to its low halfword.
pub fn scale_matrix_columns(m: &GteMat3, s: [i32; 3]) -> GteMat3 {
    let mut out = *m;
    for row in out.m.iter_mut() {
        for (c, e) in row.iter_mut().enumerate() {
            *e = ((i32::from(*e).wrapping_mul(s[c])) >> 12) as i16;
        }
    }
    out
}

/// The actor's eye-space translation `+0x2C..+0x34`: `MVMVA` of its world
/// position through the frame's camera matrix (`0x8001AE20`).
pub fn actor_eye_translation(view: &FieldGteView, pos: [i16; 3]) -> [i32; 3] {
    mvmva(&view.rot, view.tr, pos)
}

/// The GTE state `FUN_8001B964` loads for each object of a posed actor at
/// world position `pos`, angle triple `angles` (`+0x24..+0x28`, X / Y / Z)
/// and render scale `scale` (`+0x72`, `0x1000` = 1), one entry per bone of
/// `bones` (`(translation, [x, y, z] angles)`, the clip sampler's output).
pub fn field_actor_bones(
    view: &FieldGteView,
    pos: [i16; 3],
    angles: [i16; 3],
    scale: u16,
    bones: &[([i16; 3], [i16; 3])],
) -> Vec<ActorGteBone> {
    let mut out = Vec::with_capacity(bones.len());
    field_actor_bones_into(view, pos, angles, scale, bones, &mut out);
    out
}

/// [`field_actor_bones`] into a caller's buffer: `out` is cleared and
/// refilled, so a host that keeps it between frames allocates nothing.
pub fn field_actor_bones_into(
    view: &FieldGteView,
    pos: [i16; 3],
    angles: [i16; 3],
    scale: u16,
    bones: &[([i16; 3], [i16; 3])],
    out: &mut Vec<ActorGteBone>,
) {
    let actor = crate::battle_intro::euler_rot_psx((angles[0], angles[1], angles[2]));
    let mut rot = view.rot.mul(&actor);
    if scale != 0x1000 {
        rot = scale_matrix_columns(&rot, [i32::from(scale); 3]);
    }
    out.clear();
    pose_bones_into(&rot, actor_eye_translation(view, pos), bones, out);
}

/// Steps 3 and 4: each bone's `RT` / `TR` under the actor's matrix and
/// eye-space translation, appended to `out`.
fn pose_bones_into(
    rot: &GteMat3,
    tr: [i32; 3],
    bones: &[([i16; 3], [i16; 3])],
    out: &mut Vec<ActorGteBone>,
) {
    out.extend(bones.iter().map(|&b| pose_bone(rot, tr, b)));
}

/// One bone of [`field_actor_bones`]: its rotation composed on `rot` (the
/// actor's matrix), its translation through `rot` and `tr` (the actor's
/// eye-space translation).
pub fn pose_bone(rot: &GteMat3, tr: [i32; 3], (t, r): ([i16; 3], [i16; 3])) -> ActorGteBone {
    let angle = |a: i16| (a as u16) & 0xFFF;
    ActorGteBone {
        rot: rot
            .mul(&GteMat3::rot_z_psx(angle(r[2])))
            .mul(&GteMat3::rot_y_psx(angle(r[1])))
            .mul(&GteMat3::rot_x_psx(angle(r[0]))),
        tr: mvmva(rot, tr, t),
    }
}

/// A posed field actor's vertices placed through the GTE's integer pipeline
/// ([`field_actor_bones`]) and handed back in the raw Y-down world space the
/// hosts' camera draws: the eye-space point less the field base matrix's
/// scale, through the inverse of the camera's `f32` view
/// ([`legaia_engine_camera::psx_camera::psx_camera_vp`] without its
/// projection). A body placed this way draws through the camera alone. Both
/// hosts place through this one type: the native window from its posed
/// builders' hook, the play page from its mesh's object-local corners
/// ([`Self::place_vertices`]).
#[derive(Debug, Clone, Copy)]
pub struct ActorGtePlace {
    gte: FieldGteView,
    view_inv: glam::Mat4,
    /// The view [`Self::view_inv`] inverts, in `f64`.
    view_exact: glam::DMat4,
    /// Host eye units per GTE eye unit: the field's `1x` view under the
    /// `6x` base matrix, the battle's eye as it stands.
    eye_scale: f32,
    /// The field hands back raw Y-down world points (its camera carries the
    /// world flip), the battle the Y-up render frame its bodies' models
    /// flip into.
    raw_out: bool,
    /// The camera's angle globals, for a node `FUN_8001CF50` turns by only
    /// some of them.
    angles: [u16; 3],
}

impl ActorGtePlace {
    /// The placement through the frame's camera `view`.
    pub fn new(view: &legaia_engine_camera::psx_camera::FieldCameraView) -> Self {
        Self::through(
            FieldGteView::from_field_view(view, legaia_engine_camera::projection::GTE_OFY as i32),
            4096.0 / f32::from(super::FIELD_BASE_Q12),
            true,
            [view.pitch, view.yaw, view.roll].map(super::psx_angle),
        )
    }

    /// The placement through a battle frame's camera `pose`
    /// ([`FieldGteView::from_battle_pose`], the `4x` base matrix
    /// `FUN_80048A08` composes under): the points come back in the battle's
    /// Y-up render frame with the world scale folded in, so a body placed
    /// this way draws through the battle camera without the scale the
    /// other actor draws compose on.
    pub fn battle(pose: &legaia_engine_camera::projection::BattleCamPose) -> Self {
        let angle = |a: f32| (a.round() as i64 & 0xFFF) as u16;
        Self::through(
            FieldGteView::from_battle_pose(pose),
            1.0,
            false,
            [angle(pose.pitch), angle(pose.yaw), angle(pose.roll)],
        )
    }

    /// The placement through `gte`, whose eye units are `1 / eye_scale` of
    /// the host's. The points come back through the inverse of the GTE's own
    /// `RT` / `TR`, not of the exact camera: PSX mode's vertex stage floors
    /// the camera's translation as `MVMVA` does, and a point taken back
    /// through the exact one would lose its last unit there.
    fn through(gte: FieldGteView, eye_scale: f32, raw_out: bool, angles: [u16; 3]) -> Self {
        use legaia_engine_camera::psx_camera::WORLD_FLIP;
        // The battle's world scale stays folded in the points it hands back.
        let unscale = if raw_out {
            eye_scale
        } else {
            4096.0 / f32::from(super::BATTLE_BASE_Q12)
        };
        let r =
            |row: usize, col: usize| f64::from(gte.rot.m[row][col]) / 4096.0 * f64::from(unscale);
        let t = |row: usize| f64::from(gte.tr[row]) * f64::from(eye_scale);
        let view = glam::DMat4::from_cols_array(&[
            r(0, 0),
            r(1, 0),
            r(2, 0),
            0.0, //
            r(0, 1),
            r(1, 1),
            r(2, 1),
            0.0, //
            r(0, 2),
            r(1, 2),
            r(2, 2),
            0.0, //
            t(0),
            t(1),
            t(2),
            1.0,
        ]) * glam::DMat4::from_cols_array(&WORLD_FLIP.map(f64::from));
        Self {
            gte,
            view_inv: view.inverse().as_mat4(),
            view_exact: view,
            eye_scale,
            raw_out,
            angles,
        }
    }

    /// This placement for a frame shown through `shown`'s camera: a point
    /// still goes through this one's `RT` / `TR`, and comes back where
    /// `shown` puts it on the same eye point.
    pub fn shown_through(self, shown: &Self) -> Self {
        Self {
            view_inv: shown.view_inv,
            view_exact: shown.view_exact,
            ..self
        }
    }

    /// The GTE state of each object of a body at world position `pos`
    /// (raw, Y down), angle triple `angles` (`+0x24..+0x28`) and render scale
    /// `scale` (`1.0` = `0x1000`).
    pub fn bones_at(
        &self,
        pos: [f32; 3],
        angles: [u16; 3],
        scale: f32,
        bones: &[([i16; 3], [i16; 3])],
    ) -> Vec<ActorGteBone> {
        let mut out = Vec::with_capacity(bones.len());
        self.bones_at_into(pos, angles, scale, bones, &mut out);
        out
    }

    /// [`Self::bones_at`] into a caller's buffer, cleared and refilled.
    pub fn bones_at_into(
        &self,
        pos: [f32; 3],
        angles: [u16; 3],
        scale: f32,
        bones: &[([i16; 3], [i16; 3])],
        out: &mut Vec<ActorGteBone>,
    ) {
        field_actor_bones_into(
            &self.gte,
            pos.map(|c| c.round() as i16),
            angles.map(|a| a as i16),
            (scale * 4096.0).round() as u16,
            bones,
            out,
        );
    }

    /// [`Self::bones_at_into`] for an object whose host model matrix (raw
    /// mesh to raw world) is its placement: whole-unit position, q3.12
    /// rotation. `false`, with `out` empty, for a model off that grid (a
    /// scaled prop).
    pub fn bones_of_model_into(
        &self,
        model: &glam::Mat4,
        bones: &[([i16; 3], [i16; 3])],
        out: &mut Vec<ActorGteBone>,
    ) -> bool {
        out.clear();
        let whole = |v: f32| ((v - v.round()).abs() < 0.01).then(|| v.round() as i16);
        let mut rot = GteMat3 { m: [[0; 3]; 3] };
        let mut pos = [0i16; 3];
        for (r, (row, pos)) in rot.m.iter_mut().zip(&mut pos).enumerate() {
            for (c, entry) in row.iter_mut().enumerate() {
                let Some(e) = whole(model.col(c)[r] * 4096.0) else {
                    return false;
                };
                *entry = e;
            }
            let Some(p) = whole(model.w_axis[r]) else {
                return false;
            };
            *pos = p;
        }
        pose_bones_into(
            &self.gte.rot.mul(&rot),
            actor_eye_translation(&self.gte, pos),
            bones,
            out,
        );
        true
    }

    /// Where vertex `v` of an object with GTE state `bone` stands in raw world
    /// space; an object past the clip's bones stands at the origin, as the
    /// count-equality contract leaves no such object drawn.
    pub fn world(&self, bone: Option<&ActorGteBone>, v: [i16; 3]) -> [f32; 3] {
        let Some(b) = bone else {
            return [0.0; 3];
        };
        // The middle of the unit, not its edge: PSX mode's vertex stage floors
        // the eye point it reads back out of this `f32` position, and a corner
        // set on the edge can floor a unit short.
        self.world_of_eye_f(b.eye_point(v).map(|c| f64::from(c) + 0.5))
    }

    /// The `SXY` word `RTPS` writes for the whole eye point `e` in a battle:
    /// `IR1` / `IR2` and `SZ` saturated, the GTE's own divide, `SX` / `SY`
    /// held to eleven bits.
    pub fn battle_screen_point(&self, e: [i32; 3]) -> [i32; 2] {
        /// `OFX` / `OFY` of a battle's drawing environment.
        const CENTRE: [i64; 2] = [160, 114];
        let q = super::gte_divide(self.gte.h, e[2].clamp(0, 0xFFFF) as u16).0;
        std::array::from_fn(|k| {
            let ir = i64::from(e[k].clamp(-0x8000, 0x7FFF));
            (CENTRE[k] + ((ir * q) >> 16)).clamp(-1024, 1023) as i32
        })
    }

    /// [`Self::bones_at`] at render scale `1.0` for a body whose eye-space
    /// translation is `tr` (its node's stored `+0x2C..+0x34`) and not its
    /// position's under this view.
    pub fn bones_at_eye(
        &self,
        tr: [i32; 3],
        angles: [u16; 3],
        bones: &[([i16; 3], [i16; 3])],
    ) -> Vec<ActorGteBone> {
        let [x, y, z] = angles.map(|a| a as i16);
        let rot = self
            .gte
            .rot
            .mul(&crate::battle_intro::euler_rot_psx((x, y, z)));
        let mut out = Vec::with_capacity(bones.len());
        pose_bones_into(&rot, tr, bones, &mut out);
        out
    }

    /// The eye-space translation of a body at world position `pos` (raw, Y
    /// down): the node's `+0x2C..+0x34` ([`actor_eye_translation`]).
    pub fn eye_translation(&self, pos: [f32; 3]) -> [i32; 3] {
        actor_eye_translation(&self.gte, pos.map(|c| c.round() as i16))
    }

    /// A model of one object at `pos`, turned `yaw` about Y.
    pub fn place_model(&self, pos: [i16; 3], yaw: i16, model: &[[f32; 3]], out: &mut [[f32; 3]]) {
        let at = pos.map(f32::from);
        let bone = self.bones_at(at, [0, yaw as u16, 0], 1.0, &[([0; 3], [0; 3])]);
        for (o, v) in out.iter_mut().zip(model) {
            *o = self.world(bone.first(), v.map(|c| c.round() as i16));
        }
    }

    /// [`Self::world`] brought nearer the eye by `pull` of its depth, on the
    /// same screen pixel: for a body retail links over geometry it lies in.
    /// The floor of the projection cuts anywhere in a pixel, so the moved point
    /// aims at the middle of the one the GTE wrote.
    pub fn world_pulled(&self, bone: &ActorGteBone, v: [i16; 3], pull: f32) -> [f32; 3] {
        let e = bone.eye_point(v);
        self.world_at_depth(e, (e[2] as f32 * (1.0 - pull)) as i32)
    }

    /// [`Self::world`] taken `sz` eye units deeper on the same screen pixel:
    /// for a body retail draws with the ordering table's base moved up, whose
    /// packets link that much behind where its corners stand.
    pub fn world_pushed(&self, bone: Option<&ActorGteBone>, v: [i16; 3], sz: i32) -> [f32; 3] {
        let Some(b) = bone else {
            return [0.0; 3];
        };
        let e = b.eye_point(v);
        self.world_at_depth(e, e[2] + sz)
    }

    /// The point at depth `z` on the pixel the GTE writes for the eye point
    /// `e`.
    fn world_at_depth(&self, e: [i32; 3], z: i32) -> [f32; 3] {
        let h = i32::from(self.gte.h);
        if 2 * z.min(e[2]) <= h || e[2] > 0xFFFF {
            return self.world_of_eye(e);
        }
        let q = super::gte_divide(self.gte.h, e[2] as u16).0;
        let at = |c: i32| {
            let s = (i64::from(c.clamp(-0x8000, 0x7FFF)) * q) >> 16;
            ((s as f32 + 0.5) * z as f32 / h as f32).round() as i32
        };
        self.world_of_eye([at(e[0]), at(e[1]), z])
    }

    /// The camera's `RT` and `TR` as the placement loads them.
    pub fn gte_registers(&self) -> ([[i16; 3]; 3], [i32; 3]) {
        (self.gte.rot.m, self.gte.tr)
    }

    /// The projection distance `H` the placement's GTE view carries.
    pub fn gte_h(&self) -> u16 {
        self.gte.h
    }

    /// Where the eye-space point `e` (whole GTE units) stands in host space.
    pub fn world_of_eye(&self, e: [i32; 3]) -> [f32; 3] {
        let e = e.map(|c| c as f32 * self.eye_scale);
        let w = self.view_inv * glam::Vec4::new(e[0], e[1], e[2], 1.0);
        if self.raw_out {
            [w.x, -w.y, w.z]
        } else {
            [w.x, w.y, w.z]
        }
    }

    /// The GTE state the render dispatcher `FUN_8001ADA4` loads for a move-VM
    /// node: position `+0x14` (raw, Y down), angle trio `+0x24` (radians),
    /// render scale `+0x72` and the `+0x52` word whose `0x780` bits pick the
    /// matrix.
    ///
    /// The node matrix is `RotMatrix` of the trio behind the scale
    /// (`0x8001B240..0x8001B2CC`). With no `0x780` bit the camera matrix
    /// multiplies it (`FUN_8005B3A8`); a skip bit leaves axes out of the camera
    /// and scales by the literal `0x6000` first; `0x400` takes the base matrix
    /// alone, for the rotation and the position both (`FUN_8001CF50`,
    /// [`super::camera_relative_part`]). Any other node's position goes through
    /// the camera matrix, whose own translation is already floored, so it
    /// floors twice (`cop2 0x480012` at `0x8001AE20`).
    // PORT: FUN_8001ADA4 (`0x8001AE0C..0x8001AE34`, `0x8001B240..0x8001B414`)
    pub fn node(&self, flags: u16, pos: [f32; 3], rot: [f32; 3], scale: u16) -> ActorGteBone {
        let [x, y, z] = rot.map(|a| super::psx_angle(a) as i16);
        let mut node = crate::battle_intro::euler_rot_psx((x, y, z));
        if scale != 0x1000 {
            node = scale_matrix_columns(&GteMat3::IDENTITY, [i32::from(scale); 3]).mul(&node);
        }
        let pos = pos.map(|c| c.round() as i32 as i16);
        let tr = actor_eye_translation(&self.gte, pos);
        if flags & super::CAMERA_RELATIVE_MASK == 0 {
            return ActorGteBone {
                rot: self.gte.rot.mul(&node),
                tr,
            };
        }
        let [p, yw, r] = self
            .angles
            .map(|a| f32::from(a) / 4096.0 * std::f32::consts::TAU);
        match super::camera_view_rotation(flags, p, yw, r) {
            Some(partial) => ActorGteBone {
                rot: partial.mul(&scale_matrix_columns(&node, [0x6000; 3])),
                tr,
            },
            None => {
                let base = if self.raw_out {
                    FieldGteView::field_base()
                } else {
                    FieldGteView::battle_base()
                };
                ActorGteBone {
                    rot: base.mul(&node),
                    tr: mvmva(&base, [0; 3], pos),
                }
            }
        }
    }

    /// The GTE state of one object of a node in the keyframe-mesh mode
    /// (`+0x5A == 6`): `FUN_8001B964` composes the camera and the node's
    /// rotation first, scales the product's columns by `+0x72`
    /// (`0x8001B9D0..0x8001BABC`), then poses each object on it
    /// (`FUN_8001BE80`, steps 3 and 4 of the module note). `pose` is the
    /// object's `(translation, angles)` entry.
    pub fn posed_node(
        &self,
        flags: u16,
        pos: [f32; 3],
        rot: [f32; 3],
        scale: u16,
        pose: ([i16; 3], [i16; 3]),
    ) -> ActorGteBone {
        let mut n = self.node(flags, pos, rot, 0x1000);
        if scale != 0x1000 {
            n.rot = scale_matrix_columns(&n.rot, [i32::from(scale); 3]);
        }
        pose_bone(&n.rot, n.tr, pose)
    }

    /// The corners of a node's mesh where its [`Self::node`] state puts them,
    /// in place. `positions` carry the render scale `scale` already (the hosts'
    /// meshes do); the matrix carries it on retail, so it comes back out and the
    /// corner is the authored halfword again. A corner that is not one (a
    /// shard, a clipped edge) keeps its fraction to the final floor. The points
    /// draw through the camera under [`Self::placed_model`].
    pub fn place_node(&self, node: &ActorGteBone, scale: u16, positions: &mut [[f32; 3]]) {
        self.place_node_eye(node, scale, positions);
        for p in positions {
            *p = self.world_of_eye(p.map(|c| c as i32));
        }
    }

    /// [`Self::place_node`] with each corner aimed at the middle of the
    /// screen pixel retail's `RTPS` writes for it: the whole `MAC1..3` of
    /// [`Self::place_node_eye`], divided as the GTE divides (`H / SZ` through
    /// [`super::gte_divide`], the product's arithmetic shift), and taken back
    /// to host space at that pixel's centre on the corner's own depth. A
    /// host's float camera then floors onto retail's `SX` / `SY` however its
    /// rows round, where the eye point itself, read back through them, can
    /// stand a unit off and cross a pixel edge. A corner whose divide
    /// overflows (`2 SZ <= H`) or past `SZ 0xFFFF` keeps its eye point.
    pub fn place_node_on_pixels(
        &self,
        node: &ActorGteBone,
        scale: u16,
        positions: &mut [[f32; 3]],
    ) {
        self.place_node_eye(node, scale, positions);
        let h = i32::from(self.gte.h);
        for p in positions {
            let e = p.map(|c| c as i32);
            if 2 * e[2] <= h || e[2] > 0xFFFF {
                *p = self.world_of_eye(e);
                continue;
            }
            let q = super::gte_divide(self.gte.h, e[2] as u16).0;
            let at = |c: i32| {
                let s = (i64::from(c.clamp(-0x8000, 0x7FFF)) * q) >> 16;
                (s as f64 + 0.5) * f64::from(e[2]) / f64::from(h)
            };
            *p = self.world_of_eye_f([at(e[0]), at(e[1]), f64::from(e[2])]);
        }
    }

    /// [`Self::place_node_on_pixels`] aimed inside the eye unit instead of at
    /// the pixel's middle: each of `X` and `Y` goes to the middle of the run
    /// of whole units the divide puts on the corner's pixel, and `Z` half a
    /// unit into its own. PSX mode's vertex stage floors the eye point it
    /// reads back, and near the eye a pixel spans little more than one unit
    /// (`SZ` near `H`), so a point at a pixel's middle can floor under the
    /// pixel's edge: Theeder's arm-9 ray fans stand about `330` units from
    /// the eye under `H = 256`, and on the pixel's middle they lose seven
    /// per cent of a frame's pixels. The run's middle floors back onto the
    /// corner's pixel at any depth, and onto the eye point itself where the
    /// run is one unit. A probe (`LEGAIA_DIAG_FX_PIXELS=..,mid`).
    pub fn place_node_on_units(&self, node: &ActorGteBone, scale: u16, positions: &mut [[f32; 3]]) {
        self.place_node_eye(node, scale, positions);
        let h = i32::from(self.gte.h);
        for p in positions {
            let e = p.map(|c| c as i32);
            if 2 * e[2] <= h || e[2] > 0xFFFF {
                *p = self.world_of_eye(e);
                continue;
            }
            let q = super::gte_divide(self.gte.h, e[2] as u16).0;
            let at = |c: i32| {
                if !(-0x8000..=0x7FFF).contains(&c) || q <= 0 {
                    return f64::from(c) + 0.5;
                }
                let s = (i64::from(c) * q) >> 16;
                // The whole units `lo..=hi` whose product floors onto `s`.
                let lo = (s << 16).div_euclid(q) + i64::from((s << 16).rem_euclid(q) != 0);
                let hi = (((s + 1) << 16) - 1).div_euclid(q);
                let (lo, hi) = (lo.max(-0x8000), hi.min(0x7FFF));
                (lo + hi) as f64 / 2.0 + 0.5
            };
            *p = self.world_of_eye_f([at(e[0]), at(e[1]), f64::from(e[2]) + 0.5]);
        }
    }

    /// [`Self::world_of_eye`] of an eye point between whole units.
    pub fn world_of_eye_f(&self, e: [f64; 3]) -> [f32; 3] {
        let e = e.map(|c| (c * f64::from(self.eye_scale)) as f32);
        let w = self.view_inv * glam::Vec4::new(e[0], e[1], e[2], 1.0);
        if self.raw_out {
            [w.x, -w.y, w.z]
        } else {
            [w.x, w.y, w.z]
        }
    }

    /// [`Self::place_node`] left in eye space: each corner the whole `MAC1..3`
    /// the node's `RTPS` holds, for a draw under [`eye_projection`], whose
    /// vertex stage then reads the registers back with no camera matrix
    /// between them and the GTE's divide.
    pub fn place_node_eye(&self, node: &ActorGteBone, scale: u16, positions: &mut [[f32; 3]]) {
        let k = match scale {
            0 => 0.0,
            s => 4096.0 / f64::from(s),
        };
        for p in positions {
            let v = p.map(|c| {
                let c = f64::from(c) * k;
                if (c - c.round()).abs() < 0.02 {
                    c.round()
                } else {
                    c
                }
            });
            *p = std::array::from_fn(|r| {
                let sum: f64 = (0..3)
                    .map(|c| f64::from(node.rot.m[r][c]) * v[c])
                    .sum::<f64>();
                ((f64::from(node.tr[r]) * 4096.0 + sum) / 4096.0).floor() as f32
            });
        }
    }

    /// The corners (TL / TR / BL / BR) of an effect-pool quad around `pos`
    /// (raw, Y down), `half` its half-extents in eye units, under
    /// [`Self::placed_model`] already: the projector `FUN_800195A8` runs `MVMVA`
    /// on the centre and adds the halves to the whole-unit result
    /// (`0x800195C8..0x8001961C`), so the quad's sides are exact and its centre
    /// floored.
    // PORT: FUN_800195A8 (the corner half, in the hosts' draw frame)
    pub fn billboard(&self, pos: [f32; 3], half: [f32; 2]) -> [[f32; 3]; 4] {
        let k = self.placed_model()[0];
        self.billboard_eye(pos, half)
            .map(|e| self.world_of_eye(e.map(|c| c as i32)).map(|v| v * k))
    }

    /// [`Self::billboard`]'s corners in eye space: the whole `MAC1..3` the
    /// projector hands `RTPS`, for a draw under [`eye_projection`]. It hands
    /// them over as halfwords (`lhu` / `sh`, `0x800195D0..0x8001961C`), so a
    /// centre past `32767` in `Z` comes back behind the eye: a sprite carried
    /// that far off leaves the picture, where a mesh there still draws.
    pub fn billboard_eye(&self, pos: [f32; 3], half: [f32; 2]) -> [[f32; 3]; 4] {
        let c = self.billboard_centre(pos);
        let [w, h] = half.map(|c| c as i16);
        [(-w, -h), (w, -h), (-w, h), (w, h)]
            .map(|(x, y)| [c[0].wrapping_add(x), c[1].wrapping_add(y), c[2]].map(f32::from))
    }

    /// The eye-space centre of an effect-pool quad at `pos`, in the halfwords
    /// its corners are built from ([`Self::billboard_eye`]).
    pub fn billboard_centre(&self, pos: [f32; 3]) -> [i16; 3] {
        actor_eye_translation(&self.gte, pos.map(|c| c.round() as i32 as i16)).map(|c| c as i16)
    }

    /// The model matrix a placed mesh draws under where the host's camera
    /// carries the base matrix's scale: the battle's points come back with it
    /// folded in, so it divides out; the field's do not.
    pub fn placed_model(&self) -> [f32; 16] {
        let k = if self.raw_out {
            1.0
        } else {
            4096.0 / f32::from(super::BATTLE_BASE_Q12)
        };
        glam::Mat4::from_scale(glam::Vec3::splat(k)).to_cols_array()
    }

    /// The clip matrix of an eye-space corner ([`Self::place_node_eye`],
    /// [`Self::billboard_eye`]) under `cam`, the host's camera over the
    /// points [`Self::placed_model`] places: `cam`'s projection alone, so a
    /// PSX-mode vertex stage reads each corner's eye-space registers back
    /// as the whole units the GTE holds and only the divide is left to it.
    ///
    /// `cam` is the host's projection over the camera this placement was
    /// built from (`psx_camera::psx_projection` times the view), so `cam`
    /// times the inverse of the placement's own `RT` / `TR` is that
    /// projection: its `x` and `y` scales, the `OFY` bias and the depth row.
    /// The view's rows are the GTE's q3.12 entries, which are not
    /// orthonormal (a row's length stands a few hundred-thousandths off
    /// one), so the scales are read through that inverse and not off the
    /// rows' lengths: a scale a hundred-thousandth short floors the stage's
    /// read of a row to `4095 / 4096`, a unit low from `Y = 4096 / 17` up.
    /// What the host's unfloored translation leaves in the last column is
    /// dropped, the eye point being whole already. `None` for a degenerate
    /// camera and for one that is not the placement's own.
    pub fn eye_projection(&self, cam: &[f32; 16]) -> Option<[f32; 16]> {
        let c = glam::DMat4::from_cols_array(&cam.map(f64::from));
        let s = f64::from(self.eye_scale);
        let out_flip = if self.raw_out { -1.0 } else { 1.0 };
        let m = c
            * glam::DMat4::from_cols_array(&self.placed_model().map(f64::from))
            * glam::DMat4::from_scale(glam::DVec3::new(1.0, out_flip, 1.0))
            * self.view_inv_exact()
            * glam::DMat4::from_scale(glam::DVec3::splat(s));
        let w = m.z_axis.w;
        if !(m.is_finite() && w.abs() > 1e-9 && m.x_axis.x != 0.0 && m.y_axis.y != 0.0) {
            return None;
        }
        // `cam` over another view than the placement's (the exact-angle
        // camera, a debug orbit) leaves a turn between the two in `m`: its
        // corners keep the camera's own read.
        let (px, py) = (m.x_axis.x.abs(), m.y_axis.y.abs());
        let turn = [
            m.x_axis.y / py,
            m.x_axis.w / w,
            m.y_axis.x / px,
            m.y_axis.w / w,
            m.z_axis.x / px,
        ];
        let slid = [m.w_axis.x / px, m.w_axis.y / py, m.w_axis.w / w];
        if turn.iter().any(|t| t.abs() > Self::EYE_PROJECTION_TURN)
            || slid.iter().any(|t| t.abs() > 1.01)
        {
            return None;
        }
        // `z = a w + b` over the eye point's own depth: the depth row's part
        // along the eye axis, and the camera's constant.
        let a = m.z_axis.z / w;
        let r3 = c.row(3);
        let b = c.row(2).w - a * r3.w;
        let p = [
            m.x_axis.x,
            0.0,
            0.0,
            0.0, //
            0.0,
            m.y_axis.y,
            0.0,
            0.0, //
            0.0,
            m.z_axis.y,
            a * w,
            w, //
            0.0,
            0.0,
            b,
            0.0,
        ];
        Some(p.map(|v| v as f32))
    }

    /// How far [`Self::eye_projection`]'s camera may stand turned from the
    /// placement's view, per unit: above an `f32` matrix's own error, under
    /// the step between a q3.12 entry and the angle's exact cosine.
    const EYE_PROJECTION_TURN: f64 = 4e-6;

    /// The inverse of the placement's view in `f64`: [`Self::view_inv`]
    /// before its `f32` rounding.
    fn view_inv_exact(&self) -> glam::DMat4 {
        self.view_exact.inverse()
    }

    /// Every corner of a mesh placed in raw world space, flat `[x, y, z]`:
    /// `base` the object-local corners (whole units), `object_ids` each
    /// corner's object - the play page's mesh layout.
    pub fn place_vertices(
        &self,
        bones: &[ActorGteBone],
        base: &[[f32; 3]],
        object_ids: &[u32],
    ) -> Vec<f32> {
        let mut out = Vec::with_capacity(base.len() * 3);
        for (i, p) in base.iter().enumerate() {
            let bone = object_ids.get(i).and_then(|&o| bones.get(o as usize));
            out.extend(self.world(bone, p.map(|c| c.round() as i16)));
        }
        out
    }
}

/// The model matrix (column-major) a battle backdrop's drawn slot 1 stands
/// under in PSX mode, for raw stage vertices: `FUN_8004629C` turns the composed
/// matrix by three `MVMVA`s (`0x800462E0` / `0x80046300` / `0x80046324`), whose
/// floors the product of a camera and a turn matrix does not have. The result
/// goes through the inverse of the host's own battle view
/// ([`legaia_engine_camera::projection::battle_vp`] under `pose`), so the two
/// multiplied are the GTE's matrix.
///
/// `copy` is the copy's diagonal (`SecondCopy::scale`, all ones for copy A),
/// exact under `MulMatrix`; `yaw` the angle the draw passes, negated already on
/// a mirrored copy (`subu a0,zero,a0` at `0x8001AFF4`).
// PORT: FUN_8004629C
pub fn backdrop_spun_model(
    pose: &legaia_engine_camera::projection::BattleCamPose,
    copy: [f32; 3],
    yaw: i16,
) -> [f32; 16] {
    use glam::{DMat3, DMat4, DVec3};
    let gte = FieldGteView::from_battle_pose(pose);
    let diag = GteMat3 {
        m: std::array::from_fn(|r| {
            std::array::from_fn(|c| if r == c { copy[r] as i16 * 4096 } else { 0 })
        }),
    };
    let turned = gte
        .rot
        .mul(&diag)
        .mul(&crate::battle_intro::euler_rot_psx((0, yaw, 0)));
    let eye = DMat4::from_mat3_translation(
        DMat3::from_cols_array_2d(&std::array::from_fn(|c| {
            std::array::from_fn(|r| f64::from(turned.m[r][c]) / 4096.0)
        })),
        DVec3::from_array(gte.tr.map(f64::from)),
    );
    let rad = |units: f32| units / 4096.0 * std::f32::consts::TAU;
    let view = legaia_engine_camera::psx_camera::camera_rotation(
        rad(pose.pitch),
        rad(pose.yaw),
        rad(pose.roll),
    );
    let scale = f64::from(super::BATTLE_BASE_Q12) / 4096.0;
    let view = DMat4::from_cols_array(&view.map(f64::from));
    // The host's own fold, the fraction it pulled back with it.
    let folded = legaia_engine_camera::psx_camera::gte_view_translation(
        rad(pose.pitch),
        rad(pose.yaw),
        rad(pose.roll),
        pose.tr,
        pose.focus.map(|f| f * scale as f32),
    );
    let view = match folded {
        Some(tr) => DMat4::from_translation(DVec3::from_array(tr.map(f64::from))) * view,
        None => {
            DMat4::from_translation(DVec3::from_array(pose.tr.map(f64::from)))
                * view
                * DMat4::from_translation(-DVec3::from_array(pose.focus.map(f64::from)) * scale)
        }
    };
    let flip = DMat4::from_cols_array(&legaia_engine_camera::psx_camera::WORLD_FLIP.map(f64::from));
    (flip * view.inverse() * eye).as_mat4().to_cols_array()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The turned backdrop is the plain turn to within the GTE's floors, and
    /// through the host's view it is the GTE's integer matrix.
    #[test]
    fn a_spun_backdrop_goes_back_to_the_turned_gte_matrix() {
        // The tests here only ever turn this on: on from the start, a
        // neighbour cannot change it between the model and the view.
        legaia_engine_camera::psx_camera::set_fixed_point(true);
        let pose = battle_pose();
        for (copy, yaw) in [
            ([1.0, 1.0, 1.0], 1494i16),
            ([-1.0, 1.0, 1.0], -1494),
            ([-1.0, 1.0, -1.0], 700),
        ] {
            let m = glam::Mat4::from_cols_array(&backdrop_spun_model(&pose, copy, yaw));
            let (s, c) = (f32::from(yaw) / 4096.0 * std::f32::consts::TAU).sin_cos();
            let v = [100.0f32, -40.0, 900.0];
            let raw = [c * v[0] + s * v[2], v[1], c * v[2] - s * v[0]];
            let got = m.transform_point3(glam::Vec3::from_array(v));
            let want = [
                4.0 * copy[0] * raw[0],
                -4.0 * copy[1] * raw[1],
                4.0 * copy[2] * raw[2],
            ];
            for k in 0..3 {
                assert!((got[k] - want[k]).abs() < 6.0, "{got:?} {want:?}");
            }
            let vp = legaia_engine_camera::projection::battle_vp(&pose, 4.0, 4.0 / 3.0);
            let mvp = glam::Mat4::from_cols_array(&vp) * m;
            // The eye-depth row in q12 is whole, as the vertex stage reads it.
            for k in 0..3 {
                let q = mvp.row(3)[k] * 4096.0;
                assert!((q - q.round()).abs() < 0.05, "{q}");
            }
        }
    }

    fn view() -> FieldGteView {
        // `town0e_epilogue_mei_closeup`'s camera matrix and translation as
        // the state's scratchpad holds them (`0x1F8003C8`).
        FieldGteView {
            rot: GteMat3 {
                m: [[24084, 0, 4866], [1170, 23856, -5784], [-4728, 5898, 23376]],
            },
            tr: [-38143, 16523, -59715],
            h: 612,
            ofx: 160,
            ofy: 114,
        }
    }

    /// Flat 9's eye-space translation in the same state reads `(-146, 408,
    /// 2213)` at `+0x2C`; the exact product is `(-145.28, 408.88, 2213.44)`.
    #[test]
    fn the_actor_translation_truncates_as_the_walk_stores_it() {
        assert_eq!(
            actor_eye_translation(&view(), [4096, -128, 11712]),
            [-146, 408, 2213]
        );
    }

    /// An unposed bone at the origin stands on the actor's translation, and
    /// a bone's translation truncates below the exact product.
    #[test]
    fn a_bone_translation_runs_through_the_actor_matrix() {
        let v = view();
        let bones = field_actor_bones(
            &v,
            [4096, -128, 11712],
            [0, 3584, 0],
            0x1000,
            &[([0, 0, 0], [0, 0, 0]), ([3, -50, 1], [0, 0, 0])],
        );
        assert_eq!(bones[0].tr, [-146, 408, 2213]);
        let rot = v.rot.mul(&crate::battle_intro::euler_rot_psx((0, 3584, 0)));
        assert_eq!(bones[0].rot, rot);
        let exact: Vec<f64> = (0..3)
            .map(|r| {
                f64::from(bones[0].tr[r])
                    + (f64::from(rot.m[r][0]) * 3.0
                        + f64::from(rot.m[r][1]) * -50.0
                        + f64::from(rot.m[r][2]))
                        / 4096.0
            })
            .collect();
        for (got, want) in bones[1].tr.iter().zip(&exact) {
            assert_eq!(*got, want.floor() as i32);
        }
    }

    /// `ScaleMatrix` scales columns, not rows.
    #[test]
    fn scale_matrix_scales_each_column() {
        let m = GteMat3 {
            m: [[4096, 2048, -4096], [0, 4096, 0], [100, 0, 4096]],
        };
        let s = scale_matrix_columns(&m, [0x2000, 0x1000, 0x800]);
        assert_eq!(s.m, [[8192, 2048, -2048], [0, 4096, 0], [200, 0, 2048]]);
    }

    fn battle_pose() -> legaia_engine_camera::projection::BattleCamPose {
        legaia_engine_camera::projection::BattleCamPose {
            pitch: 128.0,
            yaw: 3205.0,
            tr: [0.0, 972.0, 2867.0],
            focus: [59.0, 0.0, -641.0],
            roll: 0.0,
        }
    }

    /// The vertex stage floors the frame's translation a 64th of a unit up, so
    /// the host pulls a fold standing just under a unit back
    /// (`gte_view_translation`). The spun slot goes back through that same
    /// fold: undone through the plain one, it stood the pull-back short of the
    /// GTE's whole translation, and the floor took the unit below. The first
    /// pose is `battle_rikuroa2_pump_bat_strike`'s, where the mist's corner at
    /// column `286` drew at `285`.
    #[test]
    fn a_spun_backdrops_translation_floors_to_the_gtes() {
        // Process-wide, and within every other test's tolerance.
        legaia_engine_camera::psx_camera::set_fixed_point(true);
        for k in 0..400i16 {
            let pose = legaia_engine_camera::projection::BattleCamPose {
                pitch: 128.0,
                yaw: f32::from(1521 + k * 7),
                tr: [0.0, 1024.0, 4915.0],
                focus: [103.0, 0.0, f32::from(275 - k)],
                roll: 0.0,
            };
            let vp = legaia_engine_camera::projection::battle_vp(&pose, 4.0, 4.0 / 3.0);
            let want = FieldGteView::from_battle_pose(&pose).tr;
            for (copy, yaw) in [([1.0; 3], k), ([-1.0, 1.0, 1.0], -k)] {
                let m = glam::Mat4::from_cols_array(&vp)
                    * glam::Mat4::from_cols_array(&backdrop_spun_model(&pose, copy, yaw));
                // The eye rows as `gte_eye_point` takes them back.
                let s = 1.0 / legaia_engine_camera::projection::GTE_H;
                let w = m.row(3)[3];
                let got = [
                    m.row(0)[3] * 160.0 * s,
                    (w * 0.05 - m.row(1)[3]) * 120.0 * s,
                    w,
                ];
                for r in 0..3 {
                    let floored = (got[r] + 0.015625).floor();
                    assert_eq!(floored as i32, want[r], "pose {k} row {r}: {got:?}");
                }
            }
        }
    }

    /// A node on the camera's focus: its own `MVMVA` takes back what the
    /// camera's took off, floored on both sides, so it stands a unit short of
    /// the eye translation wherever the product has a fraction.
    #[test]
    fn a_node_on_the_focus_floors_twice() {
        let pose = battle_pose();
        let place = ActorGtePlace::battle(&pose);
        let n = place.node(0, pose.focus, [0.0; 3], 0x1000);
        let rot = FieldGteView::from_battle_pose(&pose).rot;
        assert_eq!(n.rot, rot);
        for r in 0..3 {
            let sum = i64::from(rot.m[r][0]) * 59 + i64::from(rot.m[r][2]) * -641;
            let short = i32::from(sum & 0xFFF != 0);
            assert_eq!(n.tr[r], pose.tr[r] as i32 - short, "row {r}");
        }
        assert_eq!(n.tr[0], -1);
    }

    /// `0x400` locks a node to the camera: the base matrix alone, for its
    /// turn and its place.
    #[test]
    fn a_locked_node_takes_the_base_matrix() {
        let place = ActorGtePlace::battle(&battle_pose());
        let n = place.node(0x400, [3.0, -5.0, 100.0], [0.0; 3], 0x800);
        assert_eq!(n.tr, [12, -20, 400]);
        assert_eq!(n.rot.m, [[0x2000, 0, 0], [0, 0x2000, 0], [0, 0, 0x2000]]);
    }

    /// An object on its rest pose is the node itself, and a moved one's
    /// translation goes through the scaled matrix in whole units.
    #[test]
    fn a_posed_object_is_composed_on_the_node() {
        let place = ActorGtePlace::battle(&battle_pose());
        let (pos, rot) = ([200.0, -40.0, -300.0], [0.0, 1.1, 0.0]);
        let plain = place.node(0, pos, rot, 0x1000);
        let rest = place.posed_node(0, pos, rot, 0x1000, ([0; 3], [0; 3]));
        assert_eq!(rest.tr, plain.tr);
        assert_eq!(rest.rot.m, plain.rot.m);
        let t = [64i16, -32, 16];
        let moved = place.posed_node(0, pos, rot, 0x800, (t, [0; 3]));
        for r in 0..3 {
            let want: i64 = (0..3)
                .map(|c| i64::from(plain.rot.m[r][c]) * i64::from(t[c]) / 2)
                .sum::<i64>()
                >> 12;
            let got = i64::from(moved.tr[r] - plain.tr[r]);
            assert!((got - want).abs() <= 1, "row {r}: {got} against {want}");
        }
    }

    /// Placed corners go back through the camera onto the GTE's own eye
    /// points, the render scale taken out of the mesh and into the matrix.
    #[test]
    fn placed_corners_come_back_on_whole_eye_units() {
        let pose = battle_pose();
        let place = ActorGtePlace::battle(&pose);
        let scale = 0x1555u16;
        let n = place.node(0, [200.0, -40.0, -300.0], [0.3, 1.1, 0.0], scale);
        let verts = [[37i16, -120, 5], [-64, 0, 64], [0, 0, 0]];
        let k = f32::from(scale) / 4096.0;
        let mut p = verts.map(|v| v.map(|c| f32::from(c) * k));
        place.place_node(&n, scale, &mut p);
        let view = FieldGteView::from_battle_pose(&pose);
        for (p, v) in p.iter().zip(verts) {
            // The battle frame is Y up, with the base scale folded in.
            let raw = [p[0] / 4.0, -p[1] / 4.0, p[2] / 4.0].map(f64::from);
            for r in 0..3 {
                let e: f64 = (0..3)
                    .map(|c| f64::from(view.rot.m[r][c]) * raw[c])
                    .sum::<f64>()
                    / 4096.0
                    + f64::from(view.tr[r]);
                assert!((e - f64::from(n.eye_point(v)[r])).abs() < 0.01, "{e}");
            }
        }
    }

    /// A corner on the pixels keeps its depth and stands at the middle of
    /// the pixel the GTE's divide writes: half a pixel past `IR * (H / SZ)`
    /// on each axis, so a camera that floors it lands on retail's `SX`.
    #[test]
    fn a_corner_on_the_pixels_stands_mid_pixel_on_its_depth() {
        let pose = battle_pose();
        let place = ActorGtePlace::battle(&pose);
        let n = place.node(0, [200.0, -40.0, -300.0], [0.3, 1.1, 0.0], 0x1000);
        let verts = [[37i16, -120, 5], [-64, 0, 64], [300, 200, -100]];
        let mut p = verts.map(|v| v.map(f32::from));
        place.place_node_on_pixels(&n, 0x1000, &mut p);
        let view = FieldGteView::from_battle_pose(&pose);
        let h = i32::from(view.h);
        for (p, v) in p.iter().zip(verts) {
            let e = n.eye_point(v);
            let raw = [p[0] / 4.0, -p[1] / 4.0, p[2] / 4.0].map(f64::from);
            let got: [f64; 3] = std::array::from_fn(|r| {
                (0..3)
                    .map(|c| f64::from(view.rot.m[r][c]) * raw[c])
                    .sum::<f64>()
                    / 4096.0
                    + f64::from(view.tr[r])
            });
            assert!(
                (got[2] - f64::from(e[2])).abs() < 0.01,
                "depth {got:?} {e:?}"
            );
            let q = crate::gte::gte_divide(view.h, e[2] as u16).0;
            for a in 0..2 {
                let s = (i64::from(e[a]) * q) >> 16;
                let px = got[a] * f64::from(h) / got[2];
                assert!(
                    (px - (s as f64 + 0.5)).abs() < 0.01,
                    "axis {a}: {px} vs {s}"
                );
            }
        }
    }

    /// A corner on its unit floors back onto the GTE's own corner: the
    /// depth is the eye point's, and each of `X` and `Y` floors onto a whole
    /// unit the divide puts on the corner's pixel, with slack either way.
    /// A node near the eye, where a unit is wider than a pixel, comes back on
    /// the eye point itself.
    #[test]
    fn a_corner_on_its_unit_floors_back_onto_the_gte_pixel() {
        let pose = battle_pose();
        let place = ActorGtePlace::battle(&pose);
        let view = FieldGteView::from_battle_pose(&pose);
        let h = i32::from(view.h);
        let verts = [[37i16, -120, 5], [-64, 0, 64], [300, 200, -100]];
        let mut near = 0;
        // A grid over the stage: some nodes stand far off, some nearer the
        // eye than the projection distance.
        let grid = (-12..=12).flat_map(|x| (-12..=12).map(move |z| (x, z)));
        for pos in grid.map(|(x, z)| [x as f32 * 250.0, -40.0, z as f32 * 250.0]) {
            let n = place.node(0, pos, [0.3, 1.1, 0.0], 0x1000);
            let mut p = verts.map(|v| v.map(f32::from));
            place.place_node_on_units(&n, 0x1000, &mut p);
            for (p, v) in p.iter().zip(verts) {
                let e = n.eye_point(v);
                if 2 * e[2] <= h || e[2] > 0xFFFF {
                    continue;
                }
                let raw = [p[0] / 4.0, -p[1] / 4.0, p[2] / 4.0].map(f64::from);
                let got: [f64; 3] = std::array::from_fn(|r| {
                    (0..3)
                        .map(|c| f64::from(view.rot.m[r][c]) * raw[c])
                        .sum::<f64>()
                        / 4096.0
                        + f64::from(view.tr[r])
                });
                assert_eq!(got[2].floor() as i32, e[2], "depth {got:?} {e:?}");
                let q = crate::gte::gte_divide(view.h, e[2] as u16).0;
                for a in 0..2 {
                    // Four tenths of a unit either way still floors onto the pixel.
                    let s = (i64::from(e[a]) * q) >> 16;
                    for slack in [-0.4, 0.4] {
                        let c = (got[a] + slack).floor() as i64;
                        assert_eq!((c * q) >> 16, s, "axis {a}: {got:?}");
                    }
                    let c = got[a].floor() as i64;
                    if e[2] < h {
                        // One unit a pixel or more: the run is the unit.
                        assert_eq!(c, i64::from(e[a]), "axis {a} near the eye");
                        near += 1;
                    }
                }
            }
        }
        assert!(
            near > 0,
            "no corner stood nearer than the projection distance"
        );
    }

    /// A centre past the halfword's reach lands behind the eye.
    #[test]
    fn a_billboard_past_the_halfword_stands_behind_the_eye() {
        let pose = legaia_engine_camera::projection::BattleCamPose {
            tr: [0.0, 0.0, 30000.0],
            ..battle_pose()
        };
        let place = ActorGtePlace::battle(&pose);
        let at = [-4000.0f32, 4000.0]
            .into_iter()
            .map(|z| [0.0, 0.0, z])
            .find(|&p| place.eye_translation(p)[2] > 32767)
            .expect("one side of the stage stands past the halfword");
        assert!(place.billboard_centre(at)[2] < 0);
        assert!(
            place
                .billboard_eye(at, [64.0, 64.0])
                .iter()
                .all(|c| c[2] < 0.0)
        );
    }

    /// An effect quad's sides are its half-extents exactly, about a floored
    /// centre.
    #[test]
    fn a_billboard_adds_its_halves_to_the_floored_centre() {
        let pose = battle_pose();
        let place = ActorGtePlace::battle(&pose);
        let q = place.billboard([10.0, -50.0, -600.0], [640.0, 320.0]);
        let view = FieldGteView::from_battle_pose(&pose);
        let c = actor_eye_translation(&view, [10, -50, -600]);
        let eye = |p: [f32; 3], r: usize| -> f64 {
            let raw = [p[0], -p[1], p[2]].map(f64::from);
            (0..3)
                .map(|c| f64::from(view.rot.m[r][c]) * raw[c])
                .sum::<f64>()
                / 4096.0
                + f64::from(view.tr[r])
        };
        for (p, (x, y)) in q
            .iter()
            .zip([(-640, -320), (640, -320), (-640, 320), (640, 320)])
        {
            for (r, want) in [c[0] + x, c[1] + y, c[2]].into_iter().enumerate() {
                assert!((eye(*p, r) - f64::from(want)).abs() < 0.01);
            }
        }
    }
}
