//! The play page's frame-step exports: the shared wall-clock to sim-tick rule
//! ([`legaia_engine_field::frame_step::SimStepper`]) the native window's redraw
//! drains through too.
//!
//! The page's animation loop fires at the display refresh. It used to keep
//! its own accumulator in JavaScript with its own clamp, beside a native
//! accumulator that clamped differently (a backlog past four ticks carried
//! into the next frame natively and was dropped on the page). One kernel now
//! answers "how many ticks does this frame run" for both.

use crate::runtime::LegaiaRuntime;
use legaia_engine_audio::AudioSink as _;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl LegaiaRuntime {
    /// How many sim ticks this display frame runs, given the wall time since
    /// the previous call in **milliseconds**. At most
    /// [`legaia_engine_field::frame_step::MAX_BACKLOG_TICKS`]; a longer gap is
    /// dropped, not carried.
    pub fn play_drain_sim_steps(&mut self, elapsed_ms: f64) -> u32 {
        let ticks = self.sim_stepper.drain(elapsed_ms / 1000.0);
        // The score keeps step with the game (`engine-audio`'s
        // `score_clock`). The mix runs on this thread and so stops with it.
        if let Some(out) = self.page_output() {
            out.follow_game(ticks, false);
        }
        ticks
    }

    /// Drop the undrained backlog - the page is paused or single-stepping,
    /// and the gap must not come back as catch-up ticks.
    pub fn play_resync_sim_clock(&mut self) {
        self.sim_stepper.resync();
        if let Some(out) = self.page_output() {
            out.let_go_of_game();
        }
    }

    /// Whether the loaded disc is a PAL one (French, German, Italian or
    /// Spanish): the page lists its *PAL speed* box only then.
    pub fn play_pal_disc(&self) -> bool {
        self.disc_version.is_some_and(|v| v.is_pal())
    }

    /// The *PAL speed (50 Hz)* option (`OptionsState::pal_clock`, persisted
    /// like the native config).
    pub fn pal_clock(&self) -> bool {
        self.options_state.pal_clock
    }

    /// Turn the PAL speed option on or off: on a PAL disc the sim and the
    /// music move to the 50 Hz clock (the native window's `F12` row and
    /// `--pal-50hz`, through the same stepper and sequencer rate).
    pub fn set_pal_clock(&mut self, on: bool) {
        if self.options_state.pal_clock != on {
            self.options_state.pal_clock = on;
            self.persist_and_apply_options();
        }
    }
}

impl LegaiaRuntime {
    /// The output the page's director plays through.
    fn page_output(&self) -> Option<&crate::play_sfx::PageSink> {
        #[cfg(target_arch = "wasm32")]
        {
            self.audio_out.as_deref()
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let s = self.scene_host.session()?;
            s.bgm.as_ref().map(|d| d.audio().as_ref())
        }
    }

    /// Put the sim and the music on the clock the PAL speed option asks
    /// for: 50 Hz on a PAL disc with it on, 60 Hz otherwise. The stepper is
    /// re-rated only on a change; a playing score moves over at its next
    /// flush (`sequencer::set_vsync_hz`).
    pub(crate) fn apply_pal_clock(&mut self) {
        use legaia_engine_field::frame_step::VsyncRate;
        let rate = if self.options_state.pal_clock && self.play_pal_disc() {
            VsyncRate::Pal
        } else {
            VsyncRate::Ntsc
        };
        if self.sim_stepper.tick_secs() != rate.tick_secs() {
            self.sim_stepper.set_rate(rate);
        }
        legaia_engine_audio::sequencer::set_vsync_hz(rate.hz());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The export is the kernel: milliseconds in, the same tick counts the
    /// native window's `SimStepper::drain(secs)` returns.
    #[test]
    fn the_export_drains_through_the_shared_stepper() {
        let mut rt = LegaiaRuntime::new();
        let mut native = legaia_engine_field::frame_step::SimStepper::new();
        for ms in [8.0, 8.0, 16.7, 33.4, 250.0, 16.7, 6.9] {
            assert_eq!(rt.play_drain_sim_steps(ms), native.drain(ms / 1000.0));
        }
        rt.play_resync_sim_clock();
        assert_eq!(rt.play_drain_sim_steps(10.0), 0);
    }

    /// The PAL speed option moves the page's clock only on a PAL disc: with
    /// no disc it is stored and the stepper stays at 60 Hz. (A PAL disc's
    /// 50 Hz is not asserted here: the sequencer rate is process-wide, and
    /// this binary's audio tests read it.)
    #[test]
    fn the_pal_speed_option_needs_a_pal_disc() {
        let mut rt = LegaiaRuntime::new();
        rt.set_pal_clock(true);
        assert!(rt.pal_clock() && !rt.play_pal_disc());
        assert_eq!(
            rt.sim_stepper.tick_secs(),
            legaia_engine_field::frame_step::TICK_SECS
        );
        rt.set_pal_clock(false);
        assert_eq!(
            rt.sim_stepper.tick_secs(),
            legaia_engine_field::frame_step::TICK_SECS
        );
    }
}
