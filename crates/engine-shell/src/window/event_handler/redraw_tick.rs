//! The redraw's simulation half: the sim ticks one redraw drains and the
//! per-tick steps (scripted input, the modal arms that own a tick, the field
//! pad, the world tick and its frame tail).

use super::super::*;
use super::redraw::tick_menu_runtime_session;
use legaia_engine_session::TickOwner;

/// How long a frame may run a skipped cast's undrawn ticks before it draws;
/// the rest of the skip goes on in the next. Longer than a display frame on
/// purpose: the picture is black, so a dropped frame costs nothing and a
/// short black does.
const CAST_SKIP_FRAME_TIME: std::time::Duration = std::time::Duration::from_millis(40);

/// The most wall time one redraw hands the stepper, which keeps less.
pub(in crate::window) const FRAME_TIME_MAX_MS: u64 = 100;

impl PlayWindowApp {
    /// Drain this redraw's sim ticks (the shared `frame_step::SimStepper`
    /// rule, or one tick under a `--screenshot` capture), ending a finished
    /// windowed movie first.
    ///
    /// The picture the frame draws into is waited for first: under vsync that
    /// wait is most of a frame, and a press made during it is read after it.
    pub(in crate::window) fn run_frame_ticks(&mut self) {
        if let Some(r) = self.win.renderer.as_ref() {
            r.begin_frame();
        }
        let dt = self.win.advance_tick(FRAME_TIME_MAX_MS);
        self.run_frame_after(dt);
    }

    /// [`Self::run_frame_ticks`] on a frame `dt` after the last one, which a
    /// headless window hands in (`HeadlessPlayWindow::frame_after`). Returns
    /// the ticks it ran.
    pub(in crate::window) fn run_frame_after(&mut self, dt: std::time::Duration) -> u32 {
        // The shared frame-step rule (`frame_step::SimStepper`): whole 1/60 s
        // ticks, at most four a frame, and a backlog past four dropped rather
        // than carried - the browser page drains through the same kernel.
        let ticks = self.sim_stepper.drain(dt.as_secs_f64());
        // A `--screenshot` capture is tick-locked: one tick per redraw,
        // whatever the wall clock did, so the redraw it samples lands on the
        // tick its headless seed counts to. (The fog pool's render step,
        // which ages the pool the next tick's spawns read and so moves the
        // world `rand()` stream, used to run here per redraw as well; it is a
        // per-tick session step now - `BootSession::step_field_fog`.)
        let ticks = if self.screenshot.is_some() { 1 } else { ticks };
        #[cfg(feature = "test-control")]
        let ticks = self.control_ticks(ticks);
        // The score keeps step with the ticks, whatever they are spent on: a
        // menu, a panel or a movie holds the world and not the music.
        if self.screenshot.is_none()
            && let Some(out) = self.session.audio.as_ref()
        {
            // A frame that blocks stops the sound of a game that stands still;
            // the title's music plays on through one.
            let in_game = !matches!(
                self.boot_ui,
                BootUiState::FrontEnd(_) | BootUiState::Continue(_) | BootUiState::RunRules
            );
            out.follow_game(ticks, in_game);
        }
        if let Some(line) = self.pacing.frame(ticks, self.sim_stepper.locked_quantum()) {
            log::debug!("{line}");
        }
        // A carried player seated on the displayed frame for the last draw
        // goes back where the engine's run had it before the run goes on.
        if let Some((x, y, z)) = self
            .screenshot
            .as_ref()
            .and_then(|sc| sc.carried_player_restore.take())
        {
            self.session.host.world.seed_carried_player_seat(x, y, z);
        }
        self.poll_pack_watch();
        self.platform_frame();
        self.desktop_frame();
        self.keep_audio_device();
        self.poll_gamepad();
        #[cfg(feature = "test-control")]
        self.control_pad();
        self.run_sim_ticks(ticks);
        #[cfg(feature = "test-control")]
        self.control_after_ticks();
        // The frame's rumble, after its ticks (`BootSession::rumble_frame`).
        // A game held still holds its last level too, which is not to run on.
        let held = self.focus_paused || self.panel_holds_game();
        if let Some(gp) = self.gamepad.as_mut() {
            gp.set_rumble(if held {
                Default::default()
            } else {
                self.session.rumble_frame()
            });
        }
        ticks
    }

    /// A frame of a loading screen, which runs no tick: the music on under it
    /// neither waits for the game nor counts its distance to it. Left
    /// following, it fell silent half a second in and what was left of the
    /// title's track came back as the game opened.
    pub(in crate::window) fn score_runs_alone(&self) {
        if let Some(out) = self.session.audio.as_ref() {
            out.let_go_of_game();
        }
    }

    /// The window got (`true`) or lost the keyboard focus.
    ///
    /// Losing focus drops every held key, as the browser page's `blur`
    /// handler does: the release of a key held while the window lost focus
    /// never arrives here, so the player kept walking into a wall until the
    /// key was pressed and released again. The controller is forgotten too
    /// (`StandardGamepad::reset`, the page's `legaiaResetGamepad`): a button
    /// still held re-enters on the next poll as a fresh press, not a stuck
    /// one.
    pub(in crate::window) fn focus_changed(&mut self, focused: bool) {
        if let Some(gp) = self.gamepad.as_mut() {
            gp.note_focus(focused);
        }
        if focused {
            if std::mem::take(&mut self.focus_paused) {
                self.hold_audio_for_focus(false);
                self.show_notice("Resumed".to_string());
            }
            return;
        }
        // *Pause when not focused*: hold the world until the player is back.
        // Never under a scripted run (it counts ticks to its frame) or in a
        // room (the peers wait on this machine).
        if super::focus_loss_pauses(
            self.options_state.pause_on_focus_loss,
            self.scripted_run(),
            self.netplay.is_some(),
        ) {
            self.focus_paused = true;
            self.hold_audio_for_focus(true);
        }
        let prev = self.pad | self.gamepad_held;
        self.pad = 0;
        self.keys_down.clear();
        self.gamepad_held = 0;
        if let Some(gp) = self.gamepad.as_mut() {
            gp.reset();
        }
        self.pad_taps.clear();
        if prev != 0
            && let Some(log) = self.record_log.as_mut()
        {
            log.record_transition(self.session.frames, 0);
        }
    }

    /// Headphones unplugged or a dock left on a desktop: the sound goes on
    /// from the device that is the default now. (A phone's own frame,
    /// `platform_frame`, does it off the screen's state too.)
    fn keep_audio_device(&self) {
        if crate::platform::get().is_none()
            && let Some(out) = self.session.audio.as_ref()
            && out.recover_device()
        {
            log::info!("audio: the output changed; opened it again");
        }
    }

    /// The `--simple-dialogue` panel's option picker, on this tick's bound pad
    /// word (`OwnedDialogPanel::step_picker_pad`): a rebound key or a
    /// controller drives it as a default key does. Returns `pad` with the
    /// bits the open picker owns cleared, so the confirm that commits a
    /// choice does not also reach the world's dialog dismiss. The pager
    /// cues its picker (move `0x21`, commit `0x20`).
    ///
    /// A bit the picker owned stays hidden until it is released: the confirm
    /// that commits closes the menu, and the same held button must not
    /// arrive at the world one tick later as a fresh press that dismisses
    /// the reply.
    fn step_simple_dialog_picker(&mut self, pad: u16) -> u16 {
        let pressed = pad & !self.prev_pad;
        self.picker_swallow &= pad;
        if let Some(panel) = self.active_dialog.as_mut() {
            let step = panel.step_picker_pad(pressed);
            if step.moved {
                self.fire_menu_cue(legaia_engine_dialog::dialog::PICKER_MOVE_CUE as u16);
            }
            if step.chosen.is_some() {
                self.fire_menu_cue(legaia_engine_dialog::dialog::PICKER_CONFIRM_CUE as u16);
            }
            self.picker_swallow |= step.consumed & pad;
        }
        pad & !self.picker_swallow
    }

    /// Read the controllers once for this display frame (`window::gamepad`):
    /// adopt the folded word as [`Self::gamepad_held`] and hand every press
    /// since the last poll to the tap latch, the keyboard's sub-frame rule.
    /// A change to the combined word is a replay transition, as a key's is.
    pub(in crate::window) fn poll_gamepad(&mut self) {
        self.read_controllers();
        // The set the prompts name: the player's choice over what the pad
        // was identified as. The buttons drawn inside the disc's own text
        // follow the words, and in retail mode stay the disc's.
        if let (Some(style), Some(pad)) = (self.last_pad.as_mut(), self.pad_identified) {
            style.glyphs = self.options_state.button_pictures.resolve(pad);
        }
        let pictured = self.last_pad.filter(|_| !self.options_pins.retail());
        legaia_font::button_pictures::set_button_pictures(
            legaia_engine_menus::button_pictures::button_pictures(&self.mapping, pictured),
        );
    }

    fn read_controllers(&mut self) {
        let Some(gp) = self.gamepad.as_mut() else {
            return;
        };
        // The live table and dead zone: a Key Config bind or an options
        // change reaches the next poll (both are compares when unchanged).
        gp.set_mapping(&self.mapping.gamepad);
        gp.set_dead_zone(self.options_state.stick_dead_zone_fraction());
        let poll = gp.poll();
        // The last one pulled: the prompts go back to the keys.
        if !poll.disconnected.is_empty() && gp.connected_names().is_empty() {
            self.last_pad = None;
        }
        // A press is a Key Config capture (taken by the screen only while it
        // waits) and makes the controller the input prompts name.
        if let Some((name, glyphs)) = poll.capture {
            self.pending_key_name = Some(name);
            self.pad_identified = Some(glyphs);
            self.last_pad = Some(legaia_engine_system::gamepad::PadStyle {
                glyphs,
                space: poll.labels,
            });
        } else if poll.touched {
            self.last_pad = Some(crate::window::mobile::TOUCH_STYLE);
            self.pad_identified = None;
        }
        if let Some(line) = poll.trouble {
            self.show_notice(line.to_string());
        }
        for line in &poll.connected {
            self.show_notice(line.clone());
        }
        for name in &poll.disconnected {
            self.show_notice(format!("Controller disconnected: {name}"));
        }
        let before = self.pad | self.gamepad_held;
        // Let go since the last poll: the level fell, or the button was down
        // then and reports a press of its own now.
        let let_go =
            (before & !(self.pad | poll.edges.held)) | (poll.taps & self.gamepad_held & !self.pad);
        self.gamepad_held = poll.edges.held;
        crate::window::input_times::note(
            crate::window::input_times::Seen::Poll,
            self.gamepad_held | poll.taps,
        );
        self.pad_taps.release(let_go);
        self.pad_taps.press(poll.edges.pressed | poll.taps);
        let after = self.pad | self.gamepad_held;
        if after != before
            && let Some(log) = self.record_log.as_mut()
        {
            log.record_transition(self.session.frames, after);
        }
    }

    /// Take a windowed movie down and let the world go on from it.
    pub(in crate::window) fn end_windowed_movie(&mut self) {
        // Stop the cutscene audio and give the score back whatever the
        // movie took from it - nothing, when it ducked nothing.
        self.end_movie_audio();
        self.session.host.world.finish_cutscene();
        // Retail does NOT resume the trigger scene after a mid-game FMV -
        // the master dispatch writes a next-scene CDNAME label
        // (`town01` -> fmv 1 -> `town0b`). The shared kernel performs the
        // transfer; without it the window put the player back where the
        // movie started.
        self.apply_fmv_handoff();
        self.cutscene = None;
    }

    /// Run `ticks` sim ticks as one redraw's drain: end a finished windowed
    /// movie, hand a key tapped since the last redraw to the first tick, and
    /// step [`Self::sim_tick`] per tick. The redraw computes `ticks` off the
    /// wall clock; the headless driver (`window::headless`) passes its own.
    pub(in crate::window) fn run_sim_ticks(&mut self, ticks: u32) {
        // In-flow windowed cutscene: when the field VM's FMV-trigger
        // op flips the world into SceneMode::Cutscene and the STR has
        // decoded, suspend world ticks and play the video in-window.
        // Once its frames drain, resume the field (`finish_cutscene`).
        if self
            .cutscene
            .as_ref()
            .is_some_and(|c| c.skipped || c.idx >= c.frames.len())
        {
            self.end_windowed_movie();
        }
        // A key tapped between two redraws is set and cleared before any
        // tick samples `pad`; the latch hands it to this frame's first tick
        // as one held tick (`PadTapLatch`, the browser page's `pulse`).
        // The keyboard's held word, plus the controller's (`poll_gamepad`).
        let key_pad = self.pad;
        // A button let go and pressed again reads up here and pressed on the
        // next frame's ticks.
        let taps_before = self.pad_taps;
        let legaia_engine_system::input::FramePad {
            first: first_tick_pad,
            rest: held_pad,
        } = self.pad_taps.take_frame(key_pad | self.gamepad_held);
        // The controller's way to the settings panel; the frame it opens on
        // already belongs to the panel, so Start never reaches the pause menu.
        let opens = !self.hotkey_help
            && !self.scripted_run()
            && self.win.renderer.is_some()
            && self.netplay.is_none()
            && !self.netplay_menu_up()
            && crate::window::settings_panel::settings_chord(
                first_tick_pad,
                first_tick_pad & !self.prev_pad,
            );
        if opens {
            self.open_panel();
        }
        // The settings panel holds the game still and reads the pad itself.
        let panel_holds = self.panel_holds_game();
        if panel_holds {
            // A held controller direction steps the panel's list again, as a
            // held arrow key's OS repeat does (`gamepad::NavRepeat`).
            let repeat = self.panel_pad_repeat.step(
                self.gamepad_held,
                legaia_engine_system::gamepad::DPAD_MOVES,
                self.started_at.elapsed().as_millis() as u64,
            );
            let edge = (first_tick_pad & !self.prev_pad) | repeat;
            // The Start that opened the panel is spent: read again, it would
            // close it on the same frame.
            if !opens {
                self.panel_pad_edge(edge);
            }
            self.prev_pad = held_pad;
        }
        // *Pause when not focused* holds the world as the panel does, and
        // keeps saying so on the notice line (a stream shows the window).
        if self.focus_paused {
            if let Some(c) = self.cutscene.as_mut() {
                c.movie_clock.hold();
            }
            self.show_notice(
                if crate::platform::get().is_some() {
                    "Paused"
                } else {
                    "Paused: click the window to play"
                }
                .to_string(),
            );
        }
        #[cfg(feature = "test-control")]
        if self.control.frozen()
            && let Some(c) = self.cutscene.as_mut()
        {
            c.movie_clock.hold();
        }
        let run_ticks = if self.cutscene.is_some()
            || panel_holds
            || self.focus_paused
            || self.load.window.holds_game()
        {
            0
        } else {
            ticks
        };
        // Presses made before the screen now up could be seen are not for it
        // (`close_gate`). The panel, a movie and a paused window read the
        // word ahead of the screen.
        let (first_tick_pad, held_pad) =
            if panel_holds || self.focus_paused || self.cutscene.is_some() {
                (first_tick_pad, held_pad)
            } else {
                let takes = self.screen_gate.step(first_tick_pad, run_ticks);
                legaia_engine_session::run_rules::show_gate_on_run_rules(
                    &mut self.session.host.world,
                    &self.screen_gate,
                );
                (takes, held_pad & takes)
            };
        // A display faster than the 60 Hz sim redraws between two ticks, and
        // a press that arrived on such a redraw and was let go before the
        // next tick would reach nobody: it stays latched for that tick.
        if run_ticks == 0 && !panel_holds && !self.focus_paused && self.cutscene.is_none() {
            self.pad_taps
                .untake(taps_before, first_tick_pad & !self.prev_pad);
        }
        // A movie holds the world's ticks, not the game's vsyncs: retail's
        // play counter runs under one (the movie pair's mode word carries
        // the `0x800` bit, `GameMode::play_counter_runs`). The browser page
        // hands a movie's ticks through `claim_tick`, which counts each
        // ahead of naming an owner; this host claims none under a movie, so
        // it counts them here. The settings panel is this host's own pause
        // and counts nothing.
        //
        // The multiplayer room's frame runs on those ticks too, for the same
        // reason it runs under a menu (`sim_tick`): the connection is pumped
        // and the room's clocks keep their rate. The page steps it on every
        // tick it hands through the claim; the room gets no pad under a
        // movie, whose skip press is the movie's own.
        if self.cutscene.is_some() && !panel_holds {
            for _ in 0..ticks {
                self.session.count_play_tick();
                if self.netplay.is_some() {
                    self.step_netplay(0);
                }
            }
        }
        // Retail's movie abort on an in-flow movie (`fmv_skip_edge_hit`: the
        // attract id only, on a face button / Select), which the browser
        // page's FMV lane tests on every frame of a field cutscene too. The
        // movie holds the ticks, so the edge is the frame's own; the movie
        // ends on the next redraw.
        if run_ticks == 0
            && let Some(c) = self.cutscene.as_mut()
        {
            let edge = first_tick_pad & !self.prev_pad;
            // The title's attract movie belongs to the front end, not the
            // world (no `active_fmv`), and the movie holds the very ticks that
            // would step the front end's own abort test.
            let fmv_id = self
                .session
                .host
                .world
                .active_fmv()
                .or_else(|| self.boot_ui.title_session().and_then(attract_fmv_id));
            if let Some(fmv_id) = fmv_id
                && legaia_engine_system::movie::cutscene::fmv_skip_edge_hit(fmv_id, edge)
            {
                c.skipped = true;
            }
            self.prev_pad = held_pad;
        }
        let mut first_tick = true;
        let frame_start = std::time::Instant::now();
        for _ in 0..run_ticks {
            // A phase-gated capture stops ticking the frame its phase is
            // reached, so the frame drawn is that one and not up to three
            // ticks past it.
            if self.capture_phase_met() {
                break;
            }
            // Nor does a tick run past the one that confirmed a load.
            if self.load.window.holds_game() {
                break;
            }
            self.pad = if std::mem::take(&mut first_tick) {
                first_tick_pad
            } else {
                held_pad
            };
            crate::window::input_times::note(crate::window::input_times::Seen::Tick, self.pad);
            self.tick_no += 1;
            // `LEGAIA_DIAG_IMMEDIATE_PAD_UNTIL=<tick>`: a one-tick drive ends
            // on its tick and the retail pad pipeline takes over, so a film
            // can press on retail's latency from a screen the drive reached.
            if let Some(until) = immediate_pad_until()
                && self.tick_no == until
            {
                self.session.host.world.toggles.immediate_pad = false;
            }
            // `LEGAIA_DIAG_BATTLE_STEP_AT=<tick>,<step>`: on that tick, run
            // the fight on frames of `step` vsyncs, the first opening there,
            // for filming a battle prompt on a retail state's frame grid (a
            // child that opens on the prompt has run no pass to price its
            // step). A harness seat (lane O).
            if let Some((at, step)) = battle_step_at()
                && self.tick_no == at
                && self.session.host.world.mode == SceneMode::Battle
            {
                self.session.host.world.set_battle_frame_step(step);
            }
            // A tick the field sat frozen under (a shop, the naming prompt,
            // the pause menu) returns before its tail, so it moves no NPC
            // clip: the players step in the tail's `drain_anim_cues`.
            self.sim_tick();
            #[cfg(feature = "oracles")]
            if let Some(film) = self.film_window.as_mut() {
                film.get_mut().after_tick(&self.session);
            }
            // The cast speed controls: a doubled cast runs a second tick
            // this step, a skipped one as many as the frame has time for.
            while self
                .session
                .cast_pace_again(frame_start.elapsed() < CAST_SKIP_FRAME_TIME)
            {
                self.pad = held_pad;
                self.tick_no += 1;
                self.sim_tick();
            }
        }
        // The tap was one tick held; the word the key events maintain is
        // the keyboard's held set again (the controller's word stays in
        // `gamepad_held`). The scripted harnesses own the pad word and press
        // through `handle_key`, so their presses are not taps.
        // The wipe spawned the pause menu on this frame's last tick. The
        // session hands the tick over on the next claim
        // (`TickOwner::PauseMenuSpawned`), but from this frame on the menu
        // covers the field and the wipe draws nothing (`PauseWipe::curtain_level`),
        // so the frame drawn now is the menu's - as the page draws it, off
        // `menu_spawned` - and not one frame of the lit field.
        if matches!(self.boot_ui, BootUiState::Inactive)
            && self.session.field_menu_is_open()
            && self.session.pause_wipe().menu_spawned()
        {
            self.enter_spawned_pause_menu();
            self.pause_menu_handover = true;
        }
        if run_ticks > 0 && self.screenshot.is_none() {
            self.pad = key_pad;
        }
        if self.screenshot.is_some() {
            self.pad_taps.clear();
        }
    }

    /// Hand the tick's fresh presses to the cast speed controls
    /// (`BootSession::cast_pace_press`) and return the bits they took, which
    /// the field's pad leaves out. The controls are the player's: a scripted
    /// run counts its ticks, and a multiplayer room's peers wait on one a
    /// step.
    fn step_cast_pace_press(&mut self, edge: u16) -> u16 {
        let held = (self.screenshot.is_some() && !crate::window::run::diag_cast_pace())
            || self.netplay.is_some()
            || self.boot_ui.is_active();
        self.session
            .set_cast_pace(self.options_state.cast_speed_controls, held);
        let taken = self.session.cast_pace_press(edge, self.pad);
        // A recording carries the word the world is handed.
        if taken != 0
            && let Some(log) = self.record_log.as_mut()
        {
            log.record_transition(self.session.frames, self.pad & !taken);
        }
        taken
    }

    /// The wipe has spawned the pause menu: the boot-UI arm owns the frame,
    /// and the menu's draw carries start empty. A carry is emptied only by a
    /// frame drawn outside the menu, which the window never draws once the
    /// menu closes (the field's frame does not run the menu's draw), so a
    /// reopened menu's first pending frames handed back the last session's
    /// root, whole and at rest, for two frames before its windows slid in.
    /// The page builds its carries with each menu (`PlayMenu::new`).
    fn enter_spawned_pause_menu(&mut self) {
        self.boot_ui = BootUiState::FieldMenu { sub: None };
        // The menu overlay is freshly loaded: its pill pre-roll is zero.
        self.save_flow.menu_overlay_loaded();
        *self.pause_text_carry.borrow_mut() = Default::default();
        *self.pause_sprite_carry.borrow_mut() = Default::default();
    }

    /// One sim tick, after the pad word and `tick_no` are set: the scripted
    /// input, then the arms that own a whole tick (the boot UI, the
    /// name-entry overlay, the prologue hand-off, the pause-menu open), the
    /// field pad, the suspended-menu arm and the field's frame tail. Returns
    /// whether the tick ran the whole tail (`false` when an arm owned it).
    ///
    /// The arms stay inline here, as early returns, because they are this
    /// host's per-tick control flow: `scripts/ci/check-ui-host-drift.py`
    /// reads this body (with the step helpers below spliced in) as the
    /// native frame path and checks each arm's skipped kernels.
    fn sim_tick(&mut self) -> bool {
        crate::window::run::fire_deferred_battle(&mut self.session, self.tick_no);
        self.inject_scripted_tick_input();
        if let Some(log) = self.record_log.as_mut() {
            log.observe_world(self.session.frames, &self.session.host.world);
        }
        // Party wipe: the world raises `game_over` when a battle resolves to
        // `BattleEndCause::PartyWipe`. The probe starts the return-to-title
        // hold, which owns the frame from here (the arm below skips the
        // scene tick while any boot UI is active).
        self.poll_game_over();
        // A Boss Rush's stage entries and screens, an ironman run's card.
        self.poll_run_rules();
        let pressed_edge = self.pad & !self.prev_pad;
        let taken = self.step_cast_pace_press(pressed_edge);
        // The tick's owner, in the order both play hosts share
        // (`BootSession::claim_tick`): the window's boot UI (title, save
        // select, options, the spawned pause menu, the party-wipe hold); the
        // naming prompt (stepped on this tick's edge by the session); the
        // prologue intro skip (retail `FUN_801D1344`; the session has taken
        // the hand-off); the pause menu's spawn hand-over and its press
        // (`press_field_menu`: a script's op-`0x49` save point, a Start edge
        // where `World::field_menu_open_allowed` says so, the deny buzz; a
        // shop / prize overlay owns the pad, so no press reaches the menu
        // while one is up); a menu-overlay screen that suspends the field;
        // the field. Each arm adds only what the window holds: its screens,
        // the scene re-entry and its render rebuild, the open blip, and the
        // party readout's decision kernel, whose suppression predicate names
        // each of these states and so must be stepped on a tick that skips
        // the tail.
        let handover = std::mem::take(&mut self.pause_menu_handover);
        let claims = legaia_engine_session::TickClaims {
            host_screen: self.boot_ui.is_active() && !handover,
            overlay_open: self.menu_runtime.is_open(),
            overlay_suspends: self.menu_runtime.suspends_field(),
            pause_menu_ready: true,
            pad_taken: self.multiplayer_pad_taken(),
            held: self.pad,
        };
        let owner = self.session.claim_tick(claims, pressed_edge);
        if handover && !matches!(owner, TickOwner::PauseMenuSpawned) {
            // The menu went away before its hand-over tick: nothing holds it.
            self.boot_ui = BootUiState::Inactive;
        }
        // The multiplayer room's frame runs every tick whoever owns it, so
        // the connection is pumped and a lockstep game keeps its peers fed
        // under a menu; only the field's tick hands it the pad, and what it
        // returns is the part of the pad the field may see (none under a
        // multiplayer screen, movement only in a field prop hunt).
        let net_pad_filter = self.step_netplay(match owner {
            TickOwner::Field(false) => self.pad,
            _ => 0,
        });
        match owner {
            TickOwner::HostScreen => {
                let _ = self.tick_boot_ui();
                // The scene tick (and its SFX drain) is skipped, so the menu
                // cues queued this frame fire here.
                self.tick_menu_sfx();
                // The field party HUD's decision kernel is stepped in the
                // scene tick too, and its suppression predicate names this
                // very state - so step it here as well, or the kernel keeps
                // its last pre-menu `Draw` and the readout stays painted
                // under the pause menu.
                self.tick_field_party_hud();
                self.prev_pad = self.pad;
                return false;
            }
            // The prompt took the tick's edge; the field's frame runs on
            // around it, on a neutral pad.
            TickOwner::NameEntry(_) => {}
            TickOwner::PrologueSkip(target) => {
                match self.session.enter_field_live(target, &self.field_live_opts) {
                    Ok(mode) => {
                        log::info!("prologue handoff: entered '{target}' (mode={mode:?})");
                        // `enter_field_scene` installs `town01`'s opening
                        // timeline (the name-entry overlay opens at its pinned
                        // op-`0x49`); the scene swapped under the window, so
                        // rebuild the render-side scene state.
                        self.rebuild_scene_render_state();
                    }
                    Err(e) => {
                        log::warn!("prologue handoff: enter '{target}' failed ({e:#})")
                    }
                }
                self.tick_field_party_hud();
                self.prev_pad = self.pad;
                return false;
            }
            TickOwner::PauseMenuSpawned => {
                // The wipe has spawned the menu: the boot-UI arm takes the
                // frame from the next tick. Retail's mode-`0x17` handler runs
                // the cue drainer under the menu, so the SFX scheduler steps.
                if !matches!(self.boot_ui, BootUiState::FieldMenu { .. }) {
                    self.enter_spawned_pause_menu();
                }
                self.tick_menu_sfx();
                self.tick_field_party_hud();
                self.prev_pad = self.pad;
                return false;
            }
            TickOwner::PauseMenuOpened(scripted) => {
                // The open blips as a confirm, as on the browser page; a
                // scripted press blips nothing - retail's cue `0x20` belongs
                // to the pad controller, not to the actor it spawns.
                if !scripted {
                    self.fire_menu_cue(
                        legaia_engine_session::audio_director::RETAIL_MENU_CONFIRM_CUE,
                    );
                }
                // The accept's frame is the field's: its tick follows.
            }
            TickOwner::OverlayScreen | TickOwner::Field(_) => {}
        }
        // The field's pad: neutral while the narration crawl / title card
        // owns it or an overlay screen is up (`TickOwner::Field(true)`; the
        // prologue's 3D keeps playing under the crawl in retail, so the tick
        // and its whole tail still run). Under a suspending screen the field
        // is frozen below.
        let neutral = !matches!(
            owner,
            TickOwner::Field(false) | TickOwner::PauseMenuOpened(_)
        );
        let field_pad = if neutral { 0 } else { self.pad };
        let field_pad = self.step_simple_dialog_picker(field_pad);
        let field_suspended = owner == TickOwner::OverlayScreen;
        self.arm_cast_step_track();
        self.release_film_ground_hold();
        let field_pad = self.resolve_tick_pad(field_pad);
        let field_pad = field_pad & net_pad_filter & !taken;
        // A suspending screen's tick is not the field's: the tick claim has
        // pumped the pad for the screen's cursor auto-repeat, and a second
        // pump here (on a neutral word) would clear it. The published pad
        // stays where the field's last tick left it, as on the page.
        match owner {
            _ if field_suspended => {}
            // The prompt's claim has pumped too; its field stands neutral.
            TickOwner::NameEntry(_) => self.session.host.world.rest_field_pad(),
            _ => self.session.host.world.set_pad(field_pad),
        }
        if field_suspended {
            // A shop / prize exchange: the field is frozen, tail included -
            // the world tick, the effect scene-graphs, the ocean and CLUT
            // cyclers, the event drains, the NPC clips and the party
            // readout's kernel. Retail runs the counter at game mode 0x17
            // with the field overlay swapped out for the menu overlay, so
            // none of that code is resident; the browser page skips its
            // whole `tick_frame` under a shop for the same reason. What
            // still runs is what the page runs: the menu session on this
            // tick's edges, the unpark on close, and (like the pause-menu
            // arm above) the SFX scheduler step.
            if let Some(cue) = tick_menu_runtime_session(
                &mut self.menu_runtime,
                &mut self.session.host.world,
                pressed_edge,
            ) {
                self.fire_menu_cue(u16::from(cue));
            }
            self.tick_menu_sfx();
            self.prev_pad = self.pad;
            if let Some(log) = self.record_log.as_mut() {
                log.observe_frame(self.session.frames);
            }
            return false;
        }
        // The prompt has spent its tick's edge.
        let tail_edge = if matches!(owner, TickOwner::NameEntry(_)) {
            0
        } else {
            pressed_edge
        };
        self.tick_field_tail(tail_edge);
        true
    }

    /// The capture harnesses' per-tick input: `--key-script` keys through the
    /// real keyboard arms, the scripted talk / shop arms, and (under a
    /// `--screenshot` run) the scripted pad word that overrides the keyboard.
    fn inject_scripted_tick_input(&mut self) {
        // The PlayStation pixel look switched mid-run (`psx_look_at`).
        if let Some(&on) = self
            .screenshot
            .as_ref()
            .and_then(|sc| sc.psx_look_at.get(&self.tick_no))
        {
            self.set_psx_render(on);
        }
        // Scripted keyboard harness (`--key-script`): deliver this tick's
        // keys through the real keyboard arms, press then release, before
        // the pad injection below. Order matters both ways round: the key
        // arms run first so a minigame entry is open for the rest of the
        // tick, and the pad write lands after so a key that also binds to
        // a pad button cannot leave a bit latched into `set_pad`.
        let scripted_keys = self
            .screenshot
            .as_ref()
            .map(|sc| {
                sc.key_script
                    .get(&self.tick_no)
                    .cloned()
                    .unwrap_or_default()
            })
            .unwrap_or_default();
        // A scripted key that also *binds* to a pad button has to survive
        // the neutral-pad write below, or `--key-script` can only ever
        // arm window toggles: `handle_key` sets the bit and the release
        // on the very next line clears it again, and the write then
        // stamps the whole word to zero. Collect those bits and re-apply
        // them as this tick's pad word - one tick held, one tick clear,
        // which is exactly the edge `--pad-script` delivers.
        let mut scripted_key_pad = 0u16;
        // `Ctrl+K` arrives as `ControlLeft` then `KeyK`: Ctrl is held for
        // the one key after it, as a player's chord, and that key is the
        // chord's alone (a dev or minigame arm), never a pad press.
        let mut chord = false;
        for code in scripted_keys {
            if code == KeyCode::ControlLeft {
                chord = true;
                continue;
            }
            if std::mem::take(&mut chord) {
                let held = std::mem::replace(&mut self.ctrl_held, true);
                self.scripted_key = true;
                self.handle_key(code, ElementState::Pressed);
                self.scripted_key = false;
                self.handle_key(code, ElementState::Released);
                self.ctrl_held = held;
                continue;
            }
            // Esc takes the window's own arm (`escape_press`): it closes the
            // hotkey panel, backs out of a menu or raises the quit prompt,
            // and a scripted run never leaves on it; `--screenshot-last-tick`
            // ends the run. A menu's back press is this tick's pad word, as
            // a bound key's is (the run's pad write drops the tap latch).
            // On the Multiplayer screen `Enter` is its Cross and `Esc` the
            // room screen's Circle (`netplay_key`, `escape_press`), pressed
            // here as this tick's pad word for the same reason.
            if matches!(code, KeyCode::Enter | KeyCode::NumpadEnter)
                && self.netplay_panel_keys()
                && !self
                    .netplay_menu
                    .as_ref()
                    .is_some_and(|m| m.menu.editing.is_some())
            {
                scripted_key_pad |= legaia_engine_system::input::PadButton::Cross.mask();
                continue;
            }
            if code == KeyCode::Escape {
                if self.escape_taps_back() || (self.netplay.is_some() && self.netplay_panel_keys())
                {
                    scripted_key_pad |= legaia_engine_session::hotkeys::ESCAPE_BACK_BUTTON.mask();
                }
                if self.escape_press(std::time::Instant::now()) {
                    log::info!("--key-script: Escape would quit here; a scripted run does not");
                }
                continue;
            }
            // A key the rules screen's seed editor types is the editor's
            // alone, as it is off a real keyboard.
            if self.seed_editor_key_for(code).is_none()
                && let Some(button) = self.mapping.pad_button_for_key(keycode_to_name(code))
            {
                scripted_key_pad |= button.mask();
            }
            self.handle_key(code, ElementState::Pressed);
            self.handle_key(code, ElementState::Released);
        }
        // A retail-compare capture holds retail's script counters on every
        // tick up to its capture (`LEGAIA_SEAT_SLOT_TABLE`), as the headless
        // seed holds them through its settle window: the warm-up is not game
        // time, and a timer left running fires an arm retail is still
        // counting towards.
        if let Some(sc) = self.screenshot.as_ref()
            && let Some(slots) = sc.seat_slot_table.as_deref()
        {
            let gated = sc.phase_gate.is_some()
                || sc.arrival_gate.is_some()
                || sc.script_gate.is_some()
                || sc.battle_drive.is_some();
            let held = if gated {
                !self.capture_phase_met()
            } else {
                self.tick_no <= sc.capture_tick
            };
            if held {
                self.session.host.world.field_vm.slot_table = *slots;
            }
        }
        // Screenshot harness: inject the scripted one-tick pad edge for
        // this tick (overriding keyboard). Ticks with no script entry get
        // a neutral pad so the previous press releases (edge resets).
        if let Some((t, slot)) = self.screenshot.as_ref().and_then(|sc| sc.talk_at)
            && t == self.tick_no
        {
            self.session.host.world.trigger_field_interact(0xFF, slot);
        }
        if let Some((_, cast)) = self
            .screenshot
            .as_ref()
            .and_then(|sc| sc.battle_at)
            .filter(|(t, _)| *t == self.tick_no)
        {
            let world = &mut self.session.host.world;
            if let Some([caster, spell_id, target]) = cast {
                world.battle.inflight_seed =
                    Some(legaia_engine_battle_loop::battle_state::InflightCastSeed {
                        caster,
                        spell_id,
                        target,
                        ground: Default::default(),
                        idle: Default::default(),
                    });
            }
            // A monster's seeded cast for this fight (`LEGAIA_BATTLE_MONSTER_CAST`),
            // as `--battle` reads it: the page's `debug_seed_monster_cast`.
            crate::window::run::apply_monster_cast_env(world);
            crate::window::run::apply_inflight_art_env(world);
            let row = self.screenshot.as_ref().and_then(|sc| sc.battle_row);
            if let Some(id) = row.or_else(|| world.first_rollable_formation_id()) {
                // Staged where the player stands, as the page's
                // `debug_force_battle` and the Tools row stage it.
                world.force_encounter_at_player(id);
            }
        }
        if let Some((t, idx)) = self.screenshot.as_ref().and_then(|sc| sc.shop_at)
            && t == self.tick_no
        {
            let _ = self.session.host.world.debug_arm_scene_shop(idx);
        }
        if self.screenshot.as_ref().and_then(|sc| sc.baka_secret_at) == Some(self.tick_no)
            && let Some(fight) = self.session.host.world.minigames.baka_fighter.as_mut()
        {
            fight.seat_secret_challenger();
        }
        if let Some((t, block)) = self.screenshot.as_ref().and_then(|sc| sc.prize_at)
            && t == self.tick_no
        {
            self.session
                .host
                .world
                .try_arm_prize_exchange(&[0x49, 0x07, block]);
        }
        if let Some(instr) = self
            .screenshot
            .as_ref()
            .and_then(|sc| sc.shop_instr_at.as_ref())
            .filter(|(t, _)| *t == self.tick_no)
            .map(|(_, instr)| instr.clone())
        {
            let _ = self.session.host.world.try_arm_field_shop(&instr);
        }
        // The menu lock a finished record raised holds through the run, as
        // in the retail state (`LEGAIA_SEAT_MENU_LOCK`).
        if self.screenshot.as_ref().is_some_and(|sc| sc.seat_menu_lock) {
            self.session.host.world.flags.story_flags |=
                legaia_engine_core::world::FIELD_MENU_LOCK_BIT;
        }
        if self.screenshot.is_some() {
            // `LEGAIA_DIAG_SLOT_SEAT=tick,lcg,anim,rand` (the minigame film's
            // picture channel): ahead of tick `tick`'s step, stand the slot
            // machine on the capture's two generators and its animation
            // counter with the entry fade run out, as the film's headless
            // session does at its aligned tick.
            if let Some((tick, lcg, anim, rand)) = slot_seat_env()
                && self.tick_no == tick
                && let Some(m) = self.session.host.world.minigames.slot_machine.as_mut()
            {
                m.seat_lcg(lcg, anim);
                m.skip_entry_fade();
                m.seat_rand(rand);
            }
            let scripted_pad = self
                .screenshot
                .as_ref()
                .and_then(|sc| sc.pad_script.get(&self.tick_no).copied())
                .unwrap_or(0);
            // A script-gated capture resumes the retail record when the
            // entry did not start it, and pages its dialog boxes - the
            // same drive the headless seed runs.
            if self.tick_no == legaia_engine_capture::script_gate::SCRIPT_RESUME_TICK
                && let Some(sc) = self.screenshot.as_ref()
                && !sc
                    .script_gate
                    .as_ref()
                    .is_some_and(|g| g.resumed_early.get())
            {
                for &idx in &sc.seat_latches {
                    self.session.host.world.system_flag_set(idx);
                }
            }
            let gate = self
                .screenshot
                .as_ref()
                .and_then(|sc| sc.script_gate.clone());
            let gate_pad = match &gate {
                Some(g) => {
                    g.drive_resume(&mut self.session.host, self.tick_no);
                    // `g` is this tick's copy: carry the early-resume mark
                    // back to the capture's own gate.
                    if g.resumed_early.get()
                        && let Some(own) = self
                            .screenshot
                            .as_ref()
                            .and_then(|sc| sc.script_gate.as_ref())
                    {
                        own.resumed_early.set(true);
                    }
                    let pad = g.advance_pad(&self.session.host.world, self.tick_no);
                    if let Some(own) = self
                        .screenshot
                        .as_ref()
                        .and_then(|sc| sc.script_gate.as_ref())
                    {
                        own.page_up_since.set(g.page_up_since.get());
                    }
                    pad
                }
                None => 0,
            };
            // An end film's presses, counted from the battle-end anchors the
            // recorder marked (`LEGAIA_DIAG_CAST_SEQ_END_PRESSES`).
            let end_pad = super::redraw_present::end_film_pad(
                self.tick_no,
                self.session.host.world.mode == SceneMode::Battle,
            );
            if let Some(seed) = super::redraw_present::end_film_rand_seat() {
                let world = &mut self.session.host.world;
                eprintln!(
                    "end film rand: {seed:#010x} (was {:#010x})",
                    world.rng_state
                );
                world.rng_state = seed;
            }
            if let Some(chars) = super::redraw_present::end_film_xp_seat() {
                let t = &mut self.session.host.world.party.level_up_tracker;
                for c in chars {
                    if let Some(next) = t.level.get(c).and_then(|&level| t.threshold_for(c, level))
                        && let Some(xp) = t.xp.get_mut(c)
                    {
                        eprintln!("end film xp: char {c} {} -> {}", *xp, next - 1);
                        *xp = next.saturating_sub(1);
                    }
                }
            }
            if let Some(round) = super::redraw_present::end_film_round_seat() {
                let world = &mut self.session.host.world;
                eprintln!("end film round: {round} (was {})", world.battle_mode());
                world.battle.monster_ai_state.mode_flags = round;
            }
            self.pad = scripted_pad | scripted_key_pad | gate_pad | end_pad;
        }
        #[cfg(feature = "oracles")]
        if let Some(film) = self.film_window.as_mut() {
            let film = film.get_mut();
            if let Some((n, at)) = film.hud_seat() {
                self.field_party_hud.seat(n, at);
                self.field_party_hud_scene =
                    Some(self.session.host.world.active_scene_label.clone());
            }
            if let Some(options) = film.options_seat() {
                self.options_pins
                    .adopt_saved(&mut self.options_state, options);
            }
            let marquee = film.marquee_seat();
            if let Some((anim, counter, legend)) = marquee {
                // The composer reads the scroll ahead of the frame's own
                // advance, and the dots their palette behind it.
                self.slot_marquee_clock.blink = anim;
                self.slot_marquee_clock.counter = counter.wrapping_sub(1);
                self.slot_marquee_clock.legend_msg = Some(legend);
            }
            self.pad = film.before_tick(&mut self.session, &mut self.menu_runtime);
            if marquee.is_some() {
                // The clock starts over while the machine's art is unread.
                self.refresh_slot_cabinet_gpu();
            }
        }
    }

    /// `--retail-steps` (`LEGAIA_CAST_STEP_TRACK`): start the film's step
    /// track on the pass its recording opens on, by the recorder's own rule
    /// (the capture's gate for a `LEGAIA_DIAG_CAST_SEQ_BEGIN=gate` film, else
    /// the acting seat's cast begin), checked ahead of the tick after it. The
    /// recording's frames are the film's alone: armed from the fight's first
    /// pass, the rounds a drive replayed and a mid-cast state's opening passes
    /// spent them and ran on them, and `battle_dohaty_dohati_chaos_breath`'s
    /// first arm walked `.926` to `.474`. A harness seat.
    fn arm_cast_step_track(&mut self) {
        let w = &self.session.host.world;
        // No early `return`: the frame-path drift gate splices this step
        // into the tick body, where a `return` reads as a frame arm.
        let waiting = w.mode == SceneMode::Battle
            && (w
                .battle
                .retail_step_track
                .as_ref()
                .is_some_and(|t| !t.armed())
                || w.battle
                    .retail_rand_track
                    .as_ref()
                    .is_some_and(|t| t.waiting()));
        if waiting && self.cast_step_track_begins() {
            self.session.host.world.arm_retail_step_track();
            self.session.host.world.arm_retail_rand_track();
        }
        // `LEGAIA_SEAT_CAST_MONSTER_HP`: the recorder writes this HP into
        // every living monster as the recording opens (`--monster-hp`). One
        // the write lowers takes it here, not from the fight's start: Cort's
        // Mystic Shield breaks on the pass that reads it.
        if self
            .screenshot
            .as_ref()
            .is_some_and(|sc| sc.cast_monster_hp.get().is_some())
            && self.cast_step_track_begins()
            && let Some(hp) = self
                .screenshot
                .as_ref()
                .and_then(|sc| sc.cast_monster_hp.take())
        {
            let world = &mut self.session.host.world;
            let party = world.party.party_count as usize;
            for a in world.actors.iter_mut().skip(party) {
                if a.battle_monster_id.is_some() && a.battle.hp > hp {
                    a.battle.hp = hp;
                }
            }
        }
    }

    /// A film's own action is seeded on the capture's ground, which its seed
    /// recentre already moved, so the capture seeds hold the recentre
    /// (`BattleState::seed_recentre_held`). The turns behind the film's Done
    /// band seed on the ground that action left, and retail recentres each of
    /// them (`FUN_801EFE44` at `0x801E2D44`): the hold ends with the action.
    fn release_film_ground_hold(&mut self) {
        let w = &self.session.host.world;
        if w.mode == SceneMode::Battle
            && w.battle.seed_recentre_held
            && w.battle_ctx.action_state == 0x51
            && std::env::var_os("LEGAIA_DIAG_CAST_SEQ").is_some()
            && super::redraw_present::CAST_SEQ_STARTED.load(std::sync::atomic::Ordering::Relaxed)
        {
            let battle = &mut self.session.host.world.battle;
            battle.seed_recentre_held = false;
            battle.capture_reseat = None;
            battle.capture_reseat_bars.clear();
        }
    }

    /// Where a step track opens. `LEGAIA_DIAG_CAST_STEP_ARM=state,phase,word`
    /// names the state's own instant inside a summon band: the first pass
    /// that leaves the action SM under `(state, phase)` with the band word
    /// `ctx[+0x6D8]` at or below `word`. A mid-cast state's recording opens
    /// there, not on the cast's begin, and an arm that waits on the word
    /// reading exactly `0` (PROT 0908's `beq v0,zero` at `0x801F6E10`) only
    /// meets it when the recording's steps drain the word the state held:
    /// armed at the cast's begin, `zenoir_summon_mid_cast`'s arm 3 took
    /// retail's eleven step-`3` frames from `112` where the state stands on
    /// `97`, stepped over `0` on the step-`2` frames, and the band left
    /// `0x35` there. Without it, [`Self::cast_film_begun`]. A harness seat.
    fn cast_step_track_begins(&self) -> bool {
        let at = std::env::var("LEGAIA_DIAG_CAST_STEP_ARM")
            .ok()
            .and_then(|v| {
                let f: Vec<i32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                match f[..] {
                    [s, p, w] => Some((s, p, w)),
                    _ => None,
                }
            });
        match at {
            Some((state, phase, word)) => {
                let w = &self.session.host.world;
                w.mode == SceneMode::Battle
                    && i32::from(w.battle_ctx.action_state) == state
                    && i32::from(w.casting.module_phase) == phase
                    && i32::from(w.battle_ctx.frame_timer) <= word
            }
            // A state the gate names by its displayed frame: the recorder says
            // when the replay stands on the state's own pass.
            None if super::redraw_present::step_track_lag().is_some() => {
                super::redraw_present::AT_STATE_PASS.load(std::sync::atomic::Ordering::Relaxed)
            }
            // A granted flee's film opens on `0x65`, by the recorder's rule.
            // The seats that wait on `Self::cast_film_begun` hold the state's
            // own instant, rounds before the flee, and stay out of it.
            None if std::env::var("LEGAIA_DIAG_CAST_SEQ_BEGIN").as_deref() == Ok("run") => {
                let w = &self.session.host.world;
                w.battle_ctx.action_state == 0x65 && w.battle_ctx.absorbed_seru != 0
            }
            None => self.cast_film_at(true),
        }
    }

    /// Whether a cast film's recording has opened, by the recorder's own
    /// rule: the capture's gate for a `LEGAIA_DIAG_CAST_SEQ_BEGIN=gate` film,
    /// else the acting seat's cast begin (`0x28`, or `0x3C`).
    pub(super) fn cast_film_begun(&self) -> bool {
        self.cast_film_at(false)
    }

    /// [`Self::cast_film_begun`], or with `seats` the pass the film's step
    /// and `rand()` tracks start on (`BattleState::film_seats_on`).
    fn cast_film_at(&self, seats: bool) -> bool {
        let w = &self.session.host.world;
        if std::env::var("LEGAIA_DIAG_CAST_SEQ_BEGIN").as_deref() == Ok("gate") {
            self.capture_gate_met()
        } else {
            // The recorder's seats are retail's: the party on `0..=2`, the
            // monsters from `3`.
            let pc = w.party.party_count.clamp(1, 3) as usize;
            let a = usize::from(w.battle_ctx.active_actor);
            let acting = if a < pc { a } else { 3 + a - pc };
            let seat = std::env::var("LEGAIA_DIAG_CAST_SEQ_SEAT")
                .ok()
                .and_then(|v| v.parse::<usize>().ok());
            w.mode == SceneMode::Battle
                && if seats {
                    w.battle.film_seats_on(w.battle_ctx.action_state, a < pc)
                } else {
                    w.battle.film_begins_on(w.battle_ctx.action_state)
                }
                && seat.is_none_or(|s| s == acting)
        }
    }

    /// A `LEGAIA_DIAG_CAST_SEQ_BEGIN=gate` film lets go of the drive at its
    /// gate and stands the fight on the capture's own instant, once. Called
    /// on the tick the gate opens, right after the session step that opened
    /// it, so the film's first frame (the recorder starts on that tick's
    /// present) already stands on the capture's ground: run only ahead of
    /// the next tick, Bloody Horns' first frame drew Xain on the replay's
    /// pair (`370`) where retail's stands on `502`. A harness seat.
    fn release_battle_drive_at_gate(&mut self) {
        if std::env::var("LEGAIA_DIAG_CAST_SEQ_BEGIN").as_deref() == Ok("gate")
            && self.capture_gate_met()
            && let Some(sc) = self.screenshot.as_ref()
        {
            // The drive holds the capture band's two polls while it steers
            // (`prev_action_cleared` on `0x6F`, `sound_bank_ready` on `0x6E`);
            // once it lets go nothing would answer them, and a gate that
            // opens inside `0x6F` (`battle_map01_gomboo_steal_mid_cast`)
            // parked the band there for the rest of the run.
            if !sc.battle_drive_released.replace(true) {
                let world = &mut self.session.host.world;
                world.battle.prev_action_cleared = true;
                world.audio.sound_bank_ready = true;
                // The capture's ground (`LEGAIA_BATTLE_GROUND_SNAP`): each
                // seat's live pair and heading. The replay's rounds need not
                // have turned or walked a seat where retail's did, and the
                // action framing's yaw is the counter less the framed seat's
                // heading. A heal state's caster and patient faced their
                // earlier targets in `battle_nilboa_amethyst_heal_mid_cast`
                // and stood at `0x800` in the replay. The pairs stand with
                // the headings: a strike's attacker re-faces every pass onto
                // its target's body pair, which the target's heading turns,
                // so a heading seated on a replay's pair moved the attacker's
                // bearing off retail's (`battle_dolk_drake_ghost_strike`'s
                // drake stood `15` units off, and Vahn's retail heading
                // swung its bearing a further `30`). A seat of the harness:
                // it moves no rule.
                let snaps: Vec<_> = sc
                    .battle_ground_snap
                    .iter()
                    .map(|s| legaia_engine_capture::ground_snap::GroundSnap { body: None, ..*s })
                    .collect();
                let _ = legaia_engine_capture::ground_snap::snap_battle_ground(world, &snaps);
                // The bystanders' target bytes (`LEGAIA_BATTLE_SEAT_TARGETS`):
                // the far end of each body's root-motion range poll
                // (`jal 0x8004E2F0` at `0x80047D50`), which the replay never
                // aimed where retail's last rounds did. A seat of the
                // harness, like the ground.
                for &(slot, target) in &sc.battle_seat_targets {
                    if let Some(a) = world.actors.get_mut(usize::from(slot)) {
                        a.battle.active_target = target;
                    }
                }
                // The colour lanes and flash blends the state holds
                // (`LEGAIA_DIAG_FILM_TINT`), which retail's first pass draws
                // before its tint pass eases them. `seat_film_guard` stands
                // them again ahead of the next step, which eases them from
                // there: seated by it alone, the opening frame of
                // `nilboa_aluru_v2_aluru_cannon` drew its two dimming
                // bystanders on the replay's lanes.
                for &(slot, blend, lanes, state) in &sc.film_tint {
                    world.seat_film_tint(slot, blend, lanes, state);
                }
                // The plates and bars the capture holds landed
                // (`LEGAIA_SEAT_HUD_GLIDES_LANDED`): the still's seat waits
                // for the captured tick, which a film never takes, and the
                // replay's raise began on its own clock. The first three
                // passes of `jou_gala_lightning_storm_open` drew both name
                // plates on their way in over retail's standing ones. A seat
                // of the harness.
                if sc.seat_hud_glides_landed {
                    world.battle.land_battle_hud_glides();
                }
                // The capture's frame-cost ring (`LEGAIA_BATTLE_COST_RING`,
                // `entries;cursor`): the frames after the gate run on the
                // ring from where retail's stood, not on the step the walk
                // up to the gate was pinned to.
                if let Some((entries, cursor)) = env_cost_ring() {
                    world.seed_frame_cost_ring(entries, cursor);
                }
                // A physical film's effect pool as the state's RAM holds it
                // (`LEGAIA_SEAT_EFFECT_MASTERS` beside the RAM's children,
                // which `cast-sequence.py --physical` hands over together):
                // the frames after the gate walk on from retail's pool, the
                // children the RAM holds and the masters it caught
                // mid-release, whose children the walker seeds with no call
                // of the spawn API. The replay's own pool is not retail's
                // (`battle_noaru_songi_strike`'s replay holds no master at
                // its gate). A seat of the harness.
                if let Some(masters) = sc.seat_effect_masters.take() {
                    if let Some(children) = sc.seat_effect_children.take() {
                        world.install_effect_child_snapshot(&children);
                    }
                    world.install_effect_master_snapshot(&masters);
                }
                // ... and the boss stage: its palette cyclers on the state's
                // phase, and the arrival's columns gone where the state's RAM
                // holds none (`LEGAIA_SEAT_ARRIVAL_GONE`): a replay reaches
                // its first strike inside their life. A seat of the harness.
                world.land_stage_cyclers();
                if sc.seat_arrival_gone.take() {
                    world.retire_stage_spawns();
                }
                // ... and the effect-script table's parts, the hit rays and
                // sparks of a state saved inside a swing
                // (`LEGAIA_FILM_ACTION_FX_PARTS`, the RAM's): the replay's own
                // burst stands where the replay's hit landed, on its age. A
                // seat of the harness.
                if let Ok(v) = std::env::var("LEGAIA_FILM_ACTION_FX_PARTS") {
                    world.seat_film_action_fx_parts(
                        &legaia_engine_capture::cast_parts::cast_parts_from_env(&v),
                    );
                }
                // ... and the backdrop pair's cue weight, the RAM's own word
                // (`LEGAIA_FILM_BACKDROP_CUE`): the still's seat waits for
                // the captured tick, which a film never takes, and the ramp
                // is a clock the gate does not hold the replay to. A seat of
                // the harness.
                if let Some(w) = std::env::var("LEGAIA_FILM_BACKDROP_CUE")
                    .ok()
                    .and_then(|v| v.trim().parse::<u16>().ok())
                {
                    world.seat_battle_backdrop_cue(w);
                }
                // ... and the ground grid's ambient base word `ctx[+0x890]`,
                // the RAM's own (`LEGAIA_FILM_AMBIENT_BASE`), with the colour
                // it stores: the still's seat is the displayed frame's colour
                // and holds while the gate does, and the ramp steps the word.
                // A seat of the harness.
                if let Some(word) = std::env::var("LEGAIA_FILM_AMBIENT_BASE")
                    .ok()
                    .and_then(|v| v.trim().parse::<u32>().ok())
                {
                    world.battle_ctx.ambient_base = word;
                    world.battle.ambient_stored =
                        legaia_engine_battle_vm::battle_ground_grid::ambient_base_rgb(word);
                }
                // ... and the numerals on the state's ring timers
                // (`LEGAIA_FILM_POPUPS=slot:value:timer,...`, oldest first),
                // the one its newest pass drew for the last time included: the
                // opening frame is that pass. An entry that goes on with a
                // trio (`:x:y:z`) names the struck body's as that pass's
                // readout found it.
                if let Some(entries) = env_popup_ring("LEGAIA_FILM_POPUPS") {
                    for (slot, trio) in env_popup_trios("LEGAIA_FILM_POPUPS") {
                        if let Some(t) = world.battle.readout_trios.get_mut(usize::from(slot)) {
                            *t = Some(trio);
                        }
                    }
                    let step = world.battle_frame_step();
                    let frame = world.battle_frame_id();
                    self.battle_hud.seat_popup_ring(&entries, step, frame);
                }
                // A capture inside a voice line's read (`LEGAIA_SEAT_XA_LEFT=
                // <vsyncs>`, the recording's loaded frames from the gate):
                // the polls run on from where retail's stood.
                if let Some(left) = std::env::var("LEGAIA_SEAT_XA_LEFT")
                    .ok()
                    .and_then(|v| v.trim().parse::<u16>().ok())
                {
                    world.seat_battle_xa_left(left);
                }
                // The framing prologue's counters as the state's RAM holds
                // them (`LEGAIA_SEAT_ATTACK_CAM=ramp,latch,death_ramp,accum`):
                // the replay counted its own passes since the clip commit
                // that zeroed them.
                if let Some(v) = std::env::var("LEGAIA_SEAT_ATTACK_CAM").ok().and_then(|v| {
                    let f: Vec<u32> = v.split(',').filter_map(|t| t.trim().parse().ok()).collect();
                    match f[..] {
                        [r, l, d, a] => Some((r as u8, l as u8, d as u8, a)),
                        _ => None,
                    }
                }) && let Some(cam) = world.battle.camera.as_mut()
                {
                    cam.seat_attack_counters(v.0, v.1, v.2, v.3);
                }
                // The recording's frame phase (`LEGAIA_DIAG_CAST_SEQ_PASS_LEFT=
                // left,step`): the vsyncs before its next pass shows, which a
                // save taken inside a frame leaves short of the engine's fresh
                // one, on the recording's step (`World::seat_gate_frame`).
                if let Some((left, step)) = std::env::var("LEGAIA_DIAG_CAST_SEQ_PASS_LEFT")
                    .ok()
                    .and_then(|v| {
                        let (l, s) = v.split_once(',')?;
                        Some((l.trim().parse::<u8>().ok()?, s.trim().parse::<u8>().ok()?))
                    })
                {
                    world.seat_gate_frame(left, step);
                }
            }
        }
    }

    /// The field pad word this tick hands the world: the options' simulation
    /// knobs re-asserted, a capture's battle bars seeded, and a
    /// `LEGAIA_BATTLE_DRIVE` capture's own pad path over the player's.
    fn resolve_tick_pad(&mut self, field_pad: u16) -> u16 {
        // Re-assert the options' simulation knobs each tick (precise
        // movement, the Field Move default, the reduce-flashing guard,
        // battle Select Attack): scene / New Game transitions can reseed
        // world state, and the knobs are host policy (options file + `R`
        // key), not world state. The browser page runs the same session
        // step on each of its ticks. A save load's option words land first
        // (retail restores them with the card), so this push carries them.
        if self
            .session
            .adopt_loaded_options(&mut self.options_state, &mut self.options_pins)
        {
            self.persist_and_apply_options();
        }
        self.session.apply_option_knobs(&self.options_state, None);
        // `set_pad` also latches the run button off the same word, so
        // there is nothing host-side to keep in sync.
        // A `LEGAIA_BATTLE_DRIVE` capture walks the fight's pad path
        // itself, arming the drive's world seed on the first battle tick.
        // The capture's mid-fight bars, on the first battle tick - the
        // point the headless seed puts them on.
        if let Some(sc) = self.screenshot.as_ref()
            && self.session.host.world.mode == SceneMode::Battle
            && !sc.battle_bars.is_empty()
            && !sc.battle_bars_seeded.replace(true)
        {
            legaia_engine_capture::bar_seeds::apply_bar_seeds(
                &mut self.session.host.world,
                &sc.battle_bars,
            );
            // `LEGAIA_CAST_LEARN=seat,spell,level`: the oracle's damage runs
            // put the injected spell on the caster's list, as the retail
            // probe does (`LEGAIA_LEARN_LEVEL`).
            if let Ok(v) = std::env::var("LEGAIA_CAST_LEARN") {
                let t: Vec<u8> = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
                if let [seat, spell, level] = t[..]
                    && let Some(m) = self
                        .session
                        .host
                        .world
                        .party
                        .roster
                        .members
                        .get_mut(usize::from(seat))
                {
                    let mut list = m.spell_list();
                    list.ids[0] = spell;
                    list.levels[0] = level;
                    list.count = list.count.max(1);
                    m.set_spell_list(list);
                }
            }
            if let Some(seat) = sc.battle_reseat {
                legaia_engine_capture::bar_seeds::arm_capture_reseat(
                    &mut self.session.host.world,
                    seat,
                    &sc.battle_bars,
                    sc.battle_approach_yaw,
                );
            }
        }
        // A seeded party cast waits for the round's prompt, and an ambush
        // plays a round ahead of it. A caster that round felled stands up on
        // the capture's bars, or the cast never begins
        // (`battle_deene_approach_m167_07070607060606`: Noa at `638` HP under
        // Lapis's first strike). A harness seat.
        if let Some(sc) = self.screenshot.as_ref()
            && !sc.battle_bars.is_empty()
        {
            let world = &mut self.session.host.world;
            let felled = world.battle.inflight_seed.as_ref().is_some_and(|seed| {
                seed.caster < world.party.party_count
                    && world
                        .actors
                        .get(usize::from(seed.caster))
                        .is_some_and(|a| a.battle.hp == 0)
            });
            if felled
                && world.mode == SceneMode::Battle
                && world.battle.flow
                    == legaia_engine_battle_menus::battle_flow::BattleFlowState::TurnPrompt
            {
                legaia_engine_capture::bar_seeds::revive_felled_seats(world, &sc.battle_bars);
            }
        }
        // A film that opens on a granted flee re-seats the party's bars on
        // the replay's grant (`legaia_engine_capture::bar_seeds::reseat_party_bars`):
        // the grant test is the recorder's (`0x65` with the roll's outcome up).
        if let Some(sc) = self.screenshot.as_ref()
            && self.session.host.world.mode == SceneMode::Battle
            && !sc.battle_bars.is_empty()
            && self.session.host.world.battle_ctx.action_state == 0x65
            && self.session.host.world.battle_ctx.absorbed_seru != 0
            && std::env::var("LEGAIA_DIAG_CAST_SEQ_BEGIN").as_deref() == Ok("run")
        {
            static RESEATED: std::sync::atomic::AtomicBool =
                std::sync::atomic::AtomicBool::new(false);
            if !RESEATED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                legaia_engine_capture::bar_seeds::reseat_party_bars(
                    &mut self.session.host.world,
                    &sc.battle_bars,
                );
                // ... and stands the runners where the recording's first
                // run-band row holds them (`LEGAIA_SEAT_FLEE_SEATS`): the
                // staging halves and quarters the seats the round before
                // left, and the replay's monsters struck on its own stream.
                // The halted monsters stand with them: the separation pass
                // pushes the runners round their bodies.
                let world = &mut self.session.host.world;
                let seats =
                    legaia_engine_battle_vm::battle_slot::SeatMap::new(world.party.party_count);
                for f in &sc.flee_seats {
                    if let Some(a) = seats
                        .engine(f.seat)
                        .and_then(|e| world.actors.get_mut(usize::from(e)))
                    {
                        (a.move_state.world_x, a.move_state.world_z) = f.live;
                        a.battle.seat = f.body.or(a.battle.seat);
                    }
                }
            }
        }
        if let Some(sc) = self.screenshot.as_ref()
            && self.session.host.world.mode == SceneMode::Battle
            && sc.mystic_shield.replace(false)
        {
            self.session.host.world.raise_mystic_shield();
        }
        // A replayed cast's gate holds the summon head's CD poll for a pass
        // (`PhaseGate::steer`), as the headless seed does.
        // The hold places the gate's frame and ends with it: a child that plays
        // on past its gate (the PCM cast channel's recording) runs the band on
        // the engine's own stage from there. Held on, `jedo_summon_mid_cast`'s
        // arm 2 stood until `0x35` ended, `76` vsyncs past retail's exit.
        if let Some(sc) = self.screenshot.as_ref()
            && sc.gate_met_tick.get().is_none()
            && self.capture_gate_met()
        {
            sc.gate_met_tick.set(Some(self.tick_no));
        }
        if let Some(gate) = self.screenshot.as_ref().and_then(|sc| sc.phase_gate) {
            let gated = self
                .screenshot
                .as_ref()
                .is_some_and(|sc| sc.gate_met_tick.get().is_some());
            if gated {
                gate.release(&mut self.session.host.world);
            } else {
                gate.steer(&mut self.session.host.world);
            }
        }
        self.release_battle_drive_at_gate();
        // A drive's presses are one-tick edges on its own even ticks, as the
        // headless seed's are (it sets the world's pad word directly): the
        // fight takes them on their tick, past the retail pad pipeline,
        // until the drive lets go (`InputState::battle_immediate`). A film
        // that presses on from the drive's screen hands over at
        // `LEGAIA_DIAG_IMMEDIATE_PAD_UNTIL`: the drive lets go there and the
        // fight reads the film's presses through the pipeline. A harness
        // seat (lane O).
        let handed_over = immediate_pad_until().is_some_and(|until| self.tick_no >= until);
        let driving = self.screenshot.as_ref().is_some_and(|sc| {
            sc.battle_drive.is_some() && !sc.battle_drive_released.get() && !handed_over
        });
        self.session.host.world.input.set_battle_immediate(driving);
        match self.screenshot.as_ref() {
            Some(sc) if sc.battle_drive_released.get() || handed_over => field_pad,
            Some(sc) if let Some(drive) = sc.battle_drive => {
                // The drive's own start and press clock, in the headless
                // seed's step order (`DriveClock::pad`): an odd window tick
                // at the start put every press one tick late and dealt the
                // fight onto another stream.
                let mut clock = sc.battle_drive_clock.get();
                let pad = clock.pad(
                    &drive,
                    &mut self.session.host.world,
                    &sc.battle_melee_hits,
                    self.tick_no,
                );
                sc.battle_drive_clock.set(clock);
                // A monster's cast stands on the capture's ground from its
                // first pass, so its effects spawn where retail's did
                // (`ground_snap::hold_cast_caster`).
                legaia_engine_capture::ground_snap::hold_cast_caster(
                    &mut self.session.host.world,
                    &drive,
                    &sc.battle_ground_snap,
                );
                pad
            }
            _ => field_pad,
        }
    }

    /// The tick's world step and the field's frame tail: the session tick
    /// and its scene / battle edges, the minigame side channels, the field
    /// overlay poll, the effect step, the frame-tail effect passes, the menu
    /// session step and the event drains.
    fn tick_field_tail(&mut self, pressed_edge: u16) {
        self.tick_session_step();
        self.tick_side_channels();
        // A shop or prize counter the field VM opened this tick takes its
        // first step inside the poll, on no edge: the press this tick
        // carries already went to the field - typically the Cross that
        // closed the merchant's line and ran the script into op 0x49 - and
        // handing it to the screen too committed the picker's first row on
        // the same press. Retail's screen comes up on a later frame (the
        // menu overlay swaps in).
        let shop_opened_this_tick = self.poll_field_shop();
        self.tick_world_effects();
        self.tick_frame_tail_effects();
        // An open session - an inn prompt, which does not suspend the field -
        // steps here every tick on the tick's own edge, and a closed one
        // unparks its script. Not on the opening tick: the poll stepped it.
        if !shop_opened_this_tick
            && let Some(cue) = tick_menu_runtime_session(
                &mut self.menu_runtime,
                &mut self.session.host.world,
                pressed_edge,
            )
        {
            self.fire_menu_cue(u16::from(cue));
        }
        self.prev_pad = self.pad;
        // Record-mode: advance the log's frame counter so
        // `meta.frames` reflects the recorded duration even
        // when the user closes mid-run with no pad transitions.
        if let Some(log) = self.record_log.as_mut() {
            log.observe_frame(self.session.frames);
        }
        self.tick_event_drains();
    }

    /// Harness seat `LEGAIA_DIAG_WALK_POKE=tick:x:z` (the cutscene films'
    /// probe poke, `LEGAIA_RC_WALK_POKE`): stand the player on `(x, z)` on
    /// that tick, so a walk-on beat a film runs headless runs in the window.
    fn diag_walk_poke(&mut self) {
        let poke = std::env::var("LEGAIA_DIAG_WALK_POKE").ok().and_then(|v| {
            let mut f = v.splitn(3, ':');
            Some((
                f.next()?.parse::<u64>().ok()?,
                f.next()?.parse::<i16>().ok()?,
                f.next()?.parse::<i16>().ok()?,
            ))
        });
        let world = &mut self.session.host.world;
        if let Some((_, x, z)) = poke.filter(|p| p.0 == self.tick_no)
            && let Some(a) = world
                .player_actor_slot
                .and_then(|s| world.actors.get_mut(usize::from(s)))
        {
            (a.move_state.world_x, a.move_state.world_z) = (x, z);
            let y = i32::from(a.move_state.world_y);
            self.session
                .camera
                .seat_settled_player([i32::from(x), y, i32::from(z)]);
        }
    }

    /// The session tick, a scene transition's render rebuild, the battle
    /// drive's hold counter, and the per-tick battle-render / NPC-model edges.
    fn tick_session_step(&mut self) {
        // A recorded cast's `rand()` seed, held on its key so the arm that
        // leaves it draws as retail's did (`LEGAIA_CAST_RAND_SEED`).
        if let Some(seed) = self.screenshot.as_ref().and_then(|sc| sc.cast_rand_seed) {
            legaia_engine_capture::cast_rand::apply_cast_rand_seed(
                &mut self.session.host.world,
                &seed,
            );
        }
        #[cfg(feature = "oracles")]
        self.seat_gate_rand();
        #[cfg(feature = "oracles")]
        self.seat_film_score();
        #[cfg(feature = "oracles")]
        self.seat_state_track();
        self.seat_strike_deal();
        self.diag_walk_poke();
        match self.session.tick() {
            // Door transition: the host loaded a new scene under
            // the window (field-VM op 0x3E/0x3F or a walk-touch
            // door). Rebuild the render-side scene state so the
            // new scene's geometry/VRAM replace the old one's -
            // without this the world model swaps under the OLD
            // scene's meshes.
            Ok(legaia_engine_scene_host::scene_host::SceneTickEvent::SceneEntered { name }) => {
                log::info!("play-window: scene transition -> '{name}'");
                self.rebuild_scene_render_state();
            }
            Ok(_) => {}
            Err(e) => log::error!("session tick: {e:#}"),
        }
        if let Some((turns_taken, outcome)) = self.screenshot.as_ref().and_then(|sc| sc.dome_leg) {
            let world = &mut self.session.host.world;
            // Behind the step, as the headless seed decides it. The hub's
            // first visit ends with the leg, so this lands once.
            if world.minigames.muscle_dome.is_some()
                && world.minigames.muscle_hub.first_visit.is_some()
            {
                world.seat_decided_muscle_leg(legaia_engine_minigames::muscle_dome::LegReport {
                    survived: true,
                    outcome,
                    turns_taken,
                });
            }
        }
        #[cfg(feature = "oracles")]
        if let Some(film) = self.film_window.as_mut() {
            film.get_mut().after_step(&mut self.session);
        }
        // The pack maps an entered map's exits lead to start preparing on
        // worker threads once this tick's own scene rebuild is done, and
        // finished ones move into the host's cache
        // (`legaia_engine_scene_host::expansion_preload`). Reads no world.
        self.session.host.step_expansion_preload();
        if let Some(sc) = self.screenshot.as_ref()
            && let Some(drive) = sc.battle_drive
        {
            let held = if drive.reached(&self.session.host.world) {
                sc.battle_drive_held.get() + 1
            } else {
                0
            };
            sc.battle_drive_held.set(held);
            if let Some(ages) = sc.part_ages.as_ref()
                && drive.in_action_state(&self.session.host.world)
                && part_ages_match(&self.session.host.world, ages)
            {
                let t = self.tick_no;
                let first = match sc.part_age_run.get() {
                    Some((first, last)) if last + 1 == t => first,
                    _ => t,
                };
                sc.part_age_run.set(Some((first, t)));
            }
            if sc.display_lag > 0 {
                let world = &self.session.host.world;
                sc.state_since.set(
                    drive
                        .in_action_state(world)
                        .then(|| sc.state_since.get().unwrap_or(self.tick_no)),
                );
            }
        }
        // The gate may have opened on this step: release the drive before
        // the frame is drawn ([`Self::release_battle_drive_at_gate`]).
        self.release_battle_drive_at_gate();
        // A script gate on the player's clip latch or mid-page in a box takes
        // the displayed frame `display_lag` ticks before the gate: any tick
        // since the engine started replaying the gate's record is a frame
        // retail drew too.
        if let Some(sc) = self.screenshot.as_ref()
            && sc.display_lag > 0
            && let Some(g) = sc.script_gate.as_ref()
            && g.takes_displayed_frame()
            && sc.state_since.get().is_none()
            && g.context(&self.session.host.world).is_some()
        {
            sc.state_since.set(Some(self.tick_no));
        }
        // The Field <-> Battle mode edge, latched on the tick that
        // crossed it. The battle load it runs installs gameplay state as
        // well as meshes - the party's idle / action clips, art banks and
        // art records - so it cannot wait for the display frame: this call
        // used to sit only after the tick loop, and the first one to three
        // battle ticks of a catch-up frame ran without them. The browser
        // page latches the edge per sim tick too (`tick_battle_presentation`).
        // Edge-latched, so the call after the loop is a no-op when this one
        // already fired.
        self.sync_battle_render();
        // A scripted mesh re-bind this tick (motion-VM op `0x0E`) needs
        // the swapped mesh uploaded; the world holds the new id and the
        // draw holds the old one.
        self.rebind_live_npc_models();
        // (Placed-prop animation and the touch/interact dispatch are
        // the world's own - `World::tick_prop_interactions`, inside
        // `World::tick`'s field arm - so this loop has no step for them.
        // It used to call an empty `tick_field_prop_anims` shim, which
        // the drift gate then PAIRED with the browser's real NPC-clip
        // kernel: a `{}` body pairs perfectly by name. The browser twin's
        // two drains are done below, inline in this loop.)
    }

    /// Minigame side channels, the play clock and the dev menu.
    fn tick_side_channels(&mut self) {
        // Minigame side-channels: the minigame and Baka duel cue queues, the
        // dance auto-end + venue, the fishing venue actors (wander / line / floor solve /
        // camera publish / sway), the Baka round chrome, and the shared
        // effect pool. Both it and tick_fishing_banners read the fishing
        // events this world tick raised.
        if self.session.host.world.mode == SceneMode::SlotMachine {
            // The marquee's clock counts from the machine's first frame, and
            // its legend's words are read out of the cabinet's data.
            self.load_slot_cabinet();
        }
        self.tick_minigame_extras();
        // Fishing: advance the HUD's one-shot banner animations (hook /
        // reel-in / miss / auxiliary / strike splash) and cache their
        // draws - the retail driver tail's own per-frame timer loop.
        self.tick_fishing_banners();
        // Muscle Dome: slide the arts entry list window (in while the
        // entry's Triangle list is open, out otherwise).
        self.tick_muscle_arts_list_slide();
        // Opt-in synthetic tile board (`LEGAIA_TILE_BOARD_DEMO=1`): no
        // retail scene script installs one, so this is the visual
        // trigger for the per-cell tile-actor draw pass.
        self.maybe_install_demo_tile_board();
        // Opt-in developer menu (`LEGAIA_DEV_MENU=1`): retail reaches its
        // dev tools from debug branches a player cannot; this is the
        // engine's equivalent entry point.
        self.tick_dev_menu();
    }

    /// The frame-tail effect passes after the scene-graph tick
    /// (`tick_world_effects`): the ocean shimmer, the scripted CLUT-cell
    /// effects and the battle VRAM residency check. The battle face / CLUT /
    /// stage-shell steps run at the end of the battle presentation step
    /// (`drain_and_log_battle_events`), after the HUD fold that arms the
    /// status CLUT latch, as on the page.
    fn tick_frame_tail_effects(&mut self) {
        // World-map ocean shimmer: cycle the 13-frame CLUT animation
        // (self-gates to None off the world map).
        self.advance_ocean_animation();
        // Scripted CLUT-cell effects (field-VM 4C 61 one-shots +
        // cross-fades): drain the world's banked game ticks against the
        // CPU VRAM (self-gates when none are live).
        self.apply_world_clut_fx();
        // The fog pool's render step, once per sim tick through the session
        // step the browser page runs too (`BootSession::step_field_fog`); the
        // draw prep only wraps the quads it left (`take_field_fog_prims`).
        let centre = legaia_engine_world_views::screen_passes::scene_centre(self.scene_aabb);
        let _ = self.session.step_field_fog(centre);
        // Catch any path that re-uploaded VRAM over the battle
        // texture this frame (and restore it).
        self.check_battle_vram_residency();
    }

    /// The tick's event drains: battle events, field events, the dialog
    /// panel, the text balloon, the clip cues and the party HUD countdown.
    fn tick_event_drains(&mut self) {
        // Drain whatever battle events the SM fired this tick,
        // fold their gameplay-state side into the world (HP /
        // status), and ring them into the HUD log.
        self.drain_and_log_battle_events();
        // The audio frame, once every cue of the tick is queued: the duck
        // ramp, the delay scheduler, the matured cues.
        self.tick_sfx();
        // Route field events: ActorSpawned events whose actor
        // carries a `tmd_ref` queue a render-pass mesh upload
        // so spawn-record actors appear in the scene.
        self.drain_and_route_field_events();
        // Mirror the world's dialog request into a rendered,
        // typed-out panel (opened from the scene MES, dropped when
        // the world dismisses the box).
        self.sync_dialog_panel();
        // Commit the `4C E1` balloon's font measurement while `self`
        // is still mutable; the `&self` draw passes read the committed
        // pen/rect off the record.
        self.sync_text_balloon();
        // clip cues (`A2` / `4C 51` for NPCs, `A2 F8` ExecMove for the
        // player), drained every tick in every mode through the shared
        // kernel. This used to run inside the draw pass and only in
        // `SceneMode::Field`, so a cue raised anywhere else waited in the
        // queue for the next field frame.
        self.drain_anim_cues();
        // Advance the field party-status HUD's idle countdown
        // (`FUN_801D0D38`). Its decision is read back in the draw pass.
        self.tick_field_party_hud();
    }
}

/// The attract movie a title session is playing.
fn attract_fmv_id(title: &legaia_engine_title::title::TitleSession) -> Option<i16> {
    match title.phase() {
        legaia_engine_title::title::TitlePhase::Attract { fmv_id, .. } => Some(fmv_id),
        _ => None,
    }
}

/// A numeral ring as the film seats spell it, `slot:value:timer,...`, oldest
/// first (`cast-sequence.py`'s `state_popup_ring`).
fn env_popup_ring(name: &str) -> Option<Vec<(u8, i16, i32)>> {
    let v = std::env::var(name).ok()?;
    let entry = |e: &str| {
        let mut f = e.split(':').map(str::trim);
        Some((
            f.next()?.parse().ok()?,
            f.next()?.parse().ok()?,
            f.next()?.parse().ok()?,
        ))
    };
    Some(v.split(',').filter_map(entry).collect())
}

/// The trios of a popup ring's entries that carry one
/// (`slot:value:timer:x:y:z`), by struck slot.
fn env_popup_trios(name: &str) -> Vec<(u8, [f32; 3])> {
    let entry = |e: &str| {
        let f: Vec<i32> = e.split(':').filter_map(|t| t.trim().parse().ok()).collect();
        match f[..] {
            [slot, _, _, x, y, z] => Some((slot as u8, [x as f32, y as f32, z as f32])),
            _ => None,
        }
    };
    std::env::var(name)
        .map(|v| v.split(',').filter_map(entry).collect())
        .unwrap_or_default()
}

/// `LEGAIA_BATTLE_COST_RING=e0,..,e15;cursor` (the cast-sequence film's seat,
/// from `legaia-parity`'s `frame_cost_ring`): a retail capture's frame-cost
/// ring `0x80084098` and its cursor `gp+0x440`.
fn env_cost_ring() -> Option<([u16; 16], u8)> {
    parse_cost_ring(&std::env::var("LEGAIA_BATTLE_COST_RING").ok()?)
}

/// A frame-cost ring as the film seats spell it, `e0,..,e15;cursor`.
pub(super) fn parse_cost_ring(v: &str) -> Option<([u16; 16], u8)> {
    let (list, cursor) = v.split_once(';')?;
    let parsed: Vec<u16> = list
        .split(',')
        .map(|e| e.trim().parse::<u16>().ok())
        .collect::<Option<_>>()?;
    let entries: [u16; 16] = parsed.try_into().ok()?;
    Some((entries, cursor.trim().parse().ok()?))
}

/// Whether the cast scene's live parts hold the RAM's `(record, wait)`
/// multiset (`ScreenshotConfig::part_ages`).
fn part_ages_match(world: &legaia_engine_core::world::World, ages: &[(u32, i16)]) -> bool {
    let Some(scene) = world.casting.active_summon.as_ref() else {
        return false;
    };
    let mut live: Vec<(u32, i16)> = scene
        .parts
        .iter()
        .filter(|p| !p.finished)
        .filter_map(|p| Some((p.tag?, p.state.wait_timer)))
        .collect();
    let mut want = ages.to_vec();
    live.sort_unstable();
    want.sort_unstable();
    live == want
}

/// `LEGAIA_DIAG_BATTLE_STEP_AT=<tick>,<step>`, read once.
fn battle_step_at() -> Option<(u64, u8)> {
    static AT: std::sync::OnceLock<Option<(u64, u8)>> = std::sync::OnceLock::new();
    *AT.get_or_init(|| {
        let v = std::env::var("LEGAIA_DIAG_BATTLE_STEP_AT").ok()?;
        let (t, s) = v.split_once(',')?;
        Some((t.trim().parse().ok()?, s.trim().parse().ok()?))
    })
}

/// `LEGAIA_DIAG_IMMEDIATE_PAD_UNTIL`, read once.
fn immediate_pad_until() -> Option<u64> {
    static UNTIL: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    *UNTIL.get_or_init(|| {
        std::env::var("LEGAIA_DIAG_IMMEDIATE_PAD_UNTIL")
            .ok()
            .and_then(|v| v.parse().ok())
    })
}

/// `LEGAIA_DIAG_SLOT_SEAT=tick,lcg,anim,rand`, read once.
fn slot_seat_env() -> Option<(u64, u32, u32, u32)> {
    static SEAT: std::sync::OnceLock<Option<(u64, u32, u32, u32)>> = std::sync::OnceLock::new();
    *SEAT.get_or_init(|| {
        let v = std::env::var("LEGAIA_DIAG_SLOT_SEAT").ok()?;
        let mut it = v.split(',').map(str::trim);
        Some((
            it.next()?.parse().ok()?,
            it.next()?.parse().ok()?,
            it.next()?.parse().ok()?,
            it.next()?.parse().ok()?,
        ))
    })
}
