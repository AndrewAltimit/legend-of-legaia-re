//! The mouse pointer leaves the picture while nobody moves it.

use std::time::{Duration, Instant};

/// How long the pointer rests before it hides.
const IDLE: Duration = Duration::from_secs(3);

/// Whether the pointer shows over the game. It starts out shown, hides once
/// it has rested for [`IDLE`], and comes back with the next movement.
#[derive(Debug, Default)]
pub(super) struct IdleCursor {
    hidden: bool,
    moved_at: Option<Instant>,
}

impl IdleCursor {
    /// The mouse moved, clicked or turned its wheel, or the window lost the
    /// focus.
    pub(super) fn wake(&mut self, now: Instant) {
        self.moved_at = Some(now);
    }

    /// One frame at `now`; `wanted`: a screen worked with the mouse is up.
    /// The new visibility on the frame it changes, else `None`.
    pub(super) fn step(&mut self, now: Instant, wanted: bool) -> Option<bool> {
        if wanted {
            self.moved_at = Some(now);
        }
        let at = *self.moved_at.get_or_insert(now);
        let hidden = now.saturating_duration_since(at) >= IDLE;
        (hidden != self.hidden).then(|| {
            self.hidden = hidden;
            !hidden
        })
    }
}

impl super::app_state::PlayWindowApp {
    /// Show or hide the pointer for this frame.
    pub(super) fn step_idle_cursor(&mut self) {
        let wanted = self.hotkey_help
            || self.multiplayer_screen_up()
            || self.orbit_drag_last_x.is_some()
            || self.scripted_run();
        if let Some(show) = self.idle_cursor.step(Instant::now(), wanted)
            && let Some(window) = &self.win.window
        {
            window.set_cursor_visible(show);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resting_pointer_hides_and_a_moved_one_returns() {
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        let mut c = IdleCursor::default();
        assert_eq!(c.step(at(0), false), None);
        assert_eq!(c.step(at(2900), false), None);
        assert_eq!(c.step(at(3000), false), Some(false));
        assert_eq!(c.step(at(3100), false), None, "asked once per change");
        c.wake(at(4000));
        assert_eq!(c.step(at(4001), false), Some(true));
        assert_eq!(c.step(at(7000), false), Some(false));
        // The settings panel brings it back and keeps it.
        assert_eq!(c.step(at(8000), true), Some(true));
        assert_eq!(c.step(at(20_000), true), None);
        assert_eq!(c.step(at(22_000), false), None);
        assert_eq!(c.step(at(23_000), false), Some(false));
    }
}
