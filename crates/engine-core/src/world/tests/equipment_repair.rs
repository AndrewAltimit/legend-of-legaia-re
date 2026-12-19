//! The load-time repair of equipment a shop's equip-now row misfiled.

use super::*;
use legaia_game_tables::equip_stats::EquipSlot as Disc;

const WEAPON: u8 = 0x22;
const WEAPON_2: u8 = 0x23;
const ARMOUR: u8 = 0x44;
const ARMOUR_2: u8 = 0x45;
const HELMET: u8 = 0x35;
const BOOTS: u8 = 0x59;
const TERRA_STAGE: u8 = 0x0C;

fn category(id: u8) -> Option<Disc> {
    match id {
        WEAPON | WEAPON_2 => Some(Disc::Weapon),
        ARMOUR | ARMOUR_2 => Some(Disc::Body),
        HELMET => Some(Disc::Head),
        BOOTS => Some(Disc::Footwear),
        _ => None,
    }
}

fn world_wearing(ch: usize, slots: [u8; 8]) -> World {
    let mut w = World::default();
    let mut party = legaia_save::Party::zeroed(3);
    for m in &mut party.members {
        let mut hms = m.hp_mp_sp();
        hms.hp_max = 100;
        m.set_hp_mp_sp(hms);
    }
    w.load_party(party);
    w.party.roster.members[ch].set_equipment(legaia_save::EquipmentSlots { slots });
    w
}

fn worn(w: &World, ch: usize) -> [u8; 8] {
    w.party.roster.members[ch].equipment().slots
}

/// A record as retail's writers leave it - body, head, the weapon on the
/// character's byte, the Ra-Seru stage on the other, footwear - loads
/// untouched, for all three characters.
#[test]
fn a_well_formed_record_is_left_alone() {
    for (ch, slots) in [
        (0, [ARMOUR, HELMET, WEAPON, 0x03, BOOTS, 0x9A, 0, 0]),
        (1, [ARMOUR, HELMET, TERRA_STAGE, WEAPON, BOOTS, 0, 0, 0]),
        (2, [ARMOUR, HELMET, WEAPON, 0x15, BOOTS, 0, 0, 0]),
        (0, [0; 8]),
    ] {
        let mut w = world_wearing(ch, slots);
        assert_eq!(w.repair_misfiled_equipment_with(category), 0);
        assert_eq!(worn(&w, ch), slots);
        assert!(w.party.inventory.iter().all(|(_, c)| *c == 0));
    }
}

/// Vahn bought body armour with the equip-now row on a bad build: it sits
/// on his weapon byte and the weapon it displaced is in the bag. The armour
/// goes home when the body byte is empty, to the bag when it is not, and the
/// weapon byte is left empty either way.
#[test]
fn body_armour_on_the_weapon_byte_goes_home_or_to_the_bag() {
    let mut w = world_wearing(0, [0, HELMET, ARMOUR, 0x03, BOOTS, 0, 0, 0]);
    w.party.inventory.add(WEAPON, 1);
    assert_eq!(w.repair_misfiled_equipment_with(category), 1);
    assert_eq!(worn(&w, 0), [ARMOUR, HELMET, 0, 0x03, BOOTS, 0, 0, 0]);
    assert_eq!(w.party.inventory.get(&ARMOUR), None);
    assert_eq!(w.party.inventory.get(&WEAPON).copied(), Some(1));

    let mut w = world_wearing(0, [ARMOUR_2, HELMET, ARMOUR, 0x03, BOOTS, 0, 0, 0]);
    assert_eq!(w.repair_misfiled_equipment_with(category), 1);
    assert_eq!(worn(&w, 0), [ARMOUR_2, HELMET, 0, 0x03, BOOTS, 0, 0, 0]);
    assert_eq!(w.party.inventory.get(&ARMOUR).copied(), Some(1));
    // A second pass finds nothing.
    assert_eq!(w.repair_misfiled_equipment_with(category), 0);
}

/// A weapon bought the same way sits on the body byte beside the weapon
/// already held.
#[test]
fn a_weapon_on_the_body_byte_goes_home_or_to_the_bag() {
    let mut w = world_wearing(1, [WEAPON_2, 0, TERRA_STAGE, WEAPON, 0, 0, 0, 0]);
    assert_eq!(w.repair_misfiled_equipment_with(category), 1);
    assert_eq!(worn(&w, 1), [0, 0, TERRA_STAGE, WEAPON, 0, 0, 0, 0]);
    assert_eq!(w.party.inventory.get(&WEAPON_2).copied(), Some(1));

    let mut w = world_wearing(2, [WEAPON_2, 0, 0, 0x15, 0, 0, 0, 0]);
    assert_eq!(w.repair_misfiled_equipment_with(category), 1);
    assert_eq!(worn(&w, 2), [0, 0, WEAPON_2, 0x15, 0, 0, 0, 0]);
    assert_eq!(w.party.inventory.get(&WEAPON_2), None);
}

/// Both misfilings on one record swap back.
#[test]
fn armour_and_weapon_swapped_swap_back() {
    let mut w = world_wearing(0, [WEAPON, 0, ARMOUR, 0x03, 0, 0, 0, 0]);
    assert_eq!(w.repair_misfiled_equipment_with(category), 2);
    assert_eq!(worn(&w, 0), [ARMOUR, 0, WEAPON, 0x03, 0, 0, 0, 0]);
    assert!(w.party.inventory.iter().all(|(_, c)| *c == 0));
}

/// Without the disc table the repair has no categories and does nothing.
#[test]
fn no_table_no_repair() {
    let mut w = world_wearing(0, [WEAPON, 0, ARMOUR, 0, 0, 0, 0, 0]);
    assert_eq!(w.repair_misfiled_equipment(), 0);
    assert_eq!(worn(&w, 0), [WEAPON, 0, ARMOUR, 0, 0, 0, 0, 0]);
}

/// [`world_wearing`] with the equipment table installed, as a host loads a
/// save.
fn world_with_table(ch: usize, slots: [u8; 8]) -> World {
    let row = |mask: u8, slot: u8| [0, 1, 1, 1, 0, 0x40, mask, slot];
    let mut entries = vec![
        (WEAPON, row(7, 0x40)),
        (WEAPON_2, row(7, 0x40)),
        (ARMOUR, row(7, 0x00)),
        (ARMOUR_2, row(7, 0x00)),
        (HELMET, row(7, 0x20)),
        (BOOTS, row(7, 0x60)),
        (VAHN_FIST, row(1, 0x40)),
    ];
    // Retail's stage rows are the weapon class under the owner's mask.
    for id in 0x01..=0x19u8 {
        let mask = match id {
            0x01..=0x09 => 1,
            0x0A..=0x12 => 2,
            _ => 4,
        };
        entries.push((id, row(mask, 0x40)));
    }
    let mut w = world_wearing(ch, slots);
    w.set_equip_stats(legaia_game_tables::equip_stats::EquipStatTable::from_entries(&entries));
    w
}

const VAHN_FIST: u8 = 0x1A;

/// `(character, his own Ra-Seru stage, weapon byte, Ra-Seru byte)`.
const HEROES: [(usize, u8, usize, usize); 3] = [(0, 0x01, 2, 3), (1, 0x0A, 3, 2), (2, 0x13, 2, 3)];

/// The scene picker's old starter gear: a stage on the weapon byte, the
/// Ra-Seru byte empty. It moves over, with or without the disc table.
#[test]
fn a_stage_on_the_weapon_byte_goes_to_the_ra_seru_byte() {
    for (ch, stage, weapon, ra_seru) in HEROES {
        let mut slots = [ARMOUR, HELMET, 0, 0, BOOTS, 0, 0, 0];
        slots[weapon] = stage;
        let mut want = slots;
        want.swap(weapon, ra_seru);
        for mut w in [world_with_table(ch, slots), world_wearing(ch, slots)] {
            assert_eq!(w.repair_misfiled_equipment(), 1);
            assert_eq!(worn(&w, ch), want, "character {ch}");
            assert!(w.party.inventory.iter().all(|(_, c)| *c == 0));
            assert_eq!(w.repair_misfiled_equipment(), 0, "settled");
        }
    }
}

/// The player then equipped a real weapon, which sent the stage to the bag:
/// the stage comes back and the weapon stays in hand.
#[test]
fn a_stage_in_the_bag_comes_back_and_the_weapon_stays() {
    for (ch, stage, weapon, ra_seru) in HEROES {
        let mut slots = [0; 8];
        slots[weapon] = WEAPON;
        let mut w = world_with_table(ch, slots);
        w.party.inventory.add(stage, 1);
        w.party.inventory.add(WEAPON_2, 1);
        assert_eq!(w.repair_misfiled_equipment(), 1);
        let got = worn(&w, ch);
        assert_eq!((got[weapon], got[ra_seru]), (WEAPON, stage));
        assert_eq!(w.party.inventory.get(&stage), None);
        assert_eq!(w.party.inventory.get(&WEAPON_2).copied(), Some(1));
    }
}

/// Stray stages beside the one the story set: the story's stays, whatever the
/// strays are, and they leave the bag.
#[test]
fn the_stage_the_story_set_wins_over_a_stray() {
    let slots = [0, 0, WEAPON, 0x03, 0, 0, 0, 0];
    let mut w = world_with_table(0, slots);
    for id in [0x01, 0x09] {
        w.party.inventory.add(id, 1);
    }
    assert_eq!(w.repair_misfiled_equipment(), 2);
    assert_eq!(worn(&w, 0), slots);
    assert!(w.party.inventory.iter().all(|(_, c)| *c == 0));
}

/// A stage on another character's weapon byte goes to its owner.
#[test]
fn a_stage_goes_to_its_owner() {
    let mut w = world_with_table(1, [0, 0, 0, 0x13, 0, 0, 0, 0]);
    assert_eq!(w.repair_misfiled_equipment(), 1);
    assert_eq!(worn(&w, 1), [0; 8]);
    assert_eq!(worn(&w, 2)[3], 0x13);
}

/// Noa's byte 2 is her Ra-Seru byte: a misfiled armour buy sent her stage to
/// the bag. The armour leaves and the stage comes back. Without the table the
/// armour cannot be placed, so the stage waits in the bag and is not lost.
#[test]
fn noas_stage_returns_once_the_misfiled_armour_is_off_her_byte() {
    let slots = [0, 0, ARMOUR, WEAPON, 0, 0, 0, 0];
    let mut w = world_with_table(1, slots);
    w.party.inventory.add(TERRA_STAGE, 1);
    assert_eq!(w.repair_misfiled_equipment(), 2);
    assert_eq!(worn(&w, 1), [ARMOUR, 0, TERRA_STAGE, WEAPON, 0, 0, 0, 0]);
    assert_eq!(w.party.inventory.get(&TERRA_STAGE), None);

    let mut w = world_wearing(1, slots);
    w.party.inventory.add(TERRA_STAGE, 1);
    w.repair_misfiled_equipment();
    assert_eq!(worn(&w, 1), slots);
    assert_eq!(w.party.inventory.get(&TERRA_STAGE).copied(), Some(1));
}

/// Vahn Fist (`0x1A`) is his first weapon, not a stage: equipped or in the
/// bag, it stays.
#[test]
fn vahn_fist_is_left_alone() {
    let slots = [ARMOUR, 0, VAHN_FIST, 0x02, 0, 0, 0, 0];
    let mut w = world_with_table(0, slots);
    w.party.inventory.add(VAHN_FIST, 1);
    assert_eq!(w.repair_misfiled_equipment(), 0);
    assert_eq!(worn(&w, 0), slots);
    assert_eq!(w.party.inventory.get(&VAHN_FIST).copied(), Some(1));
}
