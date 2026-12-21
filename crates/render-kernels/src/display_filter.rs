//! The display filter's numbers (NOT retail): the uniform block both play
//! hosts' filter passes run on, so the native window and the play page
//! filter the same frame the same way.
//!
//! The passes are host code - the native renderer's
//! `renderer/display_filter.rs` (WGSL) and the play page's
//! `site/js/webgl-display-filter.js` (its GLSL transcription, held to the
//! WGSL by the `display_filter_parity` test). They run last, over the whole
//! presented frame (3D, screen layers, HUD and text), and only on the
//! presented picture: every capture, the retail-compare readback among
//! them, reads the unfiltered frame.
//!
//! ## The line grid
//!
//! Every filter keys its scanlines, mask and LCD cells to the PlayStation
//! display's [`DISPLAY_LINES`] lines, whatever the frame was drawn at:
//!
//! - a frame drawn at the display's own 240 lines (PSX mode's native
//!   target, the *Native* render scale) **is** that grid: the beam
//!   reconstructs each line from its own texel row ([`FilterUniforms`]'
//!   `recon` flag);
//! - a taller frame (the window's own size, a `2x`..`4x` render scale) is
//!   laid under a virtual 240-line grid: each window pixel keeps its own
//!   full-resolution colour and the beam profile modulates it. The text and
//!   the 3D keep their resolution, and the lines are the console's.
//!
//! A 480-line virtual grid was the other choice; it reads as a fine
//! texture rather than a television's lines, and at a 1080-line window it
//! falls to 2.25 window pixels per line, where a beam profile moirés.
//!
//! ## Moire and readability
//!
//! A line needs a few window pixels to draw a beam across: the scanlines are
//! at full strength from [`SCAN_FADE_TO`] window pixels per line up, ease out
//! below it and are gone at [`SCAN_FADE_FROM`]. The LCD grid fades the same
//! way with its cells' width and height. The shader
//! also averages the beam over two points of each window pixel's height,
//! so a non-integer pixels-per-line count does not beat against the window
//! rows. The CRT's aperture-grille mask is three window pixels wide and
//! fades in with the picture's height ([`MASK_FULL_HEIGHT`]), so a small
//! window keeps its HUD text readable.

use legaia_engine_camera::display_filter::DisplayFilter;

/// The PlayStation display's line count: the grid every filter keys to.
pub const DISPLAY_LINES: f32 = 240.0;

/// Window pixels per line at and below which the scanlines are gone.
pub const SCAN_FADE_FROM: f32 = 1.5;
/// Window pixels per line from which the scanlines are at full strength.
pub const SCAN_FADE_TO: f32 = 2.75;

/// The scanline strength of [`DisplayFilter::Scanlines`] (`0` flat, `1`
/// the whole beam profile).
pub const SCANLINES_STRENGTH: f32 = 0.7;
/// The CRT's scanline strength.
pub const CRT_SCAN_STRENGTH: f32 = 1.0;
/// The CRT's barrel curvature (`1` = the nominal bulge: `1/32` across,
/// `1/24` down at the corners).
pub const CRT_CURVATURE: f32 = 1.0;
/// The CRT's aperture-grille mask strength (the dimmed stripes' loss).
pub const CRT_MASK: f32 = 0.3;
/// The picture height (window pixels) at which the CRT's mask reaches
/// [`CRT_MASK`]; it starts at half that height.
pub const MASK_FULL_HEIGHT: f32 = 960.0;
/// The CRT's glow (halation) gain.
pub const CRT_GLOW: f32 = 0.06;
/// The CRT's horizontal sharpness: window pixels the blend between two
/// stage pixels spreads over is the scale over this.
pub const CRT_SHARP_X: f32 = 2.5;
/// The LCD grid's gap darkness.
pub const LCD_GRID: f32 = 0.35;

/// The filter pass's uniform block, four `vec4`s in both hosts' shaders.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilterUniforms {
    /// `[src_w, src_h, 1 / src_w, 1 / src_h]`: the frame texture.
    pub src: [f32; 4],
    /// `[out_w, out_h, lines, cols]`: the picture rect in window pixels,
    /// the line grid and its column count (`lines` at the source's aspect).
    pub out: [f32; 4],
    /// `[mode, recon, scanout15, sharp_x]`: the filter
    /// ([`DisplayFilter::mode_index`]), `1` when the frame is the line grid
    /// itself, `1` to read the frame as PSX mode's 15-bit scanout, and the
    /// horizontal sharpness (window pixels per stage pixel the edge blend is
    /// held to).
    pub mode: [f32; 4],
    /// `[curvature, mask, scanline strength, glow]` (the LCD's grid
    /// darkness rides `scanline strength`, its brightness gain `glow`).
    pub look: [f32; 4],
}

impl FilterUniforms {
    /// The block for `filter` presenting a `src`-sized frame into an
    /// `out`-sized picture rect. `scanout15`: the frame is PSX mode's, read
    /// out as the 15-bit framebuffer (`Renderer::scanout_15bit`).
    pub fn for_frame(
        filter: DisplayFilter,
        src: (u32, u32),
        out: (f32, f32),
        scanout15: bool,
    ) -> Self {
        let (sw, sh) = (src.0.max(1) as f32, src.1.max(1) as f32);
        let (ow, oh) = (out.0.max(1.0), out.1.max(1.0));
        let lines = DISPLAY_LINES;
        let cols = (lines * sw / sh).round();
        let recon = if sh <= lines + 0.5 { 1.0 } else { 0.0 };
        let scale_x = ow / sw;
        let per_line = oh / lines;
        let scan_fade = smoothstep(SCAN_FADE_FROM, SCAN_FADE_TO, per_line);
        let look = match filter {
            DisplayFilter::Off | DisplayFilter::SharpBilinear => [0.0; 4],
            DisplayFilter::Scanlines => [0.0, 0.0, SCANLINES_STRENGTH * scan_fade, 0.0],
            DisplayFilter::Crt => {
                let mask_fade =
                    ((oh - MASK_FULL_HEIGHT * 0.5) / (MASK_FULL_HEIGHT * 0.5)).clamp(0.0, 1.0);
                [
                    CRT_CURVATURE,
                    CRT_MASK * mask_fade,
                    CRT_SCAN_STRENGTH * scan_fade,
                    CRT_GLOW,
                ]
            }
            DisplayFilter::Lcd => {
                let cell_fade = smoothstep(SCAN_FADE_FROM, SCAN_FADE_TO, ow / cols);
                let grid = LCD_GRID * cell_fade.min(scan_fade);
                [0.0, 0.0, grid, lcd_gain(grid, ow / cols, per_line)]
            }
        };
        let sharp_x = match filter {
            DisplayFilter::Crt => (scale_x / CRT_SHARP_X).max(1.0),
            _ => scale_x,
        };
        Self {
            src: [sw, sh, 1.0 / sw, 1.0 / sh],
            out: [ow, oh, lines, cols],
            mode: [
                filter.mode_index() as f32,
                recon,
                if scanout15 { 1.0 } else { 0.0 },
                sharp_x,
            ],
            look,
        }
    }

    /// The block as the 16 floats the native uniform buffer and the page's
    /// `uniform4fv` calls take, in field order.
    pub fn to_array(&self) -> [f32; 16] {
        let mut a = [0.0; 16];
        for (i, v) in [self.src, self.out, self.mode, self.look]
            .iter()
            .enumerate()
        {
            a[i * 4..i * 4 + 4].copy_from_slice(v);
        }
        a
    }
}

/// The picture rect a filtered `(nw, nh)` frame fills on a `(sw, sh)`
/// window: the largest aspect-preserving fit, centred; with `whole_steps`
/// (*Pixel-exact scaling*) the largest whole multiple. A frame's width is a
/// whole even count (a 16:9 view of 240 lines is 426 columns, not 426.67),
/// so a fit that stops within two frame pixels of the window's edge is the
/// window's own shape and takes all of it.
pub fn filtered_present_rect(
    sw: u32,
    sh: u32,
    nw: u32,
    nh: u32,
    whole_steps: bool,
) -> (f32, f32, f32, f32) {
    let (nw, nh) = (nw.max(1), nh.max(1));
    let scale = (sw / nw).min(sh / nh);
    let (w, h) = if whole_steps && scale >= 1 {
        ((nw * scale) as f32, (nh * scale) as f32)
    } else {
        let f = (sw as f32 / nw as f32).min(sh as f32 / nh as f32);
        let fill = |fit: f32, whole: u32| {
            let whole = whole as f32;
            if whole - fit < 2.0 * f {
                whole
            } else {
                fit.round()
            }
        };
        (fill(nw as f32 * f, sw), fill(nh as f32 * f, sh))
    };
    let x = ((sw as f32 - w) / 2.0).floor().max(0.0);
    let y = ((sh as f32 - h) / 2.0).floor().max(0.0);
    (x, y, w, h)
}

/// The gain that gives the LCD grid's cells back the light its gaps take:
/// one over the grid's mean darkening across a cell of `cell_w x cell_h`
/// window pixels, measured at the pixel centres the shader runs at (the
/// shader's gap law: full light a window pixel in from the cell's edge).
pub fn lcd_gain(grid: f32, cell_w: f32, cell_h: f32) -> f32 {
    const N: usize = 16;
    let mut sum = 0.0;
    for j in 0..N {
        for i in 0..N {
            let (fx, fy) = ((i as f32 + 0.5) / N as f32, (j as f32 + 0.5) / N as f32);
            let ex = fx.min(1.0 - fx) * cell_w.max(1e-3);
            let ey = fy.min(1.0 - fy) * cell_h.max(1e-3);
            let gap = ex.min(ey).clamp(0.0, 1.0);
            sum += 1.0 - grid * (1.0 - gap);
        }
    }
    (N * N) as f32 / sum
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_240_line_frame_is_the_grid_and_a_taller_one_is_not() {
        let psx = FilterUniforms::for_frame(DisplayFilter::Crt, (320, 240), (1280.0, 960.0), true);
        assert_eq!(psx.mode, [3.0, 1.0, 1.0, (4.0f32 / CRT_SHARP_X).max(1.0)]);
        assert_eq!(psx.out, [1280.0, 960.0, 240.0, 320.0]);
        assert_eq!(psx.look, [CRT_CURVATURE, CRT_MASK, 1.0, CRT_GLOW]);
        let wide = FilterUniforms::for_frame(
            DisplayFilter::Scanlines,
            (1920, 1080),
            (1920.0, 1080.0),
            false,
        );
        assert_eq!(wide.mode[1], 0.0, "a full-resolution frame is overlaid");
        assert_eq!(wide.out[3], 427.0, "16:9 at 240 lines");
        assert_eq!(wide.look[2], SCANLINES_STRENGTH);
    }

    #[test]
    fn scanlines_and_the_mask_fade_out_on_a_small_picture() {
        let small =
            FilterUniforms::for_frame(DisplayFilter::Crt, (320, 240), (320.0, 240.0), false);
        assert_eq!(small.look[1], 0.0, "no mask at 240 window lines");
        assert_eq!(small.look[2], 0.0, "no beam at one pixel a line");
        let mid = FilterUniforms::for_frame(DisplayFilter::Crt, (320, 240), (640.0, 480.0), false);
        assert!(mid.look[2] > 0.0 && mid.look[2] < 1.0);
    }

    #[test]
    fn the_filtered_rect_fills_the_window_unless_whole_steps_are_asked() {
        assert_eq!(
            filtered_present_rect(1920, 1080, 320, 240, false),
            (240.0, 0.0, 1440.0, 1080.0)
        );
        assert_eq!(
            filtered_present_rect(1920, 1080, 320, 240, true),
            (320.0, 60.0, 1280.0, 960.0)
        );
        assert_eq!(
            filtered_present_rect(1000, 700, 320, 240, false),
            (33.0, 0.0, 933.0, 700.0)
        );
    }
}
