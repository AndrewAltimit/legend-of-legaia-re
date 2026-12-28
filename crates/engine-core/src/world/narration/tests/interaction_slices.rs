//! Interaction timelines and the system script: touch resumes, player holds,
//! seats and walks within a slice, and helper contexts parked on text.

use crate::world::World;

/// A timeline that is a placement's own touch-resumed context
/// (`interaction_slot`) over `bc`, with that placement's channel sharing
/// the bytes at PC 0.
fn interaction_timeline(bc: Vec<u8>, slot: u8) -> World {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;

    let mut w = World::new();
    let mut tl = CutsceneTimeline::new(bc.clone(), 0);
    tl.interaction_slot = Some(slot);
    w.cutscene.timeline = Some(tl);
    w.field_vm.channels_man = Some(std::sync::Arc::new(bc));
    w.field_vm.channels = vec![FieldChannel {
        placement_index: usize::from(slot),
        ctx: FieldCtx {
            script_id: 0x40,
            ..FieldCtx::default()
        },
        record_offset: 0,
        pc: 0,
        done: false,
        object_bind: false,
    }];
    w
}

#[test]
fn a_touch_resumed_context_ends_at_its_nop_and_hands_the_pc_back() {
    // `SET 5`, `21`, `SET 6`, `21`: the interaction ends on the first
    // executed `0x21` (`FUN_80039B7C` `0x80039E20` / `0x80039E68`), so
    // flag 6 - the bytes the NEXT touch runs - must not execute, and the
    // placement channel resumes after the `21`.
    let mut w = interaction_timeline(vec![0x50, 0x05, 0x21, 0x50, 0x06, 0x21], 3);
    w.step_cutscene_timeline();
    assert!(w.cutscene.timeline.is_none(), "the interaction ended");
    assert!(w.system_flag_test(5));
    assert!(!w.system_flag_test(6), "nothing past the `21` ran");
    assert_eq!(
        w.field_vm.channels[0].pc, 3,
        "the channel resumes past the `21`"
    );
}

#[test]
fn the_system_script_starts_no_pass_while_another_context_holds_the_player() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    // Two passes: `SET 7`, `21`, then `SET 8`, `21`.
    let mut w = World::new();
    w.load_field_script(vec![0x50, 0x07, 0x21, 0x50, 0x08, 0x21]);
    w.step_field_frame_slice();
    assert!(w.system_flag_test(7), "the install pass runs");
    assert!(!w.field_vm.system_pass_open, "the `21` closed the pass");
    // A stepped helper context holds the player (`+0x10 & 0x80000`):
    // `FUN_801DA51C` starts no new pass (`0x801DA794..0x801DA7AC`).
    let mut helper = CutsceneTimeline::new(vec![0x4A, 0x40, 0x00], 0);
    helper.stepped = true;
    w.field_vm.helper_contexts.push(helper);
    assert!(w.step_field_frame_slice().is_none());
    assert!(!w.system_flag_test(8), "no pass while the player is held");
    // Released: the next pass runs.
    w.field_vm.helper_contexts.clear();
    w.step_field_frame_slice();
    assert!(w.system_flag_test(8));
}

#[test]
fn an_open_system_pass_continues_under_a_held_player() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    // `WaitFrames 2` inside the pass, then `SET 9`, `21`: a pass already
    // open when the player gets held runs on (`0x801DA78C`).
    let mut w = World::new();
    w.load_field_script(vec![0x4A, 0x02, 0x00, 0x50, 0x09, 0x21]);
    w.step_field_frame_slice();
    assert!(w.field_vm.system_pass_open, "parked inside the pass");
    let mut helper = CutsceneTimeline::new(vec![0x4A, 0x40, 0x00], 0);
    helper.stepped = true;
    w.field_vm.helper_contexts.push(helper);
    for _ in 0..4 {
        w.step_field_frame_slice();
    }
    assert!(w.system_flag_test(9), "the open pass ran to its `21`");
}

#[test]
fn a_committed_battle_holds_the_system_script() {
    // The entity SM runs the system script only at state 0
    // (`FUN_801DA51C` `0x801DA750`); a latched scripted fight holds it
    // even inside an open pass.
    let mut w = World::new();
    w.load_field_script(vec![0x50, 0x0A, 0x21]);
    w.carriers.pending_battle = Some(1);
    assert!(w.field_scripts_held_for_battle());
    assert!(w.step_field_frame_slice().is_none());
    assert!(!w.system_flag_test(0x0A));
}

#[test]
fn a_seat_then_walk_in_one_slice_walks_from_the_seat() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;
    // `CC 40 51 10 10 00 00` seats channel 0x40 at tile (16,16), then
    // `C7 40 12 10 33` walks it to (18,16) - the shape of every cutscene
    // that places an actor parked at the hide box and walks it in.
    let bc = vec![
        0xCC, 0x40, 0x51, 0x10, 0x10, 0x00, 0x00, 0xC7, 0x40, 0x12, 0x10, 0x33, 0x4A, 0x40, 0x00,
    ];
    let mut w = World::new();
    w.cutscene.timeline = Some(CutsceneTimeline::new(bc, 0));
    let hide = legaia_engine_field::man_field_scripts::FIELD_OFFMAP_HIDE_XZ;
    w.field_vm.channels = vec![FieldChannel {
        placement_index: 4,
        ctx: FieldCtx {
            script_id: 0x40,
            world_x: hide as u16,
            world_z: hide as u16,
            ..FieldCtx::default()
        },
        record_offset: 0,
        pc: 0,
        done: false,
        object_bind: false,
    }];
    w.npcs.positions.insert(4, (hide, hide));
    w.step_cutscene_timeline();
    let leg = w.npcs.motions.get(&4).expect("the walk leg started");
    let (x, z) = (leg.state.world_x, leg.state.world_z);
    assert_eq!(
        (x, z),
        (0x840, 0x840),
        "the walk starts at the seat, not the hide box"
    );
    assert_eq!(leg.target, (0x940, 0x840));
}

#[test]
fn a_poked_placement_does_not_run_its_talk_body() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_mode::mode::SceneMode;
    use legaia_engine_vm::field::FieldCtx;
    // A placement whose talk body is `SET 0x20`. The timeline pokes it
    // (`B1 40 01`, a cross-context CFLAG_SET), then waits. Retail runs a
    // placement context only while `+0x10 & 0x100` is up, which a poke
    // does not raise (`FUN_8003BC08` -> `FUN_80039B7C`), so the talk body
    // stays asleep however many frames pass - `dolk2`'s Noa once set
    // `0x2FE` this way.
    let man = vec![0x50, 0x20, 0x21];
    let mut w = World::new();
    w.mode = SceneMode::Cutscene;
    w.cutscene.timeline = Some(CutsceneTimeline::new(
        vec![0xB1, 0x40, 0x01, 0x4A, 0x40, 0x00],
        0,
    ));
    w.field_vm.channels_man = Some(std::sync::Arc::new(man));
    w.field_vm.channels = vec![FieldChannel {
        placement_index: 1,
        ctx: FieldCtx {
            script_id: 0x40,
            ..FieldCtx::default()
        },
        record_offset: 0,
        pc: 0,
        done: false,
        object_bind: false,
    }];
    w.step_cutscene_timeline();
    assert_eq!(w.field_vm.channels[0].ctx.flags & 2, 2, "the poke landed");
    for _ in 0..8 {
        w.tick();
    }
    assert!(!w.system_flag_test(0x20), "the talk body stays asleep");
    assert_eq!(w.field_vm.channels[0].pc, 0);
}

#[test]
fn a_player_targeted_move_to_in_a_timeline_seats_the_player() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    // `A3 F8 60 0D` (MOVE_TO against the player anchor), then a wait.
    let mut w = World::new();
    w.install_field_player(0);
    let slot = 0u8;
    w.cutscene.timeline = Some(CutsceneTimeline::new(
        vec![0xA3, 0xF8, 0x60, 0x0D, 0x4A, 0x40, 0x00],
        0,
    ));
    w.step_cutscene_timeline();
    let ms = &w.actors[slot as usize].move_state;
    assert_eq!(
        (ms.world_x, ms.world_z),
        (0x60 * 0x80 + 0x40, 0x0D * 0x80 + 0x40),
        "retail resolves 0xF8 to the player and takes the player arm"
    );
    assert_eq!(w.cutscene.timeline.as_ref().unwrap().pc, 4);
}

/// A talker whose own context carries the party-bank class bit (`31 18`)
/// seats ANOTHER actor with a cross-context MOVE_TO: the player stays where
/// it stands. Retail's player arm is an identity compare of the resolved
/// context against the player (`0x801DEC7C`), not the class bit. `vozz`
/// P1[1] parks its helper actors at the hide tile this way.
#[test]
fn a_talk_seating_another_actor_leaves_the_player_where_it_stands() {
    let mut w = World::new();
    w.install_field_player(0);
    w.actors[0].move_state.world_x = 4162;
    w.actors[0].move_state.world_z = 9284;
    // `31 18` (the class bit), `A3 06 7F 7F` (park actor 6), end.
    w.start_inline_dialogue(vec![0x31, 0x18, 0xA3, 0x06, 0x7F, 0x7F, 0x21]);
    for _ in 0..4 {
        w.step_inline_dialogue(false, false, false);
    }
    let ms = &w.actors[0].move_state;
    assert_eq!(
        (ms.world_x, ms.world_z),
        (4162, 9284),
        "the seat names actor 6, not the player"
    );
}

/// A talk whose lead plays the talker's own clip and waits on its end latch
/// (`2C 08` / `2D 08`) runs the ops behind the wait even when the port holds
/// no clip cursor for the talker: the latch is the anim tick's
/// (`FUN_800204F8`), it always lands, and the record goes on from the op
/// after it. Falling back to the first text segment instead skipped the
/// grant and the flag between them - `vozz` P1[1] gives item `0xAA` and
/// raises `0x079` there.
#[test]
fn an_own_clip_wait_with_no_cursor_runs_the_ops_behind_it() {
    let mut w = World::new();
    w.install_field_player(0);
    // Clear the latch, wait on it, raise `0x079`, one text segment, end.
    w.start_inline_dialogue_with_prologue(
        vec![0x2C, 0x08, 0x2D, 0x08, 0x50, 0x79, 0x1F, b'A', 0x00, 0x21],
        0,
        6,
    );
    for _ in 0..4 {
        w.step_inline_dialogue(false, false, false);
    }
    assert!(
        w.system_flag_test(0x079),
        "the flag behind the wait is raised before the box opens"
    );
}

#[test]
fn a_copy_from_player_then_walk_starts_at_the_player() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;
    // `CC 40 37` (4C nibble-3 sub-7: copy the player's position onto
    // channel 0x40), then `C7 40 12 10 33` walks it off. The channel
    // carries the party-bank bit a `4C 50 F1` model select raises, which
    // must not read as "this is the player".
    let bc = vec![
        0xCC, 0x40, 0x37, 0xC7, 0x40, 0x12, 0x10, 0x33, 0x4A, 0x40, 0x00,
    ];
    let mut w = World::new();
    w.install_field_player(0);
    w.actors[0].move_state.world_x = 0x900;
    w.actors[0].move_state.world_z = 0x700;
    w.cutscene.timeline = Some(CutsceneTimeline::new(bc, 0));
    let hide = legaia_engine_field::man_field_scripts::FIELD_OFFMAP_HIDE_XZ;
    w.field_vm.channels = vec![FieldChannel {
        placement_index: 4,
        ctx: FieldCtx {
            script_id: 0x40,
            world_x: hide as u16,
            world_z: hide as u16,
            flags: 0x0100_0000,
            ..FieldCtx::default()
        },
        record_offset: 0,
        pc: 0,
        done: false,
        object_bind: false,
    }];
    w.npcs.positions.insert(4, (hide, hide));
    w.step_cutscene_timeline();
    let leg = w.npcs.motions.get(&4).expect("the walk leg started");
    assert_eq!(
        (leg.state.world_x, leg.state.world_z),
        (0x900, 0x700),
        "the walk starts at the player the actor was copied onto"
    );
}

#[test]
fn a_helper_context_parks_on_its_text_and_runs_on_after_the_box() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    // `1F 'H' 'i' 00` (one text segment), `SET 0x0C`, then a long wait.
    // Retail's runner parks any engaged context on its text segment and
    // hands it to the shared box; a helper used to complete there and
    // drop the rest of the record.
    let bc = vec![0x1F, b'H', b'i', 0x00, 0x50, 0x0C, 0x4A, 0x40, 0x00];
    let mut w = World::new();
    w.field_vm
        .helper_contexts
        .push(CutsceneTimeline::new(bc, 0));
    w.step_helper_contexts();
    assert_eq!(w.field_vm.helper_contexts.len(), 1, "parked, not dropped");
    assert!(
        w.script_dialog_panel().is_some(),
        "the helper shows its box"
    );
    assert!(!w.system_flag_test(0x0C));
    for i in 0..200 {
        w.set_pad(if i % 2 == 0 {
            legaia_engine_system::input::PadButton::Cross.mask()
        } else {
            0
        });
        w.step_helper_contexts();
        if w.system_flag_test(0x0C) {
            break;
        }
    }
    assert!(
        w.system_flag_test(0x0C),
        "dismissing the box resumes the helper past the segment"
    );
    // The dismissing press's own pager call still draws the box (state `9`
    // for a byte outside the dispatch table, `0x801D8FE0..0x801D8FF8`);
    // it is gone by the next.
    assert!(
        w.script_dialog_panel()
            .is_some_and(|p| !p.is_waiting_for_input())
    );
    w.set_pad(0);
    w.step_helper_contexts();
    assert!(w.script_dialog_panel().is_none());
}

#[test]
fn a_parked_box_is_not_drawn_over_a_battle() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    // The field pager lives in the field overlay, which the battle
    // overlay replaces: a context parked on its text across a forced
    // fight keeps its park, but no box is drawn until the field returns.
    let bc = vec![0x1F, b'H', b'i', 0x00, 0x4A, 0x40, 0x00];
    let mut w = World::new();
    w.field_vm
        .helper_contexts
        .push(CutsceneTimeline::new(bc, 0));
    w.step_helper_contexts();
    assert!(w.script_dialog_panel().is_some());
    w.mode = legaia_engine_mode::mode::SceneMode::Battle;
    assert!(w.script_dialog_panel().is_none(), "no box over the fight");
    w.mode = legaia_engine_mode::mode::SceneMode::Field;
    assert!(
        w.script_dialog_panel().is_some(),
        "the park survives the fight"
    );
}

#[test]
fn a_helper_off_text_keeps_its_slice_while_the_box_is_taken() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    // Retail's runner `FUN_80039B7C` gates a context on its own `+0x9C`,
    // never on the box: while one context's text is up, a context that is
    // not on text runs every frame, and a second context that reaches
    // text waits for the box without typing it.
    let text = vec![0x1F, b'H', b'i', 0x00, 0x50, 0x0C, 0x4A, 0x40, 0x00];
    let first = vec![0x1F, b'Y', b'o', 0x00, 0x50, 0x0D, 0x4A, 0x40, 0x00];
    // WAIT 16, SET 0x0E, then a long wait. `frames` is no witness here:
    // a `WaitFrames` park is kept off the anti-hang cap, so a context
    // that sits in a wait reads 0 frames however many slices it took.
    let off_text = vec![0x4A, 0x10, 0x00, 0x50, 0x0E, 0x4A, 0xFF, 0x7F];
    let mut w = World::new();
    w.field_vm
        .helper_contexts
        .push(CutsceneTimeline::new(first, 0));
    w.step_helper_contexts();
    assert!(
        w.script_dialog_panel().is_some(),
        "the first helper holds the box"
    );
    // Two more contexts: one that never reaches text, one that does - and
    // sits AHEAD of the owner in the table, so table order cannot pick it.
    w.field_vm
        .helper_contexts
        .insert(0, CutsceneTimeline::new(text, 0));
    w.field_vm
        .helper_contexts
        .push(CutsceneTimeline::new(off_text, 0));
    for _ in 0..120 {
        w.step_helper_contexts();
    }
    let ctxs = &w.field_vm.helper_contexts;
    assert_eq!(ctxs.len(), 3);
    assert!(
        w.system_flag_test(0x0E),
        "the off-text helper ran through its wait while the box was up"
    );
    let waiting = ctxs[0]
        .dialog
        .as_ref()
        .expect("the second texter is parked on its text");
    let owner = ctxs[1]
        .dialog
        .as_ref()
        .expect("the owner still holds the box");
    assert_eq!(owner.page_glyphs().len(), 2, "the owner's page typed out");
    assert!(
        waiting.page_glyphs().is_empty(),
        "the waiting context's box has not typed while the box is taken"
    );
    assert!(
        std::ptr::eq(w.script_dialog_panel().unwrap(), owner),
        "the box shows the first claimant, not table order"
    );
    // Dismiss the owner's box: it runs on (SET 0x0D) and the waiting
    // context gets the box.
    for i in 0..200 {
        w.set_pad(if i % 2 == 0 {
            legaia_engine_system::input::PadButton::Cross.mask()
        } else {
            0
        });
        w.step_helper_contexts();
        if w.system_flag_test(0x0D) {
            break;
        }
    }
    assert!(w.system_flag_test(0x0D), "the owner resumed past its text");
    assert!(
        !w.system_flag_test(0x0C),
        "the waiting context has not run past its text"
    );
    for i in 0..400 {
        w.set_pad(if i % 2 == 0 {
            legaia_engine_system::input::PadButton::Cross.mask()
        } else {
            0
        });
        w.step_helper_contexts();
        if w.system_flag_test(0x0C) {
            break;
        }
    }
    assert!(
        w.system_flag_test(0x0C),
        "the waiting context claims the freed box and runs on"
    );
}

#[test]
fn a_second_player_walk_waits_for_the_first_to_land() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    // Two contexts each walk the player (`C7 F8 tx tz mode`). Retail's
    // walk leaves the player's halt bit `0x400` set until the kernel lands
    // it, and the dispatcher refuses the second context's cross-context op
    // on a halted target (`0x801DE90C..0x801DE944`) - the walks run one
    // after the other, never against each other. Each record runs on past
    // its walk, so the flag behind the op proves the walk started.
    let first = vec![0xC7, 0xF8, 0x12, 0x10, 0x33, 0x50, 0x0C, 0x4A, 0xFF, 0x7F];
    let second = vec![0xC7, 0xF8, 0x10, 0x10, 0x33, 0x50, 0x0D, 0x4A, 0xFF, 0x7F];
    let mut w = World::default();
    w.actors[0].active = true;
    w.player_actor_slot = Some(0);
    w.actors[0].move_state.world_x = 0x10 * 0x80 + 0x40;
    w.actors[0].move_state.world_z = 0x10 * 0x80 + 0x40;
    w.field_vm
        .helper_contexts
        .push(CutsceneTimeline::new(first, 0));
    w.field_vm
        .helper_contexts
        .push(CutsceneTimeline::new(second, 0));
    let target_first = (0x12 * 0x80 + 0x40, 0x10 * 0x80 + 0x40);
    let mut first_x = Vec::new();
    let second_start = 0x10 * 0x80 + 0x40;
    for _ in 0..400 {
        w.step_helper_contexts();
        first_x.push(w.actors[0].move_state.world_x);
        if w.system_flag_test(0x0D) && w.actors[0].move_state.world_x == second_start {
            break;
        }
    }
    assert!(w.system_flag_test(0x0C), "the first walk started");
    assert!(w.system_flag_test(0x0D), "the second walk ran after it");
    assert!(
        first_x.contains(&target_first.0),
        "the player reached the first walk's tile before turning back"
    );
    // Monotone out, then monotone back: no frame-by-frame tug-of-war.
    let peak = first_x.iter().position(|&x| x == target_first.0).unwrap();
    assert!(first_x[..=peak].windows(2).all(|p| p[1] >= p[0]));
    assert!(first_x[peak..].windows(2).all(|p| p[1] <= p[0]));
    assert_eq!(
        w.actors[0].move_state.world_x,
        0x10 * 0x80 + 0x40,
        "the player ends on the second walk's tile"
    );
}

/// A talk's `CC <id> ..` sub-ops on another placement's actor land on that
/// placement, not on the talker: the dispatcher prologue swaps the resolved
/// actor into `s5` before the `4C` arm runs. `town0b` `P1[55]`'s first talk
/// turns and raises placement `0x26` this way.
#[test]
fn a_talks_actor_sub_ops_on_another_placement_land_on_it() {
    use legaia_engine_field::actor_look::LookKey;
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;
    let mut w = World::new();
    w.install_field_player(0);
    let channel = |slot: usize, id: u16| FieldChannel {
        placement_index: slot,
        ctx: FieldCtx {
            script_id: id,
            ..FieldCtx::default()
        },
        record_offset: 0,
        pc: 0,
        done: true,
        object_bind: false,
    };
    w.field_vm.channels = vec![channel(1, 0x20), channel(2, 0x26)];
    // Height `+0x8E = 300`, then a look turn `Y = 500`, then one box.
    w.start_inline_dialogue_with_prologue(
        vec![
            0xCC, 0x26, 0x42, 0x2C, 0x01, 0x00, 0x00, // CC 26 42 300 0
            0xCC, 0x26, 0x45, 0x00, 0x00, 0x00, 0xF4, 0x01, 0x00, 0x00, 0x00, 0x00, 0x1F, b'A',
            0x00, 0x21,
        ],
        0,
        19,
    );
    if let Some(id) = w.dialog.inline.as_mut() {
        id.npc_slot = Some(1);
    }
    for _ in 0..4 {
        w.step_inline_dialogue(false, false, false);
    }
    assert_eq!(
        w.field_vm.channels[1].ctx.field_8e, 300,
        "placement 0x26 is raised"
    );
    assert_eq!(w.field_vm.channels[0].ctx.field_8e, 0, "the talker is not");
    assert_eq!(w.npcs.looks.get(LookKey::Npc(2)).angles, [0, 500, 0]);
    assert_eq!(w.npcs.looks.get(LookKey::Npc(1)).angles, [0, 0, 0]);
}

/// Two placement channels for a talk's cross-context ops: `0x20` on slot 1
/// (the talker) and `0x26` on slot 2 (the target), both surfaced.
fn talk_world_with_target() -> World {
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;
    let mut w = World::new();
    w.install_field_player(0);
    let channel = |slot: usize, id: u16| FieldChannel {
        placement_index: slot,
        ctx: FieldCtx {
            script_id: id,
            ..FieldCtx::default()
        },
        record_offset: 0,
        pc: 0,
        done: true,
        object_bind: false,
    };
    w.field_vm.channels = vec![channel(1, 0x20), channel(2, 0x26)];
    w.npcs.positions.insert(1, (500, 500));
    w.npcs.positions.insert(2, (900, 900));
    w
}

fn run_talk(w: &mut World, bytecode: Vec<u8>) {
    w.start_inline_dialogue(bytecode);
    if let Some(id) = w.dialog.inline.as_mut() {
        id.npc_slot = Some(1);
    }
    for _ in 0..4 {
        w.step_inline_dialogue(false, false, false);
    }
}

/// A talk's `A3 <id> x z` seats the named placement. `town01` P1[32] and
/// `tunnelc`'s stage talks place their helpers this way; on the talk's
/// stand-in context the actor stayed where it stood.
#[test]
fn a_talks_seat_lands_on_the_named_placement() {
    let mut w = talk_world_with_target();
    run_talk(&mut w, vec![0xA3, 0x26, 0x10, 0x11, 0x21]);
    assert_eq!(
        w.npcs.positions.get(&2),
        Some(&(0x10 * 128 + 64, 0x11 * 128 + 64))
    );
    assert_eq!(w.field_vm.channels[1].ctx.world_x, 0x10 * 128 + 64);
    assert_eq!(
        w.npcs.positions.get(&1),
        Some(&(500, 500)),
        "the talker stays"
    );
}

/// `C7 <id> tx tz mode` from a talk starts the walk kernel on the target and
/// the record runs on past the op (`0x801DF030`): `rayman`'s and `doman`'s
/// talks stage helpers this way.
#[test]
fn a_talks_walk_to_tile_walks_the_named_placement() {
    let mut w = talk_world_with_target();
    run_talk(&mut w, vec![0xC7, 0x26, 0x10, 0x11, 0x33, 0x21]);
    let m = w
        .npcs
        .motions
        .get(&2)
        .expect("the target carries a walk leg");
    assert_eq!(m.target, (0x10 * 128 + 64, 0x11 * 128 + 64));
    assert_eq!(m.state.approach, 3);
    assert!(!w.npcs.motions.contains_key(&1), "the talker does not walk");
    assert!(
        w.dialog.inline.as_ref().is_none_or(|d| d.pc > 0),
        "the record ran on"
    );
}

/// `B1 <id> <bit>` / `B2 <id> <bit>` from a talk write the target's `+0x10`
/// (`bubu1` / `balden`'s talks raise the shadow-drop bit on their helpers),
/// not the talk's stand-in context, and a bit-8 write engages the target as
/// the system script's does.
#[test]
fn a_talks_flag_pokes_land_on_the_named_placement() {
    let mut w = talk_world_with_target();
    w.field_vm.channels[1].ctx.flags = 0x0100_0000;
    run_talk(
        &mut w,
        vec![
            0xB1, 0x26, 0x15, // raise 0x200000
            0xB2, 0x26, 0x18, // clear the party-bank bit
            0xB1, 0x26, 0x08, // engage
            0x21,
        ],
    );
    let flags = w.field_vm.channels[1].ctx.flags;
    assert_ne!(flags & 0x0020_0000, 0, "the raise landed on the target");
    assert_eq!(flags & 0x0100_0000, 0, "the clear landed on the target");
    assert_eq!(w.field_vm.pending_engagements, vec![2]);
    assert_eq!(
        w.field_vm.channels[0].ctx.flags, 0,
        "the talker's own context is untouched"
    );
}

/// The walk the talk started holds later cross-context ops on the walker:
/// the dispatcher's halted-target early-out returns them at their own PC
/// until the kernel lands it. `B2 <id> 0A` is the one op exempt.
#[test]
fn an_op_on_a_walking_target_waits_for_the_walk() {
    let mut w = talk_world_with_target();
    w.start_inline_dialogue(vec![
        0xC7, 0x26, 0x10, 0x11, 0x33, // walk
        0xB1, 0x26, 0x15, // waits for the landing
        0x21,
    ]);
    if let Some(id) = w.dialog.inline.as_mut() {
        id.npc_slot = Some(1);
    }
    w.step_inline_dialogue(false, false, false);
    assert!(w.npcs.motions.contains_key(&2));
    assert_eq!(
        w.field_vm.channels[1].ctx.flags & 0x0020_0000,
        0,
        "the poke waits while the target walks"
    );
    assert_eq!(w.dialog.inline.as_ref().map(|d| d.pc), Some(5));
}

/// `CC <id> A0` skips on the TARGET's `+0x10` bit: `retock` P1[46] raises
/// bit 0 of placement `0x0D` with `B1 0D 00` and tests it with
/// `CC 0D A0 00 05 00`, so the raise and the test have to name the same
/// context once the raise lands on the target.
#[test]
fn a_talks_flag_skip_reads_the_named_placement() {
    let mut w = talk_world_with_target();
    run_talk(
        &mut w,
        vec![
            0xB1, 0x26, 0x00, // raise target bit 0
            0xCC, 0x26, 0xA0, 0x00, 0x03, 0x00, // bit set: skip the next op
            0xB1, 0x26, 0x15, // skipped
            0x21,
        ],
    );
    let flags = w.field_vm.channels[1].ctx.flags;
    assert_ne!(flags & 1, 0, "the raise landed on the target");
    assert_eq!(
        flags & 0x0020_0000,
        0,
        "the test read the target and skipped"
    );
}

/// A talk that engages another context and ends has done its work: it does
/// not fall back to its first text segment. `uru`'s sleepers tick a counter,
/// run `B1 2E 08` and end on `21`, and the engaged spirit is the one who
/// speaks.
#[test]
fn a_talk_that_engages_another_context_opens_no_box_of_its_own() {
    let mut w = talk_world_with_target();
    w.start_inline_dialogue_with_prologue(
        vec![
            0xB1, 0x26, 0x08, 0x21, // engage, end
            0x1F, b'A', 0x00, 0x21, // the talker's first segment
        ],
        0,
        4,
    );
    if let Some(id) = w.dialog.inline.as_mut() {
        id.npc_slot = Some(1);
    }
    for _ in 0..4 {
        w.step_inline_dialogue(false, false, false);
    }
    assert_eq!(w.field_vm.pending_engagements, vec![2]);
    assert!(
        w.dialog.inline.as_ref().is_none_or(|d| d.is_done()),
        "the talk ended on its 21"
    );
    assert!(w.dialog.current.is_none(), "no box of the talker's opened");
}

/// A press a script box takes is spent for the tick: the talk probe later in
/// the frame must not read it as a new talk, or dismissing an engaged
/// context's last box re-opens the talk with whoever the player faces.
#[test]
fn a_press_a_script_box_takes_is_not_a_talk() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    let mut w = World::new();
    w.field_vm.helper_contexts.push(CutsceneTimeline::new(
        vec![0x1F, b'H', 0x00, 0x4A, 0x40, 0x00],
        0,
    ));
    w.step_helper_contexts();
    assert!(w.script_dialog_panel().is_some());
    w.dialog.input_consumed = false;
    w.set_pad(legaia_engine_system::input::PadButton::Cross.mask());
    w.step_helper_contexts();
    assert!(w.dialog.input_consumed, "the box spent the press");
}

/// `B4 <id> 3x` in a talk installs the ambient tree on the named actor, not
/// on the talker: the arm reads the swapped-in actor's `+0x14` / `+0x18` and
/// a `34 1x` light seats on it. `jagaroom`, `nilboa` and `noaru` stage these
/// on their helpers.
#[test]
fn a_talks_effect_ops_land_on_the_named_placement() {
    let mut w = talk_world_with_target();
    run_talk(
        &mut w,
        vec![
            0xB4, 0x26, 0x10, 0x20, 0x20, 0x00, 0x6A, 0x03, 0x88, 0x01, 0x80, 0x00, 0x00,
            0x00, // light
            0x21,
        ],
    );
    assert_eq!(
        w.script_actors
            .lights
            .iter()
            .map(|l| l.parent)
            .collect::<Vec<_>>(),
        vec![legaia_engine_field::field_script_actor_state::ScriptActorRef::Npc(2)],
        "the light seats on placement 0x26"
    );
}

/// The Records page prints `_DAT_800845DC`, which only op `4C EE` (`edlast`)
/// writes: a retail run reads zero there until the ending.
#[test]
fn the_play_clock_snapshot_is_the_records_word() {
    let mut w = World::new();
    w.install_field_player(0);
    w.clock.play_time_seconds = 4242;
    w.start_inline_dialogue(vec![0x4C, 0xEE, 0x21]);
    w.step_inline_dialogue(false, false, false);
    assert_eq!(w.clock.records_play_seconds, 4242);
}

/// The record behind a walk touch tests the held d-pad in its first slice
/// (`town01` P1 flat 101: `42 01 00 05 00`, Down, hops off the ledge). Retail
/// runs that slice in the pass the player's step posted the touch, so it reads
/// that pass's held word; the port's first slice is the next tick, by when
/// the pad can have changed.
#[test]
fn a_touch_records_first_slice_reads_the_pad_of_the_touch() {
    use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
    let bc = |_: ()| {
        vec![
            0x42, 0x01, 0x00, 0x05, 0x00, 0x4A, 0xFF, 0x7F, 0x4A, 0xFF, 0x7F,
        ]
    };
    let run = |touch: Option<u16>| {
        let mut w = World::new();
        let mut tl = CutsceneTimeline::new(bc(()), 0);
        tl.touch_pad = touch;
        w.cutscene.timeline = Some(tl);
        w.input.set_pad(0x4000);
        w.clock.display_frame_step = 1;
        w.step_spawned_record_contexts();
        let pc = w.cutscene.timeline.as_ref().map(|t| t.pc);
        (pc, w.field_vm.slice_pad)
    };
    assert_eq!(
        run(Some(0x40)),
        (Some(8), None),
        "Down held on the touch tick: the jump runs on to the wait, the override is spent"
    );
    assert_eq!(run(None).0, Some(5), "no touch: the tick's own pad, Cross");
}

/// A talk's `AB <id> <bit>` on another placement writes that placement's
/// clip-control word, the one its clip tick reads every frame, not only the
/// cursor the talk times its waits on. `balden` `P1[4]` clamps its
/// neighbour's clip with `AB 1C 01` before it plays it.
#[test]
fn a_talks_clip_word_poke_lands_on_the_named_placement() {
    let mut w = talk_world_with_target();
    run_talk(&mut w, vec![0xAB, 0x26, 0x01, 0xAC, 0x26, 0x07, 0x21]);
    let word = w.field_vm.channels[1].ctx.local_flags;
    assert_ne!(word & 0x2, 0, "`AB 26 01` raised the clamp bit");
    assert_eq!(
        w.field_vm.channels[0].ctx.local_flags & 0x2,
        0,
        "the talker's word is untouched"
    );
}

/// A talk's seat behind its own id (`A3 <own id> x z`) seats the talker, as
/// the plain `23 x z` does: `balden` `P1[61]` runs `A3 54 61 0F`.
#[test]
fn a_talks_seat_behind_its_own_id_seats_the_talker() {
    let mut w = talk_world_with_target();
    run_talk(&mut w, vec![0xA3, 0x20, 0x10, 0x11, 0x21]);
    assert_eq!(
        w.npcs.positions.get(&1),
        Some(&(0x10 * 128 + 64, 0x11 * 128 + 64))
    );
    assert_eq!(w.npcs.positions.get(&2), Some(&(900, 900)));
}

/// A talk's look turn behind its own id turns the talker's head, even for a
/// talker whose context carries the party-bank bit (`31 18`): `bubu1`
/// `P1[7]` / `P1[22]` turn their speakers with `CC 1E 45 ..` / `CC 2D 45 ..`.
/// Keyed off the stand-in's bit, the turn went to the player's head.
#[test]
fn a_talks_own_look_turn_turns_the_talker() {
    use legaia_engine_field::actor_look::LookKey;
    let mut w = talk_world_with_target();
    run_talk(
        &mut w,
        vec![
            0x31, 0x18, // party-bank class bit on the talker
            0xCC, 0x20, 0x45, 0x00, 0x00, 0x00, 0xF4, 0x01, 0x00, 0x00, 0x00, 0x00, 0x21,
        ],
    );
    assert_eq!(w.npcs.looks.get(LookKey::Npc(1)).angles, [0, 500, 0]);
    assert_eq!(w.npcs.looks.get(LookKey::Player).angles, [0, 0, 0]);
}

/// A talk's own clip rate (`4C 41 ..` or `CC <own id> 41 ..`) reaches the
/// talker's channel, whose `+0x6A` its clip tick steps the cursor by:
/// `doman` `P1[15]` runs `CC 18 41 10 00 00 00`, `koin3` `P1[25]` and
/// `ropeway2` `P1[33]` the plain `4C 41 10 00 00 00`.
#[test]
fn a_talks_own_clip_rate_reaches_the_talkers_channel() {
    let mut w = talk_world_with_target();
    run_talk(&mut w, vec![0x4C, 0x41, 0x10, 0x00, 0x00, 0x00, 0x21]);
    assert_eq!(w.field_vm.channels[0].ctx.field_6a, 8, "0x10 halved");
    let mut w = talk_world_with_target();
    run_talk(&mut w, vec![0xCC, 0x20, 0x41, 0x20, 0x00, 0x00, 0x00, 0x21]);
    assert_eq!(w.field_vm.channels[0].ctx.field_6a, 0x10);
    assert_eq!(
        w.field_vm.channels[1].ctx.field_6a, 0,
        "the other placement keeps its rate"
    );
}

/// The player-aimed class bits the scripts raise land on the player's flag
/// word: the slow-fall class `B1 F8 0D` (`town01` `P2[3]`), as the
/// shadow-drop `B1 F8 15` does; a fresh player starts with both clear.
#[test]
fn player_aimed_class_bits_land_on_the_player() {
    let mut w = talk_world_with_target();
    run_talk(&mut w, vec![0xB1, 0xF8, 0x0D, 0xB1, 0xF8, 0x15, 0x21]);
    let flags = w.actors[0].move_state.flags;
    assert_ne!(flags & 0x2000, 0, "slow-fall class");
    assert_ne!(flags & 0x0020_0000, 0, "shadow drop");
    w.install_field_player(0);
    assert_eq!(w.actors[0].move_state.flags & 0x0020_2000, 0);
}

/// A talk's `CD <id> ..` box test on another placement reads that actor
/// where it stands (`FUN_8003C83C` into `s5`, the `0x4D` arm on `s5`'s
/// `+0x14` / `+0x18`), not where its context was last seated.
/// REF: FUN_801DE840 (case 0x4D), FUN_8003C83C
#[test]
fn a_talks_box_test_reads_where_the_named_placement_stands() {
    let mut w = talk_world_with_target();
    // Slot 2 stands at (900, 900), tile (6, 6); its context still holds 0.
    run_talk(
        &mut w,
        vec![
            0xCD, 0x26, 0x06, 0x06, 0x08, 0x08, 0x04, 0x00, 0x50, 0x10, 0x21,
        ],
    );
    assert!(w.system_flag_test(0x010), "the box test read the live seat");
    assert_eq!(w.npcs.positions.get(&2), Some(&(900, 900)));
}

/// A system-script op on a placement (`CC <id> ..`, run on the actor the id
/// resolves to) reads the placement where it stands; a seat it only read is
/// no move, so a wanderer's motion survives it.
#[test]
fn a_system_script_actor_op_leaves_a_walked_placement_where_it_stands() {
    let mut w = talk_world_with_target();
    // `CC 26 41 10 00 00 00`: the clip rate, a word op that moves nobody.
    w.load_field_script_at(vec![0xCC, 0x26, 0x41, 0x10, 0x00, 0x00, 0x00, 0x21], 0);
    w.step_field();
    assert_eq!(w.npcs.positions.get(&2), Some(&(900, 900)));
    let c = &w.field_vm.channels[1].ctx;
    assert_eq!(
        (c.world_x, c.world_z),
        (900, 900),
        "the context took the live seat"
    );
}

/// A touched placement's record that turns its own actor
/// (`4C 85 14 00 F8`) and then waits (`4A 1E`): the turn steps behind the
/// slice on the `+0x54` the wait counts on, so it takes two frame steps a
/// visit, and its landing starts the wait over (`0x80038020`). `cave01`
/// `P1[3]` turns in five visits and fights fifteen visits later.
#[test]
fn a_touched_records_own_turn_shares_its_wait_counter() {
    let bc = vec![
        0x4C, 0x85, 0x14, 0x00, 0xF8, 0x4A, 0x1E, 0x00, 0x50, 0x05, 0x21,
    ];
    let mut w = interaction_timeline(bc, 3);
    w.spawn_actor(0);
    w.player_actor_slot = Some(0);
    w.actors[0].move_state.world_x = 1000;
    w.npcs.positions.insert(3, (0, 0));
    w.npcs.headings.insert(3, 0);
    w.clock.game_tick_live = true;
    w.clock.frame_step = 2;
    w.clock.display_frame_step = 1;
    let (mut turned, mut raised) = (None, None);
    for visit in 1..60 {
        w.frame += 1;
        w.clock.game_tick_fired = true;
        w.step_cutscene_timeline();
        if turned.is_none() && w.npcs.headings[&3] == 0x400 {
            turned = Some(visit);
        }
        if raised.is_none() && w.system_flag_test(5) {
            raised = Some(visit);
        }
    }
    assert_eq!(turned, Some(5));
    assert_eq!(raised, Some(20));
}

/// `tunnelc` `P1[4]` (Xain) turns the player with `CC F8 85 0C 00 0C` and
/// names himself next (`AC 0C 07`). The acquire raised his own halt too, so
/// the op waits for the turn to land; a plain op in its place runs on.
#[test]
fn a_records_own_actor_waits_for_the_players_turn_it_armed() {
    let passes = |op: &[u8]| {
        let mut bc = vec![0xCC, 0xF8, 0x85, 0x0C, 0x00, 0x40];
        bc.extend_from_slice(op);
        bc.extend_from_slice(&[0x50, 0x05, 0x21]);
        let mut w = interaction_timeline(bc, 3);
        w.spawn_actor(0);
        w.player_actor_slot = Some(0);
        w.actors[0].move_state.world_x = 2368;
        w.actors[0].move_state.world_z = 2496;
        w.npcs.positions.insert(3, (3136, 3136));
        w.clock.game_tick_live = true;
        w.clock.frame_step = 2;
        for pass in 0..40 {
            w.clock.game_tick_fired = true;
            w.step_cutscene_timeline();
            w.frame += 1;
            if w.system_flag_test(5) {
                return pass;
            }
        }
        panic!("the record never moved on");
    };
    assert_eq!(passes(&[0x25]), 0);
    assert_eq!(passes(&[0xAC, 0x40, 0x07]), 6);
}

/// A talk's `C7 <id> <tx> <tz> <mode>` moves the target on the arming pass
/// when it stands behind the talker in the actor walk, and on the next one
/// when the walk has already gone past it.
#[test]
fn a_talks_walk_takes_its_first_step_behind_the_talker() {
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;
    let mut w = World::new();
    w.clock.game_tick_live = true;
    w.clock.game_tick_fired = true;
    w.clock.frame_step = 2;
    let channel = |slot: usize, id: u16| FieldChannel {
        placement_index: slot,
        ctx: FieldCtx {
            script_id: id,
            world_x: 0x840,
            world_z: 0x840,
            ..FieldCtx::default()
        },
        record_offset: 0,
        pc: 0,
        done: false,
        object_bind: false,
    };
    w.field_vm.channels = vec![channel(2, 0x20), channel(6, 0x60)];
    w.npcs.positions.insert(2, (0x840, 0x840));
    w.npcs.positions.insert(6, (0x840, 0x840));
    // The placements have walked this frame; the talk of slot 4 steps.
    w.tick_field_npc_motions();
    w.dialog.stepping_inline = true;
    w.dialog.stepping_inline_npc = Some(4);
    for id in [0x20, 0x60] {
        let op = [0xC7, id, 0x14, 0x10, 0x33];
        assert_eq!(w.run_placement_motion_op(&op, 0), Some(5));
    }
    assert_eq!(w.npcs.positions[&2], (0x840, 0x840), "ahead of the talker");
    assert!(w.npcs.positions[&6].0 > 0x840, "behind the talker");
}
