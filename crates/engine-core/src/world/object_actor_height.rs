//! A `.MAP` placed object's actor words that a script tweens and the draw
//! reads back: the height law (op `4C 42`'s `+0x8E` slot and the actor tick's
//! `+0x10 & 0x20000000` override) and the draw tint (op `4C 81`'s `+0x74`
//! colour / `+0x78` blend).
//!
//! The field VM's op `0x4C` nibble-4 sub-2 writes `+0x8E` outright (and, on
//! that immediate path only, mirrors `world_y = -value` while `+0x10 &
//! 0x20000000` is up) or schedules a `FUN_8003C5F0` tween of the slot over
//! `ticks` frames. The tween touches `+0x8E` alone; what carries it into the
//! actor's Y is the per-actor tick's height arm (`FUN_8003BC08`), which for an
//! actor carrying `0x20000000` writes `+0x16 = -(+0x8E)` every frame and skips
//! the ground sample (`docs/subsystems/motion-vm.md`, "Height arm").
//!
//! `chitei2`'s collapse beat drops its boulder this way: partition-0 records
//! 28..30 raise the bit (`31 1D`) and park `+0x8E = 700` at spawn, and P2[17]
//! seats them at the foot of the escape stairs and tweens the slot to `0`
//! over 21..27 frames. The placed-object draw follows the actor
//! ([`World::object_draw_displacements`]).
//!
//! Nibble-8 sub-1 (`0x801E1FC4..0x801E2068`) writes or tweens the tint pair
//! the actor draw stages as the GTE far colour and `IR0` (`FUN_8001ADA4` ->
//! `FUN_80043390`, `0x8001B46C..0x8001B474`): `chitei2`'s hologram panels
//! (partition-0 records 19..27) run `4C 81 00 00 00 00 10 00 00` in their
//! spawn prologue once flag `0x4C5` (the generator destroyed) is up - colour
//! black at full blend, so the panels go dark
//! ([`World::object_draw_tints`]).
//!
//! REF: FUN_8003C5F0 (the tween scheduler), FUN_8003BC08 (the height arm)
//! REF: FUN_8001ADA4 (the tint staging)

use super::*;

/// The actor-tick flag that pins a field actor's Y to `-(+0x8E)`.
const ACTOR_Y_FROM_8E: u32 = 0x2000_0000;

impl World {
    /// Schedule a tween on object-bind actor `record`'s `slot` (`record` is
    /// the channel key, [`legaia_engine_field::field_channels::object_channel_keys`]) from `start`
    /// to `end` over `ticks` frames, behind any tween still running on it.
    pub(crate) fn schedule_object_ramp(
        &mut self,
        record: u16,
        slot: ObjectRampSlot,
        start: i32,
        end: i32,
        ticks: u16,
    ) {
        // A negative count (`legaia_engine_motion_vm::ambient_motion::script_ramp_ticks`)
        // lands on the endpoint on the first tick.
        self.field_vm
            .object_slot_ramps
            .push(ObjectSlotRamp::new(record, slot, start, end, ticks));
    }

    /// One visit of the ramp ticker to the placed objects' tweens, in install
    /// order: two on one word leave the newer one's value, and the older one
    /// shows again once the newer has landed.
    ///
    /// REF: FUN_80036D80
    pub(crate) fn tick_object_ramps(&mut self) {
        let step = i32::from(self.ramp_pool_step());
        if step == 0 {
            return;
        }
        let mut ramps = std::mem::take(&mut self.field_vm.object_slot_ramps);
        ramps.retain_mut(|r| {
            let (v, done) = r.visit(step);
            if let Some(c) = self
                .field_vm
                .channels
                .iter_mut()
                .find(|c| c.object_bind && c.placement_index == usize::from(r.record))
            {
                match r.slot {
                    ObjectRampSlot::Height8E => c.ctx.field_8e = v as i16,
                    ObjectRampSlot::Pitch24 => c.ctx.field_24 = v as i16,
                    ObjectRampSlot::Roll28 => c.ctx.field_28 = v as i16,
                    ObjectRampSlot::Heading26 => c.ctx.field_26 = v as u16,
                    ObjectRampSlot::Scale72 => c.ctx.field_72 = v as u16,
                    ObjectRampSlot::Rate6A => c.ctx.field_6a = v as i16,
                    // Kind 3 stores the whole word (`sw` at `0x80036FC8`),
                    // the lanes with a zero top byte: a colour tween clears
                    // the semi-transparency bit 31, as the immediate write's
                    // 24-bit read does.
                    ObjectRampSlot::TintColour => c.ctx.field_74 = v as u32 & 0x00FF_FFFF,
                    ObjectRampSlot::TintBlend => c.ctx.field_78 = v as u16,
                    ObjectRampSlot::Shatter7A => c.ctx.field_7a = v as i16,
                }
            }
            !done
        });
        self.field_vm.object_slot_ramps = ramps;
    }

    /// One actor tick of the placed objects' heights: pin each actor carrying
    /// `0x20000000` to `-(+0x8E)` (the height arm's first branch).
    pub(crate) fn tick_object_actor_heights(&mut self) {
        self.tick_object_glide_legs();
        for c in self.field_vm.channels.iter_mut().filter(|c| c.object_bind) {
            if c.ctx.flags & ACTOR_Y_FROM_8E != 0 {
                c.ctx.world_y = c.ctx.field_8e.wrapping_neg() as u16;
            }
        }
    }

    /// Arm a compass walk (`(body0, body1, rate)`, the parked `37` / `41`
    /// op's operands) on object-bind actor `record`.
    pub(crate) fn arm_object_glide_leg(
        &mut self,
        record: u16,
        (body0, body1, rate): (u8, u8, i32),
    ) {
        self.field_vm.object_glide_legs.insert(
            record,
            ObjectGlideLeg {
                body0,
                body1,
                rate,
                spent: 0,
                frames: 0,
            },
        );
    }

    /// One walk-kernel frame of every object-bind compass walk: the actor's
    /// `+0x14` / `+0x18` move by the leg's step, and on landing the shared
    /// epilogue clears the context's halt bit `0x400` so the record runs
    /// on. The draw follows through
    /// [`Self::object_draw_displacements`], which measures the context's
    /// position against its `.MAP` seat.
    // REF: FUN_8003BC08 (the 0x400 kernel visit), FUN_8003774C (the 0x37 / 0x41 arm)
    fn tick_object_glide_legs(&mut self) {
        if self.field_vm.object_glide_legs.is_empty() {
            return;
        }
        // The kernel spends the frame step once per game frame (the spend at
        // `0x800379C4`), and nothing on the vsyncs between: `taiku2`'s sky
        // dome leg (`41` with `rate * s / div` = `64 * s / 128`) moves one
        // unit a game frame at step `2`, and truncates to nothing at `1`.
        // REF: FUN_8003774C (the 0x37 / 0x41 arm)
        let speed = self.clock.script_frame_delta();
        if speed == 0 {
            return;
        }
        for (record, mut leg) in std::mem::take(&mut self.field_vm.object_glide_legs) {
            let Some(c) = self
                .field_vm
                .channels
                .iter_mut()
                .find(|c| c.object_bind && c.placement_index == usize::from(record))
            else {
                continue;
            };
            let mut state = legaia_engine_motion_vm::motion_vm::MotionState {
                world_x: c.ctx.world_x as i16,
                world_z: c.ctx.world_z as i16,
                speed,
                op_accum: leg.spent,
                ..Default::default()
            };
            let done = legaia_engine_motion_vm::motion_vm::compass_walk(
                &mut state, leg.body0, leg.body1, leg.rate,
            );
            c.ctx.world_x = state.world_x as u16;
            c.ctx.world_z = state.world_z as u16;
            leg.spent = state.op_accum;
            leg.frames += 1;
            if done || leg.frames >= WALK_PARK_TIMEOUT {
                c.ctx.flags &= !0x400;
            } else {
                self.field_vm.object_glide_legs.insert(record, leg);
            }
        }
    }

    /// Op `4C 81`: the three arms of `0x801E1FC4..0x801E2068`, landed on
    /// the actor the op names.
    ///
    /// Retail's dispatcher resolves an `0x80`-prefix target byte through
    /// `FUN_8003C83C` and runs the arm against **that** actor's `+0x74` /
    /// `+0x78` (`0xF8` = the live player), so the tint belongs to whichever
    /// actor the op addresses, never to the calling script's own record:
    ///
    /// - a placed object's actor (the executing object, or a target
    ///   resolving to an object-bind channel): the pair on that object's
    ///   channel, whichever runner issued the op ([`Self::set_object_tint`],
    ///   drawn through [`Self::object_draw_tints`]);
    /// - the player (`0xF8`, or an unprefixed op on the player's context) and
    ///   a field NPC (a target resolving to a placement channel, or an
    ///   unprefixed op stepped as that NPC) keep it in
    ///   [`super::FieldVmState::actor_tints`] ([`Self::player_draw_tint`],
    ///   [`Self::field_npc_draw_tint`]).
    ///
    /// The arm: `ticks == 0` writes both words; otherwise a zero current
    /// blend takes the colour at once, a non-zero current *and* new blend
    /// tweens the colour per channel, and the blend always tweens (the two
    /// `FUN_8003C5F0` schedules, types 3 and 2).
    // REF: FUN_8003C83C, FUN_8003C5F0
    pub(crate) fn set_actor_tint(
        &mut self,
        ctx: &mut legaia_engine_vm::field::FieldCtx,
        target: Option<u8>,
        ctx_is_player: bool,
        colour: u32,
        blend: u16,
        ticks: u16,
    ) {
        let colour = colour & 0x00FF_FFFF;
        let record = self.field_vm.executing_object;
        let own_record = record.map(|k| self.object_key_record(k));
        let key = match target {
            Some(legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET) => ActorTintKey::Player,
            // An object's record naming its own id (`CC <own> 81 ..`):
            // `FUN_8003C83C` finds the executing actor itself. `FUN_8003A55C`
            // allocates the object's actor before it runs the bind-time
            // prologue, so the self-reference resolves there too - while the
            // port's channel table does not hold the channel until its
            // prologue has run. `rayman`'s sinking set pieces (`P0[5]`,
            // `P0[6]`, `P0[8]`, `P0[9]`) black themselves out this way once
            // their collapse flag is up. The walk answers the record's
            // first actor, so a later object on the same record naming its
            // own id tints the first.
            Some(t) if own_record == Some(u16::from(t)) => {
                return self.set_object_tint(ctx, u16::from(t), colour, blend, ticks);
            }
            Some(t) => {
                let view = self.channel_view();
                let Some(ci) = legaia_engine_field::field_channels::resolve_target(view, t) else {
                    // No actor answers the id: retail's resolve miss skips
                    // the arm.
                    return;
                };
                let ch = &view[ci];
                if ch.object_bind {
                    let r = ch.placement_index as u16;
                    return self.set_object_tint(ctx, r, colour, blend, ticks);
                } else {
                    ActorTintKey::Npc(ch.placement_index)
                }
            }
            None => {
                if let Some(r) = record {
                    return self.set_object_tint(ctx, r, colour, blend, ticks);
                }
                if ctx_is_player {
                    ActorTintKey::Player
                } else if let Some(slot) = self
                    .field_vm
                    .executing_channel
                    .or(self.dialog.stepping_inline_npc)
                {
                    ActorTintKey::Npc(usize::from(slot))
                } else if let Some(ch) = self
                    .channel_view()
                    .iter()
                    .find(|c| !c.object_bind && c.ctx.script_id == ctx.script_id)
                {
                    ActorTintKey::Npc(ch.placement_index)
                } else {
                    // A context no draw reads (the system script): keep the
                    // words on it, landed at once.
                    ctx.field_74 = colour;
                    ctx.field_78 = blend;
                    return;
                }
            }
        };
        self.field_vm
            .actor_tints
            .entry(key)
            .or_default()
            .set(colour, blend, ticks);
    }

    /// The placed-object arm of [`Self::set_actor_tint`]: the pair is one
    /// per actor (`+0x74` / `+0x78` of the record in `s5`), so it lives on the
    /// object's channel context and its tweens on the object ramp list,
    /// whichever script issued the op.
    ///
    /// `korb3`'s gate maze is why the issuer must not matter: a stone's touch
    /// body blacks the electric arc out (`CC 0A 81 .. 00 10 10 00`, run by the
    /// prop runner) and the band past the gate brings it back (`CC 0A 81 ..
    /// 00 00 08 00`, run as a walk-on record). Held in one store per runner,
    /// the band tweened a blend that was already `0` and the arc stayed
    /// black over a gate that had shut.
    ///
    /// While a stepping pass has the channels out, `ctx` is the object's own
    /// channel. An object whose channel is still being built (a later object
    /// of one record naming the first in its bind-time prologue) takes the
    /// pair once its channel is in ([`Self::land_pending_object_tints`]).
    fn set_object_tint(
        &mut self,
        ctx: &mut legaia_engine_vm::field::FieldCtx,
        record: u16,
        colour: u32,
        blend: u16,
        ticks: u16,
    ) {
        let executing = self.field_vm.executing_object == Some(record);
        let live = self.object_channel_index(record);
        let (mut word, mut level) = match live {
            Some(ci) => {
                let c = &self.field_vm.channels[ci].ctx;
                (c.field_74, c.field_78)
            }
            None if executing => (ctx.field_74, ctx.field_78),
            None => {
                self.field_vm
                    .actor_tints
                    .entry(ActorTintKey::Object(record))
                    .or_default()
                    .set(colour, blend, ticks);
                return;
            }
        };
        // The tween back to blend `0` is the one arm that leaves the word.
        if ticks == 0 || level == 0 || blend != 0 {
            self.field_vm
                .object_colour_written
                .insert(usize::from(record));
        }
        if ticks == 0 {
            (word, level) = (colour, blend);
        } else {
            if level == 0 {
                word = colour;
            } else if blend != 0 {
                self.schedule_object_ramp(
                    record,
                    ObjectRampSlot::TintColour,
                    (word & 0x00FF_FFFF) as i32,
                    colour as i32,
                    ticks,
                );
            }
            self.schedule_object_ramp(
                record,
                ObjectRampSlot::TintBlend,
                i32::from(level),
                i32::from(blend as i16),
                ticks,
            );
        }
        if let Some(ci) = live {
            let c = &mut self.field_vm.channels[ci].ctx;
            (c.field_74, c.field_78) = (word, level);
        }
        // The executing copy goes back over the channel after the op.
        if executing {
            (ctx.field_74, ctx.field_78) = (word, level);
        }
    }

    /// Index of object key `record`'s channel in the live channel list.
    fn object_channel_index(&self, record: u16) -> Option<usize> {
        self.field_vm
            .channels
            .iter()
            .position(|c| c.object_bind && c.placement_index == usize::from(record))
    }

    /// Hand every tint [`Self::set_object_tint`] held for an object whose
    /// channel was not built yet to that channel, tweens included.
    pub(crate) fn land_pending_object_tints(&mut self) {
        let pending: Vec<u16> = self
            .field_vm
            .actor_tints
            .keys()
            .filter_map(|k| match *k {
                ActorTintKey::Object(r) => Some(r),
                _ => None,
            })
            .collect();
        for r in pending {
            let Some(ci) = self.object_channel_index(r) else {
                continue;
            };
            let Some(t) = self.field_vm.actor_tints.remove(&ActorTintKey::Object(r)) else {
                continue;
            };
            self.field_vm.object_colour_written.insert(usize::from(r));
            let c = &mut self.field_vm.channels[ci].ctx;
            (c.field_74, c.field_78) = (t.colour, t.blend);
            for (slot, ramp) in [
                (ObjectRampSlot::TintColour, t.colour_ramp),
                (ObjectRampSlot::TintBlend, t.blend_ramp),
            ] {
                let ramps = &mut self.field_vm.object_slot_ramps;
                ramps.retain(|o| !(ramp.is_some() && o.record == r && o.slot == slot));
                ramps.extend(ramp.map(|p| ObjectSlotRamp {
                    record: r,
                    slot,
                    start: p.start,
                    end: p.end,
                    total: p.total,
                    remaining: p.remaining,
                }));
            }
        }
    }

    /// One actor tick of the character tints' tweens.
    pub(crate) fn tick_actor_tints(&mut self) {
        let step = i32::from(self.ramp_pool_step());
        if step == 0 {
            return;
        }
        for t in self.field_vm.actor_tints.values_mut() {
            t.tick_by(step);
        }
    }

    /// The player's draw tint `(colour, blend)` while it draws tinted
    /// (`+0x78 != 0`), in [`Self::object_draw_tints`]' units. Both hosts
    /// stage it on the player's mesh as a constant per-draw cue
    /// ([`tint_cue`]).
    pub fn player_draw_tint(&self) -> Option<(u32, u16)> {
        self.field_vm
            .actor_tints
            .get(&ActorTintKey::Player)
            .and_then(ActorTint::drawn)
    }

    /// Field NPC `placement_index`'s draw tint, as [`Self::player_draw_tint`].
    pub fn field_npc_draw_tint(&self, placement_index: usize) -> Option<(u32, u16)> {
        self.field_vm
            .actor_tints
            .get(&ActorTintKey::Npc(placement_index))
            .and_then(ActorTint::drawn)
    }

    /// Object key ([`Self::object_draw_keys`]) -> `(word, blend)` for every
    /// **object-bind channel** whose actor draws tinted (`+0x78 != 0`) or
    /// semi-transparent (`+0x74` bit 31): the whole `+0x74` word and `+0x78`
    /// (`0x1000` = full). The actor draw hands both to the prim dispatcher
    /// (`FUN_8001ADA4` -> `FUN_80043390`), which stages the word's low 24
    /// bits (`0xBBGGRR`) and `+0x78` as the GTE far colour and `IR0`, and
    /// ORs its top byte into every packet as primitive flags: bit 31 the
    /// semi-transparency enable, bits 24..=25 the ABR mode
    /// (`0x80043504..0x8004351C`). Field-VM `4C D6` writes that byte
    /// (`chitei2`'s corridor pillars). Both hosts hand each listed record's
    /// placed draws a constant per-draw cue from the pair, the blend mode
    /// from the top byte
    /// ([`legaia_engine_battle::battle_body_blend::draw_colour_semi_mode`]).
    // REF: FUN_8001ADA4 (0x8001B46C..0x8001B474), FUN_80043390
    pub fn object_draw_tints(&self) -> std::collections::HashMap<usize, (u32, u16)> {
        let mut out: std::collections::HashMap<usize, (u32, u16)> = self
            .field_vm
            .channels
            .iter()
            .filter(|c| c.object_bind && (c.ctx.field_78 != 0 || c.ctx.field_74 & 0x8000_0000 != 0))
            .map(|c| (c.placement_index, (c.ctx.field_74, c.ctx.field_78)))
            .collect();
        // An object with no channel of its own keeps the pair in the tint
        // table.
        for (k, t) in &self.field_vm.actor_tints {
            if let (ActorTintKey::Object(r), Some(pair)) = (*k, t.drawn())
                && self.object_channel_index(r).is_none()
            {
                out.insert(usize::from(r), pair);
            }
        }
        out.into_iter()
            .flat_map(|(k, t)| self.object_draw_keys(k).map(move |k| (k, t)))
            .collect()
    }

    /// Object key ([`Self::object_draw_keys`]) -> op-`43 07` deformation of
    /// every placed object whose `+0x7A` is non-zero: the object draw
    /// (`FUN_8001B964`) hands it to the shatter renderer `FUN_80029888`, as a
    /// placement's ([`Self::field_npc_shatter`]). `rugi`'s warp pads break
    /// their light up this way once the player has landed (`C3 05 07 01 07
    /// ..`, twenty vsyncs). Both hosts swap the draw's mesh for its shards.
    // REF: FUN_8001B964, FUN_80029888
    pub fn object_shatters(
        &self,
    ) -> std::collections::HashMap<usize, legaia_render_kernels::shatter::ShatterInput> {
        self.field_vm
            .channels
            .iter()
            .filter(|c| c.object_bind && c.ctx.field_7a != 0)
            .filter_map(|c| {
                let row = self.shatter_row(c.ctx.face_rotation);
                let input = legaia_render_kernels::shatter::ShatterInput::new(c.ctx.field_7a, row)?;
                Some((c.placement_index, input))
            })
            .flat_map(|(k, s)| self.object_draw_keys(k).map(move |k| (k, s)))
            .collect()
    }

    /// Object key ([`Self::object_draw_keys`]) of every object whose colour
    /// word a script has written: op `4C 81` and its ramps store the 24-bit
    /// colour over the whole word, so the flag bits the spawner put in its top
    /// byte are gone, and with them the raised low bit of the draw's cue weight
    /// (`urudre2`'s sky draws `0x820A0A` at exactly `0x800`). An object whose
    /// primitive flags `4C D6` has since set is not listed.
    pub fn object_colour_word_cleared(&self) -> std::collections::HashSet<usize> {
        let vm = &self.field_vm;
        let written = vm
            .channels
            .iter()
            .filter(|c| c.object_bind && c.ctx.field_74 >> 24 == 0)
            .filter(|c| {
                c.ctx.field_74 != 0
                    || c.ctx.field_78 != 0
                    || vm.object_colour_written.contains(&c.placement_index)
            })
            .map(|c| c.placement_index);
        let channelless = vm.actor_tints.keys().filter_map(|k| match *k {
            ActorTintKey::Object(r) => Some(usize::from(r)),
            _ => None,
        });
        written
            .chain(channelless)
            .flat_map(|k| self.object_draw_keys(k))
            .collect()
    }

    /// Write a retail state's primitive-flag byte (bit 7 the
    /// semi-transparency enable, bits 0..=1 the ABR mode) into the top byte
    /// of object-bind record `record`'s `+0x74` word, as field-VM `4C D6`
    /// would have (`0x801E2D64..0x801E2DB0`). The retail-compare image child
    /// seats it: the walk-on record that wrote it is not replayed by a seat.
    pub fn seed_object_draw_flags(&mut self, record: usize, byte: u8) {
        for c in self
            .field_vm
            .channels
            .iter_mut()
            .filter(|c| c.object_bind && c.placement_index == record)
        {
            c.ctx.field_74 = (c.ctx.field_74 & 0x7CFF_FFFF) | (u32::from(byte & 0x83) << 24);
        }
    }

    /// The object-effect clip ([`legaia_engine_effects::object_effect`]) of every field
    /// context whose `+0x42` is raised (field-VM `4C C2`), keyed the way the
    /// hosts key their draws: [`ActorTintKey::Object`] for an object-bind
    /// channel (its flat record), [`ActorTintKey::Npc`] for a placement. The
    /// `f32` is the actor's render scale `+0x72` (`1.0 = 0x1000`; `0` reads
    /// as `1.0`, the allocator's seed). Empty while no context raised it,
    /// which is every scene but nine.
    // REF: FUN_8001C204, FUN_80027F00
    pub fn object_effect_clips(
        &self,
    ) -> Vec<(
        ActorTintKey,
        legaia_engine_effects::object_effect::EffectClip,
        f32,
    )> {
        // The player (`CC F8 C2`), at its own render scale.
        let player = self
            .object_effect
            .clip_for(self.field_vm.player_field_42, &self.sin_lut, &self.cos_lut)
            .map(|clip| {
                let scale = self
                    .player_actor_slot
                    .and_then(|s| self.actors.get(usize::from(s)))
                    .map_or(1.0, |a| match a.move_state.field_72 {
                        0 => 1.0,
                        s => f32::from(s) / 4096.0,
                    });
                (ActorTintKey::Player, clip, scale)
            });
        player
            .into_iter()
            .chain(
                self.field_vm
                    .channels
                    .iter()
                    .filter(|c| c.ctx.field_42 != 0)
                    .filter_map(|c| {
                        let clip = self.object_effect.clip_for(
                            c.ctx.field_42,
                            &self.sin_lut,
                            &self.cos_lut,
                        )?;
                        let keys: Vec<ActorTintKey> = if c.object_bind {
                            self.object_draw_keys(c.placement_index)
                                .map(|k| ActorTintKey::Object(k as u16))
                                .collect()
                        } else {
                            vec![ActorTintKey::Npc(c.placement_index)]
                        };
                        let scale = match c.ctx.field_72 {
                            0 => 1.0,
                            s => f32::from(s) / 4096.0,
                        };
                        Some(keys.into_iter().map(move |k| (k, clip, scale)))
                    })
                    .flatten(),
            )
            .collect()
    }

    /// [`Self::object_effect_clips`] for one key, in mesh space for a draw
    /// whose model matrix rows are `model_rows` - the one call both hosts
    /// make per placed / NPC draw.
    pub fn object_effect_mesh_clip(
        &self,
        key: ActorTintKey,
        model_rows: [[f32; 4]; 3],
    ) -> Option<legaia_engine_effects::object_effect::MeshClip> {
        self.object_effect_clips()
            .into_iter()
            .find(|(k, _, _)| *k == key)
            .map(|(_, clip, scale)| clip.in_mesh_space(model_rows, scale))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `rugi`'s warp record breaks the landing pad's light up with `C3 05 07
    /// 01 07 00 00 00 ..` over twenty vsyncs: the level climbs on the pad's
    /// own words, not on the record's, and a `C3 05 08` puts it back whole.
    #[test]
    fn a_shatter_aimed_at_an_object_breaks_that_object_up() {
        use legaia_engine_vm::field::FieldActorHost;
        let mut w = World::new();
        w.field_vm.channels = vec![legaia_engine_field::field_channels::FieldChannel {
            placement_index: 5,
            ctx: Default::default(),
            record_offset: 0,
            pc: 0,
            done: false,
            object_bind: true,
        }];
        w.field_vm.executing_object = Some(5);
        let mut ctx = w.field_vm.channels[0].ctx.clone();
        ctx.face_rotation = 1;
        crate::world::FieldHostImpl { world: &mut w }
            .actor_face_rotation_setup(&mut ctx, 1, 7, [0; 4], 20);
        w.field_vm.channels[0].ctx = ctx;
        w.field_vm.executing_object = None;
        assert!(w.object_shatters().is_empty(), "whole until the ramp steps");
        for _ in 0..10 {
            w.tick_ramp_pool();
        }
        let s = w.object_shatters()[&5];
        assert_eq!(s.word, 7 << 16 | 0x800, "half way at ten of twenty");
        for _ in 0..10 {
            w.tick_ramp_pool();
        }
        assert_eq!(w.object_shatters()[&5].word & 0xFFFF, 0x1000);
        assert!(w.field_vm.object_slot_ramps.is_empty());
        w.field_vm.executing_object = Some(5);
        let mut ctx = w.field_vm.channels[0].ctx.clone();
        crate::world::FieldHostImpl { world: &mut w }.actor_face_reset(&mut ctx);
        w.field_vm.channels[0].ctx = ctx;
        assert!(w.object_shatters().is_empty());
    }

    #[test]
    fn immediate_tint_writes_both_words() {
        let mut w = World::default();
        let mut ctx = legaia_engine_vm::field::FieldCtx::default();
        w.field_vm.executing_object = Some(19);
        w.set_actor_tint(&mut ctx, None, false, 0, 0x1000, 0);
        assert_eq!((ctx.field_74, ctx.field_78), (0, 0x1000));
    }

    /// `rayman` `P0[5]`'s prologue runs `CC 05 81 00 00 00 FF 0F 00 00` on
    /// its own actor while the object's channel is still being pre-run, so
    /// no channel table holds it yet: the self-reference still lands, on the
    /// executing context, as retail's resolver finds the running actor.
    #[test]
    fn a_self_prefixed_tint_lands_during_the_bind_prologue() {
        let mut w = World::default();
        let mut ctx = legaia_engine_vm::field::FieldCtx {
            script_id: 5,
            ..Default::default()
        };
        w.field_vm.executing_object = Some(5);
        w.set_actor_tint(&mut ctx, Some(5), false, 0, 0x0FFF, 0);
        assert_eq!((ctx.field_74, ctx.field_78), (0, 0x0FFF));
        assert!(w.field_vm.actor_tints.is_empty());
    }

    fn channel(
        placement: usize,
        script_id: u16,
        object_bind: bool,
    ) -> legaia_engine_field::field_channels::FieldChannel {
        legaia_engine_field::field_channels::FieldChannel {
            placement_index: placement,
            ctx: legaia_engine_vm::field::FieldCtx {
                script_id,
                ..Default::default()
            },
            record_offset: 0,
            pc: 0,
            done: false,
            object_bind,
        }
    }

    /// `CC F8 81 ..` tints the player, whoever's script carries it, and a
    /// prefixed op naming an NPC lands on that NPC - never on the caller.
    #[test]
    fn a_prefixed_tint_lands_on_the_named_actor() {
        let mut w = World::default();
        // An object channel's key is its record (the first object bound).
        w.field_vm.channels = vec![channel(3, 0x46, false), channel(0x12, 0x12, true)];
        let mut caller = legaia_engine_vm::field::FieldCtx::default();
        w.set_actor_tint(&mut caller, Some(0xF8), false, 0x4040FF, 0x100, 0);
        assert_eq!(w.player_draw_tint(), Some((0x4040FF, 0x100)));
        w.set_actor_tint(&mut caller, Some(0x46), false, 0, 0x1000, 0);
        assert_eq!(w.field_npc_draw_tint(3), Some((0, 0x1000)));
        assert_eq!(caller.field_78, 0, "the caller's own words stay untouched");
        // An object named by another script's prefixed op.
        w.set_actor_tint(&mut caller, Some(0x12), false, 0x123456, 0x800, 0);
        assert_eq!(w.object_draw_tints().get(&0x12), Some(&(0x123456, 0x800)));
        // A miss tints nobody.
        w.set_actor_tint(&mut caller, Some(0x77), false, 0, 0x1000, 0);
        assert_eq!(w.field_vm.actor_tints.len(), 2, "the player and the NPC");
    }

    /// `korb3`'s electric arc (object `0x0A`): the stone's touch body, on the
    /// prop runner, blacks it out over sixteen frames, and the band behind the
    /// gate, stepped on the arc's own channel, brings it back over eight. One
    /// actor, one pair: the second op starts from what the first left.
    #[test]
    fn a_tint_one_runner_puts_on_another_takes_off() {
        let mut w = World::default();
        w.field_vm.channels = vec![channel(0x0A, 0x0A, true)];
        let mut stone = legaia_engine_vm::field::FieldCtx::default();
        w.set_actor_tint(&mut stone, Some(0x0A), false, 0, 0x1000, 0x10);
        for _ in 0..0x10 {
            w.tick_ramp_pool();
        }
        assert_eq!(w.object_draw_tints().get(&0x0A), Some(&(0, 0x1000)));

        // The band's step: the channels are out, the arc's context executes.
        let mut channels = std::mem::take(&mut w.field_vm.channels);
        w.field_vm.stepping_view = channels.clone();
        w.field_vm.executing_object = Some(0x0A);
        w.set_actor_tint(&mut channels[0].ctx, Some(0x0A), false, 0, 0, 8);
        w.field_vm.executing_object = None;
        w.field_vm.stepping_view.clear();
        w.field_vm.channels = channels;
        for left in (0..8).rev() {
            w.tick_ramp_pool();
            let want = (left > 0).then_some((0, left * 0x200));
            assert_eq!(w.object_draw_tints().get(&0x0A).copied(), want);
        }
        assert!(
            w.object_colour_word_cleared().contains(&0x0A),
            "the stored colour cleared the spawner's flag byte for good"
        );
    }

    /// A tint on an object whose channel is still being built waits for it,
    /// tween and all.
    #[test]
    fn a_tint_waits_for_the_objects_channel() {
        let mut w = World::default();
        let mut caller = legaia_engine_vm::field::FieldCtx {
            script_id: 5,
            ..Default::default()
        };
        // The second object of record 5, under its own key, naming `5`.
        w.field_vm.executing_object = Some(0x1005);
        w.set_object_tint(&mut caller, 5, 0x102030, 0x800, 4);
        w.field_vm.executing_object = None;
        assert_eq!(caller.field_78, 0);
        w.field_vm.channels = vec![channel(5, 5, true)];
        w.land_pending_object_tints();
        assert!(w.field_vm.actor_tints.is_empty());
        for _ in 0..4 {
            w.tick_ramp_pool();
        }
        assert_eq!(w.object_draw_tints().get(&5), Some(&(0x102030, 0x800)));
    }

    /// `taiku2`'s sky dome leg, `41` with `b0 = 0x84`, `b1 = 0x4A`: the step is
    /// `64 * s / 128`, spent once a game frame. One unit a game frame at step
    /// `2`, nothing on the vsync between.
    #[test]
    fn an_object_leg_spends_the_frame_step_once_a_game_frame() {
        let mut w = World::default();
        let mut c = channel(20, 20, true);
        c.ctx.world_x = 2112;
        c.ctx.world_z = 1984;
        c.ctx.flags = 0x400;
        w.field_vm.channels = vec![c];
        w.arm_object_glide_leg(20, (0x84, 0x4A, 0x40));
        w.clock.frame_step = 2;
        w.clock.game_tick_live = true;
        for vsync in 0..302 {
            w.clock.game_tick_fired = vsync % 2 == 1;
            w.tick_object_actor_heights();
        }
        let c = &w.field_vm.channels[0];
        assert_eq!((c.ctx.world_x, c.ctx.world_z), (2112, 1984 + 151));
        assert_ne!(c.ctx.flags & 0x400, 0, "the leg is 1280 units long");
    }

    /// The same dome leg runs ~2560 vsyncs, long enough to leave `taiku2`
    /// with it in flight. The next scene's bind install re-spawns every
    /// object actor, so the leg goes with them and the new scene's record
    /// 20 is neither walked nor unparked.
    #[test]
    fn a_scene_load_drops_the_object_legs_in_flight() {
        let mut w = World::default();
        w.arm_object_glide_leg(20, (0x84, 0x4A, 0x40));
        w.install_object_binds(&[]);
        assert!(w.field_vm.object_glide_legs.is_empty());
        w.arm_object_glide_leg(20, (0x84, 0x4A, 0x40));
        w.drop_man_installed_state();
        assert!(w.field_vm.object_glide_legs.is_empty());
    }

    /// `conc`'s tube floor (`P0[17]`): a prologue `37 02 01` parked on the
    /// object's own actor walks it one tile along `-X` over four speed
    /// units, then lifts the halt bit.
    #[test]
    fn a_parked_compass_walk_moves_the_object_and_unparks_it() {
        let mut w = World::default();
        let mut c = channel(17, 17, true);
        c.ctx.world_x = 4000;
        c.ctx.world_z = 4032;
        c.ctx.flags = 0x401;
        w.field_vm.channels = vec![c];
        w.arm_object_glide_leg(17, (0x02, 0x01, 0x80));
        for _ in 0..8 {
            w.tick_object_actor_heights();
        }
        let c = &w.field_vm.channels[0];
        assert_eq!((c.ctx.world_x, c.ctx.world_z), (3872, 4032));
        assert_eq!(c.ctx.flags & 0x400, 0, "the landed leg releases the halt");
        assert!(w.field_vm.object_glide_legs.is_empty());
    }

    /// Two tweens on one word: the newer one's value shows while it runs, and
    /// the older one, never cancelled, shows again behind it.
    #[test]
    fn an_older_tween_shows_again_when_the_newer_one_lands() {
        let mut w = World::default();
        w.field_vm.channels = vec![channel(5, 5, true)];
        w.schedule_object_ramp(5, ObjectRampSlot::Height8E, 0, 80, 8);
        w.schedule_object_ramp(5, ObjectRampSlot::Height8E, 400, 200, 2);
        let mut seen = Vec::new();
        for _ in 0..4 {
            w.tick_ramp_pool();
            seen.push(w.field_vm.channels[0].ctx.field_8e);
        }
        assert_eq!(seen, [300, 200, 30, 40]);
    }
}
