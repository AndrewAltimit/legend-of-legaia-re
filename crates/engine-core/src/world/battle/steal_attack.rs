//! The world side of a monster's death spoils ([`legaia_engine_battle::battle_steal`]): the
//! steal attack a party member's killing blow can land, the thief's loot a
//! slain thief hands back, and the caption either raises.

use super::*;

impl World {
    /// Run monster seat `slot`'s death commit - the `FUN_8004AD80` arm at
    /// `0x8004B29C`, reached from [`Self::tick_battle_animations`] when the
    /// knockdown clip ends on a monster with no HP left. Idempotent per seat
    /// per battle ([`legaia_engine_battle::battle_steal::StealBand::resolved`]).
    ///
    /// The killer is whoever holds the action (`battle_ctx.active_actor`,
    /// retail `ctx[+0x13]`), which is the same seat that is still playing its
    /// swing out when its victim's fall ends.
    ///
    /// The special-battle word `_DAT_8007BAC0` (`0x8004B48C`, any bit) is
    /// [`Self::special_battle_word`], so an arena leg, a fight against `0xAF`
    /// and the Rim Elm ambush all refuse the steal. One retail input is
    /// narrower here than on the disc: the debug-mode bypass (`_DAT_8007B98C`
    /// with `_DAT_8007BA58`, `0x8004B58C..0x8004B5B0`) is never taken.
    ///
    /// REF: FUN_8004AD80 (the arm; kernel + `// PORT:` tag in
    /// `legaia_engine_battle::battle_steal::resolve_death_spoils`)
    pub(in crate::world) fn resolve_monster_death_spoils(&mut self, slot: usize) {
        use legaia_engine_battle::battle_steal::{self as bs, StealAttackInputs};
        let party_count = usize::from(self.party.party_count);
        let Some(m) = slot.checked_sub(party_count) else {
            return;
        };
        if m >= bs::BAND_SEATS || self.battle.steal.resolved[m] {
            return;
        }
        self.battle.steal.resolved[m] = true;
        let acting = usize::from(self.battle_ctx.active_actor);
        let word = |bits: [u8; legaia_save::ABILITY_BITS_LEN], w: usize| {
            u32::from_le_bytes([
                bits[w * 4],
                bits[w * 4 + 1],
                bits[w * 4 + 2],
                bits[w * 4 + 3],
            ])
        };
        let record_bits = |me: &World, member: usize| {
            me.party
                .roster
                .members
                .get(me.party_roster_slot(member))
                .map(|r| r.ability_bits())
        };
        let acting_party = acting < party_count;
        let killer_steals = acting_party
            && record_bits(self, acting).is_some_and(|b| word(b, 0) & bs::STEAL_ATTACK_BIT != 0);
        let items_up = (0..party_count).any(|i| {
            self.actors.get(i).is_some_and(|a| a.battle.hp != 0)
                && record_bits(self, i).is_some_and(|b| word(b, 1) & bs::ITEMS_UP_BIT != 0)
        });
        // Retail keys the row on the formation cell `0x8007BD09 + seat`
        // (`0x8004B530`), which the death arm's Jette count can have cleared
        // for the second seat ahead of this read: that seat then steals off
        // row `0`.
        let cleared = m == 1 && self.battle.formation_second_cleared;
        let monster_id = self.actors[slot]
            .battle_monster_id
            .map(|id| if cleared { 0 } else { id });
        let entry = monster_id.and_then(|id| {
            self.expansion_steal_override(id)
                .or_else(|| self.run_rules_steal_override(id))
                .or_else(|| self.tables.steal_table.as_ref()?.entry(id))
        });
        let inputs = StealAttackInputs {
            acting_party,
            special_battle: self.special_battle_word() != 0,
            killer_attack: self
                .actors
                .get(acting)
                .is_some_and(|a| a.battle.action_category == bs::ATTACK_CATEGORY),
            killer_steals,
            items_up,
            entry,
            caption_up: self.battle_ctx.message_id == bs::STEAL_CAPTION_ELEMENT,
        };
        // `FUN_80042F4C` is only ever asked about the row's own item.
        let held = entry.map_or(0, |e| self.held_count_by_id(e.item_id));
        let mut band = self.battle.steal;
        let forced = std::mem::take(&mut self.battle.forced_steal);
        let spoils = bs::resolve_death_spoils(
            &mut band,
            m,
            &inputs,
            || {
                let r = self.next_rand();
                // The retail-compare seed's landed roll (`forced_steal`).
                if forced { 0 } else { r }
            },
            |_| held,
        );
        // The zeroed cell (`0x8004B3B4`) is the picker's too.
        if self.battle.steal.stolen[m] != band.stolen[m] {
            self.battle.monster_ai_state.dat[m] = i32::from(band.stolen[m]);
        }
        self.battle.steal = band;
        self.raise_death_spoils(spoils);
    }

    /// Grant a death-spoils item and put its caption up: the bag add
    /// (`FUN_800421D4(item, 1)`), `ctx[+0x18] = 0x5B`, and the text composed
    /// from the templates on the user's executable.
    fn raise_death_spoils(
        &mut self,
        spoils: Option<legaia_engine_battle::battle_steal::DeathSpoils>,
    ) {
        use legaia_engine_battle::battle_steal as bs;
        let Some(spoils) = spoils else {
            return;
        };
        let _ = self.grant_item_id(spoils.item(), 1);
        self.store_message_bar_element();
        let text = bs::compose_caption(&self.battle.ui_strings, spoils).map(|bytes| {
            bs::caption_text(&bytes, |id| {
                if self.pack_item_alias(id).is_some() {
                    return self.tables.item_catalog.get(id).map(|e| e.name.to_string());
                }
                self.menu
                    .text
                    .as_ref()
                    .and_then(|t| t.item_name(id))
                    .map(str::to_string)
                    .or_else(|| self.tables.item_catalog.get(id).map(|e| e.name.to_string()))
            })
        });
        log::debug!("battle death spoils: {spoils:?} caption {text:?}");
        if let Some(text) = text {
            self.battle.steal_caption = Some(bs::StealCaption {
                text,
                owner: self.battle_ctx.active_actor,
                subject: None,
            });
            // Both raises are mode-`0` calls (`jal 0x801D8DE8` / `move
            // a1,zero` at `0x8004B37C` and `0x8004B628`): the bar glides up
            // from seat A.
            self.battle.message_bar_glide = Some(
                legaia_engine_battle_vm::battle_commit_log::LogLaunch::new(false),
            );
        }
    }

    /// Record what PROT 0941's Steal took into the stolen band, so the
    /// thief's death hands it back. A party-seat caster has no cell in
    /// retail's band (`[seat - 3]` indexes below it) and records nothing.
    ///
    /// The item's cell is also the one the monster picker's thieves test
    /// before they roll Steal ([`MonsterAiState::dat`]), so a thief with loot
    /// in hand fights on without another try.
    ///
    /// [`MonsterAiState::dat`]: legaia_engine_battle::monster_ai::MonsterAiState::dat
    ///
    /// REF: FUN_801F730C (PROT 0941: the `sw` into `0x801C8FE0 + (seat-3)*4`
    /// at `0x801F7960` / `0x801F7A84` and the `[seat + 5]` bump at
    /// `0x801F7AF0`)
    pub(in crate::world) fn stash_cast_steal(
        &mut self,
        caster_slot: u8,
        outcome: legaia_engine_cast::cast_arm_ticks::StealOutcome,
    ) {
        use legaia_engine_cast::cast_arm_ticks::StealOutcome;
        let Some(m) = usize::from(caster_slot).checked_sub(usize::from(self.party.party_count))
        else {
            return;
        };
        if m >= legaia_engine_battle::battle_steal::BAND_SEATS {
            return;
        }
        match outcome {
            StealOutcome::FromBag { item } => {
                self.battle.steal.stolen[m] = item;
                self.battle.monster_ai_state.dat[m] = i32::from(item);
            }
            StealOutcome::FromMonster {
                item, hit: true, ..
            } => {
                self.battle.steal.stolen[m] = item;
                self.battle.monster_ai_state.dat[m] = i32::from(item);
                self.battle.steal.took[m] = self.battle.steal.took[m].wrapping_add(1);
            }
            _ => {}
        }
    }

    /// The message bar PROT 0955's Void Accessories raises: the voided item's
    /// name in the template at `0x801F9AFC`, or the line at `0x801F9B14`.
    pub(in crate::world) fn raise_cast_void_caption(&mut self, voided: Option<u8>) {
        let text = match voided {
            Some(item) => format!("`{}' has been removed.", self.cast_item_name(item)),
            None => "Nothing happened.".to_string(),
        };
        self.raise_cast_message_bar(text);
    }

    fn cast_item_name(&self, item: u8) -> String {
        self.menu
            .text
            .as_ref()
            .and_then(|t| t.item_name(item))
            .map(str::to_string)
            .or_else(|| {
                self.tables
                    .item_catalog
                    .get(item)
                    .map(|e| e.name.to_string())
            })
            .unwrap_or_default()
    }

    fn raise_cast_message_bar(&mut self, text: String) {
        self.store_message_bar_element();
        self.battle.steal_caption = Some(legaia_engine_battle::battle_steal::StealCaption {
            text,
            owner: self.battle_ctx.active_actor,
            subject: None,
        });
        self.battle.message_bar_glide = Some(
            legaia_engine_battle_vm::battle_commit_log::LogLaunch::new(false),
        );
    }

    /// The message bar PROT 0941's Steal raises with its outcome
    /// (`FUN_801D8DE8(0x5B, 0)` at `0x801F7AF8`): a bag item's line composed
    /// from the module's strings at `0x801F839C` / `0x801F83B4` around the
    /// item's name, `0x801F83A0` when the bag held nothing, `0x801F83C4` on a
    /// missed roll, and on a monster robbing a monster the name between
    /// `0x801F839C` and `0x801F83E0` (`steal_caption`).
    pub(in crate::world) fn raise_cast_steal_caption(
        &mut self,
        outcome: legaia_engine_cast::cast_arm_ticks::StealOutcome,
    ) {
        use legaia_engine_cast::cast_arm_ticks::StealOutcome;
        use legaia_ui_formats::battle_ui_strings::{BattleUiLabel as L, named_line};
        // The disc's own lines; the port's wording without the module.
        let own = |l: L| self.battle.ui_strings.get(l);
        let text = match outcome {
            StealOutcome::BagEmpty => own(L::CastStealNothing).map(str::to_string),
            StealOutcome::FromMonster { hit: false, .. } => {
                own(L::CastStealFailed).map(str::to_string)
            }
            StealOutcome::FromBag { item } => own(L::CastStealTail)
                .map(|tail| named_line("`", &self.cast_item_name(item), tail, "")),
            StealOutcome::FromMonster { item, .. } => own(L::CastStealMonster)
                .map(|tail| named_line("`", &self.cast_item_name(item), tail, "")),
        }
        .unwrap_or_else(|| {
            legaia_engine_cast::cast_arm_ticks::steal_caption(outcome, |item| {
                self.cast_item_name(item)
            })
        });
        self.raise_cast_message_bar(text);
    }

    /// Close the caption once a different seat holds the action. Retail
    /// closes element `0x5B` through the HUD element machinery rather than
    /// from this arm; holding it for the rest of the killer's action is the
    /// port's reading of the one capture that shows it
    /// (`player_steal_skeleton_banner`: the caption up beside the finished
    /// combo's `HIT` / `TOTAL`).
    pub(in crate::world) fn tick_steal_caption(&mut self) {
        if self
            .battle
            .steal_caption
            .as_ref()
            .is_some_and(|c| c.owner != self.battle_ctx.active_actor)
            // The Done band's unload glides the bar out over the next turn's
            // wait passes; it goes once landed.
            && !self.battle.message_bar_glide.is_some_and(|g| g.inbound)
        {
            self.battle.steal_caption = None;
        }
        // PROT 0954's arm 9 stores the outcome's name into the move-name
        // label's own record (`sw v0,0x734(a2)` at `0x801F7CD8`, record
        // `0x4C` of the table at `0x80076C10`) and nothing in the module puts
        // the spell's name back, so the label reads the outcome through the
        // Done band. The next action's seed writes its own name.
        if self.casting.fatal_banner.is_some()
            && self.battle_ctx.action_state
                < legaia_engine_battle_vm::battle_action::ActionState::MagicCastBegin.as_byte()
        {
            self.casting.fatal_banner = None;
        }
        self.retire_landed_message_bar();
    }

    /// Drop the message bar once its closing glide has landed. A bar a
    /// mode-`1` launch has landed on seat A sits under the display's last
    /// row (the record's `y = 234`, the frame's top edge at `226`, against a
    /// 224-row battle display).
    pub(in crate::world) fn retire_landed_message_bar(&mut self) {
        if self
            .battle
            .message_bar_glide
            .is_some_and(|g| g.inbound && g.settled())
        {
            self.battle.steal_caption = None;
            self.battle.message_bar_glide = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_battle::monster_ai::{MonsterAiCtx, decide};
    use legaia_engine_cast::cast_arm_ticks::StealOutcome;

    /// A thief with loot in hand never rolls Steal again: the item lies in the
    /// cell its picker tests, and its death empties it.
    #[test]
    fn a_thief_with_loot_in_hand_does_not_steal_again() {
        for outcome in [
            StealOutcome::FromBag { item: 0x84 },
            StealOutcome::FromMonster {
                chance: 50,
                item: 0x84,
                roll: 0,
                hit: true,
            },
        ] {
            let mut w = World::new();
            w.enter_battle(3, 2);
            let ctx = MonsterAiCtx {
                party_keys: [0; 3],
                party_status: [0; 3],
                monster_id: 0x04,
                monster_index: 1,
                caster_slot: 4,
                hp: 100,
                max_hp: 100,
                mp: 0,
                party_count: 3,
                monster_count: 2,
                field_flags: 0,
                allies_with_mp: 0,
                spirit_gauge: 0,
                core_category: 0,
            };
            // Every roll lands.
            let steals = |w: &mut World| {
                decide(&ctx, &mut w.battle.monster_ai_state, &mut || 0)
                    .is_some_and(|c| c.spell_id == 0x51)
            };
            assert!(steals(&mut w), "empty hands");
            w.stash_cast_steal(4, outcome);
            assert!(!steals(&mut w), "loot in hand");
            w.resolve_monster_death_spoils(4);
            assert_eq!(w.battle.monster_ai_state.dat[1], 0);
        }
    }
}
