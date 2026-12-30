//! What a battle move-VM part costs the frame that runs it, in PCSX-Redux
//! cycles, by the branches it takes: its tick `FUN_80021DF4` with the ops of
//! its program, its seating `FUN_80021B04`, its node in the actor render's
//! list walk `FUN_8001ADA4` and its way out of the list `FUN_8002519C`.
//!
//! Every figure is an interpreter count over the battle film states
//! (`retail-exec battle-cost --mode nodes`, `258` states of forty frames).
//! Nearly every branch reads one figure on every pass; what does not is said
//! at its constant. The figures leave out what other terms price: a node's
//! primitives, its sprite or ring build and its morph stage.

use legaia_engine_vm::move_vm::ActorState;

/// The part work of a stretch of passes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PartWork {
    /// Cycles of the parts' ticks, their programs' ops and their seating.
    pub cycles: u64,
    /// Parts whose program halted: each walks two more frames hidden and is
    /// unlinked on the next ([`UNLINK_CYCLES`]).
    pub halts: u32,
    /// Seats an effect script made from an actor's own tick
    /// ([`CUE_CYCLES`]).
    pub cues: u32,
    /// Range polls of the acting member's commits.
    pub polls: u32,
}

impl PartWork {
    /// The work past `before`, both running totals of one fight.
    pub fn since(&self, before: &Self) -> Self {
        Self {
            cycles: self.cycles.saturating_sub(before.cycles),
            halts: self.halts.saturating_sub(before.halts),
            cues: self.cues.saturating_sub(before.cues),
            polls: self.polls.saturating_sub(before.polls),
        }
    }

    /// Add `other`'s work to this total.
    pub fn add(&mut self, other: Self) {
        self.cycles += other.cycles;
        self.halts += other.halts;
        self.cues += other.cues;
        self.polls += other.polls;
    }
}

/// One op of the move VM `FUN_80023070` from its fetch to the next. The ops
/// the film states run; any other takes the mean of the plain stores,
/// `80`. Op `0x17`'s is its call outside the children it seats
/// ([`SEAT_CYCLES`]), `1538` to `1733`.
pub const fn op_cycles(op: u16) -> u32 {
    match op {
        0x04 | 0x2E => 79,
        0x07 => 81,
        0x08 | 0x09 => 47,
        0x0C => 88,
        0x0D | 0x11 => 59,
        0x13 => 183,
        0x14 => 89,
        0x15 | 0x18 => 65,
        0x17 => 1557,
        0x19 => 83,
        0x1F => 115,
        0x20 => 1363,
        0x23 => 163,
        0x24 => 101,
        0x39 => 73,
        _ => 80,
    }
}

/// A part's tick outside its ops: a transform node's and a mesh's, both
/// waiting; what the channel block adds (sub-modes `2` and `6`), what the
/// morph envelope adds (`+0x10 & 0x1000`, `FUN_800204F8`, which a halt skips),
/// and what entering the VM adds.
const TICK_NODE_CYCLES: u32 = 654;
const TICK_MESH_CYCLES: u32 = 698;
const TICK_CHANNELS_CYCLES: u32 = 155;
const TICK_ENVELOPE_CYCLES: u32 = 187;
const TICK_VM_CYCLES: u32 = 102;
/// A tick whose program halts leaves at `0x80022BC0`, ahead of the tails.
const TICK_HALT_CYCLES: u32 = 681;

/// How a tick left the move VM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TickEnd {
    /// The wait timer held it out.
    Waiting,
    Ran,
    Halted,
}

/// One tick of the part in `state`, its ops apart; `mesh` where its record
/// seats a library mesh.
///
/// REF: FUN_80021DF4
pub fn tick_cycles(state: &ActorState, mesh: bool, end: TickEnd) -> u32 {
    let channels = if matches!(state.move_submode, 2 | 6) {
        TICK_CHANNELS_CYCLES
    } else {
        0
    };
    if end == TickEnd::Halted {
        return TICK_HALT_CYCLES + channels;
    }
    let base = if mesh || channels != 0 {
        TICK_MESH_CYCLES
    } else {
        TICK_NODE_CYCLES
    };
    base + channels
        + if state.flags & 0x1000 != 0 {
            TICK_ENVELOPE_CYCLES
        } else {
            0
        }
        + if end == TickEnd::Ran {
            TICK_VM_CYCLES
        } else {
            0
        }
}

/// A part's seating outside its own first ops (`FUN_80021B04` and the pool's
/// allocation): a twelve-spark burst reads `20_454` over its spawner's tick.
///
/// REF: FUN_80021B04
pub const SEAT_CYCLES: u32 = 1704;

/// A halted part's node leaving the list (`FUN_80024DFC`, `FUN_800204A4` and
/// its clip's free): twelve at once read `3_600` to `4_600` over the passes
/// beside them.
///
/// REF: FUN_8002519C, FUN_800204A4
pub const UNLINK_CYCLES: u32 = 350;

/// What the effect script's step costs an actor's tick on the pass it seats
/// a part, over that seating: `5_200` to `6_200` in all on six such passes.
///
/// REF: FUN_801DEA50, FUN_801EC3E4
pub const CUE_CYCLES: u32 = 3500;

/// The walk past a hidden part's node (`+0x10 & 0xA`), or a node that draws
/// nothing.
pub const NODE_HIDDEN_CYCLES: u32 = 61;

/// The view depth a part's origin has to reach: one short of it, with its
/// scale up and no exempt bit (`+0x52 & 0x20`), leaves the walk behind its
/// transform, ahead of the probe, the build and the draw
/// (`0x8001B1A8..0x8001B1DC`).
pub const NODE_NEAR_DEPTH: f32 = 160.0;
/// The walk past such a node, the same on every one of five summon states.
pub const NODE_NEAR_CYCLES: u32 = 233;

/// The on-screen probe `FUN_8001B73C` by the point it leaves on: `145`
/// cycles on its first, `19` a point that fails before it, `59` a later
/// `RTPT` batch of three, `414` when all nine fail.
///
/// REF: FUN_8001B73C
pub const fn probe_cycles(first: Option<u32>) -> u32 {
    match first {
        Some(i) => 145 + 19 * i + 59 * (i / 3),
        None => 414,
    }
}

/// A drawn part's node in the list walk, by its path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodePath {
    /// The kind-`4` arm (a sprite, a ring), against the kind-`5` mesh.
    pub kind4: bool,
    /// `+0x72` is off unit scale.
    pub scaled: bool,
    /// The placement word `+0x52`: its `0x780` bits pick the arm of
    /// `FUN_8001CF50`.
    pub placement: u16,
    /// The point the on-screen probe left on.
    pub probe: Option<u32>,
}

impl NodePath {
    /// The node's cycles, its build, its morph stage and its dispatcher call
    /// apart. The four arms the states reach read one figure each; a scaled
    /// node adds `432` on both kinds.
    ///
    /// REF: FUN_8001ADA4, FUN_8001CF50
    pub fn cycles(&self) -> u32 {
        let base = if self.kind4 { 924 } else { 811 };
        let faced = match self.placement & 0x780 {
            0 => 0,
            // The screen-aligned billboard and its call.
            0x380 => 311 + 488,
            // The camera-locked arms.
            _ => 359 - 161,
        };
        base + faced
            + if self.scaled { 432 } else { 0 }
            + probe_cycles(self.probe)
            + if self.probe.is_none() { 11 } else { 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The walk's own figures off the interpreter's nodes: a unit and a
    /// scaled billboard spark on the probe's third point, one off screen, and
    /// a mesh part on the first.
    #[test]
    fn a_node_costs_its_path() {
        let spark = |scaled, probe| NodePath {
            kind4: true,
            scaled,
            placement: 0x380,
            probe,
        };
        assert_eq!(spark(false, Some(2)).cycles(), 1235 + 488 + 183);
        assert_eq!(spark(true, Some(2)).cycles(), 1667 + 488 + 183);
        assert_eq!(spark(true, None).cycles(), 1678 + 488 + 414);
        let mesh = NodePath {
            kind4: false,
            scaled: false,
            placement: 0,
            probe: Some(0),
        };
        assert_eq!(mesh.cycles(), 811 + 145);
    }

    /// The tick's branches: a spark's running, waiting and halting ticks, a
    /// mesh's under the envelope, and a bare node's wait.
    #[test]
    fn a_tick_costs_its_branches() {
        let spark = ActorState {
            move_submode: 2,
            ..Default::default()
        };
        assert_eq!(tick_cycles(&spark, true, TickEnd::Ran), 955);
        assert_eq!(tick_cycles(&spark, true, TickEnd::Waiting), 853);
        assert_eq!(tick_cycles(&spark, true, TickEnd::Halted), 836);
        let mesh = ActorState {
            flags: 0x1000,
            ..Default::default()
        };
        assert_eq!(tick_cycles(&mesh, true, TickEnd::Waiting), 885);
        assert_eq!(tick_cycles(&mesh, true, TickEnd::Halted), 681);
        assert_eq!(
            tick_cycles(&ActorState::default(), false, TickEnd::Waiting),
            654
        );
    }
}
