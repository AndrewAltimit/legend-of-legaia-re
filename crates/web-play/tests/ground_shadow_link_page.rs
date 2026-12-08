//! Disc-gated: on a frame drawn in link order (a battle under PSX mode) the
//! page's ground shadows are a stream of their own, which the page links with
//! the bodies as retail does (`camera_frame::BattleLinkClass::Body`); any
//! other frame bakes them into the effect stream. PSX mode also puts each corner
//! where the GTE does (`ActorGtePlace`), so the two streams hold the same
//! corners to the integer placement's few units, not to the bit.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

#![cfg(not(target_arch = "wasm32"))]

use legaia_web_play::runtime::LegaiaRuntime;

/// How far the GTE's floors and the clean frame's floor lift move a corner, in
/// the battle's world-scaled units.
const PLACED: f32 = 24.0;

fn points(v: &[f32]) -> Vec<[f32; 3]> {
    v.as_chunks::<3>().0.to_vec()
}

#[test]
fn ground_shadows_leave_the_effect_stream_in_link_order() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut rt = LegaiaRuntime::new();
    let bytes = std::fs::read(&disc).expect("read disc");
    rt.load_disc(bytes, String::new()).expect("load disc");
    rt.enter_field("map01").expect("enter map01");
    assert!(rt.debug_force_battle(-1), "no formation on map01");
    for _ in 0..420 {
        rt.frame_ticks(1, 0, 0).expect("tick");
    }
    let aspect = 4.0 / 3.0;
    let clean = rt.play_battle_fx_sync(aspect);
    assert_eq!(rt.play_battle_fx_shadow_vertex_count(), 0);
    let whole = points(&rt.play_battle_fx_positions());

    rt.set_psx_render(true);
    let rest = rt.play_battle_fx_sync(aspect);
    let shadows = rt.play_battle_fx_shadow_vertex_count();
    assert!(shadows > 0, "no body casts a shadow");
    assert_eq!(rest + shadows, clean);
    assert_eq!(
        rt.play_battle_fx_shadow_indices().len() % 3,
        0,
        "whole triangles"
    );
    assert_ne!(rt.play_battle_fx_shadow_stamp(), 0);
    let mut split = rt.play_battle_fx_positions();
    split.extend(rt.play_battle_fx_shadow_positions());
    for p in points(&split) {
        let near = whole
            .iter()
            .map(|w| (0..3).map(|k| (p[k] - w[k]).abs()).fold(0.0, f32::max))
            .fold(f32::MAX, f32::min);
        assert!(
            near <= PLACED,
            "{p:?} stands {near} from any clean-frame corner"
        );
    }
}
