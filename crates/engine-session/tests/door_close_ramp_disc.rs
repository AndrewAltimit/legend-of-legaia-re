//! Disc-gated: a door that restarts the music closes the old score on the
//! field init's clock.
//!
//! With the load held (the retail-faithful mode), the init `FUN_801D6704`
//! ramps the field-BGM source down as the map reads (`FUN_80062004(source,
//! level, 0x78)` at `0x801D6AC0`) and closes it only after its floor
//! (`0x801D7154..0x801D7170`), with the poll's reads still ahead. A walk film
//! of `korout` -> `kor` on PCSX-Redux reads mode `2` on vsync 105, the
//! sequence's volume stepping `107 -> 1` from 108 to 214, the source closed
//! on 235, the new track playing on 291 and mode `3` on 346: the init's
//! poller loop reads the track the entry script's install slice named, then
//! the side-band bank, so the new score opens a side-band read ahead of the
//! first field frame. The door here runs the other way, into `korout`, whose
//! entry slice parks the side-band slot: that read is not made.
//!
//! Skip-pass (CLAUDE.md disc-gated convention): `LEGAIA_DISC_BIN` unset.

use legaia_engine_session::session::FieldLiveOpts;
use legaia_engine_session::{BootConfig, BootSession};

use legaia_engine_audio::AudioSink;

type Sink = legaia_engine_audio::AudioOut;

#[test]
fn a_held_doors_score_fades_under_the_load_and_closes_after_the_floor() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    };
    let mut s = BootSession::<Sink>::open_disc_detached_audio(
        std::path::Path::new(&disc),
        &BootConfig::default(),
    )
    .expect("boot session");
    s.host.world.toggles.skip_load_holds = false;
    s.enter_scene_live("kor", &FieldLiveOpts::default())
        .expect("enter kor");
    let audio = s.audio.clone().expect("audio enabled");
    let frame = |s: &mut BootSession<Sink>| {
        s.host.world.set_pad(0);
        s.tick().expect("tick");
        s.step_audio_frame();
        // One video frame of samples through the mix core, whose clock the
        // sequence's slide runs on.
        audio.with_core(|core| {
            for _ in 0..735 {
                core.next_frame();
            }
        });
    };
    for _ in 0..60 {
        frame(&mut s);
    }
    let track = |s: &BootSession<Sink>| s.bgm.as_ref().and_then(|b| b.last_started);
    let vol = |s: &BootSession<Sink>| {
        s.bgm
            .as_ref()
            .and_then(|b| b.audio().sequencer_progress())
            .map(|p| p.master_vol)
    };
    assert_eq!(track(&s), Some(2005), "kor's track");
    let full = vol(&s).expect("a sequence plays");
    s.host.take_door_to("korout", None).expect("kor's door");
    // (ticks into the hold, the hold left) at the first lowered volume, at
    // the close, and at the new track's attach.
    let (mut held, mut ramp_at, mut close_at, mut start_at) = (0u32, None, None, None);
    let mut vol_before_close = None;
    for _ in 0..2000 {
        frame(&mut s);
        let hold = s.host.world.field_init_hold;
        if hold == 0 && held == 0 {
            continue;
        }
        held += 1;
        match (track(&s), vol(&s)) {
            (Some(2005), Some(v)) => {
                if v < full && ramp_at.is_none() {
                    ramp_at = Some(held);
                }
                vol_before_close = Some(v);
            }
            (None, _) if close_at.is_none() => close_at = Some((held, hold)),
            // Whichever track the overworld's entry starts on a cold story.
            (Some(_), _) => {
                start_at = Some((held, hold));
                break;
            }
            _ => {}
        }
    }
    eprintln!(
        "[ran] full {full}, ramp at {ramp_at:?}, close at {close_at:?} from volume \
         {vol_before_close:?}, start at {start_at:?}"
    );
    let ramp = ramp_at.expect("the score ramps down under the load");
    let (close, hold_left): (u32, u16) = close_at.expect("the source closes inside the load");
    assert!(
        ramp < 10,
        "the ramp starts with the load, not {ramp} ticks in"
    );
    assert!(
        vol_before_close.is_some_and(|v| v <= 2),
        "the ramp has run out by the close: {vol_before_close:?}"
    );
    // The close stands behind the floor, the poll's reads ahead of it.
    assert!(
        (100..=112).contains(&hold_left),
        "{hold_left} vsyncs of the load left at the close"
    );
    assert!(close > 120, "the close waits for the floor: tick {close}");
    // `korout` -> `kor` on PCSX-Redux: the volume first reads lower on vsync
    // 109, four into mode `2` behind a step-`2` frame (the init's counter
    // zero and the flush after it), and the source closes on 235.
    assert_eq!(close - ramp, 126, "the ramp opens at the init's zero");
    let (start, left): (u32, u16) = start_at.expect("the overworld's track starts");
    assert_eq!(start - close, 56, "the track's read behind the close");
    // `korout`'s entry slice parks the side-band slot (`36 01 80 00 10`),
    // which the poller levels with no read (`0x800244C0..0x800244F0`), so
    // the init returns as the track attaches: no side-band read is left.
    assert_eq!(
        left, 0,
        "a parked side-band slot leaves no read behind the track"
    );
}

/// A park loads nothing and leaves the slot as it was, and the init tests the
/// slot (`lh` of `0x80070534` at `0x801D6A9C`), not the track word. So a track
/// sounding under a parked word fades under the next door's load too: `retockin` -> `jagaroom` on PCSX-Redux sounds `2015` under
/// `0x1000`, ramps it from vsync 107 and closes it on 234.
#[test]
fn a_track_under_the_park_word_fades_at_the_next_door() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    };
    let mut s = BootSession::<Sink>::open_disc_detached_audio(
        std::path::Path::new(&disc),
        &BootConfig::default(),
    )
    .expect("boot session");
    s.host.world.toggles.skip_load_holds = false;
    s.enter_scene_live("kor", &FieldLiveOpts::default())
        .expect("enter kor");
    let audio = s.audio.clone().expect("audio enabled");
    let frame = |s: &mut BootSession<Sink>| {
        s.host.world.set_pad(0);
        s.tick().expect("tick");
        s.step_audio_frame();
        audio.with_core(|core| {
            for _ in 0..735 {
                core.next_frame();
            }
        });
    };
    let track = |s: &BootSession<Sink>| s.bgm.as_ref().and_then(|b| b.last_started);
    for _ in 0..60 {
        frame(&mut s);
    }
    // Op `0x35` sub-op `1` with the park word, through the field VM's host.
    let park = legaia_engine_core::world::BGM_PARK_SENTINEL;
    s.host.world.replay_field_bgm_words(&[(park, 1)]);
    for _ in 0..10 {
        frame(&mut s);
    }
    assert_eq!(s.host.world.audio.current_bgm, Some(park));
    assert_eq!(track(&s), Some(2005), "the park leaves kor's track playing");
    s.host.take_door_to("korout", None).expect("kor's door");
    let mut sounded = 0;
    for _ in 0..600 {
        frame(&mut s);
        if track(&s) != Some(2005) {
            break;
        }
        sounded += 1;
    }
    eprintln!("[ran] the track sounds {sounded} vsyncs into the load");
    assert!(
        sounded > 120,
        "the track fades under the load, not cut {sounded} vsyncs in"
    );
}
