//! A field, overworld or minigame film run through the play window.
//!
//! The films ([`super::walk_film`], [`super::minigame_film`]) seat a session
//! on a retail state and step it headlessly, so they compare words and never
//! a picture. Pictures come from the play window alone. This module hands
//! the window the very session the headless film would have run, at the
//! instant it would have started, with the film's own per-tick seats: the two
//! run one film, and the window draws it.
//!
//! The window opens on the state's scene as any launch does, then trades its
//! session for the seated one ([`FilmWindow::seat`]) before it builds a mesh.
//! Each drawn frame is written beside the pass's words in the shape the
//! retail recorder writes (`scripts/pcsx-redux/lib/probe/film_frames.lua`):
//! `passes.csv`, `frames.csv` and `frames.raw`. `scripts/ci/motion-films.py`
//! pairs and scores the two.

use std::cell::RefCell;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use legaia_engine_core::world::SeededVramRect;
use legaia_engine_menu_runtime::menu_runtime::MenuRuntime;
use legaia_engine_mode::minigame_entry::MinigameSubId;
use legaia_engine_session::native::NativeSession;
use legaia_engine_system::input::PadButton;

use super::minigame_film::{MinigameFilm, PolicyPad, columns, values};
use super::pause_menu_drive::{CARD_PILLS_TICKS, CARD_READ_SETTLE_TICKS};
use super::walk_film::{FilmDrive, WalkFilm, pager_state};
use super::{RetailMinigame, RetailObs, RunOptions, SeedOrder, resolve_dirs};

/// What is left to do on the seated session: the film's opening seats, which
/// wait until the window has bound the scene's actors.
/// A minigame film: its schedule, the state's minigame words and the rest of
/// what the state holds.
type MinigameSeat = (MinigameFilm, RetailMinigame, RetailObs);

enum Film {
    Walk(Box<(WalkFilm, RetailObs)>),
    Minigame(Box<MinigameSeat>),
    Title(Box<TitleFilm>),
}

/// Vsyncs from a pad script's press to the title pass that reads it. The front
/// end reads the pad on the tick; the film holds retail's latency.
const PAD_LATENCY: u64 = 2;

/// The title screen of a state saved on it (`_DAT_8007B83C` = `0x17`), on the
/// window's own front end.
struct TitleFilm {
    film: WalkFilm,
    row: u8,
    /// `_DAT_801EF16C`.
    countdown: i32,
}

impl TitleFilm {
    /// The menu arm `AttractIdle` of the title tick's sub-mode word.
    const IDLE: u32 = 0x10;

    /// Read the title's words out of the state `label` names; `None` when the
    /// film is another kind.
    fn read(
        label: &str,
        manifest: &psx_ram_image::ScenarioManifest,
        library: &Path,
    ) -> Result<Option<Self>> {
        if std::env::var_os("LEGAIA_RC_TITLE_FILM").is_none() {
            return Ok(None);
        }
        let entry = super::enumerate_corpus(manifest, library)
            .into_iter()
            .find(|e| e.label == label)
            .with_context(|| format!("{label}: no state in the library"))?;
        let ram = psx_pcsx_redux::SaveState::from_path(&entry.path)?
            .main_ram()
            .to_vec();
        let word = |at: usize| {
            u32::from_le_bytes(ram[at & 0x1F_FFFF..][..4].try_into().expect("four bytes"))
        };
        let (mode, sub) = (word(0x8007_B83C) as u16, word(0x801F_0204));
        if (mode, sub) != (0x17, Self::IDLE) {
            bail!("{label}: not on the title menu (mode {mode:#x}, sub-mode {sub:#x})");
        }
        Ok(Some(Self {
            film: WalkFilm::from_env().context("no film schedule")?,
            row: word(0x8007_B820) as u8,
            countdown: word(0x801E_F16C) as i32,
        }))
    }
}

thread_local! {
    /// The window's session, waiting to be traded for the seated one.
    static WAITING: RefCell<Option<NativeSession>> = const { RefCell::new(None) };
    static SEATED: RefCell<Option<(NativeSession, Film)>> = const { RefCell::new(None) };
    /// The shop or prize counter the seated session's drive opened.
    static OVERLAY: RefCell<Option<MenuRuntime>> = const { RefCell::new(None) };
}

/// Trade the seated `session` for the waiting window's, when one waits.
fn hand_over(session: &mut NativeSession, film: impl FnOnce() -> Film) -> bool {
    let Some(waiting) = WAITING.with(|w| w.borrow_mut().take()) else {
        return false;
    };
    let seated = std::mem::replace(session, waiting);
    SEATED.with(|s| *s.borrow_mut() = Some((seated, film())));
    true
}

/// [`hand_over`] for a walk film, with the menu-overlay runtime `overlay` when
/// the state's drive left a screen open on it.
pub(super) fn hand_over_walk(
    session: &mut NativeSession,
    film: &WalkFilm,
    retail: &RetailObs,
    overlay: &mut MenuRuntime,
) -> bool {
    // How far a scroller has turned its strip is time since the entry: the
    // sea under `bubu1`'s jetties stood a few rows from retail's.
    session.host.world.ambient.strip_seed = retail.scroll_rects_now.clone();
    let handed = hand_over(session, || {
        Film::Walk(Box::new((film.clone(), retail.clone())))
    });
    if handed && overlay.is_open() {
        let open = std::mem::replace(overlay, MenuRuntime::new(""));
        OVERLAY.with(|o| *o.borrow_mut() = Some(open));
    }
    handed
}

/// [`hand_over`] for a minigame film.
pub(super) fn hand_over_minigame(
    session: &mut NativeSession,
    film: &MinigameFilm,
    mg: &RetailMinigame,
    retail: &RetailObs,
) -> bool {
    // The hall's light show recolours the palettes its cyclers captured on
    // the way in, which the walk to the door painted.
    session.host.world.ambient.cell_source_seed = retail.cell_sources.clone();
    session.host.world.seat_cursor_words(&retail.cursor_words);
    hand_over(session, || {
        Film::Minigame(Box::new((film.clone(), mg.clone(), retail.clone())))
    })
}

/// Stand the hall's scrolled texture strips where the capture holds them. A
/// scroller turns its rect in place, and `koin3` turns the hall's own strip
/// (`(0x280, 0, 8, 0x100)`) before the hall does, so its phase is how long
/// the player stood there. The hall is staged behind the first tick the
/// window draws and takes the strips there.
fn seat_scrolled_rects(session: &mut NativeSession, rects: &[SeededVramRect]) {
    let world = &mut session.host.world;
    if world.minigames.dance.is_some() {
        let live = world.active_ambient_scroll_rects();
        world.ambient.strip_seed = rects
            .iter()
            .filter(|(rect, _)| live.iter().any(|s| s.0 == *rect))
            .cloned()
            .collect();
    }
}

/// A film the play window runs.
pub struct FilmWindow {
    film: Film,
    drive: Option<FilmDrive>,
    pager: u16,
    /// Ticks still to run ahead of the film ([`Self::lead_pad`]).
    lead: u64,
    /// This tick is one of them.
    leading: bool,
    /// The film tick the next step runs; retail's row `t` is its vsync `t`.
    t: u64,
    fired: bool,
    /// The session stepped this tick ([`Self::after_step`]).
    stepped: bool,
    /// The scene stood under its field init on the last tick.
    held: bool,
    /// The tick the field behind a minigame ran its first frame on.
    field_from: Option<u64>,
    passes: std::io::BufWriter<std::fs::File>,
    /// `cues.csv`: the sound cues the window's own screens and the world
    /// ask for.
    cues: std::io::BufWriter<std::fs::File>,
    /// A minigame's own words after each tick, in `minigame-film.py`'s
    /// columns, and its closed-loop pad.
    words: Option<std::io::BufWriter<std::fs::File>>,
    policy: PolicyPad,
    /// The fog pool each pass was drawn with (`LEGAIA_DIAG_FILM_WINDOW_FOG`).
    fog: Option<std::io::BufWriter<std::fs::File>>,
    frames: std::io::BufWriter<std::fs::File>,
    pixels: std::io::BufWriter<std::fs::File>,
    drawn: u64,
    offset: usize,
    last: Vec<u8>,
}

impl FilmWindow {
    /// Seat the film `LEGAIA_DIAG_FILM_WINDOW=<state label>` names (its
    /// output directory in `LEGAIA_DIAG_FILM_WINDOW_OUT`) and trade `session`
    /// for the seated one. The film's own variables (`LEGAIA_RC_WALK_FILM`,
    /// `LEGAIA_RC_MINIGAME_FILM` and their seats) say what it runs. `None`
    /// with no label named.
    pub fn seat(session: &mut NativeSession, spare: NativeSession) -> Result<Option<Self>> {
        let Ok(label) = std::env::var("LEGAIA_DIAG_FILM_WINDOW") else {
            return Ok(None);
        };
        let out = PathBuf::from(
            std::env::var_os("LEGAIA_DIAG_FILM_WINDOW_OUT").context("no film output directory")?,
        );
        let (manifest, library, extracted) = resolve_dirs();
        let manifest = std::env::var_os("LEGAIA_DIAG_FILM_WINDOW_SCENARIOS")
            .map(PathBuf::from)
            .or(manifest)
            .context("no scripts/scenarios.toml")?;
        let manifest = psx_ram_image::ScenarioManifest::from_path(&manifest)?;
        let library = library.context("no save library")?;
        let extracted = extracted.context("no extracted disc")?;
        let film = if let Some(title) = TitleFilm::read(&label, &manifest, &library)? {
            // The title runs no scene: the launch's session stands behind it.
            Film::Title(Box::new(title))
        } else {
            let reports = Self::seat_state(&label, &manifest, &library, &extracted, spare)?;
            let Some((seated, film)) = SEATED.with(|s| s.borrow_mut().take()) else {
                bail!("{label}: the seed reached no film ({reports})");
            };
            *session = seated;
            film
        };
        // What the window raised on the launch's session.
        session.set_host_drains_queues(true);
        session.set_host_owns_pause_menu(true);
        session.host.world.enable_frame_grab(true);
        std::fs::create_dir_all(&out)?;
        let file = |name: &str| -> Result<_> {
            Ok(std::io::BufWriter::new(std::fs::File::create(
                out.join(name),
            )?))
        };
        let (mut passes, mut frames) = (file("passes.csv")?, file("frames.csv")?);
        let mut cues = file("cues.csv")?;
        writeln!(cues, "vsync,cue")?;
        writeln!(
            passes,
            "pass,vsync,x,y,z,heading,clip,cursor,mode,rng,step,pitch,yaw,h,eye_x,eye_y,eye_z,focus_x,focus_z"
        )?;
        writeln!(frames, "vsync,pass,offset,width,height,bpp")?;
        let lead = match &film {
            Film::Walk(f) if matches!(&f.1.menu, Some(Ok(m)) if m.card_grid) => {
                CARD_PILLS_TICKS + CARD_READ_SETTLE_TICKS
            }
            _ => 0,
        };
        Ok(Some(Self {
            film,
            lead,
            leading: false,
            drive: None,
            pager: 1,
            t: 0,
            fired: false,
            stepped: false,
            held: false,
            field_from: None,
            passes,
            frames,
            cues,
            fog: std::env::var_os("LEGAIA_DIAG_FILM_WINDOW_FOG")
                .map(|_| -> Result<_> {
                    let mut w = file("fog.csv")?;
                    writeln!(w, "pass,live,cap,box,view,offset,curve,records")?;
                    Ok(w)
                })
                .transpose()?,
            words: None,
            policy: PolicyPad::from_env(),
            pixels: file("frames.raw")?,
            drawn: 0,
            offset: 0,
            last: Vec::new(),
        }))
    }

    /// Run the state's own seed on this thread, `spare` waiting for the
    /// trade. Returns why the state was not seeded, for the error.
    fn seat_state(
        label: &str,
        manifest: &psx_ram_image::ScenarioManifest,
        library: &Path,
        extracted: &Path,
        spare: NativeSession,
    ) -> Result<String> {
        WAITING.with(|w| *w.borrow_mut() = Some(spare));
        let filter = format!("={label}");
        let reports = super::run_corpus(&RunOptions {
            extracted,
            library,
            manifest,
            engine_exe: None,
            out_dir: None,
            filter: Some(&filter),
            order: SeedOrder::Resume,
            jobs: 1,
            cache: None,
            progress: false,
        });
        WAITING.with(|w| w.borrow_mut().take());
        Ok(reports?
            .iter()
            .map(|r| r.unseeded.clone())
            .collect::<Vec<_>>()
            .join("; "))
    }

    /// Put the screen the seated session holds open (a shop, the prize
    /// counter) on the window's own menu runtime, which keeps what the host
    /// configured on it.
    pub fn seat_overlay(&self, menu: &mut MenuRuntime) {
        let Some(mut open) = OVERLAY.with(|o| o.borrow_mut().take()) else {
            return;
        };
        open.save_dir = std::mem::take(&mut menu.save_dir);
        open.slot_count = menu.slot_count;
        open.equip_info = menu.equip_info.take();
        open.retail_equipment_buy = menu.retail_equipment_buy;
        *menu = open;
    }

    /// The title a title film opens on.
    pub fn front_end(
        &self,
        seat: &mut legaia_engine_mode::mode::ModeSeat,
    ) -> Option<legaia_engine_session::FrontEnd> {
        let Film::Title(f) = &self.film else {
            return None;
        };
        seat.set_title_row(f.row);
        let mut fe = legaia_engine_session::FrontEnd::title(seat);
        // A state is saved in the wait behind the pacer, which has run the
        // frame, and the window steps the title on tick `0` too.
        fe.title_session_mut()?.seat_countdown(f.countdown + 1);
        Some(fe)
    }

    /// A display refresh under a movie, which holds the ticks: the film's
    /// clock goes on. Returns the pad held under it.
    pub fn movie_refresh(&mut self) -> u16 {
        let pad = match &self.film {
            Film::Title(f) => f.film.pad_at(self.t.saturating_sub(PAD_LATENCY)),
            _ => 0,
        };
        self.t += 1;
        pad
    }

    /// The seats ahead of the next step and the pad word it is held under.
    pub fn before_tick(&mut self, session: &mut NativeSession, menu: &mut MenuRuntime) -> u16 {
        if let Some(pad) = self.lead_pad() {
            return pad;
        }
        match &self.film {
            Film::Title(f) => f.film.pad_at(self.t.saturating_sub(PAD_LATENCY)),
            Film::Walk(f) => {
                let drive = self.drive.get_or_insert_with(|| {
                    let d = FilmDrive::open(&f.0, session, &f.1);
                    // The window drains its own clip cues.
                    session.host.headless_clip_banks = None;
                    session.host.world.open_sfx_ring_tap();
                    // The blinks read the play counter, which a save's play
                    // time keeps to the second only. A state is saved in the
                    // wait behind the pacer, which has counted the frame.
                    let world = &mut session.host.world;
                    let step = u32::from(world.clock.frame_step.max(1));
                    world.seat_play_clock(f.1.play_word.wrapping_sub(step));
                    world.clock.records_play_seconds = f.1.records_play_word / 60;
                    world.seat_cursor_words(&f.1.cursor_words);
                    // The credit lines' clocks are their spawns' history.
                    world.presentation.fx.seat_sprites(&f.1.sprite_seats);
                    // An ending vignette's photo was grabbed by a record
                    // ahead of the one the state stands in. The panel shows
                    // the state's own texels, and a grab the seed's replay
                    // queued, which no host has drained, would write the
                    // window's first frame over them.
                    if f.1.panel.is_some() {
                        world.presentation.fx.panel = f.1.panel;
                        world.ambient.vram_rect_copies.clear();
                        world
                            .ambient
                            .strip_seed
                            .extend(f.1.panel_rects.iter().cloned());
                    }
                    d
                });
                drive.before_tick(session, menu, self.t, self.pager)
            }
            Film::Minigame(f) => {
                let (film, mg, retail) = &**f;
                if self.t == 0 {
                    // The window has bound the parked hall's clips by now.
                    if mg.dome_end.is_some() {
                        super::walk_film::seat_parked_hall(session, retail);
                    }
                    film.stand(session, mg, retail.rand_seed);
                    seat_scrolled_rects(session, &retail.scroll_rects_now);
                    self.t = 1;
                    if let (Some(sub), Ok(mut w)) =
                        (mg.minigame_id(), std::fs::File::create(&film.out))
                    {
                        let _ = writeln!(w, "vsync,{}", columns(sub).join(","));
                        self.words = Some(std::io::BufWriter::new(w));
                        write_words(self.words.as_mut(), 1, mg, session);
                    }
                }
                // A clip the seat re-bound is on the host's banks a tick later.
                if self.t == 2 && mg.dome_end.is_some() {
                    super::walk_film::seat_parked_clips(session, retail);
                }
                if let Some(from) = self.field_from {
                    session.host.world.seated_frame = film.field_frame(self.t - from);
                }
                film.seat_pond(session, mg, self.t)
                    .or_else(|| film.seat_baka(session, mg, self.t))
                    .unwrap_or_else(|| {
                        film.pad_for(&session.host.world, self.t)
                            | self.policy.answer(&session.host.world)
                    })
            }
        }
    }

    /// The pad of a tick ahead of the film. The seat leaves a Load / Save
    /// state on the pill row, because the card read behind it is the
    /// window's own: the confirm and the read run here, unfilmed, and the
    /// film opens on the grid. The field is frozen under the screen.
    fn lead_pad(&mut self) -> Option<u16> {
        let left = self.lead.checked_sub(1)?;
        let first = self.lead == CARD_READ_SETTLE_TICKS;
        self.lead = left;
        self.leading = true;
        Some(if first { PadButton::Cross.mask() } else { 0 })
    }

    /// The state's party-HUD countdown and where it last cached the player.
    pub fn hud_seat(&self) -> Option<(i16, (i16, i16))> {
        match &self.film {
            Film::Walk(f) if self.t == 0 => f.1.hud_countdown.zip(f.1.hud_cached),
            _ => None,
        }
    }

    /// The options the recording was played under, on the film's first row,
    /// for the window's own copy: the options screen shows that one.
    pub fn options_seat(&self) -> Option<legaia_save::card::RetailOptions> {
        match &self.film {
            Film::Walk(f) if self.t == 0 => f.1.options,
            _ => None,
        }
    }

    /// The slot machine's marquee words on the film's first row: the animation
    /// counter `DAT_801d3c9c`, the legend scroll `DAT_801d3ca0` and the last
    /// legend, as the state holds them: the film's first row is its instant.
    pub fn marquee_seat(&self) -> Option<(u32, i32, usize)> {
        match &self.film {
            Film::Minigame(f)
                if self.t == 0 && f.1.minigame_id() == Some(MinigameSubId::SlotMachine) =>
            {
                Some((f.1.slot_anim, f.1.slot_legend.0, f.1.slot_legend.1 as usize))
            }
            _ => None,
        }
    }

    /// The seats behind the session's step, ahead of the host's own tail.
    pub fn after_step(&mut self, session: &mut NativeSession) {
        self.stepped = true;
        if let Some(d) = self.drive.as_mut() {
            d.after_tick(session, self.t);
            self.ring_cues(session);
        }
    }

    /// The cues the world pushed into the ring on this tick (a script's, a
    /// door's, a travel art's), which the session's director drained. The
    /// state's own ring, seated on the first tick, is not a push.
    fn ring_cues(&mut self, session: &mut NativeSession) {
        use legaia_engine_system::sound_state::SfxRingOp as O;
        let mut ids: Vec<u16> = Vec::new();
        for op in session.host.world.take_sfx_ring_tap() {
            match op {
                O::Push(id) | O::WriteSlot(_, id) if id >= 0 => ids.push(id as u16),
                // It writes over the slot the last push took, which retail's
                // ring shows once.
                O::ReplaceLast(id) if id >= 0 => {
                    ids.pop();
                    ids.push(id as u16);
                }
                O::PushUnlessSustained { id, .. } if id >= 0 => ids.push(id as u16),
                O::ArmSlot(_, id, _) if id >= 0 && self.t > 0 => ids.push(id as u16),
                _ => {}
            }
        }
        for id in ids {
            self.cue(id);
        }
    }

    /// A sound cue a screen of the window asked for on this tick, whether or
    /// not the run has an audio output.
    pub fn cue(&mut self, cue: u16) {
        if !self.leading {
            let _ = writeln!(self.cues, "{},{cue}", self.t);
            let _ = self.cues.flush();
        }
    }

    /// The tick is over: the pass's words.
    pub fn after_tick(&mut self, session: &NativeSession) {
        if std::mem::take(&mut self.leading) {
            self.stepped = false;
            self.fired = false;
            return;
        }
        self.pager = pager_state(&session.host.world);
        // The field menu's screen draws every tick, as the minigames' do; a
        // scene under load draws none.
        let world = &session.host.world;
        let own = !std::mem::take(&mut self.stepped)
            || self.drive.is_none()
            || world.mode == legaia_engine_mode::mode::SceneMode::Menu;
        let held = std::mem::replace(&mut self.held, world.field_init_hold > 0);
        self.fired = !held && !self.held && (own || world.clock.game_tick_fired);
        if self.fired {
            self.drawn += 1;
            let row = pass_words(session)
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(",");
            let _ = writeln!(self.passes, "{},{},{row}", self.drawn, self.t);
            let _ = self.passes.flush();
            if let Some(w) = self.fog.as_mut() {
                let pool = &session.host.world.fog;
                let mut recs: Vec<_> = pool.records.iter().filter(|r| r.alive).collect();
                recs.sort_by_key(|r| r.slot);
                let recs: Vec<String> = recs
                    .iter()
                    .map(|r| {
                        let y = r.y as u16;
                        format!("{}:{}:{}:{}:{}:{y}", r.slot, r.age, r.rate, r.x, r.z)
                    })
                    .collect();
                let b = world.terrain.region_attributes.box_bytes.map(|b| b as i8);
                let tiles = |[a, b, c, d]: [i8; 4]| format!("{a}:{b}:{c}:{d}");
                let _ = writeln!(
                    w,
                    "{},{},{},{},{},{},{},{}",
                    self.drawn,
                    pool.live,
                    pool.cap,
                    tiles(b),
                    tiles(pool.view_window.unwrap_or_default()),
                    world.camera.offset_ease,
                    pool.curve_bias,
                    recs.join(" ")
                );
                let _ = w.flush();
            }
        }
        if matches!(self.film, Film::Minigame(_))
            && self.field_from.is_none()
            && !self.held
            && world.mode == legaia_engine_mode::mode::SceneMode::Field
            && world.clock.game_tick_fired
        {
            self.field_from = Some(self.t);
        }
        self.t += 1;
        if let Film::Minigame(f) = &self.film {
            write_words(self.words.as_mut(), self.t, &f.1, session);
        }
    }

    /// Whether the frame about to be shown is a pass's own.
    pub fn wants_frame(&self) -> bool {
        self.fired
    }

    /// Keep the drawn frame as 15-bit words.
    pub fn frame(&mut self, rgba: &[u8], width: u32, height: u32) {
        self.keep(rgba);
        self.frame_row(width, height, 16);
    }

    fn keep(&mut self, rgba: &[u8]) {
        let words: Vec<u8> = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| {
                let [r, g, b] = [p[0], p[1], p[2]].map(|c| u16::from(c >> 3));
                (r | g << 5 | b << 10).to_le_bytes()
            })
            .collect();
        if words != self.last {
            let _ = self.pixels.write_all(&words);
            let _ = self.pixels.flush();
            self.offset += self.last.len();
            self.last = words;
        }
    }

    /// Keep a movie's picture, which is no pass's: the row says `24`, as the
    /// recorder's does for the movie's display, the words behind it are 15-bit
    /// like the rest.
    pub fn movie_frame(&mut self, rgba: &[u8], width: u32, height: u32) {
        self.keep(rgba);
        self.frame_row(width, height, 24);
    }

    /// The display holds the last frame kept.
    pub fn hold(&mut self, width: u32, height: u32) {
        self.frame_row(width, height, 16);
    }

    fn frame_row(&mut self, width: u32, height: u32, bpp: u32) {
        let _ = writeln!(
            self.frames,
            "{},{},{},{width},{height},{bpp}",
            self.t.saturating_sub(1),
            self.drawn,
            self.offset
        );
        let _ = self.frames.flush();
    }

    /// Whether the film walks a scene, not a minigame.
    pub fn walks(&self) -> bool {
        matches!(self.film, Film::Walk(_))
    }

    /// Whether the film has run its ticks.
    pub fn done(&self) -> bool {
        self.t
            >= match &self.film {
                Film::Walk(f) => f.0.ticks,
                Film::Minigame(f) => f.0.ticks,
                Film::Title(f) => f.film.ticks,
            }
    }
}

/// A minigame's row `vsync`: its words behind the tick before it.
fn write_words(
    out: Option<&mut std::io::BufWriter<std::fs::File>>,
    vsync: u64,
    mg: &RetailMinigame,
    session: &NativeSession,
) {
    let (Some(out), Some(sub)) = (out, mg.minigame_id()) else {
        return;
    };
    let row: Vec<String> = values(sub, &session.host.world)
        .iter()
        .map(i64::to_string)
        .collect();
    let _ = writeln!(out, "{vsync},{}", row.join(","));
    let _ = out.flush();
}

/// The words a pass was drawn with, in the retail recorder's columns.
fn pass_words(session: &NativeSession) -> [i64; 17] {
    let world = &session.host.world;
    // A minigame's scene stands under its own camera, in the same globals.
    let m = &world.minigames;
    let g = &match (
        &m.baka_fighter,
        m.dance.as_ref().and_then(|d| d.camera_pose()),
    ) {
        (Some(f), _) => f.duel_camera().globals().0,
        (_, Some(p)) => {
            let mut g = session.camera.globals.0;
            g[..3].copy_from_slice(&p.angles.map(i32::from));
            g[3..6].copy_from_slice(&p.eye);
            g
        }
        _ => session.camera.globals.0,
    };
    // The map display stores its survey pose in the same globals.
    let mut g = *g;
    if let Some(d) = &world.world_map.map_display
        && d.camera_staged
    {
        use legaia_engine_field::map_display::{CAMERA_H, CAMERA_ROT, CAMERA_TR};
        g[..3].copy_from_slice(&CAMERA_ROT.map(i32::from));
        g[3..6].copy_from_slice(&CAMERA_TR);
        (g[6], g[8], g[9]) = (d.cam_x, d.cam_z, CAMERA_H);
    }
    let ms = world
        .player_actor_slot
        .and_then(|s| world.actors.get(usize::from(s)))
        .map(|a| &a.move_state);
    let anim = world.locomotion.player_anim.as_ref();
    let at = |i: usize| i64::from(g[i]);
    [
        ms.map_or(0, |m| m.world_x.into()),
        ms.map_or(0, |m| m.world_y.into()),
        ms.map_or(0, |m| m.world_z.into()),
        ms.map_or(0, |m| m.render_26.wrapping_sub(0x800).into()),
        anim.map_or(-1, |a| a.playing_clip().1 as i64),
        anim.map_or(-1, |a| i64::from(a.playing_clip().2)),
        world.mode as i64,
        world.rng_state.into(),
        world.clock.frame_step.into(),
        at(0),
        at(1),
        at(9),
        at(3),
        at(4),
        at(5),
        at(6),
        at(8),
    ]
}
