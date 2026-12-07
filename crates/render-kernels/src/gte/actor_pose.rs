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
    let tr = actor_eye_translation(view, pos);
    out.clear();
    out.extend(bones.iter().map(|&(t, r)| {
        let angle = |a: i16| (a as u16) & 0xFFF;
        ActorGteBone {
            rot: rot
                .mul(&GteMat3::rot_z_psx(angle(r[2])))
                .mul(&GteMat3::rot_y_psx(angle(r[1])))
                .mul(&GteMat3::rot_x_psx(angle(r[0]))),
            tr: mvmva(&rot, tr, t),
        }
    }));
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
    /// Host eye units per GTE eye unit: the field's `1x` view under the
    /// `6x` base matrix, the battle's eye as it stands.
    eye_scale: f32,
    /// The field hands back raw Y-down world points (its camera carries the
    /// world flip), the battle the Y-up render frame its bodies' models
    /// flip into.
    raw_out: bool,
}

impl ActorGtePlace {
    /// The placement through the frame's camera `view`.
    pub fn new(view: &legaia_engine_camera::psx_camera::FieldCameraView) -> Self {
        Self::through(
            FieldGteView::from_field_view(view, legaia_engine_camera::projection::GTE_OFY as i32),
            4096.0 / f32::from(super::FIELD_BASE_Q12),
            true,
        )
    }

    /// The placement through a battle frame's camera `pose`
    /// ([`FieldGteView::from_battle_pose`], the `4x` base matrix
    /// `FUN_80048A08` composes under): the points come back in the battle's
    /// Y-up render frame with the world scale folded in, so a body placed
    /// this way draws through the battle camera without the scale the
    /// other actor draws compose on.
    pub fn battle(pose: &legaia_engine_camera::projection::BattleCamPose) -> Self {
        Self::through(FieldGteView::from_battle_pose(pose), 1.0, false)
    }

    /// The placement through `gte`, whose eye units are `1 / eye_scale` of
    /// the host's. The points come back through the inverse of the GTE's own
    /// `RT` / `TR`, not of the exact camera: PSX mode's vertex stage floors
    /// the camera's translation as `MVMVA` does, and a point taken back
    /// through the exact one would lose its last unit there.
    fn through(gte: FieldGteView, eye_scale: f32, raw_out: bool) -> Self {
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
            eye_scale,
            raw_out,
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

    /// Where vertex `v` of an object with GTE state `bone` stands in raw world
    /// space; an object past the clip's bones stands at the origin, as the
    /// count-equality contract leaves no such object drawn.
    pub fn world(&self, bone: Option<&ActorGteBone>, v: [i16; 3]) -> [f32; 3] {
        let Some(b) = bone else {
            return [0.0; 3];
        };
        let e = b.eye_point(v).map(|c| c as f32 * self.eye_scale);
        let w = self.view_inv * glam::Vec4::new(e[0], e[1], e[2], 1.0);
        if self.raw_out {
            [w.x, -w.y, w.z]
        } else {
            [w.x, w.y, w.z]
        }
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
