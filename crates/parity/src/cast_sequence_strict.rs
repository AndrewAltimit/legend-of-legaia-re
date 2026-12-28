//! The cast-sequence oracle's strict half: pixel scores, worst moments, the
//! `rand()` ledger and the configuration they hold under
//! (`docs/tooling/cast-sequence-oracle.md`, "The strict film score").
//!
//! `within` forgives anything an `8 x 8` block mean absorbs, and a film's mean
//! forgives anything short. This module asks the two stricter questions of the
//! same pairs: how many pixels are retail's
//! ([`crate::retail_compare_image::pixel_scores`]), and where the film is at
//! its worst and for how long ([`moments`]).
//!
//! A pixel score is only worth reading when both sides drew under one
//! configuration ([`StrictConfig`]) and a pass that differs is known to be the
//! same pass. The `rand()` words say the second: the battle frame driver draws
//! at the head of every pass, so two passes that opened and closed on the same
//! words are the same pass of the same fight ([`RandLedger`]).

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::cast_sequence::{FrameClass, Key, Pair, Segment, Side, align};

/// `step` below which a pass is weak: more than 2% of the frame (1433 of
/// 71680 pixels) is two or more 5-bit steps off on some channel.
pub const WEAK_STEP: f64 = 0.98;

/// `exact` a neighbouring pass must gain over the paired one before the pair
/// is called a pass off.
pub const SHIFT_GAIN: f64 = 0.02;

/// Passes either side of the paired one tried by the pairing check.
pub const NEAR_PASSES: i64 = 2;

/// Draws searched for between two words of the generator. The longest pass
/// the recordings hold (a hit's burst) makes a few hundred.
const MAX_DRAWS: u32 = 4096;

/// A run of weak passes under one key.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Moment {
    pub key: Key,
    /// First and last retail vsync the run was grabbed on.
    pub retail_vsync: (u64, u64),
    pub engine_tick: (u64, u64),
    /// Vsyncs the run was on screen.
    pub vsyncs: u64,
    pub passes: usize,
    /// The weakest pass: its vsync, tick and scores.
    pub worst_vsync: u64,
    pub worst_tick: u64,
    pub exact: f64,
    pub step: f64,
    pub within: f64,
    /// Means over the run's pairs.
    pub mean_exact: f64,
    pub mean_step: f64,
    /// [`rank`] of the run.
    pub rank: f64,
    /// Passes the engine's matching frame stands from the paired one, where
    /// most of the run matches a neighbour better: a pass the pairing or the
    /// engine's timing has one off, not a wrong drawing.
    pub shift: Option<i64>,
    /// Pairs of the run whose passes closed on the same `rand()` word, of
    /// those that carry one: near all, and the pairing is proven.
    pub same_word: (usize, usize),
}

/// A moment's rank: the worst pass's share of pixels past one step, times the
/// square root of the vsyncs it lasted. Depth counts in full and length with
/// diminishing return, so a short hole in the picture is not buried under a
/// long run of faint noise, and a fault held four times as long ranks twice
/// as high.
pub fn rank(worst_step: f64, vsyncs: u64) -> f64 {
    (1.0 - worst_step) * (vsyncs as f64).sqrt()
}

/// The runs of consecutive weak passes of a film, worst first.
///
/// A white flash or a dark frame is out of the means (two blank frames agree
/// and say nothing), but a flash only one side shows is a fault, so those
/// pairs do count here: they can add a moment and never hide one. A frame of
/// a CD-seek wait the engine's drive answered sooner is the drive's and is
/// left out.
pub fn moments(pairs: &[Pair]) -> Vec<Moment> {
    let live: Vec<&Pair> = pairs
        .iter()
        .filter(|p| p.class != FrameClass::DriveHold)
        .collect();
    // A pass is on screen until the next grab: the grabs' own spacing.
    let gap = live
        .windows(2)
        .map(|w| w[1].retail_vsync.saturating_sub(w[0].retail_vsync))
        .filter(|&d| d > 0)
        .min()
        .unwrap_or(1);
    let mut out = Vec::new();
    let mut run: Vec<&Pair> = Vec::new();
    for p in &live {
        let joins = run
            .last()
            .is_some_and(|l| l.key == p.key && p.retail_vsync <= l.retail_vsync + 2 * gap);
        if p.step >= WEAK_STEP || !joins {
            out.extend(moment(&run, gap));
            run.clear();
        }
        if p.step < WEAK_STEP {
            run.push(p);
        }
    }
    out.extend(moment(&run, gap));
    out.sort_by(|a, b| b.rank.total_cmp(&a.rank));
    out
}

fn moment(run: &[&Pair], gap: u64) -> Option<Moment> {
    let (first, last) = (run.first()?, run.last()?);
    let worst = run.iter().min_by(|a, b| a.step.total_cmp(&b.step))?;
    let n = run.len() as f64;
    let vsyncs = last.retail_vsync - first.retail_vsync + gap;
    let mut shown: Vec<u64> = run.iter().map(|p| p.shown_vsync).collect();
    shown.dedup();
    let mut by_shift: BTreeMap<i64, usize> = BTreeMap::new();
    for p in run {
        *by_shift.entry(p.shift().unwrap_or(0)).or_default() += 1;
    }
    let shift = by_shift
        .into_iter()
        .find(|&(s, c)| s != 0 && 2 * c > run.len())
        .map(|(s, _)| s);
    Some(Moment {
        key: first.key,
        retail_vsync: (first.retail_vsync, last.retail_vsync),
        engine_tick: (first.engine_tick, last.engine_tick),
        vsyncs,
        passes: shown.len(),
        worst_vsync: worst.retail_vsync,
        worst_tick: worst.engine_tick,
        exact: worst.exact,
        step: worst.step,
        within: worst.within,
        mean_exact: run.iter().map(|p| p.exact).sum::<f64>() / n,
        mean_step: run.iter().map(|p| p.step).sum::<f64>() / n,
        rank: rank(worst.step, vsyncs),
        shift,
        same_word: (
            run.iter().filter(|p| p.same_word == Some(true)).count(),
            run.iter().filter(|p| p.same_word.is_some()).count(),
        ),
    })
}

/// One battle pass of a recording: the key it opened on and the `rand()`
/// words it opened and closed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pass {
    /// The row time its state is read on last.
    pub t: u64,
    pub key: Key,
    pub word_in: u32,
    pub word_out: u32,
}

/// Retail's passes, off the rows each `VSync` wait ended on.
pub fn retail_passes(side: &Side) -> Vec<Pass> {
    let ends = side.wait_end_rows();
    ends.windows(2)
        .filter_map(|w| {
            let (a, b) = (&side.rows[w[0]], &side.rows[w[1]]);
            Some(Pass {
                t: b.t,
                key: Key::of(a.st7, a.phase),
                word_in: a.rand?,
                word_out: b.rand?,
            })
        })
        .collect()
}

/// The engine's, off the recorder's `pass` / `rand_in` columns. The pass the
/// recording opens on ran ahead of it and is left out.
pub fn engine_passes(side: &Side) -> Vec<Pass> {
    let mut out: Vec<Pass> = Vec::new();
    for w in side.rows.windows(2) {
        let (prev, r) = (&w[0], &w[1]);
        let (Some((id, word_in)), Some(word_out)) = (r.pass, r.rand) else {
            continue;
        };
        if prev.pass.is_some_and(|(p, _)| p != id) {
            out.push(Pass {
                t: r.t,
                key: Key::of(prev.st7, prev.phase),
                word_in,
                word_out,
            });
        } else if let Some(p) = out.last_mut() {
            p.t = r.t;
            p.word_out = word_out;
        }
    }
    out
}

/// Draws the BIOS generator makes to get from `a` to `b`.
pub fn draws_between(a: u32, b: u32) -> Option<u32> {
    let mut s = a;
    (0..=MAX_DRAWS).find(|&n| {
        if n > 0 {
            s = s.wrapping_mul(0x41C6_4E6D).wrapping_add(0x3039);
        }
        s == b
    })
}

/// Where the two streams part.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Split {
    pub key: Key,
    /// Passes into the key's run.
    pub ordinal: usize,
    pub retail_vsync: u64,
    pub engine_tick: u64,
    /// Draws each side made on the pass; `None` where the closing word is not
    /// within reach of the opening one (a harness re-seat inside the pass).
    pub retail_draws: Option<u32>,
    pub engine_draws: Option<u32>,
    /// Passes each side ran under the key, where that is what parts them: the
    /// draws agree to the end of the shorter run.
    pub run_passes: Option<(usize, usize)>,
}

/// The two recordings' `rand()` streams, pass by pass.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RandLedger {
    pub retail_passes: usize,
    pub engine_passes: usize,
    /// Passes aligned on both sides.
    pub compared: usize,
    /// Of those, the ones that opened on the same word.
    pub opened_alike: usize,
    /// Of those, the ones that also closed on the same word.
    pub agreed: usize,
    /// The first place the streams part; `None` when they never do.
    pub first_split: Option<Split>,
    /// The streams stood apart on the first pass compared.
    pub opened_apart: bool,
    /// Every pass that opened on one word and closed on two, and every key
    /// the sides ran for different pass counts. On a free run only the first
    /// means anything on its own; a forced run opens each pass on retail's
    /// word, so each is a draw-count fault of its own.
    pub splits: Vec<Split>,
}

/// Compare the two streams, the passes aligned as the frames are: runs of one
/// key by longest common subsequence, then by ordinal.
pub fn rand_ledger(retail: &[Pass], engine: &[Pass]) -> RandLedger {
    let runs = |p: &[Pass]| -> Vec<Segment> {
        let mut out: Vec<Segment> = Vec::new();
        for (i, p) in p.iter().enumerate() {
            match out.last_mut() {
                Some(s) if s.key == p.key => s.end = i as u64,
                _ => out.push(Segment {
                    key: p.key,
                    start: i as u64,
                    end: i as u64,
                }),
            }
        }
        out
    };
    let (rr, er) = (runs(retail), runs(engine));
    let mut l = RandLedger {
        retail_passes: retail.len(),
        engine_passes: engine.len(),
        ..RandLedger::default()
    };
    for (ri, ei) in align(&rr, &er) {
        let (rs, es) = (&rr[ri], &er[ei]);
        let shared = rs.len().min(es.len()) as usize;
        for k in 0..shared {
            let (r, e) = (
                &retail[rs.start as usize + k],
                &engine[es.start as usize + k],
            );
            if l.compared == 0 {
                l.opened_apart = r.word_in != e.word_in;
            }
            l.compared += 1;
            if r.word_in != e.word_in {
                continue;
            }
            l.opened_alike += 1;
            if r.word_out == e.word_out {
                l.agreed += 1;
                continue;
            }
            l.splits.push(Split {
                key: rs.key,
                ordinal: k,
                retail_vsync: r.t,
                engine_tick: e.t,
                retail_draws: draws_between(r.word_in, r.word_out),
                engine_draws: draws_between(e.word_in, e.word_out),
                run_passes: None,
            });
        }
        // The recordings end where they end: the last run of either is cut.
        let cut = ri + 1 == rr.len() || ei + 1 == er.len();
        if rs.len() != es.len() && !cut {
            let (r, e) = (
                &retail[rs.start as usize + shared - 1],
                &engine[es.start as usize + shared - 1],
            );
            l.splits.push(Split {
                key: rs.key,
                ordinal: shared,
                retail_vsync: r.t,
                engine_tick: e.t,
                retail_draws: None,
                engine_draws: None,
                run_passes: Some((rs.len() as usize, es.len() as usize)),
            });
        }
    }
    // A key only one side ran, between two both did: passes the other never
    // drew for (a module's `0xFF` pass where the body returns on its last arm).
    let pairs = align(&rr, &er);
    for w in pairs.windows(2) {
        let ((r0, e0), (r1, e1)) = (w[0], w[1]);
        let (rt, et) = (retail[rr[r0].end as usize].t, engine[er[e0].end as usize].t);
        let lone = |s: &Segment, run_passes| Split {
            key: s.key,
            ordinal: 0,
            retail_vsync: rt,
            engine_tick: et,
            retail_draws: None,
            engine_draws: None,
            run_passes: Some(run_passes),
        };
        l.splits.extend(
            rr[r0 + 1..r1]
                .iter()
                .map(|s| lone(s, (s.len() as usize, 0))),
        );
        l.splits.extend(
            er[e0 + 1..e1]
                .iter()
                .map(|s| lone(s, (0, s.len() as usize))),
        );
    }
    l.splits.sort_by_key(|s| s.engine_tick);
    l.first_split = l.splits.first().cloned();
    l
}

/// The `LEGAIA_CAST_RAND_TRACK` text that seats every pass of a film on
/// retail's word: `state phase word` per pass from vsync `from`, behind the
/// `every-pass` line. The word is the one on the row the pass's `VSync` wait
/// ended on. The last row of a frame-counter value is not it: a pass that
/// takes longer than a vsync has drawn by then.
///
/// `opening` is the word the film's first pass opens on, for a film that
/// starts inside a state (`--physical`: the save state's own). Its recording
/// can open after the wait that let that pass go, or before an earlier one,
/// and after the pass has moved the phase on, so the word stands on a line of
/// its own: the first pass takes it whatever key it opens under, and the keys
/// count from the pass behind it.
pub fn every_pass_track(side: &Side, from: u64, opening: Option<u32>) -> String {
    let mut passes: Vec<(&crate::cast_sequence::Row, u32)> = side
        .wait_end_rows()
        .into_iter()
        .map(|i| &side.rows[i])
        .filter(|r| r.t >= from)
        .filter_map(|r| Some((r, r.rand?)))
        .collect();
    let mut s = String::from("every-pass\n");
    if let Some(word) = opening {
        if let Some(k) = passes.iter().take(4).position(|p| p.1 == word) {
            passes.drain(..=k);
        }
        s.push_str(&format!("opening {word}\n"));
    }
    for (i, (r, word)) in passes.iter().enumerate() {
        // Retail deals the next fighter's action on a pass that opens under
        // `0x5A`, where the port's action byte already reads `0`. The gate
        // that ends the battle opens under `0x5A` on both sides.
        let turns = r.st7 == 0x5A
            && passes[i + 1..]
                .iter()
                .find(|n| n.0.st7 != 0x5A)
                .is_some_and(|n| n.0.st7 < 0x5A);
        if turns {
            s.push_str(&format!("turn {word}\n"));
            continue;
        }
        let phase = match Key::of(r.st7, r.phase) {
            Key::State(_) => 0,
            Key::Module(p) | Key::Capture(p) => p,
        };
        s.push_str(&format!("{} {phase} {word}\n", r.st7));
    }
    s
}

/// The one configuration a strict score is valid under, as the two
/// recordings name it, and what is off it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StrictConfig {
    /// The recording's emulator, GPU and CPU core.
    pub emulator: String,
    pub renderer: String,
    pub core: String,
    /// The engine child's own account (`config.txt`).
    pub engine: BTreeMap<String, String>,
    /// Why the score is not a strict one. Empty: valid.
    pub problems: Vec<String>,
}

impl StrictConfig {
    pub fn valid(&self) -> bool {
        self.problems.is_empty()
    }

    /// `free`, `band` or `forced`: whose `rand()` words the film ran on.
    pub fn rand(&self) -> &str {
        self.engine.get("rand").map_or("?", String::as_str)
    }

    /// Read both recordings' accounts and hold them to the rule.
    pub fn read(retail: &Path, engine: &Path) -> Self {
        let read = |p: &Path| std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned());
        let log = ["stdout.txt", "pcsx.log", "manifest.txt"]
            .iter()
            .filter_map(|f| read(&retail.join(f)).ok())
            .collect::<String>();
        let engine = read(&engine.join("config.txt"))
            .unwrap_or_default()
            .lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.to_string(), v.trim().to_string()))
            .collect();
        Self::judge(&log, engine)
    }

    fn judge(log: &str, engine: BTreeMap<String, String>) -> Self {
        let after = |tag: &str| {
            log.split_once(tag)
                .and_then(|(_, r)| r.lines().next())
                .map(|l| l.trim().to_string())
        };
        let mut c = Self {
            emulator: if log.contains("pcsx-redux") || log.contains("PCSX-Redux") {
                "PCSX-Redux".into()
            } else {
                "unknown".into()
            },
            renderer: after("renderer=")
                .map(|r| r.split(';').next().unwrap_or("").to_string())
                .unwrap_or_else(|| "unknown".into()),
            core: after("CPU type:")
                .or_else(|| after("mode       :"))
                .unwrap_or_else(|| "unknown".into()),
            engine,
            problems: Vec::new(),
        };
        let mut bad = Vec::new();
        if c.emulator != "PCSX-Redux" {
            bad.push("the recording does not name its emulator".to_string());
        }
        if !c.renderer.contains("software") {
            bad.push(format!("recorded on the `{}` renderer", c.renderer));
        }
        if after("ppf        :").is_some_and(|p| !p.starts_with("none")) {
            bad.push("recorded on a patched disc".to_string());
        }
        if c.engine.is_empty() {
            bad.push("the engine recording has no config.txt".to_string());
        } else {
            // The film oracle's recordings are PCSX-Redux's, and so are the
            // rules the child has to draw and time by.
            for (k, want) in [
                ("retail_session", "1"),
                ("psx_mode", "1"),
                ("native", "320x240"),
                ("raster", "PcsxRedux"),
                ("enhancements", ""),
                ("toggles_off_retail", ""),
                ("cd_timing", "PcsxRedux"),
                ("ambient_env", ""),
                ("override_env", ""),
            ] {
                let got = c.engine.get(k).map_or("absent", String::as_str);
                if got != want {
                    bad.push(format!("engine {k} is `{got}`, not `{want}`"));
                }
            }
        }
        c.problems = bad;
        c
    }
}

/// The strict half of a film's report.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrictReport {
    /// Over the scene pairs, as `mean_within` is.
    pub pairs: usize,
    pub mean_exact: f64,
    pub median_exact: f64,
    pub mean_step: f64,
    pub median_step: f64,
    /// Mean share of pixels past one step that stand a pixel away
    /// ([`crate::retail_compare_image::moved_share`]).
    pub mean_moved: f64,
    /// Scene pairs with every pixel retail's.
    pub identical: usize,
    /// White and dark pairs, out of the means, and their own mean `exact`.
    pub blank_pairs: usize,
    pub blank_mean_exact: Option<f64>,
    /// Scene pairs a neighbouring pass matches better by [`SHIFT_GAIN`].
    pub shifted: usize,
    /// Scene pairs whose passes closed on the same `rand()` word, of those
    /// that carry one.
    pub same_word: (usize, usize),
    pub config: StrictConfig,
    pub rand: RandLedger,
    pub moments: Vec<Moment>,
}

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() {
        0.0
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

fn median(v: &[f64]) -> f64 {
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    match v.len() {
        0 => 0.0,
        n if n % 2 == 1 => v[n / 2],
        n => (v[n / 2 - 1] + v[n / 2]) / 2.0,
    }
}

/// Build the strict half from the scored pairs and the two recordings.
pub fn report(pairs: &[Pair], retail: &Side, engine: &Side) -> StrictReport {
    let scene: Vec<&Pair> = pairs
        .iter()
        .filter(|p| p.class == FrameClass::Scene)
        .collect();
    let blank: Vec<f64> = pairs
        .iter()
        .filter(|p| matches!(p.class, FrameClass::White | FrameClass::Dark))
        .map(|p| p.exact)
        .collect();
    let exact: Vec<f64> = scene.iter().map(|p| p.exact).collect();
    let step: Vec<f64> = scene.iter().map(|p| p.step).collect();
    StrictReport {
        pairs: scene.len(),
        mean_exact: mean(&exact),
        median_exact: median(&exact),
        mean_step: mean(&step),
        median_step: median(&step),
        mean_moved: mean(&scene.iter().map(|p| p.moved).collect::<Vec<_>>()),
        identical: exact.iter().filter(|&&e| e == 1.0).count(),
        blank_pairs: blank.len(),
        blank_mean_exact: (!blank.is_empty()).then(|| mean(&blank)),
        shifted: scene.iter().filter(|p| p.shift().is_some()).count(),
        same_word: (
            scene.iter().filter(|p| p.same_word == Some(true)).count(),
            scene.iter().filter(|p| p.same_word.is_some()).count(),
        ),
        config: StrictConfig::read(&retail.dir, &engine.dir),
        rand: rand_ledger(&retail_passes(retail), &engine_passes(engine)),
        moments: moments(pairs),
    }
}

/// The report's section for a human reader.
pub fn markdown(s: &StrictReport, top: usize) -> String {
    let c = &s.config;
    let mut o = format!(
        "\n## Strict score\n\n**`exact` {:.4}** (median {:.4}), **`step` {:.4}** (median {:.4}) over \
         {} scene pairs, {} of them identical. White and dark pairs, out of the means: {} (`exact` \
         {}). A neighbouring pass matches better on {} pairs; {} of {} pairs closed on retail's \
         `rand()` word.\n\nRecorded on {} ({}, {}); engine stream {}. {}\n",
        s.mean_exact,
        s.median_exact,
        s.mean_step,
        s.median_step,
        s.pairs,
        s.identical,
        s.blank_pairs,
        s.blank_mean_exact.map_or("-".into(), |m| format!("{m:.4}")),
        s.shifted,
        s.same_word.0,
        s.same_word.1,
        c.emulator,
        c.renderer,
        c.core,
        c.rand(),
        if c.valid() {
            "Configuration valid.".to_string()
        } else {
            format!("**Not a strict score**: {}.", c.problems.join("; "))
        }
    );
    o.push_str(&format!(
        "\n### Worst moments\n\nRuns of passes with `step` under {WEAK_STEP}, worst first. `rank` is \
         the worst pass's `1 - step` times the square root of the vsyncs; `shift` the passes the \
         engine's matching frame stands off.\n\n| rank | key | retail vsyncs | engine ticks | vsyncs \
         | passes | worst at | exact | step | within | shift | same word |\n\
         |---|---|---|---|---|---|---|---|---|---|---|---|\n"
    ));
    for m in s.moments.iter().take(top) {
        o.push_str(&format!(
            "| {:.3} | {} | {}..{} | {}..{} | {} | {} | {} / {} | {:.4} | {:.4} | {:.3} | {} | {}/{} |\n",
            m.rank,
            m.key,
            m.retail_vsync.0,
            m.retail_vsync.1,
            m.engine_tick.0,
            m.engine_tick.1,
            m.vsyncs,
            m.passes,
            m.worst_vsync,
            m.worst_tick,
            m.exact,
            m.step,
            m.within,
            m.shift.map_or("-".into(), |d| format!("{d:+}")),
            m.same_word.0,
            m.same_word.1,
        ));
    }
    let r = &s.rand;
    o.push_str(&format!(
        "\n### The rand stream\n\n{} passes compared (retail {}, engine {}): {} opened on one word, {} \
         of those closed on one. {}\n",
        r.compared,
        r.retail_passes,
        r.engine_passes,
        r.opened_alike,
        r.agreed,
        if r.opened_apart {
            "The streams stood apart on the first pass."
        } else if r.splits.is_empty() {
            "The streams never part."
        } else {
            "Splits, in film order:"
        }
    ));
    if !r.splits.is_empty() {
        o.push_str(
            "\n| key | pass | retail vsync | engine tick | retail draws | engine draws | run passes r/e |\n\
             |---|---|---|---|---|---|---|\n",
        );
        let n = |d: Option<u32>| d.map_or("-".to_string(), |d| d.to_string());
        for x in r.splits.iter().take(top) {
            o.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} | {} |\n",
                x.key,
                x.ordinal,
                x.retail_vsync,
                x.engine_tick,
                n(x.retail_draws),
                n(x.engine_draws),
                x.run_passes.map_or("-".into(), |(a, b)| format!("{a}/{b}")),
            ));
        }
    }
    o
}

/// `legaia-engine cast-sequence-rand-track`: write the every-pass `rand()`
/// track of a retail cast recording ([`every_pass_track`]).
#[derive(clap::Args, Debug)]
pub struct RandTrackArgs {
    /// Retail recording.
    #[arg(long)]
    pub retail: std::path::PathBuf,
    /// First vsync of the film (the cast's begin); the whole recording at `0`.
    #[arg(long, default_value_t = 0)]
    pub from: u64,
    /// The word the film's first pass opens on (a `--physical` film's state).
    #[arg(long)]
    pub opening: Option<u32>,
    #[arg(long)]
    pub out: std::path::PathBuf,
}

pub fn run_rand_track(a: RandTrackArgs) -> anyhow::Result<()> {
    let text = every_pass_track(&Side::read(&a.retail)?, a.from, a.opening);
    anyhow::ensure!(
        text.lines().count() > 1,
        "{}: no pass with a rand word",
        a.retail.display()
    );
    std::fs::write(&a.out, text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(v: u64, key: Key, step: f64) -> Pair {
        Pair {
            retail_vsync: v,
            shown_vsync: v - 4,
            engine_tick: v + 1000,
            key,
            into: 0,
            retail_st7: 0x35,
            engine_st7: 0x35,
            class: FrameClass::Scene,
            within: 1.0,
            mae: 0.0,
            exact: step - 0.1,
            step,
            moved: 0.0,
            near: None,
            same_word: None,
            retail_luma: 100.0,
            engine_luma: 100.0,
            fade: false,
        }
    }

    #[test]
    fn weak_passes_group_into_moments_by_key_and_gap() {
        let (a, b) = (Key::Module(1), Key::Module(2));
        let pairs: Vec<Pair> = [
            (100, a, 1.0),
            (102, a, 0.9),
            (104, a, 0.8),
            (106, a, 1.0),
            (108, a, 0.95),
            (110, b, 0.95),
        ]
        .map(|(v, k, s)| pair(v, k, s))
        .to_vec();
        let m = moments(&pairs);
        assert_eq!(m.len(), 3, "a whole pass and a key change both end a run");
        assert_eq!((m[0].retail_vsync, m[0].vsyncs), ((102, 104), 4));
        assert_eq!((m[0].worst_vsync, m[0].passes), (104, 2));
        assert!((m[0].rank - 0.4).abs() < 1e-9);
    }

    #[test]
    fn a_blank_frame_can_add_a_moment_and_a_drive_hold_cannot() {
        let k = Key::Module(1);
        let mut p = pair(100, k, 0.2);
        p.class = FrameClass::White;
        assert_eq!(moments(std::slice::from_ref(&p)).len(), 1);
        p.class = FrameClass::DriveHold;
        assert!(moments(&[p]).is_empty());
    }

    #[test]
    fn a_run_most_of_which_matches_a_neighbour_reads_its_shift() {
        let k = Key::Module(1);
        let mut v: Vec<Pair> = (0..3).map(|i| pair(100 + 2 * i, k, 0.9)).collect();
        v[0].near = Some((1, 1104, 0.95));
        v[1].near = Some((1, 1106, 0.95));
        // Under the gain: not a better match.
        v[2].near = Some((1, 1108, v[2].exact + 0.01));
        assert_eq!(moments(&v)[0].shift, Some(1));
        v[1].near = None;
        assert_eq!(moments(&v)[0].shift, None);
    }

    fn draw(mut s: u32, n: u32) -> u32 {
        for _ in 0..n {
            s = s.wrapping_mul(0x41C6_4E6D).wrapping_add(0x3039);
        }
        s
    }

    fn passes(seed: u32, runs: &[(Key, &[u32])]) -> Vec<Pass> {
        let (mut s, mut t, mut out) = (seed, 0, Vec::new());
        for &(key, draws) in runs {
            for &n in draws {
                let word_in = s;
                s = draw(s, n);
                t += 2;
                out.push(Pass {
                    t,
                    key,
                    word_in,
                    word_out: s,
                });
            }
        }
        out
    }

    #[test]
    fn the_ledger_names_the_first_pass_that_draws_another_count() {
        let (a, b) = (Key::Module(1), Key::Module(2));
        let r = passes(7, &[(a, &[1, 1, 5]), (b, &[2, 2])]);
        let same = rand_ledger(&r, &r);
        assert!(same.first_split.is_none() && !same.opened_apart);
        assert_eq!((same.compared, same.agreed), (5, 5));

        let e = passes(7, &[(a, &[1, 1, 4]), (b, &[2, 2])]);
        let l = rand_ledger(&r, &e);
        let s = l.first_split.unwrap();
        assert_eq!((s.key, s.ordinal), (a, 2));
        assert_eq!((s.retail_draws, s.engine_draws), (Some(5), Some(4)));
        assert_eq!(l.splits.len(), 1, "a drifted pass is not a second split");

        // A pass short under one key: the draws agree up to it.
        let e = passes(7, &[(a, &[1, 1]), (b, &[2, 2])]);
        let s = rand_ledger(&r, &e).first_split.unwrap();
        assert_eq!((s.key, s.run_passes), (a, Some((3, 2))));

        // A key retail never ran, its passes drawing one word each.
        let c = Key::Module(0xFF);
        let e = passes(7, &[(a, &[1, 1, 5]), (c, &[1]), (b, &[2, 2])]);
        let s = rand_ledger(&r, &e).first_split.unwrap();
        assert_eq!((s.key, s.run_passes), (c, Some((0, 1))));
    }

    #[test]
    fn the_configuration_is_judged_on_both_accounts() {
        let log = "  pcsx-redux : /x\n  ppf        : none (bypassed)\n  mode       : fast\n  config     : \
                   ISOLATED profile (/y; renderer=ship-default (software); cards=/z)\nCPU type: Dynarec\n";
        let good: BTreeMap<String, String> = [
            ("retail_session", "1"),
            ("psx_mode", "1"),
            ("native", "320x240"),
            ("raster", "PcsxRedux"),
            ("enhancements", ""),
            ("toggles_off_retail", ""),
            ("cd_timing", "PcsxRedux"),
            ("ambient_env", ""),
            ("override_env", ""),
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .into();
        let c = StrictConfig::judge(log, good.clone());
        assert!(c.valid(), "{:?}", c.problems);
        assert_eq!(c.core, "Dynarec");
        let mut e = good.clone();
        e.insert("raster".into(), "Gpu".into());
        assert_eq!(StrictConfig::judge(log, e).problems.len(), 1);
        assert!(!StrictConfig::judge("", good).valid());
        assert!(!StrictConfig::judge(log, BTreeMap::new()).valid());
    }

    #[test]
    fn a_forced_film_starts_on_the_word_its_state_held() {
        // Step-1 passes a vsync apart, one draw each: each row a wait end.
        let words: Vec<u32> = (0..6).map(|n| draw(7, n)).collect();
        let mut csv = String::from("vsync,st7,phase,step,frame,rand\n");
        for (i, w) in words.iter().enumerate().skip(1) {
            csv.push_str(&format!("{i},43,0,1,{i},{w}\n"));
        }
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("meta.csv"), csv).unwrap();
        let side = Side::read(dir.path()).unwrap();
        let track = |opening| every_pass_track(&side, 0, opening);
        let plain = track(None);
        let lines: Vec<&str> = plain.lines().skip(1).collect();
        assert!(lines.len() >= 3, "{plain}");
        // The pass let go ahead of the recording gets a line of its own.
        assert_eq!(
            track(Some(words[0])),
            format!("every-pass\nopening {}\n{}\n", words[0], lines.join("\n"))
        );
        // A wait ahead of the state's own pass is dropped.
        let word = lines[1].split(' ').nth(2).unwrap();
        assert_eq!(
            track(Some(word.parse().unwrap())),
            format!("every-pass\nopening {word}\n{}\n", lines[2..].join("\n"))
        );
    }

    /// The `0x5A` pass that deals the next fighter's action is a turn line;
    /// the one the battle ends on keeps its state.
    #[test]
    fn a_turn_change_has_its_own_line_and_the_end_gate_does_not() {
        let mut csv = String::from("vsync,st7,phase,step,frame,rand\n");
        for (i, st) in [81, 90, 10, 12, 81, 90, 224, 224].iter().enumerate() {
            csv.push_str(&format!("{i},{st},0,1,{i},{}\n", draw(7, i as u32)));
        }
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("meta.csv"), csv).unwrap();
        let track = every_pass_track(&Side::read(dir.path()).unwrap(), 0, None);
        let heads: Vec<&str> = track
            .lines()
            .filter_map(|l| l.split(' ').next())
            .filter(|h| ["turn", "90"].contains(h))
            .collect();
        assert_eq!(heads, ["turn", "90"], "{track}");
    }
}
