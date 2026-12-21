//! Disc-gated: the battle sparring-tutorial prompt corpus resolves off a real
//! disc, and every message the ported hook machine can emit is present.
//!
//! The prompt text lives inside the battle-stage slot-B overlay (extraction
//! PROT 967, base `0x801F69D8`), so it can only be checked against a user's
//! own disc - no prompt text is committed. Skips and passes when
//! `LEGAIA_DISC_BIN` / `extracted/` is absent, per the repo convention.

use std::path::PathBuf;

use legaia_engine_battle::battle_tutorial::{
    self as tut, BattleTutorial, BattleTutorialScript, TutorialInputs, TutorialLesson,
};
use legaia_prot::archive::Archive;

fn extracted_dir() -> Option<PathBuf> {
    std::env::var_os("LEGAIA_DISC_BIN")?;
    for d in ["extracted", "../../extracted"] {
        let p = PathBuf::from(d);
        if p.join("PROT.DAT").exists() {
            return Some(p);
        }
    }
    None
}

/// Overlay 967's as-loaded bytes, straight out of `PROT.DAT`.
fn overlay_967() -> Option<Vec<u8>> {
    let extracted = extracted_dir()?;
    let rec = legaia_overlay_images::static_overlay::overlay_map()
        .by_label("battle_tutorial")
        .expect("battle_tutorial row in static-overlays.toml");
    assert_eq!(rec.prot_index, tut::OVERLAY_967_PROT_INDEX);
    assert_eq!(rec.base_va, tut::OVERLAY_967_BASE_VA);

    let mut archive = Archive::open(&extracted.join("PROT.DAT")).expect("open PROT.DAT");
    let entry = archive.entries[rec.prot_index as usize].clone();
    let mut bytes = Vec::new();
    archive
        .read_entry(&entry, &mut bytes)
        .expect("read PROT 967");
    Some(legaia_overlay_images::static_overlay::as_loaded(&bytes, rec).expect("as-loaded slice"))
}

#[test]
fn every_tutorial_prompt_resolves_off_the_disc() {
    let Some(bytes) = overlay_967() else {
        eprintln!("[skip] extracted/ or LEGAIA_DISC_BIN missing");
        return;
    };
    let script = BattleTutorialScript::from_overlay(&bytes, tut::OVERLAY_967_BASE_VA);

    // All 25 cross-product messages plus the three drill/completion ones.
    assert_eq!(
        script.len(),
        BattleTutorialScript::MESSAGE_IDS.len() + 3,
        "every committed message VA should land on a string"
    );

    for id in BattleTutorialScript::MESSAGE_IDS {
        let text = script
            .text(id)
            .unwrap_or_else(|| panic!("message {id:#010X} missing from overlay 967"));
        assert!(!text.is_empty(), "message {id:#010X} is empty");
        assert!(
            text.is_ascii(),
            "message {id:#010X} should be plain ASCII, got {text:?}"
        );
        // Retail's '|' hard break must have been folded to a newline.
        assert!(
            !text.contains('|'),
            "message {id:#010X} still carries a raw pipe"
        );
    }
}

#[test]
fn lesson_intro_prompts_are_distinct_and_ordered() {
    let Some(bytes) = overlay_967() else {
        eprintln!("[skip] extracted/ or LEGAIA_DISC_BIN missing");
        return;
    };
    let script = BattleTutorialScript::from_overlay(&bytes, tut::OVERLAY_967_BASE_VA);

    let intros = [
        tut::msg::LESSON0_INTRO,
        tut::msg::LESSON1_INTRO,
        tut::msg::LESSON2_INTRO,
        tut::msg::LESSON3_INTRO,
    ];
    let texts: Vec<&str> = intros.iter().map(|&i| script.text(i).unwrap()).collect();
    for (a, b) in intros.iter().zip(intros.iter().skip(1)) {
        assert!(a < b, "intro VAs should ascend with the lesson index");
    }
    for i in 0..texts.len() {
        for j in (i + 1)..texts.len() {
            assert_ne!(texts[i], texts[j], "lesson intros should be distinct");
        }
    }
    // Each intro is a one-liner prompting the player to select [Begin].
    for t in &texts {
        assert!(
            t.contains("[Begin]"),
            "lesson intro should prompt [Begin], got {t:?}"
        );
    }
}

#[test]
fn a_full_four_lesson_run_emits_a_prompt_at_every_hook() {
    let Some(bytes) = overlay_967() else {
        eprintln!("[skip] extracted/ or LEGAIA_DISC_BIN missing");
        return;
    };
    let script = BattleTutorialScript::from_overlay(&bytes, tut::OVERLAY_967_BASE_VA);

    // Walk each lesson through the hook states the player actually reaches
    // when they follow the instructions, and assert the boxes resolve.
    let mut emitted = 0usize;
    for lesson in [
        TutorialLesson::Attacks,
        TutorialLesson::Items,
        TutorialLesson::Spirit,
        TutorialLesson::HyperArts,
    ] {
        let mut t = BattleTutorial::new();
        t.lesson = lesson.raw();
        t.inputs = TutorialInputs {
            // Player commits the category this lesson is teaching.
            action_category: lesson.expected_action_category().unwrap(),
            // ...and enters the drill correctly.
            command_buffer: tut::DRILL_AUTOFILL,
            ..Default::default()
        };
        for state in tut::HOOK_STATES {
            t.enter_flow_state();
            let tick = t.tick(state);
            for b in &tick.emission.boxes {
                assert!(
                    script.text(b.message).is_some(),
                    "lesson {lesson:?} state {state} emitted unresolvable {:#010X}",
                    b.message
                );
                assert!(
                    b.placement().is_some(),
                    "style {} out of the retail 0..=9 table",
                    b.style
                );
                emitted += 1;
            }
        }
    }
    assert!(
        emitted >= 20,
        "a four-lesson walk should emit a substantial prompt set, got {emitted}"
    );
}

/// The host-facing loader reads the same corpus the raw-archive path does, so
/// `play-window` arms the machine with real text and not an empty script.
#[test]
fn the_prot_index_loader_returns_the_same_corpus() {
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ or LEGAIA_DISC_BIN missing");
        return;
    };
    let index = legaia_engine_scene::scene::ProtIndex::open_extracted(&extracted)
        .expect("open extracted PROT index");
    let via_host =
        legaia_engine_scene_host::disc_readers::battle_tutorial::script_from_prot(&index);
    let via_archive =
        BattleTutorialScript::from_overlay(&overlay_967().unwrap(), tut::OVERLAY_967_BASE_VA);
    assert_eq!(via_host.len(), via_archive.len());
    for id in BattleTutorialScript::MESSAGE_IDS {
        assert_eq!(via_host.text(id), via_archive.text(id), "{id:#010X}");
    }
}

/// End-to-end: a real disc's prompt corpus driving a real player-driven battle
/// through `World::live_battle_tick`. Asserts the boxes actually reach the
/// screen queue in retail order, that they park the loop, and that following the
/// lesson walks the machine forward.
#[test]
fn a_live_battle_shows_the_real_prompts_in_order() {
    use legaia_engine_battle_menus::battle_flow::BattleFlowState;
    use legaia_engine_core::world::World;
    use legaia_engine_system::input::PadButton;

    let Some(bytes) = overlay_967() else {
        eprintln!("[skip] extracted/ or LEGAIA_DISC_BIN missing");
        return;
    };
    let script = BattleTutorialScript::from_overlay(&bytes, tut::OVERLAY_967_BASE_VA);
    let intro = script.text(tut::msg::LESSON0_INTRO).unwrap().to_string();
    let pick_attack = script.text(tut::msg::PICK_ATTACK).unwrap().to_string();
    let no_running = script.text(tut::msg::NO_RUNNING).unwrap().to_string();

    let mut world = World::new();
    world.toggles.live_gameplay_loop = true;
    world.battle.player_driven = true;
    world.battle.prime_battle_tutorial(script);
    world.enter_battle(3, 2);
    for i in 0..5 {
        world.actors[i].battle.hp = 100;
        world.actors[i].battle.max_hp = 100;
    }
    assert!(world.battle.tutorial.is_some(), "armed at battle entry");

    // Drive the public per-frame tick until the loop reaches the first party
    // turn and the tutorial puts its lesson-0 intro up.
    for _ in 0..600 {
        world.tick();
        if world.battle.battle_tutorial_box_up() {
            break;
        }
    }
    assert_eq!(world.battle.flow, BattleFlowState::TurnPrompt);
    assert_eq!(
        world.battle.battle_tutorial_box().map(|b| b.text.as_str()),
        Some(intro.as_str()),
        "the lesson-0 intro opens the fight"
    );
    assert!(
        !world.battle.battle_tutorial_box_up(),
        "a 967 prompt holds nothing"
    );

    // No press on the prompt: one Left takes `Begin` under it
    // (`s5_tetsu_battle`, `0x1E -> 0x28`), once the round prompt's own
    // glide has landed and the menu reads the pad.
    for _ in 0..64 {
        if !world.battle.battle_command_pad_held() {
            break;
        }
        world.input.set_pad(0);
        world.tick();
    }
    world.input.set_pad(PadButton::Left.mask());
    world.tick();
    world.input.set_pad(0);
    assert_eq!(world.battle.flow, BattleFlowState::CategoryMenu);
    // The ring's prompt registers once the ring has glided in.
    for _ in 0..64 {
        if world.battle.tutorial_boxes_due.is_empty() {
            break;
        }
        world.tick();
    }
    assert_eq!(
        world.battle.battle_tutorial_box().map(|b| b.text.as_str()),
        Some(pick_attack.as_str()),
        "lesson 0 names [Attack] next"
    );

    // Running is refused for the whole sparring fight. The ring `Begin`
    // opened is still gliding in and the menu SM dispatches nothing under
    // it (`BattleState::battle_command_pad_held`): let it land first.
    for _ in 0..64 {
        if !world.battle.battle_command_pad_held() {
            break;
        }
        world.input.set_pad(0);
        world.tick();
    }
    world.battle.command = Some(
        legaia_engine_battle_menus::battle_input::BattleCommandSession {
            actor: 0,
            party_slot: 0,
            no_escape: false,
            phase: legaia_engine_battle_menus::battle_input::CommandPhase::RunAway,
        },
    );
    // The refused prompt opens; the hook refuses it once it has landed.
    for _ in 0..64 {
        world.input.set_pad(0);
        world.tick();
        if world.battle.tutorial_standing.is_some() {
            break;
        }
    }
    assert_eq!(
        world.battle.battle_tutorial_box().map(|b| b.text.as_str()),
        Some(no_running.as_str()),
        "Run is rejected"
    );
    assert!(
        world.battle.command.is_some(),
        "and the refused surface stands under it"
    );
}

#[test]
fn following_the_lesson_never_rewinds() {
    // Pure-logic companion: when the player does exactly what the current
    // lesson asks, the category validator (state 110) never rewinds.
    for lesson in [
        TutorialLesson::Attacks,
        TutorialLesson::Items,
        TutorialLesson::Spirit,
        TutorialLesson::HyperArts,
    ] {
        let inputs = TutorialInputs {
            action_category: lesson.expected_action_category().unwrap(),
            ..Default::default()
        };
        let e = tut::dispatch(110, lesson, &inputs);
        assert!(
            !e.rewind,
            "lesson {lesson:?} should accept its own category"
        );
        assert_eq!(e.boxes[0].message, tut::msg::NOW_BEGIN);
    }
}

/// The sparring caption's box is disc data: placement record `0x5A` of the
/// SCUS screen-element table. The engine carries its landed content box as
/// [`tut::SPARRING_CAPTION_RECT`]; this pins the constant to the record.
#[test]
fn the_sparring_caption_box_is_placement_record_0x5a() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    }
    let scus = std::env::var_os("LEGAIA_EXTRACTED_DIR")
        .map(PathBuf::from)
        .into_iter()
        .chain(["extracted", "../../extracted"].map(PathBuf::from))
        .map(|d| d.join("SCUS_942.54"))
        .find(|p| p.exists());
    let Some(scus) = scus else {
        eprintln!("[skip] no extracted SCUS_942.54");
        return;
    };
    let scus = std::fs::read(scus).expect("read SCUS");
    let table = legaia_ui_formats::screen_elements::ScreenElementTable::from_scus(&scus)
        .expect("screen-element table");
    let rec = table
        .get(tut::SPARRING_CAPTION_RECORD)
        .expect("record 0x5A");
    // A framed window (kind 3) that slides up from below the screen.
    assert_eq!(rec.kind & 0xFF, 3);
    assert_eq!(rec.seat, (56, 236));
    let (px, py) = rec.alt_pen();
    assert_eq!(
        (px, py, rec.width, rec.height),
        tut::SPARRING_CAPTION_RECT,
        "the landed pen and the fixed content box"
    );
}
