//! Disc-gated: the CLUT-walk actors a scene load counts into the actor pool.
//!
//! Retail's field init `FUN_801D6704` spawns one walker actor per entry of
//! the scene's CLUT-walk table onto list `0` (`FUN_80024CFC`,
//! `0x801D6CA4..0x801D6CD4`). Walking the lists of the retail states reads
//! eight such nodes (tick `FUN_8002504C`, draw kind `0xB`) on `map01` and
//! `map03`, one in `garmel` and none in `town01` / `jou`; the scene load
//! seats the same count on `World::terrain`, where `World::actor_pool_top`
//! reads it.
//!
//! Skips silently when `extracted/` or `LEGAIA_DISC_BIN` is missing.
use std::path::PathBuf;

use legaia_engine_scene::clut_walk_anim::ClutWalkAnim;
use legaia_engine_scene::scene::Scene;
use legaia_engine_scene_host::scene_host::SceneHost;

fn extracted_dir() -> Option<PathBuf> {
    for d in ["extracted", "../../extracted"] {
        let p = PathBuf::from(d);
        if p.join("PROT.DAT").exists() && p.join("CDNAME.TXT").exists() {
            return Some(p);
        }
    }
    None
}

#[test]
fn scene_loads_count_the_retail_clut_walkers() {
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing");
        return;
    };
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    }
    let mut host = SceneHost::open_extracted(&extracted).expect("open SceneHost");
    let index = host.index.clone();
    for (name, walkers) in [
        ("map01", 8),
        ("map03", 8),
        ("garmel", 1),
        ("town01", 0),
        ("jou", 0),
    ] {
        let scene = Scene::load(&index, name).expect("load scene");
        assert_eq!(ClutWalkAnim::walker_count(&scene), walkers, "{name}");
        host.load_scene(name).expect("load scene on the host");
        assert_eq!(host.world.terrain.clut_walk_actors, walkers, "{name} seat");
    }
}
