//! `asset seru-side-effect` / `asset formation-census`: the Seru-magic
//! side-effect table out of PROT 0898, and the disc-wide formation census that
//! tells which fights each monster is met in.

use std::path::Path;

use anyhow::Result;
use legaia_disc_audit::formation_census::FormationCensus;
use legaia_game_tables::seru_side_effect::{
    SIDE_EFFECT_BANDS, SIDE_EFFECT_TABLE_FILE_OFFSET, SeruSideEffectTable, SideEffectKind,
};

const ELEMENT_NAMES: [&str; 8] = [
    "earth", "water", "fire", "wind", "thunder", "light", "dark", "neutral",
];

pub(crate) fn seru_side_effect_cmd(input: &Path, json: bool) -> Result<()> {
    let bytes = crate::cli_io::read_input(input)?;
    let Some(table) = SeruSideEffectTable::parse(&bytes) else {
        anyhow::bail!(
            "no side-effect table at the pinned offset {:#x} in {} ({} bytes) - is this the \
             raw PROT 0898 battle-action overlay entry?",
            SIDE_EFFECT_TABLE_FILE_OFFSET,
            input.display(),
            bytes.len(),
        );
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&table)?);
        return Ok(());
    }
    println!(
        "Seru-magic side-effect table @ file {:#x} (runtime VA 0x801F6870); \
         amount = percent shaved per hit (light row: cure class); band = (level - 3) >> 1",
        SIDE_EFFECT_TABLE_FILE_OFFSET
    );
    println!(
        "{:<8} {:<6} {:>10} {:>10} {:>10} {:>10}",
        "element", "kind", "lv 3-4", "lv 5-6", "lv 7-8", "lv 9"
    );
    for (e, row) in table.rows().iter().enumerate() {
        let kind = SideEffectKind::for_element(e as u8);
        let mut line = format!("{:<8} {:<6}", ELEMENT_NAMES[e], kind.label());
        for rec in row.iter().take(SIDE_EFFECT_BANDS) {
            line.push_str(&format!(" {:>3} @{:08x}", rec.amount, rec.banner_va));
        }
        println!("{line}");
    }
    Ok(())
}

/// `formation-census --flagged-rows`: every formation row whose scripted-fight
/// header byte is non-zero, keyed by entry and row index. With `random`
/// (`--random-rows`), every row a rate-`> 0` region can roll instead; with
/// `all` (`--all-rows`), every row.
pub(crate) fn formation_rows_cmd(input: &Path, random: bool, all: bool) -> Result<()> {
    use legaia_scene_formats::man_section;
    let mut paths: Vec<_> = std::fs::read_dir(input)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    paths.sort();
    println!("entry  man row  header    ids");
    for p in &paths {
        let Ok(bytes) = std::fs::read(p) else {
            continue;
        };
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned());
        for (m, man) in legaia_disc_audit::formation_census::scene_mans(&bytes)
            .iter()
            .enumerate()
        {
            let Ok(file) = man_section::parse(man) else {
                continue;
            };
            let Some(body) = file.encounter_section_body(man) else {
                continue;
            };
            let Ok(sec) = man_section::parse_encounter_section(body) else {
                continue;
            };
            let mut rollable = vec![false; sec.formation_count as usize];
            for r in man_section::region_records(body, &sec).flatten() {
                if r.rate_increment == 0 {
                    continue;
                }
                let base = r.formation_range_base as usize;
                for slot in rollable
                    .iter_mut()
                    .skip(base)
                    .take(r.formation_range_count as usize)
                {
                    *slot = true;
                }
            }
            for (i, f) in man_section::formation_records(body, &sec).enumerate() {
                let Some(f) = f else { continue };
                let keep = if all {
                    true
                } else if random {
                    rollable.get(i).copied().unwrap_or(false)
                } else {
                    f.header_bytes[0] != 0
                };
                if f.monster_count == 0 || !keep {
                    continue;
                }
                let n = usize::from(f.monster_count.min(4));
                println!(
                    "{:<24} {m:>2} {i:>3}  {:02X} {:02X} {:02X}  {:?}",
                    name.as_deref().unwrap_or("?"),
                    f.header_bytes[0],
                    f.header_bytes[1],
                    f.header_bytes[2],
                    &f.monster_ids[..n]
                );
            }
        }
    }
    Ok(())
}

pub(crate) fn formation_census_cmd(input: &Path, json: bool) -> Result<()> {
    let census = if input.is_dir() {
        let mut paths: Vec<_> = std::fs::read_dir(input)?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .collect();
        paths.sort();
        let entries: Vec<(usize, Vec<u8>)> = paths
            .iter()
            .enumerate()
            .filter_map(|(i, p)| std::fs::read(p).ok().map(|b| (i, b)))
            .collect();
        FormationCensus::from_entries(entries.iter().map(|(i, b)| (*i, b.as_slice())))
    } else {
        let mut archive = legaia_prot::archive::Archive::open(input)?;
        let metas = archive.entries.clone();
        let mut entries: Vec<(usize, Vec<u8>)> = Vec::with_capacity(metas.len());
        let mut buf = Vec::new();
        for (i, meta) in metas.iter().enumerate() {
            buf.clear();
            if archive.read_entry(meta, &mut buf).is_ok() {
                entries.push((i, buf.clone()));
            }
        }
        FormationCensus::from_entries(entries.iter().map(|(i, b)| (*i, b.as_slice())))
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&census)?);
        return Ok(());
    }
    println!(
        "formation census: {} MAN encounter sections, {} rows; per monster id: rows with a \
         non-zero header (scripted), zero header (clear), region-rollable (random)",
        census.scenes, census.rows
    );
    println!("  id scripted  clear  random  met as    side-effects the loader boost blocks");
    for (id, rows) in &census.monsters {
        let met = match (rows.met_scripted(), rows.met_unflagged()) {
            (true, true) => "both",
            (true, false) => "scripted",
            (false, true) => "unflagged",
            (false, false) => "-",
        };
        let blocked: Vec<&str> = if rows.met_scripted() {
            // Without the record we can only say which stats the scripted
            // profile boosts; the per-record verdict is `asset monster-archive`'s.
            vec!["DEF", "ATK", "INT"]
        } else {
            vec![]
        };
        println!(
            "{:>4} {:>8} {:>6} {:>7}  {:<9} {}",
            id,
            rows.flagged,
            rows.clear,
            rows.random,
            met,
            blocked.join("/")
        );
    }
    Ok(())
}
