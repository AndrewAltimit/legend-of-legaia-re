//! The host frame loop's engine-side rules: how many sim ticks a display
//! frame runs, the camera's place around the world tick, and the cutscene
//! glide's clock.
//!
//! The port ships three hosts on one engine (the native play window, the
//! browser play page, the browser minigames page). Each one owns its own
//! display loop - winit's `RedrawRequested` natively, `requestAnimationFrame`
//! on the page - and each used to spell these rules out locally. Two
//! spellings of one rule drift without a diff showing it: the native
//! accumulator kept any backlog past its per-frame cap while the page
//! discarded it, the page published the camera azimuth one tick late, and
//! both hosts advanced the cutscene glide on idle redraws. The rules live
//! here instead, and every host calls them.
//!
//! ## The frame model
//!
//! One world tick (engine-core's `World::tick`) is one retail vsync. Retail
//! runs one sim step per vsync and never catches up: a frame that runs long
//! makes the game run slow (the adaptive frame step `DAT_1F800393` changes the game-tick
//! cadence, not the number of vsyncs a second of play is made of). The hosts
//! render at the display's refresh, which is not 60 Hz on most monitors, so
//! each display frame drains wall time through a [`SimStepper`]:
//!
//! - it runs as many whole 1/60 s ticks as have elapsed, carrying the
//!   remainder, so a 120 or 144 Hz display runs the world at retail speed
//!   and a 30 Hz one runs two ticks a frame;
//! - it keeps at most [`MAX_BACKLOG_TICKS`] of backlog, so a stall (a hidden
//!   tab, a shader compile, a debugger break) costs wall time rather than
//!   returning as a burst of catch-up ticks - the nearest a host can come to
//!   retail's "a slow frame is a slow game".
//!
//! The wall time a host measures per frame jitters by a millisecond or so
//! around the display's vsync period (it is read when the redraw runs, not
//! at the vsync), and near a tick boundary that jitter alone turned a steady
//! 60 Hz display's one-tick frames into a 0-2-1 cadence, and a 120 Hz one's
//! 0-1 alternation into 0-0-1 / 1-1 judder. Once the measured period settles
//! on a whole-number relation to the tick ([`SimStepper::drain`]'s *display
//! lock*: 60, 120, 180, 240 Hz, 30 Hz, 90 Hz), each frame's delta is snapped
//! to whole quanta of that period, so the cadence is exact: one tick a frame
//! at 60 Hz, one every second frame at 120 Hz. What a snap leaves is carried
//! to the next frame, so a late reading and the early one after it cancel.
//! The sim then runs at the display's own rate (59.94 Hz panels run it 0.1 %
//! slow, where retail's NTSC clock is anyway, and one set to 59 Hz 1.7 %: a
//! tick a frame looks smoother than a doubled one every second), and the
//! score follows it (`engine-audio`'s `score_clock`). A refresh with no such relation (144 Hz: 2.4 frames a
//! tick) cannot be paced evenly by any count; the Android host asks the
//! system for a 60 Hz multiple instead (`Surface.setFrameRate`).
//!
//! Everything that advances in retail-frame time counts ticks, never
//! redraws. The camera mover ([`Camera::tick`]) diffs
//! [`legaia_engine_vm::frame_clock::FrameClock::display_frames`], so a redraw on which no tick
//! ran advances it by nothing.

use legaia_engine_camera::psx_camera::FieldCameraView;

use crate::camera::{Camera, CameraWorld, DrawLead};
use crate::camera_rig::CameraRig;

/// The slice of the world the frame-step rules touch beyond the camera's own
/// seat ([`CameraWorld`]): the compass azimuth the d-pad remap reads, the
/// positional sound emitters' listener focus, the battle exit's camera
/// re-seat latch, and the camera rig the cutscene glide reads its beat from.
/// engine-core's `World` implements it next to [`CameraWorld`].
pub trait FrameStepWorld: CameraWorld {
    /// Publish the compass azimuth (`0..4096`) the field locomotion's d-pad
    /// remap reads this tick.
    fn set_camera_azimuth(&mut self, azimuth: u16);
    /// Whether the d-pad remap reads the scene's authored octant
    /// (`gp+0x2D8`): the retail follow view with nothing turning it.
    fn set_pad_octant_live(&mut self, _live: bool) {}
    /// Install the camera focus the positional sound emitters listen from,
    /// as retail stores it (`_DAT_80089118` / `_DAT_80089120`, negated).
    fn set_camera_focus_stored(&mut self, focus_stored_x: i32, focus_stored_z: i32);
    /// Take the battle exit's camera re-seat latch: `true` once per return to
    /// the field or the overworld.
    fn take_field_camera_reseat(&mut self) -> bool;
    /// The field camera rig (the staging beat's `apply` count and mode).
    fn camera_rig(&self) -> &CameraRig;
}

/// One sim tick, in seconds: the retail NTSC vsync period the engine's tick
/// is denominated in (`SIM_HZ == RETAIL_FPS`).
pub const TICK_SECS: f64 = 1.0 / 60.0;

/// The vertical-blank rate a session's sim tick stands for.
///
/// Every PAL program calls `SetVideoMode(MODE_PAL)` at boot (Spanish
/// `0x80016B34`, a call the NA program does not make; the NA boot at
/// `0x80015E90` goes straight on to the `ResetGraph` that follows), so a PAL
/// console blanks fifty times a second and every per-vsync step runs at five
/// sixths of the NA pace. [`Self::Pal`] is that clock, offered on a PAL
/// disc as the retail-faithful option; [`Self::Ntsc`] is the port's
/// default on every disc.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum VsyncRate {
    #[default]
    Ntsc,
    Pal,
}

impl VsyncRate {
    /// Blanks a second (the retail rates' round figures; the port's NA
    /// tick has always been the round 60).
    pub const fn hz(self) -> u32 {
        match self {
            Self::Ntsc => 60,
            Self::Pal => 50,
        }
    }

    /// One tick, in seconds.
    pub fn tick_secs(self) -> f64 {
        1.0 / f64::from(self.hz())
    }
}

/// The most ticks one display frame may run, and the most backlog the
/// stepper keeps: wall time beyond it is dropped.
pub const MAX_BACKLOG_TICKS: u32 = 4;

/// Wall-clock to sim-tick accumulator shared by every host.
///
/// A host calls [`Self::drain`] once per display frame with the wall time
/// since the previous call and runs that many world ticks.
/// While the game is paused or single-stepped it calls [`Self::resync`] so
/// the gap does not come back as catch-up ticks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SimStepper {
    /// Undrained wall time, seconds, at most `MAX_BACKLOG_TICKS * TICK_SECS`
    /// (a hair under zero where a late clock was paid back early).
    accum: f64,
    /// The display frame period, a running average of the deltas (outliers
    /// past half again of it left out), seconds; `0` before the first frame.
    period: f64,
    /// Frames averaged into [`Self::period`] (saturating).
    frames: u32,
    /// Deltas in a row left out of the average for their length, and their
    /// sum, seconds.
    slow: u32,
    slow_secs: f64,
    /// Under the display lock, the wall time the snapped frames are behind
    /// the measured ones, seconds.
    carry: f64,
    /// One tick, seconds: [`TICK_SECS`] unless [`Self::set_rate`] chose the
    /// PAL clock.
    tick_secs: f64,
}

impl Default for SimStepper {
    fn default() -> Self {
        Self {
            accum: 0.0,
            period: 0.0,
            frames: 0,
            slow: 0,
            slow_secs: 0.0,
            carry: 0.0,
            tick_secs: TICK_SECS,
        }
    }
}

/// Frames the period average needs before the display lock may engage.
const LOCK_WARMUP_FRAMES: u32 = 30;
/// Weight of one frame's delta in the period average.
const PERIOD_WEIGHT: f64 = 1.0 / 32.0;
/// How close (relative) the averaged period must sit to a whole number of
/// quanta for the lock to engage.
const LOCK_TOLERANCE: f64 = 0.02;
/// How far (in quanta) a frame may sit from the display's usual one and still
/// be taken for it.
const SNAP_TOLERANCE: f64 = 0.75;
/// The share of the carry that is let go each frame, so a display a little
/// off the tick's rate builds no debt of whole quanta: at [`LOCK_TOLERANCE`]
/// the carry stands at a sixth of one.
const CARRY_LEAK: f64 = 1.0 / 8.0;

impl SimStepper {
    pub fn new() -> Self {
        Self::default()
    }

    /// Tick at `rate` from here on: the backlog is dropped and the display
    /// lock re-measured against the new tick.
    pub fn set_rate(&mut self, rate: VsyncRate) {
        *self = Self {
            tick_secs: rate.tick_secs(),
            ..Self::default()
        };
    }

    /// One tick, seconds.
    pub fn tick_secs(&self) -> f64 {
        self.tick_secs
    }

    /// Add `elapsed_secs` of wall time and return how many ticks to run now.
    ///
    /// The backlog is clamped to [`MAX_BACKLOG_TICKS`] ticks **before** it
    /// drains, so the return never exceeds that and no remainder above it
    /// survives into the next frame. A negative or non-finite delta (a clock
    /// that stepped backwards) adds nothing.
    ///
    /// Under the display lock ([`Self::locked_quantum`]) the delta is first
    /// snapped to a whole number of the display's quanta, so the measured
    /// jitter cannot move a tick to a neighbouring frame.
    pub fn drain(&mut self, elapsed_secs: f64) -> u32 {
        if elapsed_secs.is_finite() && elapsed_secs > 0.0 {
            self.note_period(elapsed_secs);
            self.accum += self.snapped(elapsed_secs);
        }
        let cap = f64::from(MAX_BACKLOG_TICKS) * self.tick_secs;
        if self.accum > cap {
            self.accum = cap;
        }
        // Whole ticks elapsed. The epsilon keeps a delta that is exactly a
        // tick in decimal (16.666.. ms) from flooring to zero on rounding.
        let ticks = ((self.accum + 1e-9) / self.tick_secs).floor() as u32;
        let ticks = ticks.min(MAX_BACKLOG_TICKS);
        self.accum -= f64::from(ticks) * self.tick_secs;
        ticks
    }

    /// Fold one frame's delta into the period average.
    fn note_period(&mut self, dt: f64) {
        if self.frames == 0 {
            self.period = dt;
        } else if dt < 1.5 * self.period {
            self.period += (dt - self.period) * PERIOD_WEIGHT;
        } else {
            // A dropped frame or a stall says nothing of the refresh. A run
            // of them does: the window moved to a slower display, or the
            // display dropped its rate.
            self.slow += 1;
            self.slow_secs += dt;
            if self.slow < LOCK_WARMUP_FRAMES {
                return;
            }
            self.period = self.slow_secs / f64::from(self.slow);
            self.frames = self.slow;
        }
        self.slow = 0;
        self.slow_secs = 0.0;
        self.frames = self.frames.saturating_add(1);
    }

    /// The display lock: once the averaged frame period is within
    /// [`LOCK_TOLERANCE`] of a whole number of quanta `TICK_SECS / k`
    /// (`k` in `1..=4`, smallest first), that quantum. `None` before the
    /// average settles and for a refresh with no such relation (144 Hz).
    pub fn locked_quantum(&self) -> Option<f64> {
        if self.frames < LOCK_WARMUP_FRAMES || self.period <= 0.0 {
            return None;
        }
        (1..=4u32).find_map(|k| {
            let q = self.tick_secs / f64::from(k);
            let n = (self.period / q).round();
            (n >= 1.0 && (self.period - n * q).abs() <= LOCK_TOLERANCE * self.period).then_some(q)
        })
    }

    /// `dt` as whole quanta under the display lock; `dt` otherwise.
    ///
    /// The delta is read with what the frames before it left
    /// ([`Self::carry`]), and taken for the display's usual frame while it is
    /// within [`SNAP_TOLERANCE`] of one. Snapping each delta by itself kept
    /// some of a jittering clock's early frames and not the late ones that
    /// made up for them, and ran a 90 Hz display's game 0.3 % slow.
    fn snapped(&mut self, dt: f64) -> f64 {
        let Some(q) = self.locked_quantum() else {
            return dt + std::mem::take(&mut self.carry);
        };
        if dt > f64::from(MAX_BACKLOG_TICKS) * self.tick_secs {
            self.carry = 0.0;
            return dt;
        }
        let at = (dt + self.carry) / q;
        let usual = (self.period / q).round();
        let n = if (at - usual).abs() <= SNAP_TOLERANCE {
            usual
        } else {
            at.round().max(0.0)
        };
        self.carry = (at - n) * q * (1.0 - CARRY_LEAK);
        n * q
    }

    /// Drop the undrained backlog (pause, single-step, a scene rebuild the
    /// host timed separately).
    pub fn resync(&mut self) {
        self.accum = 0.0;
        self.carry = 0.0;
    }

    /// Undrained wall time, seconds.
    pub fn backlog_secs(&self) -> f64 {
        self.accum.max(0.0)
    }
}

/// How evenly ticks land on display frames, for a pacing report: the count
/// of frames from one tick to the next (`gaps[n]`, `n` capped at 5; a frame
/// that runs `t > 1` ticks adds `t - 1` gaps of 0). A steady 60 Hz display
/// shows only gaps of 1, a steady 120 Hz one only gaps of 2; anything else
/// is judder.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PacingStats {
    since_tick: u32,
    frames: u32,
    gaps: [u32; 6],
}

impl PacingStats {
    /// Frames a report covers.
    pub const WINDOW: u32 = 600;

    /// Note one display frame that ran `ticks` ticks under `quantum` (the
    /// stepper's [`SimStepper::locked_quantum`]); every [`Self::WINDOW`]
    /// frames, the report line, after which the counts start again.
    pub fn frame(&mut self, ticks: u32, quantum: Option<f64>) -> Option<String> {
        self.frames += 1;
        self.since_tick += 1;
        if ticks > 0 {
            self.gaps[self.since_tick.min(5) as usize] += 1;
            self.gaps[0] += ticks - 1;
            self.since_tick = 0;
        }
        if self.frames < Self::WINDOW {
            return None;
        }
        let line = format!(
            "frame pacing: {} frames, frames per tick {:?} (0..5+), display lock {}",
            self.frames,
            self.gaps,
            quantum.map_or("off".to_string(), |q| format!("{:.2} ms", q * 1e3))
        );
        *self = Self::default();
        Some(line)
    }
}

/// The camera's half of a world tick, before it: return a free-roam camera
/// to the follow default, then publish the compass azimuth the d-pad remap
/// reads **this** tick - `azimuth_override` when the host has a heading the
/// engine camera cannot know (VR first-person gaze, the page's debug orbit),
/// else the camera's own ([`Camera::compass_azimuth_units`]).
///
/// The native session always ran this before `legaia_engine_scene_host::scene_host::SceneHost::tick`;
/// the browser page ran it after, so its locomotion read the azimuth the
/// camera had one tick earlier.
pub fn camera_before_world_tick<W: FrameStepWorld + ?Sized>(
    camera: &mut Camera,
    world: &mut W,
    azimuth_override: Option<u16>,
) {
    camera.reset_for_free_roam(world);
    let az = azimuth_override.unwrap_or_else(|| camera.compass_azimuth_units_for(world));
    world.set_camera_azimuth(az % 4096);
    // Retail's remap rotates by the scene's authored octant, not by the view:
    // the two part on the follow cameras that sweep (`town01_field_card_boot`
    // yaw `-260`, octant `0`; `kor3_field_route_walk` yaw `511`, octant `6`).
    // A view the player or a host has turned has no authored octant to read.
    world.set_pad_octant_live(
        azimuth_override.is_none() && camera.manual_orbit == 0.0 && camera.render_yaw_bias != 0.0,
    );
    // The focus the camera last stored (`_DAT_80089118` / `_DAT_80089120`):
    // the positional sound emitters measure their box against it, and move-VM
    // ext `0x24` parts seat on it.
    let focus = camera.globals.focus_stored();
    world.set_camera_focus_stored(focus[0], focus[2]);
}

/// The camera's half of a world tick, after it: fold this tick's op-`0x45`
/// events into the controller, advance the retail camera globals, and on a
/// scene entry reset them (`FUN_80025C24`) so the departing scene's shot
/// cannot leak into the next - and on a battle's return to the field, which
/// retail runs through the same field init.
///
/// REF: FUN_80025C24, FUN_801D6704
pub fn camera_after_world_tick<W: FrameStepWorld + ?Sized>(
    camera: &mut Camera,
    world: &mut W,
    scene_entered: bool,
) {
    // A battle that returned to the field / overworld this tick re-enters
    // field mode in retail, whose init runs the same reset (`FUN_801D6704`
    // -> `FUN_80025C24` at `0x801D698C`). It runs ahead of this tick's camera
    // step so the arrival snap it arms lands on the first field frame: the
    // camera ticked through the fight with the party's battle seat as its
    // follow target, and the overworld's standing-player ease would
    // otherwise hold that focus (clamped to the region corner) until the
    // player moved.
    let mark = camera.present_mark();
    if world.take_field_camera_reseat() {
        camera.reset_globals_for_battle_return();
    }
    camera.route_camera_events(world);
    camera.tick_on_stream(world);
    camera.publish_frame_view(world);
    if scene_entered {
        camera.reset_globals_for_scene_entry();
    }
    // The smooth camera's record of the move this tick made (presentation
    // only; `Camera::led_delta` reads it on the draw side).
    camera.observe_present(world, mark);
}

/// A scripted shot's view: the live camera globals.
///
/// Retail has one pose. An `apply == 0` Configure writes the ten globals, an
/// `apply != 0` one hands the mover `(live, target)` pairs, and `FUN_800172C0`
/// builds the frame's view from the globals whichever ran
/// ([`Camera::tick`] steps the mover on display frames). A second glide kept
/// beside them, armed by comparing targets on the frame a host looked, missed
/// any shot that opened on a snap and a glide in one slice: `taiku2`'s
/// arrival runs `45 07 .. 00 00` and `45 07 .. 58 02` back to back, and the
/// frame stood on the 600-frame glide's end pose from its first frame.
///
/// `target` (`camera_view::cutscene_view`) answers only for the two globals
/// with no usable value: an eye depth or `H` of `0` is the reset state, not a
/// shot.
///
/// REF: FUN_800172C0, FUN_801DC0BC, FUN_801DE084
pub fn scripted_view(camera: &Camera, target: FieldCameraView) -> FieldCameraView {
    scripted_view_led(camera, target, DrawLead::NONE)
}

/// [`scripted_view`] drawn `lead` into the game frame
/// ([`Camera::led_delta`]): the smooth camera's per-vsync sample of an
/// in-flight glide. [`DrawLead::NONE`] is [`scripted_view`]; a host draws
/// through this and hands anything the simulation reads back (the fog
/// pool's shot) the unled view.
pub fn scripted_view_led(
    camera: &Camera,
    target: FieldCameraView,
    lead: DrawLead,
) -> FieldCameraView {
    use crate::camera::CUTSCENE_WORLD_SCALE as S;
    let g = &camera.globals;
    let d = camera.led_delta(lead);
    let axis = |k: usize| g.0[k] as f32 + d[k];
    let angle = |k: usize| axis(k) / 4096.0 * std::f32::consts::TAU;
    // The distance preset on its way out of the shot ([`Camera::knob_blend`]);
    // `1` for the shot itself. The other settings pivot on the player, so the
    // resolver lays them over (`camera_view::resolve_field_camera_led`).
    let preset = camera.blended_distance_scale();
    FieldCameraView {
        focus: [-axis(6), axis(7), -axis(8)],
        pitch: angle(0),
        yaw: angle(1),
        roll: angle(2),
        h: if g.h() > 1 { axis(9) } else { target.h },
        tr_eye: [
            axis(3) / S,
            axis(4) / S,
            crate::camera::preset_depth(
                if g.0[5].abs() > 1 {
                    axis(5) / S
                } else {
                    target.tr_eye[2]
                },
                preset,
            ),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: f64 = 1.0 / 1000.0;

    /// The world runs at retail speed at any refresh: 1 s of wall time is
    /// 60 ticks at 30, 60, 120 and 144 Hz.
    #[test]
    fn one_second_is_sixty_ticks_at_any_refresh() {
        for hz in [30.0f64, 60.0, 75.0, 120.0, 144.0, 240.0] {
            let mut s = SimStepper::new();
            let frames = hz as u32;
            let total: u32 = (0..frames).map(|_| s.drain(1.0 / hz)).sum();
            assert!(
                (59..=60).contains(&total),
                "{hz} Hz ran {total} ticks in one second"
            );
        }
    }

    /// A stall returns at most four ticks, and none of it carries over: the
    /// next ordinary frame runs one tick, not another burst.
    #[test]
    fn a_stall_is_clamped_and_its_excess_dropped() {
        let mut s = SimStepper::new();
        assert_eq!(s.drain(2.0), MAX_BACKLOG_TICKS);
        assert!(s.backlog_secs() < TICK_SECS);
        assert_eq!(s.drain(16.7 * MS), 1);
    }

    /// Sustained slow frames (a host that renders at 10 Hz) run four ticks a
    /// frame and never build a backlog - the game runs slow, as retail does
    /// under load, instead of the accumulator growing without bound.
    #[test]
    fn slow_frames_do_not_accumulate_backlog() {
        let mut s = SimStepper::new();
        for _ in 0..100 {
            assert_eq!(s.drain(100.0 * MS), MAX_BACKLOG_TICKS);
            assert!(s.backlog_secs() <= f64::from(MAX_BACKLOG_TICKS) * TICK_SECS);
        }
    }

    /// A deterministic jitter of up to +-`amp` seconds around `period`.
    fn jittered(period: f64, amp: f64, i: u32) -> f64 {
        let x = (i.wrapping_mul(2_654_435_761) >> 8) as f64 / f64::from(1u32 << 24);
        period + (x * 2.0 - 1.0) * amp
    }

    /// The ticks of `frames` frames after a warm-up, at `hz` with `jitter`.
    fn cadence(hz: f64, jitter: f64, frames: u32) -> Vec<u32> {
        let mut s = SimStepper::new();
        for i in 0..120 {
            s.drain(jittered(1.0 / hz, jitter, i));
        }
        (0..frames)
            .map(|i| s.drain(jittered(1.0 / hz, jitter, i + 1000)))
            .collect()
    }

    /// A 60 Hz display with a millisecond of measuring jitter runs exactly
    /// one tick every frame: no 0-2 pairs.
    #[test]
    fn a_jittery_60_hz_display_runs_one_tick_a_frame() {
        assert!(cadence(60.0, 1.5 * MS, 600).iter().all(|&t| t == 1));
        assert!(cadence(59.94, 1.5 * MS, 600).iter().all(|&t| t == 1));
    }

    /// On the PAL clock a 50 Hz display runs one tick a frame, and a 60 Hz
    /// one runs fifty ticks a second, not sixty.
    #[test]
    fn the_pal_clock_runs_fifty_ticks_a_second() {
        let run = |hz: f64, frames: u32| {
            let mut s = SimStepper::new();
            s.set_rate(VsyncRate::Pal);
            (0..frames)
                .map(|i| s.drain(jittered(1.0 / hz, MS, i)))
                .collect::<Vec<u32>>()
        };
        let fifty = run(50.0, 600);
        assert!(fifty[60..].iter().all(|&t| t == 1));
        let sixty: u32 = run(60.0, 600).iter().sum();
        assert!((499..=501).contains(&sixty), "{sixty} ticks in ten seconds");
        assert_eq!(SimStepper::new().tick_secs(), TICK_SECS);
    }

    /// A 120 Hz display runs one tick every second frame, strictly
    /// alternating, whatever the jitter.
    #[test]
    fn a_jittery_120_hz_display_alternates_ticks() {
        let c = cadence(120.0, 1.5 * MS, 600);
        assert!(c.iter().all(|&t| t <= 1));
        assert!(c.windows(2).all(|w| w[0] + w[1] == 1), "{c:?}");
        let c = cadence(240.0, 0.8 * MS, 600);
        assert!(c.chunks(4).all(|w| w.iter().sum::<u32>() == 1), "{c:?}");
    }

    /// A redraw's clock is read up to a millisecond or two after the vsync, so
    /// a late frame is followed by a short one: at every refresh the game
    /// keeps the wall's speed, frames missed now and then included.
    #[test]
    fn a_late_clock_costs_the_game_no_speed() {
        for hz in [59.94, 60.0, 72.0, 90.0, 120.0, 144.0, 165.0, 240.0] {
            for missed in [u32::MAX, 97] {
                let (mut s, mut wall, mut late, mut ticks) = (SimStepper::new(), 0.0, 0.0, 0);
                for i in 0..(hz * 60.0) as u32 {
                    let now = jittered(0.0, 1.5 * MS, i);
                    let n = 1 + u32::from(i % missed == missed - 1);
                    let dt = f64::from(n) / hz + now - late;
                    late = now;
                    wall += dt;
                    ticks += s.drain(dt);
                }
                let speed = f64::from(ticks) * TICK_SECS / wall;
                assert!((speed - 1.0).abs() < 0.0015, "{hz} Hz /{missed}: {speed}");
            }
        }
    }

    /// 144 Hz has no whole-number relation to the tick: no lock, and the
    /// plain accumulation keeps retail speed (2.4 frames a tick).
    #[test]
    fn a_144_hz_display_is_not_locked() {
        let mut s = SimStepper::new();
        for _ in 0..200 {
            s.drain(1.0 / 144.0);
        }
        assert_eq!(s.locked_quantum(), None);
        let total: u32 = (0..144).map(|_| s.drain(1.0 / 144.0)).sum();
        assert!((59..=61).contains(&total), "{total}");
    }

    /// The window dragged from a 144 Hz monitor to a 60 Hz one, or a laptop
    /// that drops its panel's rate on battery: every frame is then over twice
    /// the period measured before, and the lock follows it all the same.
    #[test]
    fn the_lock_follows_the_window_to_a_slower_display() {
        for from in [144.0f64, 165.0, 240.0] {
            let mut s = SimStepper::new();
            for _ in 0..600 {
                s.drain(1.0 / from);
            }
            let jitter = [-1.5, 0.9, 1.4, -0.7, 0.2, -1.1];
            let mut last = Vec::new();
            for f in 0..600 {
                let n = s.drain(TICK_SECS + jitter[f % jitter.len()] * MS);
                if f >= 60 {
                    last.push(n);
                }
            }
            assert!(last.iter().all(|&n| n == 1), "from {from} Hz: {last:?}");
        }
    }

    /// A dropped frame at 60 Hz (a 33 ms delta) runs two ticks and the
    /// lock holds; a stall does not move the period average.
    #[test]
    fn a_dropped_frame_runs_two_ticks_under_the_lock() {
        let mut s = SimStepper::new();
        for _ in 0..60 {
            s.drain(1.0 / 60.0);
        }
        assert!(s.locked_quantum().is_some());
        assert_eq!(s.drain(2.0 / 60.0 + 0.7 * MS), 2);
        assert_eq!(s.drain(0.5), MAX_BACKLOG_TICKS);
        assert_eq!(s.locked_quantum(), Some(TICK_SECS));
        assert_eq!(s.drain(1.0 / 60.0 - MS), 1);
    }

    #[test]
    fn pacing_stats_count_frames_between_ticks() {
        let mut p = PacingStats::default();
        let mut line = None;
        for i in 0..PacingStats::WINDOW {
            line = p
                .frame(u32::from(i % 2 == 1), Some(TICK_SECS / 2.0))
                .or(line);
        }
        let line = line.expect("a report after the window");
        assert!(line.contains("[0, 0, 300, 0, 0, 0]"), "{line}");
        assert!(line.contains("8.33 ms"), "{line}");
    }

    #[test]
    fn resync_and_backwards_clocks_add_nothing() {
        let mut s = SimStepper::new();
        s.drain(10.0 * MS);
        s.resync();
        assert_eq!(s.drain(10.0 * MS), 0);
        assert_eq!(s.drain(-5.0), 0);
        assert_eq!(s.drain(f64::NAN), 0);
        assert_eq!(s.drain(7.0 * MS), 1);
    }

    fn target() -> FieldCameraView {
        FieldCameraView {
            focus: [0.0; 3],
            pitch: 0.0,
            yaw: 0.0,
            roll: 0.0,
            h: 512.0,
            tr_eye: [0.0, 0.0, 2000.0],
        }
    }

    /// `taiku2`'s arrival: the snap and the 600-frame glide run in one slice,
    /// and half way along the frame stands half way along, not on the end
    /// pose the merged staging holds.
    #[test]
    fn a_snap_and_a_glide_in_one_slice_draw_the_glide() {
        let mut cam = Camera::default();
        cam.globals.0 = [80, -900, 0, -3860, 323, 28864, -1984, 0, -2272, 536];
        let mut mv = legaia_engine_camera::camera_mover::CameraMover::default();
        mv.arm(
            cam.globals.0,
            [60, -940, 0, 380, -908, 28864, -1984, 0, -2272, 536],
            600,
            1,
        );
        cam.mover = Some(mv);
        cam.align_glide_frames_left(300);
        let v = scripted_view(&cam, target());
        let to_units = v.pitch / std::f32::consts::TAU * 4096.0;
        assert!((to_units - 70.0).abs() < 0.01, "{to_units}");
        assert!((v.tr_eye[0] - -1740.0 / 6.0).abs() < 0.01);
        assert_eq!(v.h, 536.0);
        assert_eq!(v.focus, [1984.0, 0.0, 2272.0]);
    }

    /// The reset state's zero depth and `H` are not a shot.
    #[test]
    fn a_zero_depth_and_h_fall_back_to_the_staged_target() {
        let mut cam = Camera::default();
        cam.globals.0[5] = 0;
        cam.globals.0[9] = 0;
        let v = scripted_view(&cam, target());
        assert_eq!(v.h, 512.0);
        assert_eq!(v.tr_eye[2], 2000.0);
    }

    /// The unled draw is the stored shot, and a lead moves the drawn shot
    /// along the glide while the camera itself stays put.
    #[test]
    fn a_led_shot_draws_the_glide_between_frames() {
        let mut camera = Camera::default();
        let mut mv = legaia_engine_camera::camera_mover::CameraMover::default();
        mv.arm(
            [300, 0, 0, 0, 1200, 12000, 0, 0, 0, 512],
            [300, 400, 0, 0, 1200, 6000, 0, 0, 0, 512],
            120,
            1,
        );
        mv.tick(40);
        mv.write_globals(&mut camera.globals.0);
        camera.mover = Some(mv);
        let t = target();
        assert_eq!(
            scripted_view_led(&camera, t, DrawLead::NONE),
            scripted_view(&camera, t)
        );
        let stored = scripted_view(&camera, t);
        let led = scripted_view_led(
            &camera,
            t,
            DrawLead {
                phase: 0.5,
                dt: 4,
                lag: 0.0,
                ..DrawLead::NONE
            },
        );
        assert!(led.yaw > stored.yaw);
        assert!(led.tr_eye[2] < stored.tr_eye[2]);
        assert_eq!(led.pitch, stored.pitch);
        assert_eq!(scripted_view(&camera, t), stored);
    }
}
