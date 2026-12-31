//! The player clip pick's retail inputs beyond the pad: the op-`4C CE`
//! override `_DAT_8007B6AC`, the script arms that aim a clip at the player
//! (op `0x22`, the player arm of `4C 51`), and the scene-bank binds they
//! produce; plus the kind-0 warp's text-balloon tear-down.

use super::*;
use legaia_engine_field::field_anim::{FieldClipPlayer, FieldPlayerAnim, synth_anm_bundle};
use legaia_engine_mode::mode::SceneMode;

/// A field world with a player and a two-bone clip pair installed.
fn world_with_anim() -> World {
    let mut w = World::new();
    w.mode = SceneMode::Field;
    w.install_field_player(0);
    let party = synth_anm_bundle(&[(2, 3), (2, 2)]);
    let anim = FieldPlayerAnim::new(
        FieldClipPlayer::from_record(&party, 1).unwrap(),
        FieldClipPlayer::from_record(&party, 0).unwrap(),
    );
    w.set_field_player_anim(Some(anim));
    w
}

fn scene_record(w: &World) -> Option<u16> {
    w.locomotion.player_anim.as_ref().unwrap().scene_record()
}

#[test]
fn op_4c_ce_stores_the_clip_override() {
    let mut w = World::new();
    let mut ctx = FieldCtx::default();
    let mut host = FieldHostImpl { world: &mut w };
    match vm::field::step(&mut host, &mut ctx, &[0x4C, 0xCE, 0x24], 0) {
        FieldStepResult::Advance { next_pc } => assert_eq!(next_pc, 3),
        other => panic!("4C CE should advance 3 bytes, got {other:?}"),
    }
    assert_eq!(w.locomotion.clip_override, 0x24);
    // Scene entry drops it (SCUS 0x8003B6F0).
    w.reset_field_warp_and_clip();
    assert_eq!(w.locomotion.clip_override, 0);
}

#[test]
fn the_override_points_the_settle_pick_at_the_scene_bank() {
    let mut w = world_with_anim();
    w.locomotion.clip_base = legaia_engine_field::field_player_clip::BASE_WALK;
    w.field_settle_clip_tail();
    assert_eq!(scene_record(&w), None, "no override: the party bank");
    // `jagaroom`'s `4C CE 24`: walk base 1 binds scene clip 0x24 = record
    // 0x23, and the party-bank bit survives the bind.
    w.locomotion.clip_override = 0x24;
    w.field_settle_clip_tail();
    assert_eq!(w.locomotion.player_clip, 0x24);
    assert_eq!(scene_record(&w), Some(0x23));
    assert!(w.locomotion.player_party_bank);
    // Run (base 3) rides the same offset.
    w.locomotion.clip_base = legaia_engine_field::field_player_clip::BASE_RUN;
    w.field_settle_clip_tail();
    assert_eq!(scene_record(&w), Some(0x25));
}

#[test]
fn the_scene_sentinel_binds_scene_record_leader() {
    let mut w = world_with_anim();
    w.locomotion.clip_base = legaia_engine_field::field_player_clip::BASE_SCENE_SENTINEL;
    w.field_settle_clip_tail();
    assert_eq!(scene_record(&w), Some(0), "leader 0 -> clip 1 -> record 0");
    assert!(!w.locomotion.player_party_bank);
}

#[test]
fn a_script_clip_aimed_at_the_player_writes_the_base_and_binds() {
    let mut w = world_with_anim();
    w.locomotion.clip_override = 0x24;
    // `jagaroom` P1[8]: `4C CE 24` then `A2 F8 01`.
    w.field_player_script_clip(1);
    assert_eq!(w.locomotion.clip_base, 1);
    assert_eq!(scene_record(&w), Some(0x23));
    // Without the override a flagged player strides into the party bank.
    w.locomotion.clip_override = 0;
    w.field_player_script_clip(2);
    assert_eq!(scene_record(&w), None);
    assert_eq!(
        w.locomotion.player_anim.as_ref().unwrap().retail_slot(),
        Some(1)
    );
    // An unflagged player binds scene record `move_id - 1`.
    w.locomotion.player_party_bank = false;
    w.field_player_script_clip(0x30);
    assert_eq!(scene_record(&w), Some(0x2F));
}

#[test]
fn a_talks_poke_of_a_party_clip_times_the_cursor_off_the_party_bundle() {
    // `town0b` `P1[55]`: `B1 F8 18`, `A2 F8 04`, `AC F8 08`, `AD F8 08`.
    // The end latch of party record 4's clip lands after its own 7 frames
    // (14 vsyncs at the template rate), not the scene bank's length for
    // the id or the 60-vsync locomotion stand-in.
    let mut w = world_with_anim();
    w.locomotion.player_party_bank = true;
    w.locomotion.clip_override = 0;
    w.locomotion.party_clip_meta = vec![(7, false, 0); 64];
    w.bind_player_script_clip(4);
    let cursor = w
        .props
        .bank
        .actor_clip(legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET)
        .expect("the poke binds the player's cursor");
    assert_eq!(cursor.frames, 7);
}

/// A talk's poke binds and steps in the op: the consumer call the op makes
/// (`jal 0x800204F8` at `0x801DEAB4`) takes the frame's step, since the
/// player's own tick ran ahead of the touched record. `retock`'s innkeeper
/// (`P1[26]`) nods the player with `A2 F8 04` on a picker confirm; retail's
/// cursor reads `16` on that frame and the `AD F8 08` spin behind it
/// releases on the eighth frame's seventh step.
#[test]
fn a_talks_poke_takes_its_first_step_at_the_op() {
    let mut w = world_with_anim();
    w.locomotion.player_party_bank = true;
    w.locomotion.clip_override = 0;
    w.locomotion.party_clip_meta = vec![(8, false, 0); 64];
    w.clock.game_tick_live = true;
    w.clock.game_tick_fired = true;
    w.clock.frame_step = 2;
    // `A2 F8 04`, `AC F8 08`, `AD F8 08`, then a long wait to park on.
    w.start_inline_dialogue(vec![
        0xA2, 0xF8, 0x04, 0xAC, 0xF8, 0x08, 0xAD, 0xF8, 0x08, 0x4A, 0xFF, 0x7F,
    ]);
    let player = legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET;
    w.step_inline_dialogue(false, false, false);
    let bound = w.props.bank.actor_clip(player).expect("the poke binds");
    assert_eq!(bound.anim_id, 4);
    assert_eq!(
        bound.cursor, 16,
        "one step (rate 8 at frame step 2) on the op's own frame"
    );
    // Seven more frames reach the clip's last frame and release the spin.
    let mut frames = 0;
    while w.dialog.inline.as_ref().is_some_and(|i| i.pc < 9) {
        w.step_inline_dialogue(false, false, false);
        frames += 1;
        assert!(frames < 20, "the spin never released");
    }
    assert_eq!(frames, 7);
}

/// [`world_with_anim`] with the leader's whole seven-record bank.
fn world_with_bank() -> World {
    let mut w = world_with_anim();
    let party = synth_anm_bundle(&[(2, 6); 7]);
    w.set_field_player_anim(FieldPlayerAnim::from_locomotion_bank(&party, 0));
    w
}

/// An `AC F8 08` / `AD F8 08` pair with no poke between waits for the latch
/// the cursor next reaches: the double nod's second pass.
#[test]
fn the_players_next_end_latch_is_counted_off_the_live_cursor() {
    let mut w = world_with_bank();
    let slot = usize::from(w.player_actor_slot.unwrap());
    let anim = w.locomotion.player_anim.as_mut().unwrap();
    anim.seat_bank_clip(3, 0, true);
    let (_, _, _, frames) = anim.playing_clip();
    let step = anim.playing_step().unwrap();
    let end = frames as u32 * 16 - 1;
    assert_eq!(w.player_clip_vsyncs_to_end(), Some(end.div_ceil(step)));
    let anim = w.locomotion.player_anim.as_mut().unwrap();
    anim.seat_bank_clip(3, 8, true);
    assert_eq!(
        w.player_clip_vsyncs_to_end(),
        Some((end - 8).div_ceil(step))
    );
    // Held, the cursor never gets there.
    w.actors[slot].move_state.local_flags |= legaia_engine_vm::actor_tick::CLIP_HOLD;
    assert_eq!(w.player_clip_vsyncs_to_end(), None);
}

/// Op `0x22` unlatches the bound id, so a poke of the clip already playing
/// plays it from the start (`noaru` `P2[30]`).
#[test]
fn a_poke_of_the_clip_already_playing_rewinds_it() {
    let mut w = world_with_bank();
    w.clock.game_tick_live = true;
    let anim = w.locomotion.player_anim.as_mut().unwrap();
    anim.seat_bank_clip(3, 24, true);
    let pick = w.field_player_script_clip(4);
    w.seat_player_poked_party_clip(&pick);
    let (_, id, cursor, _) = w.locomotion.player_anim.as_ref().unwrap().playing_clip();
    assert_eq!(id, 3);
    assert!(cursor < 24, "rewound, got {cursor}");
}

/// The player arm of op `4C 51` unlatches the bound id as well
/// (`0x801E1964`), so a seat on the clip already playing plays it from the
/// start.
#[test]
fn a_player_seat_on_the_clip_already_playing_rewinds_it() {
    let mut w = world_with_bank();
    w.clock.game_tick_live = true;
    let anim = w.locomotion.player_anim.as_mut().unwrap();
    anim.seat_bank_clip(1, 40, false);
    let mut ctx = FieldCtx {
        flags: legaia_engine_field::field_player_clip::PARTY_BANK_FLAG,
        ..FieldCtx::default()
    };
    let mut host = FieldHostImpl { world: &mut w };
    let _ = vm::field::step(
        &mut host,
        &mut ctx,
        &[0x4C, 0x51, 0x18, 0x3B, 0x83, 0x02],
        0,
    );
    let (_, id, cursor, _) = w.locomotion.player_anim.as_ref().unwrap().playing_clip();
    assert_eq!(id, 1);
    assert!(cursor < 40, "rewound, got {cursor}");
}

#[test]
fn a_running_warp_tears_down_the_text_balloon() {
    let mut w = world_with_anim();
    w.cutscene.text_balloon = Some(legaia_engine_dialog::text_balloon::TextBalloon::spawn(b"x"));
    w.tick_field_warp();
    assert!(
        w.cutscene.text_balloon.is_some(),
        "no warp: the balloon stays"
    );
    w.arm_field_warp((10, 10));
    w.tick_field_warp();
    assert!(
        w.cutscene.text_balloon.is_none(),
        "the timer-running half tags 0x801DA7F0 for tear-down"
    );
}

/// The place-name plate carries no parent link, and the balloon handler ends
/// such a plate on the player's engaged bit (`0x801DA848..0x801DA86C`), which
/// an arrival record raises: `kor`'s never shows (filmed from `korout`). A
/// script's own linked balloon runs on under its record.
#[test]
fn a_record_that_holds_the_player_ends_the_place_name_plate() {
    let balloon = |linked| {
        let mut b = legaia_engine_dialog::text_balloon::TextBalloon::spawn(b"x");
        b.parent_link = linked;
        Some(b)
    };
    let mut w = world_with_anim();
    w.cutscene.text_balloon = balloon(false);
    w.tick();
    w.tick();
    assert!(w.cutscene.text_balloon.is_some(), "a free player keeps it");
    for linked in [false, true] {
        let mut tl = legaia_engine_field::cutscene_timeline::CutsceneTimeline::new(
            vec![0x4A, 0x3C, 0x00],
            0,
        );
        tl.held_from_install = true;
        w.cutscene.timeline = Some(tl);
        w.cutscene.text_balloon = balloon(linked);
        w.tick();
        w.tick();
        assert_eq!(w.cutscene.text_balloon.is_some(), linked);
    }
}

/// `B1 F8 18` / `B2 F8 18`: op `0x31` / `0x32` with the extended target
/// `0xF8`, which retail resolves to the player object - so bit 24 is the
/// player's party-bank bit, not a bit of whichever context ran the op.
#[test]
fn player_targeted_cflag_bit_24_writes_the_party_bank_bit() {
    let mut w = World::new();
    assert!(w.locomotion.player_party_bank);
    let mut ctx = FieldCtx::default();
    {
        let mut host = FieldHostImpl { world: &mut w };
        match vm::field::step(&mut host, &mut ctx, &[0xB2, 0xF8, 0x18], 0) {
            FieldStepResult::Advance { next_pc } => assert_eq!(next_pc, 3),
            other => panic!("B2 F8 18 should advance 3 bytes, got {other:?}"),
        }
    }
    assert!(!w.locomotion.player_party_bank, "CFLAG_CLR dropped it");
    assert_eq!(ctx.flags, 0, "the caller's context is untouched");
    {
        let mut host = FieldHostImpl { world: &mut w };
        let _ = vm::field::step(&mut host, &mut ctx, &[0xB1, 0xF8, 0x18], 0);
    }
    assert!(w.locomotion.player_party_bank, "CFLAG_SET raised it");
    assert_eq!(ctx.flags, 0);
    // A bit the port has no player word for stays on the caller's context,
    // and a non-player target never reaches the hook.
    {
        let mut host = FieldHostImpl { world: &mut w };
        let _ = vm::field::step(&mut host, &mut ctx, &[0xB1, 0xF8, 0x15], 0);
        let _ = vm::field::step(&mut host, &mut ctx, &[0xB2, 0x05, 0x18], 0);
    }
    assert_eq!(ctx.flags, 1 << 0x15);
    assert!(w.locomotion.player_party_bank);
}

/// The dropped bit is what the next clip pick reads: with it down, a script
/// clip on the player binds a scene-bank record (`move_id - 1`).
#[test]
fn a_script_dropped_party_bank_bit_sends_the_next_pick_to_the_scene_bank() {
    let mut w = world_with_anim();
    let mut ctx = FieldCtx::default();
    {
        let mut host = FieldHostImpl { world: &mut w };
        let _ = vm::field::step(&mut host, &mut ctx, &[0xB2, 0xF8, 0x18], 0);
    }
    w.field_player_script_clip(0x30);
    assert_eq!(scene_record(&w), Some(0x2F));
}

/// The system channel's per-tick store of the idle base (`0x80039D94`) runs
/// after the settle and only while the player is not movement-locked. So the
/// tick a conversation opens on still re-idles the base, and every locked tick
/// after it binds idle - the player who opened the talk running does not run
/// in place through it (retail capture: clip id `3` on the talk's first tick,
/// `2` after, no further base store while the box is open).
#[test]
fn the_system_channel_reset_idles_a_player_who_opened_a_talk_running() {
    let mut w = world_with_anim();
    // The talk's first tick: the pad step stored run, the settle bound it.
    w.locomotion.clip_base = legaia_engine_field::field_player_clip::BASE_RUN;
    w.field_settle_clip_tail();
    assert_eq!(w.locomotion.player_clip, 3);
    w.tick_field_system_channel_clip_reset();
    assert_eq!(
        w.locomotion.clip_base,
        legaia_engine_field::field_player_clip::BASE_IDLE
    );
    // The box is up from here on: the pad step is skipped and the lock
    // closes the reset, so the settle binds the base the first tick left.
    w.dialog.current = Some(DialogRequest {
        text_id: 0,
        inline: Vec::new(),
        world_x: 0,
        world_z: 0,
        depth_id: 0,
    });
    assert!(w.field_player_movement_locked());
    w.field_settle_clip_tail();
    assert_eq!(w.locomotion.player_clip, 2, "idle through the talk");
    // A base something else writes while the box is up stays put: retail's
    // reset does not run under the lock (the poked-walk capture).
    w.locomotion.clip_base = legaia_engine_field::field_player_clip::BASE_WALK;
    w.tick_field_system_channel_clip_reset();
    assert_eq!(
        w.locomotion.clip_base,
        legaia_engine_field::field_player_clip::BASE_WALK
    );
}

/// The movement-lock bit, a ledge hop and the tile board each close the
/// reset; a kind-0 warp does not (it clears the lock when it arms).
#[test]
fn the_reset_runs_through_a_warp_but_not_under_a_lock() {
    let mut w = world_with_anim();
    let s = w.player_actor_slot.unwrap() as usize;
    w.actors[s].move_state.flags |= 0x0008_0000;
    assert!(w.field_player_movement_locked());
    w.actors[s].move_state.flags &= !0x0008_0000;
    assert!(!w.field_player_movement_locked());
    w.arm_field_warp((10, 10));
    assert!(!w.field_player_movement_locked(), "a warp is not a lock");
    w.locomotion.clip_base = legaia_engine_field::field_player_clip::BASE_WALK;
    w.tick_field_system_channel_clip_reset();
    assert_eq!(
        w.locomotion.clip_base,
        legaia_engine_field::field_player_clip::BASE_IDLE
    );
}

/// `CC F8 50 lo hi`: op `4C 50` aimed at the player writes the player's
/// party-bank bit (`>= 0xF0` raises it) and its live model, not the caller's
/// context - `jagaroom`'s `CC F8 50 26 00` and `urudre1`'s `CC F8 50 F0 00`.
#[test]
fn a_player_targeted_model_set_lands_on_the_player() {
    let mut w = World::new();
    let mut ctx = FieldCtx::default();
    {
        let mut host = FieldHostImpl { world: &mut w };
        match vm::field::step(&mut host, &mut ctx, &[0xCC, 0xF8, 0x50, 0x26, 0x00], 0) {
            FieldStepResult::Advance { next_pc } => assert_eq!(next_pc, 5),
            other => panic!("CC F8 50 should advance 5 bytes, got {other:?}"),
        }
    }
    assert_eq!(w.locomotion.player_live_model, Some(0x26));
    assert!(
        !w.locomotion.player_party_bank,
        "a scene-bank id drops the bit"
    );
    assert_eq!((ctx.model_id, ctx.flags), (0, 0), "the caller is untouched");
    {
        let mut host = FieldHostImpl { world: &mut w };
        let _ = vm::field::step(&mut host, &mut ctx, &[0xCC, 0xF8, 0x50, 0xF0, 0x00], 0);
    }
    assert_eq!(w.locomotion.player_live_model, Some(0xF0));
    assert!(w.locomotion.player_party_bank, "a player-bank id raises it");
    // Scene entry restores the lead's own mesh.
    w.reset_field_warp_and_clip();
    assert_eq!(w.locomotion.player_live_model, None);
}

/// The op-`0x49` installer `FUN_801F1278` stands the player: clip base `2`,
/// `+0x5C = 2 + leader * 7` and the party-bank bit
/// (`0x801F1318..0x801F1354`), whatever clip was playing.
#[test]
fn an_op49_park_stands_the_player_on_the_leaders_idle_clip() {
    let mut w = world_with_anim();
    w.locomotion.clip_base = legaia_engine_field::field_player_clip::BASE_RUN;
    w.locomotion.player_clip = 3;
    w.locomotion.player_party_bank = false;
    w.run_submode_installer();
    assert_eq!(
        w.locomotion.clip_base,
        legaia_engine_field::field_player_clip::BASE_IDLE
    );
    assert_eq!(w.locomotion.player_clip, 2, "leader 0's idle id");
    assert!(w.locomotion.player_party_bank);
    assert_eq!(scene_record(&w), None, "bound in the party bank");
}

/// The player arm of `4C 51` writes the words every arm writes ahead of the
/// seat (`0x801E1828..0x801E1868`, before the identity compare at
/// `0x801E1954`): the depth byte's bit 7 is the party-bank bit the clip pick
/// then reads, and `+0x62` drops hold, clamp and reverse. `rugi` `P2[72]`
/// seats Vahn with `CC F8 51 22 52 04 07`: depth `04` drops the bit, so clip
/// 7 binds scene record 6 (his flight) instead of striding into the leader's
/// bank (slot 6, the hop's landing).
#[test]
fn a_player_seat_writes_the_party_bank_bit_from_its_depth_byte() {
    let mut w = world_with_anim();
    let slot = w.player_actor_slot.expect("player") as usize;
    w.actors[slot].move_state.local_flags |= legaia_engine_scene::field_env::ANIM_CLAMP;
    let mut ctx = FieldCtx {
        flags: legaia_engine_field::field_player_clip::PARTY_BANK_FLAG,
        ..FieldCtx::default()
    };
    {
        let mut host = FieldHostImpl { world: &mut w };
        match vm::field::step(
            &mut host,
            &mut ctx,
            &[0x4C, 0x51, 0x22, 0x52, 0x04, 0x07],
            0,
        ) {
            FieldStepResult::Advance { next_pc } => assert_eq!(next_pc, 6),
            other => panic!("4C 51 should advance 6 bytes, got {other:?}"),
        }
    }
    assert!(!w.locomotion.player_party_bank, "depth 04 drops the bit");
    assert_eq!(w.locomotion.player_clip, 7);
    assert_eq!(scene_record(&w), Some(6));
    assert_eq!(
        w.actors[slot].move_state.local_flags & legaia_engine_scene::field_env::ANIM_CLAMP,
        0,
        "the seat drops the clamp"
    );
    // Depth `0x84` raises it again: the same clip strides into the bank.
    {
        let mut host = FieldHostImpl { world: &mut w };
        let _ = vm::field::step(
            &mut host,
            &mut ctx,
            &[0x4C, 0x51, 0x22, 0x52, 0x84, 0x02],
            0,
        );
    }
    assert!(w.locomotion.player_party_bank);
    assert_eq!(scene_record(&w), None);
    assert_eq!(
        w.locomotion.player_anim.as_ref().unwrap().retail_slot(),
        Some(1)
    );
}

/// A return puts the old player object back, clamp and all, and seats the
/// clip base, bank and rate; the clamp comes down on his first free game
/// frame (`0x801D1694..0x801D16D4`), not while a record holds him. `town0b`
/// `P2[26]` starts the first fight of the Seru attack with the clamp up and
/// never takes it down.
#[test]
fn a_battle_return_rests_the_clip_and_the_free_player_drops_the_clamp() {
    use legaia_engine_vm::actor_tick::CLIP_CLAMP;
    let mut w = world_with_anim();
    w.actors[0].move_state.local_flags |= CLIP_CLAMP;
    w.actors[0].move_state.field_72 = 0x800;
    w.locomotion.player_party_bank = false;
    w.locomotion.player_clip_rate = 4;
    w.locomotion.clip_base = legaia_engine_field::field_player_clip::BASE_RUN;
    w.locomotion.clip_override = 0x24;
    w.seat_warp_field_return();
    assert_ne!(w.actors[0].move_state.local_flags & CLIP_CLAMP, 0);
    assert_eq!(w.actors[0].move_state.field_72, 0x1000);
    assert!(w.locomotion.player_party_bank);
    assert_eq!(w.locomotion.player_clip_rate, 8);
    assert_eq!(
        w.locomotion.clip_base,
        legaia_engine_field::field_player_clip::BASE_IDLE
    );
    // The loader's back-from-battle arm skips the override's clear.
    assert_eq!(w.locomotion.clip_override, 0x24);

    w.actors[0].move_state.flags |= 0x0008_0000;
    w.step_field_locomotion();
    assert_ne!(w.actors[0].move_state.local_flags & CLIP_CLAMP, 0);
    w.actors[0].move_state.flags &= !0x0008_0000;
    w.step_field_locomotion();
    assert_eq!(w.actors[0].move_state.local_flags & CLIP_CLAMP, 0);
}

/// What a script left in the words every field init resets does not ride
/// through a return, and neither do the walls it painted.
#[test]
fn a_field_return_resets_what_the_field_init_resets() {
    let mut w = world_with_anim();
    w.load_field_collision_grid(&[0x05; 0x4000]);
    w.terrain.latch_shipped_map();
    w.paint_field_collision(1, (0, 4), (0, 4), 0);
    assert_eq!(w.terrain.collision_grid[0], 0xF5);
    w.flags.story_flags = 0x0800_0000 | 0x400;
    w.presentation.tint = Some(legaia_engine_system::fade::SceneTintRamp::to_target(
        None, [0.0; 3], 0,
    ));
    w.presentation.clear_rgb = [72; 3];
    w.field_ripple.words = [4, 5, 6];
    w.camera.shake_amplitude = 9;
    w.audio.battle_sound_set = -1;
    w.seat_warp_field_return();
    assert_eq!(w.terrain.collision_grid[0], 0x05);
    assert_eq!(w.flags.story_flags, 0);
    assert!(w.presentation.tint.is_none());
    assert_eq!(w.presentation.clear_rgb, [0; 3]);
    assert_eq!(w.field_ripple.words, [0; 3]);
    assert_eq!(w.camera.shake_amplitude, 0);
    assert_eq!(w.audio.battle_sound_set, 0);
    assert_eq!(w.audio.sound_set_before_reset, -1);
}

/// The next scene's player is a new object too.
#[test]
fn a_scene_entry_spawns_the_player_with_a_looping_clip() {
    let mut w = world_with_anim();
    w.actors[0].move_state.local_flags |= legaia_engine_vm::actor_tick::CLIP_CLAMP;
    w.install_field_player(0);
    assert_eq!(
        w.actors[0].move_state.local_flags,
        crate::world::PLAYER_SPAWN_CLIP_WORD
    );
}

/// A record's end-latch wait on the player reads the body's own loop, however
/// far a copy of the cursor had run without it.
#[test]
fn the_script_cursor_stands_on_the_bodys_loop() {
    let mut w = world_with_bank();
    let anim = w.locomotion.player_anim.as_mut().unwrap();
    anim.seat_bank_clip(1, 24, false);
    let step = anim.playing_step().unwrap() as i16;
    let clip = w.player_script_clip(99);
    assert_eq!((clip.cursor, clip.frames, clip.rate), (24, 6, step));
    // A poked move of the leader's bank is the same clip under its own id.
    clip.anim_id = 2;
    clip.cursor = 80;
    assert_eq!(w.player_script_clip(99).cursor, 24);
    // Another clip's copy is left to run.
    let clip = w.player_script_clip(99);
    (clip.anim_id, clip.cursor) = (5, 80);
    assert_eq!(w.player_script_clip(99).cursor, 80);
}

/// A script's seat (`A3 F8 <tx> <tz>`) one tile over is no walk step.
#[test]
fn a_scripted_seat_does_not_start_the_walk() {
    let mut w = world_with_bank();
    w.detect_field_actor_motion();
    let mut ctx = FieldCtx {
        script_id: 0xF8,
        flags: 0x0100_0000,
        ..Default::default()
    };
    let mut host = FieldHostImpl { world: &mut w };
    vm::field::step(&mut host, &mut ctx, &[0x23, 0x01, 0x01], 0);
    w.detect_field_actor_motion();
    let slot = w.player_actor_slot.unwrap();
    assert!(!w.locomotion.actor_moving.contains(&slot));
    // The same distance walked is one.
    w.actors[usize::from(slot)].move_state.world_x += 16;
    w.detect_field_actor_motion();
    assert!(w.locomotion.actor_moving.contains(&slot));
}

/// A move a script makes keeps the standing clip, as in retail, until the
/// script walk is on.
#[test]
fn a_scripted_slide_walks_only_with_the_script_walk_on() {
    for on in [false, true] {
        let mut w = world_with_bank();
        assert!(!w.locomotion.script_walk, "a bare world is retail's");
        w.locomotion.script_walk = on;
        w.detect_field_actor_motion();
        let slot = w.player_actor_slot.unwrap();
        w.actors[usize::from(slot)].move_state.world_x += 16;
        w.detect_field_actor_motion();
        assert!(w.locomotion.actor_moving.contains(&slot));
        let anim = w.locomotion.player_anim.as_ref().unwrap();
        assert_eq!(anim.moved_this_frame, on);
    }
}

/// The follow focus' pin is the player's place on a game frame's own tick, on
/// the overworld as in a field; a vsync between two frames keeps the last.
#[test]
fn the_player_pin_is_noted_once_a_game_frame() {
    let mut w = world_with_bank();
    let slot = usize::from(w.player_actor_slot.unwrap());
    w.clock.game_tick_fired = true;
    w.actors[slot].move_state.world_x = 100;
    w.note_player_pin();
    w.actors[slot].move_state.world_x = 140;
    w.clock.game_tick_fired = false;
    w.note_player_pin();
    let x = |w: &World| w.locomotion.player_pins.map(|p| p.map(|p| p[0]));
    assert_eq!(x(&w)[1], Some(100));
    w.clock.game_tick_fired = true;
    w.note_player_pin();
    assert_eq!(x(&w), [Some(100), Some(140)]);
}

/// Op `4C C0` on the player draws one random word and seats the clip he plays
/// on that frame. A scene clip the same script named has not bound yet, so the
/// frame waits for it; a player who plays no clip draws nothing.
#[test]
fn a_random_phase_on_the_player_lands_on_the_clip_he_is_given() {
    let mut w = world_with_bank();
    let slot = usize::from(w.player_actor_slot.unwrap());
    let cursor = |w: &World| {
        let (source, _, cursor, _) = w.locomotion.player_anim.as_ref().unwrap().playing_clip();
        (source, cursor)
    };
    w.locomotion
        .player_anim
        .as_mut()
        .unwrap()
        .seat_bank_clip(3, 0, false);
    w.locomotion.player_clip = 0;
    let rng = w.rng_state;
    assert!(!w.randomize_player_clip_phase());
    assert_eq!((w.rng_state, cursor(&w)), (rng, ("bank", 0)));

    // The word the op will draw, off a copy of the generator.
    let drawn = |w: &mut World| {
        let was = w.rng_state;
        let word = w.next_rand();
        w.rng_state = was;
        word
    };
    w.rng_state = 0x1234_5678;
    while drawn(&mut w) % 6 == 0 {
        w.next_rand();
    }
    w.locomotion.player_clip = 4;
    let word = drawn(&mut w);
    assert!(w.randomize_player_clip_phase());
    assert_eq!(cursor(&w), ("bank", (word % 6) << 4));
    let pose = w.actors[slot].pose_frame.as_ref().unwrap();
    let anim = w.locomotion.player_anim.as_mut().unwrap();
    assert_eq!(pose.bone_outputs, anim.seat_phase(word).bone_outputs);

    // A seat still queued for the frame tail: the draw waits beside it.
    let stood = cursor(&w);
    w.locomotion.player_move_cues.push(5);
    let word = drawn(&mut w);
    assert!(w.randomize_player_clip_phase());
    assert_eq!(cursor(&w), stood);
    assert_eq!(w.locomotion.player_phase_draw.take(), Some(word));
    w.locomotion.player_move_cues.clear();

    // A scene record named by the script, resolved in the frame tail.
    let scene = synth_anm_bundle(&[(2, 7), (2, 7)]);
    w.locomotion
        .player_anim
        .as_mut()
        .unwrap()
        .select_scene_record(Some(1));
    while drawn(&mut w) % 7 == 0 {
        w.next_rand();
    }
    let word = drawn(&mut w);
    let before = cursor(&w);
    assert!(w.randomize_player_clip_phase());
    assert_eq!(cursor(&w), before, "the old clip keeps its frame");
    w.drain_field_anim_cues(Some(&scene), None, |_| None);
    assert_eq!(cursor(&w), ("scene", (word % 7) << 4));
    assert_eq!(w.locomotion.player_phase_draw, None, "the draw is spent");
}

/// A poke of the clip the player already plays starts it over and steps it
/// once: the op stores `-2` over the bound id ahead of its consumer call
/// (`0x801DE9B4`), so the call never finds the id unchanged.
#[test]
fn a_talks_second_poke_of_the_same_clip_starts_it_over() {
    let mut w = world_with_anim();
    w.locomotion.player_party_bank = true;
    w.locomotion.clip_override = 0;
    w.locomotion.party_clip_meta = vec![(8, false, 0); 64];
    w.clock.game_tick_live = true;
    w.clock.game_tick_fired = true;
    w.clock.frame_step = 2;
    let player = legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET;
    w.poke_player_clip_behind_tick(4);
    w.props.bank.actor_clip_mut(player).unwrap().cursor = 72;
    w.poke_player_clip_behind_tick(4);
    assert_eq!(w.props.bank.actor_clip(player).unwrap().cursor, 16);
}

/// The field init's sweep on a battle return retires the morph-weight actors
/// (`0x801D759C..0x801D75B4`) ahead of the entry script, whose `4C D8` ops
/// stand up a new set.
#[test]
fn a_battle_return_retires_the_morph_weight_actors() {
    use legaia_engine_field::actor_handler::ActorHandler;
    let mut w = world_with_anim();
    w.actors[5].active = true;
    w.actors[5].handler = ActorHandler::MorphWeights;
    w.actors[6].active = true;
    w.actors[6].handler = ActorHandler::ActorTick;
    w.seat_warp_field_return();
    w.retire_yielded_actors();
    assert!(!w.actors[5].active);
    assert!(w.actors[6].active);
}
