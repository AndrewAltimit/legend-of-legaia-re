//! Disc-gated: a field map's grid cell draws its mesh's first object only
//! (`FUN_801F7088`), and the scene's own models stay whole for placed objects.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use std::path::PathBuf;

use legaia_engine_scene::field_env;
use legaia_engine_scene::scene::{ProtIndex, Scene};
use legaia_engine_scene::scene_resources::{BuildOptions, SceneLoadKind, SceneResources};

#[test]
fn a_cell_draws_the_first_object_of_its_mesh() {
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
    // `town01` has no such cell.
    for (name, cut_cells) in [
        ("conc3", vec![(87, 109), (96, 112), (112, 78), (119, 82)]),
        ("town01", vec![]),
    ] {
        let scene = Scene::load(&index, name).expect("scene");
        let opts = BuildOptions {
            kind: SceneLoadKind::Field,
            upload_all_tims: false,
            ..Default::default()
        };
        let (mut res, _) =
            SceneResources::build_targeted_with_options(&scene, &[], opts).expect("build");
        let whole: Vec<usize> = res.tmds.iter().map(|t| t.tmd.objects.len()).collect();
        let env = field_env::env_pack_tmd_indices(&scene, &res);
        field_env::lay_cell_meshes(&scene, &index, &mut res);
        let kept: Vec<usize> = res.tmds[..whole.len()]
            .iter()
            .map(|t| t.tmd.objects.len())
            .collect();
        assert_eq!(kept, whole, "{name}: the models stay whole");
        assert_eq!(field_env::env_pack_tmd_indices(&scene, &res), env, "{name}");

        let mut tiles = (scene.field_terrain_tiles(&index).ok().flatten()).expect("tiles");
        tiles.retain(|p| p.flags & legaia_scene_formats::field_objects::FLAG_PLACED == 0);
        let (before, _) = field_env::resolve_env_draws(&env, &tiles, None);
        let mut after = before.clone();
        field_env::draw_first_objects(&mut after, &res);
        let mut moved = Vec::new();
        for (b, a) in before.iter().zip(&after) {
            let drawn = &res.tmds[a.res_tmd].tmd.objects;
            assert!(
                drawn.iter().skip(1).all(|o| o.primitives_byte_size == 0),
                "{name}: one object a cell"
            );
            if a.res_tmd != b.res_tmd {
                assert_eq!(drawn.len(), 1);
                assert_eq!(res.tmds[a.res_tmd].offset, b.res_tmd);
                // The two share a file and make different products.
                let key = |i: usize| {
                    let t = &res.tmds[i];
                    let k = legaia_engine_scene::mesh_memo::ContentKey::of_mesh_in_vram;
                    k(&t.tmd, &t.raw, &res.vram)
                };
                assert_ne!(key(a.res_tmd), key(b.res_tmd), "{name}: one key");
                moved.push((b.world_x / 128, b.world_z / 128));
            }
        }
        moved.sort_unstable();
        assert_eq!(moved, cut_cells, "{name}");
    }
}
