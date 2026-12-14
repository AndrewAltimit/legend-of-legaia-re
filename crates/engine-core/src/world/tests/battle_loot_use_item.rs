use super::*;
use legaia_engine_mode::mode::SceneMode;

#[test]
fn apply_battle_loot_never_drops_when_rate_zero() {
    use legaia_engine_battle::monster_catalog::{
        FormationDef, FormationSlot, MonsterCatalog, MonsterDef,
    };
    let mut cat = MonsterCatalog::new();
    let mut def = MonsterDef::new(7, "Slime", 10, 5);
    def.drop_item = Some(0x42);
    def.drop_chance_pct = 0;
    cat.insert(def);
    let formation = FormationDef::new(1000, vec![FormationSlot::new(7)]);
    let mut world = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: 1,
            ..Default::default()
        },
        ..World::default()
    };
    world.actors[0].battle.hp = 100;
    let rewards = world.apply_battle_loot(&formation, &cat);
    assert!(rewards.drops.is_empty());
    assert!(!world.party.inventory.contains_key(&0x42));
}

#[test]
fn apply_battle_xp_scales_three_quarters_and_ceils() {
    let mut world = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: 3,
            ..Default::default()
        },
        ..World::default()
    };
    world.actors[0].battle.hp = 100;
    world.actors[1].battle.hp = 100;
    world.actors[2].battle.hp = 100;
    // FUN_8004E568: 101 summed -> *3/4 = 101 - (101>>2 = 25) = 76, then
    // ceil(76 / 3 alive) = 26 each (floor would give 25). Below the 50 L2
    // threshold, so it just accumulates.
    let _ = world.apply_battle_xp(101);
    assert_eq!(world.party.level_up_tracker.xp[0], 26);
    assert_eq!(world.party.level_up_tracker.xp[1], 26);
    assert_eq!(world.party.level_up_tracker.xp[2], 26);
}

/// The PAL rule set: the whole EXP sum is split (no quarter cut), a lone
/// enemy's gold is halved once, and a monster installs its record's stats.
#[test]
fn the_pal_rules_pay_whole_spoils_and_install_raw_stats() {
    use crate::world::RegionRules;
    use legaia_engine_battle::monster_catalog::{
        FormationDef, FormationSlot, MonsterCatalog, MonsterDef,
    };
    assert_eq!(RegionRules::for_disc(None), RegionRules::default());
    assert_eq!(
        RegionRules::for_disc(Some(legaia_prot::DiscVersion::Usa)),
        RegionRules::default()
    );
    for v in legaia_prot::DiscVersion::ALL {
        assert_eq!(
            RegionRules::for_disc(Some(v)) == RegionRules::PAL,
            v.is_pal(),
            "{v:?}"
        );
    }

    let spoils = |rules: RegionRules| {
        let mut cat = MonsterCatalog::new();
        let mut def = MonsterDef::new(7, "Slime", 10, 5);
        def.exp = 101;
        def.gold = 60;
        cat.insert(def);
        let formation = FormationDef::new(1000, vec![FormationSlot::new(7)]);
        let mut world = World {
            party: legaia_engine_menus::party_state::PartyState {
                party_count: 1,
                ..Default::default()
            },
            ..World::default()
        };
        world.toggles.region_rules = rules;
        world.actors[0].battle.hp = 100;
        let rewards = world.apply_battle_loot(&formation, &cat);
        (rewards.gold, world.party.level_up_tracker.xp[0])
    };
    // NA: 60 -> 30 -> 15 gold, 101 - 25 = 76 EXP. PAL: 30 gold, 101 EXP.
    assert_eq!(spoils(RegionRules::default()), (15, 76));
    assert_eq!(spoils(RegionRules::PAL), (30, 101));

    let mut def = MonsterDef::new(7, "Slime", 10, 5);
    def.raw_stats = [10, 100, 50, 40, 80, 20];
    assert_eq!(RegionRules::PAL.installed_stats(&def, true), def.raw_stats);
    assert_eq!(RegionRules::PAL.installed_stats(&def, false), def.raw_stats);
    assert_eq!(
        RegionRules::default().installed_stats(&def, true),
        def.installed_stats(true)
    );
    assert_ne!(def.installed_stats(true), def.raw_stats);
    // A synthetic def (no record behind it) keeps its built fields.
    let bare = MonsterDef::new(7, "Slime", 10, 5);
    assert_eq!(
        RegionRules::PAL.installed_stats(&bare, true),
        bare.installed_stats(true)
    );
}

#[test]
fn level_up_banner_countdown_clears() {
    let mut world = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: 1,
            ..Default::default()
        },
        ..World::default()
    };
    world.actors[0].battle.hp = 100;
    world.apply_battle_xp(161); // 3/4-scaled to 121 >= the 121 L2 threshold
    assert!(world.party.current_level_up_banner.is_some());
    for _ in 0..=legaia_engine_battle::levelup::LevelUpBanner::DEFAULT_FRAMES {
        world.tick();
    }
    assert!(
        world.party.current_level_up_banner.is_none(),
        "level-up banner should have cleared"
    );
}

#[test]
fn no_level_up_banner_when_xp_insufficient() {
    let mut world = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: 1,
            ..Default::default()
        },
        ..World::default()
    };
    world.actors[0].battle.hp = 100;
    world.apply_battle_xp(160); // 3/4-scaled to 120 < 121 (L2 threshold)
    assert!(world.party.current_level_up_banner.is_none());
}

#[test]
fn art_strike_applier_pushes_apply_art_strike_event() {
    // Drive `BattleHostImpl::apply_art_strike` from a synthetic
    // ArtStrikeInfo and assert the world's pending_battle_events grows
    // by one ApplyArtStrike with the resolved damage.
    use legaia_art::Character;
    use legaia_art::power::PowerByte;
    use legaia_art::queue::ActionConstant;
    use legaia_art::record::EnemyEffect;
    use legaia_engine_battle_vm::battle_action::{ArtStrikeInfo, BattleActionHost};

    let mut world = World::new();
    world.battle.set_battle_attack(0, 64);
    world.battle.set_battle_defense(3, 10);
    let info = ArtStrikeInfo {
        strike_index: 0,
        anim_byte: 0x10,
        actor_slot: 0,
        target_slot: 3,
        character: Character::Vahn,
        art: ActionConstant::Art1B,
        power: Some(PowerByte::from_byte(0x1A)), // UDF × 28
        dmg_timing: Some(0x10),
        enemy_effect: EnemyEffect::Toxic,
        hit_cue: None,
    };
    let mut host = BattleHostImpl { world: &mut world };
    host.apply_art_strike(info);

    // Two events: the strike itself, and the learn-on-use insert the host
    // runs per accepted art (retail `FUN_801EFBFC`) - Art1B is above the
    // default innate cap and the party has not performed it before.
    assert_eq!(world.pending_battle_events.len(), 2);
    assert!(matches!(
        world.pending_battle_events[1],
        BattleEvent::TacticalArtLearned { char_id: 0, .. }
    ));
    match &world.pending_battle_events[0] {
        BattleEvent::ApplyArtStrike {
            actor_slot,
            target_slot,
            strike_index,
            outcome,
        } => {
            assert_eq!(*actor_slot, 0);
            assert_eq!(*target_slot, 3);
            assert_eq!(*strike_index, 0);
            assert_eq!(outcome.damage, Some(102));
            assert_eq!(outcome.enemy_effect, EnemyEffect::Toxic);
        }
        other => panic!("unexpected event: {:?}", other.summary()),
    }
}

#[test]
fn art_strike_split_defense_picks_udf_or_ldf() {
    // With a (UDF=5, LDF=50) split on slot 3, a UDF-targeted strike
    // hits 5 def → high damage; LDF-targeted hits 50 def → low.
    use legaia_art::Character;
    use legaia_art::power::PowerByte;
    use legaia_art::queue::ActionConstant;
    use legaia_art::record::EnemyEffect;
    use legaia_engine_battle_vm::battle_action::{ArtStrikeInfo, BattleActionHost};

    let mut world = World::new();
    world.battle.set_battle_attack(0, 64);
    world.battle.set_battle_defense_split(3, Some((5, 50)));

    let mk = |power: PowerByte| ArtStrikeInfo {
        strike_index: 0,
        anim_byte: 0x10,
        actor_slot: 0,
        target_slot: 3,
        character: Character::Vahn,
        art: ActionConstant::Art1B,
        power: Some(power),
        dmg_timing: Some(0x10),
        enemy_effect: EnemyEffect::None,
        hit_cue: None,
    };
    // 0x1A = UDF × 28 → (64 * 28)/16 - 5 = 112 - 5 = 107.
    let mut host = BattleHostImpl { world: &mut world };
    host.apply_art_strike(mk(PowerByte::from_byte(0x1A)));
    // 0x1F = LDF × 28 → (64 * 28)/16 - 50 = 112 - 50 = 62.
    host.apply_art_strike(mk(PowerByte::from_byte(0x1F)));
    let events = world.drain_battle_events();
    let mut udf_dmg = None;
    let mut ldf_dmg = None;
    for e in events {
        if let BattleEvent::ApplyArtStrike { outcome, .. } = e
            && let Some(t) = outcome.power_target
        {
            match t {
                legaia_art::power::PowerTarget::Udf => udf_dmg = outcome.damage,
                legaia_art::power::PowerTarget::Ldf => ldf_dmg = outcome.damage,
            }
        }
    }
    assert_eq!(udf_dmg, Some(107));
    assert_eq!(ldf_dmg, Some(62));
}

#[test]
fn fold_battle_event_apply_art_strike_subtracts_hp_and_records_status() {
    use legaia_art::power::{PowerByte, PowerTarget};
    use legaia_art::queue::{ActionConstant, Character};
    use legaia_art::record::EnemyEffect;
    use legaia_engine_battle_vm::battle_action::ArtStrikeInfo;

    let mut world = World::new();
    world.party.party_count = 4;
    for slot in 0..4 {
        world.actors[slot].active = true;
        world.actors[slot].battle.hp = 200;
        world.actors[slot].battle.max_hp = 200;
    }
    world.battle.set_battle_attack(0, 64);
    world.battle.set_battle_defense(3, 5);

    let info = ArtStrikeInfo {
        strike_index: 0,
        anim_byte: 0x10,
        actor_slot: 0,
        target_slot: 3,
        character: Character::Vahn,
        art: ActionConstant::Art1B,
        power: Some(PowerByte::from_byte(0x1A)), // UDF × 28
        dmg_timing: Some(0x10),
        enemy_effect: EnemyEffect::Toxic,
        hit_cue: None,
    };
    let mut host = BattleHostImpl { world: &mut world };
    host.apply_art_strike(info);
    let events = world.drain_battle_events();
    // The strike, then the learn-on-use insert the host runs for it.
    assert_eq!(events.len(), 2);
    for e in &events {
        let r = world.fold_battle_event(e);
        if matches!(e, BattleEvent::TacticalArtLearned { .. }) {
            continue;
        }
        // 64 * 28 / 16 - 5 = 107 damage. Target slot 3 starts at 200,
        // ends at 93.
        assert_eq!(r, Some((3, 93)));
    }
    assert_eq!(world.actors[3].battle.hp, 93);
    // Toxic status was folded into pending_status.
    assert_eq!(
        world.actors[3].pending_status,
        Some(legaia_art::record::EnemyEffect::Toxic)
    );
    // PowerTarget enum is needed only to satisfy the import linter
    // when the assertions don't otherwise reference it.
    let _ = PowerTarget::Udf;
}

#[test]
fn fold_battle_event_surfaces_art_strike_sound_cues() {
    use legaia_engine_battle::art_strike::{ArtStrikeOutcome, ScheduledCue};

    let mut world = World::new();
    world.party.party_count = 4;
    for slot in 0..4 {
        world.actors[slot].active = true;
        world.actors[slot].battle.hp = 200;
        world.actors[slot].battle.max_hp = 200;
    }

    // An art strike whose outcome carries a sound cue (0x1A, frame 16) and a
    // hit-effect-only visual cue (0x4C) - only the sound cue should surface.
    let outcome = ArtStrikeOutcome {
        damage: Some(40),
        enemy_effect: legaia_art::record::EnemyEffect::None,
        cues: vec![
            ScheduledCue {
                timing_frames: 16,
                kind: 0x1A,
            },
            ScheduledCue {
                timing_frames: 8,
                kind: 0x4C,
            },
        ],
        alt_range: false,
        power_target: Some(legaia_art::power::PowerTarget::Udf),
    };
    let event = BattleEvent::ApplyArtStrike {
        actor_slot: 0,
        target_slot: 3,
        strike_index: 0,
        outcome,
    };

    assert!(world.drain_battle_sfx_cues().is_empty(), "starts empty");
    world.fold_battle_event(&event);

    let cues = world.drain_battle_sfx_cues();
    assert_eq!(
        cues.len(),
        1,
        "only the sound cue (0x1A) surfaces, not 0x4C"
    );
    assert_eq!(cues[0].kind, 0x1A);
    assert_eq!(cues[0].timing_frames, 16);
    assert_eq!(cues[0].actor_slot, 0);
    assert_eq!(cues[0].target_slot, 3);
    // Drained once.
    assert!(world.drain_battle_sfx_cues().is_empty());
}

#[test]
fn fold_battle_event_other_variants_dont_modify_state() {
    let mut world = World::new();
    world.party.party_count = 1;
    world.actors[0].active = true;
    world.actors[0].battle.hp = 100;
    let r = world.fold_battle_event(&BattleEvent::CameraBounds);
    assert_eq!(r, None);
    assert_eq!(world.actors[0].battle.hp, 100);
}

/// The party cast trigger (`FUN_801DBF9C`) at the host seam: a non-Seru id
/// (`< 0x25`) stages nothing and requests nothing; a Seru id writes the summon
/// sub-route + the `0x12` effect byte and arms the stager, which requests the
/// creature spawn on the caster when the module reaches its seat arm.
#[test]
fn spell_anim_trigger_stages_the_summon_route_and_the_stager_requests_the_spawn() {
    use crate::world::vm_hosts::BattleHostImpl;
    let mut world = World::new();
    world.party.party_count = 1;
    world.actors[0].active = true;

    {
        let mut host = BattleHostImpl { world: &mut world };
        host.spell_anim_trigger(0, 0x20);
    }
    assert_ne!(
        world.actors[0].battle.sub_route, 9,
        "no summon route below 0x25"
    );
    assert_eq!(world.actors[0].battle.params[1], 0xFF, "stream terminated");
    assert!(world.casting.summon_stager.is_none());
    assert!(!world.summon_stager_tick(), "nothing armed: not busy");
    assert!(world.take_pending_summon_spawn().is_none());

    // Gimard (0x81): the summon arm.
    world.actors[0].move_state.world_x = 11;
    world.actors[0].move_state.world_y = 22;
    world.actors[0].move_state.world_z = 33;
    {
        let mut host = BattleHostImpl { world: &mut world };
        host.spell_anim_trigger(0, 0x81);
    }
    // `params[0]` is `+0x1DF`, so the three bytes land at `params[1..=3]`;
    // `+0x1E0` is both the stream byte and the sub-route the band tests.
    assert_eq!(world.actors[0].battle.sub_route, 9, "+0x1E0 = 9");
    assert_eq!(world.actors[0].battle.params[1], 9, "+0x1E0 = 9");
    assert_eq!(world.actors[0].battle.params[2], 0x12, "+0x1E1 = 0x12");
    assert_eq!(world.actors[0].battle.params[3], 0xFF, "+0x1E2 = 0xFF");
    assert!(
        world.casting.summon_stager.is_some(),
        "the stager is armed, not run"
    );
    assert!(
        world.take_pending_summon_spawn().is_none(),
        "no spawn before the stager ticks"
    );
    // The stager is busy from its phase-0 tick (0x34 entry); the creature
    // is seated on the caster once PROT 0903 reaches
    // its seat arm (`jal 0x801F19EC` in arm 3), not on that first tick.
    assert!(world.summon_stager_tick(), "busy from the first tick");
    assert!(
        world.take_pending_summon_spawn().is_none(),
        "no seat before the module's seat arm"
    );
    let mut req = None;
    for _ in 0..2000 {
        world.summon_stager_tick();
        req = world.take_pending_summon_spawn();
        if req.is_some() {
            break;
        }
    }
    assert!(world.casting.module_phase >= 3, "seated in arm 3");
    assert_eq!(
        req,
        Some((
            0x81,
            [11, 22, 33 - crate::world::battle::SUMMON_SPAWN_BEHIND]
        ))
    );
    // Taken once.
    assert!(world.take_pending_summon_spawn().is_none());
}

#[test]
fn use_item_heals_hp_clamped_to_max() {
    let mut world = World::new();
    world.party.party_count = 1;
    world.actors[0].battle.max_hp = 200;
    world.actors[0].battle.hp = 50;
    world.set_item_catalog(full_test_catalog());
    // Item id 1 is the small heal in the vanilla catalog.
    let outcome = world.use_item(1, 0);
    assert!(matches!(
        outcome,
        legaia_engine_menus::items::ItemOutcome::HealedHp { .. }
    ));
    // HP raised but clamped at max.
    assert!(world.actors[0].battle.hp > 50);
    assert!(world.actors[0].battle.hp <= 200);
}

#[test]
fn use_item_heal_all_fills_to_max() {
    let mut world = World::new();
    world.party.party_count = 1;
    world.actors[0].battle.max_hp = 300;
    world.actors[0].battle.hp = 100;
    world.set_item_catalog(full_test_catalog());
    // Find the HealAll entry (id 4 in the vanilla catalog - Healing Globe).
    let outcome = world.use_item(4, 0);
    assert!(matches!(
        outcome,
        legaia_engine_menus::items::ItemOutcome::HealedHp { .. }
    ));
    assert_eq!(world.actors[0].battle.hp, 300);
}

#[test]
fn use_item_unknown_id_returns_no_effect() {
    let mut world = World::new();
    world.party.party_count = 1;
    world.set_item_catalog(full_test_catalog());
    let outcome = world.use_item(99, 0);
    assert!(matches!(
        outcome,
        legaia_engine_menus::items::ItemOutcome::NoEffect
    ));
}

#[test]
fn use_item_revive_writes_hp_after() {
    let mut world = World::new();
    world.party.party_count = 1;
    world.actors[0].battle.max_hp = 400;
    world.actors[0].battle.hp = 0; // dead
    world.set_item_catalog(full_test_catalog());
    // Resurrection Leaf is id 0x0C (50% revive).
    let outcome = world.use_item(0x0C, 0);
    assert!(matches!(
        outcome,
        legaia_engine_menus::items::ItemOutcome::Revived { .. }
    ));
    // 50% of 400 = 200.
    assert_eq!(world.actors[0].battle.hp, 200);
}

#[test]
fn use_item_hp_max_boost_raises_record_and_live_actor() {
    let mut party = legaia_save::Party::zeroed(1);
    let mut hms = party.members[0].hp_mp_sp();
    hms.hp_cur = 50;
    hms.hp_max = 100;
    party.members[0].set_hp_mp_sp(hms);
    let mut world = World::new();
    world.load_party(party);
    world.set_item_catalog(full_test_catalog());
    // Vital Tonic (0x0F): HpMax +10 - the outcome the old kernel dropped.
    let outcome = world.use_item(0x0F, 0);
    assert!(matches!(
        outcome,
        legaia_engine_menus::items::ItemOutcome::StatRaised { .. }
    ));
    // Persistent record raised, current HP refilled by the gained amount.
    let rec_hms = world.party.roster.members[0].hp_mp_sp();
    assert_eq!(rec_hms.hp_max, 110);
    assert_eq!(rec_hms.hp_cur, 60);
    // Live battle actor raised too.
    assert_eq!(world.actors[0].battle.max_hp, 110);
    assert_eq!(world.actors[0].battle.hp, 60);
}

#[test]
fn use_item_attack_boost_raises_persistent_record_and_live_stat() {
    let mut party = legaia_save::Party::zeroed(1);
    let mut ls = party.members[0].live_stats();
    ls.atk = 20;
    party.members[0].set_live_stats(ls);
    let mut world = World::new();
    world.load_party(party);
    world.battle.set_battle_attack(0, 20);
    world.set_item_catalog(full_test_catalog());
    // Power Tonic (0x0E): Attack +1.
    let outcome = world.use_item(0x0E, 0);
    assert!(matches!(
        outcome,
        legaia_engine_menus::items::ItemOutcome::StatRaised { .. }
    ));
    assert_eq!(
        world.party.roster.members[0].live_stats().atk,
        21,
        "persistent attack raised"
    );
    // Re-derived live battle stat reflects it.
    assert_eq!(world.battle.attack[0], 21);
}

#[test]
fn use_item_stat_boost_caps_at_cap_constant() {
    let mut party = legaia_save::Party::zeroed(1);
    let mut rs = party.members[0].record_stats();
    rs.cap_constant = 100;
    party.members[0].set_record_stats(rs);
    let mut ls = party.members[0].live_stats();
    ls.atk = 99;
    party.members[0].set_live_stats(ls);
    let mut world = World::new();
    world.load_party(party);
    world.battle.set_battle_attack(0, 99);
    // A custom big-boost item to exercise the cap.
    let mut cat = legaia_engine_menus::items::ItemCatalog::new();
    cat.insert(legaia_engine_menus::items::ItemEntry {
        id: 0x50,
        name: "Mega Tonic",
        effect: legaia_engine_menus::items::ItemEffect::StatBoost {
            target: legaia_engine_menus::items::StatBoostTarget::Attack,
            delta: 50,
        },
        usable_in_battle: false,
        usable_in_field: true,
    });
    world.set_item_catalog(cat);
    world.use_item(0x50, 0);
    assert_eq!(
        world.party.roster.members[0].live_stats().atk,
        100,
        "capped at the per-stat cap constant"
    );
}

#[test]
fn use_item_fury_boost_extends_ap_gauge_and_reverts_at_battle_end() {
    let mut world = World::new();
    // Seed a Fury Boost catalog entry directly (the disc seeder installs the
    // same `ActionGauge` marker; this exercises the apply path without a disc).
    world
        .tables
        .item_catalog
        .insert(legaia_engine_menus::items::ItemEntry {
            id: 0x81,
            name: "Fury Boost",
            effect: legaia_engine_menus::items::ItemEffect::ActionGauge,
            usable_in_battle: true,
            usable_in_field: false,
        });
    world.battle.ap_gauges[0] = legaia_engine_battle::ap_gauge::ApGauge::with_base(10);
    world.battle.ap_gauges[0].current_ap = 6; // mid-turn, some AP already spent

    // Fury Boost extends the gauge by the retail ×7/5 ratio: base 10 -> 14, and
    // the live gauge gains the +4 delta immediately.
    let out = world.use_item(0x81, 0);
    assert_eq!(
        out,
        legaia_engine_menus::items::ItemOutcome::ActionGaugeExtended
    );
    assert_eq!(world.battle.ap_gauges[0].base_ap, 14);
    assert_eq!(world.battle.ap_gauges[0].current_ap, 10);
    assert_eq!(world.battle.fury_boost[0], Some(4));

    // The boost survives a turn reset (it's "for one battle").
    world.battle.ap_gauges[0].reset_for_turn();
    assert_eq!(world.battle.ap_gauges[0].base_ap, 14);
    assert_eq!(world.battle.ap_gauges[0].current_ap, 14);

    // Idempotent within the battle: a second Fury Boost does not compound.
    assert_eq!(
        world.use_item(0x81, 0),
        legaia_engine_menus::items::ItemOutcome::ActionGaugeExtended
    );
    assert_eq!(world.battle.ap_gauges[0].base_ap, 14);
    assert_eq!(world.battle.fury_boost[0], Some(4));

    // Battle end reverts the extension and clears the flag.
    world.finish_battle();
    assert_eq!(world.battle.ap_gauges[0].base_ap, 10);
    assert_eq!(world.battle.fury_boost[0], None);
    assert_eq!(world.actors[0].battle.spirit_shield, 0);
}

/// Fury Boost reaches the gauge the arts entry actually spends: it raises the
/// actor's `+0x1F9` byte, and the round boundary (`FUN_801D88CC` loop A)
/// restores the live `+0x154` gauge - the arts command pool - to
/// `base * 7 / 5 + 8` instead of `base`.
#[test]
fn fury_boost_extends_the_live_arts_gauge_at_the_round_boundary() {
    let mut world = World::new();
    world
        .tables
        .item_catalog
        .insert(legaia_engine_menus::items::ItemEntry {
            id: 0x81,
            name: "Fury Boost",
            effect: legaia_engine_menus::items::ItemEffect::ActionGauge,
            usable_in_battle: true,
            usable_in_field: false,
        });
    world.party.party_count = 1;
    world.actors[0].battle.agl_base = 150;
    world.actors[0].battle.agl = 150;
    // A plain attack this round: the boundary would restore `base`.
    world.actors[0].battle.action_category = 3;
    world.use_item(0x81, 0);
    assert_eq!(world.actors[0].battle.spirit_shield, 1);
    crate::battle_round::BattleRound::boundary(&mut world);
    assert_eq!(world.actors[0].battle.agl, 150 * 7 / 5 + 8);
}

#[test]
fn use_item_fury_boost_on_non_party_slot_is_noop() {
    let mut world = World::new();
    world
        .tables
        .item_catalog
        .insert(legaia_engine_menus::items::ItemEntry {
            id: 0x81,
            name: "Fury Boost",
            effect: legaia_engine_menus::items::ItemEffect::ActionGauge,
            usable_in_battle: true,
            usable_in_field: false,
        });
    // Slot 3+ is not a party AP-gauge slot (gauges are 0..=2).
    assert_eq!(
        world.use_item(0x81, 5),
        legaia_engine_menus::items::ItemOutcome::NoEffect
    );
}

#[test]
fn use_item_cure_clears_status() {
    use legaia_art::record::EnemyEffect;
    let mut world = World::new();
    world.party.party_count = 1;
    world.actors[0].battle.max_hp = 100;
    world.actors[0].battle.hp = 50;
    // Apply a Toxic status, then cure it via CureAll.
    world
        .battle
        .status_effects
        .apply_from_enemy_effect(0, EnemyEffect::Toxic);
    assert!(world.battle.status_effects.is_afflicted(0));
    world.set_item_catalog(full_test_catalog());
    // Antidote Flower is id 0x09 (CureAll).
    let outcome = world.use_item(0x09, 0);
    assert!(matches!(
        outcome,
        legaia_engine_menus::items::ItemOutcome::CuredAll
    ));
    assert!(!world.battle.status_effects.is_afflicted(0));
}

#[test]
fn fold_battle_event_clamps_to_zero_hp() {
    use legaia_art::power::PowerByte;
    use legaia_art::queue::{ActionConstant, Character};
    use legaia_art::record::EnemyEffect;
    use legaia_engine_battle_vm::battle_action::ArtStrikeInfo;

    let mut world = World::new();
    world.party.party_count = 4;
    world.actors[3].active = true;
    world.actors[3].battle.hp = 30;
    world.actors[3].battle.max_hp = 30;
    world.battle.set_battle_attack(0, 64);
    world.battle.set_battle_defense(3, 0);

    let info = ArtStrikeInfo {
        strike_index: 0,
        anim_byte: 0x10,
        actor_slot: 0,
        target_slot: 3,
        character: Character::Vahn,
        art: ActionConstant::Art1B,
        power: Some(PowerByte::from_byte(0x1A)), // huge damage vs 30 HP
        dmg_timing: None,
        enemy_effect: EnemyEffect::None,
        hit_cue: None,
    };
    let mut host = BattleHostImpl { world: &mut world };
    host.apply_art_strike(info);
    let events = world.drain_battle_events();
    for e in &events {
        world.fold_battle_event(e);
    }
    // saturating_sub clamps to 0 instead of wrapping.
    assert_eq!(world.actors[3].battle.hp, 0);
}

#[test]
fn fold_battle_event_pushes_status_into_tracker() {
    use legaia_art::power::PowerByte;
    use legaia_art::queue::{ActionConstant, Character};
    use legaia_art::record::EnemyEffect;
    use legaia_engine_battle_vm::battle_action::ArtStrikeInfo;
    use legaia_engine_battle_vm::status_effects::StatusKind;

    let mut world = World::new();
    world.party.party_count = 4;
    world.actors[3].active = true;
    world.actors[3].battle.hp = 100;
    world.actors[3].battle.max_hp = 100;
    world.battle.set_battle_attack(0, 64);
    world.battle.set_battle_defense(3, 10);
    let info = ArtStrikeInfo {
        strike_index: 0,
        anim_byte: 0x10,
        actor_slot: 0,
        target_slot: 3,
        character: Character::Vahn,
        art: ActionConstant::Art1B,
        power: Some(PowerByte::from_byte(0x1A)),
        dmg_timing: None,
        enemy_effect: EnemyEffect::Toxic,
        hit_cue: None,
    };
    let mut host = BattleHostImpl { world: &mut world };
    host.apply_art_strike(info);
    let events = world.drain_battle_events();
    for e in &events {
        world.fold_battle_event(e);
    }
    assert!(world.battle.status_effects.has(3, StatusKind::Toxic));
}

#[test]
fn tick_status_effects_drains_hp() {
    use legaia_engine_battle_vm::status_effects::StatusKind;
    let mut world = World::new();
    world.actors[0].battle.hp = 100;
    world.actors[0].battle.max_hp = 160;
    world.battle.status_effects.apply(0, StatusKind::Toxic);
    world.tick_status_effects();
    // Toxic drains max_hp / 16 = 160 / 16 = 10 (FUN_801E752C).
    assert_eq!(world.actors[0].battle.hp, 90);
}

/// Issue #616: the round-open Venom tick throws its numeral over the
/// poisoned body, as retail's ticker files each non-zero drain on the
/// damage-number ring (`FUN_801E752C`, `0x801E76CC..0x801E7754`). A drain of
/// `0` (a max HP under 32) pushes nothing.
#[test]
fn a_venom_tick_throws_its_damage_numeral() {
    use legaia_engine_battle_vm::status_effects::StatusKind;
    let mut world = World::new();
    world.actors[0].battle.hp = 100;
    world.actors[0].battle.max_hp = 160;
    world.actors[1].battle.hp = 10;
    world.actors[1].battle.max_hp = 16;
    world.battle.status_effects.apply(0, StatusKind::Venom);
    world.battle.status_effects.apply(1, StatusKind::Venom);
    world.tick_status_effects();
    assert_eq!(world.actors[0].battle.hp, 95, "160 >> 5");
    assert_eq!(world.actors[1].battle.hp, 10, "16 >> 5 is 0");
    let fx = world.drain_battle_hit_fx();
    assert_eq!(fx.len(), 1, "{fx:?}");
    assert_eq!((fx[0].target_slot, fx[0].amount), (0, 5));
    assert!(!fx[0].is_heal && !fx[0].is_crit);
    assert_eq!(world.battle_ctx.readout_pushes, 1);
    assert_eq!(world.battle_ctx.cast_readout_cursor, 1);
}

/// Life Grail (record `+0xF8 & 0x20`) restores at the round-open tick. Retail
/// throws no numeral: the ticker's ring push is the drain's alone, and the
/// applier call that follows (`0x801E77A8`) pushes nothing, so the HP figure
/// rolls up on its readout word. The heal-numeral enhancement (off by
/// default) throws the heal-coloured `200` when turned on; `pin_retail`
/// silences it.
#[test]
fn a_life_grail_tick_numeral_follows_the_heal_numeral_knob() {
    let fx = |numerals: bool, retail: bool| {
        let mut world = life_grail_world();
        world.toggles.heal_numerals = numerals;
        if retail {
            world.toggles.pin_retail();
        }
        world.tick_status_effects();
        assert_eq!(world.actors[0].battle.hp, 300, "the 200 HP After restore");
        assert_eq!(world.battle_ctx.readout_pushes, 0, "never a ring push");
        world.drain_battle_hit_fx()
    };
    assert!(fx(false, false).is_empty(), "off by default, as retail");
    let on = fx(true, false);
    assert_eq!(on.len(), 1, "{on:?}");
    assert_eq!(
        (on[0].target_slot, on[0].amount, on[0].is_heal),
        (0, 200, true)
    );
    assert!(fx(true, true).is_empty(), "retail throws no numeral");
}

fn life_grail_world() -> World {
    let mut world = World::new();
    world.load_party(legaia_save::Party::zeroed(1));
    world.party.party_count = 1;
    let mut bits = [0u8; legaia_save::ABILITY_BITS_LEN];
    bits[4..8].copy_from_slice(&0x20u32.to_le_bytes());
    world.party.roster.members[0].set_ability_bits(bits);
    world.actors[0].battle.hp = 100;
    world.actors[0].battle.max_hp = 1000;
    world
}

#[test]
fn reset_party_ap_refills_all_three_gauges() {
    let mut world = World::new();
    for g in world.battle.ap_gauges.iter_mut() {
        g.try_spend(3);
    }
    world.battle.reset_party_ap();
    for g in world.battle.ap_gauges.iter() {
        assert_eq!(g.current_ap, g.base_ap);
        assert!(!g.spirit_charged);
    }
}

#[test]
fn item_catalog_setter_replaces() {
    let mut world = World::new();
    assert!(world.tables.item_catalog.is_empty());
    world.set_item_catalog(full_test_catalog());
    assert!(!world.tables.item_catalog.is_empty());
}

// --- lane B3: field-menu heals land on the roster record --------------------

/// A three-member roster with `hp/hp_max` and `mp/mp_max` seeded, projected
/// onto the party actors via `load_party`.
fn rostered_world() -> World {
    let mut party = legaia_save::Party::zeroed(3);
    for member in &mut party.members {
        let mut hms = member.hp_mp_sp();
        hms.hp_cur = 50;
        hms.hp_max = 100;
        hms.mp_cur = 5;
        hms.mp_max = 30;
        member.set_hp_mp_sp(hms);
    }
    let mut world = World::new();
    world.load_party(party);
    world.set_item_catalog(full_test_catalog());
    world
}

/// Out of battle the roster record at `0x80084708 + n*0x414` is the
/// persistent truth (the field menu re-reads it), so a field heal must land
/// there - not only on the `BattleActor` projection.
#[test]
fn field_heal_lands_on_the_roster_record() {
    let mut world = rostered_world();
    assert_ne!(world.mode, SceneMode::Battle);
    let outcome = world.use_item(0x01, 1); // Heal { amount: 100 }
    assert!(matches!(
        outcome,
        legaia_engine_menus::items::ItemOutcome::HealedHp { .. }
    ));
    let hms = world.party.roster.members[1].hp_mp_sp();
    assert!(
        hms.hp_cur > 50,
        "the roster record holds the heal (got {})",
        hms.hp_cur
    );
    assert!(hms.hp_cur <= hms.hp_max);
    // The live mirror agrees with the record.
    assert_eq!(world.actors[1].battle.hp, hms.hp_cur);
}

/// A field revive writes the roster record and revives the mirror.
#[test]
fn field_revive_lands_on_the_roster_record() {
    let mut world = rostered_world();
    let mut hms = world.party.roster.members[2].hp_mp_sp();
    hms.hp_cur = 0;
    world.party.roster.members[2].set_hp_mp_sp(hms);
    world.actors[2].battle.hp = 0;
    world.actors[2].battle.liveness = 0;

    let outcome = world.use_item(0x0C, 2); // Revive { factor: 128 }
    assert!(matches!(
        outcome,
        legaia_engine_menus::items::ItemOutcome::Revived { .. }
    ));
    let hms = world.party.roster.members[2].hp_mp_sp();
    assert!(hms.hp_cur > 0, "roster record revived");
    assert_eq!(world.actors[2].battle.hp, hms.hp_cur);
    assert_eq!(
        world.actors[2].battle.liveness, 1,
        "mirror liveness restored"
    );
}

/// In battle the actor mirror stays the record the item handler writes
/// (retail's projection semantics); the roster is untouched until teardown.
#[test]
fn battle_heal_writes_the_mirror_not_the_roster() {
    let mut world = rostered_world();
    world.mode = SceneMode::Battle;
    world.actors[0].battle.hp = 20;
    let outcome = world.use_item(0x01, 0);
    assert!(matches!(
        outcome,
        legaia_engine_menus::items::ItemOutcome::HealedHp { .. }
    ));
    assert!(world.actors[0].battle.hp > 20, "mirror healed");
    assert_eq!(
        world.party.roster.members[0].hp_mp_sp().hp_cur,
        50,
        "roster untouched mid-battle"
    );
}

/// The reverse direction: at teardown the battle mirror's HP/MP flow back
/// into the roster (`persist_battle_party_hp` inside `finish_battle`), so
/// the two-record model closes both ways.
#[test]
fn battle_hp_flows_back_to_the_roster_at_teardown() {
    let mut world = rostered_world();
    world.mode = SceneMode::Battle;
    world.actors[0].battle.hp = 37;
    world.actors[0].battle.mp = 2;
    world.finish_battle();
    let hms = world.party.roster.members[0].hp_mp_sp();
    assert_eq!(hms.hp_cur, 37, "battle HP persisted to the roster");
    assert_eq!(hms.mp_cur, 2, "battle MP persisted to the roster");
}

/// `FUN_801E752C` clears a monster's ticking DoT bit after its one tick when
/// the fight is scripted (`ctx[+0x287]`, `0x801E7604..0x801E762C` Toxic,
/// `0x801E769C..0x801E76C4` Venom), and Toxic shadows Venom: a monster
/// carrying both keeps its Venom. A party seat, or a random encounter,
/// keeps the status.
#[test]
fn a_scripted_fight_monster_takes_one_dot_tick() {
    use legaia_engine_battle_vm::status_effects::StatusKind;
    let world_with = |scripted: bool| {
        let mut world = World::new();
        world.enter_battle(1, 1); // slot 0 party, slot 1 monster
        world.battle.scripted_fight = scripted;
        for slot in 0..2 {
            world.actors[slot].battle.hp = 1000;
            world.actors[slot].battle.max_hp = 1600;
            world
                .battle
                .status_effects
                .apply_with_duration(slot as u8, StatusKind::Toxic, 255);
        }
        world
            .battle
            .status_effects
            .apply_with_duration(1, StatusKind::Venom, 255);
        world.tick_status_effects();
        world
    };
    let w = world_with(true);
    assert_eq!(w.actors[1].battle.hp, 1000 - 100, "the tick still lands");
    assert!(!w.battle.status_effects.has(1, StatusKind::Toxic));
    assert!(w.battle.status_effects.has(1, StatusKind::Venom));
    assert!(
        w.battle.status_effects.has(0, StatusKind::Toxic),
        "party seat keeps it"
    );
    let w = world_with(false);
    assert!(
        w.battle.status_effects.has(1, StatusKind::Toxic),
        "random fight keeps it"
    );
}
