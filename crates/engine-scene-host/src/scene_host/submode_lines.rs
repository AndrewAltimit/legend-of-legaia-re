//! The field submode screens' line lists with their strings read off the
//! user's disc: the code lock (slot `0x21`), the flag window (slot `0x23`)
//! and the coin counter. Each screen's state and line builder is the
//! `World`'s (`legaia_engine_core::field_submode_code_lock`,
//! `field_submode_flag_window`, `field_submode_screen`); the host adds the
//! field-overlay strings (extraction entry `0897`) it alone can read.

use super::SceneHost;
use legaia_engine_core::field_submode_screen::coin_counter_lines;
use legaia_engine_core::incense_notice::FIELD_OVERLAY_PROT_INDEX;
use legaia_engine_field::field_overlay::field_overlay_cstr;
use legaia_engine_field::field_submode_code_lock::CODE_LOCK_HEADER_VA;
use legaia_engine_field::field_submode_flag_window::FLAG_WINDOW_LEGEND_VAS;
use legaia_engine_field::submode_panel::PanelLine;
use legaia_engine_minigames::slot_machine::COIN_ENTRY_WINDOW;

impl SceneHost {
    /// [`legaia_engine_core::world::World::code_lock_lines`] with the header read off the
    /// user's disc (the field overlay, extraction entry `0897`). The native
    /// window and the browser play page both draw this.
    pub fn code_lock_lines(&self) -> Vec<PanelLine> {
        if self.world.code_lock_offset().is_none() {
            return Vec::new();
        }
        let header = self
            .index
            .entry_bytes(FIELD_OVERLAY_PROT_INDEX)
            .ok()
            .and_then(|b| field_overlay_cstr(&b, CODE_LOCK_HEADER_VA).map(<[u8]>::to_vec))
            .unwrap_or_default();
        self.world.code_lock_lines(&header)
    }
}

impl SceneHost {
    /// [`legaia_engine_core::world::World::flag_window_lines`] with the legend read off the
    /// user's disc (the field overlay, extraction entry `0897`). The native
    /// window and the browser play page both draw this.
    pub fn flag_window_lines(&self) -> Vec<PanelLine> {
        if self.world.flag_window_offset().is_none() {
            return Vec::new();
        }
        let bytes = self.index.entry_bytes(FIELD_OVERLAY_PROT_INDEX).ok();
        let read = |va: u32| -> Vec<u8> {
            bytes
                .as_deref()
                .and_then(|b| field_overlay_cstr(b, va))
                .map(<[u8]>::to_vec)
                .unwrap_or_default()
        };
        let (a, b) = (
            read(FLAG_WINDOW_LEGEND_VAS[0]),
            read(FLAG_WINDOW_LEGEND_VAS[1]),
        );
        self.world.flag_window_lines([&a, &b])
    }
}

impl SceneHost {
    /// [`legaia_engine_core::field_submode_screen::coin_counter_lines`] with the labels read off the user's disc (the
    /// field overlay, extraction entry `0897`).
    pub fn coin_counter_lines(&self) -> Vec<PanelLine> {
        let screen = &self.world.field_vm.submode_screen;
        if screen.coin_window_offset(COIN_ENTRY_WINDOW).is_none() {
            return Vec::new();
        }
        let bytes = self.index.entry_bytes(FIELD_OVERLAY_PROT_INDEX).ok();
        coin_counter_lines(screen, |va| {
            bytes
                .as_deref()
                .and_then(|b| field_overlay_cstr(b, va))
                .map(<[u8]>::to_vec)
                .unwrap_or_default()
        })
    }
}

impl SceneHost {
    /// Every submode panel window's pieces this frame - the coin counter's,
    /// the floor picker's and the code lock's, whichever is up. Their boxes
    /// are [`legaia_engine_core::world::World::submode_panel_boxes`]; both
    /// hosts draw the two through `engine-screens::submode_panel_draws`.
    pub fn submode_panel_lines(&self) -> Vec<PanelLine> {
        let mut out = self.coin_counter_lines();
        out.extend(self.flag_window_lines());
        out.extend(self.code_lock_lines());
        out
    }
}
