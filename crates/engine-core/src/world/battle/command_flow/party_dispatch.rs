//! Dispatch of a committed party action into the battle loop, with its art
//! shout cues.

use super::*;

impl World {
    /// Dispatch the command `actor` committed this round - the engine's
    /// counterpart of the action SM's `0x0C` seed for a party slot, run when
    /// the initiative pick lands on the member. Everything the old commit
    /// sites armed on the spot is armed here instead: the swing stream
    /// (`FUN_801EED1C`), the art profile, the cast, the item effect + its
    /// cast band, the Spirit charge, the escape roll + run band.
    ///
    /// REF: FUN_801E295C (state `0x0C`, the party-slot `jal 0x801EED1C`)
    /// REF: FUN_801EED1C
    /// The string the queue builder forces on the lead in the third round of
    /// Tetsu's spar under the Automatic option (`0x801EED9C..0x801EEE04`):
    /// `0E 0F 0E 0F`, whatever was entered or spent.
    ///
    /// PORT: FUN_801EED1C (`0x801EED94..0x801EEE08`, the spar's forced string)
    pub fn spar_lesson_arrows(&self, actor: u8) -> Option<[legaia_art::Command; 4]> {
        use legaia_engine_system::option_values::SelectAttackOpt;
        const LESSON: [u8; 4] = [0x0E, 0x0F, 0x0E, 0x0F];
        (actor == 0
            && self.battle_first_monster_byte() == 0x4F
            && self.battle_mode() == 3
            && self.toggles.select_attack == SelectAttackOpt::Automatic)
            .then(|| LESSON.map(|b| swing_byte_command(b).expect("a swing byte")))
    }

    pub fn dispatch_pending_party_action(
        &mut self,
        actor: u8,
        action: legaia_engine_battle_loop::round_flow::PendingPartyAction,
    ) {
        use legaia_engine_battle_loop::round_flow::PendingPartyAction as Pending;
        use legaia_engine_battle_vm::battle_action::ActionState;
        self.battle_ctx.active_actor = actor;
        match action {
            Pending::Attack { target } => {
                // A freshly-armed action starts from an empty strike script -
                // see [`World::clear_action_stream`] for the soft-lock a
                // carried-over byte produces.
                self.clear_action_stream(actor);
                if let Some(a) = self.actors.get_mut(actor as usize) {
                    a.battle.active_target = target;
                    a.battle.action_category = 3; // Attack
                }
                // ... and then seeds it, which is what makes the attack band's
                // strike loop a loop instead of an immediate exit.
                //
                // Retail seeds it twice over: the command SM preseeds the
                // window from the character's own saved **auto command
                // string** at the Attack confirm (`FUN_801DA34C` from
                // `0x801D15C8`), and the queue builder's no-directional-input
                // arm rolls a fresh two-swing stream only when that string is
                // empty. The port keeps the same order - a character that has
                // confirmed an arts combo replays it, one that has not takes
                // the roll.
                //
                // An **Auto** pick replaces both: the round-start pool arm of
                // `FUN_801F0450` rebuilt this seat's queue from the direction
                // commands and the learned arts (`super::super::auto_combo`), and
                // that is what the round plays.
                //
                // Either way the seed's builder runs over the stream (`jal
                // 0x801EED1C` at `0x801E2C7C`, every seat under 3), so the
                // arrows the tail spliced in become arts here. The spar's third
                // lesson overwrites the lead's stream ahead of all of it.
                let auto = self.battle.take_auto_attack_queue(actor);
                let forced = self.spar_lesson_arrows(actor);
                {
                    // The preseeded string is raw arrows, which retail's
                    // builder tokenizes at this dispatch like any entered
                    // string - arts, learn-on-use and the Spirit cost
                    // included.
                    let commands: Vec<legaia_art::Command> = match (forced, &auto) {
                        (Some(forced), _) => forced.to_vec(),
                        (None, Some(queue)) => queue
                            .iter()
                            .copied()
                            .filter_map(swing_byte_command)
                            .collect(),
                        (None, None) => self
                            .preseed_arts_entry_string(actor)
                            .iter()
                            .filter_map(|&b| legaia_art::Command::from_byte(b))
                            .collect(),
                    };
                    if commands.is_empty() {
                        // An Auto spend that bought nothing plays nothing.
                        if auto.is_none() {
                            self.seed_basic_attack_queue(actor, target);
                        }
                    } else {
                        // On an Auto seat the learn check draws once per art,
                        // on the seed's pass and ahead of its camera roll
                        // (`World::build_auto_seed_queue`).
                        let draws = auto.is_some()
                            && self.battle.auto_combo.flags.get(usize::from(actor)) == Some(&true);
                        let (queue, marks) = if draws {
                            let mut raw =
                                [0u8; legaia_engine_battle_vm::battle_action::ACTION_QUEUE_CAP];
                            for (dst, c) in raw.iter_mut().zip(&commands) {
                                *dst = c.as_action().as_byte();
                            }
                            let (built, ..) = self.walk_arts_string(actor, &commands, false);
                            self.battle.queue_build = Some(built.walk);
                            self.battle.auto_combo.seed_string = Some((actor, commands));
                            (
                                raw,
                                [0; legaia_engine_battle_vm::battle_action::ACTION_QUEUE_CAP],
                            )
                        } else {
                            let (queue, actions, marks) =
                                self.build_arts_action_queue(actor, &commands);
                            self.charge_art_spirit(actor, &actions);
                            (queue, marks)
                        };
                        let party_count = self.party.party_count.clamp(1, 3);
                        let (row, slot) = if target >= party_count {
                            (
                                legaia_engine_battle::target_picker::CursorRow::Enemy,
                                target - party_count,
                            )
                        } else {
                            (legaia_engine_battle::target_picker::CursorRow::Ally, target)
                        };
                        self.arm_battle_art_action(actor, &queue, marks, row, slot);
                    }
                }
                self.battle_ctx.queued_action = 3;
                self.battle_ctx.action_state = ActionState::Begin.as_byte();
            }
            Pending::Art {
                sequence,
                target_row,
                target_slot,
            } => self.execute_battle_art(actor, &sequence, target_row, target_slot),
            Pending::Spell {
                spell_id,
                target_row,
                target_slot,
            } => {
                // The dispatch commits the category-2 action; the action SM's
                // Magic band carries it from here - facing, the MP debit and
                // the `0x14`-frame wait at `0x28`/`0x29`, the summon band for
                // a Seru id - and the outcome folds at retail's seam
                // (`World::settle_cast_band` / the stager's strike). An
                // escape spell's success ends the encounter from the live
                // loop the frame it folds, through the escape teardown.
                // Retail resolves any id off the spell table, a capture-class
                // special from a party seat included (a probe-injected `0x56`
                // runs PROT 0946 from seat 0), so the party seam takes the
                // same disc fallback the monster seam does.
                // A pack spell's menu id casts its base
                // (`World::expansion_begin_pack_cast`); any other cast ends the
                // pack cast a previous turn left in flight.
                self.expansion_end_pack_cast();
                let def = self
                    .expansion_begin_pack_cast(actor, spell_id)
                    .or_else(|| self.monster_cast_def(spell_id));
                // The builder's gate on the commit: a Curse or an MP loss that
                // landed since the menu drops it to a turn with no action
                // (`legaia_engine_battle::spells::committed_spell_casts`).
                let holds = def.as_ref().is_some_and(|def| {
                    let bits = self
                        .party
                        .character_ability_bits
                        .get(usize::from(actor))
                        .copied()
                        .unwrap_or(0);
                    let cost = legaia_engine_battle::spells::caster_mp_cost(def, bits);
                    let mp = self
                        .actors
                        .get(usize::from(actor))
                        .map_or(0, |a| a.battle.mp);
                    !legaia_engine_battle::spells::committed_spell_casts(
                        self.raw_status_word(actor),
                        mp,
                        cost,
                    )
                });
                if holds {
                    self.expansion_end_pack_cast();
                    self.arm_party_no_command(actor);
                    return;
                }
                match def {
                    Some(def) => {
                        let targets = self.spell_targets_for(&def, target_row, target_slot);
                        self.arm_player_cast(actor, &def, targets);
                    }
                    None => {
                        // Not a catalog spell (the submenu only lists catalog
                        // ids, so this is defensive): the turn is spent.
                        self.battle_ctx.action_state = ActionState::EndOfAction.as_byte();
                        self.cycle_battle_turn();
                    }
                }
            }
            Pending::Item {
                item_id,
                used_slots,
            } => {
                // The port's offensive catalog effects have no retail arm and
                // nothing for the band's seam to run; they fold here.
                if self.item_folds_at_dispatch(item_id) {
                    for &target_slot in &used_slots {
                        let outcome = self.apply_battle_item(item_id, target_slot);
                        self.push_item_use_fx(target_slot, outcome);
                    }
                    if self.battle.escaped {
                        // Escape item succeeded: leave the encounter (no loot,
                        // no game-over) through the escape teardown's fade +
                        // exit hold instead of cycling the turn.
                        self.battle.end = Some(BattleEndCause::Escaped);
                        self.begin_battle_end_sequence();
                        return;
                    }
                }
                // The copy went at the commit. Using an item is the actor's
                // whole turn - and in retail the turn *is* the action SM's Item
                // band: the committed category-1 action seeds through
                // `FUN_801E295C`'s item arm (`item_seed_band`) into the
                // `0x3C..0x40` cast states, which fire the cast-audio cue
                // (`FUN_801F3990` via `spirit_wait`), stamp the item's
                // effect-descriptor `(class, tier)` pair, run the applier when
                // state `0x3F`'s timer runs out (`0x801E4134`,
                // `World::fold_battle_item_action`) and expand the item's cue
                // group (`FUN_800402F4`'s eleven `FUN_801E22C8` sites via
                // `place_cue_group`). The two SummonFlute ids (`0x98`/`0x99`)
                // reroute inside `action_seed` to the summon band, which the
                // live loop's settle glue (`live_battle_tick`) walks to
                // completion.
                // An all-target item commits on its side's group code - the
                // byte its sweep surface wrote (`9` off `0x5D`, `8` off
                // `0x66`; `World::seat_sweep_target`) - whatever the number
                // of living seats on that side.
                let retail_id = self.pack_alias_as_item(item_id).unwrap_or(item_id);
                let catalog = &self.tables.item_catalog;
                let all = catalog.is_all_party(retail_id);
                let target = if all && catalog.is_enemy_side(retail_id) {
                    legaia_engine_battle_vm::battle_cue_group::TARGET_ALL_ENEMIES
                } else if all || used_slots.len() > 1 {
                    legaia_engine_battle_vm::battle_cue_group::TARGET_PARTY_WIDE
                } else {
                    used_slots.first().copied().unwrap_or(actor)
                };
                self.clear_action_stream(actor);
                if let Some(a) = self.actors.get_mut(actor as usize) {
                    a.battle.active_target = target;
                    a.battle.action_category =
                        legaia_engine_battle_vm::battle_action::ActionCategory::Item.as_byte();
                    a.battle.params[0] = item_id;
                }
                self.battle_ctx.queued_action =
                    legaia_engine_battle_vm::battle_action::ActionCategory::Item.as_byte();
                self.battle_ctx.action_state = ActionState::Begin.as_byte();
            }
            Pending::Spirit => {
                // The port's command-budget bonus (+5 units, once per turn;
                // no retail counterpart). Retail's charge, `+32` on the
                // Spirit gauge, is the Done band's. The guard stance has
                // been up since the commit.
                if let Some(gauge) = self.battle.ap_gauges.get_mut(actor as usize) {
                    gauge.charge_spirit();
                }
                if let Some(guard) = self.battle.guarding.get_mut(actor as usize) {
                    *guard = true;
                }
                // Then the action SM plays the turn: the seed sends category
                // `4` to the spirit band unconditionally (`li v0,0x46` at
                // `0x801E2F5C`), which stages the committed spirit clip and
                // holds on it (`0x46..=0x48`) before the Done band. Ending the
                // action here instead skipped the whole band - the charge
                // pose, its hold and the round's pacing.
                if let Some(a) = self.actors.get_mut(actor as usize) {
                    a.battle.action_category = 4;
                    if a.battle.queued_anim_b == 0 {
                        a.battle.queued_anim_b = SPIRIT_COMMIT_CLIP;
                    }
                }
                self.battle_ctx.queued_action = 4;
                self.battle_ctx.action_state = ActionState::Begin.as_byte();
            }
            Pending::Run => {
                // Arm the action SM's run band (category 5 ->
                // RunBegin/RunWait/RunEscape, retail 0x64..0x66). The roll is
                // the band's: `0x64` calls `FUN_801E791C` first thing
                // (`0x801E57C8`, `BattleActionHost::roll_escape`), three
                // passes after this dispatch, and the SM carries its outcome
                // on `absorbed_seru` (success floors downed party HP at 1 and
                // tears the battle down `Escaped`; failure consumes the turn
                // via the Done band). The formula (the writer of
                // `_DAT_8007726C`): party SPD*1.5 + missing-HP/16 vs enemy SPD
                // + missing-HP/32, two rand draws, Chicken Heart/King accessory
                // bits folded from the living party members' second ability
                // word.
                if let Some(a) = self.actors.get_mut(actor as usize) {
                    a.battle.action_category = 5; // Run band
                }
                self.battle_ctx.queued_action = 5;
                self.battle_ctx.absorbed_seru = 0;
                self.battle_ctx.action_state = ActionState::Begin.as_byte();
            }
            Pending::StandBy => {
                // Category 0 dispatches straight to the Done band.
                self.battle_ctx.action_state = ActionState::EndOfAction.as_byte();
                self.cycle_battle_turn();
            }
        }
    }
}
