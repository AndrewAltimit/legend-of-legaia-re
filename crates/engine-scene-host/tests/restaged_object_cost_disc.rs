//! A placed object a script re-stages prices as the mesh it now draws.
//!
//! `korb3`'s two far-corner panels at `(4800, 192, 3520)` (bind records
//! `0x11` and `0x13`) are placed with a `156`-primitive mesh, and the scene's
//! scripts re-stage them to scene models `56` and `55` (`FUN_80024E08`). On
//! a retail `korb3_p2_2` film state at vsync `300` (`retail-exec
//! actor-draws`) their actors `800814FC` / `80081424` hold `+0x64` of `0x3D`
//! / `0x3C` (bank base `5`), draw kind `5`, and each draws one object of
//! `48` primitives (`retail-exec actor-units`: group words `0x0025000C`,
//! `0x00270024`). The frame-cost model prices the swapped mesh
//! (`World::field_model_id_cost`), as both hosts draw it.
//!
//! Disc-gated: skips (and passes) without `LEGAIA_DISC_BIN`.

use legaia_engine_scene_host::scene_host::SceneHost;

#[test]
fn korb3_restaged_panels_price_the_mesh_retail_draws() {
    let Some(disc) = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .filter(|p| std::path::Path::new(p).exists())
    else {
        eprintln!("skip: LEGAIA_DISC_BIN unset");
        return;
    };
    let mut host = SceneHost::open_disc(&disc).expect("open disc");
    host.enter_field_scene("korb3", 0).expect("enter korb3");
    let placed: Vec<_> = host
        .world
        .field_cost_table
        .as_ref()
        .expect("korb3's cost table")
        .placed
        .iter()
        .filter(|p| matches!(p.bind, Some(0x11 | 0x13)))
        .copied()
        .collect();
    assert_eq!(placed.len(), 2, "the two panels' placements");
    assert!(placed.iter().all(|p| p.prims == 156 && p.posed));
    for _ in 0..120 {
        if host.world.object_live_models().len() >= 2 {
            break;
        }
        let _ = host.world.tick();
    }
    // The scene's scripts re-stage both (the id they hold moves with the
    // beat: the film state reads `56` / `55`).
    let models = host.world.object_live_models().clone();
    assert!(models.contains_key(&0x11) && models.contains_key(&0x13));
    for (p, id) in placed.iter().zip([56i16, 55]) {
        let live = host
            .world
            .field_model_id_cost(id)
            .expect("the model is in korb3's scene bank");
        let now = live.as_placed(p);
        assert_eq!((now.prims, now.verts, now.posed), (48, 72, false));
        assert_eq!((now.mesh.objects, now.mesh.groups), (1, 2));
        let mut kinds = [0u16; 12];
        kinds[18 - 8] = 12;
        kinds[19 - 8] = 36;
        assert_eq!(
            now.mesh.kinds, kinds,
            "leaves 18 / 19 as retail's group words"
        );
    }
}

/// The panels' clip words by the gates' flags. With `0x41B` / `0x41C` clear
/// each spawn pass re-stages its panel and binds clip `2` again (`4C 50 30`,
/// `22 02`, `4C 35`); with them up it re-stages alone (`4C 50 38` / `4C 50
/// 37`), and `FUN_80024E08`'s `+0x5C = 0` leaves the panel without a clip.
/// The parked pool of `gaza2_card_first_menu` holds both at `+0x5C = 0`,
/// `+0x4C = 0`, draw kind `5`, models `56` / `55`; the header clip left bound
/// looped on them through the scene after the fight.
#[test]
fn korb3_open_gate_panels_hold_no_clip() {
    let Some(disc) = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .filter(|p| std::path::Path::new(p).exists())
    else {
        eprintln!("skip: LEGAIA_DISC_BIN unset");
        return;
    };
    let clips = |host: &SceneHost| -> Vec<(usize, u8)> {
        let mut v: Vec<_> = host
            .world
            .props
            .bank
            .props
            .values()
            .filter(|p| matches!(p.record, 0x11 | 0x13))
            .map(|p| (p.record, p.anim.anim_id))
            .collect();
        v.sort_unstable();
        v
    };
    let mut host = SceneHost::open_disc(&disc).expect("open disc");
    host.enter_field_scene("korb3", 0).expect("enter korb3");
    assert_eq!(clips(&host), vec![(0x11, 2), (0x13, 2)], "gates shut");

    let mut host = SceneHost::open_disc(&disc).expect("open disc");
    host.world.system_flag_set(0x41B);
    host.world.system_flag_set(0x41C);
    host.enter_field_scene("korb3", 0).expect("enter korb3");
    assert_eq!(clips(&host), vec![(0x11, 0), (0x13, 0)], "gates open");
    let models = host.world.object_live_models();
    assert_eq!(models.get(&0x11), Some(&56));
    assert_eq!(models.get(&0x13), Some(&55));
    let before: Vec<_> = host
        .world
        .props
        .bank
        .props
        .values()
        .filter(|p| matches!(p.record, 0x11 | 0x13))
        .map(|p| p.anim.cursor)
        .collect();
    for _ in 0..30 {
        let _ = host.world.tick();
    }
    let after: Vec<_> = host
        .world
        .props
        .bank
        .props
        .values()
        .filter(|p| matches!(p.record, 0x11 | 0x13))
        .map(|p| p.anim.cursor)
        .collect();
    assert_eq!(before, after, "an unbound clip steps nothing");
}
