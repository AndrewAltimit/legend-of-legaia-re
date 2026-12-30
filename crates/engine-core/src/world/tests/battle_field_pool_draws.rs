//! The field scene's actor-pool parts are off retail's lists during a
//! battle (`World::field_pool_drawn`): the per-stage init `FUN_8001E1B4`
//! re-seeds the actor pool on the way in, so the field's ambient tree and
//! stager parts draw nothing there, and come back with the parked pool on
//! the return. `map01`'s mist puffs, kept live through a fight, stacked into
//! a white bar on the horizon of Kemaro's low camera.

use super::*;
use legaia_engine_mode::mode::SceneMode;

/// An ambient `0x4000` sprite-arm node: one blended quad.
fn mist_sheet() -> crate::world::ambient::AmbientPart {
    let mut s = legaia_engine_vm::move_vm::ActorState {
        move_substate: legaia_engine_effects::effect_sprite_arm::DRAW_KIND_MULTI as i16,
        field_9e: legaia_engine_effects::effect_sprite_arm::SPRITE_ARM_BIT,
        field_72: 0x1000,
        field_74: 0xC100_0000,
        ..Default::default()
    };
    s.set_actor_u16(0xB4, 0x40);
    s.set_actor_u16(0xB6, 0x20);
    s.set_actor_u16(0xAC, 0x3F);
    s.set_actor_u16(0xAE, 0x1F);
    s.set_actor_u16(0xB0, 0x0015);
    s.set_actor_u16(0xB2, 0x7DC0);
    s.set_actor_u32(0xA0, 0x0080_8080);
    crate::world::ambient::AmbientPart {
        record_off: 0,
        model_sel: -1,
        reserved: 0,
        buf: Vec::new(),
        state: s,
        finished: false,
        cell_fx: None,
        scroll_fx: Vec::new(),
        cycler: Default::default(),
        prev_morph_weights: Default::default(),
        last_vm_ops: 0,
        last_vm_cycles: 0,
        vm_entered: false,
        last_image_moves: 0,
        scroll_fired: false,
        behind_walk: false,
    }
}

#[test]
fn field_ambient_parts_draw_on_the_field_and_not_in_a_battle() {
    let mut w = World::new();
    w.ambient.fx.push(mist_sheet());
    w.mode = SceneMode::Field;
    assert!(w.field_pool_drawn());
    assert_eq!(w.active_effect_kind4_draws().len(), 1, "the field draws it");
    w.mode = SceneMode::Battle;
    assert!(!w.field_pool_drawn());
    assert!(
        w.active_effect_kind4_draws().is_empty(),
        "the battle's re-seeded pool holds no field part"
    );
    assert!(w.active_field_fx_part_draws().is_empty());
    assert_eq!(w.ambient.fx.len(), 1, "kept for the return to the field");
    w.mode = SceneMode::Field;
    assert_eq!(
        w.active_effect_kind4_draws().len(),
        1,
        "back after the battle"
    );
}

/// The parked pool does not tick: a mode switch into a fight re-seeds the
/// lists (`FUN_8001E1B4`), so no field part's pass is banked for the return,
/// which would have run them all on its first frame.
#[test]
fn field_ambient_parts_bank_no_passes_through_a_battle() {
    let mut w = World::new();
    w.ambient.fx.push(mist_sheet());
    w.mode = SceneMode::Battle;
    for _ in 0..120 {
        let _ = w.tick();
    }
    assert_eq!(
        w.ambient.pending_game_ticks + w.ambient.ticked_ahead,
        0,
        "nothing banked in the fight"
    );
    w.mode = SceneMode::Field;
    for _ in 0..8 {
        let _ = w.tick();
    }
    // The world runs them ahead of the placements and owes their VRAM half.
    assert!(
        w.ambient.pending_game_ticks + w.ambient.ticked_ahead > 0,
        "the field's passes run"
    );
}

/// The battle intro makes the same re-seed on its init (`FUN_801CE8CC` ->
/// `FUN_8001DCF8` -> `FUN_8001E1B4`) while the world is still in the field's
/// mode: no part's pass is banked under it, so none of their `rand()` words
/// come between the intro's seeding and the fight's formation roll.
#[test]
fn field_ambient_parts_bank_no_passes_under_the_battle_intro() {
    use legaia_engine_battle::encounter::{
        EncounterRoll, EncounterSession, EncounterTable, EncounterTracker,
    };
    let mut w = World::new();
    w.mode = SceneMode::Field;
    w.ambient.fx.push(mist_sheet());
    let mut session = EncounterSession::new(EncounterTracker::new(EncounterTable::default()));
    session.transition_frames = 100;
    session.trigger_with(EncounterRoll {
        formation_id: 3,
        row_index: 0,
        roll_q8: 0,
    });
    w.set_encounter_session(Some(session));
    assert!(w.battle_intro_owns_frame());
    for _ in 0..40 {
        let _ = w.tick();
    }
    assert!(w.battle_intro_owns_frame(), "still under the intro");
    assert_eq!(w.ambient.pending_game_ticks + w.ambient.ticked_ahead, 0);
}

/// The camera-offset ease's caller `FUN_801DA51C` is a field-list handler:
/// it does not step in a fight, where the player's slot holds a battle seat.
#[test]
fn the_camera_offset_ease_stands_still_in_a_battle() {
    let mut w = World::new();
    w.install_field_player(0);
    w.mode = SceneMode::Battle;
    w.camera.offset_ease = 0x3C;
    w.camera.scene_offset = 0x200;
    for _ in 0..60 {
        let _ = w.tick();
    }
    assert_eq!(w.camera.offset_ease, 0x3C);
}

/// A walk-on record's first slice runs in the host's dispatch, behind the
/// world tick, and its context stands on list `0`: the part walk the tick
/// held for it covers a part that slice seats, once.
#[test]
fn a_part_a_walk_on_record_seats_takes_the_crossings_walk() {
    let mut w = World::new();
    w.npcs.ambient_owed = true;
    w.ambient.walk_pass_unbanked = true;
    let mut part = mist_sheet();
    part.state.wait_timer = 0x40;
    w.ambient.fx.push(part);
    w.run_owed_field_npc_ambient();
    let drain = i16::from(w.clock.frame_step.max(1)) * 8;
    assert_eq!(w.ambient.fx[0].state.wait_timer, 0x40 - drain);
    assert_eq!(w.ambient.pending_game_ticks, 0, "one walk a pass");
}

/// Retail walks the part list behind the list-`0` script contexts whether
/// or not it held anything when the pass began, so a part a record context
/// seats takes its walk tick on that pass (`FUN_80021B04` links it at list
/// `1`'s tail). A pass that banked no tick on an empty list banks one when
/// the scripts seated parts, and only on a pass.
#[test]
fn a_part_seated_on_an_empty_list_takes_the_pass_walk() {
    let mut w = World::new();
    w.ambient.walk_pass_unbanked = true;
    w.bank_part_walk_for_new_parts(true);
    assert_eq!(
        w.ambient.pending_game_ticks, 0,
        "nothing seated, nothing to walk"
    );
    assert!(!w.ambient.walk_pass_unbanked, "the pass's mark is spent");

    w.ambient.walk_pass_unbanked = true;
    w.ambient.fx.push(mist_sheet());
    w.bank_part_walk_for_new_parts(false);
    assert_eq!(w.ambient.pending_game_ticks, 0, "no walk between passes");

    w.ambient.walk_pass_unbanked = true;
    w.bank_part_walk_for_new_parts(true);
    assert_eq!(w.ambient.pending_game_ticks, 1, "the seating pass walks it");
    w.bank_part_walk_for_new_parts(true);
    assert_eq!(w.ambient.pending_game_ticks, 1, "one walk a pass");
}

/// A record op `0x44` spawned runs its first slice behind a part walk that
/// is already made: the parts it seated take that walk's tick, the parts
/// that stood there before it do not take a second.
#[test]
fn a_part_a_spawned_record_seats_behind_the_walk_takes_its_tick() {
    let mut w = World::new();
    let mut part = mist_sheet();
    part.state.wait_timer = 0x40;
    w.ambient.fx.push(part.clone());
    w.ambient.fx.push(part.clone());
    w.walk_parts_seated_behind_tick(1);
    let drain = i16::from(w.clock.frame_step.max(1)) * 8;
    let waits = |w: &World| [0, 1].map(|i| w.ambient.fx[i].state.wait_timer);
    assert_eq!(waits(&w), [0x40, 0x40 - drain]);

    // A crossing's walk is still held for the slice, and covers it.
    w.npcs.ambient_owed = true;
    w.ambient.walk_pass_unbanked = true;
    w.walk_parts_seated_behind_tick(1);
    assert_eq!(waits(&w), [0x40, 0x40 - drain]);
}

/// A part a list-`2` script seats (a talk's or a placement's) stands behind
/// the part walk retail has already made: the walk the pass still owes here
/// leaves it alone, and the next one ticks it.
#[test]
fn a_part_a_list_two_script_seats_waits_a_pass() {
    let mut w = World::new();
    w.ambient.pending_game_ticks = 1;
    assert!(!w.ambient.list_two_runs);
    w.with_list_two_context(|w| {
        assert!(w.ambient.list_two_runs);
        let mut part = mist_sheet();
        part.behind_walk = true;
        w.ambient.fx.push(part);
    });
    assert!(!w.ambient.list_two_runs, "the slice's end drops the mark");
    let pc = w.ambient.fx[0].state.pc;
    let wait = w.ambient.fx[0].state.wait_timer;
    w.run_banked_ambient_part_ticks();
    let at = |w: &World| (w.ambient.fx[0].state.pc, w.ambient.fx[0].state.wait_timer);
    assert_eq!(at(&w), (pc, wait), "the owed walk passes it over");
    assert!(!w.ambient.fx[0].behind_walk, "once");
}
