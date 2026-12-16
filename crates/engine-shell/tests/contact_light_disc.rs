//! Disc-gated: the contact shadows' key light stands above the scene in view
//! space under every camera the play window draws with.
//!
//! The march takes the light's direction in the staged camera's own frame,
//! and a sign lost there still draws: the light shines up through the floor,
//! the ground under a character takes no shadow and the undersides of the
//! scenery darken. So the sign is read off each camera path itself - the
//! follow camera of a town and an interior, the overworld's, a scripted
//! shot's, the `F3` debug orbit's and a battle's.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_mode::mode::SceneMode;
use legaia_engine_shell::window::HeadlessPlayWindow;

/// Every mood's key light is well above the horizon, and every camera here
/// looks level or down, so the light stays in the upper half of the view; with
/// the sign lost it points well below (`-0.9` and under on the follow camera).
fn assert_from_above(w: &mut HeadlessPlayWindow, path: &str) {
    let l = w.contact_light_view();
    eprintln!("{path}: light {l:?}");
    assert!(l[3] > 0.0, "{path}: no key light {l:?}");
    assert!(l[1] > 0.1, "{path}: the light is not above the view {l:?}");
}

#[test]
fn the_contact_light_stands_above_every_camera() {
    let Ok(disc) = std::env::var("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN not set");
        return;
    };
    let disc = std::path::Path::new(&disc);
    let open = |scene: &str| {
        let mut w = HeadlessPlayWindow::open(disc, scene).expect("open the window");
        for _ in 0..60 {
            w.display_frame(0, 1);
        }
        w
    };

    let mut town = open("town01");
    assert!(!town.scripted_shot());
    assert_from_above(&mut town, "town01 follow");
    assert!(town.press_key("F3"));
    town.display_frame(0, 1);
    assert_from_above(&mut town, "town01 F3 orbit");
    assert!(town.press_key("F3"));

    assert!(town.session_mut().play_scene_record(2, 20));
    for _ in 0..30 {
        town.display_frame(0, 1);
    }
    assert!(town.scripted_shot(), "the record stages no shot");
    assert_from_above(&mut town, "town01 P2[20] shot");

    // Through Vahn's front door.
    let mut house = open("town01");
    house.session_mut().host.world.debug_seat_player(4824, 3110);
    for _ in 0..300 {
        house.display_frame(0x0010, 1);
    }
    assert_from_above(&mut house, "town01 interior");

    let mut map = open("map01");
    assert!(map.session().host.world.shows_overworld());
    assert_from_above(&mut map, "map01 overworld");
    let world = &mut map.session_mut().host.world;
    let row = world.first_rollable_formation_id().expect("a formation");
    assert!(world.force_encounter(row));
    for _ in 0..400 {
        map.display_frame(0, 1);
    }
    assert_eq!(map.session().host.world.mode, SceneMode::Battle);
    assert_from_above(&mut map, "map01 battle");
}
