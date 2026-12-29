//! Arming a cast and folding its outcome: target resolution, the player and
//! monster arms, the pending-cast fold and the cast-band settle.

use super::*;
use legaia_engine_battle_vm::battle_action::{ActionCategory, ActionState, StepOutcome};

/// PROT 0918 (Kemaro), whose hit the fold lands.
const KEMARO_ENTRY: u32 = 918;
/// PROT 0934 (Ozma), whose closing hit knocks every monster down.
const OZMA_ENTRY: u32 = 934;

impl World {
    /// Absolute actor slots a player cast lands on, from the submenu's
    /// resolution: a single-target shape takes the picked slot (enemy rows
    /// sit behind the party), a group shape takes the whole band.
    pub(in crate::world) fn spell_targets_for(
        &self,
        def: &legaia_engine_battle::spells::SpellDef,
        target_row: legaia_engine_battle::target_picker::CursorRow,
        target_slot: u8,
    ) -> Vec<u8> {
        use legaia_engine_battle::spells::SpellTarget;
        use legaia_engine_battle::target_picker::CursorRow;
        let party_count = self.party.party_count.clamp(1, 3);
        match def.target {
            SpellTarget::OneEnemy | SpellTarget::OneAlly | SpellTarget::SelfOnly => {
                let abs = match target_row {
                    CursorRow::Enemy => party_count + target_slot,
                    CursorRow::Ally => target_slot,
                };
                vec![abs]
            }
            SpellTarget::AllEnemies => (party_count..self.actors.len() as u8).collect(),
            SpellTarget::AllAllies => (0..party_count).collect(),
        }
    }

    /// The `+0x1DD` target byte a cast of `def` onto `targets` carries: a
    /// group shape is the group code the cast-begin facing store and the
    /// cue expander decode (`8` = the party, `9` = the enemy row), a single
    /// shape is the slot itself.
    fn cast_target_code(
        &self,
        def: &legaia_engine_battle::spells::SpellDef,
        targets: &[u8],
        caster: u8,
    ) -> u8 {
        use legaia_engine_battle::spells::SpellTarget;
        use legaia_engine_battle_vm::battle_target_group::{
            TARGET_GROUP_ENEMIES, TARGET_GROUP_PARTY,
        };
        let caster_is_party = caster < self.party.party_count;
        // A monster's scripted arm stores its own seat whatever the record's
        // shape says: Slime Divide `0x50` carries the all-allies `0x24`, and
        // `FUN_801E9FD4` stores `s7 + 3` (`sb v0,0x1dd(s4)` at `0x801EB9B4`),
        // so its cast-begin skips the facing store (`beq v0,t2` at `0x801E4350`).
        if !caster_is_party && targets == [caster] {
            return caster;
        }
        match def.target {
            // Codes are in retail's absolute numbering: 8 = party, 9 = the
            // enemy row - whichever side the caster stands on.
            SpellTarget::AllEnemies => {
                if caster_is_party {
                    TARGET_GROUP_ENEMIES
                } else {
                    TARGET_GROUP_PARTY
                }
            }
            SpellTarget::AllAllies => {
                if caster_is_party {
                    TARGET_GROUP_PARTY
                } else {
                    TARGET_GROUP_ENEMIES
                }
            }
            _ => targets.first().copied().unwrap_or(caster),
        }
    }

    /// Arm the action SM's Magic band for `caster`'s `def` cast onto
    /// `targets`: the committed category-2 action retail's menu confirm
    /// leaves for `FUN_801E295C` to seed (`actor[+0x1DE] = 2`, `+0x1DF` =
    /// the spell id, `+0x1DD` = the target byte), plus the [`PendingCast`]
    /// that owes the outcome.
    ///
    /// The band then does what retail's does: faces the target and debits
    /// the ability-bit-scaled MP at `0x28`, waits `0x14` frames at `0x29`,
    /// runs the trigger (the summon route for a Seru id), and carries the
    /// clips; the outcome folds at the seam the module docs name.
    pub(in crate::world) fn arm_player_cast(
        &mut self,
        caster: u8,
        def: &legaia_engine_battle::spells::SpellDef,
        targets: Vec<u8>,
    ) {
        let code = self.cast_target_code(def, &targets, caster);
        self.clear_action_stream(caster);
        if let Some(a) = self.actors.get_mut(caster as usize) {
            a.battle.active_target = code;
            a.battle.action_category = ActionCategory::Magic.as_byte();
            a.battle.params[0] = def.id;
            a.battle.sub_route = 0;
        }
        self.casting.pending_cast = Some(PendingCast {
            caster,
            spell_id: def.id,
            targets,
            on_flight: false,
        });
        self.battle_ctx.active_actor = caster;
        self.battle_ctx.queued_action = ActionCategory::Magic.as_byte();
        self.battle_ctx.action_state = ActionState::Begin.as_byte();
    }

    /// The monster twin of [`Self::arm_player_cast`]. A monster's stream
    /// carries its cast clip behind the spell id (`params[1]`, the `+0x1E0`
    /// byte the `0x29` arm stages into `+0x1DA` - see
    /// [`Self::monster_cast_clip`]), then its opening camera shot
    /// (`params[2]`, `+0x1E1`, a case of the cast-effect driver - see
    /// `SpellAnimPairs::opening_shot`), terminated at `params[3]`
    /// (`FUN_801E9FD4`, `0x801EA53C..0x801EA588`); a monster with no such
    /// clip installed stages the terminator at once and the band ends the
    /// action after the wait.
    pub(in crate::world) fn arm_monster_cast(
        &mut self,
        slot: u8,
        def: &legaia_engine_battle::spells::SpellDef,
        targets: Vec<u8>,
    ) {
        let code = match self.battle.forced_monster_group.take() {
            Some((caster, code)) if caster == slot => code,
            _ => self.cast_target_code(def, &targets, slot),
        };
        self.expansion_end_pack_cast();
        // The picker's own stores when it picked this cast; the walk again
        // for a cast it did not (a scripted override, a forced seed).
        let (clip, spirit_clip) = match self.battle.monster_core_clip.take() {
            Some((s, spell, clip, spirit)) if s == slot && spell == def.id => (clip, spirit),
            _ => {
                let c = self.monster_cast_clip(slot, def.id).unwrap_or(0xFF);
                (c, c)
            }
        };
        // A table that was not read stages the terminator in the shot's
        // place, the stream the port carried before the shot existed.
        let shot = self
            .battle
            .spell_anim_pairs
            .opening_shot(def.id)
            .unwrap_or(0xFF);
        self.clear_action_stream(slot);
        if let Some(a) = self.actors.get_mut(slot as usize) {
            a.battle.active_target = code;
            a.battle.action_category = ActionCategory::Magic.as_byte();
            a.battle.params[0] = def.id;
            a.battle.params[1] = clip;
            a.battle.params[2] = shot;
            a.battle.params[3] = 0xFF;
            a.battle.sub_route = 0;
            // The picker stores the same entry into `+0x1E7` one instruction
            // ahead of `+0x1E0` (`sb s2,0x1e7(s4)` at `0x801EA53C`, and the
            // `OneAlly` re-pick's `sb s5,0x1e7(s4)` at `0x801EA6C4`). That is
            // the byte the action seed's **Spirit band** stages instead of
            // `+0x1E0` (`lbu v0,0x1e7(s3); sb v0,0x1da(s3)` at
            // `0x801E3B4C..0x801E3B54`), which every monster cast of a
            // class-`< 0x14` record below id `0x65` - the heals and buffs -
            // runs through. A walk that found no entry writes neither byte.
            if spirit_clip != 0xFF {
                a.battle.queued_anim_b = spirit_clip;
            }
        }
        self.casting.pending_cast = Some(PendingCast {
            caster: slot,
            spell_id: def.id,
            targets,
            on_flight: false,
        });
        self.battle_ctx.active_actor = slot;
        self.battle_ctx.queued_action = ActionCategory::Magic.as_byte();
        self.battle_ctx.action_state = ActionState::Begin.as_byte();
    }

    /// The archive entry a monster's cast plays - the `+0x1E0` byte the
    /// picker `FUN_801E9FD4` stores beside the spell id.
    ///
    /// Retail's generic magic pick does not look the clip up by the spell id.
    /// It counts the record's live magic slots (`+0x21..+0x23` at `>= 2`,
    /// `0x801EA3E0..0x801EA408`), rolls `k = rand() % count`, then walks the
    /// entry table from index 2 counting the entries tagged `0x23`
    /// (`0x801EA4C8..0x801EA4D0`): the `k`-th one is the clip, and the spell
    /// is magic slot `count - 1 - k` (`+0x21 + (s1 - 1)` with `s1` counted
    /// down beside `k`, `0x801EA4E0..0x801EA544`). So the clip is keyed on the
    /// spell's **slot**, reversed, and on no tag the spell id names - Gimard's
    /// Tail Fire `0x27` plays his lone tag-`0x23` entry 8, which a search for
    /// tag `0x27` never finds (`battle_gimard_tail_fire_a` reads `+0x1E0 = 8`).
    ///
    /// A match does not leave the walk. Its stores (`0x801EA528..0x801EA544`)
    /// and the target-class arm fall through to the loop bottom
    /// (`0x801EA948`), which steps on to the next entry; only the slot-empty
    /// or MP-short arm (`0x801EA8B4`, `s2 = 0xFFFE`) exits. With `k` spent,
    /// every later tag-`0x23` entry matches again and overwrites `+0x1E0`, so
    /// the clip is the **last** tag-`0x23` entry from the `k`-th on: the
    /// Tower Guardian's Windhash (`k = 0`) and V-Windhash (`k = 1`) both
    /// stage entry `0x0B`, as `battle_tower_guardian_windhash_mid_cast`
    /// (`34 0B 0E FF`) and `battle_tower_guardian_v_windhash_mid_cast`
    /// (`57 0B 07 FF`) read.
    ///
    /// A spell outside the record's magic slots (a per-monster scripted
    /// cast) falls back to the entry whose tag is the spell id.
    ///
    /// PORT: FUN_801E9FD4 (the tag-`0x23` clip walk, `0x801EA4A4..0x801EA548`)
    pub(in crate::world) fn monster_cast_clip(&self, slot: u8, spell_id: u8) -> Option<u8> {
        /// The tag the picker walks for a castable's clip.
        const CAST_CLIP_TAG: u8 = 0x23;
        /// The walk starts past the idle and walk entries (`li s2,0x2`).
        const FIRST_CAST_ENTRY: usize = 2;
        let actor = self.actors.get(slot as usize)?;
        let clips = actor.battle_action_clips.as_ref()?;
        let magic = actor
            .battle_monster_id
            .and_then(|id| self.tables.monster_catalog.get(id))
            .map(|d| d.magic_attacks.as_slice())
            .unwrap_or(&[]);
        if let Some(m) = magic.iter().position(|&id| id == spell_id) {
            let k = magic.len() - 1 - m;
            return clips
                .iter()
                .enumerate()
                .skip(FIRST_CAST_ENTRY)
                .filter(|(_, c)| c.as_ref().is_some_and(|c| c.action_id == CAST_CLIP_TAG))
                .skip(k)
                .last()
                .and_then(|(i, _)| u8::try_from(i).ok());
        }
        clips
            .iter()
            .position(|c| c.as_ref().is_some_and(|c| c.action_id == spell_id))
            .and_then(|i| u8::try_from(i).ok())
    }

    /// Fold the owed cast's outcome - exactly once. The MP was the band's
    /// (`0x28`), so the fold is the prepaid one; a monster cast also rolls
    /// its move's impact-status and AGL-status procs onto what it reached.
    pub(in crate::world) fn fold_pending_cast(&mut self) {
        let Some(pc) = self.casting.pending_cast.take() else {
            return;
        };
        self.fold_cast(pc);
    }

    /// Fold the owed cast onto `target` alone and keep the rest owed - the
    /// hit one homing effect child lands
    /// ([`legaia_engine_effects::action_effect_script::HomingSlots::hits`]). A target the
    /// cast does not owe is left alone.
    ///
    /// REF: FUN_801E09F8 (the effect-child hit arm `0x801E1844..0x801E1A68`,
    /// one victim per landed slot)
    pub(in crate::world) fn fold_pending_cast_target(&mut self, target: u8) {
        let Some(mut pc) = self.casting.pending_cast.take() else {
            return;
        };
        let Some(i) = pc.targets.iter().position(|&t| t == target) else {
            self.casting.pending_cast = Some(pc);
            return;
        };
        pc.targets.remove(i);
        let caster = pc.caster;
        let one = PendingCast {
            targets: vec![target],
            ..pc.clone()
        };
        // The flight has already drawn the move's lists on its way; every
        // per-target fold finds them held, not just the first.
        self.casting.homing_holds_lists = Some(caster);
        let stoned = self.raw_status_word(target)
            & legaia_engine_battle_vm::status_effects::display_flags::STONE
            != 0;
        self.fold_cast(one);
        // The hit arm turns its victim to face the caster unless it stands
        // Stoned (`+0x16E & 4`, `0x801E19FC..0x801E1A08`):
        // `FUN_80019B28(victim[+0x38], victim[+0x34], caster[+0x38],
        // caster[+0x34])` stored to the victim's `+0x46`
        // (`0x801E1A20..0x801E1A54`), the caster being `ctx[+0x13]`
        // (`0x801E1850`). Live pairs at both ends, unlike the melee strike's
        // body-pair turn. `battle_gimard_tail_fire_*`'s Vahn reads `4068`
        // turned onto Gimard.
        if !stoned {
            self.turn_victim_to_caster(target, caster);
        }
        if pc.targets.is_empty() {
            self.casting.homing_holds_lists = None;
        } else {
            self.casting.pending_cast = Some(pc);
        }
    }

    /// Turn battle slot `victim` to face `caster` along the two live pairs
    /// `+0x34` / `+0x38` - the homing hit arm's turn
    /// (`FUN_801E09F8`, `0x801E1A20..0x801E1A54`).
    ///
    /// The arm runs in the draw tick (`jal 0x801E09F8` at `0x80048130`),
    /// behind every seat's node tick and ahead of the body draws
    /// (`jal 0x80048A08` at `0x800482E0`). The victim's node has copied its
    /// heading by then, so the landing pass draws the body on the old one
    /// ([`BattleState::node_yaw_hold`]).
    pub(in crate::world) fn turn_victim_to_caster(&mut self, victim: u8, caster: u8) {
        let (Some(v), Some(c)) = (
            self.actors.get(usize::from(victim)),
            self.actors.get(usize::from(caster)),
        ) else {
            return;
        };
        let facing = legaia_engine_battle_vm::battle_action::bearing_12bit_approx(
            v.move_state.world_z,
            v.move_state.world_x,
            c.move_state.world_z,
            c.move_state.world_x,
        ) & 0xFFF;
        let old = v.battle.facing_angle;
        self.actors[usize::from(victim)].battle.facing_angle = facing;
        if self.battle.in_draw_cast_tick && facing != old {
            let mut headings: Vec<u16> =
                self.actors.iter().map(|a| a.battle.facing_angle).collect();
            headings[usize::from(victim)] = old;
            self.hold_turned_node_yaws(&headings);
        }
    }

    /// Turn party seat `seat` with its back to the caster's bearing:
    /// `FUN_80019B28(caster[+0x38], caster[+0x34], seat[+0x38], seat[+0x34]) +
    /// 0x800` into `+0x46` (PROT 0957's sweep, `0x801F75A4..0x801F75CC`).
    pub(in crate::world::battle) fn face_seat_away_from_caster(&mut self, seat: u8, caster: u8) {
        let Some(c) = self.actors.get(usize::from(caster)) else {
            return;
        };
        self.face_seat_away_from(seat, (c.move_state.world_x, c.move_state.world_z));
    }

    /// [`Self::face_seat_away_from_caster`] off the ground pair `(x, z)`.
    fn face_seat_away_from(&mut self, seat: u8, (x, z): (i16, i16)) {
        let Some(s) = self.actors.get_mut(usize::from(seat)) else {
            return;
        };
        s.battle.facing_angle = legaia_engine_battle_vm::battle_action::bearing_12bit_approx(
            z,
            x,
            s.move_state.world_z,
            s.move_state.world_x,
        )
        .wrapping_add(0x800)
            & 0xFFF;
    }

    /// [`Self::run_cast_module_code`] with what retail's frame does behind
    /// the module's pass and the engine would otherwise do inside it or not
    /// at all: the sweep's heading store ([`Self::turn_swept_seats`]) and the
    /// order of a solo clip's commit.
    ///
    /// Retail's frame runs the module, then the tint and ambient pass
    /// `FUN_80050120`, then the node ticks, which commit what the module
    /// staged. A stage made with the `+0x1DC` bump commits inside the pass
    /// here, so when that clip carries the solo byte:
    ///
    /// - the bystander sweep runs again, over the stores the arm made after
    ///   the stage. Curse All's arm 0 stages its clip
    ///   (`0x801F758C..0x801F75A0`) and then hides both rows
    ///   (`0x801F7650..0x801F770C`); the commit zeroes `+0x21C` on the side
    ///   the cast targets (`0x8004E240`), and the party stands lit beside
    ///   the caster;
    /// - the ambient pass still reads the latch from before the commit
    ///   (`BattleState::ambient_latch_hold`): Astral Slash's floor draws for
    ///   one more frame;
    /// - the bystanders the commit dims take their first ease step a pass
    ///   later, for the same reason (`BattleState::dim_sweep_hold`), and so
    ///   do the hidden seats it shows (`BattleState::unhide_sweep`): the
    ///   frame Curse All's arm 0 runs on draws no party member.
    pub(super) fn run_module_pass_code(
        &mut self,
        spell_id: u8,
        arm: u8,
    ) -> Option<crate::world::CastModuleCodeRun> {
        let party_hp = self.party_seat_hp();
        let latch = self.battle_ctx.gauge_rearm_latch;
        let dimmed = self.dimmed_seats();
        self.casting.module_solo_commit = false;
        self.casting.module_pass_party = (self.battle_ctx.active_actor >= self.party.party_count)
            .then(|| self.standing_party_seats());
        let black = self.black_node_roots();
        let run = self.run_cast_module_code(spell_id, arm);
        self.hold_moved_black_nodes(&black);
        // The body's own placements step before the pass's later stores into
        // them ([`Self::seat_run_module_placements`]).
        self.seat_run_module_placements();
        self.turn_swept_seats(spell_id, party_hp);
        if std::mem::take(&mut self.casting.module_solo_commit) {
            let hidden = self.hidden_seats();
            self.sweep_solo_bystanders();
            self.battle.ambient_latch_hold = Some(latch);
            self.battle.dim_sweep_hold = self.dimmed_seats() & !dimmed;
            // A seat the sweep shows keeps its hide until the next tint pass.
            let shown = hidden & !self.hidden_seats();
            self.battle.unhide_sweep[0] = shown;
            for (i, a) in self.actors.iter_mut().take(64).enumerate() {
                if shown >> i & 1 != 0 {
                    a.battle.render_flag =
                        legaia_engine_battle_vm::battle_target_group::RENDER_FLAG_HIDDEN;
                }
            }
        }
        run
    }

    /// Actor-table bits of the seats in the bystander dim arm.
    fn dimmed_seats(&self) -> u64 {
        use legaia_engine_battle_vm::battle_formulas::STATE_DIM;
        self.actors
            .iter()
            .take(64)
            .enumerate()
            .filter(|(_, a)| a.battle.render_flag == STATE_DIM)
            .fold(0, |m, (i, _)| m | 1 << i)
    }

    /// Actor-table bits of the seats under a hide
    /// ([`World::battle_body_hidden`]).
    fn hidden_seats(&self) -> u64 {
        use legaia_engine_battle_vm::battle_target_group::RENDER_FLAG_HIDDEN;
        self.actors
            .iter()
            .take(64)
            .enumerate()
            .filter(|(_, a)| {
                a.battle.render_flag == RENDER_FLAG_HIDDEN && a.battle.render_color == 0
            })
            .fold(0, |m, (i, _)| m | 1 << i)
    }

    /// Each party seat's live HP, for [`Self::turn_swept_seats`].
    fn party_seat_hp(&self) -> [u16; 3] {
        std::array::from_fn(|s| {
            if s < usize::from(self.party.party_count) {
                self.actors.get(s).map_or(0, |a| a.battle.hp)
            } else {
                0
            }
        })
    }

    /// The heading a monster's row sweep stores on every seat this module
    /// pass struck
    /// ([`legaia_engine_cast::cast_module_camera::capture_sweep_turn`]). The
    /// sweeps land through several routes - the band's fold, the body's own
    /// per-seat store - so the pass reads them off the HP it took, `before`
    /// being each seat's as the pass opened.
    fn turn_swept_seats(&mut self, spell_id: u8, before: [u16; 3]) {
        if self.battle_ctx.active_actor < self.party.party_count || self.party_seat_hp() == before {
            return;
        }
        let Some(entry) = self.cast_module_for(spell_id) else {
            return;
        };
        let body = legaia_engine_cast::cast_module_ticks::capture_tick_body(entry, spell_id);
        if let Some(turn) = legaia_engine_cast::cast_module_camera::capture_sweep_turn(entry, body)
        {
            self.turn_struck_seats(turn, before);
        }
    }

    /// Turn every party seat whose HP fell from `before` as `turn` says.
    fn turn_struck_seats(
        &mut self,
        turn: legaia_engine_cast::cast_module_camera::SweepTurn,
        before: [u16; 3],
    ) {
        use legaia_engine_cast::cast_module_camera::SweepTurn;
        let from = match turn {
            SweepTurn::Origin => (0, 0),
            SweepTurn::Caster => {
                let Some(c) = self.actors.get(usize::from(self.battle_ctx.active_actor)) else {
                    return;
                };
                (c.move_state.world_x, c.move_state.world_z)
            }
        };
        let after = self.party_seat_hp();
        for s in 0..before.len() {
            if after[s] < before[s] {
                self.face_seat_away_from(s as u8, from);
            }
        }
    }

    /// Whether the owed cast's outcome is its homing flight's to land: a
    /// monster's cast whose staged clip (`params[1]`, `+0x1E0`) carries an
    /// effect-script terminator - the record whose step seeds the homing
    /// slots - on a move the move-power table resolves, so the flight has a
    /// record to fly on.
    fn cast_fold_rides_the_flight(&self, pc: &PendingCast) -> bool {
        use legaia_engine_effects::action_effect_script as fx;
        if pc.caster < self.party.party_count
            || legaia_engine_effects::summon::PLAYER_SUMMON_IDS.contains(&pc.spell_id)
        {
            return false;
        }
        let Some(a) = self.actors.get(usize::from(pc.caster)) else {
            return false;
        };
        let clip = a.battle.params.get(1).copied().unwrap_or(0xFF);
        let terminates = a
            .battle_action_clips
            .as_ref()
            .and_then(|clips| clips.get(usize::from(clip))?.as_ref())
            .is_some_and(|c| {
                (0..fx::MAX_CURSOR)
                    .map_while(|k| fx::EffectRecord::at(&c.effect_script, k))
                    .any(|r| r.is_terminator())
            });
        terminates
            && self
                .tables
                .move_power
                .as_ref()
                .is_some_and(|cat| cat.fx_for_move_id(pc.spell_id).is_some())
    }

    /// Glare's roll belongs to its own pass: PROT 0940's arm 2 counts out,
    /// resolves Stone and its landing cue, and steps to arm 3
    /// (`0x801F6F30`, `0x801F6F9C..0x801F719C`, `0x801F71A0`). The band's closing
    /// seam would otherwise fold it some two seconds later. The band calls it
    /// with the phase the pass leaves on, right after the module tick that
    /// counted arm 2 out, so the roll draws the word retail's tick draws;
    /// the call at the next pass's head finds the cast already folded.
    pub(in crate::world) fn fold_glare_on_its_arm(&mut self, entry: u32, spell_id: u8, arm: u8) {
        if entry == 940 && spell_id == 0x3C && arm >= 3 {
            self.fold_pending_cast();
        }
    }

    fn fold_cast(&mut self, pc: PendingCast) {
        self.fold_cast_outcome(pc);
        // The bits the module's hit loop stored behind the rolls just folded.
        for (seat, bits) in std::mem::take(&mut self.casting.module_hit_status) {
            if let Some(a) = self.actors.get_mut(usize::from(seat)) {
                a.battle.field_flags |= bits;
            }
        }
    }

    fn fold_cast_outcome(&mut self, pc: PendingCast) {
        // A capture body that took a branch with no damage site (PROT 0953's
        // charge, `0x801F6CEC`) owes nothing: retail never reaches its
        // `FUN_801DD6B4` on that path.
        // So does PROT 0946's Call Wave, whose branch ends the module on arm 3
        // and never reaches Big Wave's damage site on arm 7.
        if self.cast_module_for(pc.spell_id)
            == Some(legaia_engine_cast::cast_module_ticks::CALL_WAVE_ENTRY)
            && !legaia_engine_cast::cast_module_ticks::call_wave_folds(pc.spell_id)
        {
            self.casting.module_skips_fold = true;
        }
        if std::mem::take(&mut self.casting.module_skips_fold) {
            let gain = std::mem::take(&mut self.casting.module_hit_xp);
            if gain != 0 {
                self.accrue_summon_spell_xp(pc.caster, pc.spell_id, gain);
            }
            return;
        }
        // Two casts in the band do not fold through the catalog at all:
        // PROT 0927 and PROT 0966 apply their damage inside the module's own
        // `0x801F6734` stager, over a seat range the spell record cannot
        // express and with a clamp that cannot kill. Where the module owns
        // the outcome, run the module - and do not also run the generic fold,
        // which would apply the hit twice.
        if self
            .run_cast_module_aoe_for(pc.caster, pc.spell_id)
            .is_some()
        {
            return;
        }
        // ...and neither do the three whole-row **tick** sweeps, once they
        // have run. PROT 0938's two bodies and PROT 0965's each roll their
        // own baked power per hittable seat and store the clamped net into
        // `+0x14C` themselves, over `actor_table[0 .. ctx[+0]]` - a seat
        // range the spell record cannot express, exactly like the two
        // stagers above. The one difference is the clamp: these kill, the
        // stagers cannot.
        //
        // The `phase > sweep_arm` test is what keeps this from *losing* an
        // outcome: a host that never drove the band past the sweep arm has
        // had no module damage applied, and skipping the generic fold there
        // would leave the cast owed forever instead of double-applied.
        if let Some(entry) = self.cast_module_for(pc.spell_id)
            && let Some(body) =
                legaia_engine_cast::cast_module_ticks::capture_tick_body(entry, pc.spell_id)
            && legaia_engine_cast::cast_module_ticks::tick_body_owns_the_fold(entry, body)
            && let Some(arm) = legaia_engine_cast::cast_module_ticks::sweep_arm_for(entry, body)
            && self.casting.module_phase > arm
        {
            return;
        }
        // --- the fourteen trampoline arms ---
        // The same property for the three whole-row sweeps among them (PROT
        // 0941's `0xB9`, 0950's `0xAB`, 0956's `0x71`): each rolls its own
        // baked power per hittable seat and stores the clamped net into
        // `+0x14C` itself, over a seat range the spell record cannot express.
        // The `phase > arm` test is the same guard - a host that never drove
        // the band past the sweep arm is still owed the generic fold.
        if let Some(entry) = self.cast_module_for(pc.spell_id)
            && let Some(body) =
                legaia_engine_cast::cast_module_ticks::capture_tick_body(entry, pc.spell_id)
            && let Some(arm) = legaia_engine_cast::cast_arm_ticks::arm_sweep_arm(entry, body)
            && self.casting.module_phase > arm
        {
            return;
        }
        // A monster's capture-class special is not in the catalog (its record
        // is the module's), so the fold resolves it the way the arm did -
        // and only when the module has a damage site to seed it with; a
        // status-only body (Glare) folds nothing here.
        let def = self
            .tables
            .spell_catalog
            .get(pc.spell_id)
            .cloned()
            .or_else(|| {
                self.monster_capture_power(pc.caster, pc.spell_id)
                    .and_then(|_| self.monster_cast_def(pc.spell_id))
            });
        let Some(def) = def else {
            // A status-only body still resolves its status: Glare's PROT
            // 0940 body rolls Stone on its victim and raises its caption
            // (`0x801F6F9C..0x801F719C`) with no damage site to seed a fold.
            if pc.caster >= self.party.party_count {
                self.apply_enemy_agl_status(pc.caster, pc.spell_id, &pc.targets);
            }
            return;
        };
        // PROT 0918's hit is this fold: its arm `0x12` rolls the wrapper and,
        // when the roll reaches the victim's HP, adds one to the caster's
        // Monsters Defeated word before it clamps (`sltu` at `0x801F87C8`, the
        // store at `0x801F881C`). The victim then goes back on idle, never its
        // knockdown, so the death arm credits nothing for it.
        let kemaro_hp: Vec<(u8, u16)> = if self.cast_module_for(pc.spell_id) == Some(KEMARO_ENTRY)
            && pc.caster < self.party.party_count
        {
            pc.targets
                .iter()
                .filter_map(|&t| Some((t, self.actors.get(usize::from(t))?.battle.hp)))
                .collect()
        } else {
            Vec::new()
        };
        // The impact arm rolls its status ahead of the damage wrapper on the
        // same pass (`jal 0x80056798` at `0x801E1630` / `0x801E1660` /
        // `0x801E16FC`, then `jal 0x801DD0AC` at `0x801E188C`), so the
        // damage rolls one draw later. A capture-class cast has no such arm:
        // its module lands the hit and stores what it stores itself, so the
        // move-power record its id maps to (Chaos Flare, Dead End Crisis and
        // Stone Circle read impact `1`) lights no fire on the victim.
        if pc.caster >= self.party.party_count && !self.is_capture_class_move(def.id) {
            let standing: Vec<u8> = pc
                .targets
                .iter()
                .copied()
                .filter(|&t| {
                    self.actors
                        .get(usize::from(t))
                        .is_some_and(|a| a.battle.hp != 0)
                })
                .collect();
            self.apply_enemy_move_status(pc.caster, def.id, &standing);
        }
        self.casting.module_fold_knocks_down = pc.caster < self.party.party_count
            && self.cast_module_for(pc.spell_id) == Some(OZMA_ENTRY);
        self.cast_spell_on_slots_prepaid(pc.caster, &def, &pc.targets);
        self.casting.module_fold_knocks_down = false;
        for (t, before) in kemaro_hp {
            if before > 0
                && self
                    .actors
                    .get(usize::from(t))
                    .is_some_and(|a| a.battle.hp == 0)
            {
                self.credit_monster_defeated(pc.caster);
            }
        }
        self.casting.module_fold_quiet = false;
        self.casting.module_fold_unstaged = false;
        if pc.caster >= self.party.party_count {
            self.apply_enemy_agl_status(pc.caster, def.id, &pc.targets);
        }
    }

    /// The live loop's post-step glue for the cast band: fold the owed cast
    /// at retail's seam.
    ///
    /// * A monster's cast whose clip seeds a homing flight folds per target
    ///   on the pass that target's effect child lands its hit - retail's
    ///   only damage site for it (`FUN_801E09F8`, `jal 0x801DD0AC` at
    ///   `0x801E188C`, reached when a landed slot's counter has run out).
    ///   `battle_gimard_tail_fire_b` holds that instant: `0x2B`, 46 vsyncs
    ///   into the cast clip, the victim's reaction clip and hit tint just
    ///   staged. [`World::tick_homing_slots`] makes the call.
    /// * Any other non-summon cast folds the frame the SM leaves `0x29` for
    ///   the anim chain (the module has been paged in and the first clip
    ///   staged); the party trigger already folded the `< 0x25` arm's cast.
    /// * The summon route (`0x29 -> 0x32`) leaves the fold to the stager's
    ///   strike.
    /// * Any door out of the bands (`0x50` and above: done, the capture
    ///   branch) folds whatever is still owed, so a cast never spends its MP
    ///   for nothing.
    pub(in crate::world) fn settle_cast_band(&mut self, outcome: &StepOutcome) {
        let Some(pc) = &self.casting.pending_cast else {
            return;
        };
        if pc.caster != self.battle_ctx.active_actor {
            return;
        }
        let StepOutcome::Transition { from, to } = *outcome else {
            return;
        };
        let left_precast = from == ActionState::MagicPreCastWait.as_byte()
            && to != ActionState::MagicPreCastWait.as_byte()
            && to != ActionState::SummonInvoke.as_byte();
        // The capture band (`0x6E..=0x71`) sits above `0x50` in the state
        // space but is not a door out: its module has not run yet, so its
        // fold waits for the band's own exit into `0x50`, after the caster's
        // stages and the module's arms - where retail's module lands its hit.
        let capture_band = (ActionState::MagicCaptureBranch.as_byte()
            ..=ActionState::MagicCaptureFinalize.as_byte())
            .contains(&to);
        let band_over = to >= ActionState::DoneCleanup.as_byte() && !capture_band;
        if left_precast && !band_over && self.cast_fold_rides_the_flight(pc) {
            if let Some(pc) = self.casting.pending_cast.as_mut() {
                pc.on_flight = true;
            }
            return;
        }
        if left_precast || band_over {
            self.fold_pending_cast();
        }
    }
}

#[cfg(feature = "test-drivers")]
impl World {
    /// [`Self::fold_glare_on_its_arm`], which the capture band calls after a
    /// module pass that left its arm; for the differential that walks a cast
    /// through [`Self::run_cast_module_code`] beside the module image.
    pub fn drive_fold_glare_on_its_arm(&mut self, entry: u32, spell_id: u8, arm: u8) {
        self.fold_glare_on_its_arm(entry, spell_id, arm);
    }

    /// One capture-band pass of `spell_id`'s module at battle frame step
    /// `step`, on the battle-frame cadence: [`Self::module_pass`]'s `step`
    /// one-vsync ticks of [`Self::run_cast_module_code`], stopping on the
    /// tick an arm hands over, and Glare's fold after a tick that left its
    /// arm ([`Self::fold_glare_on_its_arm`]). The caller advances the display
    /// clock by `step` a pass, so every pass opens a battle frame.
    pub fn drive_capture_module_pass(&mut self, spell_id: u8, step: u8) -> bool {
        self.toggles.battle_sm_frame_cadence = true;
        let tick = self.clock.display_frames;
        self.battle.frame_clock.set_step(tick, step);
        self.casting.capture_spell = Some(spell_id);
        self.module_pass(|w| {
            let Some(spell) = w.casting.capture_spell else {
                return false;
            };
            let phase = w.casting.module_phase;
            let Some(run) = w.run_cast_module_code(spell, phase) else {
                return false;
            };
            if run.phase != phase {
                w.fold_glare_on_its_arm(run.prot_entry, spell, run.phase);
            }
            run.busy
        })
    }
}

#[cfg(test)]
mod sweep_turn_tests {
    use super::*;
    use legaia_engine_cast::cast_module_camera::SweepTurn;

    /// A row sweep turns the seats its pass struck, away from the caster or
    /// from the origin, and leaves the ones it did not reach.
    #[test]
    fn a_sweep_turns_only_the_seats_it_struck() {
        let turned = |turn: SweepTurn| {
            let mut w = World::new();
            for slot in 0..4 {
                w.spawn_actor(slot);
                w.actors[slot].battle.hp = 100;
            }
            w.party.party_count = 3;
            w.battle_ctx.active_actor = 3;
            w.actors[3].move_state.world_z = -0x200;
            for (slot, x) in [(0, 0x100), (1, -0x100), (2, 0)] {
                w.actors[slot].move_state.world_x = x;
                w.actors[slot].battle.facing_angle = 0x123;
            }
            let before = w.party_seat_hp();
            w.actors[0].battle.hp = 60;
            w.actors[1].battle.hp = 0;
            w.turn_struck_seats(turn, before);
            std::array::from_fn::<_, 3, _>(|s| w.actors[s].battle.facing_angle)
        };
        // Straight out from the origin, the two seats on either side of it
        // face opposite ways.
        let stone = turned(SweepTurn::Origin);
        assert_eq!(stone[0].wrapping_sub(stone[1]) & 0xFFF, 0x800);
        assert_eq!(stone[2], 0x123, "untouched");
        // Off a caster to one side of them they do not.
        let star = turned(SweepTurn::Caster);
        assert_ne!(star[0].wrapping_sub(star[1]) & 0xFFF, 0x800);
        assert_eq!(star[2], 0x123);
    }
}
