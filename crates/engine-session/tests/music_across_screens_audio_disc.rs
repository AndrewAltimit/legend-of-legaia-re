//! The scene's music across the screens that leave it: the right track, at the
//! right level, on the way back.
//!
//! A field script turns the music down with op `4C 4D` and stops it with the
//! timed release (`FUN_800267A8`). The pause menu and a shop leave the level
//! where the scene put it. A door and a movie's hand-off land in the MAN
//! loader, whose ordinary arm resets the ramp pool (`0x8003B854..0x8003B898`)
//! and stores the configured level (`0x8003B6B4`), so the next scene's track
//! opens at full however far the old one had faded. A fight's return is
//! `battle_return_audio_disc`'s, a minigame's `minigame_return_audio_disc`'s.
//!
//! Driven over the device-free `TestAudioSink`, which both play hosts' director
//! and mixer run on. Disc-gated: skips and passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_audio::{AudioSink, SPU_INTERNAL_RATE, TestAudioSink};
use legaia_engine_field::field_events::FieldEvent;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_scene_host::scene_host::FmvHandoffOutcome;
use legaia_engine_session::session::FieldLiveOpts;
use legaia_engine_session::{BootConfig, BootSession};
use legaia_engine_system::input::PadButton;

type Session = BootSession<TestAudioSink>;

/// `0xBB8 / 0x1000`, the share `town0d`'s records turn the music down to.
const DUCK: i32 = 0xBB8;

fn session(scene: &str, instant: bool) -> Option<Session> {
    let disc = std::env::var_os("LEGAIA_DISC_BIN")?;
    let host =
        legaia_engine_scene_host::scene_host::SceneHost::open_disc(std::path::Path::new(&disc))
            .expect("open disc");
    let mut s = BootSession::from_host(host, None, &BootConfig::default(), || {
        Ok(TestAudioSink::new(SPU_INTERNAL_RATE))
    })
    .expect("boot session");
    s.host.world.toggles.skip_load_holds = instant;
    s.enter_scene_live(scene, &FieldLiveOpts::default())
        .expect("enter");
    run(&mut s, 240);
    Some(s)
}

fn frame(s: &mut Session, pad: u16) {
    s.host.world.set_pad(pad);
    s.tick().expect("tick");
    s.step_audio_frame();
    let sink = s.bgm.as_ref().expect("audio").audio().clone();
    for _ in 0..sink.frames_per_video_frame() {
        sink.next_frame();
    }
}

fn run(s: &mut Session, frames: usize) {
    for _ in 0..frames {
        frame(s, 0);
    }
}

/// The field source's track and the sequence volume it plays at.
fn playing(s: &Session) -> (Option<u16>, Option<i32>) {
    let bgm = s.bgm.as_ref().expect("audio");
    let vol = bgm.audio().sequencer_progress().map(|p| p.master_vol);
    (
        bgm.last_started.filter(|_| vol.is_some()),
        vol.map(i32::from),
    )
}

/// Run until the world has stood in `mode` for three seconds with no load left.
fn settle(s: &mut Session, mode: SceneMode) {
    let mut stood = 0;
    for _ in 0..1500 {
        frame(s, 0);
        let there = s.host.world.mode == mode && s.host.world.field_init_hold == 0;
        stood = if there { stood + 1 } else { 0 };
        if stood == 180 {
            return;
        }
    }
    panic!("{:?} never settled", s.host.world.mode);
}

#[test]
fn the_pause_menu_and_a_shop_keep_the_scenes_track_and_level() {
    let Some(mut s) = session("town01", true) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let (track, full) = playing(&s);
    assert!(track.is_some());
    s.host.world.store_script_audio_level(DUCK, 0);
    run(&mut s, 4);
    let ducked = playing(&s);
    assert_eq!(ducked.0, track);
    assert!(ducked.1 < full, "{ducked:?} of {full:?}");
    let mut seen = Vec::new();
    let mut hold = |s: &mut Session, pad: u16, frames: usize| {
        for f in 0..frames {
            frame(s, if f < 4 { pad } else { 0 });
            if seen.last() != Some(&playing(s)) {
                seen.push(playing(s));
            }
        }
    };
    s.open_field_menu();
    hold(&mut s, 0, 90);
    let opened = s.field_menu_is_open();
    hold(&mut s, PadButton::Circle.mask(), 120);
    let closed = !s.field_menu_is_open();
    // A merchant's op `0x49` as it leaves the world: the shop up, its gate armed.
    let shops = &mut s.host.world.shops;
    (shops.shop_armed, shops.shop_open) = (true, true);
    hold(&mut s, 0, 60);
    s.host.world.finish_field_shop();
    hold(&mut s, 0, 120);
    eprintln!("[ran] menu opened {opened}, closed {closed}, heard {seen:?}");
    assert!(opened && closed);
    assert_eq!(seen, [ducked]);
}

/// The old scene's music on its way down when the door is taken.
#[derive(Debug, Clone, Copy)]
enum Fade {
    /// `4C 4D` to silence over 120 ticks, 40 of them run.
    Ramp,
    /// `4C 4D` to silence, outright.
    Silent,
    /// The timed release's decrescendo, 40 of 120 vsyncs in.
    Release,
}

fn start(s: &mut Session, fade: Fade) {
    match fade {
        Fade::Ramp => s.host.world.store_script_audio_level(0, 120),
        Fade::Silent => s.host.world.store_script_audio_level(0, 0),
        Fade::Release => {
            // Op `0x35` sub-op 5, whose handler arms the world's deadline and
            // queues the director's half.
            s.host.world.arm_sound_release(120);
            s.host.world.pending_field_events.push(FieldEvent::Bgm {
                text_id: 120,
                sub_op: 5,
            });
        }
    }
    run(s, 40);
}

#[test]
fn a_scene_change_in_a_fade_opens_the_next_track_at_full() {
    for instant in [true, false] {
        let Some(mut plain) = session("kor", instant) else {
            eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
            return;
        };
        plain.host.take_door_to("korout", None).expect("door");
        settle(&mut plain, SceneMode::Field);
        let want = playing(&plain);
        assert!(want.0.is_some() && want.1 == Some(107), "{want:?}");
        for fade in [Fade::Ramp, Fade::Silent, Fade::Release] {
            let mut s = session("kor", instant).expect("disc");
            let full = playing(&s).1;
            start(&mut s, fade);
            let low = playing(&s).1;
            assert!(low < full, "{fade:?}: {low:?} of {full:?}");
            s.host.take_door_to("korout", None).expect("door");
            settle(&mut s, SceneMode::Field);
            let got = playing(&s);
            eprintln!("[ran] instant {instant}, {fade:?}: left at {low:?}, opens {got:?}");
            assert_eq!(got, want, "instant {instant}, {fade:?}");
            assert_eq!(s.host.world.live_audio_level() >> 1, 107);
        }
    }
}

#[test]
fn a_movie_started_in_a_fade_hands_over_at_full() {
    for instant in [true, false] {
        let mut want = None;
        for fade in [
            None,
            Some(Fade::Ramp),
            Some(Fade::Silent),
            Some(Fade::Release),
        ] {
            let Some(mut s) = session("town01", instant) else {
                eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
                return;
            };
            if let Some(fade) = fade {
                start(&mut s, fade);
            }
            s.host.world.cutscene.pending_fmv_trigger = Some(1);
            run(&mut s, 60);
            assert_eq!(s.host.world.mode, SceneMode::Cutscene);
            s.host.world.finish_cutscene();
            let out = s.apply_pending_fmv_handoff();
            assert!(
                matches!(out, Some(FmvHandoffOutcome::Entered { .. })),
                "{out:?}"
            );
            settle(&mut s, SceneMode::Field);
            let got = playing(&s);
            eprintln!("[ran] instant {instant}, {fade:?}: town0b opens {got:?}");
            assert!(got.0.is_some() && got.1 == Some(107), "{got:?}");
            assert_eq!(got, *want.get_or_insert(got), "instant {instant}, {fade:?}");
        }
    }
}
