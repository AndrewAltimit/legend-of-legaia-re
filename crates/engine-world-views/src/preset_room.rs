//! The room a scene leaves behind retail's lens for the distance presets.
//!
//! `Far` / `Farther` pull the follow camera back along its sight line,
//! through whatever stands behind the eye retail placed. Retail's camera
//! never sees that scenery, since it is behind the lens, and no window or cull
//! leaves it out. [`settle`] finds how far back the eye can stand before it
//! gets in the picture and hands it to `Camera::settle_preset_room`.

use legaia_engine_camera::psx_camera::{FieldCameraView, camera_rotation_inverse};
use legaia_engine_core::world::World;
use legaia_engine_field::camera::Camera;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_scene::field_occlusion::FieldOccluders;

use crate::field_view_window::{CropFraming, OccluderGate, field_view_cells};

/// The grid of sight lines cast through retail's picture.
const GRID: [i32; 2] = [9, 7];
/// The share of them a stretch may block and still count as clear: a post or
/// the corner of a roof passes over a wider view without hiding it.
const BLOCKED_SHARE: f32 = 0.08;
/// The shares of the pull-back tried, farthest first.
const STEPS: [f32; 4] = [1.0, 0.75, 0.5, 0.25];

/// Settle `camera`'s distance preset on the room `world`'s scene has for it,
/// once a display frame. Both play hosts call it before they frame the field.
///
/// Off the field and at the retail preset nothing is measured. A scripted
/// shot has the preset out already (`Camera::knob_blend`), so the last
/// measure stands until it lets go.
pub fn settle(world: &World, camera: &mut Camera, occluders: &FieldOccluders) {
    let now = world.clock.display_frames;
    if world.mode != SceneMode::Field || camera.distance.scale() <= 1.0 {
        return;
    }
    if !camera.preset_room_due(now) || crate::field_view_window::scripted_shot(world) {
        return;
    }
    if let Some(room) = room(world, camera, occluders) {
        camera.settle_preset_room(room, now);
    }
}

/// The largest share of the preset's pull-back whose stretch is clear, `0`
/// when none is; `None` with no follow view to measure.
pub fn room(world: &World, camera: &Camera, occluders: &FieldOccluders) -> Option<f32> {
    let full = camera.distance.scale();
    // What the whole pull-back draws, whatever the camera stands at now: a
    // crop that followed it would leave the scenery out from close up, call
    // the way clear and go back out into it.
    let framing =
        if camera.manual_orbit == 0.0 && camera.manual_tilt == 0.0 && camera.manual_zoom == 1.0 {
            CropFraming::Widened(full)
        } else {
            CropFraming::Free
        };
    let cells = field_view_cells(world, framing);
    let gate = OccluderGate::new(world, cells.as_ref());
    let lead = legaia_engine_field::camera::DrawLead::NONE;
    let view = |scale| {
        crate::camera_view::follow_view_with_knobs(
            camera,
            world,
            lead,
            scale,
            camera.manual_orbit,
            camera.manual_tilt,
            camera.manual_zoom,
        )
    };
    let retail = view(1.0)?;
    for share in STEPS {
        let back = view(1.0 + (full - 1.0) * share)?;
        let blocked = occluders.blocked_count(sight_lines(&retail, &back), |d| gate.drawn(d));
        if (blocked as f32) <= BLOCKED_SHARE * (GRID[0] * GRID[1]) as f32 {
            return Some(share);
        }
    }
    Some(0.0)
}

/// Segments from `back`'s eye to the plane of `retail`'s, one through each
/// point of a grid over the part of the picture retail's own frame shows:
/// scenery on one stands behind retail's lens and in front of the drawn one.
fn sight_lines(
    retail: &FieldCameraView,
    back: &FieldCameraView,
) -> impl Iterator<Item = ([f32; 3], [f32; 3])> {
    let eye = back.eye();
    let depth = back.tr_eye[2] - retail.tr_eye[2];
    // Of a focus behind the lens (`dohaty`'s approach) the share says nothing:
    // what such a shot looks at stands far ahead, where the frames meet.
    let shown = if retail.tr_eye[2] > 0.0 {
        retail.tr_eye[2] / back.tr_eye[2].max(1.0)
    } else {
        1.0
    };
    let inv = camera_rotation_inverse(back.pitch, back.yaw, back.roll);
    let h = back.h.max(1.0);
    (0..GRID[0] * GRID[1]).map(move |k| {
        let at =
            |i: i32, n: i32, half: f32| (2.0 * (i as f32 + 0.5) / n as f32 - 1.0) * half * shown;
        let v = [
            at(k % GRID[0], GRID[0], 160.0) * depth / h,
            at(k / GRID[0], GRID[1], 120.0) * depth / h,
            depth,
        ];
        let to = std::array::from_fn(|i| eye[i] + (0..3).map(|j| inv[i][j] * v[j]).sum::<f32>());
        (eye, to)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_camera::camera_distance::CameraDistance;
    use legaia_engine_scene::field_env::EnvDraw;

    /// A world with the player at the origin, and a `Far` camera on it.
    fn seat() -> (World, Camera) {
        let mut w = World {
            mode: SceneMode::Field,
            ..Default::default()
        };
        w.player_actor_slot = Some(0);
        w.actors[0].active = true;
        let mut cam = Camera::default();
        cam.distance = CameraDistance::Far;
        (w, cam)
    }

    /// A square of `half` facing the lens `depth` view units ahead of the
    /// `Far` eye, drawn from both sides.
    fn board(w: &World, cam: &Camera, depth: f32, half: f32) -> FieldOccluders {
        let v = crate::camera_view::field_follow_view(cam, w).unwrap();
        let (eye, inv) = (v.eye(), camera_rotation_inverse(v.pitch, v.yaw, v.roll));
        let at = |x: f32, y: f32| {
            let p = [x, y, depth];
            std::array::from_fn(|i| eye[i] + (0..3).map(|j| inv[i][j] * p[j]).sum::<f32>())
        };
        let p = [
            at(-half, -half),
            at(half, -half),
            at(half, half),
            at(-half, half),
        ];
        let mut o = FieldOccluders::default();
        o.add_instanced_mesh(
            &p,
            &[0, 1, 2, 0, 2, 3, 2, 1, 0, 3, 2, 0],
            &EnvDraw {
                env_slot: 0,
                res_tmd: 0,
                world_x: 0,
                world_y: 0,
                world_z: 0,
                rot_y: 0,
                rot_x: 0,
                rot_z: 0,
                anim_id: 0,
                anchor: (0, 0),
                floor: Default::default(),
                cell: (0, 0),
                cull_radius: 0,
                far_corner_order: false,
                near_reject_exempt: false,
                view_skip: 0,
            },
        );
        o
    }

    #[test]
    fn an_open_scene_keeps_the_whole_preset() {
        let (w, mut cam) = seat();
        let none = FieldOccluders::default();
        assert_eq!(room(&w, &cam, &none), Some(1.0));
        // Scenery past retail's lens is in retail's picture too.
        let v = crate::camera_view::field_follow_view(&cam, &w).unwrap();
        let ahead = board(&w, &cam, v.tr_eye[2] * 0.8, 4000.0);
        assert_eq!(room(&w, &cam, &ahead), Some(1.0));
        settle(&w, &mut cam, &ahead);
        assert_eq!(cam.preset_room(), 1.0);
    }

    #[test]
    fn scenery_behind_the_retail_lens_brings_the_eye_in() {
        let (w, mut cam) = seat();
        let v = crate::camera_view::field_follow_view(&cam, &w).unwrap();
        let back = v.tr_eye[2] * (1.0 - 1.0 / CameraDistance::Far.scale());
        let wall = board(&w, &cam, back * 0.5, 4000.0);
        let got = room(&w, &cam, &wall).unwrap();
        assert!(got < 0.51, "{got}");
        settle(&w, &mut cam, &wall);
        assert_eq!(cam.preset_room(), got);
        // A post is not worth moving for.
        let post = board(&w, &cam, back * 0.5, back * 0.01);
        assert_eq!(room(&w, &cam, &post), Some(1.0));
        // The retail preset measures nothing.
        cam.distance = CameraDistance::Retail;
        assert_eq!(cam.blended_distance_scale(), 1.0);
    }

    /// A shot with its focus behind the lens is measured over its picture too.
    #[test]
    fn a_negative_depth_measures_the_picture() {
        let (w, mut cam) = seat();
        cam.zone.active = true;
        cam.globals.0[5] = -7040;
        let retail = crate::camera_view::follow_view_with_knobs(
            &cam,
            &w,
            legaia_engine_field::camera::DrawLead::NONE,
            1.0,
            0.0,
            0.0,
            1.0,
        )
        .unwrap();
        let far = crate::camera_view::field_follow_view(&cam, &w).unwrap();
        let back = far.tr_eye[2] - retail.tr_eye[2];
        assert!(back > 0.0);
        assert_eq!(room(&w, &cam, &FieldOccluders::default()), Some(1.0));
        // A wall just behind the lens, twice as wide as the picture there.
        let wall = board(&w, &cam, back * 0.95, back);
        assert_eq!(room(&w, &cam, &wall), Some(0.0));
    }
}
