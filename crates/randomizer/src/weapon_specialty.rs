//! Weapon specialty: which weapon family each character favours, and the arm
//! cost a weapon of each family carries for them.
//!
//! In retail a weapon outside a character's favoured family makes the arm
//! command (action-gauge command `0x0C`) cost more AP, so fewer commands fit
//! in an arts combo. The cost is a byte baked into each weapon's section of the
//! player battle files (`docs/subsystems/arts-command-gauge.md`). The plan here
//! permutes the three families among Vahn, Noa and Gala; the disc patcher
//! writes it into those bytes and the engine's run rules price the arm by it,
//! so one seed gives both the same specialties.

use crate::rng::SplitMix64;

/// Arm cost of a favored-class weapon (single-width arm input).
pub const FAVORED_COST: u8 = 0x1E;
/// Arm cost assigned to every off-class weapon.
pub const OFFCLASS_COST: u8 = 0x2A;

/// A weapon class family - the unit a character specializes in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family {
    /// Blades, knives, swords, Vahn's fist - Vahn's vanilla specialty.
    Blade,
    /// Claws, ferals, fangs - Noa's vanilla specialty.
    Claw,
    /// Clubs, axes, maces - Gala's vanilla specialty.
    Club,
}

impl Family {
    /// Lower-case label for reports.
    pub fn label(self) -> &'static str {
        match self {
            Family::Blade => "blade",
            Family::Claw => "claw",
            Family::Club => "club",
        }
    }
}

/// Map an equippable item id to its weapon family, or `None` for non-class
/// weapons (the Astral Sword `0xBA`, armor, accessories) which are never
/// reassigned.
pub fn weapon_family(id: u8) -> Option<Family> {
    match id {
        0x1A | 0x1B | 0x22..=0x27 => Some(Family::Blade),
        0x1C..=0x1F | 0x28..=0x2D => Some(Family::Claw),
        0x20 | 0x21 | 0x2E..=0x33 => Some(Family::Club),
        _ => None,
    }
}

/// Assign each of the three characters a favored family - a seeded permutation
/// of `{Blade, Claw, Club}` (index `i` is the family for `PLAYERS[i]`).
pub fn plan_favored(seed: u64) -> [Family; 3] {
    let mut fams = [Family::Blade, Family::Claw, Family::Club];
    let mut rng = SplitMix64::new(seed);
    rng.shuffle(&mut fams);
    fams
}

/// The cost a weapon of `fam` should carry for a character whose new favored
/// family is `favored`.
pub fn cost_for(fam: Family, favored: Family) -> u8 {
    if fam == favored {
        FAVORED_COST
    } else {
        OFFCLASS_COST
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn families_cover_the_weapon_id_space() {
        // every weapon id in the three class ranges maps to exactly one family
        assert_eq!(weapon_family(0x1B), Some(Family::Blade)); // Ra-Seru Blade
        assert_eq!(weapon_family(0x24), Some(Family::Blade)); // Short Sword
        assert_eq!(weapon_family(0x28), Some(Family::Claw)); // Nail Glove
        assert_eq!(weapon_family(0x1F), Some(Family::Claw)); // Ra-Seru Fangs
        assert_eq!(weapon_family(0x21), Some(Family::Club)); // Ra-Seru Club
        assert_eq!(weapon_family(0x33), Some(Family::Club)); // Great Axe
        assert_eq!(weapon_family(0xBA), None); // Astral Sword - never reassigned
        assert_eq!(weapon_family(0x38), None); // a head seal
    }

    #[test]
    fn plan_is_a_permutation_and_deterministic() {
        let a = plan_favored(0x1234);
        let b = plan_favored(0x1234);
        assert_eq!(a, b, "same seed -> same plan");
        // every family appears exactly once
        for fam in [Family::Blade, Family::Claw, Family::Club] {
            assert_eq!(a.iter().filter(|&&f| f == fam).count(), 1);
        }
    }

    #[test]
    fn cost_rule() {
        assert_eq!(cost_for(Family::Claw, Family::Claw), FAVORED_COST);
        assert_eq!(cost_for(Family::Blade, Family::Claw), OFFCLASS_COST);
    }
}
