use super::*;

#[test]
fn zone_arrival_counts_down_then_queries_at_region_tile() {
    let mut cd: i16 = 2;
    // Two waiting frames (2 -> 1, 1 -> 0), then expiry at -1.
    assert_eq!(
        camera_zone_arrival_tick(&mut cd, (0, 0), |_, _| true),
        CameraZoneArrival::Waiting
    );
    assert_eq!(
        camera_zone_arrival_tick(&mut cd, (0, 0), |_, _| true),
        CameraZoneArrival::Waiting
    );
    let mut seen = None;
    let r = camera_zone_arrival_tick(&mut cd, (1838, 2526), |x, z| {
        seen = Some((x, z));
        true
    });
    assert_eq!(r, CameraZoneArrival::LoadZoneConfig);
    // Region-refresh quantisation: (pos - 0x40) >> 7.
    assert_eq!(seen, Some(((1838 - 0x40) >> 7, (2526 - 0x40) >> 7)));
}

#[test]
fn zone_arrival_miss_installs_defaults() {
    let mut cd: i16 = 0;
    assert_eq!(
        camera_zone_arrival_tick(&mut cd, (0x40, 0x40), |_, _| false),
        CameraZoneArrival::LoadDefaults
    );
    // The default set includes the scene-entry pitch and GTE far plane.
    assert!(CAMERA_ZONE_DEFAULTS.contains(&(0x8007B60C, 0x1B8)));
    assert_eq!(CAMERA_ZONE_DEFAULTS.len(), 9);
}

/// Scene entry restores the `FUN_80025C24` field defaults so a departing
/// scene's shot cannot leak into the next one - the six axes retail
/// writes. Focus and `H` are the scene's to establish, so they survive.
#[test]
fn scene_entry_resets_globals_to_field_defaults() {
    let mut c = Camera {
        globals: RetailCamGlobals([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]),
        ..Default::default()
    };
    c.reset_globals_for_scene_entry();
    assert_eq!(c.globals.angles(), [0x1B8, 0x64, 0]);
    assert_eq!(c.globals.tr_eye(), [0, -256, 16420]);
    assert_eq!(c.globals.0[6..=8], [7, 8, 9], "focus is not a reset axis");
    assert_eq!(c.globals.h(), 10, "H keeps the register's live value");
}

/// The field draw context (`FUN_801DE37C`) re-stamps the visible-tile
/// window on every field entry, so a scene that scripted a wide window
/// through op `0x46` cannot hand it to the next scene's focus edge clamp.
#[test]
fn scene_entry_restamps_the_field_draw_context_view_window() {
    let mut c = Camera::new();
    let default = {
        let (x0, z0, x1, z1) =
            legaia_engine_system::mode_entry_init::field_draw_context().view_window;
        [x0, z0, x1, z1]
    };
    assert_eq!(c.zone.view_window, default, "boot seeds the field box");
    // A script (op `0x46`) widens the window in the departing scene.
    c.zone.view_window = [-30, -30, 30, 30];
    c.reset_globals_for_scene_entry();
    assert_eq!(
        c.zone.view_window, default,
        "the next scene starts from the draw context's own box"
    );
}

/// A battle's return keeps the window the scene's script set: the port
/// does not run the system script again, as retail's reloaded scene does.
#[test]
fn battle_return_keeps_the_scripted_view_window() {
    let mut c = Camera::new();
    c.zone.view_window = [-18, -12, 18, 32];
    c.globals = RetailCamGlobals([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    c.reset_globals_for_battle_return();
    assert_eq!(c.zone.view_window, [-18, -12, 18, 32]);
    assert_eq!(c.globals.angles(), [0x1B8, 0x64, 0], "the rest resets");
}

/// A camera that never carried an `H` (the boot default, or a headless
/// host) gets the field register value, never `0`: a glide beat naming
/// slot `9` must start from the `H` retail was projecting through.
#[test]
fn scene_entry_seeds_a_missing_h_with_the_field_value() {
    let mut c = Camera {
        globals: RetailCamGlobals([0; AXIS_COUNT]),
        ..Default::default()
    };
    c.reset_globals_for_scene_entry();
    assert_eq!(c.globals.h(), 512);
    assert_eq!(
        Camera::new().globals.h(),
        512,
        "the boot default carries it too"
    );
}

#[test]
fn compass_azimuth_defaults_to_zero_and_sums_bias() {
    let c = Camera::default();
    assert_eq!(c.compass_azimuth_units(), 0, "defaults keep the old feed");
    let c = Camera {
        yaw: std::f32::consts::PI,
        manual_orbit: std::f32::consts::FRAC_PI_2,
        render_yaw_bias: std::f32::consts::FRAC_PI_2,
        ..Default::default()
    };
    // pi + pi/2 + pi/2 = full turn -> wraps to 0.
    assert_eq!(c.compass_azimuth_units(), 0);
}

/// The composed pitch is continuous in the tilt and exact at zero, even
/// for a scene pitch outside the knob range.
#[test]
fn composed_pitch_is_exact_at_zero_tilt_and_clamps_otherwise() {
    use follow_knobs::{PITCH_MAX, PITCH_MIN, composed_pitch};
    assert_eq!(composed_pitch(0.69, 0.0), 0.69);
    assert_eq!(
        composed_pitch(0.05, 0.0),
        0.05,
        "an out-of-range scene pitch passes"
    );
    assert_eq!(composed_pitch(1.5, 0.0), 1.5);
    assert_eq!(composed_pitch(0.69, 5.0), PITCH_MAX);
    assert_eq!(composed_pitch(0.69, -5.0), PITCH_MIN);
    assert_eq!(
        composed_pitch(1.5, 5.0),
        1.5,
        "widened range ends at the scene pitch"
    );
    assert!(
        (composed_pitch(0.69, 0.001) - 0.691).abs() < 1e-6,
        "no snap"
    );
}

/// A direct scene entry (picker / warp / load) after an interrupted
/// cutscene: the shot's globals and the focus latch are gone, the follow
/// camera owns the frame again, and the user's knobs survive.
#[test]
fn reset_for_scene_entry_drops_an_interrupted_shot_and_keeps_the_knobs() {
    let mut c = Camera {
        mode: CameraMode::Cinematic,
        yaw: 1.0,
        pitch: 0.4,
        roll: 0.1,
        manual_orbit: 0.5,
        manual_tilt: 0.2,
        manual_zoom: 1.5,
        ..Default::default()
    };
    // The interrupted shot: angles, eye trio, a focus the script owns.
    c.globals.0[0] = 700;
    c.globals.0[1] = -900;
    c.globals.0[2] = 50;
    c.globals.0[3] = -1234;
    c.globals.0[4] = 2345;
    c.globals.0[5] = 20000;
    c.script_owns_focus = true;
    c.mover = Some(CameraMover::default());
    c.reset_for_scene_entry();
    for axis in RetailCamGlobals::FIELD_RESET_AXES {
        assert_eq!(
            c.globals.0[axis],
            RetailCamGlobals::FIELD_RESET.0[axis],
            "axis {axis}"
        );
    }
    assert!(!c.script_owns_focus, "the follow camera re-pins the focus");
    assert!(c.mover.is_none(), "no glide survives");
    assert_eq!(c.mode, CameraMode::Follow);
    assert_eq!((c.yaw, c.pitch, c.roll), (0.0, 0.0, 0.0));
    assert_eq!(
        (c.manual_orbit, c.manual_tilt, c.manual_zoom),
        (0.5, 0.2, 1.5),
        "user framing intent is kept"
    );
}

#[test]
fn tick_script_advances_motion_state() {
    let mut c = Camera::default();
    c.motion_state.speed = 2;
    c.motion_target = MotionTarget {
        x: 4,
        y: 0,
        z: 0,
        id: 0,
    };
    // 0x41 compass walk: direction 6 (+X), div 4, two units (total 8
    // speed units); speed 2 at rate 0x40 moves X by 0x40*2/4 = 32.
    let bc = [0x41, 0x06, 0x02];
    let r1 = c.tick_script(&bc);
    assert_eq!(r1, StepResult::Yield);
    assert_eq!(c.motion_state.world_x, 32);
}

#[test]
fn the_distance_preset_blends_from_identity_and_retail_never_moves() {
    let mut c = Camera::new();
    assert_eq!(c.knob_blend, KNOB_BLEND_FULL);
    for blend in [0, 0x800, KNOB_BLEND_FULL] {
        c.knob_blend = blend;
        c.distance = CameraDistance::Retail;
        assert_eq!(c.blended_distance_scale().to_bits(), 1.0f32.to_bits());
        c.distance = CameraDistance::Far;
        let s = c.blended_distance_scale();
        let full = CameraDistance::Far.scale();
        let want = 1.0 + (full - 1.0) * blend as f32 / KNOB_BLEND_FULL as f32;
        assert!((s - want).abs() < 1e-6, "blend {blend:#x}: {s} vs {want}");
    }
    c.knob_blend = 0;
    c.reset_globals_for_scene_entry();
    assert_eq!(
        c.knob_blend, KNOB_BLEND_FULL,
        "a scene starts at full reach"
    );
}

/// A camera with a linear glide in flight, `t` frames into `d`, its globals
/// at the pose the mover stored.
fn gliding_camera(t: i32, d: u16) -> Camera {
    let mut c = Camera::default();
    let mut mv = CameraMover::default();
    let from = [400, 4000, 0, 0, 1200, 16000, -1000, 50, -2000, 512];
    let to = [200, 4200, 40, 600, 1800, 8000, -1400, 90, -1600, 600];
    mv.arm(from, to, d, 1);
    mv.tick(t);
    mv.write_globals(&mut c.globals.0);
    c.globals.0[7] = 50;
    c.mover = Some(mv);
    c
}

/// The stored pose draws as itself: no lead, a zero phase, or no glide in
/// flight leaves every axis where the game frame put it.
#[test]
fn led_delta_is_zero_on_the_stored_pose() {
    let c = gliding_camera(8, 120);
    assert_eq!(c.led_delta(DrawLead::NONE), [0.0; AXIS_COUNT]);
    assert_eq!(
        c.led_delta(DrawLead {
            phase: 0.0,
            dt: 4,
            lag: 0.0,
            ..DrawLead::NONE
        }),
        [0.0; AXIS_COUNT]
    );
    let mut settled = c.clone();
    settled.mover = None;
    assert_eq!(
        settled.led_delta(DrawLead {
            phase: 0.5,
            dt: 4,
            lag: 0.0,
            ..DrawLead::NONE
        }),
        [0.0; AXIS_COUNT]
    );
}

/// A draw between two game frames sits on the line from the stored pose to
/// the pose the next frame stores, by its share of the frame; focus Y,
/// which the mover never stores, does not move, and the camera is not
/// written.
#[test]
fn led_delta_carries_the_glide_toward_the_next_stored_pose() {
    let c = gliding_camera(8, 120);
    let before = c.clone();
    let mut next = c.mover.clone().unwrap();
    next.tick(4);
    let next = next.values();
    let now = c.mover.as_ref().unwrap().values();
    let quarter = c.led_delta(DrawLead {
        phase: 0.25,
        dt: 4,
        lag: 0.0,
        ..DrawLead::NONE
    });
    let three = c.led_delta(DrawLead {
        phase: 0.75,
        dt: 4,
        lag: 0.0,
        ..DrawLead::NONE
    });
    for k in 0..AXIS_COUNT {
        let span = (next[k] - now[k]) as f32;
        if k == legaia_engine_camera::camera_mover::FOCUS_Y_AXIS {
            assert_eq!(quarter[k], 0.0);
            continue;
        }
        assert!((quarter[k] - span * 0.25).abs() < 1e-3, "axis {k}");
        assert!((three[k] - span * 0.75).abs() < 1e-3, "axis {k}");
    }
    // The yaw sweeps up and the depth pulls in on the glide's own line.
    assert!(quarter[1] > 0.0 && quarter[5] < 0.0);
    assert_eq!(c.globals, before.globals);
    assert_eq!(c.mover, before.mover);
}

/// The last frame of a glide leads only to its end pose: the mover clamps
/// at the duration, so a draw never overshoots the shot's target.
#[test]
fn led_delta_stops_at_the_glide_end() {
    let c = gliding_camera(118, 120);
    let end = {
        let mut m = c.mover.clone().unwrap();
        m.tick(100);
        m.values()
    };
    let d = c.led_delta(DrawLead {
        phase: 0.99,
        dt: 4,
        lag: 0.0,
        ..DrawLead::NONE
    });
    for k in [0usize, 1, 3, 5] {
        let drawn = c.globals.0[k] as f32 + d[k];
        let (lo, hi) = if c.globals.0[k] <= end[k] {
            (c.globals.0[k] as f32, end[k] as f32)
        } else {
            (end[k] as f32, c.globals.0[k] as f32)
        };
        assert!(drawn >= lo - 1e-3 && drawn <= hi + 1e-3, "axis {k}");
    }
}

/// A scripted shot with no glide in flight takes a capture's eye X / Y and
/// jitter pair; a free camera, a glide, or a difference wider than shake
/// history can leave keeps the engine's.
#[test]
fn seat_shake_lands_only_a_scripted_resting_shot() {
    let mut c = Camera::new();
    c.globals.0[3] = 555;
    c.globals.0[4] = 1730;
    assert!(
        !c.seat_shake([553, 1734], [0, 0]),
        "a free camera keeps its eye"
    );
    c.zone.script_view = true;
    c.zone.shake_offset = [10, -13];
    assert!(
        !c.seat_shake([555 + 65, 1730], [0, 0]),
        "too wide for a shake"
    );
    assert!(c.seat_shake([553, 1734], [1, -7]));
    assert_eq!([c.globals.0[3], c.globals.0[4]], [553, 1734]);
    assert_eq!(c.zone.shake_offset, [1, -7]);
}

/// Frames the settings take one way, over a camera drawn at `share`: no frame
/// changes the drawn size by more than a few hundredths.
fn frames_of_the_way(c: &mut Camera, out: bool, mut each: impl FnMut(&mut Camera)) -> u32 {
    let end = if out { 0 } else { KNOB_BLEND_FULL };
    let mut frames = 0;
    while c.knob_blend != end {
        let was = c.blended_distance_scale();
        c.last_globals = c.globals;
        c.glided = [0; AXIS_COUNT];
        each(c);
        c.step_knobs(out, 1, 0);
        let step = (c.blended_distance_scale() / was).ln().abs();
        assert!(step < 0.03, "frame {frames}: the size steps by {step}");
        frames += 1;
        assert!(frames < 200, "the settings never arrive");
    }
    frames
}

/// A shot that goes on from the follow pose walks the settings out over some
/// frames, and they come back over as many; a jump of the shot takes them
/// along, and a glide of any speed is no jump.
#[test]
fn the_settings_leave_and_return_over_frames_and_land_on_a_cut() {
    let far = || Camera {
        distance: CameraDistance::Far,
        ..Camera::new()
    };
    let mut c = far();
    let walk = |c: &mut Camera| c.globals.0[6] += 8;
    assert_eq!(frames_of_the_way(&mut c, true, walk), KNOB_EASE_FRAMES);
    assert_eq!(c.blended_distance_scale(), 1.0);
    assert_eq!(frames_of_the_way(&mut c, false, walk), KNOB_EASE_FRAMES);
    assert_eq!(c.blended_distance_scale(), CameraDistance::Far.scale());

    for (axis, by) in [(1, 0x200), (5, 0x2000), (6, 0x400), (9, 0x100)] {
        for out in [true, false] {
            let mut c = far();
            if !out {
                c.knob_frames = 0;
            }
            c.last_globals = c.globals;
            c.globals.0[axis] += by;
            c.step_knobs(out, 1, 0);
            let end = if out { 0 } else { KNOB_BLEND_FULL };
            assert_eq!(c.knob_blend, end, "axis {axis}");
        }
        let mut c = far();
        c.last_globals = c.globals;
        c.globals.0[axis] += by;
        c.glided[axis] = by;
        c.step_knobs(true, 1, 0);
        assert!(c.knob_blend > KNOB_BLEND_FULL * 9 / 10, "axis {axis}");
    }
}

/// A jump the smooth camera draws over some frames takes the settings along
/// over the same ones.
#[test]
fn the_settings_land_as_the_jump_is_drawn() {
    let mut c = Camera::new();
    c.distance = CameraDistance::Far;
    c.last_globals = c.globals;
    c.globals.0[5] += 0x2000;
    let mut seen = Vec::new();
    for _ in 0..4 {
        c.step_knobs(true, 1, 2);
        c.last_globals = c.globals;
        seen.push(c.knob_blend);
    }
    assert_eq!(seen, [KNOB_BLEND_FULL, KNOB_BLEND_FULL / 2, 0, 0]);
}

/// A scene's first frame lands the settings where it wants them.
#[test]
fn the_settings_land_on_a_scenes_first_frame() {
    let mut c = Camera::new();
    c.distance = CameraDistance::Far;
    c.reset_globals_for_scene_entry();
    c.last_globals = c.globals;
    c.step_knobs(true, 1, 0);
    assert_eq!(c.knob_blend, 0);
}

/// The orbit takes the short way round, the wheel zoom its own ratio.
#[test]
fn the_orbit_and_the_zoom_leave_with_the_preset() {
    let mut c = Camera::new();
    c.manual_orbit = 6.0;
    c.manual_tilt = 0.4;
    c.manual_zoom = 1.5;
    assert_eq!(c.blended_orbit(), 6.0);
    c.knob_blend = KNOB_BLEND_FULL / 2;
    assert!((c.blended_orbit() - (6.0 - std::f32::consts::TAU) / 2.0).abs() < 1e-5);
    assert!((c.blended_tilt() - 0.2).abs() < 1e-6);
    assert!((c.blended_zoom() - 1.5f32.sqrt()).abs() < 1e-5);
    c.knob_blend = 0;
    assert_eq!((c.blended_orbit(), c.blended_tilt()), (0.0, 0.0));
    assert_eq!(c.blended_zoom(), 1.0);
}
