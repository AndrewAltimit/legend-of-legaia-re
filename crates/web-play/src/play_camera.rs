//! The play page's camera: the engine's, not the page's.
//!
//! This host used to carry no [`legaia_engine_field::camera::Camera`] at all.
//! The page ran a spherical orbit projection (`buildWorldOrbitVp` - yaw,
//! pitch, a half-window) that *approximated* the retail GTE camera, fed the
//! engine an azimuth derived from its own yaw, and re-mapped the op-`0x45`
//! cutscene params onto that orbit; nothing on this side routed the Camera
//! Configure beats into a controller, advanced the mover, wrote the follow
//! focus back into the retail camera globals, or reset them on scene entry.
//! The native window did all of that. Two hosts, one engine, two cameras.
//!
//! Now both hosts resolve the frame through
//! [`legaia_engine_world_views::camera_view`] and upload the matrix it returns. The
//! page keeps exactly one camera of its own - the drag-orbit debug vantage -
//! and it is an explicit override with the native window's `F3` semantics,
//! not the default projection.
//!
//! REF: FUN_801DE084 (the op-`0x45` Configure apply handler), FUN_801DBE9C
//! (the field follow camera).

use crate::runtime::LegaiaRuntime;
use legaia_engine_field::camera_frame;
use legaia_engine_field::camera_frame::FieldCameraFrame;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_world_views::camera_view;
use wasm_bindgen::prelude::*;

impl LegaiaRuntime {
    /// Does a scripted shot own this frame's camera? The gate
    /// [`Self::resolve_camera_frame`] runs, without its side effects: that
    /// one advances the cutscene glide and drains the snap-beat bank, so an
    /// export that only needs the verdict must not call it.
    pub(crate) fn cutscene_owns_frame(&self) -> bool {
        let Some(host) = self.scene_host.host() else {
            return false;
        };
        camera_view::cutscene_owns_camera(&host.world)
    }

    /// The scene AABB the world map's top-view debug camera frames: the
    /// **world-space** union of the scene's static env draws, through the
    /// shared kernel `engine_scene::field_env::env_draws_world_aabb` the
    /// native window also calls. Built on first use and cached until the next
    /// scene rebuild - no other camera reads it, so a field session never pays
    /// for it.
    ///
    /// It used to be the union of the built meshes' *local* extents, which
    /// boxes the authoring origin rather than the map: every env-pack mesh is
    /// authored about its own origin while the geometry that draws sits at
    /// placement coordinates. The top view framed the origin corner and the
    /// map sat off-centre.
    pub(crate) fn scene_aabb(&mut self) -> ([f32; 3], [f32; 3]) {
        if let Some(b) = self.scene_aabb {
            return b;
        }
        const EMPTY: ([f32; 3], [f32; 3]) = ([-1.0; 3], [1.0; 3]);
        let out = match (self.field.as_ref(), self.res()) {
            (Some(f), Some(res)) => legaia_engine_scene::field_env::env_draws_world_aabb(
                &[&f.terrain, &f.placements],
                res,
                f.ground.as_ref(),
            )
            .unwrap_or(EMPTY),
            _ => EMPTY,
        };
        self.scene_aabb = Some(out);
        out
    }

    /// This frame's resolved camera.
    ///
    /// The cutscene gate is the native window's
    /// ([`camera_view::cutscene_owns_camera`]): a running timeline owns the
    /// camera once a beat has staged a param; a record with no camera beats
    /// keeps the field (or overworld walk) camera.
    ///
    /// [`Self::frame_cutscene_view`] answers the scripted shot alone.
    pub(crate) fn resolve_camera_frame(&mut self) -> FieldCameraFrame {
        if self.scene_host.host().is_none() {
            return FieldCameraFrame::HostDebugOrbit;
        }
        // The distance preset comes in where scenery stands behind retail's
        // lens (the kernel the native window's `sync_field_view` runs).
        if let Some(f) = self.field.as_ref()
            && let Some((host, camera)) = self.scene_host.host_cam_mut()
        {
            legaia_engine_world_views::preset_room::settle(&host.world, camera, &f.occluders);
        }
        // The host's fallback focus: the loaded scene's own centre, the same
        // quantity the native window passes (`scene_aabb` mid X/Z). It backs
        // a cutscene beat that stages no focus slot with no lead actor live,
        // and the overworld walk arm's player position; a pinned `[0, 0]`
        // framed the world origin instead of the map.
        let aabb = self.scene_aabb();
        let scripted = self.cutscene_owns_frame();
        let cutscene = self.frame_cutscene_view(aabb);
        let target = self
            .host_view_at(aabb)
            .expect("checked above")
            .scripted_target();
        let (host, camera) = self.scene_host.host_cam().expect("checked above");
        let lead = legaia_engine_world_views::camera_view::camera_present_lead(&host.world, camera);
        // The fog pool's next render step projects through this shot
        // (`BootSession::step_field_fog`). It is simulation, so it takes the
        // shot as the camera stored it, never the draw's lead.
        let fog_shot = if lead.is_stored() {
            cutscene
        } else {
            scripted.then(|| legaia_engine_field::frame_step::scripted_view(camera, target))
        };
        if let Some(session) = self.scene_host.session_mut() {
            session.field_fog_shot = fog_shot;
        }
        let (host, camera) = self.scene_host.host_cam().expect("checked above");
        legaia_engine_world_views::screen_passes::HostView::new(&host.world, camera, aabb)
            .presented()
            .frame(cutscene)
    }
}

/// [`camera_frame::frame_vp`]'s Y-up matrix for a raw retail (Y-down) world
/// point: the flip the native window post-multiplies. The draws carry it in
/// their model matrices; a point projected for the HUD has none.
pub(crate) fn y_down_vp(mut m: [f32; 16]) -> [f32; 16] {
    for v in &mut m[4..8] {
        *v = -*v;
    }
    m
}

#[wasm_bindgen]
impl LegaiaRuntime {
    /// This frame's engine view-projection, 16 floats column-major (the
    /// layout a WebGL `uniformMatrix4fv` takes), for a `view_w` x `view_h`
    /// canvas.
    ///
    /// Empty when the engine has no camera for this frame - no player actor
    /// and no scripted shot - which is where the page falls back to its own
    /// debug vantage, the same fallback the native window's
    /// `compute_scene_camera` takes on `HostDebugOrbit`.
    ///
    /// The matrix is for the page's **Y-up** render frame: the page's model
    /// matrices carry the PSX `scale(1,-1,1)` and the projection's trailing
    /// flip cancels it, so the retail chain sees the raw Y-down vertex. The
    /// native window keeps its world state Y-down instead and post-multiplies
    /// one more flip onto this same matrix.
    pub fn play_camera_vp(&mut self, view_w: f32, view_h: f32) -> Vec<f32> {
        let aspect = view_w.max(1.0) / view_h.max(1.0);
        let frame = self.resolve_camera_frame();
        let aabb = match frame {
            FieldCameraFrame::WorldMapTopView { .. } => self.scene_aabb(),
            _ => ([0.0; 3], [0.0; 3]),
        };
        let vp = camera_frame::frame_vp(&frame, aabb, aspect);
        self.last_frame_field_view = frame.field_view();
        self.engine_camera = vp.map(|m| (m, frame));
        vp.map(|m| m.to_vec()).unwrap_or_default()
    }

    /// This frame's world-space lens, in raw retail Y-down world coordinates -
    /// what the camera-occlusion fade's visibility gate ray-casts from
    /// ([`Self::field_player_occluded`]). Empty where the frame has no
    /// retail-model eye (the top-view debug camera, or the page's own
    /// vantage).
    pub fn play_camera_eye(&mut self) -> Vec<f32> {
        let frame = self.resolve_camera_frame();
        camera_frame::frame_eye(&frame)
            .map(|e| e.to_vec())
            .unwrap_or_default()
    }

    /// This frame's camera inputs as JSON, for the page's diagnostics and for
    /// the parity oracles:
    /// ```text
    /// { "arm": "follow" | "cutscene" | "worldmap_walk" | "worldmap_topview"
    ///          | "host_debug_orbit",
    ///   "focus": [x, y, z], "pitch": rad, "yaw": rad, "roll": rad,
    ///   "h": f, "tr": [x, y, z],         // absent on the two orbit arms
    ///   "zone": true | false,            // follow arm composed from the
    ///                                    // scene's camera-region record
    ///   "knobs": { "orbit": rad, "tilt": rad, "zoom": f, "live": bool } }
    /// ```
    pub fn play_camera_view_json(&mut self) -> String {
        let frame = self.resolve_camera_frame();
        let (arm, view) = match &frame {
            FieldCameraFrame::Cutscene(v) => ("cutscene", Some(*v)),
            FieldCameraFrame::Follow(v) => ("follow", Some(*v)),
            FieldCameraFrame::Venue(v) => ("venue", Some(*v)),
            FieldCameraFrame::WorldMapWalk { view, .. } => ("worldmap_walk", Some(*view)),
            FieldCameraFrame::WorldMapDisplay { view, .. } => ("worldmap_display", Some(*view)),
            FieldCameraFrame::WorldMapTopView { .. } => ("worldmap_topview", None),
            FieldCameraFrame::HostDebugOrbit => ("host_debug_orbit", None),
        };
        let knobs = serde_json::json!({
            "orbit": self.scene_host.camera().manual_orbit,
            "tilt": self.scene_host.camera().manual_tilt,
            "zoom": self.scene_host.camera().manual_zoom,
            "live": self.play_camera_knobs_live(),
        });
        match view {
            Some(v) => serde_json::json!({
                "arm": arm,
                "focus": v.focus, "pitch": v.pitch, "yaw": v.yaw, "roll": v.roll,
                "h": v.h, "tr": v.tr_eye,
                "zone": self.scene_host.camera().zone.active,
                "knobs": knobs,
            })
            .to_string(),
            None => serde_json::json!({ "arm": arm, "knobs": knobs }).to_string(),
        }
    }

    /// Whether the GPU dithers this frame (`World::frame_dither`: the game's
    /// dither word, field op `4C ED`, and in a battle the ground grid's draw
    /// that carries it), which the page's PlayStation pixel look gates its dither
    /// on.
    pub fn play_draw_dither(&self) -> bool {
        self.scene_host
            .host()
            .is_none_or(|h| h.world.frame_dither())
    }

    /// This frame's dither cut (`World::battle_dither_cut`) as the link `w`
    /// past its farthest undithered entry, which the page's mesh pass compares
    /// a primitive's link with (`setDitherCut`): a battle leaf links at its
    /// corners' mean `SZ` over sixteen, and `SZ` is clip `w` in battle units
    /// (`battle_fx::battle_link_depth`). `0` when there is no cut.
    pub fn play_dither_cut_w(&self) -> f32 {
        self.scene_host
            .host()
            .and_then(|h| h.world.battle_dither_cut())
            .map_or(0.0, |through| ((through + 1) * 16) as f32)
    }

    /// This frame's retail GTE **NCLIP** winding-rejection mode for the
    /// scene pass - the word the page hands `TmdRenderer.setNclipCull`, from
    /// the shared [`camera_frame::nclip_cull_mode`] the native window's
    /// `Renderer::set_backface_cull` call also reads. `2` for the field pass
    /// and for a cutscene camera on any other non-overworld mode; `0`
    /// otherwise, which is both-sided drawing. Under the pause menu the mode
    /// is the suspended scene's (`BootSession::frame_draw_mode`), as natively:
    /// the field still draws under the wipe.
    pub fn play_render_nclip_mode(&self) -> u32 {
        let mode = self
            .scene_host
            .session()
            .map_or(SceneMode::Title, |s| s.frame_draw_mode());
        camera_frame::nclip_cull_mode(self.cutscene_owns_frame(), mode)
    }

    /// The NCLIP word for the overworld's object draws - landmarks,
    /// decoration cells, posed props and the leader, not the ground - from
    /// the shared [`camera_frame::world_map_object_nclip`] the native window's
    /// world-map draw marks read. `0` off the overworld.
    pub fn play_world_map_object_nclip(&self) -> u32 {
        let mode = self
            .scene_host
            .session()
            .map_or(SceneMode::Title, |s| s.frame_draw_mode());
        camera_frame::world_map_object_nclip(mode)
    }

    /// This frame's retail per-primitive near reject for the scene pass -
    /// the `[enable, sz_per_w, ot_shift, near_otz]` word the page hands
    /// `TmdRenderer.setPrimNear` (the GLSL `u_prim_near`), from the shared
    /// [`camera_frame::prim_near_cut`] the native window's
    /// `Renderer::set_prim_near_reject` call also reads. `retail_camera` is
    /// `false` under the page's debug camera, which retail never had.
    ///
    /// On the overworld, which runs no near reject there, the word carries
    /// the entry scale alone (`enable` `0`): the frame links by entry on it
    /// ([`camera_frame::prim_link_scale`], the native window's
    /// `Renderer::set_prim_near_reject_linked`).
    pub fn play_render_prim_near(&mut self, retail_camera: bool) -> Vec<f32> {
        let mode = self
            .scene_host
            .host()
            .map_or(SceneMode::Title, |h| h.world.draw_mode());
        let curve_scale = if mode == SceneMode::WorldMap {
            self.play_render_curve_scale()
        } else {
            0.0
        };
        let params = legaia_render_kernels::prim_near_reject::shader_params_linked(
            camera_frame::prim_near_cut(mode, retail_camera),
            camera_frame::prim_gpu_span_h(
                mode,
                retail_camera,
                self.scene_host.camera().globals.0[9] as f32,
            ),
            camera_frame::prim_link_scale(mode, retail_camera, curve_scale),
        );
        let reach = self.scene_host.host_cam().map(|(host, camera)| {
            legaia_engine_world_views::field_view_window::long_reach(
                &host.world,
                mode,
                camera,
                !retail_camera,
                self.page_toggles.view_widen,
            )
        });
        legaia_render_kernels::prim_near_reject::keep_long(params, reach.unwrap_or_default())
            .to_vec()
    }

    /// This frame's GTE register limits for the scene pass - the `[sz_per_w,
    /// h, 0, 0]` word the page hands `TmdRenderer.setGteSat` (the GLSL
    /// `u_gte_sat`, read under PSX mode), from the shared
    /// [`camera_frame::gte_saturation`] the native window's
    /// `Renderer::set_gte_saturation` call also reads.
    pub fn play_render_gte_sat(&mut self, retail_camera: bool) -> Vec<f32> {
        let curve_scale = self.play_render_curve_scale();
        let mode = self
            .scene_host
            .host()
            .map_or(SceneMode::Title, |h| h.world.draw_mode());
        legaia_render_kernels::prim_near_reject::gte_saturation_params(
            camera_frame::gte_saturation(
                mode,
                retail_camera,
                self.scene_host.camera().globals.0[9] as f32,
                curve_scale,
                match mode {
                    SceneMode::Fishing => {
                        self.minigame_ui.fishing_surface.scene().map(|s| s.camera.h)
                    }
                    _ => self
                        .scene_host
                        .host()
                        .and_then(|h| h.world.minigames.stage_h()),
                },
            ),
        )
        .to_vec()
    }

    /// This frame's camera in the GTE's words for the scene pass:
    /// `[focus x, y, z, 1, eye x, y, z, 0]` (the GLSL `u_gte_focus` /
    /// `u_gte_eye`), or empty when the frame keeps the host's matrices. It
    /// is the native window's `frame_gte_camera` over the same shared
    /// [`camera_frame::gte_saturation`] and
    /// [`legaia_render_kernels::gte::GteDrawCamera`], staged under the same
    /// gate as `Renderer::active_gte_camera`: PSX mode and a register limit
    /// for the frame. Each draw then asks
    /// [`Self::play_gte_draw_matrix`] for its registers.
    ///
    /// Call after [`Self::play_camera_vp`], which records the frame's field
    /// view.
    pub fn play_render_gte_camera(&mut self, retail_camera: bool) -> Vec<f32> {
        self.frame_gte_camera = None;
        if !self.page_toggles.psx_render {
            return Vec::new();
        }
        let sat = self.play_render_gte_sat(retail_camera);
        if sat.first().is_none_or(|&k| k <= 0.0) {
            return Vec::new();
        }
        let mode = self
            .scene_host
            .host()
            .map_or(SceneMode::Title, |h| h.world.draw_mode());
        let view = match mode {
            SceneMode::Field | SceneMode::WorldMap => self.last_frame_field_view,
            // The hall draws through the frame's venue camera (the native
            // frame's `FieldCameraFrame::Venue`), in raw world coordinates
            // (`play_mg_dance_venue_vp_world`).
            SceneMode::Dance => self.resolve_camera_frame().field_view(),
            SceneMode::BakaFighter => self.scene_host.host().and_then(|h| {
                Some(
                    h.world
                        .minigames
                        .baka_fighter
                        .as_ref()?
                        .duel_camera()
                        .view(),
                )
            }),
            SceneMode::Fishing => self.minigame_ui.fishing_surface.scene().map(|s| s.camera),
            _ => None,
        };
        let Some(view) = view else {
            return Vec::new();
        };
        let cam = legaia_render_kernels::gte::GteDrawCamera::from_field_view(&view, sat[0]);
        self.frame_gte_camera = Some(cam);
        let [fx, fy, fz] = cam.focus.map(|v| v as f32);
        let [ex, ey, ez] = cam.eye.map(|v| v as f32);
        vec![fx, fy, fz, 1.0, ex, ey, ez, 0.0]
    }

    /// One draw's clip matrix rebuilt with the whole registers retail loads
    /// for it ([`legaia_render_kernels::gte::GteDrawCamera::whole_register_matrix`],
    /// the call the native renderer makes per draw), 16 floats column-major,
    /// for `mvp` (the draw's view-projection times its model) under this
    /// frame's [`Self::play_render_gte_camera`]. `cell`: a terrain or
    /// decoration cell, whose translation floors under the eye words. Empty
    /// when the frame has no GTE camera or the draw is off the grid (a scaled
    /// or between-units placement): the draw keeps its matrix.
    pub fn play_gte_draw_matrix(&self, mvp: &[f32], cell: bool) -> Vec<f32> {
        let (Some(cam), Ok(m)) = (self.frame_gte_camera, <&[f32; 16]>::try_from(mvp)) else {
            return Vec::new();
        };
        let placement = if cell {
            legaia_render_kernels::gte::GtePlacement::Cell
        } else {
            legaia_render_kernels::gte::GtePlacement::Actor
        };
        cam.whole_register_matrix(&glam::Mat4::from_cols_array(m), placement)
            .map(|r| r.to_cols_array().to_vec())
            .unwrap_or_default()
    }

    /// An overworld decoration's depth cue as PSX mode takes it, the native
    /// window's `deco_cue` under its GTE camera: the `IR0` (in 4096ths) of
    /// [`legaia_engine_field::overworld_ground_cue::decoration_draw_cue_exact`]
    /// off the `TR` z of the cell's whole registers for `mvp`, with the low
    /// bit raised for a `flagged` record. `0` = no cue; `-1` when the frame
    /// has no GTE camera or the cell is off the grid, where the page keeps
    /// its own `f32` cue, as the window does.
    pub fn play_decoration_cue_ir0(&self, mvp: &[f32], flagged: bool) -> i32 {
        let (Some(cam), Ok(m)) = (self.frame_gte_camera, <&[f32; 16]>::try_from(mvp)) else {
            return -1;
        };
        match cam.draw_registers(
            &glam::Mat4::from_cols_array(m),
            legaia_render_kernels::gte::GtePlacement::Cell,
        ) {
            Some((_, tr)) => {
                legaia_engine_field::overworld_ground_cue::decoration_draw_cue_exact(tr[2], flagged)
                    .map_or(0, |c| (c.ir0 * 4096.0).round() as i32)
            }
            None => -1,
        }
    }

    /// This frame's field ground depth rule - the drop the page hands
    /// `TmdRenderer.setGroundDrop` (the GLSL `u_ground_drop`), from the shared
    /// `field_view_window::field_ground_drop` the native window's
    /// `Renderer::set_field_ground_drop` call also reads. `0` keeps retail's
    /// ordering-table buckets (retail's angles under the page's PSX look, at
    /// any distance preset, and off the field); `debug_camera` is the page's
    /// `F3` vantage.
    pub fn play_render_ground_drop(&self, debug_camera: bool) -> f32 {
        self.scene_host
            .host()
            .and_then(|h| {
                let draw_mode = self
                    .scene_host
                    .session()
                    .map_or(h.world.mode, |s| s.frame_draw_mode());
                legaia_engine_world_views::field_view_window::field_ground_drop_under(
                    &h.world,
                    draw_mode,
                    self.scene_host.camera(),
                    debug_camera,
                    self.page_toggles.psx_render,
                )
            })
            .unwrap_or(0.0)
    }

    /// [`prim_near_reject::prim_corner_plan`](legaia_render_kernels::prim_near_reject::prim_corner_plan),
    /// flat: five words per vertex (four corner vertices and the count), which
    /// a mesh keeps across re-poses so the page fills the stream from its
    /// positions without a call per pose. Empty for an out-of-range index, as
    /// [`Self::prim_corner_refs`] is.
    pub fn prim_corner_plan(&self, vertex_count: u32, indices: &[u32]) -> Vec<u32> {
        if indices.iter().any(|&i| i >= vertex_count) {
            return Vec::new();
        }
        legaia_render_kernels::prim_near_reject::prim_corner_plan(vertex_count as usize, indices)
            .into_iter()
            .flatten()
            .collect()
    }

    /// Per-vertex primitive-corner records for a triangle mesh - the stream
    /// the page binds as `a_prim_c0..a_prim_c3`, from the same
    /// [`legaia_render_kernels::prim_near_reject::prim_corner_refs`] the native
    /// renderer's mesh upload packs. `positions` is `x, y, z` per vertex;
    /// the result is 13 floats per vertex.
    pub fn prim_corner_refs(&self, positions: &[f32], indices: &[u32]) -> Vec<f32> {
        let pos: Vec<[f32; 3]> = positions.as_chunks::<3>().0.to_vec();
        let n = pos.len() as u32;
        if indices.iter().any(|&i| i >= n) {
            return Vec::new();
        }
        legaia_render_kernels::prim_near_reject::prim_corner_refs(&pos, indices)
            .into_iter()
            .flatten()
            .collect()
    }

    /// This frame's overworld-curvature scale for the scene pass - the
    /// `clip.w`-to-`SZ` factor the page hands `TmdRenderer.setOverworldCurve`
    /// (the GLSL `u_curve`), from the shared
    /// `legaia_engine_field::camera_frame::frame_curve_scale` the
    /// native window's `Renderer::set_overworld_curvature` call also reads.
    /// `0` (flat) off the kingdom overworld and under the top-view debug
    /// camera. A query, not a step: it resolves the frame's **arm** without
    /// advancing the cutscene glide, and the scale depends on nothing else.
    pub fn play_render_curve_scale(&mut self) -> f32 {
        // Off the overworld the scale is 0 whatever the frame; asking first
        // keeps a field session from paying for the box.
        if !self
            .scene_host
            .host()
            .is_some_and(|h| h.world.overworld_bit())
        {
            return 0.0;
        }
        let aabb = self.scene_aabb();
        let scripted = self.cutscene_owns_frame();
        let Some(view) = self.host_view_at(aabb) else {
            return 0.0;
        };
        view.curve_scale(scripted.then(|| view.scripted_target()))
    }

    /// The overworld curvature table's build offset for the scene pass, in
    /// PSX stage rows - the word the page hands `TmdRenderer.setOverworldCurve`
    /// beside the scale (the GLSL `u_curve_bias`), from the shared
    /// `World::overworld_curve_bias` the native window's
    /// `Renderer::set_overworld_curve_bias` call also reads. `0` off the
    /// kingdom overworld and after a scene load; `-6` from the map display's
    /// first rebuild until the next load.
    pub fn play_render_curve_bias(&self) -> f32 {
        self.scene_host
            .host()
            .and_then(|h| h.world.overworld_curve_bias())
            .map_or(0.0, f32::from)
    }

    /// The camera-occlusion fade's focus point for this frame, in the page's
    /// **Y-up draw frame**, or empty when the engine side of the arming gate
    /// says no ([`legaia_engine_screens::field_occlusion::fade_armed`] + a live
    /// player actor).
    ///
    /// It is the same point [`Self::field_player_occluded`] ray-casts to -
    /// the shared `player_body_centre` kernel - which is the whole reason it
    /// is an export rather than three lines of JS: the page used to stage the
    /// actor's own `world_y` while the gate tested the floor tier under it,
    /// so on any tile where those differ the dissolve hole sat off the
    /// character. The host's own terms (its master toggle, a pause menu or
    /// name-entry overlay owning the screen, the `F3` debug vantage, a VR
    /// first-person eye) stay on the page.
    ///
    /// Six floats: the body centre, then the floor point under it
    /// ([`legaia_engine_screens::field_occlusion::player_feet`]) - the anchor of
    /// the feet-line rule that keeps the ground in front of the character
    /// from dissolving.
    pub fn play_occlusion_focus(&self) -> Vec<f32> {
        let cutscene = self.cutscene_owns_frame();
        let Some(host) = self.scene_host.host() else {
            return Vec::new();
        };
        if !legaia_engine_screens::field_occlusion::fade_armed(&host.world, cutscene) {
            return Vec::new();
        }
        let w = &host.world;
        match (
            legaia_engine_screens::field_occlusion::player_body_centre(w),
            legaia_engine_screens::field_occlusion::player_feet(w),
        ) {
            // Retail Y-down -> the page's Y-up draw frame.
            (Some(c), Some(f)) => vec![c[0], -c[1], c[2], f[0], -f[1], f[2]],
            _ => Vec::new(),
        }
    }

    /// One frame of the camera-occlusion fade, gate to ramp, through the
    /// kernels the native window's `stage_occlusion_fade` runs:
    /// `field_occlusion::host_fade_arming` over the page's own terms, the
    /// visibility gate against `eye_*` (RAW retail Y-down world - the page
    /// negates its `_eye()` Y on the way in), then `FadeFrame::step`. The
    /// draws the fade may dissolve this frame are
    /// [`Self::field_occlusion_fade_draws`].
    ///
    /// `[strength, centre xyz, feet xyz]` in the page's Y-up draw frame when
    /// a focus is to be staged, empty otherwise. The page used to carry the
    /// ramp's ease and snap in `play-app.js`.
    ///
    /// `screen_owned` is only the screens the **page** owns; the ones the
    /// engine owns - the pause menu and a menu-runtime screen (shop, inn,
    /// prize exchange), the native window's `menu_runtime.is_open()` term -
    /// are folded in here ([`Self::occlusion_screen_owned`]). The page used
    /// to spell them as three frame locals; when the tick owner moved into
    /// the engine (`play_frame_ticks`) the locals went with it and the
    /// argument became a `ReferenceError` the frame's `try` swallowed, so
    /// the fade never staged on the page at all.
    pub fn play_occlusion_fade(
        &mut self,
        eye_x: f32,
        eye_y: f32,
        eye_z: f32,
        enabled: bool,
        debug_camera: bool,
        screen_owned: bool,
    ) -> Vec<f32> {
        use legaia_engine_screens::field_occlusion as fo;
        let cutscene = self.cutscene_owns_frame();
        let terms = fo::FadeHostTerms {
            enabled,
            debug_camera,
            screen_owned: screen_owned || self.occlusion_screen_owned(),
        };
        let focus = self.scene_host.host().and_then(|host| {
            let w = &host.world;
            let arming = fo::host_fade_arming(w, cutscene, terms);
            if arming == fo::FadeArming::Off {
                return None;
            }
            Some((arming, fo::player_body_centre(w)?, fo::player_feet(w)?))
        });
        let Some((arming, c, f)) = focus else {
            self.occl_fade.reset();
            return Vec::new();
        };
        // Under a script hold the gate does not run: the ramp eases out
        // from where it stood (`FadeArming::ScriptHeld`).
        let verdict = if arming == fo::FadeArming::Armed {
            self.field_occluding_draws(eye_x, eye_y, eye_z)
        } else {
            None
        };
        match self.occl_fade.step(verdict) {
            // Retail Y-down -> the page's Y-up draw frame.
            Some(s) => vec![s, c[0], -c[1], c[2], f[0], -f[1], f[2]],
            None => Vec::new(),
        }
    }

    /// Whether an engine-owned screen covers the field this frame - the
    /// pause menu or a menu-runtime screen - so the occlusion fade stands
    /// down under it ([`Self::play_occlusion_fade`]'s engine half of the
    /// `screen_owned` term).
    pub(crate) fn occlusion_screen_owned(&self) -> bool {
        self.play_menu.is_some() || self.menu.is_open()
    }

    /// Project the lead onto the 240-line stage and hand the result to the
    /// field party HUD's decision kernel - the browser twin of the native
    /// window's `field_hud_projected_player_y`, and now the same derivation:
    /// the actor origin raised `0x80` (retail's own `addiu v0,v0,-0x80`)
    /// through **this frame's camera with the cutscene arm suppressed**.
    ///
    /// The page used to project in JS through the live draw VP, so under a
    /// scripted shot the readout's band test ran against the cutscene
    /// framing while the native window's ran against the follow camera.
    /// `[`Self::set_field_player_screen_y`]` stays for the headless oracles.
    pub fn play_field_hud_project(&mut self, view_w: f32, view_h: f32) {
        let aspect = view_w.max(1.0) / view_h.max(1.0);
        // The HUD band is the FOLLOW camera's reading: a scripted shot must
        // not decide where the readout sits.
        let aabb = self.scene_aabb();
        let Some(view) = self.host_view_at(aabb) else {
            self.set_field_player_screen_y(crate::runtime::NO_FIELD_PROJECTION);
            return;
        };
        let world = view.world;
        let pos = world
            .player_actor_slot
            .map(usize::from)
            .and_then(|s| world.actors.get(s))
            .filter(|a| a.active || a.tmd_binding.is_some())
            .map(|a| {
                [
                    a.move_state.world_x as f32,
                    a.move_state.world_y as f32 - 128.0,
                    a.move_state.world_z as f32,
                ]
            });
        let frame = view.follow_frame();
        let vp = camera_frame::frame_vp(&frame, aabb, aspect).map(y_down_vp);
        let gte = camera_frame::gte_saturation(
            world.mode,
            true,
            self.scene_host.camera().globals.0[9] as f32,
            1.0,
            None,
        );
        let out = match (pos, vp, gte) {
            (Some(p), Some(m), Some((sz_per_w, h))) => {
                // Column-major 4x4: row 1 is the Y row, row 3 the W row.
                let cy = m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13];
                let cw = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15];
                i32::from(legaia_engine_field::world_map_panel_actors::hud_stage_row(
                    cy, cw, sz_per_w, h,
                ))
            }
            _ => crate::runtime::NO_FIELD_PROJECTION,
        };
        self.set_field_player_screen_y(out);
    }

    /// The GTE `H` the engine camera is projecting through this frame - the
    /// live camera global with `camera_view`'s field fallback applied. The
    /// parity test compares the page's resolved frame against this rather
    /// than against a pinned constant: a scene's entry beat may glide slot
    /// `9` (town01's names `500`), so the value is a per-frame output.
    pub fn play_camera_gte_h(&self) -> f32 {
        match self.scene_host.camera().globals.h() {
            0 => camera_frame::FIELD_H,
            v => v as f32,
        }
    }

    /// The compass azimuth the engine camera is publishing this tick
    /// (`Camera::compass_azimuth_units_for` the live world), for the page's
    /// diagnostics and the compass oracle.
    pub fn debug_compass_azimuth(&self) -> u16 {
        match self.scene_host.host() {
            Some(h) => self.scene_host.camera().compass_azimuth_units_for(&h.world),
            None => self.scene_host.camera().compass_azimuth_units(),
        }
    }

    /// The zone-driven follow camera's live `(pitch, yaw)` in PSX 12-bit units
    /// - the composed `_DAT_8007B790/92` the engine eases per frame - or
    /// empty while no scene terrain drives it. What the parity oracle
    /// compares the page's follow view against: the value is per scene and
    /// per tile, not a pin.
    pub fn play_camera_follow_angles(&self) -> Vec<i32> {
        match self.scene_host.camera().zone_follow_yaw_units() {
            Some(yaw) => vec![i32::from(self.scene_host.camera().globals.0[0] as i16), yaw],
            None => Vec::new(),
        }
    }

    /// The user's drag-orbit around the follow target, radians, compass sense
    /// - [`legaia_engine_field::camera::Camera::manual_orbit`], the same field
    /// the native window's left-mouse drag writes. Feeding it here rather
    /// than keeping a page-local yaw is what keeps the movement compass
    /// (`compass_azimuth_units`) tracking the view on both hosts.
    pub fn play_camera_set_orbit(&mut self, radians: f32) {
        self.scene_host.camera_mut().manual_orbit = radians.rem_euclid(std::f32::consts::TAU);
    }

    /// Current drag-orbit, radians.
    pub fn play_camera_orbit(&self) -> f32 {
        self.scene_host.camera().manual_orbit
    }

    /// Swing the orbit by `radians` from the page's **debug orbit** vantage
    /// (`F3`), through the shared
    /// [`legaia_engine_field::camera::Camera::debug_orbit_by`] the native
    /// window's own `F3` drag calls. Un-gated by the cutscene (the debug
    /// vantage is a dev viewpoint) but field-only.
    ///
    /// Both hosts compose that vantage as `fixed diagonal + manual_orbit`, so
    /// steering the one field is what makes leaving the toggle continuous.
    /// The page used to steer a private yaw while `F3` was on and then write
    /// its NEGATION into `manual_orbit` on the way out - which, since the two
    /// track together with `F3` off, flipped the orbit by twice its value
    /// every time the toggle was cycled.
    pub fn play_camera_debug_orbit_by(&mut self, radians: f32) -> bool {
        match self.scene_host.host_cam_mut() {
            Some((h, camera)) => camera.debug_orbit_by(&h.world, radians),
            None => false,
        }
    }

    /// The page's **debug orbit** (`F3`) as a view-projection, column-major
    /// in the page's Y-up draw frame, and the camera the field effects the
    /// engine projects (light beams, particles, fog sheets, drop shadows) go
    /// through until [`Self::play_clear_debug_orbit`]. `focus` is in the draw
    /// frame; `pitch` is the page's, from straight down; `distance` is the
    /// eye's from the focus and `fov_y` the vertical field of view, radians.
    /// Empty when the focus is not three numbers.
    pub fn play_debug_orbit_vp(
        &mut self,
        focus: &[f32],
        yaw: f32,
        pitch: f32,
        distance: f32,
        fov_y: f32,
        aspect: f32,
    ) -> Vec<f32> {
        let &[x, y, z] = focus else {
            return Vec::new();
        };
        let view = legaia_engine_camera::psx_camera::FieldCameraView::orbit(
            [x, -y, z],
            std::f32::consts::FRAC_PI_2 - pitch,
            yaw,
            distance,
            fov_y,
        );
        self.page_vantage = Some(view);
        view.vp(aspect).to_vec()
    }

    /// The page draws through the engine's camera again.
    pub fn play_clear_debug_orbit(&mut self) {
        self.page_vantage = None;
    }

    /// Whether the user's follow-camera knobs steer this frame
    /// ([`legaia_engine_field::camera::Camera::follow_knobs_live`]): free-roam
    /// field with no cutscene timeline owning the camera. `false` while a
    /// scripted shot runs - the camera is locked where the script put it -
    /// and off the field.
    pub fn play_camera_knobs_live(&self) -> bool {
        self.scene_host
            .host()
            .is_some_and(|h| self.scene_host.camera().follow_knobs_live(&h.world))
    }

    /// Swing the follow camera's orbit by `radians` (compass sense) through
    /// the cutscene-gated engine setter
    /// ([`legaia_engine_field::camera::Camera::orbit_by`]). Returns whether
    /// the gesture was taken; a drag during a cutscene is dropped rather
    /// than banked, so the view never snaps when control returns.
    pub fn play_camera_orbit_by(&mut self, radians: f32) -> bool {
        match self.scene_host.host_cam_mut() {
            Some((h, camera)) => camera.orbit_by(&h.world, radians),
            None => false,
        }
    }

    /// Tip the follow camera's tilt by `radians` (positive = further down),
    /// gated like [`Self::play_camera_orbit_by`]
    /// ([`legaia_engine_field::camera::Camera::tilt_by`]).
    pub fn play_camera_tilt_by(&mut self, radians: f32) -> bool {
        match self.scene_host.host_cam_mut() {
            Some((h, camera)) => camera.tilt_by(&h.world, radians),
            None => false,
        }
    }

    /// Scale the follow camera's continuous zoom by `factor` (`> 1` pulls
    /// the eye back), gated like [`Self::play_camera_orbit_by`]
    /// ([`legaia_engine_field::camera::Camera::zoom_by`]).
    pub fn play_camera_zoom_by(&mut self, factor: f32) -> bool {
        match self.scene_host.host_cam_mut() {
            Some((h, camera)) => camera.zoom_by(&h.world, factor),
            None => false,
        }
    }

    /// Current follow-camera tilt, radians.
    pub fn play_camera_tilt(&self) -> f32 {
        self.scene_host.camera().manual_tilt
    }

    /// Current follow-camera zoom multiplier.
    pub fn play_camera_zoom(&self) -> f32 {
        self.scene_host.camera().manual_zoom
    }

    /// The page's **Reset camera** button and canvas double-click: the
    /// follow camera back at the retail framing on the current lead, through
    /// the kernel the native window's double-click calls
    /// ([`legaia_engine_field::camera::Camera::recenter_follow`]). Orbit,
    /// tilt and zoom go to identity in any mode; in free roam a scripted
    /// shot left holding the focus is released too, which is what the
    /// knob-only reset could not undo. Returns whether the free-roam half
    /// ran (`false` while a cutscene, battle or the world map owns the shot).
    pub fn play_camera_reset_framing(&mut self) -> bool {
        match self.scene_host.host_cam_mut() {
            Some((h, camera)) => camera.recenter_follow(&h.world),
            None => {
                self.scene_host.camera_mut().reset_follow_knobs();
                false
            }
        }
    }

    /// Cycle the camera-distance preset (retail -> far -> farther), the
    /// native window's `T`. Returns the new preset's label.
    ///
    /// Steps the persisted option (`OptionsState::cycle_camera_distance`,
    /// the kernel the native key calls) rather than the camera alone: the
    /// options apply re-asserts the stored preset onto the camera, so a
    /// camera-only write was undone by the next apply and never saved.
    ///
    /// The edit is the shared hotkey's (`apply_options_hotkey` over
    /// `HostHotkey::CameraDistance`), so the page's button and its `T` key
    /// are the native `T` key.
    pub fn play_camera_cycle_distance(&mut self) -> String {
        legaia_engine_session::hotkeys::apply_options_hotkey(
            &mut self.options_state,
            legaia_engine_session::hotkeys::HostHotkey::CameraDistance,
        );
        self.persist_and_apply_options();
        self.options_state.camera_distance.label().to_string()
    }

    /// The follow-camera distance preset's label (`retail` / `far` /
    /// `farther`), for the page's control to show on load.
    pub fn play_camera_distance(&self) -> String {
        self.options_state.camera_distance.label().to_string()
    }

    /// `true` while the world map's **top-view debug camera** is live - the
    /// vantage retail's R1+R2+Cross chord toggles
    /// (`legaia_engine_field::world_map::WorldMapController`). The toggle
    /// itself is engine-side and identical on both hosts; this is only the
    /// readout a page needs to label its HUD.
    pub fn play_camera_is_top_view(&self) -> bool {
        self.scene_host
            .host()
            .and_then(|h| h.world.world_map.ctrl.as_ref())
            .is_some_and(|c| c.is_top_view())
    }
}
