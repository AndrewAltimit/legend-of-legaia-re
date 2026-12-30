//! The engine side of the minigame film
//! (`scripts/pcsx-redux/autorun_minigame_film.lua`,
//! `scripts/ci/minigame-film.py`): take the seeded state's warp, stand the
//! session on the capture's own phase, then hold a pad schedule and write the
//! session's words one row a tick, under the names the retail side reads its
//! RAM words by. A minigame's rules, its clocks and its camera can then be
//! compared with retail game frame by game frame where the corpus compares
//! one still.
//!
//! `LEGAIA_RC_MINIGAME_FILM_OUT` names the CSV, `LEGAIA_RC_MINIGAME_FILM` the
//! pad schedule (`A-B:BTN` spans, ticks from the aligned tick) and
//! `LEGAIA_RC_MINIGAME_FILM_TICKS` its length. Row `vsync = 1` is the tick the
//! session stands where the capture's first vsync does.

use super::minigame_run::RetailMinigame;
use super::*;
use legaia_engine_mode::minigame_entry::MinigameSubId;
use std::io::Write;

/// A pad schedule and where the trace goes.
#[derive(Clone)]
pub(super) struct MinigameFilm {
    spans: Vec<(u64, u64, u16)>,
    /// `LEGAIA_SEAT_MINIGAME_FIELD_PAD=<A-B:BTN,..>`: the schedule as the
    /// recorder held it, for the field behind the minigame ([`Self::pad_for`]).
    field_spans: Vec<(u64, u64, u16)>,
    /// The schedule's button names, span for span (the image child's
    /// `--pad-script` takes names).
    names: Vec<String>,
    pub(super) ticks: u64,
    pub(super) out: std::path::PathBuf,
    /// `LEGAIA_RC_MINIGAME_FILM_SHOTS`: `retail vsync:engine row` pairs
    /// whose pictures are scored ([`Self::shoot`]).
    shots: Vec<(u64, u64)>,
    /// `LEGAIA_SEAT_POND_FRAMES=<film csv>`: retail's own pad word, frame
    /// counter and frame step, vsync by vsync ([`Self::seat_pond`]).
    pond: [Vec<u32>; 5],
    /// `LEGAIA_SEAT_MINIGAME_FIELD_STEPS=<passes.csv>@<vsyncs>`: the frames
    /// of the field behind the minigame ([`Self::field_frame`]).
    field_frames: Vec<(u64, u8)>,
    /// `LEGAIA_SEAT_BAKA_FRAMES=<film csv>`: the same for the cabinet
    /// ([`Self::seat_baka`]).
    baka: [Vec<u32>; 5],
}

/// The field frames of a picture recording's `passes.csv`, each as its age in
/// vsyncs from the field's first frame and its step. The recorder's first
/// mode-`3` pass opens as that first frame ends, so its length comes with the
/// path (`<path>@<vsyncs>`).
fn field_frames(spec: &str) -> Option<Vec<(u64, u8)>> {
    let (path, first) = spec.rsplit_once('@')?;
    let first: u64 = first.parse().ok()?;
    let text = std::fs::read_to_string(path).ok()?;
    let mut lines = text.lines();
    let head: Vec<&str> = lines.next()?.split(',').collect();
    let [vsync, mode, step] = ["vsync", "mode", "step"].map(|c| head.iter().position(|h| *h == c));
    let (vsync, mode, step) = (vsync?, mode?, step?);
    let rows: Vec<(u64, u8)> = lines
        .map(|l| l.split(',').collect::<Vec<_>>())
        .filter(|r| r.get(mode) == Some(&"3"))
        .filter_map(|r| Some((r.get(vsync)?.parse().ok()?, r.get(step)?.parse().ok()?)))
        .collect();
    let from = rows.first()?.0;
    Some(rows.iter().map(|&(v, s)| (v - from + first, s)).collect())
}

/// Child ticks from the tick that made a film row to the frame that shows
/// it.
const SHOT_DISPLAY_LAG: i64 = -2;

/// A retail probe's kept frame (`autorun_minigame_film.lua`'s
/// `shot_<vsync>.raw`, 16-bit at the display's own width) as a compared
/// frame; a 640-wide one is box-filtered a pixel pair each, as a 640-wide
/// state's is.
fn retail_shot(raw: &Path) -> Option<crate::retail_compare_image::Frame> {
    let meta = std::fs::read_to_string(raw.with_extension("raw.meta")).ok()?;
    let field = |k: &str| -> Option<u32> {
        meta.lines()
            .find_map(|l| l.strip_prefix(k)?.strip_prefix('=')?.trim().parse().ok())
    };
    let (w, h) = (field("width")?, field("height")?);
    if field("bpp")? != 16 || w > 1024 || h > 512 {
        return None;
    }
    let data = std::fs::read(raw).ok()?;
    let mut vram = vec![0u8; 1024 * 512 * 2];
    for y in 0..h as usize {
        let row = data.get(y * w as usize * 2..(y + 1) * w as usize * 2)?;
        vram[y * 2048..y * 2048 + row.len()].copy_from_slice(row);
    }
    crate::retail_compare_image::Frame::from_vram_display_hires(&vram, (0, 0, w, h))
}

/// The engine pad word's bit of a schedule's button name.
fn button(name: &str) -> Option<u16> {
    Some(match name.to_ascii_uppercase().as_str() {
        "UP" => 0x0010,
        "RIGHT" => 0x0020,
        "DOWN" => 0x0040,
        "LEFT" => 0x0080,
        "TRIANGLE" => 0x1000,
        "CIRCLE" => 0x2000,
        "CROSS" => 0x4000,
        "SQUARE" => 0x8000,
        "START" => 0x0008,
        _ => return None,
    })
}

/// The buttons `spans` holds on `t`.
fn held(spans: &[(u64, u64, u16)], t: u64) -> u16 {
    spans
        .iter()
        .filter(|&&(a, b, _)| (a..b).contains(&t))
        .fold(0, |p, s| p | s.2)
}

impl MinigameFilm {
    pub(super) fn from_env() -> Option<Self> {
        let out = std::env::var_os("LEGAIA_RC_MINIGAME_FILM_OUT")?.into();
        let script = std::env::var("LEGAIA_RC_MINIGAME_FILM").unwrap_or_default();
        let (spans, names) = script
            .split(',')
            .filter_map(|item| {
                let (range, name) = item.trim().split_once(':')?;
                let (a, b) = range.split_once('-')?;
                Some((
                    (a.parse().ok()?, b.parse().ok()?, button(name)?),
                    // `PadButton::from_name`'s spelling: `Square`.
                    {
                        let n = name.trim().to_ascii_lowercase();
                        let mut c = n.chars();
                        c.next().map_or(String::new(), |f| {
                            f.to_ascii_uppercase().to_string() + c.as_str()
                        })
                    },
                ))
            })
            .unzip();
        let field_spans = std::env::var("LEGAIA_SEAT_MINIGAME_FIELD_PAD")
            .unwrap_or_default()
            .split(',')
            .filter_map(|item| {
                let (range, name) = item.trim().split_once(':')?;
                let (a, b) = range.split_once('-')?;
                Some((a.parse().ok()?, b.parse().ok()?, button(name.trim())?))
            })
            .collect();
        let field_frames = std::env::var("LEGAIA_SEAT_MINIGAME_FIELD_STEPS")
            .ok()
            .and_then(|v| field_frames(&v))
            .unwrap_or_default();
        let shots = std::env::var("LEGAIA_RC_MINIGAME_FILM_SHOTS")
            .unwrap_or_default()
            .split(',')
            .filter_map(|p| {
                let (v, r) = p.trim().split_once(':')?;
                Some((v.parse().ok()?, r.parse().ok()?))
            })
            .collect();
        let ticks = std::env::var("LEGAIA_RC_MINIGAME_FILM_TICKS")
            .ok()
            .and_then(|t| t.parse().ok())
            .unwrap_or(600);
        Some(Self {
            spans,
            field_spans,
            field_frames,
            names,
            ticks,
            out,
            shots,
            pond: ["held", "gframe", "dt", "rng", "repcd"]
                .map(|c| super::walk_film::retail_column("LEGAIA_SEAT_POND_FRAMES", c, 10)),
            baka: ["held", "edge", "gframe", "dt", "intro"]
                .map(|c| super::walk_film::retail_column("LEGAIA_SEAT_BAKA_FRAMES", c, 10)),
        })
    }

    /// The film's picture channel: each shot's engine frame through a
    /// `play-window` child run the way the film's session was (the warp, the
    /// seat at the aligned tick, the pad schedule), scored against the frame
    /// the retail probe kept on that vsync (`shot_<vsync>.raw` beside the
    /// retail film). Writes `film-images.tsv` and a `retail | engine | diff`
    /// PNG a shot beside the film. The slot machine's film only: its seat is
    /// the one the child takes (`LEGAIA_DIAG_SLOT_SEAT`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn shoot(
        &self,
        exe: &Path,
        extracted: &Path,
        departure: &str,
        mg: &RetailMinigame,
        reached: u64,
        warp_tick: u64,
        rand_seed: Option<u32>,
        save: &legaia_save::SaveFile,
    ) -> Result<()> {
        use crate::retail_compare_image as img;
        if self.shots.is_empty() {
            return Ok(());
        }
        anyhow::ensure!(
            mg.minigame_id() == Some(MinigameSubId::SlotMachine),
            "the film's picture channel seats the slot machine only"
        );
        let dir = self.out.parent().context("film out has no directory")?;
        // The child's tick whose step makes the film's row 2: the tick after
        // the one its session reached the capture's phase on.
        let env = |k: &str, d: u64| -> u64 {
            std::env::var(k)
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(d)
        };
        // `LEGAIA_RC_MINIGAME_FILM_SEAT_TICK` / `_SHOT_LAG`: the two
        // offsets, to read a seat off a sweep.
        let seat_tick = warp_tick + reached + env("LEGAIA_RC_MINIGAME_FILM_SEAT_TICK", 2);
        let lag = std::env::var("LEGAIA_RC_MINIGAME_FILM_SHOT_LAG")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(SHOT_DISPLAY_LAG);
        let child_tick = |row: u64| seat_tick + row.saturating_sub(2);
        let pad = self
            .spans
            .iter()
            .zip(&self.names)
            .filter(|((a, b, _), _)| b > a)
            .map(|((a, b, _), name)| format!("{}-{}:{name}", child_tick(*a), child_tick(*b - 1)))
            .collect::<Vec<_>>()
            .join(",");
        let seats = [(
            "LEGAIA_DIAG_SLOT_SEAT",
            format!(
                "{seat_tick},{},{},{}",
                mg.slot_lcg,
                mg.slot_anim,
                rand_seed.unwrap_or(0)
            ),
        )];
        let mut tsv = String::from("retail_vsync\tengine_row\twithin\tmae\n");
        let mut sum = 0.0;
        for &(vsync, row) in &self.shots {
            let stem = dir.join(format!("shot_{vsync:05}.raw"));
            let Some(retail) = retail_shot(&stem) else {
                tsv.push_str(&format!("{vsync}\t{row}\t-\t-\n"));
                continue;
            };
            let mut extra = vec!["--key-script".to_string(), format!("{warp_tick}:Ctrl+O")];
            if !pad.is_empty() {
                extra.extend(["--pad-script".to_string(), pad.clone()]);
            }
            // The displayed frame stands a tick behind the words.
            let engine = img::engine_frame_with(
                exe,
                extracted,
                departure,
                None,
                &extra,
                &seats,
                child_tick(row).saturating_add_signed(lag),
                Some(dir),
                &format!("film_{vsync:05}"),
                img::FrameEntry::Resume(save),
            )?;
            let score = img::score(&retail, &engine);
            let _ = img::write_side_by_side(
                &dir.join(format!("film_{vsync:05}.png")),
                &retail,
                &engine,
            );
            sum += score.within;
            tsv.push_str(&format!(
                "{vsync}\t{row}\t{:.4}\t{:.2}\n",
                score.within, score.mae
            ));
        }
        std::fs::write(dir.join("film-images.tsv"), tsv)?;
        eprintln!(
            "minigame film: {} shots, mean within {:.4}",
            self.shots.len(),
            sum / self.shots.len() as f64
        );
        Ok(())
    }

    /// The frame a vsync `age` into the field behind the minigame falls in,
    /// as the recording ran it. The pictures are judged apart from the
    /// pacing, as a walk film's are. `None` past the recording, and with
    /// none given.
    pub(super) fn field_frame(&self, age: u64) -> Option<legaia_engine_core::world::SeatedFrame> {
        let i = self.field_frames.partition_point(|&(a, _)| a < age);
        let &(at, step) = self.field_frames.get(i)?;
        Some(legaia_engine_core::world::SeatedFrame {
            opens: at == age,
            step,
            cost: None,
        })
    }

    /// Run tick `t`'s pond on retail's frame: it opens on the vsync retail's
    /// frame counter moved, on retail's step, under the pad word that frame
    /// read. The frame-cost model and the closed-loop pad are the state
    /// film's to judge; a picture film compares frame for frame.
    pub(super) fn seat_pond(
        &self,
        session: &mut NativeSession,
        mg: &RetailMinigame,
        t: u64,
    ) -> Option<u16> {
        let [held, gframe, dt, rng, repcd] = &self.pond;
        let i = usize::try_from(t).ok()?.checked_sub(1)?;
        let now = *gframe.get(i)?;
        // The seat's own idle frame opens on the first vsync: it frames the
        // shore, and draws a word the recording's next row takes back.
        let opens = i == 0 || gframe[i - 1] != now;
        let games = &mut session.host.world.minigames;
        let pond = games.fishing.as_mut()?;
        if i == 1 {
            if let Some(&word) = rng.get(i) {
                pond.seat_rng(word);
            }
            // The pad pump's repeat clock, before this vsync's frame takes
            // its step.
            if let Some(&left) = repcd.get(i - usize::from(opens)) {
                pond.seat_repeat_countdown(left as i32);
            }
            if let Some(clock) = &mg.fishing_clock {
                let venue = &mut games.fishing_venue;
                venue.seat_swell_clock(clock.swell);
                venue.party_seat = Some(clock.party);
                venue.seat_ripples(clock.dwell, &clock.ripples);
            }
        }
        pond.seat_frame(opens.then(|| dt.get(i + 1).or(dt.get(i)).map_or(2, |&s| s as u8)));
        Some((*held.get(i)? as u16).swap_bytes())
    }

    /// [`Self::seat_pond`] for the Baka Fighter cabinet.
    pub(super) fn seat_baka(
        &self,
        session: &mut NativeSession,
        mg: &RetailMinigame,
        t: u64,
    ) -> Option<u16> {
        let [held, edge, gframe, dt, intro] = &self.baka;
        let i = usize::try_from(t).ok()?.checked_sub(1)?;
        let now = *gframe.get(i)?;
        let fight = session.host.world.minigames.baka_fighter.as_mut()?;
        if i == 0 {
            // The state's own RAM is the vsync before the first row.
            for _ in 0..4 {
                if fight.cabinet().state() != 1 || fight.cabinet().intro_clock() >= intro[0] as i32
                {
                    break;
                }
                fight.frame_on_step(0, 0, 0, 1);
            }
            // The word is the state's, and the frames above ran past it.
            let ran = fight.cabinet().intro_clock() - mg.baka_intro;
            fight.seat_blink(mg.baka_blink + ran);
        }
        let opens = i == 0 || gframe[i - 1] != now;
        let span = gframe[i..].iter().take_while(|&&g| g == now).count();
        fight.seat_frame(
            opens.then(|| legaia_engine_minigames::baka_fighter::SeatedFrame {
                // The driver stores the step on the vsync behind the counter.
                step: dt.get(i + 1).or(dt.get(i)).map_or(1, |&s| s as i32),
                span: span as i32,
                held: held[i] as u16,
                edge: edge[i] as u16,
            }),
        );
        Some((held[i] as u16).swap_bytes())
    }

    pub(super) fn pad_at(&self, t: u64) -> u16 {
        held(&self.spans, t)
    }

    /// The pad of film tick `t`. A minigame's tick holds the row it writes,
    /// `t + 1`, moved by the driver's `--shift`. The field a contest goes back
    /// to runs on its own frames, whose pad build is modelled
    /// (`World::retail_frame_pad`): it takes the recorder's schedule on the
    /// tick itself, as a walk film does. On the minigame's row a press that
    /// falls on a frame's first vsync is read a frame early there.
    pub(super) fn pad_for(&self, world: &legaia_engine_core::world::World, t: u64) -> u16 {
        if world.mode == legaia_engine_mode::mode::SceneMode::Field && !self.field_spans.is_empty()
        {
            return held(&self.field_spans, t);
        }
        self.pad_at(t + 1)
    }

    /// `LEGAIA_RC_MINIGAME_FILM_AUDIO=1`: the film's session carries the
    /// hosts' director behind a detached output ([`FilmSound`]).
    pub(super) fn listens() -> bool {
        std::env::var_os("LEGAIA_RC_MINIGAME_FILM_AUDIO").is_some()
    }

    /// Stand the minigame's own streams on the capture's words.
    pub(super) fn stand(
        &self,
        session: &mut NativeSession,
        mg: &RetailMinigame,
        rand_seed: Option<u32>,
    ) {
        let Some(sub) = mg.minigame_id() else {
            return;
        };
        // Harness seat: the pond and the cabinet draw every roll off their
        // own streams, which stand on the capture's `rand()` word at the
        // aligned tick.
        // Harness seat: the slot machine's LCG draws once a frame from the
        // init on, so it stands on the capture's word, and the entry fade the
        // capture is long past is run out.
        if let Some(s) = session.host.world.minigames.slot_machine.as_mut() {
            s.seat_lcg(mg.slot_lcg, mg.slot_anim);
            s.skip_entry_fade();
        }
        // The same for the entry fade of the scene under the minigame; a
        // contest already settled is back in that scene, under the return's.
        if mg.dome_end.is_none() {
            session.host.world.lead_screen_fades(0xFF);
        }
        if let Some(seed) = rand_seed {
            let m = &mut session.host.world.minigames;
            match sub {
                MinigameSubId::Fishing => {
                    if let Some(p) = m.fishing.as_mut() {
                        p.seat_rng(seed);
                    }
                }
                MinigameSubId::BakaFighter => {
                    if let Some(f) = m.baka_fighter.as_mut() {
                        f.seat_rng(seed);
                    }
                }
                MinigameSubId::SlotMachine => {
                    if let Some(s) = m.slot_machine.as_mut() {
                        s.seat_rand(seed);
                    }
                }
                // The dance draws off the world's stream (the rivals' feed,
                // the good-step sting's variant), and so does the hall the
                // contest hub returns to: its placements' clip phases are
                // drawn as it spawns them.
                MinigameSubId::Dance | MinigameSubId::MuscleDome => {
                    session.host.world.rng_state = seed
                }
                _ => {}
            }
        }
    }

    /// Film the session from the tick it stands where the capture's first
    /// vsync does. The dance's venue step (`step_dance_tail`) runs after each
    /// tick, as both play hosts run it.
    pub(super) fn run(
        &self,
        session: &mut NativeSession,
        mg: &RetailMinigame,
        aligned_tick: u64,
        rand_seed: Option<u32>,
    ) -> Result<()> {
        let sub = mg.minigame_id().context("sub-id names no overlay")?;
        self.stand(session, mg, rand_seed);
        let mut f = std::io::BufWriter::new(std::fs::File::create(&self.out)?);
        writeln!(
            f,
            "vsync,aligned_at,{},cues,voices,clips,keyed,silent,word,play,vol,mv",
            columns(sub).join(",")
        )?;
        let mut sound = FilmSound::new(session);
        let row = |session: &NativeSession| values(sub, &session.host.world);
        // The cues up to the aligned tick are the entry's, not the film's.
        session.host.world.open_sfx_ring_tap();
        let _ = (cues(session), voices(session));
        writeln!(
            f,
            "1,{aligned_tick},{},-,-,-,-,-,-1,-1,-1,0",
            row(session)
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(",")
        )?;
        if let Some(path) = std::env::var_os("LEGAIA_RC_MINIGAME_FILM_REPLAY") {
            return replay_pond(session, sub, &path, aligned_tick, &mut f);
        }
        let mut policy = PolicyPad::from_env();
        for t in 1..self.ticks {
            // The tick that writes row `t + 1` holds that row's pad, as
            // retail's row `v` is the vsync the probe held the pad on.
            let mut pad = self.pad_for(&session.host.world, t);
            pad |= policy.answer(&session.host.world);
            session.host.world.input.set_pad(pad);
            session.tick()?;
            let _ = session.step_dance_tail();
            let (cue_ids, ring) = cue_ids(session);
            let heard = sound.step(session, &cue_ids[ring..]);
            writeln!(
                f,
                "{},{aligned_tick},{},{},{},{heard}",
                t + 1,
                row(session)
                    .iter()
                    .map(i64::to_string)
                    .collect::<Vec<_>>()
                    .join(","),
                join(&cue_ids),
                voices(session)
            )?;
        }
        Ok(())
    }
}

/// The film's closed-loop pad (`LEGAIA_RC_MINIGAME_FILM_POLICY`):
/// `fishing_catch` or `fishing_snap`, Cross on the pond's own words by the
/// rule the retail probe's policy runs on retail's, so both sides fight to a
/// catch on their own clocks.
#[derive(Default)]
pub(super) struct PolicyPad {
    policy: Option<FishingCatchPolicy>,
    line: std::collections::VecDeque<bool>,
}

impl PolicyPad {
    /// A pad the probe raises at the end of one vsync reaches retail's game
    /// two frame-driver pumps after it is raised (the slot film's
    /// `--shift 2`); the engine's reaches its next tick, so the policy's
    /// answer waits one tick here.
    const LAG: usize = 1;

    pub(super) fn from_env() -> Self {
        let snap = match std::env::var("LEGAIA_RC_MINIGAME_FILM_POLICY").as_deref() {
            Ok("fishing_catch") => false,
            Ok("fishing_snap") => true,
            _ => return Self::default(),
        };
        Self {
            policy: Some(FishingCatchPolicy {
                snap,
                ..Default::default()
            }),
            line: Default::default(),
        }
    }

    /// The buttons the next tick runs under: Cross, or none.
    pub(super) fn answer(&mut self, w: &legaia_engine_core::world::World) -> u16 {
        let Some(p) = self.policy.as_mut() else {
            return 0;
        };
        self.line.push_back(p.cross(w));
        let cross = self.line.len() > Self::LAG && self.line.pop_front() == Some(true);
        if cross { 0x4000 } else { 0 }
    }
}

/// The retail probe's `fishing_catch` policy
/// (`autorun_minigame_film.lua`) on the engine's pond: tap Cross on the
/// shore, lock the meter at power `0xF00`, pump the cadence `25` held / `40`
/// idle until a fish is on, then hold it under tension `0xB00` and release it
/// to `0x700`; nothing once the catch is up.
#[derive(Default)]
struct FishingCatchPolicy {
    tap: u32,
    pump: u32,
    cross: bool,
    caught: bool,
    /// `fishing_snap`: hold Cross once a fish is on.
    snap: bool,
}

impl FishingCatchPolicy {
    fn cross(&mut self, w: &legaia_engine_core::world::World) -> bool {
        use legaia_engine_fishing::fishing::PondPhase as P;
        let Some(p) = w.minigames.fishing.as_ref() else {
            return false;
        };
        let phase = p.phase();
        self.caught |= matches!(phase, P::Landed);
        self.cross = if self.caught {
            false
        } else {
            match phase {
                // The probe taps on state `0xC` alone.
                P::Idle if p.shore_fade_level().is_some() => false,
                P::Idle => {
                    self.tap = (self.tap + 1) % 40;
                    self.tap < 4
                }
                P::Power => p.cast_power() >= 0xF00 && !self.cross,
                P::Hooked if self.snap => true,
                P::Hooked => {
                    if self.cross && p.tension() >= 0xB00 {
                        false
                    } else if !self.cross && p.tension() < 0x700 {
                        true
                    } else {
                        self.cross
                    }
                }
                P::Waiting => {
                    self.pump = (self.pump + 1) % 65;
                    self.pump < 25
                }
                _ => false,
            }
        };
        self.cross
    }
}

/// The cues the session stored since the last call, `;`-joined ids (`-`
/// none): the engine half of the film's `cues` column, a cue being an id
/// that newly fills a slot of retail's ring `0x8007B6D8`. A minigame's cues
/// leave the world three ways, and both play hosts drain all three every
/// frame: the ring's ops (the slot machine, the dance's play loop, the hub),
/// the minigame cue queue (`World::drain_minigame_sfx_cues`: the fishing hub
/// and exchange, the count-in) and the duel's own (`BakaFight::take_cues`).
fn cues(session: &mut NativeSession) -> String {
    join(&cue_ids(session).0)
}

/// A sound column's cell: the values `;`-joined, `-` for none.
fn join<T: ToString>(v: &[T]) -> String {
    if v.is_empty() {
        "-".to_string()
    } else {
        v.iter().map(T::to_string).collect::<Vec<_>>().join(";")
    }
}

/// The ids behind [`cues`], and how many of them came off the ring: the
/// session's tick routed those to its director already, the rest are the
/// hosts' own per-frame drains.
fn cue_ids(session: &mut NativeSession) -> (Vec<i64>, usize) {
    use legaia_engine_system::sound_state::SfxRingOp as O;
    let w = &mut session.host.world;
    // The session drains the ring for its director inside the tick; the tap
    // keeps what it drained, and what is still queued goes through it too.
    let _ = w.take_sfx_ring_ops();
    let mut ids: Vec<i64> = w
        .take_sfx_ring_tap()
        .into_iter()
        .filter_map(|op| match op {
            O::Push(id) | O::ReplaceLast(id) | O::WriteSlot(_, id) => Some(i64::from(id)),
            O::PushUnlessSustained { id, .. } | O::ArmSlot(_, id, _) => Some(i64::from(id)),
            _ => None,
        })
        .collect();
    let ring = ids.len();
    ids.extend(w.drain_minigame_sfx_cues().into_iter().map(i64::from));
    if let Some(f) = w.minigames.baka_fighter.as_mut() {
        ids.extend(f.take_cues().into_iter().map(i64::from));
    }
    (ids, ring)
}

/// What the hosts' director does with a minigame's sound, one row a tick: the
/// `clips`, `keyed`, `silent` and music columns of a film run with
/// `LEGAIA_RC_MINIGAME_FILM_AUDIO=1` (`-` without a director).
///
/// * `clips`: the CD-XA requests the director received
///   (`<slot>:<channel>:<dur>`, a stop as `stop`): retail's side is every call
///   of the clip starter `FUN_8003D53C`.
/// * `keyed`: the cue ids that started a voice.
/// * `silent`: ring cues that came due and started none, by count.
/// * `word`, `play`, `vol`, `mv`: the track word, whether the field source's
///   sequence plays, the sounding sequence's volume, and the score's sounding
///   voices. The director has one sequence for retail's two sources, so a
///   minigame's own track, on `0x8007056C`, reads as no field-source play.
struct FilmSound {
    commands: u64,
    silent: u64,
    /// Each voice's key-on count at the last row (`audio_sweep::film_frame`).
    keys: Vec<u32>,
    /// The minigame's own track while the director still sounds it: through
    /// the session, and through its fade under the load behind it.
    own_track: Option<u16>,
}

impl FilmSound {
    fn new(session: &NativeSession) -> Self {
        let d = session.bgm.as_ref();
        Self {
            commands: d.map_or(0, |d| d.commands().count()),
            silent: d.map_or(0, |d| d.silent_ring().count()),
            keys: Vec::new(),
            own_track: None,
        }
    }

    /// Run the tick's audio frame as both play hosts do, on the cues the
    /// film's own drain took off the minigame queues.
    fn step(&mut self, session: &mut NativeSession, drained: &[i64]) -> String {
        use legaia_engine_session::audio_director::AudioCommand as C;
        let Some(bgm) = session.bgm.as_mut() else {
            return "-,-,-,-1,-1,-1,0".to_string();
        };
        for &id in drained {
            bgm.enqueue_sfx(id as u16, 0, 0, 0);
        }
        session.sound_baka_announcer();
        session.sound_muscle_hub();
        let heard = crate::audio_sweep::film_frame(session, false, &mut self.keys, None);
        let Some(d) = session.bgm.as_ref() else {
            return "-,-,-,-1,-1,-1,0".to_string();
        };
        let new = (d.commands().count() - self.commands) as usize;
        self.commands = d.commands().count();
        let held = d.commands().recent().count();
        let clips: Vec<String> = d
            .commands()
            .recent()
            .skip(held.saturating_sub(new))
            .filter_map(|c| match *c {
                C::XaClip(slot, ch, dur) => Some(format!("{slot}:{ch}:{dur}")),
                C::XaStop => Some("stop".to_string()),
                _ => None,
            })
            .collect();
        let silent = d.silent_ring().count() - self.silent;
        self.silent = d.silent_ring().count();
        let heard = heard.unwrap_or_default();
        if session.host.world.minigame_owns_bgm() {
            self.own_track = d.last_started;
        } else if !heard.playing || d.last_started != self.own_track {
            self.own_track = None;
        }
        format!(
            "{},{},{},{},{},{},{}",
            join(&clips),
            join(&heard.fired),
            if silent == 0 {
                "-".to_string()
            } else {
                silent.to_string()
            },
            session.host.bgm_track_word.map_or(-1, i32::from),
            u8::from(heard.playing && self.own_track.is_none()),
            heard.vol,
            heard.bgm_mask
        )
    }
}

/// The voices the session keyed or stopped directly since the last call,
/// `;`-joined (`-` none): the engine half of the film's `voices` column.
/// `k<voice>:<vab>:<program>:<tone>:<note>` is a key through the explicit
/// voice-attr door (retail's `FUN_80065034`: the slot machine's reel motor,
/// the dance's good-step sting, the reel's whirr), `s<voice>` a release
/// (`FUN_800653C8`). The session drains both queues inside its tick; the tap
/// keeps what it drained.
fn voices(session: &mut NativeSession) -> String {
    let w = &mut session.host.world;
    let _ = (w.take_sfx_voice_stops(), w.take_sfx_voice_keys());
    let v: Vec<String> = w
        .take_sfx_voice_tap()
        .into_iter()
        .map(|op| match op {
            Ok(k) => {
                let (vab, program, tone) = k.vab_program_tone;
                format!("k{}:{vab}:{program}:{tone}:{}", k.voice, k.note_and_fine.0)
            }
            Err(voice) => format!("s{voice}"),
        })
        .collect();
    if v.is_empty() {
        "-".to_string()
    } else {
        v.join(";")
    }
}

/// The columns a minigame's film writes, named as the retail side's words.
pub(super) fn columns(sub: MinigameSubId) -> Vec<&'static str> {
    match sub {
        MinigameSubId::Dance => vec![
            "state", "counter", "go", "lead", "phase", "song", "score0", "score1", "score2",
            "gauge0", "gauge1", "gauge2", "tri0", "tri1", "tri2", "chain0", "chain1", "chain2",
            "latch0", "latcht0", "miss0", "banked1", "banked2", "camkey", "camtimer", "pitch",
            "yaw", "roll", "eye_x", "eye_y", "eye_z", "beam1", "beam2", "rng",
        ],
        MinigameSubId::MuscleDome => vec![
            "arm",
            "backdrop",
            "intro",
            "card",
            "scale",
            "hold",
            "card_hold",
            "emode",
        ],
        MinigameSubId::Fishing => vec![
            "state", "power", "record", "height", "band", "bandcd", "tension", "casts", "rng",
            "lx", "lz", "species", "strength", "pull", "sway", "points", "edt", "ran", "cost",
        ],
        MinigameSubId::BakaFighter => vec![
            "state", "scene", "stimer", "intro", "round", "mphase", "hp0", "hp1", "wins0", "wins1",
            "type0", "type1", "combo0", "combo1", "rng", "dt", "cost",
        ],
        MinigameSubId::SlotMachine => vec![
            "state", "balance", "net", "mode", "bonus", "pos0", "pos1", "pos2", "payout", "line",
            "lcg", "rng", "antic",
        ],
        _ => vec!["mode"],
    }
}

/// The session's words in [`columns`]' order; `-1` for a word the session
/// does not hold this tick.
pub(super) fn values(sub: MinigameSubId, w: &legaia_engine_core::world::World) -> Vec<i64> {
    match sub {
        MinigameSubId::Dance => dance_values(w),
        MinigameSubId::MuscleDome => hub_values(w),
        MinigameSubId::Fishing => fishing_values(w),
        MinigameSubId::BakaFighter => baka_values(w),
        MinigameSubId::SlotMachine => slot_values(w),
        _ => vec![w.mode as i64],
    }
}

fn dance_values(w: &legaia_engine_core::world::World) -> Vec<i64> {
    use legaia_engine_minigames::dance::CountInStage as S;
    let m = &w.minigames;
    let n = columns(MinigameSubId::Dance).len();
    let Some(g) = m.dance.as_ref().filter(|_| w.mode == SceneMode::Dance) else {
        return vec![-1; n];
    };
    let ci = m.dance_countin.as_ref();
    let state = match ci.map(|c| c.stage()) {
        Some(S::Parked) => 2,
        Some(S::Ready) => 3,
        Some(S::GoIn) => 4,
        Some(S::GoOut) => 5,
        Some(S::Done) => 6,
        Some(S::LeadIn) => 7,
        None if g.finished() => 20,
        // HARNESS: state `0xB`'s arm spawns the countdown and stores `0xC` on
        // the same frame (`0x801CFD5C..0x801CFDB8`); the wipe adds from the
        // next run on. So a spawned countdown is state `0xC` already, wipe
        // `0` or not.
        None if g.finish_wipe().is_some() => 12,
        None if g.in_finale() => 11,
        // The lead-in's last run left the count at one; the beat clock's
        // first frame is the one that takes it to zero and enters state 10.
        None if g.song_timer() == 0 && g.beat_index() == 0 && g.intra_beat_phase() == 0 => 7,
        None => 10,
    };
    let go = ci
        .and_then(|c| c.view().go)
        .map(|b| i64::from(b / 2))
        .or(g.finish_wipe().map(i64::from))
        .unwrap_or(0);
    let mut v = vec![
        state,
        ci.map_or(-1, |c| i64::from(c.frame())),
        go,
        ci.map_or(i64::from(state == 7), |c| i64::from(c.lead())),
        i64::from(g.beat_index() * 0x119 + g.intra_beat_phase()),
        i64::from(g.song_timer()),
    ];
    let dancer = |i: usize, f: &dyn Fn(usize) -> i64| {
        if i < g.dancer_count() { f(i) } else { -1 }
    };
    for i in 0..3 {
        v.push(dancer(i, &|i| i64::from(g.dancer_score(i))));
    }
    for i in 0..3 {
        v.push(dancer(i, &|i| i64::from(g.dancer_gauge(i))));
    }
    for i in 0..3 {
        v.push(dancer(i, &|i| i64::from(g.dancer_triangles(i))));
    }
    for i in 0..3 {
        v.push(dancer(i, &|i| i64::from(g.dancer_probe(i).cursor)));
    }
    v.push(dancer(0, &|i| i64::from(g.dancer_probe(i).latch)));
    v.push(dancer(0, &|i| i64::from(g.dancer_probe(i).latch_timer)));
    v.push(dancer(0, &|i| i64::from(g.dancer_probe(i).misses)));
    for i in 1..3 {
        v.push(dancer(i, &|i| i64::from(g.dancer_probe(i).tri_meter)));
    }
    let (key, timer) = g.camera_track().map_or((-1, -1), |c| c.counters());
    v.push(i64::from(key));
    v.push(i64::from(timer));
    match g.camera_pose() {
        Some(p) => {
            v.extend(p.angles.iter().map(|&a| i64::from(a)));
            v.extend(p.eye.iter().map(|&e| i64::from(e)));
        }
        None => v.extend([-1; 6]),
    }
    // The lamp beams' clip cursors (`HallProps`, clips 1 and 2).
    for clip in [1, 2] {
        v.push(
            g.hall_props()
                .clip(clip)
                .map_or(-1, |c| i64::from(c.cursor)),
        );
    }
    v.push(i64::from(w.rng_state));
    v
}

fn hub_values(w: &legaia_engine_core::world::World) -> Vec<i64> {
    use legaia_engine_minigames::muscle_ringside::FirstVisitArm as A;
    // The engine's own scene mode, for the hand-over to the fight (no
    // retail column: retail's mode word is `0x19` / `0x14` / `0x15`).
    let emode = w.mode as i64;
    if let Some(h) = w.minigames.muscle_hub.reentry.as_ref() {
        use legaia_engine_minigames::muscle_ringside::ReentryArm as R;
        let arm = match h.arm() {
            R::HeadingIn => 0xA,
            R::Roll => 0xB,
            R::HeadingOut => 0xC,
            R::Return => 0x14,
            R::RoundIn => 0x15,
            R::RoundOut => 0x16,
            R::Done => 0x17,
        };
        let [backdrop, card, card_hold] = h.words().map(i64::from);
        return vec![arm, backdrop, 0, card, 0, 0, card_hold, emode];
    }
    let Some(h) = w.minigames.muscle_hub.first_visit.as_ref() else {
        let mut v = vec![-1; columns(MinigameSubId::MuscleDome).len() - 1];
        v.push(emode);
        return v;
    };
    let arm = match h.arm() {
        A::IntroIn => 0,
        A::IntroHold => 1,
        A::IntroOut => 2,
        A::TitleZoom => 3,
        A::CardIn => 4,
        A::CardHold => 5,
        A::Drain => 6,
        A::Return => 0x14,
        A::RoundIn => 0x15,
        A::RoundOut => 0x16,
        A::Done => 0x17,
    };
    let [backdrop, intro, card, scale, hold, card_hold] = h.words();
    let mut v = [arm, backdrop, intro, card, scale, hold, card_hold]
        .map(i64::from)
        .to_vec();
    v.push(emode);
    v
}

fn fishing_values(w: &legaia_engine_core::world::World) -> Vec<i64> {
    use legaia_engine_fishing::fishing::PondPhase as P;
    let Some(p) = w.minigames.fishing.as_ref() else {
        return vec![-1; columns(MinigameSubId::Fishing).len()];
    };
    // The driver's state word for each phase: the wait and the fight are
    // both state `0x19`, the lure in the water.
    let state = match p.phase() {
        // States `10` and `0xB`, the fade-in in front of a returned-to shore.
        P::Idle if p.shore_fade_level() == Some(0) => 0xA,
        P::Idle if p.shore_fade_level().is_some() => 0xB,
        P::Idle => 0xC,
        P::WindUp => 0xD,
        P::Power => 0x14,
        P::Flight => 0x15,
        P::Waiting | P::Hooked => 0x19,
        P::Landed => 0x1E,
        P::Snapped => 0x28,
        _ => -1,
    };
    let lure = p.lure_actor();
    vec![
        state,
        i64::from(p.cast_power()),
        i64::from(p.line_record()),
        lure.map_or(-1, |l| i64::from(l.y_fixed)),
        i64::from(p.band()),
        i64::from(p.band_countdown()),
        i64::from(p.tension()),
        i64::from(p.persist().casts),
        i64::from(p.rng_state()),
        lure.map_or(-1, |l| i64::from(l.x_fixed)),
        lure.map_or(-1, |l| i64::from(l.z_fixed)),
        p.hooked().map_or(0, |s| s.index as i64),
        i64::from(p.strength()),
        lure.map_or(0, |l| i64::from(l.pull)),
        lure.map_or(0, |l| i64::from(l.sway.0)),
        i64::from(p.persist().record.points),
        // Engine-only pace columns (no retail word shares their names, so
        // the replay's rules table leaves them out): the step the next game
        // frame runs on (retail's step byte), the step this vsync's frame ran
        // on (`0` between frames), and what the last frame stored in the
        // pacer's ring.
        i64::from(p.frame_step()),
        i64::from(p.vsync_step()),
        i64::from(p.pacer().newest()),
    ]
}

/// `LEGAIA_RC_MINIGAME_FILM_REPLAY`: a rules differential over a retail film.
/// The pond is ticked once per retail game frame (a move of the master frame
/// driver's counter `_DAT_8007B798`, `gp + 0x480` at the head of
/// `FUN_80016B6C`) on that frame's step `DAT_1F800393` and its pad words
/// (held `_DAT_8007B850`, new-press `_DAT_8007B874`), so the venue's measured
/// frame step and its pad timing come from the capture and what the film
/// compares is the rules. Each row is labelled with the retail vsync it
/// stands beside.
fn replay_pond(
    session: &mut NativeSession,
    sub: MinigameSubId,
    path: &std::ffi::OsStr,
    aligned_tick: u64,
    f: &mut impl Write,
) -> Result<()> {
    anyhow::ensure!(
        sub == MinigameSubId::Fishing,
        "the replay drives the fishing pond only"
    );
    let text = std::fs::read_to_string(path)?;
    let mut lines = text.lines();
    let head: Vec<&str> = lines
        .next()
        .context("empty retail film")?
        .split(',')
        .collect();
    let col = |name: &str| head.iter().position(|h| *h == name);
    let (Some(vs), Some(gf), Some(dt), Some(held), Some(edge)) = (
        col("vsync"),
        col("gframe"),
        col("dt"),
        col("held"),
        col("edge"),
    ) else {
        anyhow::bail!("the retail film lacks vsync / gframe / dt / held / edge");
    };
    // One `(vsync, step, held, new-press)` per game frame: the row the
    // frame driver's counter moved on carries that frame's pad pump, and the
    // frame's results stand on the row the counter moves on next.
    let repcd = col("repcd");
    // The driver moves the counter, waits out a vsync and only then stores
    // the frame's step: the step a frame runs on is the one the vsync after
    // the counter's move reads.
    let mut frames: Vec<[i64; 5]> = Vec::new();
    let mut last = None;
    let mut step_due = false;
    for line in lines {
        let v: Vec<i64> = line.split(',').map(|x| x.parse().unwrap_or(0)).collect();
        if step_due && let Some(fr) = frames.last_mut() {
            fr[1] = v[dt];
        }
        step_due = false;
        if last != Some(v[gf]) {
            last = Some(v[gf]);
            frames.push([v[vs], v[dt], v[held], v[edge], repcd.map_or(0, |c| v[c])]);
            step_due = true;
        }
    }
    // Harness seat: the auto-repeat clock's phase, off the capture.
    if let (Some(_), Some(first), Some(p)) = (
        repcd,
        frames.first(),
        session.host.world.minigames.fishing.as_mut(),
    ) {
        p.seat_repeat_countdown(first[4] as i32);
    }
    for w in frames.windows(2).skip(1) {
        // The pad is the pump's at the frame's start.
        let [_, step, held, edge, _] = w[0];
        // The packed layout is the engine word with its bytes swapped.
        let held_e = (held as u16).rotate_left(8);
        let edge_e = (edge as u16).rotate_left(8);
        let input =
            legaia_engine_fishing::fishing::PondInput::from_engine_pad(held_e, held_e & !edge_e);
        let world = &mut session.host.world;
        if let Some(p) = world.minigames.fishing.as_mut() {
            let (phase, casts) = (p.phase(), p.persist().casts);
            p.tick(
                input,
                step.max(1) as i32,
                legaia_engine_fishing::fishing::CAST_POWER_STEP,
            );
            let events = p.take_events();
            // The frame's sounds, as the world's own fishing tick queues them.
            world.store_fishing_sounds(phase, casts);
            world.step_fishing_catch_cues(&events);
            world.minigames.fishing_events = events;
        }
        // The venue's actors on the same game frame, as both play hosts run
        // them after the world tick: the lead's re-target roll and the
        // landed fish's trail draw from the pond's `rand()` stream.
        session.host.world.input.set_pad(held_e);
        legaia_engine_scene_host::fishing_venue::tick_fishing_venue_on_host(&mut session.host);
        let vals = values(sub, &session.host.world);
        writeln!(
            f,
            "{},{aligned_tick},{},{},{},-,-,-,-1,-1,-1,0",
            w[1][0],
            vals.iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(","),
            cues(session),
            voices(session)
        )?;
    }
    Ok(())
}

/// The slot machine's words (`SlotMachine::frame_row`); the reel positions
/// are in the machine's payline frame, retail's `+ 0x1000` (the driver folds
/// retail's the same way).
fn slot_values(w: &legaia_engine_core::world::World) -> Vec<i64> {
    let Some(m) = w.minigames.slot_machine.as_ref() else {
        return vec![-1; columns(MinigameSubId::SlotMachine).len()];
    };
    let r = m.frame_row();
    vec![
        i64::from(r.state),
        i64::from(r.balance),
        i64::from(r.net_take),
        i64::from(r.mode),
        i64::from(r.bonus_spins),
        i64::from(r.reel_pos[0]),
        i64::from(r.reel_pos[1]),
        i64::from(r.reel_pos[2]),
        i64::from(r.payout),
        i64::from(r.line),
        i64::from(r.lcg),
        i64::from(r.rand),
        i64::from(r.anticipation),
    ]
}

fn baka_values(w: &legaia_engine_core::world::World) -> Vec<i64> {
    let Some(f) = w.minigames.baka_fighter.as_ref() else {
        return vec![-1; columns(MinigameSubId::BakaFighter).len()];
    };
    let words = f.cabinet().retail_words();
    let word = |addr: u32| {
        words
            .iter()
            .find(|(a, _)| *a == addr)
            .map_or(-1, |&(_, v)| i64::from(v))
    };
    let chosen = |slot| f.chosen(slot).map_or(0, |a| i64::from(a.type_id()));
    vec![
        word(0x801D_BF44),
        word(0x801D_C128),
        word(0x801D_BF88),
        word(0x801D_BE94),
        word(0x801D_BF8C),
        word(0x801D_BF78),
        i64::from(f.hp(0)),
        i64::from(f.hp(1)),
        i64::from(f.round_wins(0)),
        i64::from(f.round_wins(1)),
        chosen(0),
        chosen(1),
        i64::from(f.combo(0)),
        i64::from(f.combo(1)),
        i64::from(f.rng_state()),
        // The step the next game frame runs on and what the last one stored
        // in the frame ring (engine-only: the driver's set films `dt` read
        // off retail's step byte).
        i64::from(f.frame_step()),
        i64::from(f.frame_cost()),
    ]
}
