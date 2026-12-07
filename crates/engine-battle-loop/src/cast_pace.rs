//! Cast speed controls: the player doubles a long cast's speed, or skips it
//! to just ahead of its hit.
//!
//! A port enhancement with no retail counterpart, and one that changes
//! nothing but when a pass is shown. The unit is the sim tick: at double
//! speed a display step runs two of them, and a skip runs them undrawn, under
//! a short dip to black, until the cast reaches its landing point
//! ([`legaia_engine_cast::cast_skip_point`]). No tick is left out and no state
//! is jumped, so a cast deals the same damage off the same `rand()` draws
//! however it was watched. The controller reads the fight
//! ([`CastPaceView`]) and never writes to it; a pad recording, which is
//! keyed on sim ticks, replays to the same state at any pace.
//!
//! A host asks three things of it per display step: [`CastPace::press`] with
//! the step's fresh presses, the step's own tick, then [`CastPace::ticked`]
//! after that tick and after each further one, for as long as it answers
//! `true`.

use legaia_engine_battle_vm::battle_action::ActionState;
use legaia_engine_cast::cast_skip_point::{CastPacing, cast_pacing};
use legaia_engine_system::input::PadButton;

/// Doubles the cast's speed, and puts it back. Retail reads no button during
/// a cast but in the two modules the pacing leaves out.
pub const SPEED_BUTTON: PadButton = PadButton::Cross;
/// Skips to the landing point.
pub const SKIP_BUTTON: PadButton = PadButton::Triangle;

/// Display steps the picture takes to go black once the skip is pressed.
pub const SKIP_CLOSE_STEPS: u8 = 8;
/// Display steps it takes to come back once the cast has landed.
pub const SKIP_OPEN_STEPS: u8 = 12;
/// The longest a skip runs undrawn, in ticks: past the longest cast (about
/// 3,600). A cast that has not landed by then is standing on a wait of its
/// own, and the picture comes back on it.
pub const SKIP_MAX_TICKS: u16 = 4800;

/// Ticks the hint stays up at a cast's start, its fade included.
pub const HINT_TICKS: u16 = 210;
/// Ticks the hint fades in and out over.
pub const HINT_FADE_TICKS: u16 = 24;

/// What the controller reads off the fight after a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CastPaceView {
    /// The action state `ctx+7`, `None` outside a fight.
    pub action_state: Option<u8>,
    /// The action id of the module cast in flight, while the fight still
    /// carries it.
    pub spell: Option<u8>,
    /// The module phase `ctx+0x279`.
    pub phase: u8,
    /// Bit `n` set while seat `n` has HP.
    pub standing: u8,
}

/// The states a module cast walks: the magic band, the summon band, the
/// capture band.
fn cast_state(s: u8) -> bool {
    let within = |a: ActionState, b: ActionState| (a.as_byte()..=b.as_byte()).contains(&s);
    within(ActionState::MagicCastBegin, ActionState::MagicExit)
        || within(ActionState::SummonInvoke, ActionState::SummonDone)
        || within(
            ActionState::MagicCaptureBranch,
            ActionState::MagicCaptureFinalize,
        )
}

/// ... and the two that close its action: the cleanup and the HP-bar settle.
fn closing_state(s: u8) -> bool {
    s == ActionState::DoneCleanup.as_byte() || s == ActionState::DoneFadeDown.as_byte()
}

/// Where a skip is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Skip {
    Idle,
    /// The picture is going black; the cast runs on at its own speed.
    Closing(u8),
    /// Ticks run undrawn.
    Undrawn(u16),
    /// The cast has landed and the picture is coming back.
    Opening(u8),
}

/// One cast under the controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Live {
    spell: u8,
    pacing: CastPacing,
    double: bool,
    was_doubled: bool,
    skip: Skip,
    /// Ticks since the cast came under the controls.
    age: u16,
    phase: u8,
    /// Ticks the module has stood in `phase`.
    in_phase: u16,
    /// The landing point is behind.
    landed: bool,
    /// The action is closing, where the fight reads the pad itself (a press
    /// cuts the message it holds): presses are its own there.
    closing: bool,
    standing: u8,
    /// The tick that ran was a doubled step's second.
    second: bool,
}

/// What the sound does about a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastPaceSound {
    /// The skip was pressed: fade the cast's voice line out as the picture
    /// goes.
    FadeVoice,
    /// The ticks go undrawn: stop the line and the cast's sounding effects,
    /// and key nothing until [`Self::Resume`].
    Silence,
    /// The cast has landed: effects and lines sound again.
    Resume,
}

/// What the hint shows this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CastPaceHint {
    /// `0.0..=1.0`.
    pub alpha: f32,
    /// The skip is on offer (its landing point is still ahead).
    pub skip: bool,
    /// The cast is at double speed.
    pub double: bool,
}

/// The controller. Host state: it belongs to the session, not the world.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CastPace {
    enabled: bool,
    live: Option<Live>,
}

impl CastPace {
    /// Take or drop the controls (the option, or a host that must keep the
    /// clock: a multiplayer room, a scripted run). Dropping them mid-skip
    /// brings the picture back; returns what the sound owes for it.
    pub fn set_enabled(&mut self, on: bool) -> Option<CastPaceSound> {
        self.enabled = on;
        if on {
            return None;
        }
        self.live
            .take()
            .is_some_and(|l| matches!(l.skip, Skip::Undrawn(_)))
            .then_some(CastPaceSound::Resume)
    }

    /// A tick's fresh presses, ahead of it. Only a press made
    /// while the cast is already under way counts: the one that confirmed
    /// the command came before it, and a button held from then makes no
    /// fresh press.
    pub fn press(&mut self, edge: u16) -> Option<CastPaceSound> {
        let live = self.live.as_mut()?;
        if live.skip != Skip::Idle || live.closing {
            return None;
        }
        if edge & SKIP_BUTTON.mask() != 0 && live.can_skip() {
            live.double = false;
            live.skip = Skip::Closing(0);
            return Some(CastPaceSound::FadeVoice);
        }
        if edge & SPEED_BUTTON.mask() != 0 {
            live.double = !live.double;
            live.was_doubled |= live.double;
        }
        None
    }

    /// A tick has run. `true` = run another before drawing. `in_budget` is
    /// the host's clock: a skip's undrawn ticks stop for the frame once it
    /// says `false`, and go on in the next.
    pub fn ticked(&mut self, v: &CastPaceView, in_budget: bool) -> (bool, Option<CastPaceSound>) {
        if !self.enabled {
            return (false, None);
        }
        let state = v.action_state;
        let casting = state.is_some_and(cast_state);
        // The cast is over, or another one has begun.
        if let Some(l) = self.live
            && (!(casting || state.is_some_and(closing_state))
                || v.spell.is_some_and(|s| s != l.spell))
        {
            self.live = None;
            let sound = if matches!(l.skip, Skip::Undrawn(_)) {
                Some(CastPaceSound::Resume)
            } else {
                // A line plays at its own speed and has outrun a cast that
                // ran at twice it.
                l.was_doubled.then_some(CastPaceSound::FadeVoice)
            };
            return (false, sound);
        }
        let Some(live) = self.live.as_mut() else {
            if casting
                && let Some(spell) = v.spell
                && let Some(pacing) = cast_pacing(spell)
            {
                self.live = Some(Live::new(spell, pacing, v));
            }
            return (false, None);
        };
        let felled = live.observe(v);
        match live.skip {
            Skip::Idle => {
                let more = live.double && !live.second;
                live.second = more;
                (more, None)
            }
            Skip::Closing(n) if n + 1 < SKIP_CLOSE_STEPS && !live.landed => {
                live.skip = Skip::Closing(n + 1);
                (false, None)
            }
            // The cast reached its landing point while the picture was still
            // going: let it come back from where it is.
            Skip::Closing(n) if live.landed => {
                let left =
                    u16::from(SKIP_OPEN_STEPS) * u16::from(n + 1) / u16::from(SKIP_CLOSE_STEPS);
                live.skip = Skip::Opening(SKIP_OPEN_STEPS - left.min(255) as u8);
                (false, Some(CastPaceSound::Resume))
            }
            Skip::Closing(_) => {
                live.skip = Skip::Undrawn(0);
                (in_budget, Some(CastPaceSound::Silence))
            }
            // A seat that falls is never passed over: the picture comes back
            // on the blow, and the rest of the cast can be skipped again.
            Skip::Undrawn(n) if live.landed || felled || n >= SKIP_MAX_TICKS => {
                live.skip = Skip::Opening(0);
                (false, Some(CastPaceSound::Resume))
            }
            Skip::Undrawn(n) => {
                live.skip = Skip::Undrawn(n + 1);
                (in_budget, None)
            }
            Skip::Opening(n) if n + 1 < SKIP_OPEN_STEPS => {
                live.skip = Skip::Opening(n + 1);
                (false, None)
            }
            Skip::Opening(_) => {
                live.skip = Skip::Idle;
                (false, None)
            }
        }
    }

    /// How black the picture is, `0.0..=1.0`: `1.0` while ticks go undrawn.
    pub fn curtain(&self) -> f32 {
        match self.live.map_or(Skip::Idle, |l| l.skip) {
            Skip::Idle => 0.0,
            Skip::Closing(n) => f32::from(n) / f32::from(SKIP_CLOSE_STEPS),
            Skip::Undrawn(_) => 1.0,
            Skip::Opening(n) => 1.0 - f32::from(n) / f32::from(SKIP_OPEN_STEPS),
        }
    }

    /// Whether a cast is under the controls: a press now would reach it (the
    /// page's touch pad names its two buttons by it).
    pub fn active(&self) -> bool {
        self.live.is_some()
    }

    /// Whether the cast runs at double speed.
    pub fn doubled(&self) -> bool {
        self.live.is_some_and(|l| l.double)
    }

    /// Whether a skip pressed now would be taken.
    pub fn can_skip(&self) -> bool {
        self.live
            .is_some_and(|l| l.skip == Skip::Idle && l.can_skip())
    }

    /// Whether ticks are going undrawn.
    pub fn undrawn(&self) -> bool {
        self.live
            .is_some_and(|l| matches!(l.skip, Skip::Undrawn(_)))
    }

    /// The hint, while it shows: at the cast's start, and for as long as the
    /// cast runs at double speed.
    pub fn hint(&self) -> Option<CastPaceHint> {
        let l = self.live.as_ref()?;
        if l.skip != Skip::Idle {
            return None;
        }
        let fade = f32::from(HINT_FADE_TICKS);
        let alpha = if l.double {
            1.0
        } else {
            let left = HINT_TICKS.checked_sub(l.age)?;
            (f32::from(l.age) / fade)
                .min(f32::from(left) / fade)
                .min(1.0)
        };
        (alpha > 0.0).then_some(CastPaceHint {
            alpha,
            skip: l.can_skip(),
            double: l.double,
        })
    }
}

impl Live {
    fn new(spell: u8, pacing: CastPacing, v: &CastPaceView) -> Self {
        Self {
            spell,
            pacing,
            double: false,
            was_doubled: false,
            skip: Skip::Idle,
            age: 0,
            phase: v.phase,
            in_phase: 0,
            landed: false,
            closing: false,
            standing: v.standing,
            second: false,
        }
    }

    fn can_skip(&self) -> bool {
        matches!(self.pacing, CastPacing::Skippable(_)) && !self.landed
    }

    /// Follow the module's phase to the landing point. Returns whether a
    /// seat fell on this tick.
    fn observe(&mut self, v: &CastPaceView) -> bool {
        self.age = self.age.saturating_add(1);
        self.closing = v.action_state.is_some_and(closing_state);
        let left = (v.phase != self.phase).then_some(self.phase);
        if left.is_some() {
            self.phase = v.phase;
            self.in_phase = 0;
        } else {
            self.in_phase = self.in_phase.saturating_add(1);
        }
        // The phase byte keeps the last cast's value until this one's module
        // opens, so only the states the module runs in are read.
        let module_runs = v.action_state.is_some_and(|s| {
            s == ActionState::SummonSustain.as_byte()
                || s == ActionState::SummonReturn.as_byte()
                || s == ActionState::MagicCapturePhase2.as_byte()
        });
        if let CastPacing::Skippable(p) = self.pacing {
            self.landed |= module_runs
                && ((self.phase == p.arm && self.in_phase >= p.after) || left == Some(p.arm));
            // Past the module altogether: nothing is left to skip to.
            self.landed |= v.action_state.is_some_and(|s| {
                closing_state(s)
                    || s == ActionState::SummonVerifyAlive.as_byte()
                    || s == ActionState::SummonDone.as_byte()
                    || s == ActionState::MagicCaptureFinalize.as_byte()
            });
        }
        let felled = self.standing & !v.standing != 0;
        self.standing = v.standing;
        felled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEED: u16 = SPEED_BUTTON as u16;
    const SKIP: u16 = SKIP_BUTTON as u16;

    fn at(state: ActionState, phase: u8) -> CastPaceView {
        CastPaceView {
            action_state: Some(state.as_byte()),
            spell: Some(0x84),
            phase,
            standing: 0b1001,
        }
    }

    /// One display step: a press, its tick, and every further tick `view`
    /// hands over. Returns the ticks run.
    fn step(p: &mut CastPace, edge: u16, mut view: impl FnMut(u32) -> CastPaceView) -> u32 {
        p.press(edge);
        let mut n = 0;
        loop {
            let v = view(n);
            n += 1;
            if !p.ticked(&v, true).0 {
                return n;
            }
        }
    }

    fn live() -> CastPace {
        let mut p = CastPace::default();
        p.set_enabled(true);
        step(&mut p, 0, |_| at(ActionState::MagicCastBegin, 0xFF));
        assert!(p.active());
        p
    }

    #[test]
    fn cross_doubles_the_cast_and_puts_it_back() {
        let mut p = live();
        let v = |_| at(ActionState::SummonReturn, 5);
        assert_eq!(step(&mut p, 0, v), 1);
        assert_eq!(step(&mut p, SPEED, v), 2);
        assert_eq!(step(&mut p, 0, v), 2);
        assert!(p.hint().is_some_and(|h| h.double && h.alpha == 1.0));
        assert_eq!(step(&mut p, SPEED, v), 1);
        // The next cast starts at its own speed.
        step(&mut p, SPEED, v);
        let end = CastPaceView {
            spell: None,
            ..at(ActionState::Begin, 0xFF)
        };
        p.press(0);
        assert_eq!(
            p.ticked(&end, true),
            (false, Some(CastPaceSound::FadeVoice))
        );
        assert!(!p.active());
        step(&mut p, 0, |_| at(ActionState::MagicCastBegin, 0xFF));
        assert_eq!(step(&mut p, 0, v), 1);
    }

    /// The press that confirmed the command lands before the cast is under
    /// the controls.
    #[test]
    fn a_press_ahead_of_the_cast_does_nothing() {
        let mut p = CastPace::default();
        p.set_enabled(true);
        let v = |_| at(ActionState::MagicCastBegin, 0xFF);
        assert_eq!(step(&mut p, SPEED | SKIP, v), 1);
        assert_eq!(step(&mut p, 0, v), 1);
        assert_eq!(p.curtain(), 0.0);
        // Off: nothing is followed.
        let mut off = CastPace::default();
        step(&mut off, 0, v);
        assert_eq!(step(&mut off, SPEED, v), 1);
        assert!(!off.active());
    }

    /// Triangle: the picture goes, the ticks run undrawn to the landing
    /// point, and it comes back at the cast's own speed.
    #[test]
    fn triangle_lands_on_the_modules_own_arm() {
        let Some(CastPacing::Skippable(point)) = cast_pacing(0x84) else {
            panic!("Gizam skips");
        };
        let mut p = live();
        let tick = std::cell::Cell::new(0u32);
        // Ten ticks an arm from arm 1.
        let view = |_| {
            tick.set(tick.get() + 1);
            at(
                ActionState::SummonReturn,
                (1 + tick.get() / 10).min(13) as u8,
            )
        };
        step(&mut p, SPEED, view);
        assert_eq!(step(&mut p, SKIP, view), 1, "the skip drops the doubling");
        let mut ran = 0;
        for _ in 1..SKIP_CLOSE_STEPS {
            assert!(p.curtain() < 1.0);
            ran = step(&mut p, 0, view);
        }
        assert!(ran > 100, "one step ran the rest undrawn: {ran}");
        assert_eq!((p.curtain(), p.undrawn()), (1.0, false));
        assert!(!p.can_skip(), "nothing left to skip to");
        assert_eq!(tick.get(), 120 + u32::from(point.after));
        for _ in 0..SKIP_OPEN_STEPS {
            assert_eq!(step(&mut p, 0, view), 1);
        }
        assert_eq!(p.curtain(), 0.0);
    }

    /// The host's clock ends a frame's share of the skip; the next frame goes
    /// on with it, black.
    #[test]
    fn an_undrawn_stretch_spreads_over_frames() {
        let mut p = live();
        p.press(SKIP);
        for _ in 0..SKIP_CLOSE_STEPS {
            p.ticked(&at(ActionState::SummonReturn, 5), false);
        }
        assert!(p.undrawn());
        for _ in 0..50 {
            p.press(SPEED | SKIP);
            let (again, _) = p.ticked(&at(ActionState::SummonReturn, 5), false);
            assert!(!again && p.undrawn() && p.curtain() == 1.0);
        }
    }

    /// A seat that falls brings the picture back, and the rest can be
    /// skipped again.
    #[test]
    fn a_fall_is_never_passed_over() {
        let mut p = live();
        p.press(SKIP);
        for _ in 0..SKIP_CLOSE_STEPS {
            p.ticked(&at(ActionState::SummonReturn, 5), false);
        }
        let fell = CastPaceView {
            standing: 0b0001,
            ..at(ActionState::SummonReturn, 5)
        };
        assert_eq!(p.ticked(&fell, true), (false, Some(CastPaceSound::Resume)));
        for _ in 0..SKIP_OPEN_STEPS {
            p.press(0);
            p.ticked(&fell, true);
        }
        assert!(p.can_skip());
    }

    /// A cast that never reaches its point cannot hold the screen black.
    #[test]
    fn a_stuck_cast_gives_the_picture_back() {
        let mut p = live();
        p.press(SKIP);
        for _ in 0..SKIP_CLOSE_STEPS {
            p.ticked(&at(ActionState::SummonReturn, 5), false);
        }
        let n = step(&mut p, 0, |_| at(ActionState::SummonReturn, 5));
        assert!(n <= u32::from(SKIP_MAX_TICKS) + 1);
        assert!(!p.undrawn());
    }

    #[test]
    fn the_hint_fades_and_goes() {
        let mut p = live();
        let mut seen = Vec::new();
        for _ in 0..HINT_TICKS + 10 {
            step(&mut p, 0, |_| at(ActionState::SummonReturn, 5));
            seen.push(p.hint().map_or(0.0, |h| h.alpha));
        }
        assert!(seen[0] < 0.1 && seen[60] == 1.0);
        assert_eq!(seen.last(), Some(&0.0));
    }
}
