//! The arts entry's exit into the target cursor (`FUN_801D0748`, the `0x50`
//! arm's `0x801D20AC..0x801D20C8`): the pass that ends the entry - the
//! auto-end once the gauge is spent, or the confirm - stores `0x5A` and on the
//! same pass runs `FUN_801D388C(0xC)` (the camera's case `1` on the target
//! and the target plaque), the ring builder `FUN_801D8A88` from the member's
//! `+0x1DD`, and the monster tint `FUN_801DA6B4(0)`. So the cursor, its
//! plaque, the camera framing and the tint stand on the member's current
//! target before any press, and a bare Cross commits that target.
//!
//! Retail capture (`battle_menu_rugi_barra_retail`, Begin / Attack / Command,
//! then Up until the entry auto-ends): the tint words read `5` on the
//! member's target (`+0x1DD = 3`) and `200` on the other two monsters on the
//! pass the flow byte reads `0x5A`, the camera is on that monster with its
//! plaque up within 30 vsyncs, and a Cross 70 vsyncs later commits it
//! (`0x5A -> 0x28`) with no step between.

use super::*;
use legaia_engine_battle::arts_command_input::ArtsInputPhase;
use legaia_engine_battle::target_picker::{CursorRow, PickerState};
use legaia_engine_battle_loop::round_flow::PendingPartyAction;
use legaia_engine_battle_vm::battle_action::{CURSOR_FLAG_DIMMED, CURSOR_FLAG_SELECTED};
use legaia_engine_battle_vm::battle_cam_script::BattleCamPhase;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_system::input::PadButton;

/// One party member facing the authored four-monster row, seated by
/// `World::enter_battle`, its current target the third monster.
fn seated_battle() -> World {
    let mut w = World::new();
    while w.actors.len() < 8 {
        w.actors.push(Actor::default());
    }
    w.enter_battle(1, 4);
    w.battle.player_driven = true;
    w.mode = SceneMode::Battle;
    w.load_party(legaia_save::Party::zeroed(1));
    for i in 0..5 {
        w.actors[i].active = true;
        w.actors[i].battle.max_hp = 400;
        w.actors[i].battle.hp = 400;
        w.actors[i].battle.liveness = 1;
    }
    // `+0x1DD` on the third monster (engine slot `party_count + 2`).
    w.actors[0].battle.active_target = 3;
    w
}

fn tick(w: &mut World, button: Option<PadButton>) {
    w.input.set_pad(0);
    if let Some(b) = button {
        w.input.set_pad(b.mask());
    }
    w.tick_battle_arts_input();
}

/// Up until the gauge refuses one, then a pass with no press: the auto-end.
fn fill_the_bar(w: &mut World) -> usize {
    w.open_arts_command_input(0);
    for _ in 0..32 {
        let before = w
            .battle
            .arts_input
            .as_ref()
            .expect("entry open")
            .buffer
            .len();
        tick(w, Some(PadButton::Up));
        let after = w
            .battle
            .arts_input
            .as_ref()
            .expect("entry open")
            .buffer
            .len();
        if after == before {
            break;
        }
    }
    let entered = w
        .battle
        .arts_input
        .as_ref()
        .expect("entry open")
        .buffer
        .len();
    assert!(entered > 0, "the entry took no arrow");
    tick(w, None);
    entered
}

#[test]
fn the_filled_bar_raises_the_cursor_on_the_current_target_before_any_press() {
    let mut w = seated_battle();
    fill_the_bar(&mut w);
    let session = w.battle.arts_input.as_ref().expect("cursor up");
    assert!(
        matches!(session.phase, ArtsInputPhase::Targeting { .. }),
        "the entry's end raises the cursor, not a press-gated review: {:?}",
        session.phase
    );
    assert_eq!(
        session.picker().map(|p| p.state()),
        Some(PickerState::Cursor {
            row: CursorRow::Enemy,
            slot: 2
        }),
        "the cursor stands on the member's +0x1DD"
    );
    // The camera frames the target (case 1) and the plaque has its name.
    let cam = crate::battle_cam_inputs::battle_cam_inputs(&w);
    assert_eq!(cam.phase, BattleCamPhase::TargetEnemy);
    assert!(cam.cursor.is_some(), "the case-1 framing has its target");
    // `FUN_801DA6B4(0)`: the target bright, the other monsters dimmed.
    assert_eq!(w.actors[3].battle.render_flag, CURSOR_FLAG_SELECTED);
    for m in [1, 2, 4] {
        assert_eq!(w.actors[m].battle.render_flag, CURSOR_FLAG_DIMMED, "{m}");
    }
}

#[test]
fn a_bare_cross_on_the_raised_cursor_commits_the_current_target() {
    let mut w = seated_battle();
    let entered = fill_the_bar(&mut w);
    tick(&mut w, Some(PadButton::Cross));
    assert!(w.battle.arts_input.is_none(), "the commit closes the entry");
    match &w.battle.round_flow.pending[0] {
        Some(PendingPartyAction::Art {
            sequence,
            target_row,
            target_slot,
        }) => {
            assert_eq!(sequence.len(), entered);
            assert_eq!(*target_row, CursorRow::Enemy);
            assert_eq!(*target_slot, 2, "the target the cursor stood on");
        }
        other => panic!("expected the art committed, got {other:?}"),
    }
}

#[test]
fn a_side_press_on_the_raised_cursor_steps_it_and_a_cross_commits_the_new_seat() {
    let mut w = seated_battle();
    fill_the_bar(&mut w);
    tick(&mut w, Some(PadButton::Right));
    let Some(PickerState::Cursor {
        row: CursorRow::Enemy,
        slot,
    }) = w
        .battle
        .arts_input
        .as_ref()
        .and_then(|s| s.picker())
        .map(|p| p.state())
    else {
        panic!("the cursor stays up after a step");
    };
    assert_ne!(slot, 2, "Right steps the ring off the current target");
    // The tint follows the cursor.
    let abs = usize::from(slot) + 1;
    assert_eq!(w.actors[abs].battle.render_flag, CURSOR_FLAG_SELECTED);
    assert_eq!(w.actors[3].battle.render_flag, CURSOR_FLAG_DIMMED);
    tick(&mut w, Some(PadButton::Cross));
    assert!(matches!(
        &w.battle.round_flow.pending[0],
        Some(PendingPartyAction::Art { target_slot, .. }) if *target_slot == slot
    ));
}

/// The entry's empty-buffer cancel (`FUN_801D0748`'s `0x50` arm,
/// `0x801D2178..0x801D21AC`): under the `Select` option word it stores the
/// attack-mode prompt `0x78` and runs step `0x2F`, under the others the ring
/// `0x28` and step `0xA`, on the cancel's own pass. Either step re-raises the
/// four chips and the AP bar in mode `1` (`1B/1 .. 1E/1`, `0F/1`), so the
/// closed entry's chips slide out over the step's glide while the next
/// surface comes in, and are gone once it lands.
#[test]
fn an_aborted_entry_slides_its_chips_out_under_the_next_surface() {
    use legaia_engine_battle_menus::battle_flow::BattleFlowState as Flow;
    use legaia_engine_battle_menus::battle_input::CommandPhase;
    use legaia_engine_system::option_values::SelectAttackOpt;
    for (option, flow, step) in [
        (SelectAttackOpt::Select, Flow::AttackModePrompt, 0x2F),
        (SelectAttackOpt::Command, Flow::CategoryMenu, 0x0A),
    ] {
        let mut w = seated_battle();
        w.toggles.select_attack = option;
        w.open_arts_command_input(0);
        w.battle.set_battle_flow(Flow::ArtsCommandEntry);
        // Out of the entry's own chip slide-in and its hold.
        for _ in 0..40 {
            tick(&mut w, None);
            w.battle.step_action_plate_glides();
        }
        assert!(w.arts_input_closing_view().is_none());
        tick(&mut w, Some(PadButton::Circle));
        assert!(w.battle.arts_input.is_none(), "the entry closed");
        // The cancel's own pass stores the flow byte and runs the step.
        assert_eq!(w.battle.flow, flow, "{option:?}");
        assert_eq!(w.battle.surface_glide().map(|g| g.0), Some(step));
        assert_eq!(
            matches!(
                w.battle.command.as_ref().map(|c| &c.phase),
                Some(CommandPhase::AttackMode { .. })
            ),
            option == SelectAttackOpt::Select
        );
        // The records stand where they rose until the stepper's next pass.
        assert_eq!(
            w.arts_input_closing_view().and_then(|v| v.chip_exit),
            Some(0)
        );
        for e in 1..0x10u8 {
            w.battle.step_action_plate_glides();
            assert_eq!(
                w.arts_input_closing_view().and_then(|v| v.chip_exit),
                Some(e),
                "pass {e}"
            );
        }
        w.battle.step_action_plate_glides();
        assert!(w.arts_input_closing_view().is_none(), "landed");
        assert!(w.battle.arts_input_closing.is_none());
    }
}
