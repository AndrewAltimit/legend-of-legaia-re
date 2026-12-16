//! Disc-gated: the overworld's placed actors draw, inside the overworld's own
//! window.
//!
//! `map03` places Karisto's fishing sign (`P1[19]`, `(12800, 7104)`), the carts
//! and Zora's Floating Castle. Retail keeps the sign's cull bit (`+0x10 & 2`)
//! down with the player beside it and up from Sol's gate at `(9280, 4850)`
//! (`map03_field_door_hop`); the cull reads the window the overworld's ground
//! and landmarks read. Skips + passes when `LEGAIA_DISC_BIN` is unset.

#![cfg(not(target_arch = "wasm32"))]

use crate::runtime::LegaiaRuntime;

/// Seat the player and say whether the sign is culled.
fn sign_culled(rt: &mut LegaiaRuntime, x: i16, z: i16) -> bool {
    assert!(rt.play_debug_seat(x, z));
    for _ in 0..30 {
        rt.frame_ticks(1, 0, 0).expect("frame");
        rt.play_camera_vp(320.0, 240.0);
    }
    let catalog: serde_json::Value = serde_json::from_str(&rt.play_npc_catalog_json()).unwrap();
    let i = catalog["npcs"]
        .as_array()
        .expect("map03 lists its placed actors")
        .iter()
        .position(|n| n["slot"] == 19)
        .expect("the fishing sign");
    rt.play_npc_culled(false).get(i).is_some_and(|&c| c == 1)
}

#[test]
fn the_fishing_sign_stands_by_its_pool_and_is_culled_from_sols_gate() {
    let Some(bytes) = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .and_then(|d| std::fs::read(d).ok())
    else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(bytes, String::new()).expect("disc");
    rt.enter_field("map03").expect("map03");
    assert!(!sign_culled(&mut rt, 12650, 7350), "beside the pool");
    assert!(sign_culled(&mut rt, 9280, 4850), "from Sol's gate");
}
