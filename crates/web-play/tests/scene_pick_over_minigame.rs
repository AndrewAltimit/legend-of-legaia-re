//! The scene list over a live minigame or the pause menu, and where a pick seats the party.
//! Disc-gated: skipped when `LEGAIA_DISC_BIN` is unset.

#![cfg(not(target_arch = "wasm32"))]

use legaia_engine_scene_host::scene_host::PickerSeat;
use legaia_web_play::runtime::LegaiaRuntime;

fn loaded_runtime() -> Option<LegaiaRuntime> {
    let disc = std::env::var("LEGAIA_DISC_BIN").ok()?;
    let bytes = std::fs::read(disc).ok()?;
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(bytes, String::new()).ok()?;
    Some(rt)
}

/// A scene picked from inside a minigame comes up as itself: the page's
/// minigame layer closes and the world holds no session.
#[test]
fn a_scene_picked_in_a_minigame_leaves_it() {
    let Some(mut rt) = loaded_runtime() else {
        eprintln!("LEGAIA_DISC_BIN unset - skipping");
        return;
    };
    for sub in [0u8, 3, 4, 5] {
        rt.enter_field("town01").expect("town01");
        for _ in 0..4 {
            rt.tick_frame().expect("tick");
        }
        if sub == 0 {
            assert!(rt.play_fishing_start(), "fishing");
        } else {
            assert!(rt.play_mg_debug_warp(sub), "minigame {sub}");
        }
        for _ in 0..240 {
            rt.tick_frame().expect("tick");
        }
        let mode = |rt: &LegaiaRuntime| rt.debug_session().unwrap().host.world.mode;
        assert_ne!(
            mode(&rt),
            legaia_engine_mode::mode::SceneMode::Field,
            "minigame {sub} is up"
        );
        rt.enter_field("map01").expect("map01");
        rt.tick_frame().expect("tick");
        let world = &rt.debug_session().unwrap().host.world;
        assert_eq!(world.mode, legaia_engine_mode::mode::SceneMode::WorldMap);
        let m = &world.minigames;
        assert!(
            m.fishing.is_none()
                && m.slot_machine.is_none()
                && m.baka_fighter.is_none()
                && m.muscle_dome.is_none()
                && m.scene_backup.is_none(),
            "minigame {sub} left a session behind"
        );
        assert!(
            rt.play_mg_caption_json().contains("\"game\":null"),
            "minigame {sub}: caption"
        );
    }
}

/// A scene picked over the open pause menu comes up without it, and runs.
#[test]
fn a_scene_picked_over_the_pause_menu_closes_it() {
    let Some(mut rt) = loaded_runtime() else {
        eprintln!("LEGAIA_DISC_BIN unset - skipping");
        return;
    };
    rt.enter_field("town01").expect("town01");
    for _ in 0..120 {
        rt.tick_frame().expect("tick");
    }
    rt.play_menu_open();
    assert!(rt.play_menu_is_open(), "the menu opens in town01");
    rt.enter_field("map01").expect("map01");
    assert!(!rt.play_menu_is_open(), "the menu is still up");
    rt.tick_frame().expect("tick");
    assert_eq!(
        rt.debug_session().unwrap().host.world.mode,
        legaia_engine_mode::mode::SceneMode::WorldMap
    );
}

/// A scene no door seats the party in takes the engine's own seat, cold or
/// from its table, as the native window does: the page moves nobody. `juui1`
/// is the case that parted, its tunnel nowhere on the page's picture.
#[test]
fn a_seat_without_a_door_is_the_engines_own() {
    let Some(mut rt) = loaded_runtime() else {
        eprintln!("LEGAIA_DISC_BIN unset - skipping");
        return;
    };
    for (scene, cold) in [("town0b", true), ("urudre1", true), ("juui1", false)] {
        rt.enter_field(scene).expect(scene);
        let host = &rt.debug_session().unwrap().host;
        let seat = match host.picker_seat() {
            Some(PickerSeat::ColdFallback { seat, .. }) if cold => *seat,
            Some(PickerSeat::Override { seat, .. }) if !cold => *seat,
            other => panic!("{scene}: {other:?}"),
        };
        let slot = host.world.player_actor_slot.expect("a lead") as usize;
        let m = &host.world.actors[slot].move_state;
        assert_eq!((m.world_x, m.world_z), seat, "{scene}");
    }
}
