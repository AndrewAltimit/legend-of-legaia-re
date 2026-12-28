use super::*;
use legaia_engine_mode::mode::SceneMode;

#[test]
fn enter_battle_populates_party_and_monsters() {
    let mut world = World::default();
    world.enter_battle(3, 5);
    assert_eq!(world.mode, SceneMode::Battle);
    assert_eq!(world.party.party_count, 3);
    // 3 party + 5 monsters = 8 active.
    let active_count = world.actors.iter().filter(|a| a.active).count();
    assert_eq!(active_count, 8);
    // Party slots sit at the retail 3-member seats (negative Z, facing
    // the monsters at positive Z).
    for i in 0..3 {
        let s = legaia_engine_battle::battle_seats::party_seat(3, i);
        assert_eq!(world.actors[i].move_state.world_x, s.x);
        assert_eq!(world.actors[i].move_state.world_z, s.z);
        assert!(world.actors[i].move_state.world_z < 0);
        assert_eq!(world.actors[i].battle.liveness, 1);
    }
    // Monster slots at the retail seats on the positive-Z side.
    for i in 3..8 {
        assert!(world.actors[i].move_state.world_z > 0);
        assert_eq!(world.actors[i].battle.liveness, 1);
    }
    // SM seeded at Begin.
    assert_eq!(
        world.battle_ctx.action_state,
        legaia_engine_battle_vm::battle_action::ActionState::Begin.as_byte()
    );
}

/// A smaller layout after a larger one leaves no ghost rows: the slots past
/// this fight's party + monsters start empty, so the target rows (and the
/// validator behind them) see exactly the fight's monsters. A lone Vahn after
/// a three-row fight once faced his Gimard plus two stale rows that never
/// died, and the fight ended in a wipe.
#[test]
fn enter_battle_clears_rows_past_its_layout() {
    let mut world = World::default();
    world.enter_battle(3, 5);
    for a in world.actors.iter_mut().take(8) {
        a.battle.hp = 400;
        a.battle.max_hp = 400;
    }
    world.enter_battle(1, 1);
    for i in 2..8 {
        assert_eq!(world.actors[i].battle.max_hp, 0, "slot {i} starts empty");
        assert_eq!(world.actors[i].battle.liveness, 0, "slot {i} is not alive");
    }
    let (_, monsters) = world.battle_target_rows();
    let present = monsters.iter().filter(|m| m.present).count();
    assert_eq!(present, 1, "one monster row, not stale ghosts");
}

#[test]
fn enter_battle_caps_party_at_three() {
    let mut world = World::default();
    // Even if asked for more party than the cap, we clamp to 3.
    world.enter_battle(8, 0);
    assert_eq!(world.party.party_count, 3);
}

#[test]
fn status_block_helpers_classify_by_kind() {
    use legaia_engine_battle_vm::status_effects::StatusKind;
    let mut world = World::new();
    // Sleep blocks all actions but not magic specifically.
    world
        .battle
        .status_effects
        .apply_with_duration(1, StatusKind::Sleep, 5);
    assert!(world.battle.actor_blocked_from_acting(1));
    assert!(!world.battle.actor_blocked_from_magic(1));
    // Numb is a full paralysis - blocks the whole turn (so magic is moot too).
    world
        .battle
        .status_effects
        .apply_with_duration(4, StatusKind::Numb, 5);
    assert!(world.battle.actor_blocked_from_acting(4));
    // Silence blocks magic only.
    world
        .battle
        .status_effects
        .apply_with_duration(2, StatusKind::Curse, 5);
    assert!(!world.battle.actor_blocked_from_acting(2));
    assert!(world.battle.actor_blocked_from_magic(2));
    // Petrify blocks both.
    world
        .battle
        .status_effects
        .apply_with_duration(3, StatusKind::Faint, 5);
    assert!(world.battle.actor_blocked_from_acting(3));
    assert!(world.battle.actor_blocked_from_magic(3));
    // A clean actor is blocked from nothing.
    assert!(!world.battle.actor_blocked_from_acting(0));
    assert!(!world.battle.actor_blocked_from_magic(0));
}

#[test]
fn confuse_retargets_a_monster_strike_to_its_own_band() {
    use legaia_engine_battle_vm::status_effects::StatusKind;
    let mut world = World::new();
    world.party.party_count = 3;
    // Party slots 0..2 + monster slots 3,4 alive; everything else stays dead.
    for i in 0..5 {
        world.actors[i].active = true;
        world.actors[i].battle.liveness = 1;
        world.actors[i].battle.hp = 100;
        world.actors[i].battle.max_hp = 100;
    }
    // Monster slot 3 picked a party member (slot 1) as its target.
    world.actors[3].battle.active_target = 1;

    // Not confused: the picked target stands.
    world.maybe_confuse_retarget(3);
    assert_eq!(world.actors[3].battle.active_target, 1);

    // Confused: the strike flips to a living member of its own (monster) band.
    world
        .battle
        .status_effects
        .apply_with_duration(3, StatusKind::Confuse, 3);
    world.maybe_confuse_retarget(3);
    let t = world.actors[3].battle.active_target;
    assert!(
        t >= 3,
        "confused monster targets its own band, got slot {t}"
    );
    assert!(
        world.actors[t as usize].battle.liveness != 0,
        "the retarget lands on a living actor"
    );
}

/// `FUN_801E7320` is reached only for a seat `>= 3` (`0x801E2C70`): a
/// confused party member's strike keeps the monster it targeted.
#[test]
fn confuse_leaves_a_party_strike_on_its_target() {
    use legaia_engine_battle_vm::status_effects::StatusKind;
    let mut world = World::new();
    world.party.party_count = 3;
    for i in 0..5 {
        world.actors[i].active = true;
        world.actors[i].battle.liveness = 1;
        world.actors[i].battle.hp = 100;
        world.actors[i].battle.max_hp = 100;
    }
    world.actors[1].battle.active_target = 3;
    world
        .battle
        .status_effects
        .apply_with_duration(1, StatusKind::Confuse, 3);
    world.maybe_confuse_retarget(1);
    assert_eq!(world.actors[1].battle.active_target, 3);
}

/// A confused party member with no commit passes its turn (category `0`,
/// the seed's Done arm) - whether the group came through the status tracker
/// or straight into `+0x16E` (the charm roll at `0x8004D118`) - and one that
/// committed before it was confused plays that commit on its own target.
#[test]
fn a_confused_party_member_passes_or_keeps_its_commit() {
    use legaia_engine_battle_loop::round_flow::PendingPartyAction;
    use legaia_engine_battle_vm::status_effects::StatusKind;
    let world = || {
        let mut world = World::new();
        world.party.party_count = 3;
        world.battle.player_driven = true;
        for i in 0..5 {
            world.actors[i].active = true;
            world.actors[i].battle.liveness = 1;
            world.actors[i].battle.hp = 100;
            world.actors[i].battle.max_hp = 100;
        }
        world
    };
    let mut tracked = world();
    tracked
        .battle
        .status_effects
        .apply_with_duration(0, StatusKind::Confuse, 3);
    tracked.actors[0].battle.action_category = 3;
    tracked.dispatch_battle_turn(0);
    assert_eq!(tracked.actors[0].battle.action_category, 0, "turn passes");
    assert_eq!(tracked.battle_ctx.queued_action, 0);

    let mut raw = world();
    raw.actors[0].battle.field_flags = 0x380;
    raw.dispatch_battle_turn(0);
    assert_eq!(raw.actors[0].battle.action_category, 0, "turn passes");

    let mut committed = world();
    committed.actors[0].battle.field_flags = 0x380;
    committed.battle.round_flow.pending[0] = Some(PendingPartyAction::Attack { target: 4 });
    committed.dispatch_battle_turn(0);
    assert_eq!(committed.actors[0].battle.action_category, 3);
    assert_eq!(committed.actors[0].battle.active_target, 4, "no re-target");
}

#[test]
fn confuse_retargets_a_monster_cast_to_the_opposite_side() {
    use legaia_engine_battle_vm::status_effects::StatusKind;
    let mut world = World::new();
    world.party.party_count = 3;
    for i in 0..5 {
        world.actors[i].active = true;
        world.actors[i].battle.liveness = 1;
        world.actors[i].battle.hp = 100;
        world.actors[i].battle.max_hp = 100;
    }
    world
        .battle
        .status_effects
        .apply_with_duration(3, StatusKind::Confuse, 3);

    world.actors[3].battle.field_flags = 0x380;

    // Non-confused caster (slot 4): targets untouched.
    let mut t = vec![0u8, 1, 2];
    assert!(world.confuse_retarget_cast(4, true, &mut t));
    assert_eq!(t, vec![0, 1, 2]);

    // Confused single-target cast at a party member crosses to a monster, and
    // one that lands on the caster comes to nothing.
    for _ in 0..40 {
        let mut t1 = vec![1u8];
        if world.confuse_retarget_cast(3, false, &mut t1) {
            assert_eq!(t1, vec![4]);
        }
    }

    // A confused area cast crosses to every living monster or comes to nothing.
    let mut crossed = 0;
    for _ in 0..300 {
        let mut t2 = vec![0u8, 1, 2];
        if world.confuse_retarget_cast(3, true, &mut t2) {
            assert_eq!(t2, vec![3, 4]);
            crossed += 1;
        }
    }
    assert!((60..140).contains(&crossed), "one in three: {crossed}");

    // A self-cast crosses too: its byte is a monster seat.
    let mut t3 = vec![3u8];
    assert!(world.confuse_retarget_cast(3, false, &mut t3));
    assert!(t3[0] < 3, "{t3:?}");
}

#[test]
fn stone_counts_as_defeated_and_is_petrified() {
    use legaia_engine_battle_vm::status_effects::StatusKind;
    let mut world = World::new();
    // A petrified actor stays "alive" (liveness != 0) but counts as defeated
    // for wipe detection, and reads as petrified.
    world.actors[1].battle.liveness = 1;
    world.actors[1].battle.hp = 100;
    world
        .battle
        .status_effects
        .apply_with_duration(1, StatusKind::Stone, 255);
    assert!(world.battle.actor_is_petrified(1));
    assert!(
        world.battle.actor_blocked_from_acting(1),
        "Stone blocks the turn"
    );
    assert!(
        world.actor_effectively_defeated(1),
        "Stone counts as defeated for wipe detection"
    );
    // A clean living actor is neither.
    world.actors[0].battle.liveness = 1;
    assert!(!world.battle.actor_is_petrified(0));
    assert!(!world.actor_effectively_defeated(0));
}

#[test]
fn petrified_target_absorbs_art_strike_damage() {
    use legaia_engine_battle::art_strike::ArtStrikeOutcome;
    use legaia_engine_battle_vm::status_effects::StatusKind;
    let mut world = World::new();
    world.party.party_count = 4;
    for slot in 0..4 {
        world.actors[slot].active = true;
        world.actors[slot].battle.hp = 200;
        world.actors[slot].battle.max_hp = 200;
        world.actors[slot].battle.liveness = 1;
    }
    world
        .battle
        .status_effects
        .apply_with_duration(3, StatusKind::Stone, 255);
    let event = BattleEvent::ApplyArtStrike {
        actor_slot: 0,
        target_slot: 3,
        strike_index: 0,
        outcome: ArtStrikeOutcome {
            damage: Some(150),
            enemy_effect: legaia_art::record::EnemyEffect::None,
            cues: vec![],
            alt_range: false,
            power_target: None,
        },
    };
    let r = world.fold_battle_event(&event);
    assert_eq!(world.actors[3].battle.hp, 200, "Stone absorbs the strike");
    assert_eq!(r, Some((3, 200)));
}

/// Stone is invulnerable at the spell damage path too, not just the basic-attack
/// / SM strike. A petrified party member is still targetable (target resolvers
/// key on `liveness`, which Stone leaves non-zero), so an enemy damage spell can
/// land on it - and it must absorb. The defender's spirit gauge still charges
/// from the pre-nullify amount (matching the basic-attack / finisher order).
#[test]
fn stone_absorbs_a_damage_spell() {
    use legaia_engine_battle::spells::{SpellElement, SpellOutcome};
    use legaia_engine_battle_vm::status_effects::StatusKind;

    let mut world = World::new();
    world.enter_battle(3, 1);
    world.actors[0].battle.hp = 200;
    world.actors[0].battle.max_hp = 200;
    world.actors[0].battle.liveness = 1;
    world
        .battle
        .status_effects
        .apply_with_duration(0, StatusKind::Stone, 255);

    world.fold_spell_outcome(SpellOutcome::Damage {
        target: 0,
        amount: 150,
        element: SpellElement::Neutral,
        weakness: false,
    });

    assert_eq!(
        world.actors[0].battle.hp, 200,
        "a petrified target absorbs the damage spell"
    );
    assert_ne!(
        world.actors[0].battle.liveness, 0,
        "absorbing the cast must not down the petrified actor"
    );
    assert!(
        world.spirit_gauge(0) > 0,
        "the pre-nullify hit still charges the defender's spirit gauge"
    );
}

#[test]
fn asleep_monster_loses_its_turn_and_never_attacks() {
    use legaia_engine_battle_vm::status_effects::StatusKind;

    // Drive a 1-vs-1 auto-resolving battle for many ticks and report whether
    // the party member took any damage. With unseeded battle stats the monster
    // auto-hits for >= 1 each turn it acts, so the only way the party stays at
    // full HP is if the monster never gets to act.
    fn party_took_damage(asleep: bool) -> bool {
        let mut world = World::new();
        world.enter_battle(1, 1); // slot 0 = party, slot 1 = monster
        world.toggles.live_gameplay_loop = true; // route tick() through live_battle_tick
        world.battle.player_driven = false; // both sides auto-act
        // Big monster HP so it survives long enough to take many turns; the
        // party HP is what we watch.
        world.actors[1].battle.hp = 9999;
        world.actors[1].battle.max_hp = 9999;
        world.actors[0].battle.hp = 500;
        world.actors[0].battle.max_hp = 500;
        if asleep {
            world
                .battle
                .status_effects
                .apply_with_duration(1, StatusKind::Sleep, 255);
            // A landed hit wakes a sleeper (the on-hit strip at
            // `0x801EDA5C`), so the party member is held Numb: nothing
            // strikes the monster, and only its own turn could hurt.
            world
                .battle
                .status_effects
                .apply_with_duration(0, StatusKind::Numb, 255);
        }
        let start = world.actors[0].battle.hp;
        for _ in 0..600 {
            world.tick();
            if world.mode != SceneMode::Battle {
                break;
            }
        }
        world.actors[0].battle.hp < start
    }

    // Non-vacuous control: an awake monster auto-hits the party.
    assert!(
        party_took_damage(false),
        "control: an awake monster must damage the party"
    );
    // The fix: an asleep monster loses its turn, so the party is untouched.
    assert!(
        !party_took_damage(true),
        "an asleep monster must skip its turn and never attack"
    );
}

/// The retail DoT ticker (FUN_801E752C) never kills: each tick is clamped to
/// `current_hp - 1`, so a poisoned actor bottoms out at 1 HP and stays alive
/// (`liveness` untouched). The `hp == 0 → liveness = 0` pairing in
/// `tick_status_effects` remains as a safety net for other damage entry
/// points - this pins the never-kill clamp end to end.
#[test]
fn dot_never_kills_actor_bottoms_out_at_one_hp() {
    use legaia_engine_battle_vm::status_effects::StatusKind;

    let mut world = World::new();
    world.enter_battle(1, 1);
    // Toxic raw tick = max_hp/16 = 5, more than the monster's remaining 4 HP
    // → clamped to current_hp - 1 = 3.
    world.actors[1].battle.max_hp = 80;
    world.actors[1].battle.hp = 4;
    world.actors[1].battle.liveness = 1;
    world.battle.status_effects.apply(1, StatusKind::Toxic);

    world.tick_status_effects();

    assert_eq!(
        world.actors[1].battle.hp, 1,
        "Toxic DoT clamps to current_hp - 1 (never lethal)"
    );
    assert_eq!(
        world.actors[1].battle.liveness, 1,
        "a DoT tick never downs the actor"
    );
}

/// In the live battle loop a poison/toxic affliction must actually drain HP and
/// expire: `tick_status_effects` is called once per round at the initiative
/// boundary. A poisoned party member loses HP across rounds even when the enemy
/// can never strike (asleep), so the only HP source is the DoT.
#[test]
fn live_loop_ticks_dot_at_the_round_boundary() {
    use legaia_engine_battle_vm::status_effects::StatusKind;

    fn party_lost_hp(poisoned: bool) -> bool {
        let mut world = World::new();
        world.enter_battle(1, 1); // slot 0 = party, slot 1 = monster
        world.toggles.live_gameplay_loop = true;
        world.battle.player_driven = false;
        // Both sides carry SPD so the initiative round boundary engages (the DoT
        // tick is gated on it); seed up front so battle start isn't mistaken for
        // a round boundary.
        world.battle.speed[0] = 10;
        world.battle.speed[1] = 10;
        world.seed_battle_initiative();
        // The monster is asleep, so it never attacks - the party's only HP loss
        // can come from the DoT.
        world
            .battle
            .status_effects
            .apply_with_duration(1, StatusKind::Sleep, 255);
        // The party member is held Numb so its strikes never wake the
        // sleeper (the on-hit strip at `0x801EDA5C`).
        world
            .battle
            .status_effects
            .apply_with_duration(0, StatusKind::Numb, 255);
        world.actors[0].battle.max_hp = 800;
        world.actors[0].battle.hp = 800;
        world.actors[1].battle.max_hp = 9999;
        world.actors[1].battle.hp = 9999;
        if poisoned {
            world
                .battle
                .status_effects
                .apply_with_duration(0, StatusKind::Toxic, 255);
        }
        let start = world.actors[0].battle.hp;
        for _ in 0..600 {
            // The party member's Numb can wear off (the round-end waker
            // `FUN_801F45A4` draws for it), and a strike strips the Sleep:
            // the monster is held asleep so the only HP source stays the DoT.
            if !world.battle.status_effects.has(1, StatusKind::Sleep) {
                world
                    .battle
                    .status_effects
                    .apply_with_duration(1, StatusKind::Sleep, 255);
            }
            world.tick();
            if world.mode != SceneMode::Battle {
                break;
            }
        }
        world.actors[0].battle.hp < start
    }

    // Control: with no poison and an asleep enemy the party is never touched.
    assert!(
        !party_lost_hp(false),
        "control: no DoT + asleep enemy must leave the party at full HP"
    );
    // The fix: the live loop ticks the DoT each round, so the party bleeds.
    assert!(
        party_lost_hp(true),
        "a poisoned party member must lose HP to the DoT in the live loop"
    );
}

#[test]
fn all_party_item_heals_every_living_party_actor_in_battle() {
    use legaia_engine_menus::inventory_use::{
        InventoryContext, InventoryUseInput, InventoryUseSession, TargetRow,
    };

    let mut world = World::default();
    world.set_item_catalog(legaia_engine_menus::items::ItemCatalog::vanilla());
    world.enter_battle(3, 1);
    // Wound the whole party; down the third member.
    for i in 0..3 {
        world.actors[i].battle.max_hp = 500;
        world.actors[i].battle.hp = 100;
    }
    world.actors[2].battle.hp = 0; // dead - excluded from a party heal

    // Healing Bloom (0x7A): all-party HP heal of 200.
    let targets: Vec<TargetRow> = (0..3)
        .map(|i| {
            let a = &world.actors[i];
            let mut r = TargetRow::new(i as u8, "P").with_stats(a.battle.hp, a.battle.max_hp, 0, 0);
            r.alive = a.battle.liveness != 0 && a.battle.hp > 0;
            r
        })
        .collect();
    let mut s = InventoryUseSession::new(
        world.tables.item_catalog.clone(),
        vec![0x7A],
        targets,
        InventoryContext::Battle,
    );
    // The confirm screen (`0x66`), then one Confirm fans the item out across
    // the living party.
    s.input(InventoryUseInput::Confirm);
    s.input(InventoryUseInput::Confirm);
    assert!(matches!(
        s.state,
        legaia_engine_menus::inventory_use::InventoryUseState::Done(_)
    ));
    assert_eq!(s.used_item, Some(0x7A));
    assert_eq!(s.used_slots, vec![0, 1], "only the two living allies");

    // Apply exactly as the field / battle consumers do: one use_item per slot.
    for &slot in &s.used_slots {
        world.use_item(0x7A, slot);
    }
    assert_eq!(world.actors[0].battle.hp, 300, "Vahn +200");
    assert_eq!(world.actors[1].battle.hp, 300, "Noa +200");
    assert_eq!(
        world.actors[2].battle.hp, 0,
        "dead ally untouched by a heal"
    );
}

#[test]
fn numb_party_member_with_no_command_passes_its_turn_without_a_swing() {
    // A missed Kiss of Death raises `+0x16E` bit `0x400` with no tracker
    // entry. The command ring refuses the member (`0xF84`), so it commits
    // nothing; its turn arms category `0`, which the action seed sends to the
    // Done band (`0x801E2E0C`) instead of a strike.
    fn armed_category(field_flags: u16) -> u8 {
        let mut world = World::new();
        world.party.party_count = 3;
        world.battle.player_driven = true;
        for i in 0..5 {
            world.actors[i].active = true;
            world.actors[i].battle.liveness = 1;
            world.actors[i].battle.hp = 100;
            world.actors[i].battle.max_hp = 100;
        }
        world.actors[1].battle.field_flags = field_flags;
        world.dispatch_battle_turn(1);
        assert_eq!(world.battle_ctx.active_actor, 1);
        world.actors[1].battle.action_category
    }
    assert_eq!(armed_category(0x0400), 0, "Numb: no command, no swing");
    assert_eq!(armed_category(0x0800), 0, "Sleep: no command, no swing");
    assert_eq!(armed_category(0), 3, "a free member still auto-strikes");
}

/// The capture reseat strips an ailment the captured word does not carry from
/// both halves of the word: the tracker and the raw bits a cast module wrote
/// (`battle_korb2_ghost_knight_strike`'s replayed Curse). Bits the capture
/// holds, and the Confuse group the seed never carries, stay.
#[test]
fn capture_reseat_clears_the_raw_half_of_a_stray_ailment() {
    use legaia_engine_battle_loop::battle_state::CaptureReseatBars;
    use legaia_engine_battle_vm::status_effects::StatusKind;
    let mut world = World::new();
    world.party.party_count = 1;
    for i in 0..2 {
        world.actors[i].active = true;
        world.actors[i].battle.liveness = 1;
        world.actors[i].battle.hp = 100;
        world.actors[i].battle.max_hp = 100;
    }
    world.actors[0].battle.field_flags = 0x1000 | 0x0001 | 0x0380;
    world.battle.status_effects.apply(0, StatusKind::Curse);
    world.battle.capture_reseat = Some((1, Vec::new()));
    world.battle.capture_reseat_bars = vec![CaptureReseatBars {
        slot: 0,
        hp: 100,
        mp: 0,
        status: 0x0001,
        gauge: None,
    }];
    world.seed_battle_formation_recentre(1);
    assert_eq!(world.actors[0].battle.field_flags, 0x0001 | 0x0380);
    assert!(world.battle.status_effects.statuses(0).is_empty());
    assert_eq!(world.raw_status_word(0), 0x0381);
}

/// A monster that split off during the replay's own rounds leaves at the
/// capture's action when the capture has nobody on its seat; the formation's
/// own monsters and a split the capture holds stay.
#[test]
fn capture_reseat_empties_a_split_seat_the_capture_lacks() {
    use legaia_engine_battle_loop::battle_state::CaptureReseatBars;
    use legaia_engine_battle_vm::battle_action::SplitName;
    let mut world = World::new();
    world.party.party_count = 1;
    for i in 0..5 {
        let a = &mut world.actors[i];
        a.active = true;
        a.battle.liveness = 1;
        a.battle.hp = 100;
        a.battle.max_hp = 100;
        a.battle_monster_id = (i > 0).then_some(0x24);
    }
    world.actors[3].battle.split_name = SplitName::Divided;
    world.actors[4].battle.split_name = SplitName::Divided;
    world.battle.capture_reseat = Some((1, Vec::new()));
    let bars = |slot| CaptureReseatBars {
        slot,
        hp: 100,
        mp: 0,
        status: 0,
        gauge: None,
    };
    world.battle.capture_reseat_bars = vec![bars(0), bars(1), bars(3)];
    world.seed_battle_formation_recentre(1);
    let standing: Vec<bool> = (0..5)
        .map(|i| world.actors[i].battle.liveness != 0)
        .collect();
    assert_eq!(standing, [true, true, true, true, false]);
    assert!(!world.actors[4].active);
    assert_eq!(world.actors[4].battle_monster_id, None);
}
