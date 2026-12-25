use super::*;
use legaia_engine_mode::mode::SceneMode;

#[test]
fn battle_item_bomb_damages_enemy_and_cursor_lands_on_the_monster() {
    use legaia_engine_battle_vm::battle_action::ActionState;
    use legaia_engine_system::input::PadButton;

    let mut world = offensive_item_world(500, 7);
    // Bomb (0x13) deals 200 HP to an enemy.
    world.party.inventory.insert(0x13, 1);
    world.battle.item_menu = Some(world.build_battle_item_session());
    {
        let m = world.battle.item_menu.as_ref().unwrap();
        assert_eq!(m.targets.len(), 2, "one ally + one enemy target");
        assert!(!m.targets[0].is_enemy, "ally row first");
        assert!(m.targets[1].is_enemy, "enemy row second");
    }

    // Frame 1: Cross confirms the Bomb -> target select. The cursor must
    // skip the ally and land on the enemy row (offensive item).
    world.set_pad(0);
    world.settle_battle_pad_hold();
    world.set_pad(PadButton::Cross.mask());
    world.tick_battle_item_menu();
    take_commit_begin(&mut world);
    {
        let m = world.battle.item_menu.as_ref().unwrap();
        match m.state {
            legaia_engine_menus::inventory_use::InventoryUseState::TargetSelect {
                cursor, ..
            } => {
                assert_eq!(cursor, 1, "cursor positioned on the enemy row");
            }
            other => panic!("expected TargetSelect, got {other:?}"),
        }
    }

    // Frame 2: Cross confirms the enemy -> 200 damage.
    world.set_pad(0);
    world.settle_battle_pad_hold();
    world.set_pad(PadButton::Cross.mask());
    world.tick_battle_item_menu();
    take_commit_begin(&mut world);

    assert_eq!(world.actors[1].battle.hp, 300, "500 -> 300 after Bomb");
    assert_eq!(
        world.party.inventory.get(&0x13).copied(),
        None,
        "Bomb consumed"
    );
    assert!(world.battle.item_menu.is_none(), "menu closed after use");
    // The use arms the action SM's Item band (retail category 1 through
    // `FUN_801E295C`'s item arm) rather than parking at EndOfAction - the
    // band is what fires the cast cue + cue group; the live loop's cycle
    // reaches EndOfAction when it completes (battle_item_cast_band.rs).
    assert_eq!(
        world.battle_ctx.action_state,
        ActionState::Begin.as_byte(),
        "the item use arms the SM's Item band"
    );
    let active = world.battle_ctx.active_actor as usize;
    assert_eq!(
        world.actors[active].battle.action_category,
        legaia_engine_battle_vm::battle_action::ActionCategory::Item.as_byte()
    );
    assert_eq!(world.actors[active].battle.params[0], 0x13);
    let fx = world.drain_battle_hit_fx();
    assert_eq!(fx.len(), 1);
    assert!(!fx[0].is_heal, "damage-coloured popup");
    assert_eq!(fx[0].amount, 200);
    assert_eq!(fx[0].target_slot, 1);
}

#[test]
fn battle_item_bomb_downs_a_low_hp_enemy() {
    use legaia_engine_system::input::PadButton;

    let mut world = offensive_item_world(120, 7);
    world.party.inventory.insert(0x13, 1); // Bomb, 200 dmg vs 120 HP.
    world.battle.item_menu = Some(world.build_battle_item_session());

    world.set_pad(0);
    world.settle_battle_pad_hold();
    world.set_pad(PadButton::Cross.mask());
    world.tick_battle_item_menu(); // confirm item -> target
    take_commit_begin(&mut world);
    world.set_pad(0);
    world.settle_battle_pad_hold();
    world.set_pad(PadButton::Cross.mask());
    world.tick_battle_item_menu(); // confirm enemy
    take_commit_begin(&mut world);

    assert_eq!(world.actors[1].battle.hp, 0, "HP floored at zero");
    assert_eq!(world.actors[1].battle.liveness, 0, "monster downed");
}

#[test]
fn battle_item_capture_downs_a_weakened_enemy_and_logs_the_id() {
    use legaia_engine_system::input::PadButton;

    // Weakened monster (10/500 HP) so the missing-HP capture roll is
    // near-certain; pin the RNG so the roll (23) lands.
    let mut world = offensive_item_world(500, 42);
    world.actors[1].battle.hp = 10;
    world.rng_state = 0;
    world.party.inventory.insert(0x11, 1); // Genocide Crystal (capture).
    world.battle.item_menu = Some(world.build_battle_item_session());

    world.set_pad(0);
    world.settle_battle_pad_hold();
    world.set_pad(PadButton::Cross.mask());
    world.tick_battle_item_menu(); // item -> target (lands on enemy)
    take_commit_begin(&mut world);
    world.set_pad(0);
    world.settle_battle_pad_hold();
    world.set_pad(PadButton::Cross.mask());
    world.tick_battle_item_menu(); // confirm enemy
    take_commit_begin(&mut world);

    assert_eq!(
        world.actors[1].battle.liveness, 0,
        "captured monster downed"
    );
    assert_eq!(
        world.drain_battle_captures(),
        vec![42],
        "monster id logged for post-battle Seru learning"
    );
}

#[test]
fn battle_item_escape_returns_to_field() {
    use legaia_engine_system::input::PadButton;

    let mut world = offensive_item_world(500, 7);
    world.party.inventory.insert(0x12, 1); // Goblin Foot (escape).
    world.battle.item_menu = Some(world.build_battle_item_session());

    world.set_pad(0);
    world.settle_battle_pad_hold();
    world.set_pad(PadButton::Cross.mask());
    world.tick_battle_item_menu(); // item -> target
    take_commit_begin(&mut world);
    world.set_pad(0);
    world.settle_battle_pad_hold();
    world.set_pad(PadButton::Cross.mask());
    world.tick_battle_item_menu(); // confirm
    take_commit_begin(&mut world);

    // Retail does not leave the battle on the confirm frame: the `0x66`
    // teardown spawns the exit fade and parks the SM in the `0x67` hold, and
    // the results sequencer's escape arm then counts `ctx[+0x6CE]` up from
    // zero until `FUN_80046A20`'s `0x43` exit gate returns to the field
    // (`world::battle::victory`).
    assert_eq!(
        world.mode,
        SceneMode::Battle,
        "the exit hold keeps the battle scene up"
    );
    assert!(
        world.battle.battle_end_sequence_active(),
        "the escape arm is armed"
    );
    assert!(world.battle.item_menu.is_none(), "battle menus cleared");
    assert_eq!(
        world.party.inventory.get(&0x12).copied(),
        None,
        "item consumed"
    );
    let mut exit_tick = None;
    for i in 1..=(usize::from(World::VICTORY_EXIT_PHASE) + 16) {
        world.tick();
        if world.mode != SceneMode::Battle {
            exit_tick = Some(i);
            break;
        }
    }
    // The halfword climbs by the frame step once a pass and the gate reads
    // it on the pass after (`0x80046DAC` ahead of `jal 0x8004E568`): the
    // exit falls within two passes past `0x43` vsyncs.
    let exit = exit_tick.expect("the `0x43` gate fires");
    let step = usize::from(world.battle_frame_step());
    assert!(
        (usize::from(World::VICTORY_EXIT_PHASE)
            ..=usize::from(World::VICTORY_EXIT_PHASE) + 2 * step)
            .contains(&exit),
        "the `0x43` gate fires the pass after the phase halfword reaches it (tick {exit}, step {step})"
    );
    assert_eq!(world.mode, SceneMode::Field, "escaped back to the field");
    assert!(!world.battle.escaped, "escape flag reset by finish_battle");
}

#[test]
fn battle_magic_cast_damages_monster_spends_mp_and_cycles_turn() {
    use legaia_engine_battle::spells::SpellCatalog;
    use legaia_engine_battle_vm::battle_action::ActionState;
    use legaia_engine_system::input::PadButton;

    let mut world = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: 1,
            ..Default::default()
        },
        ..World::default()
    };
    world.battle.player_driven = true;
    world.mode = SceneMode::Battle;
    world.set_spell_catalog(SpellCatalog::vanilla());
    // Caster with a magic stat + MP; one monster.
    world.actors[0].battle.max_hp = 200;
    world.actors[0].battle.hp = 200;
    world.actors[0].battle.mp = 50;
    world.actors[0].battle.liveness = 1;
    world.battle.set_battle_magic(0, 100);
    world.actors[1].battle.max_hp = 300;
    world.actors[1].battle.hp = 300;
    world.actors[1].battle.liveness = 1;
    // Give the caster a learned offensive spell: Flame (0x20, 5 MP).
    let mut party = legaia_save::Party::zeroed(1);
    let mut list = party.members[0].spell_list();
    list.count = 1;
    list.ids[0] = 0x20;
    party.members[0].set_spell_list(list);
    world.party.roster = party;

    // Open the spell submenu for the caster.
    world.battle_ctx.active_actor = 0;
    world.battle.spell_menu = world.build_battle_spell_session(0);
    {
        let m = world.battle.spell_menu.as_ref().expect("spell menu built");
        assert_eq!(m.spells.len(), 1, "one learned spell");
        assert!(m.spells[0].affordable, "50 MP covers a 5 MP spell");
    }

    // Frame 1: Cross opens the target cursor on the lone monster.
    world.set_pad(0);
    world.settle_battle_pad_hold();
    world.set_pad(PadButton::Cross.mask());
    world.tick_battle_spell_menu();
    take_commit_begin(&mut world);
    assert!(world.battle.spell_menu.is_some(), "still picking a target");

    // Frame 2: Cross confirms the monster; the confirm arms the action SM's
    // Magic band (nothing lands yet - retail's confirm commits the action,
    // the band charges the MP at 0x28 and the outcome folds at its seam).
    world.set_pad(0);
    world.settle_battle_pad_hold();
    world.set_pad(PadButton::Cross.mask());
    world.tick_battle_spell_menu();
    take_commit_begin(&mut world);

    assert!(world.battle.spell_menu.is_none(), "spell menu closed");
    assert_eq!(world.battle_ctx.action_state, ActionState::Begin.as_byte());
    assert_eq!(
        world.actors[0].battle.mp, 50,
        "nothing charged at the confirm"
    );
    assert_eq!(
        world.actors[1].battle.hp, 300,
        "nothing landed at the confirm"
    );
    tick_until_cast_folds(&mut world);
    assert_eq!(world.actors[0].battle.mp, 45, "5 MP spent on Flame, once");
    assert!(
        world.actors[1].battle.hp < 300,
        "Flame should have damaged the monster"
    );
    assert!(
        world.battle_ctx.action_state >= ActionState::MagicAnimChain.as_byte(),
        "the fold is the band's 0x29 exit, not the confirm"
    );
    let fx = world.drain_battle_hit_fx();
    assert_eq!(fx.len(), 1);
    assert!(!fx[0].is_heal, "offensive spell is damage, not heal");
    assert_eq!(fx[0].target_slot, 1);
}

#[test]
fn silenced_caster_cannot_open_the_magic_submenu() {
    use legaia_engine_battle::spells::SpellCatalog;
    use legaia_engine_battle_vm::status_effects::StatusKind;

    let mut world = World::new();
    world.mode = SceneMode::Battle;
    world.set_spell_catalog(SpellCatalog::vanilla());
    world.actors[0].battle.mp = 50;
    world.actors[0].battle.liveness = 1;
    world.battle.set_battle_magic(0, 100);
    // A learned offensive spell, so the submenu would build absent any status.
    let mut party = legaia_save::Party::zeroed(1);
    let mut list = party.members[0].spell_list();
    list.count = 1;
    list.ids[0] = 0x20;
    party.members[0].set_spell_list(list);
    world.party.roster = party;

    // No status: the Magic submenu builds.
    assert!(
        world.build_battle_spell_session(0).is_some(),
        "control: an unafflicted caster can open Magic"
    );

    // Curse: the submenu refuses to open, so the caller bounces the player
    // back to the command menu (the party-side mirror of the monster path).
    world
        .battle
        .status_effects
        .apply_with_duration(0, StatusKind::Curse, 4);
    assert!(
        world.build_battle_spell_session(0).is_none(),
        "a silenced caster must not open the Magic submenu"
    );
}

#[test]
fn battle_magic_cast_applies_mp_half_ability_bit() {
    use legaia_engine_battle::spells::SpellCatalog;
    use legaia_engine_system::input::PadButton;

    let mut world = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: 1,
            ..Default::default()
        },
        ..World::default()
    };
    world.battle.player_driven = true;
    world.mode = SceneMode::Battle;
    world.set_spell_catalog(SpellCatalog::vanilla());
    world.actors[0].battle.max_hp = 200;
    world.actors[0].battle.hp = 200;
    world.actors[0].battle.mp = 50;
    world.actors[0].battle.liveness = 1;
    world.battle.set_battle_magic(0, 100);
    world.actors[1].battle.max_hp = 300;
    world.actors[1].battle.hp = 300;
    world.actors[1].battle.liveness = 1;
    // MP-half accessory bit (0x20) on the caster's character record.
    world.party.character_ability_bits[0] = 0x20;

    let mut party = legaia_save::Party::zeroed(1);
    let mut list = party.members[0].spell_list();
    list.count = 1;
    list.ids[0] = 0x20; // Flame, 5 MP
    party.members[0].set_spell_list(list);
    world.party.roster = party;

    world.battle_ctx.active_actor = 0;
    world.battle.spell_menu = world.build_battle_spell_session(0);

    world.set_pad(0);
    world.settle_battle_pad_hold();
    world.set_pad(PadButton::Cross.mask());
    world.tick_battle_spell_menu();
    take_commit_begin(&mut world);
    world.set_pad(0);
    world.settle_battle_pad_hold();
    world.set_pad(PadButton::Cross.mask());
    world.tick_battle_spell_menu();
    take_commit_begin(&mut world);
    // The band's 0x28 charges the cost.
    tick_until_cast_folds(&mut world);

    // Flame is 5 MP; the MP-half bit charges `5 - (5>>1) = 3` (retail rounds
    // up on odd costs, not floor 5/2 = 2), so 50 -> 47 (vs 45 flat).
    assert_eq!(
        world.actors[0].battle.mp, 47,
        "MP-half ability bit should reduce the live-cast cost by half (round up)"
    );
}

#[test]
fn refresh_party_ability_bits_derives_and_propagates_party_wide() {
    use legaia_engine_battle::accessory_passives::AccessoryPassives;

    let mut world = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: 2,
            ..Default::default()
        },
        ..World::default()
    };
    // Synthetic catalog: item 0x50 grants wearer-only passive 0x05 (the
    // MP-half bit 0x20); item 0x51 grants party-wide passive 0x0E.
    world.set_accessory_passives(AccessoryPassives::from_entries(
        [(0x50, 0x05), (0x51, 0x0E)],
        [0x0E],
    ));
    let mut party = legaia_save::Party::zeroed(2);
    let mut eq = party.members[0].equipment();
    eq.slots[7] = 0x50;
    party.members[0].set_equipment(eq);
    let mut eq = party.members[1].equipment();
    eq.slots[5] = 0x51;
    party.members[1].set_equipment(eq);
    world.party.roster = party;

    world.refresh_party_ability_bits();

    // Wearer-only bit lands on member 0 only.
    assert_eq!(world.party.character_ability_bits[0] & 0x20, 0x20);
    assert_eq!(world.party.character_ability_bits[1] & 0x20, 0);
    // Party-wide bit (index 0x0E) propagates into every member's effective
    // mask, and into the global mask (the FUN_800431D0 port).
    assert_eq!(
        world.party.character_ability_bits[0] & (1 << 0x0E),
        1 << 0x0E
    );
    assert_eq!(
        world.party.character_ability_bits[1] & (1 << 0x0E),
        1 << 0x0E
    );
    assert!(world.party_has_ability(0x0E));
    assert!(!world.party_has_ability(0x06));
    // The record-side bitfield is rebuilt with each wearer's OWN bits.
    assert_eq!(world.party.roster.members[0].ability_bits()[0], 0x20);
    assert_eq!(world.party.roster.members[1].ability_bits()[1], 0x40); // bit 14
}

/// `FUN_80042558` walks the three character records with no active-member
/// test (`0x80042D8C..0x80042D94`), so a member who has left the party keeps
/// a rebuilt bitfield and still feeds the global mask.
#[test]
fn refresh_party_ability_bits_walks_records_outside_the_party() {
    use legaia_engine_battle::accessory_passives::AccessoryPassives;

    let mut world = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: 1,
            ..Default::default()
        },
        ..World::default()
    };
    world.set_accessory_passives(AccessoryPassives::from_entries(
        [(0x50, 0x05), (0x51, 0x0E)],
        [0x0E],
    ));
    let mut party = legaia_save::Party::zeroed(3);
    let mut eq = party.members[2].equipment();
    eq.slots[5] = 0x51;
    party.members[2].set_equipment(eq);
    world.party.roster = party;

    world.refresh_party_ability_bits();

    assert_eq!(world.party.roster.members[2].ability_bits()[1], 0x40); // bit 14
    assert!(world.party_has_ability(0x0E));
    // The lone active member sees the party-wide bit through the global mask.
    assert_eq!(
        world.party.character_ability_bits[0] & (1 << 0x0E),
        1 << 0x0E
    );
}

#[test]
fn refresh_party_ability_bits_noops_without_a_catalog() {
    let mut world = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: 1,
            ..Default::default()
        },
        ..World::default()
    };
    world.party.roster = legaia_save::Party::zeroed(1);
    // Synthetic setups write the bits directly; an empty catalog must not
    // clobber them.
    world.party.character_ability_bits[0] = 0x20;
    world.refresh_party_ability_bits();
    assert_eq!(world.party.character_ability_bits[0], 0x20);
}

#[test]
fn seed_party_battle_stats_applies_accessory_stat_and_hp_boosts() {
    use legaia_engine_battle::accessory_passives::AccessoryPassives;

    let mut world = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: 1,
            ..Default::default()
        },
        ..World::default()
    };
    // Item 0x52 grants passive 0x06 (ATK +20%); item 0x53 grants passive
    // 0x00 (max HP +10%).
    world.set_accessory_passives(AccessoryPassives::from_entries(
        [(0x52, 0x06), (0x53, 0x00)],
        [],
    ));
    let mut party = legaia_save::Party::zeroed(1);
    let rec = &mut party.members[0];
    rec.set_record_stats(legaia_save::character::RecordStats {
        hp_max: 100,
        mp_max: 30,
        cap_constant: 100,
        agl: 40,
        atk: 100,
        udf: 50,
        ldf: 60,
        spd: 35,
        int: 20,
    });
    rec.set_live_stats(legaia_save::character::LiveStats {
        agl: 40,
        atk: 100,
        udf: 50,
        ldf: 60,
        spd: 35,
        int: 20,
    });
    let mut eq = rec.equipment();
    eq.slots[6] = 0x52;
    eq.slots[7] = 0x53;
    rec.set_equipment(eq);
    let mut hms = rec.hp_mp_sp();
    hms.hp_cur = 100;
    hms.hp_max = 100;
    rec.set_hp_mp_sp(hms);
    world.load_party(party);

    world.seed_party_battle_stats();

    // ATK +20% of the base: 100 + 100/5 = 120.
    assert_eq!(world.battle.attack[0], 120);
    // Max HP +10% of the base, applied to the live battle actor.
    assert_eq!(world.actors[0].battle.max_hp, 110);
    // The ability bits are populated for the MP-cost consumers.
    assert_eq!(world.party.character_ability_bits[0] & 0x41, 0x41); // bits 0 + 6
}

#[test]
fn battle_magic_buff_raises_scalar_refreshes_and_expires() {
    use legaia_engine_battle::spells::{BuffStat, SpellOutcome};

    let mut world = World::default();
    world.battle.set_battle_attack(0, 50);

    // Power Up: retail stat-up is the x6/5 ramp (50 -> 60), not a flat +20.
    world.fold_spell_outcome(SpellOutcome::Buff {
        target: 0,
        stat: BuffStat::Attack,
        magnitude: 20,
        turns: 2,
    });
    assert_eq!(
        world.battle.attack[0], 60,
        "stat-up ramps the scalar by x6/5"
    );
    assert_eq!(world.battle.buffs.len(), 1);

    // Re-casting refreshes (reverts the old delta first, so the ramp re-applies
    // from the base 50 -> 60, no compounding).
    world.fold_spell_outcome(SpellOutcome::Buff {
        target: 0,
        stat: BuffStat::Attack,
        magnitude: 20,
        turns: 2,
    });
    assert_eq!(
        world.battle.attack[0], 60,
        "refresh does not compound the ramp"
    );
    assert_eq!(world.battle.buffs.len(), 1);

    // Ages one turn per the buffed actor's turn; expires on the 2nd.
    world.battle.tick_battle_buffs_on_turn(0);
    assert_eq!(world.battle.attack[0], 60);
    world.battle.tick_battle_buffs_on_turn(0);
    assert_eq!(
        world.battle.attack[0], 50,
        "expiry reverts the ramp delta exactly"
    );
    assert!(world.battle.buffs.is_empty());
}

#[test]
fn battle_magic_buff_ramp_is_multiplicative_not_additive() {
    use legaia_engine_battle::spells::{BuffStat, SpellOutcome};

    let mut world = World::default();
    // At a 200 scalar the retail x6/5 ramp (->240) diverges from a flat +20
    // (->220): proves the live buff is multiplicative, not additive.
    world.battle.set_battle_magic(1, 200);
    world.fold_spell_outcome(SpellOutcome::Buff {
        target: 1,
        stat: BuffStat::MagicAttack,
        magnitude: 20,
        turns: 1,
    });
    assert_eq!(world.battle.magic[1], 240, "x6/5 ramp, not flat +20");
    world.battle.tick_battle_buffs_on_turn(1);
    assert_eq!(world.battle.magic[1], 200, "ramp delta reverts exactly");

    // The ramp clamps at 0xFFFF (buff_ramp ceiling) without overflow.
    world.battle.set_battle_attack(2, 60_000);
    world.fold_spell_outcome(SpellOutcome::Buff {
        target: 2,
        stat: BuffStat::Attack,
        magnitude: 20,
        turns: 1,
    });
    assert_eq!(world.battle.attack[2], 0xFFFF, "ramp clamps at u16 max");
    world.battle.tick_battle_buffs_on_turn(2);
    assert_eq!(
        world.battle.attack[2], 60_000,
        "clamped delta still reverts"
    );
}

#[test]
fn battle_magic_debuff_saturates_at_zero_and_reverts_exactly() {
    use legaia_engine_battle::spells::{BuffStat, SpellOutcome};

    let mut world = World::default();
    // Power Down on an enemy with a small attack: -25 saturates the u16
    // scalar at 0, and the recorded delta is the actual change (-10).
    world.battle.set_battle_attack(3, 10);
    world.fold_spell_outcome(SpellOutcome::Buff {
        target: 3,
        stat: BuffStat::Attack,
        magnitude: -25,
        turns: 1,
    });
    assert_eq!(world.battle.attack[3], 0, "debuff saturates at zero");

    // One tick expires it; the exact -10 delta is reverted back to 10.
    world.battle.tick_battle_buffs_on_turn(3);
    assert_eq!(world.battle.attack[3], 10);
    assert!(world.battle.buffs.is_empty());
}

#[test]
fn battle_magic_capture_downs_a_weakened_monster_and_logs_the_id() {
    use legaia_engine_battle::spells::SpellOutcome;

    let mut world = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: 1,
            ..Default::default()
        },
        ..World::default()
    };
    world.mode = SceneMode::Battle;
    // Seed 83 -> first retail draw `(s' >> 16) & 0x7FFF` = 21323 with
    // `s' = 83 * 0x41C64E6D + 0x3039`, and `21323 % 100 == 23`.
    world.rng_state = 83;
    world.actors[1].battle.max_hp = 100;
    world.actors[1].battle.hp = 10; // missing 90
    world.actors[1].battle.liveness = 1;
    world.actors[1].battle_monster_id = Some(42);

    // hit_pct 60, missing 90/100 -> effective 54; roll 23 < 54 -> captured.
    world.fold_spell_outcome(SpellOutcome::CaptureRoll {
        target: 1,
        hit_pct: 60,
    });
    assert_eq!(
        world.actors[1].battle.liveness, 0,
        "captured monster is downed"
    );
    assert_eq!(world.actors[1].battle.hp, 0);
    assert_eq!(world.drain_battle_captures(), vec![42]);

    // A near-full-HP monster has a tiny effective chance -> the same roll
    // misses and the monster is untouched.
    let mut world = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: 1,
            ..Default::default()
        },
        ..World::default()
    };
    world.mode = SceneMode::Battle;
    world.rng_state = 6; // roll 23
    world.actors[1].battle.max_hp = 100;
    world.actors[1].battle.hp = 95; // missing 5 -> effective 3
    world.actors[1].battle.liveness = 1;
    world.actors[1].battle_monster_id = Some(7);
    world.fold_spell_outcome(SpellOutcome::CaptureRoll {
        target: 1,
        hit_pct: 60,
    });
    assert_eq!(
        world.actors[1].battle.liveness, 1,
        "healthy monster resists"
    );
    assert!(world.seru.battle_captures.is_empty());
}

#[test]
fn battle_magic_escape_returns_to_field() {
    use legaia_engine_battle::spells::SpellCatalog;
    use legaia_engine_system::input::PadButton;

    let mut world = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: 1,
            ..Default::default()
        },
        ..World::default()
    };
    world.battle.player_driven = true;
    world.mode = SceneMode::Battle;
    world.actors[0].battle.max_hp = 100;
    world.actors[0].battle.hp = 100;
    world.actors[0].battle.mp = 20;
    world.actors[0].battle.liveness = 1;
    world.actors[1].battle.max_hp = 200;
    world.actors[1].battle.hp = 200;
    world.actors[1].battle.liveness = 1;
    world.tables.spell_catalog = SpellCatalog::vanilla();

    // Open the spell submenu with Warp (0x41, SelfOnly escape) learned.
    world.battle_ctx.active_actor = 0;
    world.battle.spell_menu = Some(legaia_engine_battle::battle_magic::BattleSpellSession::new(
        0,
        0,
        &[0x41],
        &world.tables.spell_catalog,
        20,
        0,
    ));

    // SelfOnly target resolves immediately, so one Cross commits Warp; the
    // band folds it at its 0x29 exit and the live loop ends the encounter
    // on that frame.
    world.set_pad(0);
    world.settle_battle_pad_hold();
    world.set_pad(PadButton::Cross.mask());
    world.tick_battle_spell_menu();
    take_commit_begin(&mut world);
    assert_eq!(
        world.mode,
        SceneMode::Battle,
        "the confirm only arms the band"
    );
    tick_until_cast_folds(&mut world);
    world.set_pad(0);

    // Same exit hold as the escape item: the field returns through the
    // sequencer's `0x67` arm, `VICTORY_EXIT_PHASE` ticks later.
    assert_eq!(
        world.mode,
        SceneMode::Battle,
        "the exit hold keeps the battle scene up"
    );
    assert!(
        world.battle.battle_end_sequence_active(),
        "the escape arm is armed"
    );
    assert!(
        world.battle.spell_menu.is_none(),
        "submenu dropped on escape"
    );
    let mut exit_tick = None;
    for i in 1..=(usize::from(World::VICTORY_EXIT_PHASE) + 16) {
        world.tick();
        if world.mode != SceneMode::Battle {
            exit_tick = Some(i);
            break;
        }
    }
    // The halfword climbs by the frame step once a pass and the gate reads
    // it on the pass after (`0x80046DAC` ahead of `jal 0x8004E568`): the
    // exit falls within two passes past `0x43` vsyncs.
    let exit = exit_tick.expect("the `0x43` gate fires");
    let step = usize::from(world.battle_frame_step());
    assert!(
        (usize::from(World::VICTORY_EXIT_PHASE)
            ..=usize::from(World::VICTORY_EXIT_PHASE) + 2 * step)
            .contains(&exit),
        "the `0x43` gate fires the pass after the phase halfword reaches it (tick {exit}, step {step})"
    );
    assert_eq!(world.mode, SceneMode::Field, "escape returns to the field");
    assert!(
        !world.battle.escaped,
        "escape flag cleared by finish_battle"
    );
    assert!(world.battle.last_rewards.is_none(), "escape grants no loot");
}

/// A capture roll aimed at a party seat (a monster cast the boot catalog
/// resolves to the demo "Reseal") never downs it: only a monster is captured.
/// The roll is still drawn, so the rand stream matches the monster case.
#[test]
fn a_capture_roll_never_downs_a_party_member() {
    use legaia_engine_battle::spells::SpellOutcome;

    let mut world = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: 1,
            ..Default::default()
        },
        ..World::default()
    };
    world.mode = SceneMode::Battle;
    world.rng_state = 6; // roll 23
    world.actors[0].battle.max_hp = 100;
    world.actors[0].battle.hp = 10;
    world.actors[0].battle.liveness = 1;
    world.fold_spell_outcome(SpellOutcome::CaptureRoll {
        target: 0,
        hit_pct: 60,
    });
    assert_eq!(world.actors[0].battle.hp, 10);
    assert_eq!(world.actors[0].battle.liveness, 1);
    assert!(world.drain_battle_captures().is_empty());
    assert_ne!(world.rng_state, 6, "the roll is drawn");
}

/// A Talisman teaches its summon while it is worn and parks it when it comes
/// off; a final-form Ra-Seru's summon arrives through op `0x3B`'s rebuild and
/// stays (`FUN_80042558`, `0x80042714..0x80042990`).
#[test]
fn worn_gear_teaches_and_parks_its_summon() {
    use legaia_engine_battle::accessory_passives::AccessoryPassives;

    let mut world = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: 1,
            ..Default::default()
        },
        ..World::default()
    };
    world.set_accessory_passives(AccessoryPassives::from_entries([(0x50, 0x05)], []));
    world.party.roster = legaia_save::Party::zeroed(1);
    let wear = |world: &mut World, slot: usize, item: u8| {
        let rec = &mut world.party.roster.members[0];
        let mut eq = rec.equipment();
        eq.slots[slot] = item;
        rec.set_equipment(eq);
        world.refresh_party_ability_bits();
    };

    wear(&mut world, 6, 0x72);
    let list = world.party.roster.members[0].spell_list();
    assert_eq!((list.count, list.ids[0], list.levels[0]), (1, 0x9A, 1));

    // The spell gained a level; taking the Talisman off parks it.
    world.party.roster.members[0].raw[0x161] = 4;
    wear(&mut world, 6, 0);
    assert_eq!(world.party.roster.members[0].spell_list().count, 0);
    assert_eq!(world.party.roster.members[0].raw[0x2B0 + 5], 4);

    // Meta comes in from Palma's stash slot, and nothing revokes it.
    wear(&mut world, 3, 0x09);
    wear(&mut world, 3, 0);
    let list = world.party.roster.members[0].spell_list();
    assert_eq!((list.count, list.ids[0], list.levels[0]), (1, 0x9E, 4));
}

/// A Power Ring's bit raises the live ATK off the base, and taking it off drops
/// it again, so the status screen and the turn order read what is worn.
#[test]
fn an_accessory_percent_moves_the_live_window_both_ways() {
    use legaia_engine_battle::accessory_passives::AccessoryPassives;

    let mut world = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: 1,
            ..Default::default()
        },
        ..World::default()
    };
    world.set_accessory_passives(AccessoryPassives::from_entries([(0x50, 0x06)], []));
    let mut party = legaia_save::Party::zeroed(1);
    let mut base = party.members[0].record_stats();
    base.hp_max = 100;
    base.atk = 53;
    party.members[0].set_record_stats(base);
    world.party.roster = party;

    let mut eq = world.party.roster.members[0].equipment();
    eq.slots[5] = 0x50;
    world.party.roster.members[0].set_equipment(eq);
    world.refresh_party_ability_bits();
    assert_eq!(world.party.roster.members[0].live_stats().atk, 53 + 10);

    eq.slots[5] = 0;
    world.party.roster.members[0].set_equipment(eq);
    world.refresh_party_ability_bits();
    assert_eq!(world.party.roster.members[0].live_stats().atk, 53);
}

/// The one-ally item sub-cursor (`0x64`) opens on the caster's own seat
/// (`0x801D1988..0x801D19A0`) - not on the member the heal would help most -
/// and steps the seat up on Left (`0x801D2C34`) and down on Right
/// (`0x801D2CC4`), wrapping on the party count.
#[test]
fn ally_item_cursor_opens_on_the_caster_and_left_steps_the_seat_up() {
    use legaia_engine_menus::inventory_use::InventoryUseState;
    use legaia_engine_system::input::PadButton;

    let mut world = offensive_item_world(500, 7);
    world.party.party_count = 3;
    // Three members (engine slots 0..=2), the monster moved to slot 3.
    for i in 0..3 {
        world.actors[i].battle.max_hp = 200;
        world.actors[i].battle.hp = 200;
        world.actors[i].battle.liveness = 1;
        world.actors[i].battle_monster_id = None;
    }
    world.actors[0].battle.hp = 20; // the member a heal would help most
    world.actors[3].battle.max_hp = 500;
    world.actors[3].battle.hp = 500;
    world.actors[3].battle.liveness = 1;
    world.actors[3].battle_monster_id = Some(7);
    world.battle_ctx.active_actor = 1;
    world.party.inventory.insert(0x01, 1);
    world.battle.item_menu = Some(world.build_battle_item_session());

    let press = |world: &mut World, b: PadButton| {
        world.set_pad(0);
        world.settle_battle_pad_hold();
        world.set_pad(b.mask());
        world.tick_battle_item_menu();
        let m = world.battle.item_menu.as_ref().expect("menu still open");
        match m.state {
            InventoryUseState::TargetSelect { cursor, .. } => m.targets[cursor].slot,
            other => panic!("expected TargetSelect, got {other:?}"),
        }
    };
    assert_eq!(
        press(&mut world, PadButton::Cross),
        1,
        "opens on the caster"
    );
    assert_eq!(press(&mut world, PadButton::Left), 2, "Left: seat + 1");
    assert_eq!(
        press(&mut world, PadButton::Left),
        0,
        "wraps at the party count"
    );
    assert_eq!(
        press(&mut world, PadButton::Right),
        2,
        "Right: seat - 1, wrapping"
    );
    assert_eq!(press(&mut world, PadButton::Right), 1);

    // The step's glides stand at flag 1, so the flow dispatches nothing until
    // they land: on retail a Right tapped every six vsyncs steps the seat
    // once in twenty or so.
    assert!(world.battle.battle_command_pad_held());

    // A press parked inside the hold is the next dispatched pass's word.
    world.set_pad(0);
    world.settle_battle_pad_hold();
    world.battle.command_pad_buffer = Some(
        legaia_engine_battle_menus::battle_input::BattleCommandInput {
            left: true,
            ..Default::default()
        },
    );
    world.tick_battle_item_menu();
    let m = world.battle.item_menu.as_ref().expect("menu still open");
    assert!(
        matches!(m.state, InventoryUseState::TargetSelect { cursor, .. } if m.targets[cursor].slot == 2),
        "the parked Left steps the seat"
    );
    assert!(world.battle.command_pad_buffer.is_none());
}

/// The one-enemy spell cursor opens on the caster's current target when it
/// is a standing monster seat, as the Attack cursor does: retail's magic
/// window keeps a monster-seat `+0x1DD` (`0x801D1C84..0x801D1C94`) and the
/// ring builder starts the cursor there; anything else re-picks the first
/// living monster.
#[test]
fn the_spell_target_cursor_opens_on_the_casters_target() {
    use legaia_engine_battle::battle_magic::SpellPhase;
    use legaia_engine_battle::spells::SpellCatalog;
    use legaia_engine_battle::target_picker::{CursorRow, PickerState};
    use legaia_engine_system::input::PadButton;

    for (own, want) in [(3u8, 2u8), (2, 1), (0, 0), (8, 0)] {
        let mut world = World {
            party: legaia_engine_menus::party_state::PartyState {
                party_count: 1,
                ..Default::default()
            },
            ..World::default()
        };
        world.battle.player_driven = true;
        world.mode = SceneMode::Battle;
        world.set_spell_catalog(SpellCatalog::vanilla());
        world.actors[0].battle.max_hp = 200;
        world.actors[0].battle.hp = 200;
        world.actors[0].battle.mp = 50;
        world.actors[0].battle.liveness = 1;
        for m in 1..4 {
            world.actors[m].battle.max_hp = 300;
            world.actors[m].battle.hp = 300;
            world.actors[m].battle.liveness = 1;
        }
        world.actors[0].battle.active_target = own;
        let mut party = legaia_save::Party::zeroed(1);
        let mut list = party.members[0].spell_list();
        list.count = 1;
        list.ids[0] = 0x20;
        party.members[0].set_spell_list(list);
        world.party.roster = party;
        world.battle_ctx.active_actor = 0;
        world.battle.spell_menu = world.build_battle_spell_session(0);
        world.set_pad(0);
        world.settle_battle_pad_hold();
        world.set_pad(PadButton::Cross.mask());
        world.tick_battle_spell_menu();
        let state = match world.battle.spell_menu.as_ref().map(|m| &m.phase) {
            Some(SpellPhase::Targeting { picker, .. }) => picker.state(),
            other => panic!("own {own}: expected the target cursor, got {other:?}"),
        };
        assert_eq!(
            state,
            PickerState::Cursor {
                row: CursorRow::Enemy,
                slot: want
            },
            "own {own}"
        );
    }
}

/// A worn accessory the `4C 52` fallback strips (`FUN_800430AC`, no rebuild)
/// keeps its passive until something re-bakes; the MAN loader does on every
/// scene entry (`jal 0x80042558` at `0x8003B2B8`).
#[test]
fn a_stripped_accessorys_passive_lasts_until_the_next_scene_load() {
    use legaia_engine_battle::accessory_passives::AccessoryPassives;

    let mut world = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: 1,
            ..Default::default()
        },
        ..World::default()
    };
    world.set_accessory_passives(AccessoryPassives::from_entries([(0x51, 0x0E)], [0x0E]));
    let mut party = legaia_save::Party::zeroed(1);
    let mut eq = party.members[0].equipment();
    eq.slots[5] = 0x51;
    party.members[0].set_equipment(eq);
    world.party.roster = party;
    world.refresh_party_ability_bits();
    assert!(world.party_has_ability(0x0E));

    // The story takes it off: the slot empties, the baked bits do not.
    let present = world.present_party_list();
    legaia_engine_menus::equipment::party_unequip_accessory_by_id(
        &mut world.party.roster,
        &present,
        0x51,
    );
    assert_eq!(world.party.roster.members[0].equipment().slots[5], 0);
    assert!(world.party_has_ability(0x0E), "no rebuild on the strip");

    world.man_load_equipment_rebake();
    assert!(
        !world.party_has_ability(0x0E),
        "the next scene load re-bakes from the slots"
    );
}

/// A one-member, one-monster world holding a Point Card with a 100-point
/// bank, the member's stored target left on its own seat (a heal last turn).
fn point_card_world(cursor_fix: bool) -> World {
    let mut world = offensive_item_world(500, 7);
    let mut cat = full_test_catalog();
    cat.insert(legaia_engine_menus::items::ItemEntry {
        id: 0xFE,
        name: "Point Card",
        effect: legaia_engine_menus::items::ItemEffect::PointCardStrike,
        usable_in_battle: true,
        usable_in_field: false,
    });
    world.set_item_catalog(cat);
    world.party.inventory.insert(0xFE, 1);
    world.minigames.point_card = 100;
    world.actors[0].battle.active_target = 0;
    world.toggles.enemy_item_cursor_fix = cursor_fix;
    world.battle.item_menu = Some(world.build_battle_item_session());
    world
}

fn item_press(world: &mut World, b: legaia_engine_system::input::PadButton) {
    world.set_pad(0);
    world.settle_battle_pad_hold();
    world.set_pad(b.mask());
    world.tick_battle_item_menu();
    take_commit_begin(world);
}

fn item_cursor(world: &World) -> usize {
    match world.battle.item_menu.as_ref().map(|m| m.state) {
        Some(legaia_engine_menus::inventory_use::InventoryUseState::TargetSelect {
            cursor,
            ..
        }) => cursor,
        other => panic!("expected TargetSelect, got {other:?}"),
    }
}

/// Retail's single-enemy picker (fix off): the ring's head is the stored
/// target, the member's own seat, so Left from the monster steps onto the
/// ally and the confirm spends the card on them - HP drops with no readout
/// seed, which is the state-`0x51` park the Point Card softlock is.
#[test]
fn retail_point_card_cursor_reaches_the_ally_and_strikes_them() {
    use legaia_engine_system::input::PadButton;
    let mut world = point_card_world(false);
    item_press(&mut world, PadButton::Cross);
    assert_eq!(item_cursor(&world), 1, "the picker opens on the monster");
    item_press(&mut world, PadButton::Left);
    assert_eq!(item_cursor(&world), 0, "Left steps back onto the ally");
    let display_before = world.actors[0].battle.hp_bar_pending;
    item_press(&mut world, PadButton::Cross);
    assert!(
        world.battle.item_menu.is_none(),
        "the confirm took the ally"
    );
    assert_eq!(world.actors[0].battle.active_target, 0);
    let pending = world.battle.round_flow.pending.first().cloned().flatten();
    // The strike lands when the Item band runs; drive the applier as state
    // `0x3F` does and read the ally's HP and readout.
    let _ = pending;
    world.apply_battle_item(0xFE, 0);
    assert_eq!(world.actors[0].battle.hp, 100, "200 - the 100-point bank");
    assert_eq!(world.actors[1].battle.hp, 500, "the monster is untouched");
    assert_eq!(
        world.actors[0].battle.hp_bar_pending, display_before,
        "no readout seed: the bar is left behind live HP"
    );
}

/// The Point Card aimed at an ally through the retail cursor, then the Done
/// band of the user's own action (`+0x1DD` on the struck seat). A pad-only
/// retail run parks there with the countdown at `0x3C`
/// (`scripts/pcsx-redux/autorun_point_card_ally_pad.lua`). The readout guard
/// alone lets the action end; only retail's exact setting holds it. A lethal
/// hit and a survivable one take the same path.
#[test]
fn a_point_card_on_an_ally_ends_the_action_with_the_readout_guard() {
    use legaia_engine_battle_vm::battle_action::{ActionState, StepOutcome};
    use legaia_engine_system::input::PadButton;
    let exit_frame = |bank: i32, guard: bool| {
        let mut world = point_card_world(false);
        world.toggles.hp_readout_guard = guard;
        world.minigames.point_card = bank;
        world.actors[0].battle.hp_display = Some(world.actors[0].battle.hp);
        item_press(&mut world, PadButton::Cross);
        item_press(&mut world, PadButton::Left);
        item_press(&mut world, PadButton::Cross);
        assert_eq!(world.actors[0].battle.active_target, 0);
        world.apply_battle_item(0xFE, 0);
        world.battle_ctx.active_actor = 0;
        world.battle_ctx.action_state = ActionState::DoneFadeDown.as_byte();
        world.battle_ctx.frame_timer = 0x3C;
        world.battle_ctx.menu_open = 0;
        let left = (0..1200).find(|_| {
            world.tick_battle_hp_bars();
            matches!(world.step_battle(), StepOutcome::Transition { .. })
        });
        (left, world.battle_ctx.frame_timer)
    };
    for bank in [100, 9999] {
        assert!(exit_frame(bank, true).0.is_some(), "bank {bank}: guarded");
        assert_eq!(
            exit_frame(bank, false),
            (None, 0x3C),
            "bank {bank}: retail parks with the countdown untouched"
        );
    }
}

/// A step that moved the item window's enemy cursor leaves the cancel unread
/// for the sixteen frames its glide runs (`beq s4,zero` at `0x801D2544`).
#[test]
fn the_item_enemy_cursors_cancel_waits_out_a_steps_glide() {
    use legaia_engine_menus::inventory_use::InventoryUseState;
    use legaia_engine_system::input::PadButton;
    let mut world = point_card_world(false);
    item_press(&mut world, PadButton::Cross);
    item_press(&mut world, PadButton::Left);
    assert_eq!(item_cursor(&world), 0, "the step moved");
    let taken = (1..=24).find(|_| {
        world.set_pad(0);
        world.set_pad(PadButton::Circle.mask());
        world.tick_battle_item_menu();
        !matches!(
            world.battle.item_menu.as_ref().map(|m| m.state),
            Some(InventoryUseState::TargetSelect { .. })
        )
    });
    assert_eq!(taken, Some(16));
}

/// The fix (default): the picker walks the monster row only; Left from the
/// lone monster stays on it.
#[test]
fn fixed_point_card_cursor_stays_on_the_monster_row() {
    use legaia_engine_system::input::PadButton;
    let mut world = point_card_world(true);
    item_press(&mut world, PadButton::Cross);
    assert_eq!(item_cursor(&world), 1);
    item_press(&mut world, PadButton::Left);
    assert_eq!(item_cursor(&world), 1, "no ally row on the enemy picker");
    assert!(
        World::default().toggles.enemy_item_cursor_fix,
        "on by default"
    );
}

/// The magic window's one-enemy sub-cursor `0x5C` stamps the target tint on
/// every pass it stands in (`FUN_801DA6B4` at `0x801D2590` / `0x801D277C`):
/// the pointed-at monster takes flag `5` at weight `0x1000`, and the cancel
/// back to the list clears it.
#[test]
fn magic_one_enemy_cursor_stamps_the_target_tint() {
    use legaia_engine_battle::spells::SpellCatalog;
    use legaia_engine_system::input::PadButton;

    let mut world = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: 1,
            ..Default::default()
        },
        ..World::default()
    };
    world.battle.player_driven = true;
    world.mode = SceneMode::Battle;
    world.actors[0].battle.max_hp = 100;
    world.actors[0].battle.hp = 100;
    world.actors[0].battle.mp = 20;
    world.actors[0].battle.liveness = 1;
    world.actors[1].active = true;
    world.actors[1].battle.max_hp = 200;
    world.actors[1].battle.hp = 200;
    world.actors[1].battle.liveness = 1;
    world.tables.spell_catalog = SpellCatalog::vanilla();
    world.battle_ctx.active_actor = 0;
    world.battle.spell_menu = Some(legaia_engine_battle::battle_magic::BattleSpellSession::new(
        0,
        0,
        &[0x20],
        &world.tables.spell_catalog,
        20,
        0,
    ));

    world.set_pad(0);
    world.settle_battle_pad_hold();
    world.set_pad(PadButton::Cross.mask());
    world.tick_battle_spell_menu();
    assert!(
        matches!(
            world.battle.spell_menu.as_ref().map(|m| &m.phase),
            Some(legaia_engine_battle::battle_magic::SpellPhase::Targeting { .. })
        ),
        "the commit raises the one-enemy cursor"
    );
    assert_eq!(world.actors[1].battle.render_flag, 5);
    assert_eq!(world.actors[1].battle.render_blend, 0x1000);

    world.set_pad(0);
    world.tick_battle_spell_menu();
    assert_eq!(
        world.actors[1].battle.render_flag, 5,
        "the tail stamps again"
    );

    world.set_pad(PadButton::Circle.mask());
    world.tick_battle_spell_menu();
    assert_eq!(
        world.actors[1].battle.render_flag, 0,
        "the cancel clears it"
    );
    assert_eq!(world.actors[1].battle.render_blend, 0);
}
