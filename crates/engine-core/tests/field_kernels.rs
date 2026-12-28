//! Tests of `legaia-engine-field` kernels that need `World` or the mode
//! table, so they stay on the engine-core side of the crate split.

use legaia_engine_field::field_anim::{FieldClipPlayer, FieldPlayerAnim, synth_anm_bundle};
use legaia_engine_field::scene_transition_actor::{HeldTransition, SceneTransitionHold};
use legaia_engine_mode::card_request::{CARD_REQUEST_MODE, request_card_mode};

#[test]
fn world_tick_drives_walk_idle_switch_into_pose_frame() {
    use legaia_engine_core::world::World;
    use legaia_engine_mode::mode::SceneMode;
    let mut w = World {
        mode: SceneMode::Field,
        ..World::default()
    };
    w.install_field_player(0);
    let bundle = synth_anm_bundle(&[(2, 3), (2, 2)]);
    let mut idle = FieldClipPlayer::from_record(&bundle, 1).unwrap();
    let mut walk = FieldClipPlayer::from_record(&bundle, 0).unwrap();
    idle.set_step(16);
    walk.set_step(16);
    w.set_field_player_anim(Some(FieldPlayerAnim::new(idle, walk)));
    // The first vsync falls between two game frames, so the clip has not
    // stepped yet (`FUN_800204F8` runs once a game frame): the body stands on
    // the idle's first frame.
    w.set_pad(0);
    let _ = w.tick();
    let pose = w.actors[0].pose_frame.clone().expect("idle pose set");
    assert_eq!(pose.bone_outputs[0].0[0], 100, "idle record tag, frame 0");
    assert!(!w.locomotion.player_anim.as_ref().unwrap().walking);
    // Held direction: locomotion flags the move, the walk clip plays.
    w.set_pad(legaia_engine_system::input::PadButton::Up.mask());
    let _ = w.tick();
    let pose = w.actors[0].pose_frame.clone().expect("walk pose set");
    // A game frame of two vsyncs: the restart and two vsyncs' step.
    assert_eq!(
        pose.bone_outputs[0].0[0], 20,
        "walk record restarts and steps"
    );
    assert!(w.locomotion.player_anim.as_ref().unwrap().walking);
    // Release: the vsync between two game frames changes nothing; the next
    // frame goes back to idle, restarted and stepped two vsyncs (the
    // two-frame idle wraps to its first frame).
    w.set_pad(0);
    let _ = w.tick();
    assert!(w.locomotion.player_anim.as_ref().unwrap().walking);
    let _ = w.tick();
    let pose = w.actors[0].pose_frame.clone().expect("idle pose set");
    assert_eq!(pose.bone_outputs[0].0[0], 100);
    assert!(!w.locomotion.player_anim.as_ref().unwrap().walking);
}

/// A parked transition engages the player the way the parked door record
/// does, so the pad cannot walk the player out of a held door.
#[test]
fn a_parked_transition_engages_the_player() {
    let mut w = legaia_engine_core::world::World::new();
    assert!(!w.script_context_engages_player());
    w.scene_transition_hold = Some(SceneTransitionHold::new(HeldTransition::Portal(3, 1)));
    assert!(w.script_context_engages_player());
}

/// The departure gate's seat (`World::field_xa_busy`, the drive word
/// `_DAT_8007BC20` the scene-transition actor's state 0 reads) cannot stay
/// raised: a seek-ahead parks it, and the clip it seeks for clears the park
/// and holds the word for the clip's read span alone, which the world's
/// ticks run out.
#[test]
fn a_seek_ahead_park_is_released_by_its_clip_and_the_clip_runs_out() {
    let mut w = legaia_engine_core::world::World::new();
    assert!(!w.field_xa_busy());
    // One pass a frame, as the op polls it; the seek settles under the
    // world's ticks.
    let mut passes = 0;
    while w.field_xa_seek_ahead(7) {
        let _ = w.tick();
        passes += 1;
        assert!(passes < 60, "the seek never settles");
    }
    assert!(w.field_xa_busy(), "the seek parks the word at 1");
    let dur = 120u16;
    w.push_field_xa_cue(4, 1, dur);
    assert!(w.field_xa_busy(), "the clip holds it at 2");
    let mut vsyncs = 0u32;
    while w.field_xa_busy() {
        let _ = w.tick();
        vsyncs += 1;
        assert!(vsyncs <= u32::from(dur) * 4, "the word never clears");
    }
}

#[test]
fn the_card_request_matches_the_bgm_barrier_abort_mode() {
    let r = request_card_mode();
    assert_eq!(r.game_mode, CARD_REQUEST_MODE);
    assert_eq!(r.flag, 1);
    // The leaf writes exactly the mode the field initialiser's BGM wait
    // barrier bails out on - the two are the same gate seen from each end.
    assert_eq!(
        r.game_mode,
        legaia_engine_system::mode_entry_init::FIELD_BGM_WAIT_ABORT_MODE
    );
    // And it is mode 22, the CARD init half.
    assert_eq!(
        legaia_engine_mode::mode::GameMode::from_index(r.game_mode as usize),
        Some(legaia_engine_mode::mode::GameMode::CardInit)
    );
}
