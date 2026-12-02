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
    let actor = crate::battle_intro::euler_rot_psx((angles[0], angles[1], angles[2]));
    let mut rot = view.rot.mul(&actor);
    if scale != 0x1000 {
        rot = scale_matrix_columns(&rot, [i32::from(scale); 3]);
    }
    let tr = actor_eye_translation(view, pos);
    bones
        .iter()
        .map(|&(t, r)| {
            let angle = |a: i16| (a as u16) & 0xFFF;
            ActorGteBone {
                rot: rot
                    .mul(&GteMat3::rot_z_psx(angle(r[2])))
                    .mul(&GteMat3::rot_y_psx(angle(r[1])))
                    .mul(&GteMat3::rot_x_psx(angle(r[0]))),
                tr: mvmva(&rot, tr, t),
            }
        })
        .collect()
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
