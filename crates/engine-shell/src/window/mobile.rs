//! The play window where a [`platform`](crate::platform) is installed: a
//! phone or a handheld.
//!
//! Once a frame, ahead of the controller poll, [`PlayWindowApp::platform_frame`]
//! takes the platform's events. A finger off the on-screen controls works the
//! settings panel while that is up and turns the camera otherwise; Back, the
//! menu button and the three-finger hold open the panel.
//!
//! The system may take the app off the screen at any moment and end it there
//! without asking. So leaving the screen closes the sound device and writes
//! the running game to [`INTERRUPTED_SAVE`], which the launcher offers to
//! continue. A fight or a scripted scene cannot be saved; for those the copy
//! is the last one taken before it began.

use super::settings_panel::PanelPage;
use super::*;
use crate::launcher::{INTERRUPTED_SAVE, Lineage, SaveMark, run_away};
use crate::touch_host::{TouchHost, Ui};
use std::time::{Duration, Instant};

/// How often a game that could be saved is copied to memory.
const SNAPSHOT_EVERY: Duration = Duration::from_secs(20);

/// Diagnostic: a launcher-started desktop game panics this many seconds in,
/// so the crash copy and the launcher's offer can be seen end to end.
const PANIC_AFTER_ENV: &str = "LEGAIA_DIAG_PANIC_AFTER_SECS";
/// The camera's drag rates are per pixel of the desktop's default window.
const DRAG_REFERENCE_WIDTH: f32 = 960.0;

#[derive(Default)]
pub(in crate::window) struct MobileWindow {
    pub(in crate::window) touch: TouchHost,
    /// The app is off the screen; another app has the sound.
    away: bool,
    silenced: bool,
    snapshot: Option<Vec<u8>>,
    snapshot_at: Option<Instant>,
    /// Which play the copies are of; `None` until one is made.
    lineage: Option<Lineage>,
    /// The saves this session wrote and the point each was written at.
    saves: Vec<(SaveMark, Lineage)>,
    diag_at: Option<Instant>,
    /// Frames drawn since `fps_since`, for the state line.
    fps_count: u32,
    fps_since: Option<Instant>,
    fps: f32,
}

impl MobileWindow {
    pub(in crate::window) fn quiet(&self) -> bool {
        self.away || self.silenced
    }
}

impl PlayWindowApp {
    pub(in crate::window) fn platform_frame(&mut self) {
        if crate::platform::get().is_none() {
            return;
        }
        let events = self.mobile.touch.take_input(
            self.win.renderer.as_ref(),
            self.gamepad.as_mut(),
            &self.options_state,
        );
        for e in events {
            self.mobile_event(e);
        }
        // No keyboard hint on a phone: until a controller is pressed the
        // prompts name the on-screen buttons.
        if self.last_pad.is_none() {
            self.last_pad = Some(TOUCH_STYLE);
            self.pad_identified = None;
        }
        self.mobile.fps_count += 1;
        let since = *self.mobile.fps_since.get_or_insert_with(Instant::now);
        if since.elapsed() >= Duration::from_secs(2) {
            self.mobile.fps = self.mobile.fps_count as f32 / since.elapsed().as_secs_f32();
            self.mobile.fps_count = 0;
            self.mobile.fps_since = Some(Instant::now());
        }
        let mut at = self.mobile.diag_at.take();
        crate::platform::diag_line(&mut at, || self.diag_state());
        self.mobile.diag_at = at;
        if !self.mobile.away {
            self.keep_snapshot();
            if let Some(out) = self.session.audio.as_ref()
                && out.device_lost()
            {
                log::info!("audio: the output changed; opening it again");
                out.set_device_open(false);
                out.set_device_open(true);
            }
        }
    }

    fn mobile_event(&mut self, e: Ui) {
        match e {
            Ui::Tap(x, y) | Ui::LongPress(x, y) if self.panel_holds_game() => {
                self.cursor_x = f64::from(x);
                self.cursor_y = f64::from(y);
                self.last_pad = Some(TOUCH_STYLE);
                self.pad_identified = None;
                self.panel_tap(if matches!(e, Ui::LongPress(..)) {
                    winit::event::MouseButton::Right
                } else {
                    winit::event::MouseButton::Left
                });
            }
            Ui::Tap(..) | Ui::LongPress(..) => {}
            Ui::Drag { dy, .. } if self.panel_holds_game() => {
                let rows = dy / self.panel_row_pixels();
                self.panel_wheel(rows);
            }
            Ui::Drag { dx, dy, .. } => {
                // The drag is in window pixels, whatever the frame is laid out in.
                let w = (self.win.renderer.as_ref()).map_or(1, |r| r.presented_size().0);
                let k = DRAG_REFERENCE_WIDTH / w.max(1) as f32;
                self.orbit_drag(dx * k, dy * k);
            }
            Ui::Settings | Ui::Back => {
                if self.hotkey_help {
                    self.hotkey_help = false;
                } else {
                    self.open_panel();
                    if e == Ui::Settings && self.panel_page() == PanelPage::Settings {
                        self.panel_to_touch_rows();
                    }
                }
            }
            Ui::Key(code, pressed) => {
                let state = if pressed {
                    ElementState::Pressed
                } else {
                    ElementState::Released
                };
                // Escape quits a desktop window; here it is Back.
                if code == KeyCode::Escape {
                    if pressed {
                        self.mobile_event(Ui::Back);
                    }
                } else {
                    self.handle_key(code, state);
                }
            }
            Ui::Foreground(on) => self.set_away(!on),
            Ui::AudioFocus(on) => {
                self.mobile.silenced = !on;
                self.hold_audio_for_focus(self.focus_paused);
            }
        }
    }

    fn set_away(&mut self, away: bool) {
        if std::mem::replace(&mut self.mobile.away, away) == away {
            return;
        }
        log::info!(
            "app {} the screen",
            if away { "left" } else { "is back on" }
        );
        self.hold_audio_for_focus(self.focus_paused);
        if let Some(out) = self.session.audio.as_ref() {
            out.set_device_open(!away);
        }
        if away {
            self.mobile.snapshot_at = None;
            self.keep_snapshot();
            self.write_snapshot();
        }
        run_away(away);
    }

    /// The desktop's share of the above, for a game the launcher started:
    /// the same recent copy, written to disk as it changes and held where
    /// the panic hook writes it (`launcher::publish_crash_copy`), so a crash
    /// loses at most the last [`SNAPSHOT_EVERY`] of play. A game started any
    /// other way keeps none.
    pub(in crate::window) fn desktop_frame(&mut self) {
        if crate::platform::get().is_some() || !self.from_launcher {
            return;
        }
        let (had, at) = (self.mobile.snapshot.is_some(), self.mobile.snapshot_at);
        self.keep_snapshot();
        if self.mobile.snapshot_at != at || had != self.mobile.snapshot.is_some() {
            let copy = self.mobile.snapshot.take();
            let kept = copy.as_deref().map(|c| self.stamped(c));
            self.mobile.snapshot = copy;
            crate::launcher::publish_crash_copy(kept);
        }
        // A test of the crash path: panic this many seconds in.
        static PANIC_AT: std::sync::OnceLock<Option<Instant>> = std::sync::OnceLock::new();
        let at = PANIC_AT.get_or_init(|| {
            let secs: u64 = std::env::var(PANIC_AFTER_ENV).ok()?.parse().ok()?;
            Some(Instant::now() + Duration::from_secs(secs))
        });
        if at.is_some_and(|t| Instant::now() >= t) {
            panic!("{PANIC_AFTER_ENV}: the crash path's test panic");
        }
    }

    /// Whether the running game could be written down right now.
    fn can_snapshot(&self) -> bool {
        self.quick_save_situation().can_keep_copy()
    }

    /// Keep a recent copy of the game in memory while it can be taken. At the
    /// title there is no game, so there is no copy.
    fn keep_snapshot(&mut self) {
        if matches!(
            self.boot_ui,
            BootUiState::FrontEnd(_) | BootUiState::Continue(_)
        ) {
            if self.mobile.snapshot.take().is_some() {
                self.forget_interrupted_save();
            }
            return;
        }
        let due = self
            .mobile
            .snapshot_at
            .is_none_or(|t| t.elapsed() >= SNAPSHOT_EVERY);
        if due && self.can_snapshot() {
            use legaia_engine_save_state::WorldSaveState as _;
            let took = Instant::now();
            let resume = self.session.current_resume();
            self.mobile.snapshot = Some(
                self.session
                    .host
                    .world
                    .save_full()
                    .write_with_resume(&resume),
            );
            self.mobile.snapshot_at = Some(Instant::now());
            log::debug!(
                "kept a copy of the game ({} bytes, {:.1} ms)",
                self.mobile.snapshot.as_ref().map_or(0, Vec::len),
                took.elapsed().as_secs_f64() * 1e3
            );
        }
    }

    /// The game goes on from the copy or save file `bytes`, read when the
    /// window was started on it.
    pub(in crate::window) fn resumes_copy(&mut self, bytes: &[u8]) {
        self.mobile.lineage = Some(Lineage::resuming(bytes));
    }

    /// The session wrote `sf` to a card or the quick-save slot.
    pub(in crate::window) fn note_save_written(&mut self, sf: &legaia_save::SaveFile, scene: &str) {
        let at = self.mobile.lineage.get_or_insert_with(Lineage::fresh);
        let mark = SaveMark::of(sf, scene);
        self.mobile.saves.retain(|(m, _)| *m != mark);
        self.mobile.saves.push((mark, at.clone()));
    }

    /// Another game takes the running one's place: a save this session wrote
    /// (`loaded`, by its [`SaveMark`]) goes on from where it was written,
    /// anything else (a New Game, another save) goes back to no copy.
    pub(in crate::window) fn begin_play(&mut self, loaded: Option<&SaveMark>) {
        let from = loaded.and_then(|m| self.mobile.saves.iter().find(|(s, _)| s == m));
        self.mobile.lineage = Some(from.map_or_else(Lineage::fresh, |(_, at)| at.resumed()));
        // The copy held is of the game that was replaced.
        self.mobile.snapshot = None;
        self.mobile.snapshot_at = None;
    }

    fn stamped(&mut self, copy: &[u8]) -> Vec<u8> {
        self.mobile
            .lineage
            .get_or_insert_with(Lineage::fresh)
            .stamp(copy)
    }

    fn write_snapshot(&self) {
        let Some(bytes) = &self.mobile.snapshot else {
            return;
        };
        let tmp = format!("{INTERRUPTED_SAVE}.tmp");
        match std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, INTERRUPTED_SAVE)) {
            Ok(()) => log::info!("kept the running game in {INTERRUPTED_SAVE}"),
            Err(e) => {
                log::warn!("could not keep the running game: {e}");
                let _ = std::fs::remove_file(&tmp);
            }
        }
    }

    /// The screen that is up, for the state line and the test control server.
    pub(in crate::window) fn screen_name(&self) -> &'static str {
        match &self.boot_ui {
            BootUiState::Inactive => "game",
            BootUiState::FrontEnd(f) => match f.screen() {
                legaia_engine_session::front_end::FrontEndScreen::Logos(_) => "logos",
                legaia_engine_session::front_end::FrontEndScreen::Title(_) => "title",
            },
            BootUiState::Continue(_) => "continue",
            BootUiState::FieldMenu { .. } => "menu",
            BootUiState::RunRules => "rules",
            BootUiState::GameOver(_) => "game-over",
            BootUiState::BossRush => "boss-rush",
        }
    }

    /// The line the emulator tests read: what is on the screen and what the
    /// controls hold.
    fn diag_state(&self) -> String {
        let screen = self.screen_name();
        let controllers = crate::platform::get().map_or(0, |p| p.controllers().len());
        let row = if self.hotkey_help {
            super::settings_panel::settings_rows()
                .get(self.settings_cursor)
                .map_or("", |r| r.label())
        } else {
            ""
        };
        format!(
            "window screen={screen} mode={:?} scene={} frames={} fps={:.1} movie={} panel={} row={row:?} \
             touch={} controllers={controllers} pad={:#06x} away={} silenced={} paused={} \
             snapshot={} save={} touch_controls={:?} touch_return={} touch_hide={} player={},{}",
            self.session.host.world.mode,
            self.session
                .host
                .scene
                .as_ref()
                .map_or("-", |s| s.name.as_str()),
            self.session.frames,
            self.mobile.fps,
            self.cutscene.is_some(),
            self.hotkey_help,
            self.mobile.touch.shown(),
            self.pad | self.gamepad_held,
            self.mobile.away,
            self.mobile.silenced,
            self.focus_paused,
            self.mobile.snapshot.is_some(),
            self.can_snapshot(),
            self.options_state.touch_controls,
            self.options_state.touch_return,
            self.options_state.touch_hide_on_pad,
            self.session.host.world.fog_player_world_pos()[0],
            self.session.host.world.fog_player_world_pos()[2],
        )
    }

    /// The game as quitting now would keep it for the launcher's *Resume
    /// game*: as it stands, or from shortly before a fight or a scene that is
    /// running. `None` with no game on the screen, on the game-over screen
    /// (the last save is where that goes back to), in the original-game mode
    /// (which keeps what the player saved, as the console does) and for a
    /// game no launcher started.
    fn copy_on_quit(&mut self) -> Option<Vec<u8>> {
        if !self.from_launcher
            || crate::platform::get().is_some()
            || self.retail_session()
            || !self.game_on_screen()
        {
            return None;
        }
        if self.can_snapshot() {
            use legaia_engine_save_state::WorldSaveState as _;
            let resume = self.session.current_resume();
            let world = &mut self.session.host.world;
            return Some(world.save_full().write_with_resume(&resume));
        }
        self.mobile.snapshot.clone()
    }

    fn game_on_screen(&self) -> bool {
        matches!(
            self.boot_ui,
            BootUiState::Inactive | BootUiState::FieldMenu { .. }
        )
    }

    /// Drop the copy held in memory: the run it is of has ended.
    pub(in crate::window) fn drop_snapshot(&mut self) {
        self.mobile.snapshot = None;
    }

    /// What the quit prompt says about the game in progress: whether it is
    /// kept. `None` where there is no game to lose.
    pub(in crate::window) fn quit_note(&self) -> Option<&'static str> {
        if !self.game_on_screen() || self.load.window.visible() {
            return None;
        }
        let kept = self.from_launcher && crate::platform::get().is_none() && !self.retail_session();
        Some(if kept && self.can_snapshot() {
            "The launcher's Resume game goes on from here"
        } else if kept && self.mobile.snapshot.is_some() {
            "Resume game goes on from before this scene"
        } else {
            "What you have not saved will be lost"
        })
    }

    /// The player quits, or leaves for the title: what [`Self::copy_on_quit`] keeps becomes the
    /// launcher's [`crate::launcher::LEFT_OFF_SAVE`], in place of the crash
    /// copy.
    /// `false` when it could not be written; the crash copy is still there
    /// then, and is offered instead.
    pub(in crate::window) fn leave_game(&mut self) -> bool {
        if let Some(copy) = self.copy_on_quit() {
            let copy = self.stamped(&copy);
            match crate::launcher::keep_left_off(&copy) {
                Ok(()) => log::info!("kept the game for Resume game"),
                Err(e) => {
                    log::warn!("could not keep the game: {e}");
                    return false;
                }
            }
        }
        self.forget_interrupted_save();
        true
    }

    /// The player left the game by choice: its crash copy goes.
    fn forget_interrupted_save(&self) {
        if crate::platform::get().is_some() {
            let _ = std::fs::remove_file(INTERRUPTED_SAVE);
        } else {
            crate::launcher::forget_crash_copy();
        }
    }

    /// The same for a phone's game, whose launcher is this process's other
    /// window. A game resumed and left before it took a copy of its own is
    /// still only in the file it was resumed from.
    pub(in crate::window) fn leave_platform_game(&self) {
        if self.mobile.snapshot.is_some() {
            self.forget_interrupted_save();
        }
    }
}

/// The prompts' words while the screen is what was used last: the on-screen
/// buttons carry the PlayStation's shapes.
pub(in crate::window) const TOUCH_STYLE: legaia_engine_system::gamepad::PadStyle =
    legaia_engine_system::gamepad::PadStyle {
        glyphs: legaia_engine_system::gamepad::GlyphSet::Touch,
        space: legaia_engine_system::gamepad::ButtonSpace::Standard,
    };
