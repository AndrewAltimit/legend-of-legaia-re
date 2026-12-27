//! The world-map half of the scene draw lists: the overworld terrain, ocean,
//! entrances and the map-mode actors.

use super::*;
use legaia_engine_render::{
    DRAW_ORDER_CELL, DRAW_ORDER_CUE_RAISED, DRAW_ORDER_FAR_CORNER, DRAW_ORDER_NEAR_BUCKETS,
};

impl<'m> DrawCtx<'_, 'm> {
    /// The world map: the ground heightfield, the placed landmarks (live
    /// transforms, model swaps, tints, decoration cues) and the party leader.
    pub(super) fn push_world_map(&self, out: &mut DrawLists<'m>, cues: &FrameCues) {
        let app = self.app;
        let store = &self.store;
        let cam = self.cam;
        let cutscene_cam = self.cutscene_cam;
        let player_tint_cue = cues.player_tint_cue;
        let effect_clip = |key: legaia_engine_field::object_tint::ActorTintKey, model: &Mat4| {
            cues.effect_clip(key, model)
        };
        let posed_overrides = &store.posed.posed_overrides;
        let player_color_posed = &store.posed.player_color_posed;
        let DrawLists {
            draws,
            color_draws,
            clip_marks,
            color_clip_marks,
            order_marks,
            color_order_marks,
            link_rank_marks,
            color_link_rank_marks,
            ..
        } = out;
        // Each draw's place in retail's link order (`camera_frame::
        // OverworldLinkClass`): the lead, the landmarks, the decorations in
        // the sweep's order, the ground last.
        use legaia_engine_field::camera_frame::{OverworldLinkClass as Link, overworld_link_rank};
        // A landmark's two halves link as one walk, object by object.
        let landmark_rank = |key: Option<&legaia_engine_scene::field_view_window::CellKey>| {
            legaia_engine_field::camera_frame::field_object_link_rank(
                false,
                key.map_or((0, 0), |k| k.cell),
            )
        };
        // Only a PSX frame links by entry (`Renderer::prim_link_order_active`),
        // so only it marks; room for every terrain draw's mark at once.
        let link_marks = self.r.psx_mode();
        if link_marks {
            link_rank_marks.reserve(app.world_map_terrain_draws.len() + 4);
            color_link_rank_marks.reserve(app.world_map_terrain_color_draws.len() + 4);
        }
        // World-map continent = two layers, both in the shared
        // player / entity-marker world frame:
        //
        // 1. The **ground** is a heightfield surface
        //    (`ground_heightfield`) built from the walk
        //    `.MAP` floor grid (`Scene::walk_heightfield`,
        //    elevation per `FUN_80019278`). It draws with a
        //    provisional uniform ground texel: per-tile
        //    texturing has no clean source - the record `+0x14`
        //    byte is terrain-type metadata, not an atlas
        //    selector (no draw path reads it; see
        //    docs/subsystems/world-map.md "Open (texturing)").
        // 2. The sparse **placed landmarks** (trees / mountains
        //    / castle) are slot-1 pack meshes positioned per
        //    occupied tile (`world_map_terrain_draws`, the
        //    `flags & 0x4` set resolved via record[+0x10]+prefix).
        //
        // The earlier per-cell pack-mesh sweep that stamped a
        // mesh on every `0x1000` cell was wrong (it flooded the
        // map with pool-5; see docs/subsystems/world-map.md).
        // No Y-flip on the heightfield: its baked `-lut`
        // corner heights are already in the same frame as the
        // landmark placements' un-flipped translation (see the
        // field-branch note below).
        //
        // The ground draws cropped to the cells the PROT 0901 emitter
        // `FUN_801F89B8` walks this frame (`sync_ground_crop` over
        // `ground_view_cells_under`): the continent ends at the window's far
        // edge, where retail's sky band shows.
        let ground = match store.ground_crop {
            Some((_, m)) => m.as_ref(),
            None => store.ground_heightfield.as_ref(),
        };
        if let Some(hf_mesh) = ground {
            if link_marks {
                link_rank_marks.push((draws.len(), overworld_link_rank(Link::Ground, (0, 0))));
            }
            draws.push(SceneDraw {
                mesh: hf_mesh,
                mvp: cam,
                cue: None,
            });
        }
        let (wm_first, wm_color_first) = (draws.len(), color_draws.len());
        // Retail's decoration sweep (`FUN_801F69D8`) hazes each
        // decoration toward `0xD0` by one `IR0` taken from its
        // origin's camera depth; the landmarks ahead of
        // `world_map_deco_start` carry no such cue.
        // `LEGAIA_DIAG_NO_DECO_CUE` drops it, for before/after frames.
        let deco_curve = if std::env::var_os("LEGAIA_DIAG_NO_DECO_CUE").is_some() {
            0.0
        } else {
            app.overworld_curve_scale(cutscene_cam)
        };
        // PSX mode reads the depth off the cell's own registers, and the
        // flagged records' raised weight.
        let gte = (self.r.psx_mode() && deco_curve > 0.0)
            .then(|| app.frame_gte_camera(app.frame_gte_saturation(true, cutscene_cam)))
            .flatten();
        let deco_cue =
            |mvp: Mat4, key: Option<&legaia_engine_scene::field_view_window::CellKey>| {
                use legaia_engine_field::overworld_ground_cue as cue;
                let exact = gte.and_then(|g| {
                    g.draw_registers(&mvp, legaia_render_kernels::gte::GtePlacement::Cell)
                });
                match exact {
                    Some((_, tr)) => cue::decoration_draw_cue_exact(
                        tr[2],
                        key.is_some_and(|k| k.colour_word_flagged()),
                    ),
                    None => cue::decoration_draw_cue(mvp.w_axis.w, deco_curve),
                }
                .map(|c| legaia_engine_render::DrawCue {
                    far: c.far,
                    near_z: -1.0,
                    far_z: 0.0,
                    max_ir0: c.ir0,
                    blend: None,
                })
            };
        let (deco_start, color_deco_start) = app.world_map_deco_start;
        // A landmark whose actor carries an op-`4C 81` draw tint
        // (map02's Jeremi walls, map03's bridge spans) draws with it,
        // as the field's placed objects do; the browser page reads the
        // same `World::object_draw_tints` (`field_placement_tints`).
        let object_tints = app.session.host.world.object_draw_tints();
        let landmark_cue = |record: Option<&Option<usize>>| {
            let &(colour, blend) = object_tints.get(&(*record?)?)?;
            tint_draw_cue((colour, blend))
        };
        let cleared = app.session.host.world.object_colour_word_cleared();
        let word_cleared = |record: Option<&Option<usize>>| {
            record
                .copied()
                .flatten()
                .is_some_and(|r| cleared.contains(&r))
        };
        // A landmark is an actor: retail's case-5 draw reads its live
        // position and mesh, so a script's `A3 <id>` seat and
        // `CC <id> 50` model swap move and re-skin it (the credits
        // walk re-skins Rim Elm, `map01` record 8). The kernels are the
        // field branch's - `World::object_draw_displacements`,
        // `World::object_live_models` on a record's first draw - and
        // the browser page takes the same two through its
        // `field_placement_live_models` / `field_placement_models`
        // exports.
        let wm_moves = app.session.host.world.object_draw_displacements();
        let wm_turns = app.object_turns();
        let wm_models = app.session.host.world.object_live_models();
        let wm_swaps = legaia_engine_scene::field_env::placed_model_swaps(
            &app.world_map_terrain_records,
            wm_models,
        );
        let wm_color_swaps = legaia_engine_scene::field_env::placed_model_swaps(
            &app.world_map_terrain_color_records,
            wm_models,
        );
        // ... and one at the off-map hide box draws nothing while it stands
        // there (`map01`'s sea dome south of Rim Elm, the river bridge until
        // the credits seat it), as on the field.
        let wm_hidden = app.session.host.world.hidden_object_records();
        let wm_parked = |keys: &[Option<usize>], i: usize| {
            keys.get(i)
                .copied()
                .flatten()
                .is_some_and(|k| wm_hidden.contains(&k))
        };
        // ... and one whose record turns it to the camera draws so, as on the
        // field (`gte::placed_object_facing_model`).
        let wm_facing_cam = app.part_camera_pose(true, None);
        let wm_live = |keys: &[Option<usize>],
                       swaps: &[Option<usize>],
                       cells: &[legaia_engine_scene::field_view_window::CellKey],
                       i: usize,
                       model: &Mat4| {
            let record = keys.get(i).copied().flatten();
            let moved = Mat4::from_cols_array(&legaia_engine_scene::field_env::live_placed_model(
                &model.to_cols_array(),
                record,
                &wm_turns,
                &wm_moves,
            ));
            let faced = cells.get(i).and_then(|k| {
                legaia_render_kernels::gte::placed_object_facing_model(
                    k.view_skip,
                    &moved.to_cols_array(),
                    wm_facing_cam.as_ref(),
                )
            });
            (
                faced.map_or(moved, |m| Mat4::from_cols_array(&m)),
                swaps.get(i).copied().flatten(),
            )
        };
        // A landmark draws ten buckets nearer over a cell its floor sample
        // marks (`World::landmark_near_buckets`), judged at its record's own
        // tile, as the browser page's `field_placement_draw_order` judges it.
        let landmark_near = |model: &Mat4| {
            app.session
                .host
                .world
                .landmark_near_buckets(model.w_axis.x as i32, model.w_axis.z as i32)
        };
        // A landmark is a field actor, and its tick runs the visibility cull
        // `FUN_801D79E8` first: outside the region box, or outside the
        // visible tile window widened by its record's cull radius, it sets
        // the actor's bit 1 and the draw walk `FUN_8001ADA4` skips it. On the
        // overworld the window is the one the terrain sweep reads
        // (`ground_view_cells_under`); drawn regardless, `map02`'s far wall
        // and causeway stamps rose over the horizon behind Jeremi's
        // mountains as a bright line where retail shows the sky band.
        let world = &app.session.host.world;
        let landmark_cells = legaia_engine_world_views::field_view_window::ground_view_cells_under(
            world,
            app.session.frame_draw_mode(),
            legaia_engine_world_views::field_view_window::crop_framing_at(
                world,
                &app.session.camera,
                app.field_debug_camera,
                app.view_widen(),
            ),
        );
        //
        // A decoration is no actor: the sweep reaches its cell through the
        // same window, widened by the record's `+0x1E` radius
        // (`0x801F6E28..0x801F6F38`, the field pass's gate,
        // `ViewCells::decoration_visible`).
        let wm_cell_live = |i: usize,
                            deco_start: usize,
                            cell: Option<&legaia_engine_scene::field_view_window::CellKey>,
                            model: &Mat4| {
            let key = cell.copied().unwrap_or_default();
            if i < deco_start {
                legaia_engine_world_views::field_view_window::placed_actor_reaching_visible(
                    world,
                    landmark_cells.as_ref(),
                    model.w_axis.x as i32,
                    model.w_axis.z as i32,
                    key.cull_radius,
                    key.reach,
                )
            } else {
                legaia_engine_scene::field_view_window::terrain_draw_visible(
                    landmark_cells.as_ref(),
                    key,
                )
            }
        };
        // A frame drawn by entry takes no coplanar depth lift
        // (`FieldDrawLifts::depth_draw`).
        let linked = self.r.link_entries_active();
        for (i, (mesh_idx, model)) in app.world_map_terrain_draws.iter().enumerate() {
            if i < deco_start && wm_parked(&app.world_map_terrain_keys, i) {
                continue;
            }
            let near = i < deco_start && landmark_near(model);
            let (model, swap) = if i < deco_start {
                wm_live(
                    &app.world_map_terrain_keys,
                    &wm_swaps,
                    &app.world_map_terrain_cells,
                    i,
                    model,
                )
            } else {
                (*model, None)
            };
            if !wm_cell_live(i, deco_start, app.world_map_terrain_cells.get(i), &model) {
                continue;
            }
            let mesh_idx = match swap {
                Some(id) => match app.field_pack_meshes.get(id).copied().flatten() {
                    Some(m) => m,
                    None => continue,
                },
                None => *mesh_idx,
            };
            // A lit mesh draws its copy shaded for this stamp
            // (`rebuild_field_lit_meshes`); a swapped landmark keeps its own.
            let lit = swap
                .is_none()
                .then(|| store.field_lit.world_map.get(i).copied().flatten())
                .flatten()
                .and_then(|v| store.field_lit.meshes.get(v));
            if let Some(mesh) = lit.or_else(|| store.meshes.get(mesh_idx)) {
                // The coplanar lift out of the model: a lifted decoration
                // stood a fraction of a unit off its record, which no whole
                // register holds, so PSX mode drew it off the f32 matrix
                // while the page drew its registers (map01's tree crowns).
                let mvp = {
                    let (m, c) = crate::window::field_render::FieldDrawLifts::depth_draw(
                        &app.world_map_terrain_lifts,
                        i,
                        model,
                        cam,
                        linked,
                    );
                    c * m
                };
                let far = app.world_map_terrain_far.get(i).copied().unwrap_or(false);
                let raised = app
                    .world_map_terrain_cells
                    .get(i)
                    .is_some_and(|k| k.colour_word_flagged())
                    && i < deco_start
                    && !word_cleared(app.world_map_terrain_keys.get(i));
                if link_marks {
                    link_rank_marks.push((
                        draws.len(),
                        if i < deco_start {
                            landmark_rank(app.world_map_terrain_cells.get(i))
                        } else {
                            overworld_link_rank(
                                Link::Decoration,
                                app.world_map_terrain_cells
                                    .get(i)
                                    .map_or((0, 0), |k| k.cell),
                            )
                        },
                    ));
                }
                order_marks.push((
                    draws.len(),
                    u8::from(far) * DRAW_ORDER_FAR_CORNER
                        + u8::from(near) * DRAW_ORDER_NEAR_BUCKETS
                        + u8::from(i >= deco_start) * DRAW_ORDER_CELL
                        + u8::from(raised) * DRAW_ORDER_CUE_RAISED,
                ));
                draws.push(SceneDraw {
                    mesh,
                    mvp,
                    cue: if i >= deco_start {
                        deco_cue(mvp, app.world_map_terrain_cells.get(i))
                    } else {
                        landmark_cue(app.world_map_terrain_keys.get(i))
                    },
                });
            }
        }
        // The untextured half of the same stamps (hut roofs,
        // colour-only landmarks) on the colour pipeline - the
        // field branch's pairing, which this branch lacked.
        for (i, (mesh_idx, model)) in app.world_map_terrain_color_draws.iter().enumerate() {
            if i < color_deco_start && wm_parked(&app.world_map_terrain_color_keys, i) {
                continue;
            }
            let near = i < color_deco_start && landmark_near(model);
            let (model, swap) = if i < color_deco_start {
                wm_live(
                    &app.world_map_terrain_color_keys,
                    &wm_color_swaps,
                    &app.world_map_terrain_color_cells,
                    i,
                    model,
                )
            } else {
                (*model, None)
            };
            if !wm_cell_live(
                i,
                color_deco_start,
                app.world_map_terrain_color_cells.get(i),
                &model,
            ) {
                continue;
            }
            let mesh_idx = match swap {
                Some(id) => match app.field_pack_color_meshes.get(id).copied().flatten() {
                    Some(m) => m,
                    None => continue,
                },
                None => *mesh_idx,
            };
            if let Some(mesh) = store.color_meshes.get(mesh_idx) {
                let mvp = {
                    let (m, c) = crate::window::field_render::FieldDrawLifts::depth_draw(
                        &app.world_map_terrain_color_lifts,
                        i,
                        model,
                        cam,
                        linked,
                    );
                    c * m
                };
                let far = app
                    .world_map_terrain_color_far
                    .get(i)
                    .copied()
                    .unwrap_or(false);
                let raised = app
                    .world_map_terrain_color_cells
                    .get(i)
                    .is_some_and(|k| k.colour_word_flagged())
                    && i < color_deco_start
                    && !word_cleared(app.world_map_terrain_color_keys.get(i));
                if link_marks {
                    color_link_rank_marks.push((
                        color_draws.len(),
                        if i < color_deco_start {
                            landmark_rank(app.world_map_terrain_color_cells.get(i)) + 1
                        } else {
                            overworld_link_rank(
                                Link::Decoration,
                                app.world_map_terrain_color_cells
                                    .get(i)
                                    .map_or((0, 0), |k| k.cell),
                            ) + 1
                        },
                    ));
                }
                color_order_marks.push((
                    color_draws.len(),
                    u8::from(far) * DRAW_ORDER_FAR_CORNER
                        + u8::from(near) * DRAW_ORDER_NEAR_BUCKETS
                        + u8::from(i >= color_deco_start) * DRAW_ORDER_CELL
                        + u8::from(raised) * DRAW_ORDER_CUE_RAISED,
                ));
                color_draws.push(ColorSceneDraw {
                    mesh,
                    mvp,
                    cue: if i >= color_deco_start {
                        deco_cue(mvp, app.world_map_terrain_color_cells.get(i))
                    } else {
                        landmark_cue(app.world_map_terrain_color_keys.get(i))
                    },
                });
            }
        }
        // The bound landmarks a clip poses (Conkram's shell, `map03`
        // record 458): `FUN_8001B964` draws each TMD object at its bone's
        // transform for the actor's clip frame, so they come from the
        // posed-prop pass the field draws its doors with - the baked frame-0
        // rest mesh, or a re-pose when the clip has moved - and the static
        // stamps above leave them out (`resolve_world_map_draws`).
        let posed_cue = |record: &Option<usize>| landmark_cue(Some(record));
        for p in &store.posed.posed_prop_baked_v {
            let mesh_idx = &p.mesh;
            let tag = super::super::field_render::LIT_VARIANT_TAG;
            let baked = if *mesh_idx & tag != 0 {
                store.field_lit.meshes.get(*mesh_idx & !tag)
            } else {
                store.meshes.get(*mesh_idx)
            };
            if let Some(mesh) = baked {
                if link_marks {
                    link_rank_marks.push((draws.len(), landmark_rank(Some(&p.key))));
                }
                order_marks.push((draws.len(), record_order(Some(&p.key))));
                draws.push(SceneDraw {
                    mesh,
                    mvp: p.draw_mvp(cam, linked),
                    cue: posed_cue(&p.record),
                });
            }
        }
        for p in &store.posed.posed_prop_live_v {
            let mesh = &p.mesh;
            if link_marks {
                link_rank_marks.push((draws.len(), landmark_rank(Some(&p.key))));
            }
            order_marks.push((draws.len(), record_order(Some(&p.key))));
            draws.push(SceneDraw {
                mesh,
                mvp: p.draw_mvp(cam, linked),
                cue: posed_cue(&p.record),
            });
        }
        for p in &store.posed.posed_prop_baked_c {
            let mesh_idx = &p.mesh;
            if let Some(mesh) = store.color_meshes.get(*mesh_idx) {
                if link_marks {
                    color_link_rank_marks
                        .push((color_draws.len(), landmark_rank(Some(&p.key)) + 1));
                }
                color_order_marks.push((color_draws.len(), record_order(Some(&p.key))));
                color_draws.push(ColorSceneDraw {
                    mesh,
                    mvp: p.draw_mvp(cam, linked),
                    cue: posed_cue(&p.record),
                });
            }
        }
        for p in &store.posed.posed_prop_live_c {
            let mesh = &p.mesh;
            if link_marks {
                color_link_rank_marks.push((color_draws.len(), landmark_rank(Some(&p.key)) + 1));
            }
            color_order_marks.push((color_draws.len(), record_order(Some(&p.key))));
            color_draws.push(ColorSceneDraw {
                mesh,
                mvp: p.draw_mvp(cam, linked),
                cue: posed_cue(&p.record),
            });
        }
        // Last-resort fallback: nothing resolved at all -> draw
        // the whole pack at pack-local coords so the map isn't
        // blank.
        if store.ground_heightfield.is_none() && app.world_map_terrain_draws.is_empty() {
            for mesh in store.meshes {
                draws.push(SceneDraw {
                    mesh,
                    mvp: cam,
                    cue: None,
                });
            }
        }
        // The party leader's field figure at the player's live
        // transform - retail draws the overworld walker with the
        // same PROT 0874 mesh as the field. Both world-map cameras
        // compose FIELD_WORLD_FLIP, so the un-flipped `actor_model`
        // (translation * heading yaw) is the correct frame, same as
        // the field branch. A cutscene draws him too unless its script
        // hides him (render scale `0`, as the opening fly-in does): Noa
        // looks about her on the overworld the first time she leaves
        // Snowdrift Cave (`map01` P2[9]).
        // Everything after the landmarks is the leader: an actor draw
        // (no SSAO on it, as on the field).
        self.r
            .set_occlusion_env_draws(draws.len(), color_draws.len());
        let w = &app.session.host.world;
        let player = w.player_actor_slot.and_then(|pslot| {
            // Only a successfully uploaded player mesh draws: the
            // naive pre-bind (actor K -> scene TMD K) would show
            // an unrelated scene mesh as "the player".
            if !app.drained_spawn_slots.contains(&pslot) {
                return None;
            }
            let slot = pslot as usize;
            let tmd_idx = w.actors.get(slot)?.tmd_binding?;
            Some((slot, tmd_idx))
        });
        if let Some((slot, tmd_idx)) = player {
            let mesh = posed_overrides
                .get(slot)
                .and_then(|o| o.as_ref())
                .or_else(|| store.meshes.get(tmd_idx));
            // A GTE-placed body (`PosedFrame::posed_exact`, under PSX
            // mode) is world space: the camera alone, its clip too.
            let exact = store.posed.posed_exact.get(slot).copied().unwrap_or(false)
                && posed_overrides.get(slot).is_some_and(Option::is_some);
            let model = if exact {
                Mat4::IDENTITY
            } else {
                app.actor_model(slot)
            };
            if let Some(mesh) = mesh {
                if let Some(c) = effect_clip(
                    legaia_engine_field::object_tint::ActorTintKey::Player,
                    &model,
                ) {
                    clip_marks.push((draws.len(), c));
                }
                if link_marks {
                    link_rank_marks.push((draws.len(), overworld_link_rank(Link::Player, (0, 0))));
                }
                draws.push(SceneDraw {
                    mesh,
                    mvp: cam * model,
                    cue: player_tint_cue,
                });
            }
            // The untextured colour half (pants / sleeves), same
            // pairing as the field branch.
            if let Some((cidx, cslot)) = app.player_color_draw
                && let Some(cmesh) = player_color_posed
                    .as_ref()
                    .or_else(|| store.color_meshes.get(cidx))
            {
                let cmodel = if store.posed.player_exact && player_color_posed.is_some() {
                    Mat4::IDENTITY
                } else {
                    app.actor_model(cslot)
                };
                if let Some(c) = effect_clip(
                    legaia_engine_field::object_tint::ActorTintKey::Player,
                    &cmodel,
                ) {
                    color_clip_marks.push((color_draws.len(), c));
                }
                color_link_rank_marks
                    .push((color_draws.len(), overworld_link_rank(Link::Player, (0, 0))));
                color_draws.push(ColorSceneDraw {
                    mesh: cmesh,
                    mvp: cam * cmodel,
                    cue: player_tint_cue,
                });
            }
        }
        // The placed actors walk with the leader's draws: the fishing signs, a
        // direction sign, the carts and the floating castle.
        self.push_placed_actors(out, cues, landmark_cells.as_ref(), &|_| true);
        let DrawLists {
            draws,
            color_draws,
            nclip_marks,
            color_nclip_marks,
            ..
        } = out;
        // Every draw past the ground goes through the PROT 0901 leaves, which
        // cull by winding (`camera_frame::world_map_object_nclip`).
        let mode = legaia_engine_field::camera_frame::world_map_object_nclip(
            app.session.frame_draw_mode(),
        );
        if mode != 0 {
            nclip_marks.extend((wm_first..draws.len()).map(|i| (i, mode)));
            color_nclip_marks.extend((wm_color_first..color_draws.len()).map(|i| (i, mode)));
        }
    }
}
