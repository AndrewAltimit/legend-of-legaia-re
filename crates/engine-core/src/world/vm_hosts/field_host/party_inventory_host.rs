//! `FieldPartyInventoryHost` for [`FieldHostImpl`].

use super::*;

impl<'a> FieldPartyInventoryHost for FieldHostImpl<'a> {
    // Op `4C 32`: the zeroing loop covers the flag bank exactly
    // (`0x801E0F48..0x801E0F64`). Three shipped records reach it, behind dev
    // pickers (`rikuroa` P1[13]'s "Clear all flags").
    fn clear_party_state_region(&mut self) {
        self.world.flags.system_flags.fill(0);
    }

    // Op `4C 3F`: the Ra-Seru mesh swap, at the frame's sweep.
    fn copy_party_tmd_poses(&mut self) {
        self.world.request_party_mesh_swap();
    }

    fn set_camera_octant(&mut self, new_index: u8) {
        // Op `4C 2x` (arm `0x801E0EB8`): store the pad octant `gp+0x2D8`; on
        // a landing tick (`_DAT_8007B6B0 == -1000`) the player's heading turns
        // by the octants the store moved, so he keeps facing the same way on
        // screen across the shot the same script installs (`0x801E0EE4..EFC`).
        let old = self.world.locomotion.pad_octant;
        let new = u32::from(new_index & 7);
        self.world.locomotion.pad_octant = new;
        if self.world.locomotion.warp.timer
            == legaia_engine_field::field_warp_tile::WARP_LANDED_SENTINEL
            && let Some(actor) = self
                .world
                .player_actor_slot
                .and_then(|s| self.world.actors.get_mut(usize::from(s)))
        {
            let delta = (new.wrapping_sub(old) as i32 * 0x200) as i16;
            actor.move_state.render_26 = actor.move_state.render_26.wrapping_add(delta);
        }
    }

    fn give_item(&mut self, item_id: u8) {
        // Op 0x39 GIVE_ITEM: add one of `item_id` to the inventory, capacity-
        // checked like the retail add-by-id primitive FUN_800421D4(item_id, 1).
        // The run rules' randomizer may hand over another item (identity
        // without one).
        let item_id = self.world.run_rules_give_item(item_id);
        let slot = self.world.party.inventory.entry(item_id).or_insert(0);
        *slot = slot.saturating_add(1).min(legaia_save::STACK_CAP);
        self.world
            .pending_field_events
            .push(FieldEvent::GiveItem { item_id });
    }

    fn take_item(&mut self, item_id: u8) {
        Self::take_item(self, item_id)
    }

    fn add_money(&mut self, delta: i32) {
        let new_total = (self.world.party.money as i64 + delta as i64).clamp(0, 9_999_999) as i32;
        self.world.party.money = new_total;
        self.world
            .pending_field_events
            .push(FieldEvent::AddMoney { delta });
    }

    /// Op `0x4E` party-bank read - the read side of the two purses `add_money`
    /// and the casino cash-out write. Sub-op 10 is party gold
    /// (`_DAT_8008459C`), sub-op 11 the casino coin bank (`_DAT_800845A4`);
    /// the VM normalises the 7-byte (sub-3 / sub-9) and 9-byte (sub-10 /
    /// sub-11) encoded forms onto that pair before calling.
    ///
    /// Without it every scripted gold gate reads an empty purse, so each of
    /// them takes its can't-afford branch: an inn stay, a paid tour, a train
    /// ticket and a casino coin purchase are all one `0x4E` sub-3 compare
    /// against a script literal (`legaia_scene_formats::inn_costs`). That is the
    /// whole affordability check - retail has no inn routine and no cost
    /// table, so this read is what makes the charge reachable at all.
    fn party_bank_value(&self, sub_op: u8) -> i32 {
        match sub_op {
            11 => self.world.minigames.casino_coins.min(i32::MAX as u32) as i32,
            _ => self.world.party.money,
        }
    }

    /// Op `0x4E` loaders 0 / 1: character record `page`'s current HP / MP
    /// against its maximum. The loaders at `0x801E0A40` / `0x801E0A70` read
    /// `+0x106` / `+0x104` (HP) or `+0x10A` / `+0x108` (MP) of the record at
    /// `0x80084708 + page * 0x414`; the VM scales the maximum by the operand
    /// over 256, so `4E <page> 00 80 00 ..` asks "below half HP". An empty
    /// record slot reads zero, as retail's zeroed record does.
    fn char_hp_mp_pair(&self, page: u8, sub_op: u8) -> (i32, i32) {
        let Some(member) = self.world.party.roster.members.get(usize::from(page)) else {
            return (0, 0);
        };
        let hms = member.hp_mp_sp();
        if sub_op == 0 {
            (i32::from(hms.hp_cur), i32::from(hms.hp_max))
        } else {
            (i32::from(hms.mp_cur), i32::from(hms.mp_max))
        }
    }

    /// Op `0x4E` loader 2 (`0x801E0AC0`): character record `page`'s level
    /// byte `+0x130`, compared against the operand.
    fn char_level(&self, page: u8) -> i32 {
        self.world
            .party
            .roster
            .members
            .get(usize::from(page))
            .map_or(0, |m| i32::from(m.level()))
    }

    /// Op `0x3B` `SET_EQUIP_SLOT`: the store at `0x801E0814` writes record
    /// `selector >> 4`'s equipment byte `+0x196 + (selector & 0xF)`, and the
    /// `FUN_80042558` call it sits in the delay slot of re-derives that
    /// record's ability bits and stats. The bag is not involved: the item
    /// the script names was never in it (a Ra-Seru stage), and the one it
    /// replaces does not go back.
    // REF: FUN_801DE840 (op 0x3B arm, 0x801E07DC..0x801E081C)
    fn set_equip_slot(&mut self, selector: u8, item: u8) {
        let (rec, slot) = (usize::from(selector >> 4), usize::from(selector & 0xF));
        if let Some(member) = self.world.party.roster.members.get_mut(rec) {
            let mut eq = member.equipment();
            if let Some(byte) = eq.slots.get_mut(slot) {
                *byte = item;
                member.set_equipment(eq);
            }
        }
        self.world.refresh_party_ability_bits();
        self.world
            .pending_field_events
            .push(FieldEvent::SetEquipSlot {
                selector,
                item_id: item,
            });
    }

    fn party_add(&mut self, char_id: u8) -> bool {
        Self::party_add(self, char_id)
    }

    fn party_remove(&mut self, char_id: u8) {
        // Retail op `0x3D`: find the id, shift the tail down, `count -= 1`;
        // the leader re-points at the new head when the count drops to 1
        // or the removed id was the leader. A list left empty keeps its
        // leader byte (`beqz v1` at `0x801E0698` skips the re-point).
        let mut list = self.world.present_party_list();
        if let Some(pos) = list.iter().position(|&id| id == char_id) {
            list.remove(pos);
            let leader_gone =
                matches!(self.world.party.party_leader_slot, Some(id) if id == char_id);
            if list.len() == 1 || (leader_gone && !list.is_empty()) {
                self.world.party.party_leader_slot = list.first().copied();
            }
            self.world.install_present_party_list(list);
        }
        self.world
            .pending_field_events
            .push(FieldEvent::PartyRemove { char_id });
    }

    fn set_party_leader(&mut self, leader_id: u8) {
        self.world.party.party_leader_slot = Some(leader_id);
        self.world
            .pending_field_events
            .push(FieldEvent::SetPartyLeader { leader_id });
    }

    /// The arm's tail stores `DAT_8007B648 = 0` (`0x801E0F78..0x801E0F80`):
    /// the battle pre-stage's loader restarts from the new roster's first
    /// file. `uru` `P2[32]`'s `4C 33` stores it on the pass of vsync `31`
    /// and the loader reads `PLAYER1`'s head from `35` to `55`, the read its
    /// side-band request at `46` stands behind (breakpoint film of
    /// `uru_field_run`).
    // PORT: FUN_801DE840 (op 0x4C nibble-3 sub-3 arm, 0x801E0F70..0x801E0F80)
    fn rebuild_party_roster(&mut self) {
        if self.world.toggles.field_battle_prestage {
            self.world.restart_battle_prestage_loader();
        }
        self.world
            .pending_field_events
            .push(FieldEvent::MenuRefresh);
    }

    /// Op `0x4C 0xE5` - the casino coin bank's script delta (a cabinet's
    /// fee, the dome's entry fee, a prize price). The arm and its missing
    /// lower clamp are documented on [`crate::casino_coin_bank`].
    /// Op `4C DC`: the bag's active window first (`FUN_80042EE0` matches the
    /// slot's id byte alone, and never id `0`, the empty slot's), then the
    /// eight equipment bytes of each present member's record.
    // PORT: FUN_801DE840 (op 0x4C nibble-D sub-C arm, 0x801E2EA8..0x801E2F68)
    // PORT: FUN_80042EE0
    fn op4c_nd_subc_item_held(&self, needle: u8) -> bool {
        self.world.party.inventory.find_slot(needle).is_some()
            || self.op4c_nd_sube_item_worn(needle)
    }

    /// Op `4C DE`: the equipment scan of `4C DC` alone.
    // PORT: FUN_801DE840 (op 0x4C nibble-D sub-E arm, 0x801E2F7C..0x801E3024)
    fn op4c_nd_sube_item_worn(&self, needle: u8) -> bool {
        self.world.present_party_list().iter().any(|&ch| {
            self.world
                .party
                .roster
                .members
                .get(usize::from(ch))
                .is_some_and(|m| m.wears(needle))
        })
    }

    /// Op `4C 8B`: the learned-spell list (`+0x13C` count, `+0x13D..` ids)
    /// of each present member below character 3.
    // PORT: FUN_801DE840 (op 0x4C nibble-8 sub-B arm, 0x801E2320..0x801E23E4)
    fn op4c_n8_subb_spell_known(&self, spell: u8) -> bool {
        self.world.present_party_list().iter().any(|&ch| {
            ch < 3
                && self
                    .world
                    .party
                    .roster
                    .members
                    .get(usize::from(ch))
                    .is_some_and(|m| {
                        let list = m.spell_list();
                        list.ids
                            .iter()
                            .take(usize::from(list.count))
                            .any(|&id| id == spell)
                    })
        })
    }

    /// Op `4C 8D`: the displayed-skill list (`+0x185` count, `+0x186..` ids)
    /// of character `char_idx`'s record, present or not.
    // PORT: FUN_801DE840 (op 0x4C nibble-8 sub-D arm, 0x801E2404..0x801E2474)
    fn op4c_n8_subd_skill_known(&self, char_idx: u8, skill: u8) -> bool {
        self.world
            .party
            .roster
            .members
            .get(usize::from(char_idx))
            .is_some_and(|m| {
                let list = m.displayed_skills();
                list.ids
                    .iter()
                    .take(usize::from(list.count))
                    .any(|&id| id == skill)
            })
    }

    fn add_coins(&mut self, coin_delta: i32) {
        self.world.add_script_coins(coin_delta);
    }

    fn restore_party_slot(&mut self, slot: u8) {
        Self::restore_party_slot(self, slot)
    }
}
