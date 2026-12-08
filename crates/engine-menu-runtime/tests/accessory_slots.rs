//! The accessory-slot run rule at every count, `0..=5`, through the shared
//! pause-menu session: the Equip screen's browse, the passives a battle
//! reads, taking them off, a save and its reload (file and card block), a
//! save opened where the rule is unknown, and a New Game+ into every other
//! count. Nothing worn is ever lost: each step counts every copy.

use legaia_engine_battle::accessory_passives::AccessoryPassives;
use legaia_engine_battle::battle_stats::EquipmentTable;
use legaia_engine_battle::spells::SpellCatalog;
use legaia_engine_battle::tactical_arts_editor::ChainLibrary;
use legaia_engine_core::world::World;
use legaia_engine_core::world::run_rules::StagedRun;
use legaia_engine_menu_runtime::field_menu_dispatch::{
    FieldMenuSubsession, status_snapshots, tick_open_subsession,
};
use legaia_engine_menus::equip_session::{EquipState, slot_browse_rows};
use legaia_engine_menus::field_menu::FieldMenuRow;
use legaia_engine_menus::options::OptionsState;
use legaia_engine_menus::save_select::{SaveRack, SlotSnapshot};
use legaia_engine_run_rules::rules::{NgPlus, RunRules};
use legaia_engine_save_state::WorldSaveState;
use legaia_engine_system::input::PadButton;
use legaia_save::{ACCESSORY_SLOT_0, SaveFile};

/// One accessory per slot. Without the disc's tables the session sorts ids
/// into slots by their top bits; the extra slots share the third's band.
const GOODS: [u8; 5] = [0xA1, 0xC2, 0xE3, 0xE4, 0xE5];

fn rules(slots: u8) -> RunRules {
    let mut r = RunRules::default();
    r.party.accessory_slots = slots;
    r
}

fn world(slots: u8) -> World {
    let mut w = World::new();
    w.run_rules.rules = rules(slots);
    w.party.roster = legaia_save::Party::zeroed(3);
    for m in &mut w.party.roster.members {
        let mut hms = m.hp_mp_sp();
        hms.hp_cur = 100;
        hms.hp_max = 100;
        m.set_hp_mp_sp(hms);
        m.set_level(1);
    }
    w.party.party_count = 3;
    // Item `GOODS[i]` grants passive `i + 1`.
    w.tables.accessory_passives = AccessoryPassives::from_entries(
        GOODS.iter().enumerate().map(|(i, &id)| (id, i as u8 + 1)),
        [],
    );
    for id in GOODS {
        w.party.inventory.insert(id, 2);
    }
    w
}

/// Every copy of each accessory, worn or in the bag.
fn copies(w: &World) -> [usize; 5] {
    GOODS.map(|id| {
        let worn = w.party.roster.members.iter();
        let worn: usize = worn
            .map(|m| m.worn_gear().iter().filter(|&&x| x == id).count())
            .sum();
        worn + w.party.inventory.get(&id).copied().map_or(0, usize::from)
    })
}

fn open_equip(w: &World) -> FieldMenuSubsession {
    FieldMenuSubsession::build(
        FieldMenuRow::Equip,
        w,
        &OptionsState::default(),
        &SaveRack::Blocks((0..3).map(SlotSnapshot::empty).collect()),
        &ChainLibrary::new(),
        &SpellCatalog::vanilla(),
        &EquipmentTable::new(),
    )
}

fn press(sub: &mut FieldMenuSubsession, w: &mut World, b: PadButton) {
    tick_open_subsession(sub, b.mask(), None, w);
}

fn browse_row(sub: &FieldMenuSubsession) -> u8 {
    let FieldMenuSubsession::Equip { session, .. } = sub else {
        panic!("the Equip screen closed");
    };
    match session.state() {
        EquipState::SlotPicker { cursor } => cursor,
        s => panic!("not browsing: {s:?}"),
    }
}

/// Equip Vahn with `GOODS[..slots]` a row at a time, as a player does: each
/// confirm steps the hand to the next row, and the last wraps to the top.
fn equip_all(w: &mut World, slots: u8) {
    let mut sub = open_equip(w);
    press(&mut sub, w, PadButton::Cross);
    // The hand walks every row once and wraps; none lies past the last slot.
    for row in 1..=slot_browse_rows(slots) {
        press(&mut sub, w, PadButton::Down);
        assert_eq!(browse_row(&sub), row % slot_browse_rows(slots));
    }
    for _ in 0..5 {
        press(&mut sub, w, PadButton::Down);
    }
    for (i, &id) in GOODS.iter().enumerate().take(usize::from(slots)) {
        assert_eq!(usize::from(browse_row(&sub)), 5 + i);
        press(&mut sub, w, PadButton::Cross);
        let FieldMenuSubsession::Equip { session, .. } = &sub else {
            panic!("the Equip screen closed");
        };
        let EquipState::ItemPicker { slot, cursor } = session.state() else {
            panic!("no list on row {}", 5 + i);
        };
        let at = session
            .items_for_slot(slot)
            .iter()
            .position(|it| it.id == id)
            .expect("the accessory is offered");
        for _ in usize::from(cursor)..at {
            press(&mut sub, w, PadButton::Down);
        }
        for _ in at..usize::from(cursor) {
            press(&mut sub, w, PadButton::Up);
        }
        press(&mut sub, w, PadButton::Cross);
    }
    assert_eq!(browse_row(&sub), 0, "the last row wraps to the top");
}

fn assert_worn(w: &World, slots: u8, what: &str) {
    let mut want = [0u8; 5];
    want[..usize::from(slots)].copy_from_slice(&GOODS[..usize::from(slots)]);
    assert_eq!(w.party.roster.members[0].accessories(), want, "{what}");
}

fn reload(w: &World, sf: SaveFile) -> World {
    let mut back = World::new();
    back.tables.accessory_passives = w.tables.accessory_passives.clone();
    back.load_full(sf);
    back
}

#[test]
fn every_count_equips_saves_and_gives_back() {
    for slots in 0..=5u8 {
        let mut w = world(slots);
        equip_all(&mut w, slots);
        assert_worn(&w, slots, "equipped");
        assert_eq!(copies(&w), [2; 5], "{slots}: nothing duplicated");

        // A battle entry reads every slot's passive, and no closed one's.
        w.seed_party_battle_stats();
        for i in 0..5 {
            let on = w.party.character_ability_bits[0] & (1 << (i + 1)) != 0;
            assert_eq!(on, i < usize::from(slots), "{slots}: passive {i}");
        }
        // The status page lists the same slots and no more.
        let page = status_snapshots(&w);
        assert_eq!(page[0].equip.len(), 4 + usize::from(slots));

        // A save file and a card block both come back as they were.
        let before = w.party.inventory.slots().to_vec();
        let sf = w.save_full();
        assert!(sf.party.members.iter().all(|m| m.extra_goods == [0, 0]));
        let back = reload(&w, SaveFile::parse(&sf.write()).unwrap());
        assert_worn(&back, slots, "reloaded");
        assert_eq!(back.party.inventory.slots(), before, "{slots}: the bag");
        assert_eq!(back.accessory_slots(), usize::from(slots));

        // Where the rule is unknown (the original game, the save editor) the
        // extra accessories are in the bag.
        let mut bare = sf.clone();
        bare.ext_v2.run_rules = None;
        let bare = reload(&w, bare);
        assert_worn(&bare, slots.min(3), "without the rule");
        assert_eq!(copies(&bare), [2; 5], "{slots}: without the rule");

        // Taking everything off gives every copy back.
        for i in 0..usize::from(slots) {
            let mut sub = open_equip(&w);
            press(&mut sub, &mut w, PadButton::Cross);
            for _ in 0..5 + i {
                press(&mut sub, &mut w, PadButton::Down);
            }
            press(&mut sub, &mut w, PadButton::Cross);
            press(&mut sub, &mut w, PadButton::Up);
            press(&mut sub, &mut w, PadButton::Cross);
        }
        assert_worn(&w, 0, "taken off");
        assert_eq!(copies(&w), [2; 5]);
        assert!(GOODS.iter().all(|id| w.party.inventory.get(id) == Some(&2)));
    }
}

/// The same through a memory-card block: the engine's tail puts the extra
/// accessories back on, and a reader that knows only the original game's
/// bytes finds them in the bag.
#[test]
fn a_card_block_carries_every_count() {
    use legaia_save::card::{CARD_MAGIC, CARD_SIZE, DIR_FRAME_SIZE, DIR_FRAMES, state};
    let resume = legaia_save::SaveResume {
        scene: "town01".into(),
        location: "Rim Elm".into(),
    };
    for slots in 0..=5u8 {
        let mut w = world(slots);
        equip_all(&mut w, slots);
        let mut buf = vec![0u8; CARD_SIZE];
        buf[..2].copy_from_slice(&CARD_MAGIC);
        for i in 1..=DIR_FRAMES {
            let off = DIR_FRAME_SIZE * i;
            buf[off..off + 4].copy_from_slice(&state::FREE.to_le_bytes());
        }
        let mut card = legaia_save::emu::MountedCard::from_bytes(buf, "blank").unwrap();
        legaia_engine_menu_runtime::card_write::write_save_into_cell(
            &mut card,
            0,
            &w.save_full(),
            &resume,
            None,
        )
        .unwrap();
        let (sf, _) = card.save_numbered(0).expect("the save reads back");
        let mut retail = sf.clone();
        retail.ext_v2.run_rules = None;
        let back = reload(&w, sf);
        assert_worn(&back, slots, "off the card");
        assert_eq!(copies(&back), [2; 5]);
        let retail = reload(&w, retail);
        assert_worn(&retail, slots.min(3), "the original game's view");
        assert_eq!(copies(&retail), [2; 5]);
    }
}

/// An extra accessory sold out of the bag elsewhere stays sold; one whose
/// stack was full at the save has no copy in the bag and still comes back.
#[test]
fn an_extra_accessory_follows_its_copy_in_the_bag() {
    let mut w = world(5);
    equip_all(&mut w, 5);
    w.party.inventory.remove(&GOODS[3]);
    w.party.inventory.insert(GOODS[4], 99);
    let mut sf = w.save_full();
    let full = reload(&w, sf.clone());
    assert_worn(&full, 5, "a full stack");
    assert_eq!(full.party.inventory.get(&GOODS[4]), Some(&99));
    for bag in [&mut sf.ext.item_slots, &mut sf.ext.inventory] {
        bag.retain(|&(id, _)| id != GOODS[3]);
    }
    let sold = reload(&w, sf);
    assert_eq!(
        sold.party.roster.members[0].accessories(),
        [GOODS[0], GOODS[1], GOODS[2], 0, GOODS[4]]
    );
}

/// A New Game+ from any count into any other keeps every copy: what the new
/// run has no slot for goes to the bag.
#[test]
fn new_game_plus_between_counts_loses_nothing() {
    for from in 0..=5u8 {
        for to in 0..=5u8 {
            let mut w = world(from);
            equip_all(&mut w, from);
            let sf = w.save_full();
            let mut next = reload(&w, sf);
            let carry = next.ng_plus_snapshot();
            next.stage_run(Some(StagedRun {
                rules: RunRules {
                    ng_plus: Some(NgPlus {
                        cycle: 1,
                        carry: Default::default(),
                    }),
                    ..rules(to)
                },
                carry: Some(carry),
            }));
            next.begin_new_game_seeded(None, None);
            assert_worn(&next, from.min(to), "carried");
            assert_eq!(copies(&next), [2; 5], "{from} into {to}");
        }
    }
}

/// A script's equip op into a closed slot hands the item to the bag, and a
/// take-item script finds an accessory in an extra slot.
#[test]
fn scripts_reach_the_slots_the_run_has() {
    let mut w = world(1);
    w.mode = legaia_engine_mode::mode::SceneMode::Field;
    // `3B 07 id`: Vahn's third accessory byte.
    w.load_field_script(vec![0x3B, 0x07, GOODS[2], 0x00]);
    let _ = w.tick();
    assert_worn(&w, 0, "closed");
    assert_eq!(w.party.inventory.get(&GOODS[2]), Some(&3));

    let mut w = world(5);
    equip_all(&mut w, 5);
    w.mode = legaia_engine_mode::mode::SceneMode::Field;
    w.party.inventory.remove(&GOODS[4]);
    w.load_field_script(vec![0x4C, 0x52, GOODS[4], 0x00]);
    let _ = w.tick();
    assert_eq!(
        w.party.roster.members[0].worn_gear()[ACCESSORY_SLOT_0 + 4],
        0,
        "taken off the fifth slot"
    );
}

/// A full stack keeps a closed slot's item worn until the bag can take it.
#[test]
fn a_full_stack_keeps_a_closed_slots_item() {
    let mut w = world(3);
    equip_all(&mut w, 3);
    w.party.inventory.insert(GOODS[2], 99);
    w.run_rules.rules = rules(0);
    w.refresh_party_ability_bits();
    assert_eq!(
        w.party.roster.members[0].accessories(),
        [0, 0, GOODS[2], 0, 0]
    );
    w.party.inventory.insert(GOODS[2], 98);
    w.refresh_party_ability_bits();
    assert_worn(&w, 0, "the bag has room");
    assert_eq!(w.party.inventory.get(&GOODS[2]), Some(&99));
}
