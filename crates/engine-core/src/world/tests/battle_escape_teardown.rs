//! A granted flee's exit waits out the teardown staging's read.
//!
//! Ground truth is the frame driver's exit gate (`FUN_80046A20`,
//! `ghidra/scripts/funcs/80046a20.txt`): with the phase halfword
//! `ctx[+0x6CE]` at `0x43` or over it reads the still-loading byte
//! `ctx[+0xB]` (`0x80046DC0`), and while that is set it stores `0x42` back
//! (`0x80046DD4`) and runs the frame. The escape arm of `FUN_8004E568` ticks
//! the staged load of PROT 0978 into that byte once a pass
//! (`0x8004E64C..0x8004E66C`). An end film of a flee off
//! `battle_menu_rugi_barra_retail` reads the byte set from `2` vsyncs past
//! the end signal to `192` past it and game mode `2` on the next pass.

use super::*;
use legaia_engine_battle::monster_catalog::{FormationDef, FormationSlot};
use legaia_engine_battle::victory::{TeardownLoad, VICTORY_EXIT_PHASE, VictoryPhase};
use legaia_engine_battle_vm::battle_action::BattleEndCause;
use legaia_engine_mode::mode::SceneMode;

fn fled_world(skip_load_holds: bool) -> World {
    let mut world = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: 1,
            ..Default::default()
        },
        ..World::default()
    };
    world.toggles.skip_load_holds = skip_load_holds;
    world.actors[0].battle.hp = 100;
    let formation = FormationDef::new(7, vec![FormationSlot::new(1)]);
    world.field_return = Some(FieldReturnState {
        actors: world.actors.clone(),
        player_actor_slot: world.player_actor_slot,
        party_count: world.party.party_count,
    });
    world.battle.return_mode = SceneMode::Field;
    world.enter_battle_from_formation(&formation);
    world.battle.end = Some(BattleEndCause::Escaped);
    world.begin_battle_end_sequence();
    world
}

/// The loader stepped every `step` vsyncs from the signal: each state store's
/// vsync past the signal, and the vsync the loading byte clears.
fn loading_passes(step: u16) -> (Vec<u16>, u16) {
    let mut load = TeardownLoad::new(None);
    let mut stores = Vec::new();
    for vsync in 1u16..1000 {
        load.tick();
        if vsync % step != 0 {
            continue;
        }
        let before = load.state;
        if !load.step(false) {
            return (stores, vsync);
        }
        if load.state != before {
            stores.push(vsync);
        }
    }
    panic!("the staging never ended");
}

/// `DAT_8007B6C8` off two PCSX-Redux recordings of a granted flee, in vsyncs
/// past the end signal: a walked `map03` fight, three vsyncs a pass, and the
/// Rugi fight, two a pass up to its last read.
#[test]
fn the_teardown_staging_walks_retails_states() {
    let (stores, clear) = loading_passes(3);
    assert_eq!(
        stores,
        [
            3, 18, 21, 24, 27, 30, 33, 54, 57, 78, 81, 102, 105, 126, 129, 132, 135, 207
        ]
    );
    assert_eq!(clear, 210);
    let (stores, clear) = loading_passes(2);
    assert_eq!(
        stores,
        [
            2, 16, 18, 20, 22, 24, 26, 46, 48, 68, 70, 90, 92, 112, 114, 116, 118, 190
        ]
    );
    assert_eq!(clear, 192);
}

/// Ticks from the end signal to the battle's exit.
fn ticks_to_exit(world: &mut World) -> u16 {
    let mut ticks = 0;
    while world.battle.victory.is_some() {
        world.tick_battle_end_sequence();
        ticks += 1;
        assert!(ticks < 2000, "the flee never left the battle");
    }
    ticks
}

#[test]
fn a_flee_holds_its_exit_until_the_teardown_staging_is_read() {
    let mut world = fled_world(false);
    let mut pinned = 0;
    let mut ticks = 0u16;
    while let Some(seq) = world.battle.victory {
        if let VictoryPhase::Exit { phase } = seq.phase
            && phase >= VICTORY_EXIT_PHASE
            && seq.teardown_load.is_some()
        {
            // The driver stores `0x42` back and the pass adds its step, so
            // the halfword never runs past one step over the gate.
            assert!(
                phase <= VICTORY_EXIT_PHASE + 4,
                "phase ran on to {phase:#x}"
            );
            pinned += 1;
        }
        world.tick_battle_end_sequence();
        ticks += 1;
        assert!(ticks < 2000, "the flee never left the battle");
    }
    assert!(pinned > 60, "the gate held {pinned} ticks");
    // The pass after the one that finds the staging through leaves: this
    // world runs a pass a vsync.
    assert_eq!(ticks, loading_passes(1).1 + 1);
    assert_eq!(world.mode, SceneMode::Field);
}

#[test]
fn the_ports_instant_loads_leave_on_the_fade() {
    let mut world = fled_world(true);
    let ticks = ticks_to_exit(&mut world);
    assert!(
        ticks <= VICTORY_EXIT_PHASE + 2,
        "the fade's {VICTORY_EXIT_PHASE:#x} phases, not {ticks} ticks"
    );
}

/// A won fight's results arm runs the same staging behind its results frame
/// (`0x8004F800..0x8004F8B0`), each read noted on the pass that issues it for
/// the passes under it to pay for; a wipe's arm runs none.
#[test]
fn a_win_reads_the_staging_under_its_results() {
    let mut world = fled_world(false);
    world.battle.victory = None;
    world.battle.end = Some(BattleEndCause::MonsterWipe);
    world.begin_battle_end_sequence();
    let mut reads = Vec::new();
    while let Some(seq) = world.battle.victory {
        if matches!(seq.phase, VictoryPhase::Loading { .. }) {
            assert_eq!(seq.teardown_load, None);
        }
        if let Some(read) = world.battle.end_read
            && matches!(seq.phase, VictoryPhase::Results { .. })
            && seq
                .teardown_load
                .is_some_and(|l| l.waited == 0 && l.sectors > 0)
        {
            assert_eq!(read.sectors, seq.teardown_load.unwrap().sectors);
            reads.push(read.sectors);
        }
        world.tick_battle_end_sequence();
        world.clock.display_frames += 1;
    }
    assert_eq!(reads, [2, 16, 16, 16, 16, 145]);
    assert_eq!(world.battle.end_read, None);

    let mut world = fled_world(false);
    world.battle.victory = None;
    world.battle.end = Some(BattleEndCause::PartyWipe);
    world.begin_battle_end_sequence();
    assert!(
        world
            .battle
            .victory
            .is_some_and(|v| v.teardown_load.is_none())
    );
}
