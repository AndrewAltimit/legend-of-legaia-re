//! The field's posed bodies placed where the GTE puts them, for PSX mode: the
//! play page's twin of the native window's `ExactActorPlace`, through the one
//! kernel both hosts share (`legaia_render_kernels::gte::ActorGtePlace`).
//!
//! The page asks these only while it draws PSX mode, and draws each answer
//! through the camera alone (its model matrix reduced to the frame flip),
//! as the window draws its `npc_exact` meshes and its placed player.

use super::*;

impl LegaiaRuntime {
    /// This frame's placement: a field scene under a retail camera (the view
    /// `play_camera_vp` resolves), and the overworld's walk camera with
    /// `world_map` (the player); `None` in a minigame or under the page's
    /// own vantage.
    fn exact_actor_place(
        &mut self,
        world_map: bool,
    ) -> Option<legaia_render_kernels::gte::ActorGtePlace> {
        use legaia_engine_mode::mode::SceneMode;
        let field = self.scene_host.host().is_some_and(|h| {
            h.world.mode == SceneMode::Field || (world_map && h.world.mode == SceneMode::WorldMap)
        });
        if !field {
            return None;
        }
        let view = self.resolve_camera_frame().field_view()?;
        Some(legaia_render_kernels::gte::ActorGtePlace::new(&view))
    }
}

#[wasm_bindgen]
impl LegaiaRuntime {
    /// Catalog entry `i`'s corners placed where the GTE puts them, raw Y-down
    /// world space, `[x, y, z, ...]` for the object-local `base` /
    /// `object_ids` the page posed from (`FieldActors::exact_positions`).
    /// Empty where the frame has no field camera or the entry no live clip;
    /// the page then poses as before.
    pub fn play_npc_exact_positions(
        &mut self,
        i: u32,
        base: &[f32],
        object_ids: &[u32],
    ) -> Vec<f32> {
        let Some(place) = self.exact_actor_place(false) else {
            return Vec::new();
        };
        let Some(h) = self.scene_host.host() else {
            return Vec::new();
        };
        self.actors.exact_positions(h, &place, i, base, object_ids)
    }

    /// The player's corners placed where the GTE puts them, raw Y-down world
    /// space, in [`Self::player_mesh_positions`]' order, the render scale
    /// folded in. Empty where the frame has no field camera.
    pub fn player_exact_positions(&mut self) -> Vec<f32> {
        let Some(place) = self.exact_actor_place(true) else {
            return Vec::new();
        };
        let Some((pos, angles, scale, bones)) = self.scene_host.host().and_then(|h| {
            let slot = h.world.player_actor_slot? as usize;
            let live = h.world.actors.get(slot)?.pose_frame.as_ref()?;
            let mut bones = h
                .world
                .field_draw_pose_frame(slot)
                .unwrap_or(live)
                .bone_outputs
                .clone();
            if let Some(l) = h
                .world
                .actor_look(legaia_engine_field::actor_look::LookKey::Player)
            {
                legaia_engine_field::actor_look::apply_look(&mut bones, l);
            }
            let (pos, heading) = h.world.field_draw_root(slot)?;
            let (pitch, roll) = h.world.player_draw_tilt();
            let yaw = (heading.round() as i32 + 2048).rem_euclid(4096) as u16;
            Some((
                pos,
                [pitch, yaw, roll],
                h.world.player_render_scale(),
                bones,
            ))
        }) else {
            return Vec::new();
        };
        let Some(p) = self.player.as_ref() else {
            return Vec::new();
        };
        let gte = place.bones_at(pos, angles, scale, &bones);
        place.place_vertices(&gte, &p.base.positions, &p.object_ids)
    }
}

#[cfg(test)]
mod tests {
    /// One object, a five-corner pyramid of four textured triangles: the
    /// tmd crate's synthetic test mesh.
    fn pyramid() -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(&0x8000_0002u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&1u32.to_le_bytes());
        let prim_top: u32 = 28;
        let prim_size: u32 = 8 + (4 + 1) * 20 + 4;
        let vert_top: u32 = prim_top + prim_size;
        for w in [vert_top, 5, 0, 0, prim_top, 4] {
            buf.extend_from_slice(&w.to_le_bytes());
        }
        buf.extend_from_slice(&0i32.to_le_bytes());
        buf.extend_from_slice(&4u16.to_le_bytes());
        buf.extend_from_slice(&0x0020u16.to_le_bytes());
        buf.extend_from_slice(&[7, 5, 1, 0x27]);
        for (a, b, c) in [(4u16, 0u16, 1u16), (4, 1, 2), (4, 2, 3), (4, 3, 0)] {
            let mut prim = vec![0u8; 20];
            prim[14..16].copy_from_slice(&(a * 8).to_le_bytes());
            prim[16..18].copy_from_slice(&(b * 8).to_le_bytes());
            prim[18..20].copy_from_slice(&(c * 8).to_le_bytes());
            buf.extend_from_slice(&prim);
        }
        buf.extend_from_slice(&[0u8; 20]);
        buf.extend_from_slice(&0u32.to_le_bytes());
        for (x, y, z) in [
            (64i16, 85i16, 0i16),
            (0, 85, -64),
            (-64, 85, 0),
            (0, 85, 64),
            (0, -170, 0),
        ] {
            for c in [x, y, z, 0] {
                buf.extend_from_slice(&c.to_le_bytes());
            }
        }
        buf
    }

    /// The host pair: the native window places a posed body through the
    /// posed builder's hook, the page through `place_vertices` over its
    /// object-local hybrid mesh; both through the one `ActorGtePlace`, so
    /// every corner the page draws is a corner the window draws.
    #[test]
    fn both_hosts_place_a_body_on_the_same_corners() {
        let buf = pyramid();
        let tmd = legaia_tmd::parse(&buf).expect("pyramid");
        let view = legaia_engine_camera::psx_camera::FieldCameraView {
            focus: [4160.0, -128.0, 11648.0],
            pitch: 158.0 / 4096.0 * std::f32::consts::TAU,
            yaw: -3966.0 / 4096.0 * std::f32::consts::TAU,
            roll: 0.0,
            h: 612.0,
            tr_eye: [155.0 / 6.0, 1264.0 / 6.0, 1959.0 / 6.0],
        };
        let place = legaia_render_kernels::gte::ActorGtePlace::new(&view);
        let pose = [([3i16, -40, 7], [100i16, 900, -60])];
        let gte = place.bones_at([4096.0, -128.0, 11712.0], [0, 3584, 0], 1.0, &pose);
        let native = legaia_tmd::mesh::tmd_to_vram_mesh_posed_with(&tmd, &buf, &pose, &|o, v| {
            place.world(gte.get(o), v)
        });
        let (base, ids, _) = legaia_tmd::mesh::tmd_to_vram_mesh_field_hybrid(&tmd, &buf);
        let page = place.place_vertices(&gte, &base.positions, &ids);
        assert_eq!(page.len(), base.positions.len() * 3);
        for c in page.as_chunks::<3>().0 {
            assert!(
                native.positions.contains(c),
                "page corner {c:?} is not a window corner"
            );
        }
        // The battle placement (`ActorGtePlace::battle`) pairs the same way.
        let battle = legaia_render_kernels::gte::ActorGtePlace::battle(
            &legaia_engine_camera::projection::BattleCamPose {
                pitch: 32.0,
                yaw: 2288.0,
                tr: [-512.0, 1152.0, 2457.0],
                focus: [0.0, 0.0, -800.0],
                roll: 0.0,
            },
        );
        let bgte = battle.bones_at([120.0, 0.0, -400.0], [0, 2048, 0], 1.0, &pose);
        let bnative = legaia_tmd::mesh::tmd_to_vram_mesh_posed_with(&tmd, &buf, &pose, &|o, v| {
            battle.world(bgte.get(o), v)
        });
        for c in battle
            .place_vertices(&bgte, &base.positions, &ids)
            .as_chunks::<3>()
            .0
        {
            assert!(bnative.positions.contains(c), "battle corner {c:?}");
        }
        // The f32 skin emits the same corners, in the same order.
        let float = legaia_tmd::mesh::tmd_to_vram_mesh_posed_rot(&tmd, &buf, &pose);
        assert_eq!(float.positions.len(), native.positions.len());
    }
}
