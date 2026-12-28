//! The arms that leave a command surface for the ring store the flow byte
//! and run their sub-draw step on the same pass (`FUN_801D0748`): the target
//! cursor's commit walking on to the next member (step `0x0E`), the item and
//! magic windows' cancels (`6` / `8`). The stepper moves the step's records
//! from the next pass, the menu SM reads no press until they land, and the
//! surface the arm opened reads the pad on the pass after - once.

use super::*;
use legaia_engine_battle_menus::battle_flow::BattleFlowState as Flow;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_system::input::PadButton;

fn seated(party: u8) -> World {
    let mut w = World::new();
    while w.actors.len() < 8 {
        w.actors.push(Actor::default());
    }
    w.enter_battle(party, 4);
    w.battle.player_driven = true;
    w.mode = SceneMode::Battle;
    w.load_party(legaia_save::Party::zeroed(usize::from(party)));
    for i in 0..usize::from(party) + 4 {
        w.actors[i].active = true;
        w.actors[i].battle.max_hp = 400;
        w.actors[i].battle.hp = 400;
        w.actors[i].battle.liveness = 1;
    }
    // One battle pass a vsync: every tick runs the stepper.
    w.toggles.battle_sm_frame_cadence = false;
    w
}

/// One vsync of the battle loop with `pad` down.
fn vsync(w: &mut World, pad: Option<PadButton>) {
    w.clock.display_frames += 1;
    w.clock.credited_frames += 1;
    w.battle.anim_pass_vsyncs = w.battle_anim_pass_vsyncs();
    w.input.set_pad(pad.map_or(0, PadButton::mask));
    w.live_battle_tick();
}

/// Tick with no press until the menu SM dispatches again.
fn settle(w: &mut World) {
    for _ in 0..64 {
        vsync(w, None);
        if !w.battle.menu_gate_held && w.battle.surface_glide().is_none() {
            return;
        }
    }
    panic!("the hold never opened");
}

/// The target cursor's commit (`0x5A`) walks on to the next member's ring:
/// one step, `0x0E`, its records gliding sixteen passes, and the ring's
/// first dispatched pass right after they land. Recording the flow byte's
/// move on the ring's next tick instead ran a second step (`0x31`, the
/// cursor's own cancel) once the first had landed, which slid the ring in
/// twice and held the pad sixteen vsyncs more.
#[test]
fn a_commit_walks_on_to_the_next_ring_on_one_step() {
    let mut w = seated(2);
    w.open_battle_command(0);
    settle(&mut w);
    vsync(&mut w, Some(PadButton::Cross)); // Begin
    settle(&mut w);
    vsync(&mut w, Some(PadButton::Left)); // Attack -> Auto | Command
    settle(&mut w);
    vsync(&mut w, Some(PadButton::Left)); // Auto -> the target cursor
    settle(&mut w);
    assert_eq!(w.battle.flow, Flow::TargetSelect);
    vsync(&mut w, Some(PadButton::Cross)); // commit
    assert_eq!(
        w.battle.flow,
        Flow::CategoryMenu,
        "stored on the commit's pass"
    );
    assert_eq!(w.battle.surface_glide(), Some((0x0E, 0, 16)));
    for pass in 1..=16u8 {
        vsync(&mut w, None);
        assert!(w.battle.menu_gate_held, "pass {pass} is held");
        assert_eq!(w.battle.surface_step, Some(0x0E), "pass {pass}");
    }
    vsync(&mut w, None);
    assert!(!w.battle.menu_gate_held, "the ring dispatches");
    assert_eq!(w.battle.surface_step, Some(0x0E), "no second step");
    assert!(w.battle.surface_glide().is_none());
}

/// The item window's cancel back to the ring (result `3`) runs step `6` on
/// its own pass, and the window stands as it was before the cancel while its
/// records leave (`BattleState::item_menu_closing`), gone once they land.
#[test]
fn the_item_windows_cancel_sends_the_window_off_under_the_ring() {
    let mut w = seated(1);
    w.open_battle_command(0);
    settle(&mut w);
    w.battle.command = None;
    w.battle.item_menu = Some(w.build_battle_item_session());
    w.battle.set_battle_flow(Flow::ItemWindow);
    settle(&mut w);
    vsync(&mut w, Some(PadButton::Circle));
    assert!(w.battle.item_menu.is_none());
    assert_eq!(w.battle.flow, Flow::CategoryMenu);
    assert_eq!(w.battle.surface_glide(), Some((6, 0, 16)));
    assert!(matches!(
        w.battle.item_menu_closing.as_ref().map(|m| m.state),
        Some(legaia_engine_menus::inventory_use::InventoryUseState::Browsing { .. })
    ));
    for _ in 0..15 {
        vsync(&mut w, None);
        assert!(w.battle.item_menu_closing.is_some());
    }
    vsync(&mut w, None);
    assert!(w.battle.item_menu_closing.is_none(), "landed");
}

/// The pad builder latches the edge word `_DAT_8007B874` once a battle frame,
/// so the action SM's pass reads a press made on any vsync of the frame
/// before it: the capture banner's hold (`0x52`) is cut short by a tap
/// whichever vsync of a step-`2` frame it lands on.
#[test]
fn the_capture_banner_takes_a_tap_between_two_passes() {
    use legaia_engine_battle_vm::battle_action::ActionState;
    let hold = |tap: Option<u32>| {
        let mut w = seated(1);
        w.toggles.battle_sm_frame_cadence = true;
        w.battle.frame_clock.set_step(0, 2);
        w.battle_ctx.action_state = ActionState::DoneSeruAbsorb.as_byte();
        w.battle_ctx.frame_timer = 0xB4;
        w.battle_ctx.absorbed_seru = 1;
        for t in 0..400 {
            vsync(&mut w, (tap == Some(t)).then_some(PadButton::Cross));
            if w.battle_ctx.action_state != ActionState::DoneSeruAbsorb.as_byte() {
                return t;
            }
        }
        panic!("the banner never closed");
    };
    let full = hold(None);
    assert!(full > 170, "{full}");
    for tap in [40, 41] {
        let held = hold(Some(tap));
        assert!((60..=66).contains(&held), "tap on {tap}: {held}");
    }
}
