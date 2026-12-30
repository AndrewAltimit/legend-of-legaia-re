//! The battle camera's per-step state machine (`impl BattleCamera`).

use super::*;

/// The magic-exit state (`0x2E`) whose exit pass carries the camera snap.
const MAGIC_EXIT_STATE: u8 = 0x2E;
/// The pitch at or above which the magic exit snaps (`slti v0,v0,0x191` at
/// `0x801E4964`).
const MAGIC_EXIT_PITCH_SNAP_AT: f32 = 401.0;
/// The absolute eye Y the snap stores (`li v0,0x500` / `sw v0,0x40bc(v1)`).
const MAGIC_EXIT_EYE_Y: f32 = 1280.0;
/// The run band's escape teardown (`0x66`), whose pass stores `0x67` and
/// the battle-end signal, so the sequencer's escape arm runs on it too.
const RUN_ESCAPE_STATE: u8 = 0x66;
/// The sequencer's escape arm (`ctx[+0x07] == 0x67`).
const RUN_EXIT_STATE: u8 = 0x67;

/// [`BattleCamera::align_glide_origin`]'s endpoint agreement, per component
/// family: angles in 12-bit units, the eye translation in its prescaled
/// units (the depth prescale truncates), the focus in world units (retail's
/// focus trio is read off live actor pairs that a replay lands within a few
/// units of).
pub(super) const ALIGN_ANGLE_TOLERANCE: f32 = 2.0;
/// The yaw endpoint band inside which [`BattleCamera::align_glide_origin`]
/// carries retail's remaining distance over to the engine's own endpoint:
/// under the `0x80` the yaw ladder's nearest rungs stand apart, so a wrong
/// rung or side still reads as one.
pub(super) const ALIGN_YAW_EASE_BAND: f32 = 64.0;
/// ... and how far apart the two focus endpoints may stand (X and Z summed,
/// world units) for that to be the same framing of the same bodies: a yaw
/// that agrees over a body standing somewhere else agrees by accident (the
/// parked Gaza of `battle_gaza2_park_0x19_target_vahn`, whose engine twin
/// is still walking in from 1800 units off).
pub(super) const ALIGN_FOCUS_EASE_BAND: f32 = 256.0;
/// How far [`BattleCamera::align_close_up_accum`] moves the close-up
/// accumulator: one three-vsync pass, `8` a vsync.
const CLOSE_UP_ALIGN_TOLERANCE: u32 = 24;

/// How far the close-up's yaw may stand from retail's and still be the same
/// chase set out from another unit of the orbit: the builder rounds each
/// pass's increment up, so the two ends differ by one
/// ([`BattleCamera::align_close_up_yaw`]).
const CLOSE_UP_YAW_TRAIL_TOLERANCE: f32 = 1.0;
pub(super) const ALIGN_TR_TOLERANCE: f32 = 2.0;
pub(super) const ALIGN_FOCUS_TOLERANCE: f32 = 8.0;

impl BattleCamera {
    /// New camera snapped to the entry phase's framing (a battle that opens
    /// on tutorial dialogue starts in the held close-up; any other battle
    /// starts at the far menu framing sized to no formation - see
    /// [`BattleCamera::new_with_formation`] for the live-formation entry).
    pub fn new(phase: BattleCamPhase, frames_now: u64) -> Self {
        Self::new_with_formation(phase, None, 0.0, frames_now)
    }

    /// [`BattleCamera::new`] with the live formation available at entry, so
    /// a battle opening on the far menu framing snaps to the case-9
    /// formation-sized depth + centre instead of the degenerate minimum
    /// (retail's case 9 runs against the live actor table).
    /// `entry_yaw` is the live `_DAT_8007B792` the fight inherits - see
    /// [`BattleCamInputs::entry_yaw`] for why a battle never starts at `0`.
    pub fn new_with_formation(
        phase: BattleCamPhase,
        formation: Option<FormationBox>,
        entry_yaw: f32,
        frames_now: u64,
    ) -> Self {
        let actor = BattleCamActor::default();
        let action = ActionFraming::default();
        let yaw = entry_yaw.rem_euclid(4096.0);
        let pose = match phase {
            BattleCamPhase::Dialogue => dialogue_pose(formation),
            BattleCamPhase::Submenu | BattleCamPhase::TargetEnemy => actor.submenu_pose(),
            BattleCamPhase::TargetAlly => target_ally_pose(actor),
            BattleCamPhase::Action => action_framing(actor, action),
            BattleCamPhase::Recover => recover_framing(actor, None, action, yaw, false),
            BattleCamPhase::ActionEnd => action_end_framing(actor, None, action, yaw),
            BattleCamPhase::Menu => menu_framing(formation, yaw),
        };
        BattleCamera {
            phase,
            pose,
            glides: std::collections::VecDeque::new(),
            last_frames: frames_now,
            frame_accum: 0,
            yaw_frac: 0,
            frame_step: DEFAULT_CAMERA_FRAME_STEP,
            pass_granular: false,
            overrun_tick: false,
            results_sequencer: false,
            results_yaw_held: false,
            actor,
            formation,
            target: None,
            action,
            action_yaw: 0,
            action_yaw_drift: 0,
            pending_yaw_seed: None,
            last_action_state: 0,
            return_exit_pass: false,
            acting_body: None,
            spell_cam: None,
            spell_shot: None,
            last_active_commits: None,
            last_active_installs: None,
            clip_age: 0,
            steps_in_state: 0,
            chain_exit_pass: false,
            prologue_skip_pending: false,
            prologue_skip_vsyncs: 0,
            last_swing_seeds: None,
            option: CAMERA_OPTION_CLOSE,
            shake: ShakeState::default(),
            roll: 0,
            attack: AttackChannel::default(),
            rand_state: STANDALONE_RAND_SEED,
            module_glide: None,
            module_end_frame_fresh: false,
            pre_walk_pose: None,
            end_frame_owns_pass: false,
            escape_shot: false,
            framing_held: false,
            held_state: 0,
            wait_exit_pass: false,
            cursor: None,
            entry_sweep: None,
            entry_hold: false,
            entry_off_axis_yaw: None,
            entry_first_step: None,
            open_held: false,
            menu_glide_from: None,
        }
    }

    /// Install the per-art attack camera's per-actor channels and (once) the
    /// disc track table. Hosts call this every frame through [`drive`].
    pub fn set_attack_channels(
        &mut self,
        channels: Option<AttackCamChannels>,
        tracks: Option<&legaia_game_tables::battle_attack_camera_table::AttackCameraTracks>,
    ) {
        self.attack.actor = channels;
        if self.attack.tracks.is_none()
            && let Some(t) = tracks
        {
            self.attack.tracks = Some(t.clone());
        }
    }

    /// The per-art framing for this frame, or `None` when no arm fires - in
    /// which case retail leaves the case-6 framing standing and so does the
    /// port. Mutates the ramp latch exactly as the arms do.
    pub(super) fn attack_framing(
        &mut self,
    ) -> Option<crate::battle_attack_camera::AttackCamFraming> {
        use crate::battle_attack_camera::{AttackCamActor, attack_camera_framing};
        let c = self.attack.actor?;
        let tracks = self.attack.tracks.as_ref()?;
        let a = self.actor;
        let world = |v: f32| (v as i32) as u16;
        let framing = attack_camera_framing(
            AttackCamActor {
                character: c.character,
                art_id: c.art_id,
                arm_select: c.arm_select,
                anim_frame: c.anim_frame,
                pos: [world(a.world[0]), world(a.world[1]), world(a.world[2])],
                facing: a.facing as u16,
            },
            &mut self.attack.ctx,
            tracks,
        )?;
        self.attack
            .target_fades
            .push((c.target_slot, framing.target_fade, self.frame_step));
        Some(framing)
    }

    /// The target-fade writes the arms made since the last call, as
    /// `(slot, write, frame step)`. The actors are the host's, so it applies
    /// them to each target's `+0x226`.
    pub fn take_target_fades(&mut self) -> Vec<(u8, crate::battle_attack_camera::TargetFade, u8)> {
        std::mem::take(&mut self.attack.target_fades)
    }

    /// Install the case-6 context inputs the [`BattleCamPhase::Action`]
    /// framing reads. Hosts call this every frame; an already-armed glide is
    /// left alone (retail re-arms the whole framing on the state change, not
    /// mid-tween).
    pub fn set_action_framing(&mut self, action: ActionFraming) {
        self.action = action;
    }

    /// The live depth `ctx[+0x6D0]` a framing call reads at the call: a
    /// module arm that stores it and frames on the same pass (PROT 0903's
    /// arm 12, whose case 8 reads the depth the pass just corrected) frames
    /// on the new value, not the one the host installed ahead of the tick.
    pub fn set_action_depth_raw(&mut self, depth_raw: i32) {
        self.action.depth_raw = depth_raw;
    }

    /// Observe the live action-SM state and apply the yaw counter's
    /// per-action seeds on its edges - the `ctx[+0x6DA]` ladder in the module
    /// doc:
    ///
    /// - `0x00` (round begin, `0x801E2B40`): `0`.
    /// - The `0x0C` seed pass: `0x800` for every category (`0x801E2CF8`),
    ///   and the Attack branch stores `0x200` **in the same pass** as it
    ///   sets `ctx[7] = 0x14` (`0x801E2F18..0x801E2F20`). So the edge is
    ///   "an action band was entered from the setup / done bands", not "the
    ///   SM sat in `0x0C`" - a host's SM may run the seed pass and the band
    ///   entry inside one tick (the engine's does: `0x0A -> 0x14` for a party
    ///   attack, `0x00 -> 0x15` for a monster's), and the camera only sees
    ///   the state at the tick boundary.
    /// - A party swing's clip commit re-seeds it to `(rand() % 2) * 0x800 +
    ///   0x280` - `FUN_8004E13C`'s value-2 arm, which this observer does not
    ///   see; [`Self::observe_swing_reseed`] applies it. Captures show the
    ///   re-seed is not tied to the strike loop's entry:
    ///   `player_steal_skeleton_pre` reads the Attack base `0x218` eight
    ///   frames into `0x1E`.
    ///
    /// A monster's attack therefore frames from the `0x200` base and a party
    /// attack from `0x280` / `0xA80`, both drifting at the SM's rate
    /// ([`Self::advance_to`]). Other categories keep the seed's `0x800`; an
    /// attack-band entry from another action band (no seed pass between)
    /// stores nothing, as retail's does not. The coin comes from the same
    /// PsyQ `rand()` stream as the attack camera's column flip; retail draws
    /// both from the process-wide generator, so no particular sequence is
    /// being reproduced.
    /// The staged-animation commit's counter reset: when the active actor
    /// commits a clip, `FUN_8004AD80` zeroes `ctx[+0x26E]` (the ramp),
    /// `ctx[+0x87C]` (the accumulator) and `ctx[+0x26F]` (the latch)
    /// (`0x8004BF50..0x8004BF78`). `ctx[+0x270]` (the death ramp) is not
    /// touched.
    ///
    /// REF: FUN_8004AD80
    pub fn observe_active_commits(&mut self, commits: u32) {
        let prev = self.last_active_commits.replace(commits);
        if prev.is_some_and(|p| p != commits) {
            let c = &mut self.attack.ctx;
            c.ramp = 0;
            c.accum = 0;
            c.latch = 0;
        }
    }

    /// Zero [`Self::clip_age`] when the active actor installs a clip.
    pub fn observe_active_installs(&mut self, installs: u32) {
        let prev = self.last_active_installs.replace(installs);
        if prev.is_some_and(|p| p != installs) {
            self.clip_age = 0;
        }
    }

    /// The `0x2A` pass that meets the queue's terminator stores `0x2B` and
    /// calls neither camera driver (`0x801E4774..0x801E479C`), so neither
    /// prologue adds to `ctx[+0x26E]` / `ctx[+0x87C]` on that pass.
    /// `running` holds while that pass is the newest; its rising edge holds
    /// the counters for one pass.
    pub fn observe_chain_exit_pass(&mut self, running: bool) {
        if running && !self.chain_exit_pass {
            self.prologue_skip_pending = true;
        }
        self.chain_exit_pass = running;
    }

    /// The return `0x20`'s exit pass: it stores `0x50` (`0x801E5590`) and
    /// branches to the state tail `0x801E5F64` without calling
    /// `FUN_801D5854`, so it arms nothing, and the walker steps the
    /// increments the last held pass armed. The Done arm re-arms a pass later.
    /// `running` holds while that pass is the newest.
    ///
    /// The engine's camera reads the target after the pass's anim and tint
    /// ticks, so a re-arm here would see the change that ended the return - a
    /// get-up that finished, a defeat fade that reached black - one pass
    /// before retail's Done arm does.
    pub fn observe_return_exit_pass(&mut self, running: bool) {
        self.return_exit_pass = running;
    }

    pub fn observe_action_state(&mut self, state: u8) {
        let prev = self.last_action_state;
        if state == prev {
            return;
        }
        self.last_action_state = state;
        self.steps_in_state = 0;
        if !SPELL_CAM_STATES.contains(&state) {
            self.spell_shot = None;
        }
        self.release_module_shot(state, prev);
        // The magic exit's camera write, on the pass that leaves `0x2E` for
        // `0x50` (`0x801E4958..0x801E497C`): a pitch at or above `0x191`
        // snaps to `0` and eye Y to the absolute `0x500`; below it the
        // framing is left alone.
        if prev == MAGIC_EXIT_STATE
            && state == ACTION_DONE_STATE
            && self.pose.pitch >= MAGIC_EXIT_PITCH_SNAP_AT
        {
            self.pose.pitch = 0.0;
            self.pose.tr[1] = MAGIC_EXIT_EYE_Y;
        }
        // The state seen is the one the newest pass ran
        // (`World::battle_camera_state`). A rung that pass's own arm stores
        // lands after its prologue drift (`0x801E29E4..0x801E2A24` runs ahead
        // of the state switch), so the pass ends on the rung itself
        // ([`Self::advance_to`]).
        if state == 0x00 {
            // The round-begin arm (`0x801E2B40`).
            self.pending_yaw_seed = Some(0);
            return;
        }
        // The seed pass `0x0C` opens every category's band; `0x50` (Done)
        // closes them. The Attack band is `0x14..=0x20`.
        let in_action = |s: u8| (ACTION_SEED_STATE..ACTION_DONE_STATE).contains(&s);
        let in_attack = |s: u8| (ATTACK_BAND_FIRST..=ATTACK_BAND_LAST).contains(&s);
        // Came through the seed pass: from outside the action bands, or from
        // the seed states themselves (`0x0C..0x14`).
        let via_seed = !in_action(prev) || prev < ATTACK_BAND_FIRST;
        if state == ACTION_SEED_STATE {
            // The `0x0C` arm stores `0x800` (`0x801E2CF8`) on its one pass.
            self.pending_yaw_seed = Some(0x800);
        } else if in_attack(state) && via_seed {
            // ... and its Attack branch `0x200` over it (`0x801E2F20`), on
            // that pass, which this one's drift follows.
            self.pending_yaw_seed = None;
            self.action_yaw = 0x200;
            self.action_yaw_drift = 0;
        } else if in_action(state) && !in_action(prev) {
            // The seed pass ran inside an earlier tick.
            self.pending_yaw_seed = None;
            self.action_yaw = 0x800;
            self.action_yaw_drift = 0;
        }
    }

    /// `FUN_8004E13C`'s value-2 re-seed (`0x8004E288..0x8004E2B4`): a clip
    /// commit whose `+0x87` byte is `2`, after one that was not, with a party
    /// seat acting, sets the yaw counter to `(rand() % 2) * 0x800 + 0x280`.
    /// The world draws the coin at the commit and counts the re-seeds; the
    /// camera applies one whenever the count moves. (The same arm's
    /// `ctx[+0xD] = 0` is the world's own write to the live style byte.)
    /// Install the options screen's Battle Camera word `_DAT_800846C0`
    /// (Close `0` / Normal `1` / Far `2`). Retail reads it in four places,
    /// all of them making the action shots calmer as it rises:
    ///
    /// - the action SM's prologue (`0x801E29D4..0x801E29DC`) skips the
    ///   per-frame `ctx[+0x6DA]` drift - and its idle-orbit store - on Far;
    /// - case 7's pull-in (`0x801D6724..0x801D6730`) needs Close;
    /// - case 8 (`0x801D6958..0x801D69EC`) holds the live yaw on Far and,
    ///   on Normal or Far, skips its dead- and live-target arms unless a
    ///   scripted fight has reached the results sequence;
    /// - the per-art attack camera's call (`0x801D7138..0x801D7144`) is
    ///   skipped on Far.
    pub fn set_camera_option(&mut self, option: u8) {
        self.option = option;
    }

    pub fn observe_swing_reseed(&mut self, (count, coin): (u32, u8)) {
        let prev = self.last_swing_seeds.replace(count);
        if prev.is_some_and(|p| p != count) {
            self.action_yaw = i32::from(coin & 1) * 0x800 + 0x280;
            self.action_yaw_drift = 0;
            self.pending_yaw_seed = None;
        }
    }

    /// The live yaw counter `ctx[+0x6DA]` the in-fight framings subtract the
    /// actor facing from (16-bit, free-running).
    pub fn action_yaw_base(&self) -> i32 {
        self.action_yaw
    }

    /// Store `ctx[+0x6DA]` from outside the action SM: the paged summon /
    /// capture modules write the same word (PROT 0903's `sh 0x200` at
    /// `0x801F738C` and its per-pass swing, PROT 0966's `0x780`), and the
    /// Done band's case 6 reads whatever they left there.
    pub fn set_action_yaw_base(&mut self, yaw: i32) {
        self.action_yaw = yaw & 0xFFFF;
        self.action_yaw_drift = 0;
        self.pending_yaw_seed = None;
    }

    /// Store `ctx[+0x6DA]` from a module arm the action SM reaches after this
    /// pass's drift: the counter advances once a pass outside the state switch
    /// (`0x801E29E4..0x801E2A24`) and ahead of it, so a store from inside the
    /// switch stands the pass undrifted. The store lands after the next drift
    /// this camera takes ([`Self::set_action_yaw_base`] lands before it).
    pub fn set_action_yaw_base_after_drift(&mut self, yaw: i32) {
        self.pending_yaw_seed = Some(yaw & 0xFFFF);
    }

    /// `ctx[+0x6DA]` as an arm inside the state switch reads it: the pass has
    /// drifted the counter by then, and this camera takes that drift after
    /// the arm, when it advances. An arm's own store this pass stands.
    pub fn action_yaw_in_pass(&self) -> i32 {
        if let Some(seed) = self.pending_yaw_seed {
            return seed;
        }
        if !self.pass_granular
            || self.results_sequencer
            || self.results_yaw_held
            || self.option == CAMERA_OPTION_FAR
        {
            return self.action_yaw;
        }
        let inc = action_yaw_pass_increment(self.frame_step.max(1));
        self.action_yaw.wrapping_add(i32::from(inc)) & 0xFFFF
    }

    /// An arm's store into `ctx[+0x6DA]` from inside the state switch, the
    /// twin of [`Self::action_yaw_in_pass`]: a value the arm only read back
    /// is no store.
    pub fn store_action_yaw_in_pass(&mut self, yaw: i32) {
        if !self.pass_granular {
            self.set_action_yaw_base(yaw);
        } else if yaw & 0xFFFF != self.action_yaw_in_pass() {
            self.set_action_yaw_base_after_drift(yaw);
        }
    }

    /// How far the prologue drift has carried the yaw counter since it was
    /// last stored outright ([`Self::action_yaw_base`] less this is the rung
    /// it stands on).
    pub fn action_yaw_drift(&self) -> i32 {
        self.action_yaw_drift
    }

    /// Put the yaw counter on the half-turn nearer `yaw`: keep it, or flip
    /// its `0x800` bit, whichever lands closer (mod `0x1000`). The strike
    /// loop's seed `(rand() % 2) * 0x800 + 0x280` is a coin on the shared
    /// `rand()` stream; an instrument replaying a capture on another stream
    /// aligns the coin with this, the way it aligns the idle orbit
    /// ([`Self::align_orbit_yaw`]). The drift below the half-turn is left
    /// to the engine.
    pub fn align_action_yaw_half(&mut self, yaw: i32) {
        let dist = |a: i32| {
            let d = (a - yaw).rem_euclid(0x1000);
            d.min(0x1000 - d)
        };
        let flipped = self.action_yaw ^ 0x800;
        if dist(flipped) < dist(self.action_yaw) {
            self.action_yaw = flipped;
        }
    }

    /// The per-action track coin `ctx[+0x26D]`
    /// ([`crate::battle_attack_camera::AttackCamCtx::phase_cursor`]).
    pub fn phase_cursor(&self) -> u8 {
        self.attack.ctx.phase_cursor
    }

    /// Put the track coin `ctx[+0x26D]` on `coin`. Retail's one writer is
    /// `FUN_8004E13C` (`sb v0,0x26d(a0)` at `0x8004E2DC`), storing `rand() %
    /// 2` on every clip commit whose header byte `+0x87` is non-zero; the
    /// port rolls it on entry into the Action phase. Like the yaw counter's
    /// half-turn ([`Self::align_action_yaw_half`]) it is a draw on the shared
    /// `rand()` stream, so an instrument replaying a capture on another
    /// stream aligns it with this. It picks the per-art track column and the
    /// case-8 dead-target yaw's `0x200` offset ([`dead_target_yaw`]).
    pub fn align_phase_cursor(&mut self, coin: u8) {
        self.attack.ctx.phase_cursor = coin & 1;
    }

    /// Install `_DAT_8007B630`, the screen-shake amplitude.
    ///
    /// The **only** retail writer of that global is the field-VM opcode
    /// `0x4C` outer-nibble `8` sub-`4` (`[4C, 84, amplitude]`, dispatcher arm
    /// `0x801E2134`, jump-table slot `0x801CEF58`), and the only callers of
    /// `FUN_801D9D30` are the field-family overlay's per-frame camera
    /// updaters (`0x801D1344` and siblings). Both ends are therefore field
    /// side: in retail the battle-action overlay occupies the same slot-A
    /// base, so no shake caller is resident during a fight. The engine drives
    /// it from the same camera because the translation pair the routine
    /// jitters, `0x800840B8/BC`, *is* this pose's `tr` - one global, one
    /// owner - and a script that raised the amplitude before a battle would
    /// otherwise leave it stranded.
    ///
    /// REF: FUN_801D9D30 (the kernel is
    /// [`legaia_engine_camera::battle_camera::apply_shake`])
    pub fn set_shake_amplitude(&mut self, amplitude: u8) {
        self.shake.amplitude = u32::from(amplitude);
    }

    /// Install the formation the far menu framing sizes itself to (retail's
    /// per-frame `min`/`max` walk over the present actors). Hosts call this
    /// as the battle formation changes; an already-armed glide is left alone.
    pub fn set_formation(&mut self, formation: Option<FormationBox>) {
        self.formation = formation;
    }

    /// The far menu framing for the live formation, at the current yaw (the
    /// idle orbit owns yaw across this transition - retail passes
    /// `_DAT_8007B792` straight through).
    pub(super) fn menu_pose(&self) -> BattleCamPose {
        menu_framing(self.formation, self.pose.yaw)
    }

    /// Point the submenu close-up at the acting battle actor. Retail
    /// rebuilds the framing from the actor record on every submenu open
    /// (`FUN_801D5854` case `0`), so hosts should call this as the active
    /// seat changes.
    ///
    /// While the close-up is up, a **different** actor re-arms it. The
    /// command flow hands the ring straight from one member to the next -
    /// every commit ends on the ring (`0x28`) for the next member owing a
    /// command or on the commit confirm (`0x6E`) - with no far framing in
    /// between, and the menu driver `FUN_801D388C` re-arms case `0` with
    /// `a0 = ctx[+0x13]`, the member now commanding (`0x801D4758..0x801D4760`,
    /// `0x801D53B4..0x801D53BC`). So the close-up glides over to the new
    /// member on the case's own `a3 = 0xC` (6 camera steps). Without the
    /// re-arm the phase never changes (`Submenu` to `Submenu`) and the camera
    /// stays on the first member for the whole command phase.
    pub fn set_actor(&mut self, actor: BattleCamActor) {
        let changed = actor != self.actor;
        self.actor = actor;
        if changed && self.phase == BattleCamPhase::Submenu {
            let mut from = self.pose;
            self.glides.clear();
            self.glides.push_back(Glide::linear(
                &mut from,
                self.actor.submenu_pose(),
                SUBMENU_TR_Z_RAW,
                self.steps_of(SUBMENU_ENTER_STEPS),
                true,
            ));
            self.pose = from;
        }
    }

    /// Install what the target cursor rests on. Every cursor move re-arms
    /// the framing case in retail (the menu driver's cursor steps call
    /// `FUN_801D5854` again with the new `+0x1DD`), so a change while a
    /// cursor framing is live glides to the new pose over the case's own
    /// `a3 = 0xC` - 6 camera steps.
    pub fn set_cursor(&mut self, cursor: Option<CursorFraming>) {
        let changed = cursor != self.cursor;
        self.cursor = cursor;
        if changed
            && matches!(
                self.phase,
                BattleCamPhase::TargetEnemy | BattleCamPhase::TargetAlly
            )
            && let Some((target, raw_z)) = self.cursor_pose()
        {
            let mut from = self.pose;
            self.glides.clear();
            self.glides.push_back(Glide::linear(
                &mut from,
                target,
                raw_z,
                self.steps_of(CURSOR_STEPS),
                true,
            ));
            self.pose = from;
        }
    }

    /// The cursor framing's target pose and raw depth, off the live pose's
    /// focus (case 1's bearing reads the camera's current focus word).
    fn cursor_pose(&self) -> Option<(BattleCamPose, i32)> {
        match self.cursor? {
            CursorFraming::Enemy { target } => Some((
                target_enemy_pose(self.actor, target, self.pose.focus),
                SWING_TR_Z_RAW,
            )),
            CursorFraming::Ally(ally) => Some((target_ally_pose(ally), SUBMENU_TR_Z_RAW)),
        }
    }

    /// Install the acting actor's target, which cases `7` and `8` frame
    /// against ([`PostActionTarget`]). Hosts call this every frame through
    /// [`drive`].
    pub fn set_post_action_target(&mut self, target: Option<PostActionTarget>) {
        self.target = target;
    }

    /// The pose and raw depth framing case `case` (`6`, `7` or `8`) would
    /// hand `FUN_801D829C` on the camera as it stands, with no glide armed.
    /// The kernel differential reads it; the step uses the same three bodies.
    pub fn framing_case_pose(&mut self, case: u8) -> Option<(BattleCamPose, i32)> {
        match case {
            6 => Some((self.action_pose(), self.live_action_framing().raw_z())),
            7 => Some((self.recover_pose(), self.recover_raw_z())),
            8 => Some(self.action_end_pose()),
            _ => None,
        }
    }

    /// Seat the counters the framing cases read off the context. A harness
    /// seam for the differential, which seeds them from retail's words.
    pub fn seat_framing_counters(
        &mut self,
        ctx: crate::battle_attack_camera::AttackCamCtx,
        yaw: i32,
        body: Option<[f32; 2]>,
    ) {
        self.attack.ctx = ctx;
        self.action_yaw = yaw;
        self.acting_body = body;
    }

    /// Case 7's framing for the live actor / target pair, on the live yaw
    /// counter and the live camera yaw (which its one-way unwrap reads).
    ///
    /// The "pull in" tweak (`0x801D6724..0x801D67BC`) is gated on
    /// `_DAT_800846C0 == 0` and then, for a party seat, on the acting
    /// actor's **live** anim id `+0x1D9` being `0x11` - the dynamic art-bank
    /// slot the commit ladder materialises a staged id `>= 0x1A` into for a
    /// party actor (`FUN_8004AD80` `0x8004B6E8..0x8004B76C`; the
    /// `battle_melee_hit_spark` capture reads `+0x1D9 = 0x11` under the
    /// latched `+0x1DB = 0x27`, mid-way into the pulled-in pose). The port's
    /// actor keeps the raw staged id, so the same test is "the latched id is
    /// the SpecialStarter `0x11` or an art constant". A monster seat pulls in on
    /// `ctx[+0x243] != 0` - the last committed clip's header byte - which the
    /// engine does not carry, so a monster's two-shot never pulls in here.
    /// The acting actor as cases 7 and 8 read it: X / Z from the body pair
    /// `+0x3C` / `+0x40` (`lh v0,0x3c(s2)` at `0x801D661C`, `lhu v0,0x3c(s2)`
    /// at `0x801D6870`), Y the live `+0x36`. Case 6 reads the live pair
    /// `+0x34` / `+0x38` instead, which is [`Self::actor`] as the host
    /// hands it.
    pub(super) fn body_actor(&self) -> BattleCamActor {
        let mut a = self.actor;
        if let Some([x, z]) = self.acting_body {
            a.world[0] = x;
            a.world[2] = z;
        }
        a
    }

    pub(super) fn recover_pose(&self) -> BattleCamPose {
        // `0x801D6738..0x801D6778`: a party seat on the art slot, a monster
        // on a clip whose solo byte is set.
        recover_framing(
            self.body_actor(),
            self.target,
            self.live_action_framing(),
            self.pose.yaw,
            self.recover_pull_in(),
        )
    }

    /// Case 7's pull-in gate, `0x801D6738..0x801D6778`: a party seat on the
    /// art slot, a monster on `ctx[+0x243]`.
    fn recover_pull_in(&self) -> bool {
        self.option == CAMERA_OPTION_CLOSE
            && if self.action.party_slot {
                self.attack.actor.is_some_and(|c| {
                    c.art_id == 0x11 || c.art_id >= crate::battle_attack_camera::FIRST_ART
                })
            } else {
                self.live_action_framing().solo
            }
    }

    /// The depth case 7 walks in: the glide converges TR z in the raw space
    /// ([`Self::recover_pose`]'s target carries the same value prescaled), and
    /// the pull-in takes `3z/5` of it (`0x801D6780..0x801D67B8`).
    fn recover_raw_z(&self) -> i32 {
        let raw = self.live_action_framing().depth_raw;
        if self.recover_pull_in() {
            raw * 3 / 5
        } else {
            raw
        }
    }

    /// Case 8's framing for the live pair, plus the eye-space Z **in world
    /// units** the glide has to converge on - the death re-frame moves TR.z
    /// by `4 * ctx[+0x270]` in that space, so a caller that re-derived the
    /// depth from [`ActionFraming::depth_raw`] would walk to the wrong place.
    ///
    /// Retail's dead-target arm (`0x801D6A20`, taken when the framed target's
    /// live-HP halfword is zero) is reached here through
    /// [`PostActionTarget::live`]. The port conflates retail's two separate
    /// tests - the node test `actor_table[target][+4] != 0` that picks the
    /// focus, and `target[+0x14C] == 0` that opens this arm - into that one
    /// flag, which is the same conflation the focus fork already documents.
    pub(super) fn action_end_pose(&mut self) -> (BattleCamPose, i32) {
        let f = self.live_action_framing();
        let actor = self.body_actor();
        let mut pose = action_end_framing(actor, self.target, f, self.pose.yaw);
        let mut raw_z = f.depth_raw;
        // The Battle Camera option's yaw (`0x801D6958..0x801D69A4`): Far holds
        // the live yaw; Normal on the battle-over signal holds it and walks it
        // on by `4 * step / 3`.
        match self.option {
            CAMERA_OPTION_FAR => pose.yaw = self.pose.yaw,
            CAMERA_OPTION_NORMAL if f.battle_over => {
                let step = i64::from(self.frame_step) * 4;
                pose.yaw = self.pose.yaw + ((step * 0x5555_5556) >> 32) as f32;
            }
            _ => {}
        }
        // `0x801D69A8..0x801D69EC`: the target arms run for a real target
        // on Close, or off Close in a scripted fight once the results word
        // `_DAT_8007BD2C` is non-zero.
        if let Some(t) = self.target
            && (self.option == CAMERA_OPTION_CLOSE || (f.results_word && f.scripted))
        {
            if t.live {
                raw_z = apply_live_target_reframe(&mut pose, t, f.depth_raw, self.pose);
            } else {
                // Both dead-target arms start from the target-facing yaw.
                let yaw = dead_target_yaw(t.facing, self.attack.ctx.phase_cursor, f);
                if t.node_gone || t.lone_defeat {
                    // The stand-off arm adds the live ladder rather than
                    // zeroing it.
                    let yaw = yaw + self.action_yaw;
                    raw_z = apply_node_gone_reframe(&mut pose, actor, yaw, f.body_radius);
                } else {
                    // Stored straight over the unwrapped base (`sh v1,0x12(sp)`);
                    // the tween builder's shortest-arc adjust takes it from there.
                    pose.yaw = yaw.rem_euclid(4096) as f32;
                    // The death re-frame owns the yaw ladder too: `sh
                    // zero,0x4(t0)` with `t0 = ctx + 0x6D6` zeroes `ctx[+0x6DA]`
                    // before the fork.
                    self.action_yaw = 0;
                    self.action_yaw_drift = 0;
                    let ramp = self.attack.ctx.death_ramp;
                    if apply_death_reframe(&mut pose, f.depth_raw, ramp, t.world[1]) {
                        self.attack.ctx.death_ramp = 0;
                    } else {
                        raw_z = f.depth_raw - 4 * i32::from(ramp);
                    }
                }
            }
        }
        // The tail at `0x801D6E84`, on every path: off Close in a scripted
        // fight the battle-over signal holds the live pitch and height over
        // a fixed depth.
        if f.scripted && self.option != CAMERA_OPTION_CLOSE && f.battle_over {
            pose.pitch = self.pose.pitch;
            pose.tr[1] = self.pose.tr[1];
            raw_z = 0x600;
            pose.tr[2] = prescale_tr_z(raw_z);
        }
        (pose, raw_z)
    }

    /// Which framing owns the camera this frame. Hosts export it so what the
    /// camera is *doing* is observable - a pose alone cannot distinguish "far
    /// framing, mid-glide" from "action close-up, settled".
    pub fn phase(&self) -> BattleCamPhase {
        self.phase
    }

    /// Whether a glide is still carrying the camera toward its framing - the
    /// capture harness's "settled" test, since a retail capture of a menu is
    /// taken on a camera that has long arrived.
    pub fn is_gliding(&self) -> bool {
        !self.glides.is_empty()
    }

    /// The pose the glide in flight is heading for (the current pose when
    /// none is) - what the retail comparison corpus sets against a
    /// capture's tween-table endpoints.
    pub fn glide_target(&self) -> BattleCamPose {
        self.glides.front().map_or(self.pose, |g| g.target)
    }

    /// The endpoint of the tween still walking the camera (`FUN_801D829C`'s
    /// table under the walker `FUN_8002149C`), a module's shot ahead of the
    /// framing's own; `None` once it has landed. A yaw the tween does not
    /// drive reads as the live one.
    pub fn tween_end(&self) -> Option<BattleCamPose> {
        let g = self
            .module_glide
            .as_ref()
            .or_else(|| self.glides.front())
            .filter(|g| !g.landed())?;
        let mut end = g.target;
        if !g.yaw_glides {
            end.yaw = self.pose.yaw;
        }
        Some(end)
    }

    /// Phase-align the idle orbit's clock: set the free-running azimuth to
    /// `yaw` (12-bit units). Applies only where the orbit owns yaw - the
    /// [`BattleCamPhase::Menu`] far framing with no yaw glide in flight - and
    /// returns whether it did.
    ///
    /// The orbit is a clock (`-4` per camera step from whatever azimuth the
    /// field left), so a comparison against one retail instant reads the
    /// capture's timing unless the two clocks are aligned; this is the
    /// capture harness's handle for that, the camera twin of the field HUD
    /// countdown hold. Nothing in play calls it.
    pub fn align_orbit_yaw(&mut self, yaw: f32) -> bool {
        let yaw_gliding = self.glides.front().is_some_and(|g| g.yaw_glides);
        if (self.phase != BattleCamPhase::Menu && !self.framing_held) || yaw_gliding {
            return false;
        }
        self.pose.yaw = yaw.rem_euclid(4096.0);
        true
    }

    /// Stand the far framing `left` display frames short of its end, on the
    /// case-9 arm the camera last set out on: each component at its origin
    /// moved `inc * walked` toward the framing and clamped there, with
    /// `inc = ceil(|gap| / 0xE)` - `FUN_801D829C`'s per-frame increment
    /// (`0x801D8438..0x801D847C`), which `FUN_8002149C` adds once a frame and
    /// clamps on the endpoint. Yaw is left to the idle orbit
    /// ([`Self::align_orbit_yaw`]). A glide toward the framing is re-armed
    /// from the new pose. Returns `false` outside [`BattleCamPhase::Menu`] or
    /// before any case-9 arm.
    ///
    /// The engine's own arm sets out from its own origin; this places it on
    /// retail's clock - how many frames of the arm retail's displayed frame
    /// had left - which a capture read off retail's step table. The capture
    /// harness's handle, the far-framing twin of [`Self::align_glide_origin`].
    /// Nothing in play calls it.
    ///
    /// REF: FUN_801D829C, FUN_8002149C
    pub fn align_menu_glide_frames_left(&mut self, left: f32) -> bool {
        let Some((origin, frames)) = self.menu_glide_from else {
            return false;
        };
        if self.phase != BattleCamPhase::Menu {
            return false;
        }
        let target = self.menu_pose();
        let walked = (frames as f32 - left.max(0.0)).clamp(0.0, frames as f32);
        let walk = |from: f32, to: f32| {
            let gap = to - from;
            let inc = (gap.abs() / frames as f32).ceil();
            from + (inc * walked).min(gap.abs()).copysign(gap)
        };
        self.pose.pitch = walk(origin.pitch, target.pitch);
        for k in 0..3 {
            self.pose.tr[k] = walk(origin.tr[k], target.tr[k]);
            self.pose.focus[k] = walk(origin.focus[k], target.focus[k]);
        }
        self.glides.clear();
        let steps = self.frames_to_steps(left.max(0.0).ceil() as u32);
        let mut from = self.pose;
        let g = Glide::linear(&mut from, target, menu_raw_z(self.formation), steps, false);
        self.pose = from;
        self.glides.push_back(g);
        true
    }

    /// [`Self::align_menu_glide_frames_left`] on retail's own table: stand on
    /// `shown` (pitch, translation and focus; the yaw stays the orbit's) with
    /// `left` frames of the arm to go, keeping the pose already walked on a
    /// `NaN` component (one retail's table has landed, so the table no longer
    /// says where it stood). The engine's arm sets out from the pose its own
    /// sweep left, so its increments miss retail's by a few percent, which a
    /// walk of hundreds of units a frame shows at a close-up.
    /// The capture harness's handle. Nothing in play calls it.
    pub fn align_menu_glide_pose(&mut self, shown: BattleCamPose, left: f32) -> bool {
        if self.menu_glide_from.is_none() || self.phase != BattleCamPhase::Menu {
            return false;
        }
        let target = self.menu_pose();
        let pick = |walked: f32, table: f32| if table.is_nan() { walked } else { table };
        let mut from = BattleCamPose {
            pitch: pick(self.pose.pitch, shown.pitch),
            yaw: self.pose.yaw,
            tr: std::array::from_fn(|k| pick(self.pose.tr[k], shown.tr[k])),
            focus: std::array::from_fn(|k| pick(self.pose.focus[k], shown.focus[k])),
            roll: 0.0,
        };
        let steps = self.frames_to_steps(left.max(0.0).ceil() as u32);
        let g = Glide::linear(&mut from, target, menu_raw_z(self.formation), steps, false);
        self.pose = from;
        self.glides.clear();
        self.glides.push_back(g);
        true
    }

    /// Take a capture's live pose outright. A capture on the very pass an art
    /// committed (close-up accumulator `0`: the commit `FUN_8004AD80` zeroes
    /// it after the pass's framing ran) holds a step table armed on the clip
    /// before, which the engine's framing, reading the new clip, cannot agree
    /// with on any endpoint, so [`Self::align_glide_origin`] refuses it.
    pub fn align_commit_pass(&mut self, live: BattleCamPose) {
        self.pose = live;
        self.glides.clear();
    }

    /// Whether the glide in flight heads for retail's framing on every
    /// component: its endpoint agrees with `end` (retail's tween-table
    /// endpoints) within [`Self::align_glide_origin`]'s per-component
    /// tolerances. A glide that does walks retail's own step table, so a pose
    /// read off that table at another instant (the frame the display showed)
    /// is one the engine's glide passes through too. Never in the far
    /// framing's [`BattleCamPhase::Menu`] phase. Nothing in play calls it.
    pub fn glide_endpoint_matches(&self, end: BattleCamPose) -> bool {
        self.glide_endpoint_matches_to(end, self.glide_target())
    }

    /// [`Self::glide_endpoint_matches`] against an explicit framing
    /// `target` rather than the glide in flight - the framing the camera
    /// would arm on the ground as it now stands
    /// (`World::battle_camera_framing_now`).
    pub fn glide_endpoint_matches_to(&self, end: BattleCamPose, target: BattleCamPose) -> bool {
        if self.phase == BattleCamPhase::Menu {
            return false;
        }
        let ang = |a: f32, b: f32| ((a - b).rem_euclid(4096.0)).min((b - a).rem_euclid(4096.0));
        ang(target.pitch, end.pitch) <= ALIGN_ANGLE_TOLERANCE
            && ang(target.yaw, end.yaw) <= ALIGN_ANGLE_TOLERANCE
            && (0..3).all(|k| {
                (target.tr[k] - end.tr[k]).abs() <= ALIGN_TR_TOLERANCE
                    && (target.focus[k] - end.focus[k]).abs() <= ALIGN_FOCUS_TOLERANCE
            })
    }

    /// [`Self::glide_endpoint_matches_to`] over the components the displayed
    /// pose `shown` walked back off retail's live pose `live` only. A
    /// component retail's table holds still reads the same on the displayed
    /// frame as on the RAM's, so whether the engine's glide would walk it the
    /// same way says nothing about the walk back; it is the components that
    /// moved whose table has to be the engine's. `koru_pre_*`'s Done tail
    /// holds its pitch at `-23` (the strike's residue) where the replay's
    /// case 8 holds `-26`, while yaw, depth and focus walk to retail's
    /// endpoints exactly.
    ///
    /// A component both framings hold ([`Self::framing_held_components`])
    /// passes too: its endpoint is the live value the arm found, which is
    /// history and not framing, so the two endpoints may differ by however
    /// far the two strikes' walks parted.
    pub fn glide_endpoint_matches_walked(
        &self,
        end: BattleCamPose,
        target: BattleCamPose,
        live: BattleCamPose,
        shown: BattleCamPose,
    ) -> bool {
        if self.phase == BattleCamPhase::Menu {
            return false;
        }
        let ang = |a: f32, b: f32| ((a - b).rem_euclid(4096.0)).min((b - a).rem_euclid(4096.0));
        let held_ang = |a: f32, b: f32| ang(a, b) == 0.0;
        let both_hold = self.framing_held_components(end, target, live);
        let held = |bit: u8| both_hold & bit != 0;
        (held_ang(live.pitch, shown.pitch)
            || held(1)
            || ang(target.pitch, end.pitch) <= ALIGN_ANGLE_TOLERANCE)
            && (held_ang(live.yaw, shown.yaw)
                || held(2)
                || ang(target.yaw, end.yaw) <= ALIGN_ANGLE_TOLERANCE)
            && (0..3).all(|k| {
                (live.tr[k] == shown.tr[k]
                    || held(4 << k)
                    || (target.tr[k] - end.tr[k]).abs() <= ALIGN_TR_TOLERANCE)
                    && (live.focus[k] == shown.focus[k]
                        || held(32 << k)
                        || (target.focus[k] - end.focus[k]).abs() <= ALIGN_FOCUS_TOLERANCE)
            })
    }

    /// The components both framings **hold**, as a mask in [`BattleCamPose`]
    /// order: retail's table aims the component at its own live value
    /// (`end == live`), and the engine's glide aims it at the value it
    /// stands on (`target == pose`). Case 8 on an idle monster holds the
    /// live camera's pitch and `TR.y` (`0x801D6BFC`), so its endpoint for
    /// either is whatever the strike band's walk left, not a framing:
    /// `koru_pre_*` holds pitch `-23` where the replay's holds `-26`.
    pub fn framing_held_components(
        &self,
        end: BattleCamPose,
        target: BattleCamPose,
        live: BattleCamPose,
    ) -> u8 {
        let ang = |a: f32, b: f32| ((a - b).rem_euclid(4096.0)).min((b - a).rem_euclid(4096.0));
        let ret = [
            ang(end.pitch, live.pitch) == 0.0,
            ang(end.yaw, live.yaw) == 0.0,
            end.tr[0] == live.tr[0],
            end.tr[1] == live.tr[1],
            end.tr[2] == live.tr[2],
            end.focus[0] == live.focus[0],
            end.focus[1] == live.focus[1],
            end.focus[2] == live.focus[2],
        ];
        let own = [
            ang(target.pitch, self.pose.pitch) < 0.5,
            ang(target.yaw, self.pose.yaw) < 0.5,
            (target.tr[0] - self.pose.tr[0]).abs() < 0.5,
            (target.tr[1] - self.pose.tr[1]).abs() < 0.5,
            (target.tr[2] - self.pose.tr[2]).abs() < 0.5,
            (target.focus[0] - self.pose.focus[0]).abs() < 0.5,
            (target.focus[1] - self.pose.focus[1]).abs() < 0.5,
            (target.focus[2] - self.pose.focus[2]).abs() < 0.5,
        ];
        (0..8).fold(0u8, |m, k| if ret[k] && own[k] { m | 1 << k } else { m })
    }

    /// Stand the yaw on `shown` when [`Self::align_glide_origin_to`] placed
    /// it by the ease band (its endpoint `target` within
    /// [`ALIGN_YAW_EASE_BAND`] of retail's `end` but not on it, and `mask`
    /// carrying the yaw bit). Returns the yaw bit when it moved the yaw.
    ///
    /// The ease band puts the engine's yaw as far short of its own endpoint
    /// as retail's stood from retail's, which keeps the endpoints' difference
    /// on the `camera` channel. A frame drawn there turns the scene by that
    /// difference. A party strike's recover glide re-arms its yaw endpoint
    /// on the striker's walk back every pass (`battle_rikuroa_party_vahn_chain_open`:
    /// `592`, `566`, `537`, `510` on successive passes), so a replay a pass
    /// apart frames `28` units off, and a ghosted body beside the eye swings
    /// a third of the screen on it. The image child therefore draws
    /// retail's own yaw.
    pub fn seat_eased_yaw(
        &mut self,
        shown: BattleCamPose,
        end: BattleCamPose,
        target: BattleCamPose,
        mask: u8,
    ) -> u8 {
        let ang = |a: f32, b: f32| ((a - b).rem_euclid(4096.0)).min((b - a).rem_euclid(4096.0));
        if mask & 2 == 0 || ang(target.yaw, end.yaw) <= ALIGN_ANGLE_TOLERANCE {
            return 0;
        }
        self.seat_pose_components(shown, 2)
    }

    /// Stand the components in `mask` ([`BattleCamPose`] order) on `shown`:
    /// a displayed frame's held components, which
    /// [`Self::align_glide_origin_to`] leaves on the engine's own value when
    /// the two held endpoints differ ([`Self::framing_held_components`]).
    /// Returns `mask`.
    pub fn seat_pose_components(&mut self, shown: BattleCamPose, mask: u8) -> u8 {
        let nearest = |from: f32, to: f32| {
            let d = (to - from).rem_euclid(4096.0);
            from + if d > 2048.0 { d - 4096.0 } else { d }
        };
        if mask & 1 != 0 {
            self.pose.pitch = nearest(self.pose.pitch, shown.pitch);
        }
        if mask & 2 != 0 {
            self.pose.yaw = nearest(self.pose.yaw, shown.yaw);
        }
        for k in 0..3 {
            if mask & (4 << k) != 0 {
                self.pose.tr[k] = shown.tr[k];
            }
            if mask & (32 << k) != 0 {
                self.pose.focus[k] = shown.focus[k];
            }
        }
        mask
    }

    /// Phase-align the glide's **origin** to a retail instant: every driven
    /// component whose framing endpoint agrees with retail's (`end`, the
    /// endpoints of retail's tween table `ctx[+0x118C]`) takes retail's live
    /// value (`live`), and keeps stepping toward its own endpoint from
    /// there. Components whose endpoints disagree are left alone, so a wrong
    /// framing still reads as one. Applies outside the far framing's
    /// [`BattleCamPhase::Menu`] phase only (the orbit has its own clock,
    /// [`Self::align_orbit_yaw`]); returns the aligned components as a mask
    /// in [`BattleCamPose`] order (`pitch, yaw, tr.x/y/z, focus.x/y/z`).
    ///
    /// Where a glide starts is the previous framing's leftover: the side and
    /// tilt an earlier action's `rand()` coin chose, the orbit's clock at the
    /// commit, how far the last re-arm got. A replay reaches a capture's
    /// action on its own stream, so its glide sets out from somewhere else
    /// even when it is heading to retail's framing; this is the capture
    /// harness's handle for scoring the framing rather than that history,
    /// the in-action twin of the orbit alignment. Nothing in play calls it.
    pub fn align_glide_origin(&mut self, live: BattleCamPose, end: BattleCamPose) -> u8 {
        let target = self.glide_target();
        self.align_glide_origin_to(live, end, target)
    }

    /// [`Self::align_glide_origin`] against an explicit framing `target`:
    /// the endpoint the camera's framing law arms on the ground as it now
    /// stands, which a caller that has just moved the combatants supplies
    /// (`World::battle_camera_framing_now`). The pose still takes retail's
    /// live value only on the components whose endpoint agrees.
    pub fn align_glide_origin_to(
        &mut self,
        live: BattleCamPose,
        end: BattleCamPose,
        target: BattleCamPose,
    ) -> u8 {
        if self.phase == BattleCamPhase::Menu {
            return 0;
        }
        let ang = |a: f32, b: f32| ((a - b).rem_euclid(4096.0)).min((b - a).rem_euclid(4096.0));
        let mut mask = 0u8;
        // Both angles keep the engine's own unwrap: each lands on the live
        // angle's representative nearest its current value (retail's words
        // are masked to 12 bits; the summon close-up's pitch runs negative).
        let nearest = |from: f32, to: f32| {
            let d = (to - from).rem_euclid(4096.0);
            from + if d > 2048.0 { d - 4096.0 } else { d }
        };
        if ang(target.pitch, end.pitch) <= ALIGN_ANGLE_TOLERANCE {
            self.pose.pitch = nearest(self.pose.pitch, live.pitch);
            mask |= 1;
        }
        // A turning magic-band shot aims the yaw a step past the live one
        // every pass, so its endpoint is the live yaw's own clock: with the
        // shot's pitch on retail's, the live yaw is phase-aligned the way
        // the idle orbit's is ([`Self::align_orbit_yaw`]).
        let turning = self
            .spell_shot
            .is_some_and(|(case, _)| SPELL_CAM_TURNING_CASES.contains(&case))
            && ang(target.pitch, end.pitch) <= ALIGN_ANGLE_TOLERANCE;
        let yaw_exact = turning || ang(target.yaw, end.yaw) <= ALIGN_ANGLE_TOLERANCE;
        if yaw_exact {
            self.pose.yaw = nearest(self.pose.yaw, live.yaw);
            mask |= 2;
        } else if ang(target.yaw, end.yaw) <= ALIGN_YAW_EASE_BAND
            && (target.focus[0] - end.focus[0]).abs() + (target.focus[2] - end.focus[2]).abs()
                <= ALIGN_FOCUS_EASE_BAND
        {
            // The same framing of the same bodies on ground a few units off:
            // the yaw endpoint carries a heading, which a replay lands within
            // a band of, not on. When the two eases close on their endpoints
            // from **opposite** sides the live yaws differ by where each
            // glide set out from, not by the framing, so the engine's is
            // put as far short of its own endpoint as retail's live yaw
            // still stood from its - the channel then reads the endpoints'
            // difference. Eases on the same side, or an engine glide that
            // has landed, keep the engine's own yaw.
            let signed = |a: f32, b: f32| (a - b + 2048.0).rem_euclid(4096.0) - 2048.0;
            let own = signed(self.pose.yaw, target.yaw);
            let left = signed(live.yaw, end.yaw);
            if own.abs() > ALIGN_ANGLE_TOLERANCE && own * left < 0.0 {
                self.pose.yaw = nearest(self.pose.yaw, target.yaw + left);
                mask |= 2;
            }
        }
        // A yaw whose endpoint agrees to the unit has just taken retail's
        // live value - retail's point in its ease. The focus endpoint is a
        // midpoint of body pairs, which a replay lands within a few steps of
        // and not on; left on the engine's own glide it would draw the
        // focus at another point of the ease than the yaw. Over the same
        // bodies (the yaw tier's focus band) retail's live focus still stood
        // `live - end` short of its endpoint - how far its ease had come from
        // a start no word records - so the engine's is put that far short of
        // its own, and the channel reads the endpoints' difference
        // (`player_steal_skeleton_pre`: yaw `3239` four passes into its ease
        // onto `2358`, the case-7 focus `110` / `122` short of an endpoint
        // the engine's lands `16` off, where the engine's own glide had
        // closed to `20` short).
        let same_framing = yaw_exact
            && (target.focus[0] - end.focus[0]).abs() + (target.focus[2] - end.focus[2]).abs()
                <= ALIGN_FOCUS_EASE_BAND;
        for k in 0..3 {
            if (target.tr[k] - end.tr[k]).abs() <= ALIGN_TR_TOLERANCE {
                self.pose.tr[k] = live.tr[k];
                mask |= 4 << k;
            }
            if (target.focus[k] - end.focus[k]).abs() <= ALIGN_FOCUS_TOLERANCE {
                self.pose.focus[k] = live.focus[k];
                mask |= 32 << k;
            } else if same_framing && self.is_gliding() {
                self.pose.focus[k] = target.focus[k] + (live.focus[k] - end.focus[k]);
                mask |= 32 << k;
            }
        }
        mask
    }

    /// Phase-align the close-up accumulator `ctx[+0x87C]` to a retail
    /// instant while the summon close-up ([`SUMMON_CAST_STATES`]) owns the
    /// camera, and carry the pose with it; returns whether anything moved.
    ///
    /// Two clocks part between a capture and its replay there:
    ///
    /// - **The accumulator at the flash.** The flash that dates a `0x34`
    ///   capture is spawned by the invoke clip's first effect record, so the
    ///   accumulator at a given flash age is the accumulator at the spawn
    ///   plus `8` a vsync. Retail's stands on `248`, `256` or `264` at Vahn's
    ///   spawn across the captures - its passes are two or three vsyncs
    ///   long frame by frame, and both clocks move a whole pass at a time -
    ///   where the port's vsync-paced clip spawns on `264` every time. Which
    ///   of those a capture holds is its frame-step history, recorded
    ///   nowhere.
    /// - **The pass boundary.** A retail capture is the state after a whole
    ///   pass: the accumulator and the walker have both just stepped. The
    ///   port adds `8` every display frame and steps the camera every
    ///   [`Self::frame_step`] of them, so a gate that holds between two
    ///   camera steps reads a pose up to two frames of accumulator old (at
    ///   step `3`, where the three-frame tween lands every pass, that is the
    ///   whole of the difference).
    ///
    /// The close-up is linear in the accumulator and re-armed every pass, so
    /// the eased pose trails its target by a constant and moves by the
    /// target's own difference: the pose is carried from the accumulator of
    /// the last camera step to retail's - with the pitch ramp, while it has
    /// not reached its cap - and the pass restarts here. An
    /// accumulator further than [`CLOSE_UP_ALIGN_TOLERANCE`] from retail's
    /// is left alone: that is a cue on another frame, not a pass boundary.
    /// The capture harness's handle, the accumulator twin of
    /// [`Self::align_orbit_yaw`]; nothing in play calls it.
    pub fn align_close_up_accum(&mut self, accum: u32) -> bool {
        let have = self.attack.ctx.accum;
        // The accumulator the pose was last stepped on.
        let stepped = have.saturating_sub(
            self.frame_accum as u32 * crate::battle_attack_camera::AttackCamCtx::RAMP_SCALE,
        );
        if self.phase != BattleCamPhase::Action
            || !SUMMON_CAST_STATES.contains(&self.last_action_state)
            || have.abs_diff(accum) > CLOSE_UP_ALIGN_TOLERANCE
            || (have == accum && stepped == accum)
        {
            return false;
        }
        // The pitch ramp `ctx[+0x26E]` runs beside the accumulator from the
        // same commit until its cap, so while the two still agree it is
        // carried too (an early `0x33` capture is pitched by it).
        use crate::battle_attack_camera::AttackCamCtx;
        let cap = u32::from(AttackCamCtx::RAMP_CAP);
        let ramp = self.attack.ctx.ramp;
        let tracks = u32::from(ramp) == have.min(cap);
        let ramp_at = |a: u32| if tracks { a.min(cap) as u8 } else { ramp };
        let (old, _) = summon_cast_framing(self.actor, self.acting_body, stepped, ramp_at(stepped));
        let (new, _) = summon_cast_framing(self.actor, self.acting_body, accum, ramp_at(accum));
        let turn = (new.yaw - old.yaw + 2048.0).rem_euclid(4096.0) - 2048.0;
        self.pose.yaw = (self.pose.yaw + turn).rem_euclid(4096.0);
        self.pose.pitch += new.pitch - old.pitch;
        self.pose.tr[1] += new.tr[1] - old.tr[1];
        self.pose.tr[2] += new.tr[2] - old.tr[2];
        self.attack.ctx.accum = accum;
        self.attack.ctx.ramp = ramp_at(accum);
        self.frame_accum = 0;
        true
    }

    /// Put the summon close-up's yaw on retail's `trail`: the yaw less twice
    /// the accumulator. The ease into the close-up leaves the yaw a constant
    /// off its law, which a unit of the orbit's clock at the dispatch moves by
    /// one ([`CLOSE_UP_YAW_TRAIL_TOLERANCE`]); a yaw further off is another
    /// framing and is left alone. The capture harness's handle, beside
    /// [`Self::align_close_up_accum`]; nothing in play calls it.
    pub fn align_close_up_yaw(&mut self, trail: u16) -> bool {
        if self.phase != BattleCamPhase::Action
            || !SUMMON_CAST_STATES.contains(&self.last_action_state)
        {
            return false;
        }
        let want = f32::from(trail) + 2.0 * self.attack.ctx.accum as f32;
        let off = (want - self.pose.yaw + 2048.0).rem_euclid(4096.0) - 2048.0;
        if off == 0.0 || off.abs() > CLOSE_UP_YAW_TRAIL_TOLERANCE {
            return false;
        }
        self.pose.yaw = (self.pose.yaw + off).rem_euclid(4096.0);
        true
    }

    /// Stand the summon close-up's focus on the body pair `body` (`x`, `z`)
    /// a retail capture's **displayed** frame was framed on.
    ///
    /// `FUN_801DC0A0` case `0x12` re-arms the close-up on every `0x33` /
    /// `0x34` pass with the focus on the caster's body pair `+0x3C` / `+0x40`
    /// (`lhu v0,0x3c(s2)` / `lhu v0,0x40(s2)` at `0x801DCD74..0x801DCD84`),
    /// and that pair is what the previous pass's decode left
    /// (`FUN_8004998C`, `0x8004A3DC..0x8004A5F8`): the action SM ticks
    /// before the draw. The frame on screen is two passes older than the
    /// RAM's cursor, so its focus is the body pair of the pose three passes
    /// back, not the live pair a capture's RAM holds. The harness reads that
    /// pair off the caster's cursor ring; returns whether the close-up owns
    /// the camera and took it. Nothing in play calls it.
    pub fn align_summon_focus(&mut self, body: [f32; 2]) -> bool {
        if self.phase != BattleCamPhase::Action
            || !SUMMON_CAST_STATES.contains(&self.last_action_state)
        {
            return false;
        }
        self.pose.focus[0] = body[0];
        self.pose.focus[2] = body[1];
        true
    }

    /// Stand the summon close-up's eye on the words a retail capture's
    /// **displayed** frame drew (`None` keeps the replay's word).
    ///
    /// The close-up re-arms every pass from the live eye
    /// (`FUN_801DC0A0` case `0x12`, `FUN_801D829C`), so the eye carries its
    /// own history: on step `2` the walker adds `2 * ceil(gap / 3)` a pass
    /// and an odd unit never leaves the chain. A replay that set out a unit
    /// off retail stays a unit off (`gimard_summon_start` walks
    /// `2161, 2085, 2009, 1931` against the replay's `2162, 2086, 2008,
    /// 1932`). The harness reads retail's words off the walker tasks;
    /// returns whether the close-up owns the camera and took them. Nothing
    /// in play calls it.
    pub fn align_summon_eye(&mut self, eye: [Option<f32>; 3]) -> bool {
        if self.phase != BattleCamPhase::Action
            || !SUMMON_CAST_STATES.contains(&self.last_action_state)
        {
            return false;
        }
        for (k, w) in eye.into_iter().enumerate() {
            if let Some(w) = w {
                self.pose.tr[k] = w;
            }
        }
        true
    }

    /// Seat the framing prologue's counters as a state's RAM holds them:
    /// the pitch ramp `ctx[+0x26E]`, its latch `+0x26F`, the death ramp
    /// `+0x270` and the close-up accumulator `+0x87C`
    /// (`0x801D58F8..0x801D5960`, `0x801D5900..0x801D5914`). A replay
    /// reaches a capture's gate on its own passes since the clip commit
    /// that zeroed them, and the arms that frame off the accumulator (a
    /// monster special's dolly) carry the difference into every pass. A
    /// harness seat; nothing in play calls it.
    pub fn seat_attack_counters(&mut self, ramp: u8, latch: u8, death_ramp: u8, accum: u32) {
        let c = &mut self.attack.ctx;
        c.ramp = ramp;
        c.latch = latch;
        c.death_ramp = death_ramp;
        c.accum = accum;
    }

    /// Retail's `ctx[+0x87C]` - the close-up accumulator the framing
    /// prologues advance by `8` a display frame and the active actor's clip
    /// commit zeroes ([`Self::observe_active_commits`]).
    pub fn close_up_accum(&self) -> u32 {
        self.attack.ctx.accum
    }

    /// [`Self::close_up_accum`] as it runs without the natural-end
    /// re-commits of a looping clip: zeroed by each clip the active actor
    /// installs (a new action does not zero it, as it does not zero the
    /// accumulator), advanced `8` a display frame
    /// beside the accumulator. Port-only - retail's accumulator restarts on
    /// those re-commits too, so this is an upper bound on it while the
    /// engine plays retail's clip, and it keeps counting through a loop the
    /// engine plays where retail held another (the retail comparison
    /// corpus dates its capture-band holds by it).
    pub fn clip_age(&self) -> u32 {
        self.clip_age
    }

    /// Camera steps taken since the action-SM state last changed
    /// ([`Self::observe_action_state`]). Port-only: retail's framing call and
    /// its walker run inside one pass, so a capture of a state is always at
    /// least one pass in; the engine changes state on a tick and steps its
    /// camera on every [`Self::frame_step`]-th, so the tick that enters a
    /// state may not have stepped in it yet.
    pub fn steps_in_state(&self) -> u32 {
        self.steps_in_state
    }

    /// The focus pair `_DAT_80089118` / `_DAT_80089120` as retail stores it:
    /// the negated focus `x` / `z`, on the integer grid.
    pub fn focus_pair(&self) -> (i32, i32) {
        (
            -(self.pose.focus[0].round() as i32),
            -(self.pose.focus[2].round() as i32),
        )
    }

    /// Move the focus by the change a formation walk made to the focus pair
    /// ([`Self::focus_pair`]): the action seed's recentre `FUN_801EFE44`
    /// adds the box centroid it takes off every combatant onto the pair
    /// (and scales it with a squash), so the focus moves with the formation
    /// and the framing tween that follows re-arms from there. A glide in
    /// flight keeps its endpoint; the next pass re-arms it.
    pub fn shift_focus_pair(&mut self, from: (i32, i32), to: (i32, i32)) {
        self.pose.focus[0] -= (to.0 - from.0) as f32;
        self.pose.focus[2] -= (to.1 - from.1) as f32;
    }

    /// Stand the camera on `pose` as the capture harness read it off retail,
    /// whatever the framing law armed here.
    pub fn stand_on_pose(&mut self, pose: BattleCamPose) {
        self.pose = pose;
        self.roll = pose.roll as i16;
    }

    /// Current camera pose (12-bit angle units + eye-space TR), **with** the
    /// live screen-shake offset folded into the translation pair - which is
    /// where retail's `FUN_801D9D30` puts it.
    pub fn pose(&self) -> BattleCamPose {
        let mut p = self.framing_pose();
        p.tr[0] += self.shake.accum[0] as f32;
        p.tr[1] += self.shake.accum[1] as f32;
        p
    }

    /// The pose the frame driver reads ahead of the walker task. The builder
    /// `FUN_801D829C` only arms a cut, and the walker `FUN_8002149C` lands it
    /// later in the same frame; the port lands it on the arm, so until this
    /// pass's camera step the globals retail still holds are kept beside the
    /// pose. The near-camera ghost pass `FUN_8004DC68` reads them there.
    pub fn pose_before_walker(&self) -> BattleCamPose {
        self.pre_walk_pose.unwrap_or_else(|| self.pose())
    }

    /// The walker has run: the cut it landed is the live pose.
    pub fn settle_walker(&mut self) {
        self.pre_walk_pose = None;
    }

    /// The framing pose without the shake - the value the phase script's
    /// glides converge on, and the one a test asserts a framing against.
    /// The roll is the held global's ([`Self::roll`]).
    pub fn framing_pose(&self) -> BattleCamPose {
        BattleCamPose {
            roll: f32::from(self.roll),
            ..self.pose
        }
    }

    /// The live shake offset (retail `DAT_801C6EA4 + 0x18/+0x1C`).
    pub fn shake_offset(&self) -> [i32; 2] {
        self.shake.offset
    }

    /// The action framing for the acting actor, as case 6 would build it
    /// now - on the live `ctx[+0x6DA]` counter.
    pub(super) fn action_pose(&self) -> BattleCamPose {
        action_framing(self.actor, self.live_action_framing())
    }

    /// [`Self::action`] with the live yaw counter and close-up counters
    /// substituted in, and the swing-clip commit's `ctx[+0xD] = 0` applied
    /// while it is latched.
    pub(super) fn live_action_framing(&self) -> ActionFraming {
        ActionFraming {
            yaw_base: self.action_yaw,
            accum: self.attack.ctx.accum,
            ramp: self.attack.ctx.ramp,
            style: self.action.style,
            ..self.action
        }
    }

    /// Take the camera back from a battle-stage module that owned the camera
    /// globals (the Cort arrival, PROT 0968), at the pose it left them in.
    ///
    /// The module hands the fight back to flow state `0x0B`, and the round it
    /// opens re-arms case `9` - the far framing - over case 9's own `a3 = 0xE`
    /// (7 camera steps), tweening from wherever the module left the
    /// registers. Yaw passes straight through to the idle orbit, as in every
    /// case-9 re-arm.
    ///
    /// REF: FUN_801D5854 (case 9), FUN_801D829C
    pub fn hand_back_from(&mut self, pose: BattleCamPose) {
        let mut from = pose;
        self.entry_sweep = None;
        self.glides.clear();
        self.glides.push_back(Glide::linear(
            &mut from,
            self.menu_pose(),
            menu_raw_z(self.formation),
            self.steps_of(SWING_RETURN_STEPS),
            false,
        ));
        self.pose = from;
        self.phase = BattleCamPhase::Menu;
        self.menu_glide_from = Some((from, MENU_GLIDE_FRAMES));
    }

    /// Case `9` as a party Run's action seed calls it (`jal 0x801D5854`,
    /// `a1 = 9`, `0x801E2DA0..0x801E2DD8`): one tween from the live pose over
    /// `a3 = 0xE` frames. Neither `0x64` nor `0x65` calls a framing case, so
    /// the walker `FUN_8002149C` carries this table's increments, `ceil(gap /
    /// 0xE)` a vsync times the pass's step, to the endpoint. Yaw is passed
    /// straight through and stays the band's orbit.
    ///
    /// REF: FUN_801D5854 (case 9), FUN_801D829C, FUN_8002149C
    fn arm_run_framing(&mut self) {
        let mut from = self.pose;
        let mut g = Glide::linear(
            &mut from,
            self.menu_pose(),
            menu_raw_z(self.formation),
            MENU_GLIDE_FRAMES,
            false,
        );
        g.steps_left = None;
        g.per_vsync = true;
        self.pose = from;
        self.glides.clear();
        self.glides.push_back(g);
        self.menu_glide_from = Some((from, MENU_GLIDE_FRAMES));
        self.framing_held = false;
        self.phase = BattleCamPhase::Menu;
    }

    /// Observe the live battle phase; a change arms the measured glide.
    /// [`Self::set_phase`] with the action SM's state: between two actors of
    /// a round the action framing stands ([`FRAMING_HOLD_STATES`]), so the far
    /// framing a setup state resolves to does not take it over. Case `9` is
    /// the prompt's: a round's first actor already stands on it, and is left
    /// as it was.
    pub fn set_phase_on_state(&mut self, phase: BattleCamPhase, action_state: u8) {
        // The return's exit pass arms nothing
        // ([`Self::observe_return_exit_pass`]): the post-strike framing
        // stands for it, whatever the target's state now reads.
        if self.return_exit_pass {
            return;
        }
        if phase == BattleCamPhase::Menu && action_state == ACTION_SEED_STATE {
            // Once: a host can hand the seed's pass over on several ticks.
            if self.steps_in_state == 0 {
                self.arm_run_framing();
            }
            return;
        }
        let held = phase == BattleCamPhase::Menu
            && FRAMING_HOLD_STATES.contains(&action_state)
            && matches!(
                self.phase,
                BattleCamPhase::Action | BattleCamPhase::Recover | BattleCamPhase::ActionEnd
            );
        if held {
            self.framing_held = true;
            self.held_state = action_state;
            return;
        }
        if std::mem::take(&mut self.framing_held) && phase == BattleCamPhase::Action {
            // The next actor's seed: a new case-6 arm from the pose that stood.
            self.phase = BattleCamPhase::Menu;
        }
        self.set_phase(phase);
    }

    /// Stand on `inputs`' framing, landed and held, with the yaw left where it
    /// is: the phase's own law over the inputs' actor, target and depth. The
    /// capture harness's handle for a framing armed by an actor its replay did
    /// not run last. Nothing in play calls it.
    pub fn seat_held_framing(&mut self, inputs: &BattleCamInputs) {
        if let Some(actor) = inputs.acting {
            self.actor = actor;
        }
        self.acting_body = inputs.acting_body;
        self.target = inputs.target;
        self.set_action_framing(inputs.action);
        let pose = match inputs.phase {
            BattleCamPhase::Action => self.action_pose(),
            BattleCamPhase::ActionEnd => self.action_end_pose().0,
            _ => return,
        };
        self.pose = BattleCamPose {
            yaw: self.pose.yaw,
            ..pose
        };
        self.glides.clear();
        self.phase = inputs.phase;
        self.framing_held = true;
    }

    /// Whether the last framing stands through a setup state
    /// ([`Self::set_phase_on_state`]).
    pub fn holds_framing(&self) -> bool {
        self.framing_held
    }

    pub fn set_phase(&mut self, phase: BattleCamPhase) {
        if phase == self.phase {
            return;
        }
        // `Glide::linear` may unwrap the CURRENT yaw a full turn (retail's
        // wrap-adjust moves whichever side is behind), so the live pose has to
        // see the adjustment.
        let mut from = self.pose;
        self.glides.clear();
        match phase {
            BattleCamPhase::Action => {
                // No coin is drawn here: the track coin `ctx[+0x26D]` is the
                // clip commit's (`FUN_8004E13C`, `0x8004E2DC`), on the world
                // stream, and reaches the camera as
                // `BattleCamInputs::track_coin`. The ramps and the
                // accumulator restart only on the acting actor's clip commit
                // (`observe_active_commits` / `observe_active_installs`),
                // which retail's seed does not make.
                // Retail re-arms case 6 on the state change and tweens over
                // its own `a3 = 0xC` (6 camera steps), yaw included.
                self.glides.push_back(Glide::linear(
                    &mut from,
                    self.action_pose(),
                    self.live_action_framing().raw_z(),
                    self.steps_of(self.action.tween_frames() / 2),
                    true,
                ));
            }
            BattleCamPhase::Recover => {
                // Case 7 hands `FUN_801D829C` `a3 = 0xC` (`0x801D67C8`), the
                // same 6 camera steps case 6 uses.
                let target = self.recover_pose();
                let raw_z = self.recover_raw_z();
                self.glides.push_back(Glide::linear(
                    &mut from,
                    target,
                    raw_z,
                    self.steps_of(POST_ACTION_STEPS),
                    true,
                ));
            }
            BattleCamPhase::ActionEnd => {
                // Case 8's own `a3 = 0xC` (`0x801D6EEC`).
                let (target, raw_z) = self.action_end_pose();
                self.glides.push_back(Glide::linear(
                    &mut from,
                    target,
                    raw_z,
                    self.steps_of(POST_ACTION_STEPS),
                    true,
                ));
            }
            BattleCamPhase::TargetEnemy | BattleCamPhase::TargetAlly => {
                // Cases 1 and 3 both hand `FUN_801D829C` `a3 = 0xC`
                // (`0x801D5AF8`, `0x801D5C48`): 6 camera steps, yaw included.
                if let Some((target, raw_z)) = self.cursor_pose() {
                    self.glides.push_back(Glide::linear(
                        &mut from,
                        target,
                        raw_z,
                        self.steps_of(CURSOR_STEPS),
                        true,
                    ));
                }
            }
            BattleCamPhase::Menu
                if matches!(
                    self.phase,
                    BattleCamPhase::Action
                        | BattleCamPhase::Recover
                        | BattleCamPhase::ActionEnd
                        | BattleCamPhase::TargetEnemy
                        | BattleCamPhase::TargetAlly
                ) =>
            {
                // The next round's prompt: case 9 re-arms the far framing over its own
                // `a3 = 0xE` (7 steps) and passes yaw straight through, so
                // the idle orbit owns it again immediately.
                self.glides.push_back(Glide::linear(
                    &mut from,
                    self.menu_pose(),
                    menu_raw_z(self.formation),
                    self.steps_of(SWING_RETURN_STEPS),
                    false,
                ));
                self.menu_glide_from = Some((from, MENU_GLIDE_FRAMES));
            }
            BattleCamPhase::Menu => {
                if self.phase == BattleCamPhase::Dialogue {
                    // Dialogue dismiss: rate-clamped pitch/TR glide while
                    // the idle orbit resumes immediately (yaw not glided).
                    self.glides.push_back(Glide {
                        target: self.menu_pose(),
                        rate: [
                            DIALOGUE_EXIT_PITCH_RATE,
                            0.0,
                            f32::INFINITY,
                            f32::INFINITY,
                            DIALOGUE_EXIT_Z_RATE,
                            f32::INFINITY,
                            f32::INFINITY,
                            f32::INFINITY,
                        ],
                        yaw_glides: false,
                        steps_left: None,
                        per_vsync: false,
                        angle_left: [0.0; 2],
                        angle_dir: [1.0; 2],
                        lane_dir: [1.0; 6],
                        chase_step: 0.0,
                    });
                } else {
                    // Submenu exit: swing up over the shoulder, then ease
                    // back down to the menu framing (orbit resumes for the
                    // return segment - retail re-enters at yaw 0). The swing
                    // stays on the acting actor (retail case 1); only the
                    // return pulls the focus out to the formation centre.
                    let swing = Glide::linear(
                        &mut from,
                        BattleCamPose {
                            focus: self.actor.world,
                            ..SWING_POSE
                        },
                        SWING_TR_Z_RAW,
                        SUBMENU_SWING_STEPS,
                        true,
                    );
                    let mut swing_end = swing.target;
                    let back = Glide::linear(
                        &mut swing_end,
                        self.menu_pose(),
                        menu_raw_z(self.formation),
                        self.steps_of(SWING_RETURN_STEPS),
                        false,
                    );
                    self.glides.push_back(swing);
                    self.glides.push_back(back);
                }
            }
            BattleCamPhase::Submenu => {
                self.glides.push_back(Glide::linear(
                    &mut from,
                    self.actor.submenu_pose(),
                    SUBMENU_TR_Z_RAW,
                    self.steps_of(SUBMENU_ENTER_STEPS),
                    true,
                ));
            }
            BattleCamPhase::Dialogue => {
                // Retail never re-enters the dialogue close-up mid-battle;
                // snap defensively.
                self.pose = dialogue_pose(self.formation);
                from = self.pose;
            }
        }
        self.pose = from;
        self.phase = phase;
    }

    /// Advance to the world's retail-frame counter, stepping the camera once
    /// per 2 display frames (the measured cadence: every trace entry is an
    /// even frame apart).
    pub fn advance_to(&mut self, frames_now: u64) {
        let elapsed = frames_now.saturating_sub(self.last_frames);
        self.last_frames = frames_now;
        let step = u64::from(self.frame_step.max(1));
        if self.pass_granular {
            // A vsync the frame runs past its step opens no pass.
            if std::mem::take(&mut self.overrun_tick) {
                self.land_yaw_seed();
                return;
            }
            // Retail's cadence: the counters move on the pass, a frame's
            // worth at once, and hold between passes.
            self.frame_accum += elapsed;
            while self.frame_accum >= step {
                self.frame_accum -= step;
                self.advance_pass_counters(step);
                self.step_once();
            }
            // No pass fell on this tick: the pass that stored the rung has
            // drifted already.
            self.land_yaw_seed();
            return;
        }
        self.advance_pass_counters(elapsed);
        self.frame_accum += elapsed;
        while self.frame_accum >= step {
            self.frame_accum -= step;
            self.step_once();
        }
    }

    /// Store the rung [`Self::observe_action_state`] saw the newest pass
    /// store, over the drift that pass's prologue added.
    fn land_yaw_seed(&mut self) {
        if let Some(seed) = self.pending_yaw_seed.take() {
            self.action_yaw = seed;
            self.action_yaw_drift = 0;
        }
    }

    /// The counters the action SM's pass advances by the frame step, here
    /// over `vsyncs` display frames.
    fn advance_pass_counters(&mut self, vsyncs: u64) {
        // The action SM advances `ctx[+0x6DA]` once a pass, outside its
        // state switch, so the counter runs whether or not an action is
        // executing: by `DAT_1F800393 * 4 / 3`, or `1` when that is zero
        // (`0x801E29E4..0x801E2A24`, a `mult` by `0x55555556`). On retail's
        // cadence the port adds the pass's own increment, which at step `3`
        // is `4`, not `3`. Per vsync it spreads the pass's increment over its vsyncs, carrying the
        // remainder, so the counter keeps retail's rate on either cadence:
        // a vsync apiece at step `2`, four in three at step `3`.
        // Once the battle-end signal is up the action SM no longer runs; the
        // results sequencer `FUN_8004E568` steps the same counter on every
        // pass instead, by `DAT_1F800393 >> 1` or `1` when that is zero, and
        // with no camera-option test (`0x8004E728..0x8004E758`). Cases 7 and
        // 8 frame from it (`0x801D64C8`, `0x801D65E0`, `0x801D67D4`), so the
        // load window's end-of-action shot of the posing seat drifts at that
        // rate, half the action SM's at step `2`.
        let results = self.results_sequencer;
        // Under the battle-end signal with the sequencer on an early exit,
        // nothing steps the counter (`results_yaw_held`).
        if !self.results_yaw_held && (results || self.option != CAMERA_OPTION_FAR) {
            let inc_at = |step: u8| {
                if results {
                    results_yaw_pass_increment(step)
                } else {
                    action_yaw_pass_increment(step)
                }
            };
            let d = if self.pass_granular {
                i32::from(inc_at(vsyncs as u8))
            } else {
                let step = u32::from(self.frame_step.max(1));
                let inc = u32::from(inc_at(self.frame_step.max(1)));
                self.yaw_frac += vsyncs as u32 * inc;
                let d = self.yaw_frac / step;
                self.yaw_frac %= step;
                d as i32
            };
            self.action_yaw = self.action_yaw.wrapping_add(d) & 0xFFFF;
            self.action_yaw_drift += d;
        }
        self.land_yaw_seed();
        // `FUN_801D5854`'s prologue ramps `ctx[+0x26E]` / `ctx[+0x87C]` by
        // `8 * frame_step` on EVERY call (`lbu v0,0x7f(a2)` off `0x1F800314`,
        // the step byte `0x1F800393`, then `sll v0,v0,0x3` at
        // `0x801D5900..0x801D5914`), so they advance per display frame for
        // as long as any framing case is being re-armed - not per camera
        // step.
        let held = if std::mem::take(&mut self.prologue_skip_pending) {
            u32::from(self.frame_step.max(1))
        } else {
            self.prologue_skip_vsyncs
        };
        let skipped = held.min(vsyncs as u32);
        self.prologue_skip_vsyncs = held - skipped;
        self.attack.ctx.advance(vsyncs as u32 - skipped);
        self.clip_age = self.clip_age.wrapping_add(
            (vsyncs as u32).wrapping_mul(crate::battle_attack_camera::AttackCamCtx::RAMP_SCALE),
        );
    }

    /// Hold the yaw counter for this frame: the battle-end signal is up and
    /// the results sequencer leaves ahead of its step.
    pub fn set_results_yaw_held(&mut self, on: bool) {
        self.results_yaw_held = on;
    }

    /// The results sequencer runs in the action SM's place this frame
    /// ([`BattleCamInputs::results_sequencer`]).
    pub fn set_results_sequencer(&mut self, on: bool) {
        self.results_sequencer = on;
    }

    /// Whether the results sequencer, not the action SM, steps the yaw
    /// counter on the next pass ([`Self::set_results_sequencer`]).
    pub fn results_sequencer(&self) -> bool {
        self.results_sequencer
    }

    /// Advance the per-pass counters on the camera step that runs the
    /// action SM's pass, a whole frame step at once, instead of a vsync at a
    /// time. Retail's framing prologue adds `8 * DAT_1F800393` once a pass
    /// (`0x801D5900..0x801D5914`), so on retail's cadence a frame between
    /// two passes holds the accumulator the last pass left: the commit pass
    /// of a clip reads `8 * step` beside a cursor advanced one pass, never
    /// a value between.
    pub fn set_pass_granular(&mut self, on: bool) {
        self.pass_granular = on;
    }

    /// Put the camera's next step on the tick `ticks_into_frame` display
    /// frames into the current battle frame says opens the next frame: a
    /// step then fires on every tick that opens a battle frame, the tick the
    /// action SM's pass runs on. Retail's walker and the framing arms run in
    /// the same frame as the pass, so a camera stepping half a frame out of
    /// phase framed every pass's arm one step late. A frame can run past its
    /// step (an overrun, the frame clock's span): the walker still steps
    /// once, on the frame's first tick, so the walker scales by the step, not
    /// the span. At step `1` the accumulator has no value that holds a tick,
    /// so an overrun's later ticks are marked instead.
    pub fn sync_step_phase(&mut self, ticks_into_frame: u64) {
        let step = u64::from(self.frame_step.max(1));
        self.frame_accum = (ticks_into_frame.min(step - 1) + step - 1) % step;
        // At step `1` the remainder cannot tell an overrun's tick from the
        // one that opens the frame. Genocidal Cannon's step-`1` pass of `532`
        // hblanks spans three vsyncs and steps retail's `ctx[+0x6DA]` once.
        self.overrun_tick = ticks_into_frame >= step;
    }

    /// Run the camera on a frame step of `vsyncs` from here on: a step every
    /// `vsyncs` display frames, each walker increment scaled by it, as
    /// retail's walker scales by `DAT_1F800393`. Retail measures that step
    /// per frame from the frame's own cost (`FUN_80016B6C`), so the engine's
    /// play runs the default; a replay that knows the step retail ran at
    /// (the retail-compare drive, off a capture's frame-time ring) sets it.
    pub fn set_frame_step(&mut self, vsyncs: u8) {
        self.frame_step = vsyncs.max(1);
    }

    /// A glide authored as `steps_at_two` camera steps at the default step
    /// (`2 * steps_at_two` display frames), in steps of the current
    /// [`Self::frame_step`]: the same frames over fewer, larger steps.
    pub(super) fn steps_of(&self, steps_at_two: u32) -> u32 {
        self.frames_to_steps(steps_at_two * 2)
    }

    /// `frames` display frames in camera steps of [`Self::frame_step`]
    /// vsyncs (at least one).
    pub(super) fn frames_to_steps(&self, frames: u32) -> u32 {
        (frames / u32::from(self.frame_step.max(1))).max(1)
    }

    /// The camera's frame step in vsyncs ([`Self::set_frame_step`]).
    pub fn frame_step(&self) -> u8 {
        self.frame_step
    }

    /// One step of the walker toward the per-art pose.
    ///
    /// Retail rebuilds its whole nine-component step table every display
    /// frame (`FUN_801D71B8` calls `FUN_801D829C` on each pass) and the walker
    /// then applies one step of it, so the effective law is "move toward the
    /// live target at `ceil(|delta| / duration)` per frame" - a chase with the
    /// arm's own time constant, not a fixed glide toward a frozen target. That
    /// is what this does, on the same builder ([`Glide::chase`]: the arm's
    /// per-frame increment times the camera step's two frames - a 3-frame arm
    /// covers two thirds of the gap a step rather than all of it).
    pub(super) fn step_toward_attack_pose(
        &mut self,
        f: crate::battle_attack_camera::AttackCamFraming,
    ) {
        let target = BattleCamPose {
            pitch: f32::from(f.pose.rot[0]),
            yaw: f32::from(f.pose.rot[1]),
            tr: [
                f32::from(f.pose.dist[0]),
                f32::from(f.pose.dist[1]),
                f32::from(f.pose.dist[2]),
            ],
            // The arms build the look-at as the NEGATED actor position; the
            // engine holds the focus un-negated (see `BattleCamPose::focus`).
            focus: [
                -f32::from(f.pose.look_at[0]),
                -f32::from(f.pose.look_at[1]),
                -f32::from(f.pose.look_at[2]),
            ],
            roll: 0.0,
        };
        let mut from = self.pose;
        let g = Glide::chase(
            &mut from,
            target,
            i32::from(f.pose.dist[2]),
            u32::from(f.duration_frames),
            f32::from(self.frame_step),
        );
        self.pose = from;
        self.step_components(&g);
        // The table stands behind the pass: one that frames nothing (the
        // strike loop's exit into `0x50`) walks it on, as case 6's. Dropped
        // here, the shot of `garmel_noa_frost_breath_open` stopped `16` short
        // of its depth and the whole return pulled back from there.
        self.glides.clear();
        self.glides.push_back(g);
    }

    /// Re-arm case 6's tween on the **live** acting actor.
    ///
    /// The action SM reaches `FUN_801D5854(actor, 6)` from every one of its
    /// action states on every pass - `0x0C`, `0x14`, `0x1F`, `0x20`, `0x32`,
    /// `0x37`, `0x3C`..`0x40`, `0x46`, `0x47` all call it before they do
    /// anything else - so case 6 rebuilds its three tween-target vectors out
    /// of the live actor record each display frame and hands them to
    /// `FUN_801D829C`, which re-emits the step table. The framing therefore
    /// *chases* the actor rather than gliding to a target frozen at the state
    /// change, which matters because the attack states move the actor:
    /// `0x14` stages the approach walk and `0x19` runs it, so a party member
    /// crosses most of the gap to its target before the swing. A focus pinned
    /// to the seat it left frames an empty patch of ground - at the traced
    /// close-up depth (`prescale(0x500)` = 2048 against 4x-scaled stage
    /// coordinates) the whole formation ends up outside the frustum, several
    /// combatants behind the eye.
    ///
    /// Because the step table is rebuilt every pass, the motion is not a
    /// linear glide that lands after [`ACTION_STEPS`]: each pass covers
    /// `frame_step * ceil(rem / 0xC)` of what remains, an ease-out that
    /// keeps closing in on the target well past the twelfth frame
    /// ([`Glide::chase`]). Two captures pin the law in retail's own step
    /// table at `ctx[+0x118C]`: `nivora_duel_mid_blazing_slash` reads yaw /
    /// TR z increments `59` / `55` with `589` / `547` still to go, and
    /// `battle_noa_miracle_art_combo` `66` / `86` with `587` / `772` - each
    /// exactly `ceil((rem + frame_step * step) / 0xC)`, the table one pass
    /// old with one walk applied.
    ///
    /// REF: FUN_801D5854 (case 6), FUN_801D829C (the step-table builder)
    pub(super) fn retarget_action_glide(&mut self) {
        let live = self.action_pose();
        let raw_z = self.live_action_framing().raw_z();
        let mut from = self.pose;
        let g = Glide::chase(
            &mut from,
            live,
            raw_z,
            self.action.tween_frames(),
            f32::from(self.frame_step),
        );
        self.pose = from;
        self.glides.clear();
        self.glides.push_back(g);
    }

    /// Re-derive the **far** framing against the live formation.
    ///
    /// Case 9 is not armed once and left: `FUN_801D0748`'s own battle tick
    /// calls `FUN_801D5854(0, 9)` at `0x801D0E98`, and the menu driver
    /// `FUN_801D388C` re-arms it at `0x801D4908` / `0x801D5688`, so retail
    /// rebuilds `max(span * 3, 0x800)` and the bbox centre out of the live
    /// actor table every pass - exactly like case 6.
    ///
    /// This matters because the formation *moves*: an attacker walks most of
    /// the way to its target during the approach, collapsing the span to the
    /// `0x800` floor. A depth frozen at the moment the far framing was armed
    /// then survives the actor walking back to its seat, leaving the eye at
    /// the minimum depth against a full-width formation - one combatant
    /// filling the frame and the other **behind the eye**. That is what the
    /// port shipped: entering the resting framing mid-approach pinned the
    /// depth at `prescale(0x800)` for the rest of the fight.
    ///
    /// The dialogue-dismiss segment is skipped: it is the one rate-clamped
    /// glide (`steps_left == None`), whose per-component rates are the traced
    /// dismiss law rather than an arrive-together tween.
    ///
    /// REF: FUN_801D5854 (case 9)
    pub(super) fn retarget_menu_glide(&mut self) {
        // Skipped for the two segments that are not "walk to the far framing":
        // the rate-clamped dialogue dismiss (`steps_left == None`) and the
        // submenu-exit swing, which is a scripted two-segment chain through
        // case 1's over-the-shoulder pose before it reaches this framing.
        if self.glides.len() > 1 {
            return;
        }
        if self
            .glides
            .front()
            .is_some_and(|g| g.steps_left.is_none() || g.yaw_glides)
        {
            return;
        }
        let live = self.menu_pose();
        // Settled on the live formation with nothing armed: the idle orbit
        // owns the frame, so leave it alone rather than re-arming every step.
        if self.glides.is_empty() && self.pose.tr == live.tr && self.pose.focus == live.focus {
            return;
        }
        let steps = self
            .glides
            .front()
            .and_then(|g| g.steps_left)
            .unwrap_or(self.steps_of(SWING_RETURN_STEPS));
        let mut from = self.pose;
        // `yaw = false`: case 9 passes `_DAT_8007B792` straight through, so
        // the idle orbit keeps owning the azimuth across the re-derive.
        let g = Glide::linear(&mut from, live, menu_raw_z(self.formation), steps, false);
        self.pose = from;
        self.glides.clear();
        self.glides.push_back(g);
    }

    /// [`Self::retarget_action_glide`]'s sibling for cases `7` and `8`: rebuild
    /// the step table against the live pose every pass on the cases' own
    /// `a3 = 0xC`, the same ease-out chase ([`Glide::chase`]).
    ///
    /// `raw_z` is the framing's own depth in world units: case 8's death and
    /// stand-off arms move it off `ctx[+0x6D0]`, and the chase has to
    /// converge on the depth the pose took, not on the unmoved one.
    pub(super) fn retarget_post_action_glide(&mut self, live: BattleCamPose, raw_z: i32) {
        let mut from = self.pose;
        let g = Glide::chase(
            &mut from,
            live,
            raw_z,
            POST_ACTION_STEPS * 2,
            f32::from(self.frame_step),
        );
        self.pose = from;
        self.glides.clear();
        self.glides.push_back(g);
    }

    /// One rate-limited step of every driven component (all but yaw, which
    /// only moves when the segment owns it - otherwise the idle orbit does).
    pub(super) fn step_components(&mut self, g: &Glide) {
        self.pose.pitch = step_toward(self.pose.pitch, g.target.pitch, g.rate[0]);
        for k in 0..3 {
            self.pose.tr[k] = step_toward(self.pose.tr[k], g.target.tr[k], g.rate[2 + k]);
            self.pose.focus[k] = step_toward(self.pose.focus[k], g.target.focus[k], g.rate[5 + k]);
        }
        if g.yaw_glides {
            self.pose.yaw = step_toward(self.pose.yaw, g.target.yaw, g.rate[1]);
        }
    }

    pub(super) fn step_once(&mut self) {
        self.steps_in_state = self.steps_in_state.saturating_add(1);
        // Re-roll the jitter first, on retail's own kernel. `amplitude == 0`
        // is the resting state and backs the previous offset straight out, so
        // an un-shaken camera returns to its framing pose on the next step
        // rather than holding the last kick.
        legaia_engine_camera::battle_camera::apply_shake(
            &mut self.shake.accum,
            &mut self.shake.offset,
            self.shake.amplitude,
            &mut self.rand_state,
        );
        // The frame driver's entry sweep runs before the battle tick does.
        if self.step_entry_sweep() {
            return;
        }
        // A granted flee's shot owns the camera to the battle's end: the run
        // band and the escape teardown frame nothing of their own.
        if self.escape_shot {
            self.glides.clear();
            // Every pass of a granted flee pulls the eye-Z word `0x800840C0`
            // in by `32 * step` (`*0x800840C0 -= DAT_1F800393 << 5`): the
            // roll's own pass (`0x64`'s success arm, `0x801E58D8..0x801E58F0`),
            // each wait pass (`0x65`, `0x801E59A4..0x801E59BC`), the teardown
            // (`0x66`, `0x801E5A40..0x801E5A74`) - which stores `0x67` and
            // the battle-end signal, so the results sequencer's escape arm
            // pulls once more on the same pass - and every sequencer pass
            // after it (`0x8004E6E8..0x8004E708`) until the battle leaves.
            // The action SM and the sequencer run in the frame driver's pass,
            // ahead of the camera walker `FUN_8002149C`, so the shot's walk
            // steps the pulled word: a lane in flight lands on its endpoint
            // over the pull (a granted flee off `battle_menu_rugi_barra_retail`: TR.z holds `0`
            // until the yaw lands, then falls `64` a pass at step `2`).
            // REF: FUN_8004E568, FUN_801E295C
            use crate::battle_action::{escape_exit_eye_z_pull, run_band_eye_z_pull};
            let state = self.last_action_state;
            let step = self.frame_step;
            // The SM leaves `0x66` on its one pass; the passes after are
            // the sequencer's alone.
            let sm = if state != RUN_ESCAPE_STATE || self.steps_in_state <= 1 {
                run_band_eye_z_pull(state, true, step)
            } else {
                0
            };
            let seq = if matches!(state, RUN_ESCAPE_STATE | RUN_EXIT_STATE) {
                escape_exit_eye_z_pull(step)
            } else {
                0
            };
            self.pose.tr[2] -= (sm + seq) as f32;
            self.step_module_shot();
            return;
        }
        // A pass that arms nothing turns nothing either: the walker steps the
        // tween the pass before it armed (the return's exit `0x801E5590` ->
        // `0x801E5F64`, a monster Run's seed).
        if self.return_exit_pass {
            self.step_front_glide();
            return;
        }
        // Yaw: the idle orbit owns it in the Menu phase unless the active
        // glide segment glides it (submenu enter / the exit swing).
        let yaw_gliding = self.glides.front().is_some_and(|g| g.yaw_glides);
        if !yaw_gliding && self.framing_held {
            // A setup state behind an earlier turn of the round (the framing
            // an action left is what is held): `0x00` / `0x0B` orbit by the
            // prologue's store unless the Battle Camera option is Far, and
            // the wait arm `0x0A` adds the yaw counter's drift instead, its
            // turns-begun counter `0x801F69D0` reading non-zero. The pass
            // that leaves the wait turns nothing.
            let turn = if self.held_state == WAIT_ARM_STATE && self.wait_exit_pass {
                0
            } else {
                setup_state_yaw_step(
                    self.held_state,
                    self.option == CAMERA_OPTION_FAR,
                    true,
                    self.frame_step,
                )
            };
            self.pose.yaw = (self.pose.yaw + f32::from(turn)).rem_euclid(4096.0);
        } else if !yaw_gliding && self.phase == BattleCamPhase::Menu {
            // The flow SM's own store (`0x801D07AC..0x801D07CC`), with no
            // option test: `yaw -= step * 2` a pass ([`ORBIT_STEP`] at the
            // default step).
            let orbit = ORBIT_STEP / 2.0 * f32::from(self.frame_step);
            self.pose.yaw = (self.pose.yaw - orbit).rem_euclid(4096.0);
        }
        // A setup state arms nothing: the last tween walks on to its endpoint.
        if self.framing_held {
            self.step_front_glide();
            return;
        }
        // The pass that ended the summon band walked its standing tween
        // ([`Self::release_module_shot`]); the next state frames on the next.
        if std::mem::take(&mut self.end_frame_owns_pass) {
            return;
        }
        // `0x38` calls no framing case (`0x801E4EB8..0x801E4EF8`): the walker
        // steps the tween `0x37` armed.
        // Nor does a monster's flight hold.
        if self.phase == BattleCamPhase::Action
            && matches!(
                self.last_action_state,
                SUMMON_DONE_STATE | FLIGHT_HOLD_STATE
            )
        {
            self.step_front_glide();
            return;
        }
        // The end of a monster's flight arms case 9 again on every pass, a
        // chase over its `0xE` frames.
        if self.phase == BattleCamPhase::Menu && self.last_action_state == FLIGHT_END_STATE {
            let mut from = self.pose;
            let mut g = Glide::chase(
                &mut from,
                self.menu_pose(),
                menu_raw_z(self.formation),
                MENU_GLIDE_FRAMES,
                f32::from(self.frame_step),
            );
            g.yaw_glides = false;
            self.pose = from;
            self.glides.clear();
            self.glides.push_back(g);
            self.step_front_glide();
            return;
        }
        // The per-art attack camera runs AFTER `FUN_801D5854` has armed its
        // own tween (`0x801D7180`), builds a pose of its own and calls the
        // same tween builder again - so whenever an arm fires it is the
        // per-art target the walker steps toward this frame, not case 6's.
        // An art with no arm returns `None` and case 6's glide stands.
        if self.phase == BattleCamPhase::Action {
            // The summon band's `0x33` / `0x34` call `FUN_801DC0A0(caster,
            // 0x12)` every pass, which arms its own close-up; neither state
            // calls `FUN_801D5854`, so case 6 does not run.
            if SUMMON_CAST_STATES.contains(&self.last_action_state) {
                let c = self.attack.ctx;
                let (target, raw_z) =
                    summon_cast_framing(self.actor, self.acting_body, c.accum, c.ramp);
                let mut from = self.pose;
                let g = Glide::chase(
                    &mut from,
                    target,
                    raw_z,
                    SUMMON_CAST_TWEEN_FRAMES,
                    f32::from(self.frame_step),
                );
                self.pose = from;
                self.glides.clear();
                self.step_components(&g);
                return;
            }
            // `0x35` / `0x36` frame nothing of their own: the camera is the
            // summon module's ([`Self::step_module_shot`]). A module whose
            // camera arms are not ported arms no shot, and keeps case 6.
            if SUMMON_MODULE_STATES.contains(&self.last_action_state) && self.module_shot_armed() {
                self.glides.clear();
                self.step_module_shot();
                return;
            }
            // The magic band's `0x2A..=0x2E` call no `FUN_801D5854` case: the
            // cast-effect driver's shot is the camera, re-armed on every pass
            // that calls it, and a pass that does not leaves the last tween
            // to land.
            //
            // Re-armed, the builder's `ceil(gap / frames)` a vsync times the
            // pass's step is the law ([`Glide::chase`]), not a glide over
            // `frames / step` passes: a six-frame shot on a step-`4` pass
            // halves to one step, a snap, where retail covers two thirds of
            // the gap. Caruban's Fire Breath on a full party hands case `0xA`
            // to the group shot `0xB` on step `4`, and retail's step table
            // reads yaw `26` / TR z `825` a vsync over gaps of `156` / `4950`,
            // the camera walking in over four passes.
            if SPELL_CAM_STATES.contains(&self.last_action_state) {
                if let Some(mut si) = self.spell_cam.take() {
                    si.accum = self.attack.ctx.accum;
                    si.live_yaw = self.pose.yaw;
                    si.frame_step = self.frame_step;
                    if let Some(shot) = spell_cam_case(&si).shot {
                        if self.spell_shot.is_none_or(|(case, _)| case != si.case) {
                            self.spell_shot = Some((si.case, self.last_frames));
                        }
                        let mut from = self.pose;
                        let g = Glide::chase(
                            &mut from,
                            shot.pose,
                            shot.raw_z,
                            shot.frames,
                            f32::from(self.frame_step),
                        );
                        self.pose = from;
                        self.glides.clear();
                        self.glides.push_back(g);
                    }
                }
                self.step_front_glide();
                return;
            }
            // `0x70` re-arms no framing: hold, or walk the module's shot.
            if self.last_action_state == CAPTURE_MODULE_STATE {
                self.glides.clear();
                self.step_module_shot();
                return;
            }
        }
        // `FUN_801D71B8` hangs off `FUN_801D5854`'s **shared** tail, so it
        // runs after cases 7 and 8 exactly as after case 6: the strike loop
        // `0x1E`, which arms case 7, is where most art swings are filmed.
        // Its own first test is the target's live HP (`0x801D7200`), so a
        // case-8 death re-frame is never overridden.
        if self.option != CAMERA_OPTION_FAR
            && matches!(
                self.phase,
                BattleCamPhase::Action | BattleCamPhase::Recover | BattleCamPhase::ActionEnd
            )
            && let Some(f) = self.attack_framing()
        {
            self.glides.clear();
            self.step_toward_attack_pose(f);
            return;
        }
        if self.phase == BattleCamPhase::Action {
            self.retarget_action_glide();
        }
        // Cases 7 and 8 are re-armed by their own action-SM states on every
        // pass exactly like case 6, and both frame on positions that move
        // (case 7 on the *midpoint*, which walks as the pair separates), so
        // they chase the live pair rather than gliding to a target frozen at
        // the state change.
        match self.phase {
            BattleCamPhase::Recover => {
                let target = self.recover_pose();
                let raw_z = self.recover_raw_z();
                self.retarget_post_action_glide(target, raw_z);
            }
            BattleCamPhase::ActionEnd => {
                let (target, raw_z) = self.action_end_pose();
                self.retarget_post_action_glide(target, raw_z);
            }
            BattleCamPhase::Menu => self.retarget_menu_glide(),
            _ => {}
        }
        self.step_front_glide();
    }

    /// Step the front glide segment once, popping it when it lands.
    pub(super) fn step_front_glide(&mut self) {
        let Some(mut g) = self.glides.front().copied() else {
            return;
        };
        // A chase glide's increment on this pass's step (`0x8002149C`): `0x86`
        // arms `0x37`'s tween on a step-`1` pass and walks it twice as far on
        // `0x38`'s step-`2` one.
        let step = f32::from(self.frame_step.max(1));
        if self.pass_granular && g.chase_step > 0.0 && g.chase_step != step {
            for r in &mut g.rate {
                *r *= step / g.chase_step;
            }
        }
        if g.per_vsync {
            for r in &mut g.rate {
                *r *= step;
            }
        }
        let done = match g.steps_left {
            // Arrive-together glide: the final step lands ON the target
            // (no float residue from the per-step rate division).
            Some(1) => {
                self.pose.pitch = g.target.pitch;
                self.pose.tr = g.target.tr;
                self.pose.focus = g.target.focus;
                if g.yaw_glides {
                    self.pose.yaw = g.target.yaw;
                }
                true
            }
            Some(n) => {
                if let Some(front) = self.glides.front_mut() {
                    front.steps_left = Some(n - 1);
                }
                self.step_components(&g);
                false
            }
            // Rate-clamped glide: each component clamps independently.
            None => {
                self.step_components(&g);
                self.pose.pitch == g.target.pitch
                    && self.pose.tr == g.target.tr
                    && self.pose.focus == g.target.focus
                    && (!g.yaw_glides || self.pose.yaw == g.target.yaw)
            }
        };
        if done {
            self.glides.pop_front();
            if g.yaw_glides {
                // Re-enter the wrapped orbit domain (the exit swing lands
                // on 4096 = 0, where the idle orbit resumes).
                self.pose.yaw = self.pose.yaw.rem_euclid(4096.0);
            }
        }
    }
}

/// The results sequencer's step of the yaw counter `ctx[+0x6DA]` for a pass
/// of `step` vsyncs: `step >> 1`, or `1` when that is zero
/// (`srl v1,v0,1` / `beqz` at `0x8004E734..0x8004E738`).
///
/// PORT: FUN_8004E568 (`0x8004E728..0x8004E758`)
pub fn results_yaw_pass_increment(step: u8) -> u16 {
    u16::from(step >> 1).max(1)
}

/// The action SM's per-pass `ctx[+0x6DA]` increment at frame step `step`:
/// `step * 4 / 3`, or `1` when that truncates to zero
/// (`0x801E29E4..0x801E2A24`).
pub fn action_yaw_pass_increment(step: u8) -> u16 {
    let d = u16::from(step) * 4 / 3;
    if d == 0 { 1 } else { d }
}

/// The framing a display-lag retake aligns its glide against: the retake
/// tick's own (`armed`), with each pitch, yaw and eye component that misses
/// retail's RAM endpoint (`end`) taken from the gate tick's framing (`gate`)
/// when that one agrees.
///
/// The retake draws two game frames before the RAM's instant, and the
/// camera's own drift between them - the yaw counter's
/// [`action_yaw_pass_increment`] a pass, a `0x6F` depth ramp - can put the
/// retake's endpoint a step off the RAM's on a framing the gate tick agrees
/// with. The focus keeps the retake's: it is a midpoint of the body pairs the
/// retake draws, not a clock.
pub fn retake_align_target(
    armed: BattleCamPose,
    gate: BattleCamPose,
    end: BattleCamPose,
) -> BattleCamPose {
    let ang = |a: f32, b: f32| ((a - b).rem_euclid(4096.0)).min((b - a).rem_euclid(4096.0));
    let mut t = armed;
    if ang(armed.pitch, end.pitch) > ALIGN_ANGLE_TOLERANCE
        && ang(gate.pitch, end.pitch) <= ALIGN_ANGLE_TOLERANCE
    {
        t.pitch = gate.pitch;
    }
    if ang(armed.yaw, end.yaw) > ALIGN_ANGLE_TOLERANCE
        && ang(gate.yaw, end.yaw) <= ALIGN_ANGLE_TOLERANCE
    {
        t.yaw = gate.yaw;
    }
    for k in 0..3 {
        if (armed.tr[k] - end.tr[k]).abs() > ALIGN_TR_TOLERANCE
            && (gate.tr[k] - end.tr[k]).abs() <= ALIGN_TR_TOLERANCE
        {
            t.tr[k] = gate.tr[k];
        }
    }
    t
}

#[cfg(test)]
mod retake_target_tests {
    use super::*;

    fn pose(yaw: f32, z: f32, fz: f32) -> BattleCamPose {
        BattleCamPose {
            pitch: 0.0,
            yaw,
            tr: [0.0, 1280.0, z],
            focus: [649.0, 0.0, fz],
            roll: 0.0,
        }
    }

    /// `zora_glare_petrify_pre`: the retake's case-6 framing stands a pass of
    /// yaw drift and a step of depth ramp short of the RAM's endpoint, which
    /// the gate tick's framing meets.
    #[test]
    fn a_retake_short_of_the_ram_endpoint_takes_the_gate_framing() {
        let t = retake_align_target(
            pose(2914.0, 4761.0, -47.0),
            pose(2919.0, 4608.0, -47.0),
            pose(2919.0, 4608.0, -47.0),
        );
        assert_eq!((t.yaw, t.tr[2]), (2919.0, 4608.0));
    }

    /// A retake that already agrees keeps its own framing, and the focus is
    /// always the retake's (`nivora_duel_mid_blazing_slash`,
    /// `battle_vahn_tri_somersault_super`).
    #[test]
    fn an_agreeing_retake_and_every_focus_stay_the_retakes() {
        let t = retake_align_target(
            pose(4051.0, 4915.0, -700.0),
            pose(4055.0, 4915.0, -630.0),
            pose(4051.0, 4915.0, -630.0),
        );
        assert_eq!((t.yaw, t.focus[2]), (4051.0, -700.0));
    }
}

#[cfg(test)]
mod pass_increment_tests {
    use super::action_yaw_pass_increment;

    /// `step * 4 / 3` through the `0x55555556` multiply, `1` when it
    /// truncates to zero.
    #[test]
    fn the_action_yaw_gains_four_thirds_of_the_step_a_pass() {
        assert_eq!(
            [0u8, 1, 2, 3, 4].map(action_yaw_pass_increment),
            [1, 1, 2, 4, 5]
        );
    }

    /// On the per-vsync cadence the counter keeps retail's rate: four units
    /// over a step-`3` pass's three vsyncs, two over a step-`2` pass's two.
    #[test]
    fn the_per_vsync_counter_runs_at_the_pass_rate() {
        use super::super::{BattleCamPhase, BattleCamera};
        for (step, per_pass) in [(3u8, 4i32), (2, 2)] {
            let mut cam = BattleCamera::new(BattleCamPhase::Menu, 0);
            cam.set_frame_step(step);
            let start = cam.action_yaw_base();
            for v in 1..=u64::from(step) * 6 {
                cam.advance_to(v);
            }
            assert_eq!(cam.action_yaw_base() - start, per_pass * 6, "step {step}");
        }
    }
}
