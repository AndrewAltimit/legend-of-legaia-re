//! The packed ailment word a character record carries between fights
//! (`+0x12E`), and the tracker's view of it.
//!
//! A fight reads and writes the seated actor's word and mirrors it to the
//! record; everything outside one works on the record. The engine keeps its
//! ailments in one tracker, indexed by battle seat in a fight and by roster
//! record on the field and in the menus. The two indices agree unless the
//! party's seats are not the roster's first records (a lone fighter in the
//! arena who is not Vahn), so the hand-over between them goes by the record.

use super::*;

impl World {
    /// Roster record `slot`'s status word; `0` for a missing record.
    fn saved_status_word(&self, slot: usize) -> u16 {
        let rec = self.party.roster.members.get(slot);
        rec.and_then(|r| r.raw.get(0x12E..0x130))
            .map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
    }

    /// Write the ailments the tracker holds on `key` to roster record `slot`.
    pub(in crate::world) fn store_record_status(&mut self, key: u8, slot: usize) {
        self.store_record_word(slot, self.battle.status_effects.display_flags(key));
    }

    /// Write the packed `word` to roster record `slot`.
    pub(in crate::world) fn store_record_word(&mut self, slot: usize, word: u16) {
        if let Some(rec) = self.party.roster.members.get_mut(slot)
            && let Some(w) = rec.raw.get_mut(0x12E..0x130)
        {
            w.copy_from_slice(&word.to_le_bytes());
        }
    }

    /// Stand the tracker on the records' words, one slot a record, with
    /// nothing else left in it: the field's view, after a load or a fight
    /// that did not end.
    pub(in crate::world) fn adopt_record_statuses(&mut self) {
        self.battle.status_effects = Default::default();
        for slot in 0..self.party.roster.members.len() {
            let word = self.saved_status_word(slot);
            self.battle.status_effects.raise_word(slot as u8, word);
        }
    }

    /// Hand each seat of a fight being set up the word of the record that
    /// takes it. A seat that is its own record keeps what the tracker holds.
    /// The seats behind the party are the enemies', which start with none: a
    /// record of the same index is a member sitting the fight out.
    ///
    /// PORT: FUN_800513F0 (`lhu v0,0x6f6(v0)` / `sh v0,0x16e(v1)`,
    /// `0x80051718..0x80051720`)
    pub(in crate::world) fn seat_record_statuses(&mut self) {
        for seat in 0..usize::from(self.party.party_count) {
            let slot = self.party_roster_slot(seat);
            if slot != seat && slot < self.party.roster.members.len() {
                let word = self.saved_status_word(slot);
                self.battle.status_effects.drop_slot(seat as u8);
                self.battle.status_effects.raise_word(seat as u8, word);
            }
        }
        let slots = legaia_engine_battle_vm::battle_action::ACTOR_SLOTS as u8;
        for seat in self.party.party_count..slots {
            self.battle.status_effects.drop_slot(seat);
        }
    }
}
