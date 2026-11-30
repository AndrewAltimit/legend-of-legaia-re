//! Retail-model **Arts command input**: the per-press directional entry
//! session a party member's Arts command opens in battle.
//!
//! Retail flow (`FUN_801D0748` state `0x50` gauge-input arm, accounting in
//! `FUN_801D388C` case `9` / `0xB`; the Muscle Dome runs the same states
//! verbatim - `docs/subsystems/minigame-muscle-dome.md` § Arts command
//! input): each d-pad press appends one directional command to the acting
//! actor's buffer (`actor+0x1DF`) and debits the command's per-(character,
//! weapon) AP cost (`DAT_801C9360[char][cmd] + 0x74`) from the turn pool
//! (`ctx+0x6DC`, seeded from the actor's AGL `+0x154`).
//!
//! Entry leaves state `0x50` three ways, and the pad drives two of them.
//! It **ends by itself** the moment no command is affordable - the
//! affordability scan at `801d2054`..`801d2078` walks the four costs at
//! `ctx+0x14` and `801d208c bne s0,zero,801d20ac` takes `0x5A` when none
//! fits. The **confirm** mask `_DAT_800846D0` ends it early
//! (`801d20a0 and v0,s2,v0`), and the **cancel** mask `_DAT_800846D4`
//! either restarts the entry or leaves it; both are gated on the committed
//! count `ctx+0x19` and both are detailed at their sites in
//! [`ArtsCommandInputSession::input`].
//!
//! The entry ends on the target cursor `0x5A`, raised on the member's current
//! target before any press ([`ArtsCommandInputSession::raise_cursor`]); its
//! press steps the target or commits it.
//! **Begin | Reselect** (`0x6E`) is not this session's: retail raises it once
//! for the whole party, after the last member that can act has committed
//! (`crate::battle_input::CommandPhase::CommitConfirm`), and only a party of
//! one reaches it straight off an arts entry. **Triangle** cycles the learned
//! arts list (closed -> page 1 -> ... -> closed) and is inert when the
//! character has no learned art.
//!
//! The four accepted presses are **d-pad directions**. `FUN_801D0748` tests
//! them against `s2 = _DAT_8007B874 | _DAT_8007B938`, which is the
//! **packed** pad word (`crate::world_map_panel_host::packed_pad` - the
//! byte halves are swapped against the raw BIOS word), so the literals
//! `0x8000 / 0x1000 / 0x4000 / 0x2000` at `801d1e60`..`801d1f38` are Left /
//! Up / Down / Right and *not* the face buttons a raw reading makes them.
//!
//! The entered sequence resolves to arts through the matcher family in
//! `legaia-art`: an exact Miracle string replaces the whole queue, a
//! recognized named-art sequence ending on a Super combination replaces
//! the tail, and otherwise each recognized named art contributes its
//! record's strike profile while unmatched directions stay plain swings
//! ([`resolve_entered_commands`]).
//!
//! **Disclosed divergences from retail** (see
//! `docs/subsystems/arts-command-gauge.md`):
//! - **Disc-free fallback, not a behavioural divergence.** The pool seeds
//!   from the roster record's AGL exactly as retail does
//!   (`801d3a28 lhu v0,0x154(v0)` -> `801d3a30 sh v0,0x6(s6)`); it falls
//!   back to [`DEFAULT_POOL`] (the pinned input bar's 100-AP span) only
//!   when no roster is loaded, which retail never is.
//! - **Charge point, not amount.** The art body *is* charged from the
//!   Spirit gauge (`World::charge_art_spirit`, the walk's accumulator) at the
//!   dispatch rather than at the battle-action cleanup arm, which spends
//!   `actor[+0x224]` once at `0x801E5D74`. Same turn, same total; the difference
//!   is only observable by reading `+0x170` mid-action.
//!
//! Two entries previously disclosed here as engine conveniences - "Cross
//! confirms early" and "Circle backs out" - were **not** divergences: both
//! are retail behaviour, driven by the configurable confirm / cancel masks,
//! and the sites are cited in [`ArtsCommandInputSession::input`]. The claim
//! they rested on ("retail entry only auto-ends", "retail's Arts command
//! cannot be backed out of at all") is falsified by the disassembly.
//!
//! PORT: FUN_801D0748 (state 0x50 / 0x5A flow)
//! PORT: FUN_801D388C (case 9 cost read + case 0xB pool debit)

use crate::target_picker::{
    CursorRow, PickerInput, PickerOutcome, SlotState, TargetKind, TargetPickerSession,
};
use legaia_art::power::PowerByte;
use legaia_art::queue::Command;
use legaia_art::{ArtRecord, EnemyEffect};
use legaia_engine_battle_vm::arts_list_driver::{
    ARTS_LIST_OPEN, ARTS_LIST_REGISTERED, ArtsListDriver, ArtsListDriverCaption,
    ArtsListDriverInputs,
};

/// The `+0x16E` Rot limb bit that disables an arts direction.
///
/// `FUN_801D0748`'s entry state tests each pressed direction against the
/// acting actor's status word before it records the pick (`ctx+9`): Left
/// against `0x08` (`0x801D1E8C`), Up and Down both against `0x20`
/// (`0x801D1ED4` / `0x801D1F1C`), Right against `0x10` (`0x801D1F64`). A
/// blocked press records nothing and fires cue [`ROT_REFUSED_CUE`] instead.
/// The same three bits choose where the entry frame draws its crosses
/// (`0x801D1DA8..0x801D1E54`: one beside the left label, one beside the right
/// label, and two - above and below - for `0x20`).
///
/// PORT: FUN_801D0748 (the Rot direction gate, `0x801D1E60..0x801D1F7C`)
pub fn rot_blocks(status: u16, cmd: Command) -> bool {
    let bit = match cmd {
        Command::Left => 0x08,
        Command::Right => 0x10,
        Command::Up | Command::Down => 0x20,
    };
    status & bit != 0
}

/// The cue a Rot-blocked direction fires (`FUN_8004FCC8(0x23)`).
pub const ROT_REFUSED_CUE: u16 = 0x23;

/// Base per-press cost of a favored-class direction command (`0x1E`).
pub const FAVORED_COST: u16 = 0x1E;

/// Disc-free fallback AP pool - the pinned input bar maps `x 0..128` at a
/// 100-AP pool, so 100 keeps the bar geometry meaningful without an AGL.
pub const DEFAULT_POOL: u16 = 100;

/// Rows per page of the Triangle arts-list window (retail draws five,
/// `y = 36 + 30n`).
pub const ARTS_LIST_ROWS_PER_PAGE: usize = 5;

/// Per-frame, edge-triggered pad bundle for the input session.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ArtsCommandPad {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    /// Confirm (Cross).
    pub cross: bool,
    /// Cancel / back (Circle).
    pub circle: bool,
    /// Arts-list toggle (Triangle).
    pub triangle: bool,
    /// A direction sits in the pad pump's 32-vsync held window
    /// (`_DAT_8007B938`), so the flow's next pass reads it as a press. The
    /// exhausted-pool scan waits for a pass with no direction in `s2`; a
    /// host that runs the session between passes raises this so a held
    /// direction keeps the entry open, as retail's does.
    pub window_dirs: bool,
}

/// Sub-phase of the input session.
#[derive(Debug, Clone)]
pub enum ArtsInputPhase {
    /// Accepting directional presses (retail `0x50`).
    Entering,
    /// Retail's target cursor `0x5A` before its first press, the committed
    /// bar up: Left / Right step the cursor (and raise the picker), Up /
    /// Down under the directional entry and the confirm commit on the
    /// member's current target, the cancel returns to the entry
    /// ([`ArtsCommandInputSession::input`]). The battle host raises the
    /// picker on the frame the entry ends
    /// ([`ArtsCommandInputSession::raise_cursor`]), as retail does, so a
    /// battle session passes through it within the frame; the Muscle Dome's
    /// one-opponent flow keeps it.
    Review,
    /// Picking the art's target (retail's `0x5A` target cursor, with the
    /// committed bar still up).
    Targeting { picker: TargetPickerSession },
    /// Resolved: run the entered sequence against the target.
    Confirmed {
        target_row: CursorRow,
        target_slot: u8,
    },
    /// Backed out with an empty buffer - the command menu reopens.
    Aborted,
}

/// One party member's per-press arts entry, driven a frame at a time.
#[derive(Debug, Clone)]
pub struct ArtsCommandInputSession {
    /// Actor-table index of the acting party member.
    pub actor: u8,
    /// Party-row index (0..=2).
    pub party_slot: u8,
    /// Seeded AP pool (retail `ctx+0x6DC` seed = actor AGL `+0x154`).
    pub pool_max: u16,
    /// Remaining AP.
    pub pool: u16,
    /// Per-direction press cost, indexed `Command::as_byte() - 1`
    /// (Left, Right, Down, Up). Left is action `0x0C` - the **arm**
    /// command whose cost carries the weapon-specialty byte; the other
    /// three stay at [`FAVORED_COST`] in retail.
    pub costs: [u16; 4],
    /// Entered command bytes (`Command::as_byte()` values, in order).
    pub buffer: Vec<u8>,
    /// Cost paid per entered command (drives the pennant x seats:
    /// slot `n` sits at `7 + spent-before`).
    pub spent: Vec<u16>,
    /// Pages available to the Triangle arts list (0 = the toggle is
    /// inert, retail's no-learned-art case).
    pub list_pages: u8,
    /// Open arts-list page (`None` = closed).
    pub list_page: Option<u8>,
    /// The page the list window draws: the pager's row offset
    /// `_DAT_8007B458` over five rows. The pager writes it on every open and
    /// page step and leaves it on close (`FUN_801D3748`), so a window
    /// sliding out after the list closed still shows the page it closed on.
    pub list_row_page: u8,
    /// The character's learned-arts count (`record[+0x185]`, the byte
    /// `FUN_801D3748` reads at `0x80084140 + char * 0x414 + 0x74D`), when the
    /// host supplies it. `Some` routes Triangle through the retail pager
    /// ([`arts_list_pager`]); `None` keeps the plain page cycle over
    /// [`Self::list_pages`].
    pub list_rows: Option<u8>,
    /// Expansion-pack art rows listed after [`Self::list_rows`]
    /// ([`arts_list_pager_ext`]); `0` is the retail list.
    pub pack_rows: u8,
    /// The list window's slide counter `0x801F4E0A`, `0..=`[`ARTS_LIST_SLIDE_MAX`]
    /// ([`Self::step_list_slide`]): the window's `x` is
    /// `slide * 160 / 12 - 146`, off-screen at `0` and seated at `14`.
    pub list_slide: u8,
    /// The closed list's caption latch `0x801F4E08`
    /// ([`legaia_engine_battle_vm::arts_list_driver`]): set the first frame
    /// the closed list sits in the entry with a learned art, cleared when the
    /// pager opens the list. While set, `View Hyper Arts list` is up - also
    /// through the slide-out of a list the entry left on screen.
    pub list_caption_latch: u8,
    /// The character's saved auto command string, loaded when the entry
    /// opened (`FUN_801DA34C` at `0x801D1734`, beside the `0x50` phase
    /// store), as `Command::as_byte()` values. Empty when the record held
    /// none. The first accepted direction press wipes it - `FUN_801D388C`
    /// case `0xB` zeroes the sixteen queue bytes when the committed count
    /// is `0` (`0x801D3BE4..0x801D3C24`) - and so does the review's cancel.
    pub preseed: Vec<u8>,
    /// AP each [`Self::preseed`] command would cost, parallel to it - the
    /// pennant seats of the preseeded bar ([`Self::bar_spent`]).
    pub preseed_spent: Vec<u16>,
    /// Set when the confirm on an empty entry took [`Self::preseed`] as the
    /// turn's string (`0x801D1FA0..0x801D2044`). The resolved session then
    /// commits the preseed rather than [`Self::buffer`].
    pub replay: bool,
    /// Committed pennants still gliding from their chip to the bar, as
    /// `(slot, elapsed frames)`: case `0xB` spawns each one on a
    /// [`PENNANT_GLIDE_FRAMES`]-frame glide and `FUN_801D9BBC` steps it once
    /// a frame. One step per [`Self::input`] call, which every host makes
    /// once a frame while the entry is up.
    pub pennant_glides: Vec<(usize, u8)>,
    /// The committed pennants' retreat, while it runs: the entry's restart
    /// (case `0x26`) and the review's return to the entry (case `0xF`)
    /// re-spawn every committed pennant in mode `1` under the glide flag `0`
    /// (`0x801D52E4..0x801D5340`), so they slide off the bottom over
    /// [`CHIP_SLIDE_FRAMES`] without gating the pass
    /// ([`PennantRetreat`]).
    pub pennant_retreat: Option<PennantRetreat>,
    /// The direction chips' slide-in, elapsed frames, while it runs: the
    /// entry screen's step `9` opens the four chip records in mode `0`
    /// (spawn on seat A, glide to seat B) over `ctx[+0x1C]` frames, and the
    /// review's return to the entry (step `0xF`) does the same.
    pub chip_slide: Option<u8>,
    /// The entry screen's exit, elapsed frames, while it runs: the entry's
    /// end into `0x5A` (step `0xC`) re-spawns the four chip records and the
    /// AP plate (`0x52`) in mode `1`, so they glide from seat B back to seat
    /// A - the chips off the right edge, the plate from `x = 208` to `328` -
    /// over `ctx[+0x1C]` frames.
    pub chip_exit: Option<u8>,
    /// The AP plate's return, elapsed frames, while it runs: the review's
    /// cancel back to the entry (step `0xF`) spawns the plate in mode `0`,
    /// gliding in from `x = 328` to `208` beside the chips' slide-in.
    pub plate_return: Option<u8>,
    /// The enemy row the member targets now (`+0x1DD`, a monster seat), where
    /// the `0x5A` cursor stands before its first step. The host seats it
    /// each frame; `None` leaves the picker on its first live row.
    pub target_seat: Option<u8>,
    /// The cross-button entry option: Up / Down commit the `0x5A` cursor
    /// only under the directional entry (`0x801D226C..0x801D228C`). The host
    /// sets it each frame.
    pub cross_entry: bool,
    /// Frames run of the records a cursor step re-spawns: a step that moved
    /// calls `FUN_801D388C(0xD)` (`0x801D2218` / `0x801D2264`), which clears
    /// the glide flag `ctx[+0x1B]` (`0x801D3DE8`) before its tail spawns
    /// records `0x29` / `0x2A` in mode `0` over `ctx[+0x1C] = 0x10` frames, so
    /// they glide without gating the pass but hold the cursor's cancel
    /// behind the live-glide scan, as a pennant's glide does.
    pub cursor_glide: Option<u8>,
    pub phase: ArtsInputPhase,
}

/// The committed pennants sliding off the bar after a restart or a review
/// cancel wiped them: the commands and costs they had (the queue is already
/// clear) and the frames the slide has run.
///
/// Case `0xF`'s tail (`0x801D52E4..0x801D5334`, case `0x26` falls into it)
/// rewrites each pennant record `0x20 + k`'s seat A to its own seat B's `x`
/// and `y = 0xE8` (`li s1,0xe8` / `sh s1,0x4(v0)` / `sh v1,0x2(v0)`) and
/// re-spawns it in mode `1`: on the bar seat, gliding straight down to seat
/// A over `ctx[+0x1C] = 0x10` frames, where it rests below the 228-line
/// display. A PCSX-Redux run from `arts_bar_ideal_noa_fangs` (Up, then
/// Circle once the pennant had landed) logged the pennant's handle from
/// `(16, 190)` to `(16, 230)` in steps of `40 * elapsed / 16` and its glide
/// record `0x10` long under flag `0`; the frame shot at the end shows no
/// pennant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PennantRetreat {
    /// Frames run, `0..CHIP_SLIDE_FRAMES`.
    pub elapsed: u8,
    /// The wiped commands, as [`ArtsCommandInputSession::buffer`] held them.
    pub commands: Vec<u8>,
    /// Their costs, as [`ArtsCommandInputSession::spent`] held them.
    pub spent: Vec<u16>,
}

/// Frames the direction chips slide in over: the glide count `ctx[+0x1C]`,
/// which the round reset `FUN_801D88CC` seeds to `0x10` and only the pennant
/// spawn overrides.
pub const CHIP_SLIDE_FRAMES: u8 = 0x10;

/// The AP plate's seat A `x` (placement record `0x52`), off the right edge:
/// where step `1` spawns it and step `0xC` sends it.
pub const AP_PLATE_SEAT_A_X: i32 = 328;
/// The AP plate's seat B `x`, its rest seat beside the input bar.
pub const AP_PLATE_SEAT_B_X: i32 = 208;

/// Frames a committed pennant glides from its pressed chip to its bar seat:
/// case `0xB` stamps the glide count `ctx[+0x1C] = 0x18` and mode
/// `ctx[+0x1B] = 0` for the spawn (`li v0,0x18` / `sb zero,0xa(s4)` /
/// `sb v0,0xb(s4)` at `0x801D3D3C..0x801D3D48`), which `FUN_801D8DE8` hands
/// `FUN_801DB7B0` as the record's total, and restores `1` / `0x10` after
/// (`0x801D3D4C..0x801D3D5C`).
pub const PENNANT_GLIDE_FRAMES: u8 = 0x18;

/// Outcome of a resolved session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtsInputResolution {
    /// Begin confirmed against a target: execute the entered sequence.
    Confirmed {
        target_row: CursorRow,
        target_slot: u8,
    },
    /// Backed out; the live loop reopens the command menu.
    Aborted,
}

/// One Triangle press on the battle arts list, as `FUN_801D3748` steps it:
/// the page a press leaves open (`None` = closed), given the page open before
/// it and the character's learned-arts count.
///
/// Retail keeps the page as a row offset in `_DAT_8007B458` and the open bit
/// in `0x801F4E09`. With no learned art the press does nothing
/// (`beqz v1` at `0x801D3794`). A closed list opens on the first page
/// (`0x801D3848..0x801D3878`). An open one steps to the second page only from
/// the first and only with six or more arts (`sltiu v1, 6`), to the third
/// only from the second and only with eleven or more (`sltiu v0, 0xB`), and
/// any other press closes it - so retail shows at most three pages of five,
/// however many arts are learned.
///
/// The retail form of [`arts_list_pager_ext`], which is the one the command
/// input steps (and where the port anchor sits).
pub fn arts_list_pager(open: Option<u8>, learned: u8) -> Option<u8> {
    arts_list_pager_ext(open, learned, 0)
}

/// [`arts_list_pager`] with `extra` expansion-pack rows listed after the
/// record's `learned` arts: an engine extension. With `extra == 0` it is the
/// retail pager exactly; otherwise the pages run on past the third while
/// rows remain, so a pack's arts after a full retail list still show.
///
/// PORT: overlay_battle_action_0898_801d3748
pub fn arts_list_pager_ext(open: Option<u8>, learned: u8, extra: u8) -> Option<u8> {
    if extra > 0 {
        let total = usize::from(learned) + usize::from(extra);
        return match open {
            None => Some(0),
            Some(p) if total > (usize::from(p) + 1) * 5 => Some(p + 1),
            Some(_) => None,
        };
    }
    retail_pager(open, learned)
}

fn retail_pager(open: Option<u8>, learned: u8) -> Option<u8> {
    if learned == 0 {
        return open;
    }
    match open {
        None => Some(0),
        Some(0) if learned >= 6 => Some(1),
        Some(1) if learned >= 11 => Some(2),
        Some(_) => None,
    }
}

/// One row of the Triangle arts list's open page, as the list renderer
/// `FUN_80034358` (SCUS) draws it out of the arts-name table record
/// (`DAT_80075EC4`, keyed on `[character, art id]`) for a learned id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtsListRow {
    /// The record's `+0xC` name string, substitutions spliced in and the
    /// `0xCF XX` ink escapes kept.
    pub name: Vec<u8>,
    /// The AP the row shows: record `+2`, halved under the character
    /// record's `+0xF8` bit `0x800` (`srl s0,s0,1` at `0x800344E8`).
    pub ap: u8,
    /// The record's `+8` command-glyph entries, `0xFF XX` ink markers kept.
    pub glyphs: Vec<[u8; 2]>,
}

/// The list window's slide counter at rest, seated (`sltiu v0,v0,0xd` /
/// `li v0,0xc` at `0x801D34A0..0x801D34B4`).
pub const ARTS_LIST_SLIDE_MAX: u8 = 12;

/// The Triangle list window once its entry session has ended: the text
/// node stays registered, and the arts-list driver `FUN_801D3444` (called
/// every frame of the command flow, `0x801D0B24`) keeps draining its slide
/// counter outside the entry state `0x50` until it reaches `0`, so a list
/// left open slides out across the target cursor and into the round rather
/// than vanishing with the entry. A caption the closed list latched in the
/// entry stays up until the window is gone. The next entry's registration
/// (`FUN_801DBB8C`) resets the counter, ending it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArtsListWindow {
    /// The party actor whose learned list the window shows.
    pub actor: u8,
    /// The pager's row page ([`ArtsCommandInputSession::list_row_page`]).
    pub row_page: u8,
    /// The slide counter `0x801F4E0A`.
    pub slide: u8,
    /// The caption latch `0x801F4E08`
    /// ([`ArtsCommandInputSession::list_caption_latch`]).
    pub latch: u8,
}

impl ArtsListWindow {
    /// The window a finished session leaves on screen, `None` when it was
    /// already off-screen.
    pub fn left_by(s: &ArtsCommandInputSession) -> Option<Self> {
        s.list_window().map(|(row_page, slide)| Self {
            actor: s.actor,
            row_page,
            slide,
            latch: s.list_caption_latch,
        })
    }

    /// One battle frame of `frame_step` vsyncs outside the entry: drain by
    /// the step. `false` once the window is off-screen.
    ///
    /// PORT: overlay_battle_action_0898_801d3444 (the drain arm,
    /// `0x801D34B8..0x801D34E4`, through the shared driver kernel)
    pub fn step(&mut self, frame_step: u8) -> bool {
        let mut d = ArtsListDriver {
            flags: ARTS_LIST_REGISTERED,
            slide: self.slide,
            latch: self.latch,
        };
        d.tick(&ArtsListDriverInputs {
            entering: false,
            frame_step,
            learned: 0,
            row_offset: u32::from(self.row_page) * 5,
        });
        self.slide = d.slide;
        self.latch = d.latch;
        self.slide > 0
    }

    /// The caption the driver keeps up while the window slides out: the
    /// closed list's `View Hyper Arts list`, when it latched in the entry.
    pub fn caption(&self) -> Option<ArtsListDriverCaption> {
        (self.latch != 0).then_some(ArtsListDriverCaption::HyperArtsList)
    }
}

impl ArtsCommandInputSession {
    /// The list window while it is on screen: `(row page, slide)`, `None`
    /// at slide `0` (the window's `x` is `-146` there and its right edge
    /// `-8`, so nothing of it shows). The window outlives the open bit: it
    /// slides out on the page it closed on.
    pub fn list_window(&self) -> Option<(u8, u8)> {
        (self.list_slide > 0).then_some((self.list_row_page, self.list_slide))
    }

    /// Step the Triangle list window's slide one battle frame of
    /// `frame_step` vsyncs, as the arts-list driver `FUN_801D3444` does after
    /// the frame's input
    /// ([`legaia_engine_battle_vm::arts_list_driver::ArtsListDriver::tick`]):
    /// the counter climbs by the frame step (`DAT_1F800393`) while the list
    /// is open in the entry state `0x50` and drains by it otherwise, clamped
    /// to `0..=12`. Drained outside the entry, the driver clears the list
    /// bits `0x801F4E09` (`0x801D3528..0x801D3554`), so the list is closed
    /// and a return to the entry does not reopen it. `frame_step == 0` (a
    /// tick between two battle passes) holds. The closed caption's latch
    /// follows the driver too ([`Self::list_caption`]).
    ///
    /// PORT: overlay_battle_action_0898_801d3444 (the slide counter)
    pub fn step_list_slide(&mut self, frame_step: u8) {
        let entering = matches!(self.phase, ArtsInputPhase::Entering);
        let mut d = ArtsListDriver {
            flags: ARTS_LIST_REGISTERED
                | if self.list_page.is_some() {
                    ARTS_LIST_OPEN
                } else {
                    0
                },
            slide: self.list_slide,
            latch: self.list_caption_latch,
        };
        d.tick(&ArtsListDriverInputs {
            entering,
            frame_step,
            learned: self.list_learned(),
            row_offset: u32::from(self.list_row_page) * 5,
        });
        self.list_slide = d.slide.min(ARTS_LIST_SLIDE_MAX);
        self.list_caption_latch = d.latch;
        if d.flags & ARTS_LIST_OPEN == 0 {
            self.list_page = None;
        }
    }

    /// The learned count the driver tests (`record[+0x185]`): the host's
    /// count with any pack rows, else the page count's full pages.
    fn list_learned(&self) -> u8 {
        match self.list_rows {
            Some(l) => l.saturating_add(self.pack_rows),
            None => self.list_pages.saturating_mul(5),
        }
    }

    /// The help caption the driver drew on the last
    /// [`Self::step_list_slide`], read off the same kernel without stepping
    /// it.
    pub fn list_caption(&self) -> Option<ArtsListDriverCaption> {
        let mut d = ArtsListDriver {
            flags: ARTS_LIST_REGISTERED
                | if self.list_page.is_some() {
                    ARTS_LIST_OPEN
                } else {
                    0
                },
            slide: self.list_slide,
            latch: self.list_caption_latch,
        };
        let entering = matches!(self.phase, ArtsInputPhase::Entering);
        d.tick(&ArtsListDriverInputs {
            entering,
            frame_step: 0,
            learned: self.list_learned(),
            row_offset: u32::from(self.list_row_page) * 5,
        })
        .and_then(|f| f.caption)
    }

    /// The entry with the retail pager over `learned` arts
    /// ([`Self::list_rows`]); the page count follows the pager's three-page
    /// cap.
    pub fn with_list_rows(mut self, learned: u8) -> Self {
        self.list_rows = Some(learned);
        self.list_pages = match learned {
            0 => 0,
            1..=5 => 1,
            6..=10 => 2,
            _ => 3,
        };
        self
    }

    /// [`Self::with_list_rows`] with `pack` expansion-pack art rows after
    /// the `learned` ones: the pages cover every row (an engine extension;
    /// `pack == 0` is [`Self::with_list_rows`]).
    pub fn with_list_rows_and_pack(mut self, learned: u8, pack: u8) -> Self {
        if pack == 0 {
            return self.with_list_rows(learned);
        }
        self.list_rows = Some(learned);
        self.pack_rows = pack;
        self.list_pages = (usize::from(learned) + usize::from(pack))
            .div_ceil(5)
            .min(usize::from(u8::MAX)) as u8;
        self
    }

    /// Open a fresh entry. `pool` seeds both the live pool and its
    /// maximum; `costs` are the four per-direction press costs
    /// (Left / Right / Down / Up); `list_pages` sizes the Triangle list.
    pub fn new(actor: u8, party_slot: u8, pool: u16, costs: [u16; 4], list_pages: u8) -> Self {
        Self {
            actor,
            party_slot,
            pool_max: pool,
            pool,
            costs,
            buffer: Vec::new(),
            spent: Vec::new(),
            list_pages,
            list_page: None,
            list_row_page: 0,
            list_rows: None,
            pack_rows: 0,
            list_slide: 0,
            list_caption_latch: 0,
            preseed: Vec::new(),
            preseed_spent: Vec::new(),
            replay: false,
            pennant_glides: Vec::new(),
            pennant_retreat: None,
            chip_slide: Some(0),
            chip_exit: None,
            plate_return: None,
            target_seat: None,
            cross_entry: false,
            cursor_glide: None,
            phase: ArtsInputPhase::Entering,
        }
    }

    /// The entry with the character's auto command string preseeded
    /// ([`Self::preseed`]).
    ///
    /// The gauge build that opens the entry (`FUN_801D388C` case `0x2C`,
    /// `0x801D4DC8..0x801D5070`) walks the preseeded window when its first
    /// byte is non-zero: from a pool seeded off `+0x154` it draws one
    /// pennant per command (window `0x20 + i` through `FUN_801D8DE8`, its
    /// chip's word `+ 6`, seated `cost` further right each time) and debits
    /// the command's cost, and at the first command the remaining pool
    /// cannot pay (`slt` at `0x801D4E90`) it zeroes that byte
    /// (`sb zero,0x1df(a1)` at `0x801D4DC4`) and stops - so the string
    /// keeps only the prefix one full pool affords, for the bar and for a
    /// replay alike. The pool and the pennant seat are then reset to the
    /// full gauge (`0x801D503C..0x801D5068`): drawing the preseed charges
    /// nothing.
    pub fn with_preseed(mut self, mut preseed: Vec<u8>) -> Self {
        let mut pool = self.pool_max;
        let mut spent = Vec::with_capacity(preseed.len());
        for &b in &preseed {
            let cost = Command::from_byte(b).map_or(u16::MAX, |c| self.cost_of(c));
            if cost > pool {
                break;
            }
            pool -= cost;
            spent.push(cost);
        }
        preseed.truncate(spent.len());
        self.preseed = preseed;
        self.preseed_spent = spent;
        self
    }

    /// Drop the preseeded string (and its pennants).
    fn clear_preseed(&mut self) {
        self.preseed.clear();
        self.preseed_spent.clear();
    }

    /// The commands the pennant bar shows: the entered buffer, or - while
    /// nothing is entered - the preseeded string the gauge build drew. The
    /// first press closes those pennants with the wipe (case `0xB`'s count-`0`
    /// arm retires the bar's text windows, kinds `5..=0xD`, at
    /// `0x801D3C2C..0x801D3C94`).
    pub fn bar_commands(&self) -> &[u8] {
        if self.buffer.is_empty() {
            &self.preseed
        } else {
            &self.buffer
        }
    }

    /// AP per [`Self::bar_commands`] entry - the pennant seats and widths.
    pub fn bar_spent(&self) -> &[u16] {
        if self.buffer.is_empty() {
            &self.preseed_spent
        } else {
            &self.spent
        }
    }

    /// The command string a resolved session commits: the replayed preseed
    /// when the entry was confirmed empty, else the entered buffer.
    pub fn committed_string(&self) -> &[u8] {
        if self.replay {
            &self.preseed
        } else {
            &self.buffer
        }
    }

    /// `true` while at least one direction command is still affordable.
    /// The moment this goes false the entry auto-ends (retail
    /// `0x50 -> 0x5A` on the exhausting press).
    pub fn any_affordable(&self) -> bool {
        self.costs.iter().any(|&c| c <= self.pool)
    }

    /// Cost of one direction press (the retail `+0x74` byte for that
    /// command).
    pub fn cost_of(&self, cmd: Command) -> u16 {
        self.costs[(cmd.as_byte() - 1) as usize]
    }

    /// The resolved execution / abort, or `None` while still entering.
    pub fn resolved(&self) -> Option<ArtsInputResolution> {
        match &self.phase {
            ArtsInputPhase::Confirmed {
                target_row,
                target_slot,
            } => Some(ArtsInputResolution::Confirmed {
                target_row: *target_row,
                target_slot: *target_slot,
            }),
            ArtsInputPhase::Aborted => Some(ArtsInputResolution::Aborted),
            _ => None,
        }
    }

    /// The active target picker, while one is open.
    pub fn picker(&self) -> Option<&TargetPickerSession> {
        match &self.phase {
            ArtsInputPhase::Targeting { picker } => Some(picker),
            _ => None,
        }
    }

    /// One pass of `FUN_801D9BBC` over the entry's own records: every
    /// gliding pennant steps one frame (the step that reaches the total
    /// snaps it home and frees the handle), and so do the chips' slide-in.
    ///
    /// The stepper runs ahead of the menu SM's gate (`jal 0x801D9BBC` at
    /// `0x801D0B2C`), so it walks these records on the passes the gate
    /// holds too: the chips step 9 / `0x2C` spawn slide in **during** the
    /// edge's hold, and land as it opens. [`Self::input`] runs it first; a
    /// battle pass the gate holds runs it alone. Stepped only on dispatched
    /// passes, the chips sat on seat A, off screen, for the whole hold and
    /// slid in only after it, leaving the D-pad glyph alone between the two
    /// clusters (#626).
    ///
    /// PORT: FUN_801d9bbc (the pennant and chip handles' per-frame step)
    pub fn step_glides(&mut self) {
        self.pennant_glides.retain_mut(|g| {
            g.1 = g.1.saturating_add(1);
            g.1 < PENNANT_GLIDE_FRAMES
        });
        self.cursor_glide = self
            .cursor_glide
            .map(|e| e.saturating_add(1))
            .filter(|&e| e < CHIP_SLIDE_FRAMES);
        if let Some(r) = self.pennant_retreat.as_mut() {
            r.elapsed = r.elapsed.saturating_add(1);
            if r.elapsed >= CHIP_SLIDE_FRAMES {
                self.pennant_retreat = None;
            }
        }
        self.chip_slide = self
            .chip_slide
            .map(|e| e.saturating_add(1))
            .filter(|&e| e < CHIP_SLIDE_FRAMES);
        self.chip_exit = self
            .chip_exit
            .map(|e| e.saturating_add(1))
            .filter(|&e| e < CHIP_SLIDE_FRAMES);
        self.plate_return = self
            .plate_return
            .map(|e| e.saturating_add(1))
            .filter(|&e| e < CHIP_SLIDE_FRAMES);
    }

    /// The entry's end into `0x5A` (`FUN_801D388C` step `0xC`): the chips and
    /// the AP plate glide out from where they stand.
    ///
    /// PORT: FUN_801D388C (step `0xC`'s record list: chips `0x1B..0x1E` and the plate `0x52` in mode `1`)
    fn leave_entry(&mut self) {
        self.chip_slide = None;
        self.plate_return = None;
        self.chip_exit = Some(0);
        self.phase = ArtsInputPhase::Review;
    }

    /// The AP plate's horizontal offset from its rest seat `x = 208` this
    /// frame: `FUN_801D9BBC`'s linear step toward `328` while the entry's
    /// exit runs, back from `328` while the review's cancel returns it, `120`
    /// (off the right edge) on the `0x5A` surfaces once the exit has landed,
    /// and `0` in the entry.
    pub fn plate_dx(&self) -> i32 {
        const OUT: i32 = AP_PLATE_SEAT_A_X - AP_PLATE_SEAT_B_X;
        let total = i32::from(CHIP_SLIDE_FRAMES);
        if let Some(e) = self.chip_exit {
            return OUT * i32::from(e) / total;
        }
        if let Some(e) = self.plate_return {
            return OUT + (-OUT) * i32::from(e) / total;
        }
        match self.phase {
            ArtsInputPhase::Review | ArtsInputPhase::Targeting { .. } => OUT,
            _ => 0,
        }
    }

    /// Whether a pennant glide the stepper does not gate on is still in
    /// flight. Their records carry the glide flag `0`, so `FUN_801D9BBC`
    /// returns `0` over them and the pass runs, but the pre-dispatch scan of
    /// the glide table (`0x801D0C64..0x801D0C80`) finds them live and leaves
    /// `s4 = 0`, and the entry's and the review's cancels sit behind
    /// `beq s4,zero` (`0x801D20E4`, `0x801D2304`).
    ///
    /// PORT: FUN_801D0748 (`0x801D0C64..0x801D0C80`, `0x801D20E4`, `0x801D2304`)
    pub fn cancel_held(&self) -> bool {
        !self.pennant_glides.is_empty()
            || self.pennant_retreat.is_some()
            || self.cursor_glide.is_some()
    }

    /// The committed pennants slide off the bar (cases `0x26` / `0xF` with a
    /// non-zero count, `0x801D52E4..0x801D5334`), before the queue is wiped.
    fn retreat_pennants(&mut self) {
        self.pennant_glides.clear();
        let commands = self.committed_string().to_vec();
        let spent = if self.replay {
            self.preseed_spent.clone()
        } else {
            self.spent.clone()
        };
        self.pennant_retreat = (!commands.is_empty()).then_some(PennantRetreat {
            elapsed: 0,
            commands,
            spent,
        });
    }

    /// One pass of retail's target cursor `0x5A` on the raised picker: Right,
    /// then Left, each stepping the ring and ending the pass only when the
    /// cursor moved (`0x801D21D4..0x801D2264`); then Up or Down, which commit
    /// under the directional entry with no side direction held
    /// (`0x801D226C..0x801D228C`); then the confirm mask; then the cancel,
    /// which returns to the entry ([`Self::cancel_to_entry`]) behind the
    /// live-glide scan (`0x801D2304`).
    ///
    /// PORT: FUN_801D0748 (`0x801D21CC..0x801D2304`, the arts target cursor)
    fn cursor_input(&mut self, ev: ArtsCommandPad) {
        let ArtsInputPhase::Targeting { mut picker } =
            std::mem::replace(&mut self.phase, ArtsInputPhase::Aborted)
        else {
            return;
        };
        let press = |right: bool, left: bool, cross: bool| PickerInput {
            up: false,
            down: false,
            left,
            right,
            cross,
            circle: false,
        };
        let at = picker.state();
        if ev.right {
            picker.input(press(true, false, false));
        }
        if picker.state() == at && ev.left {
            picker.input(press(false, true, false));
        }
        if picker.state() != at {
            self.cursor_glide = Some(0);
        }
        if picker.state() == at {
            let vertical = !self.cross_entry && (ev.up || ev.down) && !(ev.left || ev.right);
            if vertical || ev.cross {
                picker.input(press(false, false, true));
            } else if ev.circle {
                if self.cancel_held() {
                    self.phase = ArtsInputPhase::Targeting { picker };
                } else {
                    self.cancel_to_entry();
                }
                return;
            }
        }
        self.phase = match picker.outcome() {
            Some(PickerOutcome::Single { slot, row }) => ArtsInputPhase::Confirmed {
                target_row: row,
                target_slot: slot,
            },
            Some(PickerOutcome::Sweep { row }) => ArtsInputPhase::Confirmed {
                target_row: row,
                target_slot: 0,
            },
            Some(PickerOutcome::NoCandidates) => ArtsInputPhase::Aborted,
            _ => ArtsInputPhase::Targeting { picker },
        };
    }

    /// Raise the `0x5A` target cursor over an ended entry ([`ArtsInputPhase::Review`]),
    /// standing on the member's current target [`Self::target_seat`]. A
    /// no-op in any other phase.
    ///
    /// Every exit from the entry into `0x5A` (the auto-end and the confirm,
    /// `0x801D20AC..0x801D20C8`; the replay, `0x801D2024..0x801D2040`)
    /// calls `FUN_801D388C(0xC)`, the step that arms the camera's case `1`
    /// on the target and slides the target plaque in, then the ring builder
    /// `FUN_801D8A88` from `+0x1DD`, on the pass the flow byte changes. So
    /// the cursor, its plaque and the camera are up before the first press;
    /// the battle host raises it the frame the entry ends. With no live
    /// monster to stand on the session stays in the review, whose first
    /// press resolves it.
    ///
    /// PORT: FUN_801D0748 (`0x801D20AC..0x801D20C8`, the entry's `0x5A` raise)
    pub fn raise_cursor(&mut self, party: [SlotState; 3], monsters: [SlotState; 5]) {
        if !matches!(self.phase, ArtsInputPhase::Review) {
            return;
        }
        let picker = self.seated_picker(party, monsters);
        if !matches!(picker.outcome(), Some(PickerOutcome::NoCandidates)) {
            self.phase = Self::picker_phase(picker);
        }
    }

    /// A single-enemy picker standing on [`Self::target_seat`].
    fn seated_picker(
        &self,
        party: [SlotState; 3],
        monsters: [SlotState; 5],
    ) -> TargetPickerSession {
        let mut picker =
            TargetPickerSession::new(TargetKind::SingleEnemy, self.party_slot, party, monsters);
        if let Some(seat) = self.target_seat {
            picker.seat_cursor(CursorRow::Enemy, seat);
        }
        picker
    }

    /// The phase a fresh picker leaves the session in.
    fn picker_phase(picker: TargetPickerSession) -> ArtsInputPhase {
        match picker.outcome() {
            Some(PickerOutcome::Single { slot, row }) => ArtsInputPhase::Confirmed {
                target_row: row,
                target_slot: slot,
            },
            Some(PickerOutcome::Sweep { row }) => ArtsInputPhase::Confirmed {
                target_row: row,
                target_slot: 0,
            },
            Some(PickerOutcome::NoCandidates) => ArtsInputPhase::Aborted,
            _ => ArtsInputPhase::Targeting { picker },
        }
    }

    /// Retail's `0x5A` cancel (`0x801D2304..0x801D23DC`): wipe the sixteen
    /// queue bytes and, for an entry opened from the arts input, return to
    /// it (`0x50`, case `0xF`), the committed pennants sliding off. The wipe
    /// takes a replayed preseed with it; step `0xF` re-opens the chips in
    /// mode `0`.
    ///
    /// PORT: FUN_801D0748 (`0x801D2304..0x801D23DC`, the target cursor's cancel)
    fn cancel_to_entry(&mut self) {
        self.retreat_pennants();
        self.clear_preseed();
        self.replay = false;
        self.buffer.clear();
        self.spent.clear();
        self.pool = self.pool_max;
        self.phase = ArtsInputPhase::Entering;
        self.chip_slide = Some(0);
        self.chip_exit = None;
        self.plate_return = Some(0);
    }

    /// Advance one frame. `party` / `monsters` describe slot occupancy for
    /// the Begin target picker. A no-op once the session has resolved.
    pub fn input(&mut self, ev: ArtsCommandPad, party: [SlotState; 3], monsters: [SlotState; 5]) {
        self.step_glides();
        // Triangle cycles the learned-arts list in the entry phases
        // (closed -> page 0 -> .. -> last page -> closed); inert with no
        // pages, matching retail's no-learned-art case.
        if ev.triangle
            && self.list_pages > 0
            && matches!(
                self.phase,
                ArtsInputPhase::Entering | ArtsInputPhase::Review
            )
        {
            let was_closed = self.list_page.is_none();
            self.list_page = match self.list_rows {
                Some(rows) => arts_list_pager_ext(self.list_page, rows, self.pack_rows),
                None => match self.list_page {
                    None => Some(0),
                    Some(p) if p + 1 < self.list_pages => Some(p + 1),
                    Some(_) => None,
                },
            };
            if let Some(p) = self.list_page {
                self.list_row_page = p;
            }
            if was_closed && self.list_page.is_some() {
                // Opening clears the closed caption's latch (`0x801D3868`).
                self.list_caption_latch = 0;
            }
            return;
        }
        match std::mem::replace(&mut self.phase, ArtsInputPhase::Aborted) {
            ArtsInputPhase::Entering => {
                // The four tests store over one another in the order Left,
                // Up, Down, Right (`0x801D1E60..0x801D1F74`), so the last wins
                // when two edges share a frame.
                let dir = if ev.right {
                    Some(Command::Right)
                } else if ev.down {
                    Some(Command::Down)
                } else if ev.up {
                    Some(Command::Up)
                } else if ev.left {
                    Some(Command::Left)
                } else {
                    None
                };
                if let Some(cmd) = dir {
                    // The first press of an entry wipes the preseeded string
                    // (case `0xB`'s count-`0` arm zeroes all sixteen queue
                    // bytes before the affordability test).
                    if self.buffer.is_empty() {
                        self.clear_preseed();
                    }
                    let cost = self.cost_of(cmd);
                    if cost <= self.pool {
                        self.pool -= cost;
                        self.buffer.push(cmd.as_byte());
                        self.spent.push(cost);
                        self.pennant_glides.push((self.buffer.len() - 1, 0));
                    }
                    // A pass with a direction ends at the press: case `0xB`
                    // returns through `0x801D1F98` (`j 0x801d20d4`), ahead of
                    // the pool scan, so the exhausted entry ends on the next
                    // pass that carries no direction (below).
                    self.phase = ArtsInputPhase::Entering;
                } else if !self.buffer.is_empty() && !self.any_affordable() && !ev.window_dirs {
                    // Auto-end (retail 0x50 -> 0x5A: the entry ends by
                    // itself, no confirm). The scan `0x801D2054..0x801D2078`
                    // leaves `s0 = 4` when no cost fits the pool, and its
                    // verdict is read behind the committed count
                    // (`801d2084 beq v0,zero,801d20e4`, `801d208c bne s0,zero`):
                    // a pool that cannot pay the first command stays in
                    // entry, with cancel the way out. It runs ahead of the
                    // confirm and cancel tests, so neither is read on the
                    // pass it fires. A direction in the held window carries
                    // into the next pass, so no scan runs before it.
                    self.leave_entry();
                } else if ev.cross && self.buffer.is_empty() && !self.preseed.is_empty() {
                    // **Replay.** With nothing entered and a preseeded string
                    // in the window, the confirm mask takes that string as
                    // the turn (`0x801D1FA0..0x801D2044`): gated on the
                    // staging byte `DAT_8007BD04`, a zero committed count and
                    // a non-zero `+0x1DF[0]`, it measures the string, stores
                    // its length as the count (`0x801D2028`) and enters
                    // `0x5A` through `FUN_801D388C` case `0xC`, exactly as a
                    // typed confirm does. **No press is charged**: case `0xB`
                    // never runs, so the entry pool `ctx+0x6DC` is neither
                    // debited nor tested against the string's cost.
                    self.replay = true;
                    self.leave_entry();
                } else if ev.cross && !self.buffer.is_empty() {
                    // Retail's configurable confirm mask `_DAT_800846D0`
                    // ends the entry, gated on the committed count
                    // `ctx+0x19`: `801d207c lbu v0,0x8(s1)` /
                    // `801d2084 beq v0,zero,..` skips the mask test with an
                    // empty buffer, and `801d20a0 and v0,s2,v0` /
                    // `801d20ac sb v0,0x0(s3)` writes state `0x5A`.
                    self.leave_entry();
                } else if ev.circle && !self.cancel_held() {
                    // While a committed pennant still glides the cancel is
                    // not read at all: the pennant's record carries the glide
                    // flag `0` (case `0xB`, `0x801D3D3C..0x801D3D48`), so the
                    // stepper does not gate the pass, but the pre-dispatch
                    // scan `0x801D0C64..0x801D0C80` finds it live and leaves
                    // `s4 = 0`, and `beq s4,zero` at `0x801D20E4` skips the
                    // mask test.
                    //
                    // Retail's cancel mask `_DAT_800846D4`
                    // (`801d20ec lw v0,0x46d4(v0)` / `801d20f4 and v0,s2,v0`)
                    // forks on the same committed count at
                    // `801d210c lbu v0,0x8(s1)`:
                    //
                    // - buffer **non-empty** (`801d2114 bne v0,zero,801d21a8`)
                    //   calls `FUN_801D388C` case `0x26`, which wipes all
                    //   sixteen queue bytes (`801d52d4 sb zero,0x1df(v0)`
                    //   under `801d52d8 sltiu v0,s3,0x10`), re-seeds the pool
                    //   from the actor's AGL (`801d535c lhu v0,0x154(v0)` ->
                    //   `801d5364 sh v0,0x6(s6)`) and zeros the count
                    //   (`801d536c sb zero,0x8(s4)`) - the entry restarts
                    //   clean and `ctx+0x06` is never written, so the flow
                    //   stays in `0x50`.
                    // - buffer **empty** leaves the entry entirely, to the
                    //   attack-mode prompt `0x78` (`801d219c`/`801d21a0`) or
                    //   the command ring `0x28` (`801d218c`) when
                    //   `_DAT_800846C4` is set.
                    if self.buffer.is_empty() {
                        self.phase = ArtsInputPhase::Aborted;
                    } else {
                        self.retreat_pennants();
                        self.buffer.clear();
                        self.spent.clear();
                        self.pool = self.pool_max;
                        self.phase = ArtsInputPhase::Entering;
                    }
                } else {
                    self.phase = ArtsInputPhase::Entering;
                }
            }
            ArtsInputPhase::Review => {
                // Retail's `0x5A` (`0x801D21CC..0x801D23EC`): one state for
                // the review and the cursor. A session the battle host has
                // not raised ([`Self::raise_cursor`]) raises the picker on
                // the first press, standing on the member's current target,
                // and the press is the cursor's.
                let moves = ev.left || ev.right || ev.up || ev.down || ev.cross;
                if !moves {
                    // A bare cancel is the cursor's last test, and needs no
                    // target to read.
                    if ev.circle && !self.cancel_held() {
                        self.cancel_to_entry();
                    } else {
                        self.phase = ArtsInputPhase::Review;
                    }
                    return;
                }
                self.phase = Self::picker_phase(self.seated_picker(party, monsters));
                if matches!(self.phase, ArtsInputPhase::Targeting { .. }) {
                    self.cursor_input(ev);
                }
            }
            ArtsInputPhase::Targeting { picker } => {
                self.phase = ArtsInputPhase::Targeting { picker };
                self.cursor_input(ev);
            }
            other => self.phase = other,
        }
    }
}

/// Which surface the input session is showing, flattened for the hosts
/// (the live [`ArtsInputPhase`] carries a target picker the chrome
/// builders have no use for).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtsInputScreen {
    /// Direction chips + D-pad live; presses append.
    Entering,
    /// Committed-bar review - the chips are gone, the bar stays.
    Review,
    /// Picking the art's target; the bar stays up behind the picker.
    Targeting,
}

impl From<&ArtsInputPhase> for ArtsInputScreen {
    fn from(p: &ArtsInputPhase) -> Self {
        match p {
            ArtsInputPhase::Entering => Self::Entering,
            ArtsInputPhase::Review => Self::Review,
            ArtsInputPhase::Targeting { .. } => Self::Targeting,
            // A resolved session is torn down the same frame; nothing
            // draws from it.
            _ => Self::Review,
        }
    }
}

/// Chip-label icon ids of the arts-entry direction chips: an index into the
/// SCUS window-icon table `0x800732A4` (12-byte records, sheet `(u, v)` at
/// `+4`) that every chip's window record carries at `+0x0E` / `+0x0F`.
/// `0x0C` = `RaSeru`, `0x0D` = `Arms`, `0x0E` = `Right`, `0x0F` = `Left`,
/// `0x10` = `High`, `0x11` = `Low`; a committed pennant takes its chip's id
/// `+ 6` (`0x801D3D1C..0x801D3D38`), the same word on the pennant variant.
pub mod chip_icon {
    pub const RASERU: u8 = 0x0C;
    pub const ARMS: u8 = 0x0D;
    pub const RIGHT: u8 = 0x0E;
    pub const LEFT: u8 = 0x0F;
    pub const HIGH: u8 = 0x10;
    pub const LOW: u8 = 0x11;
}

/// The plain direction words (Left, Right, Down, Up order) - what the chips
/// read for a fighter with neither arm slot filled.
pub const PLAIN_CHIP_ICONS: [u8; 4] = [
    chip_icon::LEFT,
    chip_icon::RIGHT,
    chip_icon::LOW,
    chip_icon::HIGH,
];

/// The retail chip words for one caster, in Command-byte order (Left,
/// Right, Down, Up).
///
/// The entry opener's per-seat loop (`FUN_801D388C`, `0x801D3A48..0x801D3BCC`)
/// stamps each chip record's icon from the seat table `DAT_801F4B94 =
/// [0x0D, 0x10, 0x11, 0x0C]` (seats Left, High, Low, Right): Left reads
/// `Arms`, Right `RaSeru`. Character id `2` (Noa) swaps the two arm seats,
/// because her record carries the Ra-Seru in equipment index 2 and the
/// weapon in index 3. An arm whose equipment byte is empty - index 2
/// (`+0x198`) for the Left seat, index 3 (`+0x199`) for the Right, keyed by
/// the **unswapped** seat command `DAT_801F4B8C` - instead reads the plain
/// direction word, the seat's own id `+ 2` (`Left` / `Right`).
///
/// `equip` is the record's equipment bytes from `+0x196`.
///
/// PORT: FUN_801D388C (arts-entry chip-icon seat loop, `0x801D3A48..0x801D3B08`)
pub fn retail_chip_icons(character_id: u8, equip: &[u8]) -> [u8; 4] {
    let swap = character_id == 2;
    let filled = |i: usize| equip.get(i).is_some_and(|&b| b != 0);
    let left = if !filled(2) {
        chip_icon::LEFT
    } else if swap {
        chip_icon::RASERU
    } else {
        chip_icon::ARMS
    };
    let right = if !filled(3) {
        chip_icon::RIGHT
    } else if swap {
        chip_icon::ARMS
    } else {
        chip_icon::RASERU
    };
    [left, right, chip_icon::LOW, chip_icon::HIGH]
}

/// Renderer-agnostic snapshot of an open input session - everything the
/// pinned chrome needs and nothing else. Built by
/// `World::arts_input_view`, consumed by
/// `legaia_engine_ui::arts_input`.
#[derive(Debug, Clone, Copy)]
pub struct ArtsInputView<'a> {
    /// Entered command bytes, in order (`Command::as_byte()` values).
    pub buffer: &'a [u8],
    /// AP paid per entered command - the pennant seat law is
    /// `x = 7 + sum(spent[..n])`.
    pub spent: &'a [u16],
    /// The commands the pennant bar draws - [`Self::buffer`], or the
    /// preseeded auto command string while nothing is entered
    /// ([`ArtsCommandInputSession::bar_commands`]).
    pub pennants: &'a [u8],
    /// AP per [`Self::pennants`] entry ([`ArtsCommandInputSession::bar_spent`]).
    pub pennant_spent: &'a [u16],
    /// Remaining / seeded entry pool (drives the bar length).
    pub pool: u16,
    pub pool_max: u16,
    /// Per-direction press costs (Left, Right, Down, Up).
    pub costs: [u16; 4],
    /// Per-direction chip-label icon ids (Left, Right, Down, Up) -
    /// [`retail_chip_icons`]; the pennants reuse their chip's word.
    pub chip_icons: [u8; 4],
    /// Value the right-hand AP plate shows. Retail reads the caster's
    /// Spirit gauge here and it does **not** drain during entry.
    pub plate_value: u8,
    /// Open Triangle arts-list page (`None` = closed).
    pub list_page: Option<u8>,
    /// Pages the Triangle list can cycle (`0` = the toggle is inert).
    pub list_pages: u8,
    /// The list window's slide counter
    /// ([`ArtsCommandInputSession::list_slide`]).
    pub list_slide: u8,
    pub phase: ArtsInputScreen,
    /// The caster's `+0x16E` status word. Its Rot limb bits (`0x38`) pick
    /// which chips wear the Rot stamp during entry ([`rot_blocks`] refuses
    /// the same directions).
    pub status: u16,
    /// Committed pennants still gliding in, `(slot, elapsed)` over
    /// [`PENNANT_GLIDE_FRAMES`] ([`ArtsCommandInputSession::pennant_glides`]).
    pub pennant_glides: &'a [(usize, u8)],
    /// The wiped pennants sliding off the bar
    /// ([`ArtsCommandInputSession::pennant_retreat`]).
    pub pennant_retreat: Option<&'a PennantRetreat>,
    /// The chips' slide-in, elapsed frames over [`CHIP_SLIDE_FRAMES`]
    /// ([`ArtsCommandInputSession::chip_slide`]).
    pub chip_slide: Option<u8>,
    /// The chips' slide-out at the entry's end, elapsed frames over
    /// [`CHIP_SLIDE_FRAMES`] ([`ArtsCommandInputSession::chip_exit`]).
    pub chip_exit: Option<u8>,
    /// The AP plate's offset from its rest seat
    /// ([`ArtsCommandInputSession::plate_dx`]).
    pub plate_dx: i32,
}

impl ArtsInputView<'_> {
    /// `true` while the four direction chips + D-pad glyph are up (retail
    /// draws them only in the entry phase).
    pub fn chips_visible(&self) -> bool {
        self.phase == ArtsInputScreen::Entering
    }
}

/// The strike profile an entered command sequence resolves to.
#[derive(Debug, Clone, Default)]
pub struct ResolvedEntry {
    /// Per-strike power bytes, in strike order.
    pub power: Vec<PowerByte>,
    /// Status effect the resolved arts inflict (first non-`None` among
    /// the matched records).
    pub enemy_effect: EnemyEffect,
    /// Shout-cue key: the first matched art's action constant.
    pub action: Option<legaia_art::ActionConstant>,
    /// Recognized named arts, in performed order.
    pub matched: Vec<legaia_art::ActionConstant>,
}

/// Synthetic tier-0 (x12) UDF hit for an unmatched high/side swing.
const SYNTH_UDF_X12: u8 = 0x16;

/// Synthetic tier-0 (x12) LDF hit for an unmatched low swing.
const SYNTH_LDF_X12: u8 = 0x1B;

/// Resolve an entered command sequence against a caster's art catalog:
/// greedy longest-match left to right (the retail queue-builder's
/// recognition order - REF: FUN_801EED1C; same walk as
/// [`legaia_art::recognize_art_sequence`], kept local so unmatched
/// positions are visible). Each matched art contributes its record's
/// damaging power bytes in place; an unmatched direction stays a plain
/// swing (one synthetic tier-0 hit, Down low / others high).
///
/// Miracle / Super replacement is the caller's job (the World holds the
/// finisher profiles); this is the plain path.
pub fn resolve_entered_commands(
    records: &[(legaia_art::ActionConstant, ArtRecord)],
    buffer: &[u8],
) -> ResolvedEntry {
    let commands: Vec<Command> = buffer
        .iter()
        .filter_map(|&b| Command::from_byte(b))
        .collect();
    let mut out = ResolvedEntry::default();
    let mut i = 0usize;
    while i < commands.len() {
        let mut best: Option<(usize, usize)> = None; // (record idx, len)
        for (ri, (_, rec)) in records.iter().enumerate() {
            if rec.commands.is_empty() || !commands[i..].starts_with(&rec.commands) {
                continue;
            }
            if best.is_none_or(|(_, len)| len < rec.commands.len()) {
                best = Some((ri, rec.commands.len()));
            }
        }
        match best {
            Some((ri, len)) => {
                let (action, rec) = &records[ri];
                out.matched.push(*action);
                if out.action.is_none() {
                    out.action = Some(*action);
                }
                if out.enemy_effect == EnemyEffect::None {
                    out.enemy_effect = rec.enemy_effect;
                }
                out.power
                    .extend(rec.power.iter().copied().filter(|p| p.is_damage()));
                i += len;
            }
            None => {
                // Plain swing: one synthetic tier-0 hit.
                let byte = match commands[i] {
                    Command::Down => SYNTH_LDF_X12,
                    _ => SYNTH_UDF_X12,
                };
                out.power.push(PowerByte::from_byte(byte));
                i += 1;
            }
        }
    }
    out.power
        .truncate(crate::battle_arts::MAX_ART_HITS as usize);
    if out.power.is_empty() {
        out.power.push(PowerByte::from_byte(SYNTH_UDF_X12));
    }
    out
}

#[cfg(test)]
mod tests;
