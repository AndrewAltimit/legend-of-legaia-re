//! The minigame keys (`Ctrl` chords, so the letters stay pad-bindable): each
//! toggles one minigame session, and `Ctrl+P` plus the
//! arrows drive the fishing prize exchange while a fishing session is up.

use super::super::super::*;

impl PlayWindowApp {
    /// `Ctrl+K` / `U` / `L` / `P` / `O` / `M` / `B`: the minigame entries and the fishing exchange. `true` when one took the key.
    pub(in crate::window) fn minigame_key(&mut self, code: KeyCode, state: ElementState) -> bool {
        self.key_dance(code, state)
            || self.key_dance_how_to(code, state)
            || self.key_fishing(code, state)
            || self.key_fishing_exchange(code, state)
            || self.key_slot_machine(code, state)
            || self.key_muscle_dome(code, state)
            || self.key_baka_fighter(code, state)
            || self.key_pack_modes(code, state)
            || self.key_card_screen(code, state)
    }

    /// `true` when `code` would start one of the games, modes or the card
    /// screen where the world refuses it (`World::host_launch_refusal`), and
    /// the reason goes on screen. The keys that leave a running one pass, and a
    /// `--key-script`'s over a scene script (`World::door_launch_refusal`).
    pub(in crate::window) fn launch_refused(&mut self, code: KeyCode, state: ElementState) -> bool {
        let launches = matches!(code, KeyCode::Backquote | KeyCode::Backslash)
            || [
                KeyCode::KeyK,
                KeyCode::KeyU,
                KeyCode::KeyL,
                KeyCode::KeyO,
                KeyCode::KeyM,
                KeyCode::KeyB,
            ]
            .into_iter()
            .any(|key| self.chord(code, key));
        let world = &self.session.host.world;
        if !launches
            || state != ElementState::Pressed
            || self.boot_ui.is_active()
            || world.card_screen_open()
            || self.leaves_running_game(code)
        {
            return false;
        }
        let refusal = if self.scripted_key {
            world.door_launch_refusal()
        } else {
            world.host_launch_refusal()
        };
        let Some(why) = refusal else {
            return false;
        };
        self.show_notice(why.into());
        true
    }

    /// `true` when `code` is the key of the game that is running, which it
    /// leaves (each `key_*` below).
    pub(in crate::window) fn leaves_running_game(&self, code: KeyCode) -> bool {
        let own = match self.session.host.world.mode {
            SceneMode::Dance => KeyCode::KeyK,
            SceneMode::Fishing => KeyCode::KeyL,
            SceneMode::SlotMachine => KeyCode::KeyO,
            SceneMode::MuscleDome => KeyCode::KeyM,
            SceneMode::BakaFighter => KeyCode::KeyB,
            SceneMode::Expansion if self.session.host.world.card_screen_open() => {
                KeyCode::Backslash
            }
            SceneMode::Expansion => KeyCode::Backquote,
            _ => return false,
        };
        code == own
    }

    /// `\` (backslash): open the active pack's card menu (binder, boosters,
    /// sell, deck) over the field or the overworld - the twin of the pause
    /// menu's card row; pressed inside it, close it. Inert without pack
    /// cards.
    fn key_card_screen(&mut self, code: KeyCode, state: ElementState) -> bool {
        if code != KeyCode::Backslash || state != ElementState::Pressed || self.boot_ui.is_active()
        {
            return false;
        }
        let frame = self.session.frames;
        let world = &mut self.session.host.world;
        if world.card_screen_open() {
            world.close_card_screen();
            self.record_switch(frame, crate::replay::SwitchChange::LeaveMode);
        } else if matches!(world.mode, SceneMode::Field | SceneMode::WorldMap) {
            if world.open_card_menu() {
                self.record_switch(frame, crate::replay::SwitchChange::CardMenu);
            } else {
                log::info!("cards: the active pack has no cards");
            }
        } else {
            return false;
        }
        true
    }

    // --- expansion game modes ---
    /// `` ` `` (backquote): open the expansion game-mode picker over the
    /// running scene - the active pack's modes, or the built-in practice set
    /// without a pack. Pressed again inside it, leave (a session still in
    /// play is forfeited). The modes read the pad; their controls are in
    /// `docs/subsystems/expansion-modes.md`.
    fn key_pack_modes(&mut self, code: KeyCode, state: ElementState) -> bool {
        if code != KeyCode::Backquote || state != ElementState::Pressed || self.boot_ui.is_active()
        {
            return false;
        }
        let frame = self.session.frames;
        let world = &mut self.session.host.world;
        if world.mode == SceneMode::Expansion {
            world.exit_pack_mode();
            self.record_switch(frame, crate::replay::SwitchChange::LeaveMode);
            log::info!("modes: left the mode seat");
        } else if matches!(world.mode, SceneMode::Field | SceneMode::WorldMap) {
            world.open_pack_mode_picker();
            self.record_switch(frame, crate::replay::SwitchChange::ModePicker);
            log::info!("modes: picker open - Up/Down choose, Cross play, Circle back");
        } else {
            return false;
        }
        true
    }
    // --- end expansion game modes ---

    /// Note a session switch on the record log, when recording.
    fn record_switch(&mut self, frame: u64, change: crate::replay::SwitchChange) {
        if let Some(log) = self.record_log.as_mut() {
            log.record_switch(frame, change);
        }
    }

    /// `Ctrl+K`: toggle the Noa dance (rhythm) minigame. Arms the mode-24 door
    /// warp to the hall (PROT 0980 loads on the drain, the floor read off the
    /// story flags), which runs the beat clock + hit judge; the three judged
    /// buttons are the retail ones - Square / Circle / Triangle.
    /// Pressing Ctrl+K again aborts and logs the final score. The song
    /// also ends itself after its length limit (see below).
    fn key_dance(&mut self, code: KeyCode, state: ElementState) -> bool {
        if self.chord(code, KeyCode::KeyK)
            && state == ElementState::Pressed
            && !self.boot_ui.is_active()
        {
            if self.session.host.world.mode == SceneMode::Dance {
                // Covers the pre-song count-in too: the world holds it, so
                // leaving the mode drops it (and re-queues the hall's own
                // track through `World::restore_minigame_bgm`).
                if let Some(g) = self.session.host.world.exit_dance() {
                    log::info!(
                        "dance: aborted at score {} (pass={})",
                        g.score(),
                        g.passed()
                    );
                }
                // A door-entered hall closes its mode-24 round trip here as
                // the Start escape does (a no-op for a `Ctrl+K`-launched one).
                self.session.host.world.close_minigame_round_trip();
            } else {
                // The mode-24 door warp, as `Ctrl+O` / `M` / `B` and the browser
                // page's dance entry (`play_mg_debug_warp(6)`) take it: the
                // floor comes from the story flags the hall's script reads
                // (`dance_mode_from_flags`), with the warp's round trip and
                // door XA prestage. The key used to build a Qualifier floor of its
                // own and skip the warp.
                self.session.host.world.request_host_minigame_warp(
                    legaia_engine_mode::minigame_entry::MinigameSubId::Dance.sub_id(),
                );
                log::info!(
                    "dance: door warp armed - Square/Circle are the arrows, Triangle spends a groovy move, Ctrl+K to quit"
                );
            }
            return true;
        }
        false
    }

    /// `Ctrl+U`: the how-to dance (retail's setumei mode) with the Disco King
    /// tutorial actor running beside the session - the opening prompt,
    /// the caption steps and the two practice gates, with placeholder
    /// caption text (the overlay's strings are Sony rodata).
    fn key_dance_how_to(&mut self, code: KeyCode, state: ElementState) -> bool {
        if self.chord(code, KeyCode::KeyU)
            && state == ElementState::Pressed
            && !self.boot_ui.is_active()
            && self.session.host.world.mode != SceneMode::Dance
        {
            // The tutorial actor is installed by `World::enter_dance` when the
            // parsed run is a how-to one, so it reaches the browser play page
            // from the same call.
            if self.start_dance_minigame_mode(legaia_engine_minigames::dance::DanceMode::HowTo) {
                log::info!("dance: how-to started - face buttons advance the tutorial");
            }
            return true;
        }
        false
    }

    /// `Ctrl+L`: toggle the fishing minigame. Loads the fishing overlay
    /// (PROT 0972), suspends the current scene, and runs the cast /
    /// fight / score loop; Cross locks the cast and reels (reel A),
    /// Square is reel B. Pressing L again leaves and logs the points.
    fn key_fishing(&mut self, code: KeyCode, state: ElementState) -> bool {
        if self.chord(code, KeyCode::KeyL)
            && state == ElementState::Pressed
            && !self.boot_ui.is_active()
        {
            if self.session.host.world.mode == SceneMode::Fishing {
                if let Some(s) = self.session.host.world.exit_fishing() {
                    log::info!(
                        "fishing: left with {} points (best {})",
                        s.record.points,
                        s.record.best_points
                    );
                }
                self.session.host.world.close_minigame_round_trip();
            } else if self.start_fishing_minigame() {
                log::info!(
                    "fishing: started - Cross/Square casts/locks, Cross reels(A), Square reels(B), Circle/L2 back to shore, Ctrl+L to quit, Ctrl+P = prize exchange (arrows, Enter, Backspace)"
                );
            }
            return true;
        }
        false
    }

    /// `Ctrl+P` (while fishing): toggle the point-exchange prize list on the
    /// pond's own page. While open the keys are the pad's on the exchange's
    /// three screens: Up / Down move the list cursor and the confirm's row,
    /// Enter opens the quantity picker on an available row, then the confirm,
    /// and buys on its Yes; Backspace backs out a screen; Left / Right step
    /// the picker's quantity, and on the list switch the venue page.
    fn key_fishing_exchange(&mut self, code: KeyCode, state: ElementState) -> bool {
        if self.session.host.world.mode == SceneMode::Fishing
            && state == ElementState::Pressed
            && !self.boot_ui.is_active()
        {
            use legaia_engine_core::fishing_exchange_input::{ExchangeInput, ExchangeOutcome};
            let world = &mut self.session.host.world;
            let open = world.minigames.fishing_exchange.is_some();
            // The key -> input map is this host's; what each input DOES (the
            // points bank and the pond's page on open, the venue flip, and
            // the list / picker / confirm the pad runs) is the shared engine
            // kernel the browser play page's exchange panel drives too.
            let input = match code {
                KeyCode::KeyP if self.ctrl_held => Some(ExchangeInput::Toggle),
                KeyCode::ArrowUp if open => Some(ExchangeInput::Up),
                KeyCode::ArrowDown if open => Some(ExchangeInput::Down),
                KeyCode::ArrowLeft if open => Some(ExchangeInput::Left),
                KeyCode::ArrowRight if open => Some(ExchangeInput::Right),
                KeyCode::Enter if open => Some(ExchangeInput::Buy),
                KeyCode::Backspace if open => Some(ExchangeInput::Cancel),
                _ => None,
            };
            if let Some(input) = input {
                // Decoded by the shared fishing entry, so a session walked
                // into through the venue door has them too.
                match world.minigames.fishing_prize_venues.clone() {
                    Some(venues) => match world.fishing_exchange_input(&venues, input) {
                        ExchangeOutcome::Bought(p) => log::info!(
                            "fishing exchange: bought item {:#04x} x{} for {} points ({} left)",
                            p.item_id,
                            p.qty,
                            p.cost,
                            world.minigames.fishing_points
                        ),
                        ExchangeOutcome::Refused if input == ExchangeInput::Buy => {
                            log::info!("fishing exchange: row unavailable (points/limit/one-time)")
                        }
                        _ => {}
                    },
                    None => log::info!("fishing: no exchange tables decoded (disc-free run?)"),
                }
                return true;
            }
        }
        false
    }

    /// `Ctrl+O`: toggle the casino slot-machine minigame. The launch is the
    /// mode-24 door warp itself (`World::request_host_minigame_warp` with
    /// sub-id 3, drained by the scene host next tick), as `Ctrl+B` / `M` and
    /// the browser page's `play_mg_debug_warp` are: the session is the
    /// one a cabinet installs, its balance assigned from the casino coin
    /// bank (`FUN_801CEC94`). A thin bank is the machine's own state-1
    /// gate (fewer than 3 coins cannot spin); the cabinet record's
    /// coin-bank compare that refuses an empty bank at the door is the
    /// walked door's script, which the field VM runs on both hosts.
    /// Cross spins / collects, Square / Cross / Circle stop reels 0 / 1 / 2;
    /// pressing Ctrl+O again cashes the
    /// balance out into the coin bank and leaves.
    fn key_slot_machine(&mut self, code: KeyCode, state: ElementState) -> bool {
        if self.chord(code, KeyCode::KeyO)
            && state == ElementState::Pressed
            && !self.boot_ui.is_active()
        {
            if self.session.host.world.mode == SceneMode::SlotMachine {
                if let Some(m) = self.session.host.world.exit_slot_machine() {
                    log::info!(
                        "slots: cashed out {} coins into the bank (now {})",
                        m.balance(),
                        self.session.host.world.minigames.casino_coins
                    );
                }
                self.session.host.world.close_minigame_round_trip();
            } else {
                self.session.host.world.request_host_minigame_warp(
                    legaia_engine_mode::minigame_entry::MinigameSubId::SlotMachine.sub_id(),
                );
                log::info!(
                    "slots: door warp armed (bank {} coins) - Cross spins/collects, Square/Cross/Circle stop reels 0/1/2, Ctrl+O to cash out",
                    self.session.host.world.minigames.casino_coins
                );
            }
            return true;
        }
        false
    }

    /// `Ctrl+M`: toggle the Muscle Dome contest (an ordinary battle, fought to
    /// a KO - nothing bounds it by turns). The selection is the battle's
    /// command flow: the ring (Left = Attack, Right = Ra-Seru, Down =
    /// Spirit), Auto | Command, the direction entry (Triangle pages the
    /// arts list), the review and Begin | Reselect. Pressing M again
    /// aborts (no reward on an abort).
    ///
    /// The launch is the mode-24 door warp itself
    /// (`World::request_host_minigame_warp`, drained by the scene host next
    /// tick), so the hotkey enters the session the arena door enters -
    /// the lead's own art catalog, the battle-theme swap through
    /// `swap_to_minigame_bgm`, the return warp on the way out. It used to
    /// build its own session, start the track through the director
    /// directly and install Vahn's arts whoever led.
    fn key_muscle_dome(&mut self, code: KeyCode, state: ElementState) -> bool {
        if self.chord(code, KeyCode::KeyM)
            && state == ElementState::Pressed
            && !self.boot_ui.is_active()
        {
            if self.session.host.world.mode == SceneMode::MuscleDome {
                // `World::leave_muscle_dome` is the escape both hosts share:
                // it reports the leg (a leg left undecided is the arena's
                // run / give-up path, retail's `_DAT_80084448 = 4` arm) and
                // settles a contest that has run out.
                if let Some(s) = self.session.host.world.leave_muscle_dome() {
                    use legaia_engine_battle_menus::muscle_dome_session::MusclePhase;
                    let phase = s.phase();
                    match phase {
                        MusclePhase::Won => log::info!("muscle: leg won"),
                        MusclePhase::Lost => log::info!("muscle: leg lost"),
                        _ => log::info!(
                            "muscle: leg abandoned after {} turns - opponent left on {}% HP",
                            s.turn(),
                            s.hp_left()
                        ),
                    }
                }
                // The round trip restores the field's music with the scene.
                self.session.host.world.close_minigame_round_trip();
            } else {
                self.session.host.world.request_host_minigame_warp(
                    legaia_engine_mode::minigame_entry::MinigameSubId::MuscleDome.sub_id(),
                );
                log::info!(
                    "muscle: door warp armed - fight to a KO, arrows enter directions, Cross confirms, Ctrl+M to leave"
                );
            }
            return true;
        }
        false
    }

    /// `Ctrl+B`: toggle the Baka Fighter duel minigame - Square / Circle /
    /// Cross throw the three attacks (`World::tick_baka_fighter`; the
    /// special is retail's auto-finisher, no button); after a decided match the
    /// cabinet takes Left / Right (NEXT GAME / PAY OUT) and Cross.
    /// Pressing B again aborts (no coins on an abort). Launched
    /// through the mode-24 door warp like `Ctrl+M` above, so the overture swap
    /// and the return warp are the door's own.
    fn key_baka_fighter(&mut self, code: KeyCode, state: ElementState) -> bool {
        if self.chord(code, KeyCode::KeyB)
            && state == ElementState::Pressed
            && !self.boot_ui.is_active()
        {
            if self.session.host.world.mode == SceneMode::BakaFighter {
                // `exit_baka_fighter` runs the round trip, and its music
                // restore, itself.
                if let Some(f) = self.session.host.world.exit_baka_fighter() {
                    match f.winner() {
                        Some(0) => log::info!(
                            "baka: match WON - {} coins banked (bank now {})",
                            f.gold_reward(),
                            self.session.host.world.minigames.casino_coins
                        ),
                        Some(_) => log::info!("baka: match lost"),
                        None => log::info!("baka: match aborted"),
                    }
                }
            } else {
                self.session.host.world.request_host_minigame_warp(
                    legaia_engine_mode::minigame_entry::MinigameSubId::BakaFighter.sub_id(),
                );
                log::info!("baka: door warp armed - Square/Circle/Cross attack, Ctrl+B to leave");
            }
            return true;
        }
        false
    }
}
