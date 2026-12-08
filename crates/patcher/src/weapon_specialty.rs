//! Weapon-specialty randomizer.
//!
//! Reassigns which weapon **class** each character specializes in. In retail,
//! equipping a weapon outside a character's favored class makes that character's
//! **arm** command (action-gauge command `0x0C`) cost more AP, so fewer commands
//! fit in an arts combo. The cost is *not* a runtime favored-class comparison -
//! it is a per-(character, weapon) byte baked into the player battle files,
//! copied verbatim into the runtime gauge at battle load. See
//! [`docs/subsystems/arts-command-gauge.md`].
//!
//! The byte lives inside each weapon's LZS-compressed section, at
//! `decoded_section[+0x04]` (the swing-action record offset) `+ 0x74`. A
//! favored-class weapon carries [`FAVORED_COST`]; an off-class weapon carries a
//! higher cost. This randomizer permutes the three favored families among the
//! three characters and rewrites those bytes so each character's new favored
//! family is single-cost and every other class is off-class.
//!
//! Note: the retail data has a rare far-off-class tier (`0x36`, e.g. Noa's
//! clubs/axes); this pass normalizes every non-favored weapon to the standard
//! off-class [`OFFCLASS_COST`]. The Astral Sword and other non-class weapons
//! (no [`weapon_family`]) are left untouched, preserving their always-wide arm.

pub use legaia_randomizer::weapon_specialty::{
    FAVORED_COST, Family, OFFCLASS_COST, cost_for, plan_favored, weapon_family,
};

/// Offset of the swing-record pointer in a decoded section header: the record
/// the battle loader installs at the section's own direction command
/// (Left for section 2, Right for section 3, Down for section 4).
const SWING_PTR_OFF: usize = 0x04;
/// Offset of the **second** swing-record pointer, carried only by footwear
/// (section 4) payloads: the Up kick's record. Zero elsewhere.
const UP_SWING_PTR_OFF: usize = 0x08;
/// Offset of the arm cost inside the swing record.
const ARM_COST_IN_SWING: usize = 0x74;

/// One player battle file: its PROT entry index, character label, and vanilla
/// favored family.
pub struct Player {
    /// PROT entry index of the player battle file.
    pub entry: usize,
    /// Character name (for reports).
    pub name: &'static str,
    /// The character's favored family in retail.
    pub vanilla: Family,
}

/// The three randomizable player battle files (Vahn `0863`, Noa `0864`, Gala
/// `0865`). Terra's `0866` carries only a handful of records and no arm-cost
/// sections, so it is left out.
pub const PLAYERS: [Player; 3] = [
    Player {
        entry: 863,
        name: "Vahn",
        vanilla: Family::Blade,
    },
    Player {
        entry: 864,
        name: "Noa",
        vanilla: Family::Claw,
    },
    Player {
        entry: 865,
        name: "Gala",
        vanilla: Family::Club,
    },
];

/// Locate the arm-cost byte offset within a decoded weapon section, or `None`
/// when the section has no swing record or the offset would fall out of bounds.
pub fn arm_cost_offset(decoded: &[u8]) -> Option<usize> {
    cost_offset_at(decoded, SWING_PTR_OFF)
}

/// Byte offset of the **Up kick's** AP cost in a decoded footwear section
/// (`section[+0x08]` record `+0x74`), or `None` when the payload carries no
/// second record (every section other than footwear).
pub fn up_cost_offset(decoded: &[u8]) -> Option<usize> {
    cost_offset_at(decoded, UP_SWING_PTR_OFF)
}

fn cost_offset_at(decoded: &[u8], ptr_off: usize) -> Option<usize> {
    let raw = decoded.get(ptr_off..ptr_off + 4)?;
    let swing = u32::from_le_bytes(raw.try_into().ok()?) as usize;
    if swing == 0 {
        return None;
    }
    let off = swing.checked_add(ARM_COST_IN_SWING)?;
    (off < decoded.len()).then_some(off)
}
