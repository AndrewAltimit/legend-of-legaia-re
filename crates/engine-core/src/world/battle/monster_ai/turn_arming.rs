//! Arming a turn's action: the monster turn entry, the AI companion, the party
//! and monster physical arms, the action-stream clear and the strike budget.

use super::*;

/// Songi's third form's party-wide cast (PROT 0963).
const GENOCIDAL_CANNON: u8 = 0xB3;
/// The record `+0x1C` value the `0xB3` AI arm latches the cannon with.
pub(in crate::world) const CANNON_ARMED: u8 = 0x17;

impl World {
    /// What the turn pick `FUN_801DABA4` decides for a monster it picks, with
    /// every draw that goes with it: the AI picker (`jal 0x801E9FD4` at
    /// `0x801DAF48`), the dead-target redirect `FUN_801DB124` it runs after
    /// it for every category (`0x801DAF50`), and a strike's counter roll
    /// (`0x801DAF74..0x801DB050`). The dispatch arms the result
    /// ([`Self::take_monster_turn`]).
    ///
    /// PORT: FUN_801DABA4 (the monster arm, `0x801DAF38..0x801DB0A0`)
    pub(in crate::world) fn decide_monster_turn(&mut self, slot: u8) -> MonsterAction {
        let mut action = self.pick_monster_action(slot);
        match &mut action {
            // A cast is category `2` with the spell id in `+0x1DF`; the kernel
            // re-rolls a fallen single target on its own side whenever the
            // spell's class byte is `>= 0x0A`, which every monster-reachable
            // record is. An all-side class (`8` / `9`) fails the kernel's
            // `target < 8` test and is left alone - the engine's resolved list
            // already holds only the living.
            MonsterAction::Cast { spell_id, targets } => {
                if let [single] = targets.as_mut_slice()
                    && *single != slot
                {
                    *single = self.redirect_dead_battle_target(*single, 2, *spell_id);
                }
            }
            // A strike aimed at a party member who has fallen since the pick
            // re-rolls a living one, so the approach never walks at a corpse
            // (the short step `0x19` has no timeout); the counter roll
            // follows the redirect.
            //
            // Both read the category the pick left in `+0x1DE`
            // (`lbu a2,0x1de(s0)` at `0x801DB18C`, `0x801DAF7C`): a walk that
            // matched nothing stores none, and its stale `0` neither
            // redirects nor rolls a counter.
            MonsterAction::Physical { target } => {
                let (category, param0) = self
                    .actors
                    .get(usize::from(slot))
                    .map_or((0, 0), |a| (a.battle.action_category, a.battle.params[0]));
                *target = self.redirect_dead_battle_target(*target, category, param0);
                self.roll_counterattack(slot, *target);
            }
            MonsterAction::Wait | MonsterAction::Flee => {}
        }
        action
    }

    /// The side-band stream a party member's turn starts: the turn pick's
    /// party arm seeds the applier's base `ctx[+0x277] = 3 * (char - 1)`
    /// off the seat's character id `0x8007BD10[seat]`
    /// (`0x801DB0D4..0x801DB0F4`), so the applier streams `readef.DAT` slot
    /// `0` / `3` / `6` for Vahn / Noa / Gala to CLUT `(0, 488)` and page
    /// `(512, 0)` (a base below `0x0C` uploads no second slot). Noa's slot is
    /// the blue whirlpool and ramp her Frost Breath's two floor parts sample
    /// (tpage `0x08`, CLUT `0x7A00`): a recording of
    /// `battle_garmel_party_noa_frost_breath_open` holds slot 3 in both,
    /// byte for byte. The pick reads the seat's HP first (`+0x16C == 0`
    /// streams nothing).
    ///
    /// REF: FUN_801DABA4 (the party arm of the base-byte seed), FUN_801F12D0
    pub(in crate::world) fn stream_party_turn_sideband(&mut self, slot: u8) {
        let Some(readef) = self.tables.readef_dat.clone() else {
            return;
        };
        if self
            .actors
            .get(usize::from(slot))
            .is_none_or(|a| a.battle.hp == 0)
        {
            return;
        }
        let group = self.party_roster_slot(usize::from(slot)) as u8;
        crate::battle_sideband_textures::write_readef_group_textures(
            &readef,
            group,
            &mut self.battle.vram_loads,
        );
    }

    /// The side-band stream every monster turn starts: the turn pick seeds
    /// the applier's base slot `ctx[+0x277] = 3 * record[+0x1C]` and arms it
    /// (`ctx[+0x276] = 1`), and the applier `FUN_801F12D0` uploads the
    /// group's pages to `(512, 0)` / `(640, 0)` with CLUT rows 488 / 490 -
    /// the pages a capture cast's records sample (Kiss of Death's lips at
    /// tpage `0x88`, CLUT `0x7A00`). The battle entry writes the formation's
    /// groups in seat order, so in a mixed formation the pages held the last
    /// seat's group whatever monster acted.
    ///
    /// REF: FUN_801DABA4 (the per-turn base-byte seed), FUN_801F12D0
    fn stream_monster_turn_sideband(&mut self, slot: u8) {
        let Some(readef) = self.tables.readef_dat.clone() else {
            return;
        };
        let Some(group) = self
            .actors
            .get(usize::from(slot))
            .and_then(|a| a.battle_monster_id)
            .and_then(|id| self.tables.monster_catalog.get(id))
            .map(|d| d.readef_group)
        else {
            return;
        };
        // The base is the record's live `+0x1C`, and Songi's third form
        // (`0xB3`) rewrites that byte as its cannon latch: the AI's arm
        // stores `0x17` (`0x801EBB84..0x801EBC34`), so every cannon turn streams group
        // `0x17` - the starfield page Genocidal Cannon's scanline wash
        // samples - and PROT 0963's last arm puts `0x16` back
        // (`0x801F80F8`). The engine keeps the byte in `b3_armed`.
        let latch = self
            .battle
            .monster_ai_state
            .b3_armed
            .get(usize::from(slot) % 8)
            .copied()
            .unwrap_or(0);
        let group = if latch != 0 { latch } else { group };
        crate::battle_sideband_textures::write_readef_group_textures(
            &readef,
            group,
            &mut self.battle.vram_loads,
        );
    }

    /// Arm a monster's turn at its dispatch: the action its pick decided
    /// ([`Self::decide_monster_turn`], parked since the pick), or one decided
    /// now for a seat no pick parked (a debug seed's forced turn, a test).
    pub(in crate::world) fn take_monster_turn(&mut self, slot: u8) {
        use legaia_engine_battle_vm::battle_action::ActionState;

        self.battle_ctx.active_actor = slot;
        self.stream_monster_turn_sideband(slot);
        // A debug seed's forced cast armed after the pick (the capture seed
        // primes it on the first battle tick, which can follow the round
        // start's pick) names this turn's action; the pick re-decides.
        let forced = self.battle.forced_monster_cast.filter(|(s, _)| *s == slot);
        let parked = self.parked_turn.monster.take();
        // On a run's category the seed names no cast: the seat leaves.
        let runs = forced.is_some() && self.battle.inflight_category == 5;
        if runs {
            self.battle.forced_monster_cast = None;
            // The picker's own store, which no pick made here.
            if let Some(a) = self.actors.get_mut(usize::from(slot)) {
                a.battle.action_category = 5;
            }
            if std::mem::take(&mut self.battle.forced_monster_cast_at_prompt) {
                self.stand_on_forced_ground();
            }
        }
        let action = match parked {
            _ if runs => MonsterAction::Flee,
            Some((s, a))
                if s == slot
                    && forced.is_none_or(|(_, spell)| {
                        matches!(a, MonsterAction::Cast { spell_id, .. } if spell_id == spell)
                    }) =>
            {
                a
            }
            _ => self.decide_monster_turn(slot),
        };
        match action {
            // A silenced/petrified caster can't cast - fall back to a physical
            // strike (mirrors the affordability fallback below).
            MonsterAction::Cast { .. } if self.battle.actor_blocked_from_magic(slot) => {
                self.arm_monster_physical(slot);
            }
            MonsterAction::Cast {
                spell_id,
                mut targets,
            } => {
                // Only an armed record casts the cannon (the `0x17` latch),
                // so a cast seeded straight onto the turn carries the latch
                // and its stream.
                if spell_id == GENOCIDAL_CANNON {
                    let i = usize::from(slot) % 8;
                    if self.battle.monster_ai_state.b3_armed[i] != CANNON_ARMED {
                        self.battle.monster_ai_state.b3_armed[i] = CANNON_ARMED;
                        self.stream_monster_turn_sideband(slot);
                    }
                }
                let group = self.monster_cast_def(spell_id).is_some_and(|d| {
                    matches!(
                        d.target,
                        legaia_engine_battle::spells::SpellTarget::AllEnemies
                            | legaia_engine_battle::spells::SpellTarget::AllAllies
                    )
                });
                if !self.confuse_retarget_cast(slot, group, &mut targets) {
                    self.arm_party_no_command(slot);
                    return;
                }
                // The seed is spent by the cast it names.
                if self.battle.forced_monster_cast == Some((slot, spell_id)) {
                    self.battle.forced_monster_cast = None;
                    if std::mem::take(&mut self.battle.forced_monster_cast_at_prompt) {
                        self.stand_on_forced_ground();
                    }
                    // Rogue's picker casts `0xB0..=0xB2` off the roll its
                    // last Element Change kept, and that roll also stored the
                    // record's element `+0x1D` (`0x801F8A90..0x801F8AA0`), so
                    // a seeded strike stands on the element it implies.
                    if let Some(&element) = spell_id.checked_sub(0xB0).and_then(|roll| {
                        legaia_engine_cast::cast_module_ticks::ELEMENT_CHANGE_ELEMENTS
                            .get(usize::from(roll))
                    }) {
                        self.apply_cast_element_change(element);
                    }
                }
                let def = self.monster_cast_def(spell_id);
                let mp = self
                    .actors
                    .get(slot as usize)
                    .map(|a| a.battle.mp)
                    .unwrap_or(0);
                if let Some(def) = def
                    && mp >= u16::from(def.mp_cost)
                {
                    // The cast is the action SM's Magic band, as in retail:
                    // `0x28` faces the target, raises the monster-only
                    // spell-name label and debits the MP, `0x29` waits and
                    // stages the cast clip, and the outcome folds the frame
                    // the band leaves `0x29` (`World::settle_cast_band`) -
                    // the impact-status and AGL procs ride the same fold.
                    self.arm_monster_cast(slot, &def, targets);
                    return;
                }
                // No catalog entry / unaffordable after the pick - fall
                // through to a physical strike.
                self.arm_monster_physical(slot);
            }
            MonsterAction::Physical { target } => {
                // AGL-driven multi-action budget: how many swings this monster
                // lands this turn (single swing when it has no AGL / swing data).
                // The picker's core ran it already when its physical arm
                // picked; the `0xB3` arm's cut, stored by the switch after
                // it, applies to those picks now.
                if self.battle.monster_budget_armed.take() == Some(slot) {
                    if std::mem::take(&mut self.battle.monster_ai_state.cut_strike_stream) {
                        self.battle.monster_strike_entries.truncate(1);
                        self.battle.monster_strike_budget = 1;
                    }
                } else {
                    self.arm_monster_strike_budget(slot);
                }
                self.clear_action_stream(slot);
                self.battle_ctx.queued_action = 3;
                self.battle_ctx.action_state = ActionState::Begin.as_byte();
                // The pick redirected the target off a fallen member
                // (`Self::decide_monster_turn`).
                let picks = std::mem::take(&mut self.battle.monster_strike_entries);
                if let Some(a) = self.actors.get_mut(slot as usize) {
                    a.battle.active_target = target;
                    a.battle.action_category = 3;
                    // The picker's physical branch writes its budget picks -
                    // archive entry indices - into the stream `+0x1DF..`
                    // (`FUN_801E9FD4`), and the strike loop stages each as its
                    // own swing clip whose hit events carry the swing's power
                    // byte (`super_queue_replace_*` holds a Gobu Gobu's
                    // `09 09 08`). An empty stream sent every AI strike down
                    // the clip-less immediate path: no swing clip, every hit
                    // in one tick, and the block roll keyed on the generic
                    // command byte `0x0C`, whose scalar is the largest.
                    let n = picks.len().min(a.battle.params.len().saturating_sub(1));
                    a.battle.params[..n].copy_from_slice(&picks[..n]);
                    a.battle.params[n] = 0;
                }
                self.maybe_confuse_retarget(slot);
            }
            // A monster with nothing to do (the sparring partner's
            // scripted rounds, a boss charging): category `0`, which the
            // seed sends straight to the Done band - `0x0A`, `0x0C`, `0x50`,
            // `0x51`, `0x5A` in full (`0x801E2E0C`).
            MonsterAction::Wait => self.arm_party_no_command(slot),
            MonsterAction::Flee => {
                // The picker's flee checkpoint fired: arm the Run band
                // (category 5). The action SM's seed routes a monster-slot
                // category-5 actor to the state-0x68 leave-battle arm
                // (`ActionState::CaptureStart` and siblings), which plays the
                // break-off and removes the monster from the pool.
                self.battle_ctx.queued_action = 5;
                self.battle_ctx.action_state = ActionState::Begin.as_byte();
            }
        }
    }

    /// Arm a generic physical strike for party member `slot` against the first
    /// living opponent, then apply any [`Self::maybe_confuse_retarget`]. Shared
    /// by the non-player-driven party turn and the confused-party turn (a
    /// confused member can't be controlled, so it auto-acts and the retarget
    /// flips its strike to a random living ally). No-op retarget when the member
    /// isn't confused, so the auto-resolve path is RNG-unchanged.
    /// What the queue builder does for every party seat before it looks at
    /// the seat: the special-trigger clear (`sw zero,0x696c(v1)` at
    /// `0x801EED88`), and with the companion on seat 1, her HP and MP back at
    /// 200 with both readouts (`0x801EEE20..0x801EEE38`). She cannot fall, and
    /// the bar never shows she was hit past the next party turn.
    ///
    /// PORT: FUN_801EED1C (`0x801EED5C..0x801EEE38`, the head)
    pub fn queue_builder_head(&mut self) {
        use legaia_engine_battle_vm::battle_action::AI_COMPANION_CHAR_ID;
        const PIN: u16 = 200;
        self.battle_ctx.super_trigger = false;
        if self.party.party_count > 1
            && self.party_roster_slot(1) as u8 + 1 == AI_COMPANION_CHAR_ID
            && let Some(a) = self.actors.get_mut(1)
        {
            a.battle.hp = PIN;
            a.battle.mp = PIN;
            a.battle.hp_display = Some(PIN);
            a.battle.hp_bar_pending = 0;
            // `sh 200,0x174` beside the `+0x150` store: the MP readout too.
            a.battle.mp_display = Some(PIN);
        }
    }

    /// Retail's delegated pick for the AI-controlled party member -
    /// `FUN_801EED1C`'s `DAT_8007BD10[slot] == 4` block, ported as
    /// [`vm::battle_action::ai_companion_pick`].
    ///
    /// Returns `false` when this slot is not the AI companion, so
    /// [`Self::arm_party_physical`] falls through to the plain auto-swing it
    /// has always used for the rest of the party.
    ///
    /// Two deviations from the bytes, both because retail's block was written
    /// for one seating and the engine's roster is not fixed to it:
    ///
    /// * retail writes battle seat `1` unconditionally
    ///   ([`vm::battle_action::AI_COMPANION_SEAT`]); the port writes the slot
    ///   whose roster character id is `4`, which is the same seat whenever
    ///   the companion is seated where retail seats it;
    /// * retail's target redraw loop is unbounded, so a row with no living
    ///   monster spins; the port bounds it and stands by.
    ///
    /// The target roll (`rand() % ctx[+1] + 3`) names a retail pool slot, and
    /// its liveness and guard-record reads are on that slot, so all three go
    /// through [`World::battle_seat_map`]. The companion sits in a two-member
    /// party, where the engine's first monster is slot `2`: read raw, the
    /// roll tested and aimed at the seat one past the monster it drew.
    ///
    /// The watched seat is retail's own: battle seat `0`, the party leader,
    /// **not** the companion itself.
    pub fn arm_ai_companion(&mut self, slot: u8) -> bool {
        use legaia_engine_battle_vm::battle_action::ActionState;
        use legaia_engine_battle_vm::battle_action::{
            AI_COMPANION_CHAR_ID, AI_COMPANION_MAGIC_SUB_ROUTE, AI_COMPANION_WATCHED_SEAT,
            AiCompanionPick, AiCompanionWatch, ai_companion_pick,
        };
        if self.party_roster_slot(slot as usize) as u8 + 1 != AI_COMPANION_CHAR_ID {
            return false;
        }
        let watch = self
            .actors
            .get(AI_COMPANION_WATCHED_SEAT as usize)
            .map(|a| AiCompanionWatch {
                hp: a.battle.hp,
                hp_max: a.battle.max_hp,
                status: self.raw_status_word(AI_COMPANION_WATCHED_SEAT),
            })
            .unwrap_or_default();
        let table = self
            .actors
            .len()
            .min(crate::world::battle::cast_band::BATTLE_TABLE_SLOTS);
        let monster_count = (self.party.party_count as usize..table)
            .filter(|&s| self.actors[s].active)
            .count() as u8;
        let alive: Vec<bool> = (0..table).map(|s| self.actors[s].battle.hp != 0).collect();
        let guard: Vec<u8> = (0..table)
            .map(|s| {
                self.actors[s]
                    .battle_monster_id
                    .and_then(|id| self.tables.monster_catalog.get(id))
                    .map(|d| d.swing_class)
                    .unwrap_or(0)
            })
            .collect();
        let seats = self.battle_seat_map();
        let engine = |r: u8| seats.engine(r).map(usize::from);
        let pick = ai_companion_pick(
            watch,
            monster_count,
            |r| {
                engine(r)
                    .and_then(|e| alive.get(e).copied())
                    .unwrap_or(false)
            },
            |r| engine(r).and_then(|e| guard.get(e).copied()).unwrap_or(0),
            || self.next_rand(),
        );

        self.battle_ctx.active_actor = slot;
        self.clear_action_stream(slot);
        self.battle_ctx.action_state = ActionState::Begin.as_byte();
        match pick {
            AiCompanionPick::Magic { spell } => {
                self.battle_ctx.queued_action = 2;
                if let Some(a) = self.actors.get_mut(slot as usize) {
                    a.battle.action_category = 2;
                    a.battle.active_target = 0;
                    if let Some(p) = a.battle.params.first_mut() {
                        *p = spell;
                    }
                    a.battle.sub_route = AI_COMPANION_MAGIC_SUB_ROUTE;
                }
            }
            AiCompanionPick::Attack { target, commands } => {
                // The pick is a retail pool slot; `+0x1DD` holds an engine slot.
                let target = seats.engine(target).unwrap_or(target);
                self.battle_ctx.queued_action = 3;
                if let Some(a) = self.actors.get_mut(slot as usize) {
                    a.battle.action_category = 3;
                    a.battle.active_target = target;
                    for (i, cmd) in commands.iter().enumerate() {
                        if let (Some(c), Some(p)) = (cmd, a.battle.params.get_mut(i)) {
                            *p = *c;
                        }
                    }
                }
                self.maybe_confuse_retarget(slot);
            }
            AiCompanionPick::StandBy => {
                self.battle_ctx.queued_action = 0;
                if let Some(a) = self.actors.get_mut(slot as usize) {
                    a.battle.action_category = 0;
                }
            }
        }
        true
    }

    /// Arm a party member's turn with no command: category `0`, which the
    /// action seed sends straight to the Done band (`0x801E2E0C`) - the
    /// turn of a member the command ring passed over for its status word.
    pub(in crate::world) fn arm_party_no_command(&mut self, slot: u8) {
        use legaia_engine_battle_vm::battle_action::ActionState;
        self.battle_ctx.active_actor = slot;
        self.clear_action_stream(slot);
        self.battle_ctx.queued_action = 0;
        self.battle_ctx.action_state = ActionState::Begin.as_byte();
        if let Some(a) = self.actors.get_mut(slot as usize) {
            a.battle.action_category = 0;
        }
    }

    /// Arm a Rage seat's turn: the queue the round's delegated fill built
    /// (`FUN_801F0450`'s `record[+0xF8] & 0x2000` arm, run at state `0x00`
    /// by [`Self::run_round_state_zero`]) plays as it stands.
    ///
    /// Retail's seed `0x0C` calls the builder `FUN_801EED1C` for every party
    /// seat (`0x801E2C7C`). For a delegated seat that call changes nothing in
    /// the stream: its status-limb strips touch only the direction commands
    /// `0x0C..=0x0F`, and its arts tokenizer matches arrow strings, of which
    /// a stream of action constants (`learned id + 0x1B`) holds none. What it
    /// does do is clear its own scratch at its head: the starter side array
    /// `0x801F6990` (`0x801EED5C..0x801EED74`) and the special-trigger flag
    /// `0x801F696C` (`0x801EED88`), which with no tokenizer match stays
    /// clear for the swing.
    ///
    /// The turn picker's dead-target redirect (`FUN_801DB124` from
    /// `0x801DAF14`, category `3`) applies to the target the fill rolled,
    /// exactly as it does to a committed Attack.
    ///
    /// An empty stream (the fill's first stop roll ended it, or the member
    /// has no learned arts) is a walk-up with no swing, which is what a
    /// write-watched retail round shows for such a seat.
    ///
    /// PORT: FUN_801EED1C (head scratch clears `0x801EED5C..0x801EED88` and the
    /// stream pass-through, for a seat `FUN_801F0450`'s delegated arm filled)
    pub(in crate::world) fn arm_party_delegated(&mut self, slot: u8) {
        use legaia_engine_battle_vm::battle_action::{ActionCategory, ActionState};
        let attack = ActionCategory::Attack.as_byte();
        let rolled = self
            .actors
            .get(slot as usize)
            .map_or(slot, |a| a.battle.active_target);
        let target = self.redirect_dead_battle_target(rolled, attack, 0);
        self.battle_ctx.active_actor = slot;
        self.battle_ctx.super_trigger = false;
        self.battle_ctx.queued_action = attack;
        self.battle_ctx.action_state = ActionState::Begin.as_byte();
        if let Some(a) = self.actors.get_mut(slot as usize) {
            a.battle.active_target = target;
            a.battle.action_category = attack;
            a.battle.strike_index = 0;
            a.battle.clear_art_profile();
            a.battle.starter_marks = None;
        }
    }

    pub(in crate::world) fn arm_party_physical(&mut self, slot: u8) {
        use legaia_engine_battle_vm::battle_action::ActionState;
        if self.arm_ai_companion(slot) {
            return;
        }
        let target = self.first_living_opponent_of(slot).unwrap_or(slot);
        self.battle_ctx.active_actor = slot;
        self.clear_action_stream(slot);
        self.battle_ctx.queued_action = 3;
        self.battle_ctx.action_state = ActionState::Begin.as_byte();
        if let Some(a) = self.actors.get_mut(slot as usize) {
            a.battle.active_target = target;
            a.battle.action_category = 3;
        }
        // Same swing stream the player-driven Attack confirm seeds - this is
        // the path retail's no-input queue arm was written for in the first
        // place (`FUN_801EED1C` selects it on the slot's AI control byte
        // `(&DAT_8007BD10)[slot] == 4`). Without it the attack band reads its
        // terminator on byte 0 and the turn passes without a swing.
        self.seed_basic_attack_queue(slot, target);
        self.maybe_confuse_retarget(slot);
    }

    /// Zero an actor's action-parameter stream (`+0x1DF..+0x1EE`) and rewind
    /// its strike cursor, the state a freshly-armed action starts from.
    ///
    /// Retail re-seeds the stream per action (`FUN_801EED1C` for a party
    /// action, the AI picker for a monster one) and clears it wholesale at the
    /// round boundary (`FUN_801D88CC` loop A, ported as
    /// [`crate::battle_round::BattleRound::boundary`]), so no action ever
    /// reads a byte another action left behind. The engine had no per-action
    /// clear, and the gap was a **soft-lock**: the monster-AI picker writes
    /// the chosen spell id into `params[0]` before the cast is folded, and a
    /// cast that cannot fold (no catalog entry for the id - the default on a
    /// host with no spell catalog) falls back to a physical strike that then
    /// walked the spell id as if it were a swing-anim byte. The attack chain
    /// staged it, the staged id happened to equal the actor's current anim id,
    /// the anim commit's `q == current_anim` early-out skipped the
    /// `ADVANCE_DONE` clear, and the chain's pacing gate held at `AttackChain`
    /// (`0x1E`) for the rest of the session.
    ///
    /// REF: FUN_801D88CC (the round-boundary clear this is the per-action
    /// sibling of)
    /// REF: FUN_801EED1C (the party-side per-action seeder whose absence is
    /// what leaves a stale stream behind)
    pub(in crate::world) fn clear_action_stream(&mut self, slot: u8) {
        let len = legaia_engine_battle_vm::battle_formulas::ACTION_STREAM_RANGE.len();
        if let Some(a) = self.actors.get_mut(slot as usize) {
            for b in a.battle.params.iter_mut().take(len) {
                *b = 0;
            }
            a.battle.strike_index = 0;
            // The staged Tactical-Arts profile belongs to the stream that is
            // being cleared - keeping it would re-key the next action's
            // strikes to the previous turn's art.
            a.battle.clear_art_profile();
            // Retail clears the side array `0x801F6990` at the queue
            // builder's own head (the 16-word `sw zero` loop at
            // `0x801EED5C..0x801EED74`), i.e. exactly when the stream it
            // describes is replaced. This is that seam: every armer runs it
            // and the arts armer re-installs the marks straight after.
            a.battle.starter_marks = None;
        }
    }

    /// Arm a generic physical strike for monster `slot` against the first
    /// living party member (fallback when a picked cast can't fold).
    fn arm_monster_physical(&mut self, slot: u8) {
        use legaia_engine_battle_vm::battle_action::ActionState;
        self.arm_monster_strike_budget(slot);
        self.clear_action_stream(slot);
        let target = self.first_living_opponent_of(slot).unwrap_or(slot);
        self.battle_ctx.queued_action = 3;
        self.battle_ctx.action_state = ActionState::Begin.as_byte();
        let picks = std::mem::take(&mut self.battle.monster_strike_entries);
        if let Some(a) = self.actors.get_mut(slot as usize) {
            a.battle.active_target = target;
            a.battle.action_category = 3;
            // The picked attack entries into the stream (retail: the AI
            // picker's physical branch writes its picks to `+0x1DF..`), the
            // `0x00` terminator kept inside the window.
            let n = picks.len().min(a.battle.params.len().saturating_sub(1));
            a.battle.params[..n].copy_from_slice(&picks[..n]);
            a.battle.params[n] = 0;
        }
        self.maybe_confuse_retarget(slot);
    }

    /// Compute + store the AGL-driven multi-action budget for the physical swing
    /// monster `slot` is about to make - the enemy analogue of the party Arts AP
    /// gauge. Port of the AGL-gauge spending loop in the picker
    /// `FUN_801E9FD4`: the monster gets one swing per action its per-round AGL
    /// gauge ([`legaia_engine_battle::monster_catalog::MonsterDef::agl`]) can afford from its
    /// physical swing costs (`action_costs`), capped at 15, via
    /// [`vm::battle_action::enemy_action_budget`]. Draws battle RNG (one roll per
    /// candidate pick) exactly as retail's picker does.
    ///
    /// Falls back to a single swing - drawing **no** RNG - when the monster has
    /// no AGL gauge or no costed swing actions (the disc-free / synthetic
    /// catalog), so unbudgeted battles keep their RNG stream and behaviour
    /// bit-identical. The result is consumed by [`Self::apply_basic_attack`].
    ///
    /// PORT: FUN_801E9FD4
    pub(in crate::world) fn arm_monster_strike_budget(&mut self, slot: u8) {
        // An expansion boss script's swing stream stands in for the budget
        // roll (never without a pack).
        if let Some(entries) = self.expansion.battle.forced_strike.take() {
            self.battle.monster_strike_budget = (entries.len() as u8).max(1);
            self.battle.monster_strike_entries = entries;
            return;
        }
        let (catalog_agl, costs, entries) = self
            .actors
            .get(slot as usize)
            .and_then(|a| a.battle_monster_id)
            .and_then(|id| self.tables.monster_catalog.get(id))
            .map(|d| (d.agl, d.action_costs.clone(), d.action_entries.clone()))
            .unwrap_or((0, Vec::new(), Vec::new()));
        // `WorldToggles::enemy_attack_permille` (the `--enemy-attack-count`
        // twin): each affordable price divided by the multiplier against the
        // record's own AGL, as the patch rewrites the `+0x74` bytes. Tetsu
        // stays pinned.
        let pinned = self
            .actors
            .get(slot as usize)
            .and_then(|a| a.battle_monster_id)
            == Some(crate::world::SCALE_PINNED_MONSTER_ID);
        let permille = self.run_enemy_attack_permille();
        let record_agl = self
            .actors
            .get(slot as usize)
            .and_then(|a| a.battle_monster_id)
            .and_then(|id| self.tables.monster_catalog.get(id))
            .map(|d| {
                if d.raw_stats[0] != 0 {
                    d.raw_stats[0]
                } else {
                    d.agl
                }
            })
            .unwrap_or(catalog_agl);
        let costs: Vec<u8> = if pinned || permille == crate::world::SCALE_RETAIL {
            costs
        } else {
            costs
                .iter()
                .map(|&c| crate::world::scale_attack_cost(c, record_agl, permille))
                .collect()
        };
        self.battle.monster_strike_entries.clear();
        let cut = std::mem::take(&mut self.battle.monster_ai_state.cut_strike_stream);
        // The gauge retail spends is the actor's **live** `+0x154`, which the
        // round boundary (`BattleRound::boundary`, the port of `FUN_801D88CC`)
        // restores from `+0x156` once per round. A slot whose base `+0x156` was
        // never seeded is not on that maintenance path at all - a synthetic
        // battle assembled without the formation seeder - so it keeps reading
        // the catalog stat directly and behaves exactly as it did before the
        // gauge existed.
        let base_seeded = self
            .actors
            .get(slot as usize)
            .is_some_and(|a| a.battle.agl_base != 0);
        let agl = if base_seeded {
            self.actors[slot as usize].battle.agl
        } else {
            catalog_agl
        };
        self.battle.monster_strike_budget = if (base_seeded || agl > 0) && !costs.is_empty() {
            let stream = legaia_engine_battle_vm::battle_action::enemy_action_budget(
                agl,
                &costs,
                &mut || self.next_rand(),
            );
            // Retail's budget loop spends the gauge it walked. Only do so on
            // the SPD-seeded path: the round-robin fallback has no round
            // boundary to restore it, so an unrestorable gauge would drain to
            // a single swing and stay there.
            if base_seeded && self.any_battle_speed() {
                let spent: u16 = stream
                    .iter()
                    .map(|&pick| u16::from(costs.get(pick as usize).copied().unwrap_or(0)))
                    .sum();
                if let Some(a) = self.actors.get_mut(slot as usize) {
                    a.battle.agl = a.battle.agl.saturating_sub(spent);
                }
            }
            // The picks themselves, as archive entry indices: retail's
            // picker writes them into the monster's action stream, and the
            // attack band stages each one as its own clip (the hit events
            // of that entry are the swing's damage). Without the aligned
            // entry list (the synthetic catalog) the stream stays empty and
            // the budget count drives immediate swings instead.
            self.battle.monster_strike_entries = stream
                .iter()
                .filter_map(|&pick| entries.get(pick as usize).copied())
                .collect();
            // The `0xB3` arm's cut: the stream keeps its first entry only
            // (retail zeroes `+0x1E0..+0x1ED` after the picks are written).
            if cut {
                self.battle.monster_strike_entries.truncate(1);
                1
            } else {
                (stream.len() as u8).max(1)
            }
        } else {
            1
        };
    }
}

#[cfg(test)]
mod tests {
    use crate::world::World;
    use legaia_actor_formats::summon_readef::SLOT_BYTES;

    /// A party seat's turn streams its own readef group's first slot
    /// (`3 * (char - 1)`): Noa's slot 3 lands on CLUT `(0, 488)` and page
    /// `(512, 0)`, and a downed seat streams nothing.
    #[test]
    fn a_party_turn_streams_its_own_readef_group() {
        let mut readef = vec![0u8; SLOT_BYTES * 6];
        // Slot 3: a mode-1 texture slot (two CLUT rows) holding a marker.
        readef[3 * SLOT_BYTES..3 * SLOT_BYTES + 4].copy_from_slice(&1u32.to_le_bytes());
        readef[3 * SLOT_BYTES + 4..3 * SLOT_BYTES + 6].copy_from_slice(&0x7C00u16.to_le_bytes());
        let mut world = World::default();
        world.enter_battle(3, 1);
        world.set_active_party(vec![0, 1, 2]);
        world.tables.readef_dat = Some(readef.into());
        world.actors[1].battle.hp = 100;
        world.battle.vram_loads = Default::default();
        world.stream_party_turn_sideband(1);
        let mut vram = psx_tim::Vram::new();
        world.battle.vram_loads.replay(&mut vram);
        assert_eq!(vram.as_u16()[488 * 1024], 0x7C00, "Noa's ramp on row 488");
        world.battle.vram_loads = Default::default();
        world.actors[1].battle.hp = 0;
        world.stream_party_turn_sideband(1);
        assert!(
            world.battle.vram_loads.is_empty(),
            "a downed seat streams nothing"
        );
    }
}
