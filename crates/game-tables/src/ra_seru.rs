//! Ra-Seru stages: the one rule for which item ids they are and which
//! equipment byte a character's Ra-Seru and weapon sit on.
//!
//! Meta, Terra and Ozma are item ids (`Ra-Seru Meta $1` ..), one per growth
//! stage, and their equipment rows carry the weapon slot type with the owner's
//! mask. They are still **not weapons and not bag items**. A stage sits on the
//! character's own Ra-Seru byte of the record, beside the weapon byte; only a
//! script writes it (field op `0x3B`), and no screen lists, removes, sells or
//! drops one:
//!
//! - the Equip and Status screens resolve their weapon row through
//!   `DAT_8007B42C` ([`WEAPON_EQUIP_BYTE`]) and the other rows through
//!   `DAT_801E43E8`, neither of which names the Ra-Seru byte;
//! - the shop's buy list skips every id below `0x1A` (`sltiu v0,v0,0x1a` at
//!   `0x80030E28`, `slti v0,s0,0x1a` at `0x80030EA0` in `FUN_80030628`);
//! - the Status screen prints a stage as a level, `id - base + 1`, off the
//!   per-character bases at `0x8007B434` (`0x801D3524..0x801D35C8`).
//!
//! The equipment table's `+7` bit `0x01`
//! ([`crate::equip_stats::EquipBonus::is_ra_seru`]) does not mark them: it
//! marks the Genesis Tree set (Ra-Seru Blade, Fangs, Club, armour, boots ..),
//! which is ordinary equipment. Code that has to keep a stage out of a list
//! asks this module, never that bit and never the weapon slot type.
//!
//! Id `0x1A` is not a stage. It is "Vahn Fist", his first weapon.

use std::ops::RangeInclusive;

/// The stages of Vahn's Meta, Noa's Terra and Gala's Ozma, by character.
///
/// Id `0x12`, the blank slot after Terra's run, is left out: a patch may put
/// an item of its own there. A table that still holds the retail row answers
/// for it ([`crate::equip_stats::EquipStatTable::is_ra_seru_stage`]).
pub const STAGES: [RangeInclusive<u8>; 3] = [0x01..=0x09, 0x0A..=0x11, 0x13..=0x19];

/// The blank slot that closes Terra's run: an equipment row with Noa's mask,
/// the weapon slot type, no name and no bonus.
pub const BLANK_STAGE_SLOT: u8 = 0x12;

/// Per-character weapon equipment byte (`DAT_8007B42C`): an index into the
/// record's eight bytes at `+0x196`.
pub const WEAPON_EQUIP_BYTE: [u8; 3] = [2, 3, 2];

/// Per-character Ra-Seru equipment byte (`0x8007B424`), the other one of the
/// pair.
pub const RA_SERU_EQUIP_BYTE: [u8; 3] = [3, 2, 3];

/// The character (`0` Vahn, `1` Noa, `2` Gala) whose Ra-Seru stage `id` is,
/// or `None` for every other id.
pub fn stage_owner(id: u8) -> Option<u8> {
    STAGES
        .iter()
        .position(|run| run.contains(&id))
        .map(|ch| ch as u8)
}

/// Whether `id` is a Ra-Seru stage.
pub fn is_stage(id: u8) -> bool {
    stage_owner(id).is_some()
}

/// The equipment byte character `ch`'s weapon is worn on. A character past the
/// three heroes answers Vahn's.
pub fn weapon_byte(ch: u8) -> usize {
    usize::from(*WEAPON_EQUIP_BYTE.get(usize::from(ch)).unwrap_or(&2))
}

/// The equipment byte character `ch`'s Ra-Seru sits on. A character past the
/// three heroes answers Vahn's.
pub fn ra_seru_byte(ch: u8) -> usize {
    usize::from(*RA_SERU_EQUIP_BYTE.get(usize::from(ch)).unwrap_or(&3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stages_are_the_three_runs_and_nothing_else() {
        let ids: Vec<u8> = (0..=u8::MAX).filter(|&id| is_stage(id)).collect();
        let want: Vec<u8> = (0x01..=0x11).chain(0x13..=0x19).collect();
        assert_eq!(ids, want);
        assert_eq!(stage_owner(0x09), Some(0));
        assert_eq!(stage_owner(0x0A), Some(1));
        assert_eq!(stage_owner(0x13), Some(2));
        // Vahn Fist and the Ra-Seru weapons are ordinary equipment.
        for id in [0x00, BLANK_STAGE_SLOT, 0x1A, 0x1B, 0x1F, 0x21] {
            assert!(!is_stage(id), "{id:#04x}");
        }
    }

    #[test]
    fn the_two_bytes_are_the_pair() {
        for ch in 0..3u8 {
            let mut pair = [weapon_byte(ch), ra_seru_byte(ch)];
            pair.sort_unstable();
            assert_eq!(pair, [2, 3], "character {ch}");
        }
    }
}
