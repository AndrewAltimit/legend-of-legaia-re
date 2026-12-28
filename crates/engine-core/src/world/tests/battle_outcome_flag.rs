//! Story flag 1 - the script-readable battle outcome - across every battle
//! end.
//!
//! Ground truth is `FUN_8003AEB0`'s back-from-battle arm
//! (`ghidra/scripts/funcs/8003aeb0.txt`): `ori 0x40` into `0x80085758` at
//! `0x8003B58C` when the party-survived bit `DAT_8007BD60 & 0x80` is up,
//! `andi 0xbf` at `0x8003B5A0` when it is not, and `andi 0x7f` (flag 0, the
//! scripted-loss latch) at `0x8003B608` on every arm. The bit is clear only
//! after a party wipe: the results sequencer and the escape roll's success
//! arm (`0x801E802C`) both raise it.
//!
//! The port used to touch flag 1 only on the wipe arms and on Cort's form
//! transition, so an ordinary win left whatever the flag held before the
//! fight - a scene that branched on the outcome after a won battle read a
//! stale value.

use super::*;
use legaia_engine_battle::monster_catalog::{FormationDef, FormationSlot};
use legaia_engine_battle_vm::battle_action::BattleEndCause;
use legaia_engine_mode::mode::SceneMode;

fn battle_world() -> World {
    let mut world = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: 1,
            ..Default::default()
        },
        ..World::default()
    };
    world.actors[0].battle.hp = 100;
    let formation = FormationDef::new(7, vec![FormationSlot::new(1)]);
    world.field_return = Some(FieldReturnState {
        actors: world.actors.clone(),
        player_actor_slot: world.player_actor_slot,
        party_count: world.party.party_count,
    });
    world.battle.return_mode = SceneMode::Field;
    world.enter_battle_from_formation(&formation);
    world
}

/// Run the end-of-battle presentation for `cause` through to the field,
/// the way the live battle tick does.
fn end_battle(world: &mut World, cause: BattleEndCause) {
    world.battle.end = Some(cause);
    world.begin_battle_end_sequence();
    let mut frames = 0;
    while world.battle.victory.is_some() && frames < 2000 {
        world.tick_battle_end_sequence();
        frames += 1;
    }
    assert!(world.battle.victory.is_none(), "end sequence never exited");
}

#[test]
fn an_ordinary_win_sets_story_flag_1() {
    let mut world = battle_world();
    world.system_flag_clear(1);
    end_battle(&mut world, BattleEndCause::MonsterWipe);
    assert_eq!(world.mode, SceneMode::Field);
    assert!(
        world.system_flag_test(1),
        "a won battle raises the outcome flag (0x8003B58C)"
    );
    assert!(!world.game_over);
}

#[test]
fn an_escape_sets_story_flag_1() {
    let mut world = battle_world();
    world.system_flag_clear(1);
    end_battle(&mut world, BattleEndCause::Escaped);
    assert!(
        world.system_flag_test(1),
        "the escape roll's success arm raises the survived bit (0x801E802C)"
    );
}

#[test]
fn a_scripted_loss_clears_story_flag_1_after_a_previous_win() {
    let mut world = battle_world();
    end_battle(&mut world, BattleEndCause::MonsterWipe);
    assert!(world.system_flag_test(1));

    // The next fight is a scripted loss: the scene raised the latch.
    let mut world2 = battle_world();
    world2.flags.system_flags = world.flags.system_flags.clone();
    world2.system_flag_set(0);
    world2.actors[0].battle.liveness = 0;
    end_battle(&mut world2, BattleEndCause::PartyWipe);
    assert!(
        !world2.system_flag_test(1),
        "a wipe clears the outcome flag"
    );
    assert!(!world2.system_flag_test(0), "the latch is consumed");
    assert!(!world2.game_over, "the latch skips the game over");
}

#[test]
fn a_win_consumes_a_scripted_loss_latch_the_fight_did_not_use() {
    // A scene that raised the latch for a fight the party then won: retail's
    // shared `andi 0x7f` clears it on the survived arm too.
    let mut world = battle_world();
    world.system_flag_set(0);
    end_battle(&mut world, BattleEndCause::MonsterWipe);
    assert!(!world.system_flag_test(0), "flag 0 cleared on every return");
    assert!(world.system_flag_test(1));
}

#[test]
fn a_direct_finish_after_a_win_sets_story_flag_1() {
    // The runner / test path that calls `finish_battle` without the
    // presentation goes through the same arm.
    let mut world = battle_world();
    world.system_flag_clear(1);
    world.battle.end = Some(BattleEndCause::MonsterWipe);
    world.finish_battle();
    assert!(world.system_flag_test(1));
}

/// The same arm takes twenty seconds off a running escape clock
/// (`0x8003B62C..0x8003B648`: the armed duration word `+0x478` tested, `0x4B0`
/// taken off the live counter `+0x460`), on a win and a scripted loss alike;
/// a disarmed clock is left alone.
#[test]
fn a_return_from_battle_costs_a_running_escape_clock_twenty_seconds() {
    use legaia_engine_field::escape_timer::{EscapeTimer, FIELD_RETURN_PENALTY};
    let armed = EscapeTimer {
        remaining: 21600,
        warn_threshold: 3600,
        armed: true,
        duration: 1,
    };
    let mut world = battle_world();
    world.battle.escape_timer = armed;
    end_battle(&mut world, BattleEndCause::MonsterWipe);
    assert_eq!(
        world.battle.escape_timer.remaining,
        21600 - FIELD_RETURN_PENALTY
    );

    let mut lost = battle_world();
    lost.system_flag_set(0);
    lost.battle.escape_timer = armed;
    end_battle(&mut lost, BattleEndCause::PartyWipe);
    assert_eq!(
        lost.battle.escape_timer.remaining,
        21600 - FIELD_RETURN_PENALTY
    );

    let mut idle = battle_world();
    idle.battle.escape_timer = EscapeTimer {
        remaining: 900,
        warn_threshold: 0,
        armed: false,
        duration: 0,
    };
    end_battle(&mut idle, BattleEndCause::Escaped);
    assert_eq!(idle.battle.escape_timer.remaining, 900);
}

/// The battle parks the field's actor pool and the return copies it back:
/// `FUN_8003AEB0`'s return branch jumps from `0x8003B650` to `0x8003B9A8`,
/// past the default-move reset, the ramp pool's and the placement spawn
/// loop. A `tower` wanderer comes back where a random fight caught it, its
/// stream four units into the same wait.
#[test]
fn a_battle_return_leaves_the_placements_where_the_fight_caught_them() {
    use crate::world::FieldNpcAmbient;
    use legaia_engine_motion_vm::ambient_motion::AmbientMotion;
    let mut world = battle_world();
    let mut vm = AmbientMotion::new(21, 0x400).with_position(5120, 2624);
    vm.pc = 3;
    vm.cursor = 4;
    vm.home_tile = (41, 20);
    vm.default_move = [4, 4];
    vm.wander_phase = 3;
    world.npcs.ambient.insert(
        21,
        FieldNpcAmbient {
            variants: vec![(0xFFFF, vec![0x17, 4, 4, 0x05, 0x5C, 0x01])],
            live: Some(0),
            vm,
            walks: true,
            defers: false,
        },
    );
    world.npcs.positions.insert(21, (5120, 2624));
    world.npcs.headings.insert(21, 0x0C00);
    end_battle(&mut world, BattleEndCause::Escaped);
    assert_eq!(world.mode, SceneMode::Field);
    assert_eq!(world.npcs.positions.get(&21), Some(&(5120, 2624)));
    assert_eq!(world.npcs.headings.get(&21), Some(&0x0C00));
    let chan = &world.npcs.ambient[&21];
    assert_eq!(chan.live, Some(0));
    assert_eq!((chan.vm.pc, chan.vm.cursor), (3, 4));
    assert_eq!((chan.vm.x, chan.vm.z), (5120, 2624));
    assert_eq!(chan.vm.home_tile, (41, 20));
    assert_eq!((chan.vm.default_move, chan.vm.wander_phase), ([4, 4], 3));
}

/// The Done band's teardown sinks the message bar with twelve units of the
/// band left and sixteen to run, so on the killing blow the results
/// sequencer's passes carry the rest: the bar is off the screen soon after,
/// not held part way down through the win poses.
#[test]
fn a_message_bar_sinking_on_the_killing_blow_lands_under_the_results() {
    use legaia_engine_battle_vm::battle_commit_log::LogLaunch;
    let mut world = battle_world();
    world.toggles.live_gameplay_loop = true;
    // Raised by a seat that is not the one the victory arm poses.
    world.battle.steal_caption = Some(legaia_engine_battle::battle_steal::StealCaption {
        text: "bar".into(),
        owner: 2,
        subject: None,
    });
    let mut glide = LogLaunch::new(true);
    glide.elapsed = 12;
    world.battle.message_bar_glide = Some(glide);
    world.battle.end = Some(BattleEndCause::MonsterWipe);
    world.begin_battle_end_sequence();
    world.tick();
    assert!(world.battle.steal_caption.is_some(), "still on its way out");
    for _ in 0..40 {
        world.tick();
    }
    assert!(world.battle.victory.is_some(), "the results still run");
    assert!(world.battle.steal_caption.is_none());
    assert!(world.battle.message_bar_glide.is_none());
}

/// The teardown's closing glide (`0x801E6178..0x801E618C`) outlives the
/// action: the next actor's wait passes draw the bar still sinking, and only
/// a bar that is not on its way out goes with the change of actor.
#[test]
fn a_sinking_message_bar_outlives_the_change_of_actor() {
    use legaia_engine_battle_vm::battle_commit_log::LogLaunch;
    let mut world = battle_world();
    let bar = legaia_engine_battle::battle_steal::StealCaption {
        text: "bar".into(),
        owner: 2,
        subject: None,
    };
    world.battle_ctx.active_actor = 0;
    world.battle.steal_caption = Some(bar.clone());
    world.battle.message_bar_glide = Some(LogLaunch::new(true));
    world.tick_steal_caption();
    assert!(world.battle.steal_caption.is_some());

    world.battle.steal_caption = Some(bar);
    world.battle.message_bar_glide = None;
    world.tick_steal_caption();
    assert!(world.battle.steal_caption.is_none());
}
