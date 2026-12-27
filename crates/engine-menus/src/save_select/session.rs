//! The save-select session state machine (`SaveSelectSession`).

use super::*;

/// Save-select session state machine.
#[derive(Debug, Clone)]
pub struct SaveSelectSession {
    pub(super) mode: SaveSelectMode,
    pub(super) slots: Vec<SlotSnapshot>,
    pub(super) phase: SelectPhase,
    /// The "Now checking" grace for the next card check: retail's
    /// `state[+0x228]` seed (`0x10E` on a first probe, [`CARD_CHECK_GRACE`]
    /// after). Public knob so tests can fast-forward the dialog.
    pub(super) now_checking_frames: u16,
    /// A test fixed the beat with [`Self::set_now_checking_frames`]: the
    /// grace stays what it set and no block scan follows it.
    pub(super) beat_overridden: bool,
    /// A card check has run in this screen (retail's probed flag, raised by
    /// card-op staging): later checks hold [`CARD_CHECK_GRACE`].
    pub(super) probed: bool,
    /// Frames since the current card check began (`0x801EF124`, the card
    /// screen's frame count since the commit).
    pub(super) check_elapsed: u16,
    /// The block scan's length over the card under check, once the host has
    /// read it ([`Self::set_card_scan`], [`card_walk_frames`]).
    pub(super) card_scan_saves: Option<u16>,
    /// Frames the block scan has run, once the grace is out.
    pub(super) scan_elapsed: Option<u16>,
    /// 12-bit fixed-point slide-in animation timer (0..=4096). Holds
    /// at 0 while Browsing/Done. On entry to `NowChecking` it resets
    /// to 0 and ramps `+SLIDE_ANIM_RATE` per tick, clamped at
    /// `SLIDE_ANIM_FULL`. Drives the linear interpolation
    /// `pos = start + (target - start) * t / 4096` used by the
    /// renderer to slide the slot composite + NowChecking dialog
    /// into place. Mirrors retail's per-element `DAT_801ef194` /
    /// `DAT_801ef160` (collapsed into a single timer here since the
    /// engine doesn't currently break the slide into independent
    /// elements).
    pub(super) slide_anim_t: u16,
    /// See [`Self::backing_out`].
    pub(super) backing_out: bool,
    /// See [`Self::open_from_menu`].
    pub(super) card_waits: bool,
    /// Frames left of the way out ([`Self::leaving`]).
    pub(super) leaving: Option<u16>,
    /// Frames until the pills stand unwashed ([`Self::open_from_menu`]).
    pub(super) opening: u16,
    /// 12-bit fixed-point slide-in timer for the bottom info panel and the
    /// block grid. Mirrors retail's card-text fade `DAT_801ef1a0`, read by
    /// `FUN_801E08D8` (the panel's y) and `FUN_801E06C0` (the grid's slide,
    /// `0x801E0740`), which is distinct from the slot-composite timer
    /// above: the panel starts off-screen below the stage at y=394 and
    /// rises to its parked y=138 once the card has answered - under the
    /// "Now checking" dialog, at [`CARD_TEXT_RATE`] - and keeps ramping
    /// through SlotPreview / ConfirmOverwrite / ConfirmDelete. Holds at 0
    /// while Browsing / Done and until the card answers.
    pub(super) info_panel_slide_anim_t: u16,
    /// The "Now checking" dialog's own slide timer, retail's `DAT_801ef160`
    /// (mode `0` of `FUN_801E1C1C`): stepped up `SLIDE_ANIM_RATE` a tick
    /// while the card check runs and back down once it ends, clamped
    /// `0..=0x1000`; the dialog draws while it is non-zero
    /// (`0x801DD6B8..0x801DD76C`). So the dialog slides back out to the
    /// right when the grid opens, where the pill composite's timer above
    /// stays landed.
    pub(super) now_checking_t: u16,
    /// Frames from a pill's confirm to the check's own first pass, and the
    /// check's flag `0x801EF15C` as the dialog's timer reads it: the timer
    /// steps at the top of a pass on the flag of the pass before, and the
    /// dialog drew ahead of the step (`0x801DD6B8..0x801DD7F4`), so what is on
    /// screen trails the flag by two passes.
    pub(super) check_lead: u8,
    pub(super) checking_seen: [bool; 2],
    /// The Yes / No box's slide timer `0x801EF1A4` ([`Self::confirm_t`]).
    pub(super) confirm_t: u16,
    /// The row the box's hand draws on ([`Self::confirm_row`]).
    pub(super) confirm_row: u8,
    /// Opt-in retail two-stage flow: the slot list is the console's two
    /// **memory-card slots** rather than the save blocks themselves, so
    /// Save mode must cross the same `NowChecking` card-read beat Load
    /// mode does before the host can show the card's block grid. See the
    /// module docs. Default `false` = the flat block-list model.
    pub(super) card_slots_mode: bool,
    /// The four memory-card kernel events [`card_status_poll`] tests on
    /// every frame of the `NowChecking` beat. A host with a real card
    /// reader latches them through [`Self::set_card_events`]; the
    /// default all-`false` means "no card hardware is reporting", which
    /// leaves the beat to run its full [`Self::now_checking_frames`]
    /// count exactly as a disk-backed host expects.
    pub(super) card_events: [bool; CARD_STATUS_EVENTS],
    /// Retail's `DAT_801EF17C`. Cleared on entry to `NowChecking`
    /// (retail clears it in `FUN_801E3294`'s state 0) and advanced by
    /// [`card_status_poll`] on every frame of the beat.
    pub(super) card_poll_counter: u16,
    /// The port under check has no card in it: the check ends in sub-mode
    /// `0x08`'s line with no grid behind it ([`Self::card_missing`]).
    pub(super) card_missing: bool,
}

/// What a save screen's pill row addresses - and the one thing that decides
/// whether the session runs retail's two-stage card flow.
///
/// Hosts do not set [`SaveSelectSession::set_card_slots_mode`]; they declare
/// a rack and [`SaveSelectSession::for_rack`] derives the flag from it. That
/// is deliberate: the mode is a property of *what the slot list is*, not a
/// switch a host may flip independently, and having each host decide
/// separately is the exact shape `scripts/ci/check-ui-host-drift.py` calls a
/// simulation divergence.
///
/// The driver around a card-ports session lives in
/// [`crate::save_screen::SaveScreenFlow`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveRack {
    /// Flat: the pill row **is** the block list. A pick off the pills is a
    /// pick of the save itself. Kept for headless drivers that own a plain
    /// list of saves and never show a second stage.
    Blocks(Vec<SlotSnapshot>),
    /// Retail: the pills are the console's memory-card **ports**, and the
    /// 5x3 preview grid is the chosen port's fifteen blocks. `present` on a
    /// port means "something is mounted here", not "this holds a save".
    CardPorts(Vec<SlotSnapshot>),
}

impl SaveRack {
    /// The pill row's entries.
    pub fn slots(&self) -> &[SlotSnapshot] {
        match self {
            Self::Blocks(s) | Self::CardPorts(s) => s,
        }
    }

    /// `true` for the two-stage card flow.
    pub fn is_card_ports(&self) -> bool {
        matches!(self, Self::CardPorts(_))
    }
}

impl SaveSelectSession {
    /// Build a session against a [`SaveRack`], taking the card-slots mode
    /// from the rack's kind. This is the constructor hosts use; `new` is the
    /// flat-list shorthand behind it.
    pub fn for_rack(mode: SaveSelectMode, rack: &SaveRack) -> Self {
        let mut s = Self::new(mode, rack.slots().to_vec());
        s.card_slots_mode = rack.is_card_ports();
        s
    }

    /// The title's CONTINUE: the Load screen over `rack`, opened by the title
    /// itself and owing nothing to the field.
    ///
    /// Retail runs it inside the title overlay's own front-end machine
    /// (`FUN_801DDCCC`, see `legaia_engine_title::title_overlay`): `AttractIdle`
    /// (sub-mode `0x10`) confirms on `pad & 0x844` (`0x801DDC04`), and row 1
    /// stores `0x18` (`ContinueFadeIn`, `0x801DDC5C`) with the cue `0x20`.
    /// From there the card manager (`0x14` -> `0x07` -> `0x15` -> `0x09` ->
    /// `0x0A` -> `0x0B` -> `0x0E`, the load leg `0x04` / `0x05`) runs to
    /// `LaunchFade` (`0x16`), which writes master mode `2` on the load route
    /// (`0x801DFAFC`). No field runs under the title, so no pause-menu gate
    /// (a dialogue, a lock, an op-`0x49` park) stands in front of it.
    ///
    /// Both play hosts open Continue through this: the native window as its
    /// standalone save select, the browser page as a title-opened save
    /// sub-screen. The page used to reach it through the pause menu's Load
    /// row, whose field gates could send a Continue back to the title.
    // REF: FUN_801DDCCC
    pub fn title_continue(rack: &SaveRack) -> Self {
        Self::for_rack(SaveSelectMode::Load, rack)
    }

    pub fn new(mode: SaveSelectMode, slots: Vec<SlotSnapshot>) -> Self {
        let phase = if slots.is_empty() {
            SelectPhase::Done(SelectOutcome::Cancelled)
        } else {
            SelectPhase::Browsing { cursor: 0 }
        };
        Self {
            mode,
            slots,
            phase,
            now_checking_frames: DEFAULT_NOW_CHECKING_FRAMES,
            beat_overridden: false,
            probed: false,
            check_elapsed: 0,
            card_scan_saves: None,
            scan_elapsed: None,
            slide_anim_t: 0,
            backing_out: false,
            card_waits: false,
            leaving: None,
            opening: 0,
            info_panel_slide_anim_t: 0,
            now_checking_t: 0,
            check_lead: 0,
            checking_seen: [false; 2],
            confirm_t: 0,
            confirm_row: 1,
            card_slots_mode: false,
            card_events: [false; CARD_STATUS_EVENTS],
            card_poll_counter: 0,
            card_missing: false,
        }
    }

    /// Build a session whose slot list comes straight off a memory
    /// card's directory.
    ///
    /// Chains the three retail pieces the way retail chains them:
    /// [`card_directory_scan`] fills the fifteen-entry table and counts
    /// the files, [`card_free_blocks`] turns the summed file sizes into
    /// a free-block budget, and [`classify_card_directory`] spends that
    /// budget deciding which unmatched blocks are genuinely free rather
    /// than merely unreadable. The negative free-block count retail can
    /// return for an over-full card is floored at zero here, since it is
    /// consumed as a budget.
    pub fn from_card_directory(mode: SaveSelectMode, entries: &[CardDirEntry]) -> Self {
        let (table, count) = card_directory_scan(entries);
        let avail = card_free_blocks(&table, count).max(0) as u32;
        let names: Vec<&[u8]> = table[..count].iter().map(|e| e.name.as_slice()).collect();
        Self::new(mode, card_directory_slots(&names, avail))
    }

    /// Latch this frame's four memory-card kernel events.
    ///
    /// A host driving real card hardware sets these before each
    /// [`Self::tick`]; the `NowChecking` beat then ends as soon as the
    /// card reports rather than sitting out its full frame count, and a
    /// missing card fails the beat instead of silently succeeding. Hosts
    /// with no card reader leave them alone.
    pub fn set_card_events(&mut self, events: [bool; CARD_STATUS_EVENTS]) {
        self.card_events = events;
    }

    /// The events last latched by [`Self::set_card_events`].
    pub fn card_events(&self) -> [bool; CARD_STATUS_EVENTS] {
        self.card_events
    }

    /// The retail two-stage memory-card flow: Save mode crosses the
    /// `NowChecking` card-read beat and lands in
    /// [`SelectPhase::SlotPreview`], where the host renders the chosen
    /// card's block grid, and the overwrite prompt fires from the preview
    /// rather than from the pill row.
    ///
    /// **Hosts do not call this** - they build a [`SaveRack`] and let
    /// [`Self::for_rack`] derive the flag, so the two hosts cannot make the
    /// call differently. It stays public for tests that want a session in a
    /// given mode without constructing a rack around it.
    pub fn set_card_slots_mode(&mut self, on: bool) {
        self.card_slots_mode = on;
    }

    /// `true` when the two-stage memory-card flow is enabled.
    pub fn card_slots_mode(&self) -> bool {
        self.card_slots_mode
    }

    /// Current slide-in animation t (12-bit fixed-point 0..=4096).
    /// Render code interpolates `pos = start + (target - start) * t /
    /// 4096`. Returns 0 outside the Load-active phases (Browsing /
    /// Done). See [`SLIDE_ANIM_RATE`] for the ramp rate and
    /// [`SLIDE_ANIM_FULL`] for the fully-arrived sentinel.
    pub fn slide_anim_t(&self) -> u16 {
        self.slide_anim_t
    }

    /// The block grid is on its way back to the pill row: the grid and its
    /// panel slide off, then the picked pill returns to the row. No pad is
    /// read until it lands.
    ///
    /// PORT: FUN_801DD35C (sub-mode `0x14`, `0x801DE030..0x801DE060`)
    pub fn backing_out(&self) -> bool {
        self.backing_out
    }

    /// A pause-menu row opens the screen: it fades in over
    /// [`CARD_OPEN_FADE_FRAMES`], behind the root list's windows where a list
    /// is up to slide off (`from_root`, [`CARD_OPEN_SLIDE_FRAMES`]).
    ///
    /// `keep_waits` keeps retail's two waits: the pad reads nothing under the
    /// fade, and a cancel on the pills stands black for
    /// [`CANCEL_LEAVE_FRAMES`], which a button cuts as it cuts a result
    /// line's. Neither reads a card. Without it the pills take a press at
    /// once and a cancel closes at once. The title's
    /// Continue opens the screen its own way.
    pub fn open_from_menu(&mut self, from_root: bool, keep_waits: bool) {
        self.card_waits = keep_waits;
        self.opening = CARD_OPEN_FADE_FRAMES;
        if from_root {
            self.opening += CARD_OPEN_SLIDE_FRAMES;
        }
    }

    /// Whether the screen draws: not ahead of the root list's last window,
    /// and not on the way out past the press's own frame.
    pub fn drawn(&self) -> bool {
        self.opening <= CARD_OPEN_FADE_FRAMES
            && self.leaving.is_none_or(|left| left == CANCEL_LEAVE_FRAMES)
    }

    /// The subtractive wash over the screen as it opens, `255` black to `0`:
    /// the countdown word over sixteen (`0x801DD774..0x801DD7B8`), drawn
    /// ahead of the frame's own step.
    ///
    /// PORT: FUN_801DD35C (the countdown's wash, `0x801DD774..0x801DD7B8`)
    pub fn open_fade(&self) -> u8 {
        if self.opening > CARD_OPEN_FADE_FRAMES {
            0
        } else {
            (self.opening * 0x10).min(0xFF) as u8
        }
    }

    /// The pad reaches the pills: with retail's waits kept, from the frame
    /// that spends the countdown, whose wash is the one before's.
    pub fn pills_read_pad(&self) -> bool {
        !self.card_waits || self.opening <= 2
    }

    /// The screen has been backed out of and stands black
    /// ([`Self::open_from_menu`]).
    ///
    /// PORT: FUN_801DD35C (sub-mode `0x16` with no message, `0x801DF8D0..0x801DFA8C`)
    pub fn leaving(&self) -> bool {
        self.leaving.is_some()
    }

    /// Current info-panel slide-in animation t (12-bit fixed-point
    /// 0..=4096). Renderer uses this to interpolate the panel's
    /// y-origin between [`INFO_PANEL_OFFSCREEN_Y`] (off-screen below
    /// stage, t=0) and [`INFO_PANEL_PARKED_Y`] (parked under load
    /// chrome, t=4096) via [`interpolate_anim`]. Mirrors retail's
    /// `DAT_801ef1a0` which is held to 0 by `FUN_801DD35C` until the
    /// NowChecking dialog completes, then ramps during SlotPreview /
    /// Confirm phases.
    pub fn info_panel_slide_anim_t(&self) -> u16 {
        self.info_panel_slide_anim_t
    }

    /// The "Now checking" dialog's slide timer (12-bit fixed point): the
    /// dialog is on screen while it is non-zero.
    pub fn now_checking_t(&self) -> u16 {
        self.now_checking_t
    }

    /// Override the "Now checking" dialog duration (frames @ 60 Hz).
    /// Tests use this to bypass the 2-second beat.
    pub fn set_now_checking_frames(&mut self, frames: u16) {
        self.now_checking_frames = frames;
        self.beat_overridden = true;
    }

    /// The host has read the card under check: it holds `saves` Legend of
    /// Legaia saves. From here the card has answered (the grid and the
    /// card-text fade come up under the dialog) and the beat ends with
    /// retail's block scan, `walk_frames` long ([`card_walk_frames`]), once
    /// the grace is out.
    pub fn set_card_scan(&mut self, walk_frames: u16) {
        self.card_scan_saves = Some(walk_frames);
    }

    /// The port under check has no card in it: its check runs the grace out
    /// and stops on "No MEMORY CARD inserted".
    pub fn set_card_missing(&mut self) {
        self.card_missing = true;
    }

    /// Whether the last check found no card in the port. Nothing slides in
    /// behind the line that says so: the card-text timer runs down instead.
    ///
    /// PORT: FUN_801DD35C (sub-mode `0x08`, `0x801DE4A4..0x801DE634`)
    pub fn card_missing(&self) -> bool {
        self.card_missing
    }

    /// Whether the rack has a card in `port`; `None` off the pill row's end.
    pub fn port_mounted(&self, port: u8) -> Option<bool> {
        self.slots.get(usize::from(port)).map(|s| s.present)
    }

    /// A card went into or came out of a port while the screen is up. Pulled
    /// from under its own grid, the screen stops on the no-card line; put in
    /// while that line is up, it is checked at once (`0x801DE5AC..0x801DE5D8`
    /// stores `0x07`).
    pub fn set_port(&mut self, pill: SlotSnapshot) {
        let (port, present) = (pill.slot, pill.present);
        if let Some(slot) = self.slots.get_mut(usize::from(port)) {
            *slot = pill;
        }
        if port != self.current_slot() || self.backing_out {
            return;
        }
        match self.phase {
            SelectPhase::SlotPreview { slot } if present && self.card_missing => {
                self.card_poll_counter = 0;
                self.phase = SelectPhase::NowChecking {
                    slot,
                    frames_remaining: self.begin_card_check(),
                };
            }
            SelectPhase::SlotPreview { slot } | SelectPhase::ConfirmOverwrite { slot, .. }
                if !present =>
            {
                self.card_missing = true;
                self.phase = SelectPhase::SlotPreview { slot };
            }
            _ => {}
        }
    }

    /// Whether the card under check has answered: the host read it and the
    /// reader's latency ([`CARD_ANSWER_FRAMES`]) has run. `false` outside
    /// the "Now checking" beat.
    pub fn card_answered(&self) -> bool {
        matches!(self.phase, SelectPhase::NowChecking { .. })
            && self.card_scan_saves.is_some()
            && !self.beat_overridden
            && self.check_elapsed >= CARD_ANSWER_FRAMES
    }

    /// Frames since the current card check began: retail's `0x801EF124`.
    pub fn card_check_elapsed(&self) -> u16 {
        self.check_elapsed
    }

    /// Frames the block scan has run (`None` until the grace is out).
    pub fn card_scan_elapsed(&self) -> Option<u16> {
        self.scan_elapsed
    }

    /// Read-only accessor used by render code to compute the dialog's
    /// dwell percentage.
    pub fn now_checking_frames(&self) -> u16 {
        self.now_checking_frames
    }

    pub fn mode(&self) -> SaveSelectMode {
        self.mode
    }

    pub fn slots(&self) -> &[SlotSnapshot] {
        &self.slots
    }

    pub fn phase(&self) -> SelectPhase {
        self.phase
    }

    pub fn is_done(&self) -> bool {
        matches!(self.phase, SelectPhase::Done(_))
    }

    pub fn outcome(&self) -> Option<SelectOutcome> {
        match self.phase {
            SelectPhase::Done(o) => Some(o),
            _ => None,
        }
    }

    /// Index of the slot the cursor is pointing at, regardless of phase.
    pub fn current_slot(&self) -> u8 {
        match self.phase {
            SelectPhase::Browsing { cursor } => cursor,
            SelectPhase::NowChecking { slot, .. } | SelectPhase::SlotPreview { slot } => slot,
            SelectPhase::ConfirmOverwrite { slot, .. }
            | SelectPhase::ConfirmDelete { slot, .. }
            | SelectPhase::Committing { slot, .. } => slot,
            SelectPhase::Done(_) => 0,
        }
    }

    pub(super) fn slot_at(&self, idx: u8) -> Option<&SlotSnapshot> {
        self.slots.get(idx as usize)
    }

    pub fn tick(&mut self, input: SelectInput) -> Vec<SelectEvent> {
        let mut events = Vec::new();
        if self.backing_out {
            self.step_back_out();
            return events;
        }
        self.opening = self.opening.saturating_sub(1);
        if let Some(left) = self.leaving {
            // The press's own frame is the ramp's first.
            const RAMP: u16 = LOAD_LAUNCH_RAMP_FRAMES + CANCEL_LEAVE_TAIL_FRAMES - 1;
            let pressed = input.cross || input.circle || input.triangle;
            self.leaving = Some(if pressed && left > RAMP {
                RAMP - 1
            } else {
                left.saturating_sub(1)
            });
            if self.leaving == Some(0) {
                self.leaving = None;
                self.phase = SelectPhase::Done(SelectOutcome::Cancelled);
                events.push(SelectEvent::Cancelled);
            }
            return events;
        }
        let mut input = input;
        if self.step_confirm_slide() {
            input = SelectInput::default();
        }
        if let SelectPhase::ConfirmOverwrite { cursor, .. } = self.phase {
            self.confirm_row = cursor;
        }
        match self.phase {
            SelectPhase::Browsing { cursor } => self.tick_browsing(cursor, input, &mut events),
            SelectPhase::NowChecking {
                slot,
                frames_remaining,
            } => {
                self.tick_now_checking(slot, frames_remaining, &mut events);
            }
            SelectPhase::SlotPreview { slot } => {
                self.tick_slot_preview(slot, input, &mut events);
            }
            SelectPhase::ConfirmOverwrite { slot, cursor } => {
                self.tick_confirm(ConfirmKind::Overwrite, slot, cursor, input, &mut events);
            }
            SelectPhase::ConfirmDelete { slot, cursor } => {
                self.tick_confirm(ConfirmKind::Delete, slot, cursor, input, &mut events);
            }
            SelectPhase::Committing {
                slot,
                frames_remaining,
                report,
            } => self.tick_committing(slot, frames_remaining, report, input, &mut events),
            SelectPhase::Done(_) => {}
        }
        self.advance_slide_anim();
        events
    }

    /// The Yes / No box's slide timer `0x801EF1A4`, `0..=0x1000`: the box
    /// stands at `y = 0x158 - t / 0x10` and draws while the timer is non-zero
    /// (mode `3`, `0x801DFCE8..0x801DFD14`). It stays landed under the write /
    /// read panel, which covers it.
    pub fn confirm_t(&self) -> u16 {
        self.confirm_t
    }

    /// The row the box's hand draws on, `0` = Yes: a step shows a frame after
    /// its press, as the grid's does.
    pub fn confirm_row(&self) -> u8 {
        self.confirm_row
    }

    /// Whether the next frame of the box's slide reads no pad. The question
    /// (sub-mode `0x0E`) reads it from the frame the box lands on
    /// (`0x801DEC64..0x801DEC78`), the grid (`0x0B`) from the frame the box is
    /// gone on (`0x801DEA70..0x801DEA88`).
    pub fn confirm_sliding(&self) -> bool {
        self.card_slots_mode
            && match self.phase {
                SelectPhase::ConfirmOverwrite { .. } => {
                    self.confirm_t + SLIDE_ANIM_RATE < SLIDE_ANIM_FULL
                }
                SelectPhase::SlotPreview { .. } => self.confirm_t > SLIDE_ANIM_RATE,
                _ => false,
            }
    }

    /// One frame of the box's slide. Returns whether the pad is withheld.
    fn step_confirm_slide(&mut self) -> bool {
        let held = self.confirm_sliding();
        self.confirm_t = match self.phase {
            _ if !self.card_slots_mode => 0,
            SelectPhase::ConfirmOverwrite { .. } => {
                (self.confirm_t + SLIDE_ANIM_RATE).min(SLIDE_ANIM_FULL)
            }
            SelectPhase::SlotPreview { .. } => self.confirm_t.saturating_sub(SLIDE_ANIM_RATE),
            SelectPhase::Committing { .. } => self.confirm_t,
            _ => 0,
        };
        held
    }

    /// One frame of the way back to the pill row: the card-text fade
    /// `0x801EF1A0` falls first, and the slide timer `0x801EF194` from the
    /// frame it is spent on.
    fn step_back_out(&mut self) {
        self.now_checking_t = self.now_checking_t.saturating_sub(SLIDE_ANIM_RATE);
        self.info_panel_slide_anim_t = self.info_panel_slide_anim_t.saturating_sub(SLIDE_ANIM_RATE);
        if self.info_panel_slide_anim_t > 0 {
            return;
        }
        self.slide_anim_t = self.slide_anim_t.saturating_sub(SLIDE_ANIM_RATE);
        if self.slide_anim_t == 0 {
            self.backing_out = false;
            self.phase = SelectPhase::Browsing {
                cursor: self.current_slot(),
            };
        }
    }

    /// Ramps `slide_anim_t` + `info_panel_slide_anim_t` based on the
    /// current phase.
    ///
    /// * `slide_anim_t` (slot composite pill + NowChecking dialog):
    ///   holds at 0 during Browsing/Done; ramps during NowChecking /
    ///   SlotPreview / Confirm.
    /// * `info_panel_slide_anim_t` (bottom info panel): holds at 0
    ///   during Browsing / NowChecking / Done so the panel stays
    ///   off-screen while the "checking" beat runs; ramps during
    ///   SlotPreview / Confirm so the panel slides up only after the
    ///   dialog dismisses. Mirrors retail's two-stage flow where
    ///   `DAT_801ef1a0` only starts incrementing once `DAT_801ef160`
    ///   (NowChecking) has retracted.
    pub(super) fn advance_slide_anim(&mut self) {
        // The dialog's flag `0x801EF15C` is up for the card check alone; its
        // timer steps toward the flag either way (`0x801DD6E8..0x801DD76C`).
        let checking =
            matches!(self.phase, SelectPhase::NowChecking { .. }) && self.check_lead == 0;
        let flag = self.checking_seen[1];
        self.checking_seen = [checking, self.checking_seen[0]];
        self.now_checking_t = if flag {
            self.now_checking_t
                .saturating_add(SLIDE_ANIM_RATE)
                .min(SLIDE_ANIM_FULL)
        } else {
            self.now_checking_t.saturating_sub(SLIDE_ANIM_RATE)
        };
        match self.phase {
            SelectPhase::Browsing { .. } | SelectPhase::Done(_) => {
                self.slide_anim_t = 0;
                self.info_panel_slide_anim_t = 0;
            }
            SelectPhase::NowChecking { .. } if self.check_lead > 0 => {}
            SelectPhase::NowChecking { .. } => {
                self.slide_anim_t = self.slide_anim_t.saturating_add(SLIDE_ANIM_RATE);
                if self.slide_anim_t > SLIDE_ANIM_FULL {
                    self.slide_anim_t = SLIDE_ANIM_FULL;
                }
                // The card-text fade `0x801EF1A0` (the info panel's rise and
                // the grid's slide) waits for the card's answer, then ramps
                // under the dialog: the tail's gate is the fade flag, the
                // slide timer landed, no block count, no fault and the scan
                // request cleared (`0x801DFDD4..0x801DFE64`).
                if self.card_answered() {
                    self.info_panel_slide_anim_t = self
                        .info_panel_slide_anim_t
                        .saturating_add(CARD_TEXT_RATE)
                        .min(SLIDE_ANIM_FULL);
                } else {
                    self.info_panel_slide_anim_t = 0;
                }
            }
            SelectPhase::SlotPreview { .. }
            | SelectPhase::ConfirmOverwrite { .. }
            | SelectPhase::ConfirmDelete { .. }
            | SelectPhase::Committing { .. } => {
                self.slide_anim_t = self.slide_anim_t.saturating_add(SLIDE_ANIM_RATE);
                if self.slide_anim_t > SLIDE_ANIM_FULL {
                    self.slide_anim_t = SLIDE_ANIM_FULL;
                }
                self.info_panel_slide_anim_t = if self.card_missing {
                    self.info_panel_slide_anim_t.saturating_sub(SLIDE_ANIM_RATE)
                } else {
                    self.info_panel_slide_anim_t.saturating_add(SLIDE_ANIM_RATE)
                };
                if self.info_panel_slide_anim_t > SLIDE_ANIM_FULL {
                    self.info_panel_slide_anim_t = SLIDE_ANIM_FULL;
                }
            }
        }
    }

    pub(super) fn tick_browsing(
        &mut self,
        cursor: u8,
        input: SelectInput,
        events: &mut Vec<SelectEvent>,
    ) {
        if input.circle && self.card_waits && self.card_slots_mode {
            self.leaving = Some(CANCEL_LEAVE_FRAMES);
            return;
        }
        if input.circle {
            self.phase = SelectPhase::Done(SelectOutcome::Cancelled);
            events.push(SelectEvent::Cancelled);
            return;
        }
        if input.up {
            let new = self.step(cursor, -1);
            if new != cursor {
                self.phase = SelectPhase::Browsing { cursor: new };
                events.push(SelectEvent::CursorMoved { slot: new });
            }
            return;
        }
        if input.down {
            let new = self.step(cursor, 1);
            if new != cursor {
                self.phase = SelectPhase::Browsing { cursor: new };
                events.push(SelectEvent::CursorMoved { slot: new });
            }
            return;
        }
        if input.cross {
            let snap = match self.slot_at(cursor) {
                Some(s) => s.clone(),
                None => return,
            };
            match (self.mode, snap.present) {
                (SaveSelectMode::Load, false) if !self.card_slots_mode => {
                    events.push(SelectEvent::InvalidConfirm);
                }
                (SaveSelectMode::Load, _) => {
                    // Retail: pressing X on a non-empty slot opens the
                    // "Now checking. Do not remove MEMORY CARD" dialog
                    // for ~2 seconds, then transitions to the slot
                    // preview (portrait grid + info panel).
                    // Retail clears `DAT_801EF17C` in `FUN_801E3294`'s
                    // state 0, on the way into the poll.
                    self.card_poll_counter = 0;
                    self.phase = SelectPhase::NowChecking {
                        slot: cursor,
                        frames_remaining: self.begin_card_check(),
                    };
                    events.push(SelectEvent::EnteredNowChecking { slot: cursor });
                }
                // Card-slots mode: a Save picks a *card*, not a block, so
                // it crosses the same "Now checking" card-read beat Load
                // does and lands in SlotPreview for the host to draw the
                // card's block grid. `present` here means "a card is in
                // this slot"; retail checks an empty one like any other, in
                // either direction, and says there is no card in it.
                (SaveSelectMode::Save, _) if self.card_slots_mode => {
                    // Retail clears `DAT_801EF17C` in `FUN_801E3294`'s
                    // state 0, on the way into the poll.
                    self.card_poll_counter = 0;
                    self.phase = SelectPhase::NowChecking {
                        slot: cursor,
                        frames_remaining: self.begin_card_check(),
                    };
                    events.push(SelectEvent::EnteredNowChecking { slot: cursor });
                }
                (SaveSelectMode::Save, true) => {
                    self.phase = SelectPhase::ConfirmOverwrite {
                        slot: cursor,
                        cursor: 1, // default to "No" for safety
                    };
                    events.push(SelectEvent::EnteredConfirm {
                        slot: cursor,
                        kind: ConfirmKind::Overwrite,
                    });
                }
                (SaveSelectMode::Save, false) => {
                    // Empty slot - go straight to "Saved" outcome (no
                    // destructive prompt needed).
                    self.phase = SelectPhase::Done(SelectOutcome::Saved(cursor));
                    events.push(SelectEvent::Confirmed {
                        slot: cursor,
                        kind: ConfirmKind::Overwrite,
                    });
                }
            }
            return;
        }
        if input.triangle && self.mode == SaveSelectMode::Save {
            // Triangle = delete shortcut on the save screen.
            if let Some(s) = self.slot_at(cursor)
                && s.present
            {
                self.phase = SelectPhase::ConfirmDelete {
                    slot: cursor,
                    cursor: 1,
                };
                events.push(SelectEvent::EnteredConfirm {
                    slot: cursor,
                    kind: ConfirmKind::Delete,
                });
            }
        }
    }

    /// Card-op staging (`0x07`, `0x801DE134`): start a card check and return
    /// its grace. The first probe holds `0x78 + 0x96`; the staging raises the
    /// probed flag, so later checks in the same screen hold `0x78`.
    pub(super) fn begin_card_check(&mut self) -> u16 {
        let grace = if self.probed && !self.beat_overridden {
            CARD_CHECK_GRACE
        } else {
            self.now_checking_frames
        };
        self.probed = true;
        self.check_lead = if self.beat_overridden {
            0
        } else {
            CARD_CHECK_LEAD
        };
        self.check_elapsed = 0;
        self.card_scan_saves = None;
        self.scan_elapsed = None;
        self.card_missing = false;
        grace
    }

    /// Run one frame of the "Now checking" card-read beat.
    ///
    /// The beat is the card screen's check (sub-mode `0x15`, `0x801DE260`):
    /// it holds while the grace card-op staging seeded is non-zero
    /// ([`Self::begin_card_check`]), then - once the host has read the card
    /// ([`Self::set_card_scan`]) - runs retail's block scan (`0x09` /
    /// `0x0A`, [`card_walk_frames`]) before the grid opens. Beside that,
    /// `FUN_801E3294`'s state 1 polls the card every frame through
    /// `FUN_801E3900`; that poll is [`card_status_poll`], and it runs on
    /// every frame of this phase.
    ///
    /// * [`CardStatus::Ready`] / [`CardStatus::Complete`] - the card
    ///   answered, so the beat ends early and the slot preview opens.
    /// * [`CardStatus::NoCard`] - retail prints "NOT CARD" and fails the
    ///   read; the session drops back to browsing with
    ///   [`SelectEvent::CardReadFailed`].
    /// * [`CardStatus::Pending`] / [`CardStatus::Aborted`] - nothing
    ///   conclusive, so the grace and the scan decide. With no card events
    ///   latched (the default) this is the only path taken.
    ///
    /// The poll models retail's four `TestEvent` calls, and `TestEvent`
    /// *consumes* the event it tests - so the latched flags are cleared
    /// through [`card_events_drain`] once the poll has read them. Without
    /// that, a host that latches an event once would keep re-reporting it
    /// on every later frame of every later beat.
    pub(super) fn tick_now_checking(
        &mut self,
        slot: u8,
        frames_remaining: u16,
        events: &mut Vec<SelectEvent>,
    ) {
        if self.check_lead > 0 {
            self.check_lead -= 1;
            return;
        }
        self.check_elapsed = self.check_elapsed.saturating_add(1);
        let mut counter = self.card_poll_counter;
        let status = card_status_poll(self.card_events, &mut counter);
        self.card_poll_counter = counter;
        card_events_drain(&mut self.card_events);

        match status {
            CardStatus::Ready | CardStatus::Complete => {
                self.phase = SelectPhase::SlotPreview { slot };
                events.push(SelectEvent::EnteredSlotPreview { slot });
                return;
            }
            CardStatus::NoCard => {
                self.phase = SelectPhase::Browsing { cursor: slot };
                events.push(SelectEvent::CardReadFailed { slot });
                return;
            }
            CardStatus::Pending | CardStatus::Aborted => {}
        }

        if frames_remaining == 0 {
            // The grace is out (`0x15` hands to `0x09`): a card the host has
            // read runs retail's block scan under the dialog before the grid
            // opens (`0x0A` -> `0x0B`).
            if let Some(walk) = self.card_scan_saves.filter(|_| !self.beat_overridden) {
                let elapsed = self.scan_elapsed.map_or(0, |e| e.saturating_add(1));
                self.scan_elapsed = Some(elapsed);
                if elapsed < walk {
                    return;
                }
            }
            self.phase = SelectPhase::SlotPreview { slot };
            events.push(SelectEvent::EnteredSlotPreview { slot });
        } else {
            self.phase = SelectPhase::NowChecking {
                slot,
                frames_remaining: frames_remaining - 1,
            };
        }
    }

    pub(super) fn tick_slot_preview(
        &mut self,
        slot: u8,
        input: SelectInput,
        events: &mut Vec<SelectEvent>,
    ) {
        if input.circle {
            // A card's grid slides out; a flat rack has no second stage.
            if self.card_slots_mode {
                self.backing_out = true;
            } else {
                self.phase = SelectPhase::Browsing { cursor: slot };
            }
            events.push(SelectEvent::SlotPreviewCancelled { slot });
            return;
        }
        if input.cross {
            // Save mode reaches the preview only in card-slots mode (the
            // host is showing the card's block grid). Confirming there is
            // a destructive write, so it lands on the overwrite prompt
            // rather than committing - retail's "Do you wish to save?".
            // A card Load asks too ("Do you wish to load?", PROT 0899
            // `0x801E25F0..0x801E2600` on the load op flag): replacing the
            // running game is as final as overwriting a block.
            if self.mode == SaveSelectMode::Save || self.card_slots_mode {
                self.phase = SelectPhase::ConfirmOverwrite {
                    slot,
                    cursor: 1, // default to "No" for safety
                };
                events.push(SelectEvent::EnteredConfirm {
                    slot,
                    kind: ConfirmKind::Overwrite,
                });
                return;
            }
            self.phase = SelectPhase::Done(SelectOutcome::Loaded(slot));
            events.push(SelectEvent::LoadConfirmed { slot });
        }
    }

    // REF: FUN_801d688c (the Yes/No confirm cursor - retail sub-screen 0x03
    // drives it with `FUN_801D688C(&DAT_801E46D0, 2, 1)`). A cross-reference,
    // not a port: the routine itself is `legaia_engine_system::menu_input` (`//! PORT:
    // FUN_801d688c`), whose `menu_cursor_nav` this calls. Here it advances the
    // 2-item horizontal cursor and reports confirm / cancel / move, and the
    // Yes/No branch is decided from the resulting cursor (retail return `1` =
    // the caller inspects the cursor to pick Yes vs No).
    pub(super) fn tick_confirm(
        &mut self,
        kind: ConfirmKind,
        slot: u8,
        cursor: u8,
        input: SelectInput,
        events: &mut Vec<SelectEvent>,
    ) {
        let mut cell = cursor as u32;
        let buttons = NavButtons {
            confirm: input.cross,
            cancel: input.circle,
            // The Yes/No prompt is horizontal; accept the vertical d-pad too
            // so the toggle works with either axis (equivalent to a 2-item
            // wrap either way).
            left: input.left || input.up,
            right: input.right || input.down,
        };
        // Backing out of the prompt returns where it was opened from: the
        // pill row in the flat model, but the card's block grid in
        // card-slots mode (the overwrite prompt is raised from the
        // preview there, so "No" must not eject the player to the pills).
        let back = if self.card_slots_mode && kind == ConfirmKind::Overwrite {
            SelectPhase::SlotPreview { slot }
        } else {
            SelectPhase::Browsing { cursor: slot }
        };
        match menu_cursor_nav(&mut cell, 2, true, buttons) {
            CursorNav::Cancel => {
                self.phase = back;
                events.push(SelectEvent::ConfirmCancelled { slot, kind });
            }
            CursorNav::Moved => {
                let new_cursor = (cell & CURSOR_INDEX_MASK) as u8;
                self.phase = match kind {
                    ConfirmKind::Overwrite => SelectPhase::ConfirmOverwrite {
                        slot,
                        cursor: new_cursor,
                    },
                    ConfirmKind::Delete => SelectPhase::ConfirmDelete {
                        slot,
                        cursor: new_cursor,
                    },
                };
                events.push(SelectEvent::CursorMoved { slot });
            }
            CursorNav::Confirm => {
                if cursor == 0 {
                    // Yes
                    if self.card_slots_mode && kind == ConfirmKind::Overwrite {
                        // A card op: the write / read beat and the result
                        // line run before the outcome lands.
                        self.phase = SelectPhase::Committing {
                            slot,
                            frames_remaining: self.commit_work_frames()
                                + commit_result_frames(self.mode),
                            // A Load's block was read and parsed for the
                            // grid already; only a Save has bytes to move.
                            report: match self.mode {
                                SaveSelectMode::Load => CommitReport::Ok,
                                SaveSelectMode::Save => CommitReport::Pending,
                            },
                        };
                        events.push(SelectEvent::Confirmed { slot, kind });
                        return;
                    }
                    let outcome = match kind {
                        ConfirmKind::Overwrite => SelectOutcome::Saved(slot),
                        ConfirmKind::Delete => SelectOutcome::Deleted(slot),
                    };
                    self.phase = SelectPhase::Done(outcome);
                    events.push(SelectEvent::Confirmed { slot, kind });
                } else {
                    // No → back where the prompt was opened from.
                    self.phase = back;
                    events.push(SelectEvent::ConfirmCancelled { slot, kind });
                }
            }
            CursorNav::None => {}
        }
    }

    /// One frame of [`SelectPhase::Committing`]: count the beat down, let a
    /// face button cut the result line short, and land the outcome the
    /// session's mode names.
    pub(super) fn tick_committing(
        &mut self,
        slot: u8,
        frames_remaining: u16,
        report: CommitReport,
        input: SelectInput,
        events: &mut Vec<SelectEvent>,
    ) {
        // The write beat's last frame waits for the host's answer.
        let result_frames = commit_result_frames(self.mode);
        if report == CommitReport::Pending && frames_remaining <= result_frames + 1 {
            return;
        }
        let in_result = frames_remaining <= result_frames;
        let press = input.cross || input.circle || input.triangle;
        let skip = in_result && press;
        // A successful card op's press ends the hold, not the line: retail's
        // `LaunchFade` (sub-mode `0x16`, which a Save's "Save successful."
        // runs too: the write arm's tail routes a clean write there) adds
        // `0x5A` to the hold (`0x801DF8F0..0x801DF910`), so the ramp starts
        // on the press's frame and runs its whole length.
        if report == CommitReport::Ok && in_result {
            let rest = if press && frames_remaining > LOAD_LAUNCH_RAMP_FRAMES {
                LOAD_LAUNCH_RAMP_FRAMES - 1
            } else {
                frames_remaining.saturating_sub(1)
            };
            // The ramp's eighteenth frame (`0x1200`) is the landing's.
            if frames_remaining <= 1 {
                self.phase = SelectPhase::Done(match self.mode {
                    SaveSelectMode::Load => {
                        events.push(SelectEvent::LoadConfirmed { slot });
                        SelectOutcome::Loaded(slot)
                    }
                    SaveSelectMode::Save => SelectOutcome::Saved(slot),
                });
            } else {
                self.phase = SelectPhase::Committing {
                    slot,
                    frames_remaining: rest,
                    report,
                };
            }
            return;
        }
        // The damaged-data box has no timer: retail's 0x13 arm leaves only on
        // a face button (`0x801DF560..0x801DF570`).
        if report == CommitReport::Damaged && in_result && !skip {
            self.phase = SelectPhase::Committing {
                slot,
                frames_remaining: frames_remaining.saturating_sub(1).max(1),
                report,
            };
            return;
        }
        if frames_remaining == 0 || skip {
            if matches!(report, CommitReport::Failed | CommitReport::Damaged) {
                // Retail's failure line has been read; the player picks again.
                self.phase = SelectPhase::SlotPreview { slot };
                events.push(SelectEvent::CommitFailed { slot });
                return;
            }
            let outcome = match self.mode {
                SaveSelectMode::Load => {
                    events.push(SelectEvent::LoadConfirmed { slot });
                    SelectOutcome::Loaded(slot)
                }
                SaveSelectMode::Save => SelectOutcome::Saved(slot),
            };
            self.phase = SelectPhase::Done(outcome);
            return;
        }
        self.phase = SelectPhase::Committing {
            slot,
            frames_remaining: frames_remaining - 1,
            report,
        };
    }

    /// Whether a Save's beat is waiting for the host to move the bytes.
    pub fn awaiting_commit_report(&self) -> bool {
        matches!(
            self.phase,
            SelectPhase::Committing {
                report: CommitReport::Pending,
                ..
            }
        )
    }

    /// The host's answer to [`Self::awaiting_commit_report`]: the write went
    /// through (`true`) or failed. No-op outside a waiting beat.
    pub fn report_commit(&mut self, ok: bool) {
        if let SelectPhase::Committing { report, .. } = &mut self.phase
            && *report == CommitReport::Pending
        {
            *report = if ok {
                CommitReport::Ok
            } else {
                CommitReport::Failed
            };
        }
    }

    /// The flow's answer to a Load whose block failed the checksum verify:
    /// the beat's result becomes retail's "Damaged data." box. No-op outside
    /// a Load's beat.
    pub fn report_load_damaged(&mut self) {
        if self.mode == SaveSelectMode::Load
            && let SelectPhase::Committing { report, .. } = &mut self.phase
        {
            *report = CommitReport::Damaged;
        }
    }

    /// The beat's report (`None` outside [`SelectPhase::Committing`]).
    pub fn commit_report(&self) -> Option<CommitReport> {
        match self.phase {
            SelectPhase::Committing { report, .. } => Some(report),
            _ => None,
        }
    }

    /// The write / read half's length: the port's short write, or the card's
    /// own time with retail's waits kept.
    pub fn commit_work_frames(&self) -> u16 {
        if self.mode == SaveSelectMode::Save && self.card_waits {
            CARD_WRITE_FRAMES
        } else {
            commit_work_frames(self.mode)
        }
    }

    /// The card is being checked or its block is on the way, and the screen
    /// takes no input: a press sounds nothing.
    pub fn card_busy(&self) -> bool {
        matches!(self.phase, SelectPhase::NowChecking { .. })
            || self.committing_work() == Some(true)
    }

    /// Frames since the beat began (`0` outside it) - the clock the write
    /// panel's slide-in runs on.
    pub fn committing_elapsed(&self) -> u16 {
        match self.phase {
            SelectPhase::Committing {
                frames_remaining, ..
            } => (self.commit_work_frames() + commit_result_frames(self.mode))
                .saturating_sub(frames_remaining),
            _ => 0,
        }
    }

    /// The write / read half of [`SelectPhase::Committing`] is up (as
    /// opposed to the result line).
    pub fn committing_work(&self) -> Option<bool> {
        match self.phase {
            SelectPhase::Committing {
                frames_remaining, ..
            } => Some(frames_remaining > commit_result_frames(self.mode)),
            _ => None,
        }
    }

    /// The launch ramp word of a successful Load's result line
    /// ([`load_launch_ramp`]); `None` outside it. The title's Continue turns
    /// it into the live audio level ([`launch_fade_music_level`]).
    pub fn load_launch_ramp(&self) -> Option<i32> {
        match self.phase {
            SelectPhase::Committing {
                frames_remaining,
                report: CommitReport::Ok,
                ..
            } if self.mode == SaveSelectMode::Load
                && frames_remaining <= commit_result_frames(self.mode) =>
            {
                Some(load_launch_ramp(frames_remaining))
            }
            _ => None,
        }
    }

    /// The launch ramp `0x801EF154` as the top of this pass reads it, for a
    /// clean Save's or Load's result line: the fade's quad is pushed there
    /// (`0x801DD774..0x801DD7B8`), ahead of the arm that steps the word, so
    /// the first ramp frame still shows the line undimmed.
    pub fn result_fade_t(&self) -> u16 {
        match self.phase {
            SelectPhase::Committing {
                frames_remaining,
                report: CommitReport::Ok,
                ..
            } if frames_remaining <= commit_result_frames(self.mode) => {
                (load_launch_ramp(frames_remaining) - 0x100).max(0) as u16
            }
            _ => 0,
        }
    }

    /// Interpolate between `(start, target)` using `slide_anim_t()` as
    /// the 12-bit fixed-point t. Mirrors retail's
    /// `pos = start + (target - start) * t / 4096` math from
    /// `FUN_801E1C1C`. At t=0 returns `start`; at t=4096 returns
    /// `target`. Render code uses this to slide UI elements into
    /// place.
    pub fn interpolate(&self, start: (i32, i32), target: (i32, i32)) -> (i32, i32) {
        interpolate_anim(start, target, self.slide_anim_t)
    }

    pub(super) fn step(&self, from: u8, dir: i8) -> u8 {
        let n = self.slots.len() as i16;
        if n == 0 {
            return from;
        }
        let mut cur = from as i16;
        cur = (cur + dir as i16).rem_euclid(n);
        cur as u8
    }
}
