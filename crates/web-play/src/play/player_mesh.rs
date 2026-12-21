//! The lead's field mesh: buffers, posed positions, transform, draw gate,
//! occlusion probe and draw tint.

use super::*;

#[wasm_bindgen]
impl LegaiaRuntime {
    // -------------------------------------------------------------- player

    /// `true` when the lead's field mesh resolved out of the global TMD pool.
    pub fn player_has_mesh(&self) -> bool {
        self.player.is_some()
    }

    /// Player mesh geometry (object-local; pair with
    /// [`Self::player_mesh_positions`], which poses it).
    pub fn player_mesh_indices(&self) -> Vec<u32> {
        self.player
            .as_ref()
            .map(|p| p.base.indices.clone())
            .unwrap_or_default()
    }

    pub fn player_mesh_uvs(&self) -> Vec<u8> {
        self.player
            .as_ref()
            .map(|p| p.base.uvs.iter().flatten().copied().collect())
            .unwrap_or_default()
    }

    pub fn player_mesh_cba_tsb(&self) -> Vec<u16> {
        self.player
            .as_ref()
            .map(|p| p.base.cba_tsb.iter().flatten().copied().collect())
            .unwrap_or_default()
    }

    pub fn player_mesh_flat_rgba(&self) -> Vec<u8> {
        self.player
            .as_ref()
            .map(|p| p.flat.clone())
            .unwrap_or_default()
    }

    /// The player's vertices **posed at the current frame**: the world's live
    /// `pose_frame` (idle clip standing, walk clip moving), composed per bone.
    /// Falls back to the object-local rest geometry when no clip is installed -
    /// which is what a lead outside the Vahn / Noa / Gala trio gets, since the
    /// locomotion bundle only banks those three.
    ///
    /// The vertices come back at the player's render scale
    /// (`World::player_render_scale`, `+0x72` - `0xC00` on a kingdom map),
    /// the native window's actor-matrix scale: the page translates them to
    /// the player's position, so scaling about the local origin is the same
    /// composition.
    pub fn player_mesh_positions(&mut self) -> Vec<f32> {
        let scale = self
            .scene_host
            .host()
            .map_or(1.0, |h| h.world.player_render_scale());
        let mut out = self.player_mesh_positions_unscaled();
        if scale != 1.0 {
            for v in &mut out {
                *v *= scale;
            }
        }
        out
    }

    /// [`Self::player_mesh_positions`]' stamp (`ExactStamps`): the same
    /// non-zero number while the drawn pose (look applied), the render scale
    /// and the rig are word for word the last frame's that asked, so the page
    /// keeps the vertices it sent; `0` with no rig.
    pub fn player_mesh_stamp(&mut self) -> u32 {
        let scale = self
            .scene_host
            .host()
            .map_or(1.0, |h| h.world.player_render_scale());
        let pose = self.player_drawn_bones();
        let Some(p) = self.player.as_ref() else {
            return 0;
        };
        let mut key = crate::play::exact_actors::ExactKey::default();
        key.floats(&[scale]).words(&[
            p.base.positions.as_ptr() as usize as u32,
            p.base.positions.len() as u32,
            pose.is_some() as u32,
        ]);
        if let Some(b) = &pose {
            key.bones(b);
        }
        self.exact_stamps
            .stamp(crate::play::exact_actors::EXACT_SLOT_PLAYER_MESH, key)
    }

    /// The player's drawn bones with the script's look applied, the pose
    /// [`Self::player_mesh_positions`] composes; `None` with no live pose.
    fn player_drawn_bones(&self) -> Option<Vec<([i16; 3], [i16; 3])>> {
        self.scene_host.host().and_then(|h| {
            let slot = h.world.player_actor_slot? as usize;
            // The drawn pose (`World::field_draw_pose_frame`): one game
            // frame behind under the smooth field actors, as the native
            // window poses it.
            let live = h.world.actors.get(slot)?.pose_frame.as_ref()?;
            let mut bones = h
                .world
                .field_draw_pose_frame(slot)
                .unwrap_or(live)
                .bone_outputs
                .clone();
            // The script's look rotation on one object (`4C 45`), the kernel
            // the native window folds into the same rig.
            if let Some(l) = h
                .world
                .actor_look(legaia_engine_field::actor_look::LookKey::Player)
            {
                legaia_engine_field::actor_look::apply_look(&mut bones, l);
            }
            Some(bones)
        })
    }

    fn player_mesh_positions_unscaled(&mut self) -> Vec<f32> {
        let pose = self.player_drawn_bones();
        let Some(p) = self.player.as_mut() else {
            return Vec::new();
        };
        match pose {
            Some(bones) if !bones.is_empty() => {
                // Disjoint field borrows: the scratch buffer and the source
                // geometry are different fields of the rig.
                let PlayerRig {
                    base,
                    object_ids,
                    posed,
                    ..
                } = p;
                pose_into(posed, &base.positions, object_ids, &bones);
                posed.clone()
            }
            _ => p.base.positions.iter().flatten().copied().collect(),
        }
    }

    /// Whether the page draws the lead's field body this frame: `false`
    /// where the scene hides it outright (`World::actor_hidden_by_scene` -
    /// the opening prologue's vignette shots have no lead), the native
    /// window's actor-pass skip - and on the overworld while a cutscene
    /// timeline owns the map (`World::overworld_hides_lead`), the window's
    /// world-map draw list's gate.
    pub fn play_player_drawn(&self) -> bool {
        self.scene_host.host().is_none_or(|h| {
            let slot = h.world.player_actor_slot.map_or(0, usize::from);
            !h.world.actor_hidden_by_scene(slot) && !h.world.overworld_hides_lead()
        })
    }

    /// `[world_x, world_y, world_z, facing_units, pitch, roll]` for the
    /// player actor. `facing_units` is the engine heading (`render_26`, PSX
    /// 12-bit; `0` = travelling `+Z`); the world coords are the raw retail
    /// frame (`+Y` down). `pitch` / `roll` are the player's `+0x24` / `+0x28`
    /// tilt in 12-bit units (`World::player_draw_tilt`, the native window's
    /// player matrix): non-zero, the page composes `Rx * Ry * Rz` as it does
    /// for a tilted NPC.
    pub fn player_transform(&self) -> Vec<f32> {
        // The drawn root (`World::field_draw_root`): one game frame behind
        // under the smooth field actors, the native window's player matrix.
        let Some(((p, heading), tilt)) = self.scene_host.host().and_then(|h| {
            let slot = h.world.player_actor_slot? as usize;
            Some((h.world.field_draw_root(slot)?, h.world.player_draw_tilt()))
        }) else {
            return vec![0.0; 6];
        };
        vec![
            p[0],
            p[1],
            p[2],
            heading,
            f32::from(tilt.0),
            f32::from(tilt.1),
        ]
    }

    /// Camera-occlusion fade **visibility gate**: is the player completely
    /// hidden from `eye` by the static scene geometry? Ray-casts the
    /// 5-point body cross of `engine_core::field_occlusion` (the same
    /// kernel the native play-window runs) against the scene's occluder
    /// set. `eye_*` are RAW retail Y-down world coordinates - the page's
    /// draw frame is Y-up, so `play-app.js` negates its `_eye()` Y on the
    /// way in. `false` when no scene / player / occluders exist, so a
    /// partially visible character (or an unprovable one) never fades.
    pub fn field_player_occluded(&self, eye_x: f32, eye_y: f32, eye_z: f32) -> bool {
        self.field_occluding_draws(eye_x, eye_y, eye_z).is_some()
    }

    /// [`Self::field_player_occluded`] with the draws that hide the player:
    /// `Some` with every static draw on one of the gate's eye-to-body
    /// segments when the player is completely hidden
    /// (`FieldOccluders::occluding_draws_where`, the kernel the native
    /// window asks), `None` otherwise.
    pub(crate) fn field_occluding_draws(
        &self,
        eye_x: f32,
        eye_y: f32,
        eye_z: f32,
    ) -> Option<legaia_engine_scene::field_occlusion::FadeDraws> {
        let f = self.field.as_ref()?;
        let h = self.scene_host.host()?;
        // Body centre: the one kernel the native gate samples
        // (`field_occlusion::player_body_centre` - the floor tier under the
        // actor lifted half a character height). This page used to rebuild
        // it here with its own copy of the half-height constant.
        let centre = legaia_engine_screens::field_occlusion::player_body_centre(&h.world)?;
        // Only what this frame draws can hide the player: the crop and the
        // actor cull drop static draws per frame (the shared
        // `field_view_window::OccluderGate` the native window builds).
        // The fade never arms under the `F3` vantage, so the crop is the
        // follow camera's.
        let cells = self.field_view_cells_now(false);
        let gate = legaia_engine_world_views::field_view_window::OccluderGate::new(
            &h.world,
            cells.as_ref(),
        );
        f.occluders
            .occluding_draws_where([eye_x, eye_y, eye_z], centre, |d| gate.drawn(d))
    }

    /// The camera-occlusion fade's **per-draw mask** for this frame, as the
    /// last [`Self::play_occlusion_fade`] left it: one byte per static draw,
    /// the terrain draws ([`Self::field_terrain_slots`]) then the placements
    /// ([`Self::field_placement_slots`]), `0` = solid, else the hole the
    /// fade opens in it (`field_occlusion::FadeHole`: `1` the wide circle in
    /// a wall, `2` the character and a rim in a mesh with ground in it).
    /// **Empty** while no fade is staged.
    ///
    /// Only a draw that stands between the eye and the player opens up
    /// (`field_occlusion::FadeDraws`, keyed by list and object-grid cell -
    /// the key the native window tests per draw); a wall beside or behind
    /// the player stays solid however near the lens it is. The page stages
    /// the rest of the environment, the walk ground included, as solid
    /// (`u_occl_allow == 2`).
    pub fn field_occlusion_fade_draws(&self) -> Vec<u8> {
        use legaia_engine_scene::field_occlusion::{
            OCCLUDER_LIST_PLACEMENTS, OCCLUDER_LIST_TERRAIN,
        };
        let fade = self.occl_fade.draws();
        let Some(f) = self.field.as_ref().filter(|_| !fade.is_empty()) else {
            return Vec::new();
        };
        let terrain = f.terrain.iter().map(|d| {
            fade.hole(OCCLUDER_LIST_TERRAIN, d.cell)
                .map_or(0, |h| h as u8)
        });
        let placed = f.placements.iter().map(|d| {
            fade.hole(OCCLUDER_LIST_PLACEMENTS, d.cell)
                .map_or(0, |h| h as u8)
        });
        terrain.chain(placed).collect()
    }

    /// The player's op-`4C 81` draw tint, `[r, g, b, ir0]`, or empty while
    /// the player draws untinted (`World::player_draw_tint`, the native
    /// window's player cue).
    pub fn play_player_tint(&self) -> Vec<f32> {
        self.scene_host
            .host()
            .and_then(|h| h.world.player_draw_tint())
            .map(|(colour, blend)| {
                let (far, ir0) = legaia_engine_field::object_tint::tint_cue(colour, blend);
                vec![far[0], far[1], far[2], ir0]
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod player_tilt_tests {
    use crate::runtime::LegaiaRuntime;

    /// `player_transform`'s pitch / roll lanes are the player's `+0x24` /
    /// `+0x28` (`World::player_draw_tilt`, which the native window's player
    /// matrix composes too): zero on an untilted player, the live angles in
    /// 12-bit units once a script tilts it.
    #[test]
    fn player_transform_carries_the_players_tilt() {
        let Some(bytes) = std::env::var("LEGAIA_DISC_BIN")
            .ok()
            .and_then(|p| std::fs::read(p).ok())
        else {
            eprintln!("LEGAIA_DISC_BIN unset - skipping");
            return;
        };
        let mut rt = LegaiaRuntime::new();
        rt.load_disc(bytes, String::new()).expect("disc loads");
        rt.enter_field("town01").expect("enter town01");
        let pt = rt.player_transform();
        assert_eq!(pt.len(), 6);
        assert_eq!((pt[4], pt[5]), (0.0, 0.0));
        let w = rt.world_mut();
        let slot = usize::from(w.player_actor_slot.expect("a player"));
        w.actors[slot].move_state.render_24 = -0x200;
        w.actors[slot].move_state.render_28 = 0x100;
        let pt = rt.player_transform();
        assert_eq!((pt[4], pt[5]), (3584.0, 256.0));
    }
}
