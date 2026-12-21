//! The capture directors' host half: the live inputs they read beside the
//! seats, and their stores into the caster and victim seats.

use super::*;

impl World {
    /// PROT 0961's seat line-up on its arm 0 pass and the restore on its
    /// `0xFF` arm's, ahead of the arm's camera, which frames the lined-up
    /// caster ([`legaia_engine_cast::cast_module_camera::dead_end_crisis_line_up`]).
    /// Retail walks `actor_table[0..4]`; an empty party seat has no engine
    /// slot and is skipped. The poses saved are the engine's live trio and
    /// facing.
    pub(in crate::world::battle::cast_band) fn dead_end_crisis_seats(&mut self, phase: u8) {
        use legaia_engine_cast::cast_module_camera as cam;
        const N: usize = cam::DEAD_END_CRISIS_LINE_UP_SEATS;
        let map = self.cast_seat_map();
        let slots: [Option<usize>; N] = std::array::from_fn(|s| {
            map.engine(s as u8)
                .map(usize::from)
                .filter(|&e| e < self.actors.len())
        });
        if phase == cam::DEAD_END_CRISIS_LINE_UP_ARM {
            let mut poses = [cam::LineUpPose::default(); N];
            for (p, e) in poses.iter_mut().zip(slots) {
                if let Some(a) = e.map(|e| &self.actors[e]) {
                    let m = &a.move_state;
                    p.pos = [m.world_x, m.world_y, m.world_z, 0];
                    p.facing = a.battle.facing_angle;
                }
            }
            // The one-monster row of the seat table at `0x80077628`.
            let row_x = std::array::from_fn(|s| {
                legaia_engine_battle::battle_seats::monster_seat(1, s, false).x
            });
            let saved = cam::dead_end_crisis_line_up(&mut poses, row_x);
            self.casting.module_saved_poses.clear();
            for ((p, s), e) in poses.iter().zip(&saved).zip(slots) {
                let Some(e) = e else { continue };
                self.casting
                    .module_saved_poses
                    .push((e, [s.pos[0], s.pos[1], s.pos[2]], s.facing));
                Self::stand_battle_seat(&mut self.actors[e], p.pos[0], p.pos[2], p.facing);
            }
        } else if phase == cam::DEAD_END_CRISIS_RESTORE_ARM {
            let held = std::mem::take(&mut self.casting.module_saved_poses);
            let mut seats = [cam::LineUpPose::default(); N];
            let mut saved = [cam::LineUpPose::default(); N];
            for (i, &(e, pos, facing)) in held.iter().take(N).enumerate() {
                if let Some(a) = self.actors.get(e) {
                    let m = &a.move_state;
                    seats[i].pos = [m.world_x, m.world_y, m.world_z, 0];
                    seats[i].facing = a.battle.facing_angle;
                }
                saved[i].pos = [pos[0], pos[1], pos[2], 0];
                saved[i].facing = facing;
            }
            cam::dead_end_crisis_restore(&mut seats, &saved);
            for (i, &(e, _, _)) in held.iter().take(N).enumerate() {
                if let Some(a) = self.actors.get_mut(e) {
                    let p = seats[i];
                    a.move_state.world_y = p.pos[1];
                    Self::stand_battle_seat(a, p.pos[0], p.pos[2], p.facing);
                }
            }
        }
    }

    /// Stand an actor's live pair on `(x, z)` facing `facing`. PROT 0961
    /// stores no body pair (no `+0x3C` / `+0x40` store in the body), so a
    /// range read before the seat's next drawn frame reads the pair it last
    /// drew with, as [`Self::line_up_party_for_sweep`]'s seats do.
    fn stand_battle_seat(a: &mut crate::world::Actor, x: i16, z: i16, facing: u16) {
        a.move_state.world_x = x;
        a.move_state.world_z = z;
        a.battle.facing_angle = facing;
    }

    /// Seat `slot`'s display trio `+0x3C..+0x40` and heading `+0x46`, as a
    /// module arm reads the body where its walk reads the live pair.
    pub(in crate::world::battle::cast_band) fn module_body_seat(
        &self,
        slot: u8,
    ) -> Option<legaia_engine_cast::cast_module_camera::ModuleSeat> {
        let p = self.battle_display_trio(usize::from(slot))?;
        Some(legaia_engine_cast::cast_module_camera::ModuleSeat {
            x: p[0] as i16,
            y: p[1] as i16,
            z: p[2] as i16,
            facing: self.actors.get(usize::from(slot))?.battle.facing_angle & 0xFFF,
        })
    }

    /// Fill the capture director inputs of `st` that the seats do not carry:
    /// both bodies' display trios, the lead party member's roster id
    /// `0x8007BD10[0]`, the frame step and whether this tick opens a battle
    /// frame.
    pub(in crate::world::battle::cast_band) fn feed_capture_cam(
        &mut self,
        caster_slot: u8,
        victim_slot: u8,
        st: &mut legaia_engine_cast::cast_module_camera::ModuleCamState,
    ) {
        st.caster_body = self.module_body_seat(caster_slot);
        st.victim_body = self.module_body_seat(victim_slot);
        st.lead_roster = (self.party_roster_slot(0) + 1) as u8;
        // The victim's `+0x1D9` back on idle (or a downed seat on clip `8`),
        // the poll a body's settle arm makes (PROT 0962 `0xA2` arm 4).
        st.victim_settled = self.capture_victim_settled(victim_slot);
        let v = self.cast_view(victim_slot);
        st.victim_on_gate_clip = v.playing_anim == v.reaction_gate;
        st.victim_on_knockdown_clip = v.playing_anim == v.knockdown_anim;
        st.caster_in_reach = self.battle_range_metric(caster_slot, victim_slot) == 0;
        st.party_settled = self.capture_party_settled();
        st.target_unsettled = !self.capture_target_settled(caster_slot);
        // The caster's clip state, for the bodies that wait on it.
        let caster = self
            .actors
            .get(usize::from(caster_slot))
            .filter(|a| a.battle_action_clips.is_some());
        st.caster_clip = caster.map(|_| self.cast_view(caster_slot).playing_anim);
        st.caster_frame = caster
            .and_then(|a| a.battle_animation.as_ref())
            .map(|p| p.cursor_sixteenths());
        // `+0x21B`, the committed entry's loop count less the cycles run
        // (the player's `+0x176 >> 4` mirror).
        st.caster_loops = caster
            .and_then(|a| a.battle_animation.as_ref())
            .map(|p| p.loop_cycles_remaining());
        st.frame_step = self.battle_frame_step().max(1);
        let frame = self.clock.display_frames;
        st.opens_pass = self.battle.frame_clock.ticks_into_frame(frame) == 0
            && self.casting.capture_pass_mark != Some(frame);
        if st.opens_pass {
            self.casting.capture_pass_mark = Some(frame);
        }
    }

    /// Whether every party seat has settled, as PROT 0965's arm `0x0C` walks
    /// the `ctx[+0]` party seats once its word runs out
    /// (`0x801F797C..0x801F79F4`): a live seat idle (`+0x1D9 == 0`), a downed
    /// one on the down clip `8`. Doomsday's target shape `0x66` makes the
    /// caster's code the party's `8` (`0x801EA5D4` / `0x801EA934`), so its
    /// single-seat walk (`0x801F7930..0x801F7978`) never runs.
    ///
    /// PORT: FUN_801F69D8 (PROT 0965; arm 0x0C's party settle walk, 0x801F797C..0x801F79F4)
    pub(in crate::world) fn capture_party_settled(&self) -> bool {
        (0..usize::from(self.party.party_count)).all(|s| self.chain_seat_settled(s, false))
    }

    /// Whether the seats the caster's target code names have settled, as
    /// PROT 0956's `0x71` arm 3 walks them (`0x801F7C2C..0x801F7DA4`,
    /// [`legaia_engine_cast::cast_module_camera::ModuleCamState::target_unsettled`]):
    /// a party seat idle, or on clip `8` once down; a monster seat idle, or
    /// faded out (`+0x04` zero) once dead. A code below `8` names one seat
    /// (`sltiu s1,s7,8` at `0x801F72F0`), `8` the `ctx[+0]` party seats and
    /// any other the `ctx[+1]` monster seats from seat `3`
    /// (`0x801F7D2C..0x801F7D3C`): the summon seat and any host-side extra
    /// past the seated row are not walked.
    ///
    /// PORT: overlay_cast_water_hazard_0956_801f7298 (PROT 0956; the settle walk 0x801F7C2C..0x801F7DA4)
    /// The victim's settle as the cast's body polls it
    /// ([`legaia_engine_cast::cast_module_camera::capture_victim_settle`]).
    ///
    /// PORT: overlay_cast_blade_breath_0962_801f6d54 (PROT 0962 `0xA4`; arm 4's poll on either rest clip, `0x801F7440..0x801F7454`)
    pub(in crate::world) fn capture_victim_settled(&self, victim_slot: u8) -> bool {
        let body = self.casting.capture_spell.and_then(|spell| {
            let entry = self.cast_module_for(spell)?;
            Some((
                entry,
                legaia_engine_cast::cast_module_ticks::capture_tick_body(entry, spell),
            ))
        });
        match body {
            Some((entry, body)) => self.capture_victim_settled_for(entry, body, victim_slot),
            None => self.chain_seat_settled(usize::from(victim_slot), false),
        }
    }

    fn capture_victim_settled_for(&self, entry: u32, body: Option<u32>, victim_slot: u8) -> bool {
        use legaia_engine_cast::cast_module_camera::{CaptureVictimSettle, capture_victim_settle};
        let slot = usize::from(victim_slot);
        match capture_victim_settle(entry, body) {
            CaptureVictimSettle::EitherRestClip => self.chain_seat_on_rest_clip(slot),
            CaptureVictimSettle::Rest => self.chain_seat_settled(slot, false),
            CaptureVictimSettle::RestOrFaded => self.chain_seat_settled(slot, true),
            CaptureVictimSettle::PartyRestMonsterFaded => {
                // A monster seat down: the word alone, under the hide or the
                // defeat fade that walks it out (the engine's resting word `0`
                // is the neutral one, so a zero under a lowered flag is lit).
                // PORT: overlay_cast_white_shield_0955_801f767c (PROT 0955; Terror Scream arm 4's settle, 0x801F7EB0..0x801F7F18)
                match self.actors.get(slot) {
                    Some(a) if slot >= usize::from(self.party.party_count) && a.battle.hp == 0 => {
                        !a.active
                            || (a.battle.render_flag != 0
                                && a.battle.render_color & 0x00FF_FFFF == 0)
                    }
                    _ => self.chain_seat_settled(slot, false),
                }
            }
        }
    }

    pub(in crate::world) fn capture_target_settled(&self, caster_slot: u8) -> bool {
        let map = self.cast_seat_map();
        let ctx = self.cast_module_ctx();
        let monster = |slot: usize| match self.actors.get(slot) {
            Some(a) if a.battle.hp == 0 => a.battle.render_color == 0 || !a.active,
            _ => self.chain_seat_settled(slot, false),
        };
        let code = self.cast_view(caster_slot).target_code;
        let first = legaia_engine_cast::cast_module_ticks::FIRST_MONSTER_SEAT;
        match code {
            0..=2 => map
                .engine(code)
                .is_none_or(|e| self.chain_seat_settled(usize::from(e), false)),
            3..=7 => map.engine(code).is_none_or(|e| monster(usize::from(e))),
            8 => (0..usize::from(ctx.party_count)).all(|s| self.chain_seat_settled(s, false)),
            _ => (first..first + ctx.monster_count)
                .filter_map(|r| map.engine(r))
                .all(|e| monster(usize::from(e))),
        }
    }

    /// A module's store into a monster caster's size class and body radius
    /// ([`legaia_engine_cast::cast_module_camera::CaptureCamArm::caster_reach`]).
    pub(in crate::world::battle::cast_band) fn store_caster_reach(
        &mut self,
        caster: u8,
        (size, radius): (u8, i16),
    ) {
        if caster < self.party.party_count {
            return;
        }
        if let Some(s) = self.casting.size_class_stores.get_mut(usize::from(caster)) {
            *s = Some(size);
        }
        if let Some(a) = self.actors.get_mut(usize::from(caster)) {
            a.battle.render_radius = Some(radius);
        }
    }

    /// A module's store into a monster caster's body radius alone
    /// ([`legaia_engine_cast::cast_module_camera::CaptureCamArm::caster_radius`]);
    /// `None` puts it back on the seat's size class
    /// ([`legaia_engine_cast::cast_module_camera::CaptureCamArm::caster_radius_restore`]).
    pub(in crate::world::battle::cast_band) fn store_caster_radius(
        &mut self,
        caster: u8,
        radius: Option<i16>,
    ) {
        if caster < self.party.party_count {
            return;
        }
        if let Some(a) = self.actors.get_mut(usize::from(caster)) {
            a.battle.render_radius = radius;
        }
    }

    /// A module's stores into the loop-window bytes `+0x84..+0x86` of a
    /// monster caster's action entry `clip`
    /// ([`legaia_engine_cast::cast_module_camera::CaptureCamArm::caster_clip_window`]).
    /// Retail edits the entry the archive holds, so every later commit of the
    /// clip seeds from the new bytes; the actor's own bank stands for it.
    pub(in crate::world::battle::cast_band) fn write_clip_loop_window(
        &mut self,
        caster: u8,
        clip: u8,
        window: [u8; 3],
    ) {
        use legaia_actor_formats::monster_archive::ENTRY_LOOP_WINDOW_OFFSET as AT;
        if caster < self.party.party_count {
            return;
        }
        if let Some(entry) = self
            .actors
            .get_mut(usize::from(caster))
            .and_then(|a| a.battle_action_clips.as_mut())
            .and_then(|clips| std::sync::Arc::make_mut(clips).get_mut(usize::from(clip)))
            .and_then(Option::as_mut)
            && let Some(bytes) = entry.effect_script.get_mut(AT..AT + 3)
        {
            bytes.copy_from_slice(&window);
        }
    }

    /// A module's stores into the bounds `+0x85` / `+0x86` of a monster
    /// caster's action entry `clip`, the loop count `+0x84` kept
    /// ([`legaia_engine_cast::cast_module_camera::CaptureCamArm::caster_clip_bounds`]).
    pub(in crate::world::battle::cast_band) fn write_clip_loop_bounds(
        &mut self,
        caster: u8,
        clip: u8,
        bounds: [u8; 2],
    ) {
        use legaia_actor_formats::monster_archive::ENTRY_LOOP_WINDOW_OFFSET as AT;
        if caster < self.party.party_count {
            return;
        }
        let Some(a) = self.actors.get_mut(usize::from(caster)) else {
            return;
        };
        if let Some(entry) = a
            .battle_action_clips
            .as_mut()
            .and_then(|clips| std::sync::Arc::make_mut(clips).get_mut(usize::from(clip)))
            .and_then(Option::as_mut)
            && let Some(bytes) = entry.effect_script.get_mut(AT + 1..AT + 3)
        {
            bytes.copy_from_slice(&bounds);
        }
        // The window test reads the committed entry on every tick
        // (`FUN_80047430`), so a clip already playing loops on the new bounds
        // at once.
        if a.battle.current_anim == clip
            && let Some(p) = a.battle_animation.as_mut()
        {
            p.set_loop_frames(bounds[0], bounds[1]);
        }
    }

    /// A module's store into the root speed `+0x0C` of a monster caster's
    /// action entry `clip`
    /// ([`legaia_engine_cast::cast_module_camera::CaptureCamArm::caster_clip_speed`]).
    /// Retail edits the archive's entry, and the root-motion term reads the
    /// committed entry every tick (`lh v0,0xc(s3)` at `0x80047D34`), so a
    /// clip already playing changes speed at once: the playing player takes
    /// the value beside the bank.
    pub(in crate::world::battle::cast_band) fn write_clip_root_speed(
        &mut self,
        caster: u8,
        clip: u8,
        speed: i16,
    ) {
        use legaia_actor_formats::monster_archive::ENTRY_ROOT_SPEED_OFFSET as AT;
        if caster < self.party.party_count {
            return;
        }
        let Some(a) = self.actors.get_mut(usize::from(caster)) else {
            return;
        };
        if let Some(entry) = a
            .battle_action_clips
            .as_mut()
            .and_then(|clips| std::sync::Arc::make_mut(clips).get_mut(usize::from(clip)))
            .and_then(Option::as_mut)
            && let Some(bytes) = entry.effect_script.get_mut(AT..AT + 2)
        {
            bytes.copy_from_slice(&speed.to_le_bytes());
        }
        if a.battle.current_anim == clip
            && let Some(p) = a.battle_animation.as_mut()
        {
            p.set_root_speed(speed);
        }
    }

    /// The root speed `+0x0C` of seat `slot`'s action entry `clip`, as a
    /// module's `lhu v0,0xc(..)` reads it back before an add.
    pub(in crate::world::battle::cast_band) fn clip_root_speed(&self, slot: u8, clip: u8) -> i16 {
        use legaia_actor_formats::monster_archive::ENTRY_ROOT_SPEED_OFFSET as AT;
        let Some(a) = self.actors.get(usize::from(slot)) else {
            return 0;
        };
        if a.battle.current_anim == clip
            && let Some(p) = a.battle_animation.as_ref()
        {
            return p.root_speed();
        }
        a.battle_action_clips
            .as_ref()
            .and_then(|clips| clips.get(usize::from(clip)))
            .and_then(Option::as_ref)
            .and_then(|entry| entry.effect_script.get(AT..AT + 2))
            .map_or(0, |b| i16::from_le_bytes([b[0], b[1]]))
    }

    /// A module's store into the solo byte `+0x87` of seat `slot`'s action
    /// entry `clip` (PROT 0910's arm 7 on the creature). The anim tick reads
    /// the playing entry's byte every tick for the history ring
    /// (`0x80048044..0x80048060`) and the clip commit reads it on each
    /// commit (`FUN_8004E13C`), so both copies take it.
    pub(in crate::world::battle::cast_band) fn write_clip_solo_flag(
        &mut self,
        slot: u8,
        clip: u8,
        flag: u8,
    ) {
        use legaia_actor_formats::monster_archive::ENTRY_SOLO_FLAG_OFFSET as AT;
        let Some(a) = self.actors.get_mut(usize::from(slot)) else {
            return;
        };
        if let Some(byte) = a
            .battle_action_clips
            .as_mut()
            .and_then(|clips| std::sync::Arc::make_mut(clips).get_mut(usize::from(clip)))
            .and_then(Option::as_mut)
            .and_then(|entry| entry.effect_script.get_mut(AT))
        {
            *byte = flag;
        }
        if a.battle.current_anim == clip
            && let Some(p) = a.battle_animation.as_mut()
        {
            p.set_solo_flag(flag);
        }
    }

    /// The every-pass move in a held arm's seat write - `(slot, dz, dy)` -
    /// that the rest of a handing-over pass repeats (`World::module_pass`):
    /// only a write that stores no position of its own.
    pub(in crate::world::battle::cast_band) fn seat_move_of(
        slot: u8,
        w: &legaia_engine_cast::cast_module_camera::CaptureSeatWrite,
    ) -> Option<(u8, i16, i16)> {
        let dz = if w.z.is_none() { w.dz } else { 0 };
        let dy = if w.y.is_none() { w.dy } else { 0 };
        (dz != 0 || dy != 0).then_some((slot, dz, dy))
    }

    /// The every-pass walk in a held arm's part write - `(records, dx, dy)` -
    /// that the rest of a handing-over pass repeats (`World::module_pass`):
    /// only the axes the write stores no position of.
    pub(in crate::world::battle::cast_band) fn part_move_of(
        w: &legaia_engine_cast::cast_module_camera::CapturePartWrite,
    ) -> Option<(&'static [u32], i16, i16)> {
        let dx = if w.x.is_none() { w.dx } else { 0 };
        let dy = if w.y.is_none() { w.dy } else { 0 };
        (dx != 0 || dy != 0).then_some((w.records, dx, dy))
    }

    /// Walk the summon parts `records` names by `(dx, dy)` once, as a capture
    /// arm's part write does.
    pub(in crate::world::battle) fn walk_module_parts(
        &mut self,
        records: &[u32],
        dx: i16,
        dy: i16,
    ) {
        let Some(scene) = self.casting.active_summon.as_mut() else {
            return;
        };
        for part in scene
            .parts
            .iter_mut()
            .filter(|p| !p.finished && p.tag.is_some_and(|t| records.contains(&t)))
        {
            let x = part.state.world_x.wrapping_add(dx);
            let y = part.state.world_y.wrapping_add(dy);
            part.poke(0x14, x as u16);
            part.poke(0x16, y as u16);
        }
    }

    /// Repeat arm `phase`'s every-pass seat moves and focus drift, as its
    /// last held tick made them, for the `ticks` of the pass it handed over
    /// on that the port does not run (`World::module_pass`, beside the camera
    /// drift it repeats). Retail's passing pass moves the whole step ahead of
    /// the arm's gate.
    pub(in crate::world::battle) fn repeat_module_seat_moves(&mut self, phase: u8, ticks: u8) {
        let Some(moves) = self.casting.module_held_moves.take() else {
            return;
        };
        if moves.phase != phase {
            return;
        }
        for _ in 0..ticks {
            for &(slot, dz, dy) in moves.seats.iter().flatten() {
                self.apply_capture_seat_writes(
                    slot,
                    legaia_engine_cast::cast_module_camera::CaptureSeatWrite {
                        dz,
                        dy,
                        ..Default::default()
                    },
                );
            }
            if moves.focus_z != 0
                && let Some(cam) = self.battle.camera.as_mut()
            {
                cam.drift_module_focus_z(moves.focus_z);
            }
            // The part walk too: Dark Typhoon's arm 3 sinks the vortex
            // `-12 * step` a pass ahead of its gate (`0x801F71C0..
            // 0x801F721C`); stopped on the handing tick it parked a tick's
            // `12` short of retail's `-0x300`, and the swirl stood `0.4` px
            // low for the rest of the cast.
            if let Some((records, dx, dy)) = moves.parts {
                self.walk_module_parts(records, dx, dy);
            }
        }
    }

    /// Apply one capture arm's stores into battle seat `slot`
    /// ([`legaia_engine_cast::cast_module_camera::CaptureSeatWrite`]): the
    /// live pair (the body pair stays for the seat's next drawn frame), the
    /// height, the heading, the colour word, the render flag, the anim rate
    /// and the clip cursor.
    pub(in crate::world::battle::cast_band) fn apply_capture_seat_writes(
        &mut self,
        slot: u8,
        w: legaia_engine_cast::cast_module_camera::CaptureSeatWrite,
    ) {
        if w.is_empty() {
            return;
        }
        // Retail plays a reaction on the seat's one clip channel, so an idle
        // staged with the bump cuts it as it cuts any other clip (PROT
        // 0958's arm 25 on a victim still in its get-up).
        if w.stage == Some(0) && w.restage {
            self.cut_battle_reaction_to_idle(usize::from(slot));
        }
        let Some(a) = self.actors.get_mut(usize::from(slot)) else {
            return;
        };
        // The live pair only. No capture module stores a seat's body pair
        // `+0x3C` / `+0x40` beside its live-pair writes - across every cast
        // module image (PROT 0935..0970) the only store into `+0x3C..+0x43`
        // is PROT 0940's split clone (`swr t2,0x3c(v1)` at `0x801F7FF0`, its
        // own path) - so the body pair follows on the seat's next drawn
        // frame, as PROT 0965's line-up leaves it.
        if let Some(v) = w.x {
            a.move_state.world_x = v;
        }
        a.move_state.world_z = w.z.unwrap_or(a.move_state.world_z).wrapping_add(w.dz);
        a.move_state.world_y = a.move_state.world_y.wrapping_add(w.dy);
        if let Some(y) = w.y {
            a.move_state.world_y = y;
        }
        if let Some(f) = w.facing {
            a.battle.facing_angle = f;
        }
        if let Some(c) = w.colour {
            a.battle.render_color = c;
            // The word itself is stored, so the separation that follows the
            // module on this pass reads it (`0x800510B4..0x800510DC`), where
            // a hide an action state releases waits for the tint tween:
            // Dark Typhoon's arm 2 shows the party (`0x2008_0200`) and Noa
            // pushes Zora off on that pass.
            let r = usize::from(legaia_engine_battle_vm::battle_slot::retail_pool_slot(
                self.party.party_count,
                slot,
            ));
            if c != 0
                && let Some(z) = self.battle.separation_tint_zero.get_mut(r)
            {
                *z = false;
            }
        }
        if let Some(b) = w.blend {
            a.battle.render_blend = b;
        }
        if let Some(r) = w.render_flag {
            a.battle.render_flag = r;
        }
        if let Some(r) = w.rate {
            use legaia_engine_battle_vm::battle_anim_rate::{AnimRate, commit_rate_decay};
            // A seat the tick's own bump committed this pass: retail stores
            // the rate in the SM and commits in the anim tick after it, so
            // the commit's decay still lands on this store. PROT 0959's arm
            // `0x0A` stores Che's `2` every pass (`0x801F7598`) and bumps her
            // next clip on the last (`0x801F768C`); she jumps at `4`.
            let bumped = w.stage.is_none()
                && slot < 8
                && self.casting.module_bump_commits & (1 << slot) != 0;
            a.battle.anim_rate = if bumped {
                commit_rate_decay(AnimRate(r))
            } else {
                AnimRate(r)
            };
        }
        if let Some(floor) = w.seek_floor
            && let Some(p) = a.battle_animation.as_mut()
            && p.cursor_sixteenths() < floor
        {
            p.seek_sixteenths(floor);
        }
        if w.cursor_reset
            && let Some(p) = a.battle_animation.as_mut()
        {
            p.seek_sixteenths(0);
        }
        if let Some(at) = w.seek
            && let Some(p) = a.battle_animation.as_mut()
        {
            p.seek_sixteenths(at);
        }
        if w.ghost_ring_clear {
            for f in a.battle_pose_history.iter_mut() {
                f.ghost_eligible = false;
            }
        }
        if w.loop_release {
            a.battle.hit_count_bound = 0;
            if let Some(p) = a.battle_animation.as_mut() {
                p.release_loop_window();
            }
        }
        if let Some(clip) = w.stage {
            a.battle.queued_anim = clip;
            if w.restage {
                a.battle
                    .flag_bits
                    .set(legaia_engine_battle_vm::battle_action::ActorFlags::WINDUP_DONE);
            }
            if w.restage {
                self.commit_bumped_clip(usize::from(slot));
            } else {
                self.commit_staged_battle_anim(usize::from(slot));
            }
        }
        // A bump with no store cuts the playing clip to the byte already
        // staged, as the stage-and-bump arm does.
        if w.cut && w.stage.is_none() {
            let i = usize::from(slot);
            if let Some(a) = self.actors.get_mut(i) {
                a.battle
                    .flag_bits
                    .set(legaia_engine_battle_vm::battle_action::ActorFlags::WINDUP_DONE);
            }
            self.commit_bumped_clip(i);
        }
        // The seat's own `+0x1F1` staged with the bump: the seat's node tick
        // cuts the clip it is in to its knockdown, as it does for the damage
        // primitive's stage, the outgoing entry's pro-rated step with it.
        if w.stage_knockdown
            && let Some(map) = self.battle_reaction_map(usize::from(slot))
        {
            self.stage_battle_reaction_entry(usize::from(slot), map[2], 1);
        }
    }

    /// PROT 0965 arm `0x0B`'s line-up: each party seat's pair and heading
    /// kept for the restore, then the seat stood at half the seat table's x
    /// for the party count (`DOOMSDAY_LINE_UP_X`), `z = 0`, heading `0x800`.
    /// The arm stores the live pair and the heading only (`sh v1,0x34` /
    /// `sh zero,0x38` / `sh v0,0x46` at `0x801F7778..0x801F7790`): the body
    /// pair `+0x3C` / `+0x40` waits for the seat's next drawn frame, as the
    /// restore's does.
    // PORT: FUN_801F69D8 (PROT 0965; arm `0x0B` line-up `0x801F7700..0x801F7790`, `0xFF` restore `0x801F7A30..0x801F7A6C`)
    pub(in crate::world::battle::cast_band) fn line_up_party_for_sweep(&mut self) {
        let pc = usize::from(self.party.party_count).clamp(1, 3);
        for i in 0..pc {
            let Some(a) = self.actors.get_mut(i) else {
                continue;
            };
            self.casting.module_cam.party_saved[i] = Some((
                a.move_state.world_x,
                a.move_state.world_z,
                a.battle.facing_angle,
            ));
            let x = legaia_engine_cast::cast_module_camera::DOOMSDAY_LINE_UP_X[pc - 1][i];
            a.move_state.world_x = x;
            a.move_state.world_z = 0;
            a.battle.facing_angle = 0x800;
        }
    }

    /// PROT 0965's `0xFF` arm: the seats [`Self::line_up_party_for_sweep`]
    /// moved, back where it found them. The arm copies the saved trio over
    /// `+0x34..+0x3B` and the heading over `+0x46` (`0x801F7A4C..0x801F7A6C`)
    /// and nothing else, so a seat the camera does not draw keeps the body
    /// pair of the line-up spot: after the sweep Noa, behind the lens, holds
    /// it, and the separation pass walks evolved Cort off it through the
    /// Done band (`(+5, +5)` a step-3 pass, Noa `(-5, -5)`).
    pub(in crate::world::battle::cast_band) fn restore_lined_up_party(&mut self) {
        for i in 0..3 {
            let Some((x, z, facing)) = self.casting.module_cam.party_saved[i].take() else {
                continue;
            };
            let Some(a) = self.actors.get_mut(i) else {
                continue;
            };
            a.move_state.world_x = x;
            a.move_state.world_z = z;
            a.battle.facing_angle = facing;
        }
    }

    /// PROT 0966's (Evil Seru Magic) seat moves: arm 0 stands the party in a
    /// half-size row at the back of the stage, arms 12..15 slide each struck
    /// member back while it plays its reaction, arm 21 lifts the caster above
    /// the row at half size, arm 27 puts every seat back and arm 28 repeats
    /// the party's restore every pass. `before` is the party row as the arm
    /// found it (the slide reads the clip the release loop read).
    // PORT: FUN_801F6A74, overlay_cast_evil_seru_magic_0966_801f6a74 (PROT 0966; arm 0 `0x801F6BE0..0x801F6D58`, arms 12..15 `0x801F7418..0x801F750C`, arm 18 `0x801F7C10..0x801F7C28`, arm 21 `0x801F7E80..0x801F7EB4`, arm 27 `0x801F8828..0x801F8904`, arm 28 `0x801F89E0..0x801F8A3C`)
    pub(in crate::world::battle::cast_band) fn evil_seru_magic_row(
        &mut self,
        phase: u8,
        passed: bool,
        caster_slot: usize,
        before: &[legaia_engine_cast::cast_module_ticks::CastActorState],
    ) {
        use legaia_engine_cast::cast_module_ticks::{
            ESM_CASTER_FACING, ESM_CASTER_Y, ESM_CASTER_Z, ESM_PARTY_RISE_Z, ESM_ROW_SCALE,
            ESM_ROW_Z, esm_get_up_slide, esm_half_end_step, esm_row_x,
        };
        let pc = usize::from(self.party.party_count).clamp(1, 3);
        // The arms store the live pair only (no `+0x3C` / `+0x40` store in
        // the body): the body pair follows on the seat's next drawn frame.
        let move_to = |a: &mut crate::world::types::Actor, x: i16, z: i16| {
            a.move_state.world_x = x;
            a.move_state.world_z = z;
        };
        match phase {
            0 if self.casting.module_cam.party_saved[0].is_none() => {
                let row = super::summon_body_writes::HORN_FORMATION[pc];
                for (i, &[fx, _]) in row.iter().enumerate().take(pc) {
                    let radius = self.battle_node_radius(i);
                    let Some(a) = self.actors.get_mut(i) else {
                        continue;
                    };
                    self.casting.module_cam.party_saved[i] = Some((
                        a.move_state.world_x,
                        a.move_state.world_z,
                        a.battle.facing_angle,
                    ));
                    move_to(a, esm_row_x(fx), ESM_ROW_Z);
                    a.battle.facing_angle = 0;
                    a.battle.render_scale = Some(ESM_ROW_SCALE);
                    a.battle.render_radius = Some(radius >> 1);
                    // The entry-5 end step goes to half with the model.
                    self.casting.module_cam.party_end_step_saved[i] =
                        rescale_end_step(a, |s| Some(esm_half_end_step(s)));
                }
                if let Some(c) = self.actors.get(caster_slot) {
                    self.casting.module_cam.caster_saved = Some((
                        c.move_state.world_x,
                        c.move_state.world_z,
                        c.battle.facing_angle,
                    ));
                    self.casting.module_cam.caster_saved_y = Some(c.move_state.world_y);
                }
            }
            12..=15 => {
                // `dt * 0x801FA460[id]` with `dt` the frame delta
                // `0x1F800393` (`0x801F74B8..0x801F74E8`): the body runs once
                // a vsync here, so a tick slides by one delta's worth, as the
                // countdown drains (`cast_module_camera::evil_seru_magic_camera`).
                let step = 1;
                for (i, s) in before.iter().enumerate().take(pc) {
                    let char_id = self.party_roster_slot(i) as u8 + 1;
                    let dz = esm_get_up_slide(s, char_id, step);
                    if dz != 0
                        && let Some(a) = self.actors.get_mut(i)
                    {
                        let (x, z) = (a.move_state.world_x, a.move_state.world_z.wrapping_add(dz));
                        move_to(a, x, z);
                    }
                }
            }
            // Arm 18's pass stands every party seat at `z = -0x400` as it
            // hides the row (`li a2,-0x400` / `sh a2,0x38(v0)` at
            // `0x801F7C10..0x801F7C28`), PROT 0927's monster move: arm 21
            // shows the row there, in front of Juggernaut, and arm 26's
            // knockdowns slide it on toward the lens.
            18 if passed => {
                for i in 0..pc {
                    if let Some(a) = self.actors.get_mut(i) {
                        let x = a.move_state.world_x;
                        move_to(a, x, ESM_PARTY_RISE_Z);
                    }
                }
            }
            21 if passed => {
                if let Some(c) = self.actors.get_mut(caster_slot) {
                    move_to(c, 0, ESM_CASTER_Z);
                    c.move_state.world_y = ESM_CASTER_Y;
                    c.battle.facing_angle = ESM_CASTER_FACING;
                    c.battle.render_scale = Some(ESM_ROW_SCALE);
                }
            }
            27 | 28 if passed || phase == 28 => {
                for i in 0..pc {
                    let Some((x, z, facing)) = self.casting.module_cam.party_saved[i] else {
                        continue;
                    };
                    let radius = (phase == 27).then(|| self.battle_node_radius(i));
                    let Some(a) = self.actors.get_mut(i) else {
                        continue;
                    };
                    move_to(a, x, z);
                    a.battle.facing_angle = facing;
                    if let Some(r) = radius {
                        a.battle.render_scale = Some(0x1000);
                        a.battle.render_radius = Some(r.wrapping_shl(1));
                        if let Some(saved) = self.casting.module_cam.party_end_step_saved[i].take()
                        {
                            rescale_end_step(a, |_| Some(saved));
                        }
                    }
                }
                if phase == 27
                    && let Some((x, z, facing)) = self.casting.module_cam.caster_saved
                    && let Some(c) = self.actors.get_mut(caster_slot)
                {
                    move_to(c, x, z);
                    if let Some(y) = self.casting.module_cam.caster_saved_y {
                        c.move_state.world_y = y;
                    }
                    c.battle.facing_angle = facing;
                    c.battle.render_scale = Some(0x1000);
                }
            }
            _ => {}
        }
    }
}

impl World {
    /// PROT 0966's (Evil Seru Magic) creature, seat 7: arm 10 seats
    /// Juggernaut's body on the stage behind the half-size party row
    /// (`jal 0x801F19EC` at `0x801F70E4`), arms 11..24 play its clips
    /// ([`legaia_engine_cast::cast_module_ticks::esm_creature_writes`]),
    /// arm 18 lifts it, arm 19 walks it, arm 26 drops its floor clip and
    /// arm 27 hides it and turns its node off (`+0x21C = 0xFF`, `+0x04 = 0`
    /// at `0x801F8918` / `0x801F8928`, node `+0x10 |= 8` at `0x801F8990`).
    /// The arms are PROT 0927's (`World::apply_juggernaut_writes`), on the
    /// same arm numbers but arm 10's seat.
    // PORT: FUN_801F6A74, overlay_cast_evil_seru_magic_0966_801f6a74 (PROT 0966; arm 10 `0x801F70E4..0x801F7148`, arm 18 `0x801F7BCC..0x801F7BFC`, arm 26 `0x801F84F4`, arm 27 `0x801F8918..0x801F8990`)
    pub(in crate::world::battle::cast_band) fn evil_seru_magic_creature(
        &mut self,
        phase: u8,
        passed: bool,
        caster_slot: usize,
    ) {
        use legaia_engine_cast::cast_module_ticks::{
            ESM_CREATURE_FACING, ESM_CREATURE_RISE, ESM_CREATURE_SPELL, ESM_CREATURE_Z,
            esm_creature_writes,
        };
        if phase == 10 && passed && self.casting.summon_actor_slot.is_none() {
            let y = self
                .actors
                .get(caster_slot)
                .map_or(0, |c| c.move_state.world_y);
            self.casting.module_cam.creature =
                Some(legaia_engine_cast::cast_module_camera::ModuleSeat {
                    x: 0,
                    y,
                    z: ESM_CREATURE_Z,
                    facing: ESM_CREATURE_FACING,
                });
            self.casting.pending_summon_spawn = Some((ESM_CREATURE_SPELL, [0, y, ESM_CREATURE_Z]));
            self.object_effect.write(1, [0, 0, 0, -0x300, 0]);
            self.casting.module_creature_clip_kind = 2;
            self.casting.module_cam.creature_floor_clip = true;
            // `sb zero,0x21d(s4)` behind the installer (`0x801F7140`): the
            // seat pass's own tick already holds the first keyframe.
            self.casting.module_cam.creature_rate = Some(0);
        }
        if passed {
            match phase {
                18 => self.object_effect.write(1, [0x400, 0, 0, -0x800, 0x800]),
                26 => {
                    self.casting.module_creature_clip_kind = 0;
                    self.casting.module_cam.creature_floor_clip = false;
                }
                _ => {}
            }
        }
        let Some(slot) = self.casting.summon_actor_slot else {
            return;
        };
        let cursor = self
            .actors
            .get(usize::from(slot))
            .and_then(|a| a.battle_animation.as_ref())
            .map_or(0, |p| p.cursor_sixteenths());
        // The body drains its countdown and walks by the frame delta, a
        // vsync a tick here (`cast_module_camera::evil_seru_magic_camera`).
        let mut s = self.cast_view(slot);
        let walk = esm_creature_writes(phase, passed, i32::from(cursor), 1, &mut s);
        self.write_cast_view(slot, &s);
        let floor_clip = self.casting.module_cam.creature_floor_clip;
        if let Some(a) = self.actors.get_mut(usize::from(slot)) {
            a.battle.floor_clip = floor_clip;
            a.move_state.world_z = a.move_state.world_z.wrapping_sub(walk);
            if phase == 18 && passed {
                (a.move_state.world_y, a.move_state.world_z) = ESM_CREATURE_RISE;
            }
            if phase == 27 && passed {
                a.battle.render_color = 0;
                a.battle.render_flag = 0xFF;
            }
        }
        if phase == 27 && passed {
            self.despawn_summon_actor();
        }
    }
}

/// Rewrite the `+0x0E` end step of `a`'s action entry
/// [`legaia_engine_cast::cast_module_ticks::ESM_END_STEP_ENTRY`] through
/// `f` (the module writes the entry in place, so the next commit of that
/// clip reads it), returning the step it found.
fn rescale_end_step(
    a: &mut crate::world::types::Actor,
    f: impl FnOnce(i16) -> Option<i16>,
) -> Option<i16> {
    use legaia_actor_formats::monster_archive::ENTRY_END_STEP_OFFSET as OFF;
    let clips = a.battle_action_clips.as_mut()?;
    let k = legaia_engine_cast::cast_module_ticks::ESM_END_STEP_ENTRY;
    let old = {
        let head = &clips.get(k)?.as_ref()?.effect_script;
        let b = head.get(OFF..OFF + 2)?;
        i16::from_le_bytes([b[0], b[1]])
    };
    let new = f(old)?;
    if new != old
        && let Some(Some(c)) = std::sync::Arc::make_mut(clips).get_mut(k)
    {
        c.effect_script[OFF..OFF + 2].copy_from_slice(&new.to_le_bytes());
    }
    Some(old)
}

#[cfg(feature = "test-drivers")]
impl World {
    /// The host's victim-settle feed ([`World::capture_victim_settled`]) for
    /// capture body `body` of PROT `entry`, on a victim seat with clips
    /// installed standing on HP `hp` and playing clip `clip` (no reaction
    /// channel).
    pub fn drive_capture_victim_settled(
        &mut self,
        entry: u32,
        body: u32,
        victim: u8,
        hp: u16,
        clip: u8,
    ) -> bool {
        let v = usize::from(victim);
        while self.actors.len() <= v {
            self.actors.push(Default::default());
        }
        let a = &mut self.actors[v];
        a.battle.hp = hp;
        a.battle.current_anim = clip;
        a.battle_reaction = None;
        a.battle_reaction_entry = None;
        a.battle_pose = None;
        a.battle_action_clips = Some(std::sync::Arc::new(Vec::new()));
        self.capture_victim_settled_for(entry, Some(body), victim)
    }

    /// The host's party-settle feed ([`World::capture_party_settled`]) over
    /// party seats with clips installed, each standing on its `(hp, clip)`
    /// (no reaction channel).
    pub fn drive_capture_party_settled(&mut self, seats: &[(u16, u8)]) -> bool {
        while self.actors.len() < seats.len() {
            self.actors.push(Default::default());
        }
        for (a, &(hp, clip)) in self.actors.iter_mut().zip(seats) {
            a.battle.hp = hp;
            a.battle.current_anim = clip;
            a.battle_reaction = None;
            a.battle_reaction_entry = None;
            a.battle_pose = None;
            a.battle_action_clips = Some(std::sync::Arc::new(Vec::new()));
        }
        self.party.party_count = seats.len() as u8;
        self.capture_party_settled()
    }
}
