use super::*;
use legaia_engine_mode::mode::SceneMode;

fn live_battle_world_3v2() -> World {
    let mut world = World::new();
    world.party.party_count = 3;
    world.battle.player_driven = true;
    world.toggles.live_gameplay_loop = true;
    world.mode = SceneMode::Battle;
    for i in 0..5 {
        world.actors[i].active = true;
        world.actors[i].battle.liveness = 1;
        world.actors[i].battle.hp = 100;
        world.actors[i].battle.max_hp = 100;
    }
    world
}

#[test]
fn spirit_command_charges_ap_and_raises_the_guard_stance() {
    use legaia_engine_battle_menus::battle_input::{BattleCommandSession, CommandPhase};
    let mut world = live_battle_world_3v2();
    world.battle.command = Some(BattleCommandSession {
        actor: 0,
        party_slot: 0,
        no_escape: false,
        phase: CommandPhase::SpiritGuard,
    });
    world.tick_battle_command();
    take_commit_begin(&mut world);
    // The guard stance is up from the commit - retail's pending category
    // `+0x1DE = 4`, which every monster that dispatches ahead of this member
    // reads - while the AP charge is the Spirit band's own, at dispatch.
    assert!(
        world.battle.guarding[0],
        "guard stance raised at the commit"
    );
    assert!(
        !world.battle.ap_gauges[0].spirit_charged,
        "the AP charge waits for the member's dispatch"
    );
    // The commit walks the ring on to the next member that owes a command
    // (retail's ten-site idiom at `0x801D16AC`): slot 0's session does not
    // linger, slot 1's opens.
    let next = world
        .battle
        .command
        .as_ref()
        .expect("the ring walks on to the next member");
    assert_eq!(next.actor, 1, "slot 1 owes the next command");
    // The other two commit Spirit as well; the last commit begins the round
    // (`0x6E -> 0xFE`), and the execution band dispatches the party in slot
    // order (flat tokens - no SPD here), each Spirit band charging its own
    // gauge.
    for actor in 1..3u8 {
        world.battle.command = Some(BattleCommandSession {
            actor,
            party_slot: actor,
            no_escape: false,
            phase: CommandPhase::SpiritGuard,
        });
        world.tick_battle_command();
        take_commit_begin(&mut world);
    }
    assert!(
        world.battle.command.is_none(),
        "the last commit begins the round"
    );
    // Each Spirit turn is played by the action SM's spirit band
    // (`0x46..=0x48`: the charge clip and its holds) before the next member
    // dispatches, so the party's three turns take frames, not the Begin tick.
    for _ in 0..3000 {
        if world.battle_ctx.active_actor >= 3 {
            break;
        }
        world.tick();
    }
    for slot in 0..3 {
        assert!(
            world.battle.ap_gauges[slot].spirit_charged,
            "+5 AP spirit charge at slot {slot}'s dispatch"
        );
    }
    // Spirit consumes the turn: the cycle moved on past the party to the
    // monsters, none of which is left parked on slot 0.
    assert!(
        world.battle_ctx.active_actor >= 3,
        "the party's three Spirit turns are spent; a monster acts"
    );
}

#[test]
fn guard_stance_reduces_basic_attack_damage() {
    // Monster slot 3 strikes party slot 0. The melee kernel models the Spirit
    // stance as a **tripled guard roll** (`FUN_801EC3E4`, the defender's
    // `+0x1DE == 4` arm), not as the summon/arts finisher's damage halve - so
    // the assertion is a strict reduction, not an exact `>> 1`.
    let strike = |guarding: bool| -> u16 {
        let mut world = live_battle_world_3v2();
        world.rng_state = 0x1234_5678;
        world.battle.attack[3] = 200;
        world.battle.defense[0] = 40;
        world.actors[0].battle.max_hp = 9999;
        world.actors[0].battle.hp = 9999;
        world.actors[3].battle.active_target = 0;
        world.battle_ctx.active_actor = 3;
        world.battle.guarding[0] = guarding;
        world.apply_basic_attack();
        9999 - world.actors[0].battle.hp
    };
    let unguarded = strike(false);
    let guarded = strike(true);
    assert!(unguarded > 1, "the strike lands for real damage");
    assert!(
        guarded < unguarded,
        "the guard stance must reduce the hit: {guarded} !< {unguarded}"
    );
}

#[test]
fn enemy_agl_budget_drives_multi_strike_and_gates_on_agl() {
    use legaia_engine_battle::monster_catalog::{MonsterCatalog, MonsterDef};

    // A monster whose per-round AGL gauge (60) affords three 20-cost swings.
    let mut cat = MonsterCatalog::new();
    let mut def = MonsterDef::new(42, "Multi", 500, 30);
    def.agl = 60;
    def.action_costs = vec![20];
    cat.insert(def);

    let mut world = live_battle_world_3v2();
    world.tables.monster_catalog = cat;
    world.actors[3].battle_monster_id = Some(42);
    world.battle.attack[3] = 50;
    world.battle.defense[0] = 10;
    world.actors[3].battle.active_target = 0;
    world.actors[0].battle.max_hp = 9999;
    world.actors[0].battle.hp = 9999;

    // The picker's budget loop lands 3 swings (60 / 20).
    world.arm_monster_strike_budget(3);
    assert_eq!(
        world.battle.monster_strike_budget, 3,
        "AGL gauge 60 / swing cost 20 = 3 swings"
    );
    world.battle_ctx.active_actor = 3;
    world.apply_basic_attack();
    // Each swing rolls its own damage (the melee roll pair), so count the
    // strikes rather than compare a sum against a closed-form single hit.
    assert_eq!(
        world.drain_battle_hit_fx().len(),
        3,
        "a monster with an AGL budget of 3 lands three swings in one turn"
    );
    assert!(9999 - world.actors[0].battle.hp > 0, "the swings landed");

    // A monster with no AGL / swing data falls back to a single swing (the
    // disc-free / synthetic catalog case) - one strike, RNG-free budget.
    let mut world = live_battle_world_3v2();
    world.actors[3].battle_monster_id = Some(1); // no catalog entry installed
    world.battle.attack[3] = 50;
    world.battle.defense[0] = 10;
    world.actors[3].battle.active_target = 0;
    world.arm_monster_strike_budget(3);
    assert_eq!(
        world.battle.monster_strike_budget, 1,
        "no AGL data -> single swing"
    );
    world.battle_ctx.active_actor = 3;
    world.apply_basic_attack();
    assert_eq!(
        world.drain_battle_hit_fx().len(),
        1,
        "unbudgeted monster lands exactly one swing"
    );
}

#[test]
fn run_command_arms_the_run_band() {
    use legaia_engine_battle_menus::battle_input::{BattleCommandSession, CommandPhase};
    let mut world = live_battle_world_3v2();
    world.battle.command = Some(BattleCommandSession {
        actor: 0,
        party_slot: 0,
        no_escape: false,
        phase: CommandPhase::RunAway,
    });
    world.tick_battle_command();
    take_commit_begin(&mut world);
    assert!(world.battle.command.is_none(), "session resolved");
    assert_eq!(world.actors[0].battle.action_category, 5, "Run category");
    assert_eq!(world.battle_ctx.queued_action, 5);
    assert_eq!(
        world.battle_ctx.action_state,
        legaia_engine_battle_vm::battle_action::ActionState::Begin.as_byte()
    );
    assert!(world.battle_ctx.absorbed_seru <= 1, "roll outcome staged");
}

#[test]
fn successful_run_escapes_the_battle_without_loot() {
    use legaia_engine_battle_vm::battle_action::ActionState;
    let mut world = live_battle_world_3v2();
    // A downed member (slot 1) is floored at 1 HP by the successful escape.
    world.actors[1].battle.hp = 0;
    world.actors[1].battle.liveness = 0;
    // Arm the run band directly with a forced successful roll.
    world.actors[0].battle.action_category = 5;
    world.battle_ctx.active_actor = 0;
    world.battle_ctx.queued_action = 5;
    world.battle_ctx.absorbed_seru = 1;
    world.battle_ctx.action_state = ActionState::Begin.as_byte();
    // Drive the live loop through Begin -> RunBegin -> RunWait (0x3C-frame
    // timer) -> RunEscape (battle_end Escaped -> finish_battle).
    let mut completed = false;
    for _ in 0..0x100 {
        if matches!(
            live_tick(&mut world),
            Some(legaia_engine_battle_vm::battle_action::StepOutcome::BattleComplete)
        ) {
            completed = true;
            break;
        }
    }
    assert!(completed, "the run band tears the battle down");
    assert!(
        world.actors[1].battle.liveness != 0,
        "escape floors a downed member's liveness at 1"
    );
    assert!(
        world.battle.last_rewards.is_none(),
        "an escape grants no loot"
    );
    assert!(!world.game_over, "an escape is not a wipe");
}

#[test]
fn round_boundary_state_is_not_a_spurious_victory() {
    use legaia_engine_battle_vm::battle_action::{ActionState, StepOutcome};
    let mut world = live_battle_world_3v2();
    // The SM reaches state 0xFF through the 0x5A gate's non-wipe arm - e.g.
    // the tick after a folded monster cast leaves the SM parked at
    // EndOfAction, whose bump pushes the acted counter past alive_total.
    // Park the SM there directly: with both sides alive this is a ROUND
    // boundary (retail semantics), never a battle end. Pre-fix this tick
    // ran battle_end(MonsterWipe) -> finish_battle - a spurious victory
    // with loot granted after one round.
    world.battle_ctx.action_state = ActionState::RoundEnd.as_byte();
    for _ in 0..0x40 {
        let out = live_tick(&mut world);
        assert!(
            !matches!(out, Some(StepOutcome::BattleComplete)),
            "both sides alive: the round boundary must not complete the battle"
        );
        if world.battle.command.is_some() {
            break; // the loop armed the next turn - the battle continues
        }
    }
    assert!(world.battle.end.is_none(), "no battle-end cause staged");
    assert!(world.battle.last_rewards.is_none(), "no spurious loot");
    assert_eq!(world.mode, SceneMode::Battle, "still in battle");
}

#[test]
fn failed_run_consumes_the_turn_and_the_battle_continues() {
    use legaia_engine_battle_vm::battle_action::ActionState;
    let mut world = live_battle_world_3v2();
    world.actors[0].battle.action_category = 5;
    world.battle_ctx.active_actor = 0;
    world.battle_ctx.queued_action = 5;
    // `0x64` rolls it (`FUN_801E791C`); a no-escape fight's roll fails.
    world.battle.no_escape = true;
    world.battle_ctx.action_state = ActionState::Begin.as_byte();
    for _ in 0..0x100 {
        if matches!(
            live_tick(&mut world),
            Some(legaia_engine_battle_vm::battle_action::StepOutcome::BattleComplete)
        ) {
            panic!("a failed run must not end the battle");
        }
        if world.battle.command.is_some() {
            break; // the loop cycled to the next party turn - battle continues
        }
    }
    assert!(world.battle.end.is_none(), "no battle-end cause staged");
}

#[test]
fn shop_buy_fills_the_stack_at_99_and_refuses_past_it() {
    // Retail law min(gold/price, 99, 99-held): the buy-list row dims once
    // held stops being < 0x63 (sltiu at 0x80030f0c, FUN_80030628 shop
    // case) and the quantity max clamps to 99 - held (li a0,0x63 at
    // 0x801db8d0, FUN_801DB7F4) - so a stack tops off at exactly 99.
    let mut world = World::new();
    world.party.money = 1_000_000;
    let inv = legaia_engine_menus::shop::ShopInventory::new(
        0,
        vec![legaia_engine_menus::shop::ShopItem {
            item_id: 0x77,
            price: 10,
        }],
    );
    let mut session = legaia_engine_menus::shop::ShopSession::new(inv);
    session.select_buy_item(0);

    // 95 held + 4 more = 99: allowed, exactly at the cap.
    world.party.inventory.insert(0x77, 95);
    session.set_quantity(3); // qty 4
    let (_, qty, _) = world.buy_from_shop(&session).expect("cap-exact buy lands");
    assert_eq!(qty, 4);
    assert_eq!(world.party.inventory.get(&0x77), Some(&99));

    // 99 held: one more refuses, inventory and gold untouched.
    let money = world.party.money;
    session.set_quantity(0); // qty 1
    assert!(world.buy_from_shop(&session).is_none());
    assert_eq!(world.party.inventory.get(&0x77), Some(&99));
    assert_eq!(world.party.money, money);

    // The retail quantity kernel agrees: at 95 held the picker maxes at 4.
    assert_eq!(
        legaia_engine_menus::shop::buy_qty_max(1_000_000, 10, Some(95)),
        4
    );
    assert_eq!(
        legaia_engine_menus::shop::buy_qty_max(1_000_000, 10, Some(99)),
        0
    );
}

#[test]
fn encounter_rate_modifiers_resolve_from_passives_and_flags() {
    // FUN_801D9E1C's four pre-roll tests: High/Low Encounter ability bits
    // (0x3B/0x3C) + system flags 0x1D/0x1E, statically pinned shifts.
    let mut world = World::new();
    assert!(world.encounter_rate_modifiers().is_neutral());

    // Ability bit 0x3B (High Encounter - Bad Luck Bell / Nemesis Gem).
    world.party.party_ability_mask[(0x3B >> 5) as usize] |= 1 << (0x3B & 0x1F);
    // System flag 0x1E (rate down).
    world.system_flag_set(0x1E);
    let m = world.encounter_rate_modifiers();
    assert!(m.high_encounter && !m.low_encounter && !m.flag_high && m.flag_low);

    // The shifts compose in retail order: (rate << 2) >> 1.
    assert_eq!(m.apply(8), 16);
}

#[test]
fn npc_walk_steps_track_heading_and_keep_it_after_arrival() {
    // Walkers record their travel heading (12-bit, 0 = Z+, the player's
    // render_26 convention) and keep facing that way once the leg ends.
    let mut world = World::new();
    world.mode = SceneMode::Field;
    world.npcs.positions.insert(1, (1000, 1000));
    assert!(!world.npcs.headings.contains_key(&1));

    // Walk X+ : heading = quarter turn (0x400). NPC glide steps only on the
    // retail-frame ticks (~60 of every 100), so budget extra sim ticks.
    assert!(world.start_field_npc_motion(1, 1200, 1000));
    for _ in 0..70 {
        let _ = world.tick();
    }
    assert_eq!(world.npcs.positions.get(&1), Some(&(1200, 1000)));
    assert_eq!(world.npcs.headings.get(&1), Some(&0x400));
    assert!(world.npcs.motions.is_empty(), "leg ended");

    // Facing persists while standing.
    for _ in 0..5 {
        let _ = world.tick();
    }
    assert_eq!(world.npcs.headings.get(&1), Some(&0x400));

    // Walk Z- : heading = half turn (0x800).
    assert!(world.start_field_npc_motion(1, 1200, 800));
    for _ in 0..70 {
        let _ = world.tick();
    }
    assert_eq!(world.npcs.headings.get(&1), Some(&0x800));
}

/// Run in a scripted no-escape fight (`ctx[+0x287] != 0`) is taken, rolled
/// and failed, as retail's is: the round prompt's `0x1E` / `0x32` arms never
/// read the byte, the escape roll `FUN_801E791C` does (`0x801E7B14`, after the
/// score compare). The run band plays out with its failure arm and the
/// battle continues. A party fast enough to win every compare makes the
/// refusal the flag's alone - the same fight without it escapes.
#[test]
fn run_in_a_no_escape_fight_rolls_and_fails() {
    use legaia_engine_battle::target_picker::SlotState;
    use legaia_engine_battle_menus::battle_input::{
        BattleCommandInput, BattleCommandSession, Resolution,
    };
    let run = |no_escape: bool| -> (World, bool, bool) {
        let mut world = live_battle_world_3v2();
        world.battle.no_escape = no_escape;
        // Party SPD 1000 vs enemy SPD 1: the compare cannot fail.
        for i in 0..3 {
            world.battle.speed[i] = 1000;
        }
        for i in 3..5 {
            world.battle.speed[i] = 1;
        }
        let mut s = BattleCommandSession::new_round_open(0, 0, no_escape);
        let right = BattleCommandInput {
            right: true,
            ..Default::default()
        };
        let alive = SlotState::alive(true, true);
        s.input(
            right,
            [alive; 3],
            [
                alive,
                alive,
                SlotState::default(),
                SlotState::default(),
                SlotState::default(),
            ],
        );
        let left = BattleCommandInput {
            left: true,
            ..Default::default()
        };
        s.input(
            left,
            [alive; 3],
            [
                alive,
                alive,
                SlotState::default(),
                SlotState::default(),
                SlotState::default(),
            ],
        );
        assert_eq!(
            s.resolved(),
            Some(Resolution::RunAway),
            "the flee confirm takes Run"
        );
        world.battle.command = Some(s);
        world.tick_battle_command();
        take_commit_begin(&mut world);
        let mut escaped = false;
        let mut run_band = false;
        for _ in 0..0x400 {
            run_band |= world.battle_ctx.action_state
                == legaia_engine_battle_vm::battle_action::ActionState::RunWait.as_byte();
            if matches!(
                live_tick(&mut world),
                Some(legaia_engine_battle_vm::battle_action::StepOutcome::BattleComplete)
            ) {
                escaped = true;
                break;
            }
            if world.battle.command.is_some() {
                break; // the next round's prompt - the battle goes on
            }
        }
        (world, escaped, run_band)
    };
    let (_, escaped, _) = run(false);
    assert!(escaped, "without the flag the same roll gets away");
    let (world, escaped, run_band) = run(true);
    assert!(!escaped, "the no-escape flag fails the roll");
    assert!(world.battle.end.is_none(), "no battle-end cause staged");
    assert_eq!(world.mode, SceneMode::Battle, "still in battle");
    assert!(run_band, "the member dispatched through the run band");
}

#[test]
fn a_granted_flee_turns_the_standing_party_around_and_regroups_it() {
    let mut world = live_battle_world_3v2();
    world.actors[1].battle.hp = 0;
    world.actors[1].battle.liveness = 0;
    let downed_at = (
        world.actors[1].move_state.world_x,
        world.actors[1].move_state.world_z,
        world.actors[1].battle.facing_angle,
    );
    world.stage_party_flee(false);
    let runners = [0usize, 2];
    for &i in &runners {
        let b = &world.actors[i].battle;
        assert_eq!(b.facing_angle, 0x800, "slot {i} turns its back");
        assert_eq!(b.queued_anim, 1, "slot {i} stages the walk");
        assert_eq!(b.active_target, 9, "slot {i} runs at no one");
    }
    let mean_z: i32 = runners
        .iter()
        .map(|&i| i32::from(world.actors[i].move_state.world_z))
        .sum::<i32>()
        / 2;
    assert_eq!(mean_z, 0x400, "the group re-centres on z = 0x400");
    let gap = (i32::from(world.actors[0].move_state.world_x)
        - i32::from(world.actors[2].move_state.world_x))
    .abs();
    assert!(gap >= 199, "runners spread 200 apart, got {gap}");
    let b = &world.actors[1];
    assert_eq!(
        (
            b.move_state.world_x,
            b.move_state.world_z,
            b.battle.facing_angle
        ),
        downed_at,
        "a downed member stays where it fell"
    );
}

/// The AI picker's physical branch writes its budget picks - archive entry
/// indices - into the monster's action stream (`+0x1DF..`, `FUN_801E9FD4`),
/// the way retail's `super_queue_replace_*` capture holds a Gobu Gobu's
/// `09 09 08`; the strike loop then stages each as its own swing clip.
#[test]
fn a_physical_ai_pick_writes_its_swing_entries_into_the_stream() {
    use legaia_engine_battle::monster_catalog::{MonsterCatalog, MonsterDef};

    let mut cat = MonsterCatalog::new();
    let mut def = MonsterDef::new(42, "Multi", 500, 30);
    def.agl = 60;
    def.action_costs = vec![20];
    def.action_entries = vec![7];
    cat.insert(def);

    let mut world = live_battle_world_3v2();
    world.tables.monster_catalog = cat;
    world.actors[3].battle_monster_id = Some(42);
    world.take_monster_turn(3);
    let a = &world.actors[3].battle;
    assert_eq!(a.action_category, 3, "a physical pick");
    assert_eq!(
        &a.params[..4],
        &[7, 7, 7, 0],
        "three swings of entry 7, then the terminator"
    );
}

/// A seat that held another monster in an earlier fight drops that
/// monster's clips when a different record is seated there: the scene host
/// installs clips only for a seat with none, so a stale set would stage the
/// old record's entries for the new monster's swings.
#[test]
fn reseating_a_different_monster_drops_the_old_clips() {
    use legaia_engine_battle::monster_catalog::{FormationDef, FormationSlot};

    let mut world = World::new();
    world.party.party_count = 1;
    let gobu = FormationDef::new(1, vec![FormationSlot::new(4)]);
    world.enter_battle_from_formation(&gobu);
    let seat = 1;
    assert_eq!(world.actors[seat].battle_monster_id, Some(4));
    world.set_actor_battle_action_clips(seat, std::sync::Arc::new(vec![None; 10]));
    // The same record again keeps its install.
    world.enter_battle_from_formation(&gobu);
    assert!(world.actors[seat].battle_action_clips.is_some());
    // Another record drops it.
    let gimard = FormationDef::new(2, vec![FormationSlot::new(10)]);
    world.enter_battle_from_formation(&gimard);
    assert_eq!(world.actors[seat].battle_monster_id, Some(10));
    assert!(world.actors[seat].battle_action_clips.is_none());
}

/// A member who left the last fight on the escape walk (`+0x1DA = 1`) starts
/// the next one on idle: a member still committed to the walk held the magic
/// band's animation census open and parked `0x2E` on the first cast.
#[test]
fn a_new_fight_starts_the_party_on_idle() {
    use legaia_engine_battle::monster_catalog::{FormationDef, FormationSlot};

    let mut world = World::new();
    world.party.party_count = 1;
    world.actors[0].battle.current_anim = 1;
    world.actors[0].battle.queued_anim = 1;
    world.actors[0].battle_staged_anim = Some(1);
    world.enter_battle_from_formation(&FormationDef::new(1, vec![FormationSlot::new(4)]));
    let a = &world.actors[0];
    assert_eq!((a.battle.current_anim, a.battle.queued_anim), (0, 0));
    assert_eq!(a.battle_staged_anim, None);
}

/// The turn change arms the next actor on the pass that ended the action, one
/// pass ahead of retail's gate `0x5A`: the pass behind it is recorded as the
/// gate on the finished seat, which the camera frames once more, and the next
/// seat's passes start after it.
/// REF: FUN_801E295C (`0x801E6428..0x801E6470`)
#[test]
fn a_turn_changes_first_pass_is_the_finished_seats_gate() {
    use legaia_engine_battle_loop::round_flow::RoundPhase;
    use legaia_engine_battle_vm::battle_action::ActionState;
    let mut world = live_battle_world_3v2();
    world.battle.round_flow.phase = RoundPhase::Execute;
    world.actors[3].battle.init_key = 40;
    world.battle.sm_ran_state = Some(0x51);
    world.battle.sm_ran_actor = Some(1);
    world.battle_ctx.active_actor = 1;
    world.battle_ctx.action_state = ActionState::EndOfAction.as_byte();
    world.cycle_battle_turn();
    assert_eq!(world.battle_ctx.active_actor, 3);
    let mut ran = Vec::new();
    for _ in 0..12 {
        world.clock.display_frames += 1;
        world.live_battle_tick();
        let pass = (world.battle.sm_ran_state, world.battle.sm_ran_actor);
        if ran.last() != Some(&pass) {
            ran.push(pass);
        }
    }
    assert_eq!(ran[0], (Some(0x5A), Some(1)));
    assert!(ran.len() > 1, "the next seat's passes follow: {ran:?}");
    assert!(
        ran[1..]
            .iter()
            .all(|&(state, seat)| state != Some(0x5A) && seat == Some(3)),
        "{ran:?}"
    );
}
