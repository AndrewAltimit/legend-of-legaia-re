//! Disc-gated: the camera-occlusion fade's visibility gate must not count
//! invisible geometry as an occluder.
//!
//! The concrete fixture is the keikoku canyon corridor: walking up the path
//! at `x = 7392` the gate armed while the character was plainly on screen,
//! blocked by a 96x320 wall quad at `z = 3776` that never renders visibly.
//! This test rebuilds the scene exactly as the hosts do, reproduces the
//! ray-cast with the captured eye/centre, and dissects whatever blocks it.
//!
//! Rim Elm (`town01`) pins the two rules the fade's mesh set rests on: a sky
//! panel seen from behind (culled, see-through) never arms the gate, and an
//! armed gate names only the draws on the eye-to-body segments.
//!
//! Skips when `LEGAIA_DISC_BIN` is unset (disc-gated convention).

use std::path::PathBuf;
use std::sync::Arc;

use legaia_engine_scene::field_env;
use legaia_engine_scene::field_occlusion::FieldOccluders;
use legaia_engine_scene::scene::{ProtIndex, Scene};
use legaia_engine_scene::scene_resources::{
    BuildOptions, FIELD_SHARED_BLOCKS, SceneLoadKind, SceneResources,
};

fn extracted_dir() -> Option<PathBuf> {
    for c in ["extracted", "../extracted", "../../extracted"] {
        let d = PathBuf::from(c);
        if d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists() {
            return Some(d);
        }
    }
    None
}

/// The captured false-positive ray from the play-window debug run: eye =
/// the follow camera on the canyon path, centre = the player's body centre
/// mid-corridor, plainly visible in the frame.
const EYE: [f32; 3] = [7167.18, -764.11, 2886.46];
const CENTRE: [f32; 3] = [7392.0, -65.0, 3784.0];

/// The scene's static draw lists and occluder set, built exactly as the
/// hosts build them; `None` (after a skip line) without the disc.
fn scene_occluders(
    name: &str,
) -> Option<(
    FieldOccluders,
    SceneResources,
    Vec<field_env::EnvDraw>,
    Vec<field_env::EnvDraw>,
)> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return None;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing");
        return None;
    };
    let index = Arc::new(ProtIndex::open_extracted(&extracted).expect("open prot index"));
    let shared: Vec<Scene> = FIELD_SHARED_BLOCKS
        .iter()
        .filter_map(|n| Scene::load(&index, n).ok())
        .collect();
    let shared_refs: Vec<&Scene> = shared.iter().collect();
    let scene = Scene::load(&index, name).expect("load scene");
    let (res, _) = SceneResources::build_targeted_with_options(
        &scene,
        &shared_refs,
        BuildOptions {
            kind: SceneLoadKind::Field,
            upload_all_tims: true,
            system_ui: index.system_ui_bundle().ok().as_deref(),
        },
    )
    .expect("build scene resources");

    // The same static draw lists the hosts feed the kernel.
    let env_tmds = field_env::env_pack_tmd_indices(&scene, &res);
    let floor_lut = scene.field_floor_height_lut(&index).ok().flatten();
    let tiles: Vec<_> = scene
        .field_terrain_tiles(&index)
        .ok()
        .flatten()
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.flags & legaia_scene_formats::field_objects::FLAG_PLACED == 0)
        .collect();
    let (terrain, _) = field_env::resolve_env_draws(&env_tmds, &tiles, floor_lut);
    let placements_rec = scene
        .field_object_placements(&index)
        .ok()
        .flatten()
        .unwrap_or_default();
    let binds = scene.field_object_binds(&index).ok().flatten();
    let (placements, _) =
        field_env::resolve_placed_env_draws(&env_tmds, &placements_rec, floor_lut, binds.as_ref());

    let occ = FieldOccluders::build_with_binds(&[&terrain, &placements], &res, binds.as_ref());
    Some((occ, res, terrain, placements))
}

#[test]
fn keikoku_corridor_walk_does_not_arm_the_gate() {
    let Some((occ, res, terrain, placements)) = scene_occluders("keikoku") else {
        return;
    };
    assert!(!occ.is_empty(), "keikoku should have occluders");

    if let Some((tri, res_tmd)) = occ.first_hit(EYE, CENTRE) {
        // Dissect: find the draw instance + local prim behind the hit.
        eprintln!("BLOCKED by tri {tri:?} from res_tmd {res_tmd}");
        for d in terrain.iter().chain(placements.iter()) {
            if d.res_tmd != res_tmd {
                continue;
            }
            let t = [d.world_x as f32, d.world_y as f32, d.world_z as f32];
            if (t[0] - tri[0][0]).abs() > 300.0 || (t[2] - tri[0][2]).abs() > 300.0 {
                continue;
            }
            eprintln!(
                "  candidate draw at ({}, {}, {}) rot_y {} env_slot {}",
                d.world_x, d.world_y, d.world_z, d.rot_y, d.env_slot
            );
            let rt = &res.tmds[res_tmd];
            let mesh =
                legaia_tmd::mesh::tmd_to_vram_mesh_filtered(&rt.tmd, &rt.raw, |_, _, _| true);
            // Local-space triangle (rot_y observed 0 for this fixture).
            for (pi, ptri) in mesh.indices.as_chunks::<3>().0.iter().enumerate() {
                let p0 = mesh.positions[ptri[0] as usize];
                let close = |a: [f32; 3], b: [f32; 3]| {
                    (a[0] + t[0] - b[0]).abs() < 1.0
                        && (a[1] + t[1] - b[1]).abs() < 1.0
                        && (a[2] + t[2] - b[2]).abs() < 1.0
                };
                if close(p0, tri[0]) || close(p0, tri[1]) || close(p0, tri[2]) {
                    let v = ptri[0] as usize;
                    let (cba, tsb) = (mesh.cba_tsb[v][0], mesh.cba_tsb[v][1]);
                    let uvs: Vec<(u8, u8)> = ptri
                        .iter()
                        .map(|&i| (mesh.uvs[i as usize][0], mesh.uvs[i as usize][1]))
                        .collect();
                    eprintln!(
                        "  textured prim {pi}: cba {cba:#06x} tsb {tsb:#06x} uvs {uvs:?} \
                         bbox-opacity {:.2}",
                        res.vram.prim_opaque_fraction(cba, tsb, &uvs)
                    );
                }
            }
            let cmesh = legaia_tmd::mesh::tmd_to_color_mesh(&rt.tmd, &rt.raw);
            for ptri in cmesh.indices.as_chunks::<3>().0 {
                let p0 = cmesh.positions[ptri[0] as usize];
                let close = |a: [f32; 3], b: [f32; 3]| {
                    (a[0] + t[0] - b[0]).abs() < 1.0
                        && (a[1] + t[1] - b[1]).abs() < 1.0
                        && (a[2] + t[2] - b[2]).abs() < 1.0
                };
                if close(p0, tri[0]) || close(p0, tri[1]) || close(p0, tri[2]) {
                    eprintln!("  COLOUR-half prim matches the phantom");
                }
            }
        }
        panic!("visible-character ray must not be blocked (see dissection above)");
    }
}

/// Rim Elm's player seat at scene entry (the body centre the hosts stage).
const TOWN01_CENTRE: [f32; 3] = [2624.0, -257.0, 2624.0];

/// The follow camera orbited and pulled out past Rim Elm's sky panels
/// (`LEGAIA_DIAG_FOLLOW_KNOBS` `0,-0.3,3` and `3.14,-0.3,6` in the play
/// window): the eye looks at the panels' backs, which the field pass culls,
/// and sees the character plainly. Counted double-sided, the panel between
/// the eye and the character armed the gate and the fade dissolved every
/// wall around them.
const TOWN01_EYES_PAST_THE_SKY: [[f32; 3]; 2] =
    [[3891.85, -3062.16, -3730.74], [68.06, -5868.32, 15329.43]];

#[test]
fn town01_sky_panels_seen_from_behind_do_not_arm_the_gate() {
    let Some((occ, _, _, _)) = scene_occluders("town01") else {
        return;
    };
    for eye in TOWN01_EYES_PAST_THE_SKY {
        assert_eq!(
            occ.occluding_draws_where(eye, TOWN01_CENTRE, |_| true),
            None,
            "eye {eye:?} sees the character through the sky panel's back"
        );
        // Non-vacuous, and the winding's sign: the same segment walked from
        // the character out to the eye meets the panel's drawn face.
        let hit = occ.first_hit(TOWN01_CENTRE, eye);
        eprintln!("[town01 sky] reverse segment to {eye:?} meets {hit:?}");
        assert!(
            hit.is_some(),
            "the sky panel toward {eye:?} faces into the town"
        );
    }
}

/// A seat inside Rim Elm's west cliff (`LEGAIA_SEAT=1472,2752`) under the
/// follow camera: the gate arms, and the fade's mesh set is the few cliff
/// draws on the eye-to-body segments - not every draw near the character.
#[test]
fn town01_cliff_seat_fades_only_the_draws_that_hide_the_character() {
    let Some((occ, _, terrain, placements)) = scene_occluders("town01") else {
        return;
    };
    let eye = [2271.18, -1658.48, 1069.06];
    let centre = [1472.0, -65.0, 2752.0];
    let set = occ
        .occluding_draws_where(eye, centre, |_| true)
        .expect("the cliff hides the character");
    assert!(!set.is_empty());
    // Every static draw standing within the fade's world radius of the
    // character: the neighbourhood the fade used to dissolve whole.
    let near = terrain
        .iter()
        .chain(&placements)
        .filter(|d| {
            let (dx, dz) = (d.world_x as f32 - centre[0], d.world_z as f32 - centre[2]);
            (dx * dx + dz * dz).sqrt() < 625.0
        })
        .count();
    eprintln!(
        "[town01 cliff] {} fade keys of {near} draws near",
        set.len()
    );
    assert!(
        set.len() < near,
        "{} fade keys, {near} draws near the character",
        set.len()
    );
}
