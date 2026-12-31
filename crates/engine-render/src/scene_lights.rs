//! Per-scene **point lights** for the enhanced-lighting enhancement - the
//! renderer half.
//!
//! The derivation (which prims emit, how samples cluster into lights, the
//! nearest-to-player pick, the attenuation law) is the shared kernel
//! [`legaia_render_kernels::scene_lighting`], which the browser play page
//! runs too. This module is the part only the wgpu renderer has: the
//! per-light **shadow** view-projection.
//!
//! The WGSL consumer is `scene_point_gain` in `shaders.rs` (real variant
//! compiled only into the scene pipelines);
//! [`legaia_render_kernels::scene_lighting::point_attenuation`] /
//! [`legaia_render_kernels::scene_lighting::point_gain`] are its CPU mirror for the analytic
//! (non-shadow) part, asserted in lockstep by the tests below.
//!
//! # This is NOT retail
//!
//! Retail has no light sources at all; everything here is gated behind the
//! dynamic-lighting toggle, and with it off none of it runs.

use glam::{DMat4, Mat4, Vec3};

use legaia_render_kernels::scene_lighting::ScenePointLight;

/// Shadow-cone vertical field of view (radians). Wide, because the cone
/// approximates a point source lighting the floor and walls around it.
pub const SHADOW_FOV: f32 = 2.1;

/// Near-plane fraction of the light radius. Geometry closer to the light
/// than this (the emitting flame quad itself) casts no shadow.
pub const SHADOW_NEAR_FRAC: f32 = 0.04;
/// Absolute near-plane floor (world units).
pub const SHADOW_NEAR_MIN: f32 = 24.0;

/// The light's shadow view-projection: a downward cone (retail field
/// space is Y-down, so "down toward the floor" is `+Y`) with a wgpu 0..1
/// depth range. Fragments outside the cone sample as unshadowed.
pub fn light_view_proj(light: &ScenePointLight) -> Mat4 {
    let pos = Vec3::from(light.pos);
    let view = glam::camera::rh::view::look_at_mat4(pos, pos + Vec3::Y, Vec3::Z);
    let near = (light.radius * SHADOW_NEAR_FRAC).max(SHADOW_NEAR_MIN);
    let proj = glam::camera::rh::proj::directx::perspective(
        SHADOW_FOV,
        1.0,
        near,
        light.radius.max(near * 2.0),
    );
    proj * view
}

/// The frame's way back from a draw's clip matrix to its model matrix, in
/// double precision.
///
/// A draw carries `camera * model` alone, and the lamps shade and cast in world
/// space, so each frame takes the model back out. In single precision the answer
/// moves by a unit or two from frame to frame while the camera walks: the depth
/// row of a perspective is its `w` row less the near plane, and at field
/// coordinates the last bit of `w` is worth that much of place. A face that a
/// lamp sees edge-on (the Genesis Tree's folds, round the lamp in its own trunk)
/// went in and out of its own shadow with it. So the depth row is written again
/// from the `w` row, on the camera and on the draw, and the inverse is taken in
/// `f64`: what is left is the rounding of the draw's other three rows, under a
/// hundredth of a unit.
pub struct ModelRecovery {
    /// The camera's inverse, for a draw whose depth row is its own.
    inverse: DMat4,
    /// The inverse of the camera with its depth row written as `k * w + b`,
    /// with `k` and `b`; `None` for a camera that is no perspective.
    perspective: Option<(DMat4, f64, f64)>,
}

impl ModelRecovery {
    pub fn new(vp: &Mat4) -> Self {
        let vp = vp.as_dmat4();
        let (z, w) = (vp.row(2), vp.row(3));
        let axis = w.truncate().length_squared();
        let perspective = (axis > 0.0).then(|| {
            // A perspective's depth row is `k * w + b`, on the camera and,
            // under any affine model, on its product.
            let k = z.truncate().dot(w.truncate()) / axis;
            let b = z.w - k * w.w;
            (with_depth_row(vp, k, b).inverse(), k, b)
        });
        Self {
            inverse: vp.inverse(),
            perspective,
        }
    }

    /// The place the draw casts a shadow from: where it stands, without a
    /// coplanar lift.
    ///
    /// The lift (`legaia_engine_scene::coplanar_draws::depth_lifted_camera`) is a
    /// surplus on the depth row's last entry. It settles which of two sheets on
    /// one plane is seen, and a decal's shadow cast from the lifted place shaded
    /// the floor tile under it. A draw whose depth row is not the camera's (a
    /// pinned backdrop) is taken as it is.
    pub fn caster(&self, mvp: Mat4) -> Mat4 {
        let m = mvp.as_dmat4();
        let Some((inverse, k, b)) = self.perspective else {
            return (self.inverse * m).as_mat4();
        };
        let (dz, dw) = (m.row(2), m.row(3));
        let off = (dz - k * dw).truncate().abs().max_element();
        // `e / (1 - e)` for the lift's `0 < e < 0.5`, either side of the rounding.
        let surplus = (dz.w - k * dw.w) / b - 1.0;
        if off > 1e-4 * (1.0 + dw.truncate().abs().max_element())
            || !(surplus > -0.01 && surplus < 1.0)
        {
            return (self.inverse * m).as_mat4();
        }
        (inverse * with_depth_row(m, k, b)).as_mat4()
    }

    /// The place the draw is lit at: [`Self::caster`]'s, and for a draw pinned
    /// behind the scene (`pin_to_far_bucket`, a sky copy, a repeated ground
    /// sheet) where it would stand unpinned. Such a draw carries a multiple of
    /// its `w` row for a depth row, which the inverse turns into a place nowhere
    /// near it: Rim Elm's grass past the wall came out black at night. The
    /// camera's row follows from the `w` row under any affine model, so it is
    /// written back.
    pub fn lit(&self, mvp: Mat4) -> Mat4 {
        let m = mvp.as_dmat4();
        let (dz, dw) = (m.row(2), m.row(3));
        let long = dw.length_squared();
        let share = if long > 0.0 { dz.dot(dw) / long } else { 0.0 };
        let pinned =
            long > 0.0 && (dz - share * dw).abs().max_element() <= 1e-6 * dw.abs().max_element();
        match self.perspective {
            Some((inverse, k, b)) if pinned => (inverse * with_depth_row(m, k, b)).as_mat4(),
            _ => self.caster(mvp),
        }
    }
}

/// `m` with the depth row `k * w + b`.
fn with_depth_row(m: DMat4, k: f64, b: f64) -> DMat4 {
    let w = m.row(3);
    let mut out = m;
    for c in 0..4 {
        out.col_mut(c).z = k * w[c];
    }
    out.w_axis.z += b;
    out
}

/// Whether a model-space box can reach the light's frustum under `mvp`: false
/// only when all eight corners lie outside one clip plane (depth `0..=w`). The
/// tiny margin keeps a corner on a plane in, against the float error of a matrix
/// recovered through an inverse.
pub fn bounds_touch_frustum(mvp: &Mat4, (lo, hi): &([f32; 3], [f32; 3])) -> bool {
    const MARGIN: f32 = 1e-3;
    let mut outside = [true; 6];
    for i in 0..8u32 {
        let corner = Vec3::new(
            if i & 1 == 0 { lo[0] } else { hi[0] },
            if i & 2 == 0 { lo[1] } else { hi[1] },
            if i & 4 == 0 { lo[2] } else { hi[2] },
        );
        let c = *mvp * corner.extend(1.0);
        let slack = c.w.abs() * MARGIN;
        let planes = [c.x + c.w, c.w - c.x, c.y + c.w, c.w - c.y, c.z, c.w - c.z];
        for (o, d) in outside.iter_mut().zip(planes) {
            *o &= d < -slack;
        }
    }
    !outside.contains(&true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_render_kernels::scene_lighting::MAX_SCENE_LIGHTS;

    /// A box straddling, inside and beyond the frustum: only wholly outside one
    /// plane is out, and a box enclosing the frustum with no corner in it is in.
    #[test]
    fn frustum_test_is_conservative() {
        let m = glam::camera::rh::proj::directx::perspective(1.0, 1.0, 1.0, 100.0);
        let t = |lo, hi| bounds_touch_frustum(&m, &(lo, hi));
        assert!(t([-1.0, -1.0, -20.0], [1.0, 1.0, -10.0]));
        assert!(t([-500.0, -500.0, -500.0], [500.0, 500.0, 500.0]));
        assert!(
            !t([-1.0, -1.0, 10.0], [1.0, 1.0, 20.0]),
            "behind the near plane"
        );
        assert!(
            !t([-1.0, -1.0, -300.0], [1.0, 1.0, -200.0]),
            "past the far plane"
        );
        assert!(
            !t([100.0, -1.0, -20.0], [110.0, 1.0, -10.0]),
            "off to the side"
        );
    }

    /// A draw is lit and casts from where it stands, lifted or not, across the
    /// field's scales; a depth row that is not the camera's is left alone.
    #[test]
    fn a_draw_is_recovered_where_it_stands() {
        use legaia_engine_scene::coplanar_draws::depth_lifted_camera;
        let eye = Vec3::new(5200.0, -900.0, 7400.0);
        for far in [20_000.0, 60_000.0] {
            let vp = glam::camera::rh::proj::directx::perspective(0.8, 1.6, far, 16.0)
                * glam::camera::rh::view::look_at_mat4(
                    eye,
                    Vec3::new(4800.0, 0.0, 6000.0),
                    -Vec3::Y,
                );
            for at in [[4800.0, 0.0, 6000.0], [3000.0, -64.0, 1000.0]] {
                let model = Mat4::from_translation(Vec3::from(at)) * Mat4::from_rotation_y(0.7);
                let plain = vp * model;
                let to_world = ModelRecovery::new(&vp);
                let place = |m: Mat4| m.w_axis.truncate();
                let own = place(to_world.caster(plain));
                assert!((own - Vec3::from(at)).length() < 0.05, "{own} {at:?}");
                let mut pinned = plain;
                pinned.w_axis.z = 0.0;
                assert_ne!(to_world.caster(pinned), to_world.caster(plain));
                let behind = [
                    crate::pin_to_far_bucket(plain),
                    crate::pin_to_far_bucket_layer(plain, 0),
                    crate::pin_to_far_bucket_layer(plain, 4),
                ];
                for m in [plain, behind[0], behind[1], behind[2]] {
                    let back = place(to_world.lit(m));
                    assert!((back - Vec3::from(at)).length() < 0.05, "{back} {at:?}");
                }
                for lift in [1.0f32, 4.0] {
                    let cam = Mat4::from_cols_array(&depth_lifted_camera(
                        vp.to_cols_array(),
                        [0.0, -lift, 0.0],
                        plain.w_axis.w,
                    ));
                    let lifted = cam * model;
                    assert_ne!(lifted, plain);
                    let back = place(to_world.caster(lifted));
                    assert!((back - Vec3::from(at)).length() < 0.05, "{back} {at:?}");
                }
            }
        }
    }

    /// A thing that stands still is recovered at one place while the camera
    /// walks past it, to well under the least a lamp's shadow can tell apart.
    #[test]
    fn a_still_draw_keeps_its_place_while_the_camera_walks() {
        let at = Vec3::new(4224.0, -128.0, 11_712.0);
        let model = Mat4::from_translation(at) * Mat4::from_rotation_y(0.7);
        for step in 0..400 {
            let focus = Vec3::new(3900.0 + 1.7 * step as f32, -128.0, 11_500.3);
            let vp = glam::camera::rh::proj::directx::perspective(0.6, 1.78, 60_000.0, 16.0)
                * glam::camera::rh::view::look_at_mat4(
                    focus + Vec3::new(0.0, -1900.0, -2300.0),
                    focus,
                    -Vec3::Y,
                );
            let back = ModelRecovery::new(&vp).lit(vp * model);
            for corner in [Vec3::ZERO, Vec3::new(300.0, -400.0, 200.0)] {
                let off = back.transform_point3(corner) - model.transform_point3(corner);
                assert!(off.length() < 0.01, "step {step}: {off}");
            }
        }
    }

    /// The shadow view-projection maps a floor point under the light into
    /// the depth range and NDC square.
    #[test]
    fn shadow_view_proj_covers_floor() {
        let l = ScenePointLight {
            pos: [500.0, -200.0, 300.0],
            color: [1.0; 3],
            radius: 1000.0,
            halo: true,
        };
        let vp = light_view_proj(&l);
        let clip = vp * glam::Vec4::new(500.0, 200.0, 300.0, 1.0);
        assert!(clip.w > 0.0);
        let ndc = clip / clip.w;
        assert!(ndc.x.abs() <= 1.0 && ndc.y.abs() <= 1.0, "{ndc:?}");
        assert!(ndc.z > 0.0 && ndc.z < 1.0, "{ndc:?}");
    }

    /// The WGSL twin carries the same array length, attenuation shape and
    /// half-Lambert wrap as the shared CPU mirror.
    #[test]
    fn wgsl_constants_match_the_mirror() {
        let src = crate::shaders::scene_lights_wgsl_for_tests();
        for needle in [
            "const SCENE_LIGHT_MAX: u32 = 8u;",
            "att = att * att;",
            "fn scene_point_gain(",
            "lam = abs(dot(n / n_len, to_l / dist)) * 0.5 + 0.5;",
            "return sl.ambient;",
        ] {
            assert!(
                src.contains(needle),
                "WGSL drifted from the mirror: {needle}"
            );
        }
        assert_eq!(MAX_SCENE_LIGHTS, 8);
    }
}
