//! Every cue keyed both ways in one library state: retail's drainer run off the
//! state's RAM, and the port's director seeded into the state.
//!
//! `FUN_80016B6C` is run in `crates/retail-exec` with one ring slot armed, up to its
//! first call past the ring walk. What it staged is read from libsnd's shadow
//! registers: each keyed voice's level pair, pitch and ADSR, which between them name
//! the tone. The engine's side keys the same ring id through its audio director
//! (`AudioDirector::fire_ring_now`) and reads the SPU. A row that differs is a cue that
//! sounds different: the wrong bank open, the wrong tone, the wrong level. See
//! `docs/subsystems/audio/differentials.md`, "The cue differential".

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result};
use legaia_engine_audio::AudioSink;
use legaia_engine_session::session::BootSession;
use psx_ram_image::ScenarioManifest;
use psx_retail_exec::{Cpu, GP, RA, RETURN_SENTINEL, Stop};

use crate::audio_sweep::{EngineAudio, excluded_state};
use crate::retail_compare::{
    CorpusEntry, RetailObs, StateClass, enumerate_corpus, read_retail, run_engine_listening_with,
};

const DRAINER: u32 = 0x8001_6B6C;
/// The drainer's first call past the ring walk: here the run stops.
const PAST_THE_RING: u32 = 0x8001_822C;
const ACTOR_TABLE: u32 = 0x801C_9370;
const RING_IDS: u32 = 0x8007_B6D8;
const RING_TIMERS: u32 = 0x8007_C338;
/// The stream gate the walk sits behind: `0x80016BC0..0x80016BD4`.
const STREAM_A: u32 = 0x8007_BABC;
const STREAM_B: u32 = 0x8007_BAA0;
const GP_VALUE: u32 = 0x8007_B318;
const GP_STREAM_BUSY: u32 = 0x550;
const GP_ONE_SHOT: u32 = 0x4BC;
const GP_HELD: u32 = 0x5D0;
const GP_DEBUG: u32 = 0x3B8;
const GP_DEBUG_DRAW: u32 = 0x3B4;
const GP_RUNTIME_BANK: u32 = 0x5B8;
const KEY_ON_LO: u32 = 0x801C_DB48;
const REVERB_ON_LO: u32 = 0x801C_DB4C;
/// The reverb work area's first byte in sound RAM (`mBASE` `0xF204`).
const REVERB_WORK_AREA: usize = 0x7_9020;
const SHADOW_REGS: u32 = 0x801C_E080;
const SEQ_LOCK: u32 = 0x801C_D2B4;
/// The VAB slot records (`0x80091508 + slot * 12`): the header buffer at
/// `+0`, the enable byte at `+0xB`.
const VAB_SLOT_RECORDS: u32 = 0x8009_1508;
/// A one-program VAB's header part less its VAG table: `VabHdr`, the program
/// table and one page of tones.
const VAB_HEAD_LEN: usize = 0x20 + 0x800 + 0x200;
const STATIC_CUES: u16 = 0x64;
const RUNTIME_BASE: u16 = 0x200;
/// The runtime rows read where a bank holds no more.
const RUNTIME_ROWS: u16 = 0x40;

/// One voice a cue keyed: levels, pitch, ADSR, then the sample it plays
/// ([`sample_digest`]) and whether it feeds the reverb.
pub type CueVoice = ((i16, i16), u16, (u16, u16), u32, bool);

/// A digest of the SPU-ADPCM sample that starts at `start` in sound RAM: its
/// 16-byte blocks up to and including the first whose flag byte carries the
/// end bit. `0` for a start outside the RAM. The two sides place a bank at
/// different addresses, so a block's bytes are what can be compared, and with
/// the SPU core sample-exact ([`crate::pcm_retail`]'s `core` channel) equal
/// registers over equal blocks are equal PCM.
///
/// A sample that reaches `work_area` before its end flag runs into the
/// reverb work area, whose bytes are the network's and differ from one
/// instant to the next: the digest closes there on a mark of its own, so two
/// sides agree when their blocks below the area do and both read on into it.
pub fn sample_digest(ram: &[u8], start: usize, work_area: Option<usize>) -> u32 {
    // FNV-1a.
    let mut h = 0x811C_9DC5u32;
    let mut at = start;
    let mut blocks = 0;
    while let Some(block) = ram.get(at..at + 16) {
        if work_area.is_some_and(|w| at >= w) {
            return (h ^ 0xFF).wrapping_mul(0x0100_0193);
        }
        for b in block {
            h = (h ^ u32::from(*b)).wrapping_mul(0x0100_0193);
        }
        blocks += 1;
        // A sample past 64 KiB has no end block where one is expected.
        if block[1] & 1 != 0 || blocks >= 4096 {
            return h;
        }
        at += 16;
    }
    0
}

/// The engine side's ids to key, and what each did.
#[derive(Debug, Clone, Default)]
pub struct CueProbe {
    pub ids: Vec<u16>,
    pub keyed: BTreeMap<u16, Vec<CueVoice>>,
    /// The state's libsnd monaural flag (`_DAT_801CE330 == 1`). Retail folds a
    /// cue voice to its larger side in the key-on chain itself, so its shadow
    /// registers read `L == R`; the port folds at the mix (`Spu::mono`), so its
    /// registers keep the pan, and the probe folds them to compare.
    pub mono: bool,
}

/// Key the probe's ids through the settled session's director.
pub fn probe<S: AudioSink>(session: &mut BootSession<S>, audio: &mut EngineAudio) {
    let Some(mut p) = audio.cue_probe.take() else {
        return;
    };
    if let Some(d) = session.bgm.as_mut() {
        for &id in &p.ids {
            let before: Vec<u32> = d
                .audio()
                .with_spu(|s| s.voices.iter().map(|v| v.key_on_count()).collect());
            d.fire_ring_now(id as i16);
            let keyed = d.audio().with_spu(|s| {
                let mut out: Vec<CueVoice> = s
                    .voices
                    .iter()
                    .zip(&before)
                    .filter(|(v, b)| v.key_on_count() != **b)
                    .map(|(v, _)| {
                        let vols = if p.mono {
                            let m = v.vol_left.max(v.vol_right);
                            (m, m)
                        } else {
                            (v.vol_left, v.vol_right)
                        };
                        (
                            vols,
                            v.pitch,
                            v.adsr_cfg.raw,
                            sample_digest(
                                s.ram.slice(0, u32::MAX),
                                v.start_addr as usize,
                                v.tail_boundary.map(|b| b as usize),
                            ),
                            v.reverb_send,
                        )
                    })
                    .collect();
                out.sort();
                out
            });
            p.keyed.insert(id, keyed);
        }
    }
    audio.cue_probe = Some(p);
}

/// Retail's drainer over a state's RAM.
pub struct RetailDrainer {
    cpu: Cpu,
    snapshot: psx_retail_exec::Memory,
    /// The state's sound RAM, where it carries one.
    spu_ram: Vec<u8>,
}

impl RetailDrainer {
    pub fn new(ram: &[u8], spu_ram: Vec<u8>) -> Self {
        let mut cpu = Cpu::new();
        cpu.mem.load(0x8000_0000, ram);
        cpu.regs.r[GP] = GP_VALUE;
        cpu.step_budget = 2_000_000;
        cpu.hook(PAST_THE_RING, |r, _| r.r[RA] = RETURN_SENTINEL);
        let m = &mut cpu.mem;
        let a = m.rd32(STREAM_A);
        m.wr32(STREAM_B, a);
        m.wr32(SEQ_LOCK, 0);
        for off in [
            GP_STREAM_BUSY,
            GP_ONE_SHOT,
            GP_HELD,
            GP_DEBUG,
            GP_DEBUG_DRAW,
        ] {
            m.wr32(GP_VALUE + off, 0);
        }
        let snapshot = cpu.mem.clone();
        Self {
            cpu,
            snapshot,
            spu_ram,
        }
    }

    /// What ring id `id` stages from a clean slate.
    pub fn key(&mut self, id: u16) -> Result<Vec<CueVoice>> {
        self.cpu.mem = self.snapshot.clone();
        let m = &mut self.cpu.mem;
        for i in 0..4 {
            m.wr16(RING_IDS + i * 2, 0xFFFF);
            m.wr32(RING_TIMERS + i * 4, 1);
        }
        m.wr16(RING_IDS, id);
        m.wr32(RING_TIMERS, 0);
        m.wr32(KEY_ON_LO, 0);
        match self.cpu.call(DRAINER, &[]) {
            Stop::Returned => {}
            other => anyhow::bail!("drainer stopped on {id:#x}: {other:x?}"),
        }
        let m = &mut self.cpu.mem;
        let mask = m.rd32(KEY_ON_LO) & 0xFF_FFFF;
        // The staged reverb-enable mask the key-on chain's tail sets or
        // clears each keyed voice's bit in (`0x80067940..0x800679B4`).
        let eon = u32::from(m.rd16(REVERB_ON_LO)) | u32::from(m.rd16(REVERB_ON_LO + 2)) << 16;
        let mut out: Vec<CueVoice> = (0..24u32)
            .filter(|v| mask & (1 << v) != 0)
            .map(|v| {
                let r = SHADOW_REGS + v * 16;
                (
                    (m.rd16(r) as i16, m.rd16(r + 2) as i16),
                    // The chip's own cap on the step, which the port applies
                    // at the register.
                    m.rd16(r + 4).min(0x4000),
                    (m.rd16(r + 8), m.rd16(r + 0xA)),
                    // The start address register, in 8-byte units.
                    sample_digest(
                        &self.spu_ram,
                        usize::from(m.rd16(r + 6)) << 3,
                        Some(REVERB_WORK_AREA),
                    ),
                    eon & (1 << v) != 0,
                )
            })
            .collect();
        out.sort();
        Ok(out)
    }

    /// The key-on chain's staged inputs as the last voice of the last cue left
    /// them (`0x801CE340..0x801CE360`): the velocity, the bank and program
    /// masters, the tone's volume and the three pan bytes among them.
    pub fn staged(&mut self) -> Vec<u8> {
        (0..0x20)
            .map(|i| self.cpu.mem.rd8(0x801C_E340 + i))
            .collect()
    }

    /// The descriptor row retail's drainer reads for `id`: the static table's
    /// (`DAT_8006F198`) below `0x200`, the current bundle's record 0 from there.
    pub fn row(&mut self, id: u16) -> Vec<u8> {
        let m = &mut self.cpu.mem;
        let at = if id < RUNTIME_BASE {
            0x8006_F198 + u32::from(id) * 8
        } else {
            let bundle = m.rd32(GP_VALUE + GP_RUNTIME_BANK);
            let hdr = i32::from(m.rd16(bundle + 2) as i16);
            bundle
                .wrapping_add(((hdr / 2) * 2) as u32)
                .wrapping_add(u32::from(id - RUNTIME_BASE) * 8)
        };
        (0..8).map(|i| m.rd8(at + i)).collect()
    }

    /// Whether the state has a runtime descriptor bank at all.
    pub fn has_runtime_bank(&mut self) -> bool {
        self.cpu.mem.rd32(GP_VALUE + GP_RUNTIME_BANK) != 0
    }
}

#[derive(Debug, clap::Args)]
pub struct CueDifferentialArgs {
    /// Only labels containing this (comma = any of several). Without it, the
    /// first state of each scene.
    #[arg(long)]
    pub filter: Option<String>,
    /// Lines to print per state.
    #[arg(long, default_value_t = 8)]
    pub keep: usize,
    /// Every matching state, not one per scene.
    #[arg(long)]
    pub all_states: bool,
    /// Battle states, one per formation: the class-2 bank, the formation's two
    /// `monster.snd` banks and `bse.dat` with the categories the state's RAM holds.
    #[arg(long)]
    pub battle: bool,
    /// Beside each differing row, retail's descriptor row and the key-on
    /// chain's staged inputs (`0x801CE340..0x801CE360`) as its last voice left
    /// them.
    #[arg(long)]
    pub staged: bool,
    /// States compared at once; the output is the same at any count.
    #[arg(long, default_value_t = 1)]
    pub jobs: usize,
}

/// The files every comparison of a run reads.
struct Disc {
    extracted: std::path::PathBuf,
    scus: Vec<u8>,
    cdname: legaia_prot::cdname::IndexMap,
}

/// What one state's comparison came to, with its lines as they are printed.
#[derive(Default)]
struct Outcome {
    lines: Vec<String>,
    total: usize,
    same: usize,
    bad_categories: usize,
}

/// A state of the kind this run compares, off its save, with its RAM and sound RAM; `None`
/// for any other.
#[allow(clippy::type_complexity)]
fn load(
    entry: &CorpusEntry,
    disc: &Disc,
    want_battle: bool,
) -> Result<Option<(RetailObs, Vec<u8>, Option<Vec<u8>>)>> {
    let Ok(mut obs) = read_retail(entry, &disc.scus) else {
        return Ok(None);
    };
    obs.settle_on_loaded_scene(&disc.cdname);
    let battle = obs.class == StateClass::Battle;
    // A menu screen keys its cues over the field it froze, and a
    // minigame over its venue: both are seeded as the sweep seeds them.
    if want_battle != battle
        || !(battle
            || matches!(
                obs.class,
                StateClass::Field | StateClass::WorldMap | StateClass::Menu | StateClass::Minigame
            ))
    {
        return Ok(None);
    }
    let (ram, spu_ram) = if entry.emulator == "mednafen" {
        let st = psx_mednafen::SaveState::from_path(&entry.path)?;
        let spu = psx_mednafen::PsxSpu::new(&st)
            .spu_ram_bytes()
            .map(<[u8]>::to_vec);
        (st.main_ram()?.to_vec(), spu)
    } else {
        let (st, _) = psx_pcsx_redux::gpu::load_with_scus(&entry.path, &disc.scus)?;
        let raw = std::fs::read(&entry.path)?;
        let spu = psx_pcsx_redux::sstate_payload(&raw)
            .ok()
            .and_then(|p| psx_pcsx_redux::SpuView::from_payload(&p))
            .map(|v| v.ram);
        (st.main_ram().to_vec(), spu)
    };
    // The front end (no track word yet) runs no field to key over.
    if obs.class == StateClass::Menu && ram[0x7B_AC8..0x7B_ACA] == [0, 0] {
        return Ok(None);
    }
    Ok(Some((obs, ram, spu_ram)))
}

/// The cells naming the battle's monsters.
fn formation(ram: &[u8]) -> &[u8] {
    &ram[0x7B_D0C..0x7B_D10]
}

pub fn run(args: CueDifferentialArgs) -> Result<()> {
    let (m, l, e) = crate::retail_compare::resolve_dirs();
    let manifest = ScenarioManifest::from_path(&m.context("no scripts/scenarios.toml")?)?;
    let library = l.context("no save library")?;
    let extracted = e.context("no extracted disc")?;
    let disc = Disc {
        scus: std::fs::read(extracted.join("SCUS_942.54")).context("read SCUS_942.54")?,
        cdname: legaia_prot::cdname::parse(&extracted.join("CDNAME.TXT"))?,
        extracted,
    };
    let mut entries = enumerate_corpus(&manifest, &library);
    entries.sort_by(|a, b| a.label.cmp(&b.label));
    entries.retain(|entry| {
        !excluded_state(entry)
            && args
                .filter
                .as_deref()
                .is_none_or(|f| f.split(',').any(|p| entry.label.contains(p)))
    });
    // What each state stands for, then the first of each kind, whatever order they were read in.
    let kinds = crate::parallel::parallel_map(&entries, args.jobs, |entry| {
        Ok(load(entry, &disc, args.battle)?.map(|(obs, ram, _)| {
            if args.battle {
                format!("{:02x?}", formation(&ram))
            } else {
                obs.scene
            }
        }))
    });
    let mut scenes = BTreeSet::new();
    let mut picked = Vec::new();
    for (entry, kind) in entries.into_iter().zip(kinds) {
        let kind: Result<Option<String>> = kind;
        if kind?.is_some_and(|k| args.all_states || scenes.insert(k)) {
            picked.push(entry);
        }
    }
    let (mut total, mut same, mut bad_categories) = (0, 0, 0);
    crate::parallel::parallel_in_order(
        &picked,
        args.jobs,
        |entry| compare(entry, &disc, &args),
        |out| {
            let out = out?;
            total += out.total;
            same += out.same;
            bad_categories += out.bad_categories;
            out.lines.iter().for_each(|l| println!("{l}"));
            Ok(())
        },
    )?;
    println!("cue-differential: {same}/{total}");
    if args.battle {
        println!("loader category disagreements: {bad_categories}");
    }
    Ok(())
}

/// Every cue of `entry` keyed both ways.
fn compare(entry: &CorpusEntry, disc: &Disc, args: &CueDifferentialArgs) -> Result<Outcome> {
    let mut out = Outcome::default();
    let Some((obs, mut ram, spu_ram)) = load(entry, disc, args.battle)? else {
        return Ok(out);
    };
    let battle = args.battle;
    let formation = formation(&ram).to_vec();
    // A state with no sound RAM compares registers alone: both digests
    // are dropped below.
    let has_spu = spu_ram.is_some();
    let spu_ram = spu_ram.unwrap_or_default();
    if battle {
        categories(&ram, &formation, &entry.label, &mut out);
        route_monster_rows(&mut ram);
    }
    let mut retail = RetailDrainer::new(&ram, spu_ram);
    let mut ids: Vec<u16> = (0..STATIC_CUES).collect();
    if retail.has_runtime_bank() {
        let rows = if battle {
            battle_rows(&ram).map_or(RUNTIME_ROWS, |(_, n)| n)
        } else {
            scene_row_count(&ram).max(RUNTIME_ROWS)
        };
        ids.extend(RUNTIME_BASE..RUNTIME_BASE + rows);
    }
    let probe = CueProbe {
        ids: ids.clone(),
        mono: ram
            .get(0x1C_E330..0x1C_E332)
            .is_some_and(|b| i16::from_le_bytes([b[0], b[1]]) == 1),
        ..Default::default()
    };
    // The listening run hands the probe back filled.
    let heard = if battle {
        battle_probe(&disc.extracted, &ram, &formation, probe, &mut out)
    } else if obs.class == StateClass::Minigame {
        crate::retail_compare::run_minigame_listening(
            &disc.extracted,
            &obs,
            &disc.cdname,
            Some(probe),
        )
        .map(|heard| heard.cue_probe.map(|p| p.keyed).unwrap_or_default())
    } else {
        run_engine_listening_with(&disc.extracted, &obs, Some(probe))
            .map(|(_, heard)| heard.cue_probe.map(|p| p.keyed).unwrap_or_default())
    };
    let keyed = match heard {
        Ok(k) => k,
        Err(err) => {
            out.lines.push(format!(
                "{} ({}): [seed failed] {err:#}",
                entry.label, obs.scene
            ));
            return Ok(out);
        }
    };
    let mut lines = Vec::new();
    let (mut row_total, mut row_same) = (0, 0);
    for id in ids {
        let audible = |v: &Vec<CueVoice>| {
            v.iter()
                .filter(|c| c.0 != (0, 0))
                .map(|c| (c.0, c.1, c.2, if has_spu { c.3 } else { 0 }, c.4))
                .collect::<Vec<_>>()
        };
        let r = audible(&retail.key(id)?);
        let staged = args.staged.then(|| (retail.row(id), retail.staged()));
        let p = audible(&keyed.get(&id).cloned().unwrap_or_default());
        // Past the end of a runtime bank retail keys whatever follows.
        if id >= RUNTIME_BASE && p.is_empty() {
            continue;
        }
        row_total += 1;
        if r == p {
            row_same += 1;
        } else {
            lines.push(format!("    {id:#05x}: retail {r:x?} port {p:x?}"));
            if let Some((row, staged)) = staged {
                lines.push(format!("           row {row:02x?} staged {staged:02x?}"));
            }
        }
    }
    out.total = row_total;
    out.same = row_same;
    out.lines.push(format!(
        "{} ({}): {row_same}/{row_total} cues alike{}",
        entry.label,
        obs.scene,
        match ram[0x7B_A88] {
            0 => String::new(),
            _ => " [forced channel latch up]".to_string(),
        }
    ));
    out.lines.extend(lines.into_iter().take(args.keep));
    Ok(out)
}

/// Each seated monster's category byte at render node `+0x80` against the port's
/// rule over the formation cells, and each dispatcher write it could have left in
/// the `bse.dat` rows: retail's `+4` column holds an authored default or a value the
/// router wrote, so anything else names a writer the port does not have.
fn categories(ram: &[u8], formation: &[u8], label: &str, out: &mut Outcome) {
    let at = |va: u32| (va & 0x1F_FFFF) as usize;
    let rd32 = |va: u32| {
        ram.get(at(va)..at(va) + 4)
            .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let ids: Vec<u16> = formation
        .iter()
        .filter(|&&b| b != 0)
        .map(|&b| u16::from(b))
        .collect();
    let mut seen = Vec::new();
    for (i, &cell) in formation.iter().enumerate() {
        let actor = rd32(ACTOR_TABLE + (3 + i as u32) * 4);
        let node = if actor >= 0x8000_0000 {
            rd32(actor + 0x22C)
        } else {
            0
        };
        if cell == 0 || node < 0x8000_0000 {
            continue;
        }
        let byte = ram[at(node + 0x80)];
        let want = legaia_engine_core::world::monster_sound_category(&ids, u16::from(cell));
        seen.push((cell, byte));
        if byte != want {
            out.bad_categories += 1;
            out.lines.push(format!(
                "  category {label}: seat {i} id {cell:#x} retail {byte} port {want}"
            ));
        }
    }
    // The party seats and the summon seat, which the loader reaches through its
    // own writes: `0x80051548` on each party node, nothing on seat 7's.
    let others: Vec<(u32, u8)> = [0u32, 1, 2, 7]
        .into_iter()
        .filter_map(|seat| {
            let actor = rd32(ACTOR_TABLE + seat * 4);
            let node = (actor >= 0x8000_0000).then(|| rd32(actor + 0x22C))?;
            (node >= 0x8000_0000).then(|| (seat, ram[at(node + 0x80)]))
        })
        .collect();
    out.lines.push(format!(
        "  categories {label} {formation:02x?}: {seen:02x?} others {others:?}"
    ));
}

/// Record 0 of the battle's `bse.dat` in `ram`, and how many rows it holds:
/// the table ends at a row whose first four bytes are zero.
fn battle_rows(ram: &[u8]) -> Option<(usize, u16)> {
    let word = |at: usize| Some(u32::from_le_bytes(ram.get(at..at + 4)?.try_into().ok()?));
    let bundle = (word((GP_VALUE + GP_RUNTIME_BANK) as usize & 0x1F_FFFF)? & 0x1F_FFFF) as usize;
    let off = i16::from_le_bytes([*ram.get(bundle + 2)?, *ram.get(bundle + 3)?]);
    let first = bundle.checked_add(usize::try_from((off / 2) * 2).ok()?)?;
    let rows = (0..0x200usize)
        .take_while(|i| {
            ram.get(first + i * 8..first + i * 8 + 4)
                .is_some_and(|r| r != [0; 4])
        })
        .count();
    Some((first, rows as u16))
}

/// The rows record 0 of a scene's prescript bundle holds: the span to
/// record 1, eight bytes a row.
fn scene_row_count(ram: &[u8]) -> u16 {
    let at = ((GP_VALUE + GP_RUNTIME_BANK) & 0x1F_FFFF) as usize;
    let half = |at: usize| {
        ram.get(at..at + 2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
    };
    let word = ram
        .get(at..at + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) & 0x1F_FFFF);
    let Some(bundle) = word.filter(|&b| b != 0) else {
        return 0;
    };
    let (first, next) = (half(bundle as usize + 2), half(bundle as usize + 4));
    let span = next.unwrap_or(0).saturating_sub(first.unwrap_or(0));
    (span / 8).min(RUNTIME_ROWS * 4)
}

/// Write the category the cue router `FUN_8004FE5C` would write into each row
/// a seated monster can raise and has not raised yet. A state holds the
/// categories of the cues its fight has already played, and every other row
/// its authored `0`, the system bank; a monster's rows name programs only its
/// own bank carries, so the open slot-`7` / `8` header that carries a row's
/// program says which slot the row keys. Both sides read the rows from here.
fn route_monster_rows(ram: &mut [u8]) {
    let Some((first, rows)) = battle_rows(ram) else {
        return;
    };
    for slot in [7u32, 8] {
        let rec = ((VAB_SLOT_RECORDS + slot * 12) & 0x1F_FFFF) as usize;
        let head = u32::from_le_bytes([ram[rec], ram[rec + 1], ram[rec + 2], ram[rec + 3]]);
        if ram[rec + 0xB] == 0 || head < 0x8000_0000 {
            continue;
        }
        // The program table: 16 bytes a program, its tone count first.
        let table = (head & 0x1F_FFFF) as usize + 0x20;
        for i in 0..usize::from(rows) {
            let row = first + i * 8;
            let program = usize::from(ram[row]);
            if ram[row + 4] == 0
                && program > 0
                && program < 0x80
                && ram.get(table + program * 16).is_some_and(|&t| t != 0)
            {
                ram[row + 4] = slot as u8;
            }
        }
    }
}

/// The engine's banks for a battle, staged directly: retail's `+4` writes to the
/// `bse.dat` rows come with the state's RAM.
fn battle_probe(
    extracted: &std::path::Path,
    ram: &[u8],
    formation: &[u8],
    mut probe: CueProbe,
    out: &mut Outcome,
) -> Result<BTreeMap<u16, Vec<CueVoice>>> {
    use legaia_engine_mode::sfx_residency::SharedRegionBank;
    let cfg = legaia_engine_session::session::BootConfig {
        scene: "town01".into(),
        enable_audio: true,
    };
    let mut session = legaia_engine_session::native::NativeSession::open_extracted_detached_audio(
        extracted, &cfg,
    )
    .context("open boot session")?;
    let index = session.host.index.clone();
    let at = |va: u32| (va & 0x1F_FFFF) as usize;
    let rd32 = |va: u32| u32::from_le_bytes(ram[at(va)..at(va) + 4].try_into().unwrap_or([0; 4]));
    let bundle = rd32(GP_VALUE + GP_RUNTIME_BANK);
    let rows = ram
        .get(at(bundle)..at(bundle) + 0x1000)
        .context("no runtime bank")?;
    let mut want = legaia_engine_core::world::monster_sound_banks(
        formation.iter().map(|&b| u16::from(b)).filter(|&b| b != 0),
    );
    // A state at the fight's end holds another `monster.snd` bank in slot 7
    // than its formation's: the results sequencer streams the pose's victory
    // voice over it (`FUN_8004E568`, `FUN_8003E104(clip, 7, ..)`). The slot's
    // open VAB header names the bank, so the port keys that one and row
    // `0x23D`, the voice, is compared like any other.
    let archive = index
        .entry_bytes(legaia_container_formats::vab_multi_bank::MONSTER_SND_PROT_INDEX as u32)
        .ok();
    for (slot, bank) in &mut want {
        let rec = VAB_SLOT_RECORDS + u32::from(*slot) * 12;
        let head = rd32(rec);
        if ram[at(rec + 0xB)] == 0 || head < 0x8000_0000 {
            continue;
        }
        let Some(held) = ram.get(at(head)..at(head) + VAB_HEAD_LEN) else {
            continue;
        };
        // libsnd's open rewrites words of the copy (the program table's
        // reserved halves, each tone's `prog` / `vag`), so the header proper
        // and each tone's first eight bytes are what name the bank.
        let same = |disc: &[u8]| {
            disc[..0x20] == held[..0x20]
                && (0..16).all(|t| {
                    let o = 0x820 + t * 0x20;
                    disc[o..o + 8] == held[o..o + 8]
                })
        };
        // Monsters of one family ship the same bank under several indices,
        // so the formation's own is tried first.
        let named = archive.as_deref().and_then(|a| {
            std::iter::once(usize::from(*bank))
                .chain(0..256usize)
                .find(|&i| {
                    legaia_container_formats::vab_multi_bank::bank_bytes(a, i)
                        .and_then(|b| b.get(4..4 + VAB_HEAD_LEN))
                        .is_some_and(same)
                })
        });
        if let Some(named) = named.filter(|&n| n != usize::from(*bank)) {
            out.lines.push(format!(
                "  slot {slot} holds monster.snd bank {named:#x}, not the formation's {bank:#x}"
            ));
            *bank = named as u16;
        }
    }
    let d = session.bgm.as_mut().context("no director")?;
    // The loader's own pick (`0x80052378..0x800523AC`): Terra on party seat 1.
    let class2 = if ram[at(0x8007_BD11)] == 4 {
        SharedRegionBank::CLASS2_ALT
    } else {
        SharedRegionBank::CLASS2
    };
    d.sync_shared_region(Some(class2), |e| index.entry_bytes_extended(e).ok());
    d.sync_field_sfx(rows, false, None, |_| None);
    d.sync_battle_monster_banks(&want, || {
        index
            .entry_bytes(legaia_container_formats::vab_multi_bank::MONSTER_SND_PROT_INDEX as u32)
            .ok()
    });
    let mut audio = EngineAudio::default();
    probe.keyed.clear();
    audio.cue_probe = Some(probe);
    self::probe(&mut session, &mut audio);
    Ok(audio.cue_probe.map(|p| p.keyed).unwrap_or_default())
}
