//! The battle's score is silent before the field's track starts again.
//!
//! Retail's return from a fight (`docs/subsystems/audio/bgm-scene-entry.md`, "The battle
//! music timeline"): the battle sequence plays on past the exit fade, the
//! field init ramps it down over `0xB4` ticks while the map reads
//! (`FUN_80062004` at `0x801D6B7C`, `129` vsyncs measured), the poller's
//! stage 4 closes the battle source (`0x80024750..0x80024760`), and only then
//! does the field's track start from its head. Nothing of the battle score sounds under the
//! field track's first notes. The engine's load is instant, so the return
//! takes the same compressed close a door takes
//! (`BgmDirector::close_field_source`): a short fade, a cut, then the start.
//!
//! The re-run of the scene-entry script a return makes is the MAN install's
//! slice, inside the init's BGM window: its starts load with the field
//! (`0x801D72D4..0x801D7320`), so the field's track sounds from the field's
//! first frames rather than a swap walk's settle and read later.
//!
//! Driven over the device-free `TestAudioSink`. `LEGAIA_BATTLE_RETURN_WAV=<dir>`
//! writes the rendered return window as a 16-bit stereo WAV.
//!
//! Disc-gated: skips and passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_audio::{SPU_INTERNAL_RATE, TestAudioSink};
use legaia_engine_core::world::test_drivers::BattleTestDrivers;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_session::session::FieldLiveOpts;
use legaia_engine_session::{BootConfig, BootSession};

type Session = BootSession<TestAudioSink>;

fn session() -> Option<Session> {
    let disc = std::env::var_os("LEGAIA_DISC_BIN")?;
    let host =
        legaia_engine_scene_host::scene_host::SceneHost::open_disc(std::path::Path::new(&disc))
            .expect("open disc");
    Some(
        BootSession::from_host(host, None, &BootConfig::default(), || {
            Ok(TestAudioSink::new(SPU_INTERNAL_RATE))
        })
        .expect("boot session"),
    )
}

/// One game frame: the session tick, the audio frame, then one 60 Hz video
/// frame of output pulled sample by sample into `pcm`.
fn frame(s: &mut Session, pcm: &mut Vec<(i16, i16)>) {
    s.tick().expect("tick");
    s.step_audio_frame();
    let sink = s.bgm.as_ref().expect("audio").audio().clone();
    for _ in 0..sink.frames_per_video_frame() {
        pcm.push(sink.next_frame());
    }
}

/// `(voice, key-on count)` of every voice sounding now.
fn sounding(s: &Session) -> Vec<(usize, u32)> {
    let sink = s.bgm.as_ref().expect("audio").audio().clone();
    legaia_engine_audio::AudioSink::with_spu(&*sink, |spu| {
        spu.voices
            .iter()
            .enumerate()
            .filter(|(_, v)| !v.is_off())
            .map(|(i, v)| (i, v.key_on_count()))
            .collect()
    })
}

/// Of `before`, the voices still sounding on the same key-on.
fn held_over(s: &Session, before: &[(usize, u32)]) -> usize {
    let now = sounding(s);
    before.iter().filter(|b| now.contains(b)).count()
}

fn rms(pcm: &[(i16, i16)]) -> f64 {
    if pcm.is_empty() {
        return 0.0;
    }
    let sum: f64 = pcm
        .iter()
        .map(|&(l, r)| (l as f64).powi(2) + (r as f64).powi(2))
        .sum();
    (sum / (pcm.len() as f64 * 2.0)).sqrt()
}

fn write_wav(path: &std::path::Path, pcm: &[(i16, i16)]) {
    let mut out = Vec::with_capacity(44 + pcm.len() * 4);
    let data = (pcm.len() * 4) as u32;
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&SPU_INTERNAL_RATE.to_le_bytes());
    out.extend_from_slice(&(SPU_INTERNAL_RATE * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for &(l, r) in pcm {
        out.extend_from_slice(&l.to_le_bytes());
        out.extend_from_slice(&r.to_le_bytes());
    }
    std::fs::write(path, out).expect("write wav");
}

const WINDOW: usize = SPU_INTERNAL_RATE as usize / 100;

/// A forced `teien` fight, its battle theme playing, ended by the results
/// sequence, back to the field.
#[test]
fn the_battle_score_is_silent_before_the_field_track_starts() {
    let Some(mut s) = session() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let opts = FieldLiveOpts {
        live_loop: false,
        player_battle: true,
        battle_bgm: None,
    };
    s.enter_scene_live("teien", &opts).expect("enter teien");
    let mut pcm = Vec::new();
    for _ in 0..120 {
        frame(&mut s, &mut pcm);
    }
    let field_track = s.bgm.as_ref().and_then(|b| b.last_started);
    let first_sound = pcm.iter().position(|&(l, r)| l != 0 || r != 0);
    eprintln!(
        "[ran] cold entry: first sample at {:?} ms",
        first_sound.map(|i| i * 1000 / SPU_INTERNAL_RATE as usize)
    );
    let row = s
        .host
        .world
        .registered_formation_ids()
        .into_iter()
        .next()
        .expect("teien has formation rows");
    assert!(s.host.world.force_encounter(row));
    let mut entered = false;
    for _ in 0..600 {
        frame(&mut s, &mut pcm);
        if s.host.world.mode == SceneMode::Battle {
            entered = true;
            break;
        }
    }
    assert!(entered, "the fight starts");
    // The battle theme plays a while.
    for _ in 0..240 {
        frame(&mut s, &mut pcm);
    }
    let battle_track = s.bgm.as_ref().and_then(|b| b.last_started);
    assert_ne!(battle_track, field_track, "the fight has its own theme");
    s.host.world.battle.end =
        Some(legaia_engine_battle_vm::battle_action::BattleEndCause::MonsterWipe);
    s.host.world.begin_battle_end_sequence();
    let mut snap = (Vec::new(), 0usize);
    let mut returned = false;
    for n in 0..2000 {
        let before = (sounding(&s), pcm.len());
        frame(&mut s, &mut pcm);
        if s.host.world.mode == SceneMode::Field {
            eprintln!("[ran] back on the field {n} frames after the end");
            snap = before;
            returned = true;
            break;
        }
    }
    assert!(returned, "back on the field");
    let (before, at) = snap;
    let mut held = vec![held_over(&s, &before)];
    let mut field_start = (s.bgm.as_ref().and_then(|b| b.last_started) == field_track).then_some(0);
    for i in 1..=150 {
        frame(&mut s, &mut pcm);
        if i <= 60 {
            held.push(held_over(&s, &before));
        }
        if field_start.is_none() && s.bgm.as_ref().and_then(|b| b.last_started) == field_track {
            field_start = Some(i);
        }
    }
    eprintln!("[ran] field track started {field_start:?} frames after the return");
    let after_track = s.bgm.as_ref().and_then(|b| b.last_started);
    let levels: Vec<f64> = (0..105)
        .map(|i| {
            let a = (at + i * WINDOW).saturating_sub(5 * WINDOW);
            let b = (a + WINDOW).min(pcm.len());
            rms(&pcm[a.min(b)..b])
        })
        .collect();
    eprintln!(
        "[ran] field {field_track:?}, battle {battle_track:?}, after {after_track:?}: {} voices sounding at the return",
        before.len()
    );
    eprintln!("[ran] held-over battle voices per frame: {held:?}");
    eprintln!(
        "[ran] rms per 10 ms (return at window 5): {:?}",
        levels.iter().map(|l| l.round() as i64).collect::<Vec<_>>()
    );
    if let Some(dir) = std::env::var_os("LEGAIA_BATTLE_RETURN_WAV") {
        let path = std::path::PathBuf::from(dir).join("battle_return_teien.wav");
        write_wav(
            &path,
            &pcm[at.saturating_sub(2 * SPU_INTERNAL_RATE as usize)..],
        );
        eprintln!("[ran] wrote {}", path.display());
    }
    assert_eq!(after_track, field_track, "the field's track is back");
    // The re-run entry script's starts load with the field (the init's
    // poller loop), not a settle and a read later: before, the field played
    // silent for 66 frames after the fight.
    assert!(
        field_start.is_some_and(|f| f <= 4),
        "the field's track starts with the field: {field_start:?}"
    );
    assert!(!before.is_empty(), "the battle score was sounding");
    assert!(
        held[2..].iter().all(|&n| n == 0),
        "no battle voice sounds past the fade: {held:?}"
    );
    let pre = levels[..5].iter().cloned().fold(0.0, f64::max);
    assert!(
        levels[8] < pre * 0.05,
        "silent 30 ms after the return: {:.0} against {pre:.0}",
        levels[8]
    );
}

/// `(track, sequence volume)` of what the director plays.
fn playing(s: &Session) -> (Option<u16>, Option<i32>) {
    let vol = s.bgm.as_ref().and_then(|b| {
        use legaia_engine_audio::AudioSink;
        b.audio()
            .sequencer_progress()
            .map(|p| i32::from(p.master_vol))
    });
    (s.bgm.as_ref().and_then(|b| b.last_started), vol)
}

/// With the loads held (the retail-faithful mode) the return's sound keeps the
/// field init's clock: `teien` on PCSX-Redux, from mode `2`, ramps the battle
/// score from `121`, attaches the field's track at `251` and shows the field
/// at `306`.
#[test]
fn a_held_return_fades_the_battle_score_under_the_load() {
    let Some(mut s) = session() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let opts = FieldLiveOpts {
        live_loop: false,
        player_battle: true,
        battle_bgm: None,
    };
    s.enter_scene_live("teien", &opts).expect("enter teien");
    s.host.world.toggles.skip_load_holds = false;
    let mut pcm = Vec::new();
    for _ in 0..120 {
        frame(&mut s, &mut pcm);
    }
    let field_track = playing(&s).0;
    let row = s.host.world.registered_formation_ids()[0];
    assert!(s.host.world.force_encounter(row));
    for _ in 0..900 {
        frame(&mut s, &mut pcm);
        if s.host.world.mode == SceneMode::Battle {
            break;
        }
    }
    for _ in 0..240 {
        frame(&mut s, &mut pcm);
    }
    let (battle_track, full) = playing(&s);
    assert_ne!(battle_track, field_track, "the fight has its own theme");
    s.host.world.battle.end =
        Some(legaia_engine_battle_vm::battle_action::BattleEndCause::MonsterWipe);
    s.host.world.begin_battle_end_sequence();
    for _ in 0..3000 {
        frame(&mut s, &mut pcm);
        if s.host.world.field_init_hold > 0 {
            break;
        }
    }
    let (mut ramp, mut attach, mut shown, mut last) = (None, None, None, full);
    for v in 1..600 {
        let (track, vol) = playing(&s);
        if track == battle_track {
            if vol < full && ramp.is_none() {
                ramp = Some(v);
            }
            last = vol;
        }
        if track == field_track && attach.is_none() {
            attach = Some(v);
        }
        if s.host.world.field_init_hold == 0 {
            shown = Some(v);
            break;
        }
        frame(&mut s, &mut pcm);
    }
    eprintln!("[ran] ramp {ramp:?}, last volume {last:?}, attach {attach:?}, field {shown:?}");
    assert!(last.is_some_and(|v| v <= 2), "the ramp runs out: {last:?}");
    // The load's length is the scene's reads; the two edges stand where the
    // reads behind them put them, counted back from the first field frame.
    let left = |at: Option<i32>| shown.zip(at).map(|(s, a)| s - a);
    let near = |got: Option<i32>, want: i32| got.is_some_and(|g| (g - want).abs() <= 2);
    assert!(near(left(ramp), 306 - 121), "ramp {:?} ahead", left(ramp));
    assert!(
        near(left(attach), 306 - 251),
        "attach {:?} ahead",
        left(attach)
    );
}

/// A wipe's load, held: the battle score plays on into it, ramps and is closed
/// with the ramp still running, and the title theme opens `45` vsyncs ahead of
/// the title (`battle_jou_party_wipe_results_retail`: the ramp two vsyncs
/// ahead of mode `0x16`, the close at `31` of `107`, `128` vsyncs of silence).
#[test]
fn a_held_wipe_fades_the_battle_score_and_opens_the_title_theme_under_the_black() {
    let Some(mut s) = session() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let opts = FieldLiveOpts {
        live_loop: false,
        player_battle: true,
        battle_bgm: None,
    };
    s.enter_scene_live("teien", &opts).expect("enter teien");
    s.host.world.toggles.skip_load_holds = false;
    let mut pcm = Vec::new();
    let row = s.host.world.registered_formation_ids()[0];
    assert!(s.host.world.force_encounter(row));
    for _ in 0..1200 {
        frame(&mut s, &mut pcm);
    }
    assert_eq!(s.host.world.mode, SceneMode::Battle);
    let (battle_track, full) = playing(&s);
    for a in s.host.world.actors.iter_mut().take(3) {
        a.battle.liveness = 0;
    }
    s.host.world.battle.end =
        Some(legaia_engine_battle_vm::battle_action::BattleEndCause::PartyWipe);
    s.host.world.finish_battle();
    frame(&mut s, &mut pcm);
    let mut hold = s.take_party_wipe(false).expect("the wipe's hold");
    let title = Some(legaia_engine_system::music_labels::TITLE_THEME_BGM_ID);
    let (mut ramp, mut close, mut theme, mut last) = (None, None, None, full);
    let sink = s.bgm.as_ref().expect("audio").audio().clone();
    loop {
        let done = s.step_party_wipe_hold(&mut hold);
        let left = hold.frames_remaining();
        for _ in 0..sink.frames_per_video_frame() {
            sink.next_frame();
        }
        let (track, vol) = playing(&s);
        if track == battle_track {
            last = vol;
            if vol < full && ramp.is_none() {
                ramp = Some(left);
            }
        } else if track.is_none() && close.is_none() {
            close = Some(left);
        } else if track == title && theme.is_none() {
            theme = Some(left);
        }
        if done {
            break;
        }
    }
    eprintln!("[ran] ramp {ramp:?}, close {close:?} from {last:?}, theme {theme:?}");
    assert!(ramp.is_some_and(|r| (247..=251).contains(&r)), "{ramp:?}");
    assert_eq!(close, Some(174));
    assert!(last.is_some_and(|v| (25..=37).contains(&v)), "{last:?}");
    assert_eq!(theme, Some(45));
    assert_eq!(playing(&s).0, title, "the theme plays on into the title");
}

/// A fight under sound set `-1` runs on its event's own source, and the return
/// closes nothing: the entry script's slice ends on the park word, which reads
/// no track, so the theme sounds through the whole load. `korb3`'s slice names
/// `2062` ahead of the park behind Gaza's marker `0x41D` (`gaza2_s81_kill`),
/// and `nilboa`'s names `2004` and `2054` ahead of the one behind the first
/// Nivora duel's, `0x477`. The second duel's record starts no track, and the
/// retail state inside it holds `2028` (`nivora_duel_pre_plasma_strike`).
/// An instant load runs the same slice on the field's first tick.
#[test]
fn a_fight_on_the_events_own_track_keeps_it_through_the_load() {
    use legaia_engine_field::field_events::FieldEvent;
    const THEME: u16 = 2028;
    for (scene, row, flag, instant) in [
        ("korb3", 15, 0x41D, false),
        ("nilboa", 29, 0x477, false),
        ("korb3", 15, 0x41D, true),
        ("nilboa", 29, 0x477, true),
    ] {
        let Some(mut s) = session() else {
            eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
            return;
        };
        let opts = FieldLiveOpts {
            live_loop: false,
            player_battle: true,
            battle_bgm: None,
        };
        s.enter_scene_live(scene, &opts).expect("enter");
        s.host.world.toggles.skip_load_holds = instant;
        let mut pcm = Vec::new();
        for _ in 0..120 {
            frame(&mut s, &mut pcm);
        }
        s.host.world.pending_field_events.push(FieldEvent::Bgm {
            text_id: THEME,
            sub_op: 1,
        });
        for _ in 0..200 {
            frame(&mut s, &mut pcm);
        }
        assert_eq!(playing(&s).0, Some(THEME), "{scene}: the event's theme");
        s.host.world.audio.battle_sound_set = -1;
        assert!(s.host.world.force_encounter(row), "{scene}: row {row}");
        for _ in 0..1200 {
            frame(&mut s, &mut pcm);
            if s.host.world.mode == SceneMode::Battle {
                break;
            }
        }
        for _ in 0..240 {
            frame(&mut s, &mut pcm);
        }
        assert_eq!(playing(&s).0, Some(THEME), "{scene}: the fight keeps it");
        s.host.world.system_flag_set(flag);
        s.host.world.battle.end =
            Some(legaia_engine_battle_vm::battle_action::BattleEndCause::MonsterWipe);
        s.host.world.begin_battle_end_sequence();
        for _ in 0..3000 {
            frame(&mut s, &mut pcm);
            if s.host.world.field_init_hold > 0 || s.host.world.mode == SceneMode::Field {
                break;
            }
        }
        let mut held = 0;
        while s.host.world.field_init_hold > 0 {
            assert_eq!(
                playing(&s).0,
                Some(THEME),
                "{scene}: {held} vsyncs into the load"
            );
            frame(&mut s, &mut pcm);
            held += 1;
        }
        assert_eq!(held > 60, !instant, "{scene}: held {held}");
        // The slice has run by the field's first frames, and its park has
        // left the theme alone.
        for n in 0..5 {
            frame(&mut s, &mut pcm);
            assert_eq!(playing(&s).0, Some(THEME), "{scene}: field frame {n}");
        }
        eprintln!("[ran] {scene}, instant {instant}: held {held}");
    }
}

/// A scene that turned its music down (`4C 4D`) hands the live level to the
/// fight as it is: the fight's theme plays at the scene's level until the
/// first `0x51` band raises it to the configured one. Retail's store is the
/// band's (`docs/subsystems/battle-action-helpers.md`, "Audio ducking").
#[test]
fn a_fight_plays_at_the_level_the_scene_left() {
    let Some(mut s) = session() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let opts = FieldLiveOpts {
        live_loop: true,
        player_battle: true,
        battle_bgm: None,
    };
    s.enter_scene_live("teien", &opts).expect("enter teien");
    let mut pcm = Vec::new();
    for _ in 0..240 {
        frame(&mut s, &mut pcm);
    }
    let (field_track, full) = playing(&s);
    let full = full.expect("the field's track plays");
    s.host.world.store_script_audio_level(0xBB8, 0);
    for _ in 0..4 {
        frame(&mut s, &mut pcm);
    }
    let ducked = playing(&s).1.expect("still playing");
    assert!(ducked < full, "{ducked} of {full}");
    let row = s.host.world.registered_formation_ids()[0];
    assert!(s.host.world.force_encounter(row));
    let mut levels: Vec<(usize, _)> = Vec::new();
    let cross = legaia_engine_system::input::PadButton::Cross.mask();
    for f in 0..6000 {
        // Attack through the command wheel until a turn's Done band.
        s.host.world.set_pad(if f % 40 < 4 { cross } else { 0 });
        s.tick().expect("tick");
        let events = s.host.world.drain_battle_events();
        s.route_battle_audio(&events);
        s.step_audio_frame();
        let now = playing(&s);
        if now.0.is_some() && now.0 != field_track && levels.last().is_none_or(|l| l.1 != now) {
            levels.push((f, now));
        }
        if now.0 != field_track && now.1 == Some(full) {
            break;
        }
    }
    eprintln!("[ran] full {full}, ducked {ducked}, fight {levels:?}");
    assert_eq!(levels.first().map(|l| l.1.1), Some(Some(ducked)));
    assert_eq!(levels.last().map(|l| l.1.1), Some(Some(full)));
    // Back on the field its own track plays, at the configured level too.
    s.host.world.finish_battle();
    for _ in 0..900 {
        frame(&mut s, &mut pcm);
    }
    assert_eq!(playing(&s), (field_track, Some(full)));
}
