use super::*;
use legaia_engine_battle::encounter::EncounterRoll;
use legaia_engine_battle::monster_catalog::{
    FormationDef, FormationSlot, MonsterCatalog, MonsterDef,
};
use legaia_engine_run_rules::rules::{
    CarrySet, Difficulty, Ironman, NgPlus, Randomizer, RunMode, RunRules,
};

// ---------------------------------------------------------------------------
// Run rules (`world::run_rules`): every reader is the identity under the
// retail rules, a preset moves exactly its knobs, New Game+ carries what it
// was told to, ironman marks the run on a wipe, the randomizer is a pure
// function of its seed, and the save block round-trips (and is absent under
// retail rules).
// ---------------------------------------------------------------------------

fn one_member_world() -> World {
    let mut w = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: 1,
            ..Default::default()
        },
        ..World::default()
    };
    w.actors[0].battle.hp = 100;
    w
}

fn slime_catalog() -> MonsterCatalog {
    let mut cat = MonsterCatalog::new();
    let mut def = MonsterDef::new(7, "Slime", 10, 5);
    def.exp = 40;
    def.gold = 100;
    cat.insert(def);
    cat
}

fn rules(d: Difficulty) -> RunRules {
    RunRules {
        difficulty: d,
        ..Default::default()
    }
}

#[test]
fn retail_rules_leave_every_reader_alone() {
    let mut w = one_member_world();
    w.toggles.exp_rate_permille = 1500;
    w.toggles.enemy_stat_permille = 2000;
    w.toggles.enemy_attack_permille = 3000;
    assert!(w.run_rules.rules.is_retail());
    assert_eq!(w.run_exp_permille(), 1500);
    assert_eq!(w.run_enemy_stat_permille(73), 2000);
    assert_eq!(w.run_enemy_attack_permille(), 3000);
    assert_eq!(w.run_scale_gold(123), 123);
    assert_eq!(w.run_scale_price(777), 777);
    assert_eq!(w.run_scale_heal(200), 200);
    assert_eq!(w.run_scale_ap(32), 32);
    assert!(!w.run_smart_monsters() && !w.run_no_escape() && w.run_battle_items_allowed());
    assert_eq!(w.run_encounter_rate_permille(), 1000);
    assert_eq!(
        w.run_rules_save_block(Vec::new()),
        None,
        "a retail run writes no block"
    );
    assert_eq!(w.run_rules_summary(), None);
    let roll = EncounterRoll {
        formation_id: 3,
        row_index: 3,
        roll_q8: 0,
    };
    assert_eq!(w.run_rules_substitute_roll(roll), roll);
    assert_eq!(w.run_rules_give_item(0x40), 0x40);
}

#[test]
fn difficulty_presets_apply_and_clear() {
    let payout = |d: Difficulty| {
        let mut w = one_member_world();
        w.run_rules.rules = rules(d);
        let f = FormationDef::new(1000, vec![FormationSlot::new(7)]);
        let r = w.apply_battle_loot(&f, &slime_catalog());
        (r.xp, r.gold)
    };
    let normal = payout(Difficulty::Normal);
    let easy = payout(Difficulty::Easy);
    let nightmare = payout(Difficulty::Nightmare);
    assert!(
        easy.0 > normal.0 && easy.1 > normal.1,
        "{easy:?} vs {normal:?}"
    );
    assert!(nightmare.0 < normal.0 && nightmare.1 < normal.1);

    let mut w = one_member_world();
    w.run_rules.rules = rules(Difficulty::Hard);
    assert_eq!(w.run_enemy_stat_permille(30), 1350);
    assert!(w.run_smart_monsters());
    assert_eq!(w.run_scale_price(1000), 1250);
    w.run_rules.rules = rules(Difficulty::Nightmare);
    assert!(w.run_no_escape());
    assert_eq!(w.run_scale_ap(32), 24);
    // A New Game with nothing staged clears the rules.
    w.begin_new_game();
    assert!(w.run_rules.rules.is_retail());
    assert_eq!(w.run_scale_price(1000), 1000);
}

/// A cold start's random stream is the same every time, so the clock keeps two
/// ironman runs apart: one id for both would erase the first run's saves when
/// the second one's party fell.
#[test]
fn two_cold_ironman_runs_have_ids_of_their_own() {
    let id = |clock: u64| {
        let mut w = one_member_world();
        w.run_rules.run_entropy = clock;
        w.stage_run(Some(crate::world::run_rules::StagedRun {
            rules: RunRules {
                ironman: Some(Ironman { hardcore: false }),
                ..Default::default()
            },
            carry: None,
        }));
        w.begin_new_game_seeded(None, None);
        w.ironman_run_id()
    };
    let ids = [1_766_640_000_000, 1_766_640_000_001, 1_766_640_000_002].map(id);
    assert!(ids[0] != ids[1] && ids[1] != ids[2] && ids[0] != ids[2]);
    assert!(ids.iter().all(|&i| i != 0));
}

#[test]
fn staged_rules_take_over_at_new_game_and_round_trip_the_save_block() {
    let mut w = one_member_world();
    let r = RunRules {
        mode: RunMode::Story,
        difficulty: Difficulty::Hard,
        ironman: Some(Ironman { hardcore: true }),
        randomizer: Some(Randomizer::all("legaia")),
        ng_plus: None,
        custom: None,
        party: Default::default(),
        start: Default::default(),
    };
    w.stage_run(Some(crate::world::run_rules::StagedRun {
        rules: r.clone(),
        carry: None,
    }));
    w.begin_new_game_seeded(None, None);
    assert_eq!(w.run_rules.rules, r);
    assert_ne!(w.ironman_run_id(), 0, "an ironman run gets an id");
    assert!(
        !w.run_battle_items_allowed(),
        "hardcore refuses battle items"
    );
    let block = w
        .run_rules_save_block(Vec::new())
        .expect("a ruled run writes a block");
    let id = w.ironman_run_id();
    let mut back = one_member_world();
    back.run_rules_load_block(Some(&block));
    assert_eq!(back.run_rules.rules, r);
    assert_eq!(back.ironman_run_id(), id);
    back.run_rules_load_block(None);
    assert!(
        back.run_rules.rules.is_retail(),
        "a save without the block is retail"
    );
}

#[test]
fn ironman_marks_the_run_on_a_wipe_and_owes_autosaves() {
    let mut w = one_member_world();
    assert!(!w.run_rules_party_fell(), "no ironman, nothing to erase");
    assert_eq!(w.take_ironman_erase(), None);
    w.run_rules.rules.ironman = Some(Ironman::default());
    w.run_rules.run_id = 99;
    w.set_active_scene_label("town01");
    assert!(w.take_run_autosave());
    assert!(!w.take_run_autosave(), "taken once");
    assert!(w.run_rules_party_fell());
    assert_eq!(w.take_ironman_erase(), Some(99));
    assert_eq!(w.take_ironman_erase(), None);
}

#[test]
fn ng_plus_carries_the_chosen_parts() {
    // A "cleared" save: Vahn at level 40 with gear and a bag, rich.
    let mut src = one_member_world();
    let mut rec = legaia_save::CharacterRecord::zeroed();
    let mut h = rec.hp_mp_sp();
    h.hp_max = 2000;
    h.hp_cur = 2000;
    rec.set_hp_mp_sp(h);
    rec.raw[0x130] = 40;
    rec.raw[0x198] = 0x05; // a weapon
    src.party.roster.members = vec![rec];
    src.party.money = 50_000;
    let _ = src.party.inventory.add(0x77, 9);
    let snap = src.ng_plus_snapshot();

    let start = |carry: CarrySet| {
        let mut w = one_member_world();
        let mut vahn = legaia_save::CharacterRecord::zeroed();
        let mut h = vahn.hp_mp_sp();
        h.hp_max = 180;
        h.hp_cur = 180;
        vahn.set_hp_mp_sp(h);
        vahn.raw[0x130] = 1;
        w.stage_run(Some(crate::world::run_rules::StagedRun {
            rules: RunRules {
                ng_plus: Some(NgPlus { cycle: 1, carry }),
                ..Default::default()
            },
            carry: Some(snap.clone()),
        }));
        w.begin_new_game();
        w.party.roster.members = vec![vahn];
        w.finish_run_new_game();
        w
    };
    let all = start(CarrySet::default());
    assert_eq!(all.party.roster.members[0].level(), 40);
    assert_eq!(all.party.roster.members[0].equipment().slots[2], 0x05);
    assert_eq!(all.party.money, 50_000);
    assert_eq!(all.party.inventory.get(&0x77).copied(), Some(9));
    assert_eq!(all.run_rules.rules.ng_plus_cycle(), 1);
    let none = start(CarrySet {
        levels: false,
        equipment: false,
        items: false,
        seru: false,
        arts: false,
        gold: false,
        cards: false,
    });
    assert_eq!(none.party.roster.members[0].level(), 1);
    assert_eq!(none.party.roster.members[0].equipment().slots[2], 0);
    assert_eq!(none.party.money, NEW_GAME_STARTING_GOLD);
    assert_eq!(none.party.inventory.get(&0x77).copied(), None);
    // New Game+ scales enemies up, bosses more.
    let mut w = start(CarrySet::default());
    w.party.level_up_tracker.level[0] = 40;
    assert!(w.run_enemy_stat_permille(73) > w.run_enemy_stat_permille(30));
    assert!(w.run_enemy_stat_permille(30) > 1000);
    assert_eq!(w.run_enemy_stat_permille(79), 1000, "Tetsu is pinned");
}

#[test]
fn the_randomizer_is_a_function_of_its_seed() {
    let world_with = |seed: &str| {
        let mut w = one_member_world();
        w.run_rules.rules.randomizer = Some(Randomizer::all(seed));
        w.active_scene_label = "map01".into();
        let mut cat = MonsterCatalog::new();
        for id in [30u16, 31, 32, 33, 10] {
            let mut d = MonsterDef::new(id, "M", 100, 10);
            d.drop_item = Some(0x77);
            cat.insert(d);
        }
        w.tables.monster_catalog = cat;
        w.tables.formation_table.insert(FormationDef::new(
            1,
            vec![FormationSlot::new(30), FormationSlot::new(30)],
        ));
        w.tables.formation_table.insert(FormationDef::new(
            2,
            vec![
                FormationSlot::new(31),
                FormationSlot::new(32),
                FormationSlot::new(33),
            ],
        ));
        // The Gimard fight: never redrawn, never a donor.
        w.tables
            .formation_table
            .insert(FormationDef::new(3, vec![FormationSlot::new(10)]));
        w
    };
    let draw = |seed: &str| {
        let mut w = world_with(seed);
        let mut seats = Vec::new();
        for f in [1u16, 2, 3] {
            let r = w.run_rules_substitute_roll(EncounterRoll {
                formation_id: f,
                row_index: f as usize,
                roll_q8: 0,
            });
            seats.push(
                w.tables
                    .formation_table
                    .formation(r.formation_id)
                    .unwrap()
                    .slots
                    .iter()
                    .map(|s| s.monster_id)
                    .collect::<Vec<_>>(),
            );
        }
        let f = FormationDef::new(1, vec![FormationSlot::new(30)]);
        w.run_rules_prepare_battle(&f);
        let hp = w.tables.monster_catalog.get(30).unwrap().hp;
        w.run_rules_end_battle();
        assert_eq!(
            w.tables.monster_catalog.get(30).unwrap().hp,
            100,
            "restored"
        );
        (seats, hp)
    };
    let a = draw("alpha");
    assert_eq!(a, draw("alpha"), "same seed, same run");
    assert_eq!(
        a.0[2],
        vec![10],
        "the protected boss formation is untouched"
    );
    for seats in &a.0[..2] {
        assert!(seats.iter().all(|id| *id != 10), "Gimard never donates");
    }
    assert!((80..=125).contains(&a.1), "stats stay in the band: {}", a.1);
    let others: Vec<_> = ["b", "c", "d", "e", "f"].iter().map(|s| draw(s)).collect();
    assert!(
        others.iter().any(|o| *o != a),
        "another seed is another run"
    );
}

#[test]
fn a_custom_run_at_hards_enemy_stats_raises_run_hard() {
    use legaia_engine_run_rules::rules::Knobs;
    let pack = {
        let mut files = legaia_expansion_format::PackFiles::new();
        files.insert(
            "pack.toml".into(),
            b"id = \"t\"\nname = \"T\"\nversion = \"1.0.0\"\n".to_vec(),
        );
        std::sync::Arc::new(
            legaia_expansion_format::ExpansionPack::from_files(&files).expect("pack parses"),
        )
    };
    let flag = |stats: u16| {
        let mut w = one_member_world();
        w.expansion.pack = Some(pack.clone());
        w.run_rules.rules = RunRules {
            difficulty: Difficulty::Custom,
            custom: Some(Knobs {
                enemy_stat_permille: stats,
                ..Knobs::RETAIL
            }),
            ..Default::default()
        };
        w.sync_run_pack_flags();
        w.expansion.quests.progress.flags.is_set("run.hard")
    };
    assert!(flag(1350), "Hard's x1.35");
    assert!(!flag(1300));
}

/// The run's AP amounts read over the session tweaks, under the difficulty's
/// AP scale; at the original's rules the tweaks stand alone.
#[test]
fn the_runs_ap_amounts_read_over_the_tweaks() {
    let mut w = one_member_world();
    assert_eq!((w.run_spirit_ap(), w.run_damage_ap()), (32, 100));
    w.toggles.spirit_ap = 64;
    w.toggles.damage_ap = 50;
    assert_eq!((w.run_spirit_ap(), w.run_damage_ap()), (64, 50));
    w.run_rules.rules = rules(Difficulty::Nightmare);
    w.run_rules.rules.party.spirit_ap = Some(40);
    w.run_rules.rules.party.damage_ap = Some(-20);
    assert_eq!(
        (w.run_spirit_ap(), w.run_damage_ap()),
        (30, -20),
        "x0.75 on a gain, a drain passes through"
    );
    assert_eq!(w.run_scale_art_hit(0x11, 500), 500);
    w.run_rules.rules.party.arts_power_permille = 1500;
    assert_eq!(w.run_scale_art_hit(0x11, 500), 750);
    assert_eq!(w.run_scale_art_hit(0x11, 9000), 9999, "the damage cap");
    assert_eq!(w.run_scale_art_hit(0x10, 500), 500, "a plain swing");
    assert_eq!(w.run_scale_art_hit(0x11, 0), 0);
}

/// The start rules add to the New Game's bag and open the warps, and a Boss
/// Rush, which supplies its own party, ignores them.
#[test]
fn the_start_rules_seed_the_bag_and_the_warps() {
    use legaia_randomizer::starting::{DOOR_OF_WIND_ID, SPEED_CHAIN_ID, STARTING_ITEM_POOL};
    let inv = legaia_game_tables::new_game::StartingInventory::from_items(vec![(0x77, 5)]);
    let start = |r: RunRules| {
        let mut w = one_member_world();
        w.stage_run(Some(crate::world::run_rules::StagedRun {
            rules: r,
            carry: None,
        }));
        w.begin_new_game_seeded(None, Some(&inv));
        w
    };
    let mut r = RunRules::default();
    let bag =
        |w: &World| -> Vec<(u8, u8)> { w.party.inventory.iter().map(|(&i, &n)| (i, n)).collect() };
    let w = start(r.clone());
    assert_eq!(bag(&w), [(0x77, 5)]);
    let warps = |w: &World| -> Vec<u8> {
        let bank = w.flags.system_flags.iter().copied();
        bank.chain([0; 8]).skip(4).take(4).collect()
    };
    assert_eq!(warps(&w), [0; 4]);
    r.start.door_of_wind = 10;
    r.start.speed_chain = 2;
    r.start.all_warps = true;
    let w = start(r.clone());
    assert_eq!(
        bag(&w),
        [(0x77, 5), (DOOR_OF_WIND_ID, 10), (SPEED_CHAIN_ID, 2)]
    );
    assert_eq!(warps(&w), [0x7F, 0xF7, 0xFF, 0xF8]);
    // The randomizer's bag stands in for the Healing Leaves, not the extras.
    let mut z = Randomizer::all("legaia");
    z.starting_items = true;
    r.randomizer = Some(z);
    let w = start(r.clone());
    let got = bag(&w);
    assert_eq!(got.len(), 7);
    assert!(
        got.iter()
            .all(|(id, _)| { STARTING_ITEM_POOL.contains(id) || *id == SPEED_CHAIN_ID })
    );
    assert_eq!(got, bag(&start(r.clone())), "a function of the seed");
    r.mode = RunMode::BossRush;
    assert_eq!(bag(&start(r)), [(0x77, 5)]);
}
