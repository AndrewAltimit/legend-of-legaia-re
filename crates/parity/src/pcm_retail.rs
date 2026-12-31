//! The engine's mix against real retail PCM.
//!
//! [`crate::pcm_oracle`]'s "retail" window is the engine's own mixer seeded
//! from a snapshot, so it cannot see a defect in that mixer. This oracle's
//! retail side is the emulator's actual output: a WAV mednafen wrote while it
//! played on from a library state (`scripts/ci/audio-pcm.py`).
//!
//! The engine side starts the state's track and runs vsync by vsync until its
//! sequencer stands where the state's libsnd record stands: the event the read
//! cursor `+0x00` waits on, with the same `+0x90` tenths of a tick left. From
//! there the two windows play the same bars of the same score.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use legaia_engine_audio::note_trace::NoteTrace;
use legaia_engine_audio::spu::adsr::{AdsrConfig, Phase};
use legaia_engine_audio::spu::ram::SpuRam;
use legaia_engine_audio::spu::reverb::{RESAMPLE_IN_LEN, RESAMPLE_OUT_LEN};
use legaia_engine_audio::spu::voice::SPU_INTERNAL_RATE;
use legaia_engine_audio::spu::voice::{Voice, VoiceResume};
use legaia_engine_audio::{OfflineMixer, Spu};
use legaia_engine_scene_host::scene_host::BgmDirector;
use legaia_engine_scene_host::scene_host::SceneHost;
use psx_ram_image::ScenarioManifest;

use crate::audio_sweep::{RetailAudio, TrackBank};
use crate::audio_trace_oracle::TraceBgmDirector;
use crate::pcm_lag::{Energy, contenders};
use crate::retail_compare::enumerate_corpus;

/// libsnd's per-slot record pointer table (`_DAT_801CD2C0[16]`).
const SEQ_TABLE: u32 = 0x801C_D2C0;

/// mednafen's vsync in SPU samples: an NTSC frame, 263 lines of 3413 video clocks
/// at 53.693175 MHz (59.8261 Hz), against 44.1 kHz. The drift of a track's note
/// onsets against the emulator's output zeroes here. The port's own frame is a
/// flat 60 Hz.
pub const RETAIL_VSYNC_SAMPLES: f64 = 737.1365;

/// How many arrivals at a state's event `--pass 0` looks at. An hour of vsyncs
/// bounds it for a score whose event comes round less often than that.
pub const EXACT_PASS_SEARCH: u32 = 16;

#[derive(Debug, clap::Args)]
pub struct PcmRetailArgs {
    /// Scenario label of a mednafen library state.
    #[arg(long, default_value = "")]
    pub label: String,
    /// Resume this mednafen state's SPU sample for sample and render on with
    /// no sequencer at all: the SPU core against the emulator's, on a state
    /// whose game code writes no more voices. `--label` is ignored.
    #[arg(long)]
    pub resume_state: Option<PathBuf>,
    /// With `--resume-state`: a decoded XA channel (mono, as `legaia-extract`
    /// writes under `XA_WAV/`) the state's CD input is reading. It plays through
    /// the mix core at the cue gain beside the resumed SPU.
    #[arg(long, requires = "resume_state")]
    pub xa_wav: Option<PathBuf>,
    /// Where in that channel the state stands, source samples.
    #[arg(long, default_value_t = 0)]
    pub xa_start: usize,
    /// Stereo samples of the aligned window to render.
    #[arg(long, default_value_t = 44_100 * 45)]
    pub samples: usize,
    /// Where to write the aligned engine window (WAV).
    #[arg(long)]
    pub engine_wav: Option<PathBuf>,
    /// Write the render's split for `scripts/ci/audio-note-fit.py`: `PREFIX.stems`
    /// (every voice and the wet return, per sample), `PREFIX.notes` (the
    /// key-ons), `PREFIX.flush` (how many voices each flush staged).
    #[arg(long)]
    pub stems: Option<PathBuf>,
    /// Mix in the state's own cue voices, resumed from its SPU, on the track's
    /// lag: a state with a looping emitter holds it for the whole recording.
    #[arg(long, requires = "retail_wav")]
    pub cue_voices: bool,
    /// Mix in the engine's own cues from the state on, on the track's lag: a
    /// `play-window` capture child's `LEGAIA_DIAG_AUDIO_WAV` recording (the
    /// fight seeded into the state, its music bus silent), which carries what
    /// the engine's cast keys after the state's instant. With
    /// `--resume-state` (a silenced copy) it mixes onto the resumed SPU
    /// instead: the `cast_core` channel.
    #[arg(long, requires = "retail_wav")]
    pub cast_wav: Option<PathBuf>,
    /// Print the level and correlation second by second.
    #[arg(long)]
    pub per_second: bool,
    /// Vsyncs the cast's offset may reach past the state's frame step, tried
    /// as one more reach beside the others: a state the child seats inside a
    /// CD seek (`LEGAIA_SEAT_CAPTURE_SEEK_LEFT`) has its seek rounded up to a
    /// whole vsync and left on the poll's next pass, so its gate can stand a
    /// step and a vsync off the state's instant.
    #[arg(long, default_value_t = 0)]
    pub cast_reach_extra: u8,
    /// mednafen's recording of the same window: score the engine against it.
    #[arg(long)]
    pub retail_wav: Option<PathBuf>,
    /// Write the score here.
    #[arg(long)]
    pub json: Option<PathBuf>,
    /// Print the aligned position and the sounding voices.
    #[arg(long)]
    pub verbose: bool,
    /// Samples per retail vsync.
    #[arg(long, default_value_t = RETAIL_VSYNC_SAMPLES)]
    pub vsync_samples: f64,
    /// Use this state file instead of the library state `--label` names.
    #[arg(long)]
    pub state: Option<PathBuf>,
    /// Which time through the score to stop on. The tick stream's phase against
    /// the vsync differs pass by pass, so which vsync a note lands on does too.
    /// `0` stops where the state's wait matches to the tenth of a tick: the
    /// state's own phase, searched over [`EXACT_PASS_SEARCH`] passes.
    #[arg(long, default_value_t = 1)]
    pub pass: u32,
    /// Lose one sequencer calc this many vsyncs before the state's instant, as
    /// a calc entered under its own lock is lost (a vblank inside a cue's
    /// key-on): the score's clock stands a vsync while its voices sound on.
    /// Read against `--verbose`'s held-voice lags.
    #[arg(long)]
    pub lost_calc: Option<usize>,
    #[arg(long)]
    pub library: Option<PathBuf>,
    #[arg(long)]
    pub extracted_root: Option<PathBuf>,
    #[arg(long)]
    pub manifest: Option<PathBuf>,
}

/// Where a retail state's sequence stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetailSeqPosition {
    pub track: u16,
    pub seq_vol: u8,
    /// Index of the event the read cursor waits on.
    pub event: usize,
    /// `+0x90`, tenths of a tick left to wait.
    pub wait: i64,
    /// libsnd's monaural flag `_DAT_801CE330 == 1` (`SsSetMono`, the options
    /// screen's Sound row): every voice volume the key-on and the re-volume
    /// walk build is folded to the larger side (`0x800682B8..0x800682E8` in
    /// `FUN_80067E9C`). A state saved in Monaural is rendered that way.
    pub mono: bool,
    /// The flush's silent-history write index `_DAT_801CE204 & 0xF` at the
    /// state. libsnd steps it once a calc from boot, so the render stands its
    /// own run on the phase that puts it here at the state's instant
    /// ([`legaia_engine_audio::Sequencer::set_silent_ring_phase`]).
    pub silent_phase: u8,
}

/// The flush's silent-history write index (`_DAT_801CE204`).
pub const LIBSND_SILENT_RING_INDEX: u32 = 0x801C_E204;

/// libsnd's monaural flag (`SsSetMono`), read as a halfword against `1` by
/// the voice-volume chain (`lh v1,-0x1cd0(v1)` at `0x800682BC`).
pub const LIBSND_MONO: u32 = 0x801C_E330;

/// Read the playing sequence's position off a state's main RAM.
pub fn retail_position(ram: &[u8], bank: &TrackBank, entry: &[u8]) -> Result<RetailSeqPosition> {
    let audio = RetailAudio::from_ram(ram, bank, None);
    let slot = audio.music_slot().context("no open sequence")?;
    let track = slot.track.context("slot holds no known track")?;
    let at = |va: u32| (va & 0x1F_FFFF) as usize;
    let rd32 = |va: u32| {
        let i = at(va);
        ram.get(i..i + 4)
            .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let rec = rd32(SEQ_TABLE + u32::from(slot.slot) * 4);
    let start = rd32(rec + 4);
    let cursor = rd32(rec);
    let wait = i64::from(rd32(rec + 0x90) as i32);
    // `+0x04` holds a window of the score that the sweep matches against the
    // entry's bytes; the cursor counts from there.
    let start_off = at(start);
    let needle = ram
        .get(start_off..start_off + 24)
        .context("score start out of RAM")?;
    let split = legaia_engine_system::chunk_install::owned_bank_offsets(entry)
        .context("track entry does not split")?;
    let score = &entry[split.seq..];
    let base = score
        .windows(24)
        .position(|w| w == needle)
        .context("score start not in the track's entry")?;
    let off = base + (cursor.wrapping_sub(start)) as usize;
    let offsets = psx_seq::event_stream_offsets(score)?;
    let event = offsets
        .iter()
        .position(|&o| o == off)
        .with_context(|| format!("cursor +{off:#x} is on no event (base {base:#x})"))?;
    let mono = ram
        .get(at(LIBSND_MONO)..at(LIBSND_MONO) + 2)
        .is_some_and(|b| i16::from_le_bytes([b[0], b[1]]) == 1);
    Ok(RetailSeqPosition {
        track,
        seq_vol: slot.vol.0 as u8,
        event,
        wait,
        mono,
        silent_phase: (rd32(LIBSND_SILENT_RING_INDEX) & 0xF) as u8,
    })
}

/// The director playing `entry` from its top, at `pos`'s volume and output mode.
fn director_at_top(entry: &[u8], pos: &RetailSeqPosition) -> TraceBgmDirector {
    let mut d = TraceBgmDirector::new();
    d.master_vol = pos.seq_vol;
    d.start_owned_vab(pos.track, entry);
    d.spu_mut().mono = pos.mono;
    d
}

/// The vsyncs the score takes from its top to `pos`, on the pass of it `pass`
/// names (`0`: the first whose wait is the state's own). The sequencer alone
/// says it, so nothing is mixed on the way: a pass the score never comes to is
/// half an hour of it.
pub fn vsyncs_to_position(
    entry: &[u8],
    pos: &RetailSeqPosition,
    pass: u32,
    emitter: EmitterStaging,
) -> Result<usize> {
    let mut d = director_at_top(entry, pos);
    let exact = pass == 0;
    let mut left = if exact { EXACT_PASS_SEARCH } else { pass };
    let mut prev_next = 0;
    let budget = if exact { 60 * 3600 } else { 60 * 1800 };
    for stepped in 0..budget {
        let (next, wait) = d
            .sequencer()
            .map_or((0, None), |s| (s.next_event(), s.pump_wait()));
        if exact && next == pos.event && wait == Some(pos.wait) {
            return Ok(stepped);
        }
        // One vsync can fire past the event outright, and a later pass waits
        // it out with its own carry, so the wait need not recur exactly.
        if prev_next < pos.event && next >= pos.event {
            left = left.saturating_sub(1);
            if exact && left == 0 {
                break;
            }
        }
        if !exact && left == 0 && (next != pos.event || wait.is_some_and(|w| w <= pos.wait)) {
            return Ok(stepped);
        }
        prev_next = next;
        let spu: *mut Spu = d.spu_mut();
        if let Some(s) = d.sequencer_mut() {
            s.stage_external_voices(emitter.mask_on(stepped as u64));
            // SAFETY: the director's SPU and sequencer are disjoint fields.
            s.step_vsync(unsafe { &mut *spu });
        }
    }
    let seq = d.sequencer().map(|s| (s.next_event(), s.loop_count()));
    bail!("the sequencer never reached {pos:?}; it stands at {seq:?}");
}

/// Run `track` the `stepped` vsyncs to `pos` ([`vsyncs_to_position`]), then render
/// `samples` stereo samples, one vsync every `vsync_samples`. `seq_vols`, when
/// given, is the sequence volume of each rendered vsync ([`duck_schedule`]).
#[allow(clippy::too_many_arguments)]
pub fn render_aligned(
    entry: &[u8],
    pos: &RetailSeqPosition,
    samples: usize,
    vsync_samples: f64,
    stepped: usize,
    verbose: bool,
    stems: Option<&Path>,
    seq_vols: Option<&[u8]>,
    emitter: EmitterStaging,
    reseat: Option<(&psx_mednafen::SaveState, usize)>,
    state: Option<&psx_mednafen::SaveState>,
    lost_calc: Option<usize>,
) -> Result<Vec<i16>> {
    // The score's calcs since its top, for the emitter's frame phase.
    let calcs = std::cell::Cell::new(0u64);
    let step = |d: &mut TraceBgmDirector, carry: &mut f64, out: Option<&mut Vec<i16>>| {
        let spu: *mut Spu = d.spu_mut();
        if let Some(s) = d.sequencer_mut() {
            s.stage_external_voices(emitter.mask_on(calcs.get()));
            calcs.set(calcs.get() + 1);
            // SAFETY: the director's SPU and sequencer are disjoint fields.
            s.step_vsync(unsafe { &mut *spu });
        }
        *carry += vsync_samples;
        let n = carry.floor() as usize;
        *carry -= n as f64;
        let mut buf = vec![0i16; n * 2];
        d.spu_mut().render_into(&mut buf);
        if let Some(o) = out {
            o.extend_from_slice(&buf);
        }
    };
    // Run from a silent history phased to arrive where the state's stands:
    // which flush a silent voice is let go on, and so which voice a later note
    // takes, depends on it.
    let mut d = director_at_top(entry, pos);
    if let Some(s) = d.sequencer_mut() {
        s.set_silent_ring_phase(usize::from(pos.silent_phase) + 16 - stepped % 16);
    }
    let mut carry = 0.0;
    // The vsync each voice was last keyed on, for the verbose ages.
    let mut keyed = [(0u32, 0usize); psx_mednafen::spu::NUM_VOICES];
    for at in 0..stepped {
        if lost_calc == Some(stepped - at) {
            carry += vsync_samples;
            let n = carry.floor() as usize;
            carry -= n as f64;
            d.spu_mut().render_into(&mut vec![0i16; n * 2]);
        }
        step(&mut d, &mut carry, None);
        for (k, v) in keyed.iter_mut().zip(&d.spu().voices) {
            if v.key_on_count() != k.0 {
                *k = (v.key_on_count(), at);
            }
        }
    }
    if verbose && let Some(st) = state {
        for l in held_voice_lags(d.spu(), st)? {
            println!(
                "held v{} pitch {:x} start {:x} {:?}: keyed {} vsyncs back, retail v{} {} samples",
                l.voice,
                l.pitch,
                l.start,
                l.phase,
                stepped - keyed[l.voice].1,
                l.retail,
                l.lag
                    .map_or("over two vsyncs off".into(), |n| format!("{n:+}")),
            );
        }
    }
    if let Some((st, ahead)) = reseat {
        let n = reseat_sounding_voices(d.spu_mut(), st, ahead)?;
        if verbose {
            println!("reseated {n} sounding voices from the state");
        }
    }
    if verbose {
        let at = d.sequencer().map(|s| (s.next_event(), s.pump_wait()));
        println!("engine stands at {at:?}");
        for (i, v) in d.spu().voices.iter().enumerate() {
            if !v.is_off() {
                println!(
                    "engine v{i}: {:?} env {:x} ctl {:04x}{:04x} pitch {:x} start {:x} vol {} {} rev {} block {:x}",
                    v.adsr.phase,
                    v.adsr.level,
                    v.adsr_cfg.raw.1,
                    v.adsr_cfg.raw.0,
                    v.pitch,
                    v.start_addr,
                    v.vol_left,
                    v.vol_right,
                    v.reverb_send,
                    v.block_addr()
                );
            }
        }
    }
    let mut out = Vec::with_capacity(samples * 2 + 4096);
    if let Some(prefix) = stems {
        render_stems(
            &mut d,
            &mut carry,
            vsync_samples,
            samples,
            &mut out,
            prefix,
            emitter,
            calcs.get(),
        )?;
    }
    let mut vsync = 0usize;
    while out.len() < samples * 2 {
        // The sequence volume of this vsync of the window, when the caller
        // hands a schedule: the duck a cast ramps the score under.
        if let Some(v) = seq_vols.and_then(|v| v.get(vsync).or(v.last()))
            && let Some(s) = d.sequencer_mut()
        {
            s.set_master_vol(*v);
        }
        step(&mut d, &mut carry, Some(&mut out));
        vsync += 1;
    }
    out.truncate(samples * 2);
    Ok(out)
}

/// Whether the applied level at tick `k` belongs to a rest and not to a ramp,
/// which holds each of its values for one game frame: it runs to the end, or
/// for longer than any battle frame lasts.
fn rests_at(levels: &[u8], k: usize) -> bool {
    const LONGEST_FRAME: usize = 12;
    let v = levels[k];
    let from = levels[..k]
        .iter()
        .rposition(|&l| l != v)
        .map_or(0, |p| p + 1);
    levels[k..]
        .iter()
        .position(|&l| l != v)
        .is_none_or(|n| k + n - from > LONGEST_FRAME)
}

/// The sequence volume a cast's score plays at, one entry per output vsync of
/// the track render. `levels` is the engine child's applied audio level per tick
/// (`<cast>.duck`); `start` is the state's own level `_DAT_8007B910`, which the
/// child's seed does not carry (a state taken mid-ramp, `zenoir_summon_mid_cast`
/// at `192`, seeds at `215`). The level walks from `start` a vsync at a time
/// (one unit down, two up, the ramping arms' rates) toward where the engine's
/// level is heading - the next value it rests on ([`rests_at`]) - and plays
/// halved, as every level-to-volume site halves it. Vsync `k` of the render
/// stands on recording sample `k * vsync - lag`.
pub fn duck_schedule(levels: &[u8], start: u8, lag: i64, vsync_samples: f64) -> Vec<u8> {
    if levels.is_empty() {
        return Vec::new();
    }
    // Where the engine's level next rests, tick by tick.
    let mut target = levels.to_vec();
    for k in (0..levels.len().saturating_sub(1)).rev() {
        if !rests_at(levels, k) {
            target[k] = target[k + 1];
        }
    }
    let mut level = start;
    let walked: Vec<u8> = target
        .iter()
        .map(|&t| {
            let at = level;
            level = if level < t {
                level.saturating_add(2).min(t)
            } else {
                level.saturating_sub(1).max(t)
            };
            at
        })
        .collect();
    let shift = (-lag as f64 / vsync_samples).round() as i64;
    (0..walked.len())
        .map(|k| {
            let at = (k as i64 + shift).clamp(0, walked.len() as i64 - 1) as usize;
            walked[at] >> 1
        })
        .collect()
}

/// The volume writes a state's positional emitters put into the score's
/// flushes: their voices (`mask`), re-volumed once a game frame
/// (`FUN_800657D0` from the part tick, raising each voice's flag), so on one
/// calc in `frame_step`. The score and the emitter both start from the main
/// loop's tick, so the flush that carries the writes is the one of every
/// `frame_step`-th calc counted from the score's first: over five Rim Elm
/// recordings under the river, that phase reads `0.997..0.998` and the other
/// `0.96..0.97`.
#[derive(Debug, Clone, Copy, Default)]
pub struct EmitterStaging {
    pub mask: u32,
    pub frame_step: u8,
}

impl EmitterStaging {
    /// The voices of every emitter part (`+0x5A == 5` on the part tick
    /// `0x80021DF4`) on the state's actor lists, its frame step the pacer's
    /// `0x1F800393`.
    pub fn from_state(st: &psx_mednafen::SaveState) -> Result<Self> {
        let ram = st.main_ram()?;
        let at = |va: u32| (va & 0x1F_FFFF) as usize;
        let rd16 = |va: u32| {
            ram.get(at(va)..at(va) + 2)
                .map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
        };
        let rd32 = |va: u32| {
            ram.get(at(va)..at(va) + 4)
                .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        };
        let mut mask = 0u32;
        for head in (0x8007_C34C..0x8007_C370).step_by(4) {
            let mut node = rd32(head);
            for _ in 0..256 {
                if !(0x8000_0000..0x8020_0000).contains(&node) {
                    break;
                }
                if rd32(node + 0xC) == EMITTER_PART_TICK && rd16(node + 0x5A) == 5 {
                    let cue = rd32(node + 0xAC) as i32;
                    // The descriptor's `+3 & 0x1F` voice count, from the static
                    // table below `0x200` and the runtime bank above it.
                    let row = if cue < 0x200 {
                        0x8006_F198 + cue as u32 * 8
                    } else {
                        let base = rd32(0x8007_B8D0);
                        let n = i32::from(rd16(base + 2) as i16);
                        base.wrapping_add((n / 2 * 2) as u32)
                            .wrapping_add((cue as u32 - 0x200) * 8)
                    };
                    let span = i32::from(ram.get(at(row + 3)).copied().unwrap_or(0) & 0x1F).max(1);
                    let first = i32::from(rd16(node + 0xB0) as i16);
                    // Keyed: the part's key-on latch `+0xB4`.
                    if rd32(node + 0xB4) != 0 {
                        for v in (first..first + span).filter(|v| (0..24).contains(v)) {
                            mask |= 1 << v;
                        }
                    }
                }
                node = rd32(node);
            }
        }
        let frame_step = st
            .scratch_ram()
            .ok()
            .and_then(|s| s.get(0x393).copied())
            .unwrap_or(1)
            .max(1);
        Ok(Self { mask, frame_step })
    }

    /// The mask on the score's `calc`-th calc (from `0`).
    pub fn mask_on(&self, calc: u64) -> u32 {
        if calc.is_multiple_of(u64::from(self.frame_step.max(1))) {
            self.mask
        } else {
            0
        }
    }
}

/// The part tick an emitter rides (`FUN_80021DF4`).
const EMITTER_PART_TICK: u32 = 0x8002_1DF4;

/// [`render_aligned`]'s window with the mix's parts kept apart: one tick of
/// [`Spu`] spelled out, its voices and its wet return written beside the sum.
/// The key-ons and the flushes' staged voices go beside them.
#[allow(clippy::too_many_arguments)]
fn render_stems(
    d: &mut TraceBgmDirector,
    carry: &mut f64,
    vsync_samples: f64,
    samples: usize,
    out: &mut Vec<i16>,
    prefix: &Path,
    emitter: EmitterStaging,
    mut calc: u64,
) -> Result<()> {
    let with = |ext: &str| prefix.with_extension(ext);
    let mut stems = Vec::with_capacity(samples * 100);
    let mut flushes = String::new();
    d.spu_mut().note_trace = Some(NoteTrace::new());
    while out.len() < samples * 2 {
        let at = (out.len() / 2) as u64;
        let spu: *mut Spu = d.spu_mut();
        if let Some(s) = d.sequencer_mut() {
            // SAFETY: the director's SPU and sequencer are disjoint fields.
            let spu = unsafe { &mut *spu };
            if let Some(t) = spu.note_trace.as_mut() {
                t.sample = at;
            }
            s.stage_external_voices(emitter.mask_on(calc));
            calc += 1;
            s.step_vsync(spu);
            flushes.push_str(&format!("{at} {}\n", s.last_flush_staged()));
        }
        *carry += vsync_samples;
        let n = carry.floor() as usize;
        *carry -= n as f64;
        let spu = d.spu_mut();
        for _ in 0..n {
            let (mut acc, mut send) = ([0i64; 2], [0i64; 2]);
            let Spu {
                voices,
                ram,
                reverb,
                ..
            } = spu;
            for v in voices.iter_mut() {
                let (l, r) = v.tick(ram);
                for (i, x) in [l, r].into_iter().enumerate() {
                    acc[i] += i64::from(x);
                    if v.reverb_send {
                        send[i] += i64::from(x);
                    }
                    stems.push(x.clamp(-32768, 32767) as i16);
                }
            }
            let narrow = |x: i64| x.clamp(-32768, 32767) as i16;
            let (wl, wr) = reverb.tick(narrow(send[0]), narrow(send[1]));
            stems.extend([wl, wr]);
            for (x, gain, wet) in [
                (acc[0], spu.master_left, wl),
                (acc[1], spu.master_right, wr),
            ] {
                out.push(narrow(((x + i64::from(wet)) * i64::from(gain)) >> 14));
            }
        }
    }
    let trace = d.spu_mut().note_trace.take().unwrap_or_default();
    std::fs::write(with("notes"), trace.to_jsonl("{}"))?;
    std::fs::write(with("flush"), flushes)?;
    stems.truncate(samples * 50);
    let bytes: Vec<u8> = stems.iter().flat_map(|x| x.to_le_bytes()).collect();
    std::fs::write(with("stems"), bytes)?;
    Ok(())
}

/// A CD-XA channel alone through the output's own mix core, as a one-shot cue
/// plays: the stream's rate converter, the cue gain.
fn render_xa(xa: &Path, start: usize, samples: usize) -> Result<Vec<i16>> {
    let bytes = std::fs::read(xa).with_context(|| format!("read {}", xa.display()))?;
    let rate = u32::from_le_bytes(bytes.get(24..28).context("short WAV")?.try_into()?);
    let source = read_wav(xa)?;
    let mut mix = OfflineMixer::new(SPU_INTERNAL_RATE);
    mix.play_xa_shout(
        source,
        rate,
        psx_xa::Channels::Mono,
        legaia_engine_session::audio_director::XA_CUE_GAIN,
        0,
    );
    // Stood at `start` rather than cut there, so the converter bursts on the
    // phase the clip's head sets (`xa_resample::FIRST_BURST_PUSHES`).
    mix.seat_xa_seconds((start as f64 + 0.5) / f64::from(rate.max(1)));
    let mut pcm = vec![0i16; samples * 2];
    for f in pcm.as_chunks_mut::<2>().0 {
        let (l, r) = mix.next_frame();
        *f = [l, r];
    }
    Ok(pcm)
}

/// How far the CD input lies from the XA channel. `retail` is a silenced state's
/// recording; the resumed SPU, which fits that recording to `-44` dB on a state
/// with no CD input, takes the voices out, and what is left is the CD input
/// (and any cue the game keys in the window, so the window is the caller's to pick).
fn score_xa(
    state: &psx_mednafen::SaveState,
    retail: &[i16],
    xa: &Path,
    start: usize,
    samples: usize,
) -> Result<PcmScore> {
    let mut core = vec![0i16; samples * 2];
    spu_resumed_from_retail(state)?.render_into(&mut core);
    let cd: Vec<f64> = retail
        .as_chunks::<2>()
        .0
        .iter()
        .zip(core.as_chunks::<2>().0)
        .map(|(r, c)| {
            (f64::from(r[0]) + f64::from(r[1])) * 0.5 / MEDNAFEN_RECORD_GAIN
                - (f64::from(c[0]) + f64::from(c[1])) * 0.5
        })
        .collect();
    let ours: Vec<f64> = render_xa(xa, start, samples)?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|s| (f64::from(s[0]) + f64::from(s[1])) * 0.5)
        .collect();
    let (mut corrs, mut residuals, mut lags) = (Vec::new(), Vec::new(), Vec::new());
    let (mut re, mut ee) = (0.0, 0.0);
    for at in (XA_WINDOW..cd.len().saturating_sub(XA_WINDOW)).step_by(XA_WINDOW) {
        let a = &cd[at..at + XA_WINDOW];
        let energy: f64 = a.iter().map(|x| x * x).sum();
        let mut best: Option<(f64, i64, f64)> = None;
        for lag in -XA_LAG..=XA_LAG {
            let Some(b) =
                ours.get((at as i64 + lag) as usize..(at as i64 + lag) as usize + XA_WINDOW)
            else {
                continue;
            };
            let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
            let eb: f64 = b.iter().map(|y| y * y).sum();
            let c = dot / (energy * eb + 1e-9).sqrt();
            if best.is_none_or(|(k, ..)| c > k) {
                best = Some((c, lag, eb));
            }
        }
        let Some((c, lag, eb)) = best else { continue };
        let b = &ours[(at as i64 + lag) as usize..][..XA_WINDOW];
        let resid: f64 = a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum();
        corrs.push(c);
        residuals.push(10.0 * (resid / energy + 1e-9).log10());
        lags.push(lag);
        re += energy;
        ee += eb;
    }
    if corrs.is_empty() {
        bail!("the window holds no XA");
    }
    let windows = corrs.len();
    let pick = |v: &mut Vec<f64>, q: f64| {
        v.sort_by(f64::total_cmp);
        v[((v.len() - 1) as f64 * q) as usize]
    };
    lags.sort_unstable();
    Ok(PcmScore {
        corr_p10: pick(&mut corrs, 0.1),
        corr_median: pick(&mut corrs, 0.5),
        level_db: 10.0 * (re / ee.max(1.0)).log10(),
        residual_db: pick(&mut residuals, 0.5),
        lag: lags[lags.len() / 2],
        windows,
    })
}

/// An engine [`Spu`] standing exactly where a mednafen state's SPU stands.
pub fn spu_resumed_from_retail(st: &psx_mednafen::SaveState) -> Result<Spu> {
    let psx = psx_mednafen::PsxSpu::new(st);
    let ram = psx.spu_ram_bytes().context("state carries no SPU RAM")?;
    let mut spu = crate::pcm_oracle::engine_spu_from_retail(&psx).context("seed")?;
    let halfword = |a: u32| {
        let i = (a as usize & 0x3_FFFF) * 2;
        u16::from_le_bytes([ram[i], ram[i + 1]])
    };
    let ram_copy: SpuRam = spu.ram.clone();
    for i in 0..psx_mednafen::spu::NUM_VOICES {
        let (Some(v), Some(d)) = (psx.voice_state(i), psx.voice_decoder(i)) else {
            continue;
        };
        let voice = &mut spu.voices[i];
        let level = v.adsr_env_level.unwrap_or(0);
        voice.adsr_cfg = AdsrConfig::from_words(
            v.adsr_control.unwrap_or(0) as u16,
            (v.adsr_control.unwrap_or(0) >> 16) as u16,
        );
        voice.adsr.level = level;
        voice.adsr.phase = match v.adsr_phase {
            _ if level == 0 => Phase::Off,
            Some(0) => Phase::Attack,
            Some(1) => Phase::Decay,
            Some(2) => Phase::Sustain,
            _ => Phase::Release,
        };
        if level == 0 {
            continue;
        }
        let ring = |back: u32| d.buffer[(d.write_pos.wrapping_sub(back) & 31) as usize];
        let cur = v.cur_addr.unwrap_or(0);
        // Samples of the block in hand already in the ring: a just-finished
        // block is 28 with the cursor on the next block's header.
        let (block, decoded) = if cur & 7 == 0 {
            (cur.wrapping_sub(8) & 0x3_FFF8, 28)
        } else {
            (cur & 0x3_FFF8, ((cur & 7) - 1) * 4)
        };
        // The newest tap sits `avail - 4` samples behind the newest decoded.
        let newest = decoded as i32 - 1 - (d.avail as i32 - 4);
        let hist: [i16; 4] =
            std::array::from_fn(|k| d.buffer[((d.read_pos + k as u32) & 31) as usize]);
        let before_block = (newest < 0).then(|| {
            let n = (-newest) as u32;
            (0..n).map(|k| ring(decoded + n - k)).collect::<Vec<_>>()
        });
        voice.resume(
            &ram_copy,
            VoiceResume {
                block_addr: block * 2,
                sample_idx: newest.max(0) as u8,
                before_block,
                sample_frac: v.cur_phase.unwrap_or(0),
                hist,
                prev: (ring(decoded + 1) as i32, ring(decoded + 2) as i32),
            },
        );
        // Where the envelope's rate divider stands: the resumed voice steps
        // on retail's sample, not a whole period early.
        if let Some(div) = v.adsr_divider {
            voice.adsr.seat_divider(div);
        }
    }
    if let Some(r) = psx.reverb_state() {
        let size = spu.reverb.work_area_base_bytes();
        let base = r.work_area;
        if size != 0 {
            let tank: Vec<i16> = (base..0x4_0000).map(|a| halfword(a) as i16).collect();
            let p = r.res_pos;
            let send = |lr: usize| -> [i16; RESAMPLE_IN_LEN] {
                std::array::from_fn(|k| {
                    r.down[lr][(p
                        .wrapping_sub(RESAMPLE_IN_LEN as u32)
                        .wrapping_add(k as u32)
                        & 0x3F) as usize]
                })
            };
            let wet = |lr: usize| -> [i16; RESAMPLE_OUT_LEN] {
                let last = (p >> 1).wrapping_sub(1);
                std::array::from_fn(|k| {
                    r.up[lr][(last
                        .wrapping_sub(RESAMPLE_OUT_LEN as u32 - 1)
                        .wrapping_add(k as u32)
                        & 0x1F) as usize]
                })
            };
            let (s0, s1, w0, w1) = (send(0), send(1), wet(0), wet(1));
            spu.reverb.resume(
                &tank,
                r.cur as i32 - base as i32,
                p & 1 == 1,
                [&s0, &s1],
                [&w0, &w1],
            );
        }
    }
    Ok(spu)
}

/// Seat the state's sounding score voices onto a replay standing at the same
/// instant: each replay voice takes the decoder position, pitch counter and
/// envelope of the state's voice that sounds the same tone at the same pitch,
/// `ahead` samples on (the replay's window opens that far into the recording,
/// the track's lag). The replay plays the score from its top, and a held note
/// can stand in the block the state's stands in yet not at its phase there: a
/// low looped tone off by part of a block cancels what it should reinforce,
/// for as long as it holds (`theeder_summon_mid_cast`'s pad, three voices of
/// one tone, reads `0.40` against the recording where the state's own SPU
/// resumed reads `0.92`). Returns how many voices took a place.
fn reseat_sounding_voices(
    spu: &mut Spu,
    st: &psx_mednafen::SaveState,
    ahead: usize,
) -> Result<usize> {
    let ram = st.main_ram()?;
    let mut retail = spu_resumed_from_retail(st)?;
    let mut skip = vec![0i16; ahead * 2];
    retail.render_into(&mut skip);
    let ours = |v: usize| {
        let at = VOICE_RECORDS + v * VOICE_STRIDE + 0x10;
        u16::from_le_bytes([ram[at], ram[at + 1]]) != CUE_OWNER
    };
    let same = |e: &Voice, r: &Voice| e.adsr_cfg.raw == r.adsr_cfg.raw && e.pitch == r.pitch;
    // The bank's distance between the two SPU maps: the start shift most
    // pairs of one tone at one pitch agree on.
    let mut shifts: Vec<i64> = Vec::new();
    for e in spu.voices.iter().filter(|v| !v.is_off()) {
        for (i, r) in retail.voices.iter().enumerate() {
            if !r.is_off() && ours(i) && same(e, r) {
                shifts.push(i64::from(e.start_addr) - i64::from(r.start_addr));
            }
        }
    }
    shifts.sort_unstable();
    let Some(shift) = shifts
        .chunk_by(|a, b| a == b)
        .max_by_key(|c| c.len())
        .map(|c| c[0])
    else {
        return Ok(0);
    };
    let mut taken = [false; 24];
    let mut seated = 0;
    for e in spu.voices.iter_mut().filter(|v| !v.is_off()) {
        let into = |r: &Voice| {
            (i64::from(r.block_addr())
                - i64::from(r.start_addr)
                - (i64::from(e.block_addr()) - i64::from(e.start_addr)))
            .abs()
        };
        let pick = retail
            .voices
            .iter()
            .enumerate()
            .filter(|&(i, r)| {
                !taken[i]
                    && !r.is_off()
                    && ours(i)
                    && same(e, r)
                    && i64::from(e.start_addr) - i64::from(r.start_addr) == shift
            })
            .min_by_key(|(_, r)| into(r))
            .map(|(i, _)| i);
        if let Some(i) = pick {
            taken[i] = true;
            e.take_position_from(&retail.voices[i]);
            seated += 1;
        }
    }
    Ok(seated)
}

/// Where one held note of the replay stands against the state's
/// ([`held_voice_lags`]).
struct HeldLag {
    voice: usize,
    retail: usize,
    pitch: u16,
    start: u32,
    phase: Phase,
    /// Output samples retail's voice stands past the replay's (negative:
    /// retail keyed it later); `None` past two vsyncs either way.
    lag: Option<i64>,
}

/// Source samples a voice stands past its tone's start.
fn voice_source_at(v: &Voice) -> i64 {
    let off = i64::from(v.block_addr()) - i64::from(v.start_addr);
    off / 16 * 28 + i64::from(v.sample_index())
}

/// Output samples `b` stands past `a`, two voices on one tone at one pitch:
/// the one behind is run until it reads the other's source sample. `None` when
/// neither gets there in two vsyncs.
fn voice_lag(a: (&Voice, &SpuRam), b: (&Voice, &SpuRam)) -> Option<i64> {
    const REACH: i64 = 1600;
    let reach = |(v, ram): (&Voice, &SpuRam), to: i64| {
        let mut v = v.clone();
        (0..=REACH).find(|_| {
            let here = voice_source_at(&v) == to;
            v.tick(ram);
            here
        })
    };
    reach(a, voice_source_at(b.0)).or_else(|| reach(b, voice_source_at(a.0)).map(|n| -n))
}

/// Every sounding voice of a replay against the state's voice of the same tone
/// and pitch: how many output samples apart the two stand, found by running
/// the one behind until it reads the other's sample. Which of a state's held
/// notes was keyed off the render's vsync, read off the SPU and not off a fit.
fn held_voice_lags(spu: &Spu, st: &psx_mednafen::SaveState) -> Result<Vec<HeldLag>> {
    let retail = spu_resumed_from_retail(st)?;
    let mut out = Vec::new();
    for (voice, e) in spu.voices.iter().enumerate().filter(|(_, v)| !v.is_off()) {
        let near = |r: &Voice| (voice_source_at(r) - voice_source_at(e)).abs();
        let Some((i, r)) = retail
            .voices
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.is_off() && r.adsr_cfg.raw == e.adsr_cfg.raw && r.pitch == e.pitch)
            .min_by_key(|(_, r)| near(r))
        else {
            continue;
        };
        out.push(HeldLag {
            voice,
            retail: i,
            pitch: e.pitch,
            start: e.start_addr,
            phase: e.adsr.phase,
            lag: voice_lag((e, &spu.ram), (r, &retail.ram)),
        });
    }
    Ok(out)
}

/// libsnd's per-voice driver records (24 x `0x36`), `+0x10` the note owner.
const VOICE_RECORDS: usize = 0x1C_DB50;
const VOICE_STRIDE: usize = 0x36;
/// The note owner key of the cue slot (`audio_sweep::CUE_OWNER`).
const CUE_OWNER: u16 = 0x21;

/// The state's cue voices alone, from its first sample on: every other voice
/// is stood down, while the reverb tank keeps the tails already in it. The
/// track render starts on an empty tank, so the two tails sum to the state's.
fn render_cue_voices(st: &psx_mednafen::SaveState, samples: usize) -> Result<Vec<i16>> {
    let ram = st.main_ram()?;
    let mut spu = spu_resumed_from_retail(st)?;
    for (v, voice) in spu.voices.iter_mut().enumerate() {
        let at = VOICE_RECORDS + v * VOICE_STRIDE + 0x10;
        if u16::from_le_bytes([ram[at], ram[at + 1]]) != CUE_OWNER {
            voice.adsr.level = 0;
            voice.adsr.phase = Phase::Off;
        }
    }
    let mut pcm = vec![0i16; samples * 2];
    spu.render_into(&mut pcm);
    Ok(pcm)
}

/// How far the engine's cast recording `cast` (sample `0` its seed's gate)
/// sits from the state's instant (the retail recording's sample `0`): the shift
/// within `reach_vsyncs` either way of `center` whose cast best fits what is left of
/// `retail` once the aligned track `track` (`lag` as [`score_window`] reads it)
/// is taken out. Positive delays the cast.
///
/// The reach is the state's battle frame step
/// ([`crate::retail_compare_battle::frame_step`]), not one vsync: the gate is
/// a game-frame boundary, and on a step-`3` fight the state's instant can lie
/// up to three vsyncs from the nearest one. Measured on the recordings,
/// `cort_guilty_cross_mid_cast` (step `3`) fits its cast `1.89` vsyncs before the gate puts it,
/// `cort_mystic_shield_mid_cast` and `gilium_summon_mid_cast` (step `2`) `1.45`
/// and `1.86`: all past the one vsync this window used to reach, and each a
/// single shift that holds for every second of the cast.
///
/// Every sample of the reach is tried: a cue's waveform correlation has
/// lobes a few samples apart, and a stride-8 grid with a fine pass of eight
/// either side landed on a side lobe whenever the recording's start moved a
/// sample (`battle_melee_hit_spark`'s `cast_core`, `0.935..0.984`).
pub fn fit_cast_offset(
    retail: &[i16],
    track: &[i16],
    cast: &[i16],
    lag: i64,
    center: i64,
    reach_vsyncs: u8,
) -> i64 {
    let mono = |pcm: &[i16], t: i64, gain: f64| -> f64 {
        usize::try_from(t)
            .ok()
            .and_then(|t| pcm.get(t * 2..t * 2 + 2))
            .map_or(0.0, |s| (f64::from(s[0]) + f64::from(s[1])) * 0.5 / gain)
    };
    let n = (retail.len() / 2).min(cast.len() / 2);
    let left: Vec<f64> = (0..n as i64)
        .map(|t| mono(retail, t, MEDNAFEN_RECORD_GAIN) - mono(track, t + lag, 1.0))
        .collect();
    let c: Vec<f64> = (0..n as i64).map(|t| mono(cast, t, 1.0)).collect();
    let fit = |d: i64| -> f64 {
        let (mut dot, mut ee) = (0.0, 0.0);
        for (t, l) in left.iter().enumerate() {
            let k = t as i64 - d;
            if let Some(v) = usize::try_from(k).ok().and_then(|k| c.get(k)) {
                dot += l * v;
                ee += v * v;
            }
        }
        dot / ee.max(1.0).sqrt()
    };
    let reach = (f64::from(reach_vsyncs.max(1)) * RETAIL_VSYNC_SAMPLES) as i64;
    let energy = Energy::new(&c);
    let ee = |d: i64| Some(energy.over(-d, n as i64 - d).max(1.0).sqrt());
    contenders(&c, &left, (center - reach, center + reach), 1, ee)
        .into_iter()
        .map(|d| (d, fit(d)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(0, |(d, _)| d)
}

/// The tick of the engine's cast recording that stands where the state does,
/// read off the summon duck: the one tick on which the ramp's applied level
/// (`<cast>.duck`) reaches or passes the state's applied level
/// `DAT_8007B6EC`. The two sides' frames need not store the same values, so a
/// ramp may step over it. A level the ramp rests on, or crosses more than
/// once, names no tick. `zenoir_summon_mid_cast` stands at `195`, which the
/// engine's ramp passes on tick `5`: its sounds fit `5.5` vsyncs early, past
/// any frame step.
pub fn duck_anchor_tick(levels: &[u8], applied: u8) -> Option<usize> {
    let mut hits = (1..levels.len()).filter(|&k| {
        let (was, is) = (levels[k - 1], levels[k]);
        (was > applied && is <= applied) || (was < applied && is >= applied)
    });
    let k = hits.next()?;
    let rests = levels[k] == applied && rests_at(levels, k);
    (hits.next().is_none() && !rests).then_some(k)
}

/// A cast's CD-seek wait in the engine's cast recording, read off its
/// `.drive` sidecar (one `0` / `1` line per recorded tick, `1` where the
/// module's arm waited on the drive): `(first held tick, ticks held)` of the
/// last such run. `None` when nothing in the recording waited.
pub fn cast_drive_wait(drive: &str) -> Option<(usize, usize)> {
    let held: Vec<bool> = drive.lines().map(|l| l.trim() == "1").collect();
    let end = held.iter().rposition(|&h| h)? + 1;
    let start = held[..end].iter().rposition(|&h| !h).map_or(0, |i| i + 1);
    Some((start, end - start))
}

/// The voice after a cast's CD-seek wait, aligned within the seek window
/// (`docs/subsystems/audio/pcm-drive-late.md`, "The cast channel's seek window"): retail's
/// wait may run anywhere from no extra vsync to the engine's `held` plus
/// [`crate::cast_sequence::drive_window_margin`], so the recording from the
/// wait's end on (`split`, a cast sample) is fitted to what is left of
/// `retail` over that span of shifts around `offset`, the cast's own fit.
/// Returns the shift for the part past `split` and the window searched, in
/// samples either side of `offset` (`(-early, late)`).
pub fn fit_cast_offset_after_wait(
    retail: &[i16],
    track: &[i16],
    cast: &[i16],
    lag: i64,
    offset: i64,
    split: usize,
    held: usize,
) -> (i64, (i64, i64)) {
    let mono = |pcm: &[i16], t: i64, gain: f64| -> f64 {
        usize::try_from(t)
            .ok()
            .and_then(|t| pcm.get(t * 2..t * 2 + 2))
            .map_or(0.0, |s| (f64::from(s[0]) + f64::from(s[1])) * 0.5 / gain)
    };
    let vs = RETAIL_VSYNC_SAMPLES;
    let margin = crate::cast_sequence::drive_window_margin(held as u64) as f64;
    // Retail's wait in [0, held + margin] vsyncs: its voice lands up to `held`
    // vsyncs earlier than the engine's, or `margin` later.
    let window = (-((held as f64 * vs) as i64), (margin * vs) as i64);
    // The voice's opening seconds past the wait carry the fit.
    let span = (3 * SPU_INTERNAL_RATE as usize).min((cast.len() / 2).saturating_sub(split));
    let fit = |d: i64| -> f64 {
        let (mut dot, mut ee) = (0.0, 0.0);
        for k in split..split + span {
            let v = mono(cast, k as i64, 1.0);
            let t = k as i64 + d;
            let l = mono(retail, t, MEDNAFEN_RECORD_GAIN) - mono(track, t + lag, 1.0);
            dot += l * v;
            ee += v * v;
        }
        dot / ee.max(1.0).sqrt()
    };
    if span == 0 {
        return (offset, window);
    }
    // The coarse pass reads the two sides' loudness, not their waveforms: a
    // voice's waveform correlation repeats at its pitch period, so a 64-sample
    // grid over it lands on whichever side lobe the grid happens to sample,
    // and a cue tail a few dB under the voice was enough to move it a period
    // (`gilium_summon_mid_cast`, `-5771` to `-5245`). The envelope has no such
    // lobes; the waveform pass then searches every sample within a block of it.
    let block = ENVELOPE_BLOCK as i64;
    let env = |sample: &dyn Fn(i64) -> f64, from: i64, n: usize| -> Vec<f64> {
        (0..n)
            .map(|b| {
                let t0 = from + b as i64 * block;
                (t0..t0 + block).map(|t| sample(t).abs()).sum::<f64>() / block as f64
            })
            .collect()
    };
    let blocks = span / ENVELOPE_BLOCK;
    let cast_env = env(&|t| mono(cast, t, 1.0), split as i64, blocks);
    let left = |t: i64| mono(retail, t, MEDNAFEN_RECORD_GAIN) - mono(track, t + lag, 1.0);
    let ncc = |a: &[f64], b: &[f64]| -> f64 {
        let n = a.len().min(b.len()) as f64;
        if n == 0.0 {
            return f64::MIN;
        }
        let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
        let (mut d, mut ea, mut eb) = (0.0, 0.0, 0.0);
        for (x, y) in a.iter().zip(b) {
            d += (x - ma) * (y - mb);
            ea += (x - ma) * (x - ma);
            eb += (y - mb) * (y - mb);
        }
        d / (ea * eb).sqrt().max(1e-9)
    };
    // The shifts lie a quarter block apart, so a block's level is one of a
    // grid's, and each serves every shift that reads it.
    let quarter = ENVELOPE_BLOCK / 4;
    let (from, to) = (offset + window.0, offset + window.1);
    let shifts = (from..=to).step_by(quarter).count();
    let grid: Vec<f64> = (0..shifts + blocks * 4)
        .map(|i| env(&left, split as i64 + from + (i * quarter) as i64, 1)[0])
        .collect();
    let coarse = (0..shifts)
        .map(|i| {
            let e: Vec<f64> = (0..blocks).map(|b| grid[i + b * 4]).collect();
            (from + (i * quarter) as i64, ncc(&cast_env, &e))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(offset, |(d, _)| d);
    // Every sample of the block either side: a coarser step can straddle the
    // narrow true peak and settle on a side lobe a period off.
    let voice: Vec<f64> = (split..split + span)
        .map(|k| mono(cast, k as i64, 1.0))
        .collect();
    let opens = split as i64 + coarse - block;
    let around: Vec<f64> = (opens..opens + span as i64 + 2 * block).map(left).collect();
    let fine = contenders(&voice, &around, (0, 2 * block), 1, |_| Some(1.0))
        .into_iter()
        .map(|i| coarse - block + i)
        .map(|d| (d, fit(d)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(offset, |(d, _)| d);
    (fine, window)
}

/// `add` into `pcm`, shifted the way [`score_window`] reads a lag: retail's
/// frame `t` stands on the engine's frame `t + lag`, and a voice resumed from
/// the state is on retail's clock.
fn mix_at_lag(pcm: &mut [i16], add: &[i16], lag: i64) {
    for (t, frame) in add.as_chunks::<2>().0.iter().enumerate() {
        let Ok(at) = usize::try_from(t as i64 + lag) else {
            continue;
        };
        let Some(out) = pcm.get_mut(at * 2..at * 2 + 2) else {
            break;
        };
        out[0] = out[0].saturating_add(frame[0]);
        out[1] = out[1].saturating_add(frame[1]);
    }
}

/// The cast's fit half a second at a time: report-only, beside the one
/// whole-cast offset [`fit_cast_offset`] fits and `cast_corr` scores on.
///
/// A cast whose engine keys drift against retail's partway through (the Rage
/// string's cues sit on retail's vsync for its first strikes and one to three
/// vsyncs off after) fits one offset to its louder stretch, and every window
/// of the other reads near zero: the waveform of a cue a vsync off does not
/// correlate. That median says how much of the cast keys at one shift, not
/// how far off the rest is. Each window whose cast is not silent at `offset`
/// is fitted again within [`PIECE_REACH_VSYNCS`] of it on what the track
/// leaves of the recording, and the score keeps both readings: the windows'
/// correlation at the cast's own offset and at their own, and how far their
/// own sits from it in vsyncs. Past a CD-seek wait the cast's voice is held
/// against its own offset (`voice`: the cast sample it starts on and its
/// shift), as [`mix_cast_best`] mixes it.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize)]
pub struct PieceScore {
    /// Median window correlation at the window's own best shift.
    pub corr_median: f64,
    /// Median window correlation at the whole cast's offset.
    pub corr_at_offset: f64,
    /// Mean of each window's own shift less the cast's, absolute, in vsyncs.
    pub lag_mean_vsyncs: f64,
    /// The largest of them, signed (positive: the engine's cue is late).
    pub lag_max_vsyncs: f64,
    /// Windows scored.
    pub windows: usize,
}

/// Vsyncs either side of the cast's offset a window's own shift may reach.
pub const PIECE_REACH_VSYNCS: f64 = 4.0;

/// See [`PieceScore`].
pub fn piece_cast_score(
    retail: &[i16],
    track: &[i16],
    cast: &[i16],
    lag: i64,
    offset: i64,
    voice: Option<(usize, i64)>,
    vsync_samples: f64,
) -> PieceScore {
    let mono = |pcm: &[i16], t: i64, gain: f64| -> f64 {
        usize::try_from(t)
            .ok()
            .and_then(|t| pcm.get(t * 2..t * 2 + 2))
            .map_or(0.0, |s| (f64::from(s[0]) + f64::from(s[1])) * 0.5 / gain)
    };
    let n = retail.len() / 2;
    let left: Vec<f64> = (0..n as i64)
        .map(|t| mono(retail, t, MEDNAFEN_RECORD_GAIN) - mono(track, t + lag, 1.0))
        .collect();
    let c: Vec<f64> = (0..cast.len() as i64 / 2)
        .map(|t| mono(cast, t, 1.0))
        .collect();
    let reach = (PIECE_REACH_VSYNCS * vsync_samples) as i64;
    // Window `[t0, t0 + WINDOW)` of the recording against the cast at shift
    // `d` (cast sample `t - d` under recording sample `t`).
    let corr = |t0: usize, d: i64| -> Option<f64> {
        let (mut dot, mut ll, mut cc) = (0.0, 0.0, 0.0);
        for (t, &l) in left.iter().enumerate().skip(t0).take(WINDOW) {
            let v = usize::try_from(t as i64 - d)
                .ok()
                .and_then(|k| c.get(k))
                .copied()?;
            dot += l * v;
            ll += l * l;
            cc += v * v;
        }
        Some(dot / (ll * cc + 1e-9).sqrt())
    };
    let energy = Energy::new(&c);
    let (mut best, mut at, mut lags) = (Vec::new(), Vec::new(), Vec::new());
    for t0 in (WINDOW..n.saturating_sub(WINDOW)).step_by(WINDOW) {
        // Past a CD-seek wait the voice stands on its own offset, as the mix
        // puts it ([`fit_cast_offset_after_wait`]).
        let offset = match voice {
            Some((split, after)) if t0 as i64 - offset >= split as i64 => after,
            _ => offset,
        };
        let cast_rms = {
            let e: f64 = (t0..t0 + WINDOW)
                .filter_map(|t| {
                    usize::try_from(t as i64 - offset)
                        .ok()
                        .and_then(|k| c.get(k))
                })
                .map(|v| v * v)
                .sum();
            (e / WINDOW as f64).sqrt()
        };
        if cast_rms < SILENT_RMS {
            continue;
        }
        let Some(here) = corr(t0, offset) else {
            continue;
        };
        // Every other sample, then every sample around the winner.
        let heard = &left[t0..t0 + WINDOW];
        let ll: f64 = heard.iter().map(|l| l * l).sum();
        // The cast sample under the window's first: `t0 - d`.
        let at0 = |d: i64| t0 as i64 - d;
        let span = (at0(offset + reach), at0(offset - reach));
        let coarse = contenders(heard, &c, span, 2, |k| {
            (k >= 0 && k + WINDOW as i64 <= c.len() as i64)
                .then(|| (ll * energy.over(k, k + WINDOW as i64) + 1e-9).sqrt())
        })
        .into_iter()
        .rev()
        .map(at0)
        .filter_map(|d| corr(t0, d).map(|k| (k, d)))
        .max_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, d0)) = coarse else { continue };
        let Some((k, d)) = (d0 - 2..=d0 + 2)
            .filter_map(|d| corr(t0, d).map(|k| (k, d)))
            .max_by(|a, b| a.0.total_cmp(&b.0))
        else {
            continue;
        };
        best.push(k);
        at.push(here);
        lags.push((d - offset) as f64 / vsync_samples);
    }
    if best.is_empty() {
        return PieceScore::default();
    }
    let median = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v[(v.len() - 1) / 2]
    };
    PieceScore {
        windows: best.len(),
        lag_mean_vsyncs: lags.iter().map(|l| l.abs()).sum::<f64>() / lags.len() as f64,
        lag_max_vsyncs: lags
            .iter()
            .copied()
            .max_by(|a, b| a.abs().total_cmp(&b.abs()))
            .unwrap_or(0.0),
        corr_median: median(&mut best),
        corr_at_offset: median(&mut at),
    }
}

/// Mix the engine's cast recording into `pcm` (a render of the state's score
/// or of its SPU alone) where it fits `retail` best: the cast's own offset
/// fitted on the frame step's reach and the one-vsync reach, and the voice past
/// a CD-seek wait fitted inside the seek window. `lag` is the render's against
/// the recording, found on the render when `None` (a resumed SPU stands on the
/// recording's sample 0, and its quiet render would not name one). Returns the
/// mix and the wait's report.
#[allow(clippy::too_many_arguments)]
fn mix_cast_best(
    retail: &[i16],
    pcm: Vec<i16>,
    lag: Option<i64>,
    cast_path: &Path,
    path: &Path,
    label: &str,
    vsync_samples: f64,
    reach_extra: u8,
    retrack: Option<&dyn Fn(i64) -> Result<Vec<i16>>>,
) -> Result<(Vec<i16>, Option<serde_json::Value>, PieceScore)> {
    let lag = lag.unwrap_or_else(|| score_window(retail, &pcm).lag);
    let cast = read_wav(cast_path)?;
    // A CD-seek wait in the cast: the voice past it may start anywhere
    // in the seek window, and is aligned there on its own.
    let wait = std::fs::read_to_string(cast_path.with_extension("drive"))
        .ok()
        .and_then(|t| cast_drive_wait(&t));
    let split = wait.map(|(start, held)| {
        (((start + held) as f64 * vsync_samples) as usize).min(cast.len() / 2)
    });
    // The child's gate tick stands near the state's instant, not on its
    // sample: the cast's own offset is fitted against what the track
    // leaves of the recording, and reported. The gate is a game-frame
    // boundary, so the state's instant can lie up to a frame step off
    // it ([`fit_cast_offset`]); a fit that reaches that far can also
    // lock a misplaced voice onto a louder stretch, so the frame-step
    // reach and the one-vsync reach are both mixed and the better
    // scoring kept - one alignment parameter, chosen on the score.
    let step = {
        let st = psx_mednafen::SaveState::from_path(path)?;
        crate::retail_compare_battle::frame_step(st.main_ram()?)
    };
    let track = pcm;
    type Best = (
        f64,
        Vec<i16>,
        Option<serde_json::Value>,
        i64,
        Option<(usize, i64)>,
        Option<Vec<i16>>,
    );
    let mut best: Option<Best> = None;
    let mut reaches = vec![(0i64, 1u8)];
    if step > 1 {
        reaches.push((0, step));
    }
    if reach_extra > 0 {
        reaches.push((0, step.max(1).saturating_add(reach_extra)));
    }
    // A state taken mid-ramp names its own instant on the engine's
    // recording: the tick the engine's applied level passes the
    // state's ([`duck_anchor_tick`]).
    let applied = {
        let st = psx_mednafen::SaveState::from_path(path)?;
        let ram = st.main_ram()?;
        i32::from_le_bytes(ram[0x7_B6EC..0x7_B6F0].try_into()?).clamp(0, 255) as u8
    };
    let levels: Vec<u8> = std::fs::read_to_string(cast_path.with_extension("duck"))
        .map(|t| t.lines().filter_map(|l| l.trim().parse().ok()).collect())
        .unwrap_or_default();
    // The duck names a vsync, not a game frame: on a step-`n` fight the
    // cast's instant can stand up to `n` vsyncs off it, as on the
    // one-vsync reach of the gate ([`fit_cast_offset`]).
    // `zenoir_summon_mid_cast` (step `3`) fits its cast body `7.5` vsyncs
    // from the gate where the duck names `6`, past a one-vsync reach.
    if let Some(k) = duck_anchor_tick(&levels, applied) {
        reaches.push((-((k as f64 * vsync_samples) as i64), step.max(1)));
    }
    for (center, reach) in reaches {
        let offset = fit_cast_offset(retail, &track, &cast, lag, center, reach);
        let base = match retrack {
            Some(f) => Some(f(lag + offset)?),
            None => None,
        };
        let mut mixed = base.clone().unwrap_or_else(|| track.clone());
        let mut drive = None;
        let mut voice = None;
        let mut notes = vec![format!(
            "{}: cast offset {offset:+} samples on the track's lag {lag} (reach {reach} vsyncs of {center:+})",
            label
        )];
        match wait.zip(split) {
            Some(((start, held), split)) => {
                let (after, window) =
                    fit_cast_offset_after_wait(retail, &track, &cast, lag, offset, split, held);
                notes.push(format!(
                    "{}: cast CD-seek wait {held} ticks from tick {start}: voice offset {after:+} \
                     samples ({:+.1} vsyncs past the cast's), window {:+}..={:+} samples",
                    label,
                    (after - offset) as f64 / vsync_samples,
                    window.0,
                    window.1
                ));
                mix_at_lag(&mut mixed, &cast[..split * 2], lag + offset);
                mix_at_lag(&mut mixed, &cast[split * 2..], lag + after + split as i64);
                voice = Some((split, after));
                drive = Some(serde_json::json!({
                    "wait_start_tick": start,
                    "held_ticks": held,
                    "offset": offset,
                    "voice_offset": after,
                    "window": [window.0, window.1],
                }));
            }
            None => mix_at_lag(&mut mixed, &cast, lag + offset),
        }
        let corr = score_window(retail, &mixed).corr_median;
        for n in &notes {
            println!("{n} -> corr {corr:.4}");
        }
        if best.as_ref().is_none_or(|b| corr > b.0) {
            best = Some((corr, mixed, drive, offset, voice, base));
        }
    }
    let (_, mixed, drive, offset, voice, base) = best.expect("one reach is always tried");
    // Against the track the cast was mixed into: a re-render with the
    // cast's take-overs stops the held voices its key-ons take.
    let under = base.as_deref().unwrap_or(&track);
    let piece = piece_cast_score(retail, under, &cast, lag, offset, voice, vsync_samples);
    println!(
        "{label}: piecewise cast corr {:.4} (at the cast's offset {:.4}) mean shift {:.2} vsyncs, \
         widest {:+.2}, over {} windows",
        piece.corr_median,
        piece.corr_at_offset,
        piece.lag_mean_vsyncs,
        piece.lag_max_vsyncs,
        piece.windows
    );
    Ok((mixed, drive, piece))
}

pub fn run(args: PcmRetailArgs) -> Result<()> {
    let mut cast_drive: Option<serde_json::Value> = None;
    let mut cast_piece: Option<PieceScore> = None;
    let (pcm, label) = if let Some(state) = &args.resume_state {
        let st = psx_mednafen::SaveState::from_path(state)?;
        let mut spu = spu_resumed_from_retail(&st)?;
        let mut pcm = vec![0i16; args.samples * 2];
        if let Some(xa) = &args.xa_wav {
            let retail = read_wav(
                args.retail_wav
                    .as_deref()
                    .context("--xa-wav needs --retail-wav")?,
            )?;
            let score = score_xa(&st, &retail, xa, args.xa_start, args.samples)?;
            println!(
                "{}: xa corr {:.4} (p10 {:.4}) level {:+.2} dB residual {:.1} dB lag {} over {} windows",
                state.display(),
                score.corr_median,
                score.corr_p10,
                score.level_db,
                score.residual_db,
                score.lag,
                score.windows
            );
            if let Some(out) = &args.json {
                std::fs::write(out, serde_json::to_string_pretty(&score)?)?;
            }
            return Ok(());
        }
        spu.render_into(&mut pcm);
        // The `cast_core` channel: a state whose sequences are silenced plays
        // the cast alone over its own held notes, which the resumed SPU
        // renders sample for sample, so the engine's cast mixed in here is
        // scored with no score reconstruction under it.
        if let Some(cast_path) = &args.cast_wav {
            let retail = read_wav(
                args.retail_wav
                    .as_deref()
                    .context("--cast-wav needs --retail-wav")?,
            )?;
            let label = state.display().to_string();
            // A cast key-on on a voice the state holds takes it over: the KON
            // restarts the voice on the new note, so the held one stops there.
            let keys = read_cast_keys(cast_path);
            let samples = args.samples;
            let retrack = |offset: i64| -> Result<Vec<i16>> {
                let mut spu = spu_resumed_from_retail(&st)?;
                Ok(render_resumed_with_takeovers(
                    &mut spu, samples, &keys, offset,
                ))
            };
            let (mixed, drive, piece) = mix_cast_best(
                &retail,
                pcm,
                Some(0),
                cast_path,
                state,
                &label,
                args.vsync_samples,
                args.cast_reach_extra,
                (!keys.is_empty()).then_some(&retrack as &dyn Fn(i64) -> Result<Vec<i16>>),
            )?;
            pcm = mixed;
            cast_drive = drive;
            cast_piece = Some(piece);
        }
        (pcm, state.display().to_string())
    } else {
        let (m, l, e) = crate::retail_compare::resolve_dirs();
        let manifest_path = args.manifest.or(m).context("no scripts/scenarios.toml")?;
        let library = args.library.or(l).context("no save library")?;
        let extracted = args.extracted_root.or(e).context("no extracted disc")?;
        let manifest = ScenarioManifest::from_path(&manifest_path)?;
        let path = match &args.state {
            Some(p) => p.clone(),
            None => {
                enumerate_corpus(&manifest, &library)
                    .into_iter()
                    .find(|c| c.label == args.label && c.emulator == "mednafen")
                    .with_context(|| format!("no mednafen library state {:?}", args.label))?
                    .path
            }
        };
        let (pos, track_bytes) = read_position(&path, &extracted)?;
        let emitter_staged = {
            let st = psx_mednafen::SaveState::from_path(&path)?;
            EmitterStaging::from_state(&st)?
        };
        if args.verbose {
            println!("emitter staging: {emitter_staged:?}");
        }
        if args.verbose {
            println!("{}: {pos:?}", args.label);
            let st = psx_mednafen::SaveState::from_path(&path)?;
            let psx = psx_mednafen::PsxSpu::new(&st);
            for (i, v) in psx
                .voices()
                .iter()
                .enumerate()
                .filter(|(_, v)| v.is_active())
            {
                println!(
                    "retail v{i}: cur {:x?} cphase {:x?} phase {:?} env {:x?} ctl {:x?} pitch {:x?} start {:x?} vol {:?} {:?}",
                    v.cur_addr.map(|a| a * 2),
                    v.cur_phase,
                    v.adsr_phase,
                    v.adsr_env_level,
                    v.adsr_control,
                    v.pitch,
                    v.start_addr,
                    v.vol_left,
                    v.vol_right
                );
            }
        }
        let held_from = args
            .verbose
            .then(|| psx_mednafen::SaveState::from_path(&path))
            .transpose()?;
        let stepped = vsyncs_to_position(&track_bytes, &pos, args.pass, emitter_staged)?;
        let mut pcm = render_aligned(
            &track_bytes,
            &pos,
            args.samples,
            args.vsync_samples,
            stepped,
            args.verbose,
            args.stems.as_deref(),
            None,
            emitter_staged,
            None,
            held_from.as_ref(),
            args.lost_calc,
        )?;
        if args.cue_voices {
            let retail = read_wav(args.retail_wav.as_deref().context("--retail-wav")?)?;
            let lag = score_window(&retail, &pcm).lag;
            let st = psx_mednafen::SaveState::from_path(&path)?;
            let cues = render_cue_voices(&st, args.samples)?;
            mix_at_lag(&mut pcm, &cues, lag);
        }
        if let Some(cast_path) = &args.cast_wav {
            let retail = read_wav(args.retail_wav.as_deref().context("--retail-wav")?)?;
            let lag = score_window(&retail, &pcm).lag;
            // The score under the cast's duck, as the engine child applied it
            // tick by tick: the state's own volume holds for none of a summon.
            let st = psx_mednafen::SaveState::from_path(&path)?;
            let mut vols = Vec::new();
            if let Ok(text) = std::fs::read_to_string(cast_path.with_extension("duck")) {
                let levels: Vec<u8> = text.lines().filter_map(|l| l.trim().parse().ok()).collect();
                let ram = st.main_ram()?;
                let start =
                    i32::from_le_bytes(ram[0x7_B910..0x7_B914].try_into()?).clamp(0, 255) as u8;
                vols = duck_schedule(&levels, start, lag, args.vsync_samples);
            }
            // The score's held notes stand where the state's do, so what the
            // cast channel scores is the cast ([`reseat_sounding_voices`]). A
            // window that opens before the state's instant has nothing to
            // seat them from.
            let ahead = usize::try_from(-lag).ok();
            if !vols.is_empty() || ahead.is_some() {
                pcm = render_aligned(
                    &track_bytes,
                    &pos,
                    args.samples,
                    args.vsync_samples,
                    stepped,
                    false,
                    None,
                    (!vols.is_empty()).then_some(vols.as_slice()),
                    emitter_staged,
                    ahead.map(|n| (&st, n)),
                    None,
                    args.lost_calc,
                )?;
            }
            let (mixed, drive, piece) = mix_cast_best(
                &retail,
                pcm,
                None,
                cast_path,
                &path,
                &args.label,
                args.vsync_samples,
                args.cast_reach_extra,
                None,
            )?;
            pcm = mixed;
            cast_drive = drive;
            cast_piece = Some(piece);
        }
        (pcm, args.label.clone())
    };
    if let Some(p) = &args.engine_wav {
        crate::pcm_oracle::write_wav(p, &pcm)?;
    }
    if let Some(p) = &args.retail_wav {
        let score = score_window(&read_wav(p)?, &pcm);
        println!(
            "{label}: corr {:.4} (p10 {:.4}) level {:+.2} dB residual {:.1} dB lag {} over {} windows",
            score.corr_median,
            score.corr_p10,
            score.level_db,
            score.residual_db,
            score.lag,
            score.windows
        );
        if args.per_second {
            let retail = read_wav(p)?;
            for (i, s) in per_second_scores(&retail, &pcm, score.lag)
                .iter()
                .enumerate()
            {
                println!(
                    "  {i:>3}s: corr {:.4} level {:+.2} dB residual {:.1} dB",
                    s.corr_median, s.level_db, s.residual_db
                );
            }
        }
        if let Some(out) = &args.json {
            let mut v = serde_json::to_value(&score)?;
            if let (Some(d), Some(m)) = (cast_drive.take(), v.as_object_mut()) {
                m.insert("cast_drive".into(), d);
            }
            if let (Some(p), Some(m)) = (cast_piece.take(), v.as_object_mut()) {
                m.insert("cast_piece".into(), serde_json::to_value(p)?);
            }
            std::fs::write(out, serde_json::to_string_pretty(&v)?)?;
        }
    }
    Ok(())
}

/// The cast's cue key-ons, `(stereo frame, voice)` from the gate on: the
/// child's `<cast>.keys` (`LEGAIA_DIAG_AUDIO_WAV`). None when the file is
/// missing.
pub fn read_cast_keys(cast_path: &Path) -> Vec<(usize, usize)> {
    std::fs::read_to_string(cast_path.with_extension("keys"))
        .map(|t| {
            t.lines()
                .filter_map(|l| {
                    let mut f = l.split_whitespace();
                    Some((f.next()?.parse().ok()?, f.next()?.parse().ok()?))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Render a resumed SPU with each voice a cast key-on takes stopped on the
/// key's frame (`keys` on the cast's clock, `offset` the cast's place on the
/// render's): a KON restarts the voice on the cast's note, so the note the
/// state held there stops sounding where the cast's begins. The cast's own
/// note is the cast recording's to sound. Reverb already sent rings on.
pub fn render_resumed_with_takeovers(
    spu: &mut Spu,
    samples: usize,
    keys: &[(usize, usize)],
    offset: i64,
) -> Vec<i16> {
    let mut cuts: Vec<(usize, usize)> = keys
        .iter()
        .filter_map(|&(at, v)| Some((usize::try_from(at as i64 + offset).ok()?, v)))
        .filter(|&(_, v)| v < spu.voices.len())
        .collect();
    cuts.sort_unstable();
    let mut pcm = vec![0i16; samples * 2];
    let mut next = cuts.iter().peekable();
    for (t, chunk) in pcm.as_chunks_mut::<2>().0.iter_mut().enumerate() {
        while let Some(&&(at, v)) = next.peek() {
            if at > t {
                break;
            }
            let voice = &mut spu.voices[v];
            voice.adsr.phase = legaia_engine_audio::Phase::Off;
            voice.adsr.level = 0;
            next.next();
        }
        let (l, r) = spu.tick();
        chunk[0] = l;
        chunk[1] = r;
    }
    pcm
}

/// Level and correlation one second at a time at the fixed lag `lag` (as
/// [`score_window`] reads one: retail's frame `t` on the engine's `t + lag`):
/// where in a recording the two part. A second retail holds silent reads
/// nothing.
pub fn per_second_scores(retail: &[i16], engine: &[i16], lag: i64) -> Vec<PcmScore> {
    let mono = |pcm: &[i16], t: i64, gain: f64| -> f64 {
        usize::try_from(t)
            .ok()
            .and_then(|t| pcm.get(t * 2..t * 2 + 2))
            .map_or(0.0, |s| (f64::from(s[0]) + f64::from(s[1])) * 0.5 / gain)
    };
    let second = SPU_INTERNAL_RATE as usize;
    let span = (retail.len() / 2).min(engine.len() / 2);
    (0..span / second)
        .map(|i| {
            let (mut rr, mut ee, mut re, mut d) = (0.0, 0.0, 0.0, 0.0);
            for t in i * second..(i + 1) * second {
                let r = mono(retail, t as i64, MEDNAFEN_RECORD_GAIN);
                let e = mono(engine, t as i64 + lag, 1.0);
                rr += r * r;
                ee += e * e;
                re += r * e;
                d += (r - e) * (r - e);
            }
            if (rr / second as f64).sqrt() < SILENT_RMS {
                return PcmScore::default();
            }
            PcmScore {
                corr_median: re / (rr * ee + 1e-9).sqrt(),
                corr_p10: 0.0,
                level_db: 10.0 * (rr / ee.max(1.0)).log10(),
                residual_db: 10.0 * (d / rr + 1e-9).log10(),
                lag,
                windows: 1,
            }
        })
        .collect()
}

/// mednafen's WAV recording is the emulated output at `3/4`: a resumed SPU
/// matches it at correlation `1.0000`, level `0.750`, in every band, over every
/// state tried. A property of the recorder, not of the console: every level
/// here is scored after dividing it out.
pub const MEDNAFEN_RECORD_GAIN: f64 = 0.75;

/// One window of engine PCM against one of retail PCM.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PcmScore {
    /// Median per-half-second correlation at the best lag.
    pub corr_median: f64,
    /// Its tenth percentile, which the bars a cue or a phase collision cost.
    pub corr_p10: f64,
    /// Retail level over the engine's, whole window, dB.
    pub level_db: f64,
    /// Median residual energy over retail's, dB.
    pub residual_db: f64,
    /// Median best lag, samples.
    pub lag: i64,
    /// Half-second windows scored (retail silent ones are not).
    pub windows: usize,
}

const WINDOW: usize = 22_050;
/// Samples per loudness block of [`fit_cast_offset_after_wait`]'s coarse
/// pass: longer than a voice's pitch period, short against a syllable.
const ENVELOPE_BLOCK: usize = 256;
/// Lag search on either side of the running estimate, samples: past one vsync
/// on the first window, then a few samples for what wanders.
const FIRST_SEARCH: i64 = 3_000;
const NEXT_SEARCH: i64 = 24;
/// Below this correlation a window's lag is noise: the next searches in full.
const CENTER_MIN_CORR: f64 = 0.6;
/// [`score_xa`]'s window, 50 ms, and how far either way it looks.
const XA_WINDOW: usize = 2_205;
const XA_LAG: i64 = 64;
/// A window below this retail RMS is the state's own silence.
const SILENT_RMS: f64 = 30.0;

fn read_wav(path: &Path) -> Result<Vec<i16>> {
    let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    let data = bytes
        .windows(4)
        .position(|w| w == b"data")
        .context("no data chunk")?
        + 8;
    Ok(bytes[data..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| i16::from_le_bytes(*b))
        .collect())
}

/// Score interleaved stereo `engine` against mednafen's `retail` recording.
pub fn score_window(retail: &[i16], engine: &[i16]) -> PcmScore {
    let side = |pcm: &[i16], gain: f64| -> Vec<f64> {
        pcm.as_chunks::<2>()
            .0
            .iter()
            .map(|s| (f64::from(s[0]) + f64::from(s[1])) * 0.5 / gain)
            .collect()
    };
    let r = side(retail, MEDNAFEN_RECORD_GAIN);
    let e = side(engine, 1.0);
    let energies = Energy::new(&e);
    let mut corrs = Vec::new();
    let mut residuals = Vec::new();
    let mut lags = Vec::new();
    let (mut re, mut ee) = (0.0, 0.0);
    let mut center: Option<i64> = None;
    let span = r.len().min(e.len());
    // The first window is skipped: a negative lag cannot reach before sample 0,
    // and the recording's own rate converter is still settling there.
    for start in (WINDOW..span.saturating_sub(WINDOW)).step_by(WINDOW) {
        let a = &r[start..start + WINDOW];
        let energy: f64 = a.iter().map(|x| x * x).sum();
        if (energy / WINDOW as f64).sqrt() < SILENT_RMS {
            continue;
        }
        let (mid, reach) = center.map_or((0, FIRST_SEARCH), |c| (c, NEXT_SEARCH));
        // The first window's search is subsampled: a track's low end carries
        // the lag, and it is re-read in full around the winner next window.
        let stride = if center.is_some() { 1 } else { 2 };
        let at = |lag: i64| -> Option<&[f64]> {
            let s = start as i64 + lag;
            (s >= 0).then(|| e.get(s as usize..s as usize + WINDOW))?
        };
        let over = |lag: i64| energies.over(start as i64 + lag, (start + WINDOW) as i64 + lag);
        let lags_tried: Vec<i64> = if center.is_some() {
            (mid - reach..=mid + reach).collect()
        } else {
            let s = start as i64;
            contenders(a, &e, (s + mid - reach, s + mid + reach), stride, |k| {
                at(k - s).map(|_| (energy * over(k - s) + 1e-9).sqrt())
            })
            .into_iter()
            .map(|k| k - s)
            .collect()
        };
        let mut best: Option<(f64, i64)> = None;
        for lag in lags_tried {
            let Some(b) = at(lag) else { continue };
            let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
            let eb = over(lag);
            let c = dot / (energy * eb + 1e-9).sqrt();
            if best.is_none_or(|(k, _)| c > k) {
                best = Some((c, lag));
            }
        }
        let Some((c, lag)) = best else { break };
        let b = at(lag).expect("searched above");
        let resid: f64 = a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum();
        corrs.push(c);
        residuals.push(10.0 * (resid / energy + 1e-9).log10());
        lags.push(lag);
        re += energy;
        ee += b.iter().map(|y| y * y).sum::<f64>();
        // Only a window that found the music steers the next one's search.
        center = (c > CENTER_MIN_CORR).then_some(lag);
    }
    if corrs.is_empty() {
        return PcmScore::default();
    }
    let windows = corrs.len();
    let pick = |v: &mut Vec<f64>, q: f64| {
        v.sort_by(f64::total_cmp);
        v[((v.len() - 1) as f64 * q) as usize]
    };
    lags.sort_unstable();
    PcmScore {
        corr_p10: pick(&mut corrs, 0.1),
        corr_median: pick(&mut corrs, 0.5),
        level_db: 10.0 * (re / ee.max(1.0)).log10(),
        residual_db: pick(&mut residuals, 0.5),
        lag: lags[lags.len() / 2],
        windows,
    }
}

fn read_position(state: &Path, extracted: &Path) -> Result<(RetailSeqPosition, Vec<u8>)> {
    let host = SceneHost::open_extracted(extracted)?;
    let bank = TrackBank::load(&host);
    let st = psx_mednafen::SaveState::from_path(state)?;
    let ram = st.main_ram()?.to_vec();
    let audio = RetailAudio::from_ram(&ram, &bank, None);
    let slot = audio.music_slot().context("no open sequence")?;
    let track = slot.track.context("slot holds no known track")?;
    let bytes = host
        .music_bank_entry_bytes(track)?
        .context("track has no bank entry")?;
    let pos = retail_position(&ram, &bank, &bytes)?;
    Ok((pos, bytes.to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cast whose second half keys a vsync late against retail's fits one
    /// offset to one half; the piecewise score finds each half's own shift.
    #[test]
    fn the_piecewise_fit_finds_a_shift_that_changes_partway() {
        let v = RETAIL_VSYNC_SAMPLES;
        let n = 8 * WINDOW;
        let mut seed = 1u32;
        let mut noise = || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            ((seed >> 16) as i32 - 0x8000) as i16 / 4
        };
        // Noise run through an eight-tap average: a waveform with some width
        // to its correlation peak, as a cue's has.
        let raw: Vec<i32> = (0..n + 8).map(|_| i32::from(noise())).collect();
        let src: Vec<i16> = (0..n)
            .map(|t| (raw[t..t + 8].iter().sum::<i32>() / 4) as i16)
            .collect();
        let (late, cut) = (v as usize, n / 2);
        let mut retail = vec![0i16; n * 2];
        let mut cast = vec![0i16; n * 2];
        for t in 0..n {
            let r = (f64::from(src[t]) * MEDNAFEN_RECORD_GAIN) as i16;
            retail[2 * t] = r;
            retail[2 * t + 1] = r;
            // The engine's cue at `t` holds retail's at `t` before the cut and
            // retail's at `t - late` past it: its sound a vsync late.
            let e = if t < cut {
                src[t]
            } else {
                src[t.saturating_sub(late)]
            };
            cast[2 * t] = e;
            cast[2 * t + 1] = e;
        }
        let track = vec![0i16; n * 2];
        let p = piece_cast_score(&retail, &track, &cast, 0, 0, None, v);
        assert!(p.windows >= 6, "{p:?}");
        assert!(p.corr_median > 0.99, "{p:?}");
        assert!(p.corr_at_offset < 0.5, "{p:?}");
        assert!(p.lag_mean_vsyncs > 0.3 && p.lag_mean_vsyncs < 0.7, "{p:?}");
        assert!((p.lag_max_vsyncs.abs() - 1.0).abs() < 0.01, "{p:?}");
    }

    /// The `.drive` sidecar's last run of waiting ticks is the wait the voice
    /// follows; a recording that never waited has none.
    #[test]
    fn the_drive_sidecar_names_the_last_wait() {
        assert_eq!(cast_drive_wait("0\n0\n1\n1\n1\n0\n"), Some((2, 3)));
        assert_eq!(cast_drive_wait("1\n1\n0\n0\n1\n0\n"), Some((4, 1)));
        assert_eq!(cast_drive_wait("1\n1\n"), Some((0, 2)));
        assert_eq!(cast_drive_wait("0\n0\n"), None);
        assert_eq!(cast_drive_wait(""), None);
    }

    /// The voice past the wait is found wherever the window puts it: a cast
    /// whose voice retail started `held` vsyncs sooner fits at that shift.
    #[test]
    fn the_voice_after_a_wait_fits_inside_the_window() {
        let n = 4 * SPU_INTERNAL_RATE as usize;
        let tone = |t: usize| ((t as f64 * 0.05).sin() * (t as f64 * 0.0007).cos() * 8000.0) as i16;
        let (split, held, early) = (20_000usize, 20usize, 7_000usize);
        // Engine: the voice from `split + early`; retail: from `split`.
        let mut cast = vec![0i16; n * 2];
        let mut retail = vec![0i16; n * 2];
        for t in 0..n - split - early {
            let v = tone(t);
            cast[(split + early + t) * 2] = v;
            cast[(split + early + t) * 2 + 1] = v;
            let r = (f64::from(v) * MEDNAFEN_RECORD_GAIN) as i16;
            retail[(split + t) * 2] = r;
            retail[(split + t) * 2 + 1] = r;
        }
        let track = vec![0i16; n * 2];
        let (got, window) = fit_cast_offset_after_wait(&retail, &track, &cast, 0, 0, split, held);
        assert_eq!(got, -(early as i64));
        assert!(window.0 <= got && got <= window.1);
    }

    #[test]
    fn the_duck_ramps_from_the_states_own_level() {
        // The engine ramps 215 -> 161 a unit a vsync; a state taken at 192
        // reaches 161 in 31 vsyncs, as `zenoir_summon_mid_cast` does.
        let engine: Vec<u8> = (161..=215)
            .rev()
            .chain(std::iter::repeat_n(161, 20))
            .collect();
        let v = duck_schedule(&engine, 192, 0, RETAIL_VSYNC_SAMPLES);
        assert_eq!(v[0], 96);
        assert_eq!(v[31], 80);
        assert_eq!(*v.last().unwrap(), 80);
        // At the engine's own start the schedule is the engine's level halved.
        let same = duck_schedule(&engine, 215, 0, RETAIL_VSYNC_SAMPLES);
        assert!(same.iter().zip(&engine).all(|(v, l)| *v == l >> 1));
    }

    /// Two voices of one looped tone at one pitch, one keyed `737` samples on.
    #[test]
    fn a_held_voices_lag_is_the_samples_between_its_key_ons() {
        let mut spu = Spu::new();
        // Forty blocks, the first a loop start and the last its repeat.
        let mut tone = vec![0u8; 40 * 16];
        tone[1] = 4;
        tone[39 * 16 + 1] = 3;
        spu.ram.set_transfer_start_bytes(0x1000);
        spu.ram.write(&tone);
        let v = &mut spu.voices[0];
        v.start_addr = 0x1000;
        v.pitch = 0x400;
        v.adsr_cfg = AdsrConfig::from_words(0x80FF, 0x5FCD);
        v.key_on(&spu.ram);
        let mut late = v.clone();
        for _ in 0..5000 {
            v.tick(&spu.ram);
        }
        for _ in 0..5000 - 737 {
            late.tick(&spu.ram);
        }
        let v = &spu.voices[0];
        let lag = voice_lag((v, &spu.ram), (&late, &spu.ram)).unwrap();
        assert!((lag + 737).abs() <= 4, "{lag}");
        let lag = voice_lag((&late, &spu.ram), (v, &spu.ram)).unwrap();
        assert!((lag - 737).abs() <= 4, "{lag}");
    }

    #[test]
    fn a_resumed_voice_lands_on_the_tracks_lag() {
        let mut pcm = vec![0i16; 12];
        mix_at_lag(&mut pcm, &[1, 2, 3, 4, 5, 6], -1);
        assert_eq!(
            &pcm[..6],
            &[3, 4, 5, 6, 0, 0],
            "frame 0 falls before sample 0"
        );
        let mut pcm = vec![0i16; 6];
        mix_at_lag(&mut pcm, &[1, 2, 3, 4, 5, 6], 2);
        assert_eq!(pcm, [0, 0, 0, 0, 1, 2], "the rest runs off the end");
    }

    /// A cast whose sounds land two vsyncs ahead of the state's instant is out
    /// of a one-vsync reach and inside a step-`3` frame's.
    #[test]
    fn the_duck_names_the_states_tick_only_mid_ramp() {
        let ramp = [200, 199, 198, 197, 196, 195, 194, 193];
        assert_eq!(duck_anchor_tick(&ramp, 195), Some(5));
        assert_eq!(duck_anchor_tick(&ramp, 215), None, "not on the ramp");
        let rest = [213, 212, 211, 210, 210, 210];
        assert_eq!(
            duck_anchor_tick(&rest, 210),
            None,
            "a level the ramp rests on"
        );
        assert_eq!(duck_anchor_tick(&rest, 212), Some(1));
        assert_eq!(duck_anchor_tick(&[215; 8], 215), None, "no ramp");
        // A step-`3` ramp holds each value a frame and steps over `195`.
        let step3 = [200, 200, 200, 197, 197, 197, 194, 194, 194, 191];
        assert_eq!(duck_anchor_tick(&step3, 195), Some(6));
        assert_eq!(duck_anchor_tick(&step3, 197), Some(3));
    }

    #[test]
    fn the_cast_offset_reaches_a_frame_step() {
        let n = 20_000;
        let early = 1400usize;
        // A click train no shorter shift can mimic: sparse, irregular bursts.
        let burst = |at: usize, len: usize| -> Vec<i16> {
            let mut v = vec![0i16; len * 2];
            for (k, &p) in [300usize, 2100, 4700, 7300, 9900, 12_800, 15_100]
                .iter()
                .enumerate()
            {
                for j in 0..400 {
                    let t = p + j + at;
                    if t < len {
                        let x = ((j as f64) * (0.05 + k as f64 * 0.013)).sin() * 6000.0;
                        v[t * 2] = x as i16;
                        v[t * 2 + 1] = x as i16;
                    }
                }
            }
            v
        };
        // Retail hears each burst at `p`, the engine's recording has it at
        // `p + early`: the cast sits `early` samples late, offset `-early`.
        let retail: Vec<i16> = burst(0, n)
            .iter()
            .map(|&x| (f64::from(x) * MEDNAFEN_RECORD_GAIN) as i16)
            .collect();
        let cast = burst(early, n);
        let track = vec![0i16; n * 2];
        let near = fit_cast_offset(&retail, &track, &cast, 0, 0, 1);
        let far = fit_cast_offset(&retail, &track, &cast, 0, 0, 3);
        assert!(
            (far + early as i64).abs() <= 1,
            "step reach finds it: {far}"
        );
        assert!(
            near.abs() <= RETAIL_VSYNC_SAMPLES as i64,
            "one vsync stays inside: {near}"
        );
        assert!((near + early as i64).abs() > 100, "and misses it: {near}");
    }
    fn tone(n: usize, gain: f64, shift: usize) -> Vec<i16> {
        (0..n)
            .flat_map(|i| {
                let t = (i + shift) as f64;
                // Two inharmonic tones: one lag wins outright.
                let v = (t * 0.031).sin() * 2000.0 + (t * 0.0471).sin() * 1500.0;
                let s = (v * gain) as i16;
                [s, s]
            })
            .collect()
    }

    #[test]
    fn the_score_finds_the_lag_and_divides_the_recorders_gain_out() {
        let retail = tone(88_200, MEDNAFEN_RECORD_GAIN, 0);
        // `engine[k - 1000] == retail[k]`: the engine sounds 1000 samples early.
        let s = score_window(&retail, &tone(88_200, 1.0, 1000));
        assert!(s.corr_median > 0.999, "{s:?}");
        assert!(s.level_db.abs() < 0.05, "{s:?}");
        assert_eq!(s.lag, -1000, "{s:?}");
    }

    #[test]
    fn a_louder_engine_reads_as_a_negative_level() {
        let retail = tone(88_200, MEDNAFEN_RECORD_GAIN, 0);
        let engine = tone(88_200, 1.25, 0);
        let s = score_window(&retail, &engine);
        assert!((s.level_db + 1.94).abs() < 0.05, "{s:?}");
    }

    #[test]
    fn a_silent_retail_window_scores_nothing() {
        let s = score_window(&vec![0; 176_400], &tone(88_200, 1.0, 0));
        assert_eq!(s.windows, 0);
    }
}
