//! The frame-step floor `DAT_8007B9D8` and the retail routines that write it.
//!
//! `FUN_80016B6C` raises the adaptive cadence `DAT_1F800393` to the floor's low
//! byte whenever it measures below it (`lw v1,-0x4628(v1)` / `slt` /
//! `lbu -0x4628` at `0x80017178..0x80017198`); nothing else reads the word
//! for timing. Every writer on the disc, read off the stores (`sw rt,-0x4628`
//! after `lui 0x8008`, and `sw v0,0x6c0(gp)`):
//!
//! | Writer | Site | Value | Engine |
//! |---|---|---|---|
//! | mode init `FUN_8001DCF8` | `0x8001DD2C` (`gp+0x6C0`) | `1` | superseded by each mode's own write below |
//! | field init `FUN_801D6704` | `0x801D6990` (PROT 0897) | `2` | scene entry installs it |
//! | move-VM ext `0x2F` | `0x801D45E4` (PROT 0897) | operand | `ext_set_8007b9d8` |
//! | name entry `FUN_801F03F0` | save `0x801F0468`, hold `0x801F0488`, restore `0x801F09A0` | `1` while open | [`World::open_name_entry`] / [`World::step_name_entry`] |
//! | save screen `FUN_801DC6B4` (PROT 0899) | `0x801DC7B4` / `0x801DC9BC`; save `0x801DD8AC`, restore `0x801DFC30` | `1`, then `2` | no consumer (below) |
//! | fishing init (PROT 0972) | `0x801CF344` | `2` | `PondPacer::end_frame` (`POND_STEP_FLOOR`) |
//! | Baka Fighter (PROT 0976) | `0x801CFCC4` / `0x801D0FAC` | `1` / `4` | `BakaFight::frame` (`SECRET_TALLY_FRAME_STEP`) |
//! | hub screens `FUN_801CF870` (PROT 0977) | `0x801CF8E0` | `2` | `HubTimers::tick` (`HUB_FRAME_STEP`) |
//! | battle intro (PROT 0979) | `0x801CFE00` | `3` | not modelled (below) |
//! | dance (PROT 0980) | `0x801CF070` | `3` | `DanceGame::advance_vsync` (`HALL_FRAME_STEP`) |
//! | monster test (PROT 0981) | `0x801CE884` / `0x801CEC1C` | variable | dev mode, not ported |
//!
//! The two unmodelled rows, measured on retail (PCSX-Redux, `DAT_1F800393` and
//! this word per vsync):
//!
//! - **Save screen.** On the pause menu's Save grid and the title's Continue
//!   grid the floor reads `1` and the step `1` throughout. The engine's save
//!   screen (`engine-menus::save_screen`) counts its own frames and reads no
//!   frame step, so the write has no reader to feed.
//! - **Battle intro.** The store sits in the prologue of the scatter style's
//!   per-frame body `FUN_801CFDA0` (delay slot at `0x801CFE00`), so it holds
//!   only while style `0` runs, which `select_intro_style` picks for three
//!   formations (slot-0 monster `0x4C`, `0x88`, `0xB3`). On a walked fight the
//!   transition's mode entry leaves the floor at `1` and the step falls `3`/`4` -> `2`
//!   -> `1` as the intro's cost drops; the intro's clocks count display frames
//!   by the step, so its length is the same either way. No retail state stands
//!   before one of the three fights, so style `0`'s cadence is unmeasured.
//!
//! The minigame rows are modelled by their engine sessions, which keep their
//! own clocks rather than this word; the unmodelled rows run in modes whose
//! sessions do the same. The audio ring ages by the display vsync, not by this floor, so
//! none of them moves a cue.
//!
//! REF: FUN_80016B6C, FUN_8001DCF8, FUN_801D6704, FUN_801F03F0

use super::*;

/// One vsync of a recorded frame ([`World::seated_frame`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeatedFrame {
    /// Whether the tick opens the frame.
    pub opens: bool,
    /// The step the frame runs at.
    pub step: u8,
    /// The frame's measured time in hblanks, which says where in it the pad
    /// is sampled; `None` leaves the model's price.
    pub cost: Option<i32>,
}

impl World {
    /// Install `floor` as the frame-step floor, and - because the engine runs
    /// the deterministic arm of `FUN_80016B6C`'s resolver, whose result is the
    /// floor itself - as the cadence too. Mirrors the move-VM ext `0x2F`
    /// write. A zero floor reads as `1` (the resolver never steps by zero).
    pub fn set_frame_step_floor(&mut self, floor: u8) {
        let floor = floor.max(1);
        self.clock.frame_step_floor = floor;
        self.clock.frame_step = floor;
    }

    /// Install `floor` the way a running frame's store of `_DAT_8007B9D8`
    /// takes effect: the pacer reads it at the frame's end, so the frame in
    /// flight keeps its step and its length and the next one runs on the new
    /// floor. Without a priced frame the floor is the cadence
    /// ([`Self::set_frame_step_floor`]).
    ///
    /// REF: FUN_80016B6C (`0x80017174..0x80017198`)
    pub(in crate::world) fn install_frame_step_floor(&mut self, floor: u8) {
        let floor = floor.max(1);
        let Some(cost) = self.clock.frame_cost else {
            self.set_frame_step_floor(floor);
            return;
        };
        self.clock.frame_step_floor = floor;
        self.clock.next_frame_step = Some(
            self.clock
                .frame_step_telemetry
                .revise_last(cost, true, floor)
                .vsyncs_per_tick(),
        );
    }

    /// Open the New Game's first field frame on the step the title left.
    ///
    /// The step byte `DAT_1F800393` is the pacer's alone: the field init
    /// stores only the floor (`0x801D6990`) and the load's mode-`2` frames
    /// run no pacer, so the first mode-`3` frame runs on whatever step the
    /// previous mode left, and the title's CARD modes leave `1` (a
    /// cold-booted PCSX-Redux run reads `1` through `opdeene`'s load and `3`
    /// once its first frame's pacer has run). That frame's tick credits one
    /// vsync to the waits and the parts' drains, and its `VSync` (on the
    /// previous step byte, `1`: `VSync(0)` at `0x800171BC`) ends it on the
    /// next vblank. The entry script's floor (`3`) takes over from the
    /// second frame. Only under the frame-cost model: without it nothing
    /// resolves the step again.
    ///
    /// REF: FUN_80016B6C (`0x8001719C..0x800171D8`), FUN_801D6704
    pub fn open_on_title_step(&mut self) {
        if self.toggles.field_frame_cost {
            self.clock.frame_step = 1;
        }
    }

    /// Open the first field frame after a battle on the step the battle left
    /// ([`FrameClock::carried_frame_step`](legaia_engine_vm::frame_clock::FrameClock::carried_frame_step)).
    ///
    /// The same rule as [`Self::open_on_title_step`]: the pacer is the step
    /// byte's one writer (`sb v0,0x393` at `0x80017068` / `0x80017164`, the
    /// floor's raise at `0x80017198`), and the field init stores the floor
    /// alone. So the frame's tick credits the battle's last step and its
    /// `VSync` waits on it (`0x392` at `0x800171B0`), while its own cost opens
    /// the cleared ring the second frame runs on. PCSX-Redux films read `2`,
    /// then `3` on `jou`'s return, and `3`, then `2` on `rugi`'s after a fled
    /// fight. Opened on the field's own step, the entry fade and every clip
    /// stood a vsync off retail's until the scene was left. A minigame's
    /// return goes through the same init and opens the same way (`koin1`'s
    /// hall behind the contest hub reads `2`, then `3`). A frame the model
    /// does not price keeps the field's step, since nothing would resolve it
    /// again.
    ///
    /// REF: FUN_80016B6C, FUN_801D6704 (`0x801D6990`)
    pub(in crate::world) fn open_on_battle_step(&mut self) {
        if let Some(step) = self.clock.carried_frame_step.take()
            && self.clock.frame_cost.is_some()
        {
            self.clock.frame_step = step.max(1);
            self.clock.next_frame_step = None;
        }
    }

    /// Stand the frame pacer where a console's is when a New Game leaves the
    /// title: no frame in flight, an empty frame-time ring and nothing
    /// priced. A host may tick a scene behind its title, and that scene's
    /// last frame must not time the opening's first. The counters that only
    /// ever climb (`sim_ticks`, `display_frames`, `credited_frames`) stay,
    /// since their readers take differences.
    pub(in crate::world) fn reset_frame_pacing(&mut self) {
        use legaia_engine_vm::frame_clock::FrameClock;
        let c = &self.clock;
        self.clock = FrameClock {
            play_time_seconds: c.play_time_seconds,
            records_play_seconds: c.records_play_seconds,
            play_tick_phase: c.play_tick_phase,
            sim_ticks: c.sim_ticks,
            display_frames: c.display_frames,
            credited_frames: c.credited_frames,
            ..FrameClock::new()
        };
        self.field_cost_priced = false;
        self.field_cost_xa_loaded = false;
        self.field_cost_work = 0;
        self.field_cost_open_cyclers = (0, 0, 0, 0, 0, None);
        self.field_cost_open_xa_left = 0;
        self.field_cost_open_ramp_walk = 0;
        self.field_cost_xa_left_open = None;
        self.field_cost_open_delay_x100 = 0;
        self.field_cost_exact_x100 = 0;
        self.field_cost_vblanks = 0;
        self.install_field_cost_table(None);
        self.default_arm_scratch = Default::default();
        self.field_vm.system_slice_ops = (0, 0);
    }

    /// Run the game tick at `step` vsyncs a frame, a cadence retail
    /// **measured** rather than installed: `FUN_80016B6C` steps by the longest
    /// of its last sixteen frame times, raised to the floor, so a scene that
    /// costs more than two fields a frame runs at `3` on a floor of `2`
    /// (`koin3`'s dance hall does). The engine's own resolver has no frame
    /// time to measure and keeps the floor; a host standing the engine where
    /// a retail capture stood hands it the capture's step here. Never below
    /// the installed floor, which stays what it was.
    ///
    /// REF: FUN_80016B6C
    pub fn seed_frame_step(&mut self, step: u8) {
        self.clock.frame_step = step.max(self.clock.frame_step_floor).max(1);
    }

    /// Whether a tick that finds `vsyncs` of the running game frame elapsed
    /// opens the next one: the frame's own wait, or a film's seat
    /// ([`World::seated_frame`]).
    pub(in crate::world) fn opens_game_frame(&self, vsyncs: u8) -> bool {
        match self.seated_frame {
            Some(seat) => seat.opens,
            None => vsyncs >= self.clock.game_frame_wait(),
        }
    }

    /// Pace the field behind a battle's return on the recording a film plays
    /// against ([`RetailStepTrack::field_vsync`]). A harness seat: without a
    /// step track the field keeps its own price.
    ///
    /// [`RetailStepTrack::field_vsync`]: legaia_engine_battle_loop::frame_clock::RetailStepTrack::field_vsync
    pub(in crate::world) fn seat_film_field_frame(&mut self, runs: bool) {
        let field = matches!(
            self.mode,
            legaia_engine_mode::mode::SceneMode::Field
                | legaia_engine_mode::mode::SceneMode::WorldMap
        );
        if self.battle.retail_step_track.is_none() || !runs || !field {
            return;
        }
        self.seated_frame = None;
        let opens = self.opens_game_frame(self.clock.actor_vsync_accum);
        let left = self.clock.carried_frame_step;
        let step = left.unwrap_or(self.clock.frame_step);
        self.seated_frame = self
            .battle
            .retail_step_track
            .as_mut()
            .and_then(|t| t.field_vsync((opens, step)))
            .map(|(opens, step)| SeatedFrame {
                opens,
                step,
                cost: None,
            });
    }

    /// Stand the adaptive resolver on a capture's frame-time ring and run it
    /// from here on at `cost` hblanks a frame: `history` is `DAT_80084098`,
    /// `cursor` the write cursor `gp+0x440`, `step` the step the capture was
    /// running at (`0x1F800393`). The step then follows retail's own law -
    /// the longest of the last sixteen samples against the `0xF0` / `0x1FE`
    /// / `0x2D0` rungs, over the floor - so a capture saved a few frames
    /// after a slow stretch falls back to the floor when retail's does
    /// (`garmel_zeto_appears_rising`: ten more frames at `3`, then `2`).
    ///
    /// A harness seat: a play host has no ring to hand over and keeps the
    /// installed step ([`Self::seed_frame_step`]). A scene entry drops it.
    ///
    /// REF: FUN_80016B6C
    pub fn seed_frame_cost_history(
        &mut self,
        history: [i16; 16],
        cursor: usize,
        step: u8,
        cost: i32,
    ) {
        let step = step.max(self.clock.frame_step_floor).max(1);
        self.clock.frame_step = step;
        self.clock.frame_step_telemetry =
            legaia_engine_vm::actor_tick::FrameStepTelemetry::from_state(history, cursor, step);
        self.clock.frame_cost = Some(cost);
        self.clock.pass_wait = Some(step);
        self.clock.next_frame_step = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seeded_step_rides_above_the_floor_and_never_under_it() {
        let mut w = World::new();
        w.set_frame_step_floor(2);
        w.seed_frame_step(3);
        assert_eq!((w.clock.frame_step, w.clock.frame_step_floor), (3, 2));
        w.seed_frame_step(1);
        assert_eq!(w.clock.frame_step, 2);
    }

    /// A ring that holds ten slow samples behind six fast ones runs ten more
    /// game frames at `3` and then falls to the floor; the wait after a frame
    /// is that frame's own step.
    #[test]
    fn a_seeded_ring_lets_the_step_fall_when_the_slow_samples_age_out() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.set_frame_step_floor(2);
        // Newest first from the cursor: six at 450, ten at the clamp.
        let mut history = [700i16; 16];
        let cursor = 6usize;
        for h in history.iter_mut().take(cursor) {
            *h = 450;
        }
        w.seed_frame_cost_history(history, cursor, 3, 450);
        let mut gaps = Vec::new();
        let (mut last, mut steps) = (None, Vec::new());
        for t in 0..60u32 {
            let _ = w.tick();
            if w.clock.game_tick_fired {
                if let Some(l) = last {
                    gaps.push(t - l);
                }
                last = Some(t);
                steps.push(w.clock.frame_step);
            }
        }
        assert_eq!(&steps[..12], &[3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 2, 2]);
        assert_eq!(&gaps[..12], &[3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 2, 2]);
    }

    /// The first field frame behind a battle runs on the battle's step and
    /// spends it: an unpriced frame keeps the field's own, and the step is
    /// gone either way.
    #[test]
    fn the_first_field_frame_runs_on_the_battles_step() {
        let mut w = World::new();
        w.set_frame_step_floor(2);
        w.clock.frame_cost = Some(300);
        w.clock.next_frame_step = Some(2);
        w.clock.carried_frame_step = Some(3);
        w.open_on_battle_step();
        assert_eq!((w.clock.frame_step, w.clock.next_frame_step), (3, None));
        assert_eq!(w.clock.carried_frame_step, None);

        w.clock.frame_step = 2;
        w.clock.frame_cost = None;
        w.clock.carried_frame_step = Some(3);
        w.open_on_battle_step();
        assert_eq!(w.clock.frame_step, 2);
        assert_eq!(w.clock.carried_frame_step, None);
    }

    #[test]
    fn name_entry_holds_the_floor_at_one_and_hands_it_back() {
        let mut w = World::new();
        w.set_frame_step_floor(2);
        w.open_name_entry(0);
        // The op's frame and the screen's state 0 leave the floor alone.
        assert_eq!(w.clock.frame_step_floor, 2);
        w.lower_name_entry_floor();
        assert_eq!(w.clock.frame_step_floor, 2);
        w.lower_name_entry_floor();
        assert_eq!(w.clock.frame_step_floor, 1);
        assert_eq!(w.clock.frame_step, 1);
        // Force the commit state; the next step closes the screen.
        use legaia_engine_menus::name_entry::NameEntryState;
        w.party.name_entry.as_mut().unwrap().state = NameEntryState::Done;
        w.step_name_entry(legaia_engine_menus::name_entry::NameEntryInput::default());
        assert!(!w.name_entry_active());
        assert_eq!(w.clock.frame_step_floor, 2);
        assert_eq!(w.clock.frame_step, 2);
    }

    /// On a priced frame the floor changes the step of the next frame and
    /// leaves the one in flight alone.
    #[test]
    fn a_priced_frame_keeps_its_step_when_the_floor_moves() {
        let mut w = World::new();
        w.seed_frame_cost_history([100; 16], 0, 2, 100);
        w.clock.frame_step_floor = 2;
        w.clock.open_costed_game_frame();
        w.install_frame_step_floor(1);
        assert_eq!((w.clock.frame_step, w.clock.pass_wait), (2, Some(2)));
        assert_eq!(w.clock.next_frame_step, Some(1));
    }
}
