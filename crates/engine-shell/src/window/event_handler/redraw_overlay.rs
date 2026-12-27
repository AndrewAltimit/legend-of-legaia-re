//! The redraw's 2D and effect layers: the HUD text and the sprite-overlay
//! draw lists (boot screens, menu chrome, the field and battle HUDs, the
//! caption), the frame's clear colour, the 3D effect meshes, and the
//! screen-space primitive lists composited over the scene.

use super::super::*;
use super::redraw_draws::SeatSet;
use super::redraw_passes::CutsceneCam;

/// The frame's text and sprite-overlay draw lists, owned by the frame.
pub(in crate::window) struct OverlayDraws {
    /// The glyph layer.
    pub hud: Vec<TextDraw>,
    pub logo_draw_vec: Vec<legaia_engine_ui::SpriteDraw>,
    /// The logo slot's blend spans: PROKION's exit wash.
    pub logo_blend: Vec<legaia_engine_render::OverlayBlendSpan>,
    pub title_draw_vec: Vec<legaia_engine_ui::SpriteDraw>,
    pub menu_glyph_draw_vec: Vec<legaia_engine_ui::SpriteDraw>,
    pub muscle_hub_draw_vec: Vec<legaia_engine_ui::SpriteDraw>,
    pub muscle_hub_blend: Vec<legaia_engine_render::OverlayBlendSpan>,
    /// The system-UI atlas slot: the field party HUD, save / menu / dialog /
    /// shop / name-entry / battle chrome.
    pub save_chrome_draw_vec: Vec<legaia_engine_ui::SpriteDraw>,
    pub save_chrome_blend: Vec<legaia_engine_render::OverlayBlendSpan>,
    /// The window's chrome when it draws light, from its own atlas; empty
    /// when it rides the glyph layer.
    pub chrome_draw_vec: Vec<TextDraw>,
}

/// The frame's effect meshes (built and uploaded here, drawn in the scene
/// pass) and the cameras they ride.
pub(super) struct FxFrame {
    /// The battle FX camera (`cam` with the stage scale composed), `cam`
    /// itself off the battle stage.
    pub fx_cam: Mat4,
    pub effect_billboard: Option<UploadedVramMesh>,
    /// The billboard mesh's clip matrix: `fx_cam`, or under the eye-space
    /// probe its projection alone over the quads' eye-space corners.
    pub effect_billboard_mvp: Mat4,
    pub effect_lines: Option<legaia_engine_render::UploadedLines>,
    pub world_map_slot4_lines: Option<legaia_engine_render::UploadedLines>,
    pub effect_model_draws: Vec<(UploadedVramMesh, Mat4)>,
    /// The summon / move-FX parts, then the draw-kind-4 nodes and the
    /// battle ground shadows (a single-sided node's back faces already
    /// dropped, `effect_draws::retail_front_faces`), drawn both-sided.
    /// Each with its clip matrix (`fx_cam` times its model, or under the
    /// eye-space probe the projection alone over eye-space corners) and its
    /// `DRAW_ORDER_*` word.
    pub summon_part_draws: Vec<(UploadedVramMesh, Mat4, u8)>,
    /// The casters of the battle ground shadows, which are
    /// [`Self::summon_part_draws`]' last entries, one a seat in slot order.
    pub shadow_seats: SeatSet,
    /// The field move-VM parts, each with its colour word's double-sided bit
    /// (`ColourWord::double_sided`) and `DRAW_ORDER_*` word.
    pub field_fx_draws: Vec<(UploadedVramMesh, Mat4, bool, u8)>,
    /// The field move-VM parts' untextured prims, each with the same two
    /// bits.
    pub field_fx_color_draws: Vec<(UploadedColorMesh, Mat4, bool, u8)>,
}

impl FxFrame {
    /// Append the effect meshes to the scene's textured draws, in the order
    /// the passes run: billboards, effect models, summon parts, field FX
    /// parts. The move-FX streak is a screen primitive
    /// (`engine-screens::battle_fx`), not a scene draw. A field part whose
    /// colour word carries the double-sided bit takes a both-sided `NCLIP`
    /// mark in `nclip_marks`: the prim dispatcher `FUN_80043390` lowers its
    /// winding mask for that word (`0x80043520..0x80043540`), so the field
    /// pass's back-face cull never drops its packets.
    ///
    /// Returns the textured draws that are battle ground shadows, by index.
    pub(super) fn push_draws<'x>(
        &'x self,
        draws: &mut Vec<SceneDraw<'x>>,
        nclip_marks: &mut Vec<(usize, u32)>,
        color_draws: &mut Vec<ColorSceneDraw<'x>>,
        color_nclip_marks: &mut Vec<(usize, u32)>,
        order_marks: &mut Vec<(usize, u8)>,
        color_order_marks: &mut Vec<(usize, u8)>,
    ) -> std::ops::Range<usize> {
        let fx_cam = self.fx_cam;
        let effect_billboard = &self.effect_billboard;
        let effect_model_draws = &self.effect_model_draws;
        let summon_part_draws = &self.summon_part_draws;
        let field_fx_draws = &self.field_fx_draws;
        if let Some(mesh) = effect_billboard.as_ref() {
            draws.push(SceneDraw {
                mesh,
                mvp: self.effect_billboard_mvp,
                cue: None,
            });
        }
        for (mesh, model) in effect_model_draws {
            draws.push(SceneDraw {
                mesh,
                mvp: fx_cam * *model,
                cue: None,
            });
        }
        // Every one of these already holds only the faces retail draws: a
        // single-sided part or node lost its back faces on the CPU
        // (`effect_draws::retail_front_faces`), and a double-sided word
        // (`0x08000000`) culls nothing (`FUN_80043390` lowers its `NCLIP`
        // mask for that word, `0x80043520..0x80043540`). So none takes the
        // field pass's winding cull, which would judge a double-sided node
        // by its winding.
        // A part whose colour word links its primitives at their farthest
        // corner, or whose `+0x10` links it ten buckets nearer, takes that
        // order word (`fx_part_order`); it reads only in PSX mode, where the battle and field draws sort by link.
        for (mesh, mvp, order) in summon_part_draws {
            nclip_marks.push((draws.len(), 0));
            if *order != 0 {
                order_marks.push((draws.len(), *order));
            }
            draws.push(SceneDraw {
                mesh,
                mvp: *mvp,
                cue: None,
            });
        }
        let shadows = draws.len() - self.shadow_seats.len()..draws.len();
        for (mesh, model, double_sided, order) in field_fx_draws {
            if *double_sided {
                nclip_marks.push((draws.len(), 0));
            }
            if *order != 0 {
                order_marks.push((draws.len(), *order));
            }
            draws.push(SceneDraw {
                mesh,
                mvp: fx_cam * *model,
                cue: None,
            });
        }
        for (mesh, model, double_sided, order) in &self.field_fx_color_draws {
            if *double_sided {
                color_nclip_marks.push((color_draws.len(), 0));
            }
            if *order != 0 {
                color_order_marks.push((color_draws.len(), *order));
            }
            color_draws.push(ColorSceneDraw {
                mesh,
                mvp: fx_cam * *model,
                cue: None,
            });
        }
        shadows
    }
}

impl PlayWindowApp {
    /// The frame's text layer and sprite-overlay draw lists.
    pub(in crate::window) fn build_overlay_draws(&self, w: u32, h: u32, cam: Mat4) -> OverlayDraws {
        // Retail's field party-status readout - name / LV / HP / MP per
        // present member over a translucent plate, top-left of every
        // walkable frame. Two halves: the plate + label / numeral cells
        // sample the system-UI atlas and ride the sprite slot below, the
        // names ride the glyph layer here.
        let mut field_hud_draws = self.field_party_hud_draws(w, h);
        {
            // The widescreen UI layout (`legaia_engine_ui::ui_layout`): the
            // party readout's plates and names move as one family.
            use legaia_engine_ui::ui_layout::UiGroup;
            let f = &mut field_hud_draws;
            self.apply_ui_layout(UiGroup::FieldHud, w, h, &mut [&mut f.sprites, &mut f.text]);
        }
        // The shop-family overlay (shop / prize / inn / banners), built
        // once and read by both the text pass and the chrome sprite pass.
        let screens = self.shop_overlay_frame(w, h);
        // The fishing venue's screens, built once a frame (texts and panels
        // from one composition) and read by both passes, like the shop
        // overlay above.
        // The how-to dance's lesson is the same kind of screen.
        let venue = match self.session.host.world.mode {
            SceneMode::Fishing => Some(legaia_engine_screens::fishing_venue_screen(
                &self.session.host.world,
                &self.font,
                self.save_menu.is_some(),
            )),
            SceneMode::Dance => Some(legaia_engine_screens::minigame_hud::dance_lesson_screen(
                &self.session.host.world.minigames,
                &self.font,
                self.save_menu.is_some(),
            )),
            _ => None,
        };
        let (mut hud, hud_groups) = self.build_hud(w, h, &screens, venue.as_ref());
        // The pause menu's text comes unclipped (it is the whole list while
        // the menu is up): the UI layout measures its windows whole, then
        // nothing past the stage shows.
        let pause_menu_up = matches!(self.boot_ui, BootUiState::FieldMenu { .. });
        let menu_text_whole: Vec<legaia_engine_ui::TextDraw> = if pause_menu_up {
            let whole = hud.clone();
            let owners = (self.pause_text_carry.borrow())
                .owners(hud_groups.menu.start, &self.menu_ctx(w, h).rects);
            self.clip_pause_menu_to_stage(&mut hud, &owners, w, h);
            whole
        } else {
            Vec::new()
        };
        hud.extend(field_hud_draws.text.iter().copied());
        // Post-battle spoils panel. The XP / gold / drops a victory
        // credits used to land with no on-screen acknowledgement at all
        // (`World::battle.last_rewards` had no reader outside its own
        // declaration); this is the shared `engine-ui` builder both hosts
        // draw. Suppressed while a boot-UI panel owns the frame.
        let mut spoils_range = 0..0;
        if !self.boot_ui.is_active() {
            let start = hud.len();
            hud.extend(self.battle_spoils_draws(w, h));
            spoils_range = start..hud.len();
            hud.extend(self.encounter_hint_draws(w, h));
            // The field overlay's passive-ability badge column, floated
            // over the player's head (`FUN_801d095c`). Shares the scene
            // camera with everything else this frame; the browser play
            // page draws the same list off the same World seat.
            hud.extend(self.passive_hud_draws(cam, w, h));
            // The battle value readout's **font fallback**, for the
            // frames before the battle VRAM makes retail's numeral sheet
            // resident. The browser play page has had one since its own
            // prim pass landed; this host drew nothing at all in that
            // window, so the same fight opened with numbers in the tab
            // and none in the window. Mutually exclusive with
            // `battle_value_readout_prims` by construction - each checks
            // the same `battle_vram` residency, opposite ways.
            hud.extend(self.battle_value_readout_draws(cam, w, h));
        }
        // The window's own chrome (quit prompt, hotkey notice, hotkey help)
        // last, so nothing in the text layer covers it.
        let mut chrome_draw_vec = self.window_chrome_draws(w, h);
        if self.chrome_dark || self.chrome_atlas.is_none() {
            hud.append(&mut chrome_draw_vec);
        }

        // Boot-phase sprite overlay: alternates between the
        // publisher-logos atlas (during PublisherLogos) and
        // the title-screen atlas (during Title). PROKION/SCEA
        // are vertically-packed sprite atlases -
        // `publisher_logo_sprite_draws` unfolds them into N
        // side-by-side strips; Contrail/WARNING + the title
        // TIM produce a single quad each.
        let (logo_draw_vec, logo_blend) = self.publisher_logo_sprite_draws(w, h);
        let title_draw_vec = self.title_screen_sprite_draws(w, h);
        let menu_glyph_draw_vec = self.title_menu_glyph_sprite_draws(w, h);
        // Muscle Dome hub screens (intro card / ROUND banner / INTERVAL +
        // score tally), placed by the shared `muscle_dome_hud` emitters.
        // Rides sprite slot 1: the boot-UI overlays that own it are all
        // inactive while a dome leg or its between-legs beat is up.
        let (muscle_hub_draw_vec, muscle_hub_blend) = self.muscle_hub_sprite_draws(w, h);
        // Slot-2 chrome samples the resident system-UI atlas.
        // Save-select pills/panel and the field-menu window
        // frame are mutually-exclusive boot states, so both
        // share this one vec (the field-menu frame draws
        // behind its text, which is emitted in the text layer).
        // The field party HUD leads this vec so its translucent plate
        // lands under its own label / numeral cells - within one overlay
        // the draw order is the vec order. It is suppressed whenever any
        // other surface that samples this atlas is up, so there is no
        // contention with the chrome appended after it.
        let mut save_chrome_draw_vec = field_hud_draws.sprites;
        // The save screen's subtractive darkening under its active panel
        // (`SaveScreenDarken`): one `B - F` draw inside this overlay, so
        // everything before it in the vec is darkened and the panel after
        // it is not - the same split the browser play page makes.
        let mut save_chrome_blend = Vec::new();
        // The pause menu's Save / Load screen's sprites in the vec, for the
        // menu's rules while windows slide to or from it.
        let mut save_span = 0..0;
        // The pause menu's own chrome: on the Save screen's settled frames
        // (and a press frame whose menu windows are not on the walker's list
        // yet) it places with the Save screen, as the page places its one
        // list.
        let mut menu_chrome = self.field_menu_chrome_sprite_draws(w, h);
        let menu_chrome_whole = menu_chrome.clone();
        let chrome_owners =
            (self.pause_sprite_carry.borrow()).owners(0, &self.menu_ctx(w, h).rects);
        self.clip_pause_menu_to_stage(&mut menu_chrome, &chrome_owners, w, h);
        {
            let base = save_chrome_draw_vec.len() as u32;
            let (mut save_sprites, darken) = self.save_select_chrome_sprite_draws(w, h);
            // Nothing of the pause menu's Save screen past the frame (a box
            // sliding in from the side), as its texts and the page's one
            // list are clipped; the title's Continue screen is the stage.
            if self.pause_save_screen_up() {
                let (origin, scale) = self.save_select_stage(w, h);
                legaia_engine_ui::pause_menu::clip_to_stage_and_sides(
                    &mut save_sprites,
                    origin,
                    scale,
                    &self.menu_ctx(w, h).rects,
                    self.save_screen_side_room(w, h),
                );
            }
            // The pause menu's Save / Load screen and the title's Continue
            // placed whole by the UI layout (`UiGroup::Save`); the title art
            // behind the Continue keeps the stage.
            if (self.pause_save_screen_up() || self.title_continue_up())
                && !hud_groups.save.is_empty()
            {
                let before: Vec<_> = save_sprites.iter().map(|d| d.dst).collect();
                self.apply_ui_layout(
                    legaia_engine_ui::ui_layout::UiGroup::Save,
                    w,
                    h,
                    &mut [
                        &mut save_sprites,
                        &mut menu_chrome,
                        &mut hud[hud_groups.save.clone()],
                    ],
                );
                // The darkening quad is the stage's (a backdrop the layout
                // leaves): once the panels it darkens have grown past the
                // stage it takes the whole surface, as the page's canvas-wide
                // subtract does.
                let moved = save_sprites.iter().zip(&before).any(|(d, b)| d.dst != *b);
                if let (true, Some(i)) = (moved, darken)
                    && let Some(d) = save_sprites.get_mut(i)
                {
                    d.dst = (0, 0, w, h);
                }
            }
            if let Some(i) = darken {
                save_chrome_blend.push(legaia_engine_render::OverlayBlendSpan {
                    start: base + i as u32,
                    count: 1,
                    abr: 2,
                });
            }
            if self.pause_save_screen_up() {
                save_span = base as usize..base as usize + save_sprites.len();
            }
            save_chrome_draw_vec.extend(save_sprites);
        }
        // The post-battle report's two framed windows (level-up above,
        // spoils below). Same atlas, and mutually exclusive with the
        // boot/menu chrome.
        let mut spoils_chrome = if self.boot_ui.is_active() {
            Vec::new()
        } else {
            self.battle_spoils_chrome_sprite_draws(w, h)
        };
        // The run rules screens' windows (the New Game rules, the Boss Rush
        // intermission and result): boot states of their own, so nothing
        // above shares the frame with them.
        let run_rules_chrome = self.run_rules_chrome_sprite_draws(w, h);
        // Dialog-window chrome (gradient fill + gold frame + hand
        // cursors) shares the system-UI atlas slot; a dialog box
        // and the boot/menu chrome are mutually exclusive states.
        let (mut dialog_chrome, dialog_glides) = self.dialog_chrome_sprite_draws(w, h);
        // The fishing venue's panels (the hub menu, the tackle list, the
        // no-lure line, the prize list and its two dialogs) in the class-0
        // frame of style 0x44, and their hand cursors, under the text layer
        // that draws their text.
        let venue_chrome = match (self.save_menu.as_ref(), venue.as_ref()) {
            (Some(menu), Some(venue)) => {
                legaia_engine_screens::venue_chrome_sprites(&venue.chrome, &menu.rects, w, h)
            }
            _ => Vec::new(),
        };
        // Name-entry window chrome (grid + name-field filigree
        // windows + hand cursor) shares the same atlas slot.
        let name_entry_chrome = self.name_entry_chrome_sprite_draws(w, h);
        // Battle HUD chrome (party-strip + plaque lozenges and the
        // gold HP / green MP label cells) comes out of the same
        // atlas; battle and the boot/menu chrome never coexist. Drawn
        // first of the three battle surfaces so the prompt box and the
        // command chips below layer over the readout, not under it.
        // The tutorial's prompt box and the arts entry's chrome ride the same
        // list, and the glides and the pieces' runs come off the same build.
        let mut battle = self.battle_sprite_layer(w, h);
        // The widescreen UI layout (`legaia_engine_ui::ui_layout`): each
        // family's texts and chrome placed together, so a window's frame and
        // its glyphs move as one element. *Original* leaves every list as
        // the builders made it.
        {
            use legaia_engine_ui::ui_layout::UiGroup;
            let (battle_text, rest) = hud.split_at_mut(hud_groups.battle.end);
            let battle_text = &mut battle_text[hud_groups.battle.clone()];
            let _ = rest;
            self.apply_ui_layout_glides(
                UiGroup::Battle,
                w,
                h,
                &mut [&mut battle.sprites, battle_text],
                &battle.glides,
            );
            // The glides retail steps once a battle pass, on the phase the
            // smooth battle camera draws the fight at.
            self.hud_present.borrow_mut().draw(
                legaia_engine_battle_hud::command_glide_frame(&self.session.host.world),
                self.session.host.world.battle_draw_lag(),
                (w, h),
                (&mut battle.sprites, &battle.runs),
                (battle_text, &hud_groups.battle_runs),
            );
            // Where two pieces cross, the lower key stands on top, words and
            // plate (`legaia_engine_ui::hud_stack`).
            legaia_engine_ui::hud_stack::stack(
                &mut battle.sprites,
                &battle.runs,
                battle_text,
                &hud_groups.battle_runs,
            );
            // The post-battle report's framed windows place like dialogue
            // windows: centred, grown from the nearer edge.
            self.apply_ui_layout(
                UiGroup::Dialogue,
                w,
                h,
                &mut [&mut spoils_chrome, &mut hud[spoils_range.clone()]],
            );
            // The map display's labels are projected, not windows: left
            // where they are drawn (`field_messages::layout_leaves`).
            if !legaia_engine_screens::field_messages::layout_leaves(&self.session.host.world) {
                self.apply_ui_layout_glides(
                    UiGroup::Dialogue,
                    w,
                    h,
                    &mut [&mut dialog_chrome, &mut hud[hud_groups.dialogue.clone()]],
                    &dialog_glides,
                );
            }
            // The pause menu by window: its open windows off the menu window
            // table, so a window's pieces and glyphs move together.
            if hud_groups.save.is_empty()
                && (!hud_groups.menu.is_empty() || !menu_chrome.is_empty())
            {
                let windows = self.pause_menu_windows(w, h);
                // The Save screen coming in while the menu's windows slide
                // out: its sprites and its texts (the new screen's, after
                // the carried ones in the menu range) placed by the Save
                // group's rule, as the settled screen is. Placed by the
                // menu's rules, its tab, bar and pills stood where the
                // columns put them and jumped to the composition's place
                // as the slide ended, and the screen's pieces sliding in
                // from past the stage dropped the menu's scale for a frame.
                let text_carried = self.pause_text_carry.borrow().carried();
                let menu_range = hud_groups.menu.clone();
                // A press frame's list is the screen the press left, whole.
                let held = self.pause_text_carry.borrow().held_press_frame();
                let save_texts_at = if self.pause_save_screen_up() && !held {
                    (menu_range.start + text_carried).min(menu_range.end)
                } else {
                    menu_range.end
                };
                if self.pause_save_screen_up() {
                    self.apply_ui_layout(
                        UiGroup::Save,
                        w,
                        h,
                        &mut [
                            &mut save_chrome_draw_vec[save_span.clone()],
                            &mut hud[save_texts_at..menu_range.end],
                        ],
                    );
                }
                let menu_texts = menu_range.start..save_texts_at;
                // Measured whole, the screen a press left named: it leads
                // each carry's list (`PauseScreenCarry::carried`).
                let text_whole = menu_text_whole.get(menu_texts.clone()).unwrap_or_default();
                let leaving = [
                    0..self.pause_sprite_carry.borrow().carried(),
                    0..text_carried,
                ];
                let staying = self.pause_sprite_carry.borrow().staying().to_vec();
                let sprite_modals = self.pause_sprite_carry.borrow().modals().to_vec();
                let text_modals = self.pause_text_carry.borrow().modals().to_vec();
                let text_owners =
                    (self.pause_text_carry.borrow()).owners(0, &self.menu_ctx(w, h).rects);
                self.apply_ui_layout_windows_measured(
                    UiGroup::Menu,
                    w,
                    h,
                    &mut [&mut menu_chrome, &mut hud[menu_texts.clone()]],
                    legaia_engine_ui::ui_layout::Measure {
                        unclipped: &[&menu_chrome_whole, text_whole],
                        leaving: &leaving,
                        staying: &staying,
                        modals: &[&sprite_modals, &text_modals],
                        owners: &[&chrome_owners, &text_owners],
                    },
                    &windows,
                );
                // Windows cover one another where the layout put them.
                let (sprite_c, text_c) = (
                    self.pause_sprite_carry.borrow(),
                    self.pause_text_carry.borrow(),
                );
                let (sprite_ids, frames) = sprite_c.placed_windows();
                let (text_ids, _) = text_c.placed_windows();
                // The Save screen coming in stands under the menu's windows
                // sliding out, as its sprites do (they draw before the
                // menu's chrome); its texts, drawn after every sprite, are
                // cut where those windows were placed.
                let (menu_part, save_part) = hud[menu_range.start..menu_range.end]
                    .split_at_mut(save_texts_at - menu_range.start);
                let save_before = save_part.to_vec();
                let under_all =
                    vec![Some(legaia_engine_ui::pause_menu::UNDER_EVERY_WINDOW); save_part.len()];
                let parts = legaia_engine_ui::pause_menu::occlude_placed(
                    &mut [
                        legaia_engine_ui::pause_menu::PlacedList {
                            placed: &mut menu_chrome,
                            before: &menu_chrome_whole,
                            at: 0,
                            ids: sprite_ids,
                            sprites: true,
                        },
                        legaia_engine_ui::pause_menu::PlacedList {
                            placed: menu_part,
                            before: text_whole,
                            at: 0,
                            ids: text_ids,
                            sprites: false,
                        },
                        legaia_engine_ui::pause_menu::PlacedList {
                            placed: save_part,
                            before: &save_before,
                            at: 0,
                            ids: &under_all,
                            sprites: false,
                        },
                    ],
                    frames,
                );
                hud.extend(parts);
            }
        }
        save_chrome_draw_vec.extend(spoils_chrome);
        save_chrome_draw_vec.extend(menu_chrome);
        save_chrome_draw_vec.extend(run_rules_chrome);
        // The shop-family overlay's sprites: the gold shop / prize
        // exchange window frames and atlas markers, and the fallback
        // panel's gold frame - the same frame `build_hud` drew the texts
        // of.
        // The shop family by window, as the pause menu (its windows abut).
        let mut shop_sprites = screens.sprites;
        let parts = self.apply_ui_layout_shop(
            (w, h),
            &mut shop_sprites,
            &mut hud[hud_groups.shop.clone()],
            &screens.windows,
            &screens.stacking,
        );
        hud.extend(parts);
        save_chrome_draw_vec.extend(shop_sprites);
        // The end-of-game records screen's icons, under its texts.
        save_chrome_draw_vec.extend(legaia_engine_screens::field_screens::field_window_sprites(
            &self.session.host.world,
            self.save_menu.as_ref().map(|a| &a.rects),
            w,
            h,
        ));
        save_chrome_draw_vec.extend(dialog_chrome);
        save_chrome_draw_vec.extend(venue_chrome);
        save_chrome_draw_vec.extend(name_entry_chrome);
        save_chrome_draw_vec.extend(battle.sprites);
        // The cast speed controls' hint, placed like a message window: at
        // the foot of the frame, whatever the layout (the page's call too).
        if let Some(hint) = self.session.cast_pace().hint() {
            let label = |b: &str| self.mapping.prompt_label(b, self.last_pad);
            let mut line = legaia_engine_screens::cast_pace_hint::cast_pace_hint_draws(
                &self.font,
                &self.session.host.world,
                &hint,
                label("Cross").as_deref(),
                label("Triangle").as_deref(),
                w,
                h,
            );
            self.apply_ui_layout(
                legaia_engine_ui::ui_layout::UiGroup::Dialogue,
                w,
                h,
                &mut [&mut line],
            );
            hud.extend(line);
        }
        OverlayDraws {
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
        }
    }

    /// The frame's clear colour.
    pub(super) fn frame_clear_color(&self, game_over_hold: bool) -> Option<[f32; 4]> {
        // `LEGAIA_DIAG_CLEAR_RGB=<rrggbb>`: a colour no scene holds, so a
        // capture shows which pixels nothing draws to.
        static MARK: std::sync::OnceLock<Option<[f32; 4]>> = std::sync::OnceLock::new();
        if let Some(mark) = *MARK.get_or_init(|| {
            let v = std::env::var("LEGAIA_DIAG_CLEAR_RGB").ok()?;
            let v = u32::from_str_radix(&v, 16).ok()?;
            let c = |shift: u32| ((v >> shift) & 0xFF) as f32 / 255.0;
            Some([c(16), c(8), c(0), 1.0])
        }) {
            return Some(mark);
        }
        // The clear colour is the shared engine-ui selector on every
        // frame, the one the browser play page reads too: retail black for
        // the boot UI, field / cutscene frames and stage battles alike
        // (a roofless stage shell shows black above it, as retail's
        // does). Passing it only for the boot UI and a
        // stage battle left every other frame on the renderer's own
        // fallback navy, a colour neither retail nor the page draws.
        let stage_battle =
            self.session.host.world.mode == SceneMode::Battle && self.battle_stage_mesh.is_some();
        // The dark round Rim Elm's tree pit, on a view that sees past its skirt.
        if !self.retail_session()
            && !(self.win.renderer.as_ref()).is_some_and(|r| r.psx_mode())
            && let Some(dark) = legaia_engine_world_views::field_view_window::pit_clear(
                &self.session.host.world,
                &self.session.camera,
                self.view_widen(),
            )
        {
            return Some(dark);
        }
        Some(legaia_engine_screens::field_frame::frame_clear_color(
            &self.session.host.world,
            self.boot_ui.is_active() && !game_over_hold,
            &self.menu_runtime,
            stage_battle,
        ))
    }

    /// Build and upload the frame's effect meshes: the effect-pool
    /// billboards, the world map's slot-4 wireframe, the `etmd` effect
    /// models, the summon / move-FX scene-graph parts, the field move-VM
    /// parts and the move-FX afterimage streak.
    pub(super) fn build_fx_frame(
        &self,
        r: &legaia_engine_render::Renderer,
        cam: Mat4,
        in_world_map: bool,
        cutscene_cam: Option<CutsceneCam>,
    ) -> FxFrame {
        // FX model matrices pair with the active render frame (battle
        // cameras carry no world negation, so battle models keep the
        // per-model Y-flip; the field cameras compose FIELD_WORLD_FLIP) -
        // composed in `effect_draws`, the list both hosts draw.
        // Battle FX ride the actor camera composition (the retail
        // 4x world-scale base under the shared rotation) so
        // effects land on the scaled actor stage; field FX use
        // the field camera as-is.
        // The uniform scale `fx_cam` composes on top of `cam`. Effect
        // billboards need it separately from the matrix: retail forms a
        // sprite quad's corners in VIEW space, after the camera matrix has
        // scaled the centre (`FUN_800195a8` - the `MVMVA` transforms the
        // centre, the corner adds follow it, and the matrix is reset to
        // identity before the projection), so the half-extents must not go
        // through the 4x a second time. See
        // `legaia_render_kernels::effect_billboard`.
        // The scale is the battle mode's base matrix, stage or no stage: the
        // one decision both hosts take (`battle_fx::battle_world_scale`).
        let fx_scale =
            legaia_engine_session::battle_fx::battle_world_scale(&self.session.host.world);
        // The pond's own surface camera (`FishingScene::vp_raw`) draws the
        // venue; the effects on it (the lure rings, the catch bursts) share
        // that view. The field follow camera the world resolves under a
        // fishing session is a different projection.
        let fx_cam = if let Some(g) = self.fishing_gpu.as_ref() {
            g.mvp
        } else if fx_scale != 1.0 {
            cam * Mat4::from_scale(Vec3::splat(fx_scale))
        } else {
            cam
        };
        // Effect-pool billboards: bridge live effect child sprites
        // into the renderer as faithful camera-facing quads sized
        // and UV-addressed from the effect bundle's inline atlas
        // (`World::active_effect_sprites`). Each draws two ways: a
        // textured quad sampling the scene VRAM at the sprite's
        // atlas page/clut/uv (the retail FUN_801E0088 pass-2 path -
        // in battle the flame atlas + CLUT rows are resident via the
        // battle-entry blit, see `effect_billboard_mesh`), plus a
        // tinted outline through the Lines pipeline so the spawn
        // reads even where a sprite samples unloaded texels. See
        // docs/subsystems/effect-vm.md. The billboards ride `fx_cam`
        // like every other battle FX layer: in a stage-dome battle
        // the pool positions are actor-stage coordinates, so drawing
        // them under the unscaled `cam` landed each quad 4x too
        // small at the wrong stage position. The camera-facing basis
        // derives from the same matrix, so the quads face the camera
        // that actually draws them.
        let (effect_billboard, effect_lines, effect_billboard_mvp) =
            self.build_effect_billboards(r, fx_cam, fx_scale);
        self.diag_effect_billboards(fx_cam, fx_scale);
        let effect_billboard = if std::env::var_os("LEGAIA_DIAG_NOFX").is_some() {
            None
        } else {
            effect_billboard
        };
        // World-map overlay lines: only the env-gated slot-4 inspection
        // wireframe now. The entity and player markers draw as screen
        // primitives through the kernel the browser play page shares
        // (`world_map_marker_prims`, appended to `screen_prims` below).
        let world_map_slot4_lines = self.build_world_map_overlay_lines(r, in_world_map);
        // Effect 3D models (`etmd.dat`): spell effects like Tail
        // Fire are small Gouraud-shaded `etmd` meshes textured by
        // the resident `etim` texels, not billboards. Build a
        // per-frame VRAM mesh + transform for each live effect that
        // has a model assigned (same per-frame model-matrix
        // convention as `actor_model`). Held in a local Vec so the
        // meshes outlive the render borrow.
        // Effect 3D models (`etmd.dat` - spell effects like Tail Fire are
        // small Gouraud-shaded meshes textured by the resident `etim`
        // texels, not billboards), the move-VM scene-graph parts (summon,
        // battle move-FX), the draw-kind-4 nodes and the battle ground
        // shadows, and the field move-VM stager parts (op 0x34 sub 3,
        // resolved against the scene TMD pack). Held in local Vecs so the
        // meshes outlive the render borrow. The parts' `+0x52`
        // camera-relative bits resolve against the retail camera
        // (`FUN_8001CF50`); `None` under a host vantage.
        let part_cam = self.part_camera_pose(in_world_map, cutscene_cam);
        let (
            effect_model_draws,
            summon_part_draws,
            field_fx_draws,
            field_fx_color_draws,
            shadow_seats,
        ) = self.build_effect_draws(r, part_cam.as_ref(), fx_cam);
        FxFrame {
            fx_cam,
            effect_billboard,
            effect_billboard_mvp,
            effect_lines,
            world_map_slot4_lines,
            effect_model_draws,
            summon_part_draws,
            field_fx_draws,
            field_fx_color_draws,
            shadow_seats,
        }
    }

    /// The screen-space primitives composited over the scene: `.0` over the
    /// overlay text, `.1` under it (the field's ordering-table effects).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn build_screen_prims(
        &self,
        battle_intro_prims: Vec<legaia_render_kernels::screen_prim::ScreenPrim>,
        field_fog_prims: Vec<legaia_render_kernels::screen_prim::ScreenPrim>,
        move_strip_prims: Vec<legaia_render_kernels::screen_prim::ScreenPrim>,
        slot_prims: Vec<legaia_render_kernels::screen_prim::ScreenPrim>,
        fishing_line_prims: Vec<legaia_render_kernels::screen_prim::ScreenPrim>,
        fx_cam: Mat4,
    ) -> (
        Vec<legaia_render_kernels::screen_prim::ScreenPrim>,
        Vec<legaia_render_kernels::screen_prim::ScreenPrim>,
    ) {
        // The intro's primitives composite *over* the scene in one frame.
        // `RenderTarget::ScreenOverlay` cannot do it: that is a whole-frame
        // mode which clears and draws nothing but quads, so it could never
        // carry a transition strip over a field scene.
        //
        // The target is built *before* the screenshot harness so a capture
        // sees the frame that is presented. Capturing `Scene(&scene)` here
        // instead would silently drop every transition style from the PNGs
        // - the harness's own blind spot, not the emitter's.
        //
        // The ORDER of the two lists - which layer appends where, and so
        // how every ordering-table tie breaks - is the shared
        // `screen_layers::compose_screen_prims` the browser play page
        // composes with; this host contributes only what needs its camera
        // or its VRAM residency.
        let host = legaia_engine_screens::screen_layers::HostScreenPrims {
            transition: battle_intro_prims,
            // The weapon-trail bands, the move-FX afterimage streak and the
            // Theeder beam: one placement and projection, the page's too
            // (`engine-screens::battle_fx`).
            // In PSX mode each packet is depth-tested at its own link, as
            // the bodies around it are drawn.
            battle_fx: legaia_engine_screens::battle_fx::battle_fx_prims_by_link(
                &self.session.host.world,
                self.win.renderer.as_ref().is_some_and(|r| r.psx_mode()),
            ),
            field_fog: field_fog_prims,
            // The actor drop shadows (`FUN_8001C394`), through the same
            // `World::field_drop_shadows` kernel as the page.
            drop_shadows: self.field_drop_shadow_prims(),
            move_strips: move_strip_prims,
            field_lights: self.field_light_screen_prims(),
            theeder: legaia_engine_screens::battle_fx::theeder_prims_by_link(
                &self.session.host.world,
                self.win.renderer.as_ref().is_some_and(|r| r.psx_mode()),
            ),
            // The floating value readout needs the struck actor's projected
            // screen position, which only a host holding the camera has.
            // It is laid out in stage coordinates, so it takes the 4:3
            // projection the page's layout takes: the widescreen camera's
            // clip x is the stage's over `view_widen` (horizontal-plus), and
            // a widened camera shrank every numeral cell by that factor.
            value_readout: self.battle_value_readout_prims(
                Mat4::from_scale(Vec3::new(self.view_widen(), 1.0, 1.0)) * fx_cam,
            ),
            dance_countin: legaia_engine_screens::minigame_hud::dance_countin_prims(
                &self.session.host.world.minigames,
                self.side_room(),
            ),
            dance_hud: legaia_engine_screens::minigame_hud::dance_hud_prims(
                &self.session.host.world.minigames,
            ),
            baka_hud: self.baka_hud_prims(),
            slot_cabinet: slot_prims,
            slot_paylines: self.slot_payline_screen_prims(),
            fishing_line: fishing_line_prims,
            fishing_hud: Vec::new(),
            world_map_markers: self.world_map_marker_prims(),
            world_map_sky: self.world_map_sky_prims(),
            // An in-world golf round's or race's pieces, through the same
            // `HostView::pack_mode_world_prims` kernel as the page.
            pack_mode_world: self.host_view().pack_mode_world_prims(),
            cast_curtain: self.session.cast_pace().curtain(),
            card_fade: match &self.boot_ui {
                BootUiState::FieldMenu { sub: Some(s) } => s.card_fade(),
                _ => 0,
            },
            display_w: self.screen_display_w(),
            line_walk: legaia_engine_screens::screen_layers::line_walk(self.psx_render),
        };
        let (mut under, mut over) = legaia_engine_screens::screen_layers::compose_screen_prims(
            &self.session.host.world,
            &self.menu_runtime,
            self.session.pause_wipe().curtain_level(),
            host,
        );
        // A cast's frames build on the last one where the target allows it, and
        // the armed wash drains what they hold from under the scene.
        if self.session.host.world.cast_frame_persists() {
            under.extend(self.session.host.world.cast_armed_wash_prim());
        }
        // The front end owns the frame: none of the world's layers is on
        // screen under the title or its Continue screen. A world left
        // loaded behind them (the scene a party wipe returned from) drew
        // its overworld sky band behind the title card. A title a wipe
        // landed on washes in from white instead
        // (`title_screens::title_entry_wash_prim`).
        if matches!(
            self.boot_ui,
            BootUiState::FrontEnd(_) | BootUiState::Continue(_)
        ) {
            under.clear();
            over.clear();
            // The boot logo pass on the PSX-mode stage: its packets, under
            // the sprite overlay that carries PROKION's wash.
            under.extend(self.boot_logo_screen_prims());
            if let BootUiState::FrontEnd(fe) = &self.boot_ui {
                over.extend(
                    fe.title_session()
                        .and_then(legaia_engine_screens::title_screens::title_entry_wash_prim),
                );
            }
        }
        // The game-mode picker follows a light window chrome, as the
        // Multiplayer screen below does (`light_mode_picker`).
        if let Some(light) = self.light_mode_picker() {
            use legaia_engine_ui::expansion_modes::chrome::recolour_prims;
            recolour_prims(&mut under, &light);
            recolour_prims(&mut over, &light);
        }
        // The Multiplayer screen, when it owns the frame, is opaque and covers
        // the stage: the scene's own layers have nothing to show under it,
        // and the depth-tested ones (the actors' drop shadows) won through
        // it as grey blobs over its rows. The roaming panel sits over the
        // field and keeps them.
        if self.multiplayer_screen_up() {
            under.clear();
            over.clear();
        }
        // The multiplayer room screen / roaming panel, over everything else
        // under the text.
        under.extend(self.netplay_prims());
        // The composited tail draws after the text pass, over the 2D panels:
        // while the `F12` panel is up it goes beneath the panel's scrim, so a
        // title art or a battle banner does not paint across the settings.
        if self.hotkey_help {
            under.append(&mut over);
        }
        (over, under)
    }
}
