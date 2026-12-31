//! The most frames a second the window draws.
//!
//! The display sets the rate where presenting waits for it. It does not
//! always: a driver told to ignore vertical sync, and some systems for a
//! window that is minimised, return at once, and the loop would then draw as
//! many frames as the graphics card can. [`FramePace`] holds it to the
//! display's rate there and adds no wait where the display already does.
//!
//! The *Frame rate limit* row holds it lower. The wait comes after a frame is
//! presented and before the next one reads the controllers, so it adds nothing
//! between a press and the picture that answers it.
//!
//! A minimised window draws nothing and a game paused while another window has
//! the keyboard draws [`PAUSED_HZ`] frames a second; the first goes on ticking.

use super::*;
use std::time::{Duration, Instant};

/// Frames drawn sooner than the rate allows before the next one waits: a
/// frame late for its refresh is followed by some that come early.
const SLACK: u32 = 8;
/// A display of no known rate, and the least a reported one is believed.
const UNKNOWN_HZ: f32 = 240.0;
const LEAST_HZ: f32 = 60.0;
/// A picture that stands still.
const PAUSED_HZ: f32 = 30.0;
/// Frames between two questions to the window system.
const ASK_EVERY: u32 = 30;

/// The rate a display of `hz` is held to: a little over its own, which
/// Windows reports as a whole number (59 for 59.94).
fn limit_hz(hz: Option<f32>) -> f32 {
    match hz {
        Some(hz) if hz.is_finite() && hz > 0.0 => {
            let hz = hz.max(LEAST_HZ);
            (hz + 1.0).max(hz * 1.02)
        }
        _ => UNKNOWN_HZ,
    }
}

/// The rate frames are held to on a display of `display` under the player's
/// `limit`, and how many may come early after a late one. A limit the display
/// does not reach is the display's: holding a 59.94 Hz display to 60 as well
/// would make the two waits beat against each other.
fn held_hz(display: Option<f32>, limit: Option<f32>) -> (f32, u32) {
    match limit {
        Some(limit) if limit < display.unwrap_or(UNKNOWN_HZ).max(LEAST_HZ) * 0.98 => (limit, 1),
        _ => (limit_hz(display), SLACK),
    }
}

#[derive(Default)]
pub(in crate::window) struct FramePace {
    /// When the last frame was due at the rate.
    due: Option<Instant>,
    ask: u32,
    display_hz: Option<f32>,
    minimized: bool,
}

impl FramePace {
    /// How long a frame finished at `now` waits before the next, at `hz`
    /// with up to `slack` of them early.
    fn wait(&mut self, now: Instant, (hz, slack): (f32, u32)) -> Duration {
        let gap = Duration::from_secs_f32(1.0 / hz);
        let earliest = now.checked_sub(gap * slack).unwrap_or(now);
        let due = self.due.map_or(earliest, |d| d.max(earliest)) + gap;
        self.due = Some(due);
        due.saturating_duration_since(now)
    }
}

impl PlayWindowApp {
    /// The *Frame rate limit* row's rate, or the launch flag's over it.
    fn frame_limit(&self) -> Option<f32> {
        (self.window_launch.frame_limit)
            .unwrap_or(self.options_state.frame_limit)
            .hz()
    }

    /// The rate of the display the window is on, where the system names one.
    pub(in crate::window) fn display_hz(&self) -> Option<f32> {
        self.frame_pace.display_hz
    }

    /// The frames a second the window draws when it keeps up; `None` on a
    /// display of no known rate.
    pub(in crate::window) fn frame_hz(&self) -> Option<f32> {
        let display = self.display_hz()?.max(LEAST_HZ);
        Some(self.frame_limit().map_or(display, |l| l.min(display)))
    }

    pub(in crate::window) fn window_minimized(&self) -> bool {
        self.frame_pace.minimized
    }

    /// After a redraw: wait where the display did not.
    pub(in crate::window) fn pace_frame(&mut self) {
        // A capture and a benchmark run as fast as they can.
        if self.scripted_run() || legaia_engine_render::profile::no_vsync() {
            return;
        }
        let ask = self.frame_pace.ask == 0;
        self.frame_pace.ask = if ask {
            ASK_EVERY
        } else {
            self.frame_pace.ask - 1
        };
        if ask {
            self.frame_pace.display_hz = self.win.refresh_hz();
        }
        let limit = self.frame_limit();
        // A phone's system paces its windows and takes a hidden one away.
        let phone = crate::platform::get().is_some();
        if phone && limit.is_none() {
            return;
        }
        // A window coming back shows its next frame at once.
        if !phone && (ask || self.frame_pace.minimized) {
            let minimized = (self.win.window.as_ref())
                .and_then(|w| w.is_minimized())
                .unwrap_or(false);
            self.frame_pace.minimized = minimized;
            if let Some(r) = self.win.renderer.as_ref() {
                r.set_hidden(minimized);
            }
        }
        let rate = if self.focus_paused {
            (PAUSED_HZ, SLACK)
        } else if self.frame_pace.minimized {
            (LEAST_HZ, SLACK)
        } else {
            held_hz(self.frame_pace.display_hz, limit)
        };
        let wait = self.frame_pace.wait(Instant::now(), rate);
        if !wait.is_zero() {
            std::thread::sleep(wait);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The time `frames` take when each needs `ms` of its own.
    fn run(rate: (f32, u32), frames: u32, ms: impl Fn(u32) -> f32) -> (f32, f32) {
        let (mut pace, start) = (FramePace::default(), Instant::now());
        let (mut now, mut waited) = (start, Duration::ZERO);
        for i in 0..frames {
            now += Duration::from_secs_f32(ms(i) / 1e3);
            let w = pace.wait(now, rate);
            now += w;
            waited += w;
        }
        ((now - start).as_secs_f32(), waited.as_secs_f32())
    }

    #[test]
    fn a_loop_nothing_holds_runs_at_the_rate() {
        let (took, _) = run(held_hz(Some(60.0), None), 600, |_| 0.5);
        assert!((9.6..10.0).contains(&took), "{took}");
    }

    #[test]
    fn a_display_that_holds_the_loop_is_never_waited_for_twice() {
        for hz in [59.94, 60.0, 74.97, 143.98, 164.83, 240.0, 359.8] {
            // The whole number below it, as Windows tells it.
            let limit = held_hz(Some(f32::floor(hz)), None);
            // Every tenth frame late by most of a refresh, the next early by it.
            let (_, waited) = run(limit, 2000, |i| match i % 10 {
                3 => 1800.0 / hz,
                4 => 200.0 / hz,
                _ => 1000.0 / hz,
            });
            assert_eq!(waited, 0.0, "{hz}");
        }
    }

    #[test]
    fn a_limit_holds_below_the_displays_rate_and_never_beside_it() {
        assert_eq!(held_hz(Some(144.0), Some(60.0)), (60.0, 1));
        assert_eq!(held_hz(Some(144.0), Some(120.0)), (120.0, 1));
        assert_eq!(held_hz(None, Some(120.0)), (120.0, 1));
        for (display, limit) in [(59.94, 60.0), (59.0, 60.0), (60.0, 120.0), (119.88, 120.0)] {
            let own = held_hz(Some(display), None);
            assert_eq!(held_hz(Some(display), Some(limit)), own, "{display}");
        }
        let (took, _) = run(held_hz(Some(144.0), Some(60.0)), 600, |_| 2.0);
        assert!((9.9..10.1).contains(&took), "{took}");
        // A late frame is not made up for by a burst.
        let (took, _) = run((60.0, 1), 600, |i| if i == 300 { 500.0 } else { 2.0 });
        assert!((10.4..10.6).contains(&took), "{took}");
    }

    #[test]
    fn a_rate_that_cannot_be_right_is_not_believed() {
        assert_eq!(limit_hz(None), UNKNOWN_HZ);
        assert_eq!(limit_hz(Some(0.0)), UNKNOWN_HZ);
        assert!(limit_hz(Some(1.0)) > LEAST_HZ);
    }
}
