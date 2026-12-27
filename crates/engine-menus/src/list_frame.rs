//! What a menu list window shows on each frame between its screen opening
//! and the hand resting on a row.
//!
//! The kind-4 list kernel `FUN_80032A44` is a draw routine that reads the
//! pad: the window walker `FUN_80031D00` calls it at the end of the screen
//! handler, so the handler sees what the kernel decided one frame later.
//! Three things follow, for every screen whose list the kernel drives (the
//! Use, Throw Out, Door of Wind, spell and equipment lists, and the shop's
//! buy and sell lists):
//!
//! - The list goes live (`_DAT_8007BB94 = 1`) from the handler's phase 1, the
//!   first frame the slide latch reads zero. Until then it draws no page
//!   arrows and no bobbing hand.
//! - The handler stages the item under the hand (`DAT_801E46B0`, which the
//!   info panels print) from the selection the previous draw left, so the
//!   panel follows the hand by a frame, and is first filled one frame after
//!   the list goes live. The Magic list's handler stages it on that frame.
//! - A confirm or a cancel is taken in the draw (`_DAT_8007BB94 = 2` / `3`)
//!   and acted on by the handler on the frame after.
//!
//! [`ListFrame`] is that state over the port's sessions, stepped once per
//! menu frame beside the slide lock ([`crate::menu_slide_lock`]).
//!
//! REF: FUN_80032A44, FUN_80031D00, FUN_801D7E50, FUN_801D8734, FUN_801D9110,
//! FUN_801D9C14

use crate::menu_slide_lock::MenuScreen;

/// Sub-screens whose phase 0 stores zero in the staged id `DAT_801E46B0`:
/// the Items command window, the two Magic pickers, the Equip slot browse
/// and candidate list, and the shop's root. The Use and Throw Out lists
/// (`0x06`, `0x07`) keep it.
const CLEARS_STAGED: &[u8] = &[0x05, 0x0E, 0x0F, 0x13, 0x14, 0x1A];

/// Sub-screens whose handler stages the row on the frame it makes the list
/// live: the phase-1 arm of the Magic list (`FUN_801D9110`, `0x801D91BC`)
/// runs on into the phase-2 store of `DAT_801E46B0`. The other handlers
/// leave phase 1 for the window walk.
const STAGES_AT_ONCE: &[u8] = &[0x0F];

/// The row an info panel describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StagedRow {
    /// The row under the hand: no frame state to go by.
    #[default]
    Hovered,
    /// What the handler staged, `None` while the staged id is zero.
    Row(Option<usize>),
}

impl StagedRow {
    /// The row to describe with the hand on `hovered`.
    pub fn resolve(self, hovered: usize) -> Option<usize> {
        match self {
            Self::Hovered => Some(hovered),
            Self::Row(row) => row,
        }
    }
}

/// How a list window draws this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListView {
    /// The kernel drives the list: bobbing hand, blinking page arrows.
    pub live: bool,
    pub staged: StagedRow,
}

impl Default for ListView {
    /// A settled list, the panel on the hand's row.
    fn default() -> Self {
        Self {
            live: true,
            staged: StagedRow::Hovered,
        }
    }
}

/// The frame state of the list window the open menu screen drives (module
/// docs).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListFrame {
    screen: Option<MenuScreen>,
    /// Frames the kernel has driven the list on this screen.
    live: u16,
    staged: Option<usize>,
    /// A confirm or cancel the draw took, for the next frame's handler.
    held: u16,
}

impl ListFrame {
    /// One menu frame, before the screen ticks. `row` is the list's selected
    /// row as the last draw left it, `None` on a screen with no kernel list;
    /// `open` is the slide lock's answer.
    pub fn step(&mut self, screen: Option<MenuScreen>, row: Option<usize>, open: bool) {
        let entered = self.screen != screen;
        if entered {
            if screen.is_none_or(|s| {
                CLEARS_STAGED.contains(&s.subscreen)
                    && self.screen.map(|p| p.subscreen) != Some(s.subscreen)
            }) {
                self.staged = None;
            }
            self.screen = screen;
            self.live = 0;
            self.held = 0;
        }
        let Some(row) = row else {
            return;
        };
        if open {
            self.live = self.live.saturating_add(1);
            let at_once = screen.is_some_and(|s| STAGES_AT_ONCE.contains(&s.subscreen));
            if self.live > 1 || at_once {
                self.staged = Some(row);
            }
        }
    }

    /// How the list on `screen` draws. A screen the state has not seen (the
    /// frame a press requested it, or a host that steps no frames) draws
    /// settled.
    pub fn view(&self, screen: MenuScreen) -> ListView {
        if self.screen != Some(screen) {
            return ListView::default();
        }
        ListView {
            live: self.live > 0,
            staged: StagedRow::Row(self.staged),
        }
    }

    /// Whether the kernel drives the list.
    pub fn is_live(&self) -> bool {
        self.live > 0
    }

    /// The staged row, `None` while the staged id is zero.
    pub fn staged(&self) -> Option<usize> {
        self.staged
    }

    /// The handler zeroed the staged id outside a phase 0 (a sale of the
    /// whole stack, `0x801DBF90`).
    pub fn clear_staged(&mut self) {
        self.staged = None;
    }

    /// Route this frame's edge through the list: a direction goes straight
    /// in, one of the `decide` buttons (confirm, cancel) is kept for the next
    /// frame, when it comes back alone.
    pub fn take_edge(&mut self, edge: u16, decide: u16) -> u16 {
        let held = std::mem::take(&mut self.held);
        if held != 0 {
            return held;
        }
        self.held = edge & decide;
        edge & !decide
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: MenuScreen = MenuScreen::at(0x06);

    #[test]
    fn the_panel_follows_the_hand_by_a_frame() {
        let mut f = ListFrame::default();
        f.step(Some(MenuScreen::at(0x05)), None, true);
        // Phase 0: static, nothing staged.
        f.step(Some(LIST), Some(0), false);
        assert_eq!(
            f.view(LIST),
            ListView {
                live: false,
                staged: StagedRow::Row(None)
            }
        );
        // Phase 1 makes it live, the frame after stages the row.
        f.step(Some(LIST), Some(0), true);
        assert!(f.view(LIST).live);
        assert_eq!(f.view(LIST).staged, StagedRow::Row(None));
        f.step(Some(LIST), Some(0), true);
        assert_eq!(f.view(LIST).staged, StagedRow::Row(Some(0)));
        // The hand moves in this frame's step; the next one stages it.
        f.step(Some(LIST), Some(3), true);
        assert_eq!(f.view(LIST).staged, StagedRow::Row(Some(3)));
    }

    #[test]
    fn a_target_step_keeps_the_staged_row_and_the_command_window_drops_it() {
        let mut f = ListFrame::default();
        for _ in 0..3 {
            f.step(Some(LIST), Some(2), true);
        }
        f.step(Some(MenuScreen::at(0x0A)), None, false);
        f.step(Some(LIST), Some(2), false);
        assert_eq!(f.view(LIST).staged, StagedRow::Row(Some(2)));
        assert!(!f.view(LIST).live);
        f.step(Some(MenuScreen::at(0x05)), None, true);
        f.step(Some(LIST), Some(2), false);
        assert_eq!(f.view(LIST).staged, StagedRow::Row(None));
    }

    #[test]
    fn a_confirm_reaches_the_screen_a_frame_on_and_a_step_does_not_wait() {
        let mut f = ListFrame::default();
        assert_eq!(f.take_edge(0x0040, 0x6000), 0x0040);
        assert_eq!(f.take_edge(0x4000, 0x6000), 0);
        assert_eq!(f.take_edge(0, 0x6000), 0x4000);
        assert_eq!(f.take_edge(0, 0x6000), 0);
    }

    #[test]
    fn an_unseen_screen_draws_settled() {
        assert_eq!(ListFrame::default().view(LIST), ListView::default());
    }
}
