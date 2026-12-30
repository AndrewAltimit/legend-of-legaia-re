//! The Counterattack passive: the turn picker's roll arming the latch, and
//! the strike loop's swap handing a monster's strike to the countering
//! member (`World::roll_counterattack` / `World::begin_counterattack`).

use super::*;
use legaia_engine_battle_loop::round_flow::PendingPartyAction;
use legaia_engine_battle_vm::battle_action::{ActionState, BattleActionHost};
use legaia_engine_mode::mode::SceneMode;

/// Vahn (seat 0) committed a strike on the monster in seat 1, wearing the
/// Counterattack passive when `counter` is set.
fn counter_world(counter: bool) -> World {
    let mut world = World::new();
    world.load_party(legaia_save::Party::zeroed(1));
    world.party.party_count = 1;
    world.mode = SceneMode::Battle;
    if counter {
        let rec = &mut world.party.roster.members[0];
        let mut bits = rec.ability_bits();
        bits[1] |= 0x80; // word +0xF4, bit 0x8000
        rec.set_ability_bits(bits);
    }
    for i in 0..2 {
        world.actors[i].active = true;
        world.actors[i].battle.liveness = 1;
        world.actors[i].battle.hp = 100;
        world.actors[i].battle.max_hp = 100;
    }
    world.actors[0].battle.init_key = 30;
    // The monster's pick stored a strike (`+0x1DE == 3`), which the roll
    // reads first.
    world.actors[1].battle.action_category = 3;
    world.battle.round_flow.pending[0] = Some(PendingPartyAction::Attack { target: 1 });
    world
}

/// The roll arms the latch only on a coin win, for a target that wears the
/// passive and still holds its turn - roughly half of many seeds.
#[test]
fn the_picker_arms_the_counter_latch_on_half_its_coins() {
    let mut armed = 0;
    for seed in 0..200u32 {
        let mut world = counter_world(true);
        world.rng_state = seed.wrapping_mul(0x9E37_79B9);
        world.roll_counterattack(1, 0);
        armed += usize::from(world.battle_ctx.counter_pending == 1);
    }
    assert!((60..=140).contains(&armed), "~half of 200, got {armed}");

    for seed in 0..50u32 {
        let mut world = counter_world(false);
        world.rng_state = seed.wrapping_mul(0x9E37_79B9);
        world.roll_counterattack(1, 0);
        assert_eq!(world.battle_ctx.counter_pending, 0, "no passive, no latch");
        let mut world = counter_world(true);
        world.actors[0].battle.init_key = 0;
        world.rng_state = seed.wrapping_mul(0x9E37_79B9);
        world.roll_counterattack(1, 0);
        assert_eq!(world.battle_ctx.counter_pending, 0, "the turn is spent");
        let mut world = counter_world(true);
        world.actors[1].battle.action_category = 0;
        world.rng_state = seed.wrapping_mul(0x9E37_79B9);
        let before = world.rng_state;
        world.roll_counterattack(1, 0);
        assert_eq!(world.battle_ctx.counter_pending, 0, "no strike stored");
        assert_eq!(world.rng_state, before, "and no coin drawn");
    }
}

/// Without a committed attack there is nothing to counter with.
#[test]
fn a_member_without_a_committed_attack_does_not_counter() {
    let mut world = counter_world(true);
    world.battle.round_flow.pending[0] = Some(PendingPartyAction::Spirit);
    let mut host = BattleHostImpl { world: &mut world };
    assert!(!host.counter_ready(0));
    assert!(!host.begin_counterattack(0, 1));
}

/// The timed message holds for its frames and then unloads itself.
#[test]
fn the_timed_message_unloads_when_its_hold_runs_out() {
    let mut world = World::new();
    world.mode = SceneMode::Battle;
    world.battle.message_banner = Some(
        legaia_engine_battle_loop::message_banner::BattleMessageBanner::raised(
            legaia_engine_battle_loop::message_banner::TIMED_MESSAGE_ELEMENT,
            "line".into(),
            3,
        ),
    );
    world.clock.frame_step = 1;
    world.battle.tick_timed_message(1);
    world.battle.tick_timed_message(1);
    assert!(world.battle.message_banner.is_some());
    world.battle.tick_timed_message(1);
    // The unload glides the line back up to seat A; it goes once that lands.
    assert!(
        world
            .battle
            .message_banner
            .as_ref()
            .is_some_and(|b| b.leaving())
    );
    for _ in 0..32 {
        world.battle.step_action_plate_glides();
    }
    assert!(world.battle.message_banner.is_none());
}

/// The timed message's hold drains by the frame step of the SM pass
/// (`FUN_80046A20`, `0x80047058..0x80047098`), not by one a call.
#[test]
fn the_timed_message_drains_by_the_pass_step() {
    let mut world = World::new();
    world.mode = SceneMode::Battle;
    world.battle.message_banner = Some(
        legaia_engine_battle_loop::message_banner::BattleMessageBanner::raised(
            legaia_engine_battle_loop::message_banner::TIMED_MESSAGE_ELEMENT,
            "line".into(),
            6,
        ),
    );
    world.battle.tick_timed_message(3);
    assert!(
        world
            .battle
            .message_banner
            .as_ref()
            .is_some_and(|b| !b.leaving())
    );
    world.battle.tick_timed_message(3);
    assert!(
        world
            .battle
            .message_banner
            .as_ref()
            .is_none_or(|b| b.leaving()),
        "two step-3 passes spend a six-vsync hold"
    );
}

/// The attacker a counter stopped has staged no swing: the pass that swaps
/// the actors and leaves the loop on the counterer's one byte lands nothing,
/// and the counterer's clip carries the one hit.
#[test]
fn a_one_swing_counter_lands_no_hit_on_the_swap() {
    let mut world = counter_world(true);
    let mut swing = battle_anim::pose_test_clip(0x0C, 8, 0);
    swing.effect_script = vec![0u8; 0x88];
    world.actors[0].battle_action_clips = Some(std::sync::Arc::new(vec![Some(swing); 0x20]));
    world.battle.auto_combo.queues[0] = Some(vec![0x0C]);
    world.actors[1].battle.active_target = 0;
    world.actors[1].battle.params[0] = 0x05;
    world.battle_ctx.active_actor = 1;
    world.battle_ctx.action_state = ActionState::AttackChain.as_byte();
    world.battle_ctx.counter_pending = 1;
    world.live_battle_tick();
    assert_eq!(world.battle_ctx.active_actor, 0, "the counterer acts");
    assert_eq!(
        world.battle_ctx.action_state,
        ActionState::AttackRecovery.as_byte()
    );
    assert_eq!(world.actors[1].battle.hp, 100);
    assert_eq!(world.actors[1].battle.damage_accum, 0);
}
