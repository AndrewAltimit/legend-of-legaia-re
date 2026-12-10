//! Battle frames priced by unit off library states, and the derived table
//! (`legaia_engine_battle_loop::derived_cost`) held against them.
//!
//! `PartRunner` resumes a battle state and times every part of each frame
//! (each dispatcher primitive by its leaf and fate, each group and call, each
//! body draw and its objects, the grid, the template tick, the walker visit by
//! visit, the mesh builds, the part ticks), each part's own cycles with its
//! nested parts taken out. The table prices the same units; the frame's ring
//! entry (the pacer's CPU word, interrupt-free here) is what the sum must
//! reproduce.

use crate::common::{library_state, resident_is_retail};
use legaia_engine_battle_loop::derived_cost as dc;
use legaia_engine_battle_loop::frame_clock as fc;
use psx_retail_exec::PCSX_CYCLES_PER_HBLANK;
use psx_retail_exec::battle_cost::{DISPATCHER, FrameParts, Part, PartRunner, PrimFate};

const BODY_DRAW: u32 = 0x8004_8A08;
const GRID: u32 = 0x801D_02C0;
const TEMPLATE_TICK: u32 = 0x8004_DA00;
const WALKER: u32 = 0x801E_0080;
const ME_DECODE: u32 = 0x8002_B28C;
const TMD_RENDER: u32 = 0x8002_735C;

/// `(label, fingerprint)`: a lone attacker, an enemy breath, a ground cast
/// with a hundred pool children, full-party strikes and arts, a summoner's
/// cast, a crowded strike.
const STATES: &[(&str, &str)] = &[
    (
        "party_basic_attack_vs_gobu_gobu",
        "658af41bc58b055801090f4fc91f7b4311b87aa9d505f49b94342e21bb0543f6",
    ),
    (
        "battle_rikuroa_caruban_fire_breath_mid_cast",
        "3d8836bfd265c92fc204e88a64b6dbc59f626da0cd020bc9edf6105eee0c7aa8",
    ),
    (
        "battle_nilboa_rock_lizard_earthquake_mid_cast",
        "cc764ffdeb492498e0cd4baba1484916a7e72b5fa3b2cd5d973e45d6d67a253e",
    ),
    (
        "battle_jou_gimard_v3_strike",
        "616bffb8fc47870f5e93805a7f3496a98d81f27fb230fe2b6840eee5c3f8f0c3",
    ),
    (
        "battle_jou_party_vahn_chain_open",
        "a99eef4667a4f42fa3918c2f4876c1b292696c871f07454a54ee868e496c8f0f",
    ),
    (
        "battle_jou_party_vahn_tri_somersault_super_open",
        "bfbe7535d122494ef15495c084ed312f49a48344b6aec71e29cfb4eb242126a8",
    ),
    (
        "battle_jou_cort_181_strike",
        "56c4635113e779df5b6efd693ef63edf53fdecec03237f4f87263b4418c9028e",
    ),
    (
        "battle_chitei2_gilium_thunder_storm_mid_cast",
        "387391845c741f7abdc1472fe60474ed8bd20707074f55c9dab36d3d2e42c8dd",
    ),
    (
        "battle_dohaty_dohati_strike",
        "d92c74786152c5360d264d993eaa23da155fe04e0f93e4a69c99587ea03c8d43",
    ),
    (
        "battle_noaru_songi_strike",
        "5bc174d4d66c19a5b780e415a2ebb7500d0b7072f9028ce4bebc8aa997b896b2",
    ),
];

/// The table's price of one frame's units, in cycles (`None` for a frame
/// that holds a unit the table does not price by count: an art's `"ME"`
/// decode, a floor-clipped walk).
fn derived_cycles(f: &FrameParts) -> Option<u64> {
    if f.get(Part::Call(ME_DECODE)).0 > 0 || f.get(Part::Call(TMD_RENDER)).0 > 0 {
        return None;
    }
    let n = |p: Part| f.get(p).0;
    let objects = |p: Part| f.objects.get(&p).copied().unwrap_or(0);
    let linked = |va: u32| f.linked.get(&va).copied().unwrap_or(0).max(0) as u64;
    let c = |v: u32| u64::from(v);
    let bodies = n(Part::Call(BODY_DRAW));
    let mut s = c(dc::FRAME_BASE_CYCLES) + bodies * c(dc::FRAME_BASE_BODY_CYCLES);
    for (p, &(visits, _)) in &f.parts {
        if let Part::Prim(leaf, fate) = *p {
            let l = dc::leaf_cost(leaf)?;
            let per = match fate {
                PrimFate::Linked => l.linked,
                PrimFate::OffScreen => l.off_screen,
                PrimFate::Culled => l.culled,
            };
            s += visits * c(per);
        }
    }
    s += n(Part::Group) * c(dc::DISPATCH_GROUP_CYCLES);
    s += n(Part::Call(DISPATCHER)) * c(dc::DISPATCH_CALL_CYCLES);
    s += bodies * c(dc::BODY_DRAW_CYCLES)
        + objects(Part::Call(BODY_DRAW)) * c(dc::BODY_OBJECT_CYCLES);
    s += objects(Part::GhostDraw) * c(dc::GHOST_OBJECT_CYCLES);
    s += n(Part::Call(0x8004_998C)) * c(dc::KEYFRAME_DECODE_CYCLES);
    s += n(Part::Call(0x8004_80D8)) * c(dc::DRAW_TICK_CYCLES);
    s += n(Part::Call(0x8004_9348)) * c(dc::GHOST_WALK_CYCLES);
    s += n(Part::Call(0x8001_ADA4)) * c(dc::ACTOR_DRAW_CYCLES);
    s += n(Part::Call(0x8002_1DF4)) * c(dc::PART_TICK_CYCLES);
    for &(shape, segments) in &f.builds {
        s += if shape == 0 {
            c(dc::MESH_BUILD_CYCLES) + u64::from(segments) * c(dc::MESH_BUILD_SEGMENT_CYCLES)
        } else {
            c(dc::MESH_BUILD_SHAPE3_CYCLES)
        };
    }
    if n(Part::Call(GRID)) > 0 {
        s += c(dc::GRID_FIXED_CYCLES) + linked(GRID) / 4 * c(dc::GRID_CELL_CYCLES);
    }
    s += linked(TEMPLATE_TICK) * c(dc::TEMPLATE_TICK_PACKET_CYCLES);
    s += n(Part::Call(WALKER)) * c(dc::WALKER_CALL_CYCLES)
        + u64::from(f.sweeps) * c(dc::WALKER_SWEEP_CYCLES)
        + n(Part::ChildStep) * c(dc::CHILD_STEP_CYCLES)
        + f.overrun_advances * c(dc::CHILD_OVERRUN_ADVANCE_CYCLES)
        + n(Part::ChildDraw) * c(dc::CHILD_DRAW_CYCLES);
    Some(s)
}

#[test]
fn the_derived_table_reproduces_the_battle_frames() {
    not_a_differential!(
        "prices retail battle frames by unit off library states against the derived table; compares no port"
    );
    let mut ran = 0;
    let mut sq = 0.0;
    let mut frames = 0usize;
    // Walker visit totals over every state: (step visits, cycles), (draws,
    // cycles), (overrun advances, cycles).
    let mut walk = [(0u64, 0u64); 3];
    for (label, fp) in STATES {
        let Some(state) = library_state(fp) else {
            continue;
        };
        for va in [DISPATCHER, BODY_DRAW] {
            assert!(
                resident_is_retail(&state, va, None),
                "{label}: FUN_{va:08X} is not the retail image's"
            );
        }
        let mut run = PartRunner::new(&state).unwrap_or_else(|e| panic!("{label}: {e}"));
        let (mut ring, mut derived, mut n) = (0.0, 0.0, 0.0);
        for _ in 0..4 {
            let f = run.frame().unwrap_or_else(|e| panic!("{label}: {e}"));
            for (i, p) in [Part::ChildStep, Part::ChildDraw, Part::ChildOverrun]
                .iter()
                .enumerate()
            {
                let (v, cy) = f.get(*p);
                walk[i].0 += if i == 2 { f.overrun_advances } else { v };
                walk[i].1 += cy;
            }
            // A clamped entry (`0x2BC`) is not the frame's work.
            if f.ring >= 0x2BC {
                continue;
            }
            let Some(d) = derived_cycles(&f) else {
                continue;
            };
            let d = d as f64 / PCSX_CYCLES_PER_HBLANK;
            sq += (d - f64::from(f.ring)).powi(2);
            frames += 1;
            ring += f64::from(f.ring);
            derived += d;
            n += 1.0;
        }
        if n == 0.0 {
            continue;
        }
        let (ring, derived) = (ring / n, derived / n);
        eprintln!(
            "{label}: ring {ring:.1} derived {derived:.1} ({:+.1}%)",
            (derived - ring) / ring * 100.0
        );
        assert!(
            (derived - ring).abs() / ring <= 0.05,
            "{label}: ring {ring:.1} hblanks, derived {derived:.1}"
        );
        ran += 1;
    }
    if frames > 0 {
        let rms = (sq / frames as f64).sqrt();
        eprintln!("{ran} states, {frames} frames, rms {rms:.1} hblanks");
        assert!(rms < 20.0, "rms {rms:.1}");
    }
    // The walker's visits read the branch prices the random-walk fit gave
    // (`frame_clock::EFFECT_WALK_*`): a countdown or one advance against
    // the fit's `157` / `166`, an overrun advance against `149`, a draw
    // against `652`.
    let mean = |(v, c): (u64, u64)| c as f64 / v.max(1) as f64;
    if walk[1].0 > 100 {
        let near = |got: f64, want: u32| (got - f64::from(want)).abs() / f64::from(want) <= 0.1;
        assert!(
            near(mean(walk[0]), fc::EFFECT_WALK_CHILD_WAIT_CYCLES),
            "step {}",
            mean(walk[0])
        );
        assert!(
            near(mean(walk[1]), fc::EFFECT_WALK_DRAWN_CYCLES),
            "draw {}",
            mean(walk[1])
        );
        assert!(
            near(mean(walk[2]), fc::EFFECT_WALK_OVERRUN_CYCLES),
            "overrun {}",
            mean(walk[2])
        );
    }
    eprintln!("{ran} library states priced");
}

#[test]
fn each_leaf_path_costs_what_the_table_says() {
    not_a_differential!(
        "times the dispatcher's leaves per primitive off library states against the derived table; compares no port"
    );
    let mut sums: std::collections::BTreeMap<(u32, PrimFate), (u64, u64)> = Default::default();
    for (label, fp) in STATES.iter().take(4) {
        let Some(state) = library_state(fp) else {
            continue;
        };
        let mut run = PartRunner::new(&state).unwrap_or_else(|e| panic!("{label}: {e}"));
        for _ in 0..2 {
            let f = run.frame().unwrap_or_else(|e| panic!("{label}: {e}"));
            for (p, &(v, cy)) in &f.parts {
                if let Part::Prim(leaf, fate) = *p {
                    let e = sums.entry((leaf, fate)).or_default();
                    e.0 += v;
                    e.1 += cy;
                }
            }
        }
    }
    for ((leaf, fate), (v, cy)) in sums {
        if v < 200 {
            continue;
        }
        let l = dc::leaf_cost(leaf).unwrap_or_else(|| panic!("leaf {leaf:08X} not in the table"));
        let want = match fate {
            PrimFate::Linked => l.linked,
            PrimFate::OffScreen => l.off_screen,
            PrimFate::Culled => l.culled,
        };
        let got = cy as f64 / v as f64;
        assert!(
            (got - f64::from(want)).abs() / f64::from(want) <= 0.06,
            "leaf {leaf:08X} {fate:?}: {got:.1} cycles a primitive over {v}, table {want}"
        );
    }
}

/// A culled triangle leaves its leaf down one of two fixed paths: the winding
/// reject (`derived_cost::TRI_CULLED_CYCLES`), or past it to the near floor
/// (`TRI_NEAR_CULLED_CYCLES`, the leaves' weighted mean). A quad's winding
/// reject is `QUAD_CULLED_CYCLES`.
#[test]
fn a_culled_primitive_runs_the_winding_or_the_near_path() {
    not_a_differential!(
        "times the dispatcher leaves' culled passes off library states against the derived table; compares no port"
    );
    use psx_retail_exec::battle_cost::{BattleRunner, CONTEXTS, LeafProbe};
    let tri_leaf = |leaf: u32| dc::leaf_cost(leaf).is_some_and(|l| l.kind % 2 == 0);
    // (winding passes, their cycles), (near passes, their cycles).
    let (mut tw, mut tn, mut qw) = ((0u64, 0u64), (0u64, 0u64), (0u64, 0u64));
    for (label, fp) in STATES {
        let Some(state) = library_state(fp) else {
            continue;
        };
        let mut run =
            BattleRunner::new(&state, CONTEXTS).unwrap_or_else(|e| panic!("{label}: {e}"));
        let probe = LeafProbe::arm(&mut run.run);
        for _ in 0..2 {
            run.frame().unwrap_or_else(|e| panic!("{label}: {e}"));
            for v in probe.take() {
                if v.fate != PrimFate::Culled || dc::leaf_cost(v.leaf).is_none() {
                    continue;
                }
                let slot = match (tri_leaf(v.leaf), v.cycles > 100) {
                    (true, false) => &mut tw,
                    (true, true) => &mut tn,
                    (false, false) => &mut qw,
                    (false, true) => continue,
                };
                slot.0 += 1;
                slot.1 += v.cycles;
            }
        }
    }
    if tw.0 == 0 {
        return;
    }
    let mean = |(n, c): (u64, u64)| c as f64 / n.max(1) as f64;
    assert!(
        (mean(tw) - f64::from(dc::TRI_CULLED_CYCLES)).abs() <= 2.0,
        "winding {}",
        mean(tw)
    );
    assert!(
        (mean(qw) - f64::from(dc::QUAD_CULLED_CYCLES)).abs() <= 2.0,
        "quad winding {}",
        mean(qw)
    );
    if tn.0 > 100 {
        let want = f64::from(dc::TRI_NEAR_CULLED_CYCLES);
        assert!((mean(tn) - want).abs() / want <= 0.06, "near {}", mean(tn));
    }
}

/// `console_cost`'s leaf deltas and routine ratios on the same frames run on
/// both clocks, and the whole pass's: a console runs the battle frame at
/// about `.93` of PCSX-Redux's cycles, no routine at that figure.
#[test]
fn the_console_table_reads_the_console_clock() {
    not_a_differential!(
        "prices the same retail battle frames on two CPU clocks against the console table; compares no port"
    );
    use legaia_engine_battle_loop::console_cost as cc;
    let mut sums: std::collections::BTreeMap<Part, [u64; 3]> = Default::default();
    for (label, fp) in STATES {
        let Some(mut state) = library_state(fp) else {
            continue;
        };
        for clock in [0, 1] {
            state.console_clock = clock == 1;
            let mut run = PartRunner::new(&state).unwrap_or_else(|e| panic!("{label}: {e}"));
            for _ in 0..2 {
                // Each clock's own ring would part the two runs' steps.
                run.force_step(3);
                let f = run.frame().unwrap_or_else(|e| panic!("{label}: {e}"));
                for (p, &(v, cy)) in &f.parts {
                    let e = sums.entry(*p).or_default();
                    e[clock] += cy;
                    e[2] += if clock == 0 { v } else { 0 };
                }
            }
        }
    }
    if sums.is_empty() {
        return;
    }
    for (p, [pcsx, console, n]) in &sums {
        let Part::Prim(leaf, fate) = *p else { continue };
        if *n < 3000 {
            continue;
        }
        let row = dc::LEAF_COSTS
            .iter()
            .position(|l| l.entry == leaf)
            .unwrap_or_else(|| panic!("leaf {leaf:08X} not in the table"));
        let want = cc::LEAF_CONSOLE_DELTA[row][match fate {
            PrimFate::Linked => 0,
            PrimFate::OffScreen => 1,
            PrimFate::Culled => 2,
        }] as f64;
        let got = (*console as f64 - *pcsx as f64) / *n as f64;
        assert!(
            (got - want).abs() <= 14.0,
            "leaf {leaf:08X} {fate:?}: {got:.1} cycles over {n}, table {want}"
        );
    }
    for (va, want) in [
        (GRID, cc::milli::GRID),
        (BODY_DRAW, cc::milli::DRAWS),
        (0x8004_998C, cc::milli::DECODES),
        (0x8002_8158, cc::milli::BUILDS),
        (WALKER, cc::milli::WALKER),
        (TEMPLATE_TICK, cc::milli::HUD),
    ] {
        let [pcsx, console, _] = sums[&Part::Call(va)];
        let got = console as f64 * 1000.0 / pcsx as f64;
        assert!(
            (got - want as f64).abs() <= 60.0,
            "{va:08X}: {got:.0} thousandths, table {want}"
        );
    }
}

/// A state's own RAM seated as a frame image runs the pass the state runs.
#[test]
fn a_frame_image_runs_the_pass_it_stands_before() {
    not_a_differential!(
        "seats a retail frame's RAM on another state's registers; compares no port"
    );
    use psx_retail_exec::frame_runner::FrameRunner;
    use psx_retail_exec::pcsx_state::FRAME_END_WAIT;
    let (Some(state), Some(mut base)) = (library_state(STATES[4].1), library_state(STATES[5].1))
    else {
        return;
    };
    let mut run = FrameRunner::with_routines(&state, &[]);
    let budget = run.budget;
    assert_eq!(
        run.cpu.resume(state.pc, FRAME_END_WAIT, 1, budget),
        psx_retail_exec::Stop::Returned
    );
    let mut image = run.cpu.mem.read(0x8000_0000, 0x20_0000);
    image.extend(run.cpu.mem.read(0x1F80_0000, 0x400));
    let spent = |pc: u32, run: &mut FrameRunner| {
        let t = run.cpu.mem.clock;
        assert_eq!(
            run.cpu.resume(pc, 0x8001_74CC, 1, budget),
            psx_retail_exec::Stop::Returned
        );
        run.cpu.mem.clock - t
    };
    let own = spent(FRAME_END_WAIT, &mut run);
    base.seat_frame_image(&image).expect("the image seats");
    let mut seated = FrameRunner::with_routines(&base, &[]);
    let got = spent(base.pc, &mut seated);
    let parted = own.abs_diff(got);
    assert!(parted * 1000 < own, "own {own}, seated {got}");
}

/// The pad exchange's charge lands in each vertical blank's interrupt once,
/// and in no other interrupt (`FrameRunner::answer_pad_exchange`).
#[test]
fn the_pad_exchange_charges_each_blank_once() {
    not_a_differential!("prices the retail interpreter's own interrupts; compares no port");
    use psx_retail_exec::frame_runner::{FrameRunner, PAD_EXCHANGE_CYCLES};
    let Some(state) = library_state(STATES[3].1) else {
        return;
    };
    let blanks = |pad: bool| {
        let mut run = FrameRunner::with_routines(&state, &[]);
        run.take_interrupts();
        if pad {
            run.answer_pad_exchange();
        }
        let budget = run.budget;
        assert_eq!(
            run.cpu.resume(state.pc, 0x8001_74CC, 3, budget),
            psx_retail_exec::Stop::Returned
        );
        let log = run.cpu.irq_log.clone();
        log.iter()
            .map(|i| (i.bits & 1 != 0, i.cycles))
            .collect::<Vec<_>>()
    };
    let (plain, padded) = (blanks(false), blanks(true));
    assert_eq!(plain.len(), padded.len());
    assert!(plain.iter().filter(|b| b.0).count() >= 3);
    for (p, q) in plain.iter().zip(&padded) {
        assert_eq!(p.0, q.0);
        // The charge moves where later interrupts land by a few cycles.
        let want = if p.0 { PAD_EXCHANGE_CYCLES } else { 0 };
        assert!(
            (q.1 as i64 - p.1 as i64 - want as i64).abs() < 64,
            "plain {p:?}, padded {q:?}"
        );
    }
}
