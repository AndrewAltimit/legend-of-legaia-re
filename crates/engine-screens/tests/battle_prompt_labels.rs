//! The command cluster's plates and their words answer to one gate
//! (`legaia_engine_battle_hud::battle_box_up`). A field record parked on its
//! own message box when the fight opens - the arena's referee count under a
//! Muscle Dome leg - shows no box on the battle's screen, so the plates stand
//! and their words must stand on them.

use legaia_engine_battle::battle_hud_state::BattleHud;
use legaia_engine_battle_menus::battle_input::BattleCommandSession;
use legaia_engine_core::world::{Actor, World};
use legaia_engine_dialog::dialog::OwnedDialogPanel;
use legaia_engine_field::cutscene_timeline::CutsceneTimeline;
use legaia_engine_screens::battle_screens::{BattleScreenInputs, battle_text_layer};

fn at_the_round_prompt() -> World {
    let mut w = World::new();
    while w.actors.len() < 4 {
        w.actors.push(Actor::default());
    }
    w.load_party(legaia_save::Party::zeroed(4));
    w.mode = legaia_engine_mode::mode::SceneMode::Battle;
    w.battle.command = Some(BattleCommandSession::new_round_open(0, 0, false));
    w
}

fn texts(w: &World) -> usize {
    let font = legaia_font::synthetic_for_tests();
    battle_text_layer(
        &BattleScreenInputs {
            world: w,
            hud: &BattleHud::new(),
            font: &font,
            chrome: None,
            badges: None,
            solid_src: None,
        },
        None,
        640,
        480,
    )
    .texts
    .len()
}

#[test]
fn a_parked_field_record_leaves_the_prompt_its_words() {
    let clear = texts(&at_the_round_prompt());
    let mut w = at_the_round_prompt();
    let bytes = vec![0x1F, b'a', 0x00, 0x48];
    let mut record = CutsceneTimeline::new(bytes.clone(), 0);
    record.dialog = Some(OwnedDialogPanel::at_segment(std::sync::Arc::new(bytes), 0));
    w.field_vm.helper_contexts.push(record);
    assert!(w.dialogue_owns_input());
    assert!(legaia_engine_battle_hud::battle_command_chips(&w).is_some());
    assert_eq!(texts(&w), clear);

    // A box over the fight takes the plates and the words together.
    w.start_inline_dialogue(vec![0x1F, b'a', 0x00]);
    assert!(legaia_engine_battle_hud::battle_command_chips(&w).is_none());
    assert!(texts(&w) < clear);
}
