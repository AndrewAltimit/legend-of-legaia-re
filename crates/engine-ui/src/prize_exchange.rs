//! Casino **prize-exchange** screen composition (menu-overlay sub-screen
//! `0x20`, `FUN_801DC1CC`) - the draw list both hosts blit while a
//! `PrizeExchangeSession` owns the pad.
//!
//! Retail's screen is four descriptor windows, each already ported:
//!
//! | Id | Renderer | Painter |
//! |---|---|---|
//! | 43 (`0x2B`) | `FUN_801DCFE4` | the "Exchange" title tab ([`title_tab_draws_for`]) |
//! | 44 (`0x2C`) | `FUN_801D5DE0` | the prize list - rows fed by the session (this module) |
//! | 45 (`0x2D`) | `FUN_801DD028` | the coin-bank counter ([`counter_panel_draws_for`]) |
//! | 46 (`0x2E`) | `FUN_801D603C` | the Yes/No confirm ([`choice_panel_draws_for`]) |
//!
//! Window 44's ink rule is retail's list rule, resolved by the host through
//! [`prize_row_ink`] (the port of `FUN_801D5DE0`'s ink arm) and carried on
//! [`PrizeRow::ink`]: a stack at the
//! 99 cap greys, a non-zero record marker re-inks to the accent pen, and a
//! coin bank short of the price greys again - last rule wins. The confirm panel (46) draws
//! only while the session is in its Yes/No phase, cursor seeded to No -
//! retail's `DAT_801E46D0 = 1` convention.
//!
//! The composition takes the disc window table so every rect comes off the
//! descriptor records (`legaia_game_tables::menu_windows`), same as the shop
//! windows - with painter-authority dispatch: an id whose renderer moved
//! draws nothing rather than mis-drawing.
//!
//! REF: FUN_801DC1CC, FUN_801D5DE0, FUN_801DCFE4, FUN_801DD028, FUN_801D603C

use crate::menu::window_dispatch::{
    COUNTER_PICTOGRAM_COINS, CounterSource, MenuWindowPainter, painter_at, painter_rect,
};
use crate::menu::window_painters::digits_draws;
use crate::menu::window_painters::{
    ChoiceFlags, PAINTER_ROW_PITCH, PainterPictogram, PainterSprite, choice_panel_draws_for,
    counter_panel_draws_for, title_tab_draws_for,
};
use crate::{MENU_TEXT_WHITE, TextDraw, text_draws_for};
use legaia_game_tables::menu_windows::MenuWindowTable;

/// Window ids of the exchange screen's four descriptor records.
pub const WIN_EXCHANGE_TAB: usize = 43;
pub const WIN_PRIZE_LIST: usize = 44;
pub const WIN_COIN_COUNTER: usize = 45;
pub const WIN_CONFIRM: usize = 46;

/// Row ink `0`: the grey pen `FUN_801D5DE0` stages for a row the redeem gate
/// refuses (short on coins, or a stack at the 99 cap).
pub const PRIZE_INK_GREY: u8 = 0;
/// Row ink `6`: the accent pen a non-zero record marker selects - drawn in
/// [`crate::MENU_TEXT_GOLD`], the CLUT row staging id 6 decodes to.
pub const PRIZE_INK_MARKED: u8 = 6;

/// Row ink `7`: the normal pen, the arm's starting verdict.
pub const PRIZE_INK_NORMAL: u8 = 7;
/// The held-count cap the ink arm greys at (a full stack of 99).
pub const PRIZE_HELD_CAP: i16 = 99;

/// Last-rule-wins row ink for one prize-list row.
///
/// **`FUN_801D5DE0` is the casino prize list's row renderer, not the shop's.**
/// Read off its disassembly (`ghidra/scripts/funcs/overlay_menu_801d5de0.txt`),
/// it indexes the casino prize table `0x801E4518` at `base + block*0x60 +
/// row*8` with the block byte from the entry-context pointer `_DAT_8007B450[1]`,
/// and its affordability compare is against `_DAT_800845A4`, the **coin bank**.
/// The party gold purse `_DAT_8008459C` appears nowhere in its 151 instructions.
/// The `overlay_shop_save_801d5de0.txt` dump filename names the *image* the
/// routine was dumped from - that overlay carries menu and casino code too -
/// and is not evidence about what it does.
///
/// Wired: both hosts' prize-exchange draw (`legaia_engine_screens::prize`)
/// resolves each window-44 row's [`PrizeRow::ink`] through it over the coin
/// bank and the prize record's `+2` marker. The gold shop's buy list has its
/// own kernel, `legaia_engine_menus::shop::shop_buy_row_ink` (the list
/// kernel's class arm inks the hoisted band `5`, which this arm has no test
/// for).
///
/// `held` is the held count of the row's item (retail's bag scan
/// `FUN_80042F4C`), `marker` the record's `+2` halfword, `coins` the currency
/// the caller gates on, and `price` the record's `+4` word.
///
/// The three tests are applied in a fixed order and each **overwrites** the
/// previous verdict, so the precedence is not the "first rule wins" reading
/// the bullet list of colours suggests: a full stack greys, a non-zero marker
/// then re-inks it to `6` *even though the stack is full*, and an
/// unaffordable price finally greys it again regardless of the marker.
///
/// PORT: FUN_801d5de0 (prize/stock row ink selection, `0x801D5EA0..0x801D5F6C`)
/// REF: FUN_80042f4c (the held-count bag scan whose result `held` carries)
/// REF: FUN_80030628 (the shop's own list builder, case `0x0B`)
pub fn prize_row_ink(held: i16, marker: i16, coins: i32, price: i32) -> u8 {
    let mut ink = PRIZE_INK_NORMAL;
    if held >= PRIZE_HELD_CAP {
        ink = PRIZE_INK_GREY;
    }
    if marker != 0 {
        ink = PRIZE_INK_MARKED;
    }
    if coins < price {
        ink = PRIZE_INK_GREY;
    }
    ink
}

/// Grey ink for a row the redeem gate would refuse.
pub const PRIZE_TEXT_GREY: [f32; 4] = [0.45, 0.45, 0.45, 1.0];

/// One visible prize row, projected by the host from its session +
/// item-name table.
#[derive(Debug, Clone)]
pub struct PrizeRow {
    /// Item name (resolved through the SCUS item-name table).
    pub name: String,
    /// Price in casino coins.
    pub price: u32,
    /// Party's held count of the item (the 99-cap ink input).
    pub held: u8,
    /// Retail row ink: `FUN_801D5DE0`'s last-rule-wins selection, which the
    /// host resolves with [`prize_row_ink`]
    /// (held cap, the record's `+2` marker, the coin bank against the price).
    /// `0` greys the row, `6` is the marker's accent pen, anything else the
    /// normal pen.
    pub ink: u8,
}

/// The screen's full view state.
#[derive(Debug, Clone)]
pub struct PrizeExchangeView {
    pub rows: Vec<PrizeRow>,
    /// Browse cursor row index.
    pub cursor: usize,
    /// Live coin bank.
    pub coins: u32,
    /// The list owns the pad, so its hand draws.
    pub browsing: bool,
    /// `Some(row)` while the Yes/No window is on screen, its slide out
    /// included (`0` = Yes, `1` = No).
    pub confirm_cursor: Option<u8>,
}

/// Window 44's name pen past its rect (`FUN_801D5DE0`, `addiu s3,v1,0x14`).
const PRIZE_NAME_INSET: i32 = 0x14;
/// Window 44's price field past its rect (`s3 + 0x5C`).
const PRIZE_PRICE_INSET: i32 = 0x70;
/// Window 44's price field width in number cells (`li a1,0x6`).
const PRIZE_PRICE_CELLS: i32 = 6;

/// One window of the exchange screen at its home: its id, its texts, its
/// hand and its pictogram.
#[derive(Debug, Clone)]
pub struct PrizeWindow {
    pub id: usize,
    pub texts: Vec<TextDraw>,
    pub marks: Vec<PainterSprite>,
    pub pictogram: Option<PainterPictogram>,
}

/// Compose the exchange screen's windows off the disc window table.
pub fn prize_exchange_draws_for(
    font: &legaia_font::Font,
    table: &MenuWindowTable,
    view: &PrizeExchangeView,
) -> Vec<PrizeWindow> {
    let mut out = Vec::new();
    let window = |id, texts, marks, pictogram| PrizeWindow {
        id,
        texts,
        marks,
        pictogram,
    };

    // 43: the "Exchange" tab (`RENDERER_TAB_EXCHANGE` shares the TitleTab
    // painter family).
    if let Some((d, _)) = painter_at(table, WIN_EXCHANGE_TAB, MenuWindowPainter::TitleTab) {
        let label = table
            .labels
            .get(legaia_game_tables::menu_pool::MenuLabel::Exchange)
            .unwrap_or("Exchange");
        let texts = title_tab_draws_for(font, painter_rect(d), label);
        out.push(window(WIN_EXCHANGE_TAB, texts, Vec::new(), None));
    }

    // 45: the coin-bank counter.
    if let Some((d, _)) = painter_at(
        table,
        WIN_COIN_COUNTER,
        MenuWindowPainter::Counter {
            pictogram: COUNTER_PICTOGRAM_COINS,
            source: CounterSource::CasinoCoins,
        },
    ) {
        let (digits, pict) = counter_panel_draws_for(
            font,
            painter_rect(d),
            COUNTER_PICTOGRAM_COINS,
            u64::from(view.coins),
        );
        out.push(window(WIN_COIN_COUNTER, digits, Vec::new(), Some(pict)));
    }

    // 44: the prize list. The descriptor names `FUN_801D5DE0`, which has no
    // painter variant (its content is the session's row walk), so the rect
    // comes straight off the record.
    if let Some(d) = table.window(WIN_PRIZE_LIST) {
        let rect = painter_rect(d);
        let mut text = Vec::new();
        let mut sprites = Vec::new();
        for (i, row) in view.rows.iter().enumerate() {
            let y = rect.y + (i as i32) * PAINTER_ROW_PITCH;
            let ink = match row.ink {
                // PSX mode draws the font CLUT's own entry.
                PRIZE_INK_GREY if legaia_render_kernels::ui_tint::fill_rows() => {
                    crate::MENU_TEXT_GREY
                }
                PRIZE_INK_GREY => PRIZE_TEXT_GREY,
                PRIZE_INK_MARKED => crate::MENU_TEXT_GOLD,
                _ => MENU_TEXT_WHITE,
            };
            // `FUN_801D5DE0`: the hand `FUN_8002B994` at the rect's pen, the
            // name at `+0x14` (`0x801D5E24`), the price in a six-cell number
            // field at `+0x70` (`addiu a2,s3,0x5c`, `li a1,0x6`, `0x801D5FC0`).
            if view.browsing
                && let Some(variant) = ChoiceFlags(view.cursor as u32).marker_variant(i as u32)
            {
                sprites.push(PainterSprite {
                    sprite: 0,
                    variant,
                    x: rect.x,
                    y,
                });
            }
            text.extend(text_draws_for(
                &font.layout_ascii(&row.name),
                (rect.x + PRIZE_NAME_INSET, y),
                ink,
            ));
            text.extend(digits_draws(
                font,
                u64::from(row.price),
                rect.x + PRIZE_PRICE_INSET,
                y,
                PRIZE_PRICE_CELLS,
                ink,
            ));
        }
        if view.rows.is_empty() {
            text.extend(text_draws_for(
                &font.layout_ascii("No prizes remain."),
                (rect.x + PRIZE_NAME_INSET, rect.y),
                MENU_TEXT_WHITE,
            ));
        }
        out.push(window(WIN_PRIZE_LIST, text, sprites, None));
    }

    // 46: the Yes/No confirm.
    if let Some(confirm) = view.confirm_cursor
        && let Some((d, _)) = painter_at(table, WIN_CONFIRM, MenuWindowPainter::ChoicePanel)
    {
        use crate::menu::window_painters::pool_label;
        use legaia_game_tables::menu_pool::MenuLabel;
        let label = |l, fallback| pool_label(Some(&table.labels), l, fallback);
        let (t, s) = choice_panel_draws_for(
            font,
            painter_rect(d),
            label(MenuLabel::IsThisOk, "Is this OK?"),
            [label(MenuLabel::Yes, "Yes"), label(MenuLabel::No, "No")],
            ChoiceFlags(u32::from(confirm)),
        );
        out.push(window(WIN_CONFIRM, t, s, None));
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prize_row_ink_precedence_is_last_rule_wins() {
        // Plain affordable row.
        assert_eq!(prize_row_ink(0, 0, 1000, 100), PRIZE_INK_NORMAL);
        // Full stack greys.
        assert_eq!(prize_row_ink(99, 0, 1000, 100), PRIZE_INK_GREY);
        // ...but a non-zero marker re-inks it even at a full stack.
        assert_eq!(prize_row_ink(99, 1, 1000, 100), PRIZE_INK_MARKED);
        // ...and an unaffordable price greys it again, marker or not.
        assert_eq!(prize_row_ink(0, 1, 50, 100), PRIZE_INK_GREY);
        assert_eq!(prize_row_ink(0, 0, 50, 100), PRIZE_INK_GREY);
        // Exactly affordable is affordable (`coins < price` is strict).
        assert_eq!(prize_row_ink(0, 0, 100, 100), PRIZE_INK_NORMAL);
        // 98 held is still under the cap.
        assert_eq!(prize_row_ink(98, 0, 1000, 100), PRIZE_INK_NORMAL);
    }
}
