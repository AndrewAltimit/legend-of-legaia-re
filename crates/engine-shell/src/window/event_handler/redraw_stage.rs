//! The redraw's render-state staging, mesh-upload drains and per-frame
//! skinning - the steps of the render block that run before the draw lists
//! borrow the uploaded meshes.
//!
//! Each step re-borrows the renderer itself: the render block only enters
//! when the renderer, the scene VRAM and the font atlas are all present.

use super::super::*;
use super::redraw_passes::CutsceneCam;

/// What [`PlayWindowApp::stage_frame_render_state`] resolved for the frame.
pub(super) struct FrameView {
    /// Surface size in pixels.
    pub w: u32,
    pub h: u32,
    /// The scene camera (view-projection) this frame draws with.
    pub cam: Mat4,
    /// The frame is the world map's.
    pub in_world_map: bool,
}

/// One arts after-image ghost this frame draws: the body's mesh at a
/// historical pose, uploaded textured with the ghost word's blend.
pub(super) struct BattleGhostUpload {
    /// The actor slot it trails.
    pub seat: usize,
    pub mesh: UploadedVramMesh,
    /// The body's untextured prims at the ghost's pose, under the same word.
    pub color_mesh: Option<UploadedColorMesh>,
    pub model: Mat4,
    /// The ghost's historical position and the live body's, for the eye push.
    pub ghost_pos: [f32; 3],
    pub body_pos: [f32; 3],
    /// The ghost colour word's RGB - the DPCS far colour at full weight.
    pub color: [u8; 3],
    /// The ghost's NCLIP word (`BattleGhostDraw::nclip_mode`): single-sided,
    /// as the walk's draw word leaves it.
    pub nclip: u32,
    /// The mesh stands where the GTE puts it (PSX mode, as the live body's):
    /// world space already, drawn through the camera alone.
    pub exact: bool,
    /// Broken by the shatter renderer (`BattleGhostDraw::shatter`), whose
    /// cue takes the walk's weight as stored (`battle_afterimage::ghost_ir0`).
    pub shattered: bool,
}

/// The frame's skinned and re-posed meshes, owned by the frame.
pub(super) struct PosedFrame {
    pub posed_overrides: Vec<Option<UploadedVramMesh>>,
    pub player_color_posed: Option<UploadedColorMesh>,
    /// The field player's posed halves stand where the GTE puts them, in
    /// world space (`ExactActorPlace`): drawn through the camera alone.
    pub player_exact: bool,
    /// Those halves are clipped already, as the table renderer clips a raised
    /// body (`battle_draws::field_player_table_clip`): no clip and no winding
    /// test of the draw's own.
    pub player_clipped: bool,
    /// Each battle body's untextured half this frame, by actor slot
    /// (`build_battle_body_color_meshes`).
    pub battle_color_posed: Vec<Option<UploadedColorMesh>>,
    /// Per actor slot: its `battle_color_posed` half stands where the GTE
    /// puts it, in the battle's world-scaled render frame (`ActorGtePlace::battle`).
    pub battle_color_exact: Vec<bool>,
    /// Per actor slot: its `posed_overrides` mesh stands where the GTE puts
    /// it (the field player, a PSX-mode battle body): drawn through the
    /// camera alone.
    pub posed_exact: Vec<bool>,
    pub battle_ghost_uploads: Vec<BattleGhostUpload>,
    /// The posed props.
    pub posed_prop_baked_v: Vec<PosedPropFrame<usize>>,
    pub posed_prop_baked_c: Vec<PosedPropFrame<usize>>,
    pub posed_prop_live_v: Vec<PosedPropFrame<UploadedVramMesh>>,
    pub posed_prop_live_c: Vec<PosedPropFrame<UploadedColorMesh>>,
    /// The key of each placed NPC's clip pose this redraw shows, the key
    /// into `npc_pose_cache`.
    pub npc_frames: Vec<legaia_engine_field::field_anim::NpcPoseKey>,
    /// This frame's broken-up mesh halves of every placed NPC whose op-`43
    /// 07` deformation is running (`World::field_npc_shatter`), keyed by
    /// placement slot; drawn in place of the posed or rest halves.
    pub npc_shattered: std::collections::HashMap<u8, NpcPosedHalves>,
    /// The same for the placed objects (`World::object_shatters`), keyed by
    /// the draw's object key.
    pub object_shattered: std::collections::HashMap<usize, NpcPosedHalves>,
    /// The other netplay players in this scene: posed leader meshes and
    /// their model matrices.
    pub remote_avatars: Vec<(UploadedVramMesh, Option<UploadedColorMesh>, Mat4)>,
    /// A field prop hunt's disguised hiders: `(meshes index, model)`.
    pub remote_props: Vec<(usize, Mat4)>,
}

impl PlayWindowApp {
    /// Stage the renderer's per-frame state: the stage viewport, the caption
    /// atlas, the colour grade and depth cue, the NCLIP / curvature /
    /// near-reject knobs, the scene camera, the volumetric fog, the lighting
    /// mood and scene lights, and the camera-occlusion fade.
    pub(super) fn stage_frame_render_state(
        &mut self,
        cutscene_cam: Option<CutsceneCam>,
    ) -> FrameView {
        // The display this frame draws (the slot machine's hi-res mode on
        // the faithful raster): the target follows it before anything is
        // laid out against the target's size.
        let display_w = self.screen_display_w();
        self.fit_frame_target();
        let r = self
            .win
            .renderer
            .as_ref()
            .expect("render gate: renderer present");
        r.set_texel_ties(!self.retail_session());
        let (w, h) = r.surface_size();
        // The 3D pass draws into the 2D stage rect at the stage's 4:3,
        // so it lines up with every stage-anchored draw at any window
        // size (`scene_viewport_for`); the browser canvas is a stage.
        // Widescreen widens the 3D rect about the stage, horizontal-plus
        // (`view_frame`); the screen primitives keep the stage column.
        let (scene_viewport, aspect) = self.frame_scene_rect(w, h, cutscene_cam.is_some());
        let r = self
            .win
            .renderer
            .as_ref()
            .expect("render gate: renderer present");
        r.set_screen_display_width(display_w);
        // The field ripple's row warp (`World::field_ripple_rows`), under
        // the frame's screen layers; off the boot UI's own frames.
        // `LEGAIA_DIAG_NO_FIELD_RIPPLE=1` draws the frame unwarped (an A/B
        // switch for the ripple's measurements).
        r.set_field_ripple(
            if self.boot_ui.is_active() || std::env::var_os("LEGAIA_DIAG_NO_FIELD_RIPPLE").is_some()
            {
                None
            } else {
                self.session.host.world.field_ripple_rows()
            },
        );
        r.set_screen_display_height(self.screen_display_h());
        if display_w > 320 {
            // The target is the display: no stage column inside it.
            r.set_scene_viewport(None);
            r.set_stage_viewport(None);
        } else {
            r.set_scene_viewport(scene_viewport);
            r.set_stage_viewport(super::super::geometry::stage_viewport_for(w, h));
        }
        self.stage_grade_and_cull(r, cutscene_cam);
        // World-map mode frames the loaded map with the
        // controller-driven camera (azimuth / zoom / pan); an active
        // in-engine cutscene (opdeene opening prologue) frames the
        // cutscene's executed op-0x45 camera target; every other mode
        // uses the orbit camera. A race run on a kingdom overworld draws the
        // overworld under its stage (`World::shows_overworld`).
        let in_world_map = self.session.host.world.shows_overworld();
        let cam = self.compute_scene_camera(aspect, in_world_map, cutscene_cam);
        // The volumetric ground-fog enhancement (`render-kernels::fog_volume`,
        // `F9` / `--no-volumetric-fog`): the engine's bank for this tick,
        // drawn after the 3D scene and before the HUD. Its space is the
        // field's retail Y-down world (`cam` already carries the field
        // frame's Y negation) or the raw battle stage (the stage model's
        // scale + Y-flip). Staged every frame; `None` stages nothing.
        self.stage_fog_volume(r, cam, in_world_map);
        self.stage_scene_lights(r, cam);
        self.stage_occlusion_fade(r, cam, cutscene_cam);
        FrameView {
            w,
            h,
            cam,
            in_world_map,
        }
    }

    /// Upload the meshes queued for this frame: the tile-board actors, the
    /// spawn-record actors' `tmd_ref` meshes and the morph-weight actors'
    /// re-blended meshes.
    pub(super) fn drain_frame_mesh_uploads(&mut self) {
        let r = self
            .win
            .renderer
            .as_ref()
            .expect("render gate: renderer present");
        // Drain queued spawn slots: build a VRAM mesh from each
        // actor's `tmd_ref` (global-pool TMD that the field-VM
        // 0x4C 0xD8 host hook installed) and append it to
        // `self.meshes` / `self.scene_tmd_data`, then bind
        // `actor.tmd_binding` to the new mesh index so the
        // draws iteration below picks it up. Idempotent: if
        // the actor already has a binding (e.g. an earlier
        // pass already uploaded), the spawn is skipped.
        // Tile-board tile actors: the board install spawns them through
        // `World::spawn_field_actor` directly (no `ActorSpawned` event),
        // so no drain entry ever queues their template meshes. Scan the
        // board draw list and queue each resolved-template slot once per
        // install; an earlier board in the same scene may have left the
        // slot in `drained_spawn_slots` with its binding since cleared by
        // the despawn, so drop it from the drained set to let the drain
        // below re-upload. Cleared on teardown (empty draw list) so a
        // later board's re-used slots re-queue.
        {
            let world = &self.session.host.world;
            if world.board.draw_list.is_empty() {
                self.tile_slots_queued.clear();
            } else {
                for slot in
                    legaia_engine_world_views::tile_board::tile_actor_slots_needing_mesh(world)
                {
                    if self.tile_slots_queued.insert(slot) {
                        self.drained_spawn_slots.remove(&slot);
                        self.pending_dynamic_mesh_slots.push(slot);
                    }
                }
            }
        }
        let pending = std::mem::take(&mut self.pending_dynamic_mesh_slots);
        for slot in pending {
            let actor = match self.session.host.world.actors.get(slot as usize) {
                Some(a) => a,
                None => continue,
            };
            // Idempotence is tracked per-slot, NOT by "already has
            // a binding": `upload_assets` naively pre-binds every
            // actor K -> scene TMD slot K, and the player's spawn
            // (its `tmd_ref` = the real character mesh from the
            // global pool) must override that placeholder or the
            // player renders as whatever scene mesh happened to
            // share its slot index (usually invisible).
            if self.drained_spawn_slots.contains(&slot) {
                continue;
            }
            let Some(gtmd) = actor.tmd_ref.as_ref().map(std::sync::Arc::clone) else {
                continue;
            };
            let vmesh = legaia_tmd::mesh::tmd_to_vram_mesh(&gtmd.tmd, &gtmd.raw);
            if vmesh.indices.is_empty() {
                log::warn!("play-window: spawn slot {slot} has TMD with 0 indices; skipping");
                continue;
            }
            match r.upload_vram_mesh(
                &vmesh.positions,
                &vmesh.uvs,
                &vmesh.cba_tsb,
                &vmesh.normals,
                &vmesh.colors,
                &vmesh.indices,
            ) {
                Ok(m) => {
                    let new_idx = self.meshes.len();
                    self.meshes.push(m);
                    self.scene_tmd_data
                        .push((gtmd.tmd.clone().into(), gtmd.raw.clone().into()));
                    self.session.host.world.actors[slot as usize].tmd_binding = Some(new_idx);
                    self.drained_spawn_slots.insert(slot);
                    log::info!("play-window: spawn slot {slot} -> mesh slot {new_idx}");
                }
                Err(e) => log::warn!("spawn mesh upload: {e:#}"),
            }
        }
        // Morph-weight actors (the same `0x4C 0xD8` allocator, seated by
        // `World::spawn_morph_weight_actor`): re-pose and re-upload each
        // one every frame. Retail re-blends in the handler call itself
        // (`FUN_8002174C` restores the `+0x90` rest pose and re-applies
        // the deltas at the live `+0x6E` weight before every draw), and
        // the envelope is a ping-pong ramp that moves on every frame, so
        // there is no frame where a cached upload would still be current.
        // The blend is the engine's - `World::morph_weight_posed_tmd` is
        // the one kernel, shared with the browser play page.
        for (slot, _weight) in self.session.host.world.morph_weight_actor_weights() {
            let Some(mesh_idx) = self
                .session
                .host
                .world
                .actors
                .get(slot as usize)
                .and_then(|a| a.tmd_binding)
            else {
                continue;
            };
            let Some((posed, raw, _)) = self
                .session
                .host
                .world
                .morph_weight_posed_tmd(slot as usize)
            else {
                continue;
            };
            // The environment's own mesh build (`EnvMeshPrep::build`) over the
            // posed vertices: the VRAM filter, the coplanar resolution and the
            // emissive tags are all per-mesh and the blend moves none of them
            // out of true.
            let mut cmesh = legaia_tmd::mesh::tmd_to_color_mesh(&posed, &raw);
            let mut vmesh = match self.cpu_vram_base.as_ref() {
                Some(vram) => {
                    legaia_tmd::mesh::tmd_to_vram_mesh_filtered_lit_vertices(
                        &posed,
                        &raw,
                        |cba, tsb, uvs| vram.prim_has_texture_data(cba, tsb, uvs),
                    )
                    .0
                }
                None => legaia_tmd::mesh::tmd_to_vram_mesh(&posed, &raw),
            };
            let _ = legaia_tmd::mesh::resolve_hybrid(&mut vmesh, &mut cmesh);
            if let Some(vram) = self.cpu_vram_base.as_ref() {
                let _ = legaia_render_kernels::scene_lighting::tag_emissive_meshes(
                    &raw, &mut vmesh, &mut cmesh, vram,
                );
            }
            if vmesh.indices.is_empty() {
                continue;
            }
            // Retail blends in place: the actor's `+0x48` is the resident TMD
            // itself, so every environment instance of that model draws the
            // blend. The engine's scene meshes are separate uploads of the same
            // bytes, and each takes the posed mesh. The actor's own binding
            // counts only once the drain above has uploaded it: until then it
            // is `upload_assets`' placeholder, some other model's mesh.
            let rest = self
                .session
                .host
                .world
                .actors
                .get(slot as usize)
                .and_then(|a| a.tmd_ref.as_ref())
                .map(std::sync::Arc::clone);
            let own = self.drained_spawn_slots.contains(&slot).then_some(mesh_idx);
            let targets: Vec<usize> = own
                .into_iter()
                .chain(
                    self.scene_tmd_data
                        .iter()
                        .enumerate()
                        .filter_map(|(i, (_, b))| {
                            (i != mesh_idx && rest.as_ref().is_some_and(|g| *g.raw == **b))
                                .then_some(i)
                        }),
                )
                .collect();
            for target in targets {
                match r.upload_vram_mesh(
                    &vmesh.positions,
                    &vmesh.uvs,
                    &vmesh.cba_tsb,
                    &vmesh.normals,
                    &vmesh.colors,
                    &vmesh.indices,
                ) {
                    Ok(m) => {
                        if let Some(entry) = self.meshes.get_mut(target) {
                            *entry = m;
                            self.env_mesh_slots.forget(target);
                        }
                    }
                    Err(e) => log::warn!("morph mesh upload: {e:#}"),
                }
            }
        }
    }

    /// Per-frame skinning: the posed actors, the arts ghosts, the posed
    /// props, the VDF / NPC morph uploads and the placed NPCs' clip poses
    /// (memoised in `npc_pose_cache`).
    pub(super) fn pose_frame_meshes(
        &mut self,
        field_morph_rebuilds: Vec<field_render::prop_animation::MorphedSlotMesh>,
        npc_morph_rebuilds: Vec<(
            u8,
            Option<(legaia_tmd::mesh::VramMesh, legaia_tmd::mesh::ColorMesh)>,
        )>,
    ) -> PosedFrame {
        let r = self
            .win
            .renderer
            .as_ref()
            .expect("render gate: renderer present");
        // DEBUG affordance, not a player surface: `LEGAIA_DEBUG_SHATTER=<v>`
        // stamps `<v>` onto every seated monster's `+0x1BA` shatter word each
        // redraw - and, in the field, onto every placed NPC's `+0x7A` over a
        // debug deformation row whose flag word is `LEGAIA_DEBUG_SHATTER_FLAGS`
        // (default `0`) - so the shatter renderer can be looked at without
        // driving a Zenoir cast to its arm 12 or a scene to its op `43 07`.
        // Unset, nothing changes.
        if let Some(v) = std::env::var("LEGAIA_DEBUG_SHATTER")
            .ok()
            .and_then(|v| v.trim().parse::<u16>().ok())
        {
            let w = &mut self.session.host.world;
            for (slot, _, _) in w.battle_monster_slots() {
                if let Some(a) = w.actors.get_mut(slot) {
                    a.battle.shatter = v;
                }
            }
            if w.mode == legaia_engine_mode::mode::SceneMode::Field {
                const DEBUG_ROW: u8 = 0xFE;
                let flags = std::env::var("LEGAIA_DEBUG_SHATTER_FLAGS")
                    .ok()
                    .and_then(|f| f.trim().parse::<u32>().ok())
                    .unwrap_or(0);
                w.npcs.face_rows.insert(
                    DEBUG_ROW,
                    legaia_engine_core::world::FieldFaceRow {
                        offset: [0; 4],
                        flags,
                    },
                );
                let slots: Vec<u8> = self.field_npc_draws.iter().map(|d| d.slot).collect();
                for slot in slots {
                    w.npcs.faces.insert(slot, (DEBUG_ROW, v as i16));
                }
            }
        }
        // For each active actor with a tmd_binding and a current
        // pose_frame, regenerate and re-upload the posed mesh.
        // posed_overrides[slot] replaces the slot's meshes[tmd_binding] when present.
        let (posed_overrides, player_color_posed, player_exact, player_clipped, posed_exact) =
            self.build_posed_actor_overrides(r);
        let (battle_color_posed, battle_color_exact) = self.build_battle_body_color_meshes(r);
        // Arts after-image ghosts: the actor's mesh at rate-scheduled
        // historical poses, flat-coloured additive (retail FUN_80049348;
        // kernel `engine-battle::battle_afterimage`). Empty outside a
        // battle / outside a SpecialStarter dash.
        let battle_ghost_uploads = self.build_battle_ghost_uploads(r);
        legaia_engine_render::profile::mark("pose:actor");
        // Placed props posed at their live clip frame: the ones resting on
        // frame 0 keep the baked rest mesh, the ones mid-swing get rebuilt.
        let (posed_prop_baked_v, posed_prop_baked_c, posed_prop_live_v, posed_prop_live_c) =
            self.posed_prop_frame_draws(r);
        legaia_engine_render::profile::mark("pose:prop");
        // The other netplay players in this scene (`window::netplay`).
        let remote_avatars = self.build_remote_avatar_draws(r);
        let remote_props = self.remote_prop_draws();
        // VDF vertex morphs: upload this frame's rebuilt morph meshes;
        // the draw loops below substitute them for the static uploads
        // (`field_morph_live` - the `FUN_8001C604` render substitution).
        let color_halves = field_morph_rebuilds.iter().filter_map(|m| m.color.as_ref());
        // A morph moves corners and keeps every primitive, so a morphed half
        // links where its rest mesh does.
        let rest_walk = |rest: &[UploadedVramMesh], at: usize, m: &legaia_tmd::mesh::VramMesh| {
            rest.get(at).and_then(|u| u.link_walk_of(m.indices.len()))
        };
        for (at, cmesh) in color_halves {
            if let Some(m) = upload_morphed_color(r, cmesh, self.color_meshes.get(*at)) {
                self.field_morph_color_live.insert(*at, m);
            }
        }
        let textured_halves = field_morph_rebuilds
            .iter()
            .filter_map(|m| m.textured.as_ref());
        for (mesh_idx, vmesh) in textured_halves {
            if let Ok(m) = r.upload_vram_mesh_linked(
                &vmesh.positions,
                &vmesh.uvs,
                &vmesh.cba_tsb,
                &vmesh.normals,
                &vmesh.colors,
                &vmesh.indices,
                rest_walk(&self.meshes, *mesh_idx, vmesh),
                &[],
            ) {
                self.field_morph_live.insert(*mesh_idx, m);
                if let Some(d) = self.draw_census.as_mut() {
                    d.morph.insert(
                        *mesh_idx,
                        legaia_engine_system::draw_census::MeshCensus::from_mesh(
                            &vmesh.positions,
                            &vmesh.cba_tsb,
                            &vmesh.colors,
                            &vmesh.indices,
                        ),
                    );
                }
            }
        }
        // The per-object meshes of shared morph slots (`field_morph_sig`):
        // this frame's new lane sets, then drop the ones no object draws.
        for (sig, halves) in self.pending_object_morphs.drain(..) {
            if let Some((at, cmesh)) = &halves.color
                && let Some(m) = upload_morphed_color(r, cmesh, self.color_meshes.get(*at))
            {
                self.field_morph_color_sig.insert((*at, sig), m);
            }
            let Some((at, vmesh)) = halves.textured else {
                continue;
            };
            if let Ok(m) = r.upload_vram_mesh_linked(
                &vmesh.positions,
                &vmesh.uvs,
                &vmesh.cba_tsb,
                &vmesh.normals,
                &vmesh.colors,
                &vmesh.indices,
                rest_walk(&self.meshes, at, &vmesh),
                &[],
            ) {
                self.field_morph_sig.insert((at, sig), m);
            }
        }
        if !self.field_morph_sig.is_empty() {
            let used = &self.field_morph_obj;
            self.field_morph_sig.retain(|&(mesh_idx, sig), _| {
                used.iter().any(|(&(_, m), &s)| m == mesh_idx && s == sig)
            });
        }
        if !self.field_morph_color_sig.is_empty() {
            let used = &self.field_morph_color_obj;
            self.field_morph_color_sig.retain(|&(mesh_idx, sig), _| {
                used.iter().any(|(&(_, m), &s)| m == mesh_idx && s == sig)
            });
        }
        for (slot, halves) in npc_morph_rebuilds {
            let Some((vmesh, cmesh)) = halves else {
                self.npc_morph_static.remove(&slot);
                continue;
            };
            let vm = (!vmesh.indices.is_empty())
                .then(|| {
                    r.upload_vram_mesh(
                        &vmesh.positions,
                        &vmesh.uvs,
                        &vmesh.cba_tsb,
                        &vmesh.normals,
                        &vmesh.colors,
                        &vmesh.indices,
                    )
                    .ok()
                })
                .flatten();
            let cm = (!cmesh.is_empty())
                .then(|| upload_color_half(r, &cmesh))
                .flatten();
            self.npc_morph_static.insert(slot, (vm, cm));
        }

        let npc_frames = self.pose_npc_clips();
        self.pose_field_clones();
        let npc_shattered = self.shatter_npc_meshes();
        let object_shattered = self.shatter_object_meshes();
        PosedFrame {
            posed_overrides,
            player_color_posed,
            player_exact,
            player_clipped,
            battle_color_posed,
            battle_color_exact,
            posed_exact,
            battle_ghost_uploads,
            posed_prop_baked_v,
            posed_prop_baked_c,
            posed_prop_live_v,
            posed_prop_live_c,
            npc_frames,
            npc_shattered,
            object_shattered,
            remote_avatars,
            remote_props,
        }
    }

    /// The placed NPCs the op-`43 07` deformation is breaking up this frame
    /// (`World::field_npc_shatter`): each one's TMD through the shatter
    /// kernel (`legaia_render_kernels::shatter`, the port of the object
    /// draw's `FUN_80029888` arm) at its live clip pose, or its rest pose
    /// without a clip, both halves re-uploaded. Rebuilt every frame while the
    /// ramp runs - the triangles move every frame, so there is nothing to
    /// memoise - and empty otherwise. The browser play page builds the same
    /// shards from `play_npc_shatter`.
    fn shatter_npc_meshes(&self) -> std::collections::HashMap<u8, NpcPosedHalves> {
        let mut out = std::collections::HashMap::new();
        let w = &self.session.host.world;
        let r = self
            .win
            .renderer
            .as_ref()
            .expect("render gate: renderer present");
        for d in &self.field_npc_draws {
            let Some(input) = w.field_npc_shatter(d.slot) else {
                continue;
            };
            let Some((tmd, raw)) = self.npc_anim_srcs.get(&d.slot) else {
                continue;
            };
            let bones: Vec<([i16; 3], [i16; 3])> = match w.npc_clip_player(d.slot) {
                Some(player) => player.current_pose().bone_outputs,
                None => self
                    .npc_rest_srcs
                    .get(&d.slot)
                    .and_then(|(_, _, pose)| pose.clone())
                    .unwrap_or_default(),
            };
            // The clip's bone count bounds the objects drawn, as the pose
            // pass cuts it.
            let cut;
            let tmd = if !bones.is_empty() && tmd.objects.len() > bones.len() {
                let mut t = tmd.clone();
                t.objects.truncate(bones.len());
                cut = t;
                &cut
            } else {
                tmd
            };
            let (vlocal, voids) = legaia_tmd::mesh::tmd_to_vram_mesh_with_object_ids(tmd, raw);
            let (clocal, coids) = legaia_tmd::mesh::tmd_to_color_mesh_with_object_ids(tmd, raw);
            use legaia_render_kernels::shatter::{
                FieldShardPlace, SweepFrame, set_shard_tpages, shatter_color_mesh,
                shatter_vram_mesh,
            };
            // The sweep and the depth window measure through the retail
            // camera, on a clean frame too, as the browser page's do
            // (`field_actors::shatter`).
            let placed = |ids: &[u32]| {
                let place =
                    legaia_render_kernels::gte::ActorGtePlace::new(&self.last_frame_field_view?);
                let p = w.field_npc_drawn_pose(d.slot, d.spawn)?;
                let angles = [p.pitch, p.yaw, p.roll];
                Some(FieldShardPlace::new(
                    &place, p.pos, angles, p.scale, &bones, ids,
                ))
            };
            let (vplace, cplace) = (placed(&voids), placed(&coids));
            let vsweep = |o| vplace.as_ref().map_or(SweepFrame::MODEL, |p| p.sweep(o));
            let csweep = |o| cplace.as_ref().map_or(SweepFrame::MODEL, |p| p.sweep(o));
            let mut vmesh = shatter_vram_mesh(&vlocal, &voids, &input, &bones, true, vsweep);
            let mut cmesh = shatter_color_mesh(&clocal, &coids, &input, &bones, true, csweep);
            if let Some(p) = &vplace {
                let mesh = (&vlocal.positions[..], &vlocal.indices[..], &voids[..]);
                p.window(&mut vmesh.positions, mesh, &input);
            }
            if let Some(p) = &cplace {
                let mesh = (&clocal.positions[..], &clocal.indices[..], &coids[..]);
                p.window(&mut cmesh.positions, mesh, &input);
            }
            let word = w.field_npc_draw_tint(usize::from(d.slot));
            set_shard_tpages(&mut vmesh, word.map_or(0, |(word, _)| word));
            out.insert(d.slot, upload_shards(r, &vmesh, &cmesh));
        }
        out
    }

    /// The placed objects the op-`43 07` deformation is breaking up this
    /// frame (`World::object_shatters`): the model each draws now, through
    /// the same kernel as [`Self::shatter_npc_meshes`]. The sweep flags would
    /// measure along the object's own axes and no shard meets the depth
    /// window: every object the disc breaks up carries flag word `0`, `4`,
    /// `6` or `7` and stands well past the window's near floor.
    fn shatter_object_meshes(&self) -> std::collections::HashMap<usize, NpcPosedHalves> {
        use legaia_render_kernels::shatter::{
            SweepFrame, set_shard_tpages, shatter_color_mesh, shatter_vram_mesh,
        };
        let mut out = std::collections::HashMap::new();
        let w = &self.session.host.world;
        let shatters = w.object_shatters();
        if shatters.is_empty() {
            return out;
        }
        let r = self
            .win
            .renderer
            .as_ref()
            .expect("render gate: renderer present");
        let models = w.object_live_models();
        let tints = w.object_draw_tints();
        type Lists<'a> = (
            &'a [(usize, glam::Mat4)],
            &'a [Option<usize>],
            &'a [legaia_engine_scene::field_view_window::CellKey],
            &'a [Option<usize>],
        );
        let lists: [Lists<'_>; 2] = [
            (
                &self.field_placement_draws,
                &self.field_placement_records,
                &self.field_placement_cell_keys,
                &self.field_pack_mesh_idx,
            ),
            (
                &self.field_placement_color_draws,
                &self.field_placement_color_records,
                &self.field_placement_color_cell_keys,
                &self.field_pack_color_meshes,
            ),
        ];
        for (draws, records, cells, pack) in lists {
            let swaps = legaia_engine_scene::field_env::placed_model_swaps(records, models);
            for (di, (mesh_idx, _)) in draws.iter().enumerate() {
                let Some(key) = legaia_engine_scene::field_env::placed_object_key_of(
                    records.get(di).copied().flatten(),
                    cells.get(di).map_or((0, 0), |k| k.cell),
                ) else {
                    continue;
                };
                let Some(input) = shatters.get(&key) else {
                    continue;
                };
                if out.contains_key(&key) {
                    continue;
                }
                let slot = (swaps.get(di).copied().flatten())
                    .or_else(|| pack.iter().position(|m| *m == Some(*mesh_idx)));
                let Some((tmd, raw)) = slot.and_then(|s| self.field_stager_tmds.get(s)) else {
                    continue;
                };
                let (vlocal, voids) = legaia_tmd::mesh::tmd_to_vram_mesh_with_object_ids(tmd, raw);
                let (clocal, coids) = legaia_tmd::mesh::tmd_to_color_mesh_with_object_ids(tmd, raw);
                let model = |_| SweepFrame::MODEL;
                let mut vmesh = shatter_vram_mesh(&vlocal, &voids, input, &[], true, model);
                set_shard_tpages(&mut vmesh, tints.get(&key).map_or(0, |t| t.0));
                let cmesh = shatter_color_mesh(&clocal, &coids, input, &[], true, model);
                out.insert(key, upload_shards(r, &vmesh, &cmesh));
            }
        }
        out
    }
}

impl PlayWindowApp {
    /// The frame-wide renderer knobs: the colour grade and depth cue, the
    /// NCLIP cull mode, the overworld curvature and the near reject.
    fn stage_grade_and_cull(
        &self,
        r: &legaia_engine_render::Renderer,
        cutscene_cam: Option<CutsceneCam>,
    ) {
        // Full-scene colour grade: the opening prologue cutscene
        // (`opdeene`, "It was the Seru.") renders its whole 3D scene in
        // warm gold sepia (dim ambient + gold far-colour depth cue in
        // retail); every other scene, incl. the Rim Elm hand-off, is
        // natural colour. Staged every frame so it clears on transition.
        //
        // The op `0x4C 0x12` word (`_DAT_8007BCB8..BA`) is NOT a frame
        // multiply: its one reader disc-wide is the fog particle update
        // `FUN_8003F3FC` (see `docs/subsystems/field-ambient-fx.md`), so
        // the scene's own pixels never take it - `retona_field_card_boot`
        // holds the word at 27 over a full-brightness frame. The fog
        // sheets take it through `World::fog_render_step`.
        // The grade's three arms come out of one engine mapping
        // (`World::frame_grade`, which the browser play page serialises
        // too): a prologue grade is the PALETTE-COLLAPSE mode - the retail
        // mechanism's true altitude (the two `4C E6` HSV ops rewrite the
        // scene's CLUTs and TMD colour words to the gold law, which the
        // shaders apply per texel / packet colour) - plus the per-render-
        // node DPCS far-colour pull staged as a view-depth IR0 ramp; every
        // other frame stages the identity on all three.
        r.set_draw_dither(self.session.host.world.frame_dither());
        // A draw-mode packet part of the way down a battle frame's table
        // (`World::dither_cut`): the overlay compares entries, the
        // mesh passes the stretch's far edge as a link depth.
        r.set_dither_cut(self.session.host.world.dither_cut().map(|through| {
            (
                through,
                legaia_engine_screens::battle_fx::battle_link_depth(through + 1),
            )
        }));
        let grade = self.session.host.world.frame_grade();
        r.set_color_grade(grade.gold, grade.strength);
        r.set_palette_grade([1.0; 3], grade.palette_collapse);
        match grade.depth_cue {
            Some(c) => r.set_depth_cue_ramp(c.far, c.near_z, c.far_z, c.max_ir0),
            None => r.clear_depth_cue_ramp(),
        }
        // Retail GTE NCLIP winding rejection over the whole field pass
        // (`camera_frame::nclip_cull_mode`): retail culls the back faces
        // of every field mesh, which is what hides a sky dome's outer
        // shell (korout, retona) and the opdeene prologue shot's near
        // cave wall. The field frame draws raw retail vertices under a
        // camera-side Y-flip, which mirrors the projected winding, so
        // retail's front faces arrive CW - mode 2 (discard front-facing
        // = discard CCW under the pipelines' default Ccw front-face)
        // keeps them. The world map, battle and the minigame venues keep
        // both-sided draws (their per-pass winding parities differ).
        let draw_mode = self.session.frame_draw_mode();
        let nclip_mode =
            legaia_engine_field::camera_frame::nclip_cull_mode(cutscene_cam.is_some(), draw_mode);
        r.set_backface_cull(nclip_mode);
        // Mesh primitives link at their own corners' depth
        // (`set_draw_order` per draw) on the field, the world map and in
        // battle (`camera_frame::prim_link_order`): a battle body and the
        // effect parts around it sort by link, as retail's one ordering
        // table does. The dance hall links too (the field path draws it); the other
        // minigame venues keep their own rules.
        // A PSX field frame whose ground takes the dropped floor (a swung,
        // tilted or wheeled camera, `F3`) depth-tests its meshes per pixel
        // instead (`field_view_window::field_prim_link_order_under`).
        r.set_field_prim_order(
            legaia_engine_world_views::field_view_window::field_prim_link_order_under(
                &self.session.host.world,
                draw_mode,
                &self.session.camera,
                self.field_debug_camera,
                self.psx_render,
            ) && std::env::var_os("LEGAIA_DIAG_NO_PRIM_ORDER").is_none(),
        );
        // ... and a battle and the overworld draw each entry in link order
        // (`camera_frame::prim_link_entries`).
        r.set_link_entries(
            legaia_engine_field::camera_frame::prim_link_entries(draw_mode)
                && std::env::var_os("LEGAIA_DIAG_NO_LINK_ENTRIES").is_none(),
        );
        // A field frame drawn by entry stages its fog sheets and the lead's
        // drop-shadow cells at their place inside their entry
        // (`FogQuad::linked_at_entry`, `World::field_drop_shadows`).
        r.set_overlay_entry_places(
            draw_mode == SceneMode::Field
                && legaia_engine_field::camera_frame::prim_link_entries(draw_mode),
        );
        // The overworld's per-vertex screen-Y bend (`FUN_800271A8`'s
        // table, applied by retail's overworld prim leaves), scaled for
        // this frame's camera - the same kernel the browser play page
        // stages `u_curve` from.
        r.set_overworld_curvature(self.overworld_curve_scale(cutscene_cam));
        // The table's build offset rides beside it: six rows up once the map
        // display has rebuilt the table, whatever the scale (the display's
        // own flat table is the offset alone).
        r.set_overworld_curve_bias(
            self.session
                .host
                .world
                .overworld_curve_bias()
                .map_or(0.0, f32::from),
        );
        // Retail's per-primitive near reject (`camera_frame::prim_near_cut`):
        // a primitive whose mean corner depth sits near or behind the eye
        // is not drawn, where a per-pixel clip would paint it across the
        // frame. Only under a retail camera - the field debug orbit is a
        // vantage retail never had; every battle
        // draws through the phase camera.
        let retail_camera = match self.session.frame_draw_mode() {
            SceneMode::Battle => true,
            _ => !self.field_debug_camera,
        } && std::env::var_os("LEGAIA_DIAG_NO_PRIM_NEAR").is_none();
        // The overworld runs no near reject here but links by entry, on its
        // own `SZ` scale (`camera_frame::prim_link_scale`).
        r.set_prim_near_reject_linked(
            legaia_engine_field::camera_frame::prim_near_cut(
                self.session.frame_draw_mode(),
                retail_camera,
            ),
            legaia_engine_field::camera_frame::prim_gpu_span_h(
                self.session.frame_draw_mode(),
                retail_camera,
                self.session.camera.gte_h() as f32,
            ),
            legaia_engine_field::camera_frame::prim_link_scale(
                self.session.frame_draw_mode(),
                retail_camera,
                self.overworld_curve_scale(cutscene_cam),
            ),
            legaia_engine_world_views::field_view_window::long_reach(
                &self.session.host.world,
                self.session.frame_draw_mode(),
                &self.session.camera,
                self.field_debug_camera,
                self.view_widen(),
            ),
        );
        // The GTE's register limits (`camera_frame::gte_saturation`), read
        // by the mesh vertex stages under PSX mode only.
        let gte = self.frame_gte_saturation(retail_camera, cutscene_cam);
        r.set_gte_saturation(gte);
        // ... and the frame's camera in the GTE's words, so each object's
        // registers are the ones retail floors for it.
        r.set_gte_camera(self.frame_gte_camera(gte));
        // The field ground's ordering-table buckets hold at retail's
        // angles (any distance preset) under PSX mode; otherwise a flat
        // bucketed cell is depth-tested as a floor a few units lower, so
        // faces buried under it stay hidden.
        r.set_field_ground_drop(
            legaia_engine_world_views::field_view_window::field_ground_drop_under(
                &self.session.host.world,
                self.session.frame_draw_mode(),
                &self.session.camera,
                self.field_debug_camera,
                self.psx_render,
            )
            .filter(|_| std::env::var_os("LEGAIA_DIAG_NO_GROUND_DROP").is_none()),
        );
        if std::env::var_os("LEGAIA_DIAG_NOSEMI").is_some() {
            r.set_semi_blend(false);
        }
    }

    /// `(sz_per_w, H)` of the GTE this frame's scene pass stands for
    /// (`camera_frame::gte_saturation`).
    pub(in crate::window) fn frame_gte_saturation(
        &self,
        retail_camera: bool,
        cutscene_cam: Option<CutsceneCam>,
    ) -> Option<(f32, f32)> {
        legaia_engine_field::camera_frame::gte_saturation(
            self.session.frame_draw_mode(),
            retail_camera,
            self.session.camera.gte_h() as f32,
            self.overworld_curve_scale(cutscene_cam),
            self.stage_view()
                .map(|v| v.h)
                .or_else(|| self.session.host.world.minigames.stage_h()),
        )
    }

    /// The camera of a minigame surface that frames its own scene: the Baka
    /// duel's, the fishing pond's.
    fn stage_view(&self) -> Option<legaia_engine_camera::psx_camera::FieldCameraView> {
        match self.session.frame_draw_mode() {
            SceneMode::BakaFighter => {
                let mg = &self.session.host.world.minigames;
                Some(mg.baka_fighter.as_ref()?.duel_camera().view())
            }
            SceneMode::Fishing => Some(self.fishing_surface.scene()?.camera),
            _ => None,
        }
    }

    /// The camera of a field-shaped frame in the GTE's words; `None` in
    /// battle and off a retail camera.
    pub(in crate::window) fn frame_gte_camera(
        &self,
        gte: Option<(f32, f32)>,
    ) -> Option<legaia_render_kernels::gte::GteDrawCamera> {
        let view = match self.session.frame_draw_mode() {
            SceneMode::Field | SceneMode::WorldMap | SceneMode::Dance => self.last_frame_field_view,
            _ => self.stage_view(),
        };
        gte.zip(view).map(|((sz_per_w, _), v)| {
            legaia_render_kernels::gte::GteDrawCamera::from_field_view(&v, sz_per_w)
        })
    }

    /// Enhanced lighting's mood and the derived scene point lights with
    /// their glow sprites (cleared off the field).
    fn stage_scene_lights(&self, r: &legaia_engine_render::Renderer, cam: Mat4) {
        // Enhanced lighting's mood: the persisted time of day over the
        // loaded scene (`scene_lighting::TimeOfDay::mood` - the same call
        // the browser play page makes). Cheap; staged every frame so a
        // scene change or an `F8` cycle lands on the next frame.
        let mood = self.lighting_mood();
        r.set_lighting_mood(mood);
        // Stage the derived scene point lights (the dynamic-lighting
        // enhancement's candle / wall-light layer) with this frame's
        // camera so the renderer can recover world space from the
        // per-draw MVPs. Which lights, and whether any light at all, is
        // the shared `field_frame::field_scene_lights` the browser play
        // page asks too: field free-roam only, nothing under a screen
        // that owns the frame (the boot UI, a shop with the field faded
        // out), the up-to-8 nearest the player. Inert (zero staged count,
        // no shadow pass) while dynamic lighting or the shadow sub-toggle
        // is off.
        match legaia_engine_screens::field_frame::field_scene_lights(
            &self.session.host,
            self.boot_ui.is_active() || self.menu_runtime.covers_field(),
            &self.scene_point_lights,
            &self.scene_prop_lights,
        ) {
            Some((picked, _focus)) => {
                r.set_scene_lights(&picked, cam);
                // Halos + soft light shafts around the picked lights (the
                // bloom stand-in), scaled by the mood's glow.
                let view_cells =
                    legaia_engine_world_views::field_view_window::field_view_cells_under(
                        &self.session.host.world,
                        self.session.frame_draw_mode(),
                        legaia_engine_world_views::field_view_window::crop_framing_at(
                            &self.session.host.world,
                            &self.session.camera,
                            self.field_debug_camera,
                            self.view_widen(),
                        ),
                    );
                r.set_glow_sprites(&legaia_render_kernels::scene_lighting::glow_sprites(
                    &legaia_engine_screens::field_frame::field_glow_lights(
                        view_cells.as_ref(),
                        &picked,
                    ),
                    &mood,
                ));
            }
            None => {
                r.clear_scene_lights();
                r.set_glow_sprites(&[]);
            }
        }
    }

    /// The visible-tile crop the occlusion fade's gate reads this frame.
    pub(in crate::window) fn occluder_cells(
        &self,
    ) -> Option<legaia_engine_scene::field_view_window::ViewCells> {
        use legaia_engine_world_views::field_view_window::{
            crop_framing_at, field_view_cells_under,
        };
        let world = &self.session.host.world;
        field_view_cells_under(
            world,
            self.session.frame_draw_mode(),
            crop_framing_at(
                world,
                &self.session.camera,
                self.field_debug_camera,
                self.view_widen(),
            ),
        )
    }

    /// The camera-occlusion fade: the visibility gate, the strength ramp
    /// and the staged focus (cleared when it does not arm).
    fn stage_occlusion_fade(
        &self,
        r: &legaia_engine_render::Renderer,
        cam: Mat4,
        cutscene_cam: Option<CutsceneCam>,
    ) {
        // Camera-occlusion fade (the see-through-walls enhancement),
        // two per-frame halves:
        //
        // 1. The **visibility gate**: ray-cast a 5-point eye->player
        //    cross against the static scene triangles
        //    (`field_occluders`) and arm the fade ONLY when every
        //    sample is blocked - a partially visible character gets
        //    no fade at all (geometry merely near the corridor, e.g.
        //    an upper-tier floor beside a pit, must not dither while
        //    the player is plainly on screen). The eye is the follow
        //    camera's analytic position (`field_follow_camera_eye`),
        //    so the gate runs in field free-roam under the follow
        //    camera only - cutscene framing is authored, the debug
        //    orbit is a dev vantage, and battle / world map / boot UI
        //    frame their own subjects.
        // 2. The **strength ramp** and the **mesh set**
        //    (`field_occlusion::FadeFrame`, the one the browser play page
        //    steps too): ease toward the gate verdict so the screen-door
        //    dissolves in/out instead of popping while the gate flips at
        //    cover edges, and keep the draws that hide the player - the
        //    only ones `push_field_env` lets the fade dissolve.
        //
        // The staged focus is the player's body centre: the floor
        // tier under the actor (the same sampler the follow camera
        // anchors to) lifted half a character height (~130-unit mesh;
        // field world is retail Y-down, so up is negative).
        //
        // Arming is the shared `field_occlusion::host_fade_arming`: the
        // world half (field mode, no name-entry prompt), the script terms
        // (a cutscene shot, a record holding the player) and this host's
        // terms - its master toggle, the `F3` debug vantage, and a boot /
        // menu-runtime screen owning the frame. The browser play page
        // fills the same terms. Under a script hold the gate does not run
        // and the ramp eases out from where it stood.
        use legaia_engine_screens::field_occlusion::FadeArming;
        let host_terms = legaia_engine_screens::field_occlusion::FadeHostTerms {
            enabled: self.options_state.occlusion_fade,
            debug_camera: self.field_debug_camera,
            screen_owned: self.boot_ui.is_active() || self.menu_runtime.is_open(),
        };
        let arming = legaia_engine_screens::field_occlusion::host_fade_arming(
            &self.session.host.world,
            cutscene_cam.is_some(),
            host_terms,
        );
        let occl_focus = (arming != FadeArming::Off)
            .then(|| {
                legaia_engine_screens::field_occlusion::player_body_centre(&self.session.host.world)
            })
            .flatten();
        let mut occl_staged = false;
        if let Some(centre) = occl_focus {
            let verdict = (arming == FadeArming::Armed)
                .then(|| self.field_follow_camera_eye())
                .flatten()
                .and_then(|eye| {
                    if std::env::var_os("LEGAIA_OCCL_DEBUG").is_some() {
                        let hits = self.field_occluders.sample_hits(eye.to_array(), centre);
                        // A correct eye is the centre of projection: its
                        // clip w under the very camera matrix the draws
                        // use must be ~0.
                        let eye_w = (cam * Vec4::new(eye.x, eye.y, eye.z, 1.0)).w;
                        log::info!(
                            "occl-gate: hits {:?} eye {:?} (clip w {:.2}) centre {:?}",
                            hits,
                            eye.to_array(),
                            eye_w,
                            centre
                        );
                        if hits.iter().all(|h| *h)
                            && let Some((tri, res_tmd)) =
                                self.field_occluders.first_hit(eye.to_array(), centre)
                        {
                            log::info!(
                                "occl-gate: centre blocked by tri {tri:?} res_tmd {res_tmd}"
                            );
                        }
                    }
                    // Only what this frame draws can hide the player (the
                    // shared gate the browser page asks too).
                    let world = &self.session.host.world;
                    let cells = self.occluder_cells();
                    let gate = legaia_engine_world_views::field_view_window::OccluderGate::new(
                        world,
                        cells.as_ref(),
                    );
                    // The gate and the draws that hide the player in one:
                    // only those may dissolve (`FadeDraws`, tested per draw
                    // in `push_field_env`).
                    gate.hiding_draws(&self.field_occluders, eye.to_array(), centre)
                });
            let staged = self.occl_fade.borrow_mut().step(verdict);
            if let Some(s) = staged {
                let clip = cam * Vec4::new(centre[0], centre[1], centre[2], 1.0);
                if std::env::var_os("LEGAIA_OCCL_DEBUG").is_some() {
                    log::info!(
                        "occl-gate: staging focus clip {:?} strength {s:.2} over {} draw keys",
                        clip,
                        self.occl_fade.borrow().draws().len()
                    );
                }
                // The fade circle is authored in world units, so the
                // renderer needs this camera's vertical projection
                // scale to size it in pixels at the focus depth.
                let scale_y =
                    legaia_engine_render::occlusion_fade::view_proj_scale_y(&cam.to_cols_array());
                // The floor point under the character anchors the
                // feet-line rule: nothing below it on screen fades.
                let feet =
                    legaia_engine_screens::field_occlusion::player_feet(&self.session.host.world)
                        .unwrap_or(centre);
                let feet_clip = cam * Vec4::new(feet[0], feet[1], feet[2], 1.0);
                r.set_occlusion_focus(clip.to_array(), feet_clip.to_array(), s, scale_y);
                occl_staged = true;
            }
        } else {
            self.occl_fade.borrow_mut().reset();
        }
        if !occl_staged {
            r.clear_occlusion_focus();
        }
    }

    /// Pose each placed NPC's clip frame for this redraw (memoised in
    /// `npc_pose_cache`). The playheads are stepped per sim tick, in
    /// `drain_anim_cues`; this pass only reads them. Returns the
    /// `(slot, pose key)` each slot shows.
    fn pose_npc_clips(&mut self) -> Vec<legaia_engine_field::field_anim::NpcPoseKey> {
        let r = self
            .win
            .renderer
            .as_ref()
            .expect("render gate: renderer present");
        // Field-NPC clip playback: draw each placed NPC's posed mesh halves
        // at the world's clip player.
        //
        // The playhead advances in SIM-TICK time, not render-frame time:
        // `World::run_field_npc_clips` steps it once per tick of the
        // field's tail (from `drain_anim_cues`), under the world's
        // per-tick gate, and a redraw shows wherever the last tick left it.
        // A pure-refresh redraw (no tick ran) therefore shows the same
        // frame again, so a 144 Hz display holds each frame for the same
        // wall-clock time a 60 Hz one does. The player and prop clips
        // advance inside `World::tick`; the NPC clips are on the same
        // clock.
        //
        // The skinned mesh for a `(slot, clip frame)` is a **constant** -
        // the clip is a short loop over a fixed pose set - so it is skinned
        // and uploaded on the first visit to that frame and memoised in
        // `npc_pose_cache` thereafter. Rebuilding it every render frame
        // re-derived the same vertex bytes and allocated fresh GPU buffers
        // for them, which dominated the frame: the CPU re-pose plus its
        // upload was ~70% of the field frame in a populated town.
        //
        // The rest-pose meshes in `field_npc_draws` stay as the fallback
        // for NPCs whose clip or upload is unavailable.
        //
        // `npc_frames` records which frame each slot is showing *this*
        // render, so the draw pass below can look its mesh up in the cache.
        let mut npc_frames: Vec<legaia_engine_field::field_anim::NpcPoseKey> = Vec::new();
        if self.session.host.world.field_npc_clips_advance() {
            // (The `A2` / `4C 51` cue drain that re-targets these
            // players runs per sim tick in the loop above -
            // `Self::drain_anim_cues`.)
            // A slot the world drives poses off its own cursor (the actor's
            // `+0x62` word holds a chest lid shut / open). The tick's step
            // already did this; repeated here it is a no-op, and it covers a
            // cursor seated with no tick behind it (a scene rebuild, a
            // capture seed).
            self.session.host.world.sync_npc_clip_players();
            // PSX mode places each posed body's vertices where the GTE's
            // integer pipeline puts them, through this frame's camera.
            let exact = self.exact_actor_place(r, false);
            let verify = std::env::var_os("LEGAIA_POSE_CACHE_VERIFY").is_some();
            let cache = &mut self.npc_pose_cache;
            let verify_poses = &mut self.npc_pose_verify;
            let srcs = &self.npc_anim_srcs;
            let world = &self.session.host.world;
            let tag_vram = self.cpu_vram_base.as_ref();
            let mut census = self.draw_census.as_mut();
            let npc_draws = &self.field_npc_draws;
            // The placed halves persist per slot and are re-placed in place
            // (`place_npc_exact`); a slot this redraw does not place drops.
            let exact_meshes = &mut self.npc_exact;
            let exact_place = &mut self.npc_exact_place;
            let scratch = self.exact_scratch.get_mut();
            scratch.placed.clear();
            for (slot, player) in world.npc_clip_players() {
                let Some((tmd, raw)) = srcs.get(slot) else {
                    continue;
                };
                // `pose_key()` is the pose this redraw shows (`frame * 16`
                // plus the sub-frame a blend-gated clip poses in between);
                // take it as the cache key and read its pose without moving
                // the playhead.
                // A script's look rotation (`4C 45`) turns one object -
                // the head - on top of the keyframe, so it is part of
                // the pose the cache keys: its angles ride the key's
                // high bits.
                let look = world.actor_look(legaia_engine_field::actor_look::LookKey::Npc(*slot));
                // The smooth field actors draw a world-driven clip one game
                // frame behind, between its keyframes
                // (`World::field_npc_drawn_clip_cursor`); `None` draws the
                // playhead, as retail does.
                let drawn = world.field_npc_drawn_clip_cursor(*slot);
                // Slot, clip, pose and look, each its own field
                // (`field_anim::npc_pose_key`, the page's key too): a
                // re-target keeps the other clip's meshes.
                let key = legaia_engine_field::field_anim::npc_pose_key(
                    *slot,
                    player,
                    drawn,
                    look.as_ref(),
                );
                npc_frames.push(key);
                // The spawn the draw list holds for the slot (the last
                // entry's, should two share it).
                if let Some(place) = exact.as_ref()
                    && let Some(dp) = npc_draws
                        .iter()
                        .rev()
                        .find(|d| d.slot == *slot)
                        .and_then(|d| world.field_npc_drawn_pose(*slot, d.spawn))
                {
                    player.drawn_pose_into(drawn, &mut scratch.pose);
                    if let Some(l) = look.as_ref() {
                        legaia_engine_field::actor_look::apply_look(&mut scratch.pose, *l);
                    }
                    let morphed = world
                        .npc_morph_live(*slot)
                        .then(|| world.npc_morphed_tmd(*slot, tmd))
                        .flatten();
                    place.bones_into(&dp, &scratch.pose, &mut scratch.gte);
                    let gte = &scratch.gte;
                    let at = |o: usize, v: [i16; 3]| place.world(gte.get(o), v);
                    place_npc_exact(
                        r,
                        *slot,
                        (tmd, raw),
                        morphed.as_ref(),
                        &scratch.pose,
                        &at,
                        tag_vram,
                        exact_place,
                        exact_meshes,
                        census.as_deref_mut(),
                    );
                    scratch.placed.push(*slot);
                    // The placed halves are what the slot draws
                    // (`npc_exact` ahead of the memo at the draw site), so
                    // its memo entry is not built, unless it is there to be
                    // checked.
                    if !verify {
                        continue;
                    }
                }
                // A hit reads no pose (the memo is why this loop is cheap),
                // unless it is there to be checked.
                if !verify && cache.contains_key(&key) {
                    continue;
                }
                let mut pose =
                    drawn.map_or_else(|| player.current_pose(), |c| player.drawn_pose(c));
                if let Some(l) = look {
                    legaia_engine_field::actor_look::apply_look(&mut pose.bone_outputs, l);
                }
                if cache.contains_key(&key) {
                    // `LEGAIA_POSE_CACHE_VERIFY=1`: the pose behind a hit
                    // must be the pose the entry was built from, or the key
                    // is aliasing and the NPC would draw someone else's
                    // frame.
                    if verify
                        && let Some(want) = verify_poses.get(&key)
                        && *want != pose.bone_outputs
                    {
                        log::error!(
                            "pose-cache MISMATCH at slot {} frame {}: cached pose != live pose",
                            key.slot,
                            key.pose
                        );
                    }
                    continue;
                }
                if verify {
                    verify_poses.insert(key, pose.bone_outputs.clone());
                }
                // An op-`0x4B` morph re-stages the mesh before the
                // skin (`FUN_8001C604` runs per group ahead of the
                // bone transform); a morph change drops the slot's
                // cache entries (`take_npc_morph_rebuilds`).
                let morphed = world.npc_morphed_tmd(*slot, tmd);
                let tmd = morphed.as_ref().unwrap_or(tmd);
                // The retail count-equality contract: an actor draws as
                // many objects as its clip has bones. A slot bound at
                // upload was already cut; one whose first clip came from
                // a later cue is cut here.
                let cut;
                let tmd = if tmd.objects.len() > pose.bone_outputs.len() {
                    let mut t = tmd.clone();
                    t.objects.truncate(pose.bone_outputs.len());
                    cut = t;
                    &cut
                } else {
                    tmd
                };
                let mut vmesh =
                    legaia_tmd::mesh::tmd_to_vram_mesh_posed_rot(tmd, raw, &pose.bone_outputs);
                let mut cmesh =
                    legaia_tmd::mesh::tmd_to_color_mesh_posed_rot(tmd, raw, &pose.bone_outputs);
                // Enhanced lighting's emissive tags, as the spawn build
                // set them (a re-pose would otherwise drop them).
                if let Some(v) = tag_vram {
                    legaia_render_kernels::scene_lighting::tag_emissive_meshes(
                        raw, &mut vmesh, &mut cmesh, v,
                    );
                }
                // `LEGAIA_DIAG_DRAWS`: the posed body's textured half joins
                // the census, keyed like the memo.
                if let Some(d) = census.as_mut() {
                    d.npc.insert(
                        key,
                        legaia_engine_system::draw_census::MeshCensus::from_mesh(
                            &vmesh.positions,
                            &vmesh.cba_tsb,
                            &vmesh.colors,
                            &vmesh.indices,
                        ),
                    );
                }
                // Both halves at their places in one walk of the model
                // (`hybrid_link_walk`), as the page's one hybrid mesh.
                let (vwalk, cwalk) = body_link_walks(tmd, raw);
                let vm = if vmesh.indices.is_empty() {
                    None
                } else {
                    r.upload_vram_mesh_linked(
                        &vmesh.positions,
                        &vmesh.uvs,
                        &vmesh.cba_tsb,
                        &vmesh.normals,
                        &vmesh.colors,
                        &vmesh.indices,
                        vwalk,
                        &[],
                    )
                    .ok()
                };
                let cm = if cmesh.is_empty() {
                    None
                } else {
                    r.upload_color_mesh_linked(
                        &cmesh.positions,
                        &cmesh.colors,
                        &cmesh.indices,
                        &cmesh.blend,
                        cwalk,
                    )
                    .ok()
                };
                if vm.is_some() || cm.is_some() {
                    cache.insert(key, (vm, cm));
                }
            }
            let placed = &self.exact_scratch.get_mut().placed;
            self.npc_exact.retain(|slot, _| placed.contains(slot));
            // The memo keeps every clip a slot has shown, so a slot switching
            // back to a clip finds its meshes; past `NPC_POSE_CACHE_CAP`
            // entries the clips no slot shows now go, then the rest (a head a
            // script turns through many look angles keys a mesh per angle).
            // A rebuild costs a re-skin of the poses this redraw shows, once.
            if cache.len() > NPC_POSE_CACHE_CAP {
                let players = self.session.host.world.npc_clip_players();
                let live = |k: &legaia_engine_field::field_anim::NpcPoseKey| {
                    players.get(&k.slot).is_some_and(|p| p.clip_id() == k.clip)
                };
                cache.retain(|k, _| live(k));
                verify_poses.retain(|k, _| live(k));
                if cache.len() > NPC_POSE_CACHE_CAP {
                    cache.retain(|k, _| npc_frames.contains(k));
                    verify_poses.retain(|k, _| npc_frames.contains(k));
                }
            }
        }
        npc_frames
    }
}

/// One after-image's body ([`PlayWindowApp::clone_bodies`]).
pub(crate) struct CloneBody {
    /// The copy it was built for (`FieldCloneDraw::serial`).
    serial: u32,
    /// Its vertices stand where the GTE puts them, in world space.
    pub(super) exact: bool,
    pub(super) halves: NpcPosedHalves,
}

impl PlayWindowApp {
    /// Build the live after-images' bodies (`World::field_clones`) from the
    /// pose each holds: once per copy, or placed through the GTE each redraw
    /// under PSX mode, as [`Self::pose_npc_clips`] does its source.
    fn pose_field_clones(&mut self) {
        let world = &self.session.host.world;
        if world.field_clones().next().is_none() {
            if !self.clone_bodies.is_empty() {
                self.clone_bodies.clear();
            }
            return;
        }
        let r = self
            .win
            .renderer
            .as_ref()
            .expect("render gate: renderer present");
        let place = self.exact_actor_place(r, false);
        let bodies = &mut self.clone_bodies;
        bodies.retain(|&a, b| {
            world
                .field_clones()
                .any(|c| c.actor == usize::from(a) && c.serial == b.serial)
        });
        let mut gte = Vec::new();
        for c in world.field_clones() {
            let Ok(actor) = u8::try_from(c.actor) else {
                continue;
            };
            if place.is_none() && bodies.get(&actor).is_some_and(|b| !b.exact) {
                continue;
            }
            let Some((tmd, raw)) = self.npc_anim_srcs.get(&c.source) else {
                continue;
            };
            // An actor draws as many objects as its clip has bones.
            let cut = (tmd.objects.len() > c.bones.len()).then(|| {
                let mut t = tmd.clone();
                t.objects.truncate(c.bones.len());
                t
            });
            let tmd = cut.as_ref().unwrap_or(tmd);
            let (mut v, mut k) = if let Some(p) = place.as_ref() {
                p.bones_into(&c.pose, c.bones, &mut gte);
                let at = |o: usize, v: [i16; 3]| p.world(gte.get(o), v);
                (
                    legaia_tmd::mesh::tmd_to_vram_mesh_posed_with(tmd, raw, c.bones, &at),
                    legaia_tmd::mesh::tmd_to_color_mesh_posed_with(tmd, raw, c.bones, &at),
                )
            } else {
                (
                    legaia_tmd::mesh::tmd_to_vram_mesh_posed_rot(tmd, raw, c.bones),
                    legaia_tmd::mesh::tmd_to_color_mesh_posed_rot(tmd, raw, c.bones),
                )
            };
            if let Some(vram) = self.cpu_vram_base.as_ref() {
                legaia_render_kernels::scene_lighting::tag_emissive_meshes(
                    raw, &mut v, &mut k, vram,
                );
            }
            let (vwalk, cwalk) = body_link_walks(tmd, raw);
            let vm = (!v.indices.is_empty())
                .then(|| {
                    r.upload_vram_mesh_linked(
                        &v.positions,
                        &v.uvs,
                        &v.cba_tsb,
                        &v.normals,
                        &v.colors,
                        &v.indices,
                        vwalk,
                        &[],
                    )
                    .ok()
                })
                .flatten();
            let cm = (!k.is_empty())
                .then(|| {
                    r.upload_color_mesh_linked(&k.positions, &k.colors, &k.indices, &k.blend, cwalk)
                        .ok()
                })
                .flatten();
            bodies.insert(
                actor,
                CloneBody {
                    serial: c.serial,
                    exact: place.is_some(),
                    halves: (vm, cm),
                },
            );
        }
    }
}

/// Posed NPC meshes the window keeps before it evicts (see
/// `pose_npc_clips`). `town01`'s wanderers, each with an idle and a walk clip
/// drawn on the quarter-keyframe grid, level off near 2,400.
const NPC_POSE_CACHE_CAP: usize = 4096;

/// A posed field actor's vertices placed through the GTE's integer pipeline
/// (`legaia_render_kernels::gte::ActorGtePlace`, the placement the play page
/// takes too).
pub(in crate::window) struct ExactActorPlace(
    pub(in crate::window) legaia_render_kernels::gte::ActorGtePlace,
);

impl PlayWindowApp {
    /// The GTE placement this redraw's field bodies take: PSX mode, a field
    /// scene and a retail camera (`last_frame_field_view`); `None` keeps the
    /// `f32` skin. `LEGAIA_DIAG_FLOAT_ACTORS=1` keeps it too (a probe).
    ///
    /// `world_map` admits the overworld's walk camera too (the player, whom
    /// the walk draws through the same `FUN_8001B964` chain under the same
    /// `6x` base matrix; `FieldCameraFrame::field_view` re-expresses its
    /// frame as a field view).
    pub(in crate::window) fn exact_actor_place(
        &self,
        r: &legaia_engine_render::Renderer,
        world_map: bool,
    ) -> Option<ExactActorPlace> {
        let mode = self.session.host.world.mode;
        (r.psx_mode()
            && (mode == SceneMode::Field || (world_map && mode == SceneMode::WorldMap))
            && std::env::var_os("LEGAIA_DIAG_FLOAT_ACTORS").is_none())
        .then_some(self.last_frame_field_view)
        .flatten()
        .map(|v| ExactActorPlace(legaia_render_kernels::gte::ActorGtePlace::new(&v)))
    }
}

impl ExactActorPlace {
    /// [`legaia_render_kernels::gte::ActorGtePlace::bones_of_model_into`].
    pub(in crate::window) fn bones_of_model_into(
        &self,
        model: &Mat4,
        bones: &[([i16; 3], [i16; 3])],
        out: &mut Vec<legaia_render_kernels::gte::ActorGteBone>,
    ) -> bool {
        self.0.bones_of_model_into(model, bones, out)
    }

    /// The GTE state of each object of the body `pose` stands in, into a
    /// caller's buffer (cleared and refilled).
    pub(super) fn bones_into(
        &self,
        pose: &legaia_engine_core::world::NpcDrawPose,
        bones: &[([i16; 3], [i16; 3])],
        out: &mut Vec<legaia_render_kernels::gte::ActorGteBone>,
    ) {
        self.0.bones_at_into(
            pose.pos,
            [pose.pitch, pose.yaw, pose.roll],
            pose.scale,
            bones,
            out,
        );
    }

    /// [`legaia_render_kernels::gte::ActorGtePlace::bones_at_into`].
    pub(super) fn bones_at_into(
        &self,
        pos: [f32; 3],
        angles: [u16; 3],
        scale: f32,
        bones: &[([i16; 3], [i16; 3])],
        out: &mut Vec<legaia_render_kernels::gte::ActorGteBone>,
    ) {
        self.0.bones_at_into(pos, angles, scale, bones, out);
    }

    /// [`legaia_render_kernels::gte::ActorGtePlace::world`].
    pub(in crate::window) fn world(
        &self,
        bone: Option<&legaia_render_kernels::gte::ActorGteBone>,
        v: [i16; 3],
    ) -> [f32; 3] {
        self.0.world(bone, v)
    }
}

/// The buffers a redraw's GTE body placement reuses between frames: the
/// pose a body shows, its objects' GTE state, and the NPC slots placed.
/// One draw's place in the overworld's link order: `(draw index, rank)`.
pub(crate) type LinkMark = (usize, u32);

#[derive(Default)]
pub(crate) struct ExactScratch {
    pub(super) pose: Vec<([i16; 3], [i16; 3])>,
    pub(super) gte: Vec<legaia_render_kernels::gte::ActorGteBone>,
    /// A battle body's, beside the field player's `gte` in one frame's
    /// posed-override pass.
    pub(super) battle_gte: Vec<legaia_render_kernels::gte::ActorGteBone>,
    pub(super) placed: Vec<u8>,
    /// The overworld's link-rank marks (`DrawLists::link_rank_marks`,
    /// textured then colour), handed back after the frame stages them so
    /// the next frame's marks reuse the buffers.
    pub(super) link_marks: (Vec<LinkMark>, Vec<LinkMark>),
    /// Each actor slot's posed textured mesh, built into in place every
    /// frame (`tmd_to_vram_mesh_posed_placed_into`) and handed back after
    /// its upload, so a posed body re-uses last frame's lists.
    pub(super) posed: Vec<legaia_tmd::mesh::VramMesh>,
    pub(super) posed_bins: legaia_tmd::mesh::NormalBins,
}

/// A battle body's scene TMD with the objects its seat does not draw this
/// frame emptied (`battle_attach_swap::mask_tmd`), memoised by
/// `(scene TMD index, drawn-object bits)`. Each entry names the TMD it was
/// cut from (its object list's and its bytes' address and length) and is
/// rebuilt when the index names another; a body draws one of a few masks, so
/// a frame clones no TMD once each has been seen. Cleared on leaving a fight.
#[derive(Default)]
pub(crate) struct MaskedTmdMemo {
    entries: std::collections::HashMap<(usize, u64), MaskedTmd>,
}

struct MaskedTmd {
    source: [usize; 4],
    tmd: std::rc::Rc<legaia_tmd::Tmd>,
}

impl MaskedTmdMemo {
    /// `mask_tmd(tmd, drawn)`, the copy shared while scene TMD `tmd_idx` is
    /// the same `(tmd, raw)`. A mask over more than 64 objects is cut fresh.
    pub(crate) fn get(
        &mut self,
        tmd_idx: usize,
        tmd: &legaia_tmd::Tmd,
        raw: &[u8],
        drawn: &[bool],
    ) -> std::rc::Rc<legaia_tmd::Tmd> {
        let cut = || {
            std::rc::Rc::new(legaia_engine_battle::battle_attach_swap::mask_tmd(
                tmd, drawn,
            ))
        };
        // `mask_tmd` keeps the objects past the end of `drawn`, so only the
        // objects `drawn` covers carry a bit; the length is in the key too.
        let n = drawn.len().min(tmd.objects.len());
        if n > 56 {
            return cut();
        }
        let bits = drawn[..n]
            .iter()
            .enumerate()
            .fold((n as u64) << 56, |b, (i, &d)| b | (u64::from(d) << i));
        let source = [
            tmd.objects.as_ptr() as usize,
            tmd.objects.len(),
            raw.as_ptr() as usize,
            raw.len(),
        ];
        let e = self
            .entries
            .entry((tmd_idx, bits))
            .or_insert_with(|| MaskedTmd { source, tmd: cut() });
        if e.source != source {
            *e = MaskedTmd { source, tmd: cut() };
        }
        std::rc::Rc::clone(&e.tmd)
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }
}

/// One GTE-placed NPC's recorded mesh halves (`npc_exact_place`), with the
/// address and length of the `npc_anim_srcs` bytes they were walked from.
pub(crate) struct NpcExactPlacement {
    src: (usize, usize),
    placement: legaia_tmd::mesh::PosedPlacement,
}

/// A body's two halves at their places in one walk of its model
/// ([`legaia_tmd::mesh::hybrid_link_walk`], [`legaia_engine_render::LinkWalk`]):
/// retail's dispatcher links its textured and untextured packets
/// interleaved, as the play page's one hybrid mesh does. `None` on both when
/// either half is empty. The halves must draw at neighbouring link ranks,
/// the textured first (an NPC's `2 * body - 1` and `2 * body`).
pub(crate) fn body_link_walks(
    tmd: &legaia_tmd::Tmd,
    raw: &[u8],
) -> (
    Option<legaia_engine_render::LinkWalk>,
    Option<legaia_engine_render::LinkWalk>,
) {
    body_link_walks_in(tmd, raw, None)
}

/// [`body_link_walks`] of a battle body whose objects link in the order of
/// `channels` (`battle_draws::battle_object_draw_order`).
pub(crate) fn body_link_walks_in(
    tmd: &legaia_tmd::Tmd,
    raw: &[u8],
    channels: Option<&[u32]>,
) -> (
    Option<legaia_engine_render::LinkWalk>,
    Option<legaia_engine_render::LinkWalk>,
) {
    use std::hash::{Hash, Hasher};
    type Walks = (
        Option<legaia_engine_render::LinkWalk>,
        Option<legaia_engine_render::LinkWalk>,
    );
    thread_local! {
        /// The walks by the walk's exact inputs: a lead or re-posed NPC asks
        /// every frame, and the walk (a group parse of the whole model plus
        /// two place lists) is the same each time.
        static WALKS: std::cell::RefCell<std::collections::HashMap<u64, Walks>> =
            Default::default();
    }
    // The inputs `hybrid_link_walk` reads: each object's vertex count and
    // primitive bytes.
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for o in &tmd.objects {
        o.header.n_vert.hash(&mut h);
        raw.get(o.primitives_byte_offset..)
            .and_then(|b| b.get(..o.primitives_byte_size))
            .hash(&mut h);
    }
    channels.hash(&mut h);
    let key = h.finish();
    WALKS.with_borrow_mut(|walks| {
        if let Some(w) = walks.get(&key) {
            return w.clone();
        }
        let (t, c, total) = legaia_tmd::mesh::hybrid_link_walk_in(tmd, raw, channels);
        let w = match legaia_engine_render::LinkWalk::halves(&t, &c, total) {
            Some((t, c)) => (Some(t), Some(c)),
            None => (None, None),
        };
        // Bodies change with the scene; a long session keeps no more than
        // a scene's worth.
        if walks.len() >= 256 {
            walks.clear();
        }
        walks.insert(key, w.clone());
        w
    })
}

/// Place NPC `slot`'s posed body where the GTE puts it (`at`) and stand its
/// halves in `meshes`. The halves the TMD emits are recorded once per
/// source (`places`) and re-placed in place, their vertices written over
/// the slot's own buffers; the bytes are the posed builders' for the same
/// hook (`PosedPlacement`). A live morph re-stages the TMD's corners, so a
/// morphed body is built and uploaded whole, as it always was.
#[allow(clippy::too_many_arguments)]
fn place_npc_exact(
    r: &legaia_engine_render::Renderer,
    slot: u8,
    (tmd, raw): (&legaia_tmd::Tmd, &[u8]),
    morphed: Option<&legaia_tmd::Tmd>,
    pose: &[([i16; 3], [i16; 3])],
    at: &dyn Fn(usize, [i16; 3]) -> [f32; 3],
    // The scene's VRAM, for enhanced lighting's emissive tags: a save crystal
    // glows on the GTE's corners as it does off them.
    tag_vram: Option<&psx_tim::Vram>,
    places: &mut std::collections::HashMap<u8, NpcExactPlacement>,
    meshes: &mut std::collections::HashMap<u8, NpcPosedHalves>,
    census: Option<&mut crate::window::app_state::DrawCensusDiag>,
) {
    let record = |c: &mut crate::window::app_state::DrawCensusDiag,
                  v: &legaia_tmd::mesh::VramMesh| {
        c.npc_exact.insert(
            slot,
            legaia_engine_system::draw_census::MeshCensus::from_mesh(
                &v.positions,
                &v.cba_tsb,
                &v.colors,
                &v.indices,
            ),
        );
    };
    // Each half at its places in one walk of the model (`hybrid_link_walk`).
    let walk_of = morphed.unwrap_or(tmd);
    let upload_vram = |v: &legaia_tmd::mesh::VramMesh| {
        (!v.indices.is_empty())
            .then(|| {
                r.upload_vram_mesh_linked(
                    &v.positions,
                    &v.uvs,
                    &v.cba_tsb,
                    &v.normals,
                    &v.colors,
                    &v.indices,
                    body_link_walks(walk_of, raw).0,
                    &[],
                )
                .ok()
            })
            .flatten()
    };
    let upload_color = |c: &legaia_tmd::mesh::ColorMesh| {
        (!c.is_empty())
            .then(|| {
                r.upload_color_mesh_linked(
                    &c.positions,
                    &c.colors,
                    &c.indices,
                    &c.blend,
                    body_link_walks(walk_of, raw).1,
                )
                .ok()
            })
            .flatten()
    };
    if let Some(tmd) = morphed {
        let mut vmesh = legaia_tmd::mesh::tmd_to_vram_mesh_posed_with(tmd, raw, pose, at);
        let mut cmesh = legaia_tmd::mesh::tmd_to_color_mesh_posed_with(tmd, raw, pose, at);
        if let Some(v) = tag_vram {
            legaia_render_kernels::scene_lighting::tag_emissive_meshes(
                raw, &mut vmesh, &mut cmesh, v,
            );
        }
        if let Some(c) = census {
            record(c, &vmesh);
        }
        meshes.insert(slot, (upload_vram(&vmesh), upload_color(&cmesh)));
        return;
    }
    let src = (raw.as_ptr() as usize, raw.len());
    let mut fresh = false;
    let entry = match places.entry(slot) {
        std::collections::hash_map::Entry::Occupied(e) if e.get().src == src => e.into_mut(),
        e => {
            // A new source: its halves are uploaded afresh, never written
            // over another source's buffers.
            meshes.remove(&slot);
            fresh = true;
            let placed = NpcExactPlacement {
                src,
                placement: legaia_tmd::mesh::PosedPlacement::new(tmd, raw, pose),
            };
            match e {
                std::collections::hash_map::Entry::Occupied(mut o) => {
                    o.insert(placed);
                    o.into_mut()
                }
                std::collections::hash_map::Entry::Vacant(v) => v.insert(placed),
            }
        }
    };
    let p = &mut entry.placement;
    p.place(at);
    // The tags stay on the halves from here on: a later place moves the
    // corners alone.
    if fresh && let Some(v) = tag_vram {
        legaia_render_kernels::scene_lighting::tag_emissive_meshes(
            raw,
            &mut p.vram,
            &mut p.color,
            v,
        );
    }
    if let Some(c) = census {
        record(c, &p.vram);
    }
    let (vm, cm) = meshes.entry(slot).or_insert((None, None));
    let v = &p.vram;
    let rewrote = vm.as_mut().is_some_and(|m| {
        r.rewrite_vram_mesh_positions(
            m,
            &v.positions,
            &v.uvs,
            &v.cba_tsb,
            &v.normals,
            &v.colors,
            &v.indices,
        )
        .is_ok()
    });
    if !rewrote {
        *vm = upload_vram(v);
    }
    let c = &p.color;
    let rewrote = cm.as_mut().is_some_and(|m| {
        r.rewrite_color_mesh_positions(m, &c.positions, &c.colors, &c.indices, &c.blend)
            .is_ok()
    });
    if !rewrote {
        *cm = upload_color(c);
    }
}

/// [`upload_color_half`] of a mesh a vertex morph moved, at the places of its
/// `rest` mesh in the model's walk.
fn upload_morphed_color(
    r: &legaia_engine_render::Renderer,
    m: &legaia_tmd::mesh::ColorMesh,
    rest: Option<&UploadedColorMesh>,
) -> Option<UploadedColorMesh> {
    let walk = rest.and_then(|u| u.link_walk_of(m.indices.len()));
    r.upload_color_mesh_linked(&m.positions, &m.colors, &m.indices, &m.blend, walk)
        .ok()
}

/// Upload an untextured mesh half; `None` when the renderer refuses it.
fn upload_color_half(
    r: &legaia_engine_render::Renderer,
    m: &legaia_tmd::mesh::ColorMesh,
) -> Option<UploadedColorMesh> {
    r.upload_color_mesh_blended(&m.positions, &m.colors, &m.indices, &m.blend)
        .ok()
}

/// Upload a broken-up body's two halves, a half with no shard as `None`.
fn upload_shards(
    r: &legaia_engine_render::Renderer,
    vmesh: &legaia_tmd::mesh::VramMesh,
    cmesh: &legaia_tmd::mesh::ColorMesh,
) -> NpcPosedHalves {
    let textured = (!vmesh.indices.is_empty())
        .then(|| {
            r.upload_vram_mesh(
                &vmesh.positions,
                &vmesh.uvs,
                &vmesh.cba_tsb,
                &vmesh.normals,
                &vmesh.colors,
                &vmesh.indices,
            )
            .ok()
        })
        .flatten();
    let color = (!cmesh.is_empty())
        .then(|| {
            r.upload_color_mesh_blended(
                &cmesh.positions,
                &cmesh.colors,
                &cmesh.indices,
                &cmesh.blend,
            )
            .ok()
        })
        .flatten();
    (textured, color)
}
