//! The key hint a play host lays over the picture while the game runs, and
//! its walking line, written down once.
//!
//! A first-time player who walks into Rim Elm has no key named anywhere on
//! screen: retail names none past the title. The
//! play page drew a walking line for the first steps of a visit and the
//! native window drew none, so the two hosts disagreed on what a new player
//! is told. Both now ask [`key_hint`] which hint the frame calls for, and
//! the walking line's budget ([`WalkHintClock`]) is one rule.

use legaia_engine_core::world::World;
use legaia_engine_mode::mode::SceneMode;

/// How long the walking line shows, counted over the frames it is asked
/// for: the first steps of a visit, not a wall-clock span from boot.
pub const WALK_HINT_MS: u32 = 12_000;

/// The longest gap one frame may take from the walking line's budget, so a
/// window that was hidden or held does not spend the whole budget at once.
pub const WALK_HINT_STEP_CAP_MS: u32 = 100;

/// Which key hint the running game calls for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyHint {
    /// Nothing to say.
    None,
    /// A held Select would skip the New Game opening
    /// ([`World::prologue_skip_ready`]).
    SkipOpening,
    /// The player walks free: the menu button would open the pause menu. A
    /// place's name stands at the picture's foot where the line goes, so the
    /// line waits until the name has gone.
    Walk,
}

impl KeyHint {
    /// The page's code for the hint (`LegaiaRuntime::play_key_hint`).
    pub fn code(self) -> u8 {
        match self {
            KeyHint::None => 0,
            KeyHint::SkipOpening => 1,
            KeyHint::Walk => 2,
        }
    }
}

/// The hint the running game calls for.
pub fn key_hint(world: &World) -> KeyHint {
    if world.prologue_skip_ready() {
        KeyHint::SkipOpening
    } else if matches!(world.mode, SceneMode::Field | SceneMode::WorldMap)
        && world.field_menu_open_allowed()
        && world.cutscene.text_balloon.is_none()
    {
        KeyHint::Walk
    } else {
        KeyHint::None
    }
}

/// The walking line: `arrows` is "Arrow keys" or a controller's "D-pad",
/// `cross` and `start` the keys or buttons those are on now.
pub fn walk_hint_line(arrows: &str, cross: &str, start: &str) -> String {
    format!("{arrows}: walk  {cross}: talk, confirm  {start}: menu")
}

/// The walking line's budget: [`WALK_HINT_MS`] of frames that ask for it.
/// The clock runs only while the hint is called for, so a cutscene or a
/// battle between the first steps does not eat it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WalkHintClock {
    left_ms: u32,
    last_ms: Option<u64>,
}

impl Default for WalkHintClock {
    fn default() -> Self {
        Self {
            left_ms: WALK_HINT_MS,
            last_ms: None,
        }
    }
}

impl WalkHintClock {
    /// Whether the walking line shows on a frame at `now_ms` (any
    /// monotonic millisecond clock); `walking` is whether the frame's hint
    /// is [`KeyHint::Walk`]. A frame that does not walk breaks the run, so
    /// the next walking frame takes nothing for the gap.
    pub fn shows(&mut self, now_ms: u64, walking: bool) -> bool {
        if !walking || self.left_ms == 0 {
            self.last_ms = None;
            return false;
        }
        if let Some(last) = self.last_ms {
            let step = now_ms
                .saturating_sub(last)
                .min(u64::from(WALK_HINT_STEP_CAP_MS));
            self.left_ms = self.left_ms.saturating_sub(step as u32);
        }
        self.last_ms = Some(now_ms);
        self.left_ms > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_walk_line_counts_walking_frames_only() {
        let mut c = WalkHintClock::default();
        assert!(c.shows(0, true));
        // A long cutscene between steps takes nothing from the budget.
        assert!(!c.shows(50, false));
        assert!(c.shows(600_000, true));
        let mut t = 600_000;
        while c.shows(t, true) {
            t += 16;
        }
        let spent = t - 600_000;
        assert!(
            (u64::from(WALK_HINT_MS) - 16..=u64::from(WALK_HINT_MS) + 16).contains(&spent),
            "{spent}"
        );
        assert!(!c.shows(t + 16, true));
    }

    #[test]
    fn a_held_window_takes_one_capped_step() {
        let mut c = WalkHintClock::default();
        assert!(c.shows(0, true));
        assert!(c.shows(3_600_000, true));
        assert_eq!(c.left_ms, WALK_HINT_MS - WALK_HINT_STEP_CAP_MS);
    }

    #[test]
    fn the_walk_line_waits_for_the_place_name() {
        let mut w = World::new();
        w.mode = SceneMode::Field;
        assert_eq!(key_hint(&w), KeyHint::Walk);
        w.cutscene.text_balloon =
            Some(legaia_engine_dialog::text_balloon::TextBalloon::spawn(b"x"));
        assert_eq!(key_hint(&w), KeyHint::None);
        w.cutscene.text_balloon = None;
        assert_eq!(key_hint(&w), KeyHint::Walk);
    }

    #[test]
    fn the_page_codes_are_stable() {
        assert_eq!(KeyHint::None.code(), 0);
        assert_eq!(KeyHint::SkipOpening.code(), 1);
        assert_eq!(KeyHint::Walk.code(), 2);
    }
}
