//! Disc-gated census: which scripts write the world-map horizon emitter's
//! three scene words.
//!
//! Op `0x4C` nibble 4, subs `A` / `B` / `C`, write or ramp `_DAT_8007BCD0`,
//! `_DAT_8007BCD4` and `_DAT_8007BCD8` (the arms' delay-slot stores at
//! `0x801E1648`, `0x801E1688`, `0x801E16C8` in `FUN_801DE840`). The field
//! overlay's player frame handler `FUN_801D1344` arms the emitter
//! `FUN_801D7EA0` through `FUN_801D8258` whenever the first or second word is
//! non-zero, so these sites are the only way a scene reaches it. The emitter
//! itself draws only while the SCUS sub-mode register `_DAT_8007BC3C` is `2`
//! (`0x80016750..0x80016764`).
//!
//! Printed with `--nocapture`: one row per site with its six bytes.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` / extracted assets are missing.

use legaia_engine_field::man_field_scripts::partition_record_span;
use legaia_engine_scene::man_census::scene_man_carriers;
use legaia_engine_scene::scene::{ProtIndex, Scene};
use legaia_scene_formats::field_disasm::LinearWalker;
use std::collections::BTreeMap;
use std::path::PathBuf;

fn extracted_dir() -> Option<PathBuf> {
    for c in ["extracted", "../extracted", "../../extracted"] {
        let d = PathBuf::from(c);
        if d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists() {
            return Some(d);
        }
    }
    None
}

/// `(scene, carrier entry, partition, record, pc) -> the op's six bytes`.
type Sites = BTreeMap<(String, u32, usize, usize, usize), Vec<u8>>;

fn census() -> Option<Sites> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return None;
    }
    let extracted = extracted_dir().or_else(|| {
        eprintln!("[skip] extracted/ missing - run `legaia-extract` first");
        None
    })?;
    let index = ProtIndex::open_extracted(&extracted).expect("open ProtIndex");
    let mut out = Sites::new();
    for name in index.cdname_scene_names() {
        let Ok(scene) = Scene::load(&index, &name) else {
            continue;
        };
        for carrier in scene_man_carriers(&index, &scene) {
            let man = &carrier.payload;
            let Ok(man_file) = legaia_scene_formats::man_section::parse(man) else {
                continue;
            };
            for partition in 0..man_file.partitions.len() {
                for record in 0..man_file.partitions[partition].len() {
                    let Some((start, pc0, len)) =
                        partition_record_span(&man_file, man, partition, record)
                    else {
                        continue;
                    };
                    let body = &man[start..start + len];
                    for insn in LinearWalker::new(body, pc0).flatten() {
                        if insn.opcode != 0x4C {
                            continue;
                        }
                        let hs = if insn.extended.is_some() { 2 } else { 1 };
                        let Some(&sub) = body.get(insn.pc + hs) else {
                            continue;
                        };
                        if !matches!(sub, 0x4A..=0x4C) {
                            continue;
                        }
                        let bytes = body[insn.pc..(insn.pc + 6 + hs - 1).min(body.len())].to_vec();
                        out.insert(
                            (name.clone(), carrier.entry_idx, partition, record, insn.pc),
                            bytes,
                        );
                    }
                }
            }
        }
    }
    Some(out)
}

#[test]
fn horizon_gate_word_writers_or_skip() {
    let Some(sites) = census() else {
        return;
    };
    for ((scene, entry, p, r, pc), bytes) in &sites {
        let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02X}")).collect();
        println!(
            "{scene:<10} entry {entry:>4} P{p}[{r:>2}] +{pc:04X}  {}",
            hex.join(" ")
        );
    }
    println!("sites: {}", sites.len());
    let scenes: std::collections::BTreeSet<&str> = sites.keys().map(|k| k.0.as_str()).collect();
    assert_eq!(
        scenes.into_iter().collect::<Vec<_>>(),
        ["ropeway", "rugi", "uru"],
        "the scenes that arm the emitter"
    );
}
