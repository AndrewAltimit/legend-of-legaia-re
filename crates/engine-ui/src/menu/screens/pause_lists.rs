//! Pause-menu **Items** and **Magic** screen draw builders - the retail
//! multi-window layouts.
//!
//! Retail composes each screen from descriptor-table windows
//! (`legaia_game_tables::menu_windows`; live sets read from the pause-menu window
//! linked list of the `sol_to_karisto_worldmap` PCSX-Redux captures, driven
//! to each screen by scripted pad walk -
//! `scripts/pcsx-redux/autorun_menu_screen_dump.lua`):
//!
//! - **Items** (draw order): "Items" title tab (id 0, `FUN_801DCA0C`), the
//!   Use / Throw Out / Arrange command window (id 13, `FUN_801D0D18`), the
//!   renderer-less item-list page (id 15) and the item info window (id 17,
//!   `FUN_801DCB60` -> the shared item-info panel `FUN_801D0F1C`). The
//!   id-17 renderer also emits a second framed widget box below itself
//!   (`FUN_8002C69C(WX, WY+0x38, 0x90, 0x28)`) that holds the accessory
//!   passive lines / Point Card points.
//! - **Magic** (draw order): "Magic" title tab (id 1, `FUN_801DCA50`), the
//!   renderer-less spell-list page (id 18), the caster window (id 19,
//!   `FUN_801D2C98`) and the spell info window (id 20, `FUN_801D2E74`).
//!
//! Frames come from the caller (`menu_window_chrome_draws_for`); this module
//! builds the window *content* in 320x240 stage pixels off each window's
//! content-origin pen. Command / caster / info offsets are byte-pinned from
//! the menu-overlay decompiles; the list pages (both windows renderer-less
//! in the descriptor table) are drawn in retail by the SCUS kind-4 list
//! kernel `FUN_80032A44` - rows, PAGE header (the "PAGE" tag is UI-icon
//! sprite `0x76`, digits `0x7A..0x83`, slash `0x79`) and the blink-gated
//! page triangles (ICO `0x27`/`0x28`). This module keeps the
//! capture-pinned pen positions; the kernel's navigation half is ported at
//! `engine-menus::pause_screens::list_kernel_navigate`. See
//! `docs/subsystems/field-menu.md` for the traced kernel.

use super::{MENU_TEXT_GOLD, MENU_TEXT_WHITE, menu_ink_color, menu_mp_ink, num_field_draws};
use crate::*;
use legaia_game_tables::menu_pool::MenuLabel;

/// Retail grey text ink - CLUT staging index 0, the non-focused-list row
/// ink (VRAM row-510 CLUT entry 15 reads `(132,132,132)`).
pub const MENU_TEXT_GREY: [f32; 4] = [
    legaia_render_kernels::ui_tint::ink_component(16),
    legaia_render_kernels::ui_tint::ink_component(16),
    legaia_render_kernels::ui_tint::ink_component(16),
    1.0,
];
/// Retail green text ink - CLUT staging index 4 (skill passives, the
/// magic info window's "MP Used" row; entry 15 reads `(107,222,107)`).
pub const MENU_TEXT_GREEN: [f32; 4] = [
    legaia_render_kernels::ui_tint::ink_component(13),
    legaia_render_kernels::ui_tint::ink_component(27),
    legaia_render_kernels::ui_tint::ink_component(13),
    1.0,
];
/// The list-page "PAGE" header label ink - a teal-green distinct from the
/// staged-ink CLUT rows (capture-measured `(16,181,156)`; the header
/// glyphs are small-cap sprites, not dialog-font text).
pub const MENU_TEXT_PAGE_TEAL: [f32; 4] = [
    legaia_render_kernels::ui_tint::ink_component(2),
    legaia_render_kernels::ui_tint::ink_component(22),
    legaia_render_kernels::ui_tint::ink_component(19),
    1.0,
];

/// Descriptor-table window ids spawned by the pause-menu Items / Magic
/// screens (live window structs carry the id at `+0x8`; sets read from
/// the menu-open captures).
pub mod pause_list_window_ids {
    /// "Items" title tab (renderer `FUN_801DCA0C`).
    pub const TAB_ITEMS: usize = 0;
    /// "Magic" title tab (renderer `FUN_801DCA50`).
    pub const TAB_MAGIC: usize = 1;
    /// Items screen: Use / Throw Out / Arrange command window
    /// (renderer `FUN_801D0D18`).
    pub const ITEMS_COMMAND: usize = 13;
    /// Items screen: right item-list page (renderer-less container; the
    /// list content is drawn by the items flow, not a window renderer).
    pub const ITEMS_LIST: usize = 15;
    /// Items screen: item info window (renderer `FUN_801DCB60`).
    pub const ITEMS_INFO: usize = 17;
    /// Magic screen: right spell-list page (renderer-less container).
    pub const MAGIC_LIST: usize = 18;
    /// Magic screen: caster (party) window (renderer `FUN_801D2C98`).
    pub const MAGIC_CASTER: usize = 19;
    /// Magic screen: spell info window (renderer `FUN_801D2E74`).
    pub const MAGIC_INFO: usize = 20;
    /// Items screen: Throw Out Yes/No confirm window (renderer
    /// `FUN_801D1B20`; opened by the throw-out SM `FUN_801D8734`
    /// phase 3, sliding the command window out and this one in).
    pub const ITEMS_THROW_CONFIRM: usize = 9;
    /// Items screen: the **Door of Light** Yes/No confirm (renderer
    /// `FUN_801D1DAC`, the one-prompt-line variant; opened by the
    /// special-Use SM `FUN_801D8A58`, submenu `0xB`, script
    /// `0x801E4CBC`).
    pub const ITEMS_USE_CONFIRM_1LINE: usize = 10;
    /// Items screen: the **Incense** Yes/No confirm (renderer
    /// `FUN_801D1F10`, the two-prompt-line variant; opened by
    /// `FUN_801D8D94`, submenu `0xD`, script `0x801E4CE4`).
    pub const ITEMS_USE_CONFIRM_2LINE: usize = 12;
}

/// Content rect of the Throw Out confirm window (descriptor id 9). It
/// overlays the command window's area - retail closes id 13 while the
/// confirm is open and reopens it on close.
pub const ITEMS_THROW_CONFIRM_RECT: (i32, i32, i32, i32) = (14, 38, 144, 54);

/// Content rect of the Door of Light confirm window (descriptor id 10,
/// renderer [`crate::confirm_prompt_draws`]'s one-line arm).
pub const ITEMS_USE_CONFIRM_1LINE_RECT: (i32, i32, i32, i32) = (76, 100, 168, 40);
/// Content rect of the Incense confirm window (descriptor id 12, the
/// two-prompt-line arm). Taller by one row pitch than its sibling,
/// which is what the extra prompt line buys.
pub const ITEMS_USE_CONFIRM_2LINE_RECT: (i32, i32, i32, i32) = (76, 88, 168, 54);

/// Descriptor id + pinned fallback rect of the special Use-route confirm
/// window that carries `prompt_lines` prompt rows. Retail has one window
/// (and one renderer) per line count, so the line count is what selects
/// the window - this keeps both hosts resolving the same one.
pub const fn use_confirm_window(prompt_lines: usize) -> (usize, (i32, i32, i32, i32)) {
    if prompt_lines >= 2 {
        (
            pause_list_window_ids::ITEMS_USE_CONFIRM_2LINE,
            ITEMS_USE_CONFIRM_2LINE_RECT,
        )
    } else {
        (
            pause_list_window_ids::ITEMS_USE_CONFIRM_1LINE,
            ITEMS_USE_CONFIRM_1LINE_RECT,
        )
    }
}

/// Items screen window set with the pinned descriptor content rects, in
/// retail draw order. The rects double as a disc-free fallback for hosts
/// that frame the windows before `legaia_game_tables::menu_windows` is parsed.
pub const ITEMS_SCREEN_WINDOW_RECTS: [(usize, (i32, i32, i32, i32)); 4] = [
    (pause_list_window_ids::TAB_ITEMS, (16, 12, 60, 12)),
    (pause_list_window_ids::ITEMS_COMMAND, (32, 44, 80, 38)),
    (pause_list_window_ids::ITEMS_LIST, (174, 22, 132, 182)),
    (pause_list_window_ids::ITEMS_INFO, (14, 108, 144, 40)),
];
/// Magic screen window set (see [`ITEMS_SCREEN_WINDOW_RECTS`]).
pub const MAGIC_SCREEN_WINDOW_RECTS: [(usize, (i32, i32, i32, i32)); 4] = [
    (pause_list_window_ids::TAB_MAGIC, (16, 12, 60, 12)),
    (pause_list_window_ids::MAGIC_LIST, (174, 22, 132, 182)),
    (pause_list_window_ids::MAGIC_CASTER, (14, 40, 144, 96)),
    (pause_list_window_ids::MAGIC_INFO, (14, 152, 144, 52)),
];
/// The extra framed widget box the id-17 item-info renderer emits below
/// its own window: `FUN_8002C69C(WX, WY + 0x38, 0x90, 0x28)` - content
/// rect `(14, 164, 144, 40)`. It hosts the accessory passive-effect
/// lines (and the Point Card points readout); hosts must draw its window
/// chrome alongside the id-17 frame.
pub const ITEMS_INFO_EXTRA_BOX_RECT: (i32, i32, i32, i32) = (14, 164, 144, 40);

/// [`ITEMS_INFO_EXTRA_BOX_RECT`] off window 17's live origin `info_pen`:
/// the renderer emits the box at `(WX, WY + 0x38)`, so it moves with the
/// window as it slides.
pub fn items_info_extra_box_rect(info_pen: (i32, i32)) -> (i32, i32, i32, i32) {
    (info_pen.0, info_pen.1 + 0x38, 0x90, 0x28)
}

/// Label the item-info panel's **Point Card** arm puts in the extra widget
/// box, at [`ITEMS_INFO_POINTS_LABEL_OFFSET`] off the info window's content
/// origin. Retail's own literal is a menu-overlay rodata string
/// (`0x801CEA30`); the port stages an engine-authored line in the same slot
/// so the translation layer owns the text.
pub const ITEMS_INFO_POINTS_LABEL: &str = "Points Left";
/// Pen offset of [`ITEMS_INFO_POINTS_LABEL`] from the info window's content
/// origin (`FUN_801D0F1C`: `a3 = WX + 0x18`, stack `WY + 0x41`).
pub const ITEMS_INFO_POINTS_LABEL_OFFSET: (i32, i32) = (0x18, 0x41);
/// Pen offset of the 8-digit Point Card bank (`a2 = WX + 0x38`,
/// `a3 = WY + 0x4E`).
pub const ITEMS_INFO_POINTS_VALUE_OFFSET: (i32, i32) = (0x38, 0x4e);
/// Digit-field width of that bank (`a1 = 8`) - the same 8 cells window 31
/// and the two currency counters use.
pub const ITEMS_INFO_POINTS_DIGITS: i32 = 8;

/// Row pitch of the Items / Magic list pages and of the Use / Throw Out /
/// Arrange command rows (`FUN_801D0D18` steps `+0xE`; list rows measured
/// at the same 14-px pitch on the captures).
pub const PAUSE_LIST_ROW_PITCH: i32 = 0x0e;
/// First list row's pen Y offset from the list window's content origin
/// (row-0 glyph ink tops at content `y + 0xE` on the captures; ink sits
/// 2 px below the pen).
pub const PAUSE_LIST_ROWS_TOP: i32 = 0x0c;
/// Rows visible per list page (both captured screens show 12 rows filling
/// the 182-px content height at the 0xE pitch).
pub const PAUSE_LIST_VISIBLE_ROWS: usize = 12;
/// Width of the pause menu's list windows - the Items (15 / 16), Magic (18)
/// and Equip candidate (23) lists all sit at `(174, 22, 132, 182)` in the
/// descriptor table. The PAGE header hangs off this right edge
/// (`FUN_80032A44`, `0x80032E18..0x80032F20`).
pub const PAUSE_LIST_WINDOW_W: i32 = 132;

/// How far right a widened list's next column of rows stands: one list
/// window's content width, so each column draws as the retail page does.
/// A list window is widened (more than one column) only under a widescreen
/// UI layout with room for it (`MenuRects::with_list_columns`); the list
/// kernel's 12-row pages then show side by side, one per column, and its
/// navigation is unchanged (Left / Right step a column, which is a kernel
/// page).
pub const LIST_COLUMN_STRIDE: i32 = PAUSE_LIST_WINDOW_W;

/// The pen of displayed row `i` of a list page: column `i / 12`, row
/// `i % 12` (one column is the retail page).
pub fn list_row_pen((lx, ly): (i32, i32), i: usize) -> (i32, i32) {
    let col = (i / PAUSE_LIST_VISIBLE_ROWS) as i32;
    let row = (i % PAUSE_LIST_VISIBLE_ROWS) as i32;
    (
        lx + col * LIST_COLUMN_STRIDE,
        ly + PAUSE_LIST_ROWS_TOP + row * PAUSE_LIST_ROW_PITCH,
    )
}

/// The extra width `cols` columns add to a list window.
pub fn list_columns_extra_w(cols: u8) -> i32 {
    i32::from(cols.max(1) - 1) * LIST_COLUMN_STRIDE
}
/// Caster-window per-member block pitch (`FUN_801D2C98` steps `+0x23`).
pub const MAGIC_CASTER_BLOCK_PITCH: i32 = 0x23;
/// Pen advance of a spell name's leading `0xCE 0x14..=0x1B 0x20` prefix:
/// the element plate's escape-table width (`20`, table `0x80074050`) plus
/// the space (`4 + 1`). Name ink lands 25 px right of the string pen on the
/// retail captures. Used only when the font carries no escape sprites -
/// with them attached the prefix lays out through
/// [`legaia_font::Font::layout`] and draws the plate itself.
pub const SPELL_ICON_ADVANCE: i32 = 25;
/// The same prefix for the winged Ra-Seru plates (`0xCE 0x1D..=0x24`,
/// table width `28`): `28 + 5`. A `sol_to_karisto_worldmap` Magic-screen
/// capture puts "Meta"'s name ink 8 px right of the regular spells'.
pub const SPELL_ICON_ADVANCE_RA_SERU: i32 = 33;

/// One spell-name string the way retail's list kernel and info window draw
/// it: `FUN_80036888` over the raw name (`FUN_8002FF8C` returns the spell
/// record's `name_ptr` for a `0x5000 | id` row, drawn at `0x80033738`), so
/// the leading `0xCE op` escape emits the element plate at the pen and
/// advances by its table width, then the space and the name follow.
///
/// `icon` is the escape operand (`legaia_game_tables::spell_names::SpellEntry::icon`).
/// Without it, or on a font with no escape sprites attached, the name draws
/// at the fixed prefix advance and the plate's place stays empty.
fn spell_name_draws(
    font: &legaia_font::Font,
    name: &str,
    icon: Option<u8>,
    ra_seru: bool,
    pen: (i32, i32),
    color: [f32; 4],
) -> Vec<TextDraw> {
    if let Some(op) = icon.filter(|op| font.escape_cell(*op).is_some()) {
        let mut bytes = vec![0xCE, op, b' '];
        bytes.extend(name.bytes());
        return text_draws_for(&font.layout(&bytes), pen, color);
    }
    let advance = if ra_seru {
        SPELL_ICON_ADVANCE_RA_SERU
    } else {
        SPELL_ICON_ADVANCE
    };
    text_draws_for(&font.layout_ascii(name), (pen.0 + advance, pen.1), color)
}

/// Focus phase of the Items screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseItemsPhase {
    /// Hand on the Use / Throw Out / Arrange command window; list rows
    /// draw white (staging 7).
    Command,
    /// Hand inside the item list; every list row drops to the grey
    /// staging-0 ink (the hand is the selection highlight - retail tints
    /// no row).
    List,
}

/// One visible row of the item-list page (the current page's slice).
pub struct PauseItemsRow<'a> {
    pub name: &'a str,
    /// The count column; `None` for a list whose rows carry none (the Door
    /// of Wind destinations, class `0x8000`).
    pub count: Option<u16>,
    /// The ink-staging id the list kernel stages for this row
    /// (`legaia_engine_menus::menu_list_rows::list_row_ink`), drawn through
    /// [`menu_ink_color`]. `None` falls back to the phase ink: white in
    /// command focus, grey in list focus.
    pub ink: Option<u8>,
}

/// Item info window content (drawn only while an item is selected -
/// retail gates on `DAT_801E46B0 > 0`).
pub struct PauseItemInfo<'a> {
    pub name: &'a str,
    /// Bag count echoed next to the name (`FUN_801DCB60` re-resolves it
    /// through the bag-slot scan `FUN_80042EE0`).
    pub count: u16,
    pub desc: &'a str,
    /// Accessory passive-effect lines for the extra widget box: the
    /// staging-4 green line at `+0x38` and the staging-7 white line at
    /// `+0x48` (`FUN_801D0F1C` reads them from the accessory-passive
    /// table `0x8007625C`). `None` leaves the box empty.
    pub passive: Option<(&'a str, &'a str)>,
    /// The item-detail printer's output (`FUN_800337B0`) when the disc tables
    /// are up: raw text in place of [`Self::desc`], plus equipment's stat line.
    pub detail: Option<PauseItemDetail<'a>>,
    /// The scope icon beside a passive-bearing consumable's green line, as a
    /// font sprite cell (`legaia_font::sprite_cell_ids::ITEM_SCOPE_ONE` /
    /// `ITEM_SCOPE_ALL`): `FUN_801D0F1C` draws icon `0x84` / `0x85` at
    /// `(X + 0x84, Y + 0x38)` (`0x801D111C..0x801D11B8`).
    pub scope: Option<u16>,
}

/// What `FUN_800337B0` prints at the description pen: its text, with the name
/// escapes already expanded, and one row down equipment's label / value pairs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PauseItemDetail<'a> {
    pub text: &'a [u8],
    pub stats: &'a [PauseDetailStat],
}

/// One label / value pair of the detail printer's stat line, offsets from the
/// description pen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PauseDetailStat {
    pub label: String,
    pub label_dx: i32,
    pub value_dx: i32,
    pub value: u8,
}

/// Plain-data view of the Items screen for [`items_screen_draws_for_with`].
pub struct PauseItemsView<'a> {
    /// The list kernel's blink gate this frame
    /// ([`crate::shop_screen::page_arrows_blink_on`]).
    pub arrows_blink: bool,
    /// Current page's visible rows (at most
    /// [`PAUSE_LIST_VISIBLE_ROWS`]).
    pub rows: &'a [PauseItemsRow<'a>],
    /// 1-based current page / page count for the header fraction.
    pub page: u16,
    pub pages: u16,
    pub phase: PauseItemsPhase,
    /// Command-window row (0 = Use, 1 = Throw Out, 2 = Arrange).
    pub command_cursor: u8,
    /// List row on the current page (`0..12 * columns`).
    pub list_cursor: u8,
    /// Columns the list window shows (1 = retail; more under a widescreen
    /// layout with room, [`LIST_COLUMN_STRIDE`]).
    pub columns: u8,
    /// Greys the command rows (retail scans the bag and drops to
    /// staging 0 when no slot holds an item).
    pub bag_empty: bool,
    pub info: Option<PauseItemInfo<'a>>,
    /// Emit ASCII `>` cursors. `false` when the caller draws the retail
    /// pointing-hand sprite instead ([`items_screen_sprites_for`]).
    pub text_cursor: bool,
}

/// Shared list-page header + rows: "PAGE cur / total" and the name rows.
/// `name_inset` positions each row's name pen (`+0xC` for items; the
/// spell list adds the element-icon advance per row).
pub(crate) fn list_page_header_draws(
    font: &legaia_font::Font,
    page: u16,
    pages: u16,
    pen: (i32, i32),
    cols: u8,
) -> Vec<TextDraw> {
    // The header hangs off the (widened) window's right edge.
    let (lx, ly) = (pen.0 + list_columns_extra_w(cols), pen.1);
    let mut out = Vec::new();
    // Retail draws no header for an empty list (`beq a0,zero` on the row
    // count at `0x80032e18` of `FUN_80032A44`); a zero page total is that.
    if pages == 0 {
        return out;
    }
    // The retail header is UI-icon sprites (tag `0x76`, digits
    // `0x7A..=0x83`, slash `0x79`) placed off the window's right edge; with
    // the cells attached to the font it draws exactly as the shop's lists do.
    if font
        .sprite_cell(legaia_font::sprite_cell_ids::PAGE_TAG)
        .is_some()
    {
        return crate::shop_screen::page_header_draws(
            font,
            (pen.0, ly, PAUSE_LIST_WINDOW_W + list_columns_extra_w(cols)),
            page as usize,
            pages as usize,
        );
    }
    // Header ink tops at content y - 1 on the captures; pen y - 3. Without
    // the sprite cells, dialog-font stand-ins hold the measured columns
    // (label x + 0x4D, fraction cells around x + 0x68..0x7C).
    let hy = ly - 3;
    out.extend(text_draws_for(
        &font.layout_ascii("PAGE"),
        (lx + 0x4d, hy),
        MENU_TEXT_PAGE_TEAL,
    ));
    out.extend(num_field_draws(
        font,
        page as u64,
        lx + 0x68,
        hy,
        2,
        MENU_TEXT_GOLD,
    ));
    out.extend(text_draws_for(
        &font.layout_ascii("/"),
        (lx + 0x74, hy),
        MENU_TEXT_GOLD,
    ));
    out.extend(num_field_draws(
        font,
        pages as u64,
        lx + 0x78,
        hy,
        2,
        MENU_TEXT_GOLD,
    ));
    out
}

/// Build [`TextDraw`]s for the retail Items screen's window contents.
///
/// `cmd_pen` / `list_pen` / `info_pen` are the content origins of the
/// id-13 / id-15 / id-17 descriptor windows. Offsets:
///
/// - command window: "Use" / "Throw Out" / "Arrange" at `(X+0x14,
///   Y + row*0xE)`, staging 7 white - staging 0 grey when the bag is
///   empty (PORT: FUN_801d0d18);
/// - list page: rows from `(X+0xC, Y+0xC)` at the 0xE pitch, count as a
///   2-digit fixed-cell field at `X+0x74` (none on a count-less row). Each
///   row draws in its own staged ink ([`PauseItemsRow::ink`]): the kind-4
///   list kernel `FUN_80032A44` keeps the page white while it is parked
///   behind the command window and inks each row from its build-time dim /
///   alt-ink bits once the hand is in it (REF: FUN_80032A44). A row with no
///   staged ink falls back to white / grey by focus;
/// - info window: item name (staging 6 gold) at `(X, Y)`, bag count
///   2-digit gold at `X+0x7C`, description white at `(X, Y+0x10)`, and
///   the accessory passive lines in the extra widget box at `(X,
///   Y+0x38)` (staging 4 green) / `(X, Y+0x48)` (white).
///
/// PORT: FUN_801dcb60 (info window: staged-id gate, bag-count echo at
/// `X+0x7C`, widget-box frame)
/// PORT: FUN_801d0f1c (info window: name / description at `+0x10` /
/// passive name+desc at `+0x38`/`+0x48` with the scope icon (ICO
/// `0x84`/`0x85`) at `X+0x84`. The id-`0xFE` arm is
/// [`item_points_panel_draws_with`], which a host adds on top - retail branches
/// to it at `0x801d0fd0` and jumps past this routine's passive block, and
/// the Point Card's own `0x41` no-passive sentinel means that block draws
/// nothing on that row anyway.)
pub fn items_screen_draws_for_with(
    font: &legaia_font::Font,
    labels: Option<&legaia_game_tables::menu_pool::MenuPoolLabels>,
    view: &PauseItemsView<'_>,
    cmd_pen: (i32, i32),
    list_pen: (i32, i32),
    info_pen: (i32, i32),
) -> Vec<TextDraw> {
    let mut out = Vec::new();
    let str_at = |out: &mut Vec<TextDraw>, s: &str, x: i32, y: i32, c: [f32; 4]| {
        out.extend(text_draws_for(&font.layout_ascii(s), (x, y), c));
    };

    // Command window (PORT: FUN_801d0d18).
    let (cx, cy) = cmd_pen;
    let cmd_ink = if view.bag_empty {
        MENU_TEXT_GREY
    } else {
        MENU_TEXT_WHITE
    };
    // The overlay pool's `@Use` / `@Throw Out` / `@Arrange` (`FUN_801D0D18`
    // loads `0x801CEA10` and its two siblings).
    let commands = [
        crate::menu::window_painters::pool_label(labels, MenuLabel::Use, "Use"),
        crate::menu::window_painters::pool_label(labels, MenuLabel::ThrowOut, "Throw Out"),
        crate::menu::window_painters::pool_label(labels, MenuLabel::Arrange, "Arrange"),
    ];
    for (i, label) in commands.iter().enumerate() {
        let y = cy + i as i32 * PAUSE_LIST_ROW_PITCH;
        if view.text_cursor
            && view.phase == PauseItemsPhase::Command
            && i == view.command_cursor as usize
        {
            str_at(&mut out, ">", cx, y, MENU_TEXT_GOLD);
        }
        str_at(&mut out, label, cx + 0x14, y, cmd_ink);
    }

    // List page: header + rows.
    let (lx, ly) = list_pen;
    out.extend(list_page_header_draws(
        font,
        view.page,
        view.pages,
        list_pen,
        view.columns,
    ));
    let row_ink = match view.phase {
        PauseItemsPhase::Command => MENU_TEXT_WHITE,
        PauseItemsPhase::List => MENU_TEXT_GREY,
    };
    let shown = PAUSE_LIST_VISIBLE_ROWS * usize::from(view.columns.max(1));
    for (i, row) in view.rows.iter().take(shown).enumerate() {
        let (lx, y) = list_row_pen((lx, ly), i);
        if view.text_cursor && view.phase == PauseItemsPhase::List && i == view.list_cursor as usize
        {
            str_at(&mut out, ">", lx - 8, y, MENU_TEXT_GOLD);
        }
        let ink = row.ink.map(menu_ink_color).unwrap_or(row_ink);
        str_at(&mut out, row.name, lx + 0x0c, y, ink);
        if let Some(count) = row.count {
            out.extend(num_field_draws(font, count as u64, lx + 0x74, y, 2, ink));
        }
    }

    // Info window (PORT: FUN_801dcb60 / FUN_801d0f1c).
    if let Some(info) = &view.info {
        out.extend(item_info_panel_draws_for(font, info_pen, info));
    }
    out
}

/// The **shared item-info panel** on its own: item name, bag count, the
/// description line, and an accessory's two passive lines.
///
/// This is `FUN_801D0F1C`, and it is shared in retail exactly as it is here -
/// window 17's renderer `FUN_801DCB60` calls it on the Items screen, and
/// window 24's `FUN_801DCC20` calls it on the **Equip** screen's candidate
/// step, adding a two-digit count over the same rect. The two windows carry
/// byte-identical rects in the descriptor table (`(14, 108, 144, 40)` on the
/// disc), which is what makes them one panel opened by two screens rather
/// than a coincidence.
///
/// It lived inline in [`items_screen_draws_for_with`] while the Items screen was
/// its only caller, which is why the equip screen had no item panel and why
/// [`crate::menu::window_painters::count_panel_draws_for`] - the *delta*
/// over this panel - had nothing to be a delta over.
///
/// `pen` is the window's content origin: window 17's on Items, window 24's on
/// Equip.
///
/// PORT: FUN_801d0f1c (name / bag count / description at `+0x10` / passive
/// name + desc at `+0x38` / `+0x48` with the scope icon at `X+0x84`; the
/// id-`0xFE` arm is [`item_points_panel_draws_with`])
pub fn item_info_panel_draws_for(
    font: &legaia_font::Font,
    pen: (i32, i32),
    info: &PauseItemInfo<'_>,
) -> Vec<TextDraw> {
    let (ix, iy) = pen;
    // `FUN_801DCB60` prints the count before it calls the panel.
    let mut out = num_field_draws(font, info.count as u64, ix + 0x7c, iy, 2, MENU_TEXT_GOLD);
    out.extend(item_info_body_draws(font, pen, info));
    out
}

/// `FUN_801D0F1C` itself: the name, the description through the detail printer
/// and the passive lines. The bag count beside the name is each caller's own
/// (`FUN_801DCB60` window 17, `FUN_801DCC20` window 24 at `WX + 0x80`).
///
/// PORT: FUN_801d0f1c
pub fn item_info_body_draws(
    font: &legaia_font::Font,
    pen: (i32, i32),
    info: &PauseItemInfo<'_>,
) -> Vec<TextDraw> {
    let mut out = Vec::new();
    let str_at = |out: &mut Vec<TextDraw>, s: &str, x: i32, y: i32, c: [f32; 4]| {
        out.extend(text_draws_for(&font.layout_ascii(s), (x, y), c));
    };
    let (ix, iy) = pen;
    str_at(&mut out, info.name, ix, iy, MENU_TEXT_GOLD);
    // Both description words go through the line-breaking printer
    // (`FUN_800337B0` / `FUN_8003CD00` -> `FUN_80036888`): a break puts the
    // rest one row pitch down.
    let broken = crate::menu::window_painters::broken_text_draws_for;
    let desc_y = iy + 0x10;
    match &info.detail {
        Some(detail) => {
            out.extend(text_draws_for(
                &font.layout(detail.text),
                (ix, desc_y),
                MENU_TEXT_WHITE,
            ));
            // The stat line, one row under the printer's pen (`param_4 + 0xD`).
            let y = desc_y + 0x0d;
            for st in detail.stats {
                str_at(&mut out, &st.label, ix + st.label_dx, y, MENU_TEXT_WHITE);
                out.extend(crate::shop_screen::shop_digit_field_draws(
                    font,
                    u32::from(st.value),
                    (ix + st.value_dx, y),
                    3,
                    MENU_TEXT_WHITE,
                ));
            }
        }
        None => out.extend(broken(font, info.desc, (ix, desc_y), MENU_TEXT_WHITE)),
    }
    if let Some((line1, line2)) = info.passive {
        str_at(&mut out, line1, ix, iy + 0x38, MENU_TEXT_GREEN);
        if let Some(cell) = info.scope {
            out.extend(crate::arts_input::list_cell_draw(
                font,
                cell,
                (ix + 0x84, iy + 0x38),
                (0, 0),
                1,
            ));
        }
        out.extend(broken(font, line2, (ix, iy + 0x48), MENU_TEXT_WHITE));
    }
    out
}

/// The item-info panel's **Point Card** arm: the "Points Left" label and
/// the 8-digit bank, both inside the extra widget box
/// ([`ITEMS_INFO_EXTRA_BOX_RECT`]) that the id-17 renderer emits under its
/// own window.
///
/// Retail reaches this by comparing the staged item id against `0xFE`
/// (`li v0,0xfe` / `bne` at `0x801d0fc0..0x801d0fd0`) and, on a match,
/// drawing the label in the default pen at `WX+0x18, WY+0x41` and
/// `_DAT_800845B4` as an 8-cell field in the accent pen at
/// `WX+0x38, WY+0x4E`, then jumping to the routine's tail. So this is a
/// *replacement* for the passive block, not an addition to it - the two
/// never coexist, and on the retail disc they cannot: the Point Card's
/// effect descriptor carries the `0x41` no-passive sentinel.
///
/// `info_pen` is the id-17 window's content origin, the same pen
/// [`items_screen_draws_for_with`] takes; `points` is the live bank
/// (`engine-core::World::point_card`).
///
/// PORT: FUN_801d0f1c (the id-`0xFE` arm at `0x801d0fd8..0x801d1018`)
pub fn item_points_panel_draws_with(
    font: &legaia_font::Font,
    labels: Option<&legaia_game_tables::menu_pool::MenuPoolLabels>,
    info_pen: (i32, i32),
    points: u32,
) -> Vec<TextDraw> {
    let (ix, iy) = info_pen;
    let (lx, ly) = ITEMS_INFO_POINTS_LABEL_OFFSET;
    let (vx, vy) = ITEMS_INFO_POINTS_VALUE_OFFSET;
    let mut out = text_draws_for(
        &font.layout_ascii(crate::menu::window_painters::pool_label(
            labels,
            MenuLabel::PointsLeft,
            ITEMS_INFO_POINTS_LABEL,
        )),
        (ix + lx, iy + ly),
        MENU_TEXT_WHITE,
    );
    out.extend(num_field_draws(
        font,
        points as u64,
        ix + vx,
        iy + vy,
        ITEMS_INFO_POINTS_DIGITS,
        MENU_TEXT_GOLD,
    ));
    out
}

/// Build the Items screen's [`SpriteDraw`]s: the pointing-hand cursor in
/// the focused window plus the page-turn arrows, mapped from the 320x240
/// menu stage into surface pixels.
///
/// Hand placements: command rows at `(X, Y + row*0xE)` (the
/// `FUN_801D0D18` cursor call), list rows at `(X-0xC, rowY)` - the shared
/// list-hand offset, measured on the captures. The page-right arrow (the
/// `FUN_8002B994` kind-3 solid triangle) sits at `(X+0x84, Y+(0xB6-16)/2)`,
/// vertically centred on the list window and overlapping its right frame
/// edge; it draws only while more pages follow. The left arrow mirrors it
/// at `X-0x14` on earlier pages (position inferred - page 1 is the only
/// captured state).
///
/// PORT: FUN_801d0d18 (command hand). REF: FUN_8002b994.
#[allow(clippy::too_many_arguments)]
pub fn items_screen_sprites_for(
    rects: &SaveMenuAtlasRects,
    phase: PauseItemsPhase,
    command_cursor: u8,
    list_cursor: u8,
    pages: (u16, u16),
    arrows: bool,
    cmd_pen: (i32, i32),
    list_pen: (i32, i32),
    cols: u8,
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<SpriteDraw> {
    let mut out = Vec::new();
    match phase {
        PauseItemsPhase::Command => {
            push_stage_sprite(
                &mut out,
                rects.cursor,
                (
                    cmd_pen.0,
                    cmd_pen.1 + command_cursor as i32 * PAUSE_LIST_ROW_PITCH,
                ),
                stage_origin,
                stage_scale,
            );
        }
        PauseItemsPhase::List => {
            // The command window keeps its hand on the row that opened the
            // list (`menu_use_list_conc_retail`, `menu_throw_list_conc_retail`).
            push_stage_sprite(
                &mut out,
                rects.cursor,
                (
                    cmd_pen.0,
                    cmd_pen.1 + command_cursor as i32 * PAUSE_LIST_ROW_PITCH,
                ),
                stage_origin,
                stage_scale,
            );
            push_stage_sprite(
                &mut out,
                rects.cursor,
                list_hand_pos(list_pen, list_cursor),
                stage_origin,
                stage_scale,
            );
        }
    }
    out.extend(page_arrow_sprites(
        rects,
        pages,
        arrows,
        list_pen,
        cols,
        stage_origin,
        stage_scale,
    ));
    out
}

/// Throw Out confirm window content for
/// [`items_throw_confirm_draws_for`].
pub struct PauseThrowConfirmView<'a> {
    /// Name of the stack about to be discarded.
    pub name: &'a str,
    /// Its bag count (the whole stack goes).
    pub count: u16,
    /// 0 = Yes, 1 = No (retail seeds `DAT_801E46D0` to 1 - No).
    pub cursor: u8,
    /// Emit an ASCII `>` cursor instead of the hand sprite.
    pub text_cursor: bool,
    /// The window's two prompt lines (`0x801CEA60` after the count - which
    /// retail seats off screen, see [`ThrowConfirmSeat`] -
    /// and `0x801CEA74` below) and the Yes / No labels, as the menu
    /// overlay's pool holds them, `@` lead included. Empty strings draw
    /// nothing.
    pub prompt: [&'a str; 2],
    pub choices: [&'a str; 2],
}

/// Y offset of the "Yes" row from the confirm window's content origin.
pub const THROW_CONFIRM_YES_Y: i32 = 0x1c;
/// Y offset of the "No" row.
pub const THROW_CONFIRM_NO_Y: i32 = 0x2a;
/// X offset of the Yes / No labels.
pub const THROW_CONFIRM_CHOICE_X: i32 = 0x3c;
/// X offset of the Yes / No hand cursor.
pub const THROW_CONFIRM_HAND_X: i32 = 0x28;

/// Where the Throw Out confirm seats its bag count and first prompt line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThrowConfirmSeat {
    /// The port's layout, and what both hosts ship: the count 8 px past the
    /// name's own advance, the line after it. A deliberate deviation - it
    /// shows the two draws retail's seat rule loses.
    #[default]
    AfterName,
    /// Retail's rule, `WX + 8 + name[0] * 0xC`: the name's first **byte**
    /// read as a glyph count (`lbu v1,0x0(a1)` at `0x801D1BB4`, off the
    /// pointer the string writer was just handed). On this disc a name opens
    /// on a letter, so both draws land hundreds of pixels right of the
    /// screen and the window reads as the name over the second line.
    Retail,
}

/// The x the Throw Out confirm seats its bag count at under `seat`, for an
/// item `name` drawn at `wx` whose laid-out advance is `name_advance`.
///
/// PORT: FUN_801D1B20 (the count pen, `0x801D1BB4..0x801D1BC8`)
pub fn throw_confirm_count_x(
    seat: ThrowConfirmSeat,
    wx: i32,
    name: &str,
    name_advance: i32,
) -> i32 {
    match seat {
        ThrowConfirmSeat::AfterName => wx + 8 + name_advance,
        // A `char` up to `U+00FF` is the dialog font's byte of that value.
        ThrowConfirmSeat::Retail => {
            wx + 8 + name.chars().next().map_or(0, |c| (c as u32 & 0xFF) as i32) * 0x0C
        }
    }
}

/// Build [`TextDraw`]s for the Throw Out confirm window (descriptor
/// id 9, rect [`ITEMS_THROW_CONFIRM_RECT`]) in the layout the port ships
/// ([`ThrowConfirmSeat::AfterName`]). See
/// [`items_throw_confirm_draws_seated`].
pub fn items_throw_confirm_draws_for(
    font: &legaia_font::Font,
    view: &PauseThrowConfirmView<'_>,
    pen: (i32, i32),
) -> Vec<TextDraw> {
    items_throw_confirm_draws_seated(font, view, pen, ThrowConfirmSeat::AfterName)
}

/// The Throw Out confirm window under either seat rule. Retail layout, all
/// from the window's content origin `(WX, WY)`:
///
/// - item name (staging 7 white) at `(WX, WY)`;
/// - the bag count (`FUN_80034B78`, one cell) at [`throw_confirm_count_x`],
///   and the first prompt line (`0x801CEA60`) 8 px past it (16 px for a
///   2-digit count). Under [`ThrowConfirmSeat::Retail`] they are laid out
///   where retail puts them and dropped the way the GPU drops them
///   ([`gpu_seen`]) - on this disc, both. The retail differential
///   `items_panels` drives that seat; the hosts draw
///   [`ThrowConfirmSeat::AfterName`], which keeps the sentence the window
///   was written to show;
/// - the second prompt line (`0x801CEA74`) at `(WX+6, WY+0xE)`;
/// - Yes / No (staging 5 teal) at `WX+0x3C` on rows `WY+0x1C` /
///   `WY+0x2A`, hand cursor at `WX+0x28` on the focused row.
///
/// The routine's `0xF1` arm (`0x801D1BCC..0x801D1C10`, a name whose second
/// byte is `0xF1` re-seats the pen off a party member's name) is not
/// modelled: no item name on the disc carries the byte.
///
/// PORT: FUN_801D1B20
pub fn items_throw_confirm_draws_seated(
    font: &legaia_font::Font,
    view: &PauseThrowConfirmView<'_>,
    pen: (i32, i32),
    seat: ThrowConfirmSeat,
) -> Vec<TextDraw> {
    let (wx, wy) = pen;
    let mut out = Vec::new();
    let str_at = |out: &mut Vec<TextDraw>, s: &str, x: i32, y: i32, c: [f32; 4]| {
        out.extend(text_draws_for(&font.layout_ascii(s), (x, y), c));
    };
    let name_layout = font.layout_ascii(view.name);
    out.extend(text_draws_for(&name_layout, (wx, wy), MENU_TEXT_WHITE));
    let count_x = throw_confirm_count_x(seat, wx, view.name, name_layout.advance_x as i32);
    let mut tail = num_field_draws(font, view.count as u64, count_x, wy, 1, MENU_TEXT_WHITE);
    let after_count = count_x + if view.count >= 10 { 0x10 } else { 0x8 };
    str_at(&mut tail, view.prompt[0], after_count, wy, MENU_TEXT_WHITE);
    match seat {
        ThrowConfirmSeat::AfterName => out.extend(tail),
        ThrowConfirmSeat::Retail => out.extend(tail.iter().filter_map(gpu_seen)),
    }
    str_at(&mut out, view.prompt[1], wx + 6, wy + 0x0e, MENU_TEXT_WHITE);
    let teal = super::system_menus::OPTIONS_INK_TEAL;
    for (label, y, row) in [
        (view.choices[0], wy + THROW_CONFIRM_YES_Y, 0u8),
        (view.choices[1], wy + THROW_CONFIRM_NO_Y, 1u8),
    ] {
        if view.text_cursor && view.cursor == row {
            str_at(&mut out, ">", wx + THROW_CONFIRM_HAND_X, y, MENU_TEXT_GOLD);
        }
        str_at(&mut out, label, wx + THROW_CONFIRM_CHOICE_X, y, teal);
    }
    out
}

/// A stage-pixel draw as the PSX GPU takes it: the x of a sprite is a
/// signed 11-bit coordinate, and one that falls outside the 320-px drawing
/// area is not drawn. `None` for a draw the screen never shows.
fn gpu_seen(d: &TextDraw) -> Option<TextDraw> {
    let x = (d.dst.0 + 1024).rem_euclid(2048) - 1024;
    (x > -(d.dst.2 as i32) && x < 320).then_some(TextDraw {
        dst: (x, d.dst.1, d.dst.2, d.dst.3),
        ..*d
    })
}

/// The confirm window's hand-cursor sprite at `(WX+0x28, rowY)` for the
/// focused Yes / No row.
///
/// PORT: FUN_801D1B20 (hand placement; the cursor word is `DAT_801E46D0`)
pub fn items_throw_confirm_sprites_for(
    rects: &SaveMenuAtlasRects,
    cursor: u8,
    pen: (i32, i32),
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<SpriteDraw> {
    let (wx, wy) = pen;
    let y = if cursor == 0 {
        wy + THROW_CONFIRM_YES_Y
    } else {
        wy + THROW_CONFIRM_NO_Y
    };
    let mut out = Vec::new();
    push_stage_sprite(
        &mut out,
        rects.cursor,
        (wx + THROW_CONFIRM_HAND_X, y),
        stage_origin,
        stage_scale,
    );
    out
}

/// Focus phase of the Magic screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseMagicPhase {
    /// Hand on the caster window's party blocks; list rows draw white.
    Caster,
    /// Hand inside the spell list; list rows drop to the grey staging-0
    /// ink (same focus behaviour as the Items list).
    List,
}

/// One caster block of the Magic screen's party window.
pub struct PauseMagicCaster<'a> {
    pub name: &'a str,
    pub level: u16,
    pub mp: u16,
    pub mp_max: u16,
}

/// One visible row of the spell-list page.
pub struct PauseMagicRow<'a> {
    pub name: &'a str,
    /// `true` for Ra-Seru magic (Meta / Ozma / Terra block) - retail
    /// leads the name with the wider winged icon. Only the no-sprite
    /// fallback reads it; [`Self::icon`] carries the plate itself.
    pub ra_seru: bool,
    /// Operand of the `0xCE` escape the retail name string opens with
    /// (the element plate), `None` when the spell table is not resident.
    pub icon: Option<u8>,
    /// The row's ink-staging id ([`PauseItemsRow::ink`]); `None` falls back
    /// to the phase ink.
    pub ink: Option<u8>,
}

/// Spell info window content (drawn only while a spell is selected).
pub struct PauseMagicInfo<'a> {
    pub name: &'a str,
    /// The name's leading `0xCE` escape operand ([`PauseMagicRow::icon`]).
    pub icon: Option<u8>,
    /// Winged Ra-Seru plate ([`PauseMagicRow::ra_seru`]).
    pub ra_seru: bool,
    /// Learned spell level (the single digit after "Lv").
    pub level: u8,
    /// Description - up to two lines split on `\n`, drawn at the 0xE
    /// line pitch.
    pub desc: &'a str,
    /// Per-caster MP cost (retail runs the base cost through the
    /// MP-cost kernel `FUN_80035394`).
    pub mp_cost: u16,
}

/// Plain-data view of the Magic screen for [`magic_screen_draws_for_with`].
pub struct PauseMagicView<'a> {
    /// The list kernel's blink gate this frame
    /// ([`crate::shop_screen::page_arrows_blink_on`]).
    pub arrows_blink: bool,
    pub casters: &'a [PauseMagicCaster<'a>],
    /// Current page's visible spell rows.
    pub rows: &'a [PauseMagicRow<'a>],
    pub page: u16,
    pub pages: u16,
    pub phase: PauseMagicPhase,
    /// Caster block under the hand.
    pub caster_cursor: u8,
    /// List row on the current page (`0..12 * columns`).
    pub list_cursor: u8,
    /// Columns the list window shows ([`PauseItemsView::columns`]).
    pub columns: u8,
    pub info: Option<PauseMagicInfo<'a>>,
    /// `true` when the caller draws the LV / MP label tags as UI-icon
    /// atlas sprites ([`magic_screen_sprites_for`]) - suppresses the
    /// ASCII stand-ins here.
    pub label_icons: bool,
    pub text_cursor: bool,
}

/// A learned spell's level as the menu prints it: the overlay's two-byte
/// template `$<digit>` at `0x801E46E0`, whose digit byte the Magic info
/// window and the status page patch to `'0' + level` before drawing it. `$`
/// is the font's one-glyph "Lv" ligature, not the two letters.
///
/// REF: FUN_801d2e74 (`addiu v0,v0,0x30; sb v0,0x1(a0)` at `0x801D2FB4`)
pub fn spell_level_text(level: u8) -> String {
    let digit = char::from(b'0'.wrapping_add(level));
    format!("${digit}")
}

/// Build [`TextDraw`]s for the retail Magic screen's window contents.
///
/// `caster_pen` / `list_pen` / `info_pen` are the content origins of the
/// id-19 / id-18 / id-20 descriptor windows. Offsets:
///
/// - caster window: per-member block at `Yb = Y + 1 + i*0x23` - name
///   (staging 7) at `X+0x14`, LV tag at `(X+0x60, Yb+2)` with the
///   2-digit level at `X+0x70`, MP tag at `(X+0x24, Yb+0x10)` with the
///   4-digit current / `/` / 4-digit max at `X+0x34 / X+0x54 / X+0x5C`
///   on row `Yb+0xE` - the MP numbers take the [`menu_mp_ink`] tier, the
///   slash stays white (PORT: FUN_801d2c98);
/// - spell list: rows from `(X+0xC, Y+0xC)` at the 0xE pitch. Each retail
///   row is one string whose leading `0xCE` escape draws the element
///   plate at the row pen and advances by its table width, so the name
///   lands [`SPELL_ICON_ADVANCE`] right of the pen
///   ([`SPELL_ICON_ADVANCE_RA_SERU`] behind a winged Ra-Seru plate). The
///   plate draws whenever the font carries the escape sprites. Rows take
///   their staged ink ([`PauseMagicRow::ink`]): white while the caster
///   window has focus, grey in list focus on each row the build disabled;
/// - info window: spell name gold at `(X, Y)` (the same leading-plate
///   string), the level ([`spell_level_text`]) gold at `X+0x78`, description white
///   from `(X, Y+0xE)` at the 0xE line pitch, "MP Used" (staging 4
///   green) at `(X+0x18, Y+0x2A)` with the 3-digit cost - also green -
///   at `X+0x74` (PORT: FUN_801d2e74).
pub fn magic_screen_draws_for_with(
    font: &legaia_font::Font,
    labels: Option<&legaia_game_tables::menu_pool::MenuPoolLabels>,
    view: &PauseMagicView<'_>,
    caster_pen: (i32, i32),
    list_pen: (i32, i32),
    info_pen: (i32, i32),
) -> Vec<TextDraw> {
    let mut out = Vec::new();
    let str_at = |out: &mut Vec<TextDraw>, s: &str, x: i32, y: i32, c: [f32; 4]| {
        out.extend(text_draws_for(&font.layout_ascii(s), (x, y), c));
    };

    // Caster window (PORT: FUN_801d2c98).
    let (cx, cy) = caster_pen;
    for (i, caster) in view.casters.iter().enumerate() {
        let yb = cy + 1 + i as i32 * MAGIC_CASTER_BLOCK_PITCH;
        if view.text_cursor
            && view.phase == PauseMagicPhase::Caster
            && i == view.caster_cursor as usize
        {
            str_at(&mut out, ">", cx, yb, MENU_TEXT_GOLD);
        }
        str_at(&mut out, caster.name, cx + 0x14, yb, MENU_TEXT_WHITE);
        if !view.label_icons {
            str_at(&mut out, "LV", cx + 0x60, yb + 2, MENU_TEXT_WHITE);
        }
        out.extend(num_field_draws(
            font,
            caster.level as u64,
            cx + 0x70,
            yb,
            2,
            MENU_TEXT_WHITE,
        ));
        if !view.label_icons {
            str_at(&mut out, "MP", cx + 0x24, yb + 0x10, MENU_TEXT_WHITE);
        }
        let mp_ink = menu_mp_ink(caster.mp, caster.mp_max);
        let mp_y = yb + 0x0e;
        out.extend(num_field_draws(
            font,
            caster.mp as u64,
            cx + 0x34,
            mp_y,
            4,
            mp_ink,
        ));
        // Retail writes the maximum before the slash (`0x801D2E10` /
        // `0x801D2E24`).
        out.extend(num_field_draws(
            font,
            caster.mp_max as u64,
            cx + 0x5c,
            mp_y,
            4,
            mp_ink,
        ));
        out.extend(crate::menu::window_painters::separator_glyph_draws(
            font,
            crate::menu::window_painters::SEPARATOR_GLYPH_SLASH,
            (cx + 0x54, mp_y),
            MENU_TEXT_WHITE,
        ));
    }

    // Spell list page: header + rows.
    let (lx, ly) = list_pen;
    out.extend(list_page_header_draws(
        font,
        view.page,
        view.pages,
        list_pen,
        view.columns,
    ));
    let row_ink = match view.phase {
        PauseMagicPhase::Caster => MENU_TEXT_WHITE,
        PauseMagicPhase::List => MENU_TEXT_GREY,
    };
    let shown = PAUSE_LIST_VISIBLE_ROWS * usize::from(view.columns.max(1));
    for (i, row) in view.rows.iter().take(shown).enumerate() {
        let (lx, y) = list_row_pen((lx, ly), i);
        if view.text_cursor && view.phase == PauseMagicPhase::List && i == view.list_cursor as usize
        {
            str_at(&mut out, ">", lx - 8, y, MENU_TEXT_GOLD);
        }
        out.extend(spell_name_draws(
            font,
            row.name,
            row.icon,
            row.ra_seru,
            (lx + 0x0c, y),
            row.ink.map(menu_ink_color).unwrap_or(row_ink),
        ));
    }

    // PORT: FUN_801d2e74 (item/spell description info window)
    // Info window.
    if let Some(info) = &view.info {
        let (ix, iy) = info_pen;
        out.extend(spell_name_draws(
            font,
            info.name,
            info.icon,
            info.ra_seru,
            (ix, iy),
            MENU_TEXT_GOLD,
        ));
        str_at(
            &mut out,
            &spell_level_text(info.level),
            ix + 0x78,
            iy,
            MENU_TEXT_GOLD,
        );
        for (k, line) in info.desc.split('\n').take(2).enumerate() {
            str_at(
                &mut out,
                line,
                ix,
                iy + 0x0e + k as i32 * 0x0e,
                MENU_TEXT_WHITE,
            );
        }
        str_at(
            &mut out,
            crate::menu::window_painters::pool_label(labels, MenuLabel::MpUsed, "MP Used"),
            ix + 0x18,
            iy + 0x2a,
            MENU_TEXT_GREEN,
        );
        out.extend(num_field_draws(
            font,
            info.mp_cost as u64,
            ix + 0x74,
            iy + 0x2a,
            3,
            MENU_TEXT_GREEN,
        ));
    }
    out
}

/// Build the Magic screen's [`SpriteDraw`]s: the pointing-hand cursor in
/// the focused window, the caster blocks' LV / MP label tags (the same
/// row-1 UI-icon records the status page uses) and the page-turn arrows.
///
/// Hand placements: caster blocks at `(X, Y + 1 + block*0x23)` (the
/// `FUN_801D2C98` cursor call), list rows at `(X-0xC, rowY)`. Label tags:
/// LV at `(X+0x60, Yb+2)`, MP at `(X+0x24, Yb+0x10)` per block.
///
/// PORT: FUN_801d2c98 (caster hand + label placement). REF: FUN_8002b994.
#[allow(clippy::too_many_arguments)]
pub fn magic_screen_sprites_for(
    rects: &SaveMenuAtlasRects,
    n_casters: usize,
    phase: PauseMagicPhase,
    caster_cursor: u8,
    list_cursor: u8,
    pages: (u16, u16),
    arrows: bool,
    caster_pen: (i32, i32),
    list_pen: (i32, i32),
    cols: u8,
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<SpriteDraw> {
    let mut out = Vec::new();
    let (cx, cy) = caster_pen;
    for i in 0..n_casters {
        let yb = cy + 1 + i as i32 * MAGIC_CASTER_BLOCK_PITCH;
        push_stage_sprite(
            &mut out,
            rects.label_lv,
            (cx + 0x60, yb + 2),
            stage_origin,
            stage_scale,
        );
        push_stage_sprite(
            &mut out,
            rects.label_mp,
            (cx + 0x24, yb + 0x10),
            stage_origin,
            stage_scale,
        );
    }
    match phase {
        PauseMagicPhase::Caster => {
            push_stage_sprite(
                &mut out,
                rects.cursor,
                (cx, cy + 1 + caster_cursor as i32 * MAGIC_CASTER_BLOCK_PITCH),
                stage_origin,
                stage_scale,
            );
        }
        PauseMagicPhase::List => {
            // The caster window keeps its hand (`menu_spell_list_conc_retail`).
            push_stage_sprite(
                &mut out,
                rects.cursor,
                (cx, cy + 1 + caster_cursor as i32 * MAGIC_CASTER_BLOCK_PITCH),
                stage_origin,
                stage_scale,
            );
            push_stage_sprite(
                &mut out,
                rects.cursor,
                list_hand_pos(list_pen, list_cursor),
                stage_origin,
                stage_scale,
            );
        }
    }
    out.extend(page_arrow_sprites(
        rects,
        pages,
        arrows,
        list_pen,
        cols,
        stage_origin,
        stage_scale,
    ));
    out
}

/// List-window hand-cursor stage position: `(X-0xC, Y+0xC + row*0xE)`.
pub(crate) fn list_hand_pos(list_pen: (i32, i32), row: u8) -> (i32, i32) {
    // The list kernel's `FUN_8002B994(0, mode, X - 6, rowY)` (`0x80032FB4`);
    // the idle bob is the host's (`bob_pause_hands`). A row past the first
    // column stands in its own column ([`list_row_pen`]).
    let (x, y) = list_row_pen(list_pen, usize::from(row));
    (x - 6, y)
}

/// The page triangles' fallback when the font carries no sprite cells: the
/// 16x16 atlas pager cells with the triangle centred, so 4 px left of / above
/// the kernel's 8x8 spot ([`list_page_arrow_spot`]). Drawn only through
/// `gate` (the list has the pad and the blink is on).
#[allow(clippy::too_many_arguments)]
pub(crate) fn page_arrow_sprites(
    rects: &SaveMenuAtlasRects,
    (page, pages): (u16, u16),
    gate: bool,
    list_pen: (i32, i32),
    cols: u8,
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<SpriteDraw> {
    let mut out = Vec::new();
    if !gate {
        return out;
    }
    let (right, left) = list_page_arrow_spots(list_pen, cols);
    if page < pages {
        push_stage_sprite(
            &mut out,
            rects.pager_right,
            (right.0 - 4, right.1 - 4),
            stage_origin,
            stage_scale,
        );
    }
    if page > 1 {
        push_stage_sprite(
            &mut out,
            rects.pager_left,
            (left.0 - 4, left.1 - 4),
            stage_origin,
            stage_scale,
        );
    }
    out
}

/// The kernel's two 8x8 page-triangle spots, right then left, off its node
/// rect `(WX, WY, w, h)` (`+0xA..+0x10`): ICO `0x28` at `(WX + w + 4, WY +
/// (h >> 1) - 3)` and ICO `0x27` at `(WX - 0xC, ..)` (`0x80032FE4..0x8003304C`;
/// the height is halved as a signed halfword, `sll 16; sra 17`).
pub fn list_page_arrow_seats((wx, wy, w, h): (i32, i32, i32, i32)) -> ((i32, i32), (i32, i32)) {
    let y = wy + (i32::from(h as i16) >> 1) - 3;
    ((wx + w + 4, y), (wx - 0xC, y))
}

/// The pause lists' node rect off their window pen: the live list rect stands
/// `(2, 5)` off the pen and measures `0x80 x 0xAC`, so the triangles land at
/// `(X + 0x86, Y + 0x58)` and `(X - 0xA, Y + 0x58)`, measured on
/// `menu_equip_candidates_conc_retail`.
pub(crate) fn pause_list_node((lx, ly): (i32, i32), cols: u8) -> (i32, i32, i32, i32) {
    (lx + 2, ly + 5, 0x80 + list_columns_extra_w(cols), 0xAC)
}

/// The pause lists' triangle spots, [`list_page_arrow_seats`] on
/// [`pause_list_node`].
pub(crate) fn list_page_arrow_spots(list_pen: (i32, i32), cols: u8) -> ((i32, i32), (i32, i32)) {
    list_page_arrow_seats(pause_list_node(list_pen, cols))
}

/// The page triangles as retail draws them, the font's 8x8 ICO `0x27` / `0x28`
/// cells, when it carries them; empty otherwise, and [`page_arrow_sprites`]
/// stands in. `gate` is the kernel's: `beq s4,zero` (mode 1, the list has the
/// pad) and the frame word's blink at `0x80032FC0`.
pub(crate) fn list_page_arrow_draws(
    font: &legaia_font::Font,
    pages: (u16, u16),
    gate: bool,
    list_pen: (i32, i32),
    cols: u8,
) -> Vec<TextDraw> {
    list_page_arrow_draws_at(font, pages, gate, pause_list_node(list_pen, cols))
}

/// [`list_page_arrow_draws`] on the kernel's node rect `(WX, WY, w, h)`: the
/// next-page triangle while a page follows (`top + visible < count`), the
/// previous-page one past the first page (`top > 0`), for a page-aligned top.
///
/// PORT: FUN_80032A44 (page triangles, `0x80032FB8..0x8003304C`)
pub fn list_page_arrow_draws_at(
    font: &legaia_font::Font,
    (page, pages): (u16, u16),
    gate: bool,
    node: (i32, i32, i32, i32),
) -> Vec<TextDraw> {
    let mut out = Vec::new();
    if !gate {
        return out;
    }
    let (right, left) = list_page_arrow_seats(node);
    let mut tri = |id: u16, at: (i32, i32)| {
        if let Some(c) = font.sprite_cell(id) {
            out.push(TextDraw {
                dst: (at.0, at.1, c.w, c.h),
                src: (c.atlas_x, c.atlas_y, c.w, c.h),
                color: [1.0, 1.0, 1.0, 1.0],
            });
        }
    };
    if page < pages {
        tri(legaia_font::sprite_cell_ids::PAGE_NEXT, right);
    }
    if page > 1 {
        tri(legaia_font::sprite_cell_ids::PAGE_PREV, left);
    }
    out
}

/// Push one atlas sprite at a 320x240 stage position, mapped into surface
/// pixels with the shared stage transform (matching
/// [`crate::menu_window_chrome_draws_for`]).
pub(crate) fn push_stage_sprite(
    out: &mut Vec<SpriteDraw>,
    src: (u32, u32, u32, u32),
    stage_pos: (i32, i32),
    stage_origin: (i32, i32),
    stage_scale: u32,
) {
    let scale = stage_scale.max(1) as i32;
    let (_, _, w, h) = src;
    out.push(SpriteDraw {
        dst: (
            stage_origin.0 + stage_pos.0 * scale,
            stage_origin.1 + stage_pos.1 * scale,
            w * stage_scale,
            h * stage_scale,
        ),
        src,
        color: [1.0, 1.0, 1.0, 1.0],
    });
}

#[cfg(test)]
mod pause_list_tests {
    use super::*;
    use crate::MENU_TEXT_ORANGE;

    /// Minimal [`SaveMenuAtlasRects`] for placement tests - only the
    /// sprite sources these builders touch carry their byte-pinned
    /// sizes; everything else is zeroed.
    fn test_rects() -> SaveMenuAtlasRects {
        let z = (0, 0, 0, 0);
        SaveMenuAtlasRects {
            class0_dark: None,
            panel_tl: z,
            panel_tr: z,
            panel_bl: z,
            panel_br: z,
            panel_top: z,
            panel_bot: z,
            panel_left: z,
            panel_right: z,
            slot1: z,
            slot2: z,
            cursor: (152, 64, 16, 16),
            panel_interior: z,
            panel_filigree: z,
            label_lv: (40, 232, 16, 10),
            label_hp: z,
            label_mp: (80, 232, 16, 10),
            icon_money: z,
            label_time: z,
            label_coin: z,
            label_max_hp: z,
            label_max_mp: z,
            gauge_cap: z,
            gauge_trough: z,
            gauge_box: z,
            gauge_tip: z,
            gauge_digits: z,
            gauge_100: z,
            gauge_fill: z,
            dialog_fill: z,
            icon_weapon: z,
            icon_helmet: z,
            icon_armor: z,
            icon_boot: z,
            icon_goods: z,
            icon_worn: z,
            pager_left: (104, 232, 16, 16),
            pager_right: (124, 232, 16, 16),
            tab_cap_l: z,
            tab_body: z,
            tab_cap_r: z,
            atr_icons: [z; 3],
            load_empty_frame: None,
            load_used_frame: None,
            save_icons: [None; 16],
            battle: None,
        }
    }

    fn draw_at(draws: &[TextDraw], x: i32, y: i32) -> bool {
        draws.iter().any(|d| d.dst.0 == x && d.dst.1 == y)
    }

    fn items_view<'a>(rows: &'a [PauseItemsRow<'a>], phase: PauseItemsPhase) -> PauseItemsView<'a> {
        PauseItemsView {
            arrows_blink: true,
            rows,
            page: 1,
            pages: 6,
            phase,
            command_cursor: 0,
            list_cursor: 0,
            columns: 1,
            bag_empty: false,
            info: None,
            text_cursor: false,
        }
    }

    /// Command rows sit at the FUN_801d0d18 pens: `(X+0x14, Y + row*0xE)`.
    #[test]
    fn items_command_rows_at_pinned_pens() {
        let font = legaia_font::synthetic_for_tests();
        let rows = [];
        let draws = items_screen_draws_for_with(
            &font,
            None,
            &items_view(&rows, PauseItemsPhase::Command),
            (32, 44),
            (174, 22),
            (14, 108),
        );
        assert!(draw_at(&draws, 32 + 0x14, 44)); // Use
        assert!(draw_at(&draws, 32 + 0x14, 44 + 0x0e)); // Throw Out
        assert!(draw_at(&draws, 32 + 0x14, 44 + 0x1c)); // Arrange
    }

    /// List rows: name pen at `X+0xC`, first row at `Y+0xC`, 0xE pitch,
    /// count cells right-aligned in the 2-digit field at `X+0x74`.
    #[test]
    fn items_list_rows_at_pinned_pens() {
        let font = legaia_font::synthetic_for_tests();
        let rows = [
            PauseItemsRow {
                name: "Medicine",
                count: Some(15),
                ink: None,
            },
            PauseItemsRow {
                name: "Antidote",
                count: Some(1),
                ink: None,
            },
        ];
        let draws = items_screen_draws_for_with(
            &font,
            None,
            &items_view(&rows, PauseItemsPhase::Command),
            (32, 44),
            (174, 22),
            (14, 108),
        );
        assert!(draw_at(&draws, 174 + 0x0c, 22 + 0x0c));
        assert!(draw_at(&draws, 174 + 0x0c, 22 + 0x0c + 0x0e));
        // "15" fills both 8-px cells of the count field.
        assert!(draw_at(&draws, 174 + 0x74, 22 + 0x0c));
        assert!(draw_at(&draws, 174 + 0x74 + 8, 22 + 0x0c));
        // "1" right-aligns into the second cell only.
        assert!(draw_at(&draws, 174 + 0x74 + 8, 22 + 0x0c + 0x0e));
        assert!(!draw_at(&draws, 174 + 0x74, 22 + 0x0c + 0x0e));
    }

    /// A row carrying its staged ink draws in it, count cells included; a
    /// row without one keeps the phase ink. A count-less row draws no count
    /// cells.
    #[test]
    fn items_list_rows_take_their_staged_ink() {
        let font = legaia_font::synthetic_for_tests();
        let rows = [
            PauseItemsRow {
                name: "Medicine",
                count: Some(15),
                ink: Some(7),
            },
            PauseItemsRow {
                name: "Key",
                count: Some(1),
                ink: Some(0),
            },
            PauseItemsRow {
                name: "Tail",
                count: Some(2),
                ink: Some(1),
            },
            PauseItemsRow {
                name: "Rim Elm",
                count: None,
                ink: None,
            },
        ];
        let draws = items_screen_draws_for_with(
            &font,
            None,
            &items_view(&rows, PauseItemsPhase::List),
            (32, 44),
            (174, 22),
            (14, 108),
        );
        let ink_at = |x: i32, y: i32| {
            draws
                .iter()
                .find(|d| d.dst.0 == x && d.dst.1 == y)
                .map(|d| d.color)
        };
        let y0 = 22 + 0x0c;
        assert_eq!(ink_at(174 + 0x0c, y0), Some(MENU_TEXT_WHITE));
        assert_eq!(ink_at(174 + 0x74 + 8, y0), Some(MENU_TEXT_WHITE));
        assert_eq!(ink_at(174 + 0x0c, y0 + 0x0e), Some(MENU_TEXT_GREY));
        assert_eq!(ink_at(174 + 0x0c, y0 + 0x1c), Some(MENU_TEXT_BLUE));
        assert_eq!(ink_at(174 + 0x0c, y0 + 0x2a), Some(MENU_TEXT_GREY));
        assert!(!draw_at(&draws, 174 + 0x74 + 8, y0 + 0x2a));
    }

    /// Without staged inks the list page drops from staging-7 white to
    /// staging-0 grey when the hand enters it.
    #[test]
    fn items_list_ink_follows_focus_phase() {
        let font = legaia_font::synthetic_for_tests();
        let rows = [PauseItemsRow {
            name: "Medicine",
            count: Some(15),
            ink: None,
        }];
        let white = items_screen_draws_for_with(
            &font,
            None,
            &items_view(&rows, PauseItemsPhase::Command),
            (32, 44),
            (174, 22),
            (14, 108),
        );
        let grey = items_screen_draws_for_with(
            &font,
            None,
            &items_view(&rows, PauseItemsPhase::List),
            (32, 44),
            (174, 22),
            (14, 108),
        );
        let row_y = 22 + 0x0c;
        let ink_of = |draws: &[TextDraw]| {
            draws
                .iter()
                .find(|d| d.dst.1 == row_y && d.dst.0 >= 174)
                .map(|d| d.color)
                .unwrap()
        };
        assert_eq!(ink_of(&white), MENU_TEXT_WHITE);
        assert_eq!(ink_of(&grey), MENU_TEXT_GREY);
    }

    /// Empty bag greys the command rows (the FUN_801d0d18 bag scan).
    #[test]
    fn items_empty_bag_greys_commands() {
        let font = legaia_font::synthetic_for_tests();
        let rows = [];
        let mut view = items_view(&rows, PauseItemsPhase::Command);
        view.bag_empty = true;
        let draws = items_screen_draws_for_with(&font, None, &view, (32, 44), (174, 22), (14, 108));
        let use_ink = draws
            .iter()
            .find(|d| d.dst.0 >= 32 + 0x14 && d.dst.1 == 44)
            .map(|d| d.color)
            .unwrap();
        assert_eq!(use_ink, MENU_TEXT_GREY);
    }

    /// Info window: name/count gold at the FUN_801dcb60 pens, passive
    /// lines land in the extra widget box at `+0x38 / +0x48`.
    #[test]
    fn items_info_window_at_pinned_pens() {
        let font = legaia_font::synthetic_for_tests();
        let rows = [];
        let mut view = items_view(&rows, PauseItemsPhase::List);
        view.info = Some(PauseItemInfo {
            detail: None,
            scope: None,
            name: "Medicine",
            count: 15,
            desc: "Cure all status. Ally.",
            passive: Some(("Auto block", "Guards sometimes")),
        });
        let draws = items_screen_draws_for_with(&font, None, &view, (32, 44), (174, 22), (14, 108));
        assert!(draw_at(&draws, 14, 108)); // name
        assert!(draw_at(&draws, 14 + 0x7c, 108)); // count first cell
        assert!(draw_at(&draws, 14, 108 + 0x10)); // description
        assert!(draw_at(&draws, 14, 108 + 0x38)); // passive line 1
        assert!(draw_at(&draws, 14, 108 + 0x48)); // passive line 2
        let name_ink = draws
            .iter()
            .find(|d| d.dst.0 == 14 && d.dst.1 == 108)
            .map(|d| d.color)
            .unwrap();
        assert_eq!(name_ink, MENU_TEXT_GOLD);
    }

    fn magic_view<'a>(
        casters: &'a [PauseMagicCaster<'a>],
        rows: &'a [PauseMagicRow<'a>],
        phase: PauseMagicPhase,
    ) -> PauseMagicView<'a> {
        PauseMagicView {
            arrows_blink: true,
            casters,
            rows,
            page: 1,
            pages: 1,
            phase,
            caster_cursor: 0,
            list_cursor: 0,
            columns: 1,
            info: None,
            label_icons: false,
            text_cursor: false,
        }
    }

    /// Caster blocks step at the FUN_801d2c98 pitch 0x23 with the pinned
    /// member-row pens; MP numbers take the tier ink, the slash stays
    /// white.
    #[test]
    fn magic_caster_blocks_at_pinned_pens() {
        let font = legaia_font::synthetic_for_tests();
        let casters = [
            PauseMagicCaster {
                name: "Vahn",
                level: 37,
                mp: 398,
                mp_max: 398,
            },
            PauseMagicCaster {
                name: "Noa",
                level: 37,
                mp: 50,
                mp_max: 435,
            },
        ];
        let draws = magic_screen_draws_for_with(
            &font,
            None,
            &magic_view(&casters, &[], PauseMagicPhase::Caster),
            (14, 40),
            (174, 22),
            (14, 152),
        );
        let yb0 = 40 + 1;
        let yb1 = yb0 + 0x23;
        assert!(draw_at(&draws, 14 + 0x14, yb0)); // Vahn
        assert!(draw_at(&draws, 14 + 0x14, yb1)); // Noa
        assert!(draw_at(&draws, 14 + 0x54, yb0 + 0x0e)); // slash
        // Full-MP member draws white; quarter-tank member drops to the
        // orange tier (menu_mp_ink).
        let num_ink = |y: i32| {
            draws
                .iter()
                .find(|d| d.dst.0 >= 14 + 0x34 && d.dst.0 < 14 + 0x54 && d.dst.1 == y)
                .map(|d| d.color)
                .unwrap()
        };
        assert_eq!(num_ink(yb0 + 0x0e), MENU_TEXT_WHITE);
        assert_eq!(num_ink(yb1 + 0x0e), MENU_TEXT_ORANGE);
    }

    /// Without escape sprites a spell row leaves the plate's place empty:
    /// regular names at `X+0xC+25`, Ra-Seru names at `X+0xC+33`.
    #[test]
    fn magic_list_rows_leave_icon_gap() {
        let font = legaia_font::synthetic_for_tests();
        let rows = [
            PauseMagicRow {
                name: "Mushura",
                ra_seru: false,
                icon: Some(0x18),
                ink: None,
            },
            PauseMagicRow {
                name: "Meta",
                ra_seru: true,
                icon: Some(0x1D),
                ink: None,
            },
        ];
        let draws = magic_screen_draws_for_with(
            &font,
            None,
            &magic_view(&[], &rows, PauseMagicPhase::List),
            (14, 40),
            (174, 22),
            (14, 152),
        );
        let y0 = 22 + 0x0c;
        assert!(draw_at(&draws, 174 + 0x0c + SPELL_ICON_ADVANCE, y0));
        assert!(draw_at(
            &draws,
            174 + 0x0c + SPELL_ICON_ADVANCE_RA_SERU,
            y0 + 0x0e
        ));
    }

    /// With the menu sprite cells attached, the list's PAGE header is the
    /// kernel's sprite header off the window's right edge: tag at
    /// `(WX + W - 0x38, WY - 2)`, digits from `WX + W - 0x20`. The columns
    /// are the ones a `sol_to_karisto_worldmap` Magic-screen capture shows
    /// (tag ink from x 251, page digit 282, slash 288, total 302).
    #[test]
    fn list_page_header_uses_the_sprite_cells_when_attached() {
        use legaia_font::{SpriteCellSrc, sprite_cell_ids as ids};
        let cell = |id: u16, w: u32| SpriteCellSrc {
            id,
            w,
            h: 8,
            rgba: vec![0xFF; (w * 8 * 4) as usize],
        };
        let mut cells = vec![cell(ids::PAGE_TAG, 24), cell(ids::PAGE_SLASH, 6)];
        cells.extend((0..10).map(|d| cell(ids::PAGE_DIGIT + d, 6)));
        let font = legaia_font::synthetic_for_tests().with_sprite_cells(&cells);
        let rows = [PauseMagicRow {
            name: "Gimard",
            ra_seru: false,
            icon: None,
            ink: None,
        }];
        let draws = magic_screen_draws_for_with(
            &font,
            None,
            &magic_view(&[], &rows, PauseMagicPhase::List),
            (14, 40),
            (174, 22),
            (14, 152),
        );
        let at = |x: i32, w: u32| draws.iter().any(|d| d.dst == (x, 20, w, 8));
        assert!(at(250, 24), "PAGE tag");
        assert!(at(280, 6), "current page ones digit");
        assert!(at(287, 6), "slash");
        assert!(at(300, 6), "page total ones digit");
    }

    /// A font with a plate sprite at escape operand `op` (`w` wide, the
    /// table advance equal to the width, as every plate's record has it).
    fn font_with_plate(op: u8, w: u32) -> legaia_font::Font {
        use legaia_font::escape_icons::{EscapeIcon, EscapeIcons};
        let mut icons = vec![None; op as usize + 1];
        icons[op as usize] = Some(EscapeIcon {
            index: op,
            w,
            h: 12,
            y_offset: 0,
            advance: w as u8,
            rgba: vec![0xFF; (w * 12 * 4) as usize],
        });
        legaia_font::synthetic_for_tests().with_escape_icons(&EscapeIcons { icons })
    }

    /// With the sprites attached, the row is retail's raw name string
    /// through `FUN_80036888`: the plate untinted at the row pen, the name
    /// one table width plus a space further on, in the row ink.
    #[test]
    fn magic_list_rows_draw_the_element_plate() {
        let font = font_with_plate(0x1D, 28);
        let rows = [PauseMagicRow {
            name: "Meta",
            ra_seru: true,
            icon: Some(0x1D),
            ink: None,
        }];
        let draws = magic_screen_draws_for_with(
            &font,
            None,
            &magic_view(&[], &rows, PauseMagicPhase::List),
            (14, 40),
            (174, 22),
            (14, 152),
        );
        let y0 = 22 + 0x0c;
        let plate = draws
            .iter()
            .find(|d| d.dst.2 == 28 && d.dst.1 == y0)
            .expect("the winged plate draws");
        assert_eq!(plate.dst.0, 174 + 0x0c);
        assert_eq!(plate.color, [1.0, 1.0, 1.0, MENU_TEXT_GREY[3]]);
        let space = font.layout(b" ").advance_x as i32;
        // The first non-plate glyph is the space; the name follows it.
        let name = draws
            .iter()
            .filter(|d| d.dst.1 == y0 && d.dst.2 != 28)
            .nth(1)
            .expect("the name draws");
        assert_eq!(name.dst.0, 174 + 0x0c + 28 + space);
        assert_eq!(name.color, MENU_TEXT_GREY);
    }

    /// The info window's name carries the same plate at the window pen.
    #[test]
    fn magic_info_name_draws_the_element_plate() {
        let font = font_with_plate(0x18, 20);
        let mut view = magic_view(&[], &[], PauseMagicPhase::List);
        view.info = Some(PauseMagicInfo {
            name: "Mushura",
            icon: Some(0x18),
            ra_seru: false,
            level: 1,
            desc: "",
            mp_cost: 60,
        });
        let draws = magic_screen_draws_for_with(&font, None, &view, (14, 40), (174, 22), (14, 152));
        assert!(
            draws
                .iter()
                .any(|d| d.dst.2 == 20 && d.dst.0 == 14 && d.dst.1 == 152)
        );
    }

    /// Info window: gold name + level, white description lines at the
    /// 0xE pitch, green "MP Used" + cost at the FUN_801d2e74 pens.
    #[test]
    fn magic_info_window_at_pinned_pens() {
        let font = legaia_font::synthetic_for_tests();
        let mut view = magic_view(&[], &[], PauseMagicPhase::List);
        view.info = Some(PauseMagicInfo {
            name: "Mushura",
            icon: Some(0x18),
            ra_seru: false,
            level: 1,
            desc: "Crazy Driver\nAttack enemies.",
            mp_cost: 60,
        });
        let draws = magic_screen_draws_for_with(&font, None, &view, (14, 40), (174, 22), (14, 152));
        assert!(draw_at(&draws, 14 + SPELL_ICON_ADVANCE, 152)); // name
        assert!(draw_at(&draws, 14 + 0x78, 152)); // Lv1
        assert!(draw_at(&draws, 14, 152 + 0x0e)); // desc line 1
        assert!(draw_at(&draws, 14, 152 + 0x1c)); // desc line 2
        assert!(draw_at(&draws, 14 + 0x18, 152 + 0x2a)); // MP Used
        let cost_ink = draws
            .iter()
            .find(|d| d.dst.0 >= 14 + 0x74 && d.dst.1 == 152 + 0x2a)
            .map(|d| d.color)
            .unwrap();
        assert_eq!(cost_ink, MENU_TEXT_GREEN);
    }

    /// Throw Out confirm window (FUN_801D1B20): name at the content
    /// origin, count right of the name, "Throw out?" at `(X+6, Y+0xE)`,
    /// Yes / No teal at `X+0x3C` on rows `Y+0x1C` / `Y+0x2A`, hand at
    /// `X+0x28` on the focused row.
    #[test]
    fn throw_confirm_draws_at_pinned_pens() {
        let font = legaia_font::synthetic_for_tests();
        let (wx, wy) = (14, 38);
        let view = PauseThrowConfirmView {
            name: "Medicine",
            count: 12,
            cursor: 1,
            text_cursor: true,
            prompt: ["About", "Drop?"],
            choices: ["Y", "N"],
        };
        let draws = items_throw_confirm_draws_for(&font, &view, (wx, wy));
        assert!(draw_at(&draws, wx, wy)); // name
        assert!(draw_at(&draws, wx + 6, wy + 0x0e)); // the question
        assert!(draw_at(&draws, wx + 0x3c, wy + 0x1c)); // Yes
        assert!(draw_at(&draws, wx + 0x3c, wy + 0x2a)); // No
        // Hand cursor (ASCII stand-in) on the "No" row (retail default).
        assert!(draw_at(&draws, wx + 0x28, wy + 0x2a));
        assert!(!draw_at(&draws, wx + 0x28, wy + 0x1c));
        // Yes / No stage the retail teal ink 5.
        let yes_ink = draws
            .iter()
            .find(|d| d.dst.0 >= wx + 0x3c && d.dst.1 == wy + 0x1c)
            .map(|d| d.color)
            .unwrap();
        assert_eq!(yes_ink, super::super::system_menus::OPTIONS_INK_TEAL);
        // The count sits right of the proportional name advance: the
        // port's layout, kept on purpose over retail's off-screen seat.
        let name_w = font.layout_ascii("Medicine").advance_x as i32;
        assert!(draw_at(&draws, wx + 8 + name_w, wy));
        // Sprite variant: hand at (X+0x28, rowY) for the focused row.
        let sprites = items_throw_confirm_sprites_for(&test_rects(), 0, (wx, wy), (0, 0), 1);
        assert!(
            sprites
                .iter()
                .any(|d| d.dst.0 == wx + 0x28 && d.dst.1 == wy + 0x1c)
        );
    }

    /// Retail's seat rule: the count pen is `WX + 8 + name[0] * 12`, so on
    /// a name opening on a letter the name's row holds the name alone; a
    /// lead byte whose pen wraps back onto the screen shows both draws.
    #[test]
    fn throw_confirm_retail_seat_is_off_the_first_byte() {
        let font = legaia_font::synthetic_for_tests();
        let (wx, wy) = (14, 38);
        let view = PauseThrowConfirmView {
            name: "Medicine",
            count: 12,
            cursor: 1,
            text_cursor: false,
            prompt: ["About", "Drop?"],
            choices: ["Y", "N"],
        };
        let name_w = font.layout_ascii("Medicine").advance_x as i32;
        assert_eq!(
            throw_confirm_count_x(ThrowConfirmSeat::Retail, wx, "Medicine", name_w),
            wx + 8 + i32::from(b'M') * 12
        );
        assert_eq!(
            throw_confirm_count_x(ThrowConfirmSeat::AfterName, wx, "Medicine", name_w),
            wx + 8 + name_w
        );
        let draws =
            items_throw_confirm_draws_seated(&font, &view, (wx, wy), ThrowConfirmSeat::Retail);
        assert!(
            !draws
                .iter()
                .any(|d| d.dst.1 == wy && d.dst.0 >= wx + name_w),
            "nothing follows the name on its row"
        );
        assert!(draw_at(&draws, wx + 6, wy + 0x0e));
        // `0xAB * 12 + 8` is `2060`, `12` as the GPU reads it.
        let wrapped = PauseThrowConfirmView {
            name: "\u{AB}x",
            ..view
        };
        let draws =
            items_throw_confirm_draws_seated(&font, &wrapped, (wx, wy), ThrowConfirmSeat::Retail);
        assert!(draw_at(&draws, wx + 8 + 0xAB * 12 - 2048, wy));
    }

    /// Sprite placement: command hand at `(X, rowY)`, list hand at
    /// `(X-0xC, rowY)`; the page-right arrow draws only while more pages
    /// follow.
    #[test]
    fn sprites_follow_phase_and_pages() {
        let rects = test_rects();
        let items_cmd = items_screen_sprites_for(
            &rects,
            PauseItemsPhase::Command,
            1,
            0,
            (1, 1),
            true,
            (32, 44),
            (174, 22),
            1,
            (0, 0),
            1,
        );
        assert!(
            items_cmd
                .iter()
                .any(|d| d.dst.0 == 32 && d.dst.1 == 44 + 0x0e)
        );
        let items_list = items_screen_sprites_for(
            &rects,
            PauseItemsPhase::List,
            0,
            2,
            (1, 6),
            true,
            (32, 44),
            (174, 22),
            1,
            (0, 0),
            1,
        );
        assert!(
            items_list
                .iter()
                .any(|d| d.dst.0 == 174 - 6 && d.dst.1 == 22 + 0x0c + 2 * 0x0e)
        );
        // Page 1 of 6 -> right arrow at the pinned spot, no left arrow.
        let arrow_y = 22 + 0x58 - 4;
        assert!(
            items_list
                .iter()
                .any(|d| d.dst.0 == 174 + 0x86 - 4 && d.dst.1 == arrow_y)
        );
        assert!(!items_list.iter().any(|d| d.dst.0 == 174 - 0x0a - 4));
        // Single page -> no arrows at the arrow row besides the hand.
        assert!(!items_cmd.iter().any(|d| d.dst.1 == arrow_y));
    }

    /// The Point Card arm's two pens, straight off the `0x801d0fd8` block:
    /// the label at `WX+0x18, WY+0x41` and the 8-cell bank at
    /// `WX+0x38, WY+0x4E`, both inside the extra widget box the id-17
    /// renderer emits.
    #[test]
    fn point_card_panel_lands_in_the_extra_widget_box() {
        let font = legaia_font::Font::placeholder();
        let (bx, by, bw, bh) = ITEMS_INFO_EXTRA_BOX_RECT;
        let pen = (14, 108); // window 17's content origin
        let d = item_points_panel_draws_with(&font, None, pen, 1234);
        assert!(!d.is_empty());
        assert!(
            d.iter()
                .any(|t| (t.dst.0, t.dst.1) == (pen.0 + 0x18, pen.1 + 0x41))
        );
        // The bank is right-aligned in an 8-cell field, so its leftmost
        // glyph sits four cells in rather than at the field origin.
        let digits: Vec<i32> = d
            .iter()
            .filter(|t| t.dst.1 == pen.1 + 0x4e)
            .map(|t| t.dst.0)
            .collect();
        assert_eq!(digits.len(), 4, "1234 inks four of the eight cells");
        assert!(digits.iter().all(|x| *x >= pen.0 + 0x38));
        // Both rows live inside the extra box, which is what makes this a
        // replacement for the passive lines rather than an overdraw.
        for t in &d {
            assert!(t.dst.0 >= bx && t.dst.0 < bx + bw, "{:?}", t.dst);
            assert!(t.dst.1 >= by && t.dst.1 < by + bh, "{:?}", t.dst);
        }
    }
}
