//! Disc-gated: the browser's kingdom-scope encounter shuffle, run through the
//! page's own stage driver with the Balanced preset's options (and door
//! shuffles on top), keeps every encounter cell to monsters native to that
//! cell's kingdom on the finished image - so no later stage (the door
//! randomizers, the Fortress encounter fix) re-opens a kingdom boundary the
//! encounter stage closed. The table itself is held to the disc's door graph
//! by `legaia-patcher`'s `encounter_scope_real.rs`.
//!
//! Skips (and passes) when `LEGAIA_DISC_BIN` is unset.

use super::*;
use legaia_disc_patch::disc::DiscPatcher;
use legaia_patcher::encounter::SceneEncounters;
use legaia_patcher::kingdom::KingdomMap;
use std::collections::BTreeMap;

fn block_on<F: std::future::Future>(fut: F) -> F::Output {
    let mut fut = std::pin::pin!(fut);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
            return v;
        }
    }
}

/// Random-formation monster ids per PROT entry, over both MAN carriers.
fn random_ids_by_entry(p: &DiscPatcher) -> BTreeMap<usize, Vec<u8>> {
    let mut out = BTreeMap::new();
    for i in 0..p.entry_count() {
        let Ok(e) = p.read_entry(i) else { continue };
        let mut ids = Vec::new();
        if let Some(s) = SceneEncounters::locate(&e, i) {
            ids.extend(s.random_slot_ids());
        }
        for s in SceneEncounters::locate_streaming_mans(&e, i) {
            ids.extend(s.random_slot_ids());
        }
        if !ids.is_empty() {
            out.insert(i, ids);
        }
    }
    out
}

#[test]
fn balanced_kingdom_scope_keeps_every_cell_in_its_kingdom() {
    let Some(image) = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .filter(|p| !p.is_empty())
        .and_then(|p| std::fs::read(p).ok())
    else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let base = DiscPatcher::open(image.clone()).expect("open");
    let km = KingdomMap::from_cdname(&base.cdname().expect("CDNAME")).expect("overworlds");
    let mut pools: BTreeMap<&'static str, Vec<u8>> = BTreeMap::new();
    for (idx, ids) in random_ids_by_entry(&base) {
        let k = km
            .kingdom_for_extraction_index(idx)
            .unwrap_or_else(|| panic!("encounter entry {idx} has no kingdom"));
        pools.entry(k.as_str()).or_default().extend(ids);
    }

    for (seed, encounters, doors) in [
        ("balanced-1", "shuffle", "none"),
        ("balanced-2", "random", "none"),
        ("12345", "shuffle", "shuffle"),
        ("owner", "random", "random"),
    ] {
        let opts = PatchOptions {
            seed,
            drops: "shuffle",
            encounters,
            encounter_scope: "kingdom",
            solo_strong_encounters: true,
            flee_exp: true,
            chests: "shuffle",
            steals: "shuffle",
            arts: "shuffle",
            equip_bonus: "shuffle",
            equipment_drops: true,
            seru_trade: true,
            enemy_ally: true,
            jewel_fix: true,
            approach_softlock_fix: true,
            fortress_encounter_fix: true,
            conkram_freeze_fix: true,
            delilas_challenge: true,
            custom_items: true,
            starting_level: 5,
            doors,
            door_coupling: "coupled",
            ..Default::default()
        };
        let mut prog = Progress::new(None, PATCH_ROM_STAGES);
        let run = block_on(run_stages(image.clone(), &opts, &mut prog)).expect("patch run");
        let after = random_ids_by_entry(&run.patcher);
        assert!(!after.is_empty(), "{seed}: no encounter tables decoded");
        for (idx, ids) in after {
            let k = km.kingdom_for_extraction_index(idx).unwrap().as_str();
            for id in ids {
                assert!(
                    id == 0 || pools[k].contains(&id),
                    "{seed} ({encounters}, doors {doors}): entry {idx} ({:?}, {k}) seats id {id} from outside its kingdom",
                    km.label_for_extraction_index(idx)
                );
            }
        }
    }
}
