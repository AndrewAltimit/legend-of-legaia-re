//! Per-frame render-pass builders for `handle_redraw`, extracted from
//! `redraw.rs` (mechanical split; behavior-preserving). Each method moves a
//! self-contained, read-only render-pass block verbatim out of the monolithic
//! redraw handler and returns the owned GPU resources / matrices it produced.

use super::super::*;
use super::redraw_draws::SeatSet;
use legaia_engine_render::{DRAW_ORDER_FAR_CORNER, DRAW_ORDER_NEAR_BUCKETS, DRAW_ORDER_NEAR_CLEAN};
use legaia_engine_world_views::battle_draws::TableClipPlace;
use legaia_engine_world_views::effect_draws::{EyeKind, eye_placed};

/// A move-VM part's `DRAW_ORDER_*` word: its colour word's far-corner link
/// and its `+0x10`'s ten nearer buckets, which PSX mode reads.
fn fx_part_order(p: &legaia_engine_world_views::effect_draws::FxPartModel) -> u8 {
    (u8::from(p.far_corner) * DRAW_ORDER_FAR_CORNER)
        | (u8::from(p.draw.near_buckets) * DRAW_ORDER_NEAR_BUCKETS)
}

/// Decoded cutscene camera inputs to the retail PSX GTE model:
/// `(focus, pitch_radians, yaw_radians, roll_radians, h, tr_eye)`. See
/// [`PlayWindowApp::cutscene_view`].
pub(in crate::window) type CutsceneCam = ([f32; 3], f32, f32, f32, f32, [f32; 3]);

/// Add the corners `more` marks to a per-vertex cue-skip list (empty = none).
fn merge_cue_skip(skip: &mut Vec<bool>, more: &[bool]) {
    if skip.is_empty() {
        skip.extend_from_slice(more);
    } else {
        for (k, m) in skip.iter_mut().zip(more) {
            *k |= m;
        }
    }
}

/// The scripted shot as the resolver's view type.
fn cutscene_view(cam: CutsceneCam) -> legaia_engine_camera::psx_camera::FieldCameraView {
    let (focus, pitch, yaw, roll, h, tr_eye) = cam;
    legaia_engine_camera::psx_camera::FieldCameraView {
        focus,
        pitch,
        yaw,
        roll,
        h,
        tr_eye,
    }
}

impl PlayWindowApp {
    /// Record the field camera this frame is drawn through
    /// ([`PlayWindowApp::last_frame_field_view`]), the view the next sim
    /// tick's framebuffer grabs project through.
    pub(in crate::window) fn note_frame_field_view(&mut self, cutscene_cam: Option<CutsceneCam>) {
        self.frame_cutscene_view = cutscene_cam.map(cutscene_view);
        // The fog pool's next render step is simulation, so it projects
        // through the shot as the camera stored it, never the smooth
        // camera's lead (`frame_step::scripted_view_led`).
        self.session.field_fog_shot = match self.frame_cutscene_view {
            Some(_) if !self.host_view().lead.is_stored() => {
                Some(legaia_engine_field::frame_step::scripted_view(
                    &self.session.camera,
                    self.host_view().scripted_target(),
                ))
            }
            shot => shot,
        };
        self.last_frame_field_view = self
            .host_view()
            .frame(self.frame_cutscene_view)
            .field_view();
    }

    /// The world, scene camera and scene box this frame's projections read
    /// (`legaia_engine_world_views::screen_passes::HostView`, the seam the
    /// browser play page reads through too).
    pub(in crate::window) fn host_view(
        &self,
    ) -> legaia_engine_world_views::screen_passes::HostView<'_> {
        legaia_engine_world_views::screen_passes::HostView::new(
            &self.session.host.world,
            &self.session.camera,
            self.scene_aabb,
        )
        .presented()
        .through(self.debug_orbit_frame())
    }

    /// The mood enhanced lighting lights this frame under
    /// (`legaia_engine_screens::field_frame::lighting_mood`, the answer the
    /// browser play page reads too).
    pub(in crate::window) fn lighting_mood(
        &self,
    ) -> legaia_render_kernels::scene_lighting::LightingMood {
        legaia_engine_screens::field_frame::lighting_mood(
            Some(&self.session.host),
            &self.options_state.lighting_time_of_day,
        )
    }

    /// Stage this frame's volumetric ground-fog bank on the renderer, or
    /// clear it - the browser play page's `_drawFogVolume` twin.
    ///
    /// The bank is the engine's (`World::fog_volume_frame`, `None` with the
    /// toggle down or outside a field scene / battle); this host owns only
    /// the matrix of the bank's space. A field bank is in retail Y-down world
    /// units, which `cam` already maps (it carries the field frame's Y
    /// negation); a battle bank is in raw stage units, which every battle
    /// draw maps through `cam * battle_stage_model()`. The boot UI, the world
    /// map and the in-world minigame venues (their own VRAM and camera) draw
    /// none; a scripted shot and the `F3` debug vantage do - the bank is world
    /// geometry, and `cam` is that frame's own matrix.
    pub(in crate::window) fn stage_fog_volume(
        &self,
        r: &legaia_engine_render::Renderer,
        cam: Mat4,
        in_world_map: bool,
    ) {
        use legaia_render_kernels::fog_volume::{FOG_LAYERS, FogSpace, MESH_DIM, SIM_DIM};
        let world = &self.session.host.world;
        let venue = self.baka_gpu.is_some()
            || self.muscle_gpu.is_some()
            || self.fishing_gpu.is_some()
            || self.dance_venue_gpu.is_some()
            || self.slot_gpu.is_some();
        // A menu-overlay screen that owns the frame (a shop, the casino prize
        // counter) draws no field: the 3D pass is skipped and the frame
        // clears black, so the field's mist bank must not draw over the black
        // either. It did, as a grey haze behind every shop window in a misty
        // scene; the browser page's black backdrop sits over its GL canvas.
        let frame = if self.boot_ui.is_active()
            || self.menu_runtime.covers_field()
            || in_world_map
            || venue
        {
            None
        } else {
            world.fog_volume_frame()
        };
        let Some(f) = frame else {
            r.set_fog_volume(None);
            return;
        };
        let world_to_clip = match f.space {
            FogSpace::Field => cam,
            FogSpace::Battle => cam * Self::battle_stage_model(),
        };
        let positions = f.mesh_positions();
        r.set_fog_volume(Some(&legaia_engine_render::FogVolumeDraw {
            world_to_clip,
            sim_origin: f.sim_origin,
            sim_cell: f.sim_cell,
            sim_dim: SIM_DIM as u32,
            density: &f.density,
            mesh_origin: f.mesh_origin,
            mesh_cell: f.mesh_cell,
            mesh_dim: MESH_DIM as u32,
            mesh_positions: &positions,
            ground_gen: f.ground_gen,
            // Enhanced lighting: the mist sits in the scene's mood light.
            color: legaia_engine_screens::field_frame::fog_volume_color(
                f.color,
                self.dynamic_lighting,
                &self.lighting_mood(),
            ),
            opacity: f.opacity,
            height: f.height,
            layers: FOG_LAYERS,
            drift: f.drift,
            shader_constants: f.space.shader_constants(),
            soft_distance: f.space.soft_distance(),
            spill_phase: f.spill_phase(),
            spill_constants: legaia_render_kernels::fog_volume::FOG_SPILL_CONSTANTS,
            haze_constants: legaia_render_kernels::fog_volume::FOG_HAZE_CONSTANTS,
            ground: f
                .ground_tex
                .as_ref()
                .map(|g| legaia_engine_render::FogGroundTexture {
                    uv_rect: f.ground_uv_rect(),
                    w: g.w,
                    h: g.h,
                    texels: g.texels,
                    ground_gen: g.ground_gen,
                }),
        }));
    }

    /// This frame's scene camera, raw retail Y-down world frame.
    ///
    /// **Which camera owns the frame is the shared resolver's answer**
    /// (`camera_view::resolve_field_camera`), the same call the browser play
    /// page makes: a scripted op-`0x45` shot wins over every mode-derived
    /// camera (the world map included - map01's opening leg is the retail
    /// Rim Elm aerial fly-in; the caller only passes `cutscene_cam` in
    /// world-map mode when the running timeline actually staged camera
    /// params), then the two world-map vantages, then the field follow
    /// camera, and `HostDebugOrbit` when there is no player to follow. The
    /// matrix is `camera_frame::frame_vp` for every one of those arms.
    ///
    /// Two arms stay host-side, and neither is a second answer to the
    /// resolver's question:
    ///
    /// - **Battle.** The resolver covers walkable scenes only; the battle
    ///   camera is its own kernel (`battle_cam_script::battle_vp`, stepped by
    ///   `window::battle_cam` against the battle phase model), and the page
    ///   runs that kernel too. Folding it in would mean a `FieldCameraFrame`
    ///   variant carrying the battle phase state, which buys no sharing the
    ///   kernel does not already give.
    /// - **The `F3` debug orbit and `HostDebugOrbit`.** Both are this host's
    ///   own vantage (`camera_mvp`); the page has its own orbit with the same
    ///   three knobs.
    ///
    /// `FIELD_WORLD_FLIP` cancels the resolver's Y-up frame, so the whole
    /// composition runs on raw retail Y-down world coordinates.
    pub(in crate::window) fn compute_scene_camera(
        &self,
        aspect: f32,
        in_world_map: bool,
        cutscene_cam: Option<CutsceneCam>,
    ) -> Mat4 {
        let world = &self.session.host.world;
        if cutscene_cam.is_none() && world.mode == SceneMode::Battle {
            // Stage-dome battle: the retail phase-scripted camera; with no
            // stage, the animated enemies. One selector, shared with the FX
            // passes.
            return self.battle_scene_mvp(aspect);
        }
        if cutscene_cam.is_none() && !in_world_map && self.field_debug_camera {
            // Wide debug orbit vantage (`F3` toggles), in the same
            // one-world-negation field frame as the follow camera.
            return self.camera_mvp(aspect) * FIELD_WORLD_FLIP;
        }
        let frame = self.host_view().frame(cutscene_cam.map(cutscene_view));
        let vp = legaia_engine_field::camera_frame::frame_vp(
            &frame,
            (self.scene_aabb.0, self.scene_aabb.1),
            aspect,
        )
        .map(|m| Mat4::from_cols_array(&m))
        .unwrap_or_else(|| self.camera_mvp(aspect));
        vp * FIELD_WORLD_FLIP
    }

    /// The retail camera this frame's move-VM part draws resolve their
    /// `+0x52` camera-relative bits against
    /// (`legaia_render_kernels::gte::camera_relative_model_prefix`, the port of
    /// `FUN_8001CF50`'s placement), picked by the same selection
    /// [`Self::compute_scene_camera`] makes: the stage-dome battle camera, or
    /// the resolver's frame in the field frame. `None` where this host draws
    /// through a vantage of its own (the stage-less battle orbit, the `F3`
    /// debug orbit, `HostDebugOrbit`, the overworld top view): with no retail
    /// rotation there is nothing to undo, and the parts draw as composed.
    /// The browser play page makes the same selection (`play_battle_fx.rs`).
    pub(in crate::window) fn part_camera_pose(
        &self,
        in_world_map: bool,
        cutscene_cam: Option<CutsceneCam>,
    ) -> Option<legaia_render_kernels::gte::PartCameraPose> {
        use legaia_render_kernels::gte::PartCameraPose;
        let world = &self.session.host.world;
        if cutscene_cam.is_none() && world.mode == SceneMode::Battle {
            return self
                .battle_stage_mesh
                .is_some()
                .then(|| PartCameraPose::from_battle(&world.battle_draw_pose()));
        }
        if cutscene_cam.is_none() && !in_world_map && self.field_debug_camera {
            return None;
        }
        self.host_view()
            .part_camera_pose(cutscene_cam.map(cutscene_view))
    }

    /// The overworld curvature's `clip.w`-to-`SZ` factor for this frame's
    /// scene pass (`overworld_curvature::frame_curve_scale`), over the same
    /// frame [`Self::compute_scene_camera`] resolves - `0.0` off the kingdom
    /// overworld or under a camera with no retail eye. The browser play page
    /// stages its `u_curve` from the same kernel.
    pub(in crate::window) fn overworld_curve_scale(
        &self,
        cutscene_cam: Option<CutsceneCam>,
    ) -> f32 {
        self.host_view()
            .curve_scale(cutscene_cam.map(cutscene_view))
    }

    /// Battle body `ai`'s draw plan under the camera the battle actor pass
    /// projects with - the same call `redraw.rs` makes for the body's cue.
    fn body_draw_plan(&self, ai: usize) -> Option<legaia_engine_core::world::BattleActorDrawPlan> {
        let world = &self.session.host.world;
        if world.mode != SceneMode::Battle {
            return None;
        }
        let pose = self
            .battle_stage_mesh
            .is_some()
            .then(|| world.battle_draw_pose());
        world.battle_actor_draw_plan(
            ai,
            pose.as_ref(),
            BATTLE_WORLD_SCALE,
            self.battle_stage_outdoor,
        )
    }

    /// Battle body `ai`'s body-to-view map under the same camera, for the
    /// shatter renderer's sweep rows (`legaia_engine_world_views::battle_draws::battle_shatter_view`).
    fn body_shatter_view(&self, ai: usize) -> [[f32; 3]; 3] {
        let world = &self.session.host.world;
        let pose = self
            .battle_stage_mesh
            .is_some()
            .then(|| world.battle_draw_pose());
        legaia_engine_world_views::battle_draws::battle_shatter_view(
            world,
            ai,
            pose.as_ref(),
            BATTLE_WORLD_SCALE,
        )
    }

    /// Battle body `ai`'s mesh broken by the shatter renderer
    /// (`legaia_render_kernels::shatter`, the port of `FUN_80029888` /
    /// `FUN_80029DD8`): the TMD's local triangles through the kernel, then
    /// each object's live pose, then the same per-body passes the posed
    /// rebuild takes (Rot limb dimming before the split, the texture-slot
    /// relocation and the colour word's blend after). The browser play
    /// page runs the same kernel (`play_battle_actor_shatter`).
    fn shattered_battle_mesh(
        &self,
        r: &legaia_engine_render::Renderer,
        ai: usize,
        actor: &legaia_engine_core::world::Actor,
        tmd_idx: usize,
        input: &legaia_render_kernels::shatter::ShatterInput,
    ) -> Option<(UploadedVramMesh, bool)> {
        let (tmd, raw) = self.scene_tmd_data.get(tmd_idx)?;
        let masked = legaia_engine_world_views::battle_draws::battle_drawn_objects(
            &self.session.host.world,
            ai,
            tmd.objects.len(),
        )
        .map(|d| legaia_engine_battle::battle_attach_swap::mask_tmd(tmd, &d));
        let tmd = masked.as_ref().unwrap_or(tmd);
        let (mut local, object_ids) = legaia_tmd::mesh::tmd_to_vram_mesh_with_object_ids(tmd, raw);
        // A Rot-dimmed limb's shards draw on its baked cue, as its whole
        // corners do: one mark a shard corner, off the vertex it came from.
        let mut cue_skip: Vec<bool> = Vec::new();
        if actor.battle_animation.is_some()
            && let Some(dimmed) = legaia_engine_world_views::battle_draws::dim_posed_battle_mesh(
                &self.session.host.world,
                ai,
                tmd,
                raw,
                &mut local.colors,
            )
        {
            cue_skip = local
                .indices
                .iter()
                .map(|&v| dimmed.get(v as usize).copied().unwrap_or(false))
                .collect();
        }
        // The drawn pose (`World::battle_draw_pose_frame`, the field's
        // `World::field_draw_pose_frame`).
        let w = &self.session.host.world;
        let lerped = w
            .battle_draw_pose_frame(ai)
            .or_else(|| w.field_draw_pose_frame(ai));
        let bones = lerped
            .or(actor.pose_frame.as_ref())
            .map_or(&[][..], |p| p.bone_outputs.as_slice());
        let rotate = actor.battle_animation.is_some()
            || self.session.host.world.player_actor_slot == Some(ai as u8);
        let view = self.body_shatter_view(ai);
        // Under PSX mode the shards stand where the GTE puts them, as a whole
        // body's corners do (`ActorGtePlace::battle`): `FUN_80029DD8` hands
        // each moved vertex to `RTPT` under the object's own matrix, and the
        // sweep measures the centroid through that matrix too. An `f32` pose
        // over the local shard stands most corners of Freed's assembly
        // (PROT 0912 arms 8 and 9) a pixel off retail's packets.
        let gte = self.battle_actor_place(r).and_then(|place| {
            let (pos, angles, scale) =
                legaia_engine_world_views::battle_draws::battle_body_gte_inputs(w, ai)?;
            let gte_bones = place.bones_at(pos, angles, scale, bones);
            object_ids
                .iter()
                .all(|&o| (o as usize) < gte_bones.len())
                .then(|| (place, gte_bones, place.eye_translation(pos)))
        });
        let mut vmesh = match &gte {
            Some((place, gte_bones, node_t)) => {
                legaia_render_kernels::shatter::shatter_vram_mesh_placed(
                    &local,
                    &object_ids,
                    input,
                    |o| {
                        legaia_render_kernels::shatter::gte_sweep_frame(
                            &gte_bones[o as usize],
                            *node_t,
                        )
                    },
                    |o, v, off| {
                        legaia_render_kernels::shatter::shard_eye_point(
                            &gte_bones[o as usize],
                            v,
                            off,
                        )
                    },
                    |e| place.world_of_eye(e),
                )
            }
            None => {
                // A sweep row measures each object in its pose: Freed's
                // re-forming body (PROT 0912 arm 7's row 1) comes together
                // from the floor up.
                let sweep =
                    |o| legaia_render_kernels::shatter::bone_sweep_frame(bones, o, rotate, &view);
                let mut mesh = legaia_render_kernels::shatter::shatter_vram_mesh(
                    &local,
                    &object_ids,
                    input,
                    bones,
                    rotate,
                    sweep,
                );
                // The depth window holds on a clean frame too: a shard about
                // to pass the lens is not drawn.
                if let Some(eye) = legaia_engine_world_views::battle_draws::battle_shard_eyes(
                    w,
                    ai,
                    &w.battle_draw_pose(),
                    bones,
                    (&local.positions, &local.indices, &object_ids),
                    input,
                    sweep,
                ) {
                    legaia_render_kernels::shatter::collapse_unlinked_shards(
                        &mut mesh.positions,
                        &eye,
                    );
                }
                mesh
            }
        };
        if let Some(slot) = actor.battle_tex_slot {
            for ct in &mut vmesh.cba_tsb {
                ct[0] = legaia_actor_formats::monster_archive::relocate_cba(ct[0], slot);
                ct[1] = legaia_actor_formats::monster_archive::relocate_tsb(ct[1], slot);
            }
        }
        if let Some(plan) = self.body_draw_plan(ai) {
            plan.apply_body_blend(&mut vmesh.cba_tsb);
        }
        if vmesh.indices.is_empty() {
            return None;
        }
        r.upload_vram_mesh_linked(
            &vmesh.positions,
            &vmesh.uvs,
            &vmesh.cba_tsb,
            &vmesh.normals,
            &vmesh.colors,
            &vmesh.indices,
            None,
            &cue_skip,
        )
        .map_err(|e| log::warn!("shattered mesh upload: {e:#}"))
        .ok()
        .map(|m| (m, gte.is_some()))
    }

    /// Each battle body's **untextured half** this frame, by actor slot: its
    /// `F*` / `G*` prims, which the textured builders skip and retail's body
    /// draw hands to the prim dispatcher's untextured leaves
    /// (`legaia_engine_world_views::battle_draws::battle_body_color_mesh_posed`),
    /// posed, morphed and masked as the textured mesh is, with the colour
    /// word's ABE ORed over the ABR the body's textured packets carry
    /// (`BattleActorDrawPlan::apply_body_blend_color`). Built only for a body
    /// whose TMD holds an untextured group (a header walk), so the frame cost
    /// is one colour build of those few bodies. A shattering body draws no
    /// untextured half (not modelled); the after-image ghosts' halves are
    /// `build_battle_ghost_uploads`'.
    /// The browser page's twin is `play_battle_actor_color_*`.
    /// The GTE placement this redraw's battle bodies take: PSX mode, a fight
    /// on screen and the drawn camera (`World::battle_draw_pose`, the pose
    /// `battle_dome_camera_mvp` draws through). `None` keeps the `f32` skin,
    /// as does `LEGAIA_DIAG_FLOAT_BATTLE=1` (a probe).
    pub(super) fn battle_actor_place(
        &self,
        r: &legaia_engine_render::Renderer,
    ) -> Option<legaia_render_kernels::gte::ActorGtePlace> {
        (r.psx_mode()
            && self.session.host.world.mode == SceneMode::Battle
            && std::env::var_os("LEGAIA_DIAG_FLOAT_BATTLE").is_none())
        .then(|| {
            legaia_render_kernels::gte::ActorGtePlace::battle(
                &self.session.host.world.battle_draw_pose(),
            )
        })
    }

    /// The GTE state of each object of battle body `ai` posed by `bones`
    /// (`FUN_80048A08`): its drawn root and facing, its `+0x24` / `+0x28`
    /// pitch and roll and its `+0x72` scale, as `actor_model` composes them.
    /// Filled into `out` (cleared first); `false` for a body the placement
    /// leaves on the `f32` skin: one whose floor clip or shatter reads its
    /// mesh space.
    pub(super) fn battle_body_bones(
        &self,
        place: &legaia_render_kernels::gte::ActorGtePlace,
        ai: usize,
        bones: &[([i16; 3], [i16; 3])],
        out: &mut Vec<legaia_render_kernels::gte::ActorGteBone>,
    ) -> bool {
        out.clear();
        if self.body_draw_plan(ai).is_some_and(|p| p.shatter.is_some()) {
            return false;
        }
        let Some((pos, angles, scale)) =
            legaia_engine_world_views::battle_draws::battle_body_gte_inputs(
                &self.session.host.world,
                ai,
            )
        else {
            return false;
        };
        place.bones_at_into(pos, angles, scale, bones, out);
        true
    }

    /// Battle body `ai`'s `(textured, untextured)` halves at their places in
    /// the one walk retail's body draw `FUN_80048A08` links them in, channel by
    /// channel. `None` on both where the frame draws one half only, and for a
    /// body the table renderer draws, whose clipped and fanned halves count
    /// their own primitives.
    fn battle_body_link_walks(
        &self,
        ai: usize,
        tmd: &legaia_tmd::Tmd,
        raw: &[u8],
        channels: Option<&[u32]>,
    ) -> (
        Option<legaia_engine_render::LinkWalk>,
        Option<legaia_engine_render::LinkWalk>,
    ) {
        let world = &self.session.host.world;
        if !legaia_tmd::mesh::has_untextured_prims(tmd, raw)
            || std::env::var_os("LEGAIA_DIAG_NO_BODY_UNTEXTURED").is_some()
            || legaia_engine_world_views::battle_draws::battle_actor_table_rendered(world, ai)
        {
            return (None, None);
        }
        super::redraw_stage::body_link_walks_in(tmd, raw, channels)
    }

    pub(super) fn build_battle_body_color_meshes(
        &self,
        r: &legaia_engine_render::Renderer,
    ) -> (Vec<Option<UploadedColorMesh>>, Vec<bool>) {
        let world = &self.session.host.world;
        let mut out: Vec<Option<UploadedColorMesh>> =
            (0..world.actors.len()).map(|_| None).collect();
        // Sized on the first placed body: a frame with none allocates nothing.
        let mut exact_out = Vec::new();
        let place = self.battle_actor_place(r);
        let mut scratch = self.exact_scratch.borrow_mut();
        let gte = &mut scratch.gte;
        // A/B diagnostic: draw the bodies textured-only, as before the
        // untextured half was ported.
        if world.mode != SceneMode::Battle
            || std::env::var_os("LEGAIA_DIAG_NO_BODY_UNTEXTURED").is_some()
        {
            return (out, exact_out);
        }
        for (ai, actor) in world.actors.iter().enumerate() {
            if !actor.active {
                continue;
            }
            let Some(tmd_idx) = actor.tmd_binding else {
                continue;
            };
            let Some((tmd, raw)) = self.scene_tmd_data.get(tmd_idx) else {
                continue;
            };
            if !legaia_tmd::mesh::has_untextured_prims(tmd, raw) {
                continue;
            }
            let plan = self.body_draw_plan(ai);
            if plan.as_ref().is_some_and(|p| p.shatter.is_some()) {
                continue;
            }
            let pose = world
                .battle_draw_pose_frame(ai)
                .or(actor.pose_frame.as_ref());
            let morphed = world.battle_morphed_tmd(ai, tmd);
            let unmorphed = morphed.is_none();
            let tmd = morphed.as_ref().unwrap_or(tmd);
            let masked = legaia_engine_world_views::battle_draws::battle_drawn_objects(
                world,
                ai,
                tmd.objects.len(),
            )
            .filter(|d| !d.iter().all(|&drawn| drawn))
            .map(|d| self.masked_body_tmd(unmorphed, tmd_idx, tmd, raw, &d));
            let tmd = masked.as_deref().unwrap_or(tmd);
            // The vertex each corner of a CPU-clipped half came from.
            let mut clip_sources: Option<Vec<u32>> = None;
            let mesh = match pose {
                Some(pose) => {
                    let rotate = actor.battle_animation.is_some()
                        || world.player_actor_slot == Some(ai as u8);
                    // Under PSX mode the corners stand where the GTE puts
                    // them (`ActorGtePlace::battle`), in the battle's
                    // world-scaled render frame.
                    let bones = place
                        .as_ref()
                        .filter(|p| self.battle_body_bones(p, ai, &pose.bone_outputs, gte))
                        .map(|_| &*gte);
                    let placed = |o: usize, v: [i16; 3]| match (&place, &bones) {
                        (Some(p), Some(b)) => p.world(b.get(o), v),
                        _ => [0.0; 3],
                    };
                    // A raised body's corners, for the table renderer's
                    // clip below (`build_posed_actor_overrides` logs the
                    // textured half's the same way).
                    let clip = bones.and(table_clip_on_cpu(
                        world,
                        ai,
                        self.body_draw_plan(ai).as_ref(),
                    ));
                    let log: std::cell::RefCell<Vec<(usize, [i16; 3])>> = Default::default();
                    let at = |o: usize, v: [i16; 3]| {
                        if clip.is_some() {
                            log.borrow_mut().push((o, v));
                        }
                        placed(o, v)
                    };
                    if bones.is_some() {
                        mark_exact(&mut exact_out, ai, world.actors.len());
                    }
                    let mut mesh =
                        legaia_engine_world_views::battle_draws::battle_body_color_mesh_placed(
                            world,
                            ai,
                            tmd,
                            raw,
                            &pose.bone_outputs,
                            rotate,
                            bones
                                .is_some()
                                .then_some(&at as &dyn Fn(usize, [i16; 3]) -> [f32; 3]),
                        );
                    let corners = log.into_inner();
                    if let (Some(tc), Some(m)) = (clip, mesh.as_mut())
                        && corners.len() == m.positions.len()
                    {
                        let effect: Vec<_> =
                            pose.bone_outputs.iter().map(|&k| tc.object(k)).collect();
                        clip_sources = Some(
                            legaia_engine_world_views::battle_draws::table_clip_color_mesh(
                                m,
                                &corners,
                                &effect,
                                &tc,
                                &TableClipPlace {
                                    world: &placed,
                                    screen: &|o, v| match (&place, &bones) {
                                        (Some(p), Some(b)) => b.get(o).map_or([0; 2], |b| {
                                            p.battle_screen_point(b.eye_point(v))
                                        }),
                                        _ => [0; 2],
                                    },
                                },
                            ),
                        );
                    }
                    mesh
                }
                None => legaia_engine_world_views::battle_draws::battle_body_color_mesh(tmd, raw)
                    .map(|(m, _)| m),
            };
            let Some(mut mesh) = mesh else {
                continue;
            };
            // The corners the posed build dimmed draw on their baked Rot cue
            // in place of the body's (`LimbDimPlan::dimmed_vertices`).
            let mut cue_skip = pose
                .and_then(|_| {
                    legaia_engine_world_views::battle_draws::battle_body_color_dimmed(
                        world, ai, tmd, raw,
                    )
                })
                .map(|k| match &clip_sources {
                    Some(from) => from
                        .iter()
                        .map(|&v| k.get(v as usize).copied().unwrap_or(false))
                        .collect(),
                    None => k,
                })
                .filter(|k| k.len() == mesh.positions.len())
                .unwrap_or_default();
            // The slab keeps none of it.
            if mesh.indices.is_empty() {
                continue;
            }
            // A raised `+0x42` draws through the table renderer, which sets
            // each page's rule from the word and fans each quad from its
            // first corner.
            let fans =
                legaia_engine_world_views::battle_draws::battle_actor_table_rendered(world, ai);
            if let Some(plan) = plan.as_ref() {
                plan.apply_body_blend_color_on(&mut mesh, fans);
                if !fans && clip_sources.is_none() {
                    legaia_engine_world_views::battle_draws::carry_body_draw_modes(
                        world, ai, None, tmd, raw, &mut mesh,
                    );
                }
            }
            if fans && clip_sources.is_none() {
                for v in mesh.fan_quads_from_first_corner_sources() {
                    if let Some(&k) = cue_skip.get(v as usize) {
                        cue_skip.push(k);
                    }
                }
            }
            // The posed textured half draws at its places in the same walk; a
            // rest mesh counts its own (`build_posed_actor_overrides`).
            let walk = actor.pose_frame.is_some().then(|| {
                let channels = legaia_engine_world_views::battle_draws::battle_object_draw_order(
                    world,
                    ai,
                    tmd.objects.len(),
                );
                self.battle_body_link_walks(ai, tmd, raw, channels.as_deref())
                    .1
            });
            match r.upload_color_mesh_cue_skipped(
                &mesh.positions,
                &mesh.colors,
                &mesh.indices,
                &mesh.blend,
                walk.flatten(),
                &cue_skip,
            ) {
                Ok(m) => out[ai] = Some(m),
                Err(e) => log::warn!("battle body colour upload: {e:#}"),
            }
        }
        (out, exact_out)
    }

    /// Battle body TMD `tmd` with the objects outside `drawn` emptied
    /// (`battle_attach_swap::mask_tmd`): scene TMD `tmd_idx`'s memoised copy
    /// (`MaskedTmdMemo`) when `tmd` is that TMD as it stands, a fresh one
    /// when this frame's clip morph blended it.
    fn masked_body_tmd(
        &self,
        unmorphed: bool,
        tmd_idx: usize,
        tmd: &legaia_tmd::Tmd,
        raw: &[u8],
        drawn: &[bool],
    ) -> std::rc::Rc<legaia_tmd::Tmd> {
        if unmorphed {
            self.masked_tmds.borrow_mut().get(tmd_idx, tmd, raw, drawn)
        } else {
            std::rc::Rc::new(legaia_engine_battle::battle_attach_swap::mask_tmd(
                tmd, drawn,
            ))
        }
    }

    pub(super) fn build_posed_actor_overrides(
        &self,
        r: &legaia_engine_render::Renderer,
    ) -> (
        Vec<Option<UploadedVramMesh>>,
        Option<UploadedColorMesh>,
        bool,
        bool,
        Vec<bool>,
    ) {
        // Keyed by actor slot, not by TMD: two bodies on one TMD (a formation's
        // twin monsters, a scene's NPCs on one model) each carry their own
        // frame, relocation and blend word, and retail posts each its own
        // packets.
        let mut posed_overrides: Vec<Option<UploadedVramMesh>> =
            (0..self.session.host.world.actors.len())
                .map(|_| None)
                .collect();
        // The player's untextured colour half follows the same
        // per-frame pose - rebuilt below alongside the textured
        // override, drawn instead of the static rest-pose colour
        // mesh at the draw site.
        let mut player_color_posed: Option<UploadedColorMesh> = None;
        let mut player_exact = false;
        let mut player_clipped = false;
        let exact = self.exact_actor_place(r, true);
        let battle_place = self.battle_actor_place(r);
        // Sized on the first placed body: a frame with none allocates nothing.
        let mut posed_exact = Vec::new();
        let mut scratch = self.exact_scratch.borrow_mut();
        let super::ExactScratch {
            gte: player_gte,
            battle_gte,
            posed: posed_meshes,
            posed_bins,
            ..
        } = &mut *scratch;
        if posed_meshes.len() < self.session.host.world.actors.len() {
            posed_meshes.resize_with(self.session.host.world.actors.len(), Default::default);
        }
        let player_slot = self.session.host.world.player_actor_slot;
        for (ai, actor) in self.session.host.world.actors.iter().enumerate() {
            if !actor.active {
                continue;
            }
            let Some(tmd_idx) = actor.tmd_binding else {
                continue;
            };
            // A body whose `+0x1BA` shatter word is up draws through the
            // shatter renderer (`FUN_80029888`): its triangles come apart,
            // so the mesh is rebuilt de-indexed this frame, posed or not.
            if let Some(input) = self.body_draw_plan(ai).and_then(|p| p.shatter) {
                if let Some((m, exact)) = self.shattered_battle_mesh(r, ai, actor, tmd_idx, &input)
                {
                    posed_overrides[ai] = Some(m);
                    if exact {
                        mark_exact(&mut posed_exact, ai, self.session.host.world.actors.len());
                    }
                }
                continue;
            }
            let Some(pose) = &actor.pose_frame else {
                // A battle body drawn off its rest mesh still takes its
                // colour word's blend (the capture / defeat fade, the
                // near-camera ghost): retail's dispatcher ORs it into every
                // packet whatever the pose. Only a blended body needs the
                // re-upload; an opaque one draws the resident rest mesh.
                let fans = legaia_engine_world_views::battle_draws::battle_actor_table_rendered(
                    &self.session.host.world,
                    ai,
                );
                if let Some(plan) = self.body_draw_plan(ai)
                    && (plan.semi_mode().is_some() || fans)
                    && let Some(rest) = self.battle_rest_vmesh.get(&tmd_idx)
                {
                    let mut mesh = rest.clone();
                    plan.apply_body_blend_on(&mut mesh.cba_tsb, fans);
                    if !fans {
                        plan.apply_flat_bank_colours(&mut mesh.colors, &mesh.indices);
                    }
                    if fans {
                        mesh.fan_quads_from_first_corner();
                    }
                    match r.upload_vram_mesh(
                        &mesh.positions,
                        &mesh.uvs,
                        &mesh.cba_tsb,
                        &mesh.normals,
                        &mesh.colors,
                        &mesh.indices,
                    ) {
                        Ok(m) => posed_overrides[ai] = Some(m),
                        Err(e) => log::warn!("blended rest mesh upload: {e:#}"),
                    }
                }
                continue;
            };
            let Some((tmd, raw)) = self.scene_tmd_data.get(tmd_idx) else {
                continue;
            };
            // The drawn pose: under the smooth camera a battle body's parts
            // step on the camera's phase (`World::battle_draw_pose_frame`).
            // The field's twin is the smooth field actors'
            // (`World::field_draw_pose_frame`).
            let w = &self.session.host.world;
            let lerped = w
                .battle_draw_pose_frame(ai)
                .or_else(|| w.field_draw_pose_frame(ai));
            let pose = lerped.unwrap_or(pose);
            // Battle actors and the field player carry per-object
            // rigid-transform clips (rotation matters), so use the
            // full `R·v + T` builder; other field actors keep the
            // translation-only ANM path unchanged.
            let is_field_player =
                player_slot == Some(ai as u8) && self.player_color_draw.map(|(_, s)| s) == Some(ai);
            // A script's look rotation (`4C 45`, `World::actor_look`) turns
            // one object of the field player - the head - on top of its
            // keyframe; the browser page folds the same kernel in.
            let looked;
            let pose = match (player_slot == Some(ai as u8) && actor.battle_animation.is_none())
                .then(|| {
                    self.session
                        .host
                        .world
                        .actor_look(legaia_engine_field::actor_look::LookKey::Player)
                })
                .flatten()
            {
                Some(look) => {
                    let mut p = pose.clone();
                    legaia_engine_field::actor_look::apply_look(&mut p.bone_outputs, look);
                    looked = p;
                    &looked
                }
                None => pose,
            };
            // `LEGAIA_DIAG_POSE_CSV=<file>`: the drawn pose of every battle
            // body and of the field player each redraw - tick, slot, clip,
            // cursor (12.4), whether the smooth draw carried it, then one
            // `tx ty tz rx ry rz` group per part, after a `|` the live pose's
            // groups, and after a second one the ground: the live pair, the
            // body pair, the heading, the mode word and the render flag - for a
            // per-frame continuity read of a clip switch, or a seat against a
            // recording's `body.csv`.
            if (actor.battle_animation.is_some() || player_slot == Some(ai as u8))
                && let Some(path) = std::env::var_os("LEGAIA_DIAG_POSE_CSV")
                && let Ok(mut f) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)
            {
                use std::io::Write as _;
                let p = actor.battle_animation.as_ref();
                let parts: Vec<String> = pose
                    .bone_outputs
                    .iter()
                    .map(|(t, r)| format!("{} {} {} {} {} {}", t[0], t[1], t[2], r[0], r[1], r[2]))
                    .collect();
                let live: Vec<String> = actor
                    .pose_frame
                    .iter()
                    .flat_map(|p| p.bone_outputs.iter())
                    .map(|(t, r)| format!("{} {} {} {} {} {}", t[0], t[1], t[2], r[0], r[1], r[2]))
                    .collect();
                let _ = writeln!(
                    f,
                    "{},{ai},{},{},{},{}|{}|{} {} {} {} {} {:08x} {:02x}",
                    self.tick_no,
                    p.map_or(-1, |p| i32::from(p.action_id())),
                    p.map_or(-1, |p| i32::from(p.cursor_sixteenths())),
                    u8::from(lerped.is_some()),
                    parts.join(","),
                    live.join(","),
                    actor.move_state.world_x,
                    actor.move_state.world_z,
                    actor.battle.seat.map_or(0, |s| s.0),
                    actor.battle.seat.map_or(0, |s| s.1),
                    actor.battle.facing_angle,
                    actor.battle.flag_word,
                    actor.battle.render_flag
                );
            }
            // The playing clip's morph lanes (`FUN_800495C8`, blended before
            // the draw and restored after it): the posed mesh is built from
            // a blended clone, the rest TMD stays untouched.
            let morphed = self.session.host.world.battle_morphed_tmd(ai, tmd);
            let unmorphed = morphed.is_none();
            let tmd = morphed.as_ref().unwrap_or(tmd);
            // A party seat draws the objects its per-channel model table
            // names for the playing stream's channels (`FUN_80048A08` after
            // the mesh-variant swap `FUN_8004CCD4`); the browser page's twin
            // is `play_battle_actor_hidden`.
            let masked = legaia_engine_world_views::battle_draws::battle_drawn_objects(
                &self.session.host.world,
                ai,
                tmd.objects.len(),
            )
            // Every object drawn is the TMD as it stands: no copy to mask.
            .filter(|d| !d.iter().all(|&drawn| drawn))
            .map(|d| self.masked_body_tmd(unmorphed, tmd_idx, tmd, raw, &d));
            let tmd = masked.as_deref().unwrap_or(tmd);
            // Under PSX mode the field player's vertices stand where the
            // GTE puts them (`ExactActorPlace`), in world space.
            let mut player_clip = None;
            let player_place = exact.as_ref().filter(|_| is_field_player).map(|place| {
                let w = &self.session.host.world;
                let (pos, heading) = w.field_draw_root(ai).unwrap_or((
                    [
                        actor.move_state.world_x as f32,
                        actor.move_state.world_y as f32,
                        actor.move_state.world_z as f32,
                    ],
                    f32::from(actor.move_state.render_26),
                ));
                let (pitch, roll) = w.player_draw_tilt();
                let yaw = (heading.round() as i32 + 2048).rem_euclid(4096) as u16;
                place.bones_at_into(
                    pos,
                    [pitch, yaw, roll],
                    w.player_render_scale(),
                    &pose.bone_outputs,
                    player_gte,
                );
                // Raised, it draws through the table renderer, which clips it
                // on the CPU as a battle body's is below.
                player_clip = legaia_engine_world_views::battle_draws::field_player_table_clip(
                    w,
                    pos,
                    [pitch, yaw, roll],
                    w.player_render_scale(),
                );
                (place, &*player_gte)
            });
            // Under PSX mode a battle body's corners stand where the GTE
            // puts them too (`ActorGtePlace::battle`).
            let battle_bones = battle_place
                .as_ref()
                .filter(|p| self.battle_body_bones(p, ai, &pose.bone_outputs, battle_gte))
                .map(|_| &*battle_gte);
            let at = |o: usize, v: [i16; 3]| match (&player_place, &battle_bones, &battle_place) {
                (Some((place, bones)), _, _) => place.world(bones.get(o), v),
                (None, Some(bones), Some(place)) => place.world(bones.get(o), v),
                _ => [0.0; 3],
            };
            player_exact |= player_place.is_some();
            if player_place.is_some() || battle_bones.is_some() {
                mark_exact(&mut posed_exact, ai, self.session.host.world.actors.len());
            }
            // `LEGAIA_DIAG_BATTLE_EYE=<path>`: each placed battle body's
            // textured triangles with their GTE eye-space corners, written
            // after the mesh is built (a trace of corner placement against a
            // state's packets).
            let eye_log: std::cell::RefCell<Vec<(usize, [i32; 3])>> = Default::default();
            let eye_diag =
                std::env::var_os("LEGAIA_DIAG_BATTLE_EYE").filter(|_| battle_bones.is_some());
            // A raised body under PSX mode clips on the CPU as the table
            // renderer does (`battle_draws::BattleTableClip`): each corner's
            // object and object-local vertex, for the clip's effect `Y` and
            // the placement of the corners it synthesises.
            let table_clip = match player_clip {
                Some(c) => Some(c),
                None => battle_bones.and_then(|_| {
                    table_clip_on_cpu(
                        &self.session.host.world,
                        ai,
                        self.body_draw_plan(ai).as_ref(),
                    )
                }),
            };
            player_clipped |= player_clip.is_some();
            let clip_place = TableClipPlace {
                world: &|o, v| at(o, v),
                screen: &|o, v| {
                    let on = match (&player_place, &battle_place, battle_bones) {
                        (Some((p, bones)), _, _) => bones.get(o).map(|b| (&p.0, b)),
                        (None, Some(p), Some(bones)) => bones.get(o).map(|b| (p, b)),
                        _ => None,
                    };
                    on.map_or([0; 2], |(p, b)| p.battle_screen_point(b.eye_point(v)))
                },
            };
            let corner_log: std::cell::RefCell<Vec<(usize, [i16; 3])>> = Default::default();
            let at_logged = |o: usize, v: [i16; 3]| {
                if eye_diag.is_some()
                    && let Some(b) = battle_bones.and_then(|b| b.get(o))
                {
                    eye_log.borrow_mut().push((o, b.eye_point(v)));
                }
                if table_clip.is_some() {
                    corner_log.borrow_mut().push((o, v));
                }
                at(o, v)
            };
            // Built into the slot's mesh from last frame, handed back after
            // the upload below.
            let mut vmesh = std::mem::take(&mut posed_meshes[ai]);
            if player_place.is_some() || battle_bones.is_some() {
                legaia_tmd::mesh::tmd_to_vram_mesh_posed_placed_into(
                    tmd,
                    raw,
                    &pose.bone_outputs,
                    Some(&at_logged),
                    &mut vmesh,
                    None,
                    posed_bins,
                );
            } else if actor.battle_animation.is_some() || player_slot == Some(ai as u8) {
                legaia_tmd::mesh::tmd_to_vram_mesh_posed_placed_into(
                    tmd,
                    raw,
                    &pose.bone_outputs,
                    None,
                    &mut vmesh,
                    None,
                    posed_bins,
                );
            } else {
                vmesh = legaia_tmd::mesh::tmd_to_vram_mesh_posed(tmd, raw, &pose.bone_outputs);
            }
            // A swapped-in variant links in its channel, not where its object
            // is stored (`battle_draws::battle_object_draw_order`).
            let channels = legaia_engine_world_views::battle_draws::battle_object_draw_order(
                &self.session.host.world,
                ai,
                tmd.objects.len(),
            );
            if let Some(channels) = &channels {
                let ids = legaia_tmd::mesh::tmd_to_vram_mesh_with_object_ids(tmd, raw).1;
                legaia_engine_world_views::battle_draws::order_by_channel(
                    &mut vmesh.indices,
                    &ids,
                    channels,
                );
            }
            // A body's halves at their places in one walk of its model, as an
            // NPC's (`body_link_walks`): the field lead's, and a fight's
            // bodies, whose untextured half `build_battle_body_color_meshes`
            // uploads on the pair's other walk.
            let in_battle = self.session.host.world.mode == SceneMode::Battle;
            let (mut vwalk, mut cwalk) = if in_battle {
                (
                    self.battle_body_link_walks(ai, tmd, raw, channels.as_deref())
                        .0,
                    None,
                )
            } else if is_field_player {
                super::redraw_stage::body_link_walks(tmd, raw)
            } else {
                (None, None)
            };
            if is_field_player {
                let cmesh = if player_place.is_some() {
                    let log: std::cell::RefCell<Vec<(usize, [i16; 3])>> = Default::default();
                    let logged = |o: usize, v: [i16; 3]| {
                        if player_clip.is_some() {
                            log.borrow_mut().push((o, v));
                        }
                        at(o, v)
                    };
                    let mut m = legaia_tmd::mesh::tmd_to_color_mesh_posed_with(
                        tmd,
                        raw,
                        &pose.bone_outputs,
                        &logged,
                    );
                    let corners = log.into_inner();
                    if let Some(tc) = player_clip.filter(|_| corners.len() == m.positions.len()) {
                        let effect: Vec<_> =
                            pose.bone_outputs.iter().map(|&k| tc.object(k)).collect();
                        let whole = m.indices.clone();
                        let sources =
                            legaia_engine_world_views::battle_draws::table_clip_color_mesh(
                                &mut m,
                                &corners,
                                &effect,
                                &tc,
                                &clip_place,
                            );
                        cwalk = cwalk.map(|w| w.rebuilt(source_prims(&whole, &sources)));
                    }
                    m
                } else {
                    legaia_tmd::mesh::tmd_to_color_mesh_posed_rot(tmd, raw, &pose.bone_outputs)
                };
                if !cmesh.is_empty() {
                    match r.upload_color_mesh_linked(
                        &cmesh.positions,
                        &cmesh.colors,
                        &cmesh.indices,
                        &cmesh.blend,
                        cwalk,
                    ) {
                        Ok(m) => player_color_posed = Some(m),
                        Err(e) => {
                            log::warn!("posed player colour upload: {e:#}")
                        }
                    }
                }
            }
            // The posed mesh is rebuilt from the raw TMD, so its
            // CBA/TSB are the nominal on-disc defaults. Re-apply the
            // per-slot relocation `battle_render_mesh` did for the
            // rest mesh, or the animated monster samples the wrong
            // VRAM page and renders white.
            if let Some(slot) = actor.battle_tex_slot {
                for ct in &mut vmesh.cba_tsb {
                    ct[0] = legaia_actor_formats::monster_archive::relocate_cba(ct[0], slot);
                    ct[1] = legaia_actor_formats::monster_archive::relocate_tsb(ct[1], slot);
                }
            }
            if let Some(path) = eye_diag.as_ref() {
                use std::io::Write as _;
                let eyes = eye_log.borrow();
                let h = battle_place.as_ref().map_or(0, |p| p.gte_h());
                if let Ok(mut f) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)
                {
                    let plan = self.body_draw_plan(ai);
                    let _ = writeln!(
                        f,
                        "body {ai} h {h} verts {} eyes {} tint {:x?} view_z {:?} draw_colour {:x?}",
                        vmesh.positions.len(),
                        eyes.len(),
                        plan.as_ref().map(|p| (p.tint.colour, p.tint.weight)),
                        plan.as_ref().map(|p| p.view_z),
                        plan.as_ref().map(|p| p.draw_colour)
                    );
                    let lit = legaia_tmd::mesh::tmd_to_vram_mesh_posed_rot_lit(
                        tmd,
                        raw,
                        &pose.bone_outputs,
                    )
                    .1;
                    if eyes.len() == vmesh.positions.len() {
                        for t in vmesh.indices.as_chunks::<3>().0 {
                            let c: Vec<String> = t
                                .iter()
                                .map(|&i| {
                                    let i = i as usize;
                                    let (o, e) = eyes[i];
                                    let uv = vmesh.uvs[i];
                                    let col = vmesh.colors[i];
                                    format!(
                                        "{},{},{},{},{},{:02x}{:02x}{:02x},{o},{}",
                                        e[0],
                                        e[1],
                                        e[2],
                                        uv[0],
                                        uv[1],
                                        col[0],
                                        col[1],
                                        col[2],
                                        lit.get(i).copied().flatten().map_or(
                                            String::from("-"),
                                            |l| format!(
                                                "{}/{}/{}/{:02x}{:02x}{:02x}",
                                                l.normal[0],
                                                l.normal[1],
                                                l.normal[2],
                                                l.object_rgb[0],
                                                l.object_rgb[1],
                                                l.object_rgb[2]
                                            )
                                        )
                                    )
                                })
                                .collect();
                            let ct = vmesh.cba_tsb[t[0] as usize];
                            let _ =
                                writeln!(f, "{} cba{:04x} tsb{:04x}", c.join(" "), ct[0], ct[1]);
                        }
                    }
                }
            }
            if vmesh.indices.is_empty() {
                posed_meshes[ai] = vmesh;
                continue;
            }
            // Rot limb dimming (`FUN_80048A08`), the browser page's twin in
            // `web-play::play_battle_limb_dim`. A dimmed corner draws on the
            // Rot cue baked into its colour in place of the body's cue
            // (`LimbDimPlan::dimmed_vertices`), so it skips the draw's.
            let mut cue_skip = if actor.battle_animation.is_some() {
                legaia_engine_world_views::battle_draws::dim_posed_battle_mesh(
                    &self.session.host.world,
                    ai,
                    tmd,
                    raw,
                    &mut vmesh.colors,
                )
                .unwrap_or_default()
            } else {
                Vec::new()
            };
            // The body's whole-mesh semi-transparency (the near-camera ghost
            // pass `FUN_8004DC68`, the capture / defeat fade): the colour
            // word's ABE + ABR onto every prim's TSB, as `FUN_80043390` ORs
            // them into each packet. The browser play page's twin is
            // `web-play::play_battle_body_blend`.
            // A raised `+0x42` sends the body through the table renderer,
            // which sets each page's rule from the word (in place of the
            // dispatcher's OR) and fans each quad from its first corner
            // (`battle_draws::battle_actor_table_rendered`).
            let fans = legaia_engine_world_views::battle_draws::battle_actor_table_rendered(
                &self.session.host.world,
                ai,
            );
            if let Some(plan) = self.body_draw_plan(ai) {
                plan.apply_body_blend_on(&mut vmesh.cba_tsb, fans);
                if !fans {
                    plan.apply_flat_bank_colours(&mut vmesh.colors, &vmesh.indices);
                    // The browser page's twin is `web-play::play_battle_limb_dim`.
                    if let Some(lit) =
                        legaia_engine_world_views::battle_draws::shade_battle_lit_rows(
                            &self.session.host.world,
                            ai,
                            tmd,
                            raw,
                            legaia_engine_battle_vm::battle_actor_draw::colour_rgb(
                                plan.draw_colour,
                            ),
                            &mut vmesh.colors,
                        )
                    {
                        merge_cue_skip(&mut cue_skip, &lit);
                    }
                }
            }
            let corners = corner_log.into_inner();
            if let Some(tc) = table_clip.filter(|_| corners.len() == vmesh.positions.len()) {
                let whole = if vwalk.is_some() {
                    vmesh.indices.clone()
                } else {
                    Vec::new()
                };
                static LOGGED: std::sync::atomic::AtomicBool =
                    std::sync::atomic::AtomicBool::new(false);
                if !LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                    log::info!("battle body {ai}: the table renderer's slab clip runs on the CPU");
                }
                let effect: Vec<_> = pose.bone_outputs.iter().map(|&k| tc.object(k)).collect();
                let sources = legaia_engine_world_views::battle_draws::table_clip_vram_mesh(
                    &mut vmesh,
                    &corners,
                    &effect,
                    &tc,
                    &clip_place,
                );
                vwalk = vwalk.map(|w| w.rebuilt(source_prims(&whole, &sources)));
                // A body the slab keeps none of draws nothing, not its rest
                // mesh: one triangle of no area holds its place.
                if vmesh.indices.is_empty() {
                    vmesh.positions = vec![[0.0; 3]; 3];
                    vmesh.uvs = vec![[0; 2]; 3];
                    vmesh.cba_tsb = vec![[0; 2]; 3];
                    vmesh.normals = vec![[0.0; 3]; 3];
                    vmesh.colors = vec![[0; 3]; 3];
                    vmesh.indices = vec![0, 1, 2];
                    cue_skip.clear();
                }
                if !cue_skip.is_empty() {
                    cue_skip = sources
                        .iter()
                        .map(|&v| cue_skip.get(v as usize).copied().unwrap_or(false))
                        .collect();
                }
            } else if fans {
                for v in vmesh.fan_quads_from_first_corner_sources() {
                    if let Some(&k) = cue_skip.get(v as usize) {
                        cue_skip.push(k);
                    }
                }
            }
            if std::env::var_os("LEGAIA_DIAG_POSE").is_some() {
                let (lo, hi) = vmesh.aabb();
                log::info!(
                    "DIAG pose: actor {ai} tmd {tmd_idx} verts {} anim {:?} \
                         world ({},{},{}) aabb {lo:?}..{hi:?} bones[0..2]={:?}",
                    vmesh.positions.len(),
                    actor
                        .battle_animation
                        .as_ref()
                        .map(|p| (p.action_id(), p.current_frame())),
                    actor.move_state.world_x,
                    actor.move_state.world_y,
                    actor.move_state.world_z,
                    &pose.bone_outputs[..pose.bone_outputs.len().min(2)]
                );
            }
            match r.upload_vram_mesh_linked(
                &vmesh.positions,
                &vmesh.uvs,
                &vmesh.cba_tsb,
                &vmesh.normals,
                &vmesh.colors,
                &vmesh.indices,
                vwalk,
                &cue_skip,
            ) {
                Ok(m) => posed_overrides[ai] = Some(m),
                Err(e) => log::warn!("posed mesh upload: {e:#}"),
            }
            posed_meshes[ai] = vmesh;
        }
        (
            posed_overrides,
            player_color_posed,
            player_exact,
            player_clipped,
            posed_exact,
        )
    }

    /// PSX mode's placement of a frame's effects on the GTE's own corners, as
    /// the bodies are placed: the battle's drawn camera, or a field or
    /// overworld frame's camera ([`Self::exact_actor_place`]), whose parts and
    /// draw-kind-4 nodes run the same dispatcher `FUN_8001ADA4`. `None` in any
    /// other frame.
    fn battle_gte_place(
        &self,
        r: &legaia_engine_render::Renderer,
    ) -> Option<legaia_render_kernels::gte::ActorGtePlace> {
        let world = &self.session.host.world;
        if r.psx_mode() && world.mode == SceneMode::Battle {
            return Some(legaia_render_kernels::gte::ActorGtePlace::battle(
                &world.battle_draw_pose(),
            ));
        }
        self.exact_actor_place(r, true).map(|p| p.0)
    }

    /// `view_scale` is the uniform scale `cam` composes ahead of the
    /// projection (`BATTLE_WORLD_SCALE` on the battle stage, `1.0` elsewhere).
    /// It sizes the quads: retail adds the half-extents in view space, so they
    /// must not go through that scale - see `effect_sprite_corners`.
    pub(super) fn build_effect_billboards(
        &self,
        r: &legaia_engine_render::Renderer,
        cam: Mat4,
        view_scale: f32,
    ) -> (
        Option<UploadedVramMesh>,
        Option<legaia_engine_render::UploadedLines>,
        Mat4,
    ) {
        if self.boot_ui.is_active() {
            (None, None, cam)
        } else {
            // The billboard list both hosts draw
            // (`legaia_engine_world_views::effect_draws`): centres in the
            // camera's frame (flipped in battle), half-extents out of the
            // view scale, texel corners mirrored, the TSB semi bit set.
            let place = self.battle_gte_place(r);
            let sprites = legaia_engine_world_views::effect_draws::effect_billboards(
                &self.session.host.world,
                view_scale,
                place.as_ref(),
            );
            // The quads' eye-space corners under the camera's projection
            // alone (`battle_eye_projection`).
            let eye_mvp = self
                .battle_eye_projection(place.as_ref(), cam)
                .filter(|_| eye_placed(EyeKind::Billboard))
                .filter(|_| sprites.iter().all(|b| b.eye.is_some()));
            if sprites.is_empty() {
                (None, None, cam)
            } else {
                // Camera right/up in world space (clip-space basis
                // dirs mapped back through the inverse MVP).
                let inv = cam.inverse();
                let right = inv.transform_vector3(Vec3::X).normalize_or_zero();
                let up = inv.transform_vector3(Vec3::Y).normalize_or_zero();
                let mesh = effect_billboard_mesh(r, &sprites, right, up, eye_mvp.is_some());
                // The wireframe outline is a **diagnostic**, off by default
                // (`LEGAIA_DIAG_FX=1`). It exists to make a spawn readable
                // when its texels are not resident, and it predates the
                // battle-entry flame-atlas blit; with the atlas resident the
                // textured quad draws, and leaving the outline on stamps a
                // bright rectangle over every effect in normal play.
                let lines = if self.fx_outline {
                    let (pos, col, idx) = effect_sprite_line_geometry(&sprites, right, up);
                    match r.upload_lines(&pos, &col, &idx) {
                        Ok(m) => Some(m),
                        Err(e) => {
                            log::warn!("effect outline lines upload: {e:#}");
                            None
                        }
                    }
                } else {
                    None
                };
                (mesh, lines, eye_mvp.unwrap_or(cam))
            }
        }
    }

    /// The clip matrix a PSX-mode battle frame's GTE-placed effect corners
    /// draw under: `cam`'s projection alone
    /// (`ActorGtePlace::eye_projection`), over the eye points `ActorGtePlace`
    /// computes, so the vertex stage receives the whole `MAC1..3` retail's
    /// `RTPS` holds and only divides. Which kinds take it is
    /// `effect_draws::eye_placed`. `None` off the battle, outside PSX mode
    /// and under a camera that is not the placement's own (the debug orbit),
    /// where the corners keep the camera's read.
    fn battle_eye_projection(
        &self,
        place: Option<&legaia_render_kernels::gte::ActorGtePlace>,
        cam: Mat4,
    ) -> Option<Mat4> {
        if self.session.host.world.mode != SceneMode::Battle {
            return None;
        }
        place?
            .eye_projection(&cam.to_cols_array())
            .map(|m| Mat4::from_cols_array(&m))
    }

    /// The env-gated slot-4 inspection wireframe (`LEGAIA_WORLDMAP_SLOT4`),
    /// built once at scene load, as this frame's overlay lines. A diagnostic,
    /// not a render path: the entity and player markers left this line pass
    /// for the shared screen-prim kernel ([`Self::world_map_marker_prims`]).
    pub(super) fn build_world_map_overlay_lines(
        &self,
        r: &legaia_engine_render::Renderer,
        in_world_map: bool,
    ) -> Option<legaia_engine_render::UploadedLines> {
        if !in_world_map || self.boot_ui.is_active() {
            return None;
        }
        let (p, c, i) = self.world_map_slot4_lines.as_ref()?;
        if i.is_empty() {
            return None;
        }
        match r.upload_lines(p, c, i) {
            Ok(m) => Some(m),
            Err(e) => {
                log::warn!("world-map slot-4 inspection lines upload: {e:#}");
                None
            }
        }
    }

    /// The overworld's entity and player markers as screen primitives,
    /// through the kernel the browser play page calls
    /// (`legaia_engine_world_views::world_map_markers`) and the shared
    /// `world_map_marker_prim` wrapper. The camera is the resolver's
    /// non-scripted frame; the kernel itself draws nothing under a scripted
    /// shot (the map01 fly-in shows the bare continent).
    ///
    /// The player's marker is a stand-in: it only draws while the party
    /// leader's real mesh could NOT be uploaded (the world-map draw branch
    /// renders that mesh whenever the upload succeeded, and drawing both
    /// would stamp a post through the character).
    pub(super) fn world_map_marker_prims(
        &self,
    ) -> Vec<legaia_render_kernels::screen_prim::ScreenPrim> {
        if self.boot_ui.is_active() {
            return Vec::new();
        }
        let player_mesh_drawn = self
            .session
            .host
            .world
            .player_actor_slot
            .is_some_and(|pslot| self.drained_spawn_slots.contains(&pslot));
        self.host_view().world_map_marker_prims(!player_mesh_drawn)
    }

    /// The overworld sky band (`FUN_801F73E4`) as screen primitives, through
    /// the gate (`legaia_engine_world_views::world_map_sky`) and wrapper
    /// (`screen_prim::sky_band_prims`) the browser play page calls. Each
    /// quad is depth-tested at the far plane, so it fills only what the
    /// terrain left clear - retail's farthest-bucket draw order.
    pub(super) fn world_map_sky_prims(
        &self,
    ) -> Vec<legaia_render_kernels::screen_prim::ScreenPrim> {
        if self.boot_ui.is_active() {
            return Vec::new();
        }
        let widen = self.win.renderer.as_ref().map_or(1.0, |r| r.screen_widen());
        self.host_view()
            .world_map_sky_prims_spanning(legaia_engine_camera::widescreen::stage_extra(widen))
    }

    /// The live effect layer's 3D draws, uploaded: the `etmd` effect
    /// models, then the summon / move-FX parts followed by the draw-kind-4
    /// nodes and the battle ground shadows, then the field stager parts.
    ///
    /// Which draws exist and where each sits is the list both hosts draw
    /// (`legaia_engine_world_views::effect_draws::effect_model_draws`: the
    /// overworld gate, the battle frame flip, the `+0x52` camera-relative
    /// placement against `part_cam`); this window resolves each to a mesh
    /// upload. A part draws `World::part_draw_vram_mesh` - its morphed or
    /// rest mesh with its render scale and colour word applied (the Spirit
    /// aura's cones grow, spin and fade through it). A field stager part's
    /// `model_index` is the stager record's relative `model_sel` (spawn
    /// base 0) into the scene TMD pack (`field_stager_tmds`,
    /// `DAT_8007C018[5 + model_sel]`), not the battle effect library.
    #[allow(clippy::type_complexity)]
    pub(super) fn build_effect_draws(
        &self,
        r: &legaia_engine_render::Renderer,
        part_cam: Option<&legaia_render_kernels::gte::PartCameraPose>,
        fx_cam: Mat4,
    ) -> (
        Vec<(UploadedVramMesh, Mat4)>,
        Vec<(UploadedVramMesh, Mat4, u8)>,
        Vec<(UploadedVramMesh, Mat4, bool, u8)>,
        Vec<(UploadedColorMesh, Mat4, bool, u8)>,
        SeatSet,
    ) {
        use legaia_engine_world_views::effect_draws::FxWalkDraw;
        if self.boot_ui.is_active() {
            return (
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                SeatSet::default(),
            );
        }
        let world = &self.session.host.world;
        let place = self.battle_gte_place(r);
        // GTE-placed parts and nodes in eye space under the camera's
        // projection alone (`battle_eye_projection`).
        let eye_cam = self
            .battle_eye_projection(place.as_ref(), fx_cam)
            .map(|_| fx_cam.to_cols_array());
        let mut lists = legaia_engine_world_views::effect_draws::effect_model_draws_drawn(
            world,
            part_cam,
            place.as_ref(),
            |i| self.body_draw_plan(i),
        );
        if let Some(cam) = part_cam
            && world.mode == legaia_engine_mode::mode::SceneMode::Battle
            && !self.psx_render
        {
            legaia_engine_world_views::effect_draws::widen_screen_washes(
                &mut lists,
                cam,
                self.view_widen(),
            );
        }
        // `positions` in place of the mesh's own: a GTE-placed node's
        // corners, placed into a buffer the frame reuses rather than a clone
        // of the whole mesh.
        // Under enhanced lighting it is lit by the object's own facets, taken
        // before the corners move (`effect_draws::facet_normals`).
        let lit_normals = |m: &legaia_tmd::mesh::VramMesh| {
            self.dynamic_lighting.then(|| {
                legaia_engine_world_views::effect_draws::facet_normals(
                    &m.positions,
                    &m.normals,
                    &m.indices,
                )
            })
        };
        let upload_at = |positions: &[[f32; 3]],
                         normals: &[[f32; 3]],
                         vmesh: &legaia_tmd::mesh::VramMesh,
                         what: &str| {
            if vmesh.indices.is_empty() {
                return None;
            }
            match r.upload_vram_mesh(
                positions,
                &vmesh.uvs,
                &vmesh.cba_tsb,
                normals,
                &vmesh.colors,
                &vmesh.indices,
            ) {
                Ok(m) => Some(m),
                Err(e) => {
                    log::warn!("{what} mesh upload: {e:#}");
                    None
                }
            }
        };
        let upload = |vmesh: &legaia_tmd::mesh::VramMesh, what: &str| {
            upload_at(&vmesh.positions, &vmesh.normals, vmesh, what)
        };
        let effect_model_draws = lists
            .effect_models
            .iter()
            .filter_map(|em| {
                let gtmd = world.global_tmd(em.index as i16)?;
                let vmesh = legaia_tmd::mesh::tmd_to_vram_mesh(&gtmd.tmd, &gtmd.raw);
                Some((
                    upload(&vmesh, "effect model")?,
                    Mat4::from_cols_array(&em.model),
                ))
            })
            .collect();
        let part_draw = |p: &legaia_engine_world_views::effect_draws::FxPartModel| {
            // The faces retail's leaves keep (a single-sided part's
            // front faces, a bank-3 word's whole-quad rejects), as the
            // draw-kind-4 nodes below do.
            let mut vmesh = legaia_engine_world_views::effect_draws::part_seen_mesh(
                world,
                p,
                Some(&fx_cam.to_cols_array()),
            )?;
            if p.gte.is_some()
                && let Some(n) = lit_normals(&vmesh)
            {
                vmesh.normals = n;
            }
            let mvp = match (p.gte.as_ref(), eye_cam.filter(|_| eye_placed(p.eye_kind()))) {
                (Some(g), Some(cam)) => g.apply_eye(&mut vmesh.positions, &cam),
                _ => None,
            };
            let mvp = mvp.map(|m| Mat4::from_cols_array(&m)).unwrap_or_else(|| {
                fx_cam
                    * Mat4::from_cols_array(
                        &p.gte
                            .as_ref()
                            .map_or(p.model, |g| g.apply(&mut vmesh.positions)),
                    )
            });
            Some((
                upload(&vmesh, "summon/move-FX part")?,
                mvp,
                fx_part_order(p),
            ))
        };
        let mut part_draws = Vec::new();
        // `LEGAIA_DIAG_KIND4_TRIS=<path>`: this frame's draw-kind-4 and
        // ground-shadow triangles as the stage projects them, rewritten
        // every frame so the file holds the captured one.
        let kind4_path = std::env::var_os("LEGAIA_DIAG_KIND4_TRIS");
        let mut kind4_tris = kind4_path.as_ref().map(|_| String::new());
        let mut shadow_seats = SeatSet::default();
        let mut gte_positions: Vec<[f32; 3]> = Vec::new();
        // Parts, nodes and shadows in the order both hosts draw them.
        for d in lists.walked(world.mode == SceneMode::Battle) {
            #[cfg(feature = "test-control")]
            if matches!(d, FxWalkDraw::Shadow(_)) && !self.control.looks.battle_blobs {
                continue;
            }
            let (n, what, shadow) = match d {
                FxWalkDraw::Part(p) => {
                    part_draws.extend(part_draw(p));
                    continue;
                }
                FxWalkDraw::Node(n) => (n, "draw-kind-4", false),
                FxWalkDraw::Shadow(n) => (n, "battle ground shadow", true),
            };
            let model = Mat4::from_cols_array(&n.model);
            let mut mvp = fx_cam * model;
            if let Some(out) = kind4_tris.as_mut() {
                append_kind4_tris(out, what, &mvp, &n.mesh);
            }
            // A single-sided node keeps retail's front faces only, the
            // faces the browser page bakes too
            // (`effect_draws::leaf_faces`). The mesh is copied only when a
            // face can go.
            let culled;
            let mut placed = false;
            let mesh = if legaia_engine_world_views::effect_draws::leaf_faces_drops(
                &n.mesh,
                n.gte.as_ref(),
                n.single_sided,
                &mut gte_positions,
            ) {
                let mut m = n.mesh.clone();
                legaia_engine_world_views::effect_draws::leaf_faces(
                    &mut m,
                    n.gte.as_ref(),
                    &(fx_cam * model).to_cols_array(),
                    n.single_sided,
                );
                culled = m;
                &culled
            } else {
                &n.mesh
            };
            // A GTE-placed node's corners: only its positions move, so they
            // go into the frame's one buffer and the rest of the mesh is
            // uploaded as it stands.
            if let Some(g) = &n.gte {
                gte_positions.clear();
                gte_positions.extend_from_slice(&mesh.positions);
                if std::env::var_os("LEGAIA_DIAG_FX_READBACK").is_some() {
                    let (n_c, off, moved, sum) =
                        g.diag_readback(&mesh.positions, &fx_cam.to_cols_array());
                    let (rt, tr) = g.diag_camera();
                    let (srt, stt) = legaia_render_kernels::gte::stage_rows(
                        &(fx_cam
                            * Mat4::from_cols_array(
                                &legaia_render_kernels::gte::ActorGtePlace::battle(
                                    &self.session.host.world.battle_draw_pose(),
                                )
                                .placed_model(),
                            )),
                        256.0,
                        1.0,
                    );
                    eprintln!(
                        "[fx-readback] tick={} {what} builder={:?} corners={n_c} off={off} moved={moved} sum={sum:?} rt={rt:?} tr={tr:?} stage_rt={srt:?} stage_tr={stt:?}",
                        self.tick_no, n.builder
                    );
                }
                mvp = match eye_cam
                    .filter(|_| eye_placed(n.eye_kind()))
                    .and_then(|cam| g.apply_eye(&mut gte_positions, &cam))
                {
                    Some(p) => Mat4::from_cols_array(&p),
                    None => fx_cam * Mat4::from_cols_array(&g.apply(&mut gte_positions)),
                };
                placed = true;
            }
            let positions = if placed {
                &gte_positions[..]
            } else {
                &mesh.positions[..]
            };
            let lit = placed.then(|| lit_normals(mesh)).flatten();
            let normals = lit.as_deref().unwrap_or(&mesh.normals);
            if let Some(m) = upload_at(positions, normals, mesh, what) {
                // The pond's rings lie on the water plane, which a clean
                // frame's per-pixel depth lets the swell cover.
                let clean = world.mode == SceneMode::Fishing;
                let order = (u8::from(n.far_corner) * DRAW_ORDER_FAR_CORNER)
                    | (u8::from(n.near_buckets) * DRAW_ORDER_NEAR_BUCKETS)
                    | (u8::from(clean) * DRAW_ORDER_NEAR_CLEAN);
                part_draws.push((m, mvp, order));
                if shadow && let Some(seat) = n.seat {
                    shadow_seats.insert(seat);
                }
            }
        }
        if let (Some(path), Some(tris)) = (kind4_path, kind4_tris) {
            let _ = std::fs::write(path, tris);
        }
        let field_fx_draws = lists
            .field_parts
            .iter()
            .filter_map(|fp| {
                let (tmd, raw) = self.field_stager_tmds.get(fp.draw.model_index)?;
                // A part with armed morph lanes draws its own staged
                // vertices (`FUN_8001ADA4` -> `FUN_8001C604`).
                let morphed = world.field_part_tmd(&fp.draw, tmd, raw);
                let tmd = morphed.as_ref().unwrap_or(tmd);
                let mut vmesh = legaia_tmd::mesh::tmd_to_vram_mesh(tmd, raw);
                // The case-5 draw's render state: scale `+0x72`, colour word
                // `+0x74` / `+0x78` (ABE / ABR ORed into every packet).
                if !fp.draw.draws_rest_mesh() {
                    fp.draw.apply_render_state(&mut vmesh);
                }
                // On the GTE's corners in PSX mode, lit by its own facets.
                let normals = fp.gte.as_ref().and_then(|_| lit_normals(&vmesh));
                let model = fp
                    .gte
                    .as_ref()
                    .map_or(fp.model, |g| g.apply(&mut vmesh.positions));
                Some((
                    upload_at(
                        &vmesh.positions,
                        normals.as_deref().unwrap_or(&vmesh.normals),
                        &vmesh,
                        "field-FX part",
                    )?,
                    Mat4::from_cols_array(&model),
                    fp.draw.colour.double_sided,
                    fx_part_order(fp),
                ))
            })
            .collect();
        // The same parts' untextured prims, on the colour pipeline: the
        // render dispatcher writes every packet kind, and a mesh that is
        // all `F*` / `G*` (the map display's pointer) has nothing on the
        // textured half at all.
        //
        // Those of the map display's pointer blend by the mode the packet
        // before each left in the GPU.
        let carried = self.session.host.map_pointer_modes(
            &fx_cam,
            r.psx_mode()
                .then(|| self.frame_gte_camera(self.frame_gte_saturation(true, None)))
                .flatten()
                .as_ref(),
            part_cam,
            &lists,
            self.field_stager_tmds.len(),
            &|slot| {
                self.field_stager_tmds
                    .get(slot)
                    .map(|(tmd, raw)| (tmd, raw.as_slice()))
            },
        );
        let field_fx_color_draws = lists
            .field_parts
            .iter()
            .enumerate()
            .filter_map(|(i, fp)| {
                let (tmd, raw) = self.field_stager_tmds.get(fp.draw.model_index)?;
                let morphed = world.field_part_tmd(&fp.draw, tmd, raw);
                let tmd = morphed.as_ref().unwrap_or(tmd);
                let mut cmesh = legaia_tmd::mesh::tmd_to_color_mesh(tmd, raw);
                if cmesh.is_empty() {
                    return None;
                }
                if !fp.draw.draws_rest_mesh() {
                    fp.draw.apply_render_state_color(&mut cmesh);
                }
                if let Some(modes) = carried.get(&i) {
                    legaia_tmd::mesh::carry_untextured_prim_abrs(&mut cmesh, tmd, raw, |o, n| {
                        modes.of(o, n)
                    });
                }
                let model = fp
                    .gte
                    .as_ref()
                    .map_or(fp.model, |g| g.apply(&mut cmesh.positions));
                match r.upload_color_mesh_blended(
                    &cmesh.positions,
                    &cmesh.colors,
                    &cmesh.indices,
                    &cmesh.blend,
                ) {
                    Ok(m) => Some((
                        m,
                        Mat4::from_cols_array(&model),
                        fp.draw.colour.double_sided,
                        fx_part_order(fp),
                    )),
                    Err(e) => {
                        log::warn!("field-FX part colour mesh upload: {e:#}");
                        None
                    }
                }
            })
            .collect();
        (
            effect_model_draws,
            part_draws,
            field_fx_draws,
            field_fx_color_draws,
            shadow_seats,
        )
    }

    /// This frame's field fog sheets (`legaia_engine_field::fog_particles`):
    /// the quads the last sim tick's render step left
    /// (`BootSession::step_field_fog`, `FUN_8003F348` / `FUN_8003F3FC`, run
    /// from retail's field render pass once per frame), wrapped by the shared
    /// `fog_puff_prim` so the blend class and vertex order are the browser
    /// play page's too. Empty outside game mode 3 (a field scene or the
    /// kingdom overworld) or while the script gate (`_DAT_8007B854`) is clear -
    /// the same two tests the pass makes at `0x80026EA4..0x80026EC4`.
    ///
    /// A read, not a step: the step is per sim tick
    /// (`tick_frame_tail_effects`), so a redraw that ran two ticks or none
    /// draws what the last tick left, as the page does. The one exception is
    /// the capture harness's frame: with `LEGAIA_SEAT_FOG` due it installs
    /// the retail state's records and re-runs the frame's step over them
    /// (`BootSession::seat_field_fog`), through the camera this frame draws.
    pub(super) fn take_field_fog_prims(
        &mut self,
    ) -> Vec<legaia_render_kernels::screen_prim::ScreenPrim> {
        if let Some(sc) = self.screenshot.as_ref()
            && sc.seat_fog_due.take()
            && let Some(fog) = sc.seat_fog.take()
        {
            let centre = self.host_view().centre();
            if let Some(offset) = sc.seat_fog_offset {
                self.session.host.world.camera.offset_ease = offset;
            }
            // The tint the state's sheets are lit by: a state caught inside an
            // arrival holds the `4C 12` ramp part way, which the card load's
            // replay has run to its end.
            if let Some(tint) = sc.seat_fog_tint {
                self.session.host.world.presentation.tint =
                    Some(legaia_engine_system::fade::SceneTintRamp::to_target(
                        None,
                        tint.map(|c| f32::from(c) / 128.0),
                        0,
                    ));
            }
            if let Some(dt) = sc.seat_fog_dt {
                self.session.host.world.fog.last_dt = dt;
            }
            self.session.seat_field_fog(&fog, centre);
        }
        let link_entries = self.field_frame_links_entries();
        let view = self.host_view();
        let mut prims = view.fog_prims_spanning(
            self.frame_cutscene_view,
            self.dynamic_lighting,
            legaia_engine_camera::widescreen::stage_extra(self.view_widen()),
            link_entries,
        );
        prims.extend(view.beam_prims_spanning(
            self.frame_cutscene_view,
            self.dynamic_lighting,
            legaia_engine_camera::widescreen::stage_extra(self.view_widen()),
        ));
        prims
    }

    /// Whether this field frame draws each ordering-table entry in link
    /// order: `set_field_prim_order`'s gate under the renderer's PSX-mode
    /// one, on a mode that links by entry (`camera_frame::prim_link_entries`).
    pub(super) fn field_frame_links_entries(&self) -> bool {
        let draw_mode = self.session.frame_draw_mode();
        let psx = self.win.renderer.as_ref().is_some_and(|r| r.psx_mode());
        draw_mode == legaia_engine_mode::mode::SceneMode::Field
            && psx
            && legaia_engine_field::camera_frame::prim_link_entries(draw_mode)
            && std::env::var_os("LEGAIA_DIAG_NO_LINK_ENTRIES").is_none()
            && legaia_engine_world_views::field_view_window::field_prim_link_order_under(
                &self.session.host.world,
                draw_mode,
                &self.session.camera,
                self.field_debug_camera,
                psx,
            )
    }

    /// This frame's actor drop shadows (retail's `FUN_8001C394` blob), the
    /// shared pass both hosts draw
    /// (`legaia_engine_world_views::screen_passes::HostView::drop_shadow_prims`).
    /// Each cell is depth-tested against the scene already drawn, which keeps
    /// it under the actor standing on it and over the ground - retail's
    /// `+0xA0` OT bias and far-bucket ground, in depth-buffer terms.
    pub(super) fn field_drop_shadow_prims(
        &self,
    ) -> Vec<legaia_render_kernels::screen_prim::ScreenPrim> {
        #[cfg(feature = "test-control")]
        if !self.control.looks.field_blobs {
            return Vec::new();
        }
        // `set_field_prim_order`'s gate under the renderer's PSX-mode one.
        let draw_mode = self.session.frame_draw_mode();
        let psx = self.win.renderer.as_ref().is_some_and(|r| r.psx_mode());
        let link_order = legaia_engine_field::camera_frame::shadow_links_by_entry(draw_mode)
            && psx
            && legaia_engine_world_views::field_view_window::field_prim_link_order_under(
                &self.session.host.world,
                draw_mode,
                &self.session.camera,
                self.field_debug_camera,
                psx,
            );
        self.host_view()
            .drop_shadow_prims(self.frame_cutscene_view, link_order)
    }

    /// This frame's move-VM strip spans (`FUN_801D31B0`), the shared pass
    /// both hosts draw
    /// (`legaia_engine_world_views::screen_passes::HostView::move_strip_prims`).
    pub(super) fn take_move_strip_prims(
        &mut self,
    ) -> Vec<legaia_render_kernels::screen_prim::ScreenPrim> {
        self.host_view().move_strip_prims(self.frame_cutscene_view)
    }

    /// This frame's attached lights (op `0x34` sub-1, `FUN_801E3984`), the
    /// shared pass both hosts draw
    /// (`legaia_engine_world_views::screen_passes::HostView::light_prims`).
    pub(super) fn field_light_screen_prims(
        &self,
    ) -> Vec<legaia_render_kernels::screen_prim::ScreenPrim> {
        self.host_view().light_prims(self.frame_cutscene_view)
    }

    /// Build this frame's arts after-image ghost meshes - the render half of
    /// the retail walk `FUN_80049348` (`legaia_engine_battle::battle_afterimage`
    /// holds the schedule/gate/colour kernel; `legaia_engine_world_views::battle_draws::battle_ghost_draws`
    /// binds it to the live pose history). Each ghost is the actor's full
    /// mesh at a historical pose, drawn through the body's own textured
    /// path: the walk only rewrites the render node's colour word
    /// (`+0x74 = rgb | 0x85000000`) and weight (`+0x78 = 0x1000`) and calls
    /// the ordinary object draw `FUN_80048A08`. The dispatcher
    /// `FUN_80043390` turns the mode byte into the ABE bit, ABR 1 (B + F)
    /// and prim bank 2 (`0xA0`), whose handlers still emit textured packets
    /// (`0x24` `POLY_FT3` at `0x800458E0` for kind 18) with the DPCS output
    /// as the packet colour. At weight `0x1000` that output is the far
    /// colour, so a ghost is the body's texture modulated by the ghost
    /// colour (`texel * rgb / 128`), added over the frame - not a flat fill.
    /// So it uploads on the textured pipeline with every prim's TSB raised
    /// to semi-transparent additive; the draw site stages the colour as a
    /// full-weight cue.
    // REF: FUN_80049348 - the retail ghost walk this pass draws for.
    pub(super) fn build_battle_ghost_uploads(
        &self,
        r: &legaia_engine_render::Renderer,
    ) -> Vec<super::redraw_stage::BattleGhostUpload> {
        let world = &self.session.host.world;
        let mut out = Vec::new();
        if world.mode != SceneMode::Battle {
            return out;
        }
        // A/B diagnostic: drop the whole ghost pass so a suspect additive
        // wash can be attributed to (or exonerated from) this pass alone.
        if std::env::var_os("LEGAIA_DIAG_NO_GHOSTS").is_some() {
            return out;
        }
        // Under PSX mode a ghost's corners stand where the GTE puts them, as
        // the live body's do (`ActorGtePlace::battle`): the walk re-runs the
        // body's own draw `FUN_80048A08` with only the node's position, cursor
        // and clip record swapped, so the matrix is the live node's rotation
        // trio `+0x24..+0x28` and `+0x72` scale over the ghost's position.
        let place = self.battle_actor_place(r);
        let mut gte = Vec::new();
        // The ghost's place among its body's own.
        let mut nth = (u8::MAX, 0u8);
        for g in legaia_engine_world_views::battle_draws::battle_ghost_draws(world) {
            nth = if nth.0 == g.actor_slot {
                (nth.0, nth.1 + 1)
            } else {
                (g.actor_slot, 0)
            };
            let i = g.actor_slot as usize;
            let Some(actor) = world.actors.get(i) else {
                continue;
            };
            let Some(tmd_idx) = actor.tmd_binding else {
                continue;
            };
            let Some((tmd, raw)) = self.scene_tmd_data.get(tmd_idx) else {
                continue;
            };
            // The ghost frame's clip morph: the walk's draw blends the
            // lanes at the ghost's own entry and cursor
            // (`World::battle_ghost_morphed_tmd`).
            let morphed = world.battle_ghost_morphed_tmd(i, &g.morphs, tmd);
            let tmd = morphed.as_ref().unwrap_or(tmd);
            // The ghost's own re-run of the mesh-variant swap
            // (`FUN_80049348` -> `FUN_8004CCD4`).
            let masked = g
                .drawn_objects(tmd.objects.len())
                // Every object drawn is the TMD as it stands: no copy to mask.
                .filter(|d| !d.iter().all(|&drawn| drawn))
                .map(|d| legaia_engine_battle::battle_attach_swap::mask_tmd(tmd, &d));
            let tmd = masked.as_ref().unwrap_or(tmd);
            // A shattering body's ghost breaks up with it: the walk's draw
            // routes the ghost through the shatter renderer on the node's
            // `+0x7A` (`BattleGhostDraw::shatter`), at the ghost's own pose.
            let mut exact = false;
            let mut vmesh = match g.shatter.as_ref() {
                Some(input) => {
                    let (local, object_ids) =
                        legaia_tmd::mesh::tmd_to_vram_mesh_with_object_ids(tmd, raw);
                    let bones = g.pose.bone_outputs.as_slice();
                    // PSX mode places a ghost's shards as the body's
                    // (`shattered_battle_mesh`), about the ghost's own
                    // position.
                    let node_t = place.as_ref().and_then(|place| {
                        let (_, angles, scale) =
                            legaia_engine_world_views::battle_draws::battle_body_gte_inputs(
                                world, i,
                            )?;
                        let pos = g.pos.map(|c| c as f32);
                        place.bones_at_into(pos, angles, scale, bones, &mut gte);
                        object_ids
                            .iter()
                            .all(|&o| (o as usize) < gte.len())
                            .then(|| (place, place.eye_translation(pos)))
                    });
                    use legaia_render_kernels::shatter;
                    match node_t {
                        Some((place, t)) => {
                            exact = true;
                            shatter::shatter_vram_mesh_placed(
                                &local,
                                &object_ids,
                                input,
                                |o| shatter::gte_sweep_frame(&gte[o as usize], t),
                                |o, v, off| shatter::shard_eye_point(&gte[o as usize], v, off),
                                |e| place.world_of_eye(e),
                            )
                        }
                        None => {
                            let view = self.body_shatter_view(i);
                            shatter::shatter_vram_mesh(
                                &local,
                                &object_ids,
                                input,
                                bones,
                                true,
                                |o| shatter::bone_sweep_frame(bones, o, true, &view),
                            )
                        }
                    }
                }
                None => match (
                    place.as_ref(),
                    legaia_engine_world_views::battle_draws::battle_body_gte_inputs(world, i),
                ) {
                    (Some(place), Some((_, angles, scale))) => {
                        let pos = g.pos.map(|c| c as f32);
                        place.bones_at_into(pos, angles, scale, &g.pose.bone_outputs, &mut gte);
                        exact = true;
                        let at = |o: usize, v: [i16; 3]| place.world(gte.get(o), v);
                        legaia_tmd::mesh::tmd_to_vram_mesh_posed_with(
                            tmd,
                            raw,
                            &g.pose.bone_outputs,
                            &at,
                        )
                    }
                    _ => {
                        legaia_tmd::mesh::tmd_to_vram_mesh_posed_rot(tmd, raw, &g.pose.bone_outputs)
                    }
                },
            };
            if vmesh.indices.is_empty() {
                continue;
            }
            // The untextured half at the ghost's pose. The walk re-runs the
            // body's own draw, whose dispatcher hands the `F*` / `G*` groups
            // to their leaves under the ghost word like any other: the word's
            // ABE, its ABR over the texpage's, and the DPCS at full weight.
            let color_mesh = g
                .shatter
                .is_none()
                .then(|| {
                    let at = |o: usize, v: [i16; 3]| match place.as_ref() {
                        Some(p) => p.world(gte.get(o), v),
                        None => [0.0; 3],
                    };
                    legaia_engine_world_views::battle_draws::battle_ghost_color_mesh(
                        tmd,
                        raw,
                        &g.pose.bone_outputs,
                        exact.then_some(&at as &dyn Fn(usize, [i16; 3]) -> [f32; 3]),
                    )
                })
                .flatten()
                .and_then(|mut m| {
                    legaia_engine_world_views::battle_draws::carry_body_draw_modes(
                        world,
                        i,
                        Some(nth.1),
                        tmd,
                        raw,
                        &mut m,
                    );
                    let walk = super::redraw_stage::body_link_walks(tmd, raw).1;
                    r.upload_color_mesh_linked(&m.positions, &m.colors, &m.indices, &m.blend, walk)
                        .inspect_err(|e| log::warn!("ghost colour mesh upload: {e:#}"))
                        .ok()
                });
            // The live body's per-slot texture relocation
            // (`build_posed_actor_overrides`), then the ghost word's blend.
            if let Some(slot) = actor.battle_tex_slot {
                for ct in &mut vmesh.cba_tsb {
                    ct[0] = legaia_actor_formats::monster_archive::relocate_cba(ct[0], slot);
                    ct[1] = legaia_actor_formats::monster_archive::relocate_tsb(ct[1], slot);
                }
            }
            legaia_engine_battle::battle_body_blend::apply_body_blend(
                &mut vmesh.cba_tsb,
                Some(legaia_engine_battle::battle_afterimage::GHOST_ABR),
            );
            // The walk's word takes bank 2: flat packets, in the primitive's
            // first colour. The shatter renderer has no bank: it keeps each
            // packet's own shading.
            if g.shatter.is_none() {
                use legaia_engine_battle::battle_body_blend as bb;
                bb::apply_flat_bank(&mut vmesh.cba_tsb);
                bb::apply_flat_bank_colours(&mut vmesh.colors, &vmesh.indices);
            }
            // Its light-source rows shade under the ghost's own word, as the
            // live body's do under its.
            let lit = if g.shatter.is_none() {
                legaia_engine_world_views::battle_draws::shade_battle_lit_rows(
                    world,
                    i,
                    tmd,
                    raw,
                    g.color,
                    &mut vmesh.colors,
                )
                .unwrap_or_default()
            } else {
                Vec::new()
            };
            match r.upload_vram_mesh_linked(
                &vmesh.positions,
                &vmesh.uvs,
                &vmesh.cba_tsb,
                &vmesh.normals,
                &vmesh.colors,
                &vmesh.indices,
                color_mesh
                    .as_ref()
                    .and_then(|_| super::redraw_stage::body_link_walks(tmd, raw).0),
                &lit,
            ) {
                Ok(mesh) => {
                    // Same placement law as the live battle body
                    // (`actor_model`'s battle arm), at the ghost's own
                    // historical position.
                    // The ring holds no rotation: the walk draws every ghost
                    // through the live node's rotation trio (`FUN_80049348`
                    // swaps only the position, cursor and clip record), so
                    // a ghost turns by the body's live facing `+0x46` as
                    // the body does (`actor_model`'s battle arm). A fixed
                    // half-turn swung Cort's Guilty Cross ghosts `0xED`
                    // off his `0x8ED` facing, and their claws out past the
                    // body's. The facing is the one the body draws
                    // (`World::battle_draw_root`, the smooth battle camera's
                    // carry; the live one off), as the page's ghosts take
                    // their body's drawn yaw.
                    let facing = self
                        .session
                        .host
                        .world
                        .battle_draw_root(g.actor_slot as usize)
                        .map_or(f32::from(actor.battle.facing_angle & 0xFFF), |(_, f)| f);
                    let rot = Mat4::from_rotation_y(facing / 4096.0 * std::f32::consts::TAU);
                    // In the placement frame (`T(F pos)`, the live body's
                    // law): the eye the draw pushes about is read off the
                    // camera in that frame too.
                    let gpos = legaia_engine_battle::battle_afterimage::placement_pos([
                        g.pos[0] as f32,
                        g.pos[1] as f32,
                        g.pos[2] as f32,
                    ]);
                    let model = Mat4::from_translation(Vec3::from(gpos))
                        * rot
                        * Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0));
                    // The live body's current position, for the render-side
                    // eye push that parks the ghost behind it.
                    // The drawn root (`World::battle_draw_root`).
                    let bpos = legaia_engine_battle::battle_afterimage::placement_pos(
                        self.session
                            .host
                            .world
                            .battle_draw_root(g.actor_slot as usize)
                            .map_or(
                                [
                                    f32::from(actor.move_state.world_x),
                                    f32::from(actor.move_state.world_y),
                                    f32::from(actor.move_state.world_z),
                                ],
                                |(p, _)| p,
                            ),
                    );
                    log::debug!(
                        "arts ghost: actor {} at {:?} colour {:?}",
                        g.actor_slot,
                        g.pos,
                        g.color
                    );
                    out.push(super::redraw_stage::BattleGhostUpload {
                        seat: i,
                        mesh,
                        color_mesh,
                        model,
                        ghost_pos: gpos,
                        body_pos: bpos,
                        color: g.color,
                        nclip: g.nclip_mode(),
                        exact,
                        shattered: g.shatter.is_some(),
                    });
                }
                Err(e) => log::warn!("ghost mesh upload: {e:#}"),
            }
        }
        out
    }
}

/// The table renderer's clip for a raised, GTE-placed battle body `ai`, which
/// both its halves take on the CPU (`battle_draws::battle_actor_table_clip`).
/// `LEGAIA_DIAG_TABLE_CLIP_SHADER=1` leaves them on the fragment discard.
pub(super) fn table_clip_on_cpu(
    world: &legaia_engine_core::world::World,
    ai: usize,
    plan: Option<&legaia_engine_core::world::BattleActorDrawPlan>,
) -> Option<legaia_engine_world_views::battle_draws::BattleTableClip> {
    static SHADER: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let render_flag = world.actors.get(ai)?.battle.render_flag;
    legaia_engine_world_views::battle_draws::battle_actor_table_clip(world, ai)
        .filter(|_| {
            !*SHADER.get_or_init(|| std::env::var_os("LEGAIA_DIAG_TABLE_CLIP_SHADER").is_some())
        })
        .map(|c| c.cued_by(plan, render_flag))
}

/// The source primitive of each triangle a slab clip built, for the mesh's
/// places in its body's link walk ([`legaia_engine_render::LinkWalk::rebuilt`]).
fn source_prims(whole: &[u32], sources: &[u32]) -> impl Iterator<Item = usize> + use<> {
    legaia_engine_world_views::battle_draws::table_clip_source_prims(whole, sources).into_iter()
}

/// Mark actor `i` of `n` GTE-placed in a per-slot flag list that starts empty
/// (no placed body, no allocation); readers take a missing slot as `false`.
fn mark_exact(flags: &mut Vec<bool>, i: usize, n: usize) {
    if flags.len() < n {
        flags.resize(n, false);
    }
    flags[i] = true;
}

/// `LEGAIA_DIAG_KIND4_TRIS`: append `mesh`'s triangles under the draw matrix
/// `mvp` (model to clip space), one per line: `what` and each corner's
/// `x,y,w` on the `320 x 240` stage, `w` the eye depth. Off the vertex
/// stage's snap and GTE limits, so a corner reads where the float projection
/// puts it, for comparing against a retail display list's packets.
fn append_kind4_tris(out: &mut String, what: &str, mvp: &Mat4, mesh: &legaia_tmd::mesh::VramMesh) {
    use std::fmt::Write;
    for tri in mesh.indices.as_chunks::<3>().0 {
        let _ = write!(out, "{}", what.replace(' ', "_"));
        for &i in tri {
            let p = mesh.positions[i as usize];
            let c = *mvp * glam::Vec4::new(p[0], p[1], p[2], 1.0);
            let _ = write!(
                out,
                " {:.2},{:.2},{:.1}",
                (c.x / c.w + 1.0) * 160.0,
                (1.0 - c.y / c.w) * 120.0,
                c.w
            );
        }
        out.push('\n');
    }
}
