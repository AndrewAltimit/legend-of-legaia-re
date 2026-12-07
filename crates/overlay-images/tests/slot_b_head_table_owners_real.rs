//! Disc-gated: which routine owns each jump table in a slot-B image's head.
//!
//! A band image (PROT `0903..=0966`, all linked at `0x801F69D8`) may open on
//! jump tables instead of code. The owner of a table is the routine that
//! forms its address - `lui 0x801F` then `addiu` (or `lw`) with the table's
//! low half - and bounds its index with `sltiu`. That instruction pair is the
//! authority; the nearest function start above a table's words is not.
//!
//! Every table found that way is classified by what PROT 0898's three entry
//! tables say about the routine that holds it:
//!
//! - `Stager`: the routine is the image's `0x801F6734` row.
//! - `Tick`: the routine is the one the `0x801CF4EC` (summon) or `0x801CF56C`
//!   (capture) arm calls directly.
//! - `Trampoline`: that arm's routine is a capture-class trampoline (an
//!   88..204-byte selector that `jal`s a body per action id), and the table
//!   is its own.
//! - `Body`: the routine is a tick body one of those trampolines `jal`s.
//!
//! An entry may sit up to eight words above its routine's prologue (PROT 0946
//! and 0953 enter at `0x801F69FC`, prologue `0x801F6A0C`), and one stager
//! (PROT 0949's) is frameless, so the owner is the nearest known entry at or
//! below the table's reference, not only a frame-matched start.
//!
//! Skips (and passes) without `LEGAIA_DISC_BIN` / `extracted/`.

use legaia_overlay_images::slot_b_module::{
    SLOT_B_LINK_BASE, SLOT_B_PROT_FIRST, SLOT_B_PROT_LAST, framed_functions,
};
use std::path::PathBuf;

/// PROT 0898's link base, from `FUN_801F1ED4` at file `+0x236BC`.
const BASE_0898: u32 = 0x801F_1ED4 - 0x236BC;
const STAGER_TABLE: u32 = 0x801F_6734;
const SUMMON_TICK_TABLE: u32 = 0x801C_F4EC;
const CAPTURE_TICK_TABLE: u32 = 0x801C_F56C;
/// The largest trampoline in the band (`docs/subsystems/cast-module.md`).
const TRAMPOLINE_MAX_BYTES: usize = 204;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owner {
    Stager,
    Tick,
    Trampoline,
    Body,
}
use Owner::*;

/// `(PROT entry, table VA, sltiu bound, owning routine's entry VA, owner)`,
/// in image order then table order.
const TABLES: [(u32, u32, u16, u32, Owner); 51] = [
    (906, 0x801F_69D8, 7, 0x801F_7740, Stager),
    (909, 0x801F_69D8, 7, 0x801F_7AF4, Stager),
    (910, 0x801F_69D8, 5, 0x801F_89D4, Stager),
    (913, 0x801F_69D8, 6, 0x801F_864C, Stager),
    (914, 0x801F_69D8, 6, 0x801F_7A80, Stager),
    (916, 0x801F_69D8, 8, 0x801F_88F8, Stager),
    (917, 0x801F_69D8, 5, 0x801F_82D8, Stager),
    (917, 0x801F_69F0, 8, 0x801F_82D8, Stager),
    (917, 0x801F_6A10, 8, 0x801F_82D8, Stager),
    (918, 0x801F_69D8, 166, 0x801F_6C70, Tick),
    (921, 0x801F_69D8, 12, 0x801F_6A08, Tick),
    (922, 0x801F_69D8, 25, 0x801F_6A3C, Tick),
    (925, 0x801F_69D8, 10, 0x801F_6A00, Tick),
    (928, 0x801F_69D8, 7, 0x801F_8E68, Stager),
    (929, 0x801F_69D8, 9, 0x801F_8C30, Stager),
    (930, 0x801F_69D8, 31, 0x801F_6A74, Tick),
    (930, 0x801F_6A58, 7, 0x801F_7EA4, Stager),
    (931, 0x801F_69D8, 32, 0x801F_6A58, Tick),
    (932, 0x801F_69D8, 23, 0x801F_6A34, Tick),
    (933, 0x801F_69D8, 22, 0x801F_6A30, Tick),
    (934, 0x801F_69D8, 26, 0x801F_6A40, Tick),
    (938, 0x801F_69D8, 5, 0x801F_69EC, Body),
    (940, 0x801F_69D8, 8, 0x801F_7240, Body),
    (941, 0x801F_69D8, 5, 0x801F_6A04, Body),
    (941, 0x801F_69F0, 5, 0x801F_7DB0, Stager),
    (942, 0x801F_69D8, 7, 0x801F_69F4, Body),
    (943, 0x801F_69D8, 5, 0x801F_6A04, Body),
    (943, 0x801F_69F0, 5, 0x801F_6EF4, Body),
    (944, 0x801F_69D8, 6, 0x801F_6A04, Body),
    (944, 0x801F_69F0, 5, 0x801F_7470, Body),
    (945, 0x801F_69D8, 8, 0x801F_6EDC, Body),
    (946, 0x801F_69D8, 9, 0x801F_69FC, Tick),
    (947, 0x801F_69D8, 6, 0x801F_69F0, Tick),
    (948, 0x801F_69D8, 6, 0x801F_69F0, Tick),
    (949, 0x801F_69D8, 6, 0x801F_6A10, Tick),
    (949, 0x801F_69F0, 8, 0x801F_75BC, Stager),
    (950, 0x801F_69D8, 14, 0x801F_6A24, Body),
    (950, 0x801F_6A10, 5, 0x801F_79F8, Body),
    (951, 0x801F_69D8, 12, 0x801F_6A20, Body),
    (951, 0x801F_6A08, 6, 0x801F_77E8, Body),
    (952, 0x801F_69D8, 5, 0x801F_6A0C, Body),
    (952, 0x801F_69F0, 7, 0x801F_7118, Body),
    (953, 0x801F_69D8, 9, 0x801F_69FC, Tick),
    (954, 0x801F_69D8, 16, 0x801F_6A58, Tick),
    (954, 0x801F_6A18, 16, 0x801F_6A58, Tick),
    (955, 0x801F_69D8, 20, 0x801F_92A4, Trampoline),
    (958, 0x801F_69D8, 256, 0x801F_6DD8, Body),
    (959, 0x801F_69D8, 6, 0x801F_8250, Stager),
    (963, 0x801F_69D8, 18, 0x801F_6A20, Body),
    (966, 0x801F_69D8, 29, 0x801F_6A74, Tick),
    (966, 0x801F_6A50, 9, 0x801F_8D64, Stager),
];

fn extracted_dir() -> Option<PathBuf> {
    std::env::var_os("LEGAIA_DISC_BIN")?;
    for base in ["extracted", "../../extracted"] {
        let p = PathBuf::from(base);
        if p.join("PROT.DAT").is_file() {
            return Some(p);
        }
    }
    None
}

fn read_entry(archive: &mut legaia_prot::archive::Archive, idx: u32) -> Vec<u8> {
    let entry = archive.entries[idx as usize].clone();
    let mut bytes = Vec::new();
    archive
        .read_entry(&entry, &mut bytes)
        .unwrap_or_else(|e| panic!("read PROT {idx}: {e:#}"));
    bytes
}

fn word(bytes: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap())
}

fn jal_target(w: u32) -> Option<u32> {
    (w >> 26 == 3).then_some(0x8000_0000 | ((w & 0x03FF_FFFF) << 2))
}

#[test]
fn every_head_table_is_owned_by_the_routine_that_forms_its_address() {
    let Some(dir) = extracted_dir() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ missing");
        return;
    };
    let mut archive =
        legaia_prot::archive::Archive::open(&dir.join("PROT.DAT")).expect("open PROT.DAT");
    let o898 = read_entry(&mut archive, 898);
    let w898 = |va: u32| word(&o898, (va - BASE_0898) as usize);
    // First `jal` of a tick-table arm: the routine the dispatcher calls.
    let arm_call = |table: u32, row: u32| {
        let arm = w898(table + 4 * row);
        (0..12).find_map(|k| jal_target(w898(arm + 4 * k)))
    };

    let mut found = Vec::new();
    for idx in SLOT_B_PROT_FIRST..=SLOT_B_PROT_LAST {
        let b = read_entry(&mut archive, idx);
        let fns = framed_functions(&b);
        let Some(first) = fns.first() else { continue };
        let row = idx - SLOT_B_PROT_FIRST;
        let stager = w898(STAGER_TABLE + 4 * row);
        let tick = if row < 0x20 {
            arm_call(SUMMON_TICK_TABLE, row)
        } else {
            arm_call(CAPTURE_TICK_TABLE, row - 0x20)
        };
        let va_of = |off: usize| SLOT_B_LINK_BASE + off as u32;
        let fn_at = |va: u32| {
            fns.iter()
                .find(|f| va_of(f.start) <= va && va < va_of(f.end))
        };
        // The tick arm's routine, and the in-image bodies it `jal`s when it
        // is a trampoline.
        let tick_fn = tick.and_then(|t| {
            fns.iter()
                .find(|f| va_of(f.start) >= t && va_of(f.start) - t <= 32)
        });
        let bodies: Vec<u32> = match tick_fn {
            Some(f) if row >= 0x20 && f.end - f.start <= TRAMPOLINE_MAX_BYTES => (f.start..f.end)
                .step_by(4)
                .filter_map(|o| jal_target(word(&b, o)))
                .filter(|&t| t >= SLOT_B_LINK_BASE && t < va_of(b.len()))
                .collect(),
            _ => Vec::new(),
        };
        let mut entries: Vec<u32> = fns.iter().map(|f| va_of(f.start)).collect();
        entries.push(stager);
        entries.extend(tick);
        entries.extend(&bodies);

        // The head: the leading run of in-image words (stacked tables may be
        // separated by one zero word) below the first frame-matched prologue.
        let mut head_words = 0;
        for k in 0..first.start / 4 {
            let w = word(&b, 4 * k);
            if w == 0 {
                continue;
            }
            if w & 3 != 0 || w < SLOT_B_LINK_BASE || w >= va_of(b.len()) {
                break;
            }
            head_words = k + 1;
        }
        if head_words == 0 {
            continue;
        }
        // The layout parser reads the same head, the zero word between
        // stacked tables included.
        assert_eq!(
            legaia_overlay_images::slot_b_module::parse(&b).head_table,
            Some(0..4 * head_words),
            "PROT {idx}: the parser's head table"
        );
        let head_end = va_of(4 * head_words);
        let mut tables = Vec::new();
        for k in (0..b.len() - 3).step_by(4) {
            let w = word(&b, k);
            let (op, rs, imm) = (w >> 26, (w >> 21) & 31, w & 0xFFFF);
            let target = 0x801F_0000 + imm;
            if !matches!(op, 0x09 | 0x23) || target < SLOT_B_LINK_BASE || target >= head_end {
                continue;
            }
            let lui = (1..=8)
                .filter(|j| k >= 4 * j)
                .map(|j| word(&b, k - 4 * j))
                .any(|p| p >> 26 == 0x0F && p & 0xFFFF == 0x801F && (p >> 16) & 31 == rs);
            if !lui {
                continue;
            }
            let va = va_of(k);
            let bound = (1..=13)
                .filter(|j| k >= 4 * j)
                .map(|j| word(&b, k - 4 * j))
                .find(|p| p >> 26 == 0x0B)
                .map(|p| (p & 0xFFFF) as u16)
                .expect("a head table's switch bounds its index with sltiu");
            // The owner's entry: the nearest known entry at or below the
            // reference, lifted to an entry up to eight words above it.
            let base = *entries.iter().filter(|&&e| e <= va).max().unwrap();
            let entry = [stager]
                .into_iter()
                .chain(tick)
                .chain(bodies.iter().copied())
                .find(|&e| e <= base && base - e <= 32)
                .unwrap_or(base);
            let owner = if entry == stager {
                Stager
            } else if Some(entry) == tick {
                if bodies.is_empty() { Tick } else { Trampoline }
            } else if bodies.contains(&entry) {
                Body
            } else {
                panic!("PROT {idx}: table 0x{target:08X} owned by unnamed 0x{entry:08X}");
            };
            assert!(
                fn_at(va).is_none_or(|f| va_of(f.start) >= entry),
                "PROT {idx}: owner 0x{entry:08X} is not the frame holding 0x{va:08X}"
            );
            tables.push((idx, target, bound, entry, owner));
        }
        tables.sort_by_key(|t| t.1);
        found.extend(tables);
    }

    for kind in [Stager, Tick, Trampoline, Body] {
        let n = found.iter().filter(|t| t.4 == kind).count();
        let first = found
            .iter()
            .filter(|t| t.1 == SLOT_B_LINK_BASE && t.4 == kind)
            .count();
        eprintln!("[head-owners] {kind:?}: {n} tables, {first} at the base");
    }
    assert_eq!(found, TABLES);
    let images: std::collections::BTreeSet<u32> = found.iter().map(|t| t.0).collect();
    assert_eq!(images.len(), 39, "images that open on a head table");
}
