use super::*;
use legaia_engine_mode::mode::SceneMode;

/// The inline box's page waits for confirm (a picker prompt: the press
/// opens its menu).
fn prompt_waits(world: &World) -> bool {
    world
        .dialog
        .inline
        .as_ref()
        .and_then(|d| d.panel.as_ref())
        .is_some_and(|p| p.is_waiting_for_input() && !p.menu_active())
}

/// Step an open menu until its slide rests and it takes input
/// ([`legaia_engine_dialog::dialog_picker_slide`]): Up / Down and confirm do nothing before.
fn slide_menu_in(world: &mut World) {
    let mut guard = 0;
    while !world.dialog.inline.as_ref().unwrap().picker_takes_input() {
        world.step_inline_dialogue(false, false, false);
        guard += 1;
        assert!(guard < 80, "the menu never came to rest");
    }
}

#[test]
fn inline_dialogue_runs_branch_flag_set_through_field_vm() {
    // A menu box ("Hi" + A/B picker) whose option branches each SET a distinct
    // system flag before their reply. The faithful runner must (a) show the
    // menu, (b) on confirm apply the chosen option's relative jump, (c) run the
    // branch's `0x50` SET through the field VM, (d) show the reply. Choosing B
    // must set flag 6 and NOT flag 5.
    let mut b = vec![0x1F, b'H', b'i', 0x00]; // prompt, ends at pc 4
    let open = b.len(); // 4
    b.push(0x27); // 2-option picker
    let entries_at = b.len(); // 5
    b.extend_from_slice(&[0, 0, 0, 0]); // 2 jump entries, filled below
    b.push(0x24); // continuation
    b.extend_from_slice(&[0x1F, b'A', 0x00]); // label 0
    b.extend_from_slice(&[0x1F, b'B', 0x00]); // label 1
    let branch0 = b.len();
    b.extend_from_slice(&[0x50, 0x05]); // option A: SET system flag 5
    b.extend_from_slice(&[0x1F, b'a', 0x00]); // reply "a"
    b.push(0x00); // conversation end
    let branch1 = b.len();
    b.extend_from_slice(&[0x50, 0x06]); // option B: SET system flag 6
    b.extend_from_slice(&[0x1F, b'b', 0x00]); // reply "b"
    b.push(0x00); // conversation end
    let j0 = (branch0 as i32 - (open as i32 + 1)) as i16;
    let j1 = (branch1 as i32 - (open as i32 + 1 + 2)) as i16;
    b[entries_at..entries_at + 2].copy_from_slice(&j0.to_le_bytes());
    b[entries_at + 2..entries_at + 4].copy_from_slice(&j1.to_le_bytes());

    let mut world = World::new();
    world.start_inline_dialogue(b);

    // Tick until the menu box is awaiting a choice.
    let mut guard = 0;
    while !world.dialog.inline.as_ref().unwrap().menu_active() {
        // The prompt's page waits for the press that opens the menu
        // (`FUN_801D84D0` state `0x19`).
        let waiting = prompt_waits(&world);
        world.step_inline_dialogue(waiting, false, false);
        guard += 1;
        assert!(guard < 50, "menu never became active");
    }
    slide_menu_in(&mut world);
    // The pager is silent while it types and while the menu slides in:
    // retail's `FUN_801D84D0` carries two cue calls, both in the picker's
    // cursor handler, and none on the typewriter.
    use legaia_engine_dialog::dialog::{PICKER_CONFIRM_CUE, PICKER_MOVE_CUE};
    use legaia_engine_system::sound_state::SfxRingOp;
    assert_eq!(world.take_sfx_ring_ops(), vec![], "typing raises no cue");
    // Move the cursor to option B and confirm.
    world.step_inline_dialogue(false, false, true);
    assert_eq!(world.dialog.inline.as_ref().unwrap().last_choice, None);
    assert_eq!(
        world.take_sfx_ring_ops(),
        vec![SfxRingOp::Push(PICKER_MOVE_CUE)],
        "a cursor move cues 0x21 (`0x801D9510`)"
    );
    world.step_inline_dialogue(true, false, false);
    assert_eq!(world.dialog.inline.as_ref().unwrap().last_choice, Some(1));
    assert_eq!(
        world.take_sfx_ring_ops(),
        vec![SfxRingOp::Push(PICKER_CONFIRM_CUE)],
        "the committing confirm cues 0x20 (`0x801D9530`)"
    );

    // The VM should run branch B (SET flag 6) and surface the "b" reply.
    let mut guard = 0;
    while world.dialog.inline.as_ref().unwrap().page_bytes() != b"b" {
        world.step_inline_dialogue(false, false, false);
        guard += 1;
        assert!(guard < 50, "branch reply never typed");
    }
    // The row ends on its glyph count (retail pacing), a call or two after
    // its last glyph shows; a confirm lands once the box waits.
    while world
        .dialog
        .inline
        .as_ref()
        .unwrap()
        .panel
        .as_ref()
        .is_some_and(|p| p.state() == legaia_engine_dialog::dialog::PanelState::Typing)
    {
        world.step_inline_dialogue(false, false, false);
        guard += 1;
        assert!(guard < 50, "branch reply never finished");
    }
    assert!(
        world.system_flag_test(6),
        "option B branch SET flag 6 via the VM"
    );
    assert!(
        !world.system_flag_test(5),
        "option A branch must not have run"
    );

    // Confirming the reply ends the conversation.
    world.step_inline_dialogue(true, false, false);
    world.step_inline_dialogue(false, false, false);
    assert!(world.dialog.inline.as_ref().unwrap().is_done());
}

/// Step the inline runner until a box is open and the typewriter has fully
/// revealed it (the glyph bytes stop growing), then return its page glyph bytes.
/// Panics if no stable box appears within a bounded number of ticks.
fn run_inline_until_box(world: &mut World) -> Vec<u8> {
    let mut last: Vec<u8> = Vec::new();
    let mut stable = 0;
    for _ in 0..400 {
        world.step_inline_dialogue(false, false, false);
        let pb = world.dialog.inline.as_ref().unwrap().page_bytes();
        if pb.is_empty() {
            continue;
        }
        if pb == last {
            stable += 1;
            if stable >= 2 {
                return pb;
            }
        } else {
            stable = 0;
            last = pb;
        }
    }
    panic!("box never opened / finished typing");
}

#[test]
fn inline_dialogue_prologue_selects_segment_by_story_flag() {
    // The interaction record's prologue is a single `SysFlag.Test` (op `0x70`)
    // on story flag 7: when the flag is set it jumps to segment B, otherwise it
    // falls through to segment A. This is the retail segment-selection mechanism
    // - the prologue's story-flag-gated jump chooses which line the box opens at.
    //
    // Segment A ends with a `0x25` teardown dispatch before segment B's lead:
    // two directly adjacent `0x1F` rows would be ONE 2-row box under the
    // retail pager grammar (`pack_box`), which is not the alternative-branch
    // shape this test models - real records separate story branches with
    // dispatch/jump bytecode.
    //
    //   pc 0: 70 07 07 00   SysFlag.Test flag 7 -> jump to pc (2 + 7) = 9
    //   pc 4: 1F 'A' 'A' 00  segment A (fall-through)
    //   pc 8: 25             segment A's teardown dispatch
    //   pc 9: 1F 'B' 'B' 00  segment B (selected when flag 7 set)
    let body = vec![
        0x70, 0x07, 0x07, 0x00, // SysFlag.Test flag 7
        0x1F, b'A', b'A', 0x00, // segment A @ 4
        0x25, // A's post-box dispatch: teardown
        0x1F, b'B', b'B', 0x00, // segment B @ 9
    ];
    let entry_pc = 0;
    let first_segment = 4;

    // Flag clear: the test falls through to segment A.
    let mut world = World::new();
    assert!(!world.system_flag_test(7));
    world.start_inline_dialogue_with_prologue(body.clone(), entry_pc, first_segment);
    assert_eq!(run_inline_until_box(&mut world), b"AA");

    // Flag set: the prologue jumps to segment B.
    let mut world = World::new();
    world.system_flag_set(7);
    world.start_inline_dialogue_with_prologue(body, entry_pc, first_segment);
    assert_eq!(run_inline_until_box(&mut world), b"BB");
}

#[test]
fn inline_dialogue_prologue_falls_back_when_it_cannot_reach_a_segment() {
    // A prologue that can't proceed (here a `CFLAG_TST` on a bit the prologue
    // itself just set, which holds the PC) must not silently drop the
    // dialogue: the runner falls back to the first segment so the box still
    // shows - never worse than the truncated path.
    //
    //   pc 0: 31 05         CFLAG_SET bit 5
    //   pc 2: 33 05         CFLAG_TST bit 5 (set) -> Halt
    //   pc 4: 1F 'X' 'X' 00 first segment (fallback target)
    let body = vec![0x31, 0x05, 0x33, 0x05, 0x1F, b'X', b'X', 0x00];
    let mut world = World::new();
    world.start_inline_dialogue_with_prologue(body, 0, 4);
    assert_eq!(run_inline_until_box(&mut world), b"XX");
}

#[test]
fn inline_dialogue_resident_loop_ends_after_one_pass() {
    // Interaction records are resident conversation drivers: every branch
    // exits by jumping to a shared tail that loops back to the top selector
    // (town01's Val record: each talk plays ONE branch, then the context
    // parks until the next interaction). The runner must end the
    // conversation at that loop-back instead of replaying the branch
    // forever - the "infinite Val dialog" play-test regression.
    //
    //   pc 0: 50 09          SET system flag 9 (top selector body)
    //   pc 2: 1F 'V' 00      the branch box
    //   pc 5: 26 FA FF       JmpRel back to pc 0 (base = pc+1, delta -6)
    let body = vec![0x50, 0x09, 0x1F, b'V', 0x00, 0x26, 0xFA, 0xFF];
    let mut world = World::new();
    world.start_inline_dialogue_with_prologue(body, 0, 2);
    assert_eq!(run_inline_until_box(&mut world), b"V");
    // Dismiss the box: the VM resumes, takes the loop-back, and the wrap
    // rule ends the conversation (one pass, like retail's park).
    world.step_inline_dialogue(true, false, false);
    let mut guard = 0;
    while !world.dialog.inline.as_ref().unwrap().is_done() {
        world.step_inline_dialogue(false, false, false);
        guard += 1;
        assert!(
            guard < 50,
            "the resident loop-back must end the conversation"
        );
    }
    assert!(world.system_flag_test(9), "the pass body executed");
}

#[test]
fn a_menu_reply_parks_on_its_jump_back_and_the_next_talk_reopens_the_menu() {
    // A menu record that re-emits its menu by jumping BACK after a branch
    // reply (the izumi book-menu shape). The reply box is followed directly
    // by the `0x26` jump, a byte retail's dialog SM does not continue on
    // (`FUN_80038050`'s default): the talk ends there with the cursor parked
    // on the jump, and the NEXT talk runs it and re-opens the menu.
    let mut b = vec![0x1F, b'M', 0x00]; // menu prompt @ 0
    let open = b.len(); // 3
    b.push(0x27); // 2-option picker
    let entries_at = b.len();
    b.extend_from_slice(&[0, 0, 0, 0]);
    b.push(0x24); // continuation
    b.extend_from_slice(&[0x1F, b'A', 0x00]); // label 0
    b.extend_from_slice(&[0x1F, b'Q', 0x00]); // label 1 (quit)
    let branch0 = b.len();
    // Option A: reply "a", then jump back to the menu prompt (re-emit).
    b.extend_from_slice(&[0x1F, b'a', 0x00]);
    b.push(0x26);
    let back_at = b.len();
    b.extend_from_slice(&[0, 0]);
    // JmpRel target = (pc + 1) + delta; the op byte sits at back_at - 1, so
    // jumping to the menu prompt at pc 0 needs delta = -back_at.
    let delta0 = 0u16.wrapping_sub(back_at as u16);
    b[back_at..back_at + 2].copy_from_slice(&delta0.to_le_bytes());
    let branch1 = b.len();
    // Option Q: reply "q", then end.
    b.extend_from_slice(&[0x1F, b'q', 0x00, 0x00]);
    let j0 = (branch0 as i32 - (open as i32 + 1)) as i16;
    let j1 = (branch1 as i32 - (open as i32 + 1 + 2)) as i16;
    b[entries_at..entries_at + 2].copy_from_slice(&j0.to_le_bytes());
    b[entries_at + 2..entries_at + 4].copy_from_slice(&j1.to_le_bytes());

    let mut world = World::new();
    world.start_inline_dialogue(b);
    let mut guard = 0;
    while !world.dialog.inline.as_ref().unwrap().menu_active() {
        // The prompt's page waits for the press that opens the menu
        // (`FUN_801D84D0` state `0x19`).
        let waiting = prompt_waits(&world);
        world.step_inline_dialogue(waiting, false, false);
        guard += 1;
        assert!(guard < 50, "menu never became active");
    }
    slide_menu_in(&mut world);
    // Pick option A: reply "a" plays, then the record jumps back to the menu.
    world.step_inline_dialogue(true, false, false);
    let mut guard = 0;
    while world.dialog.inline.as_ref().unwrap().page_bytes() != b"a" {
        world.step_inline_dialogue(false, false, false);
        guard += 1;
        if guard >= 80 {
            let id = world.dialog.inline.as_ref().unwrap();
            panic!(
                "branch reply never typed: pc={} done={} page={:?} menu={}",
                id.pc,
                id.is_done(),
                String::from_utf8_lossy(&id.page_bytes()),
                id.menu_active()
            );
        }
    }
    // The row ends on its glyph count (retail pacing), after its glyph shows.
    while world
        .dialog
        .inline
        .as_ref()
        .unwrap()
        .panel
        .as_ref()
        .is_some_and(|p| p.state() == legaia_engine_dialog::dialog::PanelState::Typing)
    {
        world.step_inline_dialogue(false, false, false);
        guard += 1;
        assert!(guard < 80, "reply never finished");
    }
    // Dismiss the reply: the talk ends parked on the backward jump, which
    // does not run in this talk.
    world.step_inline_dialogue(true, false, false);
    let id = world.dialog.inline.as_ref().unwrap();
    assert!(id.is_done(), "the reply's parking byte ends the talk");
    assert_eq!(id.parked_pc, Some(back_at - 1), "parked on the 0x26");
    // The next talk resumes at the parked jump and re-opens the menu.
    let body = std::sync::Arc::clone(&id.bytecode);
    world.dialog.inline = Some(legaia_engine_field::inline_dialogue::InlineDialogue::new(
        body,
        back_at - 1,
    ));
    let mut guard = 0;
    while !world.dialog.inline.as_ref().unwrap().menu_active() {
        assert!(
            !world.dialog.inline.as_ref().unwrap().is_done(),
            "the next talk re-emits the menu"
        );
        let waiting = prompt_waits(&world);
        world.step_inline_dialogue(waiting, false, false);
        guard += 1;
        assert!(guard < 80, "menu never re-emitted");
    }
}

/// Build the A/B menu script used by the inline-dialogue tests: prompt "Hi",
/// a 2-option picker whose option A branch SETs system flag 5 and option B SETs
/// flag 6, each followed by a reply + conversation-end terminator.
fn ab_menu_inline_script() -> Vec<u8> {
    let mut b = vec![0x1F, b'H', b'i', 0x00];
    let open = b.len();
    b.push(0x27);
    let entries_at = b.len();
    b.extend_from_slice(&[0, 0, 0, 0]);
    b.push(0x24);
    b.extend_from_slice(&[0x1F, b'A', 0x00]);
    b.extend_from_slice(&[0x1F, b'B', 0x00]);
    let branch0 = b.len();
    b.extend_from_slice(&[0x50, 0x05, 0x1F, b'a', 0x00, 0x00]);
    let branch1 = b.len();
    b.extend_from_slice(&[0x50, 0x06, 0x1F, b'b', 0x00, 0x00]);
    let j0 = (branch0 as i32 - (open as i32 + 1)) as i16;
    let j1 = (branch1 as i32 - (open as i32 + 1 + 2)) as i16;
    b[entries_at..entries_at + 2].copy_from_slice(&j0.to_le_bytes());
    b[entries_at + 2..entries_at + 4].copy_from_slice(&j1.to_le_bytes());
    b
}

#[test]
fn vm_dialogue_tick_executes_branch_through_field_vm() {
    // Drive the inline-script runner through the LIVE `World::tick` field path:
    // `use_vm_dialogue` + a `current_dialog` request + pad edges. Selecting
    // option B must run its branch's SET (flag 6) through the field VM.
    let mut world = World::new();
    world.mode = SceneMode::Field;
    world.toggles.use_vm_dialogue = true;
    world.dialog.current = Some(DialogRequest {
        text_id: 0,
        inline: ab_menu_inline_script(),
        world_x: 0,
        world_z: 0,
        depth_id: 0,
    });

    // Tick (no input) until the menu is awaiting a choice.
    let mut guard = 0;
    while !world
        .dialog
        .inline
        .as_ref()
        .is_some_and(|d| d.menu_active())
    {
        // A Cross edge on the waiting prompt opens the menu.
        let press = prompt_waits(&world) && guard % 2 == 0;
        world.set_pad(if press {
            input::PadButton::Cross.mask()
        } else {
            0
        });
        let _ = world.tick();
        guard += 1;
        assert!(guard < 60, "menu never became active through tick");
    }
    // The menu slides in before it reads the pad.
    let mut guard = 0;
    while !world
        .dialog
        .inline
        .as_ref()
        .is_some_and(|d| d.picker_takes_input())
    {
        world.set_pad(0);
        let _ = world.tick();
        guard += 1;
        assert!(guard < 80, "the menu never came to rest through tick");
    }
    world.set_pad(0);
    let _ = world.tick();
    // Down edge → option B; Cross edge → confirm.
    world.set_pad(input::PadButton::Down.mask());
    let _ = world.tick();
    world.set_pad(0);
    let _ = world.tick();
    world.set_pad(input::PadButton::Cross.mask());
    let _ = world.tick();
    // Tick out the branch + reply with no further input.
    let mut guard = 0;
    while !world.system_flag_test(6) {
        world.set_pad(0);
        let _ = world.tick();
        guard += 1;
        assert!(guard < 60, "branch SET flag 6 never landed through tick");
    }
    assert!(
        !world.system_flag_test(5),
        "option A branch must not have run"
    );
}

#[test]
fn inline_dialogue_raw_0x21_ends_the_conversation() {
    // Retail's run-to-next-text helper (`FUN_8003CF7C`) executes a raw
    // `0x21` byte and then stops, returning it to the dialog SM as
    // "conversation over" - even when more script (here another text
    // segment) follows. The engine loop must not run past it.
    let mut b = vec![0x50, 0x05]; // SET system flag 5 (prologue op runs)
    b.push(0x21); // raw NOP: executed, then the conversation ends
    b.extend_from_slice(&[0x1F, b'x', 0x00]); // unreachable text segment

    let mut world = World::new();
    world.start_inline_dialogue(b);
    world.step_inline_dialogue(false, false, false);

    let id = world.dialog.inline.as_ref().unwrap();
    assert!(id.is_done(), "0x21 ends the conversation");
    assert!(id.panel.is_none(), "the trailing segment never opened");
    assert!(world.system_flag_test(5), "ops before the 0x21 still ran");
}

#[test]
fn inline_dialogue_extended_0xa1_nop_runs_through() {
    // The retail stop compares the RAW byte (`bVar1 == 0x21`): an extended
    // `0xA1` NOP is executed and the run continues to the next segment.
    let b = vec![0xA1, 0xF8, 0x1F, b'y', 0x00];

    let mut world = World::new();
    world.start_inline_dialogue(b);
    world.step_inline_dialogue(false, false, false);

    let id = world.dialog.inline.as_ref().unwrap();
    assert!(!id.is_done(), "0xA1 is not a conversation end");
    assert!(id.panel.is_some(), "the segment after the 0xA1 opened");
}

#[test]
fn a_talk_face_at_on_another_placement_turns_it_to_its_bind() {
    // A talk record's `CC <id> 85 <lo> <hi> F8` turns placement `<id>`
    // toward the player over the budget while the talk runs on to its box -
    // the walk kernel's FaceTarget leg on the target, not a halt on the
    // talker. The jouine geometry mirrored: the NPC lands a half-turn from
    // the player's own `0x23B` bearing toward it.
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;
    let mut world = World {
        mode: legaia_engine_mode::mode::SceneMode::Field,
        ..World::default()
    };
    world.spawn_actor(0);
    world.player_actor_slot = Some(0);
    world.actors[0].move_state.world_x = 2368;
    world.actors[0].move_state.world_z = 2496;
    world.field_vm.channels = vec![FieldChannel {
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
    world.npcs.positions.insert(4, (3136, 3136));
    let body = vec![0xCC, 0x26, 0x85, 0x0A, 0x00, 0xF8, 0x1F, b'N', 0x00];
    world.start_inline_dialogue_with_prologue(body, 0, 6);
    assert_eq!(run_inline_until_box(&mut world), b"N");
    assert!(
        world.npcs.face_legs.contains_key(&4),
        "the turn is in flight"
    );
    for _ in 0..12 {
        world.tick_field_npc_motions();
    }
    assert!(world.npcs.face_legs.is_empty(), "the leg landed");
    let h = i32::from(*world.npcs.headings.get(&4).expect("heading written"));
    let d = (h - (0x23B + 0x800)).rem_euclid(0x1000);
    assert!(d.min(0x1000 - d) <= 1, "the NPC faces the player: {h:#x}");
}

#[test]
fn a_talkers_own_face_at_turns_the_talker() {
    // `4C 85 <lo> <hi> F8` with no target byte acquires the talker itself:
    // its walk kernel turns it toward the player (`rayman` `P1[6]`, Kina).
    let mut world = World {
        mode: legaia_engine_mode::mode::SceneMode::Field,
        ..World::default()
    };
    world.spawn_actor(0);
    world.player_actor_slot = Some(0);
    world.actors[0].move_state.world_x = 2368;
    world.actors[0].move_state.world_z = 2496;
    world.npcs.positions.insert(4, (3136, 3136));
    let body = vec![0x4C, 0x85, 0x0A, 0x00, 0xF8, 0x1F, b'K', 0x00];
    world.start_inline_dialogue_with_prologue(body, 0, 5);
    world.dialog.inline.as_mut().unwrap().npc_slot = Some(4);
    // The text lead does not wait: a plain byte never reaches the
    // dispatcher's halted-target test, and the turn goes on under the box.
    assert_eq!(run_inline_until_box(&mut world), b"K");
    assert_eq!(world.dialog.inline.as_ref().unwrap().own_turn, Some(4));
    for _ in 0..12 {
        world.tick_field_npc_motions();
    }
    let h = i32::from(*world.npcs.headings.get(&4).expect("heading written"));
    let d = (h - (0x23B + 0x800)).rem_euclid(0x1000);
    assert!(
        d.min(0x1000 - d) <= 1,
        "the talker faces the player: {h:#x}"
    );
}

/// A "Hi" prompt with a two-option picker whose continuation byte is
/// `continuation`; both options wait three frames (`4A 03 00`) before the
/// "a" reply.
fn held_box_script(continuation: u8) -> Vec<u8> {
    let mut b = vec![0x1F, b'H', b'i', 0x00];
    let open = b.len();
    b.push(0x27);
    let entries_at = b.len();
    b.extend_from_slice(&[0, 0, 0, 0]);
    b.push(continuation);
    b.extend_from_slice(&[0x1F, b'A', 0x00]);
    b.extend_from_slice(&[0x1F, b'B', 0x00]);
    let branch = b.len();
    b.extend_from_slice(&[0x4A, 0x03, 0x00]);
    b.extend_from_slice(&[0x1F, b'a', 0x00]);
    b.push(0x00);
    let j0 = (branch as i32 - (open as i32 + 1)) as i16;
    let j1 = (branch as i32 - (open as i32 + 3)) as i16;
    b[entries_at..entries_at + 2].copy_from_slice(&j0.to_le_bytes());
    b[entries_at + 2..entries_at + 4].copy_from_slice(&j1.to_le_bytes());
    b
}

/// Open the menu of [`held_box_script`] and commit option A.
fn commit_first_option(world: &mut World) {
    let mut guard = 0;
    while !world.dialog.inline.as_ref().unwrap().menu_active() {
        let waiting = prompt_waits(world);
        world.step_inline_dialogue(waiting, false, false);
        guard += 1;
        assert!(guard < 50, "menu never became active");
    }
    slide_menu_in(world);
    world.step_inline_dialogue(true, false, false);
    assert_eq!(world.dialog.inline.as_ref().unwrap().last_choice, Some(0));
}

/// The pager is a list-0 actor tick that draws in every state but `1`, `2`
/// and `0x0B` (`FUN_801D84D0`, `0x801D9660..0x801D9774`), and a picker
/// commit on a `0x24` continuation stores state `3` (`0x801D9554..0x801D9568`),
/// which the dialog SM steps to the idle `4` that keeps the rows
/// (`0x80039C70`, `0x801D8708`). So the prompt's box stays on screen - rows,
/// no picker, no page mark - while the branch's opcodes run, until the
/// reply's line loads. `retock`'s innkeeper keeps "Do you want to stay the
/// night?" up through Vahn's nod after "Yes".
#[test]
fn a_picker_commit_on_a_next_line_continuation_keeps_the_prompt_box_up() {
    let mut world = World::new();
    world.start_inline_dialogue(held_box_script(0x24));
    commit_first_option(&mut world);
    for _ in 0..2 {
        let id = world.dialog.inline.as_ref().unwrap();
        assert!(
            id.panel.is_none(),
            "the branch's wait runs with no box typing"
        );
        let held = id
            .held_box
            .as_ref()
            .expect("the prompt's box is still drawn");
        assert!(held.until_next_line);
        assert_eq!(held.panel.page_bytes(), b"Hi");
        assert!(held.panel.picker().is_none() && !held.panel.menu_active());
        assert_eq!(held.panel.advance_icon(), None, "no page mark outside 0x19");
        world.step_inline_dialogue(false, false, false);
    }
    let mut guard = 0;
    while world.dialog.inline.as_ref().unwrap().panel.is_none() {
        world.step_inline_dialogue(false, false, false);
        guard += 1;
        assert!(guard < 50, "the reply never opened");
    }
    assert!(
        world.dialog.inline.as_ref().unwrap().held_box.is_none(),
        "the next line's load ends the held box"
    );
}

/// A box the commit leaves for its own frame stands for the whole game frame,
/// two or three vsyncs, and goes as the next one opens.
#[test]
fn a_box_held_for_its_presss_frame_lasts_the_game_frame() {
    let mut world = World::new();
    world.start_inline_dialogue(held_box_script(0x1F));
    commit_first_option(&mut world);
    let held = |w: &World| w.dialog.inline.as_ref().unwrap().held_box.is_some();
    assert!(held(&world));
    world.clock.game_tick_live = true;
    for (fired, up) in [(false, true), (false, true), (true, false)] {
        world.clock.game_tick_fired = fired;
        world.step_inline_dialogue(false, false, false);
        assert_eq!(held(&world), up, "game frame opened: {fired}");
    }
}

/// The reply to a `0x24` commit types beneath the prompt's rows: the held
/// box's window goes on, with the prompt in the slot above the new line
/// (pager state `4` -> `5`), as a `0x24` turn inside one record does.
#[test]
fn the_line_after_a_held_continuation_types_beneath_its_rows() {
    let mut world = World::new();
    world.start_inline_dialogue(held_box_script(0x24));
    commit_first_option(&mut world);
    let mut guard = 0;
    while world.dialog.inline.as_ref().unwrap().panel.is_none() {
        world.step_inline_dialogue(false, false, false);
        guard += 1;
        assert!(guard < 50, "the reply never opened");
    }
    world.step_inline_dialogue(false, false, false);
    let id = world.dialog.inline.as_ref().unwrap();
    let panel = id.panel.as_ref().unwrap();
    let rows = panel.window().expect("box path").rows.len();
    assert_eq!(rows, 2, "the prompt's row and the reply's first row");
    assert!(panel.picker().is_none(), "the prompt's menu stays closed");
}

/// `town01` `P1[46]+0x69`'s shape (`4C 85 1C 00 F8`, `4A 20 00`): the wait
/// counts on the leg's `+0x54`, so the 28-budget turn lands in seven game
/// frames instead of fourteen, and the landing zeroes the wait, which then
/// runs its full length.
#[test]
fn a_wait_under_the_talkers_own_turn_speeds_it_and_restarts() {
    let mut world = World::new();
    world.spawn_actor(0);
    world.player_actor_slot = Some(0);
    world.actors[0].move_state.world_x = 2368;
    world.actors[0].move_state.world_z = 2496;
    world.npcs.positions.insert(4, (3136, 3136));
    world.clock.game_tick_live = true;
    world.clock.frame_step = 2;
    world.clock.display_frame_step = 1;
    let body = vec![
        0x4C, 0x85, 0x1C, 0x00, 0xF8, 0x4A, 0x20, 0x00, 0x1F, b'K', 0x00,
    ];
    world.start_inline_dialogue_with_prologue(body, 0, 5);
    world.dialog.inline.as_mut().unwrap().npc_slot = Some(4);
    let mut landed_at = None;
    let mut box_at = None;
    for frame in 0..40 {
        world.clock.game_tick_fired = true;
        world.step_inline_dialogue(false, false, false);
        world.tick_field_npc_motions();
        let id = world.dialog.inline.as_ref().unwrap();
        if landed_at.is_none() && !world.npcs.face_legs.contains_key(&4) && frame > 0 {
            landed_at = Some(frame);
        }
        if box_at.is_none() && id.panel.is_some() {
            box_at = Some(frame);
            break;
        }
    }
    // Game frames from the acquire: retail's +12 and +44 vsyncs at step 2.
    assert_eq!(landed_at, Some(6));
    assert_eq!(box_at, Some(22));
}

/// `town0d` `P1[28]+0x77`'s shape (`4C 85 12 00 F8`, `4A 12 00`): the wait
/// ends on the count's fifth visit and zeroes it with the turn still short,
/// so the turn spreads the rest over its whole budget again.
/// The placement keeps its own pose under a box (`31 16`, bit 22).
#[test]
fn a_wait_that_ends_under_the_turn_starts_the_turns_budget_over() {
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;
    let mut world = World::new();
    world.field_vm.channels = vec![FieldChannel {
        placement_index: 4,
        ctx: FieldCtx {
            flags: 0x0040_0000,
            ..FieldCtx::default()
        },
        record_offset: 0,
        pc: 0,
        done: false,
        object_bind: false,
    }];
    world.spawn_actor(0);
    world.player_actor_slot = Some(0);
    world.actors[0].move_state.world_x = 1000;
    world.actors[0].move_state.world_z = 1472;
    world.npcs.positions.insert(4, (2000, 1472));
    world.npcs.headings.insert(4, 0);
    world.clock.game_tick_live = true;
    world.clock.frame_step = 2;
    world.clock.display_frame_step = 1;
    let body = vec![
        0x4C, 0x85, 0x12, 0x00, 0xF8, 0x4A, 0x12, 0x00, 0x1F, b'K', 0x00,
    ];
    world.start_inline_dialogue_with_prologue(body, 0, 5);
    world.dialog.inline.as_mut().unwrap().npc_slot = Some(4);
    let mut steps = Vec::new();
    for _ in 0..16 {
        world.clock.game_tick_fired = true;
        let before = world.npcs.headings[&4];
        world.step_inline_dialogue(false, false, false);
        world.tick_field_npc_motions();
        let by = (world.npcs.headings[&4] - before + 2048).rem_euclid(4096) - 2048;
        steps.push(by.abs());
    }
    // Retail's heading over the same turn: `128, 149, 186, 280`, then `31` a
    // frame.
    assert_eq!(steps[..5], [128, 149, 186, 280, 31]);
    assert!(
        steps[5..13].iter().all(|s| (31..=33).contains(s)),
        "{steps:?}"
    );
}

/// The player's node sits on the list walked before the placements', so his
/// face-at reads a compass-walking bind where it stood before this frame's
/// step: `town01`'s villager (flat `70`) walks up from `(2240, 3500)` to
/// `3496` on the frame the turn lands, and retail's heading is `1480`.
#[test]
fn the_players_turn_reads_a_walking_bind_before_its_step() {
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_field::inline_dialogue::TalkFaceRamp;
    use legaia_engine_vm::field::FieldCtx;
    let mut world = World::new();
    world.spawn_actor(0);
    world.player_actor_slot = Some(0);
    world.actors[0].move_state.world_x = 2368;
    world.actors[0].move_state.world_z = 3392;
    world.field_vm.channels = vec![FieldChannel {
        placement_index: 34,
        ctx: FieldCtx {
            script_id: 0x46,
            ..FieldCtx::default()
        },
        record_offset: 0,
        pc: 0,
        done: false,
        object_bind: false,
    }];
    world.npcs.positions.insert(34, (2240, 3496));
    let landed = |world: &mut World| {
        let mut ramp = TalkFaceRamp::from_acquire(&[0xCC, 0xF8, 0x85, 2, 0, 0x46], 0).unwrap();
        assert!(world.step_player_face_leg_by(&mut ramp, 2));
        i32::from(world.actors[0].move_state.render_26) & 0xFFF
    };
    // Engine headings are retail's plus a half turn.
    assert_eq!(landed(&mut world), 0x800 + 1468);
    let frame = world.clock.display_frames;
    world.npcs.glide_from.insert(34, (frame, 2240, 3500));
    assert_eq!(landed(&mut world), 0x800 + 1480);
}

/// A budgeted turn on the player (`B8 F8 85 0F`) advances the record for
/// every target (`0x801DEF00`): plain ops behind it run in the same frame,
/// and only an op aimed at the player waits for the leg to land
/// (`0x801DE90C..0x801DE944`). `doman` `P1[15]` seats its helpers behind
/// this turn.
#[test]
fn a_record_runs_on_under_a_player_turn_until_an_op_aimed_at_the_player() {
    let mut world = World::new();
    world.spawn_actor(0);
    world.player_actor_slot = Some(0);
    world.clock.game_tick_live = true;
    world.clock.frame_step = 2;
    world.clock.display_frame_step = 1;
    let body = vec![
        0xB8, 0xF8, 0x85, 0x0F, // turn the player over 15 vsyncs
        0x50, 0x20, // set a flag: plain, runs at once
        0xB8, 0xF8, 0x82, 0x00, // aimed at the player: waits
        0x50, 0x21, 0x1F, b'K', 0x00,
    ];
    world.start_inline_dialogue_with_prologue(body, 0, 10);
    world.dialog.inline.as_mut().unwrap().npc_slot = Some(4);
    world.clock.game_tick_fired = true;
    world.step_inline_dialogue(false, false, false);
    let id = world.dialog.inline.as_ref().unwrap();
    assert!(id.player_turn.is_some(), "the turn is in flight");
    assert_eq!(id.pc, 6, "the record stands on the op aimed at the player");
    let mut frames = 0;
    while world.dialog.inline.as_ref().unwrap().panel.is_none() {
        world.frame += 1;
        world.clock.game_tick_fired = true;
        world.step_inline_dialogue(false, false, false);
        frames += 1;
        assert!(frames < 40, "the box never opened");
    }
    // Eight visits of two vsyncs cover the budget; the next slice runs on.
    assert_eq!(frames, 8);
}

/// An op-`0x49` park that opens a screen under a held `0x24` box takes the
/// box down: the subsystem actor's installer `FUN_801F1278` rewinds the
/// pager from its idle `4` to `1` (`0x801F1434..0x801F144C`), and state `1`
/// draws nothing.
#[test]
fn a_park_opening_a_screen_takes_down_a_held_continuation_box() {
    let mut world = World::new();
    world.start_inline_dialogue(held_box_script(0x24));
    commit_first_option(&mut world);
    let held = world.dialog.inline.as_ref().unwrap().held_box.as_ref();
    assert_eq!(held.and_then(|h| h.pager_state()), Some(4));
    world.run_submode_installer();
    assert!(world.dialog.inline.as_ref().unwrap().held_box.is_none());
}

/// Any other continuation stores state `0` (a picker's default at
/// `0x801D9548`), which draws on the commit's own pager call and is followed
/// by the idle `1`, which draws nothing: the box lasts the commit frame only.
#[test]
fn a_picker_commit_on_a_teardown_continuation_draws_the_box_for_one_frame() {
    let mut world = World::new();
    world.start_inline_dialogue(held_box_script(0x25));
    commit_first_option(&mut world);
    let held = world.dialog.inline.as_ref().unwrap().held_box.as_ref();
    assert!(held.is_some_and(|h| !h.until_next_line));
    world.step_inline_dialogue(false, false, false);
    assert!(world.dialog.inline.as_ref().unwrap().held_box.is_none());
}

/// A branch whose first byte is its reply's line loads that line in the
/// commit's own call, behind the pager's draw: the frame shows the prompt's
/// box, not an empty one. `koin1`'s token counter closes its fourth option
/// this way, the box up on vsync `425` and the reply's first glyph on `428`.
#[test]
fn a_reply_reached_in_the_commits_own_call_leaves_the_prompt_box_up_for_the_frame() {
    let mut script = held_box_script(0x25);
    for at in [5, 7] {
        script[at] += 3; // past the branch's wait
    }
    let mut world = World::new();
    world.start_inline_dialogue(script);
    commit_first_option(&mut world);
    let id = world.dialog.inline.as_ref().unwrap();
    assert!(id.panel.as_ref().is_some_and(|p| p.page_bytes().is_empty()));
    let held = id.held_box.as_ref().expect("the prompt's box");
    assert_eq!(held.panel.page_bytes(), b"Hi");
    world.step_inline_dialogue(false, false, false);
    assert!(world.dialog.inline.as_ref().unwrap().held_box.is_none());
}

/// A frame the field does not run (a shop's menu-overlay session) makes no
/// pager call, so the hosts retire a one-frame box themselves; a `0x24` box
/// stays for the op-`0x49` installer.
#[test]
fn a_frame_without_a_pager_call_retires_only_the_one_frame_box() {
    let mut world = World::new();
    world.start_inline_dialogue(held_box_script(0x25));
    commit_first_option(&mut world);
    world.drop_press_frame_held_boxes();
    assert!(world.dialog.inline.as_ref().unwrap().held_box.is_none());

    let mut world = World::new();
    world.start_inline_dialogue(held_box_script(0x24));
    commit_first_option(&mut world);
    world.drop_press_frame_held_boxes();
    assert!(world.dialog.inline.as_ref().unwrap().held_box.is_some());
}

/// A talk that reaches a save point's `49 01` holds on the op until the
/// pause menu's close writes the Done, then takes it and ends on its `0x21`.
/// Ending the talk at the press left that Done for the next talk's op
/// `0x49` to read as its own (`town0c`: the Variety Store kid skipped his
/// shop after the save point).
#[test]
fn a_talk_on_a_save_point_press_holds_until_the_menu_closes_and_takes_the_done() {
    let mut world = World::new();
    world.mode = SceneMode::Field;
    world.start_inline_dialogue_with_prologue(vec![0x49, 0x01, 0x00, 0x21], 0, 4);
    world.step_inline_dialogue(false, false, false);
    assert!(world.scripted_menu_open_pending());
    world.note_scripted_menu_opened();
    for _ in 0..5 {
        world.step_inline_dialogue(false, false, false);
    }
    let id = world.dialog.inline.as_ref().unwrap();
    assert!(!id.done, "the talk holds on the press while the menu is up");
    assert_eq!(id.pc, 0);

    assert!(world.release_menu_entry_context_park());
    world.step_inline_dialogue(false, false, false);
    assert!(world.dialog.inline.as_ref().unwrap().done);
    assert!(
        !world.field_vm.submode_screen.done,
        "the talk took the Done: none is left for the next op 0x49"
    );
    assert_eq!(world.menu_entry_context_kind(), None);
}

#[test]
fn a_talkers_own_compass_walk_goes_on_under_the_box() {
    // `41 07 C1` with no target byte walks the talker itself (`tunnelc`
    // `P1[4]`, Xain's second stage): direction 7 is `+X -Z`, half a tile
    // over a 32-unit budget. A text lead is a plain byte and does not wait
    // for the talker's `0x400`, so the walk goes on under the box.
    let mut world = World {
        mode: legaia_engine_mode::mode::SceneMode::Field,
        ..World::default()
    };
    world.npcs.positions.insert(4, (3136, 3136));
    let body = vec![0x41, 0x07, 0xC1, 0x1F, b'X', 0x00];
    world.start_inline_dialogue_with_prologue(body, 0, 3);
    world.dialog.inline.as_mut().unwrap().npc_slot = Some(4);
    world.step_inline_dialogue(false, false, false);
    assert!(world.npcs.glide_legs.contains_key(&4), "the leg is armed");
    assert_eq!(run_inline_until_box(&mut world), b"X");
    assert!(world.npcs.glide_legs.contains_key(&4), "still walking");
    for _ in 0..40 {
        world.tick_field_npc_motions();
    }
    assert_eq!(world.npcs.positions.get(&4), Some(&(3200, 3072)));
}

#[test]
fn a_talks_cross_context_compass_walks_move_their_target_in_turn() {
    // `C1 3B 02 46` then `C1 3B 02 41` (`town0c` `P1[21]`): each walks
    // placement `0x3B` along `-X` (6 then 1 half-tiles); the record runs on
    // past the first, and the second waits at its PC until the first lands.
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;
    let mut world = World {
        mode: legaia_engine_mode::mode::SceneMode::Field,
        ..World::default()
    };
    world.field_vm.channels = vec![FieldChannel {
        placement_index: 23,
        ctx: FieldCtx {
            script_id: 0x3B,
            ..FieldCtx::default()
        },
        record_offset: 0,
        pc: 0,
        done: false,
        object_bind: false,
    }];
    world.npcs.positions.insert(23, (2752, 2752));
    let body = vec![
        0xC1, 0x3B, 0x02, 0x46, 0xC1, 0x3B, 0x02, 0x41, 0x1F, b'B', 0x00,
    ];
    world.start_inline_dialogue_with_prologue(body, 0, 8);
    world.step_inline_dialogue(false, false, false);
    assert!(
        world.npcs.glide_legs.contains_key(&23),
        "the first leg is armed"
    );
    assert_eq!(
        world.dialog.inline.as_ref().unwrap().pc,
        4,
        "held on the second"
    );
    for _ in 0..80 {
        world.tick_field_npc_motions();
    }
    assert_eq!(world.npcs.positions.get(&23), Some(&(2368, 2752)));
    world.step_inline_dialogue(false, false, false);
    for _ in 0..80 {
        world.tick_field_npc_motions();
    }
    assert_eq!(world.npcs.positions.get(&23), Some(&(2304, 2752)));
    assert_eq!(run_inline_until_box(&mut world), b"B");
}

#[test]
fn a_talks_second_turn_on_a_placement_waits_for_the_first() {
    // `B8 26 00 3A`, `4A 02 00`, `B8 26 04 3A` (`town0b` `P1[55]+0x267`):
    // the dispatcher prologue returns a cross-context op aimed at a halted
    // actor at its own PC, so each turn plays its whole budget before the
    // next one is taken. Retail spends 60 vsyncs on each pair; a second
    // `B8` that replaced the leg in flight ran the whole stretch in frames.
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;
    let mut world = World {
        mode: legaia_engine_mode::mode::SceneMode::Field,
        ..World::default()
    };
    world.field_vm.channels = vec![FieldChannel {
        placement_index: 23,
        ctx: FieldCtx {
            script_id: 0x26,
            ..FieldCtx::default()
        },
        record_offset: 0,
        pc: 0,
        done: false,
        object_bind: false,
    }];
    world.npcs.positions.insert(23, (2752, 2752));
    world.clock.game_tick_live = true;
    world.clock.frame_step = 2;
    world.clock.display_frame_step = 1;
    let body = vec![
        0xB8, 0x26, 0x00, 0x3A, 0x4A, 0x02, 0x00, 0xB8, 0x26, 0x04, 0x3A, 0x1F, b'T', 0x00,
    ];
    world.start_inline_dialogue_with_prologue(body, 0, 11);
    let first = |w: &World| w.npcs.rotate_legs.get(&23).map(|l| l.program[1]);
    world.clock.game_tick_fired = true;
    world.step_inline_dialogue(false, false, false);
    assert_eq!(first(&world), Some(0x00), "the first turn is armed");
    // The wait runs out and the second turn holds at its own PC.
    for _ in 0..4 {
        world.clock.game_tick_fired = true;
        world.step_inline_dialogue(false, false, false);
    }
    assert_eq!(
        world.dialog.inline.as_ref().unwrap().pc,
        7,
        "held at the second B8"
    );
    assert_eq!(first(&world), Some(0x00), "not replaced while it plays");
    let mut guard = 0;
    while world.npcs.rotate_legs.contains_key(&23) {
        world.clock.game_tick_fired = true;
        world.tick_field_npc_motions();
        guard += 1;
        assert!(guard < 200, "the turn lands");
    }
    // The record holds through the landing frame.
    world.frame += 1;
    world.clock.game_tick_fired = true;
    world.step_inline_dialogue(false, false, false);
    assert_eq!(
        first(&world),
        Some(0x04),
        "the second turn takes over once the first has landed"
    );
}

/// A talk proxy raises its speaker's run bit on the touch's frame. A speaker
/// spawned ahead of the proxy has had that frame's visit, so its record
/// starts on the next game frame; one behind it starts at once
/// (`FUN_8002519C`).
#[test]
fn a_speaker_ahead_of_its_talk_proxy_starts_a_game_frame_later() {
    let start_frame = |proxy: u8| {
        let mut world = World::new();
        world.clock.game_tick_live = true;
        world.clock.frame_step = 2;
        world.clock.display_frame_step = 1;
        world.clock.game_tick_fired = true;
        world.toggles.use_vm_dialogue = true;
        world.frame = 10;
        world.npcs.talk_proxies.insert(proxy, (5, (64, 64)));
        world.dialog.current = Some(DialogRequest {
            text_id: 0,
            inline: vec![0x1F, b'H', 0x00],
            world_x: 0,
            world_z: 0,
            depth_id: 0,
        });
        world.note_talk_hand_off(5, (64, 64));
        while world.dialog.inline.is_none() && world.frame < 20 {
            world.drive_inline_dialogue();
            if world.dialog.inline.is_none() {
                world.frame += 1;
                world.clock.game_tick_fired = world.frame.is_multiple_of(2);
            }
        }
        world.frame
    };
    assert_eq!(start_frame(7), 12, "the speaker's visit had passed");
    assert_eq!(start_frame(3), 10, "the speaker's visit was still to come");
}

/// A proxy whose section seats its speaker (`A3`) puts it at the list's tail
/// (`FUN_801D81E0`), so the walk reaches it on the touch's frame, behind the
/// streams between the two: `jiji`'s flats `14`, `15` and `13`.
#[test]
fn the_streams_between_a_proxy_and_its_relinked_speaker_run_on_the_touch() {
    let mut world = World::new();
    world.clock.game_tick_live = true;
    world.npcs.talk_proxies.insert(3, (2, (64, 64)));
    for slot in [1, 4, 5] {
        world.npcs.ambient.insert(
            slot,
            crate::world::FieldNpcAmbient {
                defers: false,
                walks: true,
                variants: Vec::new(),
                live: None,
                vm: legaia_engine_motion_vm::ambient_motion::AmbientMotion::new(u32::from(slot), 0),
            },
        );
    }
    world.note_talk_hand_off(2, (64, 64));
    assert!(world.npcs.talk_handed_at.is_some() && world.npcs.talk_passed_at.is_none());
    world.npcs.tail_relinks.push(2);
    world.note_talk_hand_off(2, (64, 64));
    assert!(world.npcs.talk_handed_at.is_none());
    let (_, between) = world
        .npcs
        .talk_passed_at
        .clone()
        .expect("the speaker is behind");
    assert_eq!(between.into_iter().collect::<Vec<_>>(), vec![4, 5]);
}

/// `tunnelc` `P1[4]`'s shape (`CC F8 85 0C 00 0C`, then an op naming the
/// talker): the acquire of the player raises the caller's halt beside the
/// player's, so an op aimed at the talker waits for the player's turn, and
/// one aimed at nobody runs on.
#[test]
fn an_op_on_the_talker_waits_for_the_players_turn() {
    use legaia_engine_field::field_channels::FieldChannel;
    use legaia_engine_vm::field::FieldCtx;
    let frames_to_box = |op: &[u8]| {
        let mut world = World::new();
        world.spawn_actor(0);
        world.player_actor_slot = Some(0);
        world.actors[0].move_state.world_x = 2368;
        world.actors[0].move_state.world_z = 2496;
        world.field_vm.channels = vec![FieldChannel {
            placement_index: 4,
            ctx: FieldCtx {
                script_id: 0x0C,
                ..FieldCtx::default()
            },
            record_offset: 0,
            pc: 0,
            done: false,
            object_bind: false,
        }];
        world.npcs.positions.insert(4, (3136, 3136));
        world.clock.game_tick_live = true;
        world.clock.frame_step = 2;
        world.clock.display_frame_step = 1;
        let mut body = vec![0xCC, 0xF8, 0x85, 0x0C, 0x00, 0x0C];
        body.extend_from_slice(op);
        body.extend_from_slice(&[0x1F, b'K', 0x00]);
        world.start_inline_dialogue_with_prologue(body, 0, 6);
        world.dialog.inline.as_mut().unwrap().npc_slot = Some(4);
        for frame in 0..40 {
            world.clock.game_tick_fired = true;
            world.step_inline_dialogue(false, false, false);
            world.frame += 1;
            if world.dialog.inline.as_ref().unwrap().panel.is_some() {
                return frame;
            }
        }
        panic!("no box");
    };
    assert_eq!(frames_to_box(&[0x25]), 0, "a plain op runs on");
    // Six visits spend the budget; the landing's own pass still holds.
    assert_eq!(frames_to_box(&[0xAC, 0x0C, 0x07]), 6);
}

/// Every press the pager takes stores the `0x20` text-touch hold, the page
/// turn in the middle of a text as well as the press that closes it
/// (`FUN_80039B7C`, `0x80039C78..0x80039C88`).
#[test]
fn a_page_turn_restarts_the_touch_hold() {
    use legaia_engine_field::dialog_state::TEXT_TOUCH_HOLD;
    let mut world = World::new();
    let mut text = Vec::new();
    for page in 0..3u8 {
        text.extend_from_slice(&[0x1F, b'a' + page, 0x00, 0x24]);
    }
    text.extend_from_slice(&[0x1F, b'z', 0x00]);
    world.start_inline_dialogue(text);
    let mut turns = 0;
    for _ in 0..400 {
        if world.dialog.inline.is_none() {
            break;
        }
        let press = prompt_waits(&world);
        world.dialog.touch_hold = 0;
        world.step_inline_dialogue(press, false, false);
        if press {
            assert_eq!(world.dialog.touch_hold, TEXT_TOUCH_HOLD);
            turns += u32::from(
                world
                    .dialog
                    .inline
                    .as_ref()
                    .is_some_and(|d| d.panel.is_some()),
            );
        }
    }
    assert!(turns > 0, "the text never turned a page");
}

/// The press that opens a picker turns no page: retail's hold stays down
/// until the answer (`zeto_defeat`, pager state `0x11`).
#[test]
fn a_press_that_opens_a_picker_leaves_the_touch_hold() {
    let mut world = World::new();
    world.start_inline_dialogue(held_box_script(0x24));
    for _ in 0..200 {
        let press = prompt_waits(&world);
        world.dialog.touch_hold = 0;
        world.step_inline_dialogue(press, false, false);
        if press {
            assert!(world.dialog.inline.as_ref().unwrap().menu_active());
            assert_eq!(world.dialog.touch_hold, 0);
            return;
        }
    }
    panic!("the prompt never waited");
}

/// A placed prop's record runs its own copy of the pager
/// (`World::step_prop_interaction`), under the same rule: the press that opens
/// a picker leaves the touch hold where it is.
#[test]
fn a_props_press_that_opens_a_picker_leaves_the_touch_hold() {
    use legaia_engine_system::input::PadButton;
    let mut world = World::new();
    world.start_inline_dialogue(held_box_script(0x24));
    world.dialog.inline.as_mut().unwrap().prop_anchor = Some((1, 1));
    for _ in 0..200 {
        let press = prompt_waits(&world);
        world.dialog.touch_hold = 0;
        world.set_pad(if press { PadButton::Cross.mask() } else { 0 });
        world.step_prop_interaction();
        if press {
            assert!(world.dialog.inline.as_ref().unwrap().menu_active());
            assert_eq!(world.dialog.touch_hold, 0);
            return;
        }
    }
    panic!("the prompt never waited");
}

/// A walk a prop's record armed on the player steps on the game's passes:
/// between two of them the player stands and the walk's timeout does not run.
#[test]
fn a_props_player_walk_holds_between_game_passes() {
    use legaia_engine_field::inline_dialogue::PropPlayerWalk;
    let mut world = World::new();
    world.spawn_actor(0);
    world.player_actor_slot = Some(0);
    // The record parks on a long wait behind the walk.
    world.start_inline_dialogue(vec![0x4A, 0xFF, 0x7F]);
    let run = world.dialog.inline.as_mut().unwrap();
    run.prop_anchor = Some((1, 1));
    run.player_walk = Some(PropPlayerWalk {
        target: (1024, 0),
        speed: 8,
        approach: 0x33,
        frames: 0,
    });
    world.clock.game_tick_live = true;
    world.clock.frame_step = 2;
    let at = |w: &World| {
        (
            w.actors[0].move_state.world_x,
            w.dialog
                .inline
                .as_ref()
                .unwrap()
                .player_walk
                .unwrap()
                .frames,
        )
    };
    let start = at(&world);
    world.clock.game_tick_fired = false;
    for _ in 0..5 {
        world.step_prop_interaction();
        assert_eq!(at(&world), start, "no pass, no step");
    }
    world.clock.game_tick_fired = true;
    world.step_prop_interaction();
    let (x, frames) = at(&world);
    assert_eq!(frames, 1);
    assert!(x > start.0, "the pass walks the player on");
}
