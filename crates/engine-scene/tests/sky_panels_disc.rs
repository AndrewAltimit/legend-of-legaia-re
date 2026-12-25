//! Disc-gated: which environment meshes a wide view continues as skies.

use std::path::PathBuf;
use std::sync::Arc;

use legaia_engine_scene::field_env;
use legaia_engine_scene::scene::{ProtIndex, Scene};
use legaia_engine_scene::scene_assembly::{build_hybrid_env_mesh, is_sky_mesh, sky_shell};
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

#[test]
fn the_flat_backdrops_under_the_sky_size_are_these() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing");
        return;
    };
    let index = Arc::new(ProtIndex::open_extracted(&extracted).expect("open prot index"));

    let shared: Vec<Scene> = FIELD_SHARED_BLOCKS
        .iter()
        .filter_map(|n| Scene::load(&index, n).ok())
        .collect();
    let shared_refs: Vec<&Scene> = shared.iter().collect();
    let system_ui = index.system_ui_bundle().ok();

    let cdname = legaia_prot::cdname::parse(&extracted.join("CDNAME.TXT")).expect("parse cdname");
    let mut scene_names: Vec<String> = cdname.values().cloned().collect();
    scene_names.sort();
    scene_names.dedup();

    let mut panels = Vec::new();
    for name in &scene_names {
        let Ok(scene) = Scene::load(&index, name) else {
            continue;
        };
        let Ok((res, _)) = SceneResources::build_targeted_with_options(
            &scene,
            &shared_refs,
            BuildOptions {
                kind: SceneLoadKind::Field,
                upload_all_tims: true,
                system_ui: system_ui.as_deref(),
            },
        ) else {
            continue;
        };
        let env_tmds = field_env::env_pack_tmd_indices(&scene, &res);
        if env_tmds.is_empty() {
            continue;
        }
        for (slot, &ti) in env_tmds.iter().enumerate() {
            let (mesh, _) = build_hybrid_env_mesh(&res.tmds[ti], &res.vram);
            if sky_shell(&mesh).is_some() && !is_sky_mesh(&mesh) {
                panels.push(format!("{name} {slot}"));
            }
        }
    }
    assert_eq!(
        panels,
        [
            "balden2 129",
            "concend 0",
            "deene 26",
            "edson 57",
            "opdeene 26",
            "son 57"
        ]
    );
}
