//! Disc-gated: on a frame drawn in link order (a battle under PSX mode) the
//! page's ground shadows are streams of their own, one a caster, which the page
//! links behind that body as retail does
//! (`camera_frame::battle_body_link_rank`); any other frame bakes them into
//! the runs of the effects' walk. PSX mode also puts each corner where the GTE
//! does (`ActorGtePlace`), so the two streams hold the same corners to the
//! integer placement's few units, not to the bit.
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

/// The effect stream's corners in page space, then every part stream's.
fn baked(rt: &LegaiaRuntime) -> Vec<f32> {
    let mut v = rt.play_battle_fx_positions();
    for i in 0..rt.play_field_fx_part_count() {
        let m = rt.play_field_fx_part_model(i);
        for p in points(&rt.play_field_fx_part_positions(i)) {
            v.extend((0..3).map(|k| m[k] * p[0] + m[4 + k] * p[1] + m[8 + k] * p[2] + m[12 + k]));
        }
    }
    v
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
    rt.play_battle_fx_sync(aspect);
    assert!(rt.play_battle_fx_shadow_parts().is_empty());
    let whole = points(&baked(&rt));

    rt.set_psx_render(true);
    rt.play_battle_fx_sync(aspect);
    let shadows = rt.play_battle_fx_shadow_parts();
    assert!(!shadows.is_empty(), "no body casts a shadow");
    let seats = rt.play_battle_actor_seats();
    assert!(
        seats.is_sorted_by(|a, b| a < b),
        "bodies by seat: {seats:?}"
    );
    for s in shadows.as_chunks::<2>().0 {
        assert!(seats.contains(&s[0]), "a shadow of no seat: {s:?}");
        assert_eq!(rt.play_field_fx_part_indices(s[1]).len() % 3, 0);
        assert_ne!(rt.play_field_fx_part_stamp(s[1]), 0);
    }
    let split = baked(&rt);
    assert_eq!(split.len(), whole.len() * 3);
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
