//! The key hint a play host lays over the picture while the game runs, and
//! its walking line, written down once.
//!
//! A first-time player who walks into Rim Elm has no key named anywhere on
//! screen: retail names none past the title. The
//! play page drew a walking line for the first steps of a visit and the
//! native window drew none, so the two hosts disagreed on what a new player
//! is told. Both now ask [`key_hint`] which hint the frame calls for, and
//! when the walking line shows ([`WalkHintClock`]) is one rule: once behind a
//! New Game, at the first free step, and once behind a loaded save.

use legaia_engine_core::world::World;
use legaia_engine_mode::mode::SceneMode;

/// How long the walking line shows, in one stretch.
pub const WALK_HINT_MS: u32 = 8_000;

/// A walking line cut off before it has shown this long comes back with the
/// next free step; past it the line has been read, and a door, a fight or a
/// menu ends it for good.
pub const WALK_HINT_READ_MS: u32 = 2_000;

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

/// When the walking line shows: once a game, for [`WALK_HINT_MS`] from the
/// first free step behind its New Game or its load
/// ([`World::games_begun`]). A room, a fight or a town left later in that game
/// brings no second line, and a scene opened without either shows none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WalkHintClock {
    /// The game the clock last ran for ([`World::games_begun`]).
    game: u32,
    left_ms: u32,
    last_ms: Option<u64>,
}

impl WalkHintClock {
    /// Whether the walking line shows on a frame at `now_ms` (any
    /// monotonic millisecond clock); `game` is [`World::games_begun`] and
    /// `walking` whether the frame's hint is [`KeyHint::Walk`].
    pub fn shows(&mut self, now_ms: u64, game: u32, walking: bool) -> bool {
        if game != self.game {
            *self = Self {
                game,
                left_ms: WALK_HINT_MS,
                last_ms: None,
            };
        }
        if !walking || self.left_ms == 0 {
            if self.last_ms.take().is_some() {
                let read = WALK_HINT_MS - self.left_ms >= WALK_HINT_READ_MS;
                self.left_ms = if read { 0 } else { WALK_HINT_MS };
            }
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

    /// Frames of 16 ms from `t` until the line goes, at most a minute.
    fn run(c: &mut WalkHintClock, game: u32, t: &mut u64, ms: u64) -> u64 {
        let from = *t;
        while *t - from < ms && c.shows(*t, game, true) {
            *t += 16;
        }
        *t - from
    }

    #[test]
    fn the_walk_line_shows_once_a_game() {
        let mut c = WalkHintClock::default();
        let mut t = 0;
        assert_eq!(run(&mut c, 0, &mut t, 60_000), 0, "no game begun");
        // The opening walks nobody.
        assert!(!c.shows(t, 1, false));
        t += 600_000;
        let shown = run(&mut c, 1, &mut t, 60_000);
        assert!(shown.abs_diff(u64::from(WALK_HINT_MS)) <= 16, "{shown}");
        // Doors, fights and towns later on.
        for _ in 0..5 {
            assert!(!c.shows(t, 1, false));
            t += 1_000;
            assert_eq!(run(&mut c, 1, &mut t, 60_000), 0);
        }
        // A save loaded over it is another game.
        assert!(c.shows(t, 2, true));
    }

    #[test]
    fn a_door_ends_a_line_that_was_read() {
        let mut c = WalkHintClock::default();
        let mut t = 0;
        run(&mut c, 1, &mut t, 500);
        assert!(!c.shows(t, 1, false), "cut off at once");
        assert_eq!(run(&mut c, 1, &mut t, 3_000), 3_008, "so it comes back");
        assert!(!c.shows(t, 1, false));
        assert!(!c.shows(t + 16, 1, true), "read, and gone");
    }

    #[test]
    fn a_held_window_takes_one_capped_step() {
        let mut c = WalkHintClock::default();
        assert!(c.shows(0, 1, true));
        assert!(c.shows(3_600_000, 1, true));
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
