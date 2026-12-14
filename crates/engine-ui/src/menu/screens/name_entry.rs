use crate::*;

// ---------------------------------------------------------------------------
// Name-entry overlay - retail-traced geometry.
//
// Every constant below is in 320x240 PSX-framebuffer "stage" pixels, pinned
// against the live retail draw stream (GP0 ring dump of the town01 opening
// name-entry screen) and the renderer `FUN_801E6B34`:
//
// - overlay base `(32, 99)` (the op-0x49 context's `+0xA/+0xC` pen);
// - grid window: 9-slice footprint `(24, 91, 272, 120)` (4 px border band,
//   filigree fill), the same pause-menu window skin family;
// - name-field window: footprint `(196, 71, 88, 28)` = the renderer's
//   `FUN_8002C69C(base_x + 0xAC, base_y - 0x14, 0x48, 0xC)` centre rect
//   inflated by the 8 px skin border;
// - glyph grid: origin `base + (4, 4)` = `(36, 103)`, 15 px column pitch,
//   14 px row pitch, ink 7 white;
// - control bar at `y = base + 92 = 191`: "BS" at `x = 36`, the quoted
//   default name at `x = 148`, "Select" at `x = 244`, ink 6 gold;
// - working name at `(208, 79)` ink 7 white, teal `_` caret 2 px after the
//   name (ink 5; `box_x + width + 6`, the box 4 px left of the pen),
//   75%-duty blink (`frame & 0x18`);
// - hand cursor 16x16: grid cell -> `(16 + col*15, 101 + row*14)`; control
//   anchors -> `x = {16, 128, 224}, y = 189`;
// - prompt "Select your name." at `(176, 32)` white; the confirm state
//   replaces it with "Is this name okay?" at `(172, 24)` plus stacked teal
//   "Yes" `(204, 38)` / "No" `(204, 50)` rows, hand at `x = 172` on the
//   selected row (opens on No).
// ---------------------------------------------------------------------------

/// Overlay base pen (the op-0x49 context `+0xA/+0xC`).
pub const NAME_ENTRY_BASE: (i32, i32) = (32, 99);
/// Grid-window 9-slice footprint (outer rect incl. the 4 px border band).
pub const NAME_ENTRY_GRID_WINDOW: (i32, i32, i32, i32) = (24, 91, 272, 120);
/// Name-field window 9-slice footprint.
pub const NAME_ENTRY_NAME_WINDOW: (i32, i32, i32, i32) = (196, 71, 88, 28);
/// Glyph-grid origin (`base + (4, 4)`).
pub const NAME_ENTRY_GRID_ORIGIN: (i32, i32) = (NAME_ENTRY_BASE.0 + 4, NAME_ENTRY_BASE.1 + 4);
/// Grid column pitch (`FUN_801E6B34`'s `col * 0xF`).
pub const NAME_ENTRY_COL_PITCH: i32 = 15;
/// Grid row pitch (`row * 0xE`).
pub const NAME_ENTRY_ROW_PITCH: i32 = 14;
/// Control-bar label x offsets from base (+4 pen shift applied), traced from
/// the `0x801F2B2C` position table `(0, 92) (112, 92) (208, 92)`.
pub const NAME_ENTRY_CONTROL_XS: [i32; 3] = [36, 148, 244];
/// Control-bar label baseline y (`base_y + 0x5C`).
pub const NAME_ENTRY_CONTROL_Y: i32 = NAME_ENTRY_BASE.1 + 92;
/// Working-name pen (`base + (0xB0, -0x14)`).
pub const NAME_ENTRY_NAME_PEN: (i32, i32) = (NAME_ENTRY_BASE.0 + 0xB0, NAME_ENTRY_BASE.1 - 0x14);
/// Editing-state prompt pen.
pub const NAME_ENTRY_PROMPT_PEN: (i32, i32) = (176, 32);
/// Confirm-state prompt pen.
pub const NAME_ENTRY_CONFIRM_PEN: (i32, i32) = (172, 24);
/// Confirm "Yes" row pen (the "No" row sits one 12 px pitch below).
pub const NAME_ENTRY_YES_PEN: (i32, i32) = (204, 38);
/// Confirm option row pitch.
pub const NAME_ENTRY_OPTION_PITCH: i32 = 12;

/// Renderer-agnostic view of the name-entry overlay (engine-core's
/// `name_entry::NameEntry` projected to primitives, so this crate stays
/// decoupled from engine-core). Built per frame by the shell.
pub struct NameEntryView<'a> {
    /// The six selectable glyph rows (`|` marks a non-selectable separator).
    pub grid_rows: &'a [&'a str],
    /// Working name buffer.
    pub name: &'a str,
    /// The template default name (the middle control's quoted label).
    pub default_name: &'a str,
    /// Highlighted glyph cell `(row, col)` when the cursor is in the grid.
    pub grid_cursor: Option<(usize, usize)>,
    /// Highlighted control button (0 = BS, 1 = default, 2 = Select) when the
    /// cursor is on the bar.
    pub control_cursor: Option<usize>,
    /// `true` while the "Is this name okay?" Yes/No prompt is showing.
    pub confirming: bool,
    /// Yes/No selection during the confirm prompt (`true` = Yes; retail
    /// opens on No).
    pub confirm_yes: bool,
    /// Caret blink state (the trailing `_` after the name; retail blinks it
    /// at 75% duty from `frame & 0x18`).
    pub caret_on: bool,
    /// The prompts off the field overlay
    /// ([`legaia_ui_formats::name_entry_prompts`]), so a language pack's
    /// wording reaches the screen; `None` (or a slot the image lacks) draws
    /// the port's English.
    pub prompts: Option<&'a legaia_ui_formats::name_entry_prompts::NameEntryPrompts>,
    /// The character being named (the op's second byte). The editing prompt
    /// is the table's slot for it (`0x801F3324 + char * 4`, `0x801F052C`):
    /// "Select your name.", "Tell me my name." or the Biron monk's question.
    pub char_index: usize,
    /// The line above the grid this frame: `0` the editing prompt, `1`
    /// none, `2` the confirm question with its choices and hand
    /// (`engine-menus`' `NameEntryLine`). [`Self::confirming`] is the
    /// renderer's shape word, which lags it by a frame on the way in.
    pub line: u8,
    /// The idle bob (stage pixels) the hand takes this frame. Every hand
    /// here is a mode-`1` call of `FUN_8002B994` kind `0` while the screen
    /// takes input (the grid's `a1 = (_DAT_8007BB94 == 1)` at
    /// `0x801E6C2C..0x801E6C40`, the confirm's `li a1,0x1` at `0x801F0A40`),
    /// so it bobs off the kind's shared timer, which the host steps with
    /// [`name_entry_hand_call`]. `(0, 0)` draws it unmoved.
    pub hand_bob: (i32, i32),
}

/// The stage position the name entry hands the cursor primitive this frame,
/// `None` with no hand. Grid cell: `(cell_x - 0x10, cell_y - 2)` with the
/// cell at `base + (col*15, 4 + row*14)`; control bar: the three label
/// anchors at `x = base + {0, 112, 208} - 0x10, y = 189`; confirm: `x = 172`
/// on the selected Yes/No row.
pub fn name_entry_hand_call(view: &NameEntryView<'_>) -> Option<(i32, i32)> {
    if view.line == 2 {
        let row = if view.confirm_yes { 0 } else { 1 };
        Some((
            // `FUN_8002B994(0, 1, 0xAC, choice * 0xC + 0x26)`, `0x801F0A40`.
            NAME_ENTRY_YES_PEN.0 - 0x20,
            NAME_ENTRY_YES_PEN.1 + row * NAME_ENTRY_OPTION_PITCH,
        ))
    } else if view.confirming {
        // Shape `4` with no prompt up: the call that seats the confirm.
        None
    } else if let Some((r, c)) = view.grid_cursor {
        Some((
            NAME_ENTRY_BASE.0 + c as i32 * NAME_ENTRY_COL_PITCH - 0x10,
            NAME_ENTRY_BASE.1 + 4 + r as i32 * NAME_ENTRY_ROW_PITCH - 2,
        ))
    } else {
        view.control_cursor.map(|i| {
            (
                NAME_ENTRY_BASE.0 + [0, 112, 208][i.min(2)] - 0x10,
                NAME_ENTRY_CONTROL_Y - 2,
            )
        })
    }
}

/// Build the name-entry overlay's [`TextDraw`]s in **stage pixels** (320x240
/// framebuffer space). The caller scales them into the surface with
/// [`scale_stage_text_draws`], the same transform the dialog box uses -
/// keeping text and the sprite chrome locked together.
///
/// Layout is the traced retail geometry (module doc): grid glyphs ink-7
/// white at 15/14 px pitch, gold control-bar labels, the working name +
/// blinking teal caret in the name-field box, and either the "Select your
/// name." prompt (editing) or "Is this name okay?" + stacked teal Yes/No
/// rows (confirming). The hand cursor and window chrome are sprites - see
/// [`name_entry_chrome_sprite_draws_for`].
///
/// PORT: FUN_801E6B34
pub fn name_entry_draws_for(font: &legaia_font::Font, view: &NameEntryView<'_>) -> Vec<TextDraw> {
    let white = MENU_TEXT_WHITE;
    let gold = MENU_TEXT_GOLD;
    let teal = MENU_TEXT_TEAL;
    let prompt = |p: legaia_ui_formats::name_entry_prompts::NamePrompt, english: &'static str| {
        view.prompts.and_then(|t| t.get(p)).unwrap_or(english)
    };
    use legaia_ui_formats::name_entry_prompts::NamePrompt;

    let mut out = Vec::new();

    // Prompt line(s). Confirming replaces the select prompt entirely
    // (retail draws the confirm text + Yes/No where the prompt line was).
    if view.line == 1 {
    } else if view.line == 2 {
        out.extend(text_draws_for(
            &font.layout_ascii(prompt(NamePrompt::Confirm, "Is this name okay?")),
            NAME_ENTRY_CONFIRM_PEN,
            white,
        ));
        out.extend(text_draws_for(
            &font.layout_ascii(prompt(NamePrompt::Yes, "Yes")),
            NAME_ENTRY_YES_PEN,
            teal,
        ));
        out.extend(text_draws_for(
            &font.layout_ascii(prompt(NamePrompt::No, "No")),
            (
                NAME_ENTRY_YES_PEN.0,
                NAME_ENTRY_YES_PEN.1 + NAME_ENTRY_OPTION_PITCH,
            ),
            teal,
        ));
    } else {
        let (slot, english) = match view.char_index {
            1 => (NamePrompt::TellMe, "Tell me my name."),
            2 => (NamePrompt::BironMonk, "Select your name."),
            _ => (NamePrompt::Select, "Select your name."),
        };
        out.extend(text_draws_for(
            &font.layout_ascii(prompt(slot, english)),
            NAME_ENTRY_PROMPT_PEN,
            white,
        ));
    }

    // Working name (always shown; the caret only while editing).
    out.extend(text_draws_for(
        &font.layout_ascii(view.name),
        NAME_ENTRY_NAME_PEN,
        white,
    ));
    // The caret needs room for a tenth byte too (`slti v0,v0,0x9` on the
    // name's length, `0x801E6E74`).
    if !view.confirming && view.caret_on && view.name.len() < 9 {
        // The measurer `FUN_80035F04` over the name: each byte's table
        // width plus one, blanks included.
        let name_w: i32 = view.name.bytes().map(|b| font.advance_of(b) as i32).sum();
        // Retail draws the `_` caret, ink 5 teal, at the name-field box's
        // left edge (`base + 0xAC`, 4 px left of the name pen) plus the
        // name's width plus 6 (`0x801E6EF8..0x801E6EFC`) - 2 px after the
        // name. It is drawn only while the glyph under a grid cursor
        // (its width + 1, `0x801E6EC4..0x801E6ECC`) or, off the grid, 12 px
        // (`li s0,0xc`) still fits the 57 px field (`slti v0,v0,0x39`).
        let room = match view.grid_cursor.and_then(|(r, c)| {
            view.grid_rows
                .get(r)
                .and_then(|row| row.as_bytes().get(c).copied())
        }) {
            Some(ch) => font.advance_of(ch) as i32,
            None => 0xC,
        };
        if name_w + room < 0x39 {
            out.extend(text_draws_for(
                &font.layout_ascii("_"),
                (
                    NAME_ENTRY_NAME_PEN.0 - 4 + name_w + 6,
                    NAME_ENTRY_NAME_PEN.1,
                ),
                teal,
            ));
        }
    }

    // Character grid: ink-7 white, skipping `|` separators and blank cells
    // (retail draws nothing for the selectable space cells).
    for (r, row) in view.grid_rows.iter().enumerate() {
        for (c, ch) in row.bytes().enumerate() {
            if ch == b'|' || ch == b' ' {
                continue;
            }
            let x = NAME_ENTRY_GRID_ORIGIN.0 + c as i32 * NAME_ENTRY_COL_PITCH;
            let y = NAME_ENTRY_GRID_ORIGIN.1 + r as i32 * NAME_ENTRY_ROW_PITCH;
            out.extend(text_draws_for(
                &font.layout_ascii(&(ch as char).to_string()),
                (x, y),
                white,
            ));
        }
    }

    // Control bar: gold labels "BS" / `` `<default>' `` / "Select" (the
    // middle label is the quoted template name - the retail button restores
    // it).
    let quoted = format!("`{}'", view.default_name);
    let labels: [&str; 3] = ["BS", &quoted, "Select"];
    for (i, label) in labels.iter().enumerate() {
        out.extend(text_draws_for(
            &font.layout_ascii(label),
            (NAME_ENTRY_CONTROL_XS[i], NAME_ENTRY_CONTROL_Y),
            gold,
        ));
    }

    out
}

/// Build the name-entry overlay's sprite chrome: the two filigree-filled
/// 9-slice windows (grid + name field, the pause-menu skin family) and the
/// pointing-hand cursor, positioned per the traced retail geometry. Layered
/// under the text exactly like the dialog chrome.
///
/// `stage_origin` / `stage_scale` are the shared boot-UI stage transform.
///
/// REF: FUN_801E6B34
/// REF: FUN_8002C69C
pub fn name_entry_chrome_sprite_draws_for(
    rects: &SaveMenuAtlasRects,
    view: &NameEntryView<'_>,
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<SpriteDraw> {
    let mut out =
        menu_window_chrome_draws_for(rects, NAME_ENTRY_GRID_WINDOW, stage_origin, stage_scale);
    out.extend(menu_window_chrome_draws_for(
        rects,
        NAME_ENTRY_NAME_WINDOW,
        stage_origin,
        stage_scale,
    ));

    // Hand cursor ([`name_entry_hand_call`]), moved by the frame's bob.
    let hand = name_entry_hand_call(view).map(|(x, y)| (x + view.hand_bob.0, y + view.hand_bob.1));
    if let Some((hx, hy)) = hand {
        let scale = stage_scale.max(1) as i32;
        let (_, _, w, h) = rects.cursor;
        // Both hands are `FUN_8002B994` (the grid's `jal` at `0x801E6C48`,
        // the confirm's at `0x801F0A5C`): the 15-texel quad
        // ([`crate::cursor_prim_texel_span`]).
        let (body, edge) = crate::cursor_prim_texel_span(SpriteDraw {
            dst: (
                stage_origin.0 + hx * scale,
                stage_origin.1 + hy * scale,
                w * stage_scale,
                h * stage_scale,
            ),
            src: rects.cursor,
            color: [1.0, 1.0, 1.0, 1.0],
        });
        out.push(body);
        out.extend(edge);
    }
    out
}

/// Build [`TextDraw`]s for one opening-cutscene narration page (a single
/// subtitle line), horizontally centered at `center_x` with its baseline at
/// `top_y`, both in surface pixels. The host calls this with the active
/// page text from `legaia_engine_field::cutscene_narration::CutsceneNarration`
/// each frame; an empty / completed narration draws nothing.
///
/// Centering is computed from the font metrics (`center_x - width / 2`), the
/// same scheme [`now_checking_text_draws_for`] uses for retail-style centered
/// dialog. Subtitles are bottom-anchored by the caller's `top_y`.
pub fn cutscene_narration_draws_for(
    font: &legaia_font::Font,
    text: &str,
    center_x: i32,
    top_y: i32,
    color: [f32; 4],
) -> Vec<TextDraw> {
    if text.is_empty() {
        return Vec::new();
    }
    let layout = font.layout_ascii_padded(text, font.crawl_glyph_pad());
    let left_x = center_x - (layout.advance_x as i32 / 2);
    text_draws_for(&layout, (left_x, top_y), color)
}

/// Stage-space centre column of the narration crawl and the title card.
pub const CUTSCENE_TEXT_CENTER_X: i32 = 160;

/// What a crawl line's `0x1F` lead adds to retail's measure of it. The roller
/// measures the whole page, lead included (`jal 0x80035F04` with `a0 = s1` at
/// `0x80037588`), and `FUN_80035F04` walks every byte up to the `0x00`, so the
/// lead advances `widths[0x1F] + DAT_800740E8 + 1`: the SCUS width table's
/// byte for `0x1F` (`0x80073F3B`) is `0`, and the glyph pad reads `0` under
/// the crawl (`vozz_ozma_hatching_crawl`'s RAM).
pub const CRAWL_LEAD_ADVANCE: i32 = 1;

/// The left edge retail draws a crawl line at, from the advance of the
/// line's text (the page past its lead). The roller draws from the page's
/// second byte (`a0 = s1 + 1` at `0x80037594`) at
/// `x = (0x140 - width) >> 1` (`0x8003759C..0x800375AC`), `width` being the
/// whole page's measure, so the line sits one pixel left of the text's own
/// centre on `0xA0` and the halving floors.
// PORT: FUN_80037174 (the line's x, 0x80037588..0x800375AC)
pub const fn crawl_line_left_x(text_advance: i32) -> i32 {
    crawl_line_left_x_led(text_advance, CRAWL_LEAD_ADVANCE)
}

/// [`crawl_line_left_x`] for a lead of `lead` pixels
/// (`Font::crawl_lead_advance`: the PAL roller measures in the dialog face,
/// whose `0x1F` cell has a width).
pub const fn crawl_line_left_x_led(text_advance: i32, lead: i32) -> i32 {
    (0x140 - (text_advance + lead)) >> 1
}
/// Stage-space top row of the title card's first page. A card is the dialog
/// pager's box without its frame, and retail recordings of `map01`'s card on
/// the NA and the Spanish disc put its three lines' ink at `y = 92`, `107`
/// and `122`: the pager's 15-line row pitch, the glyph cells two rows above
/// their ink on the NA face.
pub const CUTSCENE_CARD_TOP_Y: i32 = 90;
/// Row pitch between title-card pages, in stage pixels: the dialog box's.
pub const CUTSCENE_CARD_PITCH: i32 = 15;
/// Stage-space left edge of a title card's lines. The lines share one left
/// edge, as a box's rows do; both recordings start their ink at `x = 56`.
pub const CUTSCENE_CARD_LEFT_X: i32 = 56;
/// Rows the PAL dialog face's cells sit above their ink beyond the NA
/// face's two: the Spanish recording's ink is on the NA recording's rows,
/// and the face's capitals start one row lower in their cells.
pub const CUTSCENE_CARD_PAL_LIFT: i32 = 1;

/// The narration crawl and the title card in retail's **320x240 stage**
/// pixels, for both play hosts to scale through their stage transform
/// ([`crate::scale_stage_text_draws`]).
///
/// `crawl` is each visible roller line as `(text, top_y)` with `top_y` in the
/// PSX framebuffer's 240 lines (`NarrationLine::y`); `card` is the title
/// card's pages in order. A crawl line sits where the roller draws it
/// ([`crawl_line_left_x`]); a card page starts at
/// [`CUTSCENE_CARD_LEFT_X`]. Both draw at the font's own 1x glyph size - the retail
/// crawl (`FUN_80037174`) prints one 16-line-pitch row of stage-sized glyphs,
/// so a host that scales only the row's Y into its surface draws the glyphs a
/// fraction of retail's size and the rows further apart than 16 stage lines.
pub fn cutscene_text_stage_draws(
    font: &legaia_font::Font,
    crawl: &[(&str, i32)],
    card: &[&str],
    color: [f32; 4],
) -> Vec<TextDraw> {
    let mut out = Vec::new();
    for &(text, y) in crawl {
        if !(0..=240 - 8).contains(&y) || text.is_empty() {
            continue;
        }
        let layout = font.layout_ascii_padded(text, font.crawl_glyph_pad());
        let left_x =
            crawl_line_left_x_led(layout.advance_x as i32, font.crawl_lead_advance() as i32);
        out.extend(text_draws_for(&layout, (left_x, y), color));
    }
    // A card's lines are the pager's: padded by its glyph pad (the dialog
    // face on a PAL disc), left-aligned on the box's column.
    let lift = CUTSCENE_CARD_PAL_LIFT * font.crawl_glyph_pad() as i32;
    for (i, text) in card.iter().enumerate() {
        if text.is_empty() {
            continue;
        }
        let y = CUTSCENE_CARD_TOP_Y - lift + CUTSCENE_CARD_PITCH * i as i32;
        let layout = font.layout_ascii_padded(text, legaia_font::measure::DIALOG_GLYPH_PAD);
        out.extend(text_draws_for(&layout, (CUTSCENE_CARD_LEFT_X, y), color));
    }
    out
}

#[cfg(test)]
mod cutscene_text_tests {
    use super::*;

    #[test]
    fn crawl_rows_are_stage_space_and_centred_on_the_stage_column() {
        let font = legaia_font::Font::placeholder();
        let text = "abc";
        let width = font.layout_ascii(text).advance_x as i32;
        let draws = cutscene_text_stage_draws(&font, &[(text, 100), (text, 116)], &[], [1.0; 4]);
        assert!(!draws.is_empty());
        let lefts: Vec<i32> = draws.iter().map(|d| d.dst.0).collect();
        assert_eq!(*lefts.iter().min().unwrap(), crawl_line_left_x(width));
        // Two rows, one retail line pitch apart, at their own stage Ys - no
        // surface scale applied here; the host's stage transform does it.
        let mut tops: Vec<i32> = draws.iter().map(|d| d.dst.1).collect();
        tops.sort_unstable();
        tops.dedup();
        assert_eq!(tops.first().copied(), Some(100));
        assert_eq!(tops.last().copied(), Some(116));
    }

    /// The roller measures the page with its `0x1F` lead and draws past it,
    /// floored: a line sits one pixel left of `160 - advance / 2`, whatever
    /// the advance's parity (`vozz_ozma_hatching_crawl` drew every line one
    /// pixel right of retail).
    #[test]
    fn a_crawl_line_sits_where_the_roller_draws_it() {
        assert_eq!(crawl_line_left_x(100), (0x140 - 101) >> 1);
        assert_eq!(crawl_line_left_x(100), 109);
        assert_eq!(crawl_line_left_x(101), 109);
        for w in 0..300 {
            assert_eq!(
                crawl_line_left_x(w),
                CUTSCENE_TEXT_CENTER_X - w / 2 - 1,
                "{w}"
            );
        }
    }

    #[test]
    fn rows_outside_the_stage_are_dropped_and_card_rows_follow_the_band() {
        let font = legaia_font::Font::placeholder();
        assert!(
            cutscene_text_stage_draws(&font, &[("abc", -1), ("abc", 233)], &[], [1.0; 4])
                .is_empty()
        );
        let card = cutscene_text_stage_draws(&font, &[], &["abc", "abc"], [1.0; 4]);
        let mut tops: Vec<i32> = card.iter().map(|d| d.dst.1).collect();
        tops.sort_unstable();
        tops.dedup();
        assert_eq!(
            tops,
            vec![
                CUTSCENE_CARD_TOP_Y,
                CUTSCENE_CARD_TOP_Y + CUTSCENE_CARD_PITCH
            ]
        );
    }
}
