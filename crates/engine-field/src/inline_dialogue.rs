//! Faithful runner for an actor's inline interaction script.
//!
//! The simplified [`legaia_engine_dialog::dialog::OwnedDialogPanel`] types one `0x1F` text
//! segment and resolves a picker locally, but it never *executes* the field-VM
//! bytecode that surrounds the segments - the prologue's story-flag tests, the
//! `SET`/`CLEAR` flag ops, and the scene-change a branch handler runs after a
//! choice. This runner closes that gap by driving the inline script through the
//! real ported field VM ([`legaia_engine_vm::field::step`]) and only pausing to
//! show a box when the VM lands on a text segment.
//!
//! It mirrors the retail dialog state machine `FUN_80039B7C`, which runs the
//! field-VM dispatcher `FUN_801DE840` on the inline stream (`actor[+0x90]` base,
//! `actor[+0x9E]` PC) and transitions into the pager only when the dispatcher
//! leaves the PC on a byte where `& 0x7F < 0x20` (a `0x1F` lead or a `0x00..1E`
//! terminator). Between boxes the field VM's side effects - flag writes
//! (`system_flag_set`/`_clear`), the choice-selected branch jump
//! (`FUN_80038050`, applied by the host on confirm), scene changes - run
//! through the World host exactly as the scene script's do.
//!
//! The stepping itself lives on `legaia_engine_core::world::World` (it needs the
//! `FieldHostImpl` borrow); this module holds the resumable state.

use std::sync::Arc;

use legaia_engine_vm::field::FieldCtx;

use legaia_engine_dialog::dialog::OwnedDialogPanel;

/// Maximum field-VM steps to run between text boxes in one tick - bounds a
/// pathological inline script that never reaches a text segment or end.
pub const INLINE_DIALOGUE_STEP_BUDGET: u32 = 256;

/// Consecutive parked ticks a clip-end spin (`2D <bit>` / `AD <target> <bit>`)
/// may hold an NPC conversation before the runner gives up and ends it.
///
/// A **net, not a mechanism.** The bit a spin waits on is written by the poked
/// actor's clip cursor in `legaia_engine_scene::field_env::PropAnim::tick`, so a spin whose
/// target the port resolves to a cursor drains in that clip's own frame count -
/// tens of frames, never this. What the timeout still covers is a spin the
/// port cannot pair with a cursor at all - a record's **own-context** `2D`
/// waiting on a bit some unmodelled subsystem writes, or a cross-context one
/// whose target was never poked with a clip. Those must not leave the player
/// standing in a box forever.
pub const INLINE_SPIN_PARK_TIMEOUT: u32 = 600;

/// Resumable state for one running inline interaction script.
#[derive(Debug)]
pub struct InlineDialogue {
    /// The actor's inline interaction-script bytes (field-VM bytecode with
    /// `0x1F`-lead text segments + pickers). Shared cheaply across the panel.
    pub bytecode: Arc<Vec<u8>>,
    /// Per-script field-VM context (flag word, move state, ...).
    pub ctx: FieldCtx,
    /// Current bytecode PC the VM resumes from when no box is open.
    pub pc: usize,
    /// The on-screen box, while one is being shown.
    pub panel: Option<OwnedDialogPanel>,
    /// `true` once the script reached an end terminator or an op the runner
    /// can't advance past.
    pub done: bool,
    /// `true` while this talk holds an op-`0x45` shot it staged itself: a
    /// CONFIGURE ran in it and no APPLY has handed the camera back since.
    /// A talk raises the player's engaged bit like any context the runner
    /// steps (`FUN_80039B7C`), so its shot is a scripted framing the user's
    /// follow knobs stay out of (`World::scripted_shot_holds_camera`).
    pub staged_shot: bool,
    /// Records the most recent option index the player picked (for hosts /
    /// tests that want to observe which branch was taken).
    pub last_choice: Option<usize>,
    /// When the runner is started with a prologue (`pc` points before the first
    /// text segment), this holds the offset of that first `0x1F` segment. If the
    /// prologue terminates - hits a `Halt`/`Unknown` op or a non-`0x1F`
    /// terminator - before opening any box, the runner resumes here instead of
    /// ending, so prologue execution is never worse than the truncated path.
    /// Consumed (set to `None`) the first time a box opens or the fallback fires.
    pub fallback_segment_pc: Option<usize>,
    /// The run started at the actor's live cursor (retail `actor[+0x9E]`,
    /// [`crate::man_field_scripts::InlineDialogPrologue::resume`]), so an
    /// executed raw `0x21` or a non-text terminator before the first box ends
    /// the talk, as the dialog SM ends it, instead of taking
    /// [`Self::fallback_segment_pc`]. The fallback slot itself stays armed:
    /// the spin rules read it as "no box has opened yet".
    pub resumed: bool,
    /// The field-NPC placement slot this interaction record belongs to, when
    /// known (set by the interact dispatch). The world's step loop exposes it
    /// to the field-VM host so the prologue's `0x4C 0x51` NPC-run ops can
    /// walk the right actor. `None` for hand-started scripts.
    pub npc_slot: Option<u8>,
    /// When this runner executes a placed **prop's** bind record (a door
    /// touch, a cupboard interact), the prop's `legaia_engine_scene::field_env::PropAnimBank`
    /// anchor key. The stepping loop then bridges the executing context to the
    /// prop's live actor state - `ctx.local_flags` is the actor's `+0x62`
    /// anim-control word, `ctx.flags` its `+0x10` class word - exactly as
    /// retail's dialog SM (`FUN_80039B7C`) runs the dispatcher on the touched
    /// actor's own record, and parks (instead of ending) on the waitable ops
    /// (`2D 08` until the clip's end latch). `None` for NPC conversations.
    pub prop_anchor: Option<(u8, u8)>,
    /// Consecutive frames a run has stayed parked on a waitable op (`2D 08`
    /// end-latch spin, `4A` frame wait). Both steppers bound it so an
    /// unresolvable wait can never soft-lock the engaged player.
    pub park_frames: u32,
    /// Per-byte "this pass has already been here" map over
    /// [`Self::bytecode`]. Interaction records are **resident conversation
    /// drivers**: every story-state branch exits by jumping to a shared tail
    /// that loops back to the top selector, and retail parks there until the
    /// next talk. A VM `Advance` jumping backward onto an already-visited PC
    /// is that loop-back - the end of ONE conversation pass - so the runner
    /// ends there instead of replaying the branch forever.
    ///
    /// **Text segments count.** A `0x1F` lead is marked when its box opens,
    /// not only when an opcode executes: a record's tail commonly jumps back
    /// onto the opening *line* rather than onto an opcode, and marking only
    /// opcodes made the detector structurally unable to see that. Four of Rim
    /// Elm's thirty-six talkable placements loop exactly that way, and each
    /// replayed without limit - an NPC conversation with no exit. A box is
    /// identified by its segment PC, so that is what the map has to carry.
    ///
    /// The picker commit clears the map only **from the branch target
    /// forward** (never before the prompt), because the branch may legitimately
    /// re-tread PCs this pass ran - a user choice is progress. Clearing the
    /// whole map disarms the detector for the rest of the conversation, which
    /// is the same defect in its second shape.
    pub visited: Vec<bool>,
    /// Where this conversation left the record's cursor when it ended at a
    /// box whose post-box byte does not continue the talk
    /// ([`TalkDispatch::EndParked`]) - retail's `actor[+0x9E]`, which the
    /// next talk on the same actor resumes from. `None` for every other end.
    pub parked_pc: Option<usize>,
    /// The player's face-the-speaker turn a cross-context halt-acquire
    /// started, while it is in flight - see [`TalkFaceRamp`]. `Some` is the
    /// halt window: the player and the talking actor both carry `0x400`, and
    /// a cross-context op aimed at the player parks until it closes.
    pub face_ramp: Option<TalkFaceRamp>,
    /// The talker's own turn a no-target `4C 85|8E|8F` started, while it is
    /// in flight: the placement slot whose face-at leg holds the talker's
    /// `0x400`. Retail's dispatcher prologue (`0x801DE90C..0x801DE944`)
    /// refuses an extended op whose resolved target carries `0x400` (the
    /// scene word `*(_DAT_801C6EA4) + 8` is `0` in a talk and the talker is
    /// not `0xFB`), which holds the record's ops on itself until the leg's
    /// terminal frame clears the bit (`FUN_8003774C`, `0x80038004`). Plain
    /// ops and text leads run under the turn.
    pub own_turn: Option<u8>,
    /// The target of the crawl this talk opened
    /// ([`legaia_scene_formats::cutscene_text::crawl_at`]), while its roller
    /// runs: the talk waits on the halt-bit test aimed at it (`33 0A` for a
    /// plain `4C 80`, `B3 <tt> 0A` for `CC <tt> 80`) until the roller retires
    /// its last page.
    /// REF: FUN_80037174
    pub crawl: Option<u8>,
    /// This pass has spawned a record (an own-context op `0x44`) or armed a
    /// mode-24 door warp (`3E` with `op0 >= 100`). A raw
    /// `0x21` after that is the conversation's real end, not a prologue that
    /// failed to reach its box: the talk's effect was the spawn. `vozz`
    /// P1[7], the Genesis Tree, spawns the P2[13] approach and ends on
    /// `+0x4F`'s `0x21`; falling back to its first segment ran the closing
    /// scene's text and tail instead (`0x2C3` and the `map01` hand-off)
    /// without the `0x2AC` / `0x193` arm the next talk takes.
    pub spawned: bool,
    /// The player leg a prop record's cross-context walk-to-tile
    /// (`C7 F8 <tx> <tz> <mode>`) armed, while it is in flight. Only a
    /// player target parks the calling record (`0x801DF034..0x801DF044`);
    /// the run resumes past the op once the player lands.
    pub player_walk: Option<PropPlayerWalk>,
    /// The player compass leg a prop record's cross-context `B7 F8 b0 b1` /
    /// `C1 F8 b0 b1` armed, while it is in flight. The `0x37` / `0x41` arm
    /// seats the op on the player and advances the record past it for every
    /// target (`s7 = 3` at `0x801DEEFC`), so the run goes on; its next
    /// cross-context op on the player waits until the leg lands. `tower`'s
    /// floor doors glide the player into the doorway, move it to the far
    /// door's doorway, and glide it back out - without the out leg the player
    /// was left standing in a doorway the walls seal on every side.
    pub player_glide: Option<crate::cutscene_timeline::TimelinePlayerGlide>,
    /// The player turn a talk record's cross-context `B8 F8 <op0> <op1>`
    /// with a non-zero budget armed, while it is in flight: the walk
    /// kernel's `0x38` RotateToAngle leg on the player. The record runs on
    /// past the op (`li s7,3` at `0x801DEF00`), and its next op aimed at the
    /// player waits for the snap. The casino seats (`koin1` P1[51..=56]) turn the
    /// player to the cabinet this way before the sit clip.
    pub player_turn: Option<crate::cutscene_timeline::TimelineFacing>,
    /// The box the pager still draws while no box is being typed
    /// ([`OwnedDialogPanel::held_after_press`]): the rows of the box the last
    /// press dispatched, with no page mark and no picker. Hosts draw it in
    /// place of [`Self::panel`] while that is `None` or, on the press's own
    /// frame, has no row up yet.
    pub held_box: Option<HeldBox>,
}

/// A dispatched box the pager goes on drawing ([`InlineDialogue::held_box`]).
#[derive(Debug, Clone)]
pub struct HeldBox {
    pub panel: OwnedDialogPanel,
    /// `true` for a `0x24` continuation: pager state `3` -> `4` keeps the rows
    /// and draws them until the next line loads. `false` for every other
    /// dispatch: the box is drawn on the press's own frame only. That is
    /// retail's whole box for `0x25` (state `0`, then the idle `1`, which
    /// draws nothing). It is a first frame only for the rest: `0x48` and a
    /// post-page byte outside the table store `9`, whose `0xA` successor
    /// collapses the box over a few calls
    /// ([`crate::dialog_state::DialogState::closing_box`]), and `0x4C FF`'s
    /// idle `7` clears the rows but keeps the frame up (`0x801D9770`), which
    /// is not modelled.
    pub until_next_line: bool,
    /// The press stored state `9`: the pager collapses the box and rests
    /// before the next one loads
    /// ([`legaia_engine_dialog::dialog_window::PagerRest`]). A page's press
    /// stores `9` for every post-page byte but `0x24` (state `3`), `0x25`
    /// (state `0`) and `0x4C FF` (state `6`) ([`Self::after_press`]); a picker's commit stores `9` for
    /// a `0x48` continuation only ([`Self::after_picker_commit`]).
    pub collapses: bool,
}

/// The pager idle state a `0x24` continuation leaves (`_DAT_801F2734 = 4`):
/// the handler `0x801D8708` returns before clearing the row array, so the box
/// goes on drawing ([`HeldBox::until_next_line`]).
pub const PAGER_IDLE_KEEP_ROWS: u32 = 4;

impl HeldBox {
    /// The pager state `_DAT_801F2734` this held box stands for:
    /// [`PAGER_IDLE_KEEP_ROWS`] for a `0x24` continuation, `None` for a box
    /// drawn on its press's frame only (the state that press stored is gone
    /// by the next call, so nothing after it reads one).
    pub fn pager_state(&self) -> Option<u32> {
        self.until_next_line.then_some(PAGER_IDLE_KEEP_ROWS)
    }

    /// The box a press on `panel` leaves on screen, given the byte the pager
    /// dispatched on: a page's post-page byte, or a picker's continuation
    /// byte (`open + n*2 + 1`). Retail compares the raw byte against `0x24`
    /// (`lbu`, `li v0,0x24`, `bne` at `0x801D9554..0x801D955C` for a picker;
    /// the post-page dispatch reads `& 0x7F`).
    ///
    /// A `4C FF` stores `6` (`0x801D901C..0x801D9040`), whose idle `7` clears
    /// the rows and neither collapses nor rests: the next line types on the
    /// second call, in the box still up (`jouind` `P2[4]`, `bubu2` `P2[2]`).
    pub fn after_press(panel: &OwnedDialogPanel, dispatch_byte: Option<u8>) -> Self {
        let keeps_box = dispatch_byte == Some(0x4C) && panel.bytes.get(panel.pc + 1) == Some(&0xFF);
        Self {
            panel: panel.held_after_press(),
            until_next_line: dispatch_byte == Some(0x24),
            collapses: !keeps_box && !matches!(dispatch_byte, Some(0x24 | 0x25)),
        }
    }

    /// The box a picker's commit leaves on screen, given its continuation
    /// byte (`open + n*2 + 1`). Unlike a page's press, the commit stores the
    /// idle `0` before it tests the byte (`sw zero,0x2734` at `0x801D9548`)
    /// and overwrites it only for `0x24` (`3`), `0x48` (`9`) and `0x4C FF`
    /// (`6`, whose `7` does not collapse), so a picker continued by any other
    /// byte - a label's `0x1F`, the usual case - neither collapses nor rests:
    /// the Disco King's `Yes` (`koin3` `P2[5]`) types its next box at once.
    ///
    /// PORT: FUN_801D84D0 (0x801D9538..0x801D95A4, the picker commit)
    pub fn after_picker_commit(panel: &OwnedDialogPanel, continuation: Option<u8>) -> Self {
        Self {
            collapses: continuation == Some(0x48),
            ..Self::after_press(panel, continuation)
        }
    }

    /// The panel for the line at `lead` of `bytes` when `held` is the box the
    /// record left up: a `0x24` box goes on as the same window
    /// ([`OwnedDialogPanel::resumed_at_segment`]), and anything else opens a
    /// fresh one. Rows live in the record that wrote them, so a line from
    /// another buffer opens fresh too.
    pub fn next_line_panel(
        held: Option<HeldBox>,
        bytes: &Arc<Vec<u8>>,
        lead: usize,
    ) -> OwnedDialogPanel {
        held.filter(|h| h.until_next_line && Arc::ptr_eq(&h.panel.bytes, bytes))
            .and_then(|h| h.panel.resumed_at_segment(lead))
            .unwrap_or_else(|| OwnedDialogPanel::at_segment(Arc::clone(bytes), lead))
    }
}

/// A player walk-to-tile leg a prop run parks on: the decoded target, the
/// per-frame step (`field_npc_walk_step_speed(0x80, mode & 7)`), the
/// approach mode (`mode >> 4`, `srl a1,a1,0x4` at `0x80037BEC`) and the
/// frames spent, bounded like a cutscene walk.
///
/// REF: FUN_8003774C (case 0x47)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PropPlayerWalk {
    pub target: (i16, i16),
    pub speed: u16,
    pub approach: u8,
    pub frames: u32,
}

/// The walk-kernel leg a talk's `CC F8 85|8E|8F <lo> <hi> <id>` halt-acquire
/// hands the player.
///
/// The acquire (`0x801E2148..0x801E21DC` in the field VM) does not only
/// suspend: it stores the op's own address into the player's and the calling
/// actor's `+0x94` and raises `0x400` on both, and bit `0x400` is what
/// `FUN_8003BC08` dispatches the walk kernel `FUN_8003774C` on
/// (`0x8003BD44..0x8003BD50`, right after the same visit's dialog SM at
/// `0x8003BD34`). The kernel reads the acquire's bytes back as a motion-VM
/// op: `0x4C` FaceTarget with sub-mode `85` / `8E` / `8F`, a `u16` frame
/// budget, and the actor bind `<id>` to face - on the player, because the
/// `0x80` target byte `F8` resolves there. Its terminal frame snaps the
/// heading and clears `0x400` from the player (`sw v0,0x10(s0)` at
/// `0x80038004`) and, the target being the player, from the kernel's own
/// actor too (`sw v0,0x10(s4)` at `0x80038028`). That is the store that ends
/// the halt: a PCSX-Redux write watch on both `+0x10` words across
/// `retock_innkeeper_talk_open`'s second talk sees the acquire set both at
/// the acquire frame and those two PCs clear both 18 vsyncs later, with the
/// player's `+0x54` cursor stepping `2` per game tick up to `18` of a `0x14`
/// budget.
///
/// REF: FUN_8003774C (the walk kernel - ported as `legaia_engine_motion_vm::motion_vm`,
/// whose `0x4C` arm this runs), FUN_801DE840 (the acquire arm)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TalkFaceRamp {
    /// The leg as a motion-VM program: `[0x4C, sub-mode, budget lo, budget
    /// hi, face-at bind]` - the acquire's bytes after its target byte.
    pub program: [u8; 5],
    /// Frames of the budget already consumed (retail player `+0x54`).
    pub accum: u16,
}

impl TalkFaceRamp {
    /// The leg a halt-acquire at `pc` starts, when the op there is the
    /// cross-context `CC F8 85|8E|8F` form; `None` for any other op.
    pub fn from_acquire(bytes: &[u8], pc: usize) -> Option<Self> {
        let op = bytes.get(pc..pc + 6)?;
        if op[0] != 0xCC || op[1] != 0xF8 || !matches!(op[2], 0x85 | 0x8E | 0x8F) {
            return None;
        }
        Some(Self {
            program: [0x4C, op[2], op[3], op[4], op[5]],
            accum: 0,
        })
    }

    /// The leg a halt-acquire at `pc` hands a **non-player** target: the
    /// cross-context `CC <id> 85|8E|8F <lo> <hi> <bind>` form with `<id>`
    /// neither the player (`F8`) nor the system channel (`FB`). Returns the
    /// target id with the leg.
    pub fn from_npc_acquire(bytes: &[u8], pc: usize) -> Option<(u8, Self)> {
        let op = bytes.get(pc..pc + 6)?;
        if op[0] != 0xCC || matches!(op[1], 0xF8 | 0xFB) || !matches!(op[2], 0x85 | 0x8E | 0x8F) {
            return None;
        }
        Some((
            op[1],
            Self {
                program: [0x4C, op[2], op[3], op[4], op[5]],
                accum: 0,
            },
        ))
    }

    /// The leg an **own-context** halt-acquire at `pc` hands the executing
    /// actor: `4C 85|8E|8F <lo> <hi> <bind>`, five bytes with no target
    /// byte, so the arm's resolved target is the context itself.
    pub fn from_own_acquire(bytes: &[u8], pc: usize) -> Option<Self> {
        let op = bytes.get(pc..pc + 5)?;
        if op[0] != 0x4C || !matches!(op[1], 0x85 | 0x8E | 0x8F) {
            return None;
        }
        Some(Self {
            program: [0x4C, op[1], op[2], op[3], op[4]],
            accum: 0,
        })
    }

    /// One visit of the walk kernel: turn `yaw` (engine heading space) at
    /// `(x, z)` toward `(tx, tz)` by `speed` frames of the budget. Returns
    /// the new heading and whether this was the terminal frame - the one on
    /// which retail clears both halt bits.
    pub fn step(&mut self, x: i16, z: i16, yaw: u16, tx: i16, tz: i16, speed: u16) -> (u16, bool) {
        use legaia_engine_motion_vm::motion_vm;
        let mut state = motion_vm::MotionState {
            world_x: x,
            world_z: z,
            speed: speed.max(1),
            yaw,
            op_accum: self.accum,
            ..Default::default()
        };
        let target = motion_vm::MotionTarget {
            x: tx,
            y: 0,
            z: tz,
            id: 0,
        };
        let done = matches!(
            motion_vm::step(&mut state, target, &self.program),
            motion_vm::StepResult::Done
        );
        self.accum = state.op_accum;
        (state.yaw, done)
    }
}

/// What the dialog SM does with the byte after a finished text box: the
/// return value and cursor step of `FUN_80038050` (SCUS), which
/// `FUN_80039B7C` calls once a box's lines are scanned (`jal 0x80038050` at
/// `0x80039C84`) and which ends the talk on `0`
/// (`bne v0,zero,0x80039D64` at `0x80039C8C`; the fall-through clears the
/// actor's `+0x10 & 0x100`, zeroes `+0x9C` and releases the player lock).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TalkDispatch {
    /// The SM keeps running the record from the given cursor: `0x24`,
    /// `0x25` and `0x48` step one byte, `0x4C FF` two and `0x4C FE xx`
    /// three (the jump table at `0x80010F38` sends `0x24` / `0x25` / `0x48`
    /// to `0x800380A8`, `0x4C` to `0x80038104`). The option bytes
    /// `0x27..=0x2A` also continue; the runner resolves them through the
    /// picker instead.
    Continue(usize),
    /// `0x21`: the cursor steps past it and the talk ends
    /// (`0x8003809C`).
    EndAfter(usize),
    /// Any other byte - a `0x26` jump, an opcode - takes the table's default
    /// (`0x80038150`): the talk ends with the cursor left **on** it, not
    /// executed. The next talk on the actor starts there.
    EndParked(usize),
}

/// Classify the byte at `pc` (the one after a finished box) the way
/// `FUN_80038050` does. The byte is read raw: an `0x80`-prefixed byte is not
/// in the table and parks.
///
/// PORT: FUN_80038050 (the post-box classification; the option-jump apply
/// for `0x27..=0x2A` is `legaia_mes::Picker::jump_target`)
pub fn talk_dispatch(bytes: &[u8], pc: usize) -> TalkDispatch {
    match bytes.get(pc).copied() {
        Some(0x21) => TalkDispatch::EndAfter(pc + 1),
        Some(0x24 | 0x25 | 0x48) => TalkDispatch::Continue(pc + 1),
        Some(0x27..=0x2A) => TalkDispatch::Continue(pc),
        Some(0x4C) => match bytes.get(pc + 1).copied() {
            Some(0xFF) => TalkDispatch::Continue(pc + 2),
            Some(0xFE) => TalkDispatch::Continue(pc + 3),
            _ => TalkDispatch::EndParked(pc),
        },
        _ => TalkDispatch::EndParked(pc),
    }
}

impl InlineDialogue {
    /// Follow an op-`0x45` beat at [`Self::pc`] into [`Self::staged_shot`]: a
    /// CONFIGURE (`op0 & 0xC0 == 0`) stages the record's own shot, an APPLY
    /// (`0xC0`) hands it back. `town0c` P1[24], Mei meeting Noa, frames the
    /// room from beside the bed with three snaps and a glide inside the talk;
    /// a placed object's record does the same (`tower` P0[4], the lift).
    pub fn note_camera_op(&mut self) {
        let b = self.bytecode.get(self.pc).copied().unwrap_or(0);
        if b & 0x7F != 0x45 {
            return;
        }
        let op0_at = self.pc + if b & 0x80 != 0 { 2 } else { 1 };
        match self.bytecode.get(op0_at).map(|op0| op0 & 0xC0) {
            Some(0x00) => self.staged_shot = true,
            Some(0xC0) => self.staged_shot = false,
            _ => {}
        }
    }

    /// Whether a leg the record armed on the player is still in flight.
    pub fn player_leg_in_flight(&self) -> bool {
        self.player_walk.is_some() || self.player_turn.is_some() || self.player_glide.is_some()
    }

    /// Start running `bytecode` from `pc`. The stored `DialogRequest.inline`
    /// begins at the first `0x1F` segment, so callers pass `pc = 0`.
    pub fn new(bytecode: Arc<Vec<u8>>, pc: usize) -> Self {
        let visited = vec![false; bytecode.len()];
        Self {
            bytecode,
            ctx: FieldCtx::default(),
            pc,
            panel: None,
            done: false,
            staged_shot: false,
            last_choice: None,
            fallback_segment_pc: None,
            resumed: false,
            npc_slot: None,
            prop_anchor: None,
            park_frames: 0,
            visited,
            parked_pc: None,
            face_ramp: None,
            own_turn: None,
            crawl: None,
            spawned: false,
            player_walk: None,
            player_glide: None,
            player_turn: None,
            held_box: None,
        }
    }

    /// Convenience constructor from an owned inline buffer.
    pub fn from_inline(inline: Vec<u8>) -> Self {
        Self::new(Arc::new(inline), 0)
    }

    /// Start running the full interaction record `bytecode` from `entry_pc` (the
    /// record's `script_pc0`) so the **interaction prologue** - the field-VM
    /// bytecode before the first text segment - executes first. The prologue's
    /// `SysFlag.Test`/`JmpRel` chain selects which segment the box opens at per
    /// story state. `first_segment` is the offset of the first `0x1F`; if the
    /// prologue can't reach a segment the runner falls back to it. Mirrors retail
    /// `FUN_80039B7C` state 0 calling the dispatcher on the record from
    /// `actor[+0x9E]` rather than from the first segment.
    pub fn with_prologue(bytecode: Arc<Vec<u8>>, entry_pc: usize, first_segment: usize) -> Self {
        let visited = vec![false; bytecode.len()];
        Self {
            bytecode,
            ctx: FieldCtx::default(),
            pc: entry_pc,
            panel: None,
            done: false,
            staged_shot: false,
            last_choice: None,
            fallback_segment_pc: Some(first_segment),
            resumed: false,
            npc_slot: None,
            prop_anchor: None,
            park_frames: 0,
            visited,
            parked_pc: None,
            face_ramp: None,
            own_turn: None,
            crawl: None,
            spawned: false,
            player_walk: None,
            player_glide: None,
            player_turn: None,
            held_box: None,
        }
    }

    /// The glyph bytes of the box currently being typed (empty if no box).
    pub fn page_bytes(&self) -> Vec<u8> {
        self.panel
            .as_ref()
            .map(|p| p.page_bytes())
            .unwrap_or_default()
    }

    /// `true` when a box is open and awaiting a confirm / choice.
    pub fn waiting(&self) -> bool {
        self.panel
            .as_ref()
            .is_some_and(|p| p.is_waiting_for_input())
    }

    /// `true` when a box is open and it is a multiple-choice menu.
    pub fn menu_active(&self) -> bool {
        self.panel.as_ref().is_some_and(|p| p.menu_active())
    }

    /// The decoded option picker of the open menu box, for rendering the
    /// option labels (`None` unless a menu box is open).
    pub fn picker(&self) -> Option<&legaia_mes::Picker> {
        self.panel.as_ref().and_then(|p| p.picker())
    }

    /// The open panel's option labels with names resolved
    /// ([`OwnedDialogPanel::picker_labels`]).
    pub fn picker_labels(&self) -> Vec<Vec<u8>> {
        self.panel
            .as_ref()
            .map(|p| p.picker_labels())
            .unwrap_or_default()
    }

    /// The open menu has slid in and takes Up / Down and confirm
    /// ([`legaia_engine_dialog::dialog::OwnedDialogPanel::picker_takes_input`]).
    pub fn picker_takes_input(&self) -> bool {
        self.panel.as_ref().is_some_and(|p| p.picker_takes_input())
    }

    /// Highlighted option index of the open menu box.
    pub fn picker_cursor(&self) -> usize {
        self.panel.as_ref().map_or(0, |p| p.picker_cursor())
    }

    pub fn is_done(&self) -> bool {
        self.done
    }
}

/// Why a [`run_to_next_text`] slice ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliceEnd {
    /// The byte at the PC is in the text / terminator band (`& 0x7F < 0x20`),
    /// before the first step or after one.
    Text,
    /// The op just executed was the `0x21` NOP, the authored frame boundary.
    FrameMark,
    /// The step left the PC where it was: a wait or a halt parks the context.
    Parked,
    /// The host stopped the slice: a step it could not run, a byte past the
    /// bytecode, or the budget. Retail has none of these.
    Stopped,
}

/// What one [`run_to_next_text`] slice did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slice {
    /// The byte retail returns: the text byte the PC landed on, or the op
    /// byte last executed when the slice ended on `0x21` or a park.
    pub byte: u8,
    /// The PC the context is left on (`+0x9E`).
    pub pc: usize,
    pub end: SliceEnd,
    /// How many ops ran.
    pub steps: usize,
}

/// Retail's run-to-next-text helper: execute field-VM ops from `pc` until the
/// op just run was `0x21`, the PC did not move, or the byte at the new PC is
/// text (`& 0x7F < 0x20`). A slice that starts on text runs nothing.
///
/// `byte_at` reads the bytecode and `step` runs one op at a PC, returning the
/// PC it leaves (or `None` to stop the slice). The state `S` is threaded
/// through both so a host can pass itself.
///
/// The test order is retail's: `0x21` is checked ahead of the park, so a
/// `0x21` that stays put still ends as a frame mark, and the returned byte is
/// the op byte read **before** the step (`s0`), not re-read after it.
///
/// PORT: FUN_8003CF7C
pub fn run_to_next_text<S>(
    state: &mut S,
    mut pc: usize,
    budget: usize,
    byte_at: impl Fn(&S, usize) -> Option<u8>,
    mut step: impl FnMut(&mut S, usize) -> Option<usize>,
) -> Slice {
    let mut steps = 0;
    let stopped = |byte, pc, steps| Slice {
        byte,
        pc,
        end: SliceEnd::Stopped,
        steps,
    };
    let Some(mut byte) = byte_at(state, pc) else {
        return stopped(0, pc, 0);
    };
    loop {
        if byte & 0x7F < 0x20 {
            return Slice {
                byte,
                pc,
                end: SliceEnd::Text,
                steps,
            };
        }
        if steps == budget {
            return stopped(byte, pc, steps);
        }
        let Some(next) = step(state, pc) else {
            return stopped(byte, pc, steps + 1);
        };
        steps += 1;
        if byte == 0x21 || next == pc {
            let end = if byte == 0x21 {
                SliceEnd::FrameMark
            } else {
                SliceEnd::Parked
            };
            return Slice {
                byte,
                pc: next,
                end,
                steps,
            };
        }
        pc = next;
        let Some(b) = byte_at(state, pc) else {
            return stopped(byte, pc, steps);
        };
        byte = b;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_post_box_byte_decides_whether_the_talk_goes_on() {
        let b = [
            0x26, 0x9D, 0xFE, 0x21, 0x24, 0x25, 0x48, 0x4C, 0xFF, 0x4C, 0xFE, 0x07, 0x4C, 0x10,
            0x28, 0xA4,
        ];
        assert_eq!(
            talk_dispatch(&b, 0),
            TalkDispatch::EndParked(0),
            "a jump parks"
        );
        assert_eq!(talk_dispatch(&b, 3), TalkDispatch::EndAfter(4));
        assert_eq!(talk_dispatch(&b, 4), TalkDispatch::Continue(5));
        assert_eq!(talk_dispatch(&b, 5), TalkDispatch::Continue(6));
        assert_eq!(talk_dispatch(&b, 6), TalkDispatch::Continue(7));
        assert_eq!(talk_dispatch(&b, 7), TalkDispatch::Continue(9));
        assert_eq!(talk_dispatch(&b, 9), TalkDispatch::Continue(12));
        assert_eq!(talk_dispatch(&b, 12), TalkDispatch::EndParked(12));
        assert_eq!(talk_dispatch(&b, 14), TalkDispatch::Continue(14));
        assert_eq!(
            talk_dispatch(&b, 15),
            TalkDispatch::EndParked(15),
            "raw, not masked"
        );
        assert_eq!(talk_dispatch(&b, 99), TalkDispatch::EndParked(99));
    }

    /// State `0x19` stores `9` for a `0x48` and for an op byte, `6` for
    /// `4C FF`: only the first two take the box down.
    #[test]
    fn a_4c_ff_behind_a_page_leaves_the_box_up() {
        let held = |tail: &[u8]| {
            let mut b = vec![0x1F, b'A', 0x00];
            b.extend_from_slice(tail);
            let mut panel = OwnedDialogPanel::at_segment(Arc::new(b), 0);
            for _ in 0..200 {
                panel.tick();
            }
            panel.pc = 3;
            HeldBox::after_press(&panel, Some(tail[0] & 0x7F))
        };
        assert!(held(&[0x48, 0x21]).collapses);
        assert!(held(&[0x4C, 0x10]).collapses);
        assert!(!held(&[0x4C, 0xFF]).collapses);
        assert!(!held(&[0x24, 0x21]).collapses);
        assert!(!held(&[0x4C, 0xFF]).until_next_line, "its rows clear");
    }
}
