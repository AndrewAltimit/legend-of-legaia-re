//! Proportional dialog-font loader and layout helper.
//!
//! PORT: FUN_80036888, FUN_80035F04, FUN_8003CC98, FUN_8003CD00
//! REF: FUN_80036044 (typewriter glyph count; ported in `glyph_count`)
//!
//! Consumes `extracted/font/dialog_font_atlas.png` (224×210 RGBA atlas of
//! 14×15-pixel glyph cells, 16 columns × 14 rows) and
//! `dialog_font_widths.csv` (per-character pixel advance). Both artifacts are
//! produced by the extraction pipeline; see
//! [`docs/formats/dialog-font.md`](../../../docs/formats/dialog-font.md) for
//! provenance.
//!
//! No Sony bytes live in this crate - it only knows how to interpret the
//! extracted artifacts.

#![forbid(unsafe_code)]

use anyhow::{Context, Result, bail};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

pub mod accent_font;
pub mod builtin;
pub mod button_pictures;
pub mod cell_text;
mod disc_source;
pub mod escape_icons;
mod escape_table;
mod extracted_dir;
pub mod glyph_count;
pub mod latin;
mod layout;
pub mod limits;
pub mod measure;
#[cfg(test)]
mod tests;

use disc_source::*;
pub use disc_source::{FONT_SHADOW_ALPHA, FONT_SHADOW_TEXEL};

/// VRAM origin of the PAL dialog face's glyph page (texture page `0x15`).
pub const DIALOG_FACE_VRAM: (u16, u16) = (320, 256);

/// RAM address of the 256-byte dialog width table in `SCUS_942.54`.
pub const WIDTH_TABLE_VA: u32 = disc_source::WIDTH_TABLE_RAM;
pub use escape_table::{EscapeEntry, EscapeTable};
use extracted_dir::{decode_atlas_png, parse_widths_csv};
pub use extracted_dir::{export_extracted_font_dir, extracted_font_dir};
pub use glyph_count::{GlyphCount, typewriter_glyph_count};
pub use limits::{TEXT_LIMITS, TextLimit, limit_for};
pub use measure::{MeasureOptions, PenItem, TextMeasure};

/// Drawn region within each atlas cell. Source cells are 16×16 with one row
/// and two columns of inter-glyph guard space; the actual glyph occupies the
/// upper-left 14×15 pixels.
pub const GLYPH_W: u32 = 14;
pub const GLYPH_H: u32 = 15;
/// Column count of the atlas grid. Columns map to `char & 0x0F`.
pub const COLS: u32 = 16;
/// Row count of the atlas grid. Rows map to `(char - 0x20) >> 4`.
pub const ROWS: u32 = 14;
/// First character in the atlas. Bytes below this are control/escape codes
/// (`0x7C` newline, `0xCE` escape, `0xCF` color change, etc.).
pub const FIRST_CHAR: u8 = 0x20;
/// Inter-character spacing added by the runtime, see SCUS docs.
pub const INTER_GLYPH_PAD: u8 = 1;
/// Newline byte in dialog strings - the runtime advances Y by `LINE_HEIGHT`
/// and resets X to the start of the line.
pub const NEWLINE: u8 = 0x7C;
/// Y advance per newline in the runtime renderer (mirrors the dialog
/// renderer's hard-coded line spacing).
pub const LINE_HEIGHT: u32 = 14;

/// `PROT.DAT` file offset of the proportional dialog-font TIM: a 4bpp
/// 256×256 tile-page whose image framebuffer is `(896, 0)` (the runtime
/// font VRAM page) with its 16-entry CLUT at `(0, 510)`. Pinned by a
/// PROT.DAT-wide TIM scan for that framebuffer - it is the on-disc carrier
/// of the glyph bitmaps [`crate::Font`] otherwise sources from a live VRAM
/// capture, so a disc-only consumer can build the real font without a save
/// state. See [`docs/formats/dialog-font.md`](../../../docs/formats/dialog-font.md).
pub const FONT_TIM_PROT_DAT_OFFSET: u64 = 0x7F40;

/// Byte length to slice from [`FONT_TIM_PROT_DAT_OFFSET`] to cover the whole
/// font TIM (8-byte header + 44-byte CLUT block + 12-byte image header +
/// 32768-byte 4bpp page = 32832; rounded up).
pub const FONT_TIM_LEN: usize = 0x8100;

/// One glyph in a laid-out string. Coordinates are pixel-space relative to
/// the layout origin; atlas coordinates are pixel-space inside the source
/// PNG.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaidGlyph {
    /// Original byte from the input string (informational).
    pub byte: u8,
    /// Pixel X offset relative to the layout origin (left edge of glyph).
    pub dst_x: i32,
    /// Pixel Y offset relative to the layout origin (top edge of glyph).
    pub dst_y: i32,
    /// Glyph rectangle width in pixels (always [`GLYPH_W`] for printable
    /// chars; this lets renderers treat unprintables as zero-rect skips).
    pub width: u32,
    /// Glyph rectangle height in pixels (always [`GLYPH_H`] for printable
    /// chars).
    pub height: u32,
    /// Source X in the atlas PNG (pixels).
    pub atlas_x: u32,
    /// Source Y in the atlas PNG (pixels).
    pub atlas_y: u32,
}

/// A laid-out string. Independent of any renderer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Layout {
    /// One [`LaidGlyph`] per printable character. Newlines and unprintable
    /// bytes do not produce a glyph but do advance the layout cursor.
    pub glyphs: Vec<LaidGlyph>,
    /// Total horizontal advance of the longest line, in pixels.
    pub advance_x: u32,
    /// Total vertical advance, in pixels (one line height + N extra lines
    /// per newline).
    pub advance_y: u32,
}

/// Loaded font: per-byte width table + atlas pixels.
#[derive(Debug, Clone)]
pub struct Font {
    /// Pixel advance for each character byte. Bytes outside `0x20..=0xFF`
    /// have undefined widths in the source data; we always treat them as
    /// zero advance unless overridden.
    widths: [u8; 256],
    /// RGBA8 atlas pixels, row-major, `atlas_w * atlas_h * 4` bytes.
    atlas_rgba: Vec<u8>,
    atlas_w: u32,
    atlas_h: u32,
    /// The `0xCE` escape sprites appended below the glyph cells
    /// ([`Font::with_escape_icons`]), indexed by escape operand. Empty until
    /// attached, in which case an escape lays out as nothing.
    escapes: Vec<Option<EscapeCell>>,
    /// How many of [`Self::escapes`] are the disc's; the rest are the drawn
    /// buttons of [`button_pictures`].
    disc_escapes: usize,
    /// Menu sprite cells appended below the glyphs
    /// ([`Font::with_sprite_cells`]) - the fixed-width numerals and the list
    /// pager pieces retail draws as sprites rather than as font glyphs - by
    /// [`sprite_cell_ids`] id.
    sprite_cells: std::collections::BTreeMap<u16, EscapeCell>,
    /// The PAL builds' second face ([`Font::with_dialog_face`]): the page and
    /// width table a padded line draws from. `None` on the USA build, where
    /// one page serves every line.
    dialog_face: Option<DialogFace>,
}

/// The PAL dialog face: its width table and where its glyph page sits in the
/// atlas.
#[derive(Debug, Clone)]
struct DialogFace {
    widths: [u8; 256],
    atlas_y: u32,
}

/// The dialog font's bytes of a disc string held as text, one `char` per
/// byte: a `char` up to `U+00FF` is the byte of that value (an accent cell
/// `0x82` travels as `U+0082`), anything past it goes out as its UTF-8 bytes.
/// Every place that hands such a string to the byte layout goes through this:
/// `str::as_bytes` would put a `0xC2` ahead of each accented letter.
pub fn text_bytes(text: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(text.len());
    for c in text.chars() {
        match u8::try_from(u32::from(c)) {
            Ok(b) => bytes.push(b),
            Err(_) => bytes.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
        }
    }
    bytes
}

/// The French executable's ligature fold (`0x80036D14..0x80036D5C`): every
/// `oe` of a disc string draws as `0x9C` and every `OE` as `0x9D`, whatever
/// the word. Only that build's text goes through it.
pub fn fold_oe(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let (b, n) = match &bytes[i..] {
            [b'o', b'e', ..] => (0x9C, 2),
            [b'O', b'E', ..] => (0x9D, 2),
            // An escape pair's operand is no letter.
            [e, arg, ..] if (0xC0..0xD0).contains(e) => {
                out.push(*e);
                (*arg, 2)
            }
            [b, ..] => (*b, 1),
            [] => break,
        };
        out.push(b);
        i += n;
    }
    out
}

/// The inverse of [`text_bytes`]: font bytes as text, one `char` each.
pub fn bytes_text(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}

/// Ids of the menu sprite cells a host can attach with
/// [`Font::with_sprite_cells`].
pub mod sprite_cell_ids {
    /// The 8x12 menu numeral for digit `d` is `NUMERAL + d` - the cells the
    /// fixed-width number primitive `FUN_80034B78` blits (menu-glyph page
    /// `(960, 256)`, `uv = (d * 8, 208)`).
    pub const NUMERAL: u16 = 0x100;
    /// The 8x12 separator glyph `g` (`0..14`) is `SEPARATOR + g` - the cells
    /// the separator primitive `FUN_8003C1F8` blits, on the numerals' row
    /// right after the digits (`uv = (0x50 + g * 8, 208)`): `x + - ±`, the
    /// rise / fall arrows (`4` / `5`), `/ ( ) :`.
    pub const SEPARATOR: u16 = 0x110;
    // `SEPARATOR + 13` is the last; `0x11E` and `0x11F` are free.
    /// The field's passive-ability badge for UI-icon `0x47 + i` (`0..7`) is
    /// `FIELD_BADGE + i`: the column `FUN_801D095C` floats over the player.
    pub const FIELD_BADGE: u16 = 0x120;
    /// Base of the per-ink numeral and separator cells: the same 8x12
    /// cells as [`NUMERAL`] / [`SEPARATOR`], decoded under ink-staging id
    /// `s`'s own font CLUT (sub-palette `6 + s`) rather than tier 7's.
    /// Address one with [`ink_numeral`] / [`ink_separator`].
    pub const INK_CELLS: u16 = 0x300;
    /// Id stride between two ink-staging ids' cell blocks.
    pub const INK_CELLS_STRIDE: u16 = 0x20;
    /// The numeral `d` decoded under ink-staging id `staging`'s CLUT.
    pub const fn ink_numeral(staging: u8, d: u16) -> u16 {
        INK_CELLS + staging as u16 * INK_CELLS_STRIDE + d
    }
    /// The separator glyph `g` decoded under ink-staging id `staging`'s CLUT.
    pub const fn ink_separator(staging: u8, g: u16) -> u16 {
        INK_CELLS + staging as u16 * INK_CELLS_STRIDE + 0x10 + g
    }
    /// The list page header's "PAGE" tag (UI-icon `0x76`, 24x8).
    pub const PAGE_TAG: u16 = 0x200;
    /// The page header's 6x8 digit `d` is `PAGE_DIGIT + d` (icons
    /// `0x7A..=0x83`).
    pub const PAGE_DIGIT: u16 = 0x210;
    /// The page header's slash (icon `0x79`).
    pub const PAGE_SLASH: u16 = 0x220;
    /// The list's previous-page triangle (icon `0x27`, 8x8).
    pub const PAGE_PREV: u16 = 0x230;
    /// The list's next-page triangle (icon `0x28`, 8x8).
    pub const PAGE_NEXT: u16 = 0x231;
    /// The Ra-Seru tag beside a Seru name (icon `0x45`, 12x12).
    pub const SERU_TAG: u16 = 0x232;
    /// A list's more-rows-above arrow (icon `0x67`, 8x8).
    pub const LIST_UP: u16 = 0x233;
    /// A list's more-rows-below arrow (icon `0x68`, 8x8).
    pub const LIST_DOWN: u16 = 0x234;
    /// The item info panel's one-member scope icon (icon `0x84`, 12x12).
    pub const ITEM_SCOPE_ONE: u16 = 0x235;
    /// The item info panel's whole-party scope icon (icon `0x85`, 12x12).
    pub const ITEM_SCOPE_ALL: u16 = 0x236;
    /// Base of the 12x12 command arrows the arrow primitive `FUN_8003C310`
    /// blits (menu-glyph page, `uv = (0xD0 + 12 * dir, 0xD0)`, `dir` `0` up,
    /// `1` down, `2` right, `3` left), one block of four per ink-staging id.
    /// Address one with [`ink_arrow`].
    pub const ARROW: u16 = 0x240;
    /// The floor plates of the Sol Tower lifts: UI-icon `0x4F + i` (`i`
    /// in `0..18`) is `FLOOR_PLATE + i` - the basement, the digits `1..=7` and
    /// the floor suffix, then the same nine lit for the current floor.
    pub const FLOOR_PLATE: u16 = 0x280;
    /// Arrow `dir` decoded under ink-staging id `staging`'s CLUT
    /// (`staging + 0x7F86`, `0x8003C36C..0x8003C380`).
    pub const fn ink_arrow(staging: u8, dir: u16) -> u16 {
        ARROW + staging as u16 * 4 + dir
    }
}

/// One sprite cell's pixels for [`Font::with_sprite_cells`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpriteCellSrc {
    pub id: u16,
    pub w: u32,
    pub h: u32,
    /// RGBA8, `w * h * 4` bytes.
    pub rgba: Vec<u8>,
}

/// Where one `0xCE` escape's sprite sits in the atlas, and how it draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EscapeCell {
    pub atlas_x: u32,
    pub atlas_y: u32,
    pub w: u32,
    pub h: u32,
    /// Offset from the line's pen y (`FUN_80036888` adds it at `0x800369F0`).
    pub y_offset: i8,
    /// Pen advance after the sprite (the table's `+2` byte, added at
    /// `0x80036A10` with no inter-glyph spacing).
    pub advance: u8,
}

/// The escape operand byte a [`LaidGlyph`] for a `0xCE` sprite carries in
/// [`LaidGlyph::byte`]: a sprite is drawn with its own colours, never tinted
/// by the text pen (`FUN_8002C488` emits it at `0x808080`).
pub const ESCAPE_GLYPH_BYTE: u8 = 0xCE;

/// First operand of the port's resolved-numeral pair `0xCE, NUMERAL_ESCAPE_BASE
/// + d`: one cell of a numeric `0xCE` escape (`0x0B..=0x0E`, a script
/// counter) once its value is known, `d` its digit. Retail's renderer draws
/// the counter through the numeral writer `FUN_80034B78` - the menu numeral
/// face, not the dialog font - and steps the pen
/// [`measure::NUMERIC_DIGIT_PX`] per digit with no glyph pad
/// (`0x80036A54..0x80036B10`). The operand sits past the 38-entry escape
/// table, so no retail string carries one; [`Font::layout`] advances the pen
/// a cell for it and lays no glyph, and the dialog box draws the numeral
/// there ([`numeral_escape_digit`]).
pub const NUMERAL_ESCAPE_BASE: u8 = 0xF0;

/// The digit a resolved-numeral operand stands for ([`NUMERAL_ESCAPE_BASE`]).
pub fn numeral_escape_digit(op: u8) -> Option<u8> {
    op.checked_sub(NUMERAL_ESCAPE_BASE).filter(|&d| d < 10)
}

/// `bytes` with each resolved-numeral pair ([`numeral_escape_run`]) folded
/// back to its ASCII digit, for a reader that wants the text, not the draw.
pub fn numeral_escape_plain(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match (
            bytes[i],
            bytes.get(i + 1).copied().and_then(numeral_escape_digit),
        ) {
            (ESCAPE_GLYPH_BYTE, Some(d)) => {
                out.push(b'0' + d);
                i += 2;
            }
            (b, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    out
}

/// The page bytes a numeric escape resolves to: one `0xCE` pair per digit
/// of `digits` (ASCII), each laid one numeral cell wide.
pub fn numeral_escape_run(digits: &[u8]) -> Vec<u8> {
    digits
        .iter()
        .filter(|b| b.is_ascii_digit())
        .flat_map(|&b| [ESCAPE_GLYPH_BYTE, NUMERAL_ESCAPE_BASE + (b - b'0')])
        .collect()
}

impl Font {
    /// Load the font from an `extracted/` root containing `font/` artifacts.
    pub fn load_from_extracted(root: impl AsRef<Path>) -> Result<Self> {
        let root = root.as_ref();
        let font_dir = root.join("font");
        if !font_dir.is_dir() {
            bail!(
                "no `font/` dir under {} - run `legaia-extract` (writes extracted/font/) or `font-extract --disc <bin>`",
                root.display()
            );
        }
        let atlas_path = font_dir.join("dialog_font_atlas.png");
        let widths_path = font_dir.join("dialog_font_widths.csv");
        Self::load_paths(&atlas_path, &widths_path)
    }

    /// Lower-level loader: explicit paths to the atlas PNG and widths CSV.
    pub fn load_paths(atlas_png: &Path, widths_csv: &Path) -> Result<Self> {
        let widths = parse_widths_csv(widths_csv)
            .with_context(|| format!("parse widths CSV {}", widths_csv.display()))?;
        let (mut atlas_rgba, atlas_w, atlas_h) = decode_atlas_png(atlas_png)
            .with_context(|| format!("decode {}", atlas_png.display()))?;
        let expected_w = COLS * GLYPH_W;
        let expected_h = ROWS * GLYPH_H;
        if atlas_w != expected_w || atlas_h != expected_h {
            bail!(
                "atlas dimensions {atlas_w}x{atlas_h} don't match expected {expected_w}x{expected_h}",
            );
        }
        // Whitewash the fill pixels only. The extracted atlas bakes two
        // CLUT-row colours into the texels: `(131,131,131)` for the
        // glyph fill and `(32,32,32)` for a drop-shadow offset +1,+1
        // from each fill pixel (retail PSX-era font convention; see
        // `extracted/font/dialog_font_atlas.png` - the shadow is the
        // visible second tone in every glyph cell).
        //
        // Retail's renderer picks the fill colour at draw time via
        // per-context CLUT swaps. Our `texel.rgb * color.rgb` shader
        // mirrors that, but only if the fill texel is pure white -
        // otherwise the tint can never reach retail's brightness (e.g.
        // the load-screen `(206,206,206)` requires a `>1.0` multiplier
        // against the baked `(131,131,131)`, which clamps).
        //
        // The shadow texels stay dark, at [`FONT_SHADOW_TEXEL`]: the grey
        // that lands on retail's fixed `(33,33,33)` shadow under the tier-7
        // ink, whatever tone the extraction baked them in.
        for px in atlas_rgba.as_chunks_mut::<4>().0 {
            if px[3] == 0 {
                continue;
            }
            let v = if px[0] >= 0x80 && px[1] >= 0x80 && px[2] >= 0x80 {
                0xFF
            } else {
                FONT_SHADOW_TEXEL
            };
            px[0] = v;
            px[1] = v;
            px[2] = v;
            if v != 0xFF {
                px[3] = FONT_SHADOW_ALPHA;
            }
        }
        Ok(Self {
            widths,
            atlas_rgba,
            atlas_w,
            atlas_h,
            escapes: Vec::new(),
            disc_escapes: 0,
            sprite_cells: Default::default(),
            dialog_face: None,
        })
    }

    /// Build a placeholder font with no Sony bytes - every glyph cell is a
    /// solid white rect, every printable char has a fixed advance. Useful
    /// for engines that don't have the extracted atlas yet (e.g. CI smoke
    /// runs, or end-users who haven't run `font-extract`); HUD text renders
    /// as visible white blocks instead of crashing.
    ///
    /// Engines should prefer [`Font::load_from_extracted`] when the atlas
    /// is available - the placeholder is purely a fallback.
    pub fn placeholder() -> Self {
        let atlas_w = COLS * GLYPH_W;
        let atlas_h = ROWS * GLYPH_H;
        let mut atlas_rgba = vec![0u8; (atlas_w * atlas_h * 4) as usize];
        // Built-in 5×7 bitmap font centred in each 14×15 cell. Bytes that
        // are neither ASCII nor an accented letter fall through to the unknown
        // glyph (a hollow box) so non-ASCII text is still distinguishable
        // from missing glyphs.
        const GLYPH_PX_W: u32 = 5;
        const GLYPH_PX_H: u32 = 7;
        const PAD_X: u32 = (GLYPH_W - GLYPH_PX_W) / 2;
        const PAD_Y: u32 = (GLYPH_H - GLYPH_PX_H) / 2;
        for c in FIRST_CHAR..=0xFFu8 {
            let Some((ox, oy)) = Self::glyph_origin(c) else {
                continue;
            };
            for (col, row) in builtin::pixels(c) {
                let x = ox + PAD_X + col as u32;
                let y = (oy + PAD_Y).saturating_add_signed(row);
                let off = ((y * atlas_w + x) * 4) as usize;
                atlas_rgba[off..off + 4].fill(255);
            }
        }
        // Fixed-width 8 px advance for every printable char.
        let mut widths = [0u8; 256];
        for w in widths.iter_mut().take(256).skip(FIRST_CHAR as usize) {
            *w = 8;
        }
        Self {
            widths,
            atlas_rgba,
            atlas_w,
            atlas_h,
            escapes: Vec::new(),
            disc_escapes: 0,
            sprite_cells: Default::default(),
            dialog_face: None,
        }
    }

    /// Build the real proportional dialog font straight from a disc, no
    /// mednafen save state required: the 4bpp font TIM carried in `PROT.DAT`
    /// (at [`FONT_TIM_PROT_DAT_OFFSET`]) supplies the glyph bitmaps, and
    /// `SCUS_942.54` the per-character advance table (VA `0x80073F1C`).
    ///
    /// Produces the identical whitewashed atlas [`Font::load_from_extracted`]
    /// yields from `extracted/font/` (fill texels → pure white, the
    /// `(32,32,32)` drop-shadow texels preserved), so a disc-only consumer -
    /// the WASM site - renders text byte-for-byte like native without the
    /// extracted artifacts.
    ///
    /// `font_tim` is the TIM slice starting at [`FONT_TIM_PROT_DAT_OFFSET`]
    /// (read at least [`FONT_TIM_LEN`] bytes); `scus` is the whole executable.
    pub fn from_disc_tim_and_scus(font_tim: &[u8], scus: &[u8]) -> Result<Self> {
        let indexed = decode_font_tim(font_tim).context("decode dialog-font TIM")?;
        let atlas_rgba = pack_stencil_atlas(&indexed);
        let widths = read_scus_widths(scus).context("read dialog-font width table")?;
        Ok(Self {
            widths,
            atlas_rgba,
            atlas_w: COLS * GLYPH_W,
            atlas_h: ROWS * GLYPH_H,
            escapes: Vec::new(),
            disc_escapes: 0,
            sprite_cells: Default::default(),
            dialog_face: None,
        })
    }

    /// [`Font::from_disc_tim_and_scus`] with the accented letters of
    /// [`latin`] built from the disc's own ([`accent_font`]), for a menu that
    /// shows text the disc does not carry: a language's name, a folder's.
    pub fn from_disc_with_accents(font_tim: &[u8], scus: &[u8]) -> Result<Self> {
        let mut font = Self::from_disc_tim_and_scus(font_tim, scus)?;
        let page = accent_font::FontPage::from_tim(font_tim)?;
        let built = accent_font::build_accent_font(&page, &font.widths);
        font.atlas_rgba = pack_stencil_atlas(built.page.indexed());
        font.widths = built.widths;
        Ok(font)
    }

    /// Append the `0xCE` escape sprites (controller buttons and icons,
    /// [`escape_icons::EscapeIcons`]) to the atlas, so [`Font::layout`]
    /// places them where retail's line renderer `FUN_80036888` draws them:
    /// at the pen, `y_offset` down, advancing the pen by the escape table's
    /// own width. The atlas grows downward; a host reads its size off
    /// [`Font::atlas_dimensions`] as always.
    // PORT: FUN_80036888 (0x80036968..0x80036A10, the sprite-escape arm)
    pub fn with_escape_icons(mut self, icons: &escape_icons::EscapeIcons) -> Self {
        let (aw, base_h) = (self.atlas_w, self.atlas_h);
        let (mut x, mut y, mut row_h) = (0u32, base_h, 0u32);
        // The other makers' buttons go after the disc's own cells.
        let drawn = icons.get(0).map(button_pictures::drawn_icons);
        let drawn: Vec<_> = drawn.into_iter().flatten().map(Some).collect();
        self.disc_escapes = icons.icons.len();
        let mut cells = Vec::with_capacity(icons.icons.len() + drawn.len());
        for icon in icons.icons.iter().chain(&drawn) {
            let Some(icon) = icon.as_ref().filter(|i| i.w > 0 && i.w <= aw) else {
                cells.push(None);
                continue;
            };
            if x + icon.w > aw {
                x = 0;
                y += row_h;
                row_h = 0;
            }
            cells.push(Some((x, y, icon)));
            x += icon.w;
            row_h = row_h.max(icon.h);
        }
        let new_h = y + row_h;
        self.atlas_rgba.resize((aw * new_h * 4) as usize, 0);
        self.escapes = cells
            .into_iter()
            .map(|c| {
                c.map(|(cx, cy, icon)| {
                    for r in 0..icon.h {
                        let src = (r * icon.w * 4) as usize;
                        let dst = (((cy + r) * aw + cx) * 4) as usize;
                        let n = (icon.w * 4) as usize;
                        self.atlas_rgba[dst..dst + n].copy_from_slice(&icon.rgba[src..src + n]);
                    }
                    EscapeCell {
                        atlas_x: cx,
                        atlas_y: cy,
                        w: icon.w,
                        h: icon.h,
                        y_offset: icon.y_offset,
                        advance: icon.advance,
                    }
                })
            })
            .collect();
        self.atlas_h = new_h;
        self
    }

    /// [`Font::with_escape_icons`] straight off the disc: `prot_head` is
    /// `PROT.DAT` from [`escape_icons::ICON_PROT_DAT_OFFSET`] (at least
    /// [`escape_icons::ICON_PROT_DAT_LEN`] bytes), `scus` the executable. A
    /// source that does not decode leaves the font as it was (escapes lay
    /// out as nothing).
    pub fn with_escape_icons_from_disc(self, prot_head: &[u8], scus: &[u8]) -> Self {
        match escape_icons::EscapeIcons::from_disc(prot_head, scus) {
            Ok(icons) => self.with_escape_icons(&icons),
            Err(_) => self,
        }
    }

    /// Append menu sprite cells ([`sprite_cell_ids`]) below the atlas, the
    /// way [`Font::with_escape_icons`] appends the escape sprites, so a menu
    /// text pass can draw them off the same texture as its glyphs. A cell
    /// wider than the atlas or with short pixels is skipped.
    pub fn with_sprite_cells(mut self, cells: &[SpriteCellSrc]) -> Self {
        let (aw, base_h) = (self.atlas_w, self.atlas_h);
        let (mut x, mut y, mut row_h) = (0u32, base_h, 0u32);
        let mut placed = Vec::new();
        for c in cells {
            if c.w == 0 || c.w > aw || c.rgba.len() < (c.w * c.h * 4) as usize {
                continue;
            }
            if x + c.w > aw {
                x = 0;
                y += row_h;
                row_h = 0;
            }
            placed.push((x, y, c));
            x += c.w;
            row_h = row_h.max(c.h);
        }
        let new_h = y + row_h;
        self.atlas_rgba.resize((aw * new_h * 4) as usize, 0);
        for (cx, cy, c) in placed {
            for r in 0..c.h {
                let src = (r * c.w * 4) as usize;
                let dst = (((cy + r) * aw + cx) * 4) as usize;
                let n = (c.w * 4) as usize;
                self.atlas_rgba[dst..dst + n].copy_from_slice(&c.rgba[src..src + n]);
            }
            self.sprite_cells.insert(
                c.id,
                EscapeCell {
                    atlas_x: cx,
                    atlas_y: cy,
                    w: c.w,
                    h: c.h,
                    y_offset: 0,
                    advance: c.w as u8,
                },
            );
        }
        self.atlas_h = new_h;
        self
    }

    /// The atlas cell of menu sprite `id` ([`sprite_cell_ids`]), when
    /// attached ([`Font::with_sprite_cells`]).
    pub fn sprite_cell(&self, id: u16) -> Option<EscapeCell> {
        self.sprite_cells.get(&id).copied()
    }

    /// Whether the kind-4 list's page triangles have their own 8x8 cells.
    pub fn has_page_arrow_cells(&self) -> bool {
        self.sprite_cells.contains_key(&sprite_cell_ids::PAGE_NEXT)
    }

    /// The atlas cell of escape operand `index`, when the sprites are
    /// attached ([`Font::with_escape_icons`]): the disc's sprite, or for a pad
    /// button the picture [`button_pictures::set_button_pictures`] names.
    pub fn escape_cell(&self, index: u8) -> Option<EscapeCell> {
        let own = (usize::from(index) < self.disc_escapes).then_some(usize::from(index))?;
        let at = button_pictures::cell_index(index, self.disc_escapes);
        self.escapes
            .get(at)
            .copied()
            .flatten()
            .or_else(|| self.escapes.get(own).copied().flatten())
    }

    /// Try to load from `extracted/`, falling back to a placeholder font
    /// when the artifacts aren't present. Logs a warning so the player
    /// knows text will render as white blocks.
    pub fn load_or_placeholder(root: impl AsRef<Path>) -> Self {
        match Self::load_from_extracted(root) {
            Ok(f) => f,
            Err(e) => {
                log::warn!(
                    "dialog font not loaded ({:#}); falling back to placeholder",
                    e
                );
                Self::placeholder()
            }
        }
    }

    /// Atlas dimensions (pixels).
    pub fn atlas_dimensions(&self) -> (u32, u32) {
        (self.atlas_w, self.atlas_h)
    }

    /// Atlas RGBA8 pixels (row-major, `atlas_w * atlas_h * 4` bytes).
    pub fn atlas_rgba(&self) -> &[u8] {
        &self.atlas_rgba
    }

    /// The atlas with the drop-shadow texels made transparent: for text on a
    /// light surface, where the shadow would smear into a dark ink.
    pub fn atlas_rgba_without_shadow(&self) -> Vec<u8> {
        let mut out = self.atlas_rgba.clone();
        for px in out.as_chunks_mut::<4>().0 {
            if px[3] == FONT_SHADOW_ALPHA && px[0] == FONT_SHADOW_TEXEL {
                px[3] = 0;
            }
        }
        out
    }

    /// Attach the PAL builds' second face: the glyph page and width table
    /// their line renderer switches to whenever the per-call glyph padding
    /// is non-zero, which is every field dialog row.
    ///
    /// The four PAL renderers (French `0x80037088`, the `FUN_80036888`
    /// sibling) keep the USA walk and add one test of the padding word at
    /// each end of it. The advance (`0x8003740C..0x80037454`) reads
    /// `widths[c] + 1` from the table the USA build has when the padding is
    /// zero, and `wide[c] + pad + 1` from a second table `0xE0` bytes past
    /// it otherwise. The draw mode closing the line (`0x80037464..0x800374B8`)
    /// names texture page `0x0E`, VRAM `(896, 0)`, when it is zero and page
    /// `0x15`, VRAM `(320, 256)`, otherwise. The cell a byte addresses is
    /// the same on both pages.
    ///
    /// `font_tim` is the page uploaded at `(320, 256)`, `widths` the second
    /// table indexed by character byte. The page is appended to the atlas.
    // PORT: FUN_80036888 (PAL sibling: the padded-line face, French 0x8003740C..0x800374B8)
    pub fn with_dialog_face(mut self, font_tim: &[u8], widths: [u8; 256]) -> Result<Self> {
        let indexed = disc_source::decode_font_tim_at(font_tim, DIALOG_FACE_VRAM)
            .context("decode dialog-face TIM")?;
        let page = disc_source::pack_stencil_atlas(&indexed);
        let page_w = COLS * GLYPH_W;
        let page_h = ROWS * GLYPH_H;
        let (aw, base_h) = (self.atlas_w, self.atlas_h);
        if aw < page_w {
            anyhow::bail!("atlas narrower than a glyph page");
        }
        self.atlas_rgba
            .resize((aw * (base_h + page_h) * 4) as usize, 0);
        for r in 0..page_h {
            let src = (r * page_w * 4) as usize;
            let dst = ((base_h + r) * aw * 4) as usize;
            let n = (page_w * 4) as usize;
            self.atlas_rgba[dst..dst + n].copy_from_slice(&page[src..src + n]);
        }
        self.atlas_h = base_h + page_h;
        self.dialog_face = Some(DialogFace {
            widths,
            atlas_y: base_h,
        });
        Ok(self)
    }

    /// Replace the menu face's advance table. A PAL build keeps two tables:
    /// the one its unpadded lines advance by (menus, names, lists) and,
    /// `0xE0` bytes on, the one its padded lines do - and it is the second
    /// that carries the NA table's bytes, so a reader of the NA table's
    /// address in USA coordinates gets the dialog face's advances. The host
    /// hands the first table here.
    pub fn with_widths(mut self, widths: [u8; 256]) -> Self {
        self.widths = widths;
        self
    }

    /// `true` when the PAL dialog face is attached.
    pub fn has_dialog_face(&self) -> bool {
        self.dialog_face.is_some()
    }

    /// The pen advance of `c` on a line drawn with glyph padding `pad`:
    /// [`Self::advance_of`] plus the padding, from the dialog face's table
    /// when one is attached and the padding is non-zero.
    pub fn advance_padded(&self, c: u8, pad: u32) -> u32 {
        match &self.dialog_face {
            Some(face) if pad != 0 && c >= FIRST_CHAR => {
                face.widths[c as usize] as u32 + INTER_GLYPH_PAD as u32 + pad
            }
            _ => self.advance_of(c) + pad,
        }
    }

    /// The glyph padding the crawl roller draws its lines with. The NA
    /// roller `FUN_80037174` leaves the padding word alone and it reads `0`
    /// under a crawl; the PAL roller saves it, stores `1` around its measure
    /// and draw calls and restores it (Spanish `0x80038364..0x80038394`:
    /// `lw s0`, `sw 1`, `jal` measure, `jal` draw, `sw s0`), so a PAL crawl
    /// line is in the dialog face.
    // PORT: FUN_80037174 (PAL sibling: the padding word around the line, Spanish 0x80038364..0x80038394)
    pub fn crawl_glyph_pad(&self) -> u32 {
        u32::from(self.dialog_face.is_some())
    }

    /// Rows a pager row's glyph cells draw above its pen on this build: `1`
    /// with the PAL dialog face, `0` on the NA face.
    ///
    /// Measured, not read off the renderer: retail recordings of the four PAL
    /// discs put the first ink row of `map01`'s title card at `box_y + 2`
    /// (box at `y = 0x5A`, ink from rows `92`, `107`, `122`), and the Spanish
    /// one an ordinary box's too (a Rim Elm talk, box at `y = 16`, ink from
    /// row `18`): the rows the NA disc's ink takes, while the PAL face's
    /// capitals start one row lower in their cells than the NA face's.
    pub fn pager_row_lift(&self) -> i32 {
        i32::from(self.dialog_face.is_some())
    }

    /// What a crawl line's `0x1F` lead adds to the roller's measure of it:
    /// the measure walks every byte (`widths[b] + pad + 1`), the lead
    /// included, from the table the line's padding selects.
    pub fn crawl_lead_advance(&self) -> u32 {
        let pad = self.crawl_glyph_pad();
        let width = match &self.dialog_face {
            Some(face) => face.widths[0x1F],
            // The NA table's byte for `0x1F` (`0x80073F3B`) is `0`.
            None => 0,
        };
        u32::from(width) + pad + INTER_GLYPH_PAD as u32
    }

    /// Atlas rows to add to a glyph cell's origin on a line drawn with glyph
    /// padding `pad`: the dialog face's page, or `0`.
    pub fn face_atlas_y(&self, pad: u32) -> u32 {
        match &self.dialog_face {
            Some(face) if pad != 0 => face.atlas_y,
            _ => 0,
        }
    }

    /// Pixel advance for character `c`. Returns `0` for characters outside
    /// the printable range (e.g. `\0`, control bytes).
    pub fn advance_of(&self, c: u8) -> u32 {
        if c < FIRST_CHAR {
            return 0;
        }
        self.widths[c as usize] as u32 + INTER_GLYPH_PAD as u32
    }

    /// Try to load the runtime escape table from
    /// `<extracted>/font/dialog_font_metadata.json`. Returns `None` when
    /// the metadata file is missing or doesn't contain an `escape_table`
    /// field - engines that don't need substitution can ignore this.
    pub fn load_escape_table(extracted_root: impl AsRef<Path>) -> Result<Option<EscapeTable>> {
        let path = extracted_root
            .as_ref()
            .join("font")
            .join("dialog_font_metadata.json");
        if !path.is_file() {
            return Ok(None);
        }
        let text =
            std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
        let table =
            EscapeTable::from_json(&text).with_context(|| format!("parse {}", path.display()))?;
        Ok(Some(table))
    }
}

/// The 256-byte per-character advance table (VA `0x80073F1C`) read
/// straight out of `SCUS_942.54`, for a consumer that measures text without
/// an atlas (the name-entry screen's width cap). `None` when the executable
/// does not reach the table.
pub fn scus_width_table(scus: &[u8]) -> Option<[u8; 256]> {
    read_scus_widths(scus).ok()
}

/// Helper for tests + tooling: synthesize a deterministic font with a fixed
/// width table and an all-white atlas. Lets crates that depend on this one
/// run unit tests without an `extracted/font/` tree.
pub fn synthetic_for_tests() -> Font {
    let mut widths = [0u8; 256];
    for (b, w) in widths.iter_mut().enumerate().take(0x100).skip(0x20) {
        *w = ((b as u8) % 9 + 4).min(9);
    }
    let atlas_w = COLS * GLYPH_W;
    let atlas_h = ROWS * GLYPH_H;
    let atlas_rgba = vec![0xFFu8; (atlas_w * atlas_h * 4) as usize];
    Font {
        widths,
        atlas_rgba,
        atlas_w,
        atlas_h,
        escapes: Vec::new(),
        disc_escapes: 0,
        sprite_cells: Default::default(),
        dialog_face: None,
    }
}

#[cfg(test)]
mod placeholder_tests {
    use super::*;

    #[test]
    fn placeholder_has_expected_dimensions() {
        let f = Font::placeholder();
        let (w, h) = f.atlas_dimensions();
        assert_eq!(w, COLS * GLYPH_W);
        assert_eq!(h, ROWS * GLYPH_H);
    }

    #[test]
    fn placeholder_widths_are_fixed_8_for_printables() {
        let f = Font::placeholder();
        for c in FIRST_CHAR..=0x7E {
            assert!(f.advance_of(c) >= 8, "advance for 0x{c:02x} should be >= 8");
        }
        // Non-printable still 0.
        assert_eq!(f.advance_of(0x05), 0);
    }
}

#[cfg(test)]
mod export_tests {
    use super::*;

    /// Build the same synthetic TIM + SCUS as
    /// `from_disc_tim_and_scus_stencils_and_reads_widths`, export a font dir,
    /// and assert the artifact set exists and round-trips through the
    /// standard extracted-artifact loaders.
    #[test]
    fn export_extracted_font_dir_roundtrips_through_loaders() {
        let stride = 64 * 2;
        let mut page = vec![0u8; stride * 256];
        // Paint 'A' fill + shadow like the from_disc test does.
        page[32 * stride + 16 / 2] = 15; // (16,32) low nibble = fill
        page[32 * stride + 17 / 2] |= 14 << 4; // (17,32) high nibble = shadow

        let mut tim = Vec::new();
        tim.extend_from_slice(&0x10u32.to_le_bytes());
        tim.extend_from_slice(&0x8u32.to_le_bytes());
        tim.extend_from_slice(&44u32.to_le_bytes());
        tim.extend_from_slice(&0u16.to_le_bytes());
        tim.extend_from_slice(&510u16.to_le_bytes());
        tim.extend_from_slice(&16u16.to_le_bytes());
        tim.extend_from_slice(&1u16.to_le_bytes());
        tim.extend_from_slice(&[0u8; 32]);
        tim.extend_from_slice(&((4 + 8 + page.len()) as u32).to_le_bytes());
        tim.extend_from_slice(&896u16.to_le_bytes());
        tim.extend_from_slice(&0u16.to_le_bytes());
        tim.extend_from_slice(&64u16.to_le_bytes());
        tim.extend_from_slice(&256u16.to_le_bytes());
        tim.extend_from_slice(&page);

        // Minimal PSX-EXE covering both the width table and the escape table.
        let t_addr = SCUS_LOAD_ADDR_FALLBACK;
        let escape_off = (ESCAPE_TABLE_RAM - t_addr) as usize + PSX_EXE_HEADER as usize;
        let widths_off = (WIDTH_TABLE_RAM - t_addr) as usize + PSX_EXE_HEADER as usize;
        let mut scus = vec![0u8; escape_off + ESCAPE_TABLE_ENTRIES * 4];
        scus[0..8].copy_from_slice(b"PS-X EXE");
        scus[0x18..0x1C].copy_from_slice(&t_addr.to_le_bytes());
        scus[widths_off + 0x41] = 12;
        scus[escape_off] = 55; // entry 0 string_id lo byte
        scus[escape_off + 2] = 16; // entry 0 advance_px

        let out = std::env::temp_dir().join("legaia-font-export-test");
        let _ = std::fs::remove_dir_all(&out);
        export_extracted_font_dir(&tim, &scus, &out).unwrap();

        for name in [
            "dialog_font_atlas.png",
            "dialog_font_sheet.png",
            "dialog_font_widths.csv",
            "dialog_font_metadata.json",
            "dialog_font_vram_4bpp.bin",
        ] {
            assert!(out.join(name).exists(), "missing artifact {name}");
        }

        // The exported artifacts must load into the same Font the direct
        // disc path builds.
        let direct = Font::from_disc_tim_and_scus(&tim, &scus).unwrap();
        let loaded = Font::load_paths(
            &out.join("dialog_font_atlas.png"),
            &out.join("dialog_font_widths.csv"),
        )
        .unwrap();
        assert_eq!(direct.atlas_rgba(), loaded.atlas_rgba());
        assert_eq!(direct.advance_of(b'A'), loaded.advance_of(b'A'));

        // Escape table loads through the standard metadata reader.
        let root = out.parent().unwrap();
        // load_escape_table expects `<root>/font/...`; check via from_json.
        let _ = root;
        let meta = std::fs::read_to_string(out.join("dialog_font_metadata.json")).unwrap();
        let table = EscapeTable::from_json(&meta).unwrap();
        assert_eq!(table.entries.len(), ESCAPE_TABLE_ENTRIES);
        assert_eq!(table.entries[0].string_id, 55);
        assert_eq!(table.entries[0].advance_px, 16);

        // Raw page bytes round-trip exactly.
        let raw = std::fs::read(out.join("dialog_font_vram_4bpp.bin")).unwrap();
        assert_eq!(raw, page);

        let _ = std::fs::remove_dir_all(&out);
    }
}
