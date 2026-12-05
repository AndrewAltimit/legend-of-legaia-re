//! The battle-entry sweep: the camera move the SCUS frame driver runs before
//! the battle tick takes over.

use super::camera::Glide;
use super::*;

/// The pitch battle init seeds (`li v0,0x3c ; sh v0,-0x4870(at)` at
/// `0x80055E50..0x80055E60`, into `0x8007B790`).
pub const ENTRY_PITCH: f32 = 0x3C as f32;
/// The translation trio battle init seeds into `0x800840B8/BC/C0`
/// (`0x80055E64..0x80055E90`), already in the globals' prescaled units.
pub const ENTRY_TR: [f32; 3] = [0.0, 0x500 as f32, 0x1C00 as f32];
/// The entry counter `gp+0x330` (`0x8007B648`) when the sweep starts: the
/// frame driver loads the fight below it and sweeps from here.
pub const ENTRY_COUNTER_START: u32 = 0x80;
/// The counter value from which the frame driver re-arms case 2 instead of
/// drifting (`sltiu v0,v0,0xa2` at `0x80046F84`).
pub const ENTRY_CASE2_FROM: u32 = 0xA2;
/// The last counter value the sweep runs at: past it the driver parks the
/// counter at `0xFF` and calls the battle tick from then on
/// (`sltiu v0,v0,0xc1` at `0x80046FFC`).
pub const ENTRY_COUNTER_LAST: u32 = 0xC0;
/// The drift below [`ENTRY_CASE2_FROM`], per display frame: TR y `+0x30`
/// and TR z `-0x40` (`(fs * 3) << 4` / `fs << 6` at `0x80046FA4..0x80046FDC`).
pub const ENTRY_DRIFT_TR_Y: f32 = 0x30 as f32;
pub const ENTRY_DRIFT_TR_Z: f32 = 0x40 as f32;
/// The first counter value of the sweep's measured passes. The game-mode
/// transition `FUN_80016230` zeroes the frame-time ring (`0x80016234..0x80016274`),
/// so the sweep's opening passes run on a step of `1` whatever the fight costs,
/// and the stage loader's own pass (the first at `0x84` or more, `0x80046F04`)
/// is the last of them: a walked encounter filmed a vsync at a time reads the
/// counter `0x80`, `0x82`, `0x83`, `0x84`, `0x85` and then climbs by the fight's
/// step, and both PCSX-Redux openings (`0x97` on a step of `3` and on a step of
/// `2`) stand a whole number of steps past `0x85`.
pub const ENTRY_MEASURED_FROM: u32 = 0x85;
/// The entry counter from which the frame driver seats the fight: its first
/// pass at this value or more calls the stage loader `FUN_800513F0`
/// (`sltiu v0,a0,0x84` at `0x80046F04`, `jal 0x800513f0` at `0x80046F74`,
/// once, behind `ctx[+0x11]`).
pub const ENTRY_STAGE_LOAD_FROM: u32 = 0x84;

/// Which sweep pass is the stage loader's, counted from `1`, when the first
/// pass runs on `first_step`: the passes that open below
/// [`ENTRY_STAGE_LOAD_FROM`] (the first on `first_step`, the rest on `1`) and
/// the one after them. Each pass draws the driver's discard at its head
/// (`0x80046D2C`), so the loader's own draws stand behind that many: `5` on a
/// first step of `1`, `4` on `2`, `2` on `4`.
pub const fn entry_stage_load_pass(first_step: u8) -> u8 {
    let first = if first_step == 0 {
        1
    } else {
        first_step as u32
    };
    let mut counter = ENTRY_COUNTER_START;
    let mut pass = 1u8;
    while counter < ENTRY_STAGE_LOAD_FROM {
        counter += if counter == ENTRY_COUNTER_START {
            first
        } else {
            1
        };
        pass += 1;
    }
    pass
}

/// The step of the sweep's first pass when nothing priced the frame ahead of
/// it (a fight seated without its intro). Retail's is the one the intro's
/// completion frame left in `0x1F800393`, which the pacer has not yet rebuilt
/// from the zeroed ring ([`BattleCamera::set_entry_first_step`]):
/// `rim_elm_queen_bee_battle` reads `2`.
pub const ENTRY_FIRST_PASS_STEP: u8 = 2;
/// Case 2's TR (`0x801D5BB0..0x801D5BD0`): `(0, 0x600, 0x700)`, raw z.
pub const ENTRY_CASE2_TR_Y: f32 = 0x600 as f32;
pub const ENTRY_CASE2_TR_Z_RAW: i32 = 0x700;
/// Case 2's tween duration (`li a3,0xc` at `0x801D5BBC`).
pub const ENTRY_CASE2_FRAMES: u32 = 0xC;

impl BattleCamera {
    /// Start the battle-entry sweep from battle init's seeded pose.
    ///
    /// Battle init `FUN_80055B6C` writes the camera globals - pitch `0x3C`,
    /// roll `0`, TR `(0, 0x500, 0x1C00)` (`0x80055E50..0x80055E90`), and
    /// zeroes the yaw `0x8007B792` (`0x80055E84`). The port does too: an
    /// off-axis entry azimuth ([`battle_entry_yaw`]) is set aside for the
    /// hand-over to case 9, so the sweep and the name hold frame the enemy
    /// party down the seat axis as retail's do. The SCUS frame driver
    /// `FUN_80046A20` then owns the camera until its entry counter `gp+0x330`
    /// passes `0xC0` (`0x80046EEC..0x8004700C`), and only then calls the
    /// battle tick `FUN_801D0748`:
    ///
    /// - counter `0x80..0xA1`: TR y `+= 0x30 * fs`, TR z `-= 0x40 * fs` - the
    ///   camera rises and pulls in;
    /// - counter `0xA2..=0xC0`: `FUN_801D5854(0, 2)` every pass - case 2's
    ///   pitch `0`, yaw `0`, TR `(0, 0x600, 0x700)` on the origin over
    ///   `a3 = 0xC`, re-armed each pass, so the camera eases toward it;
    ///
    /// with the counter advancing by the frame step `fs` each pass. Two
    /// captures of the sparring fight's entry pin it:
    /// `v0_1_battle_loading_tetsu` (counter `0x84`) reads pitch `60`,
    /// TR `(0, 1472, 6912)` - four frames of drift - and `s5_tetsu_battle`
    /// (`0xAF`) pitch `16`, TR `(0, 2010, 3552)`, the case-2 step table
    /// armed against the origin.
    ///
    /// REF: FUN_80055B6C, FUN_80046A20, FUN_801D5854 (case 2)
    pub fn start_entry_sweep(&mut self) {
        let yaw = self.pose.yaw.rem_euclid(4096.0);
        self.entry_off_axis_yaw = (yaw != 0.0).then_some(yaw);
        self.pose = BattleCamPose {
            pitch: ENTRY_PITCH,
            yaw: 0.0,
            tr: ENTRY_TR,
            focus: [0.0; 3],
            roll: 0.0,
        };
        self.glides.clear();
        self.entry_sweep = Some(ENTRY_COUNTER_START);
    }

    /// Run the sweep's first pass on `step`: the step the frame ahead of the
    /// fight left in `0x1F800393` (the intro's completion frame, priced by the
    /// world). The game-mode transition `FUN_80016230` zeroes the cost ring
    /// (`0x80016234..0x80016274`) but not the step byte, so the first pass
    /// runs on it, and the passes after it on the zeroed ring's `1`.
    /// REF: FUN_80016B6C, FUN_80016230
    pub fn set_entry_first_step(&mut self, step: Option<u8>) {
        self.entry_first_step = step.map(|s| s.max(1));
    }

    /// The entry counter `gp+0x330` while the sweep runs, `None` once the
    /// battle tick owns the camera.
    pub fn entry_sweep_counter(&self) -> Option<u32> {
        self.entry_sweep
    }

    /// The frame step of the sweep pass that starts on `counter`: the fight's
    /// own from [`ENTRY_MEASURED_FROM`], and below it the opening passes'
    /// ([`ENTRY_FIRST_PASS_STEP`], then `1` up to and through the stage
    /// load). Never more than the fight's step, so a per-vsync cadence keeps
    /// its `1`.
    fn entry_pass_step_at(&self, counter: u32) -> u8 {
        let step = self.frame_step.max(1);
        if counter >= ENTRY_MEASURED_FROM {
            step
        } else if counter == ENTRY_COUNTER_START {
            match self.entry_first_step {
                Some(first) => first,
                None => step.min(ENTRY_FIRST_PASS_STEP),
            }
        } else {
            1
        }
    }

    /// The frame step of the sweep's next pass while it is one of the opening
    /// passes below [`ENTRY_MEASURED_FROM`], for the frame driver's other
    /// per-pass work (the stage colour ramp); `None` on every other pass.
    pub fn entry_sweep_opening_step(&self) -> Option<u8> {
        self.entry_sweep
            .filter(|&c| c < ENTRY_MEASURED_FROM)
            .map(|c| self.entry_pass_step_at(c))
    }

    /// One camera step ([`BattleCamera::frame_step`] display frames) of the
    /// entry sweep. Returns
    /// `false` once the sweep is over.
    pub(super) fn step_entry_sweep(&mut self) -> bool {
        if self.entry_hold {
            if self.open_held && matches!(self.phase, BattleCamPhase::Menu) {
                self.step_entry_close_in();
                return true;
            }
            self.entry_hold = false;
            self.hand_over_from_entry_sweep();
            return false;
        }
        let Some(counter) = self.entry_sweep else {
            return false;
        };
        // Retail's battle tick does not run until the sweep is over, so no
        // surface or action can open under it. The port's tick does not
        // wait: a phase past the opening's own ends the sweep early, and
        // the battle tick's framing takes the camera from where it stands.
        if !matches!(self.phase, BattleCamPhase::Menu | BattleCamPhase::Dialogue) {
            self.entry_sweep = None;
            self.entry_hold = false;
            self.hand_over_from_entry_sweep();
            return false;
        }
        let step = self.entry_pass_step_at(counter);
        let fs = f32::from(step);
        if counter < ENTRY_CASE2_FROM {
            self.pose.tr[1] += ENTRY_DRIFT_TR_Y * fs;
            self.pose.tr[2] -= ENTRY_DRIFT_TR_Z * fs;
        } else {
            self.step_entry_close_in();
        }
        let next = counter + u32::from(step);
        if next > ENTRY_COUNTER_LAST {
            self.entry_sweep = None;
            if self.open_held && matches!(self.phase, BattleCamPhase::Menu) {
                self.entry_hold = true;
            } else {
                self.hand_over_from_entry_sweep();
            }
        } else {
            self.entry_sweep = Some(next);
        }
        true
    }

    /// One pass of `FUN_801D5854(0, 2)`'s chase of the close-in. The case
    /// builds its rotation target from the prologue's zeroed `sp+0x10..0x14`
    /// (`0x801D58AC..0x801D58B4`) and stores only TR y / z
    /// (`0x801D5BC0..0x801D5BD0`), so it aims at pitch `0`, yaw `0`.
    fn step_entry_close_in(&mut self) {
        let target = BattleCamPose {
            pitch: 0.0,
            yaw: 0.0,
            tr: [0.0, ENTRY_CASE2_TR_Y, prescale_tr_z(ENTRY_CASE2_TR_Z_RAW)],
            focus: [0.0; 3],
            roll: 0.0,
        };
        let mut from = self.pose;
        let g = Glide::chase(
            &mut from,
            target,
            ENTRY_CASE2_TR_Z_RAW,
            ENTRY_CASE2_FRAMES,
            f32::from(self.frame_step),
        );
        self.pose = from;
        self.step_components(&g);
        self.pose.yaw = self.pose.yaw.rem_euclid(4096.0);
    }

    /// The battle tick's first framing after the sweep: the tutorial's
    /// dialogue close-up is a cut (PROT 0967's shot over `1` frame); any
    /// other opening re-arms case 9's far framing over its `a3 = 0xE` from
    /// wherever the sweep left the camera, with the orbit owning the yaw.
    /// With an off-axis entry azimuth set aside (a port judgement,
    /// [`battle_entry_yaw`]) that glide also swings the yaw out to it, and
    /// the orbit runs on from there.
    fn hand_over_from_entry_sweep(&mut self) {
        self.glides.clear();
        let off_axis = self.entry_off_axis_yaw.take();
        match self.phase {
            BattleCamPhase::Dialogue => self.pose = dialogue_pose(self.formation),
            BattleCamPhase::Menu => {
                let mut from = self.pose;
                let mut target = self.menu_pose();
                if let Some(yaw) = off_axis {
                    target.yaw = yaw;
                }
                let g = Glide::linear(
                    &mut from,
                    target,
                    menu_raw_z(self.formation),
                    self.steps_of(SWING_RETURN_STEPS),
                    off_axis.is_some(),
                );
                self.pose = from;
                self.glides.push_back(g);
                self.menu_glide_from = Some((from, MENU_GLIDE_FRAMES));
            }
            // An action already running is re-framed every pass.
            BattleCamPhase::Action | BattleCamPhase::Recover | BattleCamPhase::ActionEnd => {}
            p @ (BattleCamPhase::Submenu
            | BattleCamPhase::TargetEnemy
            | BattleCamPhase::TargetAlly) => {
                self.phase = BattleCamPhase::Menu;
                self.set_phase(p);
            }
        }
    }
}
