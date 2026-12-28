//! Field-host bodies that move and face actors: compass facing, context ramps,
//! the op-`0x43` tween, `move_to`, `exec_move`, the NPC run and the actor-to-
//! actor sync.

use super::*;

/// The context flag that puts an actor on the held-height arm (`+0x16 =
/// -(+0x8E)` every frame, `FUN_8003BC08`).
const HELD_HEIGHT_FLAG: u32 = 0x2000_0000;

impl FieldHostImpl<'_> {
    // `4C E3 <src>`: the executing context takes the source actor's
    // position `+0x14/+0x16/+0x18` and heading `+0x26`
    // (`0x801E3108..0x801E314C`). In the cross-context form
    // `CC <dst> E3 <src>` the destination is `<dst>` - a party placement
    // stepping onto the player's spot facing his way (`CC 09 E3 F8` in
    // `stone`). Headings copy in the engine's own space on both sides.
    // A destination on the held-height arm (`+0x10 & 0x20000000`) also
    // takes `+0x8E = -src+0x16` (`0x801E3150..0x801E3170`), so it keeps the
    // source's height: `juui1` `P2[0]` stacks Noa and Gala on Vahn's
    // flying height (`CC 0A E3 09`, `CC 0B E3 09`) after seating them lower.
    // REF: FUN_801DE840 (0x801E3108..0x801E31B0), FUN_8003C83C, FUN_80017EC8
    pub(super) fn teleport_to_actor(&mut self, ctx: &mut FieldCtx, actor_id: u8) {
        let w = &mut *self.world;
        let src = if actor_id == legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET {
            w.player_actor_slot
                .and_then(|s| w.actors.get(usize::from(s)))
                .map(|a| {
                    (
                        a.move_state.world_x,
                        a.move_state.world_z,
                        a.move_state.render_26,
                        a.move_state.world_y,
                    )
                })
        } else {
            let view = w.channel_view();
            legaia_engine_field::field_channels::resolve_target(view, actor_id).map(|ci| {
                let ch = &view[ci];
                let own = (ch.ctx.world_x as i16, ch.ctx.world_z as i16);
                let slot = (!ch.object_bind)
                    .then(|| u8::try_from(ch.placement_index).ok())
                    .flatten();
                let (x, z) = slot
                    .and_then(|s| w.npcs.positions.get(&s).copied())
                    .unwrap_or(own);
                // An object's heading is its own context's `+0x26`.
                let h = match slot {
                    Some(s) => w.npcs.headings.get(&s).copied().unwrap_or(0x800),
                    None => (ch.ctx.field_26 as i16).wrapping_add(0x800),
                };
                let y = slot.map_or(ch.ctx.world_y as i16, |s| {
                    w.field_npc_render_y(s, x, z) as i16
                });
                (x, z, h, y)
            })
        };
        let Some((x, z, heading, src_y)) = src else {
            return;
        };
        // The player arm is the same copy - `+0x16` included, not a floor
        // sample - with the same held-height write, then the camera
        // re-centre `FUN_80017EC8(x >> 7, z >> 7, ..)` on the landed spot
        // (`0x801E3178..0x801E31AC`, taken only when the context is the
        // player object `*0x8007C364`). `chitei2`'s Rapid Transport switches
        // (`P0[32..34]`) bring the player back from the car with
        // `CC F8 E3 39`, `koin1` `P2[9]` / `P2[10]` with `CC F8 E3 45`, and
        // `taiku` `P2[29]` with `CC F8 E3 3E`.
        if ctx.script_id == u16::from(legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET)
            && w.field_vm.executing_channel.is_none()
        {
            if let Some(a) = w
                .player_actor_slot
                .and_then(|s| w.actors.get_mut(usize::from(s)))
            {
                a.move_state.world_x = x;
                a.move_state.world_z = z;
                a.move_state.world_y = src_y;
                a.move_state.render_26 = heading;
                if a.move_state.flags & crate::world::field_loop::PLAYER_Y_FROM_8E != 0 {
                    w.locomotion.player_8e = src_y.wrapping_neg();
                }
            }
            w.recentre_field_window(i32::from(x) >> 7, i32::from(z) >> 7);
            return;
        }
        ctx.world_x = x as u16;
        ctx.world_y = src_y as u16;
        ctx.world_z = z as u16;
        // `lhu v0,0x26(a0)` / `sh v0,0x26(s5)` at `0x801E3144`: a placed object is drawn at
        // the heading in its context (`World::object_draw_turns`). `conc3`
        // `P2[10]` stands prop `0x47` on the actor it replaces with
        // `CC 47 E3 0C`, turned as he was.
        ctx.field_26 = (heading as u16).wrapping_sub(0x800);
        if ctx.flags & HELD_HEIGHT_FLAG != 0 {
            ctx.field_8e = src_y.wrapping_neg();
        }
        if let Some(slot) = w.field_vm.executing_channel {
            w.npcs.positions.insert(slot, (x, z));
            w.npcs.motions.remove(&slot);
            w.npcs.headings.insert(slot, heading);
        }
    }

    // Op `0x38` simple path: the compass-LUT heading lands on the resolved
    // actor's `+0x26`. The extended `0xF8` (and a context that is the player)
    // turns the player; a placement channel stepping - its own script or a
    // poke on it - turns that placement; the inline talk runner turns the NPC
    // whose record it runs. Any other context turns itself: its own `+0x26`
    // takes the retail heading, which is what an object-bind context's draw
    // composes (`World::object_draw_turns`) - `town0c`'s exit rocks turn by
    // `38 83 00` in their bind prologue.
    // REF: FUN_801DE840 (case 0x38), FUN_8003C83C
    pub(super) fn face_compass(&mut self, ctx: &mut FieldCtx, index: u8, player: bool) {
        let Some(heading) =
            legaia_engine_field::man_field_scripts::facing_index_to_engine_heading(index)
        else {
            return;
        };
        if !player {
            // Engine space is retail + 0x800.
            ctx.field_26 = (heading as u16).wrapping_sub(0x800) & 0x0FFF;
        }
        let channel = self.world.field_vm.executing_channel;
        if player
            || (channel.is_none()
                && ctx.script_id == u16::from(legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET))
        {
            if let Some(slot) = self.world.player_actor_slot
                && let Some(actor) = self.world.actors.get_mut(slot as usize)
            {
                actor.move_state.render_26 = heading;
            }
            return;
        }
        if let Some(slot) = channel.or(self.world.dialog.stepping_inline_npc) {
            self.world.npcs.headings.insert(slot, heading);
        }
    }

    pub(super) fn ramp_ctx_slot(&mut self, ctx: &mut FieldCtx, sub: u8, target: i16, ticks: u16) {
        // Sub-8: a heading tween on a placement, from its live heading
        // (retail space) - the `FUN_8003C5F0` ramp the scheduler lerps.
        if sub == 8 {
            if let Some(record) = self.world.field_vm.executing_object {
                self.world.schedule_object_ramp(
                    record,
                    legaia_engine_field::object_tint::ObjectRampSlot::Heading26,
                    i32::from(ctx.field_26 as i16),
                    i32::from(target),
                    ticks,
                );
                return;
            }
            if let Some(HeadingOwner::Placement(slot)) = self.world.heading_owner(ctx) {
                use legaia_engine_motion_vm::ambient_motion::{RAMP_DEST_HEADING, Ramp, RampKind};
                let start = i32::from(self.world.npcs.heading(slot).wrapping_sub(0x800));
                let total = legaia_engine_motion_vm::ambient_motion::script_ramp_ticks(ticks);
                self.world.npcs.heading_ramps.install(Ramp {
                    dest: RAMP_DEST_HEADING,
                    owner: u32::from(slot),
                    start,
                    end: i32::from(target),
                    total,
                    remaining: total,
                    kind: RampKind::U16,
                });
            }
            return;
        }
        // Sub-2 / 3 / 4: the `+0x8E` height slot (which the actor tick's
        // `0x20000000` law turns into Y), and the `+0x24` / `+0x28` X / Z
        // Euler angles the actor draw composes. Retail schedules each on
        // whichever actor the op resolved, from that actor's live word
        // (`0x801E1214..0x801E1230`: `a1 = &s5+0x8E`, start `lh +0x8E`;
        // `0x801E124C..0x801E1268` for `+0x24`; `0x801E1284..0x801E12A0` for
        // `+0x28`; all kind 2, all through the scheduler exit `0x801E205C`)
        // - a placed object's actor (`chitei2`'s falling boulder), a
        // placement's (`rayman`'s bridge planks, `P2[7]`'s
        // `CC 54 42 00 FD F0 00`) or the player's.
        if matches!(sub, 2..=4) {
            use legaia_engine_field::object_tint::ObjectRampSlot;
            use legaia_engine_motion_vm::ambient_motion::{
                RAMP_DEST_HEIGHT, RAMP_DEST_PITCH, RAMP_DEST_ROLL, Ramp, RampKind,
            };
            let (dest, start, object_slot) = match sub {
                2 => (RAMP_DEST_HEIGHT, ctx.field_8e, ObjectRampSlot::Height8E),
                3 => (RAMP_DEST_PITCH, ctx.field_24, ObjectRampSlot::Pitch24),
                _ => (RAMP_DEST_ROLL, ctx.field_28, ObjectRampSlot::Roll28),
            };
            if let Some(record) = self.world.field_vm.executing_object {
                self.world.schedule_object_ramp(
                    record,
                    object_slot,
                    i32::from(start),
                    i32::from(target),
                    ticks,
                );
                return;
            }
            let total = legaia_engine_motion_vm::ambient_motion::script_ramp_ticks(ticks);
            let ramp = |owner: u32| Ramp {
                dest,
                owner,
                start: i32::from(start),
                end: i32::from(target),
                total,
                remaining: total,
                kind: RampKind::U16,
            };
            match self.world.heading_owner(ctx) {
                Some(HeadingOwner::Placement(slot)) => {
                    self.world.npcs.slot_ramps.install(ramp(u32::from(slot)));
                }
                Some(HeadingOwner::Player) => {
                    let owner = u32::from(legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET);
                    self.world.locomotion.player_slot_ramps.install(ramp(owner));
                }
                None => {}
            }
            return;
        }
        // Sub-1: the `+0x6A` clip rate, the halved word the VM hands in
        // (`0x801E11D4..0x801E11DC`: start `lh +0x6A`, `a1 = &s5+0x6A`, then
        // the scheduler exit `0x801E2054`, kind 2). `bubu2`'s possessed
        // villagers (`P1[2..=5]`) slow their header clip with
        // `4C 41 08 00 01 00`, a one-frame ramp to `4`; dropped, they shook
        // at the template's `8`, twice retail's speed.
        if sub == 1 {
            use legaia_engine_motion_vm::ambient_motion::{RAMP_DEST_RATE, Ramp, RampKind};
            if let Some(record) = self.world.field_vm.executing_object {
                self.world.schedule_object_ramp(
                    record,
                    legaia_engine_field::object_tint::ObjectRampSlot::Rate6A,
                    i32::from(ctx.field_6a),
                    i32::from(target),
                    ticks,
                );
            } else if let Some(HeadingOwner::Placement(slot)) = self.world.heading_owner(ctx) {
                let total = legaia_engine_motion_vm::ambient_motion::script_ramp_ticks(ticks);
                self.world.npcs.slot_ramps.install(Ramp {
                    dest: RAMP_DEST_RATE,
                    owner: u32::from(slot),
                    start: i32::from(ctx.field_6a),
                    end: i32::from(target),
                    total,
                    remaining: total,
                    kind: RampKind::U16,
                });
            }
            return;
        }
        if sub != 0 {
            return;
        }
        // Sub-0: the `+0x72` render scale. The arm (`0x801E118C..0x801E11A8`
        // in PROT 0897) is the sub-2 shape on another word: `a0 = s5` (the
        // resolved actor), `a1 = &s5+0x72`, start `lhu +0x72`, kind 2, end
        // and ticks on the stack, then the scheduler exit `0x801E205C`
        // (`jal 0x8003C5F0`). So any actor the op resolves grows or shrinks,
        // not only the player: `stone` P2[6] hides Gi with `CC 13 40 00 00
        // 00 00` and brings him in with `CC 13 40 00 10 08 00`, and a
        // player-only ramp left him at scale 0 for the whole confrontation.
        use legaia_engine_motion_vm::ambient_motion::{RAMP_DEST_SCALE, Ramp, RampKind};
        let total = legaia_engine_motion_vm::ambient_motion::script_ramp_ticks(ticks);
        if ctx.script_id != u16::from(legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET) {
            if let Some(record) = self.world.field_vm.executing_object {
                self.world.schedule_object_ramp(
                    record,
                    legaia_engine_field::object_tint::ObjectRampSlot::Scale72,
                    i32::from(ctx.field_72),
                    i32::from(target),
                    ticks,
                );
            } else if let Some(HeadingOwner::Placement(slot)) = self.world.heading_owner(ctx) {
                self.world.npcs.slot_ramps.install(Ramp {
                    dest: RAMP_DEST_SCALE,
                    owner: u32::from(slot),
                    start: i32::from(ctx.field_72),
                    end: i32::from(target),
                    total,
                    remaining: total,
                    kind: RampKind::U16,
                });
            }
            return;
        }
        self.world.locomotion.player_scale_ramps.install(Ramp {
            dest: RAMP_DEST_SCALE,
            owner: u32::from(legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET),
            start: i32::from(ctx.field_72),
            end: i32::from(target),
            total,
            remaining: total,
            kind: RampKind::U16,
        });
    }

    /// Op `0x43` sub-9 with a non-zero tick count - the three-axis eased
    /// move (`FUN_801DE698` allocating `0x801F2840`, tick `FUN_801DD4C4`).
    ///
    /// Retail passes `&target[+0x14]` as the start block, so the ease begins
    /// at the target's **live** position; the engine reads the same triple
    /// off whichever seat it resolves the ctx to.
    pub(super) fn tween_actor_position(
        &mut self,
        ctx: &mut FieldCtx,
        x: u16,
        y: u16,
        z: u16,
        ticks: u16,
    ) {
        use crate::world::{EasedMoveTarget, FieldEasedMove};
        let is_player = self.ctx_is_player(ctx);
        let (target, start) = if is_player {
            let slot = self.world.player_actor_slot;
            let seat = slot
                .and_then(|s| self.world.actors.get(s as usize))
                .map(|a| {
                    [
                        a.move_state.world_x,
                        a.physics.world_y,
                        a.move_state.world_z,
                    ]
                })
                .unwrap_or([ctx.world_x as i16, ctx.world_y as i16, ctx.world_z as i16]);
            (EasedMoveTarget::Player, seat)
        } else if let Some(placement) = self.world.field_vm.executing_channel {
            let seat = self
                .world
                .npcs
                .positions
                .get(&placement)
                .copied()
                .unwrap_or((ctx.world_x as i16, ctx.world_z as i16));
            (
                EasedMoveTarget::Placement(placement),
                [seat.0, ctx.world_y as i16, seat.1],
            )
        } else {
            // No addressable seat: retail would still allocate the actor and
            // write through a back-link the engine does not have. Dropping
            // the record is the honest outcome - a silent write to the wrong
            // actor would be worse than none.
            return;
        };
        // `FUN_801DE698` allocates the move's actor first, and a null from
        // the allocator (`beqz v1` at `0x801DE6D8`) seats nothing.
        if !self.world.actor_pool_has_room() {
            return;
        }
        self.world.field_vm.eased_moves.push(FieldEasedMove {
            target,
            target_flags: ctx.flags,
            ease: legaia_engine_field::field_actor_timers::EasedMove::spawn(
                start,
                [x as i16, y as i16, z as i16],
                ticks as i16,
            ),
        });
    }

    /// The list relink of the `0x23` and `4C 51` non-player arms
    /// (`0x801DECCC..0x801DECD4`, `0x801E1AA0..0x801E1AA8`), on the placement
    /// the op is seating. An op aimed at the player or a placed object moves
    /// no ambient channel.
    fn relink_seated_placement(&mut self, ctx: &FieldCtx, is_player: bool) {
        if is_player || self.world.field_vm.executing_object.is_some() {
            return;
        }
        if let Some(HeadingOwner::Placement(slot)) = self.world.heading_owner(ctx) {
            self.world.relink_placement_for_seat(slot);
        }
    }

    pub(super) fn move_to(
        &mut self,
        ctx: &mut FieldCtx,
        world_x: u16,
        world_z: u16,
        is_player: bool,
    ) {
        // The VM's `is_player` is the bit; retail's is an identity compare.
        let is_player = is_player && self.ctx_is_player(ctx);
        // The floor gate ahead of both arms (`0x801DEC28..0x801DEC68`): the
        // seat's floor sample `FUN_80019278` into the context's `+0x16`.
        if legaia_engine_vm::field::dispatch_leaves::op23_refloors(
            ctx.flags,
            self.world.party.scene_save_allowed,
        ) {
            ctx.world_y = self
                .world
                .sample_field_floor_height(i32::from(world_x as i16), i32::from(world_z as i16))
                as i16 as u16;
            // The sampler rewrites the near-bucket bit too, and a height hold
            // raised after it (`0x20000000`) keeps what this seat left:
            // `urudre2`'s carried figure (flat `44`) is parked with
            // `A3 2C 7F 7F` and flown in under the hold, ten buckets nearer.
            self.world.seat_floor_sample_sort_bit(ctx, world_x, world_z);
        }
        self.relink_seated_placement(ctx, is_player);
        // Scene-entry spawn-prologue pre-run: the record seats ITS OWN actor
        // (the VM already wrote the channel ctx position; the pre-run's
        // write-through surfaces it). Never yank the player from here - a
        // prologue that flips its own ctx class bit would otherwise
        // teleport the player to the record's seat at scene load (seen as
        // `suimon`'s cold spawn landing in the off-map hide box).
        if self.world.field_vm.entry_prerun {
            let _ = ctx;
            return;
        }
        // **A spawned record's `0x23` belongs to its own channel, never to
        // the player.** Retail does not pick the player arm off a ctx class
        // bit: `0x801DEC7C bne s5,v0` compares the executing ctx **pointer**
        // against the player context `_DAT_8007C364` (`0x8007C348 + 0x1C`),
        // and only that identity reaches the camera re-centre `func_0x80017EC8`
        // (`0x801DEC84..0x801DECA8`); every other ctx falls to `0x801DECAC`,
        // the `+0x8C`/`+0x8D` facing + movement-init arm on **that** actor.
        // The port derives `is_player` from `ctx.flags & 0x1000000`, which a
        // spawned partition-2 record's context inherits - so without this arm
        // a scene-arrival record's `0x23` yanked the player wherever the
        // record seated its own actor, the hide box `(127,127)` included.
        // This is the same law [`Self::run_to_tile`] already carries
        // for the `4C 51` form; the slice's write-through surfaces the move
        // into the placement-keyed NPC state.
        // REF: FUN_8003C83C (cross-context target resolve)
        if self.world.field_vm.in_spawned_record_slice
            && let Some(_slot) = self.world.field_vm.executing_channel
        {
            ctx.world_x = world_x;
            ctx.world_z = world_z;
            return;
        }
        // Player path: also propagate to the active actor slot's
        // move_state so the renderer / collision layer sees the teleport.
        // The seat is re-floored as the system script's `A3 F8` is
        // (`World::step_field_player_move_to`): a door's landing is a sub-area
        // of the same grid at its own elevation (`tower`'s floors).
        if is_player && let Some(slot) = self.world.player_actor_slot {
            let y = self
                .world
                .sample_field_floor_height(i32::from(world_x as i16), i32::from(world_z as i16))
                as i16;
            if let Some(actor) = self.world.actors.get_mut(slot as usize) {
                actor.move_state.world_x = world_x as i16;
                actor.move_state.world_z = world_z as i16;
                // The floor gate skips an actor under the script-held height
                // `0x20000000` (`0x801DEC28..0x801DEC68`, as the `4C 51`
                // seat's): `deroa` `P2[9]` hides Vahn with `A3 F8 0A A3`
                // while his law holds `Y = 1470`, which retail's film keeps.
                if actor.move_state.flags & crate::world::field_loop::PLAYER_Y_FROM_8E == 0 {
                    actor.move_state.world_y = y;
                }
            }
            // A seat is not a step: the motion diff starts over from it, so
            // the port's walk for a script-moved body does not start. In
            // `station3` `P2[54]` (`A3 F8 4F 35`, one tile over) the retail
            // film keeps the idle clip running through the seat.
            self.world
                .locomotion
                .motion_prev
                .insert(slot, (world_x as i16, world_z as i16));
        }
        // The player arm's camera re-centre, `FUN_80017EC8(op[1] & 0x7F,
        // op[2] & 0x7F, ..)` at `0x801DEC9C`: re-latch the region box on the
        // operand tile and re-plan the windowed static-object list. The
        // operand tile is `(world - 0x40) >> 7` of the seat (the half-tile bit
        // only adds `+0x40`).
        // REF: FUN_80017EC8
        if is_player {
            self.world.settle_player_motion();
            self.world.recentre_field_window(
                (i32::from(world_x) - 0x40) >> 7,
                (i32::from(world_z) - 0x40) >> 7,
            );
        }
        let _ = ctx;
        self.world.pending_field_events.push(FieldEvent::MoveTo {
            world_x,
            world_z,
            is_player,
        });
    }

    pub(super) fn exec_move(&mut self, ctx: &mut FieldCtx, move_id: u8) {
        // A cross-context ExecMove against an NPC channel (`A2 <id>
        // <move_id>`): retail's `0x22` arm (`0x801DE998..0x801DEAB8`) stores
        // the id in the actor's anim slot `+0x5C`, `+0x5E = 0xFFFE`, and calls
        // the anim clock (`FUN_800204F8`), which restarts and plays the
        // named clip (scene-bundle record `id - 1`, the same `+0x5C` id space
        // the placement anim byte seeds). Surface it as an anim cue so the
        // windowed host re-targets the NPC's clip player - this is what makes
        // Mei visibly WALK (clip 61) then idle (clip 60) through her town01
        // walk-on beat instead of sliding in a frozen pose.
        // REF: FUN_801DE840, FUN_800204F8
        //
        // Aimed at a `.MAP` placed object's actor (`A2 <record> <clip>`), the
        // same op re-points that prop's clip: `+0x5E = 0xFFFE` forces the anim
        // tick's re-point (`0x8002057C`), which zeroes the cursor, and the
        // tick then plays under the actor's own `+0x62` / `+0x6A` - the words
        // the record's preceding `AC`/`AB` and `4C 41` pokes just set.
        // `chitei2`'s rescue beat opens the drain pipe this way (P2[16]:
        // `CC 01 41 20`, `AC 01 07`, `AB 01 03`, `AC 01 01`, `A2 01 02` - clear
        // reverse, clamp, release the spawn hold, play clip 2 once).
        if let Some(record) = self.world.field_vm.executing_object {
            self.world
                .play_object_prop_clip(record, move_id, ctx.local_flags, ctx.field_6a);
        }
        if let Some(slot) = self.world.field_vm.executing_channel {
            // `+0x5E = 0xFFFE` on the NPC arm too (`0x801DEAAC`): the clip
            // restarts even when it is the one playing.
            self.restart_run_clip(ctx, slot, move_id, true);
            self.world.seat_npc_run_anim(slot, move_id);
            if self.world.field_vm.entry_prerun && !self.world.field_vm.respawn_rerun {
                // The arm's own consumer call (`0x801DEAB4`).
                self.world
                    .note_prologue_seat_step(slot, move_id, ctx.local_flags, ctx.field_6a);
            }
            if move_id != 0 {
                self.world
                    .npcs
                    .poke_flags
                    .insert(slot, (ctx.local_flags, ctx.field_6a));
            }
            self.world.script_npc_move(slot, move_id);
            let party_bank =
                ctx.flags & legaia_engine_field::field_player_clip::PARTY_BANK_FLAG != 0;
            if let Some(flags) = self.world.bind_npc_scene_clip(
                slot,
                move_id,
                party_bank,
                ctx.local_flags,
                ctx.field_6a,
            ) {
                ctx.local_flags = flags;
            }
        }
        self.world
            .pending_field_events
            .push(FieldEvent::ExecMove { move_id });
    }

    /// Op `0x4C` nibble-5 sub-1 - the retail "NPC run" primitive, which is a
    /// **teleport plus a move-anim start** (`FUN_80024E08` writes the target
    /// position outright and kicks the walk animation), not a glide.
    ///
    /// Dispatched **cross-context into the player channel** (`CC F8 51 …`) it
    /// is one of the two op forms retail uses to reposition the *player* - the
    /// other being the bare `0x23` MOVE_TO. Door records, scene-entry records
    /// and cutscene beats all use it (e.g. Rim Elm's in-house beat seats the
    /// player at its interior tile with `CC F8 51 61 0A …`), so dropping the
    /// player arm silently voids a whole class of doors and arrivals.
    ///
    /// The operand's `depth` byte carries the arrival facing in its low nibble
    /// (the dispatcher indexes the SCUS compass LUT at `0x80073F04`), the same
    /// LUT the paired `0x38` CAM_CFG uses.
    // PORT: FUN_801DE840 (nibble-5 sub-1: position write + heading LUT + move-anim)
    pub(super) fn run_to_tile(
        &mut self,
        ctx: &mut FieldCtx,
        world_x: u16,
        world_z: u16,
        depth_byte: u8,
        move_id: u8,
        is_player: bool,
    ) {
        // The VM's `is_player` is the bit; retail's is an identity compare
        // (`0x801E1954`).
        let is_player = is_player && self.ctx_is_player(ctx);
        self.relink_seated_placement(ctx, is_player);
        // The actor words every arm writes ahead of the seat (the player arm
        // writes the same words below, on the player's own state):
        // the depth byte's bit 7 sets or clears the party-bank bit
        // `0x01000000` of `+0x10` (`0x801E1828..0x801E1858`), the anim
        // control word `+0x62` drops hold / clamp / reverse (`andi 0xFF75`
        // at `0x801E1864`), and the NPC arm stores byte `+4` into `+0x5C`
        // with `+0x5E = -2` and binds it through `FUN_800204F8`
        // (`0x801E1A8C..0x801E1A9C`). So the op always leaves a looping
        // clip of the named move playing, out of the bank the depth byte
        // names - on the install pre-run and a cutscene's cross-context
        // poke as much as on a live channel. The player arm picks its own
        // clip (`field_player_script_clip` below).
        // REF: FUN_800204F8
        if !is_player {
            let party = legaia_engine_field::field_player_clip::PARTY_BANK_FLAG;
            if depth_byte & 0x80 != 0 {
                ctx.flags |= party;
            } else {
                ctx.flags &= !party;
            }
            ctx.local_flags &= !(legaia_engine_scene::field_env::ANIM_HOLD
                | legaia_engine_scene::field_env::ANIM_CLAMP
                | legaia_engine_scene::field_env::ANIM_REVERSE);
            ctx.move_id = u16::from(move_id);
        }
        // Aimed at a `.MAP` placed object's actor: the same arm, tile into
        // `+0x14` / `+0x18` (`0x801E1880`, `0x801E1898`), LUT heading into
        // `+0x26` (`0x801E1900`), a floor re-sample under `0x20200` and never
        // under `0x20000000` (`0x801E1904..0x801E1940`), and the clip bind.
        // Retail's draw reads the actor, so a record a prologue parks stands
        // where this seats it: `son`'s sky, `P0[5]`, opens `23 7F 7F` and the
        // cutscene seats it with `CC 05 51 08 10 05 00`.
        // REF: FUN_801D5630 (the object's bind), FUN_800204F8
        if let Some(record) = self.world.field_vm.executing_object {
            ctx.world_x = world_x;
            ctx.world_z = world_z;
            self.face_compass(ctx, depth_byte & 0xF, false);
            if self.world.seat_refloors(ctx.flags) {
                ctx.world_y = self
                    .world
                    .sample_field_floor_height(i32::from(world_x as i16), i32::from(world_z as i16))
                    as u16;
            }
            self.world.seat_floor_sample_sort_bit(ctx, world_x, world_z);
            self.world
                .play_object_prop_clip(record, move_id, ctx.local_flags, ctx.field_6a);
            return;
        }
        // Scene-entry spawn-prologue pre-run
        // ([`World::pre_run_field_channel_prologues`]): the record's own
        // `4C 51` is the actor's initial SEAT - retail's install pre-run
        // walks the actor there before the scene fades in, and the settled
        // retail position equals the op target exactly (town01 actor-list
        // pin). Write it through the channel ctx (including the
        // parked-sentinel despawn, `(127,127)` -> the off-map hide box) so
        // the pre-run's write-through + route invalidation see it. Scoped to
        // the pre-run: live channel stepping keeps its previous semantics.
        // The player arm is suppressed too - at install the op belongs to
        // the spawned actor, and a record whose ctx carries the player-class
        // bit must not yank the player at scene load (see `move_to`).
        if self.world.field_vm.entry_prerun {
            ctx.world_x = world_x;
            ctx.world_z = world_z;
            // The arm's floor sample runs here too, ahead of whatever the
            // prologue does next: a hold raised after the seat (`koin1b`
            // `P1[4]`, `4C 51 9F 8F 07 2A` then `31 1D`) keeps the draw-order
            // bit the seat's cell gave.
            if self.world.seat_refloors(ctx.flags) {
                ctx.world_y = self
                    .world
                    .sample_field_floor_height(i32::from(world_x as i16), i32::from(world_z as i16))
                    as u16;
            }
            self.world.seat_floor_sample_sort_bit(ctx, world_x, world_z);
            // The case-5 sub-1 body stores the LUT heading into `+0x26`
            // (`0x801E1900`) along with the tile, on whichever story arm
            // the prologue took. The load-time facing seed reads the first
            // nibble a linear walk meets, which is another arm's when the
            // arms seat the actor differently: `town01` `P1[34]` stands at
            // `(98, 15)` facing index 0 on its `0x226` arm, and the seed had
            // turned it to the `(96, 58)` arm's index 7.
            if let Some(slot) = self.world.field_vm.executing_channel
                && let Some(heading) =
                    legaia_engine_field::man_field_scripts::facing_index_to_engine_heading(
                        depth_byte & 0xF,
                    )
            {
                self.world.npcs.headings.insert(slot, heading);
            }
            // The arm's restart (`0x801E1A90..0x801E1A9C`) zeroes the clip
            // phase the spawner seated on the header clip just before the
            // slice: a prologue-seated villager starts its idle at frame 0.
            if let Some(slot) = self.world.field_vm.executing_channel {
                // A `4C C3` re-seat re-runs the section mid-scene, on an actor
                // whose clip is live: the arm's bind (`jal 0x800204F8` behind
                // the `+0x5E = -2` store) replaces whatever it plays, as on a
                // live channel. `rayman` `P2[17]` re-seats the woman and man
                // `P2[7]` left on their run clips (`A2 1A 2F`, `A2 19 21`);
                // their sections' `4C 51 .. 30` / `4C 51 .. 1F` stand them in
                // their idles, and without the bind they ran on the spot. The
                // install pre-run leaves the bind to the hosts' header clip.
                if self.world.field_vm.respawn_rerun {
                    self.restart_run_clip(ctx, slot, move_id, true);
                    self.world.seat_npc_run_anim(slot, move_id);
                    self.world.script_npc_move(slot, move_id);
                    self.bind_run_clip(ctx, slot, move_id);
                } else {
                    self.restart_run_clip(ctx, slot, move_id, false);
                    self.world.note_prologue_seat_step(
                        slot,
                        move_id,
                        ctx.local_flags,
                        ctx.field_6a,
                    );
                    if move_id == 0 {
                        self.world.stop_npc_move(slot);
                    }
                }
            }
            return;
        }
        // A spawned partition-2 record's channel poke (the modal cutscene
        // timeline / a concurrent helper context driving a resolved
        // channel): SEAT the target exactly. Retail dispatches the run via
        // the move table and the settled position equals the op target -
        // the same pin as the entry pre-run. This is the town01 Mei
        // walk-on beat's `CC 46 51 11 1D 00 3C` (seat placement 34 at the
        // Vahn's-house door tile (17,29)); dropping it left Mei standing in
        // her own house across town, invisible to the conversation. The
        // (127,127) hide-box park writes through too - a record hiding an
        // actor is a despawn the render must see. `ctx` is the TARGET
        // channel's context here; the slice's write-through surfaces the
        // move into the placement-keyed NPC state.
        // REF: FUN_8003C83C (cross-context target resolve)
        if self.world.field_vm.in_spawned_record_slice
            && let Some(slot) = self.world.field_vm.executing_channel
        {
            ctx.world_x = world_x;
            ctx.world_z = world_z;
            // Publish the seat NOW, not at the slice's end-of-frame
            // write-through: retail writes the actor's `+0x14`/`+0x18`
            // directly, so a `C7 <id> ..` walk later in the SAME slice starts
            // from here. Surfacing it only at slice end left the walk to read
            // the previous position - the off-map hide box for an actor a
            // cutscene places and then walks (`rugi`, `bylon`, `conc3`, ...),
            // which then glided across the whole map.
            self.world
                .npcs
                .positions
                .insert(slot, (world_x as i16, world_z as i16));
            self.world.npcs.motions.remove(&slot);
            if let Some(heading) =
                legaia_engine_field::man_field_scripts::facing_index_to_engine_heading(
                    depth_byte & 0xF,
                )
            {
                self.world.npcs.headings.insert(slot, heading);
            }
            // The poke binds byte `+4` like any other NPC arm: a party
            // member a cutscene seats and then walks (`korout` `P2[3]`'s
            // `CC 09 51 .. 0A` / `CC 0A 51 .. 0F` ahead of their `C1`
            // legs) plays its walk clip instead of gliding in the idle.
            self.restart_run_clip(ctx, slot, move_id, true);
            self.world.seat_npc_run_anim(slot, move_id);
            self.world.script_npc_move(slot, move_id);
            self.bind_run_clip(ctx, slot, move_id);
            self.world.seat_npc_floor_resample(slot, ctx.flags);
            self.world.seat_floor_sample_sort_bit(ctx, world_x, world_z);
            return;
        }
        // The parked-sentinel tile (127,127) decodes to (0x3FC0, 0x3FC0).
        // On an NPC it is an ordinary seat: the arm writes it to `+0x14` /
        // `+0x18` like any tile (`0x801E1880`, `0x801E1898`) and the cull
        // hides an actor that far off the map, so the seat below parks the
        // placement in the hide box. `town01`'s blackboard tour hides the
        // villagers around the map this way (`P1[51]`, `CC 31 51 7F 7F ..`)
        // and re-seats them with `CC 31 C3` after it. On the player it is
        // the same seat: the arm stores the tile before the identity compare
        // that splits the player arm off (`0x801E1954`), and the player arm
        // then re-centres on the operand tile (`0x801E1A58`). `map01`
        // `P2[29]` hides Vahn this way (`CC F8 51 7F 7F 80 02`) before its
        // pan from the Genesis Tree's light to Drake Castle; leaving him on
        // his arrival tile drew him outside the castle under the pan.
        if is_player {
            // The words every arm writes ahead of the seat land on the player
            // too: `s5` is the resolved actor, and the identity compare that
            // splits the player arm off (`0x801E1954`) comes after them. The
            // depth byte's bit 7 is the party-bank bit the pick below reads
            // (`0x801E1828..0x801E1858`), so a seat with it clear binds scene
            // record `move_id - 1` rather than striding into the leader's
            // bank: `rugi` `P2[72]` flies Vahn in on scene clip 7
            // (`CC F8 51 22 52 04 07`) beside Noa's 33 and Gala's 16, and
            // restores the bit with `B1 F8 18` before its `A2 F8 02`. The
            // `+0x62` mask (`andi 0xFF75`, `0x801E1864`) drops hold, clamp
            // and reverse.
            self.world.locomotion.player_party_bank = depth_byte & 0x80 != 0;
            if let Some(slot) = self.world.player_actor_slot
                && let Some(actor) = self.world.actors.get_mut(slot as usize)
            {
                actor.move_state.local_flags &= !(legaia_engine_scene::field_env::ANIM_HOLD
                    | legaia_engine_scene::field_env::ANIM_CLAMP
                    | legaia_engine_scene::field_env::ANIM_REVERSE);
            }
            // The player arm then aims its move id at the player's clip
            // (`0x801E1954..0x801E1A3C`: clip base + pick + bind). It stores
            // `-2` over the bound id `+0x5E` first (`0x801E1964`), as op
            // `0x22` does, so the clip already playing starts again.
            let pick = self.world.field_player_script_clip(move_id);
            self.world.seat_player_poked_party_clip(&pick);
            // The floor sample sits ahead of the identity split and skips an
            // actor under the script-held height `0x20000000`
            // (`bne v0,zero,0x801E1948` at `0x801E190C`): the player keeps
            // the `-(+0x8E)` an op `4C 42` sub-2 just pinned. `deroa`
            // `P2[9]` seats Vahn at `+0x0D26` with the law up after
            // `CC F8 42 4C FF`, and retail's film holds him at `Y = 180`
            // on the seat's frame, where a re-sample dropped him to the
            // floor for a vsync. (Only the law's half of the gate: the
            // class-bit half is not read off the player here.)
            let y = self
                .world
                .sample_field_floor_height(i32::from(world_x as i16), i32::from(world_z as i16))
                as i16;
            if let Some(slot) = self.world.player_actor_slot
                && let Some(actor) = self.world.actors.get_mut(slot as usize)
            {
                actor.move_state.world_x = world_x as i16;
                actor.move_state.world_z = world_z as i16;
                if actor.move_state.flags & crate::world::field_loop::PLAYER_Y_FROM_8E == 0 {
                    actor.move_state.world_y = y;
                }
                if let Some(heading) =
                    legaia_engine_field::man_field_scripts::facing_index_to_engine_heading(
                        depth_byte & 0xF,
                    )
                {
                    actor.move_state.render_26 = heading;
                }
            }
            self.world.settle_player_motion();
            // The same re-centre the `0x23` player arm makes, from the `4C 51`
            // player arm: `FUN_80017EC8(op[1] & 0x7F, op[2] & 0x7F, ..)` at
            // `0x801E1A58`.
            // REF: FUN_80017EC8
            self.world.recentre_field_window(
                (i32::from(world_x) - 0x40) >> 7,
                (i32::from(world_z) - 0x40) >> 7,
            );
            self.world.pending_field_events.push(FieldEvent::MoveTo {
                world_x,
                world_z,
                is_player: true,
            });
            return;
        }
        // The talker's interaction prologue (the inline dialogue runner) or a
        // live channel stepping its own script: the same SEAT as above. The
        // case-5 sub-1 body stores the tile straight into the actor
        // (`sh v0,0x14(s5)` at `0x801E1880`, `sh v0,0x18(s5)` at
        // `0x801E1898`) and its LUT heading into `+0x26` (`0x801E1900`); no
        // walk kernel is armed, so the NPC appears on the tile rather than
        // gliding to it. Byte `+4` still picks the move clip.
        if let Some(slot) = self
            .world
            .dialog
            .stepping_inline_npc
            .or(self.world.field_vm.executing_channel)
        {
            ctx.world_x = world_x;
            ctx.world_z = world_z;
            if let Some(pos) = self.world.npcs.positions.get_mut(&slot) {
                *pos = (world_x as i16, world_z as i16);
                self.world.npcs.motions.remove(&slot);
                if let Some(heading) =
                    legaia_engine_field::man_field_scripts::facing_index_to_engine_heading(
                        depth_byte & 0xF,
                    )
                {
                    self.world.npcs.headings.insert(slot, heading);
                }
                self.restart_run_clip(ctx, slot, move_id, true);
                self.world.seat_npc_run_anim(slot, move_id);
                self.world.script_npc_move(slot, move_id);
                self.bind_run_clip(ctx, slot, move_id);
                self.world.seat_npc_floor_resample(slot, ctx.flags);
                self.world.seat_floor_sample_sort_bit(ctx, world_x, world_z);
            }
        }
    }

    /// The `4C 51` NPC arm's clip bind, at the op: byte `+4` into `+0x5C`
    /// with `+0x5E = -2`, then `FUN_800204F8` (`0x801E1A8C..0x801E1AB4`) -
    /// the same binder an `A2` ExecMove reaches, so the clip's cursor (and
    /// the end latch `+0x62 & 0x100` a record spins on) belongs to the world
    /// from the seat on, not from the host's next cue drain. `edkorout`'s
    /// window shot needs it: `P2[0]` seats placement 9 on move `21`
    /// (`CC 09 51 BB 45 05 15`), clears its end latch and spins `AD 09 08`
    /// until that clip ends - about 95 vsyncs in a retail log of the actor's
    /// `+0x68` cursor - before it plays move `22`; with no world cursor the
    /// spin stepped past at once and every later beat ran 95 vsyncs early.
    /// REF: FUN_800204F8, FUN_801DE840 (`0x801E1A68..0x801E1AB4`)
    /// The seat's and ExecMove's forced restart ([`World::restart_npc_clip`]);
    /// `rebind` when [`Self::bind_run_clip`] or the ExecMove bind follows.
    fn restart_run_clip(&mut self, ctx: &FieldCtx, slot: u8, move_id: u8, rebind: bool) {
        let party_bank = ctx.flags & legaia_engine_field::field_player_clip::PARTY_BANK_FLAG != 0;
        self.world
            .restart_npc_clip(slot, move_id, party_bank, rebind);
    }

    fn bind_run_clip(&mut self, ctx: &mut FieldCtx, slot: u8, move_id: u8) {
        let party_bank = ctx.flags & legaia_engine_field::field_player_clip::PARTY_BANK_FLAG != 0;
        if let Some(flags) =
            self.world
                .bind_npc_scene_clip(slot, move_id, party_bank, ctx.local_flags, ctx.field_6a)
        {
            ctx.local_flags = flags;
        }
    }
}

#[cfg(feature = "test-drivers")]
impl World {
    /// Op `0x43` sub-9's eased move on the player context towards `end` over
    /// `ticks`: the move it seated, `None` when it seated nothing.
    pub fn drive_eased_move_spawn(
        &mut self,
        end: [u16; 3],
        ticks: u16,
    ) -> Option<legaia_engine_field::field_actor_timers::EasedMove> {
        let mut ctx = FieldCtx {
            flags: legaia_engine_field::field_player_clip::PARTY_BANK_FLAG,
            ..FieldCtx::default()
        };
        let before = self.field_vm.eased_moves.len();
        FieldHostImpl { world: self }.tween_actor_position(&mut ctx, end[0], end[1], end[2], ticks);
        (self.field_vm.eased_moves.len() > before)
            .then(|| self.field_vm.eased_moves.last().map(|m| m.ease))
            .flatten()
    }

    /// Placement `slot`'s held glide height, after seating `set` when given:
    /// what the seat's floor re-sample drops.
    pub fn drive_glide_y(&mut self, slot: u8, set: Option<i16>) -> Option<i16> {
        if let Some(y) = set {
            self.npcs.glide_y.insert(slot, y);
        }
        self.npcs.glide_y.get(&slot).copied()
    }
}

impl World {
    /// The seat's floor re-sample on a placement NPC (op `4C 51`, the
    /// case-5 sub-1 body at `0x801E1904..0x801E1940`): `+0x16` takes the
    /// floor under the new tile (`FUN_80019278`) when `+0x10` carries a
    /// `0x20200` bit - every placement does, the seater's class bit
    /// `0x20000` - and never under the script-held height `0x20000000`.
    ///
    /// The port keeps a placement's Y as a held glide height
    /// (`FieldNpcState::glide_y`) or, with none held, the live floor sample,
    /// so the re-sample drops the held height: the next draw stands the NPC
    /// on the floor it was seated on. Kept, it carried the old height across
    /// the seat for as long as the cull held it - `town01` P2[4] leaves Mei
    /// gliding at her front door, P2[5] seats her in Vahn's house, and she
    /// hung in the air above the table for the whole measuring beat.
    ///
    /// REF: FUN_801DE840 (0x801E1904..0x801E1940), FUN_80019278, FUN_8003BC08
    pub(crate) fn seat_npc_floor_resample(&mut self, slot: u8, ctx_flags: u32) {
        if self.seat_refloors(ctx_flags) {
            self.npcs.glide_y.remove(&slot);
        }
    }

    /// The seat's floor gate (`0x801E1904..0x801E1934`), op `0x23`'s shape:
    /// never under the script-held height `0x20000000`, else under a class
    /// bit of `0x20200` or the scene's overworld byte `_DAT_8007B6A8`
    /// (`lbu v0,-0x4958(v0)` / `beq v0,zero` at `0x801E1928..0x801E1930`,
    /// `PartyState::scene_save_allowed`, raised on the kingdom world maps).
    ///
    /// REF: FUN_801DE840 (0x801E1904..0x801E1934)
    pub(crate) fn seat_refloors(&self, ctx_flags: u32) -> bool {
        legaia_engine_vm::field::dispatch_leaves::op23_refloors(
            ctx_flags,
            self.party.scene_save_allowed,
        )
    }
    /// The draw-order half of the seat's floor re-sample. The seat calls the
    /// floor sampler `FUN_80019278` on the actor (`jal` at `0x801E1938`) on
    /// the same gate as the height write ([`World::seat_refloors`]) - and
    /// the sampler rewrites the actor's near-bucket bit `0x800000` before it
    /// reads any height (`0x800192F8..0x80019350`). The actor
    /// draw links an actor carrying the bit ten ordering-table buckets
    /// nearer ([`World::near_bucket_npcs`]).
    ///
    /// That is how a seated actor paints over the furniture it sits in:
    /// `dolk2` `P2[7]` seats King Drake on his throne with
    /// `CC 46 51 49 78 00 0C`, the throne tile `(73, 120)` lacks `0x1000`,
    /// and the seated pose's pelvis stands inside the throne's back, so
    /// without the bit the back buried him for the whole audience.
    ///
    /// REF: FUN_801DE840 (0x801E1904..0x801E1940), FUN_80019278
    pub(crate) fn seat_floor_sample_sort_bit(
        &self,
        ctx: &mut legaia_engine_vm::field::FieldCtx,
        world_x: u16,
        world_z: u16,
    ) {
        if !self.seat_refloors(ctx.flags) {
            return;
        }
        ctx.flags = self.floor_sampler_sort_flags(
            ctx.flags,
            i32::from(world_x as i16),
            i32::from(world_z as i16),
        );
    }

    /// `FUN_80019278`'s rewrite of the sampled actor's `+0x10`
    /// (`0x800192F8..0x80019350`): a negative word takes the near-bucket bit
    /// `0x800000` outright; otherwise the bit is cleared and set again when
    /// the object-grid cell under `(x, z)` lacks `0x1000` (the `0x1800 ==
    /// 0x800` re-test after it implies the same).
    // PORT: FUN_80019278 (the +0x10 near-bucket rewrite, 0x800192F8..0x80019350)
    pub fn floor_sampler_sort_flags(&self, flags: u32, x: i32, z: i32) -> u32 {
        const NEAR: u32 = 0x0080_0000;
        if flags & 0x8000_0000 != 0 {
            return flags | NEAR;
        }
        let flags = flags & !NEAR;
        if self.player_near_buckets(x, z) {
            flags | NEAR
        } else {
            flags
        }
    }
}

#[cfg(test)]
mod seat_and_cursor_tests {
    use crate::world::World;
    use crate::world::vm_hosts::{FieldHostImpl, field_step_routed};
    use legaia_engine_vm::field::{FieldCtx, StepResult};

    fn clip(cursor: i16) -> legaia_engine_scene::field_env::PropAnim {
        legaia_engine_scene::field_env::PropAnim {
            anim_id: 1,
            frames: 30,
            scaled_step: false,
            step_div: 2,
            cursor,
            flags: 0,
            rate: 16,
        }
    }

    /// `4C 8C` reads the actor's clip cursor `+0x68`, which the port keeps on
    /// the actor's clip state: a placement whose clip has moved advances, one
    /// on frame 0 takes the skip.
    #[test]
    fn op_4c_8c_reads_the_placements_clip_cursor() {
        let op = [0x4C, 0x8C, 0x05, 0x00];
        let mut w = World::new();
        w.field_vm.executing_channel = Some(5);
        w.npcs.clip_cursors.insert(5, clip(479));
        let mut ctx = FieldCtx::default();
        let r = field_step_routed(&mut FieldHostImpl { world: &mut w }, &mut ctx, &op, 0);
        assert_eq!(r, StepResult::Advance { next_pc: 4 });
        w.npcs.clip_cursors.insert(5, clip(0));
        let r = field_step_routed(&mut FieldHostImpl { world: &mut w }, &mut ctx, &op, 0);
        assert_eq!(r, StepResult::Advance { next_pc: 7 });
    }

    /// Op `0x23`'s sampler (`jal 0x80019278` at `0x801DEC60`) rewrites the
    /// near-bucket bit too, so an actor parked at the hide box carries it and a
    /// height hold raised over the park keeps it.
    #[test]
    fn a_move_rewrites_the_near_bucket_bit_from_the_cell() {
        const NEAR: u32 = 0x0080_0000;
        const CLASS: u32 = legaia_engine_field::field_channels::PLACEMENT_CLASS_BIT;
        let moved = |cell: u16, flags: u32| {
            let mut w = World::new();
            w.terrain.object_cells = vec![cell; 0x4000];
            w.npcs.positions.insert(44, (6336, 4544));
            w.field_vm.in_spawned_record_slice = true;
            w.field_vm.executing_channel = Some(44);
            let mut ctx = FieldCtx {
                flags,
                ..FieldCtx::default()
            };
            let op = [0x23, 0x7F, 0x7F];
            let r = field_step_routed(&mut FieldHostImpl { world: &mut w }, &mut ctx, &op, 0);
            assert!(matches!(r, StepResult::Advance { .. }));
            ctx.flags & NEAR
        };
        assert_eq!(moved(0x0800, CLASS), NEAR);
        assert_eq!(moved(0x1000, CLASS | NEAR), 0);
        assert_eq!(moved(0x1000, CLASS | NEAR | 0x2000_0000), NEAR);
    }

    /// A cutscene's `4C 51` seat re-samples the placement's floor: a held
    /// glide height does not follow it to the new tile, unless the script
    /// holds the height itself (`0x20000000`). The gate is op `0x23`'s: a
    /// class bit of `0x20200` (the seater's `0x20000` on every placement) or
    /// the scene's overworld byte opens it.
    #[test]
    fn a_seat_drops_the_held_height() {
        let mut w = World::new();
        w.npcs.positions.insert(34, (2240, 3776));
        w.npcs.glide_y.insert(34, -96);
        w.field_vm.in_spawned_record_slice = true;
        w.field_vm.executing_channel = Some(34);
        let mut ctx = FieldCtx {
            flags: legaia_engine_field::field_channels::PLACEMENT_CLASS_BIT,
            ..FieldCtx::default()
        };
        let op = [0x4C, 0x51, 0x62, 0x8E, 0x01, 0x3E];
        let r = field_step_routed(&mut FieldHostImpl { world: &mut w }, &mut ctx, &op, 0);
        assert!(matches!(r, StepResult::Advance { .. }));
        assert_eq!(w.npcs.positions.get(&34), Some(&(12608, 1920)));
        assert!(!w.npcs.glide_y.contains_key(&34));

        w.npcs.glide_y.insert(34, -480);
        let mut held = FieldCtx {
            flags: 0x2000_0000 | legaia_engine_field::field_channels::PLACEMENT_CLASS_BIT,
            ..FieldCtx::default()
        };
        field_step_routed(&mut FieldHostImpl { world: &mut w }, &mut held, &op, 0);
        assert_eq!(w.npcs.glide_y.get(&34), Some(&-480));

        // No class bit: only the overworld byte re-floors.
        let mut bare = FieldCtx::default();
        field_step_routed(&mut FieldHostImpl { world: &mut w }, &mut bare, &op, 0);
        assert_eq!(w.npcs.glide_y.get(&34), Some(&-480));
        w.party.scene_save_allowed = true;
        let mut bare = FieldCtx::default();
        field_step_routed(&mut FieldHostImpl { world: &mut w }, &mut bare, &op, 0);
        assert!(!w.npcs.glide_y.contains_key(&34));
    }

    /// The seat of a spawn section samples the floor as any other does, so a
    /// height hold raised behind it keeps the bit (`koin1b` `P1[4]`), and an
    /// arc's arm samples its landing tile under the hold itself.
    #[test]
    fn an_entry_seat_and_an_arc_leave_the_cell_s_near_bucket_bit() {
        const NEAR: u32 = 0x0080_0000;
        const CLASS: u32 = legaia_engine_field::field_channels::PLACEMENT_CLASS_BIT;
        let run = |cell: u16, flags: u32, prerun: bool, op: &[u8]| {
            let mut w = World::new();
            w.terrain.object_cells = vec![0x1000; 0x4000];
            w.terrain.object_cells[0x73 * 128 + 0x6E] = cell;
            w.npcs.positions.insert(30, (6336, 4544));
            w.field_vm.entry_prerun = prerun;
            w.field_vm.in_spawned_record_slice = !prerun;
            w.field_vm.executing_channel = Some(30);
            let mut ctx = FieldCtx {
                flags,
                ..FieldCtx::default()
            };
            field_step_routed(&mut FieldHostImpl { world: &mut w }, &mut ctx, op, 0);
            ctx.flags & NEAR
        };
        let seat = [0x4C, 0x51, 0x6E, 0x73, 0x00, 0x2A];
        assert_eq!(run(0x0004, CLASS, true, &seat), NEAR);
        assert_eq!(run(0x1000, CLASS | NEAR, true, &seat), 0);
        // `nilboa` `P2[7]`: `C3 1E 0A 6E 73 04 01 50 00 00 00`.
        let arc = [0x43, 0x0A, 0x6E, 0x73, 0x04, 0x01, 0x50, 0x00, 0x00, 0x00];
        let held = CLASS | 0x2000_0000;
        assert_eq!(run(0x0004, held, false, &arc), NEAR);
        assert_eq!(run(0x1000, held | NEAR, false, &arc), 0);
    }

    /// The seat's floor sampler (`jal 0x80019278` at `0x801E1938`) rewrites
    /// the actor's near-bucket bit `0x800000` from the object-grid cell under
    /// the new tile: set where the cell lacks `0x1000`, cleared where it
    /// carries it, always set on a negative word, untouched under a held
    /// height (`0x20000000`) or without a `0x20200` bit. `dolk2` `P2[7]`'s
    /// `CC 46 51 49 78 00 0C` seats King Drake on the throne's tile this way.
    #[test]
    fn a_seat_rewrites_the_near_bucket_bit_from_the_cell() {
        const NEAR: u32 = 0x0080_0000;
        let op = [0x4C, 0x51, 0x49, 0x78, 0x00, 0x0C];
        let seat = |cell: u16, flags: u32| {
            let mut w = World::new();
            w.terrain.object_cells = vec![0x1000; 0x4000];
            w.terrain.object_cells[0x78 * 128 + 0x49] = cell;
            w.npcs.positions.insert(41, (6336, 4544));
            w.field_vm.in_spawned_record_slice = true;
            w.field_vm.executing_channel = Some(41);
            let mut ctx = FieldCtx {
                flags,
                ..FieldCtx::default()
            };
            let r = field_step_routed(&mut FieldHostImpl { world: &mut w }, &mut ctx, &op, 0);
            assert!(matches!(r, StepResult::Advance { .. }));
            assert_eq!(w.npcs.positions.get(&41), Some(&(9408, 15424)));
            ctx.flags
        };
        // The throne's tile: an object-mesh floor, no `0x1000`.
        assert_eq!(seat(0x0004, 0x0802_0882) & NEAR, NEAR);
        // A ground cell clears a bit an earlier sample left.
        assert_eq!(seat(0x1004, 0x0802_0882 | NEAR) & NEAR, 0);
        // A negative word keeps it whatever the cell.
        assert_eq!(seat(0x1004, 0x8802_0882) & NEAR, NEAR);
        // No sampler call: a held height, or no `0x20200` bit.
        assert_eq!(seat(0x0004, 0x2802_0882) & NEAR, 0);
        assert_eq!(seat(0x0004, 0x0800_0882) & NEAR, 0);
        assert_eq!(seat(0x1004, 0x0800_0882 | NEAR) & NEAR, NEAR);
    }
}
