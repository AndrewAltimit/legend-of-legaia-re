//! Placed objects whose record turns them to the camera: the restage
//! `FUN_80020F88` copies `+0x12 & 0x3E8` into the actor's `+0x52`, and the
//! render dispatcher hands one with a `0x780` bit to `FUN_8001CF50`. The
//! laboratory of `doman` hangs the light in its tube on two such records
//! (`0x180`, the actors at `(13632, -192, 12752)` in a retail credits state).
//!
//! The hosts turn a placed draw only on its static path, so a flagged record
//! bound to a clip would draw unturned: no scene ships one.
//!
//! Disc-gated: skips (and passes) without `LEGAIA_DISC_BIN`.

use legaia_engine_scene::field_env;
use legaia_engine_scene_host::scene_host::SceneHost;

#[test]
fn placed_draws_carry_their_records_camera_facing_bits() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN").map(std::path::PathBuf::from) else {
        eprintln!("skip: LEGAIA_DISC_BIN unset");
        return;
    };
    if !disc.exists() {
        eprintln!("skip: LEGAIA_DISC_BIN missing");
        return;
    }
    let host = SceneHost::open_disc(&disc).expect("open disc");
    let names = host.index.cdname_scene_names();
    let (mut flagged, mut posed, mut tube) = (0, Vec::new(), 0);
    for name in names {
        let Ok(scene) = legaia_engine_scene::scene::Scene::load(&host.index, &name) else {
            continue;
        };
        let Some(placements) = scene.field_object_placements(&host.index).ok().flatten() else {
            continue;
        };
        let binds = scene.field_object_binds(&host.index).ok().flatten();
        for p in placements {
            if p.flags & field_env::DECORATION_VIEW_SKIP_MASK == 0 {
                continue;
            }
            flagged += 1;
            let anim = binds
                .as_ref()
                .and_then(|b| b.get(&(p.anchor_col, p.anchor_row)))
                .map_or(0, |b| b.anim_id);
            eprintln!(
                "{name}: record {} flags {:#x} at ({}, {}) anim {anim}",
                p.obj_idx, p.flags, p.world_x, p.world_z
            );
            if anim != 0 {
                posed.push((name.clone(), p.obj_idx));
            }
            if name == "doman" && (p.world_x, p.world_z) == (13632, 12752) {
                tube += 1;
            }
        }
    }
    assert!(flagged > 0);
    assert_eq!(posed, Vec::new(), "flagged records bound to a clip");
    assert_eq!(tube, 2, "the tube's two records");
}
