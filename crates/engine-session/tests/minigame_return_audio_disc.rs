//! The music on the way back from a minigame.
//!
//! The return warp `FUN_80026018` lands in the field MAIN INIT's warp arm, the
//! one a battle's return takes: it leaves the field-BGM source open
//! (`0x801D6A68`), runs the entry script's install slice, and then the poller
//! reads the track word the slice left. `koin1`'s slice starts `2018` and, under
//! the marker a cabinet's record raises ahead of its warp, parks the word
//! (`P1[0]` `+0xEF..+0x110`). A parked word loads nothing and closes nothing
//! (`0x8002454C..0x80024560`), so the casino's track plays across the slot
//! machine's return without a break. The retail-faithful mode holds mode `2`
//! for the init's reads as well.
//!
//! Disc-gated: skips and passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_audio::{SPU_INTERNAL_RATE, TestAudioSink};
use legaia_engine_mode::minigame_entry::MinigameSubId;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_session::session::FieldLiveOpts;
use legaia_engine_session::{BootConfig, BootSession};
use legaia_engine_system::input::PadButton;

/// The marker the cabinets' records raise ahead of their warps.
const CABINET_MARKER: u16 = 0x4B7;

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

/// One frame of the session and its audio, returning the frame's RMS.
fn frame(s: &mut Session, pad: u16) -> f64 {
    s.host.world.set_pad(pad);
    s.tick().expect("tick");
    s.step_audio_frame();
    let sink = s.bgm.as_ref().expect("audio").audio().clone();
    let n = sink.frames_per_video_frame();
    let sum: f64 = (0..n)
        .map(|_| {
            let (l, r) = sink.next_frame();
            f64::from(l).powi(2) + f64::from(r).powi(2)
        })
        .sum();
    (sum / (n as f64 * 2.0)).sqrt()
}

/// Leave the slot machine and return the longest run of silent frames over
/// the ten seconds behind it, with the length of the load's hold.
fn leave_the_slots(retail: bool) -> Option<(usize, u16)> {
    let mut s = session()?;
    if retail {
        s.host.world.toggles.pin_retail();
    }
    s.enter_scene_live("koin1", &FieldLiveOpts::default())
        .expect("enter koin1");
    for _ in 0..300 {
        frame(&mut s, 0);
    }
    s.host.world.system_flag_set(CABINET_MARKER);
    s.host
        .world
        .request_minigame_warp(MinigameSubId::SlotMachine.sub_id());
    for _ in 0..60 {
        frame(&mut s, 0);
    }
    assert_eq!(s.host.world.mode, SceneMode::SlotMachine);
    frame(&mut s, PadButton::Start.mask());
    let (mut quiet, mut longest, mut hold) = (0, 0, 0);
    for _ in 0..600 {
        let level = frame(&mut s, 0);
        hold = hold.max(s.host.world.field_init_hold);
        quiet = if level < 1.0 { quiet + 1 } else { 0 };
        longest = longest.max(quiet);
    }
    assert_eq!(s.host.world.mode, SceneMode::Field);
    eprintln!(
        "[ran] retail {retail}: hold {hold}, longest silence {longest} frames, word {:?}",
        s.host.bgm_track_word
    );
    Some((longest, hold))
}

#[test]
fn the_casinos_track_plays_across_the_slot_machines_return() {
    let Some((quiet, hold)) = leave_the_slots(false) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    assert_eq!(hold, 0, "instant loads");
    assert!(quiet < 30, "{quiet} silent frames");
    let (quiet, hold) = leave_the_slots(true).expect("disc");
    // Retail's mode 2 on this return: `351` vsyncs.
    assert!(hold.abs_diff(350) <= 3, "{hold}");
    assert!(quiet < 30, "{quiet} silent frames");
}
