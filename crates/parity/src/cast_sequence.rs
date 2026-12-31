//! The per-cast frame-sequence oracle: a whole cast scored against retail
//! frame by frame (`docs/tooling/cast-sequence-oracle.md`).
//!
//! The retail comparison corpus scores one frame per save state, and a save
//! state holds one instant of a cast that runs for hundreds of vsyncs. Here
//! both sides record the whole cast instead: retail through the PCSX-Redux
//! probe `autorun_cast_sequence.lua`, the engine through `play-window`'s
//! `LEGAIA_DIAG_CAST_SEQ` recorder. Each side writes a directory holding
//! `meta.csv` (one row per vsync / tick: the action-SM state `ctx[+0x07]`,
//! the module phase `ctx[+0x279]`, the acting seat, retail's frame step and
//! main-loop frame counter) and its frames.
//!
//! # Pairing
//!
//! Frames are paired on the action-SM clock, not on wall time:
//!
//! 1. Each side's rows fold into **segments**, runs of one [`Key`]: the
//!    action state, except inside the slot-B module (`0x35` / `0x36`) and the
//!    capture module (`0x70`), where the key is the module phase - the module
//!    paces its own arms there, and which of the two band states an arm runs
//!    in is a separate observable from what it draws.
//! 2. The two segment lists are aligned by longest common subsequence on
//!    their keys, so a state one side visits and the other skips leaves the
//!    rest aligned.
//! 3. A retail frame grabbed on vsync `v` shows the frame built `lag` vsyncs
//!    earlier (retail double-buffers its packet pools; the displayed frame is
//!    two game frames, `2 * *(0x1F800393)` vsyncs, older than the RAM - see
//!    `retail-compare/battle-casts.md`, "Replayed casts"). It is keyed on the row at
//!    `v - lag`, `k` vsyncs of game time into its segment
//!    ([`Side::game_clock`]: a retail frame that ran past its step counts
//!    its step, not the vsyncs it took), and paired with the engine frame
//!    `k` ticks into the aligned engine segment, clamped to that segment's
//!    end. The engine renders the tick it just ran: no lag.
//!
//! # Score
//!
//! Each pair is scored with the retail-compare frame metric
//! ([`crate::retail_compare_image::score`], `within` = fraction of `8 x 8`
//! blocks within `24`). A pair whose retail frame is near-black (mean luma
//! below [`DARK_LUMA`]) or near-white (above [`WHITE_LUMA`], the summon
//! flash) is reported in its own count and left out of the mean: both sides
//! flashing white scores `1.0` and says nothing about what is under the flash.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::retail_compare_image::{DARK_LUMA, FRAME_H, FRAME_W, Frame, ImageScore, score};

/// Mean luma above which a retail frame is a white flash; the mirror of
/// [`DARK_LUMA`].
pub const WHITE_LUMA: f64 = 230.0;

/// The longest display lag retail shows (`2 *` the largest frame step the
/// band runs on, `4`).
pub(crate) const MAX_LAG: u64 = 8;

/// Game frames a retail grab's screen fade stands behind the RAM when only
/// the other ordering table links the fade's quad ([`Row::fade_back`]): one,
/// where the scene stands two ([`Side::shown_by_frame`]). The fade actor links
/// its `POLY_F4` into the table of the pass it steps for, so the table holding
/// it places the fade (`retail-compare/battle-effects.md`, "The screen fades read their
/// own table").
const FADE_FRAMES_BACK: u32 = 1;

/// What a segment is keyed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Key {
    /// An action-SM state outside the module bands.
    State(u8),
    /// Slot-B module phase `ctx[+0x279]`, states `0x35` / `0x36`.
    Module(u8),
    /// Capture-class module phase, state `0x70`.
    Capture(u8),
}

impl Key {
    pub fn of(st7: u8, phase: u8) -> Self {
        match st7 {
            0x35 | 0x36 => Self::Module(phase),
            0x70 => Self::Capture(phase),
            s => Self::State(s),
        }
    }
}

/// The battle-end states an end film writes in the `st7` column from the end
/// signal on (`cast-sequence.py --battle-end`, the probe's `LEGAIA_END_FILM`
/// and the recorder's `LEGAIA_DIAG_CAST_SEQ_END`): the results sequencer
/// `FUN_8004E568` has the frame, and the action state under it is stale. Each
/// is a segment of the report, so its length reads on both sides.
pub fn end_film_state_name(st7: u8) -> Option<&'static str> {
    Some(match st7 {
        0xE0 => "stream hold",
        0xE1 => "load hold",
        0xE2 => "results hold",
        0xE3 => "exit fade",
        0xE4 => "escape exit",
        0xE8 => "return load",
        0xE9 => "field",
        0xEA => "title",
        _ => return None,
    })
}

impl std::fmt::Display for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::State(s) => match end_film_state_name(*s) {
                Some(name) => write!(f, "end: {name}"),
                None => write!(f, "state 0x{s:02X}"),
            },
            Self::Module(p) => write!(f, "module phase {p}"),
            Self::Capture(p) => write!(f, "capture phase {p}"),
        }
    }
}

/// One metadata row: a retail vsync or an engine tick.
#[derive(Debug, Clone)]
pub struct Row {
    pub t: u64,
    pub st7: u8,
    pub phase: u8,
    /// Retail's adaptive frame step `*(0x1F800393)`; `0` on the engine side.
    pub step: u8,
    /// Retail's main-loop frame counter `gp+0x480` (`frame` column), when
    /// the probe recorded it: the vsyncs between two values are what one
    /// game frame really took.
    pub frame: Option<u32>,
    /// The acting seat in retail's numbering.
    pub acting: u8,
    /// The frame recorded on this row, if any.
    pub shot: Option<String>,
    /// Pixel geometry of a retail shot (`width`, `height`, `bpp`).
    pub geom: (usize, usize, u8),
    /// The engine's display-frame clock (`frames` column): it stands still on
    /// a tick the module's blocking seek holds the whole frame.
    pub display_frames: Option<u64>,
    /// The engine module's CD-seek wait on this tick, when it has one.
    pub drive: Option<DriveRow>,
    /// The engine's screen fade on this tick (`fade_white` / `fade_level`
    /// columns): `Some(level)`, the fade colour's brightest channel, while a
    /// fade actor runs; `None` with none. A recording made before the
    /// `fade_level` column reads `255` for any running fade.
    pub fade: Option<u8>,
    /// Retail's `fade_back` column: the passes the grab's screen fade stands
    /// behind the RAM, by which ordering table links the fade's quad
    /// (`retail_compare_battle::display_lag::fade_passes_back`): `2` (the
    /// current one, the two-pass law), `1` (only the other), `None` for no
    /// fade or a recording made before the column.
    pub fade_back: Option<u8>,
    /// The engine recorder's `over` column: this tick ran past its battle
    /// frame's step, a vsync the frame overran
    /// (`BattleFrameClock::span_extra`). No game time passes on it
    /// ([`Side::live_clock`]). `false` on retail rows and older recordings.
    pub over: bool,
    /// Retail's BIOS `rand()` seed word `0x80009010` (`rand` column). The
    /// battle frame driver draws once at the head of every pass, so a row
    /// whose word differs from the row before it is one a pass has started
    /// ahead of ([`Side::wait_ends`]).
    pub rand: Option<u32>,
    /// The engine's battle pass this tick belongs to and the `rand()` word
    /// the pass opened on (`pass` / `rand_in` columns). `None` on retail rows
    /// and on recordings made before the columns.
    pub pass: Option<(u64, u32)>,
    /// The live camera on this row (`cam.csv`: pitch, yaw, `TR` y, `TR` z),
    /// when the recording holds one. Every pass that turns it does so once.
    pub pose: Option<[i32; 4]>,
}

/// The engine recorder's drive columns (`drive_seek_arm`, `drive_poll_arm`,
/// `drive_busy`): the module's seek and poll arms
/// (`battle_cast_cue::module_drive_arms`) and the vsyncs the modelled drive
/// still owes after the tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DriveRow {
    pub seek_arm: u8,
    pub poll_arm: u8,
    pub busy: u32,
}

/// One side's recording.
#[derive(Debug, Clone)]
pub struct Side {
    pub dir: PathBuf,
    pub rows: Vec<Row>,
    /// The frames read so far, shared by the copies of a recording.
    pub read: FrameCache,
}

/// Decoded frames by row time. The passes of a scoring (the pairs, the pairing
/// check with each pair's neighbours, the strict pairing, the strips) read a
/// frame about six times over.
#[derive(Debug, Clone, Default)]
pub struct FrameCache(std::sync::Arc<std::sync::Mutex<BTreeMap<u64, std::sync::Arc<Frame>>>>);

/// Frames a [`FrameCache`] keeps, about 220 KB each: more than any film's, and
/// a longer one reads the rest again.
const FRAMES_KEPT: usize = 4096;

/// A run of one key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub key: Key,
    /// First and last row time (inclusive).
    pub start: u64,
    pub end: u64,
}

impl Segment {
    pub fn len(&self) -> u64 {
        self.end - self.start + 1
    }
    pub fn is_empty(&self) -> bool {
        false
    }
}

pub(crate) fn parse_csv(path: &Path) -> Result<Vec<BTreeMap<String, String>>> {
    let text = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    let mut lines = text.lines();
    let header: Vec<String> = lines
        .next()
        .context("empty meta.csv")?
        .split(',')
        .map(|s| s.trim().to_string())
        .collect();
    Ok(lines
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            header
                .iter()
                .cloned()
                .zip(l.split(',').map(|s| s.trim().to_string()))
                .collect()
        })
        .collect())
}

pub(crate) fn field<T: std::str::FromStr>(r: &BTreeMap<String, String>, k: &str) -> Option<T> {
    r.get(k).and_then(|v| v.parse().ok())
}

impl Side {
    /// Read a recording directory: the retail probe's (`vsync` column, `r_*.raw`
    /// frames) or the engine recorder's (`tick` column, `e_*.png` frames).
    pub fn read(dir: &Path) -> Result<Self> {
        let recs = parse_csv(&dir.join("meta.csv"))?;
        let mut rows = Vec::with_capacity(recs.len());
        let poses: BTreeMap<u64, [i32; 4]> = parse_csv(&dir.join("cam.csv"))
            .unwrap_or_default()
            .iter()
            .filter_map(|r| {
                let t = field::<u64>(r, "vsync").or_else(|| field(r, "tick"))?;
                let c = |k| field::<i32>(r, k);
                Some((t, [c("pitch")?, c("yaw")?, c("try")?, c("trz")?]))
            })
            .collect();
        for r in &recs {
            let Some(t) = field::<u64>(r, "vsync").or_else(|| field(r, "tick")) else {
                continue;
            };
            let shot = r.get("shot").filter(|s| !s.is_empty()).cloned();
            rows.push(Row {
                t,
                st7: field(r, "st7").unwrap_or(0),
                phase: field(r, "phase").unwrap_or(0),
                step: field(r, "step").unwrap_or(0),
                frame: field(r, "frame"),
                acting: field(r, "acting").unwrap_or(0),
                shot,
                geom: (
                    field(r, "w").unwrap_or(FRAME_W),
                    field(r, "h").unwrap_or(FRAME_H),
                    field(r, "bpp").unwrap_or(16),
                ),
                display_frames: field(r, "frames"),
                fade_back: field::<u8>(r, "fade_back").filter(|&b| b > 0),
                over: field::<u8>(r, "over").is_some_and(|o| o > 0),
                rand: field::<u32>(r, "rand"),
                pass: field::<u64>(r, "pass").zip(field::<u32>(r, "rand_in")),
                pose: poses.get(&t).copied(),
                fade: match field::<i32>(r, "fade_white") {
                    Some(w) if w >= 0 => Some(field(r, "fade_level").unwrap_or(255)),
                    _ => None,
                },
                drive: match (
                    field::<i32>(r, "drive_seek_arm"),
                    field::<i32>(r, "drive_poll_arm"),
                    field::<i32>(r, "drive_busy"),
                ) {
                    (Some(s), Some(p), Some(b)) if s >= 0 && p >= 0 => Some(DriveRow {
                        seek_arm: s as u8,
                        poll_arm: p as u8,
                        busy: b.max(0) as u32,
                    }),
                    _ => None,
                },
            });
        }
        if rows.is_empty() {
            bail!("{}: no metadata rows", dir.display());
        }
        Ok(Self {
            dir: dir.to_path_buf(),
            rows,
            read: FrameCache::default(),
        })
    }

    /// Keep the recording's first action: cut where the next actor takes over
    /// past the Done band. A recording runs its tail on from the Done band and
    /// can hold the next actors' whole turns; left in, the alignment's longest
    /// common subsequence prefers a later actor's complete run of states to the
    /// first actor's partial one (a capture that starts inside the strike loop).
    ///
    /// The first action is the one the first frame shows: a probe that logs
    /// from an inject ahead of the cast can hold an earlier actor's whole turn
    /// before it (`party_basic_attack_vs_gobu_gobu`: Gobu Gobu acts between the
    /// inject and Vahn's cast), and that turn's Done band is not the cut.
    ///
    /// A recording that opens in the Done band is still on the actor before
    /// the cast: a `--monster-pick` run injects at the AI's pick, which can
    /// fall while the previous actor's `0x51` plays out. Those leading rows
    /// are dropped first, or that actor's Done band would end the cast's
    /// recording before it began.
    pub fn first_action_only(self) -> Self {
        self.first_actions(1)
    }

    /// Without the first `n` rows of the recording.
    pub fn drop_leading(mut self, n: usize) -> Self {
        self.rows.drain(..n.min(self.rows.len()));
        self
    }

    /// [`Self::first_action_only`], for the first `n` actions of the round: a
    /// film that goes on past its Done band scores the turns behind it too.
    pub fn first_actions(mut self, n: usize) -> Self {
        let lead = self
            .rows
            .iter()
            .take_while(|r| matches!(r.st7, 0x50 | 0x51 | 0x5A | 0x65))
            .count();
        if lead < self.rows.len() {
            self.rows.drain(..lead);
        }
        let first_shot = self
            .rows
            .iter()
            .find(|r| r.shot.is_some())
            .map_or(0, |r| r.t);
        let mut done: Option<u8> = None;
        let mut left = n.max(1);
        let cut = self.rows.iter().position(|r| match done {
            Some(seat) if r.acting != seat || matches!(r.st7, 0x0A | 0x0C) => {
                left -= 1;
                done = None;
                left == 0
            }
            Some(_) => false,
            None => {
                if r.t >= first_shot && matches!(r.st7, 0x50 | 0x51 | 0x5A | 0x65) {
                    done = Some(r.acting);
                }
                false
            }
        });
        if let Some(cut) = cut {
            self.rows.truncate(cut);
        }
        self
    }

    /// The rows folded into runs of one key.
    pub fn segments(&self) -> Vec<Segment> {
        let mut out: Vec<Segment> = Vec::new();
        for r in &self.rows {
            let k = Key::of(r.st7, r.phase);
            match out.last_mut() {
                Some(s) if s.key == k && r.t == s.end + 1 => s.end = r.t,
                _ => out.push(Segment {
                    key: k,
                    start: r.t,
                    end: r.t,
                }),
            }
        }
        out
    }

    /// The engine's game clock at each row's time: one per tick, less the
    /// ticks a battle frame overran ([`Row::over`]). The engine's frames run
    /// past their step only where it models retail's overrun (an XA-loaded
    /// frame), and those vsyncs drain no timer, so the clock the pairing
    /// measures the engine's offset on skips them, as [`Side::game_clock`]
    /// skips retail's.
    pub fn live_clock(&self) -> BTreeMap<u64, u64> {
        let mut out = BTreeMap::new();
        let mut n = 0u64;
        for r in &self.rows {
            out.insert(r.t, n);
            if !r.over {
                n += 1;
            }
        }
        out
    }

    /// The **game clock** at every row: vsyncs of game time, the frame step
    /// summed over the game frames run so far.
    ///
    /// A game frame lasts `step` vsyncs when it keeps to the step its timers
    /// drain by, and longer when it overruns: the frame driver's `VSync(step)`
    /// (`0x800171C0`) then returns on the next vsync after the late frame
    /// ends, so the frame took `L > step` vsyncs while every drain still
    /// counted `step`. The game clock advances `step` per frame however long
    /// the frame took, spread evenly over its rows, so a slow retail frame
    /// costs no game time. The engine's clock is its tick less the ticks its
    /// frames overran ([`Side::live_clock`]).
    ///
    /// The frames it counts are the passes, not the counter's runs: a pass's
    /// state stands on the rows from the vsync after its wait ended to the
    /// next wait's end ([`Side::wait_ends`]), and it drains by the step its
    /// own counter run reads.
    ///
    /// `None` without the `frame` column (the engine, or an older capture).
    pub fn game_clock(&self) -> Option<Vec<u64>> {
        let ws = self.wait_ends()?;
        let n = self.rows.len();
        let mut out = vec![0u64; n];
        // The rows up to the first wait end hold the pass before the
        // recording's first counter run, on the step that run was paced by.
        let (first, _) = *ws.first()?;
        let lead = u64::from(self.frame_runs()?.first()?.2);
        // That pass ends on the first wait end, a vsync a game vsync on its
        // step: counted forward from row 0 instead, a lead of one row took
        // the whole step in one row.
        for (k, o) in out.iter_mut().enumerate().take(first + 1) {
            *o = (k as u64 + lead).saturating_sub(first as u64 + 1);
        }
        let mut base = lead;
        for (k, &(w, own)) in ws.iter().enumerate() {
            let end = ws.get(k + 1).map_or(n - 1, |&(e, _)| e);
            let len = (end - w) as u64;
            let own = u64::from(own);
            for j in 0..len {
                out[w + 1 + j as usize] = base + j * own / len;
            }
            base += own;
        }
        Some(out)
    }

    /// Per counter run, the row its `VSync` wait ended on and the step the
    /// pass after it drains by.
    ///
    /// The flip routine `FUN_80016B6C` runs once a frame's pass has built its
    /// table: it bumps the counter (`0x80016BA8`), waits out `VSync` on the
    /// step that pass drained by (`0x800171C0`), then flips and draws the
    /// table ([`Self::frame_runs`]). The next pass starts on the wait's end,
    /// so its state stands from the following vsync to the next wait end,
    /// whether or not its own bump has come yet: a pass that takes longer
    /// than a vsync shows its state a row or more ahead of its bump. The
    /// wait ends on the bump's own row when the pass ran past its step,
    /// otherwise that step after the wait before it; the `rand` column says
    /// which, since the battle frame driver draws at the head of the pass
    /// the wait lets go. A RAM image per vsync
    /// of PROT 0904's arm 4 reads it directly: the held rise's block stands
    /// at `3 / 10` on the row the counter turns `1598`, at `4 / 10` on the
    /// row after with the counter unchanged, and the counter turns `1599` a
    /// row later with the block still at `4 / 10`.
    fn wait_ends(&self) -> Option<Vec<(usize, u8)>> {
        let runs = self.frame_runs()?;
        let mut out: Vec<(usize, u8)> = Vec::with_capacity(runs.len());
        for (i, j, paced) in runs {
            let own = self.rows[j - 1].step.max(1);
            if i == 0 && self.opens_inside_a_pass(j) {
                continue;
            }
            // The next pass draws `rand()` at its head, on the vsync after the
            // wait: the first row past the bump whose word moved, up to the
            // next bump's row, places the wait end outright. The passes
            // before the bump drew theirs ahead of it.
            let drawn = (i + 1..=j.min(self.rows.len() - 1)).find(|&r| {
                matches!((self.rows[r].rand, self.rows[r - 1].rand), (Some(a), Some(b)) if a != b)
            });
            let w = match (drawn, out.last()) {
                (Some(r), _) => r - 1,
                // The first field frame behind a return, in a scene that draws
                // no word: the load ahead of it leaves nothing to count from.
                // A bump seen on the first field row itself stands a row
                // ahead of the wait's end, one seen a row later on it: so
                // read the scenes that do draw (`garmel`, `taiku` against
                // `kor`, `balden`).
                (None, Some(&(p, _))) if p + usize::from(paced) < i && self.opens_the_field(i) => {
                    (i + 1).min(j - 1)
                }
                // No word to read: the wait ends on the bump's row when the
                // pass ran past its step, otherwise that step after the wait
                // end before it.
                (None, Some(&(p, _))) => (p + usize::from(paced)).max(i).min(j - 1),
                // The recording's first run is cut by its start: its bump is
                // not row `i` but fell before it, a step ahead of the next
                // bump `j` on time. Counted from `i` instead, a recording that
                // opens mid-run gave the pass before it a whole step of game
                // time in a row or two and every pair of a `--physical`
                // film's opening segment, which starts on the state's own
                // first vsync, sat a pass late
                // (`battle_jouind_gilium_lv3_strike` `.970` to `.875`). A wait
                // end ahead of the first row is not in the recording; the
                // game clock's lead then covers the rows up to the next one.
                //
                // The words still say whether that guess is a wait end: a
                // pass draws at its head, so a guessed end whose next row
                // carries the same word let no pass go, and the wait end
                // lies ahead of the recording. `battle_korb2_aluru_cannon_mid_cast`
                // opens on four rows of one word, the next run's draw on its
                // second row: counted as a wait end, row `0` gave the cast a
                // phantom pass, every later pass of `0x2B` sat a game vsync
                // past the engine's, and each grab of a pass's last row paired
                // with the engine's next pass (`--retail-steps` `.859`).
                (None, None) => match j.checked_sub(usize::from(paced)) {
                    Some(w)
                        if self.rows.get(w.max(i) + 1).is_some_and(|n| {
                            matches!((n.rand, self.rows[w.max(i)].rand),
                                     (Some(a), Some(b)) if a == b)
                        }) =>
                    {
                        continue;
                    }
                    Some(w) => w.max(i),
                    None => continue,
                },
            };
            out.push((w, own));
        }
        Some(out)
    }

    /// Whether row `i` is the first of the field behind a battle's return.
    fn opens_the_field(&self, i: usize) -> bool {
        let field = |r: usize| self.rows[r].st7 == 0xE9;
        i > 0 && field(i) && !field(i - 1)
    }

    /// The game clock (`clock`, [`Self::game_clock`]) at the head of the pass
    /// whose rows hold the row at `t`: the row after the last wait end
    /// (`wait_ends`, [`Self::wait_end_rows`]) ahead of it. `None` for a row
    /// not in the recording or ahead of its first wait end.
    pub(crate) fn pass_head_clock(
        &self,
        clock: &[u64],
        wait_ends: &[usize],
        t: u64,
    ) -> Option<u64> {
        let i = self.rows.binary_search_by_key(&t, |r| r.t).ok()?;
        let w = *wait_ends.iter().rev().find(|&&w| w < i)?;
        clock.get(w + 1).copied()
    }

    /// The rows each pass's `VSync` wait ended on, in order
    /// ([`Self::wait_ends`]): the state and the `rand()` word the next pass
    /// opens on. Empty without the `frame` column.
    pub(crate) fn wait_end_rows(&self) -> Vec<usize> {
        self.wait_ends()
            .unwrap_or_default()
            .into_iter()
            .map(|(w, _)| w)
            .collect()
    }

    /// Whether the recording's first row was read inside a pass, between two
    /// of its draws: over the first counter run (rows `0..j`) the word moves
    /// on the second row alone, under one state and one camera, and the camera
    /// does turn by the next run's end. The moved word opened no pass there, so
    /// the wait end lies ahead of the recording. Counted as one, the rows of
    /// `battle_garmel_vera_v2_heal_mid_cast`'s opening pass stood for two and
    /// each later grab paired a pass late.
    fn opens_inside_a_pass(&self, j: usize) -> bool {
        let Some(next) = self.rows.get(j) else {
            return false;
        };
        let run = &self.rows[..j];
        let after = self.rows[j..].iter().take_while(|r| r.frame == next.frame);
        let f = &run[0];
        run.len() > 1
            && f.pose.is_some()
            && f.rand.is_some()
            && run[1].rand != f.rand
            && run[1..].iter().all(|r| r.rand == run[1].rand)
            && run
                .iter()
                .all(|r| (r.st7, r.phase, r.pose) == (f.st7, f.phase, f.pose))
            && after.last().is_some_and(|r| r.pose != f.pose)
    }

    /// The rows cut into game frames: `(first row, end row, step)` per run of
    /// one frame-counter value, `None` without the `frame` column.
    ///
    /// A run is the vsyncs between two counter bumps. The frame driver bumps
    /// the counter at its head (`0x80016BA8`), computes the next step into
    /// `0x1F800393`, waits `VSync(*(0x1F800392))` - the step the frame just
    /// drained by - and only then copies the new step down (`0x800171C0` /
    /// `0x800171D8`). So the wall time between two bumps is the wait of the
    /// frame *before* the run plus this frame's work, and the step it is
    /// paced on is the one the previous run's last row reads.
    fn frame_runs(&self) -> Option<Vec<(usize, usize, u8)>> {
        if self.rows.iter().any(|r| r.frame.is_none()) {
            return None;
        }
        let mut out = Vec::new();
        let mut i = 0;
        let mut paced: Option<u8> = None;
        while i < self.rows.len() {
            let f = self.rows[i].frame;
            let mut j = i;
            while j < self.rows.len()
                && self.rows[j].frame == f
                && self.rows[j].t == self.rows[i].t + (j - i) as u64
            {
                j += 1;
            }
            let own = self.rows[j - 1].step.max(1);
            out.push((i, j, paced.unwrap_or(own)));
            paced = Some(own);
            i = j;
        }
        Some(out)
    }

    /// Each game frame's real length against its step: `(first row time,
    /// vsyncs taken, step)` for every frame whose rows the recording holds
    /// whole. Empty without the `frame` column.
    pub fn frames(&self) -> Vec<(u64, u64, u8)> {
        let Some(runs) = self.frame_runs() else {
            return Vec::new();
        };
        let n = runs.len();
        runs.into_iter()
            .enumerate()
            // The first and last frame may be cut by the recording's ends.
            .filter(|&(k, _)| k > 0 && k + 1 < n)
            .map(|(_, (i, j, step))| (self.rows[i].t, (j - i) as u64, step))
            .collect()
    }

    /// The row whose state a frame grabbed on `row` displays, off the frame
    /// counter: the last row of the pass two wait ends back.
    ///
    /// The flip routine flips when its wait ends and then draws the table
    /// the pass before it built, so the image up between wait ends `k` and
    /// `k + 1` is the one built by the pass whose state stands on the rows up
    /// to wait end `k - 1` ([`Self::wait_ends`]). On frames that keep to a
    /// step of `1` or `2` this is the `2 * step` rule. A frame that ran past
    /// its step ends its wait on its bump's row, so the grab on that row
    /// still shows the image before and the next one the new image: on
    /// `horn_summon`'s phase 9, entered on a seven-vsync step-`4` frame, the
    /// close-up reaches the screen the vsync after the bump two frames on.
    /// PROT 0904's arm 4 is the case that separates this from a count of
    /// counter runs: its frames go from one vsync to three as the rise
    /// lands, and its grabs show the rise at `2`, `3`, `3`, `4`, `6`, `6`,
    /// `6`, `9` tenths, the block's value on exactly these rows.
    /// `None` without the `frame` column or before the recording holds that
    /// pass.
    fn shown_by_frame(&self, row: &Row) -> Option<u64> {
        self.shown_frames_back(row, 2)
    }

    /// The last row of the pass `back` wait ends behind the newest wait end
    /// ahead of `row`: [`Self::shown_by_frame`] at `back = 2`, the screen
    /// fade's own table at `back = 1` ([`FADE_FRAMES_BACK`]).
    fn shown_frames_back(&self, row: &Row, back: u32) -> Option<u64> {
        row.frame?;
        let ws = self.wait_ends()?;
        let i = self.rows.binary_search_by_key(&row.t, |r| r.t).ok()?;
        let k = ws.partition_point(|&(w, _)| w < i).checked_sub(1)?;
        let j = (k + 1).checked_sub(back as usize)?;
        Some(self.rows[ws[j].0].t)
    }

    /// Whether the run of `fade_back = 1` rows `ix` sits in is the fade's end.
    ///
    /// Only the other table links the quad in two places. A pass that has not
    /// reached its fade actor yet has linked nothing so far, and its own quad
    /// follows: the column goes back to `2`. A fade that stepped its last on
    /// the pass before links nothing again, and the column falls to `0` (`None` here). There
    /// the other table is the one waiting to be shown, not a younger fade on
    /// screen: the grabs of `0x8C`'s arm 5 at step `4` match the scene's own
    /// pass, fade and all, to a mean error of `.6`, and the pass after it to
    /// `12`.
    fn fade_spent_at(&self, ix: usize) -> bool {
        self.rows[ix..]
            .iter()
            .map(|r| r.fade_back)
            .find(|&f| f != Some(FADE_FRAMES_BACK as u8))
            == Some(None)
    }

    /// Whether the pass whose rows hold row `ix` links its own fade quad on a
    /// later row: a `fade_back = 1` grab inside it was read before the pass
    /// reached its fade actor, not off a younger fade.
    ///
    /// A pass that runs past its step is grabbed while its work is still
    /// running. Its first rows read `1` (the table it builds holds no quad
    /// yet) and its later rows `2`, and the screen shows the scene's own pass,
    /// fade and all: Seru `0x9B`, `0x9C`, `0x9D`, `0x9F`, `0x9A` and `0xA0`
    /// each open a 600-to-700-hblank pass on such a grab, which matches the
    /// scene's pass to `.987..1.0` and the fade's younger row worse, down to `.03`.
    /// A one-row pass that reads `1` (`0x82`, `0x8E`) has no later row and
    /// keeps the move.
    fn fade_links_later_in_pass(&self, ix: usize) -> bool {
        let Some(ws) = self.wait_ends() else {
            return false;
        };
        let end = ws
            .iter()
            .map(|&(w, _)| w)
            .find(|&w| w >= ix)
            .unwrap_or(self.rows.len() - 1);
        self.rows[ix + 1..=end.max(ix)]
            .iter()
            .any(|r| r.fade_back == Some(2))
    }

    fn row_at(&self, t: u64) -> Option<&Row> {
        let i = self.rows.binary_search_by_key(&t, |r| r.t).ok()?;
        self.rows.get(i)
    }

    /// Load the frame named on a row.
    pub fn frame(&self, row: &Row) -> Result<std::sync::Arc<Frame>> {
        let kept = || self.read.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(f) = kept().get(&row.t) {
            return Ok(f.clone());
        }
        let f = std::sync::Arc::new(self.read_frame(row)?);
        let mut kept = kept();
        if kept.len() < FRAMES_KEPT {
            kept.insert(row.t, f.clone());
        }
        Ok(f)
    }

    fn read_frame(&self, row: &Row) -> Result<Frame> {
        let name = row.shot.as_deref().context("row has no frame")?;
        let path = self.dir.join(name);
        if name.ends_with(".png") {
            return read_png_frame(&path);
        }
        let data = std::fs::read(&path).with_context(|| format!("read {}", path.display()))?;
        retail_raw_frame(&data, row.geom.0, row.geom.1, row.geom.2)
            .with_context(|| format!("decode {}", path.display()))
    }
}

/// A PCSX-Redux `takeScreenShot()` buffer (the displayed area, BGR555 or
/// BGR888) cropped to the compared `320 x 224`: the top rows of the display,
/// as the corpus crops the VRAM display rectangle.
pub fn retail_raw_frame(data: &[u8], w: usize, h: usize, bpp: u8) -> Result<Frame> {
    if w != FRAME_W || h < FRAME_H {
        bail!("display is {w}x{h}, not a {FRAME_W}-wide area with {FRAME_H} rows");
    }
    let mut rgb = Vec::with_capacity(FRAME_W * FRAME_H * 3);
    for y in 0..FRAME_H {
        for x in 0..FRAME_W {
            if bpp == 24 {
                let o = (y * w + x) * 3;
                let p = data.get(o..o + 3).context("short 24-bit buffer")?;
                rgb.extend_from_slice(&[p[2], p[1], p[0]]);
            } else {
                let o = (y * w + x) * 2;
                let p = data.get(o..o + 2).context("short 16-bit buffer")?;
                let px = psx_mednafen::bgr555_to_rgba8(u16::from_le_bytes([p[0], p[1]]));
                rgb.extend_from_slice(&px[..3]);
            }
        }
    }
    Ok(Frame { rgb, hires: None })
}

/// An engine recorder frame: a `320 x 224` RGB / RGBA PNG.
pub fn read_png_frame(path: &Path) -> Result<Frame> {
    let dec = png::Decoder::new(std::io::BufReader::new(
        std::fs::File::open(path).with_context(|| format!("open {}", path.display()))?,
    ));
    let mut reader = dec.read_info()?;
    let mut buf = vec![
        0;
        reader
            .output_buffer_size()
            .context("PNG frame size overflows usize")?
    ];
    let info = reader.next_frame(&mut buf)?;
    if (info.width as usize, info.height as usize) != (FRAME_W, FRAME_H) {
        bail!(
            "{}: {}x{}, not {FRAME_W}x{FRAME_H}",
            path.display(),
            info.width,
            info.height
        );
    }
    let n = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        other => bail!("unsupported PNG colour type {other:?}"),
    };
    let rgb = buf[..FRAME_W * FRAME_H * n]
        .chunks_exact(n)
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect();
    Ok(Frame { rgb, hires: None })
}

/// Which action of the round each segment belongs to: the count of Done bands
/// (`0x50` / `0x51` / `0x5A`) an earlier action left behind it.
fn action_of(segs: &[Segment]) -> Vec<u32> {
    let (mut n, mut acted, mut done) = (0, false, false);
    segs.iter()
        .map(|s| {
            match s.key {
                Key::State(0x50 | 0x51 | 0x5A) => done = acted,
                Key::State(st) if st >= 0xE0 => {}
                _ => {
                    n += u32::from(done);
                    (acted, done) = (true, false);
                }
            }
            n
        })
        .collect()
}

/// Align two segment lists on their keys (longest common subsequence):
/// `(retail index, engine index)` for each aligned pair.
///
/// Where the first list (retail's) holds more than one action, a segment
/// aligns only inside the action of its own number: two turns of a round walk
/// the same states, and a state one side skips would otherwise take the next
/// turn's.
pub fn align(a: &[Segment], b: &[Segment]) -> Vec<(usize, usize)> {
    let (n, m) = (a.len(), b.len());
    let (at, bt) = (action_of(a), action_of(b));
    let single = at.last().is_none_or(|&t| t == 0);
    let same = |i: usize, j: usize| a[i].key == b[j].key && (single || at[i] == bt[j]);
    let mut dp = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i][j] = if same(i, j) {
                dp[i + 1][j + 1] + 1
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < n && j < m {
        if same(i, j) {
            out.push((i, j));
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// How a retail frame is shifted back to the row it displays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lag {
    /// Two game frames back, off the frame counter
    /// (`Side::shown_by_frame`); `2 * frame step` read off the row the frame
    /// was grabbed on where the capture has no counter.
    Auto,
    Fixed(u64),
}

impl std::str::FromStr for Lag {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        if s == "auto" {
            Ok(Self::Auto)
        } else {
            Ok(Self::Fixed(
                s.parse().context("lag is `auto` or a vsync count")?,
            ))
        }
    }
}

/// What a scored pair's retail frame shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrameClass {
    Scene,
    White,
    Dark,
    /// A retail frame of a CD-seek wait arm past the engine's live frames
    /// there: retail's drive held longer, inside the window ([`DriveWait`]).
    DriveHold,
}

/// One retail frame and the engine frame paired with it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pair {
    /// Vsync the retail frame was grabbed on.
    pub retail_vsync: u64,
    /// The row it displays (`retail_vsync - lag`).
    pub shown_vsync: u64,
    pub engine_tick: u64,
    pub key: Key,
    /// How far into the retail segment the shown row sits: game-clock
    /// vsyncs ([`Side::game_clock`]) when the capture carries the frame
    /// counter, wall vsyncs otherwise. The engine frame paired with it is
    /// the same count of ticks into its segment.
    pub into: u64,
    pub retail_st7: u8,
    pub engine_st7: u8,
    pub class: FrameClass,
    pub within: f64,
    pub mae: f64,
    /// Fraction of pixels identical to retail's, and within one 5-bit step
    /// ([`crate::retail_compare_image::pixel_scores`]).
    #[serde(default)]
    pub exact: f64,
    #[serde(default)]
    pub step: f64,
    /// Fraction of pixels past one step that stand a pixel away on the
    /// engine's side ([`crate::retail_compare_image::moved_share`]).
    #[serde(default)]
    pub moved: f64,
    /// The best of the engine's neighbouring passes by `exact`, as `(passes
    /// from the paired one, tick, exact)`: the pairing check. `None` on an
    /// identical pair and without the recorder's `pass` column.
    #[serde(default)]
    pub near: Option<(i64, u64, f64)>,
    /// Whether the two passes closed on the same `rand()` word.
    #[serde(default)]
    pub same_word: Option<bool>,
    pub retail_luma: f64,
    pub engine_luma: f64,
    /// Paired on the screen fade's row, one game frame younger than the
    /// scene's ([`FADE_FRAMES_BACK`]).
    #[serde(default)]
    pub fade: bool,
}

impl Pair {
    /// Passes the engine's matching frame stands from the paired one, when a
    /// neighbour matches better by
    /// [`SHIFT_GAIN`](crate::cast_sequence_strict::SHIFT_GAIN).
    pub fn shift(&self) -> Option<i64> {
        self.near
            .filter(|n| n.2 > self.exact + crate::cast_sequence_strict::SHIFT_GAIN)
            .map(|n| n.0)
    }
}

/// One aligned (or unaligned) segment with its timing on both sides.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SegmentReport {
    pub key: Key,
    pub retail_len: Option<u64>,
    /// The retail segment's length on the game clock: its wall length less
    /// the vsyncs its slow frames ran past their step.
    #[serde(default)]
    pub retail_game_len: Option<u64>,
    /// Retail game frames inside the segment that took longer than their
    /// step, and the vsyncs they ran over by in all.
    #[serde(default)]
    pub overrun_frames: usize,
    #[serde(default)]
    pub overrun_vsyncs: u64,
    pub engine_len: Option<u64>,
    pub pairs: usize,
    /// Mean `within` over the segment's scene pairs.
    pub mean_within: Option<f64>,
    /// Engine ticks this segment's pairs were moved by to absorb a CD-seek
    /// wait ([`DriveWait::live_shift`]); `None` outside one's reach.
    #[serde(default)]
    pub drive_shift: Option<i64>,
}

/// The whole cast's comparison.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    pub label: String,
    pub lag: Lag,
    /// Whether retail frames were placed on the game clock
    /// ([`Side::game_clock`]) rather than on wall vsyncs.
    #[serde(default)]
    pub game_clock: bool,
    /// Mean `within` over the scene pairs (neither near-white nor near-black):
    /// the cast's single number.
    pub mean_within: f64,
    pub min_within: f64,
    pub valid_pairs: usize,
    pub white_pairs: usize,
    /// Mean `within` over the white pairs, for watching the flash level.
    pub white_mean_within: Option<f64>,
    pub dark_pairs: usize,
    /// Retail frames of a CD-seek wait the engine's drive answered sooner
    /// ([`FrameClass::DriveHold`]), out of the mean.
    #[serde(default)]
    pub drive_hold_pairs: usize,
    /// Retail frames with no engine counterpart (a segment the engine never
    /// ran, or a frame shown before the recording began).
    pub unpaired_retail: usize,
    /// Pairs whose two sides sit in different action states under one module
    /// phase key.
    pub state_mismatch_pairs: usize,
    /// Pairs taken on the screen fade's row ([`Pair::fade`]).
    #[serde(default)]
    pub fade_pairs: usize,
    pub retail_frames: usize,
    pub engine_frames: usize,
    pub segments: Vec<SegmentReport>,
    pub pairs: Vec<Pair>,
    /// The module's CD-seek wait and the window the pairing absorbed it in.
    #[serde(default)]
    pub drive_wait: Option<DriveWait>,
    /// The mean with the wait paired strictly, where a wait was absorbed.
    #[serde(default)]
    pub strict_mean_within: Option<f64>,
    /// The sound channel ([`crate::cast_sequence_sound`]), when both sides
    /// carry an `sfx.csv`.
    #[serde(default)]
    pub sound: Option<crate::cast_sequence_sound::SoundReport>,
    /// The pixel scores, worst moments and `rand()` ledger
    /// ([`crate::cast_sequence_strict`]).
    #[serde(default)]
    pub strict: Option<crate::cast_sequence_strict::StrictReport>,
}

/// Pair the two recordings and score every pair, absorbing a CD-seek wait
/// inside its window ([`DriveWait`]).
pub fn compare(label: &str, retail: &Side, engine: &Side, lag: Lag) -> Result<Report> {
    compare_with(label, retail, engine, lag, true)
}

/// The vsyncs past the engine's own wait that a retail wait may still take
/// and be absorbed: the larger of [`MAX_LAG`] and half the engine's wait.
pub fn drive_window_margin(engine_wait: u64) -> u64 {
    MAX_LAG.max(engine_wait / 2)
}

/// A module's CD-seek wait as the two recordings show it, and the window the
/// pairing absorbs it in (`docs/tooling/cast-sequence-oracle.md`, "CD-seek
/// waits").
///
/// The seek arm's `CdlSetloc` blocks the game loop while the drive finishes
/// the seek before it; the engine holds the whole frame there (its display
/// clock stands still), retail's blocked frame overruns its step. The poll
/// arm returns busy until the module's own seek completes, with the rest of
/// the frame running. How long either takes is the drive's seek time, which
/// the engine models once (`battle_cd_drive`, fitted to mednafen) and which
/// differs between emulators and drives.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriveWait {
    pub seek_arm: u8,
    pub poll_arm: u8,
    /// Engine ticks of the seek arm the blocking seek held whole.
    pub engine_frozen: u64,
    /// Engine ticks of the poll arm that returned busy on the drive.
    pub engine_poll_hold: u64,
    /// Retail's wall vsyncs in the two arms past the engine's own passes
    /// there: its wait, measured against the engine's arms.
    pub retail_wait: u64,
    /// The same on retail's game clock: the part of its wait the rest of the
    /// frame ran through (a blocked frame counts only its step).
    pub retail_live_wait: u64,
    /// The waits accepted, vsyncs: `0` up to the engine's (the model's) wait
    /// plus [`drive_window_margin`].
    pub window: (u64, u64),
    /// Retail's wait fell inside the window, so the pairing absorbed it.
    pub accepted: bool,
    /// Engine poll hold less retail's live wait: how far the frame content
    /// that ran through the wait stands ahead in the engine after it.
    pub live_shift: i64,
}

/// The engine's clock the pairing measures its offsets on
/// ([`compare_with`]): one per tick, less the ticks an absorbed seek held
/// whole (`frozen`) and the ticks a frame overran ([`Row::over`]), except
/// the overrun ticks ahead of the recording's first pass.
fn pairing_clock(rows: &[Row], frozen: &std::collections::BTreeSet<u64>) -> BTreeMap<u64, u64> {
    let mut live = BTreeMap::new();
    let mut n = 0u64;
    // A pass opened on the row after the gate's overruns at a step past it at
    // the earliest, so an overrun tick inside the first step, on the word the
    // gate's release left, is the gate's own frame.
    let gate_word = rows.get(1).and_then(|r| r.rand);
    let mut leading = true;
    for (i, r) in rows.iter().enumerate() {
        live.insert(r.t, n);
        leading &= r.over
            || i == 0
            || (i < usize::from(r.step.max(1)) && r.rand.is_some() && r.rand == gate_word);
        if !frozen.contains(&r.t) && (!r.over || leading) {
            n += 1;
        }
    }
    live
}

/// [`compare`], with the drive wait's tolerance on or off (`strict`).
pub fn compare_with(
    label: &str,
    retail: &Side,
    engine: &Side,
    lag: Lag,
    tolerate_drive: bool,
) -> Result<Report> {
    // The retail probe logs from the inject, which can sit an action or two
    // before the cast begins; only the rows its frames can display matter.
    let first = retail
        .rows
        .iter()
        .find(|r| r.shot.is_some())
        .map_or(0, |r| r.t.saturating_sub(MAX_LAG));
    let retail = &Side {
        dir: retail.dir.clone(),
        read: retail.read.clone(),
        rows: retail
            .rows
            .iter()
            .filter(|r| r.t >= first)
            .cloned()
            .collect(),
    };
    let rs = retail.segments();
    let es = engine.segments();
    // Retail's game clock, where the capture carries the frame counter: a
    // slow frame (one that ran past its step) then advances the pairing by
    // the step it drained, not by the vsyncs it took, so retail's overrun is
    // not scored as an engine that ran ahead.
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
    // Where a retail segment opens on the game clock: the head of the pass
    // whose rows it opens in. A pass that runs past its step shows the state
    // it left only on the rows its work had reached by then, while the game
    // clock spreads the pass's step over all of its rows, so a segment read
    // off its first row opened a game vsync or more into the pass, and the
    // engine's segment, opened on the pass's own tick, paired a pass early
    // from there on (Seru 0x9B's arm 2 opens two rows into the 700-hblank
    // pass that arms it, and its white fade-out paired off the pass's `rand()`
    // word on every other grab).
    let wait_ends = retail.wait_end_rows();
    let opens = |t: u64| -> u64 {
        clock
            .as_ref()
            .and_then(|c| retail.pass_head_clock(c, &wait_ends, t))
            .unwrap_or_else(|| game(t))
    };
    let frames = retail.frames();
    let aligned = align(&rs, &es);
    let to_engine: BTreeMap<usize, usize> = aligned.iter().copied().collect();
    let engine_shots: BTreeMap<u64, &Row> = engine
        .rows
        .iter()
        .filter(|r| r.shot.is_some())
        .map(|r| (r.t, r))
        .collect();
    let seg_of = |segs: &[Segment], t: u64| segs.iter().position(|s| s.start <= t && t <= s.end);

    // The module's CD-seek wait: its two arms' first aligned segments.
    let drive = engine.rows.iter().find_map(|r| r.drive);
    let mut wait: Option<DriveWait> = None;
    let mut wait_segs: Vec<(usize, usize)> = Vec::new();
    let mut frozen: std::collections::BTreeSet<u64> = Default::default();
    if let Some(d) = drive {
        for arm in [d.seek_arm, d.poll_arm] {
            if let Some(&(ri, ei)) = aligned
                .iter()
                .find(|&&(ri, _)| rs[ri].key == Key::Module(arm))
                && !wait_segs.contains(&(ri, ei))
            {
                wait_segs.push((ri, ei));
            }
        }
        let row_ix = |t: u64| engine.rows.binary_search_by_key(&t, |r| r.t).ok();
        let (mut held, mut hold, mut r_wall, mut r_game) = (0u64, 0u64, 0u64, 0u64);
        for &(ri, ei) in &wait_segs {
            let (rseg, eseg) = (&rs[ri], &es[ei]);
            let (mut seg_frozen, mut seg_hold) = (0u64, 0u64);
            for t in eseg.start..=eseg.end {
                let Some(i) = row_ix(t) else { continue };
                let row = &engine.rows[i];
                let still = i > 0
                    && row.display_frames.is_some()
                    && engine.rows[i - 1].display_frames == row.display_frames;
                if rseg.key == Key::Module(d.seek_arm) && still {
                    seg_frozen += 1;
                    frozen.insert(t);
                } else if rseg.key == Key::Module(d.poll_arm)
                    && row.drive.is_some_and(|x| x.busy > 0)
                {
                    seg_hold += 1;
                }
            }
            let own = eseg.len() - seg_frozen - seg_hold;
            let rgame = game(rseg.end).saturating_sub(game(rseg.start)) + 1;
            r_wall += rseg.len().saturating_sub(own);
            r_game += rgame.saturating_sub(own);
            held += seg_frozen;
            hold += seg_hold;
        }
        let engine_wait = held + hold;
        let window = (0, engine_wait + drive_window_margin(engine_wait));
        if !wait_segs.is_empty() {
            wait = Some(DriveWait {
                seek_arm: d.seek_arm,
                poll_arm: d.poll_arm,
                engine_frozen: held,
                engine_poll_hold: hold,
                retail_wait: r_wall,
                retail_live_wait: r_game,
                window,
                accepted: tolerate_drive && r_wall <= window.1,
                live_shift: hold as i64 - r_game as i64,
            });
        }
    }
    let absorb = wait.as_ref().filter(|w| w.accepted);
    if absorb.is_none() {
        frozen.clear();
    }
    // The engine's clock for the pairing offset: one per tick, less the ticks
    // an absorbed seek held whole.
    //
    // The ticks ahead of the recording's first pass count whatever their
    // `over` reads, as retail's rows ahead of its first wait end count on
    // [`Side::game_clock`]'s lead: a seat that opens inside an overrun
    // frame (`battle_kor_gaza_166_astral_wave_mid_cast`'s gate tick) left
    // the engine's first pass on the clock of the tick before it, a game
    // vsync behind retail's, and each grab of a pass's last row paired
    // with the engine's next pass (`--retail-steps` `.900`). The overrun may
    // begin a tick behind the gate ([`pairing_clock`]).
    let live = pairing_clock(&engine.rows, &frozen);
    let last_wait_ri = wait_segs.iter().map(|&(ri, _)| ri).max();
    // The engine ticks the absorbed shift may move a pair across: from the
    // wait's first arm to the end of the module band.
    let band = absorb.and_then(|_| {
        let lo = wait_segs.iter().map(|&(_, ei)| es[ei].start).min()?;
        let hi = es
            .iter()
            .filter(|s| matches!(s.key, Key::Module(_)))
            .map(|s| s.end)
            .max()?;
        Some((lo, hi))
    });
    // A post-wait segment pairs on one of two clocks: the module's arm clock
    // (shift `0`), or the clock the rest of the frame ran on through the wait
    // (`-live_shift`). Nothing between: a free search over the span would
    // also fit the one-tick offsets the wait has nothing to do with.
    let shifts: Vec<i64> = match absorb {
        Some(w) if w.live_shift != 0 => vec![0, -w.live_shift],
        _ => vec![0],
    };
    let nearest = |want: u64, lo: u64, hi: u64| -> Option<(u64, &Row)> {
        let before = engine_shots.range(lo..=want).next_back();
        let after = engine_shots.range(want..=hi).next();
        match (before, after) {
            (Some(b), Some(a)) => Some(if want - *b.0 <= *a.0 - want { b } else { a }),
            (b, a) => b.or(a),
        }
        .map(|(&t, &r)| (t, r))
    };

    // What each retail frame pairs with; the frames themselves are read and
    // scored below, on as many threads as there are.
    struct Job<'a> {
        row: &'a Row,
        shown: u64,
        shown_st7: u8,
        key: Key,
        ri: usize,
        into: u64,
        /// The engine frame per candidate shift, `(shift, tick, row)`.
        cands: Vec<(i64, u64, &'a Row)>,
        /// A retail frame of a wait arm past the engine's live frames there.
        hold: bool,
        /// Paired on the screen fade's row ([`FADE_FRAMES_BACK`]).
        fade: bool,
    }
    // The recording opens inside a capture-band arm: a harvested `*_mid_cast`
    // state is saved inside the frame whose module tick leaves the arm before
    // it (its RAM still reads that phase, with none of the arm's parts), so
    // the recording's first row is not where the arm began on the game clock.
    let opens_in_band = rs.first().is_some_and(|s| matches!(s.key, Key::Capture(_)));
    // The engine frame a retail frame showing row `shown` pairs with; `None`
    // when the row has no aligned engine segment.
    let pair_at = |ix: usize, shown: u64| -> Option<Job<'_>> {
        let row = &retail.rows[ix];
        let (shown_row, ri) = (retail.row_at(shown)?, seg_of(&rs, shown)?);
        let &ei = to_engine.get(&ri)?;
        let (rseg, eseg) = (&rs[ri], &es[ei]);
        // The engine row `into` live ticks into the segment, clamped to its
        // last tick.
        let base = live[&eseg.start];
        // That opening arm pairs back from its end, which both sides reach
        // on the same frame.
        let into = if ri == 0 && opens_in_band {
            let to_end = game(rseg.end).saturating_sub(game(shown));
            (live[&eseg.end] - base).saturating_sub(to_end)
        } else {
            game(shown).saturating_sub(opens(rseg.start))
        };
        let want = live
            .range(eseg.start..=eseg.end)
            .find(|&(t, &l)| !frozen.contains(t) && l - base >= into)
            .map_or(eseg.end, |(&t, _)| t);
        let live_len = live
            .range(eseg.start..=eseg.end)
            .filter(|&(t, _)| !frozen.contains(t))
            .count() as u64;
        let hold = absorb.is_some() && wait_segs.contains(&(ri, ei)) && into >= live_len;
        let post_wait = matches!(rseg.key, Key::Module(_)) && last_wait_ri.is_some_and(|w| ri > w);
        let mut cands = Vec::new();
        for &s in if post_wait { &shifts[..] } else { &[0][..] } {
            let got = match (s, band) {
                (0, _) | (_, None) => nearest(want, eseg.start, eseg.end),
                (s, Some((lo, hi))) => {
                    let w = (want as i64 + s).clamp(lo as i64, hi as i64) as u64;
                    nearest(w, lo, hi)
                }
            };
            if let Some((t, r)) = got {
                cands.push((s, t, r));
            }
        }
        if cands.is_empty() {
            return None;
        }
        Some(Job {
            row,
            shown,
            shown_st7: shown_row.st7,
            key: rseg.key,
            ri,
            into,
            cands,
            hold,
            fade: false,
        })
    };
    let mut jobs: Vec<Job<'_>> = Vec::new();
    let mut unpaired = 0usize;
    let mut retail_frames = 0usize;
    for (ix, row) in retail
        .rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.shot.is_some())
    {
        retail_frames += 1;
        let shown = match lag {
            // A recording that counts frames says which pass is up, and one
            // ahead of its first row is not in it: the grab has no pair. Two
            // steps back instead, a slow opening frame put the image of the
            // pass before the recording on its first rows
            // (`battle_jou_party_vahn_chain_late`: vsync `15` keyed on row `7`
            // and vsync `17` on row `6`).
            Lag::Auto if row.frame.is_some() => retail.shown_by_frame(row),
            Lag::Auto => row.t.checked_sub(2 * u64::from(row.step.max(1))),
            Lag::Fixed(n) => row.t.checked_sub(n),
        };
        let Some(job) = shown.and_then(|shown| pair_at(ix, shown)) else {
            unpaired += 1;
            continue;
        };
        // The screen fades read their own table: the fade actor links its
        // quad into the table of the pass it steps for, and where only the
        // other table holds it the grab shows the fade one game frame younger
        // than the scene ([`FADE_FRAMES_BACK`]). Where the engine frame the
        // scene pairs with shows a fade, the pair moves to the fade's row.
        let fade_job = (lag == Lag::Auto
            && row.fade_back == Some(FADE_FRAMES_BACK as u8)
            && !retail.fade_spent_at(ix)
            && !retail.fade_links_later_in_pass(ix)
            && job.cands[0].2.fade.is_some_and(|level| level > 0))
        .then(|| {
            retail
                .shown_frames_back(row, FADE_FRAMES_BACK)
                .or_else(|| row.t.checked_sub(u64::from(row.step.max(1))))
                .and_then(|shown| pair_at(ix, shown))
        })
        .flatten()
        .filter(|f| f.cands[0].2.fade.is_some());
        jobs.push(match fade_job {
            Some(f) => Job { fade: true, ..f },
            None => job,
        });
    }
    let scored = crate::parallel::parallel_map(
        &jobs,
        crate::parallel::default_jobs(),
        |j| -> Result<Vec<ImageScore>> {
            let r = retail.frame(j.row)?;
            j.cands
                .iter()
                .map(|(_, _, e)| Ok(score(&r, &*engine.frame(e)?)))
                .collect()
        },
    )
    .into_iter()
    .collect::<Result<Vec<_>>>()?;
    let class_of = |s: &ImageScore| {
        if s.retail_luma < DARK_LUMA {
            FrameClass::Dark
        } else if s.retail_luma > WHITE_LUMA {
            FrameClass::White
        } else {
            FrameClass::Scene
        }
    };
    // Each post-wait segment takes the clock its scene pairs score best on,
    // by the share of pixels equal to the bit: the tolerant share reads a
    // white swirl a pass late as nearly whole, and one real difference in a
    // few frames of the segment then moved every other pair off its pass.
    // what a segment shows runs on the module's arm clock (effects the arm
    // spawns) or on the clock that ran through the wait (a fade or a rise
    // spawned before it).
    let mut seg_shift: BTreeMap<usize, i64> = BTreeMap::new();
    if shifts.len() > 1 {
        let mut sums: BTreeMap<usize, Vec<(f64, usize)>> = BTreeMap::new();
        for (j, sc) in jobs.iter().zip(&scored) {
            if j.cands.len() != shifts.len() || class_of(&sc[0]) != FrameClass::Scene {
                continue;
            }
            let v = sums
                .entry(j.ri)
                .or_insert_with(|| vec![(0.0, 0); shifts.len()]);
            for (k, s) in sc.iter().enumerate() {
                v[k].0 += s.exact;
                v[k].1 += 1;
            }
        }
        for (ri, v) in sums {
            let best = (0..shifts.len())
                .max_by(|&a, &b| {
                    let m = |k: usize| v[k].0 / v[k].1.max(1) as f64;
                    m(a).total_cmp(&m(b))
                        .then(shifts[b].abs().cmp(&shifts[a].abs()))
                })
                .map_or(0, |k| shifts[k]);
            seg_shift.insert(ri, best);
        }
    }
    let pairs: Vec<Pair> = jobs
        .iter()
        .zip(&scored)
        .map(|(j, sc)| {
            let want = seg_shift.get(&j.ri).copied().unwrap_or(0);
            let k = j.cands.iter().position(|c| c.0 == want).unwrap_or(0);
            let (s, (_, et, erow)) = (&sc[k], &j.cands[k]);
            Pair {
                retail_vsync: j.row.t,
                shown_vsync: j.shown,
                engine_tick: *et,
                key: j.key,
                into: j.into,
                retail_st7: j.shown_st7,
                engine_st7: erow.st7,
                class: if j.hold {
                    FrameClass::DriveHold
                } else {
                    class_of(s)
                },
                within: s.within,
                mae: s.mae,
                exact: s.exact,
                step: s.exact_step,
                moved: 0.0,
                near: None,
                same_word: None,
                retail_luma: s.retail_luma,
                engine_luma: s.engine_luma,
                fade: j.fade,
            }
        })
        .collect();

    let scene: Vec<&Pair> = pairs
        .iter()
        .filter(|p| p.class == FrameClass::Scene)
        .collect();
    let white: Vec<&Pair> = pairs
        .iter()
        .filter(|p| p.class == FrameClass::White)
        .collect();
    let mean = |v: &[&Pair]| {
        (!v.is_empty()).then(|| v.iter().map(|p| p.within).sum::<f64>() / v.len() as f64)
    };

    let mut segments = Vec::new();
    let mut ej = 0usize;
    for (i, s) in rs.iter().enumerate() {
        if let Some(&e) = to_engine.get(&i) {
            // Engine-only segments that fall before this aligned one.
            while ej < e {
                segments.push(SegmentReport {
                    key: es[ej].key,
                    retail_len: None,
                    retail_game_len: None,
                    overrun_frames: 0,
                    overrun_vsyncs: 0,
                    engine_len: Some(es[ej].len()),
                    pairs: 0,
                    mean_within: None,
                    drive_shift: None,
                });
                ej += 1;
            }
            ej = e + 1;
        }
        let in_seg: Vec<&Pair> = scene
            .iter()
            .copied()
            .filter(|p| s.start <= p.shown_vsync && p.shown_vsync <= s.end)
            .collect();
        let over: Vec<&(u64, u64, u8)> = frames
            .iter()
            .filter(|(t, len, step)| s.start <= *t && *t <= s.end && *len > u64::from(*step))
            .collect();
        segments.push(SegmentReport {
            key: s.key,
            retail_len: Some(s.len()),
            retail_game_len: clock
                .as_ref()
                .map(|_| game(s.end).saturating_sub(game(s.start)) + 1),
            overrun_frames: over.len(),
            overrun_vsyncs: over
                .iter()
                .map(|(_, len, step)| len - u64::from(*step))
                .sum(),
            engine_len: to_engine.get(&i).map(|&e| es[e].len()),
            pairs: pairs
                .iter()
                .filter(|p| s.start <= p.shown_vsync && p.shown_vsync <= s.end)
                .count(),
            mean_within: mean(&in_seg),
            drive_shift: seg_shift.get(&i).copied(),
        });
    }
    for e in &es[ej.min(es.len())..] {
        segments.push(SegmentReport {
            key: e.key,
            retail_len: None,
            retail_game_len: None,
            overrun_frames: 0,
            overrun_vsyncs: 0,
            engine_len: Some(e.len()),
            pairs: 0,
            mean_within: None,
            drive_shift: None,
        });
    }

    let strict_mean_within = if absorb.is_some() {
        Some(compare_with(label, retail, engine, lag, false)?.mean_within)
    } else {
        None
    };
    Ok(Report {
        label: label.to_string(),
        lag,
        game_clock: clock.is_some(),
        mean_within: mean(&scene).unwrap_or(0.0),
        min_within: scene.iter().map(|p| p.within).fold(1.0, f64::min),
        valid_pairs: scene.len(),
        white_pairs: white.len(),
        white_mean_within: mean(&white),
        dark_pairs: pairs.iter().filter(|p| p.class == FrameClass::Dark).count(),
        drive_hold_pairs: pairs
            .iter()
            .filter(|p| p.class == FrameClass::DriveHold)
            .count(),
        unpaired_retail: unpaired,
        state_mismatch_pairs: pairs
            .iter()
            .filter(|p| p.retail_st7 != p.engine_st7)
            .count(),
        fade_pairs: pairs.iter().filter(|p| p.fade).count(),
        retail_frames,
        engine_frames: engine_shots.len(),
        segments,
        pairs,
        drive_wait: wait,
        strict_mean_within,
        sound: None,
        strict: None,
    })
}

/// Fill each pair's pairing check: its neighbouring passes' best `exact` and
/// whether the two passes closed on one `rand()` word.
fn check_pairing(pairs: &mut [Pair], retail: &Side, engine: &Side) -> Result<()> {
    // Each engine pass: its last row, and its last recorded frame.
    let mut passes: Vec<(u64, &Row, Option<&Row>)> = Vec::new();
    for r in &engine.rows {
        let Some((id, _)) = r.pass else { continue };
        match passes.last_mut() {
            Some(p) if p.0 == id => {
                p.1 = r;
                p.2 = r.shot.is_some().then_some(r).or(p.2);
            }
            _ => passes.push((id, r, r.shot.is_some().then_some(r))),
        }
    }
    let at = |t: u64| {
        let id = engine.row_at(t)?.pass?.0;
        passes.binary_search_by_key(&id, |p| p.0).ok()
    };
    type Check = (f64, Option<(i64, u64, f64)>, Option<bool>);
    let checks = crate::parallel::parallel_map(
        &*pairs,
        crate::parallel::default_jobs(),
        |p| -> Result<Check> {
            let r = retail.frame(retail.row_at(p.retail_vsync).context("retail row")?)?;
            let e = engine.frame(engine.row_at(p.engine_tick).context("engine row")?)?;
            let moved = crate::retail_compare_image::moved_share(&r, &e);
            let Some(i) = at(p.engine_tick) else {
                return Ok((moved, None, None));
            };
            let word = retail
                .row_at(p.shown_vsync)
                .and_then(|r| r.rand)
                .zip(passes[i].1.rand)
                .map(|(a, b)| a == b);
            if p.exact == 1.0 {
                return Ok((moved, None, word));
            }
            let mut best: Option<(i64, u64, f64)> = None;
            let n = crate::cast_sequence_strict::NEAR_PASSES;
            for d in (1..=n).flat_map(|d| [-d, d]) {
                let Some(e) = i
                    .checked_add_signed(d as isize)
                    .and_then(|k| passes.get(k)?.2)
                else {
                    continue;
                };
                let (exact, _) = crate::retail_compare_image::pixel_scores(&r, &*engine.frame(e)?);
                if best.is_none_or(|b| exact > b.2) {
                    best = Some((d, e.t, exact));
                }
            }
            Ok((moved, best, word))
        },
    );
    for (p, c) in pairs.iter_mut().zip(checks) {
        (p.moved, p.near, p.same_word) = c?;
    }
    Ok(())
}

/// The report for a human reader.
pub fn markdown(r: &Report, worst: usize, strip: &[Pair]) -> String {
    let mut s = format!("# Cast sequence: {}\n\n", r.label);
    s.push_str(&format!(
        "**Mean `within` {:.3}** over {} scene pairs (min {:.3}). White-flash pairs: {} (mean {}); \
         dark pairs: {}; retail frames with no engine counterpart: {}; pairs in different action \
         states: {}; pairs on the screen fade's row: {}. Retail frames {}, engine frames {}, \
         display lag {:?}, retail paced on {}.\n\n",
        r.mean_within,
        r.valid_pairs,
        r.min_within,
        r.white_pairs,
        r.white_mean_within
            .map_or("-".into(), |m| format!("{m:.3}")),
        r.dark_pairs,
        r.unpaired_retail,
        r.state_mismatch_pairs,
        r.fade_pairs,
        r.retail_frames,
        r.engine_frames,
        r.lag,
        if r.game_clock {
            "the game clock"
        } else {
            "wall vsyncs (no frame counter in the capture)"
        },
    ));
    if let Some(w) = &r.drive_wait {
        s.push_str(&format!(
            "**CD-seek wait** (module arms {} seek / {} poll): the engine held {} ticks whole on the \
             seek and {} on the poll; retail's wait read {} vsyncs ({} on the game clock) against a \
             window of {}..={}. {}\n\n",
            w.seek_arm,
            w.poll_arm,
            w.engine_frozen,
            w.engine_poll_hold,
            w.retail_wait,
            w.retail_live_wait,
            w.window.0,
            w.window.1,
            if w.accepted {
                format!(
                    "Absorbed: live shift {:+} ticks, {} retail hold frames out of the mean; strict \
                     pairing mean {}.",
                    w.live_shift,
                    r.drive_hold_pairs,
                    r.strict_mean_within.map_or("-".into(), |m| format!("{m:.3}"))
                )
            } else {
                "Outside the window or `--strict-drive`: paired strictly.".to_string()
            }
        ));
    }
    s.push_str("## Segments\n\n`retail game` is the segment on retail's game clock; `slow frames` counts the retail frames that ran past their step and the vsyncs they ran over by; `shift` is the engine ticks an absorbed CD-seek wait moved the segment's pairs by.\n\n| key | retail vsyncs | retail game | slow frames | engine ticks | pairs | mean within | shift |\n|---|---|---|---|---|---|---|---|\n");
    for g in &r.segments {
        let o = |v: Option<u64>| v.map_or("-".to_string(), |v| v.to_string());
        s.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} |\n",
            g.key,
            o(g.retail_len),
            o(g.retail_game_len),
            if g.overrun_frames == 0 {
                "-".to_string()
            } else {
                format!("{} (+{})", g.overrun_frames, g.overrun_vsyncs)
            },
            o(g.engine_len),
            g.pairs,
            g.mean_within.map_or("-".into(), |m| format!("{m:.3}")),
            g.drive_shift.map_or("-".into(), |d| format!("{d:+}"))
        ));
    }
    let mut w: Vec<&Pair> = r
        .pairs
        .iter()
        .filter(|p| p.class == FrameClass::Scene)
        .collect();
    w.sort_by(|a, b| a.within.total_cmp(&b.within));
    s.push_str("\n## Worst pairs\n\n| retail vsync (shown) | engine tick | key | into | within | mae | luma r/e |\n|---|---|---|---|---|---|---|\n");
    for p in w.iter().take(worst) {
        s.push_str(&pair_row(p));
    }
    if !strip.is_empty() {
        s.push_str("\n## Strip\n\n`strip.png`, one `retail | engine | |diff|` row per pair, top to bottom:\n\n| row | retail vsync (shown) | engine tick | key | into | within | mae | luma r/e |\n|---|---|---|---|---|---|---|---|\n");
        for (i, p) in strip.iter().enumerate() {
            s.push_str(&format!("| {i} {}", pair_row(p)));
        }
    }
    s
}

fn pair_row(p: &Pair) -> String {
    format!(
        "| {} ({}) | {} | {} | {} | {:.3} | {:.1} | {:.0}/{:.0} |\n",
        p.retail_vsync,
        p.shown_vsync,
        p.engine_tick,
        p.key,
        p.into,
        p.within,
        p.mae,
        p.retail_luma,
        p.engine_luma
    )
}

/// The strip's pairs: the worst scene pairs plus evenly spaced ones, in time
/// order.
pub fn strip_pairs(r: &Report, n: usize) -> Vec<Pair> {
    if n == 0 || r.pairs.is_empty() {
        return Vec::new();
    }
    let mut scene: Vec<&Pair> = r
        .pairs
        .iter()
        .filter(|p| p.class == FrameClass::Scene)
        .collect();
    scene.sort_by(|a, b| a.within.total_cmp(&b.within));
    // The worst pair of each segment, worst segments first: a segment the
    // engine gets wrong for its whole length would otherwise fill the strip.
    let mut seen = std::collections::BTreeSet::new();
    let mut pick: BTreeMap<u64, Pair> = scene
        .iter()
        .filter(|p| seen.insert(p.key))
        .take(n / 2)
        .map(|p| (p.retail_vsync, (*p).clone()))
        .collect();
    let all: Vec<&Pair> = r
        .pairs
        .iter()
        .filter(|p| p.class == FrameClass::Scene)
        .collect();
    let step = (all.len() as f64 / (n - pick.len()).max(1) as f64).max(1.0);
    let mut i = 0.0;
    while pick.len() < n && (i as usize) < all.len() {
        let p = all[i as usize];
        pick.entry(p.retail_vsync).or_insert_with(|| p.clone());
        i += step;
    }
    pick.into_values().collect()
}

/// Write `rows` (`retail | engine | |diff|` each) stacked into one PNG.
pub fn write_strip(
    path: &Path,
    rows: &[(std::sync::Arc<Frame>, std::sync::Arc<Frame>)],
) -> Result<()> {
    let w = FRAME_W * 3;
    let mut rgb = Vec::with_capacity(w * FRAME_H * rows.len() * 3);
    for (r, e) in rows {
        for y in 0..FRAME_H {
            let span = y * FRAME_W * 3..(y + 1) * FRAME_W * 3;
            let (lr, le) = (&r.rgb[span.clone()], &e.rgb[span]);
            rgb.extend_from_slice(lr);
            rgb.extend_from_slice(le);
            for (a, b) in lr.as_chunks::<3>().0.iter().zip(le.as_chunks::<3>().0) {
                let d = (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0);
                let v = d.saturating_mul(2);
                rgb.extend_from_slice(&[v, v, v]);
            }
        }
    }
    let file = std::fs::File::create(path)?;
    let mut enc = png::Encoder::new(
        std::io::BufWriter::new(file),
        w as u32,
        (FRAME_H * rows.len()) as u32,
    );
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&rgb)?;
    Ok(())
}

/// `legaia-engine cast-sequence-score`: pair a retail and an engine cast
/// recording on the action-SM clock and score them frame by frame. Writes
/// `report.md`, `report.json` and `strip.png` under `--out`, which holds
/// retail pixels and must stay out of the repo. See
/// `docs/tooling/cast-sequence-oracle.md`.
#[derive(clap::Args, Debug)]
pub struct CastSequenceArgs {
    /// Retail recording (`autorun_cast_sequence.lua --out-dir`).
    #[arg(long)]
    pub retail: PathBuf,
    /// Engine recording (`play-window` with `LEGAIA_DIAG_CAST_SEQ`).
    #[arg(long)]
    pub engine: PathBuf,
    /// Report directory.
    #[arg(long)]
    pub out: PathBuf,
    /// Report title.
    #[arg(long, default_value = "cast")]
    pub label: String,
    /// Retail display lag in vsyncs, or `auto` (`2 * frame step`).
    #[arg(long, default_value = "auto")]
    pub retail_lag: Lag,
    /// Pairs in `strip.png` (half the worst, half evenly spaced).
    #[arg(long, default_value_t = 12)]
    pub strip: usize,
    /// Worst pairs listed in the report.
    #[arg(long, default_value_t = 10)]
    pub worst: usize,
    /// Sound channel: ticks either side of its projected time a cue still
    /// matches at.
    #[arg(long, default_value_t = crate::cast_sequence_sound::DEFAULT_TOLERANCE)]
    pub sound_tolerance: u64,
    /// Pair a module's CD-seek wait strictly, with no window
    /// ([`DriveWait`]).
    #[arg(long)]
    pub strict_drive: bool,
    /// Engine rows to drop from the recording's start: a gate film's ticks
    /// still on the state the retail side's first row has already left
    /// (the driver counts them from `cam.csv`, [`Side::drop_leading`]).
    #[arg(long, default_value_t = 0)]
    pub engine_skip: usize,
    /// Actions of the round to score, from the first: the turns behind a
    /// film's own, where both recordings run on past its Done band.
    #[arg(long, default_value_t = 1)]
    pub actions: usize,
    /// Write only `camera.csv` and `sound.json`: no frame is read, so a
    /// recording whose frames have been deleted still scores both.
    #[arg(long)]
    pub camera_only: bool,
}

pub fn run(a: CastSequenceArgs) -> Result<()> {
    let retail = Side::read(&a.retail)?.first_actions(a.actions);
    let engine = Side::read(&a.engine)?.drop_leading(a.engine_skip);
    std::fs::create_dir_all(&a.out)?;
    crate::cast_sequence_camera::write_camera_csv(&retail, &engine, &a.out)?;
    let sound =
        crate::cast_sequence_sound::compare_dirs(&retail, &engine, a.sound_tolerance, a.actions)?;
    if let Some(v) = crate::cast_sequence_voices::compare_dirs(&retail, &engine, a.sound_tolerance)?
    {
        println!("{}: {}", a.label, v.summary());
        std::fs::write(a.out.join("voices.json"), serde_json::to_string_pretty(&v)?)?;
    }
    if a.camera_only {
        std::fs::write(
            a.out.join("sound.json"),
            serde_json::to_string_pretty(&sound)?,
        )?;
        return Ok(());
    }
    let mut report = compare_with(&a.label, &retail, &engine, a.retail_lag, !a.strict_drive)?;
    report.sound = sound;
    check_pairing(&mut report.pairs, &retail, &engine)?;
    let strict = crate::cast_sequence_strict::report(&report.pairs, &retail, &engine);
    let strip = strip_pairs(&report, a.strip);
    std::fs::create_dir_all(&a.out)?;
    if !strip.is_empty() {
        let mut rows = Vec::new();
        for p in &strip {
            let r = retail.row_at(p.retail_vsync).context("strip retail row")?;
            let e = engine.row_at(p.engine_tick).context("strip engine row")?;
            rows.push((retail.frame(r)?, engine.frame(e)?));
        }
        write_strip(&a.out.join("strip.png"), &rows)?;
    }
    let mut strict_md = crate::cast_sequence_strict::markdown(&strict, a.worst.max(20));
    if !strict.moments.is_empty() {
        strict_md.push_str("\n`moments.png`: the worst pass of each moment above, in that order, one `retail | engine | |diff|` row each.\n");
    }
    let rows = strict
        .moments
        .iter()
        .take(a.strip)
        .map(|m| {
            let r = retail.row_at(m.worst_vsync).context("moment retail row")?;
            let e = engine.row_at(m.worst_tick).context("moment engine row")?;
            Ok((retail.frame(r)?, engine.frame(e)?))
        })
        .collect::<Result<Vec<_>>>()?;
    if !rows.is_empty() {
        write_strip(&a.out.join("moments.png"), &rows)?;
    }
    println!(
        "{}: strict exact {:.4} step {:.4} identical {}/{}; {} moments; rand {} ({} splits){}",
        report.label,
        strict.mean_exact,
        strict.mean_step,
        strict.identical,
        strict.pairs,
        strict.moments.len(),
        strict.config.rand(),
        strict.rand.splits.len(),
        if strict.config.valid() {
            String::new()
        } else {
            format!("; NOT STRICT: {}", strict.config.problems.join("; "))
        }
    );
    report.strict = Some(strict);
    std::fs::write(
        a.out.join("report.json"),
        serde_json::to_string_pretty(&report)?,
    )?;
    let mut md = markdown(&report, a.worst, &strip);
    md.push_str(&strict_md);
    if let Some(s) = &report.sound {
        md.push_str(&crate::cast_sequence_sound::markdown(s));
        println!(
            "{}: sound cue score {:.3} (id {:.3}): retail {} engine {} matched {} timing {} missing {} extra {}",
            report.label,
            s.score,
            s.id_score,
            s.retail_cues,
            s.engine_cues,
            s.matched.len(),
            s.timing.len(),
            s.missing.len(),
            s.extra.len()
        );
    }
    std::fs::write(a.out.join("report.md"), md)?;
    println!(
        "{}: mean within {:.3} over {} scene pairs (min {:.3}); white {} dark {} unpaired {}",
        report.label,
        report.mean_within,
        report.valid_pairs,
        report.min_within,
        report.white_pairs,
        report.dark_pairs,
        report.unpaired_retail
    );
    if let Some(w) = &report.drive_wait {
        println!(
            "{}: CD-seek wait arms {}/{}: engine {} held + {} poll, retail {} ({} live), window {}..={}: {}",
            report.label,
            w.seek_arm,
            w.poll_arm,
            w.engine_frozen,
            w.engine_poll_hold,
            w.retail_wait,
            w.retail_live_wait,
            w.window.0,
            w.window.1,
            if w.accepted {
                format!(
                    "absorbed, live shift {:+}, hold frames {}, strict mean {:.3}",
                    w.live_shift,
                    report.drive_hold_pairs,
                    report.strict_mean_within.unwrap_or(0.0)
                )
            } else {
                "paired strictly".to_string()
            }
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(key: Key, start: u64, end: u64) -> Segment {
        Segment { key, start, end }
    }

    #[test]
    fn a_recording_is_cut_where_the_next_actor_takes_over() {
        let row = |t: u64, st7: u8, acting: u8| Row {
            t,
            st7,
            phase: 0,
            step: 2,
            frame: None,
            acting,
            shot: None,
            geom: (FRAME_W, FRAME_H, 16),
            display_frames: None,
            drive: None,
            fade: None,
            fade_back: None,
            over: false,
            rand: None,
            pass: None,
            pose: None,
        };
        let side = Side {
            dir: PathBuf::new(),
            read: Default::default(),
            rows: vec![
                row(1, 0x1F, 4),
                row(2, 0x51, 4),
                row(3, 0x5A, 4),
                row(4, 0x0C, 1),
                row(5, 0x1E, 1),
            ],
        };
        assert_eq!(side.first_action_only().rows.len(), 3);
        // An earlier actor's turn ahead of the first frame is not the cut.
        let shot = |mut r: Row| {
            r.shot = Some(String::new());
            r
        };
        let side = Side {
            dir: PathBuf::new(),
            read: Default::default(),
            rows: vec![
                row(1, 0x1E, 3),
                row(2, 0x5A, 3),
                row(3, 0x0A, 0),
                shot(row(4, 0x28, 0)),
                row(5, 0x51, 0),
                row(6, 0x0A, 3),
            ],
        };
        assert_eq!(side.first_action_only().rows.len(), 5);
        // Opened in the previous actor's Done band: that band is not the
        // cast's, and the cast's own run is kept whole.
        let side = Side {
            dir: PathBuf::new(),
            read: Default::default(),
            rows: vec![
                row(1, 0x51, 2),
                row(2, 0x5A, 2),
                row(3, 0x0A, 3),
                row(4, 0x0C, 3),
                row(5, 0x28, 3),
                row(6, 0x51, 3),
                row(7, 0x0A, 0),
            ],
        };
        let kept = side.first_action_only().rows;
        assert_eq!(kept.iter().map(|r| r.t).collect::<Vec<_>>(), [3, 4, 5, 6]);
    }

    #[test]
    fn a_gate_film_can_drop_its_leading_rows_on_the_state() {
        let kept = side(&[(0, 3, 5)]).drop_leading(3);
        assert_eq!(kept.rows.len(), 2);
        assert_eq!(kept.rows[0].t, 103);
        assert!(side(&[(0, 3, 2)]).drop_leading(3).rows.is_empty());
    }

    #[test]
    fn module_states_key_on_the_phase() {
        assert_eq!(Key::of(0x35, 4), Key::of(0x36, 4));
        assert_eq!(Key::of(0x33, 9), Key::State(0x33));
        assert_eq!(Key::of(0x70, 2), Key::Capture(2));
    }

    /// Two turns of a round walk the same states: one the engine skipped does
    /// not take the next turn's.
    #[test]
    fn alignment_stays_inside_an_action() {
        let states = |s: &[u8]| -> Vec<Segment> {
            s.iter()
                .enumerate()
                .map(|(i, &st)| seg(Key::State(st), i as u64, i as u64))
                .collect()
        };
        let r = states(&[0x1E, 0x1F, 0x20, 0x50, 0x5A, 0x0A, 0x1E, 0x1F, 0x20, 0x50]);
        let e = states(&[0x1E, 0x50, 0x5A, 0x0A, 0x1E, 0x1F, 0x20, 0x50]);
        assert_eq!(
            align(&r, &e),
            vec![
                (0, 0),
                (3, 1),
                (4, 2),
                (5, 3),
                (6, 4),
                (7, 5),
                (8, 6),
                (9, 7)
            ]
        );
    }

    #[test]
    fn alignment_skips_a_state_one_side_never_visits() {
        let a = [
            seg(Key::State(0x28), 0, 1),
            seg(Key::State(0x29), 2, 5),
            seg(Key::State(0x32), 6, 9),
            seg(Key::Module(1), 10, 20),
        ];
        let b = [
            seg(Key::State(0x28), 0, 0),
            seg(Key::State(0x32), 1, 3),
            seg(Key::Module(1), 4, 4),
        ];
        assert_eq!(align(&a, &b), vec![(0, 0), (2, 1), (3, 2)]);
    }

    fn side(frames: &[(u32, u8, u64)]) -> Side {
        // (frame counter, step, vsyncs the frame took)
        let mut rows = Vec::new();
        let mut t = 100;
        for &(f, step, len) in frames {
            for _ in 0..len {
                rows.push(Row {
                    t,
                    st7: 0x35,
                    phase: 5,
                    step,
                    frame: Some(f),
                    acting: 0,
                    shot: None,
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
            }
        }
        Side {
            dir: PathBuf::new(),
            read: Default::default(),
            rows,
        }
    }

    /// PROT 0904's arm 4 as a retail recording holds it: the counter, the step
    /// byte and the vsyncs each counter value stood for, from vsync 552.
    fn theeder_rise() -> Side {
        side(&[
            (1594, 1, 1),
            (1595, 1, 1),
            (1596, 1, 1),
            (1597, 1, 1),
            (1598, 1, 2),
            (1599, 2, 3),
            (1600, 3, 3),
            (1601, 3, 5),
            (1602, 4, 4),
        ])
    }

    /// A pass adds the step it drains by to the game clock, on the rows its
    /// state stands on: from the vsync after its wait ended to the next wait
    /// end, which on a frame that ran past its step is its bump's own row.
    #[test]
    fn game_clock_counts_passes_not_counter_runs() {
        let s = theeder_rise();
        assert_eq!(
            s.wait_ends()
                .unwrap()
                .iter()
                .map(|w| w.0)
                .collect::<Vec<_>>(),
            [0, 1, 2, 3, 4, 6, 9, 12, 17]
        );
        let c = s.game_clock().unwrap();
        // The rise's block reads 1, 2, 3 tenths on rows 2..=4, then 4 on the
        // two rows 5 and 6 (the counter turns between them), 6 on rows
        // 7..=9 and 9 on rows 10..=12: each pass's rows share its span.
        assert_eq!(
            c,
            vec![
                0, 1, 2, 3, 4, 5, 5, 6, 6, 7, 8, 9, 10, 11, 11, 12, 12, 13, 14, 15, 16
            ]
        );
        // The whole counter runs between the cut ends, with the step each
        // was paced on.
        assert_eq!(s.frames().len(), 7);
        assert_eq!(s.frames()[5], (109, 3, 2));
    }

    /// A frame that ran past its step adds its step, not its length.
    #[test]
    fn game_clock_counts_the_step_not_the_overrun() {
        let s = side(&[(1, 4, 4), (2, 4, 7), (3, 4, 7), (4, 4, 7), (5, 4, 7)]);
        let c = s.game_clock().unwrap();
        // Seven-vsync frames on step 4: the passes stand on rows 12..=18 and
        // 19..=25, four vsyncs of game time each.
        assert_eq!((c[12], c[18]), (12, 15));
        assert_eq!((c[19], c[25]), (16, 19));
    }

    /// A segment that opens inside a pass opens on the pass's head: a slow
    /// pass shows the state it left only on its later rows, while the game
    /// clock spreads its step over all of them.
    #[test]
    fn a_segment_opens_on_its_pass_head() {
        let s = side(&[(1, 4, 4), (2, 4, 7), (3, 4, 7), (4, 4, 7), (5, 4, 7)]);
        let c = s.game_clock().unwrap();
        let w = s.wait_end_rows();
        // Rows 12..=18 are one pass (vsyncs 112..=118); 19..=25 the next.
        assert_eq!(s.pass_head_clock(&c, &w, 112), Some(12));
        assert_eq!(s.pass_head_clock(&c, &w, 115), Some(12));
        assert_eq!(s.pass_head_clock(&c, &w, 118), Some(12));
        assert_eq!(s.pass_head_clock(&c, &w, 119), Some(16));
        assert_eq!(s.pass_head_clock(&c, &w, 999), None);
    }

    /// The field behind a return, without a word to read: the counter's bump
    /// on the first field row stands a row ahead of the wait's end, one a row
    /// later stands on it.
    #[test]
    fn a_wordless_field_opens_on_its_first_wait_end() {
        let film = |field: usize| {
            let mut s = side(&[(1, 2, 2), (0, 2, 9), (1, 2, 2), (2, 2, 2), (3, 2, 2)]);
            for r in &mut s.rows[field..] {
                r.st7 = 0xE9;
            }
            s.wait_end_rows()
        };
        assert_eq!(film(11)[2..4], [12, 14], "the bump on the first field row");
        assert_eq!(film(10)[2..4], [11, 13], "the bump a row later");
    }

    /// No frame counter, no game clock: the pairing stays on wall vsyncs.
    #[test]
    fn game_clock_needs_the_frame_column() {
        let mut s = side(&[(1, 2, 2), (2, 2, 2)]);
        s.rows[1].frame = None;
        assert!(s.game_clock().is_none());
        assert!(s.frames().is_empty());
    }

    /// The engine's clock skips the ticks a frame overran: step-`4` frames
    /// spanning five ticks advance it four a frame.
    #[test]
    fn engine_clock_skips_overrun_ticks() {
        let mut s = side(&[(1, 4, 5), (2, 4, 5)]);
        for (i, r) in s.rows.iter_mut().enumerate() {
            r.over = i % 5 == 4;
        }
        let c = s.live_clock();
        let got: Vec<u64> = s.rows.iter().map(|r| c[&r.t]).collect();
        assert_eq!(got, [0, 1, 2, 3, 4, 4, 5, 6, 7, 8]);
    }

    /// The pairing's clock counts the overrun ticks ahead of the first
    /// pass, as retail's game clock counts its rows ahead of the first wait
    /// end; later overrun ticks still drain nothing.
    #[test]
    fn pairing_clock_counts_a_leading_overrun() {
        let mut s = side(&[(1, 4, 1), (2, 4, 5)]);
        for (i, r) in s.rows.iter_mut().enumerate() {
            r.over = i == 0 || i == 5;
        }
        let c = pairing_clock(&s.rows, &Default::default());
        let got: Vec<u64> = s.rows.iter().map(|r| c[&r.t]).collect();
        assert_eq!(got, [0, 1, 2, 3, 4, 5]);
        // The gate tick inside its step, the overrun behind it: the gate's
        // frame all the same (`battle_jou_aluru_v3_aluru_cannon_mid_cast`).
        for (i, r) in s.rows.iter_mut().enumerate() {
            r.over = i == 1;
            r.rand = Some([9, 1, 2, 2, 2, 2][i]);
        }
        let c = pairing_clock(&s.rows, &Default::default());
        let got: Vec<u64> = s.rows.iter().map(|r| c[&r.t]).collect();
        assert_eq!(got, [0, 1, 2, 3, 4, 5]);
    }

    /// A recording cut by its start whose first counter run holds one word
    /// let no pass go there: the guessed wait end on its first row is not one,
    /// and the clock's lead covers the rows up to the draw the next run makes.
    #[test]
    fn game_clock_drops_a_first_wait_end_no_draw_follows() {
        let mut s = side(&[(1, 4, 4), (2, 4, 5), (3, 4, 5)]);
        for (i, r) in s.rows.iter_mut().enumerate() {
            // A pass draws on the row after its wait end: rows 5 and 10.
            r.rand = Some(u32::from(i >= 5) + u32::from(i >= 10));
        }
        assert_eq!(
            s.wait_ends()
                .unwrap()
                .iter()
                .map(|w| w.0)
                .collect::<Vec<_>>(),
            [4, 9]
        );
        let c = s.game_clock().unwrap();
        // The first pass in the recording opens on row 5, a step past the
        // first row: the rows ahead of it are the lead's.
        assert_eq!((c[0], c[1], c[4], c[5]), (0, 0, 3, 4));
    }

    /// A first row read between two draws of one pass is not ahead of a pass:
    /// the camera stands on that pass's pose already.
    #[test]
    fn a_first_row_inside_a_pass_holds_no_wait_end() {
        let mut s = side(&[(1, 3, 6), (2, 4, 4), (3, 4, 4)]);
        for (i, r) in s.rows.iter_mut().enumerate() {
            r.rand = Some(u32::from(i >= 1) + u32::from(i >= 7) + u32::from(i >= 11));
            r.pose = Some([0, if i < 7 { 3353 } else { 3521 }, 1280, 4530]);
        }
        let ends = |s: &Side| {
            s.wait_ends()
                .unwrap()
                .iter()
                .map(|w| w.0)
                .collect::<Vec<_>>()
        };
        assert_eq!(ends(&s)[0], 6);
        // The camera turning with the word is a pass let go there.
        s.rows[0].pose = Some([0, 3185, 1280, 4401]);
        assert_eq!(ends(&s)[0], 0);
    }

    /// A fade linked in the other table alone is younger than the scene only
    /// while the pass has yet to link its own; past the fade's last step it is
    /// the next image's.
    #[test]
    fn a_spent_fade_is_not_a_younger_one() {
        let mut s = side(&[(1, 4, 4), (2, 4, 4), (3, 4, 4)]);
        let backs = [2, 2, 1, 1, 2, 2, 2, 1, 1, 1, 0, 0];
        for (r, b) in s.rows.iter_mut().zip(backs) {
            r.fade_back = Some(b).filter(|&b| b > 0);
        }
        let spent: Vec<usize> = (0..12).filter(|&i| s.fade_spent_at(i)).collect();
        assert_eq!(spent, [7, 8, 9, 10, 11]);
        // A recording that ends inside the run says nothing of the fade's end.
        s.rows.truncate(9);
        assert!(!s.fade_spent_at(7));
    }

    /// A slow pass grabbed before it reached its fade actor reads `1` on its
    /// first rows and `2` on a later one: no younger fade. A one-row pass
    /// that reads `1` has no later row to link on.
    #[test]
    fn a_slow_pass_links_its_fade_later() {
        // Seru 0x9B's vsyncs 457..=464: the 700-hblank pass opens on row 2.
        let mut s = side(&[(1, 1, 1), (2, 2, 4), (3, 4, 1), (4, 3, 3)]);
        let words = [1, 2, 3, 3, 3, 3, 4, 4, 4];
        let backs = [2, 1, 1, 1, 2, 2, 2, 2, 2];
        for ((r, w), b) in s.rows.iter_mut().zip(words).zip(backs) {
            r.rand = Some(w);
            r.fade_back = Some(b);
        }
        assert_eq!(
            s.wait_ends()
                .unwrap()
                .iter()
                .map(|w| w.0)
                .collect::<Vec<_>>()[..3],
            [0, 1, 5]
        );
        assert!(s.fade_links_later_in_pass(2));
        assert!(s.fade_links_later_in_pass(3));
        assert!(!s.fade_links_later_in_pass(1));
    }

    /// A shot shows the pass two wait ends back, so a slow frame holds the
    /// image for all its vsyncs and the grab on a late bump's row still shows
    /// the image before.
    #[test]
    fn auto_lag_counts_wait_ends_not_vsyncs() {
        // The rise's grabs, by the row whose block value each one shows.
        let s = theeder_rise();
        let shown = |t: u64| s.shown_by_frame(s.row_at(t).unwrap());
        for (grab, state) in [
            (105, 103),
            (107, 104),
            (109, 104),
            (111, 106),
            (113, 109),
            (115, 109),
            (117, 109),
            (119, 112),
        ] {
            assert_eq!(shown(grab), Some(state), "grab {grab}");
        }
        // No pass two wait ends back in the recording.
        assert_eq!(shown(101), None);
        // On-time step-1 frames: every shot is a new image, two rows back.
        let t = side(&[(1, 1, 1), (2, 1, 1), (3, 1, 1), (4, 1, 1)]);
        assert_eq!(t.shown_by_frame(&t.rows[3]), Some(t.rows[1].t));
        // On-time step-2 frames: each wait ends on its bump's row (the next
        // pass draws on the row after, as `battle_jouind_gilium_lv3_strike`'s
        // on-time step-3 frames read), so the grab on a bump's row shows the
        // pass before the one the next row shows.
        let u = side(&[(1, 2, 2), (2, 2, 2), (3, 2, 2), (4, 2, 2)]);
        assert_eq!(u.shown_by_frame(&u.rows[6]), Some(u.rows[2].t));
        assert_eq!(u.shown_by_frame(&u.rows[7]), Some(u.rows[4].t));
        // Step-2 frames that each run a little past one vsync: the pass's
        // bump lands on the row its wait ends, the next pass draws `rand()`
        // on the row after, and the grab shows the state up to the bump two
        // back. The counter alone reads the same rows as on-time frames.
        let mut x = side(&[(1, 2, 2), (2, 2, 2), (3, 2, 2), (4, 2, 2)]);
        for (k, r) in x.rows.iter_mut().enumerate() {
            r.rand = Some((k as u32).div_ceil(2));
        }
        assert_eq!(
            x.wait_ends()
                .unwrap()
                .iter()
                .map(|w| w.0)
                .collect::<Vec<_>>(),
            [0, 2, 4, 6]
        );
        assert_eq!(x.shown_by_frame(&x.rows[7]), Some(x.rows[4].t));
        // Seven-vsync frames on step 4: the grab on a bump's row still shows
        // the image before, the next one the new image.
        let v = side(&[(1, 4, 4), (2, 4, 7), (3, 4, 7), (4, 4, 7), (5, 4, 7)]);
        assert_eq!(v.shown_by_frame(&v.rows[18]), Some(v.rows[4].t));
        assert_eq!(v.shown_by_frame(&v.rows[19]), Some(v.rows[11].t));
        // The fade's own table stands one pass nearer.
        assert_eq!(
            v.shown_frames_back(&v.rows[19], FADE_FRAMES_BACK),
            Some(v.rows[18].t)
        );
    }

    #[test]
    fn retail_raw_crops_the_top_rows() {
        // 320 x 228, BGR555: row 0 pure red, the rest black.
        let mut d = vec![0u8; 320 * 228 * 2];
        for x in 0..320 {
            d[x * 2..x * 2 + 2].copy_from_slice(&0x001Fu16.to_le_bytes());
        }
        let f = retail_raw_frame(&d, 320, 228, 16).unwrap();
        assert_eq!(&f.rgb[..3], &[255, 0, 0]);
        assert_eq!(f.rgb.len(), FRAME_W * FRAME_H * 3);
        assert!(retail_raw_frame(&d, 256, 228, 16).is_err());
    }
}
