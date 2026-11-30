//! Disc-gated: no shipped field script leaves the CD-XA drive word parked
//! by a seek-ahead when it departs the scene.
//!
//! The scene-transition actor's state 0 (`FUN_80021934`, `0x80021990`) reads
//! the drive word `_DAT_8007BC20` and holds the departure while it is
//! non-zero (`beq v1,zero` at `0x800219AC`). A one-shot (`FUN_8003D53C`)
//! raises it to `2` (`0x8003D65C`) and the stop `FUN_8003EE00` clears it at
//! the clip's end (`0x8003EE2C`); the seek-ahead's `FUN_8003EAE4` raises it to
//! `1` (`0x8003EB78`) and installs no callback, so only the next clip start
//! (`0x8003D5D8`), the clip stop `FUN_8003ED04` (`0x8003ED28`) or a mode init
//! (`0x8001DD9C`) clears it. A script that sought ahead and then left the
//! scene without starting its clip would hold the departure for good, on
//! retail and on the port, which wires the word in as
//! `World::field_xa_busy`.
//!
//! This walks every CDNAME scene's MAN records (the census tools' clean-resync
//! linear walk) and follows each seek-ahead (`36` with a zero selector) to
//! the next op `0x36` one-shot, scene change or warp in its record: each must
//! reach its clip first. Structural assertions only; no Sony bytes printed.
//!
//! Skip-passes without `LEGAIA_DISC_BIN` / `extracted/`.

use std::path::PathBuf;

use legaia_engine_field::man_field_scripts::{CLEAN_RESYNC_INSNS, partition_record_span};
use legaia_engine_scene::man_census::scene_man_carriers;
use legaia_engine_scene::scene::{ProtIndex, Scene};
use legaia_scene_formats::field_disasm::{InsnInfo, LinearWalker};

fn extracted_dir() -> Option<PathBuf> {
    for c in ["extracted", "../extracted", "../../extracted"] {
        let d = PathBuf::from(c);
        if d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists() {
            return Some(d);
        }
    }
    None
}

/// What follows a seek-ahead in its record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum After {
    /// A one-shot starts: the word goes to `2`, then `0` at the clip's end.
    Clip,
    /// A scene change or warp comes first: the departure would wait.
    Departure,
    /// The record's walk ends with the word parked.
    End,
}

#[test]
fn every_seek_ahead_reaches_its_clip_before_a_departure() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing");
        return;
    };
    let index = ProtIndex::open_extracted(&extracted).expect("open ProtIndex");
    let names = index.cdname_scene_names();
    let mut seeks = Vec::new();
    for name in &names {
        let Ok(scene) = Scene::load(&index, name) else {
            continue;
        };
        for carrier in scene_man_carriers(&index, &scene) {
            let man = &carrier.payload;
            let Ok(man_file) = legaia_scene_formats::man_section::parse(man) else {
                continue;
            };
            for partition in 0..3 {
                let count = (*man_file
                    .header
                    .partition_counts
                    .get(partition)
                    .unwrap_or(&0))
                .max(0) as usize;
                for record in 0..count {
                    let Some((start, pc0, len)) =
                        partition_record_span(&man_file, man, partition, record)
                    else {
                        continue;
                    };
                    let body = &man[start..start + len];
                    let mut ok_run = CLEAN_RESYNC_INSNS;
                    let mut open: Vec<usize> = Vec::new();
                    let mut close = |open: &mut Vec<usize>, how: After| {
                        for pc in open.drain(..) {
                            seeks.push((name.clone(), partition, record, pc, how));
                        }
                    };
                    for insn in LinearWalker::new(body, pc0) {
                        let Ok(insn) = insn else {
                            ok_run = 0;
                            continue;
                        };
                        let clean = ok_run >= CLEAN_RESYNC_INSNS;
                        ok_run += 1;
                        if !clean {
                            continue;
                        }
                        match insn.info {
                            InsnInfo::SceneFade { word0: 0, .. } => open.push(insn.pc),
                            InsnInfo::SceneFade { word0, .. } if word0 & 0x8000 == 0 => {
                                close(&mut open, After::Clip)
                            }
                            InsnInfo::SceneChange { .. }
                            | InsnInfo::WarpOrInteract { is_warp: true, .. } => {
                                close(&mut open, After::Departure)
                            }
                            _ => {}
                        }
                    }
                    close(&mut open, After::End);
                }
            }
        }
    }
    let count = |how: After| seeks.iter().filter(|s| s.4 == how).count();
    eprintln!(
        "[ok] seek-ahead census: {} seeks; {} reach a clip, {} a departure, {} the record's end",
        seeks.len(),
        count(After::Clip),
        count(After::Departure),
        count(After::End)
    );
    for s in seeks.iter().filter(|s| s.4 != After::Clip) {
        eprintln!("  {} P{}[{}] @0x{:X}: {:?}", s.0, s.1, s.2, s.3, s.4);
    }
    assert!(!seeks.is_empty(), "the census found no seek-ahead");
    assert_eq!(
        count(After::Departure),
        0,
        "a seek-ahead leaves the scene with the drive word parked"
    );
}
