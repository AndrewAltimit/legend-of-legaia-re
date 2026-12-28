use crate::prompt_words::prompt_words;
use crate::*;

// There is deliberately no game-over panel builder here.
//
// Retail draws nothing on a party wipe: the wipe arm of `FUN_8003AEB0`
// stores `game_mode = 0x16` + `_DAT_8007BB00 = 1` (`0x8003B5D0` /
// `0x8003B5E0`) and the next thing on screen is the title overlay fading
// in at its `0x11` sub-mode. The only `GAME OVER` artwork on the disc
// belongs to the mode-18/19 overlay (PROT 0902), which no retail path
// reaches. The panel that used to live here - a red `GAME OVER` heading
// over Continue / Retry / Quit rows - was an engine invention from the
// period when the destination was unpinned; see
// `legaia_engine_menus::game_over` for the four sites that pin it. If a
// wipe presentation is ever wanted again it belongs behind an
// enhancement toggle, not on the default path.

/// One row in the options panel (mirrors
/// `legaia_engine_menus::options::OptionsRowView`).
pub struct OptionsRowView<'a> {
    pub label: &'a str,
    /// Right-column value string; `None` on the "Dual Shock" header row.
    pub value: Option<&'a str>,
    /// Teal label ink (retail ink 5 - the Dual Shock sub-rows). White
    /// (ink 7) otherwise.
    pub teal: bool,
    /// Pixel pitch below this row (retail layout advance: 14, or 20 on
    /// the group-separator rows).
    pub advance: i32,
}

/// Rows retail's settings window (id 48, content `(24,40,256,148)`) is
/// sized for: the layout table's ten.
pub const OPTIONS_RETAIL_ROW_COUNT: usize = 10;

/// Extra content height the settings window takes for the engine-only rows
/// past the retail ten (the Key Config row): their advances. Zero on the
/// retail display set, so the faithful window is untouched; without it the
/// eleventh row's glyphs ran below the frame's bottom border.
pub fn options_window_extra_height(rows: &[OptionsRowView<'_>]) -> i32 {
    rows.iter()
        .skip(OPTIONS_RETAIL_ROW_COUNT)
        .map(|r| r.advance)
        .sum()
}

/// The value-choice popup (retail window id 47), when a row is being
/// edited.
pub struct OptionsPopupDraw<'a> {
    /// Popup **content** rect in stage pixels (see
    /// `legaia_engine_menus::options::options_popup_content_rect`).
    pub rect: (i32, i32, i32, i32),
    pub choices: &'a [&'a str],
    pub cursor: u8,
    /// The player has left it and its window has yet to close: the rows
    /// under it are back at full ink.
    pub left: bool,
}

/// Retail menu ink 7 (labels): the one tier-7 ink every menu stages,
/// `(206, 206, 206)` on the `menu_options_field` frame.
pub const OPTIONS_INK_WHITE: [f32; 4] = crate::MENU_TEXT_WHITE;
/// Retail menu ink 6 (the gold value column), `(231, 173, 0)` on screen.
pub const OPTIONS_INK_GOLD: [f32; 4] = crate::MENU_TEXT_GOLD;
/// Retail menu ink 5 (the teal Dual Shock sub-row labels), `(66, 222, 222)`.
pub const OPTIONS_INK_TEAL: [f32; 4] = crate::MENU_TEXT_TEAL;

/// The value column of the USA disc's settings rows. A PAL disc's own is
/// `legaia_game_tables::menu_pool::MenuPoolLabels::options_value_dx`.
pub const OPTIONS_VALUE_DX: i32 = 140;

/// Build [`TextDraw`]s for the options screen.
///
/// Retail geometry (row renderer `FUN_801d2910`, hosted by the id-48
/// window renderer `FUN_801dcef0`, content rect `(24,40,256,148)`):
/// cursor arrow at `x-10`, labels at `x+8`, values at `x+value_dx`
/// ([`OPTIONS_VALUE_DX`] on the USA disc); per-row
/// pitch from the layout table (14 px, 20 px on separator rows). Labels
/// draw in ink 7 (white) or ink 5 (teal), values in ink 6 (gold). While
/// the value popup is open (cursor word bit `0x1000`) the retail renderer
/// draws every other row's label and value in ink 0, the menu's grey
/// (`0x801D2A44`); only the value-less header row keeps its label ink when
/// it sits above the cursor. The popup (`FUN_801d2b44`, window id 47) lists
/// choices at a 13-px pitch, text inset `+0x14`; its cursor is the hand
/// sprite at the content origin ([`options_popup_hand_pos`]), drawn by the
/// sprite pass. No footer hint - retail has none.
// PORT: FUN_801d2910
// PORT: FUN_801d2b44
// PORT: FUN_801dcef0 - the id-48 window renderer is a 9-instruction
// wrapper (`FUN_801d2910(win, 0, 9)`); drawing all ten rows through the
// row renderer *is* its whole body.
pub fn options_draws_for(
    font: &legaia_font::Font,
    rows: &[OptionsRowView<'_>],
    cursor: u8,
    popup: Option<&OptionsPopupDraw<'_>>,
    leaving: bool,
    pen: (i32, i32),
    value_dx: i32,
) -> Vec<TextDraw> {
    let edited = popup.is_some_and(|p| !p.left) || leaving;
    let mut out = options_row_draws_for(font, rows, cursor, edited, pen, value_dx);
    if let Some(p) = popup {
        // The popup (window 47) is a window of its own, drawn over the
        // settings window, so its opaque body hides the row text under it.
        // The hosts lay all chrome before all text, so the occlusion is
        // done here: settings glyphs inside the popup's frame are dropped.
        let (fx, fy, fw, fh) = options_popup_frame(p.rect);
        out.retain(|d| {
            let (x, y, w, h) = d.dst;
            let (w, h) = (w as i32, h as i32);
            x + w <= fx || x >= fx + fw || y + h <= fy || y >= fy + fh
        });
        out.extend(options_popup_text_draws_for(font, p));
    }
    out
}

/// The value popup's choices.
pub fn options_popup_text_draws_for(
    font: &legaia_font::Font,
    popup: &OptionsPopupDraw<'_>,
) -> Vec<TextDraw> {
    let (px, py, _, _) = popup.rect;
    popup
        .choices
        .iter()
        .enumerate()
        .flat_map(|(i, choice)| {
            text_draws_for(
                &font.layout_ascii(choice),
                (px + 0x14, py + i as i32 * OPTIONS_POPUP_LINE_H),
                OPTIONS_INK_WHITE,
            )
        })
        .collect()
}

/// The settings rows of [`options_draws_for`], the rows off the cursor in
/// the grey ink while one is `edited`.
pub fn options_row_draws_for(
    font: &legaia_font::Font,
    rows: &[OptionsRowView<'_>],
    cursor: u8,
    edited: bool,
    pen: (i32, i32),
    value_dx: i32,
) -> Vec<TextDraw> {
    let dim = |_: [f32; 4]| crate::menu_ink_color(0);

    let mut out = Vec::new();
    let mut y = pen.1;
    for (i, row) in rows.iter().enumerate() {
        let selected = i as u8 == cursor;
        // Edit mode dims every non-cursor row; the retail exception keeps
        // header rows above the cursor at full ink.
        let dimmed = edited && !selected && !(row.value.is_none() && (i as u8) < cursor);
        let label_ink = if row.teal {
            OPTIONS_INK_TEAL
        } else {
            OPTIONS_INK_WHITE
        };
        // The selected row is marked by the pointing-hand sprite at
        // `x-10` (`FUN_8002b994` kind 0, emitted by the sprite chrome
        // pass through `options_hand_cursor_sprite`), not by an ink
        // change or a text glyph.
        out.extend(text_draws_for(
            &font.layout_ascii(row.label),
            (pen.0 + 8, y),
            if dimmed { dim(label_ink) } else { label_ink },
        ));
        if let Some(value) = row.value {
            out.extend(text_draws_for(
                &font.layout_ascii(value),
                (pen.0 + value_dx, y),
                if dimmed {
                    dim(OPTIONS_INK_GOLD)
                } else {
                    OPTIONS_INK_GOLD
                },
            ));
        }
        y += row.advance;
    }
    out
}

/// Row pitch of the options value popup (`addiu s1,s1,0xd` at `0x801D2C60`).
pub const OPTIONS_POPUP_LINE_H: i32 = 13;

/// Where the options value popup's hand cursor sits: the popup content's
/// left edge, on the cursor's row. `FUN_801d2b44` draws it through
/// `FUN_8002B994` kind 0 at `(x, y + row * 13)` (`addiu a2,s3,-0x14` against
/// the choice text's `x + 0x14`).
///
/// REF: FUN_801d2b44
pub fn options_popup_hand_pos(popup: &OptionsPopupDraw<'_>) -> (i32, i32) {
    let (px, py, _, _) = popup.rect;
    (px, py + i32::from(popup.cursor) * OPTIONS_POPUP_LINE_H)
}

/// The options value popup's window frame around its content rect - the
/// one rect the chrome pass frames and the text pass occludes with. It is a
/// window like any other, its border 8 px past the content on every side.
pub fn options_popup_frame(content: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let (x, y, w, h) = content;
    (x - 8, y - 8, w + 16, h + 16)
}

/// The options settings window's selected-row marker: the 16x16
/// pointing-hand sprite at `(x-10, row_y)`. Retail marks the cursor row
/// through the shared animated-cursor primitive `FUN_8002b994` kind 0 -
/// the same hand as the status party list, 18 px left of the label ink
/// in both windows (party list: name `WX+6`, hand `WX-0xc`; options:
/// label `x+8`, cursor anchor `x-10`). `row_y_off` is the running sum of
/// the row advances above the cursor row (the same walk
/// [`options_draws_for`] does).
///
/// REF: FUN_801D2910 - the options row renderer.
pub fn options_hand_cursor_sprite(
    rects: &SaveMenuAtlasRects,
    pen: (i32, i32),
    row_y_off: i32,
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> SpriteDraw {
    let scale = stage_scale.max(1) as i32;
    let (_, _, w, h) = rects.cursor;
    SpriteDraw {
        dst: (
            stage_origin.0 + (pen.0 - 10) * scale,
            stage_origin.1 + (pen.1 + row_y_off) * scale,
            w * stage_scale,
            h * stage_scale,
        ),
        src: rects.cursor,
        color: [1.0, 1.0, 1.0, 1.0],
    }
}

/// Build [`TextDraw`]s for the key-rebind panel. Each row shows a button
/// label paired with its bound key and controller button
/// ([`key_rebind_value`]).
///
/// The panel shares the settings window (content `(24,40,256,148)`), which
/// holds ten 14-px rows - not the sixteen buttons in one column, which ran
/// off the bottom of the screen. The buttons sit in two columns of
/// [`KEY_REBIND_COLUMN_ROWS`] (face buttons + D-pad, then shoulders +
/// Start / Select / sticks), placed by [`key_rebind_columns`] from the
/// font's own widths, so the header, the rows and the footer hint all land
/// inside the frame and no value runs into a label.
///
/// A key and controller button too wide for their column together
/// (`Num Enter Triangle`) would run into the next column, or past the
/// window's right edge. Such a row shows the key alone, marked `+`, and the
/// cursor's row spells its whole binding out at the header's right.
pub fn key_rebind_draws_for(
    font: &legaia_font::Font,
    rows: &[(&str, &str, &str)],
    cursor: u8,
    awaiting: bool,
    pen: (i32, i32),
) -> Vec<TextDraw> {
    // The value popup's 13-px pitch: header, eight rows and a two-line
    // hint then fit the settings window's frame.
    const LINE_H: i32 = 13;
    let white: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
    let gold: [f32; 4] = [1.0, 0.85, 0.3, 1.0];
    let dim: [f32; 4] = [0.6, 0.6, 0.6, 1.0];

    const HEADER_H: i32 = 16;
    let mut out = Vec::new();
    out.extend(text_draws_for(&font.layout_ascii("KEY REBIND"), pen, gold));

    let columns = key_rebind_columns(font, rows);
    let per_col = KEY_REBIND_COLUMN_ROWS;
    for (i, (button, key, pad)) in rows.iter().enumerate() {
        let c = columns[(i / per_col).min(1)];
        let x = pen.0 + c.x;
        let y = pen.1 + HEADER_H + (i % per_col) as i32 * LINE_H;
        let selected = i as u8 == cursor;
        let color = if selected { gold } else { white };
        if selected {
            out.extend(text_draws_for(&font.layout_ascii(">"), (x, y), color));
        }
        out.extend(text_draws_for(
            &font.layout_ascii(button),
            (x + KEY_REBIND_LABEL_X, y),
            color,
        ));
        let whole = key_rebind_value(key, pad);
        let fits = font.layout_ascii(&whole).advance_x as i32 <= c.room;
        let value = if selected && awaiting {
            "...".to_string()
        } else if fits {
            whole.clone()
        } else {
            key_rebind_clipped(font, key, c.room.max(0) as u32)
        };
        out.extend(text_draws_for(
            &font.layout_ascii(&value),
            (x + c.key_x, y),
            color,
        ));
        if selected && !fits {
            // Right-aligned against the content edge, after the title.
            let full = font.layout_ascii(&whole);
            out.extend(text_draws_for(
                &full,
                (pen.0 + KEY_REBIND_CONTENT_W - full.advance_x as i32, pen.1),
                dim,
            ));
        }
    }
    let shown = rows.len().min(per_col) as i32;
    let hint_y = pen.1 + HEADER_H + shown * LINE_H + 2;
    // A controller press binds in the wait (Circle included), so the wait's
    // hint says how to keep a row as it is.
    let (first, second) = if awaiting {
        ("Press a key or a pad button", "Its own button keeps it")
    } else {
        ("Cross: Bind   Circle: Cancel", "Start: Save")
    };
    out.extend(text_draws_for(
        &font.layout_ascii(&prompt_words(first)),
        (pen.0, hint_y),
        dim,
    ));
    out.extend(text_draws_for(
        &font.layout_ascii(&prompt_words(second)),
        (pen.0, hint_y + LINE_H),
        dim,
    ));
    out
}

/// One column of the key-rebind panel, in pixels from the panel's pen:
/// where it starts, where its values start, and how wide a value may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyRebindColumn {
    pub x: i32,
    pub key_x: i32,
    pub room: i32,
}

/// Place the key-rebind panel's two columns for `rows` in `font`.
///
/// A column's values start [`KEY_REBIND_GAP`] past its widest button label
/// (`Triangle` in the first, `Select` in the second). The second column
/// starts past the first's widest value, but never before the panel's
/// middle - so a rebind does not move it unless the first column outgrows
/// that - and never so far right that its own widest label leaves its
/// values no room.
pub fn key_rebind_columns(
    font: &legaia_font::Font,
    rows: &[(&str, &str, &str)],
) -> [KeyRebindColumn; 2] {
    let per_col = KEY_REBIND_COLUMN_ROWS;
    let width = |s: &str| font.layout_ascii(s).advance_x as i32;
    let col = |c: usize| rows.iter().skip(c * per_col).take(per_col);
    let key_x = |c: usize| {
        KEY_REBIND_LABEL_X + col(c).map(|(b, ..)| width(b)).max().unwrap_or(0) + KEY_REBIND_GAP
    };
    let widest_value = |c: usize| {
        col(c)
            .map(|(_, k, p)| width(&key_rebind_value(k, p)))
            .max()
            .unwrap_or(0)
    };
    let (k0, k1) = (key_x(0), key_x(1));
    let x1 = (k0 + widest_value(0) + KEY_REBIND_GAP)
        .max(KEY_REBIND_CONTENT_W / 2)
        .min(KEY_REBIND_CONTENT_W - k1 - KEY_REBIND_MIN_ROOM);
    [
        KeyRebindColumn {
            x: 0,
            key_x: k0,
            room: x1 - KEY_REBIND_GAP - k0,
        },
        KeyRebindColumn {
            x: x1,
            key_x: k1,
            room: KEY_REBIND_CONTENT_W - x1 - k1,
        },
    ]
}

/// A key-rebind row's value when the whole pair does not fit in `room`
/// pixels: the key, marked `+` for the controller button left out, losing
/// characters off its end only if it is still too wide (no key label of the
/// retail font's widths is).
fn key_rebind_clipped(font: &legaia_font::Font, key: &str, room: u32) -> String {
    let key = if key.is_empty() { "-" } else { key };
    let mut end = key.len();
    loop {
        let v = format!("{}+", &key[..end]);
        if end <= 1 || font.layout_ascii(&v).advance_x <= room {
            return v;
        }
        end = key[..end].char_indices().last().map_or(0, |(i, _)| i);
    }
}

/// What a key-rebind row shows for its bound key's label `key` and
/// controller button's label `pad` (either empty when unbound): `"Z A"`,
/// `"Z"` with no controller binding, `"- A"` with no key.
pub fn key_rebind_value(key: &str, pad: &str) -> String {
    match (key.is_empty(), pad.is_empty()) {
        (_, true) => key.to_string(),
        (true, false) => format!("- {pad}"),
        (false, false) => format!("{key} {pad}"),
    }
}

/// Buttons per column of the key-rebind panel.
pub const KEY_REBIND_COLUMN_ROWS: usize = 8;
/// Width of the key-rebind panel: the settings window's content.
pub const KEY_REBIND_CONTENT_W: i32 = 256;
/// Button-label inset inside a key-rebind column, past the `>` marker.
pub const KEY_REBIND_LABEL_X: i32 = 10;
/// Space between a key-rebind label and its value, and between a value and
/// the next column.
pub const KEY_REBIND_GAP: i32 = 4;
/// The least value room [`key_rebind_columns`] leaves the second column.
pub const KEY_REBIND_MIN_ROOM: i32 = 40;

/// Menu ink 5 - the teal the confirm-prompt option rows stage
/// (`DAT_8007B454 = 5` before each option string).
pub const CONFIRM_OPTION_INK: [f32; 4] = OPTIONS_INK_TEAL;

/// Row pitch of the confirm-prompt windows.
pub const CONFIRM_PROMPT_PITCH_Y: i32 = 0xE;
/// X inset of the option strings (`WX + 0x44`).
pub const CONFIRM_OPTION_X: i32 = 0x44;
/// X inset of the pointing-hand cursor on the focused option row
/// (`WX + 0x30`).
pub const CONFIRM_HAND_X: i32 = 0x30;
/// Second-prompt-line indent of the 3-line variant (`WX + 0xC`).
pub const CONFIRM_PROMPT_LINE2_X: i32 = 0xC;

/// Build [`TextDraw`]s for the pause-menu save-flow Yes/No prompt
/// windows: `prompt` lines from the window origin (line 2, when
/// present, indents [`CONFIRM_PROMPT_LINE2_X`]), then the two option
/// rows at `WX + 0x44` in menu ink 5, each a [`CONFIRM_PROMPT_PITCH_Y`]
/// step down. The pointing-hand cursor belongs on the focused option
/// row at `WX + 0x30` ([`confirm_prompt_hand_pos`]); the retail cursor
/// word (`DAT_801E46D0`) hides it under bit `0x4000`.
///
/// PORT: FUN_801d1dac (1 prompt line + 2 options; see
/// `ghidra/scripts/funcs/overlay_menu_801d1dac.txt`)
/// PORT: FUN_801d1f10 (the 3-line variant - a second, indented prompt
/// line shifts the option block one pitch down)
pub fn confirm_prompt_draws(
    font: &legaia_font::Font,
    prompt: &[&str],
    options: &[&str],
    pen: (i32, i32),
) -> Vec<TextDraw> {
    let mut out = Vec::new();
    let mut y = pen.1;
    for (i, line) in prompt.iter().enumerate() {
        let x = if i == 0 {
            pen.0
        } else {
            pen.0 + CONFIRM_PROMPT_LINE2_X
        };
        out.extend(text_draws_for(
            &font.layout_ascii(line),
            (x, y),
            OPTIONS_INK_WHITE,
        ));
        y += CONFIRM_PROMPT_PITCH_Y;
    }
    for opt in options {
        out.extend(text_draws_for(
            &font.layout_ascii(opt),
            (pen.0 + CONFIRM_OPTION_X, y),
            CONFIRM_OPTION_INK,
        ));
        y += CONFIRM_PROMPT_PITCH_Y;
    }
    out
}

/// Stage position of the hand cursor for option row `cursor` of a
/// [`confirm_prompt_draws`] window with `prompt_lines` prompt rows.
///
/// REF: FUN_801d1dac / FUN_801d1f10 (the `FUN_8002B994(kind 0, blink,
/// WX + 0x30, row_y)` calls)
pub fn confirm_prompt_hand_pos(pen: (i32, i32), prompt_lines: usize, cursor: u8) -> (i32, i32) {
    (
        pen.0 + CONFIRM_HAND_X,
        pen.1 + (prompt_lines as i32 + cursor as i32) * CONFIRM_PROMPT_PITCH_Y,
    )
}

#[cfg(test)]
mod confirm_prompt_tests {
    use super::*;

    /// Top-left of the first glyph of each emitted run, in draw order.
    fn run_origins(draws: &[TextDraw]) -> Vec<(i32, i32)> {
        // Every glyph of a run shares the run's baseline row, and the
        // builder emits runs back to back, so a new row (or a leftward
        // jump) starts a new run.
        let mut out: Vec<(i32, i32)> = Vec::new();
        let mut prev: Option<(i32, i32)> = None;
        for d in draws {
            let (x, y, _, _) = d.dst;
            let starts_run = match prev {
                None => true,
                Some((px, py)) => y != py || x < px,
            };
            if starts_run {
                out.push((x, y));
            }
            prev = Some((x, y));
        }
        out
    }

    /// `FUN_801D1DAC`: prompt at the window pen, then the two option rows
    /// at `WX + 0x44`, one `0xE` pitch apart. The X inset is the thing
    /// that separates this window from its Throw Out sibling
    /// (`FUN_801D1B20`, options at `WX + 0x3C`), so pin it.
    #[test]
    fn one_line_variant_places_options_at_the_traced_inset() {
        let font = legaia_font::synthetic_for_tests();
        let pen = (14, 38);
        let draws = confirm_prompt_draws(&font, &["Do you wish to save?"], &["Yes", "No"], pen);
        let origins = run_origins(&draws);
        assert_eq!(origins.len(), 3, "prompt + two options");
        assert_eq!(origins[0], pen);
        assert_eq!(origins[1], (pen.0 + 0x44, pen.1 + 0xE));
        assert_eq!(origins[2], (pen.0 + 0x44, pen.1 + 0x1C));
    }

    /// `FUN_801D1F10`: a second prompt line indented `WX + 0xC` pushes the
    /// whole option block one pitch down. Its rows then coincide with the
    /// Throw Out confirm's `WY + 0x1C` / `WY + 0x2A`, which is what makes
    /// the two easy to confuse - the inset is the discriminator.
    #[test]
    fn three_line_variant_indents_line_two_and_shifts_the_options() {
        let font = legaia_font::synthetic_for_tests();
        let pen = (14, 38);
        let draws = confirm_prompt_draws(
            &font,
            &["Overwrite the", "saved data?"],
            &["Yes", "No"],
            pen,
        );
        let origins = run_origins(&draws);
        assert_eq!(origins.len(), 4);
        assert_eq!(origins[0], pen);
        assert_eq!(origins[1], (pen.0 + CONFIRM_PROMPT_LINE2_X, pen.1 + 0xE));
        assert_eq!(origins[2], (pen.0 + 0x44, pen.1 + 0x1C));
        assert_eq!(origins[3], (pen.0 + 0x44, pen.1 + 0x2A));
    }

    /// Retail stages `DAT_8007B454 = 5` before each option string and
    /// leaves the prompt on the default white - the option rows are teal,
    /// the prompt is not.
    #[test]
    fn options_take_menu_ink_five_and_the_prompt_does_not() {
        let font = legaia_font::synthetic_for_tests();
        let draws = confirm_prompt_draws(&font, &["Save?"], &["Yes", "No"], (0, 0));
        let prompt_row: Vec<_> = draws.iter().filter(|d| d.dst.1 == 0).collect();
        assert!(!prompt_row.is_empty());
        assert!(prompt_row.iter().all(|d| d.color == OPTIONS_INK_WHITE));
        let option_rows: Vec<_> = draws.iter().filter(|d| d.dst.1 > 0).collect();
        assert!(!option_rows.is_empty());
        assert!(option_rows.iter().all(|d| d.color == CONFIRM_OPTION_INK));
    }

    /// The hand sits `0x14` left of the option strings (`WX + 0x30` vs
    /// `WX + 0x44`) on the focused row, and steps by the same pitch the
    /// rows do.
    #[test]
    fn hand_tracks_the_focused_option_row() {
        let pen = (14, 38);
        assert_eq!(
            confirm_prompt_hand_pos(pen, 1, 0),
            (pen.0 + CONFIRM_HAND_X, pen.1 + CONFIRM_PROMPT_PITCH_Y)
        );
        assert_eq!(
            confirm_prompt_hand_pos(pen, 1, 1),
            (pen.0 + CONFIRM_HAND_X, pen.1 + 2 * CONFIRM_PROMPT_PITCH_Y)
        );
        assert_eq!(
            confirm_prompt_hand_pos(pen, 2, 0),
            (pen.0 + CONFIRM_HAND_X, pen.1 + 2 * CONFIRM_PROMPT_PITCH_Y)
        );
        assert_eq!(CONFIRM_OPTION_X - CONFIRM_HAND_X, 0x14);
    }
}

#[cfg(test)]
mod options_window_fit_tests {
    use super::*;

    /// Settings window (id 48) content rect.
    const WIN: (i32, i32, i32, i32) = (24, 40, 256, 148);

    /// Inside the window's frame (the border art sits 8 px past the
    /// content rect; glyph cells are taller than their ink).
    fn inside(d: &TextDraw, extra_h: i32) -> bool {
        let (x, y, w, h) = d.dst;
        x >= WIN.0 - 8
            && y >= WIN.1 - 8
            && x + w as i32 <= WIN.0 + WIN.2 + 8
            && y + h as i32 <= WIN.1 + WIN.3 + 8 + extra_h
    }

    fn rows(n: usize) -> Vec<OptionsRowView<'static>> {
        (0..n)
            .map(|i| OptionsRowView {
                label: if i == 10 {
                    "Key Config"
                } else {
                    "Battle Camera"
                },
                value: Some(if i == 10 { "Edit" } else { "Normal" }),
                teal: false,
                // The retail layout: 14 px, 20 on the two separator rows.
                advance: if i == 2 || i == 4 { 20 } else { 14 },
            })
            .collect()
    }

    #[test]
    fn retail_ten_rows_keep_the_retail_window() {
        assert_eq!(options_window_extra_height(&rows(10)), 0);
    }

    #[test]
    fn key_config_row_stays_inside_the_grown_frame() {
        let font = legaia_font::synthetic_for_tests();
        let r = rows(11);
        let extra = options_window_extra_height(&r);
        assert_eq!(extra, 14);
        let draws = options_draws_for(&font, &r, 10, None, false, (WIN.0, WIN.1), OPTIONS_VALUE_DX);
        assert!(!draws.is_empty());
        let bad: Vec<_> = draws
            .iter()
            .filter(|d| !inside(d, extra))
            .map(|d| d.dst)
            .collect();
        assert!(bad.is_empty(), "{bad:?}");
        // Without the growth the Key Config glyphs cross the bottom edge.
        assert!(draws.iter().any(|d| !inside(d, 0)));
    }

    const BUTTONS: [&str; 16] = [
        "Cross", "Circle", "Triangle", "Square", "Up", "Down", "Left", "Right", "L1", "R1", "L2",
        "R2", "Start", "Select", "L3", "R3",
    ];

    /// Every glyph of a rebind row stays in its own column: the label ends
    /// before the value starts (`Triangle` once ran into its key), and the
    /// value ends before the next column (or the window's right edge).
    fn assert_rows_keep_their_columns(
        font: &legaia_font::Font,
        rows: &[(&str, &str, &str)],
        draws: &[TextDraw],
    ) {
        let cols = key_rebind_columns(font, rows);
        let row_top = WIN.1 + 16;
        let rows_end = row_top + 13 * KEY_REBIND_COLUMN_ROWS as i32;
        for d in draws {
            let (x, y, ..) = (d.dst.0 - WIN.0, d.dst.1, ());
            if y < row_top || y >= rows_end {
                continue; // the header and the full-width hint lines
            }
            let c = if x >= cols[1].x { cols[1] } else { cols[0] };
            let right = c.x + c.key_x + c.room;
            assert!(x < right, "glyph at {x},{y} past its column's edge {right}");
            assert!(right <= KEY_REBIND_CONTENT_W, "{right}");
        }
        for (i, (button, ..)) in rows.iter().enumerate() {
            let c = cols[(i / KEY_REBIND_COLUMN_ROWS).min(1)];
            let end = KEY_REBIND_LABEL_X + font.layout_ascii(button).advance_x as i32;
            assert!(
                end + KEY_REBIND_GAP <= c.key_x,
                "{button} runs into its key"
            );
        }
        assert!(cols[0].key_x + cols[0].room + KEY_REBIND_GAP <= cols[1].x);
    }

    /// A key and controller button wider than their column together - a
    /// keypad key on a PlayStation pad's Triangle - would cross into the
    /// next column, or past the window's right edge in the second. The row
    /// shows the key alone, marked, and the cursor row's whole binding sits
    /// at the header's right, clear of the title.
    #[test]
    fn a_rebind_row_too_wide_for_its_column_shows_its_key_alone() {
        let font = legaia_font::synthetic_for_tests();
        let rows: Vec<(&str, &str, &str)> = BUTTONS
            .iter()
            .map(|n| (*n, "Num Enter", "Triangle"))
            .collect();
        let cols = key_rebind_columns(&font, &rows);
        let wide = font
            .layout_ascii(&key_rebind_value("Num Enter", "Triangle"))
            .advance_x;
        assert!(
            wide as i32 > cols[1].room,
            "the pair is wider than the column"
        );
        let cursor = 13;
        let draws = key_rebind_draws_for(&font, &rows, cursor, false, (WIN.0, WIN.1));
        let bad: Vec<_> = draws
            .iter()
            .filter(|d| !inside(d, 0))
            .map(|d| d.dst)
            .collect();
        assert!(bad.is_empty(), "{bad:?}");
        assert_rows_keep_their_columns(&font, &rows, &draws);
        // The cursor row spells the whole binding out on the header line,
        // clear of the title.
        let title = font.layout_ascii("KEY REBIND");
        let header: Vec<_> = draws.iter().filter(|d| d.dst.1 == WIN.1).collect();
        let whole = font.layout_ascii("Num Enter Triangle").glyphs.len();
        assert_eq!(header.len(), title.glyphs.len() + whole);
        assert!(
            header[title.glyphs.len()].dst.0 > WIN.0 + title.advance_x as i32,
            "the binding starts past the title"
        );
        // A pair that fits is shown whole, with nothing on the header.
        let short: Vec<(&str, &str, &str)> = BUTTONS.iter().map(|n| (*n, "Z", "A")).collect();
        let draws = key_rebind_draws_for(&font, &short, cursor, false, (WIN.0, WIN.1));
        let on_header = draws.iter().filter(|d| d.dst.1 == WIN.1).count();
        assert_eq!(on_header, title.glyphs.len());
        assert_rows_keep_their_columns(&font, &short, &draws);
    }

    /// The default table with a controller's labels (`Right D-Right`,
    /// `RShift Back`) keeps every label clear of its key and every value
    /// inside its column.
    #[test]
    fn the_default_rebind_rows_keep_their_columns() {
        let font = legaia_font::synthetic_for_tests();
        let rows: Vec<(&str, &str, &str)> = BUTTONS
            .iter()
            .zip([
                ("Z", "A"),
                ("S", "B"),
                ("A", "Y"),
                ("X", "X"),
                ("Up", "D-Up"),
                ("Down", "D-Down"),
                ("Left", "D-Left"),
                ("Right", "D-Right"),
                ("Q", "LB"),
                ("W", "RB"),
                ("1", "LT"),
                ("2", "RT"),
                ("Enter", "Menu"),
                ("RShift", "Back"),
                ("", "LS"),
                ("", "RS"),
            ])
            .map(|(b, (k, p))| (*b, k, p))
            .collect();
        for cursor in [0, 7, 13] {
            let draws = key_rebind_draws_for(&font, &rows, cursor, false, (WIN.0, WIN.1));
            let bad: Vec<_> = draws
                .iter()
                .filter(|d| !inside(d, 0))
                .map(|d| d.dst)
                .collect();
            assert!(bad.is_empty(), "{bad:?}");
            assert_rows_keep_their_columns(&font, &rows, &draws);
        }
    }

    #[test]
    fn sixteen_button_rebind_panel_fits_the_settings_window() {
        let font = legaia_font::synthetic_for_tests();
        let rows: Vec<(&str, &str, &str)> = BUTTONS.iter().map(|n| (*n, "RShift", "")).collect();
        let draws = key_rebind_draws_for(&font, &rows, 15, false, (WIN.0, WIN.1));
        let bad: Vec<_> = draws
            .iter()
            .filter(|d| !inside(d, 0))
            .map(|d| d.dst)
            .collect();
        assert!(bad.is_empty(), "{bad:?}");
    }
}
