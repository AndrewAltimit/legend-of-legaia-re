//! The player's Auto attack: the attack-mode pick sets the per-fighter flag,
//! the round's start runs `FUN_801F0450`'s pool arm for every flagged Attack,
//! and the member's dispatch plays the rebuilt queue.

use super::*;
use legaia_engine_battle_loop::round_flow::PendingPartyAction;
use legaia_engine_battle_menus::battle_input::{BattleCommand, BattleCommandSession, CommandPhase};
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_system::input::PadButton;

fn party_world(party: u8) -> World {
    let mut world = World::new();
    world.party.party_count = party;
    world.battle.player_driven = true;
    world.toggles.live_gameplay_loop = true;
    world.mode = SceneMode::Battle;
    for i in 0..usize::from(party) + 2 {
        world.actors[i].active = true;
        world.actors[i].battle.liveness = 1;
        world.actors[i].battle.hp = 100;
        world.actors[i].battle.max_hp = 100;
    }
    world.battle.round_flow.phase = legaia_engine_battle_loop::round_flow::RoundPhase::Command;
    world
}

fn press(world: &mut World, button: PadButton) {
    world.set_pad(0);
    world.set_pad(button.mask());
    world.tick_battle_command();
}

fn on_ring(world: &mut World, actor: u8) {
    let attack = BattleCommand::MENU
        .iter()
        .position(|c| *c == BattleCommand::Attack)
        .unwrap() as u8;
    world.battle.command = Some(BattleCommandSession {
        actor,
        party_slot: actor,
        no_escape: false,
        phase: CommandPhase::Menu { cursor: attack },
    });
}

/// Attack -> the prompt -> `Auto` -> a target: the commit carries the flag.
#[test]
fn the_auto_chip_sets_the_fighters_flag_and_command_clears_it() {
    let mut world = party_world(2);
    on_ring(&mut world, 0);
    press(&mut world, PadButton::Cross); // Attack -> the Auto | Command prompt
    press(&mut world, PadButton::Cross); // the cursor rests on Auto
    // Confirm through whatever target cursor the pick opened.
    for _ in 0..4 {
        if world.battle.round_flow.pending[0].is_some() {
            break;
        }
        press(&mut world, PadButton::Cross);
    }
    assert!(matches!(
        world.battle.round_flow.pending[0],
        Some(PendingPartyAction::Attack { .. })
    ));
    assert!(world.battle.auto_combo.flags[0], "Auto flags the fighter");

    // A non-Attack commit leaves the flag clear.
    world.commit_party_command(1, PendingPartyAction::Spirit);
    assert!(!world.battle.auto_combo.flags[1]);
}

/// The round's start rebuilds a flagged Attack's queue from the four
/// direction commands, spent against the action gauge, and the dispatch
/// plays exactly that queue.
#[test]
fn the_round_start_pool_arm_builds_the_queue_the_dispatch_plays() {
    let mut world = party_world(1);
    world.battle.swing_costs[0] = [0x1E; 4];
    world.battle.auto_combo.flags[0] = true;
    world.battle.round_flow.pending[0] = Some(PendingPartyAction::Attack { target: 1 });
    world.run_auto_attack_pool_arms();
    let queue = world.battle.auto_combo.queues[0]
        .clone()
        .expect("a flagged Attack gets a pool-arm queue");
    assert!(!queue.is_empty(), "a 100-AP gauge affords 0x1E-cost swings");
    assert!(
        queue.iter().all(|b| (0x0C..=0x0F).contains(b)),
        "the pool and the refill only ever write direction commands: {queue:?}"
    );
    assert!(queue.len() <= 3, "100 AP buys at most three 0x1E swings");

    world.dispatch_pending_party_action(0, PendingPartyAction::Attack { target: 1 });
    let params = world.actors[0].battle.params;
    assert_eq!(&params[..queue.len()], &queue[..]);
    assert_eq!(params[queue.len()], 0, "terminated");
    assert!(world.battle.auto_combo.queues[0].is_none(), "played once");
}

/// An unflagged Attack takes the ordinary seed, not the pool arm.
#[test]
fn an_unflagged_attack_builds_no_pool_queue() {
    let mut world = party_world(1);
    world.battle.round_flow.pending[0] = Some(PendingPartyAction::Attack { target: 1 });
    world.run_auto_attack_pool_arms();
    assert!(world.battle.auto_combo.queues[0].is_none());
}

/// A flagged string's learn check draws on the action's seed pass, not when
/// the turn is armed.
#[test]
fn a_flagged_string_waits_for_the_seed_to_build_its_queue() {
    let mut world = party_world(1);
    world.battle.auto_combo.flags[0] = true;
    world.battle.auto_combo.queues[0] = Some(vec![0x0D, 0x0C]);
    let rng = world.rng_state;
    world.dispatch_pending_party_action(0, PendingPartyAction::Attack { target: 1 });
    assert_eq!(world.rng_state, rng, "arming draws nothing");
    assert_eq!(world.battle.auto_combo.seed_build, Some(0));
    world.build_auto_seed_queue(0);
    assert!(world.battle.auto_combo.seed_build.is_none());
    assert_eq!(world.actors[0].battle.params[..3], [0x0D, 0x0C, 0]);

    // A string armed for another seat is not this one's.
    let armed = world.actors[0].battle.params;
    world.battle.auto_combo.seed_build = Some(1);
    world.build_auto_seed_queue(0);
    assert!(world.battle.auto_combo.seed_build.is_none());
    assert_eq!(world.actors[0].battle.params, armed);
}

/// The seed's builder reads the string off the actor's stream
/// (`lbu v1,0x1df(v0)` at `0x801EF058`), so what stands there at the seed is
/// what it builds, and a queue that is built already stays.
#[test]
fn the_seed_builds_the_string_on_the_actors_stream() {
    for stream in [[0x0F, 0x0F, 0x0D, 0], [0x1A, 0x26, 0x0C, 0]] {
        let mut world = party_world(1);
        world.battle.auto_combo.flags[0] = true;
        world.battle.auto_combo.queues[0] = Some(vec![0x0D, 0x0C]);
        world.dispatch_pending_party_action(0, PendingPartyAction::Attack { target: 1 });
        world.actors[0].battle.params[..4].copy_from_slice(&stream);
        world.build_auto_seed_queue(0);
        assert_eq!(world.actors[0].battle.params[..4], stream);
    }
}

/// An art the pool arm spelled is paid for out of Spirit when the seed builds
/// it, as one entered by hand is: Vahn's Somersault, three arrows past
/// ordinal `3`, is `6 x 3`. A gauge one
/// short refuses it.
#[test]
fn an_auto_strings_known_art_is_paid_for_on_the_seed() {
    use legaia_art::Command::{Down, Up};
    const SOMERSAULT: u8 = 0x27;
    let recoil = |gauge: u16| {
        let mut world = party_world(1);
        world.load_party(legaia_save::Party::zeroed(1));
        world.actors[0].battle.spirit_gauge = gauge;
        let action = legaia_art::ActionConstant::from_byte(SOMERSAULT).unwrap();
        world.set_art_record(
            legaia_art::Character::Vahn,
            action,
            legaia_art::ArtRecord {
                action,
                commands: vec![Up, Down, Up],
                anim_index: 0,
                anim_extra: vec![],
                name: None,
                power: vec![legaia_art::power::PowerByte::from_byte(0x16); 2],
                dmg_timing: vec![],
                effect_cues: Default::default(),
                hit_cues: vec![],
                identifier: 0,
                anim_speed: 0,
                enemy_effect: legaia_art::EnemyEffect::None,
                repeat_frames: Default::default(),
                background: 0,
                runtime_address: None,
            },
        );
        world.party.tactical_arts.mark_known(0, SOMERSAULT);
        for (dst, c) in world.actors[0].battle.params.iter_mut().zip([Up, Down, Up]) {
            *dst = c.as_action().as_byte();
        }
        world.battle.auto_combo.seed_build = Some(0);
        world.build_auto_seed_queue(0);
        world.actors[0].battle.action_recoil
    };
    assert_eq!((recoil(18), recoil(17)), (18, 0));
}

/// The pass that arms a flagged string pays for the builder's walk ahead of
/// its learn check: an art the fighter does not know drops out of it, so its
/// arrows are read again by the groups and starts behind it.
#[test]
fn a_flagged_strings_walk_is_priced_without_the_arts_it_lacks() {
    use legaia_art::Command::{Down, Left, Up};
    let art = legaia_art::ActionConstant::from_byte(0x26).unwrap();
    let walk = |known: bool| {
        let mut world = party_world(1);
        world.battle.auto_combo.flags[0] = true;
        world.actors[0].battle.spirit_gauge = 100;
        let character = world.caster_character(0);
        for (byte, commands) in [
            (0x26u8, vec![Up, Down, Left]),
            (0x27, vec![Down, Left, Left]),
        ] {
            let mut r = super::expansion_arts::record(byte, &commands);
            r.anim_extra = vec![1, 0, 0, 0];
            world.tables.art_records.insert(
                (
                    character,
                    legaia_art::ActionConstant::from_byte(byte).unwrap(),
                ),
                r,
            );
        }
        if known {
            world.party.tactical_arts.mark_known(0, art.as_byte());
        }
        let bank = world.art_bank_rows(character);
        let string = [Up, Down, Left, Left];
        let mut q = [0u8; legaia_art::QUEUE_LEN];
        for (dst, c) in q.iter_mut().zip(&string) {
            *dst = c.as_action().as_byte();
        }
        world.battle.auto_combo.queues[0] = Some(q[..string.len()].to_vec());
        world.dispatch_pending_party_action(0, PendingPartyAction::Attack { target: 1 });
        // The walk alone, every art turned down but the ones known.
        let alone = legaia_art::tokenize_bank_gated(
            &legaia_art::bank_view(&bank),
            q,
            [0; legaia_art::QUEUE_LEN],
            false,
            None,
            |ordinal, _| match known && ordinal == 0x26 - 0x1B {
                true => legaia_art::ArtRun::Take { starter: 0x18 },
                false => legaia_art::ArtRun::Drop,
            },
        );
        (
            world.battle.queue_build.expect("the walk is owed"),
            alone.walk,
        )
    };
    let (lacking, dropped) = walk(false);
    let (knowing, taken) = walk(true);
    assert_eq!(lacking, dropped);
    assert_eq!(knowing, taken);
    assert_ne!(lacking, knowing, "the learn check decides the walk");
}
