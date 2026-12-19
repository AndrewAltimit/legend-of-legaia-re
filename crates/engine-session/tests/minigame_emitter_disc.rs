//! Disc-gated: a scene's looping sound emitters across a minigame.
//!
//! Retail's way in silences none of them. The mode-24 init drops the actor
//! lists whole (`FUN_8001DCF8` -> `FUN_8001E1B4`, seven `FUN_80020424` calls
//! at `0x8001E32C..0x8001E35C`) without the walk whose free arm releases an
//! emitter's voices (`FUN_8002519C`), and the field init that mutes voices
//! `0x10..0x17` does not run. Captured: the fishing door's words poked over
//! Rim Elm with its river sounding leave voices 18 and 20 looping at their
//! last level for the whole session; voice 19 goes off when the shore arm
//! releases the reel's voice (`FUN_800653C8(0x13)` at `0x801CF830`).
//!
//! On the way back the entry script spawns the emitters afresh and they key
//! again. The engine keeps the parts resident, and a duel's banks, loaded
//! over the emitter's samples, left it silent for the rest of the visit.
//!
//! Skip-pass (CLAUDE.md disc-gated convention): `LEGAIA_DISC_BIN` unset.

use legaia_engine_audio::{AudioSink, Phase};
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_session::session::FieldLiveOpts;
use legaia_engine_session::{BootConfig, BootSession};
use legaia_engine_vm::sfx_emitter::EMITTER_RENDER_MODE;

type Sink = legaia_engine_audio::AudioOut;

fn session() -> Option<BootSession<Sink>> {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return None;
    };
    Some(
        BootSession::<Sink>::open_disc_detached_audio(
            std::path::Path::new(&disc),
            &BootConfig::default(),
        )
        .expect("boot session"),
    )
}

/// One tick with the SPU clocked a video frame on.
fn step(s: &mut BootSession<Sink>) {
    s.host.world.set_pad(0);
    s.tick().expect("tick");
    s.step_audio_frame();
    s.audio
        .as_ref()
        .expect("audio enabled")
        .with_spu(|spu| spu.render_into(&mut [0i16; 735 * 2]));
}

/// The emitter parts' first voices.
fn emitters(s: &BootSession<Sink>) -> Vec<u16> {
    s.host
        .world
        .ambient
        .fx
        .iter()
        .filter(|p| p.state.move_submode == EMITTER_RENDER_MODE)
        .map(|p| p.state.actor_u16(0xB0))
        .collect()
}

/// The river's three voices, 18..=20.
fn phases(s: &BootSession<Sink>) -> Vec<Phase> {
    s.audio
        .as_ref()
        .expect("audio enabled")
        .with_spu(|spu| (18..21).map(|v| spu.voices[v].adsr.phase).collect())
}

/// Rim Elm with its river sounding, then the minigame `sub_id` opened over
/// it for a second; the phases under it and three seconds after leaving.
fn river_across(s: &mut BootSession<Sink>, sub_id: u8) -> (Vec<Phase>, Vec<Phase>) {
    s.host.world.seed_free_roam_story_baseline("town01");
    s.enter_scene_live("town01", &FieldLiveOpts::default())
        .expect("enter town01");
    for _ in 0..180 {
        step(s);
    }
    assert_eq!(emitters(s), [18], "town01 seats its river on voice 18");
    assert_eq!(phases(s), [Phase::Sustain; 3], "the river sounds");
    s.host.world.request_minigame_warp(sub_id);
    for _ in 0..60 {
        step(s);
    }
    let under = phases(s);
    assert_ne!(s.host.world.mode, SceneMode::Field, "minigame {sub_id}");
    s.host.world.close_minigame_round_trip();
    for _ in 0..180 {
        step(s);
    }
    assert_eq!(s.host.world.mode, SceneMode::Field);
    (under, phases(s))
}

#[test]
fn the_river_loops_on_under_the_pond_but_for_the_reels_voice() {
    let Some(mut s) = session() else { return };
    let (under, _) = river_across(&mut s, 0);
    assert_eq!(under[0], Phase::Sustain);
    assert!(matches!(under[1], Phase::Release | Phase::Off), "{under:?}");
    assert_eq!(under[2], Phase::Sustain);
}

#[test]
fn the_river_sounds_again_after_every_minigame() {
    let Some(mut s) = session() else { return };
    for sub_id in [0u8, 3, 4, 5, 6] {
        let (_, back) = river_across(&mut s, sub_id);
        assert_eq!(back, [Phase::Sustain; 3], "after minigame {sub_id}");
    }
}
