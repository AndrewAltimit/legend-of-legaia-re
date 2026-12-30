//! The battle actors' exports: per-actor mesh buffers, transforms, poses and
//! the after-image ghosts.

use super::*;

/// A battle facing `+0x46` as a Y rotation in radians (glam's
/// `from_rotation_y` sense: `+Z` turns onto `(sin f, cos f)`, the direction
/// the root-motion drive moves the actor).
#[wasm_bindgen]
impl LegaiaRuntime {
    /// Number of bound battle actor meshes (monsters + party).
    pub fn play_battle_actor_count(&self) -> u32 {
        self.battle_render
            .as_ref()
            .map(|b| b.actors.len() as u32)
            .unwrap_or(0)
    }

    pub fn play_battle_actor_positions(&self, i: u32) -> Vec<f32> {
        self.battle_render
            .as_ref()
            .and_then(|b| b.actors.get(i as usize))
            .map(|a| a.mesh.positions())
            .unwrap_or_default()
    }

    pub fn play_battle_actor_uvs(&self, i: u32) -> Vec<u8> {
        self.battle_render
            .as_ref()
            .and_then(|b| b.actors.get(i as usize))
            .map(|a| a.mesh.uvs())
            .unwrap_or_default()
    }

    pub fn play_battle_actor_cba_tsb(&self, i: u32) -> Vec<u16> {
        self.battle_render
            .as_ref()
            .and_then(|b| b.actors.get(i as usize))
            .map(|a| a.mesh.cba_tsb())
            .unwrap_or_default()
    }

    /// Battle mesh `i`'s triangles in the order this frame's draw links them:
    /// a swapped-in variant stands in its channel, not where its object is
    /// stored (`battle_draws::battle_object_draw_order`). The page sends them
    /// again when [`Self::play_battle_actor_index_key`] moves.
    pub fn play_battle_actor_indices(&self, i: u32) -> Vec<u32> {
        let Some(a) = self
            .battle_render
            .as_ref()
            .and_then(|b| b.actors.get(i as usize))
        else {
            return Vec::new();
        };
        let mut indices = a.mesh.mesh.indices.clone();
        if let Some(channels) = self.battle_actor_channels(a) {
            legaia_engine_world_views::battle_draws::order_by_channel(
                &mut indices,
                &a.object_ids,
                &channels,
            );
        }
        indices
    }

    /// Names the order [`Self::play_battle_actor_indices`] is in: `0` for the
    /// stored one.
    pub fn play_battle_actor_index_key(&self, i: u32) -> u32 {
        self.battle_render
            .as_ref()
            .and_then(|b| b.actors.get(i as usize))
            .and_then(|a| self.battle_actor_channels(a))
            .map_or(0, |ch| {
                ch.iter()
                    .fold(1u32, |k, &c| k.wrapping_mul(31).wrapping_add(c))
                    .max(1)
            })
    }

    /// Whether bound actor `i` draws through the table renderer this frame
    /// (`battle_draws::battle_actor_table_rendered`, its node's `+0x42`
    /// raised): the page then binds [`Self::play_battle_actor_fan_indices`]
    /// in place of [`Self::play_battle_actor_indices`], as the native window
    /// re-cuts the posed mesh.
    pub fn play_battle_actor_table_rendered(&self, i: u32) -> bool {
        let (Some(br), Some(host)) = (self.battle_render.as_ref(), self.scene_host.host()) else {
            return false;
        };
        br.actors.get(i as usize).is_some_and(|a| {
            legaia_engine_world_views::battle_draws::battle_actor_table_rendered(
                &host.world,
                a.actor_idx,
            )
        })
    }

    /// [`Self::play_battle_actor_indices`] with every quad fanned from its
    /// first corner, as the table renderer `FUN_8002735C` links it
    /// (`legaia_tmd::mesh::fan_quads_from_first_corner`): one entry per
    /// corner, naming the bound mesh's vertex. The page draws the corners
    /// de-indexed, so each triangle stands as its own primitive.
    pub fn play_battle_actor_fan_indices(&self, i: u32) -> Vec<u32> {
        let mut idx = self.play_battle_actor_indices(i);
        legaia_tmd::mesh::fan_quads_from_first_corner(&mut idx, |v| v);
        idx
    }

    /// Per-vertex `[r, g, b, 255]` packet colours of one bound actor mesh.
    /// Without this the combatants drew at the raw texel while the backdrop
    /// carried its modulation, so the party read brighter than the arena.
    pub fn play_battle_actor_flat_rgba(&self, i: u32) -> Vec<u8> {
        self.battle_render
            .as_ref()
            .and_then(|b| b.actors.get(i as usize))
            .map(|a| a.mesh.flat.clone())
            .unwrap_or_default()
    }

    /// [`Self::play_battle_actor_flat_rgba`] as the mesh's after-image ghosts
    /// draw it: their word takes handler bank 2, so each primitive is flat in
    /// its first corner's colour
    /// (`battle_body_blend::apply_flat_bank_rgba`, the native window's
    /// `build_battle_ghost_uploads`).
    ///
    /// A light-source row's shade holds the ghost's own colour word, which the
    /// stream uploaded once a fight cannot: it takes a neutral body's ghost's,
    /// and [`Self::play_battle_actor_ghost_lit_rgba`] replaces it for a drawn
    /// ghost.
    pub fn play_battle_actor_ghost_rgba(&self, i: u32) -> Vec<u8> {
        self.ghost_rgba(
            i,
            [0x80 - legaia_engine_battle::battle_afterimage::GHOST_COLOR_DECAY; 3],
        )
    }

    /// Ghost `g` of battle actor `i`'s packet colours with its light-source
    /// rows shaded under that ghost's own word, as the native window's
    /// `build_battle_ghost_uploads` shades them. Empty for a body without such
    /// a row, a ghost that is not active and one the shatter renderer draws.
    pub fn play_battle_actor_ghost_lit_rgba(&self, i: u32, g: u32) -> Vec<u8> {
        let (Some(br), Some(host)) = (self.battle_render.as_ref(), self.scene_host.host()) else {
            return Vec::new();
        };
        let Some((actor_idx, src)) = br.actor_color_src(i as usize) else {
            return Vec::new();
        };
        if !legaia_tmd::mesh::has_lit_rows(&src.0, &src.1) {
            return Vec::new();
        }
        legaia_engine_world_views::battle_draws::battle_ghost_draws(&host.world)
            .into_iter()
            .filter(|d| d.actor_slot as usize == actor_idx)
            .nth(g as usize)
            .filter(|d| d.shatter.is_none())
            .map(|d| self.ghost_rgba(i, d.color))
            .unwrap_or_default()
    }

    /// Per-vertex TMD object ids (the pose rig); empty = the upload is
    /// statically posed and must not be re-posed.
    pub fn play_battle_actor_object_ids(&self, i: u32) -> Vec<u32> {
        self.battle_render
            .as_ref()
            .and_then(|b| b.actors.get(i as usize))
            .map(|a| a.object_ids.clone())
            .unwrap_or_default()
    }

    /// Live world transforms of every battle actor mesh, flattened
    /// `[x, y, z, yaw, active]` per actor in mesh order. Positions
    /// are RAW battle world units - the page multiplies by
    /// [`Self::play_battle_world_scale`] (retail composes the same 4x on
    /// the actor camera). `yaw` is the live battle facing `+0x46` in
    /// radians, `f / 4096 * TAU` about Y - the angle that turns a mesh's
    /// rest `+Z` onto the actor's travel direction `(sin f, cos f)`. Every
    /// mesh rests facing `+Z`, so a seated monster's `0x800` is the
    /// half-turn toward the party and a fleeing party's `0x800` turns its
    /// back on the fight.
    ///
    /// `active` is the draw gate: it also carries the summon band's hide
    /// (`+0x21C = 0xFF` over a zero colour word,
    /// `World::battle_body_hidden`): every party seat and living monster is
    /// off screen while the creature performs; and retail's
    /// per-body battle draw verdict ([`Self::battle_draw_plan`]: the
    /// `FUN_800480D8` colour-word / grey gate over the `FUN_8004A908` tint,
    /// plus the dispatcher's near-plane reject) - the browser twin of the
    /// native draw loop's skips.
    pub fn play_battle_actor_transforms(&self) -> Vec<f32> {
        let (Some(br), Some(host)) = (self.battle_render.as_ref(), self.scene_host.host()) else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(br.actors.len() * 5);
        for a in &br.actors {
            // The drawn root (`World::battle_draw_root`): under the smooth
            // camera it rides the camera's phase, the native window's
            // `actor_model` twin.
            match host
                .world
                .actors
                .get(a.actor_idx)
                .zip(host.world.battle_draw_root(a.actor_idx))
            {
                Some((actor, (pos, facing))) => out.extend_from_slice(&[
                    pos[0],
                    pos[1],
                    pos[2],
                    facing / 4096.0 * std::f32::consts::TAU,
                    if actor.active
                        && !host.world.battle_body_hidden(a.actor_idx)
                        && !host.world.battle_body_on_lens(a.actor_idx)
                        && self.battle_draw_plan(a.actor_idx).is_none_or(|p| p.drawn)
                    {
                        1.0
                    } else {
                        0.0
                    },
                ]),
                None => out.extend_from_slice(&[0.0; 5]),
            }
        }
        out
    }

    /// Per battle actor (mesh order, as [`Self::play_battle_actor_transforms`])
    /// its seat in the fight, which orders its primitives inside an
    /// ordering-table entry (`camera_frame::battle_body_link_rank`).
    pub fn play_battle_actor_seats(&self) -> Vec<u32> {
        let Some(br) = self.battle_render.as_ref() else {
            return Vec::new();
        };
        br.actors.iter().map(|a| a.actor_idx as u32).collect()
    }

    /// Per battle actor (mesh order, as [`Self::play_battle_actor_transforms`])
    /// the body's roll `+0x48` in radians (`BattleActor::render_roll`), `0`
    /// for every body a cast module has not tipped. The page multiplies a
    /// non-zero roll onto the placement model on the mesh side - the native
    /// window's `actor_model` twin.
    pub fn play_battle_actor_rolls(&self) -> Vec<f32> {
        let (Some(br), Some(host)) = (self.battle_render.as_ref(), self.scene_host.host()) else {
            return Vec::new();
        };
        br.actors
            .iter()
            .map(|a| {
                host.world
                    .actors
                    .get(a.actor_idx)
                    .map_or(0.0, |actor| actor.battle.render_roll_radians())
            })
            .collect()
    }

    /// Per battle actor (mesh order, as [`Self::play_battle_actor_transforms`])
    /// the body's pitch `+0x44` in radians (`BattleActor::render_pitch`), `0`
    /// for every body a cast module has not turned. The page composes a
    /// non-zero pitch as `Rx(-pitch)` about the body's origin, outside the
    /// facing - the native window's `actor_model` twin.
    pub fn play_battle_actor_pitches(&self) -> Vec<f32> {
        let (Some(br), Some(host)) = (self.battle_render.as_ref(), self.scene_host.host()) else {
            return Vec::new();
        };
        br.actors
            .iter()
            .map(|a| {
                host.world
                    .actors
                    .get(a.actor_idx)
                    .map_or(0.0, |actor| actor.battle.render_pitch_radians())
            })
            .collect()
    }

    /// Battle actor `i`'s corners placed where the GTE puts them under PSX
    /// mode (`legaia_render_kernels::gte::ActorGtePlace::battle` through the
    /// drawn camera, the native window's battle placement), in the battle's
    /// world-scaled Y-up render frame, flat `[x, y, z, ...]`: `base` /
    /// `object_ids` the page's object-local rig (either half). The page
    /// draws the answer under the identity model. Empty for a body the
    /// placement leaves on the `f32` skin (no clip playing, a shatter) or
    /// outside a fight. A floor-clipped body draws under
    /// `play_battle_actor_placed_floor_clips`.
    pub fn play_battle_actor_exact_positions(
        &self,
        i: u32,
        base: &[f32],
        object_ids: &[u32],
    ) -> Vec<f32> {
        let Some((pose, pos, angles, scale, bones)) = self.battle_actor_exact_inputs(i) else {
            return Vec::new();
        };
        let place = legaia_render_kernels::gte::ActorGtePlace::battle(&pose);
        let gte = place.bones_at(pos, angles, scale, bones);
        let corners: Vec<[f32; 3]> = base.as_chunks::<3>().0.to_vec();
        place.place_vertices(&gte, &corners, object_ids)
    }

    /// [`Self::play_battle_actor_exact_positions`]' stamp for actor `i`
    /// (`ExactStamps`): the same non-zero number on every frame whose
    /// placement inputs (camera, root, angles, scale, pose) equal the last
    /// frame's that asked, so the page keeps the corners it placed from the
    /// same rig; `0` where the placement answers empty.
    pub fn play_battle_actor_exact_stamp(&mut self, i: u32) -> u32 {
        let mut key = crate::play::exact_actors::ExactKey::default();
        {
            let Some((pose, pos, angles, scale, bones)) = self.battle_actor_exact_inputs(i) else {
                return 0;
            };
            key.battle_pose(&pose)
                .floats(&pos)
                .words(&angles.map(u32::from))
                .floats(&[scale])
                .bones(bones);
        }
        self.exact_stamps.stamp(i, key)
    }

    /// Battle actor `i`'s current pose: 6 `i32` per part
    /// (`[tx, ty, tz, rx, ry, rz]`, absolute PSX 4096-unit angles) - the
    /// live `pose_frame` the engine's battle-animation tick maintains, or
    /// the build-time rest pose until the first battle tick lands. Empty =
    /// draw the uploaded geometry as-is.
    pub fn play_battle_actor_pose(&self, i: u32) -> Vec<i32> {
        let Some(br) = self.battle_render.as_ref() else {
            return Vec::new();
        };
        let Some(a) = br.actors.get(i as usize) else {
            return Vec::new();
        };
        if a.object_ids.is_empty() {
            return Vec::new();
        }
        // The drawn pose (`World::battle_draw_pose_frame`): under the smooth
        // camera the parts step on the camera's phase, as the native
        // window's posed overrides do.
        let host = self.scene_host.host();
        let lerped = host.and_then(|h| h.world.battle_draw_pose_frame(a.actor_idx));
        if let Some(pose) = lerped.or_else(|| {
            host.and_then(|h| h.world.actors.get(a.actor_idx))
                .and_then(|actor| actor.pose_frame.as_ref())
        }) && !pose.bone_outputs.is_empty()
        {
            let mut out = Vec::with_capacity(pose.bone_outputs.len() * 6);
            for (t, r) in &pose.bone_outputs {
                out.extend_from_slice(&[
                    t[0] as i32,
                    t[1] as i32,
                    t[2] as i32,
                    r[0] as i32,
                    r[1] as i32,
                    r[2] as i32,
                ]);
            }
            return out;
        }
        a.rest_pose.clone()
    }

    /// Battle actor `i`'s **hidden objects** this frame, as TMD object
    /// indices: the objects its per-channel model table does not name for
    /// the playing stream's channels (`legaia_engine_world_views::battle_draws::battle_live_drawn_objects` -
    /// the draw pass `FUN_80048A08` after the mesh-variant swap
    /// `FUN_8004CCD4`). The page collapses their vertices after posing.
    /// A monster or a summon creature draws the playing stream's channels
    /// over its identity table (`battle_drawn_objects`); empty for a fallback
    /// form - every object draws. The native window's twin masks the TMD in
    /// `build_posed_actor_overrides`.
    pub fn play_battle_actor_hidden(&self, i: u32) -> Vec<u32> {
        let (Some(br), Some(host)) = (self.battle_render.as_ref(), self.scene_host.host()) else {
            return Vec::new();
        };
        let Some(a) = br.actors.get(i as usize) else {
            return Vec::new();
        };
        if a.object_ids.is_empty() {
            return Vec::new();
        }
        let n_objects = a.object_ids.iter().max().map_or(0, |&m| m as usize + 1);
        legaia_engine_world_views::battle_draws::battle_drawn_objects(
            &host.world,
            a.actor_idx,
            n_objects,
        )
        .map(|d| legaia_engine_battle::battle_attach_swap::hidden_objects(&d))
        .unwrap_or_default()
    }

    /// Battle actor `i`'s object-local positions with the playing clip's
    /// morph lanes blended in (`World::battle_morphed_tmd`, the port of
    /// `FUN_800495C8`'s blend before the draw), index-aligned with
    /// [`Self::play_battle_actor_positions`]: the page poses these instead
    /// of the uploaded rest positions this frame. Empty while no lane is
    /// active (the rest positions stand), or for a body with no morph source.
    pub fn play_battle_actor_morph(&self, i: u32) -> Vec<f32> {
        let Some(a) = self
            .battle_render
            .as_ref()
            .and_then(|b| b.actors.get(i as usize))
        else {
            return Vec::new();
        };
        let Some(src) = a.morph_src.as_ref() else {
            return Vec::new();
        };
        let Some(host) = self.scene_host.host() else {
            return Vec::new();
        };
        let Some(tmd) = host.world.battle_morphed_tmd(a.actor_idx, &src.0) else {
            return Vec::new();
        };
        let positions: Vec<f32> = legaia_tmd::mesh::tmd_to_vram_mesh(&tmd, &src.1)
            .positions
            .iter()
            .flatten()
            .copied()
            .collect();
        // The upload is `battle_render_mesh`'s, the same builder over the
        // same prims; a length mismatch would mis-pose every vertex.
        if positions.len() != a.mesh.mesh.positions.len() * 3 {
            return Vec::new();
        }
        positions
    }

    /// Ghost `g` of battle actor `i`'s object-local positions with that
    /// ghost frame's clip morph blended in
    /// (`World::battle_ghost_morphed_tmd`: the after-image walk's draw
    /// blends the lanes at the ghost's own entry and cursor), in the
    /// [`Self::play_battle_actor_morph`] shape. Empty when the ghost's frame
    /// held no active lane, so the page poses the rest positions.
    pub fn play_battle_actor_ghost_morph(&self, i: u32, g: u32) -> Vec<f32> {
        let (Some(br), Some(host)) = (self.battle_render.as_ref(), self.scene_host.host()) else {
            return Vec::new();
        };
        let Some(a) = br.actors.get(i as usize) else {
            return Vec::new();
        };
        let Some(src) = a.morph_src.as_ref() else {
            return Vec::new();
        };
        let draws = legaia_engine_world_views::battle_draws::battle_ghost_draws(&host.world);
        let Some(d) = draws
            .iter()
            .filter(|d| d.actor_slot as usize == a.actor_idx)
            .nth(g as usize)
        else {
            return Vec::new();
        };
        let Some(tmd) = host
            .world
            .battle_ghost_morphed_tmd(a.actor_idx, &d.morphs, &src.0)
        else {
            return Vec::new();
        };
        let positions: Vec<f32> = legaia_tmd::mesh::tmd_to_vram_mesh(&tmd, &src.1)
            .positions
            .iter()
            .flatten()
            .copied()
            .collect();
        if positions.len() != a.mesh.mesh.positions.len() * 3 {
            return Vec::new();
        }
        positions
    }

    /// Battle actor `i`'s body broken by the shatter renderer this frame
    /// (its `+0x1BA` word, `BattleActorDrawPlan::shatter`; kernel
    /// `legaia_render_kernels::shatter`, the native window's shattered
    /// override too): one object-local position per **index** of the bound
    /// mesh ([`Self::play_battle_actor_indices`]), so corner `k` keeps vertex
    /// `indices[k]`'s UV, colour and bone. The page poses these with the
    /// live pose and draws them de-indexed, both sides. Empty while the body
    /// is whole, or for a statically-posed upload (no bone ids to pose by).
    pub fn play_battle_actor_shatter(&self, i: u32) -> Vec<f32> {
        let Some(a) = self
            .battle_render
            .as_ref()
            .and_then(|b| b.actors.get(i as usize))
        else {
            return Vec::new();
        };
        if a.object_ids.is_empty() {
            return Vec::new();
        }
        let Some(input) = self.battle_draw_plan(a.actor_idx).and_then(|p| p.shatter) else {
            return Vec::new();
        };
        // A sweep row measures each object in the pose the page draws it in
        // ([`Self::play_battle_actor_pose`]) through the body's view map, as
        // the native override does.
        let view = self.battle_shatter_view(a.actor_idx);
        let bones = shatter_bones(&self.play_battle_actor_pose(i));
        let m = &a.mesh.mesh;
        let positions = self.shatter_positions(i, &m.positions);
        let mut corners =
            shatter_corners(&positions, &m.indices, &a.object_ids, &input, &bones, &view);
        // The native window's depth window on a clean frame's shards.
        if let Some(eye) = self.scene_host.host().and_then(|h| {
            legaia_engine_world_views::battle_draws::battle_shard_eyes(
                &h.world,
                a.actor_idx,
                &self.battle_cam_pose(),
                &bones,
                (&positions, &m.indices, &a.object_ids),
                &input,
                |o| legaia_render_kernels::shatter::bone_sweep_frame(&bones, o, true, &view),
            )
        }) {
            legaia_render_kernels::shatter::collapse_unlinked_shards(&mut corners, &eye);
        }
        corners.into_flattened()
    }

    /// [`Self::play_battle_actor_shatter`]'s corners placed where the GTE puts
    /// them under PSX mode, in the world-scaled Y-up render frame
    /// [`Self::play_battle_actor_exact_positions`] answers in: each shard
    /// corner through the object's own registers, the native window's
    /// `shatter_vram_mesh_placed`. Empty for a whole body, or where the
    /// placement has no pose for an object.
    pub fn play_battle_actor_shatter_exact(&self, i: u32) -> Vec<f32> {
        use legaia_render_kernels::shatter::{gte_sweep_frame, shard_eye_point};
        let Some(a) = self
            .battle_render
            .as_ref()
            .and_then(|b| b.actors.get(i as usize))
            .filter(|a| !a.object_ids.is_empty())
        else {
            return Vec::new();
        };
        let Some(input) = self.battle_draw_plan(a.actor_idx).and_then(|p| p.shatter) else {
            return Vec::new();
        };
        let Some((pose, pos, angles, scale, bones)) = self.battle_body_exact_inputs(a.actor_idx)
        else {
            return Vec::new();
        };
        let place = legaia_render_kernels::gte::ActorGtePlace::battle(&pose);
        let gte = place.bones_at(pos, angles, scale, bones);
        if a.object_ids.iter().any(|&o| o as usize >= gte.len()) {
            return Vec::new();
        }
        let node_t = place.eye_translation(pos);
        legaia_render_kernels::shatter::shatter_corners_placed(
            &self.shatter_positions(i, &a.mesh.mesh.positions),
            &a.mesh.mesh.indices,
            &a.object_ids,
            &input,
            |o| gte_sweep_frame(&gte[o as usize], node_t),
            |o, v, off| shard_eye_point(&gte[o as usize], v, off),
            |e| place.world_of_eye(e),
        )
        .into_flattened()
    }

    /// Ghost `g` of battle actor `i` broken by the shatter renderer
    /// (`BattleGhostDraw::shatter`: the after-image walk re-draws through
    /// the node, whose `+0x7A` routes every object to `FUN_80029888`), in
    /// the [`Self::play_battle_actor_shatter`] shape: one object-local corner
    /// per index of the bound mesh, swept at the ghost's own pose
    /// ([`Self::play_battle_actor_ghost_pose`]) over the ghost frame's
    /// morphed positions, as the native window's ghost pass builds it. The
    /// page poses these with the ghost pose and draws them de-indexed in the
    /// ghost's place. Empty while the body is whole or the ghost is not
    /// active.
    pub fn play_battle_actor_ghost_shatter(&self, i: u32, g: u32) -> Vec<f32> {
        let (Some(br), Some(host)) = (self.battle_render.as_ref(), self.scene_host.host()) else {
            return Vec::new();
        };
        let Some(a) = br.actors.get(i as usize) else {
            return Vec::new();
        };
        if a.object_ids.is_empty() {
            return Vec::new();
        }
        let Some(input) = legaia_engine_world_views::battle_draws::battle_ghost_draws(&host.world)
            .into_iter()
            .filter(|d| d.actor_slot as usize == a.actor_idx)
            .nth(g as usize)
            .and_then(|d| d.shatter)
        else {
            return Vec::new();
        };
        let morph = self.play_battle_actor_ghost_morph(i, g);
        let positions: Vec<[f32; 3]> = if morph.len() == a.mesh.mesh.positions.len() * 3 {
            morph.as_chunks::<3>().0.to_vec()
        } else {
            a.mesh.mesh.positions.clone()
        };
        let view = self.battle_shatter_view(a.actor_idx);
        shatter_corners(
            &positions,
            &a.mesh.mesh.indices,
            &a.object_ids,
            &input,
            &shatter_bones(&self.play_battle_actor_ghost_pose(i, g)),
            &view,
        )
        .into_flattened()
    }

    /// [`Self::play_battle_actor_ghost_shatter`]'s corners placed where the
    /// GTE puts them under PSX mode, in the
    /// [`Self::play_battle_actor_shatter_exact`] shape and frame: each shard
    /// corner through the object's own registers at the ghost's ring position
    /// and pose, as the native window's ghost pass places it. Empty where the
    /// ghost is whole or not active, or the placement has no pose for an
    /// object.
    pub fn play_battle_actor_ghost_shatter_exact(&self, i: u32, g: u32) -> Vec<f32> {
        use legaia_render_kernels::shatter::{gte_sweep_frame, shard_eye_point};
        let (Some(br), Some(host)) = (self.battle_render.as_ref(), self.scene_host.host()) else {
            return Vec::new();
        };
        let Some(a) = br
            .actors
            .get(i as usize)
            .filter(|a| !a.object_ids.is_empty())
        else {
            return Vec::new();
        };
        let draws = legaia_engine_world_views::battle_draws::battle_ghost_draws(&host.world);
        let Some((d, input)) = draws
            .iter()
            .filter(|d| d.actor_slot as usize == a.actor_idx)
            .nth(g as usize)
            .and_then(|d| Some((d, d.shatter.as_ref()?)))
        else {
            return Vec::new();
        };
        let Some((_, angles, scale)) =
            legaia_engine_world_views::battle_draws::battle_body_gte_inputs(
                &host.world,
                a.actor_idx,
            )
        else {
            return Vec::new();
        };
        let place = legaia_render_kernels::gte::ActorGtePlace::battle(&self.battle_cam_pose());
        let pos = d.pos.map(|c| c as f32);
        let gte = place.bones_at(pos, angles, scale, &d.pose.bone_outputs);
        if a.object_ids.iter().any(|&o| o as usize >= gte.len()) {
            return Vec::new();
        }
        let morph = self.play_battle_actor_ghost_morph(i, g);
        let morphed = morph.as_chunks::<3>().0;
        let positions = if morphed.len() == a.mesh.mesh.positions.len() {
            morphed
        } else {
            &a.mesh.mesh.positions[..]
        };
        let node_t = place.eye_translation(pos);
        legaia_render_kernels::shatter::shatter_corners_placed(
            positions,
            &a.mesh.mesh.indices,
            &a.object_ids,
            input,
            |o| gte_sweep_frame(&gte[o as usize], node_t),
            |o, v, off| shard_eye_point(&gte[o as usize], v, off),
            |e| place.world_of_eye(e),
        )
        .into_flattened()
    }

    /// Battle actor `i`'s **arts after-image ghosts** this frame - the
    /// browser seat of the retail walk `FUN_80049348`
    /// (`legaia_engine_battle::battle_afterimage`; the plan comes from the
    /// shared `legaia_engine_world_views::battle_draws::battle_ghost_draws`). Seven `f32` per ghost:
    /// `[world_x, world_y, world_z, r, g, b, k]` - the position in the
    /// placement frame (`battle_afterimage::placement_pos`, height negated),
    /// which the page places as it stands - with RGB normalized `0..1`
    /// (the page draws each ghost flat-coloured additive via its cue
    /// override) and `k` the eye-push scale factor: the position is already
    /// pushed to `eye + k * (pos - eye)` and the page multiplies its draw
    /// scale by `k`, which together is retail's deeper-OT-bucket ordering
    /// under a depth buffer (see
    /// `legaia_engine_battle::battle_afterimage::ghost_eye_push_scale` - the
    /// screen silhouette is unchanged, the body's opaque depth wins where
    /// they overlap). The matching pose is
    /// [`Self::play_battle_actor_ghost_pose`]. Empty outside a
    /// SpecialStarter dash / non-idle monster clip.
    pub fn play_battle_actor_ghosts(&self, i: u32) -> Vec<f32> {
        use legaia_engine_battle::battle_afterimage as ai;
        let (Some(br), Some(host)) = (self.battle_render.as_ref(), self.scene_host.host()) else {
            return Vec::new();
        };
        let Some(a) = br.actors.get(i as usize) else {
            return Vec::new();
        };
        // The eye of the page's own vp (aspect only shapes the projection
        // rows, not the centre of projection). The vp's input space is the
        // page's scaled placement space, so the eye comes back scaled - the
        // ghost push runs in raw actor units.
        let pose = self.battle_cam_pose();
        let vp = legaia_engine_camera::projection::battle_vp(&pose, BATTLE_WORLD_SCALE, 4.0 / 3.0);
        let eye_raw = ai::camera_eye_from_vp(&vp).map(|e| e.map(|c| c / BATTLE_WORLD_SCALE));
        // Positions in the placement frame (`T(F pos)`,
        // `battle_afterimage::placement_pos`) - the frame the eye comes
        // back in and the page places them in.
        let body = host
            .world
            .battle_draw_root(a.actor_idx)
            .map(|(p, _)| ai::placement_pos(p));
        let mut out = Vec::new();
        for g in legaia_engine_world_views::battle_draws::battle_ghost_draws(&host.world) {
            // A shattering body's ghost breaks up with it: the page draws
            // it from [`Self::play_battle_actor_ghost_shatter`].
            if g.actor_slot as usize != a.actor_idx {
                continue;
            }
            let gpos = ai::placement_pos([g.pos[0] as f32, g.pos[1] as f32, g.pos[2] as f32]);
            let (pos, k) = match (eye_raw, body) {
                (Some(e), Some(b)) => {
                    let k = ai::ghost_eye_push_scale(e, gpos, b, ai::GHOST_EYE_PUSH_MARGIN);
                    (
                        [
                            e[0] + k * (gpos[0] - e[0]),
                            e[1] + k * (gpos[1] - e[1]),
                            e[2] + k * (gpos[2] - e[2]),
                        ],
                        k,
                    )
                }
                _ => (gpos, 1.0),
            };
            out.extend_from_slice(&[
                pos[0],
                pos[1],
                pos[2],
                f32::from(g.color[0]) / 255.0,
                f32::from(g.color[1]) / 255.0,
                f32::from(g.color[2]) / 255.0,
                k,
            ]);
        }
        out
    }

    /// Ghost `g` of battle actor `i`'s hidden objects - the ghost's own
    /// re-run of the mesh-variant swap (`FUN_80049348` -> `FUN_8004CCD4`),
    /// in the [`Self::play_battle_actor_hidden`] shape.
    pub fn play_battle_actor_ghost_hidden(&self, i: u32, g: u32) -> Vec<u32> {
        let (Some(br), Some(host)) = (self.battle_render.as_ref(), self.scene_host.host()) else {
            return Vec::new();
        };
        let Some(a) = br.actors.get(i as usize) else {
            return Vec::new();
        };
        let n_objects = a.object_ids.iter().max().map_or(0, |&m| m as usize + 1);
        legaia_engine_world_views::battle_draws::battle_ghost_draws(&host.world)
            .into_iter()
            .filter(|d| d.actor_slot as usize == a.actor_idx)
            .nth(g as usize)
            .and_then(|d| d.drawn_objects(n_objects))
            .map(|d| legaia_engine_battle::battle_attach_swap::hidden_objects(&d))
            .unwrap_or_default()
    }

    /// Ghost `g` of battle actor `i`'s own position in the placement frame
    /// (`battle_afterimage::placement_pos`), with no eye push: the place a
    /// PSX-mode frame draws it, by link twenty buckets behind its corners
    /// (`DRAW_ORDER_FAR_BUCKETS`, the walk's `0x50`-byte table offset at
    /// `FUN_80048A08` `0x80048E7C`), as the native window does. Empty when
    /// the ghost is not active.
    pub fn play_battle_actor_ghost_link_pos(&self, i: u32, g: u32) -> Vec<f32> {
        use legaia_engine_battle::battle_afterimage as ai;
        let (Some(br), Some(host)) = (self.battle_render.as_ref(), self.scene_host.host()) else {
            return Vec::new();
        };
        let Some(a) = br.actors.get(i as usize) else {
            return Vec::new();
        };
        legaia_engine_world_views::battle_draws::battle_ghost_draws(&host.world)
            .iter()
            .filter(|d| d.actor_slot as usize == a.actor_idx)
            .nth(g as usize)
            .map(|d| {
                ai::placement_pos([d.pos[0] as f32, d.pos[1] as f32, d.pos[2] as f32]).to_vec()
            })
            .unwrap_or_default()
    }

    /// Ghost `g` of battle actor `i`'s NCLIP word, in
    /// `TmdRenderer.setNclipCull`'s encoding (the page's placement
    /// `nclip`): the shared `BattleGhostDraw::nclip_mode`, single-sided as
    /// the walk's draw word leaves it - the native window stages the same
    /// word per draw. `0` (the frame's word) when the ghost is not active.
    pub fn play_battle_actor_ghost_nclip(&self, i: u32, g: u32) -> u32 {
        let (Some(br), Some(host)) = (self.battle_render.as_ref(), self.scene_host.host()) else {
            return 0;
        };
        let Some(a) = br.actors.get(i as usize) else {
            return 0;
        };
        legaia_engine_world_views::battle_draws::battle_ghost_draws(&host.world)
            .iter()
            .filter(|d| d.actor_slot as usize == a.actor_idx)
            .nth(g as usize)
            .map_or(0, |d| d.nclip_mode())
    }

    /// Ghost `g` of battle actor `i`'s corners placed where the GTE puts
    /// them under PSX mode, in the [`Self::play_battle_actor_exact_positions`]
    /// shape: `base` the ghost's object-local rig (morphed or not). The walk
    /// `FUN_80049348` re-runs the body's draw `FUN_80048A08` on the live
    /// node with only its position, cursor and clip record swapped, so the
    /// placement is the body's (its rotation trio `+0x24..+0x28` and `+0x72`
    /// scale, `battle_body_gte_inputs`) at the ghost's ring position and
    /// pose - the native window's ghost placement. Empty when the ghost is
    /// not active, shatters, or its body stays on the `f32` skin.
    pub fn play_battle_actor_ghost_exact_positions(
        &self,
        i: u32,
        g: u32,
        base: &[f32],
        object_ids: &[u32],
    ) -> Vec<f32> {
        let (Some(br), Some(host)) = (self.battle_render.as_ref(), self.scene_host.host()) else {
            return Vec::new();
        };
        let Some(a) = br.actors.get(i as usize) else {
            return Vec::new();
        };
        if host.world.mode != legaia_engine_mode::mode::SceneMode::Battle {
            return Vec::new();
        }
        let draws = legaia_engine_world_views::battle_draws::battle_ghost_draws(&host.world);
        let Some(d) = draws
            .iter()
            .filter(|d| d.actor_slot as usize == a.actor_idx)
            .nth(g as usize)
            .filter(|d| d.shatter.is_none() && !d.pose.bone_outputs.is_empty())
        else {
            return Vec::new();
        };
        let Some((_, angles, scale)) =
            legaia_engine_world_views::battle_draws::battle_body_gte_inputs(
                &host.world,
                a.actor_idx,
            )
        else {
            return Vec::new();
        };
        let place = legaia_render_kernels::gte::ActorGtePlace::battle(&self.battle_cam_pose());
        let gte = place.bones_at(d.pos.map(|c| c as f32), angles, scale, &d.pose.bone_outputs);
        let corners: Vec<[f32; 3]> = base.as_chunks::<3>().0.to_vec();
        place.place_vertices(&gte, &corners, object_ids)
    }

    /// Ghost `g` of battle actor `i`'s pose, in the
    /// [`Self::play_battle_actor_pose`] shape (6 `i32` per part). Empty when
    /// the ghost is not active this frame.
    pub fn play_battle_actor_ghost_pose(&self, i: u32, g: u32) -> Vec<i32> {
        let (Some(br), Some(host)) = (self.battle_render.as_ref(), self.scene_host.host()) else {
            return Vec::new();
        };
        let Some(a) = br.actors.get(i as usize) else {
            return Vec::new();
        };
        let draws = legaia_engine_world_views::battle_draws::battle_ghost_draws(&host.world);
        let Some(d) = draws
            .iter()
            .filter(|d| d.actor_slot as usize == a.actor_idx)
            .nth(g as usize)
        else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(d.pose.bone_outputs.len() * 6);
        for (t, r) in &d.pose.bone_outputs {
            out.extend_from_slice(&[
                t[0] as i32,
                t[1] as i32,
                t[2] as i32,
                r[0] as i32,
                r[1] as i32,
                r[2] as i32,
            ]);
        }
        out
    }
}

/// The page's six-`i32`-a-part pose shape as the shatter kernel's bones.
fn shatter_bones(pose: &[i32]) -> Vec<legaia_render_kernels::shatter::BonePose> {
    pose.as_chunks::<6>()
        .0
        .iter()
        .map(|p| {
            (
                [p[0] as i16, p[1] as i16, p[2] as i16],
                [p[3] as i16, p[4] as i16, p[5] as i16],
            )
        })
        .collect()
}

/// The shatter renderer's object-local corners of a bound mesh, one per
/// index: each object swept by the deformation row through the body's view
/// map at the pose `bones`, as the native window's shattered override builds
/// them (`legaia_render_kernels::shatter`).
fn shatter_corners(
    positions: &[[f32; 3]],
    indices: &[u32],
    object_ids: &[u32],
    input: &legaia_render_kernels::shatter::ShatterInput,
    bones: &[legaia_render_kernels::shatter::BonePose],
    view: &[[f32; 3]; 3],
) -> Vec<[f32; 3]> {
    legaia_render_kernels::shatter::shatter_local_triangles(
        positions,
        indices,
        object_ids,
        input,
        |o| legaia_render_kernels::shatter::bone_sweep_frame(bones, o, true, view),
    )
}

/// A battle body's placement inputs: `(camera, pos, angles, scale, bones)`.
pub(crate) type BattleExact<'a> = (
    legaia_engine_camera::projection::BattleCamPose,
    [f32; 3],
    [u16; 3],
    f32,
    &'a [([i16; 3], [i16; 3])],
);

impl LegaiaRuntime {
    /// The local positions the shatter renderer takes battle actor `i`'s
    /// triangles from: `rest`, with the playing clip's morph lanes blended in
    /// where one is active ([`Self::play_battle_actor_morph`]). Retail blends
    /// them ahead of either renderer (`jal 0x800495C8` at `0x80048A7C`, the
    /// shatter's call at `0x80048FC0`).
    fn shatter_positions(&self, i: u32, rest: &[[f32; 3]]) -> Vec<[f32; 3]> {
        let morph = self.play_battle_actor_morph(i);
        if morph.len() == rest.len() * 3 {
            morph.as_chunks::<3>().0.to_vec()
        } else {
            rest.to_vec()
        }
    }
}

impl LegaiaRuntime {
    /// The channel each object of `a` is drawn in when that is not the stored
    /// order (`battle_draws::battle_object_draw_order`).
    fn battle_actor_channels(&self, a: &super::BattleActorRender) -> Option<Vec<u32>> {
        let host = self.scene_host.host()?;
        let n_objects = a.object_ids.iter().max().map_or(0, |&m| m as usize + 1);
        legaia_engine_world_views::battle_draws::battle_object_draw_order(
            &host.world,
            a.actor_idx,
            n_objects,
        )
    }

    /// Everything [`Self::play_battle_actor_exact_positions`] places actor
    /// `i` from: `(camera, pos, angles, scale, bones)`; `None` where it
    /// answers empty (no fight, a shatter, no clip).
    pub(crate) fn battle_actor_exact_inputs(&self, i: u32) -> Option<BattleExact<'_>> {
        let a = self.battle_render.as_ref()?.actors.get(i as usize)?;
        if self
            .battle_draw_plan(a.actor_idx)
            .is_some_and(|p| p.shatter.is_some())
        {
            return None;
        }
        self.battle_body_exact_inputs(a.actor_idx)
    }

    /// [`Self::battle_actor_exact_inputs`] of actor slot `actor_idx`, whole or
    /// shattering.
    fn battle_body_exact_inputs(&self, actor_idx: usize) -> Option<BattleExact<'_>> {
        let host = self.scene_host.host()?;
        if host.world.mode != legaia_engine_mode::mode::SceneMode::Battle {
            return None;
        }
        // A floor-clipped body is placed too: the page stages its clip in
        // the placed space (`play_battle_actor_placed_floor_clips`), as the
        // native window does.
        let (pos, angles, scale) = legaia_engine_world_views::battle_draws::battle_body_gte_inputs(
            &host.world,
            actor_idx,
        )?;
        let pose = host
            .world
            .battle_draw_pose_frame(actor_idx)
            .or_else(|| {
                host.world
                    .actors
                    .get(actor_idx)
                    .and_then(|x| x.pose_frame.as_ref())
            })
            .filter(|p| !p.bone_outputs.is_empty())?;
        Some((
            self.battle_cam_pose(),
            pos,
            angles,
            scale,
            &pose.bone_outputs,
        ))
    }
}

impl LegaiaRuntime {
    /// Battle mesh `i`'s packet colours on the flat handler bank, its
    /// light-source rows shaded under `word`.
    fn ghost_rgba(&self, i: u32, word: [u8; 3]) -> Vec<u8> {
        let mut out = self
            .battle_render
            .as_ref()
            .and_then(|b| b.actors.get(i as usize))
            .map(|a| {
                let mut out = a.mesh.flat.clone();
                legaia_engine_battle::battle_body_blend::apply_flat_bank_rgba(
                    out.as_chunks_mut::<4>().0,
                    &a.mesh.mesh.indices,
                );
                out
            })
            .unwrap_or_default();
        self.shade_lit_rows(i, word, &mut out);
        out
    }
}
