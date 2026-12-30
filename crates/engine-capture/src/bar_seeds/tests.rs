//! Unit tests for the bar seeds.

use super::*;

#[test]
fn bar_seeds_round_trip_through_the_child_env() {
    let seeds = vec![
        BarSeed {
            slot: 0,
            hp: 412,
            mp: 37,
            hp_max: None,
            mp_max: None,
            ground: None,
            facing: None,
            defeat_lanes: None,
            status: 0,
            init_key: None,
            decided_strike: None,
            heal_latch: false,
            gauge: None,
            split_name: Default::default(),
        },
        BarSeed {
            slot: 4,
            hp: 1,
            mp: 0,
            hp_max: None,
            mp_max: None,
            ground: Some([-4, -707]),
            facing: Some(0x9F0),
            defeat_lanes: Some(0),
            status: 0,
            init_key: None,
            decided_strike: None,
            heal_latch: false,
            gauge: None,
            split_name: legaia_engine_battle_vm::battle_action::SplitName::Cloned,
        },
        BarSeed {
            slot: 2,
            hp: 330,
            mp: 0,
            hp_max: Some(9999),
            mp_max: Some(0),
            ground: Some([10, 20]),
            facing: None,
            defeat_lanes: None,
            status: 0x1,
            init_key: Some(0),
            decided_strike: None,
            heal_latch: false,
            gauge: None,
            split_name: Default::default(),
        },
        BarSeed {
            slot: 3,
            hp: 9,
            mp: 1,
            hp_max: None,
            mp_max: None,
            ground: None,
            facing: None,
            defeat_lanes: Some(0xd0d),
            status: 0x1C10,
            init_key: Some(154),
            decided_strike: Some((1, [7, 9, 9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])),
            heal_latch: false,
            gauge: None,
            split_name: Default::default(),
        },
    ];
    assert_eq!(bar_seeds_from_env(&bar_seeds_to_env(&seeds)), seeds);
    assert!(bar_seeds_from_env("").is_empty());
}

#[test]
fn only_the_tracked_ailments_seed() {
    // Rage's delegation group stays behind; Venom and a Rot limb pass.
    assert_eq!(seedable_status_bits(0x0380 | 0x0001 | 0x0010), 0x0011);
    assert_eq!(seedable_status_bits(0x0380), 0);
}

/// An empty-seat seed rides the child env and stands the seat's struct, not
/// an actor.
#[test]
fn an_empty_seat_seed_stands_the_seat() {
    let seed = BarSeed {
        slot: EMPTY_SEAT_SLOT_BASE + 2,
        hp: 0,
        mp: 0,
        hp_max: None,
        mp_max: None,
        ground: Some([-82, 543]),
        facing: None,
        defeat_lanes: None,
        status: 0,
        init_key: None,
        decided_strike: None,
        heal_latch: false,
        gauge: None,
        split_name: Default::default(),
    };
    let back = bar_seeds_from_env(&bar_seeds_to_env(&[seed]));
    assert_eq!(back, vec![seed]);
    let mut world = legaia_engine_core::world::World::new();
    world.enter_battle(1, 1);
    let before = world.actors[2].move_state.world_x;
    apply_bar_seeds(&mut world, &back);
    assert_eq!(world.battle_pool_position(2), Some((-82, 543)));
    assert_eq!(world.actors[2].move_state.world_x, before);
}

/// Ground in a seed means the captured formation already holds its seed
/// recentre; bars alone do not.
#[test]
fn a_ground_seed_holds_the_seed_recentre() {
    let mut world = legaia_engine_core::world::World::new();
    world.enter_battle(1, 1);
    let bars = BarSeed {
        slot: 0,
        hp: 10,
        mp: 0,
        hp_max: None,
        mp_max: None,
        ground: None,
        facing: None,
        defeat_lanes: None,
        status: 0,
        init_key: None,
        decided_strike: None,
        heal_latch: false,
        gauge: None,
        split_name: Default::default(),
    };
    apply_bar_seeds(&mut world, &[bars]);
    assert!(!world.battle.seed_recentre_held);
    apply_bar_seeds(
        &mut world,
        &[BarSeed {
            ground: Some([0, 400]),
            ..bars
        }],
    );
    assert!(world.battle.seed_recentre_held);
}

#[test]
fn the_heal_latch_rides_the_bars_entry() {
    let seed = BarSeed {
        slot: 2,
        hp: 832,
        mp: 50,
        hp_max: None,
        mp_max: None,
        ground: Some([58, 316]),
        facing: None,
        defeat_lanes: None,
        status: 0,
        init_key: Some(300),
        decided_strike: None,
        heal_latch: true,
        gauge: None,
        split_name: Default::default(),
    };
    let env = bar_seeds_to_env(&[seed]);
    assert!(env.ends_with(":k300:v"), "{env}");
    assert_eq!(bar_seeds_from_env(&env), vec![seed]);
}

#[test]
fn a_raised_pool_seats_and_round_trips() {
    let seed = BarSeed {
        slot: 0,
        hp: 9973,
        mp: 79,
        hp_max: Some(9999),
        mp_max: None,
        ground: None,
        facing: None,
        defeat_lanes: None,
        status: 0,
        init_key: Some(0),
        decided_strike: None,
        heal_latch: false,
        gauge: None,
        split_name: Default::default(),
    };
    let env = bar_seeds_to_env(&[seed]);
    assert_eq!(env, "0:9973:79:k:m9999");
    assert_eq!(bar_seeds_from_env(&env), vec![seed]);
}

/// A film's gate stands the turns still to play on the state's, the acting
/// seat's key spent whatever its seed put it first with.
#[test]
fn a_gates_keys_are_the_states_with_the_acting_seats_spent() {
    let mut world = legaia_engine_core::world::World::new();
    world.enter_battle(2, 1);
    world.battle_ctx.active_actor = 2;
    for a in &mut world.actors[..3] {
        a.battle.init_key = 77;
    }
    let seed = |slot, init_key| BarSeed {
        slot,
        hp: 100,
        mp: 0,
        hp_max: None,
        mp_max: None,
        ground: None,
        facing: None,
        defeat_lanes: None,
        status: 0,
        init_key,
        decided_strike: None,
        heal_latch: false,
        gauge: None,
        split_name: Default::default(),
    };
    reseat_bar_keys(
        &mut world,
        &[seed(0, Some(310)), seed(1, None), seed(2, Some(999))],
    );
    let keys: Vec<_> = world.actors[..3]
        .iter()
        .map(|a| a.battle.init_key)
        .collect();
    assert_eq!(keys, [310, 77, 0]);
}

/// A film's gate stands up a member the lead-in felled and the capture holds
/// alive, and a monster it killed: the body leaves its defeat fade. A seat
/// alive on both sides and one the capture holds down keep the replay's bars.
#[test]
fn a_felled_member_the_capture_holds_alive_stands_up() {
    let seed = |slot, hp| BarSeed {
        slot,
        hp,
        mp: 7,
        hp_max: None,
        mp_max: None,
        ground: None,
        facing: None,
        defeat_lanes: None,
        status: 0,
        init_key: None,
        decided_strike: None,
        heal_latch: false,
        gauge: None,
        split_name: Default::default(),
    };
    let mut world = legaia_engine_core::world::World::new();
    world.enter_battle(3, 2);
    for (slot, hp) in [(0, 0), (1, 50), (2, 0), (3, 0), (4, 30)] {
        world.actors[slot].battle.hp = hp;
    }
    world.actors[3].battle.render_flag = 2;
    world.actors[3].battle.floor_clip = true;
    world.actors[3].move_state.world_y = 183;
    revive_felled_seats(
        &mut world,
        &[
            seed(0, 213),
            seed(1, 900),
            seed(2, 0),
            seed(3, 400),
            seed(4, 500),
        ],
    );
    let hp: Vec<u16> = world.actors[..5].iter().map(|a| a.battle.hp).collect();
    assert_eq!(hp, [213, 50, 0, 400, 30]);
    assert_eq!(world.actors[3].battle.render_flag, 0);
    assert!(!world.actors[3].battle.floor_clip);
    assert_eq!(world.actors[3].move_state.world_y, 0);
    assert_eq!(world.actors[0].battle.liveness, 213);
    assert_eq!(world.actors[0].battle.mp, 7);
}

/// A film's gate stands every pool seat on the state's own key, the monsters
/// behind the party's empty seats included.
#[test]
fn the_states_turn_keys_land_on_their_pool_seats() {
    let mut world = legaia_engine_core::world::World::new();
    world.party.party_count = 2;
    while world.actors.len() < 4 {
        world.actors.push(Default::default());
    }
    seat_state_keys(&mut world, [0, 41, 999, 107, 108, 0, 0]);
    let keys: Vec<_> = world.actors[..4]
        .iter()
        .map(|a| a.battle.init_key)
        .collect();
    assert_eq!(keys, [0, 41, 107, 108]);
}

/// The round behind a film's first action plays the state's own commands.
#[test]
fn the_states_turns_land_on_their_seats() {
    use legaia_engine_battle_loop::round_flow::PendingPartyAction as Pending;
    let mut world = legaia_engine_core::world::World::new();
    world.party.party_count = 2;
    while world.actors.len() < 4 {
        world.actors.push(Default::default());
    }
    let turns = parse_state_turns(
        "1;190,215,0,76,72,0,0;3:4:0d0c0f0e000000000000000000000000:a,4:3:00000000000000001000000000000000,-;12,82,0",
    )
    .unwrap();
    seat_state_turns(&mut world, &turns);
    let agl: Vec<_> = world.actors[..4].iter().map(|a| a.battle.agl).collect();
    assert_eq!(agl, [190, 215, 76, 72]);
    assert_eq!(world.actors[1].battle.spirit_gauge, 82);
    assert_eq!(world.battle_mode(), 1);
    assert!(matches!(
        world.battle.round_flow.pending,
        [
            Some(Pending::Attack { target: 3 }),
            Some(Pending::Spirit),
            None
        ]
    ));
    assert_eq!(
        world.battle.take_auto_attack_queue(0),
        Some(vec![0x0D, 0x0C, 0x0F, 0x0E])
    );
    assert_eq!(world.battle.auto_combo.flags, [true, false, false]);
}

/// A confused monster keeps its delegation group at a film's gate; a party
/// seat's comes from its own Rage passive.
#[test]
fn a_confused_monsters_group_stands_at_the_gate() {
    use legaia_engine_battle_vm::status_effects::display_flags::CONFUSE_GROUP;
    let mut world = legaia_engine_core::world::World::new();
    world.party.party_count = 1;
    while world.actors.len() < 2 {
        world.actors.push(Default::default());
    }
    let seeds = bar_seeds_from_env("0:10:0:0:0:0:s380,1:10:0:0:0:0:s380");
    assert_eq!(seeds.len(), 2);
    reseat_bar_status(&mut world, &seeds);
    assert_eq!(world.actors[0].battle.field_flags & CONFUSE_GROUP, 0);
    assert_eq!(
        world.actors[1].battle.field_flags & CONFUSE_GROUP,
        CONFUSE_GROUP
    );
}

/// A film's gate stands a monster on the element and the stolen item the
/// state's RAM holds; a seat with no monster is left alone.
#[test]
fn the_states_element_and_loot_land_on_the_monster_seats() {
    let mut world = legaia_engine_core::world::World::new();
    world.party.party_count = 1;
    while world.actors.len() < 3 {
        world.actors.push(Default::default());
    }
    world.actors[1].battle_monster_id = Some(168);
    seat_monster_states(&mut world, &parse_monster_states("3:125:2,5:7:0"));
    assert_eq!(world.actors[1].battle_element, Some(3));
    assert_eq!(world.actors[2].battle_element, None);
    assert_eq!(world.battle.steal.stolen[..2], [125, 0]);
    assert_eq!(world.battle.steal.took[0], 2);
    assert_eq!(parse_monster_states("3:1"), []);
}

/// A film's gate writes all four cue-ring slots off the state, an empty one
/// included, so a cue the replay still holds goes.
#[test]
fn the_states_cue_ring_lands_on_every_slot() {
    use legaia_engine_system::sound_state::SfxRingOp;
    let ring = parse_cue_ring("515:0,-1:1,-1:0,18:2").unwrap();
    let mut world = legaia_engine_core::world::World::new();
    world.seat_sfx_ring(ring);
    assert_eq!(
        world.take_sfx_ring_ops(),
        [
            SfxRingOp::ArmSlot(0, 515, 0),
            SfxRingOp::ArmSlot(1, -1, 1),
            SfxRingOp::ArmSlot(2, -1, 0),
            SfxRingOp::ArmSlot(3, 18, 2),
        ]
    );
    assert_eq!(parse_cue_ring("1:0,2:0"), None);
}

/// The lead-in's own Rot goes and the capture's stands, limb by limb.
#[test]
fn rotted_limbs_stand_on_the_captures_word() {
    use legaia_engine_battle_vm::status_effects::display_flags::ROT_MASK;
    let mut world = legaia_engine_core::world::World::new();
    while world.actors.len() < 2 {
        world.actors.push(Default::default());
    }
    seed_status(&mut world, 0, 0x08);
    seed_status(&mut world, 1, 0x38);
    reseat_rot(&mut world, 0, 0);
    reseat_rot(&mut world, 1, 0x18);
    assert_eq!(world.raw_status_word(0) & ROT_MASK, 0);
    assert_eq!(world.raw_status_word(1) & ROT_MASK, 0x18);
}
