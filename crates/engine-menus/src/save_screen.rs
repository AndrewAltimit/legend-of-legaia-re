//! The save screen's **host half**, as one kernel.
//!
//! [`save_select`](crate::save_select) models the session: which phase the
//! screen is in, which pill the cursor sits on, when the "Now checking" beat
//! starts and ends. Everything *around* that session used to live in each
//! host - the 5x3 block-grid cursor, the card read the grid draws from, the
//! rule that a Load may not confirm an empty block, and the mapping from a
//! finished session's outcome back to "which port, which block". Two hosts
//! carrying that separately is exactly the divergence
//! `scripts/ci/check-ui-host-drift.py` exists to catch: same builder, same
//! session, two different models feeding them.
//!
//! So it lives here, once. A host owns a [`SaveScreenFlow`], answers the
//! block read it asks for, and asks it what to commit.
//!
//! ## Two racks, one flow
//!
//! [`SaveRack`](crate::save_select::SaveRack) is what the pill row
//! addresses, and it is the single thing that decides whether the session
//! runs retail's two-stage card flow:
//!
//! * [`SaveRack::CardPorts`](crate::save_select::SaveRack::CardPorts) - the
//!   pills are the console's memory-card **ports**, and the 5x3 grid is the
//!   chosen port's fifteen blocks. This is retail.
//! * [`SaveRack::Blocks`](crate::save_select::SaveRack::Blocks) - the pill
//!   row *is* the block list. The flat model, kept for headless drivers that
//!   drive a session directly.
//!
//! No host sets the card-slots flag any more; it constructs a rack and the
//! kernel derives the flag from it
//! ([`SaveSelectSession::for_rack`](crate::save_select::SaveSelectSession::for_rack)).
//!
//! ## What a host still owns
//!
//! The **bytes**. This module never reads a card image or a save file: it
//! asks (via [`SaveScreenFlow::pending_read`]) for the fifteen
//! [`SlotSnapshot`]s behind a port and takes whatever the host hands back
//! ([`SaveScreenFlow::install_blocks`]). That is what lets the browser back
//! its ports with imported `.mcr` images while the native shell backs port 1
//! with its own save directory, without the screen behaving differently.
//!
//! Cell-to-block addressing is likewise the backend's: [`SaveCommit`] names
//! the **grid cell**, because a PSX card's cell `i` is block `i + 1` (block 0
//! is the directory) while a plain save directory's cell `i` is slot `i`.
//!
//! REF: FUN_801E08D8 (the info-panel renderer the grid feeds)
//! REF: FUN_801E1208 (per-card block enumeration - the read a host answers)

use crate::save_select::{
    CardIoMachine, CardStatus, CommitReport, SaveSelectMode, SaveSelectSession, SelectOutcome,
    SelectPhase, SlotSnapshot, card_frame_tick,
};
use crate::save_subscreen::{
    FADE_OPAQUE, SaveEntryContext, SaveScreenMachine, SaveSubScreen, SubScreenEffect,
    SubScreenInput,
};
use legaia_engine_system::input::PadButton;

/// Columns in retail's slot-preview grid.
///
/// Mirrors `legaia-engine-ui`'s pinned `SLOT_GRID_COLS`; the cursor must walk
/// the cells the sprites are drawn at. `engine-ui` does not depend on
/// `engine-core`, so the value exists on both sides of that edge.
pub const SLOT_GRID_COLS: u8 = 5;

/// Rows in retail's slot-preview grid. Mirrors `legaia-engine-ui`'s
/// `SLOT_GRID_ROWS`; see [`SLOT_GRID_COLS`].
pub const SLOT_GRID_ROWS: u8 = 3;

/// Cells in retail's slot-preview grid - one per save block on a card
/// (`CARD_TOTAL_BLOCKS`).
pub const SLOT_GRID_CELLS: u8 = SLOT_GRID_COLS * SLOT_GRID_ROWS;

/// Which direction a finished save screen commits in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveCommitKind {
    /// Replace the running world with the block's contents.
    Load,
    /// Write the running world into the block.
    Save,
}

/// Where a finished save screen commits, in rack coordinates.
///
/// `cell` is the **grid cell**, not a block number - the backend that owns
/// the bytes decides what cell `i` addresses (card block `i + 1`, disk slot
/// `i`, ...). In the flat [`SaveRack::Blocks`](crate::save_select::SaveRack)
/// model `port` and `cell` are the same slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaveCommit {
    /// The card port the player picked off the pill row.
    pub port: u8,
    /// The cell they picked out of that port's 5x3 preview grid.
    pub cell: u8,
    pub kind: SaveCommitKind,
}

/// A host's save-screen state: the grid cursor and the card read behind it.
///
/// One per host. Construct it once, drive it around each
/// [`SaveSelectSession::tick`]:
///
/// ```text
/// if let Some(port) = flow.pending_read(&session) {
///     flow.install_blocks(port, backend.blocks_for(port));   // host's bytes
/// }
/// let edge = flow.before_tick(&session, edge);               // cursor + gate
/// session.tick(SelectInput::from_pad_edge(edge));
/// if session.is_done() {
///     if let Some(commit) = flow.commit(&session) { backend.apply(commit) }
/// }
/// ```
#[derive(Debug, Default, Clone)]
pub struct SaveScreenFlow {
    /// Cursor over the previewed port's 5x3 block grid. Only meaningful
    /// while the session is past the pill row in card-ports mode.
    grid_cursor: u8,
    /// The save number of the last confirmed Load or Save, the cell the block
    /// cursor opens on. Retail's word is `_DAT_8007B7CC` in the executable's
    /// own data, so it outlasts the card screen, the menu and the scene:
    /// written on the "Yes" (`0x801DED2C`), read into the list position by
    /// the init arm (`0x801DD910`) and every pill-row frame (`0x801DDF78`).
    save_number: u8,
    /// The cell this frame's grid draws: retail hands the drawers the block
    /// cursor (`0x801DFD94`) ahead of the d-pad's step, so a
    /// move shows on the next frame.
    drawn_cursor: u8,
    /// `(port, blocks)` - the result of the card read, held for as long as
    /// its grid is up.
    ///
    /// This is what the "Now checking" beat is *for*: lifting fifteen SC
    /// blocks through `SaveFile::from_retail_sc_block` copies the better
    /// part of a card, so it happens once per read rather than once per
    /// frame in the draw path.
    blocks: Option<(u8, Vec<SlotSnapshot>)>,
    /// Retail's two-op card I/O driver, running behind the read above.
    ///
    /// The **card is the host's block backend**: the native shell's save
    /// directory, the browser's imported `.mcr`. So the machine's poll status
    /// is what the backend answered - blocks installed for a mounted port on
    /// screen is `Ready` (empty or not), a port with nothing in it is
    /// `NoCard`, and a read the host has not answered yet is `Pending`. That is the same substitution
    /// the rest of this module makes (the flow asks for snapshots and never
    /// touches a device), applied to the beat instead of to the bytes.
    io: CardIoMachine,
    /// `DAT_801EF17C` - the backstop counter the arm states reset.
    io_poll: u16,
    /// The title overlay's pre-roll `0x801EF120` as the pills read it, when
    /// a screen ramps it ([`Self::set_pill_preroll`]); `None` reads full.
    pill_preroll: Option<i32>,
    /// The pill pre-roll is the pause path's ([`Self::menu_overlay_loaded`]):
    /// every card frame stores it full, as sub-mode `0x14` does.
    pause_preroll: bool,
    /// The last result [`card_frame_tick`] published (`0` = still running).
    io_result: i32,
    /// `_DAT_801F0224` - the directory-rebuild request the commit beat
    /// consumes.
    io_rebuild: bool,
    /// Retail's outer save-UI dispatcher, running around the session.
    ///
    /// [`SaveSelectSession`] is the screen's *content* model; this is its
    /// control flow - the fade-in that gates input, the sub-screen id, and
    /// the card driver's own step machine. The two are joined at the card
    /// op: the driver's `script_busy` / `card_done` waits are answered by
    /// [`Self::io`]'s published result, so the graph moves because the
    /// backend answered a read, not because a frame counter expired.
    ///
    /// `None` until the first card-rack frame, which is where the session's
    /// direction is known (retail picks it at the root picker: row `5`
    /// `@Load` routes to `0x18`, row `6` `@Save` to `0x19`).
    machine: Option<SaveScreenMachine>,
    /// The effects the machine's last frame asked for.
    machine_effects: Vec<SubScreenEffect>,
    /// A commit the host could not honour, and how many frames its notice
    /// still owns the screen. See [`SaveScreenFlow::refuse`].
    refusal: Option<(SaveRefusal, u16)>,
    /// The card Save written inside the commit beat ([`Self::written_save`]).
    written: Option<SaveCommit>,
    /// The grid's blocks from before a write whose store the host has not
    /// answered yet ([`Self::save_written_pending_store`]): what the grid
    /// goes back to when the store fails.
    pre_write_blocks: Option<Option<(u8, Vec<SlotSnapshot>)>>,
    /// Ports whose card was replaced by a newer copy since the grid listed it
    /// ([`Self::note_card_replaced`]).
    replaced: [bool; 2],
    /// This frame's grid confirm was refused on its cell
    /// ([`Self::blip_edge`]).
    grid_refused: bool,
    /// This frame's press put a [`CardNotice`] away ([`Self::blip_edge`]).
    notice_dismissed: bool,
    /// The notice this frame's press put away: the frame still draws its box.
    dismissed_notice: Option<CardNotice>,
    /// This frame's press makes no sound ([`Self::blip_edge`]).
    silent_press: bool,
    /// The title's Continue is closing: the pill the hand was on, and whether
    /// the pills already stand alone ([`Self::close_pills`]).
    closing: Option<(u8, bool)>,
}

/// What a card with nothing to show for the screen's direction says over its
/// grid, until a button puts the player back on the pills.
///
/// REF: FUN_801DD35C (sub-modes `0x08`, `0x801DE4A4..0x801DE634`, and `0x0C` / `0x0D`, `0x801DE680..0x801DE794`)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardNotice {
    /// A Load off a card with no Legend of Legaia save (`0x0C`).
    NoData,
    /// A Save onto a card with neither a save of the game's nor a free block
    /// (`0x0D`).
    NoRoom,
    /// Nothing in the port, in either direction (`0x08`). No grid stands
    /// behind this one.
    NoCard,
}

impl CardNotice {
    /// The line and the `y` it is centred on (`0x801CEFB0` / `0x801CEFE0`).
    pub fn line(self) -> (&'static str, i32) {
        match self {
            Self::NoData => ("No Legend of Legaia data on this MEMORY CARD", 0x6A),
            Self::NoRoom => ("Not enough free blocks on MEMORY CARD", 0x64),
            Self::NoCard => ("No MEMORY CARD inserted", 0x6A),
        }
    }
}

/// The buttons that dismiss a [`CardNotice`] or cut a result line's hold
/// (`andi v0,v0,0xf5` on the packed edge word, `0x801DE6C8` and
/// `0x801DF8EC`): the face buttons, `L1` and `L2`.
const NOTICE_BUTTONS: u16 = 0xF000 | 0x0400 | 0x0100;

/// Why a finished save-screen commit did not happen.
///
/// Retail has no such state: its save screen only ever talks to a memory
/// card, and a card it cannot write is a card it reports through the card
/// driver's own result word. The port's two hosts each carry a *second*
/// backend - the native shell's save directory and the browser's imported
/// `.mcr` - and a commit against that backend can fail for reasons retail's
/// result word does not model. Both hosts used to answer such a failure with
/// a log line, which is not an answer to the player: the screen closed and
/// nothing had happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveRefusal {
    /// The host mounts a card image it can read but not write. Writing a
    /// block means claiming directory frames against the card's own
    /// free-block budget, which the native window has no writer for.
    CardWriteUnsupported,
    /// The write was attempted against the mounted card and failed.
    CardWriteFailed,
    /// The read was attempted against the mounted card and failed.
    CardReadFailed,
}

impl SaveRefusal {
    /// The one line the notice box carries. Short enough for the confirm
    /// messagebox's width, which is the panel both hosts reuse.
    pub fn message(self) -> &'static str {
        match self {
            Self::CardWriteUnsupported => "This MEMORY CARD cannot be written.",
            Self::CardWriteFailed => "Could not save to this MEMORY CARD.",
            Self::CardReadFailed => "Could not load from this MEMORY CARD.",
        }
    }
}

/// How long a refusal notice holds the screen, in frames (about two seconds
/// at 60 Hz). The port's own beat - there is no retail counterpart to pin it
/// against - chosen to outlast the confirm dialog's own slide.
pub const SAVE_REFUSAL_FRAMES: u16 = 120;

/// How much of the outer fade one frame burns.
///
/// Retail runs its fade on a timer of its own and the machine takes the rate
/// from its caller ([`SaveScreenMachine::tick`]), so this is the port's rate,
/// not a recovered constant: `0xF2` down past the `0x79` dispatch threshold in
/// eight frames, well inside the "Now checking" beat the screen opens with.
pub const SAVE_SCREEN_FADE_DELTA: u8 = 0x10;

impl SaveScreenFlow {
    pub fn new() -> Self {
        Self::default()
    }

    /// Seat the pre-roll `0x801EF120` the pills fade in on. The title's
    /// Continue screen zeroes it at the menu's confirm (`0x801DDC6C`) and
    /// ramps it to `0x1000` as the Load window opens; a screen that never
    /// seats it draws the pills full, as the pause menu's rows do.
    pub fn set_pill_preroll(&mut self, preroll: i32) {
        self.pill_preroll = Some(preroll);
    }

    /// The pause menu just loaded its overlay: the pre-roll `0x801EF120`
    /// holds the image's zero until a Save or Load row's first card frame.
    ///
    /// The pause rows call `FUN_801DD35C` with `a1 = 1` / `2`, whose init
    /// arm seats sub-mode `0x14` and jumps to the epilogue
    /// (`0x801DDA34..0x801DDA88`). That frame already passes the panel
    /// gates (`0x801DFCD4..0x801DFD7C`), so the pills draw on the zero:
    /// black, and no hand. From the next frame the `0x14` arm stores
    /// `0x1000` (`0x801DDF54`), which no other pause-path store undoes, so a
    /// second Save or Load in the same menu opens full.
    /// [`Self::before_tick`] is the `0x14` store.
    ///
    /// PORT: FUN_801DD35C (pause entry: init frame on the overlay's pre-roll, `0x801DDA34..0x801DDA88`; the `0x14` arm's store `0x801DDF54`)
    pub fn menu_overlay_loaded(&mut self) {
        self.pill_preroll = Some(0);
        self.pause_preroll = true;
    }

    /// The save number the block cursor opens on: the last one a Load or a
    /// Save was confirmed on.
    pub fn save_number(&self) -> u8 {
        self.save_number
    }

    /// Open the block cursor on `cell`: a host whose card screens each have
    /// their own flow hands the number from one to the next.
    pub fn seat_save_number(&mut self, cell: u8) {
        self.save_number = cell.min(SLOT_GRID_CELLS - 1);
        self.grid_cursor = self.save_number;
        self.drawn_cursor = self.save_number;
    }

    /// Cursor over the previewed port's 5x3 block grid (cell index, not a
    /// block number).
    pub fn grid_cursor(&self) -> u8 {
        self.grid_cursor
    }

    /// The previewed port's blocks, or empty when nothing has been read.
    pub fn blocks(&self) -> &[SlotSnapshot] {
        self.blocks
            .as_ref()
            .map(|(_, b)| b.as_slice())
            .unwrap_or(&[])
    }

    /// The port the cached read came from, if there is one.
    pub fn read_port(&self) -> Option<u8> {
        self.blocks.as_ref().map(|(p, _)| *p)
    }

    /// The focused block, when it holds something loadable.
    pub fn focused_block(&self) -> Option<&SlotSnapshot> {
        self.blocks()
            .get(self.grid_cursor as usize)
            .filter(|b| b.present)
    }

    /// What the 5x3 preview grid draws, as `(cells, focused)`.
    ///
    /// In the two-stage rack that is the picked **port's** blocks and the
    /// grid cursor - a different list from the pill row, which is the trap
    /// this exists to close: drawing `session.slots()` there captions the
    /// grid with the card rather than with the saves on it. A flat rack has
    /// only the one list, so it previews itself.
    ///
    /// The blocks are empty until the host has answered
    /// [`Self::pending_read`] for the port on screen; a half-read card draws
    /// an empty grid rather than the previous card's.
    pub fn preview<'a>(&'a self, session: &'a SaveSelectSession) -> (&'a [SlotSnapshot], u8) {
        if !session.card_slots_mode() {
            return (session.slots(), session.current_slot());
        }
        if self.read_port() == Some(session.current_slot()) {
            (self.blocks(), self.grid_cursor)
        } else {
            (&[], 0)
        }
    }

    /// Forget what was read off `port`, if anything: its card changed.
    pub fn forget_blocks(&mut self, port: u8) {
        if self.read_port() == Some(port) {
            self.blocks = None;
        }
        self.io = CardIoMachine::new();
        self.io_poll = 0;
        self.io_result = 0;
    }

    /// The player backed out of the title's Continue with the hand on pill
    /// `slot`: this frame still draws the pill row, and from the first
    /// [`Self::run_pills_back`] the two pills draw alone.
    pub fn close_pills(&mut self, slot: u8) {
        self.closing = Some((slot, false));
    }

    /// A frame of the pills' run back off the title
    /// ([`Self::close_pills`]).
    pub fn run_pills_back(&mut self, preroll: i32) {
        self.set_pill_preroll(preroll);
        if let Some((_, alone)) = self.closing.as_mut() {
            *alone = true;
        }
    }

    /// Forget the cached read and park the cursor on the last save number
    /// used. Called on the way into a
    /// fresh screen so a second visit does not draw the previous card.
    pub fn reset(&mut self) {
        self.closing = None;
        self.grid_cursor = self.save_number;
        self.drawn_cursor = self.save_number;
        self.blocks = None;
        self.io = CardIoMachine::new();
        self.io_poll = 0;
        self.io_result = 0;
        self.io_rebuild = false;
        self.machine = None;
        self.machine_effects.clear();
    }

    /// The retail sub-screen id the flow is on, or `None` before the first
    /// card-rack frame.
    ///
    /// This is the id a host keys retail-exact chrome off: the card driver
    /// (`0x18` / `0x19`) while the op runs, then the slot selector (`0x01`)
    /// once it published.
    pub fn retail_subscreen(&self) -> Option<SaveSubScreen> {
        self.machine.as_ref().map(|m| m.screen())
    }

    /// The outer dispatcher's fade level (`0xF2` opaque, `0` clear).
    pub fn retail_fade(&self) -> u8 {
        self.machine.as_ref().map_or(FADE_OPAQUE, |m| m.fade())
    }

    /// What the last frame of the outer dispatcher asked the host for.
    pub fn subscreen_effects(&self) -> &[SubScreenEffect] {
        &self.machine_effects
    }

    /// The card I/O driver's last published result: `1` once the two-op cycle
    /// completed, `-1` no card, `-2` a stray completion, `-3` abort/timeout,
    /// `0` while it is still running.
    pub fn card_io_result(&self) -> i32 {
        self.io_result
    }

    /// Whether the driver spent its retry budget without the backend ever
    /// answering with readable blocks - retail's "no card" verdict.
    pub fn card_absent(&self) -> bool {
        self.io_result == -1
    }

    /// Record that the host could not honour the commit it was handed, so
    /// the screen can say so instead of closing silently.
    ///
    /// Both hosts call this from their own commit appliers; the notice it
    /// raises is drawn by one shared builder pair
    /// (`legaia_engine_ui::save_refusal_panel_draws_for` /
    /// `save_refusal_text_draws_for`), so neither host can answer a refused
    /// write with a log line the player never sees.
    pub fn refuse(&mut self, reason: SaveRefusal) {
        self.refusal = Some((reason, SAVE_REFUSAL_FRAMES));
    }

    /// The refusal notice currently owning the screen, if any.
    pub fn refusal(&self) -> Option<SaveRefusal> {
        self.refusal.map(|(r, _)| r)
    }

    /// Age the notice by one frame, and clear it when its time is up or the
    /// player acknowledges it with a face button.
    ///
    /// Returns `true` while the notice is up, which is the caller's cue to
    /// swallow the edge: a Cross that dismisses the box must not also drive
    /// whatever sits behind it.
    pub fn tick_refusal(&mut self, edge: u16) -> bool {
        let Some((_, frames)) = self.refusal.as_mut() else {
            return false;
        };
        // Cross / Circle / Start dismiss it early.
        let acked = edge & 0x6008 != 0;
        *frames = frames.saturating_sub(1);
        if acked || *frames == 0 {
            self.refusal = None;
        }
        true
    }

    /// Drop any refusal notice outright (the screen is leaving).
    pub fn clear_refusal(&mut self) {
        self.refusal = None;
    }

    /// This frame's poll status for the card behind `port`, derived from what
    /// the host has answered [`Self::pending_read`] with and whether the
    /// rack has a card in that port (`mounted`, the pill's `present`).
    ///
    /// A mounted card is `Ready` once its blocks are in, **whether or not any
    /// block holds a save**: a formatted card with nothing on it answers the
    /// directory read like any other, and it is the card a first save is
    /// written into. Keying `Ready` on "some block is present" instead made a
    /// blank card read as no card, so the write confirm was refused forever
    /// and no host could make the first save on a fresh card or an empty save
    /// directory. Only a port with nothing in it reads `NoCard`.
    fn card_status(&self, port: u8, mounted: bool) -> CardStatus {
        match self.blocks.as_ref() {
            Some((p, _)) if *p == port && mounted => CardStatus::Ready,
            // The host answered for an empty port: no card, which is what
            // spends the retry budget.
            Some((p, _)) if *p == port => CardStatus::NoCard,
            _ => CardStatus::Pending,
        }
    }

    /// The port whose blocks the host must lift this frame, or `None` when
    /// the cache is current (or no read is in progress).
    ///
    /// Rebuilds only when the cache is missing or holds a *different* port,
    /// so the grid's draw path never re-parses a card.
    pub fn pending_read(&self, session: &SaveSelectSession) -> Option<u8> {
        if !session.card_slots_mode() {
            return None;
        }
        if !matches!(
            session.phase(),
            SelectPhase::NowChecking { .. }
                | SelectPhase::SlotPreview { .. }
                | SelectPhase::ConfirmOverwrite { .. }
                | SelectPhase::ConfirmDelete { .. }
                | SelectPhase::Committing { .. }
        ) {
            return None;
        }
        let port = session.current_slot();
        (self.read_port() != Some(port)).then_some(port)
    }

    /// Install the blocks the host lifted for `port`.
    pub fn install_blocks(&mut self, port: u8, blocks: Vec<SlotSnapshot>) {
        if let Some(r) = self.replaced.get_mut(usize::from(port)) {
            *r = false;
        }
        self.blocks = Some((port, blocks));
    }

    /// Step the grid cursor for this frame's pad edge and return the edge the
    /// session should see. Call **before** [`SaveSelectSession::tick`], so a
    /// confirm on the same edge commits the cell the player is looking at.
    ///
    /// Two things happen here, both of which the session cannot do itself:
    ///
    /// * the 5x3 cursor walks (the session's `SlotPreview` ignores
    ///   directions - the grid is not its model), and
    /// * a Load confirm on an **empty** cell is suppressed. The session only
    ///   knows the phase, so a Cross on an empty cell would report `Loaded`
    ///   and leave the host to fail parsing a block that holds no save,
    ///   closing the screen with nothing to show for it. Retail simply
    ///   refuses. Saving into an empty block is legitimate - that is how a
    ///   new save is made - so this gates Load only.
    ///
    /// A flat-rack session gets its edge back untouched: there is no second
    /// stage to walk.
    pub fn before_tick(&mut self, session: &mut SaveSelectSession, edge: u16) -> u16 {
        self.grid_refused = false;
        self.notice_dismissed = false;
        self.dismissed_notice = None;
        self.silent_press = false;
        self.drawn_cursor = self.grid_cursor;
        // Sub-mode `0x14`'s store of the pre-roll (`0x801DDF54`), from the
        // screen's second frame on: its first frame drew before any tick.
        if self.pause_preroll {
            self.pill_preroll = Some(0x1000);
        }
        if !session.card_slots_mode() {
            return edge;
        }
        // The card I/O beat, once per frame for as long as a card screen is
        // up. Retail's ticker runs `FUN_801E3294` every frame while its gate
        // word allows and latches the first non-zero result; the commit phase
        // it also watches is the one the *save* direction raises, which the
        // port performs in one call, so the rebuild arm never fires here.
        let port = session.current_slot();
        let mounted = session
            .slots()
            .get(usize::from(port))
            .is_some_and(|pill| pill.present);
        let status = self.card_status(port, mounted);
        let (result, _effect, rebuilt) = card_frame_tick(
            &mut self.io,
            status,
            &mut self.io_poll,
            true,
            0,
            &mut self.io_rebuild,
            &[],
        );
        debug_assert!(rebuilt.is_none(), "no commit phase is raised here");
        if result != 0 {
            self.io_result = result;
        }
        // The outer dispatcher, around the same beat. Retail enters the card
        // direction from the root picker's rows rather than from an entry
        // context, so the flow opens the context a field save point uses and
        // routes to the driver the session's direction names.
        let machine = self.machine.get_or_insert_with(|| {
            let mut m = SaveScreenMachine::new(SaveEntryContext::ScriptSave);
            if session.mode() == SaveSelectMode::Load {
                m.goto(SaveSubScreen::CardLoad);
            }
            m
        });
        let sub_input = SubScreenInput {
            // The display script is "busy" until the card op published: that
            // is what the driver's step-1 wait is waiting for here.
            script_busy: self.io_result == 0,
            any_button_held: edge != 0,
            nav: if edge & PadButton::Cross.mask() != 0 {
                1
            } else if edge & PadButton::Circle.mask() != 0 {
                2
            } else {
                0
            },
            cursor: u16::from(self.grid_cursor),
            card_done: self.io_result > 0,
            ..Default::default()
        };
        self.machine_effects = machine.tick(sub_input, SAVE_SCREEN_FADE_DELTA);
        // The fade's input threshold is applied to **one** edge, not to the
        // whole frame, and the split is a boundary mismatch rather than a
        // fidelity choice. Retail suppresses the pad while its outer fade is
        // above `FADE_INPUT_THRESHOLD`; by the time a player is choosing a
        // card port that fade is long finished, because the save UI faded in
        // when the menu row opened it. The port's session starts *at* the pill
        // row and the flow is constructed with it, so a blanket gate here
        // swallows the port confirm instead of the press that opened the
        // screen. The slot-select -> write edge is the one the port and retail
        // do agree on: the grid comes up after the machine has entered its own
        // card sub-screen, so its fade is in frame there, and that is where
        // [`fade_gates_write`] applies it below. Hosts that want the rest of
        // the gate read [`Self::retail_fade`] and
        // `SaveScreenMachine::input_active` for themselves.
        let input_active = self
            .machine
            .as_ref()
            .is_some_and(SaveScreenMachine::input_active);
        if session.backing_out() {
            // Sub-mode `0x14` steps two timers and reads no pad.
            self.grid_cursor = self.save_number;
            self.drawn_cursor = self.save_number;
            return 0;
        }
        if !session.pills_read_pad() || session.confirm_sliding() {
            return 0;
        }
        if session.leaving() {
            // The result line's arm with no line: a button cuts the hold,
            // and only a line's press sounds (`0x801DF904..0x801DF91C`), so
            // the edge is kept from [`Self::blip_edge`].
            self.silent_press = true;
            return if edge & NOTICE_BUTTONS != 0 {
                PadButton::Cross.mask()
            } else {
                0
            };
        }
        if let Some(notice) = self.card_notice(session) {
            // The grid is not walked under a notice, and any of its buttons
            // leaves for the pills (sub-mode `0x14`).
            self.notice_dismissed = edge & NOTICE_BUTTONS != 0;
            return if self.notice_dismissed {
                self.dismissed_notice = Some(notice);
                PadButton::Circle.mask()
            } else {
                0
            };
        }
        match session.phase() {
            SelectPhase::SlotPreview { .. } => {
                self.grid_cursor = step_grid_cursor(self.grid_cursor, edge);
            }
            // The grid is not up yet: park the cursor on the last save
            // number used (`0x801DDF78..0x801DDFC0`), and (on the pill
            // row) drop the previous read - the player may be about to pick
            // the other port.
            SelectPhase::Browsing { .. } => {
                self.grid_cursor = self.save_number;
                self.drawn_cursor = self.save_number;
                self.blocks = None;
            }
            SelectPhase::NowChecking { .. } => {
                self.grid_cursor = self.save_number;
                self.drawn_cursor = self.save_number;
                // The card under check, once lifted, sets the block scan's
                // length: retail's scan walks the card's Legaia saves.
                if !mounted {
                    session.set_card_missing();
                } else if let Some((p, blocks)) = self.blocks.as_ref()
                    && *p == port
                {
                    let saves: Vec<bool> = blocks.iter().map(|b| b.present).collect();
                    session.set_card_scan(crate::save_select::card_walk_frames(&saves));
                }
            }
            _ => {}
        }
        // The commit beat: the write panel takes no input; on the result
        // line a button cuts the hold short, and retail sounds the
        // confirm cue `0x20` for it (`sh 0x20` to `0x8007B6D8` at
        // `0x801DF91C`) - so the edge is narrowed to one Cross, which the
        // shared menu-cue rule turns into exactly that cue.
        if let SelectPhase::Committing { .. } = session.phase() {
            self.save_number = self.grid_cursor;
            // The read's checksum verify (sub-mode `0x05`, `0x801DF880`):
            // a block whose stored sum disagrees routes to the damaged-data
            // box instead of "Load successful.".
            let damaged = {
                let (blocks, cell) = self.preview(session);
                blocks.get(usize::from(cell)).is_some_and(|b| b.damaged)
            };
            if session.mode() == SaveSelectMode::Load
                && session.commit_report() == Some(CommitReport::Ok)
                && damaged
            {
                session.report_load_damaged();
            }
            return if session.committing_work() == Some(false) && edge & NOTICE_BUTTONS != 0 {
                PadButton::Cross.mask()
            } else {
                0
            };
        }
        if !matches!(session.phase(), SelectPhase::SlotPreview { .. })
            || edge & PadButton::Cross.mask() == 0
        {
            return edge;
        }
        // The slot-select -> write edge, gated on the outer fade the way
        // retail gates every pad read. A confirm taken while the dispatcher is
        // still fading is the one that commits a block the player has not seen
        // drawn yet.
        if fade_gates_write(input_active) {
            return edge & !PadButton::Cross.mask();
        }
        // A confirm of either direction needs the card op to have completed:
        // retail's screens sit on the driver's result word and a write into a
        // card whose two-op cycle has not published success is the one thing
        // that corrupts a block. The grid is only up after the "Now checking"
        // beat, which is two orders of magnitude longer than the cycle, so
        // this refuses a confirm exactly when the backend never answered.
        if self.io_result <= 0 {
            return edge & !PadButton::Cross.mask();
        }
        // Retail's grid confirm (sub-mode `0x0B`, `0x801DEAB8..0x801DEB00`)
        // takes the cell's `FUN_801E3F74` mode and accepts only mode `1` (a
        // readable Legaia save) on a Load, and mode `1` or `3` (a free block)
        // on a Save. Anything else - a block another game owns, a cell the
        // card's free budget could not pay for - is refused without a prompt,
        // so a full card of foreign files takes no save.
        let accepted = match session.mode() {
            SaveSelectMode::Load => self.focused_block().is_some(),
            SaveSelectMode::Save => self
                .blocks()
                .get(self.grid_cursor as usize)
                .is_some_and(|b| b.present || b.content == crate::save_select::SlotContent::Free),
        };
        if accepted {
            edge
        } else {
            self.grid_refused = true;
            edge & !PadButton::Cross.mask()
        }
    }

    /// The notice standing over the read card's grid, if any. Retail picks it
    /// as the block scan ends with no save counted (`0x801DE934`).
    pub fn card_notice(&self, session: &SaveSelectSession) -> Option<CardNotice> {
        if !session.card_slots_mode()
            || session.backing_out()
            || !matches!(session.phase(), SelectPhase::SlotPreview { .. })
        {
            return None;
        }
        if session.card_missing() {
            return Some(CardNotice::NoCard);
        }
        if self.read_port() != Some(session.current_slot()) {
            return None;
        }
        let blocks = self.blocks();
        if blocks.iter().any(|b| b.present) {
            return None;
        }
        match session.mode() {
            SaveSelectMode::Load => Some(CardNotice::NoData),
            SaveSelectMode::Save => blocks
                .iter()
                .all(|b| b.content != crate::save_select::SlotContent::Free)
                .then_some(CardNotice::NoRoom),
        }
    }

    /// The edge the screen's blip reads, from the edge [`Self::before_tick`]
    /// handed back. Retail's grid confirm writes the confirm cue `0x20` into
    /// the ring (`0x801DEAC0..0x801DEAC8`) *before* it asks `FUN_801E3F74`
    /// for the cell's mode, so a press on a cell the screen refuses - an
    /// empty block under Load, a foreign file - still sounds `0x20` and
    /// opens nothing. The save screen has no buzz: every ring write in
    /// `FUN_801DD35C` is `0x20`, `0x21` or `0x37`. The edge comes back with
    /// its Cross restored on such a frame, and unchanged otherwise.
    ///
    /// REF: FUN_801DD35C
    pub fn blip_edge(&self, filtered: u16) -> u16 {
        if self.silent_press {
            return 0;
        }
        if self.notice_dismissed {
            // The notice's way out writes the confirm cue (`0x801DE6E0`).
            return PadButton::Cross.mask();
        }
        if self.grid_refused {
            filtered | PadButton::Cross.mask()
        } else {
            filtered
        }
    }

    /// Where a finished session commits, in rack coordinates. `None` for a
    /// cancelled screen, for a Delete (not reachable from the card flow), and
    /// while the session is still running.
    pub fn commit(&self, session: &SaveSelectSession) -> Option<SaveCommit> {
        let (port, kind) = match session.outcome()? {
            SelectOutcome::Loaded(p) => (p, SaveCommitKind::Load),
            // A card Save moved its bytes inside the commit beat
            // ([`Self::save_request`]); the outcome only reports it.
            SelectOutcome::Saved(_) if session.card_slots_mode() => return None,
            SelectOutcome::Saved(p) => (p, SaveCommitKind::Save),
            SelectOutcome::Deleted(_) | SelectOutcome::Cancelled => return None,
        };
        // Flat rack: the pill row IS the block list, so the slot the outcome
        // names is both the port and the cell.
        let cell = if session.card_slots_mode() {
            self.grid_cursor
        } else {
            port
        };
        Some(SaveCommit { port, cell, kind })
    }

    /// The write a card Save's commit beat is waiting on, in rack
    /// coordinates - `Some` on every frame until the host answers through
    /// [`Self::finish_save_request`]. Retail writes while "Saving to MEMORY
    /// CARD" is up and only then shows the result, so the host moves the
    /// bytes here, not on the outcome. The panel has to be home first: until
    /// then the grid and the question still show, fading, under it, and a
    /// grid re-read off the written card would change both on screen.
    pub fn save_request(&self, session: &SaveSelectSession) -> Option<SaveCommit> {
        let landed = crate::save_select::commit_slide_t(session.committing_elapsed()) >= 0x1000;
        (session.card_slots_mode() && session.awaiting_commit_report() && landed).then(|| {
            SaveCommit {
                port: session.current_slot(),
                cell: self.grid_cursor,
                kind: SaveCommitKind::Save,
            }
        })
    }

    /// The host took up a newer copy of `port`'s card, written by another
    /// window, tab or program, so the grid on screen may be out of date.
    pub fn note_card_replaced(&mut self, port: u8) {
        if let Some(r) = self.replaced.get_mut(usize::from(port)) {
            *r = true;
        }
    }

    /// Whether the cell `request` writes still holds what the grid showed the
    /// player, checked against the card as it stands `now` (the host's own
    /// block read). Only a card [`Self::note_card_replaced`] names is checked:
    /// this host's own write whose store failed also differs from the grid,
    /// and a retry over it is the player's. A cell with no save in it now is
    /// always writable: nothing there is lost.
    ///
    /// `false` when the cell holds a save the grid did not list. The host then
    /// writes nothing and answers the request with a failure; the listing is
    /// dropped, so the grid the failure returns to shows that save.
    pub fn picked_cell_is_as_listed(&mut self, request: SaveCommit, now: &[SlotSnapshot]) -> bool {
        if !self
            .replaced
            .get(usize::from(request.port))
            .is_some_and(|r| *r)
        {
            return true;
        }
        let cell = usize::from(request.cell);
        let Some(held) = now.get(cell).filter(|b| b.present) else {
            return true;
        };
        let listed = match &self.blocks {
            Some((port, blocks)) if *port == request.port => blocks.get(cell),
            // No grid was up (the flat rack): nothing to compare with.
            _ => return true,
        };
        if listed == Some(held) {
            return true;
        }
        self.blocks = None;
        false
    }

    /// Answer [`Self::save_request`]: report the write's result to the beat
    /// (the result line reads "Save successful." or "Unable to save.") and,
    /// on success, drop the port's block cache so the grid re-reads the card
    /// and shows the new save in its cell - retail rebuilds its directory
    /// after a write (`FUN_801E1114`'s rebuild arm).
    pub fn finish_save_request(&mut self, session: &mut SaveSelectSession, ok: bool) {
        let req = self.save_request(session);
        session.report_commit(ok);
        match (self.pre_write_blocks.take(), ok) {
            // The grid re-read the card when the bytes went down; keep it.
            (Some(_), true) => {}
            // The store failed after the write: the grid shows the card as
            // it stood, as a host whose one write failed never re-reads it.
            (Some(before), false) => {
                self.blocks = before;
                self.written = None;
            }
            (None, true) => {
                self.blocks = None;
                self.written = req;
            }
            (None, false) => {}
        }
    }

    /// The bytes of [`Self::save_request`] are down in the host's card, and
    /// the host still has to store that card before it can answer
    /// [`Self::finish_save_request`] (the browser page stores the card image
    /// itself, a few frames later). The grid re-reads the card now, as it
    /// does on the frame after a write that is stored at once, so the new
    /// save shows in its cell under "Saving to MEMORY CARD" on both hosts;
    /// the result line still waits for the store's answer. A failed store
    /// then puts the grid back as it was.
    pub fn save_written_pending_store(&mut self, session: &SaveSelectSession) {
        if self.pre_write_blocks.is_some() {
            return;
        }
        let req = self.save_request(session);
        self.pre_write_blocks = Some(self.blocks.take());
        self.written = req;
    }

    /// The card Save this screen wrote through [`Self::save_request`], if
    /// any - what [`Self::commit`] no longer reports for a card Save.
    pub fn written_save(&self) -> Option<SaveCommit> {
        self.written
    }
}

/// The two lines of [`SelectPhase::Committing`]'s messagebox: the write /
/// read beat while `working`, the result line after it. Retail's strings,
/// out of PROT 0899's pool - "Saving to MEMORY CARD" / "Now Loading" over
/// "Do not remove MEMORY CARD" (`0x801E2B50..0x801E2BA8`, op flag
/// `0x801F0200`) and "Save successful." / "Load successful."
/// (`0x801DF920..0x801DF9B0`).
/// A failed op reads retail's own failure lines out of the same pool,
/// "Unable to save." (`0x801CF1E0`) and "Unable to load data." The write
/// panel's two-space lead is retail's (`0x801CF54C` is copied ahead of the
/// message before it is centred at `x + 0x1A`).
pub fn commit_banner(
    mode: SaveSelectMode,
    working: bool,
    report: CommitReport,
) -> (&'static str, &'static str, &'static str) {
    let failed = report == CommitReport::Failed;
    if !working && report == CommitReport::Damaged {
        // Sub-mode `0x13`'s checksum arm (`0x801DF4EC..0x801DF548`).
        return (
            "Unable to load data.",
            "Damaged data.",
            "Delete at the PlayStation MEMORY CARD Screen.",
        );
    }
    let (a, b) = match (mode, working, failed) {
        (SaveSelectMode::Save, true, _) => ("  Saving to MEMORY CARD", "Do not remove MEMORY CARD"),
        (SaveSelectMode::Load, true, _) => ("  Now Loading", "Do not remove MEMORY CARD"),
        (SaveSelectMode::Save, false, false) => ("Save successful.", ""),
        (SaveSelectMode::Save, false, true) => ("Unable to save.", ""),
        (SaveSelectMode::Load, false, false) => ("Load successful.", ""),
        (SaveSelectMode::Load, false, true) => ("Unable to load data.", ""),
    };
    (a, b, "")
}

/// The commit's result line stands on this `y` (`0x801DF934`).
const SAVE_RESULT_Y: i32 = 0x60;

/// The commit beat's messagebox, as the overlay draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaveBanner {
    pub lines: (&'static str, &'static str),
    /// A third line - only the damaged-data box has one.
    pub note: &'static str,
    /// The `y` a one-line box stands on.
    pub line_y: i32,
    /// The write / read panel (`FUN_801E1C1C` mode 4) rather than the
    /// result line.
    pub work: bool,
    /// The write panel's slide timer (`0..=0x1000`, `+0x100` a frame,
    /// retail's `_DAT_801F01CC`).
    pub slide_t: u16,
    /// The timer the panel's x is drawn from: the write and read arms load it
    /// ahead of the call that steps it (`0x801DF6CC`, `0x801DF3B4`).
    pub x_t: u16,
    /// The write panel's progress timer (`0..=0x1000`, `+0x20` a frame,
    /// retail's `_DAT_801F01D0`): the fill bar under the panel.
    pub progress_t: u16,
    /// The launch ramp the result line fades out on: the word `0x801EF154`
    /// as the pass's own quad reads it, ahead of the pass's step.
    pub fade_t: u16,
}

/// Whether the outer fade suppresses the slot-select confirm this frame.
///
/// Retail's dispatcher masks the pad globals whole-frame while its fade level
/// is at or above `save_subscreen::FADE_INPUT_THRESHOLD`, so no sub-screen
/// sees a press until the screen is nearly clear. The port applies that to the
/// write confirm only - see the note in [`SaveScreenFlow::before_tick`] for
/// why the rest of the frame cannot take it - and `input_active` is the
/// machine's own reading of that same level.
// REF: FUN_801DC6B4 (the dispatcher whose pad mask this reproduces; the level
// test is `save_subscreen::SaveScreenMachine::input_active`)
fn fade_gates_write(input_active: bool) -> bool {
    !input_active
}

/// Step the 5x3 block-grid cursor for one pad edge. Columns wrap within a row
/// and rows wrap top-to-bottom, matching the retail grid's cursor.
fn step_grid_cursor(cursor: u8, edge: u16) -> u8 {
    let cell = cursor.min(SLOT_GRID_CELLS - 1);
    let (mut col, mut row) = (cell % SLOT_GRID_COLS, cell / SLOT_GRID_COLS);
    let pressed = |b: PadButton| edge & b.mask() != 0;
    if pressed(PadButton::Left) {
        col = (col + SLOT_GRID_COLS - 1) % SLOT_GRID_COLS;
    }
    if pressed(PadButton::Right) {
        col = (col + 1) % SLOT_GRID_COLS;
    }
    if pressed(PadButton::Up) {
        row = (row + SLOT_GRID_ROWS - 1) % SLOT_GRID_ROWS;
    }
    if pressed(PadButton::Down) {
        row = (row + 1) % SLOT_GRID_ROWS;
    }
    (row * SLOT_GRID_COLS + col).min(SLOT_GRID_CELLS - 1)
}

/// A card port's pill entry: `present` means "something is mounted here",
/// which is what a card-ports session gates its confirm on.
///
/// Both hosts build their pill row through this so a port's pill carries the
/// same fields whatever backs it - an imported `.mcr` in the browser, the
/// engine's save directory in the native shell.
pub fn card_port_snapshot(port: u8, mounted: Option<&str>) -> SlotSnapshot {
    match mounted {
        Some(label) => SlotSnapshot {
            slot: port,
            present: true,
            damaged: false,
            label: label.to_string(),
            ..SlotSnapshot::empty(port)
        },
        None => SlotSnapshot::empty(port),
    }
}

/// One cell of the preview grid as the overlay draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SaveOverlayCell {
    pub present: bool,
    /// The save-icon tile, on a present block: the cell's own save number,
    /// as `FUN_801E0FD0` stamps record 0 with `u = cell << 4`.
    pub icon_tile: Option<u8>,
    /// The block holds something unreadable: the "USED" frame.
    pub foreign: bool,
}

/// The preview half of a [`SaveOverlayModel`]: the picked card's grid, the
/// focused block (when it holds a save) and its caption otherwise.
#[derive(Debug, Clone)]
pub struct SaveOverlayPreview<'a> {
    /// [`SLOT_GRID_CELLS`] cells, an unread block empty.
    pub cells: Vec<SaveOverlayCell>,
    pub cell: u8,
    /// The focused block, when it holds a loadable save.
    pub info: Option<&'a SlotSnapshot>,
    /// `info`'s play time, formatted.
    pub play_time: String,
    /// What the panel says about a block with nothing loadable.
    pub caption: Option<&'static str>,
    /// The block whose face and badge the caption carries ("Able to
    /// save." only).
    pub caption_icon: Option<u8>,
    /// The focused cell draws lit, with the hand beside it. Under a
    /// [`CardNotice`] every cell draws dim and no hand points
    /// (`FUN_801E06C0`, `0x801E0798..0x801E07C4`).
    pub cell_lit: bool,
    /// The info panel's slide delta from its parked y (`0` = landed).
    pub panel_y_offset: i32,
    /// The grid's slide timer: the card-text fade `0x801EF1A0` that
    /// `FUN_801E06C0` interpolates every cell's x by (`0x1000` = landed).
    pub grid_t: u16,
}

/// Everything the save-select screen draws this frame - the one sequence both
/// play hosts compose from (`engine-ui`'s `save_select_overlay_draws`), for
/// both doors to the screen (boot Continue -> Load, and the pause menu's
/// Load / Save rows). `None` once the session is done.
#[derive(Debug, Clone)]
pub struct SaveOverlayModel<'a> {
    /// The header tab's word: the session's mode, never the door it came in
    /// by - retail's tab toggles on the same direction flag.
    pub title: &'static str,
    pub cursor: usize,
    pub single_pill: bool,
    pub pills: Vec<u8>,
    pub pill_cursor: Option<usize>,
    /// The pills' grey ([`save_pill_shade`]): `0x80` is full.
    pub pill_shade: u8,
    pub slide_t: u16,
    pub info_t: u16,
    pub now_checking: bool,
    /// The "Now checking" dialog's slide timer
    /// (`SaveSelectSession::now_checking_t`): it slides in over the check
    /// and back out once the grid opens.
    pub now_checking_t: u16,
    /// The card-operation messagebox of [`SelectPhase::Committing`]: the
    /// write / read beat, then the result line (second line empty).
    pub banner: Option<SaveBanner>,
    pub preview: Option<SaveOverlayPreview<'a>>,
    pub confirm: Option<(&'static str, u8)>,
    /// The confirm box's slide timer ([`SaveSelectSession::confirm_t`]).
    pub confirm_t: u16,
}

impl SaveScreenFlow {
    /// The save-select screen's overlay sequence for `session` - see
    /// [`SaveOverlayModel`]. Which pills, which cursor, which overlays come
    /// from [`crate::save_select::phase_layout`]; the grid previews the
    /// picked **port**'s blocks ([`Self::preview`]), never the pill row.
    pub fn overlay_model<'a>(
        &'a self,
        session: &'a SaveSelectSession,
    ) -> Option<SaveOverlayModel<'a>> {
        if !session.drawn() {
            return None;
        }
        // The title's menu drains the pre-roll with the two pills alone over
        // its card: no header tab, no hand (`0x801DFD18..0x801DFD84` skips
        // both in sub-mode `0x10`, whose own arm draws mode 2).
        let closing = self.closing;
        let phase = match closing {
            Some((cursor, _)) => SelectPhase::Browsing { cursor },
            None => session.phase(),
        };
        let current = closing.map_or_else(|| session.current_slot(), |(slot, _)| slot);
        let alone = closing.is_some_and(|(_, alone)| alone);
        let cursor = match phase {
            SelectPhase::Browsing { cursor } => cursor as usize,
            SelectPhase::NowChecking { slot, .. }
            | SelectPhase::SlotPreview { slot }
            | SelectPhase::ConfirmOverwrite { slot, .. }
            | SelectPhase::ConfirmDelete { slot, .. }
            | SelectPhase::Committing { slot, .. } => slot as usize,
            SelectPhase::Done(_) => return None,
        };
        let layout = crate::save_select::phase_layout(phase);
        let ports = session.slots().len().min(2) as u8;
        // The frame that commits a port still draws the browsing row: the
        // row's drawer branches on the slide timer, which first steps after
        // it (`0x801DFD78`, `0x801DFDE4`).
        let committing_pill = session.card_slots_mode()
            && matches!(phase, SelectPhase::NowChecking { .. })
            && session.slide_anim_t() == 0;
        let single_pill = layout.single_pill && !committing_pill;
        let pills = if single_pill {
            vec![session.current_slot()]
        } else {
            (0..ports).collect()
        };
        // The hand waits for the pills' fade to finish (`0x801E1DE0..
        // 0x801E1DE8`: the cursor draw only at a pre-roll of `0x1000`).
        let faded_in = self.pill_preroll.is_none_or(|p| p == 0x1000);
        let pill_cursor =
            ((layout.pill_cursor || committing_pill) && ports > 0 && faded_in && !alone)
                .then(|| (current as usize).min(1));
        // Under the "Now checking" dialog the grid and the empty info panel
        // come up once the card answers, and every cell the block scan has
        // not stamped yet draws the `USED` frame (record 5): the class array
        // is the scan's to fill (`FUN_801E1208`), so retail's capture at the
        // check's 235th frame shows fifteen `USED` cells.
        let checking = matches!(phase, SelectPhase::NowChecking { .. });
        let notice = self.card_notice(session);
        // An empty port has neither grid nor panel to show.
        let preview = ((layout.preview && !session.card_missing())
            || (checking && session.card_answered()))
        .then(|| {
            let (blocks, mut cell) = self.preview(session);
            if session.card_slots_mode() {
                cell = self.drawn_cursor;
            }
            // Cells the block walk has not flagged yet draw `USED`.
            let flagged = if checking {
                let saves: Vec<bool> = blocks.iter().map(|b| b.present).collect();
                session
                    .card_scan_elapsed()
                    .map_or(0, |e| crate::save_select::card_walk_stamped(&saves, e))
            } else {
                usize::MAX
            };
            let cells = (0..SLOT_GRID_CELLS as usize)
                .map(|i| {
                    if i >= flagged {
                        return SaveOverlayCell {
                            foreign: true,
                            ..Default::default()
                        };
                    }
                    blocks
                        .get(i)
                        .map(|b| SaveOverlayCell {
                            present: b.present,
                            icon_tile: b.present.then_some(i as u8),
                            foreign: !b.present
                                && b.content == crate::save_select::SlotContent::Foreign,
                        })
                        .unwrap_or_default()
                })
                .collect();
            let focused = blocks.get(cell as usize).filter(|_| !checking);
            let info = focused.filter(|b| b.present);
            // No cell is focused under a notice, so the panel stands empty.
            let mode = match (info, focused.filter(|_| notice.is_none())) {
                (None, Some(b)) => Some(crate::save_select::SlotInfoMode::for_grid_cell(cell, b)),
                _ => None,
            };
            let caption = mode.and_then(|m| m.caption(session.mode()));
            // The panel stands empty until the "Now checking" dialog is gone
            // (`FUN_801E08D8`, `0x801E0978..0x801E0988`).
            let covered = session.now_checking_t() > 0;
            let info = info.filter(|_| !covered);
            let caption = caption.filter(|_| !covered);
            // "Able to save." carries the block's face and badge; the other
            // captions are the line alone (`0x801E0EB0`).
            let caption_icon = (mode == Some(crate::save_select::SlotInfoMode::FreeBlock)
                && session.mode() == SaveSelectMode::Save)
                .then_some(cell);
            let (_, y) = crate::save_select::interpolate_anim(
                (0, crate::save_select::INFO_PANEL_OFFSCREEN_Y),
                (0, crate::save_select::INFO_PANEL_PARKED_Y),
                session.info_panel_slide_anim_t(),
            );
            SaveOverlayPreview {
                cells,
                cell,
                info,
                play_time: info.map(|b| b.play_time_string()).unwrap_or_default(),
                caption,
                caption_icon,
                cell_lit: notice.is_none(),
                panel_y_offset: y - crate::save_select::INFO_PANEL_PARKED_Y,
                grid_t: session.info_panel_slide_anim_t(),
            }
        });
        // A card's question slides on its own timer, in and out; a flat rack
        // has no slide and stands on the info panel's.
        let (confirm, confirm_t) = if session.card_slots_mode() {
            (
                (session.confirm_t() > 0)
                    .then(|| (self.confirm_prompt(session), session.confirm_row())),
                session.confirm_t(),
            )
        } else {
            (
                layout.confirm.then_some(match phase {
                    SelectPhase::ConfirmOverwrite { cursor, .. } => {
                        (self.confirm_prompt(session), cursor)
                    }
                    SelectPhase::ConfirmDelete { cursor, .. } => ("Delete this save?", cursor),
                    _ => ("", 0),
                }),
                session.info_panel_slide_anim_t(),
            )
        };
        let banner = layout.banner.then(|| {
            let work = session.committing_work() == Some(true);
            let (a, b, note) = commit_banner(
                session.mode(),
                work,
                session.commit_report().unwrap_or(CommitReport::Ok),
            );
            SaveBanner {
                lines: (a, b),
                note,
                line_y: SAVE_RESULT_Y,
                work,
                slide_t: crate::save_select::commit_slide_t(session.committing_elapsed()),
                x_t: crate::save_select::commit_slide_t(
                    session.committing_elapsed().saturating_sub(1),
                ),
                progress_t: crate::save_select::commit_progress_t(session.committing_elapsed()),
                fade_t: session.result_fade_t(),
            }
        });
        let banner = banner.or(notice.or(self.dismissed_notice).map(|n| {
            let (line, line_y) = n.line();
            SaveBanner {
                lines: (line, ""),
                note: "",
                line_y,
                work: false,
                // Landed: the box does not slide. It is no panel over a
                // blacked frame either, so the write panel's timer is down
                // and what is behind it keeps drawing.
                slide_t: 0,
                x_t: crate::save_select::SLIDE_ANIM_FULL,
                progress_t: 0,
                fade_t: 0,
            }
        }));
        Some(SaveOverlayModel {
            title: match session.mode() {
                _ if alone => "",
                SaveSelectMode::Load => "Load",
                SaveSelectMode::Save => "Save",
            },
            cursor,
            single_pill,
            pills,
            pill_cursor,
            pill_shade: self.pill_preroll.map_or(0x80, save_pill_shade),
            slide_t: session.slide_anim_t(),
            info_t: session.info_panel_slide_anim_t(),
            now_checking: layout.now_checking || session.now_checking_t() > 0,
            now_checking_t: session.now_checking_t(),
            banner,
            preview,
            confirm,
            confirm_t,
        })
    }

    /// The confirm messagebox's question, picked the way retail's confirm
    /// arm picks it (PROT 0899 `0x801E2540..0x801E2600`): a Load asks "Do
    /// you wish to load?"; a Save asks "Do you wish to save?" only when the
    /// focused block is free (the slot mode `FUN_801E3F74` calls `3`), and
    /// "Do you wish to overwrite?" over anything else - a Legend of Legaia
    /// save or a block it cannot read.
    pub fn confirm_prompt(&self, session: &SaveSelectSession) -> &'static str {
        if session.mode() == SaveSelectMode::Load {
            return save_confirm_prompt(SaveSelectMode::Load, false);
        }
        let free = if session.card_slots_mode() {
            self.focused_block().is_none_or(|b| {
                crate::save_select::SlotInfoMode::for_grid_cell(self.grid_cursor, b)
                    == crate::save_select::SlotInfoMode::FreeBlock
            })
        } else {
            session
                .slots()
                .get(usize::from(session.current_slot()))
                .is_none_or(|b| !b.present)
        };
        save_confirm_prompt(SaveSelectMode::Save, free)
    }
}

/// The confirm messagebox's question for a screen mode and whether the
/// focused block is free: mode 3 of `FUN_801E1C1C` asks "Do you wish to
/// load?" whenever the op flag `0x801F0200` is set (the Load path,
/// `0x801E2548`), and on the Save path "Do you wish to save?" only for the
/// block class `3` its inline copy of `FUN_801E3F74` names a free block
/// (`0x801E2558..0x801E25B4`), "Do you wish to overwrite?" for every other.
///
/// PORT: FUN_801E1C1C (mode `3`, `0x801E2540..0x801E2600`, the question)
pub fn save_confirm_prompt(mode: SaveSelectMode, free: bool) -> &'static str {
    match (mode, free) {
        (SaveSelectMode::Load, _) => "Do you wish to load?",
        (SaveSelectMode::Save, true) => "Do you wish to save?",
        (SaveSelectMode::Save, false) => "Do you wish to overwrite?",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save_select::{SaveRack, SelectInput};

    fn card_rack(ports: &[bool]) -> SaveRack {
        SaveRack::CardPorts(
            ports
                .iter()
                .enumerate()
                .map(|(i, &m)| card_port_snapshot(i as u8, m.then_some("CARD")))
                .collect(),
        )
    }

    fn block(cell: u8, present: bool) -> SlotSnapshot {
        SlotSnapshot {
            slot: cell,
            present,
            content: if present {
                crate::save_select::SlotContent::LegaiaSave
            } else {
                crate::save_select::SlotContent::Free
            },
            label: if present {
                "Vahn".into()
            } else {
                "<empty>".into()
            },
            ..SlotSnapshot::empty(cell)
        }
    }

    fn cross() -> u16 {
        PadButton::Cross.mask()
    }

    /// The overlay's header word follows the session's MODE - the field
    /// menu's Load row builds the same sub-session shape as its Save row, and
    /// a hardcoded word at a draw site is what put the Save title on the
    /// in-game Load screen. Browsing draws both pills and the hand, no
    /// preview and no confirm.
    #[test]
    fn overlay_model_titles_by_mode_and_browses_the_pill_row() {
        let flow = SaveScreenFlow::default();
        let rack = card_rack(&[true, false]);
        let load = SaveSelectSession::for_rack(SaveSelectMode::Load, &rack);
        let save = SaveSelectSession::for_rack(SaveSelectMode::Save, &rack);
        let m = flow.overlay_model(&load).expect("browsing draws");
        assert_eq!(m.title, "Load");
        assert_eq!(flow.overlay_model(&save).unwrap().title, "Save");
        assert!(!m.single_pill);
        assert_eq!(m.pills, vec![0, 1]);
        assert_eq!(m.pill_cursor, Some(0));
        assert!(m.preview.is_none() && m.confirm.is_none() && !m.now_checking);
    }

    /// The pause path's first card frame draws on the freshly loaded menu
    /// overlay's pre-roll: retail's init arm seats sub-mode `0x14` and its
    /// epilogue draws the pills before the `0x14` arm has stored `0x1000`
    /// (`0x801DDF54`). So the pills are black for that frame and the hand
    /// waits; from the next they are full, and a second visit in the same
    /// menu opens full.
    #[test]
    fn the_pause_path_opens_on_one_frame_of_black_pills() {
        let rack = card_rack(&[true, false]);
        let mut flow = SaveScreenFlow::new();
        flow.menu_overlay_loaded();
        let mut s = SaveSelectSession::for_rack(SaveSelectMode::Save, &rack);
        let first = flow.overlay_model(&s).expect("the entry frame draws");
        assert_eq!((first.pill_shade, first.pill_cursor), (0, None));
        let edge = flow.before_tick(&mut s, 0);
        s.tick(SelectInput::from_pad_edge(edge));
        let next = flow.overlay_model(&s).expect("the 0x14 frame draws");
        assert_eq!((next.pill_shade, next.pill_cursor), (0x80, Some(0)));
        // Back out and in again without the menu reloading its overlay.
        flow.reset();
        let again = SaveSelectSession::for_rack(SaveSelectMode::Load, &rack);
        let m = flow.overlay_model(&again).expect("a second visit draws");
        assert_eq!((m.pill_shade, m.pill_cursor), (0x80, Some(0)));
        // A screen that never loads the menu overlay draws full.
        let fresh = SaveScreenFlow::new();
        assert_eq!(fresh.overlay_model(&again).unwrap().pill_shade, 0x80);
    }

    /// The rack is what turns the two-stage flow on - not a host flag.
    #[test]
    fn rack_kind_decides_card_slots_mode() {
        let card = SaveSelectSession::for_rack(SaveSelectMode::Save, &card_rack(&[true, false]));
        assert!(card.card_slots_mode(), "card ports run the two-stage flow");
        let flat = SaveSelectSession::for_rack(
            SaveSelectMode::Save,
            &SaveRack::Blocks(vec![block(0, true), block(1, false)]),
        );
        assert!(!flat.card_slots_mode(), "a flat block rack does not");
    }

    #[test]
    fn grid_cursor_wraps_both_axes() {
        assert_eq!(step_grid_cursor(0, PadButton::Left.mask()), 4);
        assert_eq!(step_grid_cursor(4, PadButton::Right.mask()), 0);
        assert_eq!(step_grid_cursor(0, PadButton::Up.mask()), 10);
        assert_eq!(step_grid_cursor(10, PadButton::Down.mask()), 0);
        assert_eq!(step_grid_cursor(SLOT_GRID_CELLS, 0), SLOT_GRID_CELLS - 1);
    }

    /// Retail's grid cursor cannot address `SLOT_INFO_RETURN_CELL`, so the
    /// port's must not either.
    ///
    /// The two wraps in the tick's shared stepper (`col < 0 -> 4`,
    /// `col >= 5 -> 0`, and the same for `row` over three) keep the cursor
    /// words in `col in 0..=4` (`slti v0,v0,0x5`, `0x801E017C`) and
    /// `row in 0..=2` (`slti v0,v0,0x3`, `0x801E01B0`), and the wrapper
    /// forms the cell as `col + row*5` (`0x801E06D0`), so `14` is the
    /// ceiling. Sweeping every cursor against every direction combination
    /// is the port-side statement of that bound.
    #[test]
    fn grid_cursor_never_reaches_the_return_cell() {
        let dirs = [
            PadButton::Left.mask(),
            PadButton::Right.mask(),
            PadButton::Up.mask(),
            PadButton::Down.mask(),
        ];
        for cursor in 0..=u8::MAX {
            for combo in 0..(1u16 << dirs.len()) {
                let mut edge = 0u16;
                for (i, d) in dirs.iter().enumerate() {
                    if combo & (1 << i) != 0 {
                        edge |= d;
                    }
                }
                let next = step_grid_cursor(cursor, edge);
                assert!(
                    next < SLOT_GRID_CELLS,
                    "cursor {cursor} + edge {edge:#06x} left the 5x3 grid at {next}"
                );
                assert_ne!(
                    next,
                    crate::save_select::SLOT_INFO_RETURN_CELL,
                    "cursor {cursor} + edge {edge:#06x} reached the dead Return cell"
                );
            }
        }
    }

    /// Drive the flow the way the module's own usage note says a host must:
    /// answer the card read the moment it is asked for, and call
    /// [`SaveScreenFlow::before_tick`] on **every** frame, not only the ones
    /// carrying an edge. The card I/O driver and the outer dispatcher both
    /// advance on that call, so a shortcut driver leaves them parked - which
    /// is what these tests used to be.
    fn run_beat(flow: &mut SaveScreenFlow, s: &mut SaveSelectSession, frames: u16) {
        for _ in 0..frames {
            if let Some(port) = flow.pending_read(s) {
                flow.install_blocks(port, (0..15).map(|i| block(i, i == 2)).collect());
            }
            let edge = flow.before_tick(s, 0);
            s.tick(SelectInput::from_pad_edge(edge));
        }
    }

    /// Retail's card check, as a PCSX-Redux film of the SLOT 2 commit shows
    /// it (`load_slot2_now_checking` / `load_slot2_grid`'s source run): the
    /// card answers on the 78th frame and the grid and an empty info panel
    /// come up under the dialog, every cell the `USED` frame; the first
    /// probe's grace runs `0x10E` frames; the block scan then stamps the
    /// saves in cell order, eight frames each, and the grid opens one period
    /// after the last.
    #[test]
    fn the_card_check_answers_then_scans_under_the_dialog() {
        use crate::save_select::{
            CARD_ANSWER_FRAMES, DEFAULT_NOW_CHECKING_FRAMES, card_walk_frames,
        };
        let saves = [0u8, 1, 2, 3, 4, 10, 14];
        let mut s = SaveSelectSession::for_rack(SaveSelectMode::Load, &card_rack(&[false, true]));
        let mut flow = SaveScreenFlow::new();
        let frame = |flow: &mut SaveScreenFlow, s: &mut SaveSelectSession, edge: u16| {
            if let Some(port) = flow.pending_read(s) {
                flow.install_blocks(
                    port,
                    (0..15).map(|i| block(i, saves.contains(&i))).collect(),
                );
            }
            let edge = flow.before_tick(s, edge);
            s.tick(SelectInput::from_pad_edge(edge));
        };
        frame(&mut flow, &mut s, PadButton::Down.mask());
        frame(&mut flow, &mut s, cross());
        assert!(matches!(
            s.phase(),
            SelectPhase::NowChecking { slot: 1, .. }
        ));
        // The check's own first pass is two frames past the press.
        for _ in 0..crate::save_select::CARD_CHECK_LEAD {
            frame(&mut flow, &mut s, 0);
        }
        // Before the answer: the dialog alone.
        for _ in 1..CARD_ANSWER_FRAMES {
            frame(&mut flow, &mut s, 0);
            assert!(flow.overlay_model(&s).unwrap().preview.is_none());
        }
        frame(&mut flow, &mut s, 0);
        let m = flow.overlay_model(&s).unwrap();
        let p = m.preview.as_ref().expect("the grid comes up on the answer");
        assert!(m.now_checking);
        assert!(p.cells.iter().all(|c| c.foreign && !c.present));
        assert!(p.info.is_none() && p.caption.is_none());
        // The card-text fade ramps 0x40 a frame: landed 64 frames on.
        for _ in 0..64 {
            frame(&mut flow, &mut s, 0);
        }
        let m = flow.overlay_model(&s).unwrap();
        let p = m.preview.as_ref().unwrap();
        assert_eq!((p.grid_t, p.panel_y_offset), (0x1000, 0));
        // The grace runs out on the first probe's 0x10E-th frame.
        while s.card_scan_elapsed().is_none() {
            frame(&mut flow, &mut s, 0);
        }
        assert_eq!(s.card_check_elapsed(), DEFAULT_NOW_CHECKING_FRAMES + 1);
        // Four frames into the first period cell 0 is stamped, the rest not.
        for _ in 0..5 {
            frame(&mut flow, &mut s, 0);
        }
        let m = flow.overlay_model(&s).unwrap();
        let cells = &m.preview.as_ref().unwrap().cells;
        assert!(cells[0].present && !cells[0].foreign);
        assert!(cells[1..].iter().all(|c| c.foreign));
        // The grid opens once the scan is out, and the panel fills.
        let mut n = 6;
        while matches!(s.phase(), SelectPhase::NowChecking { .. }) {
            frame(&mut flow, &mut s, 0);
            n += 1;
        }
        let present: Vec<bool> = (0..15).map(|i| saves.contains(&i)).collect();
        // The film's card: 0x09 at 369, the grid at 434.
        assert_eq!(card_walk_frames(&present), 65);
        assert_eq!(n, card_walk_frames(&present) + 1);
        let m = flow.overlay_model(&s).unwrap();
        let p = m.preview.as_ref().unwrap();
        assert!(p.info.is_none(), "empty until the dialog is gone");
        assert!(p.cells.iter().all(|c| !c.foreign));
        // The dialog slides back out on its own timer (`DAT_801EF160`, a
        // `0x100` step a frame, two passes behind its flag): still up as the
        // grid opens, and the panel fills once it is gone.
        assert!(m.now_checking);
        let mut out = 0;
        while flow.overlay_model(&s).unwrap().now_checking_t > 0 {
            assert!(
                flow.overlay_model(&s)
                    .unwrap()
                    .preview
                    .unwrap()
                    .info
                    .is_none()
            );
            frame(&mut flow, &mut s, 0);
            out += 1;
        }
        assert!((16..=18).contains(&out), "{out}");
        let m = flow.overlay_model(&s).unwrap();
        assert!(!m.now_checking && m.preview.unwrap().info.is_some());
        // A second check in the same screen holds the plain 0x78 grace.
        frame(&mut flow, &mut s, PadButton::Circle.mask());
        slide_back(&mut flow, &mut s);
        frame(&mut flow, &mut s, cross());
        while s.card_scan_elapsed().is_none() {
            frame(&mut flow, &mut s, 0);
        }
        assert_eq!(
            s.card_check_elapsed(),
            crate::save_select::CARD_CHECK_GRACE + 1
        );
    }

    /// The read is asked for once per port, not once per frame.
    #[test]
    fn pending_read_asks_once_per_port() {
        let mut s = SaveSelectSession::for_rack(SaveSelectMode::Load, &card_rack(&[true, true]));
        let mut flow = SaveScreenFlow::new();
        assert_eq!(flow.pending_read(&s), None, "nothing to read on the pills");
        s.tick(SelectInput {
            cross: true,
            ..Default::default()
        });
        assert_eq!(flow.pending_read(&s), Some(0), "port 0 was picked");
        flow.install_blocks(0, (0..15).map(|i| block(i, i == 2)).collect());
        assert_eq!(flow.pending_read(&s), None, "cache is current");
        // A different port invalidates it.
        flow.install_blocks(1, Vec::new());
        assert_eq!(flow.pending_read(&s), Some(0));
    }

    /// A flat-rack session never asks for a block read - there is no second
    /// stage behind its pills.
    #[test]
    fn flat_rack_never_reads_blocks() {
        let mut s = SaveSelectSession::for_rack(
            SaveSelectMode::Load,
            &SaveRack::Blocks((0..15).map(|i| block(i, true)).collect()),
        );
        let flow = SaveScreenFlow::new();
        s.tick(SelectInput {
            cross: true,
            ..Default::default()
        });
        assert_eq!(flow.pending_read(&s), None);
    }

    /// Loading an empty cell is refused; the same cell in Save mode is not.
    #[test]
    fn load_confirm_is_gated_on_an_empty_cell() {
        for (mode, expect_gated) in [(SaveSelectMode::Load, true), (SaveSelectMode::Save, false)] {
            let mut s = SaveSelectSession::for_rack(mode, &card_rack(&[true, false]));
            let mut flow = SaveScreenFlow::new();
            s.tick(SelectInput {
                cross: true,
                ..Default::default()
            });
            // Run out the card-read beat, driving the flow every frame: the
            // card op has to publish before a confirm of either direction is
            // accepted, and the outer fade has to clear the input threshold.
            let beat =
                s.now_checking_frames() + 1 + crate::save_select::card_scan_frames(SLOT_GRID_CELLS);
            run_beat(&mut flow, &mut s, beat);
            assert!(matches!(s.phase(), SelectPhase::SlotPreview { .. }));
            assert_eq!(flow.card_io_result(), 1, "the card op published success");
            // Cell 0 is empty.
            let edge = flow.before_tick(&mut s, cross());
            let gated = edge & PadButton::Cross.mask() == 0;
            assert_eq!(gated, expect_gated, "{mode:?} on an empty cell");
            // Refused or not, the press sounds the grid's confirm cue: retail
            // writes `0x20` ahead of the cell test (`0x801DEAC8`).
            assert_eq!(flow.blip_edge(edge), cross(), "{mode:?} blips");
            // Cell 2 holds a save - never gated.
            flow.grid_cursor = 2;
            assert_ne!(
                flow.before_tick(&mut s, cross()) & PadButton::Cross.mask(),
                0
            );
        }
    }

    /// A mounted card with **no saves on it** - a freshly formatted card, an
    /// empty save directory - is a card: the op publishes success and the
    /// first save commits into the cell under the cursor. Every other test
    /// here installs a card holding a save, which is how a blank card's
    /// first save stayed refused on both hosts.
    /// A Load off a card with no save of the game's stands retail's line over
    /// an unlit grid, takes no step or confirm, and any face button leaves
    /// for the pills on the confirm cue.
    #[test]
    fn a_load_off_a_card_with_no_save_says_so() {
        let mut flow = SaveScreenFlow::new();
        let mut s = SaveSelectSession::for_rack(SaveSelectMode::Load, &card_rack(&[true]));
        s.set_now_checking_frames(0);
        let edge = flow.before_tick(&mut s, cross());
        s.tick(SelectInput::from_pad_edge(edge));
        flow.install_blocks(0, (0..15).map(|i| block(i, false)).collect());
        run_beat(&mut flow, &mut s, 4);
        assert_eq!(flow.card_notice(&s), Some(CardNotice::NoData));
        let m = flow.overlay_model(&s).unwrap();
        let banner = m.banner.expect("the notice");
        assert_eq!(
            (banner.lines.0, banner.line_y, banner.work),
            ("No Legend of Legaia data on this MEMORY CARD", 0x6A, false)
        );
        let grid = m.preview.expect("the grid stays up");
        assert!(!grid.cell_lit && grid.caption.is_none() && grid.info.is_none());

        let down = flow.before_tick(&mut s, PadButton::Down.mask());
        assert_eq!((down, flow.grid_cursor()), (0, 0), "no step under it");
        let out = flow.before_tick(&mut s, PadButton::Square.mask());
        assert_eq!(flow.blip_edge(out), PadButton::Cross.mask(), "cue 0x20");
        s.tick(SelectInput::from_pad_edge(out));
        assert_eq!(flow.card_notice(&s), None);
        while s.backing_out() {
            let edge = flow.before_tick(&mut s, 0);
            s.tick(SelectInput::from_pad_edge(edge));
        }
        assert!(matches!(s.phase(), SelectPhase::Browsing { .. }));
    }

    #[test]
    fn a_blank_mounted_card_takes_the_first_save() {
        let mut s = SaveSelectSession::for_rack(SaveSelectMode::Save, &card_rack(&[true, false]));
        let mut flow = SaveScreenFlow::new();
        s.tick(SelectInput {
            cross: true,
            ..Default::default()
        });
        let beat =
            s.now_checking_frames() + 1 + crate::save_select::card_scan_frames(SLOT_GRID_CELLS);
        for _ in 0..beat {
            if let Some(port) = flow.pending_read(&s) {
                flow.install_blocks(port, (0..15).map(|i| block(i, false)).collect());
            }
            let edge = flow.before_tick(&mut s, 0);
            s.tick(SelectInput::from_pad_edge(edge));
        }
        assert!(matches!(s.phase(), SelectPhase::SlotPreview { .. }));
        assert_eq!(flow.card_io_result(), 1, "a blank card still answers");
        assert!(!flow.card_absent());
        let edge = flow.before_tick(&mut s, cross());
        assert_ne!(edge & cross(), 0, "the save confirm reaches the session");
        s.tick(SelectInput::from_pad_edge(edge));
        assert!(matches!(s.phase(), SelectPhase::ConfirmOverwrite { .. }));
        assert_eq!(flow.confirm_prompt(&s), "Do you wish to save?");
        confirm_yes_and_run_out(&mut flow, &mut s);
        assert_eq!(flow.commit(&s), None, "a card Save writes inside the beat");
        assert_eq!(
            flow.written_save(),
            Some(SaveCommit {
                port: 0,
                cell: 0,
                kind: SaveCommitKind::Save,
            })
        );
    }

    /// An **empty port** still reads as no card: the pill is not present, so
    /// whatever the host answered for it never publishes success.
    #[test]
    fn an_unmounted_port_reads_as_no_card() {
        let mut flow = SaveScreenFlow::new();
        flow.install_blocks(1, (0..15).map(|i| block(i, false)).collect());
        assert_eq!(flow.card_status(1, false), CardStatus::NoCard);
        assert_eq!(flow.card_status(1, true), CardStatus::Ready);
        assert_eq!(flow.card_status(0, true), CardStatus::Pending);
    }

    /// The commit names the port off the outcome and the block off the grid.
    #[test]
    fn commit_pairs_the_outcome_port_with_the_grid_cell() {
        let mut s = SaveSelectSession::for_rack(SaveSelectMode::Load, &card_rack(&[false, true]));
        let mut flow = SaveScreenFlow::new();
        // Move to port 1 (port 0 is empty), confirm, run the beat out.
        s.tick(SelectInput {
            down: true,
            ..Default::default()
        });
        s.tick(SelectInput {
            cross: true,
            ..Default::default()
        });
        let beat =
            s.now_checking_frames() + 1 + crate::save_select::card_scan_frames(SLOT_GRID_CELLS);
        run_beat(&mut flow, &mut s, beat);
        flow.install_blocks(1, (0..15).map(|i| block(i, true)).collect());
        let edge = flow.before_tick(&mut s, PadButton::Right.mask());
        s.tick(SelectInput::from_pad_edge(edge));
        assert_eq!(flow.grid_cursor(), 1);
        let edge = flow.before_tick(&mut s, cross());
        s.tick(SelectInput::from_pad_edge(edge));
        assert_eq!(flow.commit(&s), None, "a Load asks first");
        assert_eq!(flow.confirm_prompt(&s), "Do you wish to load?");
        confirm_yes_and_run_out(&mut flow, &mut s);
        assert_eq!(
            flow.commit(&s),
            Some(SaveCommit {
                port: 1,
                cell: 1,
                kind: SaveCommitKind::Load,
            })
        );
    }

    /// Raise the question over the cell under the cursor and answer it Yes.
    fn answer_yes(flow: &mut SaveScreenFlow, s: &mut SaveSelectSession) {
        let edge = flow.before_tick(s, cross());
        s.tick(SelectInput::from_pad_edge(edge));
        say_yes(flow, s);
    }

    /// Wait a raised question's box in, step it to Yes and confirm.
    fn say_yes(flow: &mut SaveScreenFlow, s: &mut SaveSelectSession) {
        while s.confirm_sliding() {
            run_beat(flow, s, 1);
        }
        for e in [PadButton::Left.mask(), cross()] {
            let edge = flow.before_tick(s, e);
            s.tick(SelectInput::from_pad_edge(edge));
        }
    }

    /// The write is asked for on the frame its panel is home, not before: the
    /// question under it keeps its words and the grid its cells as they fade.
    fn land_write_panel(flow: &mut SaveScreenFlow, s: &mut SaveSelectSession) {
        for _ in 0..0x20 {
            if flow.save_request(s).is_some() {
                assert!(flow.overlay_model(s).unwrap().banner.unwrap().slide_t >= 0x1000);
                return;
            }
            let edge = flow.before_tick(s, 0);
            s.tick(SelectInput::from_pad_edge(edge));
        }
        panic!("no write is asked for");
    }

    /// Step a raised confirm to Yes, confirm it, and run the write / read
    /// beat and the result line out to the outcome - one `before_tick` per
    /// frame, the way a host drives it.
    fn confirm_yes_and_run_out(flow: &mut SaveScreenFlow, s: &mut SaveSelectSession) {
        say_yes(flow, s);
        let (a, b, _) = commit_banner(s.mode(), true, CommitReport::Pending);
        assert_eq!(
            flow.overlay_model(s).unwrap().banner.map(|b| b.lines),
            Some((a, b))
        );
        let mut frames = 0;
        while !s.is_done() {
            let edge = flow.before_tick(s, 0);
            if flow.save_request(s).is_some() {
                flow.finish_save_request(s, true);
            }
            s.tick(SelectInput::from_pad_edge(edge));
            frames += 1;
            assert!(frames < 1000, "the commit beat never ended");
        }
    }

    /// Retail writes while "Saving to MEMORY CARD" is up and only then says
    /// how it went: the beat holds at its last write frame until the host
    /// answers, a failed write reads "Unable to save." and returns to the
    /// grid with nothing committed, and a good one reads "Save successful."
    /// and drops the block cache so the grid re-reads the card.
    #[test]
    fn the_save_writes_before_its_result_and_a_failure_says_so() {
        for ok in [false, true] {
            let mut s =
                SaveSelectSession::for_rack(SaveSelectMode::Save, &card_rack(&[true, false]));
            let mut flow = SaveScreenFlow::new();
            s.tick(SelectInput {
                cross: true,
                ..Default::default()
            });
            let beat =
                s.now_checking_frames() + 1 + crate::save_select::card_scan_frames(SLOT_GRID_CELLS);
            run_beat(&mut flow, &mut s, beat);
            answer_yes(&mut flow, &mut s);
            // No answer: the beat parks on the write panel indefinitely.
            for _ in 0..400 {
                let edge = flow.before_tick(&mut s, 0);
                s.tick(SelectInput::from_pad_edge(edge));
            }
            assert_eq!(s.committing_work(), Some(true), "parked on the write");
            let req = flow.save_request(&s).expect("a write is asked for");
            assert_eq!((req.port, req.cell, req.kind), (0, 0, SaveCommitKind::Save));
            flow.finish_save_request(&mut s, ok);
            assert!(flow.save_request(&s).is_none(), "asked once");
            assert_eq!(flow.read_port(), if ok { None } else { Some(0) });
            s.tick(SelectInput::default());
            assert_eq!(s.committing_work(), Some(false));
            let line = flow.overlay_model(&s).unwrap().banner.unwrap().lines.0;
            assert_eq!(
                line,
                if ok {
                    "Save successful."
                } else {
                    "Unable to save."
                }
            );
            // A press on the result line cuts it short - as a Cross, which is
            // the confirm cue retail sounds. A clean write's line is the
            // `LaunchFade` arm's, so the press starts its ramp and the screen
            // leaves when the ramp ends.
            assert_eq!(flow.before_tick(&mut s, PadButton::Circle.mask()), cross());
            s.tick(SelectInput::from_pad_edge(cross()));
            if ok {
                for _ in 1..crate::save_select::LOAD_LAUNCH_RAMP_FRAMES {
                    assert_eq!(s.outcome(), None, "the ramp runs out first");
                    s.tick(SelectInput::default());
                }
            }
            if ok {
                assert_eq!(s.outcome(), Some(SelectOutcome::Saved(0)));
                assert_eq!(flow.commit(&s), None, "the write already happened");
                assert_eq!(flow.written_save(), Some(req));
            } else {
                assert!(matches!(s.phase(), SelectPhase::SlotPreview { .. }));
                assert_eq!(flow.written_save(), None);
            }
        }
    }

    /// A host that stores its card after the write (the browser page) has the
    /// grid re-read the written card at once, as a host that stores in the
    /// write does on the next frame, while the result line waits for the
    /// store; a failed store puts the grid back as it was.
    #[test]
    fn a_write_awaiting_its_store_shows_in_the_grid_at_once() {
        for ok in [false, true] {
            let mut s =
                SaveSelectSession::for_rack(SaveSelectMode::Save, &card_rack(&[true, false]));
            let mut flow = SaveScreenFlow::new();
            s.tick(SelectInput {
                cross: true,
                ..Default::default()
            });
            let beat =
                s.now_checking_frames() + 1 + crate::save_select::card_scan_frames(SLOT_GRID_CELLS);
            run_beat(&mut flow, &mut s, beat);
            answer_yes(&mut flow, &mut s);
            land_write_panel(&mut flow, &mut s);
            assert!(!flow.blocks()[0].present, "cell 0 starts empty");
            flow.save_written_pending_store(&s);
            assert_eq!(flow.pending_read(&s), Some(0), "the grid re-reads now");
            flow.install_blocks(0, (0..15).map(|i| block(i, i == 0 || i == 2)).collect());
            assert!(
                flow.blocks()[0].present,
                "the new save shows before the store"
            );
            assert_eq!(s.committing_work(), Some(true), "the result line waits");
            flow.save_written_pending_store(&s);
            assert_eq!(flow.pending_read(&s), None, "one re-read per write");
            flow.finish_save_request(&mut s, ok);
            assert_eq!(flow.read_port(), Some(0));
            assert_eq!(flow.blocks()[0].present, ok, "a failed store restores");
            assert_eq!(flow.written_save().is_some(), ok);
        }
    }

    /// A block whose checksum fails the read's verify is refused the way
    /// retail's sub-mode `0x13` refuses it: the read panel runs, then the
    /// three-line damaged-data box, held without a timer until a face
    /// button, then the grid again - nothing is loaded.
    #[test]
    fn a_damaged_block_is_refused_after_the_read() {
        let mut s = SaveSelectSession::for_rack(SaveSelectMode::Load, &card_rack(&[true, false]));
        let mut flow = SaveScreenFlow::new();
        s.tick(SelectInput {
            cross: true,
            ..Default::default()
        });
        let beat =
            s.now_checking_frames() + 1 + crate::save_select::card_scan_frames(SLOT_GRID_CELLS);
        run_beat(&mut flow, &mut s, beat);
        flow.install_blocks(
            0,
            (0..15)
                .map(|i| SlotSnapshot {
                    damaged: i == 0,
                    ..block(i, true)
                })
                .collect(),
        );
        answer_yes(&mut flow, &mut s);
        assert_eq!(s.committing_work(), Some(true), "the read panel runs first");
        use crate::save_select::{COMMIT_LOAD_WORK_FRAMES, COMMIT_RESULT_FRAMES};
        for _ in 0..(COMMIT_LOAD_WORK_FRAMES + COMMIT_RESULT_FRAMES + 60) {
            let edge = flow.before_tick(&mut s, 0);
            s.tick(SelectInput::from_pad_edge(edge));
        }
        let banner = flow.overlay_model(&s).unwrap().banner.unwrap();
        assert_eq!(
            (banner.lines, banner.note),
            (
                ("Unable to load data.", "Damaged data."),
                "Delete at the PlayStation MEMORY CARD Screen."
            ),
            "the box holds past the result line's 0x5A"
        );
        let edge = flow.before_tick(&mut s, PadButton::Circle.mask());
        s.tick(SelectInput::from_pad_edge(edge));
        assert!(matches!(s.phase(), SelectPhase::SlotPreview { .. }));
        assert_eq!(flow.commit(&s), None, "nothing loads");
    }

    /// Retail's grid confirm accepts a Save only over a Legaia save or a free
    /// block (`FUN_801E3F74` mode 1 / 3, `0x801DEAB8..0x801DEB00`): a block
    /// another game owns - the whole grid on a full card of foreign files -
    /// takes the Cross without raising a prompt.
    #[test]
    fn a_save_is_refused_over_a_foreign_block() {
        let mut s = SaveSelectSession::for_rack(SaveSelectMode::Save, &card_rack(&[true, false]));
        let mut flow = SaveScreenFlow::new();
        s.tick(SelectInput {
            cross: true,
            ..Default::default()
        });
        let beat =
            s.now_checking_frames() + 1 + crate::save_select::card_scan_frames(SLOT_GRID_CELLS);
        run_beat(&mut flow, &mut s, beat);
        flow.install_blocks(
            0,
            (0..15)
                .map(|i| match i {
                    0 => SlotSnapshot::foreign(i),
                    1 => block(i, true),
                    _ => block(i, false),
                })
                .collect(),
        );
        // Cell 0: foreign - no prompt.
        let edge = flow.before_tick(&mut s, cross());
        assert_eq!(edge & cross(), 0, "a foreign block takes no save");
        s.tick(SelectInput::from_pad_edge(edge));
        assert!(matches!(s.phase(), SelectPhase::SlotPreview { .. }));
        // Cell 1: a Legaia save - the overwrite question.
        let edge = flow.before_tick(&mut s, PadButton::Right.mask());
        s.tick(SelectInput::from_pad_edge(edge));
        let edge = flow.before_tick(&mut s, cross());
        s.tick(SelectInput::from_pad_edge(edge));
        assert_eq!(flow.confirm_prompt(&s), "Do you wish to overwrite?");
    }

    /// Over a block that already holds something, a Save asks to
    /// overwrite; over a free block it asks to save.
    #[test]
    fn the_save_prompt_names_an_overwrite_over_an_occupied_block() {
        let mut s = SaveSelectSession::for_rack(SaveSelectMode::Save, &card_rack(&[true, false]));
        let mut flow = SaveScreenFlow::new();
        s.tick(SelectInput {
            cross: true,
            ..Default::default()
        });
        let beat =
            s.now_checking_frames() + 1 + crate::save_select::card_scan_frames(SLOT_GRID_CELLS);
        run_beat(&mut flow, &mut s, beat);
        // run_beat's card holds a save in cell 2 only.
        assert_eq!(flow.confirm_prompt(&s), "Do you wish to save?");
        flow.grid_cursor = 2;
        assert_eq!(flow.confirm_prompt(&s), "Do you wish to overwrite?");
    }

    /// A flat rack commits the pill slot as both port and cell, so a host
    /// driving the legacy model keeps addressing the same save.
    #[test]
    fn flat_commit_uses_the_pill_slot_for_both() {
        let mut s = SaveSelectSession::for_rack(
            SaveSelectMode::Load,
            &SaveRack::Blocks((0..15).map(|i| block(i, true)).collect()),
        );
        let flow = SaveScreenFlow::new();
        s.tick(SelectInput {
            down: true,
            ..Default::default()
        });
        s.tick(SelectInput {
            cross: true,
            ..Default::default()
        });
        for _ in
            0..s.now_checking_frames() + 1 + crate::save_select::card_scan_frames(SLOT_GRID_CELLS)
        {
            s.tick(SelectInput::default());
        }
        s.tick(SelectInput {
            cross: true,
            ..Default::default()
        });
        assert_eq!(
            flow.commit(&s),
            Some(SaveCommit {
                port: 1,
                cell: 1,
                kind: SaveCommitKind::Load,
            })
        );
    }

    /// The grid's way out (sub-mode `0x14`): the fade falls over sixteen
    /// frames, the pill's timer from the frame it is spent on, and a press
    /// on the way does nothing.
    fn slide_back(flow: &mut SaveScreenFlow, s: &mut SaveSelectSession) {
        assert!(s.backing_out());
        for n in 1..=31u16 {
            let edge = flow.before_tick(s, cross());
            assert_eq!(edge, 0);
            s.tick(SelectInput::from_pad_edge(edge));
            assert_eq!(
                s.info_panel_slide_anim_t(),
                0x1000 - 0x100 * n.min(16),
                "{n}"
            );
            assert_eq!(s.slide_anim_t(), 0x1000 - 0x100 * n.saturating_sub(15));
        }
        assert!(matches!(s.phase(), SelectPhase::Browsing { .. }));
    }

    /// Backing out of the pill row with retail's waits kept: the pills stand
    /// on the press's frame, then black for the result line's length, a press
    /// spends the hold without a sound, and nothing is committed.
    #[test]
    fn a_kept_exit_hold_stands_black_and_a_press_cuts_it() {
        for (press_at, frames) in [(None, 110), (Some(10), 10 + 19)] {
            let mut flow = SaveScreenFlow::new();
            let mut s = SaveSelectSession::for_rack(SaveSelectMode::Save, &card_rack(&[true]));
            s.open_from_menu(false, true);
            while s.open_fade() > 0 {
                let edge = flow.before_tick(&mut s, 0);
                s.tick(SelectInput::from_pad_edge(edge));
            }
            let edge = flow.before_tick(&mut s, PadButton::Circle.mask());
            assert_eq!(flow.blip_edge(edge), PadButton::Circle.mask());
            s.tick(SelectInput::from_pad_edge(edge));
            assert!(flow.overlay_model(&s).is_some());
            let mut n = 0;
            while !s.is_done() {
                n += 1;
                let press = if Some(n) == press_at { cross() } else { 0 };
                let edge = flow.before_tick(&mut s, press);
                assert_eq!(flow.blip_edge(edge), 0);
                s.tick(SelectInput::from_pad_edge(edge));
                assert!(flow.overlay_model(&s).is_none());
            }
            assert_eq!(n, frames);
            assert_eq!(flow.commit(&s), None);
        }
        let mut s = SaveSelectSession::for_rack(SaveSelectMode::Save, &card_rack(&[true]));
        s.tick(SelectInput::from_pad_edge(PadButton::Circle.mask()));
        assert!(s.is_done(), "no hold unless a host asks for it");
    }

    /// A root row's screen draws once the list is off, washed from black over
    /// the fade; with retail's waits kept the fade's presses go nowhere.
    #[test]
    fn the_pills_fade_in_behind_the_root_list() {
        for waits in [false, true] {
            let mut flow = SaveScreenFlow::new();
            let mut s = SaveSelectSession::for_rack(SaveSelectMode::Save, &card_rack(&[true]));
            s.open_from_menu(true, waits);
            let mut washes = Vec::new();
            let mut n = 0;
            while !s.drawn() || s.open_fade() > 0 {
                assert_eq!(flow.overlay_model(&s).is_some(), s.drawn());
                if s.drawn() {
                    washes.push(s.open_fade());
                }
                n += 1;
                let press = if n < 29 && waits { cross() } else { 0 };
                let edge = flow.before_tick(&mut s, press);
                s.tick(SelectInput::from_pad_edge(edge));
                assert!(matches!(s.phase(), SelectPhase::Browsing { .. }));
            }
            assert_eq!(n, 31);
            assert_eq!(washes.len(), 18);
            assert_eq!(washes[..4], [255, 255, 255, 240]);
            assert_eq!(washes[17], 16);
        }
    }

    /// Backing out to the pill row drops the read, so picking the other port
    /// cannot draw the previous card's blocks.
    #[test]
    fn returning_to_the_pills_drops_the_read() {
        let mut s = SaveSelectSession::for_rack(SaveSelectMode::Load, &card_rack(&[true, true]));
        let mut flow = SaveScreenFlow::new();
        s.tick(SelectInput {
            cross: true,
            ..Default::default()
        });
        for _ in
            0..s.now_checking_frames() + 1 + crate::save_select::card_scan_frames(SLOT_GRID_CELLS)
        {
            s.tick(SelectInput::default());
        }
        flow.install_blocks(0, (0..15).map(|i| block(i, true)).collect());
        flow.grid_cursor = 7;
        s.tick(SelectInput {
            circle: true,
            ..Default::default()
        });
        slide_back(&mut flow, &mut s);
        flow.before_tick(&mut s, 0);
        assert!(flow.blocks().is_empty(), "the card read went with the grid");
        assert_eq!(flow.grid_cursor(), 0);
    }

    /// The block cursor opens on the last save number a Yes was answered on,
    /// on every later visit (`0x801DED2C` stores it, `0x801DDF78` reads it).
    /// A cell only walked to is not remembered.
    #[test]
    fn the_grid_opens_on_the_last_save_number_used() {
        let rack = card_rack(&[true, true]);
        let mut flow = SaveScreenFlow::new();
        flow.grid_cursor = 7;
        let mut s = SaveSelectSession::for_rack(SaveSelectMode::Save, &rack);
        flow.before_tick(&mut s, 0);
        assert_eq!((flow.grid_cursor(), flow.save_number()), (0, 0));

        let mut s = SaveSelectSession::for_rack(SaveSelectMode::Load, &rack);
        s.tick(SelectInput {
            cross: true,
            ..Default::default()
        });
        let beat =
            s.now_checking_frames() + 1 + crate::save_select::card_scan_frames(SLOT_GRID_CELLS);
        run_beat(&mut flow, &mut s, beat);
        flow.install_blocks(0, (0..15).map(|i| block(i, true)).collect());
        flow.grid_cursor = 7;
        // The question alone stores nothing.
        let edge = flow.before_tick(&mut s, cross());
        s.tick(SelectInput::from_pad_edge(edge));
        assert_eq!(flow.save_number(), 0);
        confirm_yes_and_run_out(&mut flow, &mut s);
        assert_eq!(flow.save_number(), 7);
        flow.reset();
        assert_eq!(flow.grid_cursor(), 7);
        let mut s = SaveSelectSession::for_rack(SaveSelectMode::Save, &rack);
        flow.before_tick(&mut s, 0);
        assert_eq!(flow.grid_cursor(), 7);

        // Another screen's flow, handed the number.
        let mut other = SaveScreenFlow::new();
        other.seat_save_number(flow.save_number());
        other.before_tick(&mut s, 0);
        assert_eq!(other.grid_cursor(), 7);
    }
}

#[cfg(test)]
mod refusal_tests {
    use super::*;

    #[test]
    fn a_refusal_owns_the_screen_until_it_is_acknowledged() {
        let mut flow = SaveScreenFlow::new();
        assert_eq!(flow.refusal(), None);
        assert!(!flow.tick_refusal(0), "nothing up, nothing swallowed");
        flow.refuse(SaveRefusal::CardWriteUnsupported);
        assert_eq!(flow.refusal(), Some(SaveRefusal::CardWriteUnsupported));
        // It holds the pad for as long as it is up.
        for _ in 0..8 {
            assert!(flow.tick_refusal(0));
        }
        assert!(flow.refusal().is_some());
        // Cross dismisses it, and that edge is swallowed rather than passed on.
        assert!(flow.tick_refusal(0x4000));
        assert_eq!(flow.refusal(), None);
    }

    #[test]
    fn a_refusal_ages_out_on_its_own() {
        let mut flow = SaveScreenFlow::new();
        flow.refuse(SaveRefusal::CardWriteFailed);
        for _ in 0..SAVE_REFUSAL_FRAMES {
            flow.tick_refusal(0);
        }
        assert_eq!(flow.refusal(), None);
        assert!(!flow.tick_refusal(0));
    }

    #[test]
    fn every_reason_carries_a_line_short_enough_for_the_prompt_bar() {
        for r in [
            SaveRefusal::CardWriteUnsupported,
            SaveRefusal::CardWriteFailed,
            SaveRefusal::CardReadFailed,
        ] {
            let msg = r.message();
            assert!(!msg.is_empty());
            // The bar is 284 stage px; the dialog font runs well under 8 px
            // per glyph, so this is the bound that matters.
            assert!(msg.len() <= 40, "{msg}");
        }
    }

    #[test]
    fn clearing_drops_it_outright() {
        let mut flow = SaveScreenFlow::new();
        flow.refuse(SaveRefusal::CardReadFailed);
        flow.clear_refusal();
        assert_eq!(flow.refusal(), None);
    }
}

/// The grey the save-select pills draw at for a pre-roll `0x801EF120`:
/// `preroll >> 5` (rounding toward zero), held at `0x80`, the packet colour
/// of every pill quad mode 2 of the panel slide emits.
///
/// PORT: FUN_801E1C1C (mode `2`, `0x801E1E0C..0x801E1E40`, the pills' grey)
pub fn save_pill_shade(preroll: i32) -> u8 {
    let p = if preroll < 0 { preroll + 0x1F } else { preroll };
    (p >> 5).min(0x80) as u8
}
