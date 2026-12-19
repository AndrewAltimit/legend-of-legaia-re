//! Disc-gated: no randomizer pool or table writer treats a Ra-Seru stage
//! (Meta, Terra, Ozma; `legaia_game_tables::ra_seru`) as a weapon or an item.
//!
//! The stages are named item ids whose equipment rows carry the weapon slot
//! type, so every list built from names or from that type picks them up unless
//! it asks. Each test states what the unfiltered list would have held first,
//! so it cannot pass on a disc without stages.

use legaia_disc_patch::disc::DiscPatcher;
use legaia_game_tables::equip_stats::{EquipSlot, EquipStatTable};
use legaia_game_tables::item_names::ItemNameTable;
use legaia_game_tables::ra_seru::is_stage;
use legaia_patcher::{apply, items, unused};
use legaia_randomizer::drops::DropMode;

fn load_disc() -> Option<Vec<u8>> {
    let p = std::path::PathBuf::from(std::env::var_os("LEGAIA_DISC_BIN")?);
    let disc = p.is_file().then(|| std::fs::read(&p).ok()).flatten();
    if disc.is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
    }
    disc
}

fn scus(p: &DiscPatcher) -> Vec<u8> {
    p.read_named_file("SCUS_942.54").expect("SCUS")
}

/// The stages on the disc: 24 named ids, all equipment of the weapon class,
/// none carrying the `+7` bit the Genesis Tree set carries, all priced 0.
#[test]
fn the_disc_files_the_stages_as_named_weapon_class_rows() {
    let Some(disc) = load_disc() else { return };
    let p = DiscPatcher::open(disc).expect("open");
    let scus = scus(&p);
    let names = ItemNameTable::from_scus(&scus).unwrap();
    let equip = EquipStatTable::from_scus(&scus).unwrap();
    let stages: Vec<u8> = (0..=255).filter(|&id| is_stage(id)).collect();
    assert_eq!(stages.len(), 24);
    for &id in &stages {
        let name = names.name(id).expect("a stage is named");
        let word = ["Meta", "Terra", "Ozma"]
            [usize::from(legaia_game_tables::ra_seru::stage_owner(id).unwrap())];
        assert!(name.contains(word), "{id:#04x} is {name}");
        let b = equip.bonus(id).expect("an equipment row");
        assert_eq!(b.slot(), EquipSlot::Weapon);
        assert!(
            !b.is_ra_seru(),
            "{name}: the bit marks the Genesis Tree set"
        );
        assert_eq!(
            legaia_game_tables::item_names::item_price(&scus, id),
            Some(0)
        );
    }
    assert_eq!(names.name(0x1A), Some("Vahn Fist"));
    assert!(!equip.is_ra_seru_stage(0x1A));
    assert!(equip.is_ra_seru_stage(0x12), "Terra's blank retail slot");
}

/// Nothing retail hands out is a stage, and no pool adds one.
#[test]
fn no_pool_and_no_retail_source_holds_a_stage() {
    let Some(disc) = load_disc() else { return };
    let p = DiscPatcher::open(disc).expect("open");
    let scus = scus(&p);
    let names = ItemNameTable::from_scus(&scus).unwrap();
    let named = (1..=255u8).filter(|&id| names.pool_name(id).is_some());
    assert_eq!(
        named.filter(|&id| is_stage(id)).count(),
        24,
        "by name alone"
    );

    let mut pool = items::valid_item_pool(&scus).unwrap();
    unused::extend_pool(&mut pool, unused::UNUSED_ITEM_IDS);
    unused::extend_pool(
        &mut pool,
        legaia_delilas_challenge::custom_items::CUSTOM_ITEM_IDS,
    );
    assert!(
        pool.len() > 200 && pool.contains(&0x12),
        "custom items stay"
    );
    let mut sources: Vec<(&str, Vec<u8>)> = vec![
        ("drop / steal / chest pool", pool),
        (
            "shop pool",
            legaia_patcher::item_price::sellable_pool(&scus).unwrap(),
        ),
        (
            "bonus equipment drop",
            legaia_patcher::equipment::equipment_ids(&scus).unwrap(),
        ),
        (
            "starting items",
            legaia_patcher::starting_items::STARTING_ITEM_POOL.to_vec(),
        ),
    ];
    sources.push((
        "retail drops",
        apply::current_drops(&p)
            .unwrap()
            .iter()
            .map(|d| d.item)
            .collect(),
    ));
    sources.push((
        "retail steals",
        apply::current_steals(&p)
            .unwrap()
            .iter()
            .map(|d| d.item)
            .collect(),
    ));
    sources.push((
        "retail chests",
        apply::current_chests(&p)
            .unwrap()
            .iter()
            .map(|c| c.item)
            .collect(),
    ));
    sources.push((
        "retail shops",
        apply::current_shops(&p)
            .unwrap()
            .iter()
            .flat_map(|s| s.items.clone())
            .collect(),
    ));
    let casino = apply::current_casino(&p).unwrap().expect("casino table");
    sources.push((
        "casino",
        casino
            .blocks
            .iter()
            .flatten()
            .map(|r| r.item_id as u8)
            .collect(),
    ));
    for (what, ids) in sources {
        assert!(!ids.is_empty(), "{what}");
        let bad: Vec<u8> = ids.into_iter().filter(|&id| is_stage(id)).collect();
        assert!(bad.is_empty(), "{what} holds {bad:02x?}");
    }
}

/// `random` drops, steals and chests over the pool hand out no stage, with no
/// keep-static list to hide behind. The same seeds over the named ids alone
/// do, which is what shipped discs carried.
#[test]
fn random_fills_hand_out_no_stage() {
    let Some(disc) = load_disc() else { return };
    let base = DiscPatcher::open(disc.clone()).expect("open");
    let scus = scus(&base);
    let pool = items::valid_item_pool(&scus).unwrap();
    let names = ItemNameTable::from_scus(&scus).unwrap();
    let unfiltered: Vec<u8> = (1..=255)
        .filter(|&id| names.pool_name(id).is_some())
        .collect();
    let stages_after = |pool: &[u8]| {
        let mut p = DiscPatcher::open(disc.clone()).unwrap();
        let none = std::collections::BTreeSet::new();
        apply::randomize_drops(&mut p, pool, 7, DropMode::Random).unwrap();
        apply::randomize_steals(&mut p, pool, 7, DropMode::Random).unwrap();
        apply::randomize_chests(&mut p, pool, 7, DropMode::Random, &none).unwrap();
        let count = |v: Vec<u8>| v.into_iter().filter(|&id| is_stage(id)).count();
        [
            count(
                apply::current_drops(&p)
                    .unwrap()
                    .iter()
                    .map(|d| d.item)
                    .collect(),
            ),
            count(
                apply::current_steals(&p)
                    .unwrap()
                    .iter()
                    .map(|d| d.item)
                    .collect(),
            ),
            count(
                apply::current_chests(&p)
                    .unwrap()
                    .iter()
                    .map(|c| c.item)
                    .collect(),
            ),
        ]
    };
    let before = stages_after(&unfiltered);
    eprintln!("[ran] stages by name alone (drops, steals, chests): {before:?}");
    assert!(before.iter().all(|&n| n > 0), "{before:?}");
    assert_eq!(stages_after(&pool), [0, 0, 0]);

    // The default keep-static list already held the stages back from chests,
    // so a seed's chests do not move.
    let keep = items::default_static_chest_items(&scus);
    let chests = |pool: &[u8]| {
        let mut p = DiscPatcher::open(disc.clone()).unwrap();
        apply::randomize_chests(&mut p, pool, 7, DropMode::Random, &keep).unwrap();
        p.into_image()
    };
    assert!(chests(&pool) == chests(&unfiltered));
}

/// The stat and owner shuffles leave every stage's row as retail has it, and
/// each character keeps as many real weapons as retail gives them.
#[test]
fn the_equipment_shuffles_leave_the_stages_alone() {
    let Some(disc) = load_disc() else { return };
    let mut p = DiscPatcher::open(disc).expect("open");
    let before = EquipStatTable::from_scus(&scus(&p)).unwrap();
    for mode in [DropMode::Shuffle, DropMode::Random] {
        assert!(apply::randomize_equip_bonuses(&mut p, 11, mode).unwrap() > 0);
        assert!(apply::randomize_equip_masks(&mut p, 11, mode).unwrap() > 0);
        let after = EquipStatTable::from_scus(&scus(&p)).unwrap();
        let weapons = |t: &EquipStatTable, ch: u8| {
            (1..=255u8)
                .filter(|&id| !t.is_ra_seru_stage(id))
                .filter_map(|id| t.bonus(id))
                .filter(|b| b.slot() == EquipSlot::Weapon && b.equips_party_slot(ch))
                .count()
        };
        for id in (0..=255).filter(|&id| before.is_ra_seru_stage(id)) {
            assert_eq!(before.bonus(id), after.bonus(id), "{id:#04x} {mode:?}");
        }
        for id in (0..=255).filter(|&id| !after.is_ra_seru_stage(id)) {
            if let Some(b) = after.bonus(id).filter(|b| b.slot() == EquipSlot::Weapon) {
                assert!(b.attack() > 0, "{id:#04x} was dealt an empty row");
            }
        }
        if mode == DropMode::Shuffle {
            for ch in 0..3 {
                let (a, b) = (weapons(&before, ch), weapons(&after, ch));
                // One id pair shares a row (`0x52` and the Astral Sword).
                assert!(a.abs_diff(b) <= 1, "character {ch}: {a} -> {b} weapons");
            }
        }
    }
}

/// An owner edit naming a stage is refused; the same list's ordinary weapon is
/// still applied.
#[test]
fn an_owner_edit_cannot_reassign_a_stage() {
    let Some(disc) = load_disc() else { return };
    let mut p = DiscPatcher::open(disc).expect("open");
    let before = EquipStatTable::from_scus(&scus(&p)).unwrap();
    let mut edits = apply::parse_edit_lists("", "0x01=any,0x63=any").unwrap();
    edits.skip_model_transplant = true;
    let rep = apply::apply_equipment_edits(&mut p, &edits).unwrap();
    assert_eq!(rep.owners_ra_seru, [0x01]);
    assert_eq!(rep.owners_changed, 1);
    let after = EquipStatTable::from_scus(&scus(&p)).unwrap();
    assert_eq!(after.bonus(0x01), before.bonus(0x01));
    assert_eq!(after.bonus(0x63).unwrap().equip_mask() & 7, 7);
}

/// The steal table ends at `0x80077998`, where the Rot limb ranges start. A
/// steal pass over them dealt their bytes out as stages and wrote items into
/// them: it must leave them byte for byte, and hand out no stage.
#[test]
fn a_steal_pass_stops_at_the_end_of_the_table() {
    use legaia_game_tables::item_names::file_offset_for_va;
    let Some(disc) = load_disc() else { return };
    const ROT_LIMBS: u32 = 0x8007_7998;
    let retail = scus(&DiscPatcher::open(disc.clone()).expect("open"));
    let at = file_offset_for_va(&retail, ROT_LIMBS).unwrap();
    let limbs = retail[at..at + 15].to_vec();
    assert!(limbs.iter().any(|&b| is_stage(b)), "they read as stages");
    let pool = items::valid_item_pool(&retail).unwrap();
    for mode in [DropMode::Shuffle, DropMode::Random] {
        let mut p = DiscPatcher::open(disc.clone()).expect("open");
        let (_, rep) = apply::randomize_steals(&mut p, &pool, 3, mode).unwrap();
        assert!(rep.items_changed > 0);
        assert_eq!(scus(&p)[at..at + 15], limbs, "{mode:?}");
        for s in apply::current_steals(&p).unwrap() {
            assert!(!is_stage(s.item), "{mode:?}: monster {}", s.monster_id);
        }
    }
}

/// The story's own writes (field op `0x3B`, `[3B, char << 4 | byte, item]`):
/// the three heroes' stages advance together, each on its own Ra-Seru byte,
/// and no scene's script holds a write of a stage onto a weapon byte.
#[test]
fn the_scripts_write_stages_only_on_the_ra_seru_byte() {
    use legaia_game_tables::ra_seru::{ra_seru_byte, stage_owner, weapon_byte};
    use legaia_scene_formats::{man_section, scene_asset_table};
    const MAN: u8 = 3;
    let Some(disc) = load_disc() else { return };
    let p = DiscPatcher::open(disc).expect("open");
    let op = |ch: u8, byte: usize| [0x3B, ch << 4 | byte as u8];
    let own: Vec<[u8; 2]> = (0..3).map(|ch| op(ch, ra_seru_byte(ch))).collect();
    let mut advances = Vec::new();
    for idx in 0..p.entry_count() {
        let entry = p.read_entry(idx).unwrap();
        let Some(man) = scene_asset_table::detect(&entry)
            .and_then(|t| t.descriptor_index(MAN).map(|i| t.used()[i]))
            .filter(|m| m.size != 0 && m.data_offset != 0)
            .and_then(|m| {
                let body = entry.get(m.data_offset as usize..)?;
                let (d, _) = psx_lzs::decompress_tracked(body, m.size as usize).ok()?;
                man_section::parse(&d).is_ok().then_some(d)
            })
        else {
            continue;
        };
        for w in man.windows(3) {
            if let Some(ch) = stage_owner(w[2]) {
                assert_ne!(w[..2], op(ch, weapon_byte(ch)), "entry {idx}: {w:02x?}");
            }
        }
        for w in man.windows(9) {
            let stage = |ch: usize| {
                (w[ch * 3..ch * 3 + 2] == own[ch] && stage_owner(w[ch * 3 + 2]) == Some(ch as u8))
                    .then_some(w[ch * 3 + 2])
            };
            if let (Some(a), Some(b), Some(c)) = (stage(0), stage(1), stage(2)) {
                advances.push((idx, [a, b, c]));
            }
        }
    }
    eprintln!("[ran] (PROT entry, stages) the three advance to: {advances:02x?}");
    assert!(advances.len() >= 6, "{advances:02x?}");
}

/// Fury Bloom sits on the blank id `0x52`: with the custom items in, Vahn Fist
/// is the retail weapon it was, byte for byte, and nothing retail hands out
/// names the id the item took.
#[test]
fn fury_bloom_leaves_vahn_fist_a_weapon() {
    use legaia_delilas_challenge::custom_items::{CUSTOM_ITEM_IDS, FURY_ITEM_ID};
    use legaia_game_tables::item_names::{file_offset_for_va, item_price};
    let Some(disc) = load_disc() else { return };
    let mut p = DiscPatcher::open(disc).expect("open");
    let record = |s: &[u8]| {
        let at = file_offset_for_va(s, 0x8007_4368 + 0x1A * 12).unwrap();
        s[at..at + 12].to_vec()
    };
    let retail = scus(&p);
    assert_eq!(
        ItemNameTable::from_scus(&retail)
            .unwrap()
            .name(FURY_ITEM_ID),
        None
    );
    let drops = apply::current_drops(&p).unwrap();
    let steals = apply::current_steals(&p).unwrap();
    let chests = apply::current_chests(&p).unwrap();
    let shops = apply::current_shops(&p).unwrap();
    let casino = apply::current_casino(&p).unwrap().expect("casino table");
    assert!(drops.iter().all(|d| d.item != FURY_ITEM_ID));
    assert!(steals.iter().all(|d| d.item != FURY_ITEM_ID));
    assert!(chests.iter().all(|d| d.item != FURY_ITEM_ID));
    assert!(shops.iter().all(|s| !s.items.contains(&FURY_ITEM_ID)));
    assert!(
        casino
            .blocks
            .iter()
            .flatten()
            .all(|r| r.item_id as u8 != FURY_ITEM_ID)
    );

    assert!(apply::inject_custom_item_set(&mut p).unwrap());
    let patched = scus(&p);
    assert_eq!(record(&patched), record(&retail));
    let names = ItemNameTable::from_scus(&patched).unwrap();
    assert_eq!(names.name(0x1A), Some("Vahn Fist"));
    assert_eq!(names.name(FURY_ITEM_ID), Some("Fury Bloom"));
    assert_eq!(item_price(&patched, 0x1A), Some(500));
    let t = EquipStatTable::from_scus(&patched).unwrap();
    let fist = t.bonus(0x1A).expect("still equipment");
    assert_eq!(fist.slot(), EquipSlot::Weapon);
    assert_eq!(fist.attack(), 11);
    assert!(fist.equips_party_slot(0));
    // The Astral Sword keeps the equipment row the blank slot shared with it.
    assert_eq!(
        t.bonus(0xBA),
        EquipStatTable::from_scus(&retail).unwrap().bonus(0xBA)
    );
    for &id in CUSTOM_ITEM_IDS {
        assert_eq!(t.bonus(id), None, "{id:#04x} is no equipment");
        assert!(!t.is_ra_seru_stage(id), "{id:#04x} is an item now");
    }
}

/// An image an older patcher made carries Fury Bloom on Vahn Fist's id and
/// gives that id as the course reward. Patching it again gives exactly the
/// image a fresh patch makes.
#[test]
fn an_older_image_gets_vahn_fist_back() {
    use legaia_delilas_challenge::custom_items::{
        FURY_ITEM_ID, GRANT_REGION_CAPACITY, GRANT_VA, LEGACY_FURY_ITEM_ID,
    };
    use legaia_game_tables::item_names::file_offset_for_va;
    let Some(disc) = load_disc() else { return };
    let retail = scus(&DiscPatcher::open(disc.clone()).expect("open"));
    let mut p = DiscPatcher::open(disc).expect("open");
    assert!(apply::inject_custom_items(&mut p).unwrap());
    let fresh = scus(&p);
    // Lay the old layout over it: the item's record on 0x1A, the blank slot
    // retail's, and the grant's `addiu a0, zero, id` naming 0x1A.
    let rec = |id: u8| file_offset_for_va(&fresh, 0x8007_4368 + u32::from(id) * 12).unwrap();
    let (new, old) = (rec(FURY_ITEM_ID), rec(LEGACY_FURY_ITEM_ID));
    let grant = file_offset_for_va(&fresh, GRANT_VA).unwrap();
    let give = 0x2404_0000 | u32::from(FURY_ITEM_ID);
    let at = (grant..grant + GRANT_REGION_CAPACITY)
        .step_by(4)
        .find(|&o| fresh[o..o + 4] == give.to_le_bytes())
        .expect("the grant gives Fury Bloom");
    for (off, bytes) in [
        (old, fresh[new..new + 12].to_vec()),
        (new, retail[new..new + 12].to_vec()),
        (
            at,
            (0x2404_0000 | u32::from(LEGACY_FURY_ITEM_ID))
                .to_le_bytes()
                .to_vec(),
        ),
    ] {
        p.patch_named_file("SCUS_942.54", off as u64, &bytes)
            .unwrap();
    }
    let names = ItemNameTable::from_scus(&scus(&p)).unwrap();
    assert_eq!(names.name(0x1A), Some("Fury Bloom"), "the old layout");
    assert!(apply::inject_custom_items(&mut p).unwrap(), "it changes");
    assert!(scus(&p) == fresh);
    assert!(!apply::inject_custom_items(&mut p).unwrap(), "once");
}

/// `ra_seru::TREE_SCENES` against the disc: the script of the n-th Genesis Tree
/// writes the stages `stages_after_trees(n)` names, and the three last stages
/// are written only on the late visits outside that run.
#[test]
fn each_genesis_tree_writes_the_stages_of_its_place_in_the_story() {
    use legaia_game_tables::ra_seru::{TREE_SCENES, ra_seru_byte, stages_after_trees};
    use legaia_prot::cdname::{RAW_TOC_INDEX_OFFSET, block_range_for_name};
    use legaia_scene_formats::scene_asset_table;
    let Some(disc) = load_disc() else { return };
    let p = DiscPatcher::open(disc).expect("open");
    let map = p.cdname().expect("CDNAME");
    // A scene's scripts: its bundle's MAN, and the entries themselves, since a
    // streamed MAN (Mt. Rikuroa's) is stored as it is.
    let scripts = |name: &str| -> Vec<Vec<u8>> {
        let (lo, hi) = block_range_for_name(&map, name).expect("a scene block");
        let mut out = Vec::new();
        for idx in lo - RAW_TOC_INDEX_OFFSET..hi - RAW_TOC_INDEX_OFFSET {
            let entry = p.read_entry(idx as usize).unwrap();
            let man = scene_asset_table::detect(&entry)
                .and_then(|t| t.descriptor_index(3).map(|i| t.used()[i]))
                .filter(|m| m.size != 0 && m.data_offset != 0)
                .and_then(|m| {
                    let body = entry.get(m.data_offset as usize..)?;
                    Some(psx_lzs::decompress_tracked(body, m.size as usize).ok()?.0)
                });
            out.extend(man);
            out.push(entry);
        }
        out
    };
    let op = |ch: usize, id: u8| [0x3B, (ch << 4 | ra_seru_byte(ch as u8)) as u8, id];
    let writes =
        |s: &[Vec<u8>], ch: usize, id: u8| s.iter().any(|b| b.windows(3).any(|w| w == op(ch, id)));
    for (i, name) in TREE_SCENES.iter().enumerate() {
        let s = scripts(name);
        for (ch, id) in stages_after_trees(i as u8 + 1).into_iter().enumerate() {
            assert!(
                id == 0 || writes(&s, ch, id),
                "{name} does not write {id:#04x}"
            );
        }
    }
    for (name, ch, id) in [("korb3", 0, 0x09), ("rikuroa", 1, 0x11), ("vozz", 2, 0x19)] {
        assert!(writes(&scripts(name), ch, id), "{name}: {id:#04x}");
    }
}
