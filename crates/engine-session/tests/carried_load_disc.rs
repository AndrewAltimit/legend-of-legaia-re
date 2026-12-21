//! A load behind the loading window keeps the music that was playing, then
//! hands it to the loaded scene.
//!
//! The window is a port enhancement (`legaia_engine_screens::load_window`):
//! retail is black there, and a host in the retail-faithful mode, a scripted
//! run or a harness calls none of the session methods tested here. Driven
//! over the device-free `TestAudioSink`. Disc-gated: skips and passes when
//! `LEGAIA_DISC_BIN` is unset.

use legaia_engine_audio::{SPU_INTERNAL_RATE, TestAudioSink};
use legaia_engine_session::session::FieldLiveOpts;
use legaia_engine_session::{BootConfig, BootSession};

type Session = BootSession<TestAudioSink>;

/// Frames of the launch's ramp and the launch frame itself.
const LEAVE_FRAMES: u32 = 19;

fn session() -> Option<Session> {
    let disc = std::env::var_os("LEGAIA_DISC_BIN")?;
    let host =
        legaia_engine_scene_host::scene_host::SceneHost::open_disc(std::path::Path::new(&disc))
            .expect("open disc");
    let mut s = BootSession::from_host(host, None, &BootConfig::default(), || {
        Ok(TestAudioSink::new(SPU_INTERNAL_RATE))
    })
    .expect("boot session");
    assert!(s.start_title_bgm(), "the title theme starts");
    for _ in 0..30 {
        s.step_audio_frame();
        render(&s);
    }
    Some(s)
}

/// One video frame of sound: its peak.
fn render(s: &Session) -> i32 {
    let d = s.bgm.as_ref().expect("audio");
    i32::from(d.audio().render_video_frame().peak)
}

const TITLE: u16 = legaia_engine_system::music_labels::TITLE_THEME_BGM_ID;

/// Hold the window for `frames`, checking the theme plays on at one level.
fn hold(s: &mut Session, frames: u32) -> u8 {
    s.step_carried_load();
    s.step_carried_load();
    let level = s.bgm.as_ref().expect("audio").duck_level();
    for f in 0..frames {
        s.step_carried_load();
        let d = s.bgm.as_ref().expect("audio");
        assert_eq!(d.last_started, Some(TITLE), "one track only (f{f})");
        assert!(d.is_playing(), "the theme plays under the window (f{f})");
        assert_eq!(d.duck_level(), level, "at one level (f{f})");
        assert!(render(s) > 8, "and is heard (f{f})");
    }
    level
}

/// Let the window go: the levels the theme fades through, up to the frame it
/// hands over.
fn leave(s: &mut Session) -> Vec<u8> {
    s.release_carried_load();
    let mut levels = Vec::new();
    for _ in 0..LEAVE_FRAMES + 5 {
        s.tick().expect("tick");
        s.step_audio_frame();
        render(s);
        if s.host.world.launch_fade.is_none() {
            return levels;
        }
        let d = s.bgm.as_ref().expect("audio");
        assert_eq!(d.last_started, Some(TITLE), "nothing starts under the fade");
        levels.push(d.duck_applied());
    }
    panic!("the launch never handed over");
}

fn assert_fades_out(levels: &[u8], from: u8) {
    assert!(levels.len() as u32 <= LEAVE_FRAMES, "{levels:?}");
    assert!(levels[0] <= from, "it never swells: {from} {levels:?}");
    assert!(levels.windows(2).all(|w| w[1] <= w[0]), "{levels:?}");
    let steepest = levels.windows(2).map(|w| w[0] - w[1]).max();
    assert!(steepest <= Some(16), "a fade, not a cut: {levels:?}");
    assert!(*levels.last().unwrap() <= 16, "{levels:?}");
}

#[test]
fn a_new_game_behind_the_window_carries_the_theme_and_plays_the_same_opening() {
    let Some(mut s) = session() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let opts = FieldLiveOpts::default();
    s.begin_carried_load();
    assert!(s.start_new_game(&opts).is_some());
    let level = hold(&mut s, 120);
    assert_eq!(level, 254, "retail's own launch level");
    assert_fades_out(&leave(&mut s), level);
    let d = s.bgm.as_ref().expect("audio");
    assert!(!d.launch_holding(), "the opening's commands are released");
    assert_ne!(d.duck_level(), 0, "the field opens at the rested level");

    // The same New Game with no window, and the pad's skip of the wait: the
    // window changes no draw of the random stream.
    let mut plain = session().expect("disc");
    assert!(plain.start_new_game(&opts).is_some());
    while plain.host.world.launch_fade.is_some() {
        plain.tick().expect("tick");
        plain.step_audio_frame();
    }
    for t in 0..240 {
        assert_eq!(s.host.world.rng_state, plain.host.world.rng_state, "t{t}");
        s.tick().expect("tick");
        plain.tick().expect("tick");
    }
}

#[test]
fn a_card_load_behind_the_window_hands_the_theme_to_the_scenes_own_track() {
    let Some(mut s) = session() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let resting = s.bgm.as_ref().expect("audio").duck_level();
    s.begin_carried_load();
    land_rikuroa(&mut s);
    let level = hold(&mut s, 120);
    assert_eq!(
        level, resting,
        "a load's hold does not swell what it carries"
    );
    assert_fades_out(&leave(&mut s), level);
    let own = next_track(&mut s);

    let mut plain = session().expect("disc");
    land_rikuroa(&mut plain);
    assert_eq!(
        own,
        next_track(&mut plain),
        "the track a load always starts"
    );
}

/// Land a save in `rikuroa` the way both hosts do, with what they ask of the
/// music as it lands.
fn land_rikuroa(s: &mut Session) {
    use legaia_engine_scene_host::scene_host::BgmDirector;
    let save = legaia_save::SaveFile {
        party: legaia_save::Party::zeroed(1),
        ..Default::default()
    };
    let landing = s.resume_save(save, "rikuroa", &FieldLiveOpts::default());
    assert!(landing.entered_scene());
    let bgm = s.bgm.as_mut().expect("audio");
    bgm.stop();
    bgm.rest_audio_level();
    let _ = s.restore_field_bgm();
}

/// The track that follows the title theme.
fn next_track(s: &mut Session) -> u16 {
    for _ in 0..240 {
        s.tick().expect("tick");
        s.step_audio_frame();
        render(s);
        let d = s.bgm.as_ref().expect("audio");
        if let Some(id) = d.last_started.filter(|&id| id != TITLE)
            && d.is_playing()
        {
            return id;
        }
    }
    panic!("no track follows the theme");
}

#[test]
fn a_failed_load_leaves_the_theme_playing_and_drops_what_it_asked_for() {
    let Some(mut s) = session() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    s.begin_carried_load();
    {
        use legaia_engine_scene_host::scene_host::BgmDirector;
        s.bgm.as_mut().expect("audio").stop();
    }
    hold(&mut s, 10);
    s.cancel_carried_load();
    for _ in 0..60 {
        s.step_audio_frame();
        let d = s.bgm.as_ref().expect("audio");
        assert!(d.is_playing() && !d.launch_holding());
        assert_eq!(d.last_started, Some(TITLE));
        assert!(render(&s) > 8);
    }
}
