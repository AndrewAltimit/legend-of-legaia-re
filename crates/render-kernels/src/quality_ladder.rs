//! When a play host steps its own picture down on a machine short of the
//! defaults: the decision alone, with no renderer or window in it.
//!
//! The host feeds [`QualityLadder::sample`] one drawn frame at a time and
//! applies the rung it names. It only ever steps down, one rung at a time,
//! within one session, and nothing it does reaches the saved options,
//! because it holds no way to write them.
//!
//! A step needs [`LadderConfig::windows_to_step`] whole windows in a row
//! whose *median* frame gap misses the cadence, so a scene entry's stall, a
//! battle edge or one slow second cannot cause one. A gap over
//! [`LadderConfig::stall_ms`] restarts the count: it is evidence of neither a
//! slow graphics card nor a fast one. A window in which the host's own work
//! already takes half the gap is left alone: the processor is what is short,
//! and no rung relieves it.
//!
//! The browser play page runs the same rules in `play-quality-ladder.js`,
//! ahead of any wasm; `the_pages_rules_are_these` holds the two together. The
//! default of [`LadderConfig::miss_ms`] is only a page's that could not time
//! its display: a window is told the rate ([`miss_ms_for`]), and a page
//! counts its first animation frames and applies the same quarter.

/// The rungs of the desktop window, in the order it spends them: what each
/// pays on the default picture at 1920x1080, by the passes' own GPU times.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualityRung {
    /// Ambient occlusion off: a third to two thirds of a field frame.
    AmbientOcclusion,
    /// The picture drawn with 720 lines and magnified: about a third of the
    /// frame at 1080.
    Lines720,
    /// The picture drawn with 480 lines.
    Lines480,
    /// The enhanced lamps cast no shadows: a few percent.
    LampShadows,
}

impl QualityRung {
    pub const ALL: [Self; 4] = [
        Self::AmbientOcclusion,
        Self::Lines720,
        Self::Lines480,
        Self::LampShadows,
    ];

    /// What the step did, as a player reads it.
    pub fn words(self) -> &'static str {
        match self {
            Self::AmbientOcclusion => "ambient occlusion off",
            Self::Lines720 => "720-line picture",
            Self::Lines480 => "480-line picture",
            Self::LampShadows => "lamp shadows off",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LadderConfig {
    /// A median gap past this misses the cadence.
    pub miss_ms: f32,
    pub window_ms: f32,
    pub windows_to_step: u32,
    /// What a step's own reallocation costs is not counted against the next.
    pub settle_ms: f32,
    pub stall_ms: f32,
    /// The host's own share of the gap at which the graphics card is not the
    /// limit.
    pub main_thread_share: f32,
    pub capacity: usize,
}

impl Default for LadderConfig {
    fn default() -> Self {
        Self {
            // Under 25 fps, which leaves a 30 Hz display alone.
            miss_ms: 40.0,
            window_ms: 4000.0,
            windows_to_step: 2,
            settle_ms: 2000.0,
            stall_ms: 1000.0,
            main_thread_share: 0.5,
            capacity: 1024,
        }
    }
}

/// The gap that misses a display of `hz`: a quarter over its own, a display
/// faster than the game's 60 frames a second counting as 60 (so 48 fps on
/// either). An unknown rate keeps the default.
pub fn miss_ms_for(hz: Option<f32>) -> f32 {
    match hz {
        Some(hz) if hz >= 20.0 => 1250.0 / hz.min(60.0),
        _ => LadderConfig::default().miss_ms,
    }
}

/// See the module docs. `R` is the host's rung.
#[derive(Debug)]
pub struct QualityLadder<R: 'static> {
    cfg: LadderConfig,
    rungs: &'static [R],
    armed: bool,
    stepped: Vec<R>,
    chosen: Vec<R>,
    gaps: Vec<f32>,
    costs: Vec<f32>,
    held_ms: f32,
    settle_ms: f32,
    misses: u32,
}

impl<R: Copy + PartialEq> QualityLadder<R> {
    pub fn new(rungs: &'static [R], cfg: LadderConfig) -> Self {
        Self {
            cfg,
            rungs,
            armed: true,
            stepped: Vec::new(),
            chosen: Vec::new(),
            gaps: Vec::new(),
            costs: Vec::new(),
            held_ms: 0.0,
            settle_ms: 0.0,
            misses: 0,
        }
    }

    fn restart(&mut self, settle_ms: f32) {
        self.gaps.clear();
        self.costs.clear();
        self.held_ms = 0.0;
        self.misses = 0;
        self.settle_ms = settle_ms;
    }

    /// The host changed how it presents: what was measured is of before.
    pub fn settle(&mut self) {
        self.restart(self.cfg.settle_ms);
    }

    /// The window moved to a display of another rate.
    pub fn set_miss_ms(&mut self, ms: f32) {
        if self.cfg.miss_ms != ms {
            self.cfg.miss_ms = ms;
            self.restart(0.0);
        }
    }

    /// The player decided about this rung: it is theirs for the session.
    pub fn choose(&mut self, rung: R) {
        if !self.chosen.contains(&rung) {
            self.chosen.push(rung);
        }
    }

    /// Everything back, and no more steps until [`Self::arm`].
    pub fn put_back(&mut self) {
        self.armed = false;
        self.stepped.clear();
    }

    /// Start over: nothing stepped, every rung the ladder's again.
    pub fn arm(&mut self) {
        self.armed = true;
        self.stepped.clear();
        self.chosen.clear();
        self.restart(0.0);
    }

    /// Whether `rung` is in force.
    pub fn holds(&self, rung: R) -> bool {
        self.stepped.contains(&rung) && !self.chosen.contains(&rung)
    }

    /// The rungs in force, in the order they were spent.
    pub fn in_force(&self) -> impl Iterator<Item = R> + '_ {
        self.stepped.iter().copied().filter(|r| self.holds(*r))
    }

    /// One drawn frame, `gap_ms` after the one before it, of which the host's
    /// own work took `cost_ms`. `counts` is false for a frame that says
    /// nothing of the graphics card (paused, a movie, a load) and while the
    /// ladder must not act. `applicable` skips a rung that would change
    /// nothing. Returns the rung it stepped.
    pub fn sample(
        &mut self,
        gap_ms: f32,
        cost_ms: f32,
        counts: bool,
        applicable: impl Fn(R) -> bool,
    ) -> Option<R> {
        if !self.armed {
            return None;
        }
        if !counts || !(0.0..=self.cfg.stall_ms).contains(&gap_ms) {
            self.restart(0.0);
            return None;
        }
        if self.settle_ms > 0.0 {
            self.settle_ms -= gap_ms;
            return None;
        }
        if self.gaps.len() < self.cfg.capacity {
            self.gaps.push(gap_ms);
            self.costs.push(cost_ms);
        }
        self.held_ms += gap_ms;
        if self.held_ms < self.cfg.window_ms {
            return None;
        }
        let gap = median(&mut self.gaps);
        let cost = median(&mut self.costs);
        let missed = gap > self.cfg.miss_ms && cost < gap * self.cfg.main_thread_share;
        self.misses = if missed { self.misses + 1 } else { 0 };
        self.gaps.clear();
        self.costs.clear();
        self.held_ms = 0.0;
        if self.misses < self.cfg.windows_to_step {
            return None;
        }
        let next = self
            .rungs
            .iter()
            .copied()
            .find(|r| !self.stepped.contains(r) && !self.chosen.contains(r) && applicable(*r));
        let Some(rung) = next else {
            self.armed = false;
            return None;
        };
        self.stepped.push(rung);
        self.restart(self.cfg.settle_ms);
        Some(rung)
    }
}

fn median(v: &mut [f32]) -> f32 {
    v.sort_unstable_by(f32::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUNGS: [char; 3] = ['a', 'b', 'c'];

    fn ladder() -> QualityLadder<char> {
        QualityLadder::new(&RUNGS, LadderConfig::default())
    }

    /// `ms` of frames, each `gap` apart and costing `cost`; what it stepped.
    fn run(l: &mut QualityLadder<char>, ms: f32, gap: f32, cost: f32, counts: bool) -> String {
        let mut at = 0.0;
        let mut out = String::new();
        while at < ms {
            at += gap;
            out.extend(l.sample(gap, cost, counts, |_| true));
        }
        out
    }

    #[test]
    fn a_healthy_cadence_and_a_30_hz_display_never_step() {
        let mut l = ladder();
        assert_eq!(run(&mut l, 120_000.0, 16.7, 1.0, true), "");
        assert_eq!(run(&mut l, 120_000.0, 33.4, 1.0, true), "");
    }

    #[test]
    fn a_stall_or_a_short_bad_stretch_never_steps() {
        let mut l = ladder();
        for _ in 0..20 {
            assert_eq!(run(&mut l, 7000.0, 16.7, 1.0, true), "");
            assert_eq!(run(&mut l, 700.0, 700.0, 1.0, true), "");
            assert_eq!(run(&mut l, 5000.0, 60.0, 1.0, true), "");
        }
    }

    #[test]
    fn it_steps_one_at_a_time_in_order_and_down_only() {
        let mut l = ladder();
        assert_eq!(run(&mut l, 7900.0, 50.0, 1.0, true), "");
        assert_eq!(run(&mut l, 200.0, 50.0, 1.0, true), "a");
        assert_eq!(run(&mut l, 9700.0, 50.0, 1.0, true), "");
        assert_eq!(run(&mut l, 400.0, 50.0, 1.0, true), "b");
        assert_eq!(run(&mut l, 60_000.0, 16.7, 1.0, true), "");
        assert_eq!(run(&mut l, 60_000.0, 50.0, 1.0, true), "c");
        assert_eq!(l.in_force().collect::<String>(), "abc");
        assert_eq!(run(&mut l, 60_000.0, 50.0, 1.0, true), "");
    }

    #[test]
    fn what_is_not_the_graphics_card_never_steps() {
        let mut l = ladder();
        assert_eq!(run(&mut l, 60_000.0, 50.0, 30.0, true), "", "processor");
        assert_eq!(run(&mut l, 60_000.0, 50.0, 1.0, false), "", "paused");
        assert_eq!(run(&mut l, 60_000.0, 1500.0, 1.0, true), "", "hidden");
    }

    #[test]
    fn the_players_choice_and_the_undo_hold() {
        let mut l = ladder();
        l.choose('a');
        assert_eq!(run(&mut l, 9000.0, 50.0, 1.0, true), "b");
        l.choose('b');
        assert!(!l.holds('b'));
        l.put_back();
        assert_eq!(run(&mut l, 60_000.0, 50.0, 1.0, true), "");
        l.arm();
        assert_eq!(run(&mut l, 9000.0, 50.0, 1.0, true), "a");
        assert!(l.holds('a'));
    }

    #[test]
    fn a_rung_that_changes_nothing_is_skipped() {
        let mut l = ladder();
        let stepped = (0..200).find_map(|_| l.sample(50.0, 1.0, true, |r| r != 'a'));
        assert_eq!(stepped, Some('b'));
    }

    #[test]
    fn the_miss_follows_the_display() {
        // 35 to 40 fps misses a 60 Hz display, and a 144 Hz one alike.
        for hz in [60.0, 144.0] {
            let miss = miss_ms_for(Some(hz));
            assert!((20.0..25.0).contains(&miss), "{miss}");
        }
        assert!(miss_ms_for(Some(30.0)) > 1000.0 / 30.0);
        assert!(miss_ms_for(Some(50.0)) > 20.0);
        assert_eq!(miss_ms_for(None), 40.0);
        assert_eq!(miss_ms_for(Some(0.0)), 40.0);
    }

    /// The page's copy of the rules, read out of its source.
    #[test]
    fn the_pages_rules_are_these() {
        let js = include_str!("../../../site/js/play-quality-ladder.js");
        let value = |key: &str| -> f32 {
            let (_, rest) = js.split_once(&format!("\n    {key}: ")).expect(key);
            rest.split_once(',').unwrap().0.parse().unwrap()
        };
        let c = LadderConfig::default();
        assert_eq!(value("missMs"), c.miss_ms);
        assert_eq!(value("windowMs"), c.window_ms);
        assert_eq!(value("windowsToStep"), c.windows_to_step as f32);
        assert_eq!(value("settleMs"), c.settle_ms);
        assert_eq!(value("stallMs"), c.stall_ms);
        assert_eq!(value("mainThreadShare"), c.main_thread_share);
        assert_eq!(value("capacity"), c.capacity as f32);
    }
}
