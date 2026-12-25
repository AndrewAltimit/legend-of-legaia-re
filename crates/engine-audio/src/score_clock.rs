//! How the score keeps step with the game.
//!
//! Retail clocks both off one vsync. A host has two clocks: the sequencer
//! runs on the output device's samples, the game on display frames, and the
//! two part. A display that is not quite 60 Hz runs the game at its own pace
//! (`frame_step::SimStepper`'s display lock: 59 Hz plays it 1.7 % slow), a
//! frame that blocks costs the game the time and the device none, and two
//! crystals never agree over an hour. A dance lesson, whose beats count game
//! ticks, then drifts off its own song.
//!
//! The host reports the ticks of every display frame
//! ([`crate::AudioSink::follow_game`]). [`ScoreClock`] keeps how far the score
//! stands ahead of them since it started, smoothed over the frames' and the
//! device blocks' grain, and past [`SLACK_SECS`] moves the sequencer's tempo by
//! as much as closes the distance, at most [`MAX_RATE`]. Only the sequencer's
//! clock moves: the voices, their pitch and the CD clips play on at the
//! device's rate. Inside the slack every sample ticks the sequencer once, so a
//! steady 60 Hz host plays the same samples as a host that reports nothing.
//!
//! With `hold` a host whose frames stop for [`STALL_SECS`] has the whole mix
//! wait for the next one, instead of playing on over a frozen picture.

use crate::SPU_INTERNAL_RATE;

/// How far the score may stand off the game before its tempo moves: more
/// than a device block or a frame's four ticks swing it by.
pub const SLACK_SECS: f64 = 0.03;
/// The most the tempo moves by, as a share.
pub const MAX_RATE: f64 = 0.03;
/// Without a display frame for this long the mix waits for the next.
pub const STALL_SECS: f64 = 0.5;
/// The distance kept at most. A host too slow for the game (under 15 frames
/// a second) loses more than [`MAX_RATE`] can follow, and the score must not
/// be paying that back minutes later.
const MAX_LEAD_SECS: f64 = 1.0;
/// Time constant of the smoothing.
const SMOOTH_SECS: f64 = 0.5;
/// Output frames over which a stalled mix fades out, and back in.
const FADE_FRAMES: f32 = 256.0;

const RATE: f64 = SPU_INTERNAL_RATE as f64;

/// The score's distance to the game ([module docs](self)). A new one follows
/// nothing.
#[derive(Debug, Clone)]
pub struct ScoreClock {
    following: bool,
    hold: bool,
    /// Samples the sequencer has run past the game's ticks.
    lead: f64,
    smoothed: f64,
    /// Share of the samples the sequencer sits out (negative: runs twice).
    rate: f64,
    slip: f64,
    /// Samples mixed since the last display frame.
    since_frame: u32,
    gain: f32,
}

impl Default for ScoreClock {
    fn default() -> Self {
        Self {
            following: false,
            hold: false,
            lead: 0.0,
            smoothed: 0.0,
            rate: 0.0,
            slip: 0.0,
            since_frame: 0,
            gain: 1.0,
        }
    }
}

impl ScoreClock {
    /// A display frame ran `ticks` ticks of `1 / hz` seconds. `hold`: the mix
    /// waits when no further frame comes.
    pub fn frame(&mut self, ticks: u32, hz: u32, hold: bool) {
        self.since_frame = 0;
        self.hold = hold;
        if !std::mem::replace(&mut self.following, true) {
            return;
        }
        let most = MAX_LEAD_SECS * RATE;
        let game_secs = f64::from(ticks) / f64::from(hz);
        self.lead = (self.lead - game_secs * RATE).clamp(-most, most);
        // Weighed by game time, not by what was mixed since: a device taking
        // 50 ms at once would only ever be looked at right behind a block.
        self.smoothed += (self.lead - self.smoothed) * (game_secs / SMOOTH_SECS).min(1.0);
        let off = self.smoothed / RATE;
        self.rate = (off.abs() - SLACK_SECS).clamp(0.0, MAX_RATE).copysign(off);
        if self.rate == 0.0 {
            self.slip = 0.0;
        }
    }

    /// The host runs no game for now (a paused page): the score plays on at
    /// its own tempo, and its distance stands.
    pub fn let_go(&mut self) {
        self.following = false;
        self.since_frame = 0;
        self.rate = 0.0;
        self.slip = 0.0;
    }

    /// A score starts on the game's present tick.
    pub fn restart(&mut self) {
        self.lead = 0.0;
        self.smoothed = 0.0;
        self.rate = 0.0;
        self.slip = 0.0;
    }

    /// One SPU sample: how many the sequencer runs in it.
    pub fn sample(&mut self) -> u32 {
        if !self.following {
            return 1;
        }
        self.since_frame = self.since_frame.saturating_add(1);
        let mut run = 1;
        if self.rate != 0.0 {
            self.slip += self.rate;
            if self.slip >= 1.0 {
                self.slip -= 1.0;
                run = 0;
            } else if self.slip <= -1.0 {
                self.slip += 1.0;
                run = 2;
            }
        }
        self.lead += f64::from(run);
        run
    }

    /// One output frame's gain, or `None` while the mix stands still for a
    /// host that draws no frame.
    pub fn gain(&mut self) -> Option<f32> {
        let stalled =
            self.following && self.hold && f64::from(self.since_frame) >= STALL_SECS * RATE;
        if stalled {
            self.gain = (self.gain - 1.0 / FADE_FRAMES).max(0.0);
            (self.gain > 0.0).then_some(self.gain)
        } else {
            self.gain = (self.gain + 1.0 / FADE_FRAMES).min(1.0);
            Some(self.gain)
        }
    }

    /// How far the score stands ahead of the game, seconds.
    pub fn lead_secs(&self) -> f64 {
        self.lead / RATE
    }

    /// The tempo's present change, as a share (positive: slower).
    pub fn rate(&self) -> f64 {
        self.rate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mix `secs` of a host drawing `hz` frames a second whose every frame
    /// runs `ticks(frame)` ticks; the largest lead over the second half.
    fn run(c: &mut ScoreClock, secs: f64, hz: f64, mut ticks: impl FnMut(u32) -> u32) -> f64 {
        let (mut due, mut worst) = (0.0, 0.0f64);
        let frames = (secs * hz) as u32;
        for f in 0..frames {
            c.frame(ticks(f), 60, true);
            due += RATE / hz;
            while due >= 1.0 {
                due -= 1.0;
                c.sample();
            }
            if f > frames / 2 {
                worst = worst.max(c.lead_secs().abs());
            }
        }
        worst
    }

    #[test]
    fn a_steady_host_and_a_silent_one_tick_every_sample() {
        let mut c = ScoreClock::default();
        assert!((0..100_000).all(|_| c.sample() == 1 && c.gain() == Some(1.0)));
        c.frame(1, 60, true);
        for _ in 0..3600 {
            assert!((0..735).all(|_| c.sample() == 1));
            c.frame(1, 60, true);
        }
        assert_eq!(c.rate(), 0.0);
    }

    /// Ten minutes on a display the lock runs one tick a frame on.
    #[test]
    fn a_score_stays_with_the_game_on_59_and_61_hz() {
        for hz in [59.0, 59.94, 60.06, 61.0] {
            let worst = run(&mut ScoreClock::default(), 600.0, hz, |_| 1);
            assert!(worst < 0.07, "{hz} Hz: {worst}");
        }
    }

    /// The device hands blocks over, not samples.
    #[test]
    fn a_coarse_device_block_moves_no_tempo() {
        let mut c = ScoreClock::default();
        for f in 0..3600u32 {
            c.frame(1, 60, true);
            if f % 3 == 0 {
                (0..735 * 3).for_each(|_| assert_eq!(c.sample(), 1));
            }
        }
    }

    #[test]
    fn a_stall_holds_the_mix_and_what_is_left_is_paid_back() {
        let mut c = ScoreClock::default();
        run(&mut c, 2.0, 60.0, |_| 1);
        let mut mixed = 0;
        for _ in 0..5 * SPU_INTERNAL_RATE {
            if c.gain().is_some() {
                c.sample();
                mixed += 1;
            }
        }
        // Half a second since the last frame, and the fade.
        assert!((21_300..22_400).contains(&mixed), "{mixed}");
        assert_eq!(c.gain(), None);
        c.frame(4, 60, true);
        assert!(c.gain().is_some_and(|g| g < 0.1), "it fades back in");
        assert!((0.4..0.55).contains(&c.lead_secs()), "{}", c.lead_secs());
        run(&mut c, 40.0, 60.0, |_| 1);
        assert!(c.lead_secs() < 0.05, "{}", c.lead_secs());
    }

    /// A host that cannot keep up loses the score, but not for long after.
    #[test]
    fn a_slow_host_leaves_no_debt() {
        let mut c = ScoreClock::default();
        run(&mut c, 120.0, 8.0, |_| 4);
        assert!(c.lead_secs() > 0.8);
        run(&mut c, 45.0, 60.0, |_| 1);
        assert!(c.lead_secs() < 0.05, "{}", c.lead_secs());
    }

    #[test]
    fn a_paused_host_neither_holds_nor_counts() {
        let mut c = ScoreClock::default();
        c.frame(1, 60, true);
        c.let_go();
        assert!((0..100_000).all(|_| c.sample() == 1 && c.gain() == Some(1.0)));
        c.frame(4, 60, true);
        assert_eq!(c.lead_secs(), 0.0);
    }
}
