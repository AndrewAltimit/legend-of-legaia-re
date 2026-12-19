//! Retail keeps a Ra-Seru stage (Meta, Terra, Ozma) on its owner's Ra-Seru
//! byte and nowhere else, so the load-time repair that returns a misplaced one
//! (`World::repair_misfiled_equipment`) changes no retail save.
//!
//! Corpus: every catalogued PCSX-Redux state of the library that booted an
//! unpatched disc (its record and bag bytes are the ones a card save copies),
//! and every save on the library's and mednafen's memory cards, modded runs
//! included. Library-gated: skips and passes without one.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use legaia_engine_core::world::World;
use legaia_engine_menus::item_bag::ItemBag;
use legaia_engine_save_state::WorldSaveState;
use legaia_game_tables::equip_stats::EquipStatTable;
use legaia_game_tables::ra_seru::{is_stage, ra_seru_byte, stage_owner, weapon_byte};
use legaia_parity::parallel::{default_jobs, parallel_map};

const RECORDS: u32 = 0x8008_4708;
const RECORD_STRIDE: u32 = 0x414;
const BAG: u32 = 0x8008_5958;
const VAHN_FIST: u8 = 0x1A;

fn find(rel: &str) -> Option<PathBuf> {
    ["", "../", "../../"]
        .iter()
        .map(|p| PathBuf::from(format!("{p}{rel}")))
        .find(|p| p.exists())
}

fn table() -> Option<EquipStatTable> {
    let scus = find("extracted/SCUS_942.54")?;
    if std::env::var_os("LEGAIA_SCUS").is_none() {
        // SAFETY: test setup before any save load.
        unsafe { std::env::set_var("LEGAIA_SCUS", &scus) };
    }
    EquipStatTable::from_scus(&std::fs::read(scus).ok()?)
}

/// The states whose scenario names no patch.
fn retail_states() -> Option<Vec<PathBuf>> {
    let dir = find("saves/library/pcsx-redux")?;
    let manifest =
        psx_ram_image::ScenarioManifest::from_path(find("scripts/scenarios.toml")?).ok()?;
    let mut out = BTreeSet::new();
    for s in manifest.scenarios {
        if s.resident_patch.is_some()
            || s.label.starts_with("delilas_")
            || s.label.starts_with("shiny_")
        {
            continue;
        }
        if let Some(fp) = s.backup_fingerprint {
            let p = dir.join(format!("{fp}.sstate"));
            if p.is_file() {
                out.insert(p);
            }
        }
    }
    Some(out.into_iter().collect())
}

/// What one state showed: the stage on each record's Ra-Seru byte, and whether
/// Vahn Fist was worn or carried.
fn check(path: &Path, table: &EquipStatTable) -> ([u8; 3], bool) {
    let st = psx_pcsx_redux::SaveState::from_path(path).expect("load state");
    let bytes = |at: u32, n: u32| (0..n).map(|i| st.u8_at(at + i)).collect::<Vec<u8>>();
    let mut party = legaia_save::Party::zeroed(3);
    for (ch, m) in party.members.iter_mut().enumerate() {
        m.raw = bytes(RECORDS + RECORD_STRIDE * ch as u32, RECORD_STRIDE);
    }
    let bag = bytes(BAG, 0x200);
    let slots: Vec<(u8, u8)> = bag
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| (c[0], c[1]))
        .collect();

    let mut held = [0u8; 3];
    let mut fist = slots.iter().any(|&(id, n)| id == VAHN_FIST && n > 0);
    for (ch, m) in party.members.iter().enumerate() {
        let worn = m.equipment().slots;
        for (byte, &id) in worn.iter().enumerate() {
            if is_stage(id) {
                assert_eq!(
                    (byte, stage_owner(id)),
                    (ra_seru_byte(ch as u8), Some(ch as u8)),
                    "{}: record {ch} wears {id:#04x} on byte {byte}",
                    path.display()
                );
                held[ch] = id;
            }
        }
        fist |= ch == 0 && worn[weapon_byte(0)] == VAHN_FIST;
    }
    for &(id, n) in &slots {
        assert!(
            !is_stage(id) || n == 0,
            "{}: bag holds {id:#04x}",
            path.display()
        );
    }

    let mut w = World::default();
    w.set_equip_stats(table.clone());
    w.load_party(party.clone());
    w.party.inventory = ItemBag::from_slots(&slots);
    let bag_before = w.party.inventory.slots().to_vec();
    assert_eq!(w.repair_misfiled_equipment(), 0, "{}", path.display());
    for (a, b) in w.party.roster.members.iter().zip(&party.members) {
        assert!(a.raw == b.raw, "{}: a record changed", path.display());
    }
    assert_eq!(w.party.inventory.slots(), bag_before);
    (held, fist)
}

#[test]
fn retail_states_hold_every_stage_at_home_and_load_untouched() {
    let (Some(table), Some(states)) = (table(), retail_states()) else {
        eprintln!("[skip] no save-state library or SCUS");
        return;
    };
    if states.is_empty() {
        eprintln!("[skip] empty save-state library");
        return;
    }
    let seen = parallel_map(&states, default_jobs(), |p| check(p, &table));
    let sets: BTreeSet<[u8; 3]> = seen.iter().map(|s| s.0).collect();
    let fists = seen.iter().filter(|s| s.1).count();
    eprintln!(
        "[ran] {} retail states, {fists} with Vahn Fist; (Meta, Terra, Ozma) sets {sets:02x?}",
        states.len()
    );
    assert!(
        sets.iter().any(|s| s.iter().all(|&id| id != 0)),
        "a full set"
    );
    assert!(fists > 0, "Vahn Fist is an ordinary weapon in retail");
}

/// Every card save loads with its records and bag as written. The records are
/// compared through the loader with and without the repair's work to do: a
/// stage moved onto a weapon byte first does come back.
#[test]
fn card_saves_load_untouched() {
    let Some(table) = table() else {
        eprintln!("[skip] no SCUS");
        return;
    };
    let mut dirs: Vec<PathBuf> = ["cards", "mednafen"]
        .iter()
        .filter_map(|d| find(&format!("saves/library/{d}")))
        .collect();
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join(".mednafen/sav"));
    }
    let mut saves = 0;
    let mut returned = 0;
    for file in dirs
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flatten()
        .flatten()
    {
        let path = file.path();
        if path.extension().is_none_or(|e| e != "mcr") {
            continue;
        }
        let Ok(card) = std::fs::read(&path) else {
            continue;
        };
        for entry in legaia_save::parse_card(&card).unwrap_or_default() {
            let Some(sc) = legaia_save::read_block(&card, entry.block) else {
                continue;
            };
            let Ok(sf) = legaia_save::SaveFile::from_retail_sc_block(sc, 4) else {
                continue;
            };
            let load = |sf: legaia_save::SaveFile| {
                let mut w = World::default();
                w.set_equip_stats(table.clone());
                w.load_full(sf);
                w
            };
            let worn = |w: &World| -> Vec<[u8; 8]> {
                w.party
                    .roster
                    .members
                    .iter()
                    .map(|m| m.equipment().slots)
                    .collect()
            };
            let want: Vec<[u8; 8]> = sf
                .party
                .members
                .iter()
                .map(|m| m.equipment().slots)
                .collect();
            let stage_in_bag = sf
                .ext
                .inventory
                .iter()
                .any(|&(id, n)| is_stage(id) && n > 0);
            assert!(!stage_in_bag, "{}: a stage in the bag", path.display());
            let mut w = load(sf.clone());
            assert_eq!(worn(&w), want, "{}", path.display());
            assert_eq!(w.repair_misfiled_equipment(), 0);
            saves += 1;

            // The same save with Vahn's stage on his weapon byte.
            let mut bad = sf;
            let mut eq = bad.party.members[0].equipment();
            let (weapon, own) = (weapon_byte(0), ra_seru_byte(0));
            let stage = std::mem::take(&mut eq.slots[own]);
            if !is_stage(stage) {
                continue;
            }
            eq.slots[weapon] = stage;
            bad.party.members[0].set_equipment(eq);
            let got = worn(&load(bad))[0];
            assert_eq!((got[own], got[weapon]), (stage, 0), "{}", path.display());
            returned += 1;
        }
    }
    eprintln!("[ran] {saves} card saves untouched; {returned} misplaced stages returned");
}
