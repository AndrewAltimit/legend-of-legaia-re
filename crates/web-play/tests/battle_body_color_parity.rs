//! Disc-gated oracle: a battle body's **untextured half** reaches the browser
//! page with the colours and blend words the native window draws it with.
//!
//! Retail's body draw `FUN_80048A08` hands every TMD group to the prim
//! dispatcher, the untextured `F*` / `G*` ones to its colour leaves. The
//! native window rebuilds that half per frame from the posed TMD
//! (`build_battle_body_color_meshes`: `battle_body_color_mesh_posed`, then the
//! body's draw plan); the page uploads it once at rest and re-sends its
//! colour and blend streams each frame (`play_battle_actor_color_*`). The
//! streams are pose-independent, so the two hosts must agree on them word for
//! word: a host that dropped the Rot limb dimming, the carried texpage ABR or
//! the colour word's blend would differ here while every still stayed green.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

#![cfg(not(target_arch = "wasm32"))]

use legaia_web_play::runtime::LegaiaRuntime;

fn loaded_in(scene: &str) -> Option<LegaiaRuntime> {
    let disc = std::env::var("LEGAIA_DISC_BIN").ok()?;
    let bytes = std::fs::read(&disc).ok()?;
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(bytes, String::new()).ok()?;
    rt.enter_field(scene).ok()?;
    Some(rt)
}

/// The native window's colour and blend streams for battle mesh `i`, built
/// the way `build_battle_body_color_meshes` builds them, or `None` when the
/// window would draw no untextured half for it this frame (no pose, a hidden
/// object, a shattering body).
fn native_streams(rt: &LegaiaRuntime, i: u32) -> Option<(Vec<[u8; 3]>, Vec<u16>)> {
    let (ai, src) = rt.battle_render.as_ref()?.actor_color_src(i as usize)?;
    let world = &rt.scene_host.host()?.world;
    let plan = rt.battle_draw_plan(ai);
    if plan.as_ref().is_some_and(|p| p.shatter.is_some()) {
        return None;
    }
    let actor = world.actors.get(ai)?;
    let pose = world
        .battle_draw_pose_frame(ai)
        .or(actor.pose_frame.as_ref())?;
    let (tmd, raw) = (&src.0, &src.1);
    let hidden =
        legaia_engine_world_views::battle_draws::battle_drawn_objects(world, ai, tmd.objects.len())
            .is_some_and(|d| !d.iter().all(|&drawn| drawn));
    if hidden {
        return None;
    }
    let rotate = actor.battle_animation.is_some() || world.player_actor_slot == Some(ai as u8);
    let mut mesh = legaia_engine_world_views::battle_draws::battle_body_color_mesh_posed(
        world,
        ai,
        tmd,
        raw,
        &pose.bone_outputs,
        rotate,
    )?;
    if let Some(plan) = plan.as_ref() {
        plan.apply_body_blend_color(&mut mesh);
    }
    let colors = mesh.colors.iter().map(|c| [c[0], c[1], c[2]]).collect();
    Some((colors, mesh.blend))
}

#[test]
fn battle_body_untextured_half_matches_the_native_window() {
    let Some(mut rt) = loaded_in("town01") else {
        eprintln!("LEGAIA_DISC_BIN unset - skipping");
        return;
    };
    // Rim Elm's scripted row 4 fields a monster whose TMD carries untextured
    // groups; the town's other rows field none.
    let world = &mut rt.scene_host.host_mut().expect("host").world;
    assert!(
        world.trigger_scripted_battle(4),
        "town01 scripted row 4 arms"
    );
    for _ in 0..220 {
        if rt.play_battle_active() {
            break;
        }
        let _ = rt.tick_frame();
    }
    assert!(rt.play_battle_active(), "the scripted fight opens");
    let n = rt.play_battle_actor_count();
    let mut halves = 0usize;
    let mut compared = 0usize;
    // The opening frames, then the SM's first action: the draw plan's blend
    // and the limb dimming are read on frames the camera and poses move on.
    for frame in 0..90 {
        for i in 0..n {
            let pos = rt.play_battle_actor_color_positions(i);
            if pos.is_empty() {
                continue;
            }
            let verts = pos.len() / 3;
            assert_eq!(pos.len() % 3, 0, "mesh {i}: xyz stride");
            let ids = rt.play_battle_actor_color_object_ids(i);
            let rgba = rt.play_battle_actor_color_rgba(i);
            let tsb = rt.play_battle_actor_color_cba_tsb(i);
            assert_eq!(ids.len(), verts, "mesh {i}: one object id per vertex");
            assert_eq!(rgba.len(), verts * 4, "mesh {i}: rgba per vertex");
            assert_eq!(tsb.len(), verts * 2, "mesh {i}: [cba, tsb] per vertex");
            assert!(
                rgba.chunks(4).all(|c| c[3] == 0),
                "mesh {i}: every vertex is an untextured prim's (alpha 0)"
            );
            let idx = rt.play_battle_actor_color_indices(i);
            assert!(
                !idx.is_empty() && idx.iter().all(|&k| (k as usize) < verts),
                "mesh {i}: triangle list in range"
            );
            if frame == 0 {
                halves += 1;
            }
            let Some((colors, blend)) = native_streams(&rt, i) else {
                continue;
            };
            assert_eq!(colors.len(), verts, "mesh {i}: native vertex count");
            let web_rgb: Vec<[u8; 3]> = rgba.chunks(4).map(|c| [c[0], c[1], c[2]]).collect();
            assert_eq!(web_rgb, colors, "mesh {i} frame {frame}: colour stream");
            let web_blend: Vec<u16> = tsb.chunks(2).map(|c| c[1]).collect();
            assert_eq!(web_blend, blend, "mesh {i} frame {frame}: blend words");
            compared += 1;
        }
        let _ = rt.tick_frame();
    }
    assert!(
        halves >= 1,
        "the formation's bodies carry an untextured half on the page"
    );
    assert!(compared > 0, "at least one posed frame compared");
    eprintln!("untextured halves {halves}, mesh-frames compared {compared}");
}
