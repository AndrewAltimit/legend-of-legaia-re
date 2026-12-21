//! The coin counter entry panel: its painter and the text lines it lays out.

use super::*;
use legaia_engine_field::submode_panel::{PanelLine, PanelSprite};

impl World {
    /// Run the coin counter's entry panel ([`legaia_engine_minigames::slot_machine::coin_entry_panel`])
    /// when its record is installed, after the frame's commit has moved the
    /// bank and the gold - retail's window walk runs after the handler, so the
    /// painter reads the values the handler just wrote.
    pub(super) fn paint_coin_entry_panel(&mut self) {
        use legaia_engine_minigames::slot_machine::{
            COIN_ENTRY_ORIGIN, COIN_ENTRY_WINDOW, CoinPanelInput,
        };
        let s = &self.field_vm.submode_screen;
        let draws = if s.coin_window_offset(COIN_ENTRY_WINDOW).is_some() {
            legaia_engine_minigames::slot_machine::coin_entry_panel(&CoinPanelInput {
                origin: COIN_ENTRY_ORIGIN,
                digits: &s.counter.digits,
                cursor: s.counter.cursor,
                bank: self.minigames.casino_coins.min(i32::MAX as u32) as i32,
                gold: self.party.money,
                stock: s.counter.ceiling,
                clock: self.clock.display_frames as u32,
            })
        } else {
            Vec::new()
        };
        self.field_vm.submode_screen.coin_panel = draws;
    }
}

/// Cell pitch of the blank-padded number writer `FUN_80034B78`.
pub const SUBMODE_NUMBER_CELL_W: i16 = 8;

/// The content rects of the counter's two windows, records `10` and `11` of
/// the panel-window table (`+0x08..+0x0F`), and their park x (`+0x10`): both
/// slide in from and out past the left edge.
const COIN_WINDOWS: [(usize, (i16, i16, i16, i16)); 2] = [
    (
        legaia_engine_minigames::slot_machine::COIN_ENTRY_WINDOW,
        (0x40, 0x26, 0xC4, 0x4E),
    ),
    (hub::window::THREE_LINE, (0x40, 0x84, 0xC4, 0x28)),
];
const COIN_WINDOW_PARK_X: i32 = -0xE4;

/// A blank-padded decimal field (`FUN_80034B78`): the value's digits
/// right-aligned in `digits` 8-pixel cells, leading cells blank, each digit
/// the menu numeral face's own cell.
fn number_lines(value: i32, digits: u8, (x, y): (i16, i16), pen: u8, out: &mut Vec<PanelLine>) {
    let s = value.max(0).to_string();
    let len = s.len() as i16;
    for (i, ch) in s.bytes().enumerate() {
        let cell = (i16::from(digits) - len + i as i16).max(0);
        out.push(PanelLine {
            text: vec![ch],
            sprite: PanelSprite::Numeral,
            x: x.wrapping_add(cell * SUBMODE_NUMBER_CELL_W),
            y,
            pen,
        });
    }
}

impl SubmodeScreen {
    /// How far coin-counter window `idx` (record `10` or `11`) stands from
    /// its home on its slide, while it is up.
    pub fn coin_window_offset(&self, idx: usize) -> Option<(i32, i32)> {
        let &(_, (x, ..)) = COIN_WINDOWS.iter().find(|(w, _)| *w == idx)?;
        self.panel_window_offset(idx, (COIN_WINDOW_PARK_X - i32::from(x), 0))
    }
}

/// The counter's pieces: the entry panel ([`SubmodeScreen::coin_panel`],
/// record `10`) and the Yes/No over it (record `11`, `FUN_801F1890`), each at
/// its window's place on its slide. `read` returns a field-overlay rodata
/// string by VA (the user's disc), or empty.
pub fn coin_counter_lines(screen: &SubmodeScreen, read: impl Fn(u32) -> Vec<u8>) -> Vec<PanelLine> {
    use legaia_engine_minigames::slot_machine::{COIN_ENTRY_WINDOW, CoinPanelDraw};
    let mut out = Vec::new();
    if let Some(off) = screen.coin_window_offset(COIN_ENTRY_WINDOW) {
        let mut lines = Vec::new();
        for d in &screen.coin_panel {
            match *d {
                CoinPanelDraw::Label { va, x, y, pen } => {
                    lines.push(PanelLine::text(&read(va), (x, y), pen));
                }
                CoinPanelDraw::Number {
                    value,
                    digits,
                    x,
                    y,
                    pen,
                } => number_lines(value, digits, (x, y), pen, &mut lines),
                CoinPanelDraw::Cell { x, y, cell } => {
                    lines.push(PanelLine::icon(cell as u8, (x, y)));
                }
            }
        }
        out.extend(lines.into_iter().map(|l| l.at_offset(off)));
    }
    let confirm = hub::window::THREE_LINE;
    if let Some(off) = screen.coin_window_offset(confirm) {
        let (x, y) = panel_window_origin(confirm);
        let window = HubActor {
            x,
            y,
            ..HubActor::default()
        };
        let env = HubEnv {
            cursor_row_alt: screen.counter.yes_no,
            ..HubEnv::default()
        };
        for d in hub::three_line_panel(&window, &env).draws {
            let line = match d {
                HubDraw::ShortText {
                    text: hub::HubString::Literal(va),
                    x,
                    y,
                    palette,
                } => PanelLine::text(&read(va), (x, y), palette as u8),
                HubDraw::Sprite { x, y, .. } => PanelLine::hand((x, y)),
                _ => continue,
            };
            out.push(line.at_offset(off));
        }
    }
    out
}

impl World {
    /// The submode panel windows both hosts draw through [`PanelLine`]s - the
    /// coin counter's two, the floor picker's two and the code lock's - each
    /// as its content rect `(x, y, w, h)` at home and how far off it the
    /// window's slide stands.
    pub fn submode_panel_windows(&self) -> Vec<SubmodePanelWindow> {
        use legaia_engine_field::field_submode_code_lock as lock;
        use legaia_engine_field::field_submode_flag_window::flag_window_boxes;
        let s = &self.field_vm.submode_screen;
        let mut out = Vec::new();
        let mut put = |(x, y, w, h): (i16, i16, i16, i16), offset: (i32, i32)| {
            out.push(SubmodePanelWindow {
                home: (i32::from(x), i32::from(y), i32::from(w), i32::from(h)),
                offset,
            });
        };
        for (idx, rect) in COIN_WINDOWS {
            if let Some(off) = s.coin_window_offset(idx) {
                put(rect, off);
            }
        }
        if let Some(off) = self.flag_window_offset() {
            for rect in flag_window_boxes(&s.flag_window) {
                put(rect, off);
            }
        }
        if let Some(off) = self.code_lock_offset() {
            let (w, h) = lock::CODE_LOCK_SIZE;
            put((lock::CODE_LOCK_X, lock::CODE_LOCK_Y, w, h), off);
        }
        out
    }

    /// [`Self::submode_panel_windows`] as the content rects the frames are
    /// drawn around this frame. Each is the class-0 frame of style `3` the
    /// window walker draws around a record of kind `3`.
    pub fn submode_panel_boxes(&self) -> Vec<(i32, i32, i32, i32)> {
        self.submode_panel_windows()
            .into_iter()
            .map(|w| {
                let ((x, y, cw, ch), (dx, dy)) = (w.home, w.offset);
                (x + dx, y + dy, cw, ch)
            })
            .collect()
    }
}

/// One submode panel window ([`World::submode_panel_windows`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubmodePanelWindow {
    /// Content rect `(x, y, w, h)` at rest, stage pixels.
    pub home: (i32, i32, i32, i32),
    /// How far off rest the window stands on its slide.
    pub offset: (i32, i32),
}
