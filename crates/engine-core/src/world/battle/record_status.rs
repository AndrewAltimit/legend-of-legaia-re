//! The packed ailment word a character record carries between fights
//! (`+0x12E`), and the tracker's view of it.
//!
//! A fight reads and writes the seated actor's word and mirrors it to the
//! record; everything outside one works on the record.

use super::*;

impl World {
    /// Write the ailments the tracker holds on `key` to roster record `slot`.
    pub(in crate::world) fn store_record_status(&mut self, key: u8, slot: usize) {
        let word = self.battle.status_effects.display_flags(key);
        if let Some(rec) = self.party.roster.members.get_mut(slot)
            && let Some(w) = rec.raw.get_mut(0x12E..0x130)
        {
            w.copy_from_slice(&word.to_le_bytes());
        }
    }
}
