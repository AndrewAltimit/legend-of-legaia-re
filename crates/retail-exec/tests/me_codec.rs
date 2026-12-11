//! The `"ME"` art-animation archive reader `FUN_8002B28C` and its
//! channel-delta codec `FUN_8002A9CC` against `me_archive::{parse,
//! decode_channel_delta}`.
//!
//! The reader runs over every archive at the head of a `0x10800`-byte slot of
//! `summon.dat` / `readef.DAT` (extraction 893 / 894), every entry, the
//! decoded keyframe stream compared whole. The codec then runs alone over
//! generated streams that reach every selector (12-bit literal, positive and
//! negative delta off the previous part, positive and negative nibble), at
//! part and frame counts past the shipped ones.

use crate::common::{Rng, disc, scus_cpu};
use legaia_actor_formats::me_archive;
use psx_retail_exec::{Stop, V0};

const READ: u32 = 0x8002_B28C;
const CODEC: u32 = 0x8002_A9CC;
const SRC: u32 = 0x8010_0000;
const DST: u32 = 0x8013_0000;
const SLOT: usize = 0x10800;

#[test]
fn the_archive_reader_matches_retail_over_the_disc() {
    differential!(scus(READ), scus(CODEC));
    let (Some(mut cpu), Some(d)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let (mut archives, mut entries, mut fails) = (0, 0, Vec::new());
    for prot in [893usize, 894] {
        let bytes = d.read_entry(prot).expect("side-band entry");
        for slot in bytes.chunks(SLOT) {
            let Ok(arc) = me_archive::parse(slot) else {
                continue;
            };
            archives += 1;
            cpu.mem.load(SRC, slot);
            for n in 0..arc.len() {
                let Ok(port) = arc.entry(n) else { continue };
                cpu.mem.load(DST, &vec![0xEE; port.len() + 64]);
                assert_eq!(cpu.call(READ, &[SRC, DST, n as u32]), Stop::Returned);
                let retail = cpu.mem.read(DST, port.len());
                let past = cpu.mem.read(DST + port.len() as u32, 64);
                entries += 1;
                if (retail != port || past.iter().any(|b| *b != 0xEE)) && fails.len() < 6 {
                    let at = retail.iter().zip(&port).position(|(a, b)| a != b);
                    fails.push(format!("PROT {prot} entry {n}: first diff {at:?}"));
                }
            }
        }
    }
    // The codec on its own, once, so the declaration's entry is direct.
    let src = gen_stream(&mut Rng(1), 3, 4);
    cpu.mem.load(SRC, &src);
    assert_eq!(cpu.call(CODEC, &[DST, SRC]), Stop::Returned);
    assert!(fails.is_empty(), "{}", fails.join("\n"));
    assert!(archives >= 6 && entries > 50, "{archives} {entries}");
}

/// The reader over generated archives: raw entries (copied verbatim, the
/// size returned - a zero-size one copies nothing), compressed ones, an index
/// past the count and a broken magic in either byte (nothing written, `0`
/// returned).
#[test]
fn the_archive_reader_matches_retail_over_generated_archives() {
    differential!(scus(READ));
    let Some(mut cpu) = scus_cpu() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let mut rng = Rng(0x4D45_4152);
    let (mut raw, mut empty, mut refused) = (0u32, 0u32, 0u32);
    for round in 0..600 {
        let count = 1 + rng.below(6) as usize;
        let bodies: Vec<(bool, Vec<u8>)> = (0..count)
            .map(|_| match rng.below(3) {
                0 => {
                    let (parts, frames) = (1 + rng.below(3) as usize, 1 + rng.below(4) as usize);
                    (true, gen_stream(&mut rng, parts, frames))
                }
                1 => (false, Vec::new()),
                _ => (
                    false,
                    (0..1 + rng.below(0x80)).map(|_| rng.next() as u8).collect(),
                ),
            })
            .collect();
        let mut arc = vec![b'M', b'E', count as u8];
        for (packed, b) in &bodies {
            arc.extend_from_slice(
                &(b.len() as u16 | if *packed { 0x8000 } else { 0 }).to_le_bytes(),
            );
        }
        for (_, b) in &bodies {
            arc.extend_from_slice(b);
        }
        arc.extend_from_slice(&[0; 0x40]);
        match rng.below(8) {
            0 => arc[0] = b'm',
            1 => arc[1] = b'e',
            _ => {}
        }
        let n = if rng.below(6) == 0 {
            count + rng.below(4) as usize
        } else {
            rng.below(count as u32) as usize
        };
        let ctx = format!(
            "round {round} entry {n} of {count}, magic {:02x?}",
            &arc[..2]
        );
        let port = me_archive::parse(&arc).ok().and_then(|a| a.entry(n).ok());
        cpu.mem.load(SRC, &arc);
        cpu.mem.load(DST, &vec![0xEE; 0x2000]);
        assert_eq!(
            cpu.call(READ, &[SRC, DST, n as u32]),
            Stop::Returned,
            "{ctx}"
        );
        let ret = cpu.regs.r[V0];
        match port {
            None => {
                assert_eq!(ret, 0, "{ctx}: the return");
                assert!(
                    cpu.mem.read(DST, 0x2000).iter().all(|b| *b == 0xEE),
                    "{ctx}: written"
                );
                refused += 1;
            }
            Some(port) => {
                assert_eq!(cpu.mem.read(DST, port.len()), port, "{ctx}");
                assert!(
                    cpu.mem
                        .read(DST + port.len() as u32, 0x40)
                        .iter()
                        .all(|b| *b == 0xEE),
                    "{ctx}: past the entry"
                );
                if !bodies[n].0 {
                    assert_eq!(ret, port.len() as u32, "{ctx}: the raw entry's return");
                    raw += u32::from(!port.is_empty());
                    empty += u32::from(port.is_empty());
                }
            }
        }
    }
    assert!(
        raw > 50 && empty > 50 && refused > 50,
        "{raw} {empty} {refused}"
    );
}

/// A codec stream of `parts` x `frames` values with every selector drawn at
/// random, and room behind each stream for whatever the draws consume.
fn gen_stream(rng: &mut Rng, parts: usize, frames: usize) -> Vec<u8> {
    let values = parts * 6 * frames;
    let mut bits: Vec<u8> = Vec::new();
    for _ in 0..values {
        let sel: &[u8] = match rng.below(5) {
            0 => &[1],
            1 => &[0, 1],
            2 => &[0, 0, 1],
            3 => &[0, 0, 0, 1],
            _ => &[0, 0, 0, 0],
        };
        bits.extend_from_slice(sel);
    }
    let mut bit_bytes = vec![0u8; bits.len().div_ceil(8) + 4];
    for (i, b) in bits.iter().enumerate() {
        bit_bytes[i >> 3] |= b << (7 - (i & 7));
    }
    let nibs: Vec<u8> = (0..values / 2 + 4).map(|_| rng.next() as u8).collect();
    let mut bytes = vec![parts as u8, frames as u8];
    bytes.extend((0..values + 4).map(|_| rng.next() as u8));
    let mut src = vec![0x40 | (rng.below(0x40) as u8)];
    src.extend_from_slice(&(bit_bytes.len() as u16).to_le_bytes());
    src.extend_from_slice(&((bit_bytes.len() + nibs.len()) as u16).to_le_bytes());
    src.extend_from_slice(&bit_bytes);
    src.extend_from_slice(&nibs);
    src.extend_from_slice(&bytes);
    src
}

#[test]
fn the_codec_matches_retail_over_generated_streams() {
    differential!(scus(CODEC));
    let Some(mut cpu) = scus_cpu() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let mut rng = Rng(0x4D45_434F);
    let mut fails = Vec::new();
    for run in 0..3000 {
        // The scratch tables hold `parts * 6` channels twice; the shipped art
        // clips carry up to about twenty parts.
        let parts = 1 + rng.below(24) as usize;
        let frames = 1 + rng.below(40) as usize;
        let src = gen_stream(&mut rng, parts, frames);
        let port = me_archive::decode_channel_delta(&src).expect("generated stream decodes");
        cpu.mem.load(SRC, &src);
        cpu.mem.load(DST, &vec![0xEE; port.len() + 16]);
        assert_eq!(cpu.call(CODEC, &[DST, SRC]), Stop::Returned);
        let retail = cpu.mem.read(DST, port.len());
        let len = cpu.regs.r[V0] as usize;
        if (retail != port || len != port.len()) && fails.len() < 6 {
            let at = retail.iter().zip(&port).position(|(a, b)| a != b);
            fails.push(format!(
                "run {run} parts {parts} frames {frames}: first diff {at:?}, retail length {len} \
                 port {}",
                port.len()
            ));
        }
    }
    assert!(fails.is_empty(), "{}", fails.join("\n"));
}

/// The reader's instruction count, which the battle frame clock prices an art
/// commit's decode at (`frame_clock::ME_DECODE_STEPS_PER_PART_FRAME`): every
/// entry of the `readef.DAT` archives within `4%` of the per-part-frame law.
#[test]
fn the_archive_reader_costs_its_part_frames() {
    not_a_differential!(
        "measures the reader's instruction count; the decode itself is compared above"
    );
    use legaia_engine_battle_loop::frame_clock::ME_DECODE_STEPS_PER_PART_FRAME as PER;
    let (Some(mut cpu), Some(d)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let bytes = d.read_entry(894).expect("readef");
    let mut entries = 0;
    for slot in bytes.chunks(SLOT) {
        let Ok(arc) = me_archive::parse(slot) else {
            continue;
        };
        cpu.mem.load(SRC, slot);
        for n in 0..arc.len() {
            let Ok(port) = arc.entry(n) else { continue };
            assert_eq!(cpu.call(READ, &[SRC, DST, n as u32]), Stop::Returned);
            let part_frames = u64::from(port[0]) * u64::from(port[1]);
            let law = part_frames * u64::from(PER);
            let off = cpu.steps.abs_diff(law);
            assert!(
                off * 25 <= law,
                "entry {n}: {} steps against {law}",
                cpu.steps
            );
            entries += 1;
        }
    }
    assert!(entries > 50, "{entries}");
}

/// The reader's instruction count off the codec's walk
/// (`me_archive::reader_steps`), which an art commit's decode is priced
/// from: every compressed `readef.DAT` entry within `0.2%` of the
/// interpreter's own count.
#[test]
fn the_archive_reader_costs_its_selector_arms() {
    not_a_differential!(
        "measures the reader's instruction count; the decode itself is compared above"
    );
    let (Some(mut cpu), Some(d)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let bytes = d.read_entry(894).expect("readef");
    let mut entries = 0;
    for slot in bytes.chunks(SLOT) {
        let Ok(arc) = me_archive::parse(slot) else {
            continue;
        };
        cpu.mem.load(SRC, slot);
        for n in 0..arc.len() {
            let Some(model) = arc.entry_reader_steps(n) else {
                continue;
            };
            assert_eq!(cpu.call(READ, &[SRC, DST, n as u32]), Stop::Returned);
            let off = cpu.steps.abs_diff(u64::from(model));
            assert!(
                off * 500 <= cpu.steps,
                "entry {n}: model {model} steps against {}",
                cpu.steps
            );
            entries += 1;
        }
    }
    assert!(entries > 50, "{entries}");
}

/// The reader's cycles on PCSX-Redux's scale (two an instruction and one a
/// data access, the interpreter's clock), which the battle frame clock prices
/// an art commit's decode at (`frame_clock::ME_DECODE_CYCLES_PER_STEP_MILLI`):
/// every `readef.DAT` entry within `0.5%` of the rate.
#[test]
fn the_archive_reader_costs_its_cycles() {
    not_a_differential!("measures the reader's cycles; the decode itself is compared above");
    use legaia_engine_battle_loop::frame_clock::ME_DECODE_CYCLES_PER_STEP_MILLI as RATE;
    let (Some(mut cpu), Some(d)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let bytes = d.read_entry(894).expect("readef");
    let mut entries = 0;
    for slot in bytes.chunks(SLOT) {
        let Ok(arc) = me_archive::parse(slot) else {
            continue;
        };
        cpu.mem.load(SRC, slot);
        for n in 0..arc.len() {
            let start = cpu.mem.clock;
            assert_eq!(cpu.call(READ, &[SRC, DST, n as u32]), Stop::Returned);
            let cycles = cpu.mem.clock - start;
            let model = cpu.steps * RATE / 1000;
            assert!(
                cycles.abs_diff(model) * 200 <= cycles,
                "entry {n}: {cycles} cycles over {} instructions against {model}",
                cpu.steps
            );
            entries += 1;
        }
    }
    assert!(entries > 50, "{entries}");
}

/// The reader's cycles on a console's scale
/// (`psx_retail_exec::console_clock`): out of the instruction cache, with
/// its codec's data on the scratchpad, the reader issues about one
/// instruction a cycle, and its main-RAM loads and cold line fills are the
/// rest.
#[test]
fn the_archive_reader_costs_its_console_cycles() {
    not_a_differential!("measures the reader's cycles; the decode itself is compared above");
    let (Some(mut cpu), Some(d)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    cpu.console_clock = Some(Box::default());
    let bytes = d.read_entry(894).expect("readef");
    let (mut lo, mut hi, mut entries) = (f64::MAX, 0f64, 0);
    for slot in bytes.chunks(SLOT) {
        let Ok(arc) = me_archive::parse(slot) else {
            continue;
        };
        cpu.mem.load(SRC, slot);
        for n in 0..arc.len() {
            let c = cpu.console_clock.as_mut().unwrap();
            c.flush();
            let start = c.cycles;
            assert_eq!(cpu.call(READ, &[SRC, DST, n as u32]), Stop::Returned);
            let c = cpu.console_clock.as_ref().unwrap();
            let cycles = c.cycles - start;
            let cpi = cycles as f64 / cpu.steps as f64;
            lo = lo.min(cpi);
            hi = hi.max(cpi);
            entries += 1;
        }
    }
    eprintln!("console cpi {lo:.3}..{hi:.3} over {entries}");
    assert!(entries > 50, "{entries}");
    assert!(lo > 1.14 && hi < 1.20, "console cpi {lo:.3}..{hi:.3}");
}
