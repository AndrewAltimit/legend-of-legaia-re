//! The native `play-window`'s half of the pause menu: the composition
//! context and the four entry points the window's text and sprite passes
//! call.
//!
//! The composition itself - which windows a screen frames, which painter
//! draws its title tab, where the modals sit in the sprite order and the
//! final stage scale - lives in
//! [`legaia_engine_ui::pause_menu`](legaia_engine_ui::pause_menu), and the
//! projection of the live `engine-core` sessions into its view structs in
//! [`legaia_engine_screens::pause_screens`]; the browser play page runs the
//! same two. What stays here is borrowing this window's holders into them.

use super::*;
use legaia_engine_screens::pause_screens;
use legaia_engine_ui::pause_menu::{MenuRects, PauseMenuCtx, PauseMenuDraws, held_notice};

impl PlayWindowApp {
    /// The shared pause-menu composition context for this frame: the font,
    /// the descriptor-rect resolver, the chrome atlas band rects (absent
    /// without a disc) and the boot-UI stage transform.
    pub(super) fn menu_ctx(&self, surface_w: u32, surface_h: u32) -> PauseMenuCtx<'_> {
        let (origin, scale) = self.save_select_stage(surface_w, surface_h);
        let rects = MenuRects::new(self.menu_window_table.as_ref())
            .with_live_origins(self.pause_window_origins())
            .with_goods_slots(self.session.host.world.accessory_slots())
            .with_options_popup(self.session.host.world.menu.widgets.options_popup_stamp());
        // The Items and Magic lists widen a column where the UI layout has
        // room for it (`MenuRects::fitting_list_columns`); retail's one
        // column otherwise.
        let preset = self.ui_layout();
        let cols = if preset == legaia_engine_camera::widescreen::UiLayoutPreset::Original {
            1
        } else {
            rects.fitting_list_columns(preset, &self.ui_layout_frame(surface_w, surface_h), 2)
        };
        let placed = legaia_engine_ui::ui_layout::places_windows(
            preset,
            legaia_engine_ui::ui_layout::UiGroup::Menu,
            &self.ui_layout_frame(surface_w, surface_h),
        );
        PauseMenuCtx {
            font: &self.font,
            rects: rects
                .with_list_columns(cols)
                .with_layout_placed(placed || self.pause_overlap_cut_late())
                .with_notice(
                    held_notice(
                        self.menu_runtime.spell_level_notice().is_some(),
                        self.menu_runtime.art_learned_notice().is_some(),
                    ),
                    &self.session.host.world.menu.widgets.closing_origins(),
                ),
            chrome: self.save_menu.as_ref().map(|a| &a.rects),
            origin,
            scale,
        }
    }

    /// `field_menu_dispatch::pause_overlap_cut_late` of the open menu.
    fn pause_overlap_cut_late(&self) -> bool {
        let BootUiState::FieldMenu { sub } = &self.boot_ui else {
            return false;
        };
        legaia_engine_menu_runtime::field_menu_dispatch::pause_overlap_cut_late(
            self.session.field_menu.as_ref(),
            sub.as_ref(),
        )
    }

    /// The pause menu's windows where the walker has them this frame
    /// (`field_menu_dispatch::pause_window_origins`), off the sub-session the
    /// boot-UI arm steps the slide lock with; `None` outside the pause menu.
    fn pause_window_origins(&self) -> Option<legaia_engine_ui::pause_menu::LiveWindowOrigins> {
        let BootUiState::FieldMenu { sub } = &self.boot_ui else {
            return None;
        };
        legaia_engine_menu_runtime::field_menu_dispatch::pause_window_origins(
            &self.session.host.world,
            self.session.field_menu.as_ref(),
            sub.as_ref(),
        )
    }

    /// One of the pause menu's draw lists through its carry
    /// (`pause_menu::PauseScreenCarry`): the screen a press is leaving stays
    /// on the press frame, and its closing windows slide out under the new
    /// screen. `text` picks the text pass's carry, else the sprite pass's.
    /// `marks` is what the screen's composition says of `now`
    /// (`PauseMenuDraws::text_marks`, `sprite_marks`).
    pub(super) fn carry_pause_draws(
        &self,
        now: Vec<TextDraw>,
        marks: legaia_engine_ui::pause_menu::CarryMarks,
        text: bool,
        surface_w: u32,
        surface_h: u32,
    ) -> Vec<TextDraw> {
        let origins = self.pause_window_origins();
        let state = match &self.boot_ui {
            BootUiState::FieldMenu { sub } => {
                legaia_engine_menu_runtime::field_menu_dispatch::pause_screen_carry(
                    &self.session.host.world,
                    self.session.field_menu.as_ref(),
                    sub.as_ref(),
                )
            }
            _ => None,
        };
        let (pending, closing) = state.unwrap_or_default();
        let ctx = self.menu_ctx(surface_w, surface_h);
        let carry = if text {
            &self.pause_text_carry
        } else {
            &self.pause_sprite_carry
        };
        // Where the UI layout moves the windows, they cover one another
        // where it puts them (`pause_menu::occlude_placed`, after the
        // layout).
        let mut carry = carry.borrow_mut();
        carry.set_defer_occlusion(
            self.pause_menu_placed_by_window(surface_w, surface_h) || self.pause_overlap_cut_late(),
        );
        carry.set_marks(marks);
        if !text && (pending || !closing.is_empty()) {
            carry.set_bobs(pause_screens::carried_bobs(
                &self.session.host.world,
                pending,
            ));
        }
        let out = carry.frame(
            now, origins, pending, &closing, &ctx.rects, ctx.origin, ctx.scale,
        );
        // The page composes the Save screen outside its carry.
        let saving = matches!(
            &self.boot_ui,
            BootUiState::FieldMenu {
                sub: Some(
                    legaia_engine_menu_runtime::field_menu_dispatch::FieldMenuSubsession::Save(_)
                )
            }
        );
        if saving && !pending && closing.is_empty() {
            carry.drop_held_draws();
        }
        out
    }

    /// Windows 6 and 5 - the pair the pause menu draws when the op-`0x49`
    /// entry context's kind byte is `0x0D`
    /// (`pause_screens::context_locked_screen_draws`).
    pub(super) fn context_locked_screen_draws(
        &self,
        surface_w: u32,
        surface_h: u32,
    ) -> PauseMenuDraws {
        let Some(menu) = self.session.field_menu.as_ref() else {
            return PauseMenuDraws::default();
        };
        pause_screens::context_locked_screen_draws(
            &self.menu_ctx(surface_w, surface_h),
            menu,
            &self.session.host.world,
        )
    }

    /// Windows 7 and 8 - the spell level-up and the art-learned notices -
    /// over the menu's text while the menu runtime holds the beat a leveled
    /// menu cast or a Hyper-Art book use armed
    /// (`MenuRuntime::arm_spell_level_notice`, `arm_art_learned_notice`).
    /// Retail's sub-screens open them with the one-command scripts
    /// `0x801E4D50` / `0x801E4D78` and `0x801E4C60` and stall for a press -
    /// the input side lives in the field-menu arm of `tick_boot_ui`.
    pub(super) fn add_menu_notice_texts(
        &self,
        surface_w: u32,
        surface_h: u32,
        texts: &mut Vec<TextDraw>,
    ) {
        legaia_engine_ui::pause_menu::add_notice_texts(
            &self.menu_ctx(surface_w, surface_h),
            self.menu_runtime
                .spell_level_notice()
                .map(|n| n.line.as_slice()),
            self.menu_runtime
                .art_learned_notice()
                .map(|n| n.lines.as_slice()),
            &mut self.pause_text_carry.borrow_mut(),
            texts,
        );
    }

    /// Top-level pause menu: the command list, the money / play-time box, the
    /// party overview panel and the save-refusal notice
    /// (`pause_screens::field_menu_root_draws`).
    ///
    /// The menu session lives on the `NativeSession` (the headless host of the
    /// CARD/menu mode); the window only renders it.
    pub(super) fn field_menu_root_draws(&self, surface_w: u32, surface_h: u32) -> PauseMenuDraws {
        let Some(menu) = self.session.field_menu.as_ref() else {
            return PauseMenuDraws::default();
        };
        pause_screens::field_menu_root_draws(
            &self.menu_ctx(surface_w, surface_h),
            menu,
            &self.session.host.world,
            self.save_flow.refusal().map(|r| r.message()),
        )
    }

    /// Build the draw lists for an active field-menu sub-session
    /// (`pause_screens::field_menu_sub_draws`). The Save sub-session is the
    /// exception - it renders through the save-select chrome stage
    /// (`save_select_chrome_sprite_draws` + `boot_ui_draws`) it shares with
    /// the boot Continue -> Load screen, and so is handled by its caller.
    pub(super) fn field_menu_sub_draws(
        &self,
        sub: &legaia_engine_menu_runtime::field_menu_dispatch::FieldMenuSubsession,
        surface_w: u32,
        surface_h: u32,
    ) -> PauseMenuDraws {
        pause_screens::field_menu_sub_draws(
            &self.menu_ctx(surface_w, surface_h),
            sub,
            Some(&self.session.host.world),
            self.menu_runtime.equip_info.as_ref(),
        )
    }

    /// Text half of the field menu's Load / Save sub-screen.
    ///
    /// Not part of [`Self::field_menu_sub_draws`]'s shared composition: this
    /// screen is the **save-select** surface, and the native window reaches
    /// the same one from the boot Continue -> Load path
    /// (`BootUiState::Continue`). Both go through `save_select_overlay`
    /// (the shared overlay model + composition) so the in-game and boot
    /// entries cannot drift from each other; hoisting only the pause half
    /// would have forked them. Pre-scaled to surface coords, so the caller
    /// must not scale it again.
    pub(super) fn field_save_sub_draws(
        &self,
        s: &legaia_engine_menus::save_select::SaveSelectSession,
        surface_w: u32,
        surface_h: u32,
    ) -> Vec<TextDraw> {
        self.save_select_overlay(&self.save_flow, s, surface_w, surface_h, true)
            .texts
    }
}
