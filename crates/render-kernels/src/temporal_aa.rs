//! The temporal anti-aliasing enhancement's CPU half (NOT retail), shared by
//! both play hosts: the resolve's response, the camera-reprojection basis
//! the motion vectors are built from, and the camera-cut test that drops the
//! history.
//!
//! The passes are host code - the native renderer's
//! `renderer/temporal_aa.rs` and the play page's `site/js/webgl-taa.js` - but
//! the numbers and the matrices they run on come from here, so the two hosts
//! resolve the same frame the same way. The knob, the jitter sequence and the
//! internal-resolution law are `legaia_engine_camera::temporal_aa`.
//!
//! **Motion vectors** are camera reprojection: a pixel's linear view depth
//! (the SSAO pre-pass G-buffer's `w`, which every depth trick of the draw
//! order leaves alone) and its unjittered NDC give its world point through
//! [`reproject_basis`], and last frame's camera puts that point where it was.
//! A moving actor's own motion is not in it; the resolve's neighbourhood
//! clip is what keeps it from trailing.

use glam::{Mat4, Vec4};

/// The history's weight floor: the share of this frame in a still pixel
/// (`1 - 0.1` of the accumulation is history).
pub const ALPHA_MIN: f32 = 0.1;
/// The share of this frame at and past [`VELOCITY_FULL_PX`] of motion.
pub const ALPHA_MAX: f32 = 0.4;
/// Motion, in shown pixels per frame, at which the blend reaches
/// [`ALPHA_MAX`]: a fast pan trusts the history less.
pub const VELOCITY_FULL_PX: f32 = 12.0;
/// The neighbourhood clip's width, in standard deviations of the 3x3
/// neighbourhood (variance clipping in YCoCg).
pub const CLIP_GAMMA: f32 = 1.25;
/// Rotation between two frames' cameras past which the history is dropped
/// (a cut, a snap), as the cosine of the angle between their view axes.
pub const CUT_COS: f32 = 0.906_307_8; // cos 25 deg
/// Relative change of the horizontal projection scale past which the
/// history is dropped (a zoom cut, a switch between cameras).
pub const CUT_SCALE: f32 = 0.15;

/// The resolve's response as the four floats both hosts stage:
/// `[alpha_min, alpha_max, velocity_full_px, clip_gamma]`.
pub fn resolve_params() -> [f32; 4] {
    [ALPHA_MIN, ALPHA_MAX, VELOCITY_FULL_PX, CLIP_GAMMA]
}

/// The matrix that turns a pixel's clip `(ndc.x w, ndc.y w, 1, w)` back into
/// its world point `(X, Y, Z, 1)` under `world_to_clip` (pre reversed-Z,
/// unjittered): the inverse of the camera with its `z` row replaced by
/// `(0, 0, 0, 1)`. The `z` row is the one the draw-order depth tricks move,
/// so the reconstruction never reads it. `None` for a camera with no
/// perspective (a degenerate or orthographic matrix).
pub fn reproject_basis(world_to_clip: Mat4) -> Option<Mat4> {
    let t = world_to_clip.transpose();
    // Rows of the camera: t.x_axis = row 0, ...
    let m = Mat4::from_cols(t.x_axis, t.y_axis, Vec4::W, t.w_axis).transpose();
    let det = m.determinant();
    if !det.is_finite() || det.abs() < 1e-12 {
        return None;
    }
    Some(m.inverse())
}

/// The view axis of `world_to_clip`: its `w` row, the direction view depth
/// grows along, normalised.
fn view_axis(world_to_clip: Mat4) -> Option<glam::Vec3> {
    let r3 = world_to_clip.row(3).truncate();
    let len = r3.length();
    (len > 1e-9).then(|| r3 / len)
}

/// The horizontal projection scale of `world_to_clip`: its `x` row's length
/// against its `w` row's.
fn scale_x(world_to_clip: Mat4) -> f32 {
    let r0 = world_to_clip.row(0).truncate().length();
    let r3 = world_to_clip.row(3).truncate().length().max(1e-9);
    r0 / r3
}

/// Whether the camera moved from `prev` to `cur` too far for last frame's
/// picture to say anything about this one: its view axis turned past
/// [`CUT_COS`], or its zoom changed past [`CUT_SCALE`]. Translation alone is
/// left to the reprojection (a follow camera's glide is what it is for).
pub fn camera_cut(prev: Mat4, cur: Mat4) -> bool {
    let (Some(a), Some(b)) = (view_axis(prev), view_axis(cur)) else {
        return true;
    };
    if a.dot(b) < CUT_COS {
        return true;
    }
    let (sa, sb) = (scale_x(prev), scale_x(cur));
    (sa - sb).abs() > CUT_SCALE * sa.max(sb).max(1e-9)
}

/// CPU mirror of the shaders' `taa_motion`: the shown-rect UV offset from
/// the pixel at `cur_uv` (unjittered) with linear depth `w` to where its
/// world point stood under `prev_vp`. `[0, 0]` without depth.
pub fn motion(cur_inv: Mat4, prev_vp: Mat4, cur_uv: [f32; 2], w: f32) -> [f32; 2] {
    if w <= 0.0 {
        return [0.0, 0.0];
    }
    let ndc = [cur_uv[0] * 2.0 - 1.0, 1.0 - cur_uv[1] * 2.0];
    let p = cur_inv * Vec4::new(ndc[0] * w, ndc[1] * w, 1.0, w);
    let prev = prev_vp * p;
    if prev.w <= 1e-4 {
        return [0.0, 0.0];
    }
    let prev_uv = [prev.x / prev.w * 0.5 + 0.5, 0.5 - prev.y / prev.w * 0.5];
    [prev_uv[0] - cur_uv[0], prev_uv[1] - cur_uv[1]]
}

/// The depth both hosts hand an upscaler that wants one (DLSS): monotonic
/// in linear view depth, `1` at the eye falling toward `0` far away (an
/// inverted depth), `0` where nothing opaque was drawn.
pub fn upscaler_depth(w: f32) -> f32 {
    if w <= 0.0 { 0.0 } else { 1.0 / (1.0 + w) }
}

/// The history bookkeeping both hosts run per temporal frame: the jitter
/// index, the previous camera the motion reprojects into, and when the
/// history may be read.
///
/// The history is dropped on a frame after one that ran no temporal pass
/// ([`Self::idle`]), on a changed frame key (target, rects, ratio, backend:
/// whatever the host folds into it), on a changed scene ([`Self::set_scene`]),
/// on [`Self::reset`], on a camera appearing or disappearing, and on a
/// [`camera_cut`].
#[derive(Debug, Clone, Default)]
pub struct TemporalTracker {
    frame: u64,
    prev_cam: Option<Mat4>,
    last_key: Option<Vec<u32>>,
    scene_key: Option<u64>,
    history_ok: bool,
    reset_req: bool,
}

/// One frame's verdict from [`TemporalTracker::begin`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackedFrame {
    /// The jitter index (`legaia_engine_camera::temporal_aa::jitter`).
    pub index: u64,
    /// Whether last frame's history may be read.
    pub history_ok: bool,
    /// Last frame's camera, when this frame's motion may reproject into it.
    pub prev_cam: Option<Mat4>,
}

impl TemporalTracker {
    /// Drop the history before the next frame.
    pub fn reset(&mut self) {
        self.reset_req = true;
    }

    /// Name the scene the coming frames belong to; a changed key drops the
    /// history.
    pub fn set_scene(&mut self, key: u64) {
        if self.scene_key != Some(key) {
            self.scene_key = Some(key);
            self.reset_req = true;
        }
    }

    /// A frame that ran no temporal pass: the next one starts fresh.
    pub fn idle(&mut self) {
        self.history_ok = false;
        self.last_key = None;
        self.prev_cam = None;
    }

    /// Open a temporal frame keyed by `key` under camera `cam` (pre
    /// reversed-Z, unjittered): the frame's jitter index and whether its
    /// history holds. The frame is assumed to write a history.
    pub fn begin(&mut self, key: &[u32], cam: Option<Mat4>) -> TrackedFrame {
        let mut ok = self.history_ok && !self.reset_req && self.last_key.as_deref() == Some(key);
        match (self.prev_cam, cam) {
            (Some(a), Some(b)) => ok &= !camera_cut(a, b),
            (None, None) => {}
            _ => ok = false,
        }
        let prev_cam = if ok { self.prev_cam } else { None };
        self.reset_req = false;
        self.last_key = Some(key.to_vec());
        self.prev_cam = cam;
        self.history_ok = true;
        self.frame = self.frame.wrapping_add(1);
        TrackedFrame {
            index: self.frame,
            history_ok: ok,
            prev_cam,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    /// A right-handed look-at camera with a GL-style perspective.
    fn camera(eye: Vec3, at: Vec3, fov: f32) -> Mat4 {
        let f = (at - eye).normalize();
        let s = f.cross(Vec3::Y).normalize();
        let u = s.cross(f);
        let view = Mat4::from_cols(
            Vec4::new(s.x, u.x, -f.x, 0.0),
            Vec4::new(s.y, u.y, -f.y, 0.0),
            Vec4::new(s.z, u.z, -f.z, 0.0),
            Vec4::new(-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0),
        );
        let (near, far) = (1.0f32, 10_000.0f32);
        let k = 1.0 / (fov * 0.5).tan();
        let proj = Mat4::from_cols(
            Vec4::new(k / (4.0 / 3.0), 0.0, 0.0, 0.0),
            Vec4::new(0.0, k, 0.0, 0.0),
            Vec4::new(0.0, 0.0, far / (near - far), -1.0),
            Vec4::new(0.0, 0.0, near * far / (near - far), 0.0),
        );
        proj * view
    }

    #[test]
    fn the_basis_recovers_the_world_point_from_linear_depth() {
        let vp = camera(Vec3::new(100.0, 200.0, 300.0), Vec3::ZERO, 0.9);
        let inv = reproject_basis(vp).unwrap();
        let p = Vec3::new(10.0, -20.0, 30.0);
        let c = vp * p.extend(1.0);
        let ndc = [c.x / c.w, c.y / c.w];
        let back = inv * Vec4::new(ndc[0] * c.w, ndc[1] * c.w, 1.0, c.w);
        assert!((back.truncate() - p).length() < 1e-2, "{back:?}");
    }

    #[test]
    fn a_still_camera_has_no_motion_and_a_pan_has_some() {
        let a = camera(Vec3::new(0.0, 100.0, 400.0), Vec3::ZERO, 0.9);
        let inv = reproject_basis(a).unwrap();
        let m = motion(inv, a, [0.3, 0.6], 350.0);
        assert!(m[0].abs() < 1e-5 && m[1].abs() < 1e-5, "{m:?}");
        // The camera slides right, so the world slides left on screen: what
        // this frame shows at the centre stood right of it last frame.
        let b = camera(
            Vec3::new(10.0, 100.0, 400.0),
            Vec3::new(10.0, 0.0, 0.0),
            0.9,
        );
        let m = motion(reproject_basis(b).unwrap(), a, [0.5, 0.5], 350.0);
        assert!(m[0] > 0.0 && m[1].abs() < 1e-3, "{m:?}");
        assert_eq!(motion(inv, a, [0.5, 0.5], 0.0), [0.0, 0.0]);
    }

    #[test]
    fn cuts_are_turns_and_zooms_not_glides() {
        let a = camera(Vec3::new(0.0, 100.0, 400.0), Vec3::ZERO, 0.9);
        let glide = camera(
            Vec3::new(30.0, 100.0, 380.0),
            Vec3::new(30.0, 0.0, -20.0),
            0.9,
        );
        assert!(!camera_cut(a, glide));
        let turn = camera(
            Vec3::new(0.0, 100.0, 400.0),
            Vec3::new(400.0, 0.0, 400.0),
            0.9,
        );
        assert!(camera_cut(a, turn));
        let zoom = camera(Vec3::new(0.0, 100.0, 400.0), Vec3::ZERO, 0.5);
        assert!(camera_cut(a, zoom));
        assert!(camera_cut(a, Mat4::ZERO));
    }

    #[test]
    fn the_tracker_holds_the_history_until_something_breaks_it() {
        let a = camera(Vec3::new(0.0, 100.0, 400.0), Vec3::ZERO, 0.9);
        let mut t = TemporalTracker::default();
        t.set_scene(1);
        let f = t.begin(&[1, 2], Some(a));
        assert!(
            !f.history_ok && f.prev_cam.is_none(),
            "a first frame starts fresh"
        );
        let f = t.begin(&[1, 2], Some(a));
        assert!(f.history_ok && f.prev_cam == Some(a));
        assert!(!t.begin(&[1, 3], Some(a)).history_ok, "a changed key");
        assert!(t.begin(&[1, 3], Some(a)).history_ok);
        t.set_scene(1);
        assert!(t.begin(&[1, 3], Some(a)).history_ok, "the same scene");
        t.set_scene(2);
        assert!(!t.begin(&[1, 3], Some(a)).history_ok, "a new scene");
        t.reset();
        assert!(!t.begin(&[1, 3], Some(a)).history_ok, "a reset");
        t.idle();
        assert!(!t.begin(&[1, 3], Some(a)).history_ok, "after an idle frame");
        let turn = camera(
            Vec3::new(0.0, 100.0, 400.0),
            Vec3::new(400.0, 0.0, 400.0),
            0.9,
        );
        assert!(!t.begin(&[1, 3], Some(turn)).history_ok, "a cut");
        assert!(!t.begin(&[1, 3], None).history_ok, "the camera went away");
        let i = t.begin(&[1, 3], None).index;
        assert_eq!(t.begin(&[1, 3], None).index, i + 1);
    }

    #[test]
    fn the_upscaler_depth_is_inverted_and_monotonic() {
        assert_eq!(upscaler_depth(0.0), 0.0);
        assert!(upscaler_depth(10.0) > upscaler_depth(100.0));
        assert!(upscaler_depth(1e-3) <= 1.0);
    }
}
