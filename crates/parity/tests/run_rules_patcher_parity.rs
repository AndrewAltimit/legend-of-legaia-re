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
