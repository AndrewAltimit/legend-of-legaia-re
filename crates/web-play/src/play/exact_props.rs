//! The field's posed props placed where the GTE puts them, for PSX mode: the
//! play page's twin of the native window's PSX-mode prop re-pose
//! (`posed_prop_frame_draws` with its `ExactActorPlace`), through the one
//! kernel both hosts share (`legaia_render_kernels::gte::ActorGtePlace`).
//!
//! Retail draws a placed prop as an actor (`FUN_8001ADA4` -> `FUN_8001B964`):
//! the camera times the object's placement, floored to q3.12, then each bone,
//! with the translations in whole units. An `f32` model matrix cannot hold
//! those floors, so the corners come back placed, in raw world space, and the
//! page draws them through the frame flip alone (`psxPlaced` on the draw).

use super::*;
use crate::play::exact_actors::ExactKey;

/// The [`super::exact_actors::ExactStamps`] slots of the posed props, by
/// placement index.
const EXACT_SLOT_PROP: u32 = 0x4000_0000;

/// One prop's placement inputs: the GTE place, the camera it came from, the
/// model, its env slot's resource and the pose's bones.
type PropExact = (
    legaia_render_kernels::gte::ActorGtePlace,
    legaia_engine_camera::psx_camera::FieldCameraView,
    [f32; 16],
    usize,
    Vec<([i16; 3], [i16; 3])>,
);

impl LegaiaRuntime {
    /// Placement `i`'s model in raw (Y-down) world space as the native
    /// window's PSX-mode prop draw takes it: the spawn model over the placed
    /// floor offset, the coplanar lift left out (a placed prop draws where it
    /// stands), turned and moved by its actor ([`field_env::live_placed_model`]).
    fn prop_exact_model(&self, i: usize) -> Option<[f32; 16]> {
        let (f, h) = (self.field.as_ref()?, self.scene_host.host()?);
        let d = f.placements.get(i)?;
        let record = *f.placement_keys.get(i)?;
        let floor = h.world.placed_floor_offsets(
            f.floor_lut,
            f.placements.iter().map(|d| &d.floor),
            &f.window_keys,
        );
        let spawn = legaia_render_kernels::scene_lighting::placement_model(
            [
                d.world_x as f32,
                d.world_y as f32 + floor.get(i).copied().unwrap_or(0) as f32,
                d.world_z as f32,
            ],
            [d.rot_x, d.rot_y, d.rot_z],
            f.placement_scales.get(i).copied().unwrap_or(1.0),
        )
        .to_cols_array();
        let moves = h.world.object_draw_displacements();
        let turns = h.world.object_draw_turn_matrices();
        Some(field_env::live_placed_model(&spawn, record, &turns, &moves))
    }

    /// Everything [`Self::field_prop_exact_positions`] places from; `None`
    /// where it answers empty.
    fn prop_exact_inputs(
        &mut self,
        i: u32,
        slot: u32,
        anim_id: u32,
        frame: i32,
    ) -> Option<PropExact> {
        if frame < 0 || anim_id == 0 {
            return None;
        }
        let (place, view) = self.exact_actor_place(true)?;
        let res_idx = *self.field.as_ref()?.env_tmds.get(slot as usize)?;
        let anim = anim_id.min(u32::from(u8::MAX)) as u8;
        let bones = self.frame_bone_offsets(anim, res_idx, PropPoseKey::from_i32(frame))?;
        let model = self.prop_exact_model(i as usize)?;
        Some((place, view, model, res_idx, bones))
    }
}

#[wasm_bindgen]
impl LegaiaRuntime {
    /// Placement `i`'s posed prop (env slot `slot`, scene ANM record
    /// `anim_id - 1`, at pose key `frame`, [`Self::field_placement_frames`]'
    /// value) with every corner where the GTE puts it, raw Y-down world space,
    /// in [`Self::field_mesh_posed_frame_positions`]' vertex order. Empty
    /// where the frame has no field camera, the pose does not resolve, or the
    /// placement is off the GTE's grid (a scaled prop); the page then poses
    /// the prop as before.
    pub fn field_prop_exact_positions(
        &mut self,
        i: u32,
        slot: u32,
        anim_id: u32,
        frame: i32,
    ) -> Vec<f32> {
        let Some((place, _, model, res_idx, bones)) =
            self.prop_exact_inputs(i, slot, anim_id, frame)
        else {
            return Vec::new();
        };
        let mut gte = Vec::new();
        if !place.bones_of_model_into(&glam::Mat4::from_cols_array(&model), &bones, &mut gte) {
            return Vec::new();
        }
        let Some(rtmd) = self.res().and_then(|r| r.tmds.get(res_idx)) else {
            return Vec::new();
        };
        let at = |object: usize, v: [i16; 3]| place.world(gte.get(object), v);
        legaia_engine_scene::scene_assembly::hybrid_env_positions_posed_placed(rtmd, &bones, &at)
    }

    /// [`Self::field_prop_exact_positions`]' stamp for placement `i`
    /// ([`super::exact_actors::ExactStamps`]): the same non-zero number on
    /// every frame whose placement inputs (camera, model, pose) equal the last
    /// frame's that asked, so the page keeps the corners it placed; `0` where
    /// the placement answers empty.
    pub fn field_prop_exact_stamp(&mut self, i: u32, slot: u32, anim_id: u32, frame: i32) -> u32 {
        let Some((_, view, model, res_idx, bones)) =
            self.prop_exact_inputs(i, slot, anim_id, frame)
        else {
            return 0;
        };
        let mut key = ExactKey::default();
        key.field_view(&view)
            .floats(&model)
            .words(&[res_idx as u32])
            .bones(&bones);
        self.exact_stamps.stamp(EXACT_SLOT_PROP | i, key)
    }
}
