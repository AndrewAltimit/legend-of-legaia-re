//! Disc + library-gated: every sounding sequence voice of every retail
//! save state in the library (pitch register, ADSR words, left / right
//! volume, reverb send) is one the engine's sequencer programs for the same
//! track at the same sequence volume.
//!
//! A state freezes one SPU cycle, so the comparison is a membership
//! test, not a frame alignment: for each retail voice a sequence owns
//! (libsnd note record `+0x10`, the owner key `seq | track << 8`, anything
//! but the cue slot `0x21`) with a live envelope, some engine voice over a
//! pinned trace of the same track carries the identical
//! `(pitch, adsr, vol_left, vol_right, reverb_send)`. That pins, at once,
//! the pitch law, the tone ADSR words, the whole `FUN_80067550` volume chain
//! (CC7 folded into the velocity, the sequence volume, three pan stages, the
//! square taper), libsnd's mono fold and the per-tone reverb send - against
//! retail's register values (mednafen's sweep `Current` halved; see
//! `psx_mednafen::spu`).
//!
//! Everything the engine needs is read off the state, not off the scenario's
//! scene label:
//!
//! - **the track** - the owner key's sequence record
//!   (`*(0x801CD2C0 + seq * 4) + track * 0xB0`) holds the sequence start at
//!   `+0x04`; the `music_01` entry whose SEQ carries those bytes, and whose
//!   VAB header matches the one installed in the note's VAB slot (two tracks
//!   share one score), is the track;
//! - **the sequence volume** - the record's `+0x58`, which a summon duck
//!   lowers;
//! - **mono** - `_DAT_801CE330`.
//!
//! The same states pin the duck law: each playing record's `+0x58` is the
//! applied audio level `DAT_8007B6EC` halved, the volume
//! `legaia_engine_audio::duck::ducked_master_vol` hands the sequencer for
//! that level.
//!
//! The engine trace is long enough to sound every note of the longest
//! track. A state captured while a duck is still ramping reads its voices one
//! step behind the record's volume (the SPU registers trail the shadow
//! registers `FUN_80067E9C` writes by one flush), so a ducked record also
//! accepts the neighbouring volume; an un-ducked one does not. A record a
//! timed release is lowering (`+0x9C` its length, `+0xA0` what is left) is
//! held to the port's own slide run to the same tick.
//!
//! A mednafen state carries the SPU's envelopes, so its voices are held one by
//! one. PCSX-Redux keeps the registers as the CPU last wrote them (compared
//! here once a flush has carried libsnd's shadow registers into them) but no
//! envelope on the emulated clock: libsnd reads a level that never falls, and
//! goes on bending and re-panning a voice a console finds silent. Such a voice
//! ends on a pitch and pan no sounding note has. They are counted as
//! `outlived`, held to the tone words and the send unless both its levels are
//! 0 (a note of the track before), and kept under one voice in a hundred.
//!
//! Skip-pass: `LEGAIA_DISC_BIN` unset, `extracted/` or the save library
//! missing.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use legaia_engine_audio::duck::ducked_master_vol;
use legaia_engine_audio::sequencer::RETAIL_BGM_SEQ_VOL;
use legaia_engine_session::native::NativeSession;
use legaia_engine_session::session::BootConfig;
use legaia_parity::audio_trace_oracle::{
    build_pinned_track_trace, load_runtime_audio_trace_from_save, pinned_track_trace,
};
use psx_mednafen::SaveState;
use psx_ram_image::ScenarioManifest;
use psx_ram_image::scenarios::library_backup_for;

fn first_dir(cands: &[&str], probe: &str) -> Option<PathBuf> {
    cands
        .iter()
        .map(PathBuf::from)
        .find(|d| d.join(probe).exists())
}

/// The trace cap: ten minutes at 60 Hz. Each trace stops once its track has
/// looped, so every note of the score sounds somewhere in it.
const FRAMES: u64 = 36_000;

/// The cap of a trace that plays on: half an hour.
const LONG_FRAMES: u64 = 108_000;

/// States made on a patched disc.
const PATCHED: [&str; 3] = ["delilas_", "shiny_refactor_", "resident_patch"];

/// The `music_01` id range searched for a state's track.
const TRACK_IDS: std::ops::RangeInclusive<u16> = 2000..=2120;

type VoiceKey = (
    Option<u16>,
    Option<u32>,
    Option<i16>,
    Option<i16>,
    Option<bool>,
);

/// A retail state's RAM and its voices: `Some` where the voice sounds.
struct RetailVoices {
    ram: Vec<u8>,
    voices: Vec<Option<VoiceKey>>,
    /// The registers hold the voice's own keying. PCSX-Redux keeps no level
    /// of its own on the emulated clock, so its states go by libsnd's records,
    /// which a vsync's update can leave one flush ahead of the registers.
    flushed: Vec<bool>,
    /// The state carries the SPU's envelopes, so a voice listed does sound.
    envelopes: bool,
}

fn word(ram: &[u8], va: u32) -> u16 {
    let o = (va & 0x1F_FFFF) as usize;
    u16::from_le_bytes([ram[o], ram[o + 1]])
}

fn mednafen_voices(path: &Path) -> Option<RetailVoices> {
    let state = SaveState::from_path(path).ok()?;
    let ram = state.main_ram().ok()?.to_vec();
    let retail = load_runtime_audio_trace_from_save(path).expect("retail SPU");
    let voices: Vec<_> = retail
        .voices
        .iter()
        .map(|v| {
            (v.env_level.unwrap_or(0) > 0).then_some((
                v.pitch,
                v.adsr_control,
                v.vol_left,
                v.vol_right,
                v.reverb_send,
            ))
        })
        .collect();
    let flushed = vec![true; voices.len()];
    Some(RetailVoices {
        ram,
        voices,
        flushed,
        envelopes: true,
    })
}

/// The registers as the CPU last wrote them, and libsnd's own record of the
/// level each voice was last read at (`0x801CDB50 + voice * 0x36`, `+0x06`).
fn pcsx_voices(path: &Path) -> Option<RetailVoices> {
    let bytes = std::fs::read(path).ok()?;
    let payload = psx_pcsx_redux::sstate_payload(&bytes).ok()?;
    let spu = psx_pcsx_redux::SpuView::from_payload(&payload)?;
    let ram = psx_pcsx_redux::SaveState::from_sstate_bytes_structural(&bytes)
        .ok()?
        .main_ram()
        .to_vec();
    let eon = u32::from(spu.port(0x1F80_1D98)?) | u32::from(spu.port(0x1F80_1D9A)?) << 16;
    let mut voices = Vec::new();
    let mut flushed = Vec::new();
    for v in 0..24u32 {
        let reg = |at: u32| spu.port(0x1F80_1C00 + v * 16 + at);
        let shadow = |at: u32| word(&ram, 0x801C_E080 + v * 16 + at);
        voices.push((word(&ram, 0x801C_DB50 + v * 0x36 + 6) > 0).then_some((
            reg(4),
            Some(u32::from(reg(8)?) | u32::from(reg(0xA)?) << 16),
            reg(0).map(|x| x as i16),
            reg(2).map(|x| x as i16),
            Some(eon >> v & 1 != 0),
        )));
        flushed.push(
            [0, 2, 4, 6, 8, 0xA]
                .iter()
                .all(|&a| reg(a) == Some(shadow(a))),
        );
    }
    Some(RetailVoices {
        ram,
        voices,
        flushed,
        envelopes: false,
    })
}

/// The sequence volume the port's own timed release stands at when it has as
/// many ticks left as the sequence record at `record`; `None` with no release
/// armed there.
fn slid(ram: &[u8], record: u32) -> Option<u8> {
    use legaia_engine_audio::seq_calc::{SeqChannel, SlideDir, set_decrescendo, volume_slide_tick};
    let long =
        |at: u32| i32::from(word(ram, record + at)) | i32::from(word(ram, record + at + 2)) << 16;
    let (amount, ticks, left) = (word(ram, record + 0x48) as i16, long(0x9C), long(0xA0));
    if ticks <= 0 || !(0..=ticks).contains(&left) {
        return None;
    }
    let mut vol = u16::from(ducked_master_vol(RETAIL_BGM_SEQ_VOL, 215));
    let mut ch = SeqChannel {
        vol: (vol, vol),
        ..Default::default()
    };
    set_decrescendo(&mut ch, amount, ticks);
    while ch.slide_remaining > left {
        if let Some((l, _)) = volume_slide_tick(&mut ch, SlideDir::Down, (vol, vol)).commit {
            vol = l;
        }
    }
    u8::try_from(vol).ok()
}

/// Threads the states are shared between.
const THREADS: usize = 4;

/// What the check counts, over one state or all of them.
#[derive(Default)]
struct Counts {
    keyed: usize,
    stale: usize,
    dropped: usize,
    later: usize,
    outlived: usize,
    stopped: usize,
    checked: usize,
    levels_checked: usize,
    states: usize,
    misses: Vec<String>,
}

impl Counts {
    fn add(&mut self, o: Self) {
        self.keyed += o.keyed;
        self.stale += o.stale;
        self.dropped += o.dropped;
        self.later += o.later;
        self.outlived += o.outlived;
        self.stopped += o.stopped;
        self.checked += o.checked;
        self.levels_checked += o.levels_checked;
        self.states += o.states;
        self.misses.extend(o.misses);
    }
}

type Voices = Arc<BTreeSet<VoiceKey>>;

/// Every voice the engine programs for a track at a sequence volume, traced the
/// first time it is asked for: the stereo registers and their mono fold.
///
/// A score's events drift against the vsync from one pass of it to the next, and
/// a vsync keeps the last of the volumes its events write: a `long` trace plays
/// on past the second loop.
#[derive(Default)]
struct Programs {
    #[allow(clippy::type_complexity)]
    held: Mutex<BTreeMap<(u16, u8, bool), Arc<OnceLock<[Voices; 2]>>>>,
}

impl Programs {
    fn of(&self, session: &NativeSession, id: u16, vol: u8, mono: bool, long: bool) -> Voices {
        let slot = Arc::clone(
            self.held
                .lock()
                .unwrap()
                .entry((id, vol, long))
                .or_default(),
        );
        let traced = slot.get_or_init(|| {
            let frames = if long { LONG_FRAMES } else { FRAMES };
            let trace = build_pinned_track_trace(session, id, vol, frames, !long)
                .expect("engine trace")
                .unwrap_or_default();
            let stereo: BTreeSet<VoiceKey> = trace
                .iter()
                .flat_map(|f| f.voices.iter())
                .filter(|v| v.active && v.env_level.unwrap_or(0) > 0)
                .map(|v| {
                    (
                        v.pitch,
                        v.adsr_control,
                        v.vol_left,
                        v.vol_right,
                        v.reverb_send,
                    )
                })
                .collect();
            let folded = stereo.iter().map(|&(pitch, adsr, l, r, send)| {
                let m = l.max(r);
                (pitch, adsr, m, m, send)
            });
            [Arc::new(folded.collect()), Arc::new(stereo)]
        });
        Arc::clone(&traced[usize::from(!mono)])
    }
}

/// Hold every sequence voice of one retail state to the engine's.
fn check_state(
    label: &str,
    state: RetailVoices,
    tracks: &[(u16, Arc<Vec<u8>>)],
    session: &NativeSession,
    programs: &Programs,
) -> Counts {
    let RetailVoices {
        ram,
        voices: retail,
        flushed,
        envelopes,
    } = state;
    let mut out = Counts::default();
    let at = |va: u32| (va & 0x1F_FFFF) as usize;
    let rd16 = |va: u32| u16::from_le_bytes([ram[at(va)], ram[at(va) + 1]]);
    let rd32 = |va: u32| {
        let o = at(va);
        u32::from_le_bytes([ram[o], ram[o + 1], ram[o + 2], ram[o + 3]])
    };
    let mono = rd16(0x801C_E330) == 1;

    let mut by_owner = BTreeMap::<u16, Vec<usize>>::new();
    for (i, v) in retail.iter().enumerate() {
        let owner = rd16(0x801C_DB50 + i as u32 * 0x36 + 0x10);
        if v.is_some() && owner != 0x21 && owner != 0xFFFF {
            by_owner.entry(owner).or_default().push(i);
        }
    }
    if by_owner.is_empty() {
        return out;
    }
    out.states += 1;
    for (&owner, voices) in &by_owner {
        let record = rd32(0x801C_D2C0 + u32::from(owner & 0xFF) * 4)
            .wrapping_add(u32::from(owner >> 8) * 0xB0);
        let start = at(rd32(record + 4));
        let score = &ram[start..(start + 24).min(ram.len())];
        let vab_slot = u32::from(rd16(0x801C_DB50 + voices[0] as u32 * 0x36 + 0x18));
        let hdr = at(rd32(0x8009_1508 + vab_slot * 12));
        let vab_size = &ram[hdr + 12..hdr + 0x20];
        let Some(id) = tracks
            .iter()
            .filter(|(_, b)| score.len() == 24 && b.windows(24).any(|w| w == score))
            .find(|(_, b)| {
                b.windows(4)
                    .position(|w| w == b"pBAV")
                    .and_then(|p| b.get(p + 12..p + 0x20))
                    == Some(vab_size)
            })
            .map(|(id, _)| *id)
        else {
            out.misses.push(format!(
                "{}: owner {owner:#06x} plays no known track",
                label
            ));
            continue;
        };
        // A stopped track (`+0x98` with its play bit clear) is at volume 0,
        // whatever its slide had left, and strikes nothing.
        if rd16(record + 0x98) & 1 == 0 {
            out.stopped += voices.len();
            continue;
        }
        let vol = rd16(record + 0x58).min(127) as u8;
        // The duck law: the record's volume is the applied audio level
        // `DAT_8007B6EC` halved, which is what the port's duck hands the
        // sequencer for the same level.
        let level = rd32(0x8007_B6EC) as i32;
        if (0..=255).contains(&level) {
            out.levels_checked += 1;
            let want = ducked_master_vol(RETAIL_BGM_SEQ_VOL, level as u8);
            if want != vol && slid(&ram, record) != Some(vol) {
                out.misses.push(format!(
                    "{}: owner {owner:#06x} record volume {vol}, the port's duck gives \
                     {want} for applied level {level}",
                    label
                ));
            }
        }
        let near = programs.of(session, id, vol, mono, false);
        // The neighbouring volumes of a ducked record, for a voice it needs them for.
        let neighbours = || {
            [vol.saturating_sub(1), (vol + 1).min(127)]
                .into_iter()
                .filter(|_| vol != RETAIL_BGM_SEQ_VOL)
                .map(|v| programs.of(session, id, v, mono, false))
        };
        for &i in voices {
            out.keyed += 1;
            if !flushed[i] {
                out.stale += 1;
                continue;
            }
            let key = retail[i].expect("sounding");
            out.checked += 1;
            // Voice 0's staged ADSR2 is what a dropped layer's stray store
            // zeroes (`0x80066D74`); the rest of its keying stands.
            let struck = |s: &BTreeSet<VoiceKey>| {
                i == 0
                    && key.1.is_some_and(|a| a >> 16 == 0)
                    && s.iter().any(|k| {
                        (k.0, k.2, k.3, k.4) == (key.0, key.2, key.3, key.4)
                            && k.1.map(|a| a & 0xFFFF) == key.1
                    })
            };
            if near.contains(&key) || neighbours().any(|s| s.contains(&key)) {
                continue;
            }
            if struck(&near) || neighbours().any(|s| struck(&s)) {
                out.dropped += 1;
                continue;
            }
            let long = programs.of(session, id, vol, mono, true);
            if long.contains(&key) || struck(&long) {
                out.later += 1;
            } else if !envelopes
                && ((key.2, key.3) == (Some(0), Some(0))
                    || long.iter().any(|k| (k.1, k.4) == (key.1, key.4)))
            {
                out.outlived += 1;
            } else {
                out.misses.push(format!(
                    "{} voice {i}: retail {key:?} is no voice the engine programs for \
                     {id} at sequence volume {vol} (mono {mono})",
                    label
                ));
            }
        }
    }
    out
}

/// The traces the check reads are made with nothing mixed; every frame of one
/// is the frame a mixed one has, the loop points aside.
#[test]
fn a_trace_reads_the_same_with_and_without_its_sound() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(extracted) = first_dir(
        &["extracted", "../extracted", "../../extracted"],
        "PROT.DAT",
    ) else {
        eprintln!("[skip] extracted/ missing");
        return;
    };
    let session = open_session(&extracted);
    let mut sounded = 0;
    for id in [2001, 2016, 2032, 2048, 2064, 2080] {
        let trace = |mixed| {
            let mut trace = pinned_track_trace(&session, id, 107, 3_000, true, mixed)
                .expect("engine trace")
                .unwrap_or_default();
            for v in trace.iter_mut().flat_map(|f| &mut f.voices) {
                v.loop_addr = None;
            }
            trace
        };
        let (silent, mixed) = (trace(false), trace(true));
        assert_eq!(silent.len(), mixed.len());
        for (s, m) in silent.iter().zip(&mixed) {
            assert_eq!(format!("{s:?}"), format!("{m:?}"), "track {id}");
            sounded += usize::from(s.active_voice_mask != 0);
        }
    }
    eprintln!("[ran] {sounded} sounding frames");
    assert!(sounded > 5_000, "{sounded}");
}

fn open_session(extracted: &Path) -> NativeSession {
    let config = BootConfig {
        scene: "town01".into(),
        enable_audio: false,
    };
    NativeSession::open(extracted, &config).expect("open session")
}

#[test]
fn retail_sequence_voices_match_the_engine_register_for_register() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(extracted) = first_dir(
        &["extracted", "../extracted", "../../extracted"],
        "PROT.DAT",
    ) else {
        eprintln!("[skip] extracted/ missing");
        return;
    };
    let Some(root) = first_dir(&[".", "..", "../.."], "scripts/scenarios.toml") else {
        eprintln!("[skip] scripts/scenarios.toml missing");
        return;
    };
    let lib = root.join("saves/library");
    if !lib.join("mednafen").is_dir() {
        eprintln!("[skip] saves/library/mednafen missing");
        return;
    }
    let manifest = ScenarioManifest::from_path(root.join("scripts/scenarios.toml")).unwrap();
    let host = &open_session(&extracted).host;
    let tracks: Vec<(u16, Arc<Vec<u8>>)> = TRACK_IDS
        .filter_map(|id| Some((id, host.music_bank_entry_bytes(id).ok()??)))
        .collect();

    let programs = Programs::default();
    // The states are apart from one another; each thread takes the next.
    let next = AtomicUsize::new(0);
    let mut counts: Vec<(usize, Counts)> = std::thread::scope(|scope| {
        let work = || {
            // A session is one thread's.
            let session = open_session(&extracted);
            let mut done = Vec::new();
            loop {
                let n = next.fetch_add(1, Ordering::Relaxed);
                let Some(scn) = manifest.scenarios.get(n) else {
                    return done;
                };
                if !PATCHED.iter().any(|p| scn.label.starts_with(p)) {
                    let state = manifest
                        .library_save_path(scn, &lib)
                        .filter(|p| p.exists())
                        .and_then(|p| mednafen_voices(&p))
                        .or_else(|| {
                            let fp = scn.backup_fingerprint.as_deref()?;
                            pcsx_voices(&library_backup_for("pcsx-redux", &lib, fp)?)
                        });
                    if let Some(state) = state {
                        done.push((
                            n,
                            check_state(&scn.label, state, &tracks, &session, &programs),
                        ));
                    }
                }
            }
        };
        let threads: Vec<_> = (0..THREADS).map(|_| scope.spawn(work)).collect();
        threads
            .into_iter()
            .flat_map(|t| t.join().expect("a state's check"))
            .collect()
    });
    counts.sort_by_key(|(n, _)| *n);
    let mut total = Counts::default();
    for (_, c) in counts {
        total.add(c);
    }
    let Counts {
        keyed,
        stale,
        dropped,
        later,
        outlived,
        stopped,
        checked,
        levels_checked,
        states,
        misses,
    } = total;
    eprintln!(
        "[ran] {checked} of {keyed} sequence voices ({stale} between two flushes, \
         {later} off a later pass, {dropped} behind a dropped layer, {outlived} outlived, {stopped} of a stopped track) over {states} states, \
         {levels_checked} duck levels, {} unmatched",
        misses.len()
    );
    assert!(misses.is_empty(), "{misses:#?}");
    assert!(
        outlived * 100 <= checked,
        "{outlived} of {checked} outlived"
    );
}
