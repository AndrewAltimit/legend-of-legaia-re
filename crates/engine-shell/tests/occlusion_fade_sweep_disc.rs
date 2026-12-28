//! Disc-gated: the camera-occlusion fade shows the hidden player and leaves
//! the ground alone.
//!
//! The player is stood over the walkable floor of a spread of towns and
//! dungeons. Wherever the fade arms, a grid of eye rays asks of each pixel in
//! the fade circle which triangle it shows and how far the fade dissolves
//! that triangle's draw. Two things have to hold at every such seat: the hole
//! uncovers the player, and next to no up-facing ground dissolves outside the
//! small hole (`FadeHole::Body`). The first seat is the way down to Rim Elm's
//! Genesis tree, where the wide circle dissolved the pit's grass rim down to
//! the flat brown tiles under it.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_mode::mode::SceneMode;
use legaia_engine_render::occlusion_fade as of;
use legaia_engine_scene::field_occlusion::FadeHole;
use legaia_engine_shell::window::{HeadlessPlayWindow, OcclusionView};

/// The picture the rays sample, one ray every [`STEP`] pixels.
const W: f32 = 426.0;
const H: f32 = 240.0;
const STEP: usize = 3;

/// Scenes with hidden seats, towns first.
const SCENES: [&str; 12] = [
    "town01", "bylon", "conc", "jouina", "koin1", "station3", "cave01", "teien", "tunnelb",
    "tower", "balden2", "rugi",
];

/// Dissolved ground outside the small hole a seat may show, in samples: a
/// wall may hold a ledge (`FLAT_SHARE` of its area).
const STRAY_GROUND: f32 = 10.0;

fn project(m: &[f32; 16], p: [f32; 3]) -> [f32; 4] {
    std::array::from_fn(|r| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r])
}

/// What the fade does to one seat, in samples weighted by how far each one
/// dissolves.
#[derive(Default, Clone, Debug)]
struct Look {
    /// The player's outline that something hides, and how much of it opens.
    hidden: usize,
    opened: f32,
    /// Up-facing ground dissolved, and the part outside the small hole.
    ground: f32,
    stray: f32,
}

fn look(v: &OcclusionView<'_>) -> Option<Look> {
    let gate = v.gate();
    let set = gate.hiding_draws(v.occluders, v.eye, v.centre)?;
    let inv = glam::Mat4::from_cols_array(&v.view_proj).inverse();
    let px = |p: [f32; 3]| {
        let c = project(&v.view_proj, p);
        (
            [(c[0] / c[3] * 0.5 + 0.5) * W, (0.5 - c[1] / c[3] * 0.5) * H],
            c[3],
        )
    };
    let (focus, fz) = px(v.centre);
    let (feet, _) = px(v.feet);
    let r = of::radius_px(fz, of::view_proj_scale_y(&v.view_proj), H);
    let axis = of::lift_axis(feet, focus);
    let eye = glam::Vec3::from(v.eye);
    let depth = project(&v.view_proj, v.centre)[2] / fz;
    let mut out = Look::default();
    for y in (0..H as i32).step_by(STEP) {
        for x in (0..W as i32).step_by(STEP) {
            let at = [x as f32 + 0.5, y as f32 + 0.5];
            let from_focus = (at[0] - focus[0]).hypot(at[1] - focus[1]);
            if from_focus > r {
                continue;
            }
            // The ray to the player's depth plane.
            let ndc = glam::vec3(at[0] / W * 2.0 - 1.0, 1.0 - at[1] / H * 2.0, depth);
            let on_plane = inv.project_point3(ndc);
            let dir = on_plane - eye;
            let seg = glam::Vec3::from(v.centre) - on_plane;
            let lateral = (seg.x * seg.x + seg.z * seg.z).sqrt();
            let body = lateral < 32.0 && seg.y.abs() < 62.0;
            let hits = v
                .occluders
                .crossings(v.eye, dir.to_array(), |d| gate.drawn(d));
            let Some(first) = hits.first() else { continue };
            if body {
                out.hidden += 1;
            }
            let share = match set.hole(first.draw.list, first.draw.key.cell) {
                None => continue,
                Some(FadeHole::Wide) => 1.0,
                Some(FadeHole::Body) => of::OCCL_BODY_FRAC,
            };
            let keep = of::keep_probability(
                at,
                first.t * fz,
                focus,
                fz,
                r * share,
                of::feather_px(r * share),
                of::OCCL_MIN_KEEP,
                of::OCCL_DEPTH_MARGIN,
                1.0,
                feet,
                axis,
            );
            let w = 1.0 - keep;
            if body {
                out.opened += w;
            } else if first.up > 0.5 {
                out.ground += w;
                if from_focus > r * of::OCCL_BODY_FRAC {
                    out.stray += w;
                }
            }
        }
    }
    Some(out)
}

/// Every 64-unit sub-cell joined to the player or a person in the scene
/// through sub-cells the collision grid leaves open.
fn walked_floor(world: &legaia_engine_core::world::World) -> std::collections::HashSet<(i16, i16)> {
    let me = world
        .player_actor_slot
        .map(|s| &world.actors[usize::from(s)].move_state)
        .map(|m| (m.world_x, m.world_z));
    let open = |c: (i16, i16)| {
        (0..256).contains(&c.0)
            && (0..256).contains(&c.1)
            && !world.field_tile_is_wall((c.0 << 6) + 32, (c.1 << 6) + 32)
    };
    let mut queue: Vec<(i16, i16)> = me
        .into_iter()
        .chain(world.npcs.positions.values().copied())
        .filter(|&(x, z)| world.field_walk_component_size(x, z) >= 48)
        .map(|(x, z)| (x >> 6, z >> 6))
        .collect();
    let mut seen = std::collections::HashSet::new();
    while let Some(c) = queue.pop() {
        if !open(c) || !seen.insert(c) {
            continue;
        }
        queue.extend([
            (c.0 + 1, c.1),
            (c.0 - 1, c.1),
            (c.0, c.1 + 1),
            (c.0, c.1 - 1),
        ]);
    }
    seen
}

/// Stand the player at `(x, z)` and look once the follow camera rests.
fn seat(w: &mut HeadlessPlayWindow, x: i16, z: i16) -> Option<Look> {
    if !w.session_mut().host.debug_seat_standing(x, z) {
        return None;
    }
    let mut last = [f32::NAN; 3];
    for _ in 0..12 {
        for _ in 0..16 {
            w.display_frame(0, 1);
        }
        let eye = w.occlusion_view(W / H)?.eye;
        if eye == last {
            break;
        }
        last = eye;
    }
    look(&w.occlusion_view(W / H)?)
}

fn open(disc: &str, scene: &str) -> HeadlessPlayWindow {
    let mut w = HeadlessPlayWindow::open(std::path::Path::new(disc), scene).expect("scene opens");
    for _ in 0..40 {
        w.display_frame(0, 1);
    }
    w
}

/// The way down to the Genesis tree: the rim's grass and wall stay, but for
/// the hole the player shows through.
#[test]
fn the_genesis_pit_keeps_its_rim() {
    let Ok(disc) = std::env::var("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut w = open(&disc, "town01");
    let l = seat(&mut w, 3264, 3152).expect("the rim hides the player");
    eprintln!("[ran] {l:?}");
    assert!(l.opened * 2.0 > l.hidden as f32, "the player shows: {l:?}");
    assert_eq!(l.stray, 0.0, "{l:?}");
}

#[test]
fn the_fade_shows_the_player_and_keeps_the_ground() {
    let Ok(disc) = std::env::var("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut bad = Vec::new();
    for scene in SCENES {
        let mut w = open(&disc, scene);
        let floor = walked_floor(&w.session().host.world);
        let (mut seats, mut looks) = (0, Vec::new());
        for z in (64..16384i32).step_by(256).map(|z| z as i16) {
            for x in (64..16384i32).step_by(256).map(|x| x as i16) {
                if !floor.contains(&(x >> 6, z >> 6)) || looks.len() >= 40 {
                    continue;
                }
                if w.session().host.world.mode != SceneMode::Field {
                    break;
                }
                seats += 1;
                if let Some(l) = seat(&mut w, x, z) {
                    looks.push((x, z, l));
                }
            }
        }
        let worst = looks.iter().map(|l| l.2.stray).fold(0.0, f32::max);
        eprintln!(
            "[ran] {scene}: {seats} seats, {} hidden, worst stray ground {worst:.0}",
            looks.len()
        );
        bad.extend(
            looks
                .into_iter()
                .filter(|(_, _, l)| l.stray > STRAY_GROUND || l.opened * 2.0 < l.hidden as f32)
                .map(|(x, z, l)| format!("{scene} {x},{z}: {l:?}")),
        );
    }
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

/// The path down to the tree where the rim hides all but the hips and the
/// slope hides those: the fade opens there as it does a step further on.
#[test]
fn the_sunken_path_never_swallows_the_player() {
    let Ok(disc) = std::env::var("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut w = open(&disc, "town01");
    assert!(w.session_mut().host.debug_seat_standing(3166, 3204));
    for _ in 0..60 {
        w.display_frame(0, 1);
    }
    let v = w.occlusion_view(W / H).expect("a player on foot");
    let gate = v.gate();
    // The window's own camera offset on the way down, a little nearer than it
    // rests: the ray to the hips passes under the lip.
    let k = 0.94;
    let (mut ground, mut shown) = (0, Vec::new());
    for z in (3182..3250).step_by(4) {
        for x in (3080..3290).step_by(6) {
            let y = v.world().sample_field_floor_height(x, z) as f32
                - legaia_engine_scene::field_occlusion::HALF_CHAR_HEIGHT;
            let c = [x as f32, y, z as f32];
            let eye = [c[0] + 156.5 * k, c[1] - 1629.3 * k, c[2] - 1886.9 * k];
            let hits = v.occluders.sample_hits(eye, c);
            if hits == [true, true, false, true, true] {
                ground += 1;
                if gate.hiding_draws(v.occluders, eye, c).is_none() {
                    shown.push((x, z));
                }
            }
        }
    }
    eprintln!(
        "[ran] {ground} seats behind the slope, {} left closed",
        shown.len()
    );
    assert!(ground > 40);
    assert!(shown.is_empty(), "{shown:?}");
}
