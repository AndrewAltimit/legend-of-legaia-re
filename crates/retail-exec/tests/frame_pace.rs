//! The frame driver's pacing tail, `FUN_80016B6C` `0x8001703C..0x800171D8`,
//! against `engine_battle_loop::frame_clock::FrameCostRing::frame_end`: the
//! cost history `0x80084098`, its cursor `gp+0x440`, the step byte
//! `0x1F800393`, the step before it `0x1F800392` and the count handed to
//! `VSync`.
//!
//! The routine is entered at its head with the cue ring held off
//! (`gp+0x550`), so it falls to the ring loop's exit `0x80016EA4`; a hook
//! there steps over the draw-environment tail (GPU packets, two libgpu
//! calls) to the cost read `jal 0x800173BC` at `0x8001703C`, which is hooked
//! to return the scripted cost. `VSync` (`0x8005FB84`) and `DrawSync`
//! (`0x80058104`) are hooked, and the run stops at `0x800171DC`, past the
//! last store the law makes.

use crate::common::{Rng, scus_cpu};
use legaia_engine_battle_loop::frame_clock::{FrameCostRing, FramePace};
use psx_retail_exec::{A0, A1, RA, RETURN_SENTINEL, Stop, V0};
use std::cell::RefCell;
use std::rc::Rc;

const DRAIN: u32 = 0x8001_6B6C;
const DRAIN_LOOP_EXIT: u32 = 0x8001_6EA4;
const COST_READ_SITE: u32 = 0x8001_703C;
const COST_READ: u32 = 0x8001_73BC;
const DRAW_SYNC: u32 = 0x8005_8104;
const VSYNC: u32 = 0x8005_FB84;
const LAW_END: u32 = 0x8001_71DC;

const GP: u32 = 0x8007_B318;
const HISTORY: u32 = 0x8008_4098;
const CURSOR: u32 = GP + 0x440;
const FORCED: u32 = GP + 0x5D8;
const MODE: u32 = GP + 0x4CE;
const RING_HOLD: u32 = GP + 0x550;
const FLOOR: u32 = 0x8007_B9D8;
const PREV_STEP: u32 = 0x1F80_0392;
const STEP: u32 = 0x1F80_0393;

/// Costs on and beside every edge the law tests.
const EDGES: [i32; 16] = [
    0, 0xF0, 0xF1, 0x1FE, 0x1FF, 0x2BB, 0x2BC, 0x2BD, 0x2CF, 0x2D0, 0x2D1, 0x2D2, 0x400, 0x7FFF,
    0x1_0000, -5,
];

#[test]
fn the_frame_step_law_matches_retail() {
    differential!(scus(DRAIN));
    let Some(mut cpu) = scus_cpu() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let cost = Rc::new(RefCell::new(0i32));
    let waits: Rc<RefCell<Vec<u32>>> = Rc::new(RefCell::new(Vec::new()));
    cpu.hook(DRAIN_LOOP_EXIT, |r, _| r.r[RA] = COST_READ_SITE);
    let c = cost.clone();
    cpu.hook(COST_READ, move |r, _| r.r[V0] = *c.borrow() as u32);
    cpu.hook(DRAW_SYNC, |_, _| {});
    let w = waits.clone();
    cpu.hook(VSYNC, move |r, _| w.borrow_mut().push(r.r[A0]));
    cpu.hook(LAW_END, |r, _| r.r[RA] = RETURN_SENTINEL);

    // forced, mode off 0x10, floor raised, raw past the clamp at step 3, at step 4
    let mut reached = [0u32; 5];
    let mut steps = std::collections::BTreeSet::new();
    for seed in 0..200u64 {
        let mut rng = Rng(0x5354_4550 ^ seed);
        // Every fourth run is a cheap one, so the history can read step 1.
        let cheap = seed % 4 == 0;
        let entries: [i16; 16] = std::array::from_fn(|_| match rng.below(8) {
            0 => -(rng.below(40) as i16),
            _ if cheap => rng.below(0x80) as i16,
            1 => 0x2BC,
            _ => rng.below(0x2D0) as i16,
        });
        let cursor = rng.below(17) as u8;
        let (step0, prev0) = (rng.below(5) as u8, rng.below(5) as u8);
        for (i, e) in entries.iter().enumerate() {
            cpu.mem.wr16(HISTORY + i as u32 * 2, *e as u16);
        }
        cpu.mem.wr32(CURSOR, u32::from(cursor));
        cpu.mem.wr8(STEP, step0);
        cpu.mem.wr8(PREV_STEP, prev0);
        cpu.mem.wr32(RING_HOLD, 1);
        let mut ring = FrameCostRing::from_state(entries, cursor, step0, prev0);
        for frame in 0..40 {
            let raw = if cheap {
                rng.below(0x120) as i32
            } else if rng.below(3) == 0 {
                EDGES[rng.below(EDGES.len() as u32) as usize]
            } else {
                rng.below(0x340) as i32
            };
            let pace = FramePace {
                forced: [0, 0, 0, 0, 0, 0, 1, 2, 3, 0x102][rng.below(10) as usize],
                mode: [0x10, 0x10, 0x10, 0x10, 0, 0x11][rng.below(6) as usize],
                floor: [0, 1, 1, 1, 2, 3, 4, -1, 0x103][rng.below(9) as usize],
            };
            *cost.borrow_mut() = raw;
            cpu.mem.wr32(FORCED, pace.forced);
            cpu.mem.wr16(MODE, pace.mode as u16);
            cpu.mem.wr32(FLOOR, pace.floor as u32);
            waits.borrow_mut().clear();
            assert_eq!(cpu.call(DRAIN, &[]), Stop::Returned);

            let end = ring.frame_end(raw, pace);
            let at = format!("seed {seed} frame {frame} raw {raw:#x} {pace:?}");
            let retail: [i16; 16] =
                std::array::from_fn(|i| cpu.mem.rd16(HISTORY + i as u32 * 2) as i16);
            assert_eq!(retail, ring.entries(), "history, {at}");
            assert_eq!(
                cpu.mem.rd32(CURSOR),
                u32::from(ring.cursor()),
                "cursor, {at}"
            );
            assert_eq!(cpu.mem.rd8(STEP), end.step, "step, {at}");
            assert_eq!(cpu.mem.rd8(STEP), ring.step(), "stored step, {at}");
            assert_eq!(
                cpu.mem.rd8(PREV_STEP),
                ring.prev_step(),
                "step before, {at}"
            );
            assert_eq!(*waits.borrow(), vec![end.vsync_wait], "VSync count, {at}");

            let adaptive = pace.forced == 0 && pace.mode == 0x10;
            reached[0] += u32::from(pace.forced != 0);
            reached[1] += u32::from(pace.forced == 0 && pace.mode != 0x10);
            reached[2] +=
                u32::from(adaptive && i32::from(end.step) == pace.floor && pace.floor > 1);
            reached[3] += u32::from(adaptive && raw == 0x2D0 && pace.floor <= 3);
            reached[4] += u32::from(adaptive && raw >= 0x2D1);
            if adaptive && pace.floor <= 1 {
                steps.insert(end.step);
            }
        }
    }
    assert!(reached.iter().all(|&n| n > 20), "{reached:?}");
    assert_eq!(steps.into_iter().collect::<Vec<_>>(), vec![1, 2, 3, 4]);
}

/// The play-time counter `0x80084570`, after the ring loop: with the scratch
/// frame-flag word's bit `0x800` set (`0x80016EDC` falling through) the
/// driver adds the frame step `0x1F800393` to it (`0x80016EE4..0x80016EFC`),
/// and with the debug word `gp+0x3B8` zero, retail's value in every state,
/// it skips both debug prints (`0x80016EAC` / `0x80016EF8` taken). Play
/// takes those three directions every frame; the step-law test steps over
/// this stretch. The flag word's low half is the mode's INIT-row `param`
/// (`FUN_8001DCF8`), so each round seats a mode's word and holds the
/// counter's move to `GameMode::play_counter_runs` times the step, the gate
/// the engine's play clock (`World::count_play_tick`) counts under. A
/// non-zero `gp+0x3B8` (the debug menu's) prints through `0x8001A068`,
/// hooked, and moves nothing else.
#[test]
fn the_play_counter_counts_under_the_modes_flag_as_the_port_does() {
    use legaia_engine_mode::mode::{GameMode, TABLE};
    const PLAY_COUNTER: u32 = 0x8008_4570;
    const FLAGS: u32 = 0x1F80_0394;
    const DEBUG_PRINT_GATE: u32 = GP + 0x3B8;
    const DEBUG_MIRROR: u32 = GP + 0x3B4;
    const DEBUG_PRINT: u32 = 0x8001_A068;
    const COUNTER_END: u32 = 0x8001_6F98;
    differential!(scus(DRAIN));
    let Some(mut cpu) = scus_cpu() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let prints = Rc::new(RefCell::new(0u32));
    let p = prints.clone();
    cpu.hook(DEBUG_PRINT, move |_, _| *p.borrow_mut() += 1);
    cpu.hook(COUNTER_END, |r, _| r.r[RA] = RETURN_SENTINEL);
    let mut rng = Rng(0x504C_4159);
    let (mut counted, mut stood) = (0, 0);
    for round in 0..4000 {
        let mode = GameMode::from_index(rng.below(TABLE.len() as u32) as usize).expect("mode");
        // The map display keeps the field's word (its init runs no
        // `FUN_8001DCF8`).
        let row = if matches!(mode, GameMode::MapdispInit | GameMode::MapdispMode) {
            GameMode::MainInit.as_index()
        } else {
            mode.as_index() & !1
        };
        let flags = (rng.next() & 0xFFFF_0000) | (TABLE[row].param & 0xFFFF);
        let step = 1 + rng.below(4) as u8;
        let before = rng.next() & 0x00FF_FFFF;
        let debug = rng.below(8) == 0;
        cpu.mem.wr32(RING_HOLD, 1);
        cpu.mem.wr32(FLAGS, flags);
        cpu.mem.wr8(STEP, step);
        cpu.mem.wr32(PLAY_COUNTER, before);
        cpu.mem.wr32(DEBUG_PRINT_GATE, u32::from(debug));
        cpu.mem.wr32(DEBUG_MIRROR, 0);
        *prints.borrow_mut() = 0;
        assert_eq!(cpu.call(DRAIN, &[]), Stop::Returned, "round {round}");
        let runs = mode.play_counter_runs();
        let want = before + if runs { u32::from(step) } else { 0 };
        assert_eq!(
            cpu.mem.rd32(PLAY_COUNTER),
            want,
            "round {round}: {mode:?} flags {flags:#x} step {step}"
        );
        // The time print needs the counter's arm too.
        let want_prints = if debug { 1 + u32::from(runs) } else { 0 };
        assert_eq!(
            *prints.borrow(),
            want_prints,
            "round {round}: {mode:?} debug {debug}"
        );
        if runs {
            counted += 1;
        } else {
            stood += 1;
        }
    }
    assert!(
        counted > 1000 && stood > 300,
        "counted {counted} stood {stood}"
    );
}

/// libetc's `VSync` (`0x8005FB84`) run whole, against the span
/// `frame_clock::frame_span` gives a frame. Every other differential hooks
/// it; play runs its body every frame. Its pointers (`0x800797C8` GPUSTAT,
/// `0x800797CC` the hblank root counter) are pointed at RAM words the test
/// holds, and its wait helper `0x8005FCCC(target, timeout)` is stood in for
/// by a vblank counter (`0x8007A894`) that runs on to the target.
///
/// - `VSync(-1)` returns the counter and stores nothing (`0x8005FBBC`
///   falling through); `VSync(1)` returns the hblanks since the last return,
///   `& 0xFFFF`, and stores nothing (`0x8005FBD8` taken).
/// - `VSync(0)` waits for the counter at the last return (`0x8005FBE0`
///   taken), `VSync(n)` for `n - 1` past it (`0x8005FBE8..`), then each for
///   the next blank: the span from the last return is `frame_span(raw,
///   step)` for a frame whose work ran `(raw + FRAME_END_HBLANKS) / 263`
///   blanks past it - the law the frame clock prices a frame by.
/// - With GPUSTAT's interlace bit (`0x400000`, the publisher logos) it then
///   waits for the field bit 31 to flip against the word read before the
///   blank (`0x8005FC48`, `0x8005FC68`, `0x8005FC84`), which moves no count.
#[test]
fn vsync_spans_a_frame_as_frame_span_does() {
    use legaia_engine_battle_loop::frame_clock::{
        FRAME_END_HBLANKS, HBLANKS_PER_VSYNC, frame_span,
    };
    const GPUSTAT_PTR: u32 = 0x8007_97C8;
    const HBLANK_PTR: u32 = 0x8007_97CC;
    const HBLANK_BASE: u32 = 0x8007_97D0;
    const LAST_COUNT: u32 = 0x8007_97D4;
    const COUNTER: u32 = 0x8007_A894;
    const WAIT: u32 = 0x8005_FCCC;
    const FIELD_SPIN: u32 = 0x8005_FC74;
    const GPUSTAT: u32 = 0x8013_0000;
    const HBLANKS: u32 = 0x8013_0004;
    differential!(scus(VSYNC));
    let Some(mut cpu) = scus_cpu() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    cpu.mem.wr32(GPUSTAT_PTR, GPUSTAT);
    cpu.mem.wr32(HBLANK_PTR, HBLANKS);
    // Waits retail asked for: (target, timeout argument).
    let waits: Rc<RefCell<Vec<(u32, u32)>>> = Rc::default();
    // Whether the second wait flips the field bit, else how many spins of
    // the field loop before it flips.
    let flip_at_blank = Rc::new(RefCell::new(true));
    let spins = Rc::new(RefCell::new(0u32));
    {
        let (w, f) = (waits.clone(), flip_at_blank.clone());
        cpu.hook(WAIT, move |r, m| {
            let target = r.r[A0] as i32;
            let now = m.rd32(COUNTER) as i32;
            m.wr32(COUNTER, now.max(target) as u32);
            w.borrow_mut().push((r.r[A0], r.r[A1]));
            if w.borrow().len() == 2 && *f.borrow() {
                let g = m.rd32(GPUSTAT);
                m.wr32(GPUSTAT, g ^ 0x8000_0000);
            }
        });
    }
    {
        let s = spins.clone();
        cpu.probe(FIELD_SPIN, move |_, m, _| {
            *s.borrow_mut() += 1;
            if *s.borrow() == 3 {
                let g = m.rd32(GPUSTAT);
                m.wr32(GPUSTAT, g ^ 0x8000_0000);
            }
        });
    }
    let mut rng = Rng(0x5653_594E);
    let mut seen = [0u32; 6];
    for round in 0..6000 {
        let last = rng.below(0x10_0000);
        let base = rng.next() & 0xFFFF;
        let now_h = rng.next() & 0xFFFF;
        let interlaced = rng.below(4) == 0;
        let gpustat = (rng.next() & !0x0040_0000) | if interlaced { 0x0040_0000 } else { 0 };
        let raw = rng.below(3000) as u16;
        let ahead = (u32::from(raw) + FRAME_END_HBLANKS) / HBLANKS_PER_VSYNC;
        cpu.mem.wr32(LAST_COUNT, last);
        cpu.mem.wr32(HBLANK_BASE, base);
        cpu.mem.wr32(HBLANKS, now_h);
        cpu.mem.wr32(COUNTER, last + ahead);
        cpu.mem.wr32(GPUSTAT, gpustat);
        waits.borrow_mut().clear();
        *spins.borrow_mut() = 0;
        *flip_at_blank.borrow_mut() = rng.below(2) == 0;
        let n: i32 = [-1, 1, 0, 2, 3, 4][rng.below(6) as usize];
        let at =
            format!("round {round}: VSync({n}) last {last} ahead {ahead} gpustat {gpustat:#x}");
        assert_eq!(cpu.call(VSYNC, &[n as u32]), Stop::Returned, "{at}");
        let ret = cpu.regs.r[V0];
        let hblanks = now_h.wrapping_sub(base) & 0xFFFF;
        match n {
            -1 => {
                assert_eq!(ret, last + ahead, "{at}: the counter");
                assert!(waits.borrow().is_empty(), "{at}");
                assert_eq!(cpu.mem.rd32(LAST_COUNT), last, "{at}: nothing stored");
                seen[0] += 1;
            }
            1 => {
                assert_eq!(ret, hblanks, "{at}: the hblanks since the last return");
                assert!(waits.borrow().is_empty(), "{at}");
                assert_eq!(cpu.mem.rd32(HBLANK_BASE), base, "{at}: nothing stored");
                seen[1] += 1;
            }
            _ => {
                let step = n.max(1) as u8;
                let span = cpu.mem.rd32(COUNTER) - last;
                assert_eq!(span, u32::from(frame_span(raw, step)), "{at}: the span");
                assert_eq!(
                    cpu.mem.rd32(LAST_COUNT),
                    cpu.mem.rd32(COUNTER),
                    "{at}: the count stored"
                );
                assert_eq!(cpu.mem.rd32(HBLANK_BASE), now_h, "{at}: the base stored");
                assert_eq!(ret, hblanks, "{at}: the return");
                let first = waits.borrow()[0];
                let want_first = if n > 0 { last + n as u32 - 1 } else { last };
                assert_eq!(
                    first,
                    (want_first, (n.max(1) - 1) as u32),
                    "{at}: the first wait"
                );
                assert_eq!(waits.borrow().len(), 2, "{at}");
                seen[2 + usize::from(n > 0)] += 1;
                if interlaced {
                    seen[4 + usize::from(!*flip_at_blank.borrow())] += 1;
                    if !*flip_at_blank.borrow() {
                        assert_eq!(*spins.borrow(), 3, "{at}: the field loop");
                    }
                } else {
                    assert_eq!(*spins.borrow(), 0, "{at}");
                }
            }
        }
    }
    assert!(seen.iter().all(|&s| s > 100), "{seen:?}");
}
