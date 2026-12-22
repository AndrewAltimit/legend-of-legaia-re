//! Timed notices the menu runtime owns: the point-card toast, the spell-level notice
//! and the art-learned notice.

use super::*;

impl MenuRuntime {
    /// The live Point Card toast's credit, or `None` when window 31 is not
    /// up. A host paints the window while this is `Some`; the number it
    /// prints is the **bank** (`World::minigames.point_card`), not this delta - retail
    /// hands `_DAT_800845B4` to the renderer.
    pub fn point_card_toast(&self) -> Option<i32> {
        self.point_card_toast
    }

    /// The live spell level-up notice (retail window 7), or `None` when no
    /// menu cast leveled a spell. A host paints the window while this is
    /// `Some` and routes the pad through
    /// [`Self::dismiss_menu_notice`] instead of the screen below.
    pub fn spell_level_notice(&self) -> Option<&legaia_engine_battle::magic_xp::SpellLevelNotice> {
        self.spell_level_notice.as_ref()
    }

    /// `true` while window 7 or window 8 holds the pad over its screen: the
    /// frame's confirm dismisses the notice, so the screen's own confirm cue
    /// ([`crate::field_menu_dispatch::pause_frame_blip`]) is not asked.
    pub fn notice_held(&self) -> bool {
        self.spell_level_notice.is_some() || self.art_learned_notice.is_some()
    }

    /// The live art-learned notice (retail window 8), or `None`.
    pub fn art_learned_notice(
        &self,
    ) -> Option<&legaia_engine_menus::pause_screens::ArtLearnedNotice> {
        self.art_learned_notice.as_ref()
    }

    /// Park a pause-menu art-learned notice on the window-8 beat - hosts
    /// take it off [`legaia_engine_core::world::MenuState::pending_art_notice`] after
    /// applying a finished Items screen.
    pub fn arm_art_learned_notice(
        &mut self,
        notice: legaia_engine_menus::pause_screens::ArtLearnedNotice,
    ) {
        self.art_learned_notice = Some(notice);
        self.notice_leaving = false;
    }

    /// Arm whichever of the window-7 / window-8 notices a finished pause-menu
    /// sub-session surfaced ([`crate::field_menu_dispatch::finish_subsession`]),
    /// taking them out of `finished`.
    pub fn arm_finished_notices(
        &mut self,
        finished: &mut crate::field_menu_dispatch::FinishedSubsession,
    ) {
        if let Some(n) = finished.spell_level_notice.take() {
            self.arm_spell_level_notice(n);
        }
        if let Some(n) = finished.art_learned_notice.take() {
            self.arm_art_learned_notice(n);
        }
    }

    /// Arm the window-7 / window-8 notices a use or cast raised with its
    /// screen still up ([`crate::field_menu_dispatch::take_raised_notices`]).
    /// Hosts call it after every
    /// [`crate::field_menu_dispatch::tick_open_subsession`]; the screen keeps
    /// drawing under the notice, as retail's apply sub-screens leave it.
    pub fn arm_raised_notices(&mut self, world: &mut World) {
        let raised = crate::field_menu_dispatch::take_raised_notices(world);
        if raised.spell_level_notice.is_some() || raised.art_learned_notice.is_some() {
            world.menu.apply_notice = true;
            self.notice_use_cue = raised.art_learned_notice.is_some();
        }
        if let Some(n) = raised.spell_level_notice {
            self.arm_spell_level_notice(n);
        }
        if let Some(n) = raised.art_learned_notice {
            self.arm_art_learned_notice(n);
        }
    }

    /// Park a menu-cast level-up on the window-7 beat - the engine's
    /// `FUN_80035C00` (hosts arm it with
    /// [`crate::field_menu_dispatch::apply_spell_outcome`]'s return).
    pub fn arm_spell_level_notice(
        &mut self,
        notice: legaia_engine_battle::magic_xp::SpellLevelNotice,
    ) {
        self.spell_level_notice = Some(notice);
        self.notice_leaving = false;
    }

    /// One frame of the notice hold (window 7 or 8). Retail's apply screens
    /// stall until the confirm or cancel mask fires, then close the window;
    /// the notice keeps drawing while it slides out. Returns `true` while the notice owns the
    /// frame, so the caller skips the screen below.
    ///
    /// REF: FUN_801D8308, FUN_801D9280, FUN_801D9594
    pub fn dismiss_menu_notice(
        &mut self,
        world: &mut World,
        cross: bool,
        circle: bool,
        triangle: bool,
    ) -> bool {
        if !self.notice_held() {
            return false;
        }
        if self.notice_leaving {
            // The screen below steps on while the window slides out; the
            // slide gate keeps the pad from it.
            if world.menu.widgets.slide_latch() == 0 {
                self.notice_leaving = false;
                self.spell_level_notice = None;
                self.art_learned_notice = None;
            }
            return false;
        }
        if cross || circle || triangle {
            // Off the window list (no overlay, or a notice with no apply
            // screen under it) there is nothing to slide out.
            if world.menu.apply_notice && world.menu.widget_scripts.is_some() {
                self.notice_leaving = true;
            } else {
                self.spell_level_notice = None;
                self.art_learned_notice = None;
            }
            world.menu.apply_notice = false;
        }
        true
    }

    /// What this frame's `pressed` edge sounds while a notice holds the pad
    /// ([`Self::notice_held`]); called once a frame. A book's use keys its
    /// `0x25` on the call after the confirm (`0x801D84B8`), which is the
    /// notice's first. The press that closes the art-learned notice
    /// keys `0x36` whichever mask it is on (`0x801D85AC`), the one that
    /// closes the spell notice nothing (`0x801D9474..0x801D94C4`,
    /// `0x801D97E0..0x801D9830`).
    pub fn notice_blip(
        &mut self,
        pressed: u16,
    ) -> Option<legaia_engine_menus::menu_cues::MenuBlip> {
        use legaia_engine_menus::menu_cues::MenuBlip;
        use legaia_engine_system::input::PadButton;
        if std::mem::take(&mut self.notice_use_cue) {
            return Some(MenuBlip::Use);
        }
        let closes =
            PadButton::Cross.mask() | PadButton::Circle.mask() | PadButton::Triangle.mask();
        (self.art_learned_notice.is_some() && !self.notice_leaving && pressed & closes != 0)
            .then_some(MenuBlip::Pick)
    }

    /// Credit the Point Card for a landed recipient-picker purchase and arm
    /// the window-31 paint flag.
    ///
    /// Gated on **holding** the card, not on the credit being non-zero:
    /// retail's toast is `FUN_80042F4C(0xFE) != 0`, so a sub-20-gold buy
    /// still shows the window with the bank unchanged. `credit` is the
    /// session's own `(price / 20) * 1`.
    pub(super) fn arm_point_card_toast(&mut self, world: &mut World, credit: i32) {
        if !world.point_card_held() {
            return;
        }
        world.minigames.point_card =
            legaia_engine_menus::shop::apply_point_card(world.minigames.point_card, credit);
        self.point_card_toast = Some(credit);
    }
}
