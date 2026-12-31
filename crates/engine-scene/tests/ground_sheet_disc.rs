//! Disc-gated: which scenes end their open ground with a sheet that a wide
//! view repeats (`ground_sheet`). A room's floor lies on the floor grid and
//! must not be taken for one: repeated, it would fill the black round the room.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use std::collections::BTreeSet;
use std::path::PathBuf;

use legaia_engine_scene::field_env;
use legaia_engine_scene::ground_sheet::GroundSheets;
use legaia_engine_scene::scene::{ProtIndex, Scene, is_world_map_scene};
use legaia_engine_scene::scene_resources::{BuildOptions, SceneLoadKind, SceneResources};

/// A camera high over `at`, looking down with a little tilt.
fn clip_over(at: [f32; 2]) -> glam::Mat4 {
    let to = glam::Vec3::new(at[0], 0.0, at[1]);
    glam::camera::rh::proj::directx::perspective(1.2, 1.78, 4.0, 1.0e6)
        * glam::camera::rh::view::look_at_mat4(
            to + glam::Vec3::new(0.0, 9000.0, -3000.0),
            to,
            glam::Vec3::Y,
        )
}

#[test]
fn only_open_ground_past_the_map_is_repeated() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(extracted) = ["extracted", "../extracted", "../../extracted"]
        .into_iter()
        .map(PathBuf::from)
        .find(|d| d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists())
    else {
        eprintln!("[skip] extracted/ missing");
        return;
    };
    let index = ProtIndex::open_extracted(&extracted).expect("open ProtIndex");
    let mut found = Vec::new();
    for name in index.cdname_scene_names() {
        if is_world_map_scene(&name) {
            continue;
        }
        let Ok(scene) = Scene::load(&index, &name) else {
            continue;
        };
        let (Ok(Some(tiles)), Ok(Some(hf))) = (
            scene.field_terrain_tiles(&index),
            scene.walk_heightfield(&index),
        ) else {
            continue;
        };
        let opts = BuildOptions {
            kind: SceneLoadKind::Field,
            upload_all_tims: false,
            ..Default::default()
        };
        let Ok((res, _)) = SceneResources::build_targeted_with_options(&scene, &[], opts) else {
            continue;
        };
        let (placed, tiles): (Vec<_>, Vec<_>) = tiles
            .into_iter()
            .partition(|p| p.flags & legaia_scene_formats::field_objects::FLAG_PLACED != 0);
        let lut = scene.field_floor_height_lut(&index).ok().flatten();
        let env = field_env::env_pack_tmd_indices(&scene, &res);
        let (draws, _) = field_env::resolve_env_draws(&env, &tiles, lut);
        let placed = field_env::resolve_env_draws(&env, &placed, lut).0;
        let model = |d: &field_env::EnvDraw| {
            let at = [d.world_x, d.world_y, d.world_z].map(|v| v as f32);
            let turn = f32::from(d.rot_y) / 4096.0 * std::f32::consts::TAU;
            glam::Mat4::from_translation(at.into()) * glam::Mat4::from_rotation_y(turn)
        };
        // The window's heightfield also carries the open-ground apron.
        let mut laid = hf.clone();
        legaia_engine_scene::ground_apron::extend(&mut laid, &name);
        let build = |hf| {
            GroundSheets::build(
                (draws.iter().enumerate()).map(|(i, d)| (i, d.res_tmd, model(d))),
                (placed.iter().enumerate()).map(|(i, d)| (i, d.res_tmd, model(d))),
                &res,
                hf,
            )
        };
        let sheets = build(&hf);
        assert_eq!(build(&laid), sheets, "{name}");
        if sheets.is_empty() {
            continue;
        }
        eprintln!("[ran] {name}: {sheets:?}");
        if name == "town01" {
            // Over the east wall, and over a house's room.
            let over = |at| sheets.copies(at, &clip_over(at)).len();
            assert!(over([5200.0, 5200.0]) > 4, "the grass runs on");
            // The sea's north edge is at z 1535: no grass under the water.
            let sea = |c: &legaia_engine_scene::ground_sheet::SheetCopy| {
                let z = |v| {
                    c.turn()
                        .transform_point3(glam::Vec3::new(5824.0, -640.0, v))
                        .z
                };
                z(4672.0).min(z(6464.0))
            };
            let beach = [3000.0, 2500.0];
            let copies = sheets.copies(beach, &clip_over(beach));
            assert!(copies.iter().any(|c| (sea(c) - 1535.0).abs() < 1.0));
            assert!(copies.iter().all(|c| sea(c) > 1534.0), "{copies:?}");
            assert_eq!(over([12480.0, 6976.0]), 0, "a room keeps its surround");
            // The sea is four sheets, x 704..6336, z -767..1535.
            let sea = sheets.water_copies(beach, &clip_over(beach));
            let mut tiles: Vec<usize> = sea.iter().map(|c| c.draw).collect();
            tiles.sort_unstable();
            tiles.dedup();
            assert_eq!(tiles.len(), 4, "{sea:?}");
            let own = |c: &&legaia_engine_scene::ground_sheet::SheetCopy| {
                let at = |x, z| c.turn().transform_point3(glam::Vec3::new(x, 0.0, z));
                let mid = at(3520.0, 384.0);
                (704.0..6336.0).contains(&mid.x) && (-767.0..1535.0).contains(&mid.z)
            };
            assert_eq!(sea.iter().filter(own).count(), 0, "never over itself");
            assert!(
                sheets
                    .water_copies([12480.0, 6976.0], &clip_over([12480.0, 6976.0]))
                    .is_empty()
            );
        }
        // Every other piece of floor on the map is a room or a far screen, and
        // no camera over any of its cells may draw a copy: an occlusion fade
        // there opens onto the authored black.
        let mut left: BTreeSet<(i32, i32)> = hf
            .positions
            .as_chunks::<4>()
            .0
            .iter()
            .map(|q| ((q[0][0] / 128.0) as i32, (q[0][2] / 128.0) as i32))
            .collect();
        let mut outdoors = Vec::new();
        while let Some(seed) = left.pop_first() {
            let (mut piece, mut open) = (vec![seed], vec![seed]);
            while let Some((c, r)) = open.pop() {
                for n in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (c + i, r + j))) {
                    if left.remove(&n) {
                        piece.push(n);
                        open.push(n);
                    }
                }
            }
            let drawn = piece.iter().filter(|c| {
                let at = [c.0, c.1].map(|v| (v * 128 + 64) as f32);
                !sheets.copies(at, &clip_over(at)).is_empty()
            });
            let drawn = drawn.count();
            let (lo, hi) = (piece.iter().min(), piece.iter().max());
            eprintln!(
                "  {} cells {lo:?}..{hi:?}: {drawn} draw copies",
                piece.len()
            );
            if drawn > 0 {
                outdoors.push(*lo.expect("a cell"));
            }
        }
        // Rim Elm's beach below its town, and single cells the river town's
        // ground leaves inside its own bounds: outdoors, all of them.
        let (town, more): (_, &[(i32, i32)]) = match name.as_str() {
            "bubu1" => ((38, 26), &[(39, 40)]),
            // The meadows before and behind the castle gate, under the panel
            // of mountains each ends at.
            "suimon" => ((17, 69), &[(59, 57)]),
            "bubu2" => ((38, 26), &[(39, 40), (41, 40), (69, 58), (90, 37)]),
            _ => ((12, 46), &[(14, 0)]),
        };
        assert_eq!(outdoors[0], town, "{name}");
        assert_eq!(outdoors[1..], *more, "{name}: a room draws copies");
        found.push(name);
    }
    assert_eq!(
        found,
        [
            "town01", "town0b", "town0c", "suimon", "town0d", "bubu1", "bubu2"
        ],
        "the grass past Rim Elm's east wall and behind the river town, suimon's mountains, and no room"
    );
}
