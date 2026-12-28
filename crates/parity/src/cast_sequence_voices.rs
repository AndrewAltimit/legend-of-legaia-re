//! The cast-sequence oracle's voice channel: every SPU key-on of one film on
//! both sides, register for register
//! (`docs/tooling/cast-sequence-oracle/sound.md`, "Voices").
//!
//! The cue channel ([`crate::cast_sequence_sound`]) says which cue rang and
//! when. This one says what sounded. Retail's side is the probe's
//! `keyon.csv` (`LEGAIA_VOICE_LOG`): one row per voice of each KON write,
//! with libsnd's note record and the shadow registers the flush had just
//! written. The engine's is the recorder's `keyon.csv`
//! (`LEGAIA_DIAG_CAST_SEQ_VOICES`), the same registers off its SPU.
//!
//! A key-on is named by its owner (a cue or the score), its pitch and its two
//! ADSR words, and paired on the cue channel's clock. What the pair must then
//! share - the two levels, the reverb send, the hardware voice - is compared
//! outright, so a wrong level or pan is a difference and not a missing key.
//!
//! The score keeps its own time through a cast, so its keys pair on one
//! offset over the whole film ([`BusReport::offset`]) and only over the span
//! both films cover.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::cast_sequence::{Side, field, parse_csv};
use crate::cast_sequence_sound::{Cue, LoneCue, compare};

/// libsnd's owner halfword of a cue voice (`0x801CDB50 + v * 0x36`, `+0x10`).
const CUE_OWNER: u32 = 0x21;

/// One key-on's registers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key {
    pub t: u64,
    pub voice: u8,
    pub cue: bool,
    pub left: i16,
    pub right: i16,
    pub pitch: u16,
    pub adsr: (u16, u16),
    pub reverb: bool,
}

/// A paired key-on whose registers differ.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Difference {
    pub retail: Key,
    pub engine: Key,
}

/// One bus's result: the cues', or the score's.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BusReport {
    pub retail: usize,
    pub engine: usize,
    /// Pairs inside the tolerance.
    pub paired: usize,
    /// Pairs outside it, `engine - retail` in ticks.
    pub late: Vec<(Key, i64)>,
    /// Pairs whose levels or reverb send differ.
    pub level: Vec<Difference>,
    /// The score's: pairs whose levels differ while a fade stands at another
    /// step on the two sides (`seq.csv`'s applied level). The films' clocks
    /// part over a cast - retail waits on its drive and overruns its frames -
    /// and the score keeps its own, so such a pair measures the clocks and
    /// [`VoiceReport::fades`] the fade.
    #[serde(default)]
    pub faded: usize,
    /// Pairs on another hardware voice.
    pub voice: usize,
    pub missing: Vec<Key>,
    pub extra: Vec<Key>,
    /// The score's: engine tick less recording vsync, the one offset its keys
    /// are paired on.
    #[serde(default)]
    pub offset: i64,
    /// Paired offsets in ticks, `offset -> count`.
    pub dt: BTreeMap<i64, usize>,
}

/// The voice channel's result.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VoiceReport {
    pub cues: BusReport,
    pub score: BusReport,
    /// The music's fades over the film, by the applied level each ends on:
    /// `(retail, engine)`.
    #[serde(default)]
    pub fades: (Vec<u8>, Vec<u8>),
    /// The two sides play different music: a state poked to another formation
    /// keeps the track of the fight it was saved in, and the engine plays the
    /// formation's own. Its score's keys compare two pieces.
    #[serde(default)]
    pub other_track: bool,
}

impl VoiceReport {
    /// One line for the driver's log.
    pub fn summary(&self) -> String {
        let bus = |b: &BusReport| {
            format!(
                "retail {} engine {} paired {} late {} level {} voice {} missing {} extra {}",
                b.retail,
                b.engine,
                b.paired,
                b.late.len(),
                b.level.len(),
                b.voice,
                b.missing.len(),
                b.extra.len()
            )
        };
        let mut line = format!(
            "voices: cues {}; score {} faded {}",
            bus(&self.cues),
            bus(&self.score),
            self.score.faded
        );
        if self.fades.0 != self.fades.1 {
            line += &format!("; fades {:?} against {:?}", self.fades.0, self.fades.1);
        }
        if self.other_track {
            line += "; the two sides play different music";
        }
        line
    }
}

fn read_keys(path: &Path, retail: bool) -> Result<Vec<Key>> {
    let hex = |r: &BTreeMap<String, String>, k: &str| {
        r.get(k)
            .and_then(|v| u16::from_str_radix(v.trim(), 16).ok())
            .unwrap_or(0)
    };
    Ok(parse_csv(path)
        .with_context(|| format!("read {}", path.display()))?
        .iter()
        .filter_map(|r| {
            let cue = if retail {
                field::<u32>(r, "owner")? == CUE_OWNER
            } else {
                r.get("bus").map(String::as_str) == Some("cue")
            };
            // Retail's rows carry the raw register halfwords.
            let level = |k: &str| field::<i64>(r, k).map(|v| v as u16 as i16);
            Some(Key {
                t: field(r, if retail { "vsync" } else { "tick" })?,
                voice: field(r, "voice")?,
                cue,
                left: level("l")?,
                right: level("r")?,
                // The chip's own cap, which the port applies at the register.
                pitch: field::<u16>(r, "pitch")?.min(0x4000),
                adsr: (hex(r, "adsr1"), hex(r, "adsr2")),
                reverb: field::<u8>(r, "rev")? != 0,
            })
        })
        .collect())
}

/// Compare the two sides' `keyon.csv`. `None` when either side has none.
pub fn compare_dirs(retail: &Side, engine: &Side, tolerance: u64) -> Result<Option<VoiceReport>> {
    let (rp, ep) = (retail.dir.join("keyon.csv"), engine.dir.join("keyon.csv"));
    if !rp.exists() || !ep.exists() {
        return Ok(None);
    }
    let physical = std::fs::read_to_string(retail.dir.join("manifest.txt"))
        .is_ok_and(|m| m.lines().any(|l| l.replace(' ', "") == "spell=0x00"));
    let (rk, ek) = (read_keys(&rp, true)?, read_keys(&ep, false)?);
    let pick =
        |k: &[Key], cue: bool| -> Vec<Key> { k.iter().copied().filter(|k| k.cue == cue).collect() };
    let music = (
        Music::read(&retail.dir, "vsync"),
        Music::read(&engine.dir, "tick"),
    );
    let mut score = compare_score(
        &pick(&rk, false),
        &pick(&ek, false),
        (span(&retail.dir, "vsync"), span(&engine.dir, "tick")),
        tolerance,
    );
    let paired = score.level.len();
    score.level.retain(
        |d| match (music.0.level_at(d.retail.t), music.1.level_at(d.engine.t)) {
            (Some(r), Some(e)) => r == e,
            _ => true,
        },
    );
    score.faded = paired - score.level.len();
    // One piece pairs all but whole, two pieces only by chance.
    let other_track = score.retail >= 20 && score.paired * 2 < score.retail;
    Ok(Some(VoiceReport {
        fades: (music.0.fades(), music.1.fades()),
        other_track,
        cues: compare_keys(
            retail,
            engine,
            &pick(&rk, true),
            &pick(&ek, true),
            tolerance,
            physical,
        ),
        score,
    }))
}

/// A film's music (`seq.csv`): the applied level row by row.
struct Music {
    levels: Vec<(u64, u8)>,
}

impl Music {
    fn read(dir: &Path, clock: &str) -> Self {
        let rows = parse_csv(&dir.join("seq.csv")).unwrap_or_default();
        Self {
            levels: rows
                .iter()
                .filter_map(|r| Some((field(r, clock)?, field(r, "duck")?)))
                .collect(),
        }
    }

    /// The level in force at `t`.
    fn level_at(&self, t: u64) -> Option<u8> {
        let k = self.levels.partition_point(|&(at, _)| at <= t);
        Some(self.levels.get(k.checked_sub(1)?)?.1)
    }

    /// The level each fade ends on: where a run of moves one way turns, or
    /// rests for longer than a pass's own hold.
    fn fades(&self) -> Vec<u8> {
        const REST: u64 = 40;
        let mut out: Vec<u8> = Vec::new();
        let mut last: Option<(u64, bool)> = None;
        for w in self.levels.windows(2) {
            let ((_, was), (t, is)) = (w[0], w[1]);
            if was == is {
                continue;
            }
            let up = is > was;
            match last {
                Some((at, dir)) if dir == up && t - at <= REST => {
                    out.pop();
                }
                _ => {}
            }
            out.push(is);
            last = Some((t, up));
        }
        out
    }
}

/// A film's first and last row, on its own clock.
fn span(dir: &Path, clock: &str) -> (u64, u64) {
    let rows = parse_csv(&dir.join("cam.csv")).unwrap_or_default();
    let mut t = rows.iter().filter_map(|r| field::<u64>(r, clock));
    let first = t.next().unwrap_or(0);
    (first, t.next_back().unwrap_or(first))
}

/// Pair the score's keys on the one offset that names the most of them alike.
fn compare_score(
    rk: &[Key],
    ek: &[Key],
    (rs, es): ((u64, u64), (u64, u64)),
    tolerance: u64,
) -> BusReport {
    type Name = (u16, (u16, u16));
    let name = |k: &Key| -> Name { (k.pitch, k.adsr) };
    let at = |t: u64| t as i64;
    let mut engine_at: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
    for (i, k) in ek.iter().enumerate() {
        engine_at.entry(at(k.t)).or_default().push(i);
    }
    // The films open within a few vsyncs of one another's gate, so a score a
    // whole bar off reads as missing keys and not as another offset.
    let open = at(es.0) - at(rs.0);
    let alike = |off: i64| {
        rk.iter()
            .filter(|k| {
                engine_at
                    .get(&(at(k.t) + off))
                    .is_some_and(|l| l.iter().any(|&i| name(&ek[i]) == name(k)))
            })
            .count()
    };
    let offset = (open - 12..=open + 12)
        .max_by_key(|&off| (alike(off), -(off - open).abs()))
        .unwrap_or(open);
    let reach = tolerance as i64;
    // Only the span both films hold.
    let (lo, hi) = (
        (at(rs.0) + offset).max(at(es.0)),
        (at(rs.1) + offset).min(at(es.1)),
    );
    let held = |t: i64| t >= lo + reach && t <= hi - reach;
    let mut taken = vec![false; ek.len()];
    let mut out = BusReport {
        offset,
        ..Default::default()
    };
    // Keys on their own tick pair first, so a key at the film's edge, whose
    // partner the other film does not hold, takes no later key's partner.
    let mut found: Vec<Option<usize>> = vec![None; rk.len()];
    for reach in [0, reach] {
        for (r, f) in rk.iter().zip(&mut found).filter(|(_, f)| f.is_none()) {
            let t = at(r.t) + offset;
            *f = engine_at
                .range(t - reach..=t + reach)
                .flat_map(|(_, l)| l)
                .copied()
                .filter(|&i| !taken[i] && name(&ek[i]) == name(r))
                .min_by_key(|&i| {
                    let e = &ek[i];
                    (
                        (at(e.t) - t).abs(),
                        (i32::from(e.left) - i32::from(r.left)).abs()
                            + (i32::from(e.right) - i32::from(r.right)).abs(),
                    )
                });
            if let Some(i) = *f {
                taken[i] = true;
            }
        }
    }
    for (r, found) in rk.iter().zip(found) {
        let t = at(r.t) + offset;
        let Some(i) = found else {
            if held(t) {
                out.retail += 1;
                out.missing.push(*r);
            }
            continue;
        };
        let e = ek[i];
        out.retail += 1;
        out.engine += 1;
        out.paired += 1;
        *out.dt.entry(at(e.t) - t).or_default() += 1;
        if (r.left, r.right, r.reverb) != (e.left, e.right, e.reverb) {
            out.level.push(Difference {
                retail: *r,
                engine: e,
            });
        }
        out.voice += usize::from(r.voice != e.voice);
    }
    for (e, _) in ek.iter().zip(&taken).filter(|(e, t)| !**t && held(at(e.t))) {
        out.engine += 1;
        out.extra.push(*e);
    }
    out
}

fn compare_keys(
    retail: &Side,
    engine: &Side,
    rk: &[Key],
    ek: &[Key],
    tolerance: u64,
    physical: bool,
) -> BusReport {
    // A key's name, and its row among the keys of that name on its vsync: the
    // matcher works on `(time, id)`, so the rows behind a pair are looked up.
    let mut names: BTreeMap<(u16, u16, u16), i32> = BTreeMap::new();
    let mut cues = |keys: &[Key]| -> Vec<Cue> {
        keys.iter()
            .map(|k| {
                let next = names.len() as i32;
                Cue {
                    t: k.t,
                    id: *names.entry((k.pitch, k.adsr.0, k.adsr.1)).or_insert(next),
                    st7: 0,
                    phase: 0,
                }
            })
            .collect()
    };
    let (rc, ec) = (cues(rk), cues(ek));
    let report = compare(retail, engine, &rc, &ec, tolerance, physical, 1);
    let mut taken = (vec![false; rk.len()], vec![false; ek.len()]);
    // The key at `t` under `id` nearest the wanted levels, so two layers of
    // one tone keyed together do not pair crossed.
    fn claim(
        keys: &[Key],
        cues: &[Cue],
        taken: &mut [bool],
        t: u64,
        id: i32,
        like: Option<Key>,
    ) -> Option<Key> {
        let far = |k: &Key| {
            like.map_or(0, |w| {
                (i32::from(k.left) - i32::from(w.left)).abs()
                    + (i32::from(k.right) - i32::from(w.right)).abs()
            })
        };
        let i = (0..keys.len())
            .filter(|&i| !taken[i] && cues[i].t == t && cues[i].id == id)
            .min_by_key(|&i| far(&keys[i]))?;
        taken[i] = true;
        Some(keys[i])
    }
    let mut out = BusReport {
        retail: report.retail_cues,
        engine: report.engine_cues,
        paired: report.matched.len(),
        ..Default::default()
    };
    for (p, late) in report
        .matched
        .iter()
        .map(|p| (p, false))
        .chain(report.timing.iter().map(|p| (p, true)))
    {
        let Some(r) = claim(rk, &rc, &mut taken.0, p.retail_vsync, p.id, None) else {
            continue;
        };
        let Some(e) = claim(ek, &ec, &mut taken.1, p.engine_tick, p.id, Some(r)) else {
            continue;
        };
        if late {
            out.late.push((r, p.dt));
        } else {
            *out.dt.entry(p.dt).or_default() += 1;
        }
        if (r.left, r.right, r.reverb) != (e.left, e.right, e.reverb) {
            out.level.push(Difference {
                retail: r,
                engine: e,
            });
        }
        out.voice += usize::from(r.voice != e.voice);
    }
    let lone = |list: &[LoneCue], keys: &[Key], cues: &[Cue], taken: &mut [bool]| -> Vec<Key> {
        list.iter()
            .filter_map(|c| claim(keys, cues, taken, c.t, c.id, None))
            .collect()
    };
    out.missing = lone(&report.missing, rk, &rc, &mut taken.0);
    out.extra = lone(&report.extra, ek, &ec, &mut taken.1);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(t: u64, pitch: u16, left: i16) -> Key {
        Key {
            t,
            voice: 0,
            cue: false,
            left,
            right: left,
            pitch,
            adsr: (0x80FF, 0x5FCB),
            reverb: true,
        }
    }

    /// A repeating score pairs on the film's one offset, a wrong level is a
    /// difference and not a missing key, and what one film runs past the
    /// other's end counts on neither side.
    #[test]
    fn the_score_pairs_on_one_offset_over_the_shared_span() {
        let retail: Vec<Key> = (0..8).map(|i| key(10 + i * 7, 1000, 500)).collect();
        let mut engine: Vec<Key> = (0..6).map(|i| key(110 + i * 7, 1000, 500)).collect();
        engine[2].left = 400;
        engine.remove(4);
        let r = compare_score(&retail, &engine, ((1, 70), (101, 147)), 2);
        assert_eq!(r.offset, 100);
        assert_eq!((r.retail, r.paired, r.level.len()), (6, 5, 1));
        assert_eq!((r.missing.len(), r.extra.len()), (1, 0));
        assert_eq!(r.missing[0].t, 38);
    }

    /// A key on the first film's first vsync has no partner in the other film,
    /// and it takes none from a repeat of its note three vsyncs on: Orb's
    /// Hyper Heal opens on such a run, each note at another pan.
    #[test]
    fn a_key_at_the_films_edge_takes_no_later_keys_partner() {
        let pans = [(1269, 881), (625, 977), (179, 1120)];
        let row = |t: u64, (l, r): (i16, i16)| Key {
            right: r,
            ..key(t, 1112, l)
        };
        let retail: Vec<Key> = (0..3).map(|i| row(i as u64 * 3, pans[i])).collect();
        let engine: Vec<Key> = (1..3).map(|i| row(100 + i as u64 * 3, pans[i])).collect();
        let r = compare_score(&retail, &engine, ((0, 60), (100, 160)), 3);
        assert_eq!((r.offset, r.paired, r.level.len()), (100, 2, 0));
        assert_eq!((r.missing.len(), r.extra.len()), (0, 0));
    }

    /// A fade is its run of steps, and two fades one way apart by a rest are
    /// two: Palma's, under the summon's.
    #[test]
    fn a_fade_ends_where_its_steps_turn_or_rest() {
        let steps = [
            (1, 215),
            (2, 211),
            (6, 207),
            (100, 207),
            (101, 203),
            (105, 0),
            (109, 4),
        ];
        let music = Music {
            levels: steps.to_vec(),
        };
        assert_eq!(music.fades(), [207, 0, 4]);
        assert_eq!((music.level_at(0), music.level_at(5)), (None, Some(211)));
    }
}
