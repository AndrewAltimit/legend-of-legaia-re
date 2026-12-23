//! Handler slot `0x23` of the field overlay's submode dispatcher: the
//! **flag-window picker** `FUN_801EF014`, on the field path that reaches it.
//!
//! The field VM's `49 04` (`OP49_SUBOP_SLOTS[4] = 0x23`) opens it. Its one
//! disc use is the Sol Tower lifts in `kor` / `kor3` / `kor4`: every
//! carrier issues `49 04 08 00 08 38 01` or `49 04 08 04 04 38 01` - eight
//! system flags from `0x138`, eight or four rows visible - and then dispatches
//! an eight-way scene change on the one flag left set (the kor-family flag
//! window in `docs/reference/re-settled-threads.md`). The row cells are floor
//! plates in the system-UI sheet (record `0x4F` the basement plate,
//! `0x50..=0x56` the digits `1..=7`, `0x57` the floor suffix; `0x58..=0x60`
//! the same set in the marked ink - read off the widget table `0x800732A4`
//! against a field state's VRAM), so each destination is a floor: the current
//! one remembered, the pick committed as the only set flag.
//!
//! The picker had a port (`crate::world_map_panel_actors::flag_window_tick`)
//! hosted only by `legaia_engine_world_views::world_map_panel_host` behind a world-map pad chord,
//! while the field path fell into `legaia_engine_core::field_submode_screen`'s empty
//! default arm: the dispatcher retired the actor on its first frame, the script
//! unparked with no floor chosen (the lift's own row stays the only set
//! flag, so the ladder sends the party to the floor it stands on), and nothing
//! drew. This module is the slot's arm on the field path and the painter of
//! the window it installs.
//!
//! ## The actor contract
//!
//! `FUN_801EF014` runs on the submode driver actor like every other slot: its
//! phase is the actor's `+0x54` ([`HubActor::sub`]), and its exit arm (phase
//! `3`, `0x801EF260..0x801EF280`) writes the dispatcher context's `+0x2E = -1`
//! and `+0x40 = actor[+0x50]`, re-arms `+0x50 = 0x1A` (the draw tick, which
//! clears the completion gate) and zeroes the phase. So the hand-back is the
//! same one the ported start menu makes, and the dispatcher retires the actor
//! on the frame after.
//!
//! ## The window
//!
//! Phase 0 installs descriptor `0x801F3304` - one entry, kind `1`, window
//! `0x0E` - after sizing panel record 14 (`0x801F2B98 + 14 * 0x1C`: `+0xA` =
//! `(8 - rows) * 16 + 0x48`, `+0xE` = `rows * 16`). Record 14's other
//! geometry is `x = 0x18`, `w = 0x48`; its painter is `FUN_801E6984`, ported
//! as [`crate::field_submode::submode_panel_rows`] for the row loop. The rest
//! of the painter (`0x801E6A74..0x801E6B0C`) is the legend beside the panel:
//! the Cross and Circle icons (`0x37` / `0x38`) at `(x + w + 0x20, y + h -
//! 0x20)` and one row below, the two field-overlay strings `0x801CF0B8` /
//! `0x801CF0C4` at `(x + w + 0x34, y + h - 0x1E)` / `(.., y + h - 0x0E)`, and a
//! `0x9C x 0x20` widget frame at `(x + w + 0x10, y + h - 0x20)`.

use crate::submode_hub_actors::{HubAction, HubActor, HubFrame, HubGrid, slot};
use crate::submode_panel::{PANEL_TEXT_PEN, PanelLine};
use crate::world_map_panel::CursorPad;
use crate::world_map_panel_actors::{
    FLAG_WINDOW_SCRIPT, FlagWindowDescriptor, FlagWindowEffect, FlagWindowInput, flag_window_tick,
};

/// The panel-window record the picker's descriptor installs.
pub const FLAG_WINDOW_RECORD: usize = 14;

/// Record 14's x (`+0x8`) and width (`+0xC`), as the table holds them.
pub const FLAG_WINDOW_X: i16 = 0x18;
/// Record 14's width.
pub const FLAG_WINDOW_W: i16 = 0x48;

/// The legend's two field-overlay strings (`0x801E6ABC` / `0x801E6AE0`).
pub const FLAG_WINDOW_LEGEND_VAS: [u32; 2] = [0x801C_F0B8, 0x801C_F0C4];

/// The picker's state beside the actor: the two globals it keeps and the
/// geometry it wrote into record 14.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FlagWindowState {
    /// `_DAT_8007BB88` - the selection (a flag offset from the base).
    pub selection: i32,
    /// `_DAT_8007BB9C` - the row whose flag was set on entry.
    pub remembered: i32,
    /// Record 14's `+0xA` / `+0xE` as the picker sized them.
    pub panel_y: i16,
    pub panel_h: i16,
    /// `_DAT_8007BB80` - a window is still sliding, which holds the input.
    pub windows_moving: bool,
}

/// One flag write the picker asks for (`FUN_8003CE34` / `FUN_8003CE08`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlagWrite {
    Clear(i32),
    Set(i32),
}

/// Run one frame of slot `0x23` on the driver actor.
///
/// `flag_test` answers the phase-0 scan off the system flag bank; the writes
/// come back in `writes` for the caller to apply after the dispatch (the scan
/// borrows the bank the writes mutate).
// PORT: FUN_801EF014 (the field-path arm: actor `+0x54` phase, the `0x801EF260` hand-back)
pub fn flag_window_slot(
    actor: &mut HubActor,
    grid: &mut HubGrid,
    state: &mut FlagWindowState,
    desc: FlagWindowDescriptor,
    pad: CursorPad,
    flag_test: impl Fn(i32) -> bool,
    writes: &mut Vec<FlagWrite>,
) -> HubFrame {
    let mut frame = HubFrame::default();
    let input = FlagWindowInput {
        desc,
        // `_DAT_8007BB80` (`0x801EF18C..0x801EF198`).
        input_locked: state.windows_moving,
        selection: state.selection,
        remembered: state.remembered,
        pad,
        handler_id: actor.state,
    };
    let (phase, selection, remembered, effects) = flag_window_tick(actor.sub, input, flag_test);
    actor.sub = phase;
    state.selection = selection;
    state.remembered = remembered;
    for e in effects {
        match e {
            FlagWindowEffect::ClearRange { base, count } => {
                writes.extend((0..i32::from(count)).map(|i| FlagWrite::Clear(base + i)));
            }
            FlagWindowEffect::SizePanel { y, height } => {
                state.panel_y = y as i16;
                state.panel_h = height as i16;
            }
            FlagWindowEffect::RunPanelScript(va) => frame.actions.push(HubAction::InstallPanel(va)),
            FlagWindowEffect::SetFlag(id) => writes.push(FlagWrite::Set(id)),
            FlagWindowEffect::Exit(x) => {
                grid.handback = -1;
                grid.stashed_state = x.saved_handler;
                actor.state = x.next_handler;
                actor.sub = 0;
            }
            FlagWindowEffect::Cue(id) => frame.actions.push(HubAction::EntryCue(id)),
            FlagWindowEffect::TickTextActors => frame.actions.push(HubAction::DrawPump),
        }
    }
    frame
}

/// The windows descriptor `va` installs, with the picker's own descriptor
/// added to the ones [`crate::submode_hub_actors::panel_windows`]
/// knows.
pub fn installed_windows(va: u32) -> Vec<usize> {
    if va == FLAG_WINDOW_SCRIPT {
        vec![FLAG_WINDOW_RECORD]
    } else if va == crate::field_submode_code_lock::CODE_LOCK_PANEL {
        vec![crate::field_submode_code_lock::CODE_LOCK_RECORD]
    } else {
        crate::submode_hub_actors::panel_windows(va).to_vec()
    }
}

/// The legend box's place off the panel's lower right corner, and its size
/// (`FUN_8002C69C(x + w + 0x10, y + h - 0x20, 0x9C, 0x20)`, `0x801E6B08`).
pub const FLAG_WINDOW_LEGEND_BOX: (i16, i16, i16, i16) = (0x10, -0x20, 0x9C, 0x20);
/// The legend's two button widgets, Cross and Circle (`0x801E6AA0`,
/// `0x801E6AB0`).
pub const FLAG_WINDOW_LEGEND_ICONS: [u8; 2] = [0x37, 0x38];

/// Lay the window out: the row loop (`FUN_801E6984`'s, via
/// [`crate::field_submode::submode_panel_rows`]) plus the legend. `legend` is
/// the two field-overlay strings, read off the disc by the host. A row is a
/// floor plate widget (`0x4F + floor`, `0x58 + floor` on the current one) and
/// the floor suffix eight past the plate set's first.
pub fn flag_window_lines(
    state: &FlagWindowState,
    desc: FlagWindowDescriptor,
    legend: [&[u8]; 2],
) -> Vec<PanelLine> {
    use crate::field_submode::{PANEL_GLYPH_DX, PANEL_GLYPH2_DX, PANEL_HIGHLIGHT_DX};
    let (x, y) = (FLAG_WINDOW_X, state.panel_y);
    let mut out = Vec::new();
    let rows = crate::field_submode::submode_panel_rows(
        (x, y),
        desc.rows,
        desc.first_visible,
        state.selection.clamp(0, 0xFF) as u8,
        state.remembered.clamp(0, 0xFF) as u8,
    );
    for r in rows {
        if r.highlighted {
            out.push(PanelLine::hand((x + PANEL_HIGHLIGHT_DX, r.y)));
        }
        let plates = r.ink as u8;
        out.push(PanelLine::icon(
            plates.wrapping_add(r.entry),
            (x + PANEL_GLYPH_DX, r.y),
        ));
        if r.second_run {
            out.push(PanelLine::icon(plates + 8, (x + PANEL_GLYPH2_DX, r.y)));
        }
    }
    let (lx, ly) = (x + FLAG_WINDOW_W, y + state.panel_h - 0x20);
    for (i, icon) in FLAG_WINDOW_LEGEND_ICONS.into_iter().enumerate() {
        let row = ly + 0x10 * i as i16;
        out.push(PanelLine::icon(icon, (lx + 0x20, row)));
        out.push(PanelLine::text(
            legend[i],
            (lx + 0x34, row + 2),
            PANEL_TEXT_PEN,
        ));
    }
    out
}

/// The window's two boxes as their content rects: the rows' and the legend's.
pub fn flag_window_boxes(state: &FlagWindowState) -> [(i16, i16, i16, i16); 2] {
    let (x, y, w, h) = (FLAG_WINDOW_X, state.panel_y, FLAG_WINDOW_W, state.panel_h);
    let (dx, dy, lw, lh) = FLAG_WINDOW_LEGEND_BOX;
    [(x, y, w, h), (x + w + dx, y + h + dy, lw, lh)]
}

/// The slot's hand-back target.
pub const FLAG_WINDOW_EXIT_SLOT: u16 = slot::DRAW_TICK;
