//! The gold shop's **screen composition**: the frames of the windows a shop
//! screen shows, the Buy / Sell / Quit picker, the paged buy and sell lists,
//! the party-compare column, and the sprite half of the window painters'
//! cursor / pictogram requests.
//!
//! Retail's shop is a set of menu-overlay descriptor windows, each framed by
//! the caller and filled by its own content renderer (or, for the two
//! renderer-less list windows, by the SCUS kind-4 list kernel
//! `FUN_80032A44`). Which windows are up is the widget scripts' business -
//! a host gets the set from `engine-menus::shop::shop_screen_windows`. This
//! module turns that set plus the live content into draws, so the native
//! `play-window` and the browser play page draw one screen rather than two.
//!
//! Texts come back in **stage** pixels (320x240, the shop text pipeline both
//! hosts scale in one place); sprites come back in **surface** pixels off the
//! shared stage transform, like every other chrome builder in this crate.
//! Without the chrome atlas the frames and sprites are absent and the hand /
//! pictograms fall back to ASCII glyphs, so a disc-less run keeps the layout.
//!
//! The list geometry is the kernel's (`docs/subsystems/field-menu/submenus.md`, "The
//! kind-4 list kernel"): `visible = (content_h - 4) / 0xE` rows, the block
//! vertically centred at `row0 = WY + (content_h - visible * 0xE) / 2 + 5`;
//! the hand at `WX - 6`; the page triangles at `WX + w + 4` / `WX - 0xC`,
//! `WY + h / 2 - 3`, drawn only while the list has the pad; the PAGE header
//! at `WX + W - 0x38`. Shop rows (class `0x3000` / `0xA000`) put the name at
//! `WX + 0x18` and a 5-digit price at `WX + 0x80`; bag rows (the sell list)
//! put the name at `WX + 0xC` and a 3-cell count at `WX + 0x6C`. A parked
//! list (the buy list behind the root picker) draws no hand and keeps every
//! row in its pen, which is why retail's root screen shows the stock white.
//!
//! REF: FUN_80032A44 - the list kernel whose draw half this lays out.
//! REF: FUN_801D4868 - the Buy / Sell / Quit picker (window 42).

use crate::menu::window_painters::{PainterPictogram, PainterSprite};
use crate::{
    EquipStatBlock, PartyCompareMemberView, PartyCompareOutcome, SaveMenuAtlasRects, SpriteDraw,
    TextDraw, text_draws_for,
};

/// A stage-pixel rect `(x, y, w, h)`.
type StageRect = (i32, i32, i32, i32);

/// Window 31 - the Point Card toast.
pub const WIN_SHOP_POINT_CARD: usize = 31;
/// Window 32 - the purse.
pub const WIN_SHOP_PURSE: usize = 32;
/// Window 33 - the vendor-name plate (a kind-2 title tab).
pub const WIN_SHOP_VENDOR: usize = 33;
/// Window 34 - the hovered item's info panel.
pub const WIN_SHOP_ITEM_INFO: usize = 34;
/// Window 38 - the sell list (content id 2, renderer-less).
pub const WIN_SHOP_SELL_LIST: usize = 38;
/// Window 39 - the sell-list detail panel. Its renderer also frames a
/// widget box `0x90 x 0x28` at `(WX, WY + 0x45)`.
pub const WIN_SHOP_SELL_DETAIL: usize = 39;
/// Window 40 - the buy list (content id `0xB`, renderer-less).
pub const WIN_SHOP_BUY_LIST: usize = 40;
/// Window 41 - the party-wide compare column.
pub const WIN_SHOP_PARTY_COMPARE: usize = 41;
/// Window 42 - the Buy / Sell / Quit picker.
pub const WIN_SHOP_PICKER: usize = 42;

/// Row pitch of every list and picker here (`0xE`).
pub const SHOP_LIST_PITCH: i32 = 0x0E;

/// Text tint for a retail ink-staging value (`_DAT_8007B454`).
pub fn shop_ink_color(ink: u8) -> [f32; 4] {
    match ink {
        0 => crate::MENU_TEXT_GREY,
        4 => crate::MENU_TEXT_GREEN,
        5 => crate::MENU_TEXT_TEAL,
        6 => crate::MENU_TEXT_GOLD,
        9 => crate::MENU_TEXT_ORANGE,
        _ => crate::MENU_TEXT_WHITE,
    }
}

/// Which row shape a shop list draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShopListKind {
    /// Window 40: class `0x3000` / `0xA000` rows - name at `+0x18`, 5-digit
    /// price at `+0x80`.
    Buy,
    /// Window 38: bag rows - name at `+0xC`, 3-cell count at `+0x6C`.
    Sell,
}

impl ShopListKind {
    /// The descriptor window the list lives in.
    pub fn window(self) -> usize {
        match self {
            ShopListKind::Buy => WIN_SHOP_BUY_LIST,
            ShopListKind::Sell => WIN_SHOP_SELL_LIST,
        }
    }
}

/// One list row: label, the right-hand number (price or held count) and the
/// retail ink the row stages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShopListRow<'a> {
    pub label: &'a str,
    pub value: u32,
    pub ink: u8,
}

/// A paged shop list as the composition draws it.
#[derive(Debug, Clone, Copy)]
pub struct ShopListView<'a> {
    pub kind: ShopListKind,
    pub rows: &'a [ShopListRow<'a>],
    /// Selected row, absolute (the page is derived from it).
    pub cursor: usize,
    /// The hand draws (kernel mode other than parked): the list has the pad,
    /// or a quantity stepper sits over it.
    pub browsing: bool,
    /// The page triangles draw: the list has the pad (mode 1) and the
    /// kernel's blink gate is open this frame.
    pub arrows: bool,
}

/// The list kernel's blink gate for the page triangles: drawn while
/// `frame & 0x18` is non-zero (`0x80032FC0..0x80032FCC`, the frame word
/// `0x80084570`) - three frames in four of every 32.
pub fn page_arrows_blink_on(frame: u32) -> bool {
    frame & 0x18 != 0
}

/// The Buy / Sell / Quit picker's content.
#[derive(Debug, Clone, Copy)]
pub struct ShopPickerView<'a> {
    /// `(label, ink)` per row.
    pub rows: &'a [(String, u8)],
    /// The hand's row, or `None` while the picker is parked.
    pub cursor: Option<usize>,
}

/// One party member for window 41, as a host projects it from
/// `engine-world-views::shop::party_compare_members`.
#[derive(Debug, Clone, Copy)]
pub struct ShopCompareMember<'a> {
    pub name: &'a str,
    pub already_equipped: bool,
    pub equippable: bool,
    /// The live eight-word menu block (HP, MP, AGL, ATK, UDF, LDF, SPD, INT).
    pub current: [i32; 8],
    /// The trial-equip block; `None` for a non-equipment staged id (current
    /// values, no arrows).
    pub candidate: Option<[i32; 8]>,
}

/// Everything one shop frame shows.
#[derive(Debug, Clone, Copy)]
pub struct ShopScreenView<'a> {
    /// The window set, in draw order (`engine-menus::shop::shop_screen_windows`).
    pub windows: &'a [usize],
    pub picker: Option<ShopPickerView<'a>>,
    pub list: Option<ShopListView<'a>>,
    /// Window 41's members. Drawn only when window 41 is in the set.
    pub party: &'a [ShopCompareMember<'a>],
    /// Window 41's labels, retail's own strings (the host reads them off the
    /// menu overlay - `engine-menus::shop::ShopLabels`).
    pub compare_labels: ShopCompareLabels<'a>,
}

/// Window 41's label strings (`FUN_801D4C28`): the two notes and the
/// ATK / UDF / LDF row labels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ShopCompareLabels<'a> {
    pub equipped: &'a str,
    pub cannot_equip: &'a str,
    pub stats: [&'a str; 3],
}

/// The host-side context: the content-rect resolver, the chrome atlas rects
/// (absent on a disc-less run) and the stage transform.
#[derive(Clone, Copy)]
pub struct ShopScreenCtx<'a> {
    pub font: &'a legaia_font::Font,
    pub rects: crate::pause_menu::MenuRects<'a>,
    pub chrome: Option<&'a SaveMenuAtlasRects>,
    pub origin: (i32, i32),
    pub scale: u32,
    /// The idle bob (stage pixels) the list and picker hands take this
    /// frame: both are mode-`1` calls of `FUN_8002B994` kind `0` while their
    /// window has the pad, so they bob off the kind's shared timer, which the
    /// host steps with the frame's calls ([`shop_list_hand_call`],
    /// [`shop_picker_hand_call`]). `(0, 0)` draws them unmoved.
    pub hand_bob: (i32, i32),
}

/// One shop frame: texts in stage pixels, sprites in surface pixels.
#[derive(Debug, Clone, Default)]
pub struct ShopScreenDraws {
    pub texts: Vec<TextDraw>,
    pub sprites: Vec<SpriteDraw>,
    /// The windows' overlap, left to after the UI layout
    /// ([`apply_shop_slides`]'s `defer`); empty where it was cut already.
    pub stacking: ShopStacking,
}

/// Which window each draw of a shop frame is of and where the windows stand,
/// for [`ShopStacking::place`].
#[derive(Debug, Clone, Default)]
pub struct ShopStacking {
    /// Each text's and each sprite's window, index for index from the head of
    /// its list.
    texts: Vec<Option<usize>>,
    sprites: Vec<Option<usize>>,
    /// Every window's frame where it stands this frame, surface pixels.
    frames: Vec<crate::pause_menu::WindowFrame>,
    /// Every window's home frame, stage `[x, y, w, h]`.
    homes: Vec<(usize, [i32; 4])>,
}

impl ShopScreenDraws {
    /// Cut the texts under a window drawn over the others (the Point Card
    /// toast) at that window's frame, `(x, y, w, h)` in stage pixels: the
    /// hosts put every text over every sprite, so its frame cannot hide them.
    /// Each part of a cut glyph stays with the glyph's window.
    pub fn cut_texts_under(&mut self, frame: (i32, i32, i32, i32)) {
        let owned = !self.stacking.texts.is_empty();
        let owners = std::mem::take(&mut self.stacking.texts);
        for (i, t) in std::mem::take(&mut self.texts).into_iter().enumerate() {
            crate::pause_menu::clip_quad_outside(t, frame, &mut self.texts);
            if owned {
                let owner = owners.get(i).copied().flatten();
                self.stacking.texts.resize(self.texts.len(), owner);
            }
        }
    }
}

impl ShopStacking {
    /// The home frame of each draw's window, texts then sprites, index for
    /// index: what names a draw's window where two of them cross
    /// (`ui_layout::Measure::owners`, `pause_menu::clip_to_stage_by_window`).
    pub fn owner_homes(&self) -> [Vec<Option<[i32; 4]>>; 2] {
        [&self.texts, &self.sprites].map(|ids| {
            ids.iter()
                .map(|id| self.homes.iter().find(|h| Some(h.0) == *id).map(|h| h.1))
                .collect()
        })
    }

    /// Place the shop's lists (surface pixels) by the UI layout's shop rules
    /// and stack the windows where that put them, the lower id on top.
    ///
    /// Two windows of one column cross as a screen changes, one sliding out
    /// and one in, and the layout stretches each slide by its own distance to
    /// the picture's edge: cut where they cross on the stage, a window showed
    /// the cut as a gap beside the other. Returns the further parts of the
    /// letters a window's corner cut, for the host's text list
    /// ([`crate::pause_menu::occlude_placed`]).
    #[must_use]
    pub fn place(
        &self,
        preset: legaia_engine_camera::widescreen::UiLayoutPreset,
        frame: &crate::ui_layout::LayoutFrame,
        sprites: &mut [SpriteDraw],
        texts: &mut [TextDraw],
        windows: &[crate::ui_layout::WindowElement],
    ) -> Vec<TextDraw> {
        use crate::pause_menu::{PlacedList, occlude_placed};
        use crate::ui_layout::{Measure, UiGroup, apply_windows_measured};
        let [text_homes, sprite_homes] = self.owner_homes();
        let (sprites_before, texts_before) = if self.frames.is_empty() {
            Default::default()
        } else {
            (sprites.to_vec(), texts.to_vec())
        };
        apply_windows_measured(
            preset,
            UiGroup::Shop,
            frame,
            &mut [&mut *sprites, &mut *texts],
            Measure {
                owners: &[&sprite_homes, &text_homes],
                ..Default::default()
            },
            windows,
        );
        occlude_placed(
            &mut [
                PlacedList {
                    placed: sprites,
                    before: &sprites_before,
                    at: 0,
                    ids: &self.sprites,
                    sprites: true,
                },
                PlacedList {
                    placed: texts,
                    before: &texts_before,
                    at: 0,
                    ids: &self.texts,
                    sprites: false,
                },
            ],
            &self.frames,
        )
    }
}

/// The 9-slice frame rect of a shop window, or of the widget box window 39
/// frames below itself.
fn frame_rect(ctx: &ShopScreenCtx<'_>, id: usize) -> (i32, i32, i32, i32) {
    ctx.rects.frame_rect(id)
}

/// Content rect of window 39's widget box (`0x90 x 0x28` at `WY + 0x45`).
pub fn sell_detail_box_rect(detail: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    (detail.0, detail.1 + 0x45, 0x90, 0x28)
}

/// The frames of `windows`, in order. Window 33 wears the carved plaque; the
/// sell detail adds its widget box.
pub fn shop_window_frames(ctx: &ShopScreenCtx<'_>, windows: &[usize]) -> Vec<SpriteDraw> {
    let Some(rects) = ctx.chrome else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for &id in windows {
        // A kind-2 descriptor (the vendor plate, the prize counter's
        // "Exchange" tab) is a title tab and wears the carved plaque.
        let tab = ctx
            .rects
            .table()
            .and_then(|t| t.window(id))
            .map(|d| d.kind == 2)
            .unwrap_or(id == WIN_SHOP_VENDOR);
        if tab {
            let (x, y, w, _) = ctx.rects.rect(id);
            out.extend(crate::tab_banner_draws(
                rects,
                (x, y),
                w,
                ctx.origin,
                ctx.scale,
            ));
            continue;
        }
        out.extend(crate::menu_window_chrome_draws_for(
            rects,
            frame_rect(ctx, id),
            ctx.origin,
            ctx.scale,
        ));
        if id == WIN_SHOP_SELL_DETAIL {
            let (x, y, w, h) = sell_detail_box_rect(ctx.rects.rect(id));
            out.extend(crate::menu_window_chrome_draws_for(
                rects,
                (x - 8, y - 8, w + 16, h + 16),
                ctx.origin,
                ctx.scale,
            ));
        }
    }
    out
}

fn stage_sprite(ctx: &ShopScreenCtx<'_>, src: (u32, u32, u32, u32), at: (i32, i32)) -> SpriteDraw {
    let s = ctx.scale.max(1) as i32;
    SpriteDraw {
        dst: (
            ctx.origin.0 + at.0 * s,
            ctx.origin.1 + at.1 * s,
            src.2 * ctx.scale.max(1),
            src.3 * ctx.scale.max(1),
        ),
        src,
        color: [1.0, 1.0, 1.0, 1.0],
    }
}

/// The hand cursor at stage `at`: the atlas sprite as the cursor
/// primitive's 15-texel quad shows it ([`crate::cursor_prim_texel_span`]),
/// or a `>` glyph without the atlas.
fn hand(ctx: &ShopScreenCtx<'_>, at: (i32, i32), out: &mut ShopScreenDraws) {
    match ctx.chrome {
        Some(r) => {
            let at = (at.0 + ctx.hand_bob.0, at.1 + ctx.hand_bob.1);
            let (body, edge) = crate::cursor_prim_texel_span(stage_sprite(ctx, r.cursor, at));
            out.sprites.push(body);
            out.sprites.extend(edge);
        }
        None => out.texts.extend(text_draws_for(
            &ctx.font.layout_ascii(">"),
            (at.0 + 4, at.1),
            crate::MENU_TEXT_GOLD,
        )),
    }
}

/// Resolve the window painters' sprite requests - the hand / pager marks
/// (`FUN_8002B994` kinds 0 / 2 / 3) and the pictograms (`FUN_8002C488`) -
/// to atlas sprites, or to ASCII glyphs without the atlas. An id the atlas
/// carries no cell for falls back to its glyph either way. `page_mark` is the
/// cell of the frame kind `1` shows, for a list that carries one.
pub fn shop_marker_draws(
    ctx: &ShopScreenCtx<'_>,
    marks: &[PainterSprite],
    pictograms: &[PainterPictogram],
    page_mark: Option<(u32, u32, u32, u32)>,
) -> ShopScreenDraws {
    let mut out = ShopScreenDraws::default();
    for m in marks {
        let src = ctx.chrome.and_then(|r| match m.sprite {
            0 => Some(r.cursor),
            1 => page_mark,
            2 => Some(r.pager_left),
            3 => Some(r.pager_right),
            _ => None,
        });
        match src {
            Some(src) => {
                let s = stage_sprite(ctx, src, (m.x, m.y));
                // The primitive's quad shows 15 texels over 16 pixels.
                let (body, edge) = crate::cursor_prim_texel_span(s);
                out.sprites.push(body);
                out.sprites.extend(edge);
            }
            None => out.texts.extend(text_draws_for(
                &ctx.font.layout_ascii(">"),
                (m.x, m.y),
                crate::MENU_TEXT_GOLD,
            )),
        }
    }
    for p in pictograms {
        let src = ctx.chrome.and_then(|r| match p.id {
            crate::COUNTER_PICTOGRAM_GOLD => Some(r.icon_money),
            crate::COUNTER_PICTOGRAM_COINS => Some(r.label_coin),
            _ => None,
        });
        match src {
            Some(src) => out.sprites.push(stage_sprite(ctx, src, (p.x, p.y))),
            None => {
                let glyph = match p.id {
                    crate::COUNTER_PICTOGRAM_GOLD => "G",
                    crate::COUNTER_PICTOGRAM_COINS => "C",
                    _ => "*",
                };
                out.texts.extend(text_draws_for(
                    &ctx.font.layout_ascii(glyph),
                    (p.x, p.y),
                    crate::MENU_TEXT_GOLD,
                ));
            }
        }
    }
    out
}

/// Visible rows of a kind-4 list window of content height `h`.
pub fn list_visible_rows(h: i32) -> usize {
    ((h - 4) / SHOP_LIST_PITCH).max(1) as usize
}

/// The first row's stage y in a kind-4 list window `(WY, h)`.
pub fn list_row0_y(wy: i32, h: i32) -> i32 {
    let visible = list_visible_rows(h) as i32;
    wy + (h - visible * SHOP_LIST_PITCH) / 2 + 5
}

/// Cells of window 39's sell-price field (`WX + 0x64`, five digits).
pub const SELL_DETAIL_PRICE_CELLS: i32 = 5;

/// Digits of `value` right-aligned in a `cells`-wide 8-px field at `pen` -
/// the fixed-cell number primitive (`FUN_80034B78`) every shop price and
/// count goes through.
pub fn shop_digit_field_draws(
    font: &legaia_font::Font,
    value: u32,
    pen: (i32, i32),
    cells: i32,
    color: [f32; 4],
) -> Vec<TextDraw> {
    digit_field(font, value, pen.0, pen.1, cells, color)
}

/// Digits of `value` right-aligned in a `cells`-wide 8-px field at `x`.
fn digit_field(
    font: &legaia_font::Font,
    value: u32,
    x: i32,
    y: i32,
    cells: i32,
    color: [f32; 4],
) -> Vec<TextDraw> {
    crate::menu::decimal_field::decimal_field_draws(
        font,
        i64::from(value),
        (x, y),
        cells,
        false,
        color,
    )
}

/// The kind-4 list kernel's PAGE header over a list window `(WX, WY, W)`:
/// the "PAGE" tag (UI-icon `0x76`) at `(WX + W - 0x38, WY - 2)`, the current
/// page in two 6-px cells at `WX + W - 0x20` (tens left blank under 10), the
/// slash (`0x79`) at `+0xD` and the total at `+0x14`. Drawn from the font's
/// menu sprite cells when attached; otherwise dialog-font stand-ins hold the
/// same columns.
///
/// REF: FUN_80032A44 (`0x80032E18..0x80032F20`)
pub fn page_header_draws(
    font: &legaia_font::Font,
    (wx, wy, w): (i32, i32, i32),
    page: usize,
    pages: usize,
) -> Vec<TextDraw> {
    use legaia_font::sprite_cell_ids as ids;
    let mut out = Vec::new();
    let px = wx + w - 0x20;
    let cell = |out: &mut Vec<TextDraw>, id: u16, at: (i32, i32)| -> bool {
        match font.sprite_cell(id) {
            Some(c) => {
                out.push(TextDraw {
                    dst: (at.0, at.1, c.w, c.h),
                    src: (c.atlas_x, c.atlas_y, c.w, c.h),
                    color: [1.0, 1.0, 1.0, 1.0],
                });
                true
            }
            None => false,
        }
    };
    let hy = wy - 2;
    if cell(&mut out, ids::PAGE_TAG, (wx + w - 0x38, hy)) {
        let num = |out: &mut Vec<TextDraw>, value: usize, x: i32| {
            let tens = value / 10 % 10;
            if tens > 0 {
                cell(out, ids::PAGE_DIGIT + tens as u16, (x, hy));
            }
            cell(out, ids::PAGE_DIGIT + (value % 10) as u16, (x + 6, hy));
        };
        num(&mut out, page, px);
        cell(&mut out, ids::PAGE_SLASH, (px + 0x0D, hy));
        num(&mut out, pages, px + 0x14);
        return out;
    }
    // No sprite cells: the font's "PAGE" is wider than the 24-px tag, so it
    // is right-aligned onto the edge the digits start at.
    let hy = wy - 4;
    let tag = font.layout_ascii("PAGE");
    let hx = (px - 2 - tag.advance_x as i32).min(wx + w - 0x38);
    out.extend(text_draws_for(&tag, (hx, hy), crate::MENU_TEXT_PAGE_TEAL));
    let num = |out: &mut Vec<TextDraw>, value: usize, x: i32| {
        let tens = value / 10 % 10;
        if tens > 0 {
            out.extend(text_draws_for(
                &font.layout_ascii(&tens.to_string()),
                (x, hy),
                crate::MENU_TEXT_GOLD,
            ));
        }
        out.extend(text_draws_for(
            &font.layout_ascii(&(value % 10).to_string()),
            (x + 6, hy),
            crate::MENU_TEXT_GOLD,
        ));
    };
    num(&mut out, page, px);
    num(&mut out, pages, px + 0x14);
    out.extend(text_draws_for(
        &font.layout_ascii("/"),
        (px + 0x0D, hy),
        crate::MENU_TEXT_GOLD,
    ));
    out
}

/// The stage position the list kernel hands the cursor primitive while the
/// list is browsed: `FUN_8002B994(0, mode, WX - 6, s5 + (cursor - top) *
/// 0xE)` at `0x80032F84..0x80032FB4`, `s5` the pen line the kernel then
/// writes the rows on (`sw s5,0x10(sp)` at `0x800335CC`), so the hand opens
/// on its row's own line. `None` with no hand.
pub fn shop_list_hand_call(ctx: &ShopScreenCtx<'_>, list: &ShopListView<'_>) -> Option<(i32, i32)> {
    if !list.browsing || list.rows.is_empty() {
        return None;
    }
    let (wx, wy, _, h) = ctx.rects.rect(list.kind.window());
    let visible = list_visible_rows(h);
    let cursor = list.cursor.min(list.rows.len() - 1);
    let sel = cursor - cursor / visible * visible;
    Some((wx - 6, list_row0_y(wy, h) + sel as i32 * SHOP_LIST_PITCH))
}

/// The picker hand's call, `FUN_8002B994(0, mode, WX, y)` on the row's own
/// pen line (`move a3,s0` at `0x801D490C`); mode `1` unless the cursor word
/// holds bit `0x1000` (`0x801D48F8..0x801D4900`). `None` with no hand.
pub fn shop_picker_hand_call(
    ctx: &ShopScreenCtx<'_>,
    picker: &ShopPickerView<'_>,
) -> Option<(i32, i32)> {
    let (wx, wy, _, _) = ctx.rects.rect(WIN_SHOP_PICKER);
    let i = picker.cursor.filter(|&i| i < picker.rows.len())?;
    Some((wx, wy + i as i32 * SHOP_LIST_PITCH))
}

/// One page of a shop list in its window: PAGE header, rows, and - while
/// browsing - the hand and the page triangles.
pub fn shop_list_draws(ctx: &ShopScreenCtx<'_>, list: &ShopListView<'_>) -> ShopScreenDraws {
    let mut out = ShopScreenDraws::default();
    let (wx, wy, w, h) = ctx.rects.rect(list.kind.window());
    let visible = list_visible_rows(h);
    if list.rows.is_empty() {
        return out;
    }
    let page = list.cursor.min(list.rows.len() - 1) / visible;
    let pages = list.rows.len().div_ceil(visible);
    let top = page * visible;
    let row0 = list_row0_y(wy, h);

    // PAGE header: "PAGE" at `WX + W - 0x38`, the current page right-packed
    // in the two cells at `WX + W - 0x20`, the slash `+0xD`, the total at
    // `+0x14`. Retail draws these from small-cap UI-icon cells (ICO `0x76`,
    // `0x79`, `0x7A + digit`); the font glyphs hold their columns.
    out.texts
        .extend(page_header_draws(ctx.font, (wx, wy, w), page + 1, pages));

    for (i, row) in list.rows.iter().skip(top).take(visible).enumerate() {
        let y = row0 + i as i32 * SHOP_LIST_PITCH;
        let color = shop_ink_color(row.ink);
        let (name_x, value_x, cells) = match list.kind {
            ShopListKind::Buy => (wx + 0x18, wx + 0x80, 5),
            ShopListKind::Sell => (wx + 0x0C, wx + 0x6C, 3),
        };
        out.texts.extend(text_draws_for(
            &ctx.font.layout_ascii(row.label),
            (name_x, y),
            color,
        ));
        out.texts
            .extend(digit_field(ctx.font, row.value, value_x, y, cells, color));
    }

    if let Some(at) = shop_list_hand_call(ctx, list) {
        hand(ctx, at, &mut out);
    }
    // The page triangles: only while the list has the pad, and blink-gated
    // by the kernel on the frame word (`0x80084570 & 0x18`, drawn while
    // non-zero) - the host folds both into `arrows`.
    if list.arrows {
        let ay = wy + h / 2 - 3;
        let mut tri =
            |id: u16, at: (i32, i32), fallback: fn(&SaveMenuAtlasRects) -> (u32, u32, u32, u32)| {
                if let Some(c) = ctx.font.sprite_cell(id) {
                    out.texts.push(TextDraw {
                        dst: (at.0, at.1, c.w, c.h),
                        src: (c.atlas_x, c.atlas_y, c.w, c.h),
                        color: [1.0, 1.0, 1.0, 1.0],
                    });
                } else if let Some(r) = ctx.chrome {
                    // The atlas pager cells are 16x16 with the triangle
                    // centred, so the cell sits 4 px left of / above the
                    // kernel's 8x8 spot.
                    out.sprites
                        .push(stage_sprite(ctx, fallback(r), (at.0 - 4, at.1 - 4)));
                }
            };
        if page + 1 < pages {
            tri(
                legaia_font::sprite_cell_ids::PAGE_NEXT,
                (wx + w + 4, ay),
                |r| r.pager_right,
            );
        }
        if page > 0 {
            tri(
                legaia_font::sprite_cell_ids::PAGE_PREV,
                (wx - 0x0C, ay),
                |r| r.pager_left,
            );
        }
    }
    out
}

/// Window 42 - the Buy / Sell / Quit picker: rows at `WX + 0x14`, the hand
/// at the window origin column.
///
/// PORT: FUN_801D4868 (row pens; the ink comes from the host's
/// `shop_root_command_rows`)
pub fn shop_picker_draws(ctx: &ShopScreenCtx<'_>, picker: &ShopPickerView<'_>) -> ShopScreenDraws {
    let mut out = ShopScreenDraws::default();
    let (wx, wy, _, _) = ctx.rects.rect(WIN_SHOP_PICKER);
    for (i, (label, ink)) in picker.rows.iter().enumerate() {
        let y = wy + i as i32 * SHOP_LIST_PITCH;
        out.texts.extend(text_draws_for(
            &ctx.font.layout_ascii(label),
            (wx + 0x14, y),
            shop_ink_color(*ink),
        ));
        if picker.cursor == Some(i) {
            // [`shop_picker_hand_call`]: the row's own pen line.
            hand(ctx, (wx, y), &mut out);
        }
    }
    out
}

/// Window 41's members as the party-compare painter takes them.
pub fn shop_party_compare_views<'a>(
    members: &[ShopCompareMember<'a>],
    labels: ShopCompareLabels<'a>,
) -> Vec<PartyCompareMemberView<'a>> {
    members
        .iter()
        .map(|m| {
            let current = EquipStatBlock::from_words(&m.current);
            PartyCompareMemberView {
                name: m.name,
                outcome: if m.already_equipped {
                    PartyCompareOutcome::Equipped(labels.equipped)
                } else if !m.equippable {
                    PartyCompareOutcome::CannotEquip(labels.cannot_equip)
                } else {
                    PartyCompareOutcome::Stats {
                        current,
                        candidate: m.candidate.map(|w| EquipStatBlock::from_words(&w)),
                        labels: labels.stats,
                    }
                },
            }
        })
        .collect()
}

/// The whole composition for one frame: frames, picker, list and window 41.
/// The per-window painters the hosts already call (vendor name, purse, item
/// info, the quantity steppers, the sell detail, the toast) add their text
/// on top; [`shop_marker_draws`] resolves their sprite requests.
pub fn shop_screen_draws(ctx: &ShopScreenCtx<'_>, view: &ShopScreenView<'_>) -> ShopScreenDraws {
    let mut out = ShopScreenDraws::default();
    for (_, g) in shop_screen_groups(ctx, view) {
        out.texts.extend(g.texts);
        out.sprites.extend(g.sprites);
    }
    out
}

/// [`shop_screen_draws`] window by window: each window's frame, then the
/// picker (42), the list (40 / 38) and the party column (41), each tagged
/// with the window that draws it, so [`apply_shop_slides`] moves and stacks
/// every draw with its own window even where two windows' home rects
/// overlap (41's covers the picker's).
pub fn shop_screen_groups(
    ctx: &ShopScreenCtx<'_>,
    view: &ShopScreenView<'_>,
) -> Vec<(Option<usize>, ShopScreenDraws)> {
    let has = |id: usize| view.windows.contains(&id);
    let mut out: Vec<(Option<usize>, ShopScreenDraws)> = view
        .windows
        .iter()
        .map(|&id| {
            (
                Some(id),
                ShopScreenDraws {
                    texts: Vec::new(),
                    sprites: shop_window_frames(ctx, &[id]),
                    ..Default::default()
                },
            )
        })
        .collect();
    // The picker draws its rows while it is on the list, sliding out
    // included; window 41 sliding in over it covers them (lower id on top,
    // [`apply_shop_slides`]).
    if let Some(p) = view.picker.as_ref().filter(|_| has(WIN_SHOP_PICKER)) {
        out.push((Some(WIN_SHOP_PICKER), shop_picker_draws(ctx, p)));
    }
    if let Some(l) = view.list.as_ref().filter(|l| has(l.kind.window())) {
        out.push((Some(l.kind.window()), shop_list_draws(ctx, l)));
    }
    if has(WIN_SHOP_PARTY_COMPARE) && !view.party.is_empty() {
        let (x, y, _, _) = ctx.rects.rect(WIN_SHOP_PARTY_COMPARE);
        let views = shop_party_compare_views(view.party, view.compare_labels);
        let fields = crate::party_compare_panel_fields(&views, (x, y));
        out.push((
            Some(WIN_SHOP_PARTY_COMPARE),
            ShopScreenDraws {
                texts: crate::compare_panel_draws_for(ctx.font, &fields),
                sprites: Vec::new(),
                ..Default::default()
            },
        ));
    }
    out
}

/// The casino prize counter's screen - the gold shop's sibling on the same
/// window stack: the frames of windows 43 ("Exchange" plaque), 44 (the prize
/// list), 45 (the coin counter) and, while the purchase confirm is up, 46,
/// each with the texts and sprite requests
/// `prize_exchange::prize_exchange_draws_for` gave it, moved by `slides`
/// ([`apply_shop_slides`]). Retail (the `casino_prize_shop` library state)
/// draws it framed on black, like the shop.
pub fn prize_screen_draws(
    ctx: &ShopScreenCtx<'_>,
    windows: Vec<crate::prize_exchange::PrizeWindow>,
    slides: &[(usize, (i32, i32))],
) -> ShopScreenDraws {
    let groups = windows
        .into_iter()
        .filter(|w| slides.iter().any(|(id, _)| *id == w.id))
        .map(|w| {
            let pics: Vec<PainterPictogram> = w.pictogram.into_iter().collect();
            let mut g = ShopScreenDraws {
                texts: w.texts,
                sprites: shop_window_frames(ctx, &[w.id]),
                ..Default::default()
            };
            let m = shop_marker_draws(ctx, &w.marks, &pics, None);
            g.texts.extend(m.texts);
            g.sprites.extend(m.sprites);
            (Some(w.id), g)
        })
        .collect();
    apply_shop_slides(ctx, slides, groups, false)
}

/// Move every draw of a composed shop frame with the window it belongs to,
/// and stack the windows as retail does.
///
/// The composition and the per-window painters lay everything out at the
/// windows' home rects. A group tagged with its window ([`shop_screen_groups`])
/// rides that window; an untagged draw is given to the last window in
/// `slides` whose home frame holds its origin (window 39's widget box counting
/// as 39), or stays put in none. Each is shifted by its window's offset from
/// home (`(window id, (dx, dy))`, stage pixels: where the window walker has it
/// this frame, `legaia_engine_menus::shop::shop_window_origin`). Texts are
/// stage pixels, sprites surface pixels.
///
/// Where two windows cross, the lower id is on top: the window list is
/// sorted by id (`FUN_80032434`) and every window's primitives are linked
/// into one ordering-table slot, which draws the last linked first
/// (`docs/subsystems/field-menu/windows.md`, "Overlap order").
/// The hosts draw every text after every sprite, so each draw keeps only
/// what no lower window's frame, where it stands this frame, covers: the
/// party column (41) sliding in covers the picker (42) sliding out. With
/// `defer` every draw stays whole and the overlap is left to
/// [`ShopStacking::place`], which makes it where the UI layout puts the
/// windows.
pub fn apply_shop_slides(
    ctx: &ShopScreenCtx<'_>,
    slides: &[(usize, (i32, i32))],
    groups: Vec<(Option<usize>, ShopScreenDraws)>,
    defer: bool,
) -> ShopScreenDraws {
    // (window, home frame rect, slide offset) per window region, in draw
    // order.
    let mut regions: Vec<(usize, StageRect, (i32, i32))> = Vec::new();
    for &(id, off) in slides {
        regions.push((id, ctx.rects.frame_rect(id), off));
        if id == WIN_SHOP_SELL_DETAIL {
            let (x, y, w, h) = sell_detail_box_rect(ctx.rects.rect(id));
            regions.push((id, (x - 8, y - 8, w + 16, h + 16), off));
        }
    }
    let inside = |(rx, ry, rw, rh): StageRect, x: i32, y: i32| {
        x >= rx && x < rx + rw && y >= ry && y < ry + rh
    };
    let owner_at = |x: i32, y: i32| -> Option<usize> {
        regions
            .iter()
            .rev()
            .find(|(_, r, _)| inside(*r, x, y))
            .map(|(id, _, _)| *id)
    };
    let offset_of = |id: usize| -> (i32, i32) {
        slides
            .iter()
            .find(|(w, _)| *w == id)
            .map_or((0, 0), |(_, o)| *o)
    };
    let s = ctx.scale.max(1) as i32;
    // Each window region where it stands this frame, stage pixels.
    let now: Vec<(usize, StageRect)> = regions
        .iter()
        .map(|&(id, (x, y, w, h), (dx, dy))| (id, (x + dx, y + dy, w, h)))
        .collect();
    let covers = |owner: usize| -> Vec<StageRect> {
        now.iter()
            .filter(|(v, _)| *v < owner)
            .map(|(_, r)| *r)
            .collect()
    };
    let clip = |d: TextDraw, frames: &[StageRect], out: &mut Vec<TextDraw>| {
        let mut parts = vec![d];
        for &f in frames {
            let mut kept = Vec::with_capacity(parts.len());
            for p in parts {
                crate::pause_menu::clip_quad_outside(p, f, &mut kept);
            }
            parts = kept;
        }
        out.extend(parts);
    };
    let mut out = ShopScreenDraws::default();
    if defer {
        let surface =
            |(x, y, w, h): StageRect| (ctx.origin.0 + x * s, ctx.origin.1 + y * s, w * s, h * s);
        out.stacking.frames = now.iter().map(|&(id, r)| (id, surface(r))).collect();
        out.stacking.homes = slides
            .iter()
            .map(|&(id, _)| {
                let (x, y, w, h) = ctx.rects.frame_rect(id);
                (id, [x, y, w, h])
            })
            .collect();
    }
    for (tag, g) in groups {
        for mut t in g.texts {
            let owner = tag.or_else(|| owner_at(t.dst.0, t.dst.1));
            if defer {
                let (dx, dy) = owner.map_or((0, 0), offset_of);
                t.dst.0 += dx;
                t.dst.1 += dy;
                out.texts.push(t);
                out.stacking.texts.push(owner);
                continue;
            }
            let Some(owner) = owner else {
                out.texts.push(t);
                continue;
            };
            let (dx, dy) = offset_of(owner);
            t.dst.0 += dx;
            t.dst.1 += dy;
            clip(t, &covers(owner), &mut out.texts);
        }
        for mut sp in g.sprites {
            let owner = tag.or_else(|| {
                owner_at(
                    (sp.dst.0 - ctx.origin.0).div_euclid(s),
                    (sp.dst.1 - ctx.origin.1).div_euclid(s),
                )
            });
            if defer {
                let (dx, dy) = owner.map_or((0, 0), offset_of);
                sp.dst.0 += dx * s;
                sp.dst.1 += dy * s;
                out.sprites.push(sp);
                out.stacking.sprites.push(owner);
                continue;
            }
            let Some(owner) = owner else {
                out.sprites.push(sp);
                continue;
            };
            let (dx, dy) = offset_of(owner);
            sp.dst.0 += dx * s;
            sp.dst.1 += dy * s;
            let frames: Vec<StageRect> = covers(owner)
                .into_iter()
                .map(|(x, y, w, h)| (ctx.origin.0 + x * s, ctx.origin.1 + y * s, w * s, h * s))
                .collect();
            clip(sp, &frames, &mut out.sprites);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two windows on one rect (the fallback rect, as 41's home covers the
    /// picker's): each tagged draw rides its own window, and the lower id
    /// covers the higher one where they cross.
    #[test]
    fn slides_move_tagged_draws_with_their_window_lower_id_on_top() {
        let font = legaia_font::synthetic_for_tests();
        let ctx = ShopScreenCtx {
            hand_bob: (0, 0),
            font: &font,
            rects: crate::pause_menu::MenuRects::new(None),
            chrome: None,
            origin: (0, 0),
            scale: 1,
        };
        let q = |x, y| TextDraw {
            dst: (x, y, 8, 8),
            src: (0, 0, 8, 8),
            color: [1.0; 4],
        };
        let group = |id, t| {
            (
                Some(id),
                ShopScreenDraws {
                    texts: vec![t],
                    sprites: Vec::new(),
                    ..Default::default()
                },
            )
        };
        // 42 has slid 100 px left of its home (frame `x 10..310`); 41 is
        // 400 px out (frame `x -390..-90`): 42's draw clears it. Then 41
        // comes in to 150 px out and crosses 42's draw.
        let groups = || {
            vec![
                group(WIN_SHOP_PICKER, q(30, 30)),
                group(WIN_SHOP_PARTY_COMPARE, q(40, 40)),
            ]
        };
        let out = apply_shop_slides(&ctx, &[(42, (-100, 0)), (41, (-400, 0))], groups(), false);
        let at: Vec<_> = out.texts.iter().map(|t| (t.dst.0, t.dst.1)).collect();
        assert_eq!(at, vec![(-70, 30), (-360, 40)]);
        let out = apply_shop_slides(&ctx, &[(42, (-100, 0)), (41, (-150, 0))], groups(), false);
        let at: Vec<_> = out.texts.iter().map(|t| (t.dst.0, t.dst.1)).collect();
        assert_eq!(at, vec![(-110, 40)], "41's frame covers 42's draw");
    }

    #[test]
    fn kernel_page_geometry_matches_the_two_shop_lists() {
        // Window 40 (h 104) pages 7 rows from WY + 8; window 38 (h 158)
        // pages 11 rows from WY + 7 - the 7 / 11 the retail capture shows.
        assert_eq!(list_visible_rows(104), 7);
        assert_eq!(list_row0_y(46, 104), 54);
        assert_eq!(list_visible_rows(158), 11);
        assert_eq!(list_row0_y(46, 158), 53);
        // The pause item list (h 182) lands on its pinned `WY + 0xC`.
        assert_eq!(list_row0_y(22, 182), 22 + 0x0C);
    }

    #[test]
    fn ink_staging_maps_to_the_menu_pens() {
        assert_eq!(shop_ink_color(7), crate::MENU_TEXT_WHITE);
        assert_eq!(shop_ink_color(0), crate::MENU_TEXT_GREY);
        assert_eq!(shop_ink_color(5), crate::MENU_TEXT_TEAL);
    }

    /// A toast's frame cuts a glyph into parts and drops what it covers; the
    /// parts and the glyphs after them keep their windows.
    #[test]
    fn a_cut_text_keeps_every_glyph_with_its_window() {
        let glyph = |x: i32| TextDraw {
            dst: (x, 0, 8, 8),
            src: (0, 0, 8, 8),
            color: [1.0; 4],
        };
        let mut d = ShopScreenDraws {
            texts: vec![glyph(0), glyph(8), glyph(20)],
            ..Default::default()
        };
        d.stacking.texts = vec![Some(1), Some(2), Some(3)];
        // Splits the first above and below, covers the second whole.
        d.cut_texts_under((0, 2, 16, 4));
        d.cut_texts_under((8, 0, 8, 8));
        assert_eq!(
            d.texts.iter().map(|t| t.dst).collect::<Vec<_>>(),
            [(0, 0, 8, 2), (0, 6, 8, 2), (20, 0, 8, 8)]
        );
        assert_eq!(d.stacking.texts, [Some(1), Some(1), Some(3)]);
    }
}
