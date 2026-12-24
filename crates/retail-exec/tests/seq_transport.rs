//! libsnd's transport calls against the port's `Sequencer`, both stood on one
//! score, one position in it and one voice file: the replay `FUN_800628F0`
//! (mode `1`) against `Sequencer::replay`, the stop `FUN_800641EC` under the
//! game's source stop `FUN_800266E0` against `Sequencer::restart`, and the
//! all-voice reset `FUN_80064BD0` against the sink's `close_ramped_down`.
//!
//! A score position is retail's byte cursor on the event's status byte and
//! the port's event index; the pending wait (`+0x90`) is in tenths of a tick
//! on both sides, and the tempo (`+0x94`) is the port's in whole BPM.

use crate::common::{Rng, diff_offsets, scus_cpu};
use crate::libsnd_voices::{
    SLOT, VOICES, dirty, gen_chans, gen_file, retail_vol, seat, seat_bank, sequencer,
    sounds_as_retail,
};
use legaia_engine_audio::seq_calc::tempo_set_budget;
use legaia_engine_audio::sequencer::Sequencer;
use legaia_engine_audio::vab_bind::VabBank;
use legaia_engine_audio::{AudioSink, PumpClock, Spu, TestAudioSink};
use psx_retail_exec::{Cpu, Stop};
use psx_seq::Seq;

const REPLAY: u32 = 0x8006_28F0;
const STOP: u32 = 0x8006_41EC;
const SOURCE_STOP: u32 = 0x8002_66E0;
const RESET_VOICES: u32 = 0x8006_4BD0;
const SEQ_VOL: u32 = 0x8006_7E9C;

const SEQ_RECORD: u32 = 0x8012_0000;
const RECORD_LEN: usize = 0xB0;
const STREAM: u32 = 0x8015_0000;
const SOURCE: u32 = 0x8014_0000;
/// The source calls are skipped while this word is up.
const DUAL_MODE: u32 = 0x8007_B868;
const KOFF_ACC: u32 = 0x801C_E248;
const VOICE_COUNT: u32 = 0x801C_E344;
const VOICE_RECORDS: u32 = 0x801C_DB50;
const VOICE_STRIDE: u32 = 0x36;
/// libspu's register base word, pointed at RAM.
const SPU_BASE_WORD: u32 = 0x8007_AF40;
const MIRROR: u32 = 0x8000_8000;
const SPU_BUSY_WORD: u32 = 0x8007_AF38;

const PPQN: i16 = 480;
/// Whole-BPM tempos, so that a BPM names one microsecond count.
const BPMS: [u32; 6] = [60, 75, 100, 120, 150, 240];

fn us(bpm: u32) -> u32 {
    60_000_000 / bpm
}

/// A score of note events with one-byte deltas: its bytes' deltas and the
/// header's tempo.
struct Score {
    deltas: Vec<u8>,
    header_bpm: u32,
    seq: Seq,
}

impl Score {
    fn random(rng: &mut Rng) -> Self {
        let deltas: Vec<u8> = (0..2 + rng.below(12))
            .map(|_| rng.below(0x80) as u8)
            .collect();
        let header_bpm = BPMS[rng.below(6) as usize];
        let mut b = Vec::new();
        b.extend_from_slice(&psx_seq::SEQ_MAGIC);
        b.extend_from_slice(&[0x00, 0x01]);
        b.extend_from_slice(&PPQN.to_be_bytes());
        b.extend_from_slice(&us(header_bpm).to_be_bytes()[1..]);
        b.extend_from_slice(&[0x04, 0x02]);
        for d in &deltas {
            b.extend_from_slice(&[*d, 0x90, 60, 0x40]);
        }
        b.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);
        Self {
            deltas,
            header_bpm,
            seq: Seq::parse(&b).expect("synthetic SEQ"),
        }
    }

    /// Retail's cursor for the port's event `i`: its status byte.
    fn cursor(&self, i: usize) -> u32 {
        STREAM + 1 + 4 * i as u32
    }

    fn first_wait(&self) -> i64 {
        i64::from(self.deltas[0]) * 10
    }
}

/// Where a run stands both sides.
struct Stand {
    at: usize,
    wait: i64,
    bpm: u32,
}

/// Seat the record on `score`, playing at `stand`, over random bytes; and the
/// port's sequencer on the same.
fn seat_score(cpu: &mut Cpu, rng: &mut Rng, score: &Score, seq: &mut Sequencer) -> Stand {
    let stand = Stand {
        at: rng.below(score.deltas.len() as u32) as usize,
        wait: i64::from(rng.below(1200)),
        bpm: BPMS[rng.below(6) as usize],
    };
    let budget = tempo_set_budget(PPQN, score.header_bpm, 60).1;
    let r = SEQ_RECORD;
    for o in [0x00, 0x08, 0x0C] {
        cpu.mem.wr32(r + o, score.cursor(stand.at));
    }
    cpu.mem.wr32(r + 0x04, score.cursor(0));
    for o in [0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B] {
        cpu.mem.wr8(r + o, rng.next() as u8);
    }
    for o in [0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21] {
        cpu.mem.wr8(r + o, rng.next() as u8);
    }
    cpu.mem.wr16(r + 0x54, rng.below(200) as u16);
    cpu.mem.wr16(r + 0x56, budget as u16);
    cpu.mem.wr32(r + 0x84, score.first_wait() as u32);
    cpu.mem.wr32(r + 0x88, rng.below(10_000));
    cpu.mem.wr32(r + 0x8C, score.header_bpm);
    cpu.mem.wr32(r + 0x90, stand.wait as u32);
    cpu.mem.wr32(r + 0x94, stand.bpm);
    seq.rewind_to(stand.at, &mut Spu::new());
    seq.set_pump_clock(PumpClock::at(stand.wait, us(stand.bpm)));
    stand
}

fn on_score(cpu: &mut Cpu, score: &Score, bank: &VabBank, level: u8) -> Sequencer {
    // The shared seat writes the level into the record; the score is ours.
    let _ = sequencer(cpu, bank, level);
    let mut seq = Sequencer::new(score.seq.clone(), bank.clone());
    seq.set_master_vol(level);
    seq
}

#[test]
fn the_replay_moves_the_cursor_and_nothing_else_as_retail_does() {
    differential!(scus(REPLAY));
    let Some(mut cpu) = scus_cpu() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let mut rng = Rng(0x5245_504C);
    let (mut ran_out, mut sounding) = (0, 0u32);
    for run in 0..3_000 {
        let bank = seat_bank(&mut cpu, &mut rng);
        let score = Score::random(&mut rng);
        let level = rng.below(0x80) as u8;
        let mut seq = on_score(&mut cpu, &score, &bank, level);
        let stand = seat_score(&mut cpu, &mut rng, &score, &mut seq);
        let mut flags = rng.next() & 0x7FF & !0x200;
        // A score that ran out: its stop arm left the wait at the budget.
        let finished = rng.below(4) == 0;
        if finished {
            seq.stop(&mut Spu::new());
            flags |= 0x200;
            let budget = tempo_set_budget(PPQN, stand.bpm, 60).1;
            cpu.mem.wr32(SEQ_RECORD + 0x90, budget as u32);
            ran_out += 1;
        }
        cpu.mem.wr32(SEQ_RECORD + 0x98, flags);
        let mut spu = Spu::new();
        let file = gen_file(&mut rng);
        let chans = gen_chans(&mut rng);
        seat(&mut cpu, &spu, &mut seq, &file, &chans);
        // Every note stands at the sequence's level, as play leaves it.
        let lv = u32::from(level);
        let handle = u32::from(SLOT);
        assert_eq!(cpu.call(SEQ_VOL, &[handle, lv, lv, 0]), Stop::Returned);
        seq.apply_master_vol(&mut spu, level);
        let owned = dirty(&mut cpu, 3);
        let voices: Vec<_> = (0..VOICES).map(|v| retail_vol(&mut cpu, v)).collect();
        let voice_file = cpu.mem.read(VOICE_RECORDS, VOICES * VOICE_STRIDE as usize);
        let seed = cpu.mem.read(SEQ_RECORD, RECORD_LEN);

        assert_eq!(cpu.call(REPLAY, &[handle, 0, 1, 1]), Stop::Returned);
        seq.replay();

        let retail = cpu.mem.read(SEQ_RECORD, RECORD_LEN);
        let mut port = seed.clone();
        let mut w = |o: usize, v: u32| port[o..o + 4].copy_from_slice(&v.to_le_bytes());
        let cursor = score.cursor(seq.next_event());
        for o in [0x00, 0x08, 0x0C] {
            w(o, cursor);
        }
        w(0x90, seq.pump_wait().expect("a wait stands") as u32);
        w(0x94, seq.bpm().round() as u32);
        // The finished bit is the port's; the play and stop bits are libsnd's
        // own, with its repeat target, count and playing byte.
        let done = if seq.is_finished() { 0x200 } else { 0 };
        w(0x98, (flags & !0x204) | done | 1);
        (port[0x14], port[0x20], port[0x21]) = (1, 1, 0);
        assert!(
            retail == port,
            "run {run} at {} finished {finished}: {:?}",
            stand.at,
            diff_offsets(&retail, &port)
        );
        for ch in 0..4 {
            assert_eq!(seq.channel_record(ch), chans[usize::from(ch)], "run {run}");
        }

        // Nothing is keyed off, and a sounding note keeps the level it had.
        assert_eq!(cpu.mem.rd32(KOFF_ACC), 0, "run {run}");
        assert_eq!(
            voice_file,
            cpu.mem.read(VOICE_RECORDS, VOICES * VOICE_STRIDE as usize),
            "run {run}"
        );
        for v in 0..VOICES {
            let now = retail_vol(&mut cpu, v);
            assert_eq!(now, voices[v], "run {run} voice {v}");
            if owned & 1 << v != 0 {
                let p = (spu.voices[v].vol_left, spu.voices[v].vol_right);
                assert!(
                    sounds_as_retail(now, p, false),
                    "run {run} voice {v}: {now:?} {p:?}"
                );
                sounding += 1;
            }
        }
    }
    assert!(ran_out > 500 && sounding > 10_000, "{ran_out} {sounding}");
}

#[test]
fn the_stop_puts_the_record_back_to_its_start_as_retail_does() {
    differential!(scus(SOURCE_STOP), scus(STOP));
    let Some(mut cpu) = scus_cpu() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    cpu.watched.insert(STOP);
    cpu.mem.wr32(SPU_BASE_WORD, MIRROR);
    cpu.mem.wr32(SPU_BUSY_WORD, 0);
    cpu.mem.wr32(DUAL_MODE, 0);
    let mut rng = Rng(0x5354_4F50);
    let (mut silenced, mut keyed_off) = (0u32, 0u32);
    for run in 0..3_000 {
        let bank = seat_bank(&mut cpu, &mut rng);
        let score = Score::random(&mut rng);
        let mut seq = on_score(&mut cpu, &score, &bank, 0x6B);
        seat_score(&mut cpu, &mut rng, &score, &mut seq);
        let mut spu = Spu::new();
        for v in &mut spu.voices {
            (v.vol_left, v.vol_right) = (0x1234, 0x2345);
        }
        let file = gen_file(&mut rng);
        let chans = gen_chans(&mut rng);
        seat(&mut cpu, &spu, &mut seq, &file, &chans);
        cpu.mem.wr32(SEQ_RECORD + 0x98, 1);
        // An attached source on the slot, at a level.
        cpu.mem.load(SOURCE, &[0u8; 0x10]);
        cpu.mem.wr16(SOURCE + 6, 0xD7);
        cpu.mem.wr16(SOURCE + 8, 1);
        cpu.mem.wr16(SOURCE + 10, SLOT);

        assert_eq!(cpu.call(SOURCE_STOP, &[SOURCE]), Stop::Returned);
        seq.restart(&mut spu);

        // The record: the cursor, the wait, the tempo and the channels. The
        // port's wait is unread until its next pump, which takes the delta of
        // the event the cursor stands on.
        let r = SEQ_RECORD;
        let wait = seq
            .pump_wait()
            .unwrap_or(i64::from(score.deltas[seq.next_event()]) * 10);
        assert_eq!(
            (
                cpu.mem.rd32(r),
                cpu.mem.rd32(r + 8),
                cpu.mem.rd32(r + 0x90),
                cpu.mem.rd32(r + 0x94)
            ),
            (
                score.cursor(seq.next_event()),
                score.cursor(seq.next_event()),
                wait as u32,
                seq.bpm().round() as u32
            ),
            "run {run}"
        );
        assert_eq!(cpu.mem.rd32(r + 0x98) & 0x40F, 4, "run {run}");
        assert!(!seq.is_finished());
        for ch in 0..16u8 {
            let c = u32::from(ch);
            let retail = (
                cpu.mem.rd8(r + 0x37 + c),
                cpu.mem.rd16(r + 0x60 + c * 2) as u8,
                cpu.mem.rd8(r + 0x27 + c),
            );
            assert_eq!(retail, seq.channel_record(ch), "run {run} channel {ch}");
        }

        // The voices: every one the sequence owns at zero, its notes off.
        let retail_mask = dirty(&mut cpu, 3);
        let port_mask = (0..VOICES).fold(0u32, |m, v| {
            let voice = &spu.voices[v];
            m | u32::from((voice.vol_left, voice.vol_right) == (0, 0)) << v
        });
        assert_eq!(retail_mask, port_mask, "run {run}: the voices silenced");
        for v in (0..VOICES).filter(|v| retail_mask & 1 << v != 0) {
            assert_eq!(retail_vol(&mut cpu, v), (0, 0), "run {run} voice {v}");
        }
        let koff = cpu.mem.rd32(KOFF_ACC) & 0xFF_FFFF;
        let notes = file.iter().enumerate().fold(0u32, |m, (v, s)| {
            m | u32::from(s.ours() && s.rec.sounding && !s.rec.cue_owned) << v
        });
        assert_eq!(koff & notes, notes, "run {run}: the notes keyed off");
        assert_eq!(seq.active_notes(), 0, "run {run}");
        silenced += retail_mask.count_ones();
        keyed_off += notes.count_ones();
    }
    assert!(
        silenced > 10_000 && keyed_off > 4_000,
        "{silenced} {keyed_off}"
    );
}

#[test]
fn the_voice_reset_leaves_no_voice_and_no_tail_as_retail_does() {
    differential!(scus(RESET_VOICES));
    let Some(mut cpu) = scus_cpu() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    cpu.mem.wr32(SPU_BASE_WORD, MIRROR);
    cpu.mem.wr32(SPU_BUSY_WORD, 0);
    let mut rng = Rng(0x5245_5345);
    let mut sounding = 0u32;
    for run in 0..400 {
        let bank = seat_bank(&mut cpu, &mut rng);
        let score = Score::random(&mut rng);
        let mut seq = on_score(&mut cpu, &score, &bank, 0x6B);
        let sink = TestAudioSink::new(44_100);
        let file = gen_file(&mut rng);
        let chans = gen_chans(&mut rng);
        sink.with_spu(|spu| {
            // Cue voices and the score's alike sound when the reset comes.
            for v in 0..VOICES {
                let ram = &spu.ram;
                spu.voices[v].key_on(ram);
            }
            seat(&mut cpu, spu, &mut seq, &file, &chans);
            sounding += spu.voices.iter().filter(|v| !v.is_off()).count() as u32;
        });
        sink.attach_sequencer(seq);
        cpu.mem.load(MIRROR, &[0xA5u8; VOICES * 0x10]);
        assert_eq!(u32::from(cpu.mem.rd8(VOICE_COUNT)), VOICES as u32);

        assert_eq!(cpu.call(RESET_VOICES, &[]), Stop::Returned);
        sink.close_ramped_down();

        let koff = cpu.mem.rd32(KOFF_ACC);
        for v in 0..VOICES as u32 {
            // Off at once: no volume, and a key-off with the release rate `0`.
            let reg = MIRROR + v * 0x10;
            let silent = cpu.mem.rd32(reg) == 0;
            let released = koff & 1 << v != 0 && cpu.mem.rd16(reg + 0xA) & 0x3F == 0;
            // And nobody's: the next score's walks find no record of theirs.
            let owner = cpu.mem.rd16(VOICE_RECORDS + v * VOICE_STRIDE + 0x10);
            let off = sink.with_spu(|spu| spu.voices[v as usize].is_off());
            assert!(silent && released && off, "run {run} voice {v}");
            assert_eq!(owner, 0xFF, "run {run} voice {v}");
        }
        assert!(sink.sequencer_progress().is_none(), "run {run}");

        // The next score on the slot moves its level: no voice is its own.
        let handle = u32::from(SLOT);
        for v in 0..VOICES as u32 {
            cpu.mem.wr8(0x801C_E060 + v, 0);
        }
        assert_eq!(cpu.call(SEQ_VOL, &[handle, 5, 5, 0]), Stop::Returned);
        assert_eq!(dirty(&mut cpu, 3), 0, "run {run}");
        let levels = |sink: &TestAudioSink| {
            sink.with_spu(|spu| {
                spu.voices
                    .iter()
                    .map(|v| (v.vol_left, v.vol_right))
                    .collect::<Vec<_>>()
            })
        };
        let before = levels(&sink);
        // A first event far off, so that the flush moves the level alone.
        let mut quiet = Score::random(&mut rng);
        while quiet.deltas[0] < 0x40 {
            quiet = Score::random(&mut rng);
        }
        sink.attach_sequencer(Sequencer::new(quiet.seq, bank));
        sink.set_sequencer_master_vol(5);
        let _ = sink.render_video_frame();
        assert_eq!(before, levels(&sink), "run {run}: a tail was adopted");
    }
    assert!(sounding > 5_000, "{sounding}");
}
