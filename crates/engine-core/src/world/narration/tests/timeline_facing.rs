//! Cutscene-timeline facing ops: NPC and player facing ramps and snaps, halt-
//! acquire turns, the position copy and the spawn-prologue face-at.

use crate::world::World;

/// Build a timeline whose record turns NPC channel 5 with a cross-context
/// op-0x38 facing op (`B8 05 <op0> <op1>`), then WAIT_FRAMES so the
/// timeline stays installed. The NPC starts posed at engine heading
/// `start` (slot 5 in the render-heading map).
fn timeline_with_npc_facing_op(op0: u8, op1: u8, start: i16) -> World {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;

    let mut w = World::new();
    let bc = vec![0xB8, 0x05, op0, op1, 0x4A, 0xFF, 0x7F];
    w.cutscene.timeline = Some(CutsceneTimeline::new(bc, 0));
    w.field_vm.channels = vec![FieldChannel {
        placement_index: 5,
        ctx: FieldCtx {
            script_id: 5,
            ..FieldCtx::default()
        },
        record_offset: 0,
        pc: 0,
        done: false,
        object_bind: false,
    }];
    w.npcs.positions.insert(5, (1000, 1000));
    w.npcs.headings.insert(5, start);
    w
}

/// A budgeted cross-context `0x38` against an NPC channel plays out as
/// the retail rotate leg: a **linear ramp at the op's own `arc / budget`
/// rate**, holding raw pre-unwrap headings across the `0x1000` wrap, and
/// snapping exactly onto the compass entry on the terminal frame - one
/// tick per budget frame (the Mei dinner beat's `B8 46 <dir> <budget>`
/// turns, runtime-pinned frame-exact off the static recomp).
///
/// The record does **not** wait for it: the arm advances by 3 for every
/// target (`li s7,3` in the delay slot at `0x801DEEFC`), so the record is
/// already on its next op while the NPC turns.
#[test]
fn cutscene_timeline_npc_facing_ramp_plays_out_linearly() {
    // LUT index 6 (engine 0x400) over budget 0x12 = 18 frames, from
    // engine 0xE00: arc = 0x600, increasing, crossing the wrap.
    let mut w = timeline_with_npc_facing_op(0x06, 0x12, 0xE00);
    w.step_cutscene_timeline(); // reaches the op, arms the rotate leg
    {
        let tl = w.cutscene.timeline.as_ref().expect("timeline installed");
        assert_eq!(tl.npc_facings.len(), 1, "the turn runs as an NPC leg");
        assert_eq!(tl.pc, 4, "the record ran on to the op after the turn");
    }
    let mut headings = Vec::new();
    for _ in 0..18 {
        assert!(
            w.cutscene
                .timeline
                .as_ref()
                .is_some_and(|tl| !tl.npc_facings.is_empty()),
            "the leg runs for the op's whole frame budget"
        );
        w.step_cutscene_timeline();
        headings.push(*w.npcs.headings.get(&5).expect("heading written"));
    }
    // Linear at arc/budget = 0x600/18 = 85 units/frame (floor-divide
    // pattern 85 85 85 86 ... as the live arc feeds back), raw values
    // held past 0xFFF mid-ramp, exact compass snap on the last frame.
    assert_eq!(headings.first(), Some(&0x0E55), "first tick steps +85");
    assert!(
        headings.iter().any(|&h| !(0..=0xFFF).contains(&(h as i32))),
        "mid-ramp headings hold the raw pre-unwrap value across the wrap"
    );
    assert_eq!(
        headings.last(),
        Some(&0x0400),
        "terminal frame snaps exactly onto the compass entry"
    );
    let tl = w.cutscene.timeline.as_ref().expect("timeline installed");
    assert!(tl.npc_facings.is_empty(), "ramp done: leg released");
}

/// The simple path (`op1 & 0x7F == 0`) is retail's instant compass write
/// into the target's `+0x26` - no park, no ramp.
#[test]
fn cutscene_timeline_npc_facing_simple_path_snaps_instantly() {
    let mut w = timeline_with_npc_facing_op(0x02, 0x00, 0x000);
    w.step_cutscene_timeline();
    assert_eq!(
        w.npcs.headings.get(&5),
        Some(&0x0C00),
        "LUT index 2 (-X) written outright"
    );
    let tl = w.cutscene.timeline.as_ref().expect("timeline installed");
    assert!(tl.npc_facings.is_empty(), "no leg on the simple path");
}

/// A timeline whose record turns the **player** (`B8 F8 <op0> <op1>`,
/// `0xF8` resolving to the player object), then waits so it stays
/// installed. The player starts at engine heading `start`.
fn timeline_with_player_facing_op(op0: u8, op1: u8, start: i16) -> World {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    let mut w = World {
        mode: legaia_engine_mode::mode::SceneMode::Field,
        ..World::default()
    };
    w.spawn_actor(0);
    w.player_actor_slot = Some(0);
    w.actors[0].move_state.render_26 = start;
    let bc = vec![0xB8, 0xF8, op0, op1, 0x4A, 0xFF, 0x7F];
    w.cutscene.timeline = Some(CutsceneTimeline::new(bc, 0));
    w
}

/// `B8 F8 <dir> 00` snaps the player to the compass entry - the story
/// beats' "Vahn turns to face ..." - rather than writing the timeline's
/// own context, where no renderer reads it.
#[test]
fn cutscene_timeline_player_facing_simple_path_snaps_the_player() {
    let mut w = timeline_with_player_facing_op(0x02, 0x00, 0x000);
    w.step_cutscene_timeline();
    assert_eq!(w.actors[0].move_state.render_26, 0x0C00, "LUT index 2 (-X)");
    let tl = w.cutscene.timeline.as_ref().expect("timeline installed");
    assert!(tl.npc_facings.is_empty(), "no leg on the simple path");
}

/// The budgeted player turn ramps on the same rotate leg an NPC's does,
/// one parked tick per budget frame, ending exactly on the compass entry.
#[test]
fn cutscene_timeline_player_facing_ramp_turns_the_player() {
    let mut w = timeline_with_player_facing_op(0x06, 0x12, 0xE00);
    w.step_cutscene_timeline();
    let parked = |w: &World| {
        w.cutscene
            .timeline
            .as_ref()
            .and_then(|tl| tl.npc_facings.iter().find(|f| f.slot.is_none()))
            .map(|f| f.slot)
    };
    assert_eq!(parked(&w), Some(None), "parked on the player's rotate leg");
    for _ in 0..18 {
        w.step_cutscene_timeline();
    }
    assert_eq!(w.actors[0].move_state.render_26, 0x0400);
    let tl = w.cutscene.timeline.as_ref().expect("timeline installed");
    assert!(tl.npc_facings.is_empty(), "ramp done: the leg is gone");
    assert_eq!(tl.pc, 4, "record resumed past the 4-byte yield op");
}

/// A halt-acquire of the player (`CC F8 85 <lo> <hi> <id>`) turns the
/// player toward the actor the bind names - the walk kernel's FaceTarget
/// leg - and parks the record until the turn's terminal frame. `jouine`
/// `P2[5]` turns Vahn toward Cort this way (`CC F8 85 0A 00 17`); the
/// retail capture holds the player's `+0x26` on `atan2` of the offset
/// plus the half-turn, engine `0x23B` for this geometry.
#[test]
fn cutscene_timeline_player_halt_acquire_turns_the_player_to_its_bind() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;
    let mut w = World {
        mode: legaia_engine_mode::mode::SceneMode::Field,
        ..World::default()
    };
    w.spawn_actor(0);
    w.player_actor_slot = Some(0);
    w.actors[0].move_state.world_x = 2368;
    w.actors[0].move_state.world_z = 2496;
    w.actors[0].move_state.render_26 = 0x800;
    w.field_vm.channels = vec![FieldChannel {
        placement_index: 4,
        ctx: FieldCtx {
            script_id: 0x17,
            ..FieldCtx::default()
        },
        record_offset: 0,
        pc: 0,
        done: false,
        object_bind: false,
    }];
    w.npcs.positions.insert(4, (3136, 3136));
    let bc = vec![0xCC, 0xF8, 0x85, 0x0A, 0x00, 0x17, 0x4A, 0xFF, 0x7F];
    w.cutscene.timeline = Some(CutsceneTimeline::new(bc, 0));
    w.step_cutscene_timeline();
    let parked = |w: &World| {
        w.cutscene
            .timeline
            .as_ref()
            .is_some_and(|tl| tl.player_face.is_some())
    };
    assert!(parked(&w), "the record waits on the turn");
    for _ in 0..12 {
        w.step_cutscene_timeline();
    }
    assert!(!parked(&w), "the turn's terminal frame released the park");
    // `FUN_80019B28` over `(768, 640)`: `0x400 - atan_lut[(640 << 11) / 768]`
    // = `0x400 - 452`, the table truncating where a float `atan2` rounds to
    // `0x23B`.
    assert_eq!(w.actors[0].move_state.render_26, 0x23C);
    let tl = w.cutscene.timeline.as_ref().expect("timeline installed");
    assert_eq!(tl.pc, 6, "record resumed past the 6-byte acquire");
}

/// The record runs on under the player's turn: a plain `4A` counts while the
/// leg plays, as in `town01`'s Tetsu record (`CC F8 85 0C 00 <id>`, `4A 0C 00`
/// on one frame; retail leaves the wait as the 12-vsync turn lands), and an op
/// aimed at the player waits for the turn's terminal frame.
#[test]
fn a_record_runs_on_under_the_players_turn() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;
    let mut w = World {
        mode: legaia_engine_mode::mode::SceneMode::Field,
        ..World::default()
    };
    w.spawn_actor(0);
    w.player_actor_slot = Some(0);
    w.field_vm.channels = vec![FieldChannel {
        placement_index: 4,
        ctx: FieldCtx {
            script_id: 0x17,
            ..FieldCtx::default()
        },
        record_offset: 0,
        pc: 0,
        done: false,
        object_bind: false,
    }];
    w.npcs.positions.insert(4, (3136, 3136));
    let bc = vec![
        0xCC, 0xF8, 0x85, 0x0A, 0x00, 0x17, 0x4A, 0x03, 0x00, 0xB1, 0xF8, 0x18,
    ];
    w.cutscene.timeline = Some(CutsceneTimeline::new(bc, 0));
    w.step_cutscene_timeline();
    let pc = |w: &World| w.cutscene.timeline.as_ref().map_or(usize::MAX, |t| t.pc);
    assert_eq!(pc(&w), 6, "the record ran on past the acquire");
    for _ in 0..3 {
        w.step_cutscene_timeline();
    }
    assert_eq!(pc(&w), 9, "the plain wait ran under the turn");
    w.step_cutscene_timeline();
    assert_eq!(pc(&w), 9, "the op on the player waits for the turn");
    for _ in 0..8 {
        w.step_cutscene_timeline();
    }
    assert!(pc(&w) > 9, "the landed turn released the op on the player");
}

/// A turn armed just before a text lead goes on under the box: retail's
/// Tetsu record has the box up one frame after its `CC F8 85` and the bit
/// clears at the budget with the page still typing.
#[test]
fn a_players_turn_lands_under_the_box_that_follows_it() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    let mut w = World {
        mode: legaia_engine_mode::mode::SceneMode::Field,
        ..World::default()
    };
    w.spawn_actor(0);
    w.player_actor_slot = Some(0);
    w.field_vm.channels = vec![legaia_engine_field::field_channels::FieldChannel {
        placement_index: 4,
        ctx: legaia_engine_vm::field::FieldCtx {
            script_id: 0x17,
            ..Default::default()
        },
        record_offset: 0,
        pc: 0,
        done: false,
        object_bind: false,
    }];
    w.npcs.positions.insert(4, (3136, 3136));
    let bc = vec![
        0xCC, 0xF8, 0x85, 0x06, 0x00, 0x17, 0x1F, b'A', b'B', 0x00, 0x21,
    ];
    w.cutscene.timeline = Some(CutsceneTimeline::new(bc, 0));
    w.step_cutscene_timeline();
    let tl = w.cutscene.timeline.as_ref().unwrap();
    assert!(tl.dialog.is_some(), "the text lead is not held by the turn");
    assert!(tl.player_face.is_some(), "the leg is still in flight");
    for _ in 0..8 {
        w.step_cutscene_timeline();
    }
    let tl = w.cutscene.timeline.as_ref().unwrap();
    assert!(tl.dialog.is_some(), "the box waits on the player");
    assert!(tl.player_face.is_none(), "the turn landed under the box");
}

/// A halt-acquire of an **NPC** (`CC <id> 85 <lo> <hi> F8`) turns that
/// placement toward the bind - here the player, the cutscenes'
/// "Noa turns to Vahn" - over the op's budget, while the record runs on
/// past the op (only a player target halts the caller); the record's
/// next op on the NPC waits for the turn. The geometry is the jouine
/// capture's mirrored, so the NPC lands a half-turn from the player's
/// `0x23B`.
#[test]
fn cutscene_timeline_npc_halt_acquire_turns_the_npc_to_its_bind() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;
    let mut w = World {
        mode: legaia_engine_mode::mode::SceneMode::Field,
        ..World::default()
    };
    w.spawn_actor(0);
    w.player_actor_slot = Some(0);
    w.actors[0].move_state.world_x = 2368;
    w.actors[0].move_state.world_z = 2496;
    w.actors[0].move_state.render_26 = 0x800;
    w.field_vm.channels = vec![FieldChannel {
        placement_index: 4,
        ctx: FieldCtx {
            script_id: 0x26,
            ..FieldCtx::default()
        },
        record_offset: 0,
        pc: 0,
        done: false,
        object_bind: false,
    }];
    w.npcs.positions.insert(4, (3136, 3136));
    // Turn, then a second op on the same NPC (a `B1 26 18` bit clear),
    // then a long wait.
    let bc = vec![
        0xCC, 0x26, 0x85, 0x0A, 0x00, 0xF8, 0xB1, 0x26, 0x18, 0x4A, 0xFF, 0x7F,
    ];
    w.cutscene.timeline = Some(CutsceneTimeline::new(bc, 0));
    w.step_cutscene_timeline();
    {
        let tl = w.cutscene.timeline.as_ref().expect("timeline installed");
        assert_eq!(tl.npc_faces.len(), 1, "the turn runs as an NPC leg");
        assert_eq!(tl.pc, 6, "the record ran on to the next op, held on it");
        assert!(tl.player_face.is_none(), "the player is not turned");
    }
    assert_eq!(w.actors[0].move_state.render_26, 0x800, "player untouched");
    for _ in 0..12 {
        w.step_cutscene_timeline();
    }
    let tl = w.cutscene.timeline.as_ref().expect("timeline installed");
    assert!(
        tl.npc_faces.is_empty(),
        "the leg's terminal frame released it"
    );
    assert!(tl.pc > 6, "the held op ran once the turn landed");
    let h = i32::from(*w.npcs.headings.get(&4).expect("heading written"));
    let d = (h - (0x23B + 0x800)).rem_euclid(0x1000);
    assert!(d.min(0x1000 - d) <= 1, "NPC faces the player: {h:#x}");
}

/// `CC <dst> E3 F8` seats placement `<dst>` on the player's spot with
/// the player's heading (`stone` `P2[6]`'s `CC 09 E3 F8` / `CC 0A E3 F8`
/// bring Noa and Gala in on Vahn), and `CC F8 E3 <src>` the player on
/// another actor's.
#[test]
fn cutscene_timeline_position_copy_carries_the_heading() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;
    let mut w = World {
        mode: legaia_engine_mode::mode::SceneMode::Field,
        ..World::default()
    };
    w.spawn_actor(0);
    w.player_actor_slot = Some(0);
    w.actors[0].move_state.world_x = 2368;
    w.actors[0].move_state.world_z = 2496;
    w.actors[0].move_state.render_26 = 0x123;
    w.field_vm.channels = vec![
        FieldChannel {
            placement_index: 4,
            ctx: FieldCtx {
                script_id: 0x09,
                ..FieldCtx::default()
            },
            record_offset: 0,
            pc: 0,
            done: false,
            object_bind: false,
        },
        FieldChannel {
            placement_index: 5,
            ctx: FieldCtx {
                script_id: 0x0A,
                ..FieldCtx::default()
            },
            record_offset: 0,
            pc: 0,
            done: false,
            object_bind: false,
        },
    ];
    w.npcs.positions.insert(4, (100, 100));
    w.npcs.positions.insert(5, (3000, 3100));
    w.npcs.headings.insert(5, 0x456);
    let bc = vec![
        0xCC, 0x09, 0xE3, 0xF8, 0xCC, 0xF8, 0xE3, 0x0A, 0x4A, 0xFF, 0x7F,
    ];
    w.cutscene.timeline = Some(CutsceneTimeline::new(bc, 0));
    w.step_cutscene_timeline();
    assert_eq!(w.npcs.positions.get(&4), Some(&(2368, 2496)));
    assert_eq!(w.npcs.headings.get(&4), Some(&0x123));
    let p = &w.actors[0].move_state;
    assert_eq!((p.world_x, p.world_z, p.render_26), (3000, 3100, 0x456));
}

/// `CC <dst> E3 <src>` onto a destination on the held-height arm
/// (`+0x10 & 0x20000000`) also writes `+0x8E = -src+0x16`
/// (`0x801E3150..0x801E3170`): `juui1` `P2[0]` seats Noa at `+0x8E = -32`,
/// then `CC 0A E3 09` stacks her on Vahn's flying height (`+0x8E = 64`,
/// `Y = -64`), where retail's RAM holds all three. Without the write she
/// drew 96 units low, out of the bottom of the shot.
#[test]
fn position_copy_onto_a_held_height_actor_takes_the_source_height() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;
    let mut w = World {
        mode: legaia_engine_mode::mode::SceneMode::Field,
        ..World::default()
    };
    let held = |id: u16, h: i16| FieldCtx {
        script_id: id,
        flags: 0x2000_0000,
        field_8e: h,
        ..FieldCtx::default()
    };
    let ch = |slot: usize, ctx: FieldCtx| FieldChannel {
        placement_index: slot,
        ctx,
        record_offset: 0,
        pc: 0,
        done: false,
        object_bind: false,
    };
    w.field_vm.channels = vec![ch(2, held(0x09, 64)), ch(3, held(0x0A, -32))];
    w.npcs.positions.insert(2, (13376, 7510));
    w.npcs.positions.insert(3, (13248, 7508));
    w.tick_field_npc_heights();
    assert_eq!(w.field_npc_render_y(2, 13376, 7510), -64);
    assert_eq!(w.field_npc_render_y(3, 13248, 7508), 32);
    let bc = vec![0xCC, 0x0A, 0xE3, 0x09, 0x4A, 0xFF, 0x7F];
    w.cutscene.timeline = Some(CutsceneTimeline::new(bc, 0));
    w.step_cutscene_timeline();
    let noa = &w.field_vm.channels[1].ctx;
    assert_eq!(noa.field_8e, 64, "+0x8E = -src Y");
    w.tick_field_npc_heights();
    assert_eq!(w.field_npc_render_y(3, 13376, 7510), -64);
}

/// The player arm of the copy (`CC F8 E3 <src>`) takes the source's height
/// `+0x16` as it is, not a floor sample under the landing, and a player on
/// the held-height arm also takes `+0x8E = -src+0x16`
/// (`0x801E3108..0x801E3170`, one arm for every destination).
#[test]
fn position_copy_onto_the_player_takes_the_source_height() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;
    let mut w = World {
        mode: legaia_engine_mode::mode::SceneMode::Field,
        ..World::default()
    };
    w.spawn_actor(0);
    w.player_actor_slot = Some(0);
    w.actors[0].move_state.flags |= crate::world::field_loop::PLAYER_Y_FROM_8E;
    w.field_vm.channels = vec![FieldChannel {
        placement_index: 2,
        ctx: FieldCtx {
            script_id: 0x3E,
            flags: 0x2000_0000,
            field_8e: 64,
            ..FieldCtx::default()
        },
        record_offset: 0,
        pc: 0,
        done: false,
        object_bind: false,
    }];
    w.npcs.positions.insert(2, (2112, 2752));
    w.tick_field_npc_heights();
    assert_eq!(w.field_npc_render_y(2, 2112, 2752), -64);
    let bc = vec![0xCC, 0xF8, 0xE3, 0x3E, 0x4A, 0xFF, 0x7F];
    w.cutscene.timeline = Some(CutsceneTimeline::new(bc, 0));
    w.step_cutscene_timeline();
    let p = &w.actors[0].move_state;
    assert_eq!((p.world_x, p.world_y, p.world_z), (2112, -64, 2752));
    assert_eq!(w.locomotion.player_8e, 64, "+0x8E = -src Y");
}

/// The copy takes the source's `+0x26` for every destination
/// (`0x801E3144..0x801E314C`): `conc3` `P2[10]` stands prop `0x47` on an
/// actor with `CC 47 E3 0C`, and the prop draws at the heading in its own
/// context.
#[test]
fn position_copy_onto_an_object_takes_the_source_heading() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;
    let mut w = World {
        mode: legaia_engine_mode::mode::SceneMode::Field,
        ..World::default()
    };
    let ch = |slot: usize, id: u16, object_bind: bool| FieldChannel {
        placement_index: slot,
        ctx: FieldCtx {
            script_id: id,
            ..FieldCtx::default()
        },
        record_offset: 0,
        pc: 0,
        done: false,
        object_bind,
    };
    w.field_vm.channels = vec![ch(2, 0x0C, false), ch(0x47, 0x47, true)];
    w.npcs.positions.insert(2, (3904, 4032));
    w.npcs.headings.insert(2, 0x400 + 0x800);
    let bc = vec![0xCC, 0x47, 0xE3, 0x0C, 0x4A, 0xFF, 0x7F];
    w.cutscene.timeline = Some(CutsceneTimeline::new(bc, 0));
    w.step_cutscene_timeline();
    let prop = &w.field_vm.channels[1].ctx;
    assert_eq!((prop.world_x, prop.world_z), (3904, 4032));
    assert_eq!(prop.field_26 & 0xFFF, 0x400);
}

/// A turn onto an actor the same slice moved aims at where the move put him,
/// walking or not: `opdeene` `P2[18]` seats flat 10 mid-flight
/// (`B2 0A 0A`, `A3 0A 4F 4A`) and turns the people below up to him (`CC xx 85 00 00 0A`).
#[test]
fn a_turn_onto_a_walker_the_slice_moved_aims_at_his_new_seat() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;
    let run = |walking: bool| {
        let mut w = World {
            mode: legaia_engine_mode::mode::SceneMode::Field,
            ..World::default()
        };
        let ch = |slot: usize, id: u16| FieldChannel {
            placement_index: slot,
            ctx: FieldCtx {
                script_id: id,
                ..FieldCtx::default()
            },
            record_offset: 0,
            pc: 0,
            done: false,
            object_bind: false,
        };
        w.field_vm.channels = vec![ch(4, 0x09), ch(5, 0x0A)];
        w.npcs.positions.insert(4, (8640, 10560));
        w.npcs.positions.insert(5, (7544, 3704));
        let mut bc = Vec::new();
        if walking {
            bc.extend_from_slice(&[0xC1, 0x0A, 0x05, 0xBC]);
        }
        bc.extend_from_slice(&[
            0x4A, 0x04, 0x00, 0xB2, 0x0A, 0x0A, 0xA3, 0x0A, 0x4F, 0x4A, 0xCC, 0x09, 0x85, 0x00,
            0x00, 0x0A, 0x4A, 0xFF, 0x7F,
        ]);
        w.cutscene.timeline = Some(CutsceneTimeline::new(bc, 0));
        let mut walked = false;
        for _ in 0..12 {
            w.step_cutscene_timeline();
            walked |= !matches!(
                w.npcs.positions.get(&5),
                Some(&(7544, 3704) | &(10176, 9536))
            );
            if w.npcs.positions.get(&5) == Some(&(10176, 9536)) {
                return (walked, w.npcs.headings.get(&4).copied());
            }
        }
        panic!("the record never moved him");
    };
    let (still, moving) = (run(false), run(true));
    assert!(!still.0 && moving.0, "only the second walks him first");
    assert!(still.1.is_some());
    assert_eq!(moving.1, still.1);
}

/// A placement's spawn section that turns its own actor toward another
/// (`4C 85 00 00 16` in `rikuroa` `P1[3]`, Noa facing the placement she
/// is seated beside) arms the walk kernel's FaceTarget leg on that
/// placement, which the next field tick lands.
#[test]
fn a_spawn_prologue_own_face_at_turns_the_placement() {
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;
    let mut w = World {
        mode: legaia_engine_mode::mode::SceneMode::Field,
        ..World::default()
    };
    // Record 0 at offset 0: `25`, `4C 85 00 00 16`, `21`; record 1 at 7.
    let man = vec![0x25, 0x4C, 0x85, 0x00, 0x00, 0x16, 0x21, 0x25, 0x21];
    let ch = |slot: usize, id: u16, off: usize| FieldChannel {
        placement_index: slot,
        ctx: FieldCtx {
            script_id: id,
            ..FieldCtx::default()
        },
        record_offset: off,
        pc: 0,
        done: false,
        object_bind: false,
    };
    w.field_vm.channels = vec![ch(3, 0x10, 0), ch(9, 0x16, 7)];
    w.field_vm.channels_man = Some(std::sync::Arc::new(man));
    w.npcs.positions.insert(3, (8896, 9664));
    w.npcs.positions.insert(9, (8896, 10664));
    w.pre_run_field_channel_prologues();
    assert!(w.npcs.face_legs.contains_key(&3), "the leg is armed");
    w.tick_field_npc_motions();
    // Straight down +Z: engine heading 0.
    assert_eq!(w.npcs.headings.get(&3), Some(&0));
    assert!(w.npcs.face_legs.is_empty());
}

/// A placement with no surfaced position still turns: the leg reads the seat
/// its own context holds. `jagaroom` `P1[2..=7]`, text-free statues whose
/// prologue seat lands on their spawn tile, face the centre placement this
/// way (`CC <id> 85 00 00 26`).
#[test]
fn a_face_at_turns_a_placement_with_no_surfaced_position() {
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;
    let mut w = World {
        mode: legaia_engine_mode::mode::SceneMode::Field,
        ..World::default()
    };
    let man = vec![0x25, 0xCC, 0x10, 0x85, 0x00, 0x00, 0x16, 0x21, 0x25, 0x21];
    let ch = |slot: usize, id: u16, off: usize, x: u16, z: u16| FieldChannel {
        placement_index: slot,
        ctx: FieldCtx {
            script_id: id,
            world_x: x,
            world_z: z,
            ..FieldCtx::default()
        },
        record_offset: off,
        pc: 0,
        done: false,
        object_bind: false,
    };
    w.field_vm.channels = vec![ch(3, 0x10, 0, 6336, 5184), ch(9, 0x16, 8, 5056, 1472)];
    w.field_vm.channels_man = Some(std::sync::Arc::new(man));
    w.npcs.positions.insert(9, (5056, 1472));
    w.pre_run_field_channel_prologues();
    assert!(w.npcs.face_legs.contains_key(&3), "the leg is armed");
    assert!(!w.npcs.positions.contains_key(&3), "no surfaced position");
    w.tick_field_npc_motions();
    // Retail's `+0x26` is `0x0D8`, the engine heading `0x800` round from it.
    assert_eq!(w.npcs.headings.get(&3), Some(&0x8D8));
}

/// A turn holds its NPC for the record's next op on it: the halt-acquire arm
/// raises the target's `0x400` for the ramp, and the dispatcher prologue
/// returns any later cross-context op on that actor at its own PC until the
/// leg snaps. `edteien` P2[1] runs `B8 0A 82 0C` then `C1 0A 02 CB` in one
/// tick; a walk that started in the same slice ran twelve vsyncs ahead of
/// retail's (`ending_vignette_fullscreen`, flat 10).
#[test]
fn a_walk_on_a_turning_npc_waits_for_the_turn() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    // `B8 05 82 06` (turn over 6 frames) then `C1 05 02 C1` (walk), then
    // a long wait that keeps the timeline installed.
    let mut w = timeline_with_npc_facing_op(0x82, 0x06, 0x000);
    w.cutscene.timeline = Some(CutsceneTimeline::new(
        vec![
            0xB8, 0x05, 0x82, 0x06, 0xC1, 0x05, 0x02, 0xC1, 0x4A, 0xFF, 0x7F,
        ],
        0,
    ));
    w.step_cutscene_timeline();
    let tl = w.cutscene.timeline.as_ref().expect("timeline installed");
    assert_eq!(tl.pc, 4, "the record waits on the walk while the NPC turns");
    assert!(tl.npc_glides.is_empty(), "no walk armed during the turn");
    let mut armed_at = None;
    for t in 1..=12 {
        w.step_cutscene_timeline();
        let tl = w.cutscene.timeline.as_ref().expect("timeline installed");
        if !tl.npc_glides.is_empty() {
            armed_at = Some(t);
            break;
        }
    }
    let t = armed_at.expect("the walk starts once the turn has landed");
    assert!(
        t >= 5,
        "the walk waited out the turn's budget (armed at {t})"
    );
}

/// A walk the placement's own spawn section armed holds it the same way:
/// `geremi` `P1[15]` starts on `41 06 01` and the scene's opening beat seats
/// her with `A3 21 E1 54`, which waits for the step to land. A seat ahead of
/// it let the step carry her on, half a tile past her place.
#[test]
fn a_beats_seat_waits_for_a_walk_the_spawn_section_armed() {
    use legaia_engine_field::cutscene_timeline::{CutsceneTimeline, TimelineNpcGlide};
    let mut w = timeline_with_npc_facing_op(0x82, 0x00, 0x000);
    w.cutscene.timeline = Some(CutsceneTimeline::new(
        vec![0xA3, 0x05, 0xE1, 0x54, 0x4A, 0xFF, 0x7F],
        0,
    ));
    w.npcs.glide_legs.insert(
        5,
        TimelineNpcGlide {
            slot: 5,
            state: Default::default(),
            body0: 6,
            body1: 1,
            rate: 0x40,
            frames: 0,
        },
    );
    w.step_cutscene_timeline();
    let pc = |w: &World| w.cutscene.timeline.as_ref().expect("installed").pc;
    assert_eq!(pc(&w), 0, "the seat waits while the walk runs");
    for _ in 0..40 {
        w.tick_field_npc_face_legs();
        w.frame += 1;
        w.step_cutscene_timeline();
    }
    assert!(pc(&w) >= 4, "and lands once it is over");
    assert!(w.npcs.glide_legs.is_empty());
    assert_eq!(w.npcs.positions.get(&5), Some(&(12544, 10816)));
}

/// On the game-frame grid an NPC compass walk spends the frame step once a
/// game frame and nothing between, and the op after it on the same actor
/// waits through the rest of the frame the leg lands on. `C1 05 02 41` is
/// eight units (`div 8`, rate `0x40`: eight world units a unit) at step 2:
/// four game frames, the first being the arming one.
#[test]
fn an_npc_walk_advances_on_the_game_frame_grid() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    let mut w = timeline_with_npc_facing_op(0x82, 0x00, 0x000);
    // `C1 05 02 41` (walk -X), `B8 05 84 00` (instant turn), long wait.
    w.cutscene.timeline = Some(CutsceneTimeline::new(
        vec![
            0xC1, 0x05, 0x02, 0x41, 0xB8, 0x05, 0x84, 0x00, 0x4A, 0xFF, 0x7F,
        ],
        0,
    ));
    w.clock.game_tick_live = true;
    w.clock.frame_step = 2;
    let mut xs = Vec::new();
    let mut freed_at = None;
    for vsync in 0..12 {
        w.clock.game_tick_fired = vsync % 2 == 0;
        w.step_cutscene_timeline();
        xs.push(w.npcs.positions.get(&5).map(|p| p.0));
        let tl = w.cutscene.timeline.as_ref().expect("timeline installed");
        if freed_at.is_none() && tl.pc > 4 {
            freed_at = Some(vsync);
        }
    }
    // 16 world units a game frame, held on the vsync between.
    assert_eq!(
        &xs[..8],
        &[
            Some(984),
            Some(984),
            Some(968),
            Some(968),
            Some(952),
            Some(952),
            Some(936),
            Some(936)
        ]
    );
    // Landed on the game frame at vsync 6; the turn runs on the next one.
    assert_eq!(freed_at, Some(8));
}

/// A cross-context walk-to-tile on an NPC frees the actor for the record's
/// next op two game frames after the step that lands: the kernel's done
/// comes on the frame after that step (only an iteration that finds both
/// deltas zero ends the leg), and the record, which ticks ahead of the
/// walker, sees the halt bit clear on the frame after that. A
/// `dolk2_market_noa` capture (`autorun_field_leg_timing.lua`, placement
/// flat 31 on `C7 1F 48 54 22`) lands on vsync 1223, clears `0x400` on
/// 1225 and runs the next op on it on 1227, at frame step 2.
#[test]
fn an_npc_tile_walk_frees_its_actor_two_game_frames_after_it_lands() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    let mut w = timeline_with_npc_facing_op(0x82, 0x00, 0x000);
    // From (1152, 960) to tile (8, 7) = (1088, 960) at 16 a step, frame step
    // 2: 32 a game frame, two game frames. Then `B8 05 86 00` (an instant
    // turn to compass 6, engine heading 0x400; the walk faces 0xC00) and a
    // long wait.
    w.npcs.positions.insert(5, (1152, 960));
    w.cutscene.timeline = Some(CutsceneTimeline::new(
        vec![
            0xC7, 0x05, 0x08, 0x07, 0x01, 0xB8, 0x05, 0x86, 0x00, 0x4A, 0xFF, 0x7F,
        ],
        0,
    ));
    w.clock.game_tick_live = true;
    w.clock.frame_step = 2;
    let mut landed = None;
    let mut turned = None;
    for vsync in 0..20 {
        w.clock.game_tick_fired = vsync % 2 == 0;
        w.step_cutscene_timeline();
        w.tick_field_npc_motions();
        if landed.is_none() && w.npcs.positions.get(&5) == Some(&(1088, 960)) {
            landed = Some(vsync);
        }
        if turned.is_none() && w.npcs.headings.get(&5).copied() == Some(0x400) {
            turned = Some(vsync);
        }
    }
    let landed = landed.expect("the walk lands");
    assert_eq!(landed, 2, "two game frames of 32, the first the arming one");
    assert_eq!(
        turned,
        Some(landed + 4),
        "retail runs the next op on the walker two game frames after the landing step"
    );
}

/// Seating a capture's floor ladder keeps a player whose script holds his
/// height where the script put him, and stands any other on the new rung.
#[test]
fn a_seated_floor_ladder_leaves_a_held_player_up() {
    let mut w = World::new();
    w.spawn_actor(0);
    w.player_actor_slot = Some(0);
    w.locomotion.follow_terrain_height = true;
    w.actors[0].move_state.world_y = -605;
    w.actors[0].move_state.flags |= crate::world::field_loop::PLAYER_Y_FROM_8E;
    w.locomotion.player_8e = 605;
    w.seed_floor_rungs([-40; 16]);
    assert_eq!(w.actors[0].move_state.world_y, -605);
    w.actors[0].move_state.flags &= !crate::world::field_loop::PLAYER_Y_FROM_8E;
    w.seed_floor_rungs([-72; 16]);
    assert_ne!(w.actors[0].move_state.world_y, -605);
}
