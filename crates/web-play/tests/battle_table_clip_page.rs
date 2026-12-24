//! Disc-gated: a raised battle body's clipped halves on the page
//! (`play_battle_clip_build`) are the corners the table renderer's clip
//! writes, over the same placement the unclipped body stands on.
//!
//! A body is raised by hand (`BattleActor::floor_clip`) with object-effect
//! row 0 as its slab, the state the defeat fade and the cast modules leave.
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

#![cfg(not(target_arch = "wasm32"))]

use legaia_web_play::runtime::LegaiaRuntime;

fn fight() -> Option<LegaiaRuntime> {
    let disc = std::env::var("LEGAIA_DISC_BIN").ok()?;
    let bytes = std::fs::read(&disc).ok()?;
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(bytes, String::new()).ok()?;
    rt.enter_field("town01").ok()?;
    // Rim Elm's scripted row 4 fields a monster with untextured groups.
    let world = &mut rt.scene_host.host_mut()?.world;
    assert!(world.trigger_scripted_battle(4));
    for _ in 0..400 {
        let _ = rt.tick_frame();
        if rt.play_battle_active() && !rt.play_battle_actor_pose(0).is_empty() {
            break;
        }
    }
    assert!(rt.play_battle_active(), "the scripted fight opens");
    Some(rt)
}

/// Clip body `i`'s half under the slab `lo..hi`; the corner count.
fn clip(rt: &mut LegaiaRuntime, i: u32, color: bool, lo: i16, hi: i16) -> i32 {
    let slot = rt
        .battle_render
        .as_ref()
        .and_then(|b| b.actor_colour_stream(i as usize))
        .expect("a bound body")
        .0;
    let w = &mut rt.scene_host.host_mut().unwrap().world;
    w.actors[slot].battle.floor_clip = true;
    w.object_effect.write(0, [0, 0, 0, lo, hi]);
    let (base, ids) = if color {
        (
            rt.play_battle_actor_color_positions(i),
            rt.play_battle_actor_color_object_ids(i),
        )
    } else {
        (
            rt.play_battle_actor_positions(i),
            rt.play_battle_actor_object_ids(i),
        )
    };
    let hidden = rt.play_battle_actor_hidden(i);
    rt.play_battle_clip_build(i, color, &base, &ids, &hidden)
}

#[test]
fn a_raised_bodys_halves_reach_the_page_clipped() {
    let Some(mut rt) = fight() else {
        eprintln!("LEGAIA_DISC_BIN unset - skipping");
        return;
    };
    let n = rt.play_battle_actor_count();
    let (mut cut, mut colour) = (0, 0);
    for i in 0..n {
        let base = rt.play_battle_actor_positions(i);
        let ids = rt.play_battle_actor_object_ids(i);
        if ids.is_empty()
            || rt
                .play_battle_actor_exact_positions(i, &base, &ids)
                .is_empty()
        {
            continue;
        }
        // A body that is not raised is the page's to draw as before.
        assert_eq!(rt.play_battle_clip_build(i, false, &base, &ids, &[]), -1);
        // An open slab leaves every primitive that faces the camera on its
        // own corners: the fan of the placed body, stream for stream, less
        // what the renderer's winding test drops.
        let hidden = rt.play_battle_actor_hidden(i);
        let whole = clip(&mut rt, i, false, i16::MIN, i16::MAX);
        let fan: Vec<u32> = rt
            .play_battle_actor_fan_indices(i)
            .chunks(3)
            .filter(|t| !hidden.contains(&ids[t[0] as usize]))
            .flatten()
            .copied()
            .collect();
        assert!(
            whole > 0 && whole % 3 == 0 && (whole as usize) < fan.len(),
            "body {i}: {whole} of {} corners",
            fan.len()
        );
        let placed = rt.play_battle_actor_exact_positions(i, &base, &ids);
        let (uvs, rgba) = (
            rt.play_battle_actor_uvs(i),
            rt.play_battle_actor_limb_rgba(i),
        );
        let ct = rt.play_battle_actor_blend_cba_tsb(i);
        let pos = rt.play_battle_clip_positions();
        let sorted = |mut v: Vec<u32>| {
            v.sort_unstable();
            v
        };
        // The two fans name the same triangles; their corner order inside a
        // ring may start elsewhere, so corners compare as multisets.
        let key = |p: &[f32], uv: &[u8], c: &[u8], t: &[u16], v: usize| {
            (
                [p[v * 3], p[v * 3 + 1], p[v * 3 + 2]].map(f32::to_bits),
                [uv[v * 2], uv[v * 2 + 1]],
                [c[v * 4], c[v * 4 + 1], c[v * 4 + 2], c[v * 4 + 3]],
                [t[v * 2], t[v * 2 + 1]],
            )
        };
        let mut left = std::collections::HashMap::new();
        for &v in &fan {
            *left
                .entry(key(&placed, &uvs, &rgba, &ct, v as usize))
                .or_insert(0) += 1;
        }
        let (cu, cr, mut cc) = (
            rt.play_battle_clip_uvs(),
            rt.play_battle_clip_flat_rgba(),
            rt.play_battle_clip_cba_tsb(),
        );
        // The table renderer's packets say so; the word is the body's otherwise.
        for t in cc.iter_mut().skip(1).step_by(2) {
            let bit = legaia_tmd::mesh::TSB_RUNTIME_PACKET_BIT;
            assert_eq!(*t & bit, bit, "body {i}: a clipped corner is tagged");
            *t &= !bit;
        }
        for v in 0..whole as usize {
            let n = left.get_mut(&key(&pos, &cu, &cr, &cc, v));
            assert!(
                n.is_some_and(|n| {
                    *n -= 1;
                    *n >= 0
                }),
                "body {i}: an open slab moves no corner"
            );
        }
        assert_eq!(
            sorted(rt.play_battle_clip_indices()),
            (0..whole as u32).collect::<Vec<_>>()
        );
        // A slab above the floor takes some of the body and leaves some.
        let some = clip(&mut rt, i, false, -0x100, 0x7FFF);
        assert!(some >= 0 && some % 3 == 0);
        if some > 0 && some != whole {
            cut += 1;
        }
        // A slab nothing stands in keeps nothing.
        assert_eq!(clip(&mut rt, i, false, 0x7FFE, 0x7FFF), 0);
        if !rt.play_battle_actor_color_positions(i).is_empty() {
            let c = clip(&mut rt, i, true, i16::MIN, i16::MAX);
            assert!(c > 0, "body {i}: the untextured half is clipped too");
            assert!(
                rt.play_battle_clip_flat_rgba()
                    .chunks(4)
                    .all(|c| c[3] < 0x80),
                "body {i}: every corner stays untextured"
            );
            colour += 1;
        }
    }
    assert!(cut > 0, "one body stands across the slab");
    assert!(colour > 0, "one body carries an untextured half");
}
