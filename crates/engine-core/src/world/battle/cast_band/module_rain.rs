//! PROT 0920's (Slippery) **Deadly Rain**: the module words its arms write,
//! the per-frame routine the battle draw tick calls while the budget is
//! non-zero, and the streaks both hosts draw.

use super::*;
use legaia_engine_battle_loop::cast_fx_state::RainCall;
use legaia_engine_mode::mode::SceneMode;
use legaia_render_kernels::cast_rain::{RainCamera, RainLine};

/// What seating one splash part costs the rain's call (`FUN_80021B04` with
/// its first move-VM run): `1967..2104` cycles over `130` seatings.
const RAIN_SPLASH_SEAT_CYCLES: u64 = 2_035;

impl World {
    /// One call of PROT 0920's rain routine (`FUN_801F7B88`) - retail's
    /// per-actor battle draw tick makes it once a battle frame while the
    /// budget `_DAT_8007BDC0` is non-zero (`jal 0x801F7B88` at `0x800481A0`).
    /// The engine makes it once a battle frame after the module's own pass,
    /// at that frame's step, through the GTE state the draw tick leaves
    /// ([`RainCamera::battle`]) and on the world's one `rand()` stream. A
    /// call per vsync at rate `1` instead falls each drop a quarter as far
    /// per call at step `4` and rolls its spawns four times as often: the
    /// storm stood four times as dense as retail's.
    ///
    /// REF: FUN_801F7B88
    pub(in crate::world::battle::cast_band) fn step_module_rain(&mut self, closes_pass: bool) {
        if self.casting.module_rain.budget == 0 {
            self.casting.module_rain.frame = Default::default();
            return;
        }
        let facing = self
            .casting
            .summon_actor_slot
            .and_then(|s| self.actors.get(usize::from(s)))
            .map_or(0, |a| a.battle.facing_angle & 0xFFF);
        // The call's rate is the frame step `*(0x1F800393)` the routine reads
        // (`lbu` of `0x1F800393` scaling the drift and the `r << 6` drop), and
        // its spawn rolls are one per free record per call: a frame of `step`
        // vsyncs makes one call. On retail's cadence this pass is that frame's
        // one; on the per-vsync cadence only the tick that opens a frame calls.
        // A pass there is `step` one-vsync module ticks back to back
        // (`World::module_pass`), and the frame makes one call: made on
        // every tick, a step-`4` pass rolled its spawns four times (about
        // `4100` words a frame on the `0x92` film where retail draws `1031`).
        // The draw tick runs behind the module's whole pass, so the call
        // reads the words the pass leaves: the budget arm 6 drains `2 * step`
        // a pass (`0x801F70CC`) is the spawn odds, and the pass that seeds
        // it (arm 5's exit) already rains (`1033` words on its frame).
        let opens_frame = if self.toggles.battle_sm_frame_cadence {
            closes_pass
        } else {
            self.battle
                .frame_clock
                .ticks_into_frame(self.clock.display_frames)
                == 0
        };
        if !opens_frame {
            return;
        }
        let rate = self.battle_frame_step().max(1);
        self.casting.module_rain_due = Some(RainCall { rate, facing });
        // On retail's cadence the call waits for its place in the pass, the
        // draw tick (`World::run_due_module_rain`).
        if !self.toggles.battle_sm_frame_cadence {
            self.run_due_module_rain();
        }
    }

    /// The rain call the pass owes, made where retail's is: in the battle
    /// draw tick behind the Arts banner (`jal 0x801F7B88` at `0x800481A0`),
    /// past the whole of the module's pass. Its thousand-odd `rand()` words
    /// follow the hit's two on arm 9's leaving pass (a `--rand-callers`
    /// recording of `0x92` reads `0x801DD114`, `0x801DD268`, then the rain's);
    /// made ahead of the band's roll it dealt the hit other words, and every
    /// later drop with them.
    ///
    /// REF: FUN_800480D8, FUN_801F7B88
    pub(in crate::world) fn run_due_module_rain(&mut self) {
        let Some(RainCall { rate, facing }) = self.casting.module_rain_due.take() else {
            return;
        };
        // The view is this pass's, the camera tick behind it: read at the
        // module's pass it stood a pass back, and a panning arm (`0x92`'s arm
        // 7, TR x `-8` a vsync) drew every streak a few pixels along.
        let pose = self.battle_cam_pose();
        let i = |v: f32| v.round() as i32;
        let cam = RainCamera::battle(
            i(pose.pitch) as i16,
            i(pose.yaw) as i16,
            pose.tr.map(i),
            pose.focus.map(i),
        );
        let mut rain = std::mem::take(&mut self.casting.module_rain);
        rain.frame = rain
            .drops
            .step(rain.budget, rate, facing, rain.colour, &cam, || {
                self.next_rand()
            });
        // The splashes' seats stand in the parts' own work
        // (`part_cost::SEAT_CYCLES`), which the grounded table prices; the
        // console's rate was read over the whole call, seats in.
        let walk = u64::from(rain.frame.cycles);
        let cycles = walk + rain.frame.splashes.len() as u64 * RAIN_SPLASH_SEAT_CYCLES;
        self.battle.uncounted_cycles += walk;
        self.battle.uncounted_console_cycles +=
            cycles * legaia_engine_battle_loop::console_cost::RAIN_MILLI / 1000;
        // The splashes are read off the frame just made, so the state goes
        // back first: spawned off the taken (default) state, none ever seated.
        self.casting.module_rain = rain;
        self.casting.spawn_rain_splashes();
    }

    /// The streaks PROT 0920's rain routine drew on its last call, which
    /// `legaia_render_kernels::cast_rain::rain_line_prims` turns into the
    /// frame's primitives on both hosts. Empty outside a battle, outside a
    /// live cast, or while the routine is not being called.
    pub fn module_rain_lines(&self) -> &[RainLine] {
        if self.mode != SceneMode::Battle
            || self.casting.summon_stager.is_none()
            || self.casting.module_rain.budget == 0
        {
            return &[];
        }
        &self.casting.module_rain.frame.lines
    }
}
