//! Disc-gated: every pack slot more than one placed object morphs.
//!
//! Retail stages each bound actor's op-`0x4B` lanes onto that actor's own
//! draw (`FUN_8001ADA4` hands `FUN_8001C604` the drawn actor at
//! `0x8001B448`). The port's draws of one pack slot share one mesh, which
//! carries the first armed owner's lanes; an object whose own lanes part
//! from that owner's draws its own mesh (`World::object_morph_splits`).
//!
//! The sweep enters every CDNAME field scene under a cold bank and the
//! late milestone, ticks each for ten seconds, and lists every slot with
//! more than one armed owner and whether any of them drew its own mesh.
//! `LEGAIA_MORPH_CENSUS_LOG=<path>` writes the table.
//!
//! Skips without `LEGAIA_DISC_BIN` / `extracted/` (disc-gated convention).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use legaia_engine_core::world::MorphOwner;
use legaia_engine_scene::scene::is_world_map_scene;
use legaia_engine_scene_host::scene_host::SceneHost;
use legaia_engine_vm::move_buffer::STATUS_FLAG_ENVELOPE_ACTIVE;

const ANCHOR_FLAGS: &str = include_str!("fixtures/spine_anchor_flags.txt");
const LATE_STATE: &str = "rogue_tower";

fn extracted_dir() -> Option<PathBuf> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return None;
    }
    for c in ["extracted", "../extracted", "../../extracted"] {
        let d = PathBuf::from(c);
        if d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists() {
            return Some(d);
        }
    }
    eprintln!("[skip] extracted/ missing");
    None
}

fn late_flags() -> Vec<u16> {
    ANCHOR_FLAGS
        .lines()
        .find_map(|line| {
            let mut it = line.split_whitespace();
            (it.next()? == LATE_STATE).then(|| {
                it.nth(1)
                    .unwrap_or("")
                    .split(',')
                    .filter_map(|f| f.parse().ok())
                    .collect()
            })
        })
        .unwrap_or_default()
}

/// Per `(scene, slot)`: the armed owners seen and the owners that drew a
/// mesh of their own.
type Census = BTreeMap<(String, usize), (BTreeSet<u16>, BTreeSet<u16>)>;

fn sweep(host: &mut SceneHost, scene: &str, flags: &[u16], census: &mut Census) {
    host.world
        .flags
        .system_flags
        .iter_mut()
        .for_each(|b| *b = 0);
    for &f in flags {
        host.world.system_flag_set(f);
    }
    if host.enter_field_scene(scene, 0).is_err() {
        return;
    }
    for _ in 0..600 {
        if host.tick().is_err() {
            return;
        }
        if host.scene.as_ref().map(|s| s.name.as_str()) != Some(scene) {
            return;
        }
        let w = &host.world;
        if w.npcs.morphs.is_empty() {
            return;
        }
        let mut by_slot: BTreeMap<usize, BTreeSet<u16>> = BTreeMap::new();
        for (&record, slots) in &w.npcs.object_pack_slots {
            let armed = w
                .npcs
                .morphs
                .get(&MorphOwner::Object(record))
                .is_some_and(|st| {
                    st.flags & STATUS_FLAG_ENVELOPE_ACTIVE != 0 && st.keyframe_count > 0
                });
            if armed {
                for &s in slots {
                    by_slot.entry(s).or_default().insert(record);
                }
            }
        }
        let splits = w.object_morph_splits();
        for (slot, owners) in by_slot.into_iter().filter(|(_, o)| o.len() > 1) {
            let e = census.entry((scene.to_string(), slot)).or_default();
            e.0.extend(owners);
            e.1.extend(splits.iter().filter(|s| s.1 == slot).map(|s| s.0));
        }
    }
}

#[test]
fn shared_morph_slots_draw_each_owner_or_skip() {
    let Some(root) = extracted_dir() else { return };
    let cdname = legaia_prot::cdname::parse(&root.join("CDNAME.TXT")).expect("parse cdname");
    let mut scenes: Vec<String> = cdname.values().cloned().collect();
    scenes.sort();
    scenes.dedup();
    let mut host = SceneHost::open_extracted(&root).expect("host");
    let mut census = Census::new();
    let late = late_flags();
    for scene in scenes.iter().filter(|s| !is_world_map_scene(s)) {
        sweep(&mut host, scene, &[], &mut census);
        sweep(&mut host, scene, &late, &mut census);
    }
    let mut table = String::from("scene\tslot\towners\town_mesh\n");
    for ((scene, slot), (owners, split)) in &census {
        table.push_str(&format!("{scene}\t{slot}\t{owners:?}\t{split:?}\n"));
    }
    eprint!("{table}");
    if let Ok(p) = std::env::var("LEGAIA_MORPH_CENSUS_LOG") {
        std::fs::write(p, &table).expect("write census");
    }
    // jou's mound by the save statue: objects 0 and 11 on slot 1, on
    // envelopes of different rates, so object 11 draws its own mesh.
    let jou = census
        .get(&("jou".to_string(), 1))
        .expect("jou slot 1 has two owners");
    assert_eq!(jou.0, BTreeSet::from([0, 11]));
    assert!(jou.1.contains(&11), "object 11 draws its own envelope");
    assert!(
        !jou.1.contains(&0),
        "the slot's own owner keeps the shared mesh"
    );
}
