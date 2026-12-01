//! Disc-gated end-to-end tests for the **scoped** encounter randomizer
//! (`--encounter-scope kingdom|world`). These exercise the two new behaviours
//! the user asked for, on a scratch copy of the real disc:
//!
//! - **`world`** ("across regions"): late-game monsters can appear at the start
//!   - a Karisto/Sebucus monster shows up in a Drake scene.
//! - **`kingdom`** ("within a region"): monsters are reshuffled across a whole
//!   kingdom (Drake / Sebucus / Karisto) but never cross a kingdom boundary.
//!
//! Each check re-decodes the patched scene MANs straight off the patched image,
//! so it validates the full decompress → mutate → recompress → write-back chain,
//! plus the kingdom table resolved through the disc's own `CDNAME.TXT`. All
//! tests skip + pass without `LEGAIA_DISC_BIN`.

use std::collections::BTreeMap;

use legaia_disc_patch::disc::DiscPatcher;
use legaia_patcher::apply::{self, EncounterScope};
use legaia_patcher::door::SceneDoors;
use legaia_patcher::encounter::SceneEncounters;
use legaia_patcher::kingdom::{Kingdom, KingdomMap, LATE_STORY_RETURNS, kingdom_for_label};
use legaia_prot::cdname::{self, RAW_TOC_INDEX_OFFSET};
use legaia_randomizer::drops::DropMode;
use psx_iso::iso9660::find_file_in_image;
use psx_iso::raw::{SECTOR_SIZE, USER_DATA_OFFSET, USER_DATA_SIZE};

const SEED: u64 = 0x0BAD_F00D_DEAD_BEEF;

fn load_disc() -> Option<Vec<u8>> {
    let p = std::path::PathBuf::from(std::env::var_os("LEGAIA_DISC_BIN")?);
    p.is_file().then(|| std::fs::read(&p).ok()).flatten()
}

/// Every PROT entry index that carries a decodable encounter section, over
/// **both** MAN carriers.
///
/// A bundle-only sweep here would make every pool and multiset below a claim
/// about a subset of the scenes the randomizer actually rewrites: the
/// v12-family dungeons carry their MAN as a streaming chunk, so ids donated
/// into or out of them would read as ids appearing from nowhere / vanishing.
///
/// Only entries with at least one **random** formation count: a table of
/// scripted fights alone (the fishing pond's `other1`) never enters a pool.
fn scene_indices(patcher: &DiscPatcher) -> Vec<usize> {
    (0..patcher.entry_count())
        .filter(|&i| {
            patcher.read_entry(i).ok().is_some_and(|e| {
                SceneEncounters::locate(&e, i).is_some_and(|s| s.random_slot_count() > 0)
                    || SceneEncounters::locate_streaming_mans(&e, i)
                        .iter()
                        .any(|s| s.random_slot_count() > 0)
            })
        })
        .collect()
}

/// Every MAN carrier in one PROT entry: the bundle MAN first (when present),
/// then each streaming-chunk MAN, in the same order both before and after a
/// patch so the two can be zipped.
fn carriers(patcher: &DiscPatcher, idx: usize) -> Vec<SceneEncounters> {
    let Ok(entry) = patcher.read_entry(idx) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(s) = SceneEncounters::locate(&entry, idx) {
        out.push(s);
    }
    out.extend(SceneEncounters::locate_streaming_mans(&entry, idx));
    out
}

/// The monster ids currently in a scene's **random** formations (boss/scripted
/// rows excluded), read live off `patcher`, across both MAN carriers of the
/// entry. Both carriers of one entry share a kingdom, so the entry index stays
/// the right key for the scoped pools.
fn scene_random_ids(patcher: &DiscPatcher, idx: usize) -> Vec<u8> {
    let Ok(entry) = patcher.read_entry(idx) else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    if let Some(s) = SceneEncounters::locate(&entry, idx) {
        ids.extend(s.random_slot_ids());
    }
    for s in SceneEncounters::locate_streaming_mans(&entry, idx) {
        ids.extend(s.random_slot_ids());
    }
    ids
}

/// Build the per-kingdom original random-encounter pools (the union of every
/// member scene's random ids) from an unpatched disc.
fn kingdom_pools(patcher: &DiscPatcher, km: &KingdomMap) -> BTreeMap<&'static str, Vec<u8>> {
    let mut pools: BTreeMap<&'static str, Vec<u8>> = BTreeMap::new();
    for idx in scene_indices(patcher) {
        let k = km
            .kingdom_for_extraction_index(idx)
            .unwrap_or_else(|| panic!("encounter scene {idx} has no kingdom"))
            .as_str();
        let pool = pools.entry(k).or_default();
        for id in scene_random_ids(patcher, idx) {
            if !pool.contains(&id) {
                pool.push(id);
            }
        }
    }
    for p in pools.values_mut() {
        p.sort_unstable();
    }
    pools
}

/// The kingdom table against the disc's own overworld doors: every scene a
/// kingdom overworld's `0x3F` door leads to is tagged with the **earliest**
/// overworld that reaches it (the kingdom the player first walks into it
/// from), apart from the named late-story returns to Drake ground. Every scene
/// that carries a random encounter is tagged at all (an untagged one would fall
/// back to its own monsters silently).
#[test]
fn kingdom_table_matches_overworld_doors() {
    let Some(original) = load_disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let patcher = DiscPatcher::open(original).expect("open");
    let map = patcher.cdname().expect("disc carries CDNAME.TXT");
    let km = KingdomMap::from_cdname(&map).expect("overworlds present");

    // Earliest overworld whose doors lead to each scene.
    let mut earliest: BTreeMap<String, Kingdom> = BTreeMap::new();
    for overworld in ["map01", "map02", "map03"] {
        let hub = Kingdom::for_overworld(overworld).unwrap();
        let (raw, _) = cdname::block_range_for_name(&map, overworld).expect("overworld block");
        let first = (raw - RAW_TOC_INDEX_OFFSET) as usize;
        let doors = (first..first + 4)
            .find_map(|i| SceneDoors::locate(&patcher.read_entry(i).ok()?, i))
            .unwrap_or_else(|| panic!("{overworld} MAN"));
        for site in &doors.sites {
            if Kingdom::for_overworld(&site.name).is_some() {
                continue;
            }
            let e = earliest.entry(site.name.clone()).or_insert(hub);
            *e = (*e).min(hub);
        }
    }
    assert!(earliest.len() > 30, "too few overworld doors decoded");
    for (scene, hub) in &earliest {
        let tagged = kingdom_for_label(scene).unwrap_or_else(|| panic!("{scene} untagged"));
        if LATE_STORY_RETURNS.contains(&scene.as_str()) {
            assert!(tagged > *hub, "{scene} is listed as a late-story return");
            continue;
        }
        assert_eq!(
            tagged,
            *hub,
            "{scene}: the earliest overworld door into it is {}'s",
            hub.as_str()
        );
    }
    // The user-visible case: Mt. Rikuroa is a Drake dungeon.
    assert_eq!(earliest.get("rikuroa"), Some(&Kingdom::Drake));

    // Every encounter-bearing scene is tagged, and all three kingdoms host
    // random encounters (non-vacuous).
    for idx in scene_indices(&patcher) {
        assert!(
            km.kingdom_for_extraction_index(idx).is_some(),
            "encounter scene {idx} ({:?}) has no kingdom",
            km.label_for_extraction_index(idx)
        );
    }
    let pools = kingdom_pools(&patcher, &km);
    for k in Kingdom::all() {
        let n = pools.get(k.as_str()).map(Vec::len).unwrap_or(0);
        assert!(
            n > 0,
            "kingdom {} has no random-encounter monsters",
            k.as_str()
        );
    }
}

/// The reported defect, end to end through the same call the CLI makes
/// (`randomize_encounters_full`, solo-strong on by default): under `kingdom`
/// scope, every area draws only from its own kingdom's native pool, so no
/// scene ever gains a monster native only to a **later** kingdom. Mt. Rikuroa
/// drew Nova / Nova Lv2 / High Gomboo from the Sebucus pool when the partition
/// was keyed on CDNAME block order. Prints each area's kingdom and pool.
#[test]
fn kingdom_scope_never_draws_from_a_later_kingdom() {
    let Some(original) = load_disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let base = DiscPatcher::open(original.clone()).expect("open");
    let map = base.cdname().expect("CDNAME");
    let km = KingdomMap::from_cdname(&map).expect("overworlds");
    let pools = kingdom_pools(&base, &km);

    // The earliest kingdom each monster is native to.
    let mut first_kingdom: BTreeMap<u8, Kingdom> = BTreeMap::new();
    for idx in scene_indices(&base) {
        let k = km.kingdom_for_extraction_index(idx).unwrap();
        for id in scene_random_ids(&base, idx) {
            let e = first_kingdom.entry(id).or_insert(k);
            *e = (*e).min(k);
        }
    }
    for k in Kingdom::all() {
        let labels: std::collections::BTreeSet<&str> = scene_indices(&base)
            .into_iter()
            .filter(|&i| km.kingdom_for_extraction_index(i) == Some(k))
            .filter_map(|i| km.label_for_extraction_index(i))
            .collect();
        eprintln!(
            "{}: scenes {:?}\n  pool {:?}",
            k.as_str(),
            labels,
            pools.get(k.as_str())
        );
    }
    let rikuroa: Vec<usize> = scene_indices(&base)
        .into_iter()
        .filter(|&i| km.label_for_extraction_index(i) == Some("rikuroa"))
        .collect();
    assert!(!rikuroa.is_empty(), "rikuroa carries encounters");

    let solo = Some(apply::SoloStrongConfig::default());
    for mode in [DropMode::Random, DropMode::Shuffle] {
        for seed in [SEED, 12345] {
            let mut patcher = DiscPatcher::open(original.clone()).expect("open");
            let report = apply::randomize_encounters_full(
                &mut patcher,
                seed,
                mode,
                EncounterScope::Kingdom,
                &[],
                solo,
            )
            .expect("kingdom randomize");
            assert!(report.scenes_changed > 0, "{mode:?} rewrote nothing");
            for idx in scene_indices(&base) {
                let k = km.kingdom_for_extraction_index(idx).unwrap();
                let kpool = &pools[k.as_str()];
                for id in scene_random_ids(&patcher, idx) {
                    if id == 0 {
                        continue; // a slot the solo-strong pass emptied
                    }
                    assert!(
                        kpool.contains(&id),
                        "{mode:?} seed {seed}: scene {idx} ({:?}, {}) drew id {id} from outside its kingdom",
                        km.label_for_extraction_index(idx),
                        k.as_str()
                    );
                    assert!(
                        first_kingdom[&id] <= k,
                        "{mode:?} seed {seed}: scene {idx} drew id {id}, native to a later kingdom",
                    );
                }
            }
            // Mt. Rikuroa keeps to Drake monsters.
            for &idx in &rikuroa {
                for id in scene_random_ids(&patcher, idx) {
                    assert!(
                        id == 0 || first_kingdom[&id] == Kingdom::Drake,
                        "{mode:?} seed {seed}: Mt. Rikuroa drew non-Drake id {id}"
                    );
                }
            }
        }
    }

    // Determinism: a fixed seed reproduces the image.
    let run = || {
        let mut p = DiscPatcher::open(original.clone()).expect("open");
        apply::randomize_encounters_full(
            &mut p,
            SEED,
            DropMode::Random,
            EncounterScope::Kingdom,
            &[],
            solo,
        )
        .expect("kingdom randomize");
        p.into_image()
    };
    assert!(run() == run(), "kingdom scope must be deterministic");
}

#[test]
fn world_random_mixes_monsters_across_kingdoms() {
    let Some(original) = load_disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let base = DiscPatcher::open(original.clone()).expect("open");
    let map = base.cdname().expect("CDNAME");
    let km = KingdomMap::from_cdname(&map).expect("anchors");
    let pools = kingdom_pools(&base, &km);
    let drake_orig: Vec<u8> = pools.get("drake").cloned().unwrap_or_default();
    let world_pool: Vec<u8> = {
        let mut v: Vec<u8> = pools.values().flatten().copied().collect();
        v.sort_unstable();
        v.dedup();
        v
    };
    // Monsters that do NOT belong to Drake originally - the "late-game" set.
    let foreign: Vec<u8> = world_pool
        .iter()
        .copied()
        .filter(|id| !drake_orig.contains(id))
        .collect();
    assert!(!foreign.is_empty(), "expected non-Drake monsters to exist");

    let mut patcher = DiscPatcher::open(original).expect("open");
    let report = apply::randomize_encounters_scoped(
        &mut patcher,
        SEED,
        DropMode::Random,
        EncounterScope::World,
        &[],
    )
    .expect("world random");
    assert!(report.scenes_changed > 0, "world random rewrote nothing");

    // Every reassigned id is somewhere in the world pool (it stays a real,
    // loadable monster), and at least one Drake scene now hosts a foreign
    // (non-Drake) monster - the user's "late-game monster at the start".
    let mut saw_foreign_in_drake = false;
    for idx in scene_indices(&base) {
        if report.skipped.contains(&idx) {
            continue;
        }
        let after = scene_random_ids(&patcher, idx);
        for &id in &after {
            assert!(
                world_pool.contains(&id),
                "scene {idx} id {id} outside world pool"
            );
        }
        if km.kingdom_for_extraction_index(idx) == Some(Kingdom::Drake)
            && after.iter().any(|id| foreign.contains(id))
        {
            saw_foreign_in_drake = true;
        }
    }
    assert!(
        saw_foreign_in_drake,
        "world scope must let a non-Drake monster appear in a Drake scene"
    );
    eprintln!(
        "world random: {} scenes rewritten, {} ids changed",
        report.scenes_changed, report.ids_changed
    );
}

#[test]
fn kingdom_random_confines_monsters_to_their_kingdom() {
    let Some(original) = load_disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let base = DiscPatcher::open(original.clone()).expect("open");
    let map = base.cdname().expect("CDNAME");
    let km = KingdomMap::from_cdname(&map).expect("anchors");
    let pools = kingdom_pools(&base, &km);

    let mut patcher = DiscPatcher::open(original).expect("open");
    let report = apply::randomize_encounters_scoped(
        &mut patcher,
        SEED,
        DropMode::Random,
        EncounterScope::Kingdom,
        &[],
    )
    .expect("kingdom random");
    assert!(report.scenes_changed > 0, "kingdom random rewrote nothing");

    // Confinement: every reassigned id belongs to that scene's kingdom pool, so
    // no monster ever crosses a kingdom boundary. Non-vacuous: at least one
    // scene gains an id it did not originally host but its kingdom does (proving
    // the pool really is kingdom-wide, not scene-local).
    let mut widened = false;
    for idx in scene_indices(&base) {
        if report.skipped.contains(&idx) {
            continue;
        }
        let kpool = pools
            .get(km.kingdom_for_extraction_index(idx).unwrap().as_str())
            .expect("kingdom pool");
        let orig_scene = scene_random_ids(&base, idx);
        let after = scene_random_ids(&patcher, idx);
        for &id in &after {
            assert!(
                kpool.contains(&id),
                "scene {idx} id {id} leaked outside its kingdom pool"
            );
        }
        if after.iter().any(|id| !orig_scene.contains(id)) {
            widened = true;
        }
    }
    assert!(
        widened,
        "kingdom scope should draw from a pool wider than a single scene"
    );
    eprintln!(
        "kingdom random: {} scenes rewritten, {} ids changed",
        report.scenes_changed, report.ids_changed
    );
}

#[test]
fn world_shuffle_preserves_global_multiset_and_bosses() {
    let Some(original) = load_disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let base = DiscPatcher::open(original.clone()).expect("open");
    let indices = scene_indices(&base);

    // Global multiset of random-encounter ids, before.
    let before: Vec<u8> = {
        let mut v: Vec<u8> = indices
            .iter()
            .flat_map(|&i| scene_random_ids(&base, i))
            .collect();
        v.sort_unstable();
        v
    };

    let mut patcher = DiscPatcher::open(original.clone()).expect("open");
    let report = apply::randomize_encounters_scoped(
        &mut patcher,
        SEED,
        DropMode::Shuffle,
        EncounterScope::World,
        &[],
    )
    .expect("world shuffle");
    assert!(report.scenes_changed > 0, "world shuffle rewrote nothing");

    // The global multiset is conserved (same monsters, redistributed), and at
    // least one scene actually moved monsters in from elsewhere.
    let after: Vec<u8> = {
        let mut v: Vec<u8> = indices
            .iter()
            .flat_map(|&i| scene_random_ids(&patcher, i))
            .collect();
        v.sort_unstable();
        v
    };
    assert_eq!(
        before, after,
        "world shuffle must conserve the global id multiset"
    );

    // Scripted/boss formations are byte-identical (never shuffled).
    let mut scripted_checked = 0usize;
    for &idx in &indices {
        // Carrier-by-carrier: an entry can hold a bundle MAN, one or more
        // streaming-chunk MANs, or only the latter - `locate` alone would
        // panic on a v12-family dungeon.
        let (before_carriers, after_carriers) = (carriers(&base, idx), carriers(&patcher, idx));
        assert_eq!(
            before_carriers.len(),
            after_carriers.len(),
            "scene {idx} gained or lost a MAN carrier"
        );
        for (o, a) in before_carriers.iter().zip(&after_carriers) {
            for i in 0..o.formation_count() {
                if o.is_random_formation(i) {
                    continue;
                }
                assert_eq!(
                    o.formation_ids(i),
                    a.formation_ids(i),
                    "scene {idx} scripted formation {i} changed"
                );
                scripted_checked += 1;
            }
        }
    }
    assert!(
        scripted_checked > 0,
        "no scripted formations checked (vacuous)"
    );

    // One patched scene's first PROT sector stays EDC/ECC-valid.
    let changed = indices
        .iter()
        .copied()
        .find(|i| !report.skipped.contains(i))
        .unwrap();
    let img = patcher.image();
    let (prot_lba, psize) = find_file_in_image(img, "PROT.DAT").unwrap();
    // Recover the entry's start LBA from a fresh parse of the TOC - patches are
    // same-size, so the LBA is unchanged from the original.
    let psectors = (psize as usize).div_ceil(USER_DATA_SIZE);
    let mut payload = Vec::with_capacity(psectors * USER_DATA_SIZE);
    for i in 0..psectors {
        let b = (prot_lba as usize + i) * SECTOR_SIZE + USER_DATA_OFFSET;
        payload.extend_from_slice(&img[b..b + USER_DATA_SIZE]);
    }
    payload.truncate(psize as usize);
    let archive = legaia_prot::archive::Archive::from_bytes(payload).unwrap();
    let disc_sector = prot_lba as usize + archive.entries[changed].start_lba as usize;
    let sb = disc_sector * SECTOR_SIZE;
    assert!(
        psx_iso::write::mode2_form1_sector_is_valid(&img[sb..sb + SECTOR_SIZE]),
        "patched scene {changed} first sector must be EDC/ECC-valid"
    );

    // Determinism: same seed -> byte-identical patched image.
    let mut p2 = DiscPatcher::open(original).expect("open");
    apply::randomize_encounters_scoped(
        &mut p2,
        SEED,
        DropMode::Shuffle,
        EncounterScope::World,
        &[],
    )
    .expect("world shuffle 2");
    assert!(
        p2.image() == patcher.image(),
        "world shuffle must be deterministic"
    );
    eprintln!("world shuffle: {} scenes rewritten", report.scenes_changed);
}

#[test]
fn kingdom_shuffle_preserves_per_kingdom_multiset() {
    let Some(original) = load_disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let base = DiscPatcher::open(original.clone()).expect("open");
    let map = base.cdname().expect("CDNAME");
    let km = KingdomMap::from_cdname(&map).expect("anchors");
    let indices = scene_indices(&base);

    // Per-kingdom multiset of random ids, before.
    let multiset = |patcher: &DiscPatcher| -> BTreeMap<&'static str, Vec<u8>> {
        let mut m: BTreeMap<&'static str, Vec<u8>> = BTreeMap::new();
        for &idx in &indices {
            let k = km.kingdom_for_extraction_index(idx).unwrap().as_str();
            m.entry(k)
                .or_default()
                .extend(scene_random_ids(patcher, idx));
        }
        for v in m.values_mut() {
            v.sort_unstable();
        }
        m
    };
    let before = multiset(&base);

    let mut patcher = DiscPatcher::open(original).expect("open");
    let report = apply::randomize_encounters_scoped(
        &mut patcher,
        SEED,
        DropMode::Shuffle,
        EncounterScope::Kingdom,
        &[],
    )
    .expect("kingdom shuffle");
    assert!(report.scenes_changed > 0, "kingdom shuffle rewrote nothing");

    let after = multiset(&patcher);
    // Each kingdom keeps its own monster multiset (nothing crosses a boundary),
    // and the global multiset is therefore also conserved.
    for k in Kingdom::all() {
        assert_eq!(
            before.get(k.as_str()),
            after.get(k.as_str()),
            "kingdom {} multiset changed under a within-kingdom shuffle",
            k.as_str()
        );
    }
    eprintln!(
        "kingdom shuffle: {} scenes rewritten",
        report.scenes_changed
    );
}
