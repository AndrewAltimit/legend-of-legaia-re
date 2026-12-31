//! Disc-gated: on the play page too, the camera distance comes back after a
//! scripted shot over a number of frames and not in one.
//!
//! The father's evening talk in Vahn's home (`town01` P1[32]) stages a shot
//! and glides back to the follow pose before the player can walk. The page
//! draws each frame here at the default distance and at retail's, and where
//! retail's picture stands the player's may not jump
//! (`engine-shell/tests/camera_settings_step_disc.rs` is the native window's
//! side, with the whole list of shots).
//!
//! Skips and passes without `LEGAIA_DISC_BIN`.

#![cfg(not(target_arch = "wasm32"))]

use legaia_web_play::runtime::LegaiaRuntime;

const CROSS: u16 = 0x4000;
/// Up, right, down, left.
const PAD: [u16; 4] = [0x10, 0x20, 0x40, 0x80];
const FATHER: u8 = 32;

/// The page's matrix at the distance the option holds.
fn vp(rt: &mut LegaiaRuntime) -> glam::Mat4 {
    let m = rt.play_camera_vp(640.0, 480.0);
    glam::Mat4::from_cols_slice(&m)
}

/// The frame at the default distance and at retail's.
fn drawn(rt: &mut LegaiaRuntime) -> [glam::Mat4; 2] {
    let far = vp(rt);
    while rt.play_camera_cycle_distance() != "retail" {}
    let retail = vp(rt);
    while rt.play_camera_cycle_distance() != "far" {}
    [far, retail]
}

/// How far the picture moves between two frames, in half-heights, at the
/// depth of `at`.
fn moved(a: &glam::Mat4, b: &glam::Mat4, at: glam::Vec3) -> f32 {
    let c = *a * at.extend(1.0);
    assert!(c.w > 0.0, "the player is behind the lens");
    let inv = a.inverse();
    let mut most = 0.0f32;
    for (x, y) in [
        (-0.6, -0.6),
        (0.6, -0.6),
        (0.0, 0.0),
        (-0.6, 0.6),
        (0.6, 0.6),
    ] {
        let p = inv.project_point3(glam::Vec3::new(x, y, c.z / c.w));
        let q = b.project_point3(p);
        most = most.max(((q.x - x) * 4.0 / 3.0).hypot(q.y - y));
    }
    most
}

#[test]
fn the_distance_comes_back_over_frames_after_the_fathers_talk() {
    let Ok(disc) = std::env::var("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(std::fs::read(&disc).expect("read disc"), String::new())
        .expect("load disc");
    rt.enter_field("town01").expect("enter town01");
    assert_eq!(rt.play_camera_distance(), "far", "the default distance");
    let page = |f: u32| if f % 8 < 2 { CROSS } else { 0 };
    for f in 0..6000 {
        let w = rt.world_mut();
        if f > 60 && !w.script_context_engages_player() && !w.dialogue_owns_input() {
            break;
        }
        rt.play_frame_ticks(1, page(f), page(f)).expect("tick");
    }
    let w = rt.world_mut();
    // The evening the hunters are out: `0x146` is the talk's own latch.
    for f in [0x226, 0x227, 0x22E] {
        w.system_flag_set(f);
    }
    w.system_flag_clear(0x146);
    let (x, z) = w.npcs.positions[&FATHER];
    w.seat_player_at_tile((x >> 7) as u8, (z >> 7) as u8 + 1);
    for _ in 0..60 {
        rt.play_frame_ticks(1, 0, 0).expect("tick");
    }
    rt.world_mut().trigger_field_interact(0, FATHER);

    let (mut shots, mut walked, mut worst) = (0, 0, (0.0f32, 0.0f32));
    let mut last = drawn(&mut rt);
    for f in 0..20_000u32 {
        let w = rt.world_mut();
        let held = w.script_context_engages_player() || w.dialogue_owns_input();
        shots += u32::from(w.scripted_shot_holds_camera());
        let pad = if held {
            page(f)
        } else {
            walked += 1;
            PAD[(walked as usize / 45) % 4]
        };
        if walked > 200 {
            break;
        }
        rt.play_frame_ticks(1, pad, pad).expect("tick");
        let m = &rt.world_mut().actors[0].move_state;
        let at = glam::Vec3::new(m.world_x as f32, -m.world_y as f32, m.world_z as f32);
        let now = drawn(&mut rt);
        let [far, retail] = [0, 1].map(|k| moved(&last[k], &now[k], at));
        if retail < 0.4 && far - 2.0 * retail > worst.0 - 2.0 * worst.1 {
            worst = (far, retail);
        }
        last = now;
    }
    eprintln!("{shots} shot frames, {walked} walked, worst {worst:?}");
    assert!(shots > 60, "the talk staged no shot");
    assert!(walked > 200, "the talk never let the player walk");
    assert!(
        worst.0 <= 2.0 * worst.1 + 0.05,
        "the picture moved {:.3} half-heights in a frame where retail's moved {:.3}",
        worst.0,
        worst.1
    );
}
