//! Pause-menu **composition**: which windows a screen opens, which painter
//! draws each one, and in what order the frames, the content and the modals
//! land on top of each other.
//!
//! Every other module in this crate builds one panel. This one is the layer
//! above: it is the code that used to live twice - once in the native
//! `play-window`'s `window/menu_draws.rs` + `window/title_save_draws.rs`, once
//! in the browser play page's `web-play/src/play_menu.rs` - with each host
//! deciding for itself which window set a screen frames, whether a title tab
//! goes through the descriptor painter or the pinned fallback, and where a
//! modal sits in the sprite order. Two hosts assembling the same kind of list
//! is the drift shape `docs/tooling/host-drift.md` tier 7 names, and a screen
//! that is only assembled inside a binary's private module can never be
//! entered by a library test either.
//!
//! The split this module draws:
//!
//! * the **host** resolves its own assets - the disc-parsed window table, the
//!   chrome atlas band rects, the font - and projects the live `engine-core`
//!   session into the plain view structs the panel builders take;
//! * this module owns the **composition** - [`MenuRects`] (descriptor rect ->
//!   pen / frame rect, with the pinned fallback), [`stage_transform`], the
//!   per-screen window sets, the tab painter choice, the sprite ordering and
//!   the final stage scale.
//!
//! `engine-core` is deliberately *not* a dependency: `engine-render` is
//! documented as a leaf presentation crate that does not depend on the
//! simulation (`docs/subsystems/engine.md`), and it depends on this crate,
//! so a dependency here would be one there. The cost is that each
//! host still writes the session -> view projection; the benefit is that the
//! composition below is reachable from a plain library test with no disc, no
//! GPU and no host.

use crate::menu::window_painters::{
    ChoiceFlags, char_prompt_draws_for, label_list_draws_for, notify_prompt_draws_for,
    title_tab_draws_for, two_line_choice_panel_draws_for,
};
use crate::{
    ArtsEditorDrawArgs, EquipScreenView, FieldMenuPartyView, FieldMenuRowView,
    InventoryUseDrawArgs, OptionsPopupDraw, OptionsRowView, PauseItemsView, PauseMagicView,
    PauseThrowConfirmView, SaveMenuAtlasRects, SpellMenuDrawArgs, SpriteDraw, StatusPanelView,
    StatusSatelliteView, TargetPanelView, TextDraw,
};
use crate::{MenuWindowPainter, painter_at};
use legaia_game_tables::menu_pool::MenuLabel;
use legaia_game_tables::menu_windows::{MenuWindowTable, window_ids};

/// Menu-overlay descriptor id of the **spell level-up notice** window
/// (renderer `FUN_801DCCB4`, the [`MenuWindowPainter::CharPrompt`] painter).
pub const WIN_MAGIC_LEVEL_NOTICE: usize = 7;
/// The notify window - the art-learned notice a Hyper-Art book raises.
pub const WIN_ART_LEARNED_NOTICE: usize = 8;
/// The Door of Wind's destination list.
pub const WIN_WARP_LIST: usize = 11;
/// Descriptor id of the kind-`0x0D` **notice panel** (`FUN_801D6360`, the
/// [`MenuWindowPainter::LabelList`] painter), opened by menu sub-screen `4`'s
/// script `0x801E4BE0`.
pub const WIN_CONTEXT_NOTICE: usize = 6;
/// Descriptor id of the kind-`0x0D` **ready check** (`FUN_801D61B0`, the
/// [`MenuWindowPainter::TwoLineChoicePanel`] painter), opened by sub-screen
/// `3`'s script `0x801E4BD4`.
pub const WIN_CONTEXT_READY: usize = 5;

/// Window 24 - the Equip screen's item-info panel, opened by the candidate
/// step (sub-screen `0x14`, open script `0x801E4DC8`) on top of the browse
/// step's windows.
///
/// Its descriptor carries a rect byte-identical to window 17's
/// (`(14, 108, 144, 40)` on the disc) because both renderers call the same
/// shared panel `FUN_801D0F1C`; the dispatch is on the renderer VA, so the
/// id alone never decides which panel draws.
pub const WIN_EQUIP_ITEM_INFO: usize = 24;

/// Window 25 - the Equip screen's own stat-compare panel, the **other**
/// window the candidate step's open script `0x801E4DC8` names beside 24.
///
/// Its renderer `FUN_801D1290` is the one `equip_compare_panel_fields`
/// ports; it is not the shop's party-wide column (window 41,
/// `FUN_801D4C28`), and no shop script opens this id.
pub const WIN_EQUIP_COMPARE: usize = 25;

/// Content rect used for the sub-screens whose retail window sets are not
/// capture-pinned (the Tactical-Arts editor, the spell target-select
/// stand-in, the generic inventory overlay) - a near-fullscreen window on the
/// 320x240 stage.
pub const MENU_SUBWINDOW_CONTENT: (i32, i32, i32, i32) = (18, 18, 284, 200);

/// Where the widest of those screens' lines start: clear of the frame's
/// border, with as much room left of the longest one (the chain editor's
/// naming hint) as right of it.
const GENERIC_PEN: (i32, i32) = (24, 32);

/// Windows framed while the Items screen's Use flow picks a target: the
/// screen tab plus descriptor 14, the party target panel (`FUN_801D0520`).
pub const TARGET_SELECT_WINDOWS: [usize; 4] = [
    window_ids::TAB_ITEMS,
    window_ids::ITEMS_COMMAND,
    window_ids::ITEMS_INFO,
    14,
];

/// Windows framed while the Magic screen picks a target: the caster and info
/// windows stay up and descriptor 14 takes the spell list's place.
pub const MAGIC_TARGET_WINDOWS: [usize; 4] = [
    window_ids::TAB_MAGIC,
    window_ids::MAGIC_CASTER,
    window_ids::MAGIC_INFO,
    14,
];

/// Pinned content rects mirroring the disc descriptor table:
/// `(descriptor id, (x, y, w, h))`.
///
/// Each descriptor rect is the window's *content* origin/extent (the
/// `a0+0xa..+0x10` rect the retail content renderers receive); the
/// caller-drawn 9-slice frame extends 8 px past it on every side
/// ([`MenuRects::frame_rect`]).
///
/// How retail-true these numbers are, said exactly: the disc-gated
/// `legaia-game-tables` test `menu_windows_real` pins the parsed disc table against
/// its own literal list of the same rects (RAM-matched to six catalogued
/// menu-open captures). It does **not** read this constant, so the two are
/// verified separately rather than against each other - a third copy of the
/// geometry, and the reason to change one is a reason to check the other.
///
/// The four modal ids at the end (9 / 10 / 12 / 14) are the reason this table
/// is the single fallback rather than a per-call-site `if pen == (0, 0)`
/// guard. Both hosts carried that guard, and it never fired: an id absent
/// from the table falls through to [`MENU_SUBWINDOW_CONTENT`], whose origin is
/// `(18, 18)` and not `(0, 0)`, so a disc-less run drew the throw-out prompt,
/// the two Use confirms and the party target panel at the near-fullscreen
/// origin instead of at their own pinned rects.
#[rustfmt::skip]
pub const MENU_WINDOW_FALLBACK: [(usize, (i32, i32, i32, i32)); 30] = [
    (window_ids::TAB_ITEMS, (16, 12, 60, 12)),
    (window_ids::TAB_MAGIC, (16, 12, 60, 12)),
    (window_ids::ITEMS_COMMAND, (32, 44, 80, 38)),
    (window_ids::ITEMS_LIST, (174, 22, 132, 182)),
    (window_ids::ITEMS_INFO, (14, 108, 144, 40)),
    (window_ids::MAGIC_LIST, (174, 22, 132, 182)),
    (window_ids::MAGIC_CASTER, (14, 40, 144, 96)),
    (window_ids::MAGIC_INFO, (14, 152, 144, 52)),
    (window_ids::TAB_EQUIP, (16, 12, 60, 12)),
    (window_ids::TAB_STATUS, (12, 12, 60, 12)),
    (window_ids::TAB_OPTIONS, (16, 12, 60, 12)),
    (window_ids::EQUIP_PARTY, (14, 42, 80, 38)),
    (window_ids::EQUIP_MAIN, (14, 96, 292, 108)),
    (window_ids::EQUIP_LIST, (174, 22, 132, 182)),
    (window_ids::STATUS_PARTY_LIST, (14, 38, 60, 38)),
    (window_ids::STATUS_CONDITION, (14, 92, 60, 10)),
    (window_ids::STATUS_MAIN, (90, 16, 218, 188)),
    (window_ids::STATUS_SUMMARY, (14, 134, 60, 70)),
    (window_ids::OPTIONS_MAIN, (24, 40, 256, 148)),
    // The options value popup's descriptor x/w (y/h are stamped per open -
    // see the host's `options_popup_rect`).
    (window_ids::OPTIONS_POPUP, (170, 132, 128, 36)),
    (window_ids::TOP_MONEY_TIME, (24, 178, 104, 24)),
    (window_ids::TOP_COMMAND_LIST, (24, 24, 104, 94)),
    (window_ids::TOP_INFO_PANEL, (144, 24, 152, 180)),
    (9, crate::ITEMS_THROW_CONFIRM_RECT),
    (10, crate::ITEMS_USE_CONFIRM_1LINE_RECT),
    (12, crate::ITEMS_USE_CONFIRM_2LINE_RECT),
    (WIN_WARP_LIST, (174, 22, 132, 182)),
    (14, crate::TARGET_PANEL_RECT),
    // Window 24 - the Equip screen's item-info panel. Byte-identical to
    // window 17's rect on the disc, because both renderers call the same
    // shared panel.
    (WIN_EQUIP_ITEM_INFO, (14, 108, 144, 40)),
    // Window 25 - the candidate step's stat-compare panel. It sits over the
    // browse step's party window, which the step no longer needs.
    (WIN_EQUIP_COMPARE, (14, 40, 144, 52)),
];

/// Window ids the live-origin overlay covers (the descriptor table holds 52).
pub const LIVE_WINDOW_SLOTS: usize = 64;

/// Each window's live origin on the overlay's window list, by descriptor id:
/// where the window walker has slid it this frame, `None` for a window that
/// is not on the list.
pub type LiveWindowOrigins = [Option<(i32, i32)>; LIVE_WINDOW_SLOTS];

/// Descriptor-rect resolver: the disc-parsed menu-overlay window table when
/// the host has one, else the pinned mirror in [`MENU_WINDOW_FALLBACK`],
/// moved to the window's live origin when the host hands the window list's
/// positions over ([`Self::with_live_origins`]).
#[derive(Clone, Copy, Default)]
pub struct MenuRects<'a> {
    table: Option<&'a MenuWindowTable>,
    live: Option<LiveWindowOrigins>,
    /// Columns the Items and Magic list windows show (`0` / `1` = retail;
    /// [`Self::with_list_columns`]).
    list_columns: u8,
    /// Goods slots a character has ([`Self::with_goods_slots`]).
    goods_slots: u8,
    /// [`Self::with_layout_placed`].
    placed: bool,
    /// [`Self::with_notice`].
    notice: Option<usize>,
    /// [`Self::with_options_popup`].
    popup: Option<(i32, i32)>,
}

impl<'a> MenuRects<'a> {
    /// Wrap a host's parsed table (or its absence).
    pub fn new(table: Option<&'a MenuWindowTable>) -> Self {
        MenuRects {
            table,
            live: None,
            list_columns: 1,
            goods_slots: 3,
            placed: false,
            notice: None,
            popup: None,
        }
    }

    /// Draw each window at its live origin on the window list: retail draws
    /// a window where the walker's motion pass `FUN_80031AE4` left it, so a
    /// window that a screen change opens slides in from its park over twelve
    /// frames (and one it closes slides out) before it stands on its
    /// descriptor's home. A window off the list keeps its descriptor rect.
    pub fn with_live_origins(mut self, live: Option<LiveWindowOrigins>) -> Self {
        self.live = live;
        self
    }

    /// Tell the composition the UI layout moves these windows
    /// (`ui_layout::places_windows` for the menu). A window over the screen
    /// then stands apart from the windows under it, so the text under it is
    /// left whole and cut where the layout puts it ([`occlude_placed`]).
    pub fn with_layout_placed(mut self, placed: bool) -> Self {
        self.placed = placed;
        self
    }

    /// Whether the layout moves the windows and the window list has them.
    pub fn layout_placed(&self) -> bool {
        self.placed && self.live.is_some()
    }

    /// The notice the menu runtime holds over the screen this frame
    /// ([`WIN_MAGIC_LEVEL_NOTICE`], [`WIN_ART_LEARNED_NOTICE`]). A notice the
    /// window list is `closing` stands where the walker has carried it.
    pub fn with_notice(mut self, notice: Option<usize>, closing: &[(usize, (i32, i32))]) -> Self {
        self.notice = notice;
        if let (Some(id), Some(live)) = (notice, self.live.as_mut())
            && let Some(&(_, at)) = closing.iter().find(|c| c.0 == id)
        {
            live[id] = Some(at);
        }
        self
    }

    /// The Options value popup's `(y, h)` as its last open stamped them:
    /// retail writes both into window 47's descriptor on the confirm, so the
    /// table's own are never the drawn ones.
    pub fn with_options_popup(mut self, stamped: Option<(i32, i32)>) -> Self {
        self.popup = stamped;
        self
    }

    /// Show the Items and Magic list windows (ids 15 and 18) `cols` columns
    /// wide: each column one of the list kernel's 12-row pages, the window
    /// widened by [`crate::LIST_COLUMN_STRIDE`] a column past the first. An
    /// enhancement of the widescreen UI layout (the host asks
    /// `ui_layout::pause_list_columns` how many fit); `1` is retail's window.
    pub fn with_list_columns(mut self, cols: u8) -> Self {
        self.list_columns = cols.max(1);
        self
    }

    /// Lay the Equip screen out for characters with `slots` Goods slots
    /// ([`crate::EquipMainLayout`]): three, the default, is retail's window.
    pub fn with_goods_slots(mut self, slots: usize) -> Self {
        self.goods_slots = slots.min(5) as u8;
        self
    }

    /// The Equip main window's layout for [`Self::with_goods_slots`].
    pub fn equip_layout(&self) -> crate::EquipMainLayout {
        crate::EquipMainLayout::for_goods(self.goods_slots)
    }

    /// The columns [`Self::with_list_columns`] set (1 by default).
    pub fn list_columns(&self) -> u8 {
        self.list_columns.max(1)
    }

    /// How many columns (up to `max`) the Items and Magic list windows take
    /// under `preset` on `frame`: the most for which both screens - their
    /// descriptor windows (`ITEMS_SCREEN_WINDOWS` with the info window's
    /// widget box, `MAGIC_SCREEN_WINDOWS`) with the list grown - still fit
    /// the layout's frame apart ([`crate::ui_layout::windows_fit`]). `1`
    /// under Original, always.
    pub fn fitting_list_columns(
        &self,
        preset: legaia_engine_camera::widescreen::UiLayoutPreset,
        frame: &crate::ui_layout::LayoutFrame,
        max: u8,
    ) -> u8 {
        use legaia_engine_camera::widescreen::UiLayoutPreset;
        use legaia_game_tables::menu_windows::{ITEMS_SCREEN_WINDOWS, MAGIC_SCREEN_WINDOWS};
        if preset == UiLayoutPreset::Original || !frame.is_wide() {
            return 1;
        }
        let border = |(x, y, w, h): (i32, i32, i32, i32)| [x - 8, y - 8, w + 16, h + 16];
        (2..=max.max(1))
            .rev()
            .find(|&cols| {
                let rects = self.with_list_columns(cols);
                let items: Vec<[i32; 4]> = ITEMS_SCREEN_WINDOWS
                    .iter()
                    .map(|&id| border(rects.home_rect(id)))
                    .chain(std::iter::once(border(crate::items_info_extra_box_rect({
                        let (x, y, _, _) = rects.home_rect(window_ids::ITEMS_INFO);
                        (x, y)
                    }))))
                    .collect();
                let magic: Vec<[i32; 4]> = MAGIC_SCREEN_WINDOWS
                    .iter()
                    .map(|&id| border(rects.home_rect(id)))
                    .collect();
                [items, magic].iter().all(|screen| {
                    crate::ui_layout::windows_fit(
                        preset,
                        crate::ui_layout::UiGroup::Menu,
                        frame,
                        screen,
                    )
                })
            })
            .unwrap_or(1)
    }

    /// The window ids a widened list grows: the Items and Magic lists, and the
    /// destination list on the Items list's rect.
    pub const WIDENED_LISTS: [usize; 3] = [
        window_ids::ITEMS_LIST,
        window_ids::MAGIC_LIST,
        WIN_WARP_LIST,
    ];

    /// The parsed table, when the host had one. The retail **painter** family
    /// dispatches on each descriptor's `renderer_va`, which no fallback can
    /// invent, so painter-gated windows draw only while this is `Some`.
    pub fn table(&self) -> Option<&'a MenuWindowTable> {
        self.table
    }

    /// Content rect for a menu window id: its descriptor's (or the pinned
    /// fallback's) size, at its live origin when the window list holds it.
    pub fn rect(&self, id: usize) -> (i32, i32, i32, i32) {
        let (x, y, w, h) = self.home_rect(id);
        match self.live.and_then(|l| l.get(id).copied().flatten()) {
            Some((lx, ly)) => (lx, ly, w, h),
            None => (x, y, w, h),
        }
    }

    /// Every window on the walker's list as a UI layout element
    /// (`ui_layout::apply_windows`): its frame where it is drawn this frame
    /// and at its descriptor home. Empty without a live list.
    pub fn pause_windows(&self) -> Vec<crate::ui_layout::WindowElement> {
        self.pause_windows_closing(&[], false)
    }

    /// [`Self::pause_windows`] and each window the list is closing, at the
    /// live origin the walker has carried it to, with the list's `pending`
    /// flag (`field_menu_dispatch::pause_screen_carry`): a closing window's
    /// carried draws ride it out by its home, as they rode it in, instead
    /// of each landing in whichever column its slide crosses.
    ///
    /// On a pending frame the origins stand every window any screen's
    /// program creates on its park, while the screen drawn is the one the
    /// press left: a window off its home is
    /// [`crate::ui_layout::WindowRole::Parked`], part of the screen only
    /// where something is drawn in it.
    pub fn pause_windows_closing(
        &self,
        closing: &[(usize, (i32, i32))],
        pending: bool,
    ) -> Vec<crate::ui_layout::WindowElement> {
        let Some(live) = self.live else {
            return Vec::new();
        };
        let frame = |(x, y, w, h): (i32, i32, i32, i32)| [x - 8, y - 8, w + 16, h + 16];
        use crate::ui_layout::WindowRole;
        // Drawn, the window's whole draw ([`window_draw_extent`]): a draw it
        // makes past its descriptor rect belongs to it all the same. At
        // home, its descriptor rect.
        let element = |id: usize, (lx, ly): (i32, i32), role: WindowRole| {
            let home = self.home_rect(id);
            let at_home = (lx, ly) == (home.0, home.1);
            let (ex, ey, w, h) = window_draw_extent(self, id);
            let drawn = frame((lx + ex, ly + ey, w, h));
            let (dx, at_row) = (lx - home.0, ly == home.1);
            let home = frame(home);
            // The Status pager's triangles (`FUN_801D30A4`: kinds 2 / 3 at
            // WX-0x10 / WX+0x3A, WY-2, each 16x16) stand past the Condition
            // window's frame and bob two pixels further out; a triangle's
            // own window is this one wherever the bob has it, not the main
            // window its centre crosses into.
            let reach = (id == window_ids::STATUS_CONDITION)
                .then(|| [lx - 0x10 - 4, ly - 3, 0x3A + 0x10 + 0x10 + 8, 18]);
            let role = match role {
                WindowRole::Open if is_modal_window(id) => WindowRole::Modal,
                WindowRole::Leaving if is_modal_window(id) => WindowRole::LeavingModal,
                role => role,
            };
            crate::ui_layout::WindowElement {
                drawn,
                home,
                // A window slides along the axis of its park; a diagonal
                // park leaves by a row as well, and keeps its stage path.
                side: if at_row {
                    crate::ui_layout::SideSlide::parked(
                        [drawn[0] - dx, drawn[0] - dx + drawn[2]],
                        dx,
                    )
                } else {
                    None
                },
                // On a pending frame a window off its home stands on its
                // park: not on the list, or not yet moved.
                role: if pending && matches!(role, WindowRole::Open | WindowRole::Modal) && !at_home
                {
                    WindowRole::Parked
                } else {
                    role
                },
                reach,
            }
        };
        // The Door of Wind's list closes the Items tab and keeps the rest of
        // the Items screen up. Measured without the tab, the screen was short
        // enough for the larger scale and grew by an eighth on the press.
        let up = |id: usize| {
            let (x, y, _, _) = self.home_rect(id);
            live[id].is_some_and(|at| !pending || at == (x, y))
        };
        let going = |id: usize| closing.iter().any(|c| c.0 == id);
        let (tab, command) = (window_ids::TAB_ITEMS, window_ids::ITEMS_COMMAND);
        let tab = (!up(tab) && (up(command) || going(command) && !going(tab))).then(|| {
            let (x, y, _, _) = self.home_rect(window_ids::TAB_ITEMS);
            crate::ui_layout::WindowElement {
                role: WindowRole::Reserved {
                    leaving: !up(command),
                },
                ..element(window_ids::TAB_ITEMS, (x, y), WindowRole::Open)
            }
        });
        let notice = self.notice.filter(|&id| live[id].is_none()).map(|id| {
            let (x, y, _, _) = self.home_rect(id);
            element(id, (x, y), WindowRole::Open)
        });
        live.iter()
            .enumerate()
            .filter(|&(id, _)| !(is_notice_window(id) && going(id)))
            .filter_map(|(id, o)| Some(element(id, (*o)?, WindowRole::Open)))
            .chain(
                closing
                    .iter()
                    .map(|&(id, at)| element(id, at, WindowRole::Leaving)),
            )
            .chain(tab)
            .chain(notice)
            .collect()
    }

    /// The window's live origin on the window list, `None` off it.
    pub fn live_origin(&self, id: usize) -> Option<(i32, i32)> {
        self.live.and_then(|l| l.get(id).copied().flatten())
    }

    /// [`Self::rect`] as a painter's rect: a retail painter draws off the
    /// live window, so its content moves with the window's slide.
    pub fn painter_rect(&self, id: usize) -> crate::menu::window_painters::PainterRect {
        let (x, y, w, h) = self.rect(id);
        crate::menu::window_painters::PainterRect::new(x, y, w, h)
    }

    /// The window's descriptor rect, wherever the window list has it (a
    /// widened list window's grown by its extra columns, the Equip main
    /// window's by its extra Goods rows).
    pub fn home_rect(&self, id: usize) -> (i32, i32, i32, i32) {
        let (x, y, w, h) = self.descriptor_rect(id);
        let grow = if Self::WIDENED_LISTS.contains(&id) {
            crate::list_columns_extra_w(self.list_columns())
        } else {
            0
        };
        let taller = if id == window_ids::EQUIP_MAIN {
            self.equip_layout().grow
        } else {
            0
        };
        (x, y, w + grow, h + taller)
    }

    fn descriptor_rect(&self, id: usize) -> (i32, i32, i32, i32) {
        if let (window_ids::OPTIONS_POPUP, Some((y, h))) = (id, self.popup) {
            let (x, _, w, _) = Self {
                popup: None,
                ..*self
            }
            .descriptor_rect(id);
            return (x, y, w, h);
        }
        if let Some(d) = self.table.and_then(|t| t.window(id)) {
            return d.rect();
        }
        MENU_WINDOW_FALLBACK
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, r)| *r)
            .unwrap_or(MENU_SUBWINDOW_CONTENT)
    }

    /// A pool label off the same overlay image the table came from
    /// ([`legaia_game_tables::menu_pool`]), `@` lead included; `None` without
    /// the table.
    pub fn label(&self, label: legaia_game_tables::menu_pool::MenuLabel) -> Option<&'a str> {
        self.table.and_then(|t| t.labels.get(label))
    }

    /// Content-origin pen for a menu window id.
    pub fn pen(&self, id: usize) -> (i32, i32) {
        let (x, y, _, _) = self.rect(id);
        (x, y)
    }

    /// Frame rect (the 9-slice chrome box): the retail border art extends
    /// 8 px past the content rect on every side.
    pub fn frame_rect(&self, id: usize) -> (i32, i32, i32, i32) {
        let (x, y, w, h) = self.rect(id);
        (x - 8, y - 8, w + 16, h + 16)
    }
}

/// Stage origin + integer scale mapping the 320x240 boot-UI stage onto a
/// host surface, centred.
///
/// Every retail-pinned menu position is expressed in 320x240 framebuffer
/// pixels, so this is the one transform that takes them to screen coords -
/// and using the same stage for the title art, the save chrome and the pause
/// menu is what keeps their relative positions correct at any resolution.
pub fn stage_transform(surface_w: u32, surface_h: u32) -> ((i32, i32), u32) {
    let scale = (surface_w.max(1) / crate::BOOT_UI_STAGE_W)
        .min(surface_h.max(1) / crate::BOOT_UI_STAGE_H)
        .clamp(1, crate::BOOT_UI_STAGE_MAX_SCALE);
    let sw = crate::BOOT_UI_STAGE_W * scale;
    let sh = crate::BOOT_UI_STAGE_H * scale;
    let x0 = (surface_w as i32 - sw as i32) / 2;
    let y0 = (surface_h as i32 - sh as i32) / 2;
    ((x0, y0), scale)
}

/// One frame's worth of pause-menu output: glyph quads off the font atlas,
/// sprite quads off the chrome atlas. Both are already in surface pixels.
#[derive(Debug, Clone, Default)]
pub struct PauseMenuDraws {
    pub texts: Vec<TextDraw>,
    pub sprites: Vec<SpriteDraw>,
    /// The pointing hands (and the Status pager triangles) among
    /// [`Self::sprites`], in the order retail calls the cursor primitive for
    /// them, each with its kind and mode. Drawn unbobbed; the host's world
    /// adds the bob ([`Self::bob_marks`]).
    pub hands: Vec<HandMark>,
    /// The window drawn over the screen, when one is up.
    pub modal: Option<ModalTail>,
    /// Where the draws start, texts and sprites, that only the settled screen
    /// makes: they end both lists. The frame a press requests another screen
    /// on goes without them, and so do the screen's windows as they close.
    pub second_pass: Option<(usize, usize)>,
    /// Where the info panels' strings start, which end the text list: they
    /// print the staged item, and the phase 0 of the screen that closes the
    /// panels zeroes it. The windows slide out empty.
    pub panel_texts: Option<usize>,
    /// What the screen's windows show while they slide out, texts and
    /// sprites, where that is not what stood on them: a painter reads its
    /// cursor word every frame, and the root list's phase 0 has just rewritten
    /// it.
    pub leaving: Option<Box<PauseMenuDraws>>,
    /// The screen as it draws on the frame a cancel leaves it for its parent,
    /// where that is not how it stood: the handler that takes the cancel
    /// parks its list ahead of the window walk.
    pub cancelled: Option<Box<PauseMenuDraws>>,
    /// The screen a cancel out of a list comes back to: on the frame that
    /// requests it, the list left draws as its [`Self::cancelled`].
    pub list_parent: bool,
}

/// What a [`PauseScreenCarry`] has to know of one of a screen's draw lists:
/// [`PauseMenuDraws::text_marks`], [`PauseMenuDraws::sprite_marks`].
#[derive(Debug, Clone, Default)]
pub struct CarryMarks {
    /// The modal window and where its draws start ([`ModalTail`]).
    pub modal: Option<(usize, usize)>,
    /// Where the settled screen's own draws start
    /// ([`PauseMenuDraws::second_pass`]).
    pub second_pass: Option<usize>,
    /// Where the panels' strings start ([`PauseMenuDraws::panel_texts`]).
    pub panels: Option<usize>,
    /// The list the closing windows draw instead, with its cursor sprites
    /// ([`PauseMenuDraws::leaving`]).
    pub leaving: Option<(Vec<TextDraw>, Vec<HandMark>)>,
    /// The cursor sprites of a sprite list ([`PauseMenuDraws::hands`]).
    pub hands: Vec<HandMark>,
    /// The list on the frame of a cancel, with its cursor sprites
    /// ([`PauseMenuDraws::cancelled`]).
    pub cancelled: Option<(Vec<TextDraw>, Vec<HandMark>)>,
    /// [`PauseMenuDraws::list_parent`].
    pub list_parent: bool,
    /// The list is a sprite list, which draws in order: where windows cross,
    /// it is stacked and not cut.
    pub sprites: bool,
}

/// A window drawn over a pause screen ([`is_modal_window`]) and where its
/// draws start: they end both lists. Named because no rect tells them from
/// the draws of the windows under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModalTail {
    pub window: usize,
    pub texts: usize,
    pub sprites: usize,
}

/// The two notices a use or a cast raises over its apply screen.
pub fn is_notice_window(id: usize) -> bool {
    [WIN_MAGIC_LEVEL_NOTICE, WIN_ART_LEARNED_NOTICE].contains(&id)
}

/// Whether window `id` opens over the screen's two columns, which stay where
/// they are under it: the Use confirms and the two notices.
pub fn is_modal_window(id: usize) -> bool {
    [
        crate::use_confirm_window(1).0,
        crate::use_confirm_window(2).0,
        WIN_MAGIC_LEVEL_NOTICE,
        WIN_ART_LEARNED_NOTICE,
    ]
    .contains(&id)
}

/// One cursor sprite a pause screen drew through the cursor primitive
/// `FUN_8002B994`: kind `0` (the pointing hand) or `2` / `3` (the Status
/// pager's left / right triangle), in mode `0` (still), `1` (animated, on
/// the kind's own timer) or `4` (clocked, every row of an all-rows list).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandMark {
    /// Index into [`PauseMenuDraws::sprites`].
    pub sprite: usize,
    /// The primitive's kind.
    pub kind: usize,
    /// The hand's stage position, as retail passes it.
    pub x: i32,
    pub y: i32,
    pub mode: u8,
    /// The stage scale the sprite was placed at.
    pub scale: u32,
    /// The bob it stands moved by ([`PauseMenuDraws::bob_marks`]).
    pub bob: (i32, i32),
}

/// The bobs a [`PauseScreenCarry`] moves the hands of the screen a press left
/// by, per cursor kind (`World::pause_cursor_carried`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CarriedBobs {
    /// An animated hand on the press frame.
    pub stayed: [(i32, i32); 4],
    /// An animated hand in a window that slides.
    pub moved: [(i32, i32); 4],
    /// A clocked hand (mode `4`).
    pub clocked: [(i32, i32); 4],
}

impl PauseMenuDraws {
    /// Append another screen's output (used when a modal overlays a screen).
    pub fn extend(&mut self, other: PauseMenuDraws) {
        let base = self.sprites.len();
        self.texts.extend(other.texts);
        self.sprites.extend(other.sprites);
        self.hands.extend(other.hands.into_iter().map(|h| HandMark {
            sprite: h.sprite + base,
            ..h
        }));
    }

    /// Drop the draws only the settled screen makes ([`Self::second_pass`]).
    pub fn without_second_pass(&mut self) {
        if let Some((texts, sprites)) = self.second_pass.take() {
            self.texts.truncate(texts);
            self.sprites.truncate(sprites);
            self.hands.retain(|h| h.sprite < sprites);
        }
    }

    /// Move each marked hand (kind `0`) by the bob its mode takes:
    /// `animated` for mode `1`, `clocked` for mode `4`, nothing for mode `0`.
    pub fn bob_hands(&mut self, animated: (i32, i32), clocked: (i32, i32)) {
        self.bob_marks(|h| match (h.kind, h.mode) {
            (0, 1) => animated,
            (0, 4) => clocked,
            _ => (0, 0),
        });
    }

    /// Draw each marked sprite as the texels the cursor primitive's quad
    /// shows ([`crate::cursor_prim_texel_span`]): the body one pixel right
    /// and texel column `0` twice. The marks keep their stage positions
    /// (the calls retail makes) and name the bodies. Run it once, after the
    /// bob.
    pub fn cursor_prim_texels(&mut self) {
        let marked: Vec<usize> = self.hands.iter().map(|h| h.sprite).collect();
        let map = crate::cursor_prim_texel_spans(&mut self.sprites, &marked);
        for h in &mut self.hands {
            if let Some(&i) = map.get(h.sprite) {
                h.sprite = i;
            }
        }
        if let Some(m) = &mut self.modal
            && let Some(&i) = map.get(m.sprites)
        {
            m.sprites = i;
        }
        if let Some((_, from)) = &mut self.second_pass {
            *from = map.get(*from).copied().unwrap_or(self.sprites.len());
        }
    }

    /// The text list's marks for its carry.
    pub fn text_marks(&self) -> CarryMarks {
        CarryMarks {
            modal: self.modal.map(|m| (m.window, m.texts)),
            second_pass: self.second_pass.map(|s| s.0),
            panels: self.panel_texts,
            leaving: (self.leaving.as_ref()).map(|l| (l.texts.clone(), Vec::new())),
            hands: Vec::new(),
            cancelled: (self.cancelled.as_ref()).map(|c| (c.texts.clone(), Vec::new())),
            list_parent: self.list_parent,
            sprites: false,
        }
    }

    /// The sprite list's marks for its carry.
    pub fn sprite_marks(&self) -> CarryMarks {
        CarryMarks {
            modal: self.modal.map(|m| (m.window, m.sprites)),
            second_pass: self.second_pass.map(|s| s.1),
            panels: None,
            leaving: (self.leaving.as_ref()).map(|l| (l.sprites.clone(), l.hands.clone())),
            hands: self.hands.clone(),
            cancelled: (self.cancelled.as_ref()).map(|c| (c.sprites.clone(), c.hands.clone())),
            list_parent: self.list_parent,
            sprites: true,
        }
    }

    /// Move each marked sprite by the stage-pixel offset `bob` answers for
    /// it.
    pub fn bob_marks(&mut self, bob: impl Fn(&HandMark) -> (i32, i32)) {
        for h in &mut self.hands {
            let (dx, dy) = bob(h);
            h.bob = (h.bob.0 + dx, h.bob.1 + dy);
            if let Some(d) = self.sprites.get_mut(h.sprite) {
                let k = h.scale.max(1) as i32;
                d.dst.0 += dx * k;
                d.dst.1 += dy * k;
            }
        }
    }

    /// True when neither list has anything in it.
    pub fn is_empty(&self) -> bool {
        self.texts.is_empty() && self.sprites.is_empty()
    }
}

/// Everything the composition needs that is a property of the *host* rather
/// than of the screen: the font, the resolved window rects, the chrome atlas
/// band rects (absent on a disc-less run) and the stage transform.
pub struct PauseMenuCtx<'a> {
    pub font: &'a legaia_font::Font,
    pub rects: MenuRects<'a>,
    pub chrome: Option<&'a SaveMenuAtlasRects>,
    pub origin: (i32, i32),
    pub scale: u32,
}

impl<'a> PauseMenuCtx<'a> {
    /// Whether the sprite pass runs. Panels that have both a sprite label and
    /// an ASCII stand-in key on this: with the atlas resident the stand-in is
    /// suppressed, without it the stand-in carries the layout.
    pub fn chrome_present(&self) -> bool {
        self.chrome.is_some()
    }

    /// A pool label's disc text, or `fallback` on a load without the menu
    /// overlay ([`MenuRects::label`]).
    pub fn label<'s>(
        &self,
        label: legaia_game_tables::menu_pool::MenuLabel,
        fallback: &'s str,
    ) -> &'s str
    where
        'a: 's,
    {
        self.rects.label(label).unwrap_or(fallback)
    }

    /// ASCII stand-in for a painter's corner cursor sprite.
    fn hand(&self, x: i32, y: i32) -> Vec<TextDraw> {
        crate::text_draws_for(&self.font.layout_ascii(">"), (x, y), crate::MENU_TEXT_GOLD)
    }

    /// A sub-screen's title-tab label.
    ///
    /// The painter is picked by asking the descriptor which renderer it names
    /// rather than by trusting the id: `painter_at` resolves the disc table's
    /// `renderer_va` and hands back the descriptor whose rect the painter
    /// hangs off. A table whose renderer moved (a modded disc), or no disc
    /// table at all, falls back to the pinned rect.
    ///
    /// Living here is the point: the browser page used to call
    /// [`crate::tab_label_draws`] unconditionally while the native window went
    /// through the painter, so a modded disc moved the tab on one host only.
    ///
    /// REF: FUN_801DCAD8 - the Status tab's content renderer.
    fn tab_title(&self, tab_id: usize, label: &str) -> Vec<TextDraw> {
        if self
            .rects
            .table()
            .and_then(|t| painter_at(t, tab_id, MenuWindowPainter::TitleTab))
            .is_some()
        {
            return title_tab_draws_for(self.font, self.rects.painter_rect(tab_id), label);
        }
        crate::tab_label_draws(self.font, label, self.rects.pen(tab_id))
    }

    /// The 9-slice frames (or carved tab plaques) for a screen's window set,
    /// in retail draw order - a later window's opaque interior occludes an
    /// earlier one.
    ///
    /// The title-tab windows (descriptor ids `0..=4`) wear the carved plaque
    /// instead of the gold 9-slice + filigree frame; retail draws no window
    /// chrome for them beyond the plaque sprites.
    fn window_chrome(&self, ids: &[usize]) -> Vec<SpriteDraw> {
        let Some(rects) = self.chrome else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for &id in ids {
            if id <= window_ids::TAB_OPTIONS {
                let (_, _, w, _) = self.rects.rect(id);
                out.extend(crate::tab_banner_draws(
                    rects,
                    self.rects.pen(id),
                    w,
                    self.origin,
                    self.scale,
                ));
                continue;
            }
            out.extend(crate::menu_window_chrome_draws_for(
                rects,
                self.rects.frame_rect(id),
                self.origin,
                self.scale,
            ));
        }
        out
    }

    /// The single near-fullscreen frame the unpinned screens sit in.
    fn generic_frame(&self) -> Vec<SpriteDraw> {
        let Some(rects) = self.chrome else {
            return Vec::new();
        };
        let (x, y, w, h) = MENU_SUBWINDOW_CONTENT;
        crate::menu_window_chrome_draws_for(
            rects,
            (x - 8, y - 8, w + 16, h + 16),
            self.origin,
            self.scale,
        )
    }

    /// One 9-slice frame around an arbitrary content rect.
    fn frame_around(&self, content: (i32, i32, i32, i32)) -> Vec<SpriteDraw> {
        let Some(rects) = self.chrome else {
            return Vec::new();
        };
        crate::menu_window_chrome_draws_for(
            rects,
            (content.0 - 8, content.1 - 8, content.2 + 16, content.3 + 16),
            self.origin,
            self.scale,
        )
    }
}

/// Cut the text already emitted down to what a modal window leaves showing.
///
/// Retail links a window's strings into the ordering table with its window, so
/// a modal opened over the list covers the list's rows and the info panel's
/// lines. The hosts draw every text quad after every sprite, so the covered
/// part goes here, before the modal's own strings join the list: a quad keeps
/// the bands of it outside the window's frame. `content` is the window's
/// content rect, stage pixels, as [`PauseMenuCtx::frame_around`] takes it.
fn clip_text_under_window(texts: &mut Vec<TextDraw>, content: (i32, i32, i32, i32)) {
    clip_text_under_frame(
        texts,
        (content.0 - 8, content.1 - 8, content.2 + 16, content.3 + 16),
    );
}

/// Cut the text already emitted down to what an opaque frame drawn over it
/// leaves showing: each glyph quad keeps only its bands outside `frame`
/// (`(x, y, w, h)` in the same pixels as the quads), so a glyph the frame's
/// edge crosses is cut where the frame starts, as retail's later-linked
/// window covers it. The hosts draw every text quad after every sprite, so a
/// modal's frame cannot hide the text under it any other way.
pub fn clip_text_under_frame(texts: &mut Vec<TextDraw>, frame: (i32, i32, i32, i32)) {
    let mut out = Vec::with_capacity(texts.len());
    for t in texts.drain(..) {
        clip_quad_outside(t, frame, &mut out);
    }
    *texts = out;
}

/// Push the bands of quad `t` that lie outside `frame` (`(x, y, w, h)`, the
/// quad's pixels) onto `out`, each band's source rect cut in proportion to
/// its destination (`1:1` for a glyph at stage scale, `1:s` once scaled).
pub(crate) fn clip_quad_outside(t: TextDraw, frame: (i32, i32, i32, i32), out: &mut Vec<TextDraw>) {
    let (x0, y0) = (frame.0, frame.1);
    let (x1, y1) = (frame.0 + frame.2, frame.1 + frame.3);
    let (dx, dy) = (t.dst.0, t.dst.1);
    let (dw, dh) = (t.dst.2 as i64, t.dst.3 as i64);
    let (ex, ey) = (dx + t.dst.2 as i32, dy + t.dst.3 as i32);
    if dw == 0 || dh == 0 || ex <= x0 || dx >= x1 || ey <= y0 || dy >= y1 {
        out.push(t);
        return;
    }
    let (sx, sy) = (i64::from(t.src.0), i64::from(t.src.1));
    let (sw, sh) = (i64::from(t.src.2), i64::from(t.src.3));
    let mut band = |bx0: i32, by0: i32, bx1: i32, by1: i32| {
        if bx1 <= bx0 || by1 <= by0 {
            return;
        }
        let u0 = sx + i64::from(bx0 - dx) * sw / dw;
        let v0 = sy + i64::from(by0 - dy) * sh / dh;
        let u1 = sx + i64::from(bx1 - dx) * sw / dw;
        let v1 = sy + i64::from(by1 - dy) * sh / dh;
        out.push(TextDraw {
            dst: (bx0, by0, (bx1 - bx0) as u32, (by1 - by0) as u32),
            src: (u0 as u32, v0 as u32, (u1 - u0) as u32, (v1 - v0) as u32),
            color: t.color,
        });
    };
    band(dx, dy, ex, y0.min(ey));
    band(dx, y1.max(dy), ex, ey);
    let (my0, my1) = (dy.max(y0), ey.min(y1));
    band(dx, my0, x0.min(ex), my1);
    band(x1.max(dx), my0, ex, my1);
}

/// The Items screen's Use-route confirm (submenu `0xB` Door of Light ->
/// window 10 / `FUN_801D1DAC`, submenu `0xD` Incense -> window 12 /
/// `FUN_801D1F10`). A different window and renderer from the Throw Out
/// confirm, and the cursor seeds to Yes rather than No.
pub struct SpecialConfirmView<'a> {
    /// Prompt lines as the retail renderer stages them: one line for the
    /// window-10 form, two for window 12's indented variant.
    pub lines: &'a [&'a str],
    pub cursor: u8,
}

/// Content of a screen this crate frames but does not lay out itself - the
/// three surfaces whose retail window sets are not capture-pinned.
pub enum GenericContent<'a> {
    /// The Tactical Arts chain editor (an engine extension, no retail row).
    Arts(ArtsEditorDrawArgs<'a>),
    /// The spell menu's target-select stand-in.
    SpellMenu(SpellMenuDrawArgs<'a>),
    /// The generic inventory item-use overlay.
    Inventory(InventoryUseDrawArgs<'a>),
    /// The record screen's per-character list page, with the spell list's
    /// reorder (menu-overlay sub-screen `0x15`).
    ListOrder(crate::ListOrderDrawArgs<'a>),
    /// Content the host laid out itself, in unscaled stage pixels.
    ///
    /// One caller: the Items screen's target-select stand-in, whose
    /// projection walks `InventoryUseSession`'s bag directly and so cannot
    /// live in a crate that does not see `engine-core`. The frame and the
    /// stage scale are still this module's; only the glyph layout is not.
    Prebuilt(Vec<TextDraw>),
}

/// Top-level pause menu: the command list, the money / play-time box and the
/// party info panel.
pub struct TopLevelView<'a> {
    pub rows: &'a [FieldMenuRowView<'a>],
    pub cursor: u8,
    /// The cursor word's bit `0x1000`: the hand stands still. The pause
    /// menu never raises it on this list. The root picker masks the word
    /// `DAT_801E46BC` to its row on entry (`0x801D6B64..0x801D6B78`), every
    /// sub-screen it opens closes this window, and the four routines that
    /// do raise the bit on that word are the shop's (`0x801DB270`,
    /// `0x801DB3F8`, `0x801DBCB8`, `0x801DBDF4`), where the word is the
    /// mode select's. So the pause-menu hosts pass `false`.
    pub cursor_static: bool,
    /// The hands' bob this frame.
    pub hand_bob: crate::menu::window_painters::HandBob,
    pub money: u32,
    pub play_time_seconds: u32,
    /// The casino coin bank, `Some` while the box shows its coin row
    /// (system flag `8`, raised at menu open when the bank is non-zero).
    pub coins: Option<u32>,
    pub party: &'a [FieldMenuPartyView<'a>],
    /// Per-member AP, for the info panel's gauges (sprite pass only).
    pub party_ap: &'a [u16],
}

/// Window 49's content rect as the menu-open state rewrites it.
///
/// `FUN_801DC6B4` state 0 stores the money / play-time box's descriptor `y`
/// and `h` before the window opens (`0x801DC810..0x801DC844`): `y = 0xB4`,
/// `h = 0x18`, then, when system flag `8` (the casino coin row) is set,
/// `y -= 0xE` and `h += 0xE` - so the box grows upward by one row. The disc
/// descriptor's own `y` (`178`) is never what draws.
///
/// PORT: FUN_801DC6B4 (state 0's window-49 rect rewrite, `0x801DC804..0x801DC844`)
pub fn money_box_rect(
    descriptor: (i32, i32, i32, i32),
    coins: Option<u32>,
) -> (i32, i32, i32, i32) {
    let (x, _, w, _) = descriptor;
    match coins {
        Some(_) => (x, 0xB4 - 0x0E, w, 0x18 + 0x0E),
        None => (x, 0xB4, w, 0x18),
    }
}

/// Status sub-screen: the main panel plus its three satellite windows.
pub struct StatusScreenView<'a> {
    pub panel: &'a StatusPanelView<'a>,
    /// The page sprites [`crate::status_icon_sprites_for`] draws.
    pub icon_page: crate::StatusIconPage,
    pub satellite: &'a StatusSatelliteView<'a>,
    /// Highlighted member's AP, for the main window's gauge sprites.
    pub ap: u16,
    /// Highlighted member's roster character id, for the summary ATR icon.
    pub atr_char: usize,
}

/// Options sub-screen: the settings rows, the per-open value popup and the
/// pointing hand.
pub struct OptionsScreenView<'a> {
    pub rows: &'a [OptionsRowView<'a>],
    pub cursor: u8,
    pub popup: Option<OptionsPopupDraw<'a>>,
    /// Sum of the row advances above the cursor - where the hand sits.
    pub row_y_off: i32,
    /// The engine-only key-rebind sub-screen, when the Key Config screen opened
    /// it. It *replaces* the settings rows inside the same window - one
    /// screen at a time, the way the value popup is the only thing drawn over
    /// them - so a host passes the row list and this, and the composition
    /// picks.
    pub rebind: Option<KeyRebindView<'a>>,
    /// The window as it slides out once the root list is back: its hand
    /// stands still and the rows off the cursor's are dimmed.
    pub leaving: bool,
}

/// The key-rebind sub-screen's model: one `(button label, bound key's
/// label, controller button's label)` triple per row, plus which row the
/// cursor is on and whether it is waiting for a keypress
/// (`legaia_engine_menus::key_rebind::KeyRebindSession`).
pub struct KeyRebindView<'a> {
    pub rows: &'a [(&'a str, &'a str, &'a str)],
    pub cursor: u8,
    pub awaiting: bool,
}

/// Items sub-screen in its browsing form (the target-select beat is
/// [`PauseScreen::ItemsTarget`]).
pub struct ItemsScreenView<'a> {
    pub view: &'a PauseItemsView<'a>,
    /// Live Point Card bank when the staged item is the `0xFE` Point Card
    /// (retail branches the info panel on the id - `FUN_801D0F1C` at
    /// `0x801d0fd0`).
    pub point_card: Option<u32>,
    pub throw_confirm: Option<&'a PauseThrowConfirmView<'a>>,
    pub special_confirm: Option<SpecialConfirmView<'a>>,
    /// The title tab has gone: the Door of Wind destination list.
    pub hide_tab: bool,
}

/// Magic sub-screen in its browsing form.
pub struct MagicScreenView<'a> {
    pub view: &'a PauseMagicView<'a>,
    /// Caster block count, for the hand-cursor sprite pass.
    pub casters: usize,
}

/// Equip sub-screen.
pub struct EquipComposeView<'a> {
    pub view: &'a EquipScreenView<'a>,
    /// Roster slot of the character being edited (party-window hand).
    pub char_slot: usize,
    /// Slot-picker cursor row, or `None` past the slot picker.
    pub slot_cursor: Option<u16>,
    /// The hands' bob this frame.
    pub hand_bob: crate::menu::window_painters::HandBob,
    /// Pictogram rows to draw - retail's seven.
    pub pictogram_rows: usize,
    /// ICO codes of the candidate rows, parallel to the view's candidates.
    pub candidate_icons: &'a [u8],
    /// The list kernel's blink gate this frame.
    pub arrows_blink: bool,
    /// The kernel drives the candidate list this frame; until it does the
    /// list is parked, with no hand ([`crate::PauseItemsView::list_live`]).
    pub list_live: bool,
    /// Armament rows the Best Equipment change list draws a pictogram on.
    pub best_rows: &'a [u8],
    /// Window 24's item-info panel content for the hovered candidate, or
    /// `None` outside the candidate step. See [`WIN_EQUIP_ITEM_INFO`].
    pub info: Option<crate::PauseItemInfo<'a>>,
    /// The slot browse's item panel inside window 22, for the worn item on
    /// the hovered slot row ([`crate::equip_browse_info_draws`]).
    pub browse_info: Option<crate::PauseItemInfo<'a>>,
    /// Window 25's stat-compare panel, or `None` outside the candidate step.
    /// See [`WIN_EQUIP_COMPARE`].
    pub compare: Option<EquipCompareInput<'a>>,
}

/// One pause-menu screen, as the composition sees it.
// A borrowed view built and consumed inside one call; boxing the Equip
// variant would buy nothing.
#[allow(clippy::large_enum_variant)]
pub enum PauseScreen<'a> {
    TopLevel(TopLevelView<'a>),
    Status(StatusScreenView<'a>),
    Options(OptionsScreenView<'a>),
    Items(ItemsScreenView<'a>),
    /// Window 14, the party target panel that replaces the item list while
    /// the Use flow picks a target; the rest of the Items screen stays up.
    ItemsTarget {
        panel: &'a TargetPanelView<'a>,
        items: &'a crate::PauseItemsView<'a>,
    },
    Magic(MagicScreenView<'a>),
    /// Window 14 in the spell list's place, over the caster and info windows.
    MagicTarget {
        panel: &'a TargetPanelView<'a>,
        magic: &'a crate::PauseMagicView<'a>,
        casters: usize,
    },
    Equip(EquipComposeView<'a>),
    /// A screen framed by the single near-fullscreen window.
    Generic(GenericContent<'a>),
    /// Kind-`0x0D` entry notice (window 6).
    ContextNotice {
        lines: &'a [&'a str],
    },
    /// Kind-`0x0D` ready check (window 5).
    ContextReady {
        headings: [&'a str; 2],
        choices: [&'a str; 2],
        /// The shared cursor word `FUN_801D688C` maintains: low 12 bits are
        /// the selected row, the `0x1000` bit inverts the marker.
        cursor: u32,
    },
}

/// Compose one pause-menu screen into its final draw lists.
///
/// Texts are laid out in 320x240 stage pixels by the panel builders and
/// scaled here, once, at the end; sprite builders take the stage transform
/// directly. That asymmetry is the builders' existing contract, and folding
/// the scale into this one place is what stops a host from scaling twice (or
/// not at all) on a screen the other host got right.
pub fn pause_screen_draws(ctx: &PauseMenuCtx, screen: PauseScreen<'_>) -> PauseMenuDraws {
    let mut texts: Vec<TextDraw> = Vec::new();
    let mut sprites: Vec<SpriteDraw> = Vec::new();
    let mut hands: Vec<HandMark> = Vec::new();
    let mut modal_tail: Option<ModalTail> = None;
    let mut second_pass: Option<(usize, usize)> = None;
    let mut panel_texts: Option<usize> = None;
    match screen {
        PauseScreen::TopLevel(v) => {
            // The rewrite pins the box's rows; a slide moves it as a whole.
            // The window list's node already stands on the rewritten record
            // (`MenuWidgetState::rewrite_money_box`), so a live origin is the
            // box's own; off the list the box is the rewrite of the
            // descriptor.
            let money_rect = {
                let desc = ctx.rects.home_rect(window_ids::TOP_MONEY_TIME);
                let (x, y, w, h) = money_box_rect(desc, v.coins);
                match ctx.rects.live_origin(window_ids::TOP_MONEY_TIME) {
                    Some((lx, ly)) => (lx, ly, w, h),
                    None => (x, y, w, h),
                }
            };
            let money_pen = (money_rect.0, money_rect.1);
            texts.extend(crate::field_menu_draws_for(
                ctx.font,
                v.rows,
                v.cursor,
                v.money,
                v.play_time_seconds,
                v.coins,
                ctx.rects.pen(window_ids::TOP_COMMAND_LIST),
                money_pen,
            ));
            texts.extend(crate::field_menu_info_draws_for(
                ctx.font,
                v.party,
                ctx.rects.pen(window_ids::TOP_INFO_PANEL),
            ));
            let others: Vec<usize> = legaia_game_tables::menu_windows::TOP_LEVEL_WINDOWS
                .iter()
                .copied()
                .filter(|&id| id != window_ids::TOP_MONEY_TIME)
                .collect();
            sprites.extend(ctx.window_chrome(&others));
            if let Some(rects) = ctx.chrome {
                let (x, y, w, h) = money_rect;
                sprites.extend(crate::menu_window_chrome_draws_for(
                    rects,
                    (x - 8, y - 8, w + 16, h + 16),
                    ctx.origin,
                    ctx.scale,
                ));
                // The command list's hands (`FUN_801CFD68`, seven calls).
                let flags = crate::menu::window_painters::ChoiceFlags(
                    u32::from(v.cursor) | (u32::from(v.cursor_static) << 12),
                );
                let from = sprites.len();
                sprites.extend(crate::field_menu_icon_sprites_for(
                    rects,
                    flags,
                    v.hand_bob,
                    v.party_ap,
                    ctx.rects.pen(window_ids::TOP_COMMAND_LIST),
                    money_pen,
                    ctx.rects.pen(window_ids::TOP_INFO_PANEL),
                    v.coins.is_some(),
                    ctx.origin,
                    ctx.scale,
                ));
                mark_hands(ctx, &mut hands, &sprites, from, &list_modes(flags, 7));
            }
        }
        PauseScreen::Status(v) => {
            texts.extend(crate::status_screen_draws_for_with(
                ctx.font,
                ctx.rects.table().map(|t| &t.labels),
                v.panel,
                None,
                ctx.rects.pen(window_ids::STATUS_MAIN),
                ctx.chrome_present(),
            ));
            texts.extend(crate::status_satellite_draws_for_with(
                ctx.font,
                ctx.rects.table().map(|t| &t.labels),
                v.satellite,
                ctx.rects.pen(window_ids::STATUS_PARTY_LIST),
                ctx.rects.pen(window_ids::STATUS_CONDITION),
                ctx.rects.pen(window_ids::STATUS_SUMMARY),
                ctx.chrome_present(),
            ));
            texts.extend(ctx.tab_title(
                window_ids::TAB_STATUS,
                ctx.label(MenuLabel::Status, "Status"),
            ));
            sprites.extend(
                ctx.window_chrome(&legaia_game_tables::menu_windows::STATUS_SCREEN_WINDOWS),
            );
            if let Some(rects) = ctx.chrome {
                // The page list's hand is animated (`li a1,0x1` at
                // `0x801D4194`), the Magic list's latched one still (`a1 =
                // 0`, `0x801D42B8`); the party list's (`FUN_801D2094`) runs
                // on the focus word, still while the page list has the pad.
                let list_hand = v.icon_page.hand_row.is_some();
                let mut modes = Vec::new();
                if list_hand {
                    modes.push(1);
                }
                if v.icon_page.latched_row.is_some() {
                    modes.push(0);
                }
                modes.push(u8::from(!list_hand));
                let from = sprites.len();
                sprites.extend(crate::status_icon_sprites_for(
                    rects,
                    ctx.rects.pen(window_ids::STATUS_MAIN),
                    v.ap,
                    v.icon_page,
                    ctx.origin,
                    ctx.scale,
                ));
                let satellite = sprites.len();
                sprites.extend(crate::status_satellite_icon_sprites_for(
                    rects,
                    v.satellite.cursor,
                    v.atr_char,
                    v.satellite.seru.is_some(),
                    ctx.rects.pen(window_ids::STATUS_PARTY_LIST),
                    ctx.rects.pen(window_ids::STATUS_CONDITION),
                    ctx.rects.pen(window_ids::STATUS_SUMMARY),
                    ctx.rects
                        .table()
                        .map_or(crate::STATUS_PAGER_RIGHT_DX, |t| t.labels.pager_right_dx()),
                    ctx.origin,
                    ctx.scale,
                ));
                mark_hands(ctx, &mut hands, &sprites, from, &modes);
                // The pager triangles (`FUN_801D30A4`, kinds 2 / 3) take the
                // page word's mode: still once the page list has the pad
                // (`0x1000` over `DAT_801E46C0`), animated otherwise.
                mark_pagers(ctx, &mut hands, &sprites, satellite, u8::from(!list_hand));
            }
        }
        PauseScreen::Options(v) => {
            let pen = ctx.rects.pen(window_ids::OPTIONS_MAIN);
            let value_dx = ctx
                .rects
                .table()
                .map_or(crate::OPTIONS_VALUE_DX, |t| t.labels.options_value_dx());
            let mut popup_texts = Vec::new();
            match v.rebind.as_ref() {
                // Key Config sub-screen: the same window and tab, different
                // content. Drawn through the shared `key_rebind_draws_for`
                // so neither host owns a rebind layout of its own - which is
                // exactly how the three keyboard tables this screen edits
                // came to disagree in the first place.
                Some(r) => {
                    texts.extend(crate::key_rebind_draws_for(
                        ctx.font, r.rows, r.cursor, r.awaiting, pen,
                    ));
                }
                // The layout places the windows, and cuts the rows under the
                // popup where it puts it ([`occlude_placed`]).
                None if v.popup.is_some() && ctx.rects.layout_placed() => {
                    let edited = v.popup.as_ref().is_some_and(|p| !p.left);
                    texts.extend(crate::options_row_draws_for(
                        ctx.font, v.rows, v.cursor, edited, pen, value_dx,
                    ));
                    popup_texts = v
                        .popup
                        .iter()
                        .flat_map(|p| crate::options_popup_text_draws_for(ctx.font, p))
                        .collect();
                }
                None => {
                    texts.extend(crate::options_draws_for(
                        ctx.font,
                        v.rows,
                        v.cursor,
                        v.popup.as_ref(),
                        v.leaving,
                        pen,
                        value_dx,
                    ));
                }
            }
            texts.extend(ctx.tab_title(
                window_ids::TAB_OPTIONS,
                ctx.label(MenuLabel::Options, "Options"),
            ));
            sprites.extend(ctx.window_chrome(&[window_ids::TAB_OPTIONS]));
            if let Some(rects) = ctx.chrome {
                // The settings window, grown by the engine-only rows below
                // the retail ten (Key Config) so they stay inside its frame.
                let (fx, fy, fw, fh) = ctx.rects.frame_rect(window_ids::OPTIONS_MAIN);
                sprites.extend(crate::menu_window_chrome_draws_for(
                    rects,
                    (fx, fy, fw, fh + crate::options_window_extra_height(v.rows)),
                    ctx.origin,
                    ctx.scale,
                ));
                // The settings screen's pointing hand marks the browse row;
                // the rebind sub-screen draws its own `>` marker beside the
                // row it is editing, so the hand would be a second cursor.
                let from = sprites.len();
                if v.rebind.is_none() {
                    sprites.push(crate::options_hand_cursor_sprite(
                        rects,
                        pen,
                        v.row_y_off,
                        ctx.origin,
                        ctx.scale,
                    ));
                }
                let popup_from = sprites.len();
                if let Some(p) = v.popup.as_ref() {
                    modal_tail = (!popup_texts.is_empty()).then_some(ModalTail {
                        window: window_ids::OPTIONS_POPUP,
                        texts: texts.len(),
                        sprites: popup_from,
                    });
                    sprites.extend(crate::menu_window_chrome_draws_for(
                        rects,
                        crate::options_popup_frame(p.rect),
                        ctx.origin,
                        ctx.scale,
                    ));
                    // The popup's own cursor: the same hand, at the popup
                    // content's left edge on the cursor row.
                    let (hx, hy) = crate::options_popup_hand_pos(p);
                    sprites.push(crate::options_hand_cursor_sprite(
                        rects,
                        (hx + 10, hy),
                        0,
                        ctx.origin,
                        ctx.scale,
                    ));
                    // The popup's hand (`FUN_801D2B44`) has the pad while it
                    // is up, and the settings list's (`FUN_801D2910`), called
                    // after it, stands still.
                    mark_hands(ctx, &mut hands, &sprites, popup_from, &[1]);
                }
                let still = v.leaving || v.popup.as_ref().is_some_and(|p| !p.left);
                let settings = &sprites[..popup_from];
                mark_hands(ctx, &mut hands, settings, from, &[u8::from(!still)]);
            }
            texts.extend(popup_texts);
        }
        PauseScreen::Items(v) => {
            // The destination list is a window of its own (id 11), on the
            // item list's rect.
            let list_window = if v.hide_tab {
                WIN_WARP_LIST
            } else {
                window_ids::ITEMS_LIST
            };
            let info_pen = ctx.rects.pen(window_ids::ITEMS_INFO);
            // The Throw Out confirm's program closes the command window and
            // opens window 9 (`[04 13][01 9]`, `0x801D8878`).
            let command_pen = v
                .throw_confirm
                .is_none()
                .then(|| ctx.rects.pen(window_ids::ITEMS_COMMAND));
            texts.extend(crate::items_screen_draws_for_with(
                ctx.font,
                ctx.rects.table().map(|t| &t.labels),
                v.view,
                command_pen,
                ctx.rects.pen(list_window),
                info_pen,
            ));
            if let Some(points) = v.point_card {
                texts.extend(crate::item_points_panel_draws_with(
                    ctx.font,
                    ctx.rects.table().map(|t| &t.labels),
                    info_pen,
                    points,
                ));
            }
            if !v.hide_tab {
                texts.extend(
                    ctx.tab_title(window_ids::TAB_ITEMS, ctx.label(MenuLabel::Items, "Items")),
                );
            }
            if let Some(confirm) = v.throw_confirm {
                clip_text_under_window(&mut texts, ctx.rects.rect(9));
                texts.extend(crate::items_throw_confirm_draws_for(
                    ctx.font,
                    confirm,
                    ctx.rects.pen(9),
                ));
            }
            let special_pen = v.special_confirm.as_ref().map(|sc| {
                let (win_id, _) = crate::use_confirm_window(sc.lines.len());
                (win_id, ctx.rects.pen(win_id))
            });
            if let (Some(sc), Some((win_id, pen))) = (v.special_confirm.as_ref(), special_pen) {
                if !ctx.rects.layout_placed() {
                    clip_text_under_window(&mut texts, ctx.rects.rect(win_id));
                }
                modal_tail = Some(ModalTail {
                    window: win_id,
                    texts: texts.len(),
                    sprites: usize::MAX,
                });
                texts.extend(crate::confirm_prompt_draws(
                    ctx.font,
                    sc.lines,
                    // The pool's strings (`0x801CEA84`, `0x801CEA8C`), `@` lead
                    // and its one pixel included.
                    &[
                        ctx.label(MenuLabel::Yes, "@Yes"),
                        ctx.label(MenuLabel::No, "@No"),
                    ],
                    pen,
                ));
                if !ctx.chrome_present() {
                    let (hx, hy) = crate::confirm_prompt_hand_pos(pen, sc.lines.len(), sc.cursor);
                    texts.extend(ctx.hand(hx, hy));
                }
            }
            // Frames first, then the screen's own content sprites, then the
            // modals on top - the order retail draws them in, and the one
            // the two hosts disagreed about (the browser emitted the Use
            // confirm's frame *before* the window set, so the item list's
            // frame painted over it).
            // The list's page arrows blink while the list has the pad; a confirm
            // over the list holds them down.
            let list_arrows_up = v.view.arrows_blink
                && v.view.list_live
                && v.view.phase == crate::PauseItemsPhase::List
                && v.special_confirm.is_none();
            let windows: Vec<usize> = legaia_game_tables::menu_windows::ITEMS_SCREEN_WINDOWS
                .into_iter()
                .map(|id| match id {
                    window_ids::ITEMS_LIST => list_window,
                    id => id,
                })
                .filter(|&id| !(v.hide_tab && id == window_ids::TAB_ITEMS))
                .filter(|&id| command_pen.is_some() || id != window_ids::ITEMS_COMMAND)
                .collect();
            sprites.extend(ctx.window_chrome(&windows));
            sprites.extend(ctx.frame_around(crate::items_info_extra_box_rect(
                ctx.rects.pen(window_ids::ITEMS_INFO),
            )));
            texts.extend(crate::list_page_arrow_draws(
                ctx.font,
                (v.view.page, v.view.pages),
                list_arrows_up,
                ctx.rects.pen(list_window),
                v.view.columns,
            ));
            if let Some(rects) = ctx.chrome {
                // The command list (`FUN_801D0D18`) and the item list each
                // animate while they have the pad and stand still under it;
                // a confirm over them takes it.
                let modal = v.throw_confirm.is_some() || v.special_confirm.is_some();
                let live = u8::from(!modal);
                let mut modes = match v.view.phase {
                    crate::PauseItemsPhase::Command => {
                        // Still while Arrange has the list away.
                        vec![live & u8::from(v.view.list_live)]
                    }
                    crate::PauseItemsPhase::List => {
                        vec![0, live & u8::from(v.view.list_live)]
                    }
                };
                if command_pen.is_none() {
                    modes.remove(0);
                }
                if v.throw_confirm.is_some() {
                    modes.push(1);
                }
                if v.special_confirm.is_some() {
                    modes.push(1);
                }
                let from = sprites.len();
                sprites.extend(crate::items_screen_sprites_for(
                    rects,
                    v.view.phase,
                    v.view.command_cursor,
                    v.view.list_cursor,
                    (v.view.page, v.view.pages),
                    list_arrows_up && !ctx.font.has_page_arrow_cells(),
                    command_pen,
                    ctx.rects.pen(list_window),
                    v.view.columns,
                    ctx.origin,
                    ctx.scale,
                ));
                if let Some(confirm) = v.throw_confirm {
                    sprites.extend(ctx.frame_around(ctx.rects.rect(9)));
                    sprites.extend(crate::items_throw_confirm_sprites_for(
                        rects,
                        confirm.cursor,
                        ctx.rects.pen(9),
                        ctx.origin,
                        ctx.scale,
                    ));
                }
                if let (Some(sc), Some((win_id, pen))) = (v.special_confirm.as_ref(), special_pen) {
                    if let Some(m) = &mut modal_tail {
                        m.sprites = sprites.len();
                    }
                    sprites.extend(ctx.frame_around(ctx.rects.rect(win_id)));
                    let hand = crate::confirm_prompt_hand_pos(pen, sc.lines.len(), sc.cursor);
                    // Retail's per-record quad drawer `FUN_801E3FF0` at the
                    // neutral `0x80` modulation.
                    sprites.push(crate::save_ui_record_quad(
                        rects.cursor,
                        (0x80, 0x80, 0x80),
                        hand,
                        ctx.origin,
                        ctx.scale,
                    ));
                }
                mark_hands(ctx, &mut hands, &sprites, from, &modes);
            }
        }
        PauseScreen::ItemsTarget { panel, items } => {
            let pen = ctx.rects.pen(14);
            texts.extend(crate::items_screen_draws_for_with(
                ctx.font,
                ctx.rects.table().map(|t| &t.labels),
                items,
                Some(ctx.rects.pen(window_ids::ITEMS_COMMAND)),
                ctx.rects.pen(window_ids::ITEMS_LIST),
                ctx.rects.pen(window_ids::ITEMS_INFO),
            ));
            texts.extend(crate::target_panel_draws_for(
                ctx.font,
                ctx.rects.table().map(|t| &t.labels),
                panel,
                pen,
            ));
            texts
                .extend(ctx.tab_title(window_ids::TAB_ITEMS, ctx.label(MenuLabel::Items, "Items")));
            sprites.extend(ctx.window_chrome(&TARGET_SELECT_WINDOWS));
            sprites.extend(ctx.frame_around(crate::items_info_extra_box_rect(
                ctx.rects.pen(window_ids::ITEMS_INFO),
            )));
            if let Some(rects) = ctx.chrome {
                // The target panel (`FUN_801D0520`) has the pad.
                let mut modes = vec![0];
                modes.extend(target_modes(panel.cursor, panel.members.len()));
                let from = sprites.len();
                sprites.extend(crate::items_screen_sprites_for(
                    rects,
                    crate::PauseItemsPhase::Command,
                    items.command_cursor,
                    0,
                    (0, 0),
                    false,
                    Some(ctx.rects.pen(window_ids::ITEMS_COMMAND)),
                    ctx.rects.pen(window_ids::ITEMS_LIST),
                    1,
                    ctx.origin,
                    ctx.scale,
                ));
                sprites.extend(crate::target_panel_sprites_for(
                    rects, panel, pen, ctx.origin, ctx.scale,
                ));
                mark_hands(ctx, &mut hands, &sprites, from, &modes);
            }
        }
        PauseScreen::MagicTarget {
            panel,
            magic,
            casters,
        } => {
            let pen = ctx.rects.pen(14);
            texts.extend(crate::magic_screen_draws_for_with(
                ctx.font,
                ctx.rects.table().map(|t| &t.labels),
                magic,
                ctx.rects.pen(window_ids::MAGIC_CASTER),
                ctx.rects.pen(window_ids::MAGIC_LIST),
                ctx.rects.pen(window_ids::MAGIC_INFO),
            ));
            texts.extend(crate::target_panel_draws_for(
                ctx.font,
                ctx.rects.table().map(|t| &t.labels),
                panel,
                pen,
            ));
            texts
                .extend(ctx.tab_title(window_ids::TAB_MAGIC, ctx.label(MenuLabel::Magic, "Magic")));
            sprites.extend(ctx.window_chrome(&MAGIC_TARGET_WINDOWS));
            if let Some(rects) = ctx.chrome {
                let mut modes = vec![0];
                modes.extend(target_modes(panel.cursor, panel.members.len()));
                let from = sprites.len();
                sprites.extend(crate::magic_screen_sprites_for(
                    rects,
                    casters,
                    crate::PauseMagicPhase::Caster,
                    magic.caster_cursor,
                    0,
                    (0, 0),
                    false,
                    ctx.rects.pen(window_ids::MAGIC_CASTER),
                    ctx.rects.pen(window_ids::MAGIC_LIST),
                    1,
                    ctx.origin,
                    ctx.scale,
                ));
                sprites.extend(crate::target_panel_sprites_for(
                    rects, panel, pen, ctx.origin, ctx.scale,
                ));
                mark_hands(ctx, &mut hands, &sprites, from, &modes);
            }
        }
        PauseScreen::Magic(v) => {
            texts.extend(crate::magic_screen_draws_for_with(
                ctx.font,
                ctx.rects.table().map(|t| &t.labels),
                v.view,
                ctx.rects.pen(window_ids::MAGIC_CASTER),
                ctx.rects.pen(window_ids::MAGIC_LIST),
                ctx.rects.pen(window_ids::MAGIC_INFO),
            ));
            texts
                .extend(ctx.tab_title(window_ids::TAB_MAGIC, ctx.label(MenuLabel::Magic, "Magic")));
            sprites
                .extend(ctx.window_chrome(&legaia_game_tables::menu_windows::MAGIC_SCREEN_WINDOWS));
            texts.extend(crate::list_page_arrow_draws(
                ctx.font,
                (v.view.page, v.view.pages),
                v.view.arrows_blink
                    && v.view.list_live
                    && v.view.phase == crate::PauseMagicPhase::List,
                ctx.rects.pen(window_ids::MAGIC_LIST),
                v.view.columns,
            ));
            if let Some(rects) = ctx.chrome {
                // The caster window and the spell list, as the Items pair. A
                // parked list has no hand, and the caster's already stands.
                let parked = v.view.phase == crate::PauseMagicPhase::List && !v.view.list_live;
                let phase = if parked {
                    crate::PauseMagicPhase::Caster
                } else {
                    v.view.phase
                };
                let modes: &[u8] = match phase {
                    crate::PauseMagicPhase::Caster if parked => &[0],
                    crate::PauseMagicPhase::Caster => &[1],
                    crate::PauseMagicPhase::List => &[0, 1],
                };
                let from = sprites.len();
                sprites.extend(crate::magic_screen_sprites_for(
                    rects,
                    v.casters,
                    phase,
                    v.view.caster_cursor,
                    v.view.list_cursor,
                    (v.view.page, v.view.pages),
                    v.view.arrows_blink
                        && phase == crate::PauseMagicPhase::List
                        && !ctx.font.has_page_arrow_cells(),
                    ctx.rects.pen(window_ids::MAGIC_CASTER),
                    ctx.rects.pen(window_ids::MAGIC_LIST),
                    v.view.columns,
                    ctx.origin,
                    ctx.scale,
                ));
                mark_hands(ctx, &mut hands, &sprites, from, modes);
            }
        }
        PauseScreen::Equip(v) => {
            // The main window (22) stands over the list window's (23) lower
            // rows on the slot browse: the list goes first, cut to what the
            // frame leaves. A layout that moves the windows apart shows the
            // whole of it.
            let browse = v.view.phase == crate::EquipDrawPhase::SlotPicker;
            if browse {
                let mut list = crate::equip_list_draws(
                    ctx.font,
                    v.view,
                    ctx.rects.pen(window_ids::EQUIP_LIST),
                );
                clip_text_under_window(&mut list, ctx.rects.rect(window_ids::EQUIP_MAIN));
                texts.extend(list);
            }
            let rows_only = crate::EquipScreenView {
                candidates: &[],
                stat_compare: &[],
                best_changes: &[],
                ..*v.view
            };
            texts.extend(crate::equip_screen_draws_for_with(
                ctx.font,
                ctx.rects.table().map(|t| &t.labels),
                if browse { &rows_only } else { v.view },
                ctx.rects.pen(window_ids::EQUIP_PARTY),
                ctx.rects.pen(window_ids::EQUIP_LIST),
                ctx.rects.pen(window_ids::EQUIP_MAIN),
            ));
            texts
                .extend(ctx.tab_title(window_ids::TAB_EQUIP, ctx.label(MenuLabel::Equip, "Equip")));
            // The candidate step closes the party (21) and main (22) windows:
            // its open script `0x801E4DC8` begins with close-all and reopens
            // only the tab, the list and windows 24 / 25 (see
            // `equip_screen_draws_for`).
            if browse {
                sprites.extend(
                    ctx.window_chrome(&legaia_game_tables::menu_windows::EQUIP_SCREEN_WINDOWS),
                );
            } else {
                sprites.extend(ctx.window_chrome(&[window_ids::TAB_EQUIP, window_ids::EQUIP_LIST]));
            }
            if !browse {
                let hovered = usize::from(v.view.cursor) / crate::PAUSE_LIST_VISIBLE_ROWS;
                texts.extend(crate::list_page_arrow_draws(
                    ctx.font,
                    (
                        hovered as u16 + 1,
                        v.candidate_icons
                            .len()
                            .div_ceil(crate::PAUSE_LIST_VISIBLE_ROWS)
                            as u16,
                    ),
                    v.arrows_blink && v.list_live,
                    ctx.rects.pen(window_ids::EQUIP_LIST),
                    1,
                ));
            }
            if !browse {
                panel_texts = Some(texts.len());
            }
            // Window 24 - the candidate step's item-info panel. It is not a
            // fifth window of the *screen*: retail's sub-screen `0x14` opens
            // it (with window 25) on top of the browse step's four, through
            // open script `0x801E4DC8`, and its renderer `FUN_801DCC20` calls
            // the same shared panel `FUN_801D0F1C` that window 17 draws on
            // the Items screen. So it appears with the candidate list and
            // goes with it.
            // The window is open for the whole candidate step, so its frame
            // (and the reserved sub-rect's) stands on a row with nothing
            // staged too - the Remove row - and only the content waits for a
            // staged item.
            if !browse
                && ctx
                    .rects
                    .table()
                    .and_then(|t| painter_at(t, WIN_EQUIP_ITEM_INFO, MenuWindowPainter::CountPanel))
                    .is_some()
            {
                let r = ctx.rects.painter_rect(WIN_EQUIP_ITEM_INFO);
                sprites.extend(ctx.frame_around(ctx.rects.rect(WIN_EQUIP_ITEM_INFO)));
                if let Some(info) = v.info.as_ref() {
                    texts.extend(crate::item_info_body_draws(ctx.font, (r.x, r.y), info));
                }
                // ...and window 24's own delta over that panel: the
                // two-digit count in the accent pen, plus the reserved
                // sub-rect the renderer frames either way.
                let (count_draws, reserved) = crate::menu::window_painters::count_panel_draws_for(
                    ctx.font,
                    r,
                    v.info.as_ref().map(|info| u64::from(info.count)),
                );
                sprites.extend(ctx.frame_around(reserved));
                texts.extend(count_draws);
            }
            // Window 25 - the candidate step's own stat-compare panel, the
            // second window open script `0x801E4DC8` names. Retail resolves
            // the row set here rather than in the model, because the two
            // guards that pick it are part of the renderer's control flow:
            // the staged item's category counts only on slot rows `>= 4`,
            // and the "nothing staged" fallback is not row-gated at all.
            let compare_window = ctx
                .rects
                .table()
                .and_then(|t| {
                    painter_at(t, WIN_EQUIP_COMPARE, MenuWindowPainter::ActiveStatCompare)
                })
                .is_some();
            // Open for the whole candidate step like window 24; its painter
            // returns at once while nothing is staged (`0x801D12BC`).
            if !browse && compare_window {
                sprites.extend(ctx.frame_around(ctx.rects.rect(WIN_EQUIP_COMPARE)));
            }
            if let Some(cmp) = v.compare.as_ref()
                && compare_window
            {
                let r = ctx.rects.painter_rect(WIN_EQUIP_COMPARE);
                let category = crate::active_compare_category(crate::CompareCategoryInputs {
                    slot_row: cmp.slot_row,
                    staged_id: cmp.staged_id,
                    staged_category: cmp.staged_category,
                    equipped_id: cmp.equipped_id,
                    equipped_category: cmp.equipped_category,
                });
                let rows = crate::CompareRows::from_category(category);
                let panel = crate::EquipComparePanelView {
                    name: cmp.name,
                    current: cmp.current,
                    candidate: cmp.candidate,
                    hp_max: cmp.hp_max,
                    mp_max: cmp.mp_max,
                    rows,
                    // The pool's stat cells (`0x801CE9A0..`), the engine's
                    // names without the overlay.
                    labels: match rows {
                        crate::CompareRows::SpdIntAgl => [
                            ctx.label(MenuLabel::Spd, crate::COMPARE_LABELS_SPD[0]),
                            ctx.label(MenuLabel::Int, crate::COMPARE_LABELS_SPD[1]),
                            ctx.label(MenuLabel::Agl, crate::COMPARE_LABELS_SPD[2]),
                        ],
                        _ => [
                            ctx.label(MenuLabel::Atk, crate::COMPARE_LABELS_ATK[0]),
                            ctx.label(MenuLabel::Udf, crate::COMPARE_LABELS_ATK[1]),
                            ctx.label(MenuLabel::Ldf, crate::COMPARE_LABELS_ATK[2]),
                        ],
                    },
                };
                let fields = crate::equip_compare_panel_fields(&panel, (r.x, r.y));
                texts.extend(crate::compare_panel_draws_for(ctx.font, &fields));
                // An HP / MP row's "MAX" tag and label are atlas sprites.
                if let Some(rects) = ctx.chrome {
                    sprites.extend(crate::compare_panel_icon_sprites(
                        rects, &fields, ctx.origin, ctx.scale,
                    ));
                }
            }
            if !browse && let Some(rects) = ctx.chrome {
                // The candidate list has the pad.
                let from = sprites.len();
                sprites.extend(crate::equip_candidate_sprites_for(
                    rects,
                    v.candidate_icons,
                    (v.view.cursor, v.list_live),
                    v.arrows_blink && v.list_live && !ctx.font.has_page_arrow_cells(),
                    ctx.rects.pen(window_ids::EQUIP_LIST),
                    ctx.origin,
                    ctx.scale,
                ));
                mark_hands(ctx, &mut hands, &sprites, from, &[1]);
            }
            if browse && let Some(rects) = ctx.chrome {
                let mut icons = crate::equip_candidate_sprites_for(
                    rects,
                    v.candidate_icons,
                    (0, false),
                    false,
                    ctx.rects.pen(window_ids::EQUIP_LIST),
                    ctx.origin,
                    ctx.scale,
                );
                let (x, y, w, h) = ctx.rects.frame_rect(window_ids::EQUIP_MAIN);
                let s = ctx.scale.max(1) as i32;
                let main = (ctx.origin.0 + x * s, ctx.origin.1 + y * s, w * s, h * s);
                clip_text_under_frame(&mut icons, main);
                sprites.extend(icons);
                let party_flags = crate::menu::window_painters::ChoiceFlags(
                    v.char_slot as u32 | (u32::from(v.slot_cursor.is_some()) << 12),
                );
                let mut modes = list_modes(party_flags, v.view.party_names.len() as u32);
                if let Some(r) = v.slot_cursor {
                    modes.extend(list_modes(
                        crate::menu::window_painters::ChoiceFlags(u32::from(r)),
                        v.pictogram_rows as u32 + 1,
                    ));
                }
                let from = sprites.len();
                sprites.extend(crate::equip_screen_sprites_for(
                    rects,
                    v.pictogram_rows,
                    v.view.layout,
                    ctx.rects.pen(window_ids::EQUIP_MAIN),
                    ctx.rects.pen(window_ids::EQUIP_PARTY),
                    v.view.party_names.len(),
                    // The character word: the row, with bit `0x1000` once
                    // the slot browse has taken the pad (`0x801D9A4C`). The
                    // character picker is the browse form with the slot hand
                    // hidden, which is the form `slot_cursor` is `None` in.
                    crate::menu::window_painters::ChoiceFlags(
                        v.char_slot as u32 | (u32::from(v.slot_cursor.is_some()) << 12),
                    ),
                    v.slot_cursor
                        .map(|r| crate::menu::window_painters::ChoiceFlags(u32::from(r))),
                    v.hand_bob,
                    ctx.origin,
                    ctx.scale,
                ));
                mark_hands(ctx, &mut hands, &sprites, from, &modes);
            }
            if browse {
                // Window 22's second pass closes both lists: the frame that
                // requests another screen draws without it.
                second_pass = Some((texts.len(), sprites.len()));
                texts.extend(crate::equip_second_pass_draws(
                    ctx.font,
                    ctx.rects.table().map(|t| &t.labels),
                    v.view,
                    ctx.rects.pen(window_ids::EQUIP_LIST),
                    ctx.rects.pen(window_ids::EQUIP_MAIN),
                ));
                if let Some(rects) = ctx.chrome {
                    sprites.extend(crate::equip_best_change_sprites_for(
                        rects,
                        v.best_rows,
                        v.view.layout,
                        ctx.rects.pen(window_ids::EQUIP_MAIN),
                        ctx.origin,
                        ctx.scale,
                    ));
                }
            }
            // The slot browse's item panel, inside window 22: the worn item
            // of the hovered slot row over two shade boxes.
            if browse && let Some(info) = v.browse_info.as_ref() {
                let (draws, boxes) = crate::equip_browse_info_draws(
                    ctx.font,
                    ctx.rects.pen(window_ids::EQUIP_MAIN),
                    info,
                    v.view.layout,
                );
                texts.extend(draws);
                for b in boxes {
                    sprites.extend(ctx.frame_around(b));
                }
            }
        }
        PauseScreen::Generic(content) => {
            sprites.extend(ctx.generic_frame());
            texts.extend(match content {
                GenericContent::Arts(args) => {
                    crate::tactical_arts_editor_draws_for(ctx.font, args, GENERIC_PEN)
                }
                GenericContent::SpellMenu(args) => {
                    crate::spell_menu_draws_for(ctx.font, args, (32, 32))
                }
                GenericContent::Inventory(args) => {
                    crate::inventory_use_draws_for(ctx.font, args, GENERIC_PEN)
                }
                GenericContent::ListOrder(args) => {
                    crate::list_order_draws_for(ctx.font, args, (32, 32))
                }
                GenericContent::Prebuilt(draws) => draws,
            });
        }
        PauseScreen::ContextNotice { lines } => {
            if ctx
                .rects
                .table()
                .and_then(|t| painter_at(t, WIN_CONTEXT_NOTICE, MenuWindowPainter::LabelList))
                .is_none()
            {
                return PauseMenuDraws::default();
            }
            let (out, cursor) =
                label_list_draws_for(ctx.font, ctx.rects.painter_rect(WIN_CONTEXT_NOTICE), lines);
            texts.extend(out);
            texts.extend(ctx.hand(cursor.x, cursor.y));
        }
        PauseScreen::ContextReady {
            headings,
            choices,
            cursor,
        } => {
            if ctx
                .rects
                .table()
                .and_then(|t| {
                    painter_at(t, WIN_CONTEXT_READY, MenuWindowPainter::TwoLineChoicePanel)
                })
                .is_none()
            {
                return PauseMenuDraws::default();
            }
            let (out, marks) = two_line_choice_panel_draws_for(
                ctx.font,
                ctx.rects.painter_rect(WIN_CONTEXT_READY),
                headings,
                choices,
                ChoiceFlags(cursor),
            );
            texts.extend(out);
            for s in marks {
                texts.extend(ctx.hand(s.x, s.y));
            }
        }
    }
    crate::scale_stage_text_draws(&mut texts, ctx.origin, ctx.scale);
    PauseMenuDraws {
        texts,
        sprites,
        hands,
        modal: modal_tail,
        second_pass,
        panel_texts,
        leaving: None,
        cancelled: None,
        list_parent: false,
    }
}

/// Mark the hand sprites `sprites[from..]` holds (the chrome's hand cell),
/// in order, with `modes`; a hand past the list is still.
fn mark_hands(
    ctx: &PauseMenuCtx,
    hands: &mut Vec<HandMark>,
    sprites: &[SpriteDraw],
    from: usize,
    modes: &[u8],
) {
    let Some(cell) = ctx.chrome.map(|r| r.cursor) else {
        return;
    };
    let k = ctx.scale.max(1) as i32;
    let found = sprites
        .iter()
        .enumerate()
        .skip(from)
        .filter(|(_, d)| d.src == cell);
    for (n, (i, d)) in found.enumerate() {
        hands.push(HandMark {
            sprite: i,
            kind: 0,
            x: (d.dst.0 - ctx.origin.0) / k,
            y: (d.dst.1 - ctx.origin.1) / k,
            mode: modes.get(n).copied().unwrap_or(0),
            scale: ctx.scale,
            bob: (0, 0),
        });
    }
}

/// Mark the pager triangles among `sprites[from..]` - kind `2` the left,
/// kind `3` the right - in `mode`.
fn mark_pagers(
    ctx: &PauseMenuCtx,
    hands: &mut Vec<HandMark>,
    sprites: &[SpriteDraw],
    from: usize,
    mode: u8,
) {
    let Some(rects) = ctx.chrome else {
        return;
    };
    let k = ctx.scale.max(1) as i32;
    for (i, d) in sprites.iter().enumerate().skip(from) {
        let kind = if d.src == rects.pager_left {
            2
        } else if d.src == rects.pager_right {
            3
        } else {
            continue;
        };
        hands.push(HandMark {
            sprite: i,
            kind,
            x: (d.dst.0 - ctx.origin.0) / k,
            y: (d.dst.1 - ctx.origin.1) / k,
            mode,
            scale: ctx.scale,
            bob: (0, 0),
        });
    }
}

/// A list's hands by its cursor word (`ChoiceFlags`) over `rows` rows: the
/// modes `0x801CFE24..0x801CFE70` computes (still under `0x1000`, clocked
/// on every row under `0x2000`, else animated on the cursor row).
fn list_modes(flags: ChoiceFlags, rows: u32) -> Vec<u8> {
    (0..rows).filter_map(|n| flags.marker_variant(n)).collect()
}

/// A target panel's hands: animated on the picked row, clocked on every
/// row of an all-party pick, still once the confirm has staged (`0x1000`).
fn target_modes(c: crate::TargetPanelCursor, rows: usize) -> Vec<u8> {
    match c {
        crate::TargetPanelCursor::Hidden => Vec::new(),
        crate::TargetPanelCursor::Single { pressed, .. } => vec![u8::from(!pressed)],
        crate::TargetPanelCursor::All { pressed } => vec![if pressed { 0 } else { 4 }; rows],
    }
}

/// Owned-string flavour of the Equip screen's inputs, as
/// `engine-menus::pause_screens::equip_screen_model` hands them over.
///
/// The borrow from owned model to `EquipScreenView` was written out twice -
/// once per host - so it lives here beside the composition instead. This
/// crate cannot name the model type (it does not depend on `engine-core`),
/// but it can take its fields as plain slices, which is all the borrow ever
/// needed.
/// Window 24's panel content as a host hands it over - the owned-string
/// model borrowed into `&str`s, the same seam the rest of
/// [`EquipComposeInput`] uses.
#[derive(Debug, Clone, Copy)]
pub struct EquipInfoInput<'a> {
    pub name: &'a str,
    /// Bag count, echoed beside the name.
    pub count: u16,
    pub desc: &'a str,
    /// An accessory's two passive lines.
    pub passive: Option<(&'a str, &'a str)>,
    /// The detail printer's output, when the disc tables are up.
    pub detail: Option<crate::PauseItemDetail<'a>>,
    /// The scope icon's font cell ([`crate::PauseItemInfo::scope`]).
    pub scope: Option<u16>,
}

/// Window 25's panel content as a host hands it over: the two eight-word
/// blocks, the record's HP / MP maxima and the four values the compare
/// category is resolved from.
///
/// It mirrors `engine-menus::pause_screens::EquipCompareModel` field for
/// field. The resolution itself stays here, in
/// [`crate::active_compare_category`], because the two guards that decide it
/// are part of the renderer's own control flow rather than of the model.
#[derive(Debug, Clone, Copy)]
pub struct EquipCompareInput<'a> {
    pub name: &'a str,
    pub current: crate::EquipStatBlock,
    pub candidate: crate::EquipStatBlock,
    pub hp_max: u16,
    pub mp_max: u16,
    pub slot_row: i32,
    pub staged_id: i32,
    pub staged_category: u8,
    pub equipped_id: u8,
    pub equipped_category: u8,
}

pub struct EquipComposeInput<'a> {
    pub party_names: &'a [String],
    pub slot_labels: &'a [String],
    pub slot_items: &'a [String],
    pub candidate_names: &'a [String],
    pub candidate_icons: &'a [u8],
    /// The list kernel's blink gate this frame.
    pub arrows_blink: bool,
    /// The kernel drives the candidate list this frame.
    pub list_live: bool,
    /// `(label, current, preview)` rows of the main window's compare block.
    pub stat_compare: &'a [(&'static str, u16, u16)],
    /// The Best Equipment row's change list, `(armament row, pick name)`.
    pub best_changes: &'a [(u8, String)],
    pub phase: crate::EquipDrawPhase,
    pub cursor: u16,
    pub active_slot: u8,
    pub char_slot: usize,
    pub slot_cursor: Option<u16>,
    /// The hands' bob this frame.
    pub hand_bob: crate::menu::window_painters::HandBob,
    pub pictogram_rows: usize,
    /// Emit ASCII `>` cursors (no chrome atlas to draw the hand sprite).
    pub text_cursor: bool,
    /// The hovered candidate's info-panel row. `None` outside the candidate
    /// step, which is the phase window 24 is open in.
    pub info: Option<EquipInfoInput<'a>>,
    /// The worn item on the hovered slot row, for the slot browse's own
    /// panel inside window 22. `None` off a filled slot row.
    pub browse_info: Option<EquipInfoInput<'a>>,
    /// Window 25's stat-compare panel, open in the same step as window 24.
    pub compare: Option<EquipCompareInput<'a>>,
}

/// Borrow an [`EquipComposeInput`] into the equip screen's view and compose
/// it - the whole Equip sub-screen, texts and sprites.
pub fn equip_screen_compose(ctx: &PauseMenuCtx, input: &EquipComposeInput<'_>) -> PauseMenuDraws {
    let party_names: Vec<&str> = input.party_names.iter().map(String::as_str).collect();
    let slots: Vec<crate::EquipSlotRow<'_>> = input
        .slot_labels
        .iter()
        .zip(input.slot_items.iter())
        .map(|(label, current_name)| crate::EquipSlotRow {
            label,
            current_name,
        })
        .collect();
    let candidates: Vec<crate::EquipCandidateRow<'_>> = input
        .candidate_names
        .iter()
        .zip(input.candidate_icons.iter())
        .map(|(name, icon)| crate::EquipCandidateRow { name, icon: *icon })
        .collect();
    let stat_compare: Vec<crate::EquipStatRow<'_>> = input
        .stat_compare
        .iter()
        .map(|(label, current, preview)| crate::EquipStatRow {
            label,
            current: *current,
            preview: *preview,
        })
        .collect();
    let best_changes: Vec<(u8, &str)> = input
        .best_changes
        .iter()
        .map(|(row, name)| (*row, name.as_str()))
        .collect();
    let best_rows: Vec<u8> = input.best_changes.iter().map(|(row, _)| *row).collect();
    fn info_of<'a>(i: EquipInfoInput<'a>) -> crate::PauseItemInfo<'a> {
        crate::PauseItemInfo {
            name: i.name,
            count: i.count,
            desc: i.desc,
            passive: i.passive,
            detail: i.detail,
            scope: i.scope,
        }
    }
    let view = EquipScreenView {
        party_names: &party_names,
        party_cursor: input.char_slot,
        slots: &slots,
        candidates: &candidates,
        stat_compare: &stat_compare,
        best_changes: &best_changes,
        phase: input.phase,
        cursor: input.cursor,
        active_slot: input.active_slot,
        layout: ctx.rects.equip_layout(),
        text_cursor: input.text_cursor,
    };
    pause_screen_draws(
        ctx,
        PauseScreen::Equip(EquipComposeView {
            view: &view,
            char_slot: input.char_slot,
            slot_cursor: input.slot_cursor,
            hand_bob: input.hand_bob,
            pictogram_rows: input.pictogram_rows,
            candidate_icons: input.candidate_icons,
            arrows_blink: input.arrows_blink,
            list_live: input.list_live,
            best_rows: &best_rows,
            info: input.info.map(info_of),
            browse_info: input.browse_info.map(info_of),
            compare: input.compare,
        }),
    )
}

/// Window 8 - the art-learned notice, drawn over whichever menu screen is
/// current while the shared menu runtime holds the beat a Hyper-Art book use
/// armed. Same shape and gating as [`spell_level_notice_draws`]: content
/// only, off the disc-parsed id-8 rect, nothing without the real table.
pub fn art_learned_notice_draws(ctx: &PauseMenuCtx, lines: &[Vec<u8>]) -> Vec<TextDraw> {
    let Some(_) = ctx
        .rects
        .table()
        .and_then(|t| painter_at(t, WIN_ART_LEARNED_NOTICE, MenuWindowPainter::NotifyPrompt))
    else {
        return Vec::new();
    };
    let rect = ctx.rects.painter_rect(WIN_ART_LEARNED_NOTICE);
    let (mut out, cursor) = notify_prompt_draws_for(ctx.font, rect, lines);
    if !ctx.chrome_present() {
        out.extend(ctx.hand(cursor.x, cursor.y));
    }
    crate::scale_stage_text_draws(&mut out, ctx.origin, ctx.scale);
    out
}

/// The frames of the modal notice windows the menu runtime holds this
/// frame: window 7 (spell level-up) when `spell` is set, window 8 (art
/// learned) when `art` is set. Retail opens each through the widget VM's
/// `[open window N]` script (`0x801E4D50` / `0x801E4C60`), and an opened
/// descriptor window is framed like every other menu window; the text halves
/// ([`spell_level_notice_draws`], [`art_learned_notice_draws`]) draw only
/// the content, so without this the notice printed as bare text over the
/// screen below. Gated on the same disc-table painter check as the text, so
/// a frame never draws around a notice whose text cannot.
pub fn menu_notice_chrome(ctx: &PauseMenuCtx, spell: bool, art: bool) -> Vec<SpriteDraw> {
    let Some(table) = ctx.rects.table() else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    if spell && painter_at(table, WIN_MAGIC_LEVEL_NOTICE, MenuWindowPainter::CharPrompt).is_some() {
        ids.push(WIN_MAGIC_LEVEL_NOTICE);
    }
    if art
        && painter_at(
            table,
            WIN_ART_LEARNED_NOTICE,
            MenuWindowPainter::NotifyPrompt,
        )
        .is_some()
    {
        ids.push(WIN_ART_LEARNED_NOTICE);
    }
    ctx.window_chrome(&ids)
}

/// The notice the menu runtime holds, as [`MenuRects::with_notice`] takes it.
pub fn held_notice(spell: bool, art: bool) -> Option<usize> {
    match (spell, art) {
        (_, true) => Some(WIN_ART_LEARNED_NOTICE),
        (true, false) => Some(WIN_MAGIC_LEVEL_NOTICE),
        _ => None,
    }
}

/// Add the held notices' text to the menu's text list: `spell` the spell
/// level-up line, `art` the art-learned lines. The text under a notice's
/// window goes ([`occlude_under_menu_notices`]), or is cut where the UI
/// layout puts the window ([`PauseScreenCarry::push_modal`]).
pub fn add_notice_texts(
    ctx: &PauseMenuCtx,
    spell: Option<&[u8]>,
    art: Option<&[Vec<u8>]>,
    carry: &mut PauseScreenCarry,
    texts: &mut Vec<TextDraw>,
) {
    if !carry.defer {
        occlude_under_menu_notices(ctx, spell.is_some(), art.is_some(), texts);
    }
    if let Some(line) = spell {
        let draws = spell_level_notice_draws(ctx, line);
        carry.push_modal(ctx, WIN_MAGIC_LEVEL_NOTICE, draws, texts);
    }
    if let Some(lines) = art {
        let draws = art_learned_notice_draws(ctx, lines);
        carry.push_modal(ctx, WIN_ART_LEARNED_NOTICE, draws, texts);
    }
}

/// Where a held notice's painter draws its page mark: `(WX + 0xE6, WY + 0xD)`
/// for both (`FUN_801DCCB4`, `FUN_801DCD58`), kind `1` of the cursor
/// primitive in mode `1`.
pub fn notice_mark_pos(rects: &MenuRects, notice: usize) -> (i32, i32) {
    let (x, y, _, _) = rects.rect(notice);
    (x + 0xE6, y + 0x0D)
}

/// Add the held notices' frames to the menu's sprite list
/// ([`menu_notice_chrome`]), each with its page mark `mark`: the atlas cell
/// of the frame the mark shows.
pub fn add_notice_sprites(
    ctx: &PauseMenuCtx,
    spell: bool,
    art: bool,
    mark: (u32, u32, u32, u32),
    carry: &mut PauseScreenCarry,
    sprites: &mut Vec<SpriteDraw>,
) {
    for (id, (spell, art)) in [
        (WIN_MAGIC_LEVEL_NOTICE, (spell, false)),
        (WIN_ART_LEARNED_NOTICE, (false, art)),
    ] {
        let mut draws = menu_notice_chrome(ctx, spell, art);
        if !draws.is_empty() {
            let pos = notice_mark_pos(&ctx.rects, id);
            crate::push_page_mark(
                &mut draws,
                crate::notice_mark_sprite(mark, pos, ctx.origin, ctx.scale),
            );
        }
        carry.push_modal(ctx, id, draws, sprites);
    }
}

/// Drop the glyphs of the screen below that a notice window covers. A host
/// draws every frame's sprites before its text, so a framed notice cannot
/// hide the text of the window it opens over; retail draws the notice's
/// window after the screen's, and its body covers whatever text sat under
/// it. Run over the screen's text before the notice's own text is added.
/// A glyph keeps what lies outside a held notice's frame
/// ([`MenuRects::frame_rect`], [`clip_text_under_frame`]); the same painter gate as
/// [`menu_notice_chrome`], so nothing is hidden behind a frame that does not
/// draw.
pub fn occlude_under_menu_notices(
    ctx: &PauseMenuCtx,
    spell: bool,
    art: bool,
    texts: &mut Vec<TextDraw>,
) {
    let Some(table) = ctx.rects.table() else {
        return;
    };
    let mut frames = Vec::new();
    if spell && painter_at(table, WIN_MAGIC_LEVEL_NOTICE, MenuWindowPainter::CharPrompt).is_some() {
        frames.push(ctx.rects.frame_rect(WIN_MAGIC_LEVEL_NOTICE));
    }
    if art
        && painter_at(
            table,
            WIN_ART_LEARNED_NOTICE,
            MenuWindowPainter::NotifyPrompt,
        )
        .is_some()
    {
        frames.push(ctx.rects.frame_rect(WIN_ART_LEARNED_NOTICE));
    }
    if frames.is_empty() {
        return;
    }
    let scale = ctx.scale.max(1) as i32;
    let (ox, oy) = ctx.origin;
    for (x, y, w, h) in frames {
        clip_text_under_frame(
            texts,
            (ox + x * scale, oy + y * scale, w * scale, h * scale),
        );
    }
}

/// Window 7 - the spell level-up notice, drawn over whichever menu screen is
/// current while the shared menu runtime holds the beat a leveled menu cast
/// armed.
///
/// Content-only, off the disc-parsed id-7 rect: like the shop's descriptor
/// windows it draws only when the real table is present, because the painter
/// is dispatched on the descriptor's renderer.
pub fn spell_level_notice_draws(ctx: &PauseMenuCtx, line: &[u8]) -> Vec<TextDraw> {
    let Some(_) = ctx
        .rects
        .table()
        .and_then(|t| painter_at(t, WIN_MAGIC_LEVEL_NOTICE, MenuWindowPainter::CharPrompt))
    else {
        return Vec::new();
    };
    let rect = ctx.rects.painter_rect(WIN_MAGIC_LEVEL_NOTICE);
    let (mut out, cursor) = char_prompt_draws_for(ctx.font, rect, line);
    if !ctx.chrome_present() {
        out.extend(ctx.hand(cursor.x, cursor.y));
    }
    crate::scale_stage_text_draws(&mut out, ctx.origin, ctx.scale);
    out
}

#[cfg(test)]
mod money_box_tests {
    use super::*;

    /// The menu-open rewrite: `y = 0xB4, h = 0x18`, one row taller and one
    /// row higher with the coin row - whatever the descriptor's own `y`.
    #[test]
    fn the_money_box_grows_upward_by_one_row_with_the_coin_row() {
        let desc = (24, 178, 104, 24);
        assert_eq!(money_box_rect(desc, None), (24, 180, 104, 24));
        assert_eq!(money_box_rect(desc, Some(0)), (24, 166, 104, 38));
    }

    /// With the coin row the box draws three value rows at the 14-px pitch:
    /// gold, coins, then the clock.
    #[test]
    fn the_coin_row_sits_between_gold_and_the_clock() {
        let font = legaia_font::synthetic_for_tests();
        let rows_of = |draws: &[TextDraw]| -> Vec<i32> {
            let ys: std::collections::BTreeSet<i32> = draws.iter().map(|d| d.dst.1).collect();
            ys.into_iter().collect()
        };
        let with =
            crate::field_menu_draws_for(&font, &[], 0, 5, 3671, Some(42), (24, 24), (24, 166));
        assert_eq!(rows_of(&with), [166, 180, 194]);
        let without =
            crate::field_menu_draws_for(&font, &[], 0, 5, 3671, None, (24, 24), (24, 180));
        assert_eq!(rows_of(&without), [180, 194]);
    }
}

#[cfg(test)]
mod clip_under_window_tests {
    use super::*;

    fn quad(x: i32, y: i32, w: u32, h: u32) -> TextDraw {
        TextDraw {
            dst: (x, y, w, h),
            src: (100, 200, w, h),
            color: [1.0; 4],
        }
    }

    /// Frame `(92..108, 92..108)` round the content rect `(100, 100, 0, 0)`.
    #[test]
    fn a_modal_covers_the_part_of_a_glyph_inside_its_frame() {
        // Outside: untouched.
        let mut t = vec![quad(0, 0, 8, 8)];
        clip_text_under_window(&mut t, (100, 100, 0, 0));
        assert_eq!(t[0].dst, (0, 0, 8, 8));
        // Inside: gone.
        let mut t = vec![quad(95, 95, 8, 8)];
        clip_text_under_window(&mut t, (100, 100, 0, 0));
        assert!(t.is_empty());
        // Across the left edge: the part left of it, with its own texels.
        let mut t = vec![quad(88, 95, 8, 8)];
        clip_text_under_window(&mut t, (100, 100, 0, 0));
        assert_eq!(t.len(), 1);
        assert_eq!((t[0].dst, t[0].src), ((88, 95, 4, 8), (100, 200, 4, 8)));
        // Across a corner: the band above and the band beside, the band keeping
        // its texels; a quad only brushing the frame's corner keeps the rest.
        let mut t = vec![quad(104, 104, 8, 8)];
        clip_text_under_window(&mut t, (100, 100, 0, 0));
        assert_eq!(t.len(), 2);
        assert_eq!((t[0].dst, t[0].src), ((104, 108, 8, 4), (100, 204, 8, 4)));
        assert_eq!((t[1].dst, t[1].src), ((108, 104, 4, 4), (104, 200, 4, 4)));
    }
}

/// Clip quads to the 320x240 stage at `origin` / `scale` (surface pixels).
///
/// Retail's windows park and slide off the display's edges, and the TV shows
/// nothing past them; a host surface wider or taller than the stage would
/// show a parked or sliding window in its margins. Each quad is trimmed to
/// the stage, its source rect trimmed in proportion; a quad wholly outside
/// keeps its slot with a zero-sized destination, so an index into the list
/// (the page's save-screen darken marker) stays valid.
pub fn clip_to_stage(draws: &mut [TextDraw], origin: (i32, i32), scale: u32) {
    clip_to_stage_with(draws, origin, scale, &MenuRects::default());
}

/// [`clip_to_stage`] that lets a widened list window
/// ([`MenuRects::with_list_columns`]) reach past the stage: a draw whose
/// centre is in the widened list's frame (where the walker has it this
/// frame) clips to that frame instead, so the extra column survives to the
/// UI layout, which places it inside the wide frame. With one column it is
/// [`clip_to_stage`].
pub fn clip_to_stage_with(
    draws: &mut [TextDraw],
    origin: (i32, i32),
    scale: u32,
    rects: &MenuRects,
) {
    clip_to_stage_and_sides(draws, origin, scale, rects, 0);
}

/// [`clip_to_stage_with`] for a stage with `side` stage pixels of room past
/// each side: the Save / Load screen where the widescreen UI layout places
/// it, whose boxes slide in across the whole frame
/// (`SaveSelectOverlayView::side`). Cut at the stage's own edge they came in
/// behind an edge in the middle of the picture.
pub fn clip_to_stage_and_sides(
    draws: &mut [TextDraw],
    origin: (i32, i32),
    scale: u32,
    rects: &MenuRects,
    side: i32,
) {
    let s = scale.max(1) as i64;
    let (sx0, sy0) = (i64::from(origin.0), i64::from(origin.1));
    let stage = (
        sx0 - i64::from(side) * s,
        sy0,
        sx0 + (i64::from(crate::BOOT_UI_STAGE_W) + i64::from(side)) * s,
        sy0 + i64::from(crate::BOOT_UI_STAGE_H) * s,
    );
    let widened: Vec<(i64, i64, i64, i64)> = if rects.list_columns() > 1 {
        MenuRects::WIDENED_LISTS
            .iter()
            .filter(|&&id| rects.live_origin(id).is_some())
            .map(|&id| {
                let (x, y, w, h) = rects.frame_rect(id);
                let (x, y) = (sx0 + i64::from(x) * s, sy0 + i64::from(y) * s);
                (x, y, x + i64::from(w) * s, y + i64::from(h) * s)
            })
            .collect()
    } else {
        Vec::new()
    };
    for d in draws.iter_mut() {
        let (cx, cy) = (
            i64::from(d.dst.0) + i64::from(d.dst.2) / 2,
            i64::from(d.dst.1) + i64::from(d.dst.3) / 2,
        );
        let (x0, y0, x1, y1) = widened
            .iter()
            .copied()
            .find(|&(x0, y0, x1, y1)| cx >= x0 && cx < x1 && cy >= y0 && cy < y1)
            .unwrap_or(stage);
        let (dx, dy, dw, dh) = (
            i64::from(d.dst.0),
            i64::from(d.dst.1),
            i64::from(d.dst.2),
            i64::from(d.dst.3),
        );
        if dw == 0 || dh == 0 {
            continue;
        }
        let (sx, sy, sw, sh) = (
            i64::from(d.src.0),
            i64::from(d.src.1),
            i64::from(d.src.2),
            i64::from(d.src.3),
        );
        let (cx0, cy0) = (dx.max(x0), dy.max(y0));
        let (cx1, cy1) = ((dx + dw).min(x1), (dy + dh).min(y1));
        if cx1 <= cx0 || cy1 <= cy0 {
            d.dst = (d.dst.0, d.dst.1, 0, 0);
            continue;
        }
        if (cx0, cy0, cx1, cy1) == (dx, dy, dx + dw, dy + dh) {
            continue;
        }
        let nsx = sx + (cx0 - dx) * sw / dw;
        let nsy = sy + (cy0 - dy) * sh / dh;
        let nsw = (sx + (cx1 - dx) * sw / dw - nsx).max(0);
        let nsh = (sy + (cy1 - dy) * sh / dh - nsy).max(0);
        d.dst = (
            cx0 as i32,
            cy0 as i32,
            (cx1 - cx0) as u32,
            (cy1 - cy0) as u32,
        );
        d.src = (nsx as u32, nsy as u32, nsw as u32, nsh as u32);
    }
}

/// [`clip_to_stage_with`] for a menu the widescreen UI layout places
/// (`ui_layout::apply_windows_measured`): a draw that belongs to one of
/// `windows` is kept whole while any part of its window is on the stage, and
/// dropped (a zero-sized destination, its slot kept) once the window is
/// wholly off it; a draw in no window clips as [`clip_to_stage_with`] does.
///
/// The layout moves each window to its place in the wide frame, so the
/// stage's edge no longer lands on the frame's: trimmed at the stage, a
/// window sliding in from its park showed the trimmed part as a cutout
/// where the layout had put it, inside the frame. Whole, a window comes in
/// complete from the frame it slid into; a parked window, off the stage,
/// still shows nowhere.
///
/// A draw's window is the one `owners` names by its home (index for index;
/// [`PauseScreenCarry::owners`]), else the smallest of `windows` (stage
/// rects, as drawn this frame) holding the whole draw, else the smallest
/// holding its centre - the UI layout's own rule.
pub fn clip_to_stage_by_window(
    draws: &mut [TextDraw],
    origin: (i32, i32),
    scale: u32,
    rects: &MenuRects,
    windows: &[crate::ui_layout::WindowElement],
    owners: &[Option<[i32; 4]>],
) {
    let s = scale.max(1) as f32;
    let (ox, oy) = (origin.0 as f32, origin.1 as f32);
    let stage = [
        0.0,
        0.0,
        crate::BOOT_UI_STAGE_W as f32,
        crate::BOOT_UI_STAGE_H as f32,
    ];
    let boxes: Vec<[f32; 4]> = windows
        .iter()
        .map(|w| {
            let [x, y, ww, hh] = w.drawn.map(|v| v as f32);
            [x, y, x + ww, y + hh]
        })
        .collect();
    let on_stage =
        |b: &[f32; 4]| b[0] < stage[2] && b[2] > stage[0] && b[1] < stage[3] && b[3] > stage[1];
    let area = |b: &[f32; 4]| (b[2] - b[0]) * (b[3] - b[1]);
    let mut loose: Vec<usize> = Vec::new();
    for (i, d) in draws.iter_mut().enumerate() {
        if d.dst.2 == 0 || d.dst.3 == 0 {
            continue;
        }
        let r = [
            (d.dst.0 as f32 - ox) / s,
            (d.dst.1 as f32 - oy) / s,
            (d.dst.0 as f32 + d.dst.2 as f32 - ox) / s,
            (d.dst.1 as f32 + d.dst.3 as f32 - oy) / s,
        ];
        let (cx, cy) = ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
        let smallest = |holds: &dyn Fn(&[f32; 4]) -> bool| {
            boxes
                .iter()
                .filter(|b| holds(b))
                .min_by(|a, b| area(a).total_cmp(&area(b)))
        };
        // A cursor a window draws past its frame is that window's
        // (`WindowElement::reach`, the UI layout's rule).
        let small = r[2] - r[0] <= 24.0 && r[3] - r[1] <= 24.0;
        let reached = windows
            .iter()
            .zip(&boxes)
            .find(|(w, _)| {
                small
                    && w.reach.is_some_and(|[x, y, ww, hh]| {
                        let (x, y, ww, hh) = (x as f32, y as f32, ww as f32, hh as f32);
                        r[0] >= x && r[1] >= y && r[2] <= x + ww && r[3] <= y + hh
                    })
            })
            .map(|(_, b)| b);
        let named = owners
            .get(i)
            .copied()
            .flatten()
            .and_then(|home| crate::ui_layout::window_by_home(windows, home, r))
            .map(|w| &boxes[w]);
        let window = reached
            .or(named)
            .or_else(|| smallest(&|b| r[0] >= b[0] && r[1] >= b[1] && r[2] <= b[2] && r[3] <= b[3]))
            .or_else(|| smallest(&|b| cx >= b[0] && cx < b[2] && cy >= b[1] && cy < b[3]));
        match window {
            Some(b) if on_stage(b) => {}
            Some(_) => d.dst = (d.dst.0, d.dst.1, 0, 0),
            None => loose.push(i),
        }
    }
    if loose.is_empty() {
        return;
    }
    let mut rest: Vec<TextDraw> = loose.iter().map(|&i| draws[i]).collect();
    clip_to_stage_with(&mut rest, origin, scale, rects);
    for (&i, d) in loose.iter().zip(rest) {
        draws[i] = d;
    }
}

#[cfg(test)]
mod clip_to_stage_tests {
    use super::*;

    fn quad(dst: (i32, i32, u32, u32), src: (u32, u32, u32, u32)) -> TextDraw {
        TextDraw {
            dst,
            src,
            color: [1.0; 4],
        }
    }

    /// Stage scale 2 at x 320: a quad straddling the left edge is trimmed to
    /// it with its source in proportion, one wholly in the margin keeps its
    /// slot at zero size, one inside is untouched.
    #[test]
    fn quads_are_trimmed_to_the_stage() {
        let mut d = vec![
            quad((300, 10, 40, 16), (0, 0, 20, 8)),
            quad((100, 10, 40, 16), (0, 0, 20, 8)),
            quad((400, 10, 40, 16), (4, 4, 20, 8)),
            quad((950, 470, 20, 20), (0, 0, 10, 10)),
        ];
        clip_to_stage(&mut d, (320, 0), 2);
        assert_eq!((d[0].dst, d[0].src), ((320, 10, 20, 16), (10, 0, 10, 8)));
        assert_eq!((d[1].dst.2, d[1].dst.3), (0, 0));
        assert_eq!((d[2].dst, d[2].src), ((400, 10, 40, 16), (4, 4, 20, 8)));
        assert_eq!((d[3].dst, d[3].src), ((950, 470, 10, 10), (0, 0, 5, 5)));
    }

    fn window(drawn: [i32; 4]) -> crate::ui_layout::WindowElement {
        crate::ui_layout::WindowElement {
            drawn,
            home: drawn,
            role: crate::ui_layout::WindowRole::Open,
            reach: None,
            side: None,
        }
    }

    /// Placed by the UI layout, a window half off the stage keeps every
    /// draw whole, a window wholly off it shows nothing, and a draw in no
    /// window trims to the stage as before.
    #[test]
    fn windows_clip_whole_where_the_layout_places_them() {
        // Stage scale 2 at x 320: a window from stage x -40 to 60 (half in),
        // one at 330..400 (wholly past the right edge).
        let windows = [window([-40, 10, 100, 50]), window([330, 10, 70, 50])];
        let mut d = vec![
            // In the half-in window, straddling the stage's left edge.
            quad((300, 40, 40, 16), (0, 0, 20, 8)),
            // In the half-in window, wholly in the margin.
            quad((250, 40, 20, 16), (0, 0, 10, 8)),
            // In the parked window.
            quad((990, 40, 20, 16), (0, 0, 10, 8)),
            // In no window, straddling the left edge.
            quad((300, 400, 40, 16), (0, 0, 20, 8)),
        ];
        clip_to_stage_by_window(&mut d, (320, 0), 2, &MenuRects::default(), &windows, &[]);
        assert_eq!(d[0].dst, (300, 40, 40, 16), "whole");
        assert_eq!(d[1].dst, (250, 40, 20, 16), "whole");
        assert_eq!(
            (d[2].dst.2, d[2].dst.3),
            (0, 0),
            "a parked window shows nothing"
        );
        assert_eq!((d[3].dst, d[3].src), ((320, 400, 20, 16), (10, 0, 10, 8)));
    }

    /// The cut a lower-id window makes lands where the layout placed both:
    /// moved apart, nothing is cut; moved onto each other, the cover cuts
    /// the higher id's draw, by where the cover draws.
    #[test]
    fn occlusion_is_cut_where_the_windows_are_placed() {
        // Window 3's frame (surface pixels) covers the left half of window
        // 9's draw on the stage.
        let frames = [(3, (0, 0, 50, 40)), (9, (25, 0, 100, 40))];
        let before = vec![
            quad((0, 0, 50, 40), (0, 0, 50, 40)),
            quad((25, 10, 100, 10), (0, 0, 100, 10)),
        ];
        let ids = [Some(3), Some(9)];
        // The layout moved window 3 away (x + 400): nothing cut.
        let mut placed = before.clone();
        placed[0].dst.0 += 400;
        let rest = occlude_placed(
            &mut [PlacedList {
                placed: &mut placed,
                before: &before,
                at: 0,
                ids: &ids,
                sprites: false,
            }],
            &frames,
        );
        assert!(rest.is_empty());
        assert_eq!(placed[1].dst, (25, 10, 100, 10));
        // Left where it was: window 9's draw keeps its part right of 3.
        let mut placed = before.clone();
        let rest = occlude_placed(
            &mut [PlacedList {
                placed: &mut placed,
                before: &before,
                at: 0,
                ids: &ids,
                sprites: false,
            }],
            &frames,
        );
        assert!(rest.is_empty());
        assert_eq!(
            (placed[1].dst, placed[1].src),
            ((50, 10, 75, 10), (25, 0, 75, 10))
        );
        assert_eq!(placed[0].dst, (0, 0, 50, 40), "the lower id is never cut");
    }

    /// A letter under a window's corner shows on two sides of it: both parts
    /// draw, one in place and one returned.
    #[test]
    fn a_draw_under_a_corner_keeps_both_its_parts() {
        let frames = [(3, (4, 0, 60, 10)), (9, (0, 0, 64, 40))];
        let before = vec![
            quad((4, 0, 60, 10), (0, 0, 60, 10)),
            quad((0, 0, 14, 15), (0, 0, 14, 15)),
        ];
        let mut placed = before.clone();
        let rest = occlude_placed(
            &mut [PlacedList {
                placed: &mut placed,
                before: &before,
                at: 0,
                ids: &[Some(3), Some(9)],
                sprites: false,
            }],
            &frames,
        );
        assert_eq!(placed[1].dst, (0, 10, 14, 5), "the part below");
        assert_eq!(rest.len(), 1);
        assert_eq!((rest[0].dst, rest[0].src), ((0, 0, 4, 10), (0, 0, 4, 10)));
    }

    /// A text draw given `UNDER_EVERY_WINDOW` (the Save screen's word coming
    /// in while the menu's windows slide out over it) is cut by every placed
    /// window, whatever its id, and only where that window draws.
    #[test]
    fn a_draw_under_every_window_is_cut_by_each_placed_window() {
        let frames = [(50, (0, 0, 60, 40))];
        let before = vec![quad((0, 0, 60, 40), (0, 0, 60, 40))];
        let mut placed = before.clone();
        placed[0].dst.0 += 10;
        let word_before = vec![
            quad((40, 10, 40, 10), (0, 0, 40, 10)),
            quad((100, 10, 20, 10), (0, 0, 20, 10)),
        ];
        let mut word = word_before.clone();
        let under = [Some(UNDER_EVERY_WINDOW); 2];
        let rest = occlude_placed(
            &mut [
                PlacedList {
                    placed: &mut placed,
                    before: &before,
                    at: 0,
                    ids: &[Some(50)],
                    sprites: true,
                },
                PlacedList {
                    placed: &mut word,
                    before: &word_before,
                    at: 0,
                    ids: &under,
                    sprites: false,
                },
            ],
            &frames,
        );
        assert!(rest.is_empty());
        assert_eq!(
            word[0].dst,
            (70, 10, 10, 10),
            "cut where window 50 now stands (x 10..70)"
        );
        assert_eq!(word[1].dst, (100, 10, 20, 10), "clear of it, whole");
    }

    /// A sprite list stacks its windows by order: the lower id last, on
    /// top, and nothing cut, so no part of a draw a cover would split is
    /// dropped. A draw in no window keeps its place after the draw before it.
    #[test]
    fn sprites_stack_by_id_and_are_never_cut() {
        let frames = [(3, (40, 0, 20, 40)), (9, (0, 0, 100, 40))];
        let before = vec![
            quad((40, 0, 20, 40), (0, 0, 20, 40)),
            quad((0, 10, 100, 10), (0, 0, 100, 10)),
            quad((0, 20, 8, 8), (0, 0, 8, 8)),
        ];
        let ids = [Some(3), Some(9), None];
        let mut placed = before.clone();
        let rest = occlude_placed(
            &mut [PlacedList {
                placed: &mut placed,
                before: &before,
                at: 0,
                ids: &ids,
                sprites: true,
            }],
            &frames,
        );
        assert!(rest.is_empty());
        assert_eq!(
            placed.iter().map(|d| d.dst).collect::<Vec<_>>(),
            vec![(0, 10, 100, 10), (0, 20, 8, 8), (40, 0, 20, 40)],
            "window 9's draws first, whole; window 3's last"
        );
    }
}

/// Everything window `id`'s renderer draws, as a content rect relative to
/// the window's origin: its descriptor rect, plus what the renderer paints
/// outside it - window 17's widget box at `WY + 0x38`
/// ([`crate::items_info_extra_box_rect`]) and window 49's coin row, which
/// the rewritten record ([`money_box_rect`]) stands its origin on.
fn window_draw_extent(rects: &MenuRects, id: usize) -> (i32, i32, i32, i32) {
    let (_, _, w, h) = rects.home_rect(id);
    match id {
        // The shared item-info panel draws its extra box under both windows
        // that host it ([`crate::items_info_extra_box_rect`]).
        window_ids::ITEMS_INFO | WIN_EQUIP_ITEM_INFO => (0, 0, w.max(0x90), 0x38 + 0x28),
        window_ids::TOP_MONEY_TIME => (0, 0, w, h + 0x0E),
        _ => (0, 0, w, h),
    }
}

/// A rect `(x, y, w, h)` in surface pixels.
type StageRect = (i32, i32, i32, i32);

/// The screen a pause-menu change leaves, carried on screen while retail
/// still draws it.
///
/// Retail's master tick `FUN_801DC6B4` dispatches a requested screen the
/// frame after the press, so the press frame still draws the old screen
/// whole; the new screen's phase 0 then closes the old set (`[05]`), and the
/// window walker `FUN_80031AE4` carries each closing window to its park over
/// twelve frames while the draw walker `FUN_80031D00` keeps painting its
/// content there. The port composes only the current screen, so a host keeps
/// one of these per draw list: each settled frame it holds a snapshot of
/// what was drawn and where every window stood
/// ([`MenuRects::with_live_origins`]'s origins); on a pending frame it hands
/// the snapshot back in place of the new screen; while windows close it
/// draws the snapshot's draws inside each closing window's frame, moved by
/// how far that window has travelled, under the new screen.
#[derive(Debug, Clone, Default)]
pub struct PauseScreenCarry {
    last: Option<Snapshot>,
    carried: usize,
    /// The next [`Self::frame`]'s modal window and where its draws start
    /// ([`Self::set_marks`]).
    modal: Option<(usize, usize)>,
    /// Where the next [`Self::frame`]'s settled-screen draws start
    /// ([`CarryMarks::second_pass`]).
    second_pass: Option<usize>,
    /// Where the next [`Self::frame`]'s info-panel strings start
    /// ([`CarryMarks::panels`]).
    panels: Option<usize>,
    /// The next [`Self::frame`]'s cursor sprites ([`CarryMarks::hands`]), and
    /// the last settled frame's.
    hands: Vec<HandMark>,
    last_hands: Vec<HandMark>,
    /// The next [`Self::frame`]'s list on a cancel ([`CarryMarks::cancelled`]),
    /// and the last settled frame's.
    cancelled: Option<(Vec<TextDraw>, Vec<HandMark>)>,
    last_cancelled: Option<(Vec<TextDraw>, Vec<HandMark>)>,
    /// [`CarryMarks::list_parent`] of the next [`Self::frame`].
    list_parent: bool,
    /// The bobs those take now ([`Self::set_bobs`]).
    bobs: Option<CarriedBobs>,
    /// The list draws in order ([`CarryMarks::sprites`]).
    sprites: bool,
    /// The next [`Self::frame`]'s leaving list ([`CarryMarks::leaving`]), and
    /// the last settled frame's.
    leaving: Option<(Vec<TextDraw>, Vec<HandMark>)>,
    last_leaving: Option<(Vec<TextDraw>, Vec<HandMark>)>,
    /// The last [`Self::frame`]'s modal windows' draws ([`Self::modals`]).
    modals: Vec<std::ops::Range<usize>>,
    /// The windows the last [`Self::frame`]'s list stands on, for a notice
    /// added after it ([`Self::push_modal`]).
    listed: Vec<(usize, StageRect)>,
    /// The last [`Self::frame`] handed the snapshot back whole (a press
    /// frame): every draw of it is the screen the press left.
    held: bool,
    /// Leave the windows' overlap to [`occlude_placed`]
    /// ([`Self::set_defer_occlusion`]).
    defer: bool,
    /// The last [`Self::frame`]'s windows: each output draw's window (empty
    /// when the frame carried nothing) and every window's frame, surface
    /// pixels, ascending id with the closing ones after.
    windows: (Vec<Option<usize>>, Vec<(usize, StageRect)>),
    /// [`Self::staying`].
    staying: Vec<[i32; 4]>,
    /// Each draw's window, on every deferred frame ([`Self::owners`]).
    owners: Vec<Option<usize>>,
}

/// What a [`PauseScreenCarry`] keeps of a settled frame: its draws, where
/// its windows stood, its modal window with where that one's draws start, and
/// where the draws its closing windows leave behind start.
type Snapshot = (
    Vec<TextDraw>,
    LiveWindowOrigins,
    Option<(usize, usize)>,
    usize,
);

/// Whether `d` is the second draw of the cursor sprite `body`, its doubled
/// texel column ([`crate::cursor_prim_texel_span`]).
fn is_hand_edge(body: &TextDraw, d: &TextDraw) -> bool {
    d.src.1 == body.src.1
        && d.src.2 + body.src.2 == 16
        && d.dst.1 == body.dst.1
        && d.dst.3 == body.dst.3
        && (d.dst.0 + d.dst.2 as i32 == body.dst.0 || body.dst.0 + body.dst.2 as i32 == d.dst.0)
}

/// Whether the rect `f` holds the whole of `d`.
fn holds_whole((fx, fy, fw, fh): StageRect, d: &TextDraw) -> bool {
    d.dst.0 >= fx
        && d.dst.1 >= fy
        && d.dst.0 + d.dst.2 as i32 <= fx + fw
        && d.dst.1 + d.dst.3 as i32 <= fy + fh
}

/// Each draw's window of `frames`, the `modal` one (its id and where its
/// draws start) apart: draws under a modal window are inside its frame and
/// not its own.
///
/// The window holding the whole draw, else the lowest its corner stands in.
/// Where several hold it, the window of the draw before it if it is one of
/// them, else the lowest: each window's chrome and text are emitted as one
/// run, which starts at its window's top-left. The windows of the Equip
/// screen overlap at home, and cross further as they slide in from two
/// sides: told by the corner alone, the main window's pieces over the item
/// list rode in with the list from the right and left a hole in the main
/// window coming up from below.
fn tag_windows(
    draws: &[TextDraw],
    frames: &[(usize, StageRect)],
    modal: Option<(usize, usize)>,
) -> Vec<Option<usize>> {
    let (mid, from) = modal.unzip();
    let from = from.unwrap_or(usize::MAX);
    let mut prev = None;
    draws
        .iter()
        .enumerate()
        .map(|(i, d)| {
            if i >= from {
                return mid;
            }
            let holding = || {
                frames
                    .iter()
                    .filter(|(id, f)| Some(*id) != mid && holds_whole(*f, d))
                    .map(|&(id, _)| id)
            };
            let (x, y) = (d.dst.0, d.dst.1);
            let id = holding()
                .find(|&id| Some(id) == prev)
                .or_else(|| holding().min())
                .or_else(|| {
                    frames
                        .iter()
                        .filter(|(id, _)| Some(*id) != mid)
                        .find(|(_, (fx, fy, fw, fh))| {
                            x >= *fx && x < fx + fw && y >= *fy && y < fy + fh
                        })
                        .map(|&(id, _)| id)
                });
            prev = id;
            id
        })
        .collect()
}

impl PauseScreenCarry {
    /// Drop the snapshot's draws. A screen whose windows are not on the
    /// overlay's list (Load / Save) leaves in one frame: held over that
    /// frame, its header text stood without its windows.
    pub fn drop_held_draws(&mut self) {
        if let Some((draws, _, modal, panels)) = self.last.as_mut() {
            draws.clear();
            *modal = None;
            *panels = usize::MAX;
        }
        self.last_leaving = None;
        self.last_cancelled = None;
        self.last_hands.clear();
    }

    /// Name the marks of the list the next [`Self::frame`] is handed.
    pub fn set_marks(&mut self, marks: CarryMarks) {
        self.modal = marks.modal;
        self.second_pass = marks.second_pass;
        self.panels = marks.panels;
        self.leaving = marks.leaving;
        self.hands = marks.hands;
        self.cancelled = marks.cancelled;
        self.list_parent = marks.list_parent;
        self.sprites = marks.sprites;
    }

    /// Name the bobs the hands of the screen a press left take on the next
    /// [`Self::frame`]. Unset, they stand as they were last drawn.
    pub fn set_bobs(&mut self, bobs: CarriedBobs) {
        self.bobs = Some(bobs);
    }

    /// The snapshot with its hands moved to the bob `pick` answers. A hand is
    /// one draw, or two with its doubled edge column
    /// ([`PauseMenuDraws::cursor_prim_texels`]).
    fn rebob(snap: &mut [TextDraw], hands: &[HandMark], pick: impl Fn(&HandMark) -> (i32, i32)) {
        for h in hands {
            let ((x, y), k) = (pick(h), h.scale.max(1) as i32);
            let (dx, dy) = ((x - h.bob.0) * k, (y - h.bob.1) * k);
            let Some(body) = snap.get(h.sprite).copied() else {
                continue;
            };
            let n = 1 + usize::from(
                snap.get(h.sprite + 1)
                    .is_some_and(|d| is_hand_edge(&body, d)),
            );
            for d in &mut snap[h.sprite..h.sprite + n] {
                d.dst.0 += dx;
                d.dst.1 += dy;
            }
        }
    }

    /// The last [`Self::frame`]'s draws that are a modal window's, one range
    /// for the screen a press left and one for the new one
    /// (`ui_layout::Measure::modals`).
    pub fn modals(&self) -> &[std::ops::Range<usize>] {
        &self.modals
    }

    /// Add a window the menu runtime holds over the screen (a notice, which
    /// is not on the window list) to `list`, the last [`Self::frame`]'s.
    pub fn push_modal(
        &mut self,
        ctx: &PauseMenuCtx,
        id: usize,
        draws: Vec<TextDraw>,
        list: &mut Vec<TextDraw>,
    ) {
        if draws.is_empty() {
            return;
        }
        if self.defer {
            if self.windows.0.is_empty() {
                self.windows = (tag_windows(list, &self.listed, None), self.listed.clone());
            }
            self.windows.0.resize(list.len(), None);
            self.windows.0.extend(draws.iter().map(|_| Some(id)));
            self.owners.resize(list.len(), None);
            self.owners.extend(draws.iter().map(|_| Some(id)));
            let s = ctx.scale.max(1) as i32;
            let (x, y, w, h) = ctx.rects.frame_rect(id);
            self.windows.1.push((
                id,
                (ctx.origin.0 + x * s, ctx.origin.1 + y * s, w * s, h * s),
            ));
            self.modals.push(list.len()..list.len() + draws.len());
        }
        list.extend(draws);
    }

    /// This frame's list. `now` is the current screen's composition (surface
    /// pixels at `origin` / `scale`), `origins` the live origins it was laid
    /// at (`None` outside the pause menu: the carry empties), `pending` and
    /// `closing` the window list's state
    /// (`field_menu_dispatch::pause_screen_carry`), `rects` the resolver the
    /// snapshot's window sizes come from.
    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        &mut self,
        now: Vec<TextDraw>,
        origins: Option<LiveWindowOrigins>,
        pending: bool,
        closing: &[(usize, (i32, i32))],
        rects: &MenuRects,
        origin: (i32, i32),
        scale: u32,
    ) -> Vec<TextDraw> {
        self.carried = 0;
        self.held = false;
        self.windows = Default::default();
        self.staying.clear();
        self.modals.clear();
        self.listed.clear();
        self.owners.clear();
        // A notice's draws are added after this list ([`Self::push_modal`]);
        // told by its frame, the screen's draws under it would be its own.
        let origins = origins.map(|mut o| {
            for id in [WIN_MAGIC_LEVEL_NOTICE, WIN_ART_LEARNED_NOTICE] {
                o[id] = None;
            }
            o
        });
        let closing: Vec<(usize, (i32, i32))> = closing
            .iter()
            .copied()
            .filter(|c| !is_notice_window(c.0))
            .collect();
        let closing = closing.as_slice();
        let modal = self
            .modal
            .take()
            .map(|(id, from)| (id, from.min(now.len())));
        let kept_from = self.second_pass.take().unwrap_or(usize::MAX);
        let panels = self.panels.take().unwrap_or(usize::MAX);
        let leaving = self.leaving.take();
        let hands = std::mem::take(&mut self.hands);
        let bobs = self.bobs.take();
        let cancelled = self.cancelled.take();
        let list_parent = std::mem::take(&mut self.list_parent);
        let settled = |now: &[TextDraw]| now[..kept_from.min(now.len())].to_vec();
        let Some(origins) = origins else {
            self.last = None;
            return now;
        };
        // Closing windows that stood somewhere in the snapshot: their frame
        // there (surface pixels) and how far they have moved since.
        let s = scale.max(1) as i32;
        // A window's frame (`(x, y)` its origin), surface pixels: its draw
        // extent inflated by the 8-px border.
        let frame_at = |id: usize, (x, y): (i32, i32)| -> StageRect {
            let (ex, ey, w, h) = window_draw_extent(rects, id);
            (
                origin.0 + (x + ex - 8) * s,
                origin.1 + (y + ey - 8) * s,
                (w + 16) * s,
                (h + 16) * s,
            )
        };
        let list_frames = |at: &LiveWindowOrigins| -> Vec<(usize, StageRect)> {
            at.iter()
                .enumerate()
                .filter_map(|(id, o)| o.map(|p| (id, frame_at(id, p))))
                .collect()
        };
        // A list handed back as it is: its windows are named where one
        // stands over the others, for the cut the composition left to the
        // layout (`MenuRects::layout_placed`).
        let defer = self.defer;
        let whole = |list: &[TextDraw], frames: &[(usize, StageRect)], modal| match modal {
            Some((_, from)) if defer => (
                (tag_windows(list, frames, modal), frames.to_vec()),
                std::iter::once(from..list.len()).collect(),
            ),
            _ => Default::default(),
        };
        let Some((snap, snap_origins, snap_modal, snap_panels)) = self.last.as_ref() else {
            let listed = list_frames(&origins);
            (self.windows, self.modals) = whole(&now, &listed, modal);
            self.name_owners(&now, &listed, modal);
            self.listed = listed;
            if !pending && closing.is_empty() {
                self.last = Some((settled(&now), origins, modal, panels));
                self.last_leaving = leaving;
                self.last_hands = hands;
                self.last_cancelled = cancelled;
            }
            return now;
        };
        if pending {
            self.held = true;
            let listed = list_frames(snap_origins);
            (self.windows, self.modals) = whole(snap, &listed, *snap_modal);
            let snap_modal = *snap_modal;
            let (mut snap, hands) = match &self.last_cancelled {
                Some((list, hands)) if list_parent => (list.clone(), hands),
                _ => (snap.clone(), &self.last_hands),
            };
            if let Some(b) = bobs {
                Self::rebob(&mut snap, hands, |h| match h.mode {
                    1 => b.stayed.get(h.kind).copied().unwrap_or_default(),
                    4 => b.clocked.get(h.kind).copied().unwrap_or_default(),
                    _ => (0, 0),
                });
            }
            self.name_owners(&snap, &listed, snap_modal);
            self.listed = listed;
            return snap;
        }
        let moving: Vec<(usize, StageRect, (i32, i32))> = closing
            .iter()
            .filter_map(|&(id, (x, y))| {
                let (sx, sy) = snap_origins.get(id).copied().flatten()?;
                Some((id, frame_at(id, (sx, sy)), ((x - sx) * s, (y - sy) * s)))
            })
            .collect();
        let open = list_frames(&origins);
        if moving.is_empty() {
            (self.windows, self.modals) = whole(&now, &open, modal);
            self.name_owners(&now, &open, modal);
            self.listed = open;
            self.last = Some((settled(&now), origins, modal, panels));
            self.last_leaving = leaving;
            self.last_hands = hands;
            self.last_cancelled = cancelled;
            return now;
        }
        self.staying.extend(
            (0..origins.len())
                .filter(|&id| origins[id].is_some() && snap_origins[id].is_some())
                .map(|id| {
                    let (x, y, w, h) = rects.home_rect(id);
                    [x - 8, y - 8, w + 16, h + 16]
                }),
        );
        let inside = |(fx, fy, fw, fh): (i32, i32, i32, i32), x: i32, y: i32| {
            x >= fx && x < fx + fw && y >= fy && y < fy + fh
        };
        // Every window on the list this frame, ascending id: the open ones
        // where the walker stands them and the closing ones where it has
        // carried them.
        let mut frames: Vec<(usize, StageRect)> = open.clone();
        frames.extend(closing.iter().map(|&(id, p)| (id, frame_at(id, p))));
        // Each draw with the window it belongs to: a carried draw rides its
        // closing window, a draw of the new screen belongs to the lowest open
        // window its corner stands in (none: drawn whole).
        //
        // A carried draw wholly inside two closing windows' frames where they
        // overlap at rest (the Equip screen's main window over the lower
        // span of the item list, `window_ids::EQUIP_LIST`) is the window's
        // the draw before it was, when that is one of them: each window's
        // chrome and text are emitted as one run, which starts at its
        // window's top-left, inside that window alone. With no such
        // neighbour it rides the lower id, the window retail draws on top.
        // Taken by its corner for the last window holding it, the main
        // window's right part rode the list off to the right and the rest of
        // it was cut under the main window; taken for the lower id, the
        // list's lower span rode the main window under it and the list slid
        // out cut short. Frames that only touch (a tab's foot on the window
        // under it) keep the corner's rule.
        // Overlapping by more than a border's width both ways.
        let overlap = |(ax, ay, aw, ah): StageRect, (bx, by, bw, bh): StageRect| {
            let w = (ax + aw).min(bx + bw) - ax.max(bx);
            let h = (ay + ah).min(by + bh) - ay.max(by);
            w > 16 * s && h > 16 * s
        };
        // A window that stays up keeps the draws whose corner a closing
        // window over it covered: carried, a border piece of the item list
        // hung below the Incense confirm sliding out.
        let kept: Vec<StageRect> = (0..origins.len())
            .filter(|&id| origins[id].is_some())
            .filter_map(|id| Some(frame_at(id, snap_origins[id]?)))
            .collect();
        type Moving = (usize, StageRect, (i32, i32));
        let mut prev: Option<usize> = None;
        // The draw before, for a hand's doubled texel column, which goes
        // where its body goes.
        let mut before: Option<TextDraw> = None;
        // Placed by the layout, a modal window's draws are the ones named:
        // the text under it was left whole in the snapshot.
        let snap_modal = snap_modal.filter(|_| defer);
        let mut modal_carried = 0;
        // The value popup leaves a screen that stays: what stood on it is the
        // snapshot's, not what the screen draws on its way out.
        let popup_closing = closing.iter().any(|c| c.0 == window_ids::OPTIONS_POPUP);
        let (snap, snap_hands) = match self.last_leaving.as_ref().filter(|_| !popup_closing) {
            Some((list, hands)) => (list, hands),
            None => (snap, &self.last_hands),
        };
        // The snapshot's hands as their calls draw them in a window that
        // slides.
        let rebobbed = bobs.map(|b| {
            let mut snap = snap.clone();
            Self::rebob(&mut snap, snap_hands, |h| match h.mode {
                1 => b.moved.get(h.kind).copied().unwrap_or_default(),
                4 => b.clocked.get(h.kind).copied().unwrap_or_default(),
                _ => (0, 0),
            });
            snap
        });
        let snap = rebobbed.as_ref().unwrap_or(snap);
        let mut tagged: Vec<(bool, Option<usize>, TextDraw)> = snap
            .iter()
            .enumerate()
            .take(*snap_panels)
            .filter_map(|(i, d)| {
                if let Some((mid, _)) = snap_modal.filter(|&(_, from)| i >= from) {
                    let (id, _, (dx, dy)) = moving.iter().find(|m| m.0 == mid)?;
                    modal_carried += 1;
                    let mut d = *d;
                    d.dst.0 += dx;
                    d.dst.1 += dy;
                    return Some((true, Some(*id), d));
                }
                let moving: Vec<&Moving> = moving
                    .iter()
                    .filter(|m| snap_modal.is_none_or(|(mid, _)| mid != m.0))
                    .collect();
                let moving = moving.iter().copied();
                let holding: Vec<&Moving> = moving
                    .clone()
                    .filter(|(_, f, _)| holds_whole(*f, d))
                    .collect();
                let stacked = holding.len() >= 2
                    && holding
                        .iter()
                        .all(|a| holding.iter().all(|b| a.0 == b.0 || overlap(a.1, b.1)));
                let pick = if stacked {
                    holding
                        .iter()
                        .find(|m| Some(m.0) == prev)
                        .or_else(|| holding.iter().min_by_key(|m| m.0))
                        .copied()
                } else {
                    moving
                        .clone()
                        .rev()
                        .find(|(_, f, _)| inside(*f, d.dst.0, d.dst.1))
                        .filter(|(_, f, _)| {
                            holds_whole(*f, d) || !kept.iter().any(|k| holds_whole(*k, d))
                        })
                        // A hand on a window's first column stands out over
                        // its frame with its left edge.
                        .or_else(|| {
                            let (w, h) = (d.dst.2 as i32, d.dst.3 as i32);
                            let (x, y) = (d.dst.0 + w - 1, d.dst.1 + h - 1);
                            let at = |f| inside(f, x, d.dst.1) && inside(f, x, y);
                            moving
                                .clone()
                                .find(|m| at(m.1))
                                .filter(|_| !kept.iter().any(|k| at(*k)))
                        })
                };
                let body = before.replace(*d);
                let pick = pick.or_else(|| {
                    let body = body.filter(|b| is_hand_edge(b, d))?;
                    let at = |f: StageRect| {
                        let x = body.dst.0 + body.dst.2 as i32 - 1;
                        inside(f, x, body.dst.1)
                    };
                    moving.clone().find(|m| Some(m.0) == prev && at(m.1))
                });
                prev = pick.map(|m| m.0);
                let (id, _, (dx, dy)) = pick?;
                let mut d = *d;
                d.dst.0 += dx;
                d.dst.1 += dy;
                Some((true, Some(*id), d))
            })
            .collect();
        let mut ids = tag_windows(&now, &open, modal.filter(|_| defer));
        // A hand on a window's first column hangs out over its frame: it is
        // the window's its right edge stands in, and so is its doubled column.
        for h in &hands {
            let Some(body) = now.get(h.sprite) else {
                continue;
            };
            if ids[h.sprite].is_none() {
                let x = body.dst.0 + body.dst.2 as i32 - 1;
                ids[h.sprite] = open
                    .iter()
                    .find(|(_, f)| inside(*f, x, body.dst.1))
                    .map(|o| o.0);
            }
            if now.get(h.sprite + 1).is_some_and(|d| is_hand_edge(body, d)) {
                ids[h.sprite + 1] = ids[h.sprite];
            }
        }
        tagged.extend(now.into_iter().zip(ids).map(|(d, id)| (false, id, d)));
        // Retail's draw walker `FUN_80031D00` walks the list in order, and
        // the create `FUN_80032434` keeps it sorted by ascending id
        // (`0x80032528..0x8003255C` inserts before the first node whose id is
        // not below the new one). Every window's primitives are linked into
        // the same ordering-table slot (`FUN_8003D2C4` on
        // `*(0x1F8003F4) + 4`, `0x8002C90C`), which draws the last linked
        // first: the lowest id is drawn last, on top. So a closing item list
        // (15) covers the party panel (51) sliding in under it. The hosts
        // draw every text quad after every sprite, so a draw keeps only what
        // no lower window's frame covers.
        let mut out = Vec::with_capacity(tagged.len());
        if self.defer {
            // The UI layout places the two screens apart: their overlap is
            // where they land, cut there ([`occlude_placed`]).
            self.carried = tagged.iter().filter(|t| t.0).count();
            if modal_carried > 0 {
                self.modals.push(self.carried - modal_carried..self.carried);
            }
            if let Some((_, from)) = modal {
                self.modals.push(self.carried + from..tagged.len());
            }
            self.listed = frames.clone();
            self.owners = tagged.iter().map(|t| t.1).collect();
            self.windows = (self.owners.clone(), frames);
            out.extend(tagged.into_iter().map(|t| t.2));
            return out;
        }
        if self.sprites {
            // Sprites draw in list order, so the windows stack: a tab's
            // rounded corners show the window under them, which a cut by its
            // rect left black. A draw in no window stays with the draw
            // before it.
            let mut last = usize::MAX;
            let mut keyed: Vec<(usize, TextDraw)> = tagged
                .into_iter()
                .map(|(_, id, d)| {
                    last = id.unwrap_or(last);
                    (last, d)
                })
                .collect();
            keyed.sort_by_key(|&(id, _)| std::cmp::Reverse(id));
            out.extend(keyed.into_iter().map(|k| k.1));
            return out;
        }
        for (carried, id, d) in tagged {
            let Some(id) = id else {
                out.push(d);
                continue;
            };
            let mut parts = vec![d];
            for &(_, f) in frames.iter().filter(|(v, _)| *v < id) {
                let mut kept = Vec::with_capacity(parts.len());
                for p in parts {
                    clip_quad_outside(p, f, &mut kept);
                }
                parts = kept;
            }
            if carried {
                self.carried += parts.len();
            }
            out.extend(parts);
        }
        out
    }

    fn name_owners(
        &mut self,
        list: &[TextDraw],
        frames: &[(usize, StageRect)],
        modal: Option<(usize, usize)>,
    ) {
        if self.defer {
            self.owners = tag_windows(list, frames, modal);
        }
    }

    /// Each draw of the last deferred [`Self::frame`]'s list by its window's
    /// home (as `ui_layout::WindowElement::home`), after `at` draws that are
    /// none of it: the UI layout's `ui_layout::Measure::owners` and the
    /// clip's ([`clip_to_stage_by_window`]). Where windows cross, or stand
    /// parked beside the stage under a widened list, their rects cannot tell
    /// whose a draw is.
    pub fn owners(&self, at: usize, rects: &MenuRects) -> Vec<Option<[i32; 4]>> {
        let home = |id: usize| {
            let (x, y, w, h) = rects.home_rect(id);
            [x - 8, y - 8, w + 16, h + 16]
        };
        std::iter::repeat_n(None, at)
            .chain(self.owners.iter().map(|id| id.map(home)))
            .collect()
    }

    /// How many draws at the head of the last [`Self::frame`]'s list are the
    /// screen a press left, its windows on their way out: the UI layout
    /// places them as that screen (`ui_layout::apply_windows_measured`),
    /// which the windows' rects alone cannot tell where the two screens'
    /// windows overlap.
    pub fn carried(&self) -> usize {
        self.carried
    }

    /// The frames, at home, of the windows both the screen a press left and
    /// the one it opened have up, while the first slides out: the UI layout
    /// measures the leaving screen with them (`ui_layout::Measure::staying`).
    pub fn staying(&self) -> &[[i32; 4]] {
        &self.staying
    }

    /// Hold the cut where one window covers another for after the UI layout
    /// ([`occlude_placed`]): a host whose layout moves the windows
    /// (`ui_layout::places_windows`) raises it before [`Self::frame`].
    ///
    /// Cut where the windows stand on the stage, a window the layout then
    /// moved away from the one that covered it showed the cut as a hole:
    /// the leaving screen and the new one are placed as two compositions,
    /// so where they overlap on the stage is not where they overlap in the
    /// frame. Off (the default), [`Self::frame`] cuts on the stage, as the
    /// retail-placed menu needs.
    pub fn set_defer_occlusion(&mut self, on: bool) {
        self.defer = on;
    }

    /// Whether the last [`Self::frame`] was a press frame, its list the
    /// screen the press left, whole ([`Self::carried`] counts only the
    /// draws riding closing windows).
    pub fn held_press_frame(&self) -> bool {
        self.held
    }

    /// The last deferred [`Self::frame`]'s windows: each output draw's
    /// window and every window's frame on the stage (surface pixels). Empty
    /// when the frame cut on the stage or carried nothing.
    pub fn placed_windows(&self) -> (&[Option<usize>], &[WindowFrame]) {
        (&self.windows.0, &self.windows.1)
    }
}

/// A window's id and its frame `(x, y, w, h)`, surface pixels.
pub type WindowFrame = (usize, (i32, i32, i32, i32));

/// The window id a [`PlacedList`] gives a draw that stands under every
/// window [`occlude_placed`] places: the Save screen's texts while the menu's
/// windows slide out over it.
pub const UNDER_EVERY_WINDOW: usize = usize::MAX;

/// One draw list's part in [`occlude_placed`]: the list as placed, the same
/// list before the UI layout moved it (index for index), and where a carry's
/// output starts in it with each of its draws' windows
/// ([`PauseScreenCarry::placed_windows`]).
pub struct PlacedList<'a> {
    pub placed: &'a mut [TextDraw],
    pub before: &'a [TextDraw],
    pub at: usize,
    pub ids: &'a [Option<usize>],
    /// A sprite list: drawn in list order, so its windows stack by
    /// reordering the carry's draws (higher ids first, the lowest drawn
    /// last, on top) instead of cutting them. A text list, drawn after every
    /// sprite, is cut.
    pub sprites: bool,
}

/// Cut each window's draws where a lower-id window covers them, where the
/// UI layout has placed both: the cut [`PauseScreenCarry::frame`] makes on
/// the stage, made in the frame instead
/// ([`PauseScreenCarry::set_defer_occlusion`]). Retail draws the lowest id
/// on top, and the hosts draw every text quad after every sprite.
///
/// Each window's place is read off the box its draws span, before the
/// layout and after: the layout moves a window as a whole, by one scale and
/// offset. `frames` are [`PauseScreenCarry::placed_windows`]'s. A sprite
/// list ([`PlacedList::sprites`]) is stacked by reordering instead, the
/// lowest id drawn last. A text draw a cover leaves in more than one part (a
/// letter under a window's corner) keeps its largest in place; the others are
/// returned, for the host to add to its text list.
#[must_use]
pub fn occlude_placed(lists: &mut [PlacedList<'_>], frames: &[WindowFrame]) -> Vec<TextDraw> {
    let mut rest = Vec::new();
    if frames.is_empty() {
        return rest;
    }
    // Each window's frame where the layout put it, read off the box its
    // draws span before the layout and after: the layout moves a window
    // whole, and its border pieces stand on its frame, so the frame lands
    // where they do to the surface pixel. Read off a scale and offset
    // (rounded to a 64th and a pixel, voted over the draws) it missed by a
    // pixel or more where the layout's scale is no 64th (the half-pixel
    // step over a stage scale of 3 on a 720-line surface), and the cut ran
    // past the covering window's edge: a hairline cut into the window
    // under it, with nothing over it.
    let placed_frame = |id: usize, f: (i32, i32, i32, i32), lists: &[PlacedList<'_>]| {
        let grow = |u: Option<[i32; 4]>, d: &TextDraw| {
            let r = [
                d.dst.0,
                d.dst.1,
                d.dst.0 + d.dst.2 as i32,
                d.dst.1 + d.dst.3 as i32,
            ];
            Some(u.map_or(r, |u| {
                [
                    u[0].min(r[0]),
                    u[1].min(r[1]),
                    u[2].max(r[2]),
                    u[3].max(r[3]),
                ]
            }))
        };
        let (mut before, mut after) = (None, None);
        for l in lists {
            for (k, wid) in l.ids.iter().enumerate() {
                if *wid != Some(id) {
                    continue;
                }
                let i = l.at + k;
                let (Some(a), Some(b)) = (l.before.get(i), l.placed.get(i)) else {
                    continue;
                };
                if a.dst.2 == 0 || a.dst.3 == 0 || b.dst.2 == 0 || b.dst.3 == 0 {
                    continue;
                }
                before = grow(before, a);
                after = grow(after, b);
            }
        }
        let (a, b) = (before?, after?);
        let ratio = |b0: i32, b1: i32, a0: i32, a1: i32| {
            (a1 > a0).then(|| (b1 - b0) as f32 / (a1 - a0) as f32)
        };
        let kx = ratio(b[0], b[2], a[0], a[2]);
        let ky = ratio(b[1], b[3], a[1], a[3]);
        let (kx, ky) = (kx.or(ky)?, ky.or(kx)?);
        let edge =
            |at: i32, from: i32, to: i32, k: f32| at + ((to - from) as f32 * k).round() as i32;
        let x0 = edge(b[0], a[0], f.0, kx);
        let y0 = edge(b[1], a[1], f.1, ky);
        let x1 = edge(b[2], a[2], f.0 + f.2, kx);
        let y1 = edge(b[3], a[3], f.1 + f.3, ky);
        Some((x0, y0, x1 - x0, y1 - y0))
    };
    let placed: Vec<(usize, (i32, i32, i32, i32))> = frames
        .iter()
        .filter_map(|&(id, f)| placed_frame(id, f, lists).map(|r| (id, r)))
        .collect();
    // A window covers only where it draws: a frame reaching past what the
    // window draws (window 3's descriptor stands taller than its chrome)
    // cut a hole in the window under it.
    let placed: Vec<(usize, (i32, i32, i32, i32))> = placed
        .into_iter()
        .filter_map(|(id, (fx, fy, fw, fh))| {
            let mut b: Option<(i32, i32, i32, i32)> = None;
            for l in lists.iter() {
                for (k, wid) in l.ids.iter().enumerate() {
                    let Some(d) = l.placed.get(l.at + k) else {
                        continue;
                    };
                    if *wid != Some(id) || d.dst.2 == 0 || d.dst.3 == 0 {
                        continue;
                    }
                    let (x0, y0) = (d.dst.0, d.dst.1);
                    let (x1, y1) = (x0 + d.dst.2 as i32, y0 + d.dst.3 as i32);
                    b = Some(b.map_or((x0, y0, x1, y1), |(a0, b0, a1, b1)| {
                        (a0.min(x0), b0.min(y0), a1.max(x1), b1.max(y1))
                    }));
                }
            }
            let (bx0, by0, bx1, by1) = b?;
            let (x0, y0) = (fx.max(bx0), fy.max(by0));
            let (x1, y1) = ((fx + fw).min(bx1), (fy + fh).min(by1));
            (x1 > x0 && y1 > y0).then_some((id, (x0, y0, x1 - x0, y1 - y0)))
        })
        .collect();
    for l in lists.iter_mut() {
        if l.sprites {
            // A sprite the cover would split keeps only its larger part (the
            // list is placed in place, so no draw can be added), and the
            // part dropped showed where nothing covered it: a window's fill
            // tile split by the corner of the window coming in over it left
            // a black strip. Stacked by order instead, nothing is lost. A
            // draw in no window stays with the draw before it.
            let n = l.ids.len().min(l.placed.len().saturating_sub(l.at));
            let mut last = usize::MAX;
            let mut keyed: Vec<(usize, TextDraw)> = (0..n)
                .map(|k| {
                    if let Some(id) = l.ids[k] {
                        last = id;
                    }
                    (last, l.placed[l.at + k])
                })
                .collect();
            keyed.sort_by_key(|&(id, _)| std::cmp::Reverse(id));
            for (k, (_, d)) in keyed.into_iter().enumerate() {
                l.placed[l.at + k] = d;
            }
            continue;
        }
        for (k, wid) in l.ids.iter().enumerate() {
            let Some(id) = *wid else { continue };
            let Some(d) = l.placed.get_mut(l.at + k) else {
                continue;
            };
            let whole = *d;
            let mut parts = vec![whole];
            for &(_, f) in placed.iter().filter(|(v, _)| *v < id) {
                clip_text_under_frame(&mut parts, f);
            }
            let kept = (0..parts.len()).max_by_key(|&i| {
                let (_, _, w, h) = parts[i].dst;
                u64::from(w) * u64::from(h)
            });
            *d = kept.map_or(
                TextDraw {
                    dst: (whole.dst.0, whole.dst.1, 0, 0),
                    ..whole
                },
                |i| parts.swap_remove(i),
            );
            rest.append(&mut parts);
        }
    }
    rest
}

#[cfg(test)]
mod carry_tests {
    use super::*;

    fn quad(x: i32, y: i32) -> TextDraw {
        TextDraw {
            dst: (x, y, 8, 8),
            src: (0, 0, 8, 8),
            color: [1.0; 4],
        }
    }

    /// Window 50 (the root list, fallback rect `(24, 24, 104, 94)`) at home
    /// in the snapshot; a draw inside it and one in no window.
    fn origins_at(x: i32) -> LiveWindowOrigins {
        let mut o = [None; LIVE_WINDOW_SLOTS];
        o[window_ids::TOP_COMMAND_LIST] = Some((x, 24));
        o
    }

    #[test]
    fn the_left_screen_holds_the_press_frame_then_slides_out_with_its_window() {
        let rects = MenuRects::new(None);
        let mut c = PauseScreenCarry::default();
        let old = vec![quad(30, 30), quad(200, 200)];
        // A settled frame: drawn as composed, and kept.
        assert_eq!(
            c.frame(
                old.clone(),
                Some(origins_at(24)),
                false,
                &[],
                &rects,
                (0, 0),
                1
            )
            .len(),
            2
        );
        // The press frame: the old screen again, whatever the new one is.
        let new = vec![quad(100, 100)];
        let out = c.frame(
            new.clone(),
            Some(origins_at(24)),
            true,
            &[],
            &rects,
            (0, 0),
            1,
        );
        assert_eq!(
            out.iter().map(|d| d.dst.0).collect::<Vec<_>>(),
            vec![30, 200]
        );
        // Window 50 closing, 10 px toward its park: its draw rides it, the
        // draw in no closing window goes, the new screen draws on top.
        let closing = [(window_ids::TOP_COMMAND_LIST, (14, 24))];
        let out = c.frame(
            new.clone(),
            Some(origins_at(24)),
            false,
            &closing,
            &rects,
            (0, 0),
            1,
        );
        assert_eq!(
            out.iter().map(|d| (d.dst.0, d.dst.1)).collect::<Vec<_>>(),
            vec![(20, 30), (100, 100)]
        );
        // The close done: the new screen alone, and it is the next snapshot.
        let out = c.frame(
            new.clone(),
            Some(origins_at(24)),
            false,
            &[],
            &rects,
            (0, 0),
            1,
        );
        assert_eq!(out.len(), 1);
        let out = c.frame(vec![], Some(origins_at(24)), true, &[], &rects, (0, 0), 1);
        assert_eq!(out.iter().map(|d| d.dst.0).collect::<Vec<_>>(), vec![100]);
        // Out of the menu the carry empties.
        assert!(
            c.frame(vec![], None, true, &[], &rects, (0, 0), 1)
                .is_empty()
        );
    }

    /// The lower window id draws on top. The Items command window (13)
    /// closing over the root list (50) sliding in covers the list's draws
    /// under its frame; the command window's own draw stays whole.
    #[test]
    fn a_closing_lower_window_covers_a_higher_one_sliding_in_under_it() {
        let rects = MenuRects::new(None);
        let mut c = PauseScreenCarry::default();
        let mut snap = [None; LIVE_WINDOW_SLOTS];
        snap[window_ids::ITEMS_COMMAND] = Some((32, 44));
        c.frame(
            vec![quad(40, 50)],
            Some(snap),
            false,
            &[],
            &rects,
            (0, 0),
            1,
        );
        // Window 13 (frame `x 12..108`, `y 36..90` once it has moved 12 px
        // toward its park) over window 50 standing home.
        let closing = [(window_ids::ITEMS_COMMAND, (20, 44))];
        let out = c.frame(
            vec![quad(30, 30), quad(100, 60), quad(110, 60)],
            Some(origins_at(24)),
            false,
            &closing,
            &rects,
            (0, 0),
            1,
        );
        let at: Vec<_> = out.iter().map(|d| d.dst).collect();
        assert_eq!(
            at,
            vec![(28, 50, 8, 8), (30, 30, 8, 6), (110, 60, 8, 8)],
            "the carried draw rides 13 whole; 50's draws keep what 13's frame leaves"
        );
    }

    /// Two windows coming in from two sides cross: a piece of the second
    /// that lies in both frames is the second's, whichever id is lower.
    #[test]
    fn a_piece_in_two_frames_is_of_the_run_it_is_drawn_in() {
        let q = |x: i32, y: i32| TextDraw {
            dst: (x, y, 16, 16),
            src: (0, 0, 16, 16),
            color: [1.0; 4],
        };
        // Window 15 to the right, window 40 from below over its foot.
        let frames = [(15, (100, 0, 100, 100)), (40, (0, 60, 180, 100))];
        let list = [
            q(100, 0),
            q(184, 70),
            q(150, 70),
            q(0, 60),
            q(120, 60),
            q(150, 130),
        ];
        assert_eq!(
            tag_windows(&list, &frames, None),
            [15, 15, 15, 40, 40, 40].map(Some)
        );
        // With the ids the other way round.
        let swapped = [(15, frames[1].1), (40, frames[0].1)];
        let ids = tag_windows(&list, &swapped, None);
        assert_eq!(ids, [40, 40, 40, 15, 15, 15].map(Some));
    }

    /// Two closing windows that overlap at rest: the Equip screen's main
    /// window (22, frame `x 6..314`, `y 88..212`) over the lower span of the
    /// item list (23, frame `x 166..314`, `y 14..212`). The main window
    /// slides down, the list right. Each draw rides its own window: the
    /// list's run (corner piece first) its list, the main window's run its
    /// main window, also where a draw stands inside both frames. The
    /// list's draw under the main window is then cut where the main window
    /// (the lower id) covers it.
    #[test]
    fn overlapping_closing_windows_each_keep_their_own_draws() {
        let rects = MenuRects::new(None);
        let mut c = PauseScreenCarry::default();
        let mut snap = [None; LIVE_WINDOW_SLOTS];
        snap[window_ids::EQUIP_MAIN] = Some((14, 96));
        snap[window_ids::EQUIP_LIST] = Some((174, 22));
        // The list's run (its corner, then a tile in the overlap), then the
        // main window's (its corner, then a tile in the overlap).
        let list_run = [quad(166, 14), quad(250, 150)];
        let main_run = [quad(6, 88), quad(200, 160)];
        let old: Vec<TextDraw> = list_run.iter().chain(&main_run).copied().collect();
        c.frame(old, Some(snap), false, &[], &rects, (0, 0), 1);
        let closing = [
            (window_ids::EQUIP_MAIN, (14, 108)),
            (window_ids::EQUIP_LIST, (190, 22)),
        ];
        let out = c.frame(vec![], Some(snap), false, &closing, &rects, (0, 0), 1);
        let at: Vec<_> = out.iter().map(|d| (d.dst.0, d.dst.1)).collect();
        assert!(
            at.contains(&(182, 14)),
            "the list's corner rides it: {at:?}"
        );
        assert!(at.contains(&(6, 100)), "the main corner rides it: {at:?}");
        assert!(
            at.contains(&(200, 172)),
            "the main window's draw inside both frames rides the main window: {at:?}"
        );
        assert!(
            !at.contains(&(266, 150)) && !at.contains(&(250, 162)),
            "the list's draw under the main window is not taken for the main window's: {at:?}"
        );
    }
}
