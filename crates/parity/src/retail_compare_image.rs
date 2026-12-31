//! The image channel of the retail comparison corpus: retail's displayed
//! frame out of a state's VRAM, the engine's frame out of `play-window`, and
//! the metric between them.
//!
//! # Alignment
//!
//! Retail draws a `320 x 224` area (the draw-environment pair
//! `FUN_8001DAF8` builds in its default-width / `0xE0`-height mode) into one
//! of two VRAM buffers and scans the display out from the same origin, so
//! the top `224` rows of the display crop are the drawn frame and the rest
//! is the unused tail of the `240`-line display. The engine renders the PSX
//! screen with the retail viewport map (`ndc.y = 1 - 2 * screen_y / 240`,
//! `engine-battle-vm::battle_cam_script`). The accuracy mode
//! ([`FrameRender::Psx`]) draws it at the native `320 x 240`, so the
//! capture's rows are retail's; a smoke-tier mode draws it at an integer
//! scale `s`, engine row `s * y` is retail row `y`, and the comparison takes
//! the capture's top `224 * s` rows and box-filters them down by `s`.
//!
//! # Metric
//!
//! Four numbers, all over the aligned `320 x 224` pair:
//!
//! - `mae` - mean absolute error per channel per pixel, in 8-bit units;
//! - `within` - the fraction of `8 x 8` blocks whose mean colour is within
//!   [`BLOCK_TOLERANCE`] of retail's on every channel.
//!
//! `within` is the channel score. Block means rather than pixels because
//! even the native frame keeps rasteriser noise against a capture (dither
//! phase, the capturing emulator's own texel rounding, the last sub-pixel of
//! an edge): a pixel test would score that, while a
//! block test scores whether the same thing is in the same place in roughly
//! the same colour - wrong camera, missing geometry and wrong CLUTs all move
//! it, rasteriser noise does not.
//!
//! So a `within` of `1.0` is "the same scene in the same place", never "the
//! same picture". The strict pair says how much of the picture is the same:
//!
//! - `exact` - the fraction of pixels whose three 5-bit channels are all
//!   retail's: the pixel the framebuffer would hold is the same word;
//! - `exact_step` - the fraction whose channels are each within one 5-bit
//!   step of retail's.
//!
//! What is missing splits three ways ([`ImageScore::loss_split`]): within one
//! step is colour arithmetic, past it but found on a neighbouring pixel
//! ([`moved_share`]) is placement, the rest is a colour the engine lacks there.
//!
//! A perfect packet list drawn by the capture's own rule scores `1.0` on
//! both (`docs/tooling/retail-compare/image.md`, "The pixel scores"), so what is
//! missing from them is the engine's to find, not rasteriser noise.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

/// Width of the compared frame.
pub const FRAME_W: usize = 320;
/// Height of the compared frame (retail's draw area).
pub const FRAME_H: usize = 224;
/// Block edge for the `within` metric.
pub const BLOCK: usize = 8;
/// Per-channel tolerance on a block mean, 8-bit units.
pub const BLOCK_TOLERANCE: f64 = 24.0;
/// Mean luma below which a retail frame is a fade / black transition: the
/// image channel is not scored on it, since any engine frame that is also
/// dark would score as a match and any that is not would score as a miss,
/// and neither says anything about the scene.
pub const DARK_LUMA: f64 = 8.0;
/// World tick `play-window` captures at.
pub const CAPTURE_TICK: u64 = 120;

/// How the `play-window` child draws the frame it hands the image channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
pub enum FrameRender {
    /// The accuracy metric: PSX mode on the native `320 x 240` target
    /// (`--retail --psx-render`) - retail's vertex snap, fill rule and dither
    /// at the display's own size. The only mode the ratchet scores.
    #[default]
    Psx,
    /// The clean rasteriser at the window's `3x` stage (`--retail`): a
    /// smoke-tier mode, checked only for large breaks.
    Clean,
    /// The clean `3x` stage with enhanced lighting on (`--retail
    /// --dynamic-lighting`): a smoke-tier mode, checked only for large
    /// breaks.
    Enhanced,
}

impl FrameRender {
    /// The child's render arguments, after `play-window`.
    pub fn child_args(self) -> &'static [&'static str] {
        match self {
            Self::Psx => &["--retail", "--psx-render"],
            Self::Clean => &["--retail"],
            Self::Enhanced => &["--retail", "--dynamic-lighting"],
        }
    }

    /// The capture size the child writes: the native frame, or the `3x`
    /// window.
    pub fn capture_size(self) -> (usize, usize) {
        match self {
            Self::Psx => (FRAME_W, 240),
            Self::Clean | Self::Enhanced => (FRAME_W * 3, 720),
        }
    }
}

/// The smoke-tier modes an accuracy child draws its captured tick in again
/// ([`draw_looks`]), each under its own name in the report directory.
pub const LOOKS: [(FrameRender, &str); 2] = [
    (FrameRender::Clean, "clean"),
    (FrameRender::Enhanced, "enhanced"),
];

static DRAW_LOOKS: std::sync::OnceLock<()> = std::sync::OnceLock::new();

/// Have every accuracy child of this process draw its captured tick in the
/// smoke tier's modes too ([`LOOKS`]).
pub fn draw_looks() {
    let _ = DRAW_LOOKS.set(());
}

/// The looks this run draws, with the report directory each has under `out`:
/// what a run of its own in that mode would write there.
fn looks_of(out: &Path) -> impl Iterator<Item = (FrameRender, &'static str, PathBuf)> + '_ {
    let on = DRAW_LOOKS.get().is_some() && frame_render() == FrameRender::Psx;
    LOOKS
        .iter()
        .filter(move |_| on)
        .map(|&(mode, name)| (mode, name, out.join(name)))
}

static FRAME_RENDER: std::sync::OnceLock<FrameRender> = std::sync::OnceLock::new();

/// Choose the render mode of every image child this process runs; the
/// first call wins. Unset, the children run [`FrameRender::Psx`].
pub fn set_frame_render(mode: FrameRender) {
    let _ = FRAME_RENDER.set(mode);
}

thread_local! {
    static CAPTURE_EMULATOR: std::cell::Cell<&'static str> = const { std::cell::Cell::new("") };
}

/// Name the emulator that made the state the next image children score
/// (`"mednafen"` / `"pcsx-redux"`). In the accuracy mode a PCSX-Redux
/// capture's child samples that emulator's texel rule
/// (`LEGAIA_PSX_CAPTURE_RASTER`, `PsxTexelRule::PcsxRedux`): its software
/// GPU drops the console's half-texel bias, and scored against the console's
/// rule every scaled texture on such a state reads as an engine miss.
pub fn set_capture_emulator(emulator: &'static str) {
    CAPTURE_EMULATOR.with(|c| c.set(emulator));
}

/// The emulator [`set_capture_emulator`] last named on this thread (`""`
/// before any).
pub fn capture_emulator() -> &'static str {
    CAPTURE_EMULATOR.with(|c| c.get())
}

/// The render mode the image children run.
pub fn frame_render() -> FrameRender {
    FRAME_RENDER.get().copied().unwrap_or_default()
}

/// An RGB frame, `FRAME_W x FRAME_H`, 3 bytes per pixel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub rgb: Vec<u8>,
    /// The display at its own width when it runs wider than the stage (the
    /// slot machine's 640-wide mode): `HIRES_W x FRAME_H`, 3 bytes per pixel,
    /// or `HIRES_W x HIRES_TALL_H` for the boot logo pass's 640x480 display
    /// (the row count is the length over the width, [`hires_rows`]),
    /// each pixel the 15-bit word's own colour. [`Self::rgb`] is then its
    /// pair means, which only the block and mean channels read; `exact`,
    /// `step` and `moved` compare this, pixel for pixel, when both sides
    /// hold one ([`pixel_view`]).
    pub hires: Option<Vec<u8>>,
}

/// Width of the slot machine's hi-res display (`FUN_8001DAF8(0x280)`).
pub const HIRES_W: usize = FRAME_W * 2;

/// Rows of the boot logo pass's 640x480 interlaced display
/// (`FUN_8001DAF8(0x400)`), compared whole.
pub const HIRES_TALL_H: usize = 480;

/// The rows a pixel view of `len` bytes at `width` holds.
pub fn hires_rows(len: usize, width: usize) -> usize {
    len / (width * 3).max(1)
}

/// The two frames the pixel channels compare and their width: the 640-wide
/// displays when both sides hold the same one, the 320-wide frames otherwise.
pub fn pixel_view<'a>(retail: &'a Frame, engine: &'a Frame) -> (&'a [u8], &'a [u8], usize) {
    match (&retail.hires, &engine.hires) {
        // Both the same display: a 640x240 pair or a 640x480 pair.
        (Some(r), Some(e)) if r.len() == e.len() => (r, e, HIRES_W),
        _ => (&retail.rgb, &engine.rgb, FRAME_W),
    }
}

/// Pair means of a `HIRES_W x FRAME_H` RGB display: the 320-wide view the
/// block and mean channels read. A 480-row display is first halved down its
/// rows, pairs of rows averaged, and its top `FRAME_H` kept: the 320x224
/// view of a 640x480 frame.
fn pair_means(wide: &[u8]) -> Vec<u8> {
    if hires_rows(wide.len(), HIRES_W) >= 2 * FRAME_H {
        let row = HIRES_W * 3;
        let halved: Vec<u8> = (0..FRAME_H)
            .flat_map(|y| {
                let (a, b) = (
                    &wide[2 * y * row..][..row],
                    &wide[(2 * y + 1) * row..][..row],
                );
                a.iter()
                    .zip(b)
                    .map(|(&a, &b)| (u16::from(a) + u16::from(b)).div_ceil(2) as u8)
                    .collect::<Vec<_>>()
            })
            .collect();
        return pair_means(&halved);
    }
    wide.as_chunks::<6>()
        .0
        .iter()
        .flat_map(|p| {
            (0..3).map(move |c| (u16::from(p[c]) + u16::from(p[c + 3])).div_ceil(2) as u8)
        })
        .collect()
}

impl Frame {
    /// Crop retail's drawn frame out of a 1 MiB VRAM image at the display
    /// rectangle's origin. `None` when the rectangle is not a `320`-wide
    /// display with room for the draw area.
    /// [`Self::from_vram_display`] that also takes a 640-wide display, the
    /// hi-res mode the slot machine runs in (its init sets the video mode to
    /// `0x280`): the display is kept whole for the pixel channels
    /// ([`Self::hires`]), and [`Self::rgb`] holds its pair means for the
    /// block and mean channels alone.
    pub fn from_vram_display_hires(vram: &[u8], rect: (u32, u32, u32, u32)) -> Option<Self> {
        let (x0, y0, w, h) = rect;
        if w as usize != HIRES_W {
            return Self::from_vram_display(vram, rect);
        }
        if (h as usize) < FRAME_H || vram.len() != 1024 * 512 * 2 || x0 as usize + HIRES_W > 1024 {
            return None;
        }
        // The boot logo pass's interlaced 640x480 display is compared whole.
        let rows = if h as usize >= HIRES_TALL_H {
            HIRES_TALL_H
        } else {
            FRAME_H
        };
        let mut wide = Vec::with_capacity(HIRES_W * rows * 3);
        for y in 0..rows {
            let vy = y0 as usize + y;
            if vy >= 512 {
                return None;
            }
            for x in 0..HIRES_W {
                let o = (vy * 1024 + x0 as usize + x) * 2;
                let px = psx_mednafen::bgr555_to_rgba8(u16::from_le_bytes([vram[o], vram[o + 1]]));
                wide.extend_from_slice(&px[..3]);
            }
        }
        Some(Self {
            rgb: pair_means(&wide),
            hires: Some(wide),
        })
    }

    pub fn from_vram_display(vram: &[u8], rect: (u32, u32, u32, u32)) -> Option<Self> {
        let (x0, y0, w, h) = rect;
        if w as usize != FRAME_W || (h as usize) < FRAME_H || vram.len() != 1024 * 512 * 2 {
            return None;
        }
        let mut rgb = Vec::with_capacity(FRAME_W * FRAME_H * 3);
        for y in 0..FRAME_H {
            let vy = y0 as usize + y;
            if vy >= 512 {
                return None;
            }
            for x in 0..FRAME_W {
                let o = (vy * 1024 + x0 as usize + x) * 2;
                let px = psx_mednafen::bgr555_to_rgba8(u16::from_le_bytes([vram[o], vram[o + 1]]));
                rgb.extend_from_slice(&px[..3]);
            }
        }
        Some(Self { rgb, hires: None })
    }

    /// Box-filter an engine capture (`width x height` RGBA) down to the
    /// compared frame: the top `224 * scale` rows of the 320x240 stage the
    /// window drew the scene into.
    ///
    /// The stage is not always at the capture's origin. `play-window`
    /// captures at its live surface size and centres the stage on the
    /// largest integer scale that fits (`pause_menu::stage_transform`, the
    /// geometry `scene_viewport_for` draws the 3D pass with), so a surface
    /// the window manager resized off `960 x 720` puts the stage `(h - 720)
    /// / 2` rows down, or at a smaller scale; reading from the origin at a
    /// fixed 3x would compare the bars and a misscaled picture.
    ///
    /// A `640 x 240` capture is the slot machine's hi-res display, drawn on
    /// its own target in PSX mode (`minigame_hud::display_width`): it is kept
    /// whole ([`Self::hires`]) and compared pixel for pixel with retail's
    /// ([`Self::from_vram_display_hires`]).
    pub fn from_engine_capture(rgba: &[u8], width: usize, height: usize) -> Result<Self> {
        let hires_rows = match (width, height) {
            (HIRES_W, 240) => Some(FRAME_H),
            // The boot logo pass's own 640x480 display, kept whole.
            (HIRES_W, HIRES_TALL_H) => Some(HIRES_TALL_H),
            _ => None,
        };
        if let Some(rows) = hires_rows
            && rgba.len() >= width * height * 4
        {
            // Each byte at its 5-bit value, expanded as retail's VRAM word is
            // (`bgr555_to_rgba8`), so the two sides agree wherever the 15-bit
            // pixels do.
            let five = |v: u8| {
                let c = v >> 3;
                (c << 3) | (c >> 2)
            };
            let wide: Vec<u8> = rgba[..HIRES_W * rows * 4]
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|p| [five(p[0]), five(p[1]), five(p[2])])
                .collect();
            return Ok(Self {
                rgb: pair_means(&wide),
                hires: Some(wide),
            });
        }
        let ((x0, y0), s) =
            legaia_engine_ui::pause_menu::stage_transform(width as u32, height as u32);
        let (x0, y0, s) = (x0.max(0) as usize, y0.max(0) as usize, s as usize);
        if x0 + FRAME_W * s > width || y0 + FRAME_H * s > height || rgba.len() < width * height * 4
        {
            bail!(
                "engine capture {width}x{height} holds no {}x{} stage at scale {s}",
                FRAME_W,
                FRAME_H
            );
        }
        let rgba = &rgba[(y0 * width + x0) * 4..];
        let mut rgb = Vec::with_capacity(FRAME_W * FRAME_H * 3);
        for y in 0..FRAME_H {
            for x in 0..FRAME_W {
                let mut acc = [0u32; 3];
                for dy in 0..s {
                    for dx in 0..s {
                        let o = ((y * s + dy) * width + x * s + dx) * 4;
                        for c in 0..3 {
                            acc[c] += u32::from(rgba[o + c]);
                        }
                    }
                }
                for a in acc {
                    rgb.push((a / (s * s) as u32) as u8);
                }
            }
        }
        Ok(Self { rgb, hires: None })
    }

    /// Retail's displayed frame when the display scans 24-bit: three bytes per
    /// pixel packed through the 16-bit VRAM words.
    pub fn from_vram_display_24(vram: &[u8], rect: (u32, u32, u32, u32)) -> Option<Self> {
        let (x0, y0, w, h) = rect;
        if w as usize != FRAME_W || (h as usize) < FRAME_H || vram.len() != 1024 * 512 * 2 {
            return None;
        }
        let mut rgb = Vec::with_capacity(FRAME_W * FRAME_H * 3);
        for y in 0..FRAME_H {
            let vy = y0 as usize + y;
            if vy >= 512 {
                return None;
            }
            let row = (vy * 1024 + x0 as usize) * 2;
            rgb.extend_from_slice(vram.get(row..row + FRAME_W * 3)?);
        }
        Some(Self { rgb, hires: None })
    }

    /// A decoded movie frame, centred in the 240-line display (a `224`-line
    /// movie shows an 8-row band above it), compared over the top `224` rows.
    pub fn from_movie(rgba: &[u8], width: usize, height: usize) -> Self {
        let mut rgb = vec![0u8; FRAME_W * FRAME_H * 3];
        let top = 240usize.saturating_sub(height) / 2;
        for y in 0..FRAME_H.saturating_sub(top).min(height) {
            for x in 0..FRAME_W.min(width) {
                let (s, d) = ((y * width + x) * 4, ((y + top) * FRAME_W + x) * 3);
                if let Some(px) = rgba.get(s..s + 3) {
                    rgb[d..d + 3].copy_from_slice(px);
                }
            }
        }
        Self { rgb, hires: None }
    }

    fn px(&self, x: usize, y: usize) -> [u8; 3] {
        let o = (y * FRAME_W + x) * 3;
        [self.rgb[o], self.rgb[o + 1], self.rgb[o + 2]]
    }
}

/// The pixel comparison of one state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageScore {
    pub mae: f64,
    pub within: f64,
    /// Fraction of pixels whose three 5-bit channels equal retail's.
    #[serde(default)]
    pub exact: f64,
    /// Fraction of pixels with every 5-bit channel within one step of
    /// retail's.
    #[serde(default)]
    pub exact_step: f64,
    /// Fraction of pixels past one step whose retail colour stands on a
    /// neighbouring engine pixel ([`moved_share`]).
    #[serde(default)]
    pub moved: f64,
    /// Pixels `exact`, `step` and `moved` are shares of: the 320-wide
    /// frame's, or a 640-wide display's when both sides hold one
    /// ([`pixel_view`]). `0` in a report written before it, the 320-wide.
    #[serde(default)]
    pub pixels: u32,
    /// Retail frame's mean luma, for spotting a black / faded retail frame.
    pub retail_luma: f64,
    pub engine_luma: f64,
    pub note: String,
}

/// The card screen's info panel - the `No. N` tab, the location and play
/// time, and one column per member (face, name, `LV`, `HP`, `MP`) - in the
/// compared frame: `x 8..312`, `y 128..224`. The panel retail draws is
/// `(8, 136)` to `(312, 216)` with its tab above; the rect is the panel's
/// footprint, cut at the frame's 224-line foot.
pub const CARD_INFO_PANEL: (usize, usize, usize, usize) = (8, 128, 304, 96);

/// Per-pixel tolerance of [`panel_score`]: the largest channel difference a
/// pixel may show and still match, in 8-bit units.
pub const PANEL_PIXEL_TOLERANCE: u8 = 24;

/// The fraction of pixels inside `rect` whose every channel is within
/// [`PANEL_PIXEL_TOLERANCE`] of retail's.
///
/// A pixel test, not [`score`]'s block test: a 2D panel is drawn 1:1 on
/// the stage, so there is no rasteriser noise to forgive, and what goes
/// wrong on one - a numeral's outline in the wrong ink, a glyph one row
/// off, a face from the wrong tile - is a few pixels per cell, which an
/// `8 x 8` block mean absorbs.
pub fn panel_score(retail: &Frame, engine: &Frame, rect: (usize, usize, usize, usize)) -> f64 {
    let (x0, y0, w, h) = rect;
    let (x1, y1) = ((x0 + w).min(FRAME_W), (y0 + h).min(FRAME_H));
    let mut ok = 0usize;
    let mut n = 0usize;
    for y in y0..y1 {
        for x in x0..x1 {
            let (r, e) = (retail.px(x, y), engine.px(x, y));
            n += 1;
            if (0..3).all(|c| r[c].abs_diff(e[c]) <= PANEL_PIXEL_TOLERANCE) {
                ok += 1;
            }
        }
    }
    if n == 0 { 0.0 } else { ok as f64 / n as f64 }
}

/// [`ImageScore::exact`] and [`ImageScore::exact_step`] of a pair: the
/// fraction of pixels whose 5-bit channels are all retail's, and the fraction
/// with each within one step. Both sides are read as the 15-bit framebuffer
/// holds them, so an 8-bit expansion that differs in its low bits is no
/// difference; a frame off the accuracy mode is read the same way and means
/// less, since its box filter mixes pixels retail never mixed.
pub fn pixel_scores(retail: &Frame, engine: &Frame) -> (f64, f64) {
    let (mut same, mut step) = (0usize, 0usize);
    let (r, e, _) = pixel_view(retail, engine);
    if r == e && !r.is_empty() {
        return (1.0, 1.0);
    }
    let px = r.as_chunks::<3>().0;
    for (r, e) in px.iter().zip(e.as_chunks::<3>().0) {
        let d = (0..3)
            .map(|c| (r[c] >> 3).abs_diff(e[c] >> 3))
            .max()
            .unwrap_or(0);
        same += usize::from(d == 0);
        step += usize::from(d <= 1);
    }
    let n = px.len().max(1) as f64;
    (same as f64 / n, step as f64 / n)
}

/// The fraction of pixels more than one 5-bit step off whose retail colour
/// stands, within a step, on one of the eight engine pixels around them: an
/// edge or a texel a pixel out of place. The rest past `step` is a colour the
/// engine does not draw there at all. A flat area has matching neighbours by
/// chance, so the figure is an upper bound on displacement.
pub fn moved_share(retail: &Frame, engine: &Frame) -> f64 {
    let (rf, ef, w) = pixel_view(retail, engine);
    if rf == ef {
        return 0.0;
    }
    let h = hires_rows(rf.len().min(ef.len()), w);
    let at = |f: &[u8], x: usize, y: usize| {
        let o = (y * w + x) * 3;
        [f[o] >> 3, f[o + 1] >> 3, f[o + 2] >> 3]
    };
    let like = |a: [u8; 3], b: [u8; 3]| (0..3).all(|c| a[c].abs_diff(b[c]) <= 1);
    let mut moved = 0usize;
    for y in 0..h {
        for x in 0..w {
            let r = at(rf, x, y);
            if like(r, at(ef, x, y)) {
                continue;
            }
            let near = (y.saturating_sub(1)..=(y + 1).min(h - 1)).any(|ny| {
                (x.saturating_sub(1)..=(x + 1).min(w - 1)).any(|nx| like(r, at(ef, nx, ny)))
            });
            moved += usize::from(near);
        }
    }
    moved as f64 / (w * h).max(1) as f64
}

/// Mean BT.601 luma of a frame.
pub fn luma(f: &Frame) -> f64 {
    let mut s = 0.0;
    for p in f.rgb.as_chunks::<3>().0 {
        s += 0.299 * f64::from(p[0]) + 0.587 * f64::from(p[1]) + 0.114 * f64::from(p[2]);
    }
    s / (FRAME_W * FRAME_H) as f64
}

/// The mean difference of the two frames' bytes.
fn mean_abs(retail: &Frame, engine: &Frame) -> f64 {
    let mut abs = 0u64;
    for (a, b) in retail.rgb.iter().zip(&engine.rgb) {
        abs += u64::from(a.abs_diff(*b));
    }
    abs as f64 / retail.rgb.len() as f64
}

/// The share of `BLOCK x BLOCK` blocks whose mean colours stand within
/// [`BLOCK_TOLERANCE`] of each other.
fn blocks_within(retail: &Frame, engine: &Frame) -> f64 {
    let (bw, bh) = (FRAME_W / BLOCK, FRAME_H / BLOCK);
    // Each block's difference of sums, a row of blocks at a time.
    let mut ok = 0usize;
    let band = BLOCK * FRAME_W * 3;
    for (r, e) in retail
        .rgb
        .chunks_exact(band)
        .zip(engine.rgb.chunks_exact(band))
        .take(bh)
    {
        let mut diff = [[0i32; 3]; FRAME_W / BLOCK];
        let rows = |f| <[u8]>::as_chunks::<{ FRAME_W * 3 }>(f).0;
        for (r, e) in rows(r).iter().zip(rows(e)) {
            let cells = |f| <[u8]>::as_chunks::<{ BLOCK * 3 }>(f).0;
            for (d, (r, e)) in diff.iter_mut().zip(cells(r).iter().zip(cells(e))) {
                for (r, e) in r.as_chunks::<3>().0.iter().zip(e.as_chunks::<3>().0) {
                    for c in 0..3 {
                        d[c] += i32::from(r[c]) - i32::from(e[c]);
                    }
                }
            }
        }
        let n = (BLOCK * BLOCK) as f64;
        ok += diff
            .iter()
            .filter(|d| {
                d.iter()
                    .all(|&d| (f64::from(d) / n).abs() <= BLOCK_TOLERANCE)
            })
            .count();
    }
    ok as f64 / (bw * bh) as f64
}

/// Score an engine frame against retail's.
pub fn score(retail: &Frame, engine: &Frame) -> ImageScore {
    // Most of a film's pairs are one picture: every sum below is then known.
    let same = retail == engine;
    let (mae, within) = if same {
        (0.0, 1.0)
    } else {
        (mean_abs(retail, engine), blocks_within(retail, engine))
    };
    let rl = luma(retail);
    let el = if same { rl } else { luma(engine) };
    let note = if rl < DARK_LUMA {
        "retail frame is near-black".to_string()
    } else if el < DARK_LUMA {
        "engine frame is near-black".to_string()
    } else {
        String::new()
    };
    let (exact, exact_step) = pixel_scores(retail, engine);
    ImageScore {
        mae,
        within,
        exact,
        exact_step,
        moved: moved_share(retail, engine),
        pixels: {
            let (r, e, w) = pixel_view(retail, engine);
            (w * hires_rows(r.len().min(e.len()), w)) as u32
        },
        retail_luma: rl,
        engine_luma: el,
        note,
    }
}

impl ImageScore {
    /// The image channel's detail line: every number of the score and the
    /// note, in the order the report's readers parse them.
    pub fn detail(&self) -> String {
        format!(
            "mae={:.1} within={:.3} exact={:.4} step={:.4} moved={:.4} ({})",
            self.mae, self.within, self.exact, self.exact_step, self.moved, self.note
        )
    }

    /// The loss split the films carry, in pixels of the frame: colour
    /// arithmetic (`step - exact`), placement (`moved`) and the rest, a colour
    /// the engine does not draw there. The three add up to the pixels that differ.
    pub fn loss_split(&self) -> [u32; 3] {
        let n = if self.pixels == 0 {
            (FRAME_W * FRAME_H) as u32
        } else {
            self.pixels
        };
        let px = |share: f64| (share * f64::from(n)).round() as u32;
        let (colour, moved) = (px(self.exact_step - self.exact), px(self.moved));
        let differing = px(1.0 - self.exact);
        [
            colour,
            moved,
            differing.saturating_sub(colour).saturating_sub(moved),
        ]
    }
}

/// The engine's panel of a side-by-side report image (retail, engine,
/// difference), as RGBA rows with the panel's width and height; `None` when
/// the file is missing or unreadable.
pub(crate) fn engine_panel_rgba_sized(path: &Path) -> Option<(Vec<u8>, (usize, usize))> {
    let (rgba, w, h) = read_png_rgba(path).ok()?;
    let panel = w / 3;
    let mut out = Vec::with_capacity(panel * h * 4);
    for row in rgba.chunks_exact(w * 4) {
        out.extend_from_slice(&row[panel * 4..panel * 2 * 4]);
    }
    Some((out, (panel, h)))
}

fn read_png_rgba(path: &Path) -> Result<(Vec<u8>, usize, usize)> {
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
    buf.truncate(info.buffer_size());
    let (w, h) = (info.width as usize, info.height as usize);
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        other => bail!("unsupported PNG colour type {other:?}"),
    };
    Ok((rgba, w, h))
}

/// How the `play-window` child enters the scene.
#[derive(Clone, Copy)]
pub enum FrameEntry<'a> {
    /// A card-load resume of the retail save (`--resume-save`), the order
    /// the headless channels seed with ([`legaia_engine_session::native::NativeSession::resume_save`]):
    /// the save's scene entered at the save's position with no free-roam
    /// picker staging, then the world hydrated from the save. Live NPCs
    /// stay on, as in the headless session: a placement's script runs only
    /// while its actor is engaged, so an idle resume holds the seat.
    Resume(&'a legaia_save::SaveFile),
    /// The `--scene` door entry, with these system-flag bits raised before
    /// it (`--set-flag`) so the entry scripts branch on retail's flags. The
    /// battle half falls back to it when a state's save window does not lift;
    /// otherwise it resumes like the field half and `--battle` forces the
    /// fight off the resumed scene.
    Door(&'a [u16]),
}

/// Render the engine's frame for a seated field state through `play-window`.
///
/// The child runs from a scratch directory under `out_dir` (the window
/// resolves its options file and save directory against its cwd), resumes
/// the retail save through `--resume-save` (a scratch LGSF file carrying
/// `scene` as its resume point), is seated on retail's `(x, z)` through
/// `LEGAIA_SEAT` - the same seat the headless channels take after their
/// resume - and captures at [`CAPTURE_TICK`]. `hud_countdown` is retail's
/// field party HUD countdown in the state (`_DAT_801F348C`), handed to the
/// child as `LEGAIA_HUD_COUNTDOWN` so the idle readout's phase matches the
/// retail instant rather than the settle window's length. `camera_block` is
/// the state's camera parameter block, handed over as
/// `LEGAIA_SEAT_CAMERA_BLOCK` so the seat's snap composes from it, and
/// `seat_focus` retail's focus pair when it is not on the player, handed
/// over as `LEGAIA_SEAT_FOCUS` (see `RetailObs::seat_focus`). `extra_env` is
/// passed through as is (`LEGAIA_SEAT_LATCHES`).
#[allow(clippy::too_many_arguments)]
pub fn engine_frame(
    exe: &Path,
    extracted: &Path,
    scene: &str,
    x: i16,
    z: i16,
    out_dir: Option<&Path>,
    label: &str,
    save: &legaia_save::SaveFile,
    hud_countdown: Option<i16>,
    camera_block: Option<&legaia_engine_field::camera_zone::CameraZoneConfig>,
    seat_focus: Option<[i32; 2]>,
    extra_env: &[(&str, String)],
) -> Result<Frame> {
    let env: Vec<(&str, String)> = hud_countdown
        .map(|n| ("LEGAIA_HUD_COUNTDOWN", n.to_string()))
        .into_iter()
        .chain(camera_block.map(|b| {
            (
                "LEGAIA_SEAT_CAMERA_BLOCK",
                legaia_engine_capture::field_seeds::camera_block_env(b),
            )
        }))
        .chain(seat_focus.map(|[fx, fz]| ("LEGAIA_SEAT_FOCUS", format!("{fx},{fz}"))))
        .chain(extra_env.iter().cloned())
        .collect();
    engine_frame_with(
        exe,
        extracted,
        scene,
        Some((x, z)),
        &[],
        &env,
        CAPTURE_TICK,
        out_dir,
        label,
        FrameEntry::Resume(save),
    )
}

/// [`engine_frame`] with the seat optional, extra `play-window` arguments
/// (the battle half passes `--battle <row>` / `--party`), and the capture
/// tick and the entry chosen by the caller, plus extra environment for the
/// child (the battle half's `LEGAIA_BATTLE_STAGE`).
///
/// Under [`draw_looks`] the same child draws the smoke tier's frames of the
/// tick. A look it did not write has a child of its own, as a run in that mode
/// has.
#[allow(clippy::too_many_arguments)]
pub fn engine_frame_with(
    exe: &Path,
    extracted: &Path,
    scene: &str,
    seat: Option<(i16, i16)>,
    extra: &[String],
    env: &[(&str, String)],
    tick: u64,
    out_dir: Option<&Path>,
    label: &str,
    entry: FrameEntry<'_>,
) -> Result<Frame> {
    let looks: Vec<_> = out_dir.into_iter().flat_map(looks_of).collect();
    let mut list = String::new();
    for (_, name, dir) in &looks {
        let shot = work_dir(Some(dir)).join(format!("{label}.png"));
        std::fs::create_dir_all(work_dir(Some(dir)))?;
        let _ = std::fs::remove_file(&shot);
        let sep = if list.is_empty() { "" } else { ";" };
        list.push_str(&format!("{sep}{name}={}", shot.display()));
    }
    let mut own = env.to_vec();
    if !list.is_empty() {
        own.push(("LEGAIA_CAPTURE_LOOKS", list));
    }
    let mut settled = Vec::new();
    let frame = child_frame(
        frame_render(),
        exe,
        extracted,
        scene,
        seat,
        extra,
        &own,
        &mut settled,
        tick,
        out_dir,
        label,
        entry,
    )?;
    for (mode, name, dir) in &looks {
        if work_dir(Some(dir)).join(format!("{label}.png")).exists() {
            continue;
        }
        eprintln!("retail-compare: {label}: {name} drawn by a child of its own");
        // The child starts with the rescues the state needed.
        if let Err(e) = child_frame(
            *mode,
            exe,
            extracted,
            scene,
            seat,
            extra,
            env,
            &mut settled.clone(),
            tick,
            Some(dir),
            label,
            entry,
        ) {
            eprintln!("retail-compare: {label}: {name}: {e:#}");
        }
    }
    Ok(frame)
}

/// What a child's rescues set on the command, [`child_frame`]'s `settled`. Not
/// the retake's tick: two looks can reach one state on different ticks
/// (`cort_mystic_circle_mid_cast`: 694 in the accuracy look, 675 in the others),
/// so each look's child names its own.
const SETTLED: [&str; 2] = ["LEGAIA_BATTLE_STRIKE_AIM", "LEGAIA_BATTLE_PARTY_STEP"];

/// One `play-window` child drawing in `render`, and its retakes. `settled` is
/// taken onto the command, and left holding what the run that drew the frame
/// had of [`SETTLED`], so another look's child does not search for them again.
#[allow(clippy::too_many_arguments)]
fn child_frame(
    render: FrameRender,
    exe: &Path,
    extracted: &Path,
    scene: &str,
    seat: Option<(i16, i16)>,
    extra: &[String],
    env: &[(&str, String)],
    settled: &mut Vec<(&'static str, std::ffi::OsString)>,
    tick: u64,
    out_dir: Option<&Path>,
    label: &str,
    entry: FrameEntry<'_>,
) -> Result<Frame> {
    let work = work_dir(out_dir);
    std::fs::create_dir_all(&work)?;
    // The child reads its options from the work directory. An empty file
    // gives it the defaults, so a file a previous run left cannot reach this
    // one; `--retail` below pins every fidelity knob over them.
    std::fs::write(work.join("legaia-options.toml"), "")?;
    let shot = work.join(format!("{label}.png"));
    let _ = std::fs::remove_file(&shot);
    let extracted = std::fs::canonicalize(extracted)?;
    let mut cmd = Command::new(exe);
    cmd.current_dir(&work);
    if let Some((x, z)) = seat {
        cmd.env("LEGAIA_SEAT", format!("{x},{z}"));
    }
    for (k, v) in env {
        cmd.env(k, v);
    }
    // Diagnostic: a field or overworld child's whole seat, as handed over
    // (a battle child's prints in `battle_run`).
    if std::env::var_os("LEGAIA_RC_CHILD_ENV").is_some() {
        eprintln!("[rc-env] {label}: {env:?}");
    }
    // Diagnostic: `LEGAIA_RC_ENV_OVERRIDE="K=V;K=V"` replaces (or, with an
    // empty value, removes) seat variables over the computed seat, to test
    // which one moves a frame without editing the seat code. `{label}` in a
    // value is the state's label, so a run of many states under one setting
    // writes a diagnostic file each.
    if let Ok(over) = std::env::var("LEGAIA_RC_ENV_OVERRIDE") {
        for (k, v) in parse_env_override(&over) {
            if v.is_empty() {
                cmd.env_remove(k);
            } else {
                cmd.env(k, v.replace("{label}", label));
            }
        }
    }
    // The comparison is against retail, so the child runs `--retail`: every
    // presentation enhancement the window defaults on stays off (the
    // volumetric ground fog, enhanced lighting, the camera-occlusion fade,
    // the scene-entry VDF pulse) and the persisted options are pinned - the
    // retail vantage over the interactive `Far`, and no photosensitivity slew
    // on the ambient CLUT cyclers. `LaunchFidelity::retail` is the list. The
    // accuracy mode adds `--psx-render`: the frame drawn at the display's own
    // 320x240 with retail's snap and dither (`FrameRender`).
    let pcsx_redux = CAPTURE_EMULATOR.with(|c| c.get()) == "pcsx-redux";
    if render == FrameRender::Psx && pcsx_redux {
        cmd.env("LEGAIA_PSX_CAPTURE_RASTER", "pcsx-redux");
    }
    // A capture's frames ran on its emulator's CD response time: a voice
    // clip's stop watch took two thirds of the CPU on PCSX-Redux, about a
    // fifth on Mednafen and a sixteenth on a console
    // (`WorldToggles::battle_cd_timing`). The play window seats a console's
    // for battle and field alike (`play_cd_timing`), so the child keeps the
    // capture's own: a PCSX-Redux capture's whatever the parent named, a
    // Mednafen capture's unless the parent named one, and PCSX-Redux's, the
    // engine's own, for a frame no capture names.
    let mednafen = CAPTURE_EMULATOR.with(|c| c.get()) == "mednafen";
    let capture_timing = if mednafen { "mednafen" } else { "pcsx-redux" };
    for var in ["LEGAIA_BATTLE_CD_TIMING", "LEGAIA_FIELD_CD_TIMING"] {
        if pcsx_redux || std::env::var_os(var).is_none() {
            cmd.env(var, capture_timing);
        }
    }
    // The harvests ran on PCSX-Redux's recompiler, whose clip polls take a
    // slightly smaller share of a frame than its interpreter's
    // (`CastFxState::recompiler_seat`). A film names its own core
    // (`cast-sequence.py`), and a sound run keeps the default.
    if pcsx_redux && std::env::var_os("LEGAIA_DIAG_AUDIO_WAV").is_none() {
        cmd.env("LEGAIA_SEAT_RECOMPILER", "1");
    }
    cmd.env("LEGAIA_CAPTURE_NO_PRESENT", "1");
    // One picture draws with a few of the pipelines: the child builds those as
    // it comes to them, and does not warm up the rest.
    if std::env::var_os("LEGAIA_DIAG_PIPELINE_THREADS").is_none() {
        cmd.env("LEGAIA_DIAG_PIPELINE_THREADS", "0");
    }
    cmd.args(["play-window", "--no-audio"])
        .args(render.child_args())
        .args(["--scene", scene])
        .args(extra)
        .arg("--extracted-root")
        .arg(&extracted)
        .arg("--screenshot")
        .arg(&shot)
        .args(["--screenshot-tick", &tick.to_string()]);
    match entry {
        FrameEntry::Resume(save) => {
            let file = work.join(format!("{label}.lgsf"));
            let resume = legaia_save::SaveResume {
                scene: scene.to_string(),
                location: String::new(),
            };
            std::fs::write(&file, save.write_with_resume(&resume))
                .with_context(|| format!("write {}", file.display()))?;
            cmd.arg("--resume-save").arg(&file);
            cmd.env("LEGAIA_SEAT_STATE_PHASE", "1");
        }
        FrameEntry::Door(flags) => {
            cmd.args(
                flags
                    .iter()
                    .flat_map(|f| ["--set-flag".to_string(), f.to_string()]),
            );
        }
    }
    cmd.envs(settled.iter().map(|(k, v)| (k, v)));
    if std::env::var_os("LEGAIA_RC_CHILD_CMD").is_some() {
        eprintln!("[rc-cmd] {cmd:?}");
    }
    let retake = shot.with_extension("retake");
    let _ = std::fs::remove_file(&retake);
    // `output_retrying_startup_race`: a child that dies of SIGSEGV before its
    // event loop opens hit libXi's first-use race, not a capture defect.
    let mut out = crate::window_child::output_retrying_startup_race(&mut cmd, label)
        .context("spawn play-window")?;
    // A child that names an earlier tick (`LEGAIA_CAPTURE_DISPLAY_LAG`: the
    // frame retail's display shows) is run again and takes its frame there;
    // the child is tick-locked, so the re-run walks the same frames.
    // Its second line, when present, is the framing the battle camera armed
    // on the gate tick, which the re-run's glide alignment tests retail's
    // endpoints against (`LEGAIA_BATTLE_CAM_GATE_TARGET`).
    let note = std::fs::read_to_string(&retake).unwrap_or_default();
    let mut lines = note.lines();
    if let Some(t) = lines.next().and_then(|t| t.trim().parse::<u64>().ok()) {
        let _ = std::fs::remove_file(&retake);
        let _ = std::fs::remove_file(&shot);
        cmd.env("LEGAIA_DIAG_CAPTURE_TICK", t.to_string());
        if let Some(target) = lines.next().map(str::trim).filter(|l| !l.is_empty()) {
            cmd.env("LEGAIA_BATTLE_CAM_GATE_TARGET", target);
        }
        // A film's seed reads the command alone (`cast-sequence.py`), which is
        // whole here: the re-run would only take the picture.
        if std::env::var_os("LEGAIA_DIAG_RC_SEED_ONLY").is_none() {
            out = crate::window_child::output_retrying_startup_race(&mut cmd, label)
                .context("spawn play-window")?;
        }
    }
    // A strike whose walk the ring's pace never brings to the capture's gate
    // parks in `0x19` to the deadline (`battle_map03_death_trigger_strike`). The
    // frame still measures the state at the default step, and the note says so.
    //
    // A monster strike whose every turn the replay aimed elsewhere misses the
    // gate the same way; the rescue aims the striker's physical turns at the
    // capture's target (`LEGAIA_BATTLE_STRIKE_AIM`, harness only), first at
    // the party's step, then at the default one.
    let missed = |out: &std::process::Output| {
        !out.status.success() && String::from_utf8_lossy(&out.stderr).contains("phase gate not met")
    };
    if missed(&out) && std::env::var_os("LEGAIA_BATTLE_STRIKE_AIM").is_none() {
        eprintln!("retail-compare: {label}: gate not met; strike aimed at the capture's target");
        cmd.env("LEGAIA_BATTLE_STRIKE_AIM", "1");
        out = crate::window_child::output_retrying_startup_race(&mut cmd, label)
            .context("spawn play-window")?;
        if missed(&out) {
            cmd.env_remove("LEGAIA_BATTLE_STRIKE_AIM");
        }
    }
    if missed(&out) && std::env::var_os("LEGAIA_BATTLE_PARTY_STEP").is_none() {
        eprintln!("retail-compare: {label}: gate not met at the party's step; default step");
        cmd.env("LEGAIA_BATTLE_PARTY_STEP", "0");
        out = crate::window_child::output_retrying_startup_race(&mut cmd, label)
            .context("spawn play-window")?;
        if missed(&out) && std::env::var_os("LEGAIA_BATTLE_STRIKE_AIM").is_none() {
            eprintln!("retail-compare: {label}: default step, strike aimed");
            cmd.env("LEGAIA_BATTLE_STRIKE_AIM", "1");
            out = crate::window_child::output_retrying_startup_race(&mut cmd, label)
                .context("spawn play-window")?;
        }
    }
    settled.clear();
    for (k, v) in cmd.get_envs() {
        if let (Some(&k), Some(v)) = (SETTLED.iter().find(|&&s| k == s), v) {
            settled.push((k, v.to_owned()));
        }
    }
    let retries = String::from_utf8_lossy(&out.stderr)
        .lines()
        .filter(|l| l.contains("screenshot readback"))
        .count();
    if retries > 0 {
        eprintln!(
            "retail-compare: {label}: {retries} screenshot readback(s) disagreed and were re-read"
        );
    }
    // `LEGAIA_RC_CHILD_LOG=1` keeps the child's stderr beside its frame, for
    // the trace hooks the capture gates carry, and the child's environment
    // and arguments beside that, so a frame can be re-run by hand.
    if std::env::var_os("LEGAIA_RC_CHILD_LOG").is_some() {
        let _ = std::fs::write(shot.with_extension("stderr.log"), &out.stderr);
        let mut line = format!("cd '{}' && ", work.display());
        for (k, v) in cmd.get_envs() {
            if let Some(v) = v {
                line.push_str(&format!(
                    "{}='{}' ",
                    k.to_string_lossy(),
                    v.to_string_lossy()
                ));
            }
        }
        line.push_str(&exe.display().to_string());
        for a in cmd.get_args() {
            line.push_str(&format!(" '{}'", a.to_string_lossy()));
        }
        line.push('\n');
        let _ = std::fs::write(shot.with_extension("cmd.sh"), line);
    }
    if !shot.exists() {
        let tail: String = String::from_utf8_lossy(&out.stderr)
            .lines()
            .rev()
            .take(3)
            .collect::<Vec<_>>()
            .join(" | ");
        bail!(
            "play-window wrote no screenshot (status {}): {tail}",
            out.status
        );
    }
    let (rgba, w, h) = read_png_rgba(&shot)?;
    if (w, h) != render.capture_size() {
        let (ew, eh) = render.capture_size();
        eprintln!("retail-compare: {label}: play-window captured at {w}x{h}, not {ew}x{eh}");
    }
    Frame::from_engine_capture(&rgba, w, h)
}

/// The scratch directory the `play-window` child runs in.
pub fn work_dir(out_dir: Option<&Path>) -> PathBuf {
    out_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(|| std::env::temp_dir().join("legaia-retail-compare"))
        .join("engine")
}

/// Write a state's side-by-side picture into the report directory `out`, and
/// each look's into its own directory under it ([`draw_looks`]).
pub fn write_report_frames(out: &Path, label: &str, retail: &Frame, engine: &Frame) {
    let name = format!("{label}.png");
    let _ = write_side_by_side(&out.join(&name), retail, engine);
    for (_, _, dir) in looks_of(out) {
        let drawn = read_png_rgba(&work_dir(Some(&dir)).join(&name))
            .and_then(|(rgba, w, h)| Frame::from_engine_capture(&rgba, w, h));
        if let Ok(f) = drawn {
            let _ = write_side_by_side(&dir.join(&name), retail, &f);
        }
    }
}

/// [`write_report_frames`] of a frame no look changes (a movie's).
pub fn write_movie_frames(out: &Path, label: &str, retail: &Frame, engine: &Frame) {
    let name = format!("{label}.png");
    for dir in std::iter::once(out.to_path_buf()).chain(looks_of(out).map(|(_, _, d)| d)) {
        let _ = write_side_by_side(&dir.join(&name), retail, engine);
    }
}

/// Write `retail | engine | |diff|` as one PNG for a human reader.
///
/// The panels are what the pixel channels compared ([`pixel_view`]): a
/// 640-wide display's when both sides hold one, so each panel is that wide.
pub fn write_side_by_side(path: &Path, retail: &Frame, engine: &Frame) -> Result<()> {
    let (rf, ef, fw) = pixel_view(retail, engine);
    let fh = hires_rows(rf.len().min(ef.len()), fw);
    let at = |f: &[u8], x: usize, y: usize| {
        let o = (y * fw + x) * 3;
        [f[o], f[o + 1], f[o + 2]]
    };
    let w = fw * 3;
    let mut rgb = Vec::with_capacity(w * fh * 3);
    for y in 0..fh {
        for x in 0..fw {
            rgb.extend_from_slice(&at(rf, x, y));
        }
        for x in 0..fw {
            rgb.extend_from_slice(&at(ef, x, y));
        }
        for x in 0..fw {
            let (r, e) = (at(rf, x, y), at(ef, x, y));
            let d = (0..3).map(|c| r[c].abs_diff(e[c])).max().unwrap_or(0);
            let v = d.saturating_mul(2);
            rgb.extend_from_slice(&[v, v, v]);
        }
    }
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p)?;
    }
    let file = std::fs::File::create(path)?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, fh as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&rgb)?;
    Ok(())
}

/// Split a `LEGAIA_RC_ENV_OVERRIDE` value into `(key, value)` pairs.
///
/// Entries are `K=V` joined by `;` or newlines, but a `;` only ends an entry
/// when the text after it opens another assignment (`NAME=`, `NAME` an
/// identifier). Seat values are themselves `;`-joined lists
/// (`LEGAIA_SEAT_DANCE_PROPS="3:12:1;4:0:1"`), so splitting on every `;` would
/// keep the first list element and silently drop the rest. A trailing `;`
/// is a separator.
pub fn parse_env_override(over: &str) -> Vec<(&str, &str)> {
    fn opens_assignment(rest: &str) -> bool {
        let Some((k, _)) = rest.split_once('=') else {
            return false;
        };
        let mut c = k.chars();
        matches!(c.next(), Some(ch) if ch.is_ascii_alphabetic() || ch == '_')
            && c.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    }
    let mut entries = Vec::new();
    for line in over.lines() {
        let mut start = 0;
        for (i, _) in line.match_indices(';') {
            let rest = line[i + 1..].trim_start();
            if rest.is_empty() || opens_assignment(rest) {
                entries.push(&line[start..i]);
                start = i + 1;
            }
        }
        entries.push(&line[start..]);
    }
    entries
        .into_iter()
        .map(str::trim)
        .filter_map(|kv| kv.split_once('='))
        .filter(|(k, _)| !k.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_override_keeps_semicolon_lists_whole() {
        assert_eq!(
            parse_env_override("LEGAIA_SEAT_DANCE_PROPS=3:12:1;4:0:1;LEGAIA_SEAT=;B=2"),
            vec![
                ("LEGAIA_SEAT_DANCE_PROPS", "3:12:1;4:0:1"),
                ("LEGAIA_SEAT", ""),
                ("B", "2"),
            ]
        );
        assert_eq!(
            parse_env_override("A=1;2\nB=x;y=z;C=3;"),
            vec![("A", "1;2"), ("B", "x"), ("y", "z"), ("C", "3")]
        );
    }

    fn solid(v: u8) -> Frame {
        Frame {
            rgb: vec![v; FRAME_W * FRAME_H * 3],
            hires: None,
        }
    }

    /// The block sums taken a band at a time are the ones taken a block at a
    /// time, on frames whose blocks fall both sides of the tolerance.
    #[test]
    fn the_banded_block_sums_are_each_blocks_own() {
        let noise = |mut n: u32, spread: u32| {
            let mut f = solid(0);
            for v in &mut f.rgb {
                n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                *v = (100 + (n >> 16) % spread) as u8;
            }
            f
        };
        let (r, mut e) = (noise(1, 60), noise(2, 60));
        for (i, v) in e.rgb.iter_mut().enumerate() {
            *v = v.saturating_add((i / 997 % 48) as u8);
        }
        let mut ok = 0;
        for by in 0..FRAME_H / BLOCK {
            for bx in 0..FRAME_W / BLOCK {
                let mut d = [0f64; 3];
                for y in by * BLOCK..(by + 1) * BLOCK {
                    for x in bx * BLOCK..(bx + 1) * BLOCK {
                        for (c, d) in d.iter_mut().enumerate() {
                            let o = (y * FRAME_W + x) * 3 + c;
                            *d += f64::from(r.rgb[o]) - f64::from(e.rgb[o]);
                        }
                    }
                }
                let n = (BLOCK * BLOCK) as f64;
                ok += usize::from(d.iter().all(|d| (d / n).abs() <= BLOCK_TOLERANCE));
            }
        }
        let blocks = (FRAME_W / BLOCK) * (FRAME_H / BLOCK);
        assert!(ok > 0 && ok < blocks, "{ok} of {blocks} blocks within");
        assert_eq!(score(&r, &e).within, ok as f64 / blocks as f64);
    }

    #[test]
    fn identical_frames_score_one() {
        let s = score(&solid(100), &solid(100));
        assert_eq!(s.within, 1.0);
        assert_eq!(s.mae, 0.0);
        assert_eq!((s.exact, s.exact_step, s.moved), (1.0, 1.0, 0.0));
        assert_eq!(s.engine_luma, luma(&solid(100)));
    }

    /// The panel test counts pixels, so a few off pixels inside the panel
    /// move it where the block test does not, and pixels outside the rect
    /// do not move it at all.
    #[test]
    fn the_panel_score_counts_pixels_inside_its_rect() {
        let rect = CARD_INFO_PANEL;
        assert_eq!(panel_score(&solid(100), &solid(124), rect), 1.0);
        assert_eq!(panel_score(&solid(100), &solid(125), rect), 0.0);
        let mut e = solid(100);
        // One wrong pixel inside the panel, one outside it.
        for (x, y) in [(rect.0 + 3, rect.1 + 3), (0, 0)] {
            let o = (y * FRAME_W + x) * 3;
            e.rgb[o..o + 3].copy_from_slice(&[0, 0, 0]);
        }
        let n = (rect.2 * rect.3) as f64;
        assert_eq!(panel_score(&solid(100), &e, rect), (n - 1.0) / n);
        assert_eq!(score(&solid(100), &e).within, 1.0);
    }

    /// The block score's ceiling is not an identical picture: a frame whose
    /// every pixel is three 5-bit steps off still scores one.
    #[test]
    fn a_block_score_of_one_is_not_an_exact_frame() {
        let s = score(&solid(96), &solid(120));
        assert_eq!((s.within, s.exact, s.exact_step), (1.0, 0.0, 0.0));
        // One 5-bit step; then the same 5-bit word under another expansion.
        let s = score(&solid(96), &solid(104));
        assert_eq!((s.exact, s.exact_step), (0.0, 1.0));
        let s = score(&solid(96), &solid(99));
        assert_eq!((s.exact, s.exact_step), (1.0, 1.0));
        // One pixel is one pixel.
        let mut e = solid(96);
        e.rgb[0] = 0;
        let n = (FRAME_W * FRAME_H) as f64;
        let s = score(&solid(96), &e);
        assert_eq!((s.within, s.exact), (1.0, (n - 1.0) / n));
    }

    /// The split adds up to the pixels that differ, one bucket a pixel.
    #[test]
    fn the_loss_split_files_each_differing_pixel_once() {
        let r = solid(96);
        let mut e = solid(96);
        let mut put = |x: usize, y: usize, v: u8| {
            let o = (y * FRAME_W + x) * 3;
            e.rgb[o..o + 3].fill(v);
        };
        // A step off; far off beside retail's colour.
        put(10, 10, 104);
        put(20, 20, 200);
        // A 3 x 3 patch far off: its middle has no neighbour like retail's.
        for (x, y) in (0..9).map(|i| (40 + i % 3, 40 + i / 3)) {
            put(x, y, 200);
        }
        assert_eq!(score(&r, &e).loss_split(), [1, 9, 1]);
        assert_eq!(score(&r, &r).loss_split(), [0, 0, 0]);
    }

    #[test]
    fn the_block_tolerance_is_inclusive_and_bounded() {
        assert_eq!(score(&solid(100), &solid(124)).within, 1.0);
        assert_eq!(score(&solid(100), &solid(125)).within, 0.0);
    }

    #[test]
    fn engine_capture_box_filters_by_the_integer_scale() {
        // A 3x capture whose top 672 rows are grey 90 and whose tail is
        // white: the tail is outside retail's draw area and must not leak.
        let (w, h) = (960usize, 720usize);
        let mut rgba = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let o = (y * w + x) * 4;
                let v = if y < 672 { 90 } else { 255 };
                rgba[o..o + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        let f = Frame::from_engine_capture(&rgba, w, h).unwrap();
        assert!(f.rgb.iter().all(|&v| v == 90));
    }

    /// The accuracy mode's capture is the native frame: compared pixel for
    /// pixel, the rows under the draw area left out.
    #[test]
    fn a_native_capture_is_compared_one_to_one() {
        let (w, h) = FrameRender::Psx.capture_size();
        let mut rgba = vec![255u8; w * h * 4];
        for (i, px) in rgba
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .enumerate()
            .take(FRAME_W * FRAME_H)
        {
            let x = (i % FRAME_W) as u8;
            px.copy_from_slice(&[x, 7, 9, 255]);
        }
        let f = Frame::from_engine_capture(&rgba, w, h).unwrap();
        assert_eq!(f.px(5, 0), [5, 7, 9]);
        assert_eq!(f.px(200, FRAME_H - 1), [200, 7, 9]);
        assert_eq!(FrameRender::Psx.child_args(), &["--retail", "--psx-render"]);
    }

    /// The slot machine's 640-wide display, captured at its own size, is
    /// compared with retail's pixel for pixel: two identical displays score
    /// every pixel, and a pair swapped inside one pair mean is two pixels lost.
    #[test]
    fn a_640x480_capture_reads_as_the_boot_display_whole() {
        let (w, h) = (HIRES_W, HIRES_TALL_H);
        let mut vram = vec![0u8; 1024 * 512 * 2];
        let mut rgba = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let word = ((x + 3 * y) % 32) as u16 | ((((y / 5) % 32) as u16) << 10);
                let o = (y * 1024 + x) * 2;
                vram[o..o + 2].copy_from_slice(&word.to_le_bytes());
                let c = |s: u16| ((((word >> s) & 31) << 3) | 2) as u8;
                rgba[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&[
                    c(0),
                    c(5),
                    c(10),
                    255,
                ]);
            }
        }
        let retail = Frame::from_vram_display_hires(&vram, (0, 0, w as u32, h as u32)).unwrap();
        let engine = Frame::from_engine_capture(&rgba, w, h).unwrap();
        assert_eq!(retail.hires.as_ref().map(Vec::len), Some(w * h * 3));
        assert_eq!(retail.rgb.len(), FRAME_W * FRAME_H * 3);
        assert!(retail.rgb == engine.rgb && retail.hires == engine.hires);
        let s = score(&retail, &engine);
        assert_eq!((s.exact, s.pixels), (1.0, (w * h) as u32));
        // A pixel below the 224-row frame counts too.
        let mut off = engine.clone();
        let o = (400 * w + 10) * 3;
        off.hires.as_mut().unwrap()[o] ^= 0x80;
        assert_eq!(score(&retail, &off).exact, 1.0 - 1.0 / (w * h) as f64);
    }

    #[test]
    fn a_640_wide_capture_reads_as_the_hires_display() {
        let (w, h) = (FRAME_W * 2, 240usize);
        let mut vram = vec![0u8; 1024 * 512 * 2];
        let mut rgba = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let word = ((x * 7 + y) % 32) as u16 | ((((x / 3) % 32) as u16) << 5) | (31 << 10);
                let o = (y * 1024 + x) * 2;
                vram[o..o + 2].copy_from_slice(&word.to_le_bytes());
                // The engine's bytes: the 5-bit value in the high bits, any low bits.
                let c = |s: u16| ((((word >> s) & 31) << 3) | 5) as u8;
                rgba[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&[
                    c(0),
                    c(5),
                    c(10),
                    255,
                ]);
            }
        }
        let retail = Frame::from_vram_display_hires(&vram, (0, 0, w as u32, h as u32)).unwrap();
        let engine = Frame::from_engine_capture(&rgba, w, h).unwrap();
        assert!(retail.rgb == engine.rgb && retail.hires == engine.hires);
        let s = score(&retail, &engine);
        assert_eq!((s.exact, s.pixels), (1.0, (HIRES_W * FRAME_H) as u32));
        // Two pixels of one pair swapped: the pair mean is the same, the
        // display is not, and the pixel channels count both.
        let o = (3 * w + 10) * 4;
        let (a, b) = (rgba[o], rgba[o + 4]);
        assert_ne!(a >> 3, b >> 3);
        rgba[o] = b;
        rgba[o + 4] = a;
        let swapped = Frame::from_engine_capture(&rgba, w, h).unwrap();
        assert!(swapped.rgb == retail.rgb);
        let s = score(&retail, &swapped);
        assert_eq!(s.loss_split().iter().sum::<u32>(), 2);
    }

    /// A surface taller than the 3x stage centres it; the band above it is
    /// the window's clear, not the frame.
    #[test]
    fn engine_capture_reads_the_centred_stage() {
        let (w, h) = (960usize, 730usize);
        let mut rgba = vec![0u8; w * h * 4];
        for y in 5..5 + 672 {
            for x in 0..w {
                let o = (y * w + x) * 4;
                rgba[o..o + 4].copy_from_slice(&[90, 90, 90, 255]);
            }
        }
        let f = Frame::from_engine_capture(&rgba, w, h).unwrap();
        assert!(f.rgb.iter().all(|&v| v == 90));
    }

    #[test]
    fn vram_crop_takes_the_draw_area_at_the_display_origin() {
        let mut vram = vec![0u8; 1024 * 512 * 2];
        // Pure red (r5 = 31) at the display origin (0, 244).
        let o = (244 * 1024) * 2;
        vram[o..o + 2].copy_from_slice(&0x001Fu16.to_le_bytes());
        let f = Frame::from_vram_display(&vram, (0, 244, 320, 240)).unwrap();
        assert_eq!(f.px(0, 0), [255, 0, 0]);
        assert!(Frame::from_vram_display(&vram, (0, 4, 256, 240)).is_none());
    }
}
