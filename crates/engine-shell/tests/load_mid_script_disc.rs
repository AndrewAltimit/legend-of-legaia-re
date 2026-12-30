//! A save loaded, or a scene picked, while the game is in the middle of
//! something: the opening, a door's fade, the start of a fight. The scene it
//! lands in runs as it does with nothing before it. Skips without
//! `LEGAIA_DISC_BIN`.

use std::path::{Path, PathBuf};

use legaia_engine_shell::window::HeadlessPlayWindow;

fn disc() -> Option<PathBuf> {
    std::env::var_os("LEGAIA_DISC_BIN").map(PathBuf::from)
}

fn scene(w: &HeadlessPlayWindow) -> Option<&str> {
    w.session().host.scene.as_ref().map(|s| s.name.as_str())
}

/// A save made standing in Rim Elm.
fn town_save(disc: &Path, dir: &Path) -> PathBuf {
    let mut w = HeadlessPlayWindow::open_in(disc, "town01", &dir.join("made")).expect("open");
    w.display_frame(0, 60);
    w.session_mut().host.world.party.money = 777;
    w.export_session().expect("export")
}

/// Load `save` over `w` and play on: Rim Elm, the player free to walk.
fn load_and_walk(w: &mut HeadlessPlayWindow, save: &Path) {
    w.drop_file(save);
    let notice = w.notice().unwrap_or_default().to_string();
    assert!(notice.starts_with("Save loaded"), "{notice}");
    assert_free_in_rim_elm(w);
    assert_eq!(w.session().host.world.party.money, 777);
}

fn assert_free_in_rim_elm(w: &mut HeadlessPlayWindow) {
    for _ in 0..200 {
        w.display_frame(0, 1);
    }
    let world = &w.session().host.world;
    assert!(
        !world.cutscene_timeline_active() && !world.host_save_mid_script(),
        "no script of what was left behind holds the player"
    );
    assert_eq!(scene(w), Some("town01"), "nothing carried the party on");
}

#[test]
fn a_save_loaded_during_the_opening_does_not_play_the_opening_on() {
    let Some(disc) = disc() else { return };
    let dir = tempfile::tempdir().expect("tempdir");
    let save = town_save(&disc, dir.path());
    let mut w = HeadlessPlayWindow::open_in(&disc, "opdeene", &dir.path().join("w")).expect("open");
    w.display_frame(0, 60);
    assert!(w.session().host.world.host_save_mid_script());
    load_and_walk(&mut w, &save);
}

#[test]
fn a_scene_picked_during_the_opening_is_that_scene() {
    let Some(disc) = disc() else { return };
    let dir = tempfile::tempdir().expect("tempdir");
    let mut w = HeadlessPlayWindow::open_in(&disc, "opdeene", &dir.path().join("w")).expect("open");
    w.display_frame(0, 60);
    assert!(w.scenes_go_to("town01"), "the page lists Rim Elm");
    assert_free_in_rim_elm(&mut w);
}

#[test]
fn a_save_loaded_while_a_door_fades_stays_where_it_was_made() {
    let Some(disc) = disc() else { return };
    let dir = tempfile::tempdir().expect("tempdir");
    let save = town_save(&disc, dir.path());
    let mut w = HeadlessPlayWindow::open_in(&disc, "map01", &dir.path().join("w")).expect("open");
    w.display_frame(0, 60);
    w.session_mut().host.world.pending_named_scene_transition = Some(("town0c".into(), 23, 39, 0));
    w.display_frame(0, 2);
    assert!(w.session().host.world.scene_transition_hold.is_some());
    load_and_walk(&mut w, &save);
}

/// A fight that was starting keyed the field music off. The next fight after
/// the load keys it off again.
#[test]
fn a_save_loaded_as_a_fight_starts_drops_the_fight() {
    let Some(disc) = disc() else { return };
    let dir = tempfile::tempdir().expect("tempdir");
    let save = town_save(&disc, dir.path());
    let mut w = HeadlessPlayWindow::open_in(&disc, "map01", &dir.path().join("w")).expect("open");
    w.display_frame(0, 60);
    w.session_mut()
        .host
        .world
        .force_battle_here()
        .expect("a fight on the world map");
    for _ in 0..60 {
        if w.session().host.world.field_music_off_for_intro() {
            break;
        }
        w.display_frame(0, 1);
    }
    assert!(w.session().host.world.field_music_off_for_intro());
    assert_ne!(
        w.session().host.world.mode,
        legaia_engine_mode::mode::SceneMode::Battle
    );
    load_and_walk(&mut w, &save);
    assert!(!w.session().host.world.field_music_off_for_intro());
}
