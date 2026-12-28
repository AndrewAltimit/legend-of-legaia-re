//! The battle camera's state, glides and per-frame inputs.

use super::*;

/// Raw eye-space Z of the swing pose, before the projection prescale.
pub(super) const SWING_TR_Z_RAW: i32 = 0x800;

/// Over-the-shoulder swing pose the submenu exit passes through
/// (trace frames 163..173; yaw target is `4096` = `0` unwrapped upward from
/// `2288`). Retail case `1` orbits the acting actor like the close-up does,
/// so the focus is filled in per swing rather than baked here.
pub(super) const SWING_POSE: BattleCamPose = BattleCamPose {
    pitch: 256.0,
    yaw: 4096.0,
    tr: [0.0, 1536.0, prescale_tr_z(SWING_TR_Z_RAW)],
    focus: [0.0; 3],
    roll: 0.0,
};

/// Idle-orbit yaw decrement per camera step (`-4` units per 2 vsyncs
/// = -120 units/s; the mednafen menu state's yaw 3372 is an orbit sample).
pub(super) const ORBIT_STEP: f32 = 4.0;
/// Dialogue-dismiss glide rates (per step, clamped per component).
pub(super) const DIALOGUE_EXIT_PITCH_RATE: f32 = 6.0;
pub(super) const DIALOGUE_EXIT_Z_RATE: f32 = 864.0;
/// Step counts for the linear (arrive-together) glides.
pub(super) const SUBMENU_ENTER_STEPS: u32 = 6;
pub(super) const SUBMENU_SWING_STEPS: u32 = 6;
pub(super) const SWING_RETURN_STEPS: u32 = 7;
/// Case 9's tween duration in display frames, `a3 = 0xE` (`0x801D712C`).
pub(super) const MENU_GLIDE_FRAMES: u32 = 0xE;
/// The target-cursor framings (cases `1` / `3`, `a3 = 0xC`).
pub(super) const CURSOR_STEPS: u32 = 6;

/// One glide segment: per-component per-step rates toward `target`, each
/// component clamping independently. `yaw_glides` routes yaw through the
/// glide (shortest-arc, pre-unwrapped into `target.yaw`); when `false` the
/// idle orbit keeps owning yaw during the glide (the dialogue-dismiss law).
#[derive(Debug, Clone, Copy)]
pub(super) struct Glide {
    pub(super) target: BattleCamPose,
    /// Per-step absolute rates, in the order `FUN_801D829C` walks its nine
    /// components: `[pitch, yaw, tr.x, tr.y, tr.z, focus.x, focus.y, focus.z]`
    /// (roll is never driven, so it is dropped).
    pub(super) rate: [f32; 8],
    pub(super) yaw_glides: bool,
    /// `Some(n)`: an arrive-together glide over exactly `n` steps (the final
    /// step lands every component ON the target, so float rounding in the
    /// per-step rates can't leave a residue). `None`: a rate-clamped glide
    /// (each component clamps independently; done when all are at target).
    pub(super) steps_left: Option<u32>,
    /// A rate-clamped glide whose `rate` is retail's per-vsync increment,
    /// scaled by the camera step's frame step on each pass it walks (the
    /// summon module's shots, [`BattleCamera::arm_module_shot`]).
    pub(super) per_vsync: bool,
    /// The angle lanes' remaining arcs `[pitch, yaw]`, which the arming
    /// routine `FUN_80021248` seeds with the shortest arc from the live
    /// angle to the endpoint (`0x80021330..0x80021364`). The walker counts
    /// a per-vsync glide's angles down on these, not on the live value
    /// ([`Self::per_vsync`]).
    pub(super) angle_left: [f32; 2],
    /// The angle lanes' directions (`+1` / `-1`), the sign the arming
    /// routine gives each increment (`0x80021368..0x8002138C`).
    pub(super) angle_dir: [f32; 2],
    /// The translation and focus lanes' directions `[tr.x, tr.y, tr.z, focus.x,
    /// focus.y, focus.z]`, the sign of each increment in the builder's table:
    /// the walker adds it whatever side of the endpoint the live value reads
    /// and lands the lane once it is at or past it (`0x80021574..0x8002165C`).
    pub(super) lane_dir: [f32; 6],
    /// The frame step a chase glide's `rate` was scaled by as it was armed;
    /// `0` for a glide whose rate is no per-vsync increment's. The walker
    /// multiplies the increment by the step of the pass it runs on, so a
    /// tween left standing over a step change walks on the new one.
    pub(super) chase_step: f32,
}

impl Glide {
    /// Whether an arrive-together glide has taken its last step: it holds
    /// the pose it landed and moves nothing more.
    pub(super) fn landed(&self) -> bool {
        self.steps_left == Some(0)
    }

    /// Linear glide: every component arrives together after `steps` steps.
    ///
    /// The rate table is **retail's**. `build_camera_angle_tween` is
    /// `FUN_801D829C`, and its fourth argument is the glide's duration: it
    /// emits one integer per-frame increment per component
    /// (`ceil(|current - target| / duration)`) plus the 12-bit shortest-arc
    /// adjustment on the rotation pair, which is precisely the arrive-together
    /// law this walker wants. Calling it here means the engine holds one
    /// implementation of the stepping arithmetic instead of two, and steps on
    /// retail's rounding rather than on an exact float divide.
    ///
    /// `target_tr_z_raw` is the target's eye-space Z in **world** units - the
    /// space retail's framing cases pass, and the one input the builder
    /// converts (`(z << 8) / 0xA0`). The converted value is what the glide
    /// converges on, so the caller's `target.tr[2]` is overwritten with it.
    ///
    /// `from` is `&mut` for the same reason retail's `current` side is: the
    /// shortest-arc unwrap can move the *current* angle a full turn rather
    /// than the target, and the pose the walker steps has to see that.
    ///
    /// REF: FUN_801D829C
    pub(super) fn linear(
        from: &mut BattleCamPose,
        mut target: BattleCamPose,
        target_tr_z_raw: i32,
        steps: u32,
        yaw: bool,
    ) -> Self {
        use legaia_engine_camera::battle_camera::{CameraAngles, build_camera_angle_tween};

        let trio = |v: [f32; 3]| [v[0] as i16, v[1] as i16, v[2] as i16];
        let mut cur = CameraAngles {
            rotation: [from.pitch as i16, from.yaw as i16, 0],
            shake: trio(from.tr),
            focus: trio(from.focus),
        };
        let mut tgt = CameraAngles {
            rotation: [target.pitch as i16, target.yaw as i16, 0],
            shake: [
                target.tr[0] as i16,
                target.tr[1] as i16,
                target_tr_z_raw as i16,
            ],
            focus: trio(target.focus),
        };
        let table = build_camera_angle_tween(&mut cur, &mut tgt, steps.max(1) as u16);
        // The builder has wrap-adjusted both rotation ends, so the gap is
        // the shortest arc the arming routine stores.
        let gap = |k: usize| i32::from(tgt.rotation[k]) - i32::from(cur.rotation[k]);
        let angle_left = [gap(0).unsigned_abs() as f32, gap(1).unsigned_abs() as f32];
        let dir = |k: usize| if gap(k) < 0 { -1.0 } else { 1.0 };
        let angle_dir = [dir(0), dir(1)];
        let sign = |from: i16, to: i16| {
            if i32::from(to) < i32::from(from) {
                -1.0
            } else {
                1.0
            }
        };
        let lane_dir = [
            sign(cur.shake[0], tgt.shake[0]),
            sign(cur.shake[1], tgt.shake[1]),
            sign(cur.shake[2], tgt.shake[2]),
            sign(cur.focus[0], tgt.focus[0]),
            sign(cur.focus[1], tgt.focus[1]),
            sign(cur.focus[2], tgt.focus[2]),
        ];
        // Step 1 of the builder converted TR.z into projection units in place.
        target.tr[2] = tgt.shake[2] as f32;
        if yaw {
            // Both ends come back from the builder's wrap-adjust; the segment
            // that leaves yaw to the idle orbit keeps its own value instead.
            from.yaw = cur.rotation[1] as f32;
            target.yaw = tgt.rotation[1] as f32;
        }
        // The builder's slot order is rotation, translation, focus; roll
        // (slot 2) is never driven here.
        let rate = [
            table[0].step as f32,
            table[1].step as f32,
            table[3].step as f32,
            table[4].step as f32,
            table[5].step as f32,
            table[6].step as f32,
            table[7].step as f32,
            table[8].step as f32,
        ];
        Glide {
            target,
            rate,
            yaw_glides: yaw,
            steps_left: Some(steps.max(1)),
            per_vsync: false,
            angle_left,
            angle_dir,
            lane_dir,
            chase_step: 0.0,
        }
    }

    /// One pass of a tween its caller **re-arms every pass**: the builder
    /// run over `frames` display frames, each component's per-frame
    /// increment `ceil(|current - target| / frames)` scaled by the camera
    /// step's [`BattleCamera::frame_step`] frames - the walker task `FUN_8002149C`
    /// adds `increment * frame_step` (`0x1F800393`) a pass and clamps on the
    /// endpoint. Rate-clamped (`steps_left == None`): the caller steps it
    /// once with [`BattleCamera::step_components`] and rebuilds next pass.
    ///
    /// This is not [`Self::linear`] over `frames / 2` steps. The two agree
    /// for an even duration, but a three-frame arm halves to **one** step,
    /// whose rate is the whole remaining distance - a snap - where retail
    /// covers `2 * ceil(rem / 3)`, about two thirds of it, and trails a
    /// moving target. The summon close-up `FUN_801DC0A0` case `0x12` is that
    /// arm: the `freed_summon_mid_cast` capture's step table reads yaw / TR y
    /// increments of `16` with the live globals `14` short of the endpoints.
    ///
    /// REF: FUN_801D829C, FUN_8002149C
    pub(super) fn chase(
        from: &mut BattleCamPose,
        target: BattleCamPose,
        target_tr_z_raw: i32,
        frames: u32,
        frame_step: f32,
    ) -> Self {
        let mut g = Self::linear(from, target, target_tr_z_raw, frames.max(1), true);
        for r in &mut g.rate {
            *r *= frame_step;
        }
        g.steps_left = None;
        g.chase_step = frame_step;
        g
    }
}

/// Display frames one camera step stands for by default: the walker's
/// frame-step multiplier at retail's usual 30 Hz battle tick. Retail's step
/// is load-adaptive (`FUN_80016B6C`); [`BattleCamera::set_frame_step`] runs
/// the camera on another one.
pub const DEFAULT_CAMERA_FRAME_STEP: u8 = 2;

/// Step `v` toward `target` by at most `rate`, clamping at the target.
pub(super) fn step_toward(v: f32, target: f32, rate: f32) -> f32 {
    let d = target - v;
    if d.abs() <= rate {
        target
    } else {
        v + rate.copysign(d)
    }
}

/// Action-SM state bands the yaw-counter ladder keys on (`ctx[7]`, the
/// [`crate::battle_action`] state byte): the seed pass, the Attack band's
/// bounds, the strike loop, and the Done band that closes every category.
pub(super) const ACTION_SEED_STATE: u8 = 0x0C;
pub(super) const ATTACK_BAND_FIRST: u8 = 0x14;
pub(super) const ATTACK_BAND_LAST: u8 = 0x20;
pub(super) const ACTION_DONE_STATE: u8 = 0x50;
/// The summon band's last state `0x38`, which calls no framing case.
pub(super) const SUMMON_DONE_STATE: u8 = 0x38;

/// The Battle Camera option's Close value (`_DAT_800846C0 == 0`), the one
/// every dynamic arm of the action shots runs under.
pub const CAMERA_OPTION_CLOSE: u8 = 0;
/// The Battle Camera option's Normal value (`_DAT_800846C0 == 1`).
pub const CAMERA_OPTION_NORMAL: u8 = 1;
/// The Battle Camera option's Far value (`_DAT_800846C0 == 2`).
pub const CAMERA_OPTION_FAR: u8 = 2;

/// The phase-scripted battle camera state. Created on battle entry, stepped
/// once per 2 retail display frames (`World::clock.display_frames`), dropped on exit.
#[derive(Debug, Clone)]
pub struct BattleCamera {
    pub(super) phase: BattleCamPhase,
    pub(super) pose: BattleCamPose,
    /// Chained glide segments (front = active).
    pub(super) glides: std::collections::VecDeque<Glide>,
    /// `field_frames` value already consumed, for the 2-vsync step cadence.
    pub(super) last_frames: u64,
    /// Sub-step vsync accumulator (steps fire every [`Self::frame_step`]
    /// frames).
    pub(super) frame_accum: u64,
    /// The yaw counter's sub-vsync remainder on the per-vsync cadence: the
    /// pass increment `4 * step / 3` spread over the pass's `step` vsyncs,
    /// in units of `1 / step`.
    pub(super) yaw_frac: u32,
    /// Vsyncs one camera step spans - retail's frame step `DAT_1F800393`,
    /// the multiplier the walker `FUN_8002149C` applies to every increment.
    /// [`DEFAULT_CAMERA_FRAME_STEP`] unless a caller sets another.
    pub(super) frame_step: u8,
    /// Whether the per-pass counters (the framing prologue's accumulator and
    /// ramps, the action yaw counter) advance on the step that runs the
    /// pass, a whole step at once, rather than a vsync at a time
    /// ([`BattleCamera::set_pass_granular`]).
    pub(super) pass_granular: bool,
    /// This tick is a vsync the battle frame runs past its step
    /// ([`BattleCamera::sync_step_phase`]): no pass, so no walker step.
    pub(super) overrun_tick: bool,
    /// Whether the battle-end results sequencer `FUN_8004E568` runs in the
    /// action SM's place, and so steps the yaw counter `ctx[+0x6DA]`
    /// ([`BattleCamera::set_results_sequencer`]).
    pub(super) results_sequencer: bool,
    /// Whether the battle-end signal holds the yaw counter: neither the
    /// action SM nor the results sequencer steps it this frame
    /// ([`BattleCamera::set_results_yaw_held`]).
    pub(super) results_yaw_held: bool,
    /// The acting actor the submenu close-up frames. Defaults to the
    /// measured solo-Vahn case; hosts that track the live battle actor call
    /// [`BattleCamera::set_actor`] so non-Vahn seats frame correctly.
    pub(super) actor: BattleCamActor,
    /// The formation the far menu framing encloses. `None` (an un-wired host)
    /// falls back to retail's degenerate case: minimum depth, origin focus.
    pub(super) formation: Option<FormationBox>,
    /// The acting actor's target, for cases `7` / `8`.
    pub(super) target: Option<PostActionTarget>,
    /// Case-6 context inputs for the [`BattleCamPhase::Action`] framing.
    pub(super) action: ActionFraming,
    /// Retail `ctx[+0x6DA]`, the action SM's free-running yaw counter
    /// (`0x801E29E4..0x801E2A24`). Advanced one unit per display frame for
    /// as long as the battle runs, exactly like the SM's own prologue.
    pub(super) action_yaw: i32,
    /// How far the prologue drift has carried [`Self::action_yaw`] since
    /// the counter was last stored outright (a rung of the per-action
    /// ladder, a module's store, an alignment) - the clock half of the word.
    pub(super) action_yaw_drift: i32,
    /// A rung of the per-action ladder the newest pass stored
    /// ([`BattleCamera::observe_action_state`]). Retail's arms store it after
    /// that pass's prologue drift (`0x801E29E4..0x801E2A24` runs ahead of the
    /// state switch), so it lands once the pass's drift has been added.
    pub(super) pending_yaw_seed: Option<i32>,
    /// The `0x2A` pass storing `0x2B` is the newest pass
    /// ([`Self::observe_chain_exit_pass`]).
    pub(super) chain_exit_pass: bool,
    /// That pass has just run: it calls neither camera driver.
    pub(super) prologue_skip_pending: bool,
    /// Vsyncs of that pass still to hold `ctx[+0x87C]` / `ctx[+0x26E]`, on
    /// the per-vsync cadence.
    pub(super) prologue_skip_vsyncs: u32,
    /// The last `ctx[7]` [`Self::observe_action_state`] saw, so the yaw
    /// counter's per-action seeds fire on the state **edges** the way
    /// retail's arms store them once on entry.
    pub(super) last_action_state: u8,
    /// The newest pass is the return `0x20`'s exit pass
    /// ([`BattleCamera::observe_return_exit_pass`]).
    pub(super) return_exit_pass: bool,
    /// The acting actor's body pair `+0x3C` / `+0x40` (live pair plus the
    /// facing-rotated pose centroid), which the summon close-up focuses.
    pub(super) acting_body: Option<[f32; 2]>,
    /// This frame's call of the cast-effect driver, when the magic band made
    /// one ([`BattleCamInputs::spell_cam`]).
    pub(super) spell_cam: Option<SpellCamInputs>,
    /// The cast-effect driver case the camera's shot is framed by, and the
    /// display frame its first pass armed it on; `None` while no magic-band
    /// shot owns the camera ([`Self::spell_shot_armed_at`]).
    pub(super) spell_shot: Option<(u8, u64)>,
    /// The last [`BattleCamInputs::swing_reseed`] count seen; `None` until
    /// the first drive.
    pub(super) last_swing_seeds: Option<u32>,
    /// The Battle Camera option word `_DAT_800846C0`
    /// ([`BattleCamInputs::camera_option`]).
    pub(super) option: u8,
    /// Live screen shake (`FUN_801D9D30`), held beside the pose.
    pub(super) shake: ShakeState,
    /// The roll global `0x8007B794`, held beside the pose. The tween builder
    /// `FUN_801D829C` walks it as a third angle lane, but every battle shot
    /// hands it `0` (the builders zero the shot's `+4` angle), so only a
    /// module's straight store moves it off `0` ([`BattleCamera::store_module_roll`]):
    /// PROT 0928's sweep, whose stores land after each pass's cut and end on
    /// `0` before the next shot.
    pub(super) roll: i16,
    /// The per-art attack camera's channel: the disc track table, the battle
    /// context's own counters, and the acting actor's three bytes.
    pub(super) attack: AttackChannel,
    /// The summon module's own shot (`FUN_801D829C` out of a slot-B arm),
    /// which owns the camera through the summon band's `0x35` / `0x36`
    /// ([`BattleCamera::arm_module_shot`]).
    pub(super) module_glide: Option<Glide>,
    /// A case-8 frame a module arm armed this pass that the camera has not
    /// yet walked ([`BattleCamera::arm_module_end_frame`]): the walker
    /// `FUN_8002149C` runs in the frame the builder armed it, so a pass that
    /// also leaves the module's states still takes that step.
    pub(super) module_end_frame_fresh: bool,
    /// The pose the walker left on the pass before, while a cut a module arm
    /// built this pass already stands on its endpoint
    /// ([`BattleCamera::pose_before_walker`]).
    pub(super) pre_walk_pose: Option<BattleCamPose>,
    /// The release walked that frame on this pass: the pass is the module's,
    /// and the next state's framing arms from the walked pose on the pass
    /// after.
    pub(super) end_frame_owns_pass: bool,
    /// Set once a successful flee arms its shot
    /// ([`BattleCamera::arm_escape_shot`]): from then on the shot owns the
    /// camera for the rest of the battle, whatever the phase or state.
    pub(super) escape_shot: bool,
    /// The last action framing stands through a setup state
    /// ([`BattleCamera::set_phase_on_state`]).
    pub(super) framing_held: bool,
    /// The setup state the framing is held through, whose yaw turn is
    /// [`super::phase::setup_state_yaw_step`]'s.
    pub(super) held_state: u8,
    /// [`BattleCamInputs::wait_exit_pass`].
    pub(super) wait_exit_pass: bool,
    /// The last [`BattleCamInputs::active_commits`] seen; `None` until the
    /// first drive, so a camera created mid-action does not reset on its
    /// first frame.
    pub(super) last_active_commits: Option<u32>,
    /// The last [`BattleCamInputs::active_installs`] seen.
    pub(super) last_active_installs: Option<u32>,
    /// [`BattleCamera::clip_age`]'s counter.
    pub(super) clip_age: u32,
    /// [`BattleCamera::steps_in_state`]'s counter.
    pub(super) steps_in_state: u32,
    /// The camera's copy of the `rand()` stream. Retail draws the shake pair
    /// (`FUN_801D9D30`), the strike-loop yaw coin (`FUN_8004E13C`'s party arm)
    /// and the per-art track column (`ctx[+0x26D] = rand() % 2`) from the one
    /// process-wide BIOS seed; [`drive_on_stream`] lends the world's state in
    /// before the camera steps and takes it back after, so those draws land
    /// on the world stream in the order the tick makes them.
    pub(super) rand_state: u32,
    /// What the target cursor rests on, while one is up
    /// ([`BattleCamera::set_cursor`]).
    pub(super) cursor: Option<CursorFraming>,
    /// The SCUS frame driver's entry counter `gp+0x330` while its
    /// battle-entry sweep owns the camera ([`BattleCamera::start_entry_sweep`]);
    /// `None` once the battle tick has it.
    pub(super) entry_sweep: Option<u32>,
    /// The sweep has parked and the battle open still holds the first round
    /// ([`BattleCamInputs::open_held`]): the last case-2 tween walks on to its
    /// endpoint and nothing frames the camera until the flow reaches `0x14`.
    pub(super) entry_hold: bool,
    /// The off-axis entry azimuth ([`battle_entry_yaw`]) the sweep set aside:
    /// the sweep and the name hold run on retail's yaw `0`, and the hand-over
    /// to case 9 swings out to this. `None` when the fight entered on `0`.
    pub(super) entry_off_axis_yaw: Option<f32>,
    /// The step of the sweep's first pass, when the world priced the frame
    /// ahead of it ([`BattleCamera::set_entry_first_step`]); `None` runs it on
    /// [`ENTRY_FIRST_PASS_STEP`].
    pub(super) entry_first_step: Option<u8>,
    /// [`BattleCamInputs::open_held`].
    pub(super) open_held: bool,
    /// Where the last fresh case-9 arm set out from, and its duration in
    /// display frames (`a3 = 0xE`): the origin
    /// [`BattleCamera::align_menu_glide_frames_left`] walks the far framing
    /// from. Kept after the glide lands.
    pub(super) menu_glide_from: Option<(BattleCamPose, u32)>,
}

/// [`BattleCamera`]'s per-art attack-camera state - retail's `ctx[+0x26D]` /
/// `+0x26E` / `+0x26F` / `+0x87C` plus the disc table the arms fold.
#[derive(Debug, Default, Clone)]
pub(super) struct AttackChannel {
    /// The parsed `0x801F4E10` table. `None` on a disc-free host, which
    /// leaves the whole channel inert (retail cannot run without it either).
    pub(super) tracks: Option<legaia_game_tables::battle_attack_camera_table::AttackCameraTracks>,
    /// The battle context's ramp / cursor / latch quartet.
    pub(super) ctx: crate::battle_attack_camera::AttackCamCtx,
    /// The acting actor's channels this frame.
    pub(super) actor: Option<AttackCamChannels>,
    /// What the arms wrote to their targets' `+0x226`, for the host.
    pub(super) target_fades: Vec<(u8, crate::battle_attack_camera::TargetFade, u8)>,
}

/// The `FUN_801D9D30` shake, as the engine holds it.
///
/// Retail has one storage slot - the camera translation pair itself - so its
/// routine subtracts the previous jitter back out of `0x800840B8/BC` before
/// re-rolling and adding the new one. The engine keeps the accumulator
/// *separate* from the phase-script pose and adds it at [`BattleCamera::pose`]
/// instead, because the pose is also the target a rate-clamped glide walks
/// toward: folding a per-step random offset into it would leave a glide that
/// can never reach its endpoint. The kernel call is unchanged - the
/// accumulator simply starts at zero, so it carries exactly the jitter retail
/// adds on top of the framing.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct ShakeState {
    /// Retail `0x800840B8/BC`'s jitter contribution.
    pub(super) accum: [i32; 2],
    /// Retail `DAT_801C6EA4 + 0x18/+0x1C` - the offset last applied.
    pub(super) offset: [i32; 2],
    /// Retail `_DAT_8007B630`.
    pub(super) amplitude: u32,
}

/// The `rand()` state a camera holds when no world lends it one ([`drive`]
/// rather than [`drive_on_stream`]): a disc-free preview or unit test. Any
/// non-zero constant works.
pub(super) const STANDALONE_RAND_SEED: u32 = 0x0BAD_5EED;

/// One **measured** sample of retail's free-running battle azimuth, in 12-bit
/// units - the yaw a mednafen battle save state reads while the fight idles at
/// the far Begin/Run framing.
///
/// It is not "the" resting yaw and nothing in retail makes it special: five
/// battle states caught at the same framing read `224`, `2632`, `3136`, `3808`
/// and `3882`, because `_DAT_8007B792` free-runs from the `0` battle init
/// stores. What every one of them *is* is **far from the seat
/// axis**, and that is the property this constant is used for - see
/// [`battle_entry_yaw`].
pub const BATTLE_ENTRY_YAW_SAMPLE: f32 = 3372.0;

/// How close to the seat axis an entry azimuth may be before
/// [`battle_entry_yaw`] replaces it, in 12-bit units (`192` = ~17 degrees).
///
/// The bound is geometric, not fitted: the retail seats are `(0, +-800)`
/// (`legaia_engine_battle::battle_seats`), so at azimuth `t` the two rows are
/// separated on screen by roughly `1600 * sin(t)` battle-world units against
/// character meshes ~400 units wide (`docs/formats/character-mesh.md`). Inside
/// ~17 degrees the separation is under one character width and the near row
/// still covers the far one. It is a threshold on a continuum, and it is a
/// **port judgement** - retail has none: it opens on the axis and orbits out.
/// Sanity check rather than derivation: all five captured retail battle yaws
/// (`224`, `2632`, `3136`, `3808`, `3882`) sit outside it.
pub const DEGENERATE_YAW_WINDOW: u16 = 192;

/// The azimuth a fight inherits on entry, given the live field-camera
/// compass word (`_DAT_8007B792`, the port's
/// `World::locomotion.camera_azimuth`).
///
/// Retail zeroes the shared rotation global at battle init
/// (`FUN_80055B6C`, `0x80055E84`) and orbits out of the seat axis; the port
/// opens on the field's azimuth instead. The raw word will not do: the
/// port's mirror is not free-running: the field is framed by a
/// **fixed follow camera** whose free-roam reset snaps the controller back
/// every frame, so the compass publishes a constant `0` for the entire time
/// the player is not manually orbiting.
///
/// `0` is the one azimuth a battle must not start at, for the reason
/// [`BattleCamInputs::entry_yaw`] gives. The test is against
/// [`DEGENERATE_YAW_WINDOW`] rather than against zero because the live
/// compass reaches the battle with small non-zero values too: measured in
/// `town01` with a seeded party it reads `160` on the frame the Tetsu fight
/// opens - 14 degrees off the seat axis, inside the overlap window, and it
/// framed both combatants at the same screen X.
///
/// This lives beside the script rather than in a host because it is an input
/// to [`drive`], and an input only one host applies is a camera the two hosts
/// do not share: the browser play page fed the raw compass word here and
/// opened its fights down the seat axis whenever the native window did not.
pub fn battle_entry_yaw(camera_azimuth: u16) -> f32 {
    let live = camera_azimuth & 0xFFF;
    // Distance to the nearer end of the seat axis (`0` and `2048` are the two
    // azimuths that put the eye on it).
    let off_axis = live.min(4096 - live).min(live.abs_diff(2048));
    if off_axis < DEGENERATE_YAW_WINDOW {
        BATTLE_ENTRY_YAW_SAMPLE
    } else {
        f32::from(live)
    }
}

/// Everything one frame of battle state tells the camera. Bundled so the two
/// hosts pass the same record to [`drive`] and a new channel cannot be added
/// to one host and forgotten on the other.
#[derive(Debug, Clone, Copy, Default)]
pub struct BattleCamInputs {
    /// The framing phase ([`phase_for`]).
    pub phase: BattleCamPhase,
    /// The battle frame step in vsyncs the camera steps on
    /// ([`BattleCamera::set_frame_step`]); `0` reads as
    /// [`DEFAULT_CAMERA_FRAME_STEP`].
    pub frame_step: u8,
    /// The acting battle actor, when one owns the framing.
    pub acting: Option<BattleCamActor>,
    /// The acting actor's **target** (`actor[+0x1DD]` through the actor
    /// table), which cases `7` and `8` frame against. `None` degenerates to
    /// retail's own actor-only arms.
    pub target: Option<PostActionTarget>,
    /// The live formation the far framing encloses.
    pub formation: Option<FormationBox>,
    /// Case-6 context inputs for the action framing.
    pub action: ActionFraming,
    /// `_DAT_8007B630` - the screen-shake amplitude the field VM last wrote.
    pub shake_amplitude: u8,
    /// The per-art attack camera's per-actor channels
    /// ([`AttackCamChannels`]), or `None` when that channel is not armed.
    pub attack: Option<AttackCamChannels>,
    /// The idle orbit's azimuth **on battle entry**, in 12-bit units.
    ///
    /// Retail has no such input: battle init `FUN_80055B6C` zeroes the yaw
    /// global `0x8007B792` (`0x80055E84`) and the fight orbits out of `0`,
    /// so the five retail battle save states caught at the same far framing
    /// (`ctx[7] == 0x00`, pitch `32`, `TR (0, 1280, 7680)`, focus at the
    /// origin) read five different yaws - `224`, `2632`, `3136`, `3808`,
    /// `3882` - because the orbit had run for five different times. No
    /// captured value is *the* resting yaw.
    ///
    /// `0` is the one degenerate azimuth: the retail seats are `(0, +-800)`,
    /// so at yaw `0` the eye looks straight down the seat axis and the two
    /// rows project to the same screen X, each occluding the other, for the
    /// seconds the `-4`/step orbit needs to leave. The port opens on the
    /// field camera's azimuth instead, moved off the axis by
    /// [`battle_entry_yaw`] - a port judgement. A fight with the entry sweep
    /// sets it aside until the sweep hands over to the far framing
    /// ([`BattleCamera::start_entry_sweep`]): the opening frames the enemy
    /// party down the axis, as retail's does.
    pub entry_yaw: f32,
    /// The live action-SM state `ctx[7]`, the same byte [`phase_for_state`]
    /// classifies. The camera reads it for the edges that re-seed the yaw
    /// counter `ctx[+0x6DA]` ([`BattleCamera::observe_action_state`]).
    pub action_state: u8,
    /// The active actor's clip-commit count
    /// (`BattleActionCtx::active_clip_commits`): a change re-zeroes the
    /// ramp / accumulator / latch the way the commit `FUN_8004AD80` does.
    /// The action SM's newest pass ran `0x2A` and stored `0x2B`
    /// ([`BattleCamera::observe_chain_exit_pass`]).
    pub chain_exit_pass: bool,
    /// The pass ran the wait arm `0x0A` with its poll read zero, so it stored
    /// the seed `0x0C` and turned nothing (`0x801E2B80..0x801E2B98`).
    pub wait_exit_pass: bool,
    /// The action SM's newest pass ran the return `0x20` and stored `0x50`
    /// ([`BattleCamera::observe_return_exit_pass`]).
    pub return_exit_pass: bool,
    /// The newest pass is the action seed of a monster's Run, which calls no
    /// framing case (`0x801E2D3C`, `0x801E2DE8`): the last tween walks on.
    pub seed_arms_nothing: bool,
    pub active_commits: u32,
    /// The active actor's clip-**install** count
    /// (`BattleActionCtx::active_clip_installs`): the commits that change the
    /// committed id, without the natural-end re-commits of a looping clip.
    /// Port-only; it zeroes [`BattleCamera::clip_age`].
    pub active_installs: u32,
    /// `(count, coin)` of `FUN_8004E13C`'s value-2 re-seeds
    /// (`BattleActionCtx::swing_yaw_seeds` / `swing_yaw_coin`): a change in
    /// the count sets the yaw counter `ctx[+0x6DA]` to
    /// `coin * 0x800 + 0x280` ([`BattleCamera::observe_swing_reseed`]).
    pub swing_reseed: (u32, u8),
    /// The track coin `ctx[+0x26D]` (`BattleActionCtx::track_coin`), which
    /// the clip commit draws; the camera reads it every drive.
    pub track_coin: u8,
    /// The options screen's **Battle Camera** row, config word
    /// `_DAT_800846C0`: [`CAMERA_OPTION_CLOSE`] (`0`), `1` Normal,
    /// [`CAMERA_OPTION_FAR`] (`2`). See [`BattleCamera::set_camera_option`].
    pub camera_option: u8,
    /// The acting actor's **body pair** `+0x3C` / `+0x40` - the live pair
    /// plus the facing-rotated pose centroid the pose decoder `FUN_8004998C`
    /// rewrites each drawn frame - as `(x, z)`. The summon close-up
    /// (`FUN_801DC0A0` case `0x12`) focuses it, not the live pair. `None`
    /// falls back to [`BattleCamActor::world`].
    pub acting_body: Option<[f32; 2]>,
    /// What the target cursor rests on while one is up - the input of the
    /// [`BattleCamPhase::TargetEnemy`] / [`BattleCamPhase::TargetAlly`]
    /// framings. `None` when no single-target cursor is live.
    pub cursor: Option<CursorFraming>,
    /// The cast-effect driver `FUN_801DC0A0`'s call this frame - the case
    /// byte and what it reads - when the magic band's `0x2A..=0x2D` arms
    /// made one ([`SPELL_CAM_STATES`]). Those arms call no `FUN_801D5854`
    /// case, so the driver's shot is the camera. `accum`, `live_yaw` and
    /// `frame_step` are the camera's own and are overwritten.
    pub spell_cam: Option<SpellCamInputs>,
    /// Open a newly created camera on the battle-entry sweep
    /// ([`BattleCamera::start_entry_sweep`]) rather than on its entry
    /// phase's framing. The live world sets it; a preview or a unit test
    /// that wants the framing at once leaves it off.
    pub entry_sweep: bool,
    /// The step of the entry sweep's first pass, when the world priced the
    /// frame ahead of the fight ([`BattleCamera::set_entry_first_step`]).
    pub entry_first_step: Option<u8>,
    /// The battle open still holds the first round: flow `0x00..=0x0B` under
    /// the enemy names. Retail's far framing is armed by the `0x14` arm's
    /// `FUN_801D388C(0, 0)` (or `0x0B`'s own case 9 on a back attack,
    /// `0x801D0E98`), so the camera stays on the sweep's close-in till then.
    pub open_held: bool,
    /// The results sequencer `FUN_8004E568` runs this frame in the action
    /// SM's place (a victory or a party wipe, not an escape): it steps the
    /// yaw counter `ctx[+0x6DA]` by its own half-step rate
    /// ([`results_yaw_pass_increment`]).
    pub results_sequencer: bool,
    /// The battle-end signal is up but nothing steps the yaw counter this
    /// frame: the action SM no longer runs (`0x80047040`) and the results
    /// sequencer leaves on an early exit ahead of its step - a stage module
    /// running (`0x8004E5B8`), the side-band request still up at the load
    /// hold's head (`0x8004E5C8`) or the escape arm (`0x8004E644`) - so
    /// `ctx[+0x6DA]` holds.
    pub results_yaw_held: bool,
}

/// Drive one host's battle camera for a frame - the single shared entry both
/// hosts call so the create / retarget / phase-change / step ordering cannot
/// drift between them. `slot` is the host's per-battle camera state
/// (dropped whenever `active` is false so the next battle re-snaps);
/// `active` is "a stage-dome battle owns the 3D frame"; `frames` is the
/// world's retail display-frame counter (`World::clock.display_frames`, one camera
/// step per 2 frames).
///
/// A battle that opens on dialogue snaps to the held close-up; any other
/// battle snaps to the far menu framing (retail's loading pose resolves
/// there) and glides out to whichever phase is already live. The entry snap
/// takes the LIVE formation: retail's case 9 always runs against the live
/// actor table, so a battle that opens on the far framing sizes its depth
/// and centres its focus immediately rather than sitting at the degenerate
/// minimum until the first phase transition re-derives it.
/// `tracks` is the disc-parsed per-art camera table
/// (`legaia_game_tables::battle_attack_camera_table`). It is a parameter rather than
/// a field on [`BattleCamInputs`] because the record is `Copy` and the table
/// is not; a host that has no disc data passes `None` and the per-art channel
/// stays inert, which is the same framing the port had before it existed.
pub fn drive(
    slot: &mut Option<BattleCamera>,
    active: bool,
    inputs: BattleCamInputs,
    frames: u64,
    tracks: Option<&legaia_game_tables::battle_attack_camera_table::AttackCameraTracks>,
) {
    let mut own = slot.as_ref().map_or(STANDALONE_RAND_SEED, |c| c.rand_state);
    drive_on_stream(slot, active, inputs, frames, tracks, &mut own);
}

/// [`drive`] on a lent `rand()` stream: `rng` is copied into the camera before
/// it steps and the advanced state is written back, so every camera draw is
/// one draw on the caller's stream ([`legaia_engine_system::rand::world_rand`]).
/// The world's battle tick passes `World::rng_state` here - retail has one
/// `rand()` seed, and a private camera stream would interleave the battle's
/// own draws differently from retail.
pub fn drive_on_stream(
    slot: &mut Option<BattleCamera>,
    active: bool,
    inputs: BattleCamInputs,
    frames: u64,
    tracks: Option<&legaia_game_tables::battle_attack_camera_table::AttackCameraTracks>,
    rng: &mut u32,
) {
    if !active {
        *slot = None;
        return;
    }
    let entry = if inputs.phase == BattleCamPhase::Dialogue {
        BattleCamPhase::Dialogue
    } else {
        BattleCamPhase::Menu
    };
    let cam = slot.get_or_insert_with(|| {
        let mut cam =
            BattleCamera::new_with_formation(entry, inputs.formation, inputs.entry_yaw, frames);
        if inputs.entry_sweep {
            cam.start_entry_sweep();
            cam.set_entry_first_step(inputs.entry_first_step);
        }
        cam
    });
    cam.rand_state = *rng;
    cam.open_held = inputs.open_held;
    if let Some(actor) = inputs.acting {
        cam.set_actor(actor);
    }
    cam.acting_body = inputs.acting_body;
    cam.spell_cam = inputs.spell_cam;
    cam.set_post_action_target(inputs.target);
    cam.set_formation(inputs.formation);
    cam.set_action_framing(inputs.action);
    cam.observe_action_state(inputs.action_state);
    cam.observe_chain_exit_pass(inputs.chain_exit_pass);
    cam.wait_exit_pass = inputs.wait_exit_pass;
    cam.observe_return_exit_pass(inputs.return_exit_pass || inputs.seed_arms_nothing);
    cam.set_results_sequencer(inputs.results_sequencer);
    cam.set_results_yaw_held(inputs.results_yaw_held);
    cam.observe_active_commits(inputs.active_commits);
    cam.observe_active_installs(inputs.active_installs);
    cam.observe_swing_reseed(inputs.swing_reseed);
    cam.align_phase_cursor(inputs.track_coin);
    cam.set_camera_option(inputs.camera_option);
    cam.set_shake_amplitude(inputs.shake_amplitude);
    cam.set_attack_channels(inputs.attack, tracks);
    cam.set_cursor(inputs.cursor);
    cam.set_phase_on_state(inputs.phase, inputs.action_state);
    cam.set_frame_step(if inputs.frame_step == 0 {
        DEFAULT_CAMERA_FRAME_STEP
    } else {
        inputs.frame_step
    });
    cam.advance_to(frames);
    *rng = cam.rand_state;
}
