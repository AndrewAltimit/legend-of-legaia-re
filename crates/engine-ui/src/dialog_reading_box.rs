//! The field dialog **reading box's text rows** - draw half of the pager's row
//! window, shared by both play hosts.
//!
//! The rows, the scroll word and the typing reveal live in `engine-core`
//! (`legaia_engine_dialog::dialog_window`, the port of `FUN_801D84D0`'s
//! reading-box arms); a host snapshots the panel into its `|`-joined page, the
//! scroll in whole pixels and the window height, and this module lays the
//! rows out.
//!
//! ## What retail draws
//!
//! Every frame the pager draws each row of its table with `FUN_80036888`
//! at `(ctx+0x12, ctx+0x14 + (scroll >> 4) + i*0xF)` (`0x801D9774..0x801D9800`;
//! the typing state `0x0B` draws without the scroll, which is `0` there). The
//! text is bracketed by two draw-area packets on the same ordering-table
//! slot (`0x801D95A8..0x801D964C` and `0x801D9860..0x801D9934`): the one
//! added **after** the text, which the GPU therefore meets **before** it,
//! narrows the drawing area to the rows band `y = box_y - 1 ..= box_y +
//! rows*0xF - 1`; the one added before the text restores the full screen.
//! So a row scrolling up out of the box is clipped at its top edge and the
//! row scrolling in below the third slot stays hidden until it rises into
//! the band. The box frame is added after both and is not clipped.
//!
//! Everything here is in **320x240 stage pixels**; hosts run the result
//! through their stage transform as for every other builder in this crate.
//!
//! REF: FUN_801D84D0, FUN_80036888

use crate::*;

/// The reading box's row pitch (`0xF`, the draw loop's `addiu s2,s2,0xf`).
pub const DIALOG_ROW_PITCH: i32 = 0xF;

/// First code point of the private-use block [`dialog_page_string`] parks a
/// non-ASCII page byte in.
const PAGE_BYTE_CHAR_BASE: u32 = 0xE000;

/// A panel's typed page bytes as the `|`-joined string both hosts snapshot:
/// printable ASCII as itself, every other byte - a `0xCE` escape and its
/// operand, an accented glyph - parked at `U+E000 + byte`, so
/// [`dialog_reading_box_text_draws_for`] hands the font the original bytes
/// and an escape draws its sprite instead of a `?`.
pub fn dialog_page_string(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| {
            if (0x20..=0x7E).contains(&b) {
                b as char
            } else {
                char::from_u32(PAGE_BYTE_CHAR_BASE + u32::from(b)).unwrap_or('?')
            }
        })
        .collect()
}

/// The page bytes back out of one [`dialog_page_string`] row (any other
/// non-ASCII character becomes `?`).
pub fn dialog_page_bytes(line: &str) -> Vec<u8> {
    line.chars()
        .map(|c| {
            let u = c as u32;
            if u < 0x80 {
                u as u8
            } else if (PAGE_BYTE_CHAR_BASE..PAGE_BYTE_CHAR_BASE + 0x100).contains(&u) {
                (u - PAGE_BYTE_CHAR_BASE) as u8
            } else {
                b'?'
            }
        })
        .collect()
}

/// Rows the reading box is tall for a snapshot: the pager window's height
/// when the panel has one (`box_rows`: `_DAT_801F2740`, three unless op
/// `4C E0` set another - the frame and the clip band are `rows * 0xF`,
/// `0x801D98D8..0x801D9904`), else the page's own row count (the plain-MES
/// panel's box grows with its page), clamped to `3..=4`.
pub fn dialog_reading_box_lines(page: &str, box_rows: Option<usize>) -> i32 {
    match box_rows {
        Some(n) => n.clamp(1, 16) as i32,
        None => page.split('|').count().clamp(3, 4) as i32,
    }
}

/// Text draws for the reading box's rows: row `i` of the `|`-joined `page`
/// at `(box_x, box_y + scroll_px + i*0xF)` in the staged menu white, and -
/// with `clip_rows = Some(n)` - every glyph cropped to the pager's rows band
/// `box_y - 1 ..= box_y + n*0xF - 1`. `clip_rows = None` draws unclipped
/// (the plain-MES panel, which never scrolls).
pub fn dialog_reading_box_text_draws_for(
    font: &legaia_font::Font,
    page: &str,
    box_origin: (i32, i32),
    scroll_px: i32,
    clip_rows: Option<usize>,
) -> Vec<TextDraw> {
    let (bx, by) = box_origin;
    let band = clip_rows.map(|n| (by - 1, by + n as i32 * DIALOG_ROW_PITCH));
    let mut out = Vec::new();
    // The pager stages ink 7 once a frame, ahead of its row loop
    // (`li v0,0x7` / `sw v0,-0x4bac(v1)` at `0x801D9658..0x801D965C`), and
    // each row's `0xCF n` pairs restage it for what follows - the next row
    // included. A speaker tag `CF 04, C7 01, CF 07` prints `Terra` in ink 4
    // and the line after it back in ink 7.
    let mut ink = DIALOG_DEFAULT_INK;
    for (i, line) in page.split('|').enumerate() {
        // A PAL build's dialog face sits a row higher than its cell
        // (`Font::pager_row_lift`); the clip band does not move with it.
        let pen = (
            bx,
            by - font.pager_row_lift() + scroll_px + i as i32 * DIALOG_ROW_PITCH,
        );
        // The pager stores `DAT_800740E8 = 1` before each row it draws
        // (`0x801D97D8`), so dialogue runs a pixel wider per glyph than the
        // same text in a menu.
        let mut row = Vec::new();
        dialog_row_draws_into(font, &dialog_page_bytes(line), pen, &mut ink, &mut row);
        for d in row {
            match band {
                None => out.push(d),
                Some((top, bottom)) => out.extend(crop_rows(d, top, bottom)),
            }
        }
    }
    out
}

/// One pager row at `pen`, threading the ink through it.
///
/// A resolved numeric escape (the page's `0xCE, NUMERAL_ESCAPE_BASE + d`
/// pairs) is drawn as retail's renderer draws a script counter: through the
/// numeral writer `FUN_80034B78(value, 0, x, y)` at the pen, one menu-numeral
/// cell per digit in the staged ink, the pen stepping 8 px a digit with no
/// glyph pad. The text either side lays out as before, the runs between the
/// numerals each from the pen the numerals left.
///
/// PORT: FUN_80036888 (0x80036A14..0x80036A94, the numeric escape's call into the numeral writer)
pub fn dialog_row_draws_into(
    font: &legaia_font::Font,
    bytes: &[u8],
    pen: (i32, i32),
    ink: &mut u8,
    out: &mut Vec<TextDraw>,
) {
    let numeral_at = |i: usize| {
        (bytes.get(i) == Some(&legaia_font::ESCAPE_GLYPH_BYTE))
            .then(|| {
                bytes
                    .get(i + 1)
                    .copied()
                    .and_then(legaia_font::numeral_escape_digit)
            })
            .flatten()
    };
    let mut x = pen.0;
    let mut start = 0;
    let mut i = 0;
    let run = |seg: &[u8], x: &mut i32, ink: &mut u8, out: &mut Vec<TextDraw>| {
        if seg.is_empty() {
            return;
        }
        let (laid, inks) =
            font.layout_padded_inked(seg, legaia_font::measure::DIALOG_GLYPH_PAD, ink);
        let draws = text_draws_for(&laid, (*x, pen.1), MENU_TEXT_WHITE);
        for (mut d, (g, glyph_ink)) in draws.into_iter().zip(laid.glyphs.iter().zip(inks)) {
            if g.byte != legaia_font::ESCAPE_GLYPH_BYTE && glyph_ink != DIALOG_DEFAULT_INK {
                d.color = crate::menu_ink_color(glyph_ink);
            }
            out.push(d);
        }
        *x += laid.advance_x as i32;
    };
    while i < bytes.len() {
        if bytes[i] == 0 {
            break;
        }
        if let Some(d) = numeral_at(i) {
            run(&bytes[start..i], &mut x, ink, out);
            let color = if *ink == DIALOG_DEFAULT_INK {
                MENU_TEXT_WHITE
            } else {
                crate::menu_ink_color(*ink)
            };
            let ch = char::from_digit(u32::from(d), 10).unwrap_or('0');
            out.extend(crate::numeral_cell_draws(font, ch, (x, pen.1), color));
            x += legaia_font::measure::NUMERIC_DIGIT_PX as i32;
            i += 2;
            start = i;
            continue;
        }
        // A PAL build's pen position `0xC1 n`: the pen goes to the row's
        // left edge plus `n` (French `0x80037138..0x8003714C`). Only a PAL
        // session leaves the pair in a page (`RegionRules::text_pen_escape`);
        // the NA renderer never sees it.
        if bytes[i] == PEN_ESCAPE
            && let Some(&n) = bytes.get(i + 1)
        {
            run(&bytes[start..i], &mut x, ink, out);
            x = pen.0 + i32::from(n);
            i += 2;
            start = i;
            continue;
        }
        // Step whole pairs, so an operand is never read as a lead.
        i += if matches!(bytes[i], 0xCE | 0xCF) {
            2
        } else {
            1
        };
    }
    run(&bytes[start..i.min(bytes.len())], &mut x, ink, out);
}

/// A PAL build's pen-position escape: `0xC1 n` puts the pen `n` pixels right
/// of the row's left edge ([`dialog_row_draws_into`]).
pub const PEN_ESCAPE: u8 = 0xC1;

/// The ink the field pager stages before its rows: `7`, the dialogue white.
pub const DIALOG_DEFAULT_INK: u8 = 7;

/// Text draws for the pager's option-picker labels: label `i` at
/// `(picker_x + 0x10, picker_y + i*0xF)` (`0x801D9B6C`) in CLUT-7 white, laid
/// out with the same `DAT_800740E8 = 1` the rows take (`0x801D9B78`). The
/// pointing hand in the chrome layer marks the selection; without the chrome
/// atlas a text `>` marker stands in for it and the unselected labels dim.
/// `options` are [`dialog_page_string`]s.
pub fn dialog_picker_label_draws_for(
    font: &legaia_font::Font,
    options: &[String],
    cursor: usize,
    picker_origin: (i32, i32),
    has_chrome: bool,
) -> Vec<TextDraw> {
    let (px, py) = picker_origin;
    let mut out = Vec::new();
    for (i, opt) in options.iter().enumerate() {
        let selected = i == cursor;
        let label = if has_chrome {
            opt.clone()
        } else {
            format!("{}{}", if selected { "> " } else { "  " }, opt)
        };
        let from = out.len();
        let mut ink = DIALOG_DEFAULT_INK;
        dialog_row_draws_into(
            font,
            &dialog_page_bytes(&label),
            (px + 0x10, py + i as i32 * DIALOG_ROW_PITCH),
            &mut ink,
            &mut out,
        );
        if !selected && !has_chrome {
            for d in &mut out[from..] {
                d.color = [0.8, 0.85, 1.0, 1.0];
            }
        }
    }
    out
}

/// Crop a 1:1 glyph quad to the stage rows `top..bottom` (exclusive end),
/// moving the atlas window with it. `None` when nothing is left.
pub fn crop_rows(d: TextDraw, top: i32, bottom: i32) -> Option<TextDraw> {
    let (x, y, w, h) = d.dst;
    let y0 = y.max(top);
    let y1 = (y + h as i32).min(bottom);
    if y1 <= y0 {
        return None;
    }
    let cut_top = (y0 - y) as u32;
    let (sx, sy, sw, _) = d.src;
    let nh = (y1 - y0) as u32;
    Some(TextDraw {
        dst: (x, y0, w, nh),
        src: (sx, sy + cut_top, sw, nh),
        color: d.color,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page carrying a `0xCE` escape survives the host snapshot string and
    /// reaches the font as bytes: with the sprite attached, the row draws it
    /// untinted between its neighbours.
    #[test]
    fn an_escape_in_the_page_draws_its_sprite() {
        use legaia_font::escape_icons::{EscapeIcon, EscapeIcons};
        let bytes = [b'A', 0xCE, 0x01, b'B', 0x7C, 0xE9];
        let page = dialog_page_string(&bytes);
        assert_eq!(page.split('|').count(), 2);
        let rows: Vec<Vec<u8>> = page.split('|').map(dialog_page_bytes).collect();
        assert_eq!(rows, vec![vec![b'A', 0xCE, 0x01, b'B'], vec![0xE9]]);
        let icon = EscapeIcon {
            index: 1,
            w: 16,
            h: 16,
            y_offset: -2,
            advance: 18,
            rgba: vec![0xFF; 16 * 16 * 4],
        };
        let font = legaia_font::synthetic_for_tests().with_escape_icons(&EscapeIcons {
            icons: vec![None, Some(icon)],
        });
        let d = dialog_reading_box_text_draws_for(&font, &page, (10, 20), 0, None);
        let sprite = d.iter().find(|t| t.dst.2 == 16).expect("the sprite draws");
        assert_eq!(sprite.dst.1, 18, "y_offset -2 from the row pen");
        assert_eq!(sprite.color, [1.0, 1.0, 1.0, MENU_TEXT_WHITE[3]]);
    }

    /// A PAL pen escape moves the pen to the row's left edge plus its
    /// operand and draws nothing: the Italian prize list's prices line up
    /// whatever the item name's width.
    #[test]
    fn a_pen_escape_tabs_to_its_column() {
        let font = legaia_font::synthetic_for_tests();
        let mut ink = DIALOG_DEFAULT_INK;
        for name in [&b"A"[..], b"ABCD"] {
            let mut row = name.to_vec();
            row.extend([PEN_ESCAPE, 0x40, b'9']);
            let mut out = Vec::new();
            dialog_row_draws_into(&font, &row, (10, 20), &mut ink, &mut out);
            assert_eq!(out.len(), name.len() + 1, "the escape draws nothing");
            assert_eq!(out.last().unwrap().dst.0, 10 + 0x40);
        }
    }

    /// A speaker tag's colour pairs restage the ink: `CF 04` prints the name
    /// in ink 4 (green) and `CF 07` the line after it back in the dialogue
    /// white, the ink carrying into the next row as the pager's one staging
    /// per frame lets it (GitHub issue 581: `Terra:` drew white). The pair
    /// itself draws nothing and takes no width.
    #[test]
    fn colour_pairs_ink_the_glyphs_after_them() {
        let font = legaia_font::synthetic_for_tests();
        let bytes = [
            0xCF, 0x04, b'T', b'e', 0xCF, 0x07, b':', 0x7C, b'x', 0xCF, 0x04, 0x7C, b'y',
        ];
        let page = dialog_page_string(&bytes);
        let d = dialog_reading_box_text_draws_for(&font, &page, (0, 0), 0, None);
        let colors: Vec<[f32; 4]> = d.iter().map(|t| t.color).collect();
        let green = crate::menu_ink_color(4);
        assert_ne!(green, MENU_TEXT_WHITE);
        assert_eq!(
            colors,
            vec![green, green, MENU_TEXT_WHITE, MENU_TEXT_WHITE, green]
        );
        // No width: `Te` lays out exactly as without the pair.
        let plain = dialog_reading_box_text_draws_for(&font, "Te:", (0, 0), 0, None);
        let xs = |v: &[TextDraw]| v.iter().take(3).map(|t| t.dst.0).collect::<Vec<_>>();
        assert_eq!(xs(&d), xs(&plain));
    }

    /// The pager's `DAT_800740E8 = 1`: each glyph of a dialogue row sits one
    /// pixel further along than the same text laid out for a menu.
    #[test]
    fn dialogue_rows_take_the_pager_glyph_pad() {
        let font = legaia_font::synthetic_for_tests();
        let d = dialog_reading_box_text_draws_for(&font, "AAA", (0, 0), 0, None);
        let menu = font.layout(b"AAA");
        let xs: Vec<i32> = d.iter().map(|t| t.dst.0).collect();
        let menu_xs: Vec<i32> = menu.glyphs.iter().map(|g| g.dst_x).collect();
        assert_eq!(xs.len(), 3);
        for (i, (x, m)) in xs.iter().zip(&menu_xs).enumerate() {
            assert_eq!(*x - *m, i as i32, "glyph {i}");
        }
    }

    fn quad(y: i32, h: u32) -> TextDraw {
        TextDraw {
            dst: (10, y, 6, h),
            src: (100, 200, 6, h),
            color: MENU_TEXT_WHITE,
        }
    }

    #[test]
    fn a_glyph_scrolling_out_of_the_band_loses_its_top() {
        // Band for a 3-row box at y = 0x10: rows 15 ..= 60.
        let top = 0x10 - 1;
        let bottom = 0x10 + 3 * DIALOG_ROW_PITCH;
        let got = crop_rows(quad(12, 10), top, bottom).unwrap();
        assert_eq!(got.dst, (10, 15, 6, 7));
        assert_eq!(got.src, (100, 203, 6, 7));
        // Wholly inside: untouched.
        assert_eq!(
            crop_rows(quad(20, 10), top, bottom).unwrap().dst,
            (10, 20, 6, 10)
        );
        // The row scrolling in below the third slot is hidden until it rises.
        assert!(crop_rows(quad(0x10 + 45, 10), top, bottom).is_none());
        let rising = crop_rows(quad(0x10 + 40, 10), top, bottom).unwrap();
        assert_eq!(rising.dst, (10, 56, 6, 5));
    }

    #[test]
    fn the_box_is_the_window_height_not_the_page_length() {
        assert_eq!(dialog_reading_box_lines("a|b|c|d", Some(3)), 3);
        assert_eq!(dialog_reading_box_lines("a", Some(3)), 3);
        assert_eq!(dialog_reading_box_lines("a|b|c|d", None), 4);
        assert_eq!(dialog_reading_box_lines("a", None), 3);
        assert_eq!(dialog_reading_box_lines("a", Some(12)), 12, "4C E0 0C");
    }
}
