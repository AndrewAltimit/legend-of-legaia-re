//! Per-frame field eases and timers: the text-balloon width, register ramps,
//! the camera offset ease, timer actors and eased moves.

use super::*;

impl World {
    /// Commit a host font measurement of the live `4C E1` balloon's line, so
    /// the record carries the centred `x` retail computes at spawn
    /// (`X = (0x140 - width) >> 1`).
    ///
    /// Retail measures inside `FUN_8003C764` because its font metrics are in
    /// the same address space; the engine's atlas is host-side, so the
    /// measurement arrives from the draw layer instead
    /// (`legaia_engine_ui::text_balloon_text_width`). Idempotent - the width
    /// is committed once per balloon and a later call is ignored, which is
    /// what keeps a host that measures every frame from re-centring a
    /// balloon mid-life.
    ///
    /// Returns the pen to draw at, or `None` when no balloon is live.
    ///
    /// REF: FUN_8003C764 (`0x8003C7C0..0x8003C7DC`, the measure + centre)
    pub fn commit_text_balloon_width(&mut self, text_width_px: i16) -> Option<(i32, i32)> {
        let balloon = self.cutscene.text_balloon.as_mut()?;
        if balloon.x.is_none() {
            balloon.center_with_width(text_width_px);
        }
        balloon.pen()
    }

    /// The pause menu's accept engages the player, and a balloon with no
    /// parent link ends on it.
    ///
    /// Retail's menu-open accept in `FUN_801D01B0` raises the player's engaged
    /// bit (`+0x10 & 0x80000`, the capture in `field-menu/pause-and-status.md`'s *party
    /// readout under the pause wipe*), and the balloon handler's handshake
    /// fast-forwards a balloon with no parent link to its end on that bit
    /// (`FUN_801DA7F0`, `0x801DA838..0x801DA88C`): the place-name banner is
    /// gone from the press on. The engine's per-tick reading of the bit
    /// ([`Self::player_engaged_bit`]) does not cover a pause press, and the menu
    /// suspends the field tick, so the banner stayed up under the wipe and
    /// came back with its remaining frames when the menu closed. A linked
    /// balloon (a script's `4C E1` from the interaction that holds the
    /// engagement) keeps its handshake.
    ///
    /// REF: FUN_801DA7F0
    pub fn end_unlinked_balloon_on_engage(&mut self) {
        if let Some(b) = self.cutscene.text_balloon.as_mut()
            && !b.parent_link
        {
            b.timer = b.total;
            b.drew = false;
        }
    }

    /// The live `4C E1` balloon's raw page bytes while it is past its startup
    /// tick and still running - i.e. exactly the frames retail's handler
    /// reaches `FUN_80036888`. `None` otherwise.
    ///
    /// The startup tick (`timer < 1`) draws nothing in retail and leaves the
    /// timer at `1`, so a host that keys on `text_balloon.is_some()` shows the
    /// balloon one frame early. The handler steps the timer ahead of the draw,
    /// so the last drawn frame's timer already stands at the total
    /// ([`legaia_engine_dialog::text_balloon::TextBalloon::drew`]).
    pub fn text_balloon_drawing(&self) -> Option<&[u8]> {
        let b = self.cutscene.text_balloon.as_ref()?;
        (!b.killed && b.timer > 1 && (b.drew || b.timer < b.total)).then_some(b.text.as_slice())
    }

    /// Run every live camera-register zone ramp (field-VM op `0x43`
    /// sub-3..6) for one frame - the port of `FUN_80037018`'s per-actor tick,
    /// driven off the player's world position.
    ///
    /// Retail runs one of these actors per spawned ramp off the effect-actor
    /// list; the engine holds the records on [`legaia_engine_field::camera_rig::CameraRig::register_ramps`] and
    /// steps them here. What a tick writes lands in
    /// [`legaia_engine_field::camera_rig::CameraRig::registers`], the four field camera-configuration
    /// registers `0x8007B60C`/`B610`/`B614`/`B618`.
    ///
    /// Two retail gates come first, both inside
    /// [`legaia_engine_motion_vm::ambient_motion::zone_ramp_tick`]: the
    /// player-engaged flag (`_DAT_8007C364[+0x10] & 0x80000`, host-substituted
    /// by "a dialog engagement is live", the same substitution the `4C E1`
    /// balloon uses) and the scratch system lock (`_DAT_1F800394 & 0x400`,
    /// which has no engine counterpart and is passed clear).
    ///
    /// Nothing counts down in a zone ramp, so a record never completes - it
    /// tracks the player and runs backwards when he walks back. Retail clears
    /// them on the MAN loader's retire sweep, which is
    /// [`World::man_load_actor_reset`] here. Two arms do drop a record:
    /// an out-of-range destination width (retail sets the actor's own
    /// `+0x10 |= 8` yield bit instead of writing) and a degenerate `z_lo ==
    /// z_hi` window (retail divides by the zero span and executes the MIPS
    /// `break 0x1C00` trap - the port drops the record rather than reproducing
    /// a CPU exception; no on-disc ramp is authored that way).
    ///
    /// REF: FUN_80037018
    pub fn tick_register_ramps(&mut self) {
        if self.camera.register_ramps.is_empty() {
            return;
        }
        let Some(slot) = self.player_actor_slot else {
            return;
        };
        let Some(actor) = self.actors.get(slot as usize) else {
            return;
        };
        let (px, pz) = (actor.move_state.world_x, actor.move_state.world_z);
        let engaged = self.dialogue_owns_input();
        let mut writes: Vec<(legaia_engine_field::register_ramp::RampSlot, i32)> = Vec::new();
        let mut retire: Vec<usize> = Vec::new();
        for (i, ramp) in self.camera.register_ramps.iter().enumerate() {
            match ramp.tick(px, pz, engaged) {
                legaia_engine_motion_vm::ambient_motion::ZoneRampTick::Write { value, .. } => {
                    writes.push((ramp.slot, value));
                }
                legaia_engine_motion_vm::ambient_motion::ZoneRampTick::Retire
                | legaia_engine_motion_vm::ambient_motion::ZoneRampTick::DivideByZero => {
                    retire.push(i)
                }
                legaia_engine_motion_vm::ambient_motion::ZoneRampTick::Idle => {}
            }
        }
        for (slot, value) in writes {
            self.camera.registers.set(slot, value);
        }
        for i in retire.into_iter().rev() {
            self.camera.register_ramps.remove(i);
        }
    }

    /// Run every live **frame-delta timer actor** for one frame: the
    /// cinematic bar envelope, the eased moves, and the floor-height-ladder
    /// oscillators.
    ///
    /// These are the three plain templates in the field overlay's own table
    /// (`0x801F2858` / `0x801F2840` / `0x801F27EC`), and they are one method
    /// because retail runs all three off the same actor list on the same
    /// frame delta - the engine holds each family on its own `World` field
    /// instead of a shared pool, but the cadence has to stay identical or a
    /// wipe and a move spawned by the same script beat would drift apart.
    ///
    /// `frame_delta` is retail's `DAT_1F800393`, the same scalar the physics
    /// and colour-tween passes carry.
    ///
    /// REF: FUN_801DD784, FUN_801DD4C4, FUN_801DA930 (the kernels live in
    /// [`legaia_engine_field::field_actor_timers`])
    /// The player actor's `+0x16` footing height, or `0` when there is no
    /// live player actor. The subtrahend of the camera-offset easing's target.
    pub fn camera_ease_player_footing(&self) -> i16 {
        self.player_actor_slot
            .map(usize::from)
            .filter(|&slot| slot < self.actors.len() && self.actors[slot].active)
            .map_or(0, |slot| self.actors[slot].move_state.world_y)
    }

    /// Hand `_DAT_8007BCAC` ([`legaia_engine_field::camera_rig::CameraRig::offset_ease`])
    /// to the property-ramp pool: from its live value to `end` over `ticks`
    /// frame steps, a word store (`kind 4`).
    ///
    /// REF: FUN_8003C5F0
    pub fn ramp_camera_offset_ease(&mut self, end: i32, ticks: u16) {
        use legaia_engine_motion_vm::ambient_motion::{Ramp, RampKind};
        self.camera.offset_ramps.install(Ramp {
            dest: legaia_engine_field::camera_rig::CAMERA_OFFSET_RAMP_EASE,
            owner: 0,
            start: self.camera.offset_ease,
            end,
            total: i32::from(ticks),
            remaining: i32::from(ticks),
            kind: RampKind::U32,
        });
    }

    /// Hand scene control `+0x4A` ([`legaia_engine_field::camera_rig::CameraRig::scene_offset`])
    /// to the property-ramp pool: from its live value to `end` over `ticks`
    /// frame steps, a halfword store (`kind 2`).
    ///
    /// REF: FUN_8003C5F0
    pub fn ramp_camera_scene_offset(&mut self, end: i16, ticks: u16) {
        use legaia_engine_motion_vm::ambient_motion::{Ramp, RampKind};
        self.camera.offset_ramps.install(Ramp {
            dest: legaia_engine_field::camera_rig::CAMERA_OFFSET_RAMP_SCENE,
            owner: 0,
            start: i32::from(self.camera.scene_offset),
            end: i32::from(end),
            total: i32::from(ticks),
            remaining: i32::from(ticks),
            kind: RampKind::U16,
        });
    }

    /// One frame of the camera vertical-offset easing.
    ///
    /// REF: FUN_801DA390 - this is the per-frame call site retail runs off the
    /// field frame pump; the ported kernel is
    /// [`legaia_engine_field::camera_ease::ease_camera_offset`], which carries the tag.
    ///
    /// Supplies the kernel's six actor-side inputs from the engine's own
    /// player actor. Two of them stand in for retail slots the engine does not
    /// carry: `+0x1E` / `+0x20` become the previous pass's `(world_y,
    /// world_z)`, so the settle test still answers "has the actor stopped
    /// moving in Y and Z". The pad word is [`legaia_engine_system::story_flag_state::StoryFlagState::story_flags`] - the same
    /// `_DAT_1F800394` scratchpad word retail reads the input lock and the
    /// fast-arm bit out of - and `_DAT_8007B850` is the held pad in retail's
    /// packed layout, whose d-pad nibble the fast arm tests.
    ///
    /// The result is observable engine state, not a camera input:
    /// [`crate::world::camera_world`] still drives the rendered view from its float
    /// controller, and choosing between them is a fidelity-mode decision.
    /// The player's footing `+0x16` and `+0x18`, as the offset ease reads
    /// them; `None` with no live player.
    pub(crate) fn player_footing_yz(&self) -> Option<(i16, i16)> {
        let slot = usize::from(self.player_actor_slot?);
        let a = self.actors.get(slot).filter(|a| a.active)?;
        Some((a.move_state.world_y, a.move_state.world_z))
    }

    /// The player's `+0x1E` / `+0x20` for the next pass's offset ease: the
    /// footing as this pass's records left it.
    pub(crate) fn keep_ease_footing(&mut self) {
        if matches!(
            self.mode,
            legaia_engine_mode::mode::SceneMode::Field
                | legaia_engine_mode::mode::SceneMode::WorldMap
        ) && self.clock.game_tick_fired
            && let Some(top) = self.player_footing_yz()
        {
            self.camera.ease_prev_yz = Some(top);
        }
    }

    /// Note where the frame found the player, for the party readout's
    /// stationary compare ([`crate::world::FieldLocomotion::player_pos_at_readout`]).
    /// A move made later in the frame, by the pad or by a record, reads as a
    /// move on the next one.
    ///
    /// REF: FUN_801D0D38, FUN_801D1344 (`0x801D1660`)
    pub(crate) fn keep_readout_pos(&mut self) {
        if self.clock.game_tick_fired || !self.clock.game_tick_live {
            self.locomotion.player_pos_at_readout = self
                .player_actor_slot
                .and_then(|s| self.actors.get(usize::from(s)))
                .map(|a| (a.move_state.world_x, a.move_state.world_z));
        }
    }

    pub fn tick_camera_offset_ease(&mut self) {
        let (y, z) = match self
            .player_actor_slot
            .map(usize::from)
            .filter(|&slot| slot < self.actors.len() && self.actors[slot].active)
        {
            Some(slot) => {
                let ms = &self.actors[slot].move_state;
                (ms.world_y, ms.world_z)
            }
            None => {
                self.camera.ease_prev_yz = None;
                return;
            }
        };
        // The player a field entry allocates stands at height `0` until his
        // first settle, so an arrival on raised ground opens with a step off
        // the gap: `concnow`, floor `-256`, reads `12` on its first pass and
        // `map01`, floor `-48`, `3`. A fight's return is the same entry.
        let (prev_y, prev_z) = self.camera.ease_prev_yz.unwrap_or((0, z));
        self.camera.offset_ease = legaia_engine_field::camera_ease::ease_camera_offset(
            legaia_engine_field::camera_ease::CameraEaseInput {
                pad: self.flags.story_flags,
                scene_target: self.camera.scene_offset as u16,
                player_footing: y as u16,
                footing_settled: prev_y,
                z,
                z_target: prev_z,
                // `_DAT_8007B850`, the held pad word: with scratchpad bit 17
                // raised (`2E 11`, the Sol Tower scenes and `jouinc`) a held
                // direction pins the step at twelve a pass, where a standing
                // or level-walking player otherwise creeps one.
                fast_flags: u32::from(legaia_engine_field::world_map_panel_host::packed_pad(
                    self.input.pad(),
                )),
                current: self.camera.offset_ease,
            },
        );
        // In the field and on the overworld the copy is the pass tail's
        // (`World::tick`).
        if !matches!(
            self.mode,
            legaia_engine_mode::mode::SceneMode::Field
                | legaia_engine_mode::mode::SceneMode::WorldMap
        ) {
            self.camera.ease_prev_yz = Some((y, z));
        }
    }

    /// The bars, eased moves and floor oscillators of a retail-paced pass,
    /// each stepped by the frame's step byte.
    ///
    /// Their nodes stand on list `0` behind the player's, the system
    /// channel's and the records', and a spawner links a new one at the tail:
    /// the player settles onto the rungs of the pass before, and a node a
    /// script makes takes its first step on the pass that made it. The step
    /// byte is the last frame's length, so an arrival's first pass steps the
    /// departing scene's (`concnow` opens with its four rungs three steps
    /// along).
    ///
    /// REF: FUN_8002519C, FUN_801DA930, FUN_801DDE34
    pub(crate) fn step_owed_timer_pass(&mut self) {
        if std::mem::take(&mut self.cutscene.timer_pass_owed) {
            self.step_timer_nodes(self.clock.frame_step.max(1));
        }
    }

    /// One vsync of the timer nodes and of the pools beside them.
    pub fn tick_field_timer_actors(&mut self, frame_delta: u8) {
        self.step_timer_nodes(frame_delta);
        self.tick_ladder_pools();
    }

    /// The bars, the eased moves and the floor oscillators.
    fn step_timer_nodes(&mut self, frame_delta: u8) {
        // The bar envelope. It retires itself at phase 3, and the published
        // height is what both hosts' screen-prim pass reads.
        if let Some(bars) = self.presentation.cinematic_bars.as_mut() {
            self.presentation.cinematic_bar = bars.step(frame_delta);
            if bars.retired {
                self.presentation.cinematic_bars = None;
                self.presentation.cinematic_bar = 0;
            }
        } else {
            self.presentation.cinematic_bar = 0;
        }

        // The eased moves. Retail writes the target's `+0x14/+0x16/+0x18`
        // straight through the back-link; the engine writes the same triple
        // wherever that target lives.
        if !self.field_vm.eased_moves.is_empty() {
            let mut records = std::mem::take(&mut self.field_vm.eased_moves);
            for rec in records.iter_mut() {
                let frame = rec.ease.step(frame_delta, rec.target_flags);
                self.apply_eased_move(rec.target, &frame);
            }
            records.retain(|r| !r.ease.retired);
            // A spawn that landed during this pass appended to the (empty)
            // live list, so splice rather than overwrite.
            records.append(&mut self.field_vm.eased_moves);
            self.field_vm.eased_moves = records;
            // Drop the `+0x8E` latch once the last mirrored player move has
            // retired. Retail's byte is sticky and its reader gates on the
            // actor flag `+0x10 & 0x20000000` instead, which a script clears.
            // The eased move's latch stays scoped to the move: the script-held
            // height (the bit with `World::locomotion.player_8e`) is the
            // height arm's other input and outlives it on its own terms, so a
            // sticky copy here would only re-pin the move's last Y. The armed
            // window is otherwise identical: every frame of the move.
            if !self
                .field_vm
                .eased_moves
                .iter()
                .any(|r| matches!(r.target, crate::world::EasedMoveTarget::Player))
            {
                self.locomotion.eased_mirror_y = None;
            }
        }

        // The floor-height ladder. Each record owns one rung; a rung index
        // past the LUT is retail writing off the end of a 16-entry array,
        // which the port declines to do.
        if !self.terrain.floor_tier_bobs.is_empty() {
            let mut bobs = std::mem::take(&mut self.terrain.floor_tier_bobs);
            crate::world::step_floor_ladder(
                &mut bobs,
                &mut self.terrain.floor_height_lut,
                frame_delta,
            );
            bobs.append(&mut self.terrain.floor_tier_bobs);
            self.terrain.floor_tier_bobs = bobs;
        }
    }

    /// The ramp pool's rungs and camera offsets, and a pack map's living
    /// ground. The pool's node stands ahead of the system channel's, so these
    /// run ahead of the frame's scripts whichever walk is on.
    pub(crate) fn tick_ladder_pools(&mut self) {
        // Move-VM sub-op `0x29` ramps on the same ladder, through the SCUS
        // property-ramp pool (`FUN_80036D80`). A rung past the LUT is
        // retail writing off the end of the array, which the port declines.
        // The pool's step (`World::ramp_pool_step`), not the timer actors'
        // delta. This runs ahead of the frame's scripts, so a script's
        // install takes its first step on the next game frame unheld.
        let pool_step = self.ramp_pool_step();
        if pool_step > 0 && self.terrain.floor_ladder_ramps.active() != 0 {
            for w in self.terrain.floor_ladder_ramps.tick(pool_step) {
                if let Some(rung) = self.terrain.floor_height_lut.get_mut(w.dest as usize) {
                    *rung = w.value as i16;
                }
            }
        }

        // Op `4C 49`'s timed camera-offset stores, on the same pool.
        if pool_step > 0 && self.camera.offset_ramps.active() != 0 {
            for w in self.camera.offset_ramps.tick(pool_step) {
                match w.dest {
                    legaia_engine_field::camera_rig::CAMERA_OFFSET_RAMP_EASE => {
                        self.camera.offset_ease = w.value;
                    }
                    _ => self.camera.scene_offset = w.value as i16,
                }
            }
        }

        // A pack map's living ground: its rungs swing on the same ladder,
        // one wave per motion (`legaia_expansion_format::ground_motion`).
        // No map, no motion, no write.
        if let Some(map) = self.expansion.map.as_ref() {
            for (rung, h) in map.ground_motion_ladder(self.frame) {
                if let Some(slot) = self.terrain.floor_height_lut.get_mut(rung) {
                    *slot = h;
                }
            }
        }
    }

    /// Write one eased-move frame through its `+0x90` back-link.
    ///
    /// The engine's two addressable targets are the player's pool slot and a
    /// scene NPC placement, which is exactly the pair the neighbouring
    /// `move_to` host resolves - see [`crate::world::EasedMoveTarget`].
    ///
    /// The `+0x8E` **inverted-Y mirror** is published too, into
    /// [`crate::world::FieldLocomotion::eased_mirror_y`]. It used to be dropped
    /// here for want of a consumer; the consumer is retail's own, and it was
    /// mis-read rather than missing. `FUN_8003BC08`'s height arm tests the
    /// same `0x20000000` flag before either of its ground-height arms
    /// (`0x8003BC4C..0x8003BC64`) and writes `-(+0x8E)` into the actor's
    /// `+0x16`, which is the Y **position** the eased move itself writes - so
    /// the mirror is a hold: it re-asserts the scripted Y against the
    /// per-frame floor follow. The engine's two height controllers
    /// (`World::locomotion.vertical_settle` and `World::locomotion.follow_terrain_height`)
    /// are the ports of that routine's other two arms and both stand down
    /// while the latch is armed.
    ///
    /// Only the player half is published. A scene NPC placement has no
    /// per-frame height controller in this engine (its Y is baked at scene
    /// build by [`legaia_scene_formats::field_objects::Placement::world_y`]), so a
    /// mirror on one would be a write with no reader - the same reason the
    /// whole field was withheld before, now true of one target instead of
    /// both.
    fn apply_eased_move(
        &mut self,
        target: crate::world::EasedMoveTarget,
        frame: &legaia_engine_field::field_actor_timers::EasedMoveFrame,
    ) {
        match target {
            crate::world::EasedMoveTarget::Player => {
                // Published whether or not a seat resolves: the latch is a
                // property of the move, and retail's store goes through the
                // back-link ahead of anything that reads the seat.
                self.locomotion.eased_mirror_y = frame.mirror_y;
                let Some(slot) = self.player_actor_slot else {
                    return;
                };
                let Some(actor) = self.actors.get_mut(slot as usize) else {
                    return;
                };
                if let Some(x) = frame.axis[0] {
                    actor.move_state.world_x = x;
                    actor.physics.world_x = x;
                }
                if let Some(y) = frame.axis[1] {
                    actor.physics.world_y = y;
                }
                if let Some(z) = frame.axis[2] {
                    actor.move_state.world_z = z;
                    actor.physics.world_z = z;
                }
                if let Some(x) = frame.axis[0] {
                    self.field_ctx.world_x = x as u16;
                }
                if let Some(z) = frame.axis[2] {
                    self.field_ctx.world_z = z as u16;
                }
            }
            crate::world::EasedMoveTarget::Placement(slot) => {
                let cur = self.npcs.positions.get(&slot).copied();
                let (mut x, mut z) = cur.unwrap_or((0, 0));
                if let Some(nx) = frame.axis[0] {
                    x = nx;
                }
                if let Some(nz) = frame.axis[2] {
                    z = nz;
                }
                self.npcs.positions.insert(slot, (x, z));
            }
        }
    }
}
