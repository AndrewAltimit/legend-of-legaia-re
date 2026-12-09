//! One seed, one game: the run rules that share a whole-table planner with
//! the disc patcher deal what a disc patched with the same seed string
//! holds. Each part is patched onto an in-memory copy of the disc, re-parsed
//! off it, and compared with what a `World` on the original disc deals.
//!
//! Skips without `LEGAIA_DISC_BIN` (CLAUDE.md convention).

use legaia_disc_patch::disc::DiscPatcher;
use legaia_engine_battle::move_power::{BATTLE_ACTION_OVERLAY_PROT_ENTRY, MovePowerCatalog};
use legaia_engine_core::world::World;
use legaia_engine_core::world::run_rules::StagedRun;
use legaia_engine_minigames::prize_exchange::parse_blocks;
use legaia_engine_run_rules::rules::{Randomizer, RunRules};
use legaia_game_tables::new_game::{StartingInventory, StartingParty};
use legaia_patcher::apply;
use legaia_randomizer::drops::DropMode::Shuffle;

const SEED: &str = "RIM-0042";

fn disc() -> Option<Vec<u8>> {
    let p = std::path::PathBuf::from(std::env::var_os("LEGAIA_DISC_BIN")?);
    let d = p.is_file().then(|| std::fs::read(&p).ok()).flatten();
    if d.is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
    }
    d
}

fn world(r: RunRules) -> World {
    let mut w = World::new();
    w.run_rules.rules = r;
    w
}

fn scus(p: &DiscPatcher) -> Vec<u8> {
    p.read_named_file("SCUS_942.54").expect("SCUS")
}

fn randomizer(set: impl Fn(&mut Randomizer)) -> RunRules {
    let mut r = Randomizer::all(SEED);
    set(&mut r);
    RunRules {
        randomizer: Some(r),
        ..Default::default()
    }
}

#[test]
fn the_battle_tables_and_the_casino_match_a_patched_disc() {
    let Some(disc) = disc() else { return };
    let seed = Randomizer::all(SEED).seed_value();
    let mut p = DiscPatcher::open(disc).expect("open disc");
    let overlay = BATTLE_ACTION_OVERLAY_PROT_ENTRY as usize;
    let mut w = world(randomizer(|r| {
        r.element_affinity = true;
        r.move_power = true;
        r.casino = true;
    }));
    let before = p.read_entry(overlay).unwrap();
    w.tables.element_affinity = legaia_game_tables::element_affinity::parse(&before);
    w.tables.move_power = MovePowerCatalog::from_overlay_0898(&before);
    w.shops.prize_blocks = parse_blocks(&p.read_entry(899).unwrap()).unwrap();

    assert!(apply::randomize_element_affinity(&mut p, seed, Shuffle).unwrap() > 0);
    assert!(apply::randomize_move_powers(&mut p, seed, Shuffle).unwrap() > 0);
    assert!(apply::randomize_casino(&mut p, seed, Shuffle).unwrap() > 0);
    let after = p.read_entry(overlay).unwrap();
    let want = legaia_game_tables::element_affinity::parse(&after).unwrap();
    assert_eq!(w.run_redealt_affinity().unwrap().matrix, want.matrix);
    assert_ne!(
        want.matrix,
        w.tables.element_affinity.as_ref().unwrap().matrix
    );
    let want = MovePowerCatalog::from_overlay_0898(&after)
        .unwrap()
        .powers();
    assert_eq!(w.run_redealt_move_power().unwrap().powers(), want);
    let blocks = parse_blocks(&p.read_entry(899).unwrap()).unwrap();
    for (i, want) in blocks.iter().enumerate() {
        // Past its terminator a block holds no prize on either side.
        let list = |b: &[legaia_engine_minigames::prize_exchange::PrizeRecord]| {
            let n = b.iter().take_while(|r| r.item_id != 0).count();
            b[..n].to_vec()
        };
        let got = w.run_rules_prize_block(i).unwrap();
        assert_eq!(list(&got), list(want), "counter {i}");
    }
}

#[test]
fn the_start_rules_match_a_patched_disc() {
    let Some(disc) = disc() else { return };
    let seed = Randomizer::all(SEED).seed_value();
    let p0 = DiscPatcher::open(disc.clone()).expect("open disc");
    let retail = scus(&p0);
    let mut rules = randomizer(|r| r.starting_items = true);
    rules.randomizer.as_mut().unwrap().starting_equipment = false;
    rules.start.level = 9;
    rules.start.door_of_wind = 10;
    rules.start.all_warps = false;

    // The bag.
    let mut p = DiscPatcher::open(disc).expect("open disc");
    let opts = rules.start.seed_options(Randomizer::STARTING_ITEMS);
    apply::randomize_starting_items(&mut p, seed, &opts).unwrap();
    let report = apply::apply_starting_level(&mut p, 9).unwrap();
    let patched = scus(&p);
    let inv = StartingInventory::from_scus(&patched).unwrap();

    let mut w = World::new();
    w.tables.scus = Some(retail.clone().into());
    w.stage_run(Some(StagedRun { rules, carry: None }));
    let party = StartingParty::from_scus(&retail).unwrap();
    w.begin_new_game_seeded(Some(&party), StartingInventory::from_scus(&retail).as_ref());
    let mut got: Vec<(u8, u8)> = w.party.inventory.iter().map(|(&i, &n)| (i, n)).collect();
    let mut want = inv.items().to_vec();
    got.sort_unstable();
    want.sort_unstable();
    assert_eq!(got, want);

    // Each hero, the late joiners too, at the patched template's stats.
    let leveled = StartingParty::from_scus(&patched).unwrap();
    w.seed_party_members(&party, &[1, 2]);
    for slot in 0..3 {
        let rec = &w.party.roster.members[slot];
        let t = leveled.member(slot).unwrap();
        let s = rec.record_stats();
        assert_eq!(
            (s.hp_max, s.mp_max, s.agl, s.atk, s.udf, s.ldf, s.spd, s.int),
            (
                t.hp_max, t.mp_max, t.agl, t.atk, t.udf, t.ldf, t.spd, t.intel
            ),
            "slot {slot}"
        );
        assert_eq!(rec.level(), 9);
        assert_eq!(rec.cumulative_xp(), u32::from(report.current_xp));
        assert_eq!(rec.next_level_xp(), u32::from(report.next_threshold));
        assert_eq!(w.party.level_up_tracker.level[slot], 9);
    }
}

/// A world on the retail disc's executable with the run-wide tables a host
/// installs at boot and at each scene entry, under `rules` from a New Game.
fn run_world(retail: &[u8], rules: RunRules) -> World {
    use legaia_game_tables::equip_stats::EquipStatTable;
    let mut w = World::new();
    w.tables.scus = Some(retail.to_vec().into());
    install_disc_tables(&mut w, retail);
    w.stage_run(Some(StagedRun { rules, carry: None }));
    let party = StartingParty::from_scus(retail).unwrap();
    w.begin_new_game_seeded(Some(&party), StartingInventory::from_scus(retail).as_ref());
    assert!(EquipStatTable::from_scus(retail).is_some());
    w
}

/// The tables a host installs off the executable (`BootSession`'s live
/// catalogs, the page's disc load).
fn install_disc_tables(w: &mut World, scus: &[u8]) {
    use legaia_game_tables::equip_stats::EquipStatTable;
    w.set_spell_catalog(
        legaia_engine_battle::retail_magic::seru_magic_catalog_from_scus(scus).unwrap(),
    );
    w.install_menu_text(scus);
    let table = EquipStatTable::from_scus(scus).unwrap();
    w.set_equipment_table(legaia_engine_menus::equipment::equip_modifier_table_from_disc(&table));
    w.set_equip_stats(table);
}

/// Every spell's cost on the world (catalog, else the menu text's table).
fn world_spell_costs(w: &World) -> Vec<(u8, Option<u8>, Option<u8>)> {
    let names = w.menu.text.as_ref().and_then(|t| t.spell_names.as_ref());
    (0..=u8::MAX)
        .map(|id| {
            (
                id,
                w.tables.spell_catalog.get(id).map(|d| d.mp_cost),
                names.and_then(|n| n.mp(id)),
            )
        })
        .collect()
}

#[test]
fn the_spell_costs_match_a_patched_disc() {
    let Some(disc) = disc() else { return };
    let seed = Randomizer::all(SEED).seed_value();
    let retail = scus(&DiscPatcher::open(disc.clone()).expect("open disc"));
    let mut p = DiscPatcher::open(disc).expect("open disc");
    assert!(apply::randomize_spell_costs(&mut p, seed, Shuffle).unwrap() > 0);
    let patched = scus(&p);

    // The patched disc, retail rules: what the patcher's game plays.
    let want = world_spell_costs(&run_world(&patched, RunRules::default()));
    let mut w = run_world(&retail, randomizer(|r| r.spell_costs = true));
    assert_eq!(world_spell_costs(&w), want);
    let disc_costs = world_spell_costs(&run_world(&retail, RunRules::default()));
    assert_ne!(want, disc_costs, "the seed moved no cost");

    // A scene entry installs the disc's tables again: the run keeps its costs.
    install_disc_tables(&mut w, &retail);
    assert_eq!(world_spell_costs(&w), want);
    // A New Game under the retail rules puts the disc's back.
    w.stage_run(None);
    w.begin_new_game();
    assert_eq!(world_spell_costs(&w), disc_costs);
}

/// The equipment the world plays: each item's bonus row, its derived battle
/// modifiers and the restriction a shop reads.
fn world_gear(w: &World) -> Vec<String> {
    let t = w.tables.equip_stats.as_ref().expect("equip table");
    let info = legaia_engine_menus::equipment::DiscEquipInfo::from_disc(t);
    (0..=u8::MAX)
        .map(|id| {
            format!(
                "{id}: {:?} {:?} {:?}",
                t.bonus(id).map(|b| b.raw),
                w.tables.equipment_table.get(id),
                info.entry(id)
            )
        })
        .collect()
}

#[test]
fn the_gear_bonuses_and_owners_match_a_patched_disc() {
    let Some(disc) = disc() else { return };
    let seed = Randomizer::all(SEED).seed_value();
    let retail = scus(&DiscPatcher::open(disc.clone()).expect("open disc"));
    let mut p = DiscPatcher::open(disc).expect("open disc");
    assert!(apply::randomize_equip_bonuses(&mut p, seed, Shuffle).unwrap() > 0);
    assert!(apply::randomize_equip_masks(&mut p, seed, Shuffle).unwrap() > 0);
    let patched = scus(&p);

    let want = world_gear(&run_world(&patched, RunRules::default()));
    let rules = randomizer(|r| {
        r.equip_bonuses = true;
        r.equip_owners = true;
    });
    let mut w = run_world(&retail, rules);
    assert_eq!(world_gear(&w), want);
    let disc_gear = world_gear(&run_world(&retail, RunRules::default()));
    assert_ne!(want, disc_gear);

    // The menu runtime's restrictions follow the world's table on its tick.
    let retail_table = legaia_game_tables::equip_stats::EquipStatTable::from_scus(&retail).unwrap();
    let mut menu = legaia_engine_menu_runtime::menu_runtime::MenuRuntime::new(
        std::env::temp_dir().join("legaia-parity-gear"),
    );
    menu.install_equip_info(legaia_engine_menus::equipment::DiscEquipInfo::from_disc(
        &retail_table,
    ));
    let _ = menu.tick(&mut w, Default::default());
    let dealt = legaia_engine_menus::equipment::DiscEquipInfo::from_disc(
        w.tables.equip_stats.as_ref().unwrap(),
    );
    let info = menu.equip_info.as_ref().unwrap();
    assert!((0..=u8::MAX).all(|id| info.entry(id) == dealt.entry(id)));

    // A scene entry's install keeps the redeal; a retail New Game ends it.
    install_disc_tables(&mut w, &retail);
    assert_eq!(world_gear(&w), want);
    w.stage_run(None);
    w.begin_new_game();
    assert_eq!(world_gear(&w), disc_gear);
    let _ = menu.tick(&mut w, Default::default());
    let info = menu.equip_info.as_ref().unwrap();
    let disc_info = legaia_engine_menus::equipment::DiscEquipInfo::from_disc(&retail_table);
    assert!((0..=u8::MAX).all(|id| info.entry(id) == disc_info.entry(id)));
}

#[test]
fn the_weapon_specialty_matches_a_patched_disc() {
    use legaia_actor_formats::battle_char_assembly::swing_command_costs;
    use legaia_actor_formats::battle_data_pack;
    let Some(disc) = disc() else { return };
    let seed = Randomizer::all(SEED).seed_value();
    let p0 = DiscPatcher::open(disc.clone()).expect("open disc");
    let mut p = DiscPatcher::open(disc).expect("open disc");
    let report = apply::randomize_weapon_specialty(&mut p, seed).unwrap();
    assert!(report.weapons_changed > 0);
    let w = run_world(&scus(&p0), randomizer(|r| r.weapon_specialty = true));
    let mut compared = 0;
    let mut moved = 0;
    for (slot, player) in legaia_patcher::weapon_specialty::PLAYERS.iter().enumerate() {
        let retail = p0.read_entry(player.entry).unwrap();
        let patched = p.read_entry(player.entry).unwrap();
        let rpack = battle_data_pack::detect(&retail).unwrap();
        let ppack = battle_data_pack::detect(&patched).unwrap();
        // Each weapon the file carries, equipped in the section that holds it.
        let mut section = 0usize;
        for rec in &rpack.records {
            if rec.id == 0 {
                section += 1;
                continue;
            }
            if !(2..=4).contains(&section) {
                continue;
            }
            let id = rec.id as u8;
            let mut equipped = [0u8; 5];
            equipped[section] = id;
            let disc_costs = swing_command_costs(&retail, &rpack, &equipped).unwrap();
            let want = swing_command_costs(&patched, &ppack, &equipped).unwrap();
            let i = section - 2;
            let got = disc_costs[i].map(|c| w.run_arm_cost(slot, id).unwrap_or(c));
            assert_eq!(got, want[i], "{} weapon {id:#04x}", player.name);
            compared += 1;
            moved += usize::from(want[i] != disc_costs[i]);
        }
    }
    assert!(
        compared > 0 && moved > 0,
        "{compared} weapons, {moved} moved"
    );
    assert_eq!(
        report.weapons_skipped_fit, 0,
        "a weapon the patcher could not rewrite"
    );
}
