//! Pad-driven ladder for the **sparring-tutorial prompt machine** - the
//! overlay-967 hook dispatcher (`FUN_801F6B70`) and the prompt-box emitter
//! (`FUN_801F747C`).
//!
//! `crates/engine-session/tests/training_battle.rs` reaches the Rim Elm sparring
//! *fight* five ways but never primes the tutorial, so promoting that file to a
//! coverage export would not execute either routine. This ladder primes the
//! machine, walks a real encounter into a battle, and then drives the command
//! flow **by pad only** across the hook states, reading each queued box the way
//! a rendering host reads it (`ActiveTutorialBox::rect`, which is the emitter's
//! measure-then-place arithmetic).
//!
//! The prompt corpus is Sony bytes, so the script here is **synthetic**: every
//! message VA the machine can emit gets a short ASCII marker naming its own
//! address, exactly as `world/tests/battle_tutorial_flow.rs` does. Nothing on
//! this ladder needs a disc, so it runs in CI unconditionally - and that is
//! deliberate, because a disc-gated ladder contributes *nothing* to a coverage
//! export taken without `LEGAIA_DISC_BIN`.
//!
//! What is asserted is the machine's shape, not the port's current output:
//!
//! * a hook fires **once per entry** into a flow state (the `ctx[+0x6AE]`
//!   one-shot latch), so re-entering the same state twice must not re-queue;
//! * every queued box carries a decodable retail style `0..=9`, and its rect is
//!   the measured `(x, y, w, lines*14 - 4)` the emitter registers - the height
//!   is a function of the line count alone, and the bottom-anchored styles put
//!   the box's *bottom* at their anchor;
//! * a prompt on screen holds nothing: it is a standing text actor of kind
//!   `0x0D`, which retail's list walker never waits on, so the pad-driven
//!   command flow moves on under it.

use legaia_engine_battle::battle_tutorial::{
    BattleTutorial, BattleTutorialScript, BoxStyle, OVERLAY_967_BASE_VA, TutorialLesson, msg,
};
use legaia_engine_battle::monster_catalog::{vanilla_formation_table, vanilla_monster_catalog};
use legaia_engine_battle_menus::battle_flow::BattleFlowState;
use legaia_engine_core::world::{Actor, World};
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_system::input::{InputState, PadButton};

/// A stand-in overlay blob: one ASCII marker per emittable message VA, so a
/// queued box is traceable back to the hook that produced it without shipping
/// any retail text.
fn synthetic_script() -> BattleTutorialScript {
    let base = OVERLAY_967_BASE_VA;
    let mut ids: Vec<u32> = BattleTutorialScript::MESSAGE_IDS.to_vec();
    ids.push(msg::ENTER_HIGH_LOW_HIGH);
    ids.push(msg::WRONG_COMMANDS);
    ids.push(msg::PRACTICE_OVER);
    let span = ids.iter().map(|v| v - base).max().unwrap() as usize + 16;
    let mut bytes = vec![0u8; span];
    for va in ids {
        let off = (va - base) as usize;
        // Two rendered lines for half the corpus: the emitter's height term is
        // `lines * 14 - 4`, and a one-line-only corpus cannot tell a height
        // that ignores the line count from one that honours it.
        let marker = if va % 2 == 0 {
            format!("m{va:08X}")
        } else {
            format!("m{va:08X}|second")
        };
        bytes[off..off + marker.len()].copy_from_slice(marker.as_bytes());
    }
    BattleTutorialScript::from_overlay(&bytes, base)
}

/// A field world one encounter away from the sparring fight, with the tutorial
/// primed so `enter_battle` arms it (the engine's stand-in for retail paging
/// stage overlay 967 into slot B).
fn primed_world() -> World {
    let mut w = World::new();
    while w.actors.len() < 8 {
        w.actors.push(Actor::default());
    }
    w.party.party_count = 3;
    // The zeroed records seed HP 0 / no seat, so they go in FIRST: retail's
    // member walk (`FUN_801DB81C`) hands no ring to a member with no HP.
    w.load_party(legaia_save::Party::zeroed(3));
    for i in 0..3 {
        w.actors[i].active = true;
        w.actors[i].battle.hp = 100;
        w.actors[i].battle.max_hp = 100;
        w.actors[i].battle.liveness = 1;
        w.battle.set_battle_attack(i as u8, 60);
    }
    w.set_formation_table(vanilla_formation_table(), vanilla_monster_catalog());

    w.player_actor_slot = Some(0);
    w.actors[0].move_state.world_x = 300;
    w.actors[0].move_state.world_z = 300;
    w.actors[0].move_state.field_72 = 4096;
    w.locomotion.camera_azimuth = 0;

    use legaia_engine_battle::encounter::{
        EncounterEntry, EncounterSession, EncounterTable, EncounterTracker,
    };
    let mut table = EncounterTable::new("tutorial_ladder");
    table.set_trigger_rate(0xFF);
    table.push(EncounterEntry::new(1, 1));
    let mut session = EncounterSession::new(EncounterTracker::new(table));
    session.transition_frames = 2;
    session.grace_frames = 2;
    w.set_encounter_session(Some(session));

    w.mode = SceneMode::Field;
    w.toggles.live_gameplay_loop = true;
    w.battle.player_driven = true;
    w.battle.prime_battle_tutorial(synthetic_script());
    w
}

/// Walk the field until an encounter flips the world into battle.
fn walk_into_battle(w: &mut World) {
    let up = InputState::mask_of([PadButton::Up]);
    for _ in 0..6000 {
        w.set_pad(up);
        let _ = w.tick();
        if w.mode == SceneMode::Battle {
            return;
        }
    }
    panic!("no encounter triggered in 6000 field ticks");
}

/// Read every queued box the way a rendering host does: measure the text (a
/// host font here is stubbed as 6 px per column), apply the emitter's placement
/// + sizing arithmetic, and check the invariants that arithmetic must hold.
///
/// Returns the number of boxes inspected, so a caller can prove the read was
/// not vacuous.
fn inspect_boxes(w: &World, seen: &mut std::collections::BTreeSet<String>) -> usize {
    let mut n = 0;
    // The sparring caption is a placement record's box, not an emission.
    for b in w
        .battle
        .battle_tutorial_boxes_on_screen()
        .filter(|b| b.placed.is_none())
    {
        if !seen.insert(b.text.clone()) {
            continue;
        }
        let width: i16 = b
            .text
            .lines()
            .map(|l| l.chars().count() as i16 * 6)
            .max()
            .unwrap_or(0);
        let style = BoxStyle::from_raw(b.style)
            .unwrap_or_else(|| panic!("style {} outside the retail 0..=9 table", b.style));
        let (x, y, rw, rh) = b.rect(width).expect("a decodable style has a rect");
        let lines = b.lines();

        // The box is sized to its text: width straight through, height purely a
        // function of the rendered line count.
        assert_eq!(rw, width, "box width is the measured text width");
        assert_eq!(rh, lines * 14 - 4, "box height is lines*14 - 4");

        // Placement: centred styles put the text's centre on the 320-px stage
        // centre; the others sit at the fixed 0x10 left margin.
        if style.centred {
            assert_eq!(x, 0xA0 - width / 2, "centred style {}", b.style);
        } else {
            assert_eq!(x, 0x10, "left-margin style {}", b.style);
        }
        // A bottom-anchored style anchors the box's BOTTOM, not its top - the
        // reading that makes a two-line prompt grow upward instead of off the
        // bottom of the screen.
        match style.bottom_anchor {
            Some(base) => assert_eq!(y + rh, base, "bottom anchor of style {}", b.style),
            None => assert_eq!(y, 0x0E, "top-anchored style {}", b.style),
        }

        // `waits_for_input` is the emitter's `s4` latch, and the queue must
        // carry the same reading the style decodes to.
        assert_eq!(
            b.waits_for_input, style.waits_for_input,
            "queue disagrees with the style table on style {}",
            b.style
        );
        n += 1;
    }
    n
}

#[test]
fn a_primed_sparring_fight_raises_prompts_and_every_box_places_by_the_emitter() {
    let mut w = primed_world();
    walk_into_battle(&mut w);
    assert!(
        w.battle.tutorial.is_some(),
        "entering battle arms the primed machine"
    );
    assert_eq!(
        w.battle.battle_tutorial_lesson(),
        Some(TutorialLesson::Attacks),
        "the sparring fight opens on lesson 0"
    );

    // Let the round prompt open; the turn-start hook (state 30) fires once
    // its glide has landed. The sparring caption holds the round first; any
    // press dismisses it.
    let mut seen = std::collections::BTreeSet::new();
    let mut boxes = 0;
    for _ in 0..0x400 {
        boxes += inspect_boxes(&w, &mut seen);
        if boxes > 0 {
            break;
        }
        step_past_caption(&mut w);
    }
    assert!(boxes > 0, "the turn-start hook never raised a prompt");
    assert_eq!(
        w.battle.flow,
        BattleFlowState::TurnPrompt,
        "the first hook state is the round prompt"
    );

    // Walk the command flow forward by pad. Cross takes Begin off the round
    // prompt and then commits an Attack; each transition is a fresh hook state,
    // and every prompt it raises is inspected on the way through.
    // A prompt registers once its state's glide lands and stands until the
    // next edge, so each press waits out the glides with the pad idle.
    'walk: for _ in 0..0x100 {
        for _ in 0..40 {
            w.set_pad(0);
            let _ = w.tick();
            boxes += inspect_boxes(&w, &mut seen);
            if w.battle.tutorial.is_none() || w.mode != SceneMode::Battle {
                break 'walk;
            }
        }
        w.set_pad(InputState::mask_of([PadButton::Cross]));
        let _ = w.tick();
    }

    assert!(
        boxes >= 4,
        "the pad walk only ever saw {boxes} prompt boxes - the hook table is \
         not being reached"
    );
}

/// One idle tick pair, pressing Circle while the sparring caption (the one
/// queued box) is up - any press dismisses it.
fn step_past_caption(w: &mut World) {
    let pad = if w.battle.battle_tutorial_box_up() {
        InputState::mask_of([PadButton::Circle])
    } else {
        0
    };
    w.set_pad(pad);
    let _ = w.tick();
    w.set_pad(0);
    let _ = w.tick();
}

#[test]
fn a_prompt_on_screen_holds_nothing_and_the_flow_moves_under_it() {
    let mut w = primed_world();
    walk_into_battle(&mut w);
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..0x400 {
        if inspect_boxes(&w, &mut seen) > 0 {
            break;
        }
        step_past_caption(&mut w);
    }
    assert!(!seen.is_empty(), "no prompt raised");
    assert_eq!(w.battle.flow, BattleFlowState::TurnPrompt);
    // Both of the lesson's prompts stand for as long as nothing is pressed
    // - neither times out ...
    for _ in 0..600 {
        w.set_pad(0);
        let _ = w.tick();
    }
    assert_eq!(w.battle.flow, BattleFlowState::TurnPrompt);
    assert_eq!(w.battle.battle_tutorial_boxes_on_screen().count(), 2);
    assert!(
        !w.battle.battle_tutorial_box_up(),
        "no 967 prompt parks the loop"
    );
    // ... and one Left takes `Begin` straight through them
    // (`s5_tetsu_battle`: `0x1E -> 0x28` on a single Left).
    w.set_pad(InputState::mask_of([PadButton::Left]));
    let _ = w.tick();
    w.set_pad(0);
    let _ = w.tick();
    assert_eq!(w.battle.flow, BattleFlowState::CategoryMenu);
}

#[test]
fn a_hook_fires_once_per_entry_into_its_flow_state() {
    // The dispatcher half on its own: re-entering the same state without an
    // intervening `enter_flow_state` must not re-emit (the `ctx[+0x6AE]`
    // one-shot latch), and re-arming it must.
    let mut t = BattleTutorial::new();
    let first = t.tick(BattleFlowState::TurnPrompt.raw());
    assert!(
        !first.emission.boxes.is_empty(),
        "the turn-start hook emits on first entry"
    );
    let second = t.tick(BattleFlowState::TurnPrompt.raw());
    assert!(
        second.emission.boxes.is_empty(),
        "latched: a second tick in the same state must not re-emit"
    );
    t.enter_flow_state();
    let third = t.tick(BattleFlowState::TurnPrompt.raw());
    assert_eq!(
        third.emission.boxes, first.emission.boxes,
        "re-entering the state re-arms the same hook"
    );

    // The box-up guard suppresses the dispatcher entirely.
    t.enter_flow_state();
    t.box_up = true;
    assert!(
        t.tick(BattleFlowState::CategoryMenu.raw())
            .emission
            .boxes
            .is_empty(),
        "a box on screen suppresses the whole dispatch"
    );
}

#[test]
fn the_style_table_covers_the_retail_range_and_nothing_else() {
    // The emitter's jump table is 10 entries; anything past it is the retail
    // fall-through with no placement applied.
    for raw in 0u8..=9 {
        let s = BoxStyle::from_raw(raw).expect("style inside the table");
        // Styles 2..=7 are the waiting arms; 0/1/8/9 self-dismiss. `s4` is
        // initialised to 1 and only those four clear it.
        assert_eq!(
            s.waits_for_input,
            (2..=7).contains(&raw),
            "wait latch of style {raw}"
        );
        // Odd styles are the centred arms of each pair.
        assert_eq!(s.centred, raw % 2 == 1, "centring of style {raw}");
    }
    for raw in 10u8..=32 {
        assert!(
            BoxStyle::from_raw(raw).is_none(),
            "style {raw} is past the jump table"
        );
    }
}
