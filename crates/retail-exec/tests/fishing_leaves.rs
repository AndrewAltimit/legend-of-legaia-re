//! Four fishing-overlay leaves of PROT 0972 against `engine-fishing`: the
//! cadence ring reset `FUN_801D746C`, the lure-ownership gate `FUN_801D712C`,
//! the lure's walk-grid probe `FUN_801D7030`, and the lead angler's tick
//! `FUN_801D2278` (facing, dwell roll, ripple spawn and camera publish) run
//! frame by frame against `FishWander`.

use crate::common::{Rng, diff_offsets, disc, scus_cpu};
use legaia_engine_fishing::fishing::{lure_item_id, select_owned_rod};
use legaia_engine_fishing::fishing_actors::{FishWander, walk_grid_overhead};
use legaia_engine_fishing::fishing_chrome::clear_slot_ring;
use legaia_minigame_formats::fishing_species as fs;
use psx_retail_exec::{A0, A1, A2, Cpu, Stop, V0};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const RESET: u32 = 0x801D_746C;
const GATE: u32 = 0x801D_712C;
const PROBE: u32 = 0x801D_7030;
const WANDER: u32 = 0x801D_2278;
const CARD: u32 = 0x801D_5298;
const SPAWN: u32 = 0x8002_1B04;
const BAG_COUNT: u32 = 0x8004_2F4C;
const RAND: u32 = 0x8005_6798;

fn rig() -> Option<Cpu> {
    let (mut cpu, d) = (scus_cpu()?, disc()?);
    let overlay = d
        .read_entry(fs::FISHING_OVERLAY_PROT_INDEX)
        .expect("PROT 0972");
    cpu.mem.load(fs::FISHING_OVERLAY_BASE_VA, &overlay);
    Some(cpu)
}

#[test]
fn the_cadence_ring_clears_as_retail_clears_it() {
    differential!(prot(972, RESET));
    let Some(mut cpu) = rig() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    const INDEX: u32 = 0x801D_91DC;
    const WINDOW: (u32, usize) = (0x801D_9100, 0x200);
    let mut rng = Rng(0x5249_4E47);
    for round in 0..200 {
        let junk: Vec<u8> = (0..WINDOW.1).map(|_| rng.next() as u8).collect();
        cpu.mem.load(WINDOW.0, &junk);
        assert_eq!(cpu.call(RESET, &[]), Stop::Returned);
        let retail = cpu.mem.read(WINDOW.0, WINDOW.1);
        let mut port = junk.clone();
        let word = |b: &[u8], a: u32| {
            let o = (a - WINDOW.0) as usize;
            u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
        };
        let mut index = word(&junk, INDEX);
        let mut slots: [(u32, u32); 16] =
            std::array::from_fn(|i| (word(&junk, 0x801D_91E4 + i as u32 * 8), 0));
        for (i, s) in slots.iter_mut().enumerate() {
            s.1 = word(&junk, 0x801D_91E8 + i as u32 * 8);
        }
        clear_slot_ring(&mut index, &mut slots);
        let mut put = |a: u32, v: u32| {
            let o = (a - WINDOW.0) as usize;
            port[o..o + 4].copy_from_slice(&v.to_le_bytes());
        };
        put(INDEX, index);
        for (i, s) in slots.iter().enumerate() {
            put(0x801D_91E4 + i as u32 * 8, s.0);
            put(0x801D_91E8 + i as u32 * 8, s.1);
        }
        assert!(
            retail == port,
            "round {round}: {:?}",
            diff_offsets(&retail, &port)
        );
    }
}

#[test]
fn the_lure_gate_re_points_as_retail_does() {
    differential!(prot(972, GATE));
    let Some(mut cpu) = rig() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    const LURE: u32 = 0x8008_4450;
    let counts = Rc::new(RefCell::new([0i32; 3]));
    let bag = counts.clone();
    cpu.hook(BAG_COUNT, move |r, _| {
        let id = r.r[A0];
        r.r[V0] = if (0x9D..=0x9F).contains(&id) {
            bag.borrow()[(id - 0x9D) as usize] as u32
        } else {
            0
        };
    });
    let mut rng = Rng(0x4C55_5245);
    let mut moved = 0;
    for round in 0..20_000 {
        let held: [i32; 3] = std::array::from_fn(|_| match rng.below(3) {
            0 => 0,
            1 => 1,
            _ => rng.below(99) as i32,
        });
        let index = rng.below(3);
        *counts.borrow_mut() = held;
        cpu.mem.wr32(LURE, index);
        assert_eq!(cpu.call(GATE, &[]), Stop::Returned);
        let mut port_index = index;
        let owned = select_owned_rod(&mut port_index, |id| {
            if (0x9D..=0x9F).contains(&id) {
                held[(id - 0x9D) as usize]
            } else {
                0
            }
        });
        assert_eq!(lure_item_id(0), 0x9D);
        assert_eq!(
            (cpu.regs.r[V0] != 0, cpu.mem.rd32(LURE)),
            (owned, port_index),
            "round {round} held {held:?} index {index}"
        );
        moved += u32::from(port_index != index);
    }
    assert!(moved > 1000, "{moved}");
}

#[test]
fn the_walk_grid_probe_reads_the_bit_retail_reads() {
    differential!(prot(972, PROBE));
    let Some(mut cpu) = rig() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    const MAP: u32 = 0x8012_0000;
    const GRID_LEN: usize = 0x4000;
    let mut rng = Rng(0x4752_4944);
    let grid: Vec<u8> = (0..GRID_LEN)
        .map(|_| {
            if rng.below(3) == 0 {
                rng.next() as u8
            } else {
                0
            }
        })
        .collect();
    cpu.mem.wr32(0x1F80_03EC, MAP);
    cpu.mem.load(MAP + 0x4000, &grid);
    let mut both = [0; 2];
    for round in 0..100_000 {
        let span = [0x2000, 0x8000, 0x10000][rng.below(3) as usize];
        let x = rng.below(span) as i32 - (span / 4) as i32;
        let z = rng.below(span) as i32 - (span / 4) as i32;
        assert_eq!(cpu.call(PROBE, &[x as u32, z as u32]), Stop::Returned);
        let retail = cpu.regs.r[V0] != 0;
        assert_eq!(
            retail,
            walk_grid_overhead(&grid, x, z),
            "round {round} x {x} z {z}"
        );
        both[usize::from(retail)] += 1;
    }
    assert!(both[0] > 10_000 && both[1] > 10_000, "{both:?}");
}

/// One `FUN_80021B04(position, rotation, descriptor, scale)` ripple spawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Ripple {
    at: [i16; 3],
    rotation: [i16; 3],
    descriptor: u32,
}

#[test]
fn the_lead_angler_ticks_as_retail_ticks_him() {
    differential!(prot(972, WANDER));
    let Some(mut cpu) = rig() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    const ACTOR: u32 = 0x8014_0000;
    const MODE: u32 = 0x801D_926C;
    const DWELL: u32 = 0x801D_9060;
    const HELD: u32 = 0x8007_B850;
    const YAW: u32 = 0x8007_B792;
    const PITCH: u32 = 0x8008_40BC;
    const TRANSLATION: u32 = 0x8008_9118;
    const FRAME_STEP: u32 = 0x1F80_0393;
    let state = Rc::new(Cell::new(0u32));
    let stream = state.clone();
    cpu.hook(RAND, move |r, _| {
        let next = stream.get().wrapping_mul(0x41C6_4E6D).wrapping_add(0x3039);
        stream.set(next);
        r.r[V0] = (next >> 16) & 0x7FFF;
    });
    let ripples = Rc::new(RefCell::new(Vec::new()));
    let sink = ripples.clone();
    cpu.hook(SPAWN, move |r, m| {
        let h = |m: &mut psx_retail_exec::Memory, a: u32| m.rd16(a) as i16;
        let (p, q) = (r.r[A0], r.r[A1]);
        sink.borrow_mut().push(Ripple {
            at: [h(m, p), h(m, p + 2), h(m, p + 4)],
            rotation: [h(m, q), h(m, q + 2), h(m, q + 4)],
            descriptor: r.r[A2],
        });
    });
    let mut rng = Rng(0x414E_474C);
    let mut rolls = 0;
    for run in 0..300 {
        let (x, y, z) = (
            rng.below(0x4000) as i16,
            rng.below(0x200) as i16 - 0x100,
            rng.below(0x4000) as i16,
        );
        let mut port = FishWander::new(x, y, z);
        for o in (0..0x80).step_by(4) {
            cpu.mem.wr32(ACTOR + o, 0);
        }
        cpu.mem.wr16(ACTOR + 0x14, x as u16);
        cpu.mem.wr16(ACTOR + 0x16, y as u16);
        cpu.mem.wr16(ACTOR + 0x18, z as u16);
        cpu.mem.wr16(ACTOR + 0x26, port.facing as u16);
        cpu.mem.wr32(DWELL, 0);
        let seed = rng.next();
        state.set(seed);
        let mut port_state = seed;
        for frame in 0..1500 {
            let dt = 1 + rng.below(3) as i32;
            let held: u16 = [0, 0x8000, 0x2000, 0xA000, 0x40][rng.below(5) as usize];
            // The D-pad turns him on the shore (`0xC`) and nowhere else: not
            // under the fades, the hub, or the exchange's three screens.
            let mode = [0xCu32, 0xC, 0xC, 0xB, 0x64, 0x78, 0x79, 0xC8][rng.below(8) as usize];
            cpu.mem.wr32(MODE, mode);
            cpu.mem.wr8(FRAME_STEP, dt as u8);
            cpu.mem.wr32(HELD, u32::from(held));
            let held = if mode == 0xC { held } else { 0 };
            ripples.borrow_mut().clear();
            assert_eq!(cpu.call(WANDER, &[ACTOR]), Stop::Returned);
            let rolled = port.tick(held, dt, || {
                port_state = port_state.wrapping_mul(0x41C6_4E6D).wrapping_add(0x3039);
                (port_state >> 16) & 0x7FFF
            });
            let cam = port.camera();
            let retail = (
                cpu.mem.rd16(ACTOR + 0x26) as i16,
                ripples.borrow().clone(),
                cpu.mem.rd16(YAW) as i16,
                [0, 4, 8].map(|o| cpu.mem.rd32(TRANSLATION + o) as i32),
                cpu.mem.rd32(PITCH) as i32,
                state.get(),
            );
            let ported = (
                port.facing,
                rolled
                    .map(|t| Ripple {
                        at: [t.x as i16, y, t.z as i16],
                        rotation: [0, t.rotation as i16, 0],
                        descriptor: if t.ripple_variant == 1 {
                            0x801D_8ED8
                        } else {
                            0x801D_8F44
                        },
                    })
                    .into_iter()
                    .collect::<Vec<_>>(),
                cam.yaw,
                [cam.translation.0, cam.translation.1, cam.translation.2],
                cam.pitch_term,
                port_state,
            );
            assert_eq!(retail, ported, "run {run} frame {frame} dt {dt}");
            rolls += u32::from(rolled.is_some());
        }
    }
    assert!(rolls > 2000, "{rolls}");
}

/// The landed-catch card `FUN_801D5298`, run frame by frame until it has
/// credited the catch and settled the best-catch record, against
/// `FishingSpecies::score_for` and `FishingRecord::credit`. Its draws, the
/// clip driver and the sprite calls are stubbed; the record words are what it
/// owns.
#[test]
fn a_landed_catch_credits_what_retail_credits() {
    differential!(prot(972, CARD));
    let Some(mut cpu) = rig() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    use legaia_engine_fishing::fishing::{FISH_POINTS_CAP, FishingRecord};
    let overlay = disc()
        .unwrap()
        .read_entry(fs::FISHING_OVERLAY_PROT_INDEX)
        .unwrap();
    let species = fs::parse(&overlay).expect("species");
    for va in [
        0x8003_D2C4,
        0x8002_04F8,
        0x8001_72C0,
        0x8003_D344,
        0x801D_67BC,
        0x801D_63B0,
        0x801D_76E0,
        0x801D_73B8,
    ] {
        cpu.stub(va, 0);
    }
    const ACTOR: u32 = 0x8014_0000;
    const SPECIES: u32 = 0x801D_91CC;
    const STRENGTH: u32 = 0x801D_91B8;
    const LIFT: u32 = 0x801D_9294;
    const POINTS: u32 = 0x8008_444C;
    const BEST: u32 = 0x8008_4458;
    const BEST_FISH: u32 = 0x8008_445C;
    const PACKETS: u32 = 0x1F80_03A0;
    const FRAME_STEP: u32 = 0x1F80_0393;
    let mut rng = Rng(0x4341_5443);
    let (mut capped, mut bested) = (0, 0);
    for round in 0..20_000 {
        let sp = species[rng.below(species.len() as u32) as usize];
        // The hook-time sum stays under `0x800` (`hook_strength`: a class
        // roll below the water weight, at most 500, plus the line, spread and
        // rod terms); the card's 32-bit product only wraps past `0x8000` on
        // the dearest fish, which no hook reaches.
        let strength = match rng.below(2) {
            0 => rng.below(0x800) as i32,
            _ => rng.below(0x4000) as i32,
        };
        let points = match rng.below(3) {
            0 => FISH_POINTS_CAP - rng.below(2000) as i32,
            _ => rng.below(500_000) as i32,
        };
        let best = rng.below(4000) as i32;
        let best_fish = rng.below(10) as usize;
        for o in (0..0x80).step_by(4) {
            cpu.mem.wr32(ACTOR + o, 0);
        }
        cpu.mem.wr32(SPECIES, sp.index as u32);
        cpu.mem.wr32(STRENGTH, strength as u32);
        cpu.mem.wr32(LIFT, 1);
        cpu.mem.wr32(POINTS, points as u32);
        cpu.mem.wr32(BEST, best as u32);
        cpu.mem.wr32(BEST_FISH, best_fish as u32);
        let mut frames = 0;
        while cpu.mem.rd16(ACTOR + 0x2A) != 2 {
            cpu.mem.wr32(PACKETS, 0x8018_0000);
            cpu.mem.wr8(FRAME_STEP, 1 + rng.below(3) as u8);
            assert_eq!(cpu.call(CARD, &[ACTOR]), Stop::Returned);
            frames += 1;
            assert!(frames < 2000, "round {round}");
        }
        let mut port = FishingRecord {
            points,
            best_points: best,
            best_fish,
        };
        port.credit(sp.index, sp.score_for(strength));
        let retail = (
            cpu.mem.rd32(POINTS) as i32,
            cpu.mem.rd32(BEST) as i32,
            cpu.mem.rd32(BEST_FISH) as usize,
        );
        assert_eq!(
            retail,
            (port.points, port.best_points, port.best_fish),
            "round {round} species {} strength {strength:#x} points {points} best {best}",
            sp.index
        );
        capped += u32::from(retail.0 == FISH_POINTS_CAP);
        bested += u32::from(retail.1 != best);
    }
    assert!(capped > 100 && bested > 100, "{capped} {bested}");
}

/// The venue chrome: the pond swell `FUN_801D03B0` (over the SCUS sine table
/// against the venue host's own table), the panel frame `FUN_801D74B0`, the
/// camera reset `FUN_801D78C0` and the splash burst `FUN_801D7A5C`.
mod chrome {
    use super::*;
    use legaia_engine_fishing::fishing_chrome::{
        centred_panel, splash_burst, venue_camera_reset, water_swell,
    };
    use psx_retail_exec::A3;

    const SWELL: u32 = 0x801D_03B0;
    const PANEL: u32 = 0x801D_74B0;
    const CAMERA: u32 = 0x801D_78C0;
    const SPLASH: u32 = 0x801D_7A5C;

    #[test]
    fn the_pond_swells_as_retail_swells() {
        differential!(prot(972, SWELL));
        let Some(mut cpu) = rig() else {
            eprintln!("[skip] LEGAIA_DISC_BIN unset");
            return;
        };
        const ANGLE: u32 = 0x801D_9118;
        const LADDER: u32 = 0x1F80_035C;
        // The shared table `*_DAT_8007B81C` points at: the SCUS sine.
        cpu.mem.wr32(0x8007_B81C, 0x8007_0A2C);
        let table = legaia_engine_minigame_scenes::fishing_venue::swell_sine_table();
        let mut rng = Rng(0x5357_454C);
        for round in 0..20_000 {
            let angle = match rng.below(3) {
                0 => rng.below(0x1000) as i32,
                1 => rng.below(0x100_0000) as i32,
                _ => rng.next() as i32,
            };
            let step = 1 + rng.below(3) as i32;
            cpu.mem.wr32(ANGLE, angle as u32);
            cpu.mem.wr8(0x1F80_0393, step as u8);
            cpu.mem.wr16(LADDER, 0x7777);
            assert_eq!(cpu.call(SWELL, &[]), Stop::Returned);
            let retail = (
                [0, 2, 4, 6].map(|o| cpu.mem.rd16(LADDER + o) as i16),
                cpu.mem.rd32(ANGLE) as i32,
            );
            let (swell, next) = water_swell(table, angle, step);
            assert_eq!(
                retail,
                (swell.rungs, next),
                "round {round} angle {angle:#x}"
            );
        }
    }

    #[test]
    fn the_panel_frame_lands_where_retail_puts_it() {
        differential!(prot(972, PANEL));
        let Some(mut cpu) = rig() else {
            eprintln!("[skip] LEGAIA_DISC_BIN unset");
            return;
        };
        let boxes = Rc::new(RefCell::new(Vec::new()));
        let sink = boxes.clone();
        cpu.stub(0x8003_4B6C, 0);
        cpu.hook(0x8002_C69C, move |r, _| {
            sink.borrow_mut().push((
                r.r[A0] as i16,
                r.r[A1] as i16,
                r.r[A2] as i16,
                r.r[A3] as i16,
            ));
        });
        let mut rng = Rng(0x5041_4E45);
        for round in 0..20_000 {
            let cx = rng.below(400) as i16 - 40;
            let y = rng.below(300) as i16 - 30;
            let w = rng.below(300) as i16 - [0, 20][rng.below(2) as usize];
            let h = rng.below(200) as i16;
            boxes.borrow_mut().clear();
            let args = [
                cx as i32 as u32,
                y as i32 as u32,
                w as i32 as u32,
                h as i32 as u32,
            ];
            assert_eq!(cpu.call(PANEL, &args), Stop::Returned);
            let port: Vec<_> = centred_panel(cx, y, w, h)
                .map(|p| (p.x, p.y, p.w, p.h))
                .into_iter()
                .collect();
            assert_eq!(*boxes.borrow(), port, "round {round}");
        }
    }

    #[test]
    fn the_venue_camera_resets_as_retail_resets_it() {
        differential!(prot(972, CAMERA));
        let Some(mut cpu) = rig() else {
            eprintln!("[skip] LEGAIA_DISC_BIN unset");
            return;
        };
        const ROT: u32 = 0x8007_B790;
        const TR: u32 = 0x8008_40B8;
        cpu.mem.load(ROT, &[0x55; 6]);
        cpu.mem.load(TR, &[0x66; 12]);
        assert_eq!(cpu.call(CAMERA, &[]), Stop::Returned);
        let r = venue_camera_reset();
        assert_eq!(
            (
                [0, 2, 4].map(|o| cpu.mem.rd16(ROT + o) as i16),
                cpu.mem.rd32(TR) as i32,
                cpu.mem.rd32(TR + 4),
                cpu.mem.rd32(TR + 8) as i32,
            ),
            (r.rot, r.tr_x, 0x6666_6666, r.tr_z),
            "the reset leaves TR.y alone"
        );
    }

    #[test]
    fn the_splash_bursts_as_retail_bursts() {
        differential!(prot(972, SPLASH));
        let Some(mut cpu) = rig() else {
            eprintln!("[skip] LEGAIA_DISC_BIN unset");
            return;
        };
        const PARTS: u32 = 0x8015_0000;
        let spawned = Rc::new(RefCell::new(Vec::<(u32, [u32; 4])>::new()));
        let sink = spawned.clone();
        cpu.hook(SPAWN, move |r, _| {
            let mut s = sink.borrow_mut();
            let part = PARTS + s.len() as u32 * 0x100;
            s.push((part, [r.r[A0], r.r[A1], r.r[A2], r.r[A3]]));
            r.r[V0] = part;
        });
        let mut rng = Rng(0x5350_4C41);
        for round in 0..20_000 {
            let (px, py) = (rng.below(0x200) as u16, rng.below(0x200) as u16);
            let (sx, sy) = (rng.below(0x200) as u16, rng.below(0x200) as u16);
            for p in 0..3u32 {
                let part = PARTS + p * 0x100;
                for o in (0..0x100).step_by(4) {
                    cpu.mem.wr32(part + o, 0);
                }
                cpu.mem.wr16(part + 0x14, px);
                cpu.mem.wr16(part + 0x16, py);
                cpu.mem.wr16(part + 0x80 + 0x34, sx);
                cpu.mem.wr16(part + 0x80 + 0x36, sy);
            }
            let (x, y, sprite) = (
                rng.below(0x400) as i16,
                rng.below(0x400) as i16,
                rng.next() as u16,
            );
            let packed = (rng.below(0x2000) as i32) & 0x1FFF;
            spawned.borrow_mut().clear();
            let args = [
                x as i32 as u32,
                y as i32 as u32,
                u32::from(sprite),
                packed as u32,
            ];
            assert_eq!(cpu.call(SPLASH, &args), Stop::Returned);
            let port = splash_burst(x, y, sprite, packed);
            for (i, p) in port.iter().enumerate() {
                let (part, args) = spawned.borrow()[i];
                let (bx, by, off) = if p.sub_block {
                    (sx, sy, 0x80 + 0x34)
                } else {
                    (px, py, 0x14)
                };
                let retail = (
                    args,
                    cpu.mem.rd16(part + off) as i16,
                    cpu.mem.rd16(part + off + 2) as i16,
                    (
                        cpu.mem.rd32(part + 0x80 + 0x20),
                        cpu.mem.rd32(part + 0x80 + 0x24),
                    ),
                );
                let ported = (
                    [
                        p.x as i32 as u32,
                        p.y as i32 as u32,
                        u32::from(p.sprite_id),
                        p.scale as u32,
                    ],
                    (i32::from(bx as i16) + p.nudge.0) as i16,
                    (i32::from(by as i16) + p.nudge.1) as i16,
                    p.rot,
                );
                assert_eq!(retail, ported, "round {round} part {i} packed {packed:#x}");
            }
        }
    }

    /// The float's actor wrapper `FUN_801D70EC` over generated floor buffers,
    /// with the overlay's height solver `FUN_801D6028` and step-layer lookup
    /// `FUN_801D79E0` live beneath it, against `float_actor_tick`; and the
    /// solver and the lookup called on their own against `ground_height` and
    /// `step_patch_in_layer`. Positions stay on the `0x80`-cell grid: past it
    /// retail wraps the row index and the port reads an empty cell.
    #[test]
    fn the_float_settles_where_retail_settles_it() {
        differential!(prot(972, FLOAT), prot(972, SOLVER), prot(972, LOOKUP));
        use legaia_engine_field::minigame_floor::{
            FloorGrid, STEP_LAYER_KIND, ground_height, step_patch_in_layer,
        };
        use legaia_engine_fishing::fishing_chrome::float_actor_tick;
        let Some(mut cpu) = rig() else {
            eprintln!("[skip] LEGAIA_DISC_BIN unset");
            return;
        };
        const FLOAT: u32 = 0x801D_70EC;
        const SOLVER: u32 = 0x801D_6028;
        const LOOKUP: u32 = 0x801D_79E0;
        const MAP: u32 = 0x8010_0000;
        const LADDER: u32 = 0x1F80_035C;
        const ACTOR: u32 = 0x8014_0000;
        cpu.stub(0x8002_04F8, 0);
        cpu.mem.wr32(0x1F80_03EC, MAP);
        let mut rng = Rng(0x464C_4F41);
        let (mut stepped, mut blended, mut found) = (0, 0, 0);
        let port_found = |layer: &[u8], gx: u32, gz: u32| {
            step_patch_in_layer(layer, gx as i32, gz as i32).is_some()
        };
        for map in 0..40 {
            let tiers = 1 + rng.below(16);
            let mut buf: Vec<u8> = (0..0x14000).map(|_| rng.next() as u8).collect();
            // The tier nibbles: a few tiers in patches.
            for b in &mut buf[..0x8000] {
                *b = (*b & 0xF0) | (rng.below(tiers) as u8);
            }
            // Both step layers: the kind-2 descriptor, then records near the
            // probed cells.
            for layer in [0x10000usize, 0x12000] {
                let block = &mut buf[layer..layer + 0x2000];
                block[..0x40].fill(0);
                let hdr = STEP_LAYER_KIND * 4;
                let count = rng.below(40) as i16;
                block[hdr + 2..hdr + 4].copy_from_slice(&0x40i16.to_le_bytes());
                block[hdr + 4..hdr + 6].copy_from_slice(&count.to_le_bytes());
                for i in 0..count as usize {
                    let r = 0x40 + i * 4;
                    block[r] = rng.below(0x80) as u8;
                    block[r + 1] = rng.below(0x80) as u8;
                }
            }
            cpu.mem.load(MAP, &buf);
            let ramp: Vec<i16> = (0..16).map(|_| rng.below(0x800) as i16 - 0x600).collect();
            for (i, &h) in ramp.iter().enumerate() {
                cpu.mem.wr16(LADDER + i as u32 * 2, h as u16);
            }
            for round in 0..2000 {
                let x = rng.below(0x3F80) as i16;
                let z = rng.below(0x3F80) as i16;
                let flags = [0, 0x2, 0x0080_0002, 0x8000_0000, rng.next()][rng.below(5) as usize];
                cpu.mem.wr16(ACTOR + 0x14, x as u16);
                cpu.mem.wr16(ACTOR + 0x18, z as u16);
                cpu.mem.wr32(ACTOR + 0x10, flags);
                assert_eq!(cpu.call(FLOAT, &[ACTOR]), Stop::Returned);
                let retail = (
                    cpu.mem.rd16(ACTOR + 0x16) as i16,
                    cpu.mem.rd32(ACTOR + 0x10),
                );
                let port = float_actor_tick(FloorGrid::new(&buf), x, z, flags, &ramp);
                assert_eq!(
                    retail,
                    (port.y, port.flags),
                    "map {map} round {round} x {x:#x} z {z:#x} flags {flags:#x}"
                );
                // The solver alone: its return and the flag word it keeps.
                cpu.mem.wr32(ACTOR + 0x10, flags);
                assert_eq!(cpu.call(SOLVER, &[ACTOR]), Stop::Returned);
                let grid = FloorGrid::new(&buf);
                let g = ground_height(grid, x, z, flags, &ramp, |gx, gz| grid.step_patch(gx, gz));
                assert_eq!(
                    (cpu.regs.r[V0] as i16, cpu.mem.rd32(ACTOR + 0x10)),
                    (g.height as i16, g.flags),
                    "solver: map {map} round {round}"
                );
                // The lookup alone, on one layer.
                let layer = [0x10000u32, 0x12000][rng.below(2) as usize];
                let count = i16::from_le_bytes([
                    buf[layer as usize + STEP_LAYER_KIND * 4 + 4],
                    buf[layer as usize + STEP_LAYER_KIND * 4 + 5],
                ]) as u32;
                let (gx, gz) = if count > 0 && rng.below(2) == 0 {
                    let r = layer as usize + 0x40 + rng.below(count) as usize * 4;
                    (u32::from(buf[r]), u32::from(buf[r + 1]))
                } else {
                    (rng.below(0x80), rng.below(0x80))
                };
                found += u32::from(port_found(&buf[layer as usize..], gx, gz));
                let args = [STEP_LAYER_KIND as u32, gx, gz, MAP + layer];
                assert_eq!(cpu.call(LOOKUP, &args), Stop::Returned);
                let at = cpu.regs.r[V0];
                let retail = (at != 0).then(|| (cpu.mem.rd8(at + 2) as i8, cpu.mem.rd8(at + 3)));
                let port = step_patch_in_layer(&buf[layer as usize..], gx as i32, gz as i32)
                    .map(|p| (p.step, p.quadrants));
                assert_eq!(retail, port, "lookup: map {map} round {round} ({gx}, {gz})");
                let cell = FloorGrid::new(&buf).cell(i32::from(x >> 7), i32::from(z >> 7));
                stepped += u32::from(cell & 0x800 != 0);
                blended += u32::from(cell & 0x800 == 0);
            }
        }
        assert!(
            stepped > 10_000 && blended > 10_000 && found > 10_000,
            "{stepped} {blended} {found}"
        );
    }

    /// The tracked-point separation `FUN_801D765C`, with the SCUS normalise
    /// `FUN_8005AF0C` it calls answered from the script on both sides, against
    /// `tracked_point_separation`.
    #[test]
    fn the_tracked_points_part_as_retail_parts_them() {
        differential!(prot(972, SEPARATION));
        use legaia_engine_fishing::fishing_actors::{
            TRACKED_POINT_A_VA, TRACKED_POINT_B_VA, tracked_point_separation,
        };
        let Some(mut cpu) = rig() else {
            eprintln!("[skip] LEGAIA_DISC_BIN unset");
            return;
        };
        const SEPARATION: u32 = 0x801D_765C;
        let asked = Rc::new(std::cell::Cell::new((0u32, 0i32)));
        let a = asked.clone();
        cpu.hook(0x8005_AF0C, move |r, _| {
            let (_, answer) = a.get();
            a.set((r.r[A0], answer));
            r.r[V0] = answer as u32;
        });
        let mut rng = Rng(0x5345_5041);
        for round in 0..20_000 {
            let p: [i16; 4] = std::array::from_fn(|_| rng.next() as i16 >> rng.below(8));
            let answer = match rng.below(3) {
                0 => -(rng.below(0x1000) as i32),
                _ => rng.below(0x10_0000) as i32,
            };
            asked.set((0, answer));
            cpu.mem.wr16(TRACKED_POINT_A_VA, p[0] as u16);
            cpu.mem.wr16(TRACKED_POINT_A_VA + 4, p[1] as u16);
            cpu.mem.wr16(TRACKED_POINT_B_VA, p[2] as u16);
            cpu.mem.wr16(TRACKED_POINT_B_VA + 4, p[3] as u16);
            assert_eq!(cpu.call(SEPARATION, &[]), Stop::Returned);
            let mut port_asked = 0;
            let port = tracked_point_separation((p[0], p[1]), (p[2], p[3]), |sq| {
                port_asked = sq;
                answer
            });
            assert_eq!(
                (cpu.regs.r[V0] as i32, asked.get().0 as i32),
                (port, port_asked),
                "round {round} points {p:?}"
            );
        }
    }
}

/// The venue hub's main menu `FUN_801D0474` with its draws stubbed, against
/// `FishingMenu::tick`: the cursor's snapping wrap, the cancel, the confirm's
/// row states, the lure-index snapshot and the leave latch. The screen's pad
/// word (`0x801D90D8`, the moves and the cancel) and the frame's edge word
/// (`0x8007B874`, the confirm) carry one press.
#[test]
fn the_hub_menu_picks_as_retail_picks() {
    differential!(prot(972, MENU));
    use legaia_engine_fishing::fishing::{FISHING_MENU_ROW_STATES, FishingMenu};
    let Some(mut cpu) = rig() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    const MENU: u32 = 0x801D_0474;
    const CURSOR: u32 = 0x801D_912C;
    const STATE: u32 = 0x801D_926C;
    const SFX: u32 = 0x8007_B6D8;
    const SNAPSHOT: u32 = 0x801D_90DC;
    const LURE: u32 = 0x8008_4450;
    const EXIT: u32 = 0x801D_90CC;
    const LOADING: u32 = 0x8007_BC20;
    for va in [0x8003_6888, 0x8002_C488, 0x801D_74B0] {
        cpu.stub(va, 0);
    }
    let mut rng = Rng(0x4D45_4E55);
    let mut rows = [0u32; 5];
    for round in 0..50_000 {
        let cursor = [0, 1, 2, 3, 4, -1, 5, rng.below(5) as i32][rng.below(8) as usize];
        let pad =
            [0u16, 0x20, 0x01, 0x1000, 0x4000, 0x40, 0x04, 0x5000, 0x1040][rng.below(9) as usize];
        let interactive = rng.below(4) != 0;
        let lure = rng.below(3);
        cpu.mem.wr32(CURSOR, cursor as u32);
        cpu.mem.wr32(0x801D_90D8, u32::from(pad));
        cpu.mem.wr32(0x8007_B874, u32::from(pad));
        cpu.mem.wr32(STATE, 0xEE);
        cpu.mem.wr16(SFX, 0);
        cpu.mem.wr32(SNAPSHOT, 0xDD);
        cpu.mem.wr32(LURE, lure);
        cpu.mem.wr32(EXIT, 0);
        cpu.mem.wr32(LOADING, 1);
        assert_eq!(cpu.call(MENU, &[u32::from(interactive)]), Stop::Returned);
        let mut m = FishingMenu { cursor };
        let t = m.tick(pad, interactive);
        let retail = (
            cpu.mem.rd32(CURSOR) as i32,
            (cpu.mem.rd32(STATE) != 0xEE).then(|| cpu.mem.rd32(STATE)),
            (cpu.mem.rd16(SFX) != 0).then(|| cpu.mem.rd16(SFX)),
            cpu.mem.rd32(SNAPSHOT) != 0xDD,
            cpu.mem.rd32(EXIT) == 1 && cpu.mem.rd32(LOADING) == 0,
        );
        let port = (
            m.cursor,
            t.next_state,
            t.sfx,
            t.snapshot_points,
            t.leave_venue,
        );
        assert_eq!(
            retail, port,
            "round {round} cursor {cursor} pad {pad:#x} interactive {interactive}"
        );
        if t.snapshot_points {
            assert_eq!(cpu.mem.rd32(SNAPSHOT), lure);
        }
        if let Some(s) = t.next_state.filter(|_| pad & 0x44 != 0) {
            rows[FISHING_MENU_ROW_STATES
                .iter()
                .position(|&r| r == s)
                .unwrap()] += 1;
        }
    }
    assert!(rows.iter().all(|&n| n > 300), "{rows:?}");
}

/// The pre-hook tick `FUN_801D2050` past its spawn arms (the spawn counter
/// `0x801D9294` parked at `2`), over generated actor positions, print flags
/// and held pads: its debug readout's gate against `debug_readout_visible` and
/// the tile pair it prints (`FUN_8001A068`'s second and third arguments)
/// against `debug_tile`. Its first-frame camera seed is held to `CAMERA_INIT`.
#[test]
fn the_pre_hook_readout_matches_retail() {
    use legaia_engine_fishing::fishing_actors::{CAMERA_INIT, debug_readout_visible, debug_tile};
    const PRE_HOOK: u32 = 0x801D_2050;
    const PRINT: u32 = 0x8001_A068;
    const SKY: u32 = 0x801D_24EC;
    const SPAWN_COUNT: u32 = 0x801D_9294;
    const PRINT_FLAG: u32 = 0x8007_B9B0;
    const PAD_HELD: u32 = 0x8007_B850;
    const CAMERA_SEED: u32 = 0x8008_4044;
    const ACTOR: u32 = 0x8012_0000;
    differential!(prot(972, PRE_HOOK));
    let Some(mut cpu) = rig() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let prints = Rc::new(RefCell::new(Vec::<(u32, u32)>::new()));
    let p = prints.clone();
    cpu.hook(PRINT, move |r, _| p.borrow_mut().push((r.r[A1], r.r[A2])));
    cpu.stub(SKY, 0);
    let mut rng = Rng(0x5052_4548);
    let mut shown = 0u32;
    for case in 0..4000 {
        let first = case % 7 == 0;
        cpu.mem.wr16(ACTOR + 0x1A, u16::from(!first));
        cpu.mem.wr32(ACTOR + 0x10, rng.next());
        let (x, z) = (rng.next() as i16, rng.next() as i16);
        cpu.mem.wr16(ACTOR + 0x14, x as u16);
        cpu.mem.wr16(ACTOR + 0x18, z as u16);
        cpu.mem.wr32(SPAWN_COUNT, 2);
        let flag = rng.below(2) == 1;
        let pad = rng.next() as u16;
        cpu.mem
            .wr32(PRINT_FLAG, u32::from(flag) * (1 + rng.below(9)));
        cpu.mem.wr32(PAD_HELD, u32::from(pad));
        cpu.mem.wr32(CAMERA_SEED, 0);
        prints.borrow_mut().clear();
        assert_eq!(cpu.call(PRE_HOOK, &[ACTOR]), Stop::Returned, "case {case}");
        let prints = prints.borrow();
        if debug_readout_visible(flag, pad) {
            assert_eq!(prints.len(), 2, "case {case}: both readout lines");
            let want = (debug_tile(x) as u32, debug_tile(z) as u32);
            assert_eq!(prints[0], want, "case {case}: tile of ({x}, {z})");
            shown += 1;
        } else {
            assert!(prints.is_empty(), "case {case}: readout hidden");
        }
        if first {
            let cam = (
                cpu.mem.rd16(CAMERA_SEED) as i16,
                cpu.mem.rd16(CAMERA_SEED + 2) as i16,
            );
            assert_eq!(cam, CAMERA_INIT, "case {case}: camera seed");
        }
    }
    assert!(shown > 500, "only {shown} readouts");
}

/// The lead's tick `FUN_801D2050` through the spawn counter's first two
/// steps: at `0` his wander (`FUN_801D2278`) runs only while his `+0x10` bit
/// `0x80000` is clear, the gate `VenueCamera::cast_press` closes; at `1` it
/// spawns the landed fish's body with the model, clip and scale `CatchFish`
/// names, and the counter steps on.
///
/// Species `8`'s body also takes a one-slot morph (`+0x6C`, `+0xB0`, `+0xB8`,
/// `+0xC8`, `0x801D21A4..0x801D21D0`), which the scene kernel holds
/// (`engine-minigame-scenes::fishing_catch::morph_weight`).
#[test]
fn the_leads_tick_wanders_then_spawns_the_landed_fish() {
    use legaia_engine_fishing::fishing_actors::{
        CatchFish, CatchFishPlace, FishCamera, VenueCamera,
    };
    const TICK: u32 = 0x801D_2050;
    const SPAWN_COUNT: u32 = 0x801D_9294;
    const SPECIES: u32 = 0x801D_91CC;
    const SCALE: u32 = 0x801D_9108;
    const MODEL_BASE: u32 = 0x8007_B6F8;
    const BODY_SPAWN: u32 = 0x8002_4C88;
    const ACTOR: u32 = 0x8012_0000;
    const BODY: u32 = 0x8012_1000;
    differential!(prot(972, TICK));
    let Some(mut cpu) = rig() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let wandered = Rc::new(Cell::new(0u32));
    let w = wandered.clone();
    cpu.hook(WANDER, move |_, _| w.set(w.get() + 1));
    let spawned = Rc::new(Cell::new(None::<u16>));
    let sp = spawned.clone();
    cpu.hook(BODY_SPAWN, move |r, m| {
        sp.set(Some(m.rd16(r.r[A1] + 4)));
        r.r[V0] = BODY;
    });
    // The lead's idle, his clip step and the sky strip.
    for va in [0x801D_6028, 0x8002_04F8, 0x801D_24EC] {
        cpu.stub(va, 0);
    }
    cpu.mem.wr32(0x8007_B9B0, 0);
    let mut rng = Rng(0x4C45_4144);
    let (mut held, mut free) = (0, 0);
    for case in 0..2000 {
        cpu.mem.load(BODY, &[0u8; 0x100]);
        cpu.mem.wr16(ACTOR + 0x1A, 1);
        let flags = rng.next();
        cpu.mem.wr32(ACTOR + 0x10, flags);
        let species = rng.below(10);
        let scale = 0x400 + rng.below(0x700) as u16;
        let base = rng.below(0x40) as u16;
        cpu.mem.wr32(SPECIES, species);
        cpu.mem.wr32(SCALE, u32::from(scale));
        cpu.mem.wr16(MODEL_BASE, base);

        cpu.mem.wr32(SPAWN_COUNT, 0);
        wandered.set(0);
        assert_eq!(cpu.call(TICK, &[ACTOR]), Stop::Returned, "case {case}");
        let mut cam = VenueCamera::default();
        cam.reset();
        if flags & 0x8_0000 != 0 {
            cam.cast_press();
            held += 1;
        } else {
            free += 1;
        }
        let before = cam.rot[1];
        cam.lead_publish(FishCamera {
            yaw: before.wrapping_add(1),
            translation: (0, 0, 0),
            pitch_term: 0,
        });
        assert_eq!(
            wandered.get() == 1,
            cam.rot[1] != before,
            "case {case}: the wander under flags {flags:#x}"
        );
        assert_eq!(cpu.mem.rd32(SPAWN_COUNT), 0, "case {case}");

        cpu.mem.wr32(SPAWN_COUNT, 1);
        spawned.set(None);
        assert_eq!(cpu.call(TICK, &[ACTOR]), Stop::Returned, "case {case}");
        let fish = CatchFish {
            species: species as usize,
            scale,
            place: CatchFishPlace::World([0; 3]),
        };
        assert_eq!(
            (
                spawned.get(),
                cpu.mem.rd16(BODY + 0x5C) as usize,
                cpu.mem.rd16(BODY + 0x72)
            ),
            (
                Some(base + fish.model() as u16),
                fish.clip_record() + 1,
                fish.scale
            ),
            "case {case}: species {species}'s body"
        );
        assert_eq!(cpu.mem.rd32(SPAWN_COUNT), 2, "case {case}: the step");
    }
    assert!(held > 500 && free > 500, "{held} {free}");
}
