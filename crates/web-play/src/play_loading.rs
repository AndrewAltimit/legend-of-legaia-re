//! The loading window on the play page: the shared window
//! (`legaia_engine_screens::load_window`, the native window's too) over this
//! page's long loads, and the page's half of keeping the game alive under it.
//!
//! The engine and its audio mix both run on the page's main thread, so a load
//! made in one call stops the picture and starves the output. The page
//! (`site/js/play-loading.js`) runs a load as a list of steps with a painted
//! frame between them instead. What it needs from the engine is here: the
//! window's pacing and draws, the music held under it, the output queue
//! filled ahead of each step ([`LegaiaRuntime::play_load_hold_audio`]), and
//! an entry whose render state is built by a second call
//! ([`LegaiaRuntime::play_load_split_entry`]).
//!
//! The retail-faithful session, and one that keeps retail's loading pauses,
//! never opens the window
//! ([`LegaiaRuntime::play_load_window_allowed`]), and a page that calls none
//! of this enters scenes exactly as before.

use legaia_engine_screens::load_window::load_window_draws;
use legaia_engine_ui::pause_menu::stage_transform;
use wasm_bindgen::prelude::*;

use crate::play_menu::quad_json;
use crate::runtime::LegaiaRuntime;

/// How long one call of [`LegaiaRuntime::play_load_prepare_map`] works, in
/// milliseconds: most of a frame.
const PREPARE_SLICE_MS: f64 = 12.0;

#[wasm_bindgen]
impl LegaiaRuntime {
    /// Whether this session may show the loading window: not under the
    /// retail-faithful switch or with retail's loading pauses kept, not in a
    /// room, whose other players' games go on, and not without the menu font.
    pub fn play_load_window_allowed(&mut self) -> bool {
        let skips_pauses = self
            .scene_host
            .host()
            .is_none_or(|h| h.world.toggles.skip_load_holds);
        !self.page_toggles.retail
            && self.netplay.is_none()
            && skips_pauses
            && self.ensure_menu_assets()
    }

    /// A load starts at page time `now` (ms). `place` is the name to show;
    /// `expected_ms` what the page expects it to take, negative when it
    /// cannot say. Returns whether the window opened: what is playing then
    /// carries on under it (`BootSession::begin_carried_load`) and the page
    /// runs the load in steps. `false` is a load too short for one, which
    /// the page runs in one call.
    pub fn play_load_begin(&mut self, now: f64, place: &str, expected_ms: f64) -> bool {
        self.load_window
            .begin(now, place, (expected_ms >= 0.0).then_some(expected_ms));
        let shown = self.load_window.visible();
        if shown && let Some(session) = self.scene_host.session_mut() {
            session.begin_carried_load();
        }
        shown
    }

    /// One display frame of the load at page time `now`: the window's pacing
    /// and the music under it. Returns `"idle"` (no load, or its window has
    /// gone), `"hold"` (the game behind it does not tick), `"leave"` (it is
    /// fading: the page runs the game's frames under it) or `"failed"`.
    pub fn play_load_frame(&mut self, now: f64) -> String {
        if self.load_window.holds_game()
            && let Some(session) = self.scene_host.session_mut()
        {
            session.step_carried_load();
        }
        if self.load_window.step(now)
            && let Some(session) = self.scene_host.session_mut()
        {
            session.release_carried_load();
        }
        if self.load_window.failed() {
            "failed"
        } else if self.load_window.holds_game() {
            "hold"
        } else if self.load_window.visible() {
            "leave"
        } else {
            "idle"
        }
        .to_string()
    }

    /// The load's steps are done.
    pub fn play_load_done(&mut self) {
        self.load_window.loaded();
    }

    /// A step failed: the window says why until [`Self::play_load_dismiss`],
    /// and what was playing plays on.
    pub fn play_load_fail(&mut self, reason: &str) {
        self.load_window.fail(reason);
        self.load_split_entry = false;
        if let Some(session) = self.scene_host.session_mut() {
            session.cancel_carried_load();
        }
    }

    /// Take the window down at once: a failure pressed away, or a load the
    /// player replaced with another.
    pub fn play_load_dismiss(&mut self) {
        self.load_window.dismiss();
        self.load_split_entry = false;
        if let Some(session) = self.scene_host.session_mut() {
            session.cancel_carried_load();
        }
    }

    /// The window at page time `now`, in surface pixels, in the shape of
    /// [`Self::play_menu_draws_json`]: `{"open", "sprites", "texts"}`.
    pub fn play_load_draws_json(&self, now: f64, surface_w: u32, surface_h: u32) -> String {
        const CLOSED: &str = r#"{"open":false,"sprites":[],"texts":[]}"#;
        let key =
            crate::pad_bindings::prompt_label("Cross").unwrap_or_else(|| "Any button".to_string());
        let (Some(picture), Some(assets)) = (
            self.load_window.picture(now, &key),
            self.menu_assets.as_ref(),
        ) else {
            return CLOSED.to_string();
        };
        let (origin, scale) = stage_transform(surface_w.max(1), surface_h.max(1));
        let d = load_window_draws(
            assets.font_ref(),
            assets.chrome_rects(),
            &picture,
            origin,
            scale,
        );
        serde_json::json!({
            "open": true,
            "sprites": d.sprites.iter().map(quad_json).collect::<Vec<_>>(),
            "texts": d.texts.iter().map(quad_json).collect::<Vec<_>>(),
        })
        .to_string()
    }

    /// Make the next New Game or resume entry leave its render state to a
    /// second call, [`Self::play_load_build_render_state`], so the page can
    /// paint between the two. The native window builds in that order too:
    /// the entry, then the scene's draws and actor binding.
    pub fn play_load_split_entry(&mut self) {
        self.load_split_entry = true;
    }

    /// Run a slice of pack map `map_id`'s preparation, ahead of the entry
    /// that will use it: `true` while more is left, so the page paints the
    /// window between two. The native window's preload worker does this work.
    pub fn play_load_prepare_map(&mut self, map_id: &str) -> bool {
        let Some(h) = self.scene_host.host_mut() else {
            return false;
        };
        crate::runtime::run_slice(PREPARE_SLICE_MS, || {
            h.step_expansion_map_preparation(map_id)
        })
    }

    /// The second half of a split entry. Throws when the scene cannot be
    /// drawn, as the entry itself does.
    pub fn play_load_build_render_state(&mut self) -> Result<(), JsValue> {
        if !std::mem::take(&mut self.load_split_entry) {
            return Ok(());
        }
        self.rebuild_render_state()
    }

    /// The place's name off the save waiting for [`Self::play_resume_save`],
    /// as the save carries it; empty for none.
    pub fn play_parked_place(&self) -> String {
        self.pending_card_resume
            .as_ref()
            .map(|p| p.place.clone())
            .unwrap_or_default()
    }

    /// Whether the page will show the loading window over the Continue
    /// screen's landing (`ContinueScreen::carry_music`).
    pub fn boot_continue_carry_music(&mut self, on: bool) {
        if let Some(screen) = self.boot_continue.as_mut() {
            screen.carry_music(on);
        }
    }

    /// Keep at least `ms` of mixed sound queued on the output, ahead of a
    /// step that holds the main thread; `0` lets the queue play back down to
    /// the page's own depth ([`Self::play_load_cut_audio`] drops it instead). No-op with audio down.
    pub fn play_load_hold_audio(&self, ms: u32) {
        #[cfg(target_arch = "wasm32")]
        if let Some(out) = self.audio_out.as_ref() {
            out.brace_for(ms);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = ms;
    }

    /// End a hold: the first `fade_ms` of what is queued fade out and the
    /// rest is dropped, however much a load held. With `cross` what is mixed
    /// from now on comes in under the fade (the music plays on, from where
    /// the engine has it); without, it is heard from the end of the fade.
    pub fn play_load_cut_audio(&self, fade_ms: u32, cross: bool) {
        #[cfg(target_arch = "wasm32")]
        if let Some(out) = self.audio_out.as_ref() {
            out.cut_queue(fade_ms, cross);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = (fade_ms, cross);
    }

    /// The load is `done` of `total` through, for the window's bar.
    pub fn play_load_progress(&mut self, done: u32, total: u32) {
        self.load_window.set_progress(done as usize, total as usize);
    }
}
