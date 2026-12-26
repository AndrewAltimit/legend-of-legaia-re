//! The per-tick height arm of the field-actor driver `FUN_8003BC08`, applied
//! to the placement NPCs.
//!
//! Every partition-1 placement carries the seater's class bit `0x20000`
//! (`FUN_8003A1E4`, `0x8003A3A4..0x8003A3B4`), which is one of the two bits of
//! the arm's `flags & 0x20200` gate (`0x8003BC68..0x8003BC74`). So retail
//! rewrites every placement's Y `+0x16` on every actor tick: a snap to the
//! floor sample (`FUN_80019278`) while `flags & 0x2000` is clear, a clamped
//! glide toward it while the bit is set (`0x8003BCA8..0x8003BCF4`, at most
//! `_DAT_1F800393 * 6` per tick). The snap needs no state -
//! [`World::field_npc_render_y`] samples the floor under the NPC every time a
//! host places it - so this pass keeps only the glide's.
//!
//! Ahead of both floor arms, a placement whose `+0x10` carries `0x20000000`
//! takes `+0x16 = -(+0x8E)` outright (`0x8003BC50..0x8003BC64`, the store at
//! `0x8003BCF4`), wherever it stands. A script raises the bit with `31 1D`
//! and writes `+0x8E` with `4C 42` (the immediate arm also writes `+0x16`
//! once): `rikuroa`'s Caruban (`P1[9]`) parks at `540` in its prologue and
//! hovers there while its motion stream walks it, which a floor sample at
//! the walked tile would put back on the ground.
//!
//! Both floor arms call the sampler on the actor, and the sampler rewrites the
//! actor's near-bucket bit `0x800000` before it reads a height
//! (`0x800192F8..0x80019350`): set on a cell without `0x1000`, clear on one
//! with it, set outright on a word carrying `0x80000000`. So every placement
//! the arm samples carries the bit of the cell it stands on, tick by tick, and
//! a walking NPC that steps onto a placed object's floor - a bridge, a dais, a
//! ledge - draws ten buckets nearer from that tick
//! ([`World::near_bucket_npcs`]).

use super::World;
use legaia_engine_field::motion_pause::MOVING_CLASS;
use legaia_engine_motion_vm::motion_vm::{
    FieldActorHeight, FieldActorInputs, field_actor_plan, rotate_toward_clamped,
};

impl World {
    /// Step the height arm one actor tick for every placed field NPC.
    ///
    /// The flag word is retail's one `+0x10`, which the engine splits: the
    /// placement's field-VM context carries what `0x31` / `0x32` wrote
    /// (including the cross-context pokes a cutscene aims at the NPC - how
    /// the disc raises `0x2000`), the ambient channel what its motion ops
    /// wrote, and the seater's class bit is on every placement. The union is
    /// what `FUN_8003BC08` would read. The lifetime `+0x5C` is the channel's
    /// requested-move pair, non-negative for every placement.
    ///
    /// The `flags & 2` hold is retail's per-tick visibility cull
    /// (`FUN_801D79E8` sets bit 1 on an actor outside the camera's region
    /// box / visible tile window and clears it inside, before the arm reads
    /// the word), ported as [`World::field_npc_culled`] over the camera view
    /// the hosts publish: a culled glider keeps the Y it had. Under the
    /// visible-tile crop the hosts also skip the culled NPC's draw
    /// (`legaia_engine_world_views::field_view_window::npc_actor_visible`); with the crop off
    /// the hold shows only on a glider the player walks back into view of.
    ///
    /// A slot a scripted arc is carrying keeps the arc's height: the arc
    /// writes `+0x16` itself and [`World::field_npc_render_y`] reads it first.
    ///
    /// REF: FUN_8003BC08 (the height arm), FUN_80019278, FUN_801D79E8 (ported
    /// as `field_actor_culled`)
    pub fn tick_field_npc_heights(&mut self) {
        let mut slots = std::mem::take(&mut self.field_npc_height_scratch);
        self.field_npc_height_slots(&mut slots);
        if slots.is_empty() {
            self.npcs.glide_y.clear();
            self.field_npc_height_scratch = slots;
            return;
        }
        let step = self.clock.frame_step.max(1);
        for &(slot, (x, z)) in &slots {
            if self.script_actors.npc_heights.contains_key(&slot) {
                continue;
            }
            let channel = self
                .npcs
                .ambient
                .get(&slot)
                .map(|c| (c.vm.actor_flags, c.vm.move_pair.unwrap_or(0)));
            let (ctx_flags, field_8e) = self.field_channel_flags_and_8e(slot);
            let flags = ctx_flags | channel.map_or(0, |c| c.0) | MOVING_CLASS;
            let flags = if self.field_npc_culled(x, z) {
                flags | 2
            } else {
                flags & !2
            };
            let plan = field_actor_plan(FieldActorInputs {
                lifetime: channel.map_or(0, |c| c.1),
                flags,
                field_8e,
                path_target_present: false,
                scripted_present: channel.is_some(),
                ambient_gate: self.party.scene_save_allowed,
                frame_step: step,
                scene_guard_clear: true,
                global_suppress: false,
            });
            if matches!(
                plan.height,
                FieldActorHeight::GlideToFloor { .. } | FieldActorHeight::SnapToFloor
            ) {
                self.npc_floor_sample_sort_bit(slot, x, z);
            }
            match plan.height {
                FieldActorHeight::GlideToFloor { rate } => {
                    let floor = self.sample_field_floor_height(i32::from(x), i32::from(z)) as i16;
                    // Entering the glide, `+0x16` holds last tick's snap.
                    let prev = self.npcs.glide_y.get(&slot).copied().unwrap_or(floor);
                    self.npcs
                        .glide_y
                        .insert(slot, rotate_toward_clamped(prev, floor, rate));
                }
                // A dead actor (`+0x5C < 0`) keeps whatever Y it had.
                // Nor does a culled one, whose last Y under a held height is
                // the context's (a `4C 42` writes both, `0x801E1204` / `0x801E1210`).
                FieldActorHeight::Hold => {
                    if let Some(y) = self.held_placement_y(slot) {
                        self.npcs.glide_y.insert(slot, y);
                    }
                }
                // The script-held height: `-(+0x8E)`, not a floor sample.
                // The arm's store is the actor's own `+0x16` (`0x8003BCF4`),
                // so the placement's context carries the height too: a
                // reader of the context's Y (the move-VM mode-7 grab's
                // anchor, a position copy) sees the held height, not the
                // seat's (`kor5` `P2[5]`'s Genesis Tree figure, `CC 15 42
                // E0 01` then `B1 15 1D`, floats at `Y = -480`).
                FieldActorHeight::Mirror(y) => {
                    self.npcs.glide_y.insert(slot, y);
                    if let Some(c) = self
                        .field_vm
                        .channels
                        .iter_mut()
                        .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
                    {
                        c.ctx.world_y = y as u16;
                    }
                }
                FieldActorHeight::SnapToFloor => {
                    self.npcs.glide_y.remove(&slot);
                }
            }
        }
        self.field_npc_height_scratch = slots;
    }

    /// Cycles the frame's floor samples spend scanning the elevation table.
    ///
    /// On a tile with the cell's `0x800` bit the sampler `FUN_80019278`
    /// looks its stair record up (`jal 0x801D5630` at `0x80019398`) and
    /// `FUN_801D5AE0` walks the kind-2 table from its head, primary block
    /// then fallback, until the tile matches. The player's tick samples once
    /// (`0x801D1D30`), and so does every script actor the height arm does
    /// not hold: `nilboa`'s `304`-odd records cost `10550` cycles a sample,
    /// `rayman`'s three samples `40136` (`18.7` hblanks of the frame).
    ///
    // REF: FUN_80019278, FUN_801D5630, FUN_801D5AE0, FUN_8003BC08, FUN_801D1BA0
    pub(crate) fn field_floor_scan_cycles(&self) -> u32 {
        let mut cycles = 0;
        // A bound object's actor carries its record's cull radius.
        let radius = |c: &legaia_engine_field::field_channels::FieldChannel| {
            c.object_bind
                .then(|| self.bound_object_placed(c.placement_index))
                .flatten()
                .map_or(0, |p| i16::from(p.radius))
        };
        // The tick passes walk every context that is not retired
        // (`0x800251E8`): one whose record has run out still samples.
        let ticks = |c: &&legaia_engine_field::field_channels::FieldChannel| {
            if self.toggles.field_cost_tick_paths {
                c.ctx.flags & legaia_engine_field::field_channels::CONTEXT_RETIRE_BIT == 0
            } else {
                c.is_live()
            }
        };
        // Counted by path, each script actor's tick holds its own sample
        // (`Self::counted_script_tick_cycles`).
        let counted = self.toggles.field_cost_counted_paths && self.toggles.field_cost_tick_paths;
        let scanning = self.field_vm.channels.iter().filter(|_| !counted);
        for c in scanning.filter(ticks) {
            let slot = u8::try_from(c.placement_index).ok();
            let (x, z) = (!c.object_bind)
                .then(|| slot.and_then(|s| self.npcs.positions.get(&s).copied()))
                .flatten()
                .unwrap_or((c.ctx.world_x as i16, c.ctx.world_z as i16));
            let ambient = (!c.object_bind)
                .then(|| slot.and_then(|s| self.npcs.ambient.get(&s)))
                .flatten();
            let flags = c.ctx.flags
                | ambient.map_or(0, |a| a.vm.actor_flags)
                | if c.object_bind { 0 } else { MOVING_CLASS };
            let scan = self.floor_scan_at(x, z);
            if scan == 0
                || flags & 0x2000_0000 != 0
                || (flags & 0x0002_0200 == 0 && !self.party.scene_save_allowed)
                || self.field_actor_culled_at(x, z, radius(c))
            {
                continue;
            }
            cycles += scan;
        }
        if let Some(m) = self
            .player_actor_slot
            .and_then(|s| self.actors.get(usize::from(s)))
            .map(|a| &a.move_state)
            && m.flags & 0x2000_0000 == 0
        {
            cycles += self.floor_scan_at(m.world_x, m.world_z);
        }
        cycles
    }

    /// Cycles the tick passes spend on the script actors, the ambient
    /// emitter and the pager's idle call, each by the arms it runs, and how
    /// many script actors that is.
    ///
    /// A script actor is every context that is not retired, whether or not
    /// its record has run out (`FUN_8002519C` tests `+0x10 & 8` alone,
    /// `0x800251E8`), and every placed object the window sweep has on the
    /// list with no context of its own. The count is retail's list to the
    /// actor (`jouinc` `17 + 75 + 4 = 96`, `bylon` `45 + 36 + 1 = 82`).
    ///
    // REF: FUN_8002519C, FUN_8003BC08, FUN_801D79E8, FUN_801D6058, FUN_801D84D0
    pub(crate) fn field_tick_path_cycles(&self) -> (u32, u32) {
        self.field_tick_paths(&mut |_, _, _, _| {})
    }

    /// Each script actor's tick as [`Self::field_tick_path_cycles`] prices it:
    /// its channel's placement or record index (`None` for a window object no
    /// record binds), whether it is a bound object, its `+0x10` word and its
    /// cycles, for a film to set beside `retail-exec actor-ticks`' rows.
    pub fn field_tick_path_rows(&self) -> Vec<(Option<usize>, bool, u32, u32)> {
        let mut rows = Vec::new();
        self.field_tick_paths(&mut |key, object, flags, cycles| {
            rows.push((key, object, flags, cycles));
        });
        rows
    }

    /// Cycles the player's contact scan `FUN_801CF754` spends on the actors
    /// [`Self::field_tick_path_cycles`] counts: each by its `+0x10` skip bits
    /// (the exemption and the cull bit) and by where it stands from him.
    ///
    // REF: FUN_801CF754
    pub(crate) fn field_contact_scan_cycles(&self) -> u32 {
        use super::field_frame_units::{CONTACT_SCAN_CYCLES, contact_scan_cycles};
        use legaia_engine_field::contact_candidates::{
            DIRECT_POS_MASK, SKIP_STATE_MASK, VISIBLE_ACTOR_CAP,
        };
        use legaia_engine_field::field_channels::CONTEXT_RETIRE_BIT;
        let Some((px, pz)) = self
            .player_actor_slot
            .and_then(|s| self.actors.get(usize::from(s)))
            .map(|a| (a.move_state.world_x, a.move_state.world_z))
        else {
            return 0;
        };
        let mut cycles = CONTACT_SCAN_CYCLES;
        let mut stored = 0;
        let mut scan = |x: i16, z: i16, radius: i16, flags: u32| {
            if stored == VISIBLE_ACTOR_CAP {
                return;
            }
            let skipped = flags & SKIP_STATE_MASK != 0 || self.field_actor_culled_at(x, z, radius);
            let (spent, kept) = contact_scan_cycles(
                skipped,
                flags & DIRECT_POS_MASK != 0,
                i32::from(x) - i32::from(px),
                i32::from(z) - i32::from(pz),
            );
            cycles += spent;
            stored += usize::from(kept);
        };
        for c in &self.field_vm.channels {
            let slot = u8::try_from(c.placement_index)
                .ok()
                .filter(|_| !c.object_bind);
            let flags = c.ctx.flags
                | slot
                    .and_then(|s| self.npcs.ambient.get(&s))
                    .map_or(0, |a| a.vm.actor_flags)
                | if c.object_bind { 0 } else { MOVING_CLASS };
            if flags & CONTEXT_RETIRE_BIT != 0 {
                continue;
            }
            let (x, z) = slot
                .and_then(|s| self.npcs.positions.get(&s).copied())
                .unwrap_or((c.ctx.world_x as i16, c.ctx.world_z as i16));
            let radius = c
                .object_bind
                .then(|| self.bound_object_placed(c.placement_index))
                .flatten()
                .map_or(0, |p| i16::from(p.radius));
            scan(x, z, radius, flags);
        }
        let window = &self.terrain.static_window;
        for p in self
            .field_cost_table
            .iter()
            .flat_map(|t| &t.placed)
            .filter(|p| p.window.as_ref().is_some_and(|k| window.draws(k)))
        {
            scan(p.x, p.z, i16::from(p.radius), 0);
        }
        cycles
    }

    fn field_tick_paths(&self, row: &mut dyn FnMut(Option<usize>, bool, u32, u32)) -> (u32, u32) {
        use super::field_frame_units::{
            TickClip, TickHeightArm, motion_program_tick_cycles, script_actor_tick_cycles,
            script_actor_tick_split_cycles, standing_system_tick_cycles,
        };
        use legaia_engine_field::field_channels::CONTEXT_RETIRE_BIT;
        let arm = |x: i16, z: i16, radius: i16, flags: u32| {
            if self.field_actor_culled_at(x, z, radius)
                && let Some(test) = self
                    .npcs
                    .cull_view
                    .as_ref()
                    .and_then(|v| super::field_npc_cull::field_actor_cull_test(x, z, radius, v))
            {
                TickHeightArm::Culled(test)
            } else if flags & 0x2000_0000 != 0 {
                TickHeightArm::Held
            } else if flags & 0x0002_0200 != 0 || self.party.scene_save_allowed {
                TickHeightArm::Sampled
            } else {
                TickHeightArm::Bare
            }
        };
        let placed = self
            .field_cost_table
            .as_ref()
            .map_or(&[][..], |t| &t.placed);
        let mut cycles =
            standing_system_tick_cycles(self.fog.gate, self.cutscene.element_frame.emitter_cycles);
        let mut actors = 0;
        let engaged = self.field_player_movement_locked();
        for c in &self.field_vm.channels {
            let slot = u8::try_from(c.placement_index)
                .ok()
                .filter(|_| !c.object_bind);
            let ambient = slot.and_then(|s| self.npcs.ambient.get(&s));
            let flags = c.ctx.flags
                | ambient.map_or(0, |a| a.vm.actor_flags)
                | if c.object_bind { 0 } else { MOVING_CLASS };
            if flags & CONTEXT_RETIRE_BIT != 0 {
                continue;
            }
            let (x, z) = slot
                .and_then(|s| self.npcs.positions.get(&s).copied())
                .unwrap_or((c.ctx.world_x as i16, c.ctx.world_z as i16));
            let object = c
                .object_bind
                .then(|| self.bound_object_placed(c.placement_index))
                .flatten();
            // Op `0x22` puts an actor it hands a move id on kind `1`, and a
            // seated one holds its id before the op's kind write reaches the
            // channel (`World::field_npc_scale0_static`).
            let posed = object.map_or(c.ctx.move_substate == 1 || c.ctx.move_id != 0, |p| p.posed);
            let clip = match (posed, c.object_bind) {
                (true, true) => TickClip::Object,
                (true, false) if flags & 0x0100_0000 != 0 => TickClip::IdleNpc,
                (true, false) => TickClip::Npc,
                (false, _) if flags & 0x1000 != 0 => TickClip::Advance,
                (false, _) => TickClip::None,
            };
            actors += 1;
            let arm = arm(x, z, object.map_or(0, |p| i16::from(p.radius)), flags);
            if self.toggles.field_cost_counted_paths {
                let program = if c.object_bind {
                    self.npcs.object_ambient.get(&c.placement_index)
                } else {
                    ambient
                };
                let spent = self.counted_script_tick_cycles(
                    arm,
                    (x, z),
                    flags,
                    posed.then(|| self.script_clip(c)),
                    super::npc_morph::MorphOwner::of(c),
                ) + program.map_or(0, |p| {
                    motion_program_tick_cycles(p.standing_op(engaged, flags, (x, z)))
                });
                row(Some(c.placement_index), c.object_bind, flags, spent);
                cycles += spent;
                continue;
            }
            cycles += if self.toggles.field_cost_motion_programs {
                {
                    let program = if c.object_bind {
                        self.npcs.object_ambient.get(&c.placement_index)
                    } else {
                        ambient
                    };
                    let cycles = program.map_or(0, |p| {
                        motion_program_tick_cycles(p.standing_op(engaged, flags, (x, z)))
                    });
                    script_actor_tick_split_cycles(arm, clip, cycles)
                }
            } else {
                script_actor_tick_cycles(arm, clip)
            };
        }
        // The placed objects no record binds are the window sweep's, on the
        // list while its last re-centre planned them (`FUN_801D7B50`).
        let window = &self.terrain.static_window;
        for p in placed
            .iter()
            .filter(|p| p.window.as_ref().is_some_and(|k| window.draws(k)))
        {
            actors += 1;
            if self.toggles.field_cost_counted_paths {
                let spent = self.counted_script_tick_cycles(
                    arm(p.x, p.z, i16::from(p.radius), 0),
                    (p.x, p.z),
                    0,
                    p.posed.then_some((0, 0)),
                    None,
                );
                row(None, true, 0, spent);
                cycles += spent;
                continue;
            }
            cycles += script_actor_tick_cycles(
                arm(p.x, p.z, i16::from(p.radius), 0),
                if p.posed {
                    TickClip::Object
                } else {
                    TickClip::None
                },
            );
        }
        (cycles, actors)
    }

    /// One script actor's tick `FUN_8003BC08` counted by its path, less its
    /// motion program and any slice of a script: the cull and height arms
    /// ([`script_actor_tick_cycles`](super::field_frame_units::script_actor_tick_cycles)),
    /// the floor sample `FUN_80019278` where the actor takes one, the ramp
    /// envelope `FUN_80020740` under `+0x10 & 0x1000`, and the clip advance
    /// `FUN_800204F8` for `clip`, its move id and `+0x62` word.
    ///
    // REF: FUN_8003BC08, FUN_80019278, FUN_800204F8, FUN_80020740
    fn counted_script_tick_cycles(
        &self,
        arm: super::field_frame_units::TickHeightArm,
        (x, z): (i16, i16),
        flags: u32,
        clip: Option<(u16, u16)>,
        morph: Option<super::npc_morph::MorphOwner>,
    ) -> u32 {
        use super::field_frame_units::{TickClip, TickHeightArm, script_actor_tick_cycles};
        let height = match arm {
            TickHeightArm::Sampled => {
                // `0x8003BC7C`'s test of the save gate runs only where the
                // actor's own bits are down; the glide arm is `0x8003BCA8`.
                script_actor_tick_cycles(TickHeightArm::Bare, TickClip::None)
                    - if flags & 0x0002_0200 != 0 { 11 } else { 0 }
                    + 4
                    + if flags & 0x2000 != 0 { 29 + 6 + 3 } else { 9 }
                    + self.floor_sample_cycles(x, z, flags)
            }
            arm => script_actor_tick_cycles(arm, TickClip::None),
        };
        let envelope = flags & 0x1000 != 0;
        // The consumer's entry, its move-id test and its return.
        let entry = 4 + 21 + 9 + 10;
        height
            + match clip {
                // A posed actor skips the flag test at `0x8003BDB0`.
                Some((id, word)) => {
                    entry - 11
                        + 11
                        + 9
                        + 13
                        + 16
                        + 11
                        + 13
                        + 10
                        + 16
                        + self.scene_clip_rate_cycles(id)
                        + if id >= 0x400 { 5 } else { 0 }
                        + if word & 2 != 0 { 0 } else { 4 + 16 + 3 }
                }
                None if envelope => entry,
                None => 0,
            }
            + if envelope {
                4 + self.morph_envelope_cycles(morph)
            } else {
                0
            }
    }

    /// The rate read of the clip consumer: a gated record divides its rate
    /// (`0x800205C8..0x800205E8`), any other loads it.
    fn scene_clip_rate_cycles(&self, id: u16) -> u32 {
        let gated = usize::from(id)
            .checked_sub(1)
            .and_then(|i| self.locomotion.scene_clip_meta.get(i))
            .is_some_and(|&(_, gated, _)| gated);
        if gated { 20 } else { 3 }
    }

    /// The move id and the `+0x62` word a posed channel's clip runs on: a
    /// bound object's word is its prop's.
    fn script_clip(&self, c: &legaia_engine_field::field_channels::FieldChannel) -> (u16, u16) {
        let id = c.ctx.move_id;
        let prop = c.object_bind.then(|| {
            self.props
                .bank
                .props
                .values()
                .find(|p| p.record == c.placement_index)
        });
        match prop.flatten() {
            Some(p) => (u16::from(p.anim.anim_id), p.anim.flags),
            None => (id, c.ctx.local_flags),
        }
    }

    /// One floor sample `FUN_80019278` at `(x, z)` for an actor whose
    /// `+0x10` word is `flags`, counted by its path: the near-bucket
    /// rewrite, then a stair tile's record scan and mean, a flat tile's
    /// early out or the four-corner blend.
    fn floor_sample_cycles(&self, x: i16, z: i16, flags: u32) -> u32 {
        let (tx, tz) = ((i32::from(x) >> 6) / 2, (i32::from(z) >> 6) / 2);
        let cell = self
            .terrain
            .object_cells
            .get(((tz & 0x7F) as usize) * super::FIELD_GRID_STRIDE + (tx & 0x7F) as usize)
            .copied()
            .unwrap_or(0);
        let mut cycles = 83 + 29 + 22;
        cycles += if flags & 0x8000_0000 != 0 {
            2 + 5 + 2
        } else {
            13 + 8
                + if cell & 0x1000 == 0 { 7 } else { 0 }
                + if cell & 0x1800 == 0x800 { 7 + 5 + 2 } else { 0 }
        };
        if cell & legaia_engine_field::field_elevation::CELL_ELEVATION_OVERRIDE != 0 {
            // The lookup's wrapper `FUN_801D5630` is `71` cycles, `8` of them
            // the scan's call that `floor_scan_at` holds.
            let found = self
                .terrain
                .elevation_overrides
                .iter()
                .any(|r| i32::from(r.tile_x) == tx && i32::from(r.tile_z) == tz);
            return cycles
                + 8
                + 71
                + self.floor_scan_at(x, z)
                + 6
                + if found { 26 } else { 0 }
                + 60
                + 2;
        }
        let base = 0x4000 + tz * super::FIELD_GRID_STRIDE as i32 + tx;
        let tier = |off: i32| self.field_map_byte(base + off) & 0x0F;
        let c = tier(0);
        cycles += 14;
        for off in [1, 0x80, 0x81] {
            if tier(off) != c {
                return cycles + 126 + 2;
            }
            cycles += if off == 0x81 { 9 } else { 11 };
        }
        cycles
    }

    /// The placed table's entry for the object the bind channel `key` runs:
    /// the table is keyed by the object's own cell, a channel by its record
    /// where it is the first the record binds
    /// ([`Self::object_draw_keys`]).
    fn bound_object_placed(&self, key: usize) -> Option<&super::field_frame_cost::CostPlaced> {
        let placed = &self.field_cost_table.as_ref()?.placed;
        self.object_draw_keys(key)
            .find_map(|k| placed.iter().find(|p| p.object == Some(k)))
    }

    /// One floor sample's table scan at `(x, z)`, `0` off a stair tile.
    fn floor_scan_at(&self, x: i16, z: i16) -> u32 {
        use super::field_frame_units as u;
        let (tx, tz) = (i32::from(x) / 128, i32::from(z) / 128);
        let cell = self
            .terrain
            .object_cells
            .get(((tz & 0x7F) as usize) * super::FIELD_GRID_STRIDE + (tx & 0x7F) as usize)
            .copied()
            .unwrap_or(0);
        if cell & legaia_engine_field::field_elevation::CELL_ELEVATION_OVERRIDE == 0 {
            return 0;
        }
        let mut cycles = u::FLOOR_SCAN_CALL_CYCLES;
        for r in &self.terrain.elevation_overrides {
            if i32::from(r.tile_x) != tx {
                cycles += u::FLOOR_SCAN_MISS_CYCLES;
            } else if i32::from(r.tile_z) != tz {
                cycles += u::FLOOR_SCAN_COLUMN_CYCLES;
            } else {
                return cycles + u::FLOOR_SCAN_HIT_CYCLES;
            }
        }
        cycles
    }

    /// The floor sampler's rewrite of a placement's near-bucket bit, on the
    /// placement's field-VM context (the half of `+0x10` the draw reads,
    /// [`World::near_bucket_npcs`]), at where the arm samples it.
    ///
    /// REF: FUN_8003BC08 (`jal 0x80019278` at `0x8003BC98` / `0x8003BCBC`), FUN_80019278
    fn npc_floor_sample_sort_bit(&mut self, slot: u8, x: i16, z: i16) {
        let Some(i) = self
            .field_vm
            .channels
            .iter()
            .position(|c| !c.object_bind && c.placement_index == usize::from(slot))
        else {
            return;
        };
        let flags = self.field_vm.channels[i].ctx.flags;
        let flags = self.floor_sampler_sort_flags(flags, i32::from(x), i32::from(z));
        self.field_vm.channels[i].ctx.flags = flags;
    }

    /// Every placement the height arm runs on, at where it stands: the live
    /// position [`crate::world::FieldNpcState::positions`] holds for a slot
    /// that has one, else the placement context's own seat.
    ///
    /// `positions` lists only the text-bearing NPCs and the slots a script or
    /// motion stream has moved, but retail's actor driver runs the arm on
    /// every placement actor. A never-moved prop that holds a scripted height
    /// would otherwise fall to the floor sample: `rayman`'s plank bridges
    /// (`P1[70..=83]`, `31 1D` + `4C 42 40 01`, `+0x8E = 320`) stand on the
    /// chasm floor 64 units above the ledges they span instead of level with
    /// them.
    // REF: FUN_8003BC08 (height arm, 0x8003BC50..0x8003BCF4)
    ///
    /// Written into `slots` (cleared first), in slot order: an anchor wins
    /// over a channel's seat, and the first channel on a slot over the rest.
    fn field_npc_height_slots(&self, slots: &mut Vec<(u8, (i16, i16))>) {
        slots.clear();
        slots.extend(self.npcs.positions.iter().map(|(&s, &p)| (s, p)));
        for c in self.field_vm.channels.iter().filter(|c| !c.object_bind) {
            if let Ok(slot) = u8::try_from(c.placement_index)
                && !slots.iter().any(|&(s, _)| s == slot)
            {
                slots.push((slot, (c.ctx.world_x as i16, c.ctx.world_z as i16)));
            }
        }
        slots.sort_unstable_by_key(|&(s, _)| s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A world whose floor is tier 0 west of tile 4 and tier 1 from tile 4
    /// on, with tier 1 standing `rise` units above tier 0.
    fn stepped_world(rise: i16) -> World {
        let mut w = World::new();
        let stride = crate::world::FIELD_GRID_STRIDE;
        let mut grid = vec![0u8; crate::world::FIELD_GRID_LEN];
        for z in 0..stride {
            for x in 4..stride {
                grid[z * stride + x] = 1;
            }
        }
        w.terrain.collision_grid = grid;
        w.terrain.floor_height_lut[1] = rise;
        w
    }

    /// A script actor's tick is priced by its own arms: a retired context
    /// is off the list, one whose record has run out is not, and each clip
    /// class adds its own.
    #[test]
    fn the_tick_path_counts_every_context_not_retired() {
        use crate::world::field_frame_units::{
            TickClip, TickHeightArm, script_actor_tick_cycles, standing_system_tick_cycles,
        };
        use legaia_engine_field::field_channels::{CONTEXT_RETIRE_BIT, FieldChannel};
        let mut w = stepped_world(-64);
        let idle = standing_system_tick_cycles(w.fog.gate, None);
        assert_eq!(w.field_tick_path_cycles(), (idle, 0));
        for i in 0..3 {
            let mut c = FieldChannel {
                placement_index: i,
                ctx: Default::default(),
                record_offset: 0,
                pc: 0,
                done: i == 1,
                object_bind: false,
            };
            c.ctx.flags |= if i == 2 { CONTEXT_RETIRE_BIT } else { 0 };
            w.field_vm.channels.push(c);
        }
        let (cycles, actors) = w.field_tick_path_cycles();
        assert_eq!(actors, 2);
        let each = script_actor_tick_cycles(TickHeightArm::Sampled, TickClip::None);
        assert_eq!(cycles, idle + 2 * each);
        assert!(
            script_actor_tick_cycles(TickHeightArm::Culled(0), TickClip::None)
                < script_actor_tick_cycles(TickHeightArm::Culled(7), TickClip::None)
        );
    }

    /// A placement channel whose context carries `0x2000` - the glide arm.
    fn glide_npc(w: &mut World, slot: u8, x: i16, z: i16) {
        w.npcs.positions.insert(slot, (x, z));
        let mut m = legaia_engine_motion_vm::ambient_motion::AmbientMotion::new(u32::from(slot), 0);
        m.actor_flags = MOVING_CLASS | 0x2000;
        w.npcs.ambient.insert(
            slot,
            crate::world::FieldNpcAmbient {
                defers: false,
                walks: false,
                variants: vec![(
                    legaia_scene_formats::man_motion::SELECTOR_DEFAULT,
                    vec![0x01],
                )],
                live: None,
                vm: m,
            },
        );
    }

    #[test]
    fn a_placement_without_the_glide_bit_snaps() {
        let mut w = stepped_world(-200);
        w.npcs.positions.insert(3, (6 * 128 + 64, 2 * 128 + 64));
        w.tick_field_npc_heights();
        assert!(w.npcs.glide_y.is_empty(), "the snap keeps no state");
        assert_eq!(w.field_npc_render_y(3, 6 * 128 + 64, 2 * 128 + 64), -200);
    }

    #[test]
    fn a_gliding_npc_closes_on_the_floor_at_six_per_frame_step() {
        let mut w = stepped_world(-200);
        w.clock.frame_step = 2;
        let (x, z) = (2 * 128 + 64, 2 * 128 + 64);
        glide_npc(&mut w, 5, x, z);
        w.tick_field_npc_heights();
        assert_eq!(w.field_npc_render_y(5, x, z), 0, "starts on its floor");
        // The NPC steps onto the raised tier: the glide closes 12 per tick.
        let nx = 6 * 128 + 64;
        w.npcs.positions.insert(5, (nx, z));
        w.tick_field_npc_heights();
        assert_eq!(w.field_npc_render_y(5, nx, z), -12);
        w.tick_field_npc_heights();
        assert_eq!(w.field_npc_render_y(5, nx, z), -24);
        for _ in 0..20 {
            w.tick_field_npc_heights();
        }
        assert_eq!(w.field_npc_render_y(5, nx, z), -200, "and lands on it");
    }

    #[test]
    fn clearing_the_bit_hands_the_npc_back_to_the_snap() {
        let mut w = stepped_world(-200);
        let (x, z) = (6 * 128 + 64, 2 * 128 + 64);
        glide_npc(&mut w, 5, 2 * 128 + 64, z);
        w.tick_field_npc_heights();
        w.npcs.positions.insert(5, (x, z));
        w.tick_field_npc_heights();
        assert_ne!(w.field_npc_render_y(5, x, z), -200);
        w.npcs.ambient.get_mut(&5).unwrap().vm.actor_flags = MOVING_CLASS;
        w.tick_field_npc_heights();
        assert_eq!(w.field_npc_render_y(5, x, z), -200);
    }

    /// A placement whose context carries `0x20000000` stands at `-(+0x8E)`
    /// wherever it walks, and falls back to the floor once the bit drops
    /// (`rikuroa`'s Caruban: `31 1D`, `4C 42 1C 02 00 00`).
    #[test]
    fn the_mirror_bit_holds_the_script_height_wherever_the_npc_walks() {
        let mut w = stepped_world(-200);
        let z = 2 * 128 + 64;
        w.npcs.positions.insert(4, (2 * 128 + 64, z));
        w.field_vm
            .channels
            .push(legaia_engine_field::field_channels::FieldChannel {
                placement_index: 4,
                ctx: legaia_engine_vm::field::FieldCtx {
                    flags: 0x2000_0000,
                    field_8e: 540,
                    ..Default::default()
                },
                record_offset: 0,
                pc: 0,
                done: false,
                object_bind: false,
            });
        w.tick_field_npc_heights();
        assert_eq!(w.field_npc_render_y(4, 2 * 128 + 64, z), -540);
        // Walked onto the raised tier: still the script's height.
        let nx = 6 * 128 + 64;
        w.npcs.positions.insert(4, (nx, z));
        w.tick_field_npc_heights();
        assert_eq!(w.field_npc_render_y(4, nx, z), -540);
        w.field_vm.channels[0].ctx.flags = 0;
        w.tick_field_npc_heights();
        assert_eq!(w.field_npc_render_y(4, nx, z), -200);
    }

    /// A placement no script has moved has no `positions` entry, but the
    /// height arm still runs on it: `rayman`'s plank bridges hold
    /// `-(+0x8E)` from their prologue, not the floor.
    #[test]
    fn an_unmoved_held_height_placement_leaves_the_floor() {
        let mut w = stepped_world(64);
        let mut c = legaia_engine_field::field_channels::FieldChannel {
            placement_index: 77,
            ctx: Default::default(),
            record_offset: 0,
            pc: 0,
            done: false,
            object_bind: false,
        };
        c.ctx.world_x = 6 * 128 + 64;
        c.ctx.world_z = 2 * 128 + 64;
        c.ctx.flags = 0x2000_0000;
        c.ctx.field_8e = 320;
        w.field_vm.channels.push(c);
        assert!(w.npcs.positions.is_empty());
        w.tick_field_npc_heights();
        assert_eq!(w.field_npc_render_y(77, 6 * 128 + 64, 2 * 128 + 64), -320);
    }

    /// The arm's floor sample rewrites a walking placement's near-bucket bit
    /// from the cell it stands on, tick by tick: set on a cell without
    /// `0x1000` (a placed object's floor), cleared back on a ground cell, and
    /// left alone under a held height (`0x20000000`, no sampler call) and on
    /// a culled actor.
    #[test]
    fn a_walking_placement_takes_the_near_bit_of_its_cell() {
        const NEAR: u32 = 0x0080_0000;
        let mut w = World::new();
        w.terrain.object_cells = vec![0x1000; 0x4000];
        // Tile (6, 2): an object-mesh floor.
        w.terrain.object_cells[2 * 128 + 6] = 0x0004;
        w.field_vm
            .channels
            .push(legaia_engine_field::field_channels::FieldChannel {
                placement_index: 9,
                ctx: Default::default(),
                record_offset: 0,
                pc: 0,
                done: false,
                object_bind: false,
            });
        let at = |w: &mut World, tx: i16| {
            w.npcs.positions.insert(9, (tx * 128 + 64, 2 * 128 + 64));
            w.tick_field_npc_heights();
            w.field_vm.channels[0].ctx.flags & NEAR
        };
        assert_eq!(at(&mut w, 5), 0);
        assert_eq!(at(&mut w, 6), NEAR);
        assert!(w.near_bucket_npcs().contains(&9));
        assert_eq!(at(&mut w, 7), 0);
        // A held height takes no sample: the bit stays as it was.
        w.field_vm.channels[0].ctx.flags = 0x2000_0000 | NEAR;
        assert_eq!(at(&mut w, 7), NEAR);
    }
}
