//! Disc-gated: going through a doorway with the camera held far back, the view
//! stands where it belongs before the picture comes up.
//!
//! A doorway inside a scene fades to black, moves the party and fades back
//! in, and the camera takes the room's own pose under the black. When the
//! pose waits for control to come back instead, the room fades in at the size
//! of the place just left and snaps to its own as the fade ends; a far preset
//! makes the step bigger.
//!
//! The walk goes in and back out of every doorway of the listed towns through
//! the play window's own frame path and measures the size each frame draws
//! the scene at, while any of the picture shows.
//!
//! `LEGAIA_DIAG_DOOR_AUDIT_SCENE=a,b` walks other scenes (`all` for every
//! town and field scene). Skips + passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_camera::camera_distance::CameraDistance;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_engine_system::input::PadButton;

use super::door_return_audit_disc::{doors, extracted_dir, pairs, player, seat};

/// Rim Elm by day and after the attack, and a town of map doors.
const SCENES: [&str; 3] = ["town01", "town0c", "bylon"];
/// The most one frame may change the size the scene is drawn at. The follow
/// ease closes an eighth of its distance at a time, well inside it.
const STEP: f32 = 0.07;

/// What a frame drew with.
#[derive(Clone, Copy, Debug)]
struct Frame {
    /// The preset's scale on the eye's distance.
    scale: f32,
    /// The camera globals.
    globals: [i32; 10],
    /// The fade over the picture leaves some of it.
    shows: bool,
}

fn frame(w: &HeadlessPlayWindow) -> Frame {
    let world = &w.session().host.world;
    // The covering fades subtract their grey (`blend` 2).
    let black = world
        .screen_tint_push_args()
        .iter()
        .any(|&(_, blend, c)| blend == 2 && c & 0xF8_F8F8 == 0xF8_F8F8);
    let cam = &w.session().camera;
    Frame {
        scale: cam.blended_distance_scale(),
        globals: cam.globals.0,
        shows: !black,
    }
}

/// Whether the pose itself cut between two frames: the focus or an angle
/// moved further than any walk, glide or ease takes them in one.
fn cuts(a: &Frame, b: &Frame) -> bool {
    let d = |k: usize| (b.globals[k] - a.globals[k]).abs();
    let turn = |k: usize| (d(k) & 0xFFF).min(0x1000 - (d(k) & 0xFFF));
    d(6) > 480 || d(8) > 480 || turn(0) > 0x100 || turn(1) > 0x100
}

/// Hold `pad` for `ticks` frames and collect the visible jumps: of the
/// preset, and of the size the scene is drawn at.
fn hold(w: &mut HeadlessPlayWindow, pad: u16, ticks: u32, jumps: &mut Vec<String>) {
    let size = |f: &Frame| f.globals[9] as f32 / (f.globals[5] as f32 * f.scale).abs().max(1.0);
    let mut last = frame(w);
    for t in 0..ticks {
        w.display_frame(pad, 1);
        if w.session().host.world.mode != SceneMode::Field {
            return;
        }
        let now = frame(w);
        let step = size(&now) / size(&last);
        if now.shows
            && last.shows
            && !cuts(&last, &now)
            && !(1.0 - STEP..1.0 + STEP).contains(&step)
        {
            jumps.push(format!(
                "tick {t} at {:?}: drawn {step:.3} times the size, {last:?} -> {now:?}",
                player(w.session()),
            ));
        }
        last = now;
    }
}

#[test]
fn the_far_camera_never_jumps_through_a_doorway() {
    let (Ok(disc), Some(_)) = (std::env::var("LEGAIA_DISC_BIN"), extracted_dir()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ missing");
        return;
    };
    let scenes: Vec<String> = match std::env::var("LEGAIA_DIAG_DOOR_AUDIT_SCENE") {
        Ok(v) if v == "all" => legaia_gamedata::Database::load()
            .scene_names()
            .iter()
            .filter(|s| matches!(s.category.as_str(), "town" | "field"))
            .map(|s| s.id.clone())
            .collect(),
        Ok(v) => v.split(',').map(str::to_string).collect(),
        Err(_) => SCENES.map(str::to_string).to_vec(),
    };
    let (mut legs, mut carried, mut bad) = (0, 0, Vec::new());
    for scene in &scenes {
        let Ok(mut w) = HeadlessPlayWindow::open(std::path::Path::new(&disc), scene) else {
            continue;
        };
        w.options_mut().camera_distance = CameraDistance::Far;
        w.session_mut().camera.distance = CameraDistance::Far;
        for t in 0..900u32 {
            let pad = if t.is_multiple_of(8) {
                PadButton::Cross.mask()
            } else {
                0
            };
            w.display_frame(pad, 1);
        }
        if w.session().host.world.player_actor_slot.is_none() {
            continue;
        }
        let ps = pairs(&doors(w.session()));
        for p in ps.iter().filter(|p| p.in_dir.is_some()) {
            if w.session().host.world.mode != SceneMode::Field
                || w.session().host.world.active_scene_label != *scene
            {
                break;
            }
            let mut jumps = Vec::new();
            seat(w.session_mut(), p.b.land);
            hold(&mut w, 0, 60, &mut Vec::new());
            for (from, dir) in [(p.b.land, p.in_dir.unwrap_or(0)), (p.a.land, p.out_dir)] {
                legs += 1;
                // The pad turns with the camera, whose yaw differs from room
                // to room: the way straight at the door first, then the rest.
                for turn in 0..4u8 {
                    let pad = [
                        PadButton::Up,
                        PadButton::Right,
                        PadButton::Down,
                        PadButton::Left,
                    ][usize::from((dir + turn) & 3)];
                    if turn > 0 {
                        seat(w.session_mut(), from);
                        hold(&mut w, 0, 60, &mut Vec::new());
                    }
                    // Up to the door, then hands off the pad through the fade.
                    hold(&mut w, pad.mask(), 60, &mut jumps);
                    hold(&mut w, 0, 150, &mut jumps);
                    let to = player(w.session());
                    let far = |a: i16, b: i16| (i32::from(a) - i32::from(b)).abs() > 640;
                    if far(from.0, to.0) || far(from.1, to.1) {
                        carried += 1;
                        break;
                    }
                }
            }
            bad.extend(jumps.into_iter().map(|j| format!("{scene}: {j}")));
        }
    }
    eprintln!("[ran] {legs} legs, {carried} carried through a door");
    for b in &bad {
        eprintln!("{b}");
    }
    assert!(carried > 20, "the walks reached their doors ({carried})");
    assert!(bad.is_empty(), "the view jumped: {bad:#?}");
}
