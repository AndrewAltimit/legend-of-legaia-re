//! Script-driven NPC and actor motions: start, the run-anim carry and the per-
//! frame motion ticks.

use super::*;

impl World {
    /// Start a field NPC walking to world `(tx, tz)` through the motion VM -
    /// the engine's start-motion kernel for the MAN-placed actor set. Mirrors
    /// the retail start shape: write the walk target onto the actor and reset
    /// the glide state so the per-frame motion stepper picks it up (retail's
    /// `FUN_800358c0` writes the target into the actor `+0xA`/`+0xC` + subobj
    /// mirrors and clears the `+0x20` glide cursor; the per-frame consumer is
    /// the motion VM `FUN_8003774C`, ported in
    /// [`legaia_engine_motion_vm::motion_vm`]). Returns `false` (and does nothing)
    /// when `slot` is not an installed field NPC - the retail actor-list
    /// search miss, which returns 0.
    ///
    /// Every leg started here is *scripted*: it runs even while
    /// [`crate::world::FieldNpcState::animate`] is off and even during a dialogue
    /// (the interaction partner executing its own prologue walk), and ends
    /// where it lands.
    ///
    /// REF: FUN_800358c0, FUN_8003774C
    pub fn start_field_npc_motion(&mut self, slot: u8, tx: i16, tz: i16) -> bool {
        let Some(&(cx, cz)) = self.npcs.positions.get(&slot) else {
            return false;
        };
        // Faithful glide speed: the placement's own `0x4C 0x51` motion-op
        // base step (retail `FUN_8003774C` `4 << bits`), derived at scene load
        // into `field_npc_glide_speeds`; the stand-in `FIELD_NPC_MOTION_SPEED`
        // is the fallback for a placement with no decodable motion leg.
        let speed = self
            .npcs
            .glide_speeds
            .get(&slot)
            .copied()
            .unwrap_or(FIELD_NPC_MOTION_SPEED);
        self.npcs.motions.insert(
            slot,
            FieldNpcMotion {
                state: legaia_engine_motion_vm::motion_vm::MotionState {
                    world_x: cx,
                    world_y: 0,
                    world_z: cz,
                    speed,
                    // Seed from the facing the NPC is standing in (retail
                    // reads the live `+0x26`), so a leg that never moves - or
                    // one whose first frame is blocked - keeps it instead of
                    // snapping to the compass origin.
                    yaw: (self.npcs.heading(slot) & 0x0FFF) as u16,
                    ..Default::default()
                },
                target: (tx, tz),
            },
        );
        true
    }

    /// Raise an **unforced** move request on NPC `slot`: the `+0x5C` write
    /// the ambient walker (and the expansion stagers) make, which the anim
    /// consumer `FUN_800204F8` binds out of the bank the actor's party-bank
    /// bit names. The engine surfaces it as a
    /// [`crate::world::FieldNpcState::anim_cues`] entry - the same shape the
    /// cross-context `A2` ExecMove raises - keyed by the placement slot. A
    /// zero id carries no clip (retail's `+0x5C = 0` is the "no move-anim"
    /// sentinel, not clip `-1`). The `4C 51` seat forces its restart and
    /// goes through [`Self::seat_npc_run_anim`] instead.
    ///
    /// A request for the move the slot is already playing raises nothing:
    /// the consumer restarts a clip only when `+0x5C` differs from the
    /// playing `+0x5E` (`0x80020570..0x800205A8`), and a cue here would
    /// restart it at frame `0` on every host. That matters because the
    /// ambient walk ops request their walk move on every step, so without
    /// the test a walker's cycle never got past its first frames.
    ///
    /// REF: FUN_80024E08, FUN_800204F8 (actor `+0x5C` anim-slot consumer)
    pub(crate) fn carry_npc_run_anim(&mut self, slot: u8, move_id: u8) {
        if move_id != 0 && self.npcs.clip_current.get(&slot) != Some(&move_id) {
            self.npcs.anim_cues.insert(slot, (1, move_id, Vec::new()));
            self.npcs.poked_cues.remove(&slot);
            self.npcs.poke_flags.remove(&slot);
        }
    }

    /// The `4C 51` seat's clip cue on NPC `slot`: raised whatever the slot
    /// is playing. The seat's NPC arm stores `-2` into the playing-clip word
    /// before it writes the move and binds (`li v0,-0x2` / `sh v0,0x5e(s5)`
    /// / `jal 0x800204F8` / `sh v1,0x5c(s5)` at `0x801E1A90..0x801E1A9C`), so
    /// the consumer's change test always fails and it re-reads the bank from
    /// the party-bank bit the same op's depth byte just wrote
    /// (`0x8002053C`). The same id can therefore name a different record:
    /// `juui1` `P2[2]` seats Vahn with `CC 09 51 68 4C 04 02`, scene clip `2`
    /// (his flying pose), while he is playing party-bank clip `2`, his
    /// standing idle. A cue gated on the id alone, as
    /// [`Self::carry_npc_run_anim`] gates the ambient walker's unforced
    /// requests, would drop there and leave Vahn standing while Noa and Gala
    /// fly.
    ///
    /// Move `0` stops the clip instead ([`Self::stop_npc_move`]).
    ///
    /// REF: FUN_801DE840 (`0x801E1A8C..0x801E1A9C`), FUN_800204F8
    pub(crate) fn seat_npc_run_anim(&mut self, slot: u8, move_id: u8) {
        if move_id == 0 {
            self.stop_npc_move(slot);
        } else {
            self.npcs.anim_cues.insert(slot, (1, move_id, Vec::new()));
            self.npcs.poked_cues.insert(slot);
            self.npcs.poke_flags.remove(&slot);
        }
    }

    /// A script's move `0` on NPC `slot` (`4C 51 .. 00`, `A2 <id> 00`):
    /// `+0x5E = -2`, `+0x5C = 0`, and the consumer returns at once
    /// (`blez a0,0x80020730` at `0x8002052C`). The clip pointer `+0x4C` and
    /// the cursor `+0x68` keep what they held, so the actor stands on that
    /// one frame until something writes a move. `town0d`'s shop-counter mat
    /// (`P1[38]`, `4C 51 77 4D 00 00` in its spawn prologue) stands on the
    /// header clip `81` at the frame the spawner's `rand()` picked: a save
    /// state there reads `+0x5C = 0`, `+0x5E = -2` and `+0x68 = 0x40`.
    ///
    /// REF: FUN_801DE840 (`0x801E1A8C..0x801E1A9C`), FUN_800204F8
    pub(crate) fn stop_npc_move(&mut self, slot: u8) {
        self.npcs.anim_cues.remove(&slot);
        self.npcs.poked_cues.remove(&slot);
        self.npcs.poke_flags.remove(&slot);
        self.npcs.clip_current.remove(&slot);
        self.hold_npc_clip(slot);
    }

    /// A field-script write of NPC `slot`'s anim slot `+0x5C` - the `4C 51`
    /// run's byte `+4` (`0x801E1A8C`) or a cross-context `A2` ExecMove
    /// (`FUN_80024E08`) - raised as the clip cue and stored into the
    /// slot's scripted-motion VM, whose [`requested_move`] is its copy of
    /// the same word. Retail has one `+0x5C`: the scripted VM `FUN_80038158`
    /// overwrites it only when one of its own ops writes it, and
    /// `FUN_800204F8` binds whatever it holds. Without the store the
    /// ambient pass re-requested the VM's stale copy on its next tick and
    /// took the clip back: `rikuroa`'s post-Caruban beat seats Noa with
    /// `CC 10 51 44 4A 00 18`, retail's `+0x5C` reads `0x18`, and the port
    /// had her back on her tail stream's move `8`.
    ///
    /// [`requested_move`]: legaia_engine_motion_vm::ambient_motion::AmbientMotion::requested_move
    /// REF: FUN_800204F8, FUN_80038158
    pub(crate) fn script_npc_move(&mut self, slot: u8, move_id: u8) {
        if let Some(chan) = self.npcs.ambient.get_mut(&slot) {
            chan.vm.requested_move = (move_id != 0).then_some(move_id);
        }
    }

    /// Step every in-flight field-NPC walk leg one frame through the ported
    /// motion VM, writing each NPC's new position back into
    /// [`crate::world::FieldNpcState::positions`] - so the moving NPC's
    /// ±40-unit collision box ([`Self::field_actor_dir_blocked`]) and its
    /// interact box ([`Self::field_interact_probe_slot`]) follow the live
    /// position, exactly as retail probes the live `+0x14`/`+0x18` rather
    /// than the spawn anchor.
    ///
    /// Every leg here is **scripted**: a cutscene timeline's cross-context
    /// walk or an actor-VM `start_motion`. Each one ends where it lands, and none is gated by
    /// [`crate::world::FieldNpcState::animate`] - a script started it. There
    /// is no `0x4C 0x51` leg: that op is an instant seat wherever it runs,
    /// and a placement's own `0x4C 0x51` ops are instant
    /// story-branch **seats** that the scene-entry pre-run already applied,
    /// and a villager's ambient wandering is its tail-section-1 stream
    /// (`World::tick_field_npc_ambient`), so nothing walks between seats.
    ///
    /// REF: FUN_8003774C
    pub(crate) fn tick_field_npc_motions(&mut self) {
        self.tick_field_npc_face_legs();
        // A walk-to-tile leg moves on the game-frame grid: the `0x47` arm
        // takes `DAT_1F800393` steps of `0x80 / (4 << bits)` a game frame
        // (`FUN_8003774C`, the count read at `0x80037864`), nothing between.
        let grid = self.clock.script_frame_delta();
        if grid == 0 {
            return;
        }
        self.npcs.motions_walked_tick = Some(self.clock.sim_ticks);
        let slots: Vec<u8> = self.npcs.motions.keys().copied().collect();
        for slot in slots {
            self.step_field_npc_motion(slot, grid);
        }
    }

    /// The first step of a walk a record armed on `slot` behind this frame's
    /// [`Self::tick_field_npc_motions`]: the scene host runs a walk-on
    /// record's first slice after the world tick, where retail walks the
    /// placements behind the record on the same frame. `deroa`'s moving block
    /// (flat 15, `C7 0F 3A 66 31`) is `32` units along on the pass that arms
    /// it. A walk armed ahead of the tick is stepped by the tick itself.
    ///
    /// REF: FUN_8002519C, FUN_8003BC08, FUN_8003774C (case 0x47)
    pub(crate) fn step_npc_motion_armed_behind_walk(&mut self, slot: u8) {
        let grid = self.clock.script_frame_delta();
        if grid != 0 && self.npcs.motions_walked_tick == Some(self.clock.sim_ticks) {
            self.step_field_npc_motion(slot, grid);
        }
    }

    /// One game frame of the walk leg on `slot`.
    ///
    /// REF: FUN_8003774C (case 0x47)
    fn step_field_npc_motion(&mut self, slot: u8, grid: u16) {
        let Some(motion) = self.npcs.motions.get_mut(&slot) else {
            return;
        };
        let target = legaia_engine_motion_vm::motion_vm::MotionTarget {
            x: motion.target.0,
            y: 0,
            z: motion.target.1,
            id: 0,
        };
        motion.state.walk_iterations = grid;
        let result = legaia_engine_motion_vm::motion_vm::step(
            &mut motion.state,
            target,
            &FIELD_NPC_MOTION_PROGRAM,
        );
        let pos = (motion.state.world_x, motion.state.world_z);
        // The walker's heading is the one the `0x47` step itself snapped
        // onto the eight-point compass, stored on every frame the leg
        // runs (the tail `0x80037D4C..0x80037DDC`). Gating the copy on
        // the VM's own write leaves a heading some other writer posed
        // standing once the leg is done.
        if motion.state.yaw_written {
            self.npcs.headings.insert(slot, motion.state.yaw as i16);
        }
        self.npcs.positions.insert(slot, pos);
        if result == legaia_engine_motion_vm::motion_vm::StepResult::Done {
            self.npcs.motions.remove(&slot);
        }
    }

    /// Actor-VM glide start (`MotionAt` / `EffectMotion` → `start_motion`,
    /// retail `FUN_800358c0`): record the target on the actor and install a
    /// motion-VM leg gliding the actor's sprite position
    /// (`move_state.world_x` / `world_y`) toward it, stepped once per tick by
    /// [`Self::tick_actor_motions`]. The retail kernel writes the target into
    /// the actor `+0xA`/`+0xC` and its subobj mirrors and clears the `+0x20`
    /// glide cursor; the per-frame glide is the motion-VM pursue step.
    ///
    /// REF: FUN_800358c0
    pub(crate) fn start_actor_motion(&mut self, actor_id: u8, target: ActorVmPosition) {
        let Some(actor) = self.actors.get(actor_id as usize) else {
            return;
        };
        if !actor.active {
            return;
        }
        let (cx, cy) = (actor.move_state.world_x, actor.move_state.world_y);
        self.actors[actor_id as usize].motion_target = Some(target);
        self.move_vm.actor_motions.insert(
            actor_id,
            FieldNpcMotion {
                state: legaia_engine_motion_vm::motion_vm::MotionState {
                    world_x: cx,
                    // The sprite-actor glide runs in the actor VM's packed
                    // (x, y) plane; the motion VM's XZ pursue step maps
                    // y → z here.
                    world_z: cy,
                    speed: FIELD_NPC_MOTION_SPEED,
                    ..Default::default()
                },
                target: (target.x, target.y),
            },
        );
    }

    /// Step every actor-VM glide ([`Self::start_actor_motion`]) one frame
    /// through the motion VM, writing back into the actor's `move_state`.
    /// Finished or stale (despawned-actor) glides are dropped.
    ///
    /// REF: FUN_8003774C
    pub(crate) fn tick_actor_motions(&mut self) {
        if self.move_vm.actor_motions.is_empty() {
            return;
        }
        let slots: Vec<u8> = self.move_vm.actor_motions.keys().copied().collect();
        for slot in slots {
            let alive = self
                .actors
                .get(slot as usize)
                .is_some_and(|actor| actor.active);
            if !alive {
                self.move_vm.actor_motions.remove(&slot);
                continue;
            }
            let Some(motion) = self.move_vm.actor_motions.get_mut(&slot) else {
                continue;
            };
            let target = legaia_engine_motion_vm::motion_vm::MotionTarget {
                x: motion.target.0,
                y: 0,
                z: motion.target.1,
                id: 0,
            };
            let result = legaia_engine_motion_vm::motion_vm::step(
                &mut motion.state,
                target,
                &FIELD_NPC_MOTION_PROGRAM,
            );
            let (nx, ny) = (motion.state.world_x, motion.state.world_z);
            let actor = &mut self.actors[slot as usize];
            actor.move_state.world_x = nx;
            actor.move_state.world_y = ny;
            if result == legaia_engine_motion_vm::motion_vm::StepResult::Done {
                self.move_vm.actor_motions.remove(&slot);
            }
        }
    }
}
