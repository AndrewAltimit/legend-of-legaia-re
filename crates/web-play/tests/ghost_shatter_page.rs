//! A shattering body's after-image ghosts reach the browser page in shards.
//!
//! The after-image walk `FUN_80049348` re-draws a body through its own node,
//! and `FUN_80048A08` routes every object of a node whose `+0x7A` is up to the
//! shatter renderer `FUN_80029888`, ghosts included
//! (`BattleGhostDraw::shatter`). The native window builds such a ghost through
//! `legaia_render_kernels::shatter` at the ghost's pose; the page draws it from
//! `play_battle_actor_ghost_shatter`, the same kernel over the bound mesh at
//! that pose, posed and drawn de-indexed in the ghost's place.
//!
//! The pin: Swordie's cast (`0x88`, whose creature ghosts through arm 9)
//! launched as the magic page launches it, every body's shatter word held up
//! frame by frame. On every frame a body draws shattered and carries ghosts,
//! the page lists each of the world's ghosts for it, and each ghost hands the
//! page one shattered corner per index of the bound mesh, which the page poses
//! with the ghost's own pose.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset. CI runs without disc data.

#![cfg(not(target_arch = "wasm32"))]

use legaia_web_play::runtime::LegaiaRuntime;

/// Swordie, whose creature draws two ghosts through its arm-9 dash.
const SWORDIE: u8 = 0x88;

/// The shatter word held on every body: a few passes into the break-up, so
/// the shards stand near their objects.
const SHATTER: u16 = 0x40;

fn disc_runtime() -> Option<LegaiaRuntime> {
    let path = std::env::var_os("LEGAIA_DISC_BIN")?;
    let disc = std::fs::read(path).ok()?;
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(disc, String::new()).ok()?;
    Some(rt)
}

/// The magic page's launch (`startPendingCast` in site/_content/play.html).
fn launch(rt: &mut LegaiaRuntime, spell: u8) {
    let _ = rt.play_abandon_opening_chain();
    rt.enter_field("map01").expect("enter map01");
    let _ = rt.cheat_apply("level", 99.0, "");
    let lead: Vec<u8> = serde_json::from_str(&rt.active_party_json()).unwrap_or_default();
    let lead = lead.first().copied().unwrap_or(0);
    assert!(rt.set_active_party_spec(&lead.to_string()).is_empty());
    assert!(rt.debug_seed_inflight_cast(0, spell, 3));
    assert!(rt.debug_seed_formation(0));
    assert!(rt.debug_force_battle(-1), "no formation on map01");
    assert!(rt.debug_run_to_inflight(1800) > 0);
}

#[test]
fn a_shattering_bodys_ghosts_draw_in_shards_on_the_page() {
    let Some(mut rt) = disc_runtime() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    launch(&mut rt, SWORDIE);
    let (mut frames, mut ghosts_seen) = (0u32, 0usize);
    for _ in 0..3000 {
        rt.frame_ticks(1, 0, 0).expect("tick");
        if !rt.play_battle_active() {
            break;
        }
        if let Some(host) = rt.scene_host.host_mut() {
            for a in host.world.actors.iter_mut().filter(|a| a.active) {
                a.battle.shatter = SHATTER;
            }
        }
        for i in 0..rt.play_battle_actor_count() {
            let body = rt.play_battle_actor_shatter(i);
            let ghosts = rt.play_battle_actor_ghosts(i).len() / 7;
            // The GTE-placed shards PSX mode draws stand corner for corner.
            let placed = rt.play_battle_actor_shatter_exact(i);
            assert_eq!(placed.len(), body.len(), "actor {i}");
            assert!(placed.iter().all(|v| v.is_finite()), "actor {i}");
            if body.is_empty() || ghosts == 0 {
                continue;
            }
            // Every ghost the world plans for the body is listed, shattered
            // or not.
            let slot = rt
                .battle_render
                .as_ref()
                .and_then(|b| b.actor_slot(i as usize))
                .expect("a bound actor");
            let planned = legaia_engine_world_views::battle_draws::battle_ghost_draws(
                &rt.scene_host.host().expect("host").world,
            )
            .iter()
            .filter(|d| d.actor_slot as usize == slot && d.shatter.is_some())
            .count();
            assert_eq!(ghosts, planned, "actor {i}: the world's shattered ghosts");
            let corners = rt.play_battle_actor_indices(i).len() * 3;
            assert_eq!(body.len(), corners, "actor {i}: the body's shards");
            for g in 0..ghosts as u32 {
                let shards = rt.play_battle_actor_ghost_shatter(i, g);
                assert_eq!(
                    shards.len(),
                    corners,
                    "actor {i} ghost {g}: one shattered corner per index"
                );
                assert!(
                    shards.iter().all(|c| c.is_finite()),
                    "actor {i} ghost {g}: finite corners"
                );
                // The GTE-placed ghost shards, corner for corner.
                let placed = rt.play_battle_actor_ghost_shatter_exact(i, g);
                assert_eq!(placed.len(), corners, "actor {i} ghost {g}: placed");
                assert!(
                    placed.iter().all(|v| v.is_finite()),
                    "actor {i} ghost {g}: finite placed corners"
                );
                ghosts_seen += 1;
            }
            frames += 1;
        }
    }
    eprintln!("[ghost shatter] {frames} frames, {ghosts_seen} shattered ghosts");
    assert!(
        ghosts_seen > 0,
        "no shattering body drew a ghost through the cast"
    );
}
