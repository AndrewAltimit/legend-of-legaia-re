//! The play page's half of the loading window: when the engine lets it open,
//! what it answers through a load's life, and that a New Game or a resume
//! entered in two calls is the one entered in one. Disc-gated tests skip and
//! pass when `LEGAIA_DISC_BIN` is unset.

use crate::runtime::LegaiaRuntime;

fn loaded() -> Option<LegaiaRuntime> {
    let disc = std::env::var_os("LEGAIA_DISC_BIN")?;
    let bytes = std::fs::read(disc).ok()?;
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(bytes, String::new()).expect("load_disc");
    Some(rt)
}

fn open(rt: &LegaiaRuntime, now: f64) -> bool {
    let d: serde_json::Value =
        serde_json::from_str(&rt.play_load_draws_json(now, 960, 720)).unwrap();
    d["open"].as_bool().unwrap()
}

#[test]
fn the_window_opens_only_for_a_long_load_and_never_in_the_faithful_mode() {
    let mut rt = LegaiaRuntime::new();
    assert!(rt.play_load_window_allowed());
    rt.set_retail_mode(true);
    assert!(!rt.play_load_window_allowed());
    rt.set_retail_mode(false);

    assert!(!rt.play_load_begin(0.0, "", 100.0), "too short to show");
    assert!(!open(&rt, 0.0));
    assert_eq!(rt.play_load_frame(0.0), "idle");

    assert!(rt.play_load_begin(0.0, "Somewhere", -1.0), "unknown shows");
    assert!(open(&rt, 0.0));
    assert_eq!(rt.play_load_frame(5_000.0), "hold");
    rt.play_load_done();
    assert_eq!(rt.play_load_frame(5_016.0), "leave");
    assert!(open(&rt, 5_100.0));
    assert_eq!(rt.play_load_frame(5_400.0), "idle");
    assert!(!open(&rt, 5_400.0));
}

/// A room's other players do not stop for a load, so it runs in one call.
#[test]
fn a_room_never_shows_the_window() {
    use legaia_netplay::protocol::RoomCode;
    use legaia_netplay::transport::loopback::{LinkConditions, SimClock, link};
    let mut rt = LegaiaRuntime::new();
    assert!(rt.play_load_window_allowed());
    let clock = SimClock::new();
    let (near, _far) = link(
        &clock,
        LinkConditions::default(),
        LinkConditions::default(),
        1,
    );
    let code = RoomCode::parse("ABC234").expect("a room code");
    rt.debug_join_room(Box::new(near), code);
    assert!(!rt.play_load_window_allowed());
}

#[test]
fn a_failure_stays_until_dismissed_and_a_dismissed_load_is_gone() {
    let mut rt = LegaiaRuntime::new();
    assert!(rt.play_load_window_allowed());
    assert!(rt.play_load_begin(0.0, "", -1.0));
    rt.play_load_fail("The scene of this save did not load.");
    assert_eq!(rt.play_load_frame(60_000.0), "failed");
    assert!(open(&rt, 60_000.0));
    rt.play_load_dismiss();
    assert_eq!(rt.play_load_frame(60_001.0), "idle");
    assert!(!open(&rt, 60_001.0));
}

/// The opening entered whole and in two calls, then ticked side by side.
#[test]
fn a_split_new_game_is_the_whole_one() {
    let (Some(mut whole), Some(mut split)) = (loaded(), loaded()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    whole.play_new_game().expect("whole");
    split.play_load_split_entry();
    split.play_new_game().expect("split");
    assert!(split.field.is_none(), "the render state is still to build");
    split.play_load_build_render_state().expect("second half");
    assert!(split.field.is_some());
    assert_eq!(whole.field_vram_bytes(), split.field_vram_bytes());
    for t in 0..400 {
        for rt in [&mut whole, &mut split] {
            rt.set_pad(0);
            rt.tick_frame().expect("tick");
        }
        assert_eq!(whole.state_json(), split.state_json(), "t{t}");
        assert_eq!(
            whole.scene_host.host().unwrap().world.rng_state,
            split.scene_host.host().unwrap().world.rng_state,
            "t{t}"
        );
    }
}

/// A card's save landed whole and in two calls.
#[test]
fn a_split_resume_is_the_whole_one() {
    let (Some(mut whole), Some(mut split)) = (loaded(), loaded()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let save = || legaia_save::SaveFile {
        party: legaia_save::Party::zeroed(2),
        ..Default::default()
    };
    whole.park_loaded_save(save(), "rikuroa");
    whole.play_resume_save().expect("whole");
    split.park_loaded_save(save(), "rikuroa");
    split.play_load_split_entry();
    split.play_resume_save().expect("split");
    split.play_load_build_render_state().expect("second half");
    for t in 0..240 {
        for rt in [&mut whole, &mut split] {
            rt.set_pad(0);
            rt.tick_frame().expect("tick");
        }
        assert_eq!(whole.state_json(), split.state_json(), "t{t}");
    }
}
