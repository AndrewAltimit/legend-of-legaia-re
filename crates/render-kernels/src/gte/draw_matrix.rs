//! The `RT` / `TR` pair retail loads ahead of one drawn object, recovered in
//! integers from the host's `f32` clip matrix.
//!
//! PSX mode's vertex stage reads an object's GTE registers back out of the
//! draw's model-view-projection. Retail floors three times on the way there:
//! `MulMatrix` (`FUN_8005B3A8`) floors every entry of the camera matrix times
//! the object's rotation to q3.12, and `MVMVA` floors the camera translation
//! and the object's eye-space position to whole units ([`super::field_view`],
//! [`super::actor_pose`]). An `f32` cannot hold the exact value those floors
//! read: a translation in the thousands with twelve fractional bits needs
//! about thirty. Floored from the `f32` with a margin for its error, a value
//! just under a whole unit comes out one unit high, and the whole object
//! stands up to half a pixel right or down of retail's.
//!
//! So the floors run here, on the CPU: the object's own placement comes back
//! out of the clip matrix as the whole units and q3.12 entries it was built
//! from, and the product with the frame's camera words is the GTE's. The
//! matrix handed on to the shader holds whole registers, which an `f32` keeps.
//!
//! REF: FUN_800172C0, FUN_8001ADA4, FUN_8005B3A8, FUN_801F7088, FUN_801F69D8

use super::{FieldGteView, GteMat3, mvmva};
use glam::{DMat3, DVec3, Mat4};

/// How far from a whole unit (or a whole 4096th) a recovered placement may
/// read and still be one: above the clip matrix's `f32` error, below any
/// placement between two units.
const WHOLE_SLACK: f64 = 0.06;

/// Which walk places a draw, and so where its translation floors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GtePlacement {
    /// A field actor (`FUN_8001ADA4`): its world position runs through the
    /// camera's own `TR`, floored once already.
    Actor,
    /// A decoration cell (`FUN_801F7088` on the field, `FUN_801F69D8` on the
    /// overworld): the sweep takes the focus off the position on the CPU and
    /// runs it under the eye words (`cop2 0x480012` at `0x801F76F8` /
    /// `0x801F7058`), so the translation floors once.
    Cell,
}

/// The frame's camera words and the scale between the host's clip `w` and
/// the GTE's `SZ`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GteDrawCamera {
    /// `RT` / `TR` as `FUN_800172C0` leaves them loaded.
    pub view: FieldGteView,
    /// The eye words `0x800840B8`, the `TR` of a ground emitter.
    pub eye: [i32; 3],
    /// The focus point (raw, Y down), which a ground emitter takes off each
    /// corner on the CPU.
    pub focus: [i32; 3],
    /// GTE units per unit of the clip matrix's `w` (`gte_saturation`).
    pub sz_per_w: f32,
}

impl GteDrawCamera {
    /// The words of a resolved field view ([`FieldGteView::from_field_view`]).
    pub fn from_field_view(
        view: &legaia_engine_camera::psx_camera::FieldCameraView,
        sz_per_w: f32,
    ) -> Self {
        let scale = f32::from(super::FIELD_BASE_Q12) / 4096.0;
        Self {
            view: FieldGteView::from_field_view(
                view,
                legaia_engine_camera::projection::GTE_OFY as i32,
            ),
            eye: view.tr_eye.map(|c| (c * scale).round() as i32),
            focus: view.focus.map(|c| c.round() as i32),
            sz_per_w,
        }
    }

    /// The eye-space point of a world corner a ground emitter hands the GTE
    /// relative to the focus, under the eye words.
    pub fn ground_eye_point(&self, v: [i16; 3]) -> [i32; 3] {
        let rel = std::array::from_fn(|r| (i32::from(v[r]) - self.focus[r]) as i16);
        mvmva(&self.view.rot, self.eye, rel)
    }

    /// The object's `RT` (q3.12) and `TR`, for a draw whose clip matrix `mvp`
    /// is this camera over a placement of whole units and q3.12 entries.
    /// So is one the skip arm turned to the camera, whose eye rotation is whole.
    /// `None` for any other draw (a scaled or between-units placement, another
    /// camera): it keeps the host's matrix.
    pub fn draw_registers(
        &self,
        mvp: &Mat4,
        placement: GtePlacement,
    ) -> Option<(GteMat3, [i32; 3])> {
        let rows = self.eye_rows(mvp)?;
        let cam = self.view.rot.m;
        let cam3 = DMat3::from_cols_array_2d(&std::array::from_fn(|c| {
            std::array::from_fn(|r| f64::from(cam[r][c]) / 4096.0)
        }));
        let inv = cam3.inverse();
        if !inv.is_finite() {
            return None;
        }
        let col = |c: usize| DVec3::new(rows[0][c], rows[1][c], rows[2][c]);
        let entries = |of: &dyn Fn(usize) -> DVec3| -> Option<GteMat3> {
            let mut rot = GteMat3 { m: [[0; 3]; 3] };
            for c in 0..3 {
                let v = of(c) * 4096.0;
                for r in 0..3 {
                    rot.m[r][c] = i16::try_from(whole(v[r])?).ok()?;
                }
            }
            Some(rot)
        };
        // A camera-facing object (`+0x52 & 0x780`, a cell's `+0x12 & 0x380`)
        // has no rotation of whole entries under this camera: its `RT` is the
        // skip arm's own product, and stands in the eye rows whole. Its point
        // goes through the camera like any other's.
        let own = entries(&|c| inv * col(c));
        let facing = match own {
            Some(_) => None,
            None => Some(entries(&|c| col(c))?),
        };
        let at = inv * (col(3) - DVec3::from_array(self.eye.map(f64::from)))
            + DVec3::from_array(self.focus.map(f64::from));
        let mut pos = [0i16; 3];
        for (r, p) in pos.iter_mut().enumerate() {
            *p = i16::try_from(whole(at[r])?).ok()?;
        }
        let tr = self.placed_translation(pos, placement);
        let rt = match (own, facing) {
            (Some(rot), _) => self.placed_rotation(&rot, placement),
            (None, rt) => rt?,
        };
        Some((rt, tr))
    }

    /// The `RT` of an object whose own rotation is `rot`.
    fn placed_rotation(&self, rot: &GteMat3, placement: GtePlacement) -> GteMat3 {
        match placement {
            GtePlacement::Actor => self.view.rot.mul(rot),
            GtePlacement::Cell => cell_rotation(&self.view.rot, rot),
        }
    }

    /// The `TR` of an object standing at world position `pos` (raw, Y down).
    fn placed_translation(&self, pos: [i16; 3], placement: GtePlacement) -> [i32; 3] {
        match placement {
            GtePlacement::Actor => mvmva(&self.view.rot, self.view.tr, pos),
            GtePlacement::Cell => self.ground_eye_point(pos),
        }
    }

    /// `RT` and `TR` of a record at the whole-unit place `pos` with the q3.12
    /// rotation `rot`, for a host that holds the record rather than a clip
    /// matrix ([`Self::draw_registers`]).
    pub fn placed_registers(
        &self,
        rot: &GteMat3,
        pos: [i16; 3],
        placement: GtePlacement,
    ) -> (GteMat3, [i32; 3]) {
        (
            self.placed_rotation(rot, placement),
            self.placed_translation(pos, placement),
        )
    }

    /// `mvp` with its `x`, `y` and `w` rows rebuilt from
    /// [`Self::draw_registers`], and its depth row moved with `w`.
    pub fn whole_register_matrix(&self, mvp: &Mat4, placement: GtePlacement) -> Option<Mat4> {
        let (rt, tr) = self.draw_registers(mvp, placement)?;
        let (h, k) = (f64::from(self.view.h), f64::from(self.sz_per_w));
        let bias = f64::from(legaia_engine_camera::projection::GTE_OFY_NDC_BIAS);
        let m = mvp.to_cols_array_2d().map(|c| c.map(f64::from));
        let w3 = DVec3::new(m[0][3], m[1][3], m[2][3]);
        let z3 = DVec3::new(m[0][2], m[1][2], m[2][2]);
        let a = z3.dot(w3) / w3.length_squared();
        let mut out = [[0.0f32; 4]; 4];
        for (c, o) in out.iter_mut().enumerate() {
            let e: [f64; 3] = std::array::from_fn(|r| {
                if c < 3 {
                    f64::from(rt.m[r][c]) / 4096.0
                } else {
                    f64::from(tr[r])
                }
            });
            let w = e[2] / k;
            *o = [
                (e[0] * h / (160.0 * k)) as f32,
                (w * bias - e[1] * h / (120.0 * k)) as f32,
                (m[c][2] + a * (w - m[c][3])) as f32,
                w as f32,
            ];
        }
        Some(Mat4::from_cols_array_2d(&out))
    }

    /// The eye-space rows of `mvp` in GTE units: the projection taken off.
    fn eye_rows(&self, mvp: &Mat4) -> Option<[[f64; 4]; 3]> {
        let (h, k) = (f64::from(self.view.h), f64::from(self.sz_per_w));
        if h <= 0.0 || k <= 0.0 {
            return None;
        }
        let bias = f64::from(legaia_engine_camera::projection::GTE_OFY_NDC_BIAS);
        let m = mvp.to_cols_array_2d().map(|c| c.map(f64::from));
        Some([
            std::array::from_fn(|c| m[c][0] * 160.0 * k / h),
            std::array::from_fn(|c| (m[c][3] * bias - m[c][1]) * 120.0 * k / h),
            std::array::from_fn(|c| m[c][3] * k),
        ])
    }
}

/// The `RT` of a decoration cell whose own rotation is `rot`.
///
/// The cell walk never builds the cell's Euler matrix: it turns the loaded
/// camera matrix about `X`, then `Y`, then `Z` (`jal 0x800461A4`, `0x8004629C`,
/// `0x8004638C` at `0x801F77AC..0x801F77DC`), each turn a product floored to
/// q3.12. A cell on one axis reads the same either way. A tilted one can come
/// out some units of an entry apart, which moves a corner by a pixel: the
/// rock at `(224, 1728, 160)` in `tunnela_room_99_22` has every corner of its
/// packets on this product and one off it on the single one.
///
/// REF: FUN_801F7088, FUN_801F69D8, FUN_800461A4, FUN_8004629C, FUN_8004638C
fn cell_rotation(cam: &GteMat3, rot: &GteMat3) -> GteMat3 {
    // About one axis the matrix keeps that axis' diagonal entry whole.
    if (0..3).any(|k| rot.m[k][k] == 0x1000) {
        return cam.mul(rot);
    }
    match euler_angles(rot) {
        Some([x, y, z]) => cam
            .mul(&GteMat3::rot_x_psx(x))
            .mul(&GteMat3::rot_y_psx(y))
            .mul(&GteMat3::rot_z_psx(z)),
        None => cam.mul(rot),
    }
}

/// The three 12-bit angles whose `FUN_80026988` matrix is `rot`, entry for
/// entry: the closed form, then the angles about it, nearest first.
///
/// The matrix does not name one trio. `(x, y, z)` and
/// `(x + 0x800, 0x800 - y, z + 0x800)` build the same entries, and the one
/// that tilts less about `X` and `Z` is taken: a prop is turned about `Y` and
/// leaned. At a quarter turn of `Y` the other two angles only show as their
/// sum, and the answer is `None`, as for a matrix that routine does not build.
fn euler_angles(rot: &GteMat3) -> Option<[u16; 3]> {
    use legaia_engine_camera::psx_camera::euler_q12;
    let m = rot.m.map(|r| r.map(f64::from));
    let want = rot.m.map(|r| r.map(i32::from));
    let unit = |a: f64| (a * 4096.0 / std::f64::consts::TAU).round() as i32;
    let mut sides = [1.0, -1.0].map(|side: f64| {
        [
            unit((-side * m[1][2]).atan2(side * m[2][2])),
            unit(m[0][2].atan2(side * m[0][0].hypot(m[0][1]))),
            unit((-side * m[0][1]).atan2(side * m[0][0])),
        ]
    });
    sides.sort_by_key(|a| a[0].abs() + a[2].abs());
    let near = [0, 1, -1, 2, -2];
    for [x, y, z] in sides {
        for dy in near {
            for dx in near {
                for dz in near {
                    let a = [x + dx, y + dy, z + dz];
                    if euler_q12(a) == want {
                        return Some(a.map(|v| (v & 0xFFF) as u16));
                    }
                }
            }
        }
    }
    None
}

/// The PSX vertex stage's float eye read (`gte_eye_point` off whole
/// registers), in `f32` as the shader runs it: rows scaled by the stage's
/// `160` / `120` over `H`, entries floored to q3.12 a sixteenth past them.
/// A reference for tests and diagnostics; no draw path reads it.
pub fn stage_eye_read(mvp: &Mat4, h: f32, sz_per_w: f32, v: [f32; 3]) -> [i32; 3] {
    use glam::{Vec3, Vec4};
    let m = mvp.to_cols_array_2d();
    let row = |r: usize| Vec4::new(m[0][r], m[1][r], m[2][r], m[3][r]);
    let s = sz_per_w / h;
    let rw = row(3);
    let rows = [
        row(0) * (160.0 * s),
        (rw * 0.05 - row(1)) * (120.0 * s),
        rw * sz_per_w,
    ];
    let v = Vec3::from(v);
    rows.map(|r| {
        let q = (r.truncate() * 4096.0 + Vec3::splat(0.0625)).floor() / 4096.0;
        ((q.dot(v) + 0.015625).floor() + (r.w + 0.015625).floor()) as i32
    })
}

/// [`stage_eye_read`]'s rows themselves: the q3.12 entries and whole
/// translation the stage floors out of `mvp`.
pub fn stage_rows(mvp: &Mat4, h: f32, sz_per_w: f32) -> ([[i32; 3]; 3], [i32; 3]) {
    use glam::Vec4;
    let m = mvp.to_cols_array_2d();
    let row = |r: usize| Vec4::new(m[0][r], m[1][r], m[2][r], m[3][r]);
    let s = sz_per_w / h;
    let rw = row(3);
    let rows = [
        row(0) * (160.0 * s),
        (rw * 0.05 - row(1)) * (120.0 * s),
        rw * sz_per_w,
    ];
    (
        rows.map(|r| [r.x, r.y, r.z].map(|e| (e * 4096.0 + 0.0625).floor() as i32)),
        rows.map(|r| (r.w + 0.015625).floor() as i32),
    )
}

fn whole(v: f64) -> Option<i64> {
    let r = v.round();
    ((v - r).abs() <= WHOLE_SLACK).then_some(r as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_camera::psx_camera::FieldCameraView;

    /// A leaning prop's own angles come back out of its matrix at any yaw off
    /// the quarter turns, `cos Y` of either sign.
    #[test]
    fn a_leaning_cells_angles_come_back_out_of_its_matrix() {
        use legaia_engine_camera::psx_camera::euler_q12;
        for x in (-900i32..=900).step_by(150) {
            for y in (0i32..4096).step_by(96) {
                if (y % 2048 - 1024).abs() < 128 {
                    continue;
                }
                for z in (-870i32..=870).step_by(145) {
                    let rot = GteMat3 {
                        m: euler_q12([x, y, z]).map(|r| r.map(|e| e as i16)),
                    };
                    let want = [x, y, z].map(|v| (v & 0xFFF) as u16);
                    assert_eq!(euler_angles(&rot), Some(want));
                }
            }
        }
    }

    /// `tunnela_room_99_22`'s tilted rock, off retail's own packets: turned
    /// one axis at a time its corner `(-81, -287, -89)` stands on row `157`,
    /// as in the packet, and on `156` under the single product.
    #[test]
    fn a_tilted_cell_turns_the_camera_one_axis_at_a_time() {
        use legaia_engine_camera::psx_camera::euler_q12;
        let of = |a: [i32; 3]| GteMat3 {
            m: euler_q12(a).map(|r| r.map(|e| e as i16)),
        };
        let cam = FieldGteView::field_base().mul(&of([540, 110, 0]));
        let rock = of([224, 1728, 160]);
        let tr = mvmva(&cam, [-138, -457, 17732], [280, 304, -256]);
        let row = |rot: GteMat3| {
            FieldGteView {
                rot,
                tr,
                h: 768,
                ofx: 160,
                ofy: 114,
            }
            .rtps([-81, -287, -89])
            .sxy
        };
        assert_eq!(row(cell_rotation(&cam, &rock)), (208, 157));
        assert_eq!(row(cam.mul(&rock)), (208, 156));
    }

    fn view() -> FieldCameraView {
        let a = |v: f32| v * std::f32::consts::TAU / 4096.0;
        FieldCameraView {
            pitch: a(450.0),
            yaw: a(92.0),
            roll: 0.0,
            h: 512.0,
            tr_eye: [-85.0 / 6.0, 554.0 / 6.0, 10953.0 / 6.0],
            focus: [2854.0, -32.0, 1808.0],
        }
    }

    /// Every placement on the grid comes back as the registers the walk
    /// loads, through the `f32` matrix the host draws with.
    #[test]
    fn a_placed_draw_comes_back_as_the_registers_retail_loads() {
        let v = view();
        let cam = GteDrawCamera::from_field_view(&v, 6.0);
        // `FieldCameraView::vp` in PSX mode, over raw (Y-down) coordinates.
        use legaia_engine_camera::psx_camera::{camera_rotation_q12, psx_projection};
        let vp = Mat4::from_cols_array(&psx_projection(v.h, 4.0 / 3.0))
            * Mat4::from_translation(v.tr_eye.into())
            * Mat4::from_cols_array(&camera_rotation_q12(v.pitch, v.yaw, v.roll))
            * Mat4::from_translation(-glam::Vec3::from(v.focus));
        for (i, yaw) in [0i16, 1024, 333, 3071].into_iter().enumerate() {
            let pos = [1000 + 777 * i as i16, -64 * i as i16, 3001 - 450 * i as i16];
            let rot = crate::battle_intro::euler_rot_psx((0, yaw, 0));
            let model = Mat4::from_cols_array_2d(&std::array::from_fn(|c| {
                std::array::from_fn(|r| match (r, c) {
                    (3, 3) => 1.0,
                    (3, _) => 0.0,
                    (r, 3) => f32::from(pos[r]),
                    (r, c) => f32::from(rot.m[r][c]) / 4096.0,
                })
            }));
            let want = (
                cam.view.rot.mul(&rot),
                mvmva(&cam.view.rot, cam.view.tr, pos),
            );
            let m = vp * model;
            assert_eq!(cam.draw_registers(&m, GtePlacement::Actor), Some(want));
            assert_eq!(cam.placed_registers(&rot, pos, GtePlacement::Actor), want);
            assert_eq!(
                cam.draw_registers(&m, GtePlacement::Cell),
                Some(cam.placed_registers(&rot, pos, GtePlacement::Cell))
            );
            let rel = std::array::from_fn(|r| pos[r] - v.focus[r] as i16);
            assert_eq!(
                cam.draw_registers(&m, GtePlacement::Cell),
                Some((want.0, mvmva(&cam.view.rot, cam.eye, rel)))
            );
            // The rebuilt matrix holds the registers themselves.
            let rows = cam
                .eye_rows(&cam.whole_register_matrix(&m, GtePlacement::Actor).unwrap())
                .unwrap();
            for ((row, rt), tr) in rows.iter().zip(want.0.m).zip(want.1) {
                for (got, want) in row.iter().zip(rt) {
                    assert!((got * 4096.0 - f64::from(want)).abs() < 0.01, "{got}");
                }
                assert!((row[3] - f64::from(tr)).abs() < 0.01);
            }
        }
        // Between two units: the host's matrix stands.
        let half = Mat4::from_translation(glam::Vec3::new(100.5, 0.0, 0.25));
        assert!(
            cam.draw_registers(&(vp * half), GtePlacement::Actor)
                .is_none()
        );
    }

    /// An object the skip arm turned to the camera comes back as the arm's own
    /// product over its point in the camera: `FUN_8001CF50` builds `P * 6` with
    /// the flagged axes out of `P`, and the point takes the full camera.
    #[test]
    fn a_camera_facing_draw_comes_back_as_the_skip_arms_registers() {
        use legaia_engine_camera::psx_camera::{camera_rotation_q12, psx_projection};
        // The skip arm undoes the camera the host draws with: PSX mode's.
        legaia_engine_camera::psx_camera::set_fixed_point(true);
        let v = view();
        let cam = GteDrawCamera::from_field_view(&v, 6.0);
        let vp = Mat4::from_cols_array(&psx_projection(v.h, 4.0 / 3.0))
            * Mat4::from_translation(v.tr_eye.into())
            * Mat4::from_cols_array(&camera_rotation_q12(v.pitch, v.yaw, v.roll))
            * Mat4::from_translation(-glam::Vec3::from(v.focus));
        let part = super::super::PartCameraPose::from_field_view(&v);
        for (flags, pitch) in [(0x100u16, 450u16), (0x180, 0)] {
            let pos = [2848i16, -160, 2424];
            let model = Mat4::from_translation(glam::Vec3::from(pos.map(f32::from)));
            let faced = super::super::placed_object_facing_model(
                flags,
                &model.to_cols_array(),
                Some(&part),
            )
            .expect("flagged");
            let six = super::super::scale_matrix_columns(&GteMat3::IDENTITY, [0x6000; 3]);
            let want = (
                GteMat3::rot_x_psx(pitch).mul(&six),
                mvmva(&cam.view.rot, cam.view.tr, pos),
            );
            let m = vp * Mat4::from_cols_array(&faced);
            assert_eq!(cam.draw_registers(&m, GtePlacement::Actor), Some(want));
        }
        assert!(
            super::super::placed_object_facing_model(
                0x20,
                &Mat4::IDENTITY.to_cols_array(),
                Some(&part)
            )
            .is_none()
        );
    }

    /// A battle camera's projection alone over eye-space corners: the stage
    /// reads each corner back as itself, under the exact camera and under
    /// PSX mode's q3.12 one, whose rows are not orthonormal.
    #[test]
    fn the_eye_projection_reads_corners_as_themselves() {
        use legaia_engine_camera::projection::{BattleCamPose, GTE_H, battle_vp};
        use legaia_engine_camera::psx_camera::{WORLD_FLIP, camera_rotation_q12, psx_projection};
        let pose = BattleCamPose {
            pitch: 300.0,
            yaw: 1500.0,
            roll: 0.0,
            tr: [12.0, 900.0, 6000.0],
            focus: [200.0, -50.0, -300.0],
        };
        let place = super::super::ActorGtePlace::battle(&pose);
        let a = |v: f32| v * std::f32::consts::TAU / 4096.0;
        let q12 = Mat4::from_cols_array(&psx_projection(GTE_H, 4.0 / 3.0))
            * Mat4::from_translation(pose.tr.into())
            * Mat4::from_cols_array(&camera_rotation_q12(a(pose.pitch), a(pose.yaw), 0.0))
            * Mat4::from_translation(-glam::Vec3::from(pose.focus) * 4.0)
            * Mat4::from_cols_array(&WORLD_FLIP);
        let world = Mat4::from_scale(glam::Vec3::splat(4.0));
        eye_projection_case(&place, q12 * world);
        // The exact-angle camera is not the placement's: no projection, and
        // the host keeps its float read.
        if !legaia_engine_camera::psx_camera::fixed_point() {
            let exact = Mat4::from_cols_array(&battle_vp(&pose, 4.0, 4.0 / 3.0)) * world;
            assert!(place.eye_projection(&exact.to_cols_array()).is_none());
        }
    }

    fn eye_projection_case(place: &super::super::ActorGtePlace, fx: Mat4) {
        let p = Mat4::from_cols_array(&place.eye_projection(&fx.to_cols_array()).unwrap());
        for e in [
            [0, 0, 3000],
            [-1777, 905, 4123],
            [2500, -1300, 6100],
            [79, 163, 730],
            [-331, 256, 2849],
        ] {
            assert_eq!(stage_eye_read(&p, 256.0, 1.0, e.map(|c| c as f32)), e);
            // And it is the camera's own projection: the eye point's GTE
            // world point lands where the corner does, less the fraction of
            // a unit the host's unfloored translation carries.
            let w = place.world_of_eye(e).map(|c| c * place.placed_model()[0]);
            let a = fx * glam::Vec4::new(w[0], w[1], w[2], 1.0);
            let b = p * glam::Vec4::new(e[0] as f32, e[1] as f32, e[2] as f32, 1.0);
            let unit = 2.2 / e[2] as f32;
            assert!(((a.x / a.w) - (b.x / b.w)).abs() < unit);
            assert!(((a.y / a.w) - (b.y / b.w)).abs() < unit);
        }
    }
}
