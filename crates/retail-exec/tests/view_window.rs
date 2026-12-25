//! The field's visible-tile crop off the disc: the decoration pass
//! `FUN_801F7088` (PROT 0900) run whole over random maps, focus words,
//! visible-tile windows and walk-region boxes, its per-cell draws (the
//! dispatcher `FUN_80043390`) and its ground emitter (`FUN_801F6D48` or
//! `FUN_801F69EC` on `_DAT_8007BB4C`) answered by hooks that log the cell and
//! the arguments. Held against `view_cells` and `ViewCells::decoration_visible`:
//! every cell drawn, in walk order; the emitter picked, its first cell, its
//! sub-tile origin and the clamped window it reads; and the scratchpad bytes
//! the pass restores on its way out.

use crate::common::{Rng, disc, scus_cpu};
use legaia_engine_field::camera::FieldCullView;
use legaia_engine_scene::field_view_window::{GroundEmitter, ViewCells, view_cells};
use legaia_render_kernels::gte::GteMat3;
use psx_retail_exec::{A0, A1, A2, A3, Stop};
use std::cell::RefCell;
use std::rc::Rc;

const PASS: u32 = 0x801F_7088;
const DISPATCH: u32 = 0x8004_3390;
const GROUND: u32 = 0x801F_6D48;
const GROUND_ALT: u32 = 0x801F_69EC;
const SLOT_B_BASE: u32 = 0x801F_69D8;
const MAP_PTR: u32 = 0x1F80_03EC;
const WINDOW: u32 = 0x1F80_03E8;
const REGION: u32 = 0x1F80_0384;
const FIRST: u32 = 0x1F80_02BC;
const FOCUS_X: u32 = 0x8008_9118;
const FOCUS_Z: u32 = 0x8008_9120;
const ALT_EMITTER: u32 = 0x8007_BB4C;
const MODEL_BIAS: u32 = 0x8007_B6F8;
const MODELS: u32 = 0x8007_C018;
const MAP: u32 = 0x8012_0000;
const DUMMY_MODEL: u32 = 0x8013_0000;

#[derive(Debug, Default)]
struct Log {
    drawn: Vec<(i32, i32)>,
    /// `(alt emitter, a0..a3, window bytes at the call)`.
    ground: Vec<(bool, [i32; 4], [i8; 4])>,
}

#[test]
fn the_visible_tile_crop_matches_the_pass() {
    differential!(prot(900, PASS));
    let (Some(mut cpu), Some(disc)) = (scus_cpu(), disc()) else {
        return;
    };
    cpu.mem
        .load(SLOT_B_BASE, &disc.read_entry(900).expect("PROT 0900"));
    cpu.mem.wr32(0x8007_B81C, 0x8007_0A2C);
    cpu.mem.wr32(0x8007_B7F8, 0x8007_122C);
    cpu.mem.wr32(MAP_PTR, MAP);
    cpu.mem.wr32(MODEL_BIAS, 0);
    for k in 0..0x400 {
        cpu.mem.wr32(MODELS + 4 * k, DUMMY_MODEL);
    }
    cpu.mem.load(DUMMY_MODEL, &[0; 0x40]);
    let log = Rc::new(RefCell::new(Log::default()));
    {
        let log = log.clone();
        cpu.hook(DISPATCH, move |r, m| {
            // The loop's column and row counters sit in s2 / s3; the walk's
            // origin is the scratchpad pair the prologue left.
            let col = m.rd32(FIRST) as i32 + r.r[18] as i32;
            let row = m.rd32(FIRST + 4) as i32 + r.r[19] as i32;
            log.borrow_mut().drawn.push((col, row));
        });
    }
    for (va, alt) in [(GROUND, false), (GROUND_ALT, true)] {
        let log = log.clone();
        cpu.hook(va, move |r, m| {
            let w: [i8; 4] = std::array::from_fn(|k| m.rd8(WINDOW + k as u32) as i8);
            let args = [A0, A1, A2, A3].map(|i| r.r[i] as i32);
            log.borrow_mut().ground.push((alt, args, w));
        });
    }
    let mut rng = Rng(0x5649_4557);
    let (mut drawn, mut clamped, mut alt_runs) = (0usize, 0usize, 0usize);
    for round in 0..1500 {
        // A map: records with their placed flag and cull radius, a grid
        // with the `0x2000` decoration bit on some cells.
        let mut map = vec![0u8; 0x10000];
        for b in map.iter_mut() {
            *b = rng.next() as u8;
        }
        let deco_odds = 2 + rng.below(4);
        for cell in 0..0x4000usize {
            let at = 0x8000 + 2 * cell;
            let mut w = u16::from_le_bytes([map[at], map[at + 1]]) & !0x2000;
            if rng.below(deco_odds) == 0 {
                w |= 0x2000;
            }
            map[at..at + 2].copy_from_slice(&w.to_le_bytes());
        }
        for rec in 0..0x200usize {
            map[rec * 0x20 + 0x1E] = rng.below(4) as u8;
            // The model index stays inside the table the test seeds.
            map[rec * 0x20 + 0x11] = 0;
            map[rec * 0x20 + 0x10] &= 0x3F;
        }
        cpu.mem.load(MAP, &map);

        let region = {
            let x0 = rng.below(0x60) as u8;
            let z0 = rng.below(0x60) as u8;
            let mut r = [
                x0,
                z0,
                x0 + 4 + rng.below(0x1C) as u8,
                z0 + 4 + rng.below(0x1C) as u8,
            ];
            // A walk region running to the map's far edge, as most scenes'
            // do: the row ceiling `R3 + 1` clamps to `0x7E`
            // (`0x801F73C4..0x801F73D0`).
            if rng.below(4) == 0 {
                r[3] = 0x7E + rng.below(2) as u8;
            }
            // A region whose first row sits at the map's far edge: the row
            // floor `R1 + 2` clamps to `0x7E` (`0x801F7374..0x801F7384`), and
            // the walk's first rows fall under `R1 - 1` (`0x801F7528`).
            if rng.below(8) == 0 {
                r[1] = 0x7D + rng.below(3) as u8;
                r[3] = r[1] + 1 + rng.below(2) as u8;
            }
            r
        };
        let mut window: [i8; 4] = [
            -(rng.below(10) as i8),
            -(rng.below(10) as i8),
            rng.below(10) as i8,
            rng.below(12) as i8,
        ];
        // Now and then a window wound inside out by ten tiles or more, which
        // walks no column or no row at all (`blez` at `0x801F74C0` /
        // `0x801F74D4`).
        match rng.below(16) {
            0 => window[3] = window[1] - 10 - rng.below(3) as i8,
            1 => window[2] = window[0] - 10 - rng.below(3) as i8,
            _ => {}
        }
        // The focus, stored negated, around the region (and now and then
        // well outside it, where the clamp moves the window).
        let spread = if round % 4 == 0 { 0x2000 } else { 0x800 };
        let fx =
            i32::from(region[0] + region[2]) * 64 + rng.below(2 * spread) as i32 - spread as i32;
        let fz =
            i32::from(region[1] + region[3]) * 64 + rng.below(2 * spread) as i32 - spread as i32;
        let focus_stored = [-fx, -fz];
        let alt = rng.below(4) == 0;
        cpu.mem.wr32(FOCUS_X, focus_stored[0] as u32);
        cpu.mem.wr32(FOCUS_Z, focus_stored[1] as u32);
        for k in 0..4 {
            cpu.mem.wr8(REGION + k as u32, region[k]);
            cpu.mem.wr8(WINDOW + k as u32, window[k] as u8);
        }
        cpu.mem.wr32(ALT_EMITTER, u32::from(alt));
        *log.borrow_mut() = Log::default();
        assert_eq!(cpu.call(PASS, &[]), Stop::Returned, "round {round}");

        let cells = view_cells(&FieldCullView {
            focus_stored,
            attr_box: region,
            window,
        });
        let mut want = Vec::new();
        for j in 0..cells.span[1] {
            for i in 0..cells.span[0] {
                let (col, row) = (cells.first[0] - 1 + i, cells.first[1] - 3 + j);
                // The draw list's own gates: the cell's decoration bit and
                // its record's placed flag.
                if !(0..0x80).contains(&col) || !(-1..0x80).contains(&row) {
                    continue;
                }
                let at = (0x8000 + row * 0x100 + col * 2) as usize;
                let word = u16::from_le_bytes([map[at], map[at + 1]]);
                if word & 0x2000 == 0 {
                    continue;
                }
                let rec = usize::from(word & 0x1FF) * 0x20;
                if map[rec + 0x12] & 4 != 0 {
                    continue;
                }
                if cells.decoration_visible(col, row, map[rec + 0x1E]) {
                    want.push((col, row));
                }
            }
        }
        let l = log.borrow();
        let ctx =
            format!("round {round} focus {focus_stored:?} window {window:?} region {region:?}");
        assert_eq!(l.drawn, want, "decoration cells, {ctx}");
        let ground = (
            alt,
            [
                cells.first[0],
                cells.first[1] - 1,
                cells.sub[0],
                cells.sub[1],
            ],
            cells.window,
        );
        assert_eq!(l.ground, vec![ground], "ground emitter, {ctx}");
        let back: [i8; 4] = std::array::from_fn(|k| cpu.mem.rd8(WINDOW + k as u32) as i8);
        assert_eq!(back, window, "window restored, {ctx}");
        let rback: [u8; 4] = std::array::from_fn(|k| cpu.mem.rd8(REGION + k as u32));
        assert_eq!(rback, region, "region restored, {ctx}");
        drawn += want.len();
        clamped += usize::from(cells.window != window);
        alt_runs += usize::from(alt);
    }
    assert!(
        drawn > 5000 && clamped > 100 && alt_runs > 0,
        "drawn {drawn} clamped {clamped} alt {alt_runs}"
    );
}

/// The ground emitter's cell loop (`0x801F6DE0..0x801F7058`): the cell each
/// pass of the inner loop reads, as the column `a0` and row `a1` stand at the
/// grid read `0x801F6DF8`.
const GROUND_VISIT: u32 = 0x801F_6DF8;
const PACKET_CURSOR: u32 = 0x1F80_03A0;
const OT_PTR: u32 = 0x1F80_03F4;
const PACKETS: u32 = 0x8015_0000;
const OT: u32 = 0x8018_0000;

#[test]
fn the_ground_emitter_visits_the_cells_the_gate_names() {
    differential!(prot(900, GROUND));
    let (Some(mut cpu), Some(disc)) = (scus_cpu(), disc()) else {
        return;
    };
    cpu.mem
        .load(SLOT_B_BASE, &disc.read_entry(900).expect("PROT 0900"));
    cpu.mem.wr32(MAP_PTR, MAP);
    // Identity rotation, the scene well in front: most cells pass the depth
    // gate (`SZ - 0x40 >= 0`) and write their packet.
    for (r, v) in [
        (0, 0x1000),
        (2, 0x1000),
        (4, 0x1000),
        (7, 0x4000),
        (26, 0x100),
    ] {
        cpu.gte.write_ctrl(r, v);
    }
    let visits = Rc::new(RefCell::new(Vec::<(i32, i32)>::new()));
    {
        let visits = visits.clone();
        cpu.probe(GROUND_VISIT, move |r, _, _| {
            visits.borrow_mut().push((r.r[A0] as i32, r.r[A1] as i32));
        });
    }
    let mut rng = Rng(0x4752_4E44);
    let (mut visited, mut drew, mut short) = (0usize, 0u32, 0usize);
    for round in 0..3000 {
        // A grid whose `0x1000` cells take the draw path, so the loop is run
        // with its packet writes in between, and random heights and records.
        let mut map = vec![0u8; 0x10000];
        for b in map.iter_mut() {
            *b = rng.next() as u8;
        }
        cpu.mem.load(MAP, &map);
        cpu.mem.wr32(PACKET_CURSOR, PACKETS);
        cpu.mem.wr32(OT_PTR, OT);
        cpu.mem.wr8(0x1F80_03A4, 0);
        // The window as the decoration pass writes it back: the clamp leaves
        // `E8 <= EA`, `E9 <= EB` mostly, and now and then an empty or
        // inverted span, which the `do`-`while` loops still run once.
        let window: [i8; 4] = if round % 8 == 0 {
            std::array::from_fn(|_| rng.below(20) as i8 - 10)
        } else {
            let (c0, r0) = (-(rng.below(10) as i8), -(rng.below(10) as i8));
            [c0, r0, c0 + rng.below(20) as i8, r0 + rng.below(22) as i8]
        };
        for (k, &w) in window.iter().enumerate() {
            cpu.mem.wr8(WINDOW + k as u32, w as u8);
        }
        let first = [rng.below(0x80) as i32, rng.below(0x81) as i32];
        let sub = [rng.below(0x80), rng.below(0x80)];
        let cells = ViewCells {
            first,
            window,
            sub: sub.map(|s| s as i32),
            span: [0, 0],
            region: [0, 0, 0x80, 0x80],
            window_in: window,
            ground: GroundEmitter::Field,
            column: None,
        };
        visits.borrow_mut().clear();
        let a1 = (first[1] - 1) as u32;
        let stop = cpu.call(GROUND, &[first[0] as u32, a1, sub[0], sub[1]]);
        assert_eq!(stop, Stop::Returned, "round {round}");
        let got = visits.borrow().clone();
        // Every cell the gate admits over a band wider than any window, in
        // the loop's order: rows, then columns.
        let mut want = Vec::new();
        for dr in 0..0x80 {
            let row = ((first[1] - 1) + dr) & 0x7F;
            for col in first[0] - 2..first[0] + 0x30 {
                if cells.ground_visible(col, row) {
                    want.push((col, row));
                }
            }
        }
        let ctx = format!("round {round} first {first:?} window {window:?}");
        let mut sorted = got.clone();
        sorted.sort_by_key(|&(c, r)| (((r - (first[1] - 1)) & 0x7F), c));
        assert_eq!(sorted, got, "the walk order, {ctx}");
        assert_eq!(got, want, "cells visited, {ctx}");
        visited += got.len();
        drew += (cpu.mem.rd32(PACKET_CURSOR) - PACKETS) / 0x28;
        short += usize::from(window[2] <= window[0] || window[3] <= window[1]);
    }
    assert!(
        visited > 50_000 && drew > 1000 && short > 50,
        "visited {visited} drew {drew} short {short}"
    );
}

/// The kingdom overworld's ground emitter `FUN_801F89B8` (PROT 0901): the
/// cell each pass of its inner loop reads, as the column `a0` and row `a1`
/// stand at the record read `0x801F8B40`.
const OVERWORLD_GROUND: u32 = 0x801F_89B8;
const OVERWORLD_GROUND_VISIT: u32 = 0x801F_8B40;
/// The curvature table pointer the emitter bends each corner's `SY` by.
const CURVATURE_PTR: u32 = 0x8007_BB04;
const CURVATURE: u32 = 0x801A_0000;

#[test]
fn the_overworld_ground_emitter_visits_the_cells_the_gate_names() {
    differential!(prot(901, OVERWORLD_GROUND));
    let (Some(mut cpu), Some(disc)) = (scus_cpu(), disc()) else {
        return;
    };
    cpu.mem
        .load(SLOT_B_BASE, &disc.read_entry(901).expect("PROT 0901"));
    cpu.mem.wr32(MAP_PTR, MAP);
    cpu.mem.wr32(CURVATURE_PTR, CURVATURE);
    cpu.mem.load(CURVATURE, &vec![0u8; 0x8000]);
    // Identity rotation, the scene well in front: most cells pass the
    // depth gate (`SZ - 0x40 >= 0`) and write their packet.
    for (r, v) in [
        (0, 0x1000),
        (2, 0x1000),
        (4, 0x1000),
        (7, 0x4000),
        (26, 0x100),
    ] {
        cpu.gte.write_ctrl(r, v);
    }
    let visits = Rc::new(RefCell::new(Vec::<(i32, i32)>::new()));
    {
        let visits = visits.clone();
        cpu.probe(OVERWORLD_GROUND_VISIT, move |r, _, _| {
            visits.borrow_mut().push((r.r[A0] as i32, r.r[A1] as i32));
        });
    }
    let mut rng = Rng(0x4F56_5257);
    let (mut visited, mut drew, mut short) = (0usize, 0u32, 0usize);
    for round in 0..3000 {
        let mut map = vec![0u8; 0x10000];
        for b in map.iter_mut() {
            *b = rng.next() as u8;
        }
        cpu.mem.load(MAP, &map);
        cpu.mem.wr32(PACKET_CURSOR, PACKETS);
        cpu.mem.wr32(OT_PTR, OT);
        cpu.mem.wr8(0x1F80_03A4, 0);
        let window: [i8; 4] = if round % 8 == 0 {
            std::array::from_fn(|_| rng.below(20) as i8 - 10)
        } else {
            let (c0, r0) = (-(rng.below(10) as i8), -(rng.below(10) as i8));
            [c0, r0, c0 + rng.below(20) as i8, r0 + rng.below(22) as i8]
        };
        for (k, &w) in window.iter().enumerate() {
            cpu.mem.wr8(WINDOW + k as u32, w as u8);
        }
        let first = [rng.below(0x80) as i32, rng.below(0x81) as i32];
        let sub = [rng.below(0x80), rng.below(0x80)];
        let cells = ViewCells {
            first,
            window,
            sub: sub.map(|s| s as i32),
            span: [0, 0],
            region: [0, 0, 0x80, 0x80],
            window_in: window,
            ground: GroundEmitter::Overworld,
            column: None,
        };
        visits.borrow_mut().clear();
        // `FUN_801F69D8` hands it the clamped first cell itself
        // (`0x801F732C..0x801F733C`), not the row before it.
        let stop = cpu.call(
            OVERWORLD_GROUND,
            &[first[0] as u32, first[1] as u32, sub[0], sub[1]],
        );
        assert_eq!(stop, Stop::Returned, "round {round}");
        let got = visits.borrow().clone();
        let mut want = Vec::new();
        for dr in 0..0x80 {
            let row = (first[1] + dr) & 0x7F;
            for col in first[0] - 2..first[0] + 0x30 {
                if cells.ground_visible(col, row) {
                    want.push((col, row));
                }
            }
        }
        let ctx = format!("round {round} first {first:?} window {window:?}");
        assert_eq!(got, want, "cells visited, {ctx}");
        visited += got.len();
        drew += (cpu.mem.rd32(PACKET_CURSOR) - PACKETS) / 0x28;
        short += usize::from(window[2] <= window[0] || window[3] <= window[1]);
    }
    assert!(
        visited > 50_000 && drew > 1000 && short > 50,
        "visited {visited} drew {drew} short {short}"
    );
}

/// The kingdom overworld's terrain sweep `FUN_801F69D8` (PROT 0901).
const OVERWORLD_SWEEP: u32 = 0x801F_69D8;
/// The sweep's first call, the sky band, answered by a hook.
const OVERWORLD_SKY: u32 = 0x801F_73E4;

/// The overworld's decoration sweep run whole off the disc over random maps,
/// focus words, windows and region boxes, its per-cell draws (the dispatcher
/// `FUN_80043390`) and its ground emitter answered by hooks: every cell drawn
/// in walk order is `ViewCells::decoration_visible` over
/// `overworld_view_cells`, and the emitter takes the clamped first cell and
/// window.
#[test]
fn the_overworld_decoration_sweep_matches_the_gate() {
    use legaia_engine_scene::field_view_window::overworld_view_cells;
    differential!(prot(901, OVERWORLD_SWEEP));
    let (Some(mut cpu), Some(disc)) = (scus_cpu(), disc()) else {
        return;
    };
    cpu.mem
        .load(SLOT_B_BASE, &disc.read_entry(901).expect("PROT 0901"));
    cpu.mem.wr32(0x8007_B81C, 0x8007_0A2C);
    cpu.mem.wr32(0x8007_B7F8, 0x8007_122C);
    cpu.mem.wr32(MAP_PTR, MAP);
    cpu.mem.wr32(MODEL_BIAS, 0);
    for k in 0..0x400 {
        cpu.mem.wr32(MODELS + 4 * k, DUMMY_MODEL);
    }
    cpu.mem.load(DUMMY_MODEL, &[0; 0x40]);
    cpu.hook(OVERWORLD_SKY, |_, _| {});
    // `DrawSync(1)` before the ground emitter (`0x801F7324`) polls the GPU.
    cpu.hook(0x8005_FB84, |r, _| r.r[psx_retail_exec::V0] = 0);
    let log = Rc::new(RefCell::new(Log::default()));
    {
        let log = log.clone();
        cpu.hook(DISPATCH, move |r, m| {
            let col = m.rd32(FIRST) as i32 + r.r[18] as i32;
            let row = m.rd32(FIRST + 4) as i32 + r.r[19] as i32;
            log.borrow_mut().drawn.push((col, row));
        });
    }
    {
        let log = log.clone();
        cpu.hook(OVERWORLD_GROUND, move |r, m| {
            let w: [i8; 4] = std::array::from_fn(|k| m.rd8(WINDOW + k as u32) as i8);
            let args = [A0, A1, A2, A3].map(|i| r.r[i] as i32);
            log.borrow_mut().ground.push((false, args, w));
        });
    }
    let mut rng = Rng(0x4F56_4443);
    let (mut drawn, mut clamped) = (0usize, 0usize);
    for round in 0..1500 {
        let mut map = vec![0u8; 0x10000];
        for b in map.iter_mut() {
            *b = rng.next() as u8;
        }
        let deco_odds = 2 + rng.below(4);
        for cell in 0..0x4000usize {
            let at = 0x8000 + 2 * cell;
            let mut w = u16::from_le_bytes([map[at], map[at + 1]]) & !0x2000;
            if rng.below(deco_odds) == 0 {
                w |= 0x2000;
            }
            map[at..at + 2].copy_from_slice(&w.to_le_bytes());
        }
        for rec in 0..0x200usize {
            map[rec * 0x20 + 0x1E] = rng.below(4) as u8;
            map[rec * 0x20 + 0x11] = 0;
            map[rec * 0x20 + 0x10] &= 0x3F;
        }
        cpu.mem.load(MAP, &map);
        let region = {
            let x0 = rng.below(0x60) as u8;
            let z0 = rng.below(0x60) as u8;
            let mut r = [
                x0,
                z0,
                x0 + 4 + rng.below(0x1C) as u8,
                z0 + 4 + rng.below(0x1C) as u8,
            ];
            // A walk region running to the map's far edge, as most scenes'
            // do: the row ceiling `R3 + 1` clamps to `0x7E`
            // (`0x801F73C4..0x801F73D0`).
            if rng.below(4) == 0 {
                r[3] = 0x7E + rng.below(2) as u8;
            }
            r
        };
        let window: [i8; 4] = [
            -(rng.below(10) as i8),
            -(rng.below(10) as i8),
            rng.below(10) as i8,
            rng.below(12) as i8,
        ];
        let spread = if round % 4 == 0 { 0x2000 } else { 0x800 };
        let fx =
            i32::from(region[0] + region[2]) * 64 + rng.below(2 * spread) as i32 - spread as i32;
        let fz =
            i32::from(region[1] + region[3]) * 64 + rng.below(2 * spread) as i32 - spread as i32;
        let focus_stored = [-fx, -fz];
        cpu.mem.wr32(FOCUS_X, focus_stored[0] as u32);
        cpu.mem.wr32(FOCUS_Z, focus_stored[1] as u32);
        for k in 0..4 {
            cpu.mem.wr8(REGION + k as u32, region[k]);
            cpu.mem.wr8(WINDOW + k as u32, window[k] as u8);
        }
        *log.borrow_mut() = Log::default();
        assert_eq!(
            cpu.call(OVERWORLD_SWEEP, &[]),
            Stop::Returned,
            "round {round}"
        );
        let cells = overworld_view_cells(&FieldCullView {
            focus_stored,
            attr_box: region,
            window,
        });
        let mut want = Vec::new();
        for j in 0..cells.span[1] {
            for i in 0..cells.span[0] {
                let (col, row) = (cells.first[0] - 1 + i, cells.first[1] - 3 + j);
                if !(0..0x80).contains(&col) || !(-1..0x80).contains(&row) {
                    continue;
                }
                let at = (0x8000 + row * 0x100 + col * 2) as usize;
                let word = u16::from_le_bytes([map[at], map[at + 1]]);
                if word & 0x2000 == 0 {
                    continue;
                }
                let rec = usize::from(word & 0x1FF) * 0x20;
                if map[rec + 0x12] & 4 != 0 {
                    continue;
                }
                if cells.decoration_visible(col, row, map[rec + 0x1E]) {
                    want.push((col, row));
                }
            }
        }
        let l = log.borrow();
        let ctx =
            format!("round {round} focus {focus_stored:?} window {window:?} region {region:?}");
        assert_eq!(l.drawn, want, "decoration cells, {ctx}");
        let ground = (
            false,
            [cells.first[0], cells.first[1], cells.sub[0], cells.sub[1]],
            cells.window,
        );
        assert_eq!(l.ground, vec![ground], "ground emitter, {ctx}");
        let back: [i8; 4] = std::array::from_fn(|k| cpu.mem.rd8(WINDOW + k as u32) as i8);
        assert_eq!(back, window, "window restored, {ctx}");
        drawn += want.len();
        clamped += usize::from(cells.window != window);
    }
    assert!(
        drawn > 5000 && clamped > 100,
        "drawn {drawn} clamped {clamped}"
    );
}

/// One per-cell draw of the decoration pass as the dispatcher sees it: the
/// cell, its three arguments, the eye-relative position the prep stored
/// (`0x1F8002C4`), the GTE's `RT` / `TR` and light matrix, and the frame
/// camera words the prep composed them from (`0x1F8002EC`).
#[derive(Debug, Clone, PartialEq)]
struct CellDraw {
    cell: (i32, i32),
    args: [u32; 3],
    rel: [i16; 3],
    rt: GteMat3,
    tr: [i32; 3],
    llm: GteMat3,
    cam: GteMat3,
    cam_tr: [i32; 3],
}

/// A GTE matrix out of its five packed control (or memory) words.
fn unpack(w: [u32; 5]) -> GteMat3 {
    let h = |k: usize| [w[k] as i16, (w[k] >> 16) as i16];
    let [a, b] = h(0);
    let [c, d] = h(1);
    let [e, f] = h(2);
    let [g, i] = h(3);
    GteMat3 {
        m: [[a, b, c], [d, e, f], [g, i, w[4] as i16]],
    }
}

const CAMERA_ANGLES: u32 = 0x8007_B790;
const BASE_MATRIX: u32 = 0x8007_BF10;
const EYE: u32 = 0x8008_40B8;
const FOCUS_Y: u32 = 0x8008_911C;
const HEIGHTS: u32 = 0x1F80_035C;
const LIGHT: u32 = 0x1F80_03A8;
const BASE_WORD: u32 = 0x8007_BB48;

/// The decoration pass's per-cell draw prep (`0x801F75DC..0x801F78D0`) run
/// whole off the disc, every draw's arguments and GTE state held to the port.
/// Per drawn cell the pass
///
/// - stores the cell's position less the focus (`0x801F7630..0x801F76E0`):
///   the record's offsets on the loop's cell, its Y the round-toward-zero
///   mean of the four corner heights (`bgez` at `0x801F76CC`), which is
///   `Placement::world_y` less the focus (the decoration list
///   `parse_walk_decorations` through `resolve_env_draws`);
/// - runs it under the frame's camera words (`cop2 0x480012` at
///   `0x801F76F8`) into `TR` - `gte::mvmva`;
/// - rebuilds `RT` from the base matrix and the camera angles less the
///   flagged axes on a `+0x12 & 0x380` record (`0x801F770C..0x801F7798`),
///   then post-multiplies the record's own `+0x08 / +0x0A / +0x0C`
///   rotations where non-zero (`0x801F779C..0x801F77E0`): the port's
///   `GteMat3::rot_*_psx` factors through `GteMat3::mul`, in that order;
/// - for a model with normals (`object[+0x0C]`, `0x801F7814`) folds the
///   record's angles into the light matrix as `L * Rz * Ry * Rx`
///   (`0x801F781C..0x801F7878`), the reverse of the geometry's order:
///   `field_lit_mesh::cell_light_matrix`, which the hosts shade a cell's lit
///   rows under (a placed object's `L * Rot` agrees only for a cell turned
///   about Y alone);
/// - draws the record's model (`record[+0x10]` past the pack prefix) with the
///   colour word `_DAT_8007BB48`, `0x40000000` for a record with a cull
///   radius and `0x10000000` for its farthest-corner flag
///   (`0x801F7898..0x801F78C8`), and level `0`.
#[test]
fn the_decoration_cells_draw_as_the_pass_prepares_them() {
    differential!(prot(900, PASS));
    decoration_prep(false);
}

/// The kingdom overworld's decoration sweep `FUN_801F69D8` (PROT 0901) runs
/// the same per-cell prep (`0x801F6F3C..0x801F7258`) but for its draw
/// arguments: the colour word is the constant `0x00D0D0D0` with the same two
/// raised bits, and the level is the decoration cue off the cell's `TR` z,
/// `max(TRZ - 0x5000, 0) >> 3` clamped to `0x1000` (`0x801F71F8..0x801F7220`)
/// - `overworld_ground_cue::decoration_cue_ir0`.
#[test]
fn the_overworld_decoration_cells_draw_as_the_sweep_prepares_them() {
    differential!(prot(901, OVERWORLD_SWEEP));
    decoration_prep(true);
}

fn decoration_prep(overworld: bool) {
    use legaia_engine_field::overworld_ground_cue::decoration_cue_ir0;
    use legaia_engine_scene::field_env::resolve_env_draws;
    use legaia_render_kernels::field_light::mul_matrix0;
    use legaia_scene_formats::field_objects::parse_walk_decorations;
    let (Some(mut cpu), Some(disc)) = (scus_cpu(), disc()) else {
        return;
    };
    let (entry, pass) = if overworld {
        (901, OVERWORLD_SWEEP)
    } else {
        (900, PASS)
    };
    cpu.mem.load(
        SLOT_B_BASE,
        &disc.read_entry(entry).expect("slot-B overlay"),
    );
    cpu.mem.wr32(0x8007_B81C, 0x8007_0A2C);
    cpu.mem.wr32(0x8007_B7F8, 0x8007_122C);
    cpu.mem.wr32(MAP_PTR, MAP);
    // The base matrix: the field's six-fold world scale, no translation.
    for (k, w) in [0x6000u32, 0, 0x6000, 0, 0x6000, 0, 0, 0]
        .iter()
        .enumerate()
    {
        cpu.mem.wr32(BASE_MATRIX + 4 * k as u32, *w);
    }
    let base = GteMat3 {
        m: [[0x6000, 0, 0], [0, 0x6000, 0], [0, 0, 0x6000]],
    };
    // Every pack slot its own model; some carry normals (`+0x0C` of the
    // object at `+0x0C`).
    for k in 0..0x80u32 {
        cpu.mem.wr32(MODELS + 4 * k, DUMMY_MODEL + 0x40 * k);
        cpu.mem.load(DUMMY_MODEL + 0x40 * k, &[0; 0x40]);
        if k.is_multiple_of(3) {
            cpu.mem.wr32(DUMMY_MODEL + 0x40 * k + 0x18, 0x8017_0000);
        }
    }
    let draws = Rc::new(RefCell::new(Vec::<CellDraw>::new()));
    {
        let draws = draws.clone();
        cpu.hook_cpu(DISPATCH, move |c| {
            let m = &mut c.mem;
            let col = m.rd32(FIRST) as i32 + c.regs.r[18] as i32;
            let row = m.rd32(FIRST + 4) as i32 + c.regs.r[19] as i32;
            let ctrl = |k: usize| c.gte.read_ctrl(k);
            let cam = unpack(std::array::from_fn(|k| {
                if k < 4 {
                    m.rd32(0x1F80_02EC + 4 * k as u32)
                } else {
                    u32::from(m.rd16(0x1F80_02FC))
                }
            }));
            let d = CellDraw {
                cell: (col, row),
                args: [c.regs.r[A0], c.regs.r[A1], c.regs.r[A2]],
                rel: std::array::from_fn(|k| m.rd16(0x1F80_02C4 + 2 * k as u32) as i16),
                rt: unpack(std::array::from_fn(ctrl)),
                tr: std::array::from_fn(|k| ctrl(5 + k) as i32),
                llm: unpack(std::array::from_fn(|k| ctrl(8 + k))),
                cam,
                cam_tr: std::array::from_fn(|k| m.rd32(0x1F80_0300 + 4 * k as u32) as i32),
            };
            draws.borrow_mut().push(d);
        });
    }
    if overworld {
        cpu.hook(OVERWORLD_SKY, |_, _| {});
        cpu.hook(0x8005_FB84, |r, _| r.r[psx_retail_exec::V0] = 0);
        cpu.hook(OVERWORLD_GROUND, |_, _| {});
    } else {
        for va in [GROUND, GROUND_ALT] {
            cpu.hook(va, |_, _| {});
        }
    }
    let mut rng = Rng(0x4345_4C4C ^ u64::from(overworld));
    // tilted, camera-facing, lit, cued, far-corner, negative mean, lit and
    // tilted (where the hosts' light order differs)
    let mut reached = [0usize; 7];
    let mut light_order_differs = 0usize;
    // the overworld cue: none, part way, clamped
    let mut cue_reached = [0usize; 3];
    for round in 0..600 {
        let mut map = vec![0u8; 0x10000];
        for b in map.iter_mut() {
            *b = rng.next() as u8;
        }
        for cell in 0..0x4000usize {
            let at = 0x8000 + 2 * cell;
            let mut w = u16::from_le_bytes([map[at], map[at + 1]]) & !0x2000;
            // The pass draws a record-0 cell like any other (no index test
            // at `0x801F7570..0x801F757C`), and so does the port's list.
            if rng.below(3) == 0 {
                w |= 0x2000;
            }
            map[at..at + 2].copy_from_slice(&w.to_le_bytes());
        }
        for rec in 0..0x200usize {
            let r = &mut map[rec * 0x20..rec * 0x20 + 0x20];
            r[0x1E] = rng.below(3) as u8;
            r[0x11] = 0;
            r[0x10] &= 0x3F;
            // Half the records turned about each axis, the rest square.
            for k in [8usize, 0xA, 0xC] {
                if rng.below(2) == 0 {
                    r[k] = 0;
                    r[k + 1] = 0;
                }
            }
        }
        cpu.mem.load(MAP, &map);
        let lut: [i16; 16] = std::array::from_fn(|_| rng.below(0x800) as i16 - 0x400);
        for (k, h) in lut.iter().enumerate() {
            // The runtime holds the LUT negated (`Placement::world_y`).
            cpu.mem
                .wr16(HEIGHTS + 2 * k as u32, h.wrapping_neg() as u16);
        }
        let bias = rng.below(0x40);
        cpu.mem.wr32(MODEL_BIAS, bias);
        let word = rng.next() & 0x0FFF_FFFF;
        cpu.mem.wr32(BASE_WORD, word);
        let angles: [u16; 3] = std::array::from_fn(|_| rng.below(0x1000) as u16);
        for (k, a) in angles.iter().enumerate() {
            cpu.mem.wr16(CAMERA_ANGLES + 2 * k as u32, *a);
        }
        for k in 0..3 {
            // The overworld's eye sits far enough back for the decoration
            // cue to run from none to its clamp.
            let reach = if overworld && k == 2 { 0x14000 } else { 0x4000 };
            cpu.mem
                .wr32(EYE + 4 * k, (rng.below(reach) as i32 - 0x2000) as u32);
        }
        // The world light matrix as the hosts build it from the light angles.
        let field_light = legaia_render_kernels::field_light::FieldLight {
            angles: std::array::from_fn(|_| rng.below(0x1000) as i16),
            back: [0x20; 3],
        };
        let light = field_light.light_matrix();
        for (k, w) in [
            [light[0][0], light[0][1]],
            [light[0][2], light[1][0]],
            [light[1][1], light[1][2]],
            [light[2][0], light[2][1]],
            [light[2][2], 0],
        ]
        .iter()
        .enumerate()
        {
            cpu.mem.wr32(
                LIGHT + 4 * k as u32,
                (w[0] as u16 as u32) | (w[1] as u16 as u32) << 16,
            );
        }
        let light_m = GteMat3 {
            m: light.map(|r| r.map(|v| v as i16)),
        };
        let region = {
            let x0 = rng.below(0x60) as u8;
            let z0 = rng.below(0x60) as u8;
            [
                x0,
                z0,
                x0 + 4 + rng.below(0x1C) as u8,
                z0 + 4 + rng.below(0x1C) as u8,
            ]
        };
        let window: [i8; 4] = [
            -(rng.below(10) as i8),
            -(rng.below(10) as i8),
            rng.below(10) as i8,
            rng.below(12) as i8,
        ];
        let fx = i32::from(region[0] + region[2]) * 64 + rng.below(0x1000) as i32 - 0x800;
        let fz = i32::from(region[1] + region[3]) * 64 + rng.below(0x1000) as i32 - 0x800;
        let fy_stored = rng.below(0x800) as i16 - 0x400;
        cpu.mem.wr32(FOCUS_X, (-fx) as u32);
        cpu.mem.wr32(FOCUS_Z, (-fz) as u32);
        cpu.mem.wr16(FOCUS_Y, fy_stored as u16);
        for k in 0..4 {
            cpu.mem.wr8(REGION + k as u32, region[k]);
            cpu.mem.wr8(WINDOW + k as u32, window[k] as u8);
        }
        cpu.mem.wr32(ALT_EMITTER, 0);
        draws.borrow_mut().clear();
        assert_eq!(cpu.call(pass, &[]), Stop::Returned, "round {round}");

        // The port's decoration list over the same map.
        let env: Vec<usize> = (0..0x10000).collect();
        let (list, _) = resolve_env_draws(&env, &parse_walk_decorations(&map), Some(lut));
        let by_cell: std::collections::HashMap<(i32, i32), _> = list
            .iter()
            .map(|d| ((i32::from(d.cell.0), i32::from(d.cell.1)), d))
            .collect();
        let mut prev_llm: Option<GteMat3> = None;
        for got in draws.borrow().iter() {
            let ctx = format!("round {round} cell {:?}", got.cell);
            let d = by_cell.get(&got.cell).unwrap_or_else(|| {
                let at = (0x8000 + got.cell.1 * 0x100 + got.cell.0 * 2) as usize;
                panic!(
                    "{ctx}: no port draw (cell word {:#06x})",
                    u16::from_le_bytes([map[at], map[at + 1]])
                )
            });
            let rel = [
                (d.world_x - fx) as i16,
                (d.world_y + i32::from(fy_stored)) as i16,
                (d.world_z - fz) as i16,
            ];
            assert_eq!(
                got.rel,
                rel,
                "{ctx}: position (floor {:?} y_off {} fy {fy_stored} lut {lut:?})",
                d.floor,
                map_y_off(&map, got.cell)
            );
            assert_eq!(
                got.tr,
                legaia_render_kernels::gte::mvmva(&got.cam, got.cam_tr, rel),
                "{ctx}: TR"
            );
            let mut rt = if d.view_skip != 0 {
                let mut m = base;
                if d.view_skip & 0x80 == 0 {
                    m = m.mul(&GteMat3::rot_x_psx(angles[0]));
                }
                if d.view_skip & 0x100 == 0 {
                    m = m.mul(&GteMat3::rot_y_psx(angles[1]));
                }
                if d.view_skip & 0x200 == 0 {
                    m = m.mul(&GteMat3::rot_z_psx(angles[2]));
                }
                reached[1] += 1;
                m
            } else {
                got.cam
            };
            let rec = [d.rot_x, d.rot_y, d.rot_z];
            if rec[0] != 0 {
                rt = rt.mul(&GteMat3::rot_x_psx(rec[0]));
            }
            if rec[1] != 0 {
                rt = rt.mul(&GteMat3::rot_y_psx(rec[1]));
            }
            if rec[2] != 0 {
                rt = rt.mul(&GteMat3::rot_z_psx(rec[2]));
            }
            assert_eq!(got.rt, rt, "{ctx}: RT flags {:#x} rot {rec:?}", d.view_skip);
            let model = DUMMY_MODEL + 0x40 * (d.env_slot as u32 + bias);
            assert_eq!(got.args[0], model + 0xC, "{ctx}: model");
            let lit = (d.env_slot as u32 + bias).is_multiple_of(3);
            if lit {
                let llm = light_m
                    .mul(&GteMat3::rot_z_psx(rec[2]))
                    .mul(&GteMat3::rot_y_psx(rec[1]))
                    .mul(&GteMat3::rot_x_psx(rec[0]));
                assert_eq!(got.llm, llm, "{ctx}: light matrix");
                // The hosts' cell fold, and the placed fold it differs from
                // once the cell is tilted.
                assert_eq!(
                    legaia_engine_field::field_lit_mesh::cell_light_matrix(&field_light, rec),
                    got.llm.m.map(|r| r.map(i32::from)),
                    "{ctx}: the hosts' cell light fold"
                );
                let placed = mul_matrix0(
                    &light,
                    &legaia_engine_field::field_lit_mesh::draw_rotation(rec[0], rec[1], rec[2]),
                );
                if rec[0] != 0 || rec[2] != 0 {
                    light_order_differs +=
                        usize::from(placed != got.llm.m.map(|r| r.map(i32::from)));
                    reached[6] += 1;
                }
                reached[2] += 1;
            } else if let Some(prev) = &prev_llm {
                // A model without normals leaves the light matrix as the
                // last lit draw set it.
                assert_eq!(&got.llm, prev, "{ctx}: light matrix untouched");
            }
            prev_llm = Some(got.llm);
            let cued = d.cull_radius != 0;
            let (base_word, level) = if overworld {
                (0x00D0_D0D0, decoration_cue_ir0(i64::from(got.tr[2])) as u32)
            } else {
                (word, 0)
            };
            let want = base_word | u32::from(cued) << 30 | u32::from(d.far_corner_order) << 28;
            assert_eq!(got.args[1], want, "{ctx}: colour word");
            assert_eq!(got.args[2], level, "{ctx}: level");
            if overworld {
                cue_reached[usize::from(level > 0) + usize::from(level == 0x1000)] += 1;
            }
            reached[0] += usize::from(rec.iter().any(|&a| a != 0));
            reached[3] += usize::from(cued);
            reached[4] += usize::from(d.far_corner_order);
            reached[5] += usize::from(d.world_y - i32::from(map_y_off(&map, got.cell)) < 0);
        }
    }
    eprintln!(
        "arms {reached:?}; the placed-object fold differs on {light_order_differs} lit tilted cells"
    );
    assert!(reached.iter().all(|&n| n > 50), "arms {reached:?}");
    assert!(
        !overworld || cue_reached.iter().all(|&n| n > 50),
        "cue {cue_reached:?}"
    );
}

/// The record `+0x02` Y offset of the cell's record, to tell the corner mean's
/// sign apart from the offset's.
fn map_y_off(map: &[u8], cell: (i32, i32)) -> i16 {
    let at = (0x8000 + cell.1 * 0x100 + cell.0 * 2) as usize;
    let rec = usize::from(u16::from_le_bytes([map[at], map[at + 1]]) & 0x1FF) * 0x20;
    i16::from_le_bytes([map[rec + 2], map[rec + 3]])
}

/// A ground packet's four screen corners, packet order.
type GroundQuad = [[i32; 2]; 4];

/// The overworld ground emitter `FUN_801F89B8` (PROT 0901) run whole under a
/// seated GTE and the real curvature table, every linked `POLY_FT4` held to
/// the port: which cells link (`overworld_ground_link::ground_cell_verdict`:
/// the off-screen, near and bent-winding tests), each corner's bent screen
/// point, the packet colour (`overworld_ground_cue::ground_cue_color` off the
/// `(x + 1, z)` corner's `SZ`) and the ordering-table entry
/// (`overworld_draw_order::ground_ot_index` over the four corners' `SZ`).
#[test]
fn the_overworld_ground_cells_link_as_the_emitter_decides() {
    use crate::world_map_prim_leaves::{project, seat_gte};
    use legaia_engine_field::overworld_draw_order::ground_ot_index;
    use legaia_engine_field::overworld_ground_cue::ground_cue_color;
    use legaia_engine_field::overworld_ground_link::{GroundCellVerdict, ground_cell_verdict};
    use legaia_render_kernels::overworld_curvature::curvature_table;
    use psx_retail_exec::gte::Gte;
    differential!(prot(901, OVERWORLD_GROUND));
    let (Some(mut cpu), Some(disc)) = (scus_cpu(), disc()) else {
        return;
    };
    cpu.mem
        .load(SLOT_B_BASE, &disc.read_entry(901).expect("PROT 0901"));
    cpu.mem.wr32(MAP_PTR, MAP);
    cpu.mem.wr32(CURVATURE_PTR, CURVATURE);
    for (i, &e) in curvature_table().iter().enumerate() {
        cpu.mem.wr16(CURVATURE + 2 * i as u32, e as u16);
    }
    const BASE_COLOUR: u32 = 0x1F80_0398;
    const LINK_MASK: u32 = 0x1F80_03FC;
    const OT_WORDS: u32 = 0x900;
    let mut rng = Rng(0x4752_4E44);
    let mut verdicts = [0usize; 4];
    for round in 0..1200 {
        let mut map = vec![0u8; 0x10000];
        for b in map.iter_mut() {
            *b = rng.next() as u8;
        }
        cpu.mem.load(MAP, &map);
        let heights: [i16; 16] = std::array::from_fn(|_| rng.below(0x400) as i16 - 0x200);
        for (k, h) in heights.iter().enumerate() {
            cpu.mem.wr16(HEIGHTS + 2 * k as u32, *h as u16);
        }
        let base = 0x2C00_0000 | (rng.next() & 0x00FF_FFFF);
        cpu.mem.wr32(BASE_COLOUR, base);
        cpu.mem.wr32(PACKET_CURSOR, PACKETS);
        cpu.mem.wr32(OT_PTR, OT);
        cpu.mem.wr32(LINK_MASK, 0x00FF_FFFF);
        for w in 0..OT_WORDS {
            cpu.mem.wr32(OT + 4 * w, 0x00FF_FFFF);
        }
        // An overworld camera: pitched down onto the continent, the focus a
        // few cells off, now and then close enough for the near test.
        let mut g = Gte::default();
        let tr = [
            rng.below(0x400) as i32 - 0x200,
            rng.below(0x400) as i32 - 0x200,
            match rng.below(6) {
                0 => rng.below(0x200) as i32,
                // Past `SZ = 0x5000`, where the depth cue sets in.
                1 => 0x4800 + rng.below(0x2000) as i32,
                _ => 0x200 + rng.below(0x3000) as i32,
            },
        ];
        seat_gte(
            &mut g,
            rng.below(0x1000),
            0x100 + rng.below(0x300),
            tr,
            0x100 + rng.below(0x200),
        );
        // The caller's literal far colour, `SetFarColor(0x100, 0x100, 0x100)`.
        for far in 21..24 {
            g.write_ctrl(far, 0x1000);
        }
        cpu.gte = g.clone();
        let window: [i8; 4] = {
            let (c0, r0) = (-(rng.below(6) as i8), -(rng.below(6) as i8));
            [
                c0,
                r0,
                c0 + 1 + rng.below(8) as i8,
                r0 + 1 + rng.below(8) as i8,
            ]
        };
        for (k, &w) in window.iter().enumerate() {
            cpu.mem.wr8(WINDOW + k as u32, w as u8);
        }
        let first = [rng.below(0x80) as i32, rng.below(0x80) as i32];
        let sub = [rng.below(0x80) as i32 - 0x40, rng.below(0x80) as i32 - 0x40];
        let stop = cpu.call(
            OVERWORLD_GROUND,
            &[
                first[0] as u32,
                first[1] as u32,
                sub[0] as u32,
                sub[1] as u32,
            ],
        );
        assert_eq!(stop, Stop::Returned, "round {round}");

        // Retail's packets, in emission order, with their table entry.
        let mut got: Vec<(u32, u32, GroundQuad, [u8; 3])> = Vec::new();
        for k in 0..OT_WORDS {
            let mut p = cpu.mem.rd32(OT + 4 * k) & 0x00FF_FFFF;
            while p != 0x00FF_FFFF {
                let a = 0x8000_0000 | p;
                let words: Vec<u32> = (0..10).map(|k| cpu.mem.rd32(a + 4 * k)).collect();
                let xy = |k: usize| {
                    [
                        i32::from(words[k] as i16),
                        i32::from((words[k] >> 16) as i16),
                    ]
                };
                let c = words[1];
                got.push((
                    a,
                    k,
                    [xy(2), xy(4), xy(6), xy(8)],
                    [c as u8, (c >> 8) as u8, (c >> 16) as u8],
                ));
                p = cpu.mem.rd32(a) & 0x00FF_FFFF;
            }
        }
        got.sort_by_key(|g| g.0);

        // The port: the emitter's walk, each corner projected and bent.
        let byte = |r: i32, c: i32, d: i32| {
            let at = 0x4000 + (r * 0x80 + c + d) as usize;
            heights[usize::from(map[at] & 0xF)]
        };
        let corner = |x: i16, y: i16, z: i16| {
            let (s, sz) = project(&g, [x, y, z]);
            let rows = i32::from(curvature_table()[((sz as u32 >> 5) + 1) as usize]);
            (
                [s[0], i32::from((s[1] as i16).wrapping_add(rows as i16))],
                sz,
            )
        };
        let cols = (i32::from(window[2]) - i32::from(window[0])).max(1);
        let rows = (i32::from(window[3]) - i32::from(window[1])).max(1);
        let x0 = ((i32::from(window[0]) << 7) + sub[0]) as i16;
        let mut want = Vec::new();
        for j in 0..rows {
            let r = (first[1] + j) & 0x7F;
            let z = ((i32::from(window[1]) << 7) + sub[1] + 0x80 * j) as i16;
            let c0 = first[0] & 0x7F;
            let mut prev = [
                corner(x0, byte(r, c0, 0), z),
                corner(x0, byte(r, c0, 0x80), z.wrapping_add(0x80)),
            ];
            for i in 0..cols {
                let x = x0.wrapping_add((0x80 * (i + 1)) as i16);
                let new = [
                    corner(x, byte(r, c0 + i, 1), z),
                    corner(x, byte(r, c0 + i, 0x81), z.wrapping_add(0x80)),
                ];
                let sxy = [prev[0].0, new[0].0, prev[1].0, new[1].0];
                let v = ground_cell_verdict(sxy, new[0].1);
                verdicts[v as usize] += 1;
                if v == GroundCellVerdict::Linked {
                    let sz = [prev[0].1, prev[1].1, new[0].1, new[1].1].map(|s| s as u32);
                    let rgb = [base as u8, (base >> 8) as u8, (base >> 16) as u8];
                    want.push((
                        ground_ot_index(sz),
                        sxy,
                        ground_cue_color(rgb, new[0].1 as u32),
                    ));
                }
                prev = new;
            }
        }
        let got: Vec<_> = got.into_iter().map(|(_, k, s, c)| (k, s, c)).collect();
        assert_eq!(
            got, want,
            "round {round} first {first:?} window {window:?} sub {sub:?} tr {tr:?}"
        );
    }
    eprintln!("verdicts (linked, off-screen, near, wound) {verdicts:?}");
    assert!(verdicts.iter().all(|&n| n > 100), "verdicts {verdicts:?}");
}

/// The field ground emitter `FUN_801F6D48` (PROT 0900) run whole under a
/// seated GTE, every linked `POLY_FT4` held to the port: which cells link and
/// at which entry (`field_ground::field_cell_ot_index`: the near corner, the
/// sorted cell's three corners, the far bucket), each corner's height, texel,
/// page and CLUT as `build_walk_heightfield` bakes them, and the
/// semi-transparent bit.
#[test]
fn the_field_ground_cells_link_as_the_emitter_decides() {
    use crate::world_map_prim_leaves::{project, seat_gte};
    use legaia_engine_scene::field_ground::field_cell_ot_index;
    use legaia_scene_formats::field_objects::build_walk_heightfield;
    use psx_retail_exec::gte::Gte;
    use std::collections::HashMap;
    differential!(prot(900, GROUND));
    let (Some(mut cpu), Some(disc)) = (scus_cpu(), disc()) else {
        return;
    };
    cpu.mem
        .load(SLOT_B_BASE, &disc.read_entry(900).expect("PROT 0900"));
    cpu.mem.wr32(MAP_PTR, MAP);
    const BASE_COLOUR: u32 = 0x1F80_0398;
    const LINK_MASK: u32 = 0x1F80_03FC;
    const OT_SHIFT: u32 = 0x1F80_03A4;
    const OT_WORDS: u32 = 0x900;
    let mut rng = Rng(0x4752_4F55);
    // Cells dropped near, linked far, linked sorted, sorted cells whose
    // farthest corner is each of the three.
    let mut seen = [0usize; 3];
    let mut farthest = [0usize; 3];
    let mut semi = 0usize;
    for round in 0..800 {
        let mut map = vec![0u8; 0x12000];
        for b in map.iter_mut() {
            *b = rng.next() as u8;
        }
        // Records as a disc map carries them: a terrain page, a blend of at
        // most four modes, a tile whose span stays on the page.
        for rec in map[..0x4000].as_chunks_mut::<0x20>().0 {
            let tile = rng.below(64) as u8;
            rec[0x14] = tile;
            rec[0x15] = 1 + rng.below(31) as u8;
            rec[0x1A] = rng.below(8).saturating_sub(3) as u8;
            let room = |axis: u8| u32::from(7 - axis) * 32;
            rec[0x1C] = rng.below(room(tile / 8) + 1) as u8 & 0x7F;
            rec[0x1D] = rng.below(room(tile % 8) + 1) as u8 & 0x7F;
        }
        cpu.mem.load(MAP, &map);
        let ladder: [i16; 16] = std::array::from_fn(|_| rng.below(0x400) as i16 - 0x200);
        for (k, h) in ladder.iter().enumerate() {
            cpu.mem.wr16(HEIGHTS + 2 * k as u32, *h as u16);
        }
        let hf = build_walk_heightfield(&map, &ladder.map(|h| -h));
        let base = 0x2C80_8080u32;
        cpu.mem.wr32(BASE_COLOUR, base);
        cpu.mem.wr32(PACKET_CURSOR, PACKETS);
        cpu.mem.wr32(OT_PTR, OT);
        cpu.mem.wr32(LINK_MASK, 0x00FF_FFFF);
        let shift = 3 + rng.below(2);
        cpu.mem.wr8(OT_SHIFT, shift as u8);
        for w in 0..OT_WORDS {
            cpu.mem.wr32(OT + 4 * w, 0x00FF_FFFF);
        }
        let mut g = Gte::default();
        let tr = [
            rng.below(0x400) as i32 - 0x200,
            rng.below(0x400) as i32 - 0x200,
            if rng.below(3) == 0 {
                rng.below(0x300) as i32
            } else {
                0x200 + rng.below(0x3000) as i32
            },
        ];
        let (a, b) = (rng.below(0x1000), 0x100 + rng.below(0x300));
        seat_gte(&mut g, a, b, tr, 0x100 + rng.below(0x200));
        cpu.gte = g.clone();
        let (c0, r0) = (-(rng.below(6) as i8), -(rng.below(6) as i8));
        let window = [
            c0,
            r0,
            c0 + 1 + rng.below(8) as i8,
            r0 + 1 + rng.below(8) as i8,
        ];
        for (k, &w) in window.iter().enumerate() {
            cpu.mem.wr8(WINDOW + k as u32, w as u8);
        }
        // Clear of the grid's last column and row, whose far corners the
        // emitter reads past the row and the port holds at the edge.
        let first = [rng.below(0x70) as i32, 1 + rng.below(0x70) as i32];
        let sub = [rng.below(0x80) as i32 - 0x40, rng.below(0x80) as i32 - 0x40];
        let args = [first[0], first[1] - 1, sub[0], sub[1]].map(|v| v as u32);
        let stop = cpu.call(GROUND, &args);
        assert_eq!(stop, Stop::Returned, "round {round}");

        // Retail's packets by address: the entry and the nine words.
        let mut got = Vec::new();
        for k in 0..OT_WORDS {
            let mut p = cpu.mem.rd32(OT + 4 * k) & 0x00FF_FFFF;
            while p != 0x00FF_FFFF {
                let at = 0x8000_0000 | p;
                let w: [u32; 9] = std::array::from_fn(|i| cpu.mem.rd32(at + 4 + 4 * i as u32));
                got.push((at, k, w));
                p = cpu.mem.rd32(at) & 0x00FF_FFFF;
            }
        }
        got.sort_by_key(|g| g.0);

        // The port: its baked cells, by grid position, in the emitter's walk.
        let cells: HashMap<(i32, i32), usize> = hf
            .positions
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .map(|(i, c)| ((c[0][0] as i32 / 128, c[0][2] as i32 / 128), 4 * i))
            .collect();
        let mut want = Vec::new();
        for j in 0..i32::from(window[3] - window[1]) {
            let row = first[1] - 1 + j;
            let z = (i32::from(window[1]) << 7) + sub[1] + 0x80 * (j - 1);
            for i in 0..i32::from(window[2] - window[0]) {
                let Some(&v) = cells.get(&(first[0] + i, row)) else {
                    continue;
                };
                let x = (i32::from(window[0]) << 7) + sub[0] + 0x80 * i;
                let corner: [([i32; 2], i32); 4] = std::array::from_fn(|k| {
                    let y = hf.positions[v + k][1] as i16;
                    let (dx, dz) = (0x80 * (k as i32 & 1), 0x80 * (k as i32 >> 1));
                    project(&g, [(x + dx) as i16, y, (z + dz) as i16])
                });
                let sz = corner.map(|c| c.1 as u32);
                let sorted = !hf.far_bucket[v];
                let Some(entry) = field_cell_ot_index(sz, sorted, shift) else {
                    seen[0] += 1;
                    continue;
                };
                seen[1 + usize::from(sorted)] += 1;
                if sorted {
                    let last = [sz[1], sz[2], sz[3]];
                    let far = (0..3).max_by_key(|&k| last[k]).expect("three");
                    farthest[far] += 1;
                }
                let [clut, tsb] = hf.cba_tsb[v];
                let blends = tsb & 0x8000 != 0;
                semi += usize::from(blends);
                let xy = |k: usize| {
                    let [sx, sy] = corner[k].0;
                    (sx as u32 & 0xFFFF) | (sy as u32) << 16
                };
                let uv = |k: usize| u32::from(hf.uvs[v + k][0]) | u32::from(hf.uvs[v + k][1]) << 8;
                want.push((
                    entry,
                    [
                        base | u32::from(blends) << 25,
                        xy(0),
                        uv(0) | u32::from(clut) << 16,
                        xy(1),
                        uv(1) | u32::from(tsb & 0x7F) << 16,
                        xy(2),
                        uv(2),
                        xy(3),
                        uv(3),
                    ],
                ));
            }
        }
        let got: Vec<_> = got.into_iter().map(|(_, k, w)| (k, w)).collect();
        assert_eq!(
            got, want,
            "round {round} first {first:?} window {window:?} sub {sub:?} tr {tr:?}"
        );
    }
    eprintln!("near, far bucket, sorted {seen:?}; farthest {farthest:?}; semi {semi}");
    assert!(
        seen.iter().chain(&farthest).all(|&n| n > 100) && semi > 100,
        "near, far bucket, sorted {seen:?}; farthest {farthest:?}; semi {semi}"
    );
}
