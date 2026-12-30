//! The frame steps both play hosts run through the session, at the cadence
//! retail runs them:
//!
//! * the NPC clip players step once per sim tick, under a gate asked on that
//!   tick (`step_npc_clip_players`), so a batch of ticks that crosses a mode
//!   edge advances the clips for the field's ticks only;
//! * the field runs on under the naming prompt: the prompt is one actor of
//!   the field's list, so the frame around it goes on.
//!
//! The clip test is synthetic; the naming-prompt test is disc-gated and
//! skip-passes without `extracted/`.

use std::path::PathBuf;

use legaia_engine_core::world::World;
use legaia_engine_field::field_anim::{FieldClipPlayer, synth_anm_bundle};
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_session::native::NativeSession;
use legaia_engine_session::session::{BootConfig, FieldLiveOpts, step_npc_clip_players};

fn extracted_dir() -> Option<PathBuf> {
    for c in ["extracted", "../extracted", "../../extracted"] {
        let d = PathBuf::from(c);
        if d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists() {
            return Some(d);
        }
    }
    None
}

/// Four ticks drained by one display frame, the third of which enters a
/// battle: the clips take the two field ticks and neither battle tick. Asked
/// once at the end of the batch the gate reads `Battle` and the clips take
/// none; asked once at its start they take all four.
#[test]
fn npc_clips_step_on_the_ticks_the_field_owns() {
    let bundle = synth_anm_bundle(&[(1, 8)]);
    let mut players = [(7u8, FieldClipPlayer::from_record(&bundle, 0).expect("clip"))];
    let step = players[0].1.step();
    let mut world = World::new();
    let modes = [
        SceneMode::Field,
        SceneMode::Field,
        SceneMode::Battle,
        SceneMode::Battle,
    ];
    let mut ran = Vec::new();
    for mode in modes {
        world.mode = mode;
        ran.push(step_npc_clip_players(
            &world,
            players.iter_mut().map(|(s, p)| (*s, p)),
        ));
    }
    assert_eq!(ran, [true, true, false, false]);
    assert_eq!(players[0].1.cursor(), 2 * step);

    // The overworld is the field for this purpose.
    world.mode = SceneMode::WorldMap;
    assert!(step_npc_clip_players(
        &world,
        players.iter_mut().map(|(s, p)| (*s, p)),
    ));
    assert_eq!(players[0].1.cursor(), 3 * step);
}

fn session_on_prompt(extracted: &std::path::Path) -> NativeSession {
    let cfg = BootConfig {
        scene: "town01".to_string(),
        enable_audio: false,
    };
    let mut session = NativeSession::open(extracted, &cfg).expect("open extracted boot session");
    session
        .enter_field_live("town01", &FieldLiveOpts::default())
        .expect("enter town01 live");
    // A few field frames so the camera holds a real shot, then the prompt.
    for _ in 0..8 {
        session.tick().expect("tick");
    }
    session.host.world.open_name_entry(0);
    session
}

/// The prompt is an actor of the field's list, not a mode: the frame runs on
/// around it. The player and the villagers stay in their idles, one display
/// frame passes per tick, and nobody's pad walks the player.
#[test]
fn the_field_runs_on_under_the_naming_prompt() {
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing - run `legaia-extract` first");
        return;
    };
    let mut session = session_on_prompt(&extracted);
    legaia_engine_session::scene_actors::bind_scene_actors(&mut session.host);
    let slot = usize::from(session.host.world.player_actor_slot.expect("player"));
    let place = |s: &NativeSession| {
        let m = &s.host.world.actors[slot].move_state;
        (m.world_x, m.world_z)
    };
    let (frames, at) = (session.host.world.clock.display_frames, place(&session));
    let mut poses = std::collections::BTreeSet::new();
    let mut npc_poses = std::collections::BTreeSet::new();
    for _ in 0..60 {
        // A driver that claims the tick steps the prompt once, not twice.
        session.step_name_entry_frame(0);
        session
            .host
            .world
            .set_pad(legaia_engine_system::pad::PadButton::Down.mask());
        session.tick().expect("tick");
        let world = &session.host.world;
        let anim = world.locomotion.player_anim.as_ref().expect("clips");
        poses.insert(anim.playing_clip().2);
        let mut cursors: Vec<_> = world
            .npcs
            .clip_cursors
            .iter()
            .map(|(s, c)| (*s, c.cursor))
            .collect();
        cursors.sort_unstable();
        npc_poses.insert(cursors);
    }
    assert!(session.host.world.name_entry_active());
    assert_eq!(session.host.world.clock.display_frames, frames + 60);
    assert!(poses.len() > 8, "the player breathes: {poses:?}");
    assert!(npc_poses.len() > 8, "the villagers move");
    assert_eq!(place(&session), at, "the prompt holds the player");
}
