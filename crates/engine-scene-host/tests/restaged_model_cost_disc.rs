//! A placement a script re-stages prices as the mesh it now draws.
//!
//! `uru` `P2[35]` re-stages its eight bodies (`CC 1C..23 50 4B 00`) to scene
//! model `0x4B`: the re-stage `FUN_80024E08` writes the id into `+0x64` and
//! reloads the mesh, and the prim dispatcher `FUN_80043390` reads the new
//! mesh's group headers (`lw s7,0x0(a1)` at `0x80043580`). On a retail
//! `uru_p2_32` film state at vsync `1384` (`retail-exec actor-units --actor
//! 80082864`) each body's four groups read `0x00200017`, `0x0022000E`,
//! `0x002400A7`, `0x00260044`: leaves `16..19` holding `23`, `14`, `167` and
//! `68` primitives. The frame-cost model takes the same mesh off the world's
//! scene bank (`World::field_live_model_cost`).
//!
//! Disc-gated: skips (and passes) without `LEGAIA_DISC_BIN`.

use legaia_engine_scene_host::scene_host::SceneHost;

#[test]
fn uru_restaged_bodies_price_the_mesh_retail_draws() {
    let Some(disc) = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .filter(|p| std::path::Path::new(p).exists())
    else {
        eprintln!("skip: LEGAIA_DISC_BIN unset");
        return;
    };
    let mut host = SceneHost::open_disc(&disc).expect("open disc");
    host.enter_field_scene("uru", 0).expect("enter uru");
    // The body the film state's actor `80082864` is (spawn `(4544, 6464)`).
    let slot = 12u8;
    let spawn = host
        .world
        .field_cost_table
        .as_ref()
        .and_then(|t| t.npc_meshes.get(usize::from(slot)).copied())
        .expect("the slot's spawn mesh");
    let mut untextured = [0u16; 12];
    untextured[12 - 8..16 - 8].copy_from_slice(&[23, 14, 167, 68]);
    assert_eq!(spawn.kinds, untextured, "the spawn mesh's leaves 12..15");
    assert!(
        host.world.field_live_model_cost(slot).is_none(),
        "no re-stage yet: the spawn mesh"
    );
    host.world.set_field_npc_live_model(slot, 0x4B);
    let live = host
        .world
        .field_live_model_cost(slot)
        .expect("model 0x4B is in uru's scene bank");
    let mut want = [0u16; 12];
    want[16 - 8..].copy_from_slice(&[23, 14, 167, 68]);
    assert_eq!(live.mesh.kinds, want, "the textured body's leaves 16..19");
    assert_eq!((live.mesh.objects, live.mesh.groups), (1, 4));
    println!(
        "uru slot {slot}: spawn {:?} live {:?}",
        spawn.kinds, live.mesh.kinds
    );
}
