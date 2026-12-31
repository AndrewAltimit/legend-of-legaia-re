//! The packed ailment word a character record carries between fights
//! (`+0x12E`), and the tracker's view of it.
//!
//! A fight reads and writes the seated actor's word and mirrors it to the
//! record; everything outside one works on the record.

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
        let word = self.battle.status_effects.display_flags(key);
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
}
