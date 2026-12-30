//! The front-end and choice sheets: widget cells, labels and the pot placements.

/// The "PLAYER SELECT" banner actor state `0x0A` spawns
/// (`FUN_801D6E04(0xC, 0x801DBA6C)`) and parks on [`PLAYER_SELECT_PEN`]. It
/// runs its own life ([`crate::baka_fighter_chrome::BannerScript::Select`]):
/// up from black as the lineup shows, and gone after the frame the pick sets
/// the match phase on.
pub(super) fn player_select_banner() -> super::BannerSpawn {
    super::BannerSpawn {
        id: u16::from(WIDGET_PLAYER_SELECT),
        x: PLAYER_SELECT_PEN.0 as i16,
        y: PLAYER_SELECT_PEN.1 as i16,
        script: crate::baka_fighter_chrome::BannerScript::Select,
    }
}

// ------------------------------------------------------- the state machine

/// One widget draw on the "NEXT GAME / PAY OUT" sheet: `FUN_801D5ED0(x, y,
/// widget, brightness, 0x1000)` as the choice state issues it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SheetCell {
    /// HUD widget id.
    pub widget: u8,
    /// Screen centre.
    pub x: i32,
    pub y: i32,
    /// Colour scale over 256 (`0x80` = half the descriptor's RGB).
    pub brightness: i32,
    /// What a number drawer patches into the widget's record for this one
    /// draw. `None` draws the record as it stands.
    pub glyph: Option<SheetGlyph>,
    /// The emitter's one-shot flag `DAT_801DBE98`: the draw samples its cell
    /// right to left (`0x801D6178` / `0x801D6194`).
    pub mirror: bool,
}

/// The record fields a number drawer rewrites per digit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SheetGlyph {
    /// The digit's texture column.
    pub u: u8,
    /// The CLUT the run draws through, when the drawer forces one.
    pub clut: Option<u16>,
}

impl SheetCell {
    /// A widget draw off its own record.
    pub const fn at(widget: u8, x: i32, y: i32, brightness: i32) -> Self {
        Self {
            widget,
            x,
            y,
            brightness,
            glyph: None,
            mirror: false,
        }
    }
}

/// The small-digit number field `FUN_801D6A18(x, y, value, level, colour)` as
/// widget cells: `colour` picks the CLUT past [`super::NUMBER_CLUT`].
///
/// REF: FUN_801d6a18
pub fn number_field(
    x: i32,
    y: i32,
    value: i32,
    level: i32,
    colour: u16,
) -> impl Iterator<Item = SheetCell> {
    crate::baka_fighter::right_aligned_number_cells(value)
        .into_iter()
        .map(move |c| SheetCell {
            glyph: Some(SheetGlyph {
                u: c.u,
                clut: Some(super::NUMBER_CLUT + colour),
            }),
            ..SheetCell::at(c.widget, x + i32::from(c.x_offset), y, level)
        })
}

/// The pot numeral on the "NEXT GAME / PAY OUT" sheet, `FUN_801D6F44(0x78,
/// 0xCC, pot, 0x80, 0)` at `0x801D0D28..0x801D0D3C`.
///
/// REF: FUN_801d6f44
pub fn choice_pot_cells(pot: u32) -> impl Iterator<Item = SheetCell> {
    crate::baka_fighter::coin_digit_cells(pot.min(i32::MAX as u32) as i32)
        .into_iter()
        .map(|c| SheetCell {
            glyph: Some(SheetGlyph { u: c.u, clut: None }),
            ..SheetCell::at(
                c.widget,
                CHOICE_POT_PEN.0 + i32::from(c.x_offset),
                CHOICE_POT_PEN.1,
                0x80,
            )
        })
}

/// "PRESS START" cell (widget `0x00`) - the attract card's blinking prompt.
pub const WIDGET_PRESS_START: u8 = 0x00;
/// "PLAYER SELECT" banner (widget `0x0C`).
pub const WIDGET_PLAYER_SELECT: u8 = 0x0C;
/// Where the attract arms draw [`WIDGET_PRESS_START`]
/// (`FUN_801D5ED0(0xA0, 0xCC, 0, level, 0x1000)` at `0x801CF778` /
/// `0x801CF830`).
pub const PRESS_START_PEN: (i32, i32) = (0xA0, 0xCC);
/// Where state `0x0A` parks the [`WIDGET_PLAYER_SELECT`] banner actor: the
/// spawn wrapper `FUN_801D6E04` seats it at the screen centre and the
/// cabinet rewrites `+0x14` / `+0x16` to `(0xA0, 0x20)` (`0x801CFA4C..0x801CFA60`).
pub const PLAYER_SELECT_PEN: (i32, i32) = (0xA0, 0x20);

/// "FIGHT!" card (widget `0x04`), state `0x38`'s flash.
pub const WIDGET_FIGHT: u8 = 0x04;
/// Where state `0x38` draws [`WIDGET_FIGHT`].
pub const FIGHT_PEN: (i32, i32) = (0xA0, 0x78);

/// The "FIGHT!" card at the round-go clock `clock` (`DAT_801DC128` after its
/// step): `clock * 8` held to `0x100` below `0x20`, then
/// `0x100 - (clock - 0x20) * 16` held at zero. State `0x38` draws it twice.
///
/// PORT: FUN_801cf388 (`0x801D0504..0x801D05B8`)
pub fn fight_flash(clock: i32) -> SheetCell {
    let brightness = if clock < 0x20 {
        clock.wrapping_mul(8).min(0x100)
    } else {
        (0x100 - (clock - 0x20).wrapping_mul(16)).max(0)
    };
    SheetCell {
        widget: WIDGET_FIGHT,
        x: FIGHT_PEN.0,
        y: FIGHT_PEN.1,
        brightness,
        glyph: None,
        mirror: false,
    }
}

/// "NEXT GAME" cell (widget `0x2C`).
pub const WIDGET_NEXT_GAME: u8 = 0x2C;
/// "PAY OUT" cell (widget `0x2D`).
pub const WIDGET_PAY_OUT: u8 = 0x2D;
/// "GET COIN" cell (widget `0x2E`).
pub const WIDGET_GET_COIN: u8 = 0x2E;
/// The lit cursor arrow (widget `0x30`).
pub const WIDGET_ARROW_LIT: u8 = 0x30;
/// The unlit cursor arrow (widget `0x31`).
pub const WIDGET_ARROW_DIM: u8 = 0x31;
/// Pen of the pot numeral on the sheet (`FUN_801D6F44(0x78, 0xCC, pot,
/// 0x80, 0)` at `0x801D0D28`).
pub const CHOICE_POT_PEN: (i32, i32) = (0x78, 0xCC);

/// PORT: FUN_801cf388 (`0x801D0C10`..`0x801D0D24`) - the "NEXT GAME / PAY
/// OUT" sheet's widget draws.
///
/// The picked side's label draws at `0xA0`, the other at `0x40`. The two
/// arrows sit at `x = 0x94` and `0xAC` and swap: the lit one (`0x30`) goes on
/// the picked side, blinking between `0x80` and `0xA0` on bit 4 of the blink
/// phase (`andi 0x10` / `sltiu 1` / `sll 5`), the unlit one (`0x31`) at
/// `0x40`. Both cells hold a left arrow, and the one at `0xAC` is drawn mirrored. "GET COIN" sits under them at `(0x70, 0xCC)`; the pot numeral at
/// [`CHOICE_POT_PEN`] is the host's, off the live accumulator. The seats are
/// the NTSC-U disc's; `seats` is this one's (`BakaSeats::sheet`).
pub fn choice_sheet(menu_cursor: i32, blink: i32, seats: [i32; 4]) -> [SheetCell; 5] {
    let [left, right, next_x, pay_x] = seats;
    let lit = 0x80 | (i32::from(blink & 0x10 == 0) << 5);
    let cell = |widget, x, brightness| SheetCell {
        widget,
        x,
        y: 0x20,
        brightness,
        glyph: None,
        // The store `0x801D0C68` / `0x801D0CD0` ahead of the second arrow.
        mirror: x == right,
    };
    let (left_arrow, right_arrow, next, pay) = if menu_cursor & 1 == 0 {
        (
            cell(WIDGET_ARROW_LIT, left, lit),
            cell(WIDGET_ARROW_DIM, right, 0x40),
            0xA0,
            0x40,
        )
    } else {
        (
            cell(WIDGET_ARROW_DIM, left, 0x40),
            cell(WIDGET_ARROW_LIT, right, lit),
            0x40,
            0xA0,
        )
    };
    [
        left_arrow,
        right_arrow,
        cell(WIDGET_NEXT_GAME, next_x, next),
        cell(WIDGET_PAY_OUT, pay_x, pay),
        SheetCell {
            widget: WIDGET_GET_COIN,
            x: 0x70,
            y: 0xCC,
            brightness: 0xA0,
            glyph: None,
            mirror: false,
        },
    ]
}

/// The text a glyph-less host draws for a sheet widget. The cells index the
/// PROT 1203 tally page; a play host without the duel VRAM resident
/// prints the cell's words at its
/// centre instead.
pub fn sheet_label(widget: u8) -> &'static str {
    match widget {
        WIDGET_NEXT_GAME => "NEXT GAME",
        WIDGET_PAY_OUT => "PAY OUT",
        WIDGET_GET_COIN => "GET COIN",
        WIDGET_ARROW_LIT | WIDGET_ARROW_DIM => "<>",
        WIDGET_PRESS_START => "PRESS START",
        WIDGET_PLAYER_SELECT => "PLAYER SELECT",
        WIDGET_FIGHT => "FIGHT!",
        0x15 => "ROUND",
        0x16 => "BONUS",
        0x17 => "COMBO",
        0x18 => "VITAL",
        0x1B | 0x20 => "TOTAL",
        0x1E => "GET",
        0x1F => "COIN",
        0x21 => "SCORE",
        _ => "?",
    }
}

/// The sheet as `(centre x, centre y, brightness, text)` rows for a
/// glyph-less host - the lit arrow points at the picked side.
pub fn choice_sheet_labels(cells: &[SheetCell]) -> Vec<(i32, i32, i32, String)> {
    cells
        .iter()
        // The digits are the host's own strip.
        .filter(|c| c.glyph.is_none())
        .map(|c| {
            let text = match c.widget {
                WIDGET_ARROW_LIT if c.x < 0xA0 => "<".to_string(),
                WIDGET_ARROW_LIT => ">".to_string(),
                WIDGET_ARROW_DIM => "-".to_string(),
                w => sheet_label(w).to_string(),
            };
            (c.x, c.y, c.brightness, text)
        })
        .collect()
}

/// The pot numeral's glyph placements on the sheet: the `0x10` px coin
/// strip (`FUN_801D6F44`) at [`CHOICE_POT_PEN`], as `(x, y, digit)` for
/// `legaia_engine_ui::baka_strips::baka_digit_strip_draws_for`.
pub fn choice_pot_placements(pot: u32) -> Vec<(i32, i32, u8)> {
    crate::baka_fighter::coin_digit_cells(pot.min(i32::MAX as u32) as i32)
        .into_iter()
        .map(|c| {
            (
                CHOICE_POT_PEN.0 + c.x_offset as i32,
                CHOICE_POT_PEN.1,
                c.digit,
            )
        })
        .collect()
}

// ------------------------------------------------------- the pause menu

/// One positioned line of the pause menu, in stage pixels at the pen retail
/// hands `FUN_80036888`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PauseLine {
    /// Dialog-font bytes off the disc, or `>` for the cursor icon.
    pub text: Vec<u8>,
    /// The cursor icon `FUN_8002C488(x, y, 0x4E)`, the pointing hand; its
    /// text is what a host without the menu art shows.
    pub hand: bool,
    pub x: i32,
    pub y: i32,
}

/// The pause menu's frame rect, `FUN_8002C69C(x, y, w, h)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PauseFrame {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Row pens and frame of the three-row menu `0xBF`
/// (`0x801D14D8..0x801D1570`): `li a3,0x7C` with `y = 0x68 / 0x78 / 0x88`,
/// the cursor icon `FUN_8002C488(0x6C, 0x68 + cursor * 0x10, 0x4E)`.
pub const PAUSE_ROW_X: i32 = 0x7C;
pub const PAUSE_ROW_Y0: i32 = 0x68;
pub const PAUSE_ROW_PITCH: i32 = 0x10;
pub const PAUSE_CURSOR_X: i32 = 0x6C;
pub const PAUSE_FRAME: PauseFrame = PauseFrame {
    x: 0x6C,
    y: 0x68,
    w: 0x75,
    h: 0x30,
};
/// The two-row variant `0xBE` (`0x801D1384..0x801D13EC`). Nothing enters it
/// in retail: the duel's edge sets `0xBF`, and `0xBE` has no other writer.
pub const PAUSE_2_ROW_X: i32 = 0x80;
pub const PAUSE_2_CURSOR_X: i32 = 0x70;
pub const PAUSE_2_FRAME: PauseFrame = PauseFrame {
    x: 0x6C,
    y: 0x68,
    w: 0x4E,
    h: 0x20,
};
/// The "How to Play" panel, `FUN_801D6CBC(0x30, 0x20)`: lines from
/// `(x - 0x10, y)` at a `0xD` pitch, closed by a 240x143 frame.
pub const HELP_PEN: (i32, i32) = (0x20, 0x20);
pub const HELP_PITCH: i32 = 0xD;
pub const HELP_FRAME: PauseFrame = PauseFrame {
    x: 0x20,
    y: 0x20,
    w: 0xF0,
    h: 0x8F,
};

/// The lines and frame the pause states draw, or `None` outside them.
///
/// PORT: FUN_801D6CBC, and the draw half of the cabinet arms `0xBE` / `0xBF`
/// (`0x801D131C`, `0x801D145C`)
pub fn pause_panel(
    state: u32,
    cursor: i32,
    text: &legaia_minigame_formats::baka_opponents::BakaPauseText,
) -> Option<(PauseFrame, Vec<PauseLine>)> {
    let row = |t: &[u8], x: i32, i: i32| PauseLine {
        text: t.to_vec(),
        hand: false,
        x,
        y: PAUSE_ROW_Y0 + PAUSE_ROW_PITCH * i,
    };
    let icon = |x: i32| PauseLine {
        text: b">".to_vec(),
        hand: true,
        x,
        y: PAUSE_ROW_Y0 + PAUSE_ROW_PITCH * cursor,
    };
    use super::states::{ST_HOWTO, ST_PAUSE_2, ST_PAUSE_3};
    match state {
        ST_PAUSE_3 => Some((
            PAUSE_FRAME,
            vec![
                row(&text.continue_row, PAUSE_ROW_X, 0),
                row(&text.quit_row, PAUSE_ROW_X, 1),
                row(&text.how_to_row, PAUSE_ROW_X, 2),
                icon(PAUSE_CURSOR_X),
            ],
        )),
        ST_PAUSE_2 => Some((
            PAUSE_2_FRAME,
            vec![
                row(&text.continue_row, PAUSE_2_ROW_X, 0),
                row(&text.title_row, PAUSE_2_ROW_X, 1),
                icon(PAUSE_2_CURSOR_X),
            ],
        )),
        ST_HOWTO => Some((
            HELP_FRAME,
            text.help
                .iter()
                .enumerate()
                .map(|(i, t)| PauseLine {
                    text: t.clone(),
                    hand: false,
                    x: HELP_PEN.0,
                    y: HELP_PEN.1 + HELP_PITCH * i as i32,
                })
                .collect(),
        )),
        _ => None,
    }
}
