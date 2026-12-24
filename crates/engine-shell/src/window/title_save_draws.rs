//! Extracted from `window.rs` (mechanical split; behavior-preserving).

use super::*;

impl PlayWindowApp {
    /// Whether PSX mode draws the boot logo pass on its own 640x480 display:
    /// the logos are up and their VRAM is resident
    /// ([`Self::refresh_boot_logo_gpu`]).
    pub(in crate::window) fn boot_logo_psx_stage(&self) -> bool {
        self.psx_render && self.boot_logo_gpu.is_some() && self.boot_ui.logos_session().is_some()
    }

    /// Put the boot logo pass's VRAM on the GPU while PSX mode shows the
    /// logos (`publisher_logos::build_vram_from_init_pak`), and drop it once
    /// they are gone.
    pub(in crate::window) fn refresh_boot_logo_gpu(&mut self) {
        let up = self.psx_render && self.boot_ui.logos_session().is_some_and(|s| !s.is_done());
        if !up {
            self.boot_logo_gpu = None;
            return;
        }
        if self.boot_logo_gpu.is_some() {
            return;
        }
        let Some(r) = self.win.renderer.as_ref() else {
            return;
        };
        let vram = self
            .session
            .host
            .index
            .entry_bytes(legaia_ui_formats::init_pak::PROT_INDEX as u32)
            .and_then(|b| legaia_engine_title::publisher_logos::build_vram_from_init_pak(&b));
        match vram.and_then(|v| r.upload_vram(&v)) {
            Ok(v) => self.boot_logo_gpu = Some(v),
            Err(e) => log::warn!("boot logos: vram upload failed: {e:#}"),
        }
    }

    /// The current logo as screen primitives on the PSX-mode stage: retail's
    /// `POLY_GT4` packets (`PublisherLogosSession::current_packets`) through
    /// the shared `boot_logos::publisher_logo_screen_prims`. Empty off it.
    pub(in crate::window) fn boot_logo_screen_prims(
        &self,
    ) -> Vec<legaia_render_kernels::screen_prim::ScreenPrim> {
        if !self.boot_logo_psx_stage() {
            return Vec::new();
        }
        let Some(session) = self.boot_ui.logos_session() else {
            return Vec::new();
        };
        let pair = self
            .publisher_logos
            .as_ref()
            .and_then(|a| a.pair_quads.as_ref());
        let packets: Vec<legaia_engine_ui::boot_logos::LogoPacketView> = session
            .current_packets_on(pair)
            .into_iter()
            .map(|p| legaia_engine_ui::boot_logos::LogoPacketView {
                xy: p.xy,
                uv: p.uv,
                tpage: p.tpage,
                clut: p.clut,
                rgb: p.rgb,
            })
            .collect();
        legaia_engine_ui::boot_logos::publisher_logo_screen_prims(&packets)
    }

    /// Build the per-quad [`legaia_engine_ui::SpriteDraw`] list for
    /// the active publisher logo.
    ///
    /// Neither the layout nor the letterboxing is computed here: `LOGO_QUADS`
    /// carries retail's own per-logo rects in the 640x480 stage the boot pass
    /// runs in (`FUN_801CE9C0` selects it with `FUN_8001DAF8(0x400)`), and the
    /// stage-into-surface fit is the shared
    /// `legaia_engine_ui::boot_logos::publisher_logo_sprite_draws` the
    /// browser play page's own logo stage draws through. This only resolves
    /// which logo is up. Returns an empty vec when boot-UI isn't
    /// `PublisherLogos` or the atlas wasn't uploaded.
    pub(super) fn publisher_logo_sprite_draws(
        &self,
        surface_w: u32,
        surface_h: u32,
    ) -> (
        Vec<legaia_engine_ui::SpriteDraw>,
        Vec<legaia_engine_render::OverlayBlendSpan>,
    ) {
        use legaia_engine_title::publisher_logos::{STAGE, WASH_ABR};
        use legaia_engine_ui::boot_logos::{
            LogoQuadView, publisher_logo_sprite_draws, publisher_logo_wash_draw,
        };

        let Some(session) = self.boot_ui.logos_session() else {
            return (Vec::new(), Vec::new());
        };
        let Some(assets) = self.publisher_logos.as_ref() else {
            return (Vec::new(), Vec::new());
        };
        let idx = session.current_logo();
        let rect = assets.rects.get(idx).copied().unwrap_or((0, 0, 0, 0));
        // On the PSX-mode stage the logo is the screen primitives' (its
        // packets on the 640x480 display, `boot_logo_screen_prims`); the
        // wash stays here, over it.
        let on_stage = self.boot_logo_psx_stage();
        let quads: Vec<LogoQuadView> = session
            .current_quads_on(assets.pair_quads.as_ref())
            .iter()
            .filter(|_| !on_stage)
            .map(|q| LogoQuadView {
                src: q.src,
                dst: legaia_engine_title::publisher_logos::on_display(q.dst),
            })
            .collect();
        let mut draws =
            publisher_logo_sprite_draws(&quads, rect, STAGE, session.alpha(), surface_w, surface_h);
        // PROKION's exit: the additive wash over the logo, after it in the
        // vec so it draws on top (retail's ordering-table slot 0 over the
        // pair's 0xA); then the tail's white stage.
        let mut blend = Vec::new();
        if let Some(wash) = session.screen_wash() {
            use super::geometry::{scene_viewport_for, stage_viewport_for};
            let view = scene_viewport_for(surface_w, surface_h, self.view_aspect()).0;
            let wide = view
                .filter(|v| Some(*v) != stage_viewport_for(surface_w, surface_h))
                .map(|v| (v.0, v.2));
            blend.push(legaia_engine_render::OverlayBlendSpan {
                start: draws.len() as u32,
                count: 1,
                abr: WASH_ABR,
            });
            draws.push(publisher_logo_wash_draw(
                legaia_engine_title::publisher_logos::on_display(wash.rect),
                STAGE,
                assets.white,
                wash.level,
                wide,
                surface_w,
                surface_h,
            ));
        }
        (draws, blend)
    }

    /// Canonical PSX-framebuffer (320×240) stage origin + scale, shared
    /// by every boot-UI element (title art, save-select chrome, slot
    /// pills, cursor, menu glyphs). Every retail-pinned position is
    /// expressed in 320×240 framebuffer pixels, so this is the single
    /// stage transform that maps them to screen coords. Using the same
    /// stage for the title art AND the save-select panel ensures
    /// relative positions remain correct at any window resolution.
    pub(super) fn save_select_stage(&self, surface_w: u32, surface_h: u32) -> ((i32, i32), u32) {
        // Shared with the browser play page rather than mirrored - the two
        // copies of this arithmetic were a paired constant with no gate over
        // them.
        legaia_engine_ui::pause_menu::stage_transform(surface_w, surface_h)
    }

    /// Build the [`legaia_engine_ui::SpriteDraw`] list for the
    /// retail save-screen chrome (panel frame + slot pills). Anchored
    /// at the same 256×256 stage origin the title atlas uses so the
    /// chrome overlays the title art at retail-equivalent positions.
    ///
    /// Returns an empty vec when the save-menu atlas wasn't uploaded
    /// (e.g. running without a disc) or when the boot UI isn't in a
    /// SaveSelect / field-Save sub-state.
    ///
    /// The second half is the index of the save screen's subtractive
    /// darkening quad in the returned list, if one is up
    /// ([`legaia_engine_render::SaveScreenDarken`]) - the caller blends that
    /// one draw `B - F`.
    pub(super) fn save_select_chrome_sprite_draws(
        &self,
        surface_w: u32,
        surface_h: u32,
    ) -> (Vec<legaia_engine_ui::SpriteDraw>, Option<usize>) {
        if self.save_menu.is_none() {
            return (Vec::new(), None);
        }
        // The save-select session (the title's Continue screen, or the
        // field-menu Save sub-session) and the driver it runs under: both
        // pill chrome and any retail Load-mode overlays draw off the pair.
        let draws = match &self.boot_ui {
            BootUiState::Continue(c) => {
                self.save_select_overlay(c.flow(), c.session(), surface_w, surface_h, false)
            }
            BootUiState::FieldMenu {
                sub: Some(active), ..
            } => {
                use legaia_engine_menu_runtime::field_menu_dispatch::FieldMenuSubsession;
                if let FieldMenuSubsession::Save(s) = active {
                    self.save_select_overlay(&self.save_flow, s, surface_w, surface_h, true)
                } else {
                    return (Vec::new(), None);
                }
            }
            _ => return (Vec::new(), None),
        };
        (draws.sprites, draws.darken.map(|d| d.sprite))
    }

    /// The save-select screen - both halves - through the shared
    /// composition: the engine's overlay sequence
    /// (`SaveScreenFlow::overlay_model`) borrowed into `engine-ui`'s view and
    /// composed by `save_select_overlay_draws`, the browser play page's calls
    /// too. The text half draws with or without the system-UI atlas; the
    /// sprite half needs it. Serves the boot Continue -> Load screen (over
    /// the [`legaia_engine_session::ContinueScreen`]'s own driver) and the
    /// pause menu's Load / Save rows (over the window's `save_flow`) alike.
    pub(super) fn save_select_overlay(
        &self,
        flow: &legaia_engine_menus::save_screen::SaveScreenFlow,
        s: &legaia_engine_menus::save_select::SaveSelectSession,
        surface_w: u32,
        surface_h: u32,
        in_game: bool,
    ) -> legaia_engine_ui::SaveSelectOverlayDraws {
        let (stage_origin, stage_scale) = self.save_select_stage(surface_w, surface_h);
        // A screen the game opened carries the current place name beside its
        // header tab; the title's Continue screen does not.
        let place = in_game.then(|| self.session.current_resume().location);
        legaia_engine_screens::pause_screens::save_select_overlay_draws(
            flow,
            s,
            &self.font,
            self.save_menu.as_ref().map(|a| &a.rects),
            stage_origin,
            stage_scale,
            place.as_deref(),
            self.save_screen_side_room(surface_w, surface_h),
            &self.session.host.world.menu.save_text,
        )
        .unwrap_or_default()
    }

    /// The run rules screens' chrome (their windows, plaques and hand
    /// cursors) off the system-UI atlas, the page's `play_run_rules_draws_json`
    /// sprites too: the New Game rules screen, the Boss Rush intermission and
    /// result. Empty unless one is up and the atlas is uploaded.
    pub(super) fn run_rules_chrome_sprite_draws(
        &self,
        surface_w: u32,
        surface_h: u32,
    ) -> Vec<legaia_engine_ui::SpriteDraw> {
        let (BootUiState::RunRules | BootUiState::BossRush, Some(menu)) =
            (&self.boot_ui, self.save_menu.as_ref())
        else {
            return Vec::new();
        };
        let (origin, scale) = self.save_select_stage(surface_w, surface_h);
        legaia_engine_screens::run_rules::run_rules_chrome_sprites(
            &self.session.host.world,
            &menu.rects,
            origin,
            scale,
        )
    }

    /// Sprite half of the field pause menu and its sub-screens: the 9-slice
    /// window frames, the carved title-tab plaques and the per-screen icon /
    /// cursor / gauge sprites.
    ///
    /// This is one half of [`Self::field_menu_sub_draws`]'s output - the
    /// composition emits texts and sprites together, and the native window
    /// splits them because its redraw loop batches the font atlas and the
    /// chrome atlas separately. The composition itself (which windows a
    /// screen frames, in what order, and where the modals land) is shared
    /// with the browser play page in `legaia_engine_ui::pause_menu`.
    ///
    /// Returns empty unless boot-UI is in a FieldMenu state and the atlas
    /// has been uploaded. The Save sub-session's own chrome renders through
    /// [`Self::save_select_chrome_sprite_draws`], which also serves the boot
    /// Continue -> Load screen; here it composes nothing but the carry.
    pub(super) fn field_menu_chrome_sprite_draws(
        &self,
        surface_w: u32,
        surface_h: u32,
    ) -> Vec<legaia_engine_ui::SpriteDraw> {
        use legaia_engine_menu_runtime::field_menu_dispatch::FieldMenuSubsession;
        if self.save_menu.is_none() {
            return Vec::new();
        }
        let BootUiState::FieldMenu { sub } = &self.boot_ui else {
            return Vec::new();
        };
        // The kind-0x0D entry pair closes every window before opening its
        // own, so nothing behind it is framed while it is up.
        if !self
            .context_locked_screen_draws(surface_w, surface_h)
            .is_empty()
        {
            return Vec::new();
        }
        let mut marks = legaia_engine_ui::pause_menu::CarryMarks::default();
        let sprites = match sub {
            // The Save screen's own chrome is the save-select stage's; this
            // list still carries the screen a press into it leaves (the
            // root's windows sliding out), as the page's does.
            Some(FieldMenuSubsession::Save(_)) => Vec::new(),
            Some(active) => {
                let d = self.field_menu_sub_draws(active, surface_w, surface_h);
                marks = d.sprite_marks();
                d.sprites
            }
            None => self.field_menu_root_draws(surface_w, surface_h).sprites,
        };
        let mut sprites = self.carry_pause_draws(sprites, marks, false, surface_w, surface_h);
        // Windows 7 / 8 - the spell level-up and art-learned notices - are
        // framed over the screen below while the runtime holds their beat.
        let ctx = self.menu_ctx(surface_w, surface_h);
        let (spell, art) = (
            self.menu_runtime.spell_level_notice().is_some(),
            self.menu_runtime.art_learned_notice().is_some(),
        );
        legaia_engine_ui::pause_menu::add_notice_sprites(
            &ctx,
            spell,
            art,
            legaia_engine_screens::pause_screens::notice_mark_cell(
                &self.session.host.world,
                &ctx.rects,
                spell,
                art,
            ),
            &mut self.pause_sprite_carry.borrow_mut(),
            &mut sprites,
        );
        // Unclipped: the overlay clips it to the stage
        // (`Self::clip_pause_menu_to_stage`) once the UI layout has
        // measured the windows whole.
        sprites
    }

    /// Clip the pause menu's draws to the stage: a parked or sliding window
    /// would show in a wide surface's margins (the page clips the same).
    /// `owners` names each draw's window (`PauseScreenCarry::owners`).
    pub(super) fn clip_pause_menu_to_stage(
        &self,
        draws: &mut [legaia_engine_ui::TextDraw],
        owners: &[Option<[i32; 4]>],
        surface_w: u32,
        surface_h: u32,
    ) {
        let (origin, scale) = self.save_select_stage(surface_w, surface_h);
        let rects = self.menu_ctx(surface_w, surface_h).rects;
        // Where the UI layout moves the menu's windows, a window shows whole
        // while any of it is on the stage (`clip_to_stage_by_window`):
        // trimmed at the stage, its trimmed part was a cutout where the
        // layout put it. The settled Save screen places whole, by the stage.
        if self.pause_menu_placed_by_window(surface_w, surface_h) {
            let windows = self.pause_menu_windows(surface_w, surface_h);
            legaia_engine_ui::pause_menu::clip_to_stage_by_window(
                draws, origin, scale, &rects, &windows, owners,
            );
        } else {
            let side = if self.pause_save_screen_up() {
                self.save_screen_side_room(surface_w, surface_h)
            } else {
                0
            };
            legaia_engine_ui::pause_menu::clip_to_stage_and_sides(
                draws, origin, scale, &rects, side,
            );
        }
    }

    /// The room past each side of the stage the Save / Load screen slides
    /// its boxes in across: the widened view's where the UI layout places
    /// the screen, none under *Original*.
    pub(super) fn save_screen_side_room(&self, surface_w: u32, surface_h: u32) -> i32 {
        if self.ui_layout() == legaia_engine_camera::widescreen::UiLayoutPreset::Original {
            return 0;
        }
        self.ui_layout_frame(surface_w, surface_h).side_room()
    }

    /// Build the [`legaia_engine_ui::SpriteDraw`] list for the
    /// title-screen quad. Composes the retail title screen by drawing
    /// per-band sub-rects of the PROT 0888 title TIM: orb + wordmark
    /// always, "PRESS START BUTTON" only during the PressStart phase,
    /// and the two copyright lines in every post-fade phase. The
    /// `<DEMO>` band and the small "NEW GAME CONTINUE" footer band are
    /// intentionally skipped - the former is a demo-build leftover
    /// retail never draws, the latter is replaced by larger
    /// font-rendered menu labels (see [`Self::boot_ui_draws`]).
    ///
    /// Each band is positioned at its source `y` within a centred,
    /// integer-scaled 256×256 stage. Returns an empty vec when
    /// boot-UI isn't `Title`, the atlas wasn't uploaded, or the title
    /// session has reached [`legaia_engine_title::title::TitlePhase::Done`].
    pub(super) fn title_screen_sprite_draws(
        &self,
        surface_w: u32,
        surface_h: u32,
    ) -> Vec<legaia_engine_ui::SpriteDraw> {
        // Everything below the composition is state, not geometry: which
        // bands draw and how bright ([`boot_title_band_state`]). The
        // composition itself is `legaia_engine_ui::title_band_sprites`,
        // shared with the browser play page so neither host can place a band
        // the other does not.
        let Some(state) = boot_title_band_state(&self.boot_ui) else {
            return Vec::new();
        };
        let Some(assets) = self.title_screen.as_ref() else {
            return Vec::new();
        };
        let (_atlas_x, _atlas_y, atlas_w, atlas_h) = assets.rect;
        if atlas_w == 0 || atlas_h == 0 {
            return Vec::new();
        }
        // Share the canonical PSX framebuffer (320x240) stage with
        // every other boot-UI element so the title art aligns with
        // the save-select panel, slot pills, and cursor - all of
        // which use retail-pinned framebuffer coords.
        let (stage_origin, scale) = self.save_select_stage(surface_w, surface_h);
        let mut sprites = legaia_engine_ui::title_band_sprites(state, stage_origin, scale);
        if let Some(records) = assets.strip_records.as_ref() {
            legaia_engine_ui::retarget_title_strips(&mut sprites, records, scale);
        }
        sprites
    }

    /// **Deprecated path** kept as a no-disc fallback. The retail title
    /// menu now renders via `title_screen_sprite_draws` sampling the
    /// dedicated NEW GAME / CONTINUE sub-rects from the title TIM
    /// (PROT 0888 @ y=227..237). When the title atlas is present this
    /// method returns an empty vec so the title-TIM path is the
    /// single source of menu glyphs.
    ///
    /// Returns an empty vec when:
    /// - boot UI isn't on the title card ([`BootUiState::FrontEnd`]), or
    /// - the title session has already reached
    ///   [`legaia_engine_title::title::TitlePhase::Done`], or
    /// - the title-screen atlas IS uploaded (retail-faithful path
    ///   covers the menu rows itself), or
    /// - the menu-glyph atlas wasn't uploaded, or
    /// - the title phase isn't `MainMenu`.
    pub(super) fn title_menu_glyph_sprite_draws(
        &self,
        surface_w: u32,
        surface_h: u32,
    ) -> Vec<legaia_engine_ui::SpriteDraw> {
        let Some(session) = self.boot_ui.title_session() else {
            return Vec::new();
        };
        if self.menu_glyphs.is_none() {
            return Vec::new();
        }
        // When the title-screen atlas is loaded, the retail-faithful
        // path inside `title_screen_sprite_draws` already emits the
        // NEW GAME / CONTINUE rows from the title TIM itself - skip
        // the debug-atlas fallback to avoid double-rendering.
        if self.title_screen.is_some() {
            return Vec::new();
        }
        // The rows, the anchor and the phase selector are the page's too.
        legaia_engine_screens::title_screens::title_menu_glyph_draws(session, surface_w, surface_h)
    }
}

/// Which title-TIM bands the boot UI draws this frame, and how bright - the
/// state half of [`PlayWindowApp::title_screen_sprite_draws`].
///
/// Active during both the Title phases and the Continue boot sub-state. The
/// Continue arm is the retail backdrop, [`TitleBandState::backdrop`] at the
/// screen's ramp (`ContinueScreen::title_backdrop_shade`): the
/// menu overlay's `FUN_801DD35C` calls the title-strip drawer `FUN_801E0418`
/// at `0x801E0260` and then the dimmed art `FUN_801E02A4` with one brightness
/// byte, only while `_DAT_8007BB00` (the came-from-the-title word) is set -
/// the `lw v0,-0x4500(v0)` / `beq v0,zero,0x801E0270` pair at `0x801E01D0`.
/// Retail pivots to pure black once a slot is confirmed (NowChecking /
/// SlotPreview): the dialog + portrait grid + info panel are composed against
/// black, never the title art. The browser play page asks the same screen
/// (`boot_title_backdrop_visible`).
///
/// [`TitleBandState::backdrop`]: legaia_engine_ui::TitleBandState::backdrop
fn boot_title_band_state(boot_ui: &BootUiState) -> Option<legaia_engine_ui::TitleBandState> {
    match boot_ui {
        BootUiState::FrontEnd(fe) => fe
            .title_session()
            .and_then(legaia_engine_screens::title_screens::title_band_state),
        // The screen's own rule (`ContinueScreen::shows_title_backdrop`),
        // the browser play page's too.
        BootUiState::Continue(c) => c
            .title_backdrop_shade()
            .map(legaia_engine_ui::TitleBandState::backdrop),
        _ => None,
    }
}

#[cfg(test)]
mod title_backdrop_tests {
    use super::*;

    /// The native half of the save-select backdrop parity: the boot
    /// save-select resolves to the retail backdrop state, and that state
    /// composes as retail's title-strip stack (`FUN_801E0418`,
    /// `title_strip_sprites`) - the same five strips at the same dim the
    /// browser play page emits from `boot_title_backdrop_draws_json`
    /// (`web-play/tests/title_backdrop_parity.rs` pins that half off the
    /// disc).
    #[test]
    fn the_boot_save_select_draws_retails_title_strips() {
        let mut screen = legaia_engine_session::ContinueScreen::open([None, None]);
        // The window's 32-frame dim-in from the title's level.
        for _ in 0..32 {
            screen.step(0, [None, None]);
        }
        let state = boot_title_band_state(&BootUiState::Continue(screen))
            .expect("the save-select keeps the title behind it");
        let b = legaia_engine_ui::TITLE_BACKDROP_REST;
        assert_eq!(state, legaia_engine_ui::TitleBandState::backdrop(b));
        let origin = (7, 11);
        let drawn = legaia_engine_ui::title_band_sprites(state, origin, 3);
        let strips = legaia_engine_ui::title_strip_sprites(true, b, 1.0, origin, 3);
        assert_eq!(
            drawn.len(),
            5,
            "wordmark, NEW GAME, CONTINUE, TM, copyright"
        );
        assert_eq!(
            format!("{drawn:?}"),
            format!("{strips:?}"),
            "the backdrop is the title-strip drawer's output, sprite for sprite"
        );
    }

    /// No boot UI, no backdrop: the strips are the save-select's, not the
    /// field's.
    #[test]
    fn no_boot_ui_draws_no_title_strips() {
        assert!(boot_title_band_state(&BootUiState::Inactive).is_none());
    }
}
