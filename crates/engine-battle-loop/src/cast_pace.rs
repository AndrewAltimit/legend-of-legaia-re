//! Cast speed controls: the player doubles a long cast's speed, or skips it
//! to just ahead of its hit.
//!
//! A port enhancement with no retail counterpart, and one that changes
//! nothing but when a pass is shown. The unit is the sim tick: at double
//! speed a display step runs two of them, and a skip runs them undrawn, under
//! a short dip to black, until the cast reaches its landing point
//! ([`legaia_engine_cast::cast_skip_point`]). From there the hit, its numbers
//! and a fall play at their own speed, and once the total has been up long
//! enough to read the rest of the cast goes undrawn too, stopping for any line
//! of text it raises. No tick is left out and no state
//! is jumped, so a cast deals the same damage off the same `rand()` draws
//! however it was watched. The controller reads the fight
//! ([`CastPaceView`]) and never writes to it; a pad recording, which is
//! keyed on sim ticks, replays to the same state at any pace.
//!
//! A press the controls take is theirs alone: the hosts hide the button from
//! the world until it is let go ([`CastPace::swallowed`]), so a button held
//! while hundreds of ticks run cannot reach the fight's own message cut.
//!
//! A host asks three things of it per display step: [`CastPace::press`] with
//! the step's fresh presses, the step's own tick, then [`CastPace::ticked`]
//! after that tick and after each further one, for as long as it answers
//! `true`.

use legaia_engine_battle_vm::battle_action::ActionState;
use legaia_engine_cast::cast_skip_point::{
    CastPacing, SKIP_LEAD_VSYNCS, SkipPoint, cast_pacing, fall_point, shown_point,
};
use legaia_engine_system::input::PadButton;

/// Doubles the cast's speed, and puts it back. Retail reads no button during
/// a cast but in the two modules the pacing leaves out.
pub const SPEED_BUTTON: PadButton = PadButton::Cross;
/// Skips to the landing point, and pressed again cuts the aftermath short.
pub const SKIP_BUTTON: PadButton = PadButton::Triangle;

/// Display steps the picture takes to go black once the skip is pressed.
pub const SKIP_CLOSE_STEPS: u8 = 8;
/// Display steps it takes to come back once the cast has landed.
pub const SKIP_OPEN_STEPS: u8 = 12;
/// The longest a skip runs undrawn, in ticks: past the longest cast (about
/// 3,600). A cast that has not landed by then is standing on a wait of its
/// own, and the picture comes back on it.
pub const SKIP_MAX_TICKS: u16 = 4800;

/// Ticks a skipped cast shows past its last hit, heal or verdict: the numeral
/// is off the body by then and the total, which slides in behind the hit, has
/// stood for about a second.
pub const RESULT_READ_TICKS: u16 = 80;
/// ... past a blow that felled a seat, which is on the ground by then,
pub const FALL_READ_TICKS: u16 = 95;
/// ... past a blow with more to come for it: a fall that comes into view
/// later ([`fall_point`]), or a total the module keeps back; and past the
/// fall's point,
pub const COVERED_BLOW_READ_TICKS: u16 = 40;
/// see [`COVERED_BLOW_READ_TICKS`].
pub const LATE_FALL_READ_TICKS: u16 = 80;
/// ... and past a line of text's raise (a magic level, a verdict): its glide
/// in and a second and a quarter at rest.
pub const MESSAGE_READ_TICKS: u16 = 95;
/// Ticks a display step runs, drawn, once a line shown over the closing stage
/// has been read: nothing moves there but the line's own timer.
pub const TAIL_TICKS_PER_STEP: u8 = 6;

/// Ticks the hint stays up at a cast's start, its fade included.
pub const HINT_TICKS: u16 = 210;
/// Ticks the hint fades in and out over.
pub const HINT_FADE_TICKS: u16 = 24;

/// What the controller reads off the fight after a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CastPaceView {
    /// The action state `ctx+7`, `None` outside a fight and once its end
    /// sequence runs (a wipe's defeat line comes up mid-cast).
    pub action_state: Option<u8>,
    /// The action id of the module cast in flight, while the fight still
    /// carries it.
    pub spell: Option<u8>,
    /// The module phase `ctx+0x279`.
    pub phase: u8,
    /// Each seat's HP `+0x14C`.
    pub hp: [u16; 8],
    /// The cast's outcome has not been folded yet.
    pub owed: bool,
    /// The lines of text up: bit 0 the top banner, bit 1 the message bar.
    pub lines: u8,
    /// The module is keeping the combo total back from its hits
    /// (`BattleState::combo_cluster_held`).
    pub total_held: bool,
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

/// The summon band alone.
fn summon_state(s: u8) -> bool {
    (ActionState::SummonInvoke.as_byte()..=ActionState::SummonDone.as_byte()).contains(&s)
}

/// Where the picture is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Picture {
    #[default]
    Shown,
    /// Going black; the cast runs on at its own speed.
    Closing(u8),
    /// Ticks run undrawn.
    Undrawn(u16),
    /// Coming back.
    Opening(u8),
}

impl Picture {
    /// Come back from wherever it is.
    fn open(self) -> Self {
        match self {
            Self::Shown | Self::Opening(_) => self,
            Self::Undrawn(_) => Self::Opening(0),
            Self::Closing(n) => {
                let left =
                    u16::from(SKIP_OPEN_STEPS) * u16::from(n + 1) / u16::from(SKIP_CLOSE_STEPS);
                Self::Opening(SKIP_OPEN_STEPS.saturating_sub(left as u8))
            }
        }
    }

    /// One display step of coming back.
    fn opened(self) -> Self {
        match self {
            Self::Opening(n) if n + 1 < SKIP_OPEN_STEPS => Self::Opening(n + 1),
            Self::Opening(_) => Self::Shown,
            p => p,
        }
    }
}

/// What a tick brought that a player has to see.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct News {
    hit: bool,
    fell: bool,
    /// The outcome was folded: a hit, or a heal, status or verdict with no HP
    /// behind it.
    folded: bool,
    line: bool,
    /// A body the cast's effect covered is in view.
    body: bool,
    /// The total the hits were kept from is up.
    total: bool,
}

/// One cast under the controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Live {
    spell: u8,
    pacing: CastPacing,
    double: bool,
    /// The cast has outrun its voice line.
    outran: bool,
    /// The skip was pressed.
    skipping: bool,
    /// Ticks since the cast came under the controls.
    age: u16,
    phase: u8,
    /// Ticks the module has stood in `phase`.
    in_phase: u16,
    /// Ticks since the landing point, `None` ahead of it.
    landed: Option<u16>,
    /// The outcome has been seen, and the ticks of quiet since the last of
    /// it.
    quiet: Option<u16>,
    /// The quiet the last news needs before the cast may move on.
    read: u16,
    /// The module shows its victims' end ahead of the HP store
    /// ([`shown_point`]), so the store is no news.
    end_shown: bool,
    /// A felled seat's body is still to come into view.
    covered: bool,
    /// A seat fell during the skip, ahead of the landing point.
    early_fall: bool,
    /// The cast's fold is still to come and worth waiting for.
    waits: bool,
    closing: bool,
    seen: CastPaceView,
    /// Further ticks this display step has run.
    extra: u8,
}

/// What the sound does about a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastPaceSound {
    /// Fade the cast's voice line out as the picture goes.
    FadeVoice,
    /// The ticks go undrawn: stop the line and the cast's sounding effects,
    /// and key nothing until [`Self::Resume`].
    Silence,
    /// The picture is back: effects and lines sound again.
    Resume,
}

/// What the hint shows this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CastPaceHint {
    /// `0.0..=1.0`.
    pub alpha: f32,
    /// The skip is on offer.
    pub skip: bool,
    /// The cast is at double speed.
    pub double: bool,
}

/// The controller. Host state: it belongs to the session, not the world.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CastPace {
    enabled: bool,
    live: Option<Live>,
    /// Outlives the cast: a skip that ran to its end comes back on the turn
    /// after it.
    picture: Picture,
    swallowed: u16,
}

impl CastPace {
    /// Take or drop the controls (the option, or a host that must keep the
    /// clock: a multiplayer room, a scripted run). Dropping them mid-skip
    /// brings the picture back; returns what the sound owes for it.
    pub fn set_enabled(&mut self, on: bool) -> Option<CastPaceSound> {
        if on {
            self.enabled = true;
            return None;
        }
        let sound = self.undrawn().then_some(CastPaceSound::Resume);
        *self = Self::default();
        sound
    }

    /// A tick's fresh presses and held word, ahead of it. Only a press made
    /// while the cast is already under way counts: the one that confirmed
    /// the command came before it, and a button held from then makes no
    /// fresh press.
    pub fn press(&mut self, edge: u16, held: u16) -> Option<CastPaceSound> {
        self.swallowed &= held;
        let live = self.live.as_mut()?;
        let skip = edge & SKIP_BUTTON.mask();
        let speed = edge & SPEED_BUTTON.mask();
        if skip != 0 && (live.can_skip() || live.skipping) {
            self.swallowed |= skip;
            // A press ahead of the hit asks for nothing more: the double tap
            // of one skip must not pass the hit over.
            if !live.skipping && live.can_skip() {
                live.skipping = true;
                live.double = false;
                live.outran = true;
                if live.landed.is_none() {
                    self.picture = Picture::Closing(0);
                    return Some(CastPaceSound::FadeVoice);
                }
            } else if live.quiet.is_some() && self.picture == Picture::Shown {
                live.read = 0;
            }
            return None;
        }
        // In the closing states any other press is the fight's own: it cuts
        // the message that is up.
        if speed != 0 && !live.closing {
            self.swallowed |= speed;
            if self.picture == Picture::Shown {
                live.double = !live.double;
                live.outran |= live.double;
            }
        }
        None
    }

    /// The pad bits the world must not see: a press the controls took, until
    /// it is let go.
    pub fn swallowed(&self) -> u16 {
        self.swallowed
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
            let sound = if self.undrawn() {
                Some(CastPaceSound::Resume)
            } else {
                // A line plays at its own speed and has outrun the cast.
                l.outran.then_some(CastPaceSound::FadeVoice)
            };
            self.picture = self.picture.open();
            return (false, sound);
        }
        let Some(live) = self.live.as_mut() else {
            self.picture = self.picture.opened();
            if casting
                && let Some(spell) = v.spell
                && let Some(pacing) = cast_pacing(spell)
            {
                self.live = Some(Live::new(spell, pacing, v));
            }
            return (false, None);
        };
        let was_landed = live.landed.is_some();
        let news = live.observe(v);
        // Something to see while the picture is away: the landing point, a
        // fall, and past the landing point any hit or line.
        let stop = if was_landed {
            news.hit || news.fell || news.line || news.body || news.total
        } else {
            news.fell || live.landed.is_some()
        };
        match self.picture {
            Picture::Shown => {
                let due =
                    live.skipping && !live.waits && live.quiet.is_some_and(|q| q >= live.read);
                if due && !live.closing {
                    self.picture = Picture::Closing(0);
                    return (false, Some(CastPaceSound::FadeVoice));
                }
                let per_step = match (due, live.double) {
                    (true, _) => TAIL_TICKS_PER_STEP,
                    (_, true) => 2,
                    _ => 1,
                };
                live.extra = if live.extra + 1 < per_step {
                    live.extra + 1
                } else {
                    0
                };
                (live.extra != 0, None)
            }
            Picture::Closing(_) | Picture::Undrawn(_) if stop => {
                if live.landed.is_none() {
                    // A fall ahead of the landing point is read like any
                    // other. A capture-class module goes on striking and its
                    // landing is still to come; a summon is done with its
                    // victim, and the rest goes by.
                    live.quiet = Some(0);
                    live.read = FALL_READ_TICKS;
                    if v.action_state.is_some_and(summon_state) {
                        live.landed = Some(0);
                        live.early_fall = true;
                    }
                }
                self.picture = self.picture.open();
                (false, Some(CastPaceSound::Resume))
            }
            Picture::Closing(n) if n + 1 < SKIP_CLOSE_STEPS => {
                self.picture = Picture::Closing(n + 1);
                (false, None)
            }
            Picture::Closing(_) => {
                self.picture = Picture::Undrawn(0);
                (in_budget, Some(CastPaceSound::Silence))
            }
            Picture::Undrawn(n) if n >= SKIP_MAX_TICKS => {
                live.skipping = false;
                self.picture = self.picture.open();
                (false, Some(CastPaceSound::Resume))
            }
            Picture::Undrawn(n) => {
                self.picture = Picture::Undrawn(n + 1);
                (in_budget, None)
            }
            Picture::Opening(_) => {
                self.picture = self.picture.opened();
                (false, None)
            }
        }
    }

    /// How black the picture is, `0.0..=1.0`: `1.0` while ticks go undrawn.
    pub fn curtain(&self) -> f32 {
        match self.picture {
            Picture::Shown => 0.0,
            Picture::Closing(n) => f32::from(n) / f32::from(SKIP_CLOSE_STEPS),
            Picture::Undrawn(_) => 1.0,
            Picture::Opening(n) => 1.0 - f32::from(n) / f32::from(SKIP_OPEN_STEPS),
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

    /// Whether a skip pressed now would do something.
    pub fn can_skip(&self) -> bool {
        self.picture == Picture::Shown && self.live.is_some_and(|l| l.can_skip())
    }

    /// Whether ticks are going undrawn.
    pub fn undrawn(&self) -> bool {
        matches!(self.picture, Picture::Undrawn(_))
    }

    /// The hint, while it shows: at the cast's start, and for as long as the
    /// cast runs at double speed.
    pub fn hint(&self) -> Option<CastPaceHint> {
        let l = self.live.as_ref()?;
        if self.picture != Picture::Shown {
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
            outran: false,
            skipping: false,
            age: 0,
            phase: v.phase,
            in_phase: 0,
            landed: None,
            quiet: None,
            read: RESULT_READ_TICKS,
            end_shown: false,
            covered: false,
            early_fall: false,
            waits: true,
            closing: false,
            seen: *v,
            extra: 0,
        }
    }

    /// Ahead of the landing point the skip goes there; past it, it trims the
    /// aftermath, and a further press cuts short what is being read.
    fn can_skip(&self) -> bool {
        if self.skipping {
            self.quiet.is_some_and(|q| q < self.read)
        } else {
            self.landed.is_some() || matches!(self.pacing, CastPacing::Skippable(_))
        }
    }

    /// The module has stood `after` ticks in `arm`, or has just left it.
    fn reached(&self, p: SkipPoint, left: Option<u8>) -> bool {
        (self.phase == p.arm && self.in_phase >= p.after) || left == Some(p.arm)
    }

    /// Follow the module to its landing point and the outcome past it.
    fn observe(&mut self, v: &CastPaceView) -> News {
        self.age = self.age.saturating_add(1);
        let is = |s: ActionState| v.action_state == Some(s.as_byte());
        self.closing = v.action_state.is_some_and(closing_state);
        let left = (v.phase != self.phase).then_some(self.phase);
        if left.is_some() {
            self.phase = v.phase;
            self.in_phase = 0;
        } else {
            self.in_phase = self.in_phase.saturating_add(1);
        }
        let pairs = || v.hp.iter().zip(&self.seen.hp);
        let mut news = News {
            hit: pairs().any(|(n, o)| n != o),
            fell: pairs().any(|(n, o)| *n == 0 && *o != 0),
            folded: self.seen.owed && !v.owed,
            line: v.lines & !self.seen.lines != 0,
            body: false,
            total: self.seen.total_held && !v.total_held && self.quiet.is_some(),
        };
        self.seen = *v;
        // The phase byte keeps the last cast's value until this one's module
        // opens, so only the states the module runs in are read.
        let module_runs = is(ActionState::SummonSustain)
            || is(ActionState::SummonReturn)
            || is(ActionState::MagicCapturePhase2);
        // Past the module altogether: nothing is left to skip to.
        let module_over = self.closing
            || is(ActionState::SummonVerifyAlive)
            || is(ActionState::SummonDone)
            || is(ActionState::MagicCaptureFinalize);
        let at_point = match self.pacing {
            CastPacing::Skippable(p) => module_runs && self.reached(p, left),
            CastPacing::SpeedOnly => news.folded,
        };
        self.landed = match self.landed {
            Some(n) => Some(n.saturating_add(1)),
            None => (at_point || module_over).then_some(0),
        };
        if let Some(p) = shown_point(self.spell)
            && !self.end_shown
            && module_runs
            && self.reached(p, left)
        {
            self.end_shown = true;
            news.folded = true;
        } else if self.end_shown {
            (news.hit, news.fell, news.folded) = (false, false, false);
        }
        // A summon's HP moves with its fold, behind the numerals. A capture-
        // class module stores each hit as it lands and folds on its way out.
        let summon = v.action_state.is_some_and(summon_state);
        self.waits = v.owed && summon && !self.early_fall && !self.end_shown;
        let Some(since) = self.landed else {
            // An early fall being read.
            self.quiet = self.quiet.map(|q| q.saturating_add(1));
            return news;
        };
        if since == 0 {
            self.quiet = self.quiet.filter(|_| self.early_fall);
        }
        if let Some(p) = fall_point(self.spell) {
            self.covered |= news.fell;
            if self.covered && self.reached(p, left) {
                self.covered = false;
                news.body = true;
            }
        }
        if news.hit || news.folded || news.line || news.body || news.total {
            let read = match news {
                News { line: true, .. } => MESSAGE_READ_TICKS,
                News { body: true, .. } => LATE_FALL_READ_TICKS,
                News { fell: true, .. } if self.covered => COVERED_BLOW_READ_TICKS,
                News { fell: false, .. } if v.total_held => COVERED_BLOW_READ_TICKS,
                News { fell: true, .. } => FALL_READ_TICKS,
                _ => RESULT_READ_TICKS,
            };
            // What the last news still needs is not cut by the next.
            let left = self.quiet.map_or(0, |q| self.read.saturating_sub(q));
            self.read = read.max(left);
            self.quiet = Some(0);
        } else if let Some(q) = self.quiet.as_mut() {
            *q = q.saturating_add(1);
        } else if since >= SKIP_LEAD_VSYNCS && !self.waits || self.closing {
            // A cast with no outcome of its own to see, or blows on a seat
            // that has fallen already.
            self.quiet = Some(0);
            self.read = if v.total_held {
                COVERED_BLOW_READ_TICKS
            } else {
                RESULT_READ_TICKS
            };
        }
        news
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
            hp: [100, 0, 0, 100, 0, 0, 0, 0],
            owed: true,
            lines: 0,
            total_held: false,
        }
    }

    /// One display step: a press, its tick, and every further tick `view`
    /// hands over. Returns the ticks run.
    fn step(p: &mut CastPace, edge: u16, mut view: impl FnMut(u32) -> CastPaceView) -> u32 {
        p.press(edge, edge);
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
        p.press(0, 0);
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
        assert!(!p.can_skip(), "the hit comes first");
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
        p.press(SKIP, SKIP);
        for _ in 0..SKIP_CLOSE_STEPS {
            p.ticked(&at(ActionState::SummonReturn, 5), false);
        }
        assert!(p.undrawn());
        for _ in 0..50 {
            p.press(SPEED | SKIP, SPEED | SKIP);
            let (again, _) = p.ticked(&at(ActionState::SummonReturn, 5), false);
            assert!(!again && p.undrawn() && p.curtain() == 1.0);
        }
    }

    /// A seat that falls brings the picture back; once it has been read the
    /// skip goes on by itself.
    #[test]
    fn a_fall_is_never_passed_over() {
        let mut p = live();
        p.press(SKIP, SKIP);
        for _ in 0..SKIP_CLOSE_STEPS {
            p.ticked(&at(ActionState::SummonReturn, 5), false);
        }
        let fell = CastPaceView {
            hp: [100, 0, 0, 0, 0, 0, 0, 0],
            ..at(ActionState::SummonReturn, 5)
        };
        assert_eq!(p.ticked(&fell, true), (false, Some(CastPaceSound::Resume)));
        let mut shown = 0;
        while !p.undrawn() && shown < 1000 {
            p.press(0, 0);
            p.ticked(&fell, false);
            shown += 1;
        }
        assert!((FALL_READ_TICKS..FALL_READ_TICKS + 20).contains(&shown));
    }

    /// A cast that never reaches its point cannot hold the screen black.
    #[test]
    fn a_stuck_cast_gives_the_picture_back() {
        let mut p = live();
        p.press(SKIP, SKIP);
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

    /// A skipped cast past its landing point: the hit plays, its total is
    /// read, the rest goes undrawn, a line it raises is shown and read, and
    /// the closing stage runs fast.
    #[test]
    fn the_aftermath_is_trimmed_around_what_must_be_read() {
        let mut p = live();
        let before = at(ActionState::SummonReturn, 13);
        let hit = CastPaceView {
            hp: [100, 0, 0, 60, 0, 0, 0, 0],
            owed: false,
            ..before
        };
        let line = CastPaceView {
            lines: 1,
            ..CastPaceView {
                action_state: Some(ActionState::DoneFadeDown.as_byte()),
                ..hit
            }
        };
        let n = step(&mut p, SKIP, |_| before);
        assert_eq!(n, 1);
        for _ in 0..40 {
            step(&mut p, 0, |_| before);
        }
        assert_eq!(p.curtain(), 0.0, "landed and back, the hit still owed");
        assert!(!p.can_skip());
        step(&mut p, SKIP, |_| before);
        assert_eq!(p.curtain(), 0.0, "a double tap passes no hit over");
        let mut read = 0;
        while p.curtain() == 0.0 {
            assert_eq!(step(&mut p, 0, |_| hit), 1);
            read += 1;
        }
        assert!((RESULT_READ_TICKS..RESULT_READ_TICKS + 4).contains(&(read as u16)));
        for _ in 1..SKIP_CLOSE_STEPS {
            step(&mut p, 0, |n| if n < 30 { hit } else { line });
        }
        assert_eq!(
            (p.curtain(), p.undrawn()),
            (1.0, false),
            "back for the line"
        );
        let mut shown = 0;
        while step(&mut p, 0, |_| line) == 1 {
            shown += 1;
        }
        assert!(shown >= u32::from(MESSAGE_READ_TICKS) - 2);
        assert_eq!(step(&mut p, 0, |_| line), u32::from(TAIL_TICKS_PER_STEP));
    }

    /// A total the module keeps back brings the picture back when it comes
    /// up, and is read.
    #[test]
    fn a_total_kept_back_is_shown() {
        let mut p = live();
        let before = CastPaceView {
            total_held: true,
            ..at(ActionState::SummonReturn, 13)
        };
        let hit = CastPaceView {
            hp: [100, 0, 0, 60, 0, 0, 0, 0],
            owed: false,
            ..before
        };
        let up = CastPaceView {
            total_held: false,
            ..hit
        };
        step(&mut p, SKIP, |_| before);
        for _ in 0..40 {
            step(&mut p, 0, |_| before);
        }
        let mut shown = 0;
        while p.curtain() == 0.0 {
            step(&mut p, 0, |_| hit);
            shown += 1;
        }
        assert!((COVERED_BLOW_READ_TICKS..RESULT_READ_TICKS).contains(&shown));
        for _ in 0..SKIP_CLOSE_STEPS {
            step(&mut p, 0, |n| if n < 30 { hit } else { up });
        }
        assert!(!p.undrawn());
        let mut shown = 0;
        while !p.undrawn() && shown < 500 {
            p.press(0, 0);
            p.ticked(&up, false);
            shown += 1;
        }
        assert!(shown >= RESULT_READ_TICKS);
    }

    /// A second press cuts the reading short.
    #[test]
    fn a_second_press_ends_the_aftermath() {
        let mut p = live();
        let before = at(ActionState::SummonReturn, 13);
        let hit = CastPaceView {
            hp: [100, 0, 0, 60, 0, 0, 0, 0],
            owed: false,
            ..before
        };
        step(&mut p, SKIP, |_| before);
        for _ in 0..40 {
            step(&mut p, 0, |_| before);
        }
        step(&mut p, 0, |_| hit);
        assert!(p.can_skip());
        step(&mut p, SKIP, |_| hit);
        step(&mut p, 0, |_| hit);
        assert!(p.curtain() > 0.0);
        // The turn after it opens from black.
        for _ in 1..SKIP_CLOSE_STEPS {
            step(&mut p, 0, |n| {
                if n < 5 {
                    hit
                } else {
                    at(ActionState::Begin, 0xFF)
                }
            });
        }
        assert!(!p.active() && !p.undrawn() && p.curtain() > 0.0);
        for _ in 0..SKIP_OPEN_STEPS {
            step(&mut p, 0, |_| at(ActionState::Begin, 0xFF));
        }
        assert_eq!(p.curtain(), 0.0);
    }

    /// The world never sees a press the controls took, however long it is
    /// held; one they did not take is the world's.
    #[test]
    fn a_taken_press_is_hidden_until_it_is_let_go() {
        let mut p = live();
        p.press(SKIP, SKIP);
        assert_eq!(p.swallowed(), SKIP);
        p.press(0, SKIP);
        assert_eq!(p.swallowed(), SKIP);
        p.press(0, 0);
        assert_eq!(p.swallowed(), 0);
        let mut idle = CastPace::default();
        idle.set_enabled(true);
        idle.press(SKIP | SPEED, SKIP | SPEED);
        assert_eq!(idle.swallowed(), 0);
    }
}
