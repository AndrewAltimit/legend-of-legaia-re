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

/// Scenes the door walk in [`door_graph_kingdoms`] never walks *through*.
///
/// - `dream` is Noa's Dreams: it hands the player back to whichever inn she
///   slept in, so its `0x3F` doors name towns in all three kingdoms and would
///   make every one of them two steps from every overworld.
///
/// The overworlds and the late-story returns are not walked through either:
/// they are the walk's seeds, and the Drake overworld's door into `jou` /
/// `edteien` must not carry Drake past them.
const DOOR_WALK_STOPS: &[&str] = &["dream"];

/// Encounter-bearing scenes no `0x3F` door leads into, each held to the scene
/// whose kingdom it shares instead: `rikuroa2` is the streaming-chunk variant
/// of Mt. Rikuroa (same block family, same four monsters), and `edbalden` is an
/// ending beat entered by script whose one door leads on to `edbylon`.
const NO_DOOR_IN: &[(&str, &str)] = &[("rikuroa2", "rikuroa"), ("edbalden", "edbylon")];

/// An independent derivation of every scene's kingdom from the disc's own door
/// graph: a breadth-first walk of every scene MAN's `0x3F` scene-change doors,
/// seeded at the three overworlds (their own kingdom) and at the named
/// late-story returns (Karisto), never stepping onto an overworld, a return or
/// a [`DOOR_WALK_STOPS`] scene. Each scene takes the kingdom of the nearest
/// seed; a tie goes to the earlier kingdom.
fn door_graph_kingdoms(patcher: &DiscPatcher, km: &KingdomMap) -> BTreeMap<String, Kingdom> {
    use std::collections::{BTreeSet, VecDeque};
    let mut edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for i in 0..patcher.entry_count() {
        let Some(label) = km.label_for_extraction_index(i) else {
            continue;
        };
        let Some(doors) = patcher
            .read_entry(i)
            .ok()
            .and_then(|e| SceneDoors::locate(&e, i))
        else {
            continue;
        };
        let out = edges.entry(label.to_string()).or_default();
        for site in doors.sites {
            out.insert(site.name);
        }
    }
    let mut seeds: Vec<(&str, Kingdom)> = ["map01", "map02", "map03"]
        .into_iter()
        .map(|ow| (ow, Kingdom::for_overworld(ow).unwrap()))
        .collect();
    seeds.extend(LATE_STORY_RETURNS.iter().map(|&l| (l, Kingdom::Karisto)));
    let is_stop = |name: &str| {
        Kingdom::for_overworld(name).is_some()
            || LATE_STORY_RETURNS.contains(&name)
            || DOOR_WALK_STOPS.contains(&name)
    };
    let mut best: BTreeMap<String, (usize, Kingdom)> = BTreeMap::new();
    for (seed, kingdom) in seeds {
        let mut seen = BTreeSet::new();
        let mut queue = VecDeque::from([(seed.to_string(), 0usize)]);
        while let Some((scene, dist)) = queue.pop_front() {
            if !seen.insert(scene.clone()) {
                continue;
            }
            let e = best.entry(scene.clone()).or_insert((dist, kingdom));
            if (dist, kingdom) < *e {
                *e = (dist, kingdom);
            }
            for next in edges.get(&scene).into_iter().flatten() {
                if !is_stop(next) {
                    queue.push_back((next.clone(), dist + 1));
                }
            }
        }
    }
    let mut out: BTreeMap<String, Kingdom> = best.into_iter().map(|(s, (_, k))| (s, k)).collect();
    for (scene, sibling) in NO_DOOR_IN {
        assert!(
            !out.contains_key(*scene),
            "{scene} is now reachable by a door; drop it from NO_DOOR_IN"
        );
        let k = *out
            .get(*sibling)
            .unwrap_or_else(|| panic!("{sibling} unreached"));
        out.insert(scene.to_string(), k);
    }
    out
}

/// The kingdom table against an independent derivation from the disc's own
/// door graph ([`door_graph_kingdoms`]): every scene that carries a random
/// encounter is tagged, and with the kingdom its nearest overworld (or named
/// late-story return) reaches it from. The walk covers the scenes no overworld
/// door touches directly - Jeremi's tower, past Conkram, Jette's Fortress, the
/// Sol Tower floors - which is where a mis-filed scene leaks monsters across a
/// boundary: past Conkram filed with Sebucus put Kemaro Lv2 and Slippery (past
/// Conkram's monsters; Kemaro Lv2 also roams Jette's Fortress) into every
/// Sebucus area.
#[test]
fn kingdom_table_matches_door_graph() {
    let Some(original) = load_disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let patcher = DiscPatcher::open(original).expect("open");
    let map = patcher.cdname().expect("disc carries CDNAME.TXT");
    let km = KingdomMap::from_cdname(&map).expect("overworlds present");
    let derived = door_graph_kingdoms(&patcher, &km);
    assert!(
        derived.len() > 60,
        "too few scenes reached by the door walk"
    );

    // Every derived scene the table names agrees; the table may not name a
    // scene the walk reaches unless it has no encounters to pool.
    for (scene, kingdom) in &derived {
        if let Some(tagged) = kingdom_for_label(scene) {
            assert_eq!(
                tagged,
                *kingdom,
                "{scene}: the door graph reaches it from {}",
                kingdom.as_str()
            );
        }
    }
    // Every encounter-bearing scene is tagged, and reached by the walk.
    let mut checked = std::collections::BTreeSet::new();
    for idx in scene_indices(&patcher) {
        let label = km
            .label_for_extraction_index(idx)
            .unwrap_or_else(|| panic!("encounter scene {idx} has no CDNAME label"));
        let tagged = kingdom_for_label(label)
            .unwrap_or_else(|| panic!("encounter scene {idx} ({label}) has no kingdom"));
        let walked = derived
            .get(label)
            .unwrap_or_else(|| panic!("encounter scene {label} unreached by any door"));
        assert_eq!(tagged, *walked, "{label}");
        checked.insert(label);
    }
    assert!(checked.len() > 50, "too few encounter scenes checked");

    // The user-visible cases, by name.
    for (scene, kingdom) in [
        ("rikuroa", Kingdom::Drake),
        ("geremi", Kingdom::Sebucus),
        ("tower", Kingdom::Sebucus),
        ("conc", Kingdom::Karisto),
        ("deroa", Kingdom::Karisto),
        ("chitei2", Kingdom::Karisto),
    ] {
        assert_eq!(derived.get(scene), Some(&kingdom), "{scene}");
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

/// Each monster's **home kingdoms**: every kingdom whose retail random
/// encounters seat it, with each scene's kingdom taken from the door-graph
/// derivation, not from the table under test. A monster can have several
/// (Aluru is native to Dohati's Castle and to the Sol Tower).
fn home_kingdoms(
    patcher: &DiscPatcher,
    km: &KingdomMap,
    derived: &BTreeMap<String, Kingdom>,
) -> BTreeMap<u8, std::collections::BTreeSet<Kingdom>> {
    let mut home: BTreeMap<u8, std::collections::BTreeSet<Kingdom>> = BTreeMap::new();
    for idx in scene_indices(patcher) {
        let k = derived_kingdom(km, derived, idx);
        for id in scene_random_ids(patcher, idx) {
            home.entry(id).or_default().insert(k);
        }
    }
    home
}

/// The door-graph kingdom of PROT extraction entry `idx`.
fn derived_kingdom(km: &KingdomMap, derived: &BTreeMap<String, Kingdom>, idx: usize) -> Kingdom {
    let label = km
        .label_for_extraction_index(idx)
        .unwrap_or_else(|| panic!("entry {idx} has no CDNAME label"));
    *derived
        .get(label)
        .unwrap_or_else(|| panic!("{label} unreached by the door walk"))
}

/// Under `kingdom` scope, through the CLI's call (solo-strong on), every
/// encounter cell on the patched disc seats only monsters at home in that
/// cell's kingdom - for many seeds, both modes. Both the cell's kingdom and the
/// monsters' homes come from the door graph, so a mis-filed scene in the table
/// fails here on its own. And the reported symptom by
/// name: no Sebucus area seats a monster at home only in Karisto, past
/// Conkram's Kemaro Lv2 and Slippery among them.
#[test]
fn kingdom_scope_cells_draw_only_home_monsters_many_seeds() {
    let Some(original) = load_disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let base = DiscPatcher::open(original.clone()).expect("open");
    let map = base.cdname().expect("CDNAME");
    let km = KingdomMap::from_cdname(&map).expect("overworlds");
    let derived = door_graph_kingdoms(&base, &km);
    let home = home_kingdoms(&base, &km, &derived);
    let indices = scene_indices(&base);

    // Past Conkram's monsters are at home only in Karisto (non-vacuous guard
    // for the reported leak).
    let conc_ids: Vec<u8> = indices
        .iter()
        .copied()
        .filter(|&i| km.label_for_extraction_index(i) == Some("conc"))
        .flat_map(|i| scene_random_ids(&base, i))
        .collect();
    assert!(!conc_ids.is_empty(), "past Conkram carries encounters");
    for id in &conc_ids {
        assert!(
            !home[id].contains(&Kingdom::Sebucus),
            "id {id} of past Conkram is also native to Sebucus"
        );
    }

    let solo = Some(apply::SoloStrongConfig::default());
    let mut cells = 0usize;
    for mode in [DropMode::Random, DropMode::Shuffle] {
        for seed in [1u64, 2, 3, 0x05EB_0C05, 0x00C0_4C4A, 12345, SEED, u64::MAX] {
            let mut patcher = DiscPatcher::open(original.clone()).expect("open");
            apply::randomize_encounters_full(
                &mut patcher,
                seed,
                mode,
                EncounterScope::Kingdom,
                &[],
                solo,
            )
            .expect("kingdom randomize");
            for &idx in &indices {
                let k = derived_kingdom(&km, &derived, idx);
                let label = km.label_for_extraction_index(idx).unwrap_or("?");
                for id in scene_random_ids(&patcher, idx) {
                    if id == 0 {
                        continue; // a slot the solo-strong pass emptied
                    }
                    cells += 1;
                    let at_home = home.get(&id).is_some_and(|h| h.contains(&k));
                    assert!(
                        at_home,
                        "{mode:?} seed {seed:#x}: {label} ({}) seats id {id}, at home in {:?}",
                        k.as_str(),
                        home.get(&id)
                    );
                }
            }
        }
    }
    assert!(cells > 1000, "too few cells checked ({cells})");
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
