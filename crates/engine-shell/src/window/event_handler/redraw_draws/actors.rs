//! The actor half of the scene draw lists: field NPCs, and the player /
//! party / battle combatants.

use super::*;

impl<'m> DrawCtx<'_, 'm> {
    /// The field actors: the player's colour half, the placed NPCs and the
    /// tile-board actors.
    pub(super) fn push_field_npcs(
        &self,
        out: &mut DrawLists<'m>,
        cues: &FrameCues,
        layer_on: &dyn Fn(&str) -> bool,
    ) {
        let app = self.app;
        let store = &self.store;
        let cam = self.cam;
        let player_tint_cue = cues.player_tint_cue;
        let effect_clip = |key: legaia_engine_field::object_tint::ActorTintKey, model: &Mat4| {
            cues.effect_clip(key, model)
        };
        let player_color_posed = &store.posed.player_color_posed;
        let DrawLists {
            color_draws,
            color_clip_marks,
            color_nclip_marks,
            color_order_marks,
            color_link_rank_marks,
            ..
        } = out;
        // The player's untextured mesh half (pants /
        // sleeves), following the actor's live transform.
        // Prefer this frame's posed rebuild (idle/walk
        // playback); fall back to the static rest pose.
        if let Some((cidx, slot)) = app.player_color_draw
            && let Some(mesh) = player_color_posed
                .as_ref()
                .or_else(|| store.color_meshes.get(cidx))
        {
            // A GTE-placed half is world space, so its clip is too.
            let placed = store.posed.player_exact && player_color_posed.is_some();
            if placed && store.posed.player_clipped {
                color_nclip_marks.push((
                    color_draws.len(),
                    legaia_render_kernels::shatter::SHATTER_NCLIP,
                ));
            } else if let Some(c) = effect_clip(
                legaia_engine_field::object_tint::ActorTintKey::Player,
                &if placed {
                    Mat4::IDENTITY
                } else {
                    app.actor_model(slot)
                },
            ) {
                color_clip_marks.push((color_draws.len(), c));
            }
            let m = app.actor_model(slot);
            if app
                .session
                .host
                .world
                .lead_near_buckets(m.w_axis.x as i32, m.w_axis.z as i32)
            {
                color_order_marks.push((
                    color_draws.len(),
                    legaia_engine_render::DRAW_ORDER_NEAR_BUCKETS
                        | legaia_engine_render::DRAW_ORDER_NEAR_CLEAN,
                ));
            }
            // The lead's list links first (`OverworldLinkClass::Player`),
            // its untextured half a rank behind the textured one, as an
            // NPC's below.
            color_link_rank_marks.push((
                color_draws.len(),
                legaia_engine_field::camera_frame::overworld_link_rank(
                    legaia_engine_field::camera_frame::OverworldLinkClass::Player,
                    (0, 0),
                ) + 1,
            ));
            color_draws.push(ColorSceneDraw {
                mesh,
                // The posed half already stands where the GTE puts it
                // (`PosedFrame::player_exact`).
                mvp: if store.posed.player_exact && player_color_posed.is_some() {
                    cam
                } else {
                    cam * app.actor_model(slot)
                },
                cue: player_tint_cue,
            });
        }
        self.push_placed_actors(out, cues, self.view_cells.as_ref(), layer_on);
        let w = &app.session.host.world;
        let draws = &mut out.draws;
        // Tile-board tile actors: one mesh instance per drawable
        // cell in this frame's deferred draw list (retail
        // `overlay_0897_801e0f3c` - a cell value's shared actor
        // draws at EVERY cell holding that value, not just its
        // own last-repositioned transform). Only slots the spawn
        // drain above uploaded draw (`drained_spawn_slots`): a
        // slot still wearing `upload_assets`' naive pre-bind
        // would render an unrelated scene mesh, and unresolved
        // templates (no `tmd_ref`) never upload - both degrade
        // to "no draw".
        for d in legaia_engine_world_views::tile_board::tile_board_actor_draws(w) {
            if !app.drained_spawn_slots.contains(&d.slot) {
                continue;
            }
            let Some(tmd_idx) = w.actors.get(d.slot as usize).and_then(|a| a.tmd_binding) else {
                continue;
            };
            if let Some(mesh) = store.meshes.get(tmd_idx) {
                // Raw retail-convention transform, like the NPC
                // draws: the field camera's FIELD_WORLD_FLIP
                // provides the single net Y negation.
                // The board's fade scales each tile about
                // its own origin (the tile actor's `+0x72`).
                let model = Mat4::from_translation(Vec3::new(d.world[0], d.world[1], d.world[2]))
                    * Mat4::from_scale(Vec3::splat(d.scale));
                draws.push(SceneDraw {
                    mesh,
                    mvp: cam * model,
                    cue: None,
                });
            }
        }
    }

    /// The scene's placed actors (the MAN's partition 1): a field's NPCs and
    /// animated props, and on the overworld the signs, carts and the floating
    /// castle. `cells` is the window retail's actor cull reads this frame.
    pub(super) fn push_placed_actors(
        &self,
        out: &mut DrawLists<'m>,
        cues: &FrameCues,
        cells: Option<&legaia_engine_scene::field_view_window::ViewCells>,
        layer_on: &dyn Fn(&str) -> bool,
    ) {
        let app = self.app;
        let store = &self.store;
        let cam = self.cam;
        let effect_clip = |key: legaia_engine_field::object_tint::ActorTintKey, model: &Mat4| {
            cues.effect_clip(key, model)
        };
        let npc_posed = store.npc_posed;
        let DrawLists {
            draws,
            color_draws,
            clip_marks,
            color_clip_marks,
            nclip_marks,
            color_nclip_marks,
            order_marks,
            color_order_marks,
            link_rank_marks,
            color_link_rank_marks,
            npc_body_ranks,
            ..
        } = out;
        // Field NPCs + animated props at their live
        // positions (motion-VM walkers update
        // `field_npc_positions`; everyone else stands at
        // the spawn tile), floor-snapped like the player.
        let w = &app.session.host.world;
        let near_npcs = w.near_bucket_npcs();
        let retail_vantage = app.retail_vantage();
        // Each body's place in the frame's link order
        // (`camera_frame::prim_link_entries`): the actor lists link body by
        // body, and a body's untextured and textured packets come out of one
        // walk of its model, interleaved (`conc3_ceremony_gala_box`'s table).
        // The port holds them as two meshes on neighbouring ranks, the
        // textured one first, and a posed body's halves carry their places
        // in that one walk (`body_link_walks`), so the pair links as the
        // interleave, as the page's one hybrid mesh does. A static mesh
        // keeps the block order.
        // The bodies link in the list's order (`FieldListPlace`): a
        // placement still where the spawn loop linked it ahead of the placed
        // objects, in slot order, and one a seat relinked behind them, in
        // the order the relinks came (`FieldNpcState::tail_relinks`).
        let widened = !self.r.link_entries_active() && !self.in_world_map && app.view_widen() > 1.0;
        let reflected = legaia_render_kernels::sky_fill::reflected_nclip(
            legaia_engine_field::camera_frame::nclip_cull_mode(
                self.cutscene_cam.is_some(),
                app.session.frame_draw_mode(),
            ),
        );
        for d in app.field_npc_draws.iter().filter(|_| layer_on("npc")) {
            // The NPC's whole draw pose is the engine's
            // (`World::field_npc_draw_pose`, which the browser play page
            // reads through `play_npc_draw_poses`): `None` for an actor
            // parked in the off-map hide box or at zero render scale
            // (`actor[+0x72] = 0`, the invisible interaction markers);
            // otherwise its live position at the floor / scripted-arc
            // height, its composed yaw, its authored tilt and its render
            // scale. Raw retail-convention transform (no model flip): the
            // field camera's FIELD_WORLD_FLIP provides the single net Y
            // negation.
            // The drawn pose (`World::field_npc_drawn_pose`): one game frame
            // behind under the smooth field actors.
            let Some(pose) = w.field_npc_drawn_pose(d.slot, d.spawn) else {
                continue;
            };
            // Retail's actor cull (`FUN_801D79E8`) under the visible-tile
            // crop, the gate the placed-object pass asks too.
            if !legaia_engine_world_views::field_view_window::npc_actor_visible(
                w, cells, d.slot, d.spawn,
            ) {
                continue;
            }
            // The draw walk's near reject (`FUN_8001ADA4`'s kind-1 arm), at
            // retail's vantage only, as the placed pass gates its own.
            if legaia_engine_world_views::field_view_window::npc_near_rejected(
                w,
                retail_vantage,
                d.slot,
                d.spawn,
            ) {
                continue;
            }
            // The slot's `Rx * Ry * Rz` in retail's q3.12 table entries
            // (`placement_rotation`, `FUN_80026988`), tilted or not: an
            // untilted one is the table's yaw pair, which is what the browser
            // play page's `retailSinCos` builds. A float yaw sits between
            // the table's entries, so PSX mode's whole-register path
            // (`GteDrawCamera::draw_registers`) refused the draw and it kept
            // the f32 matrix while the page's took the registers.
            let rot = legaia_render_kernels::battle_intro::placement_rotation(
                pose.pitch, pose.yaw, pose.roll,
            );
            // Retail folds the render scale in after the rotation
            // (`ScaleMatrix` on the rotation, never the translation).
            let model = Mat4::from_translation(Vec3::from(pose.pos))
                * rot
                * Mat4::from_scale(Vec3::splat(pose.scale));
            // The actor's op-`4C 81` draw tint (`+0x74` /
            // `+0x78`), staged as a constant per-draw cue on
            // both mesh halves - the browser page reads the same
            // `World::field_npc_draw_tint` (`play_npc_tints`).
            let cue = w
                .field_npc_draw_tint(d.slot as usize)
                .and_then(tint_draw_cue);
            // A GTE-placed body (`npc_exact`) is world space, so its clip is
            // too.
            let placed = !store.posed.npc_shattered.contains_key(&d.slot)
                && store.npc_exact.contains_key(&d.slot);
            let npc_clip = effect_clip(
                legaia_engine_field::object_tint::ActorTintKey::Npc(d.slot as usize),
                if placed { &Mat4::IDENTITY } else { &model },
            );
            if let Some(c) = npc_clip {
                // Both mesh halves push below; mark the slot each
                // lands in.
                clip_marks.push((draws.len(), c));
                color_clip_marks.push((color_draws.len(), c));
            }
            // An NPC the op-`43 07` deformation is breaking up draws its
            // shards (`PosedFrame::npc_shattered`), both sides: the shatter
            // renderer issues no NCLIP. A clip-less NPC's op-`0x4B` morph
            // re-stages its static mesh (`npc_morph_static`).
            // The ten-bucket shift holds on a clean frame too
            // (`DRAW_ORDER_NEAR_CLEAN`): a seated actor paints over the
            // furniture it sits in, as retail's link does.
            if near_npcs.contains(&(d.slot as usize)) {
                let near = legaia_engine_render::DRAW_ORDER_NEAR_BUCKETS
                    | legaia_engine_render::DRAW_ORDER_NEAR_CLEAN;
                order_marks.push((draws.len(), near));
                color_order_marks.push((color_draws.len(), near));
            }
            let shattered = store.posed.npc_shattered.get(&d.slot);
            if shattered.is_some() {
                let both = legaia_render_kernels::shatter::SHATTER_NCLIP;
                nclip_marks.push((draws.len(), both));
                color_nclip_marks.push((color_draws.len(), both));
            }
            // Under PSX mode a posed body's vertices already stand where the
            // GTE puts them, in world space (`npc_exact`): the camera alone.
            let exact = shattered
                .is_none()
                .then(|| store.npc_exact.get(&d.slot))
                .flatten();
            let mvp = if exact.is_some() { cam } else { cam * model };
            let posed = shattered
                .or(exact)
                .or_else(|| npc_posed.get(&d.slot).copied())
                .or_else(|| store.npc_morph_static.get(&d.slot));
            let halves_at = (draws.len(), color_draws.len());
            match (posed.and_then(|p| p.0.as_ref()), d.mesh_idx) {
                (Some(mesh), _) => draws.push(SceneDraw { mesh, mvp, cue }),
                (None, Some(mi)) => {
                    if let Some(mesh) = store.meshes.get(mi) {
                        draws.push(SceneDraw {
                            mesh,
                            mvp: cam * model,
                            cue,
                        });
                    }
                }
                (None, None) => {}
            }
            match (posed.and_then(|p| p.1.as_ref()), d.color_idx) {
                (Some(mesh), _) => color_draws.push(ColorSceneDraw { mesh, mvp, cue }),
                (None, Some(ci)) => {
                    if let Some(mesh) = store.color_meshes.get(ci) {
                        color_draws.push(ColorSceneDraw {
                            mesh,
                            mvp: cam * model,
                            cue,
                        });
                    }
                }
                (None, None) => {}
            }
            let rank = legaia_engine_field::camera_frame::field_npc_link_rank(
                &w.npcs.tail_relinks,
                d.slot,
            );
            npc_body_ranks[usize::from(d.slot)].get_or_insert(rank);
            if color_draws.len() > halves_at.1 {
                color_link_rank_marks.push((halves_at.1, rank + 1));
            }
            if draws.len() > halves_at.0 {
                link_rank_marks.push((halves_at.0, rank));
            }
            // A half this body lacks takes none of its marks: one left behind
            // at the list's end would mark the next body's half.
            marks_within(clip_marks, draws.len());
            marks_within(order_marks, draws.len());
            marks_within(nclip_marks, draws.len());
            marks_within(color_clip_marks, color_draws.len());
            marks_within(color_order_marks, color_draws.len());
            marks_within(color_nclip_marks, color_draws.len());
            // A backdrop runs on past its ends in a wide view, behind the frame.
            if widened
                && shattered.is_none()
                && let Some((mesh, sides)) =
                    d.mesh_idx.and_then(|i| store.meshes.get(i)).zip(d.backdrop)
            {
                for side in sides {
                    nclip_marks.push((draws.len(), reflected));
                    draws.push(SceneDraw {
                        mesh,
                        mvp: legaia_engine_render::pin_to_far_bucket_layer(
                            cam * model * side.turn(),
                            0,
                        ),
                        cue,
                    });
                }
            }
        }
        // The after-images a leap leaves (op `4C 14`,
        // `World::field_clones_drawn`, which the page reads through
        // `play_field_clones`): the source's body in the pose it was copied
        // in, cued toward the copy's colour. They stand on list `0`, behind
        // the player, at their plain depth (no near-bucket shift).
        for c in w.field_clones_drawn(retail_vantage) {
            let body = u8::try_from(c.actor)
                .ok()
                .and_then(|a| store.clone_bodies.get(&a));
            let Some(body) = body.filter(|_| layer_on("npc")) else {
                continue;
            };
            let mvp = if body.exact {
                cam
            } else {
                cam * Mat4::from_translation(Vec3::from(c.pose.pos))
                    * legaia_render_kernels::battle_intro::placement_rotation(
                        c.pose.pitch,
                        c.pose.yaw,
                        c.pose.roll,
                    )
            };
            let cue = (c.tint.1 != 0).then(|| tint_draw_cue(c.tint)).flatten();
            if let Some(mesh) = body.halves.0.as_ref() {
                link_rank_marks.push((draws.len(), c.link_rank));
                draws.push(SceneDraw { mesh, mvp, cue });
            }
            if let Some(mesh) = body.halves.1.as_ref() {
                color_link_rank_marks.push((color_draws.len(), c.link_rank + 1));
                color_draws.push(ColorSceneDraw { mesh, mvp, cue });
            }
        }
    }

    /// The battle ground grid and every drawn actor (battle bodies with their
    /// cursor / tint cues and NCLIP words, the field player).
    pub(super) fn push_actors(
        &self,
        out: &mut DrawLists<'m>,
        cues: &FrameCues,
        in_battle: bool,
        actor_cam: Mat4,
    ) {
        let app = self.app;
        let store = &self.store;
        let cam = self.cam;
        let player_tint_cue = cues.player_tint_cue;
        let effect_clip = |key: legaia_engine_field::object_tint::ActorTintKey, model: &Mat4| {
            cues.effect_clip(key, model)
        };
        let posed_overrides = &store.posed.posed_overrides;
        let DrawLists {
            draws,
            clip_marks,
            nclip_marks,
            color_draws,
            color_nclip_marks,
            color_clip_marks,
            order_marks,
            body_marks,
            color_body_marks,
            body_seats,
            color_body_seats,
            lead_draw,
            ..
        } = out;
        // Flat tiled ground grid (retail's func_0x801d02c0 grass)
        // under the actors, on the same battle camera so the
        // party stands on it and the foreground reads as grass
        // instead of the bare clear colour. `cam` bakes in the
        // Y-flip, so `* flip` recovers the raw PSX y=0 plane.
        // The per-draw cue is the emitter's own DPCS depth cue:
        // `IR0 = SZ >> 2` per vertex (unsaturated - `max_ir0`
        // rides past 1.0 exactly like retail's bare `mtc2`),
        // blending toward the battle's staged far colour, so the
        // floor washes out with distance the way retail's does.
        // The grid rides [`BATTLE_WORLD_SCALE`] like every other
        // battle draw class (see the stage-scale note on the
        // backdrop draw above): the party stands ON its own grid
        // cell only if the cell and the actor's stage translation
        // are lifted by the same factor. The DPCS ramp is NOT
        // lifted: it is keyed on the vertex's view depth `SZ`, and
        // the camera translation trio is already in view units, so
        // the fragment depth is retail's `SZ` unscaled (see
        // docs/subsystems/battle.md, the grid's near colour and cue
        // depth, for the capture that pins it).
        if in_battle
            && app.session.host.world.battle_ground_grid_drawn()
            && (app.battle_ground_mask.is_empty() || app.battle_ground_mask.contains(&true))
            && let Some(gi) = app.battle_ground_mesh
            && let Some(gmesh) = store.meshes.get(gi)
        {
            use legaia_engine_battle_vm::battle_ground_grid as grid;
            // The grid stands off the world origin by the camera focus
            // rounded up to a whole cell, and at the focus height
            // (`grid::grid_focus_shift`, the render pass's own translation
            // for it).
            let shift = app.session.host.world.battle_ground_grid_shift();
            let flip = PlayWindowApp::battle_stage_model()
                * Mat4::from_translation(glam::Vec3::from_array(shift));
            draws.push(SceneDraw {
                mesh: gmesh,
                // Retail links every grid quad into one far ordering-table
                // entry (`0x3FEC >> otshift`, `0x801D02D4..0x801D02E0`): the
                // floor never hides what is drawn after it.
                // The ground diagnostic's "floor at real depth" test
                // (`cycle_battle_ground_diag`) leaves the pin off.
                mvp: if app.battle_ground_diag == 7 {
                    cam * flip
                } else {
                    legaia_engine_render::pin_to_far_bucket(cam * flip)
                },
                cue: app
                    .battle_ground_cue_far
                    .map(|far| legaia_engine_render::DrawCue {
                        far,
                        near_z: 0.0,
                        far_z: grid::grid_cue_far_z(),
                        max_ir0: grid::grid_cue_max_ir0(),
                        blend: None,
                    }),
            });
        }
        // The backdrop's drawn slot 1 - on a stage that keeps object 1,
        // the horizon mist ribbon - once per backdrop copy, each under the
        // frame's slot angle (`backdrop_slot_1_basis`, the per-object
        // `FUN_8004629C` turn of `FUN_8001ADA4`'s backdrop arm). Same stage
        // model and depth cue as the shell.
        if in_battle
            && let Some(w) = app.session.host.world.battle_backdrop_cue()
            && let Some((_, second)) = app.battle_stage_shell.as_ref()
        {
            let yaw = app.session.host.world.battle_backdrop_slot_1_yaw();
            let cue = (w > 0.0).then_some(legaia_engine_render::DrawCue {
                far: [0.0; 3],
                near_z: -1.0,
                far_z: 0.0,
                max_ir0: w,
                blend: None,
            });
            for copy_b in [false, true] {
                let rows = legaia_engine_scene_host::scene_host::backdrop_slot_1_basis(
                    *second, yaw, copy_b,
                );
                let basis = Mat4::from_mat3(glam::Mat3::from_cols_array_2d(&rows).transpose());
                let mvp = if self.r.psx_mode() {
                    cam * Mat4::from_cols_array(
                        &legaia_engine_scene_host::scene_host::backdrop_slot_1_gte_model(
                            *second,
                            yaw,
                            copy_b,
                            &app.session.host.world.battle_draw_pose(),
                        ),
                    )
                } else {
                    cam * PlayWindowApp::battle_stage_model() * basis
                };
                if let Some(mesh) = app
                    .battle_stage_spun_mesh
                    .and_then(|i| store.meshes.get(i + usize::from(copy_b)))
                {
                    // Copy A culls its back faces, the mirrored copy B
                    // draws both sides (`backdrop_copy_nclip`).
                    nclip_marks.push((
                        draws.len(),
                        legaia_engine_scene_host::scene_host::backdrop_copy_nclip(*second, copy_b)
                            | legaia_engine_render::DRAW_WORD_MEAN_DEPTH,
                    ));
                    draws.push(SceneDraw { mesh, mvp, cue });
                }
                if let Some(mesh) = app
                    .battle_stage_spun_color_mesh
                    .and_then(|i| store.color_meshes.get(i + usize::from(copy_b)))
                {
                    color_nclip_marks.push((
                        color_draws.len(),
                        legaia_engine_scene_host::scene_host::backdrop_copy_nclip(*second, copy_b)
                            | legaia_engine_render::DRAW_WORD_MEAN_DEPTH,
                    ));
                    color_draws.push(ColorSceneDraw { mesh, mvp, cue });
                }
            }
        }
        // Everything after the stage (the backdrop shell, the ground grid,
        // the slot-1 ribbon) is a battle body: the actor watermark that keeps
        // SSAO and the occlusion fade off actor pixels. The grid used to sit
        // past it, so the floor took no ambient occlusion here while the
        // page's grid (an environment placement) did.
        if in_battle {
            self.r
                .set_occlusion_env_draws(draws.len(), color_draws.len());
        }
        // The camera the battle bodies' tint pass judges depth under
        // (`World::battle_actor_draw_plan`): the phase-scripted dome
        // camera this pass projects with in every battle.
        let battle_pose = in_battle.then(|| app.session.host.world.battle_draw_pose());
        for (i, actor) in app.session.host.world.actors.iter().enumerate() {
            let Some(tmd_idx) = actor.tmd_binding else {
                continue;
            };
            // Draw only ACTIVE (spawned) actors -
            // `World::actor_slot_drawn`. The never-spawned slots
            // `init_scene_animations` pre-binds would otherwise draw
            // every scene-pack mesh at world (0,0,0): in a stage-dome
            // battle the "duplicate Vahn", in the field uru's sky /
            // cliff pack smeared across the whole frame. The browser
            // play page never drew them (it draws the player and the
            // NPC catalog, not `world.actors`).
            if !app.session.host.world.actor_slot_drawn(i) {
                continue;
            }
            // A field prop hunt's hider is drawn as its prop instead
            // (`remote_props`, the local player's own disguise included).
            if !in_battle
                && app.session.host.world.player_actor_slot.map(usize::from) == Some(i)
                && app.netplay_self_disguise().is_some()
            {
                continue;
            }
            // The summon band's hide (`+0x21C = 0xFF` with the prim
            // word zeroed, `0x801E4B30..0x801E4B6C`): every party
            // seat and living monster is off screen while the
            // creature performs, restored at `0x36`. The zero word is
            // the hide, not the byte (`World::battle_body_hidden`).
            if in_battle
                && (app.session.host.world.battle_body_hidden(i)
                    || app.session.host.world.battle_body_on_lens(i))
            {
                continue;
            }
            // Retail's per-body battle draw (`FUN_800480D8` over the
            // tint pass `FUN_8004A908`): a body whose colour word
            // comes out zero is not drawn unless the lone-monster
            // grey gate stamps it, and one nearer than view depth
            // `0xA1` is rejected by the render dispatcher.
            let battle_plan = if in_battle {
                app.session.host.world.battle_actor_draw_plan(
                    i,
                    battle_pose.as_ref(),
                    BATTLE_WORLD_SCALE,
                    app.battle_stage_outdoor,
                )
            } else {
                None
            };
            if battle_plan.is_some_and(|p| !p.drawn) {
                continue;
            }
            // Board-owned tile actors draw once per cell through the
            // deferred tile-board pass above; their own transform
            // only holds the LAST repositioned cell (and a slot the
            // drain hasn't uploaded still wears the naive pre-bind).
            // The player (tile table slot 0) stays on this path.
            if legaia_engine_world_views::tile_board::is_tile_actor_slot(&app.session.host.world, i)
            {
                continue;
            }
            // The `opdeene` prologue cutscene is an abstract vignette
            // sequence (the "It was the Seru" Genesis-tree imagery)
            // driven by the per-actor field channels, NOT by a
            // controllable lead. `enter_field_scene` still installs the
            // free-roam player (slot 0) at the generic field cold-spawn,
            // so without this it stands in the shot as a stray mesh.
            // Scene-gated on `opdeene` so `town01`'s opening cutscene -
            // where the timeline scripts the lead actor (Vahn walking
            // out of his house) - keeps drawing him.
            if app.session.host.world.actor_hidden_by_scene(i) {
                continue;
            }
            let mesh = posed_overrides
                .get(i)
                .and_then(|o| o.as_ref())
                .or_else(|| store.meshes.get(tmd_idx));
            if let Some(mesh) = mesh {
                // Target-select cursor: while the command picker
                // points at an enemy row, the ported FUN_801DA6B4
                // (`engine-battle-vm::battle_action::target_cursor_highlight`)
                // stamps three render words across the monster slots -
                // `render_flag` 5 on the pointed-at monster / 200 on
                // the rest, the bright/dim colour words, and the q12
                // `render_blend` (0x1000 = cursor up, 0 = cursor
                // down). The blend word is the render packet's
                // `+0x78` tint weight (`FUN_8004A908`), NOT a mesh
                // scale; the tint rides the per-draw GTE depth-cue
                // seam (a saturated `DrawCue` ramp = a flat blend
                // toward the cue colour) - the others dim, and the
                // pointed-at monster draws on its stamped neutral word
                // (the tint SM `FUN_80050120` has no arm for flag 5, so
                // nothing pulses it).
                let model = app.actor_model(i);
                // A GTE-placed body (`PosedFrame::posed_exact`: the field
                // player, a PSX-mode battle body) is already world space,
                // world-scaled in battle: it draws through the camera alone,
                // and its clip is world space.
                let exact_body = store.posed.posed_exact.get(i).copied().unwrap_or(false)
                    && posed_overrides.get(i).is_some_and(Option::is_some);
                // Outside battle the player's op-`4C 81` draw tint
                // rides the same per-draw cue seam.
                let mut cue =
                    if !in_battle && app.session.host.world.player_actor_slot == Some(i as u8) {
                        player_tint_cue
                    } else {
                        None
                    };
                if in_battle {
                    let b = &actor.battle;
                    // The cursor's dim is the engine's
                    // (`battle_action::cursor_cue`), shared with the
                    // page's `play_battle_actor_cursor`.

                    // Retail's one tint seam: `FUN_8004A908` packs
                    // the actor's `+0x04` lanes (`>> 2`) into the
                    // render node's `+0x74` and copies the `+0x0C`
                    // blend into `+0x78` whenever it is non-zero
                    // (`0x8004AA24..0x8004AA70`); the draw pass
                    // `FUN_80048A08` stages those as the GTE far
                    // colour + IR0 (`gp[0x9D8]` / `gp[0x9DC]`,
                    // `0x80048BEC..0x80048C00`). So the prim's
                    // modulation colour becomes `baked + (tint -
                    // baked) * blend / 0x1000` and the GPU still
                    // multiplies the texel through it - a hit reads
                    // as the actor's own texture pushed toward the
                    // element colour, never a flat silhouette
                    // (retail `battle_gimard_tail_fire_a`: Vahn at
                    // `(0xC7,0x38,0x38)` x `0x1000` is red 160..248
                    // over his texture). Every writer rides this
                    // one rule - the impact triple (`FUN_801EC3E4` /
                    // `FUN_801E09F8` / the clip-`0x18` arms), the
                    // item/spirit cue-group flash, and the
                    // presentation SM's colour arms
                    // (`FUN_80050120`). `DrawCue.far` is display
                    // units and the shader's far term is
                    // `texel * far * 255 / 128` - retail's own
                    // `texel * colour / 128`. The cursor arms above
                    // keep their own cue (their retail look is the
                    // same rule; that thread is not this one's).
                    //
                    // `render_flag == 2` (the capture / defeat fade,
                    // SM arm 2) also ORs `0x81000000` into the node's
                    // mode word, so the fading actor draws ABE|ABR1
                    // additive and black = gone. The override builder
                    // applies that word's blend to every prim of the
                    // posed mesh and the rest mesh alike
                    // (`BattleActorDrawPlan::apply_body_blend`,
                    // `redraw_passes.rs`), so the fade takes its cue
                    // whenever its word raises ABE
                    // (`BattleActorDrawPlan::tint_cue_applies`, the
                    // page's gate too), never as an opaque black
                    // silhouette. Once its
                    // lanes reach zero the draw plan above skips the
                    // body (`FUN_800480D8`'s word-zero arm), as it
                    // does the summon hide. The pointed-at cursor flag
                    // draws on its stamped neutral word; the dim flag
                    // `0xC8` takes the pass's own arm.
                    //
                    // The cue is the whole tint pass, not only its
                    // blend arm: with no blend running retail still
                    // stages the lanes as the far colour, weighted by
                    // view depth, and a body past half its radius
                    // (in `/16` depth units) takes the depth-cue arm
                    // - a darker copy of its colour, or a brighter
                    // one on the outdoor stages - plus the status
                    // colours. `World::battle_actor_draw_plan`.
                    //
                    // Tint word first, else the cursor dim: the one
                    // precedence `BattleActorDrawPlan::body_cue` the
                    // page's `play_battle_actor_cursor` stages too.
                    if let Some((far, max_ir0)) =
                        legaia_engine_core::world::BattleActorDrawPlan::body_cue(
                            battle_plan.as_ref(),
                            b.render_flag,
                            self.r.psx_mode(),
                        )
                    {
                        cue = Some(legaia_engine_render::DrawCue {
                            far,
                            near_z: -1.0,
                            far_z: 0.0,
                            max_ir0,
                            blend: None,
                        });
                    }
                }
                // The player's object-effect clip (`CC F8 C2`), off
                // the battle stage.
                let table_clipped = !in_battle
                    && exact_body
                    && store.posed.player_clipped
                    && app.session.host.world.player_actor_slot == Some(i as u8);
                if table_clipped {
                    nclip_marks.push((draws.len(), legaia_render_kernels::shatter::SHATTER_NCLIP));
                } else if !in_battle
                    && app.session.host.world.player_actor_slot == Some(i as u8)
                    && let Some(c) = effect_clip(
                        legaia_engine_field::object_tint::ActorTintKey::Player,
                        if exact_body { &Mat4::IDENTITY } else { &model },
                    )
                {
                    clip_marks.push((draws.len(), c));
                }
                if !in_battle && app.session.host.world.player_actor_slot == Some(i as u8) {
                    *lead_draw = Some(draws.len());
                }
                if !in_battle
                    && app.session.host.world.player_actor_slot == Some(i as u8)
                    && app
                        .session
                        .host
                        .world
                        .lead_near_buckets(model.w_axis.x as i32, model.w_axis.z as i32)
                {
                    order_marks.push((
                        draws.len(),
                        legaia_engine_render::DRAW_ORDER_NEAR_BUCKETS
                            | legaia_engine_render::DRAW_ORDER_NEAR_CLEAN,
                    ));
                }
                let mut body_clip: Option<legaia_engine_render::DrawClip> = None;
                let mut cpu_clipped = false;
                // A body the defeat fade is sinking draws clipped at the
                // stage floor (its node's `+0x42`, object-effect row 0 as
                // battle setup seeds it) - `legaia_engine_world_views::battle_draws::battle_actor_floor_clip`,
                // the page's `play_battle_actor_floor_clips` too.
                // A GTE-placed body's corners are world space, scaled by
                // the battle base matrix: its clip is taken there
                // (`battle_actor_placed_floor_clip`, the page's
                // `play_battle_actor_placed_floor_clips`).
                if in_battle
                    && let Some(c) = if exact_body {
                        legaia_engine_world_views::battle_draws::battle_actor_placed_floor_clip(
                            &app.session.host.world,
                            i,
                        )
                    } else {
                        legaia_engine_world_views::battle_draws::battle_actor_floor_clip(
                            &app.session.host.world,
                            i,
                        )
                    }
                {
                    let c = legaia_engine_render::DrawClip {
                        m: c.m,
                        lo: c.lo,
                        hi: c.hi,
                    };
                    // Both halves of a placed body were clipped on the CPU as
                    // the table renderer clips them
                    // (`battle_draws::table_clip_vram_mesh`).
                    cpu_clipped = exact_body
                        && super::super::redraw_passes::table_clip_on_cpu(
                            &app.session.host.world,
                            i,
                            None,
                        )
                        .is_some();
                    if !cpu_clipped {
                        body_clip = Some(c);
                        clip_marks.push((draws.len(), c));
                    }
                }
                // Retail draws a battle body single-sided unless its
                // colour word carries the double-sided bit
                // (`BattleActorDrawPlan::nclip_mode`, the page's
                // placement `nclip` too); the battle pass itself
                // stays both-sided.
                // The CPU clip has run the table renderer's own winding test,
                // whose survivors draw both-sided.
                let body_nclip = battle_plan.map(|p| if cpu_clipped { 0 } else { p.nclip_mode() });
                if let Some(n) = body_nclip {
                    nclip_marks.push((draws.len(), n));
                }
                // The body's untextured half (`build_battle_body_color_meshes`):
                // one draw of the same body, under the same word, cue and clip.
                if let Some(cmesh) = store
                    .posed
                    .battle_color_posed
                    .get(i)
                    .and_then(|c| c.as_ref())
                {
                    if let Some(n) = body_nclip {
                        color_nclip_marks.push((color_draws.len(), n));
                    }
                    if let Some(c) = body_clip {
                        color_clip_marks.push((color_draws.len(), c));
                    }
                    let color_exact = store
                        .posed
                        .battle_color_exact
                        .get(i)
                        .copied()
                        .unwrap_or(false);
                    if in_battle {
                        color_body_marks.push(color_draws.len());
                        color_body_seats.insert(i);
                    }
                    color_draws.push(ColorSceneDraw {
                        mesh: cmesh,
                        mvp: if color_exact { cam } else { actor_cam * model },
                        cue,
                    });
                }
                if in_battle {
                    body_marks.push(draws.len());
                    body_seats.insert(i);
                }
                draws.push(SceneDraw {
                    mesh,
                    mvp: if exact_body { cam } else { actor_cam * model },
                    cue,
                });
            }
        }
        // The other netplay players walking this scene, and a field prop
        // hunt's hiders as their props.
        if !in_battle {
            for (mi, model) in &store.posed.remote_props {
                if let Some(mesh) = store.meshes.get(*mi) {
                    draws.push(SceneDraw {
                        mesh,
                        mvp: actor_cam * *model,
                        cue: None,
                    });
                }
            }
            for (mesh, color, model) in &store.posed.remote_avatars {
                draws.push(SceneDraw {
                    mesh,
                    mvp: actor_cam * *model,
                    cue: player_tint_cue,
                });
                if let Some(c) = color {
                    color_draws.push(ColorSceneDraw {
                        mesh: c,
                        mvp: actor_cam * *model,
                        cue: player_tint_cue,
                    });
                }
            }
        }
    }
}

/// Drop the marks that name a draw at or past `len`, the list's length once a
/// body has pushed the halves it has.
fn marks_within<T>(marks: &mut Vec<(usize, T)>, len: usize) {
    while marks.last().is_some_and(|m| m.0 >= len) {
        marks.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::marks_within;

    /// A textured-only body's near mark on the colour list goes with the half
    /// it lacks, and the next body's colour half stays unmarked. The marks of
    /// draws that were pushed stay.
    #[test]
    fn a_mark_for_a_half_never_pushed_is_dropped() {
        let mut marks = vec![(0, 6u8), (2, 6), (3, 1), (3, 6)];
        marks_within(&mut marks, 3);
        assert_eq!(marks, [(0, 6), (2, 6)]);
        marks_within(&mut marks, 3);
        assert_eq!(marks.len(), 2);
    }
}
