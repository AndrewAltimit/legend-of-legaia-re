//! The dance floor in PROT 0980: the per-dancer tick `FUN_801D1358` with its
//! award routine `FUN_801D1AF4`, hit judge `FUN_801D1960` and CPU feed
//! `FUN_801D1820` / `FUN_801D4040`, frame by frame on one beat clock (the
//! `FUN_801CF470` state 10 sum) against `DanceGame::advance` and `press`. Both
//! sides read the hall's own clip bank; its records' timing words are what
//! `FUN_800204F8` steps.
//!
//! Between frames the feed, the judge and the human's award are also called
//! on their own, from the synced state, against `feed_symbol`, `judge_code`
//! and `press` on a clone; the words they write are put back before the tick.

use crate::common::{Rng, disc, scus_cpu};
use legaia_engine_minigame_scenes::dance_venue::{FaceMove, face_moves};
use legaia_engine_minigames::dance::{
    DanceCameraPose, DanceCameraTrack, DanceDir, DanceEvent, DanceGame, DanceMode,
    dance_camera_ease_table,
};
use legaia_minigame_formats::dance_art::FACE_RIGS;
use legaia_minigame_formats::dance_cast as dc;
use psx_retail_exec::{A0, A1, A2, A3, Cpu, GP, Stop, V0};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const OVERLAY_BASE: u32 = 0x801C_E818;
const TICK: u32 = 0x801D_1358;
const ACTORS: u32 = 0x8014_0000;
const BANK: u32 = 0x8015_0000;

const STATE: u32 = 0x801D_5334;
const MODE: u32 = 0x801D_514C;
const PHASE: u32 = 0x801D_581C;
const FEEDBACK: u32 = 0x801D_5144;
const SCORE: u32 = 0x801D_53CC;
const GAUGE: u32 = 0x801D_544C;
const CURSOR: u32 = 0x801D_550C;
const STOCK: u32 = 0x801D_534C;
const KIND: u32 = 0x801D_540C;
const LATCH: u32 = 0x801D_548C;
const LATCH_TIMER: u32 = 0x801D_54CC;
const SPIN: u32 = 0x801D_564C;
const MISSES: u32 = 0x801D_568C;
const LANDED: u32 = 0x801D_570C;
const TRI_CURSOR: u32 = 0x801D_574C;
const TRI_METER: u32 = 0x801D_578C;
const PAD_EDGE: u32 = 0x8007_B874;
/// The face selector's pose latch and the `MoveImage` its stamps call.
const POSE_LATCH: u32 = 0x801D_56CC;
const MOVE_IMAGE: u32 = 0x8005_8490;
/// The head's camera counters and ease table (`DAT_801D533C`, `DAT_801D5338`,
/// `0x801D583C`) and the save's best dance score (`0x80084140 + 0x324`).
const CAMERA_TIMER: u32 = 0x801D_533C;
const CAMERA_KEY: u32 = 0x801D_5338;
const CAMERA_EASE: u32 = 0x801D_583C;
const BEST: u32 = 0x8008_4464;
/// The run's pass flag (`legaia_engine_minigames::dance::WIN_FLAG`).
const WIN_FLAG_ID: u32 = 0x50A;
const FEED: u32 = 0x801D_1820;
const JUDGE: u32 = 0x801D_1960;
const AWARD: u32 = 0x801D_1AF4;
const SPAWN: u32 = 0x801D_3FD0;
/// Scratch records the banner spawns answer with.
const PARTS: u32 = 0x8016_0000;
thread_local! {
    /// The banner widgets [`probe_award`] has seen retail seat.
    static BANNERS: RefCell<std::collections::BTreeSet<u16>> = const { RefCell::new(std::collections::BTreeSet::new()) };
}
const JUDGE_POINTS: u32 = 0x801D_608C;
const JUDGE_WEIGHT: u32 = 0x801D_6090;
/// The overlay's dance state and the dancers' actors: what a probe may write.
const PROBE_WINDOWS: [(u32, usize); 3] = [(0x801D_5000, 0x1200), (ACTORS, 0x300), (0x8007_B6D8, 4)];

#[derive(Debug, PartialEq, Eq)]
struct Row {
    score: u32,
    gauge: u32,
    cursor: u32,
    stock: u32,
    latch: u32,
    latch_timer: i32,
    spin: u32,
    misses: u32,
    landed: bool,
    tri_cursor: u32,
    tri_meter: i32,
    clip: i16,
    clamp: bool,
    clip_end: bool,
    clip_cursor: i16,
}

/// A CPU with the dance overlay in, `rand()` on a shared stream, the hall's
/// clip bank seated as the offset table and timing words `FUN_800204F8`
/// steps, and the draws stubbed.
#[allow(clippy::type_complexity)]
fn hall() -> Option<(
    Cpu,
    Rc<Cell<u32>>,
    Vec<u8>,
    legaia_actor_formats::player_anm::PlayerAnmBundle,
)> {
    let (mut cpu, d) = (scus_cpu()?, disc()?);
    use legaia_engine_scene::vfs::Vfs;
    let vfs = legaia_engine_scene::vfs::DiscVfs::open(std::env::var_os("LEGAIA_DISC_BIN").unwrap())
        .expect("disc");
    let prot = vfs.read("prot.dat").expect("PROT.DAT");
    let names = vfs
        .read("cdname.txt")
        .or_else(|_| vfs.read("data/cdname.txt"))
        .expect("CDNAME.TXT");
    let index = legaia_engine_scene::scene::ProtIndex::from_bytes(
        prot,
        Some(std::str::from_utf8(&names).expect("text")),
    )
    .expect("index");
    let bank_records = legaia_engine_minigame_scenes::dance_venue::dance_clip_bank(&index)
        .expect("the hall's clip bank");
    let overlay = d.read_entry(980).expect("PROT 0980");
    cpu.mem.load(OVERLAY_BASE, &overlay);
    let state = Rc::new(Cell::new(0u32));
    let stream = state.clone();
    cpu.hook(0x8005_6798, move |r, _| {
        let next = stream.get().wrapping_mul(0x41C6_4E6D).wrapping_add(0x3039);
        stream.set(next);
        r.r[V0] = (next >> 16) & 0x7FFF;
    });
    // The face strip, the stings, the sprite parts.
    for va in [0x801D_03C4, MOVE_IMAGE, 0x801D_3D78, 0x8001_A068] {
        cpu.stub(va, 0);
    }
    cpu.hook(SPAWN, |r, _| r.r[V0] = PARTS);
    // The clip bank: an offset table, then each record's three timing fields.
    for id in 1..=60u32 {
        let off = 0x1000 + id * 0x10;
        cpu.mem.wr32(BANK + id * 4, off);
        if let Ok(rec) = bank_records.record_lenient(id as usize - 1) {
            cpu.mem.wr8(BANK + off + 1, u8::from(rec.blends()));
            cpu.mem.wr16(BANK + off + 2, rec.frame_count);
            cpu.mem.wr8(BANK + off + 6, (rec.flag & 0xFF) as u8);
        }
    }
    Some((cpu, state, overlay, bank_records))
}

#[test]
fn every_dancer_on_the_floor_dances_as_retail_dances() {
    differential!(
        prot(980, TICK),
        prot(980, FEED),
        prot(980, JUDGE),
        prot(980, AWARD)
    );
    let Some((mut cpu, state, overlay, bank_records)) = hall() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    cpu.mem.wr32(0x8007_B888, BANK);
    // The face stamps run whole; their `MoveImage`s are logged.
    cpu.unhook(0x801D_03C4);
    let moves = Rc::new(RefCell::new(Vec::<FaceMove>::new()));
    let log = moves.clone();
    cpu.hook(MOVE_IMAGE, move |r, m| {
        let rect = r.r[A0];
        log.borrow_mut().push(FaceMove {
            src: (m.rd16(rect), m.rd16(rect + 2)),
            size: (m.rd16(rect + 4), m.rd16(rect + 6)),
            dst: (r.r[A1] as u16, r.r[A2] as u16),
        });
    });
    let clean = cpu.mem.clone();
    let gp = cpu.regs.r[GP];

    let mut rng = Rng(0x4441_4E43);
    let (mut sequences, mut groovies, mut misses, mut cpu_points) = (0u32, 0u32, 0u32, 0u32);
    let (mut fed, mut judged, mut awards) = (0u32, [0u32; 3], 0u32);
    // Stamps compared, Noa's sad face, spin-end poses, loop ends.
    let (mut stamps, mut sad, mut spun, mut ends) = (0u32, 0u32, 0u32, 0u32);
    let mut capped_runs = 0u32;
    let mut idle_frames = 0u32;
    for scenario in 0..400 {
        let mode =
            [DanceMode::Qualifier, DanceMode::Finals, DanceMode::FreePlay][rng.below(3) as usize];
        let density = [8, 20, 40, 120][rng.below(4) as usize];
        let dt = [1u32, 3][rng.below(2) as usize];
        let seed = rng.next();

        let mut g = DanceGame::from_overlay_for_mode(&overlay, mode).expect("run");
        g.attach_clip_bank(&bank_records);

        cpu.mem = clean.clone();
        cpu.regs.r[GP] = gp;
        state.set(seed);
        cpu.mem.wr32(STATE, 10);
        cpu.mem.wr32(MODE, mode as u32);
        cpu.mem.wr8(0x1F80_0393, dt as u8);
        let n = g.dancer_count() as u32;
        for s in 0..n {
            let a = ACTORS + s * 0x100;
            let kind = g.dancer_kind(s as usize) as u32;
            let desc = dc::KIND_TABLE_VA + kind * dc::KIND_STRIDE as u32;
            let idle = cpu.mem.rd16(desc + 0x10);
            let rate = cpu.mem.rd16(desc + 0x14);
            cpu.mem.wr32(a + 0x48, desc);
            cpu.mem.wr16(a + 0x5A, s as u16);
            cpu.mem.wr16(a + 0x5C, idle & 0x1FF);
            cpu.mem.wr16(a + 0x5E, 0xFFFF);
            cpu.mem.wr16(a + 0x6A, rate);
            cpu.mem.wr32(KIND + s * 4, kind);
            cpu.mem.wr32(STOCK + s * 4, 3);
        }
        // The entry's latch, or one a run left behind.
        let latch: [i32; 4] = if scenario % 2 == 0 {
            legaia_engine_minigames::dance::ENTRY_FACE_LATCH
        } else {
            std::array::from_fn(|_| [-1, 0, 1, 3, 4][rng.below(5) as usize])
        };
        for (k, &w) in latch.iter().enumerate() {
            cpu.mem.wr32(POSE_LATCH + k as u32 * 4, w as u32);
        }
        g.seat_face_latch(latch);
        // A quarter of the runs open with the human a step under the score
        // cap, so awards run into the routine's closing clamp
        // (`0x801D22AC..0x801D22BC`).
        if rng.below(4) == 0 {
            let score = 950 + rng.below(50);
            cpu.mem.wr32(0x801D_53CC, score);
            let mut hall = g.tutorial_hall(Default::default());
            hall.score = score as _;
            g.apply_tutorial_hall(&hall);
            capped_runs += 1;
        }
        // A stretch of frames below state `10`, at the entry or mid-song (a
        // lesson sent back to its count-in): the hall's dancers without the
        // beat clock.
        let idle_at = if rng.below(2) == 0 { 0 } else { rng.below(600) };
        let idle_len = rng.below(120);
        let mut song = Default::default();
        let mut phase = 0u32;
        for frame in 0..4000u32 {
            if g.song_over() {
                break;
            }
            if (idle_at..idle_at + idle_len).contains(&frame) {
                // Sent back mid-song: what states `2` and `3` clear
                // (`0x801CFA1C..0x801CFAA8`), and the lesson's song at zero.
                if frame == idle_at && frame > 0 {
                    g.restart_for_count_in();
                    let mut hall = g.tutorial_hall(Default::default());
                    song = std::mem::take(&mut hall.song);
                    g.apply_tutorial_hall(&hall);
                    cpu.mem.wr32(GAUGE, 0);
                    for s in 0..n {
                        cpu.mem.wr32(STOCK + s * 4, 3);
                        cpu.mem.wr32(TRI_CURSOR + s * 4, 0);
                    }
                }
                cpu.mem.wr32(STATE, 1 + rng.below(9));
                cpu.mem.wr32(PAD_EDGE, 0);
                moves.borrow_mut().clear();
                for s in 0..n {
                    let stop = cpu.call(TICK, &[ACTORS + s * 0x100]);
                    assert_eq!(stop, Stop::Returned, "idle frame {frame} dancer {s}");
                }
                cpu.mem.wr32(STATE, 10);
                g.advance_idle_clips(dt);
                for s in 0..n as usize {
                    assert_eq!(
                        row_of(&mut cpu, s),
                        port_row(&g, s),
                        "scenario {scenario} mode {mode:?} dt {dt} idle frame {frame} ({idle_at}+{idle_len}) dancer {s}"
                    );
                }
                let want = stamped_moves(&g);
                assert_eq!(
                    moves.borrow().clone(),
                    want,
                    "scenario {scenario} mode {mode:?} dt {dt} idle frame {frame} face stamps"
                );
                idle_frames += 1;
                if frame + 1 == idle_at + idle_len && idle_at > 0 {
                    let mut hall = g.tutorial_hall(Default::default());
                    hall.song = song;
                    g.apply_tutorial_hall(&hall);
                }
                continue;
            }
            if frame % 7 == 0 {
                let probe = probe_leaves(&mut cpu, &g, n, rng.below(4));
                fed += probe.0;
                awards += probe.2;
                for (t, c) in judged.iter_mut().zip(probe.1) {
                    *t += c;
                }
            }
            let edge: u32 = if rng.below(density) == 0 {
                [0x80, 0x20, 0x10][rng.below(3) as usize]
            } else {
                0
            };
            phase = (phase + dt * 10) % 0x2320;
            cpu.mem.wr32(PHASE, phase);
            cpu.mem.wr32(PAD_EDGE, edge);
            moves.borrow_mut().clear();
            for s in 0..n {
                let stop = cpu.call(TICK, &[ACTORS + s * 0x100]);
                assert_eq!(stop, Stop::Returned, "frame {frame} dancer {s}");
            }

            g.advance_pressing(
                dt,
                match edge {
                    0x80 => Some(DanceDir::A),
                    0x20 => Some(DanceDir::B),
                    0x10 => Some(DanceDir::C),
                    _ => None,
                },
            );

            for s in 0..n as usize {
                let retail = row_of(&mut cpu, s);
                let port = port_row(&g, s);
                assert_eq!(
                    retail, port,
                    "scenario {scenario} mode {mode:?} density {density} dt {dt} frame {frame} dancer {s} phase {phase:#x} edge {edge:#x}"
                );
                if s > 0 {
                    cpu_points = cpu_points.max(retail.score);
                }
            }
            // The frame's face stamps: every `MoveImage` and the latch.
            let want = stamped_moves(&g);
            let retail_latch: [i32; 4] =
                std::array::from_fn(|k| cpu.mem.rd32(POSE_LATCH + k as u32 * 4) as i32);
            assert_eq!(
                (moves.borrow().clone(), retail_latch),
                (want, g.face_latch()),
                "scenario {scenario} mode {mode:?} dt {dt} frame {frame} face stamps"
            );
            stamps += g.frame_face_stamps().len() as u32;
            sad += g
                .frame_face_stamps()
                .iter()
                .filter(|st| st.pose == 4)
                .count() as u32;
            spun += g
                .frame_face_stamps()
                .iter()
                .filter(|st| st.pose == 3)
                .count() as u32;
            ends += (0..n as usize)
                .filter(|&s| g.dancer_probe(s).clip_end)
                .count() as u32;
            sequences += u32::from(cpu.mem.rd32(0x801D_5164) != 0);
            groovies += u32::from(cpu.mem.rd32(FEEDBACK) == 0x3C);
            misses += cpu.mem.rd32(MISSES).min(1);
        }
    }
    assert!(idle_frames > 1000, "{idle_frames}");
    assert!(sequences > 100, "{sequences}");
    assert!(groovies > 10, "{groovies}");
    assert!(misses > 100, "{misses}");
    assert!(cpu_points > 0, "{cpu_points}");
    assert!(capped_runs > 50, "{capped_runs}");
    assert!(
        stamps > 1000 && sad > 50 && spun > 10 && ends > 1000,
        "{stamps} {sad} {spun} {ends}"
    );
    assert!(
        fed > 1000 && judged.iter().all(|&n| n > 500) && awards > 1000,
        "{fed} {judged:?} {awards}"
    );
}

/// The `MoveImage`s of the port's face stamps this frame.
fn stamped_moves(g: &DanceGame) -> Vec<FaceMove> {
    g.frame_face_stamps()
        .iter()
        .flat_map(|st| {
            face_moves(
                &FACE_RIGS[st.rig],
                g.face_frames(st.rig),
                usize::from(st.pose),
            )
            .expect("pose in the rig's table")
        })
        .collect()
}

fn row_of(cpu: &mut Cpu, s: usize) -> Row {
    let word = |cpu: &mut Cpu, base: u32| cpu.mem.rd32(base + s as u32 * 4);
    Row {
        score: word(cpu, SCORE),
        gauge: word(cpu, GAUGE),
        cursor: word(cpu, CURSOR),
        stock: word(cpu, STOCK),
        latch: word(cpu, LATCH),
        latch_timer: word(cpu, LATCH_TIMER) as i32,
        spin: word(cpu, SPIN),
        misses: word(cpu, MISSES),
        landed: word(cpu, LANDED) != 0,
        tri_cursor: word(cpu, TRI_CURSOR),
        tri_meter: word(cpu, TRI_METER) as i32,
        clip: cpu.mem.rd16(ACTORS + s as u32 * 0x100 + 0x5C) as i16,
        clamp: cpu.mem.rd16(ACTORS + s as u32 * 0x100 + 0x62) & 8 != 0,
        clip_end: cpu.mem.rd16(ACTORS + s as u32 * 0x100 + 0x62) & 0x100 != 0,
        clip_cursor: cpu.mem.rd16(ACTORS + s as u32 * 0x100 + 0x68) as i16,
    }
}

fn port_row(g: &DanceGame, s: usize) -> Row {
    let p = g.dancer_probe(s);
    Row {
        score: p.score,
        gauge: p.gauge,
        cursor: p.cursor,
        stock: p.triangles,
        latch: p.latch,
        latch_timer: p.latch_timer,
        spin: p.spin_turns,
        misses: p.misses,
        landed: p.landed,
        tri_cursor: p.tri_cursor as u32,
        tri_meter: p.tri_meter,
        clip: p.clip,
        clamp: p.clamp,
        clip_end: p.clip_end,
        clip_cursor: p.clip_cursor,
    }
}

/// Call the feed and the judge for every dancer, and the human's award for
/// one press, each from the synced state between frames; compare and put the
/// words back. Returns how many feeds answered a symbol, the judge's codes and
/// whether an award was compared.
fn probe_leaves(cpu: &mut Cpu, g: &DanceGame, n: u32, press: u32) -> (u32, [u32; 3], u32) {
    let saved: Vec<Vec<u8>> = PROBE_WINDOWS
        .iter()
        .map(|&(a, len)| cpu.mem.read(a, len))
        .collect();
    let restore = |cpu: &mut Cpu| {
        for (&(a, _), bytes) in PROBE_WINDOWS.iter().zip(&saved) {
            cpu.mem.load(a, bytes);
        }
    };
    let (mut fed, mut codes) = (0, [0; 3]);
    for s in 0..n as usize {
        assert_eq!(cpu.call(FEED, &[s as u32]), Stop::Returned);
        let retail = (
            cpu.regs.r[V0],
            cpu.mem.rd32(TRI_CURSOR + s as u32 * 4),
            cpu.mem.rd32(TRI_METER + s as u32 * 4) as i32,
        );
        restore(cpu);
        let mut c = g.clone();
        let sym = c.feed_symbol(s);
        let p = c.dancer_probe(s);
        assert_eq!(
            retail,
            (u32::from(sym), p.tri_cursor as u32, p.tri_meter),
            "feed {s}"
        );
        fed += u32::from(sym != 0);

        for dir in [DanceDir::A, DanceDir::B] {
            let lane = g.dancer_lane(s) as u32;
            cpu.mem.wr32(JUDGE_WEIGHT, 0);
            assert_eq!(
                cpu.call(JUDGE, &[s as u32, lane, dir as u32]),
                Stop::Returned
            );
            let code = cpu.regs.r[V0];
            let retail = (
                code,
                if code == 0 {
                    0
                } else {
                    cpu.mem.rd32(JUDGE_WEIGHT)
                },
                cpu.mem.rd32(JUDGE_POINTS),
                cpu.mem.rd32(CURSOR + s as u32 * 4),
            );
            restore(cpu);
            let mut c = g.clone();
            let (pc, weight, points) = c.judge_code(s, dir);
            assert_eq!(
                retail,
                (pc, weight, points, c.dancer_probe(s).cursor),
                "judge {s} {dir:?} lane {lane}"
            );
            codes[code as usize] += 1;
        }
    }
    // The human's award for one press (or none).
    let (edge, dir) = [
        (0, None),
        (0x80, Some(DanceDir::A)),
        (0x20, Some(DanceDir::B)),
        (0x10, Some(DanceDir::C)),
    ][press as usize];
    // The tick holds the award back while the human's note latch or move
    // clip runs (`DanceEvent::Ignored`); the routine itself has no such gate,
    // so only a press the tick would hand it is compared.
    let mut c = g.clone();
    let accepted = dir
        .map(|d| c.press(d))
        .filter(|e| *e != DanceEvent::Ignored);
    let awarded = u32::from(accepted.is_some());
    if let (Some(dir), Some(_)) = (dir, accepted) {
        cpu.mem.wr32(PAD_EDGE, edge);
        assert_eq!(cpu.call(AWARD, &[0]), Stop::Returned);
        // The clip the award stores is a staging value the tick rebinds, and
        // the tick sets its hold bit; the port's press binds the final clip,
        // so both are left out here.
        let retail = Row {
            clip: 0,
            clamp: false,
            ..row_of(cpu, 0)
        };
        restore(cpu);
        let port = Row {
            clip: 0,
            clamp: false,
            ..port_row(&c, 0)
        };
        assert_eq!(retail, port, "award {dir:?}");
    }
    // The routine's head turns a press away, returning -1 and writing
    // nothing: a dance state outside `10..=12` (`0x801D1B28..0x801D1B30`;
    // the port's floor hands presses on in those states alone) and the load
    // gate `DAT_801D5830` (`0x801D1B98`, which the port's press reads off the
    // lesson's words).
    if let Some(dir) = dir {
        let before = row_of(cpu, 0);
        for (gate, word, value) in [
            ("state", STATE, [0, 9, 13, 0x14][press as usize]),
            ("load gate", 0x801D_5830, 1),
        ] {
            cpu.mem.wr32(PAD_EDGE, edge);
            cpu.mem.wr32(word, value);
            assert_eq!(cpu.call(AWARD, &[0]), Stop::Returned);
            assert_eq!(cpu.regs.r[V0], u32::MAX, "{gate} {value:#x}: the return");
            let after = row_of(cpu, 0);
            restore(cpu);
            assert_eq!(after, before, "{gate} {value:#x}: nothing written");
        }
        let mut c = g.clone();
        let mut hall = c.tutorial_hall(Default::default());
        hall.load_gate = 1;
        c.apply_tutorial_hall(&hall);
        assert_eq!(c.press(dir), DanceEvent::Ignored, "the port's load gate");
        assert_eq!(port_row(&c, 0), port_row(g, 0), "the port's load gate");
    }
    (fed, codes, awarded)
}

/// The human's award for one press, called on its own from the synced state
/// and put back: a press the port's [`DanceGame::press`] takes compares the
/// rows (clip and hold bit left out, as in [`probe_leaves`]); one the routine
/// turns away (`-1`, its head's state, pause-flag and load-gate tests) must
/// write nothing and be turned away by the port too. Returns which of the two
/// it was (`[paid, turned away]`), or neither for a press the port holds back
/// on the tick's own latch, which the routine does not test.
fn probe_award(cpu: &mut Cpu, g: &DanceGame, edge: u32, dir: DanceDir) -> [u32; 2] {
    let saved: Vec<Vec<u8>> = PROBE_WINDOWS
        .iter()
        .map(|&(a, len)| cpu.mem.read(a, len))
        .collect();
    let before = row_of(cpu, 0);
    cpu.mem.wr32(PAD_EDGE, edge);
    let seated = Rc::new(RefCell::new(Vec::<[u32; 4]>::new()));
    let sink = seated.clone();
    cpu.hook(SPAWN, move |r, m| {
        let mut s = sink.borrow_mut();
        let part = PARTS + s.len() as u32 * 0x100;
        m.wr16(part + 0x72, 0x1000);
        s.push([r.r[A0], r.r[A1], r.r[A2], r.r[A3]]);
        r.r[V0] = part;
    });
    assert_eq!(cpu.call(AWARD, &[0]), Stop::Returned);
    // The banners the award seats: place, widget, starting scale, program.
    let retail_parts: Vec<_> = seated
        .borrow()
        .iter()
        .enumerate()
        .map(|(i, &[x, y, sprite, program])| {
            let scale = cpu.mem.rd16(PARTS + i as u32 * 0x100 + 0x72);
            let words: Vec<u16> = (0..8).map(|w| cpu.mem.rd16(program + 2 * w)).collect();
            let at = ((x << 3) as i16, (y << 3) as i16);
            (sprite as u16, at, scale, words)
        })
        .collect();
    let ret = cpu.regs.r[V0];
    cpu.hook(SPAWN, |r, _| r.r[V0] = PARTS);
    let retail = row_of(cpu, 0);
    for (&(a, _), bytes) in PROBE_WINDOWS.iter().zip(&saved) {
        cpu.mem.load(a, bytes);
    }
    let mut c = g.clone();
    let ev = c.press(dir);
    let port_parts: Vec<_> = c.sprite_parts()[g.sprite_parts().len()..]
        .iter()
        .map(|p| {
            let (sprite, at, scale, words) = p.probe();
            (sprite, at, scale, words[..8].to_vec())
        })
        .collect();
    // A matched note that closes no chain answers `-1` too, and writes.
    if ret == u32::MAX && (dir == DanceDir::C || retail == before) {
        assert_eq!(retail, before, "a turned-away press writes nothing");
        assert!(
            matches!(ev, DanceEvent::Ignored | DanceEvent::NoCharge),
            "the port turns it away too: {ev:?}"
        );
        return [0, 1];
    }
    if ev == DanceEvent::Ignored {
        return [0, 0];
    }
    let mask = |r: Row| Row {
        clip: 0,
        clamp: false,
        ..r
    };
    assert_eq!(mask(retail), mask(port_row(&c, 0)), "award {dir:?}");
    assert_eq!(retail_parts, port_parts, "award {dir:?} {ev:?}: banners");
    BANNERS.with(|b| {
        if let Some(&(sprite, ..)) = retail_parts.first() {
            b.borrow_mut().insert(sprite);
        }
    });
    [1, 0]
}

const MARKER: u32 = 0x801D_0640;

/// The step-marker tile's flipbook `FUN_801D0640` (PROT 0980, the dance
/// overlay) frame by frame against `step_marker` over the overlay's own
/// marker script (`MarkerScript::from_overlay`): the `+0x54` countdown, the
/// `+0x9C` cursor and its wrap on the next pair's sentinel, the mesh handed
/// to the model swap `FUN_80024E08` (with the `_DAT_8007B6F8` bias), and the
/// clip-selector gate.
#[test]
fn the_step_marker_flipbook_matches_retail() {
    differential!(prot(980, MARKER));
    let (Some(mut cpu), Some(d)) = (crate::common::scus_cpu(), crate::common::disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    use legaia_engine_field::dance_marker::{MarkerActor, MarkerScript, step_marker};
    use std::cell::RefCell;
    use std::rc::Rc;
    let overlay = d.read_entry(980).expect("PROT 0980");
    cpu.mem.load(0x801C_E818, &overlay);
    let script = MarkerScript::from_overlay(&overlay, 0x801C_E818).expect("marker script");
    const ACTOR: u32 = 0x8013_0000;
    let calls: Rc<RefCell<Vec<(u32, i16)>>> = Rc::default();
    {
        let calls = calls.clone();
        cpu.hook(0x8002_4E08, move |r, _| {
            assert_eq!(r.r[psx_retail_exec::A0], ACTOR);
            calls
                .borrow_mut()
                .push((0x8002_4E08, r.r[psx_retail_exec::A1] as i16));
        });
    }
    {
        let calls = calls.clone();
        cpu.hook(0x8002_04F8, move |_, _| {
            calls.borrow_mut().push((0x8002_04F8, 0))
        });
    }
    let mut rng = crate::common::Rng(0x4D41_524B);
    let (mut stepped, mut wrapped) = (0, 0);
    for run in 0..400 {
        let class = rng.below(4) as u16;
        if script.steps(usize::from(class)) == 0 {
            continue;
        }
        let mut actor = MarkerActor {
            class,
            cursor: 2 * rng.below(script.steps(usize::from(class)) as u32) as u16,
            timer: rng.below(8) as i16 - 1,
            mesh: None,
        };
        let bias = rng.next() as i16 >> 4;
        cpu.mem.wr16(0x8007_B6F8, bias as u16);
        cpu.mem.wr16(ACTOR + 0x50, actor.class);
        cpu.mem.wr16(ACTOR + 0x9C, actor.cursor);
        cpu.mem.wr16(ACTOR + 0x54, actor.timer as u16);
        for frame in 0..300 {
            let delta = [1u8, 1, 2, 3][rng.below(4) as usize];
            let clip = [0i16, 1, -1][rng.below(3) as usize];
            let flags = rng.next();
            cpu.mem.wr8(0x1F80_0393, delta);
            cpu.mem.wr16(ACTOR + 0x5C, clip as u16);
            cpu.mem.wr32(ACTOR + 0x10, flags);
            calls.borrow_mut().clear();
            assert_eq!(cpu.call(MARKER, &[ACTOR]), Stop::Returned);
            let before = actor;
            let step = step_marker(&mut actor, &script, delta, bias, clip, flags);
            let mut want = Vec::new();
            if let Some(m) = step.staged_mesh {
                want.push((0x8002_4E08, m));
                stepped += 1;
                wrapped += usize::from(actor.cursor == 0);
            }
            if step.run_clip_selector {
                want.push((0x8002_04F8, 0));
            }
            let label = format!("run {run} frame {frame} class {class} before {before:?}");
            assert_eq!(*calls.borrow(), want, "{label}");
            assert_eq!(cpu.mem.rd16(ACTOR + 0x54) as i16, actor.timer, "{label}");
            assert_eq!(cpu.mem.rd16(ACTOR + 0x9C), actor.cursor, "{label}");
        }
    }
    assert!(stepped > 5000 && wrapped > 500, "{stepped} {wrapped}");
}

/// Whole songs under the dance state machine `FUN_801CF470`, from state `6`
/// (the clocks' reset) through the song, the finale and the wipe to the
/// results state, in the pool walk's order (the state machine, then the
/// dancers by slot: the actor list of `minigame_dance_retail_dancing`),
/// against `DanceGame::advance_pressing`. The beat clock here is the state
/// machine's own.
#[test]
fn whole_songs_run_as_retail_runs_them() {
    differential!(prot(980, SM), prot(980, TICK), prot(980, AWARD));
    const SM: u32 = 0x801C_F470;
    const SM_ACTOR: u32 = ACTORS + 0x800;
    const SONG: u32 = 0x801D_5820;
    let Some((mut cpu, state, overlay, bank_records)) = hall() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    // The HUD driver, the banner quads, the finale's sprite parts, the
    // teardown, the fade, the stream calls, the debug prints.
    for va in [
        0x801D_231C,
        0x801D_2F38,
        0x801D_32F8,
        0x801D_414C,
        0x8002_4EE4,
        0x8001_FC00,
        0x8001_E54C,
        0x8003_DE7C,
        0x8002_6478,
        0x8005_67A8,
    ] {
        cpu.stub(va, 0);
    }
    cpu.mem.wr32(0x8007_B888, BANK);
    cpu.mem.wr32(0x8007_B85C, 0x8010_0000);
    // The story-flag clear `FUN_8003CE34`: the results state clears the
    // pass flag `0x50A` on a lost run.
    let cleared = Rc::new(Cell::new(None::<u32>));
    {
        let cleared = cleared.clone();
        cpu.hook(0x8003_CE34, move |r, _| {
            cleared.set(Some(r.r[psx_retail_exec::A0]))
        });
    }
    let clean = cpu.mem.clone();
    let gp = cpu.regs.r[GP];

    let mut rng = Rng(0x534F_4E47);
    let mut finals = Vec::new();
    let mut anchored = false;
    let mut graded = [0usize; 2];
    // Frames a dancer's bound move holds its last frame (`+0x62 & 8`).
    let mut held = 0;
    // Finale frames after the human landed a triangle there, and the
    // finale presses the award paid or turned away.
    let mut finale_landed = 0u32;
    let mut finale_awards = [0u32; 2];
    for scenario in 0..24 {
        let mode = [
            DanceMode::Qualifier,
            DanceMode::Finals,
            DanceMode::FreePlay,
            DanceMode::HowTo,
        ][scenario % 4];
        // Scenario 0 keeps its hands off, as the retail capture's run did.
        let density = [0, 8, 20, 40, 120][scenario.min(1) * (1 + rng.below(4) as usize)];
        // The hall's frame step: `DAT_1F800393` reads `3` in every retail
        // capture of the dance, and the finale's sprite programs are timed
        // to it.
        let dt = 3u32;
        let seed = rng.next();

        let mut g = DanceGame::from_overlay_for_mode(&overlay, mode).expect("run");
        g.attach_clip_bank(&bank_records);
        let mut track = DanceCameraTrack::from_overlay(&overlay).expect("the camera track");
        let best = rng.below(700);
        g.set_best_score(best);

        cpu.mem = clean.clone();
        cpu.regs.r[GP] = gp;
        state.set(seed);
        cpu.mem.wr32(STATE, 6);
        cpu.mem.wr32(MODE, mode as u32);
        // What the entry `FUN_801CEF54` leaves for the head's camera block:
        // the track's counters and its ease table; and the save's best.
        cpu.mem.wr32(CAMERA_TIMER, 0);
        cpu.mem.wr32(CAMERA_KEY, u32::MAX);
        for (i, e) in dance_camera_ease_table().iter().enumerate() {
            cpu.mem.wr16(CAMERA_EASE + 2 * i as u32, *e as u16);
        }
        cpu.mem.wr32(BEST, best);
        cpu.mem.wr8(0x1F80_0393, dt as u8);
        let n = g.dancer_count() as u32;
        for s in 0..n {
            let a = ACTORS + s * 0x100;
            let kind = g.dancer_kind(s as usize) as u32;
            let desc = dc::KIND_TABLE_VA + kind * dc::KIND_STRIDE as u32;
            let idle = cpu.mem.rd16(desc + 0x10);
            let rate = cpu.mem.rd16(desc + 0x14);
            cpu.mem.wr32(a + 0x48, desc);
            cpu.mem.wr16(a + 0x5A, s as u16);
            cpu.mem.wr16(a + 0x5C, idle & 0x1FF);
            cpu.mem.wr16(a + 0x5E, 0xFFFF);
            cpu.mem.wr16(a + 0x6A, rate);
            cpu.mem.wr32(KIND + s * 4, kind);
            cpu.mem.wr32(STOCK + s * 4, 3);
        }
        // Every third scenario past the first four keeps its triangles for
        // the finale (states 0xB / 0xC) and spends them on its combo slots
        // there: the landed triangle's finale pay (`0x801D1CF8..0x801D1D30`)
        // and, once the wipe closes judging, the pause flag's turn-away
        // (`0x801D1B44`).
        let finale_hunt = scenario >= 4 && scenario % 3 == 2;
        let mut frame = 0;
        loop {
            let mut edge: u32 = if density != 0 && rng.below(density as u32) == 0 {
                [0x80, 0x20, 0x10][rng.below(3) as usize]
            } else {
                0
            };
            if finale_hunt {
                if g.in_finale() && g.on_combo_slot() {
                    edge = 0x10;
                } else if edge == 0x10 {
                    edge = 0;
                }
            }
            cpu.mem.wr32(PAD_EDGE, edge);
            // The lesson's two holds on the floor, raised for a stretch of
            // the song on the odd scenarios past the first four: the song
            // hold `DAT_801D5138` stops the song timer (`0x801D0050`) and the
            // load gate `DAT_801D5830` the row counter's wrap
            // (`0x801D0090`) and every press (`0x801D1B8C`).
            if scenario >= 4 && scenario % 2 == 1 {
                let hold = (200..260).contains(&frame);
                let gate = (400..440).contains(&frame) || (1200..1240).contains(&frame);
                cpu.mem.wr32(0x801D_5138, u32::from(hold));
                cpu.mem.wr32(0x801D_5830, u32::from(gate));
                let mut hall = g.tutorial_hall(Default::default());
                hall.song_hold = u32::from(hold);
                hall.load_gate = u32::from(gate);
                g.apply_tutorial_hall(&hall);
            }
            // The hunted finale presses, through the award on its own from
            // the synced state first.
            let dir = match edge {
                0x10 => Some(DanceDir::C),
                0x80 => Some(DanceDir::A),
                0x20 => Some(DanceDir::B),
                _ => None,
            };
            // A direction under the latch is the tick's to hold back, and the
            // port's run starts with the song.
            let latched = dir != Some(DanceDir::C) && g.dancer_probe(0).latch != 0;
            let singing = (10..=12).contains(&cpu.mem.rd32(STATE));
            if let Some(dir) = dir.filter(|_| singing && !latched) {
                // And a triangle on the top lane, which the song rarely has.
                if dir == DanceDir::C && g.dancer_gauge(0) < 2000 {
                    let kept = cpu.mem.rd32(GAUGE);
                    let mut top = g.clone();
                    let mut hall = top.tutorial_hall(Default::default());
                    hall.gauge = 2500;
                    hall.song_hold = cpu.mem.rd32(0x801D_5138);
                    top.apply_tutorial_hall(&hall);
                    cpu.mem.wr32(GAUGE, 2500);
                    probe_award(&mut cpu, &top, edge, dir);
                    cpu.mem.wr32(GAUGE, kept);
                }
                let [paid, away] = probe_award(&mut cpu, &g, edge, dir);
                if finale_hunt && edge == 0x10 {
                    finale_awards[0] += paid;
                    finale_awards[1] += away;
                }
            }
            assert_eq!(cpu.call(SM, &[SM_ACTOR]), Stop::Returned, "frame {frame}");
            // The head's best-score raise and camera keyframe track.
            g.raise_best_score();
            let pose = track.tick(mode, dt as u8);
            let camera = |cpu: &mut Cpu| DanceCameraPose {
                angles: std::array::from_fn(|i| cpu.mem.rd16(0x8007_B790 + 2 * i as u32) as i16),
                eye: std::array::from_fn(|i| cpu.mem.rd32(0x8008_40B8 + 4 * i as u32) as i32),
            };
            assert_eq!(
                (cpu.mem.rd32(BEST), pose.map(|_| camera(&mut cpu))),
                (g.best_score(), pose),
                "scenario {scenario} frame {frame}: the head's best and camera"
            );
            let now = cpu.mem.rd32(STATE);
            for s in 0..n {
                let stop = cpu.call(TICK, &[ACTORS + s * 0x100]);
                assert_eq!(stop, Stop::Returned, "frame {frame} dancer {s}");
            }
            // The frame state `0xC` hands over still ticks the dancers.
            if (10..=12).contains(&now) || now == 0x14 {
                g.advance_pressing(
                    dt,
                    match edge {
                        0x80 => Some(DanceDir::A),
                        0x20 => Some(DanceDir::B),
                        0x10 => Some(DanceDir::C),
                        _ => None,
                    },
                );
            } else {
                g.advance_idle_clips(dt);
            }
            let retail: Vec<Row> = (0..n as usize).map(|s| row_of(&mut cpu, s)).collect();
            let port: Vec<Row> = (0..n as usize).map(|s| port_row(&g, s)).collect();
            held += retail.iter().filter(|r| r.clamp).count();
            assert_eq!(
                (retail, now == 0x14, (10..=12).contains(&now) && now != 10),
                (port, g.finished(), g.in_finale()),
                "scenario {scenario} mode {mode:?} density {density} dt {dt} frame {frame} state {now:#x} phase {:#x} song {:#x} wipe {:#x}",
                cpu.mem.rd32(PHASE),
                cpu.mem.rd32(SONG),
                cpu.mem.rd32(0x801D_515C),
            );
            // The words the how-to script reads off the floor: the miss
            // window, the triangle window (which only that script steps) and
            // the frames danced.
            let hall = g.tutorial_hall(Default::default());
            assert_eq!(
                (
                    cpu.mem.rd32(0x801D_5140),
                    cpu.mem.rd32(FEEDBACK),
                    cpu.mem.rd32(0x801D_5150)
                ),
                (
                    hall.miss_window as u32,
                    hall.feedback as u32,
                    hall.progress as u32
                ),
                "scenario {scenario} frame {frame} state {now:#x}: the lesson's words"
            );
            // The retail capture `minigame_dance_retail_judged`, a hands-off
            // qualifier, holds the two rivals on 295 and 280 at this point of
            // the song.
            if scenario == 0 && cpu.mem.rd32(SONG) == 19800 {
                let scores: Vec<u32> = (0..n as usize).map(|s| g.dancer_score(s)).collect();
                assert_eq!(scores, [0, 295, 280], "the capture's tally");
                anchored = true;
            }
            finale_landed += u32::from(g.in_finale() && g.finale_landed(0));
            frame += 1;
            assert!(frame < 20_000, "scenario {scenario}: the song never ends");
            if now == 0x14 {
                break;
            }
        }
        // The results state's first pass: the three floor scores into the
        // field VM's counter slots, and the grade that clears the pass flag.
        cleared.set(None);
        assert_eq!(
            cpu.call(SM, &[SM_ACTOR]),
            Stop::Returned,
            "the results pass"
        );
        let slots: [i16; 3] =
            std::array::from_fn(|i| cpu.mem.rd16(0x801C_6460 + 2 * i as u32) as i16);
        assert_eq!(
            (slots, cleared.get() == Some(WIN_FLAG_ID)),
            (g.results_counter_slots(), g.results_clear_win_flag()),
            "scenario {scenario} mode {mode:?}: the results pass"
        );
        graded[usize::from(g.results_clear_win_flag())] += 1;
        finals.push(
            (0..n as usize)
                .map(|s| g.dancer_score(s))
                .collect::<Vec<_>>(),
        );
    }
    eprintln!("closing tallies {finals:?}");
    assert!(anchored, "the hands-off run passed the capture's point");
    assert!(graded.iter().all(|&n| n > 0), "won / lost {graded:?}");
    assert!(held > 100, "held {held}");
    assert!(finale_landed > 0, "a triangle landed in the finale");
    assert!(
        finale_awards.iter().all(|&n| n > 0),
        "finale awards paid / turned away {finale_awards:?}"
    );
    let banners = BANNERS.with(|b| b.borrow().clone());
    assert_eq!(
        banners.into_iter().collect::<Vec<_>>(),
        [0x0A, 0x0B, 0x13, 0x14, 0x15],
        "every rating banner is seated"
    );
}

/// The count-in, states `3..=7` of `FUN_801CF470` from the READY banner to
/// the beat clock's first frame, one state-machine call a game frame at the
/// hall's step of three, against `CountIn` (one animator run every three
/// vsyncs): the state, the `GO!` accumulator `DAT_801D515C`, the cue latch,
/// the two cues on the cue slot, the `GO!` brightness the emitter is handed,
/// and the lead-in count `DAT_801D513C`.
#[test]
fn the_count_in_runs_as_retail_runs_it() {
    use legaia_engine_minigames::dance::{CountIn, CountInStage};
    differential!(prot(980, SM));
    const SM: u32 = 0x801C_F470;
    const SM_ACTOR: u32 = ACTORS + 0x800;
    const GO_ACC: u32 = 0x801D_515C;
    const LATCH: u32 = 0x801D_5134;
    const LEAD: u32 = 0x801D_513C;
    const BANNER: u32 = 0x801D_5158;
    const CUE_SLOT: u32 = 0x8007_B6D8;
    let Some((mut cpu, state, _, _)) = hall() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    for va in [
        0x801D_231C,
        0x801D_32F8,
        0x801D_414C,
        0x8002_4EE4,
        0x8001_FC00,
        0x8001_E54C,
        0x8003_DE7C,
        0x8002_6478,
        0x8005_67A8,
    ] {
        cpu.stub(va, 0);
    }
    let go = Rc::new(Cell::new(None::<i32>));
    {
        let go = go.clone();
        // The hub emitter: the banner halves in state 3, `GO!` (widget
        // `0x0C`) in states 4 / 5.
        cpu.hook(0x801D_2F38, move |r, _| {
            if r.r[psx_retail_exec::A2] == 0xC {
                go.set(Some(r.r[psx_retail_exec::A3] as i32));
            }
        });
    }
    cpu.mem.wr32(0x8007_B888, BANK);
    cpu.mem.wr32(0x8007_B85C, 0x8010_0000);
    for mode in [DanceMode::Qualifier, DanceMode::Finals, DanceMode::FreePlay] {
        state.set(0x0BAD_5EED);
        for a in [GO_ACC, LATCH, LEAD, BANNER] {
            cpu.mem.wr32(a, 0);
        }
        cpu.mem.wr32(STATE, 3);
        cpu.mem.wr32(MODE, mode as u32);
        cpu.mem.wr8(0x1F80_0393, 3);
        let mut port = CountIn::new();
        let mut cues = 0;
        for frame in 0..200 {
            cpu.mem.wr16(CUE_SLOT, 0);
            cpu.mem.wr32(PAD_EDGE, 0);
            go.set(None);
            assert_eq!(cpu.call(SM, &[SM_ACTOR]), Stop::Returned, "frame {frame}");
            let step = port.step();
            assert!(step.ran);
            port.step();
            port.step();
            let ctx = format!("{mode:?} frame {frame}");
            let now = cpu.mem.rd32(STATE);
            let stage = match now {
                3 => CountInStage::Ready,
                4 => CountInStage::GoIn,
                5 => CountInStage::GoOut,
                6 => CountInStage::Done,
                7 | 10 => CountInStage::LeadIn,
                other => panic!("{ctx}: state {other}"),
            };
            assert_eq!(stage, port.stage(), "{ctx}: the state");
            assert_eq!(
                (cpu.mem.rd32(GO_ACC) as i32, go.get()),
                (
                    port.view()
                        .go
                        .map_or(cpu.mem.rd32(GO_ACC) as i32, |g| g / 2),
                    step.go
                ),
                "{ctx}: GO!"
            );
            let slot = cpu.mem.rd16(CUE_SLOT);
            assert_eq!((slot != 0).then_some(slot), step.cue, "{ctx}: the cue");
            cues += usize::from(step.cue.is_some());
            if stage == CountInStage::LeadIn {
                assert_eq!(cpu.mem.rd32(LEAD) as i32, port.lead(), "{ctx}: the lead-in");
            }
            if now == 10 {
                assert!(
                    step.done || port.lead() <= 1,
                    "{ctx}: the beat clock starts"
                );
                break;
            }
            assert!(frame < 199, "{ctx}: the count-in never ends");
        }
        assert_eq!(cues, 2, "{mode:?}: the intro and the start cue");
    }
}

/// The dev counter `_DAT_8007B6D0` raised over a song, which only the two
/// debug menus do (PROT 0897's pad ring at `0x801EA00C` / `0x801EA030`, PROT
/// 0971's store at `0x801CED54`). Retail-only: the port holds the word at
/// zero (`DanceGame::rival_hud_visible`), so this pins what that decision
/// leaves out. With it up the head skips the best-score raise and the camera
/// keyframe track (`0x801CF4F8..0x801CF500`) and the tail skips the song-end
/// test (`0x801D00B0..0x801D00B8`), so the song never hands over; with it
/// clear the same run does.
#[test]
fn the_dev_counter_freezes_the_dance_head_and_holds_the_song_open() {
    differential!(prot(980, SM));
    const SM: u32 = 0x801C_F470;
    const SM_ACTOR: u32 = ACTORS + 0x800;
    const DEV: u32 = 0x8007_B6D0;
    let Some((mut cpu, state, overlay, _)) = hall() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    for va in [
        0x801D_231C,
        0x801D_2F38,
        0x801D_32F8,
        0x801D_414C,
        0x8002_4EE4,
        0x8001_FC00,
        0x8001_E54C,
        0x8003_DE7C,
        0x8002_6478,
        0x8005_67A8,
    ] {
        cpu.stub(va, 0);
    }
    cpu.mem.wr32(0x8007_B888, BANK);
    cpu.mem.wr32(0x8007_B85C, 0x8010_0000);
    cpu.stub(0x8003_CE34, 0);
    let clean = cpu.mem.clone();
    let gp = cpu.regs.r[GP];
    let mut ended = [None; 2];
    let mut wrapped = false;
    for (k, dev) in [0u32, 1].into_iter().enumerate() {
        cpu.mem = clean.clone();
        cpu.regs.r[GP] = gp;
        state.set(0x1234_5678);
        cpu.mem.wr32(STATE, 10);
        cpu.mem.wr32(MODE, DanceMode::Qualifier as u32);
        // The clear run starts near the end of the key table, so the key
        // wraps back to 1 (`0x801CF550..0x801CF580`) within the song; the
        // port's track is seated alike and held against it.
        cpu.mem.wr32(CAMERA_TIMER, 5);
        cpu.mem.wr32(CAMERA_KEY, 11);
        let mut track = DanceCameraTrack::from_overlay(&overlay).expect("the camera track");
        track.seat_counters(11, 5);
        for (i, e) in dance_camera_ease_table().iter().enumerate() {
            cpu.mem.wr16(CAMERA_EASE + 2 * i as u32, *e as u16);
        }
        cpu.mem.wr32(BEST, 10);
        cpu.mem.wr32(SCORE, 500);
        cpu.mem.wr8(0x1F80_0393, 3);
        cpu.mem.wr32(DEV, dev);
        let camera = |cpu: &mut Cpu| {
            (
                cpu.mem.read(0x8007_B790, 6),
                cpu.mem.read(0x8008_40B8, 12),
                cpu.mem.rd32(CAMERA_KEY),
            )
        };
        let start = camera(&mut cpu);
        for frame in 0..12_000 {
            cpu.mem.wr32(PAD_EDGE, 0);
            assert_eq!(cpu.call(SM, &[SM_ACTOR]), Stop::Returned, "frame {frame}");
            if dev == 0 {
                let pose = track.tick(DanceMode::Qualifier, 3).expect("a pose");
                let got = DanceCameraPose {
                    angles: std::array::from_fn(|i| {
                        cpu.mem.rd16(0x8007_B790 + 2 * i as u32) as i16
                    }),
                    eye: std::array::from_fn(|i| cpu.mem.rd32(0x8008_40B8 + 4 * i as u32) as i32),
                };
                assert_eq!(got, pose, "frame {frame}: the camera");
                wrapped |= cpu.mem.rd32(CAMERA_KEY) == 1;
            } else {
                assert_eq!(camera(&mut cpu), start, "frame {frame}: the camera holds");
                assert_eq!(cpu.mem.rd32(BEST), 10, "frame {frame}: no best raise");
            }
            if cpu.mem.rd32(STATE) != 10 {
                ended[k] = Some(frame);
                break;
            }
        }
        if dev == 0 {
            assert_eq!(cpu.mem.rd32(BEST), 500, "the clear run raises the best");
            assert_ne!(camera(&mut cpu), start, "the clear run moves the camera");
        }
    }
    assert!(ended[0].is_some(), "the clear run hands the song over");
    assert_eq!(ended[1], None, "the raised counter holds the song open");
    assert!(wrapped, "the key wrapped");
}

/// The state machine `FUN_801CF470`'s opening states, each body entered from
/// the head with every call out of the routine stubbed: state 1 maps the
/// calling script's story flags onto the floor mode (against
/// `dance_mode_from_flags`), and state 3 streams the mode's song (against
/// `song_loader_index`) and steps free play's song counter (against
/// `next_free_play_song`), held until the hall's wait counter reaches `0x6F`.
#[test]
fn the_opening_states_pick_the_floor_and_the_song_as_retail_does() {
    use legaia_engine_minigames::dance::{
        dance_mode_from_flags, next_free_play_song, song_loader_index,
    };
    differential!(prot(980, SM));
    const SM: u32 = 0x801C_F470;
    const SM_END: u32 = 0x801D_0190;
    const WAIT: u32 = 0x801D_5158;
    const SONG_COUNTER: u32 = 0x8008_4468;
    let (Some(mut cpu), Some(d)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    cpu.mem
        .load(OVERLAY_BASE, &d.read_entry(980).expect("PROT 0980"));
    cpu.stub_outside = Some((SM, SM_END));
    let flags = Rc::new(Cell::new(0u32));
    {
        let flags = flags.clone();
        cpu.hook(0x8003_CE64, move |r, _| {
            let bit = match r.r[psx_retail_exec::A0] {
                0x133 => 1,
                0x134 => 2,
                0x135 => 4,
                0x428 => 8,
                f => panic!("flag {f:#x}"),
            };
            r.r[V0] = u32::from(flags.get() & bit != 0);
        });
    }
    let loaded = Rc::new(Cell::new(None::<u32>));
    {
        let loaded = loaded.clone();
        cpu.hook(0x8001_FC00, move |r, _| {
            loaded.set(Some(r.r[psx_retail_exec::A0]))
        });
    }
    let actor = 0x8014_0000;
    // State 1, over every set of the four flags.
    for set in 0..16u32 {
        flags.set(set);
        cpu.mem.wr32(STATE, 1);
        cpu.mem.wr32(MODE, 0);
        assert_eq!(cpu.call(SM, &[actor]), Stop::Returned);
        let bit = |f: u16| {
            set & match f {
                0x133 => 1,
                0x134 => 2,
                0x135 => 4,
                _ => 8,
            } != 0
        };
        assert_eq!(
            cpu.mem.rd32(MODE),
            dance_mode_from_flags(bit).value(),
            "flags {set:#06b}"
        );
    }
    // State 3, over every mode, free-play counter and a wait either side of
    // its bound.
    let modes = [
        DanceMode::Qualifier,
        DanceMode::Finals,
        DanceMode::HowTo,
        DanceMode::FreePlay,
    ];
    for mode in modes {
        for counter in 0..4u32 {
            for wait in [0x6Eu32, 0x6F, 0x90] {
                cpu.mem.wr32(STATE, 3);
                cpu.mem.wr32(MODE, mode.value());
                cpu.mem.wr32(SONG_COUNTER, counter);
                cpu.mem.wr32(WAIT, wait);
                loaded.set(None);
                assert_eq!(cpu.call(SM, &[actor]), Stop::Returned);
                let at = format!("mode {mode:?} counter {counter} wait {wait:#x}");
                if wait < 0x6F {
                    assert_eq!((loaded.get(), cpu.mem.rd32(STATE)), (None, 3), "{at}");
                    continue;
                }
                assert_eq!(
                    loaded.get(),
                    Some(u32::from(song_loader_index(mode, counter))),
                    "{at}: the song"
                );
                let after = if mode == DanceMode::FreePlay {
                    next_free_play_song(counter)
                } else {
                    counter
                };
                assert_eq!(cpu.mem.rd32(SONG_COUNTER), after, "{at}: the counter");
                assert_eq!(cpu.mem.rd32(STATE), 4, "{at}: the state");
            }
        }
    }
}

/// The results state `0x14` of `FUN_801CF470` (`0x801CFE58..0x801CFF64`),
/// its body entered from the head with every call out of the routine
/// stubbed, over every floor mode, the scores either side of each mode's
/// bound and the fade accumulator `DAT_801D515C` either side of its `0x100`
/// exit, at the hall's step of three: whether it clears the pass flag `0x50A`
/// (`FUN_8003CE34`) against `DanceGame::results_clear_win_flag`, the three
/// script-counter slots `0x801C6460` against `results_counter_slots`, and the
/// accumulator and the exit call `FUN_801D414C` against the real `World`'s
/// results step.
#[test]
fn the_results_state_grades_and_leaves_as_retail_does() {
    use legaia_engine_minigames::dance::HALL_FRAME_STEP;
    differential!(prot(980, SM));
    const SM: u32 = 0x801C_F470;
    const SM_END: u32 = 0x801D_0190;
    const SCORES: u32 = 0x801D_53CC;
    const FADE: u32 = 0x801D_515C;
    const SLOTS: u32 = 0x801C_6460;
    let (Some(mut cpu), Some(d)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let overlay = d.read_entry(980).expect("PROT 0980");
    cpu.mem.load(OVERLAY_BASE, &overlay);
    cpu.stub_outside = Some((SM, SM_END));
    let cleared = Rc::new(Cell::new(None::<u32>));
    {
        let cleared = cleared.clone();
        cpu.hook(0x8003_CE34, move |r, _| {
            cleared.set(Some(r.r[psx_retail_exec::A0]))
        });
    }
    let exited = Rc::new(Cell::new(false));
    {
        let exited = exited.clone();
        cpu.hook(0x801D_414C, move |_, _| exited.set(true));
    }
    let mut rng = crate::common::Rng(0x5245_5355);
    let actor = 0x8014_0000;
    let (mut graded, mut left) = ([0u32; 2], 0u32);
    for round in 0..2000 {
        let mode = [
            DanceMode::Qualifier,
            DanceMode::Finals,
            DanceMode::HowTo,
            DanceMode::FreePlay,
        ][rng.below(4) as usize];
        let mut g = DanceGame::from_overlay_for_mode(&overlay, mode).expect("run");
        let n = g.dancer_count();
        let mut scores = [0u32; 3];
        let human = rng.below(1000);
        for (i, s) in scores.iter_mut().enumerate().take(n) {
            *s = match (i, rng.below(3)) {
                (0, _) => human,
                (_, 0) => human,
                (_, 1) => human + 1 + rng.below(3),
                _ => rng.below(1000),
            };
        }
        if mode == DanceMode::HowTo && rng.below(2) == 0 {
            scores[0] = 0x12C + rng.below(2);
        }
        for (i, s) in scores.iter().enumerate().take(n) {
            g.set_dancer_score(i, *s);
        }
        let acc = [0u32, 0x80, 0xF0, 0xF3, 0xF4, 0xFF][rng.below(6) as usize];

        cpu.mem.wr32(STATE, 0x14);
        cpu.mem.wr32(MODE, mode.value());
        for (i, s) in scores.iter().enumerate() {
            cpu.mem.wr32(SCORES + 4 * i as u32, *s);
        }
        cpu.mem.load(SLOTS, &[0xEE; 6]);
        cpu.mem.wr32(FADE, acc);
        cpu.mem.wr8(0x1F80_0393, HALL_FRAME_STEP as u8);
        cleared.set(None);
        exited.set(false);
        assert_eq!(cpu.call(SM, &[actor]), Stop::Returned, "round {round}");
        let at = format!("round {round}: mode {mode:?} scores {scores:?} acc {acc:#x}");

        let clear = cleared.get().is_some();
        if clear {
            assert_eq!(cleared.get(), Some(0x50A), "{at}");
        }
        assert_eq!(clear, g.results_clear_win_flag(), "{at}: the pass flag");
        let slots: [i16; 3] = std::array::from_fn(|i| cpu.mem.rd16(SLOTS + 2 * i as u32) as i16);
        assert_eq!(slots, g.results_counter_slots(), "{at}: the counter slots");

        let mut w = legaia_engine_core::world::World::new();
        let (port_acc, port_exit) = w.drive_dance_results_step(acc);
        assert_eq!(cpu.mem.rd32(FADE), port_acc, "{at}: the fade");
        assert_eq!(exited.get(), port_exit, "{at}: the exit");
        graded[usize::from(clear)] += 1;
        left += u32::from(exited.get());
    }
    assert!(
        graded.iter().all(|&n| n > 100) && left > 100,
        "graded {graded:?} left {left}"
    );
}

/// The how-to run's hall state `2` of `FUN_801CF470` (`0x801CFA18..0x801CFA5C`),
/// which mode `2` alone reaches (state 1's `+2` skip at `0x801CF9F4..0x801CFA08`):
/// it waits while the lesson holds the load gate `DAT_801D5830` up, and on
/// the pass that finds it down zeroes the cue latch, the count-in clock, the
/// beat track's flash and the human's gauge and moves to the READY state 3,
/// whose first banner run is the pass after. Retail runs one hall pass per
/// three vsyncs; the real `World` hall (`World::tick_dance`) is driven three
/// vsyncs a pass under the same gate, from a how-to `World::enter_dance`.
#[test]
fn the_how_to_hall_waits_on_the_load_gate_as_retail_does() {
    use legaia_engine_minigames::dance::CountInStage;
    differential!(prot(980, SM));
    const SM: u32 = 0x801C_F470;
    const SM_ACTOR: u32 = ACTORS + 0x800;
    const GATE: u32 = 0x801D_5830;
    const LATCH: u32 = 0x801D_5134;
    const CLOCK: u32 = 0x801D_5158;
    const FLASH: u32 = 0x801D_512C;
    let Some((mut cpu, _, overlay, _)) = hall() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    for va in [
        0x801D_231C,
        0x801D_32F8,
        0x801D_414C,
        0x8002_4EE4,
        0x8001_FC00,
        0x8001_E54C,
        0x8003_DE7C,
        0x8002_6478,
        0x8005_67A8,
        0x801D_2F38,
    ] {
        cpu.stub(va, 0);
    }
    let banner = Rc::new(Cell::new(false));
    {
        let banner = banner.clone();
        cpu.hook(0x801D_2D98, move |_, _| banner.set(true));
    }
    cpu.mem.wr32(0x8007_B888, BANK);
    cpu.mem.wr32(0x8007_B85C, 0x8010_0000);
    // State 1 raises the gate for every mode (`0x801CF984..0x801CF98C`) and
    // only READY's state 3 drops it, which mode `2` reaches through state 2;
    // the lesson's opening prompt (its state `0`, `the_how_to_script_runs_as_retail_runs_it`)
    // stores no gate. So with no press the how-to hall stays parked.
    {
        let mut w = legaia_engine_core::world::World::new();
        let game = DanceGame::from_overlay_for_mode(&overlay, DanceMode::HowTo).expect("how-to");
        w.enter_dance(game);
        for v in 0..300 {
            let (stage, frame) = w.drive_dance_hall_vsync(None).expect("the count-in");
            assert_eq!((stage, frame), (CountInStage::Parked, 0), "vsync {v}");
        }
    }
    let mut checked = 0;
    for held in [1usize, 2, 5] {
        cpu.mem.wr32(STATE, 2);
        cpu.mem.wr32(MODE, DanceMode::HowTo.value());
        cpu.mem.wr8(0x1F80_0393, 3);
        for (a, v) in [(LATCH, 2), (CLOCK, 0x40), (FLASH, 7), (GAUGE, 900)] {
            cpu.mem.wr32(a, v);
        }
        let mut w = legaia_engine_core::world::World::new();
        let game = DanceGame::from_overlay_for_mode(&overlay, DanceMode::HowTo).expect("how-to");
        w.enter_dance(game);
        for pass in 0..held + 6 {
            let gate = pass < held;
            cpu.mem.wr32(GATE, u32::from(gate));
            cpu.mem.wr32(PAD_EDGE, 0);
            banner.set(false);
            assert_eq!(cpu.call(SM, &[SM_ACTOR]), Stop::Returned, "pass {pass}");
            let (was, before) = w
                .minigames
                .dance_countin
                .as_ref()
                .map_or((CountInStage::Parked, 0), |c| (c.stage(), c.frame()));
            let mut port = None;
            for _ in 0..3 {
                port = w.drive_dance_hall_vsync(Some(gate));
            }
            let ctx = format!("held {held} pass {pass}");
            let state = cpu.mem.rd32(STATE);
            let (stage, frame) = port.expect("the count-in");
            let retail_stage = match state {
                2 => CountInStage::Parked,
                3 => CountInStage::Ready,
                other => panic!("{ctx}: state {other}"),
            };
            assert_eq!(
                (retail_stage, banner.get()),
                (stage, was == CountInStage::Ready && frame != before),
                "{ctx}: the hall"
            );
            // Off the park, the clock READY draws next (the tail adds `dt`
            // to it every pass).
            if stage != CountInStage::Parked {
                assert_eq!(cpu.mem.rd32(CLOCK) as i32, frame, "{ctx}: the clock");
            }
            if pass == held {
                // The release pass: the words it zeroes.
                let zeroed = [LATCH, FLASH, GAUGE].map(|a| cpu.mem.rd32(a));
                assert_eq!(zeroed, [0; 3], "{ctx}: the release");
                let g = w.minigames.dance.as_ref().expect("the run");
                let hall = g.tutorial_hall(Default::default());
                assert_eq!(
                    (hall.gauge, hall.track_flash),
                    (0, 0),
                    "{ctx}: the port's release"
                );
            }
            checked += 1;
        }
    }
    assert!(checked > 20);
}
