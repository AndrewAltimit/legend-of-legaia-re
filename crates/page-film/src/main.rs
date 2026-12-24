//! `legaia-page-film`: the desktop engine with the browser play page drawing
//! its films' frames beside it.
//!
//! With `LEGAIA_DIAG_PAGE_FILM` naming a directory, `play-window` runs as
//! `legaia-engine` runs it, and on every tick the cast-sequence recorder
//! shoots, the play page in a headless Chromium draws the same tick of the
//! same game into `<dir>/e_<tick>.png`. The page is the site's own JavaScript
//! and shaders over its own runtime, `LegaiaRuntime`, compiled natively and
//! called over HTTP, so the film's game can be lent to it for the length of
//! a frame (`legaia_web_play::film_draw`). Without the variable the program
//! is `legaia-engine`.
//!
//! What a film of the page does not measure is the page's own tick:
//! `scripts/ci/host-pair.mjs` runs that. See
//! `docs/tooling/cast-sequence-oracle/page-film.md`.

mod server;
mod wire;

use anyhow::{Context, Result, bail, ensure};
use legaia_engine_shell::window::film_host::{self, FilmFrame};
use legaia_parity::cast_sequence::read_png_frame;
use legaia_parity::retail_compare_image::{self, Frame};
use legaia_render_kernels::ui_tint;
use legaia_web_play::film_draw::FilmBattle;
use legaia_web_play::runtime::LegaiaRuntime;
use server::{Request, Server};
use std::io::Write as _;
use std::path::PathBuf;
use wire::{Answer, Args, Return};

include!(concat!(env!("OUT_DIR"), "/calls.rs"));

/// The canvas the page draws in PSX mode.
const SIZE: (usize, usize) = (320, 240);

struct PageFilm {
    /// The ticks to draw (`LEGAIA_DIAG_PAGE_FILM_TICKS=a..b`), all of them
    /// unless set.
    ticks: std::ops::Range<u64>,
    /// Creatures seated on ticks left out, for the next one drawn.
    summons: Vec<legaia_engine_session::battle_stage::SummonSeat>,
    rt: LegaiaRuntime,
    server: Server,
    dir: PathBuf,
    /// The tick lent to the page and the window's own frame of it.
    window: Option<(u64, Frame)>,
    /// `pair.csv`: how far each page frame stands from the window's.
    pairs: std::fs::File,
    /// The page's `/next`, held until a tick is shot.
    waiting: Option<Request>,
}

impl PageFilm {
    /// Serve the page until it asks for the next frame.
    ///
    /// The fill-row switch is one per process: the window holds it on, and the
    /// page drops it after each of its own compositions. The window gets its
    /// value back.
    fn serve_until_next(&mut self) -> Result<()> {
        let rows = ui_tint::fill_rows();
        let mut served = Ok(());
        while served.is_ok() && self.waiting.is_none() {
            let r = self.server.next()?;
            if r.path == "next" {
                self.waiting = Some(r);
            } else {
                served = self.serve(r);
            }
        }
        ui_tint::set_fill_rows(rows);
        served
    }

    /// Answer one call into the runtime, or take a drawn frame.
    fn serve(&mut self, r: Request) -> Result<()> {
        let path = r.path.clone();
        if path == "exports" {
            let all = serde_json::json!({
                "bridged": BRIDGED, "unbridged": UNBRIDGED, "readers": READERS,
            });
            r.reply(Answer::json(&all).framed());
        } else if path == "load" {
            let disc = std::env::var("LEGAIA_DISC_BIN").context("LEGAIA_DISC_BIN is unset")?;
            let n = self.rt.load_disc(std::fs::read(disc)?, String::new());
            r.reply(n.answer().framed());
        } else if path == "calls" {
            let mut out = Vec::new();
            let mut rest = r.body.as_slice();
            while !rest.is_empty() {
                let (name, body) = wire::next_call(&mut rest)?;
                let a = Args::parse(body)
                    .and_then(|a| {
                        self.view(name, &a)
                            .map_or_else(|| call(&mut self.rt, name, &a), Ok)
                    })
                    .with_context(|| format!("page call {name}"))?;
                out.extend_from_slice(&(a.bytes.len() as u32 + 1).to_le_bytes());
                out.push(a.tag);
                out.extend_from_slice(&a.bytes);
            }
            r.reply(out);
        } else if let Some(tick) = path.strip_prefix("shot/") {
            self.take_shot(tick.parse()?, &r.body)?;
            r.reply(().answer().framed());
        } else if path == "failed" {
            bail!("the page failed: {}", String::from_utf8_lossy(&r.body));
        } else {
            bail!("the page asked for {path:?}");
        }
        Ok(())
    }

    /// Write the page's picture as the recorder writes the window's, and its
    /// pixels' distance from it.
    fn take_shot(&mut self, tick: u64, rgba: &[u8]) -> Result<()> {
        ensure!(
            rgba.len() == SIZE.0 * SIZE.1 * 4,
            "a page frame of {} bytes",
            rgba.len()
        );
        let frame = Frame::from_engine_capture(rgba, SIZE.0, SIZE.1)?;
        let window = match self.window.take() {
            Some((t, w)) if t == tick => w,
            _ => bail!("the page drew tick {tick} unasked"),
        };
        let (exact, step) = retail_compare_image::pixel_scores(&window, &frame);
        let moved = retail_compare_image::moved_share(&window, &frame);
        writeln!(self.pairs, "{tick},{exact},{step},{moved}")?;
        let f = std::fs::File::create(self.dir.join(format!("e_{tick:05}.png")))?;
        let mut e = png::Encoder::new(
            std::io::BufWriter::new(f),
            retail_compare_image::FRAME_W as u32,
            retail_compare_image::FRAME_H as u32,
        );
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        e.write_header()?.write_image_data(&frame.rgb)?;
        Ok(())
    }

    /// The exports that hand the page a view of wasm memory, answered with a
    /// copy of the same rows.
    fn view(&self, name: &str, a: &Args<'_>) -> Option<Answer> {
        const ROW: usize = psx_tim::VRAM_WIDTH * 2;
        let bytes = match name {
            "field_vram_view" => return Some(self.rt.field_vram_bytes().answer()),
            "field_vram_rows_view" => self.rt.field_vram_bytes(),
            "play_battle_vram_rows_view" => self.rt.play_battle_vram_bytes(),
            _ => return None,
        };
        let at = |i| a.take::<usize>(i).map_or(0, |y| (y * ROW).min(bytes.len()));
        let (lo, hi) = (at(0), at(1));
        Some(bytes[lo..hi.max(lo)].to_vec().answer())
    }

    /// Lend the page the tick the window just drew, and take its picture. A
    /// tick outside the fight is left out.
    fn film(&mut self, mut f: FilmFrame<'_>) -> Result<()> {
        let Some(vram) = f.battle_vram else {
            return Ok(());
        };
        self.summons.append(&mut f.summons);
        if !self.ticks.contains(&f.tick) {
            return Ok(());
        }
        self.serve_until_next()?;
        ensure!(self.rt.film_swap_game(f.session), "the page has no session");
        self.rt.film_sync(FilmBattle {
            vram,
            hud: f.battle_hud,
            banner: f.encounter_banner,
            summons: std::mem::take(&mut self.summons),
        });
        self.window = Some((f.tick, read_png_frame(f.shot)?));
        let next = self.waiting.take().context("no page waiting")?;
        next.reply(Answer::json(&serde_json::json!({ "tick": f.tick })).framed());
        let drawn = self.serve_until_next();
        self.rt.film_swap_game(f.session);
        drawn
    }
}

fn main() -> Result<()> {
    legaia_engine_shell::launcher::keep_pipelines();
    if let Some(dir) = std::env::var_os("LEGAIA_DIAG_PAGE_FILM") {
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir)?;
        let server = Server::start(&dir.join("port"))?;
        let mut pairs = std::fs::File::create(dir.join("pair.csv"))?;
        writeln!(pairs, "tick,exact,step,moved")?;
        let ticks = std::env::var("LEGAIA_DIAG_PAGE_FILM_TICKS").ok();
        let ticks = match ticks.as_deref().and_then(|t| t.split_once("..")) {
            Some((a, b)) => a.parse()?..b.parse()?,
            None => 0..u64::MAX,
        };
        let mut film = PageFilm {
            ticks,
            summons: Vec::new(),
            window: None,
            pairs,
            rt: LegaiaRuntime::new(),
            server,
            dir,
            waiting: None,
        };
        // The page boots and enters the film's scene before the window opens.
        film.serve_until_next()?;
        film_host::install(move |f| {
            let tick = f.tick;
            if let Err(e) = film.film(f) {
                eprintln!("page film: tick {tick}: {e:#}");
                legaia_engine_shell::window::exit_process(3);
            }
        });
    }
    legaia_engine_shell::app::main()
}
