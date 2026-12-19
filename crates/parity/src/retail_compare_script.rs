//! The field-script half of the retail comparison corpus: which field-VM
//! contexts a retail state holds, and where in their bytecode they stand.
//!
//! Every field context is an actor node on the five SCUS actor lists
//! (`_DAT_8007C34C..`, walked by `FUN_8002519C` through the node's `+0x00`
//! link). A context's script is `(base, pc)`: `+0x90` is the absolute RAM
//! address of the record's script start and `+0x9E` the signed-16 PC into it
//! (`FUN_80039B7C` reads both at `0x80039BD4` / `0x80039BD8`), `+0x50` is the
//! record's **flat** MAN index (`FUN_8003BDE0` stores `N0 + N1 + i` for a
//! spawned partition-2 record, `FUN_8003A1E4` `N0 + i` for a placement), and
//! `+0x10 & 0x100` is the engaged bit a running interaction holds
//! (`docs/subsystems/script-vm.md`, "Engagement and the system script").
//!
//! A state caught inside a running record names the record and the PC, and
//! the seed runs the engine's own copy of the record to that phase
//! ([`ScriptGate`]) instead of sampling a fixed window after the entry. The
//! scene system script (tick `FUN_801DA51C`, not the field actor tick) and
//! the player are not candidates: the first runs every frame whatever the
//! capture shows, the second is driven by the pad.

use legaia_engine_capture::script_gate::*;
use psx_ram_image::game_anchors;

/// The actor-list heads `FUN_8002519C` walks (`_DAT_8007C34C` onward).
const ACTOR_LIST_HEADS: u32 = 0x8007_C34C;
/// Heads scanned from [`ACTOR_LIST_HEADS`] (four-byte stride, the player
/// pointer `_DAT_8007C364` among them is not a list head but reads as one
/// node chain at worst, which the tick filter drops).
const ACTOR_LIST_SPAN: u32 = 9;
/// Per-list walk bound (the actor pool is a small fixed table).
const ACTOR_LIST_MAX: usize = 512;
/// `FUN_8003BC08`, the field actor tick that routes an engaged context to
/// the script runner.
const FIELD_ACTOR_TICK: u32 = 0x8003_BC08;
/// `FUN_801DA51C`, the scene system script's tick.
const SYSTEM_SCRIPT_TICK: u32 = 0x801D_A51C;
/// The engaged bit.
const ENGAGED: u32 = 0x100;
/// `FUN_801DC0BC`, the cutscene camera mover's tick: progress `+0x9C`
/// counts up to the duration `+0x9E`, and `+0x10 & 0x8` marks it dead the
/// frame it lands (`0x801DD238..0x801DD260`).
const CAMERA_MOVER_TICK: u32 = 0x801D_C0BC;
/// A mover's dead bit.
const DEAD: u32 = 0x8;
/// A running (engaged) field context in a retail state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetailScript {
    /// `ctx[+0x50]`, the record's flat MAN index.
    pub flat_index: u16,
    /// `ctx[+0x9E]`, the PC relative to the record's script start.
    pub pc: usize,
    /// `ctx[+0x54]`, the wait accumulator an op-`0x4A` wait counts up.
    pub wait: i16,
    /// The opcode byte at the PC.
    pub op: u8,
    /// The record's first [`RECORD_HEAD_LEN`] bytes from its script start.
    pub head: Vec<u8>,
    /// The system flags the record latched on its way to the PC
    /// ([`run_latches`] over the record's own bytes in RAM): set after the
    /// scene entry ran, so they are not what that entry saw.
    pub latches: Vec<u16>,
    /// Parked on the player's clip end-latch spin (`AD F8 08`): the player's
    /// clip cursor `+0x68`, how far the poked clip has run.
    pub player_latch: Option<i16>,
    /// Parked on another actor's clip end-latch spin (`AD <t> 08`): the
    /// target byte and that actor's clip `+0x5C` and cursor `+0x68`
    /// ([`clip_latch`]).
    pub clip_latch: Option<(u8, u8, i16)>,
    /// Parked on a cross-context op whose target placement still walks a
    /// compass leg: the target byte and the leg's spent units `+0x54`
    /// ([`walking_target`]).
    pub walk: Option<(u8, i16)>,
    /// Parked on a walk wait `B3 <t> 0A` behind a walk-to-tile on the same
    /// actor (`C7 <t> <x> <z> <mode>`): the target byte, the tile and the
    /// walker's distance left to it ([`tile_walk`]).
    pub tile_walk: Option<(u8, i32, i32, i32)>,
    /// Parked on a cross-context op whose target placement still turns on a
    /// FaceTarget leg: the target byte and the leg's spent budget frames
    /// `+0x54` ([`turning_target`]).
    pub face: Option<(u8, i16)>,
}

/// A record parked on a walk wait (`B3 <t> 0A`, the test of the halt bit
/// a walk arm raised) behind a walk-to-tile on that actor (`C7 <t> <x> <z>
/// <mode>`, op `0x47`): the target byte, the tile's position and the
/// walker's distance left to it, the larger axis. On the player (`0xF8`)
/// the arm halts the record and seats the op on the record's own `+0x94`;
/// on a placement it halts and seats the placement. The wait holds the
/// record on its PC for the whole walk, so the PC alone meets the gate on
/// the walk's first frame.
fn tile_walk(
    ram: &[u8],
    nodes: &[u32],
    node: u32,
    op: u8,
    operands: Option<Vec<u8>>,
) -> Option<(u8, i32, i32, i32)> {
    let [target, 0x0A] = operands?[..] else {
        return None;
    };
    if op != 0xB3 || target == 0xFB {
        return None;
    }
    let holder = if target == 0xF8 {
        node
    } else {
        *nodes.iter().find(|&&n| {
            game_anchors::u32_at(ram, n + 0x0C) == FIELD_ACTOR_TICK
                && game_anchors::u16_at(ram, n + 0x50) == u16::from(target)
        })?
    };
    // A walker that landed the frame of the capture has dropped its halt bit
    // with the record still on the test: its distance left is `0`, and the
    // gate waits for the engine's walker to land too (`concend` flat `7`).
    let seat = bytes_at(ram, game_anchors::u32_at(ram, holder + 0x94), 4)?;
    if seat[..2] != [0xC7, target] {
        return None;
    }
    let (tx, tz) = (
        i32::from(crate::retail_compare::move_to_world(seat[2])),
        i32::from(crate::retail_compare::move_to_world(seat[3])),
    );
    let (px, pz) = if target == 0xF8 {
        game_anchors::player_pos(ram)?
    } else {
        (
            game_anchors::i16_at(ram, holder + 0x14),
            game_anchors::i16_at(ram, holder + 0x18),
        )
    };
    let left = (tx - i32::from(px)).abs().max((tz - i32::from(pz)).abs());
    Some((target, tx, tz, left))
}

/// The halt bit a walk arm raises on its target (`+0x10 & 0x400`), held
/// until the walk kernel lands the leg.
const HALT: u32 = 0x400;

/// A gate op aimed at a placement that is still walking: the op at the PC
/// is a cross-context one (`0x80` set, the target byte after it), and the
/// node whose flat index `+0x50` is that byte carries the halt bit with a
/// compass walk (`B7` / `C1`, ops `0x37` / `0x41`) seated on its `+0x94`.
/// The dispatcher prologue (`0x801DE90C..0x801DE944`) returns such an op at
/// its own PC every frame until the leg lands, so the PC says nothing about
/// how far the leg has run; its `+0x54` does. `town0c`'s queen-bee beat
/// (`rim_elm_queen_bee_battle`) is parked on `C1 3B 02 41` with flat 59
/// eight units into the `C1 3B 02 46` leg before it.
///
/// A target whose seat is a FaceTarget leg (`CC <id> 85|8E|8F`) and whose
/// halt is already down has turned all the way: the leg's terminal frame
/// clears `0x400` in the actor tick (`FUN_8003774C`, `0x80038004`), after
/// the record's slice, so the record still stands on the op it held there
/// for the frame. The gate then carries [`FACE_LANDED`], met once the
/// engine's leg on that placement has landed too: `eddoman` `P2[7]` is
/// parked on `AC 14 07` with flat 20 turned onto flat 21 (`0x92E`) by the
/// `CC 14 85 0F 00 15` before it, and the PC alone met the gate on the
/// turn's first frame (`0xD5C`).
fn walking_target(ram: &[u8], nodes: &[u32], op: u8, target: Option<u8>) -> Option<(u8, i16)> {
    if op & 0x80 == 0 {
        return None;
    }
    let target = target.filter(|&t| t != 0xF8 && t != 0xFB)?;
    nodes.iter().find_map(|&n| {
        if game_anchors::u32_at(ram, n + 0x0C) != FIELD_ACTOR_TICK
            || game_anchors::u16_at(ram, n + 0x50) != u16::from(target)
        {
            return None;
        }
        let seat = game_anchors::u32_at(ram, n + 0x94);
        let leg = in_ram(seat).then(|| bytes_at(ram, seat, 3)).flatten()?;
        if game_anchors::u32_at(ram, n + 0x10) & HALT == 0 {
            return (leg[..2] == [0xCC, target] && matches!(leg[2], 0x85 | 0x8E | 0x8F))
                .then_some((target, FACE_LANDED));
        }
        (leg[0] & 0x80 != 0 && matches!(leg[0] & 0x7F, 0x37 | 0x41))
            .then(|| (target, game_anchors::i16_at(ram, n + 0x54)))
    })
}

/// A gate op aimed at a placement still turning on a FaceTarget leg: the op
/// at the PC is a cross-context one aimed at the node whose flat index
/// `+0x50` is the target byte, and that node carries the halt bit with
/// `CC <id> 85|8E|8F` seated on its `+0x94`. The record runs on past the arm
/// (`0x801E2148..0x801E21DC`) and the dispatcher prologue returns its next op
/// on that actor at its own PC every frame until the leg's terminal frame
/// drops the halt (`FUN_8003774C`, `0x80038004`), so the PC says nothing about
/// how far the turn has run; its `+0x54` (the frame step a tick) does.
/// `conc3_ceremony_mist_monsters` is parked on `B2 40 18` with flat 64 six
/// frames into the `CC 40 85 0F 00 3D` before it, and flat 61 twelve into
/// the `CC 3D 85 0F 00 40` two passes earlier; met on the PC alone, the
/// engine's frame stood flat 61's turn one pass past the displayed frame's.
fn turning_target(ram: &[u8], nodes: &[u32], op: u8, target: Option<u8>) -> Option<(u8, i16)> {
    if op & 0x80 == 0 {
        return None;
    }
    let target = target.filter(|&t| t != 0xF8 && t != 0xFB)?;
    nodes.iter().find_map(|&n| {
        if game_anchors::u32_at(ram, n + 0x0C) != FIELD_ACTOR_TICK
            || game_anchors::u16_at(ram, n + 0x50) != u16::from(target)
            || game_anchors::u32_at(ram, n + 0x10) & HALT == 0
        {
            return None;
        }
        let seat = game_anchors::u32_at(ram, n + 0x94);
        let leg = in_ram(seat).then(|| bytes_at(ram, seat, 3)).flatten()?;
        (leg[..2] == [0xCC, target] && matches!(leg[2], 0x85 | 0x8E | 0x8F))
            .then(|| (target, game_anchors::i16_at(ram, n + 0x54)))
    })
}

/// The player's clip end-latch spin: the cross-context local-flag test
/// `AD F8 08`, which holds the record until the player's clip latches its
/// end bit.
fn on_player_latch(op: u8, operands: Option<Vec<u8>>) -> bool {
    op == 0xAD && operands.is_some_and(|o| o == [0xF8, 0x08])
}

/// Another actor's clip end-latch spin: `AD <t> 08` with `t` a placement or
/// object (not the player `0xF8` or the system channel `0xFB`), and that
/// actor's clip `+0x5C` and cursor `+0x68`, off the node whose flat index
/// `+0x50` is `t`. A reversed clip (`+0x62 & 0x80`) counts its cursor down, which the
/// gate's "run as far" test does not read, so it names none.
///
/// `urudre2_dark_floor`'s record (flat `55`) binds the figure and Noa in one
/// pass (`A2 25 13`, `A2 28 0C`) and parks on `AD 28 08`. The bind's own clip
/// call (`0x801DEAB4`) steps the new cursor once and the actor's tick
/// (`0x8003BDCC`) once more, both before the pass's pose read
/// (`0x8001BAC0`), so the bind pass draws the clip at two steps: Noa's `96`
/// on a `32` step is one pass past the bind, and the screen, two passes
/// behind the RAM, shows the pass before it.
fn clip_latch(
    ram: &[u8],
    nodes: &[u32],
    op: u8,
    operands: Option<Vec<u8>>,
) -> Option<(u8, u8, i16)> {
    let o = operands.filter(|o| op == 0xAD && o.len() == 2 && o[1] == 0x08)?;
    let target = o[0];
    if target == 0xF8 || target == 0xFB {
        return None;
    }
    nodes.iter().find_map(|&n| {
        let clip = game_anchors::i16_at(ram, n + 0x5C);
        (game_anchors::u32_at(ram, n + 0x0C) == FIELD_ACTOR_TICK
            && game_anchors::u16_at(ram, n + 0x50) == u16::from(target)
            && game_anchors::u16_at(ram, n + 0x62) & 0x80 == 0
            && (1..0x100).contains(&clip))
        .then(|| (target, clip as u8, game_anchors::i16_at(ram, n + 0x68)))
    })
}

/// The field-script observables of one retail state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RetailScripts {
    /// Engaged contexts other than the system script and the player, in
    /// actor-list order.
    pub running: Vec<RetailScript>,
    /// Display frames left on a live camera-mover glide, when one is in
    /// flight (duration `+0x9E` less progress `+0x9C`).
    pub glide_left: Option<i32>,
    /// That mover's pair block (`+0x90`: `start`, `end` halfwords per axis),
    /// which holds the pose the glide set out from.
    pub glide_pairs: Option<[(i32, i32); 10]>,
    /// How many vsyncs the displayed frame is older than the RAM
    /// ([`crate::retail_compare_battle::display_lag_vsyncs`]): the field
    /// double-buffers the same way the battle does.
    pub display_lag: u16,
    /// The scene system script's PC (`+0x9E` of the node ticked by
    /// `FUN_801DA51C`): where the entry script's last pass parked.
    pub system_pc: Option<usize>,
    /// The scene system script's PC read off the actor pool, when no live
    /// list holds the node ([`pooled_system_pc`]): a battle capture's, whose
    /// field actors the fight has unlinked.
    pub pooled_system_pc: Option<usize>,
    /// The spawn the system script's last pass ended on, when its PC sits
    /// straight after a latched spawn arm `5x <lo> 44 <record> 21`
    /// ([`system_spawn_arm`]): the spawned record's flat index and the
    /// latch.
    pub system_spawn: Option<(u16, u16)>,
    /// The field pager mid-page: its typing row's window index and reveal
    /// counter, while `_DAT_801F2734` is the typing state `0x0B`
    /// ([`pager_typing`]).
    pub typing: Option<(u8, i32)>,
    /// The field pager in another arm of a page (a load, a scroll, a
    /// completing press), its rows as offsets into the first running
    /// record ([`pager_phase`]).
    pub pager: Option<PagerPhase>,
    /// The live mover sits behind a node other than an engaged record: the
    /// record that armed it was not its list's last node, so the sweep
    /// reached the mover on the arming frame and it credited the step there
    /// (`ScriptGate::glide_lead`, [`mover_ticked_on_arming_frame`]).
    pub glide_arm_credited: bool,
}

/// Whether the mover at `nodes[i]` ran its first tick on the game frame that
/// armed it. The sweep `FUN_8002519C` loads a node's `next` before it calls
/// the handler (`lw s1,0x0(s1)` at `0x800251D8`, the `jalr` at
/// `0x800252B4`), and the spawn links the new mover at its list's tail
/// (`FUN_80020454`). A mover right behind an engaged record was spawned by
/// that record as the tail, which the sweep had already passed; one behind
/// any other node (`map01`'s credits record with the ambient emitter
/// `FUN_801D6058` between them) was reached on the same frame. A re-armed
/// mover keeps its old place, behind the record or not, and the rule holds.
fn mover_ticked_on_arming_frame(ram: &[u8], nodes: &[u32], i: usize) -> bool {
    let Some(&prev) = i.checked_sub(1).and_then(|p| nodes.get(p)) else {
        return false;
    };
    let engaged_record = game_anchors::u32_at(ram, prev + 0x0C) == FIELD_ACTOR_TICK
        && game_anchors::u32_at(ram, prev + 0x10) & ENGAGED != 0;
    game_anchors::u32_at(ram, prev) == nodes[i] && !engaged_record
}

/// The pager state word `_DAT_801F2734` (field overlay).
const PAGER_STATE: u32 = 0x801F_2734;
/// The reveal counter `_DAT_801F2748`: units of the typing row drawn.
const PAGER_REVEAL: u32 = 0x801F_2748;
/// The row table's last index `_DAT_801F3530`: the row being typed.
const PAGER_LAST_ROW: u32 = 0x801F_3530;
/// Pager state `0x0B`: typing the row at the last index.
const PAGER_TYPING: i32 = 0x0B;
/// `_DAT_801F273C`: the calls the box stays gone after a `0x48` collapse.
const PAGER_GONE: u32 = 0x801F_273C;
/// The scroll word `_DAT_801F2738`.
const PAGER_SCROLL: u32 = 0x801F_2738;
/// The scroll speed and skip latch `_DAT_801F2750`.
const PAGER_SPEED: u32 = 0x801F_2750;
/// The row table `_DAT_801F3540[]`: a pointer to each row's `0x1F` lead.
const PAGER_ROWS: u32 = 0x801F_3540;
/// Slots of the row table read: the three-row window and the row a scroll
/// brings in under it.
const PAGER_ROW_SLOTS: u32 = 4;
/// The pager actor's tick word (`FUN_801D84D0`, spawned from the template at
/// `0x801F2760`).
const PAGER_TICK: u32 = 0x801D_84D0;
/// The pager actor's picker slide count (`+0x54`): the sentinel `0x309`
/// before the slide's first call, then `0x18` down to `0` by the frame step
/// ([`legaia_engine_dialog::dialog_picker_slide`]).
const PAGER_SLIDE_COUNT: u32 = 0x54;

/// The pager's arm and rows when it stands between a page's press and its
/// wait in an arm other than the typing one ([`PagerPhase::applies`]),
/// with every row pointer taken as an offset from `base`, the record's
/// script start. A row outside the record leaves it `None`.
pub fn pager_phase(ram: &[u8], base: u32) -> Option<PagerPhase> {
    let state = u8::try_from(game_anchors::u32_at(ram, PAGER_STATE)).ok()?;
    if !PagerPhase::applies(state) {
        return None;
    }
    let mut rows = Vec::new();
    for i in 0..PAGER_ROW_SLOTS {
        let p = game_anchors::u32_at(ram, PAGER_ROWS + 4 * i);
        if p == 0 {
            break;
        }
        rows.push(usize::try_from(p.checked_sub(base)?).ok()?);
    }
    // A picker arm's counter is the menu's slide count, not the reveal.
    let counter = if PagerPhase::is_picker(state) {
        let node = actor_nodes(ram)
            .into_iter()
            .find(|&n| game_anchors::u32_at(ram, n + 0x0C) == PAGER_TICK)?;
        i32::from(game_anchors::i16_at(ram, node + PAGER_SLIDE_COUNT))
    } else if state == 0x02 {
        // A fresh box's load call waits out the gone countdown a `0x48`
        // collapse left (`0x801D8630..0x801D864C`).
        game_anchors::u32_at(ram, PAGER_GONE) as i32
    } else {
        game_anchors::u32_at(ram, PAGER_REVEAL) as i32
    };
    Some(PagerPhase {
        state,
        rows,
        scroll: game_anchors::u32_at(ram, PAGER_SCROLL) as i32,
        counter,
        speed: game_anchors::u32_at(ram, PAGER_SPEED) as i32,
    })
}

/// The pager's typing row and reveal counter when the state holds a page
/// still being typed (`FUN_801D84D0` state `0x0B`, `0x801D89B8`).
pub fn pager_typing(ram: &[u8]) -> Option<(u8, i32)> {
    if game_anchors::u32_at(ram, PAGER_STATE) as i32 != PAGER_TYPING {
        return None;
    }
    let row = u8::try_from(game_anchors::u32_at(ram, PAGER_LAST_ROW)).ok()?;
    let counter = game_anchors::u32_at(ram, PAGER_REVEAL) as i32;
    Some((row, counter))
}

fn in_ram(p: u32) -> bool {
    (p & 0xFFE0_0000) == 0x8000_0000
}

fn bytes_at(ram: &[u8], va: u32, len: usize) -> Option<Vec<u8>> {
    let lo = (va & 0x1F_FFFF) as usize;
    ram.get(lo..lo + len).map(<[u8]>::to_vec)
}

/// Every node on the actor lists, each once, in list order.
pub fn actor_nodes(ram: &[u8]) -> Vec<u32> {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for k in 0..ACTOR_LIST_SPAN {
        let mut p = game_anchors::u32_at(ram, ACTOR_LIST_HEADS + 4 * k);
        let mut n = 0;
        while in_ram(p) && n < ACTOR_LIST_MAX && seen.insert(p) {
            out.push(p);
            p = game_anchors::u32_at(ram, p);
            n += 1;
        }
    }
    out
}

impl RetailScripts {
    /// Read the field contexts of a retail state's RAM.
    pub fn from_ram(ram: &[u8]) -> Self {
        let player = game_anchors::player_ptr(ram);
        let mut out = Self {
            display_lag: crate::retail_compare_battle::display_lag_vsyncs(ram),
            typing: pager_typing(ram),
            ..Self::default()
        };
        let nodes = actor_nodes(ram);
        for (i, &node) in nodes.iter().enumerate() {
            let tick = game_anchors::u32_at(ram, node + 0x0C);
            let flags = game_anchors::u32_at(ram, node + 0x10);
            let id = game_anchors::u16_at(ram, node + 0x50);
            if tick == CAMERA_MOVER_TICK && flags & DEAD == 0 && out.glide_left.is_none() {
                out.glide_arm_credited = mover_ticked_on_arming_frame(ram, &nodes, i);
                let left = i32::from(game_anchors::i16_at(ram, node + 0x9E))
                    - i32::from(game_anchors::i16_at(ram, node + 0x9C));
                out.glide_left = Some(left.max(0));
                let block = game_anchors::u32_at(ram, node + 0x90);
                out.glide_pairs = in_ram(block).then(|| {
                    std::array::from_fn(|i| {
                        let at = block + 4 * i as u32;
                        (
                            i32::from(game_anchors::i16_at(ram, at)),
                            i32::from(game_anchors::i16_at(ram, at + 2)),
                        )
                    })
                });
                continue;
            }
            let base = game_anchors::u32_at(ram, node + 0x90);
            if !in_ram(base) {
                continue;
            }
            if tick == SYSTEM_SCRIPT_TICK && out.system_pc.is_none() {
                out.system_pc = usize::try_from(game_anchors::i16_at(ram, node + 0x9E)).ok();
                out.system_spawn = out.system_pc.and_then(|pc| {
                    let lead = pc.checked_sub(SPAWN_ARM_LEN)?;
                    system_spawn_arm(&bytes_at(ram, base + lead as u32, SPAWN_ARM_LEN)?)
                });
                continue;
            }
            let head = bytes_at(ram, base, RECORD_HEAD_LEN);
            if tick != FIELD_ACTOR_TICK || flags & ENGAGED == 0 || Some(node) == player {
                continue;
            }
            let pc = game_anchors::i16_at(ram, node + 0x9E);
            let (Ok(pc), Some(head)) = (usize::try_from(pc), head) else {
                continue;
            };
            let op = game_anchors::u8_at(ram, base.wrapping_add(pc as u32));
            if out.running.is_empty() {
                out.pager = pager_phase(ram, base);
            }
            let player_latch =
                on_player_latch(op, bytes_at(ram, base.wrapping_add(pc as u32 + 1), 2))
                    .then(|| player.map(|p| game_anchors::i16_at(ram, p + 0x68)))
                    .flatten();
            let clip_latch = clip_latch(
                ram,
                &nodes,
                op,
                bytes_at(ram, base.wrapping_add(pc as u32 + 1), 2),
            );
            let walk = walking_target(
                ram,
                &nodes,
                op,
                bytes_at(ram, base.wrapping_add(pc as u32 + 1), 1).map(|b| b[0]),
            );
            let face = turning_target(
                ram,
                &nodes,
                op,
                bytes_at(ram, base.wrapping_add(pc as u32 + 1), 1).map(|b| b[0]),
            );
            let tile_walk = tile_walk(
                ram,
                &nodes,
                node,
                op,
                bytes_at(ram, base.wrapping_add(pc as u32 + 1), 2),
            );
            out.running.push(RetailScript {
                flat_index: id,
                pc,
                wait: game_anchors::i16_at(ram, node + 0x54),
                op,
                player_latch,
                clip_latch,
                walk,
                tile_walk,
                face,
                head,
                latches: bytes_at(ram, base, pc + 1)
                    .map(|body| run_latches(&body, pc))
                    .unwrap_or_default(),
            });
        }
        if out.system_pc.is_none() {
            out.pooled_system_pc = pooled_system_pc(ram);
        }
        out
    }
}

/// Bytes of a latched spawn arm: `5x <lo>` (SysFlag.Set), `44 <record>`
/// (SPAWN_RECORD), `21` (the frame boundary).
const SPAWN_ARM_LEN: usize = 5;

/// The spawned record's flat index and the latch of a latched spawn arm
/// `5x <lo> 44 <record> 21` ([`SPAWN_ARM_LEN`] bytes ending at the system
/// script's PC), `None` for any other lead.
///
/// A scene entry that starts its cutscene from the system loop sets the
/// one-shot latch, spawns the record and ends the pass on the `21`
/// (`town0e` `P1[0]` `+0xA1`: `75 F1 07 00`, `55 F1`, `44 2E`, `21`). The
/// spawned record then holds the player (`+0x10 & 0x80000`), and the
/// system tick `FUN_801DA51C` opens no new pass while it does
/// (`0x801DA794..0x801DA7AC`): retail's system context stays on the PC
/// after the `21` for the whole cutscene, its loop body never run.
pub fn system_spawn_arm(lead: &[u8]) -> Option<(u16, u16)> {
    match *lead {
        [set, lo, 0x44, record, 0x21] if set & 0xF0 == 0x50 => Some((
            u16::from(record),
            (u16::from(set & 0x0F) << 8) | u16::from(lo),
        )),
        _ => None,
    }
}

/// The actor pool's pointer table (`0x8007C370`, the allocator pair
/// `FUN_80020454` / `FUN_80020DE0`) and how many slots it holds: node `i` is
/// `0x8007C5AC + i * 0xD8`.
const ACTOR_POOL: u32 = 0x8007_C370;
const ACTOR_POOL_SLOTS: u32 = 0x8F;

/// The PC of the one pool node still carrying the scene system script's tick
/// and channel id (`+0x0C = FUN_801DA51C`, `+0x50 = 0xFB`), `None` when none
/// or several do. A battle takes the field's actors off the lists the
/// field tick walks, and the system node keeps the PC its last pass parked
/// on: `town0b`'s Gimard raid captures hold it on `+0x455`.
fn pooled_system_pc(ram: &[u8]) -> Option<usize> {
    let mut found = None;
    for i in 0..ACTOR_POOL_SLOTS {
        let node = game_anchors::u32_at(ram, ACTOR_POOL + 4 * i);
        if !in_ram(node)
            || game_anchors::u32_at(ram, node + 0x0C) != SYSTEM_SCRIPT_TICK
            || game_anchors::u16_at(ram, node + 0x50) != 0xFB
            || !in_ram(game_anchors::u32_at(ram, node + 0x90))
        {
            continue;
        }
        if found.is_some() {
            return None;
        }
        found = usize::try_from(game_anchors::i16_at(ram, node + 0x9E)).ok();
    }
    found
}

/// The engine context running the same record as `script`, if any.
pub fn find_engine_context<'a>(
    contexts: &'a [EngineContext],
    script: &RetailScript,
) -> Option<&'a EngineContext> {
    contexts.iter().find(|c| c.head == script.head)
}

/// The gate for a retail state's first running context, if any.
pub fn script_gate_from_retail(scripts: &RetailScripts) -> Option<ScriptGate> {
    scripts.running.first().map(|s| ScriptGate {
        flat_index: s.flat_index,
        head: s.head.clone(),
        pc: s.pc,
        wait: s.wait.max(0),
        op: s.op,
        glide_left: scripts.glide_left,
        glide_lead: scripts
            .glide_left
            .filter(|_| scripts.glide_arm_credited)
            .map(|_| i32::from(scripts.display_lag / 2).max(1)),
        retire_watch: std::cell::Cell::new((false, false)),
        system_pc: scripts.system_pc,
        resumed_early: std::cell::Cell::new(false),
        page_up_since: std::cell::Cell::new(None),
        typing: scripts.typing.filter(|_| s.op & 0x7F < 0x20),
        // A text op takes the mid-page arms ([`displayed_script_gate_from_retail`]
        // adds the `0x48` collapse to a gate past the box).
        pager: scripts
            .pager
            .clone()
            .filter(|p| s.op & 0x7F < 0x20 && !PagerPhase::is_collapse(p.state)),
        latch: s.player_latch,
        clip_latch: s.clip_latch,
        clip_latch_met: std::cell::Cell::new(false),
        walk: s.walk,
        tile_walk: s.tile_walk,
        face: s.face,
    })
}

/// The gate the capture's **displayed frame** sits at:
/// [`script_gate_from_retail`] with the wait taken back by the display lag.
/// The RAM channels are sampled on the RAM's phase; the frame on the TV is
/// two game frames older. `minigame_dance_pcsx` is parked `21` vsyncs into
/// the `0x4A` after a subtractive white walk-in (`34 01 FF FF FF 1E`, `27`
/// vsyncs after the eighth a white blend-2 target loses) on a step-`3`
/// frame: gated on the RAM's wait the engine frame was darkened six vsyncs
/// past the one retail shows.
pub fn displayed_script_gate_from_retail(scripts: &RetailScripts) -> Option<ScriptGate> {
    let mut g = script_gate_from_retail(scripts)?;
    g.wait = (i32::from(g.wait) - i32::from(scripts.display_lag)).max(0) as i16;
    // A gate past a page's `0x48` press carries the collapse: the press is
    // the displayed frame's instant, which the replay's quicker paging
    // re-times against the glide and the walks the RAM gate waits on
    // (`ScriptGate::met`). The state channels keep the RAM gate's legs.
    if g.op & 0x7F >= 0x20
        && let Some(p) = scripts
            .pager
            .as_ref()
            .filter(|p| PagerPhase::is_collapse(p.state))
    {
        g.pager = Some(p.clone());
    }
    // A text gate mid-page keeps the RAM's pager phase: the child meets it on
    // the engine's own pager and takes its frame `display_lag` ticks back
    // ([`ScriptGate::takes_displayed_frame`]). Two calls back from a box's
    // first typing calls the pager had not drawn the box yet, which no
    // reveal counter names.
    if let Some(left) = g.glide_left.as_mut() {
        *left += i32::from(scripts.display_lag);
    }
    // A leg spends one unit a vsync, so the displayed frame's leg had
    // `display_lag` units fewer behind it.
    if let Some((_, accum)) = g.walk.as_mut().filter(|(_, a)| *a != FACE_LANDED) {
        *accum = (i32::from(*accum) - i32::from(scripts.display_lag)).max(0) as i16;
    }
    Some(g)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A RAM image with one actor list: the scene system context (tick
    /// `FUN_801DA51C`) and one engaged spawned record, linked from the first
    /// list head. Only the record runs.
    #[test]
    fn engaged_contexts_are_read_off_the_actor_lists() {
        fn w32(ram: &mut [u8], va: u32, v: u32) {
            let o = (va & 0x1F_FFFF) as usize;
            ram[o..o + 4].copy_from_slice(&v.to_le_bytes());
        }
        fn w16(ram: &mut [u8], va: u32, v: u16) {
            let o = (va & 0x1F_FFFF) as usize;
            ram[o..o + 2].copy_from_slice(&v.to_le_bytes());
        }
        let mut ram = vec![0u8; 0x20_0000];
        let (sys, rec) = (0x8010_0000u32, 0x8010_1000u32);
        let (sys_base, rec_base) = (0x8012_0000u32, 0x8012_1000u32);
        w32(&mut ram, ACTOR_LIST_HEADS, sys);
        w32(&mut ram, sys, rec);
        w32(&mut ram, sys + 0x0C, 0x801D_A51C);
        w32(&mut ram, sys + 0x10, ENGAGED);
        w16(&mut ram, sys + 0x50, 0xFB);
        w32(&mut ram, sys + 0x90, sys_base);
        w32(&mut ram, rec + 0x0C, FIELD_ACTOR_TICK);
        w32(&mut ram, rec + 0x10, ENGAGED);
        w16(&mut ram, rec + 0x50, 13);
        w16(&mut ram, rec + 0x54, 48);
        w32(&mut ram, rec + 0x90, rec_base);
        w16(&mut ram, rec + 0x9E, 7);
        // `koin3` P2[6]'s run onto its last wait: `55 9C`, `51 34`, then a
        // `4A` the PC is parked on.
        let body = (rec_base & 0x1F_FFFF) as usize;
        ram[body..body + 7].copy_from_slice(&[0x55, 0x9C, 0x51, 0x34, 0x4A, 0x1E, 0x00]);
        ram[body + 7] = 0x4A;
        ram[(sys_base & 0x1F_FFFF) as usize] = 0x24;
        let s = RetailScripts::from_ram(&ram);
        assert_eq!(s.running.len(), 1);
        let r = &s.running[0];
        assert_eq!((r.flat_index, r.pc, r.wait, r.op), (13, 7, 48, 0x4A));
        assert_eq!(r.latches, vec![0x59C, 0x134]);
        // A non-adaptive step (mode word clear) is one vsync a frame, so the
        // displayed frame is two vsyncs into the wait behind the RAM.
        assert_eq!(s.display_lag, 2);
        assert_eq!(script_gate_from_retail(&s).map(|g| g.wait), Some(48));
        assert_eq!(
            displayed_script_gate_from_retail(&s).map(|g| g.wait),
            Some(46)
        );
        // A disengaged context is not running.
        w32(&mut ram, rec + 0x10, 0);
        assert!(RetailScripts::from_ram(&ram).running.is_empty());
    }

    /// A system node no list links (a battle capture's) is read off the
    /// actor pool; a second candidate makes the read ambiguous, and a live
    /// list's node wins over the pool.
    /// A system pass that ends on a latched spawn names the record and the
    /// latch (`town0e` `P1[0]` `+0xA5..+0xAA`); any other lead names none.
    #[test]
    fn a_latched_spawn_arm_names_its_record_and_latch() {
        assert_eq!(
            system_spawn_arm(&[0x55, 0xF1, 0x44, 0x2E, 0x21]),
            Some((0x2E, 0x5F1))
        );
        assert_eq!(
            system_spawn_arm(&[0x56, 0xA9, 0x44, 0x2E, 0x21]),
            Some((0x2E, 0x6A9))
        );
        // A clear, a missing frame boundary, a non-spawn: no arm.
        assert_eq!(system_spawn_arm(&[0x65, 0xF1, 0x44, 0x2E, 0x21]), None);
        assert_eq!(system_spawn_arm(&[0x55, 0xF1, 0x44, 0x2E, 0x24]), None);
        assert_eq!(system_spawn_arm(&[0x55, 0xF1, 0x4A, 0x2E, 0x21]), None);
    }

    #[test]
    fn a_battle_capture_reads_the_system_pc_off_the_pool() {
        fn w32(ram: &mut [u8], va: u32, v: u32) {
            let o = (va & 0x1F_FFFF) as usize;
            ram[o..o + 4].copy_from_slice(&v.to_le_bytes());
        }
        fn w16(ram: &mut [u8], va: u32, v: u16) {
            let o = (va & 0x1F_FFFF) as usize;
            ram[o..o + 2].copy_from_slice(&v.to_le_bytes());
        }
        let mut ram = vec![0u8; 0x20_0000];
        let node = |i: u32| 0x8007_C5ACu32 + i * 0xD8;
        for i in 0..ACTOR_POOL_SLOTS {
            w32(&mut ram, ACTOR_POOL + 4 * i, node(i));
        }
        let sys = node(19);
        w32(&mut ram, sys + 0x0C, SYSTEM_SCRIPT_TICK);
        w16(&mut ram, sys + 0x50, 0xFB);
        w32(&mut ram, sys + 0x90, 0x800E_242D);
        w16(&mut ram, sys + 0x9E, 0x455);
        let s = RetailScripts::from_ram(&ram);
        assert_eq!((s.system_pc, s.pooled_system_pc), (None, Some(0x455)));
        let other = node(40);
        w32(&mut ram, other + 0x0C, SYSTEM_SCRIPT_TICK);
        w16(&mut ram, other + 0x50, 0xFB);
        w32(&mut ram, other + 0x90, 0x800E_242D);
        assert_eq!(RetailScripts::from_ram(&ram).pooled_system_pc, None);
        w32(&mut ram, other + 0x0C, 0);
        w32(&mut ram, ACTOR_LIST_HEADS, sys);
        let s = RetailScripts::from_ram(&ram);
        assert_eq!((s.system_pc, s.pooled_system_pc), (Some(0x455), None));
    }

    /// A gate op aimed at a placement still walking the compass leg the
    /// record armed carries that leg's spent units; a target with no leg on
    /// its `+0x94`, or one whose halt bit is down, carries nothing.
    #[test]
    fn a_gate_held_behind_a_walking_placement_carries_the_leg() {
        fn w32(ram: &mut [u8], va: u32, v: u32) {
            let o = (va & 0x1F_FFFF) as usize;
            ram[o..o + 4].copy_from_slice(&v.to_le_bytes());
        }
        fn w16(ram: &mut [u8], va: u32, v: u16) {
            let o = (va & 0x1F_FFFF) as usize;
            ram[o..o + 2].copy_from_slice(&v.to_le_bytes());
        }
        let mut ram = vec![0u8; 0x20_0000];
        let (walker, seat) = (0x8010_2000u32, 0x8012_2000u32);
        w32(&mut ram, walker + 0x0C, FIELD_ACTOR_TICK);
        w32(&mut ram, walker + 0x10, HALT);
        w16(&mut ram, walker + 0x50, 59);
        w16(&mut ram, walker + 0x54, 8);
        w32(&mut ram, walker + 0x94, seat);
        // `town0c` `P1[21]`: `C1 3B 02 46` seated on flat 59.
        let o = (seat & 0x1F_FFFF) as usize;
        ram[o..o + 4].copy_from_slice(&[0xC1, 0x3B, 0x02, 0x46]);
        let nodes = [walker];
        assert_eq!(walking_target(&ram, &nodes, 0xC1, Some(59)), Some((59, 8)));
        // Not a cross-context op, the player, or another target.
        assert_eq!(walking_target(&ram, &nodes, 0x41, Some(59)), None);
        assert_eq!(walking_target(&ram, &nodes, 0xC1, Some(0xF8)), None);
        assert_eq!(walking_target(&ram, &nodes, 0xC1, Some(58)), None);
        // A seated rotate is not a walk.
        ram[o] = 0xB8;
        assert_eq!(walking_target(&ram, &nodes, 0xC1, Some(59)), None);
        ram[o] = 0xC1;
        // The landing drops the halt bit.
        w32(&mut ram, walker + 0x10, 0);
        assert_eq!(walking_target(&ram, &nodes, 0xC1, Some(59)), None);
        // The displayed frame is the display lag's vsyncs into the leg less.
        let scripts = RetailScripts {
            running: vec![RetailScript {
                flat_index: 57,
                pc: 0xD9,
                wait: 0,
                op: 0xC1,
                head: vec![0x25],
                latches: Vec::new(),
                player_latch: None,
                clip_latch: None,
                walk: Some((59, 8)),
                tile_walk: None,
                face: None,
            }],
            display_lag: 4,
            ..RetailScripts::default()
        };
        assert_eq!(
            script_gate_from_retail(&scripts).and_then(|g| g.walk),
            Some((59, 8))
        );
        assert_eq!(
            displayed_script_gate_from_retail(&scripts).and_then(|g| g.walk),
            Some((59, 4))
        );
    }

    /// A gate op aimed at a placement still turning on the FaceTarget leg the
    /// record armed carries the leg's spent budget frames, untaken back (the
    /// child retakes the frame instead); a landed turn is the walk gate's
    /// [`FACE_LANDED`], not this.
    #[test]
    fn a_gate_held_behind_a_turning_placement_carries_the_turn() {
        fn w32(ram: &mut [u8], va: u32, v: u32) {
            let o = (va & 0x1F_FFFF) as usize;
            ram[o..o + 4].copy_from_slice(&v.to_le_bytes());
        }
        fn w16(ram: &mut [u8], va: u32, v: u16) {
            let o = (va & 0x1F_FFFF) as usize;
            ram[o..o + 2].copy_from_slice(&v.to_le_bytes());
        }
        let mut ram = vec![0u8; 0x20_0000];
        let (turner, seat) = (0x8010_2000u32, 0x8012_2000u32);
        w32(&mut ram, turner + 0x0C, FIELD_ACTOR_TICK);
        w32(&mut ram, turner + 0x10, HALT);
        w16(&mut ram, turner + 0x50, 0x40);
        w16(&mut ram, turner + 0x54, 6);
        w32(&mut ram, turner + 0x94, seat);
        // `conc3` `P2[10]`: `CC 40 85 0F 00 3D` seated on flat 64.
        let o = (seat & 0x1F_FFFF) as usize;
        ram[o..o + 6].copy_from_slice(&[0xCC, 0x40, 0x85, 0x0F, 0x00, 0x3D]);
        let nodes = [turner];
        assert_eq!(
            turning_target(&ram, &nodes, 0xB2, Some(0x40)),
            Some((0x40, 6))
        );
        assert_eq!(walking_target(&ram, &nodes, 0xB2, Some(0x40)), None);
        // Not a cross-context op, the player, or another target.
        assert_eq!(turning_target(&ram, &nodes, 0x32, Some(0x40)), None);
        assert_eq!(turning_target(&ram, &nodes, 0xB2, Some(0xF8)), None);
        assert_eq!(turning_target(&ram, &nodes, 0xB2, Some(0x3D)), None);
        // A compass walk is not a turn.
        ram[o..o + 4].copy_from_slice(&[0xC1, 0x40, 0x02, 0x46]);
        assert_eq!(turning_target(&ram, &nodes, 0xB2, Some(0x40)), None);
        ram[o..o + 4].copy_from_slice(&[0xCC, 0x40, 0x85, 0x0F]);
        // The terminal frame drops the halt: the walk gate's landed turn.
        w32(&mut ram, turner + 0x10, 0);
        assert_eq!(turning_target(&ram, &nodes, 0xB2, Some(0x40)), None);
        assert_eq!(
            walking_target(&ram, &nodes, 0xB2, Some(0x40)),
            Some((0x40, FACE_LANDED))
        );
        let scripts = RetailScripts {
            running: vec![RetailScript {
                flat_index: 90,
                pc: 4292,
                wait: 0,
                op: 0xB2,
                head: vec![0x07],
                latches: Vec::new(),
                player_latch: None,
                clip_latch: None,
                walk: None,
                tile_walk: None,
                face: Some((0x40, 6)),
            }],
            display_lag: 6,
            ..RetailScripts::default()
        };
        let g = displayed_script_gate_from_retail(&scripts).expect("a gate");
        assert_eq!(g.face, Some((0x40, 6)));
        assert!(g.takes_displayed_frame());
    }

    /// A text gate caught while the pager types (state `0x0B`) carries the
    /// typing row and reveal counter, taken two pager calls back for the
    /// displayed frame; a gate parked on `AD F8 08` carries the player's
    /// clip cursor.
    #[test]
    fn a_mid_page_text_gate_and_a_player_latch_gate_carry_their_progress() {
        fn w32(ram: &mut [u8], va: u32, v: u32) {
            let o = (va & 0x1F_FFFF) as usize;
            ram[o..o + 4].copy_from_slice(&v.to_le_bytes());
        }
        let mut ram = vec![0u8; 0x20_0000];
        assert_eq!(pager_typing(&ram), None);
        w32(&mut ram, PAGER_STATE, 0x0B);
        w32(&mut ram, PAGER_LAST_ROW, 1);
        w32(&mut ram, PAGER_REVEAL, 19);
        assert_eq!(pager_typing(&ram), Some((1, 19)));
        let script = |op: u8| RetailScript {
            flat_index: 9,
            pc: 64,
            wait: 0,
            op,
            head: vec![0x1F],
            latches: Vec::new(),
            player_latch: (op == 0xAD).then_some(219),
            clip_latch: None,
            walk: None,
            tile_walk: None,
            face: None,
        };
        let scripts = RetailScripts {
            running: vec![script(0x1F)],
            display_lag: 4,
            typing: pager_typing(&ram),
            ..RetailScripts::default()
        };
        assert_eq!(
            script_gate_from_retail(&scripts).and_then(|g| g.typing),
            Some((1, 19))
        );
        // The displayed frame keeps the RAM's phase: the child takes it the
        // display lag back from the tick it meets the gate on.
        let shown = displayed_script_gate_from_retail(&scripts).unwrap();
        assert_eq!(shown.typing, Some((1, 19)));
        assert!(shown.takes_displayed_frame());
        // A page turned onto under the held rows: state 5, the row table's
        // pointers as record offsets.
        let base = 0x8012_6000u32;
        w32(&mut ram, PAGER_STATE, 0x05);
        w32(&mut ram, PAGER_ROWS, base + 0x6A5);
        w32(&mut ram, PAGER_ROWS + 4, base + 0x6CA);
        assert_eq!(
            pager_phase(&ram, base),
            Some(PagerPhase {
                state: 0x05,
                rows: vec![0x6A5, 0x6CA],
                scroll: 0,
                counter: 19,
                speed: 0,
            })
        );
        // A page that waits is no mid-page phase.
        w32(&mut ram, PAGER_STATE, 0x19);
        assert_eq!(pager_phase(&ram, base), None);
        // The pager word means nothing to a gate that is not on text.
        let scripts = RetailScripts {
            running: vec![script(0xAD)],
            ..scripts
        };
        let g = script_gate_from_retail(&scripts).unwrap();
        assert_eq!((g.typing, g.latch), (None, Some(219)));
        assert!(g.pager.is_none());
        assert!(on_player_latch(0xAD, Some(vec![0xF8, 0x08])));
        assert!(!on_player_latch(0xAD, Some(vec![0x31, 0x08])));
        // The `0x48` collapse is carried by the displayed gate past the box
        // and only there: the record ran on with the press (`juui1_vortex_gala_box`,
        // a `33` test behind the page), and a text op it parks on is the
        // next page, which the collapse does not describe.
        w32(&mut ram, PAGER_STATE, 0x0A);
        let collapse = pager_phase(&ram, base);
        assert_eq!(collapse.as_ref().map(|p| p.state), Some(0x0A));
        let past_box = RetailScripts {
            running: vec![script(0xB3)],
            pager: collapse.clone(),
            ..RetailScripts::default()
        };
        assert!(script_gate_from_retail(&past_box).unwrap().pager.is_none());
        let g = displayed_script_gate_from_retail(&past_box).unwrap();
        assert_eq!(g.pager.as_ref().map(|p| p.state), Some(0x0A));
        assert!(g.takes_displayed_frame());
        let on_text = RetailScripts {
            running: vec![script(0x1F)],
            pager: collapse,
            ..RetailScripts::default()
        };
        let g = displayed_script_gate_from_retail(&on_text).unwrap();
        assert!(g.pager.is_none());
    }

    /// A mover right behind the engaged record that spawned it as its list's
    /// tail first ticked a game frame later; one behind any other node (the
    /// ambient emitter on `map01`'s credits) ticked on the arming frame.
    #[test]
    fn a_mover_behind_another_node_credited_its_arming_frame() {
        fn w32(ram: &mut [u8], va: u32, v: u32) {
            let o = (va & 0x1F_FFFF) as usize;
            ram[o..o + 4].copy_from_slice(&v.to_le_bytes());
        }
        let mut ram = vec![0u8; 0x20_0000];
        let (record, emitter, mover) = (0x8010_0000u32, 0x8010_0200u32, 0x8010_0400u32);
        w32(&mut ram, record + 0x0C, FIELD_ACTOR_TICK);
        w32(&mut ram, record + 0x10, ENGAGED);
        w32(&mut ram, emitter + 0x0C, 0x801D_6058);
        w32(&mut ram, mover + 0x0C, CAMERA_MOVER_TICK);
        // record -> mover
        w32(&mut ram, record, mover);
        assert!(!mover_ticked_on_arming_frame(&ram, &[record, mover], 1));
        // record -> emitter -> mover
        w32(&mut ram, record, emitter);
        w32(&mut ram, emitter, mover);
        assert!(mover_ticked_on_arming_frame(
            &ram,
            &[record, emitter, mover],
            2
        ));
        // a list head has no node before it
        assert!(!mover_ticked_on_arming_frame(&ram, &[mover], 0));
    }

    /// `AD <t> 08` on a placement names the target and its clip cursor; the
    /// player's spin, another bit, a reversed clip or an unbound actor name
    /// none.
    #[test]
    fn a_placement_end_latch_spin_names_its_cursor() {
        let mut ram = vec![0u8; 0x20_0000];
        let n = 0x8008_2D74u32;
        let o = (n & 0x1F_FFFF) as usize;
        ram[o + 0x0C..o + 0x10].copy_from_slice(&FIELD_ACTOR_TICK.to_le_bytes());
        ram[o + 0x50..o + 0x52].copy_from_slice(&0x28u16.to_le_bytes());
        ram[o + 0x5C..o + 0x5E].copy_from_slice(&12u16.to_le_bytes());
        ram[o + 0x62..o + 0x64].copy_from_slice(&0x1Du16.to_le_bytes());
        ram[o + 0x68..o + 0x6A].copy_from_slice(&96u16.to_le_bytes());
        let nodes = [n];
        assert_eq!(
            clip_latch(&ram, &nodes, 0xAD, Some(vec![0x28, 0x08])),
            Some((0x28, 12, 96))
        );
        assert_eq!(clip_latch(&ram, &nodes, 0xAD, Some(vec![0xF8, 0x08])), None);
        assert_eq!(clip_latch(&ram, &nodes, 0xAD, Some(vec![0x28, 0x07])), None);
        assert_eq!(clip_latch(&ram, &nodes, 0xAC, Some(vec![0x28, 0x08])), None);
        ram[o + 0x62..o + 0x64].copy_from_slice(&0x9Du16.to_le_bytes());
        assert_eq!(clip_latch(&ram, &nodes, 0xAD, Some(vec![0x28, 0x08])), None);
    }
}
