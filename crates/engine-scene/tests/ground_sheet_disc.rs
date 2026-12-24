//! Disc-gated: which scenes end their open ground with a sheet that a wide
//! view repeats (`ground_sheet`). A room's floor lies on the floor grid and
//! must not be taken for one: repeated, it would fill the black round the room.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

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
        let tiles: Vec<_> = tiles
            .into_iter()
            .filter(|p| p.flags & legaia_scene_formats::field_objects::FLAG_PLACED == 0)
            .collect();
        let lut = scene.field_floor_height_lut(&index).ok().flatten();
        let env = field_env::env_pack_tmd_indices(&scene, &res);
        let (draws, _) = field_env::resolve_env_draws(&env, &tiles, lut);
        let sheets = GroundSheets::build(
            draws.iter().enumerate().map(|(i, d)| {
                let at = [d.world_x, d.world_y, d.world_z].map(|v| v as f32);
                let turn = f32::from(d.rot_y) / 4096.0 * std::f32::consts::TAU;
                let turn = glam::Mat4::from_rotation_y(turn);
                (i, d.res_tmd, glam::Mat4::from_translation(at.into()) * turn)
            }),
            &res,
            &hf,
        );
        if sheets.is_empty() {
            continue;
        }
        eprintln!("[ran] {name}: {sheets:?}");
        if name == "town01" {
            // Over the east wall, and over a house's room.
            let over = |at| sheets.copies(at, &clip_over(at)).len();
            assert!(over([5200.0, 5200.0]) > 4, "the grass runs on");
            assert_eq!(over([12480.0, 6976.0]), 0, "a room keeps its surround");
        }
        if name.starts_with("bubu") {
            // The rooms and the far screens the town's doors land in.
            for (c, r) in [(15, 75), (108, 83), (116, 35), (23, 41)] {
                let at = [c, r].map(|v| (v * 128 + 64) as f32);
                let copies = sheets.copies(at, &clip_over(at));
                assert!(copies.is_empty(), "{name} {c},{r} keeps its surround");
            }
        }
        found.push(name);
    }
    assert_eq!(
        found,
        ["town01", "town0b", "town0c", "town0d", "bubu1", "bubu2"],
        "the grass past Rim Elm's east wall and behind the river town, and no room"
    );
}
