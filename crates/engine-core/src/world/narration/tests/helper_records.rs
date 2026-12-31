//! Spawned helper records: install, the one-shot gate, the bounded context
//! table, index rebase and the opening-chain abandon.

use crate::world::World;

/// Build a minimal MAN whose partition 2 carries the given record
/// bodies (each already in the named-record shape from [`p2_record`]).
/// `n0` / `n1` fill the partition-0/1 counts so the op-`0x44` global
/// re-base (`global - N0 - N1`) is exercised.
fn man_with_p2_records(
    records: &[Vec<u8>],
    n0: i16,
    n1: i16,
) -> (legaia_scene_formats::man_section::ManFile, Vec<u8>) {
    use legaia_scene_formats::man_section::{ManFile, ManHeader, SectionRef};
    let data_region_offset = 0x40usize;
    let mut man = vec![0u8; data_region_offset];
    let mut offsets = Vec::new();
    for body in records {
        offsets.push((man.len() - data_region_offset) as u32);
        man.extend_from_slice(body);
    }
    let header = ManHeader {
        status_flags: 0,
        low_flag: false,
        depth_lut: [0; 16],
        partition_counts: [n0, n1, records.len() as i16],
        u24_at_28: 0,
    };
    let man_file = ManFile {
        header,
        partitions: [vec![], vec![], offsets],
        data_region_offset,
        sections: std::array::from_fn(|_| SectionRef {
            offset: man.len(),
            length: 0,
        }),
    };
    (man_file, man)
}

/// A partition-2 named-record body: 1-char name, empty C0, the given C1
/// story-flag OR-gate, empty C2, then `script`.
fn p2_record(c1: &[u16], script: &[u8]) -> Vec<u8> {
    let mut r = vec![1u8, 0x41, 0x00]; // name_len=1 + 2 SJIS name bytes
    r.push(0); // C0 empty
    r.push(c1.len() as u8);
    for f in c1 {
        r.extend_from_slice(&f.to_le_bytes());
    }
    r.push(0); // C2 empty
    r.extend_from_slice(script);
    r
}

#[test]
fn helper_record_installs_and_executes_without_modal_attributes() {
    // A mid-play spawned record (GFLAG_SET 26 then run-off-end) installs
    // as a concurrent helper context: it executes its script by the next
    // frame slice and never touches the modal timeline slot.
    let (mf, man) = man_with_p2_records(&[p2_record(&[], &[0x2E, 0x1A])], 0, 0);
    let mut w = World::new();
    assert!(w.install_helper_record(&mf, &man, 0));
    assert_eq!(w.field_vm.helper_contexts.len(), 1);
    assert!(
        !w.cutscene_timeline_active(),
        "a helper spawn never installs the modal cutscene timeline"
    );
    w.step_helper_contexts();
    assert_ne!(
        w.flags.story_flags & crate::world::PROLOGUE_HANDOFF_FLAG,
        0,
        "the helper record's GFLAG_SET executed"
    );
    assert!(
        w.field_vm.helper_contexts.is_empty(),
        "a completed helper context is dropped from the table"
    );
}

/// The spawn's own game frame steps the new context once and the siblings
/// not again; between game frames it waits.
#[test]
fn a_spawned_record_takes_its_first_slice_in_the_frame_that_spawned_it() {
    let wait = [0x4A, 0x10, 0x00, 0x21];
    let (mf, man) = man_with_p2_records(&[p2_record(&[], &wait), p2_record(&[], &wait)], 0, 0);
    let mut w = World::new();
    assert!(w.install_helper_record(&mf, &man, 0));
    assert!(w.install_helper_record(&mf, &man, 1));
    let stepped = |w: &World| -> Vec<bool> {
        w.field_vm
            .helper_contexts
            .iter()
            .map(|t| t.stepped)
            .collect()
    };
    w.clock.game_tick_fired = false;
    w.step_last_helper_in_spawn_pass();
    assert_eq!(stepped(&w), [false, false], "off the game frame");
    w.clock.game_tick_fired = true;
    w.step_last_helper_in_spawn_pass();
    assert_eq!(stepped(&w), [false, true]);
}

/// A clip that first slice restarts takes the bind's step and the frame's own
/// tick, as retail's placement list is walked after the record: `eddoman`
/// `P2[7]`'s `A2 15 0F` reads `32` at rate `8` and frame step `2`.
#[test]
fn a_clip_restarted_in_the_spawn_pass_takes_the_frames_tick_too() {
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;
    let poke = [0xA2, 0x15, 0x02, 0x4A, 0x10, 0x00, 0x21];
    let (mf, man) = man_with_p2_records(&[p2_record(&[], &poke)], 0, 0);
    let mut w = World::new();
    w.mode = legaia_engine_mode::mode::SceneMode::Field;
    w.clock.game_tick_live = true;
    w.clock.game_tick_fired = true;
    w.clock.frame_step = 2;
    w.locomotion.scene_clip_meta = vec![(40, false, 1); 2];
    w.field_vm.channels = vec![FieldChannel {
        placement_index: 4,
        ctx: FieldCtx {
            script_id: 0x15,
            field_6a: 8,
            ..FieldCtx::default()
        },
        record_offset: 0,
        pc: 0,
        done: false,
        object_bind: false,
    }];
    assert!(w.install_helper_record(&mf, &man, 0));
    w.step_last_helper_in_spawn_pass();
    let c = w
        .npcs
        .clip_cursors
        .get(&4)
        .expect("the poke binds the clip");
    assert_eq!((c.anim_id, c.cursor), (2, 32));
}

/// A modal record whose first field frame runs ahead of it takes its first
/// slice on the next game frame, not on the vsync behind the owed one.
#[test]
fn a_record_behind_an_owed_frame_waits_for_the_next_game_frame() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    let mut w = World::new();
    w.mode = legaia_engine_mode::mode::SceneMode::Field;
    w.clock.game_tick_live = true;
    w.cutscene.record_frames_owed = 1;
    w.cutscene.timeline = Some(CutsceneTimeline::new(vec![0x4A, 0xFF, 0x7F], 0));
    let mut stepped = Vec::new();
    for fired in [true, false, true] {
        w.clock.game_tick_fired = fired;
        w.step_cutscene_timeline();
        stepped.push(w.cutscene.timeline.as_ref().is_some_and(|t| t.stepped));
    }
    assert_eq!(stepped, [false, false, true]);
}

#[test]
fn helper_record_honors_c1_one_shot_gate() {
    // C1 blocks the spawn when ANY listed flag is set (the one-shot
    // latch) - the same FUN_8003BDE0 gate walk as the modal install.
    let (mf, man) = man_with_p2_records(&[p2_record(&[0x0193], &[0x21])], 0, 0);
    let mut w = World::new();
    assert!(w.install_helper_record(&mf, &man, 0), "clear flag: spawns");
    w.field_vm.helper_contexts.clear();
    w.system_flag_set(0x0193);
    assert!(
        !w.install_helper_record(&mf, &man, 0),
        "latched C1 flag blocks the spawn"
    );
    assert!(w.field_vm.helper_contexts.is_empty());
}

#[test]
fn helper_spawn_while_timeline_active_is_not_dropped() {
    // A second spawned record while a modal timeline (or another helper)
    // executes must not be dropped: both helper contexts coexist with the
    // active timeline in the bounded context table.
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    let long_wait = &[0x4A, 0xFF, 0x7F]; // WAIT_FRAMES 0x7FFF: stays live
    let (mf, man) = man_with_p2_records(
        &[p2_record(&[], long_wait), p2_record(&[], long_wait)],
        0,
        0,
    );
    let mut w = World::new();
    w.cutscene.timeline = Some(CutsceneTimeline::new(long_wait.to_vec(), 0));
    assert!(w.cutscene_timeline_active());
    assert!(w.install_helper_record(&mf, &man, 0));
    assert!(w.install_helper_record(&mf, &man, 1));
    assert_eq!(
        w.field_vm.helper_contexts.len(),
        2,
        "concurrent spawns coexist with the modal timeline"
    );
    w.step_helper_contexts();
    assert_eq!(
        w.field_vm.helper_contexts.len(),
        2,
        "waiting helper contexts stay installed across a frame"
    );
    assert!(w.cutscene_timeline_active(), "the modal slot is untouched");
}

#[test]
fn helper_context_table_is_bounded() {
    let (mf, man) = man_with_p2_records(&[p2_record(&[], &[0x4A, 0xFF, 0x7F])], 0, 0);
    let mut w = World::new();
    for _ in 0..crate::world::SPAWNED_CONTEXT_SLOTS {
        assert!(w.install_helper_record(&mf, &man, 0));
    }
    assert!(
        !w.install_helper_record(&mf, &man, 0),
        "a full context table refuses further spawns"
    );
    assert_eq!(
        w.field_vm.helper_contexts.len(),
        crate::world::SPAWNED_CONTEXT_SLOTS
    );
}

#[test]
fn spawned_helper_record_rebases_global_index() {
    // op-0x44 carries a GLOBAL record index; the install re-bases it into
    // partition 2 (`global - N0 - N1`, retail FUN_8003BDE0).
    let (mf, man) = man_with_p2_records(&[p2_record(&[], &[0x2E, 0x1A])], 3, 4);
    let mut w = World::new();
    assert!(
        !w.install_spawned_helper_record(&mf, &man, 2),
        "a global index below N0+N1 cannot re-base"
    );
    assert!(w.install_spawned_helper_record(&mf, &man, 7));
    assert_eq!(w.field_vm.helper_contexts.len(), 1);
}

/// A picker entry mid-opening tears the chain down - flag, timeline,
/// narration - and reports that something was live; a second call is a
/// quiet no-op.
#[test]
fn abandon_opening_chain_tears_down_and_reports() {
    let mut w = World::default();
    w.cutscene.opening_chain_active = true;
    w.cutscene.timeline =
        Some(legaia_engine_field::cutscene_timeline::CutsceneTimeline::new(vec![0], 0));
    assert!(w.cutscene_timeline_active());
    assert!(w.abandon_opening_chain());
    assert!(!w.cutscene.opening_chain_active);
    assert!(!w.cutscene_timeline_active());
    assert!(w.cutscene.narration.is_none() && w.cutscene.card.is_none());
    assert!(!w.cutscene.entering_town01_opening);
    assert!(!w.abandon_opening_chain(), "nothing live the second time");
}

/// A start that came to nothing gives the scene its cutscene and its door
/// back; one that did not leaves the world as an abandoned chain does.
#[test]
fn an_interrupted_scene_gets_its_script_and_its_door_back() {
    let mut w = World::default();
    w.cutscene.timeline =
        Some(legaia_engine_field::cutscene_timeline::CutsceneTimeline::new(vec![0], 0));
    w.pending_named_scene_transition = Some(("map01".into(), 1, 2, 3));
    let script = w.take_running_script();
    assert!(!w.cutscene_timeline_active());
    assert!(w.pending_named_scene_transition.is_none());
    assert!(!w.abandon_opening_chain(), "nothing is left to drop");
    w.put_back_running_script(script);
    assert!(w.cutscene_timeline_active());
    assert_eq!(
        w.pending_named_scene_transition,
        Some(("map01".into(), 1, 2, 3))
    );
}

/// A card whose `0x24` byte keeps its rows up hands them to the next line
/// whatever opens it: an ordinary text segment takes them too, so nothing is
/// left to draw again once that line's box has closed.
#[test]
fn an_ordinary_line_takes_the_rows_a_card_left_up() {
    let script = [
        &[0xCC, 0xF8, 0x89, 0x01, 0x00, 0x1F, b'a', 0x00, 0x24][..],
        &[0x4A, 0x03, 0x00, 0x1F, b'b', 0x00, 0x00],
        &[0x4A, 0xFF, 0x7F],
    ]
    .concat();
    let (mf, man) = man_with_p2_records(&[p2_record(&[], &script)], 0, 0);
    let mut w = World::new();
    assert!(w.install_helper_record(&mf, &man, 0));
    let (mut held, mut boxed) = (false, false);
    for t in 0..600u32 {
        w.input.set_pad(if t % 8 == 0 {
            legaia_engine_system::input::PadButton::Cross.mask()
        } else {
            0
        });
        w.step_helper_contexts();
        let tl = &w.field_vm.helper_contexts[0];
        held |= tl.card_held_box.is_some();
        boxed |= tl.dialog.is_some();
        if boxed {
            assert!(w.card_held_panel().is_none(), "tick {t}: the card's rows");
        }
        if boxed && w.field_vm.helper_contexts[0].dialog.is_none() {
            return assert!(held, "the card left its rows up first");
        }
    }
    panic!("the line never opened and closed (held {held}, boxed {boxed})");
}

/// A record that reaches its own end leaves the player where it put him, off
/// the walkable floor or not: `town0e`'s epilogue parks the party there for
/// the last shot. Only a record the frame cap cuts short re-seats him.
#[test]
fn a_finished_record_leaves_the_player_inside_a_wall() {
    use crate::world::{FIELD_GRID_LEN, FIELD_GRID_STRIDE};
    let (mf, man) = man_with_p2_records(&[p2_record(&[], &[0x2E, 0x1A])], 0, 0);
    let mut w = World::new();
    w.mode = legaia_engine_mode::mode::SceneMode::Field;
    let mut grid = vec![0u8; FIELD_GRID_LEN];
    for row in 60..70 {
        for col in 60..70 {
            grid[row * FIELD_GRID_STRIDE + col] = 0xF0;
        }
    }
    w.load_field_collision_grid(&grid);
    w.load_field_object_cells(&[0x00u8, 0x10].repeat(FIELD_GRID_LEN));
    w.player_actor_slot = Some(0);
    w.actors[0].active = true;
    let parked = (65 * 128 + 64, 65 * 128 - 64);
    (
        w.actors[0].move_state.world_x,
        w.actors[0].move_state.world_z,
    ) = parked;
    let spawn = (0xA40, 0xA40);
    w.props.resolved_cold_spawn = Some(spawn);
    assert_eq!(w.field_walk_component_size(parked.0, parked.1), 0);
    assert!(w.field_collision_boxed_in(parked.0, parked.1, 64));
    assert!(w.field_walk_component_size(spawn.0, spawn.1) > 0);

    assert!(w.install_helper_record(&mf, &man, 0));
    w.step_helper_contexts();
    assert!(w.field_vm.helper_contexts.is_empty(), "the record ended");
    let ms = &w.actors[0].move_state;
    assert_eq!((ms.world_x, ms.world_z), parked);
}
