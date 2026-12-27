//! Extracted from `window.rs` (mechanical split; behavior-preserving).

use super::*;

use legaia_engine_scene::field_env::{FloorAnchor, FloorWave};

#[path = "field_render/floor_wave.rs"]
mod floor_wave;
#[path = "field_render/placements.rs"]
mod placements;
#[path = "field_render/prop_animation.rs"]
pub(in crate::window) mod prop_animation;
#[path = "field_render/terrain.rs"]
mod terrain;
pub(in crate::window) use terrain::PosedLandmarkCells;

pub(super) use floor_wave::*;

/// Tag on a [`PlayWindowApp::posed_prop_frame_draws`] baked index naming a
/// shaded light-source variant (`field_lit.meshes`) rather than `meshes`.
pub(super) const LIT_VARIANT_TAG: usize = 1 << 30;

/// One world-map terrain stamp list: the draws, where the decoration run
/// starts, each draw's record and each draw's object key
/// (`field_env::placed_object_key_of`), each draw's far-corner link and each
/// draw's grid cell and cull radius.
pub(super) type WorldMapDrawList = (
    Vec<(usize, Mat4)>,
    usize,
    Vec<Option<usize>>,
    Vec<Option<usize>>,
    Vec<bool>,
    Vec<legaia_engine_scene::field_view_window::CellKey>,
    Vec<[f32; 3]>,
);

/// One baked placed-object draw list: the `(mesh, model)` draws, the floor
/// rungs each draw's Y came from, and which placed-object sweep owns each draw
/// ([`legaia_engine_scene::field_env::placed_window_key`]), and each draw's
/// grid cell + cull radius for the visible-tile crop
/// ([`legaia_engine_scene::field_view_window::CellKey`]), and each draw's bind
/// record ([`legaia_engine_scene::field_env::placed_bind_records`]; with the
/// cell, the key of its live actor state through
/// [`legaia_engine_scene::field_env::placed_object_key_of`]), all parallel.
pub(super) type PlacedDrawList = (
    Vec<(usize, Mat4)>,
    Vec<FloorAnchor>,
    Vec<Option<legaia_engine_scene::field_env::PlacedWindowKey>>,
    Vec<legaia_engine_scene::field_view_window::CellKey>,
    Vec<Option<usize>>,
    Vec<Option<CameraFacing>>,
    Vec<[f32; 3]>,
);

/// A camera-facing terrain / decoration cell
/// ([`legaia_engine_scene::field_env::EnvDraw::view_skip`]): the record's
/// `0x380` bits and the cell's own rotation-and-scale, kept so the frame can
/// rebuild the cell's model as `T(pos) * K * rot` against this frame's camera
/// (`legaia_render_kernels::gte::decoration_cell_basis`).
pub(super) type CameraFacing = (u16, Mat4);

/// [`PlayWindowApp::resolve_field_terrain_draws`]'s lists: the draws, the
/// ladder rungs each Y came from, the visible-tile crop keys, the
/// camera-facing cells and the coplanar lifts in the draws' translations
/// ([`legaia_engine_scene::coplanar_draws::depth_lifted_camera`]), all
/// parallel.
pub(super) type TerrainDrawList = (
    Vec<(usize, Mat4)>,
    Vec<FloorAnchor>,
    Vec<legaia_engine_scene::field_view_window::CellKey>,
    Vec<Option<CameraFacing>>,
    Vec<[f32; 3]>,
);

/// The coplanar lift ([`legaia_engine_scene::coplanar_draws`]) folded into
/// each field draw's translation, parallel to the four baked lists.
///
/// The frame takes each lift back out of the model and tests the draw that
/// much nearer in depth instead
/// ([`legaia_engine_scene::coplanar_draws::depth_lifted_camera`]): moved in
/// space, a lifted ground tile stood a step off every neighbour it abuts and
/// the step opened a crack along the seam, which retail (no lift, no depth
/// buffer) never draws. PSX mode and the clean frame alike.
#[derive(Debug, Clone, Default)]
pub(in crate::window) struct FieldDrawLifts {
    pub(in crate::window) terrain: Vec<[f32; 3]>,
    pub(in crate::window) terrain_color: Vec<[f32; 3]>,
    pub(in crate::window) placement: Vec<[f32; 3]>,
    pub(in crate::window) placement_color: Vec<[f32; 3]>,
}

impl FieldDrawLifts {
    /// Draw `di`'s `(model, camera)`: the lift out of the model and into the
    /// camera's depth. As baked for a draw with no lift.
    ///
    /// `linked` is a frame drawn by ordering-table entry
    /// (`Renderer::link_entries_active`): retail's link order settles two
    /// coplanar draws there, as it does on the console, so the lift comes out
    /// of the model and nothing goes into the depth. Pulled nearer, a decal
    /// one entry behind a ground cell came out in front of it
    /// (`vozz_tree_revival_return`: the tree's ray quad on entry `356`, the
    /// cell under it on `355`).
    pub(in crate::window) fn depth_draw(
        lifts: &[[f32; 3]],
        di: usize,
        model: Mat4,
        cam: Mat4,
        linked: bool,
    ) -> (Mat4, Mat4) {
        match lifts.get(di) {
            Some(&lift) if lift != [0.0; 3] && linked => {
                (Mat4::from_translation(-glam::Vec3::from(lift)) * model, cam)
            }
            Some(&lift) if lift != [0.0; 3] => {
                let model = Mat4::from_translation(-glam::Vec3::from(lift)) * model;
                // The pull is the lift's length at the depth of the draw's
                // origin (`coplanar_draws::depth_lifted_camera`).
                let w_origin = (cam * model).w_axis.w;
                (
                    model,
                    Mat4::from_cols_array(
                        &legaia_engine_scene::coplanar_draws::depth_lifted_camera(
                            cam.to_cols_array(),
                            lift,
                            w_origin,
                        ),
                    ),
                )
            }
            _ => (model, cam),
        }
    }
}

impl PlayWindowApp {
    /// Shade the env draws' light-source rows under the world's live field
    /// light: one shaded copy of each lit mesh per folded light matrix,
    /// retail's `L * Rot` for a placed object and `L * Rz * Ry * Rx` for a
    /// cell (`legaia_engine_field::field_lit_mesh`). Runs after an
    /// asset upload and again whenever the live light changes (op `4C 8A`).
    pub(super) fn rebuild_field_lit_meshes(&mut self) {
        let light = self.session.host.world.presentation.field_light;
        let lit = &mut self.field_lit;
        lit.light = Some(light);
        lit.meshes.clear();
        lit.terrain.clear();
        lit.placement.clear();
        lit.posed.clear();
        lit.world_map.clear();
        let census_on = self.draw_census.is_some();
        let mut lit_census: Vec<legaia_engine_system::draw_census::MeshCensus> = Vec::new();
        // `LEGAIA_DIAG_NO_LIT_ROWS` leaves the lit rows at their neutral
        // texel, for before/after frames.
        if lit.sources.is_empty() || std::env::var_os("LEGAIA_DIAG_NO_LIT_ROWS").is_some() {
            return;
        }
        let Some(r) = self.win.renderer.as_ref() else {
            return;
        };
        let mut keys: std::collections::HashMap<(usize, [[i32; 3]; 3]), usize> =
            std::collections::HashMap::new();
        let sources = &lit.sources;
        let env_meshes = &self.meshes;
        let shaded = &mut lit.meshes;
        // A terrain / decoration cell folds its record angles into the light
        // matrix in the per-cell prep's own order (`cell_light_matrix`); a
        // placed object folds its draw rotation (`placed_light_matrix`), off
        // its record angles where the draw keeps them, else read back from
        // its model.
        enum Fold {
            Model,
            Placed([u16; 3]),
            Cell([u16; 3]),
        }
        let mut variant = |mesh_idx: usize, model: &Mat4, fold: Fold| -> Option<usize> {
            let (mesh, lit_vertices) = sources.get(&mesh_idx)?;
            use legaia_engine_field::field_lit_mesh as flm;
            let folded = match fold {
                Fold::Cell(angles) => flm::cell_light_matrix(&light, angles),
                Fold::Placed([x, y, z]) => {
                    flm::placed_light_matrix(&light, &flm::draw_rotation(x, y, z))
                }
                Fold::Model => {
                    let m3: [[f32; 3]; 3] =
                        std::array::from_fn(|row| std::array::from_fn(|col| model.col(col)[row]));
                    flm::placed_light_matrix(&light, &flm::rotation_from_matrix(m3))
                }
            };
            if let Some(&v) = keys.get(&(mesh_idx, folded)) {
                return Some(v);
            }
            let mut colors = mesh.colors.clone();
            legaia_engine_field::field_lit_mesh::shade_lit_rows_folded(
                &mut colors,
                lit_vertices,
                &light,
                &folded,
            );
            let mut cba_tsb = mesh.cba_tsb.clone();
            legaia_engine_field::field_lit_mesh::tag_lit_rows(&mut cba_tsb, lit_vertices);
            let up = r
                .upload_vram_mesh_linked(
                    &mesh.positions,
                    &mesh.uvs,
                    &cba_tsb,
                    &mesh.normals,
                    &colors,
                    &mesh.indices,
                    env_meshes
                        .get(mesh_idx)
                        .and_then(|m| m.link_walk_of(mesh.indices.len())),
                    &[],
                )
                .map_err(|e| log::warn!("lit env mesh upload skipped: {e:#}"))
                .ok()?;
            shaded.push(up);
            if census_on {
                lit_census.push(legaia_engine_system::draw_census::MeshCensus::from_mesh(
                    &mesh.positions,
                    &mesh.cba_tsb,
                    &colors,
                    &mesh.indices,
                ));
            }
            let v = shaded.len() - 1;
            keys.insert((mesh_idx, folded), v);
            Some(v)
        };
        let terrain: Vec<Option<usize>> = self
            .field_terrain_draws
            .iter()
            .enumerate()
            .map(|(i, (m, model))| {
                let fold = match self.field_terrain_cell_keys.get(i) {
                    Some(k) => Fold::Cell(k.angles),
                    None => Fold::Model,
                };
                variant(*m, model, fold)
            })
            .collect();
        let placement: Vec<Option<usize>> = self
            .field_placement_draws
            .iter()
            .map(|(m, model)| variant(*m, model, Fold::Model))
            .collect();
        let posed: Vec<Option<usize>> = self
            .field_posed_props
            .iter()
            .map(|p| p.baked.vram.and_then(|i| variant(i, &p.model, Fold::Model)))
            .collect();
        // The kingdom overworld's stamps: the landmarks (`FUN_8003A55C`'s
        // actors, drawn by `FUN_8001ADA4`) fold as placed objects, the
        // decoration cells of `FUN_801F69D8` as cells. PROT 0901's prim table
        // `0x801F8968` keeps slots `8..=11` on the SCUS light-source handlers
        // (`NCCS` / `NCCT`), so their lit rows shade on the overworld as on
        // the field. The model carries the world map's per-model flip, so the
        // fold reads the record angles, not the matrix.
        let deco_start = self.world_map_deco_start.0;
        let world_map: Vec<Option<usize>> = self
            .world_map_terrain_draws
            .iter()
            .enumerate()
            .map(|(i, (m, model))| {
                let angles = self.world_map_terrain_cells.get(i)?.angles;
                let fold = if i >= deco_start {
                    Fold::Cell(angles)
                } else {
                    Fold::Placed(angles)
                };
                variant(*m, model, fold)
            })
            .collect();
        lit.world_map = world_map;
        lit.terrain = terrain;
        lit.placement = placement;
        lit.posed = posed;
        if let Some(d) = self.draw_census.as_mut() {
            d.lit = lit_census;
        }
    }

    /// Re-shade the env draws when the live field light no longer matches
    /// the one they were shaded under.
    pub(super) fn sync_field_lit_meshes(&mut self) {
        if !self.field_lit.sources.is_empty()
            && self.field_lit.light != Some(self.session.host.world.presentation.field_light)
        {
            self.rebuild_field_lit_meshes();
        }
    }
}

impl PlayWindowApp {
    /// Debug-install a synthetic tile board (`LEGAIA_TILE_BOARD_DEMO=1`) so
    /// the per-cell tile-actor draw pass can be exercised visually: no
    /// retail scene MAN carries an op-0x49 sub-5 install (the census in
    /// `tests/tile_board_draw_live.rs` pins that), so without this the
    /// board renderer has no reachable on-screen trigger. Builds the same
    /// 14-byte `[0x49, sub-op 5, header]` window the field VM would hand
    /// `op49_menu_request`, centred a few tiles off the player so the
    /// follow camera frames it, with the tile templates pointed at the
    /// resident global-pool head (the effect-model library at `3..`).
    /// One-shot per scene: a no-op while a board is up or armed.
    pub(super) fn maybe_install_demo_tile_board(&mut self) {
        if std::env::var_os("LEGAIA_TILE_BOARD_DEMO").is_none() {
            return;
        }
        let world = &mut self.session.host.world;
        if world.install_demo_tile_board() {
            log::info!(
                "play-window: demo tile board installed ({} draw-list cells)",
                world.board.draw_list.len()
            );
        }
    }

    /// Retail's post-FMV control transfer, through the session (which also
    /// resets the camera globals and drops the queued SFX cues on a scene
    /// swap - no scene bank is staged, as retail's field init loads none),
    /// plus the render-side rebuild when the hand-off entered a new scene.
    /// The hand-off loads its scene outside the field VM's transition op, so
    /// no `SceneEntered` event follows it - the window used to only log the
    /// outcome and draw the trigger scene's meshes over the new world, which
    /// the browser play page already rebuilt (`runtime.rs`, the
    /// `fmv_handoff_scene` arm of `tick_frame`).
    pub(super) fn apply_fmv_handoff(&mut self) {
        if let Some(outcome) = self.session.apply_pending_fmv_handoff() {
            log::info!("cutscene: {outcome}");
            if matches!(
                outcome,
                legaia_engine_scene_host::scene_host::FmvHandoffOutcome::Entered { .. }
            ) {
                self.rebuild_scene_render_state();
            }
        }
    }

    /// Rebuild the window's render-side scene state after the host swapped
    /// scenes under it (a door transition: `SceneTickEvent::SceneEntered`).
    /// Rebuilds [`SceneResources`] for the newly loaded scene and re-runs
    /// [`Self::upload_assets`], which replaces the VRAM, mesh list, actor
    /// bindings, player mesh + locomotion clips, NPC/prop draws, terrain and
    /// placement draw lists wholesale. Soft-fails (logs, keeps the stale
    /// scene render) so a bad destination never crashes the window loop.
    pub(super) fn rebuild_scene_render_state(&mut self) {
        // Every caller swapped the scene. Retail's field entry
        // (`FUN_80025C24`) rewrites the camera globals and kills the mover, so
        // no glide pose survives the door.
        let started = std::time::Instant::now();
        legaia_engine_render::profile::startup("scene swap begins");
        match build_window_scene_resources(&self.session) {
            Ok(mut res) => {
                // The GPU's memory outlives the load: what this build does
                // not upload keeps the image the window showed, as the scene
                // host's build does for the page
                // (`WorldToggles::field_vram_carry`).
                if self.session.host.world.toggles.field_vram_carry
                    && let Some(prev) = self.cpu_vram_base.as_ref()
                {
                    res.vram.carry_unwritten(prev, &res.scene_tim_rects);
                }
                legaia_engine_render::profile::startup("scene resources");
                // Spawn-slot drain state is per-scene (the new scene's field
                // VM re-issues its own actor spawns; `upload_assets` re-seats
                // the player's slot).
                self.drained_spawn_slots.clear();
                self.scene_res = Some(res);
                self.scene_actors_pending = true;
                self.upload_assets();
                log::info!(
                    "play-window: scene render state rebuilt in {:.1} ms",
                    started.elapsed().as_secs_f64() * 1e3
                );
            }
            Err(e) => log::warn!("play-window: scene-resource rebuild failed: {e:#}"),
        }
    }
}
