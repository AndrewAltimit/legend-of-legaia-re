//! The battle open holds the first round in every fight: flow `0x00` and
//! `0x0A` run after the entry sweep's park, `0x0B` drains the intro timer
//! under the enemy names, and only its expiry lets the flow reach `0x14`
//! (`FUN_801D0748`, `0x801D0DD0..0x801D0EBC`). Measured on retail:
//! `gaza2_card_battle_init` and a `karisto_sol_pre_encounter` encounter both
//! store `0x0A` / `0x0B` at `+3` / `+6` vsyncs past the park, expire at `+97`
//! and read `0x1E` at `+99`.

use legaia_engine_battle::monster_catalog::{FormationDef, FormationSlot};
use legaia_engine_battle_menus::battle_flow::BattleFlowState;
use legaia_engine_battle_menus::battle_open::{BANNER_FRAMES, PLAIN_OPEN_FRAMES};

use super::super::battle::INTRO_LEAD_PASSES;
use super::*;

fn open_world() -> World {
    let mut world = World::new();
    world.toggles.live_gameplay_loop = true;
    world.battle.player_driven = true;
    world.enter_battle_from_formation(&FormationDef::new(7, vec![FormationSlot::new(1)]));
    world.battle.camera = None;
    world
}

/// No sweep in the way: the ticks from the first pass to the prompt are the
/// lead, the hold and the release.
#[test]
fn the_prompt_waits_for_the_lead_and_the_hold() {
    let mut world = open_world();
    assert!(
        world.battle.round_open_pending,
        "the entry's round start waits"
    );
    let hold = u32::from(INTRO_LEAD_PASSES) + u32::from(PLAIN_OPEN_FRAMES);
    for t in 0..hold {
        assert!(world.battle.command.is_none(), "no prompt at tick {t}");
        assert_eq!(world.battle.flow, BattleFlowState::Idle, "tick {t}");
        world.live_battle_tick();
    }
    assert_eq!(world.battle.intro_names_frames, 0);
    world.live_battle_tick();
    assert!(!world.battle.round_open_pending);
    assert_eq!(world.battle.flow, BattleFlowState::TurnPrompt);
    assert!(world.battle.command.is_some(), "Begin | Run is up");
}

/// A later round start owes the open nothing.
#[test]
fn a_later_round_is_not_held() {
    let mut world = open_world();
    for _ in 0..u32::from(INTRO_LEAD_PASSES) + u32::from(PLAIN_OPEN_FRAMES) + 1 {
        world.live_battle_tick();
    }
    assert!(!world.battle.battle_open_held());
    world.battle.command = None;
    world.begin_battle_round();
    assert!(!world.battle.round_open_pending);
    assert!(world.battle.command.is_some());
}

/// The sweep owns the opening first: nothing of the lead runs under it.
#[test]
fn the_lead_waits_out_the_entry_sweep() {
    use legaia_engine_battle_vm::battle_cam_script::{BattleCamPhase, BattleCamera};
    let mut world = open_world();
    let mut cam = BattleCamera::new(BattleCamPhase::Menu, 0);
    cam.start_entry_sweep();
    world.battle.camera = Some(cam);
    for _ in 0..8 {
        world.live_battle_tick();
    }
    assert_eq!(world.battle.intro_lead_passes, INTRO_LEAD_PASSES);
    assert_eq!(world.battle.intro_names_frames, PLAIN_OPEN_FRAMES);
}

/// The formation banner is flow `0x0A`'s, so it stands with the names; an
/// ambush takes `0x0B`'s jump to `0xFE` only on the hold's expiry.
#[test]
fn an_ambush_raises_its_banner_after_the_lead_and_strikes_after_the_hold() {
    use legaia_engine_battle_loop::round_flow::RoundPhase;
    let mut world = open_world();
    world.battle_ctx.formation_advantage = 1;
    world.battle.tutorial_boxes.clear();
    world.open_battle_formation();
    world.begin_battle_round();
    assert!(world.battle.round_open_pending);
    assert_eq!(world.battle.intro_names_frames, BANNER_FRAMES);
    assert!(world.battle.tutorial_boxes.is_empty(), "no banner yet");
    for _ in 0..INTRO_LEAD_PASSES {
        world.live_battle_tick();
    }
    assert!(!world.battle.tutorial_boxes.is_empty(), "banner up");
    assert_ne!(world.battle.round_flow.phase, RoundPhase::Execute);
}

/// `0x0B` stores `0x14` on its expiry pass and the next pass runs `0x14`,
/// whose sub-draw step `0` spawns the round prompt behind that pass's glide
/// stepper (`jal 0x801D9BBC` at `0x801D0B2C`): at step `2` the prompt opens
/// two vsyncs after the expiry and draws its spawn pass at `elapsed = 0`,
/// and that pass reads no press.
#[test]
fn the_first_prompt_opens_a_pass_after_the_expiry_unstepped() {
    use legaia_engine_system::input::PadButton;
    let mut world = open_world();
    let mut vsync = 0u32;
    let mut tick = |world: &mut World, pad: u16| {
        world.battle.anim_pass_vsyncs = if vsync.is_multiple_of(2) { 2 } else { 0 };
        vsync += 1;
        world.set_pad(pad);
        world.live_battle_tick();
    };
    while world.battle.intro_names_frames > 0 || world.battle.intro_lead_passes > 0 {
        tick(&mut world, 0);
        assert!(world.battle.command.is_none());
    }
    // The tick between: no pass, no `0x14`.
    tick(&mut world, 0);
    assert!(
        world.battle.round_prompt_glide.is_none(),
        "0x14 waits for a pass"
    );
    // The next pass runs `0x14`; a press on it is not the prompt's.
    tick(&mut world, PadButton::Left.mask());
    let glide = world.battle.round_prompt_glide.expect("spawned");
    assert_eq!(glide.elapsed, 0, "drawn unstepped on its spawn pass");
    assert!(world.battle.menu_gate_held);
    assert!(matches!(
        world.battle.command.as_ref().map(|c| &c.phase),
        Some(legaia_engine_battle_menus::battle_input::CommandPhase::RoundPrompt { .. })
    ));
    tick(&mut world, 0);
    assert_eq!(world.battle.round_prompt_glide.expect("glide").elapsed, 0);
    tick(&mut world, 0);
    assert_eq!(world.battle.round_prompt_glide.expect("glide").elapsed, 2);
}

/// The formation banner has no timer of its own: `FUN_800355F0` sweeps it
/// with the names on the pass the intro timer expires
/// (`0x801D0E7C` / `0x801D0EB4`), whatever the frame step.
#[test]
fn the_banner_leaves_with_the_names_on_the_expiry_pass() {
    let mut world = open_world();
    world.battle_ctx.formation_advantage = 1;
    world.battle.tutorial_boxes.clear();
    world.open_battle_formation();
    world.begin_battle_round();
    let mut vsync = 0u32;
    let mut seen_with_names = 0;
    for _ in 0..400 {
        world.battle.anim_pass_vsyncs = if vsync.is_multiple_of(3) { 3 } else { 0 };
        vsync += 1;
        world.set_pad(0);
        world.live_battle_tick();
        let banner = !world.battle.tutorial_boxes.is_empty();
        if world.battle.intro_lead_passes == 0 && world.battle.intro_names_frames > 0 {
            assert!(
                banner,
                "the banner stands while the names do (vsync {vsync})"
            );
            seen_with_names += 1;
        }
        if world.battle.intro_lead_passes == 0 && world.battle.intro_names_frames == 0 {
            assert!(!banner, "swept on the expiry pass (vsync {vsync})");
            break;
        }
    }
    assert!(seen_with_names > 100, "{seen_with_names}");
}

/// The lead is two battle passes, flow `0x00` then `0x0A`, whatever the
/// frame step: the composer runs `+3` / `+6` vsyncs past the park at step
/// `3` and `+2` / `+4` at step `2` (`jal 0x801D0748` at `0x80047014` once a
/// pass). The ticks between passes run no flow arm.
#[test]
fn the_lead_counts_passes_not_vsyncs() {
    for step in [2u8, 3] {
        let mut world = open_world();
        world.battle.tutorial_boxes.clear();
        world.battle_ctx.formation_advantage = 1;
        world.open_battle_formation();
        world.begin_battle_round();
        let mut raised_at = None;
        for vsync in 1..=12u32 {
            world.battle.anim_pass_vsyncs = if vsync.is_multiple_of(u32::from(step)) {
                step
            } else {
                0
            };
            world.set_pad(0);
            world.live_battle_tick();
            if world.battle.intro_lead_passes == 0 {
                raised_at = Some(vsync);
                break;
            }
        }
        assert_eq!(raised_at, Some(2 * u32::from(step)), "step {step}");
        assert!(
            !world.battle.tutorial_boxes.is_empty(),
            "banner up, step {step}"
        );
        assert_eq!(
            world.battle.intro_names_frames, BANNER_FRAMES,
            "step {step}"
        );
    }
}

/// The open's passes are frames the pacer measures (`FUN_80016B6C`): the
/// sweep passes ahead of the stage load cost the frame driver's bare work
/// and run at step `1`, as every PCSX-Redux opening reads them (`95..98`
/// hblanks at entry counters `0x80..0x83`).
#[test]
fn the_sweep_passes_ahead_of_the_load_run_at_step_one() {
    use legaia_engine_battle_vm::battle_cam_script::{BattleCamPhase, BattleCamera};
    let mut world = open_world();
    world.toggles.battle_sm_frame_cadence = true;
    let mut cam = BattleCamera::new(BattleCamPhase::Menu, 0);
    cam.start_entry_sweep();
    world.battle.camera = Some(cam);
    assert!(world.battle.stage_registration_pending);
    assert_eq!(world.battle.frame_cost_step, 2, "the entry's step");
    world.battle.anim_pass_vsyncs = 2;
    world.live_battle_tick();
    // The frame tail closes the pass and pushes its cost.
    world.close_pass_frame_cost();
    assert_eq!(
        world.battle.frame_cost_step, 1,
        "the pass ahead of the load reads the bare frame's step"
    );
    assert!(world.battle.round_open_pending);
}

/// The stage loader seats every occupied slot's colour word
/// (`FUN_800513F0`): the party lit (`0x20080200`, `0x800515F4`), each
/// monster at half (`0x10040100`, `0x80051874`), so the tint pass eases a
/// monster up from half brightness and never a body up from black.
#[test]
fn the_stage_load_seats_the_party_lit_and_the_monsters_at_half() {
    use legaia_engine_battle_vm::battle_formulas::{MONSTER_SEAT_LANES, TINT_NEUTRAL};
    let mut world = open_world();
    world.run_battle_stage_load();
    let party = usize::from(world.party.party_count);
    assert_eq!(world.actors[0].battle.render_color, TINT_NEUTRAL);
    assert_eq!(world.actors[party].battle.render_color, MONSTER_SEAT_LANES);
}
