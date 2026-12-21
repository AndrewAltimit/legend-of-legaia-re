//! The sparring tutorial firing inside a live player-driven battle: the
//! `CommandPhase -> ctx[+0x06]` bridge, the box queue, the wrong-lesson rewind,
//! and the lesson walk.
//!
//! Uses a **synthetic** prompt corpus - the real strings are Sony bytes read off
//! the user's disc at runtime. `battle_tutorial_disc.rs` is the disc-gated half
//! that checks the real text resolves.

use super::*;
use legaia_engine_mode::mode::SceneMode;

use legaia_engine_battle::battle_tutorial::{BattleTutorialScript, TutorialLesson, msg};
use legaia_engine_battle_menus::battle_flow::{ActiveTutorialBox, BattleFlowState};
use legaia_engine_battle_menus::battle_input::{BattleCommandSession, CommandPhase};

/// A stand-in overlay blob: every message VA the machine can emit gets a short
/// ASCII marker naming its own address, so a queued box is traceable back to the
/// hook that produced it without shipping any retail text.
fn synthetic_script() -> BattleTutorialScript {
    let base = legaia_engine_battle::battle_tutorial::OVERLAY_967_BASE_VA;
    let mut ids: Vec<u32> = BattleTutorialScript::MESSAGE_IDS.to_vec();
    ids.push(msg::ENTER_HIGH_LOW_HIGH);
    ids.push(msg::WRONG_COMMANDS);
    ids.push(msg::PRACTICE_OVER);
    let span = ids.iter().map(|v| v - base).max().unwrap() as usize + 16;
    let mut bytes = vec![0u8; span];
    for va in ids {
        let off = (va - base) as usize;
        let marker = format!("m{va:08X}");
        bytes[off..off + marker.len()].copy_from_slice(marker.as_bytes());
    }
    BattleTutorialScript::from_overlay(&bytes, base)
}

fn marker(va: u32) -> String {
    format!("m{va:08X}")
}

fn tutorial_battle_world() -> World {
    let mut world = World::new();
    world.toggles.live_gameplay_loop = true;
    world.battle.player_driven = true;
    world.battle.prime_battle_tutorial(synthetic_script());
    world.enter_battle(3, 2);
    for i in 0..5 {
        world.actors[i].battle.hp = 100;
        world.actors[i].battle.max_hp = 100;
    }
    world
}

/// Texts of the prompts the hook has put up: the standing key-`1` and
/// key-`2` prompts, then an emission still waiting on its state's glide,
/// then the box queue (caption, banner).
fn queued(world: &World) -> Vec<String> {
    let b = &world.battle;
    b.tutorial_standing
        .iter()
        .chain(b.tutorial_standing_wait.iter())
        .chain(b.tutorial_boxes_due.iter())
        .chain(b.tutorial_boxes.iter())
        .map(|b| b.text.clone())
        .collect()
}

/// Forget every prompt on screen, as a test's "dismiss" between hooks.
fn clear_prompts(world: &mut World) {
    world.battle.clear_tutorial_standing();
    world.battle.tutorial_boxes.clear();
}

#[test]
fn priming_arms_the_machine_at_battle_entry() {
    let world = tutorial_battle_world();
    assert!(world.battle.tutorial.is_some(), "tutorial armed");
    assert_eq!(
        world.battle.battle_tutorial_lesson(),
        Some(TutorialLesson::Attacks)
    );
    assert_eq!(world.battle.flow, BattleFlowState::Idle);
    // A battle entered without priming stays clean.
    let mut plain = World::new();
    plain.enter_battle(3, 2);
    assert!(plain.battle.tutorial.is_none());
}

/// Retail's own condition - the one-shot system-flag arm the entity SM's
/// battle-entry tail tests and clears (`FUN_801DA51C`,
/// `0x801DA698..0x801DA6B0`) - drives the machine with no host priming at all.
///
/// This is the shared model both hosts sit on: the native window and the
/// browser play page each reach it through `World::enter_battle` and neither
/// needs to know the tutorial exists.
#[test]
fn the_disc_arm_flag_runs_the_tutorial_for_exactly_one_battle() {
    use legaia_engine_battle::battle_tutorial::TUTORIAL_ARM_FLAG;

    let mut world = World::new();
    world.battle.set_battle_tutorial_script(synthetic_script());

    // Baseline: the corpus alone arms nothing. Having the text is not the
    // condition, which is the confusion the old host gate encoded.
    world.enter_battle(3, 2);
    assert!(
        world.battle.tutorial.is_none(),
        "an unarmed battle must not run the tutorial"
    );

    // The field VM raising the flag is the whole trigger (town01's Tetsu
    // record does it with `50 19`, two ops before its battle-entry op).
    world.system_flag_set(TUTORIAL_ARM_FLAG);
    world.enter_battle(3, 2);
    assert!(
        world.battle.tutorial.is_some(),
        "the disc arm must run the tutorial in the very next battle"
    );
    assert_eq!(
        world.battle.battle_tutorial_lesson(),
        Some(TutorialLesson::Attacks)
    );
    assert!(
        !world.system_flag_test(TUTORIAL_ARM_FLAG),
        "battle entry must CONSUME the arm (retail clears it in the same breath)"
    );

    // ...and only that battle. A second fight is an ordinary one.
    world.enter_battle(3, 2);
    assert!(
        world.battle.tutorial.is_none(),
        "the arm is one-shot; the fight after the spar is ordinary"
    );
}

/// The same tail's flag writes past the stage-id pair (`FUN_801DA51C`,
/// `0x801DA6C4..0x801DA6EC`): under the report arm every entry raises flags
/// `0` and `3`, and every entry lowers `0x35`, armed or not.
#[test]
fn battle_entry_raises_the_report_flags_only_under_their_arm() {
    use legaia_engine_battle::battle_tutorial::{
        BATTLE_ENTRY_CLEARED_FLAG, BATTLE_REPORT_ARM_FLAG, BATTLE_REPORT_FLAG,
    };

    let mut world = World::new();
    world.system_flag_set(BATTLE_ENTRY_CLEARED_FLAG);
    world.enter_battle(3, 2);
    assert!(
        !world.system_flag_test(BATTLE_REPORT_FLAG) && !world.system_flag_test(0),
        "an unarmed entry reports nothing"
    );
    assert!(
        !world.system_flag_test(BATTLE_ENTRY_CLEARED_FLAG),
        "0x35 is lowered on every entry"
    );

    world.system_flag_set(BATTLE_REPORT_ARM_FLAG);
    world.enter_battle(3, 2);
    assert!(world.system_flag_test(BATTLE_REPORT_FLAG));
    assert!(world.system_flag_test(0));
    assert!(
        world.system_flag_test(BATTLE_REPORT_ARM_FLAG),
        "the arm is a mode, not a one-shot: the tail only tests it"
    );
}

/// A forced (debug) tutorial still consumes a raised arm, so it cannot leave
/// the flag behind to fire a second time on the next fight.
#[test]
fn a_forced_tutorial_consumes_the_disc_arm_too() {
    use legaia_engine_battle::battle_tutorial::TUTORIAL_ARM_FLAG;

    let mut world = World::new();
    world.battle.prime_battle_tutorial(synthetic_script());
    world.system_flag_set(TUTORIAL_ARM_FLAG);
    world.enter_battle(3, 2);
    assert!(world.battle.tutorial.is_some());
    assert!(!world.system_flag_test(TUTORIAL_ARM_FLAG), "arm consumed");
    world.enter_battle(3, 2);
    assert!(
        world.battle.tutorial.is_none(),
        "neither the force nor the arm may survive into the next battle"
    );
}

/// The stage-id resolver is the retail arithmetic, not a boolean rename: the
/// unarmed value is the "no stage overlay" id `0`, and the armed one is the
/// id `overlay_loader::battle_stage_overlay_entry` maps to PROT 0967.
#[test]
fn the_stage_id_resolver_matches_the_overlay_dispatch() {
    use legaia_engine_battle::battle_tutorial::{TUTORIAL_STAGE_ID, stage_id_at_battle_entry};

    assert_eq!(stage_id_at_battle_entry(false), 0);
    assert_eq!(stage_id_at_battle_entry(true), TUTORIAL_STAGE_ID);
    assert_eq!(
        legaia_engine_scene::overlay_loader::battle_stage_overlay_entry(stage_id_at_battle_entry(
            false
        )),
        None,
        "stage id 0 pages no overlay"
    );
    assert_eq!(
        legaia_engine_scene::overlay_loader::battle_stage_overlay_entry(stage_id_at_battle_entry(
            true
        )),
        Some(legaia_engine_battle::battle_tutorial::OVERLAY_967_PROT_INDEX),
        "the armed stage id must resolve to the prompt overlay's PROT entry"
    );
}

#[test]
fn opening_a_turn_raises_the_turn_prompt_and_queues_the_lesson_intro() {
    let mut world = tutorial_battle_world();
    world.open_battle_command(0);
    assert_eq!(world.battle.flow, BattleFlowState::TurnPrompt);
    // Retail state 30 / lesson 0: the intro plus the first-visit directional
    // explainer.
    assert_eq!(
        queued(&world),
        vec![marker(msg::LESSON0_INTRO), marker(msg::HOWTO_DIRECTIONAL)]
    );
    // Neither holds the battle: a 967 prompt is a standing text actor.
    assert!(!world.battle.battle_tutorial_box_up());
}

/// Take `Begin` on the round prompt - retail's `0x1E -> 0x28` (the confirm arm
/// at `0x801D108C`). A turn opens on the prompt, not on the ring, so the ring's
/// hooks are one press away rather than one tick away.
fn take_begin(world: &mut World) {
    world.set_pad(0);
    world.set_pad(legaia_engine_system::input::PadButton::Cross.mask());
    world.tick_battle_command();
    world.set_pad(0);
}

#[test]
fn the_command_menu_raises_the_category_prompt_after_begin_is_taken() {
    let mut world = tutorial_battle_world();
    world.open_battle_command(0);
    // Drain the two intro boxes (the second waits for input).
    clear_prompts(&mut world);
    // The turn opens on `Begin | Run`; the ring is behind it.
    assert_eq!(world.battle.flow, BattleFlowState::TurnPrompt);
    take_begin(&mut world);
    assert_eq!(world.battle.flow, BattleFlowState::CategoryMenu);
    // Lesson 0 names [Attack] as the category to pick.
    assert_eq!(queued(&world), vec![marker(msg::PICK_ATTACK)]);
}

#[test]
fn a_hook_fires_once_per_entry_into_its_flow_state() {
    let mut world = tutorial_battle_world();
    world.open_battle_command(0);
    clear_prompts(&mut world);
    take_begin(&mut world);
    assert_eq!(queued(&world).len(), 1);
    clear_prompts(&mut world);
    // Still in the category menu: the one-shot latch swallows the re-dispatch.
    world.tick_battle_command();
    assert!(
        queued(&world).is_empty(),
        "latched - no second emission: {:?} flow {:?}",
        queued(&world),
        world.battle.flow
    );
}

#[test]
fn picking_the_item_window_during_the_attack_lesson_rewinds() {
    let mut world = tutorial_battle_world();
    world.open_battle_command(0);
    clear_prompts(&mut world);
    world.battle.command = Some(BattleCommandSession {
        actor: 0,
        party_slot: 0,
        no_escape: false,
        phase: CommandPhase::OpenItemMenu,
    });
    world.tick_battle_command();
    // The window opens as in retail, and the refusal is due over it.
    assert!(world.battle.item_menu.is_some(), "the refused window opens");
    assert_eq!(queued(&world), vec![marker(msg::WRONG_ATTACKS)]);
    assert!(world.battle.tutorial_rewind_due, "and is backed out of");
}

#[test]
fn the_item_window_is_allowed_once_the_item_lesson_is_running() {
    let mut world = tutorial_battle_world();
    world.battle.tutorial.as_mut().unwrap().lesson = TutorialLesson::Items.raw();
    world.open_battle_command(0);
    clear_prompts(&mut world);
    world.battle.command = Some(BattleCommandSession {
        actor: 0,
        party_slot: 0,
        no_escape: false,
        phase: CommandPhase::OpenItemMenu,
    });
    world.tick_battle_command();
    assert!(world.battle.item_menu.is_some(), "item window opens");
    assert_eq!(
        queued(&world),
        vec![marker(msg::SELECT_ITEM), marker(msg::ITEM_WINDOW_EXPLAIN)]
    );
}

/// A hardcore ironman run refuses battle items, but not the sparring
/// tutorial's Item lesson: the lesson rewinds on every other pick, so a
/// refused chip held the spar on it for good.
#[test]
fn hardcore_leaves_the_item_lesson_its_window() {
    use legaia_engine_run_rules::rules::Ironman;
    let mut world = tutorial_battle_world();
    world.run_rules.rules.ironman = Some(Ironman { hardcore: true });
    assert!(!world.run_battle_items_allowed());
    world.battle.tutorial.as_mut().unwrap().lesson = TutorialLesson::Items.raw();
    world.open_battle_command(0);
    clear_prompts(&mut world);
    world.battle.command = Some(BattleCommandSession {
        actor: 0,
        party_slot: 0,
        no_escape: false,
        phase: CommandPhase::OpenItemMenu,
    });
    world.tick_battle_command();
    assert!(world.battle.item_menu.is_some(), "item window opens");
}

#[test]
fn run_is_rejected_for_the_whole_sparring_fight() {
    let mut world = tutorial_battle_world();
    for lesson in [
        TutorialLesson::Attacks,
        TutorialLesson::Items,
        TutorialLesson::Spirit,
        TutorialLesson::HyperArts,
    ] {
        let mut world = std::mem::replace(&mut world, tutorial_battle_world());
        world.battle.tutorial.as_mut().unwrap().lesson = lesson.raw();
        world.open_battle_command(0);
        clear_prompts(&mut world);
        world.battle.command = Some(BattleCommandSession {
            actor: 0,
            party_slot: 0,
            no_escape: false,
            phase: CommandPhase::RunAway,
        });
        world.tick_battle_command();
        assert_eq!(
            queued(&world),
            vec![marker(msg::NO_RUNNING)],
            "lesson {lesson:?} should refuse to flee"
        );
        assert!(world.battle.command.is_some(), "back at the command menu");
    }
}

#[test]
fn committing_the_taught_category_is_accepted_and_advances_the_lesson() {
    let mut world = tutorial_battle_world();
    world.open_battle_command(0);
    clear_prompts(&mut world);
    // Attack confirmed on a monster - retail category 3, which lesson 0 teaches.
    world.battle.command = Some(BattleCommandSession {
        actor: 0,
        party_slot: 0,
        no_escape: false,
        phase: CommandPhase::Confirmed {
            command: legaia_engine_battle_menus::battle_input::BattleCommand::Attack,
            target_row: legaia_engine_battle::target_picker::CursorRow::Enemy,
            target_slot: 0,
        },
    });
    world.tick_battle_command();
    // The next seated member's ring (three are seated here), whose flow
    // edge the commit records on its own pass: the ring's step drains the
    // list and its prompt replaces the commit's before either registers.
    assert_eq!(queued(&world), vec![marker(msg::PICK_ATTACK)]);
    // The strike commits and the ring walks on to the next member that owes
    // a command, so slot 0's session is gone.
    assert!(
        world.battle.command.as_ref().is_none_or(|s| s.actor != 0),
        "the strike commits"
    );
    assert!(world.battle.tutorial.as_ref().unwrap().pending_advance);

    // The bump lands at the next turn start, so lesson 1's intro is what the
    // following turn opens with.
    clear_prompts(&mut world);
    world.battle.flow = BattleFlowState::Idle;
    world.open_battle_command(0);
    assert_eq!(
        world.battle.battle_tutorial_lesson(),
        Some(TutorialLesson::Items)
    );
    assert_eq!(queued(&world), vec![marker(msg::LESSON1_INTRO)]);
}

/// Press `button` for one arts-entry frame, then release.
fn arts_press(world: &mut World, button: legaia_engine_system::input::PadButton) {
    world.set_pad(0);
    world.set_pad(button.mask());
    world.tick_battle_arts_input();
    world.set_pad(0);
}

/// The hyper-arts lesson's arts entry, opened as the `Command` chip opens it.
fn drill_world() -> World {
    let mut world = tutorial_battle_world();
    world.battle.tutorial.as_mut().unwrap().lesson = TutorialLesson::HyperArts.raw();
    world.open_battle_command(0);
    world.battle.command = Some(BattleCommandSession {
        actor: 0,
        party_slot: 0,
        no_escape: false,
        phase: CommandPhase::OpenArtsMenu,
    });
    world.tick_battle_command();
    assert!(world.battle.arts_input.is_some(), "the arts entry opens");
    assert_eq!(world.battle.flow, BattleFlowState::ArtsCommandEntry);
    assert!(queued(&world).contains(&marker(msg::ENTER_HIGH_LOW_HIGH)));
    clear_prompts(&mut world);
    world
}

/// The user-reported spar defect: the Somersault (`Up Down Up`, the
/// `[High] [Low] [High]` drill) entered through the arts entry never met the
/// `90` drill check or the `110` validator, so the last lesson was never
/// accepted and the fight ran on.
#[test]
fn the_somersault_entry_passes_the_drill_and_commits_the_last_lesson() {
    use legaia_engine_system::input::PadButton;
    let mut world = drill_world();
    for b in [PadButton::Up, PadButton::Down, PadButton::Up] {
        arts_press(&mut world, b);
    }
    // The third arrow spends the gauge, and the next pass with no direction
    // ends the entry: `0x50 -> 0x5A`, the drill check.
    world.tick_battle_arts_input();
    assert_eq!(world.battle.flow, BattleFlowState::TargetSelect);
    assert_eq!(
        queued(&world),
        vec![marker(msg::SELECT_TARGET), marker(msg::TARGET_EXPLAIN)],
        "the drill is accepted"
    );
    assert_eq!(
        world
            .battle
            .tutorial
            .as_ref()
            .unwrap()
            .inputs
            .command_buffer[..3],
        [0x0F, 0x0E, 0x0F],
        "the hook sees the gauge's swing bytes"
    );
    clear_prompts(&mut world);
    // The entry ends on the target cursor (retail's `0x5A`): the confirm
    // commits on the lone target.
    arts_press(&mut world, PadButton::Cross);
    assert!(world.battle.arts_input.is_none(), "the art commits");
    // The next seated member's ring's prompt replaces the commit's.
    assert_eq!(queued(&world), vec![marker(msg::PICK_ATTACK)]);
    assert!(world.battle.tutorial.as_ref().unwrap().pending_advance);
}

/// Issue #548: with the port's saved-chain Arts list switched on (a native
/// launcher switch, off on the page), the drill lesson's `Arts` opened the list
/// instead of the entry. The list had no row to confirm and never reaches the
/// drill check, so the `[High] [Low] [High]` lesson could not be passed and the
/// sparring fight softlocked. The tutorial always opens the entry.
#[test]
fn the_saved_arts_list_never_stands_in_for_the_drill_entry() {
    let mut world = tutorial_battle_world();
    world.toggles.arts_saved_list = true;
    world.battle.tutorial.as_mut().unwrap().lesson = TutorialLesson::HyperArts.raw();
    world.open_battle_command(0);
    world.battle.command = Some(BattleCommandSession {
        actor: 0,
        party_slot: 0,
        no_escape: false,
        phase: CommandPhase::OpenArtsMenu,
    });
    world.tick_battle_command();
    assert!(world.battle.arts_menu.is_none(), "no saved-chain list");
    assert!(world.battle.arts_input.is_some(), "the arts entry opens");
    assert!(world.arts_input_view().is_some(), "the command bar is up");
    assert_eq!(world.battle.flow, BattleFlowState::ArtsCommandEntry);
}

/// Outside the tutorial too, an empty saved-chain list opens the entry: a list
/// with no row has nothing to confirm, so it could only be backed out of.
#[test]
fn an_empty_saved_arts_list_opens_the_entry() {
    let mut world = World::new();
    world.toggles.live_gameplay_loop = true;
    world.toggles.arts_saved_list = true;
    world.battle.player_driven = true;
    world.enter_battle(3, 2);
    for i in 0..5 {
        world.actors[i].battle.hp = 100;
        world.actors[i].battle.max_hp = 100;
    }
    assert!(world.battle.tutorial.is_none());
    assert!(world.build_battle_arts_rows(0).is_empty());
    world.open_battle_command(0);
    world.battle.command = Some(BattleCommandSession {
        actor: 0,
        party_slot: 0,
        no_escape: false,
        phase: CommandPhase::OpenArtsMenu,
    });
    world.tick_battle_command();
    assert!(world.battle.arts_menu.is_none());
    assert!(world.battle.arts_input.is_some());
}

#[test]
fn a_wrong_drill_string_is_refused_over_the_entrys_cursor() {
    use legaia_engine_system::input::PadButton;
    let mut world = drill_world();
    for b in [PadButton::Down, PadButton::Down, PadButton::Down] {
        arts_press(&mut world, b);
    }
    arts_press(&mut world, PadButton::Cross);
    assert_eq!(queued(&world), vec![marker(msg::WRONG_COMMANDS)]);
    assert!(world.battle.arts_input.is_some(), "the cursor stays up");
    assert!(world.battle.tutorial_rewind_due, "and is backed out of");
    assert!(!world.battle.tutorial.as_ref().unwrap().pending_advance);
}

#[test]
fn the_drill_matches_one_leading_arrow() {
    use legaia_engine_system::input::PadButton;
    let mut world = drill_world();
    // Four arrows at the favoured cost need more than the default pool.
    let entry = world.battle.arts_input.as_mut().unwrap();
    entry.pool = 200;
    entry.pool_max = 200;
    for b in [
        PadButton::Left,
        PadButton::Up,
        PadButton::Down,
        PadButton::Up,
    ] {
        arts_press(&mut world, b);
    }
    arts_press(&mut world, PadButton::Cross);
    assert_eq!(
        queued(&world),
        vec![marker(msg::SELECT_TARGET), marker(msg::TARGET_EXPLAIN)]
    );
}

/// `ctx[+0x266]` is seat 0's Auto flag: an Auto attack in the drill lesson
/// is the wrong-lesson rewind at the target cursor (`0x801F6F98`).
#[test]
fn an_auto_attack_in_the_drill_lesson_rewinds() {
    use legaia_engine_battle_menus::battle_input::BattleCommand;
    let mut world = tutorial_battle_world();
    world.battle.tutorial.as_mut().unwrap().lesson = TutorialLesson::HyperArts.raw();
    world.open_battle_command(0);
    clear_prompts(&mut world);
    world.battle.command = Some(BattleCommandSession {
        actor: 0,
        party_slot: 0,
        no_escape: false,
        phase: CommandPhase::AttackMode { cursor: 0 },
    });
    world.set_pad(0);
    world.set_pad(legaia_engine_system::input::PadButton::Left.mask());
    world.tick_battle_command();
    world.set_pad(0);
    assert_eq!(queued(&world), vec![marker(msg::WRONG_HYPER_ARTS)]);
    assert!(matches!(
        world.battle.command.as_ref().map(|c| &c.phase),
        Some(CommandPhase::Targeting {
            command: BattleCommand::Attack,
            ..
        })
    ));
    assert!(
        world.battle.tutorial_rewind_due,
        "the target cursor is backed out of"
    );
}

/// A 967 prompt holds nothing: retail registers both kinds as widget kind
/// `0x0D`, which the list walker `FUN_80031D00` draws and never waits on,
/// and `s5_tetsu_battle` takes `Begin` on a single Left press with the
/// lesson intro and its dark explainer standing (`0x1E -> 0x28`, no Cross).
#[test]
fn a_prompt_holds_nothing_and_the_menu_reads_the_pad_under_it() {
    use legaia_engine_system::input::PadButton;
    let mut world = tutorial_battle_world();
    world.open_battle_command(0);
    world.battle.register_due_tutorial_boxes();
    assert!(
        !world.battle.battle_tutorial_box_up(),
        "no prompt parks the loop"
    );
    assert!(world.battle.tutorial_standing.is_some());
    assert!(world.battle.tutorial_standing_wait.is_some());
    // Begin, by direction, straight through the standing pair.
    world.set_pad(0);
    world.set_pad(PadButton::Left.mask());
    world.tick_battle_command();
    world.set_pad(0);
    assert_eq!(world.battle.flow, BattleFlowState::CategoryMenu);
    // The ring's step (anim `1`) drained the pair; the ring's own prompt is
    // what is up now, waiting on the step's glide.
    assert_eq!(queued(&world), vec![marker(msg::PICK_ATTACK)]);
}

/// Neither kind times out and neither needs a press: a "waiting" style is
/// the key-`2` text actor with the dark skin, and it stands as long as the
/// key-`1` one does - until the next registration under its key, or a
/// drain.
#[test]
fn both_prompt_kinds_stand_until_replaced_or_drained() {
    let mut world = tutorial_battle_world();
    world.open_battle_command(0);
    world.battle.register_due_tutorial_boxes();
    let key1 = world.battle.tutorial_standing.clone().expect("key 1");
    let key2 = world.battle.tutorial_standing_wait.clone().expect("key 2");
    assert!(!key1.waits_for_input && key2.waits_for_input);
    for _ in 0..600 {
        world.tick_battle_tutorial_boxes();
    }
    assert_eq!(world.battle.tutorial_standing.as_ref(), Some(&key1));
    assert_eq!(world.battle.tutorial_standing_wait.as_ref(), Some(&key2));
    // Both draw, key 1 first (the walker's key order).
    let on_screen: Vec<_> = world
        .battle
        .battle_tutorial_boxes_on_screen()
        .map(|b| b.text.clone())
        .collect();
    assert_eq!(on_screen, vec![key1.text.clone(), key2.text.clone()]);
    // The round's hand-off drains the list.
    world.battle.clear_tutorial_standing();
    assert_eq!(world.battle.battle_tutorial_boxes_on_screen().count(), 0);
}

#[test]
fn every_emitted_box_carries_a_decodable_retail_placement() {
    let mut world = tutorial_battle_world();
    world.open_battle_command(0);
    world.battle.register_due_tutorial_boxes();
    let boxes: Vec<_> = world.battle.battle_tutorial_boxes_on_screen().collect();
    assert!(!boxes.is_empty());
    for b in boxes {
        let pos = b.position(96).expect("style inside the retail 0..=9 table");
        assert!(pos.0 >= 0 && pos.1 >= 0, "box {b:?} placed off-screen");
    }
}

#[test]
fn the_fourth_completed_lesson_closes_the_fight_out() {
    let mut world = tutorial_battle_world();
    // Lesson 3 done: the counter reaches 4 and the completion tail runs.
    world.battle.tutorial.as_mut().unwrap().lesson = TutorialLesson::HyperArts.raw();
    world.battle.tutorial.as_mut().unwrap().pending_advance = true;
    world.open_battle_command(0);
    assert!(
        queued(&world).contains(&marker(msg::PRACTICE_OVER)),
        "sign-off box shown, got {:?}",
        queued(&world)
    );
    // The machine stays armed after the tail: its `ctx[+0x6B4]` countdown
    // (armed by `FUN_801F7628` at `0x801F7460`) is what ends the fight. This
    // test used to assert `tutorial.is_none()` - the disarm that left the
    // sparring fight with nothing to end it.
    let tut = world.battle.tutorial.as_ref().expect("still armed");
    assert!(tut.finished);
    assert_eq!(
        tut.countdown,
        legaia_engine_battle::battle_tutorial::COMPLETION_COUNTDOWN_VSYNCS
    );
}

/// Close a sparring fight out (lesson 3 done, completion tail run) with the
/// side-band past the caption, as a live round start leaves it.
fn closed_sparring_world() -> World {
    let mut world = tutorial_battle_world();
    world.battle.tutorial.as_mut().unwrap().lesson = TutorialLesson::HyperArts.raw();
    world.battle.tutorial.as_mut().unwrap().pending_advance = true;
    // The caption hold drained at the round start (`FUN_80056208` phase
    // 1 -> 2), so the per-frame hook call is live.
    world.battle.sideband.phase = 2;
    world.open_battle_command(0);
    assert!(world.battle.tutorial.as_ref().unwrap().finished);
    world
}

#[test]
fn the_completion_countdown_takes_the_sparring_fight_back_to_the_field() {
    let mut world = closed_sparring_world();
    world.system_flag_clear(1);
    assert_eq!(world.mode, SceneMode::Battle);
    let mut frames = 0u32;
    let mut vsyncs = 0u32;
    let mut saw_phase3 = false;
    while world.mode == SceneMode::Battle && frames < 2000 {
        world.set_pad(0);
        let _ = world.tick();
        // Both counters drain by the frame step `DAT_1F800393` once a battle
        // pass, and a pass spans that many vsyncs: the world ticks once a
        // vsync, so the span counts vsyncs to within a pass at each end.
        vsyncs += 1;
        saw_phase3 |= world.battle.sideband.phase == 3;
        frames += 1;
    }
    println!(
        "sparring fight left battle after {frames} frames / {vsyncs} vsyncs \
         (countdown 360 + exit gate 0x43)"
    );
    assert!(
        saw_phase3,
        "the countdown's expiry raises side-band phase 3"
    );
    assert_eq!(
        world.mode,
        SceneMode::Field,
        "the sparring fight never exited"
    );
    // 360 vsyncs of countdown, then `ctx[+0x6CE]` counts to 0x43, each
    // drained a pass at a time (the arming pass's own step included).
    assert!(
        (360 + 0x43 - 6..=360 + 0x43 + 8).contains(&vsyncs),
        "exit after {vsyncs} vsyncs"
    );
    assert_eq!(
        world.battle.stage_id, 0,
        "the stage id dies with the battle"
    );
    assert!(world.battle.tutorial.is_none());
    assert!(
        world.system_flag_test(1),
        "the 967 exit arm raises the survived bit - story flag 1 on return"
    );
    assert!(!world.game_over);
}

#[test]
fn a_press_with_no_glide_up_skips_the_completion_countdown() {
    let mut world = closed_sparring_world();
    // The guard on the zeroing at `0x801F7224` is `ctx[+0x6B2]`, the glide
    // stepper's return - not the sign-off box, which stands and holds
    // nothing. With no glide in flight the first press ends the wait.
    world.set_pad(0);
    let _ = world.tick();
    assert_eq!(world.battle.sideband.phase, 2, "the countdown runs");
    assert!(
        world
            .battle
            .battle_tutorial_boxes_on_screen()
            .any(|b| b.text == marker(msg::PRACTICE_OVER)),
        "the sign-off stands"
    );
    world.set_pad(legaia_engine_system::input::PadButton::Cross.mask());
    let _ = world.tick();
    world.set_pad(0);
    assert_eq!(
        world.battle.sideband.phase, 3,
        "a press with no glide up skips the wait"
    );
    let mut frames = 0u32;
    while world.mode == SceneMode::Battle && frames < 200 {
        let _ = world.tick();
        frames += 1;
    }
    assert_eq!(world.mode, SceneMode::Field);
    assert!(
        frames <= 0x43 + 4,
        "phase 3 exits at ctx[+0x6CE] = 0x43, took {frames} frames"
    );
}

#[test]
fn a_closed_sparring_fight_runs_no_more_battle() {
    let mut world = closed_sparring_world();
    clear_prompts(&mut world);
    let action_state = world.battle_ctx.action_state;
    let flow = world.battle.flow;
    for _ in 0..100 {
        world.set_pad(0);
        let _ = world.tick();
    }
    // Flow byte 0xC8 is no `FUN_801D0748` case and the hook holds it.
    assert_eq!(world.battle_ctx.action_state, action_state);
    assert_eq!(world.battle.flow, flow);
    assert_eq!(world.mode, SceneMode::Battle, "still counting down");
}

/// A direct entry into a scripted carrier's row (`--battle <row>`) replays
/// the arm the row's own record raises - and only for the row the record's
/// `3E FF <row>` names.
#[test]
fn replay_scripted_battle_arm_keys_on_the_records_entry_row() {
    use legaia_engine_battle::battle_tutorial::TUTORIAL_ARM_FLAG;
    use legaia_scene_formats::man_section::{ManFile, ManHeader};

    // One controller record + one placement whose script is the retail
    // sparring shape: dialogue, wait, `50 19 · 50 00 · 52 3C · 3E FF 04`.
    let data_region_offset = 0x40usize;
    let rec0: &[u8] = &[0x00, 0, 0, 0, 0, 0x21];
    let mut rec1 = vec![0x00, 0x05, 0x00, 0x03, 0x04, 0x1F];
    rec1.extend_from_slice(b"Come at me!");
    rec1.extend_from_slice(&[
        0x00, 0x4A, 0x10, 0x00, 0x50, 0x19, 0x50, 0x00, 0x52, 0x3C, 0x3E, 0xFF, 0x04, 0x21,
    ]);
    let mut man = vec![0u8; data_region_offset];
    man.extend_from_slice(rec0);
    let off1 = rec0.len() as u32;
    man.extend_from_slice(&rec1);
    let man_file = ManFile {
        header: ManHeader {
            status_flags: 0,
            low_flag: false,
            depth_lut: [0; 16],
            partition_counts: [0, 2, 0],
            u24_at_28: 0,
        },
        partitions: [vec![], vec![0, off1], vec![]],
        data_region_offset,
        sections: std::array::from_fn(|_| legaia_scene_formats::man_section::SectionRef {
            offset: man.len(),
            length: 0,
        }),
    };

    let mut world = World::new();
    world.install_field_carriers_from_man(&man_file, &man);
    assert!(
        !world.system_flag_test(TUTORIAL_ARM_FLAG),
        "nothing armed before the replay"
    );
    assert!(
        !world.replay_scripted_battle_arm(3),
        "row 3 is not the record's entry row"
    );
    assert!(!world.system_flag_test(TUTORIAL_ARM_FLAG));
    assert!(
        world.replay_scripted_battle_arm(4),
        "row 4 is the record's entry row"
    );
    assert!(
        world.system_flag_test(TUTORIAL_ARM_FLAG),
        "the replay raises the one-shot arm the entry consumes"
    );
}

/// Retail's flow reaches the round start `0x14` - which is what the
/// side-band arms the sparring caption on - only past the enemy-name hold
/// of flow `0x0A` / `0x0B` (`FUN_801D0748`, `0x801D0DE0..0x801D0E58`). The
/// open holds the round, the caption and the action SM until the names have
/// gone, then starts the round on its own.
#[test]
fn the_sparring_caption_waits_for_the_enemy_names_to_go() {
    let mut world = tutorial_battle_world();
    world.battle.intro_names_frames = legaia_engine_battle_menus::battle_open::PLAIN_OPEN_FRAMES;
    assert!(world.battle.battle_open_held());
    world.begin_battle_round();
    assert!(world.battle.round_open_pending, "round start held");
    assert_eq!(world.battle.sideband.phase, 0, "caption not armed");
    assert!(!world.battle.battle_tutorial_box_up());
    let state = world.battle_ctx.action_state;
    // The names drain one a tick; nothing else moves under them.
    for _ in 0..legaia_engine_battle_menus::battle_open::PLAIN_OPEN_FRAMES {
        assert!(world.battle.round_open_pending);
        world.live_battle_tick();
        assert_eq!(world.battle_ctx.action_state, state);
        assert_eq!(world.battle.flow, BattleFlowState::Idle, "no prompt yet");
    }
    assert_eq!(world.battle.intro_names_frames, 0);
    assert!(!world.battle.battle_open_held());
    // The next side-band pass sees the open done and starts the round: the
    // caption arm runs (with no caption text installed it passes straight
    // on to phase 2 and the first lesson's prompt).
    world.live_battle_tick();
    assert!(!world.battle.round_open_pending);
    assert_ne!(world.battle.sideband.phase, 0, "side-band past its arm");
}

/// Every fight's first round waits out the same open, and a round start with
/// the open over is not held.
#[test]
fn any_fight_is_held_by_its_enemy_names() {
    let mut world = World::new();
    world.toggles.live_gameplay_loop = true;
    world.battle.player_driven = true;
    world.enter_battle(3, 2);
    world.battle.intro_names_frames = legaia_engine_battle_menus::battle_open::PLAIN_OPEN_FRAMES;
    assert!(world.battle.battle_open_held());
    world.begin_battle_round();
    assert!(world.battle.round_open_pending);
    world.battle.intro_names_frames = 0;
    world.battle.round_open_pending = false;
    world.begin_battle_round();
    assert!(!world.battle.round_open_pending);
}

/// A self-dismissing prompt is the key-`1` text actor, which retail never
/// times out (`FUN_8003541C` reuses the node on the next key-`1`
/// registration, `0x80035520`): it leaves the queue - and stops holding the
/// loop - but stays on screen until the next one replaces it.
#[test]
fn a_self_dismissing_prompt_stands_until_the_next_one_replaces_it() {
    let mut world = tutorial_battle_world();
    world.open_battle_command(0);
    // The edge's pair waits on the round prompt's glide, then registers.
    assert!(world.battle.tutorial_standing.is_none());
    assert_eq!(world.battle.tutorial_boxes_due.len(), 2);
    world.battle.register_due_tutorial_boxes();
    let intro = world
        .battle
        .tutorial_standing
        .as_ref()
        .unwrap()
        .text
        .clone();
    assert_eq!(intro, marker(msg::LESSON0_INTRO));
    assert_eq!(world.battle.battle_tutorial_boxes_on_screen().count(), 2);
    assert!(!world.battle.battle_tutorial_box_up(), "the loop is free");
    assert_eq!(
        world.battle.battle_tutorial_box().map(|b| &b.text),
        Some(&intro),
        "hosts still park the plaque seat under it"
    );

    // `[Begin]` runs the ring's step (anim `1`), which drains both, and
    // registers the category prompt once its glide has landed.
    take_begin(&mut world);
    assert_eq!(world.battle.battle_tutorial_boxes_on_screen().count(), 0);
    world.battle.register_due_tutorial_boxes();
    let on: Vec<_> = world
        .battle
        .battle_tutorial_boxes_on_screen()
        .map(|b| b.text.clone())
        .collect();
    // ...and that one stands over the ring it named, as
    // `v0_1_battle_command_submenu` shows.
    assert_eq!(on, vec![marker(msg::PICK_ATTACK)]);
    for _ in 0..600 {
        world.tick_battle_tutorial_boxes();
    }
    assert_eq!(
        world
            .battle
            .tutorial_standing
            .as_ref()
            .map(|b| b.text.clone()),
        Some(marker(msg::PICK_ATTACK))
    );
}

/// The standing prompt goes when the round plays out: `0xFE`'s arm calls
/// `FUN_801D99BC` (`0x801D31E8`), whose `FUN_800355F0` frees the whole
/// text-actor list, key `1` included (`battle_town01_tetsu_strike`: no prompt
/// over Tetsu's swing).
#[test]
fn the_standing_prompt_leaves_with_the_rounds_hand_off() {
    let mut world = tutorial_battle_world();
    clear_prompts(&mut world);
    world.battle.tutorial_standing =
        Some(legaia_engine_battle_menus::battle_flow::ActiveTutorialBox {
            text: "standing".to_string(),
            style: 0,
            waits_for_input: false,
            frames_remaining: 0,
            group: 0,
            any_press_dismisses: false,
            placed: None,
            stands: true,
        });
    assert_eq!(world.battle.battle_tutorial_boxes_on_screen().count(), 1);
    world.begin_round_execution();
    assert!(world.battle.tutorial_standing.is_none());
    assert_eq!(world.battle.battle_tutorial_boxes_on_screen().count(), 0);
}

/// The battle-open banner and the sparring caption are other actors: they
/// leave the screen when they leave the queue.
#[test]
fn only_a_967_prompt_stands() {
    let mut world = tutorial_battle_world();
    clear_prompts(&mut world);
    world.battle.tutorial_boxes.push_back(
        legaia_engine_battle_menus::battle_flow::ActiveTutorialBox {
            text: "caption".to_string(),
            style: legaia_engine_battle::battle_tutorial::SPARRING_CAPTION_STYLE,
            waits_for_input: false,
            frames_remaining: 2,
            group: 0,
            any_press_dismisses: true,
            placed: Some(legaia_engine_battle::battle_tutorial::SPARRING_CAPTION_RECT),
            stands: false,
        },
    );
    world.tick_battle_tutorial_boxes();
    world.tick_battle_tutorial_boxes();
    assert!(world.battle.tutorial_boxes.is_empty());
    assert!(world.battle.tutorial_standing.is_none());
    assert_eq!(world.battle.battle_tutorial_boxes_on_screen().count(), 0);
}

/// The lesson hooks' two option words (`0x800846C8`, `0x800846C4`) reach the
/// machine when it arms, and Automatic carries the Hyper Arts drill past the
/// Auto rewind (`0x801F6F88`) instead of stranding the player on it.
#[test]
fn the_tutorial_reads_the_two_option_words() {
    use legaia_engine_battle::battle_tutorial::{TutorialInputs, TutorialLesson, dispatch, msg};
    use legaia_engine_system::option_values::{BattleCommandOpt, SelectAttackOpt};
    let mut world = tutorial_battle_world();
    world.toggles.battle_command = BattleCommandOpt::CrossButton;
    world.toggles.select_attack = SelectAttackOpt::Automatic;
    world.battle.prime_battle_tutorial(synthetic_script());
    world.enter_battle(1, 4);
    let inputs: TutorialInputs = world.battle.tutorial.as_ref().unwrap().inputs;
    assert!(inputs.battle_command_cross);
    assert!(inputs.select_attack_automatic);
    assert_eq!(
        dispatch(30, TutorialLesson::Attacks, &inputs).boxes[1].message,
        msg::HOWTO_HIGHLIGHT
    );
    let auto = TutorialInputs {
        auto_attack: true,
        ..inputs
    };
    assert!(!dispatch(90, TutorialLesson::HyperArts, &auto).rewind);
}

/// The hook runs once a battle pass (`jal 0x801F6B70` at `0x80056418`): the
/// sign-off countdown drains by the pass's frame step and stands between
/// passes, and a press made between two passes is the next pass's.
#[test]
fn the_completion_countdown_drains_once_a_pass_by_the_step() {
    let mut world = closed_sparring_world();
    clear_prompts(&mut world);
    let countdown = |w: &World| w.battle.tutorial.as_ref().unwrap().countdown;
    let start = countdown(&world);
    let mut seen = Vec::new();
    for vsync in 0..9u32 {
        world.battle.anim_pass_vsyncs = if vsync.is_multiple_of(3) { 3 } else { 0 };
        world.run_sparring_hook_frame();
        seen.push(start - countdown(&world));
    }
    assert_eq!(seen, [3, 3, 3, 6, 6, 6, 9, 9, 9]);
    // A press between passes: the countdown stands until the pass takes it.
    world.battle.anim_pass_vsyncs = 0;
    world.set_pad(legaia_engine_system::input::PadButton::Circle.mask());
    world.run_sparring_hook_frame();
    assert_eq!(world.battle.sideband.phase, 2, "no pass yet");
    world.set_pad(0);
    world.battle.anim_pass_vsyncs = 3;
    world.run_sparring_hook_frame();
    assert_eq!(world.battle.sideband.phase, 3, "the pass skips the wait");
}

/// The spar as it is played: one member, past the caption, on `lesson`'s
/// round prompt.
fn solo_spar(lesson: TutorialLesson) -> World {
    let mut world = World::new();
    world.toggles.live_gameplay_loop = true;
    world.battle.player_driven = true;
    world.battle.prime_battle_tutorial(synthetic_script());
    world.party.party_count = 1;
    world.enter_battle(1, 1);
    for i in 0..2 {
        world.actors[i].battle.hp = 100;
        world.actors[i].battle.max_hp = 100;
    }
    world.battle.sideband.phase = 2;
    world.battle.tutorial.as_mut().unwrap().lesson = lesson.raw();
    for _ in 0..600 {
        idle(&mut world, 1);
        if world.battle.flow == BattleFlowState::TurnPrompt {
            break;
        }
    }
    assert_eq!(world.battle.flow, BattleFlowState::TurnPrompt);
    land(&mut world);
    world
}

fn idle(world: &mut World, ticks: usize) {
    for _ in 0..ticks {
        world.set_pad(0);
        let _ = world.tick();
    }
}

/// Wait until the surface reads the pad (or a countdown holds it).
fn land(world: &mut World) {
    for _ in 0..200 {
        idle(world, 1);
        if world.sparring_rewind_holds()
            || !(world.battle.battle_command_pad_held() || world.battle.tutorial_rewind_due)
        {
            return;
        }
    }
    panic!("the surface never lands on {:?}", world.battle.flow);
}

fn press(world: &mut World, button: legaia_engine_system::input::PadButton) {
    world.set_pad(button.mask());
    let _ = world.tick();
    land(world);
}

/// Every choice a lesson refuses, played on the pad: the refused surface
/// stays on screen under the refusal's prompt, which is the only one up, for
/// the countdown `FUN_801F7628` seeds; the Cancel press the countdown ends on
/// (`0x801F72A4`), early or not, lands on the surface that one's own cancel
/// leads to, with that surface's prompt. (`FUN_801D0748`: `0x78` stores
/// `0x28` at `0x801D1710`, `0x32` stores `0x1E` at `0x801D112C`.)
#[test]
fn a_refused_choice_stands_under_its_prompt_and_is_cancelled() {
    use BattleFlowState as F;
    use TutorialLesson as L;
    use legaia_engine_system::input::PadButton::{self, *};
    type Case = (L, &'static [PadButton], F, u32, F, u32);
    let cases: &[Case] = &[
        // Run, in every lesson.
        (
            L::Attacks,
            &[Right],
            F::EscapePrompt,
            msg::NO_RUNNING,
            F::TurnPrompt,
            msg::LESSON0_INTRO,
        ),
        (
            L::Items,
            &[Right],
            F::EscapePrompt,
            msg::NO_RUNNING,
            F::TurnPrompt,
            msg::LESSON1_INTRO,
        ),
        (
            L::Spirit,
            &[Right],
            F::EscapePrompt,
            msg::NO_RUNNING,
            F::TurnPrompt,
            msg::LESSON2_INTRO,
        ),
        (
            L::HyperArts,
            &[Right],
            F::EscapePrompt,
            msg::NO_RUNNING,
            F::TurnPrompt,
            msg::LESSON3_INTRO,
        ),
        // The attack-mode prompt outside the attack lessons.
        (
            L::Items,
            &[Left, Left],
            F::AttackModePrompt,
            msg::WRONG_ITEMS,
            F::CategoryMenu,
            msg::PICK_ITEM,
        ),
        (
            L::Spirit,
            &[Left, Left],
            F::AttackModePrompt,
            msg::WRONG_SPIRIT,
            F::CategoryMenu,
            msg::PICK_SPIRIT,
        ),
        // The item window outside the item lesson.
        (
            L::Attacks,
            &[Left, Up],
            F::ItemWindow,
            msg::WRONG_ATTACKS,
            F::CategoryMenu,
            msg::PICK_ATTACK,
        ),
        (
            L::Spirit,
            &[Left, Up],
            F::ItemWindow,
            msg::WRONG_SPIRIT,
            F::CategoryMenu,
            msg::PICK_SPIRIT,
        ),
        (
            L::HyperArts,
            &[Left, Up],
            F::ItemWindow,
            msg::WRONG_HYPER_ARTS,
            F::CategoryMenu,
            msg::PICK_ATTACK,
        ),
        // Spirit outside the spirit lesson: refused on the commit screen.
        (
            L::Attacks,
            &[Left, Down],
            F::CommitBegin,
            msg::WRONG_ATTACKS,
            F::CategoryMenu,
            msg::PICK_ATTACK,
        ),
        (
            L::Items,
            &[Left, Down],
            F::CommitBegin,
            msg::WRONG_ITEMS,
            F::CategoryMenu,
            msg::PICK_ITEM,
        ),
        (
            L::HyperArts,
            &[Left, Down],
            F::CommitBegin,
            msg::WRONG_HYPER_ARTS,
            F::CategoryMenu,
            msg::PICK_ATTACK,
        ),
        // The hyper-arts drill: an Auto attack, and the wrong arrows.
        (
            L::HyperArts,
            &[Left, Left, Left],
            F::TargetSelect,
            msg::WRONG_HYPER_ARTS,
            F::AttackModePrompt,
            msg::ATTACK_MODE_FORCED,
        ),
        (
            L::HyperArts,
            &[Left, Left, Right, Down, Down, Down],
            F::TargetSelect,
            msg::WRONG_COMMANDS,
            F::ArtsCommandEntry,
            msg::ENTER_HIGH_LOW_HIGH,
        ),
    ];
    for &(lesson, presses, refused, refusal, back, prompt) in cases {
        // Confirm mashed from the choice on: whatever pass a press lands on,
        // the refusal is not confirmed past. The last arrow's pennant glides
        // on after the cursor has landed, and the cursor drops a cancel under
        // it.
        for phase in 0..2 {
            let what = format!("{lesson:?} {presses:?} mashed {phase}");
            let mut w = solo_spar(lesson);
            for &b in &presses[..presses.len() - 1] {
                press(&mut w, b);
            }
            w.set_pad(presses[presses.len() - 1].mask());
            let _ = w.tick();
            let (mut held, mut seen) = (false, Vec::new());
            for i in 0..200 {
                w.set_pad(if i % 2 == phase { Cross.mask() } else { 0 });
                let _ = w.tick();
                seen.push(w.battle.flow);
                held |= w.sparring_rewind_holds();
                if held && w.battle.flow != refused {
                    break;
                }
            }
            assert!(held, "{what}: refused {seen:?}");
            assert_eq!(w.battle.flow, back, "{what}");
            assert!(
                !w.battle.tutorial.as_ref().unwrap().pending_advance,
                "{what}"
            );
        }
        for early in [false, true] {
            let what = format!("{lesson:?} {presses:?} early {early}");
            let mut w = solo_spar(lesson);
            for &b in presses {
                press(&mut w, b);
            }
            let text = |b: &Option<ActiveTutorialBox>| b.as_ref().map(|b| b.text.clone());
            assert!(w.sparring_rewind_holds(), "{what}: held");
            assert_eq!(w.battle.flow, refused, "{what}");
            assert_eq!(
                text(&w.battle.tutorial_standing),
                Some(marker(refusal)),
                "{what}"
            );
            assert_eq!(text(&w.battle.tutorial_standing_wait), None, "{what}");
            idle(&mut w, 120);
            assert_eq!(w.battle.flow, refused, "{what}: 120 vsyncs on");
            if early {
                // Any press ends the wait, and only that: a Left does not
                // reach the refused surface's own Left arm.
                w.set_pad(Left.mask());
                for _ in 0..4 {
                    let _ = w.tick();
                }
            } else {
                idle(&mut w, 260);
            }
            land(&mut w);
            assert!(!w.sparring_rewind_holds(), "{what}: let go");
            assert_eq!(w.battle.flow, back, "{what}");
            idle(&mut w, 2);
            assert_eq!(
                text(&w.battle.tutorial_standing),
                Some(marker(prompt)),
                "{what}"
            );
            assert!(
                !w.battle.tutorial.as_ref().unwrap().pending_advance,
                "{what}"
            );
            assert!(
                w.battle.command.is_some() || w.battle.arts_input.is_some(),
                "{what}"
            );
        }
    }
}

/// An accepted choice taken back on the commit screen is not a lesson done:
/// `Reselect` and a step back to the round prompt leave the lesson where it
/// was, and the choice made again still completes it.
#[test]
fn a_reselected_choice_does_not_finish_the_lesson() {
    use legaia_engine_system::input::PadButton::*;
    let mut w = solo_spar(TutorialLesson::Attacks);
    let lesson = |w: &World| w.battle.battle_tutorial_lesson();
    for round in 0..2 {
        for b in [Left, Left, Left, Cross] {
            press(&mut w, b);
        }
        assert_eq!(w.battle.flow, BattleFlowState::CommitBegin, "{round}");
        assert!(w.battle.tutorial.as_ref().unwrap().pending_advance);
        if round == 0 {
            press(&mut w, Circle);
            assert_eq!(w.battle.flow, BattleFlowState::CategoryMenu);
            press(&mut w, Circle);
            assert_eq!(w.battle.flow, BattleFlowState::TurnPrompt);
            assert_eq!(lesson(&w), Some(TutorialLesson::Attacks));
        }
    }
}
