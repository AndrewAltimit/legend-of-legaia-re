//! The special-battle word's readers that sit in the battle flow rather than
//! in the reward arithmetic: the wipe rule, the run arm, the results-window
//! gate and the escape roll's forced flee (see
//! `docs/subsystems/battle-formulas.md#the-special-battle-words-readers`).

use super::*;
use legaia_engine_battle::victory::VictoryPhase;
use legaia_engine_battle_loop::round_flow::{PendingPartyAction, RoundPhase};
use legaia_engine_battle_vm::status_effects::StatusKind;
use legaia_engine_mode::mode::SceneMode;

/// A battle with a party of `party` standing members and one living monster
/// seated behind them.
fn special_world(party: u8, word: u32) -> World {
    let mut world = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: party,
            ..Default::default()
        },
        ..World::default()
    };
    world.mode = SceneMode::Battle;
    for i in 0..=usize::from(party) {
        let b = &mut world.actors[i].battle;
        b.max_hp = 100;
        b.hp = 100;
        b.liveness = 1;
        world.battle.speed[i] = 20;
    }
    world.actors[usize::from(party)].battle_monster_id = Some(0x10);
    world.battle.special_word = word;
    world
}

/// `0x801E6578..0x801E65AC`: three Rot rolls on the leader end a special
/// battle as a party wipe with everyone standing; the same leader in an
/// ordinary battle fights on. The rolls reach the rule through the typed
/// tracker, which now keeps every limb retail's `or` keeps.
#[test]
fn a_leader_rotted_in_every_limb_loses_a_special_battle() {
    let run = |word: u32, limbs: &[u8]| {
        let mut world = special_world(2, word);
        for &limb in limbs {
            world.battle.status_effects.apply(0, StatusKind::Rot);
            world.battle.status_effects.set_rot_limb(0, limb);
        }
        world.battle_ctx.action_state =
            legaia_engine_battle_vm::battle_action::ActionState::EndOfAction.as_byte();
        (world.step_battle(), world.battle.end)
    };
    assert_eq!(
        run(0x100, &[0, 1, 2]),
        (StepOutcome::BattleComplete, Some(BattleEndCause::PartyWipe))
    );
    assert_ne!(run(0, &[0, 1, 2]).0, StepOutcome::BattleComplete);
    assert_ne!(run(0x100, &[0, 2]).0, StepOutcome::BattleComplete);
}

/// `0x801D3228..0x801D328C`: a Run round in a special battle dispatches the
/// leader first, past a monster whose key would have won; the monster keeps
/// its key for later in the round.
#[test]
fn a_special_battle_run_hands_the_leader_the_first_turn() {
    let mut world = special_world(1, 0x100);
    world.actors[0].battle.init_key = 10;
    world.actors[1].battle.init_key = 50;
    world.battle.round_flow.phase = RoundPhase::Execute;
    world.battle.round_flow.leader_first = true;
    assert_eq!(world.leader_first_combatant(), Some(0));
    assert_eq!(
        world.actors[0].battle.init_key, 0,
        "the leader's key is spent"
    );
    assert_eq!(
        world.actors[1].battle.init_key, 50,
        "the pick keeps its key"
    );

    // The arm itself: raised on a Run commit, not for the Ra-Seru fights.
    let arm = |word: u32, first_monster: u16| {
        let mut world = special_world(1, word);
        world.battle.active_formation =
            Some(legaia_engine_battle::monster_catalog::FormationDef::new(
                1,
                vec![legaia_engine_battle::monster_catalog::FormationSlot::new(
                    first_monster,
                )],
            ));
        world.actors[0].battle.init_key = 10;
        world.actors[1].battle.init_key = 50;
        world.battle.round_flow.pending[0] = Some(PendingPartyAction::Run);
        world.begin_round_execution();
        world.battle_ctx.active_actor
    };
    assert_eq!(arm(0x100, 0x10), 0, "the leader acts first");
    assert_eq!(arm(0, 0x10), 1, "an ordinary Run keeps the initiative pick");
    assert_eq!(arm(0x200, 0x3F), 1, "the Rim Elm ambush is exempt");
}

/// `0x8004F614` / `0x8004F8F0`: the results frame of a special battle opens
/// no window, so no spoils panel is drawn; an ordinary win opens it.
#[test]
fn a_special_battle_opens_no_result_window() {
    let run = |word: u32| {
        let mut world = special_world(1, word);
        world.battle.end = Some(BattleEndCause::MonsterWipe);
        world.begin_battle_end_sequence();
        for _ in 0..World::VICTORY_LOAD_FRAMES {
            world.tick_battle_end_sequence();
        }
        let seq = world.battle.victory.expect("sequence armed");
        assert!(matches!(seq.phase, VictoryPhase::Results { .. }));
        (seq.window_opened, world.battle.battle_spoils_window_up())
    };
    assert_eq!(run(0), (true, false), "window up (no rewards staged)");
    assert_eq!(run(0x200), (false, false));

    // The loss window takes the same gate.
    let mut world = special_world(1, 0x100);
    world.battle.end = Some(BattleEndCause::PartyWipe);
    world.begin_battle_end_sequence();
    assert!(!world.battle.victory.expect("armed").window_opened);
}

/// `0x801E7978..0x801E7A14`: bit `0x100` of the word forces the flee, past
/// even the scripted no-escape flag, and still takes the roll's two draws.
#[test]
fn the_word_s_0x100_bit_forces_the_flee() {
    for seed in 0..20u32 {
        let mut world = special_world(1, 0x100);
        world.battle.speed[0] = 1;
        world.battle.speed[1] = 1000;
        world.battle.no_escape = true;
        world.rng_state = seed;
        assert!(world.roll_battle_escape(), "seed {seed}");
        let mut plain = special_world(1, 0x100);
        plain.rng_state = seed;
        let _ = plain.next_rand();
        let _ = plain.next_rand();
        assert_eq!(world.rng_state, plain.rng_state, "two draws taken");
    }
    let mut world = special_world(1, 0x200);
    world.battle.no_escape = true;
    assert!(!world.roll_battle_escape(), "0x200 alone forces nothing");
}

/// A monster seat's ailments end with the battle: retail builds each
/// battle's monster actors afresh, and the slot-indexed tracker would
/// otherwise hand a Venom to the next battle's monster in the same seat. The
/// party's end too, through the exit's party loop (`0x80046EB0`), unless the
/// special-battle word carries the arena bit (`0x80046E90`); the loop also
/// stands a downed member up at 1 HP.
#[test]
fn battle_exit_clears_ailments_unless_the_arena_bit() {
    let run = |word: u32| {
        let mut world = special_world(1, word);
        world.battle.status_effects.apply(1, StatusKind::Venom);
        world.battle.status_effects.apply(0, StatusKind::Venom);
        world.actors[0].battle.hp = 0;
        world.battle.end = Some(BattleEndCause::Escaped);
        world.finish_battle();
        assert_eq!(world.battle.status_effects.display_flags(1), 0);
        (
            world.battle.status_effects.display_flags(0) != 0,
            world.actors[0].battle.hp,
        )
    };
    assert_eq!(run(0), (false, 1), "an ordinary exit clears and floors");
    assert_eq!(run(0x200), (false, 1));
    assert_eq!(run(0x100), (true, 1), "the arena bit keeps the party's");
}

/// The exit's cleared word reaches the character record (`0x80048040`), where
/// the field HUD reads it: a member cured by the exit is not drawn as ailing.
#[test]
fn battle_exit_writes_the_status_word_to_the_record() {
    let run = |word: u32| {
        let mut world = special_world(1, word);
        let slot = world.party_roster_slot(0);
        while world.party.roster.members.len() <= slot {
            let blank = legaia_save::CharacterRecord::zeroed();
            world.party.roster.members.push(blank);
        }
        world.party.roster.members[slot].raw[0x12E..0x130].copy_from_slice(&[1, 0]);
        world.battle.status_effects.apply(0, StatusKind::Venom);
        let held = world.battle.status_effects.display_flags(0);
        world.battle.end = Some(BattleEndCause::Escaped);
        world.finish_battle();
        let raw = &world.party.roster.members[slot].raw;
        (u16::from_le_bytes([raw[0x12E], raw[0x12F]]), held)
    };
    assert_eq!(run(0).0, 0);
    let (kept, held) = run(0x100);
    assert_ne!(held, 0);
    assert_eq!(kept, held, "the arena bit keeps the word");
}

/// A fight left with the arena bit up keeps the member's ailment into the
/// field. The cure there writes the record (`sh v0,0x6f6(v1)` at
/// `0x80041C38`, `sh zero,0x6f6(v0)` at `0x80040EDC`: the applier takes the
/// record arm whenever the mode word is not the battle's `0x15`), which is
/// what the field HUD's gold digits read.
#[test]
fn a_field_cure_clears_the_record_s_status_word() {
    use legaia_engine_menus::items::{ItemCatalog, ItemEffect, ItemEntry, ItemOutcome};
    for effect in [
        ItemEffect::Cure {
            kind: StatusKind::Venom,
        },
        ItemEffect::CureAll,
    ] {
        let mut world = arena_leaver(&[0], StatusKind::Venom);
        assert_eq!(record_word(&world, 0), 1, "the arena leg left Venom");
        let mut items = ItemCatalog::default();
        items.insert(ItemEntry {
            id: 0x7E,
            name: "Cure",
            effect,
            usable_in_battle: true,
            usable_in_field: true,
        });
        world.tables.item_catalog = items;
        assert_ne!(world.use_item(0x7E, 0), ItemOutcome::NoEffect);
        assert_eq!(record_word(&world, 0), 0, "{effect:?}");
        assert_eq!(world.battle.status_effects.display_flags(0), 0);
    }
}

/// Between two arena legs the record keeps the whole word: the Rage group and
/// a cast's own bits, which no typed ailment holds (`0x80048040` copies
/// `+0x16E` as it stands), are up again when the next leg seats it.
#[test]
fn an_arena_leg_hands_the_raw_status_bits_on() {
    let leave = |word: u32| {
        let mut world = special_world(1, word);
        let blank = legaia_save::CharacterRecord::zeroed();
        world.party.roster.members.push(blank);
        world.actors[0].battle.field_flags = 0x1380;
        world.battle.end = Some(BattleEndCause::MonsterWipe);
        world.finish_battle();
        world.enter_battle(1, 1);
        (record_word(&world, 0), world.raw_status_word(0))
    };
    assert_eq!(leave(0x100), (0x1380, 0x1380));
    assert_eq!(leave(0), (0, 0), "an ordinary fight clears them");
}

/// The word belongs to the record of whoever fought, so a leg fought by the
/// third member leaves that member ailing and the first sound, and the next
/// fight seats it on whichever seat the member takes (`lhu v0,0x6f6(v0)` /
/// `sh v0,0x16e(v1)` at `0x80051718`).
#[test]
fn a_kept_ailment_follows_its_member_not_the_seat() {
    let mut world = arena_leaver(&[2], StatusKind::Venom);
    assert_eq!((record_word(&world, 0), record_word(&world, 2)), (0, 1));
    let words = |w: &World| [0, 1, 2].map(|i| w.battle.status_effects.display_flags(i));
    assert_eq!(words(&world), [0, 0, 1], "the menus index by record");
    world.set_active_party(vec![0, 2]);
    world.enter_battle(2, 1);
    assert_eq!(words(&world)[..2], [0, 1], "a fight indexes by seat");
}

/// A member who sits a fight out keeps the ailment, and the enemy that takes
/// the seat of that member's index does not get it: retail builds a monster's
/// actor afresh and reads a record for party seats only.
#[test]
fn a_resting_member_s_ailment_does_not_reach_an_enemy() {
    let mut world = arena_leaver(&[1], StatusKind::Venom);
    let words = |w: &World| [0, 1, 2].map(|i| w.battle.status_effects.display_flags(i));
    assert_eq!(words(&world), [0, 1, 0]);
    world.set_active_party(vec![0]);
    world.enter_battle(1, 1);
    assert_eq!(words(&world), [0, 0, 0], "seat 1 is the enemy's");
    world.battle.end = Some(BattleEndCause::Escaped);
    world.finish_battle();
    assert_eq!(record_word(&world, 1), 1);
    assert_eq!(words(&world), [0, 1, 0], "the menus still show it");
}

/// The words live in the save window a New Game zeroes: the old game's
/// ailments do not reach the new one's party.
#[test]
fn a_new_game_starts_with_no_ailments() {
    let mut world = arena_leaver(&[0], StatusKind::Venom);
    world.begin_new_game();
    assert_eq!(world.battle.status_effects.display_flags(0), 0);
}

/// A fight dropped by a load or a scene pick takes its ailments with it.
#[test]
fn an_abandoned_fight_leaves_no_ailments() {
    let mut world = special_world(1, 0);
    world.mode = SceneMode::Battle;
    world.battle.status_effects.apply(0, StatusKind::Toxic);
    world.battle.status_effects.apply(1, StatusKind::Venom);
    world.abandon_live_battle();
    let left = [0, 1].map(|i| world.battle.status_effects.display_flags(i));
    assert_eq!(left, [0, 0]);
}

/// A field world whose `active` party just left an arena leg, the first of
/// them carrying `kind`.
fn arena_leaver(active: &[u8], kind: StatusKind) -> World {
    let mut world = special_world(active.len() as u8, 0x100);
    while world.party.roster.members.len() < 3 {
        let mut m = legaia_save::CharacterRecord::zeroed();
        let mut hms = m.hp_mp_sp();
        (hms.hp_cur, hms.hp_max) = (100, 100);
        m.set_hp_mp_sp(hms);
        world.party.roster.members.push(m);
    }
    world.set_active_party(active.to_vec());
    world.battle.status_effects.apply(0, kind);
    world.battle.end = Some(BattleEndCause::Escaped);
    world.finish_battle();
    assert_ne!(world.mode, SceneMode::Battle);
    world
}

fn record_word(world: &World, slot: usize) -> u16 {
    let raw = &world.party.roster.members[slot].raw;
    u16::from_le_bytes([raw[0x12E], raw[0x12F]])
}

/// `0x801E7B40..0x801E7B68`: the success arm adds one to the records'
/// escape tally unless the word's `0x100` bit forced the flee, which retail
/// tests first and branches past the store.
#[test]
fn a_forced_flee_is_no_escape_on_the_records() {
    let mut world = special_world(1, 0);
    world.count_battle_escape();
    assert_eq!(world.party.record_tally.escapes, 1);
    let mut forced = special_world(1, 0x100);
    forced.count_battle_escape();
    assert_eq!(forced.party.record_tally.escapes, 0);
}
