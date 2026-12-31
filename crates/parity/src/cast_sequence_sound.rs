//! The cast-sequence oracle's sound channel: which sound cues each side plays
//! through one cast, matched on id and on the action-SM clock
//! (`docs/tooling/cast-sequence-oracle.md`, "The sound channel").
//!
//! Retail's side is the probe's `sfx.csv`: the cue ring `DAT_8007B6D8[4]`
//! with its countdowns `DAT_8007C338[4]`, sampled every vsync. The drainer
//! `FUN_80016B6C` plays a slot whose countdown is zero and whose id is
//! non-negative (`0x80016BF8..0x80016C20`), and the next frame's ager
//! `FUN_8001698C` clears it, so the edge into that condition is one cue. A
//! row whose `drain` column is `0` sat behind the drainer's own gate
//! (`0x8007BABC != 0x8007BAA0`) and was not played; it is left out.
//!
//! The engine's side is the `play-window` recorder's `sfx.csv`: the cues the
//! audio director's command record says came due each tick (`SfxDue` off the
//! delay scheduler, `RingDue` off the retail ring, `SfxNow`).
//!
//! Both ids are descriptor indices: the ring value is the index the drainer
//! reads `DAT_8006F198 + id * 8` with, or the runtime row `id - 0x200`.
//!
//! # Matching
//!
//! A retail cue at vsync `v` is placed into the engine's time the way a frame
//! is ([`crate::cast_sequence`]): the segment holding `v`, its offset on the
//! game clock, the same offset into the aligned engine segment (clamped to
//! its last tick). It then matches the nearest unmatched engine cue of the
//! same id within [`DEFAULT_TOLERANCE`] ticks. A second pass pairs what is
//! left within [`LOOSE_WINDOW`] ticks and reports those as **timing** misses
//! with their offset; the rest are **missing** (retail only) or **extra**
//! (engine only). The channel's number is `2 * matched / (retail + engine)`.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::cast_sequence::{Key, Segment, Side, align};

/// Ticks either side of the projected time a cue still matches at.
pub const DEFAULT_TOLERANCE: u64 = 6;

/// Ticks a same-id cue is still reported as a timing miss rather than a
/// missing and an extra one.
pub const LOOSE_WINDOW: u64 = 120;

/// One cue on one side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cue {
    /// Retail vsync or engine tick.
    pub t: u64,
    pub id: i32,
    pub st7: u8,
    pub phase: u8,
}

/// A retail cue and the engine cue it paired with.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CuePair {
    pub id: i32,
    pub retail_vsync: u64,
    /// Where the retail cue lands in engine ticks.
    pub projected_tick: u64,
    pub engine_tick: u64,
    /// `engine_tick - projected_tick`.
    pub dt: i64,
    pub key: Option<Key>,
}

/// A cue only one side played.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoneCue {
    pub id: i32,
    pub t: u64,
    /// Engine-time projection of a retail cue (`None` on an engine cue, or a
    /// retail cue in a segment the engine never ran).
    pub projected_tick: Option<u64>,
    pub key: Key,
}

/// The action state that ends a done band (`0x50`, `0x51`).
const DONE_BAND_LAST: u8 = 0x51;

/// The sound channel's result.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SoundReport {
    pub tolerance: u64,
    pub retail_cues: usize,
    pub engine_cues: usize,
    pub matched: Vec<CuePair>,
    /// Same id, outside the tolerance but within [`LOOSE_WINDOW`].
    pub timing: Vec<CuePair>,
    pub missing: Vec<LoneCue>,
    pub extra: Vec<LoneCue>,
    /// `2 * matched / (retail + engine)`; `1.0` when neither side plays a cue.
    pub score: f64,
    /// The same over the id multisets alone, whatever the time.
    pub id_score: f64,
    /// The CD-XA clips on the same clock: retail's starter calls off a
    /// `--sfx-callers` log against the engine's `xa.csv`. `None` without the log.
    #[serde(default)]
    pub voice: Option<Box<SoundReport>>,
}

fn read_cues(path: &Path, retail: bool) -> Result<Vec<Cue>> {
    let text = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    let mut lines = text.lines();
    let Some(header) = lines.next() else {
        return Ok(Vec::new());
    };
    let cols: Vec<&str> = header.split(',').map(str::trim).collect();
    let col = |k: &str| cols.iter().position(|c| *c == k);
    let (t_col, id_col) = (
        col(if retail { "vsync" } else { "tick" }).context("sfx.csv: no time column")?,
        col("id").context("sfx.csv: no id column")?,
    );
    let (st_col, ph_col, drain_col) = (col("st7"), col("phase"), col("drain"));
    let mut out = Vec::new();
    for l in lines.filter(|l| !l.trim().is_empty()) {
        let f: Vec<&str> = l.split(',').map(str::trim).collect();
        let num = |i: Option<usize>| i.and_then(|i| f.get(i)).and_then(|v| v.parse::<i64>().ok());
        if num(drain_col) == Some(0) {
            continue;
        }
        let (Some(t), Some(id)) = (num(Some(t_col)), num(Some(id_col))) else {
            continue;
        };
        out.push(Cue {
            t: t as u64,
            id: id as i32,
            st7: num(st_col).unwrap_or(0) as u8,
            phase: num(ph_col).unwrap_or(0) as u8,
        });
    }
    Ok(out)
}

/// Read both sides' `sfx.csv` and match them. `None` when either side has
/// no `sfx.csv` (a recording made before the channel, or an engine run
/// without an audio director).
///
/// `actions` is how many turns of the round `retail` holds
/// ([`Side::first_actions`]).
pub fn compare_dirs(
    retail: &Side,
    engine: &Side,
    tolerance: u64,
    actions: usize,
) -> Result<Option<SoundReport>> {
    let (rp, ep) = (retail.dir.join("sfx.csv"), engine.dir.join("sfx.csv"));
    if !rp.exists() || !ep.exists() {
        return Ok(None);
    }
    // `spell = 0x00` in the probe's manifest: `LEGAIA_PHYSICAL`, no action injected.
    let physical = std::fs::read_to_string(retail.dir.join("manifest.txt"))
        .is_ok_and(|m| m.lines().any(|l| l.replace(' ', "") == "spell=0x00"));
    let mut report = compare(
        retail,
        engine,
        &read_cues(&rp, true)?,
        &read_cues(&ep, false)?,
        tolerance,
        physical,
        actions,
    );
    let (rv, ev) = (retail.dir.join("sfxcall.csv"), engine.dir.join("xa.csv"));
    if rv.exists() && ev.exists() {
        // The caller log's clock opens a vsync ahead of the frame rows: a
        // `--physical` state that stands on the frame dispatching its clip
        // logs the call on vsync `0`, and the first frame row is vsync `1`.
        // That call belongs to the state's first frame, where the engine's
        // replay issues it. An earlier one is the action's before: a Spirit
        // film's state stands on an art, whose shout runs ahead of the film.
        let mut calls = read_voice_calls(&rv)?;
        if let (true, Some(open)) = (physical, retail.rows.first().map(|r| r.t)) {
            for c in &mut calls {
                if c.t + 1 == open {
                    c.t = open;
                }
            }
        }
        report.voice = Some(Box::new(compare(
            retail,
            engine,
            &calls,
            &read_voice_clips(&ev)?,
            tolerance,
            physical,
            actions,
        )));
    }
    Ok(Some(report))
}

/// The dispatcher's own call into the clip starter (`jal 0x8003D53C`
/// returning to `0x8004FD7C`): a `clip` row from there is the `dispatch` row
/// ahead of it again.
const DISPATCHER_CLIP_RA: u32 = 0x8004_FD7C;

/// A `--sfx-callers` log's CD-XA clips: the dispatcher calls that take the
/// CD-XA arm (`FUN_8004FCC8`, `id >= 0x100`), and the clip starter's calls
/// from anywhere else (`FUN_8003D53C`, `clip` rows: `a0` the clip slot, `a1`
/// the channel), which is how an art's shout starts - its selector
/// `FUN_8004C140` calls the starter itself (`ra = 0x8004C464`). A recording
/// older than the `clip` rows carries the dispatcher's alone.
fn read_voice_calls(path: &Path) -> Result<Vec<Cue>> {
    let text = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    Ok(voice_calls(&text))
}

fn voice_calls(text: &str) -> Vec<Cue> {
    text.lines()
        .skip(1)
        .filter_map(|l| {
            let f: Vec<&str> = l.split(',').map(str::trim).collect();
            let (t, a0): (u64, i64) = (f.first()?.parse().ok()?, f.get(2)?.parse().ok()?);
            let id = match *f.get(1)? {
                "dispatch" if a0 >= 0x100 => a0,
                "clip" => {
                    let ra = u32::from_str_radix(f.get(4)?.trim_start_matches("0x"), 16).ok()?;
                    if ra == DISPATCHER_CLIP_RA {
                        return None;
                    }
                    voice_cue_id(a0, f.get(3)?.parse::<i64>().ok()?)
                }
                _ => return None,
            };
            Some(Cue {
                t,
                id: id as i32,
                st7: 0,
                phase: 0,
            })
        })
        .collect()
}

/// The cue id the dispatcher makes a clip from (`0x8004FCC8..0x8004FD7C`:
/// slots `0x1A`, `0x1B`, `0x1C` remap from `1`, `3`, `5`). Its twin
/// `FUN_8004FE5C` starts the clip itself (`jal 0x8003D53C` at `0x8004FF18`,
/// a party seat's cry) and names the remapped slot, so both logs
/// go through it.
fn voice_cue_id(clip: i64, channel: i64) -> i64 {
    let slot = match clip {
        0x1A => 1,
        0x1B => 3,
        0x1C => 5,
        n => n,
    };
    0x100 + slot * 8 + channel
}

/// The engine's clip requests (`tick,st7,phase,clip,channel,dur`), each as its
/// cue id ([`voice_cue_id`]).
fn read_voice_clips(path: &Path) -> Result<Vec<Cue>> {
    let text = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    Ok(text
        .lines()
        .skip(1)
        .filter_map(|l| {
            let f: Vec<i64> = l.split(',').filter_map(|v| v.trim().parse().ok()).collect();
            let [t, st7, phase, clip, channel, ..] = f[..] else {
                return None;
            };
            Some(Cue {
                t: t as u64,
                id: voice_cue_id(clip, channel) as i32,
                st7: st7 as u8,
                phase: phase as u8,
            })
        })
        .collect())
}

/// Match two cue lists (see the module docs).
pub fn compare(
    retail: &Side,
    engine: &Side,
    rcues: &[Cue],
    ecues: &[Cue],
    tolerance: u64,
    physical: bool,
    actions: usize,
) -> SoundReport {
    // Retail logs from the inject; the window is the engine's, from cast
    // begin (the first retail frame row) to the end of the recording. A physical
    // recording has no inject: its action is the state's own, from its first
    // vsync. The first frame row can be a later seat's action, when the state
    // stood past `0x1E`.
    let first = retail
        .rows
        .iter()
        .find(|r| physical || r.shot.is_some())
        .map_or(0, |r| r.t);
    // The engine's physical recording stops past its first done band. Retail's
    // runs on into the next seats' actions, whose states read the same; a film
    // of several actions has been cut at its last.
    let settled = retail.rows.iter().position(|r| r.st7 == DONE_BAND_LAST);
    let first_action_end = settled
        .filter(|_| physical && actions <= 1)
        .and_then(|at| retail.rows[at..].iter().find(|r| r.st7 != DONE_BAND_LAST))
        .map_or(u64::MAX, |r| r.t);
    let retail = Side {
        dir: retail.dir.clone(),
        read: retail.read.clone(),
        rows: retail
            .rows
            .iter()
            .filter(|r| r.t >= first && r.t < first_action_end)
            .cloned()
            .collect(),
    };
    let rlast = retail.rows.last().map_or(0, |r| r.t);
    let elast = engine.rows.last().map_or(0, |r| r.t);
    let efirst = engine.rows.first().map_or(0, |r| r.t);
    let rcues: Vec<Cue> = rcues
        .iter()
        .copied()
        .filter(|c| c.t >= first && c.t <= rlast)
        .collect();
    let ecues: Vec<Cue> = ecues
        .iter()
        .copied()
        .filter(|c| c.t >= efirst && c.t <= elast)
        .collect();

    let rs = retail.segments();
    let es = engine.segments();
    let to_engine: BTreeMap<usize, usize> = align(&rs, &es).into_iter().collect();
    // Only the span both sides recorded is compared: a `--physical` retail
    // recording runs on into the next actions and the engine stops at its first
    // done band, and a capped retail recording stops inside a long arm.
    let (rcues, ecues) = match to_engine.iter().next_back() {
        Some((&ri, &ei)) => (
            rcues.into_iter().filter(|c| c.t <= rs[ri].end).collect(),
            ecues.into_iter().filter(|c| c.t <= es[ei].end).collect(),
        ),
        None => (rcues, ecues),
    };
    let clock = retail.game_clock();
    let game = |t: u64| -> u64 {
        clock
            .as_ref()
            .and_then(|c| {
                let i = retail.rows.binary_search_by_key(&t, |r| r.t).ok()?;
                c.get(i).copied()
            })
            .unwrap_or(t)
    };
    let live = engine.live_clock();
    let seg_of = |segs: &[Segment], t: u64| segs.iter().position(|s| s.start <= t && t <= s.end);
    let project = |t: u64| -> (Key, Option<u64>) {
        let Some(ri) = seg_of(&rs, t) else {
            return (Key::State(0), None);
        };
        let key = rs[ri].key;
        let Some(&ei) = to_engine.get(&ri) else {
            return (key, None);
        };
        let into = game(t).saturating_sub(game(rs[ri].start));
        // The engine tick `into` game-clock ticks into its segment
        // ([`Side::live_clock`]), clamped to the segment's last tick.
        let base = live[&es[ei].start];
        let at = live
            .range(es[ei].start..=es[ei].end)
            .find(|&(_, &l)| l - base >= into)
            .map_or(es[ei].end, |(&t, _)| t);
        (key, Some(at))
    };
    let ekey = |t: u64| seg_of(&es, t).map_or(Key::State(0), |i| es[i].key);

    let projected: Vec<(Cue, Key, Option<u64>)> = rcues
        .iter()
        .map(|c| {
            let (k, p) = project(c.t);
            (*c, k, p)
        })
        .collect();
    // Distances on the engine side are counted on its game clock: the
    // ticks a frame overran drain no game time (`Side::live_clock`), as
    // retail's game clock spreads a slow frame's step over its vsyncs. On a
    // pass that runs eight vsyncs at step `4` a cue keyed on the next pass
    // otherwise reads up to its overrun late on the tick count alone, past
    // the tolerance while it sits on retail's game time. A harness rule.
    let glive = |t: u64| live.range(..=t).next_back().map(|(_, &l)| l);
    let gdist = |a: u64, b: u64| match (glive(a), glive(b)) {
        (Some(x), Some(y)) => x.abs_diff(y).min(a.abs_diff(b)),
        _ => a.abs_diff(b),
    };
    let mut taken = vec![false; ecues.len()];
    let mut done = vec![false; projected.len()];
    let mut matched = Vec::new();
    let mut timing = Vec::new();
    for (window, out) in [(tolerance, &mut matched), (LOOSE_WINDOW, &mut timing)] {
        for (i, (c, key, p)) in projected.iter().enumerate() {
            let Some(p) = *p else { continue };
            if done[i] {
                continue;
            }
            let best = ecues
                .iter()
                .enumerate()
                .filter(|(j, e)| !taken[*j] && e.id == c.id && gdist(e.t, p) <= window)
                .min_by_key(|(_, e)| (gdist(e.t, p), e.t.abs_diff(p)));
            if let Some((j, e)) = best {
                taken[j] = true;
                done[i] = true;
                out.push(CuePair {
                    id: c.id,
                    retail_vsync: c.t,
                    projected_tick: p,
                    engine_tick: e.t,
                    dt: e.t as i64 - p as i64,
                    key: Some(*key),
                });
            }
        }
    }
    let (matched, timing) = uncross(matched, timing, tolerance, &gdist);
    let missing: Vec<LoneCue> = projected
        .iter()
        .zip(&done)
        .filter(|(_, d)| !**d)
        .map(|((c, key, p), _)| LoneCue {
            id: c.id,
            t: c.t,
            projected_tick: *p,
            key: *key,
        })
        .collect();
    let extra: Vec<LoneCue> = ecues
        .iter()
        .zip(&taken)
        .filter(|(_, t)| !**t)
        .map(|(e, _)| LoneCue {
            id: e.id,
            t: e.t,
            projected_tick: None,
            key: ekey(e.t),
        })
        .collect();
    let f1 = |m: usize, a: usize, b: usize| {
        if a + b == 0 {
            1.0
        } else {
            2.0 * m as f64 / (a + b) as f64
        }
    };
    let mut ids: BTreeMap<i32, (usize, usize)> = BTreeMap::new();
    for c in &rcues {
        ids.entry(c.id).or_default().0 += 1;
    }
    for c in &ecues {
        ids.entry(c.id).or_default().1 += 1;
    }
    let id_matched: usize = ids.values().map(|&(a, b)| a.min(b)).sum();
    SoundReport {
        tolerance,
        retail_cues: rcues.len(),
        engine_cues: ecues.len(),
        score: f1(matched.len(), rcues.len(), ecues.len()),
        id_score: f1(id_matched, rcues.len(), ecues.len()),
        matched,
        timing,
        missing,
        extra,
        voice: None,
    }
}

/// Re-deal each id's paired engine ticks in time order. Repeats of one id play
/// in order on both sides, but the matcher takes the nearest free tick per
/// retail cue and its two passes run apart, so two cues can pair crossed: `-6`,
/// `-6` read as `+2`, `-14`. An id whose in-order pairs would match fewer keeps
/// its picks: a lone step cue on one side is not two late ones.
fn uncross(
    matched: Vec<CuePair>,
    timing: Vec<CuePair>,
    tolerance: u64,
    dist: &dyn Fn(u64, u64) -> u64,
) -> (Vec<CuePair>, Vec<CuePair>) {
    let mut by_id: BTreeMap<i32, Vec<CuePair>> = BTreeMap::new();
    for pair in matched.into_iter().chain(timing) {
        by_id.entry(pair.id).or_default().push(pair);
    }
    let (mut matched, mut timing) = (Vec::new(), Vec::new());
    for pairs in by_id.values_mut() {
        pairs.sort_by_key(|p| p.projected_tick);
        let mut ticks: Vec<u64> = pairs.iter().map(|p| p.engine_tick).collect();
        ticks.sort_unstable();
        let within = |p: &CuePair, t: u64| dist(t, p.projected_tick) <= tolerance;
        let picked = pairs.iter().filter(|p| within(p, p.engine_tick)).count();
        let ordered = pairs
            .iter()
            .zip(&ticks)
            .filter(|(p, t)| within(p, **t))
            .count();
        if ordered >= picked {
            for (pair, tick) in pairs.iter_mut().zip(ticks) {
                pair.engine_tick = tick;
                pair.dt = tick as i64 - pair.projected_tick as i64;
            }
        }
        for pair in pairs.iter() {
            if within(pair, pair.engine_tick) {
                matched.push(pair.clone());
            } else {
                timing.push(pair.clone());
            }
        }
    }
    matched.sort_by_key(|p| p.retail_vsync);
    timing.sort_by_key(|p| p.retail_vsync);
    (matched, timing)
}

/// The report's markdown section.
pub fn markdown(s: &SoundReport) -> String {
    let mut out = format!(
        "\n## Sound\n\n**Cue score {:.3}** (id score {:.3}): retail {} cues, engine {}, matched {} within {} ticks, \
         {} same-id timing misses, {} missing, {} extra.\n\n",
        s.score,
        s.id_score,
        s.retail_cues,
        s.engine_cues,
        s.matched.len(),
        s.tolerance,
        s.timing.len(),
        s.missing.len(),
        s.extra.len()
    );
    let id = |id: i32| format!("0x{id:03X}");
    if !s.timing.is_empty() {
        out.push_str("| timing miss | retail vsync | projected tick | engine tick | dt | key |\n|---|---|---|---|---|---|\n");
        for p in &s.timing {
            out.push_str(&format!(
                "| {} | {} | {} | {} | {:+} | {} |\n",
                id(p.id),
                p.retail_vsync,
                p.projected_tick,
                p.engine_tick,
                p.dt,
                p.key.map_or("-".into(), |k| k.to_string())
            ));
        }
        out.push('\n');
    }
    if !s.missing.is_empty() || !s.extra.is_empty() {
        out.push_str("| lone cue | side | time | projected tick | key |\n|---|---|---|---|---|\n");
        for c in &s.missing {
            out.push_str(&format!(
                "| {} | retail | {} | {} | {} |\n",
                id(c.id),
                c.t,
                c.projected_tick.map_or("-".into(), |p| p.to_string()),
                c.key
            ));
        }
        for c in &s.extra {
            out.push_str(&format!(
                "| {} | engine | {} | - | {} |\n",
                id(c.id),
                c.t,
                c.key
            ));
        }
    }
    if let Some(v) = &s.voice {
        out.push_str(&format!(
            "\n**CD-XA clips**: retail {}, engine {}.\n\n",
            v.retail_cues, v.engine_cues
        ));
        for p in v.matched.iter().chain(&v.timing) {
            out.push_str(&format!(
                "- `{:#05x}`: retail vsync {}, projected tick {}, engine tick {}, dt {:+}\n",
                p.id, p.retail_vsync, p.projected_tick, p.engine_tick, p.dt
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    /// An art's shout starts its clip from the selector, past the
    /// dispatcher: the log's `clip` rows carry it, and the dispatcher's own
    /// call into the starter is not counted twice.
    #[test]
    fn a_shout_past_the_dispatcher_is_a_voice_call() {
        let log = "vsync,fn,a0,a1,ra\n\
                   4,router,8,0,0x80050B44\n\
                   31,clip,1,3,0x8004C464\n\
                   141,dispatch,261,107540,0x8004BB3C\n\
                   141,clip,0,5,0x8004FD7C\n\
                   165,clip,26,6,0x8004FF20\n";
        let ids: Vec<(u64, i32)> = super::voice_calls(log)
            .iter()
            .map(|c| (c.t, c.id))
            .collect();
        assert_eq!(ids, [(31, 0x10B), (141, 0x105), (165, 0x10E)]);
    }

    use super::*;
    use crate::cast_sequence::Row;
    use crate::retail_compare_image::{FRAME_H, FRAME_W};
    use std::path::PathBuf;

    fn side(keys: &[(u8, u8, u64)], t0: u64, frame: bool) -> Side {
        let mut rows = Vec::new();
        let mut t = t0;
        let mut f = 0u32;
        for &(st7, phase, len) in keys {
            for _ in 0..len {
                rows.push(Row {
                    t,
                    st7,
                    phase,
                    step: 1,
                    frame: frame.then_some(f),
                    acting: 0,
                    shot: Some(String::new()),
                    geom: (FRAME_W, FRAME_H, 16),
                    display_frames: None,
                    drive: None,
                    fade: None,
                    fade_back: None,
                    over: false,
                    rand: None,
                    pass: None,
                    pose: None,
                });
                t += 1;
                f += 1;
            }
        }
        Side {
            dir: PathBuf::new(),
            read: Default::default(),
            rows,
        }
    }

    fn cue(t: u64, id: i32) -> Cue {
        Cue {
            t,
            id,
            st7: 0,
            phase: 0,
        }
    }

    /// A cue pairs on its offset into the aligned segment, not on wall time:
    /// retail's extra state ahead of it shifts nothing.
    #[test]
    fn cues_pair_on_the_segment_clock() {
        let r = side(&[(0x28, 0, 10), (0x29, 0, 20), (0x35, 3, 50)], 1000, true);
        let e = side(&[(0x28, 0, 4), (0x35, 3, 50)], 0, true);
        // 12 into module phase 3 on both sides.
        let rc = [cue(1000 + 30 + 12, 0x205)];
        let ec = [cue(4 + 13, 0x205)];
        let s = compare(&r, &e, &rc, &ec, DEFAULT_TOLERANCE, false, 1);
        assert_eq!(s.matched.len(), 1);
        assert_eq!(s.matched[0].dt, 1);
        assert_eq!(s.score, 1.0);
    }

    /// The engine's overrun ticks drain no game time, so a cue past them is
    /// that much less late on the game clock: a pass of eight ticks at step
    /// `4` puts a next-pass cue nine ticks out on the tick count, four on the
    /// game clock.
    #[test]
    fn cue_distance_skips_the_engines_overrun_ticks() {
        let r = side(&[(0x35, 3, 40)], 1000, true);
        let mut e = side(&[(0x35, 3, 40)], 0, true);
        for row in &mut e.rows[14..19] {
            row.over = true;
        }
        let rc = [cue(1000 + 10, 0x205)];
        let ec = [cue(19, 0x205)];
        let s = compare(&r, &e, &rc, &ec, DEFAULT_TOLERANCE, false, 1);
        assert_eq!(s.matched.len(), 1, "{s:?}");
        assert_eq!(s.matched[0].dt, 9);
    }

    /// A recording whose state stood past `0x1E`: its frame rows open on a later
    /// seat's action, and the cues to compare are the state's own.
    #[test]
    fn a_physical_recording_starts_at_the_states_own_action() {
        let mut r = side(
            &[(0x1F, 0, 10), (0x51, 0, 5), (0x1F, 0, 10), (0x51, 0, 5)],
            1000,
            true,
        );
        for row in &mut r.rows[..15] {
            row.shot = None;
        }
        let e = side(&[(0x1F, 0, 10), (0x51, 0, 5)], 0, true);
        let rc = [cue(1002, 0x51), cue(1020, 0x60)];
        let ec = [cue(2, 0x51)];
        let s = compare(&r, &e, &rc, &ec, DEFAULT_TOLERANCE, true, 1);
        assert_eq!(s.score, 1.0, "{s:?}");
    }

    /// Retail plays on into the next action, and the engine's recording stops
    /// at its first done band: the later cues are not missing.
    #[test]
    fn cues_past_the_shared_span_are_not_compared() {
        let r = side(&[(0x1E, 0, 10), (0x50, 0, 5), (0x1E, 0, 10)], 1000, true);
        let e = side(&[(0x1E, 0, 10), (0x50, 0, 5)], 0, true);
        let rc = [cue(1002, 0x51), cue(1020, 0x60)];
        let ec = [cue(2, 0x51)];
        let s = compare(&r, &e, &rc, &ec, DEFAULT_TOLERANCE, false, 1);
        assert_eq!(s.score, 1.0, "{s:?}");
        assert!(s.missing.is_empty());
    }

    /// Two repeats of one id `6` ticks early on both sides: the nearest-free
    /// matcher pairs the first with the second's tick and leaves the second
    /// `14` off. They play in order, so they pair in order.
    #[test]
    fn repeats_of_one_id_pair_in_order() {
        let r = side(&[(0x35, 3, 100)], 1000, true);
        let e = side(&[(0x35, 3, 100)], 0, true);
        let rc = [cue(1000 + 20, 0x16), cue(1000 + 28, 0x16)];
        let ec = [cue(14, 0x16), cue(22, 0x16)];
        let s = compare(&r, &e, &rc, &ec, DEFAULT_TOLERANCE, false, 1);
        assert_eq!(s.matched.iter().map(|p| p.dt).collect::<Vec<_>>(), [-6, -6]);
        assert!(s.timing.is_empty());
    }

    /// Same id far off is a timing miss; a wrong id is one missing and one
    /// extra cue.
    #[test]
    fn timing_and_lone_cues_are_kept_apart() {
        let r = side(&[(0x28, 0, 200)], 0, true);
        let e = side(&[(0x28, 0, 200)], 0, true);
        let rc = [cue(10, 0x20), cue(50, 0x21)];
        let ec = [cue(40, 0x20), cue(50, 0x22)];
        let s = compare(&r, &e, &rc, &ec, DEFAULT_TOLERANCE, false, 1);
        assert!(s.matched.is_empty());
        assert_eq!(s.timing.len(), 1);
        assert_eq!(s.timing[0].dt, 30);
        assert_eq!((s.missing.len(), s.extra.len()), (1, 1));
        assert_eq!(s.missing[0].id, 0x21);
        assert_eq!(s.extra[0].id, 0x22);
        assert_eq!(s.score, 0.0);
        assert_eq!(s.id_score, 0.5);
    }

    /// No cue on either side is a perfect score, not a division by zero.
    #[test]
    fn silence_scores_one() {
        let r = side(&[(0x28, 0, 10)], 0, true);
        let s = compare(&r, &r, &[], &[], DEFAULT_TOLERANCE, false, 1);
        assert_eq!(s.score, 1.0);
    }
}
