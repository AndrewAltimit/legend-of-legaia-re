//! The summon module's own shots, as the battle camera steps them.

use super::camera::Glide;
use super::*;

/// The action-SM states whose camera belongs to the summon module: the
/// sustain `0x35` and the return `0x36` re-enter the paged module through
/// `FUN_801F1ED4` every pass and call no framing case themselves
/// (`docs/subsystems/battle-action.md`). The module's arm-0 shot lands on
/// `0x34`'s last pass, the same one that leaves for `0x35`.
pub const SUMMON_MODULE_STATES: [u8; 2] = [0x35, 0x36];

/// The capture band's module tick `0x70`: like the summon band's sustain it
/// calls no framing case (`0x801E50C8..0x801E50E8`), so the camera holds the
/// pose `0x6F`'s last case-6 pass left and moves only as the module moves it
/// (`legaia_engine_cast::cast_module_camera::capture_camera_director`).
pub const CAPTURE_MODULE_STATE: u8 = 0x70;

/// The yaw the escape roll's success arm snaps the live camera to before it
/// arms the flee shot (`li v0,0xf00 ; sh v0,0x2(a1)` at `0x801E7EE0`, into
/// `0x8007B792`).
pub const ESCAPE_SNAP_YAW: f32 = 3840.0;

impl BattleCamera {
    /// Arm one of the summon module's `FUN_801D829C` calls: a tween from the
    /// live pose to `target` over `frames` display frames. A later shot
    /// rebuilds from wherever the previous one has reached, exactly as a
    /// second builder call does.
    ///
    /// The builder runs once, on the arm, over the module's own `frames`:
    /// each component's per-vsync increment is `ceil(|gap| / frames)`
    /// (`addu v0,v0,t2 ; addiu v0,v0,-1 ; divu v0,t2` at
    /// `0x801D845C..0x801D8464`). The walker task `FUN_8002149C` then adds
    /// `increment * frame_step` (`0x1F800393`, the pass's own step) every
    /// pass and lands each component on its endpoint the pass it gets there
    /// (`0x80021524..0x80021534` for the angles, `0x800215C8` / `0x8002165C`
    /// for the translation and focus), independently of the others; the
    /// task lives until all nine have landed. So the shot is not an
    /// arrive-together glide over `frames / frame_step` passes: a component
    /// whose gap does not divide by `frames` runs on the rounded-up
    /// increment and lands early. `vera_summon_mid_cast`'s arm-1 shot (yaw
    /// `1000` units over `0x60` frames) reads yaw increment `11` in the step
    /// table, the live yaw `11 * 72` past its start beside pitch, TR y and
    /// TR z all `72` vsyncs in.
    ///
    /// `raw_tr_z` is the target's TR z in world units, the value the module
    /// hands the builder.
    ///
    /// REF: FUN_801D829C, FUN_8002149C
    pub fn arm_module_shot(&mut self, target: BattleCamPose, raw_tr_z: i32, frames: u32) {
        // The granted flee's tween is the last one armed: PROT 0925's arm 8
        // calls its own shot ahead of the flee it stages (`0x801F7364`,
        // `0x801F78C8`), and the port's director hands it in after.
        if self.escape_shot {
            return;
        }
        // A shot armed after the pass's case 8 replaces its table.
        self.module_end_frame_fresh = false;
        let mut from = self.pose;
        if self.frames_to_steps(frames) == 1 {
            // A one-frame tween is a cut: retail's walker lands it the frame
            // it is armed, before the next arm can rebuild from it. The
            // camera's step cadence would otherwise let a following shot
            // start from the pose the cut replaced.
            if frames != 0 {
                let before = self.pose();
                self.pre_walk_pose.get_or_insert(before);
            }
            let mut g = Glide::linear(&mut from, target, raw_tr_z, 1, true);
            self.pose = from;
            // A builder cut over one frame on a step-`1` pass spends an angle
            // lane's arc exactly: the walker lands a lane only once the arc
            // goes negative (`bgez` at `0x8002151C`), so the task lives one
            // more pass and stores every lane back onto the endpoint, which
            // spends whatever drift the next arm adds to a lane the cut moved
            // (PROT 0918's arm-1 TR z holds `3276` a pass more). The cut then
            // walks as the walker does, its first pass on this tick's camera
            // step. `frames == 0` is a director's stand-in for a direct
            // global store (PROT 0917's arms 3..6 and `0xC`), which arms no
            // walker task at all.
            let step = f32::from(self.frame_step.max(1));
            let exact = frames == 1
                && (0..2).any(|k| g.rate[k] != 0.0 && g.angle_left[k] - g.rate[k] * step >= 0.0);
            if exact {
                g.steps_left = None;
                g.per_vsync = true;
            } else {
                self.land(&g);
                g.steps_left = Some(0);
            }
            self.module_glide = Some(g);
            return;
        }
        let mut g = Glide::linear(&mut from, target, raw_tr_z, frames, true);
        self.pose = from;
        g.steps_left = None;
        g.per_vsync = true;
        self.module_glide = Some(g);
    }

    /// Arm `FUN_801D5854(7, 6)` out of a module arm: case 6 on `actor` (the
    /// creature seat) with the module's own yaw base `ctx[+0x6DA]` and depth
    /// `ctx[+0x6D0]`, the rest of case 6's context taken live. The arm
    /// re-arms it every pass, so the tween chases the walking creature over
    /// case 6's own `0xC` frames.
    ///
    /// `style` is `ctx[+0xD]` as the call reads it. The capture band's `0x70`
    /// pins it to `1` in the delay slot of its module call (`0x801E50CC`), so
    /// the walk-in's first case 6 (PROT 0952's arm 0 at `0x801F72E8`) is
    /// already half a turn round. The camera's own copy of the byte is the
    /// one its last step read, a pass behind that pin.
    ///
    /// REF: FUN_801D5854 (case 6)
    pub fn arm_module_follow(
        &mut self,
        actor: BattleCamActor,
        yaw_base: i32,
        depth_raw: i32,
        style: u8,
    ) {
        let f = ActionFraming {
            yaw_base,
            depth_raw,
            style,
            ..self.live_action_framing()
        };
        let target = action_framing(actor, f);
        // The builder's per-frame increments on the walker, as a module's
        // own shot runs: a step-`3` pass covers `3 * ceil(gap / 12)`, not the
        // `ceil(gap / 4)` of a glide over four passes. Steal's walk
        // (`retona_hells_rat_steal`) reads TR y `1254`, `1263`, `1269` toward
        // `1280`.
        self.arm_module_shot(target, f.raw_z(), ACTION_STEPS * 2);
    }

    /// A module arm's call into the action SM's **case 8** on the acting
    /// actor (`FUN_801D5854(ctx[+0x13], 8)`): the post-action framing of the
    /// actor and its target, re-armed every pass over case 8's own `a3 =
    /// 0xC`. Its dead-target arm zeroes the yaw ladder `ctx[+0x6DA]`
    /// ([`Self::action_end_pose`]), which is the half a module's settle arm
    /// leaves behind for the Done band's case 6.
    ///
    ///
    /// The builder's increments are per display frame (`ceil(|gap| / 0xC)`)
    /// and the walker adds `increment * frame_step` a pass, so a pass covers
    /// `step * ceil(gap / 12)`, not the `ceil(gap / (12 / step))` of a glide
    /// over `12 / step` passes: the same walker a module's own shot runs on
    /// ([`Self::arm_module_shot`]). Water Column's arm 7
    /// (`vozz_gizam_water_column`) reads TR z increments `615`, `410`, `273`
    /// on gaps of `7373`, `4913`, `3273` at step `4`.
    ///
    /// The call sits inside the action SM's state switch, behind the pass's
    /// drift of the counter (`0x801E29E4..0x801E2A24`), and this camera takes
    /// that drift after the arm. So the frame built here is a preview on the
    /// drifted counter ([`Self::action_yaw_in_pass`]); the step behind it
    /// builds it again and makes the death framing's store, which stands the
    /// pass undrifted (Aluru's `0xFF` arm leaves `0` on `0x37`).
    ///
    /// REF: FUN_801D5854 (case 8), FUN_801D829C, FUN_8002149C
    pub fn arm_module_end_frame(&mut self) {
        let (held, drift) = (self.action_yaw, self.action_yaw_drift);
        self.action_yaw = self.action_yaw_in_pass();
        self.build_module_end_frame();
        if self.pass_granular {
            // The step builds it again behind the drift, and stores there.
            (self.action_yaw, self.action_yaw_drift) = (held, drift);
        }
        self.module_end_frame_fresh = true;
    }

    /// The end frame off the counter as it stands, zero and all.
    fn build_module_end_frame(&mut self) {
        let (target, raw_z) = self.action_end_pose();
        self.arm_module_shot(target, raw_z, POST_ACTION_STEPS * 2);
    }

    /// A module arm's direct writes into the live camera globals (pitch, TR
    /// y, TR z in its prescaled units), added to the pose as it stands.
    pub fn nudge_module(&mut self, pitch: i16, tr_y: i16, tr_z: i16) {
        self.pose.pitch += f32::from(pitch);
        self.pose.tr[1] += f32::from(tr_y);
        self.pose.tr[2] += f32::from(tr_z);
    }

    /// A straight word store into the TR z global `0x800840C0`, in its own
    /// units: the pose takes it as it stands, and a landed cut keeps it.
    pub fn store_module_tr_z(&mut self, tr_z: i32) {
        self.pose.tr[2] = tr_z as f32;
        if let Some(g) = self.module_glide.as_mut().filter(|g| g.landed()) {
            g.target.tr[2] = tr_z as f32;
        }
    }

    /// A module arm's straight stores of pitch, yaw, TR y, TR z (the
    /// global's prescaled units) and the focus pair (world units), under the
    /// walker task in flight: unlike [`Self::set_module_pose`] the armed
    /// shot keeps its endpoints, increments and remaining arcs, so the next
    /// walker pass steps on from the stored values (`FUN_8002149C`): an angle
    /// lane with arc left moves past the store by its increment, a
    /// translation lane the store put past its endpoint lands back on it,
    /// and a lane whose increment is `0` keeps the store.
    pub fn store_module_globals(
        &mut self,
        pitch: f32,
        yaw: f32,
        tr_y: f32,
        tr_z: f32,
        focus_xz: [f32; 2],
    ) {
        self.pose.pitch = pitch.rem_euclid(4096.0);
        self.pose.yaw = yaw.rem_euclid(4096.0);
        self.pose.tr[1] = tr_y;
        self.pose.tr[2] = tr_z;
        self.pose.focus[0] = focus_xz[0];
        self.pose.focus[2] = focus_xz[1];
    }

    /// A module arm's straight stores of yaw and the focus pair (world units)
    /// behind a shot it armed on the same pass. A one-frame shot stands
    /// landed here as it is armed, where retail's task has not walked yet:
    /// this puts the task back in flight, so this pass's walker
    /// (`FUN_8002149C`) steps every lane by its increment and lands it on the
    /// shot's endpoint once at or past it. A lane whose increment is `0`
    /// keeps the store.
    pub fn store_module_seat(&mut self, yaw: f32, focus_xz: [f32; 2]) {
        self.pose.yaw = yaw.rem_euclid(4096.0);
        self.pose.focus[0] = focus_xz[0];
        self.pose.focus[2] = focus_xz[1];
        if let Some(g) = self.module_glide.as_mut() {
            g.steps_left = None;
            g.per_vsync = true;
        }
    }

    /// A module arm's straight store of the roll global `0x8007B794`
    /// (PROT 0928's arms 3 and 4, `sh` at `0x801F70B4` / `0x801F7208` /
    /// `0x801F73B4`): it holds until the next store.
    pub fn store_module_roll(&mut self, roll: i32) {
        self.roll = roll as i16;
    }

    /// The live roll global `0x8007B794`, 12-bit units.
    pub fn roll(&self) -> i16 {
        self.roll
    }

    /// The same direct write into the TR x global `0x800840B8` (PROT 0920's
    /// arm 7 pan), added to the pose as it stands.
    pub fn nudge_module_tr_x(&mut self, tr_x: i16) {
        self.pose.tr[0] += f32::from(tr_x);
    }

    /// A capture-class arm's drift: [`Self::nudge_module`] plus the yaw
    /// global `0x8007B792`, which the capture arms also walk.
    ///
    /// What a shot in flight does with it depends on the component. The
    /// tween walker `FUN_8002149C` skips a component whose increment is `0`
    /// (`beq v1,zero` at `0x800214C8` / `0x80021574` / `0x80021608`), so a
    /// drift on a component the shot does not move survives it; the port
    /// folds that into the armed shot's target, whose last step lands there.
    /// A component the shot moves is walked by `increment * step` and then
    /// stored back on its endpoint once it reaches it (`sw a0,0x0(a1)` at
    /// `0x800215C8` / `0x8002165C`, the angle lanes off their own remaining
    /// count at `0x80021524..0x80021534`), and the walker task lives until
    /// every component has landed. A drift on such a component only delays
    /// the landing, and the shot ends on its own endpoint: the drift is
    /// spent. `cort_guilty_cross_mid_cast`'s arm 1 drifts TR z `+4` a vsync
    /// from the first pass of arm 0's `0x20`-frame shot, and the capture
    /// reads `3420` - the endpoint `3276` plus only the drift since the shot
    /// landed.
    pub fn drift_module(&mut self, pitch: i16, yaw: i16, tr_y: i16, tr_z: i16) {
        self.nudge_module(pitch, tr_y, tr_z);
        self.pose.yaw = (self.pose.yaw + f32::from(yaw)).rem_euclid(4096.0);
        if let Some(g) = self.module_glide.as_mut().filter(|g| !g.landed()) {
            if g.rate[0] == 0.0 {
                g.target.pitch += f32::from(pitch);
            }
            if g.rate[3] == 0.0 {
                g.target.tr[1] += f32::from(tr_y);
            }
            if g.rate[4] == 0.0 {
                g.target.tr[2] += f32::from(tr_z);
            }
            if g.rate[1] == 0.0 {
                g.target.yaw = (g.target.yaw + f32::from(yaw)).rem_euclid(4096.0);
            }
        }
    }

    /// A capture arm's direct write into the TR x global `0x800840B8` - only
    /// PROT 0966's arms walk it. Folded into the armed shot's target like
    /// [`Self::drift_module`], when the shot does not move TR x itself.
    pub fn drift_module_tr_x(&mut self, tr_x: i16) {
        self.pose.tr[0] += f32::from(tr_x);
        if let Some(g) = self.module_glide.as_mut().filter(|g| !g.landed())
            && g.rate[2] == 0.0
        {
            g.target.tr[0] += f32::from(tr_x);
        }
    }

    /// A capture arm's drift of the focus z global `0x80089120` (un-negated
    /// world units here), folded into the armed shot's target like
    /// [`Self::drift_module`] when the shot does not move it (PROT 0959's
    /// arms `0x0D` / `0x0E`).
    pub fn drift_module_focus_z(&mut self, dz: i16) {
        self.pose.focus[2] += f32::from(dz);
        if let Some(g) = self.module_glide.as_mut().filter(|g| !g.landed())
            && g.rate[7] == 0.0
        {
            g.target.focus[2] += f32::from(dz);
        }
    }

    /// A capture arm's absolute stores into the camera globals: yaw, TR y,
    /// TR z (the global's prescaled units) and the focus pair. A shot the
    /// same pass arms tweens from them (PROT 0959's arm 0 stores yaw `0`,
    /// TR z `0x1000` and the focus at the origin before its builder call).
    /// A shot already in flight is dropped: the globals it walks have been
    /// overwritten.
    pub fn set_module_pose(
        &mut self,
        yaw: Option<f32>,
        tr_y: Option<f32>,
        tr_z: Option<f32>,
        focus_xz: Option<[f32; 2]>,
    ) {
        if let Some(v) = yaw {
            self.pose.yaw = v.rem_euclid(4096.0);
        }
        if let Some(v) = tr_y {
            self.pose.tr[1] = v;
        }
        if let Some(v) = tr_z {
            self.pose.tr[2] = v;
        }
        if let Some([x, z]) = focus_xz {
            self.pose.focus[0] = x;
            self.pose.focus[2] = z;
        }
        if let Some(g) = self.module_glide.as_mut().filter(|g| !g.landed()) {
            if yaw.is_some() {
                g.target.yaw = self.pose.yaw;
            }
            if tr_y.is_some() {
                g.target.tr[1] = self.pose.tr[1];
            }
            if tr_z.is_some() {
                g.target.tr[2] = self.pose.tr[2];
            }
            if focus_xz.is_some() {
                g.target.focus[0] = self.pose.focus[0];
                g.target.focus[2] = self.pose.focus[2];
            }
        }
    }

    fn land(&mut self, g: &Glide) {
        self.pose.pitch = g.target.pitch;
        self.pose.tr = g.target.tr;
        self.pose.focus = g.target.focus;
        self.pose.yaw = g.target.yaw.rem_euclid(4096.0);
    }

    /// Whether the cast-effect driver's shot handed in by the last tick is
    /// still waiting for a camera step to arm it. The action SM runs one
    /// pass a battle frame and the camera steps once a frame on its own
    /// clock, so the hand-off holds until a step takes it.
    pub fn spell_cam_pending(&self) -> bool {
        self.spell_cam.is_some()
    }

    /// The display frame the cast-effect driver's current shot was armed
    /// on: the first camera step that framed the magic band's case the
    /// camera now walks. `None` while no magic-band shot owns the camera.
    /// A frame older than this one was drawn by the framing before it -
    /// what the retail-compare image child needs to know before it borrows
    /// a later tick's framing for an earlier frame.
    pub fn spell_shot_armed_at(&self) -> Option<u64> {
        self.spell_shot.map(|(_, frame)| frame)
    }

    /// Phase-align a module shot still walking to a retail instant: every
    /// component whose shot endpoint agrees with retail's tween-table
    /// endpoint (`end`) takes retail's `live` value, and the walk goes on
    /// from there on the shot's own increments. Returns the components
    /// moved, in [`Self::align_glide_origin`]'s bit order.
    ///
    /// A module arm that polls the creature stream (`FUN_8003F2B8(1)`; PROT
    /// 0905's arm 3, PROT 0910 / 0913's arm 2) holds for as long as the
    /// drive's read takes, while the shot armed before it walks on; the
    /// engine's stream is resident and the arm passes on its first tick. So
    /// the shot's progress at a capture taken in the wait is the read's
    /// length, which no word the replay carries records:
    /// `vera_summon_mid_cast` stands `72` vsyncs into arm 1's walk, where a
    /// PCSX-Redux cast of the same module enters arm 3 `65` vsyncs in and
    /// leaves it two passes later. The capture
    /// harness's handle, the module twin of [`Self::align_glide_origin`];
    /// nothing in play calls it.
    pub fn align_module_shot(&mut self, live: BattleCamPose, end: BattleCamPose) -> u8 {
        use super::camera_step::{
            ALIGN_ANGLE_TOLERANCE, ALIGN_FOCUS_EASE_BAND, ALIGN_FOCUS_TOLERANCE,
            ALIGN_TR_TOLERANCE, ALIGN_YAW_EASE_BAND,
        };
        let Some(g) = self.module_glide.filter(|g| !g.landed()) else {
            return 0;
        };
        let ang = |a: f32, b: f32| ((a - b).rem_euclid(4096.0)).min((b - a).rem_euclid(4096.0));
        let nearest = |from: f32, to: f32| {
            let d = (to - from).rem_euclid(4096.0);
            from + if d > 2048.0 { d - 4096.0 } else { d }
        };
        let mut mask = 0u8;
        if ang(g.target.pitch, end.pitch) <= ALIGN_ANGLE_TOLERANCE {
            self.pose.pitch = nearest(self.pose.pitch, live.pitch);
            mask |= 1;
        }
        if ang(g.target.yaw, end.yaw) <= ALIGN_ANGLE_TOLERANCE {
            self.pose.yaw = nearest(self.pose.yaw, live.yaw);
            mask |= 2;
        } else if ang(g.target.yaw, end.yaw) <= ALIGN_YAW_EASE_BAND
            && (g.target.focus[0] - end.focus[0]).abs() + (g.target.focus[2] - end.focus[2]).abs()
                <= ALIGN_FOCUS_EASE_BAND
        {
            // The same framing on bodies a few units off: the yaw endpoint
            // carries a heading the replay lands within a band of. Where the
            // shot set out from is history, so the engine's is put as far
            // short of its own endpoint as retail's live yaw stood from its
            // (`battle_tunnelc_xain_bloody_horns_mid_cast`: the walk's
            // follow heads for `3653` against retail's `3658`).
            let signed = |a: f32, b: f32| (a - b + 2048.0).rem_euclid(4096.0) - 2048.0;
            self.pose.yaw = nearest(self.pose.yaw, g.target.yaw + signed(live.yaw, end.yaw));
            mask |= 2;
        }
        // A per-vsync shot counts its angles down on the arc left
        // (`0x800214C0..0x80021534`), not on the live value, so an angle
        // stood elsewhere takes the arc from there to the endpoint, in the
        // lane's own direction: left at the arc the replay's start gave,
        // the lane would stop that far past (or short of) its endpoint and
        // snap onto it a pass early or late.
        if g.per_vsync {
            let arc = |from: f32, to: f32, dir: f32| ((to - from) * dir).rem_euclid(4096.0);
            let mut left = g.angle_left;
            if mask & 1 != 0 {
                left[0] = arc(self.pose.pitch, g.target.pitch, g.angle_dir[0]);
            }
            if mask & 2 != 0 {
                left[1] = arc(self.pose.yaw, g.target.yaw, g.angle_dir[1]);
            }
            if let Some(m) = self.module_glide.as_mut() {
                m.angle_left = left;
            }
        }
        for k in 0..3 {
            if (g.target.tr[k] - end.tr[k]).abs() <= ALIGN_TR_TOLERANCE {
                self.pose.tr[k] = live.tr[k];
                mask |= 4 << k;
            }
            if (g.target.focus[k] - end.focus[k]).abs() <= ALIGN_FOCUS_TOLERANCE {
                self.pose.focus[k] = live.focus[k];
                mask |= 32 << k;
            }
        }
        mask
    }

    /// Whether a module shot is armed and still walking toward its endpoint.
    pub fn module_shot_walking(&self) -> bool {
        self.module_glide.is_some_and(|g| !g.landed())
    }

    /// Whether a module shot is armed (tweening or landed and holding).
    pub fn module_shot_armed(&self) -> bool {
        self.module_glide.is_some()
    }

    /// One camera step while the module owns the camera: walk the armed shot,
    /// land it on its last step, and otherwise hold the landed pose.
    pub(super) fn step_module_shot(&mut self) {
        // Case 8 frames from the yaw counter `ctx[+0x6DA]`, and the action
        // SM's prologue drifts the counter ahead of the state switch that
        // calls the module (`0x801E29E4..0x801E2A24`). The host arms the end
        // frame before this step's counters advance, so the table is built
        // again here, on the counter the pass's own drift left: Water
        // Column's arm 7 reads yaw endpoint `2219` on the pass the counter
        // stands at `2699`, not the `2694` of the pass before.
        if std::mem::take(&mut self.module_end_frame_fresh) {
            self.build_module_end_frame();
        }
        let Some(g) = self.module_glide else {
            return;
        };
        match g.steps_left {
            Some(0) => {}
            Some(1) => {
                self.land(&g);
                if let Some(m) = self.module_glide.as_mut() {
                    m.steps_left = Some(0);
                }
            }
            Some(n) => {
                if let Some(m) = self.module_glide.as_mut() {
                    m.steps_left = Some(n - 1);
                }
                self.step_components(&g);
            }
            None if g.per_vsync => {
                // The walker's `increment * frame_step`, on this pass's step.
                let mut walk = g;
                let step = f32::from(self.frame_step.max(1));
                for r in &mut walk.rate {
                    *r *= step;
                }
                let angles = [self.pose.pitch, self.pose.yaw];
                // The translation and focus lanes take the signed increment and
                // land on the endpoint once at or past it (`bVar1` at
                // `0x800215A0`, `sw a0,0x0(a1)` at `0x800215C8` / `0x8002165C`), so
                // a lane a drift walked past its endpoint comes straight back
                // rather than chasing it from the far side.
                let mut lanes_landed = true;
                let lane = |live: f32, end: f32, inc: f32, dir: f32, landed: &mut bool| -> f32 {
                    if inc == 0.0 {
                        return live;
                    }
                    let v = live + inc * dir;
                    let short = if dir < 0.0 { end < v } else { v < end };
                    if short {
                        *landed = false;
                        v
                    } else {
                        end
                    }
                };
                for k in 0..3 {
                    self.pose.tr[k] = lane(
                        self.pose.tr[k],
                        g.target.tr[k],
                        walk.rate[2 + k],
                        g.lane_dir[k],
                        &mut lanes_landed,
                    );
                    self.pose.focus[k] = lane(
                        self.pose.focus[k],
                        g.target.focus[k],
                        walk.rate[5 + k],
                        g.lane_dir[3 + k],
                        &mut lanes_landed,
                    );
                }
                // The angle lanes count down their remaining arc instead
                // (`0x800214C0..0x80021534`): the live angle takes the signed
                // increment, the arc the increment's size, and the lane lands
                // on its endpoint the pass the arc goes negative - whatever
                // the live angle reads, so a drift or a 12-bit wrap of it
                // neither delays nor repeats the turn.
                let mut left = g.angle_left;
                let mut angles_landed = true;
                for (k, live) in angles.into_iter().enumerate() {
                    let inc = walk.rate[k];
                    if inc == 0.0 || (k == 1 && !g.yaw_glides) {
                        continue;
                    }
                    let (mut v, end) = (
                        live + inc * g.angle_dir[k],
                        [g.target.pitch, g.target.yaw][k],
                    );
                    left[k] -= inc;
                    if left[k] < 0.0 {
                        v = end;
                        left[k] = 0.0;
                    } else {
                        angles_landed = false;
                    }
                    if k == 0 {
                        self.pose.pitch = v;
                    } else {
                        self.pose.yaw = v;
                    }
                }
                if let Some(m) = self.module_glide.as_mut() {
                    m.angle_left = left;
                }
                // Every component on its endpoint: the walker task ends, and
                // a drift after it survives.
                if angles_landed
                    && lanes_landed
                    && let Some(m) = self.module_glide.as_mut()
                {
                    m.steps_left = Some(0);
                }
            }
            None => self.step_components(&g),
        }
    }

    /// The granted-flee shot. On success the escape roll snaps the live
    /// camera globals - pitch / roll `0`, yaw [`ESCAPE_SNAP_YAW`], TR
    /// `(0, 0x600, 0x2000)` in the prescaled units the globals hold, focus at
    /// the origin (`0x801E7E98..0x801E7EE4`) - and then hands
    /// `FUN_801D829C` the reverse-angle target: yaw `0x800`, TR
    /// `(0, 0x600, 0)`, focus `-(0, 0, -0x400)` - the regrouped party's
    /// centre - over `0x30` frames (`0x801E7FE4..0x801E8030`). The shot then
    /// holds until the battle ends: the run band's `0x65` / `0x66` and the
    /// teardown hold call no framing case.
    ///
    /// REF: FUN_801E791C (the success arm's camera writes), FUN_801D829C
    pub fn arm_escape_shot(&mut self) {
        self.pose = BattleCamPose {
            pitch: 0.0,
            yaw: ESCAPE_SNAP_YAW,
            tr: [0.0, 1536.0, 8192.0],
            focus: [0.0, 0.0, 0.0],
            roll: 0.0,
        };
        let target = ModuleShot {
            angles: [0, 0x800, 0],
            tr: [0, 0x600, 0],
            focus: [0, 0, -0x400],
            frames: 0x30,
        };
        let (pose, raw_z) = target.pose();
        self.arm_module_shot(pose, raw_z, u32::from(target.frames));
        self.escape_shot = true;
    }

    /// The Spikefish flute's own pull on the eye-Z word on the pass its arm 8
    /// grants the flee: `*0x800840C0 -= step * *0x1F80037D * 4`
    /// (`0x801F7924..0x801F7950`), behind the shot it armed. The run band's
    /// `0x64` pull ([`run_band_eye_z_pull`](crate::battle_action::run_band_eye_z_pull))
    /// by another route: this flee enters at `0x65`, so the camera never opens
    /// a pass on `0x64`.
    ///
    /// PORT: FUN_801F6A00 (PROT 0925, `0x801F7924..0x801F7950`)
    pub fn pull_flute_flee_eye(&mut self) {
        self.pose.tr[2] -=
            crate::battle_action::run_band_eye_z_pull(0x64, true, self.frame_step) as f32;
    }

    /// Drop the module's shot on the way out of its states.
    pub(super) fn release_module_shot(&mut self, state: u8, prev: u8) {
        if self.escape_shot {
            return;
        }
        if !SUMMON_MODULE_STATES.contains(&state) && state != 0x34 && state != CAPTURE_MODULE_STATE
        {
            // The pass that ends the summon band is `0x36`'s: its stager tick
            // returns done and the state restores the seats, with no framing
            // call of its own (`0x801E4CA8..0x801E4D4C`). The walker steps
            // whatever tween stands - the module's last shot, or the done
            // arm's case 8 (Aluru `0x801F8894`, Viguro `0x801F78D4`) armed on
            // that pass - and `0x37`'s case 6 builds from the walked pose on
            // the next pass: Aluru's pitch reads `108` there, a quarter of
            // the way to the death framing's `0x140`.
            if SUMMON_MODULE_STATES.contains(&prev) || self.module_end_frame_fresh {
                if std::mem::take(&mut self.module_end_frame_fresh) {
                    // This step runs ahead of the pass's drift: build on the
                    // drifted counter, and land the zero behind the drift.
                    let (held, drift) = (self.action_yaw, self.action_yaw_drift);
                    let live = self.action_yaw_in_pass();
                    self.action_yaw = live;
                    self.build_module_end_frame();
                    if self.pass_granular {
                        if self.action_yaw != live {
                            self.set_action_yaw_base_after_drift(self.action_yaw);
                        }
                        (self.action_yaw, self.action_yaw_drift) = (held, drift);
                    }
                }
                if self.module_glide.is_some() {
                    self.step_module_shot();
                } else {
                    self.step_front_glide();
                }
                self.end_frame_owns_pass = true;
            }
            self.module_end_frame_fresh = false;
            self.module_glide = None;
        }
    }
}

/// One `FUN_801D829C` call out of a module arm, in retail's own value space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleShot {
    /// `sp+0x20..0x24`: pitch, yaw, roll (12-bit units).
    pub angles: [i16; 3],
    /// `sp+0x28..0x2C`: the translation trio, TR z un-prescaled.
    pub tr: [i16; 3],
    /// `sp+0x30..0x34`: the focus trio, negated world position.
    pub focus: [i16; 3],
    /// `a3`: the tween duration in display frames. `0` is no builder call
    /// at all: a director's stand-in for a module that stores the camera
    /// globals straight, which lands at once and arms no walker task.
    pub frames: u16,
}

impl ModuleShot {
    /// The shot as the battle camera holds a pose: yaw masked to 12 bits,
    /// TR z prescaled, the focus un-negated. Returns the raw TR z beside it,
    /// which is what the tween builder is handed.
    pub fn pose(&self) -> (BattleCamPose, i32) {
        let raw_z = i32::from(self.tr[2]);
        (
            BattleCamPose {
                pitch: f32::from(self.angles[0]),
                yaw: f32::from(self.angles[1] & 0xFFF),
                tr: [
                    f32::from(self.tr[0]),
                    f32::from(self.tr[1]),
                    prescale_tr_z(raw_z),
                ],
                focus: [
                    -f32::from(self.focus[0]),
                    -f32::from(self.focus[1]),
                    -f32::from(self.focus[2]),
                ],
                roll: 0.0,
            },
            raw_z,
        )
    }
}
