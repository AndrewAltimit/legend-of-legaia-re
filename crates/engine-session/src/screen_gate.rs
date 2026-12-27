//! Which presses a screen that has just come up may take.
//!
//! A press belongs to the screen the player saw when they made it. The front
//! end changes screens on a press, and what follows can take time (a card
//! read, a shader build, a scene load), so presses made on the old screen, or
//! on none, reach the host after the new one is open. [`ScreenGate`] sits
//! between a host's pad word and its ticks and keeps those out, on both play
//! hosts: the native window steps it in `run_sim_ticks`, the browser page
//! through `play_screen_gate_step`.
//!
//! Its clock is the ticks the host runs, not the wall: a host runs at most
//! four a frame, and none on a frame that shows a loading screen. A frame
//! that blocked for seconds therefore counts as at most four ticks, and the
//! presses the window system held back meanwhile arrive while the gate is
//! still closed. A button that was down when the screen came up stays out
//! until it is let go, however long it is held.
//!
//! A scripted run never closes a gate: its presses are the script.

use legaia_engine_system::input::PadButton;

/// Ticks a screen is up before it takes a press. More than one frame's worth
/// (four), so what was queued behind a slow frame has arrived.
pub const SEEN_TICKS: u32 = 6;

/// Ticks after the loading that precedes the publisher logos in which no
/// press skips them.
pub const LOADED_TICKS: u32 = 60;

/// Ticks without a press before a [`GateRule::Decision`] screen takes one:
/// 0.4 s. Someone pressing a button over and over leaves gaps of 0.05 to
/// 0.25 s; someone who has seen a new screen needs about this long to answer
/// it.
pub const DECISION_QUIET_TICKS: u32 = 24;

/// The same, 0.75 s, once two presses have been dropped: that is mashing,
/// and a short break in it is not an answer. One early press does not make a
/// player wait longer.
pub const MASHING_QUIET_TICKS: u32 = 45;

/// How a new screen treats the presses around its opening.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GateRule {
    /// A scene the player steers. [`Self::Seen`], but a held direction works
    /// from the first tick: walking on out of a load is no accident.
    Scene,
    /// An ordinary screen: no press before it has been seen.
    Seen,
    /// The first screen after a start's loading ([`LOADED_TICKS`]).
    Loaded,
    /// A screen whose confirm the player must not give by accident (the New
    /// Game rules): it takes one only after [`DECISION_QUIET_TICKS`] without
    /// any ([`MASHING_QUIET_TICKS`] once it was mashed at), so mashing never
    /// gets through while it goes on. A direction, L1 or R1 pressed with no
    /// button down moves about the screen from [`SEEN_TICKS`] on, but it is a
    /// press to the wait for a confirm: someone mashing presses the directions
    /// too.
    Decision,
}

const DPAD: u16 = PadButton::Up.mask()
    | PadButton::Down.mask()
    | PadButton::Left.mask()
    | PadButton::Right.mask();
const NAVIGATION: u16 = DPAD | PadButton::L1.mask() | PadButton::R1.mask();

/// The gate in front of the current screen ([module docs](self)). A new one
/// is open.
#[derive(Debug, Clone, Default)]
pub struct ScreenGate {
    closed: Option<Closed>,
    /// Buttons still held from before the screen took presses.
    held_over: u16,
}

#[derive(Debug, Clone)]
struct Closed {
    rule: GateRule,
    /// Ticks since the screen came up.
    up: u32,
    /// Ticks since the last press.
    quiet: u32,
    /// Presses dropped.
    dropped: u32,
    /// The last word: a button in it is not a fresh press.
    last: u16,
    /// Directions and shoulders pressed since the screen was seen and still
    /// down: the screen has them ([`GateRule::Decision`]).
    moving: u16,
}

impl ScreenGate {
    /// A screen came up. A gate still closed under a stricter rule keeps it.
    pub fn close(&mut self, rule: GateRule) {
        let rule = self.closed.as_ref().map_or(rule, |c| c.rule.max(rule));
        self.closed = Some(Closed {
            rule,
            up: 0,
            quiet: 0,
            dropped: 0,
            last: !0,
            moving: 0,
        });
    }

    /// Whether the screen takes presses.
    pub fn is_open(&self) -> bool {
        self.closed.is_none()
    }

    /// Whether presses keep coming on a screen that does not take them: it
    /// waits for a pause ([`MASHING_QUIET_TICKS`]).
    pub fn is_mashed(&self) -> bool {
        self.closed.as_ref().is_some_and(|c| c.dropped > 1)
    }

    /// One frame: `word` is every button down or tapped since the last, and
    /// `ticks` the ticks the frame runs. Returns the part of `word` the
    /// screen may read.
    pub fn step(&mut self, word: u16, ticks: u32) -> u16 {
        self.step_pressed(word, 0, ticks)
    }

    /// [`Self::step`] for a host that knows which buttons of `word` went down
    /// since the last frame. A frame longer than the gap between two taps has
    /// a press in every word, which on its own reads as a button held.
    pub fn step_pressed(&mut self, word: u16, pressed: u16, ticks: u32) -> u16 {
        let Some(c) = self.closed.as_mut() else {
            self.held_over &= word & !pressed;
            return word & !self.held_over;
        };
        let fresh = word & (!c.last | pressed);
        let seen = c.up >= SEEN_TICKS;
        c.last = word;
        c.up = c.up.saturating_add(ticks);
        c.quiet = if (word & !NAVIGATION) | fresh == 0 {
            c.quiet.saturating_add(ticks)
        } else {
            0
        };
        c.dropped += u32::from(fresh & !NAVIGATION != 0);
        let quiet_for = if c.dropped > 1 {
            MASHING_QUIET_TICKS
        } else {
            DECISION_QUIET_TICKS
        };
        c.moving &= word;
        if seen && word & !NAVIGATION == 0 {
            c.moving |= fresh & NAVIGATION;
        }
        let (open, takes) = match c.rule {
            GateRule::Scene => (c.up >= SEEN_TICKS, word & DPAD),
            GateRule::Seen => (c.up >= SEEN_TICKS, 0),
            GateRule::Loaded => (c.up >= LOADED_TICKS, 0),
            GateRule::Decision => (c.quiet >= quiet_for, c.moving),
        };
        if open {
            self.closed = None;
            self.held_over = word & !takes;
        }
        takes
    }

    /// A tap or click on the screen itself rather than on a pad button.
    /// Returns whether the screen takes it; to a closed gate it is a press
    /// like any other.
    pub fn tap(&mut self) -> bool {
        match self.closed.as_mut() {
            None => true,
            Some(c) => {
                c.quiet = 0;
                c.dropped += 1;
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: u16 = PadButton::Start.mask();
    const CROSS: u16 = PadButton::Cross.mask();
    const DOWN: u16 = PadButton::Down.mask();

    fn closed(rule: GateRule) -> ScreenGate {
        let mut g = ScreenGate::default();
        g.close(rule);
        g
    }

    #[test]
    fn an_open_gate_passes_everything() {
        let mut g = ScreenGate::default();
        assert_eq!(g.step(START | DOWN, 1), START | DOWN);
        assert!(g.tap());
    }

    /// One early press waits unremarked; pressing on is told what it waits for.
    #[test]
    fn pressing_on_a_closed_gate_shows_as_mashing_until_it_opens() {
        let mut g = closed(GateRule::Decision);
        // What is down as the screen comes up is held, not pressed.
        g.step(0, 1);
        g.step(START, 1);
        g.step(0, 4);
        assert!(!g.is_mashed(), "one press");
        g.step(START, 1);
        g.step(0, 4);
        assert!(g.is_mashed(), "a second");
        g.step(0, MASHING_QUIET_TICKS);
        assert!(g.is_open() && !g.is_mashed());
    }

    #[test]
    fn mashing_never_confirms_a_decision_until_it_pauses() {
        for (down, up) in [(1, 1), (3, 5), (4, 14), (6, 22)] {
            let mut g = closed(GateRule::Decision);
            for f in 0..3600 {
                let word = if f % (down + up) < down { START } else { 0 };
                assert_eq!(g.step(word, 1), 0, "{down}/{up} got through at {f}");
            }
            for _ in 0..MASHING_QUIET_TICKS {
                assert_eq!(g.step(0, 1), 0);
            }
            assert!(g.is_open());
            assert_eq!(g.step(START, 1), START, "a deliberate press counts");
        }
    }

    /// A player who knows the screen and presses a little early is not made
    /// to wait longer for it.
    #[test]
    fn one_early_press_costs_only_the_short_wait() {
        let mut g = closed(GateRule::Decision);
        for f in 0..14 {
            assert_eq!(g.step(if (10..14).contains(&f) { CROSS } else { 0 }, 1), 0);
        }
        for _ in 0..DECISION_QUIET_TICKS {
            g.step(0, 1);
        }
        assert_eq!(g.step(CROSS, 1), CROSS);
    }

    /// A frame that blocked for seconds runs at most four ticks, and the
    /// presses queued behind it come with the next frames.
    #[test]
    fn presses_queued_behind_a_slow_frame_are_dropped() {
        for rule in [GateRule::Scene, GateRule::Seen, GateRule::Decision] {
            let mut g = closed(rule);
            assert_eq!(g.step(0, 4), 0);
            assert_eq!(g.step(START, 4), 0, "{rule:?}");
            assert_eq!(g.step(0, 1), 0);
        }
    }

    #[test]
    fn a_button_held_across_the_change_stays_out_until_released() {
        for rule in [
            GateRule::Scene,
            GateRule::Seen,
            GateRule::Loaded,
            GateRule::Decision,
        ] {
            let mut g = closed(rule);
            for _ in 0..600 {
                assert_eq!(g.step(CROSS, 1), 0, "{rule:?}");
            }
            for _ in 0..DECISION_QUIET_TICKS {
                g.step(0, 1);
            }
            assert_eq!(g.step(CROSS, 1), CROSS, "{rule:?}");
        }
    }

    #[test]
    fn a_decision_is_moved_about_before_it_takes_a_confirm() {
        let mut g = closed(GateRule::Decision);
        for _ in 0..SEEN_TICKS {
            assert_eq!(g.step(DOWN, 1), 0, "held from before the screen");
        }
        assert_eq!(g.step(0, 1), 0);
        assert_eq!(g.step(DOWN, 1), DOWN);
        assert_eq!(g.step(DOWN, 1), DOWN, "and held on, for its repeat");
        assert_eq!(g.step(CROSS, 1), 0, "a confirm still waits");
        for _ in 0..=DECISION_QUIET_TICKS {
            g.step(DOWN, 1);
        }
        assert_eq!(g.step(DOWN | CROSS, 1), DOWN | CROSS);

        // Not with a button down: that is mashing with both hands.
        let mut g = closed(GateRule::Decision);
        for _ in 0..SEEN_TICKS {
            g.step(0, 1);
        }
        assert_eq!(g.step(DOWN | START, 1), 0);
        assert!(!g.is_open());
    }

    /// Hands on the whole pad: a direction between two presses of Start used
    /// to open the screen, and the next Start began the run.
    #[test]
    fn mashing_the_directions_too_never_confirms_a_decision() {
        for nav in [DOWN, PadButton::Left.mask(), PadButton::R1.mask()] {
            for (down, up) in [(1, 1), (3, 5), (4, 14)] {
                let mut g = closed(GateRule::Decision);
                for f in 0..3600 {
                    let word = if f % (down + up) >= down {
                        0
                    } else if f / (down + up) % 2 == 0 {
                        nav
                    } else {
                        START
                    };
                    assert_eq!(g.step(word, 1) & START, 0, "{down}/{up} at {f}");
                }
            }
        }
    }

    /// A machine so slow that every frame holds a tap: they are taps, not a
    /// button held.
    #[test]
    fn taps_on_long_frames_are_not_a_button_held() {
        let mut g = closed(GateRule::Decision);
        g.step_pressed(0, 0, 4);
        g.step_pressed(0, 0, 4);
        for _ in 0..20 {
            assert_eq!(g.step_pressed(DOWN, DOWN, 4), DOWN, "each one moves");
        }
        let mut g = closed(GateRule::Decision);
        for f in 0..900 {
            // A frame now and then falls between two taps.
            let word = if f % 9 == 8 { 0 } else { START };
            assert_eq!(g.step_pressed(word, word, 4), 0, "got through at {f}");
        }
        // On a screen that has opened, the next press of a button held into
        // it counts.
        let mut g = closed(GateRule::Seen);
        for _ in 0..3 {
            assert_eq!(g.step_pressed(CROSS, 0, 4), 0);
        }
        assert!(g.is_open());
        assert_eq!(g.step_pressed(CROSS, CROSS, 4), CROSS);
    }

    #[test]
    fn a_scene_keeps_a_held_direction_and_drops_the_buttons() {
        let mut g = closed(GateRule::Scene);
        for _ in 0..30 {
            assert_eq!(g.step(DOWN | CROSS, 1), DOWN);
        }
        g.step(0, 1);
        assert_eq!(g.step(CROSS, 1), CROSS);
    }

    #[test]
    fn frames_that_run_no_tick_open_nothing() {
        let mut g = closed(GateRule::Decision);
        for _ in 0..1000 {
            assert_eq!(g.step(0, 0), 0);
        }
        assert!(!g.is_open());
    }

    #[test]
    fn a_tap_on_a_closed_decision_starts_the_wait_again() {
        let mut g = closed(GateRule::Decision);
        for _ in 0..DECISION_QUIET_TICKS - 1 {
            g.step(0, 1);
        }
        assert!(!g.tap());
        g.step(0, 1);
        assert!(!g.is_open());
        for _ in 0..DECISION_QUIET_TICKS {
            g.step(0, 1);
        }
        assert!(g.tap());
    }

    #[test]
    fn a_weaker_rule_does_not_replace_a_closed_decision() {
        let mut g = closed(GateRule::Decision);
        g.close(GateRule::Loaded);
        for _ in 0..LOADED_TICKS * 2 {
            assert_eq!(g.step(START, 1), 0);
            assert_eq!(g.step(0, 1), 0);
        }
        assert!(!g.is_open());
    }
}
