//! The **Ra-Seru level notice** a revived Genesis Tree raises with op
//! `49 08 <meta> <terra> <ozma>`: the screen of slot `0x27` (`FUN_801F1138`)
//! installs descriptor `PANEL_START`, whose window record `8` is painted by
//! `FUN_801E71D0`.
//!
//! The three operand bytes are the levels the trees have brought each
//! Ra-Seru to, `0` for one the party does not carry. The screen sizes the
//! window to a heading and a row for each (`n * 14 - 2` tall, centred on
//! `y = 0x2C`), and the painter draws:
//!
//! - the heading `0x801CF114` at the window origin, ink `7`;
//! - per non-zero byte, `14` further down and `12` in, the template
//!   `0x801F2B3C` with three operands patched: its first `0xCF` takes the
//!   row's ink from `0x801F2B38`, its `0xC7` the Ra-Seru's index, and the
//!   byte after its `$` the level's digit (`0x801E7244..0x801E72CC`);
//! - the page mark at `(x + w - 0x10, y + h - 0x0E)`.
//!
//! The strings are disc text, read by the host; nothing here carries them.
//! Ten records in seven scenes raise it, each right after a tree's revival
//! (`bubu1` `P2[1]`, `vozz`, `rikuroa`, `teien`, `retona`, `korb3`, `noaru`).
//!
//! REF: FUN_801E71D0, FUN_801F1138, FUN_8003CBF8, FUN_8003CD00, FUN_8002B994

use super::*;

/// A line of the notice: its pen on the stage and its bytes.
pub type NoticeLine = ((i32, i32), Vec<u8>);

/// Panel window record `8`.
pub const GENESIS_NOTICE_WINDOW: usize = 8;

/// The heading, the row template and the rows' ink table, by field-overlay
/// VA.
pub const GENESIS_NOTICE_HEADING_VA: u32 = 0x801C_F114;
pub const GENESIS_NOTICE_ROW_VA: u32 = 0x801F_2B3C;
pub const GENESIS_NOTICE_INKS_VA: u32 = 0x801F_2B38;

/// Record `8`'s x and width (`0x801F2C78`, `+0x08` / `+0x0C`); its y and
/// height are the screen's.
const X: i32 = 0x22;
const W: i32 = 0xFC;
/// The record's park y (`+0x12`).
const PARK_Y: i32 = -0x30;
/// A row's drop and indent (`0x801E7230`, `0x801E7224`).
const ROW_PITCH: i32 = 14;
const ROW_INDENT: i32 = 12;

/// The notice as it stands this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GenesisNotice {
    /// The levels to print, `0` for no row.
    pub levels: [u8; 3],
    /// The content rect `(x, y, w, h)`, the slide included.
    pub rect: (i32, i32, i32, i32),
}

impl GenesisNotice {
    /// The frame rect a host draws the notice chrome at.
    pub fn frame_rect(&self) -> (i32, i32, i32, i32) {
        let (x, y, w, h) = self.rect;
        let p = ART_NOTICE_FRAME_PAD;
        (x - p, y - p, w + 2 * p, h + 2 * p)
    }

    /// Where the painter draws its page mark.
    pub fn mark_pos(&self) -> (i32, i32) {
        let (x, y, w, h) = self.rect;
        (x + w - 0x10, y + h - 0x0E)
    }
}

impl World {
    /// The notice while its window is up, sliding in or out.
    pub fn genesis_notice(&self) -> Option<GenesisNotice> {
        let s = &self.field_vm.submode_screen;
        let (height, top) = s.sized_panel?;
        let (height, top) = (i32::from(height), i32::from(top));
        let (dx, dy) = s.panel_window_offset(GENESIS_NOTICE_WINDOW, (0, PARK_Y - top))?;
        Some(GenesisNotice {
            levels: s.board_entries,
            rect: (X + dx, top + dy, W, height),
        })
    }

    /// The page mark's stage position and strip frame while the notice is up.
    pub fn genesis_notice_mark(&self) -> Option<((i32, i32), u8)> {
        let n = self.genesis_notice()?;
        Some((n.mark_pos(), self.field_vm.submode_screen.notice_mark_frame))
    }

    /// One painter pass's marker call, as [`World::step_art_notice_mark`]'s.
    pub(crate) fn step_genesis_notice_mark(&mut self, frame_delta: u8) {
        let Some(n) = self.genesis_notice() else {
            return;
        };
        let (mx, my) = n.mark_pos();
        self.field_vm.submode_screen.notice_mark_frame = self
            .dialog
            .cursor_sprites
            .call(
                legaia_engine_dialog::cursor_sprite::KIND_PAGE_MARK,
                mx as i16,
                my as i16,
                frame_delta,
            )
            .frame;
    }

    /// The notice's lines and their pens, the painter's operand patches
    /// applied and the Ra-Seru names spliced in. `read` returns the
    /// field-overlay bytes from a VA onward.
    pub fn genesis_notice_lines(&self, read: impl Fn(u32) -> Vec<u8>) -> Option<Vec<NoticeLine>> {
        let n = self.genesis_notice()?;
        let (x, mut y, _, _) = n.rect;
        let mut out = vec![((x, y), token_cstr(&read(GENESIS_NOTICE_HEADING_VA)))];
        let template = token_cstr(&read(GENESIS_NOTICE_ROW_VA));
        let inks = read(GENESIS_NOTICE_INKS_VA);
        for (i, &level) in n.levels.iter().enumerate().filter(|(_, l)| **l != 0) {
            y += ROW_PITCH;
            let mut row = template.clone();
            patch_token_operand(&mut row, 0xCF, inks.get(i).copied().unwrap_or(7));
            patch_token_operand(&mut row, 0xC7, i as u8);
            patch_token_operand(&mut row, b'$', level.wrapping_add(b'0'));
            out.push(((x + ROW_INDENT, y), self.expand_notice_tokens(&row)));
        }
        Some(out)
    }
}
