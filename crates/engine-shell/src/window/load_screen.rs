//! The loading window over a long load in the play window: what the load is,
//! when it runs, and the frames drawn meanwhile.
//!
//! The pacing and the picture are `legaia_engine_screens::load_window`'s,
//! which the browser page shows too; the music under it is the session's
//! (`BootSession::begin_carried_load`). This file holds the window's half: a
//! confirm hands its work to [`PlayWindowApp::begin_load`] instead of running
//! it inside the tick, the window is drawn, and only then does the work run,
//! so the player sees it for the whole wait.
//!
//! None of it exists on a retail-faithful session, one that keeps retail's
//! loading pauses, a scripted run (a capture, a parity child), a recording or
//! a netplay seat ([`PlayWindowApp::load_window_allowed`]): those run the work
//! in the tick that asked for it, as retail's timing has it.

use super::*;
use legaia_engine_scene_host::scene_host::BgmDirector;
use legaia_engine_screens::load_window::{LoadWindow, SHOW_FROM_MS, load_window_draws};
use legaia_engine_session::screen_gate::GateRule;

/// Frames the window is drawn before the work starts: the one being drawn
/// and one more, so the picture has left the swap chain when the load takes
/// the thread.
const PAINT_FRAMES: u32 = 2;

/// What a confirm asked to be loaded.
pub(super) enum LoadWork {
    /// A New Game from the title, with the rules screen's choices when it
    /// was up.
    NewGame(
        Option<(
            legaia_engine_run_rules::rules::RunRules,
            Option<Box<legaia_save::SaveFile>>,
        )>,
    ),
    /// A save the title's Continue screen read.
    Continue(Box<legaia_engine_session::title_continue::ContinueLoad>),
}

/// The loading window's state in the play window.
#[derive(Default)]
pub(super) struct LoadScreen {
    pub(super) window: LoadWindow,
    /// The work waiting for the window to be on screen.
    work: Option<LoadWork>,
    /// Frames drawn since the load began.
    painted: u32,
    /// How long the last load's work took, in milliseconds: what the next is
    /// expected to.
    last_ms: Option<f64>,
    /// The scene has been drawn once, so its first draw's work is behind.
    scene_drawn: bool,
    /// Frames have stood still for [`SLOW_DRIVER`] in all beside the driver's
    /// compiling: this start keeps that work behind the loading window
    /// ([`PlayWindowApp::note_slow_frame`]).
    pub(super) slow_driver: bool,
    /// What the frames over [`SLOW_FRAME`] add up to so far.
    stood_still: std::time::Duration,
}

/// A frame that held the window this long is one the player notices.
const SLOW_FRAME: std::time::Duration = std::time::Duration::from_millis(100);

/// What such frames add up to on a driver that is taken as slow. One hitch of
/// a busy machine is not that: waiting for every pipeline costs seconds.
const SLOW_DRIVER: std::time::Duration = std::time::Duration::from_millis(500);

impl PlayWindowApp {
    /// Whether this session may show the loading window ([module docs](self)).
    fn load_window_allowed(&self) -> bool {
        self.win.renderer.is_some()
            && !self.scripted_run()
            && !self.retail_session()
            && self.session.host.world.toggles.skip_load_holds
            && self.record_log.is_none()
            && self.netplay.is_none()
    }

    /// Milliseconds on the window's clock.
    fn load_now(&self) -> f64 {
        self.started_at.elapsed().as_secs_f64() * 1e3
    }

    /// Whether a card load would open the window now: the renderer still has
    /// pipelines to build, or the last load ran long. The Continue screen
    /// asks ahead of its landing, to keep the theme up for it.
    pub(super) fn card_load_shows_window(&self) -> bool {
        self.load_window_allowed()
            && (!self.pipelines_ready
                || self.load.last_ms.is_some_and(|ms| ms >= SHOW_FROM_MS)
                || (self.load.slow_driver && !self.load.scene_drawn))
    }

    /// A redraw begun at `began` is over: the long ones, while pipelines are
    /// still building beside them, tell a driver that holds frames up.
    pub(super) fn note_slow_frame(&mut self, began: std::time::Instant) {
        let took = began.elapsed();
        if self.load.slow_driver
            || self.pipelines_ready
            || self.loading_shown
            || self.load.window.visible()
            || took < SLOW_FRAME
        {
            return;
        }
        self.load.stood_still += took;
        if self.load.stood_still < SLOW_DRIVER {
            return;
        }
        log::info!(
            "graphics: frames stood still for {} ms; preparing goes on behind the loading window",
            self.load.stood_still.as_millis()
        );
        self.load.slow_driver = true;
    }

    /// Draw the entered scene once where nobody sees it, under the loading
    /// window: a driver that compiles at a pipeline's first draw held the
    /// game's first frame for seconds, on black.
    fn draw_scene_unseen(&mut self) {
        self.load.scene_drawn = true;
        if self.uploaded_vram.is_none() || self.font_atlas.is_none() {
            return;
        }
        if let Some(r) = self.win.renderer.as_ref() {
            r.set_unseen(true);
        }
        self.draw_frame_unticked();
        if let Some(r) = self.win.renderer.as_ref() {
            r.set_unseen(false);
        }
        legaia_engine_render::profile::startup("scene drawn unseen");
    }

    /// Run `work`, behind the loading window when this load gets one. A New
    /// Game always does: the title's launch is a second and a half of black
    /// that the window takes the place of.
    pub(super) fn begin_load(&mut self, work: LoadWork) {
        let show = match &work {
            LoadWork::NewGame(_) => self.load_window_allowed(),
            LoadWork::Continue(_) => self.card_load_shows_window(),
        };
        self.boot_ui = BootUiState::Inactive;
        if !show {
            self.run_load_work(work);
            self.close_gate(GateRule::Scene);
            return;
        }
        let place = match &work {
            LoadWork::NewGame(_) => String::new(),
            LoadWork::Continue(load) => load.location.clone(),
        };
        self.session.begin_carried_load();
        let now = self.load_now();
        self.load.window.begin(now, &place, None);
        self.load.painted = 0;
        self.load.work = Some(work);
    }

    /// The work itself. `false` when no scene was entered.
    fn run_load_work(&mut self, work: LoadWork) -> bool {
        let started = std::time::Instant::now();
        let entered = match work {
            LoadWork::NewGame(rules) => self.start_picked_new_game(rules),
            LoadWork::Continue(load) => self.land_continue(*load),
        };
        self.load.last_ms = Some(started.elapsed().as_secs_f64() * 1e3);
        entered
    }

    /// Mirror the retail NEW GAME -> field-launch (master mode 2 -> mode 3):
    /// one call on both hosts - the seeded slate, the title theme handed
    /// over, and the shared opening order (`resume::enter_new_game`:
    /// `opdeene`, else `town01`), or the run the rules screen confirmed. The
    /// page's twin is `play_new_game`. See docs/subsystems/boot.md
    /// "New Game boot chain".
    fn start_picked_new_game(
        &mut self,
        rules: Option<(
            legaia_engine_run_rules::rules::RunRules,
            Option<Box<legaia_save::SaveFile>>,
        )>,
    ) -> bool {
        self.begin_play(None);
        let cold = self.session.host.world.title_is_cold();
        let entered = match rules {
            Some((rules, source)) => {
                log::info!("new game: run rules {:?}", rules.summary());
                self.session
                    .start_run(rules, source.map(|s| *s), &self.field_live_opts)
            }
            None => self.session.start_new_game(&self.field_live_opts),
        };
        let Some(scene) = entered else {
            log::warn!("new game: no opening scene would enter; staying on the pre-booted scene");
            return false;
        };
        // The cutscene -> Rim Elm handoff is armed inside `enter_field_scene`
        // off opdeene's MAN timeline (World::arm_prologue_handoff_from_man).
        log::info!(
            "new game: seeded party_count={}, entered '{scene}'",
            self.session.host.world.party.party_count,
        );
        // The host swapped to the prologue scene: rebuild the render-side
        // scene state so its geometry replaces the boot scene's.
        self.leave_title_vram(cold);
        self.rebuild_scene_render_state();
        true
    }

    /// Land a save the title's Continue read. A Load re-enters the save's
    /// own scene; the pre-booted `--scene` is only the fallback for a file
    /// with no resume point.
    fn land_continue(&mut self, load: legaia_engine_session::title_continue::ContinueLoad) -> bool {
        self.begin_play(Some(&crate::launcher::SaveMark::of(
            &load.save,
            &load.scene,
        )));
        let cold = self.session.host.world.title_is_cold();
        let landing = self
            .session
            .resume_save(load.save, &load.scene, &self.field_live_opts);
        log::info!(
            "continue: port {} block {} landed {} ({:?})",
            load.port + 1,
            load.block,
            landing.kind(),
            landing.scene()
        );
        let entered = landing.entered_scene();
        if entered {
            self.leave_title_vram(cold);
            self.rebuild_scene_render_state();
        }
        self.hand_score_to_landing();
        entered
    }

    /// Hand the score to the scene a save landed in: stop what sounds, then
    /// re-play the world's own op-0x35 track when it is a global-pool id. A
    /// scene whose entry script starts no track (the music was already playing
    /// when the save was written) is silent without it. Under the loading
    /// window both wait for it to leave. The page's
    /// `play_bgm_title_handoff` is the twin.
    pub(super) fn hand_score_to_landing(&mut self) {
        if let Some(bgm) = self.session.bgm.as_mut() {
            bgm.stop();
            // The scene load rests the level the title's fade left at 0.
            bgm.rest_audio_level();
        }
        self.session.restore_field_bgm();
    }

    /// Run the loading window's frame. `true` when it drew the frame, which
    /// is then the whole redraw.
    pub(super) fn service_load_screen(&mut self) -> bool {
        if !self.load.window.visible() {
            return false;
        }
        legaia_engine_render::hold_warmup(false);
        if self.load.window.failed() {
            // The one press it takes: back to the title. No tick reads the
            // controllers or the touch screen under the window.
            self.platform_frame();
            self.poll_gamepad();
            let pressed = self.pad_taps.take_any(self.pad | self.gamepad_held);
            self.drop_loading_input();
            if pressed && self.load.painted > 30 {
                self.load.window.dismiss();
                self.reopen_title();
                self.close_gate(GateRule::Loaded);
                return false;
            }
        } else {
            self.drop_loading_input();
        }
        if self.load.window.holds_game() {
            // The wait is not play time.
            let _ = self.win.advance_tick(100);
            self.score_runs_alone();
            self.session.step_carried_load();
            if self.load.painted >= PAINT_FRAMES
                && let Some(work) = self.load.work.take()
            {
                if !self.run_load_work(work) {
                    self.session.cancel_carried_load();
                    self.load
                        .window
                        .fail("The game data for this scene did not load.");
                    self.load.painted = 0;
                }
                // The work is not a frame's time either.
                let _ = self.win.advance_tick(100);
            }
            if self.load.work.is_none() && self.scene_pipelines_ready() {
                if !self.load.scene_drawn && !self.load.window.failed() {
                    self.draw_scene_unseen();
                }
                self.load.window.loaded();
            }
        } else {
            // On its way out: the game runs its launch frames under it.
            self.run_frame_ticks();
            self.drop_loading_input();
        }
        let now = self.load_now();
        if self.load.window.step(now) {
            self.session.release_carried_load();
        }
        if !self.load.window.visible() {
            self.close_gate(GateRule::Scene);
            return false;
        }
        self.draw_load_window();
        self.load.painted += 1;
        crate::launcher::announce_window_up(self.from_launcher);
        self.win.request_redraw();
        true
    }

    /// Whether every pipeline the scene draws with is built; the count built
    /// so far is the window's progress until then.
    fn scene_pipelines_ready(&mut self) -> bool {
        if self.pipelines_ready {
            return true;
        }
        let Some(r) = self.win.renderer.as_ref() else {
            return true;
        };
        // On a slow driver the battle's too: nothing compiles beside the game.
        let (built, total) = r.pipelines_built_for(if self.load.slow_driver {
            legaia_engine_render::PipelineTier::Battle
        } else {
            legaia_engine_render::PipelineTier::Scene
        });
        if built >= total {
            return true;
        }
        self.load.window.set_progress(built, total);
        false
    }

    /// Draw the window: black, the frame off the system-UI atlas, the text
    /// and the strip off the font atlas.
    pub(super) fn draw_load_window(&self) {
        let (Some(r), Some(atlas)) = (self.win.renderer.as_ref(), self.font_atlas.as_ref()) else {
            return;
        };
        let key = self
            .mapping
            .prompt_label("Cross", self.last_pad)
            .unwrap_or_else(|| "Any button".to_string());
        let Some(picture) = self.load.window.picture(self.load_now(), &key) else {
            return;
        };
        let (w, h) = r.overlay_size();
        let (origin, scale) = self.save_select_stage(w, h);
        let chrome = self
            .save_menu
            .as_ref()
            .and_then(|m| m.atlas.as_ref().map(|a| (a, &m.rects)));
        let draws = load_window_draws(
            &self.font,
            chrome.map(|(_, rects)| rects),
            &picture,
            origin,
            scale,
        );
        let text = TextOverlay {
            atlas,
            draws: &draws.texts,
            blend: &[],
        };
        let frame = chrome.map(|(atlas, _)| TextOverlay {
            atlas,
            draws: &draws.sprites,
            blend: &[],
        });
        let layers: Vec<&TextOverlay<'_>> = frame.iter().chain([&text]).collect();
        r.set_black_backdrop(true);
        if let Err(e) = r.render(legaia_engine_render::RenderTarget::Overlays(&layers)) {
            log::warn!("loading window: {e:#}");
        }
        r.set_black_backdrop(false);
    }
}
