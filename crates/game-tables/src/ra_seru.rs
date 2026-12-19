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

/// The Genesis Trees of the story, in the order it reaches them. Each one's
/// scene writes the next stage of every Ra-Seru in the party (field op `0x3B`):
/// Meta's first, then Terra's and Ozma's as they join.
pub const TREE_SCENES: [&str; 8] = [
    "town0b", "rikuroa", "vozz", "teien", "retona", "korb3", "bubu1", "noaru",
];

/// The scenes by how many of [`TREE_SCENES`] the party has behind it when the
/// story first walks in. A tree's own scene counts the trees before it.
///
/// Read off retail playthrough saves: the stages the party holds in the scene,
/// and the earliest save that carries a story flag only that scene writes.
/// Eleven have neither and take the place the story reaches them from:
/// `balden2`, `juui2`, `korout`, `nilboa2`, `other1`, `taiku2` and the five
/// `jouin` scenes.
const SCENES_BY_TREES: [&[&str]; 9] = [
    &["town01", "town0b", "opdeene", "opstati", "opurud"],
    &[
        "town0c", "map01", "izumi", "dolk", "keikoku", "cave01", "rikuroa", "rikuroa2",
    ],
    &["dolk2", "bylon", "vell", "vozz", "suimon"],
    &[
        "garmel", "jiji", "map02", "geremi", "stone", "ropeway", "ropeway2", "balden", "balden2",
        "retock", "dream", "tower", "teien", "other1",
    ],
    &[
        "tunnela", "tunnelb", "tunnelc", "rayman", "rayman2", "retockin", "retona",
    ],
    &[
        "jagaroom", "dohaty", "station", "station3", "map03", "kor", "kor3", "kor4", "kor5",
        "korb2", "korb3", "korout", "koin1", "koin1b", "koin2", "koin3", "koin4", "koin6",
    ],
    &[
        "doman", "son", "nilboa", "nilboa2", "uru", "uru2", "urudre1", "urudre2", "urudre3",
        "bubu1", "bubu2",
    ],
    &[
        "deene", "taiku", "taiku2", "concnow", "conc", "conc2", "conc3", "concend", "juui1",
        "juui2", "rugi", "deroa", "chitei2", "town0d", "jou", "noaru",
    ],
    &["jouina", "jouinb", "jouinc", "jouind", "jouine"],
];

/// The scenes after the Ra-Seru have left the party: the epilogue and the
/// endings.
const AFTER_RA_SERU: [&str; 11] = [
    "town0e", "edteien", "edbylon", "edbalden", "edlast", "edretoin", "edkorout", "edbubu",
    "eddoman", "edson", "edstati3",
];

/// The stages Vahn, Noa and Gala hold with `trees` Genesis Trees behind them
/// (`0` for a Ra-Seru that has not joined). Terra joins at the second tree and
/// Ozma at the third. The last stage of each (`0x09` / `0x11` / `0x19`) is no
/// step of the story: three optional late visits write them one by one, and
/// each teaches its summon.
pub fn stages_after_trees(trees: u8) -> [u8; 3] {
    let t = trees.min(TREE_SCENES.len() as u8);
    [
        t,
        if t >= 2 { 0x08 + t } else { 0 },
        if t >= 3 { 0x10 + t } else { 0 },
    ]
}

/// The stages the party holds when the story first enters `scene`, or `None`
/// for a scene the story has no place for.
pub fn first_visit_stages(scene: &str) -> Option<[u8; 3]> {
    if AFTER_RA_SERU.contains(&scene) {
        return Some([0; 3]);
    }
    let trees = SCENES_BY_TREES.iter().position(|l| l.contains(&scene))?;
    let mut stages = stages_after_trees(trees as u8);
    // Gala dreams himself back to the monastery, before Ozma.
    if scene == "urudre3" {
        stages[2] = 0;
    }
    Some(stages)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_first_visit_holds_each_characters_own_stage_and_never_the_last() {
        let mut seen = std::collections::BTreeSet::new();
        for (trees, scenes) in SCENES_BY_TREES.iter().enumerate() {
            for scene in scenes.iter() {
                assert!(seen.insert(*scene), "{scene} is listed twice");
                for (ch, id) in first_visit_stages(scene).unwrap().into_iter().enumerate() {
                    assert!(id == 0 || stage_owner(id) == Some(ch as u8), "{scene}");
                    assert!(
                        id != *STAGES[ch].end(),
                        "{scene}: {id:#04x} is the final form"
                    );
                }
            }
            if let Some(tree) = TREE_SCENES.get(trees) {
                assert!(scenes.contains(tree), "{tree} counts the {trees} before it");
            }
        }
        assert_eq!(first_visit_stages("town01"), Some([0, 0, 0]));
        assert_eq!(first_visit_stages("vozz"), Some([0x02, 0x0A, 0]));
        assert_eq!(first_visit_stages("garmel"), Some([0x03, 0x0B, 0x13]));
        assert_eq!(first_visit_stages("urudre3"), Some([0x06, 0x0E, 0]));
        assert_eq!(first_visit_stages("edlast"), Some([0, 0, 0]));
        assert_eq!(first_visit_stages("other7"), None);
    }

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
