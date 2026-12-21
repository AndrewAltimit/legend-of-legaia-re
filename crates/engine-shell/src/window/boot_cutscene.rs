//! Extracted from `window.rs` (mechanical split; behavior-preserving).

use super::*;
use legaia_engine_audio::AudioSink;
use legaia_engine_save_state::WorldSaveState;
// `NativeAudioDirector::stop` is a `BgmDirector` trait item; the title/boot
// hand-offs below stop the score through it.
use legaia_engine_scene_host::scene_host::BgmDirector as _;

/// The window's movie lane for the title's attract movie
/// ([`legaia_engine_session::AttractLane`]): the movie runs while the
/// windowed MDEC decoder holds it (`self.cutscene`, which the redraw drain
/// clears when it plays out), and a skip tears the decoder down once the
/// boot-UI match releases `self`.
struct WindowAttractLane {
    live: bool,
    aborted: bool,
}

impl legaia_engine_session::AttractLane for WindowAttractLane {
    fn request_skip(&mut self) {
        self.aborted = true;
    }
    fn running(&mut self) -> bool {
        self.live && !self.aborted
    }
}

/// [`PlayWindowApp::refresh_cards`] over the two ports' fields alone.
/// Answers which ports' cards changed.
fn refresh_card_files(cards: [Option<&mut MountedCard>; 2]) -> [bool; 2] {
    cards.map(|card| {
        card.is_some_and(|card| {
            let changed = card.refresh();
            if changed {
                log::info!("save rack: {} changed on disk; read again", card.label);
            }
            changed
        })
    })
}

fn note_changed(flow: &mut legaia_engine_menus::save_screen::SaveScreenFlow, changed: [bool; 2]) {
    for (port, _) in (0u8..).zip(changed).filter(|(_, c)| *c) {
        flow.note_card_replaced(port);
    }
}

/// Take up what another program wrote to the cards just before a Save, and
/// answer whether the save may go ahead: not when the picked cell now holds a
/// save the open grid did not list (a second window filled it meanwhile).
pub(super) fn refresh_for_save(
    mut cards: [Option<&mut MountedCard>; 2],
    flow: &mut legaia_engine_menus::save_screen::SaveScreenFlow,
    commit: legaia_engine_menus::save_screen::SaveCommit,
) -> bool {
    let changed = refresh_card_files(cards.each_mut().map(|c| c.as_deref_mut()));
    note_changed(flow, changed);
    let ports = cards.each_ref().map(|c| c.as_deref());
    flow.picked_cell_is_as_listed(commit, &card_port_blocks(ports, commit.port))
}

impl PlayWindowApp {
    /// Drive [`legaia_engine_menus::save_screen::SaveScreenFlow`] for the
    /// pause menu's Load / Save sub-screen when it is open this frame, and
    /// return the edge the session should see. The title's Continue screen
    /// runs its own driver ([`legaia_engine_session::ContinueScreen`]).
    ///
    /// Two responsibilities, both the kernel's decision and neither this
    /// host's: *when* a port must be read (the flow asks, once per port), and
    /// what a pad edge means on the block grid. All this shell adds is the
    /// bytes - `disk_port_blocks` turns a port number into fifteen block
    /// snapshots, the same shape the browser's card rack hands over.
    fn service_save_flow(&mut self, edge: u16) -> u16 {
        use legaia_engine_menu_runtime::field_menu_dispatch::FieldMenuSubsession;
        let session = match &self.boot_ui {
            BootUiState::FieldMenu {
                sub: Some(FieldMenuSubsession::Save(s)),
            } => Some(s),
            _ => None,
        };
        let Some(session) = session else { return edge };
        let pending = self.save_flow.pending_read(session);
        let blocks = pending.map(|port| card_port_blocks(self.card_ports(), port));
        // Re-borrow: the port read needed the cards while the session above
        // borrowed `self.boot_ui`.
        let session = match &mut self.boot_ui {
            BootUiState::FieldMenu {
                sub: Some(FieldMenuSubsession::Save(s)),
            } => s,
            _ => return edge,
        };
        let mut flow = std::mem::take(&mut self.save_flow);
        if let (Some(port), Some(blocks)) = (pending, blocks) {
            flow.install_blocks(port, blocks);
        }
        let edge = flow.before_tick(session, edge);
        let request = flow.save_request(session);
        self.save_flow = flow;
        // A card Save writes while "Saving to MEMORY CARD" is up, and the
        // beat's result line reports what the write did - retail's order.
        if let Some(request) = request {
            let ok = self.write_save_commit(request);
            let mut flow = std::mem::take(&mut self.save_flow);
            if let BootUiState::FieldMenu {
                sub: Some(FieldMenuSubsession::Save(s)),
            } = &mut self.boot_ui
            {
                flow.finish_save_request(s, ok);
            }
            self.save_flow = flow;
        }
        edge
    }

    /// The two ports' cards: port 1 the window's own, port 2 `--card`'s.
    pub(super) fn card_ports(&self) -> [Option<&MountedCard>; 2] {
        [self.port1_card.as_ref(), self.card.as_ref()]
    }

    /// Take up what another program wrote to either port's card file since it
    /// was mounted, before the card is listed or written (the browser page's
    /// `storage` listener does the same for its cards).
    pub(super) fn refresh_cards(&mut self) {
        let changed = refresh_card_files([self.port1_card.as_mut(), self.card.as_mut()]);
        note_changed(&mut self.save_flow, changed);
    }

    /// Write the live session into the rack cell a Save's commit beat asked
    /// for: grid cell `cell` of the card in `port` (save number `cell`),
    /// through the kernel the browser rack writes with, then the card back to
    /// its file. `true` when the bytes are down.
    fn write_save_commit(&mut self, commit: legaia_engine_menus::save_screen::SaveCommit) -> bool {
        if !refresh_for_save(
            [self.port1_card.as_mut(), self.card.as_mut()],
            &mut self.save_flow,
            commit,
        ) {
            log::warn!(
                "save screen: port {} save {} was written by another program since it was listed; \
                 nothing written",
                commit.port + 1,
                commit.cell + 1
            );
            return false;
        }
        let resume = self.session.current_resume();
        let sf = self.session.host.world.save_full();
        let index = self.session.host.index.clone();
        let card = match commit.port {
            0 => self.port1_card.as_mut(),
            1 => self.card.as_mut(),
            _ => None,
        };
        let Some(card) = card else {
            log::warn!(
                "save screen: port {} holds no card; nothing written",
                commit.port + 1
            );
            return false;
        };
        // The grid cell is the save number; the block is wherever the card
        // already files that number, else the lowest free block.
        let cell = commit.cell;
        let wrote = legaia_engine_menu_runtime::card_write::write_save_into_cell(
            card,
            cell,
            &sf,
            &resume,
            Some(&index),
        )
        .map_err(anyhow::Error::msg)
        .and_then(|w| {
            // A card mounted from no file (a blank one standing in for a
            // port-1 image that did not mount) has nowhere to go; a harness
            // run writes nothing to the player's directory.
            if !self.persist_disabled || self.persist_cards {
                if card.path.is_none() {
                    // The save would live only in this session's memory and
                    // be gone on the next launch: say so on the save screen
                    // rather than report a save that is not kept.
                    anyhow::bail!("card {} has no file to write back to", card.label);
                }
                card.persist()?;
            }
            Ok(w)
        });
        match wrote {
            Ok(w) => {
                log::info!(
                    "save screen: saved port {} cell {cell} as save {} (scene '{}'{})",
                    commit.port + 1,
                    w.save_slot,
                    resume.scene,
                    if w.ext_written {
                        ""
                    } else {
                        ", engine ext withheld"
                    }
                );
                true
            }
            Err(e) => {
                log::warn!(
                    "save screen: save into port {} cell {cell} failed: {e:#}",
                    commit.port + 1
                );
                false
            }
        }
    }

    /// Move the bytes a finished save screen asked for.
    ///
    /// [`SaveCommit`](legaia_engine_menus::save_screen::SaveCommit) is in rack
    /// coordinates: `port` is the card the player picked off the pill row,
    /// `cell` the block they picked out of its 5x3 grid. This shell mounts
    /// its save directory as the card in port 1, where cell `i` is
    /// `slot_{i:02}` - a plain index, not the `i + 1` a real card's block 0
    /// directory forces. Any other port is unmounted and there is nothing to
    /// move.
    ///
    /// A **Save** records the loaded scene as the file's resume point
    /// ([`legaia_engine_session::native::NativeSession::current_resume`]). A
    /// **Load** resumes through [`legaia_engine_session::native::NativeSession::resume_save`],
    /// the landing order the browser page's `play_resume_save` shares
    /// (`legaia_engine_scene_host::resume::land_save`): the save's own scene - retail
    /// resumes a save where it was written - else the scene already running,
    /// never a New Game. The world is hydrated after the entry, so the field
    /// VM's first tick sees the saved story state in the saved scene. Returns
    /// `true` when a scene was entered (the caller's screen state is stale
    /// then).
    fn apply_save_commit(&mut self, commit: legaia_engine_menus::save_screen::SaveCommit) -> bool {
        self.apply_card_save_commit(commit)
    }

    /// [`Self::apply_save_commit`] for either port: a Load out of the port's
    /// memory-card image, resumed into the save's own scene, or a Save into
    /// it.
    ///
    /// A Save goes through the kernel the browser rack writes with
    /// ([`legaia_engine_menu_runtime::card_write::write_save_into_cell`]) - the block's
    /// save number, payload, engine ext tail, resume point, identity and
    /// directory claim are decided there - and the card is then written back
    /// to the image file it was mounted from. Either step failing raises the
    /// shared refusal notice rather than closing on a log line.
    fn apply_card_save_commit(
        &mut self,
        commit: legaia_engine_menus::save_screen::SaveCommit,
    ) -> bool {
        use legaia_engine_menus::save_screen::SaveCommitKind;
        let cell = commit.cell;
        use legaia_engine_menus::save_screen::SaveRefusal;
        if self
            .card_ports()
            .get(commit.port as usize)
            .copied()
            .flatten()
            .is_none()
        {
            log::warn!(
                "save screen: port {} holds no card; nothing read",
                commit.port + 1
            );
            self.save_flow.refuse(SaveRefusal::CardReadFailed);
            return false;
        }
        if matches!(commit.kind, SaveCommitKind::Save) {
            if !self.write_save_commit(commit) {
                self.save_flow.refuse(SaveRefusal::CardWriteFailed);
            }
            return false;
        }
        let Some(card) = self.card_ports()[commit.port as usize] else {
            return false;
        };
        let Some((sf, resume)) = card.save_numbered(usize::from(cell)) else {
            log::warn!(
                "save screen: port {} holds no save {}",
                commit.port + 1,
                cell + 1
            );
            self.save_flow.refuse(SaveRefusal::CardReadFailed);
            return false;
        };
        let landing = self
            .session
            .resume_save(sf, &resume.scene, &self.field_live_opts);
        log::info!(
            "save screen: loaded port {} save {}, landed {} ({:?})",
            commit.port + 1,
            cell + 1,
            landing.kind(),
            landing.scene()
        );
        if landing.entered_scene() {
            self.rebuild_scene_render_state();
            return true;
        }
        false
    }

    /// Fire the pause menu's own blip for this frame's pad edges. Which cue,
    /// if any, is the engine's one rule
    /// ([`legaia_engine_menu_runtime::field_menu_dispatch::pause_frame_blip`]) - the browser play
    /// page asks the same function through `play_menu_edge_blip`.
    /// `start_closes_menu` is whether this frame's Start closes the menu:
    /// on the root row list it does, inside a sub-screen it does not.
    pub(super) fn fire_menu_cues(&mut self, pressed: u16, start_closes_menu: bool) {
        let sub = match &self.boot_ui {
            BootUiState::FieldMenu { sub } if !self.menu_runtime.notice_held() => sub.as_ref(),
            _ => None,
        };
        if let Some(blip) = legaia_engine_menu_runtime::field_menu_dispatch::pause_frame_blip(
            pressed,
            start_closes_menu,
            self.session.field_menu.as_ref(),
            sub,
        ) {
            self.fire_menu_cue(u16::from(blip.cue()));
        }
    }

    /// Queue one menu cue on the director (no-op with audio off), through
    /// the one UI-blip routing the page uses too (`AudioDirector::queue_ui_cue`).
    pub(super) fn fire_menu_cue(&mut self, cue: u16) {
        if let Some(bgm) = self.session.bgm.as_mut() {
            bgm.queue_ui_cue(cue);
        }
    }

    /// Advance the SFX scheduler while a boot-UI arm owns the frame. The
    /// scene tick is skipped then, and with it the tick's audio frame
    /// ([`Self::tick_sfx`], the only other place the scheduler ticks), so a menu cue queued on
    /// the pause menu would otherwise wait for the menu to close to sound.
    ///
    /// The step is the session's (`BootSession::step_overlay_sfx`), which the
    /// browser play page runs under the same screens.
    pub(super) fn tick_menu_sfx(&mut self) {
        let _ = self.session.step_overlay_sfx();
    }

    /// The tick's audio frame: the duck ramp, the delay scheduler and the
    /// cues that matured (`BootSession::step_audio_frame`), after every step
    /// of the tick that queues one. The browser play page runs the same
    /// session step in its own `tick_sfx`, at the same point of its frame.
    pub(super) fn tick_sfx(&mut self) {
        let _ = self.session.step_audio_frame();
    }

    /// Score the title screen through the session's
    /// `BootSession::start_title_bgm`. Called on every entry to the title
    /// card ([`BootUiState::FrontEnd`]); the director suppresses a same-id
    /// restart, so re-entering from the save-select / options panels never
    /// drops the playhead. A `false` return (no disc bank, audio off) simply
    /// leaves the title silent.
    fn start_title_bgm(&mut self) {
        if !self.session.start_title_bgm() {
            log::debug!("title: theme bgm unavailable; title stays silent");
        }
    }

    /// A New Game from a cold title: the window's own VRAM copy forgets the
    /// scene it ran behind the menu, as the session's does
    /// (`BootSession::begin_new_game_launch`), so the opening's build does not
    /// carry it (`WorldToggles::field_vram_carry`).
    fn drop_vram_behind_cold_title(&mut self, cold: bool) {
        if cold {
            self.cpu_vram_base = None;
        }
    }

    /// Put the title card back up - a refused Options row, a backed-out
    /// Continue, a title-opened menu closing, the post-wipe title - through
    /// the session's one constructor with a fresh scan of both card ports,
    /// and score it.
    pub(super) fn reopen_title(&mut self) {
        self.session.host.world.hold_title_rand();
        self.boot_ui = BootUiState::FrontEnd(self.session.front_end_title());
        self.start_title_bgm();
    }

    /// The title a party wipe lands on: retail's own entry, the menu
    /// washing in from white
    /// (`TitleSession::for_front_end_after_wipe`), under the title theme.
    pub(super) fn reopen_title_after_wipe(&mut self) {
        self.boot_ui = BootUiState::FrontEnd(self.session.front_end_title_after_wipe());
        self.start_title_bgm();
    }

    /// Tick the boot-UI state machine (when active) using the latest
    /// pad bitmask. Returns `true` if the boot UI is still active and
    /// the scene tick should be skipped this frame.
    pub(super) fn tick_boot_ui(&mut self) -> bool {
        // The edge-triggered "newly pressed" mask. The pause menu's lists
        // read it with the window kernel's cursor auto-repeat folded in
        // (`BootSession::pause_menu_edge`, the page's `play_menu_input`
        // twin); the title's screens read the plain edge.
        let mut pressed = self.pad & !self.prev_pad;
        if let BootUiState::FieldMenu { sub } = &self.boot_ui {
            pressed = self.session.pause_menu_edge(pressed, sub.as_ref());
        }
        // The pause menu reads nothing while a window slides (retail's
        // `_DAT_8007BB80`): the shared lock, stepped once per menu frame
        // ahead of every pre-empt and cue - the page's `play_menu_input`
        // and `BootSession`'s own step call the same gate.
        if let BootUiState::FieldMenu { sub } = &self.boot_ui
            && !legaia_engine_menu_runtime::field_menu_dispatch::pause_slide_gate(
                &mut self.session.host.world,
                self.session.field_menu.as_ref(),
                sub.as_ref(),
            )
        {
            pressed = 0;
        }
        // The title's Continue screen runs its own driver on the raw edge.
        let raw_pressed = pressed;
        // Save-screen driver first: answer the card read the flow is waiting
        // on and let it step the block-grid cursor / gate an empty-block Load
        // BEFORE the session sees this edge. It runs ahead of the match
        // because the match borrows `self.boot_ui` for the rest of the tick.
        let pressed = self.service_save_flow(pressed);
        // A refusal notice owns the pad while it is up: the edge that
        // dismisses it must not also drive the menu behind it.
        let pressed = if self.save_flow.tick_refusal(pressed) {
            0
        } else {
            pressed
        };
        // Read-only copy for the commit below, taken for the same reason.
        let save_flow = self.save_flow.clone();
        let cross = pressed & 0x4000 != 0;
        let circle = pressed & 0x2000 != 0;
        let triangle = pressed & 0x1000 != 0;
        // Read before the match: it borrows `self.boot_ui`, so the title
        // arm cannot call back into `self`.
        let cutscene_live = self.cutscene.is_some();
        // Same reason: the Key Config screen consumes one key name per
        // physical press, and the match holds `self.boot_ui` for the rest of
        // the tick. Taken unconditionally - a key latched while no rebind
        // screen is open is stale by the next frame and must not survive to
        // be bound later.
        let pending_key = self.pending_key_name.take();
        let last_pad = self.last_pad;
        let mut start_attract: Option<i16> = None;
        // The player aborted the attract movie this tick; the decoder is torn
        // down below, once the match has released `self.boot_ui`.
        let mut abort_attract = false;
        // The attract came back to the menu this tick, played or not.
        let mut attract_finished = false;
        // The pause menu's blips, off the raw edges before any screen
        // consumes them - the browser page asks the same engine rule. Start
        // blips as a cancel only where it closes the menu: a sub-screen
        // owns the pad and gets Start as an ordinary edge. Ahead of the
        // match because the match holds `self.boot_ui` for the rest of the
        // tick.
        if let BootUiState::FieldMenu { sub } = &self.boot_ui {
            let start_closes_menu = sub.is_none();
            // A grid confirm the card screen refused still sounds
            // (`SaveScreenFlow::blip_edge`).
            self.fire_menu_cues(self.save_flow.blip_edge(pressed), start_closes_menu);
        }

        let boot_ui_active = match &mut self.boot_ui {
            BootUiState::Inactive => false,
            BootUiState::FrontEnd(front_end) => {
                // The logos, the mode-table hand-off after them, the title
                // tick and the attract hand-off are the session's one front
                // end (`legaia_engine_session::front_end`), the browser
                // page's too; this arm supplies the rack scan and the movie
                // lane, and acts on what the step reports.
                use legaia_engine_session::FrontEndStep;
                use legaia_engine_title::title::TitleOutcome;
                let mut lane = WindowAttractLane {
                    live: cutscene_live,
                    aborted: false,
                };
                let step = front_end.step(&mut self.session.mode_seat, pressed, &mut lane);
                match step {
                    FrontEndStep::TitleOpened(_) => self.start_title_bgm(),
                    FrontEndStep::AttractStart(id) => start_attract = Some(id),
                    FrontEndStep::AttractEnded if lane.aborted => abort_attract = true,
                    FrontEndStep::AttractEnded => attract_finished = true,
                    FrontEndStep::Picked(TitleOutcome::NewGame) if self.run_rules_screen => {
                        // The New Game rules screen first (the page's
                        // `play_run_rules_open`); its retail rules with the
                        // cursor on Start make one confirm the original New
                        // Game.
                        // The suggested seed comes off the clock, as the
                        // page's does: the frame count is the same at every
                        // title, and dealt every player one seed. A scripted
                        // run keeps a fixed one.
                        let entropy = if self.scripted_run() {
                            0x5EED
                        } else {
                            std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map_or(0, |d| d.as_millis() as u64)
                                ^ 0x5EED
                        };
                        let ports = [self.port1_card.as_ref(), self.card.as_ref()];
                        legaia_engine_session::run_rules::open_run_rules_screen(
                            &mut self.session.host.world,
                            ports,
                            entropy,
                        );
                        self.boot_ui = BootUiState::RunRules;
                        // A Start mashed through the title would confirm
                        // the rules unseen: hold presses off for a second.
                        self.quiet_input();
                    }
                    FrontEndStep::Picked(TitleOutcome::NewGame) => {
                        // Mirror the retail NEW GAME -> field-launch (master
                        // mode 2 -> mode 3): one call on both hosts - the
                        // seeded slate, the title theme stopped, and the
                        // shared opening order (`resume::enter_new_game`:
                        // `opdeene`, else `town01`). The page's twin is
                        // `play_new_game`. See docs/subsystems/boot.md
                        // "New Game boot chain".
                        let cold = !self.session.host.world.game_behind_title;
                        match self.session.start_new_game(&self.field_live_opts) {
                            Some(scene) => {
                                // The cutscene -> Rim Elm handoff is armed
                                // inside `enter_field_scene` off opdeene's
                                // MAN timeline
                                // (World::arm_prologue_handoff_from_man).
                                log::info!(
                                    "new game: seeded party_count={}, entered '{scene}'",
                                    self.session.host.world.party.party_count,
                                );
                                // The host swapped to the prologue scene:
                                // rebuild the render-side scene state so its
                                // geometry replaces the boot scene's.
                                self.drop_vram_behind_cold_title(cold);
                                self.rebuild_scene_render_state();
                            }
                            None => log::warn!(
                                "new game: no opening scene would enter; staying on the \
                                 pre-booted scene"
                            ),
                        }
                        self.boot_ui = BootUiState::Inactive;
                    }
                    FrontEndStep::Picked(TitleOutcome::Continue) => {
                        // Retail's title card manager over the shell's two
                        // card ports, each a mounted card image: the
                        // session's one Continue screen, the browser page's
                        // too, with no field gate in front.
                        self.refresh_cards();
                        self.boot_ui = BootUiState::Continue(
                            legaia_engine_session::ContinueScreen::open(self.card_ports()),
                        );
                    }
                    FrontEndStep::Picked(TitleOutcome::Options) => {
                        // The retail options screen is the pause menu's
                        // framed Options sub-screen; the title reaches it
                        // through the same menu runtime the Start press
                        // does, as the browser play page's title does
                        // (`play_menu_open_row("Options")`). A refused
                        // open leaves the title up.
                        if !self.open_menu_row_from_title(
                            legaia_engine_menus::field_menu::FieldMenuRow::Options,
                        ) {
                            self.reopen_title();
                        }
                    }
                    FrontEndStep::Logos | FrontEndStep::Title(_) | FrontEndStep::AttractPlaying => {
                    }
                }
                true
            }
            BootUiState::RunRules => {
                use legaia_engine_session::run_rules::{RunRulesStep, step_run_rules_screen};
                match step_run_rules_screen(&mut self.session.host.world, raw_pressed, self.pad) {
                    RunRulesStep::Running => {}
                    RunRulesStep::Cancelled => self.reopen_title(),
                    RunRulesStep::Start { rules, source } => {
                        log::info!("new game: run rules {:?}", rules.summary());
                        let cold = !self.session.host.world.game_behind_title;
                        match self.session.start_run(
                            rules,
                            source.map(|s| *s),
                            &self.field_live_opts,
                        ) {
                            Some(scene) => {
                                log::info!("new game: entered '{scene}'");
                                self.drop_vram_behind_cold_title(cold);
                                self.rebuild_scene_render_state();
                            }
                            None => log::warn!("new game: no opening scene would enter"),
                        }
                        self.boot_ui = BootUiState::Inactive;
                    }
                }
                true
            }
            BootUiState::BossRush => {
                let world = &mut self.session.host.world;
                if legaia_engine_session::run_rules::boss_rush_screen_input(world, raw_pressed) {
                    self.reopen_title();
                } else if !legaia_engine_session::run_rules::boss_rush_screen_up(world) {
                    self.boot_ui = BootUiState::Inactive;
                }
                true
            }
            BootUiState::Continue(screen) => {
                // The refusal notice, the card read, the block grid and the
                // confirm are the session's one Continue screen
                // (`legaia_engine_session::ContinueScreen`), the browser
                // page's too; this arm supplies the ports, sounds the blip
                // and lands what it loaded. It steps on the raw edge: the
                // window's `save_flow` above serves the pause menu only.
                use legaia_engine_session::ContinueStep;
                let ports = [self.port1_card.as_ref(), self.card.as_ref()];
                let step = screen.step(raw_pressed, ports);
                // The Load's `LaunchFade` stores the live audio level each
                // frame: the title theme swells, then fades out.
                let level = screen.music_level();
                if let Some(bgm) = self.session.bgm.as_mut() {
                    bgm.front_end_level_frame(level);
                }
                if let Some(blip) = step.blip() {
                    self.fire_menu_cue(u16::from(blip.cue()));
                }
                match step {
                    ContinueStep::Running { .. } => {}
                    ContinueStep::BackedOut { .. } => {
                        // Back to title (the theme is already up; the
                        // director suppresses the same-id restart).
                        self.reopen_title();
                    }
                    ContinueStep::Loaded { load, .. } => {
                        // A Load re-enters the save's own scene; the
                        // pre-booted `--scene` is only the fallback for a
                        // file with no resume point.
                        let landing =
                            self.session
                                .resume_save(load.save, &load.scene, &self.field_live_opts);
                        log::info!(
                            "continue: port {} block {} landed {} ({:?})",
                            load.port + 1,
                            load.block,
                            landing.kind(),
                            landing.scene()
                        );
                        if landing.entered_scene() {
                            self.rebuild_scene_render_state();
                        }
                        // Hand the score from the title theme to the loaded
                        // scene: stop, then re-play the world's own op-0x35
                        // track when it is a global-pool id.
                        if let Some(bgm) = self.session.bgm.as_mut() {
                            bgm.stop();
                            // The scene load rests the level the fade left at 0.
                            bgm.rest_audio_level();
                        }
                        self.session.restore_field_bgm();
                        self.boot_ui = BootUiState::Inactive;
                    }
                }
                true
            }
            BootUiState::FieldMenu { sub } => {
                use legaia_engine_menu_runtime::field_menu_dispatch::{
                    FieldMenuSubsession, SubsessionHandoff, finish_subsession,
                    tick_open_subsession, tick_root_list,
                };
                // The menu session is hosted by the NativeSession (so headless
                // drivers share it); if it vanished out from under the UI
                // arm, drop back to the scene.
                if self.session.field_menu.is_none() {
                    self.boot_ui = BootUiState::Inactive;
                    return true;
                }
                // Window 7 (spell level-up notice) owns the pad while armed:
                // retail's cast sub-screens stall on the confirm | cancel
                // masks after the widget-VM `[open window 7]` script
                // (`0x801E4D50` / `0x801E4D78`), and nothing else on the pad
                // moves. The press both dismisses and is consumed.
                if self
                    .menu_runtime
                    .dismiss_spell_level_notice(cross, circle, triangle)
                {
                    return true;
                }
                // Window 8 (art learned) - the Items use sub-screen's same
                // confirm | cancel stall after `[open window 8]`.
                if self
                    .menu_runtime
                    .dismiss_art_learned_notice(cross, circle, triangle)
                {
                    return true;
                }
                // A bind committed inside the Options sub-session's Key
                // Config screen this tick. Held in a local because
                // `self.mapping` cannot be written while `sub` borrows
                // `self.boot_ui`.
                let rebound_in_menu;
                if let Some(active_sub) = sub.as_mut() {
                    // Key Config labels the controller pressed last.
                    if let (
                        Some(style),
                        legaia_engine_menu_runtime::field_menu_dispatch::FieldMenuSubsession::Config(
                            s,
                        ),
                    ) = (last_pad, &mut *active_sub)
                    {
                        s.set_pad_style(style);
                    }
                    // A sub-session is open: the shared step (with the
                    // Status screen's Triangle -> Arts editor extension)
                    // routes the edge and hands back a committed rebind.
                    rebound_in_menu = tick_open_subsession(
                        active_sub,
                        pressed,
                        pending_key,
                        &mut self.session.host.world,
                    );
                    // A use or cast that raised window 7 / 8 leaves its
                    // screen up; the runtime holds the notice over it.
                    self.menu_runtime
                        .arm_raised_notices(&mut self.session.host.world);
                    if active_sub.is_done() {
                        // Fold the outcome into the world through the one
                        // router every host shares; only the save rack and
                        // the options file are this host's.
                        let finished = sub.take().expect("sub was Some");
                        let mut done = finish_subsession(finished, &mut self.session.host.world);
                        let close_menu = done.close_menu;
                        // Windows 7 / 8: the runtime holds the beat and this
                        // arm's pre-empts above hold the pad.
                        self.menu_runtime.arm_finished_notices(&mut done);
                        match done.handoff {
                            SubsessionHandoff::Applied => {}
                            // The retail Load / Save rows, committed through
                            // the shared flow: the outcome names the card
                            // port, the grid names the block.
                            SubsessionHandoff::Save(s) => {
                                if let Some(c) = save_flow.commit(&s)
                                    && self.apply_save_commit(c)
                                {
                                    // The Load re-entered the save's scene:
                                    // the menu was opened over a scene that
                                    // is gone. Drop it and let the fresh
                                    // scene's own mode stand rather than
                                    // the one the menu suspended.
                                    let mode = self.session.host.world.mode;
                                    self.session.close_field_menu();
                                    self.session.host.world.mode = mode;
                                    self.session.mode_seat.adopt_scene_mode(mode);
                                    self.boot_ui = BootUiState::Inactive;
                                    return true;
                                }
                            }
                            SubsessionHandoff::Options(state) => {
                                self.options_state = state;
                                self.persist_and_apply_options();
                            }
                        }
                        // A title-opened menu has no root screen to return
                        // to: the sub-screen's exit closes it entirely.
                        // A Door use's exit code closes the whole menu
                        // (`FinishedSubsession::close_menu`).
                        if let Some(menu) = self.session.field_menu.as_mut() {
                            let _ = menu.resume(self.menu_from_title || close_menu);
                        }
                    }
                    // Adopt + persist the rebind now that the `self.boot_ui`
                    // borrow is dead: the live table is what the very next
                    // key event resolves through, and the file is the same
                    // `legaia-input.toml` the CLI editor writes.
                    if let Some(mapping) = rebound_in_menu {
                        // A controller bind's button is still down: keep it out
                        // of the fold until it is let go (`swallow_held`).
                        if mapping.gamepad != self.mapping.gamepad
                            && let Some(gp) = self.gamepad.as_mut()
                        {
                            gp.swallow_held();
                        }
                        self.mapping = mapping;
                        self.persist_bindings();
                    }
                    // A sub-screen whose exit closes the menu closes it on
                    // this tick, as the page does (`play_menu_input`).
                    self.close_finished_menu();
                    return true;
                }
                // Select with an expansion pack active opens its Journal
                // over the root list (the engine extension every host
                // shares; the retail list has no Select arm).
                if let Some(view) =
                    legaia_engine_menu_runtime::field_menu_dispatch::journal_on_select(
                        pressed,
                        &self.session.host.world,
                    )
                    && let Some(menu) = self.session.field_menu.as_mut()
                    && let Some(journal) =
                        legaia_engine_menu_runtime::field_menu_dispatch::open_journal(menu, view)
                {
                    *sub = Some(journal);
                    return true;
                }
                // After Cross on a row the menu phase becomes Suspended.
                // Build the matching sub-session and route control there.
                let suspended_row = self
                    .session
                    .field_menu
                    .as_mut()
                    .and_then(|menu| tick_root_list(menu, pressed));
                if let Some(row) = suspended_row {
                    refresh_card_files([self.port1_card.as_mut(), self.card.as_mut()]);
                    // The shell's save rack: retail's two card ports, each
                    // a mounted card image. Its kind is what puts a Load /
                    // Save sub-session in the two-stage flow.
                    let rack = card_port_rack([self.port1_card.as_ref(), self.card.as_ref()]);
                    self.save_flow.reset();
                    // Build sub-sessions from the DISC tables the boot path
                    // already installed on the world (spell table, equipment
                    // bonus table) plus the live saved-chain library - not
                    // throwaway vanilla()/new() placeholders, which ignored
                    // any randomizer/disc data and dropped Arts edits.
                    let world = &self.session.host.world;
                    let chain_library = world.chain_library();
                    let mut built = FieldMenuSubsession::build(
                        row,
                        world,
                        &self.options_state,
                        &rack,
                        &chain_library,
                        &world.tables.spell_catalog,
                        &world.tables.equipment_table,
                    );
                    // The Options screen opens its engine-only Key Config screen
                    // off Select only where a host has a binding table to edit;
                    // the browser play page arms it off its own stored table.
                    built.arm_key_rebind(self.mapping.clone());
                    *sub = Some(built);
                }
                self.close_finished_menu();
                true
            }
            BootUiState::GameOver(session) => {
                // No input arm: retail's wipe path offers the player nothing.
                // It stores `game_mode = 0x16` + `_DAT_8007BB00 = 1`
                // (`FUN_8003AEB0` `0x8003B5D0` / `0x8003B5E0`) and the title
                // overlay takes the screen. The hold stands in for the
                // menu-overlay stream retail spends that window on; its
                // resolve (the deferred field restore, the battle track
                // stopped) is the session's step, the page's too.
                if self.session.step_party_wipe_hold(session) {
                    self.reopen_title_after_wipe();
                }
                true
            }
        };
        // The title arm cannot reach back into `self`, so the attract's
        // decode + stage happens here, once the match's borrow is dead.
        if let Some(fmv_id) = start_attract {
            self.start_title_attract(fmv_id);
        }
        // The player aborted the attract: drop the decoder and give the score
        // back, the same teardown the redraw loop's drain runs when the movie
        // ends on its own. Without it the picture would keep drawing over a
        // title the session has already returned to.
        if abort_attract {
            self.cutscene = None;
            self.end_movie_audio();
        }
        // An attract that never staged a picture (a cut or undecodable slot)
        // comes back as `Finished` without the redraw drain having run: end
        // it here. A drained one already ended, and a second end asks for
        // nothing.
        if attract_finished {
            self.end_movie_audio();
        }
        boot_ui_active
    }

    /// End the movie in flight on the audio side, however it ended: stop its
    /// XA, reopen the sequencer gate only if this movie closed it, and bring
    /// the title theme back from its first beat after the attract - the
    /// shared [`legaia_engine_system::movie::movie_audio::MovieScore`] decides each.
    pub(super) fn end_movie_audio(&mut self) {
        if let Some(out) = self.session.audio.as_ref() {
            out.stop_xa();
        }
        let end = self.movie_score.on_movie_end();
        if end.reopen_gate
            && let Some(out) = self.session.audio.as_ref()
        {
            out.set_sequencer_paused(false);
        }
        if end.restart_title_theme {
            self.start_title_bgm();
        }
    }

    /// Arm the movie-audio policy for a movie this host is about to play,
    /// and release the score when it says to (the title attract).
    fn begin_movie_audio(&mut self, origin: legaia_engine_system::movie::movie_audio::MovieOrigin) {
        if self.movie_score.on_movie_start(origin)
            && let Some(bgm) = self.session.bgm.as_mut()
        {
            bgm.stop();
        }
    }

    /// Write the live binding table back to `legaia-input.toml` - the file
    /// [`legaia_engine_system::input::Mapping::load_or_default`] reads at
    /// startup and `legaia-engine config set --binding` edits from the
    /// command line. The pause menu's Key Config screen is a third editor of
    /// the same file, not a second store.
    pub(super) fn persist_bindings(&self) {
        if self.scripted_run() {
            return;
        }
        let path = std::path::PathBuf::from(INPUT_CONFIG_FILE);
        if let Err(e) = self.mapping.save(&path) {
            log::warn!("bindings: save to {} failed: {e:#}", path.display());
        }
    }

    /// Play the title screen's attract movie in-window.
    ///
    /// Retail's `AttractIdle` arm hands the screen to `fmv_id 0`
    /// (`_DAT_8007BA78 = 0` at `0x801DDCE8`, master mode `0x1A` at
    /// `0x801DDCF0`); this decodes that movie through the same kernel the
    /// field-VM cutscene path uses and stages it as the in-window video.
    /// Retail releases the title theme as the attract starts and `CARD INIT`
    /// streams it again on the way back, so the theme is stopped here and
    /// restarted from its first beat when the movie ends
    /// ([`legaia_engine_system::movie::movie_audio`]).
    ///
    /// A slot that will not decode leaves `self.cutscene` empty, which the
    /// next `tick_boot_ui` reads as "the movie drained" and returns the
    /// session to the menu - the same place a played-out movie lands.
    // REF: FUN_801DD35C
    fn start_title_attract(&mut self, fmv_id: i16) {
        self.begin_movie_audio(legaia_engine_system::movie::movie_audio::MovieOrigin::Attract);
        let Some(rel) = legaia_engine_system::movie::cutscene::fmv_index_to_str_filename(fmv_id)
        else {
            log::info!("title attract: fmv_id={fmv_id} (cut/unmapped slot); skipping");
            return;
        };
        match self.decode_fmv(fmv_id, rel) {
            Some(decoded) => self.stage_windowed_cutscene(decoded),
            None => log::info!("title attract: fmv_id={fmv_id} did not decode; staying on title"),
        }
    }

    /// Drop the pause menu once its session is over: the player backed out,
    /// or a sub-screen asked to close the menu entirely (`resume(true)`).
    /// Restores the suspended scene mode, or the title a menu was opened
    /// from.
    fn close_finished_menu(&mut self) {
        let menu = self.session.field_menu.as_ref();
        if menu.and_then(|m| m.outcome()).is_none() {
            return;
        }
        self.session.close_field_menu();
        self.boot_ui = BootUiState::Inactive;
        if std::mem::take(&mut self.menu_from_title) {
            self.reopen_title();
        }
    }

    /// Open the pause menu straight onto one row's sub-screen, for the
    /// title's Options row: the native twin of the browser play page's
    /// `play_menu_open_row`. The row is reached through the shared picker's
    /// own confirm routing (cursor steps + Cross), so a row its gate blocks
    /// stays blocked. `false` when the open or the row is refused, with the
    /// menu closed again.
    pub(super) fn open_menu_row_from_title(
        &mut self,
        row: legaia_engine_menus::field_menu::FieldMenuRow,
    ) -> bool {
        use legaia_engine_menu_runtime::field_menu_dispatch::FieldMenuSubsession;
        use legaia_engine_menus::field_menu::{FieldMenuInput, FieldMenuPhase};
        self.session.open_field_menu();
        let Some(menu) = self.session.field_menu.as_mut() else {
            return false;
        };
        if !menu.row_is_available(row) {
            self.session.close_field_menu();
            return false;
        }
        for _ in 0..row.index() {
            let _ = menu.tick(FieldMenuInput {
                down: true,
                ..FieldMenuInput::default()
            });
        }
        let _ = menu.tick(FieldMenuInput {
            cross: true,
            ..FieldMenuInput::default()
        });
        if menu.phase() != (FieldMenuPhase::Suspended { row }) {
            self.session.close_field_menu();
            return false;
        }
        self.refresh_cards();
        let rack = card_port_rack(self.card_ports());
        self.save_flow.reset();
        let world = &self.session.host.world;
        let chain_library = world.chain_library();
        let mut built = FieldMenuSubsession::build(
            row,
            world,
            &self.options_state,
            &rack,
            &chain_library,
            &world.tables.spell_catalog,
            &world.tables.equipment_table,
        );
        built.arm_key_rebind(self.mapping.clone());
        self.boot_ui = BootUiState::FieldMenu { sub: Some(built) };
        self.menu_from_title = true;
        true
    }

    /// Build text draws for the active boot UI (when applicable).
    pub(super) fn boot_ui_draws(&self, surface_w: u32, surface_h: u32) -> Vec<TextDraw> {
        match &self.boot_ui {
            BootUiState::Inactive => Vec::new(),
            // The New Game rules screen and the Boss Rush intermission /
            // result: their panels ride the shared screen layers, their
            // labels the shared composition the page draws too.
            BootUiState::RunRules | BootUiState::BossRush => {
                // The hint names this host's keys, or the controller's
                // buttons while one was pressed last (the page's rule too).
                let keys = legaia_engine_screens::run_rules::PromptKeys {
                    keyboard: self.last_pad.is_none(),
                    ..legaia_engine_screens::run_rules::PromptKeys::from_labels(|b| {
                        match self.last_pad {
                            None => self.mapping.key_label_for_button(b).map(str::to_string),
                            Some(_) => self.mapping.prompt_label(b, self.last_pad),
                        }
                    })
                };
                let mut texts = legaia_engine_screens::run_rules::run_rules_stage_texts(
                    &self.session.host.world,
                    &self.font,
                    &keys,
                );
                let (origin, scale) = self.save_select_stage(surface_w, surface_h);
                legaia_engine_ui::scale_stage_text_draws(&mut texts, origin, scale);
                texts
            }
            BootUiState::FrontEnd(fe) => {
                // The publisher logos are drawn via the sprite overlay
                // (see `publisher_logo_sprite_draw`); no font text.
                let Some(s) = fe.title_session() else {
                    return Vec::new();
                };
                use legaia_engine_title::title::TitlePhase;
                // Which screen the front end draws is retail's own selector
                // word `state[+0x204]`, not this host's enum: both hosts ask
                // `title_text_phase` about `TitleSession::retail_submode`, so
                // one table decides it (see `ui::title_draw_list`). The
                // session's phase is still what supplies the *cursor row* and
                // the blink, which the sub-mode word does not carry.
                let (menu_open, cursor) = match s.phase() {
                    TitlePhase::MainMenu { cursor } => (true, cursor),
                    // The attract movie owns the screen; the window
                    // renders its frames, not the title's text.
                    TitlePhase::Attract { .. } => return Vec::new(),
                    TitlePhase::Done(_) => return Vec::new(),
                    TitlePhase::FadeIn { .. } => return Vec::new(),
                    TitlePhase::PressStart { .. } => (false, 0),
                };
                let phase_id = legaia_engine_title::title_overlay::title_text_phase(
                    s.retail_submode(),
                    menu_open,
                );
                // When the title-screen atlas is uploaded, the
                // main-menu rows render through the sprite path,
                // sampling NEW GAME / CONTINUE sub-rects from the
                // title TIM directly (retail-faithful). Suppress
                // the dialog-font fallback for phase 2 so the rows
                // aren't double-drawn. Earlier phases (fade /
                // press-start) still use the dialog font for their
                // prompt text.
                if phase_id == 2 && self.title_screen.is_some() {
                    return Vec::new();
                }
                let blink_on = match s.phase() {
                    TitlePhase::PressStart { blink_phase } => blink_phase < s.blink_period / 2,
                    _ => true,
                };
                // When the PROT 0888 title atlas is loaded, anchor the
                // menu text to the same centred + integer-scaled 256×256
                // stage `title_screen_sprite_draws` uses, so the menu
                // sits between the wordmark band (ends at src y=140)
                // and the press-start / copyright bands (start at src
                // y=178). Without an atlas we keep the legacy
                // (96, 100) pen so the no-disc fallback still renders.
                let atlas_present = self.title_screen.is_some();
                let pen = if atlas_present {
                    let atlas_w: u32 = 256;
                    let atlas_h: u32 = 256;
                    let scale = (surface_w / atlas_w.max(1))
                        .min(surface_h / atlas_h.max(1))
                        .clamp(1, legaia_engine_ui::BOOT_UI_STAGE_MAX_SCALE)
                        as i32;
                    let stage_x0 = (surface_w as i32 - (atlas_w as i32) * scale) / 2;
                    let stage_y0 = (surface_h as i32 - (atlas_h as i32) * scale) / 2;
                    // src-y=148 sits between the wordmark and the
                    // press-start/copyright bands; src-x=104 centres
                    // a ~6-glyph menu row inside the 256-wide stage.
                    (stage_x0 + 104 * scale, stage_y0 + 148 * scale)
                } else {
                    (96, 100)
                };
                legaia_engine_ui::title_draws_for(
                    &self.font,
                    phase_id,
                    cursor,
                    s.continue_enabled,
                    blink_on,
                    atlas_present,
                    pen,
                )
            }
            BootUiState::Continue(c) => {
                // The whole screen's text half - the mode's title word and
                // pill rows, the phase overlays (NowChecking dialog, slot-info
                // text / captions, confirm messagebox) - through the one
                // composition the pause menu's Load / Save rows share.
                self.save_select_overlay(c.flow(), c.session(), surface_w, surface_h, false)
                    .texts
            }
            BootUiState::FieldMenu { sub } => {
                use legaia_engine_menu_runtime::field_menu_dispatch::FieldMenuSubsession;
                // The kind-0x0D pair replaces the root list rather than
                // overlaying it: both sub-screens hand the widget VM a
                // script that opens with `05 00` (close every window) and
                // then opens their own one, so the command rows are not on
                // screen while either is up.
                let context_screen = self.context_locked_screen_draws(surface_w, surface_h);
                let mut modal = None;
                let mut texts_of = |d: legaia_engine_ui::pause_menu::PauseMenuDraws| {
                    modal = d.modal.map(|m| (m.window, m.texts));
                    d.texts
                };
                let draws = if !context_screen.is_empty() {
                    context_screen.texts
                } else if let Some(FieldMenuSubsession::Save(s)) = sub {
                    // The Save sub-session renders through the save-select
                    // stage it shares with the boot Continue -> Load screen,
                    // which pre-scales to surface coords.
                    self.field_save_sub_draws(s, surface_w, surface_h)
                } else if let Some(active_sub) = sub {
                    texts_of(self.field_menu_sub_draws(active_sub, surface_w, surface_h))
                } else {
                    // Command rows fill the id-50 list window,
                    // money/play-time the id-49 corner box, and the party
                    // overview the id-51 right panel (the pinned top-level
                    // window set).
                    self.field_menu_root_draws(surface_w, surface_h).texts
                };
                // The screen a press leaves stays up on the press frame and
                // slides its windows out under the new one.
                let mut draws = self.carry_pause_draws(draws, modal, true, surface_w, surface_h);
                self.add_menu_notice_texts(surface_w, surface_h, &mut draws);
                // Unclipped: the overlay clips it to the stage
                // (`clip_pause_menu_to_stage`) once the UI layout has
                // measured the windows whole.
                draws
            }
            // The wipe hand-off draws nothing: retail's next frame after the
            // `game_mode = 0x16` store is the title overlay fading in, and
            // the browser host is silent here for the same reason. The panel
            // that used to be built here was an engine invention.
            BootUiState::GameOver(_) => Vec::new(),
        }
    }

    /// Drain world field events: a late BGM route, then the shared drain
    /// (`World::drain_spawned_mesh_slots`, the page's step too) queueing
    /// each script-spawned actor with a TMD reference in
    /// [`Self::pending_dynamic_mesh_slots`] for the next render pass's
    /// mesh upload.
    pub(super) fn drain_and_route_field_events(&mut self) {
        // Route any BGM event the frame's own steps raised after the session
        // tick's routing pass - a dance song ending on its own
        // (`World::exit_dance` -> `restore_minigame_bgm`), a minigame swap -
        // before the drain below drops every non-spawn event. Without this the
        // hall's track restart was thrown away here and the chart loop played
        // on over the field. The browser page makes the same second pass
        // (`route_bgm` ahead of its own `drain_and_route_field_events`).
        if let Some(bgm) = self.session.bgm.as_mut()
            && let Err(e) = self.session.host.route_bgm_events(bgm)
        {
            log::error!("late BGM route: {e:#}");
        }
        // `ActorSpawned` is the only variant the shared drain answers, and
        // there is deliberately no `CameraConfigure` arm: the session tick's
        // `Camera::route_camera_events` has already consumed every one off
        // the world queue and does not restore it; the shot lives in the
        // camera globals (`frame_step::scripted_view`).
        self.session
            .host
            .world
            .drain_spawned_mesh_slots(&mut self.pending_dynamic_mesh_slots);
    }

    /// Start windowed cutscene playback when the world has flipped into
    /// [`SceneMode::Cutscene`] (a field-VM FMV-trigger op fired). Resolves the
    /// active FMV's `MV*.STR` and decodes it: from the disc image (raw 2352-
    /// byte sectors, so the interleaved XA audio plays in sync) when booting
    /// from a disc, otherwise the video-only Form-1 extract under the extracted
    /// root. A cut/missing slot, an unresolvable path, or a decode that yields
    /// no frames drains the trigger immediately via `finish_cutscene` (no-op),
    /// matching the headless `play` loop. Leaves `self.cutscene = None` when
    /// nothing starts.
    /// Narrow a whole-`MVn.STR`-file sector span to just the segment a given
    /// `fmv_id` plays, using the FMV dispatch table decoded from the cutscene
    /// overlay (PROT 0970). One `MVn.STR` can carry several cutscenes by frame
    /// range (e.g. `MV3.STR` -> fmv 1 / 2 / ...), so without this an `fmv_id`
    /// that seeks into the file would play from the wrong frame. Returns
    /// `(start_lba, sector_count)`; falls back to the whole file
    /// (`(file_lba, file_sectors)`) when the table / entry is unavailable.
    pub(super) fn fmv_segment_window(
        &self,
        fmv_id: i16,
        file_lba: u32,
        file_sectors: u32,
    ) -> (u32, u32) {
        use legaia_game_tables::fmv_dispatch::{FmvTable, STR_OVERLAY_PROT_INDEX};
        let table = self
            .session
            .host
            .index
            .entry_bytes(STR_OVERLAY_PROT_INDEX)
            .ok()
            .and_then(|b| FmvTable::from_str_overlay(&b[..]));
        crate::cutscene_av::fmv_segment_window(
            table.as_ref().and_then(|t| t.entry(fmv_id)),
            file_lba,
            file_sectors,
        )
    }

    /// Open one `fmv_id`'s `MV*.STR` as frames + timing + audio, from the
    /// disc image when one booted this session (raw 2352-byte sectors, so the
    /// interleaved XA plays in sync) and otherwise from the video-only Form-1
    /// extract. `None` when the slot is cut, the path does not resolve, or the
    /// decode yields no frames.
    ///
    /// Shared by the in-flow field-VM cutscene
    /// ([`Self::try_start_windowed_cutscene`]) and the title attract
    /// (the front end's `AttractStart`) so both hosts of the FMV path decode
    /// through one kernel.
    pub(super) fn decode_fmv(
        &self,
        fmv_id: i16,
        rel: &str,
    ) -> Option<(
        crate::cutscene_av::MovieFrames,
        std::time::Duration,
        Option<crate::cutscene_av::CutsceneAudio>,
    )> {
        use crate::cutscene_av::{decode_str_av_from_disc, decode_str_video_only};
        if let Some(disc_path) = self.disc_path.as_ref() {
            match resolve_iso_file(disc_path, Path::new(rel)) {
                Ok((lba, size)) => {
                    let total = size.div_ceil(psx_iso::raw::USER_DATA_SIZE as u32);
                    // Narrow to the fmv_id's frame-range segment (multi-cutscene
                    // files like MV3.STR carry several fmv_ids by frame range).
                    let (lba, count) = self.fmv_segment_window(fmv_id, lba, total);
                    match decode_str_av_from_disc(disc_path, lba, count) {
                        Ok(av) if !av.frames.is_empty() => {
                            log::info!(
                                "cutscene: playing fmv_id={fmv_id} {rel} from disc \
                                 ({} frames, {:.2} fps, audio: {})",
                                av.frames.len(),
                                av.timing.fps,
                                if av.audio.is_some() { "yes" } else { "no" }
                            );
                            Some((av.frames, av.timing.frame_period(), av.audio))
                        }
                        Ok(_) => {
                            log::warn!("cutscene: fmv_id={fmv_id} {rel} decoded no frames");
                            None
                        }
                        Err(e) => {
                            log::warn!(
                                "cutscene: fmv_id={fmv_id} {rel} disc decode failed ({e:#})"
                            );
                            None
                        }
                    }
                }
                Err(e) => {
                    log::warn!("cutscene: fmv_id={fmv_id} {rel} not on disc ({e:#})");
                    None
                }
            }
        } else if let Some(root) = self.extracted_root.as_ref() {
            let path = root.join(rel);
            match decode_str_video_only(&path) {
                Ok((frames, timing)) if !frames.is_empty() => {
                    log::info!(
                        "cutscene: playing fmv_id={fmv_id} {rel} ({} frames, {:.2} fps, no audio)",
                        frames.len(),
                        timing.fps
                    );
                    Some((frames, timing.frame_period(), None))
                }
                Ok(_) => {
                    log::warn!("cutscene: fmv_id={fmv_id} {rel} decoded no frames; skipping");
                    None
                }
                Err(e) => {
                    log::warn!(
                        "cutscene: fmv_id={fmv_id} {} decode failed ({e:#}); skipping",
                        path.display()
                    );
                    None
                }
            }
        } else {
            log::info!("cutscene: fmv_id={fmv_id} (no disc / extracted root); skipping");
            None
        }
    }

    /// Stage decoded frames as the in-window movie.
    pub(in crate::window) fn stage_windowed_cutscene(
        &mut self,
        decoded: (
            crate::cutscene_av::MovieFrames,
            std::time::Duration,
            Option<crate::cutscene_av::CutsceneAudio>,
        ),
    ) {
        let (frames, frame_period, audio) = decoded;
        self.cutscene = Some(WindowedCutscene {
            frames,
            idx: 0,
            uploaded: None,
            frame_period,
            clock: None,
            pending_audio: audio,
            has_audio: false,
            movie_clock: legaia_engine_system::movie::cutscene::MovieClock::new(),
            skipped: false,
        });
    }

    pub(super) fn try_start_windowed_cutscene(&mut self) {
        let Some(fmv_id) = self.session.host.world.active_fmv() else {
            return;
        };
        self.begin_movie_audio(legaia_engine_system::movie::movie_audio::MovieOrigin::Cutscene);
        let Some(rel) = self.session.host.world.active_fmv_str_filename() else {
            log::info!("cutscene: fmv_id={fmv_id} (cut/unmapped slot); skipping");
            self.session.host.world.finish_cutscene();
            self.end_movie_audio();
            return;
        };
        match self.decode_fmv(fmv_id, rel) {
            Some(decoded) => self.stage_windowed_cutscene(decoded),
            None => {
                // Drain the trigger so the field resumes next frame.
                self.session.host.world.finish_cutscene();
                self.end_movie_audio();
            }
        }
    }

    /// Render the active cutscene's current frame, paced to the stream's
    /// detected frame rate. The visible frame is `elapsed / frame_period`, so
    /// playback runs at the movie's real ~15 fps regardless of the display
    /// refresh rate (frames are held, or dropped if the host falls behind).
    /// `idx` tracks the due frame so the drain check at the top of the redraw
    /// handler resumes the field once the full duration has elapsed.
    pub(super) fn render_windowed_cutscene(&mut self) {
        // Clone the audio handle before borrowing the renderer / cutscene so
        // staging the track and reading its cursor don't alias `self`.
        let audio_out = self.session.audio.clone();
        let Some(renderer) = self.win.renderer.as_ref() else {
            return;
        };
        if let Some(c) = self.cutscene.as_mut() {
            // Stage the interleaved audio on the first render so the audio
            // cursor (the A/V-sync master clock) starts with the picture, and
            // duck the score under it - only if it is sounding, so a track
            // the script paused stays the script's (`movie_audio`).
            if let (Some(out), Some(track)) = (audio_out.as_ref(), c.pending_audio.take()) {
                if self.movie_score.on_movie_audio(out.sequencer_paused()) {
                    out.set_sequencer_paused(true);
                }
                out.play_xa(track.pcm, track.sample_rate, track.channels, false, 0x4000);
                c.has_audio = true;
            }
            let now = std::time::Instant::now();
            let start = *c.clock.get_or_insert(now);
            let elapsed = now.duration_since(start).as_secs_f64();
            // A/V sync: drive the visible frame off the audio cursor while a
            // track is playing, else off wall-clock. `idx` reaching the frame
            // count signals end-of-playback to the drain check.
            let audio_secs = if c.has_audio {
                audio_out.as_ref().and_then(|o| o.xa_cursor_secs())
            } else {
                None
            };
            let due = c
                .movie_clock
                .due_frame(audio_secs, elapsed, c.frame_period.as_secs_f64());
            c.idx = due;
            let show = due.min(c.frames.len().saturating_sub(1));
            // A frame is up for several redraws: decoded and uploaded once.
            if !(c.uploaded.is_some() && c.frames.is_shown(show))
                && let Some(f) = c.frames.picture(show)
            {
                match renderer.upload_texture(&f.rgba, f.width, f.height) {
                    Ok(tex) => c.uploaded = Some(tex),
                    Err(e) => log::warn!("cutscene upload: {e}"),
                }
            }
            // The bars beside and above the picture are black, as a movie's
            // are, not the viewers' backdrop.
            renderer.set_black_backdrop(true);
            let _ = renderer.render(match c.uploaded.as_ref() {
                Some(tex) => RenderTarget::Texture(tex),
                None => RenderTarget::Clear,
            });
            renderer.set_black_backdrop(false);
        }
    }
}

impl BootUiState {
    pub(super) fn is_active(&self) -> bool {
        !matches!(self, BootUiState::Inactive)
    }

    /// The publisher-logo session, while the front end plays the logos.
    pub(super) fn logos_session(
        &self,
    ) -> Option<&legaia_engine_title::publisher_logos::PublisherLogosSession> {
        match self {
            BootUiState::FrontEnd(fe) => fe.logos_session(),
            _ => None,
        }
    }

    /// The title session, while the front end shows the title card.
    pub(super) fn title_session(&self) -> Option<&legaia_engine_title::title::TitleSession> {
        match self {
            BootUiState::FrontEnd(fe) => fe.title_session(),
            _ => None,
        }
    }
}
