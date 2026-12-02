//! `FUN_800402F4`, the item applier, on its field path, against
//! `World::use_item`: every item the field menu can use, then the aggregator
//! the menu's use routine runs after it (`FUN_801D8308`).

use crate::common::{Rng, diff_offsets, scus, scus_cpu};
use legaia_engine_battle::accessory_passives::AccessoryPassives;
use legaia_engine_core::world::World;
use legaia_engine_menus::items::{ItemCatalog, ItemOutcome};
use legaia_game_tables::accessory_passive::AccessoryPassiveTable;
use legaia_game_tables::item_effect::ItemEffectTable;
use legaia_save::{CharacterRecord, Party};
use psx_retail_exec::{Stop, V0};
use std::cell::RefCell;
use std::rc::Rc;

const RECORDS: u32 = 0x8008_4708;
const STRIDE: u32 = 0x414;
const APPLIER: u32 = 0x8004_02F4;
const AGGREGATOR: u32 = 0x8004_2558;
const VALIDATOR: u32 = 0x8003_FB10;
const RAND: u32 = 0x8005_6798;
const LEARNED: u32 = 0x8003_5C00;
const BATTLE_ACTORS: u32 = 0x801C_9370;
const BATTLE_SCRATCH: u32 = 0x8013_0000;

pub(crate) fn seed(rng: &mut Rng) -> Vec<u8> {
    let mut r = vec![0u8; STRIDE as usize];
    let mut w = |off: usize, v: u32| r[off..off + 2].copy_from_slice(&(v as u16).to_le_bytes());
    // A pool or a stat now and then at its top, so the boosts' caps
    // (`9999`, `999`, `280`) clamp.
    let near = |rng: &mut Rng, top: u32| -> u32 {
        if rng.below(4) == 0 {
            top - rng.below(12)
        } else {
            1 + rng.below(top)
        }
    };
    let hp = near(rng, 9999);
    let mp = near(rng, 999);
    w(0x11C, hp);
    w(0x11E, mp);
    w(0x120, 100);
    // Down, hurt or whole, so the zero-HP gates and the restore clamps both run.
    w(
        0x106,
        match rng.below(3) {
            0 => 0,
            1 => hp,
            _ => rng.below(hp),
        },
    );
    w(0x10A, rng.below(mp + 1));
    w(0x122, near(rng, 280));
    for off in [0x124, 0x126, 0x128, 0x12A, 0x12C] {
        w(off, near(rng, 999));
    }
    r
}

#[test]
fn every_field_item_writes_the_records_retail_writes() {
    differential!(scus(VALIDATOR), scus(APPLIER), scus(AGGREGATOR));
    let (Some(mut cpu), Some(scus)) = (scus_cpu(), scus()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    cpu.stub(RAND, 0);
    // The field leg's "learned" notification `FUN_80035C00(char, art)`,
    // logged (`0x8004208C`).
    let learned: Rc<RefCell<Vec<(u32, u32)>>> = Rc::default();
    let learn_log = learned.clone();
    cpu.hook(LEARNED, move |r, _| {
        learn_log
            .borrow_mut()
            .push((r.r[psx_retail_exec::A0], r.r[psx_retail_exec::A1]))
    });
    let mut notified = 0;
    // The present party: three members, in order.
    cpu.mem.wr32(0x8008_4594, 3);
    cpu.mem.load(0x8008_4598, &[0, 1, 2]);
    let table = ItemEffectTable::from_scus(&scus).expect("item effects");
    let mut world = World::default();
    world.set_item_catalog(ItemCatalog::vanilla());
    world.set_item_effects(table.clone());
    world.set_accessory_passives(AccessoryPassives::from_disc(
        &AccessoryPassiveTable::from_scus(&scus).expect("passives"),
    ));
    let mut rng = Rng(0x4954_454D);
    let mut failures = Vec::new();
    let mut tried = 0;
    let mut per_class = [0u32; 256];
    for id in 0..=255u8 {
        let Some(e) = table.effect(id) else { continue };
        // Kind `2` is a consumable; the `+1` byte of any other kind indexes a
        // different table. The flag is the field menu's.
        if table.kind(id) != 2 || e.flags & 0x02 == 0 {
            continue;
        }
        for round in 0..64 {
            let mut records: Vec<Vec<u8>> = (0..3).map(|_| seed(&mut rng)).collect();
            // A displayed-skill list already holding arts (`+0x185` count,
            // `+0x186..` ids in order), so a book's ordered insert walks the
            // list and shifts the ids above it (`0x80041FE4..0x80042028`).
            // The book's own art stays out: retail lists it a second time and
            // the port keeps the list a set (issue #597), a known parting.
            let book = (11..=13).contains(&e.class).then_some(e.tier);
            for rec in records.iter_mut() {
                let count = rng.below(12) as usize;
                let mut ids: Vec<u8> = (0..count)
                    .map(|_| rng.below(0x14) as u8)
                    .filter(|&a| Some(a) != book)
                    .collect();
                ids.sort_unstable();
                ids.dedup();
                rec[0x185] = ids.len() as u8;
                rec[0x186..0x186 + ids.len()].copy_from_slice(&ids);
            }
            let target = rng.below(3);
            for (i, rec) in records.iter().enumerate() {
                cpu.mem.load(RECORDS + i as u32 * STRIDE, rec);
            }
            // A record in play has been through the aggregator.
            assert_eq!(cpu.call(AGGREGATOR, &[]), Stop::Returned);
            // The menu offers a use only when the validator takes it.
            cpu.regs.r[V0] = 0;
            let stop = cpu.call(
                VALIDATOR,
                &[u32::from(e.class), u32::from(e.tier), target, 0],
            );
            assert_eq!(stop, Stop::Returned, "validator, item {id:#04x}");
            if cpu.regs.r[V0] == 0 {
                continue;
            }
            learned.borrow_mut().clear();
            // The battle actor table, pointed at a cleared block: the field
            // leg writes no battle actor (the mode gates, `0x80040D00`).
            for m in 0..8u32 {
                cpu.mem
                    .wr32(BATTLE_ACTORS + 4 * m, BATTLE_SCRATCH + 0x400 * m);
            }
            cpu.mem.load(BATTLE_SCRATCH, &[0u8; 0x2000]);
            let stop = cpu.call(APPLIER, &[u32::from(e.class), u32::from(e.tier), target, 0]);
            assert_eq!(stop, Stop::Returned, "item {id:#04x} class {}", e.class);
            if cpu.mem.read(BATTLE_SCRATCH, 0x2000).iter().any(|&b| b != 0) {
                failures.push(format!(
                    "item {id:#04x} class {} round {round}: the field leg wrote a battle actor",
                    e.class
                ));
            }
            assert_eq!(cpu.call(AGGREGATOR, &[]), Stop::Returned);

            let mut party = Party::zeroed(3);
            for (i, rec) in records.iter().enumerate() {
                party.members[i] = CharacterRecord::parse(rec).unwrap();
            }
            world.party.roster = party;
            world.party.party_count = 3;
            world.refresh_party_ability_bits();
            // An all-party item's session fans out across the living allies.
            if e.flags & 0x20 != 0 {
                for member in 0..3u8 {
                    if world.party.roster.members[usize::from(member)]
                        .hp_mp_sp()
                        .hp_cur
                        != 0
                    {
                        world.use_item(id, member);
                    }
                }
            } else {
                let outcome = world.use_item(id, target as u8);
                // The port answers the notification with its outcome.
                let want: Vec<(u32, u32)> = match outcome {
                    ItemOutcome::ArtLearned {
                        character, art_id, ..
                    } => vec![(u32::from(character), u32::from(art_id))],
                    _ => Vec::new(),
                };
                if *learned.borrow() != want {
                    failures.push(format!(
                        "item {id:#04x} class {} tier {} round {round} target {target}: learned retail {:?} port {want:?}",
                        e.class,
                        e.tier,
                        learned.borrow()
                    ));
                }
                notified += want.len();
            }
            world.refresh_party_ability_bits();
            tried += 1;
            per_class[usize::from(e.class)] += 1;
            for i in 0..3 {
                let retail = cpu.mem.read(RECORDS + i as u32 * STRIDE, STRIDE as usize);
                let port = world.party.roster.members[i].write();
                let d = diff_offsets(&retail, &port);
                if !d.is_empty() {
                    failures.push(format!(
                        "item {id:#04x} class {} tier {} round {round} target {target} rec {i}: {d:?}",
                        e.class, e.tier
                    ));
                    break;
                }
            }
        }
    }
    assert!(notified > 50, "{notified} learned notifications");
    for class in [0, 1, 2, 6, 11, 12, 13] {
        assert!(per_class[class] > 20, "class {class}: {}", per_class[class]);
    }
    let by_item: std::collections::BTreeSet<&str> = failures.iter().map(|f| &f[..9]).collect();
    assert!(
        failures.is_empty(),
        "{tried} uses, {} differ over {} items; first per item:\n{}",
        failures.len(),
        by_item.len(),
        by_item
            .iter()
            .map(|p| failures.iter().find(|f| f.starts_with(p)).unwrap().as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
}
