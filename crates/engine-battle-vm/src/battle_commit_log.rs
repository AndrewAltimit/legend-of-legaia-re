//! The battle **commit log** - the rows retail keeps on screen through the
//! whole command phase, one per member who has committed a command.
//!
//! Each committed member owns three consecutive records of the screen-element
//! placement table at `0x80076C10` - `0x2B + 3n` (name), `0x2C + 3n`
//! (command), `0x2D + 3n` (target), with `n = ctx[+0x1F]`, the command
//! cursor's step depth ([`crate::battle_cursor_pose::ActorCursor::depth`]).
//! The command-window controller `FUN_801D388C` stages them on every commit:
//!
//! 1. it **lands** the three elements with `FUN_801D5718` from the surfaces
//!    the player was just looking at - the acting plaque (record `0x1A`), the
//!    command chip that was chosen (record `0x0D` `Attack` on the attack arms
//!    `0xE` / `0x20`, record `0x0B` `Spirit` on the Spirit arms `0x11` /
//!    `0x23`, the staged spell or item name [`RECORD_COMMIT_NAME`] on the
//!    Magic / Item arms `0x15` / `0x22`) and the target plaque (record
//!    `0x29`, the Spirit arms write an empty string of width `0` instead);
//! 2. it lays the row out left to right: the name at `x = 16`
//!    (`sh 0x10, +0x0A`), the command at `name_w + 0x20` and the target at
//!    `name_w + 0x60` (`0x801D4488..0x801D44D4`, again at
//!    `0x801D49A4..0x801D49C8` and `0x801D408C..0x801D40B0`), or at
//!    `name_w + command_w + 0x30` on the Magic / Item arms
//!    (`0x801D4278..0x801D428C`);
//! 3. it scrolls the log so the newest row sits lowest: one row rests at
//!    `y = 170` (`0xAA`); a second commit moves the first to `146` (`0x92`)
//!    and seats itself at `170`; a third seats at `194` (`0xC2`).
//!
//! The target plaque's own content is swapped by `FUN_801D57E8` when the
//! target cursor covers a whole side: record `0x29` adopts record `0x3D`
//! (`"  All"`, width 36) or `0x3E` (`"All Allies"`, width 48) at `0x801D4414`
//! / `0x801D4434`, so an all-target commit logs that label.
//!
//! What the port models for a commit is the **resting** seat of every
//! element (seat B, `+0x0A` / `+0x0C`). Retail spawns each element at seat A
//! and glides it to seat B (`FUN_801D8DE8` registers the glide with
//! `FUN_801DB7B0`, `FUN_801D9BBC` steps it). The glide's rate is pinned - the
//! record's `total` is `ctx[+0x1C]`, which the round reset seeds to `0x10`,
//! stepped by the frame step - and the port runs it for the log's
//! [launch](LogLaunch); the landing glide of a fresh commit still draws at
//! rest.
//!
//! Evidence: the arms are read from the disassembly of PROT 0898 at base
//! `0x801CE818`; the one-row geometry is capture-confirmed -
//! `party_basic_attack_vs_gobu_gobu` (solo Vahn at `0x6E`, `ctx[+0x1F] = 1`)
//! holds records `0x2B` / `0x2C` / `0x2D` at seat B `(16, 170)` / `(59, 170)`
//! / `(123, 170)` for `Vahn` (width 27) / `Attack` / `Gobu Gobu`.
//!
//! REF: FUN_801D388C (cases `0x11`, `0x20`, `0x23` - the commit arms)

use crate::battle_cursor_pose::{
    ElementPlacement, element_placement_copy, element_placement_copy_remapped,
    element_placement_land,
};

/// First record of the log (`0x2B`, row 0's name element).
pub const LOG_FIRST_RECORD: usize = 0x2B;
/// Records per row: name, command, target.
pub const LOG_RECORDS_PER_ROW: usize = 3;
/// Rows the log can hold - one per party member.
pub const LOG_ROWS: usize = 3;
/// The acting plaque (the name source).
pub const RECORD_ACTING_PLAQUE: usize = 0x1A;
/// The `Spirit` command chip (the Spirit arms' command source).
pub const RECORD_CHIP_SPIRIT: usize = 0x0B;
/// The `Item` command chip.
pub const RECORD_CHIP_ITEM: usize = 0x0C;
/// The `Attack` command chip (the attack arm's command source).
pub const RECORD_CHIP_ATTACK: usize = 0x0D;
/// The Ra-Seru magic command chip.
pub const RECORD_CHIP_MAGIC: usize = 0x0E;
/// The target plaque (the target source).
pub const RECORD_TARGET_PLAQUE: usize = 0x29;
/// The spell or item name a Magic / Item commit logs as its command: the
/// target sub-cursors' raise stages the item name (`0x80074368 + 12 * id`,
/// `+4`) or the spell name (`0x800754C8 + 12 * id`, `+8`) into its `+0x14`,
/// with its width measured by `FUN_80035F04` into `+0x06`
/// (`0x801D4138..0x801D41A8`, `0x801D42F0..0x801D4388`), and the Magic /
/// Item commit arms land the command column from it (`li a1,0x3b` at
/// `0x801D421C`).
pub const RECORD_COMMIT_NAME: usize = 0x3B;
/// The Magic / Item commit arms seat the target column past the command's
/// own measured width: `name_w + command_w + 0x30` (`0x801D4278..0x801D428C`).
pub const NAMED_TARGET_GAP: u16 = 0x30;
/// The whole-enemy-side target label (`"  All"`).
pub const RECORD_ALL_ENEMIES: usize = 0x3D;
/// The whole-party target label (`"All Allies"`).
pub const RECORD_ALL_ALLIES: usize = 0x3E;
/// Content width the disc ships in each ring chip record
/// ([`RECORD_CHIP_SPIRIT`] .. [`RECORD_CHIP_MAGIC`], `+0x06 = 0x30` in
/// `SCUS_942.54`). Nothing measures a chip's label: `FUN_801D5718` copies the
/// preset `+0x06` into the log's command element, so `Attack` logs on a
/// 48-wide plate whatever its glyphs measure
/// (`party_basic_attack_vs_gobu_gobu` holds record `0x2C` at width `0x30`).
pub const CHIP_WIDTH: u16 = 0x30;
/// Content width the disc ships in record [`RECORD_ALL_ENEMIES`].
pub const ALL_ENEMIES_WIDTH: u16 = 36;
/// Content width the disc ships in record [`RECORD_ALL_ALLIES`].
pub const ALL_ALLIES_WIDTH: u16 = 48;
/// Name column x (`sh 0x10`).
pub const NAME_X: u16 = 0x10;
/// Command column offset past the name's width.
pub const COMMAND_GAP: u16 = 0x20;
/// Target column offset past the name's width.
pub const TARGET_GAP: u16 = 0x60;
/// The row a lone entry rests on, and the second row once there are two.
pub const ROW_Y_LOWER: u16 = 0xAA;
/// The row the first entry scrolls up to once a second arrives.
pub const ROW_Y_UPPER: u16 = 0x92;
/// The third row.
pub const ROW_Y_THIRD: u16 = 0xC2;

/// What the target column of one row holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogTarget {
    /// One actor, whose name measures `width` (the target plaque's content).
    Single { width: u16 },
    /// The whole enemy side - record [`RECORD_ALL_ENEMIES`].
    AllEnemies,
    /// The whole party - record [`RECORD_ALL_ALLIES`].
    AllAllies,
    /// No target: the Spirit arms' empty string of width `0`.
    None,
}

/// One committed member, as the commit arm reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogCommit {
    /// Measured width of the member's name (`FUN_80035F04`).
    pub name_width: u16,
    /// Record the command element lands from ([`RECORD_CHIP_ATTACK`] etc).
    pub command_record: usize,
    /// Content width of that chip's record - [`CHIP_WIDTH`] for every
    /// ring chip.
    pub command_width: u16,
    pub target: LogTarget,
}

/// The resting seat of one log element: content box `(x, y)` and width.
/// `anim` carries the source record index the content came from, so a
/// caller can tell which string the element shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogElement {
    pub x: i16,
    pub y: i16,
    pub width: i16,
    /// The record whose content (`+0x14`) this element adopted.
    pub source: usize,
}

/// What one commit-log row's target column holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitLogTarget {
    /// One actor, by display name.
    Single(String),
    /// The whole enemy side (record [`RECORD_ALL_ENEMIES`]).
    AllEnemies,
    /// The whole party (record [`RECORD_ALL_ALLIES`]).
    AllAllies,
    /// No target column content (Spirit).
    None,
}

/// One row of the commit log as the engine hands it to the draw path: the
/// member's display name, the command chip's label and placement record, and
/// the target column. The layout ([`commit_log_layout`]) needs the rendered
/// widths, which only the drawer's font can measure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitLogRow {
    pub name: String,
    pub command: String,
    /// Placement record of the command chip ([`RECORD_CHIP_ATTACK`] etc),
    /// or [`RECORD_COMMIT_NAME`] for a Magic / Item commit, whose command
    /// column is the spell or item name.
    pub command_record: usize,
    pub target: CommitLogTarget,
    /// A whole-side target's own label and content width off the disc's
    /// record; `None` draws the port's word at the USA record's width.
    pub side_label: Option<(String, u16)>,
    /// The element badge a single monster target's column wears: the commit
    /// arm copies the target-select record's string pointer and width into
    /// the column (`FUN_801D5718`, `+0x14` and `+0x06`), and that string is
    /// the target's display name `+0x1BC`, caret escape and all, so the
    /// column is [`TARGET_BADGE_LEAD`] wider and carries the badge in front
    /// of the name.
    pub target_badge: Option<u8>,
    /// Horizontal offset of the whole row from its resting seats while the
    /// log is launching ([`LogLaunch::x_offset`]); `0` at rest.
    pub slide_x: i16,
    /// Vertical offset of each element (`[name, command, target]`) from its
    /// resting seat while the Begin confirm's exit glides it toward its seat
    /// A ([`commit_exit_seats`]); `[0; 3]` otherwise.
    pub slide_y: [i16; 3],
}

/// How much wider a badged target column is: the 20-pixel element badge and
/// the 5-pixel gap the name escape's trailing space leaves (the plaques'
/// `20 + 5`).
pub const TARGET_BADGE_LEAD: u16 = 25;

/// The whole-enemy-side label - record [`RECORD_ALL_ENEMIES`]'s content,
/// leading spaces included.
pub const ALL_ENEMIES_LABEL: &str = "  All";
/// The whole-party label - record [`RECORD_ALL_ALLIES`]'s content.
pub const ALL_ALLIES_LABEL: &str = "All Allies";

impl CommitLogRow {
    /// The target column's text (`""` for none).
    pub fn target_text(&self) -> &str {
        if let (CommitLogTarget::AllEnemies | CommitLogTarget::AllAllies, Some((t, _))) =
            (&self.target, &self.side_label)
        {
            return t;
        }
        match &self.target {
            CommitLogTarget::Single(t) => t,
            CommitLogTarget::AllEnemies => ALL_ENEMIES_LABEL,
            CommitLogTarget::AllAllies => ALL_ALLIES_LABEL,
            CommitLogTarget::None => "",
        }
    }

    /// The disc record's width for a whole-side target, when it is not the
    /// width the layout's own copy of the record has.
    fn side_width_off_usa(&self) -> Option<u16> {
        let own = self.side_label.as_ref()?.1;
        let usa = match self.target {
            CommitLogTarget::AllEnemies => ALL_ENEMIES_WIDTH,
            CommitLogTarget::AllAllies => ALL_ALLIES_WIDTH,
            _ => return None,
        };
        (i32::from(own) != i32::from(usa)).then_some(own)
    }

    /// The row as the layout kernel reads it, given a width measure. The
    /// name and the target are measured strings; a command chip keeps its
    /// record's preset width ([`CHIP_WIDTH`]), and a spell or item name
    /// ([`RECORD_COMMIT_NAME`]) is measured.
    pub fn commit(&self, width: impl Fn(&str) -> u16) -> LogCommit {
        LogCommit {
            name_width: width(&self.name),
            command_record: self.command_record,
            command_width: if self.command_record == RECORD_COMMIT_NAME {
                width(&self.command)
            } else {
                CHIP_WIDTH
            },
            target: match &self.target {
                // A record of another width lays out as a name that wide.
                CommitLogTarget::AllEnemies | CommitLogTarget::AllAllies
                    if let Some(width) = self.side_width_off_usa() =>
                {
                    LogTarget::Single { width }
                }
                CommitLogTarget::Single(t) => LogTarget::Single {
                    width: width(t)
                        + if self.target_badge.is_some() {
                            TARGET_BADGE_LEAD
                        } else {
                            0
                        },
                },
                CommitLogTarget::AllEnemies => LogTarget::AllEnemies,
                CommitLogTarget::AllAllies => LogTarget::AllAllies,
                CommitLogTarget::None => LogTarget::None,
            },
        }
    }
}

/// Size of the scratch placement array the layout runs over - past the
/// highest record the commit arms touch.
const SLOTS: usize = RECORD_ALL_ALLIES + 1;

/// Stage one commit into the placement array - the body of `FUN_801D388C`'s
/// commit arms for row `n`.
///
/// PORT: FUN_801D388C (cases `0x11` / `0x20` / `0x23`: the log landing at `0x801D4444..0x801D4540`, `0x801D4918..0x801D49C8`, `0x801D4020..0x801D4124`)
/// PORT: FUN_801D388C (cases `0xE` / `0x15` / `0x22`: `0x801D3E38..0x801D3F28`, `0x801D41F4..0x801D42EC`, `0x801D476C..0x801D4914`)
pub fn stage_commit_row(slots: &mut [ElementPlacement], n: usize, commit: &LogCommit) {
    let r = LOG_FIRST_RECORD + LOG_RECORDS_PER_ROW * n;
    if r + 2 >= slots.len() {
        return;
    }
    slots[RECORD_ACTING_PLAQUE].f06 = commit.name_width;
    element_placement_land(slots, r, RECORD_ACTING_PLAQUE);
    if let Some(src) = slots.get_mut(commit.command_record) {
        src.f06 = commit.command_width;
    }
    element_placement_land(slots, r + 1, commit.command_record);
    match commit.target {
        LogTarget::Single { width } => {
            slots[RECORD_TARGET_PLAQUE].f06 = width;
            slots[RECORD_TARGET_PLAQUE].anim = RECORD_TARGET_PLAQUE as u32;
        }
        LogTarget::AllEnemies => {
            element_placement_copy(slots, RECORD_TARGET_PLAQUE, RECORD_ALL_ENEMIES);
        }
        LogTarget::AllAllies => {
            element_placement_copy(slots, RECORD_TARGET_PLAQUE, RECORD_ALL_ALLIES);
        }
        LogTarget::None => {}
    }
    if commit.target == LogTarget::None {
        // The Spirit arms point `+0x14` at an empty string and zero the width.
        slots[r + 2].anim = 0;
        slots[r + 2].f06 = 0;
    } else {
        element_placement_land(slots, r + 2, RECORD_TARGET_PLAQUE);
    }
    let name_w = slots[r].f06;
    slots[r].f0a = NAME_X;
    slots[r + 1].f0a = name_w.wrapping_add(COMMAND_GAP);
    slots[r + 2].f0a = if commit.command_record == RECORD_COMMIT_NAME {
        name_w
            .wrapping_add(slots[r + 1].f06)
            .wrapping_add(NAMED_TARGET_GAP)
    } else {
        name_w.wrapping_add(TARGET_GAP)
    };
    let row = |slots: &mut [ElementPlacement], base: usize, y: u16| {
        for s in slots.iter_mut().skip(base).take(LOG_RECORDS_PER_ROW) {
            s.f0c = y;
        }
    };
    match n {
        0 => row(slots, r, ROW_Y_LOWER),
        1 => {
            row(slots, LOG_FIRST_RECORD, ROW_Y_UPPER);
            row(slots, r, ROW_Y_LOWER);
        }
        _ => {
            row(slots, LOG_FIRST_RECORD + LOG_RECORDS_PER_ROW, ROW_Y_LOWER);
            row(slots, r, ROW_Y_THIRD);
        }
    }
}

/// The log's resting layout after `commits` in order: one `[name, command,
/// target]` triple per row, row 0 first. A row whose target is
/// [`LogTarget::None`] still carries the (zero-width) element, as retail's
/// does.
pub fn commit_log_layout(commits: &[LogCommit]) -> Vec<[LogElement; 3]> {
    let mut slots = [ElementPlacement::default(); SLOTS];
    // The disc's preset widths and content on the two all-target labels.
    slots[RECORD_ALL_ENEMIES].f06 = ALL_ENEMIES_WIDTH;
    slots[RECORD_ALL_ENEMIES].anim = RECORD_ALL_ENEMIES as u32;
    slots[RECORD_ALL_ALLIES].f06 = ALL_ALLIES_WIDTH;
    slots[RECORD_ALL_ALLIES].anim = RECORD_ALL_ALLIES as u32;
    slots[RECORD_ACTING_PLAQUE].anim = RECORD_ACTING_PLAQUE as u32;
    let n = commits.len().min(LOG_ROWS);
    for (i, c) in commits.iter().take(n).enumerate() {
        if let Some(s) = slots.get_mut(c.command_record) {
            s.anim = c.command_record as u32;
        }
        stage_commit_row(&mut slots, i, c);
    }
    (0..n)
        .map(|i| {
            let r = LOG_FIRST_RECORD + LOG_RECORDS_PER_ROW * i;
            std::array::from_fn(|k| {
                let s = slots[r + k];
                LogElement {
                    x: s.f0a as i16,
                    y: s.f0c as i16,
                    width: s.f06 as i16,
                    source: s.anim as usize,
                }
            })
        })
        .collect()
}

/// How far the Begin confirm's exit (step `0x24`) sends the log left: one
/// display width (`addiu v0,v0,-0x140` at `0x801D4AF8`).
pub const EXIT_DX: i16 = -0x140;

/// The seat each log element glides to as the Begin confirm leaves the
/// screen - step `0x24`, whose shared tail re-spawns row 0 (records
/// `0x2B..0x2D`) and the rows after it (`0x2E + k` for `k < 3 * ctx[+0x1F]`,
/// `0x801D56A0..0x801D56E4`) in mode `1`, so every row glides from its rest
/// seat (B) to its seat A over the one sixteen-vsync step.
///
/// Seat A is one display width left of rest for every element
/// (`0x801D4AE0..0x801D4B08`). Its row is what the landings left there: the
/// step rewrites the latest row's (the block `ctx[+0x1F]`, the member count
/// at the confirm, names) onto its rest row (`0x801D4B34..0x801D4B98`), and
/// every later landing rewrites the rows above it onto theirs - except a
/// Spirit landing on the second row, whose glide starts the first row from
/// the lower row `0xAA` (`0x801D4A34..0x801D4A64`). So the first of two rows
/// behind a Spirit second commit glides down onto `0xAA`, and so does the
/// first of three when the third commit (whose Attack and Magic / Item arms
/// write only the second and third rows, `0x801D4544..0x801D459C`,
/// `0x801D48A8..0x801D4900`) is not a Spirit, which rewrites it onto its rest
/// row (`0x801D4A6C..0x801D4AC8`). Every other row slides straight left.
///
/// PORT: FUN_801D388C (case `0x24`, `0x801D4AE0..0x801D4B98`, and its tail `0x801D56A0..0x801D56E4`)
pub fn commit_exit_seats(layout: &[[LogElement; 3]]) -> Vec<[(i16, i16); 3]> {
    let n = layout.len();
    let spirit =
        |row: Option<&[LogElement; 3]>| row.is_some_and(|r| r[1].source == RECORD_CHIP_SPIRIT);
    let first_lowered = spirit(layout.get(1)) && (n == 2 || (n == 3 && !spirit(layout.get(2))));
    layout
        .iter()
        .enumerate()
        .map(|(i, row)| {
            std::array::from_fn(|k| {
                let el = row[k];
                let y = if i == 0 && first_lowered {
                    ROW_Y_LOWER as i16
                } else {
                    el.y
                };
                (el.x.wrapping_add(EXIT_DX), y)
            })
        })
        .collect()
}

// ---------------------------------------------------------------------------
// The launch: the log sliding off, and back on, as the member leaves the ring
// ---------------------------------------------------------------------------

/// Records the launch clones land in: `0x35 + i` for `i` in
/// `0..3 * ctx[+0x1F]`, one per logged element (`addiu s0,s3,0x35` at
/// `0x801D5098` / `0x801D50F0`).
pub const LAUNCH_FIRST_RECORD: usize = 0x35;

/// Frames a launch glide runs for: the tracked-widget record's `total` byte,
/// which `FUN_801D8DE8` copies from `ctx[+0x1C]` and which the round reset
/// `FUN_801D88CC` seeds to `0x10` (`li v0,0x10` / `sb v0,0x1c` at
/// `0x801D8904..0x801D8914`, beside `ctx[+0x1B] = 1`, the "glide" flag).
pub const LAUNCH_GLIDE_FRAMES: u8 = 0x10;

/// One launch of the commit log - the tail of `FUN_801D388C` that runs for
/// the flow steps leaving or re-entering the command ring.
///
/// Retail does not keep the log's own records on screen through a sub-screen.
/// Every step that leaves the ring opens with the handle-list reset
/// (`FUN_801D99BC`, the step script's `anim` byte `1` / `3`), which drops the
/// log with every other widget, and the step's tail then rebuilds it as
/// clones: for each logged element `FUN_801D5778` copies record `0x2B + i`
/// into `0x35 + i` with seat A the element's resting seat and seat B one
/// display width (`0x140`) to the left, and `FUN_801D8DE8(0x35 + i, mode)`
/// opens the clone as a gliding widget. The steps that run it, read off the
/// tail's jump table at `0x801CE948` and each call's `a1`:
///
/// | step | transition | mode |
/// |---|---|---|
/// | `0x05` | ring -> item window | `0` (out) |
/// | `0x07` | ring -> magic window | `0` (out) |
/// | `0x09` | ring -> arts entry (option `Command`) | `0` (out) |
/// | `0x2A` | ring -> the `Auto` / `Command` prompt | `0` (out) |
/// | `0x30` | ring -> target cursor (option `Automatic`) | `0` (out) |
/// | `0x2B` | prompt cancelled back to the ring | `1` (in) |
/// | `0x31` | target cursor cancelled back to the ring | `1` (in) |
/// | `0x08` | magic window cancelled back to the ring | `1` (in) |
///
/// Mode bit 0 clear spawns the widget at seat A and glides it to seat B, set
/// spawns it at B and glides to A (`0x801D92E0` / `0x801D935C`), so an
/// outbound launch slides the whole log off the left edge and an inbound one
/// slides it back to rest. The glide is `FUN_801D9BBC`'s linear step over
/// [`LAUNCH_GLIDE_FRAMES`]. The Begin confirm (steps `0x24` / `0x29`) is
/// **not** a launch - its tail table entry is the plain exit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogLaunch {
    /// `false` = mode `0`, sliding out; `true` = mode `1`, sliding back in.
    pub inbound: bool,
    /// The tracked-widget record's `elapsed` byte (`+0x01`).
    pub elapsed: u8,
    /// The record's `total` byte (`+0x00`).
    pub total: u8,
    /// `elapsed` before the last [`Self::step`] (or [`Self::hold`]): what
    /// the smooth battle camera's draw carries a glide back toward
    /// ([`Self::seat_dy_carried`]). Not a retail byte; never read by the
    /// faithful draw.
    pub prev_elapsed: u8,
}

impl LogLaunch {
    /// A fresh launch in `inbound`'s direction, at the retail glide length.
    ///
    /// This is the record `FUN_801DB7B0(slot, total, flag, x, y)` registers in
    /// `ctx[+0x11B4 + slot * 0xC]` (`0x801DB7B0..0x801DB818`, a frameless
    /// leaf the element spawner `FUN_801D8DE8` calls at `0x801D93D8`):
    /// `total` at `+0`, `elapsed = 0` at `+1`, the slot at `+2`, the flag at
    /// `+3`, the target seat at `+4 / +6`, and the element's current seat -
    /// the actor's `+0x0A / +0x0C` - as the start at `+8 / +A`. The port's
    /// record keeps the two bytes the step reads; the seats are the clone's
    /// own ([`Self::x_offset`]).
    ///
    /// PORT: overlay_battle_action_0898_801db7b0
    pub const fn new(inbound: bool) -> Self {
        Self {
            inbound,
            elapsed: 0,
            total: LAUNCH_GLIDE_FRAMES,
            prev_elapsed: 0,
        }
    }

    /// Mark a pass that did not step this record: the draw has nothing to
    /// carry back.
    pub fn hold(&mut self) {
        self.prev_elapsed = self.elapsed;
    }

    /// `elapsed` as the smooth battle camera draws it: carried back `carry`
    /// (the share of the battle frame still to show,
    /// `World::battle_draw_lag`) of the way toward [`Self::prev_elapsed`].
    pub fn drawn_elapsed(&self, carry: f32) -> f32 {
        let (e, p) = (
            f32::from(self.elapsed),
            f32::from(self.prev_elapsed.min(self.elapsed)),
        );
        e - carry * (e - p)
    }

    /// Whether the glide has settled as drawn: settled, and not still being
    /// carried in from the step that landed it.
    pub fn drawn_settled(&self, carry: f32) -> bool {
        self.settled() && (carry <= 0.0 || self.prev_elapsed >= self.total)
    }

    /// [`Self::seat_dy`] as the smooth battle camera draws it: the glide one
    /// battle frame behind, on the bodies' phase (`carry` = the share of the
    /// frame still to show). `carry` `0.0` is [`Self::seat_dy`] exactly.
    pub fn seat_dy_carried(glide: Option<&Self>, seat_a: i32, seat_b: i32, carry: f32) -> i32 {
        if carry <= 0.0 {
            return Self::seat_dy(glide, seat_a, seat_b);
        }
        let Some(g) = glide.filter(|g| !g.drawn_settled(carry)) else {
            return 0;
        };
        let span = (seat_a - seat_b) as f32;
        (span - span * g.drawn_elapsed(carry) / f32::from(g.total.max(1))).round() as i32
    }

    /// Has the glide snapped onto its target seat?
    pub const fn settled(&self) -> bool {
        self.elapsed >= self.total
    }

    /// Where a plate gliding from `seat_a` to `seat_b` on `glide` sits
    /// relative to its rest seat: `FUN_801D9BBC`'s linear step
    /// (`a + (b - a) * elapsed / total`, snapped once settled), less
    /// `seat_b`. `0` with no glide recorded or once it has settled.
    pub fn seat_dy(glide: Option<&Self>, seat_a: i32, seat_b: i32) -> i32 {
        let Some(g) = glide.filter(|g| !g.settled()) else {
            return 0;
        };
        (seat_a - seat_b) - (seat_a - seat_b) * i32::from(g.elapsed) / i32::from(g.total.max(1))
    }

    /// One frame of `FUN_801D9BBC` for this record:
    ///
    /// ```text
    /// if total - elapsed <= step { snap to target }   ; 0x801D9C20 (sltu step < total - elapsed)
    /// else { elapsed += step; pos = start + (target - start) * elapsed / total }
    /// ```
    ///
    /// `frame_step` is `0x1F800393`.
    ///
    /// PORT: FUN_801D9BBC (the per-record step, applied to the log's launch clones; `battle_value_readout::combo_slide` is the same step on record 80)
    pub fn step(&mut self, frame_step: u8) {
        // A tick between passes (`frame_step` `0`) steps nothing and leaves
        // the drawn carry of the pass's step standing.
        if frame_step == 0 {
            return;
        }
        self.prev_elapsed = self.elapsed;
        if self.settled() {
            return;
        }
        if u32::from(self.total - self.elapsed) <= u32::from(frame_step) {
            self.elapsed = self.total;
        } else {
            self.elapsed += frame_step;
        }
    }

    /// The x offset every log element carries this frame, relative to its
    /// resting seat.
    ///
    /// The clone is built exactly as retail builds it - [`element_placement_copy_remapped`]
    /// over a record resting at `x = 0` - and the offset is the glide between
    /// its two seats in this launch's direction. All three elements of every
    /// row shift by the same amount, because the clone's seat B is its seat A
    /// minus a constant.
    pub fn x_offset(&self) -> i16 {
        let mut slots = [ElementPlacement::default(); 2];
        element_placement_copy_remapped(&mut slots, 1, 0);
        let (seat_a, seat_b) = (slots[1].f02 as i16, slots[1].f0a as i16);
        let (start, target) = if self.inbound {
            (seat_b, seat_a)
        } else {
            (seat_a, seat_b)
        };
        if self.settled() {
            return target;
        }
        let span = i32::from(target) - i32::from(start);
        (i32::from(start) + span * i32::from(self.elapsed) / i32::from(self.total.max(1))) as i16
    }

    /// The part of a `delta` from seat B toward seat A this glide has
    /// covered - `FUN_801D9BBC`'s linear step, the whole of it once settled.
    pub fn covered(&self, delta: i16) -> i16 {
        if self.settled() {
            return delta;
        }
        (i32::from(delta) * i32::from(self.elapsed) / i32::from(self.total.max(1))) as i16
    }

    /// Is the log off screen for good - an outbound launch that has landed?
    pub const fn gone(&self) -> bool {
        !self.inbound && self.settled()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A glide drawn on the smooth camera's phase walks each frame's step
    /// across the frame, lands a frame late, and with no carry is the stored
    /// step exactly.
    #[test]
    fn a_carried_glide_walks_its_step_across_the_frame() {
        let mut g = LogLaunch::new(false);
        g.step(4);
        assert_eq!(LogLaunch::seat_dy(Some(&g), -24, 14), -38 + 38 * 4 / 16);
        assert_eq!(
            LogLaunch::seat_dy_carried(Some(&g), -24, 14, 0.0),
            LogLaunch::seat_dy(Some(&g), -24, 14)
        );
        assert_eq!(
            LogLaunch::seat_dy_carried(Some(&g), -24, 14, 1.0),
            -38,
            "the frame opens on the step before"
        );
        assert_eq!(LogLaunch::seat_dy_carried(Some(&g), -24, 14, 0.5), -33);
        for _ in 0..3 {
            g.step(4);
        }
        assert!(g.settled());
        assert_eq!(LogLaunch::seat_dy(Some(&g), -24, 14), 0);
        assert_ne!(
            LogLaunch::seat_dy_carried(Some(&g), -24, 14, 0.5),
            0,
            "still landing as drawn"
        );
        g.hold();
        assert_eq!(
            LogLaunch::seat_dy_carried(Some(&g), -24, 14, 0.5),
            0,
            "landed"
        );
    }

    fn attack(name_w: u16, target_w: u16) -> LogCommit {
        LogCommit {
            name_width: name_w,
            command_record: RECORD_CHIP_ATTACK,
            command_width: 48,
            target: LogTarget::Single { width: target_w },
        }
    }

    #[test]
    fn one_row_matches_the_gobu_gobu_capture() {
        // party_basic_attack_vs_gobu_gobu: Vahn (27) / Attack / Gobu Gobu (55).
        let rows = commit_log_layout(&[attack(27, 55)]);
        assert_eq!(rows.len(), 1);
        let [name, cmd, tgt] = rows[0];
        assert_eq!((name.x, name.y, name.width), (16, 170, 27));
        assert_eq!((cmd.x, cmd.y, cmd.width), (59, 170, 48));
        assert_eq!((tgt.x, tgt.y, tgt.width), (123, 170, 55));
        assert_eq!(name.source, RECORD_ACTING_PLAQUE);
        assert_eq!(cmd.source, RECORD_CHIP_ATTACK);
        assert_eq!(tgt.source, RECORD_TARGET_PLAQUE);
    }

    #[test]
    fn the_begin_exit_sends_every_row_off_the_left_edge() {
        let one = commit_log_layout(&[attack(27, 55)]);
        assert_eq!(
            commit_exit_seats(&one)[0],
            [(-304, 170), (59 - 320, 170), (123 - 320, 170)]
        );
        let spirit = LogCommit {
            name_width: 20,
            command_record: RECORD_CHIP_SPIRIT,
            command_width: CHIP_WIDTH,
            target: LogTarget::None,
        };
        let two = commit_log_layout(&[attack(27, 55), spirit]);
        let seats = commit_exit_seats(&two);
        assert_eq!(
            seats[0][0],
            (16 - 320, ROW_Y_LOWER as i16),
            "row 0 drops onto 0xAA"
        );
        assert_eq!(seats[1][0].1, 170);
        let plain = commit_log_layout(&[attack(27, 55), attack(24, 40)]);
        assert_eq!(commit_exit_seats(&plain)[0][0].1, 146);
        let three = commit_log_layout(&[attack(27, 55), spirit, attack(30, 40)]);
        let ys: Vec<i16> = commit_exit_seats(&three).iter().map(|r| r[0].1).collect();
        assert_eq!(ys, [170, 170, 194]);
        let g = LogLaunch::new(false);
        assert_eq!(g.covered(-160), 0);
    }

    #[test]
    fn the_log_scrolls_up_as_rows_arrive() {
        let two = commit_log_layout(&[attack(27, 55), attack(24, 40)]);
        assert_eq!(two[0][0].y, 146);
        assert_eq!(two[1][0].y, 170);
        let three = commit_log_layout(&[attack(27, 55), attack(24, 40), attack(30, 40)]);
        let ys: Vec<i16> = three.iter().map(|r| r[1].y).collect();
        assert_eq!(ys, [146, 170, 194]);
        // Each row lays its columns off its own name width.
        assert_eq!(three[1][1].x, 24 + 32);
        assert_eq!(three[2][2].x, 30 + 96);
    }

    #[test]
    fn spirit_logs_a_blank_target_and_all_targets_log_the_disc_label() {
        let rows = commit_log_layout(&[
            LogCommit {
                name_width: 27,
                command_record: RECORD_CHIP_SPIRIT,
                command_width: 30,
                target: LogTarget::None,
            },
            LogCommit {
                target: LogTarget::AllEnemies,
                ..attack(24, 0)
            },
        ]);
        assert_eq!(rows[0][1].source, RECORD_CHIP_SPIRIT);
        assert_eq!((rows[0][2].width, rows[0][2].source), (0, 0));
        assert_eq!(rows[1][2].source, RECORD_ALL_ENEMIES);
        assert_eq!(rows[1][2].width, ALL_ENEMIES_WIDTH as i16);
    }

    /// An outbound launch slides the log one display width left over sixteen
    /// frames of step 1, linearly, and then reads as gone.
    #[test]
    fn an_outbound_launch_glides_one_screen_left() {
        let mut l = LogLaunch::new(false);
        assert_eq!(l.x_offset(), 0);
        l.step(1);
        assert_eq!(l.x_offset(), -20);
        for _ in 0..14 {
            l.step(1);
        }
        assert_eq!(l.x_offset(), -300);
        assert!(!l.gone());
        l.step(1);
        assert_eq!(l.x_offset(), -0x140);
        assert!(l.gone());
    }

    /// Mode 1 spawns the clone at seat B and glides it home.
    #[test]
    fn an_inbound_launch_slides_back_to_rest() {
        let mut l = LogLaunch::new(true);
        assert_eq!(l.x_offset(), -0x140);
        for _ in 0..16 {
            l.step(1);
        }
        assert_eq!(l.x_offset(), 0);
        assert!(!l.gone());
    }

    /// `FUN_801D9BBC` snaps when the remaining frames fit in one step, so a
    /// step of 4 lands on the fourth call, not past it.
    #[test]
    fn a_large_frame_step_snaps_on_arrival() {
        let mut l = LogLaunch::new(false);
        for _ in 0..3 {
            l.step(4);
        }
        assert_eq!(l.elapsed, 12);
        assert_eq!(l.x_offset(), -240);
        l.step(4);
        assert!(l.settled());
        assert_eq!(l.x_offset(), -0x140);
    }
}
