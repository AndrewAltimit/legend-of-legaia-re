//! Scene-level gates: the hidden-NPC restore and the prologue colour grade and
//! depth cue.

use crate::world::World;
use legaia_engine_field::man_field_scripts::FIELD_OFFMAP_HIDE_XZ;

#[test]
fn restore_hidden_field_npcs_unparks_only_the_hide_box() {
    let mut w = World::default();
    // Two townsfolk parked off-map by the opening cutscene, one NPC left at
    // a real tile (e.g. a mid-scene walker), plus stale headings for all.
    let hide = FIELD_OFFMAP_HIDE_XZ;
    w.npcs.positions.insert(1, (hide, hide));
    w.npcs.positions.insert(2, (hide, hide));
    w.npcs.positions.insert(3, (2880, 5440));
    w.npcs.headings.insert(1, 0x800);
    w.npcs.headings.insert(2, 0x000);
    w.npcs.headings.insert(3, 0x400);

    w.restore_hidden_field_npcs();

    // The hide-box NPCs lose their overrides (render falls back to the MAN
    // spawn); the on-tile NPC and its heading are untouched.
    assert!(!w.npcs.positions.contains_key(&1));
    assert!(!w.npcs.positions.contains_key(&2));
    assert!(!w.npcs.headings.contains_key(&1));
    assert!(!w.npcs.headings.contains_key(&2));
    assert_eq!(w.npcs.positions.get(&3), Some(&(2880, 5440)));
    assert_eq!(w.npcs.headings.get(&3), Some(&0x400));
}

#[test]
fn restore_hidden_field_npcs_noop_when_none_parked() {
    let mut w = World::default();
    w.npcs.positions.insert(5, (1000, 2000));
    w.restore_hidden_field_npcs();
    assert_eq!(w.npcs.positions.get(&5), Some(&(1000, 2000)));
}

#[test]
fn scene_color_grade_only_on_the_prologue_cutscene() {
    let mut w = World::new();
    // No scene / arbitrary field scene -> ungraded natural colour.
    assert!(w.scene_color_grade().is_none());
    w.set_active_scene_label("town01");
    assert!(
        w.scene_color_grade().is_none(),
        "the Rim Elm hand-off renders in full colour"
    );
    // The opdeene prologue cutscene renders through the warm sepia grade.
    w.set_active_scene_label(legaia_game_tables::new_game::OPENING_CUTSCENE_SCENE);
    assert_eq!(
        w.scene_color_grade(),
        Some(legaia_engine_system::fade::ColorGrade::PROLOGUE_SEPIA)
    );
}

#[test]
fn scene_depth_cue_tracks_the_prologue_grade_gate() {
    let mut w = World::new();
    // Interactive scenes stage NO depth-cue ramp: the renderer's ramp-off
    // path is the pre-ramp identity, so town01 pixels are unchanged.
    assert!(w.scene_depth_cue().is_none());
    w.set_active_scene_label("town01");
    assert!(
        w.scene_depth_cue().is_none(),
        "interactive field renders without the far-colour pull"
    );
    // All three prologue legs pull toward the gold far colour.
    for scene in ["opdeene", "opstati", "opurud"] {
        w.set_active_scene_label(scene);
        assert_eq!(
            w.scene_depth_cue(),
            Some(legaia_engine_system::fade::DepthCueRamp::PROLOGUE_GOLD),
            "{scene} stages the prologue depth-cue ramp"
        );
    }
}

/// The MAN loader raises system flag 7 (`0x80085758 |= 1` at `0x8003AEF4`),
/// and a partition-2 record that lists it in C1 stops passing its gates -
/// the developer walk-on records retail never spawns.
#[test]
fn man_load_raises_flag_7_and_shuts_its_c1_records() {
    let mut w = World::default();
    assert!(w.p2_record_gates_pass(&[crate::world::MAN_LOAD_FLAG], &[]));
    w.man_load_entry_flags();
    assert!(w.system_flag_test(7));
    assert_eq!(w.flags.system_flags.first().copied(), Some(0x01));
    assert!(!w.p2_record_gates_pass(&[crate::world::MAN_LOAD_FLAG], &[]));
    // A record that does not name it is untouched.
    assert!(w.p2_record_gates_pass(&[0x225], &[]));
}

/// The loader's next write is flag `0x16`: raised by the first scene load
/// after the boot latch and cleared by every other (`0x8003AEFC..0x8003AF28`).
/// A cold-booted New Game holds it in `opdeene`, a card load in the save's
/// scene; a card load's re-applied bank keeps what the load wrote.
#[test]
fn the_first_scene_since_boot_raises_flag_0x16_once() {
    use crate::world::MAN_LOAD_FIRST_SCENE_FLAG as FIRST;
    let mut w = World::default();
    w.system_flag_set(FIRST);
    w.man_load_entry_flags();
    assert!(!w.system_flag_test(FIRST), "no latch: the load clears it");
    w.begin_new_game();
    assert!(w.man_load_boot_latch);
    w.man_load_entry_flags();
    assert!(w.system_flag_test(FIRST), "the first load raises it");
    assert!(!w.man_load_boot_latch, "and spends the latch");
    w.system_flag_clear(FIRST);
    w.reapply_man_load_entry_flags();
    assert!(w.system_flag_test(FIRST), "a re-applied bank keeps it");
    w.man_load_entry_flags();
    assert!(!w.system_flag_test(FIRST), "the next load clears it");
}

#[test]
fn a_raised_retire_bit_parks_the_placement_and_drops_its_channel() {
    use legaia_engine_field::field_channels::{CONTEXT_RETIRE_BIT, FieldChannel, resolve_target};
    use legaia_engine_vm::field::FieldCtx;

    let mut w = World::new();
    w.npcs.positions.insert(5, (640, 640));
    w.field_vm.channels = vec![FieldChannel {
        placement_index: 5,
        ctx: FieldCtx {
            script_id: 28,
            flags: CONTEXT_RETIRE_BIT,
            ..FieldCtx::default()
        },
        record_offset: 0,
        pc: 0,
        done: false,
        object_bind: false,
    }];
    w.sweep_field_channel_lifetimes();
    assert_eq!(
        w.npcs.positions.get(&5),
        Some(&(FIELD_OFFMAP_HIDE_XZ, FIELD_OFFMAP_HIDE_XZ))
    );
    assert_eq!(resolve_target(&w.field_vm.channels, 28), None);
    assert!(w.field_npc_live_anchor(5, (0, 0)).is_none());

    // A finished cutscene's restore is not a respawn.
    w.npcs.entry_positions.insert(5, (640, 640));
    w.restore_hidden_field_npcs();
    assert_eq!(
        w.npcs.positions.get(&5),
        Some(&(FIELD_OFFMAP_HIDE_XZ, FIELD_OFFMAP_HIDE_XZ))
    );
}

#[test]
fn a_retired_object_leaves_the_draw_set_with_its_channel_kept() {
    use legaia_engine_field::field_channels::{CONTEXT_RETIRE_BIT, FieldChannel};
    use legaia_engine_vm::field::FieldCtx;

    let mut w = World::new();
    w.field_vm.channels = vec![FieldChannel {
        placement_index: 11,
        ctx: FieldCtx {
            script_id: 11,
            field_72: 0x1000,
            flags: CONTEXT_RETIRE_BIT,
            ..FieldCtx::default()
        },
        record_offset: 0,
        pc: 0,
        done: false,
        object_bind: true,
    }];
    assert!(w.hidden_object_records().contains(&11));
}
