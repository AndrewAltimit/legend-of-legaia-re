//! The near-camera ghost pass (`FUN_8004DC68`, kernel
//! [`vm::battle_action::camera_ghost_pass`]) run over live world state, once
//! per frame after the battle camera ticks.
//!
//! The kernel reads retail's fixed pool slots (party `0..=2`, monsters
//! `3..=6`); the engine seats monsters compacted behind the party, so this
//! block converts both ways. It writes each body's
//! [`vm::battle_action::BattleActor::flag_word`], which
//! [`World::battle_actor_draw_plan`] hands the tint pass as the node colour's
//! top byte - the draw's semi-transparency mode.
//!
//! Two of the kernel's inputs are recomposed from engine state rather than
//! mirrored byte for byte:
//!
//! - the command-flow byte `ctx[+6]` is the engine's own flow mirror
//!   ([`legaia_engine_battle_menus::battle_flow::BattleFlowState`], the selection band `0x1E..=0x78`
//!   byte for byte), `0xFF` while the action SM owns the round (every
//!   catalogued state of a running action reads `0xFF`), and `0x14` - an
//!   entry / round-start byte below the `0x1F` gate - before the first round
//!   executes. Retail's one-frame `0xFE` hand-off has no engine frame.
//! - `ctx[+0x26B]` is the side-band stream request `FUN_80055B4C` raises
//!   (`sb a0+1,0x26b` at `0x80055B58`) and the stream tick `FUN_801F17F8`
//!   clears (`0x801F19D8`); the pass reads it only while the battle-end signal
//!   is up. At the end of a won battle the request is the win-pose archive
//!   staged by the victory hook, which holds the results sequencer at its head
//!   (`0x8004E5C0`) until it lands; it reads `0` on the results frame
//!   (`noa_levelup_banner`). The engine streams nothing, so it takes the
//!   measured span: raised for the first
//!   [`legaia_engine_battle::victory::VICTORY_STREAM_FRAMES`] vsyncs of the load hold, idle
//!   for the rest of it (the phase walk's own CD waits) and from the results
//!   frame on ([`legaia_engine_battle::victory::VictorySequence::side_band_request_up`]).
//!
//! The driver's `gp[+0x330]` gate (`lb` at `0x800470EC`) is the battle-load
//! stage byte `0x8007B648`: non-negative while `FUN_80052770` loads, negative
//! once the battle runs (`0xFF` in 59 of the 60 battle-mode mednafen library
//! states, `0x84` in the other). The engine has no load stage, so the pass
//! runs every battle frame.

use super::*;
use legaia_engine_mode::mode::SceneMode;

use legaia_engine_system::rotation_lut::RotationLut;

/// The target byte that names the whole monster row.
const TARGET_MONSTER_ROW: u8 = 9;

impl World {
    /// This battle's map between engine slots and retail pool slots - the one
    /// crossing every retail `slot < 3` test and every retail-numbered table
    /// read goes through ([`legaia_engine_battle_vm::battle_slot`]).
    pub fn battle_seat_map(&self) -> legaia_engine_battle_vm::battle_slot::SeatMap {
        legaia_engine_battle_vm::battle_slot::SeatMap::new(self.party.party_count)
    }

    /// The retail pool slot of engine actor `e`. Scope codes `8` / `9` pass
    /// through.
    pub(in crate::world) fn retail_pool_slot(&self, e: u8) -> u8 {
        self.battle_seat_map().retail(e).get()
    }

    /// Re-run the ghost pass on the camera as it now stands. The pass is a
    /// function of the camera pose (`FUN_8004DC68` reads the focus, yaw and
    /// depth the frame's camera update just wrote), so a caller that moves
    /// the camera after the tick - a capture seat aligning the glide onto a
    /// retail pose - re-derives the bits from the pose it will draw, not
    /// from the one the tick left.
    pub fn refresh_battle_camera_ghost(&mut self) {
        self.tick_battle_camera_ghost();
    }

    /// [`Self::refresh_battle_camera_ghost`] on a pose of the caller's: the
    /// pass reads the camera the walker left on the pass before the one it
    /// draws under, so a capture seat hands in that pose rather than the one
    /// it stands on.
    pub fn refresh_battle_camera_ghost_on(
        &mut self,
        pose: legaia_engine_camera::projection::BattleCamPose,
    ) {
        self.camera_ghost_pass_on(pose);
    }

    /// Stand the near-camera ghost bits of every seated body on a capture's:
    /// set on the engine slots in `ghosted`, clear on the rest. The next pass
    /// writes its own. The capture harness's handle. Nothing in play calls it.
    pub fn seat_battle_ghosts(&mut self, ghosted: &[u8]) {
        use legaia_engine_battle_vm::battle_action::GHOST_BITS;
        for (slot, a) in self.actors.iter_mut().enumerate().take(8) {
            if ghosted.iter().any(|&g| usize::from(g) == slot) {
                a.battle.flag_word |= GHOST_BITS;
            } else {
                a.battle.flag_word &= !GHOST_BITS;
            }
        }
    }

    /// The ghost pass as the Done tail of a finished actor ran it. A capture
    /// parked in `0x0A` reads every bit clear (`0x5A`'s sweep at `0x801E6478`,
    /// and no ghost below state `0x0B`), yet its displayed frame is two passes
    /// older, from that tail, so a body near the camera still draws as the
    /// ghost. The capture harness's handle. Nothing in play calls it.
    pub fn refresh_prior_action_ghost(&mut self, seat: u8, category: u8, target: u8) {
        let Some(a) = self.actors.get_mut(usize::from(seat)) else {
            return;
        };
        let actor_was = (a.battle.action_category, a.battle.active_target);
        (a.battle.action_category, a.battle.active_target) = (category, target);
        let ctx_was = (self.battle_ctx.active_actor, self.battle_ctx.action_state);
        self.battle_ctx.active_actor = seat;
        self.battle_ctx.action_state = 0x51;
        // The tail ran on its own actor, whichever seat the turn waiting now
        // was opened on.
        let ran_was = self.battle.sm_ran_state.replace(0x51);
        let gate_was = self.battle.turn_gate_seat.take();
        let pose = self.battle_cam_pose();
        self.camera_ghost_pass_on(pose);
        self.battle.sm_ran_state = ran_was;
        self.battle.turn_gate_seat = gate_was;
        (self.battle_ctx.active_actor, self.battle_ctx.action_state) = ctx_was;
        let a = &mut self.actors[usize::from(seat)];
        (a.battle.action_category, a.battle.active_target) = actor_was;
    }

    /// Whether PROT 0915 (Mushura) holds its **caster's** target byte `+0x1DD`
    /// on the whole monster row: arm 5 stores `9` there on the pass that
    /// leaves it (`0x801F6E98`, again at `0x801F77D8`) and arm `0xFF` puts the
    /// victim back (`0x801F7F00`). While it stands, the ghost pass's
    /// whole-side scope clears every monster, so the row stays solid however
    /// close the chase brings the camera to it. The engine keeps the caster's
    /// own target through the chase, where the module's kernels read the
    /// victim by it; PROT 0904 and 0908 store the byte itself.
    // REF: FUN_801F69D8 (PROT 0915)
    fn mushura_aims_caster_at_the_row(&self, acting: u8) -> bool {
        self.battle_ctx.action_state == 0x36
            && self.casting.module_phase > 5
            && self.casting.summon_stager.as_ref().is_some_and(|st| {
                st.caster == acting && self.cast_module_for(st.spell_id) == Some(915)
            })
    }

    /// One frame of the ghost pass. No-op outside battle.
    ///
    /// `FUN_8004DC68` runs inside the controller node `FUN_80046A20`, ahead of
    /// the walker task `FUN_8002149C` in the node list, so it reads the pose
    /// the walker left on the pass before. The corpus pins the order: of the
    /// 24 captured bodies whose test parts between the RAM's pose and the pose
    /// one increment back, `+0x08` follows the older pose on all 24.
    ///
    /// On retail's cadence it runs once a battle frame, on the tick the pass
    /// opens: run every tick, a body near the camera flipped between solid
    /// and ghost on the ticks inside one pass (the `0x83` film's `0x28` pass
    /// drew the monster as a ghost on its first tick and solid on its second,
    /// where retail's frame holds one look for the whole pass).
    pub(in crate::world) fn tick_battle_camera_ghost(&mut self) {
        if self.toggles.battle_sm_frame_cadence && self.mode == SceneMode::Battle {
            let frame = self.battle_frame_id();
            if self.battle.ghost_pass_frame == Some(frame) {
                return;
            }
            self.battle.ghost_pass_frame = Some(frame);
        }
        // A cut a module arm built on this pass is the walker's to land, after
        // this read (PROT 0946's arm 6 on `noaru_slippery_v2_pre_big_wave`:
        // the ally the pan ghosted stays a ghost for the cut's first frame).
        let cut = std::mem::take(&mut self.battle.stage_camera_cut);
        let pose = match self.battle.camera.as_ref() {
            Some(cam) if self.battle.stage_camera.is_none() || cut => cam.pose_before_walker(),
            _ => self.battle_cam_pose(),
        };
        self.camera_ghost_pass_on(pose);
    }

    fn camera_ghost_pass_on(&mut self, pose: legaia_engine_camera::projection::BattleCamPose) {
        use legaia_engine_battle_vm::battle_action::{
            ActionState, GhostInputs, GhostSlot, camera_ghost_pass,
        };
        if self.mode != SceneMode::Battle {
            return;
        }
        let seats = self.battle_seat_map();
        let engine_of = |r: usize| seats.engine(r as u8).map(usize::from);
        let mut slots = [GhostSlot::default(); 7];
        for (r, s) in slots.iter_mut().enumerate() {
            let Some(a) = engine_of(r).and_then(|e| self.actors.get(e)) else {
                continue;
            };
            let seated = if r < 3 {
                a.battle_monster_id.is_none() && a.battle.max_hp > 0
            } else {
                a.battle_monster_id.is_some()
            };
            *s = GhostSlot {
                present: seated,
                x: a.move_state.world_x,
                z: a.move_state.world_z,
                flag_word: a.battle.flag_word,
            };
        }
        // `ctx[+0x13]`, with the end-of-battle sequence's pose actor
        // standing in ([`Self::retail_acting_slot`]): without it a win
        // landed by another seat ghosts the framed leader.
        // Through a turn's wait states the byte still names the actor that
        // finished, whose target stays exempt: the wait pass that stores
        // `0x0C` runs this test ahead of the seed that rewrites the byte.
        // The pass that ends the action leaves `0x5A` in the state byte, where
        // the port has armed the next turn already.
        let gate = (self.battle.turn_gate_seat)
            .filter(|_| self.battle_ctx.action_state == ActionState::Begin.as_byte());
        let acting_e = match (self.battle.sm_ran_state, self.battle.seeded_seat) {
            _ if gate.is_some() => gate.unwrap_or(0),
            (Some(0x00 | 0x0A | 0x0B), Some(seat)) if self.battle.victory.is_none() => seat,
            _ => self.retail_acting_slot(),
        };
        let (target_e, category) = self.actors.get(usize::from(acting_e)).map_or((0, 0), |a| {
            (a.battle.active_target, a.battle.action_category)
        });
        let target_e = if self.mushura_aims_caster_at_the_row(acting_e) {
            TARGET_MONSTER_ROW
        } else {
            target_e
        };
        let inputs = GhostInputs {
            yaw: (pose.yaw.rem_euclid(4096.0)) as u16,
            focus_x: pose.focus[0] as i32,
            focus_z: pose.focus[2] as i32,
            dist: pose.tr[2] as i32,
            acting: self.retail_pool_slot(acting_e),
            target: self.retail_pool_slot(target_e),
            category,
            flow: match self.battle.round_flow.phase {
                legaia_engine_battle_loop::round_flow::RoundPhase::Execute => 0xFF,
                _ => match self.battle.flow.raw() {
                    0 => 0x14,
                    f => f,
                },
            },
            state: match gate {
                Some(_) => ActionState::EndOfAction.as_byte(),
                None => self.battle_ctx.action_state,
            },
            formation: self.battle_ctx.formation_advantage,
            battle_end: if self.battle.victory.is_some() {
                0xFE
            } else {
                0xFF
            },
            ctx_26b: u8::from(
                self.battle
                    .victory
                    .is_some_and(|v| v.side_band_request_up()),
            ),
        };
        let lut = legaia_engine_system::rotation_lut::retail_rotation_lut();
        camera_ghost_pass(
            &inputs,
            &mut slots,
            |a| lut.b(a),
            |a| lut.a(a),
            |p1z, p1x, p2z, p2x| {
                let c = |v: i32| v.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
                legaia_engine_battle_vm::battle_action::bearing_12bit_approx(
                    c(p1z),
                    c(p1x),
                    c(p2z),
                    c(p2x),
                )
            },
        );
        for (r, s) in slots.iter().enumerate() {
            if !s.present {
                continue;
            }
            if let Some(a) = engine_of(r).and_then(|e| self.actors.get_mut(e)) {
                a.battle.flag_word = s.flag_word;
                // Retail's frame runs the presentation tick after this pass
                // (`jal 0x8004DC68` at `0x80047124`, `jal 0x80050120` at
                // `0x8004712C`), and its arm 2 - the capture / defeat fade -
                // ORs `0x81000000` into the same word on every pass
                // (`0x80050230..0x80050244`), so a fading body draws
                // additive whatever the ghost test cleared. The port's tint
                // pass runs inside the tick, ahead of this one; the fade's
                // bits are put back here, in retail's order.
                if a.battle.render_flag
                    == legaia_engine_battle_vm::battle_formulas::STATE_DEFEAT_FADE
                {
                    a.battle.flag_word |= 0x8100_0000;
                }
            }
        }
    }
}
