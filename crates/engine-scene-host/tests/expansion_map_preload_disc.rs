//! Disc-gated: pack maps prepared ahead of their entry
//! (`legaia_engine_scene_host::expansion_preload`) on the sample pack.
//!
//! - A map entered from the cache, or prepared on a worker by the map whose
//!   exit leads to it, plays bit-identically to the same map built cold: the
//!   same field image, the same scene VRAM and meshes, the same world after
//!   a stretch of walking.
//! - Entering a map asks for exactly the maps its exits lead to, and the
//!   cache stays bounded.
//! - The timing report: every sample-pack map entered cold, then again through
//!   the cache (printed with `--nocapture`; no timing is asserted).
//!
//! Skips when `LEGAIA_DISC_BIN` is unset.

use std::sync::Arc;
use std::time::Instant;

use legaia_engine_save_state::WorldSaveState;
use legaia_engine_scene_host::expansion_preload::{
    PREPARED_MAP_BUDGET, PREPARED_MAP_CAPACITY, PreparedMap, connected_maps,
};
use legaia_engine_scene_host::scene_host::SceneHost;
use legaia_engine_system::input::PadButton;
use legaia_expansion_format::ExpansionPack;

fn sample_pack() -> Arc<ExpansionPack> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packs/sample");
    let files = legaia_expansion_format::read_files(std::path::Path::new(dir)).expect("read");
    Arc::new(ExpansionPack::from_files(&files).expect("the pack parses"))
}

fn host(pack: &Arc<ExpansionPack>) -> Option<SceneHost> {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return None;
    };
    let mut host = SceneHost::open_disc(disc).expect("open the disc");
    host.activate_expansion_pack(pack.clone())
        .expect("the sample pack activates");
    Some(host)
}

/// Wait for every background preparation to land in the cache.
fn settle(host: &mut SceneHost) {
    let t = Instant::now();
    while !host.expansion_preload.pending_maps().is_empty() {
        host.step_expansion_preload();
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert!(t.elapsed().as_secs() < 120, "the preparation never landed");
    }
}

/// What the entry left on the host: the field image, the scene's VRAM and
/// meshes.
fn scene_snapshot(host: &SceneHost) -> (Vec<u8>, Vec<u16>, Vec<Vec<u8>>) {
    let scene = host.scene.as_ref().expect("a scene");
    let image = scene
        .overrides
        .as_ref()
        .expect("an override")
        .field_map
        .clone();
    let res = host.resources.as_ref().expect("resources");
    let vram: Vec<u16> = (0..512)
        .flat_map(|y| (0..1024).map(move |x| (x, y)))
        .map(|(x, y)| res.vram.pixel(x, y))
        .collect();
    let tmds = res.tmds.iter().map(|t| t.raw.to_vec()).collect();
    (image, vram, tmds)
}

fn walk(host: &mut SceneHost) {
    for (btn, n) in [
        (PadButton::Up, 40),
        (PadButton::Left, 30),
        (PadButton::Down, 30),
    ] {
        for _ in 0..n {
            host.world.set_pad(btn.mask());
            host.tick().expect("tick");
        }
    }
    host.world.set_pad(0);
}

#[test]
fn a_prepared_map_plays_as_one_built_cold() {
    let pack = sample_pack();
    let Some(mut cold) = host(&pack) else {
        return;
    };
    let mut warm = host(&pack).expect("second host");
    warm.set_expansion_preload(true);
    // The warm host enters the beach, whose exit prepares the village on a
    // worker; the cold host enters the village with nothing prepared.
    warm.enter_expansion_map("isles_beach", "").expect("beach");
    assert!(
        warm.expansion_preload
            .pending_maps()
            .contains(&"isles_village")
            || warm
                .expansion_preload
                .ready_maps()
                .contains(&"isles_village"),
        "the beach's exit asks for the village"
    );
    settle(&mut warm);
    assert!(
        warm.expansion_preload
            .ready_maps()
            .contains(&"isles_village")
    );
    cold.enter_expansion_map("isles_beach", "").expect("beach");
    cold.expansion_preload.clear();
    cold.enter_expansion_map("isles_village", "")
        .expect("village cold");
    warm.enter_expansion_map("isles_village", "")
        .expect("village warm");
    assert!(
        warm.expansion_entry_build().is_some(),
        "the warm entry used the prepared build"
    );
    let (ci, cv, ct) = scene_snapshot(&cold);
    let (wi, wv, wt) = scene_snapshot(&warm);
    assert!(ci == wi, "the field images differ");
    assert!(cv == wv, "the scene VRAM differs");
    assert!(ct == wt, "the scene meshes differ");
    walk(&mut cold);
    walk(&mut warm);
    assert!(
        cold.world.save_full() == warm.world.save_full(),
        "the worlds part after the same walk"
    );
    let a = &cold.world.actors[0].move_state;
    let b = &warm.world.actors[0].move_state;
    assert_eq!(
        (a.world_x, a.world_y, a.world_z),
        (b.world_x, b.world_y, b.world_z)
    );
    // Re-entering a map the cache holds is the same entry again.
    cold.enter_expansion_map("isles_village", "")
        .expect("village again");
    let (ri, rv, rt) = scene_snapshot(&cold);
    assert!(
        ri == ci && rv == cv && rt == ct,
        "the cached re-entry differs"
    );
}

#[test]
fn an_entry_asks_for_its_exits_and_the_cache_stays_bounded() {
    let pack = sample_pack();
    let Some(mut host) = host(&pack) else {
        return;
    };
    host.set_expansion_preload(true);
    let mut ids: Vec<String> = pack.maps.keys().cloned().collect();
    ids.sort();
    for id in &ids {
        host.enter_expansion_map(id, "").expect("enter");
        let mut asked: Vec<String> = host
            .expansion_preload
            .pending_maps()
            .iter()
            .chain(host.expansion_preload.ready_maps().iter())
            .map(|s| s.to_string())
            .collect();
        asked.sort();
        for next in connected_maps(&pack.maps[id]) {
            assert!(
                asked.contains(&next),
                "{id}: exit map {next} neither preparing nor ready"
            );
        }
        settle(&mut host);
        let ready = host.expansion_preload.ready_maps().len();
        assert!(ready <= PREPARED_MAP_CAPACITY);
        assert!(ready == 1 || host.expansion_preload.approx_bytes() <= PREPARED_MAP_BUDGET);
    }
}

/// A hot reload - the same pack activated again as a new value - keeps the
/// maps it prepared; a version that changes one map's definition drops that
/// map and keeps the rest, and the map built again plays as one built cold.
#[test]
fn a_reload_keeps_the_maps_it_left_unchanged() {
    let pack = sample_pack();
    let Some(mut host) = host(&pack) else {
        return;
    };
    host.enter_expansion_map("genesis_1f", "")
        .expect("enter 1f");
    host.enter_expansion_map("genesis_2f", "")
        .expect("enter 2f");
    let cold = scene_snapshot(&host);
    // The same pack again.
    let same = Arc::new((*pack).clone());
    host.activate_expansion_pack(same.clone())
        .expect("reactivates");
    host.enter_expansion_map("genesis_2f", "")
        .expect("re-enter");
    let mut ready = host.expansion_preload.ready_maps();
    ready.sort();
    assert_eq!(ready, ["genesis_1f", "genesis_2f"]);
    assert!(scene_snapshot(&host) == cold, "the kept map differs");
    // 1f edited: it goes, 2f stays.
    let mut edited = (*same).clone();
    edited
        .maps
        .get_mut("genesis_1f")
        .expect("1f")
        .name
        .push_str(" (edited)");
    host.activate_expansion_pack(Arc::new(edited))
        .expect("the edit activates");
    host.enter_expansion_map("genesis_2f", "")
        .expect("enter 2f");
    assert_eq!(host.expansion_preload.ready_maps(), ["genesis_2f"]);
}

#[test]
fn time_sample_pack_map_entries() {
    let pack = sample_pack();
    let Some(mut host) = host(&pack) else {
        return;
    };
    let mut ids: Vec<String> = pack.maps.keys().cloned().collect();
    ids.sort();
    for id in &ids {
        host.expansion_preload.clear();
        let t = Instant::now();
        host.enter_expansion_map(id, "").expect("enter cold");
        let cold = t.elapsed();
        let bytes = host.expansion_preload.approx_bytes();
        let t = Instant::now();
        host.enter_expansion_map(id, "").expect("enter prepared");
        let warm = t.elapsed();
        eprintln!(
            "{id:18} cold {:7.1} ms  prepared {:6.1} ms  cached {:5.1} MiB",
            cold.as_secs_f64() * 1e3,
            warm.as_secs_f64() * 1e3,
            bytes as f64 / (1024.0 * 1024.0)
        );
    }
}

/// The cold preparation of every sample-pack map step by step (library, runs of
/// terrain tiles, field image, NPCs, resource build), then the entry from the cache: where a
/// map's entry time goes (printed with `--nocapture`; no timing is
/// asserted).
#[test]
fn time_sample_pack_map_phases() {
    let pack = sample_pack();
    let Some(mut host) = host(&pack) else {
        return;
    };
    let index = host.index.clone();
    let mut ids: Vec<String> = pack.maps.keys().cloned().collect();
    ids.sort();
    for id in &ids {
        let mut job = crate::expansion_preload::PrepareJob::new(id);
        let mut phases = Vec::new();
        loop {
            let t = Instant::now();
            let done = job.step(&index, &pack).expect("phase");
            phases.push(t.elapsed().as_secs_f64() * 1e3);
            if done.is_some() {
                break;
            }
        }
        host.expansion_preload.clear();
        host.enter_expansion_map(id, "").expect("enter cold");
        let t = Instant::now();
        host.enter_expansion_map(id, "").expect("enter prepared");
        let warm = t.elapsed().as_secs_f64() * 1e3;
        let steps: Vec<String> = phases.iter().map(|ms| format!("{ms:.1}")).collect();
        eprintln!(
            "{id:18} {:7.1} ms in steps of {} | entry from cache {warm:7.1} ms",
            phases.iter().sum::<f64>(),
            steps.join(" + ")
        );
    }
}

/// The occluders and lifts a host builds from what [`WarmJob`] made ahead are
/// the ones it derives itself, and the job's steps are short enough to run
/// between frames (printed with `--nocapture`; no timing is asserted).
#[test]
fn warmed_static_products_are_the_ones_a_host_builds() {
    use legaia_engine_scene::coplanar_draws::{self, LiftJob};
    use legaia_engine_scene::expansion_map::warm::{WarmJob, static_draws};
    use legaia_engine_scene::field_occlusion::FieldOccluders;
    let pack = sample_pack();
    let Some(host) = host(&pack) else {
        return;
    };
    let index = host.index.clone();
    let mut ids: Vec<String> = pack.maps.keys().cloned().collect();
    ids.sort();
    for id in &ids {
        let p = PreparedMap::prepare(&index, &pack, id).expect("prepare");
        let mut scene =
            legaia_engine_scene::scene::Scene::load(&index, &p.base_name).expect("scene");
        scene.overrides = Some(p.overrides.clone());
        let mut res = (**p.build.as_ref().expect("built")).clone();
        let mut job = WarmJob::new(&index, &scene, res.clone());
        let mut steps = Vec::new();
        loop {
            let at = Instant::now();
            let more = job.step();
            steps.push(at.elapsed().as_secs_f64() * 1e3);
            if !more {
                break;
            }
        }
        let _ = legaia_engine_scene::scene::underlay_field_texture_pool(&index, &mut res.vram);
        let (terrain, placed, _) = static_draws(&index, &scene, &res);
        let draws = coplanar_draws::emission_order(&terrain, &placed);
        let build = || {
            let at = Instant::now();
            let occluders = FieldOccluders::build(&[&terrain, &placed], &res);
            let planes = coplanar_draws::draw_plane_summaries(&draws, &res);
            let kept = LiftJob::new(draws.clone(), &planes).is_none();
            let lifts = coplanar_draws::coplanar_draw_offsets(&draws, &planes);
            (occluders, lifts, kept, at.elapsed().as_secs_f64() * 1e3)
        };
        let warm = build();
        assert!(warm.2, "{id}: the lifts were made ahead");
        // As many builds of nothing as a product is kept for: what the warm build used is let go. The memo
        // is the whole program's, so a test that enters the same map between
        // the two and the build here keeps its lifts: try again.
        let cold = (0..20)
            .map(|_| {
                for _ in 0..legaia_engine_scene::mesh_memo::KEEP_BUILDS {
                    FieldOccluders::build(&[], &res);
                    let planes = coplanar_draws::draw_plane_summaries(&[], &res);
                    coplanar_draws::coplanar_draw_offsets(&[], &planes);
                }
                build()
            })
            .find(|cold| !cold.2)
            .unwrap_or_else(|| panic!("{id}: the lifts are never let go"));
        assert!(warm.0 == cold.0, "{id}: occluders");
        assert!(warm.1 == cold.1, "{id}: lifts");
        let longest = steps.iter().copied().fold(0.0, f64::max);
        eprintln!(
            "{id:18} {} steps, {:6.1} ms, longest {longest:5.1}; host build warm {:6.1}, cold {:6.1} ms",
            steps.len(),
            steps.iter().sum::<f64>(),
            warm.3,
            cold.3
        );
    }
}

/// A map opened again finds itself prepared. After more builds than its
/// products are kept for, the next opening derives them in steps ahead of the
/// entry, once.
#[test]
fn a_map_opened_again_derives_only_what_was_dropped() {
    use legaia_engine_scene::coplanar_draws;
    let pack = sample_pack();
    let Some(mut host) = host(&pack) else {
        return;
    };
    let index = host.index.clone();
    let mut ids: Vec<String> = pack.maps.keys().cloned().collect();
    ids.sort();
    let id = ids[0].as_str();
    let pre = &mut host.expansion_preload;
    let mut steps = |most: usize| {
        (0..most)
            .take_while(|_| pre.step_map(&index, &pack, id))
            .count()
    };
    assert!(steps(100_000) > 1, "the first opening prepares the map");
    for _ in 0..=legaia_engine_scene::mesh_memo::KEEP_BUILDS {
        let planes = std::collections::HashMap::new();
        coplanar_draws::coplanar_draw_offsets(&[], &planes);
    }
    assert!(steps(100_000) > 0, "the dropped products are derived again");
}
