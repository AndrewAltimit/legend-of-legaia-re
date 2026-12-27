//! The redraw's render block: the steps between the frame prep and the
//! present, in order, with the borrows they need held across them - split
//! out of `handle_redraw`.

use super::super::*;
use super::redraw_draws::{DrawCtx, DrawLists, MeshStore};
use super::redraw_overlay::OverlayDraws;
use super::redraw_prep::FramePrep;
use super::redraw_present::{self, present_target};
use super::redraw_stage::FrameView;
use legaia_engine_core::world::IntroPicture;

impl PlayWindowApp {
    /// The render block: stage the renderer, upload and pose the frame's
    /// meshes, build the scene draw lists and the 2D layers, and capture or
    /// present. Entered only when the renderer, the scene VRAM and the font
    /// atlas are all present.
    pub(super) fn render_scene_frame(
        &mut self,
        prep: FramePrep,
        battle_intro: &mut Option<legaia_render_kernels::battle_intro::BattleIntro>,
        view_cells: Option<legaia_engine_scene::field_view_window::ViewCells>,
        cutscene_cam: Option<super::redraw_passes::CutsceneCam>,
    ) {
        let FramePrep {
            field_morph_rebuilds,
            npc_morph_rebuilds,
            battle_intro: _,
            battle_intro_prims,
            field_fog_prims,
            move_strip_prims,
            fishing_line_prims,
            slot_prims,
        } = prep;
        let FrameView {
            w,
            h,
            cam,
            in_world_map,
        } = self.stage_frame_render_state(cutscene_cam);
        self.drain_frame_mesh_uploads();
        let posed = self.pose_frame_meshes(field_morph_rebuilds, npc_morph_rebuilds);
        let (Some(r), Some(vram), Some(atlas)) = (
            self.win.renderer.as_ref(),
            self.uploaded_vram.as_ref(),
            self.font_atlas.as_ref(),
        ) else {
            unreachable!("render gate checked above");
        };
        // SSAO reconstructs view space from this frame's scene camera
        // (inert while the enhancement is off), in the units the scene is
        // authored in: a battle's stage and bodies draw through the battle
        // stage model, so its radius is in battle units there.
        // `LEGAIA_SSAO_VIEW=1` draws the AO term alone, a tuning view.
        let ssao_cam = self.ssao_camera(cam);
        // A minigame venue owns the frame under a camera of its own and marks
        // no actor draws: no pass there, as on the page
        // (`legaia_engine_session::ssao_scope`).
        let ssao_on_frame =
            legaia_engine_session::ssao_scope::ssao_applies(&self.session.host.world);
        r.set_ssao_camera(ssao_on_frame.then_some(ssao_cam));
        // Temporal AA reprojects through the same camera, and drops its
        // history when the mode or the scene changes.
        r.set_temporal_scene({
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            self.session.host.world.mode.name().hash(&mut h);
            if let Some(s) = self.session.host.scene.as_ref() {
                s.name.hash(&mut h);
            }
            h.finish()
        });
        r.set_ssao_debug_view(ssao_debug_view());
        if let Some(p) = ssao_tuning() {
            r.set_ssao_params(p);
        }
        #[cfg(feature = "test-control")]
        self.control_stage_looks(r);
        // A live Baka duel draws against its own VRAM.
        // So does the dance venue - the hall's own upload, never the
        // walked-in scene's.
        let duel_gpu = self
            .baka_gpu
            .as_ref()
            .or(self.muscle_gpu.as_ref())
            .or(self.fishing_gpu.as_ref());
        // And the slot machine: every quad it draws samples its art pack.
        // And the boot logo pass on the PSX-mode stage.
        let vram = match (
            duel_gpu,
            self.dance_venue_gpu.as_ref(),
            self.slot_gpu.as_ref().or(self.boot_logo_gpu.as_ref()),
        ) {
            (Some(g), _, _) => &g.vram,
            (None, Some(d), _) => &d.vram,
            (None, None, Some(v)) => v,
            (None, None, None) => vram,
        };
        // Re-borrow the memo immutably: `slot -> this frame's posed halves`.
        let npc_posed: std::collections::HashMap<u8, &NpcPosedHalves> = posed
            .npc_frames
            .iter()
            .filter_map(|k| self.npc_pose_cache.get(k).map(|m| (k.slot, m)))
            .collect();
        // Everything above this mark is per-frame skinning: CPU mesh
        // re-pose + GPU re-upload for the player, the animated props and
        // every placed NPC.
        legaia_engine_render::profile::mark("pose");
        // Iterate every actor that has a `tmd_binding`. Scene-init
        // actors (slots 0..N from `init_scene_animations`) have
        // their bindings set but aren't necessarily `.active` -
        // the original draws iteration walked meshes directly,
        // so we preserve that behaviour by not gating on
        // `.active` here. Dynamically spawned actors set both
        // `.active` and a binding to their freshly uploaded
        // mesh slot (beyond `scene_tmd_data.len()`) via the
        // spawn pass above.
        //
        // Suppress 3D draws while the boot UI is active so the
        // last-loaded scene (e.g. a town) doesn't show through
        // behind publisher logos / title / save-select. The one
        // exception is the party-wipe hand-off: retail holds the
        // final battle frame while mode 22 CARD INIT streams the
        // menu overlay, so the GameOver hold keeps drawing the
        // (frozen, untick'd) battle scene underneath.
        let game_over_hold = matches!(self.boot_ui, BootUiState::GameOver(_));
        let draw_cx = DrawCtx {
            app: &*self,
            store: MeshStore {
                meshes: &self.meshes,
                color_meshes: &self.color_meshes,
                field_lit: &self.field_lit,
                field_morph_live: &self.field_morph_live,
                field_morph_color_live: &self.field_morph_color_live,
                field_morph_obj: &self.field_morph_obj,
                field_morph_color_obj: &self.field_morph_color_obj,
                field_morph_sig: &self.field_morph_sig,
                field_morph_color_sig: &self.field_morph_color_sig,
                ground_heightfield: &self.ground_heightfield,
                ground_crop: &self.ground_crop,
                baka_gpu: &self.baka_gpu,
                muscle_gpu: &self.muscle_gpu,
                fishing_gpu: &self.fishing_gpu,
                dance_venue_gpu: &self.dance_venue_gpu,
                dance_cast_gpu: &self.dance_cast_gpu,
                npc_morph_static: &self.npc_morph_static,
                npc_exact: &self.npc_exact,
                npc_posed: &npc_posed,
                clone_bodies: &self.clone_bodies,
                posed: &posed,
            },
            r,
            cam,
            cutscene_cam,
            view_cells: &view_cells,
            in_world_map,
            game_over_hold,
        };
        let DrawLists {
            mut draws,
            mut color_draws,
            clip_marks,
            mut nclip_marks,
            color_clip_marks,
            mut color_nclip_marks,
            mut order_marks,
            mut color_order_marks,
            body_marks,
            color_body_marks,
            color_ghost_marks,
            body_seats,
            color_body_seats,
            ghost_start,
            link_rank_marks,
            color_link_rank_marks,
            npc_body_ranks,
            ..
        } = draw_cx.build_scene_draws();
        let OverlayDraws {
            hud,
            logo_draw_vec,
            logo_blend,
            title_draw_vec,
            menu_glyph_draw_vec,
            muscle_hub_draw_vec,
            muscle_hub_blend,
            save_chrome_draw_vec,
            save_chrome_blend,
            chrome_draw_vec,
        } = self.build_overlay_draws(w, h, cam);
        let overlay = TextOverlay {
            atlas,
            draws: &hud,
            blend: &[],
        };
        let chrome_overlay = self.chrome_atlas.as_ref().map(|atlas| TextOverlay {
            atlas,
            draws: &chrome_draw_vec,
            blend: &[],
        });
        let logo_overlay = self.publisher_logos.as_ref().map(|p| TextOverlay {
            atlas: &p.atlas,
            draws: &logo_draw_vec,
            blend: &logo_blend,
        });
        let title_overlay = self.title_screen.as_ref().map(|t| TextOverlay {
            atlas: &t.atlas,
            draws: &title_draw_vec,
            blend: &[],
        });
        let menu_glyph_overlay = self.menu_glyphs.as_ref().map(|m| TextOverlay {
            atlas: &m.atlas,
            draws: &menu_glyph_draw_vec,
            blend: &[],
        });
        let save_chrome_overlay = self
            .save_menu
            .as_ref()
            .and_then(|sm| sm.atlas.as_ref())
            .map(|atlas| TextOverlay {
                atlas,
                draws: &save_chrome_draw_vec,
                blend: &save_chrome_blend,
            });
        let muscle_hub_overlay = self.muscle_hub.as_ref().map(|m| TextOverlay {
            atlas: &m.atlas,
            draws: &muscle_hub_draw_vec,
            blend: &muscle_hub_blend,
        });
        let scene_clear = self.frame_clear_color(game_over_hold);

        // Slot 1: logos OR title-art bands (title still
        // emits during Continue, dimmed). Slot 2: either
        // the save-menu chrome (panel + slot pills) when
        // Continue is active, or the menu-glyph atlas
        // (deprecated no-disc title-menu fallback) otherwise.
        let sprites_slot_1 = if !logo_draw_vec.is_empty() {
            logo_overlay.as_ref()
        } else if !title_draw_vec.is_empty() {
            title_overlay.as_ref()
        } else if !muscle_hub_draw_vec.is_empty() {
            muscle_hub_overlay.as_ref()
        } else {
            None
        };
        let sprites_slot_2 = if !save_chrome_draw_vec.is_empty() {
            save_chrome_overlay.as_ref()
        } else if !menu_glyph_draw_vec.is_empty() {
            menu_glyph_overlay.as_ref()
        } else {
            None
        };
        let fx = self.build_fx_frame(r, cam, in_world_map, cutscene_cam);
        let fx_cam = fx.fx_cam;
        // Where the effect draws start on each pass, for the primitive census.
        let fx_start = (draws.len(), color_draws.len());
        let billboard_draw = fx.effect_billboard.is_some();
        let shadow_seats = fx.shadow_seats;
        let shadow_draws = fx.push_draws(
            &mut draws,
            &mut nclip_marks,
            &mut color_draws,
            &mut color_nclip_marks,
            &mut order_marks,
            &mut color_order_marks,
        );
        // A clean battle frame lays them over the stage by retail's link
        // order (PSX mode draws the order itself).
        r.set_stage_effect_draws(
            (self.session.frame_draw_mode() == SceneMode::Battle
                && std::env::var_os("LEGAIA_DIAG_NO_STAGE_LINKS").is_none())
            .then_some(fx_start.0),
        );
        // The floating value readout is a screen-space primitive run, not
        // a scene mesh: see `screen_prims` below, where both hosts build
        // it from `legaia_engine_ui::battle_numerals`.
        // The scripted screen fade (op 0x4C 0x12) is NOT drawn as a wash
        // mesh here: it is a multiply tint staged into the colour grade +
        // depth-cue far colour (see the grade staging above), matching
        // the retail mechanism - the 3D scene darkens while the narration
        // overlay keeps scrolling bright.
        legaia_engine_render::profile::draw_counts(draws.len(), color_draws.len());
        self.write_draw_census(&draws);
        // The opt-in battle frame cost: this frame's table priced on the
        // GPU model, handed to the world after the present.
        let mut gpu_cost = self.gpu_cost_pricing().then(|| {
            let frame_word = legaia_engine_field::camera_frame::nclip_cull_mode(
                cutscene_cam.is_some(),
                self.session.frame_draw_mode(),
            );
            // On the census's linked packets the bodies are priced as
            // retail's leaves link them, so their host draws are left out.
            // The census collects them only where a pass waits on the GPU.
            let t = &self.session.host.world.toggles;
            let census = self.session.host.world.mode == SceneMode::Battle
                && t.battle_gpu_census_bodies
                && (t.battle_mednafen_gpu_wait() || t.battle_gpu_cost_step);
            // The ghosts' draws follow the rest, one each.
            let own: Vec<usize> = if census {
                body_marks
                    .iter()
                    .copied()
                    .chain((ghost_start..draws.len()).take(posed.battle_ghost_uploads.len()))
                    .collect()
            } else {
                Vec::new()
            };
            let own_color: Vec<usize> = if census {
                color_body_marks
                    .iter()
                    .copied()
                    .chain(color_ghost_marks.iter().map(|&(i, _)| i))
                    .collect()
            } else {
                Vec::new()
            };
            let skip: (&[usize], &[usize]) = if census {
                (&own, &own_color)
            } else {
                (&[], &[])
            };
            let mut c = super::redraw_gpu_cost::price_scene_draws(
                &draws,
                &color_draws,
                [&nclip_marks, &color_nclip_marks],
                frame_word,
                self.gpu_cost_ot_len(),
                skip,
                [
                    self.battle_stage_mesh
                        .and_then(|i| self.meshes.get(i))
                        .and_then(|m| m.cpu_copy()),
                    self.battle_stage_color_mesh
                        .and_then(|i| self.color_meshes.get(i))
                        .and_then(|m| m.cpu_copy()),
                ],
            );
            if census {
                for p in self.session.host.battle_body_packets() {
                    c.add_linked(p);
                }
            }
            c
        });
        // `LEGAIA_DIAG_BATTLE_PRIMS=<path>`: this battle frame's primitives,
        // one packet a line; the screen primitives join below.
        let mut prim_census = (super::redraw_gpu_cost::battle_prims_diag_path().is_some()
            && (self.session.host.world.mode == SceneMode::Battle
                || super::redraw_gpu_cost::prims_diag_any_mode())
            && super::redraw_gpu_cost::battle_prims_diag_tick(self.tick_no))
        .then(|| {
            use super::redraw_gpu_cost::{CensusPass, battle_prim_census_meshes};
            let frame_word = legaia_engine_field::camera_frame::nclip_cull_mode(
                cutscene_cam.is_some(),
                self.session.frame_draw_mode(),
            );
            let mut out = format!("{{\"tick\":{}}}\n", self.tick_no);
            if let Ok(m) = super::redraw_gpu_cost::LAYER_MARKS.lock() {
                for (name, t, c) in m.iter() {
                    out.push_str(&format!(
                        "{{\"layer\":\"{name}\",\"tex\":{t},\"color\":{c}}}\n"
                    ));
                }
            }
            out.push_str(&battle_prim_census_meshes(
                CensusPass {
                    draws: &draws,
                    nclip: &nclip_marks,
                    order: &order_marks,
                    fx_start: fx_start.0,
                    stage: self
                        .battle_stage_mesh
                        .and_then(|i| self.meshes.get(i))
                        .and_then(|m| m.cpu_copy()),
                    cpu: |d| d.mesh.cpu_copy(),
                    mvp: |d| d.mvp.to_cols_array(),
                },
                CensusPass {
                    draws: &color_draws,
                    nclip: &color_nclip_marks,
                    order: &color_order_marks,
                    fx_start: fx_start.1,
                    stage: self
                        .battle_stage_color_mesh
                        .and_then(|i| self.color_meshes.get(i))
                        .and_then(|m| m.cpu_copy()),
                    cpu: |d| d.mesh.cpu_copy(),
                    mvp: |d| d.mvp.to_cols_array(),
                },
                frame_word,
            ));
            out
        });
        redraw_present::stage_draw_marks(
            r,
            draws.len(),
            color_draws.len(),
            redraw_present::DrawMarks {
                clip: clip_marks,
                color_clip: color_clip_marks,
                nclip: nclip_marks,
                color_nclip: color_nclip_marks,
                order: order_marks,
                color_order: color_order_marks,
            },
        );
        if r.link_entries_active() && self.session.frame_draw_mode() != SceneMode::Battle {
            // The overworld: the marks its pass staged, the effect nodes'
            // place for any draw it left out.
            use legaia_engine_field::camera_frame::{OverworldLinkClass, overworld_link_rank};
            r.set_draw_link_rank_marks(
                overworld_link_rank(OverworldLinkClass::Effect, (0, 0)),
                (draws.len(), &link_rank_marks),
                (color_draws.len(), &color_link_rank_marks),
            );
            // Where the lead's primitives end inside an entry: the place
            // its drop-shadow cells link at (`World::field_drop_shadows`,
            // built with the screen primitives below).
            self.session.host.world.presentation.link_lead_place = (self.session.frame_draw_mode()
                == SceneMode::Field)
                .then(|| {
                    r.link_first_rank_place(
                        &draws,
                        &color_draws,
                        overworld_link_rank(OverworldLinkClass::Effect, (0, 0)),
                    )
                })
                .flatten();
            // ... and where each placement's body ends, for its own cells:
            // retail links a blob from its actor's draw, straight after the
            // body (`urudre1_house_cutscene`'s table: a blob's cell and its
            // caster's boot quad on entry `138`, the cell the later link).
            let field = self.session.frame_draw_mode() == SceneMode::Field;
            let places = &mut self.session.host.world.presentation.link_placement_places;
            places.clear();
            if field {
                places.extend((0u8..=255).zip(npc_body_ranks).filter_map(|(slot, rank)| {
                    r.link_first_rank_place(&draws, &color_draws, rank? + 2)
                        .map(|place| (slot, place))
                }));
            }
        } else if r.link_entries_active() {
            self.session.host.world.presentation.link_lead_place = None;
            self.session
                .host
                .world
                .presentation
                .link_placement_places
                .clear();
            use legaia_engine_field::camera_frame::{
                BattleLinkClass as Link, BodyLink, battle_body_link_rank, battle_ghost_link_rank,
            };
            let stage = r.occlusion_env_draws();
            let rank = |i: usize, stage: usize, fx: usize| {
                (if i < stage {
                    Link::Stage
                } else if i < fx {
                    Link::Body
                } else {
                    Link::Effect
                })
                .rank()
            };
            let mut textured: Vec<u32> = (0..draws.len())
                .map(|i| rank(i, stage.0, fx_start.0))
                .collect();
            // A seat at a time: its after-images, its body (the untextured
            // half behind the textured one), then its ground shadow.
            let ghosts = &posed.battle_ghost_uploads;
            let ghost_rank = |k: usize| {
                let seat = ghosts[k].seat;
                let nth = ghosts[..k].iter().filter(|g| g.seat == seat).count();
                battle_ghost_link_rank(seat, nth)
            };
            for k in 0..ghosts.len() {
                textured[ghost_start + k] = ghost_rank(k);
            }
            for (&i, seat) in body_marks.iter().zip(body_seats.iter()) {
                textured[i] = battle_body_link_rank(seat, BodyLink::Body);
            }
            for (i, seat) in shadow_draws.zip(shadow_seats.iter()) {
                textured[i] = battle_body_link_rank(seat, BodyLink::Shadow);
            }
            // The pool's billboards are the first effect draw
            // (`FxFrame::push_draws`), and the frame's first links.
            if billboard_draw {
                textured[fx_start.0] = Link::Pool.rank();
            }
            let mut color: Vec<u32> = (0..color_draws.len())
                .map(|i| rank(i, stage.1, fx_start.1))
                .collect();
            for (&i, seat) in color_body_marks.iter().zip(color_body_seats.iter()) {
                color[i] = battle_body_link_rank(seat, BodyLink::Body);
            }
            for &(i, k) in &color_ghost_marks {
                color[i] = ghost_rank(k);
            }
            r.set_draw_link_rank(textured, color);
        }
        // The buffers back for the next frame's marks, on every frame: one
        // that draws by depth stages no ranks and fills them all the same.
        self.exact_scratch.borrow_mut().link_marks = (link_rank_marks, color_link_rank_marks);
        let scene = RenderScene {
            vram,
            draws: &draws,
            color_draws: &color_draws,
            // Effect outlines share the billboards' `fx_cam` (the two
            // sources are mutually exclusive, and off the battle stage
            // `fx_cam == cam`, so the slot-4 inspection lines are unaffected).
            overlay_lines: fx
                .world_map_slot4_lines
                .as_ref()
                .or(fx.effect_lines.as_ref())
                .map(|m| (m, fx_cam)),
            overlay_sprites: sprites_slot_1,
            overlay_sprites_2: sprites_slot_2,
            overlay_text: Some(&overlay),
            overlay_chrome: chrome_overlay
                .as_ref()
                .filter(|_| !chrome_draw_vec.is_empty()),
            clear_color: scene_clear,
        };
        legaia_engine_render::profile::mark("drawlist");
        // On the frame the transition arms, land the field frame in the
        // software VRAM the intro strips texture themselves with, and draw
        // the rest of this frame against that page. Retail gets it for
        // free - on the console the framebuffer *is* VRAM, and the intro
        // copies the displayed frame. The port's equivalent is the frame
        // this host presents: the scene with every screen layer composited
        // (the fog-pool particles, the drop shadows, the attached-light
        // pools, the fades) and every enhancement pass the scene target runs
        // (enhanced lighting and its time of day, the volumetric fog, the
        // occlusion fade, the glow). Only the transition's own primitives
        // are left out of the capture - they are what the capture feeds,
        // not what the player was looking at. So the screen layers are
        // composed once without them, and that target is the one read back.
        // Capturing the bare `Scene` here dropped every composited layer.
        let intro_picture = self.session.host.world.intro_picture();
        // The frame the display holds is the last of the lead's; an encounter
        // with no lead holds the window's first.
        let keep = match intro_picture {
            IntroPicture::Keep => true,
            IntroPicture::Held => self.intro_held.is_none(),
            _ => false,
        };
        let capture_frame = keep || battle_intro.as_ref().is_some_and(|i| i.needs_capture());
        let capture_layers = capture_frame.then(|| {
            self.build_screen_prims(
                Vec::new(),
                field_fog_prims.clone(),
                move_strip_prims.clone(),
                slot_prims.clone(),
                fishing_line_prims.clone(),
                fx_cam,
            )
        });
        let (screen_prims, light_prims) = self.build_screen_prims(
            battle_intro_prims,
            field_fog_prims,
            move_strip_prims,
            slot_prims,
            fishing_line_prims,
            fx_cam,
        );
        if let Some(mut out) = prim_census.take()
            && let Some(path) = super::redraw_gpu_cost::battle_prims_diag_path()
        {
            super::redraw_gpu_cost::battle_prim_census_screen(
                &mut out,
                &[&screen_prims, &light_prims],
            );
            let _ = std::fs::write(
                super::redraw_gpu_cost::battle_prims_diag_file(path, self.tick_no),
                out,
            );
        }
        if let Some(c) = gpu_cost.as_mut() {
            if self.session.host.world.mode == SceneMode::Battle {
                c.add_battle_clear();
            }
            let rain = self.session.host.world.module_rain_lines();
            super::redraw_gpu_cost::price_screen_prims(c, [&screen_prims, &light_prims], rain);
        }
        let capture_target = || {
            capture_layers
                .as_ref()
                .map(|(over, under)| present_target(&scene, over, under))
                .unwrap_or(RenderTarget::Scene(&scene))
        };
        if keep {
            match r.capture_view_rgba(capture_target()) {
                Ok(held) => self.intro_held = Some(held),
                Err(e) => log::error!("play-window: intro frame: {e:#}"),
            }
        }
        // Decided ahead of the styles' own capture: the frame that takes it is
        // still the field's until the style has drawn.
        // The settings panel and the pause notice stand over the held picture
        // for as long as the player likes, so those frames are drawn, and one
        // more to take them off it again.
        let covered = self.hotkey_help || self.focus_paused;
        let uncovered = std::mem::replace(&mut self.intro_held_covered, covered);
        let hold_picture = !keep
            && !covered
            && !uncovered
            && self.intro_held.is_some()
            && self.may_hold_frame()
            && match intro_picture {
                IntroPicture::Held => true,
                IntroPicture::Style => battle_intro.as_ref().is_none_or(|i| i.field_held()),
                _ => false,
            };
        let held_page = battle_intro
            .as_ref()
            .filter(|i| i.needs_capture())
            .and_then(|_| self.intro_held.clone());
        if let Some(v) = Self::capture_battle_intro_frame(
            battle_intro.as_mut(),
            r,
            capture_target(),
            self.cpu_vram_base.as_ref(),
            held_page,
        ) {
            // Keep the captured page GPU-resident for the whole
            // transition: the capture is a one-shot, but every
            // transition frame's primitives sample it (the curtain
            // strips, and the tile shatter's pages + shade page).
            self.battle_intro_vram = Some(v);
        }
        let scene = match (battle_intro.as_ref(), self.battle_intro_vram.as_ref()) {
            (Some(i), Some(v)) if !i.field_held() => RenderScene { vram: v, ..scene },
            _ => scene,
        };
        // A field-VM `43 12` copy that reads the display framebuffer
        // (the ending vignettes' photo grab into `(512, 0)`) waits for
        // this frame: land it in the CPU VRAM's display page, and the
        // next drain (`apply_world_clut_fx`) runs the copy. Shared
        // handshake `World::framebuffer_grab_pending`; the browser page
        // lands its own frame through `play_land_frame_grab`. Retail's
        // copy reads the displayed framebuffer, so what lands is the frame
        // this redraw presents - its screen layers and every enhancement
        // pass included - not the bare 3D pass.
        self.arm_frame_persist(r);
        if self.session.host.world.framebuffer_grab_pending()
            && let Some(base) = self.cpu_vram_base.as_mut()
        {
            match r.capture_scene_rgba(present_target(&scene, &screen_prims, &light_prims)) {
                Ok(img) => {
                    legaia_render_kernels::vram_capture::land_display_frame(
                        &img.rgba, img.width, img.height, base,
                    );
                    self.session.host.world.land_framebuffer();
                }
                Err(e) => log::error!("play-window: framebuffer grab: {e:#}"),
            }
        }
        let target = |scene| present_target(scene, &screen_prims, &light_prims);
        redraw_present::write_sweep_trace(
            self.screenshot.as_ref(),
            self.tick_no,
            self.sweep_next_tick,
            &self.session,
            &self.menu_runtime,
        );
        redraw_present::write_sweep_hud_glide(
            self.screenshot.as_ref(),
            self.tick_no,
            self.sweep_next_tick,
            &self.session,
        );
        self.record_capture_audio();
        redraw_present::capture_sweep_frame(
            r,
            &|| target(&scene),
            self.screenshot.as_ref(),
            self.tick_no,
            &mut self.sweep_next_tick,
            self.sweep_view,
        );
        // `Print Screen`: the frame this redraw presents, every layer and
        // enhancement included, into the player's pictures folder.
        if std::mem::take(&mut self.player_shot_pending) {
            let text = match r.capture_rgba_settled(&|| target(&scene)) {
                Ok(img) => {
                    let scene_name = self
                        .session
                        .host
                        .scene
                        .as_ref()
                        .map(|s| s.name.clone())
                        .unwrap_or_default();
                    match crate::window::player_screenshot::save(&img, &scene_name) {
                        Ok(path) => format!("Screenshot saved: {}", path.display()),
                        Err(e) => format!("Screenshot failed: {e:#}"),
                    }
                }
                Err(e) => format!("Screenshot failed: {e:#}"),
            };
            log::info!("{text}");
            self.notice = Some((text, std::time::Instant::now()));
        }
        #[cfg(feature = "test-control")]
        if std::mem::take(&mut self.control.shot_asked) {
            *self.control.shot.borrow_mut() = Some(r.capture_rgba_settled(&|| target(&scene)));
        }
        if hold_picture {
            self.hold_presented_frame();
        } else {
            self.present_frame(r, &scene, &screen_prims, &light_prims);
        }
        if let Some(c) = gpu_cost {
            self.note_battle_gpu_cost(c);
        }
    }
}

/// `LEGAIA_SSAO_VIEW=1`: draw the SSAO term alone. Read once.
fn ssao_debug_view() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("LEGAIA_SSAO_VIEW").is_some_and(|v| v != "0"))
}

/// `LEGAIA_SSAO_TUNE=radius,bias,intensity,power,min_ao`: replace the SSAO
/// response's first five constants (a tuning knob; the shipped values are
/// `legaia_render_kernels::ssao`'s). Read once.
fn ssao_tuning() -> Option<legaia_render_kernels::ssao::SsaoParams> {
    static P: std::sync::OnceLock<Option<legaia_render_kernels::ssao::SsaoParams>> =
        std::sync::OnceLock::new();
    *P.get_or_init(|| {
        let v: Vec<f32> = std::env::var("LEGAIA_SSAO_TUNE")
            .ok()?
            .split(',')
            .map(|x| x.trim().parse().ok())
            .collect::<Option<_>>()?;
        let mut p = legaia_render_kernels::ssao::SsaoParams::default();
        for (dst, src) in [
            &mut p.radius,
            &mut p.bias,
            &mut p.intensity,
            &mut p.power,
            &mut p.min_ao,
        ]
        .into_iter()
        .zip(v)
        {
            *dst = src;
        }
        Some(p)
    })
}
