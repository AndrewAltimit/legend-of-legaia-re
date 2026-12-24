//! The seat, stage and creature writes PROT 0927 (Juggernaut)'s arms make
//! that its tick body's port (`cast_module_ticks::juggernaut_tick`) does not
//! carry: who is drawn, where the monsters stand, the creature's emergence
//! through object-effect row 1, and the backdrop drop.

use super::*;

/// The neutral tint word an arm shows a seat with (`lui 0x2008; ori 0x200`).
const SHOWN_TINT: u32 = 0x2008_0200;
/// `+0x21C = 0xFF`: the seat is hidden.
const HIDDEN: u8 = 0xFF;

impl World {
    /// The epilogue's copy on every pass, held or not (`0x801F832C..`): arm
    /// 23's first kept part carries the position its program moves, and the
    /// other thirteen handles take its `+0x14..+0x1B`, so the rings and the
    /// ray fan stand on one moving point.
    ///
    /// PORT: overlay_summon_juggernaut_0927_801f6a84 (PROT 0927; the position copy at `0x801F832C..0x801F8570`)
    fn juggernaut_ride_lead(&mut self) {
        use legaia_engine_cast::cast_module_camera::{
            JUGGERNAUT_ARM23_LEAD, JUGGERNAUT_ARM23_RIDERS,
        };
        self.parts_ride_lead(JUGGERNAUT_ARM23_LEAD, &JUGGERNAUT_ARM23_RIDERS);
    }

    /// PROT 0966's copy of the same shape (`0x801F8AF0..0x801F8D30`).
    ///
    /// PORT: overlay_cast_evil_seru_magic_0966_801f6a74 (PROT 0966; the position copy at `0x801F8AF0..0x801F8D30`)
    pub(in crate::world::battle) fn evil_seru_ride_lead(&mut self) {
        use legaia_engine_cast::cast_module_camera::{
            EVIL_SERU_ARM23_LEAD, EVIL_SERU_ARM23_RIDERS,
        };
        self.parts_ride_lead(EVIL_SERU_ARM23_LEAD, &EVIL_SERU_ARM23_RIDERS);
    }

    fn parts_ride_lead(&mut self, lead: u32, riders: &[u32]) {
        let Some(scene) = self.casting.active_summon.as_mut() else {
            return;
        };
        let Some(lead) = scene
            .parts
            .iter()
            .find(|p| !p.finished && p.tag == Some(lead))
        else {
            return;
        };
        let (x, y, z) = (lead.state.world_x, lead.state.world_y, lead.state.world_z);
        for part in scene
            .parts
            .iter_mut()
            .filter(|p| !p.finished && p.tag.is_some_and(|t| riders.contains(&t)))
        {
            part.state.world_x = x;
            part.state.world_y = y;
            part.state.world_z = z;
        }
    }

    /// Apply PROT 0927's arm `phase` writes for one pass of its director;
    /// `passed` is whether the arm's countdown let it through.
    ///
    /// | arm | writes (on its pass) |
    /// |---|---|
    /// | 0 (`0x801F6B30..0x801F6D0C`) | each live monster: pose saved, moved to the alternate-family seat `0x80077628 + (count + 3) * 0x20` at `x / 6`, `z / 2`, facing `0`, hidden; the backdrop pair's `+0x78 = 0x1000` |
    /// | 2 (`0x801F6DC8..0x801F6F6C`) | object-effect row 1 = angles `0`, bounds `(-0x300, 0)`, creature `+0x42 = 2`, seated at `(0, _, 0x1C0)` facing `0x800` |
    /// | 2 (`0x801F6F74..0x801F7044`, every pass, the drive poll's busy ones included) | party hidden; each live monster shown |
    /// | 18 (`0x801F7400..0x801F74D4`) | row 1 = angles `(0x400, 0, 0)`, bounds `(-0x800, 0x800)`; creature at `y = 0x100`, `z = 0x800`; each live monster at `z = -0x400`, hidden |
    /// | 19 (`0x801F750C..0x801F7520`, every pass) | creature `z -= 3` a tick |
    /// | 21 (`0x801F772C..0x801F77A4`) | each live monster shown |
    /// | 26 (`0x801F7CEC`) | creature `+0x42 = 0` |
    /// | 27 (`0x801F805C..0x801F8170`) | each live monster back on its saved pose; creature hidden; caster shown |
    /// | 27 (`0x801F7F40..0x801F7FC8`, every pass) | each live monster's rate `2`, `0` on its get-up entry |
    /// | 28 (`0x801F81D8..0x801F828C`, every pass) | each live monster back on its saved pose, rate `2` |
    ///
    /// Arm 0 also halves each monster's render scale (`+0x72 = 0x800`) and
    /// its node radius `+0x58` (`0x801F6C90..0x801F6CAC`), which the ground
    /// shadow reads; arm 27 puts the scale back to `0x1000` and doubles the
    /// radius (`0x801F8104..0x801F8110`).
    ///
    /// PORT: overlay_summon_juggernaut_0927_801f6a84 (PROT 0927; the seat, row-1 and backdrop writes of arms 0, 2, 18, 19, 21, 26, 27 and 28)
    pub(in crate::world) fn apply_juggernaut_writes(
        &mut self,
        phase: u8,
        passed: bool,
        monster_count: u8,
        spell_id: u8,
    ) {
        let party = usize::from(self.party.party_count);
        let monsters = usize::from(monster_count);
        let map = self.cast_seat_map();
        let monster_slots: Vec<(usize, usize)> = (0..monsters)
            .filter_map(|i| map.engine(3 + i as u8).map(|e| (i, usize::from(e))))
            .filter(|&(_, e)| self.actors.get(e).is_some_and(|a| a.battle.hp != 0))
            .collect();
        let creature = self.casting.summon_actor_slot.map(usize::from);
        // Arm 0 zeroes the shake word (`0x801F6B3C`); the epilogue runs it
        // down once a pass.
        if phase == 0 && passed {
            self.casting.module_shake = 0;
        }
        self.juggernaut_shake();
        self.juggernaut_ride_lead();
        // Arm 19 walks the creature every pass, ahead of its gate, `3` a
        // vsync: a tick that hands over walks its pass's owed ticks too.
        let ticks = 1 + if passed {
            i16::from(self.casting.module_cam.countdown.1)
        } else {
            0
        };
        if phase == 19
            && let Some(a) = creature.and_then(|c| self.actors.get_mut(c))
        {
            a.move_state.world_z = a.move_state.world_z.wrapping_sub(3 * ticks);
        }
        // The creature's clips and rates (`s3 = actor_table[7]`): arms 19 and
        // 24 store the playing clip every pass with no restage bump
        // (`0x801F7524`, `0x801F7AD4`); arms 12 and 14 freeze the rate once
        // the clip frame `+0x68` reaches `0x240` / `0x2D0` (`0x801F70F0`,
        // `0x801F724C`); arms 11, 13, 18 and 23 set the rate and step the
        // staged clip on their pass.
        if let Some(slot) = creature.map(|c| c as u8) {
            let mut s = self.cast_view(slot);
            // The render node's clip cursor `+0x68` (`lh v0,0x68(v0)`).
            let frame = self
                .actors
                .get(usize::from(slot))
                .and_then(|a| a.battle_animation.as_ref())
                .map_or(0, |p| p.cursor_sixteenths());
            match phase {
                19 => s.staged_anim = 3,
                24 => s.staged_anim = 5,
                12 if frame >= 0x240 => s.anim_rate = 0,
                14 if frame >= 0x2D0 => s.anim_rate = 0,
                _ => {}
            }
            if passed {
                match phase {
                    11 => s.anim_rate = 8,
                    13 | 18 => {
                        s.anim_rate = 8;
                        let next = s.staged_anim.wrapping_add(1);
                        legaia_engine_cast::cast_module_ticks::stage_clip(&mut s, next);
                    }
                    23 => {
                        s.anim_rate = 2;
                        let next = s.staged_anim.wrapping_add(1);
                        legaia_engine_cast::cast_module_ticks::stage_clip(&mut s, next);
                    }
                    _ => {}
                }
            }
            self.write_cast_view(slot, &s);
        }
        if phase == 28 {
            self.juggernaut_restore_monsters(&monster_slots);
        }
        // Arms 27 and 28 store each live monster's rate on every pass: `2`
        // (`0x801F7F8C`, `0x801F8234`), and on arm 27 `0` for a monster whose
        // playing clip is its get-up entry `+0x1F2` (`lbu 0x1d9` / `lbu
        // 0x1f2` / `bne`, `sb zero,0x21d` at `0x801F7F98..0x801F7FAC`).
        if matches!(phase, 27 | 28) {
            for &(_, e) in &monster_slots {
                let on_get_up = phase == 27
                    && self.battle_current_anim(e) == self.cast_view(e as u8).reaction_gate;
                if let Some(a) = self.actors.get_mut(e) {
                    a.battle.anim_rate =
                        legaia_engine_battle_vm::battle_anim_rate::AnimRate(if on_get_up {
                            0
                        } else {
                            2
                        });
                }
            }
        }
        // Arm 2's drive poll branches busy to the arm's tail
        // (`bnez v0,0x801F6F74` at `0x801F6D8C`), where the passing pass
        // falls too: every pass of the arm hides the party and shows each
        // live monster (`0x801F6F74..0x801F7044`), so the row stands while
        // the drive is still seeking.
        if phase == 2 {
            for s in 0..party {
                if let Some(a) = map
                    .engine(s as u8)
                    .and_then(|e| self.actors.get_mut(usize::from(e)))
                {
                    a.battle.render_color = 0;
                    a.battle.render_flag = HIDDEN;
                }
            }
            for &(_, e) in &monster_slots {
                if let Some(a) = self.actors.get_mut(e) {
                    a.battle.render_color = SHOWN_TINT;
                    a.battle.render_flag = 0;
                }
            }
        }
        if !passed {
            return;
        }
        // The flush runs ahead of the arm's own spawns, which the band seats
        // after the module's pass.
        if legaia_engine_cast::cast_module_camera::juggernaut_flushes_pool(phase) {
            self.casting.juggernaut_pool_flush();
        }
        match phase {
            0 => {
                self.casting.module_saved_poses.clear();
                for &(i, e) in &monster_slots {
                    let seat =
                        legaia_engine_battle::battle_seats::monster_seat(monsters as u8, i, true);
                    let radius = self.battle_separation_radius(e);
                    let Some(a) = self.actors.get_mut(e) else {
                        continue;
                    };
                    self.casting.module_saved_poses.push((
                        e,
                        [
                            a.move_state.world_x,
                            a.move_state.world_y,
                            a.move_state.world_z,
                        ],
                        a.battle.facing_angle,
                    ));
                    // `mult x, 0x2AAAAAAB` / `mfhi` / `subu` the sign, with
                    // no shift (`0x801F6B94..0x801F6C08`): a sixth.
                    a.move_state.world_x = seat.x / 6;
                    a.move_state.world_z = seat.z / 2;
                    a.battle.facing_angle = 0;
                    // The render node at half scale (`sh 0x800,0x72` at
                    // `0x801F6C7C`), back to unity on arm 27 (`0x801F80F0`).
                    a.battle.render_scale = Some(0x800);
                    a.battle.render_radius = Some(radius / 2);
                    a.battle.render_color = 0;
                    a.battle.render_flag = HIDDEN;
                }
                self.battle.backdrop_cue =
                    legaia_engine_battle_vm::battle_ground_grid::BACKDROP_CUE_FULL;
            }
            2 => {
                self.object_effect.write(1, [0, 0, 0, -0x300, 0]);
                self.casting.module_creature_clip_kind = 2;
                self.casting.module_cam.creature_floor_clip = true;
                if let Some(a) = creature.and_then(|c| self.actors.get_mut(c)) {
                    a.battle.floor_clip = true;
                }
            }
            18 => {
                self.object_effect.write(1, [0x400, 0, 0, -0x800, 0x800]);
                if let Some(a) = creature.and_then(|c| self.actors.get_mut(c)) {
                    a.move_state.world_y = 0x100;
                    a.move_state.world_z = 0x800;
                }
                for &(_, e) in &monster_slots {
                    if let Some(a) = self.actors.get_mut(e) {
                        a.move_state.world_z = -0x400;
                        a.battle.render_color = 0;
                        a.battle.render_flag = HIDDEN;
                    }
                }
            }
            21 => {
                for &(_, e) in &monster_slots {
                    if let Some(a) = self.actors.get_mut(e) {
                        a.battle.render_color = SHOWN_TINT;
                        a.battle.render_flag = 0;
                    }
                }
            }
            26 => {
                self.juggernaut_final_hits(spell_id);
                self.casting.module_cam.creature_floor_clip = false;
                self.casting.module_creature_clip_kind = 0;
                if let Some(a) = creature.and_then(|c| self.actors.get_mut(c)) {
                    a.battle.floor_clip = false;
                }
            }
            27 => {
                self.juggernaut_restore_monsters(&monster_slots);
                for &(_, e) in &monster_slots {
                    if let Some(a) = self.actors.get_mut(e) {
                        a.battle.render_scale = Some(0x1000);
                        a.battle.render_radius = a.battle.render_radius.map(|r| r.wrapping_shl(1));
                    }
                }
                if let Some(a) = creature.and_then(|c| self.actors.get_mut(c)) {
                    a.battle.render_color = 0;
                    a.battle.render_flag = HIDDEN;
                }
                let caster = usize::from(self.battle_ctx.active_actor);
                if let Some(a) = self.actors.get_mut(caster) {
                    a.battle.render_color = SHOWN_TINT;
                    a.battle.render_flag = 0;
                }
            }
            _ => {}
        }
    }

    /// Arms 27 / 28's restore of the poses arm 0 saved (`0x801F80B0..`,
    /// `0x801F823C..`): position and facing, for each live monster.
    fn juggernaut_restore_monsters(&mut self, live: &[(usize, usize)]) {
        for &(slot, pos, facing) in &self.casting.module_saved_poses {
            if !live.iter().any(|&(_, e)| e == slot) {
                continue;
            }
            if let Some(a) = self.actors.get_mut(slot) {
                [
                    a.move_state.world_x,
                    a.move_state.world_y,
                    a.move_state.world_z,
                ] = pos;
                a.battle.facing_angle = facing;
            }
        }
    }

    /// One sweep of the stager's arms 3 and 4 (arm 3 falls into arm 4 at
    /// `0x801F8698`). A party cast makes it on each of those calls and the rolls
    /// are its damage, so the band folds nothing and only banks their XP; a
    /// monster's cast of the id has no such roll and lands through the fold.
    fn juggernaut_stager_sweep(&mut self, spell_id: u8) {
        // The band has its stager out of the world for this tick.
        let caster = self.battle_ctx.active_actor;
        if caster >= self.party.party_count {
            self.fold_pending_cast();
            return;
        }
        // The push's delay slot stores `0` to the readout flag
        // (`0x801F8778`): the sweep's numerals do not open the cluster.
        self.battle.combo_cluster_held = true;
        self.run_cast_module_aoe_as(caster, spell_id, super::super::AOE_STAGER_WORKING_ARM);
        if self.casting.pending_cast.is_some() {
            self.casting.module_skips_fold = true;
            self.fold_pending_cast();
        }
        self.bank_juggernaut_hit_xp(caster, spell_id);
    }

    /// The fold banks only the first sweep's rolls, and the later hits have no
    /// fold to bank through.
    fn bank_juggernaut_hit_xp(&mut self, caster: u8, spell_id: u8) {
        let gain = std::mem::take(&mut self.casting.module_hit_xp);
        if gain != 0 {
            self.accrue_summon_spell_xp(caster, spell_id, gain);
        }
    }

    /// The kill-capable hit on arm 26's pass (`0x801F7DD4..0x801F7F24`): every
    /// live monster takes the summon roll again, clamped to its HP, staging its
    /// reaction with the animation rate at `2`.
    ///
    /// Each roll's numeral goes up between the wrapper and the clamp
    /// (`jal 0x801F44A0` at `0x801F7E20`). Nothing here stores `0` to the
    /// readout flag the wrapper's finisher raised (`FUN_801DD0AC` calls
    /// `FUN_801DDB30`), so the cluster opens on this pass with the stager
    /// sweeps' hits already counted: retail's film reads `3 HIT` /
    /// `TOTAL 4556` under the last numeral.
    fn juggernaut_final_hits(&mut self, spell_id: u8) {
        use legaia_engine_cast::cast_module_ticks as ticks;
        // The band has its stager out of the world for this tick.
        let caster = self.battle_ctx.active_actor;
        if caster >= self.party.party_count {
            return;
        }
        let ctx = self.cast_module_ctx();
        let map = self.cast_seat_map();
        let mut seats = self.cast_seat_row();
        // Each roll's finisher fills the spirit gauge on the live seat, which
        // the row's write-back keeps ([`World::fold_cast_seat_row`]).
        let orig = seats.clone();
        for i in 0..ctx.monster_count {
            let seat = ticks::FIRST_MONSTER_SEAT.saturating_add(i);
            let hittable = seats
                .get(usize::from(seat))
                .is_some_and(ticks::aoe_seat_is_hittable);
            let Some(target) = map.engine(seat).filter(|_| hittable) else {
                continue;
            };
            let roll = self
                .summon_module_roll(caster, target, spell_id)
                .map_or(0, |r| r as i32);
            self.push_sweep_popups(std::iter::once(seat), &[(seat, roll)]);
            if let Some(v) = seats.get_mut(usize::from(seat)) {
                ticks::apply_hit_floor_zero(v, roll);
                legaia_engine_cast::seru_magic_ticks::stage_reaction_bits(v);
                v.anim_rate = 2;
            }
        }
        self.fold_cast_seat_row(&orig, &seats);
        self.battle.combo_cluster_held = false;
        self.bank_juggernaut_hit_xp(caster, spell_id);
    }

    /// Run the op-`0x20` calls PROT 0927's parts made since its last tick
    /// through its stager `FUN_801F85A8`, in call order (the spawn arms'
    /// seats are made on the caller's frame, behind the part tick): arms 3..5 raise the salmon fades and the
    /// shake word, and arm 4's monster-row sweep lands the cast's outcome
    /// (the band's fold, once: retail's arm 4 is where the damage numbers
    /// come up, long before the body's arm 26).
    ///
    /// REF: FUN_801F85A8
    pub(in crate::world::battle::cast_band) fn run_juggernaut_stager_calls(
        &mut self,
        spell_id: u8,
    ) {
        use legaia_engine_cast::cast_module_ticks as ticks;
        let calls = std::mem::take(&mut self.casting.module_stager_calls);
        // The spawn arms' seats were made on the caller's frame
        // (`World::run_summon_part_stager_calls`).
        // A call the part walk made behind last pass's fade ticks: its fade
        // first steps and draws on this pass, as PROT 0906's flashes do
        // (`World::run_gizam_record_calls`).
        let step = self.battle_frame_step().max(1);
        for (arm, _) in calls {
            if let Some(t) = ticks::juggernaut_stager_fade(arm) {
                let mut fade = None;
                legaia_engine_system::fade::spawn_fade(
                    &mut fade,
                    &legaia_engine_battle_vm::battle_action::summon_fade_template(&t),
                    1,
                );
                if let Some(f) = fade.as_mut() {
                    f.step_vsyncs(step);
                }
                self.presentation.module_fades.extend(fade);
            }
            self.casting.module_shake += ticks::juggernaut_stager_shake(arm);
        }
        let _ = spell_id;
    }

    /// The row sweeps of this frame's stager calls, on the caller's frame:
    /// retail's arms 3 and 4 run inside the calling part's step (`0x801F8698`
    /// falls into arm 4), so their `FUN_801DD0AC` rolls draw on that frame.
    /// Run on the module's next tick, the two roll words a sweep draws landed
    /// a battle frame after a `--watch 0x80009010` recording's.
    pub(in crate::world) fn run_juggernaut_sweeps_now(&mut self, arms: &[u8]) {
        let spell_id = (927 - 903 + 0x81) as u8;
        for &arm in arms {
            if arm == super::super::AOE_STAGER_WORKING_ARM || arm == 3 {
                self.juggernaut_stager_sweep(spell_id);
            }
        }
    }

    /// Whether PROT 0906's stager record `0x801F7B80` runs as a part: the
    /// disc's module image is in the effect pool, so arm 4's spawns seat it.
    pub(in crate::world::battle::cast_band) fn gizam_record_runs(&self) -> bool {
        self.casting
            .effect_pool
            .as_ref()
            .is_some_and(|p| p.module(906).is_some())
    }

    /// PROT 0906's stager arm 1 on the frame of the call: the creature is lit
    /// and shown (`+0x04 = 0x3FF00000`, `+0x21C = 0`, `+0x0C = 0x1000`). Its
    /// record makes the call inside the part walk, ahead of the pass's body
    /// draw, so the creature stands in that pass's picture, in the blue the
    /// store left, and its node ticks from the pass behind it.
    ///
    /// REF: FUN_801F7740 (`0x801F780C..0x801F7838`)
    pub(in crate::world::battle::cast_band) fn show_gizam_creature(&mut self) {
        let Some(slot) = self.casting.summon_actor_slot else {
            return;
        };
        let mut ctx = legaia_engine_cast::cast_module_ticks::CastModuleCtx::default();
        let mut seat = self.cast_view(slot);
        legaia_engine_cast::cast_module_ticks::gizam_stager(&mut ctx, &mut seat, 1);
        if let Some(a) = self.actors.get_mut(usize::from(slot)) {
            a.battle.render_flag = seat.render_flag;
            a.battle.render_color = seat.present_04;
            a.battle.render_blend = seat.root_speed as u32;
            // Retail's tint pass writes the node's `+0x74` behind the call, from
            // the new word; this pass's latch was taken ahead of the parts.
            a.battle_node_colour_zero = Some(false);
        }
    }

    /// PROT 0906's stager arms `0..=2`, on the calls its record `0x801F7B80`
    /// makes (`WAIT 95`, `WAIT 63`, `WAIT 30`, op `0x20` arm 0, `WAIT 0`,
    /// arm 1, `WAIT 63`, arm 2). Arm 2 is the only way out of the tick's
    /// phase-5 hole (`ctx[+0x279] += 1`, `0x801F783C`), so the arm's length is
    /// the record's: each wait is drained `scalar * step` a pass until it runs
    /// out, and a wait that does not divide by the pass's step runs a pass
    /// over. Counted as one vsync clock instead, the arm ran `65` passes on a
    /// recording's own steps where retail's runs `66`.
    ///
    /// Phase 5 holds on the part: its countdown is kept up until the release,
    /// or until the record is long overdue (a part that was never seated).
    ///
    /// REF: FUN_801F7740 (PROT 0906's stager, arms 0..=2)
    pub(in crate::world::battle::cast_band) fn run_gizam_record_calls(
        &mut self,
        ctx: &mut legaia_engine_cast::cast_module_ticks::CastModuleCtx,
        seat: &mut legaia_engine_cast::cast_module_ticks::CastActorState,
    ) {
        use legaia_engine_cast::cast_module_camera as cam;
        use legaia_engine_cast::cast_module_ticks as ticks;
        let calls = std::mem::take(&mut self.casting.module_gizam_calls);
        if !self.gizam_record_runs() {
            return;
        }
        for arm in calls {
            if arm == 0 {
                // Retail's record makes the call inside the part walk, behind
                // the pass's fade ticks, so the pair first steps and first
                // draws on the pass after the call: the pass this tick runs
                // on, whose fade step the engine has already taken. Step it
                // here, or the flash fades a pass behind (the `0x84` film's
                // arm-5 tail read `.03` to `.86` on retail's luma less one
                // step).
                let step = self.battle_frame_step().max(1);
                for (t, id) in &cam::GIZAM_STAGER_FLASHES {
                    let mut fade = None;
                    legaia_engine_system::fade::spawn_fade(
                        &mut fade,
                        &legaia_engine_battle_vm::battle_action::summon_fade_template(t),
                        *id,
                    );
                    if let Some(f) = fade.as_mut() {
                        f.step_vsyncs(step);
                    }
                    self.presentation.module_fades.extend(fade);
                }
            } else {
                ticks::gizam_stager(ctx, seat, arm);
            }
        }
        if ctx.phase == legaia_engine_cast::seru_magic_ticks::GIZAM_MISSING_ARM {
            self.casting.module_gizam_waited += 1;
            if self.casting.module_gizam_waited < cam::GIZAM_STAGER_RELEASE_TICK + 96 {
                let floor = 2 * cam::SPEED_SCALAR;
                let cd = &mut self.casting.module_cam.countdown.0;
                *cd = (*cd).max(floor);
            }
        }
    }

    /// Run the op-`0x20` calls PROT 0966's parts made since its last tick
    /// through its stager `FUN_801F8D64`, in call order. The spawn arms'
    /// seats were made on the caller's frame, behind the part tick
    /// (`World::run_summon_part_stager_calls`); what is left is PROT 0927's
    /// arms 3..5 over this module's words. Returns the seats the sweeps hit.
    ///
    /// REF: FUN_801F8D64
    pub(in crate::world::battle::cast_band) fn run_evil_seru_stager_calls(
        &mut self,
        caster: u8,
        spell_id: u8,
    ) -> Vec<legaia_engine_cast::cast_module_ticks::AoeHit> {
        let calls = std::mem::take(&mut self.casting.module_stager_calls);
        // The calls a part made ran on its own frame
        // (`World::run_summon_part_stager_calls`); these are their hits.
        let mut hits = std::mem::take(&mut self.casting.module_esm_hits);
        for (arm, _) in calls {
            hits.extend(self.evil_seru_stager_arm(caster, spell_id, arm));
        }
        hits
    }

    /// One call of PROT 0966's stager arms 3..5: arm 4 (`0x801F8E4C`) raises
    /// the salmon flash, adds `0x14` to the shake word `0x801FA468` and sweeps
    /// the party row with the never-kill clamp; arm 3 (`0x801F8E38`) adds
    /// `0xC` and falls into it, so it sweeps too; arm 5 (`0x801F8FD0`) is the
    /// long flash alone. The band's fold owes nothing once a sweep has landed.
    ///
    /// REF: FUN_801F8D64
    pub(in crate::world) fn evil_seru_stager_arm(
        &mut self,
        caster: u8,
        spell_id: u8,
        arm: u8,
    ) -> Vec<legaia_engine_cast::cast_module_ticks::AoeHit> {
        use legaia_engine_cast::cast_module_ticks as ticks;
        // The call comes from inside the part walk, which retail runs after
        // the pass has ticked its fade actors (`FUN_80024E80` puts the new
        // actor on the list `0x801C9070` walked ahead of it): the salmon
        // fade first steps and first draws on the next pass, as the other
        // stager fades do (`ScreenFxState::module_fades_next_pass`). Joined
        // at once, the flash came up on the frame the HP fell, a pass ahead
        // of retail's every time.
        if let Some(t) = ticks::juggernaut_stager_fade(arm) {
            let mut fade = None;
            legaia_engine_system::fade::spawn_fade(
                &mut fade,
                &legaia_engine_battle_vm::battle_action::summon_fade_template(&t),
                1,
            );
            self.presentation.module_fades_next_pass.extend(fade);
        }
        self.casting.module_shake += ticks::juggernaut_stager_shake(arm);
        if arm != super::super::AOE_STAGER_WORKING_ARM && arm != 3 {
            return Vec::new();
        }
        self.casting.module_skips_fold = true;
        self.run_cast_module_aoe_as(caster, spell_id, super::super::AOE_STAGER_WORKING_ARM)
            .map(|r| r.aoe_hits)
            .unwrap_or_default()
    }

    /// PROT 0927's epilogue shake, once per call of its body
    /// ([`legaia_engine_cast::cast_module_ticks::juggernaut_shake_step`]);
    /// PROT 0966's body carries the same epilogue over its own word.
    ///
    /// Retail enters the body once a battle frame, so the word steps once a
    /// pass, whatever the frame step: the `0x99` recording's arm 12 holds
    /// TR y on `-208 + 16 t` plus an offset that alternates by `8 * w` a
    /// frame for twenty frames (stager arm 4's `0x14`). Stepped on every
    /// one-vsync tick of a step-`4` pass, the word ran out in five frames,
    /// netting `-16` a frame where retail swings.
    pub(in crate::world::battle::cast_band) fn juggernaut_shake(&mut self) {
        if !self.module_tick_opens_pass() {
            return;
        }
        let dy = legaia_engine_cast::cast_module_ticks::juggernaut_shake_step(
            &mut self.casting.module_shake,
        );
        if dy != 0
            && let Some(cam) = self.battle.camera.as_mut()
        {
            cam.drift_module(0, 0, dy as i16, 0);
        }
    }

    /// The NUL-terminated string at slot-B VA `va` of spell `spell_id`'s
    /// module image ([`ModuleCaption::ModuleString`]), read off the disc's
    /// copy the effect pool holds. `None` disc-free.
    ///
    /// [`ModuleCaption::ModuleString`]: legaia_engine_cast::cast_module_camera::ModuleCaption::ModuleString
    pub fn cast_module_string(&self, spell_id: u8, va: u32) -> Option<String> {
        const LINK_BASE: u32 = legaia_overlay_images::summon_overlay::SUMMON_OVERLAY_LINK_BASE;
        let entry = self.cast_module_for(spell_id)?;
        let module = self.casting.effect_pool.as_ref()?.module(entry)?;
        let off = va.checked_sub(LINK_BASE)? as usize;
        let tail = module.bytes.get(off..)?;
        let end = tail.iter().position(|&b| b == 0)?;
        std::str::from_utf8(&tail[..end]).ok().map(str::to_string)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_cast::cast_module_camera::{JUGGERNAUT_ARM23_LEAD, JUGGERNAUT_ARM23_RIDERS};

    /// The epilogue stands arm 23's other kept parts on the first one's point,
    /// and a part outside the handle table keeps its own.
    #[test]
    fn the_kept_parts_ride_the_first() {
        let mut w = World::new();
        let part = |tag: u32, x: i16| {
            let mut p = legaia_engine_effects::summon::SummonPartRuntime {
                model_sel: -1,
                reserved: 0,
                buf: vec![0x08],
                state: Default::default(),
                finished: false,
                origin: Some([0; 3]),
                tag: Some(tag),
                seat_pokes: Vec::new(),
                seat_halve_speed: false,
                halted_walks: 0,
                walk_reached: false,
                after_walk: false,
                priced: false,
            };
            p.state.world_x = x;
            p
        };
        let mut scene =
            legaia_engine_effects::summon::SummonScene::spawn_parts(&[], &[], 0, [0; 3]);
        scene.parts.push(part(JUGGERNAUT_ARM23_LEAD, 77));
        scene.parts.push(part(JUGGERNAUT_ARM23_RIDERS[12], 0));
        scene.parts.push(part(0x801F_91D0, 5));
        w.casting.active_summon = Some(scene);
        w.juggernaut_ride_lead();
        let parts = &w.casting.active_summon.as_ref().unwrap().parts;
        assert_eq!(parts[1].state.world_x, 77);
        assert_eq!(parts[2].state.world_x, 5);
    }
}
