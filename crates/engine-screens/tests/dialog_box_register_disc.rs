//! Disc-gated: the reading box draws where, and in the frame, op `0x4F` left
//! the scene block's box register.
//!
//! The pager `FUN_801D84D0` reads three halfwords of the scene control block
//! each frame: the frame style `+0x10` (`0x801D9958`: `1` draws no frame)
//! and the box origin `+0x12` / `+0x14` (`0x801D96B0`, `0x801D9798`,
//! `0x801D99D8`). The scene reset `FUN_8003A024` stores `0` / `0x26` / `0x10`
//! and field-VM op `0x4F` stores its three operand bytes
//! (`0x801E0C0C..0x801E0C38`). The opening's cards are `4F 01 38 5A`:
//! frameless text at `(0x38, 0x5A)`, in `opurud` `P2[9]` and `map01`
//! `P2[38]`, neither of which puts the register back before its scene ends.
//!
//! The test cold-boots NEW GAME and lets the opening chain run with no input
//! through `SceneHost::tick`, reading the snapshot both play hosts draw their
//! box from on every vsync. No disc text is asserted.

use std::collections::BTreeSet;
use std::path::PathBuf;

use legaia_engine_field::dialog_state::DialogBoxRegister;
use legaia_engine_scene_host::scene_host::SceneHost;
use legaia_engine_screens::dialog_screens;

fn extracted_dir() -> Option<PathBuf> {
    ["extracted", "../extracted", "../../extracted"]
        .iter()
        .map(PathBuf::from)
        .find(|d| d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists())
}

/// The opening cards' register: `4F 01 38 5A`.
const CARD: DialogBoxRegister = DialogBoxRegister {
    style: 1,
    x: 0x38,
    y: 0x5A,
};

#[test]
fn the_opening_cards_draw_frameless_at_their_scripted_origin() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing - run `legaia-extract` first");
        return;
    };
    let mut host = SceneHost::open_extracted(&extracted).expect("open SceneHost");
    host.world.begin_new_game();
    host.enter_field_scene(legaia_game_tables::new_game::OPENING_CUTSCENE_SCENE, 0)
        .expect("enter the opening");
    assert_eq!(
        host.world.dialog.box_register,
        DialogBoxRegister::SCENE_RESET
    );

    // Every (scene, origin, skin) a box with text was drawn in, and the
    // register each scene was entered on.
    let mut boxes: BTreeSet<(String, (i32, i32), Option<u16>)> = BTreeSet::new();
    let mut entered: Vec<(String, DialogBoxRegister)> = Vec::new();
    let mut last = host.world.active_scene_label.clone();
    for _ in 0..120_000 {
        let _ = host.tick();
        let scene = host.world.active_scene_label.clone();
        if scene != last {
            entered.push((scene.clone(), host.world.dialog.box_register));
            last = scene.clone();
        }
        if let Some(snap) = dialog_screens::dialog_snapshot(&host.world, None)
            && !snap.page.is_empty()
        {
            // The layout, the chrome and the text all hang off the
            // snapshot's pair.
            let lay = dialog_screens::dialog_stage_layout(&snap);
            assert_eq!((lay.main.0, lay.main.1), snap.box_origin);
            boxes.insert((scene.clone(), snap.box_origin, snap.box_skin));
        }
        if scene == "town01" {
            break;
        }
    }
    assert_eq!(last, "town01", "the opening chain reaches Rim Elm");

    let card = (i32::from(CARD.x), i32::from(CARD.y));
    for scene in ["opurud", "map01"] {
        assert!(
            boxes.contains(&(scene.to_string(), card, None)),
            "{scene}'s card draws frameless at (0x38, 0x5A): {boxes:?}"
        );
        assert!(
            !boxes
                .iter()
                .any(|(s, origin, _)| s == scene && *origin == (0x26, 0x10)),
            "{scene} draws no box at the reset origin: {boxes:?}"
        );
    }
    // The scene reset puts the register back: neither record does.
    for (scene, reg) in &entered {
        assert_eq!(
            *reg,
            DialogBoxRegister::SCENE_RESET,
            "{scene} is entered on the reset register"
        );
    }
    assert!(entered.iter().any(|(s, _)| s == "map01"));
}
