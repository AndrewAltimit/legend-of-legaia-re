//! The cast module's view of a battle seat: retail-pool slot mapping, the
//! actor-state snapshot and write-back, defence split, agility, element change
//! and seat position.

use super::*;

impl World {
    /// The engine slot of retail battle-pool slot `retail` - the inverse of
    /// [`World::retail_battle_pool_slot`].
    ///
    /// Retail's monster rows do not move with the party: the battle loader
    /// seats party member `i` at pool slot `i` and monster `k` at `3 + k`
    /// whatever the party size (`FUN_800513F0`, the monster loop's
    /// `addiu s0,s2,0x3` at `0x8005185C`), so the modules' fixed seat base
    /// `3` (`cast_module_ticks::FIRST_MONSTER_SEAT`) is right for every
    /// party. The engine compacts the monster row to `party_count + k`, so
    /// an engine-side seat expression built on that base goes through this
    /// map. `None` for a party seat a small party leaves empty.
    pub(in crate::world) fn engine_slot_for_retail_pool(&self, retail: u8) -> Option<u8> {
        self.battle_seat_map().engine(retail)
    }

    /// Lift one actor slot into the state view the slot-B kernels take.
    ///
    /// The engine carries every field these routines touch except the
    /// `+0x1DC` restage counter, which lives in the run's own scratch because
    /// the engine's `flag_bits` byte at that offset is a flag set, not a
    /// counter (`docs/subsystems/battle-action.md`
    /// and `docs/subsystems/cast-module.md` read `+0x1DC` differently, and the
    /// bytes here only ever increment it).
    pub(in crate::world::battle::cast_band) fn cast_actor_state(
        &self,
        slot: u8,
    ) -> legaia_engine_cast::cast_module_ticks::CastActorState {
        use legaia_engine_cast::cast_module_ticks::{ANIM_RATE_NORMAL, CastActorState};
        let Some(a) = self.actors.get(slot as usize) else {
            return CastActorState {
                anim_rate: ANIM_RATE_NORMAL,
                ..Default::default()
            };
        };
        // The reaction slots `+0x1EF..+0x1F2`, as the monster init builds them
        // off the entry tags (`World::battle_reaction_map`, the party's fixed
        // map on a party seat); the action bytes stand in for a seat with no
        // clips.
        let param = |off: usize| a.battle.params.get(off - 0x1DF).copied().unwrap_or(0);
        let map = self.battle_reaction_map(slot as usize).unwrap_or([
            param(0x1EF),
            param(0x1F0),
            param(0x1F1),
            param(0x1F2),
            0,
        ]);
        let stats = self.seat_stats(slot);
        CastActorState {
            // `+0x0C` is the tint blend the tint pass `FUN_8004A908` weights
            // the colour word by (`render_blend`): a module's `0x1000` there
            // (Freed's arms 7 and `0x10`, every Seru hit) pushes the body
            // fully onto its `+0x04` lanes.
            root_speed: a.battle.render_blend as i32,
            hp_bar_delta: a.battle.hp_bar_pending,
            hp: a.battle.hp,
            // The whole `+0x16E` word, tracker included: a module's Stone
            // test (`FLAG_NON_TARGETABLE`) and its cure masks read the word.
            flags: self.raw_status_word(slot),
            // `+0x1D9` is the clip the body is playing, a hit reaction
            // included: the engine plays those on the reaction channel
            // (`World::battle_current_anim`). Reading the action channel
            // alone left a reacting seat at `0`, so a sweep's `+0x1D9 == 0`
            // guard (PROT 0904 arm 12) struck it again every pass and its
            // reaction cue fired on each.
            playing_anim: self.battle_current_anim(slot as usize),
            staged_anim: a.battle.queued_anim,
            restage: 0,
            target_code: a.battle.active_target,
            // `+0x1F1` sits inside the per-action parameter stream that starts
            // at `+0x1DF`.
            knockdown_anim: map[2],
            render_flag: a.battle.render_flag,
            // The three mirrors the band's hit arms stamp beside the HP write
            // all have a home on the battle actor already, so they are seeded
            // and written back like every other view field rather than being
            // dropped at the seam.
            present_04: a.battle.render_color,
            render_21f: a.battle.impact_state,
            render_225: a.battle.capture_state,
            anim_rate: a.battle.anim_rate.get(),
            // The whole `+0x158..+0x16A` stat block, five `(working, base)`
            // pairs, off the store the rolls read ([`Self::seat_stats`]).
            agl: a.battle.agl,
            agl_base: a.battle.agl_base,
            atk: stats.atk.0,
            atk_base: stats.atk.1,
            udf: stats.udf.0,
            udf_base: stats.udf.1,
            ldf: stats.ldf.0,
            ldf_base: stats.ldf.1,
            spd: stats.spd.0,
            spd_base: stats.spd.1,
            intel: stats.int.0,
            intel_base: stats.int.1,
            spirit_gauge: a.battle.spirit_gauge,
            init_key: a.battle.init_key,
            action_category: a.battle.action_category,
            queued_action: a.battle.params.first().copied().unwrap_or(0),
            reaction_alt: map[0],
            reaction_alt2: map[1],
            reaction_gate: map[3],
            combo_total: a.battle.damage_accum,
            shatter: a.battle.shatter,
            // Numb Guard / Master Guard, accessory passives `0x1B` / `0x1C`
            // of the character record's `+0xF4` word (party seats only).
            numb_guard: (slot < self.party.party_count)
                && self.party_ability_word(usize::from(slot)) & (1 << 0x1B | 1 << 0x1C) != 0,
            loop_count: a.battle.hit_count_bound,
            loop_timer: a.battle_animation.as_ref().map_or(0, |p| p.loop_timer()),
            anim_frame: a.battle_animation.as_ref().map_or(0, |p| p.current_frame()),
            anim_frames: a
                .battle_animation
                .as_ref()
                .map_or(0, |p| p.frame_count().min(255) as u8),
            hits_pending: a.battle_staged_anim.is_some()
                && a.battle_animation
                    .as_ref()
                    .and_then(|p| p.hit_source())
                    .is_some_and(|src| {
                        let in_band = src.power_run[0]
                            .wrapping_sub(legaia_engine_battle_vm::battle_action::HIT_POWER_BASE)
                            < legaia_engine_battle_vm::battle_action::HIT_POWER_SPAN;
                        let next = src.event_frames.get(usize::from(a.battle.input_cursor));
                        in_band && next.is_some_and(|&f| f != 0)
                    }),
        }
    }

    /// The monster **record**'s AGL (`+0x0E`) for one battle seat - what
    /// PROT 0942's Power Up arm reads through `0x801C9348[seat - 3]` before
    /// it writes `caster[+0x156]`.
    ///
    /// Retail's table only covers the monster seats; a party caster indexes
    /// out of it, so the engine falls back to the actor's own AGL base rather
    /// than reading whatever sits below the table.
    pub(in crate::world::battle::cast_band) fn cast_record_agl(&self, slot: u8) -> u16 {
        self.actors
            .get(slot as usize)
            .and_then(|a| a.battle_monster_id)
            .and_then(|id| self.tables.monster_catalog.get(id))
            .map(|d| d.agl)
            .unwrap_or_else(|| {
                self.actors
                    .get(slot as usize)
                    .map(|a| a.battle.agl_base)
                    .unwrap_or(0)
            })
    }

    /// Retail's `0x801C8FE4`, the word PROT 0964's re-roll compares its draw
    /// against (`lw v1,4(a1)` with `a1 = 0x801C8FE0` at `0x801F8A20`, again
    /// at `0x801F8A4C`) and then overwrites with the accepted one (`sw a3,
    /// 4(v1)` at `0x801F8A90`). It is the AI's phase counter
    /// ([`legaia_engine_battle::monster_ai::MonsterAiState::counter`]): Rogue's picker reads
    /// the same byte back as its next attack, `counter - 0x50` (`0xB0` Wind /
    /// `0xB1` Thunder / `0xB2` Flame), so the roll that recolours the record
    /// is also what makes the attacks cycle. Battle init zeroes it, so the
    /// first Element Change cannot roll `0`.
    pub(in crate::world::battle::cast_band) fn cast_element_change_last_roll(&self) -> u8 {
        self.battle.monster_ai_state.counter() as u8
    }

    /// Commit PROT 0964's new element onto the first monster seat.
    ///
    /// Retail writes the record copy the battle loader made for that seat
    /// (`0x801C9348[0]`, record `+0x1D`) - per seat and per fight. The engine
    /// keeps that copy as the seat's [`crate::world::Actor::battle_element`],
    /// which `World::battle_slot_element` and the plaque badge read ahead of
    /// the catalog; the shared catalog entry is never touched, so the next
    /// battle with the same monster starts on its disc element.
    pub(in crate::world) fn apply_cast_element_change(&mut self, element: u8) {
        let first = self
            .engine_slot_for_retail_pool(legaia_engine_cast::cast_module_ticks::FIRST_MONSTER_SEAT)
            .unwrap_or(legaia_engine_cast::cast_module_ticks::FIRST_MONSTER_SEAT);
        if let Some(a) = self
            .actors
            .get_mut(first as usize)
            .filter(|a| a.battle_monster_id.is_some())
        {
            a.battle_element = Some(element);
        }
    }

    /// Write a kernel's state view back onto an actor slot.
    pub(in crate::world::battle::cast_band) fn write_cast_actor_state(
        &mut self,
        slot: u8,
        st: &legaia_engine_cast::cast_module_ticks::CastActorState,
    ) {
        use legaia_engine_battle_vm::battle_anim_rate::AnimRate;
        let creature = self.casting.summon_actor_slot == Some(slot);
        let reaction_map = self.battle_reaction_map(slot as usize);
        // The view carried the whole word: a tracked ailment whose bits the
        // module cleared (a cure's mask) leaves the tracker, and the raw half
        // keeps what the tracker does not hold.
        let stripped: Vec<legaia_engine_battle_vm::status_effects::StatusKind> = self
            .battle
            .status_effects
            .statuses(slot)
            .iter()
            .filter(|s| s.display_bit() != 0 && s.display_bit() & st.flags == 0)
            .map(|s| s.kind)
            .collect();
        for kind in stripped {
            self.battle.status_effects.strip(slot, kind);
        }
        let tracked = legaia_engine_battle_vm::status_effects::pack_display_flags(
            self.battle.status_effects.statuses(slot),
        );
        let Some(a) = self.actors.get_mut(slot as usize) else {
            return;
        };
        // The summon creature's `+0x1DC` bump (read in as `0`): bit 0 is the
        // stage bit that commits its `+0x1DA` at once rather than at the
        // looping clip's natural end (`World::summon_seat_waits_for_cycle`).
        if creature && st.restage & 1 != 0 {
            a.battle
                .flag_bits
                .set(legaia_engine_battle_vm::battle_action::ActorFlags::WINDUP_DONE);
        }
        // A kernel that accumulated into `+0x10` wrote the bar's travel: the
        // readout drains from the HP the hit found (`BattleActor::arm_hp_bar`
        // seats the port's display word there; retail's `+0x172` always
        // stands). Unarmed, the readout jumped to the new HP on the hit's
        // tick, as PROT 0944's Guilty Cross did where retail's counts down
        // through the cross.
        if st.hp_bar_delta != a.battle.hp_bar_pending {
            a.battle.arm_hp_bar();
        }
        a.battle.hp_bar_pending = st.hp_bar_delta;
        a.battle.hp = st.hp;
        a.battle.field_flags = st.flags & !tracked;
        // A reaction a module stages on a combatant with the commit bit
        // (`+0x1DC |= 1`) - one of its `+0x1EF..+0x1F2` entries - plays on
        // the reaction channel, the engine's seat of retail's `FUN_8004AD80`
        // for an entry a hit staged (`World::commit_battle_reaction_entry`):
        // its tag ladder, its effect script (the hit spark) and the death arm
        // at its natural end. A caster's own clip stays on the action channel.
        //
        // The module only stages it: the seat's own node tick commits it
        // behind its advance, and the cut first carries the body along its
        // facing by the outgoing entry's `+0x0E` pro-rated by the advanced
        // cursor frame (`0x80047950..0x80047A28`), as it does for a hit's
        // stage (`World::stage_battle_reaction_entry`). A flinch a module
        // restages over itself keeps the share of its travel each cut
        // leaves: Swordie's slashes cut Gobu Gobu's flinch on cursor `128`
        // three times in arm 10, and a `--watch` on its `+0x38` reads `+23`
        // from `0x800479CC` on each. Committed at once, from ahead of the
        // seat's slice, the flinch carried nothing and the victim stood `69`
        // units short by the arm's end.
        let reaction = (!creature
            && st.restage & 1 != 0
            && st.staged_anim != 0
            && reaction_map.is_some_and(|m| m[..4].contains(&st.staged_anim)))
        .then_some(st.staged_anim);
        if reaction.is_none() {
            a.battle.queued_anim = st.staged_anim;
        }
        // The caster's `+0x1DC` bump: bit 0 commits the staged byte on the next
        // anim pass (`0x800478F4`), restarting a clip that is staged over itself.
        // PROT 0959's arms 5 and 6 bump with `+0x1DA` unchanged
        // (`0x801F7038`, `0x801F7120`), which holds Che's clip `0x0A` off its end.
        let commit_now = !creature
            && slot == self.battle_ctx.active_actor
            && st.restage & 1 != 0
            && reaction.is_none();
        // A non-acting seat staged to idle with the bump is cut there: retail
        // plays a reaction on the seat's one clip channel, which the bump
        // commits over at once (PROT 0959's arm `0x11` on a victim held in
        // its knockdown, `0x801F81A8..0x801F81B4`), where the engine's
        // reaction channel would play on. A downed seat keeps its pose.
        let cut_to_idle = !creature
            && slot != self.battle_ctx.active_actor
            && st.restage & 1 != 0
            && st.staged_anim == 0;
        a.battle.active_target = st.target_code;
        a.battle.render_flag = st.render_flag;
        a.battle.render_color = st.present_04;
        if st.root_speed != a.battle.render_blend as i32 {
            a.battle.render_blend = st.root_speed as u32;
        }
        a.battle.impact_state = st.render_21f;
        a.battle.capture_state = st.render_225;
        a.battle.anim_rate = AnimRate(st.anim_rate);
        a.battle.agl = st.agl;
        a.battle.agl_base = st.agl_base;
        a.battle.init_key = st.init_key;
        a.battle.spirit_gauge = st.spirit_gauge;
        a.battle.action_category = st.action_category;
        a.battle.damage_accum = st.combo_total;
        a.battle.shatter = st.shatter;
        // `+0x21B` / `+0x176`: a module's stores land on the actor's counter
        // and on the playing clip's hold budget. The budget is written only
        // when the module moved it, so the view's whole-unit rounding never
        // eats a park's fractional overshoot.
        a.battle.hit_count_bound = st.loop_count;
        if let Some(p) = a.battle_animation.as_mut()
            && p.loop_timer() != st.loop_timer
        {
            p.set_loop_timer(st.loop_timer);
        }
        self.store_seat_stats(
            slot,
            crate::world::battle::stats::SeatStats {
                atk: (st.atk, st.atk_base),
                udf: (st.udf, st.udf_base),
                ldf: (st.ldf, st.ldf_base),
                spd: (st.spd, st.spd_base),
                int: (st.intel, st.intel_base),
            },
        );
        if let Some(entry) = reaction {
            self.stage_battle_reaction_entry(slot as usize, entry, st.restage);
        }
        // The bump's commit is the anim tick's, and the tick skips a monster
        // whose node colour word last latched zero (`0x800474D4..0x800474E0`):
        // a caster a module hid by colour and shows again by `+0x04` alone
        // keeps its clip until a deep draw refreshes the word. Cross Beam's
        // arm 5 shows the Curry Devil and stages idle with the bump
        // (`0x801F7238..0x801F7240`); the recording holds clip `8` on cursor
        // `416` until the Done band's pan brings the body back into frame.
        let latched_zero = self.actors.get(slot as usize).is_some_and(|a| {
            a.battle_monster_id.is_some() && a.battle_node_colour_zero == Some(true)
        });
        if commit_now && latched_zero && slot < 8 {
            self.casting.module_bump_deferred |= 1 << slot;
        } else if commit_now {
            self.commit_bumped_clip(slot as usize);
            if slot < 8 {
                self.casting.module_bump_commits |= 1 << slot;
            }
        }
        if cut_to_idle {
            // A hit on a blank reaction map stages the idle over itself, and
            // the bump restarts it.
            if self.battle_reactions_blanked(slot as usize) {
                self.stage_battle_reaction_entry(slot as usize, 0, st.restage);
            } else {
                self.cut_battle_reaction_to_idle(slot as usize);
            }
        }
    }

    /// The `(x, z)` pair a battle seat occupies - its anchor when the battle
    /// loader seeded one, else its live position.
    pub(in crate::world::battle::cast_band) fn cast_seat_xz(&self, slot: u8) -> (i16, i16) {
        self.actors
            .get(slot as usize)
            .map(|a| {
                a.battle
                    .seat
                    .unwrap_or((a.move_state.world_x, a.move_state.world_z))
            })
            .unwrap_or((0, 0))
    }
}

#[cfg(test)]
mod tests {
    use crate::world::World;
    use legaia_engine_battle_vm::status_effects::StatusKind;

    /// A module reads and writes the whole `+0x16E` word: a Venom a hit left
    /// in the tracker is in the view (Vera's cure masks it, an AoE's Stone test
    /// skips a tracked Stone), and a cure's clear takes it out of the tracker.
    #[test]
    fn a_cast_view_carries_and_clears_the_whole_word() {
        let mut w = World::new();
        w.load_party(legaia_save::Party::zeroed(3));
        w.enter_battle(3, 2);
        w.battle.status_effects.apply(0, StatusKind::Venom);
        w.battle.status_effects.apply(0, StatusKind::Stone);
        w.actors[0].battle.field_flags = 0x1000;
        let v = w.cast_view(0);
        assert_eq!(v.flags, 0x1005);
        // An untouched view writes nothing new.
        w.write_cast_view(0, &v);
        assert_eq!(w.actors[0].battle.field_flags, 0x1000);
        assert!(w.battle.status_effects.has(0, StatusKind::Venom));
        // A cure that masks Venom and Curse off.
        let mut v = w.cast_view(0);
        v.flags &= !0x1001;
        w.write_cast_view(0, &v);
        assert!(!w.battle.status_effects.has(0, StatusKind::Venom));
        assert!(w.battle.status_effects.has(0, StatusKind::Stone));
        assert_eq!(w.actors[0].battle.field_flags, 0);
        assert_eq!(w.raw_status_word(0), 0x0004);
    }

    /// A rate an arm stores in the pass its tick bumps the acting seat's next
    /// clip still meets the commit's decay, which retail runs in the anim tick
    /// after the SM: PROT 0959's arm `0x0A` stores Che's `2` and bumps clip
    /// `0x0B`, and she jumps at `4`. A pass with no bump keeps the store.
    #[test]
    fn a_rate_stored_beside_a_bump_commit_meets_the_commit_decay() {
        use legaia_engine_cast::cast_module_camera::CaptureSeatWrite;
        let mut w = World::new();
        w.load_party(legaia_save::Party::zeroed(3));
        w.enter_battle(3, 2);
        w.battle_ctx.active_actor = 0;
        let rate_2 = CaptureSeatWrite {
            rate: Some(2),
            ..Default::default()
        };
        w.casting.module_bump_commits = 0;
        w.apply_capture_seat_writes(0, rate_2);
        assert_eq!(w.actors[0].battle.anim_rate.0, 2);
        let mut v = w.cast_view(0);
        v.staged_anim = 1;
        v.restage |= 1;
        w.write_cast_view(0, &v);
        assert_eq!(w.casting.module_bump_commits, 1);
        w.apply_capture_seat_writes(0, rate_2);
        assert_eq!(w.actors[0].battle.anim_rate.0, 4);
    }

    /// A module's colour store is the node word the separation behind it reads
    /// on the same pass (`0x800510B4..0x800510DC`).
    #[test]
    fn a_stored_colour_opens_the_seat_to_the_separation() {
        use legaia_engine_cast::cast_module_camera::CaptureSeatWrite;
        let mut w = World::new();
        w.load_party(legaia_save::Party::zeroed(3));
        w.enter_battle(3, 2);
        w.battle.separation_tint_zero = [true; 7];
        let shown = CaptureSeatWrite {
            colour: Some(0x2008_0200),
            ..Default::default()
        };
        w.apply_capture_seat_writes(1, shown);
        let mut want = [true; 7];
        want[1] = false;
        assert_eq!(w.battle.separation_tint_zero, want);
    }

    /// A monster caster whose node colour word last latched zero keeps the
    /// bump for the anim tick that runs again (`0x800474D4..0x800474E0`):
    /// Cross Beam's Curry Devil holds clip `8` until a deep draw.
    #[test]
    fn a_bump_on_a_caster_latched_zero_waits_for_its_tick() {
        let mut w = World::new();
        w.load_party(legaia_save::Party::zeroed(3));
        w.enter_battle(3, 2);
        let caster = w.party.party_count;
        w.actors[usize::from(caster)].battle_monster_id = Some(1);
        w.battle_ctx.active_actor = caster;
        w.actors[usize::from(caster)].battle_node_colour_zero = Some(true);
        w.casting.module_bump_commits = 0;
        let mut v = w.cast_view(caster);
        v.staged_anim = 0;
        v.restage |= 1;
        w.write_cast_view(caster, &v);
        assert_eq!(w.casting.module_bump_commits, 0);
        assert_eq!(w.casting.module_bump_deferred, 1 << caster);
    }
}

#[cfg(test)]
mod seat_stat_tests {
    use super::*;

    /// A seat has one stat block. Kept twice, a module's pass stored the copy it
    /// took before an Elixir back over the ramp, and what a module did to ATK
    /// never reached the damage roll.
    #[test]
    fn a_module_pass_keeps_an_elixirs_ramp_and_moves_the_stats_the_rolls_read() {
        let mut w = World::new();
        w.spawn_actor(0);
        w.party.party_count = 1;
        w.battle.attack[0] = 100;
        w.battle.speed[0] = 200;
        w.battle.accuracy[0] = 50;
        w.battle.defense_split[0] = Some((60, 70));
        w.battle.sync_battle_stat_bases();
        let st = w.cast_actor_state(0);
        w.write_cast_actor_state(0, &st);
        // The ramp `FUN_800402F4` stores on both halves.
        (w.battle.speed[0], w.battle.speed_base[0]) = (240, 240);
        let mut st = w.cast_actor_state(0);
        assert_eq!((st.spd, st.spd_base), (240, 240));
        w.write_cast_actor_state(0, &st);
        assert_eq!((w.battle.speed[0], w.battle.speed_base[0]), (240, 240));
        // Power Charge's two stores (`+0x158` / `+0x15A`).
        (st.atk, st.atk_base) = (150, 150);
        w.write_cast_actor_state(0, &st);
        assert_eq!((w.battle.attack[0], w.battle.attack_base[0]), (150, 150));
        assert_eq!(w.battle.defense_split[0], Some((60, 70)));
        assert_eq!(w.battle.defense_base[0], Some((60, 70)));
    }
}
