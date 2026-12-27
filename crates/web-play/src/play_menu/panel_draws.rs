//! `play_menu_draws_json`: the page's pause-menu draw export. Every screen
//! but Load / Save is the shared projection
//! (`legaia_engine_screens::pause_screens`), the native window's call too.

use super::*;

#[wasm_bindgen]
impl LegaiaRuntime {
    /// Build the two draw lists for the current menu state, in surface pixels.
    /// Shape:
    /// ```text
    /// { "open": true,
    ///   "sprites": [ { "dst":[x,y,w,h], "src":[x,y,w,h], "color":[r,g,b,a] } ],
    ///   "texts":   [ ... ] }
    /// ```
    /// `sprites` sample the chrome atlas, `texts` the font atlas. `open` is
    /// `false` (and the lists empty) when no menu is up.
    pub fn play_menu_draws_json(&self, surface_w: u32, surface_h: u32) -> String {
        menu_draws_text(self.play_menu_draws(surface_w, surface_h).as_ref())
    }

    /// Whether a menu screen fills the picture this frame: the pause menu, or
    /// a shop-family screen past its curtain. The overlay canvas is opaque
    /// under either, so the page leaves the scene undrawn, as the native
    /// window does.
    pub fn play_screen_covers_scene(&self) -> bool {
        self.menu_assets.is_some()
            && self.game_over.is_none()
            && ((self.play_menu.is_some() && self.pause_menu_spawned()) || self.menu.covers_field())
    }

    /// Build this frame's menu draw lists and answer their stamp: the same
    /// non-zero number while they are the ones last built, value for value.
    /// The page asks [`Self::play_menu_draws_kept`] only when it moves, so a
    /// menu standing still writes no text and hands none across.
    pub fn play_menu_draws_stamp(&mut self, surface_w: u32, surface_h: u32) -> u32 {
        let draws = self.play_menu_draws(surface_w, surface_h);
        let mut key = crate::play::exact_actors::ExactKey::default();
        key.words(&[surface_w, surface_h]);
        if let Some(d) = &draws {
            let (at, level) = d.darken.map_or((u32::MAX, 0), |(i, l)| (i as u32, l));
            key.words(&[at, u32::from(level), d.sprites.len() as u32]);
            key.quads(&d.sprites).quads(&d.texts);
        }
        self.menu_draws_kept = draws;
        self.exact_stamps
            .stamp(crate::play::exact_actors::EXACT_SLOT_MENU, key)
    }

    /// The lists [`Self::play_menu_draws_stamp`] kept, in
    /// [`Self::play_menu_draws_json`]'s shape.
    pub fn play_menu_draws_kept(&self) -> String {
        menu_draws_text(self.menu_draws_kept.as_ref())
    }
}

/// One frame of the pause menu, in surface pixels.
pub(crate) struct MenuDrawLists {
    sprites: Vec<SpriteDraw>,
    texts: Vec<TextDraw>,
    /// The save screen's darkening quad: its sprite index and grey.
    darken: Option<(usize, u8)>,
}

/// The lists as the page parses them; `None` is a closed menu.
fn menu_draws_text(draws: Option<&MenuDrawLists>) -> String {
    #[derive(serde::Serialize)]
    struct Darken {
        at: usize,
        level: u8,
    }
    #[derive(serde::Serialize)]
    struct MenuDraws<'a> {
        // The page's 2D canvas has no `B - F` composite: it blits the
        // sprites before `at`, subtracts `level` from every channel of
        // what is drawn, and blits the rest past the quad itself.
        darken: Option<Darken>,
        open: bool,
        sprites: Vec<QuadText<'a>>,
        texts: Vec<QuadText<'a>>,
    }
    let Some(d) = draws else {
        return r#"{"open":false,"sprites":[],"texts":[]}"#.to_string();
    };
    serde_json::to_string(&MenuDraws {
        darken: d.darken.map(|(at, level)| Darken { at, level }),
        open: true,
        sprites: d.sprites.iter().map(QuadText::from).collect(),
        texts: d.texts.iter().map(QuadText::from).collect(),
    })
    .unwrap_or_default()
}

impl LegaiaRuntime {
    /// The two draw lists for the current menu state; `None` when no menu is
    /// up to draw.
    fn play_menu_draws(&self, surface_w: u32, surface_h: u32) -> Option<MenuDrawLists> {
        let _rows = crate::play_menu::PsxRows::on(self.page_toggles.psx_render);
        let (menu, assets) = (self.play_menu.as_ref()?, self.menu_assets.as_ref()?);
        // Nothing to draw before the wipe spawns the menu: the field shows.
        if !self.pause_menu_spawned() {
            return None;
        }
        let (origin, scale) = stage_transform(surface_w.max(1), surface_h.max(1));
        let mut sprites: Vec<SpriteDraw> = Vec::new();
        let mut texts: Vec<TextDraw> = Vec::new();
        // The save screen's subtractive darkening (`ui::SaveScreenDarken`):
        // the sprite index of its `B - F` quad and the grey it subtracts.
        let mut darken: Option<(usize, u8)> = None;

        // The kind-0x0D entry pair replaces the root list rather than
        // overlaying it: both sub-screens open with `05 00` (close every
        // window) before opening their own, so the command rows are not on
        // screen while either is up.
        // Each window at the live origin the window walker left it at, the
        // native window's rule (`MenuRects::with_live_origins`).
        let world = self.menu_world();
        let live = match (world, self.scene_host.session()) {
            (Some(w), Some(session)) => field_menu_dispatch::pause_window_origins(
                w,
                session.field_menu.as_ref(),
                menu.sub.as_ref().map(|PlaySub::Session(s)| s.as_ref()),
            ),
            _ => None,
        };
        let cols = self.pause_list_columns(
            &assets.menu_ctx(origin, scale).rects.with_live_origins(live),
            surface_w,
            surface_h,
        );
        let placed = self.ui_layout_places_windows(
            legaia_engine_ui::ui_layout::UiGroup::Menu,
            surface_w,
            surface_h,
        );
        let cut_late = field_menu_dispatch::pause_overlap_cut_late(
            self.root_menu(),
            menu.sub.as_ref().map(|PlaySub::Session(s)| s.as_ref()),
        );
        let menu_ctx = || {
            let mut c = assets.menu_ctx(origin, scale);
            c.rects = c
                .rects
                .with_live_origins(live)
                .with_list_columns(cols)
                .with_goods_slots(world.map_or(3, |w| w.accessory_slots()))
                .with_options_popup(world.and_then(|w| w.menu.widgets.options_popup_stamp()))
                .with_layout_placed(placed || cut_late)
                .with_notice(
                    legaia_engine_ui::pause_menu::held_notice(
                        self.menu.spell_level_notice().is_some(),
                        self.menu.art_learned_notice().is_some(),
                    ),
                    &world.map_or(Vec::new(), |w| w.menu.widgets.closing_origins()),
                );
            c
        };
        let ctx = menu_ctx();
        let context_screen = match (self.root_menu(), world) {
            (Some(root), Some(w)) => pause_screens::context_locked_screen_draws(&ctx, root, w),
            _ => PauseMenuDraws::default(),
        };
        let screen = match &menu.sub {
            _ if !context_screen.is_empty() => context_screen,
            None => match (self.root_menu(), world) {
                (Some(root), Some(w)) => pause_screens::field_menu_root_draws(
                    &ctx,
                    root,
                    w,
                    menu.save_flow.refusal().map(|r| r.message()),
                ),
                _ => PauseMenuDraws::default(),
            },
            Some(PlaySub::Session(sub)) => match sub.as_ref() {
                FieldMenuSubsession::Save(s) => {
                    darken = self.build_save_select(
                        assets,
                        s,
                        &menu.save_flow,
                        &mut sprites,
                        &mut texts,
                        origin,
                        scale,
                        true,
                        self.save_screen_side_room(surface_w, surface_h),
                    );
                    PauseMenuDraws::default()
                }
                sub => pause_screens::field_menu_sub_draws(
                    &ctx,
                    sub,
                    world,
                    self.menu.equip_info.as_ref(),
                ),
            },
        };
        // The screen a press leaves stays up on the press frame and slides
        // its windows out under the new one (the native window's carry).
        let (pending, closing) = match (world, self.scene_host.session()) {
            (Some(w), Some(session)) => field_menu_dispatch::pause_screen_carry(
                w,
                session.field_menu.as_ref(),
                menu.sub.as_ref().map(|PlaySub::Session(s)| s.as_ref()),
            )
            .unwrap_or_default(),
            _ => Default::default(),
        };
        let carry_ctx = menu_ctx();
        // Where the UI layout moves the windows, a window shows whole while
        // any of it is on the stage (`clip_to_stage_by_window`) and windows
        // cover one another where the layout puts them (`occlude_placed`):
        // cut on the stage, both showed as cutouts in the wide frame.
        let parked = match (world, self.scene_host.session()) {
            (Some(w), Some(session)) => field_menu_dispatch::pause_windows_parked(
                w,
                session.field_menu.as_ref(),
                menu.sub.as_ref().map(|PlaySub::Session(s)| s.as_ref()),
            ),
            _ => false,
        };
        let windows = carry_ctx.rects.pause_windows_closing(&closing, parked);
        let saving = matches!(
            menu.sub.as_ref().map(|PlaySub::Session(s)| s.as_ref()),
            Some(FieldMenuSubsession::Save(_))
        );
        let group = if saving && windows.is_empty() {
            legaia_engine_ui::ui_layout::UiGroup::Save
        } else {
            legaia_engine_ui::ui_layout::UiGroup::Menu
        };
        let by_window = group == legaia_engine_ui::ui_layout::UiGroup::Menu
            && self.ui_layout_places_windows(group, surface_w, surface_h);
        for (c, marks) in [
            (&menu.sprite_carry, screen.sprite_marks()),
            (&menu.text_carry, screen.text_marks()),
        ] {
            let mut c = c.borrow_mut();
            c.set_defer_occlusion(by_window || cut_late);
            c.set_marks(marks);
        }
        if let Some(w) = world
            && (pending || !closing.is_empty())
        {
            menu.sprite_carry
                .borrow_mut()
                .set_bobs(pause_screens::carried_bobs(w, pending));
        }
        let carry = |c: &std::cell::RefCell<legaia_engine_ui::pause_menu::PauseScreenCarry>,
                     now: Vec<TextDraw>| {
            c.borrow_mut().frame(
                now,
                live,
                pending,
                &closing,
                &carry_ctx.rects,
                origin,
                scale,
            )
        };
        // The screen a press left leads each carry's list: the UI layout
        // places it as that screen.
        let carried = |c: &std::cell::RefCell<legaia_engine_ui::pause_menu::PauseScreenCarry>,
                       at: usize| at..at + c.borrow().carried();
        let spell = self.menu.spell_level_notice();
        let art = self.menu.art_learned_notice();
        let sprites_at = sprites.len();
        let mut menu_sprites = carry(&menu.sprite_carry, screen.sprites);
        // Windows 7 / 8 - the spell level-up and art-learned notices - over
        // whichever screen is current while the shared runtime holds the
        // beat, as the native window adds them.
        legaia_engine_ui::pause_menu::add_notice_sprites(
            &carry_ctx,
            spell.is_some(),
            art.is_some(),
            world.map_or_else(
                || pause_screens::page_mark_cell(0),
                |w| {
                    pause_screens::notice_mark_cell(
                        w,
                        &carry_ctx.rects,
                        spell.is_some(),
                        art.is_some(),
                    )
                },
            ),
            &mut menu.sprite_carry.borrow_mut(),
            &mut menu_sprites,
        );
        sprites.extend(menu_sprites);
        let leaving_sprites = carried(&menu.sprite_carry, sprites_at);
        let texts_at = texts.len();
        let mut menu_texts = carry(&menu.text_carry, screen.texts);
        legaia_engine_ui::pause_menu::add_notice_texts(
            &carry_ctx,
            spell.map(|n| n.line.as_slice()),
            art.map(|n| n.lines.as_slice()),
            &mut menu.text_carry.borrow_mut(),
            &mut menu_texts,
        );
        texts.extend(menu_texts);
        let leaving_texts = carried(&menu.text_carry, texts_at);

        // Nothing past the game area: a parked or sliding window would show
        // in a wide canvas's margins (the native window clips the same).
        // The UI layout measures the windows whole (`apply_windows_measured`):
        // the lists before the clip, index for index.
        let (whole_sprites, whole_texts) = (sprites.clone(), texts.clone());
        let clip_rects = menu_ctx().rects;
        // Each draw's window, named: the list ahead of each carry's is none.
        let sprite_owners = menu.sprite_carry.borrow().owners(sprites_at, &clip_rects);
        let text_owners = menu.text_carry.borrow().owners(texts_at, &clip_rects);
        for (list, owners) in [(&mut sprites, &sprite_owners), (&mut texts, &text_owners)] {
            if by_window {
                legaia_engine_ui::pause_menu::clip_to_stage_by_window(
                    list,
                    origin,
                    scale,
                    &clip_rects,
                    &windows,
                    owners,
                );
            } else {
                let side = if saving {
                    self.save_screen_side_room(surface_w, surface_h)
                } else {
                    0
                };
                legaia_engine_ui::pause_menu::clip_to_stage_and_sides(
                    list,
                    origin,
                    scale,
                    &clip_rects,
                    side,
                );
            }
        }
        // The widescreen UI layout by window (the native window's rule): the
        // open windows off the menu window table; the settled save screen,
        // the save select's composition, placed whole (`UiGroup::Save`).
        // While menu windows slide to or from it they share the frame, and
        // the menu's rules place it all.
        if saving && windows.is_empty() {
            self.apply_ui_layout(
                legaia_engine_ui::ui_layout::UiGroup::Save,
                surface_w,
                surface_h,
                &mut [&mut sprites, &mut texts],
            );
        } else {
            // The Save screen coming in while the menu's windows slide out
            // (its draws lead each list, ahead of the carry's) is placed by
            // the Save group's rule, as the settled screen is: placed by the
            // menu's rules, its tab, bar and pills stood where the columns
            // put them and jumped to the composition's place as the slide
            // ended (the native window's rule).
            let (menu_sprites_at, menu_texts_at) = if saving {
                (sprites_at, texts_at)
            } else {
                (0, 0)
            };
            let (save_sprites, menu_sprites) = sprites.split_at_mut(menu_sprites_at);
            let (save_texts, menu_texts) = texts.split_at_mut(menu_texts_at);
            if saving {
                self.apply_ui_layout(
                    legaia_engine_ui::ui_layout::UiGroup::Save,
                    surface_w,
                    surface_h,
                    &mut [&mut *save_sprites, &mut *save_texts],
                );
            }
            let shift = |r: std::ops::Range<usize>, at: usize| r.start - at..r.end - at;
            let staying = menu.sprite_carry.borrow().staying().to_vec();
            // Each carry's ranges count from where its list starts.
            let modals =
                |c: &std::cell::RefCell<legaia_engine_ui::pause_menu::PauseScreenCarry>,
                 at: usize| {
                    c.borrow()
                        .modals()
                        .iter()
                        .map(|r| r.start + at..r.end + at)
                        .collect::<Vec<_>>()
                };
            let sprite_modals = modals(&menu.sprite_carry, sprites_at - menu_sprites_at);
            let text_modals = modals(&menu.text_carry, texts_at - menu_texts_at);
            self.apply_ui_layout_windows_measured(
                legaia_engine_ui::ui_layout::UiGroup::Menu,
                surface_w,
                surface_h,
                &mut [&mut *menu_sprites, &mut *menu_texts],
                legaia_engine_ui::ui_layout::Measure {
                    unclipped: &[
                        &whole_sprites[menu_sprites_at..],
                        &whole_texts[menu_texts_at..],
                    ],
                    leaving: &[
                        shift(leaving_sprites, menu_sprites_at),
                        shift(leaving_texts, menu_texts_at),
                    ],
                    staying: &staying,
                    modals: &[&sprite_modals, &text_modals],
                    owners: &[
                        &sprite_owners[menu_sprites_at..],
                        &text_owners[menu_texts_at..],
                    ],
                },
                &windows,
            );
            let (sprite_c, text_c) = (menu.sprite_carry.borrow(), menu.text_carry.borrow());
            let (sprite_ids, frames) = sprite_c.placed_windows();
            let (text_ids, _) = text_c.placed_windows();
            // The Save screen coming in stands under the menu's windows
            // sliding out, as its sprites do (they lead the list); its
            // texts, drawn after every sprite, are cut where those windows
            // were placed (the native window's rule).
            let save_before = save_texts.to_vec();
            let under_all =
                vec![Some(legaia_engine_ui::pause_menu::UNDER_EVERY_WINDOW); save_texts.len()];
            let parts = legaia_engine_ui::pause_menu::occlude_placed(
                &mut [
                    legaia_engine_ui::pause_menu::PlacedList {
                        placed: menu_sprites,
                        before: &whole_sprites[menu_sprites_at..],
                        at: sprites_at - menu_sprites_at,
                        ids: sprite_ids,
                        sprites: true,
                    },
                    legaia_engine_ui::pause_menu::PlacedList {
                        placed: menu_texts,
                        before: &whole_texts[menu_texts_at..],
                        at: texts_at - menu_texts_at,
                        ids: text_ids,
                        sprites: false,
                    },
                    legaia_engine_ui::pause_menu::PlacedList {
                        placed: save_texts,
                        before: &save_before,
                        at: 0,
                        ids: &under_all,
                        sprites: false,
                    },
                ],
                frames,
            );
            texts.extend(parts);
        }

        Some(MenuDrawLists {
            sprites,
            texts,
            darken,
        })
    }
}
