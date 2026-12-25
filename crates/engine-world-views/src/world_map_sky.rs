//! When the overworld sky band draws, and from which camera.
//!
//! The band itself - its projection, scroll, clipping and colour - is the
//! `FUN_801F73E4` port [`legaia_render_kernels::world_map_sky`]; the primitive
//! both hosts link is `legaia_render_kernels::screen_prim::sky_band_prims`. This
//! module is the one gate both hosts call between them, so neither decides
//! on its own which frames carry a sky.
//!
//! Retail runs the emitter as the first call of the overworld terrain sweep
//! `FUN_801F69D8`, so every kingdom-overworld frame draws it - the walk view
//! and a timeline shot over the overworld (the `map01` fly-in) alike. It
//! reads the live camera globals, which is the pose the port keeps in
//! [`Camera::globals`]. The top-view debug camera has no retail pose behind
//! it and draws no band.
//!
//! Under a distance preset the band hangs off the pulled-back eye, the one the
//! terrain draws from. Off the retail eye it stood ten rows high at `Far`, and a
//! line of the clear colour opened between `map03`'s sea and its sky.

use legaia_render_kernels::world_map_sky::{SKY_DIM_FLAG, SkySprite, sky_band_sprites_spanning};

use legaia_engine_core::world::World;
use legaia_engine_field::camera::Camera;
use legaia_engine_field::camera_frame::FieldCameraFrame;

/// This frame's sky sprites, or none outside the overworld walk / timeline
/// views.
pub fn sky_band(world: &World, cam: &Camera, frame: &FieldCameraFrame) -> Vec<SkySprite> {
    sky_band_spanning(world, cam, frame, 0)
}

/// [`sky_band`] over a view `extra` stage pixels wider than the display on
/// each side (widescreen; `sky_band_sprites_spanning`).
pub fn sky_band_spanning(
    world: &World,
    cam: &Camera,
    frame: &FieldCameraFrame,
    extra: i16,
) -> Vec<SkySprite> {
    if !world.shows_overworld() {
        return Vec::new();
    }
    match frame {
        FieldCameraFrame::WorldMapWalk { .. } | FieldCameraFrame::Cutscene(_) => {}
        // A race run on the overworld frames through its stage's shot.
        FieldCameraFrame::Venue(_) if world.pack_mode_on_overworld() => {}
        _ => return Vec::new(),
    }
    let mut globals = cam.globals.0;
    let preset = cam.blended_distance_scale();
    if preset != 1.0 {
        // The depth the terrain draws at (`frame_step::scripted_view_led`).
        globals[5] = (globals[5] as f32 * preset).round() as i32;
    }
    sky_band_sprites_spanning(&globals, world.system_flag_test(SKY_DIM_FLAG), extra)
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_camera::camera_distance::CameraDistance;

    #[test]
    fn the_band_follows_the_pulled_back_eye() {
        let world = World {
            mode: legaia_engine_mode::mode::SceneMode::WorldMap,
            ..Default::default()
        };
        let mut cam = Camera::new();
        cam.globals.0 = [360, 0, 0, -71, 536, 9139, -7616, 0, 0, 368];
        let frame = FieldCameraFrame::Cutscene(legaia_engine_camera::psx_camera::FieldCameraView {
            focus: [0.0; 3],
            pitch: 0.0,
            yaw: 0.0,
            roll: 0.0,
            h: 368.0,
            tr_eye: [0.0; 3],
        });
        // The rows the band ends on: a sprite clipped at the top is shorter.
        let foot = |cam: &Camera| {
            let band = sky_band(&world, cam, &frame);
            band.iter().map(|s| s.y + s.h).max().expect("a band")
        };
        assert_eq!(foot(&cam), 68, "retail's own row");
        cam.distance = CameraDistance::Far;
        assert_eq!(foot(&cam), 78);
    }
}
