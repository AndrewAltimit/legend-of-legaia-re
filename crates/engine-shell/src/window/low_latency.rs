//! *Low latency*: how many finished pictures wait for the display.
//!
//! With one, a press is shown a refresh sooner than with two. The processor
//! and the graphics card then no longer work on two frames at once, so a frame
//! misses its refresh when their times together do not fit one. *Auto* starts
//! with two, takes one when a second and a half of frames leave the room for
//! it, and keeps it while they do.
//!
//! [`FrameQueue`] decides from two readings of a frame: its distance from the
//! one before, against the time a frame has, and the time from its start until
//! the graphics card was done with it. The second one shows how close a
//! frame is to missing before any does. It is read by waiting for the graphics
//! card ahead of the wait for the display's next picture. With one picture
//! queued the display's wait ends later anyway. With two the wait would cost
//! the overlap, so there a few single frames are measured, and only when the
//! decision is due to be looked at again.
//!
//! The change needs the surface configured anew, which can cost a picture.
//! After each return to two the next look waits twice as long, unless a setting
//! changes first.

use super::*;
use legaia_engine_menus::options::LowLatency;
use std::time::{Duration, Instant};

/// A gap this many times a frame's time has missed a refresh.
const LATE: f32 = 1.5;
/// A gap this long is a load or a hidden window and no frame's.
const STALL_MS: f32 = 250.0;
/// Frames after an interruption or a change that are not counted.
const SETTLE_MS: f32 = 250.0;
/// How far back the frames are judged.
const WINDOW_MS: f32 = 1000.0;
/// Late frames in the window that end one picture: at least this many, and
/// this share of the frames there are.
const LATE_FRAMES: usize = 4;
const LATE_SHARE: f32 = 0.04;
/// A frame that takes more of its time than this is heavy, and a quarter of
/// the frames heavy over half the window ends one picture before any is late.
const HEAVY: f32 = 0.7;
const HEAVY_SHARE: f32 = 0.25;
/// What a frame may take for one picture to be tried again.
const LIGHT: f32 = 0.6;
/// The wait before one picture is tried again, doubled each time it did not
/// hold.
const REST_MS: f32 = 60_000.0;
const REST_MOST_MS: f32 = 32.0 * REST_MS;
/// One picture that held this long starts the waits over.
const HELD_MS: f32 = 600_000.0;
/// The frames measured before one picture is tried, how many of them may take
/// more, and the time between two.
const PROBES: u32 = 12;
const PROBES_HEAVY: u32 = 2;
const PROBE_EVERY_MS: f32 = 125.0;

/// One frame, as [`FrameQueue`] sees it.
#[derive(Debug, Clone, Copy)]
struct Frame {
    /// From the start of the one before.
    gap_ms: f32,
    /// From its start until the graphics card was done; `None` unmeasured.
    work_ms: Option<f32>,
    /// An ordinary frame of the game: no load, no pause, no shader build.
    counts: bool,
}

/// How many pictures *Auto* queues. No clock and no window in it.
#[derive(Debug)]
struct FrameQueue {
    two: bool,
    settle_ms: f32,
    /// The window's frames: gap, late, heavy.
    recent: std::collections::VecDeque<(f32, bool, bool)>,
    recent_ms: f32,
    /// With one: how long it has held. With two: how long until the next look.
    timer_ms: f32,
    rest_ms: f32,
    probe_ms: f32,
    probed: u32,
    probed_heavy: u32,
}

impl Default for FrameQueue {
    fn default() -> Self {
        Self {
            two: true,
            settle_ms: SETTLE_MS,
            recent: Default::default(),
            recent_ms: 0.0,
            timer_ms: 0.0,
            rest_ms: REST_MS,
            probe_ms: 0.0,
            probed: 0,
            probed_heavy: 0,
        }
    }
}

impl FrameQueue {
    fn pictures(&self) -> u32 {
        if self.two { 2 } else { 1 }
    }

    /// Whether the coming frame's work is to be measured.
    fn wants_work(&self) -> bool {
        !self.two || (self.timer_ms <= 0.0 && self.probe_ms <= 0.0)
    }

    /// The frames so far say nothing of the next ones.
    fn interrupted(&mut self) {
        self.recent.clear();
        self.recent_ms = 0.0;
        self.settle_ms = SETTLE_MS;
        self.probed = 0;
        self.probed_heavy = 0;
    }

    /// What a frame costs has changed for good: do not sit out the wait.
    fn look_again(&mut self) {
        self.interrupted();
        if self.two {
            self.timer_ms = 0.0;
        }
    }

    fn turn(&mut self, two: bool) {
        self.interrupted();
        self.two = two;
        self.timer_ms = if two { self.rest_ms } else { 0.0 };
    }

    /// Take in a frame that had `time_ms` to be drawn in. Whether the number
    /// of pictures changed.
    fn sample(&mut self, frame: Frame, time_ms: f32) -> bool {
        if !frame.counts || !(0.0..STALL_MS).contains(&frame.gap_ms) {
            self.interrupted();
            return false;
        }
        if self.settle_ms > 0.0 {
            self.settle_ms -= frame.gap_ms;
            return false;
        }
        let late = frame.gap_ms > time_ms * LATE;
        let over = |share: f32| frame.work_ms.is_some_and(|w| w > time_ms * share);
        self.recent.push_back((frame.gap_ms, late, over(HEAVY)));
        self.recent_ms += frame.gap_ms;
        while self.recent_ms > WINDOW_MS {
            let Some((gap, ..)) = self.recent.pop_front() else {
                break;
            };
            self.recent_ms -= gap;
        }
        let part = |share: f32| (self.recent.len() as f32 * share) as usize;
        let lates = self.recent.iter().filter(|f| f.1).count();
        let falls_behind = lates >= LATE_FRAMES.max(part(LATE_SHARE));
        if !self.two {
            self.timer_ms += frame.gap_ms;
            let heavy = self.recent.iter().filter(|f| f.2).count();
            let full = self.recent_ms > WINDOW_MS / 2.0 && heavy > part(HEAVY_SHARE);
            if !falls_behind && !full {
                return false;
            }
            if self.timer_ms > HELD_MS {
                self.rest_ms = REST_MS;
            }
            self.turn(true);
            self.rest_ms = (self.rest_ms * 2.0).min(REST_MOST_MS);
            return true;
        }
        self.timer_ms -= frame.gap_ms;
        self.probe_ms -= frame.gap_ms;
        if frame.work_ms.is_some() {
            self.probe_ms = PROBE_EVERY_MS;
            self.probed += 1;
            self.probed_heavy += u32::from(over(LIGHT));
        }
        if self.timer_ms > 0.0 {
            return false;
        }
        if falls_behind || self.probed_heavy > PROBES_HEAVY {
            // Not now; another look a while later.
            self.turn(true);
            return false;
        }
        if self.probed < PROBES {
            return false;
        }
        self.turn(false);
        true
    }
}

/// The window's [`FrameQueue`] and what it needs between two frames.
#[derive(Default)]
pub(in crate::window) struct LowLatencyState {
    queue: FrameQueue,
    began: Option<Instant>,
    last: Option<Instant>,
    work: Option<Duration>,
}

impl LowLatencyState {
    pub(in crate::window) fn frame_began(&mut self, at: Instant) {
        self.began = Some(at);
        self.work = None;
    }

    /// The window was resized: the frames around it are not the game's.
    pub(in crate::window) fn interrupted(&mut self) {
        self.queue.interrupted();
    }

    /// The player changed a setting or *Automatic quality* took a step: the
    /// next frames are measured, however long the wait still was.
    pub(in crate::window) fn look_again(&mut self) {
        self.queue.look_again();
    }
}

impl PlayWindowApp {
    /// The row's value, or the launch flag's over it.
    fn low_latency_choice(&self) -> LowLatency {
        (self.window_launch.low_latency).unwrap_or(self.options_state.low_latency)
    }

    /// Whether *Auto* judges this window. A capture and a benchmark keep two
    /// pictures, so that their figures stay comparable; without the display's
    /// rate there is nothing to measure against.
    fn latency_judged(&self) -> bool {
        self.low_latency_choice() == LowLatency::Auto
            && !self.scripted_run()
            && !legaia_engine_render::profile::enabled()
            && !legaia_engine_render::profile::no_vsync()
            && self.display_hz().is_some()
    }

    /// Whether the frame says how much time a frame of the game takes.
    fn latency_counts(&self) -> bool {
        let r = self.win.renderer.as_ref();
        self.ordinary_frame() && !self.window_minimized() && r.is_some_and(|r| !r.warming_up())
    }

    /// The frame is presented and the display's next picture not yet asked
    /// for: wait for the graphics card where [`FrameQueue`] wants the time.
    pub(in crate::window) fn measure_frame_work(&mut self) {
        if !self.low_latency.queue.wants_work() || !self.latency_judged() || !self.latency_counts()
        {
            return;
        }
        if let (Some(r), Some(began)) = (self.win.renderer.as_ref(), self.low_latency.began) {
            r.finish_frame();
            self.low_latency.work = Some(began.elapsed());
        }
    }

    /// One redraw that began at `began` and has just returned.
    pub(in crate::window) fn sample_latency(&mut self, began: Instant) {
        let last = self.low_latency.last.replace(began);
        let judged = self.latency_judged();
        let pictures = if judged {
            let counts = self.latency_counts();
            let ms = |d: Duration| d.as_secs_f32() * 1e3;
            if let (Some(last), Some(hz)) = (last, self.frame_hz()) {
                let frame = Frame {
                    gap_ms: ms(began - last),
                    work_ms: self.low_latency.work.map(ms),
                    counts,
                };
                if self.low_latency.queue.sample(frame, 1e3 / hz) {
                    self.quality_settles();
                    log::info!(
                        "play-window: low latency {}",
                        if self.low_latency.queue.two {
                            "off: a frame needs more of a refresh"
                        } else {
                            "on"
                        }
                    );
                }
            }
            self.low_latency.queue.pictures()
        } else {
            // Chosen again, *Auto* starts over.
            self.low_latency.queue = FrameQueue::default();
            match self.low_latency_choice() {
                LowLatency::On if !self.scripted_run() => 1,
                _ => 2,
            }
        };
        if let Some(r) = self.win.renderer.as_mut() {
            r.set_frame_latency(pictures);
        }
    }

    /// The window has a renderer and shows nothing yet: the row's fixed
    /// choice costs nothing now.
    pub(in crate::window) fn open_with_latency(&mut self) {
        let on = self.low_latency_choice() == LowLatency::On && !self.scripted_run();
        if let Some(r) = self.win.renderer.as_mut().filter(|_| on) {
            r.set_frame_latency(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_render_kernels::quality_ladder::{LadderConfig, QualityLadder, miss_ms_for};

    /// `ms` of frames a display of `hz` shows, by the time the processor
    /// (`own`) and the graphics card (`card`) need for each: how often the
    /// number of pictures changed.
    struct Game {
        queue: FrameQueue,
        hz: f32,
        at: f32,
        changes: Vec<f32>,
        late: usize,
        /// Work the display has not caught up with, with two pictures.
        behind: f32,
    }

    impl Game {
        fn new(hz: f32) -> Self {
            Self {
                queue: FrameQueue::default(),
                hz,
                at: 0.0,
                changes: Vec::new(),
                late: 0,
                behind: 0.0,
            }
        }

        /// One frame; its gap.
        fn drawn(&mut self, own: f32, card: f32) -> f32 {
            let period = 1e3 / self.hz;
            let work = own + card;
            let gap = if self.queue.two {
                // The spare picture takes up what one frame runs over.
                self.behind = (self.behind + own.max(card) - period).max(0.0);
                if self.behind > period {
                    self.behind -= period;
                    period * 2.0
                } else {
                    period
                }
            } else {
                self.behind = 0.0;
                period * (work / period).ceil().max(1.0)
            };
            self.push(gap, work, true);
            gap
        }

        fn push(&mut self, gap: f32, work: f32, counts: bool) {
            self.at += gap;
            let period = 1e3 / self.hz;
            self.late += usize::from(gap > period * LATE);
            let frame = Frame {
                gap_ms: gap,
                work_ms: self.queue.wants_work().then_some(work),
                counts,
            };
            if self.queue.sample(frame, period) {
                self.changes.push(self.at);
            }
        }

        fn run(&mut self, ms: f32, own: f32, card: impl Fn(u32) -> f32) {
            let end = self.at + ms;
            for i in 0.. {
                if self.at >= end {
                    break;
                }
                self.drawn(own, card(i));
            }
        }
    }

    const HOUR: f32 = 3_600_000.0;

    #[test]
    fn a_light_game_has_one_picture_after_two_seconds_and_keeps_it() {
        for hz in [60.0, 144.0, 240.0] {
            let mut g = Game::new(hz);
            // A hitch now and then: two late frames in ten seconds.
            g.run(HOUR / 6.0, 0.5, |i| if i % 700 < 2 { 20.0 } else { 1.0 });
            assert_eq!(g.changes.len(), 1, "{hz}");
            assert!(
                !g.queue.two && g.changes[0] < 2000.0,
                "{hz} {:?}",
                g.changes
            );
        }
    }

    /// A game that has been light: with one picture.
    fn light(hz: f32) -> Game {
        let mut g = Game::new(hz);
        g.run(3000.0, 0.5, |_| 1.0);
        assert!(!g.queue.two);
        (g.at, g.late, g.changes) = (0.0, 0, Vec::new());
        g
    }

    #[test]
    fn a_loaded_game_has_two_pictures_within_a_second() {
        for (hz, card) in [(60.0, 12.0), (60.0, 17.0), (144.0, 5.0), (144.0, 12.0)] {
            let mut g = light(hz);
            g.run(10_000.0, 1.5, |_| card);
            assert_eq!(g.changes.len(), 1, "{hz} {card}");
            assert!(g.changes[0] < 1000.0, "{hz} {card}: {:?}", g.changes);
        }
        // Heavy and not yet late: it goes before a refresh is missed.
        let mut g = light(60.0);
        g.run(10_000.0, 1.5, |_| 12.0);
        assert_eq!((g.changes.len(), g.late), (1, 0));
    }

    /// Frames that are now over and now under what one refresh holds.
    #[test]
    fn a_borderline_game_settles_on_two_and_is_looked_at_ever_more_rarely() {
        let mut g = light(60.0);
        // Light for five seconds, heavy for five.
        let card = |i: u32| if i % 600 < 300 { 2.0 } else { 14.0 };
        g.run(HOUR * 2.0, 1.5, card);
        assert!(g.changes.len() < 16, "{:?}", g.changes);
        let to_one: Vec<f32> = g.changes.iter().copied().skip(1).step_by(2).collect();
        for w in to_one.windows(2) {
            assert!(w[1] - w[0] >= REST_MS, "{to_one:?}");
        }
        assert!(to_one[0] - g.changes[0] >= REST_MS);
    }

    #[test]
    fn a_game_that_is_heavy_from_the_start_is_never_given_one() {
        let mut g = Game::new(60.0);
        g.run(HOUR, 1.5, |_| 12.0);
        assert_eq!((g.changes.len(), g.late), (0, 0));
    }

    #[test]
    fn a_game_that_turns_light_gets_one_back() {
        let mut g = light(60.0);
        g.run(5000.0, 1.5, |_| 12.0);
        assert!(g.queue.two);
        g.run(REST_MS + 10_000.0, 1.0, |_| 2.0);
        assert!(!g.queue.two && g.changes.len() == 2);
        // At once where a setting made it light.
        g.run(5000.0, 1.5, |_| 12.0);
        assert!(g.queue.two);
        g.queue.look_again();
        g.run(3000.0, 1.0, |_| 2.0);
        assert!(!g.queue.two);
    }

    #[test]
    fn loads_pauses_and_hidden_windows_are_no_misses() {
        let mut g = light(60.0);
        for _ in 0..200 {
            // A pause drawn 30 times a second, a scene load, a shader build.
            g.push(33.3, 30.0, false);
            g.push(700.0, 700.0, true);
            g.push(60.0, 50.0, false);
            g.push(33.3, 20.0, true);
            g.push(33.3, 20.0, true);
        }
        g.run(3000.0, 1.0, |_| 2.0);
        assert!(g.changes.is_empty(), "{:?}", g.changes);
    }

    /// A display that waits for the frame: gaps between its shortest and
    /// twice it. Frames that take most of the shortest go to two once.
    #[test]
    fn a_variable_refresh_does_not_swing() {
        let mut g = light(144.0);
        for i in 0..200_000u32 {
            let work = 7.0 + (i % 5) as f32;
            g.push(work.max(1e3 / 144.0), work, true);
        }
        assert_eq!(g.changes.len(), 1);
        let mut g = light(144.0);
        for i in 0..200_000u32 {
            g.push(1e3 / 144.0 + (i % 3) as f32 * 0.5, 2.0, true);
        }
        assert!(g.changes.is_empty(), "{:?}", g.changes);
    }

    /// *Automatic quality* beside it: one picture is given up well inside the
    /// ladder's first window, so misses that two pictures cure lower nothing;
    /// a card too slow for either lowers the picture, once a rung, and the
    /// lighter frames bring no swing between the two.
    #[test]
    fn automatic_quality_and_this_do_not_chase_each_other() {
        const RUNGS: [u8; 3] = [0, 1, 2];
        let play = |card: [f32; 4], own: f32| {
            let mut g = light(60.0);
            let mut ladder = QualityLadder::new(&RUNGS, LadderConfig::default());
            ladder.set_miss_ms(miss_ms_for(Some(60.0)));
            let mut rungs = 0;
            while g.at < HOUR {
                let changes = g.changes.len();
                let gap = g.drawn(own, card[rungs]);
                if g.changes.len() != changes {
                    ladder.settle();
                }
                if ladder.sample(gap, own, true, |_| true).is_some() {
                    rungs += 1;
                    g.queue.look_again();
                }
            }
            (g.changes.len(), rungs)
        };
        // Two cure it: no rung.
        assert_eq!(play([15.8; 4], 1.5), (1, 0));
        // Neither does: the rungs, then nothing more; two stay.
        assert_eq!(play([40.0, 30.0, 14.0, 9.0], 1.5), (1, 2));
        // The last rung makes it light: one comes back, once.
        assert_eq!(play([40.0, 3.0, 3.0, 3.0], 1.0), (2, 1));
    }
}
