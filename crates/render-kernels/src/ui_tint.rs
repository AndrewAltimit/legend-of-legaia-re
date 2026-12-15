//! How a 2D overlay quad's tint lands on a texel: retail's 5-bit texture
//! modulation, and the font CLUTs' own shadow colours.
//!
//! **Modulation is 5-bit.** The GPU multiplies a texel's 5-bit component by
//! the primitive's colour word and truncates, `(T5 * C) >> 7`, before the
//! result reaches the 15-bit framebuffer - so a tinted texel lands on the
//! 5-bit grid, rounded down. An 8-bit multiply lands up to a grid step
//! higher: the pause menu's marbled window fill (class-0 bands, a grey
//! gouraud ramp over the patch) drew `(21, 29, 125)` where retail shows
//! `(16, 24, 123)`. [`modulate5`] is the retail law; an overlay colour
//! `c` stands for the colour word `C = c * 128`.
//!
//! **A font shadow is its CLUT's own entry.** The dialog font page uses three
//! palette indices: `0` transparent, `14` the drop shadow, `15` the fill. A
//! text ink is a CLUT pick (`DAT_8007B454`, CLUT `(96 + 16 * ink, 510)`),
//! so the shadow changes with the ink: grey `(4, 4, 4)` under the tier-7
//! grey, `(8, 8, 4)` under gold, `(4, 8, 8)` under teal ([`INK_SHADOWS`],
//! read off a retail frame's VRAM). The engine's font atlas whitewashes the
//! fill and marks shadow texels with alpha [`legaia_font::FONT_SHADOW_ALPHA`];
//! a marked texel under a known ink draws that ink's shadow, unmodulated.
//!
//! One law, three consumers: the native text shader (its WGSL is generated
//! from this table by [`wgsl_ui_tint`]), the browser overlay's tinted-atlas
//! cache ([`tint_atlas_rgb`], through the wasm runtime), and the CPU paths
//! that rasterise the same draws ([`tint_texel`]).

use legaia_font::FONT_SHADOW_ALPHA;

/// Slack added before truncating `T5 * c`, so an ink stored as `T / 31` in
/// `f32` lands on `T` and not one below it.
pub const QUANT_EPS: f32 = 1.0e-3;

/// One font CLUT's fill (entry 15) and drop shadow (entry 14), 5-bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InkShadow {
    /// The `DAT_8007B454` ink index the CLUT is staged by.
    pub ink: u8,
    /// Entry 15: the glyph fill, which is the ink colour.
    pub fill: [u8; 3],
    /// Entry 14: the drop shadow under that fill.
    pub shadow: [u8; 3],
}

/// The font CLUT row at VRAM y `510`, `x = 96 + 16 * ink`, entries 15 / 14,
/// as a retail frame holds them (`menu_options_field`'s VRAM). Ink 8 shares
/// ink 7's fill with a lighter shadow and is left out: an engine ink of that
/// grey is ink 7, the one every menu and battle caption stages.
pub const INK_SHADOWS: [InkShadow; 9] = [
    InkShadow {
        ink: 0,
        fill: [16, 16, 16],
        shadow: [4, 4, 4],
    },
    InkShadow {
        ink: 1,
        fill: [13, 13, 28],
        shadow: [3, 3, 5],
    },
    InkShadow {
        ink: 2,
        fill: [28, 4, 0],
        shadow: [8, 4, 4],
    },
    InkShadow {
        ink: 3,
        fill: [28, 13, 28],
        shadow: [8, 2, 8],
    },
    InkShadow {
        ink: 4,
        fill: [13, 27, 13],
        shadow: [3, 8, 3],
    },
    InkShadow {
        ink: 5,
        fill: [8, 27, 27],
        shadow: [4, 8, 8],
    },
    InkShadow {
        ink: 6,
        fill: [28, 21, 0],
        shadow: [8, 8, 4],
    },
    InkShadow {
        ink: 7,
        fill: [25, 25, 25],
        shadow: [4, 4, 4],
    },
    InkShadow {
        ink: 9,
        fill: [27, 11, 0],
        shadow: [8, 6, 3],
    },
];

/// How close `c * 31` must sit to a CLUT fill for the tint to be that ink.
const INK_MATCH: f32 = 0.01;

/// A 5-bit component as the framebuffer shows it, `(v << 3) | (v >> 2)`.
pub const fn expand5(v: u8) -> u8 {
    (v << 3) | (v >> 2)
}

/// The 5-bit ink a tint colour component stands for: `T / 31`.
pub const fn ink_component(t: u8) -> f32 {
    t as f32 / 31.0
}

/// Retail's texture modulation of one 8-bit texel component by tint `c`
/// (`c = C / 128`): truncate the texel to 5 bits, multiply, truncate, clamp
/// to 31, show it as 8-bit.
pub fn modulate5(texel: u8, c: f32) -> u8 {
    let t5 = f32::from(texel >> 3);
    let o = (t5 * c + QUANT_EPS).floor().clamp(0.0, 31.0);
    expand5(o as u8)
}

/// The ink a tint colour is, when it is one of the font CLUTs' fills.
pub fn ink_of(rgb: [f32; 3]) -> Option<&'static InkShadow> {
    INK_SHADOWS
        .iter()
        .find(|e| (0..3).all(|k| (rgb[k] * 31.0 - f32::from(e.fill[k])).abs() < INK_MATCH))
}

/// The 8-bit shadow colour a font glyph drawn in `rgb` carries, when `rgb`
/// is a known ink.
pub fn ink_shadow(rgb: [f32; 3]) -> Option<[u8; 3]> {
    ink_of(rgb).map(|e| e.shadow.map(expand5))
}

/// One texel through a tint, colour only (`[r, g, b, texel alpha]`): a font
/// shadow under a known ink takes that ink's shadow and is opaque; an opaque
/// texel is modulated 5-bit when `quantize`; everything else takes the plain
/// 8-bit multiply.
///
/// A partly transparent texel (`0 < alpha < 255`) is an engine stand-in for a
/// retail semi-transparency (the dialogue box's pre-baked `B/2 + F/2` pair is
/// one alpha-191 sprite), whose own 5-bit arithmetic the alpha blend does not
/// reproduce, so it stays on the 8-bit multiply.
pub fn tint_texel(texel: [u8; 4], rgb: [f32; 3], quantize: bool) -> [u8; 4] {
    let mut a = texel[3];
    if a == FONT_SHADOW_ALPHA {
        a = 255;
        if let Some(s) = ink_shadow(rgb) {
            return [s[0], s[1], s[2], a];
        }
    }
    let quantize = quantize && a == 255;
    let mut out = [0u8, 0, 0, a];
    for k in 0..3 {
        out[k] = if quantize {
            modulate5(texel[k], rgb[k])
        } else {
            (f32::from(texel[k]) * rgb[k]).round().clamp(0.0, 255.0) as u8
        };
    }
    out
}

/// A whole RGBA8 atlas through [`tint_texel`]: the browser overlay's
/// per-colour tinted copy.
pub fn tint_atlas_rgb(rgba: &[u8], rgb: [f32; 3], quantize: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(rgba.len());
    for px in rgba.as_chunks::<4>().0 {
        out.extend_from_slice(&tint_texel(*px, rgb, quantize));
    }
    out
}

/// The WGSL twin of this module for the native text shader: `ui_tint(texel,
/// tint, quantize)` returning the tinted colour (alpha untouched, a font
/// shadow's made opaque), with [`INK_SHADOWS`] compiled in.
pub fn wgsl_ui_tint() -> String {
    let mut s = String::new();
    s.push_str(
        "// Generated from legaia_render_kernels::ui_tint - edit the Rust table, not this.\n",
    );
    s.push_str(&format!(
        "const UI_QUANT_EPS: f32 = {QUANT_EPS:?};\nconst UI_SHADOW_ALPHA: f32 = {}.0;\n",
        FONT_SHADOW_ALPHA
    ));
    s.push_str(
        "fn ui_expand5(o: vec3<f32>) -> vec3<f32> {\n    return (o * 8.0 + floor(o / 4.0)) / 255.0;\n}\n",
    );
    s.push_str(
        "fn ui_modulate5(t: vec3<f32>, c: vec3<f32>) -> vec3<f32> {\n    let t5 = floor(round(t * 255.0) / 8.0);\n    let o = clamp(floor(t5 * c + vec3<f32>(UI_QUANT_EPS)), vec3<f32>(0.0), vec3<f32>(31.0));\n    return ui_expand5(o);\n}\n",
    );
    s.push_str("fn ui_ink_shadow(c: vec3<f32>) -> vec4<f32> {\n    let k = c * 31.0;\n");
    for e in INK_SHADOWS {
        s.push_str(&format!(
            "    if (all(abs(k - vec3<f32>({}.0, {}.0, {}.0)) < vec3<f32>({INK_MATCH:?}))) {{ return vec4<f32>(ui_expand5(vec3<f32>({}.0, {}.0, {}.0)), 1.0); }}\n",
            e.fill[0], e.fill[1], e.fill[2], e.shadow[0], e.shadow[1], e.shadow[2]
        ));
    }
    s.push_str("    return vec4<f32>(0.0, 0.0, 0.0, -1.0);\n}\n");
    s.push_str(
        "fn ui_tint(texel: vec4<f32>, c: vec3<f32>, quantize: bool) -> vec4<f32> {\n    var a = texel.a;\n    if (abs(texel.a * 255.0 - UI_SHADOW_ALPHA) < 0.5) {\n        a = 1.0;\n        let s = ui_ink_shadow(c);\n        if (s.w > 0.0) { return vec4<f32>(s.rgb, a); }\n    }\n    if (quantize && a > 0.999) { return vec4<f32>(ui_modulate5(texel.rgb, c), a); }\n    return vec4<f32>(c * texel.rgb, a);\n}\n",
    );
    s
}

/// Set while the window draws for a PCSX-Redux capture: that emulator's
/// software GPU truncates the interpolated colour the console rounds. An
/// instrument switch of the still comparison, never a player's.
static TRUNCATED_ROWS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Switch [`gouraud_row`] to the PCSX-Redux software GPU's truncation.
pub fn set_truncated_rows(on: bool) {
    TRUNCATED_ROWS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether [`set_truncated_rows`] is on: the window draws for a PCSX-Redux
/// capture, whose software GPU truncates every interpolated value.
pub fn truncated_rows() -> bool {
    TRUNCATED_ROWS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Set while the window draws the 15-bit frame (PSX mode).
static FILL_ROWS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Draw the dialog window's gradient fill one strip a row, for a host whose
/// sprite shader blends it at the framebuffer's 5 bits. Off, the fill is one
/// stretched sprite: a page that tints its atlas on a canvas would hold a
/// copy of the sheet per row colour.
pub fn set_fill_rows(on: bool) {
    FILL_ROWS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether [`set_fill_rows`] is on.
pub fn fill_rows() -> bool {
    FILL_ROWS.load(std::sync::atomic::Ordering::Relaxed)
}

/// A sprite draw's tint alpha standing for "one quad of a polygon the GPU
/// draws with its dither bit up": a Gouraud one (`POLY_GT4`), which both the
/// console and the PCSX-Redux software GPU dither. PSX mode reads it
/// (`poly_dither` in the text shader); to any other frame it is an opaque
/// tint, `1`.
pub const ALPHA_GOURAUD_POLY: f32 = 2.0;
/// [`ALPHA_GOURAUD_POLY`] for a flat textured polygon (`POLY_FT4`), which the
/// console alone dithers.
pub const ALPHA_FLAT_POLY: f32 = 3.0;
/// A sprite draw's tint alpha standing for a flat textured quad (`POLY_FT4`)
/// drawn scaled, whose texels the PCSX-Redux software GPU's walk takes from
/// the quad's corner UV a whole step a pixel (`sprite_uv` in the text
/// shader), where the console and the host sample at the pixel centre. To
/// any other frame it is an opaque tint, `1`.
pub const ALPHA_WALKED_QUAD: f32 = 4.0;

/// A text draw's tint alpha standing for "drawn under a full-screen `B - F`
/// quad of grey `level`" (the save screen's darkening, `FUN_80024EE4(1, 2,
/// grey)`): `ALPHA_SUBTRACT_BASE + level / 256`, read back by
/// [`subtract_level`]. Retail draws the glyph, then the quad takes `grey >> 3`
/// off every 5-bit channel of what the glyph left, floored at `0`; a host
/// whose text pass runs after the quad does the subtraction in the text
/// shader. The draw is opaque.
pub const ALPHA_SUBTRACT_BASE: f32 = 8.0;

/// The tint alpha of a text draw under a `B - F` quad of grey `level`
/// ([`ALPHA_SUBTRACT_BASE`]).
pub fn subtract_alpha(level: u8) -> f32 {
    ALPHA_SUBTRACT_BASE + f32::from(level) / 256.0
}

/// The grey of a [`subtract_alpha`] marker, or `None` for any other alpha.
pub fn subtract_level(alpha: f32) -> Option<u8> {
    (ALPHA_SUBTRACT_BASE..ALPHA_SUBTRACT_BASE + 1.0)
        .contains(&alpha)
        .then(|| ((alpha - ALPHA_SUBTRACT_BASE) * 256.0).round() as u8)
}

/// The colour byte the GPU reads on row `row` of a Gouraud quad `h` rows tall
/// running from `top` to `bottom`: a 12-bit gradient truncated toward zero,
/// stepped from the top edge's value plus one half.
pub fn gouraud_row(top: i32, bottom: i32, row: i32, h: i32) -> i32 {
    if TRUNCATED_ROWS.load(std::sync::atomic::Ordering::Relaxed) {
        // `setupSectionsShadeTextured3`: the edge's 16.16 slope, truncated,
        // added once a row.
        return ((top << 16) + ((bottom - top) << 16) / h.max(1) * row) >> 16;
    }
    (top * 4096 + 2048 + (bottom - top) * 4096 / h.max(1) * row) >> 12
}

/// The colour byte of each half of that row. The GPU splits the quad along
/// `v1`-`v2` and steps each triangle's gradient from its own leftmost corner,
/// the second one's at the bottom edge, so the truncated gradient's error runs
/// the other way there and a row that sits on a step can read one unit apart
/// across the diagonal. The PCSX-Redux software GPU walks both from the top,
/// and a frame that is not PSX mode's draws one row of one colour.
pub fn gouraud_row_halves(top: i32, bottom: i32, row: i32, h: i32) -> (i32, i32) {
    let first = gouraud_row(top, bottom, row, h);
    if !fill_rows() || TRUNCATED_ROWS.load(std::sync::atomic::Ordering::Relaxed) {
        return (first, first);
    }
    let h = h.max(1);
    let second = (bottom * 4096 + 2048 + (bottom - top) * 4096 / h * (row - h)) >> 12;
    (first, second)
}

/// The first column of a `w x h` quad's row `row` that its second triangle
/// covers: the pixel on the diagonal or right of it.
pub fn diagonal_column(w: i32, row: i32, h: i32) -> i32 {
    let h = h.max(1);
    (w * (h - row) + h - 1) / h
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window fill retail shows, from the texels and the band grey: the
    /// engine's 8-bit multiply drew each one above the 5-bit grid.
    /// The status window's first band (`0x40 -> 0x4B` over 32 rows) steps at
    /// the half, where a truncated ramp steps at the whole.
    #[test]
    fn a_gouraud_row_rounds_as_the_console_does() {
        let rows: Vec<i32> = (0..32).map(|r| gouraud_row(64, 75, r, 32)).collect();
        assert_eq!(&rows[..6], &[64, 64, 65, 65, 65, 66]);
        assert_eq!(rows[31], 75);
        assert!(rows.windows(2).all(|w| w[1] - w[0] <= 1 && w[1] >= w[0]));
    }

    /// The hub's shade, `0x64` to `0` over 240 rows: the halves part on the
    /// rows whose value sits on a step, and on no other.
    #[test]
    fn a_quads_halves_step_from_their_own_corners() {
        let halves = || -> Vec<(i32, i32)> {
            (0..240)
                .map(|r| gouraud_row_halves(100, 0, r, 240))
                .collect()
        };
        assert!(halves().iter().all(|(a, b)| a == b));
        set_fill_rows(true);
        let rows = halves();
        set_fill_rows(false);
        assert!(rows.iter().all(|(a, b)| (a - b).abs() <= 1));
        assert!(rows.iter().any(|(a, b)| a != b));
        assert_eq!(rows[0].0, 100);
        assert_eq!(diagonal_column(320, 0, 240), 320);
        assert_eq!(diagonal_column(320, 1, 240), 319);
        assert_eq!(diagonal_column(320, 239, 240), 2);
    }

    #[test]
    fn modulation_truncates_to_the_5_bit_grid() {
        // A grey band tint of 0x54 / 128 over the marbled patch's texels.
        let c = 84.0 / 128.0;
        assert_eq!(modulate5(expand5(3), c), expand5(1));
        assert_eq!(modulate5(expand5(25), c), expand5(16));
        // The neutral colour word leaves a 5-bit texel exactly as it is.
        for t in 0..32u8 {
            assert_eq!(modulate5(expand5(t), 1.0), expand5(t));
        }
        // Over-bright words saturate at 31.
        assert_eq!(modulate5(255, 2.0), 255);
    }

    /// A whitewashed glyph under an ink stored as `T / 31` lands on `T`, and
    /// on retail's 8-bit reading of it.
    #[test]
    fn every_ink_draws_its_own_fill_and_shadow() {
        for e in INK_SHADOWS {
            let rgb = e.fill.map(ink_component);
            let fill = tint_texel([255, 255, 255, 255], rgb, true);
            assert_eq!(&fill[..3], &e.fill.map(expand5)[..], "ink {}", e.ink);
            let shadow = tint_texel([41, 41, 41, FONT_SHADOW_ALPHA], rgb, true);
            let s = e.shadow.map(expand5);
            assert_eq!(shadow, [s[0], s[1], s[2], 255], "ink {}", e.ink);
        }
        // The two the options screen shows side by side.
        let gold = tint_texel(
            [41, 41, 41, FONT_SHADOW_ALPHA],
            [28.0 / 31.0, 21.0 / 31.0, 0.0],
            true,
        );
        assert_eq!(gold, [66, 66, 33, 255]);
        let teal = tint_texel(
            [41, 41, 41, FONT_SHADOW_ALPHA],
            [8.0 / 31.0, 27.0 / 31.0, 27.0 / 31.0],
            true,
        );
        assert_eq!(teal, [33, 66, 66, 255]);
    }

    /// A tint that is no font ink leaves a shadow texel modulated like any
    /// other, opaque.
    #[test]
    fn an_unknown_tint_modulates_the_shadow() {
        let t = tint_texel([41, 41, 41, FONT_SHADOW_ALPHA], [1.0, 1.0, 1.0], true);
        assert_eq!(t, [41, 41, 41, 255]);
        let t = tint_texel([41, 41, 41, FONT_SHADOW_ALPHA], [1.0, 1.0, 1.0], false);
        assert_eq!(t, [41, 41, 41, 255]);
    }

    /// The smooth path is the plain multiply the overlay used before, and a
    /// partly transparent texel takes it whatever the mode.
    #[test]
    fn smooth_tint_is_the_8_bit_multiply() {
        let t = tint_texel([200, 100, 0, 255], [0.5, 0.5, 0.5], false);
        assert_eq!(t, [100, 50, 0, 255]);
        let t = tint_texel([200, 100, 0, 191], [0.5, 0.5, 0.5], true);
        assert_eq!(t, [100, 50, 0, 191]);
    }

    #[test]
    fn the_generated_wgsl_carries_every_ink() {
        let w = wgsl_ui_tint();
        for e in INK_SHADOWS {
            assert!(w.contains(&format!(
                "vec3<f32>({}.0, {}.0, {}.0)",
                e.fill[0], e.fill[1], e.fill[2]
            )));
        }
        assert!(w.contains("fn ui_tint("));
    }
}
