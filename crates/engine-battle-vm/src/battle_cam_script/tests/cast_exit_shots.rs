//! The summon close-up, the battle-over hold, the win pose, the stand-off and the escape shots.

use super::*;

/// `FUN_801DC0A0` case `0x12` against the `puera_summon_mid_cast` capture:
/// the ramp saturated at `0xC8` gives retail's pitch `3696` (`-400`), and an
/// accumulator of `649` lands the eye height on the captured `2066`.
#[test]
fn the_summon_cast_close_up_matches_a_captured_frame() {
    let actor = BattleCamActor {
        facing: 0,
        world: [300.0, -40.0, -800.0],
        height: None,
    };
    let (pose, raw_z) = summon_cast_framing(actor, None, 649, 0xC8);
    // The focus is the body pair `+0x3C` / `+0x40` when one is known.
    let (bodied, _) = summon_cast_framing(actor, Some([123.0, -456.0]), 649, 0xC8);
    assert_eq!(bodied.focus, [123.0, 0.0, -456.0]);
    assert_eq!(pose.pitch, -400.0);
    assert_eq!((pose.pitch as i32).rem_euclid(4096), 3696);
    assert_eq!(pose.tr[1], 2066.0);
    assert_eq!(raw_z, 0x680 - 3 * 649);
    assert_eq!(pose.tr[2], prescale_tr_z(raw_z));
    assert_eq!(pose.yaw, (649 * 2 + 0x500) as f32);
    // The focus is the caster's X/Z at floor height.
    assert_eq!(pose.focus, [300.0, 0.0, -800.0]);
}

/// While the action SM sits in the summon band's `0x33` / `0x34`, the
/// action camera walks to the cast close-up, not case 6's framing.
#[test]
fn the_summon_band_frames_the_cast_close_up() {
    let mut cam = BattleCamera::new(BattleCamPhase::Menu, 0);
    cam.set_phase(BattleCamPhase::Action);
    cam.observe_action_state(0x32);
    cam.observe_action_state(0x34);
    for f in 1..=200u64 {
        cam.advance_to(f * 2);
    }
    let c = cam.attack.ctx;
    let (want, _) = summon_cast_framing(cam.actor, cam.acting_body, c.accum, c.ramp);
    let got = cam.framing_pose();
    assert_eq!(got.pitch, want.pitch);
    assert!(
        (got.tr[1] - want.tr[1]).abs() <= 32.0,
        "{got:?} vs {want:?}"
    );
}

/// The capture harness's accumulator alignment: the close-up is carried from
/// the accumulator its last camera step ran on to the capture's, a pass
/// restarts there, and a gap wider than a pass is left for the channel to
/// read.
#[test]
fn the_close_up_accumulator_aligns_within_a_pass() {
    let mut cam = BattleCamera::new(BattleCamPhase::Menu, 0);
    cam.set_phase(BattleCamPhase::Action);
    cam.observe_action_state(0x32);
    cam.observe_action_state(0x34);
    // An odd frame: one display frame past the last camera step.
    for f in 1..=81u64 {
        cam.advance_to(f);
    }
    assert_eq!(cam.frame_accum, 1);
    let have = cam.close_up_accum();
    let before = cam.framing_pose();
    // Outside the tolerance nothing moves.
    assert!(!cam.align_close_up_accum(have + 32));
    assert_eq!(cam.framing_pose(), before);
    assert_eq!(cam.close_up_accum(), have);
    // Two vsyncs back: the pose was stepped on `have - 8`, so it is carried
    // `-8` of accumulator - `2` a unit on the yaw and the eye height.
    assert!(cam.align_close_up_accum(have - 16));
    let after = cam.framing_pose();
    assert_eq!(cam.close_up_accum(), have - 16);
    assert_eq!(cam.frame_accum, 0);
    assert_eq!(after.tr[1], before.tr[1] - 16.0);
    assert_eq!(after.yaw, (before.yaw - 16.0).rem_euclid(4096.0));
    assert_eq!(after.pitch, before.pitch);
    assert_eq!(after.focus, before.focus);
    // Already there: no move.
    assert!(!cam.align_close_up_accum(have - 16));
    // The same accumulator between two camera steps still moves the pose up
    // to the capture's pass boundary.
    cam.advance_to(82);
    let (acc, mid) = (cam.close_up_accum(), cam.framing_pose());
    assert_eq!(cam.frame_accum, 1);
    assert!(cam.align_close_up_accum(acc));
    assert_eq!(cam.framing_pose().tr[1], mid.tr[1] + 16.0);
    // Outside the summon close-up it is inert.
    cam.observe_action_state(0x35);
    assert!(!cam.align_close_up_accum(acc + 8));

    // An early capture, the ramp still under its cap: the pitch is `-2` a
    // unit of ramp and is carried with the rest.
    let mut cam = BattleCamera::new(BattleCamPhase::Menu, 0);
    cam.set_phase(BattleCamPhase::Action);
    cam.observe_action_state(0x33);
    cam.attack.ctx.accum = 0;
    cam.attack.ctx.ramp = 0;
    cam.advance_to(2);
    cam.advance_to(3);
    let (acc, before) = (cam.close_up_accum(), cam.framing_pose());
    assert_eq!((acc, cam.attack.ctx.ramp, cam.frame_accum), (24, 24, 1));
    assert!(cam.align_close_up_accum(acc));
    assert_eq!(cam.framing_pose().pitch, before.pitch - 16.0);
    assert_eq!(cam.attack.ctx.ramp, 24);
}

/// **The battle-over arm's win-pose script, pinned against retail RAM.**
/// `noa_levelup_banner` is parked in the results hold with Vahn (character
/// `1`, seat 0) posing `0x14`: display trio `(78, -183, -15)`, heading
/// `562`, `ctx[+0x87C] = 616`, `ctx[+0x26E] = 0xC8`. The rotation trio reads
/// pitch `-0x20` and yaw `0x800 - 562 = 1486` exactly, the focus is the
/// display X / Z on the floor, and TR is one tween step short of the arm's
/// target (`(0, 941, 1830)` against `(0, 928, prescale(1126))`), walking
/// down from the stand-off pose the load window left.
#[test]
fn the_battle_over_arm_reproduces_the_results_hold_capture() {
    let vahn = BattleCamActor {
        facing: 562,
        world: [78.0, -183.0, -15.0],
        height: None,
    };
    let f = ActionFraming {
        battle_over: true,
        char_id: 1,
        anim_id: 0x14,
        accum: 616,
        ramp: 0xC8,
        ..Default::default()
    };
    let p = action_framing(vahn, f);
    assert_eq!(p.pitch, -32.0);
    assert_eq!(p.yaw, 1486.0);
    // TR.y = -5 * -183 + (616 >> 3) - 0x40; TR.z = 0x500 - (616 >> 2).
    assert_eq!(p.tr, [0.0, 928.0, prescale_tr_z(1126)]);
    assert_eq!(f.raw_z(), 1126);
    assert_eq!(p.focus, [78.0, 0.0, -15.0], "display X / Z on the floor");
    // The capture is mid-chase toward that target, from above on both.
    assert!(941.0 > p.tr[1] && 1830.0 > p.tr[2]);
}

/// The script's dispatch edges: character `4`'s fixed arm, an unknown
/// character or a pose outside `0x11..=0x18` editing nothing, and the one
/// pose that skips the height floor.
#[test]
fn the_win_pose_script_dispatch() {
    let ground = BattleCamActor {
        facing: 0,
        world: [0.0, 0.0, 0.0],
        height: None,
    };
    let over = ActionFraming {
        battle_over: true,
        accum: 800,
        ramp: 0x40,
        ..Default::default()
    };
    // Character 4: pitch 0x80 then the floor's quarter-shortfall on top.
    let terra = battle_over_slots(ground, ActionFraming { char_id: 4, ..over });
    assert_eq!(terra.tr_z, 100 + 0x680);
    assert_eq!(terra.pitch, 0x80 + 0x280 / 4);
    assert_eq!(terra.tr_y, 0x280);
    // Character 0 / out-of-range pose: the base and the floor only.
    for f in [
        ActionFraming { char_id: 0, ..over },
        ActionFraming {
            char_id: 1,
            anim_id: 0x19,
            ..over
        },
    ] {
        let s = battle_over_slots(ground, f);
        assert_eq!((s.tr_y, s.tr_z, s.pitch), (0x280, 0x500, 0xA0), "{f:?}");
    }
    // Character 2 posing 0x16 keeps a TR.y under the floor.
    let noa = battle_over_slots(
        ground,
        ActionFraming {
            char_id: 2,
            anim_id: 0x16,
            ..over
        },
    );
    assert_eq!(noa.tr_y, (800 >> 3) - 0xC0, "no floor");
    assert_eq!(noa.pitch, 0x100);
    // Tables 2 and 3 alias their last entry to arm 1; table 1 aliases 6/7
    // to 0/1.
    let at = |c: u8, a: u8| {
        battle_over_slots(
            ground,
            ActionFraming {
                char_id: c,
                anim_id: a,
                ..over
            },
        )
    };
    assert_eq!(at(1, 0x17), at(1, 0x11));
    assert_eq!(at(1, 0x18), at(1, 0x12));
    assert_eq!(at(2, 0x18), at(2, 0x12));
    assert_eq!(at(3, 0x18), at(3, 0x12));
}

/// Case 8's **stand-off** arm: a dead target whose node is gone frames the
/// acting actor alone at `TR (0, 0x400, radius * 5 / 2)`, level, yaw from
/// the target's heading plus the live ladder.
#[test]
fn a_gone_target_takes_the_stand_off_arm() {
    let mut cam = BattleCamera::new(BattleCamPhase::ActionEnd, 0);
    cam.set_actor(BattleCamActor {
        facing: 562,
        world: [78.0, -183.0, -15.0],
        height: None,
    });
    cam.action_yaw = 0x10;
    cam.attack.ctx.phase_cursor = 1;
    cam.target = Some(PostActionTarget {
        world: [600.0, 0.0, 800.0],
        live: false,
        facing: (562 + 0x800) & 0xFFF,
        node_gone: true,
        ..PostActionTarget::default()
    });
    let (pose, raw_z) = cam.action_end_pose();
    assert_eq!(raw_z, PARTY_BODY_RADIUS * 5 / 2);
    assert_eq!(pose.tr, [0.0, 1024.0, prescale_tr_z(1600)]);
    assert_eq!(pose.pitch, 0.0);
    assert_eq!(pose.focus, [78.0, 0.0, -15.0], "the actor, not the corpse");
    let yaw: i32 = -((562 + 0x800) & 0xFFF) - ((1 << 9) - 0x100) + 0x10;
    assert_eq!(pose.yaw, yaw.rem_euclid(4096) as f32);
    assert_eq!(cam.action_yaw, 0x10, "the stand-off arm keeps the ladder");
}

/// The lone-monster defeat bypass (`0x801D6AC8..0x801D6AF0`) takes the same
/// stand-off arm with the node still drawn.
#[test]
fn a_lone_scripted_monster_dying_in_place_takes_the_stand_off_arm() {
    let mk = |node_gone: bool, lone_defeat: bool| {
        let mut cam = BattleCamera::new(BattleCamPhase::ActionEnd, 0);
        cam.set_actor(BattleCamActor {
            facing: 562,
            world: [78.0, -183.0, -15.0],
            height: None,
        });
        cam.target = Some(PostActionTarget {
            world: [600.0, 0.0, 800.0],
            live: false,
            facing: 7,
            node_gone,
            lone_defeat,
            ..PostActionTarget::default()
        });
        cam.action_end_pose()
    };
    assert_eq!(mk(false, true), mk(true, false));
    assert_ne!(mk(false, true), mk(false, false));
}

#[test]
fn escape_shot_cuts_to_the_reverse_angle_and_holds_it() {
    let mut cam = traced_cam(BattleCamPhase::Menu);
    cam.arm_escape_shot();
    assert_eq!(cam.pose().yaw, ESCAPE_SNAP_YAW, "the snap lands at once");
    // 0x30 display frames of tween, then the landed pose holds through any
    // state the run band and the teardown pass through.
    for f in 1..=0x30u64 {
        cam.advance_to(f);
    }
    let landed = cam.pose();
    assert_eq!(landed.yaw, 2048.0);
    assert_eq!(landed.tr, [0.0, 1536.0, 0.0]);
    assert_eq!(landed.focus, [0.0, 0.0, 1024.0]);
    for (i, state) in [0x65u8, 0x66, 0x50, 0x00].into_iter().enumerate() {
        cam.observe_action_state(state);
        cam.advance_to(0x30 + 2 * (i as u64 + 1));
    }
    assert_eq!(
        cam.pose().yaw,
        2048.0,
        "no framing case takes the camera back"
    );
    assert_eq!(cam.pose().focus, landed.focus);
}

/// The Spikefish flute's module stages the flee from an arm that arms a shot of
/// its own first; handed in behind the flee's, that shot does not take the
/// camera back.
#[test]
fn a_module_shot_does_not_replace_the_escape_shot() {
    let mut cam = traced_cam(BattleCamPhase::Menu);
    cam.arm_escape_shot();
    let (far, raw_z) = ModuleShot {
        angles: [0; 3],
        tr: [0, 0x2400, 0x4E20],
        focus: [0; 3],
        frames: 0x20,
    }
    .pose();
    cam.arm_module_shot(far, raw_z, 0x20);
    for f in 1..=0x30u64 {
        cam.advance_to(f);
    }
    assert_eq!(cam.pose().yaw, 2048.0);
    assert_eq!(cam.pose().tr, [0.0, 1536.0, 0.0]);
}

/// The magic exit's camera write (`0x801E4958..0x801E497C`): on the
/// `0x2E -> 0x50` edge a pitch at or above `0x191` snaps to pitch `0`, eye Y
/// `0x500`; a lower pitch, or any other edge, leaves the framing alone.
#[test]
fn magic_exit_edge_snaps_a_steep_pitch() {
    let mut cam = BattleCamera::new(BattleCamPhase::Menu, 0);
    cam.observe_action_state(0x2E);
    cam.pose.pitch = 0x191 as f32;
    cam.pose.tr[1] = 300.0;
    cam.observe_action_state(0x50);
    assert_eq!((cam.pose.pitch, cam.pose.tr[1]), (0.0, 1280.0));

    let mut cam = BattleCamera::new(BattleCamPhase::Menu, 0);
    cam.observe_action_state(0x2E);
    cam.pose.pitch = 0x190 as f32;
    cam.pose.tr[1] = 300.0;
    cam.observe_action_state(0x50);
    assert_eq!((cam.pose.pitch, cam.pose.tr[1]), (400.0, 300.0));

    let mut cam = BattleCamera::new(BattleCamPhase::Menu, 0);
    cam.observe_action_state(0x51);
    cam.pose.pitch = 0x400 as f32;
    cam.observe_action_state(0x50);
    assert_eq!(cam.pose.pitch, 1024.0);
}

/// A granted flee's wait (`0x65`) backs the eye off `32 * step` a pass
/// (`0x801E59A4..0x801E59BC`) once the escape shot owns the camera.
#[test]
fn escape_wait_backs_the_eye_away() {
    let mut cam = BattleCamera::new(BattleCamPhase::Menu, 0);
    for f in 1..=40u64 {
        cam.advance_to(f * 2);
    }
    cam.arm_escape_shot();
    cam.observe_action_state(0x64);
    for f in 41..=200u64 {
        cam.advance_to(f * 2);
    }
    let settled = cam.pose.tr[2];
    cam.observe_action_state(0x65);
    cam.advance_to(402);
    assert_eq!(cam.pose.tr[2], settled - 64.0);
}

/// A module drift under a shot in flight, against the walker `FUN_8002149C`:
/// a component the shot moves lands on the shot's endpoint whatever drifted
/// into it meanwhile (the walk stores the endpoint once reached), while a
/// component the shot leaves alone (increment `0`, skipped by the walker)
/// keeps every drift. Once the shot has landed every drift sticks.
#[test]
fn a_drift_under_a_moving_shot_is_spent_and_kept_on_a_still_one() {
    let mut cam = BattleCamera::new(BattleCamPhase::Menu, 0);
    cam.pose = BattleCamPose {
        pitch: 0.0,
        yaw: 0.0,
        tr: [0.0, 1536.0, 5000.0],
        focus: [0.0, 0.0, 0.0],
        roll: 0.0,
    };
    let shot = ModuleShot {
        angles: [0, 0, 0],
        tr: [0, 0x600, 0x800],
        focus: [0, 0, 0],
        frames: 0x20,
    };
    let (target, raw_z) = shot.pose();
    cam.arm_module_shot(target, raw_z, u32::from(shot.frames));
    let mut drifted = 0.0;
    while !cam.module_glide.is_some_and(|g| g.landed()) {
        cam.drift_module(0, 0, 4, 4);
        drifted += 4.0;
        cam.step_module_shot();
    }
    assert_eq!(cam.pose.tr[2], target.tr[2], "TR z lands on the endpoint");
    assert_eq!(cam.pose.tr[1], 1536.0 + drifted, "TR y keeps its drift");
    cam.drift_module(0, 0, 0, 4);
    cam.step_module_shot();
    assert_eq!(
        cam.pose.tr[2],
        target.tr[2] + 4.0,
        "a landed shot keeps a drift"
    );
}

/// A module shot walks retail's builder increments: `ceil(|gap| / frames)`
/// a vsync, times the pass's frame step, each component landing on its own
/// (`FUN_801D829C` / `FUN_8002149C`). PROT 0905's arm-1 shot from the arm-0
/// cut (pitch `0`, yaw `0x60C`, TR `(0, 0x5E0, 0x800)`) onto pitch `-0x60`,
/// yaw `0x9F4`, TR `(0, 0x580, 0x80)` over `0x60` frames: a PCSX-Redux cast
/// steps yaw `22`, pitch `2`, TR y `2` and TR z `64` a step-`2` pass, so
/// the yaw (`1000` units) lands on the `46`th pass, ahead of the rest.
#[test]
fn a_module_shot_walks_the_builders_per_vsync_increments() {
    let mut cam = BattleCamera::new(BattleCamPhase::Action, 0);
    let cut = ModuleShot {
        angles: [0, 0x60C, 0],
        tr: [0, 0x5E0, 0x800],
        focus: [0, 0, 0],
        frames: 1,
    };
    let (pose, raw_z) = cut.pose();
    cam.arm_module_shot(pose, raw_z, u32::from(cut.frames));
    assert_eq!(cam.pose.yaw, 1548.0);
    let shot = ModuleShot {
        angles: [-0x60, 0x9F4, 0],
        tr: [0, 0x580, 0x80],
        focus: [0, 0, 0],
        frames: 0x60,
    };
    let (target, raw_z) = shot.pose();
    cam.arm_module_shot(target, raw_z, u32::from(shot.frames));
    let start = cam.pose;
    cam.step_module_shot();
    assert_eq!(cam.pose.yaw - start.yaw, 22.0);
    assert_eq!(cam.pose.pitch - start.pitch, -2.0);
    assert_eq!(cam.pose.tr[1] - start.tr[1], -2.0);
    assert_eq!(cam.pose.tr[2] - start.tr[2], -64.0);
    for _ in 1..45 {
        cam.step_module_shot();
    }
    assert_eq!(
        cam.pose.yaw,
        1548.0 + 45.0 * 22.0,
        "45 passes in, still walking"
    );
    cam.step_module_shot();
    assert_eq!(cam.pose.yaw, 2548.0, "the yaw lands on pass 46");
    assert!(cam.pose.pitch > -96.0, "the pitch has not");
    assert!(!cam.module_glide.is_some_and(|g| g.landed()));
    for _ in 0..2 {
        cam.step_module_shot();
    }
    assert_eq!(cam.pose.pitch, -96.0);
    // The pitch's arc (`96`) is spent exactly, and a lane lands only once its
    // arc goes negative (`bgez` at `0x8002151C`): one more pass overshoots
    // and stores the endpoint, and the task ends there.
    assert!(!cam.module_glide.is_some_and(|g| g.landed()));
    cam.step_module_shot();
    assert_eq!(cam.pose.pitch, -96.0);
    assert!(
        cam.module_glide.is_some_and(|g| g.landed()),
        "every component home"
    );
}

/// The walker lands an angle lane off its remaining arc, not off the live
/// angle (`FUN_8002149C` `0x800214C0..0x80021534`, the arc seeded by
/// `FUN_80021248`). PROT 0962's arm-2 shot turns the yaw from `2484` across
/// the wrap onto `0x011` over `0xC` frames while arm 3 drifts TR z every
/// pass: the drift re-masks the live yaw to 12 bits once it passes `0x1000`,
/// and the turn must still end there - `koru_pre_gigaton_press` holds yaw
/// `17` through arm 3 - rather than walking a second full turn up to an
/// endpoint the masked value now sits below.
#[test]
fn a_module_shot_lands_its_yaw_across_the_wrap_under_a_drift() {
    let mut cam = BattleCamera::new(BattleCamPhase::Action, 0);
    let cut = ModuleShot {
        angles: [6, 2484, 0],
        tr: [0, 0x4D6, 0x1000],
        focus: [0, 0, 0],
        frames: 1,
    };
    let (pose, raw_z) = cut.pose();
    cam.arm_module_shot(pose, raw_z, u32::from(cut.frames));
    let shot = ModuleShot {
        angles: [0x20, 0x011, 0],
        tr: [0, 0x400, 0x800],
        focus: [0, 0, 0],
        frames: 0xC,
    };
    let (target, raw_z) = shot.pose();
    cam.arm_module_shot(target, raw_z, u32::from(shot.frames));
    for _ in 0..40 {
        cam.step_module_shot();
        cam.drift_module(0, 0, 0, 8);
        assert!(
            cam.pose.yaw.rem_euclid(4096.0) >= 2484.0 || cam.pose.yaw.rem_euclid(4096.0) <= 17.0,
            "the yaw only walks the short arc: {}",
            cam.pose.yaw
        );
    }
    assert_eq!(cam.pose.yaw.rem_euclid(4096.0), 17.0);
}

/// The magic band's shot remembers the step that first framed its case:
/// a re-arm of the same case keeps that frame, a hand-off to another case
/// restarts it, and leaving the band drops it. A frame older than it was
/// drawn by the framing before the shot (the retail-compare retake reads
/// this).
#[test]
fn the_spell_shot_remembers_the_step_that_armed_its_case() {
    let mut cam = BattleCamera::new(BattleCamPhase::Menu, 0);
    cam.set_phase(BattleCamPhase::Action);
    cam.observe_action_state(0x2A);
    cam.advance_to(2);
    assert_eq!(cam.spell_shot_armed_at(), None);
    cam.observe_action_state(0x2B);
    let call = |case| SpellCamInputs {
        case,
        frame_step: 2,
        ..SpellCamInputs::default()
    };
    cam.spell_cam = Some(call(7));
    cam.advance_to(4);
    assert_eq!(cam.spell_shot_armed_at(), Some(4));
    cam.spell_cam = Some(call(7));
    cam.advance_to(6);
    assert_eq!(cam.spell_shot_armed_at(), Some(4));
    cam.spell_cam = Some(call(8));
    cam.advance_to(8);
    assert_eq!(cam.spell_shot_armed_at(), Some(8));
    cam.observe_action_state(0x50);
    assert_eq!(cam.spell_shot_armed_at(), None);
}

/// Case `0xE` turns the yaw a step past the live one each pass, so its
/// endpoint is no fixed angle: aligned to a retail instant on the same
/// pitch and eye, the live yaw is taken as retail's clock reading.
#[test]
fn a_turning_spell_shot_aligns_its_yaw_as_a_clock() {
    let mut cam = BattleCamera::new(BattleCamPhase::Menu, 0);
    cam.set_phase(BattleCamPhase::Action);
    cam.observe_action_state(0x2B);
    cam.spell_cam = Some(SpellCamInputs {
        case: 0x0E,
        frame_step: 2,
        depth_raw: 0x800,
        ..SpellCamInputs::default()
    });
    cam.advance_to(2);
    let target = cam.glide_target();
    let mut retail = target;
    retail.yaw = (target.yaw + 195.0).rem_euclid(4096.0);
    let mask = cam.align_glide_origin_to(retail, retail, target);
    assert_ne!(mask & 2, 0);
    assert_eq!(cam.pose.yaw, retail.yaw);
    // A non-turning shot keeps a yaw whose endpoint disagrees.
    let mut cam = BattleCamera::new(BattleCamPhase::Menu, 0);
    cam.set_phase(BattleCamPhase::Action);
    cam.observe_action_state(0x2B);
    cam.spell_cam = Some(SpellCamInputs {
        case: 0x07,
        frame_step: 2,
        depth_raw: 0x800,
        ..SpellCamInputs::default()
    });
    cam.advance_to(2);
    let target = cam.glide_target();
    let mut retail = target;
    retail.yaw = (target.yaw + 195.0).rem_euclid(4096.0);
    assert_eq!(cam.align_glide_origin_to(retail, retail, target) & 2, 0);
}

/// The `0x2A` pass that stores `0x2B` calls neither camera driver
/// (`0x801E4774..0x801E479C`), so it adds nothing to the accumulator: three
/// step-`3` passes past a cast clip's commit read accumulator `48` beside
/// cursor `36` (`battle_tower_guardian_windhash_mid_cast`).
#[test]
fn the_magic_chain_exit_pass_adds_nothing_to_the_accumulator() {
    let mut cam = BattleCamera::new(BattleCamPhase::Menu, 0);
    cam.set_phase(BattleCamPhase::Action);
    cam.set_pass_granular(true);
    cam.set_frame_step(3);
    cam.observe_action_state(0x29);
    cam.observe_action_state(0x2A);
    cam.observe_active_commits(0);
    cam.observe_active_commits(1);
    assert_eq!(cam.close_up_accum(), 0);
    cam.observe_chain_exit_pass(true);
    cam.advance_to(3);
    assert_eq!(cam.close_up_accum(), 0);
    cam.observe_chain_exit_pass(false);
    cam.observe_action_state(0x2B);
    cam.advance_to(6);
    assert_eq!(cam.close_up_accum(), 24);
    cam.advance_to(9);
    assert_eq!(cam.close_up_accum(), 48);
}

/// On the per-vsync cadence the same pass holds the accumulator for its
/// step's vsyncs.
#[test]
fn the_magic_chain_exit_pass_holds_on_the_vsync_cadence_too() {
    let mut cam = BattleCamera::new(BattleCamPhase::Menu, 0);
    cam.set_phase(BattleCamPhase::Action);
    cam.set_frame_step(2);
    cam.observe_action_state(0x2A);
    cam.observe_active_commits(0);
    cam.observe_active_commits(1);
    cam.observe_chain_exit_pass(true);
    cam.advance_to(1);
    cam.observe_chain_exit_pass(false);
    cam.advance_to(2);
    assert_eq!(cam.close_up_accum(), 0);
    cam.advance_to(3);
    assert_eq!(cam.close_up_accum(), 8);
}

/// A yaw the ease band placed short of the engine's own endpoint is stood
/// on the displayed yaw; an exact endpoint, or a yaw the alignment left
/// alone, is not touched (`battle_rikuroa_party_vahn_chain_open`: retail's
/// recover endpoint `592`, the replay's `564`).
#[test]
fn an_eased_yaw_is_stood_on_the_shown_yaw() {
    let mut cam = BattleCamera::new(BattleCamPhase::Menu, 0);
    cam.set_phase(BattleCamPhase::Action);
    let mut end = cam.pose;
    end.yaw = 592.0;
    let mut target = end;
    target.yaw = 564.0;
    let mut shown = end;
    shown.yaw = 1125.0;
    cam.pose.yaw = 1097.0;
    assert_eq!(cam.seat_eased_yaw(shown, end, target, 0), 0);
    assert_eq!(cam.pose.yaw, 1097.0);
    assert_eq!(cam.seat_eased_yaw(shown, end, end, 2), 0);
    assert_eq!(cam.pose.yaw, 1097.0);
    assert_eq!(cam.seat_eased_yaw(shown, end, target, 2), 2);
    assert_eq!(cam.pose.yaw, 1125.0);
}

/// A granted flee's eye-Z pull against retail (PCSX-Redux, a granted flee
/// run on from `battle_menu_rugi_barra_retail`, step `2`): every pass from
/// the roll's own on pulls `0x800840C0` by `32 * step` ahead of the walker,
/// so TR.z leaves the roll's pass at `0x2000 - 64 - 342`, lands on the
/// shot's `0` early and holds there while the yaw walks, then falls `64` a
/// pass; the teardown's pass pulls twice (the sequencer's escape arm runs on
/// it) and every sequencer pass after it once.
#[test]
fn a_granted_flee_pulls_the_eye_in_every_pass_ahead_of_the_walk() {
    let mut cam = BattleCamera::new(BattleCamPhase::Menu, 0);
    let mut f = 0u64;
    let mut pass = |cam: &mut BattleCamera, state: u8| {
        cam.observe_action_state(state);
        f += 2;
        cam.advance_to(f);
        cam.pose().tr[2].round() as i32
    };
    for _ in 0..40 {
        pass(&mut cam, 0x0C);
    }
    cam.arm_escape_shot();
    let mut seen = vec![pass(&mut cam, 0x64)];
    for _ in 0..31 {
        seen.push(pass(&mut cam, 0x65));
    }
    seen.push(pass(&mut cam, 0x66));
    for _ in 0..3 {
        seen.push(pass(&mut cam, 0x66));
    }
    // Retail's TR.z after each pass, `0x64` first.
    let mut want = vec![7786, 7380, 6974, 6568, 6162, 5756, 5350, 4944, 4538, 4132];
    want.extend([3726, 3320, 2914, 2508, 2102, 1696, 1290, 884, 478, 72]);
    want.extend([0, 0, 0, 0, -64, -128, -192, -256, -320, -384, -448, -512]);
    want.extend([-640, -704, -768, -832]);
    assert_eq!(seen, want);
}

/// The Spikefish flute's flee enters the run band at `0x65`, its arm 8 having
/// pulled the eye once itself (`0x801F7924..0x801F7950`): TR.z leaves the
/// arm's pass at `0x2000 - 128 - 684` on step `4` (`item_spikefish_flute`'s
/// recording reads `7380`), not at the unpulled `7508`.
#[test]
fn a_flute_flee_pulls_the_eye_on_its_own_pass() {
    let mut cam = BattleCamera::new(BattleCamPhase::Action, 0);
    cam.set_frame_step(4);
    cam.arm_escape_shot();
    cam.pull_flute_flee_eye();
    cam.step_module_shot();
    assert_eq!(cam.pose.tr[2].round(), 7380.0);
}

/// PROT 0918's arm-0 cut over one frame on a step-`1` pass spends its angle
/// arcs exactly, so the walker task lives a pass more and stores TR z back
/// onto the cut's `3276` over arm 1's drift (`0x8002151C`; the `0x90` film
/// holds `3276` two vsyncs where the drift starts on the second). A store
/// stand-in (`frames` `0`) arms no task and keeps the drift.
#[test]
fn a_one_frame_cut_on_a_step_one_pass_spends_the_next_drift() {
    let shot = ModuleShot {
        angles: [0, 0x800, 0],
        tr: [0, 0x600, 0x800],
        focus: [0, 0, 0x400],
        frames: 1,
    };
    for (frames, step, want) in [(1, 1, 3276.0), (0, 1, 3292.0), (1, 2, 3292.0)] {
        let mut cam = BattleCamera::new(BattleCamPhase::Action, 0);
        cam.set_frame_step(step);
        cam.pose = BattleCamPose {
            pitch: 3696.0,
            yaw: 2709.0,
            tr: [0.0, 2210.0, -794.0],
            focus: [0.0, 0.0, 0.0],
            roll: 0.0,
        };
        let (pose, raw_z) = shot.pose();
        cam.arm_module_shot(pose, raw_z, frames);
        // The arming pass's own camera step is the walker's first pass.
        cam.step_module_shot();
        assert_eq!(cam.pose.tr[2], 3276.0);
        assert_eq!(cam.pose.yaw.rem_euclid(4096.0), 2048.0);
        cam.drift_module(0, 0, 0, 16);
        cam.step_module_shot();
        assert_eq!(cam.pose.tr[2], want, "frames {frames} step {step}");
        assert_eq!(cam.pose.yaw.rem_euclid(4096.0), 2048.0);
        assert_eq!(cam.pose.pitch.rem_euclid(4096.0), 0.0);
        cam.drift_module(0, 0, 0, 16);
        cam.step_module_shot();
        assert_eq!(cam.pose.tr[2], want + 16.0, "the task has ended");
    }
}

/// A one-frame shot is the builder's to arm and the walker's to land: until
/// the pass's walker has run, the frame driver still reads the pose of the
/// pass before (`FUN_8004DC68` ahead of `FUN_8002149C`).
#[test]
fn a_cut_reads_its_old_pose_until_the_walker_lands_it() {
    let mut cam = BattleCamera::new(BattleCamPhase::Action, 0);
    let before = cam.pose();
    let cut = ModuleShot {
        angles: [384, 1003, 0],
        tr: [0, 0x600, 7142],
        focus: [-830, 0, -243],
        frames: 1,
    };
    let (pose, raw_z) = cut.pose();
    cam.arm_module_shot(pose, raw_z, u32::from(cut.frames));
    assert_eq!(cam.pose().yaw, 1003.0);
    assert_eq!(cam.pose_before_walker().yaw, before.yaw);
    assert_eq!(cam.pose_before_walker().tr, before.tr);
    cam.settle_walker();
    assert_eq!(cam.pose_before_walker().yaw, 1003.0);
}

/// PROT 0917's last arm cuts onto the victim's display pair over one frame
/// and then stores the focus and yaw globals on its saved seat
/// (`0x801F8134`, `0x801F81E4..0x801F8204`). The walker steps the cut's task
/// on the same frame, so the focus lane the cut moved lands on the cut's
/// endpoint: a recording reads focus `(70, -364)` where the store was
/// `(70, -260)`. The lane the cut left alone keeps the store.
#[test]
fn a_seat_store_behind_a_cut_lands_back_on_the_lanes_the_cut_moved() {
    let exit = |before_z: f32| {
        let mut cam = BattleCamera::new(BattleCamPhase::Action, 0);
        cam.set_frame_step(2);
        let shot = ModuleShot {
            angles: [0, 0x80, 0],
            tr: [0, 0x400, 0x800],
            focus: [0, 0, -364],
            frames: 1,
        };
        let (target, raw_z) = shot.pose();
        cam.pose = target;
        cam.pose.focus[2] = before_z;
        cam.arm_module_shot(target, raw_z, 1);
        // The pose holds the focus un-negated.
        cam.store_module_seat(-2069.0, [-70.0, 260.0]);
        cam.step_module_shot();
        (cam.pose, target)
    };
    let (moved, target) = exit(target_focus_z() + 1.0);
    assert_eq!(moved.focus[0], -70.0);
    assert_eq!(moved.focus[2], target.focus[2]);
    assert_eq!(moved.yaw, 2027.0);
    let (still, _) = exit(target_focus_z());
    assert_eq!([still.focus[0], still.focus[2]], [-70.0, 260.0]);
}

fn target_focus_z() -> f32 {
    ModuleShot {
        angles: [0; 3],
        tr: [0; 3],
        focus: [0, 0, -364],
        frames: 1,
    }
    .pose()
    .0
    .focus[2]
}
