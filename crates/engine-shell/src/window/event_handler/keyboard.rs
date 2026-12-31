//! `KeyboardInput` window-event handler: the `Escape` quit, then
//! [`PlayWindowApp::handle_key`]'s ordered key arms, ending in the pad
//! mapping.

use super::super::*;
use crate::window::app_state::escape_quits;

#[path = "keyboard/debug_spawn_keys.rs"]
mod debug_spawn_keys;
#[path = "keyboard/minigame_keys.rs"]
mod minigame_keys;
#[path = "keyboard/option_keys.rs"]
mod option_keys;

impl PlayWindowApp {
    pub(super) fn handle_keyboard(
        &mut self,
        evl: &ActiveEventLoop,
        code: KeyCode,
        state: ElementState,
    ) {
        if self.seed_editor_key(code, state) {
            return;
        }
        if matches!(code, KeyCode::Escape) {
            // Held keys repeat as a stream of `Pressed` events; only the
            // leading edge counts, or holding Escape would confirm itself.
            match state {
                ElementState::Released => {
                    self.keys_down.remove(&code);
                }
                ElementState::Pressed if self.keys_down.insert(code) => {
                    if self.escape_press(std::time::Instant::now()) {
                        if let Some(log) = self.record_log.as_mut()
                            && let Err(e) = log.flush()
                        {
                            log::error!("record: flush on Escape failed: {e:#}");
                        }
                        evl.exit();
                    }
                }
                ElementState::Pressed => {}
            }
            return;
        }
        if code == KeyCode::Backspace
            && state == ElementState::Pressed
            && self.from_launcher
            && escape_quits(self.quit_prompt, std::time::Instant::now())
        {
            self.to_launcher = true;
            return;
        }
        if self.fullscreen_key(code, state) {
            return;
        }
        self.handle_key(code, state);
    }

    /// A leading-edge `Escape` short of leaving: `Esc` goes back one level
    /// and arms the quit prompt only at a root, and `true` says this press
    /// confirms a prompt still up. The caller owns the exit, so
    /// `--key-script` presses Esc through here and never quits.
    ///
    /// Back, innermost first: an armed reset on the `F12` panel is taken
    /// back, then the panel closes, then the offline Multiplayer screen
    /// closes; inside a menu ([`FrontEndScreens::escape_action`]: the pause
    /// menu and its screens, the title's Continue, the rules screen) the key
    /// taps the menu's back button, Circle, for one tick. The field, a
    /// battle, the title card and the game-over panel are roots.
    ///
    /// [`FrontEndScreens::escape_action`]: legaia_engine_session::hotkeys::FrontEndScreens::escape_action
    pub(in crate::window) fn escape_press(&mut self, now: std::time::Instant) -> bool {
        use legaia_engine_session::hotkeys::ESCAPE_BACK_BUTTON;
        if self.load.window.visible() {
            // The window's one press, back from a failed load; dropped
            // while it loads.
            self.pad_taps.press(ESCAPE_BACK_BUTTON.mask());
            return false;
        }
        if self.hotkey_help {
            // On the panel, Esc takes an armed reset back, else closes it.
            if self.settings_reset == crate::window::settings_panel::SettingsReset::Armed {
                self.settings_reset = Default::default();
            } else if self.keys_reset == crate::window::hud::KeysReset::Armed {
                self.keys_reset = Default::default();
            } else {
                self.hotkey_help = false;
            }
            return false;
        }
        if self.netplay.is_none() && self.netplay_menu_up() {
            self.netplay_menu = None;
            return false;
        }
        // The room screen closes on its Circle, which `Esc` is there as on
        // the panel (`netplay_panel_keys`).
        if self.netplay.is_some() && self.netplay_panel_keys() {
            self.pad_taps
                .press(legaia_engine_system::input::PadButton::Circle.mask());
            return false;
        }
        if self.escape_taps_back() {
            // The menu reads the tap as a Circle press, a controller's or a
            // key's alike; a prompt armed at the root no longer stands.
            self.pad_taps.press(ESCAPE_BACK_BUTTON.mask());
            self.quit_prompt = None;
            return false;
        }
        if escape_quits(self.quit_prompt, now) {
            return true;
        }
        log::info!("Escape: press it again to quit");
        self.quit_prompt = Some(now);
        false
    }

    /// Whether `Esc` now taps the menu's back button: no panel or
    /// Multiplayer screen to close first, and a menu up
    /// ([`legaia_engine_session::hotkeys::FrontEndScreens::escape_action`]).
    pub(in crate::window) fn escape_taps_back(&self) -> bool {
        let rules = matches!(self.boot_ui, BootUiState::RunRules);
        !self.hotkey_help
            && !(self.netplay.is_none() && self.netplay_menu_up())
            && self.front_end_screens().escape_action(rules)
                == legaia_engine_session::hotkeys::EscapeAction::Back
    }

    /// Whether closing the window asks first: a game is in progress (not the
    /// title's screens, nor the loading window, which would hide the
    /// question and has nothing to lose, nor a start whose first tick has not
    /// run) and no capture drives the window.
    pub(in crate::window) fn close_needs_confirm(&self) -> bool {
        self.screenshot.is_none()
            && !self.load.window.visible()
            && self.session.frames > 0
            && matches!(
                self.boot_ui,
                BootUiState::Inactive | BootUiState::FieldMenu { .. }
            )
    }

    /// A close request (the title bar's close, `Alt+F4`) during a game:
    /// `true` when it confirms a prompt still up, otherwise it arms the
    /// prompt and says so.
    pub(in crate::window) fn close_press(&mut self, now: std::time::Instant) -> bool {
        if escape_quits(self.close_prompt, now) {
            return true;
        }
        log::info!("close: close the window again to quit");
        self.close_prompt = Some(now);
        false
    }

    /// `F11`, or `Alt+Enter`: borderless fullscreen on or off, remembered
    /// in the options file. Window chrome on keys outside the pad bindings
    /// (Enter alone stays Start). Only the leading edge toggles.
    fn fullscreen_key(&mut self, code: KeyCode, state: ElementState) -> bool {
        let enter = matches!(code, KeyCode::Enter | KeyCode::NumpadEnter);
        let ours = code == KeyCode::F11 || (enter && (self.alt_held || self.fullscreen_key_held));
        if !ours {
            return false;
        }
        match state {
            ElementState::Pressed if !self.fullscreen_key_held => {
                self.fullscreen_key_held = true;
                let on = !self.win.is_fullscreen();
                self.win.set_fullscreen(on);
                self.options_state.fullscreen = on;
                self.persist_and_apply_options();
                self.show_notice(format!("Fullscreen: {}", if on { "on" } else { "off" }));
            }
            ElementState::Released => self.fullscreen_key_held = false,
            ElementState::Pressed => {}
        }
        true
    }

    /// The window to open: the launch flags over the persisted options. A
    /// `--screenshot` run ignores the persisted pair, so a capture's surface
    /// never depends on what a player last chose.
    pub(in crate::window) fn window_setup(&self) -> legaia_engine_render::window::WindowSetup {
        use legaia_engine_render::window::WindowSetup;
        let persisted = self.screenshot.is_none();
        let fullscreen = self
            .window_launch
            .fullscreen
            .unwrap_or(persisted && self.options_state.fullscreen);
        let scale = self.window_launch.scale.unwrap_or(if persisted {
            self.options_state.window_scale
        } else {
            WindowSetup::DEFAULT_SCALE
        });
        // A capture of a window of any shape (a widescreen layout on a
        // 1080-line surface): `LEGAIA_SCREENSHOT_WINDOW=WxH`, scripted runs
        // only, logical pixels.
        if !persisted
            && let Some((w, h)) = std::env::var("LEGAIA_SCREENSHOT_WINDOW")
                .ok()
                .and_then(|v| {
                    let (w, h) = v.trim().split_once('x')?;
                    Some((w.parse::<f64>().ok()?, h.parse::<f64>().ok()?))
                })
        {
            return WindowSetup {
                logical_size: (w, h),
                ..WindowSetup::scaled(scale, fullscreen)
            };
        }
        WindowSetup::scaled(scale, fullscreen)
    }

    /// Every key arm except the `Escape` quit, which is the only one that
    /// needs the event loop.
    ///
    /// Split out so the `--key-script` harness can deliver the same events a
    /// player's keyboard does without an `ActiveEventLoop` in hand: the
    /// scripted injection runs inside the per-tick loop, where no winit event
    /// is being dispatched. Everything reachable only from the keyboard - the
    /// minigame entries, the fishing prize exchange, the dialogue option
    /// picker - is therefore scriptable, which `--pad-script` alone cannot do
    /// (it writes the pad word and this function never runs).
    ///
    /// The arms run in this order and the first to consume the key ends the
    /// dispatch: an arm returns before the pad lookup, so a window arm
    /// sitting on a bound key deletes that button from the keyboard (see
    /// `keycode_to_name`).
    pub(in crate::window) fn handle_key(&mut self, code: KeyCode, state: ElementState) {
        // Read before the latch records this press: a press of a key that
        // is already down is the OS auto-repeat, not a new press.
        let repeat = state == ElementState::Pressed && self.keys_down.contains(&code);
        self.latch_key_name(code, state);
        // The rules screen's seed editor types (here too, for `--key-script`;
        // a real Escape reaches it from `handle_keyboard`).
        if self.seed_editor_key(code, state) {
            return;
        }
        // The loading window's presses are its own: no hotkey acts on the
        // scene behind it, whose quick save would be of a game not loaded.
        if state == ElementState::Pressed && self.load.window.visible() {
            self.key_pad_button(code, state, repeat);
            return;
        }
        // The panel first: `Tab` is the multiplayer screen's key everywhere else.
        if self.panel_key(code, state, repeat)
            || self.debug_spawn_key(code, state)
            || self.netplay_key(code, state, repeat)
            || self.launch_refused(code, state)
            || self.minigame_key(code, state)
            || self.option_key(code, state, repeat)
            || self.help_key(code, state)
            || self.key_name_entry(code, state)
        {
            return;
        }
        self.key_pad_button(code, state, repeat);
    }

    /// One latched key name per physical press, for the pause menu's Key
    /// Config screen. Held keys repeat as a stream of `Pressed` events, so
    /// the set below collapses each stream to its leading edge - without
    /// it, holding the confirm key would rebind the highlighted row to
    /// that key the moment the screen opened.
    fn latch_key_name(&mut self, code: KeyCode, state: ElementState) {
        match state {
            ElementState::Pressed => {
                // A key press hands the prompts back to the keyboard.
                self.last_pad = None;
                if self.keys_down.insert(code) {
                    let name = keycode_to_name(code);
                    if !name.is_empty() {
                        self.pending_key_name = Some(name);
                    }
                }
            }
            ElementState::Released => {
                self.keys_down.remove(&code);
            }
        }
    }

    /// Whether `code` is `Ctrl+want`: the window's dev and minigame keys.
    ///
    /// Each is a chord on its letter, not the bare letter, because an arm
    /// here returns before the pad lookup: a bare-letter arm deletes that key
    /// from the pad bindings, and twelve of them once left the Key Config
    /// screen about twenty keys to choose from. With the chords every letter
    /// but the four option hotkeys (`I`, `R`, `T`, `Y`) can carry a button,
    /// and a bound letter pressed without `Ctrl` stays the pad's.
    pub(in crate::window) fn chord(&self, code: KeyCode, want: KeyCode) -> bool {
        self.ctrl_held && code == want
    }

    /// `Ctrl+N`: open the name-entry overlay for the lead character. The
    /// NEW GAME flow opens it automatically when the `town01` opening
    /// timeline reaches its op-`0x49` STATE_RESUME (P2[3] body
    /// `0x02c6`); this key is a dev hand-trigger to exercise the
    /// ported overlay outside that flow. It opens where the pause menu
    /// would: a prompt opened under the menu's opening wipe, in a fight or
    /// under a script takes the pad for a screen that is not the frame's, and
    /// neither of the two could be left again.
    fn key_name_entry(&mut self, code: KeyCode, state: ElementState) -> bool {
        if !self.chord(code, KeyCode::KeyN) || state != ElementState::Pressed {
            return false;
        }
        let free = !self.boot_ui.is_active()
            && !self.session.field_menu_is_open()
            && !self.menu_runtime.is_open()
            && self.session.host.world.field_menu_open_allowed();
        if free {
            self.session.host.world.open_name_entry(0);
        } else {
            self.show_notice("Name entry: only while walking around".to_string());
        }
        true
    }

    /// While the rules screen's seed editor is up, the keyboard types: a
    /// letter, digit or dash goes into the seed, Backspace erases, Enter
    /// takes it and Escape drops the edit. The arrows stay the pad's, so
    /// the letter grid still moves under them. `true` when the key was the
    /// editor's.
    fn seed_editor_key(&mut self, code: KeyCode, state: ElementState) -> bool {
        let Some(key) = self.seed_editor_key_for(code) else {
            return false;
        };
        if state == ElementState::Pressed {
            legaia_engine_session::run_rules::seed_editor_key(&mut self.session.host.world, key);
        }
        true
    }

    /// What `code` types into the rules screen's seed editor, `None` when
    /// the editor is not up or the key is not one it takes.
    pub(in crate::window) fn seed_editor_key_for(
        &self,
        code: KeyCode,
    ) -> Option<legaia_engine_session::run_rules::SeedKey> {
        use legaia_engine_session::run_rules::{SeedKey, seed_editor_open};
        if !matches!(self.boot_ui, BootUiState::RunRules)
            || !seed_editor_open(&self.session.host.world)
        {
            return None;
        }
        Some(match code {
            KeyCode::Backspace => SeedKey::Backspace,
            KeyCode::Enter | KeyCode::NumpadEnter => SeedKey::Accept,
            KeyCode::Escape => SeedKey::Cancel,
            KeyCode::Minus => SeedKey::Char('-'),
            _ => SeedKey::Char(seed_key_char(code)?),
        })
    }

    /// The pad mapping: a key bound to a pad button holds or releases its
    /// bit, and a transition is recorded for a replay.
    ///
    /// The system's auto-repeat (`repeat`) holds a bit a loading screen
    /// cleared again for a direction only: a held Start or Cross would
    /// otherwise come back as a fresh press on the screen after it.
    fn key_pad_button(&mut self, code: KeyCode, state: ElementState, repeat: bool) {
        use legaia_engine_system::input::PadButton;
        let key_name = keycode_to_name(code);
        if let Some(button) = self.mapping.pad_button_for_key(key_name) {
            let direction = matches!(
                button,
                PadButton::Up | PadButton::Down | PadButton::Left | PadButton::Right
            );
            if repeat && !direction {
                return;
            }
            let prev = self.pad;
            if state == ElementState::Pressed {
                self.pad |= button.mask();
                // A direction's auto-repeat is no press while it is held.
                if !repeat || prev & button.mask() == 0 {
                    self.pad_taps.press(button.mask());
                }
            } else {
                self.pad &= !button.mask();
                self.pad_taps.release(button.mask() & !self.gamepad_held);
            }
            // Record the transition iff the pad actually changed
            // (auto-repeat sends a stream of Pressed events with
            // identical mask; dedup in RecordLog::record_transition).
            if self.pad != prev
                && let Some(log) = self.record_log.as_mut()
            {
                log.record_transition(self.session.frames, self.pad | self.gamepad_held);
            }
        }
    }
}

/// The character a letter or digit key types into a seed: capitals, as the
/// letter grid offers them.
fn seed_key_char(code: KeyCode) -> Option<char> {
    Some(match code {
        KeyCode::KeyA => 'A',
        KeyCode::KeyB => 'B',
        KeyCode::KeyC => 'C',
        KeyCode::KeyD => 'D',
        KeyCode::KeyE => 'E',
        KeyCode::KeyF => 'F',
        KeyCode::KeyG => 'G',
        KeyCode::KeyH => 'H',
        KeyCode::KeyI => 'I',
        KeyCode::KeyJ => 'J',
        KeyCode::KeyK => 'K',
        KeyCode::KeyL => 'L',
        KeyCode::KeyM => 'M',
        KeyCode::KeyN => 'N',
        KeyCode::KeyO => 'O',
        KeyCode::KeyP => 'P',
        KeyCode::KeyQ => 'Q',
        KeyCode::KeyR => 'R',
        KeyCode::KeyS => 'S',
        KeyCode::KeyT => 'T',
        KeyCode::KeyU => 'U',
        KeyCode::KeyV => 'V',
        KeyCode::KeyW => 'W',
        KeyCode::KeyX => 'X',
        KeyCode::KeyY => 'Y',
        KeyCode::KeyZ => 'Z',
        KeyCode::Digit0 => '0',
        KeyCode::Digit1 => '1',
        KeyCode::Digit2 => '2',
        KeyCode::Digit3 => '3',
        KeyCode::Digit4 => '4',
        KeyCode::Digit5 => '5',
        KeyCode::Digit6 => '6',
        KeyCode::Digit7 => '7',
        KeyCode::Digit8 => '8',
        KeyCode::Digit9 => '9',
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window::app_state::QUIT_CONFIRM_WINDOW;
    use std::time::{Duration, Instant};

    /// The help keys take no pad button off the keyboard: neither is a
    /// bindable key name, on this host or the page.
    #[test]
    fn seed_keys_type_capitals_and_digits() {
        assert_eq!(seed_key_char(KeyCode::KeyZ), Some('Z'));
        assert_eq!(seed_key_char(KeyCode::Digit7), Some('7'));
        assert_eq!(seed_key_char(KeyCode::ArrowUp), None);
        assert_eq!(seed_key_char(KeyCode::Enter), None);
    }

    #[test]
    fn help_keys_are_not_bindable() {
        for code in [KeyCode::F12, KeyCode::Slash] {
            assert_eq!(keycode_to_name(code), "");
            assert!(
                legaia_engine_system::input::key_name_for_dom_code(&format!("{code:?}")).is_none()
            );
            assert!(
                legaia_engine_session::hotkeys::HostHotkey::from_dom_code(&format!("{code:?}"))
                    .is_none()
            );
        }
    }

    #[test]
    fn escape_quits_only_on_a_second_press_inside_the_window() {
        let t0 = Instant::now();
        assert!(!escape_quits(None, t0));
        assert!(escape_quits(Some(t0), t0 + Duration::from_secs(1)));
        assert!(escape_quits(Some(t0), t0 + QUIT_CONFIRM_WINDOW));
        assert!(!escape_quits(
            Some(t0),
            t0 + QUIT_CONFIRM_WINDOW + Duration::from_millis(1)
        ));
    }

    #[test]
    fn startup_hint_shows_only_when_armed_and_times_from_first_draw() {
        use crate::window::app_state::{STARTUP_HINT_DURATION, StartupHint};
        let t0 = Instant::now();
        // Unarmed (a capture, the headless window): never drawn.
        let quiet = StartupHint::default();
        assert!(!quiet.visible(t0));
        assert!(!quiet.visible(t0 + Duration::from_secs(1)));
        // Armed: the clock starts at the first frame that asks.
        let mut hint = StartupHint::default();
        hint.arm();
        let first = t0 + Duration::from_secs(30);
        assert!(hint.visible(first));
        assert!(hint.visible(first + STARTUP_HINT_DURATION));
        assert!(!hint.visible(first + STARTUP_HINT_DURATION + Duration::from_millis(1)));
        // Opening the help panel ends it early.
        let mut hint = StartupHint::default();
        hint.arm();
        assert!(hint.visible(t0));
        hint.dismiss();
        assert!(!hint.visible(t0 + Duration::from_secs(1)));
    }
}
