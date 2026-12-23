//! Free-angle movement against walls, on real scene collision.
//!
//! `World::resolve_field_slide_vector` runs a free-angle walk vector through
//! retail's wall-slide resolver (`FUN_80046494`) by the eight-way decode's
//! own cardinal / diagonal boundary: a vector within 22.5 degrees of an axis
//! is resolved as that cardinal, and a blocked one turns onto the slide
//! diagonal the resolver's sweep picks. The checks:
//!
//! - the `town01` corner below the village's south-east lane (sub-cell
//!   `(59, 59)`) where a press due west used to stop the free-angle walk
//!   dead while the retail decode slid past it;
//! - the same press under the action-movement model, which steers through
//!   the same resolve;
//! - presses that lean a little off the map's axes, as a D-pad press does
//!   under most scenes' cameras, held into walls: the step never shakes back
//!   and forth between the slide and the lean;
//! - a sweep that drives many headings into walls from wall-adjacent seats
//!   across several scenes, under both decodes and the action model, asserting the player never
//!   stands on a wall sub-cell.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset or `extracted/` is missing.

use std::path::PathBuf;

use legaia_engine_mode::mode::SceneMode;
use legaia_engine_session::native::NativeSession;
use legaia_engine_session::session::{BootConfig, FieldLiveOpts};

fn extracted_dir() -> Option<PathBuf> {
    std::env::var_os("LEGAIA_DISC_BIN")?;
    ["extracted", "../extracted", "../../extracted"]
        .into_iter()
        .map(PathBuf::from)
        .find(|d| d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists())
}

/// A session standing in `scene`'s field with the play hosts' collision
/// knobs: leading-edge wall probes, solid NPCs and the retail height glide.
fn field_session(extracted: &std::path::Path, scene: &str) -> Option<NativeSession> {
    let cfg = BootConfig {
        scene: scene.to_string(),
        enable_audio: false,
    };
    let mut s = NativeSession::open(extracted, &cfg).ok()?;
    s.begin_new_game();
    s.enter_field_live(
        scene,
        &FieldLiveOpts {
            live_loop: true,
            ..Default::default()
        },
    )
    .ok()?;
    let w = &mut s.host.world;
    if w.mode != SceneMode::Field || w.player_actor_slot.is_none() {
        return None;
    }
    w.locomotion.leading_edge_wall_probes = true;
    w.locomotion.vertical_settle = true;
    w.npcs.solid = true;
    // Nothing in the way but the walls: no random fight, no placement body.
    w.npcs.positions.clear();
    Some(s)
}

fn player(s: &NativeSession) -> (i16, i16) {
    let w = &s.host.world;
    let m = &w.actors[w.player_actor_slot.expect("player") as usize].move_state;
    (m.world_x, m.world_z)
}

fn seat(s: &mut NativeSession, (x, z): (i16, i16)) {
    let w = &mut s.host.world;
    let slot = w.player_actor_slot.expect("player") as usize;
    let y = w.sample_field_floor_height(i32::from(x), i32::from(z)) as i16;
    let m = &mut w.actors[slot].move_state;
    m.world_x = x;
    m.world_y = y;
    m.world_z = z;
}

/// One frame with the stick held at world-space heading `deg` (the camera
/// azimuth is the identity in a bare session, so stick and world agree:
/// stick right is +X, stick up is +Z).
fn hold(s: &mut NativeSession, deg: f32) {
    let (sin, cos) = deg.to_radians().sin_cos();
    let w = &mut s.host.world;
    w.locomotion.camera_azimuth = 0;
    w.input
        .set_lstick(((sin * 127.0) as i8, (-cos * 127.0) as i8));
    w.input.set_pad(0);
    let _ = s.tick();
}

fn release(s: &mut NativeSession) {
    s.host.world.input.set_lstick((0, 0));
    s.host.world.input.set_pad(0);
    let _ = s.tick();
}

/// Due west from the corner the free-angle walk used to stop on: the walk
/// now slides past it and keeps going west.
#[test]
fn a_free_angle_press_slides_round_the_town01_corner() {
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ missing");
        return;
    };
    let Some(mut s) = field_session(&extracted, "town01") else {
        eprintln!("[skip] town01 did not open into its field");
        return;
    };
    s.host.world.locomotion.precise_movement = true;
    seat(&mut s, (3800, 3824));
    assert!(
        s.host.world.field_dir_blocked(3800, 3824, 1),
        "the seat is no longer against the corner; the case is not exercised"
    );
    for _ in 0..90 {
        hold(&mut s, 270.0);
        let (x, z) = player(&s);
        assert!(
            !s.host.world.field_tile_is_wall(x, z),
            "the slide put the player on a wall sub-cell at ({x}, {z})"
        );
    }
    let (x, _) = player(&s);
    assert!(
        x < 3700,
        "the free-angle press west stopped on the corner (x = {x})"
    );
}

/// The action-movement model walks the same slide: its steering runs
/// through `World::resolve_field_slide_vector` before its per-unit step, so
/// the press west from the same corner slides past it too.
#[test]
fn an_action_movement_press_slides_round_the_town01_corner() {
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ missing");
        return;
    };
    let Some(mut s) = field_session(&extracted, "town01") else {
        eprintln!("[skip] town01 did not open into its field");
        return;
    };
    s.host.world.toggles.action_movement = true;
    seat(&mut s, (3800, 3824));
    assert!(
        s.host.world.field_dir_blocked(3800, 3824, 1),
        "the seat is no longer against the corner; the case is not exercised"
    );
    let mut drove = false;
    for _ in 0..90 {
        hold(&mut s, 270.0);
        drove |= s.host.world.action_movement_drove();
        let (x, z) = player(&s);
        assert!(
            !s.host.world.field_tile_is_wall(x, z),
            "the slide put the player on a wall sub-cell at ({x}, {z})"
        );
    }
    assert!(drove, "the action model never took the player");
    let (x, _) = player(&s);
    assert!(
        x < 3700,
        "the action-movement press west stopped on the corner (x = {x})"
    );
}

/// Every wall-adjacent open sub-cell of a scene, sampled on a stride.
fn wall_seats(s: &NativeSession, stride: usize) -> Vec<(i16, i16)> {
    let w = &s.host.world;
    let mut out = Vec::new();
    for sz in (0..256i32).step_by(2) {
        for sx in (0..256i32).step_by(2) {
            let (x, z) = ((sx * 64 + 32) as i16, (sz * 64 + 32) as i16);
            if !w.field_tile_is_walk_visible(x, z) || w.field_tile_is_wall(x, z) {
                continue;
            }
            if (0..4).any(|d| w.field_dir_blocked(x, z, d))
                && w.field_walk_component_size(x, z) > 32
            {
                out.push((x, z));
            }
        }
    }
    out.into_iter().step_by(stride.max(1)).collect()
}

#[test]
fn free_angle_walks_into_walls_never_leave_the_mesh() {
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ missing");
        return;
    };
    let mut sampled = 0usize;
    for scene in ["town01", "town0c", "retock", "kor3"] {
        let Some(mut s) = field_session(&extracted, scene) else {
            eprintln!("[skip] {scene} did not open into its field");
            continue;
        };
        let label = s.host.world.active_scene_label.clone();
        let seats = wall_seats(&s, 7);
        let seats = &seats[..seats.len().min(40)];
        for &at in seats {
            for k in 0..24 {
                let deg = k as f32 * 15.0 + 3.0;
                // The precise decode, the retail decode, the action model.
                for (precise, action) in [(true, false), (false, false), (false, true)] {
                    if s.host.world.active_scene_label != label {
                        break;
                    }
                    s.host.world.locomotion.precise_movement = precise;
                    s.host.world.toggles.action_movement = action;
                    seat(&mut s, at);
                    for f in 0..24 {
                        hold(&mut s, deg);
                        if s.host.world.mode != SceneMode::Field
                            || s.host.world.active_scene_label != label
                        {
                            break;
                        }
                        let (x, z) = player(&s);
                        assert!(
                            !s.host.world.field_tile_is_wall(x, z),
                            "{scene} precise {precise} action {action}: from {at:?} at {deg} degrees, frame {f} \
                             stands on a wall sub-cell at ({x}, {z})"
                        );
                    }
                    release(&mut s);
                    sampled += 1;
                }
            }
        }
    }
    eprintln!("[ok] {sampled} wall presses");
}

/// How often a held press walks back on its own last step: the frames of the
/// last two thirds of `path` that reverse the ground step of the frame before
/// on either axis.
fn reversals(path: &[(i16, i16)]) -> usize {
    let step = |i: usize| {
        (
            i32::from(path[i].0) - i32::from(path[i - 1].0),
            i32::from(path[i].1) - i32::from(path[i - 1].1),
        )
    };
    (path.len() / 3..path.len())
        .filter(|&i| {
            let (a, b) = (step(i - 1), step(i));
            a.0 * b.0 < 0 || a.1 * b.1 < 0
        })
        .count()
}

/// A press held into a wall rests or slides; it never steps back and forth.
/// One reversal is a wall that turns the slide round.
#[test]
fn a_free_angle_press_into_a_wall_does_not_shake() {
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ missing");
        return;
    };
    let (mut presses, mut shaking) = (0usize, Vec::new());
    for scene in ["town01", "town0c", "retock", "kor3"] {
        let Some(mut s) = field_session(&extracted, scene) else {
            eprintln!("[skip] {scene} did not open into its field");
            continue;
        };
        let label = s.host.world.active_scene_label.clone();
        let seats = wall_seats(&s, 7);
        for &at in &seats[..seats.len().min(40)] {
            // A camera a little off the map's axes: what a D-pad press walks
            // in most scenes.
            for k in 0..24 {
                let lean = [-20.0, -11.0, -4.0, 4.0, 11.0, 20.0][k % 6];
                let deg = (k / 6) as f32 * 90.0 + lean;
                s.host.world.locomotion.precise_movement = true;
                seat(&mut s, at);
                let mut path = vec![at];
                for _ in 0..45 {
                    hold(&mut s, deg);
                    path.push(player(&s));
                }
                if s.host.world.mode != SceneMode::Field || s.host.world.active_scene_label != label
                {
                    break;
                }
                release(&mut s);
                presses += 1;
                let n = reversals(&path);
                if n > 1 {
                    shaking.push((scene, at, deg, n));
                }
            }
        }
    }
    eprintln!("[ok] {presses} presses, {} shaking", shaking.len());
    assert!(
        shaking.is_empty(),
        "{} of {presses}: {shaking:?}",
        shaking.len()
    );
}
