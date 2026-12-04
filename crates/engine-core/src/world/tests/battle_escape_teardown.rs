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
use legaia_engine_battle::victory::{ESCAPE_TEARDOWN_FRAMES, VICTORY_EXIT_PHASE, VictoryPhase};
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
            && seq.teardown_load_left > 0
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
    // The pass after the read lands leaves: this world runs a pass a vsync.
    assert_eq!(ticks, ESCAPE_TEARDOWN_FRAMES + 1);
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
