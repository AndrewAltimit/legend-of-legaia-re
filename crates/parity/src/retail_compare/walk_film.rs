//! The engine side of the field walk film
//! (`scripts/pcsx-redux/autorun_field_walk_film.lua`,
//! `scripts/ci/walk-film.py`): stand the seated session on the state's own
//! camera, hold a pad schedule and write the player and the follow camera one
//! row a tick, so a walk can be compared with retail pass by pass where the
//! corpus compares one still. `LEGAIA_RC_WALK_FILM` names the schedule
//! (`A-B:BTN`, in ticks) and `LEGAIA_RC_WALK_OUT` the CSV.

use super::*;
use legaia_engine_core::world::SeatedFrame;
use std::io::Write;

/// A pad schedule and where its trace goes.
#[derive(Clone)]
pub(super) struct WalkFilm {
    spans: Vec<(u64, u64, u16)>,
    /// `LEGAIA_RC_WALK_PAD`: one `tick,0xMASK` row per change of the pad word
    /// (a `LEGAIA_DIAG_TICK_DIGEST` run's engine pad word), used instead of
    /// the spans; the same rows retail's `LEGAIA_PAD_FILE` replays.
    pad_rows: Vec<(u64, u16)>,
    /// `LEGAIA_RC_WALK_POKE`: `tick:x:z[:heading]` entries ([`Poke`]), the
    /// player's position written on that tick, as the recorder's
    /// `LEGAIA_POKE` writes `+0x14` / `+0x18`: a beat's walk-on tile, or the
    /// spot beside a placement, is reached without walking to it.
    pokes: Vec<Poke>,
    /// `LEGAIA_RC_WALK_POKE_BEHIND`: the recording's focus never followed the
    /// poke, so the write landed behind the player's tick of its frame, and
    /// the record it set off held him before the next one.
    poke_behind: bool,
    /// `LEGAIA_RC_WALK_PAGE=<n>[:panels]`: [`Pager`]'s wait.
    page_after: Option<u32>,
    /// `:panels`: the hand confirms a parked panel too, talk poke or not.
    page_panels: bool,
    /// `LEGAIA_SEAT_WALK_RAND=<csv>`: a recording's `rng` word, one a vsync
    /// ([`retail_column`]). The film's word is set to it ahead of every
    /// tick, so a wanderer draws what retail's drew and a difference that
    /// stays is not its phase. It ends with the frame that stores the battle
    /// mode: the intro's init seeds its tiles from the word that frame left,
    /// and the port runs that init a vsync or two off retail's overlay load.
    rand: Vec<u32>,
    /// `LEGAIA_SEAT_WALK_STEP=<csv>`: the same for the frame step
    /// (`0x1F800393`): each game frame opens on retail's, so a difference
    /// that stays is not the frame-cost model's.
    steps: Vec<u32>,
    /// The game frames of the same recording, by its pacer columns
    /// ([`recorded_frames`]): a frame that outlasts its step keeps its length.
    /// A talk recorded without the columns keeps the step alone.
    frames: Vec<Option<SeatedFrame>>,
    /// The vsyncs on which the same recording's movies hand over
    /// ([`movie_ends`]). No movie plays in a film, so the engine's trigger is
    /// held to retail's vsync and then takes the hosts' hand-off, and the load
    /// behind it is held to retail's length.
    movie_ends: Vec<(usize, usize)>,
    /// `LEGAIA_SEAT_WALK_MOVIE=<csv>`: how long the same recording's movies
    /// run ([`movie_spans`]), for a film on the engine's own frames. No movie
    /// plays in a film, so its length is retail's; the vsync it opens on and
    /// the load behind it stay the engine's.
    movie_spans: Vec<(usize, usize)>,
    /// `LEGAIA_SEAT_WALK_OPENS=<passes.csv>`: the vsyncs retail drew its
    /// passes on (`lib/probe/film_frames.lua`), each the one the next pass
    /// opened on: the step word alone does not say when a frame that ran
    /// past its step ended. With it a game frame opens on exactly those.
    opens: Vec<u32>,
    /// The game mode each of those passes ran in.
    open_modes: Vec<u32>,
    /// The vsyncs the first frame behind each load opened on ([`arrivals`]).
    arrivals: Vec<u64>,
    /// The recording's frame time (`frame_cost`), one a vsync: the pad a
    /// frame reads is the one its work ended behind, and a frame that ends
    /// a few hblanks either side of a vblank reads one vsync's or the next's.
    costs: Vec<u32>,
    pub(super) ticks: u64,
    out: std::path::PathBuf,
}

/// Game mode `8`, the battle init the encounter's frame stores.
const BATTLE_INIT_MODE: u32 = 8;

/// Game mode `2`, the field init a scene load runs under.
const LOADING_MODE: u32 = 2;

/// Column `name` of a talk recording (`autorun_field_talk_sweep.lua`'s
/// `<flat>.p.csv`), row `n` being vsync `n + 1`; empty without the file.
pub(super) fn retail_column(var: &str, name: &str, radix: u32) -> Vec<u32> {
    let Some(text) = std::env::var_os(var).and_then(|p| std::fs::read_to_string(p).ok()) else {
        return Vec::new();
    };
    let mut lines = text.lines();
    let Some(at) = lines
        .next()
        .and_then(|h| h.split(',').position(|c| c == name))
    else {
        return Vec::new();
    };
    lines
        .map_while(|l| u32::from_str_radix(l.split(',').nth(at)?, radix).ok())
        .collect()
}

/// Per vsync of a recording, whether retail's game frame opens on it and the
/// step that frame runs at; `None` where the recording cannot say (before its
/// first whole frame, and across a scene load, where the pacer stands).
///
/// `FUN_80016B6C` stores a frame's time, moves the ring cursor and resolves
/// the next step as the frame's work ends, then waits out the step the frame
/// ran at. So the step column on the row before a sample is the frame's own,
/// and a frame opened on row `f` is followed by one on `f + step`, or on the
/// row after its sample's when the work ran past that. A sample that shows
/// later than its own `cost / 263` vsyncs past the open is a frame that
/// waited on a vblank of its own ahead of its measured work: its scripts ran
/// on `f` and it is that much longer (`dohaty` `P2[10]`, vsync `525`). The
/// ring clamps a time to `700`, which dates nothing: a stretch that starts on
/// one (the first frame after a load) is seated from the frame behind it,
/// whose own opening the stretch's first measured sample settles.
fn recorded_frames(ring: &[u32], cost: &[u32], step: &[u32]) -> Vec<Option<SeatedFrame>> {
    /// Past the longest field frame a CD read loads.
    const LONGEST: usize = 12;
    /// The ring's clamp (`0x2BC`).
    const CLAMP: u32 = 700;
    /// Hblanks a vsync, and how far into its first one a frame's work starts:
    /// any figure from `20` to `40` dates the agreeing cutscene films alike.
    const VSYNC: u32 = 263;
    const START: u32 = 25;
    let rows = ring.len().min(cost.len()).min(step.len());
    let step_at = |i: usize| step[i - 1].clamp(1, 4) as usize;
    let date = |i: usize| (i + 1).saturating_sub(((cost[i] + START) / VSYNC) as usize);
    // The opening behind a stretch's first frame when its sample is clamped.
    // The work ran `700` or longer, so the frame opened on `dated` or before
    // it (before the recording's own first row, for a state saved late in a
    // heavy frame) and the next one opens between the row after the sample
    // and `dated + step`. The stretch's first measured sample dates its own
    // frame, and the opening that leads there is the one; the latest where
    // nothing measured follows.
    let opening_behind_clamp = |first: usize| -> usize {
        let latest = (date(first) + step_at(first)).max(first + 2);
        let leads = |mut open: usize| -> bool {
            for i in first + 1..rows {
                if ring[i] == ring[i - 1] {
                    continue;
                }
                if !(open..open + LONGEST).contains(&(i + 1)) {
                    return false;
                }
                if cost[i] != CLAMP {
                    return date(i) == open;
                }
                open = (open + step_at(i)).max(i + 2);
            }
            false
        };
        let earliest = first + 2;
        // Several lead there when a later frame hides the difference by
        // running past its own step. The frame behind then says which kind
        // this one is: `rugi`'s first frames under a running CD read take ten
        // vsyncs each at step `4`, so none waits and the next opens on the row
        // after the sample.
        let runs_past_step = (first + 1..rows)
            .find(|&i| ring[i] != ring[i - 1])
            .is_some_and(|i| cost[i] == CLAMP && i - first > step_at(i));
        if runs_past_step && leads(earliest) {
            return earliest;
        }
        (earliest..=latest)
            .rev()
            .find(|&o| leads(o))
            .unwrap_or(latest)
    };
    let mut out = vec![None; if rows == 0 { 0 } else { rows + 1 }];
    let mut open: Option<usize> = None;
    for i in 1..rows {
        if ring[i] == ring[i - 1] {
            continue;
        }
        // Row `i` is vsync `i + 1`.
        let (sample, step) = (i + 1, step[i - 1].clamp(1, 4) as u8);
        let dated = date(i);
        let from = open.filter(|&f| (f..f + LONGEST).contains(&sample));
        if from.is_none() && cost[i] == CLAMP {
            open = Some(opening_behind_clamp(i));
            continue;
        }
        let f = from.unwrap_or(dated);
        let waited = if cost[i] == CLAMP {
            0
        } else {
            dated.saturating_sub(f)
        };
        let measured = cost[i] != CLAMP;
        let next = (f + usize::from(step) + waited).max(sample + 1);
        let span = f.max(1)..next.min(out.len());
        if from.is_some() || measured {
            for (k, at) in span.clone().zip(&mut out[span]) {
                *at = Some(SeatedFrame {
                    opens: k == f,
                    step,
                    cost: measured.then_some(cost[i] as i32),
                });
            }
        }
        open = Some(next);
    }
    out
}

/// Whether a recording's frame step (one a vsync, the first row vsync `1`)
/// first shows a longer value on vsync `t`. A shorter one can be the frame
/// that opened there, done inside the vsync.
fn longer_step_on(steps: &[u32], t: usize) -> bool {
    t >= 2 && steps.get(t - 1).is_some_and(|s| *s > steps[t - 2])
}

/// The vsyncs the mode word leaves [`LOADING_MODE`] on: row `i` is vsync
/// `i + 1`.
fn arrivals(mode: &[u32]) -> Vec<u64> {
    mode.windows(2)
        .enumerate()
        .filter(|(_, w)| w[0] == LOADING_MODE && w[1] != LOADING_MODE)
        .map(|(i, _)| i as u64 + 2)
        .collect()
}

/// The vsyncs on which a recording leaves the movie mode (`0x1A`), each with
/// the vsync the field runs again on (mode `3`), by its `mode` column.
fn movie_ends(mode: &[u32]) -> Vec<(usize, usize)> {
    const MOVIE: u32 = 0x1A;
    const FIELD: u32 = 3;
    (1..mode.len())
        .filter(|&i| mode[i - 1] == MOVIE && mode[i] != MOVIE)
        // Row `i` is vsync `i + 1`.
        .filter_map(|i| {
            let field = (i..mode.len()).find(|&k| mode[k] == FIELD)?;
            Some((i + 1, field + 1))
        })
        .collect()
}

/// The vsync each movie of a recording opens on (mode `0x1A`) and the vsyncs
/// it runs for, by the `mode` column.
fn movie_spans(mode: &[u32]) -> Vec<(usize, usize)> {
    const MOVIE: u32 = 0x1A;
    (1..mode.len())
        .filter(|&i| mode[i - 1] != MOVIE && mode[i] == MOVIE)
        .filter_map(|i| {
            let len = mode[i..].iter().position(|&m| m != MOVIE)?;
            Some((i + 1, len))
        })
        .collect()
}

/// The box-paging hand both sides of a film share: Cross goes down for
/// [`PAGE_HOLD`] vsyncs once the pager's state word has stood for `after` on a
/// state that waits for the pad. A press on a fixed grid turns a one-frame lag into a whole
/// press period, or never lands on a frame at all; this one follows the box.
struct Pager {
    after: u32,
    /// Vsyncs [`Self::state`] is read behind the probe's: `1` for a hand that
    /// reads the tick before. It shortens the first wait on a state and none
    /// of the repeats behind it.
    late: u32,
    state: u16,
    stood: u32,
}

/// [`Pager::press`]'s state while an op-`0x49` park holds a panel up
/// (retail's `_DAT_8007B450`): it is confirmed as a box is paged.
const PARKED_PANEL: u16 = 0x100;

/// Vsyncs a page press is held: the longest game frame, so some frame's pad
/// reads it.
const PAGE_HOLD: u32 = 4;

impl Pager {
    /// Whether Cross is down this vsync, the pager reading `state` (`1` with
    /// no box up).
    fn press(&mut self, state: u16) -> bool {
        if state != self.state {
            (self.state, self.stood) = (state, self.late);
        }
        if !matches!(state, 0x12 | 0x14 | 0x16 | 0x18 | 0x19 | PARKED_PANEL) {
            return false;
        }
        self.stood += 1;
        let down = self.stood > self.after;
        if self.stood == self.after + PAGE_HOLD {
            self.stood = 0;
        }
        down
    }
}

/// The engine pad word's bit of a schedule's button name.
fn button(name: &str) -> Option<u16> {
    Some(match name.to_ascii_uppercase().as_str() {
        "UP" => 0x0010,
        "RIGHT" => 0x0020,
        "DOWN" => 0x0040,
        "LEFT" => 0x0080,
        "CROSS" => 0x4000,
        "CIRCLE" => 0x2000,
        "SELECT" => 0x0001,
        "START" => 0x0008,
        "L2" => 0x0100,
        "R2" => 0x0200,
        "L1" => 0x0400,
        "R1" => 0x0800,
        "TRIANGLE" => 0x1000,
        "SQUARE" => 0x8000,
        _ => return None,
    })
}

/// One `LEGAIA_RC_WALK_POKE` entry: `V:X:Z` stands the player on `(x, z)` at
/// vsync `V` (`autorun_field_walk_film.lua`), and `V:X:Z:H` also gives him the
/// retail heading `H` and opens the walk-region box to the whole map
/// (`autorun_field_talk_sweep.lua`). `V:X:Z:H:BOX` names the box's four bytes
/// (hex, from `0x1F800384`) as retail's RAM holds them behind the poke: the
/// ground pass in flight puts back the two low bounds it saved on entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Poke {
    vsync: u64,
    x: i16,
    z: i16,
    talk: Option<i16>,
    region_box: [u8; 4],
}

impl Poke {
    fn parse(item: &str) -> Option<Self> {
        let mut f = item.trim().split(':');
        Some(Self {
            vsync: f.next()?.parse().ok()?,
            x: f.next()?.parse().ok()?,
            z: f.next()?.parse().ok()?,
            talk: f.next().map(str::parse).transpose().ok()?,
            region_box: match f.next() {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?.to_be_bytes(),
                None => [0, 0, 0x7F, 0x7F],
            },
        })
    }
}

impl WalkFilm {
    /// `LEGAIA_RC_WALK_AUDIO=1`: the film's session carries the hosts'
    /// director behind a detached output and steps its audio frame once a
    /// tick, and the rows end on the music columns (the attached track, the
    /// score's and the cue bus's key-ons and sounding voices, the cues the
    /// scheduler keyed), against retail's `word` .. `side_stage`.
    pub(super) fn listens() -> bool {
        std::env::var_os("LEGAIA_RC_WALK_AUDIO").is_some()
            && std::env::var_os("LEGAIA_RC_WALK_OUT").is_some()
    }

    pub(super) fn from_env() -> Option<Self> {
        let script = std::env::var("LEGAIA_RC_WALK_FILM").unwrap_or_default();
        let pad_rows: Vec<(u64, u16)> = std::env::var_os("LEGAIA_RC_WALK_PAD")
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|text| {
                text.lines()
                    .filter_map(|l| {
                        let (t, m) = l.trim().split_once(',')?;
                        let m = m.trim().trim_start_matches("0x");
                        Some((t.parse().ok()?, u16::from_str_radix(m, 16).ok()?))
                    })
                    .collect()
            })
            .unwrap_or_default();
        if script.is_empty() && pad_rows.is_empty() {
            return None;
        }
        let out = std::env::var_os("LEGAIA_RC_WALK_OUT")?.into();
        let spans: Vec<_> = script
            .split(',')
            .filter_map(|item| {
                let (range, name) = item.trim().split_once(':')?;
                let (a, b) = range.split_once('-')?;
                Some((a.parse().ok()?, b.parse().ok()?, button(name)?))
            })
            .collect();
        let ticks = std::env::var("LEGAIA_RC_WALK_TICKS")
            .ok()
            .and_then(|t| t.parse().ok())
            .unwrap_or(600);
        let pokes = std::env::var("LEGAIA_RC_WALK_POKE")
            .unwrap_or_default()
            .split(',')
            .filter_map(Poke::parse)
            .collect();
        let page = std::env::var("LEGAIA_RC_WALK_PAGE").unwrap_or_default();
        let (page, page_panels) = match page.strip_suffix(":panels") {
            Some(n) => (n, true),
            None => (page.as_str(), false),
        };
        let page_after = page.parse().ok();
        Some(Self {
            spans,
            pad_rows,
            pokes,
            poke_behind: std::env::var_os("LEGAIA_RC_WALK_POKE_BEHIND").is_some(),
            page_after,
            page_panels,
            rand: {
                let mut rand = retail_column("LEGAIA_SEAT_WALK_RAND", "rng", 16);
                let modes = retail_column("LEGAIA_SEAT_WALK_RAND", "mode", 10);
                if let Some(at) = modes.iter().position(|&m| m == BATTLE_INIT_MODE) {
                    rand.truncate(at + 1);
                }
                rand
            },
            steps: retail_column("LEGAIA_SEAT_WALK_STEP", "step", 10),
            frames: if std::env::var_os("LEGAIA_SEAT_WALK_OPENS").is_some() {
                // The passes' own draws say when a frame opens.
                Vec::new()
            } else {
                recorded_frames(
                    &retail_column("LEGAIA_SEAT_WALK_STEP", "ring_cur", 10),
                    &retail_column("LEGAIA_SEAT_WALK_STEP", "frame_cost", 10),
                    &retail_column("LEGAIA_SEAT_WALK_STEP", "step", 10),
                )
            },
            movie_ends: movie_ends(&retail_column("LEGAIA_SEAT_WALK_STEP", "mode", 10)),
            movie_spans: if std::env::var_os("LEGAIA_SEAT_WALK_STEP").is_some() {
                Vec::new()
            } else {
                movie_spans(&retail_column("LEGAIA_SEAT_WALK_MOVIE", "mode", 10))
            },
            opens: retail_column("LEGAIA_SEAT_WALK_OPENS", "vsync", 10),
            arrivals: arrivals(&retail_column("LEGAIA_SEAT_WALK_STEP", "mode", 10)),
            costs: retail_column("LEGAIA_SEAT_WALK_STEP", "frame_cost", 10),
            open_modes: retail_column("LEGAIA_SEAT_WALK_OPENS", "mode", 10),
            ticks,
            out,
        })
    }

    /// The vsync the first frame behind a load opened on, for the load whose
    /// first draw is on vsync `draw`: the mode word leaves [`LOADING_MODE`] as
    /// that frame starts. How long the frame lasts is the load's own cost and
    /// not the step word, which still holds the frame before the load.
    fn arrival_ahead_of(&self, draw: u64) -> Option<u64> {
        self.arrivals
            .iter()
            .copied()
            .find(|&v| v <= draw && v + LOAD_VSYNCS > draw)
    }

    /// The pad word in force on engine tick `t`.
    pub(super) fn pad_at(&self, t: u64) -> u16 {
        let timeline = self
            .pad_rows
            .iter()
            .take_while(|&&(row, _)| row <= t)
            .last()
            .map_or(0, |&(_, m)| m);
        self.spans
            .iter()
            .filter(|&&(a, b, _)| (a..b).contains(&t))
            .fold(timeline, |p, s| p | s.2)
    }

    /// Stand the seated session on the state's own instant: what a play host
    /// raises, then the history the card load does not carry. Returns whether
    /// the first tick's accumulators must be held ([`seat_frame_phase`]).
    fn stand(&self, session: &mut NativeSession, retail: &RetailObs) -> bool {
        crate::retail_compare::seat_host_camera(&mut session.camera);
        // A film replays retail's pad, and retail's accept opens the menu on
        // Select as on Triangle (`conc`'s menu films press Select); the hosts
        // leave Select to their settings chord, which a film has none of. A
        // harness seat; `LEGAIA_RC_NO_SELECT_MENU=1` keeps the hosts' keys.
        if std::env::var_os("LEGAIA_RC_NO_SELECT_MENU").is_none() {
            session.set_menu_buttons(legaia_engine_session::RETAIL_MENU_BUTTONS);
        }
        // The lead's clip players, as a play host binds them.
        // It also hands the session's headless frame tail the scene's clip
        // banks (`SceneHost::headless_clip_banks`), so the clip cues drain as
        // a play host drains them: the player's scene picks resolve and an
        // NPC re-target (an ambient walker's walk / stand switch) binds.
        // `LEGAIA_RC_NO_CUE_DRAIN=1` keeps the old bank-less drain.
        legaia_engine_session::scene_actors::bind_scene_actors(&mut session.host);
        let no_cue_drain = std::env::var_os("LEGAIA_RC_NO_CUE_DRAIN").is_some();
        if no_cue_drain {
            session.host.headless_clip_banks = None;
        }
        // `LEGAIA_RC_PORT_PAD=1` (lane W) runs the port's default pad and
        // walk delivery instead of the retail pipeline the seed pins: the pad
        // on the vsync it is pressed, the overworld step paid out a vsync at
        // a time. A diagnostic, for measuring what the pipeline buys.
        if std::env::var_os("LEGAIA_RC_PORT_PAD").is_some() {
            session.host.world.toggles.immediate_pad = true;
            session.host.world.toggles.smooth_walk = true;
        }
        // `LEGAIA_DIAG_WALK_PORT_LOADS=1`: the port's instant loads, so a
        // heard film crosses its doors as the default mode does.
        if std::env::var_os("LEGAIA_DIAG_WALK_PORT_LOADS").is_some() {
            session.host.world.toggles.skip_load_holds = true;
        }
        // What both play hosts raise.
        session.host.world.locomotion.leading_edge_wall_probes = true;
        session.host.world.locomotion.follow_terrain_height = true;
        session.host.world.locomotion.vertical_settle = true;
        session.host.world.npcs.solid = true;
        session.host.world.npcs.animate = true;
        // ...and the live loop, whose field tick is the one that samples
        // the player's tile and runs the region reader: without it a walked
        // film never counts a step down or rolls a fight, where retail's
        // counter drains every step (`noaru_field_card_walk`'s from the
        // seated `794` to its roll at vsync `841`).
        session.host.world.toggles.live_gameplay_loop = true;
        if Self::listens() {
            // A listening film may run on into the fight, which waits on the
            // pad as a play host's does (`LiveLoopOpts::player_battle`).
            session.host.world.battle.player_driven = true;
            session
                .host
                .world
                .set_seru_registry(legaia_engine_battle::seru_learning::SeruRegistry::retail());
        }
        // The Field Move option the state was saved under: a held pad walks
        // at its run speed when the player had picked Run (`0x800846CC`,
        // `World::field_run_active`). `LEGAIA_RC_WALK_RUN=1` forces Run,
        // `=0` Walk.
        session.host.world.locomotion.run_default =
            match std::env::var("LEGAIA_RC_WALK_RUN").as_deref() {
                Ok("0") => false,
                Ok(_) => true,
                Err(_) => retail.field_move_run,
            };
        // The region roll's step counter (`_DAT_8007B5FC`): how many steps
        // the walk has left before a fight is walk history, so a film from a
        // state one step short of an encounter rolls on retail's step. A
        // harness seat (lane W); `LEGAIA_RC_NO_STEP_SEAT=1` keeps the seed's.
        if std::env::var_os("LEGAIA_RC_NO_STEP_SEAT").is_none() {
            session
                .host
                .world
                .set_encounter_step_counter(retail.encounter_step_counter);
        }
        // The wanderers' stream state and the world's seed, so a film's
        // `rng` column and its `rand()`-driven NPCs track retail's.
        super::seat_ambient_streams(session, retail);
        // The music poller's battle pre-stage and its read in flight.
        super::seat_battle_prestage(session, retail);
        // The talk controller the state holds alive.
        super::seat_talk_controller(session, retail);
        // The records the state's load spawned, ahead of the emitter.
        super::seat_emitter_order(session, retail);
        // A state inside the credits holds the latch the entry before it
        // raised; without it every scene of the chain loads as a door does.
        session.host.world.audio.credits_latch |= retail.credits_latch;
        // The track word parked over a track still open: the next door closes
        // it, which costs its load two vsyncs.
        let audio = &mut session.host.world.audio;
        if audio.current_bgm == Some(legaia_engine_core::world::BGM_PARK_SENTINEL) {
            audio.bgm_parked_over_track = retail.field_bgm_open;
        }
        // Every drawn actor's clip where the RAM holds it: a placement's
        // idle phase is the history of the passes since its clip started,
        // which the seed's scene entry does not replay, so a film left on the
        // seed's phases compared two arbitrary cursors. Seated, the clip
        // columns read how the pose moves from retail's. A harness seat;
        // `LEGAIA_RC_NO_CLIP_SEAT=1` leaves the seed's phases.
        if std::env::var_os("LEGAIA_RC_NO_CLIP_SEAT").is_none() {
            // A placement the state holds on another clip than the seed's
            // entry bound (an ambient walker its stream stood back on its
            // standing move, `town01`'s villagers on `11` where the entry
            // bound the walk `12`) is bound to the state's clip first, so
            // the cursor seat below lands on it.
            seat_npc_clip_ids(session, &retail.object_clips_ram);
            for c in &retail.object_clips_ram {
                session.host.world.seed_object_prop_clip(
                    usize::from(c.record),
                    c.clip,
                    c.cursor,
                    c.flags,
                    c.rate,
                );
            }
            if std::env::var_os("LEGAIA_RC_NO_PLAYER_CLIP_SEAT").is_none()
                && let Some(c) = retail.player_clip_ram
            {
                seat_player_clip(session, c);
            }
        }
        // A placed object the state holds semi-transparent (field-VM `4C D6`,
        // `chitei2`'s corridor pillars): the walk-on record that raised the
        // bit ran before the save, and no tile the film crosses runs it again.
        for &(record, byte) in &retail.object_flags {
            session
                .host
                .world
                .seed_object_draw_flags(usize::from(record), byte);
        }
        // A placed object the state holds collision-exempt (a door the player
        // pushed open, `+0x10 & 3`) stops blocking from the film's first
        // step. A harness seat; `LEGAIA_RC_NO_EXEMPT_SEAT=1` keeps the seed's.
        if std::env::var_os("LEGAIA_RC_NO_EXEMPT_SEAT").is_none() {
            for &(record, bits) in &retail.object_exempt {
                session
                    .host
                    .world
                    .seed_object_prop_exempt(usize::from(record), bits);
            }
        }
        if std::env::var_os("LEGAIA_RC_PART_DIAG").is_some() {
            for s in &retail.part_vm {
                eprintln!(
                    "R rec {:#x} pc {} wait {} loops {:?} 5c {}",
                    s.record_off, s.pc, s.wait_timer, s.loops, s.field_5c
                );
            }
            for p in session.host.world.ambient.fx.iter().filter(|p| !p.finished) {
                let st = &p.state;
                eprintln!(
                    "E rec {:#x} pc {} wait {} loops {:?} 5c {}",
                    p.record_off,
                    st.pc,
                    st.wait_timer,
                    [st.field_88, st.field_8a, st.field_8c, st.field_8e],
                    st.field_5c
                );
            }
        }
        // Each placed object's op-`0x4B` envelope where the state holds it:
        // where a pulse stands is time since its arm, which the seed's settle
        // does not replay (`jou`'s flesh mounds). A harness seat;
        // `LEGAIA_RC_NO_MORPH_SEAT=1` keeps the seed's envelopes.
        if std::env::var_os("LEGAIA_RC_NO_MORPH_SEAT").is_none() {
            for m in &retail.morphs_ram {
                session.host.world.seed_field_morph(
                    m.flat,
                    &m.weights,
                    &m.lanes,
                    m.done_mask,
                    m.env,
                );
            }
        }
        // The floor ladder's oscillators where the state holds them: a rung's
        // phase is time since the scene's install (`bubu1`'s sea and jetties).
        if let Some(w) = retail.view_window {
            let views = session.host.world.npcs.published_views_mut();
            session.camera.seat_unset_view_window(views, w);
        }
        if let Some(ladder) = retail.floor_ladder {
            session.host.world.seed_floor_rungs(ladder);
        }
        session.host.world.seed_window_spawn_ladder(
            retail
                .window_actors
                .iter()
                .map(|a| (a.descriptor, (a.x, a.y, a.z))),
        );
        if !retail.floor_bobs.is_empty() {
            let bobs: Vec<_> = retail
                .floor_bobs
                .iter()
                .map(|b| (b.rung, b.pos, b.vel, b.accel, b.target))
                .collect();
            session.host.world.seed_floor_ladder(&bobs);
        }
        // A place name or balloon still up: how long it stands is time since
        // the door.
        if let Some(b) = &retail.live_balloon {
            session.host.world.cutscene.text_balloon = Some(b.clone());
        }
        // The options the recording was played under. The window's own rows
        // take them beside this (`FilmWindow::options_seat`).
        if let Some(options) = retail.options {
            legaia_engine_save_state::WorldSaveState::set_retail_options(
                &mut session.host.world,
                options,
            );
        }
        // The ambient parts' programs where the state holds them: a part's
        // waits run from its spawn on the game pass, so the pass its next
        // `rand()` op lands on is time since the entry, which the seed's
        // settle does not replay.
        if std::env::var_os("LEGAIA_RC_NO_PART_VM").is_none() {
            // An emitter a beat before the save installed holds one actor
            // pool slot, which the stagers' headroom guard (`2F 37`) counts:
            // without `garmel`'s record 4 a fourth of its sheets stands that
            // retail's guard halts at birth.
            super::retail_obs::seat_missing_emitters(session, retail);
            session
                .host
                .world
                .stand_up_ambient_parts(&retail.whole_parts);
            let (seated, of) = session.host.world.seat_ambient_part_vm(&retail.part_vm);
            session
                .host
                .world
                .seat_ambient_sheet_words(&retail.whole_parts);
            session
                .host
                .world
                .seat_ambient_part_keyframes(&retail.part_keyframes);
            if std::env::var_os("LEGAIA_RC_PART_DIAG").is_some() {
                eprintln!(
                    "part vm seated {seated} of {of} phase {} fog {} live {} table {:?}",
                    retail.vsync_phase,
                    retail.fog_live.len(),
                    retail.fog_live_count,
                    retail.frame_table
                );
            }
        }
        // Where the sea's palette walkers stand in their cycles.
        // The seed's settle banked steps the state's words already count.
        session.host.world.take_clut_walk_steps();
        for w in &mut session.host.world.terrain.clut_walk_clocks {
            w.seat(&retail.clut_walk);
        }
        session.host.world.terrain.clut_walk_seat =
            (!retail.clut_walk.walkers.is_empty()).then(|| retail.clut_walk.clone());
        // The fog pool as the state left it: its live count gates the next
        // spawns (`_DAT_8007BCA8`, FUN_801D629C), so a film from an empty
        // pool draws past the cap until it fills. The seed's warm-up ticks
        // accumulated a step the state's records have already taken.
        session.host.world.fog.install_snapshot(&retail.fog_live);
        // The count the spawner reads is the word the last render step wrote,
        // not the records alive at the save: a state saved between a pass's
        // spawns and its render step holds both (`field_walled_collision_pin`:
        // 73 records up, the word 66, and retail's first pass spawns).
        if !retail.fog_live.is_empty() {
            session.host.world.fog.live = retail.fog_live_count;
        }
        session.host.world.fog.pending_dt = 0;
        // The smoothed camera offset `_DAT_8007BCAC` as the state holds it:
        // the fog walk takes it off every record's height before the
        // player-box test that ages a record twice (`FUN_8003F3FC`,
        // `0x8003F64C..0x8003F710`), and the seed's short settle leaves it on
        // the per-scene initialiser's `0x3C` easing down. `teien_field_run`
        // holds `0`; seated at the seed's `40`, slot `79` (height `-112`,
        // under the standing player) missed the box, aged at half retail's
        // rate, and stayed up a pass past retail's, filling the pool when
        // retail's spawner seated a point. A harness seat;
        // `LEGAIA_RC_NO_OFFSET_SEAT=1` keeps the seed's.
        if std::env::var_os("LEGAIA_RC_NO_OFFSET_SEAT").is_none() {
            session.host.world.camera.offset_ease = retail.fog_offset;
        }
        // The game frame's phase: retail's next pass opens `step - phase`
        // vsyncs into the film, which the engine's accumulators reach from
        // `phase - 1`; a state saved on the pacer's return holds the first
        // vsync on `0`.
        // The pacer's history: a state saved a few frames after a slow
        // stretch runs on at the raised step until those samples leave the
        // ring, and falls to the floor when retail's does. A harness seat;
        // `LEGAIA_RC_NO_FRAME_RING=1` holds the state's step instead.
        // A swap the seed's replay started that retail had finished at the
        // save: its install is no frame of the film's to pay for
        // (`World::forgo_bgm_install_price`). A harness seat.
        if !retail.bgm_swap_in_flight {
            session.host.world.forgo_bgm_install_price();
        }
        // The walk-region box as the state latched it: the decoration pass,
        // the ground clamp and the actor cull all read the latch, not the
        // player's tile, and a state can hold a box no tile of its player's
        // would latch (`kor5_post_43a_checkpoint`: latched in the temple,
        // the player poked outside after). A harness seat;
        // `LEGAIA_RC_NO_REGION_BOX_SEAT=1` keeps the box the entry latched.
        if let Some(b) = retail.region_box
            && std::env::var_os("LEGAIA_RC_NO_REGION_BOX_SEAT").is_none()
        {
            session.host.world.terrain.region_attributes.box_bytes = b;
        }
        let mut anchor_cost = None;
        if std::env::var_os("LEGAIA_RC_NO_FRAME_RING").is_none()
            && let Some((history, cursor, step, cost)) = retail.frame_cost_seat()
        {
            let world = &mut session.host.world;
            world.seed_frame_cost_history(history, cursor, step, cost);
            // A state saved inside the pacer's wait is waiting out the step
            // of the frame before (`0x1F800392`, stored after the wait).
            if let Some((wait, _)) = retail.step_bytes.filter(|b| b.0 > 0) {
                world.clock.pass_wait = Some(wait.max(world.clock.frame_step_floor));
            }
            // A state saved on phase `0` holds a frame whose pacer block has
            // not run: its sample lands in the ring on the film's first
            // vsync (every cached phase-`0` film reads the ring cursor one
            // past the state's there), ahead of the first pass the engine
            // runs, and its resolve is the step that pass takes. The sample
            // is the newest one's stand-in. A harness seat;
            // `LEGAIA_RC_NO_RING_FLIGHT=1` leaves the ring as saved.
            if retail.vsync_phase == 0 && std::env::var_os("LEGAIA_RC_NO_RING_FLIGHT").is_none() {
                let floor = world.clock.frame_step_floor;
                let step = world
                    .clock
                    .frame_step_telemetry
                    .resolve(cost, true, floor)
                    .vsyncs_per_tick();
                world.clock.frame_step = step.max(floor).max(1);
            }
            // The frame-cost model, where it prices the field, carries the
            // change from the state's measured cost, not its own level
            // (`World::anchor_field_frame_cost`), once the camera and the
            // fog pool stand where the state's do (below). A harness seat;
            // `LEGAIA_RC_NO_COST_ANCHOR=1` runs the model as play does. A
            // state saved on a menu screen (game mode `0x17`) measured that
            // screen, not the field the film returns to: anchored on its
            // `49` hblanks, `menu_door_wind_map03_retail` ran the overworld at
            // step `2` where retail and play run `3`.
            if world.toggles.field_frame_cost
                && retail.game_mode == 0x03
                && std::env::var_os("LEGAIA_RC_NO_COST_ANCHOR").is_none()
            {
                let notes = world.toggles.field_cost_score_notes;
                anchor_cost = film_opening_costs()
                    .and_then(|v| film_anchor_level(&v, notes))
                    .or_else(|| anchor_level(&history, cursor, cost, notes));
            }
        }
        // A state saved in the frame's prologue still owes that frame's
        // passes: that frame opens one vsync into the film.
        let phase = if retail.frame_owed {
            u32::from(session.host.world.clock.game_frame_wait()).saturating_sub(1)
        } else {
            retail.vsync_phase
        };
        let hold_first = seat_frame_phase(&mut session.host.world, phase);
        let g = &mut session.camera.globals.0;
        let c = &retail.camera;
        g[0] = i32::from(c.pitch);
        g[1] = i32::from(c.yaw);
        g[9] = i32::from(c.h);
        [g[3], g[4], g[5]] = c.eye;
        [g[6], g[8]] = c.focus;
        // A state saved between a frame's actor pass and its render pass
        // holds that frame's spawns unwalked (age `0`, and more records up
        // than the live count): retail's first step past the save is that
        // frame's fog walk, not the next frame's actor pass. Run it here, so
        // the pool ages and frees a pass in step with retail's and the first
        // spawner reads the count that walk writes.
        //
        // A state saved inside the walk itself has walked part of the pool
        // already: the walk counts its survivors into the live word as it
        // goes, slot by slot, so the first `live` records up are the frame's
        // walked ones and only those past them still owe the frame's step.
        let pending = pending_fog_walk(retail);
        if pending != PendingFogWalk::None && std::env::var_os("LEGAIA_RC_NO_FOG_WALK").is_none() {
            let step = u32::from(session.host.world.clock.frame_step.max(1));
            let walked: Vec<usize> = match pending {
                PendingFogWalk::From(rank) => {
                    let pool = &mut session.host.world.fog;
                    let done: Vec<usize> = (0..pool.records.len())
                        .filter(|&i| pool.records[i].alive)
                        .take(rank)
                        .collect();
                    for &i in &done {
                        pool.records[i].alive = false;
                    }
                    done
                }
                _ => Vec::new(),
            };
            session.host.world.fog.pending_dt = step;
            session.fog_render_tick();
            let pool = &mut session.host.world.fog;
            for &i in &walked {
                pool.records[i].alive = true;
            }
            pool.live += walked.len() as u16;
        }
        // The anchor prices the seat with the fog sheets the state's pool
        // draws, which the seat itself has not emitted (an installed
        // snapshot carries no quads): a walk over a copy of the pool counts
        // them, and only its counts are kept. Anchored on an empty sheet list,
        // `retona_field_card_boot`'s `45` sheets had read as a cost rise the
        // moment the first walk drew them.
        // The HUD panel the state's frame builds is part of the measured
        // cost the anchor takes the level of: its countdown run out with the
        // player where the countdown last cached him (`FUN_801D0D38`'s
        // position compare). Seated before the anchor so the model carries
        // the panel as part of the level, not as a change past it.
        let hud_seated = std::env::var_os("LEGAIA_RC_NO_HUD_SEAT").is_none()
            && retail.hud_countdown == Some(0)
            && retail.hud_cached.is_some()
            && retail.hud_cached == retail.player.map(|[x, _, z]| (x, z));
        session.host.world.note_field_hud_drawn(hud_seated);
        if let Some(cost) = anchor_cost {
            let saved = session.host.world.fog.clone();
            session.host.world.fog.pending_dt = 1;
            session.fog_render_tick();
            let drawn = std::mem::replace(&mut session.host.world.fog, saved);
            let pool = &mut session.host.world.fog;
            pool.quads = drawn.quads;
            // The walk's price reads its records and its kept halves.
            (pool.walked, pool.kept_halves) = (drawn.walked, drawn.kept_halves);
            session.host.world.anchor_field_frame_cost(cost);
        }
        hold_first
    }

    pub(super) fn run(
        &self,
        session: &mut NativeSession,
        retail: &RetailObs,
        overlay: &mut legaia_engine_menu_runtime::menu_runtime::MenuRuntime,
    ) -> Result<()> {
        let mut drive = FilmDrive::open(self, session, retail);
        let no_cue_drain = std::env::var_os("LEGAIA_RC_NO_CUE_DRAIN").is_some();
        let mut bound_scene = session.host.world.active_scene_label.clone();
        let mut f = std::io::BufWriter::new(std::fs::File::create(&self.out)?);
        writeln!(
            f,
            "tick,x,y,z,heading,clip,pitch,yaw,h,eye_x,eye_y,eye_z,focus_x,focus_z,offset_ease,cursor,rate,record,scene,held,engaged,tint,rng,talk,enc,menu,cues,word,track,playing,swap,mk,ck,mv,cv,fired,side_req,side_ack,vol,pager,av,s_off,b_flow,b_state,b_side"
        )?;
        // A placement's flat MAN index is its channel slot past the scene's
        // partition-0 count, which is the scene's own: a film that crosses a
        // scene change re-reads it for the scene it is in.
        let partition0 = |session: &NativeSession| {
            session
                .host
                .scene
                .as_ref()
                .and_then(|s| s.field_man_payload(&session.host.index).ok().flatten())
                .and_then(|man| legaia_scene_formats::man_section::parse(&man).ok())
                .map_or(0, |mf| mf.header.partition_counts[0].max(0) as u16)
        };
        let mut n0 = partition0(session);
        let mut n0_scene = session.host.world.active_scene_label.clone();
        // The seek-ahead stage and the field XA drive, to tag their edges in
        // the `cues` column (`seek<stage>`, `xa` for a one-shot's start).
        let mut seek_was = session.host.world.field_xa_seek_stage();
        let run_overlay = std::env::var_os("LEGAIA_RC_NO_OVERLAY").is_none();
        let menu_cues = std::env::var_os("LEGAIA_RC_NO_MENU_CUES").is_none();
        let mut prev_pad = 0u16;
        // The tick the movie the script started opened on.
        let mut fmv_from: Option<usize> = None;
        // Each voice's key-on count as the last film tick left it
        // (`audio_sweep::film_frame`).
        let mut film_keys: Vec<u32> = Vec::new();
        // The screen blip the overlay raised this tick: a play host keys it
        // on its own channel, so it reaches the film's `cues` column here.
        let mut overlay_cue: Option<u8> = None;
        let mut xa_was = session.host.world.field_xa_busy();
        // The cue voices sounding on the two ticks before this one (`cv`).
        let mut cv_seen = [0u32; 2];
        let mut actors = self.out.clone();
        actors.set_extension("actors.csv");
        let mut a = std::io::BufWriter::new(std::fs::File::create(&actors)?);
        writeln!(a, "tick,flat,x,z,heading,clip,cursor,rate")?;
        // Each placed object's op-`0x4B` lane weights, against retail's
        // `walk_film_actors.csv` `morph_w*` columns (actor `+0xA0..`).
        let mut morphs_path = self.out.clone();
        morphs_path.set_extension("morphs.csv");
        let mut mo = std::io::BufWriter::new(std::fs::File::create(&morphs_path)?);
        writeln!(mo, "tick,record,w0,w1,w2,w3,w4")?;
        // Each placed object's actor words, a row per change, against the
        // `walk_film_actors.csv` rows of its flat record.
        let mut objects_path = self.out.clone();
        objects_path.set_extension("objects.csv");
        let mut ob = std::io::BufWriter::new(std::fs::File::create(&objects_path)?);
        writeln!(
            ob,
            "tick,flat,key,x,y,z,heading,flags,w8e,w24,w28,scale,tint"
        )?;
        let mut object_rows: std::collections::BTreeMap<usize, String> = Default::default();
        let mut battle_hud = legaia_engine_battle::battle_hud_state::BattleHud::default();
        // `LEGAIA_RC_WALK_CLONES=1`: each live after-image (`engine.clones.csv`),
        // against the recorder's `walk_film_clones.csv` (`LEGAIA_CLONES=1`).
        let mut clones = match std::env::var_os("LEGAIA_RC_WALK_CLONES") {
            Some(_) => {
                let mut p = self.out.clone();
                p.set_extension("clones.csv");
                let mut w = std::io::BufWriter::new(std::fs::File::create(&p)?);
                writeln!(w, "tick,n,x,y,z,pitch,yaw,roll,cursor,fraction,colour")?;
                Some(w)
            }
            None => None,
        };
        // Each ambient channel's `rand()` draws, per tick: what a split against
        // retail's `draws.csv` (a breakpoint on `0x80056798`) names.
        let mut draws_path = self.out.clone();
        draws_path.set_extension("draws.csv");
        let mut d = std::io::BufWriter::new(std::fs::File::create(&draws_path)?);
        writeln!(d, "tick,flat,draws")?;
        // Every script context the engine steps, per tick: the flat index of
        // its record and its PC from the record's base, against a retail
        // context's `+0x50` and `+0x9E` (the actor rows' `flat` / `record`).
        let mut records_path = self.out.clone();
        records_path.set_extension("records.csv");
        let mut rec = std::io::BufWriter::new(std::fs::File::create(&records_path)?);
        writeln!(rec, "tick,flat,pc")?;
        let mut bodies = record_bodies(session);
        let mut seen_draws: std::collections::BTreeMap<u8, u32> = session
            .host
            .world
            .npcs
            .ambient
            .iter()
            .map(|(&k, c)| (k, c.vm.rand_draws))
            .collect();
        // `LEGAIA_RC_WALK_FOG=1`: the fog pool's live count and every live
        // record's `slot:age:rate:x:z:y` a tick (`engine.fog.csv`), the rows a
        // PCSX-Redux probe of `_DAT_8007BCA8` and the pool writes.
        let mut fog = match std::env::var_os("LEGAIA_RC_WALK_FOG") {
            Some(_) => {
                let mut p = self.out.clone();
                p.set_extension("fog.csv");
                let mut w = std::io::BufWriter::new(std::fs::File::create(&p)?);
                writeln!(w, "tick,live,cap,recs,box,view")?;
                Some(w)
            }
            None => None,
        };
        // `LEGAIA_RC_WALK_FADES=1`: what stands between the field and the
        // screen a tick (`engine.fades.csv`): whether a menu-overlay screen
        // holds it black, and each module fade's blend mode and colour, the
        // rows a retail film's screenshots (`LEGAIA_SHOT_EVERY`) date.
        let mut fades = match std::env::var_os("LEGAIA_RC_WALK_FADES") {
            Some(_) => {
                let mut p = self.out.clone();
                p.set_extension("fades.csv");
                let mut w = std::io::BufWriter::new(std::fs::File::create(&p)?);
                writeln!(w, "tick,covered,fades")?;
                Some(w)
            }
            None => None,
        };
        // `LEGAIA_RC_WALK_COST=1`: what each tick's field frame draws
        // (`World::field_frame_features`) beside the step it runs at
        // (`engine.cost.csv`), the engine side of a film's `frame_cost` column.
        let mut cost = match std::env::var_os("LEGAIA_RC_WALK_COST") {
            Some(_) => {
                // The state's own frame-time ring beside it: the retail cost
                // a state with no film of its own still carries.
                let mut r = self.out.clone();
                r.set_extension("ring.txt");
                std::fs::write(
                    &r,
                    format!(
                        "history={:?}\nstep_bytes={:?}\n",
                        retail.frame_history, retail.step_bytes
                    ),
                )?;
                let mut p = self.out.clone();
                p.set_extension("cost.csv");
                let mut w = std::io::BufWriter::new(std::fs::File::create(&p)?);
                writeln!(
                    w,
                    "tick,fired,step,dec_draws,dec_prims,dec_verts,ground,placed_draws,placed_prims,placed_verts,npcs,fog,parts,actors,scene,dec_quads,dec_lit,placed_quads,placed_lit,cost,npc_prims,loop_cells,fog_quads,placed_near_draws,placed_near_prims,placed_unlisted_draws,placed_unlisted_prims,placed_parked_draws,fitted,derived,box_cells,dec_groups,ground_window,npc_objects,npc_groups,placed_objects,placed_groups,list_actors,player_prims,d_dec,d_ground,d_actor,d_fog,d_tick,morph_vertices,placed_offtest_prims,ground_far,ground_sorted,npc_models,npc_clip_objects,npc_clip_prims,sprite_parts,default_arm_parts,default_arm_packets,default_arm_textured_packets,mesh_parts,event_cycles,score_notes,floor_scan,system_ops,system_ext_ops,sprite_skipped,sprite_near,sprite_sheet_parts,sprite_sheets,default_arm_near,tick_actors,sprite_vm_ops,default_arm_vm_ops,plain_parts_vm,static_parts,emitter_parts,tick_path,tick_path_actors,emitter_cycles,player_moving,player_locked,hud_members,hud_digits,box_drawn,box_rows,box_glyphs,box_typing,box_hidden_glyphs,box_mark,box_unframed,part_image_moves,static_vm_ops,scroll_parts,scroll_fired_parts,cycler_parts,lights_drawn,crawl_live,morph_weight_actors,player_walk,cycler_vm_ops,p_dec,p_ground,p_actor,p_fog,p_tick,p_saved,p_event,gpu_table,console_work,open_hold,vblanks,prestage"
                )?;
                Some(w)
            }
            None => None,
        };
        // `LEGAIA_RC_WALK_COST=features`: every count of each priced frame, one
        // line a tick (`engine.features.txt`).
        let mut features = match std::env::var("LEGAIA_RC_WALK_COST") {
            Ok(v) if v == "features" => {
                let mut p = self.out.clone();
                p.set_extension("features.txt");
                Some(std::io::BufWriter::new(std::fs::File::create(&p)?))
            }
            _ => None,
        };
        // `LEGAIA_DIAG_WALK_PARTS=1`: every live move-VM part as each tick
        // leaves it (`engine.parts.csv`), against the actor list
        // `_DAT_8007C350` of a state saved inside the film.
        let mut parts = match std::env::var_os("LEGAIA_DIAG_WALK_PARTS") {
            Some(_) => {
                let mut p = self.out.clone();
                p.set_extension("parts.csv");
                let mut w = std::io::BufWriter::new(std::fs::File::create(&p)?);
                writeln!(w, "tick,record,pc,wait,loops,flags,finished")?;
                Some(w)
            }
            None => None,
        };
        session.host.world.open_sfx_ring_tap();
        // The field party HUD a play host ticks, seated on the state's own
        // countdown so its panel goes up on retail's vsync: the frame-cost
        // model prices the panel into the frame that builds it
        // (`World::note_field_hud_drawn`). A harness seat;
        // `LEGAIA_RC_NO_HUD_SEAT=1` starts the kernel unseated.
        let mut hud = legaia_engine_field::world_map_panel_host::FieldPartyHud::new();
        let mut hud_scene = session.host.scene.as_ref().map(|s| s.name.clone());
        if std::env::var_os("LEGAIA_RC_NO_HUD_SEAT").is_none()
            && let (Some(n), Some(at)) = (retail.hud_countdown, retail.hud_cached)
        {
            hud.seat(n, at);
            hud.seat_hold(retail.hud_short_idle == Some(true), retail.player_engaged);
        }
        // `LEGAIA_RC_WALK_WAV=<path>`: the film is heard. Its mix goes to a
        // 44.1 kHz stereo WAV, one video frame of samples a tick, and the
        // sounding score is stood where the state's stands first
        // (`audio_sweep::seat_sounding_score`), so the recording opens on
        // the state's bar. The PCM oracle's `mix` channel reads it
        // (`scripts/ci/audio-pcm.py`). A harness seat.
        let mut wav_tick: Vec<i16> = Vec::new();
        let mut score_offsets: Option<(u16, Vec<usize>)> = None;
        // `LEGAIA_SEAT_SCORE_FILM=1` takes the same seat for a film whose
        // score position is compared and not heard (`s_off`).
        if Self::listens()
            && std::env::var_os("LEGAIA_SEAT_SCORE_FILM").is_some()
            && let Some(ram) = retail.score_ram.as_deref()
        {
            let seated = crate::audio_sweep::seat_film_score(session, ram);
            eprintln!("walk film: score seated on the state's position: {seated}");
        }
        let mut wav = match std::env::var_os("LEGAIA_RC_WALK_WAV") {
            Some(path) if Self::listens() => {
                let seated = retail
                    .score_ram
                    .as_deref()
                    .is_some_and(|ram| crate::audio_sweep::seat_sounding_score(session, ram));
                eprintln!("walk wav: score seated on the state's position: {seated}");
                // The voice clips and jingles are read off the disc as the
                // window reads them: without a source every one is silent.
                let files = std::env::var_os("LEGAIA_DISC_BIN")
                    .zip(session.bgm.as_mut())
                    .map_or(0, |(disc, bgm)| {
                        bgm.set_xa_lazy_source(std::path::Path::new(&disc))
                    });
                eprintln!("walk wav: {files} XA files on the disc");
                let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
                let bytes = self.ticks as u32 * (44_100 / 60) * 4;
                f.write_all(b"RIFF")?;
                f.write_all(&(36 + bytes).to_le_bytes())?;
                f.write_all(b"WAVEfmt ")?;
                f.write_all(&16u32.to_le_bytes())?;
                for v in [1u16, 2] {
                    f.write_all(&v.to_le_bytes())?;
                }
                f.write_all(&44_100u32.to_le_bytes())?;
                f.write_all(&(44_100u32 * 4).to_le_bytes())?;
                for v in [4u16, 16] {
                    f.write_all(&v.to_le_bytes())?;
                }
                f.write_all(b"data")?;
                f.write_all(&bytes.to_le_bytes())?;
                Some(f)
            }
            _ => None,
        };
        let mut pager = 1;
        for t in 0..self.ticks {
            let pad = drive.before_tick(session, overlay, t, pager);
            let edge = pad & !prev_pad;
            prev_pad = pad;
            // A shop or prize counter on the menu-overlay runtime runs as a
            // play host runs it: under a suspending screen the field is
            // frozen and the screen alone steps on the tick's edges (retail
            // swaps the field overlay out at mode `0x17`); otherwise the
            // field ticks, a screen the field VM opened this tick takes its
            // first step on no edge, and an open one steps on the edge. A
            // shop state's screen is open from the menu drive. A harness
            // seat; `LEGAIA_RC_NO_OVERLAY=1` ticks the field alone.
            if run_overlay && overlay.suspends_field() {
                // The pad pump a host's tick claim runs for a suspending
                // screen (`BootSession::claim_tick`): the screen's edges and
                // auto-repeat read off it.
                session.host.world.input.pump_held(pad);
                let cue = overlay.step_field_session(&mut session.host.world, edge);
                overlay_cue = cue.or(overlay_cue);
            } else {
                // The pause menu's blips, which the hosts key on their own
                // (`AudioDirector::queue_ui_cue`) by the engine rule both ask
                // (`field_menu_dispatch::pause_frame_blip`), off the edge the
                // menu reads: the session's menu step keys it the same way
                // (`BootSession::take_pause_menu_blip`), on the retail pad
                // pipeline's vsync and never under the open wipe. An open
                // that is not the field VM's blips as a confirm. Retail's ring
                // carries them, so the film's column does too. A harness seat;
                // `LEGAIA_RC_NO_MENU_CUES=1` leaves them out.
                let menu_was_open = session.field_menu_is_open();
                let scripted_open = session.host.world.scripted_menu_open_pending();
                // The hosts' pad entry, so the retail-faithful pad pipeline
                // (`World::retail_frame_pad`) runs as it does in play.
                session.host.world.set_pad(pad);
                session.tick()?;
                legaia_engine_session::scene_actors::follow_lead_rig(&mut session.host);
                // The movie the script started, over on retail's vsync.
                if session.host.world.active_fmv().is_some() {
                    fmv_from.get_or_insert(t as usize);
                }
                if let Some(from) = fmv_from
                    && let Some(&(_, field)) = self
                        .movie_ends
                        .iter()
                        .find(|&&(end, _)| from < end + MOVIE_SLIP && end <= t as usize)
                {
                    fmv_from = None;
                    session.host.world.finish_cutscene();
                    session.apply_pending_fmv_handoff();
                    let hold = &mut session.host.world.field_init_hold;
                    if *hold > 0 {
                        *hold = field.saturating_sub(t as usize + 1).max(1) as u16;
                    }
                }
                if let Some(from) = fmv_from
                    && self
                        .movie_spans
                        .iter()
                        .find(|&&(start, _)| start.abs_diff(from) < MOVIE_SLIP)
                        // Its last vsync is `from + len - 1`; the field init takes
                        // the next one.
                        .is_some_and(|&(_, len)| t as usize + 1 >= from + len)
                {
                    fmv_from = None;
                    session.host.world.finish_cutscene();
                    session.apply_pending_fmv_handoff();
                }
                if let Some(blip) = session.take_pause_menu_blip()
                    && menu_cues
                {
                    overlay_cue = Some(blip.cue()).or(overlay_cue);
                }
                if menu_cues && !menu_was_open && !scripted_open && session.field_menu_is_open() {
                    overlay_cue =
                        Some(legaia_engine_session::audio_director::RETAIL_MENU_CONFIRM_CUE as u8)
                            .or(overlay_cue);
                }
                if run_overlay {
                    let opened = overlay.poll_field_overlay(&mut session.host.world);
                    let cue = match opened {
                        Some(cue) => cue,
                        None => overlay.step_field_session(&mut session.host.world, edge),
                    };
                    overlay_cue = cue.or(overlay_cue);
                }
            }
            // A screen's blip sounds as the hosts sound it: on the delay
            // scheduler at zero delay, keyed by this tick's scheduler step
            // (`AudioDirector::queue_ui_cue`). The cue column takes it below.
            if let (Some(cue), Some(d)) = (overlay_cue, session.bgm.as_mut()) {
                d.queue_ui_cue(u16::from(cue));
            }
            // A listening film that runs on into a fight takes the hosts'
            // battle step (`BootSession::step_battle_presentation`) at the
            // hosts' point of the frame: it hands the director what a fight
            // raises off the ring (the start cue, the CD-XA clips, the duck,
            // the results' cues). The HUD is thrown away.
            if session.bgm.is_some()
                && (session.host.world.mode == SceneMode::Battle
                    || session.host.world.battle.intro.is_some())
            {
                let _ = session.step_battle_presentation(&mut battle_hud, &mut None);
            }
            // The audio frame a play host runs once a sim tick, and one
            // video frame of samples through the mix (`listens`).
            let mut film_audio = crate::audio_sweep::film_frame(
                session,
                run_overlay && overlay.suspends_field(),
                &mut film_keys,
                wav.as_ref().map(|_| &mut wav_tick),
            );
            // `LEGAIA_RC_WALK_WAV`: the tick's samples, behind the header.
            if let Some(f) = wav.as_mut() {
                for s in wav_tick.drain(..) {
                    f.write_all(&s.to_le_bytes())?;
                }
            }
            // `cv` is the column retail's film reads: the voice record's
            // `+0x06`, the envelope the driver's flush read last
            // (`FUN_80065BAC`), which a key-on raises as it is staged and a
            // key-off leaves alone (`FUN_80067480` clears `+0x00`, `+0x04`
            // and the held mark `+0x1D`). So a voice reads sounding from its
            // key-on's tick, and silent two rows behind its envelope's
            // zero: the row the flush reads it on, and the flush the port's
            // voice writes run ahead of retail's (`Sequencer::read_envelopes`).
            if let Some(a) = film_audio.as_mut() {
                let live = a.sfx_mask;
                a.sfx_mask |= cv_seen[0] | cv_seen[1];
                cv_seen = [cv_seen[1], live];
            }
            tick_film_party_hud(session, &mut hud, &mut hud_scene);
            // A scene change binds the new scene's actors, as a play host
            // does on entry.
            if !no_cue_drain && session.host.world.active_scene_label != bound_scene {
                legaia_engine_session::scene_actors::bind_scene_actors(&mut session.host);
                bound_scene = session.host.world.active_scene_label.clone();
            }
            drive.after_tick(session, t);
            session.field_vram_tick();
            // The pool's render step a play host runs from its draw pass: it
            // writes the live count the next tick's fog spawns read.
            session.fog_render_tick();
            if let Some(w) = fades.as_mut() {
                let rows: Vec<String> = session
                    .host
                    .world
                    .screen_fade_draws()
                    .iter()
                    .map(|(rgb, abr, _)| format!("{abr}:{rgb:06X}"))
                    .collect();
                writeln!(
                    w,
                    "{t},{},{}",
                    u8::from(run_overlay && overlay.covers_field()),
                    rows.join(";")
                )?;
            }
            if let Some(w) = fog.as_mut() {
                let pool = &session.host.world.fog;
                let mut recs: Vec<_> = pool.records.iter().filter(|r| r.alive).collect();
                recs.sort_by_key(|r| r.slot);
                let recs: Vec<String> = recs
                    .iter()
                    .map(|r| {
                        format!(
                            "{}:{}:{}:{}:{}:{}",
                            r.slot, r.age, r.rate, r.x, r.z, r.y as u16
                        )
                    })
                    .collect();
                let b = session.host.world.terrain.region_attributes.box_bytes;
                let v = pool.view_window.unwrap_or_default();
                writeln!(
                    w,
                    "{t},{},{},{},{}:{}:{}:{},{}:{}:{}:{}",
                    pool.live,
                    pool.cap,
                    recs.join(" "),
                    b[0],
                    b[1],
                    b[2],
                    b[3],
                    v[0],
                    v[1],
                    v[2],
                    v[3]
                )?;
            }
            if let Some(w) = parts.as_mut() {
                for p in &session.host.world.ambient.fx {
                    let st = &p.state;
                    writeln!(
                        w,
                        "{t},{:#x},{:#x},{},{}/{}/{}/{},{:#x},{}",
                        p.record_off,
                        st.pc,
                        st.wait_timer,
                        st.field_88,
                        st.field_8a,
                        st.field_8c,
                        st.field_8e,
                        st.flags,
                        u8::from(p.finished),
                    )?;
                }
            }
            if let Some(w) = cost.as_mut() {
                let world = &session.host.world;
                let f = world.field_frame_features().unwrap_or_default();
                write!(
                    w,
                    "{t},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                    u8::from(world.clock.game_tick_fired),
                    world.clock.frame_step,
                    f.decoration_draws,
                    f.decoration_prims,
                    f.decoration_verts,
                    f.ground_cells,
                    f.placed_draws,
                    f.placed_prims,
                    f.placed_verts,
                    f.npcs,
                    f.fog,
                    f.parts,
                    world.actors.iter().filter(|a| a.active).count(),
                    world.active_scene_label,
                    f.decoration_quads,
                    f.decoration_lit,
                    f.placed_quads,
                    f.placed_lit,
                    world.clock.frame_cost.unwrap_or(-1),
                    f.npc_prims,
                    f.decoration_loop_cells,
                    f.fog_quads,
                    f.placed_near_draws,
                    f.placed_near_prims,
                    f.placed_unlisted_draws,
                    f.placed_unlisted_prims,
                    f.placed_parked_draws,
                )?;
                let parts =
                    legaia_engine_core::world::field_frame_units::derived_field_frame_parts(&f);
                // B3: both models' price of the same counts, and the derived
                // model's finer counts (`field_frame_units`).
                write!(
                    w,
                    ",{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                    legaia_engine_core::world::field_frame_cost::field_frame_cost(&f),
                    legaia_engine_core::world::field_frame_units::derived_field_frame_cost(&f),
                    f.decoration_box_cells,
                    f.decoration_groups,
                    f.ground_window_cells,
                    f.npc_objects,
                    f.npc_groups,
                    f.placed_objects,
                    f.placed_groups,
                    f.list_actors,
                    f.player
                        .map_or(0, |m| m.kinds.iter().map(|&k| u32::from(k)).sum::<u32>()),
                    parts[0],
                    parts[1],
                    parts[2],
                    parts[3],
                    parts[4],
                    f.morph_vertices,
                    f.placed_offtest_kinds.iter().sum::<u32>(),
                    f.ground_far_cells,
                    f.ground_sorted_cells,
                    f.npc_models,
                    f.npc_clip_objects,
                    f.npc_clip_prims,
                    f.sprite_parts,
                    f.default_arm_parts,
                    f.default_arm_packets,
                    f.default_arm_textured_packets,
                    f.mesh_parts,
                    f.event_cycles,
                    // The note-ons this tick's frame models read: the seat's,
                    // or the shadow's once it took the score over.
                    session.host.world.score_vsync_note_ons(),
                    f.floor_scan_cycles,
                    f.system_ops.map_or(0, |o| o.0),
                    f.system_ops.map_or(0, |o| o.1),
                )?;
                write!(
                    w,
                    ",{},{},{},{},{},{}",
                    f.sprite_skipped_parts,
                    f.sprite_near_parts,
                    f.sprite_sheet_parts,
                    f.sprite_sheets,
                    f.default_arm_near_parts,
                    f.tick_actors,
                )?;
                write!(
                    w,
                    ",{},{},{},{},{},{},{}",
                    f.sprite_vm_ops,
                    f.default_arm_vm_ops,
                    f.plain_vm_parts,
                    f.static_parts,
                    f.emitter_parts,
                    f.tick_path_cycles.unwrap_or_default().0,
                    f.tick_path_cycles.unwrap_or_default().1,
                )?;
                // What else the tick pass's price is made of, so its classes
                // can be set against `retail-exec actor-ticks`' one by one.
                write!(
                    w,
                    ",{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                    world
                        .cutscene
                        .element_frame
                        .emitter_cycles
                        .unwrap_or_default(),
                    u8::from(f.player_moving),
                    u8::from(f.player_locked),
                    f.hud_members,
                    f.hud_digits,
                    f.box_drawn,
                    f.box_rows,
                    f.box_glyphs,
                    u8::from(f.box_typing),
                    f.box_hidden_glyphs,
                    u8::from(f.box_mark),
                    u8::from(f.box_unframed),
                    f.part_image_moves,
                    f.static_vm_ops,
                    f.scroll_parts,
                    f.scroll_fired_parts,
                    f.cycler_parts,
                    f.lights_drawn,
                    u8::from(f.crawl_live),
                    f.morph_weight_actors,
                    f.player_walk_cycles.unwrap_or_default(),
                    f.cycler_vm_ops,
                )?;
                // The newest price's own passes in cycles: the counts above
                // are read after the tick, which has spent the frame's
                // one-off work.
                let p = world.field_cost_last_priced.unwrap_or_default();
                let [dec, ground, actor, fog, tick, saved] =
                    legaia_engine_core::world::field_frame_units::derived_field_frame_cycles(&p);
                writeln!(
                    w,
                    ",{dec},{ground},{actor},{fog},{tick},{saved},{},{},{},{},{},{}",
                    p.event_cycles,
                    // On a console's timing: the GPU's wait over the newest
                    // table and the frame's own work with no interrupt, in
                    // hblanks.
                    world.field_table_built,
                    legaia_engine_core::world::field_frame_units::console_frame_work_x100(&p) / 100,
                    // How far the score's opening calc holds the frame's
                    // start back (hblanks x 100), and the vblanks its time
                    // spans.
                    world.field_frame_hold().0,
                    world.field_frame_hold().1,
                    // The battle pre-stage's words: stage, loader, member,
                    // sections read, the read's sectors and its age.
                    {
                        let q = &world.audio.battle_prestage;
                        format!(
                            "{}/{:02x}/{}/{}/{}/{}",
                            q.stage, q.loader, q.member, q.section, q.read_sectors, q.read_age
                        )
                    },
                )?;
                if let Some(d) = features.as_mut()
                    && !world.clock.game_tick_fired
                {
                    writeln!(
                        d,
                        "{t} {p:?} actors: {:?} ticks: {:x?}",
                        legaia_engine_core::world::field_frame_units::derived_actor_pass_cycles(&p),
                        world.field_tick_path_rows()
                    )?;
                }
            }
            if session.host.world.active_scene_label != n0_scene {
                n0 = partition0(session);
                bodies = record_bodies(session);
                n0_scene = session.host.world.active_scene_label.clone();
            }
            // The cue ring's writes this tick, `;`-joined ids (`-` none): the
            // engine half of the film's `cues` column, a push being an id
            // that newly fills a slot of retail's `0x8007B6D8`.
            // The session drains the ring for its director inside the tick;
            // the tap keeps what it drained. What is still queued (a write
            // after the drain) goes through the tap too.
            let _ = session.host.world.take_sfx_ring_ops();
            let cues: Vec<String> = session
                .host
                .world
                .take_sfx_ring_tap()
                .into_iter()
                .filter_map(|op| {
                    use legaia_engine_system::sound_state::SfxRingOp as O;
                    match op {
                        O::Push(id) | O::ReplaceLast(id) | O::WriteSlot(_, id) => Some(id),
                        O::PushUnlessSustained { id, .. } | O::ArmSlot(_, id, _) => Some(id),
                        _ => None,
                    }
                })
                .map(|id| id.to_string())
                .collect();
            let mut cues = cues;
            // The battle-start sound (`0x1F` / `0x4D`): retail's intro stores
            // it straight into the ring's slot 0, and the port carries it on
            // the battle cue queue a play host drains. The tap above already
            // holds that slot write (`World::tick_battle_intro`), so the film,
            // which has no such host, drains the queue without counting it
            // again: counted twice, `karisto_fight` read an engine-only push.
            if session.host.world.battle.intro.is_some() {
                let _ = session.host.world.drain_battle_sfx_cues();
            }
            if let Some(cue) = overlay_cue.take() {
                cues.push(cue.to_string());
            }
            let seek_now = session.host.world.field_xa_seek_stage();
            if seek_now != seek_was {
                cues.push(format!("seek{seek_now}"));
                seek_was = seek_now;
            }
            let xa_now = session.host.world.field_xa_busy();
            if xa_now && !xa_was {
                cues.push("xa".to_string());
            }
            xa_was = xa_now;
            let cues = if cues.is_empty() {
                "-".to_string()
            } else {
                cues.join(";")
            };
            // The music half of the row: the track word, the attached track
            // and whether it plays, the swap walk in flight, the tick's
            // key-ons and the sounding voices by bus, the cues the scheduler
            // keyed, and the side-band pair. `-1` where nothing listens.
            let music = {
                let word = session.host.bgm_track_word.map_or(-1, i32::from);
                let swap = u8::from(session.host.world.audio.bgm_swap_in_flight());
                let (side_req, side_ack) = session.host.world.side_band_pair();
                match &film_audio {
                    Some(a) => {
                        let fired = if a.fired.is_empty() {
                            "-".to_string()
                        } else {
                            let ids: Vec<String> = a.fired.iter().map(|i| i.to_string()).collect();
                            ids.join(";")
                        };
                        format!(
                            "{word},{},{},{swap},{},{},{:#08x},{:#08x},{fired},{side_req},{side_ack},{}",
                            a.track.map_or(-1, i32::from),
                            u8::from(a.playing),
                            a.bgm_keys,
                            a.sfx_keys,
                            a.bgm_mask,
                            a.sfx_mask,
                            a.vol,
                        )
                    }
                    None => format!("{word},-1,-1,{swap},-1,-1,-,-,-,{side_req},{side_ack},-1"),
                }
            };
            pager = pager_state(&session.host.world);
            let levels: Vec<String> = film_audio
                .iter()
                .flat_map(|a| &a.emitter_volumes)
                .map(|(v, l, r)| format!("{v}:{l}:{r}"))
                .collect();
            let levels = if levels.is_empty() {
                "-".to_string()
            } else {
                levels.join(";")
            };
            // The read offset of the event the sequencer waits on, retail's
            // `f_off`: both count from the score's first event, which the
            // record's start (`+0x04`) stands on.
            use legaia_engine_audio::AudioSink;
            let at = session.bgm.as_ref().and_then(|d| {
                let track = d.last_started?;
                let (event, _) = d.audio().with_core(|core| core.sequencer_position())?;
                if score_offsets.as_ref().is_none_or(|(t, _)| *t != track) {
                    let entry = session.host.music_bank_entry_bytes(track).ok()??;
                    let split = legaia_engine_system::chunk_install::owned_bank_offsets(&entry)?;
                    let offsets = psx_seq::event_stream_offsets(entry.get(split.seq..)?).ok()?;
                    score_offsets = Some((track, offsets));
                }
                let offsets = &score_offsets.as_ref()?.1;
                Some(offsets.get(event)? - offsets.first()?)
            });
            let at = at.map_or(-1, |o| o as i64);
            let world = &session.host.world;
            // A fight's command flow, action state and side-band stage
            // (retail's `ctx[+0x6]`, `+0x7`, `+0x276`), `-1` outside one.
            let fight = if world.mode == SceneMode::Battle {
                let ctx = &world.battle_ctx;
                format!(
                    "{},{},{}",
                    world.battle.flow.raw(),
                    ctx.action_state,
                    ctx.menu_open
                )
            } else {
                "-1,-1,-1".to_string()
            };
            let music = format!("{music},{pager},{levels},{at},{fight}");
            let Some(ms) = world
                .player_actor_slot
                .and_then(|s| world.actors.get(usize::from(s)))
                .map(|a| &a.move_state)
            else {
                continue;
            };
            if let Some(w) = clones.as_mut() {
                let mut live: Vec<_> = world.field_clones().collect();
                live.sort_by_key(|c| c.link_rank);
                for (n, c) in live.into_iter().enumerate() {
                    let ([x, y, z], p) = (c.pose.pos, c.pose);
                    writeln!(
                        w,
                        "{t},{n},{x},{y},{z},{},{},{},{},{},{:06X}",
                        p.pitch, p.yaw, p.roll, c.cursor, c.tint.1, c.tint.0
                    )?;
                }
            }
            for (&slot, c) in &world.npcs.ambient {
                let was = seen_draws.insert(slot, c.vm.rand_draws).unwrap_or(0);
                if c.vm.rand_draws > was {
                    writeln!(d, "{t},{},{}", n0 + u16::from(slot), c.vm.rand_draws - was)?;
                }
            }
            let contexts = world
                .cutscene
                .timeline
                .iter()
                .chain(&world.field_vm.helper_contexts)
                .filter(|tl| !tl.done);
            for tl in contexts {
                let flat = bodies
                    .iter()
                    .find(|(_, b)| b == tl.bytecode.as_ref())
                    .map_or(-1, |&(f, _)| i32::from(f));
                writeln!(rec, "{t},{flat},{}", tl.pc)?;
            }
            // The touched record the talk runner steps (retail's dialog SM
            // `FUN_80039B7C` runs it on the touched actor's own context, so
            // retail's row is that placement's `+0x9E`). A prop's record has
            // no placement slot here and is written as flat `-2`.
            if let Some(i) = world.dialog.inline.as_ref().filter(|i| !i.done) {
                let flat = i.npc_slot.map_or(-2, |s| i32::from(n0 + u16::from(s)));
                writeln!(rec, "{t},{flat},{}", i.pc)?;
            }
            // A placement with no text and no walk has no live position of its
            // own; it stands on its context's seat.
            let seated = world.field_vm.channels.iter().filter_map(|c| {
                let slot = u8::try_from(c.placement_index).ok()?;
                (!c.object_bind && !world.npcs.positions.contains_key(&slot)).then_some((
                    slot,
                    c.ctx.world_x as i16,
                    c.ctx.world_z as i16,
                ))
            });
            let live = world.npcs.positions.iter().map(|(&s, &(x, z))| (s, x, z));
            for (slot, x, z) in live.chain(seated) {
                let h = world.npcs.heading(slot).wrapping_sub(0x800);
                // The placement's clip cursor, against retail's `+0x5C` /
                // `+0x68` / `+0x6A`; `-1` for an actor no clip is bound to.
                let (clip, cursor, rate) =
                    world
                        .npcs
                        .clip_cursors
                        .get(&slot)
                        .map_or((-1, -1, -1), |c| {
                            // A stopped actor's `+0x5C` reads `0`; its clip
                            // pointer and cursor stand.
                            let clip = if world.npcs.clip_held.contains(&slot) {
                                0
                            } else {
                                i32::from(c.anim_id)
                            };
                            (clip, i32::from(c.cursor), i32::from(c.rate))
                        });
                writeln!(
                    a,
                    "{t},{},{x},{z},{h},{clip},{cursor},{rate}",
                    n0 + u16::from(slot)
                )?;
            }
            for &record in world.npcs.object_pack_slots.keys() {
                let Some(lanes) =
                    world.field_morph_lanes(legaia_engine_core::world::MorphOwner::Object(record))
                else {
                    continue;
                };
                let w = |i: usize| lanes.get(i).map_or(0, |l| l.1);
                writeln!(
                    mo,
                    "{t},{record},{},{},{},{},{}",
                    w(0),
                    w(1),
                    w(2),
                    w(3),
                    w(4)
                )?;
            }
            for c in world.field_vm.channels.iter().filter(|c| c.object_bind) {
                let x = &c.ctx;
                let row = format!(
                    "{},{},{},{},{},{},{:08X},{},{},{},{},{:06X}:{}",
                    x.script_id,
                    c.placement_index,
                    x.world_x as i16,
                    x.world_y as i16,
                    x.world_z as i16,
                    x.field_26 as i16,
                    x.flags,
                    x.field_8e,
                    x.field_24,
                    x.field_28,
                    x.field_72,
                    x.field_74 & 0x00FF_FFFF,
                    x.field_78
                );
                if object_rows.get(&c.placement_index) != Some(&row) {
                    writeln!(ob, "{t},{row}")?;
                    object_rows.insert(c.placement_index, row);
                }
            }
            // The pause menu: `1` from its open, `2` once the wipe has spawned it.
            let menu = if !session.field_menu_is_open() {
                0
            } else if session.pause_wipe().menu_spawned() {
                2
            } else {
                1
            };
            let g = &session.camera.globals.0;
            let anim = world.locomotion.player_anim.as_ref();
            // The scene change's own timeline: the scene, whether the hold
            // is parked, whether the player is engaged, and the strongest
            // channel of any full-screen wash pushed this tick.
            let tint = world
                .screen_tint_push_args()
                .iter()
                .map(|&(_, _, p)| (p & 0xFF).max((p >> 8) & 0xFF).max((p >> 16) & 0xFF))
                .max()
                .unwrap_or(0);
            writeln!(
                f,
                "{t},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:08x},{},{},{},{},{}",
                ms.world_x,
                ms.world_y,
                ms.world_z,
                // Retail's heading space, as the placements' rows below: the
                // engine's `0` faces `+Z`, retail's `+0x26` is half a turn
                // round, so the raw word read `2048` off retail's on every film.
                ms.render_26.wrapping_sub(0x800),
                0,
                g[0] as i16,
                g[1] as i16,
                g[9] as i16,
                g[3],
                g[4],
                g[5],
                g[6],
                g[8],
                world.camera.offset_ease,
                anim.map_or(-1, |a| a.playing_clip().2 as i32),
                world.locomotion.player_clip_rate,
                anim.map_or(-1, |a| a.playing_clip().1 as i32),
                world.active_scene_label,
                u8::from(world.scene_transition_hold.is_some()),
                u8::from(world.script_context_engages_player()),
                tint,
                world.rng_state,
                // Retail's `talk` column is the touch hold `*(0x801C6EA4) + 0x62`.
                world.dialog.touch_hold,
                world.encounter_step_counter(),
                menu,
                cues,
                music,
            )?;
        }
        session.host.world.input.set_pad(0);
        if let Some(w) = cost.as_mut() {
            w.flush()?;
        }
        f.flush()?;
        a.flush()?;
        mo.flush()?;
        d.flush()?;
        rec.flush()?;
        Ok(())
    }
}

/// A film's per-tick seats, from its first tick on: what the state holds in
/// flight (a departure, the score's position), the recording's steps and
/// `rand()` words, the pokes and the paging hand. The headless film
/// ([`WalkFilm::run`]) and the play window's ([`super::film_window`]) step the
/// same one, so the two run one film.
pub struct FilmDrive {
    film: WalkFilm,
    /// `RetailObs::departure_countdown`, until the hold it stands on is up.
    depart_seat: Option<i32>,
    departure_state: Option<u16>,
    cd_read_sectors_left: Option<u32>,
    depart_spent: i32,
    score: Option<super::score_seat::ScoreTimeline>,
    score_shift: i64,
    score_handover: Option<()>,
    score_seat_starts: Option<(u32, u32)>,
    /// The state's main RAM, until the first tick has seated the score
    /// shadow on it (`score_seat`).
    score_ram: Option<Vec<u8>>,
    boxes_only: bool,
    hand: Option<Pager>,
    /// The first tick's accumulators must be held ([`seat_frame_phase`]).
    hold_first: bool,
    /// The film has opened a game frame of its own.
    frame_opened: bool,
    /// The clock's wait while a step's own vsync holds the next frame off.
    wait_kept: Option<Option<u8>>,
    /// The scene stood under its field init on the last tick.
    in_load: bool,
    /// What a tick lies behind the recording's vsync since the last load.
    load_shift: i64,
    /// The state's yielded latch (`RetailObs::script_yield_latch`), owed to
    /// the world once the screen the state holds open has closed: the record
    /// that opened a counter is parked on it, and no port context stands for
    /// it.
    yield_owed: bool,
}

/// A gap between two recorded draws longer than this is a scene's load.
const LOAD_VSYNCS: u64 = 16;

impl FilmDrive {
    /// Stand `session` on the state's own instant and open the film on it.
    pub(super) fn open(film: &WalkFilm, session: &mut NativeSession, retail: &RetailObs) -> Self {
        let hold_first = film.stand(session, retail);
        // A state saved mid-departure holds the scene-change actor's
        // countdown in RAM (`RetailObs::departure_countdown`): seat the
        // engine's parked hold on it, the first time one is parked inside the
        // film's opening ticks, less the frame steps the film has already
        // opened, with the actor's state and, for one still waiting on its
        // chunk, the driver's sectors still to arrive
        // (`RetailObs::cd_read_sectors_left`). The hold ticks the actor on the
        // engine's own frames. Left to the engine's own fresh actor,
        // `s2_rimelm_town01` (countdown `30`) left `map01` forty vsyncs after
        // retail. A harness seat; `LEGAIA_RC_NO_DEPART_SEAT=1` keeps the
        // engine's.
        // Only with the actor live: the screen byte stays `0x80` past an
        // arrival, so `drake_castle_to_worldmap` (no departure in flight,
        // the byte up and `gp+0x710` reading in range) handed its countdown
        // to the hold its own exit opened three ticks in and left Drake
        // Castle on the crossing frame where retail runs `74` vsyncs on.
        let depart_seat = retail
            .departure_countdown
            .filter(|_| retail.departure_state.is_some())
            .filter(|_| std::env::var_os("LEGAIA_RC_NO_DEPART_SEAT").is_none());
        // The pad the state's last frame latched: the frame after the save
        // reads it, not the film's first pad (`kor3_field_route_walk` holds
        // the route walk's Left and steps once more under it before the
        // film's Up). Only a state saved inside the pacer's wait
        // (`vsync_phase` past `0`) opens its next pass on the film's first
        // vsyncs, on the buffer as saved; one saved on the vblank its frame
        // opened on has built that frame's pad already, and its next build
        // reads the film's. `kor_field_route_walk` and `kor4_field_route_walk`
        // (phase `0`, the buffer holding another press than the held word)
        // stood still on retail and stepped once under the seat, which put
        // every camera row off. A harness seat; `LEGAIA_RC_NO_PAD_SEAT=1`
        // keeps the pipeline empty.
        if !session.host.world.toggles.immediate_pad
            && retail.vsync_phase != 0
            && std::env::var_os("LEGAIA_RC_NO_PAD_SEAT").is_none()
        {
            session.host.world.seat_retail_frame_pad(retail.pad_buffer);
        }
        // A voice line still reading at the save: the drive word's remaining
        // read, which the engine's own run to the state's PC cannot know
        // (`RetailObs::xa_drive_left`). A harness seat;
        // `LEGAIA_RC_NO_XA_SEAT=1` keeps the engine's.
        if std::env::var_os("LEGAIA_RC_NO_XA_SEAT").is_none()
            && (retail.xa_drive_left.is_some() || retail.xa_seek_parked)
        {
            session
                .host
                .world
                .seat_field_xa_drive(retail.xa_drive_left.unwrap_or(0), retail.xa_seek_parked);
        }
        // The seek-ahead starter's stage, for a record parked on its op: the
        // engine's own run to the PC starts it over. Stage `3` waits on a
        // seek whose start the RAM does not date, so it keeps the engine's.
        if let Some(stage) = retail.xa_seek_stage.filter(|&s| s != 3) {
            session.host.world.seat_field_xa_seek_stage(stage);
        }
        // The side-band pair the state holds: a script's request for the bank
        // already loaded passes at once, and the seed's entry had left the
        // scene's own there (`conc3_field_inn_night`: `2070`, not `2116`).
        super::retail_obs::seat_side_band(&mut session.host.world, retail);
        // The score's note-ons a vblank, from the state's own position on:
        // the frame-cost model charges each to the frame whose time spans
        // its vblank (`World::charge_score_vblank`), as a play host's
        // sequencer hands them over. A harness seat of the score's position
        // (`score_seat`); `LEGAIA_RC_NO_SCORE_SEAT=1` plays none.
        let score = (std::env::var_os("LEGAIA_RC_NO_SCORE_SEAT").is_none()
            && session.host.world.toggles.field_cost_score_notes
            && !session.host.world.toggles.field_cost_counted_paths)
            .then(|| {
                let ram = retail.score_ram.as_deref()?;
                super::score_seat::score_timeline(&session.host, ram, film.ticks as usize + 8)
            })
            .flatten();
        // Tick `t` opens on the `t`-th vblank past the state's: the first
        // count is the calc that runs once the film's first vsync ends.
        // `korout_field_door_hop`'s nine-note vblank lands in the frame
        // retail measures `535` across, and `doman_field_card_boot`'s bursts
        // in the frames it measures `10..22` over their neighbours.
        // `LEGAIA_RC_SCORE_SHIFT` moves it, a probe.
        let score_shift: i64 = std::env::var("LEGAIA_RC_SCORE_SHIFT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(-1);
        // With the slot followed by its own record the shadow itself is stood
        // where the state's score stands, and counts the whole film.
        let score_ram = (std::env::var_os("LEGAIA_RC_NO_SCORE_SEAT").is_none()
            && session.host.world.toggles.field_cost_score_notes
            && session.host.world.toggles.field_cost_counted_paths)
            .then(|| retail.score_ram.clone())
            .flatten();
        // The probe's hand reads the state of the vsync it presses on; this
        // one reads the tick before, so it waits one less.
        // The talk recorder pages boxes only: a panel a record opens (a coin
        // counter, a shop) stays up on both sides. A walk film that pokes a
        // heading says so with `:panels`: its recorder confirms them.
        let boxes_only = !film.page_panels && film.pokes.iter().any(|p| p.talk.is_some());
        let hand = film.page_after.map(|after| Pager {
            after,
            late: u32::from(after > 0),
            state: 1,
            stood: 0,
        });
        let score_handover = std::env::var_os("LEGAIA_RC_NO_SCORE_HANDOVER")
            .is_none()
            .then_some(());

        Self {
            film: film.clone(),
            depart_seat,
            departure_state: retail.departure_state,
            cd_read_sectors_left: retail.cd_read_sectors_left,
            depart_spent: 0,
            score,
            score_shift,
            score_handover,
            score_seat_starts: None,
            score_ram,
            boxes_only,
            hand,
            hold_first,
            frame_opened: false,
            wait_kept: None,
            in_load: false,
            load_shift: 0,
            yield_owed: retail.script_yield_latch,
        }
    }

    /// The recording's vsync tick `t` stands for. A load takes each side its
    /// own time, so under the pass seat the recording is read from the first
    /// frame the new scene runs on both: retail's opened its step ahead of
    /// the vsync its draw closed.
    fn recorded_vsync(&mut self, world: &legaia_engine_core::world::World, t: u64) -> u64 {
        let held = world.field_init_hold > 0;
        if std::mem::replace(&mut self.in_load, held) && !held {
            let from = t.saturating_add_signed(self.load_shift);
            let first = self
                .film
                .opens
                .windows(2)
                .filter(|w| u64::from(w[1] - w[0]) > LOAD_VSYNCS && u64::from(w[1]) + 60 > from)
                .map(|w| i64::from(w[1]))
                .next();
            if let Some(draw) = first {
                let opened = self
                    .film
                    .arrival_ahead_of(draw as u64)
                    .map_or(draw + 1 - i64::from(world.clock.frame_step), |v| v as i64);
                self.load_shift = opened - t as i64;
            }
        }
        t.saturating_add_signed(self.load_shift)
    }

    /// The seats of film tick `t`, ahead of its step, and the pad word it is
    /// held under. `pager` is the pager's state as the tick before left it
    /// ([`pager_state`]).
    pub fn before_tick(
        &mut self,
        session: &mut NativeSession,
        menu: &mut legaia_engine_menu_runtime::menu_runtime::MenuRuntime,
        t: u64,
        pager: u16,
    ) -> u16 {
        if self.yield_owed && !menu.is_open() {
            self.yield_owed = false;
            session.host.world.dialog.script_yield_latch = true;
        }
        let score_fed = self.score.as_ref().map_or(0, |tl| {
            usize::try_from(t as i64 + self.score_shift)
                .ok()
                .and_then(|i| tl.after.get(i))
                .copied()
                .unwrap_or(0)
        });
        // The seat holds the state's score only: once the world's own
        // score record stops the slot's occupant (a timed release, a
        // commit) or starts a score from its top (op `0x35` installs
        // another track, or a replay off the pause bit), the session's
        // shadow sequencer (`ScoreShadow`) counts the notes the film now
        // plays. `koin1b` `P2[5]`'s record installs a new score at vsync
        // `3645`, and its first section's burst at `3746` costs retail's
        // frame `60` hblanks where the seat still counted the old one.
        // `LEGAIA_RC_NO_SCORE_HANDOVER=1` keeps the seat to the end.
        let score_mark = (
            session.score_shadow.starts(),
            session.host.world.audio.bgm_slot_stops(),
        );
        if self.score_seat_starts.is_none() && t > 0 {
            self.score_seat_starts = Some(score_mark);
        }
        let seat_live =
            self.score_handover.is_none() || self.score_seat_starts.is_none_or(|n| score_mark == n);
        if self.score.is_some() && seat_live {
            session.host.world.note_score_vsync(u32::from(score_fed));
            // The seat counts note-ons only; the shadow's own events
            // are of a score it started from the top.
            session
                .host
                .world
                .note_score_vsync_events(Default::default());
        }
        if let Some(ram) = self.score_ram.take() {
            let shadow = &mut session.score_shadow;
            // With no score to stand on, the records the last one keyed are
            // still its sequence's: the next start's volume sets walk them.
            if !super::score_seat::seat_shadow(shadow, &session.host, &ram) {
                shadow.seat_owned_voices(super::score_seat::owned_voices(&ram));
            }
        }
        if t < 8
            && let Some(cd) = self.depart_seat
            && let Some(hold) = session.host.world.scene_transition_hold.as_mut()
        {
            // The frames the film already opened count down from the
            // RAM's value, a frame step each.
            use legaia_engine_field::scene_transition_actor::{
                STATE_COUNT, chunk_read_left_vsyncs,
            };
            let state = self.departure_state.unwrap_or(STATE_COUNT - 1);
            hold.actor.state = state.min(STATE_COUNT - 1);
            hold.actor.countdown = cd - self.depart_spent.max(0);
            // An actor still in state 3 waits on its chunk: the sectors
            // the driver had still to deliver, less the vsyncs the film
            // has run, and two vsyncs more: the hold's count falls on the
            // vsync it is seated on, and the film's tick `t` runs the
            // frame retail's row `t - 1` records (a departure's mode store
            // reads on the row after its frame, on both sides). Seated so,
            // `son`'s, `doman`'s and `town01`'s polls find the read done on
            // retail's frames.
            if state == 3 {
                let left = self
                    .cd_read_sectors_left
                    .map_or(0, |n| chunk_read_left_vsyncs(n) + 2)
                    .saturating_sub(t as u32);
                hold.seat_stream_left(left);
            }
            self.depart_seat = None;
        }
        let t = self.recorded_vsync(&session.host.world, t);
        // The menu overlay's CD read takes each run its own time: the load
        // ends on the vsync retail's first menu pass drew, the first draw at
        // the menu family's frame step of `1`.
        if !self.film.opens.is_empty() && !self.film.steps.is_empty() {
            let drew = self.film.opens.iter().any(|&v| u64::from(v) == t);
            let step = (t as usize)
                .checked_sub(1)
                .and_then(|i| self.film.steps.get(i));
            let ends = drew && step == Some(&1);
            session.seat_menu_load(ends);
            menu.seat_menu_load(ends);
        }
        // Tick `t` runs the frame the recording's vsync `t` shows, so the
        // word it starts on is the row before's and the step it opens on
        // is its own row's.
        if let Some(&r) = (t as usize)
            .checked_sub(2)
            .and_then(|i| self.film.rand.get(i))
        {
            session.host.world.rng_state = r;
        }
        session.host.world.seated_frame = self.film.frames.get(t as usize).copied().flatten();
        if let Some(&step) = (t as usize)
            .checked_sub(1)
            .filter(|_| self.film.frames.is_empty())
            .and_then(|i| self.film.steps.get(i))
        {
            let clock = &mut session.host.world.clock;
            // The frame the state was saved in waits out the state's own wait
            // byte: its step is the one it closes on, not the one it ran at
            // (`conc3_mist_night_free_displayed`: wait `3`, a stand-in sample
            // that resolves to `2`, and retail's next pass on vsync `3`).
            if let Some(wait) = self.wait_kept.take() {
                clock.pass_wait = wait;
            }
            if self.frame_opened {
                clock.pass_wait = Some(clock.frame_step);
            }
            // The pacer stores the step as the frame's work ends and then
            // waits for one vblank at least (`0x80017120..0x800171C0`), so
            // no frame opens on the vsync a longer step first shows on: the
            // work ran past the wait.
            if longer_step_on(&self.film.steps, t as usize) {
                self.wait_kept = Some(clock.pass_wait);
                clock.pass_wait = Some(u8::MAX);
            }
            clock.next_frame_step = Some(step.clamp(1, 4) as u8);
        }
        self.seat_open(session, t);
        if !self.film.opens.is_empty() {
            let drew = self.film.opens.iter().any(|&v| u64::from(v) + 1 == t);
            // The display's passes run in game mode `0x0D`; the first is
            // drawn on its vsync, and the second opens behind it.
            let loaded = self
                .film
                .opens
                .iter()
                .zip(&self.film.open_modes)
                .any(|(&v, &m)| m == 0x0D && u64::from(v) <= t && t < u64::from(v) + LOAD_VSYNCS);
            session.host.world.seat_map_display_frame(drew, loaded);
        }
        // Written between two passes, the probe's poke is read by the pass
        // behind its vsync.
        for &Poke {
            x,
            z,
            talk,
            region_box,
            ..
        } in self.film.pokes.iter().filter(|p| p.vsync + 1 == t)
        {
            let world = &mut session.host.world;
            if talk.is_some() {
                // The talk probe's poke opens the walk-region box to the
                // whole map, so the cull keeps no placement out.
                world.terrain.region_attributes.box_bytes = region_box;
                // It stands the camera's focus on the player too
                // (`0x80089118` / `0x80089120`), which a standing
                // player's follow camera leaves where it is: left behind,
                // the port draws and prices another part of the map.
                session.camera.globals.0[6] = -i32::from(x);
                session.camera.globals.0[8] = -i32::from(z);
            }
            // The view the last tick published takes the probe's focus write
            // with it. A plain poke writes no focus: the player's next tick
            // pins it (`World::follow_focus_step`).
            if talk.is_some()
                && let Some(v) = world.npcs.cull_view.as_mut()
            {
                v.focus_stored = [-i32::from(x), -i32::from(z)];
            }
            if let Some(a) = world
                .player_actor_slot
                .and_then(|s| world.actors.get_mut(usize::from(s)))
            {
                (a.move_state.world_x, a.move_state.world_z) = (x, z);
                if let Some(h) = talk {
                    a.move_state.render_26 = h.wrapping_add(0x800);
                }
                let y = i32::from(a.move_state.world_y);
                session
                    .camera
                    .seat_settled_player([i32::from(x), y, i32::from(z)]);
            }
            if self.film.poke_behind && talk.is_none() {
                session.host.world.seat_player_pin_behind_tick();
            }
        }
        let mut pad = self.film.pad_at(t);
        // The probe first samples on vsync `1`, so a page already up in
        // the state has stood for none of its hold on tick `0`'s row.
        if let Some(hand) = self.hand.as_mut()
            && t != 1
            && hand.press(if session.host.world.field_vm.submode_screen.is_open() {
                if self.boxes_only { 1 } else { PARKED_PANEL }
            } else {
                pager
            })
        {
            pad |= 0x4000;
        }
        pad
    }

    /// Hold the pacer on the recording's passes: the frame open on tick `t`
    /// lasts to the tick the next one opens on.
    fn seat_open(&self, session: &mut NativeSession, t: u64) {
        let opens = &self.film.opens;
        let next = opens.partition_point(|&v| u64::from(v) < t);
        let Some(&end) = opens.get(next) else {
            return;
        };
        let mut from = next.checked_sub(1).map_or(0, |i| u64::from(opens[i]) + 1);
        if u64::from(end) + 1 - from > LOAD_VSYNCS {
            // The frame behind a load ([`Self::recorded_vsync`]).
            from = self
                .film
                .arrival_ahead_of(u64::from(end))
                .unwrap_or_else(|| {
                    u64::from(end) + 1 - u64::from(session.host.world.clock.frame_step.max(1))
                });
            if t < from {
                return;
            }
        }
        // The frame the state holds is retail's own and opened before the
        // save: it lasts one count longer than the ticks it is seen for, so
        // none of them opens a frame.
        let saved = u64::from(next == 0);
        let wait = u8::try_from(u64::from(end) + 1 + saved - from).unwrap_or(u8::MAX);
        let world = &mut session.host.world;
        world.clock.pass_wait = Some(wait);
        // Ticks run since the frame opened; the opening tick itself stands
        // on a full count, which is what opens it.
        let run = if t == from && next > 0 {
            wait - 1
        } else {
            (t.saturating_sub(from + 1)).min(u64::from(wait) - 1) as u8
        };
        seat_frame_accums(world, run);
        // The model re-prices a frame in flight and raises the wait past the
        // recording's, a whole pass lost where its price stands a few hblanks
        // over a vsync, so the opening is seated too.
        if world.seated_frame.is_none()
            && let Some(&step) = (from as usize)
                .checked_sub(2)
                .or(Some(0))
                .and_then(|i| self.film.steps.get(i))
        {
            // The step on the row before the frame opened: the pacer stores
            // the next frame's on the row this one's work ends.
            world.seated_frame = Some(SeatedFrame {
                opens: run + 1 >= wait,
                step: step.clamp(1, 4) as u8,
                // The sample the pass left as it was drawn; the ring's
                // clamp (`700`) dates nothing.
                cost: (end as usize)
                    .checked_sub(1)
                    .and_then(|i| self.costs_at(i))
                    .filter(|&c| c < 700)
                    .map(|c| c as i32),
            });
        }
    }

    /// The recording's frame time on row `i`.
    fn costs_at(&self, i: usize) -> Option<u32> {
        self.film.costs.get(i).copied()
    }

    /// The seats behind film tick `t`'s step.
    pub fn after_tick(&mut self, session: &mut NativeSession, t: u64) {
        if self.depart_seat.is_some() && session.host.world.clock.game_tick_fired {
            self.depart_spent += i32::from(session.host.world.clock.frame_step);
        }
        self.frame_opened |= session.host.world.clock.game_tick_fired;
        if self.hold_first && t == 0 {
            seat_frame_accums(&mut session.host.world, 0);
            self.frame_opened = false;
        }
    }
}

/// The field pager's state as retail's `_DAT_801F2734` names it: the script
/// box's window phase, `0xA` while a closed box folds, `1` with no box up.
pub fn pager_state(world: &legaia_engine_core::world::World) -> u16 {
    let folds = world.dialog.pager_rest.box_ramp();
    let at_rest = if folds.is_some() { 0xA } else { 1 };
    world
        .dialog
        .inline
        .as_ref()
        .and_then(|i| i.panel.as_ref())
        .or_else(|| world.script_dialog_panel())
        .map_or(at_rest, |d| {
            match (d.menu_active(), d.picker_hand_drawn()) {
                // Retail numbers the slide and the menu by the open
                // byte: the odd state slides, the even one takes the pad.
                (true, open) => {
                    d.picker().map_or(0x11, |p| match p.open_byte & 0x7F {
                        0x27 => 0x13,
                        0x28 => 0x15,
                        0x29 => 0x17,
                        _ => 0x11,
                    }) + u16::from(open)
                }
                _ => u16::from(d.window().map_or(1, |w| w.phase.retail_state())),
            }
        })
}

/// The loaded MAN's partition-2 record bodies by flat index, as the world
/// slices them for a context.
fn record_bodies(session: &NativeSession) -> Vec<(u16, Vec<u8>)> {
    let Some(man) = session.host.world.field_vm.channels_man.as_deref() else {
        return Vec::new();
    };
    let Ok(file) = legaia_scene_formats::man_section::parse(man) else {
        return Vec::new();
    };
    let [n0, n1, n2] = file.header.partition_counts.map(|n| n.max(0) as usize);
    (0..n2)
        .filter_map(|i| {
            let (start, _, len) =
                legaia_scene_formats::field_disasm::partition_record_span(&file, man, 2, i)?;
            Some(((n0 + n1 + i) as u16, man[start..start + len].to_vec()))
        })
        .collect()
}

/// The game-frame accumulators a walk film starts on
/// ([`legaia_engine_vm::frame_clock::FrameClock::actor_vsync_accum`] and the
/// CLUT bank's twin), from the vsync of retail's frame the state was saved on
/// ([`RetailObs::vsync_phase`]). Returns whether the first tick must be held
/// (a phase of `0`, where the accumulators would need `-1`).
///
/// The frame pacer `FUN_80016B6C` waits out each frame with `VSync(step)`
/// (`jal 0x8005FB84` at `0x800171C0`), and libetc's `VSync` stores the vblank
/// count on return (`0x800797D4`, `0x8005FC8C..0x8005FCA0`), so the state's
/// vblank counter `0x8007A894` less that store is how far into its frame the
/// state was saved, and the next pass opens `step - phase` vsyncs on. Left on
/// the seed's own phase, every placement that turns on the pass grid turns a
/// vsync early or late. A phase of `step` was saved on the vblank the wait
/// returns on, its pass opening on the film's first vsync (`conc_field_card_boot`, `dolk2_market_noa`,
/// `koin1_field_route_walk`). A harness seat.
/// The field party HUD's step a play host runs once a frame
/// (`legaia_engine_screens::field_screens`): its rearm terms, its decision,
/// and what it hands the frame-cost model. The film has no dialog box or
/// menu layer of its own beyond the session's pause menu, so that is the
/// host's suppress term; the projected row only picks where the panel draws.
fn tick_film_party_hud(
    session: &mut NativeSession,
    hud: &mut legaia_engine_field::world_map_panel_host::FieldPartyHud,
    scene: &mut Option<String>,
) {
    legaia_engine_screens::field_screens::field_party_hud_rearm(hud, scene, &session.host);
    let suppressed = legaia_engine_world_views::world_map_panel_host::field_hud_suppressed(
        &session.host.world,
        session.field_menu_is_open(),
    );
    legaia_engine_screens::field_screens::field_party_hud_tick(
        hud,
        &session.host.world,
        suppressed,
        Some(legaia_engine_ui::field_party_hud::NO_PROJECTION_STAND_IN),
    );
    legaia_engine_screens::field_screens::field_party_hud_note_cost(
        hud,
        &mut session.host.world,
        suppressed,
    );
}

fn seat_frame_phase(world: &mut legaia_engine_core::world::World, phase: u32) -> bool {
    let step = u32::from(world.clock.game_frame_wait());
    if phase > step {
        return false;
    }
    seat_frame_accums(world, phase.saturating_sub(1) as u8);
    phase == 0
}

/// How much of its frame's fog walk the state was saved with still to run.
///
/// The table the frame is building holds packets but no fog sheet
/// ([`RetailObs::frame_table`]): the render pass has not reached its fog
/// stage. Or the pool says so itself: a record the spawner seated this frame
/// stands at age `0` until a walk adds `rate * dt` to it (`FUN_8003F3FC`),
/// and the live count `_DAT_8007BCA8` is the last walk's.
///
/// A table that already holds fog sheets was saved inside the walk. The walk
/// zeroes the live word before it starts and adds each survivor as it passes
/// it (`0x8003F398`, `0x8003F3C8`), so the word counts the records behind its
/// cursor: `vell_fog_field` holds `24` up and the word `14`, and its first
/// vsync steps the ten records past the fourteenth and none before them.
fn pending_fog_walk(retail: &RetailObs) -> PendingFogWalk {
    if retail.fog_live.is_empty() {
        return PendingFogWalk::None;
    }
    // A record in flight (`RetailObs::fog_in_flight`) sits right after the
    // `live` survivors the walk has counted, and has taken the frame's step.
    let live = usize::from(retail.fog_live_count) + usize::from(retail.fog_in_flight.is_some());
    // The walk had started: its sheets are in the table and the live word
    // holds its running count. It walks in slot order (`FUN_8003F348`), so
    // the first `live` records up are behind its cursor.
    if retail.frame_table.is_some_and(|(_, fog)| fog > 0) && retail.fog_live.len() > live {
        let mut slots: Vec<u8> = retail.fog_live.iter().map(|r| r.slot).collect();
        slots.sort_unstable();
        let behind = |s: u8| slots.iter().position(|&x| x == s).is_some_and(|i| i < live);
        // A record behind the cursor has taken the frame's step; one at age
        // `0` there would not have, so that pool is not mid-walk.
        if !retail.fog_live.iter().any(|r| r.age == 0 && behind(r.slot)) {
            return PendingFogWalk::From(live);
        }
    }
    if retail.frame_table.is_some_and(|(n, fog)| n > 0 && fog == 0)
        || retail.fog_live.iter().any(|r| r.age == 0)
        || retail.fog_live.len() > live
    {
        PendingFogWalk::Whole
    } else {
        PendingFogWalk::None
    }
}

/// What of the frame's fog walk a state still owes ([`pending_fog_walk`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PendingFogWalk {
    /// The walk ran before the save, or the pool is empty.
    None,
    /// The render pass had not reached its fog stage: every record owes it.
    Whole,
    /// Saved inside the walk: the records past the first `n` up owe it.
    From(usize),
}

fn seat_frame_accums(world: &mut legaia_engine_core::world::World, accum: u8) {
    world.clock.actor_vsync_accum = accum;
    world.ambient.clut_vsync_accum = accum;
}

/// Bind each MAN placement whose world-owned clip is not the state's
/// (`ObjectClipSeed::clip`) to the state's clip, from the bank the scene's
/// actors were bound from (`SceneHost::headless_clip_banks`), swap the
/// world's clip player for it, and latch it
/// as the playing move (`+0x5E`) the ambient walker's requests compare
/// against. A harness seat.
/// The player's clip where the RAM holds it: a scene-bank clip the script
/// bound (`A2 F8 <id>` with the party-bank bit down) is bound first, then the
/// cursor, control word and rate are seated on the player's clip and on the
/// cross-context cursor a talk's `AD F8 08` reads. The seed's record ran
/// from its start and reached the gate PC with the clip at another phase,
/// so an end-latch wait behind the gate ran out on the seed's phase, not
/// retail's. A harness seat; `LEGAIA_RC_NO_PLAYER_CLIP_SEAT=1` leaves it.
fn seat_player_clip(session: &mut NativeSession, c: ObjectClipSeed) {
    let scene = c.record == 1;
    if scene
        && let Some(record) = u16::from(c.clip).checked_sub(1)
        && let Some(bank) = session
            .host
            .headless_clip_banks
            .as_ref()
            .and_then(|b| b.scene_anm.clone())
        && let Some(clip) = legaia_engine_field::field_anim::FieldClipPlayer::from_record(
            &bank,
            usize::from(record),
        )
        && let Some(anim) = session.host.world.locomotion.player_anim.as_mut()
    {
        anim.bind_scripted(record, clip);
    }
    let world = &mut session.host.world;
    world.seed_player_clip(c.clip, c.cursor, c.flags, c.rate, scene);
    if scene {
        use legaia_engine_scene::field_env::{PLAYER_ANCHOR_TARGET, PLAYER_CLIP_STANDIN_FRAMES};
        let bank = &mut world.props.bank;
        bank.bind_actor_clip(PLAYER_ANCHOR_TARGET, c.clip, PLAYER_CLIP_STANDIN_FRAMES);
        if let Some(a) = bank.actor_clip_mut(PLAYER_ANCHOR_TARGET) {
            a.cursor = c.cursor;
            a.flags = c.flags;
            if c.rate != 0 {
                a.rate = c.rate;
            }
        }
    }
}

/// Stand the hall a settled contest hands back to where the parked actor pool
/// holds it: its lamps' programs, its wanderers' streams and every clip run
/// on from the player's walk to the counter, which a seed's entry does not
/// replay.
pub(super) fn seat_parked_hall(session: &mut NativeSession, retail: &RetailObs) {
    let world = &mut session.host.world;
    let rows = &retail.return_streams;
    world.seed_ambient_order(&rows.iter().map(|s| s.seat.flat).collect::<Vec<_>>());
    for s in rows {
        world.seed_ambient_walker(s.seat.flat, s.x, s.z, s.heading);
        world.seed_ambient_stream(&s.seat);
    }
    let mut parts = retail.return_part_vm.clone();
    if world.rebase_part_vm_seeds(&mut parts).is_some() {
        world.seat_ambient_part_vm(&parts);
    }
    let field = &retail.return_field;
    seat_npc_clip_ids(session, &field.object_clips);
    seat_parked_clips(session, retail);
    let world = &mut session.host.world;
    for m in &field.morphs {
        world.seed_field_morph(m.flat, &m.weights, &m.lanes, m.done_mask, m.env);
    }
    if let Some(c) = field.player_clip {
        seat_player_clip(session, c);
    }
}

/// The clip cursors of [`seat_parked_hall`].
pub(super) fn seat_parked_clips(session: &mut NativeSession, retail: &RetailObs) {
    let world = &mut session.host.world;
    for c in &retail.return_field.object_clips {
        world.seed_object_prop_clip(usize::from(c.record), c.clip, c.cursor, c.flags, c.rate);
    }
}

fn seat_npc_clip_ids(session: &mut NativeSession, clips: &[ObjectClipSeed]) {
    let Some(banks) = session.host.headless_clip_banks.clone() else {
        return;
    };
    let world = &mut session.host.world;
    for c in clips {
        let Some(slot) = world
            .field_vm
            .channels
            .iter()
            .find(|ch| !ch.object_bind && usize::from(ch.ctx.script_id) == usize::from(c.record))
            .and_then(|ch| u8::try_from(ch.placement_index).ok())
        else {
            continue;
        };
        let Some(&special) = banks.targets.get(&slot) else {
            continue;
        };
        let Some(bound) = world.npcs.clip_cursors.get(&slot).map(|k| k.anim_id) else {
            continue;
        };
        if bound == c.clip || c.clip == 0 {
            continue;
        }
        let bank = if world.npc_clip_party_bank(slot, special) {
            banks.locomotion_anm.as_ref()
        } else {
            banks.scene_anm.as_ref()
        };
        let Some(player) = bank.and_then(|b| {
            legaia_engine_field::field_anim::FieldClipPlayer::from_record(
                b,
                usize::from(c.clip) - 1,
            )
        }) else {
            continue;
        };
        world.bind_npc_clip_cursor(slot, c.clip, &player);
        world.npcs.clip_current.insert(slot, c.clip);
        world.npcs.clip_players.insert(slot, player);
    }
}

/// The level a walk film anchors the frame-cost model on
/// (`World::anchor_field_frame_cost`): an order statistic of the ring's
/// newest [`ANCHOR_SAMPLES`] samples under the `0x2BC` clamp, not the newest
/// alone. One frame's time carries its own interrupts - a score's note
/// burst, a CD completion - so a level taken off one sample counts a burst
/// twice: `kor4_field_route_walk`'s newest reads `485` and the frames after
/// the save `471..480`, `doman_field_card_boot`'s `449` and `438..449`.
///
/// With the score's note-ons priced (`WorldToggles::field_cost_score_notes`,
/// `World::charge_score_vblank`) the model adds every burst as it comes, so
/// the anchor is the frame with the fewest: the second lowest
/// ([`ANCHOR_NOTES_RANK`]). Interrupts only lengthen a frame, and `kor4`'s
/// median `483` sits `11` hblanks over the `472` its frames settle at once
/// the save's CD read ends, which put its six-note vblank at vsync `167`
/// past the `0x1FE` rung retail's stays under (`97` of `98` on the low
/// anchor, `57` on the median). Without the term the bursts are the
/// level's, and the anchor is the median: `doman`'s `rand()` run reads
/// `118` of `139` there where the newest sample's read `102`.
///
/// A harness seat; `LEGAIA_RC_ANCHOR_SAMPLES=1` takes the newest sample, and
/// `LEGAIA_RC_ANCHOR_RANK=<n>` another rank under the note term (a probe).
///
/// `None` where every sample reads the clamp `0x2BC`: the pacer stores no
/// frame's time past it, so the ring holds no level and the model keeps its own.
fn anchor_level(history: &[i16; 16], cursor: usize, newest: i32, score_notes: bool) -> Option<i32> {
    let n: usize = std::env::var("LEGAIA_RC_ANCHOR_SAMPLES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(ANCHOR_SAMPLES)
        .clamp(1, 16);
    if n == 1 {
        return Some(newest);
    }
    let mut v: Vec<i32> = (1..=n)
        .map(|k| i32::from(history[(cursor + 16 - k) & 0xF]))
        .filter(|&c| c > 0 && c < 0x2BC)
        .collect();
    if v.is_empty() {
        return None;
    }
    v.sort_unstable();
    let rank = if score_notes {
        std::env::var("LEGAIA_RC_ANCHOR_RANK")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(ANCHOR_NOTES_RANK)
    } else {
        v.len() / 2
    };
    Some(v[rank.min(v.len() - 1)])
}

/// The film's own opening frames, as its recording measured them
/// (`LEGAIA_RC_ANCHOR_FILM`, the frame-time samples of the frames after the
/// save, oldest first), or `None` when the caller passes none.
///
/// A state's ring was measured on whichever CPU core saved it, and a film
/// is recorded on another. PCSX-Redux's interpreter charges a cycle for
/// every data access (`Memory::read32`'s `cycle += 1` for a data read, and
/// each write's), where the recompiler loads and stores a constant address
/// through a direct pointer with no charge (`recompileLoad`'s
/// `pointerRead` path in `DynaRec_aa64/instructions.cc`). The library's
/// states that a breakpoint script saved ran on the interpreter (Lua
/// breakpoints fire only there), and the walk films run on the recompiler
/// (`run_probe.sh --fast`). Played from `korb3_field_walk` with the same
/// script and pad, the interpreter (`--timing`) measures `436..438`
/// hblanks a frame where the recompiler measures `430..433`, and the
/// state's ring reads `438..447`: anchored on it, the film ran `7`
/// hblanks over its recording's level and crossed the `0x1FE` rung through
/// the record's BGM swap read where retail stays under. The film's own
/// opening frames are on its recording's clock.
fn film_opening_costs() -> Option<Vec<i32>> {
    let v: Vec<i32> = std::env::var("LEGAIA_RC_ANCHOR_FILM")
        .ok()?
        .split(',')
        .filter_map(|c| c.trim().parse().ok())
        .collect();
    (!v.is_empty()).then_some(v)
}

/// [`anchor_level`]'s rank over the film's opening frames
/// ([`film_opening_costs`]): the first [`ANCHOR_SAMPLES`] under the clamp.
fn film_anchor_level(costs: &[i32], score_notes: bool) -> Option<i32> {
    let mut v: Vec<i32> = costs
        .iter()
        .copied()
        .filter(|&c| c > 0 && c < 0x2BC)
        .take(ANCHOR_SAMPLES)
        .collect();
    if v.is_empty() {
        return None;
    }
    v.sort_unstable();
    let rank = if score_notes {
        ANCHOR_NOTES_RANK
    } else {
        v.len() / 2
    };
    Some(v[rank.min(v.len() - 1)])
}

/// How many of the ring's newest samples [`anchor_level`] reads.
const ANCHOR_SAMPLES: usize = 8;

/// The rank [`anchor_level`] takes, lowest first, when the model prices
/// the score's note-ons itself.
const ANCHOR_NOTES_RANK: usize = 1;

/// How late behind retail's hand-over the engine may still start the same
/// movie, in vsyncs.
const MOVIE_SLIP: usize = 120;

#[cfg(test)]
mod tests {
    #[test]
    fn a_late_hand_repeats_on_the_probes_period() {
        let mut hand = super::Pager {
            after: 3,
            late: 1,
            state: 1,
            stood: 0,
        };
        let pressed: Vec<usize> = (0..20)
            .filter(|_| hand.press(super::PARKED_PANEL))
            .collect();
        // The first press one call early, the next a whole period on.
        assert_eq!(pressed, [2, 3, 4, 5, 9, 10, 11, 12, 16, 17, 18, 19]);
    }

    #[test]
    fn a_recording_dates_its_movies_by_the_mode_word() {
        assert_eq!(super::movie_ends(&[3, 26, 26, 2, 2, 3, 26, 2]), [(4, 6)]);
        assert!(super::movie_ends(&[3, 3, 26, 26]).is_empty());
        // The length alone, and none for a movie the recording ends inside.
        assert_eq!(super::movie_spans(&[3, 26, 26, 2, 2, 3, 26]), [(2, 2)]);
    }

    #[test]
    fn a_recording_dates_its_frames_by_the_pacers_cursor() {
        // Two light frames at step 2, one that outlasts its step by a vsync,
        // and a heavy one at step 2; then the cursor stands (a load).
        let ring = [3, 3, 4, 4, 5, 5, 5, 5, 6, 6, 7, 7, 7];
        let cost = [90, 90, 90, 90, 90, 90, 90, 90, 600, 600, 300, 300, 300];
        let step = [2; 13];
        let got = super::recorded_frames(&ring, &cost, &step);
        let opens: Vec<usize> = (0..got.len())
            .filter(|&t| got[t].is_some_and(|s| s.opens && s.step == 2))
            .collect();
        assert_eq!(opens, [3, 5, 7, 10]);
        assert_eq!((got[2], got[12]), (None, None));
        assert!(got[4].is_some_and(|s| !s.opens && s.cost == Some(90)));
        assert!(super::recorded_frames(&[], &[], &[2, 2]).is_empty());
    }

    /// A film that opens on clamped samples takes its phase from its first
    /// measured one: work of three vsyncs at step `4` shows its samples a
    /// vsync before the next opening, and `543` hblanks shown on vsync `15`
    /// opened on `13` (`conc3_ceremony`'s opening: samples on `4`, `8` ..,
    /// openings on `5`, `9` ..).
    #[test]
    fn a_clamped_opening_is_dated_by_the_first_measured_frame() {
        let mut ring = [0u32; 18];
        let mut cost = [700u32; 18];
        let step = [4u32; 18];
        for (i, r) in ring.iter_mut().enumerate() {
            let vsync = i + 1;
            *r = [4, 8, 12, 15].iter().filter(|&&s| vsync >= s).count() as u32;
        }
        cost[14..].fill(543);
        let opens = |cost: &[u32]| -> Vec<usize> {
            let got = super::recorded_frames(&ring, cost, &step);
            (0..got.len())
                .filter(|&t| got[t].is_some_and(|s| s.opens))
                .collect()
        };
        assert_eq!(opens(&cost), [5, 9, 13]);
        // With nothing measured behind it the clamp dates the frame as
        // closely as it can.
        assert_eq!(opens(&[700; 18])[0], 6);
    }

    use super::*;

    /// The fog walk a state owes: none on an empty pool or a finished walk,
    /// the whole walk before the render pass reaches its fog stage, and the
    /// records past the live word's count when the table already holds
    /// sheets (`vell_fog_field`: `24` up, the word `14`).
    #[test]
    fn a_state_saved_inside_the_fog_walk_owes_the_records_past_the_count() {
        use legaia_engine_field::fog_particles::FogParticle;
        let mut r = RetailObs::from_ram(&vec![0u8; 0x20_0000], None);
        assert_eq!(pending_fog_walk(&r), PendingFogWalk::None);
        r.fog_live = (0..24u8)
            .map(|i| FogParticle {
                slot: 48 + i,
                age: 1000 + u16::from(i),
                rate: 10,
                alive: true,
                ..FogParticle::default()
            })
            .collect();
        r.fog_live_count = 24;
        r.frame_table = Some((990, 21));
        assert_eq!(pending_fog_walk(&r), PendingFogWalk::None);
        r.fog_live_count = 14;
        assert_eq!(pending_fog_walk(&r), PendingFogWalk::From(14));
        // The record in flight follows the counted survivors, walked.
        r.fog_in_flight = Some(48 + 14);
        assert_eq!(pending_fog_walk(&r), PendingFogWalk::From(15));
        r.fog_in_flight = None;
        r.frame_table = Some((990, 0));
        assert_eq!(pending_fog_walk(&r), PendingFogWalk::Whole);
        // A record behind the count still at age `0` was never walked.
        r.frame_table = Some((990, 21));
        r.fog_live[3].age = 0;
        assert_eq!(pending_fog_walk(&r), PendingFogWalk::Whole);
    }

    /// The first pass opens `step - phase` vsyncs on: `phase - 1` on the
    /// accumulators, a held first vsync on `0`, and a state saved on the
    /// return itself (`phase == step`) fires on the film's first vsync.
    #[test]
    fn a_longer_step_names_the_vsync_the_pacer_stored_it_on() {
        let steps = [2, 2, 3, 3, 2, 4];
        let on: Vec<usize> = (0..9)
            .filter(|&t| super::longer_step_on(&steps, t))
            .collect();
        assert_eq!(on, vec![3, 6]);
    }

    #[test]
    fn the_film_seats_the_frame_phase_of_the_state() {
        let mut w = legaia_engine_core::world::World::new();
        w.set_frame_step_floor(2);
        assert!(!seat_frame_phase(&mut w, 1));
        assert_eq!(w.clock.actor_vsync_accum, 0);
        assert!(!seat_frame_phase(&mut w, 2));
        assert_eq!(w.clock.actor_vsync_accum, 1);
        assert_eq!(w.ambient.clut_vsync_accum, 1);
        assert!(seat_frame_phase(&mut w, 0));
        assert_eq!(w.clock.actor_vsync_accum, 0);
        // A phase past the step is no frame of the pacer's: left alone.
        w.clock.actor_vsync_accum = 1;
        assert!(!seat_frame_phase(&mut w, 7));
        assert_eq!(w.clock.actor_vsync_accum, 1);
    }

    /// The anchor takes the median of the ring's newest eight samples
    /// under the clamp, not the newest alone.
    #[test]
    fn the_anchor_is_the_rings_recent_median() {
        let history = [
            473, 465, 474, 471, 478, 483, 473, 483, 474, 480, 479, 483, 485, 480, 486, 480,
        ];
        assert_eq!(super::anchor_level(&history, 13, 485, false), Some(483));
        let mut clamped = history;
        clamped[12] = 0x2BC;
        assert_eq!(super::anchor_level(&clamped, 13, 0x2BC, false), Some(480));
        assert_eq!(super::anchor_level(&[0x2BC; 16], 13, 721, true), None);
    }

    /// With the score's note-ons priced, the anchor is the ring's second
    /// lowest recent sample: `kor4_field_route_walk`'s `474`, near the `472`
    /// its frames settle at, where the median `483` counts the bursts twice.
    #[test]
    fn the_note_priced_anchor_is_a_low_sample() {
        let history = [
            473, 465, 474, 471, 478, 483, 473, 483, 474, 480, 479, 483, 485, 480, 486, 480,
        ];
        assert_eq!(super::anchor_level(&history, 13, 485, true), Some(474));
    }

    /// The film's opening frames rank as the ring's newest do: the first
    /// eight under the clamp, the second lowest under the note term.
    /// `korb3_p2_2`'s recording reads `430..438` before its walk-on where
    /// the state's ring reads `438..447`.
    #[test]
    fn the_film_anchor_ranks_the_opening_frames() {
        let korb3 = [437, 438, 437, 433, 430, 432, 431, 441, 430, 431];
        assert_eq!(super::film_anchor_level(&korb3, true), Some(431));
        assert_eq!(super::film_anchor_level(&korb3, false), Some(437));
        assert_eq!(super::film_anchor_level(&[0x2BC, 0], true), None);
    }
}
