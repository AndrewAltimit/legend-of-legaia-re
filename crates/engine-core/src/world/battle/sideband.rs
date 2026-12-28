//! The battle **side-band** host: the engine's seat of the SCUS pass
//! `FUN_80056208`, run once per live battle frame by both play hosts through
//! [`World::live_battle_tick`].
//!
//! The kernel is [`legaia_engine_battle::battle_sideband`]; the two stage modules it drives
//! for the Cort fight are [`legaia_engine_battle::battle_stage_module`]. This file builds
//! their inputs from live world state and applies what they return:
//!
//! * **stage 1** (the sparring tutorial): the round start runs the kernel with
//!   the flow byte at `0x14` ([`World::battle_sideband_holds_round`]), whose
//!   `IntroCaption` queues the opening caption on the tutorial box queue; each
//!   frame after that decays its hold timer, and the drain opens the round.
//!   Phase 2 runs the prompt machine's `ctx[+0x6B4]` countdown every frame;
//!   its expiry after the fourth lesson raises phase 3, whose `ctx[+0x6CE]`
//!   count takes the fight back to the field through the frame driver's exit
//!   gate.
//! * **stage 2** (Cort's arrival, PROT 0968): the module owns the camera, the
//!   boss seat and the frame until its phase 6 hands the battle back and
//!   round one opens.
//! * **stage 3** (Cort's form transition, PROT 0969): raised by the Final
//!   Heal sweep's tail ([`World::run_boss_transition_arm`]), it owns the frame
//!   until it takes the battle back to the field.

use super::*;
use legaia_engine_mode::mode::SceneMode;

use legaia_engine_battle::battle_sideband::{self as sb, BattleSidebandEffect as Fx};
use legaia_engine_battle::battle_stage_module::{self as stage, StageCamera, StageEffect};

/// PROT 0968, the evolved Cort's arrival module (loader-B id `0x49`).
pub const ARRIVAL_MODULE_PROT: u32 = 968;
/// PROT entry of the form-transition module.
pub const TRANSITION_MODULE_PROT: u32 = 969;
/// Every record the arrival hands `FUN_80050ED4`, in address order: each
/// record's program is bounded by the next one's start.
const ARRIVAL_SPAWN_RECORDS: [u32; 7] = [
    stage::records::ARRIVAL_ENTRY[0],
    stage::records::ARRIVAL_ENTRY[1],
    stage::records::ARRIVAL_ENTRY[2],
    stage::records::ARRIVAL_DROP[0],
    stage::records::ARRIVAL_DROP[1],
    stage::records::ARRIVAL_DROP[2],
    stage::records::ARRIVAL_TRAIL,
];

/// The form transition's records, in address order.
const TRANSITION_SPAWN_RECORDS: [u32; 3] = [
    stage::records::TRANSITION_BURST,
    stage::records::TRANSITION_ENTRY[0],
    stage::records::TRANSITION_ENTRY[1],
];

fn is_arrival_spawn(record: u32) -> bool {
    ARRIVAL_SPAWN_RECORDS.contains(&record)
}

impl World {
    /// The side-band's inputs this frame. `ctx_mode` overrides the command
    /// flow byte (the round start passes `0x14`).
    fn battle_sideband_inputs(&self, ctx_mode: Option<u8>) -> sb::BattleSidebandInputs {
        let stage_id = self.battle.stage_id;
        sb::BattleSidebandInputs {
            submode: stage_id,
            // Retail runs the side-band once a battle pass and advances its
            // ramps by the frame step there; the engine runs it once a vsync
            // ([`super::BATTLE_PASS_STEP_PER_TICK`]).
            frame_step: super::BATTLE_PASS_STEP_PER_TICK,
            // The `0xB5` formation's flow sits at `0x0C` until the arrival
            // hands it back (flow state `0x0A`'s `0xB5` arm stores it
            // directly, `0x801D0DEC..0x801D0E0C`).
            ctx_mode: ctx_mode.unwrap_or(if stage_id == sb::STAGE_ARRIVAL {
                sb::RAMP_MODE
            } else {
                self.battle.flow.raw()
            }),
            // The engine's scene loader is synchronous: a live battle frame
            // is always past the loader's last step, stage overlay included.
            loader_state: sb::BATTLE_RUNNING,
            // `_DAT_8007B874 | _DAT_8007B938` (`0x80056384..0x80056398`): the
            // press, or a button held across the pump's 32-vsync window.
            pad_edge: self.input.pad() & !self.input.pad_prev() != 0
                || self.input.retail_pad().held_32 & 0xFFFF != 0,
            // The opening counter `gp[+0x330]` rests at `0xFF` on every frame
            // the engine drives a live battle.
            opening_negative: true,
            // `FUN_8003DE7C(1) == 0`: no data stream read in flight. A
            // sounding CD-XA clip does not hold the poll
            // ([`World::battle_stream_read_in_flight`]).
            cd_idle: !self.battle_stream_read_in_flight(),
        }
    }

    /// One side-band frame. Returns `true` when a stage module owns the
    /// battle frame - retail's flow is parked at `0x0C` under the arrival and
    /// the action SM at `0xFD` / `0xFC` under the form transition - so the
    /// caller runs nothing else this frame.
    ///
    /// REF: FUN_80056208 (called by the frame driver `FUN_80046A20` at
    /// `0x80046D60`, ahead of both battle state machines)
    pub(in crate::world) fn tick_battle_sideband(&mut self) -> bool {
        // The fight's first round start is the menu SM's `0x14` arm, behind
        // the glide stepper (`World::open_first_round_on_pass`), not the
        // side-band's.
        // Cort's arrival starts after the entry sweep. Its flow byte reaches
        // `0x0C` only in state `0x0A`'s `0xB5` arm, which the battle tick
        // runs once the frame driver's counter has parked at `0xFF`
        // (`0x80046EF8`), and PROT 0968 pages in only after that park; under
        // the sweep the stage-2 arm has neither the ramp mode nor the module
        // (`cort_evolved_card_battle_init`, flow `0x00` at counter `0x97`:
        // the sweep's own camera, the boss still hidden). The engine's
        // loader is synchronous, so without this hold the module would walk
        // the camera from the first battle frame.
        if self.battle.stage_id == sb::STAGE_ARRIVAL && self.battle.battle_entry_sweeping() {
            return true;
        }
        let inputs = self.battle_sideband_inputs(None);
        // The outro wait is the action SM's own countdown (`ctx[+0x6D8]`):
        // the cleanup that parked the SM at `0xFD` seeded it with `0x96`, and
        // the side-band alone counts it down from there.
        self.battle.sideband.outro_timer = self.battle_ctx.frame_timer;
        let fx = sb::battle_sideband_tick(&mut self.battle.sideband, &inputs);
        if self.battle.stage_id == sb::STAGE_FORM_TRANSITION {
            self.battle_ctx.frame_timer = self.battle.sideband.outro_timer;
        }
        self.apply_battle_sideband(&fx.effects);
        if self.mode == SceneMode::Battle && self.battle.stage_id == sb::STAGE_SPARRING {
            self.sparring_exit_gate();
        }
        // The wait ahead of the form transition runs the battle's passes on
        // under the parked action SM: the caption lands, the numeral goes.
        if self.battle.stage_id == sb::STAGE_FORM_TRANSITION
            && self.battle.sideband.phase == 0
            && self.mode == SceneMode::Battle
        {
            return false;
        }
        // The form transition's exit leaves the battle on this frame.
        self.mode != SceneMode::Battle
            || matches!(
                self.battle.stage_id,
                sb::STAGE_ARRIVAL | sb::STAGE_FORM_TRANSITION
            )
            || self.battle.sparring_closing()
    }

    /// The frame driver's battle exit gate for the sparring fight
    /// (`FUN_80046A20` `0x80046D9C..0x80046E0C`), run right after the
    /// side-band pass as retail runs it: once `ctx[+0x6CE]` - which the
    /// side-band's phase `3` counts up by the frame step - reaches `0x43`
    /// (`slti v0,v0,0x43` at `0x80046DAC`) and the teardown staging's
    /// still-loading byte `ctx[+0xB]` is clear (the engine's loads are
    /// synchronous), the battle leaves with mode word `2`. The survived bit
    /// the 967 exit arm raised (`0x801F735C`) is what MAIN INIT turns into
    /// story flag 1 - [`World::finish_battle`]'s non-wipe arm.
    ///
    /// REF: FUN_80046A20
    fn sparring_exit_gate(&mut self) {
        if self.battle.sideband.phase < 3
            || self.battle.sideband.phase3_accum < legaia_engine_battle::victory::VICTORY_EXIT_PHASE
        {
            return;
        }
        log::info!(
            "sparring fight: teardown staging done (ctx[+0x6CE] = {:#x}) - back to the field",
            self.battle.sideband.phase3_accum
        );
        // `sb zero,0x332(gp)` at `0x80046E74`: the stage id dies with the
        // battle.
        self.battle.stage_id = 0;
        self.battle.tutorial = None;
        self.battle.tutorial_boxes.clear();
        self.battle.clear_tutorial_standing();
        self.battle.end = None;
        self.finish_battle();
    }

    /// Phase 2's per-frame hook call (`jal 0x801F6B70` at `0x80056418`) - the
    /// half the flow-edge dispatch (`BattleState::set_battle_flow`) cannot carry:
    /// the `ctx[+0x6B4]` countdown section, which runs on every hook frame.
    ///
    /// Two things arm the countdown
    /// ([`legaia_engine_battle::battle_tutorial::BattleTutorial::arm_countdown`]): a
    /// choice the lesson refuses, whose expiry is a Cancel press on the
    /// refused surface, and the completion tail after the fourth lesson, whose
    /// expiry is the fight's exit arm. Either is cut short by a press.
    pub(in crate::world) fn run_sparring_hook_frame(&mut self) {
        use legaia_engine_battle::battle_tutorial::{COMPLETION_FADE, CountdownTick};
        // The completion tail runs on every hook frame, not only on a flow
        // edge: a lesson counter bumped to `4` outside a flow change (the
        // action SM's `case 0xFF`, `World::advance_battle_mode`) closes the
        // fight on the next frame, as retail's does.
        if self
            .battle
            .tutorial
            .as_ref()
            .is_some_and(|t| t.lesson == 4 && !t.finished)
        {
            self.battle.run_sparring_completion_tail();
        }
        if self
            .battle
            .tutorial
            .as_ref()
            .is_none_or(|t| t.countdown == 0)
        {
            return;
        }
        // `ctx[+0x6B2]` - the glide stepper's last return, not a box - and
        // `_DAT_8007B874` as the hook reads them, before anything this frame
        // consumes them.
        let box_up = self.battle.widget_glide_latch != 0;
        let pad_edge = self.input.pad() & !self.input.pad_prev() != 0;
        // The side-band calls the hook once a battle pass (`jal 0x801F6B70`
        // at `0x80056418`), and its countdown drains by the pass's frame
        // step times the rate byte (`0x801F7244..0x801F7274`): between passes
        // it stands. The pad word it tests is the pass's, so a press made on
        // a tick between passes is held for the next pass's test; the masks
        // it clears (`0x801F7240..0x801F726C`) eat every press meanwhile.
        // REF: FUN_801F6B70
        let step = self.battle.pass_step();
        self.battle.sparring_countdown_press |= pad_edge;
        if step == 0 {
            self.input.clear_edges();
            return;
        }
        // The arts cursor drops a cancel while the last arrow's pennant still
        // glides (`beq s4,zero` at `0x801D2304`), which outlasts the cursor's
        // own landing by a few frames. Read to the letter, retail loses the
        // injected cancel of a press made inside them, and the next confirm
        // commits the refused string. The port keeps such a press for the
        // first pass that can take the cancel: a refusal always refuses.
        let cancel_lost = self
            .battle
            .arts_input
            .as_ref()
            .is_some_and(|s| s.cancel_held());
        let pad_edge = !cancel_lost && std::mem::take(&mut self.battle.sparring_countdown_press);
        let Some(tut) = self.battle.tutorial.as_mut() else {
            return;
        };
        let t = tut.tick_countdown(pad_edge, box_up, step);
        if t == CountdownTick::Idle {
            return;
        }
        // `0x801F7240..0x801F726C`: `ctx[+0x884]` and the three pad masks
        // are cleared on every countdown frame.
        self.input.clear_edges();
        match t {
            CountdownTick::Idle | CountdownTick::Holding => {}
            // A wrong-lesson rewind's countdown ran out (or a press cut it):
            // retail re-injects the cancel mask as this pass's press
            // (`0x801F729C..0x801F72A4`), which backs the player out of the
            // refused surface by the surface's own cancel arm, and that
            // edge's hook raises the prompt of the surface it lands on.
            CountdownTick::Rewind => {
                self.battle.tutorial_standing = None;
                self.battle.tutorial_standing_wait = None;
                self.input
                    .inject_press(legaia_engine_system::input::PadButton::Circle.mask());
            }
            CountdownTick::Close => {
                // `0x801F72B4..0x801F72C0`: phase 3, the teardown staging.
                self.battle.sideband.phase = self.battle.sideband.phase.wrapping_add(1);
                // `FUN_80024E80(0x801C9070, 0)` at `0x801F72F4`.
                self.spawn_battle_pass_fade(&COMPLETION_FADE, 0);
                // `FUN_800355F0` at `0x801F7374`: the floating-element list
                // (the sign-off box with it) is drained.
                self.battle.tutorial_boxes.clear();
                self.battle.clear_tutorial_standing();
                // Not staged: the `FUN_801D829C` aim at party seat 0
                // (`0x801F7368`) - the phase-scripted camera keeps its
                // framing through the fade.
                log::info!("sparring fight: completion countdown expired - teardown staging");
            }
        }
    }

    /// The side-band's say over a round start (`FUN_801D0748` state `0x14`):
    /// `true` when the round has to wait. The battle open holds any fight's
    /// first one ([`BattleState::battle_open_held`]), the sparring caption
    /// holds it (`ctx[+0x6B0]`, tested at `0x801D0BDC`), and under the arrival
    /// the flow never reaches `0x14` at all until the module's hand-back.
    pub(in crate::world) fn battle_sideband_holds_round(&mut self) -> bool {
        if !matches!(
            self.battle.stage_id,
            sb::STAGE_ARRIVAL | sb::STAGE_FORM_TRANSITION
        ) && self.battle.battle_open_held()
        {
            self.battle.round_open_pending = true;
            return true;
        }
        match self.battle.stage_id {
            sb::STAGE_SPARRING if self.battle.sideband.phase == 0 => {
                let inputs = self.battle_sideband_inputs(Some(sb::INTRO_ARM_MODE));
                let fx = sb::battle_sideband_tick(&mut self.battle.sideband, &inputs);
                self.apply_battle_sideband(&fx.effects);
                self.battle.sideband.hold != 0
            }
            sb::STAGE_ARRIVAL | sb::STAGE_FORM_TRANSITION => true,
            _ => false,
        }
    }

    fn apply_battle_sideband(&mut self, effects: &[Fx]) {
        for e in effects {
            match e {
                Fx::IntroCaption => self.battle.raise_sparring_caption(),
                // The aim at the first monster seat (`FUN_801D829C` with
                // `TR (0, 0x500, 0x400)`) is the phase-scripted camera's
                // Dialogue close-up, which the caption's hold selects
                // (`battle_cam_inputs`).
                Fx::IntroCameraAim => {}
                Fx::DrainFloatingElements => self.drain_sparring_caption(),
                // The prompt machine's dispatch runs on every flow edge
                // (`BattleState::set_battle_flow`; its one-shot latch makes that the
                // same as retail's per-frame call). Its countdown section is
                // per frame, and runs here.
                Fx::SparringHook => self.run_sparring_hook_frame(),
                // Phase 3, raised by the countdown's expiry. The staging's
                // PROT 0978 load is synchronous in the engine, so its
                // still-loading byte `ctx[+0xB]` never holds the exit gate
                // (`World::sparring_exit_gate`).
                Fx::TeardownStaging => {}
                Fx::ArrivalModule => self.run_arrival_module(),
                Fx::FormTransitionModule => self.run_form_transition_module(),
                Fx::ClearPadState => self.input.clear_edges(),
            }
        }
    }

    /// The camera a stage module takes over: the phase-scripted camera's
    /// current framing, on the first frame a module owns it.
    fn stage_camera_or_seed(&self) -> StageCamera {
        self.battle.stage_camera.unwrap_or_else(|| {
            let p = self
                .battle
                .camera
                .as_ref()
                .map(|c| c.framing_pose())
                .unwrap_or(legaia_engine_battle_vm::battle_cam_script::BOOT_POSE);
            StageCamera {
                pitch: p.pitch as i32,
                yaw: p.yaw as i32,
                tr: p.tr.map(|v| v as i32),
                focus: p.focus.map(|v| v as i32),
            }
        })
    }

    /// Engine actor index of retail actor-table slot `slot` (`0..=2` party,
    /// `3..` monsters), when the engine seats one there.
    pub(in crate::world) fn retail_table_actor(&self, slot: usize) -> Option<usize> {
        let idx = usize::from(self.battle_seat_map().engine(u8::try_from(slot).ok()?)?);
        (idx < self.actors.len()).then_some(idx)
    }

    /// PROT 0968's tick, over the live boss seat.
    fn run_arrival_module(&mut self) {
        let Some(seat_idx) = self.retail_table_actor(3) else {
            return;
        };
        let a = &self.actors[seat_idx];
        let mut v = stage::ArrivalView {
            phase: self.battle.sideband.phase,
            ramp_delay: self.battle.sideband.ramp_delay,
            ctx_243: self.battle_ctx.gauge_rearm_latch,
            ctx_278: self.casting.module_ctx_278,
            flow: sb::RAMP_MODE,
            stage_id: self.battle.stage_id,
            camera: self.stage_camera_or_seed(),
            seat: stage::ArrivalSeat {
                x: a.move_state.world_x,
                y: a.move_state.world_y,
                z: a.move_state.world_z,
                facing: a.battle.facing_angle,
                blend: a.battle.render_blend,
                render_flag: a.battle.render_flag,
                anim_rate: a.battle.anim_rate.get(),
            },
        };
        // The boss seat as the module's spawns read it: retail's arm calls
        // `FUN_80050ED4(seat + 0x34, ..)` before its own seat stores, so
        // phase 1's drop records stand on the floor the boss is lifted off
        // (`cort_evolved_card_first_menu`: both columns at `y = 0`).
        self.battle.arrival_spawn_anchor =
            Some(([v.seat.x, v.seat.y, v.seat.z], [0, v.seat.facing as i16, 0]));
        // Once a battle pass by the frame step (`DAT_1F800393`): the module's
        // frame counter spawns its drops every eighth call, so run once a
        // vsync it dropped them a step's times too often.
        let step = self.battle.pass_step();
        if step == 0 {
            return;
        }
        let effects = stage::arrival_tick(&mut self.battle.arrival, &mut v, step);
        self.battle.sideband.phase = v.phase;
        self.battle.sideband.ramp_delay = v.ramp_delay;
        self.battle_ctx.gauge_rearm_latch = v.ctx_243;
        self.casting.module_ctx_278 = v.ctx_278;
        self.battle.stage_id = v.stage_id;
        self.battle.stage_camera = Some(v.camera);
        let a = &mut self.actors[seat_idx];
        a.move_state.world_y = v.seat.y;
        a.battle.render_blend = v.seat.blend;
        a.battle.render_flag = v.seat.render_flag;
        a.battle.anim_rate = legaia_engine_battle_vm::battle_anim_rate::AnimRate(v.seat.anim_rate);
        for e in effects {
            match e {
                StageEffect::HandBack => {
                    // Flow `0x0B` with the intro timer the module cleared:
                    // the timer expires at once, `FUN_800355F0` sweeps the
                    // banner, and `0x14` opens round one.
                    self.battle.stage_banner = None;
                    if let (Some(cam), Some(c)) =
                        (self.battle.stage_camera.take(), self.battle.camera.as_mut())
                    {
                        c.hand_back_from(stage_camera_pose(&cam));
                    }
                    self.begin_battle_round();
                }
                other => self.apply_stage_effect(other, seat_idx),
            }
        }
    }

    /// PROT 0969's tick, over the four leading actor-table slots.
    fn run_form_transition_module(&mut self) {
        let slots: [Option<usize>; 4] = std::array::from_fn(|i| self.retail_table_actor(i));
        let seat_of = |w: &World, idx: Option<usize>| -> stage::TransitionSeat {
            let Some(a) = idx.and_then(|i| w.actors.get(i)) else {
                return stage::TransitionSeat::default();
            };
            stage::TransitionSeat {
                present: true,
                x: a.move_state.world_x,
                z: a.move_state.world_z,
                facing: a.battle.facing_angle,
                colour: a.battle.render_color,
                hp: a.battle.hp,
                queued_anim: a.battle.queued_anim,
                flags: a.battle.flag_bits.0,
                target: a.battle.active_target,
                render_flag: a.battle.render_flag,
                capture_state: a.battle.capture_state,
            }
        };
        let acting = self.retail_pool_slot(self.battle_ctx.active_actor);
        let mut v = stage::FormTransitionView {
            phase: self.battle.sideband.phase,
            action_state: self.battle_ctx.action_state,
            acting,
            ctx_243: self.battle_ctx.gauge_rearm_latch,
            ctx_278: self.casting.module_ctx_278,
            camera: self.stage_camera_or_seed(),
            seats: std::array::from_fn(|i| seat_of(self, slots[i])),
        };
        // Once a battle pass by the frame step, as the arrival's: the bursts
        // (and their three `rand()` draws) fall every eighth call.
        let step = self.battle.pass_step();
        if step == 0 {
            return;
        }
        self.battle.stage_camera_cut |= v.phase == 0;
        let mut st = self.battle.form_transition;
        let effects = {
            let mut rand = || self.next_rand() as u16;
            stage::form_transition_tick(&mut st, &mut v, step, &mut rand)
        };
        self.battle.form_transition = st;
        self.battle.sideband.phase = v.phase;
        self.battle_ctx.action_state = v.action_state;
        self.battle_ctx.gauge_rearm_latch = v.ctx_243;
        self.casting.module_ctx_278 = v.ctx_278;
        self.battle.stage_camera = Some(v.camera);
        for (seat, idx) in v.seats.iter().zip(slots) {
            // The seat's node tick is skipped on this pass, and its copy of
            // the heading with it (`0x80048084..0x800480A0`): the fallen boss
            // draws one pass centre stage as he lay. The place needs no such
            // hold: the after-image walk ends on a copy of its own
            // (`0x80049570..0x8004958C`).
            if let Some(i) = idx
                && self.battle_node_tick_skipped(i)
                && let Some(yaw) = self.battle_node_yaw(i)
            {
                let n = self.actors.len();
                self.battle.node_yaw_hold.resize(n, None);
                self.battle.node_yaw_hold[i].get_or_insert(yaw);
            }
            let Some((idx, a)) = idx.and_then(|i| Some((i, self.actors.get_mut(i)?))) else {
                continue;
            };
            a.move_state.world_x = seat.x;
            a.move_state.world_z = seat.z;
            a.battle.facing_angle = seat.facing;
            a.battle.render_color = seat.colour;
            if a.battle.hp != seat.hp {
                // `+0x14C` is the live HP the engine splits into the HP
                // word and the liveness mirror the scans read.
                a.battle.hp = seat.hp;
                a.battle.liveness = u16::from(seat.hp != 0);
            }
            a.battle.queued_anim = seat.queued_anim;
            let bumped = a.battle.flag_bits.0 != seat.flags;
            a.battle.flag_bits.0 = seat.flags;
            a.battle.active_target = seat.target;
            a.battle.render_flag = seat.render_flag;
            a.battle.capture_state = seat.capture_state;
            // The bump's commit is the anim tick's, which skips a seat whose
            // node colour last latched zero (`0x800474D4..0x800474E0`): the
            // fallen boss, black when the module shows him, holds his
            // knockdown for the first pass and stands idle from the second.
            if bumped && idx < 8 && a.battle_node_colour_zero == Some(true) {
                self.casting.module_bump_deferred |= 1 << idx;
            }
            // The module stores the live pair alone (`+0x34` / `+0x38`). The
            // display pair `+0x3C` / `+0x40` stays the last draw's, and the
            // light rays spawn on it (`addiu a0,s1,0x3c` at `0x801F6CFC`).
        }
        let boss = slots[3].unwrap_or(0);
        for e in effects {
            self.apply_stage_effect(e, boss);
        }
    }

    /// The calls a stage module makes into the rest of the game.
    fn apply_stage_effect(&mut self, e: StageEffect, seat_idx: usize) {
        match e {
            // `jal 0x8004FCC8` with `0x20A` (968, `0x801F6AC4`) / `0x20B`
            // (969, `0x801F6A70`): ids past `0x100`, so the dispatcher's
            // CD-XA arm - clip `0x21`, channels `2` / `3` - not an SFX row.
            StageEffect::Cue(id) => self.dispatch_battle_cue(id),
            StageEffect::Fade(t) => self.spawn_battle_pass_fade(&t, t.mode[2]),
            StageEffect::Banner => {
                // `**0x801C9348`: the first enemy record's name.
                self.battle.stage_banner = self
                    .actors
                    .get(seat_idx)
                    .and_then(|a| a.battle_monster_id)
                    .and_then(|id| self.tables.monster_catalog.get(id))
                    .map(|d| d.name.clone());
            }
            StageEffect::ExitBattle => {
                // Mode word `2` with `DAT_8007BD60 = 0x80`: MAIN INIT's
                // back-from-battle arm reads the won bit and raises story
                // flag 1 (`0x8003B570..0x8003B590`) - `finish_battle`'s
                // non-wipe arm. No results sequence ran, so no spoils are
                // credited.
                self.battle.stage_id = 0;
                self.battle.stage_camera = None;
                self.battle.stage_banner = None;
                self.battle.end = None;
                self.finish_battle();
            }
            StageEffect::RebindBackdrop => {
                self.battle.backdrop_rebound = true;
            }
            StageEffect::EffectTree { record } => {
                self.seat_stage_effect_tree(record, seat_idx);
            }
            StageEffect::MoveImage {
                x,
                y,
                w,
                h,
                dst_x,
                dst_y,
            } => {
                let i = |v: u16| v as i16;
                self.battle.vram_moves.push(
                    legaia_engine_field::script_vram_move::ScriptVramMove {
                        src: (i(x), i(y)),
                        size: (i(w), i(h)),
                        dst: (i(dst_x), i(dst_y)),
                    },
                );
            }
            StageEffect::Spawn { record } => self.seat_stage_module_spawn(record, seat_idx),
            StageEffect::SpawnAt {
                record,
                at,
                roll,
                spin,
            } => {
                let pos = match at {
                    stage::SpawnPoint::Arena(p) => p,
                    stage::SpawnPoint::BossBody => {
                        let Some(trio) = self.battle_display_trio(seat_idx) else {
                            return;
                        };
                        trio.map(|v| v as i16)
                    }
                };
                let parts = self.push_stage_records(
                    TRANSITION_MODULE_PROT,
                    &TRANSITION_SPAWN_RECORDS,
                    record,
                    pos,
                    [0, 0, roll],
                );
                if let Some(spin) = spin {
                    for p in parts {
                        p.state.anim_84 = spin;
                    }
                }
            }
            StageEffect::KillSpawns => self.retire_stage_spawns(),
            StageEffect::BlankBackdrop => {
                self.battle.backdrop_cue =
                    legaia_engine_battle_vm::battle_ground_grid::BACKDROP_CUE_FULL;
            }
            // The element list goes, the magic-level caption with it; the
            // rest of the HUD is derived per frame.
            StageEffect::HudReset => {
                self.battle.message_banner = None;
                self.battle.landed_banner = None;
                self.battle.drop_closed_action_hud();
            }
            // Consumed by the arrival's own loop above.
            StageEffect::HandBack => {}
        }
    }

    /// Retire the boss-stage modules' in-image spawns: the arrival's kill
    /// arm, the form transition's blanking arm, and the capture seed of a frame whose RAM holds none of them.
    pub fn retire_stage_spawns(&mut self) {
        if let Some(scene) = self.casting.stage_fx.as_mut() {
            for p in scene.parts.iter_mut().filter(|p| {
                p.tag
                    .is_some_and(|t| is_arrival_spawn(t) || TRANSITION_SPAWN_RECORDS.contains(&t))
            }) {
                p.finished = true;
            }
        }
    }

    /// Stand the arrival's fading columns on a capture's displayed depth-cue
    /// level (HARNESS, the arrival gate's seat): every live arrival spawn
    /// whose cue has started ramping takes `level`. The columns ramp by a
    /// fixed step a vsync, so a replay whose frames fall on another vsync of
    /// the ramp than the capture's passes the level between two of its own
    /// frames; the gate takes the first frame at or past it and this seat
    /// takes the overshoot back. Returns the levels it replaced.
    pub fn seat_arrival_cue(&mut self, level: u16) -> Vec<u16> {
        let mut was = Vec::new();
        if let Some(scene) = self.casting.stage_fx.as_mut() {
            for p in scene.parts.iter_mut().filter(|p| {
                !p.finished && p.tag.is_some_and(is_arrival_spawn) && p.state.field_78 > level
            }) {
                was.push(p.state.field_78);
                p.state.field_78 = level;
            }
        }
        was
    }

    /// Stand the arrival's live spawns where a capture's own stand (HARNESS,
    /// beside [`Self::seat_arrival_cue`]): the drop seats its records on the
    /// boss seat's position as the arrival runs, and a replay seeded from a
    /// later state's RAM runs the arrival with the boss already on the
    /// pair that state holds. `cort_evolved_card_first_menu`'s column nodes
    /// stand on `(0, 0, 800)`, the formation seat, and the boss on `813`:
    /// thirteen units, four times that under the battle's world scale, is
    /// `0.73%` of the columns' depth. Returns how many it moved.
    pub fn seat_arrival_position(&mut self, at: [i16; 3]) -> usize {
        let mut moved = 0;
        if let Some(scene) = self.casting.stage_fx.as_mut() {
            for p in scene
                .parts
                .iter_mut()
                .filter(|p| !p.finished && p.tag.is_some_and(is_arrival_spawn))
            {
                let st = &mut p.state;
                if [st.world_x, st.world_y, st.world_z] != at {
                    [st.world_x, st.world_y, st.world_z] = at;
                    moved += 1;
                }
            }
        }
        moved
    }

    /// Install a boss-stage module image (PROT `entry`), whose in-image
    /// spawn records [`StageEffect::Spawn`] names. The scene host installs
    /// PROT 0968 and 0969 with the cast-effect pool.
    pub fn install_stage_module_image(&mut self, entry: u32, bytes: std::sync::Arc<[u8]>) {
        self.tables.stage_module_images.insert(entry, bytes);
    }

    /// `FUN_80050ED4(seat + 0x34, seat + 0x44, record, 0x1000)` under the
    /// arrival: seat one PROT 0968 record on the boss seat. The records open
    /// `model_sel = -1` and their programs make them draw-kind-4 parts, each
    /// retiring itself: the drop's columns (`0x801F72D0` / `0x801F7320`) wait
    /// `0x593` frames, ramp their depth cue toward black (op `0x0D`) and halt
    /// `0x6B` frames later, a trail part (`0x801F73A4`) waits `0xFF`.
    ///
    /// REF: FUN_80050ED4, FUN_80021B04
    fn seat_stage_module_spawn(&mut self, record: u32, seat_idx: usize) {
        if self.battle.stage_id != sb::STAGE_ARRIVAL || !is_arrival_spawn(record) {
            return;
        }
        // `a0 = seat + 0x34` (the live pair and height), `a1 = seat + 0x44`
        // (the rotation trio, its Y the heading `+0x46`), as the pass read
        // them before the module's own seat stores.
        let Some((pos, rot)) = self.battle.arrival_spawn_anchor.or_else(|| {
            let a = self.actors.get(seat_idx)?;
            Some((
                [
                    a.move_state.world_x,
                    a.move_state.world_y,
                    a.move_state.world_z,
                ],
                [0, a.battle.facing_angle as i16, 0],
            ))
        }) else {
            return;
        };
        self.push_stage_records(
            ARRIVAL_MODULE_PROT,
            &ARRIVAL_SPAWN_RECORDS,
            record,
            pos,
            rot,
        );
    }

    /// Seat `record` of a boss-stage module's image into the stage scene the
    /// hand-back's trees join, and return the fresh parts. `all` names the
    /// module's records in address order: one's program ends where the next
    /// starts. Nothing without the image.
    fn push_stage_records(
        &mut self,
        entry: u32,
        all: &[u32],
        record: u32,
        pos: [i16; 3],
        rot: [i16; 3],
    ) -> &mut [legaia_engine_effects::summon::SummonPartRuntime] {
        use legaia_overlay_images::summon_overlay::{SUMMON_OVERLAY_LINK_BASE, parse_records_at};
        let Some(bytes) = self.tables.stage_module_images.get(&entry).cloned() else {
            return &mut [];
        };
        let offs: Vec<usize> = all
            .iter()
            .map(|va| (va - SUMMON_OVERLAY_LINK_BASE) as usize)
            .collect();
        let off = (record - SUMMON_OVERLAY_LINK_BASE) as usize;
        let parts: Vec<_> = parse_records_at(&bytes, &offs)
            .into_iter()
            .filter(|p| p.record_off == off)
            .collect();
        if parts.is_empty() {
            return &mut [];
        }
        let scene = self.casting.stage_fx.get_or_insert_with(|| {
            let mut s = legaia_engine_effects::summon::SummonScene::spawn_parts(
                &[],
                &bytes,
                legaia_engine_effects::summon::EFFECT_MODEL_LIBRARY_BASE,
                pos,
            );
            s.retail_wait_drain = true;
            s
        });
        let first = scene.parts.len();
        scene.push_parts_scaled(&parts, &bytes, pos, rot, 0x1000);
        for p in &mut scene.parts[first..] {
            p.tag.get_or_insert(record);
        }
        &mut scene.parts[first..]
    }

    /// `DrainFloatingElements` (`FUN_800355F0`) at the caption's expiry:
    /// the caption goes, the hold drops, and the flow SM's `0x14` arm - held
    /// since the round start - runs on the menu SM's pass, behind its glide
    /// stepper (`World::open_first_round_on_pass`).
    fn drain_sparring_caption(&mut self) {
        // The caption is the one box any press dismisses.
        self.battle
            .tutorial_boxes
            .retain(|b| !b.any_press_dismisses);
        self.battle.round_open_pending = true;
        // The press that ended the caption is spent on it. The side-band runs
        // ahead of the tutorial-box ticker in the same frame, so without this
        // the one edge would also confirm the lesson box the round start just
        // queued, and it would close before it was ever drawn.
        self.input.clear_edges();
    }
}

/// A stage camera as the phase-scripted camera's pose type.
fn stage_camera_pose(c: &StageCamera) -> legaia_engine_camera::projection::BattleCamPose {
    legaia_engine_camera::projection::BattleCamPose {
        pitch: c.pitch as f32,
        yaw: c.yaw as f32,
        tr: c.tr.map(|v| v as f32),
        focus: c.focus.map(|v| v as f32),
        roll: 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_system::input::{InputState, PadButton};
    use legaia_engine_system::retail_pad::REPEAT_WINDOW;

    /// The caption skip's pad term is the press or the 32-vsync held window
    /// (`_DAT_8007B874 | _DAT_8007B938`, `0x80056384..0x80056398`), both off
    /// the pump `World::set_pad` feeds: the press frame reads, the frames
    /// after it do not until the hold has filled the window.
    #[test]
    fn a_held_button_reads_as_side_band_pad_activity_once_the_window_fills() {
        let mut w = World::new();
        let square = InputState::mask_of([PadButton::Square]);
        w.set_pad(square);
        assert!(w.battle_sideband_inputs(None).pad_edge, "the press");
        for _ in 1..REPEAT_WINDOW - 1 {
            w.set_pad(square);
            assert!(
                !w.battle_sideband_inputs(None).pad_edge,
                "held, window not full"
            );
        }
        w.set_pad(square);
        assert!(
            w.battle_sideband_inputs(None).pad_edge,
            "held for the window"
        );
        w.set_pad(0);
        assert!(!w.battle_sideband_inputs(None).pad_edge, "released");
    }
    /// The form change's first pass on a boss the fade left black: the module
    /// stores the live pair alone, and the seat's skipped node tick keeps its
    /// clip's commit and its heading one pass back. The ghost pass still
    /// reads the camera the module replaced.
    #[test]
    fn the_form_change_moves_the_live_pair_and_leaves_a_black_node_as_it_lay() {
        let mut w = World::new();
        while w.actors.len() < 8 {
            w.actors.push(Actor::default());
        }
        w.party.party_count = 3;
        let boss = w.retail_table_actor(3).unwrap();
        let a = &mut w.actors[boss];
        a.active = true;
        a.battle_monster_id = Some(1);
        a.battle.seat = Some((40, 70));
        a.battle.facing_angle = 0x123;
        a.move_state.world_x = 40;
        a.move_state.world_z = 70;
        a.battle_node_colour_zero = Some(true);
        w.battle.stage_id = legaia_engine_battle::battle_sideband::STAGE_FORM_TRANSITION;
        w.battle_ctx.active_actor = boss as u8;
        assert_ne!(w.battle.pass_step(), 0);
        w.run_form_transition_module();
        let a = &w.actors[boss];
        assert_ne!((a.move_state.world_x, a.move_state.world_z), (40, 70));
        assert_eq!(a.battle.seat, Some((40, 70)));
        assert_ne!(a.battle.facing_angle, 0x123);
        assert_eq!(w.battle_node_yaw(boss), Some(0x123));
        assert_ne!(w.casting.module_bump_deferred & 1 << boss, 0);
        assert!(w.battle.stage_camera_cut);
    }
}
