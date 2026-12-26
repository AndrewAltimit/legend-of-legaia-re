//! Battle-records screen draw-list builder (world-map dev-menu "records"
//! page). This is the render half of `FUN_801ED710`, whose data model
//! (value clamping, play-time decomposition, treasure percentage) is ported
//! renderer-free in `legaia_engine_dev_menu::dev_menu_leaves::records_screen`.
//!
//! The retail routine takes `(param_1 = x origin, param_2 = y origin)` and
//! draws a fixed grid of labels + zero/blank-padded decimal fields via three
//! GPU-packet leaves - `FUN_8003cc98` (string label), `FUN_80034b78`
//! (blank-padded decimal), `FUN_80034e4c` (zero-padded decimal) - plus the
//! separator-glyph primitive `FUN_8003c1f8` and the per-character portrait
//! icon `FUN_8002c488`. Every draw offset below is expressed relative to the
//! `(x, y)` origin, so it is load-base independent and read straight off the
//! disassembly's `param_1 + N` / `param_2 + N` immediates.
//!
//! What this module ports is the *layout* - the emit order, the per-field
//! screen offsets, the digit-field widths and pad mode, and the per-field ink
//! staging id (`_DAT_8007b454`). The icons (`FUN_8002c488`: the `TIME` tag
//! `0x63`, the portraits `0x86 + character` and their frame `0x8a`) are atlas
//! sprites, [`records_screen_sprites_for`], beside the text of
//! [`records_screen_draws_for`]. The English heading strings are supplied by the
//! caller (`RecordsLabels`) so no game text lives in this crate.
//!
//! PORT: FUN_801ED710 - battle-records screen renderer (layout + emit order)
//! REF: FUN_80034e4c - zero-padded fixed-width decimal field (`crate::menu::decimal_field`)
//! REF: FUN_8003c1f8 - the separator-glyph primitive this screen's `Symbol`
//! fields draw through. Its port is
//! `crate::menu::window_painters::separator_glyph_draws`, shared with
//! window 37's quantity row, which pins the same glyph id space from the
//! other end.
//!
//! Source: `ghidra/scripts/funcs/overlay_world_map_801ed710.txt`.
//!
//! # Where the numbers come from
//!
//! Retail reads every field off the **save block** base `0x80084140`, and
//! the four-character record array starts `0x5C8` into that block
//! (`0x80084708`). So each per-character displacement in the disassembly is
//! a record offset plus `0x5C8` - [`SAVE_BLOCK_TO_RECORD`] - which is what
//! turns the screen's reads into something a host holding a
//! `0x414`-byte record can serve. [`RecordCounters`] is that rebase; the
//! same arithmetic reconciles `battle-action.md`'s `+0x6BC` / `+0x6C0` with
//! the record's `+0xF4` / `+0xF8` ability bitfield.
//!
//! Three values on the page are **not** per-character and live in the block
//! itself: `No. of Battles` (`0x800846A4`), `No. of Escapes`
//! (`0x800846A8`) and the 1/60 s play-time counter (`0x800845DC`). The
//! treasure line's found/total pair is slots 0 and 1 of the field VM's
//! script-counter table (`DAT_801C6460` / `DAT_801C6462`), not a save-block
//! field at all. With a total of zero or less the line still reads
//! `found / total`; only its percentage half is dropped.
//!
//! # Wiring status
//!
//! Both play hosts draw this page from their developer-menu host - the
//! engine's stand-in for the retail world-map dev menu the records page is a
//! row of: the native window behind the `LEGAIA_DEV_MENU` opt-in
//! (`window/dev_menu.rs`) and the browser play page behind its session-only
//! Dev-menu checkbox (`web-play/src/play_dev_menu.rs`). Both feed the six
//! per-character counters through [`RecordCounters`], the play clock from
//! `World::clock.records_play_seconds` (`_DAT_800845DC`, written by op
//! `4C EE`), the battle / escape tallies from
//! `PartyState::record_tally` (counted by `World::enter_battle` and the Run
//! roll's success arm) and the treasure pair from the world's
//! script-counter slots. The end-of-game soft reset draws the same page.

use crate::{SpriteDraw, TextDraw, text_draws_for};

/// Max learnable Hyper Arts (`FUN_801ED710` draws `NN / 15`).
pub const HYPER_ARTS_MAX: i64 = 0xF;
/// Max learnable magics (`FUN_801ED710` draws `NN / 22`).
pub const MAGIC_MAX: i64 = 0x16;

/// Distance from the save-block base `0x80084140` retail addresses this
/// screen's fields off to the character-record base `0x80084708`.
///
/// Every per-character displacement in `FUN_801ED710` is a record offset
/// plus this constant, and the stride (`0x414`) is the same on both sides,
/// so subtracting it once rebases the whole loop onto a bare record.
pub const SAVE_BLOCK_TO_RECORD: usize = 0x5C8;

/// Record-relative offsets of the six per-character counters the records
/// page prints, each the retail displacement less [`SAVE_BLOCK_TO_RECORD`].
///
/// The two byte fields are list **lengths**, not scalars: `+0x185` counts
/// the learned-Arts id list that runs from `+0x186` (the Arts-panel
/// renderer reads the same pair), and `+0x13C` counts the learned-magic id
/// list from `+0x13D` - the byte window 7's prompt substitutes a glyph out
/// of (`crate::menu::window_painters::char_prompt_draws_for`).
pub mod record_offset {
    /// `lw` at save-block `+0x6B4` - max hits.
    pub const MAX_HITS: usize = 0xEC;
    /// `lw` at save-block `+0x6B0` - max damage.
    pub const MAX_DAMAGE: usize = 0xE8;
    /// `lw` at save-block `+0x660` - knockouts.
    pub const KNOCKOUTS: usize = 0x98;
    /// `lw` at save-block `+0x664` - monsters defeated.
    pub const MONSTERS_DEFEATED: usize = 0x9C;
    /// `lbu` at save-block `+0x74D` - learned-Arts list length.
    pub const HYPER_ARTS: usize = 0x185;
    /// `lbu` at save-block `+0x704` - learned-magic list length.
    pub const MAGIC: usize = 0x13C;
}

/// The six per-character counters `FUN_801ED710` reads out of one
/// `0x414`-byte character record, unclamped.
///
/// The display caps live in the model
/// (`legaia_engine_dev_menu::dev_menu_leaves::records_screen`); this is only the
/// read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RecordCounters {
    pub max_hits: u32,
    pub max_damage: u32,
    pub knockouts: u32,
    pub monsters_defeated: u32,
    pub hyper_arts: u8,
    pub magic: u8,
}

/// Read one character record's records-page counters.
///
/// The four wide fields are full `lw` words and the two counts are `lbu`
/// bytes, matching the widths retail loads them at. `None` when the slice is
/// too short to hold the highest field.
///
/// PORT: FUN_801ED710 (per-character record reads)
pub fn record_counters(record: &[u8]) -> Option<RecordCounters> {
    let word = |off: usize| -> Option<u32> {
        let b = record.get(off..off + 4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    Some(RecordCounters {
        max_hits: word(record_offset::MAX_HITS)?,
        max_damage: word(record_offset::MAX_DAMAGE)?,
        knockouts: word(record_offset::KNOCKOUTS)?,
        monsters_defeated: word(record_offset::MONSTERS_DEFEATED)?,
        hyper_arts: *record.get(record_offset::HYPER_ARTS)?,
        magic: *record.get(record_offset::MAGIC)?,
    })
}

/// The English heading labels the records screen prints. Supplied by the
/// caller so the strings stay out of this crate (the retail pointers are
/// `s_No__of_Battles_801cf51c` .. `s_Treasure_801cf590`, in emit order).
#[derive(Debug, Clone, Copy)]
pub struct RecordsLabels<'a> {
    pub battles: &'a str,
    pub escapes: &'a str,
    pub max_hits: &'a str,
    pub max_damage: &'a str,
    pub knockouts: &'a str,
    pub monsters_defeated: &'a str,
    pub hyper_arts: &'a str,
    pub magic: &'a str,
    pub treasure: &'a str,
    /// Trailing "%" glyph label after the treasure percentage.
    pub percent: &'a str,
}

/// The display-ready records model, mirroring
/// `legaia_engine_dev_menu::dev_menu_leaves::RecordsScreen`. The shell builds it
/// from that model and adds the caller-owned labels.
#[derive(Debug, Clone, Copy)]
pub struct RecordsScreenView<'a> {
    pub battles: u32,
    pub escapes: u32,
    pub play_hours: i32,
    pub play_minutes: i32,
    pub play_seconds: i32,
    pub max_hits: [u32; 3],
    pub max_damage: [u32; 3],
    pub knockouts: [u32; 3],
    pub monsters_defeated: [u32; 3],
    pub hyper_arts: [u8; 3],
    pub magic: [u8; 3],
    /// Treasure found / total counts (`DAT_801c6460` / `DAT_801c6462`).
    pub treasure_found: i32,
    pub treasure_total: i32,
    /// Percentage `found*100/total` and the two-digit fractional remainder.
    pub treasure_percent: i32,
    pub treasure_fraction: i32,
    /// Whether the treasure line's percentage half draws (`0 < total`).
    /// Its `found / total` half always draws: the `blez` at `0x801EDDC8`
    /// skips only the percentage, the point, the fraction and the `%`.
    pub treasure_percent_shown: bool,
    pub labels: RecordsLabels<'a>,
}

/// One draw the records screen emits, in retail emit order. This structured
/// form is what the unit tests assert against - positions, digit widths, pad
/// mode and ink id are all checkable without going through the font atlas.
#[derive(Debug, Clone, PartialEq)]
pub enum RecordsField {
    /// A heading label (`FUN_8003cc98`) at `(x, y)`.
    Label {
        x: i32,
        y: i32,
        text: String,
        ink: u8,
    },
    /// A right-aligned decimal field. `zero_pad = true` is the leading-zero
    /// primitive `FUN_80034e4c`; `false` is the blank-padded `FUN_80034b78`.
    Number {
        x: i32,
        y: i32,
        value: i64,
        digits: u8,
        zero_pad: bool,
        ink: u8,
    },
    /// A single separator glyph (`FUN_8003c1f8`): `':'` (glyph 9), `'/'`
    /// (glyph 6) or `'.'` (glyph 0xD).
    Symbol { x: i32, y: i32, ch: char, ink: u8 },
    /// A UI icon (`FUN_8002c488`): [`ICON_TIME`], a portrait at
    /// [`ICON_PORTRAIT_FIRST`] `+ character`, or [`ICON_PORTRAIT_FRAME`].
    Icon { x: i32, y: i32, id: u8 },
}

/// The `TIME` tag's icon id (`li a2,0x63` at `0x801ED81C`).
pub const ICON_TIME: u8 = 0x63;
/// The first character's portrait icon (`addiu a2,s2,0x86`).
pub const ICON_PORTRAIT_FIRST: u8 = 0x86;
/// The frame round a portrait, drawn at the portrait's own pen.
pub const ICON_PORTRAIT_FRAME: u8 = 0x8A;
/// The frame's seat bias, its record's `+0x08` / `+0x0A`.
const PORTRAIT_FRAME_BIAS: i32 = -8;

// Ink staging ids FUN_801ED710 writes to `_DAT_8007b454` before each field.
const INK_LABEL: u8 = 7; // white heading
const INK_BATTLES: u8 = 5;
const INK_MAX_HITS: u8 = 6;
const INK_MAX_DAMAGE: u8 = 6;
const INK_KNOCKOUTS: u8 = 9;
const INK_MONSTERS: u8 = 4;
const INK_HYPER_ARTS: u8 = 5;
const INK_MAGIC: u8 = 3;
const INK_TREASURE: u8 = 6;

// Per-character band row pitch (`iVar += 0x13` in every per-char loop).
const ROW_PITCH: i32 = 0x13;

/// Build the ordered field list from the records view at origin `(x, y)`.
///
/// PORT: FUN_801ED710
pub fn records_screen_fields(view: &RecordsScreenView<'_>, pen: (i32, i32)) -> Vec<RecordsField> {
    let (x, y) = pen;
    let mut out = Vec::new();
    let l = &view.labels;

    let label = |out: &mut Vec<RecordsField>, s: &str, lx: i32, ly: i32| {
        out.push(RecordsField::Label {
            x: lx,
            y: ly,
            text: s.to_string(),
            ink: INK_LABEL,
        });
    };
    let num =
        |out: &mut Vec<RecordsField>, v: i64, nx: i32, ny: i32, digits: u8, zp: bool, ink: u8| {
            out.push(RecordsField::Number {
                x: nx,
                y: ny,
                value: v,
                digits,
                zero_pad: zp,
                ink,
            });
        };
    let sym = |out: &mut Vec<RecordsField>, ch: char, sx: i32, sy: i32, ink: u8| {
        out.push(RecordsField::Symbol {
            x: sx,
            y: sy,
            ch,
            ink,
        });
    };

    // --- Heading singles -----------------------------------------------------
    // No. of Battles (cap 99999), value at +0x58.
    label(&mut out, l.battles, x, y);
    num(
        &mut out,
        view.battles as i64,
        x + 0x58,
        y,
        5,
        false,
        INK_BATTLES,
    );
    // No. of Escapes, one line down (+0xe).
    label(&mut out, l.escapes, x, y + 0xE);
    num(
        &mut out,
        view.escapes as i64,
        x + 0x58,
        y + 0xE,
        5,
        false,
        INK_BATTLES,
    );

    // A row's portrait and its frame, two lines over the row's number.
    let portrait = |out: &mut Vec<RecordsField>, px: i32, ry: i32, c: usize| {
        for id in [ICON_PORTRAIT_FIRST + c as u8, ICON_PORTRAIT_FRAME] {
            out.push(RecordsField::Icon {
                x: px,
                y: ry - 2,
                id,
            });
        }
    };

    // --- Play time (H : MM : SS) at y+7 --------------------------------------
    out.push(RecordsField::Icon {
        x: x + 0x98,
        y: y + 9,
        id: ICON_TIME,
    });
    let yt = y + 7;
    num(
        &mut out,
        view.play_hours as i64,
        x + 0xB8,
        yt,
        3,
        false,
        INK_LABEL,
    );
    sym(&mut out, ':', x + 0xD0, yt, INK_LABEL);
    num(
        &mut out,
        view.play_minutes as i64,
        x + 0xD8,
        yt,
        2,
        true,
        INK_LABEL,
    );
    sym(&mut out, ':', x + 0xE8, yt, INK_LABEL);
    num(
        &mut out,
        view.play_seconds as i64,
        x + 0xF0,
        yt,
        2,
        true,
        INK_LABEL,
    );

    // --- Per-character band 1 (labels y+0x21, rows y+0x31) -------------------
    let band1_label = y + 0x21;
    let band1_row0 = y + 0x31;
    // Maximum Hits (cap 999, 3 digits) - label at x-4, values at x+0x18.
    label(&mut out, l.max_hits, x - 4, band1_label);
    for c in 0..3 {
        let ry = band1_row0 + c as i32 * ROW_PITCH;
        portrait(&mut out, x - 4, ry, c);
        num(
            &mut out,
            view.max_hits[c] as i64,
            x + 0x18,
            ry,
            3,
            false,
            INK_MAX_HITS,
        );
    }
    // Maximum Damage (cap 9999999, 7 digits) - label at x+0x58, values x+0x70.
    label(&mut out, l.max_damage, x + 0x58, band1_label);
    for c in 0..3 {
        let ry = band1_row0 + c as i32 * ROW_PITCH;
        portrait(&mut out, x + 0x54, ry, c);
        num(
            &mut out,
            view.max_damage[c] as i64,
            x + 0x70,
            ry,
            7,
            false,
            INK_MAX_DAMAGE,
        );
    }
    // Knockouts (cap 999, 3 digits) - label at x+0xd4, values at x+0xe8.
    label(&mut out, l.knockouts, x + 0xD4, band1_label);
    for c in 0..3 {
        let ry = band1_row0 + c as i32 * ROW_PITCH;
        portrait(&mut out, x + 0xCC, ry, c);
        num(
            &mut out,
            view.knockouts[c] as i64,
            x + 0xE8,
            ry,
            3,
            false,
            INK_KNOCKOUTS,
        );
    }

    // --- Per-character band 2 (labels y+0x6b, rows y+0x7b) -------------------
    let band2_label = y + 0x6B;
    let band2_row0 = y + 0x7B;
    // Monsters Defeated (cap 999999, 6 digits) - label at x-4, values at x+0x18.
    label(&mut out, l.monsters_defeated, x - 4, band2_label);
    for c in 0..3 {
        let ry = band2_row0 + c as i32 * ROW_PITCH;
        portrait(&mut out, x - 4, ry, c);
        num(
            &mut out,
            view.monsters_defeated[c] as i64,
            x + 0x18,
            ry,
            6,
            false,
            INK_MONSTERS,
        );
    }
    // Hyper Arts (NN / 15) - label at x+0x74, value x+0x80, '/' x+0x90, max x+0x98.
    label(&mut out, l.hyper_arts, x + 0x74, band2_label);
    for c in 0..3 {
        let ry = band2_row0 + c as i32 * ROW_PITCH;
        portrait(&mut out, x + 0x64, ry, c);
        num(
            &mut out,
            view.hyper_arts[c] as i64,
            x + 0x80,
            ry,
            2,
            false,
            INK_HYPER_ARTS,
        );
        sym(&mut out, '/', x + 0x90, ry, INK_HYPER_ARTS);
        num(
            &mut out,
            HYPER_ARTS_MAX,
            x + 0x98,
            ry,
            2,
            false,
            INK_HYPER_ARTS,
        );
    }
    // Magic (NN / 22) - label at x+0xd0, value x+0xd8, '/' x+0xe8, max x+0xf0.
    label(&mut out, l.magic, x + 0xD0, band2_label);
    for c in 0..3 {
        let ry = band2_row0 + c as i32 * ROW_PITCH;
        portrait(&mut out, x + 0xBC, ry, c);
        num(
            &mut out,
            view.magic[c] as i64,
            x + 0xD8,
            ry,
            2,
            false,
            INK_MAGIC,
        );
        sym(&mut out, '/', x + 0xE8, ry, INK_MAGIC);
        num(&mut out, MAGIC_MAX, x + 0xF0, ry, 2, false, INK_MAGIC);
    }

    // --- Treasure line at y+0xb7: found / total always, the percentage
    // only when total > 0 (`blez` at `0x801EDDC8`) ---------------------------
    let yr = y + 0xB7;
    label(&mut out, l.treasure, x + 0x10, yr);
    num(
        &mut out,
        view.treasure_found as i64,
        x + 0x50,
        yr,
        3,
        false,
        INK_TREASURE,
    );
    sym(&mut out, '/', x + 0x68, yr, INK_TREASURE);
    num(
        &mut out,
        view.treasure_total as i64,
        x + 0x70,
        yr,
        3,
        false,
        INK_TREASURE,
    );
    if view.treasure_percent_shown {
        num(
            &mut out,
            view.treasure_percent as i64,
            x + 0x98,
            yr,
            3,
            false,
            INK_TREASURE,
        );
        sym(&mut out, '.', x + 0xB0, yr, INK_TREASURE);
        num(
            &mut out,
            view.treasure_fraction as i64,
            x + 0xB8,
            yr,
            2,
            true,
            INK_TREASURE,
        );
        label(&mut out, l.percent, x + 0xC8, yr);
        // The trailing "%" label inherits the treasure ink (no `= 7` reset).
        if let Some(RecordsField::Label { ink, .. }) = out.last_mut() {
            *ink = INK_TREASURE;
        }
    }

    out
}

/// Resolve a records ink-staging id to an RGBA tint: the menu string CLUT
/// ([`crate::menu_ink_color`]), so ink 3 (the magic rows) draws magenta and
/// ink 4 (the monster rows) green, as the golden `menu_status_town` VRAM
/// holds those CLUT rows.
pub fn records_ink(staging: u8) -> [f32; 4] {
    crate::menu_ink_color(staging)
}

/// Blank-padded decimal field (`FUN_80034b78`): the value's decimal digits
/// right-aligned in a `digits`-wide field, leading cells left blank
/// ([`crate::menu::decimal_field`]).
fn blank_number_draws(
    font: &legaia_font::Font,
    value: i64,
    x: i32,
    y: i32,
    digits: u8,
    color: [f32; 4],
) -> Vec<TextDraw> {
    crate::menu::decimal_field::decimal_field_draws(
        font,
        value,
        (x, y),
        i32::from(digits),
        false,
        color,
    )
}

/// Zero-padded decimal field (`FUN_80034e4c`): leading zeros across the
/// field; a wider value prints its overflow rather than being cut
/// ([`crate::menu::decimal_field`]).
fn zero_number_draws(
    font: &legaia_font::Font,
    value: i64,
    x: i32,
    y: i32,
    digits: u8,
    color: [f32; 4],
) -> Vec<TextDraw> {
    crate::menu::decimal_field::decimal_field_draws(
        font,
        value,
        (x, y),
        i32::from(digits),
        true,
        color,
    )
}

/// The records screen's icons out of the menu atlas, in surface pixels. The
/// icons link into one ordering-table slot, so of a portrait and its frame the
/// frame, emitted second, lies underneath.
///
/// PORT: FUN_801ED710 (its `FUN_8002C488` calls)
pub fn records_screen_sprites_for(
    rects: &crate::SaveMenuAtlasRects,
    view: &RecordsScreenView<'_>,
    pen: (i32, i32),
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<SpriteDraw> {
    let scale = stage_scale as i32;
    records_screen_fields(view, pen)
        .into_iter()
        .rev()
        .filter_map(|f| {
            let RecordsField::Icon { x, y, id } = f else {
                return None;
            };
            let (src, bias) = match id {
                ICON_TIME => (Some(rects.label_time), 0),
                ICON_PORTRAIT_FRAME => (rects.load_used_frame, PORTRAIT_FRAME_BIAS),
                _ => (rects.save_icons[usize::from(id - ICON_PORTRAIT_FIRST)], 0),
            };
            let src = src?;
            Some(SpriteDraw {
                dst: (
                    stage_origin.0 + (x + bias) * scale,
                    stage_origin.1 + (y + bias) * scale,
                    src.2 * stage_scale,
                    src.3 * stage_scale,
                ),
                src,
                color: [1.0; 4],
            })
        })
        .collect()
}

/// Build the full records-screen [`TextDraw`] list at origin `pen`; the icons
/// are [`records_screen_sprites_for`]'s.
///
/// PORT: FUN_801ED710
pub fn records_screen_draws_for(
    font: &legaia_font::Font,
    view: &RecordsScreenView<'_>,
    pen: (i32, i32),
) -> Vec<TextDraw> {
    let mut out = Vec::new();
    for field in records_screen_fields(view, pen) {
        match field {
            RecordsField::Label { x, y, text, ink } => {
                out.extend(text_draws_for(
                    &font.layout_ascii(&text),
                    (x, y),
                    records_ink(ink),
                ));
            }
            RecordsField::Number {
                x,
                y,
                value,
                digits,
                zero_pad,
                ink,
            } => {
                let color = records_ink(ink);
                if zero_pad {
                    out.extend(zero_number_draws(font, value, x, y, digits, color));
                } else {
                    out.extend(blank_number_draws(font, value, x, y, digits, color));
                }
            }
            RecordsField::Symbol { x, y, ch, ink } => {
                use crate::menu::window_painters as wp;
                let glyph = match ch {
                    '/' => wp::SEPARATOR_GLYPH_SLASH,
                    ':' => wp::SEPARATOR_GLYPH_COLON,
                    _ => wp::SEPARATOR_GLYPH_DOT,
                };
                out.extend(wp::separator_glyph_draws(
                    font,
                    glyph,
                    (x, y),
                    records_ink(ink),
                ));
            }
            RecordsField::Icon { .. } => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_labels() -> RecordsLabels<'static> {
        RecordsLabels {
            battles: "BATTLES",
            escapes: "ESCAPES",
            max_hits: "MAXHITS",
            max_damage: "MAXDMG",
            knockouts: "KO",
            monsters_defeated: "MONSTERS",
            hyper_arts: "ARTS",
            magic: "MAGIC",
            treasure: "TREASURE",
            percent: "%",
        }
    }

    fn sample_view() -> RecordsScreenView<'static> {
        RecordsScreenView {
            battles: 1234,
            escapes: 5,
            play_hours: 12,
            play_minutes: 34,
            play_seconds: 56,
            max_hits: [10, 20, 30],
            max_damage: [100, 200, 300],
            knockouts: [1, 2, 3],
            monsters_defeated: [11, 22, 33],
            hyper_arts: [4, 5, 6],
            magic: [7, 8, 9],
            treasure_found: 25,
            treasure_total: 50,
            treasure_percent: 50,
            treasure_fraction: 0,
            treasure_percent_shown: true,
            labels: sample_labels(),
        }
    }

    #[test]
    fn heading_singles_positions_and_ink() {
        let f = records_screen_fields(&sample_view(), (0, 0));
        // First field: battles label at origin, ink 7.
        assert_eq!(
            f[0],
            RecordsField::Label {
                x: 0,
                y: 0,
                text: "BATTLES".into(),
                ink: 7,
            }
        );
        // Second: battles value, 5-digit blank-padded at +0x58, ink 5.
        assert_eq!(
            f[1],
            RecordsField::Number {
                x: 0x58,
                y: 0,
                value: 1234,
                digits: 5,
                zero_pad: false,
                ink: 5,
            }
        );
        // Escapes one line down at +0xe.
        assert!(matches!(f[2], RecordsField::Label { y: 0xE, .. }));
        assert!(matches!(f[3], RecordsField::Number { y: 0xE, ink: 5, .. }));
    }

    #[test]
    fn play_time_is_colon_separated_and_zero_padded() {
        let f = records_screen_fields(&sample_view(), (0, 0));
        assert_eq!(
            f[4],
            RecordsField::Icon {
                x: 0x98,
                y: 9,
                id: ICON_TIME
            }
        );
        // Field 4 is the TIME tag, 5..10: hours(blank,3), ':', minutes(zero,2), ':', seconds(zero,2).
        assert_eq!(
            f[5],
            RecordsField::Number {
                x: 0xB8,
                y: 7,
                value: 12,
                digits: 3,
                zero_pad: false,
                ink: 7,
            }
        );
        assert_eq!(
            f[6],
            RecordsField::Symbol {
                x: 0xD0,
                y: 7,
                ch: ':',
                ink: 7
            }
        );
        assert_eq!(
            f[7],
            RecordsField::Number {
                x: 0xD8,
                y: 7,
                value: 34,
                digits: 2,
                zero_pad: true,
                ink: 7,
            }
        );
        assert_eq!(
            f[8],
            RecordsField::Symbol {
                x: 0xE8,
                y: 7,
                ch: ':',
                ink: 7
            }
        );
        assert!(matches!(
            f[9],
            RecordsField::Number {
                x: 0xF0,
                value: 56,
                zero_pad: true,
                ..
            }
        ));
    }

    #[test]
    fn each_column_has_three_framed_portraits() {
        let f = records_screen_fields(&sample_view(), (0x20, 0xE));
        for (px, row0) in [
            (28, 61),
            (0x74, 61),
            (0xEC, 61),
            (28, 135),
            (0x84, 135),
            (0xDC, 135),
        ] {
            for c in 0..3u8 {
                for id in [ICON_PORTRAIT_FIRST + c, ICON_PORTRAIT_FRAME] {
                    let icon = RecordsField::Icon {
                        x: px,
                        y: row0 + i32::from(c) * ROW_PITCH,
                        id,
                    };
                    assert!(f.contains(&icon), "{icon:?}");
                }
            }
        }
    }

    #[test]
    fn per_character_bands_step_by_pitch() {
        let f = records_screen_fields(&sample_view(), (0, 0));
        // Locate the three Maximum-Hits values (x+0x18, y = 0x31 + c*0x13, ink 6).
        let hits: Vec<_> = f
            .iter()
            .filter_map(|fld| match fld {
                RecordsField::Number {
                    x: 0x18,
                    y,
                    value,
                    digits: 3,
                    ink: 6,
                    ..
                } if *y >= 0x31 && *y < 0x6B => Some((*y, *value)),
                _ => None,
            })
            .collect();
        assert_eq!(hits, vec![(0x31, 10), (0x44, 20), (0x57, 30)]);
    }

    #[test]
    fn hyper_arts_shows_slash_and_max() {
        let f = records_screen_fields(&sample_view(), (0, 0));
        // Row 0 of the Hyper Arts triple: value at x+0x80, '/' at x+0x90, 15 at x+0x98.
        let row0_y = 0x7B;
        assert!(f.contains(&RecordsField::Number {
            x: 0x80,
            y: row0_y,
            value: 4,
            digits: 2,
            zero_pad: false,
            ink: 5,
        }));
        assert!(f.contains(&RecordsField::Symbol {
            x: 0x90,
            y: row0_y,
            ch: '/',
            ink: 5
        }));
        assert!(f.contains(&RecordsField::Number {
            x: 0x98,
            y: row0_y,
            value: HYPER_ARTS_MAX,
            digits: 2,
            zero_pad: false,
            ink: 5,
        }));
    }

    #[test]
    fn magic_max_is_22() {
        let f = records_screen_fields(&sample_view(), (0, 0));
        assert!(f.iter().any(|fld| matches!(
            fld,
            RecordsField::Number { x: 0xF0, value, ink: 3, .. } if *value == MAGIC_MAX
        )));
    }

    #[test]
    fn treasure_line_present_when_shown() {
        let f = records_screen_fields(&sample_view(), (0, 0));
        let yr = 0xB7;
        // percentage "." decimal + fraction + trailing % label all at y+0xb7.
        assert!(f.contains(&RecordsField::Symbol {
            x: 0xB0,
            y: yr,
            ch: '.',
            ink: 6
        }));
        assert!(f.contains(&RecordsField::Number {
            x: 0xB8,
            y: yr,
            value: 0,
            digits: 2,
            zero_pad: true,
            ink: 6,
        }));
        // The trailing "%" inherits the treasure ink (6), not the label ink (7).
        assert!(f.contains(&RecordsField::Label {
            x: 0xC8,
            y: yr,
            text: "%".into(),
            ink: 6,
        }));
    }

    /// With no total the line still reads `found / total`; only the
    /// percentage half drops (`blez` at `0x801EDDC8`).
    #[test]
    fn treasure_line_drops_only_its_percentage_without_a_total() {
        let mut v = sample_view();
        v.treasure_percent_shown = false;
        let f = records_screen_fields(&v, (0, 0));
        assert!(
            f.iter()
                .any(|fld| matches!(fld, RecordsField::Label { text, .. } if text == "TREASURE"))
        );
        assert!(f.contains(&RecordsField::Symbol {
            x: 0x68,
            y: 0xB7,
            ch: '/',
            ink: 6
        }));
        assert!(
            !f.iter()
                .any(|fld| matches!(fld, RecordsField::Symbol { ch: '.', .. }))
        );
        assert!(
            !f.iter()
                .any(|fld| matches!(fld, RecordsField::Label { x: 0xC8, .. }))
        );
    }

    #[test]
    fn draws_are_nonempty_and_origin_translates() {
        let font = legaia_font::Font::placeholder();
        let view = sample_view();
        let a = records_screen_draws_for(&font, &view, (0, 0));
        let b = records_screen_draws_for(&font, &view, (40, 20));
        assert!(!a.is_empty());
        assert_eq!(a.len(), b.len());
        // Shifting the origin shifts every quad by the same delta.
        assert_eq!(a[0].dst.0 + 40, b[0].dst.0);
        assert_eq!(a[0].dst.1 + 20, b[0].dst.1);
    }

    /// Every record offset must be the retail save-block displacement less
    /// `0x5C8`. Written the other way round on purpose: the disassembly's
    /// numbers are the literals, and the rebase is what the port asserts.
    #[test]
    fn record_offsets_rebase_the_save_block_displacements() {
        let rebased = |save_block: usize| save_block - SAVE_BLOCK_TO_RECORD;
        assert_eq!(record_offset::MAX_HITS, rebased(0x6B4));
        assert_eq!(record_offset::MAX_DAMAGE, rebased(0x6B0));
        assert_eq!(record_offset::KNOCKOUTS, rebased(0x660));
        assert_eq!(record_offset::MONSTERS_DEFEATED, rebased(0x664));
        assert_eq!(record_offset::HYPER_ARTS, rebased(0x74D));
        assert_eq!(record_offset::MAGIC, rebased(0x704));
        // The same rebase has to reproduce the ability bitfield's known
        // pair (`+0x6BC`/`+0x6C0` off the block = record `+0xF4`/`+0xF8`),
        // which is the independent check that 0x5C8 is the right delta.
        assert_eq!(rebased(0x6BC), 0xF4);
        assert_eq!(rebased(0x6C0), 0xF8);
    }

    #[test]
    fn record_counters_read_words_and_bytes_at_their_widths() {
        let mut rec = vec![0u8; 0x414];
        rec[record_offset::MAX_HITS..record_offset::MAX_HITS + 4]
            .copy_from_slice(&1234u32.to_le_bytes());
        rec[record_offset::MAX_DAMAGE..record_offset::MAX_DAMAGE + 4]
            .copy_from_slice(&0x00BC_614Eu32.to_le_bytes());
        rec[record_offset::KNOCKOUTS..record_offset::KNOCKOUTS + 4]
            .copy_from_slice(&7u32.to_le_bytes());
        rec[record_offset::MONSTERS_DEFEATED..record_offset::MONSTERS_DEFEATED + 4]
            .copy_from_slice(&4242u32.to_le_bytes());
        rec[record_offset::HYPER_ARTS] = 9;
        rec[record_offset::MAGIC] = 11;
        let c = record_counters(&rec).expect("full-size record reads");
        assert_eq!(c.max_hits, 1234);
        assert_eq!(c.max_damage, 0x00BC_614E);
        assert_eq!(c.knockouts, 7);
        assert_eq!(c.monsters_defeated, 4242);
        assert_eq!(c.hyper_arts, 9);
        assert_eq!(c.magic, 11);
        // A record truncated before the highest field reads as absent
        // rather than as zeros.
        assert_eq!(record_counters(&rec[..record_offset::HYPER_ARTS]), None);
    }

    #[test]
    fn a_zero_field_prints_its_overflow() {
        let font = legaia_font::Font::placeholder();
        // 1234 in a 2-digit zero field prints all four digits
        // (`FUN_80034E4C` never cuts a value to its field).
        let d = zero_number_draws(&font, 1234, 0, 0, 2, [1.0; 4]);
        assert_eq!(d.len(), 4);
        // blank field for the same value keeps all 4 digits.
        let b = blank_number_draws(&font, 1234, 0, 0, 5, [1.0; 4]);
        assert_eq!(b.len(), 4);
    }
}
