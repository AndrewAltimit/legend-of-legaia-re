//! The field environment half of the scene draw lists: the static
//! environment, the terrain tiles and the placed objects.

use super::*;
use crate::window::field_render::FieldDrawLifts;
use legaia_engine_render::{DRAW_ORDER_CELL, DRAW_ORDER_CUE_RAISED, DRAW_ORDER_NEAR_BUCKETS};
use legaia_engine_scene::field_view_window::CellKey;

impl<'m> DrawCtx<'_, 'm> {
    /// The field's environment layers (ground, terrain tiles, placements,
    /// posed props, their colour halves), the player's colour half, the
    /// placed NPCs and the tile-board actors.
    pub(super) fn push_field_env(&self, out: &mut DrawLists<'m>, cues: &FrameCues) {
        let r = self.r;
        // Debug layer filter (`LEGAIA_DIAG_LAYERS=hf,tiles,
        // ctiles,place,cplace,npc`): when set, only the
        // named field layers draw - the render-side sibling
        // of `LEGAIA_DIAG_PLACE` for bisecting which layer
        // a visual defect lives in.
        let layer_filter = std::env::var("LEGAIA_DIAG_LAYERS").ok();
        let layer_on = |name: &str| {
            layer_filter
                .as_deref()
                .is_none_or(|f| f.split(',').any(|s| s == name))
        };
        use super::super::redraw_gpu_cost::note_layer;
        note_layer("start", out.draws.len(), out.color_draws.len());
        self.push_field_terrain(out, &layer_on);
        note_layer("terrain", out.draws.len(), out.color_draws.len());
        // The frame's link order (`camera_frame::prim_link_entries`): the
        // placed objects and the NPCs are the actor lists' and link ahead of
        // the decoration sweep's cells (`push_field_terrain` marks those and
        // the ground); the lead, pushed with the actors, links first.
        let actors_from = (out.draws.len(), out.color_draws.len());
        let marks_from = (out.link_rank_marks.len(), out.color_link_rank_marks.len());
        self.push_field_placements(out, cues, &layer_on);
        note_layer("placements", out.draws.len(), out.color_draws.len());
        // Occlusion-fade draw watermark: every draw pushed so
        // far is scene ENVIRONMENT (terrain, placements, posed
        // props, their colour halves) - fadeable. Everything
        // after this point is an ACTOR (the player's two
        // halves, NPCs, tile actors, spawned meshes), which the
        // fade must never dissolve - the depth margin only has
        // to guard geometry AT the focus depth now, so
        // occluders hugging the character still open up.
        r.set_occlusion_env_draws(out.draws.len(), out.color_draws.len());
        // ...and of the environment, only the draws that stand between the
        // eye and the player (`field_occlusion::FadeDraws`, marked as the
        // layers pushed them) may dissolve: a wall beside or behind the
        // character stays solid however near the lens it is. The browser
        // page stages the same set (`field_occlusion_fade_draws`).
        if !self.app.occl_fade.borrow().draws().is_empty() {
            use legaia_engine_render::occlusion_fade as of;
            use legaia_engine_scene::field_occlusion::FadeHole;
            let mask = |n: usize, marks: &[(usize, FadeHole)]| {
                let mut m = vec![of::OCCL_WORD_ENV_SOLID; n];
                for &(i, hole) in marks {
                    if let Some(w) = m.get_mut(i) {
                        *w = match hole {
                            FadeHole::Wide => of::OCCL_WORD_ENV_FADE,
                            FadeHole::Body => of::OCCL_WORD_ENV_FADE_BODY,
                        };
                    }
                }
                m
            };
            r.set_occlusion_fade_draws(Some((
                mask(out.draws.len(), &out.occl_fade_marks),
                mask(out.color_draws.len(), &out.color_occl_fade_marks),
            )));
        }
        // The placed objects link with the actor lists; the NPCs and the lead's colour half mark their own draws
        // (`push_field_npcs`), and a draw that pass leaves unmarked links
        // with the effect nodes.
        // A bound object stands behind the placements the spawn loop linked
        // and ahead of the relinked ones, and a window-owned one, which
        // `push_field_placements` marked itself, behind them all
        // (`FieldListPlace`); a later mark of a draw is the one that counts.
        let object = legaia_engine_field::camera_frame::field_object_link_rank(false, (0, 0));
        // The window's marks are in already, so the objects' go in behind and
        // are turned ahead of them in place: no list is built a frame.
        let window = (
            out.link_rank_marks.len() - marks_from.0,
            out.color_link_rank_marks.len() - marks_from.1,
        );
        out.link_rank_marks
            .extend((actors_from.0..out.draws.len()).map(|i| (i, object)));
        out.link_rank_marks[marks_from.0..].rotate_left(window.0);
        out.color_link_rank_marks
            .extend((actors_from.1..out.color_draws.len()).map(|i| (i, object)));
        out.color_link_rank_marks[marks_from.1..].rotate_left(window.1);
        self.push_field_npcs(out, cues, &layer_on);
        note_layer("npcs", out.draws.len(), out.color_draws.len());
    }

    /// Whether this frame draws the feet of its dome skies.
    fn sky_feet_due(&self) -> bool {
        !self.in_world_map
            && legaia_render_kernels::sky_fill::sky_feet_due(
                self.app.session.camera.blended_distance_scale(),
                self.app.session.host.world.frame_clear_rgb(),
            )
    }

    /// The foot of the dome sky `mesh_idx` drawn at `model`, if it is one
    /// (`legaia_render_kernels::sky_fill::sky_feet`).
    fn push_sky_foot(
        &self,
        draws: &mut Vec<SceneDraw<'m>>,
        nclip_marks: &mut Vec<(usize, u32)>,
        mesh_idx: usize,
        model: &Mat4,
    ) {
        let (Some(shell), Some(mesh)) = (
            self.app.field_sky_shells.get(&mesh_idx),
            self.store.meshes.get(mesh_idx),
        ) else {
            return;
        };
        let nclip = legaia_engine_field::camera_frame::nclip_cull_mode(
            self.cutscene_cam.is_some(),
            self.app.session.frame_draw_mode(),
        );
        for copy in legaia_render_kernels::sky_fill::sky_feet(&[(shell, *model)], &self.cam, nclip)
        {
            nclip_marks.push((draws.len(), copy.nclip));
            draws.push(SceneDraw {
                mesh,
                mvp: legaia_engine_render::pin_to_far_bucket_layer(
                    self.cam * copy.model,
                    copy.layer,
                ),
                cue: None,
            });
        }
    }

    /// The field ground (or its visible-tile crop) and the terrain tiles,
    /// textured and untextured, with camera-facing decoration cells.
    pub(super) fn push_field_terrain(
        &self,
        out: &mut DrawLists<'m>,
        layer_on: &dyn Fn(&str) -> bool,
    ) {
        let app = self.app;
        let store = &self.store;
        let cam = self.cam;
        let cutscene_cam = self.cutscene_cam;
        let view_cells = self.view_cells;
        let in_world_map = self.in_world_map;
        let DrawLists {
            draws,
            color_draws,
            order_marks,
            color_order_marks,
            occl_fade_marks,
            color_occl_fade_marks,
            link_rank_marks,
            color_link_rank_marks,
            nclip_marks,
            ..
        } = out;
        let fade = app.occl_fade.borrow();
        let fade = fade.draws();
        // A frame drawn by entry takes no coplanar depth lift
        // (`FieldDrawLifts::depth_draw`).
        let linked = self.r.link_entries_active();
        let feet = !linked && self.sky_feet_due();
        use legaia_engine_field::camera_frame::{OverworldLinkClass as Link, overworld_link_rank};
        use legaia_engine_scene::field_occlusion::OCCLUDER_LIST_TERRAIN;
        // Bulk ground FIRST: the `.MAP` floor-grid
        // heightfield (the `0x1000` ground layer - most
        // town floor cells have NO pack mesh, so without
        // this surface they render as holes).
        //
        // NO model flip: the heightfield bakes its corner
        // elevation as `-lut[nib]` - the same retail
        // Y-down world height the placements/actors put in
        // their translations - and the field camera's
        // FIELD_WORLD_FLIP provides the single net Y
        // negation, so elevated tiers (e.g. the tier -192
        // cliff-top town core) render ABOVE sea-level
        // tier-0 cells, matching retail.
        // Under the visible-tile crop the cropped copy draws
        // instead (`sync_ground_crop`).
        // (`sync_ground_crop` keeps it `None` while no crop applies.)
        let ground = match store.ground_crop {
            Some((_, m)) => m.as_ref(),
            None => store.ground_heightfield.as_ref(),
        };
        if layer_on("hf")
            && let Some(hf_mesh) = ground
        {
            // Retail's ground pass has no facing test (`field_ground::GROUND_NCLIP`).
            nclip_marks.push((draws.len(), legaia_engine_scene::field_ground::GROUND_NCLIP));
            // The ground emitter runs last in the decoration sweep.
            link_rank_marks.push((draws.len(), overworld_link_rank(Link::Ground, (0, 0))));
            draws.push(SceneDraw {
                mesh: hf_mesh,
                mvp: cam,
                cue: None,
            });
        }
        // A camera-facing terrain / decoration cell (record
        // flags `+0x12 & 0x380` - `rugi`'s candle glows, the
        // `vell` forest trees) is rebuilt against this frame's
        // camera: retail's decoration pass `FUN_801F7088` drops
        // the flagged axes from the camera rotation before the
        // cell's own. Shared kernel
        // `gte::decoration_cell_basis`; the browser play page
        // takes the same basis through `field_terrain_facing`.
        let facing_cam = app.part_camera_pose(in_world_map, cutscene_cam);
        let facing_model =
            |model: &Mat4, f: Option<&Option<super::super::field_render::CameraFacing>>| -> Mat4 {
                let Some(Some((skip, rot))) = f else {
                    return *model;
                };
                let Some(k) =
                    legaia_render_kernels::gte::decoration_cell_basis(*skip, facing_cam.as_ref())
                else {
                    return *model;
                };
                let basis = Mat4::from_mat3(glam::Mat3::from_cols_array_2d(&k).transpose());
                Mat4::from_translation(model.w_axis.truncate()) * basis * *rot
            };
        // Then the terrain / decor tile layer (drawn under
        // the buildings): the `CELL_VISIBLE` field-map tiles
        // (stone plaza, paths, riverbank).
        if layer_on("tiles") {
            for (di, (mesh_idx, model)) in app.field_terrain_draws.iter().enumerate() {
                if !legaia_engine_scene::field_view_window::terrain_draw_visible(
                    view_cells.as_ref(),
                    app.field_terrain_cell_keys
                        .get(di)
                        .copied()
                        .unwrap_or_default(),
                ) {
                    continue;
                }
                // A lit mesh draws its copy shaded at this
                // draw's rotation (`field_lit_mesh`).
                let mesh = store.field_morph_live.get(mesh_idx).or_else(|| {
                    store
                        .field_lit
                        .terrain
                        .get(di)
                        .copied()
                        .flatten()
                        .and_then(|v| store.field_lit.meshes.get(v))
                        .or_else(|| store.meshes.get(*mesh_idx))
                });
                if let Some(mesh) = mesh {
                    order_marks.push((
                        draws.len(),
                        record_order(app.field_terrain_cell_keys.get(di)) + DRAW_ORDER_CELL,
                    ));
                    let (model, cam) = FieldDrawLifts::depth_draw(
                        &app.field_draw_lifts.terrain,
                        di,
                        facing_model(model, app.field_terrain_facing.get(di)),
                        cam,
                        linked,
                    );
                    if let Some(hole) = app
                        .field_terrain_cell_keys
                        .get(di)
                        .and_then(|k| fade.hole(OCCLUDER_LIST_TERRAIN, k.cell))
                    {
                        occl_fade_marks.push((draws.len(), hole));
                    }
                    link_rank_marks.push((
                        draws.len(),
                        overworld_link_rank(
                            Link::Decoration,
                            app.field_terrain_cell_keys
                                .get(di)
                                .map_or((0, 0), |k| k.cell),
                        ),
                    ));
                    draws.push(SceneDraw {
                        mesh,
                        mvp: cam * model,
                        cue: None,
                    });
                    if feet {
                        self.push_sky_foot(draws, nclip_marks, *mesh_idx, &model);
                    }
                }
            }
            // Open ground runs on past the sheet the map ends it with, behind
            // everything else on a wide clean frame (`ground_sheet`).
            if !linked && app.view_widen() > 1.0 {
                let g = &app.session.camera.globals.0;
                let focus = [-g[6] as f32, -g[8] as f32];
                for copy in app.field_ground_sheets.copies(focus, &cam) {
                    let (mesh_idx, model) = &app.field_terrain_draws[copy.draw];
                    if let Some(mesh) = store.meshes.get(*mesh_idx) {
                        if copy.reflected() {
                            let nclip = legaia_render_kernels::sky_fill::reflected_nclip(
                                legaia_engine_field::camera_frame::nclip_cull_mode(
                                    cutscene_cam.is_some(),
                                    app.session.frame_draw_mode(),
                                ),
                            );
                            nclip_marks.push((draws.len(), nclip));
                        }
                        draws.push(SceneDraw {
                            mesh,
                            mvp: legaia_engine_render::pin_to_far_bucket_layer(
                                cam * copy.turn() * *model,
                                0,
                            ),
                            cue: None,
                        });
                    }
                }
            }
        }
        // Untextured ground tiles (vertex-colour meshes the
        // textured bridge has no entry for) - without these
        // the floor shows holes where a tile's mesh carries
        // no textured prims.
        if layer_on("ctiles") {
            for (di, (mesh_idx, model)) in app.field_terrain_color_draws.iter().enumerate() {
                if !legaia_engine_scene::field_view_window::terrain_draw_visible(
                    view_cells.as_ref(),
                    app.field_terrain_color_cell_keys
                        .get(di)
                        .copied()
                        .unwrap_or_default(),
                ) {
                    continue;
                }
                let mesh = (store.field_morph_color_live.get(mesh_idx))
                    .or_else(|| store.color_meshes.get(*mesh_idx));
                if let Some(mesh) = mesh {
                    color_order_marks.push((
                        color_draws.len(),
                        record_order(app.field_terrain_color_cell_keys.get(di)) + DRAW_ORDER_CELL,
                    ));
                    let (model, cam) = FieldDrawLifts::depth_draw(
                        &app.field_draw_lifts.terrain_color,
                        di,
                        facing_model(model, app.field_terrain_color_facing.get(di)),
                        cam,
                        linked,
                    );
                    if let Some(hole) = app
                        .field_terrain_color_cell_keys
                        .get(di)
                        .and_then(|k| fade.hole(OCCLUDER_LIST_TERRAIN, k.cell))
                    {
                        color_occl_fade_marks.push((color_draws.len(), hole));
                    }
                    color_link_rank_marks.push((
                        color_draws.len(),
                        overworld_link_rank(
                            Link::Decoration,
                            app.field_terrain_color_cell_keys
                                .get(di)
                                .map_or((0, 0), |k| k.cell),
                        ) + 1,
                    ));
                    color_draws.push(ColorSceneDraw {
                        mesh,
                        mvp: cam * model,
                        cue: None,
                    });
                }
            }
        }
    }

    /// The placed static objects and posed props, textured and untextured,
    /// at their live transforms, parked / culled / tinted / clipped.
    pub(super) fn push_field_placements(
        &self,
        out: &mut DrawLists<'m>,
        cues: &FrameCues,
        layer_on: &dyn Fn(&str) -> bool,
    ) {
        let app = self.app;
        let store = &self.store;
        let cam = self.cam;
        let view_cells = self.view_cells;
        let effect_clip = |key: legaia_engine_field::object_tint::ActorTintKey, model: &Mat4| {
            cues.effect_clip(key, model)
        };
        // A frame drawn by entry takes no coplanar depth lift
        // (`FieldDrawLifts::depth_draw`).
        let linked = self.r.link_entries_active();
        let posed_prop_baked_v = &store.posed.posed_prop_baked_v;
        let posed_prop_baked_c = &store.posed.posed_prop_baked_c;
        let posed_prop_live_v = &store.posed.posed_prop_live_v;
        let posed_prop_live_c = &store.posed.posed_prop_live_c;
        let DrawLists {
            draws,
            color_draws,
            clip_marks,
            color_clip_marks,
            order_marks,
            color_order_marks,
            occl_fade_marks,
            color_occl_fade_marks,
            link_rank_marks,
            color_link_rank_marks,
            nclip_marks,
            color_nclip_marks,
            ..
        } = out;
        // An object's two halves link as one walk, object by object; the
        // window sweep's objects are on a list of their own.
        let object_rank = legaia_engine_field::camera_frame::field_object_link_rank;
        // A wide view continues the sky past its end (`sky_fill`). A PSX-mode
        // frame drawn by entry keeps the authored sky alone.
        let widened = !linked && !self.in_world_map && app.view_widen() > 1.0;
        let feet = !linked && self.sky_feet_due();
        let frame_nclip = legaia_engine_field::camera_frame::nclip_cull_mode(
            self.cutscene_cam.is_some(),
            app.session.frame_draw_mode(),
        );
        // The draws the occlusion fade may dissolve (`push_field_env`): a
        // placed draw by its object-grid cell, a posed prop by its object.
        let fade = app.occl_fade.borrow();
        let fade = fade.draws();
        use legaia_engine_scene::field_occlusion::OCCLUDER_LIST_PLACEMENTS;
        let cell_hole = |key: Option<&legaia_engine_scene::field_view_window::CellKey>| {
            key.and_then(|k| fade.hole(OCCLUDER_LIST_PLACEMENTS, k.cell))
        };
        let object_hole = |record: Option<usize>| record.and_then(|r| fade.object_hole(r));
        // Static environment geometry: draw each placed
        // building / terrain mesh at its world transform
        // (resolved at scene load in
        // `resolve_field_placement_draws`).
        // Retail's placed-object near reject
        // (`field_env::placed_origin_near_culled`): an object
        // whose origin sits within 160 retail view units of the
        // eye (the field's `6x` world scale: about 27 port units),
        // or behind it, is not drawn. Judged from retail's vantage
        // only (`field_view_window::retail_vantage`): under a
        // swung / tilted / zoomed follow camera, a wider distance
        // preset or the `F3` debug orbit, a ground slab's origin
        // can sit behind the lens while the slab is in shot.
        // A placed object a script has moved (`A3` seat, `4C 42`
        // lift under the actor's `0x20000000` height law) draws at
        // its actor's live position: retail's case-5 draw reads
        // the actor, not the `.MAP` record. The shared kernel is
        // `World::object_draw_displacements`; the browser play
        // page takes the composed model (`field_placement_live_models`).
        let object_moves = app.session.host.world.object_draw_displacements();
        // ... and at its actor's live angles: a script that turns
        // the object (op `0x38`, `4C 48`) turns the drawn mesh
        // about its origin (`World::object_draw_turn_matrices`,
        // folded into the same `field_placement_live_models` on the page).
        let object_turns = app.object_turns();
        // A placed object standing at the hide box does not draw
        // that frame, and draws again the frame a script seats it:
        // retail's case-5 draw reads the actor (`rugi`'s entry
        // script runs `A3 06 7F 7F` on the stone block the opened
        // wall leaves behind; `son`'s sky opens parked and a
        // cutscene seats it with `CC 05 51`). Shared
        // kernel `World::hidden_object_records`; the browser play
        // page reads it through `field_placement_parked`.
        let object_parked = app.session.host.world.hidden_object_records();
        let parked = |record: Option<usize>| record.is_some_and(|r| object_parked.contains(&r));
        // An object's ordering-table link: ten buckets nearer on its bound
        // actor's flag, at the farthest corner on its record's.
        let near_buckets = app.session.host.world.near_bucket_object_records();
        let object_order = |record: Option<usize>| -> u8 {
            u8::from(record.is_some_and(|r| near_buckets.contains(&r))) * DRAW_ORDER_NEAR_BUCKETS
        };
        // ... and its record's word, less the flags a script's colour write
        // cleared.
        let cleared = app.session.host.world.object_colour_word_cleared();
        let placed_order = |record: Option<usize>, key: Option<&CellKey>| -> u8 {
            let word = record_order(key);
            let keep = if record.is_some_and(|r| cleared.contains(&r)) {
                !DRAW_ORDER_CUE_RAISED
            } else {
                !0
            };
            object_order(record) + (word & keep)
        };
        // Turn, then move: the shared `field_env::live_placed_model` the
        // overworld's landmarks go through too.
        let object_moved = |model: &Mat4, record: Option<usize>| -> Mat4 {
            Mat4::from_cols_array(&legaia_engine_scene::field_env::live_placed_model(
                &model.to_cols_array(),
                record,
                &object_turns,
                &object_moves,
            ))
        };
        // A placed object whose actor carries a draw tint
        // (op `4C 81`: `+0x74` colour, `+0x78` blend - chitei2's
        // hologram panels go black once the generator is down)
        // draws with that pair as a constant per-draw cue, the
        // far colour / `IR0` retail's case-5 draw stages. Shared
        // table `World::object_draw_tints`; the browser play page
        // reads the same one (`field_placement_tints`).
        let object_tints = app.session.host.world.object_draw_tints();
        // A motion stream's model swap (op `0x0E`), per placed draw: the
        // shared first-placement-of-the-record rule (`placed_model_swaps`).
        let object_swaps = legaia_engine_scene::field_env::placed_model_swaps(
            &app.field_placement_records,
            app.session.host.world.object_live_models(),
        );
        let object_color_swaps = legaia_engine_scene::field_env::placed_model_swaps(
            &app.field_placement_color_records,
            app.session.host.world.object_live_models(),
        );
        // An object whose record turns it to the camera (`+0x12 & 0x380`,
        // the actor's `+0x52`): its linear part is rebuilt against this
        // frame's camera. The browser page takes the same kernel through
        // `field_placement_facing`.
        let facing_cam = app.part_camera_pose(self.in_world_map, self.cutscene_cam);
        let object_facing = |model: Mat4, key: Option<&CellKey>| -> Mat4 {
            key.and_then(|k| {
                legaia_render_kernels::gte::placed_object_facing_model(
                    k.view_skip,
                    &model.to_cols_array(),
                    facing_cam.as_ref(),
                )
            })
            .map_or(model, |m| Mat4::from_cols_array(&m))
        };
        let object_cue = |record: Option<usize>| {
            let &(colour, blend) = object_tints.get(&record?)?;
            tint_draw_cue((colour, blend))
        };
        let retail_vantage = app.retail_vantage();
        // A record whose `+0x12` carries `0x20` is exempt
        // (`EnvDraw::near_reject_exempt`, actor `+0x52 & 0x20`): the
        // posed-prop lists carry no key and stay subject to it.
        let place_near_culled_key =
            |mvp: &Mat4, key: Option<&legaia_engine_scene::field_view_window::CellKey>| {
                retail_vantage
                    && !key.is_some_and(|k| k.near_reject_exempt)
                    && legaia_engine_scene::field_env::placed_origin_near_culled(mvp.w_axis.w)
            };
        let place_near_culled = |mvp: &Mat4| place_near_culled_key(mvp, None);
        if layer_on("place") {
            // Diag bisect: `LEGAIA_DIAG_PLACE_RANGE=a..b` draws only
            // placement-draw slots [a, b).
            let place_range = std::env::var("LEGAIA_DIAG_PLACE_RANGE").ok().and_then(|s| {
                let (a, b) = s.split_once("..")?;
                Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?))
            });
            // The sub-area window sweep's placements are gated
            // on the world's windowed static-object list (a
            // no-op unless retail windowing is on).
            let static_window = &app.session.host.world.terrain.static_window;
            let (mut skies, mut sky_draws) = (Vec::new(), Vec::new());
            for (di, (mesh_idx, model)) in app.field_placement_draws.iter().enumerate() {
                // The draw's own actor (`field_env::placed_object_key_of`).
                let record = legaia_engine_scene::field_env::placed_object_key_of(
                    app.field_placement_records.get(di).copied().flatten(),
                    app.field_placement_cell_keys
                        .get(di)
                        .map_or((0, 0), |k| k.cell),
                );
                if parked(record) {
                    continue;
                }
                let model = &object_facing(
                    object_moved(model, record),
                    app.field_placement_cell_keys.get(di),
                );
                if let Some((a, b)) = place_range
                    && !(a..b).contains(&di)
                {
                    continue;
                }
                if !legaia_engine_world_views::scene_staging::placed_draw_live(
                    app.field_placement_window_keys
                        .get(di)
                        .and_then(Option::as_ref),
                    static_window,
                ) || !legaia_engine_world_views::field_view_window::placed_actor_reaching_visible(
                    &app.session.host.world,
                    view_cells.as_ref(),
                    model.w_axis.x as i32,
                    model.w_axis.z as i32,
                    app.field_placement_cell_keys
                        .get(di)
                        .map_or(0, |k| k.cull_radius),
                    app.field_placement_cell_keys
                        .get(di)
                        .map_or(Default::default(), |k| k.reach),
                ) {
                    continue;
                }
                // A motion stream's model swap (op `0x0E`) draws
                // the record's object with the swapped-in mesh, morph and
                // all: the lanes ride the drawn model
                // (`World::object_morph_draw_slots`) - `vell`'s Bridge
                // Grass grows as the swapped-in bridge.
                let swapped_idx = match object_swaps.get(di).copied().flatten() {
                    Some(id) => match app.field_pack_meshes.get(id).copied().flatten() {
                        Some(m) => Some(m),
                        // The new model has no textured half.
                        None => continue,
                    },
                    None => None,
                };
                // A placed object whose own morph lanes part from the
                // slot's shared morph draws its own staged mesh
                // (`World::object_morph_splits`): retail stages each actor's
                // lanes onto its own draw (`FUN_8001ADA4` -> `FUN_8001C604`),
                // into the model the actor draws now, a swapped-in one
                // included.
                let own_morph = if store.field_morph_obj.is_empty() {
                    None
                } else {
                    // The draw's bind record keys the morph owner.
                    let rec = app.field_placement_records.get(di).copied().flatten();
                    let drawn = swapped_idx.unwrap_or(*mesh_idx);
                    rec.and_then(|r| u16::try_from(r).ok()).and_then(|rec| {
                        let sig = store.field_morph_obj.get(&(rec, drawn))?;
                        store.field_morph_sig.get(&(drawn, *sig))
                    })
                };
                let swapped = swapped_idx.and_then(|m| {
                    store
                        .field_morph_live
                        .get(&m)
                        .or_else(|| store.meshes.get(m))
                });
                // An object the op-`43 07` deformation is breaking up draws
                // its shards, both sides (`PosedFrame::object_shattered`).
                let shards = record.and_then(|k| store.posed.object_shattered.get(&k));
                if shards.is_some_and(|s| s.0.is_none()) {
                    continue;
                }
                let mesh = shards
                    .and_then(|s| s.0.as_ref())
                    .or(own_morph)
                    .or(swapped)
                    .or_else(|| store.field_morph_live.get(mesh_idx))
                    .or_else(|| {
                        store
                            .field_lit
                            .placement
                            .get(di)
                            .copied()
                            .flatten()
                            .and_then(|v| store.field_lit.meshes.get(v))
                            .or_else(|| store.meshes.get(*mesh_idx))
                    });
                let mvp = cam * *model;
                if place_near_culled_key(&mvp, app.field_placement_cell_keys.get(di)) {
                    continue;
                }
                let mvp = {
                    let (m, c) = FieldDrawLifts::depth_draw(
                        &app.field_draw_lifts.placement,
                        di,
                        *model,
                        cam,
                        linked,
                    );
                    c * m
                };
                if let Some(mesh) = mesh {
                    if shards.is_some() {
                        nclip_marks
                            .push((draws.len(), legaia_render_kernels::shatter::SHATTER_NCLIP));
                    }
                    if let Some(c) = object_key(record).and_then(|k| effect_clip(k, model)) {
                        clip_marks.push((draws.len(), c));
                    }
                    order_marks.push((
                        draws.len(),
                        placed_order(record, app.field_placement_cell_keys.get(di)),
                    ));
                    if let Some(hole) = cell_hole(app.field_placement_cell_keys.get(di)) {
                        occl_fade_marks.push((draws.len(), hole));
                    }
                    link_rank_marks.push((
                        draws.len(),
                        object_rank(
                            matches!(app.field_placement_window_keys.get(di), Some(Some(_))),
                            app.field_placement_cell_keys
                                .get(di)
                                .map_or((0, 0), |k| k.cell),
                        ),
                    ));
                    draws.push(SceneDraw {
                        mesh,
                        mvp,
                        cue: object_cue(record),
                    });
                    if feet {
                        self.push_sky_foot(draws, nclip_marks, *mesh_idx, model);
                    }
                    if widened && let Some(shell) = app.field_sky_shells.get(mesh_idx) {
                        skies.push((shell, *model));
                        sky_draws.push((mesh, object_cue(record)));
                    }
                }
            }
            for copy in legaia_render_kernels::sky_fill::sky_backing(&skies, &cam, frame_nclip) {
                let (mesh, cue) = sky_draws[copy.sky];
                nclip_marks.push((draws.len(), copy.nclip));
                draws.push(SceneDraw {
                    mesh,
                    mvp: legaia_engine_render::pin_to_far_bucket_layer(
                        cam * copy.model,
                        copy.layer,
                    ),
                    cue,
                });
            }
            // The water the open ground ends at runs on too, blended behind the
            // frame (`GroundSheets::water_copies`). A copy is in shot on its own
            // account, so the culls of the draw it repeats do not decide it.
            if widened {
                let g = &app.session.camera.globals.0;
                let focus = [-g[6] as f32, -g[8] as f32];
                for copy in app.field_ground_sheets.water_copies(focus, &cam) {
                    let di = copy.draw;
                    let (mesh_idx, model) = &app.field_placement_draws[di];
                    let record = legaia_engine_scene::field_env::placed_object_key_of(
                        app.field_placement_records.get(di).copied().flatten(),
                        app.field_placement_cell_keys
                            .get(di)
                            .map_or((0, 0), |k| k.cell),
                    );
                    let live = legaia_engine_world_views::scene_staging::placed_draw_live(
                        app.field_placement_window_keys
                            .get(di)
                            .and_then(Option::as_ref),
                        static_window,
                    );
                    let mesh = (store.field_morph_live.get(mesh_idx))
                        .or_else(|| store.meshes.get(*mesh_idx));
                    let Some(mesh) = mesh.filter(|_| live && !parked(record)) else {
                        continue;
                    };
                    if copy.reflected() {
                        nclip_marks.push((
                            draws.len(),
                            legaia_render_kernels::sky_fill::reflected_nclip(frame_nclip),
                        ));
                    }
                    draws.push(SceneDraw {
                        mesh,
                        mvp: legaia_engine_render::pin_to_far_bucket_layer(
                            cam * copy.turn() * object_moved(model, record),
                            0,
                        ),
                        cue: object_cue(record),
                    });
                }
            }
            // Posed props (house doors, cupboards, the windmill):
            // the ones resting on frame 0 replay their baked rest
            // mesh; the ones whose clip is running were re-posed
            // above, so the door draws mid-swing.
            for p in posed_prop_baked_v {
                let (model, record, key) = (&p.model, &p.record, &p.key);
                let mesh_idx = &p.mesh;
                if parked(*record) {
                    continue;
                }
                let mvp = cam * *model;
                if place_near_culled(&mvp) {
                    continue;
                }
                // A lit prop's shaded copy (`LIT_VARIANT_TAG`).
                // Field-level borrows, not a `&app` helper.
                let tag = super::super::field_render::LIT_VARIANT_TAG;
                let baked = if *mesh_idx & tag != 0 {
                    store.field_lit.meshes.get(*mesh_idx & !tag)
                } else {
                    store.meshes.get(*mesh_idx)
                };
                if let Some(mesh) = baked {
                    if let Some(c) =
                        object_key(*record).and_then(|k| effect_clip(k, &p.mesh_model()))
                    {
                        clip_marks.push((draws.len(), c));
                    }
                    order_marks.push((draws.len(), placed_order(*record, Some(key))));
                    link_rank_marks.push((draws.len(), object_rank(false, key.cell)));
                    if let Some(hole) = object_hole(*record) {
                        occl_fade_marks.push((draws.len(), hole));
                    }
                    draws.push(SceneDraw {
                        mesh,
                        mvp: p.draw_mvp(cam, linked),
                        cue: object_cue(*record),
                    });
                }
            }
            for p in posed_prop_live_v {
                let (model, record, key) = (&p.model, &p.record, &p.key);
                let mesh = &p.mesh;
                if parked(*record) {
                    continue;
                }
                let mvp = cam * *model;
                if place_near_culled(&mvp) {
                    continue;
                }
                if let Some(c) = object_key(*record).and_then(|k| effect_clip(k, &p.mesh_model())) {
                    clip_marks.push((draws.len(), c));
                }
                order_marks.push((draws.len(), placed_order(*record, Some(key))));
                link_rank_marks.push((draws.len(), object_rank(false, key.cell)));
                if let Some(hole) = object_hole(*record) {
                    occl_fade_marks.push((draws.len(), hole));
                }
                draws.push(SceneDraw {
                    mesh,
                    mvp: p.draw_mvp(cam, linked),
                    cue: object_cue(*record),
                });
            }
        }
        // Untextured props (the F*/G* meshes the VRAM path
        // drops) on the colour pipeline, same transforms.
        if layer_on("cplace") {
            let static_window = &app.session.host.world.terrain.static_window;
            for (di, (mesh_idx, model)) in app.field_placement_color_draws.iter().enumerate() {
                let record = legaia_engine_scene::field_env::placed_object_key_of(
                    app.field_placement_color_records.get(di).copied().flatten(),
                    app.field_placement_color_cell_keys
                        .get(di)
                        .map_or((0, 0), |k| k.cell),
                );
                if parked(record) {
                    continue;
                }
                let model = &object_facing(
                    object_moved(model, record),
                    app.field_placement_color_cell_keys.get(di),
                );
                if !legaia_engine_world_views::scene_staging::placed_draw_live(
                    app.field_placement_color_window_keys
                        .get(di)
                        .and_then(Option::as_ref),
                    static_window,
                ) || !legaia_engine_world_views::field_view_window::placed_actor_reaching_visible(
                    &app.session.host.world,
                    view_cells.as_ref(),
                    model.w_axis.x as i32,
                    model.w_axis.z as i32,
                    app.field_placement_color_cell_keys
                        .get(di)
                        .map_or(0, |k| k.cull_radius),
                    app.field_placement_color_cell_keys
                        .get(di)
                        .map_or(Default::default(), |k| k.reach),
                ) {
                    continue;
                }
                let mvp = cam * *model;
                if place_near_culled_key(&mvp, app.field_placement_color_cell_keys.get(di)) {
                    continue;
                }
                let mvp = {
                    let (m, c) = FieldDrawLifts::depth_draw(
                        &app.field_draw_lifts.placement_color,
                        di,
                        *model,
                        cam,
                        linked,
                    );
                    c * m
                };
                // A swapped-in model with no untextured half leaves none of
                // the old one's behind (`rikuroa`'s cave mouth at `(97, 57)`).
                let color_idx = match object_color_swaps.get(di).copied().flatten() {
                    Some(id) => match app.field_pack_color_meshes.get(id).copied().flatten() {
                        Some(m) => m,
                        None => continue,
                    },
                    None => *mesh_idx,
                };
                // The morph of the textured half's draw, on this half.
                let own_morph = (app.field_placement_color_records.get(di))
                    .copied()
                    .flatten()
                    .and_then(|r| u16::try_from(r).ok())
                    .and_then(|r| store.field_morph_color_obj.get(&(r, color_idx)))
                    .and_then(|sig| store.field_morph_color_sig.get(&(color_idx, *sig)));
                let shards = record.and_then(|k| store.posed.object_shattered.get(&k));
                if shards.is_some_and(|s| s.1.is_none()) {
                    continue;
                }
                let mesh = shards
                    .and_then(|s| s.1.as_ref())
                    .or(own_morph)
                    .or_else(|| store.field_morph_color_live.get(&color_idx))
                    .or_else(|| store.color_meshes.get(color_idx));
                if let Some(mesh) = mesh {
                    if shards.is_some() {
                        color_nclip_marks.push((
                            color_draws.len(),
                            legaia_render_kernels::shatter::SHATTER_NCLIP,
                        ));
                    }
                    if let Some(c) = object_key(record).and_then(|k| effect_clip(k, model)) {
                        color_clip_marks.push((color_draws.len(), c));
                    }
                    color_order_marks.push((
                        color_draws.len(),
                        placed_order(record, app.field_placement_color_cell_keys.get(di)),
                    ));
                    if let Some(hole) = cell_hole(app.field_placement_color_cell_keys.get(di)) {
                        color_occl_fade_marks.push((color_draws.len(), hole));
                    }
                    color_link_rank_marks.push((
                        color_draws.len(),
                        object_rank(
                            matches!(app.field_placement_color_window_keys.get(di), Some(Some(_))),
                            app.field_placement_color_cell_keys
                                .get(di)
                                .map_or((0, 0), |k| k.cell),
                        ) + 1,
                    ));
                    color_draws.push(ColorSceneDraw {
                        mesh,
                        mvp,
                        cue: object_cue(record),
                    });
                }
            }
            for p in posed_prop_baked_c {
                let (model, record, key) = (&p.model, &p.record, &p.key);
                let mesh_idx = &p.mesh;
                if parked(*record) {
                    continue;
                }
                let mvp = cam * *model;
                if place_near_culled(&mvp) {
                    continue;
                }
                if let Some(mesh) = store.color_meshes.get(*mesh_idx) {
                    if let Some(c) =
                        object_key(*record).and_then(|k| effect_clip(k, &p.mesh_model()))
                    {
                        color_clip_marks.push((color_draws.len(), c));
                    }
                    color_order_marks.push((color_draws.len(), placed_order(*record, Some(key))));
                    color_link_rank_marks
                        .push((color_draws.len(), object_rank(false, key.cell) + 1));
                    if let Some(hole) = object_hole(*record) {
                        color_occl_fade_marks.push((color_draws.len(), hole));
                    }
                    color_draws.push(ColorSceneDraw {
                        mesh,
                        mvp: p.draw_mvp(cam, linked),
                        cue: object_cue(*record),
                    });
                }
            }
            for p in posed_prop_live_c {
                let (model, record, key) = (&p.model, &p.record, &p.key);
                let mesh = &p.mesh;
                if parked(*record) {
                    continue;
                }
                let mvp = cam * *model;
                if place_near_culled(&mvp) {
                    continue;
                }
                if let Some(c) = object_key(*record).and_then(|k| effect_clip(k, &p.mesh_model())) {
                    color_clip_marks.push((color_draws.len(), c));
                }
                color_order_marks.push((color_draws.len(), placed_order(*record, Some(key))));
                color_link_rank_marks.push((color_draws.len(), object_rank(false, key.cell) + 1));
                if let Some(hole) = object_hole(*record) {
                    color_occl_fade_marks.push((color_draws.len(), hole));
                }
                color_draws.push(ColorSceneDraw {
                    mesh,
                    mvp: p.draw_mvp(cam, linked),
                    cue: object_cue(*record),
                });
            }
        }
    }
}

impl PlayWindowApp {
    /// This frame's turned placed objects
    /// (`World::object_draw_turn_matrices`), read afresh at each call.
    pub(in crate::window) fn object_turns(
        &self,
    ) -> std::cell::Ref<'_, std::collections::HashMap<usize, [f32; 16]>> {
        self.session
            .host
            .world
            .object_draw_turn_matrices_into(&mut self.object_turns.borrow_mut());
        self.object_turns.borrow()
    }
}
