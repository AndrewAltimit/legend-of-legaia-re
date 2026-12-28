//! `BattleState::seeded_seat`, retail's `ctx[+0x13]` as a pass leaves it,
//! followed through whole fights: the word names a seat other than the picked
//! one over every pre-action wait, and the near-body ghost pass and the
//! in-range back-off both ask it.
//!
//! The menu's member cursor stores it while a round is entered
//! (`FUN_801D88CC`, `FUN_801D32BC`), the seed state `0x0C` at each turn
//! (`0x801E2C5C`) and a counterattack's swap (`0x801E3698`). Retail states
//! parked in `0x0A` before a first action read the last member to commit.

use super::*;
use legaia_engine_battle::monster_catalog::{FormationDef, FormationSlot};
use legaia_engine_battle_loop::round_flow::{PendingPartyAction, RoundPhase};
use legaia_engine_battle_vm::battle_action::ActionState;

const MONSTER: u8 = 3;

/// Three members against one monster, on retail's pass cadence.
fn fight(advantage: u8) -> World {
    let mut world = World::new();
    world.toggles.live_gameplay_loop = true;
    world.toggles.battle_sm_frame_cadence = true;
    world.battle.player_driven = true;
    world.enter_battle_from_formation(&FormationDef::new(7, vec![FormationSlot::new(1)]));
    world.battle.camera = None;
    world.battle_ctx.formation_advantage = advantage;
    for a in &mut world.actors[..=usize::from(MONSTER)] {
        a.battle.hp = 1000;
        a.battle.max_hp = 1000;
        a.battle.liveness = 1000;
    }
    world
}

fn waiting(w: &World) -> bool {
    w.battle.round_flow.phase == RoundPhase::Execute && w.battle_ctx.action_state < 0x0C
}

/// Tick until `want`, collecting the seat word of every tick spent in a wait.
fn waits_until(w: &mut World, want: impl Fn(&World) -> bool) -> Vec<Option<u8>> {
    let mut seats = Vec::new();
    for _ in 0..3000 {
        w.tick();
        if want(w) {
            return seats;
        }
        if waiting(w) {
            seats.push(w.battle.seeded_seat);
        }
    }
    panic!("the state never came");
}

fn seeded(w: &World) -> bool {
    w.battle.round_flow.phase == RoundPhase::Execute
        && w.battle.sm_ran_state == Some(ActionState::ActionSeed.as_byte())
}

fn enter_round(w: &mut World, action: PendingPartyAction) {
    waits_until(w, |w| w.battle.command.is_some());
    if matches!(action, PendingPartyAction::Run) {
        w.commit_party_command(0, action);
        return;
    }
    for member in 0..3 {
        w.commit_party_command(member, action.clone());
    }
    w.begin_round_execution();
}

fn all(seats: &[Option<u8>], seat: u8) {
    assert!(!seats.is_empty(), "the turn has a wait");
    assert!(seats.iter().all(|&s| s == Some(seat)), "{seats:?}");
}

/// A back attack opens no ring: the word is the round start's own step of the
/// cursor, the first member able to act, until the monster's seed.
#[test]
fn a_back_attacks_first_wait_names_the_first_member_who_can_act() {
    let mut w = fight(1);
    all(&waits_until(&mut w, seeded), 0);
    assert_eq!(w.battle.seeded_seat, Some(MONSTER));

    let mut w = fight(1);
    w.actors[0].battle.hp = 0;
    w.actors[0].battle.liveness = 0;
    all(&waits_until(&mut w, seeded), 1);

    // A numb member takes no command either.
    use legaia_engine_battle_vm::status_effects::StatusKind;
    let mut w = fight(1);
    w.battle.status_effects.apply(0, StatusKind::Numb);
    all(&waits_until(&mut w, seeded), 1);
}

/// Every round's first wait names the last member to commit, whoever was
/// picked and whoever ended the round before.
#[test]
fn a_rounds_first_wait_names_the_last_member_to_commit() {
    let mut w = fight(0);
    // The monster is the slowest, so it ends each round.
    w.battle.speed[usize::from(MONSTER)] = 0;
    for _ in 0..2 {
        enter_round(&mut w, PendingPartyAction::Attack { target: MONSTER });
        assert_eq!(w.battle.turn_gate_seat, None, "no gate opens a round");
        let picked = w.battle_ctx.active_actor;
        all(&waits_until(&mut w, seeded), 2);
        assert_eq!(w.battle.seeded_seat, Some(picked));
        waits_until(&mut w, |w| w.battle.round_flow.phase == RoundPhase::Command);
    }
}

/// Between two turns of a round the word stays on the seat that finished,
/// through the gate `0x5A` and the wait, and moves at the next seed.
#[test]
fn a_later_wait_names_the_seat_that_finished() {
    let mut w = fight(0);
    enter_round(&mut w, PendingPartyAction::Attack { target: MONSTER });
    waits_until(&mut w, seeded);
    let mut finished = w.battle_ctx.active_actor;
    for _ in 0..2 {
        waits_until(&mut w, |w| !seeded(w));
        all(&waits_until(&mut w, seeded), finished);
        assert_ne!(w.battle_ctx.active_actor, finished);
        finished = w.battle_ctx.active_actor;
        assert_eq!(w.battle.seeded_seat, Some(finished));
    }
}

/// A Run is confirmed on the round's first prompt, so the cursor still stands
/// on the first member when the round opens; once the runner's turn is over a
/// refused Run leaves the runner in the word like any other turn.
#[test]
fn a_refused_runs_waits_name_the_first_member_then_the_runner() {
    let mut w = fight(0);
    w.battle.no_escape = true;
    enter_round(&mut w, PendingPartyAction::Run);
    all(&waits_until(&mut w, seeded), 0);
    let runner = w.battle_ctx.active_actor;
    assert!(runner < MONSTER, "a member rolls the escape first");
    waits_until(&mut w, |w| !seeded(w));
    all(&waits_until(&mut w, seeded), runner);
}

/// A counterattack hands the word to the counterer on the swap, and the wait
/// behind the counter still names him, not the monster whose turn it was.
#[test]
fn a_counters_wait_names_the_counterer() {
    let mut w = fight(0);
    enter_round(&mut w, PendingPartyAction::Attack { target: MONSTER });
    w.battle_ctx.active_actor = MONSTER;
    w.actors[usize::from(MONSTER)].battle.active_target = 2;
    w.actors[usize::from(MONSTER)].battle.action_category = 3;
    w.actors[usize::from(MONSTER)].battle.params[0] = 0x05;
    w.battle_ctx.action_state = ActionState::AttackChain.as_byte();
    w.battle_ctx.counter_pending = 2 + 1;
    waits_until(&mut w, |w| w.battle_ctx.active_actor == 2);
    let next_wait = |w: &World| w.battle.turn_gate_seat.is_some();
    waits_until(&mut w, next_wait);
    assert_eq!(w.battle.turn_gate_seat, Some(2));
    assert_ne!(w.battle_ctx.active_actor, 2);
    all(&waits_until(&mut w, seeded), 2);
}

/// The back-off's reader, in play: a monster that ambushes from inside its
/// reach stands still until its seed, and steps back from then on.
#[test]
fn an_ambushing_monster_in_reach_stands_still_until_its_seed() {
    let mut w = fight(1);
    waits_until(&mut w, waiting);
    let m = usize::from(MONSTER);
    assert_eq!(w.battle_ctx.active_actor, MONSTER);
    w.actors[m].battle.action_category = 3;
    w.actors[m].battle.active_target = 1;
    w.actors[m].battle.facing_angle = 0;
    w.battle_ctx.action_state = ActionState::PreActionWait.as_byte();
    let near = w.actors[1].move_state.world_z - 100;
    (
        w.actors[m].move_state.world_x,
        w.actors[m].move_state.world_z,
    ) = (w.actors[1].move_state.world_x, near);
    w.tick_battle_locomotion_dt(2);
    assert_eq!(w.actors[m].move_state.world_z, near, "waiting");
    w.battle_ctx.action_state = ActionState::AttackFace.as_byte();
    w.tick_battle_locomotion_dt(2);
    assert!(w.actors[m].move_state.world_z < near, "past the seed");
}

/// The ghost pass's reader: on the pass that ends a round's first wait, a
/// body standing before the camera is a ghost although the picked monster aims
/// at it, because the word still names the last member to commit.
#[test]
fn a_rounds_first_wait_ghosts_the_picked_monsters_target() {
    use legaia_engine_camera::projection::BattleCamPose;
    let mut w = fight(0);
    enter_round(&mut w, PendingPartyAction::Attack { target: MONSTER });
    let m = usize::from(MONSTER);
    w.battle_ctx.active_actor = MONSTER;
    w.battle_ctx.action_state = ActionState::ActionSeed.as_byte();
    w.battle.sm_ran_state = Some(0x0A);
    (
        w.actors[m].battle.active_target,
        w.actors[m].battle.action_category,
    ) = (1, 3);
    (
        w.actors[2].battle.active_target,
        w.actors[2].battle.action_category,
    ) = (MONSTER, 3);
    w.actors[1].move_state.world_x = 0;
    w.actors[1].move_state.world_z = -960;
    let ghost = |w: &mut World| {
        w.refresh_battle_camera_ghost_on(BattleCamPose {
            pitch: 0.0,
            yaw: 0.0,
            tr: [0.0, 1280.0, 4915.0],
            focus: [0.0; 3],
            roll: 0.0,
        });
        w.actors[1].battle.flag_word & 0x8300_0000 != 0
    };
    assert!(ghost(&mut w), "the member's word");
    w.battle.sm_ran_state = Some(ActionState::ActionSeed.as_byte());
    assert!(!ghost(&mut w), "past the seed the target stays solid");
}
