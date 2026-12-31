//! Keys pressed at the one moment nobody tries by hand. Each case once left
//! the player stuck; the window soak (`soak_harness`) found them. Skips
//! without `LEGAIA_DISC_BIN`.

use std::path::{Path, PathBuf};

use legaia_engine_mode::mode::SceneMode;
use legaia_engine_shell::window::HeadlessPlayWindow;

fn disc() -> Option<PathBuf> {
    std::env::var_os("LEGAIA_DISC_BIN").map(PathBuf::from)
}

fn rim_elm(disc: &Path, dir: &Path) -> HeadlessPlayWindow {
    let mut w = HeadlessPlayWindow::open_in(disc, "town01", dir).expect("open");
    w.display_frame(0, 60);
    w
}

/// `Ctrl+N` asks for a character's name. Pressed in the frames the pause menu
/// takes to open, it put the prompt behind the menu, and each waited for the
/// other.
#[test]
fn the_name_key_while_the_pause_menu_opens_does_not_lock_both() {
    let Some(disc) = disc() else { return };
    let dir = tempfile::tempdir().expect("tempdir");
    let mut opening = 0;
    for ticks_between in 0..24 {
        let mut w = rim_elm(&disc, dir.path());
        w.press_key("Space");
        w.input_frame(ticks_between);
        opening += u32::from(w.session().field_menu.is_some());
        w.press_key("Ctrl+N");
        for _ in 0..60 {
            w.input_frame(1);
        }
        assert!(
            !(w.session().field_menu.is_some() && w.session().host.world.name_entry_active()),
            "both open, {ticks_between} ticks after the menu key"
        );
    }
    assert!(opening > 0, "no press landed on an opening menu");
}

/// A talk's record can stand the hidden player off the map until its end
/// (Rim Elm's tour). A quick save made meanwhile loaded a player inside a
/// wall.
#[test]
fn a_quick_save_waits_for_a_talk_to_end() {
    let Some(disc) = disc() else { return };
    let dir = tempfile::tempdir().expect("tempdir");
    let mut w = rim_elm(&disc, dir.path());
    let world = &mut w.session_mut().host.world;
    world.start_inline_dialogue(vec![0x1F, b'H', b'i', 0x00]);
    let why = w.quick_save().expect_err("a save during a talk");
    assert!(why.contains("not during a talk"), "{why}");
    w.session_mut().host.world.dialog.inline = None;
    w.input_frame(1);
    w.quick_save().expect("a save after it");
}

/// `Ctrl+G` shows a summon's creature in a fight. The creature belongs to no
/// cast, and the next real summon must play through all the same.
#[test]
fn a_summon_after_the_creature_key_clears_the_seat() {
    let Some(disc) = disc() else { return };
    let dir = tempfile::tempdir().expect("tempdir");
    let mut w = HeadlessPlayWindow::open_in(&disc, "map01", dir.path()).expect("open");
    w.display_frame(0, 60);
    w.arm_battle("first");
    for _ in 0..4000 {
        w.input_frame(1);
        if w.session().host.world.mode == SceneMode::Battle {
            break;
        }
    }
    assert_eq!(w.session().host.world.mode, SceneMode::Battle);
    w.display_frame(0, 120);
    w.press_key("Ctrl+G");
    w.input_frame(1);
    let world = &mut w.session_mut().host.world;
    let seat = world.casting.summon_actor_slot.expect("the key's creature");
    world.stage_spell_anim_trigger(0, 0x8C);
    assert!(!world.actors[usize::from(seat)].active, "off the seat");
    // While a cast is in flight the key leaves its creature alone.
    w.press_key("Ctrl+G");
    assert_eq!(w.session().host.world.casting.summon_actor_slot, None);
}

/// Into a fight on the world map, up to its first command menu.
fn into_a_fight(disc: &Path, dir: &Path) -> HeadlessPlayWindow {
    let mut w = HeadlessPlayWindow::open_in(disc, "map01", dir).expect("open");
    w.display_frame(0, 60);
    w.arm_battle("first");
    for _ in 0..4000 {
        w.input_frame(1);
        let world = &w.session().host.world;
        if world.mode == SceneMode::Battle && world.battle.command.is_some() {
            return w;
        }
    }
    panic!("no fight started");
}

/// Auto-battle switched on while a command menu is open: the menu takes its
/// command, and the rest of the party strikes by itself. The fight then
/// played turn after turn with nobody acting.
#[test]
fn auto_battle_switched_on_in_a_menu_ends_the_fight() {
    let Some(disc) = disc() else { return };
    let dir = tempfile::tempdir().expect("tempdir");
    let mut w = into_a_fight(&disc, dir.path());
    w.tools_press("Auto-battle").expect("the row");
    for t in 0..60_000 {
        // Confirm whatever still asks: Begin, Attack, the target.
        w.set_controller(if t % 16 < 4 { 0x4000 } else { 0 });
        w.input_frame(1);
        if w.session().host.world.mode != SceneMode::Battle {
            return;
        }
    }
    panic!("the fight did not end");
}

/// The Tools page's *Party* row waits for the fight to end.
#[test]
fn the_party_row_leaves_a_fight_alone() {
    let Some(disc) = disc() else { return };
    let dir = tempfile::tempdir().expect("tempdir");
    let mut w = into_a_fight(&disc, dir.path());
    let party = w.session().host.world.party.party_count;
    let note = w.tools_press("Party").expect("the row");
    assert_eq!(note.as_deref(), Some("Finish the fight first."));
    assert_eq!(w.session().host.world.party.party_count, party);
}
