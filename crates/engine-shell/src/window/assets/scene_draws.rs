//! Resolving the scene's draw lists against the uploaded geometry, and
//! committing geometry and lists to the window.

use super::*;
use crate::window::field_render::{PlacedDrawList, TerrainDrawList};

/// The field draw lists [`PlayWindowApp::resolve_field_draws`] resolves:
/// each list on the textured bridge and again on the colour-mesh bridge.
pub(super) struct FieldDraws {
    pub(super) posed_props: Vec<PosedPropDraw>,
    pub(super) placement: PlacedDrawList,
    pub(super) placement_color: PlacedDrawList,
    pub(super) terrain: TerrainDrawList,
    pub(super) terrain_color: TerrainDrawList,
}

pub(super) use super::super::field_render::WorldMapDrawList;

/// The world-map terrain stamps on both bridges.
pub(super) struct WorldMapDraws {
    pub(super) terrain: WorldMapDrawList,
    pub(super) terrain_color: WorldMapDrawList,
}

impl PlayWindowApp {
    /// Resolve the field static-geometry draws: each placed environment
    /// object and terrain tile -> its scene-pack mesh -> a world transform.
    /// Built here (not per-frame) because the placement table + pack are
    /// fixed for the scene; the field draw branch just replays the lists.
    pub(super) fn resolve_field_draws(
        &self,
        res: &SceneResources,
        geo: &SceneGeometry,
        scene_bundle: Option<&legaia_actor_formats::player_anm::PlayerAnmBundle>,
    ) -> FieldDraws {
        // Posed placed props (house doors, cupboards, the windmill): one draw
        // per placement + its live clip state, so each keeps its own cursor.
        // Resolved before the placement lists, which hand these props over.
        let posed_props = self.resolve_posed_props(res, &geo.posed_placement_meshes, scene_bundle);
        // Each resolver also hands back the floor-ladder rungs every draw's Y
        // came from, parallel to the draw list, so the live ladder can be
        // folded back in per frame (`FieldFloorWave` - the op-`0x4C` nibble-9
        // floor wave).
        let placement = self.resolve_field_placement_draws(
            res,
            &geo.tmd_src_index,
            &geo.posed_placement_meshes,
            true,
        );
        // Same resolver, but bridged through the colour-mesh list: the untextured
        // props' placement transforms map to `color_meshes` indices.
        let placement_color = self.resolve_field_placement_draws(
            res,
            &geo.color_tmd_src_index,
            &geo.posed_placement_meshes,
            false,
        );
        let terrain = self.resolve_field_terrain_draws(res, &geo.tmd_src_index);
        // Untextured ground tiles resolve through the colour-mesh bridge (the
        // textured bridge has no entry for them - they'd render as floor holes).
        let terrain_color = self.resolve_field_terrain_draws(res, &geo.color_tmd_src_index);
        log::info!(
            "play-window: {} field terrain draws (ground layer, +{} colour tiles)",
            terrain.0.len(),
            terrain_color.0.len()
        );
        FieldDraws {
            posed_props,
            placement,
            placement_color,
            terrain,
            terrain_color,
        }
    }

    /// The world-map terrain stamps, textured and then bridged through the
    /// colour-mesh list: the landmark pack's untextured F*/G* prims (hut
    /// roofs, colour-only landmarks) draw on the colour pipeline, as the
    /// field terrain's do.
    ///
    /// `posed_props` are the field draws' posed placed props: on a kingdom
    /// map the same pass draws the bound landmarks a clip poses, so they are
    /// left out of the static landmark stamps.
    pub(super) fn resolve_world_map_draws(
        &self,
        res: &SceneResources,
        geo: &SceneGeometry,
        posed_props: &[PosedPropDraw],
    ) -> WorldMapDraws {
        let posed_cells: crate::window::field_render::PosedLandmarkCells =
            posed_props.iter().map(|p| (p.anchor, p.key.cell)).collect();
        let terrain = self.resolve_world_map_terrain_draws(res, &geo.tmd_src_index, &posed_cells);
        let terrain_color =
            self.resolve_world_map_terrain_draws(res, &geo.color_tmd_src_index, &posed_cells);
        WorldMapDraws {
            terrain,
            terrain_color,
        }
    }

    /// The scene-pack tables the field effect paths look meshes up through:
    /// the move-VM stager TMD list and the env-pack-slot -> uploaded-mesh
    /// bridge of the VDF morph substitution.
    pub(super) fn install_field_pack_tables(
        &mut self,
        res: &SceneResources,
        tmd_src_index: &[usize],
    ) {
        // Field move-VM stager scene-pack TMD list: the environment pack
        // (`field_env::env_pack_tmd_indices`, scan order) = retail
        // `DAT_8007C018[5..]`, indexed by a field stager's relative
        // `model_sel` - the same list the browser page resolves its parts
        // through. Not the scene bundle's entry: in 22 scenes (`rikuroa`,
        // `taiku`, `doman`, `balden`, `nilboa` among them) the pack streams
        // from an entry the bundle does not name, and a bundle-keyed list left
        // every field-FX and ambient mesh part there undrawn on this host.
        // Kept as its own clone because `res` is consumed below; the field-FX
        // render path looks meshes up here instead of the battle
        // `global_tmd_pool`.
        self.field_stager_tmds = self
            .session
            .host
            .scene
            .as_ref()
            .map(|scene| {
                legaia_engine_scene::field_env::env_pack_tmd_indices(scene, res)
                    .into_iter()
                    .map(|i| (res.tmds[i].tmd.clone(), res.tmds[i].raw.clone()))
                    .collect()
            })
            .unwrap_or_default();
        self.morph_tmd_scratch.borrow_mut().clear();
        // Env-pack-slot -> uploaded-mesh bridge for the VDF morph
        // substitution (`redraw`'s `refresh_field_morph_meshes`).
        self.field_pack_mesh_idx = self
            .session
            .host
            .scene
            .as_ref()
            .map(|scene| {
                legaia_engine_scene::field_env::env_pack_tmd_indices(scene, res)
                    .into_iter()
                    .map(|ti| tmd_src_index.iter().position(|&x| x == ti))
                    .collect()
            })
            .unwrap_or_default();
        self.field_morph_live.clear();
        self.field_morph_color_live.clear();
        self.field_morph_restage = true;
        self.field_morph_obj.clear();
        self.field_morph_color_obj.clear();
        self.field_morph_sig.clear();
        self.field_morph_color_sig.clear();
        self.pending_object_morphs.clear();
    }

    /// Commit the uploaded geometry and the resolved lists to the window,
    /// then derive what hangs off them: the pack-slot bridges, the floor
    /// wave, the lit meshes, the ocean animation and the scene box.
    pub(super) fn commit_scene_geometry(
        &mut self,
        res: &SceneResources,
        geo: SceneGeometry,
        draws: FieldDraws,
        world_map: WorldMapDraws,
        world_map_slot4_lines: Option<LineGeometry>,
    ) {
        let SceneGeometry {
            meshes,
            census,
            tmd_data,
            tmd_src_index,
            color_meshes,
            color_tmd_src_index,
            lit_sources,
            sky_shells,
            posed_tmds,
            world_map_hf,
            ground_src,
            ground_census,
            slots,
            ..
        } = geo;
        self.env_mesh_slots = slots;
        let mut diag_census_out = (census, ground_census);
        let FieldDraws {
            posed_props,
            placement:
                (
                    field_placement_draws,
                    floor_placement,
                    placement_window_keys,
                    placement_cell_keys,
                    placement_records,
                    _,
                    placement_lifts,
                ),
            placement_color:
                (
                    field_placement_color_draws,
                    floor_placement_color,
                    placement_color_window_keys,
                    placement_color_cell_keys,
                    placement_color_records,
                    _,
                    placement_color_lifts,
                ),
            terrain:
                (field_terrain_draws, floor_terrain, terrain_cell_keys, terrain_facing, terrain_lifts),
            terrain_color:
                (
                    field_terrain_color_draws,
                    floor_terrain_color,
                    terrain_color_cell_keys,
                    terrain_color_facing,
                    terrain_color_lifts,
                ),
        } = draws;
        let WorldMapDraws {
            terrain:
                (
                    world_map_terrain_draws,
                    deco_start,
                    world_map_terrain_records,
                    world_map_terrain_keys,
                    world_map_terrain_far,
                    world_map_terrain_cells,
                    world_map_terrain_lifts,
                ),
            terrain_color:
                (
                    world_map_terrain_color_draws,
                    color_deco_start,
                    world_map_terrain_color_records,
                    world_map_terrain_color_keys,
                    world_map_terrain_color_far,
                    world_map_terrain_color_cells,
                    world_map_terrain_color_lifts,
                ),
        } = world_map;
        self.meshes = meshes;
        if let Some(d) = self.draw_census.as_mut() {
            *d = super::DrawCensusDiag {
                meshes: std::mem::take(&mut diag_census_out.0),
                ground: diag_census_out.1.take(),
                ..Default::default()
            };
        }
        self.scene_tmd_data = tmd_data;
        self.masked_tmds.borrow_mut().clear();
        self.morph_tmd_scratch.borrow_mut().clear();
        self.field_ground_sheets = ground_src
            .as_ref()
            .map(|g| {
                let draws = field_terrain_draws
                    .iter()
                    .enumerate()
                    .filter_map(|(di, (m, model))| Some((di, *tmd_src_index.get(*m)?, *model)));
                let placed = field_placement_draws
                    .iter()
                    .enumerate()
                    .filter_map(|(di, (m, model))| Some((di, *tmd_src_index.get(*m)?, *model)));
                legaia_engine_scene::ground_sheet::GroundSheets::build(draws, placed, res, &g.hf)
            })
            .unwrap_or_default();
        self.field_terrain_draws = field_terrain_draws;
        self.field_lit.sources = lit_sources;
        self.field_sky_shells = sky_shells;
        self.field_lit.light = None;
        self.field_terrain_color_draws = field_terrain_color_draws;
        self.field_terrain_cell_keys = terrain_cell_keys;
        self.field_terrain_color_cell_keys = terrain_color_cell_keys;
        self.field_terrain_facing = terrain_facing;
        self.field_terrain_color_facing = terrain_color_facing;
        self.field_placement_draws = field_placement_draws;
        self.color_meshes = color_meshes;
        self.field_placement_color_draws = field_placement_color_draws;
        self.field_placement_window_keys = placement_window_keys;
        self.field_placement_color_window_keys = placement_color_window_keys;
        self.field_placement_cell_keys = placement_cell_keys;
        self.field_placement_color_cell_keys = placement_color_cell_keys;
        self.field_placement_records = placement_records;
        self.field_placement_color_records = placement_color_records;
        self.field_draw_lifts = super::super::field_render::FieldDrawLifts {
            terrain: terrain_lifts,
            terrain_color: terrain_color_lifts,
            placement: placement_lifts,
            placement_color: placement_color_lifts,
        };
        // Pack slot -> uploaded mesh, for the placed objects a motion
        // stream re-binds (`World::object_live_models`).
        let env_tmds = self
            .session
            .host
            .scene
            .as_ref()
            .map(|s| legaia_engine_scene::field_env::env_pack_tmd_indices(s, res))
            .unwrap_or_default();
        let bridge = |src: &[usize]| -> Vec<Option<usize>> {
            env_tmds
                .iter()
                .map(|&r| src.iter().position(|&s| s == r))
                .collect()
        };
        // Only where a prop is posed at all: the posed pass alone reads it.
        self.field_pack_tmds = if posed_props.is_empty() {
            Vec::new()
        } else {
            env_tmds
                .iter()
                .map(|&r| {
                    res.tmds
                        .get(r)
                        .map(|t| std::sync::Arc::new(((*t.tmd).clone(), t.raw.to_vec())))
                })
                .collect()
        };
        self.field_pack_meshes = bridge(&tmd_src_index);
        self.field_pack_color_meshes = bridge(&color_tmd_src_index);
        // The ladder those four lists were baked against, plus their per-draw
        // rungs: `handle_redraw` folds any later movement into the matrices.
        let floor_base = self.session.host.scene.as_ref().and_then(|s| {
            s.field_floor_height_lut(&self.session.host.index)
                .ok()
                .flatten()
        });
        self.field_floor_wave = field_render::FieldFloorWave::install(
            floor_base,
            floor_terrain,
            floor_terrain_color,
            floor_placement,
            floor_placement_color,
        );
        // The posed props own their own draws (one per placement, so each keeps
        // its own clip cursor) and their own live animation state.
        self.field_posed_tmds = posed_tmds;
        self.field_posed_props = posed_props;
        self.world_map_terrain_draws = world_map_terrain_draws;
        self.world_map_terrain_color_draws = world_map_terrain_color_draws;
        self.world_map_terrain_records = world_map_terrain_records;
        self.world_map_terrain_color_records = world_map_terrain_color_records;
        self.world_map_terrain_keys = world_map_terrain_keys;
        self.world_map_terrain_color_keys = world_map_terrain_color_keys;
        self.world_map_terrain_far = world_map_terrain_far;
        self.world_map_terrain_lifts = world_map_terrain_lifts;
        self.world_map_terrain_color_lifts = world_map_terrain_color_lifts;
        self.world_map_terrain_color_far = world_map_terrain_color_far;
        self.world_map_terrain_cells = world_map_terrain_cells;
        self.world_map_terrain_color_cells = world_map_terrain_color_cells;
        self.world_map_deco_start = (deco_start, color_deco_start);
        // After the world map's stamps land: their lit rows shade too.
        self.rebuild_field_lit_meshes();
        self.ground_heightfield = world_map_hf;
        self.ground_src = ground_src;
        self.ground_crop = None;
        self.world_map_slot4_lines = world_map_slot4_lines;
        // World-map ocean: recover the 13-frame CLUT animation for the kingdom
        // (the ocean texture + base CLUT are already uploaded by the slot-0 TIM
        // pass). `None` off the world map, so the per-tick advance self-gates.
        self.ocean_anim = self.resolve_ocean_anim();
        // The top-view debug camera's framing box. World-space, through the
        // shared `field_env::env_draws_world_aabb` kernel the browser play
        // page calls: the placement transform is what turns an env-pack mesh's
        // origin-centred extent into the box that actually contains the map.
        if let Some(b) = self.scene_world_aabb(res) {
            self.scene_aabb = b;
        }
    }
}
