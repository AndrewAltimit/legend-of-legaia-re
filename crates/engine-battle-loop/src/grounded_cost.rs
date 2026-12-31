//! A battle frame's CPU work as one additive table of retail's own routines,
//! every term a cycle count read off the retail interpreter
//! (`psx_retail_exec::battle_cost`, `retail-exec battle-cost`) and none fitted
//! to a film: the dispatcher's leaves by the path each primitive takes, the
//! off-screen test by its exit, the body draw by its objects, its pose
//! decode by the cursor's path, its clip morph by its vertices, and the
//! frame's fixed routines by the actors they walk. Priced under
//! `WorldToggles::battle_grounded_frame_cost` ([`frame_terms`]); the fitted
//! leaves ([`crate::frame_clock::leaf_frame_work`]) stay the default.
//!
//! Where [`crate::derived_cost`] prices a class at its mean over the library
//! (a linked triangle, a keyframe decode, a body draw), this table follows
//! the branch: the two differ by what a fight's mix leaves of the mean, which
//! is the per-fight offset the fitted prices and the class means both carry.
//!
//! Every price is in CPU cycles on PCSX-Redux's clock (two an instruction,
//! one a data access), interrupts out; [`with_interrupts`] adds those.
//! `docs/subsystems/battle-stage-camera/frame-cost-grounded.md` ("The grounded table") has the
//! per-term error against the interpreter.
//!
//! REF: FUN_80043390, FUN_80044798, FUN_80048A08, FUN_8004998C, FUN_800495C8
//! REF: FUN_80049858, FUN_80028158, FUN_801D02C0, FUN_8002519C, FUN_80046A20
//! REF: FUN_8001ADA4, FUN_80021DF4, FUN_800480D8, FUN_8004DA00, FUN_801E0080
//! REF: FUN_80016B6C, FUN_80025EEC

use crate::derived_cost::{self as dc, DerivedUnits};
use legaia_engine_effects::part_cost as pc;

/// One leaf of the per-primitive dispatcher by the path a primitive takes
/// through its loop pass (loop head to the `bgtz t3` back edge), the
/// off-screen test `FUN_80044798`'s instructions left out of the two paths
/// that run it. `0` where the leaf has no such path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeafPaths {
    /// Dropped by the winding test (both halves, on a quad).
    pub winding: u16,
    /// Past the winding test, dropped under the near floor.
    pub near: u16,
    /// Dropped by the off-screen test, less the test's instructions.
    pub off_screen: u16,
    /// Linked past the off-screen test, less the test's instructions.
    pub linked_tested: u16,
    /// Linked on a leaf (or under a word) that runs no off-screen test.
    pub linked: u16,
}

const fn paths(
    winding: u16,
    near: u16,
    off_screen: u16,
    linked_tested: u16,
    linked: u16,
) -> LeafPaths {
    LeafPaths {
        winding,
        near,
        off_screen,
        linked_tested,
        linked,
    }
}

/// The leaves in [`dc::LEAF_COSTS`]' order (kinds `12..=17`, kind 18 on
/// banks 1 and 2, kind 19 on banks 1 and 2). Each path is one cycle count:
/// over the film states' frames (`retail-exec battle-cost --mode primhist`,
/// `195` states, three frames each, about `2.5` million primitives) every
/// pass of a leaf lands on its path's count plus the test's exit, to the
/// cycle. Kind 19's bank-1 leaf runs the test under a word carrying `0x40`
/// (the backdrop's) and links at `223` without it. Its bank-2 leaf holds the
/// same test (`andi v1,v1,0x40` at `0x80045AF0`), which no state reaches: those
/// two paths are its instructions counted, the test's call bank 1's own.
pub const LEAF_PATHS: [LeafPaths; 10] = [
    paths(69, 127, 0, 0, 152),
    paths(93, 144, 0, 0, 169),
    paths(63, 137, 161, 184, 0),
    paths(92, 121, 200, 223, 0),
    paths(68, 140, 164, 187, 0),
    paths(92, 120, 142, 215, 0),
    paths(68, 152, 176, 199, 0),
    paths(68, 146, 170, 193, 0),
    paths(92, 125, 139, 243, 223),
    paths(92, 125, 139, 227, 207),
];

/// What a quad costs over its leaf's path when its first half fails the
/// winding test and its second decides (`mfc2` / `and` / the branch at
/// `0x8004565C..0x80045668` on kind 19, three instructions).
pub const QUAD_SECOND_HALF_CYCLES: u32 = 6;
/// The loop's back edge and its delay slot, which close every pass outside
/// the leaf's own count.
pub const PRIM_BACK_EDGE_CYCLES: u32 = 4;
/// A linked quad of the tessellating leaf `0x80045BB4` (sixteen `GT3`),
/// and one it drops.
pub const SPLIT_QUAD_LINKED_CYCLES: u32 = 4890;
/// See [`SPLIT_QUAD_LINKED_CYCLES`].
pub const SPLIT_QUAD_DROPPED_CYCLES: u32 = 160;

/// One quad's loop pass through the tessellating leaf, back edge in: split
/// into its sixteen links, or dropped whole ahead of the split.
pub const fn split_quad_pass_cycles(dropped: bool) -> u32 {
    PRIM_BACK_EDGE_CYCLES
        + if dropped {
            SPLIT_QUAD_DROPPED_CYCLES
        } else {
            SPLIT_QUAD_LINKED_CYCLES
        }
}

/// How a primitive leaves its leaf, with what decides its cycles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeafPath {
    Winding,
    Near,
    /// Dropped by the off-screen test after `test` instructions of it.
    OffScreen {
        test: u32,
    },
    /// Linked, past `test` instructions of the off-screen test if the leaf
    /// ran it.
    Linked {
        test: Option<u32>,
    },
}

/// The off-screen test `FUN_80044798` on four screen corners in the order
/// it reads them (`s3`'s corner, then `SXY0..SXY2`): whether it rejects the
/// primitive, and the instructions it ran. It tests one edge at a time and
/// leaves an edge's test at the first corner inside it:
///
/// | Exit | Instructions |
/// |---|---|
/// | every `y < 0` | `25` |
/// | every `y >= 240` | `26 + 2k` |
/// | every `x <= 0` | `36 + 2(k + m)` |
/// | every `x >= 320` | `39 + 2(k + m + p)` |
/// | on screen | `30 + 2(k + m + p + q)` |
///
/// `k`, `m`, `p`, `q` are the one-based corners that end each edge's test.
/// So a primitive off the top costs `50` cycles of test and one off the
/// right edge `90` to `114`: a stage whose off-screen primitives leave by
/// the right edge costs a third more a primitive than one whose leave by
/// the top.
///
/// REF: FUN_80044798
pub fn off_screen_test(c: [(i32, i32); 4]) -> (bool, u32) {
    let first = |f: &dyn Fn(&(i32, i32)) -> bool| c.iter().position(f).map(|i| i as u32 + 1);
    let Some(k) = first(&|p| p.1 >= 0) else {
        return (true, 25);
    };
    let Some(m) = first(&|p| p.1 < 0xF0) else {
        return (true, 26 + 2 * k);
    };
    let Some(p) = first(&|p| p.0 > 0) else {
        return (true, 36 + 2 * (k + m));
    };
    let Some(q) = first(&|p| p.0 < 0x140) else {
        return (true, 39 + 2 * (k + m + p));
    };
    (false, 30 + 2 * (k + m + p + q))
}

/// The instructions of the shortest pass through the test.
const TEST_PASS_MIN: u32 = 38;

/// One primitive's loop pass on leaf row `row` ([`dc::leaf_row`]), back edge
/// in. `second_half` is a quad the second half's winding kept.
pub fn leaf_pass_cycles(row: usize, path: LeafPath, second_half: bool) -> u32 {
    let l = &LEAF_PATHS[row.min(LEAF_PATHS.len() - 1)];
    let half = if second_half {
        QUAD_SECOND_HALF_CYCLES
    } else {
        0
    };
    PRIM_BACK_EDGE_CYCLES
        + match path {
            LeafPath::Winding => u32::from(l.winding),
            LeafPath::Near => u32::from(l.near),
            LeafPath::OffScreen { test } => u32::from(l.off_screen) + 2 * test + half,
            LeafPath::Linked { test: Some(test) } if l.linked_tested != 0 => {
                u32::from(l.linked_tested) + 2 * test + half
            }
            LeafPath::Linked { .. } if l.linked != 0 => u32::from(l.linked) + half,
            // A leaf that always tests, asked without one: its shortest pass.
            LeafPath::Linked { .. } => u32::from(l.linked_tested) + 2 * TEST_PASS_MIN + half,
        }
}

/// Handler bank 0's leaves of kinds 18 (`0x80043DD4`) and 19 (`0x80043F10`),
/// which run a body with no far colour and no weight: no depth cue and no
/// off-screen test. The winding and linked paths are one count each over
/// three recorded states' frames (about `17_000` primitives); no state
/// reaches the near floor's, which are the linked ones less the instructions
/// the branch skips (`0x80043ED4..0x80043F00`, `0x8004401C..0x8004408C`).
pub const PLAIN_LEAF_PATHS: [LeafPaths; 2] = [paths(68, 125, 0, 0, 147), paths(92, 123, 0, 0, 179)];

/// [`leaf_pass_cycles`] on handler bank 0, whose other leaves are not
/// counted (`None`).
pub fn plain_leaf_pass_cycles(kind: u8, path: LeafPath, second_half: bool) -> Option<u32> {
    let l = PLAIN_LEAF_PATHS.get(usize::from(kind.checked_sub(18)?))?;
    let own = match path {
        LeafPath::Winding => l.winding,
        LeafPath::Near => l.near,
        LeafPath::OffScreen { .. } | LeafPath::Linked { .. } => l.linked,
    };
    Some(PRIM_BACK_EDGE_CYCLES + u32::from(own) + u32::from(second_half) * QUAD_SECOND_HALF_CYCLES)
}

/// A dispatcher call (one object) and one of its primitive groups, outside
/// the leaves' passes: the call's register save and colour set-up, the
/// group head and the leaf's entry. `253` and `116` on every frame read, the
/// calls and groups of a frame to within `30` cycles.
pub const DISPATCH_CALL_CYCLES: u32 = 253;
/// See [`DISPATCH_CALL_CYCLES`].
pub const DISPATCH_GROUP_CYCLES: u32 = 116;

/// The per-actor draw `FUN_80048A08` outside the dispatcher, its pose
/// decode, its clip morph and its shadow's build: fixed (with the two matrix
/// helpers it always calls), an object of the stream, and more for a party
/// seat's object (the three equipment-range tests a seat under `3` runs,
/// `0x80048C0C..0x80048D64`). `3072` calls over the film states read this
/// line at rms `82` cycles on the interpreter's own rotation counts; the
/// census's pose counts one axis rotation fewer a body than retail calls,
/// which the last `129` stands for.
pub const BODY_DRAW_CYCLES: u32 = 277 + 252 + 153 + 129;
/// See [`BODY_DRAW_CYCLES`].
pub const BODY_DRAW_OBJECT_CYCLES: u32 = 296;
/// See [`BODY_DRAW_CYCLES`].
pub const BODY_DRAW_PARTY_OBJECT_CYCLES: u32 = 79;
/// The three axis rotations the draw composes an object's matrix with, each
/// called only for a non-zero angle of the decoded pose (`beq a0,zero` at
/// `0x80048DEC` / `0x80048E0C` / `0x80048E2C`): `FUN_800461A4` (x),
/// `FUN_8004629C` (y), `FUN_8004638C` (z).
pub const BODY_ROTATE_CYCLES: [u32; 3] = [126, 122, 134];
/// What a ghost's draw costs over a body's (the `+0x10 & 0x800000` depth
/// bias either side of each object's call).
pub const GHOST_DRAW_CYCLES: u32 = 173;
/// A body's ground shadow outside its build and its links: the draw's own
/// branch and its two matrix helpers. The build itself is the ring
/// builder's shape-`0` call on `24` columns
/// ([`SHADOW_BUILD_CYCLES`]), made whether or not the disc is then linked.
pub const SHADOW_DRAW_CYCLES: u32 = 104 + 44 + 23;
/// See [`SHADOW_DRAW_CYCLES`]: `786 + 291 * 24`, `7768` on every call read.
pub const SHADOW_BUILD_CYCLES: u32 = 7768;

/// The clip-morph pair a draw always runs (`FUN_800495C8` before it,
/// `FUN_80049858` after) on an entry that names no lane.
pub const MORPH_IDLE_CYCLES: u32 = 147 + 81;
/// The pair on an entry with lanes: fixed, a lane, a record and a vertex
/// (the blend's save and delta, the restore's copy). `286` morphing draws
/// read the blend at rms `17` cycles and the restore exactly. A morphing
/// body costs `1` to `18` hblanks a frame by its vertex count, whatever the
/// lane's weight.
pub const MORPH_CYCLES: (u32, u32, u32, u32) = (166 + 81, 94 + 28, 72 + 45, 117 + 56);

/// The clip-morph pair for a draw whose entry names `lanes` lanes of
/// `records` records and `verts` vertices in all.
pub const fn morph_cycles(lanes: u32, records: u32, verts: u32) -> u32 {
    if lanes == 0 {
        return MORPH_IDLE_CYCLES;
    }
    MORPH_CYCLES.0 + MORPH_CYCLES.1 * lanes + MORPH_CYCLES.2 * records + MORPH_CYCLES.3 * verts
}

/// The pose decode `FUN_8004998C` on a cursor that stands on a keyframe
/// (fixed, an object) and between two. `1201` and `1871` calls over the film
/// states read the lines at rms `14` and `117` cycles.
pub const DECODE_KEYFRAME_CYCLES: (u32, u32) = (397, 185);
/// See [`DECODE_KEYFRAME_CYCLES`].
pub const DECODE_TWEEN_CYCLES: (u32, u32) = (434, 544);

/// One pose decode of a stream of `objects` at `cursor` (12.4).
pub const fn decode_cycles(objects: u32, cursor: u16) -> u32 {
    let (fixed, each) = if cursor & 0xF == 0 {
        DECODE_KEYFRAME_CYCLES
    } else {
        DECODE_TWEEN_CYCLES
    };
    fixed + each * objects
}

/// One call of `FUN_80048A08` outside its dispatcher calls, its decode and
/// its shadow's build: a body's or a ghost's.
pub fn body_draw_cycles(
    objects: u32,
    party: bool,
    rotations: [u32; 3],
    ghost: bool,
    morph: u32,
) -> u32 {
    BODY_DRAW_CYCLES
        + objects
            * (BODY_DRAW_OBJECT_CYCLES
                + if party {
                    BODY_DRAW_PARTY_OBJECT_CYCLES
                } else {
                    0
                })
        + rotations[0] * BODY_ROTATE_CYCLES[0]
        + rotations[1] * BODY_ROTATE_CYCLES[1]
        + rotations[2] * BODY_ROTATE_CYCLES[2]
        + morph
        + if ghost {
            GHOST_DRAW_CYCLES
        } else {
            SHADOW_DRAW_CYCLES
        }
}

/// The ground grid `FUN_801D02C0`: its walk of every cell and a visible
/// cell, refit on the film states (`1528` frames, rms `1.3` hblanks), with
/// the field render `FUN_80026CE4` that calls it (`2103` cycles on every
/// frame that draws the grid, and `FUN_8001D058`'s `27`).
/// The mean over the film states: a caller that holds the walk's own branches
/// prices those ([`GRID_CALL_CYCLES`]).
pub const GRID_CYCLES: (u32, u32) = (151_860 + 2130, 332);
/// What the grid's frame costs outside its emitter: the field render
/// `FUN_80026CE4` (`2103`) and `FUN_8001D058` (`27`).
pub const GRID_CALL_CYCLES: u32 = 2130;

/// The draw ticks `FUN_800480D8` and their ghost walks `FUN_80049348`
/// outside the draws they make: a frame, a body drawn and a ghost drawn,
/// within a hundred cycles of every body count read (`2..=6`), with the
/// `170` a frame the draws' own calls stand over [`body_draw_cycles`].
pub const DRAW_TICKS_CYCLES: (u32, u32, u32) = (3240, 1227, 42);

/// The draw tick of a body whose colour word is zero: the node flag and
/// latch tests, the grey gate and the colour test it leaves on
/// (`0x800480D8..0x800480F4`, `0x800481B4..0x800481CC`), counted off the
/// instructions. A party seat's or the creature's, then a monster seat's,
/// which reads the no-escape word on the way.
///
/// REF: FUN_800480D8
pub const DARK_DRAW_TICK_CYCLES: (u32, u32) = (167, 181);

/// The actor tick pass `FUN_8002519C` with the per-actor tick
/// `FUN_80047430` and everything under it but the move-VM parts, over the
/// action state's fixed part ([`state_fixed_cycles`]): a live body's tick, a
/// dark monster seat's, what a drawn body's tick runs over a hidden
/// one's, and a party seat (the facial animator and the mesh-variant swap a
/// seat under `3` runs). Medians over `2020` frames of the film states, each
/// within a hundred cycles of every seat count read (`2..=6` seats).
pub const TICK_PASS_CYCLES: TickPass = TickPass {
    live: 3300,
    fallen: 110,
    drawn: 490,
    party: 3900,
};
/// See [`TICK_PASS_CYCLES`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TickPass {
    pub live: u32,
    pub fallen: u32,
    pub drawn: u32,
    pub party: u32,
}
/// The battle frame driver `FUN_80046A20` (the menu and action state
/// machines, the status sweeps) over the action state's fixed part: a seated
/// actor, a drawn one, and an ordered pair of drawn bodies, which the
/// separation driver `FUN_80051078` hands `FUN_80050BB8` once each way
/// (`0x800510E4`; seven table seats, `n * (n - 1)` calls on every frame
/// read). Two bodies cost it `472` cycles and six `7080`, so a price a seat
/// alone stands `.7` hblanks under a full fight and `.5` over a short one.
pub const DRIVER_CYCLES: (u32, u32, u32) = (285, 115, 236);

/// What the strike's return `0x20` costs the driver over its fixed part
/// while a party seat is the one walking back: `10_660` cycles at the median
/// of `977` frames against `8_910` of `1079` on a monster's.
pub const PARTY_RETURN_CYCLES: u32 = 1750;

/// The frame driver on `actors` seats, `drawn` of them drawn, with a party
/// seat acting or a monster.
pub fn driver_cycles(state: u8, party_acts: bool, actors: u32, drawn: u32) -> u32 {
    state_fixed_cycles(state).1
        + if party_acts && state == 0x20 {
            PARTY_RETURN_CYCLES
        } else {
            0
        }
        + DRIVER_CYCLES.0 * actors
        + DRIVER_CYCLES.1 * drawn
        + DRIVER_CYCLES.2 * drawn * drawn.saturating_sub(1)
}

/// The fixed part of the tick pass and of the frame driver on action state
/// `state` (`ctx[+7]` as the frame opens), `(tick pass, driver)`: each
/// routine's median on the film states' frames less its seats' shares, by
/// state; the strike's return `0x20` and the Done band `0x50` / `0x51` off
/// the `47` strikes and arts the interpreter runs to their ends on the
/// recordings' steps (the library's `0x51` states stand before a cast, on an
/// idle Done band). A state no state stands on takes the strike states'
/// parts.
///
/// REF: FUN_80051078, FUN_80050BB8
pub const fn state_fixed_cycles(state: u8) -> (u32, u32) {
    match state {
        0x00 => (260, 3830),
        0x0A => (600, 5200),
        0x0C => (700, 20_270),
        0x1E => (1870, 8900),
        0x1F => (2000, 8900),
        0x20 => (1700, 8900),
        0x28 => (750, 14_550),
        0x29 => (800, 8190),
        0x2B => (740, 8440),
        // A summon module's arms: the frame driver does little but enter the
        // module (`5_900` to `6_300` cycles on most of `364` frames of `29`
        // Seru films); what an arm's own work adds is counted where it lands.
        0x35 | 0x36 => (1870, 5000),
        0x3C => (840, 12_510),
        0x3D => (820, 7990),
        0x3E => (840, 8220),
        0x50 => (600, 7100),
        0x51 => (700, 10_370),
        0x6E => (790, 8480),
        0x6F => (630, 8750),
        0x70 => (1240, 5530),
        _ => (1870, 8900),
    }
}
/// Where a battle's end stands, for the passes behind its signal
/// `DAT_8007BD71`. With the byte off `0xFF` the frame driver `FUN_80046A20`
/// hands the frame to the results sequencer `FUN_8004E568` (`0x800470D0`) or,
/// on an escape, to nothing, and runs neither the action machine
/// `FUN_801E295C` nor the separation driver `FUN_80051078` (`0x80047048` /
/// `0x80047050`); the draw tick `FUN_800480D8` skips the effect walker behind
/// the same test (`0x80048114..0x80048128`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndFrame {
    /// The stream and load holds.
    Load,
    /// The results hold of a win.
    Results,
    /// The exit fade.
    Exit,
    /// A party wipe's results hold and fade.
    Wipe,
    /// An escape's run-out.
    Escape,
}

/// The fixed part of the tick pass and of the frame driver behind the end
/// signal, `(tick pass, driver)`, each routine less its seats' shares as in
/// [`state_fixed_cycles`] with no ordered pair in the driver's: medians over
/// the interpreter's `33` battle-end states of seven films (one to three
/// party seats).
///
/// REF: FUN_80046A20, FUN_8004E568
pub const fn end_fixed_cycles(end: EndFrame) -> (u32, u32) {
    match end {
        EndFrame::Load => (470, 7550),
        EndFrame::Results => (1360, 7550),
        EndFrame::Exit => (2070, 7100),
        EndFrame::Wipe => (0, 5650),
        EndFrame::Escape => (0, 4200),
    }
}

/// The tick pass's fixed part and the whole frame driver on `w`'s frame,
/// behind the end signal ([`end_fixed_cycles`]) or ahead of it.
pub fn driver_cycles_of(w: &GroundedWorld) -> (u32, u32) {
    match w.end {
        Some(end) => {
            let (tick, driver) = end_fixed_cycles(end);
            (
                tick,
                driver + DRIVER_CYCLES.0 * w.actors + DRIVER_CYCLES.1 * w.drawn,
            )
        }
        None => (
            state_fixed_cycles(w.action_state).0,
            driver_cycles(w.action_state, w.party_acts, w.actors, w.drawn),
        ),
    }
}

/// The actor render's five list walks `FUN_8001ADA4` outside the draws they
/// call: a frame and a move-VM part's node at the draw (rms `1.6` hblanks).
pub const LIST_WALK_CYCLES: (u32, u32) = (3742, 2162);
/// A live move-VM part's tick `FUN_80021DF4` with the ops it runs, at the
/// mean, and a part the frame's ticks spawn (a hit's spawner part builds its
/// twelve children in one tick of `28000` cycles). Rms `.9` hblanks a frame,
/// the op mix; without the spawn term `2.5`.
pub const PART_TICK_CYCLES: u32 = 1074;
/// The model draw's morph stage on a part whose `+0x10 & 0x1000` gate is up
/// (`FUN_8001ADA4` `0x8001B43C..0x8001B448`): a `FUN_8001C604` call an
/// object of its mesh, a vertex it copies to scratch, and a vertex of every
/// armed lane's records it blends through `FUN_8005B038`, whatever the lane
/// weighs. `(call, copied vertex, blended vertex)`: the field frames' own
/// reading of the same routine (`235..404` a call, `22` and `61` a vertex,
/// `docs/tooling/retail-frame-cost.md`). Frost Breath's breath meshes run it
/// on the strike's return frames, inside the list walk's own cycles.
pub const MORPH_STAGE_CYCLES: (u32, u32, u32) = (320, 22, 61);
/// See [`PART_TICK_CYCLES`].
pub const PART_SPAWN_CYCLES: u32 = 2087;
/// The frame handler `FUN_80025EEC` and the master driver `FUN_80016444`
/// outside every routine above, with the pacer `FUN_80016B6C` up to the
/// `VSync` its mark stands at: the ring entry less every part timed, on the
/// unclamped frames.
pub const FRAME_BASE_CYCLES: u32 = 10_500;
/// The battle template's tick `FUN_8004DA00` by the packets it links: fixed,
/// a packet, and more a packet past [`TEMPLATE_KNEE_PACKETS`] (a roster
/// panel's numerals cost more than a plaque's glyphs). Rms `.23` hblanks
/// over the film states' frames, `0..=211` packets; one price a packet read
/// `.54`, a hblank under on an arts frame's two plaques.
pub const TEMPLATE_CYCLES: (u32, u32, u32) = (1384, 231, 78);
/// See [`TEMPLATE_CYCLES`].
pub const TEMPLATE_KNEE_PACKETS: u32 = 85;
/// The tick with nothing to link.
pub const TEMPLATE_FLOOR_CYCLES: u32 = 735;

/// The CD interrupts a frame takes while the side-band applier's stage
/// `ctx[+0x276]` is up (the turn pick's read of the next seat's slot, which
/// the Done band `0x51` waits out): the `--cd-trace` recordings of the arts
/// films hold `363` such frames, `184` of them with sectors arriving (`4.6`
/// interrupts a frame at `1.63` hblanks each, the data ready interrupt and
/// its sector copy), the rest inside the read's seek. The mean over the
/// stage, a frame: `2.33` interrupts, `3.8` hblanks. Recordings of two
/// strikes with states inside their Done band read the same frames `8`
/// hblanks over the interpreter's work plus the blanks' interrupts.
pub const SIDE_BAND_READ_IRQ_CYCLES: u64 = 8160;

/// The battle seek-ahead selector's seek (`FUN_8004DA00` into
/// `FUN_8003EAE4`: `CdlSetloc`, `CdlSetloc`, `CdlSeekL`), each `CdControl`
/// waiting out its acknowledge interrupt in `CdSync`: cycles from the first
/// command to the last acknowledge's return, `(behind a read, behind a
/// seek)`. `--cd-trace` recordings of four fights (Gala's Side Kick, Vahn's
/// Cyclone, the Gaza item round, the ropeway kill) read `16887..16904` on
/// the eight seeks sent behind a clip or a data read and `9532..9555` on the
/// four sent behind another seek. The selector sends one on the first pass the
/// drive stands idle, so the pass behind an arts shout's polls pays it:
/// Side Kick's costs `721` on the recording, `711` on the interpreter,
/// which runs no drive.
///
/// REF: FUN_8004DA00, FUN_8003EAE4
pub const SELECTOR_SEEK_CYCLES: (u64, u64) = (16_890, 9_533);

/// What a clip's cue costs its own pass where the drive has to seek: the
/// player `FUN_8003D53C` sends the same `CdlSetloc`, `CdlSetloc`, `CdlSeekL`,
/// the first waited out in `CdSync` and the other two from the first's
/// acknowledge interrupt. Cycles from the first command to the last
/// acknowledge's return on a `--cd-trace` recording of Pyro Pummel. The
/// interpreter, which runs no drive, prices that pass `664.3` hblanks of work
/// and the table `664.6`, seven under the recording; over `40` such passes of
/// the arts films the recordings stand `6.5` over their film's level at the
/// median, and passes that cue nothing `0`.
///
/// REF: FUN_8003D53C, FUN_8003D764
pub const CLIP_SEEK_ISSUE_CYCLES: u64 = 13_930;

/// What a battle frame pays to apply a changed audio level: the frame-begin
/// pass `FUN_8001698C` hands the halved level to `FUN_8002614C`, which sets
/// the volume of each loaded sequence (`FUN_80064890`) and marks every voice
/// the score owns. The first is the call's own, the second each voice's;
/// `45` interpreter states with `14`, `20` and `21` voices agree within `24`
/// cycles.
///
/// REF: FUN_8001698C, FUN_8002614C
pub const LEVEL_CHANGE_CYCLES: (u64, u64) = (1_867, 568);

/// What the first vertical blank behind a level change pays to write one
/// marked voice.
pub const LEVEL_CHANGE_BLANK_CYCLES: u32 = 829;

/// One sector of a side-band slot's read as the frame it lands in pays for
/// it: the data-ready interrupt through the response dispatcher
/// `FUN_8005DAB0` into the read poller `FUN_8003EF14`, `3771` cycles on the
/// interpreter (the field's streamed reads run the same pair,
/// `field_frame_units::cd_sector_irq_x100`). The mean
/// [`SIDE_BAND_READ_IRQ_CYCLES`] spreads a slot's `33` sectors over its whole
/// stage; they land in the read's second half, one every `0.4` vsyncs, after
/// the second sector's wait
/// (`battle_cd_drive::PCSX_READ_SECOND_SECTOR_CYCLES`); the first is in two
/// sector times after the command, inside the pass that sent it. Over the Done bands of
/// the party-arts recordings a frame no sector lands in reads its film's
/// level (`398` frames, median `0`) and one that takes four, five or six
/// reads `7`, `9` and `12` hblanks over it (`141` frames), the second
/// blank's handler among them where the sectors carry the frame to it.
///
/// REF: FUN_8005DAB0, FUN_8003EF14
pub const SIDE_BAND_SECTOR_IRQ_CYCLES: u64 = 3771;
/// The pass whose transfer SM issues a slot's read (`FUN_801F17F8` phase
/// `1`: the file open, `CdlSetloc`, `CdlSetmode` and `CdlReadN` through the
/// queue `FUN_8003E800`, each `CdControl` waiting out its acknowledge
/// interrupt in `CdSync`): `9.5` hblanks over the film's level at the median
/// of the same recordings' `40` issuing frames.
///
/// REF: FUN_801F17F8, FUN_8003E800
pub const SIDE_BAND_ISSUE_CYCLES: u64 = 20_444;
/// Where the read command goes out in its frame: the `CdlReadN` of two
/// `--cd-trace` recordings (Hyper Elbow's, Side Kick's) is sent `39_843` and
/// `38_109` cycles past the frame's `VSync` return.
pub const SIDE_BAND_READ_AT_CYCLES: u64 = 39_000;
/// Where a battle end's read command goes out in its frame: the results
/// sequencer stands at the head of the pass, ahead of the actor walk, so its
/// loader sends the `CdlSetloc` `16_273` to `17_250` cycles past the frame's
/// `VSync` return on a flee's `--cd-trace` recording.
///
/// REF: FUN_80025358
pub const END_READ_AT_CYCLES: u64 = 16_700;
/// What a read's last sector costs over the sectors before it
/// ([`SIDE_BAND_SECTOR_IRQ_CYCLES`]): the poller `FUN_8003EF14` sends the
/// `CdlPause` from inside the data-ready interrupt (`729` cycles), and the
/// command's acknowledge and completion each raise one of their own (`2773`
/// and `2870`). The same on all seven reads of a flee's recording.
///
/// REF: FUN_8003EF14, FUN_8005DAB0
pub const READ_PAUSE_IRQ_CYCLES: u64 = 6_372;
/// Cycles between two sectors of a double-speed read (`150` a second).
pub const SIDE_BAND_SECTOR_PERIOD_CYCLES: u64 = 33_868_800 / 150;
/// Sectors of one side-band slot (`0x10800` bytes).
pub const SIDE_BAND_SLOT_SECTORS: u64 = 33;

/// The pass whose side-band applier takes a `0xCB`-and-above base's third
/// slot in (`FUN_801F12D0` stage `6`), on PCSX-Redux's clock and on a
/// console's: the raw CLUT row's transparency bits (`240` halfwords), two
/// `LoadImage` calls and the `0x2188`-word copy of the part pool out of the
/// streaming buffer (`0x801F1754..0x801F1774`). Read off the routine run on
/// four summon states; its other stages cost under a fifth of a hblank.
///
/// REF: FUN_801F12D0
pub const RAW_SLOT_COPY_CYCLES: (u64, u64) = (146_050, 112_610);

/// Where a side-band slot's read stands against the frame being priced.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SideBandSlot {
    /// Cycles from the frame's opening to the slot's second sector, the
    /// first behind the drive's wait (negative once the sectors are
    /// landing); `None` while no read is issued.
    pub second_sector: Option<i64>,
    /// Sectors of the read, the first included.
    pub sectors: u32,
    /// The frame's own transfer SM issues the read
    /// ([`SIDE_BAND_ISSUE_CYCLES`]).
    pub issues: bool,
}

impl SideBandSlot {
    /// A frame another table prices at `work` hblanks, with the read's
    /// commands and the sectors that land inside it: each lengthens the
    /// frame, which can bring the next one in.
    pub fn lengthen(&self, work: u16) -> u16 {
        let issue = if self.issues {
            SIDE_BAND_ISSUE_CYCLES
        } else {
            0
        };
        let mut irqs = 0;
        loop {
            let added = crate::derived_cost::hblanks(issue + irqs) as u16;
            let longer = crate::frame_clock::with_uncounted_work(
                work,
                added,
                crate::frame_clock::CdTiming::PcsxRedux,
            );
            let landed = self.sector_irq_cycles(
                u64::from(longer) * crate::derived_cost::PCSX_CYCLES_PER_HBLANK_NUM
                    / crate::derived_cost::PCSX_CYCLES_PER_HBLANK_DEN,
            );
            if landed <= irqs {
                return longer;
            }
            irqs = landed;
        }
    }

    /// The interrupts of the sectors that land inside the frame's first `len`
    /// cycles, the last one's `CdlPause` among them.
    pub fn sector_irq_cycles(&self, len: u64) -> u64 {
        let (Some(second), Some(rest @ 1..)) = (self.second_sector, self.sectors.checked_sub(1))
        else {
            return 0;
        };
        let rest = u64::from(rest);
        let last = second + (rest as i64 - 1) * SIDE_BAND_SECTOR_PERIOD_CYCLES as i64;
        side_band_sectors_in(second, len, rest) * SIDE_BAND_SECTOR_IRQ_CYCLES
            + side_band_sectors_in(last, len, 1) * READ_PAUSE_IRQ_CYCLES
    }
}

/// Of `sectors` in a row whose first lands `first` cycles into the frame,
/// those that land inside its first `len` cycles.
pub fn side_band_sectors_in(first: i64, len: u64, sectors: u64) -> u64 {
    let period = SIDE_BAND_SECTOR_PERIOD_CYCLES as i64;
    let len = len.min(i64::MAX as u64) as i64;
    (0..sectors as i64)
        .filter(|k| (0..len).contains(&(first + k * period)))
        .count() as u64
}

/// The effect walker `FUN_801E0080`: its call, a first-pass sweep, a live
/// child's step, its draw, a retired child's visit and each advance of its
/// overrun, exact on every frame read.
pub const WALKER_CYCLES: (u32, u32) = (3169, 4242);
/// See [`WALKER_CYCLES`].
pub const CHILD_STEP_CYCLES: u32 = 150;
/// See [`WALKER_CYCLES`].
pub const CHILD_DRAW_CYCLES: u32 = 665;
/// See [`WALKER_CYCLES`].
pub const CHILD_OVERRUN_CYCLES: (u32, u32) = (21, 149);

/// What a kind-4 node's quad costs through the dispatcher: a kind-19 link
/// with no off-screen test.
pub const KIND4_QUAD_CYCLES: u32 = 223 + PRIM_BACK_EDGE_CYCLES;

/// What a frame's ring entry holds over its work, its blanks and its DMA
/// interrupts ([`dma_irq_cycles`]) on PCSX-Redux: the recordings' entries
/// less the interpreter's run of the same pass, the DMA timed and the pad
/// exchange charged, read `3.6` hblanks at the median of `1528` passes of
/// the strike and arts films, the same with one blank inside as with two and
/// with one party seat as with three (half of them within `1`).
pub const FRAME_IRQ_CYCLES: u64 = 7_700;
/// A vertical blank's handler, its pad exchange in: `24_584..=25_300` cycles
/// on a sound tick that runs no event, the first blank of a pass and the
/// next alike, with the score calc's mean over it
/// ([`VBLANK_SCORE_MEAN_CYCLES`]).
pub const VBLANK_IRQ_CYCLES: (u64, u64) = (26_740, 26_740);
/// The hblanks into the window the first two vertical blanks land on, and
/// the blanks' period after them.
pub const VBLANK_HBLANKS: (u64, u64) = (252, 514);
/// See [`VBLANK_HBLANKS`].
pub const VBLANK_PERIOD_HBLANKS: u64 = 263;

/// Words of an ordering table outside the dispatcher's and the grid's
/// packets: its `4096` empty links and the HUD's (the interpreter's chains
/// less the packets below, median over the film states).
pub const TABLE_FIXED_WORDS: u32 = 4526;
/// Words of a linked packet, link word in, by leaf (`dc::LEAF_COSTS`' order):
/// handler bank 2 links flat-shaded textured packets for kinds 18 and 19.
pub const LEAF_PACKET_WORDS: [u32; 10] = [5, 6, 7, 9, 8, 10, 10, 8, 13, 10];
/// Words of a grid cell's four `POLY_GT4`.
pub const GRID_CELL_WORDS: u32 = 4 * 13;

/// The words the table a frame of `u` builds hands the GPU's DMA.
pub fn table_words(u: &DerivedUnits) -> u32 {
    TABLE_FIXED_WORDS
        + u.prims
            .leaves
            .iter()
            .zip(LEAF_PACKET_WORDS)
            .map(|(n, w)| n[0] * w)
            .sum::<u32>()
        + u.grid_cells.unwrap_or(0) * GRID_CELL_WORDS
}

/// The cycles the window runs ahead of the table's transfer, and ahead of
/// the frame driver.
const TABLE_DMA_AT_CYCLES: u32 = 6335;
/// See [`TABLE_DMA_AT_CYCLES`].
const DRIVER_AT_CYCLES: u32 = 7553;
/// A party seat's tick to the next one's, and its facial animator's two
/// moves into it, while libgpu queues them.
const SEAT_TICK_CYCLES: u32 = 6560;
/// See [`SEAT_TICK_CYCLES`].
const SEAT_MOVES_AT_CYCLES: [u32; 2] = [4131, 5253];
/// A transfer's interrupt with no queue to drain.
const DMA_IRQ_CYCLES: u64 = 2550;

/// The DMA interrupts of a frame on PCSX-Redux whose window opens on a table
/// of `words`, with `party` seats ticking behind a frame driver of `driver`
/// cycles ([`driver_cycles`]). The frame end hands the GPU the draw
/// environment, one interrupt, then the table, and that transfer takes a
/// cycle a word. Each party seat's facial animator (`FUN_8004C7B4`) moves
/// two VRAM rects: libgpu queues a move behind a transfer in flight, for that
/// transfer's one interrupt to drain, and runs it at once on an idle channel,
/// where its own transfer raises an interrupt of its own. So the fewer words
/// a fight links, the more interrupts its frames take, and the longer its
/// driver runs (more drawn bodies), the later its moves come.
///
/// Every interrupt is exact on the `1928` passes of `retail-exec battle-cost
/// --mode dma` over the strike and arts states: `2550` cycles, and the
/// table's `3085` and `267` a move it drains. A move runs at once where its
/// call comes past the table's end, on `.93` of those passes; off this
/// layout's call times, `.7` (an acting seat's tick runs a thousand cycles
/// longer, which no count here reads).
///
/// REF: FUN_8005A120, FUN_80058490, FUN_80058704, FUN_8004C7B4
pub fn dma_irq_cycles(words: u32, party: u32, driver: u32) -> u64 {
    dma_irqs(words, party, driver).1
}

/// [`dma_irq_cycles`] behind the count of the interrupts they are of.
pub fn dma_irqs(words: u32, party: u32, driver: u32) -> (u64, u64) {
    let end = TABLE_DMA_AT_CYCLES + words;
    let party = party.min(3);
    let at_once = (0..party)
        .flat_map(|s| {
            SEAT_MOVES_AT_CYCLES.map(|m| DRIVER_AT_CYCLES + driver + SEAT_TICK_CYCLES * s + m)
        })
        .filter(|&call| call > end)
        .count() as u64;
    let queued = 2 * u64::from(party) - at_once;
    let table = if queued == 0 {
        DMA_IRQ_CYCLES
    } else {
        3085 + 267 * queued
    };
    (2 + at_once, DMA_IRQ_CYCLES * (1 + at_once) + table)
}

/// The share of the CPU a CD-XA clip's stop watch takes while it polls, in
/// thousandths of the time outside a vertical blank's handler: the sequencer
/// `FUN_8003D764` answers every `CdlGetlocL` / `CdlGetStat` with the next from
/// the interrupt path, so the polls take a fixed share of the time and not of
/// the frame.
///
/// Read off PCSX-Redux's interpreter, which records every film that needs a
/// breakpoint and every `--cd-trace`: a command's answer is dispatched `4460`
/// cycles behind it and the callback sends the next `756` or `956` into its
/// own `1480` or `1680`, so a poll comes round every `5320` cycles whatever
/// the clip and holds `3692` of them: `.694`. The `19677` frames of
/// ninety recordings polled from end to end read `.6939`, the recordings' own
/// means `.6927..=.6947`.
///
/// REF: FUN_8003D764, FUN_8005DAB0
pub const CLIP_POLL_SHARE_MILLI: u64 = 694;
/// [`CLIP_POLL_SHARE_MILLI`] on PCSX-Redux's recompiler, which records every
/// other film. It takes no breakpoint, so the share is read from the vsyncs
/// the frames span: over the enemy casts', summons', Seru casts' and items'
/// polled frames this puts as many a vsync long as short. The field's loaded
/// frames of a known own work read the same.
pub const CLIP_POLL_SHARE_RECOMPILER_MILLI: u64 = 690;

/// What an exception costs around the handler it runs, in cycles: from the
/// vector to the dispatched handler and back to the interrupted code.
pub const EXCEPTION_CYCLES: u64 = 1_838 + 273;

/// What a vertical blank that lands inside a poll's handler leaves off its own
/// ([`VBLANK_IRQ_CYCLES`]), in cycles. libetc's dispatcher finds it pending
/// and serves it before it returns, so it takes no exception of its own, and
/// it is acknowledged ahead of the kernel's next look at the pad driver's
/// verifier, which runs no exchange (`12658`).
///
/// REF: FUN_8006CFC8, FUN_8006D030
pub const POLLED_BLANK_SAVING_CYCLES: u64 = 12_658 + EXCEPTION_CYCLES;

/// What [`POLLED_BLANK_SAVING_CYCLES`] comes to on a blank under polls that
/// hold `share` thousandths of the time: where the blank stands against them
/// is not known, so it is the mean over both cases.
pub const fn polled_blank_saving(share: u64) -> u64 {
    POLLED_BLANK_SAVING_CYCLES * share / 1000
}

/// The polls' share on the core that made the recording under replay.
pub const fn clip_poll_share_milli(recompiler: bool) -> u64 {
    if recompiler {
        CLIP_POLL_SHARE_RECOMPILER_MILLI
    } else {
        CLIP_POLL_SHARE_MILLI
    }
}

/// Hblanks into its pass that a party seat's anim commit sends a shout's
/// `CdlSetloc`, the commit's `"ME"` decode left out: the seats tick in turn.
/// The thirty-one shouts of the arts' `--cd-trace` recordings read `13..18`,
/// `18..20` and `25..28`, the same with a decode ahead of the voice site and
/// without one (the SpecialStarter's).
pub const SHOUT_SETLOC_HBLANKS: [u32; 3] = [17, 20, 27];
/// Hblanks from that command to the first answer the clip's sequencer takes
/// in the interrupt path, where its load opens: the drive parked on the file,
/// and PCSX-Redux's one seek time for any other. The `CdlReadS` goes out
/// `14` and `855..856` behind the command on every shout, seven behind the
/// seek's own answer.
pub const SHOUT_READ_HBLANKS: (u32, u32) = (7, 849);
/// The `CdlReadS` behind that answer, the mode and filter commands between
/// them: what the clip's window counts from.
pub const SHOUT_READ_BEHIND_SEEK_HBLANKS: u32 = 7;

/// Hblanks into its pass that a summon module's cue sends its line's
/// `CdlSetloc`: the module runs in the frame driver, ahead of the seats'
/// ticks. `15.4` and `15.3` on the `--cd-trace` recordings of two lines.
pub const SUMMON_LINE_SETLOC_HBLANKS: u32 = 15;

/// Where a summon module's line opens its polls, in hblanks of the cue's
/// pass: [`SHOUT_READ_HBLANKS`] behind its `CdlSetloc`, by whether the
/// module's seek arm left the drive on the line's file.
///
/// REF: FUN_8003D53C
pub const fn summon_line_read_hblanks(parked: bool) -> u32 {
    SUMMON_LINE_SETLOC_HBLANKS
        + if parked {
            SHOUT_READ_HBLANKS.0
        } else {
            SHOUT_READ_HBLANKS.1
        }
}

/// The arts queue builder `FUN_801EED1C` on the pass that seeds a party
/// member's attack: the call, a group of the bank it opens, an arrow it turns
/// down and an arrow it matches
/// ([`legaia_art::BuilderWalk`]). It holds every group against the string at
/// each of the window's sixteen starts, forty hblanks on a four-arrow string,
/// and that one entry keeps the step up for the sixteen passes behind it.
/// `retail-exec`'s `the_builders_cost_is_its_walks_steps` reads both clocks.
///
/// REF: FUN_801EED1C
pub const QUEUE_BUILD_CYCLES: [u32; 4] = [336, 235, 62, 76];
/// [`QUEUE_BUILD_CYCLES`] on a console's clock.
pub const QUEUE_BUILD_CONSOLE_CYCLES: [u32; 4] = [1175, 193, 56, 69];

/// The builder's cycles over `walk` at one clock's prices.
pub fn queue_build_cycles(walk: &legaia_art::BuilderWalk, law: &[u32; 4]) -> u64 {
    [1, walk.groups, walk.missed, walk.matched]
        .iter()
        .zip(law)
        .map(|(&n, &c)| u64::from(n) * u64::from(c))
        .sum()
}

/// Where a shout's polls open, in hblanks of the pass whose commit in party
/// seat `slot` cues it behind `decode` cycles of `"ME"` reader.
///
/// REF: FUN_8003D53C, FUN_8002B28C
pub fn shout_read_hblanks(slot: usize, decode: u64, parked: bool) -> u32 {
    let (here, seek) = SHOUT_READ_HBLANKS;
    SHOUT_SETLOC_HBLANKS[slot.min(2)]
        + dc::hblanks(decode) as u32
        + if parked { here } else { seek }
}

/// A frame's cycles under a clip's polls, no vertical blank in
/// ([`open_cycles`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OpenCycles {
    /// The frame's own work: what the polls stretch.
    pub work: u64,
    /// Its pass level and DMA interrupts.
    pub irq: u64,
    /// How many DMA interrupts `irq` holds.
    pub irqs: u64,
}

/// The hblanks into the window the frame's DMA interrupts have all come by:
/// `1.3..31.5` on a `--cd-trace` recording of Vahn's Maximum Blow.
const DMA_IRQS_END_HBLANKS: u64 = 32;

/// What a frame under a clip's polls costs, in hblanks of wall clock: `open`
/// ([`open_cycles`]), the polls opening `wait` hblanks in and ending `left`
/// in, and the handler of each blank the frame reaches where it lands
/// ([`VBLANK_HBLANKS`]). `score` is each blank's calc over a quiet one,
/// where known, and `open_score` the calc of the blank the frame opened on
/// ([`with_scored_interrupts`]).
///
/// The polls take `share` thousandths ([`clip_poll_share_milli`]) of the time
/// the frame's own code runs in. A handler runs with the others masked, so no
/// poll stretches one, but it lasts less than it does without a clip. A DMA
/// interrupt under polls always shares a poll's exception
/// ([`EXCEPTION_CYCLES`]): of the `1312809` exceptions of twenty-four
/// recordings' polled frames none holds an interrupt without a poll. A blank
/// inside a poll runs no pad exchange either ([`polled_blank_saving`]). A
/// short frame ends ahead of its first blank and pays for none: a summon's
/// `63` hblanks of work under a voice line fill `212` of wall clock, one
/// vsync.
pub fn polled_hblanks(
    share: u64,
    open: OpenCycles,
    wait: u32,
    left: u32,
    open_score: u32,
    score: &BlankScore,
) -> u16 {
    let saving = polled_blank_saving(share);
    let share = 1000 - share;
    let wait = cycles_of(u64::from(wait));
    let left = cycles_of(u64::from(left)).max(wait);
    // Wall clock at which `work` more cycles are done from `from` on, with
    // no blank between.
    let done = |from: u64, work: u64| {
        let ahead = wait.saturating_sub(from);
        if work <= ahead {
            return from + work;
        }
        let (at, work) = (from.max(wait), work - ahead);
        let polled = left.saturating_sub(at) * share / 1000;
        if work <= polled {
            at + work * 1000 / share
        } else {
            at.max(left) + (work - polled)
        }
    };
    // The work a stretch of wall clock leaves room for.
    let room = |from: u64, to: u64| {
        let polled = to.min(left).saturating_sub(from.max(wait));
        (to - from) - polled + polled * share / 1000
    };
    // The DMA interrupts all land at the frame's start, ahead of a clip's read
    // that opens part way in: the work a seek leaves room for is shorter by
    // them, whole.
    let shared = if left > wait && wait < cycles_of(DMA_IRQS_END_HBLANKS) {
        open.irqs * EXCEPTION_CYCLES
    } else {
        0
    };
    let (mut wall, mut work) = (open.irq.saturating_sub(shared), open.work);
    for n in 0.. {
        let at = cycles_of(match n {
            0 => VBLANK_HBLANKS.0,
            _ => VBLANK_HBLANKS.1 + VBLANK_PERIOD_HBLANKS * (n - 1),
        })
        .saturating_sub(u64::from(open_score));
        let end = done(wall, work);
        if end < at {
            wall = end;
            break;
        }
        work = work.saturating_sub(room(wall, at.max(wall)));
        let handler = if n == 0 {
            VBLANK_IRQ_CYCLES.0
        } else {
            VBLANK_IRQ_CYCLES.1
        };
        // A blank with no count keeps the handler's mean.
        let handler = match score.get(n as usize).copied().flatten() {
            Some(calc) => handler - VBLANK_SCORE_MEAN_CYCLES + u64::from(calc),
            None => handler,
        };
        let begins = at.max(wall);
        let polled = (wait..left).contains(&begins);
        wall = begins + handler - if polled { saving } else { 0 };
    }
    dc::hblanks(wall).min(u64::from(u16::MAX)) as u16
}

/// A frame's own work and the CD commands it waits out, and its pass level
/// and DMA interrupts, no vertical blank in: what [`polled_hblanks`] takes.
pub fn open_cycles(t: &GroundedTerms, w: &GroundedWorld) -> OpenCycles {
    let driver = driver_cycles_of(w).1;
    let (irqs, dma) = dma_irqs(w.table_words, w.party, driver);
    let moves = u64::from(w.own_transfers);
    OpenCycles {
        work: t.work() + w.cd_command_cycles,
        irq: FRAME_IRQ_CYCLES + dma + moves * DMA_IRQ_CYCLES,
        irqs: irqs + moves,
    }
}

/// `hblanks` of PCSX-Redux's clock in cycles.
const fn cycles_of(hblanks: u64) -> u64 {
    hblanks * dc::PCSX_CYCLES_PER_HBLANK_NUM / dc::PCSX_CYCLES_PER_HBLANK_DEN
}

/// What [`VBLANK_IRQ_CYCLES`] holds of the score's calc `FUN_80062F98` over
/// a vblank that keys nothing: the handler's mean over the strike states
/// (`6.8` hblanks) less a quiet tick's (`5.9`). A frame whose blanks' own
/// calcs are known ([`GroundedWorld::blank_score`]) pays those in its place.
pub const VBLANK_SCORE_MEAN_CYCLES: u64 = 1_937;

/// The vertical blanks past its own a frame can carry a score count for. A
/// full party's frame under a clip's polls runs eleven or twelve vsyncs.
pub const SCORED_BLANKS: usize = 16;
/// The score's calc of each blank a frame can reach, in cycles over a quiet
/// one ([`GroundedWorld::blank_score`]).
pub type BlankScore = [Option<u32>; SCORED_BLANKS];

/// `work` cycles with the interrupts the frame takes: its own, and a blank's
/// each time the running total reaches one.
pub fn with_interrupts(work: u64) -> u64 {
    with_scored_interrupts(work, 0, &[None; SCORED_BLANKS])
}

/// [`with_interrupts`] with the score's calc of each blank the frame can
/// reach, in cycles over a quiet one (`score[n]` the blank `n` blanks past
/// the frame's first); a blank with no count keeps the handler's mean. The
/// vblank handler runs the score's calc, so a blank whose calc keys a burst
/// of notes costs the frame that spans it ten or twenty hblanks more: on
/// Demon Fly's strike (`battle_map02_demon_fly_strike`) the interpreter's
/// handler runs `28.0` hblanks on one blank against `11.8` on its
/// neighbours, and the recording's frame there reads `542` against `505`,
/// the second blank reached with it, which keeps the ring on step `3` for
/// sixteen frames more.
///
/// `open` is the same excess on the blank the frame opened on. That blank's
/// handler runs inside the pacer's `VSync`, whose return starts the frame's
/// window (the counters are stored at `0x8005FCA4..0x8005FCB0`, behind the
/// wait), so the blanks after it land `open` cycles earlier in the window.
///
/// REF: FUN_80062F98, FUN_80016B6C, FUN_8005FB84
pub fn with_scored_interrupts(work: u64, open: u32, score: &BlankScore) -> u64 {
    let mut total = work + FRAME_IRQ_CYCLES;
    let mut n = 0;
    loop {
        let (at, handler) = match n {
            0 => (VBLANK_HBLANKS.0, VBLANK_IRQ_CYCLES.0),
            _ => (
                VBLANK_HBLANKS.1 + VBLANK_PERIOD_HBLANKS * (n - 1),
                VBLANK_IRQ_CYCLES.1,
            ),
        };
        if total + u64::from(open) < cycles_of(at) {
            return total;
        }
        total += match score.get(n as usize).copied().flatten() {
            Some(calc) => handler - VBLANK_SCORE_MEAN_CYCLES + u64::from(calc),
            None => handler,
        };
        n += 1;
    }
}

/// What the scene host's census counts for this table beside
/// [`DerivedUnits`]' own fields, as cycles where the census holds what
/// decides them (a draw's objects and angles, a decode's cursor).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GroundedCounts {
    /// `FUN_80048A08` outside its dispatcher calls, decodes and shadow
    /// builds, over every body and ghost drawn ([`body_draw_cycles`]).
    pub draw_cycles: u32,
    /// The draws' pose decodes ([`decode_cycles`]).
    pub decode_cycles: u32,
    /// Ground-shadow builds: one a body drawn outside the ghost walk.
    pub shadow_builds: u32,
    /// Ghosts drawn.
    pub ghost_draws: u32,
    /// Bodies whose draw tick the render dispatcher calls and the colour word
    /// then drops, party seats and the creature first, monster seats second
    /// ([`DARK_DRAW_TICK_CYCLES`]).
    pub dark_ticks: [u32; 2],
    /// The actors whose draw tick the render dispatcher calls, a bit an actor
    /// slot: those it leaves with a colour first, with a zero colour second.
    /// A node the dispatcher drops is in neither and keeps its last colour
    /// (`BattleState::dark_nodes`).
    pub tinted_nodes: [u16; 2],
    /// The live move-VM parts' nodes in the list walk, each by its path
    /// ([`legaia_engine_effects::part_cost::NodePath`]).
    pub part_walk_cycles: u32,
}

/// The move-VM parts of a frame by path ([`legaia_engine_effects::part_cost`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PartPaths {
    /// The parts' work since the last priced pass, and its commits' polls.
    pub work: pc::PartWork,
    /// Parts that halted on the last priced pass and on the one before it.
    pub dying: [u32; 2],
    /// The damage numerals the frame draws ([`NUMERAL_CYCLES`]).
    pub numerals: u32,
}

/// One live entry of the numeral renderer `FUN_801DF6B8`, over its walk of an
/// empty ring (`474`, in [`DRAW_TICKS_CYCLES`]): `1415` on every entry of the
/// film states' first draws, up to `100` more on a wider or an older one.
///
/// REF: FUN_801DF6B8
pub const NUMERAL_CYCLES: u32 = 1430;

/// The acting member's walk onto the edge of its reach on the pass that
/// commits its clip: a commit and a range poll (`FUN_8004AD80`
/// `0x8004BF7C..0x8004C118`; the console clock's
/// `console_cost::REACH_SNAP_POLL_CYCLES`, read off the same commits).
///
/// REF: FUN_8004AD80, FUN_8004E2F0, FUN_80019B28
pub const REACH_SNAP_CYCLES: (u32, u32) = (310, 504);

/// The parts' share of the list walk and the tick pass by their paths:
/// `walk` the live nodes' cycles ([`GroundedCounts::part_walk_cycles`]).
pub fn part_path_cycles(walk: u32, p: &PartPaths) -> u64 {
    let c = |n: u32, per: u32| u64::from(n) * u64::from(per);
    u64::from(walk)
        + p.work.cycles
        + c(p.work.halts + p.dying[0], pc::NODE_HIDDEN_CYCLES)
        + c(p.dying[1], pc::UNLINK_CYCLES)
        + c(p.work.cues, pc::CUE_CYCLES)
        + c(p.numerals, NUMERAL_CYCLES)
}

/// What the world counts for this table.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GroundedWorld {
    /// The battle's action state as the frame opens (`ctx[+7]`).
    pub action_state: u8,
    /// The battle's end, once its signal is up; `None` while it runs.
    pub end: Option<EndFrame>,
    /// A party seat is the one acting.
    pub party_acts: bool,
    /// Seated battle actors (each one's tick `FUN_80047430`).
    pub actors: u32,
    /// Party seats among them.
    pub party: u32,
    /// Seated actors whose tick runs: every party seat, fallen or not, and a
    /// monster seat while its colour word is not zero. `FUN_80047430` leaves
    /// a dark monster at its head (`0x800474D4..0x800474E0`), alive or not.
    pub living: u32,
    /// Seated actors whose colour word lets the separation driver read them
    /// (`World::battle_body_drawn`), up to its seven seats.
    pub drawn: u32,
    /// The creature a cast seats behind the table, seat `7`: whether its tick
    /// runs, by the monsters' rule (`0x80047484`, a seat of `3` or more), and
    /// whether it draws. The separation driver never reads it (`0x800510F0`).
    pub creature: [bool; 2],
    /// Live move-VM parts: the nodes the list walk reads.
    pub parts: u32,
    /// The parts the frame opened on, each of which takes a tick: the last
    /// priced pass's. One that dies in its tick is ticked and not walked.
    pub ticked: u32,
    /// The parts born since the last priced pass.
    pub spawned: u32,
    /// The parts' work and nodes by the paths they took, in place of the
    /// means over [`Self::parts`], [`Self::ticked`] and [`Self::spawned`];
    /// `None` on a console's clock, whose prices stand on the means.
    pub part_paths: Option<PartPaths>,
    /// The morph stage over the parts whose gate is up: its calls (an
    /// object of each such part's mesh), the vertices it copies and the
    /// vertices its armed lanes blend ([`MORPH_STAGE_CYCLES`]).
    pub morph_stage: [u32; 3],

    /// Packets the template tick links.
    pub hud_packets: u32,
    /// The side-band applier's stage is up: a data read is in flight
    /// ([`SIDE_BAND_READ_IRQ_CYCLES`]).
    pub side_band_read: bool,
    /// The slot read the stage walk times, where the world holds its issue
    /// pass: its sectors are priced in the frames they land in
    /// ([`SIDE_BAND_SECTOR_IRQ_CYCLES`]) in place of the stage's mean.
    pub side_band_slot: Option<SideBandSlot>,
    /// The words of the table the frame's window opens on, the one built
    /// before it ([`table_words`]).
    pub table_words: u32,
    /// The walker's branches since the last priced pass.
    pub walker: crate::frame_clock::EffectWalkCounts,
    /// Cycles the caller holds of its own: an art commit's `"ME"` decode,
    /// the scanline wash.
    pub extra_cycles: u64,
    /// The routines a frame runs that link nothing the census reads (a
    /// recolour, the rain, the scanline wash), on a console's clock
    /// ([`crate::console_cost`]).
    pub own_console_cycles: u64,
    /// The DMA interrupts of those routines' own VRAM transfers (a strip
    /// rotation, a recolour's upload). They run in the parts' ticks, behind
    /// the ordering table's transfer, so each raises its own.
    pub own_transfers: u32,
    /// Cycles the frame's own CD commands block it for
    /// ([`SELECTOR_SEEK_CYCLES`]).
    pub cd_command_cycles: u64,
    /// The score calc of each vertical blank the frame can reach, in cycles
    /// over a quiet one, where the host hands the counts over
    /// ([`with_scored_interrupts`]).
    pub blank_score: BlankScore,
    /// The same for the vertical blank the frame opened on, `0` where no
    /// count was handed over: it brings the frame's own blanks forward.
    pub open_score: u32,
}

/// A frame's grounded price by term, in cycles.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GroundedTerms {
    /// The leaves' passes.
    pub prims: u64,
    /// Dispatcher calls and groups.
    pub dispatch: u64,
    /// The body and ghost draws outside the dispatcher.
    pub draws: u64,
    /// Their pose decodes.
    pub decodes: u64,
    /// The ring builder: shadows and effect nodes, and the sprite arm.
    pub builds: u64,
    /// The ground grid.
    pub grid: u64,
    /// The weapon trails' sweeps and bands, the other swept bands' packets.
    pub trails: u64,
    /// A sinking body's floor-clipped walk and a shattering body's shards.
    pub floor: u64,
    /// The tick pass and the battle frame driver.
    pub ticks: u64,
    /// The list walks, the draw ticks and the move-VM parts.
    pub lists: u64,
    /// The effect walker.
    pub walker: u64,
    /// The template tick.
    pub hud: u64,
    /// The handler and the pacer.
    pub base: u64,
    /// The caller's own cycles.
    pub extra: u64,
    /// The interrupts ([`with_interrupts`]).
    pub irqs: u64,
}

impl GroundedTerms {
    /// The frame's work, interrupts out.
    pub fn work(&self) -> u64 {
        self.prims
            + self.dispatch
            + self.draws
            + self.decodes
            + self.builds
            + self.grid
            + self.trails
            + self.floor
            + self.ticks
            + self.lists
            + self.walker
            + self.hud
            + self.base
            + self.extra
    }
    /// The ring entry this price reads, in hblanks.
    pub fn hblanks(&self) -> u16 {
        dc::hblanks(self.work() + self.irqs).min(u64::from(u16::MAX)) as u16
    }
    /// The terms in the recorder's column order.
    pub fn columns(&self) -> [u64; 15] {
        [
            self.prims,
            self.dispatch,
            self.draws,
            self.decodes,
            self.builds,
            self.grid,
            self.trails,
            self.floor,
            self.ticks,
            self.lists,
            self.walker,
            self.hud,
            self.base,
            self.extra,
            self.irqs,
        ]
    }
}

/// The effect walker's branches at their own cycles.
pub fn walker_cycles(w: &crate::frame_clock::EffectWalkCounts) -> u64 {
    let c = |n: u32, per: u32| u64::from(n) * u64::from(per);
    u64::from(WALKER_CYCLES.0)
        + c(w.live_sweeps.max(1), WALKER_CYCLES.1)
        + c(w.masters, dc::WALKER_MASTER_CYCLES)
        + c(w.spawns, dc::WALKER_SPAWN_CYCLES)
        + c(w.child_waits + w.advances, CHILD_STEP_CYCLES)
        + c(w.overruns, CHILD_OVERRUN_CYCLES.1)
        + c(w.drawn, CHILD_DRAW_CYCLES)
}

/// The template tick for `packets` linked packets.
pub fn template_cycles(packets: u32) -> u64 {
    if packets == 0 {
        return u64::from(TEMPLATE_FLOOR_CYCLES);
    }
    u64::from(TEMPLATE_CYCLES.0)
        + u64::from(packets) * u64::from(TEMPLATE_CYCLES.1)
        + u64::from(packets.saturating_sub(TEMPLATE_KNEE_PACKETS)) * u64::from(TEMPLATE_CYCLES.2)
}

/// The streak ribbon `FUN_801E1D98`: `(a call, a packet it links)` in
/// cycles, its BIOS `rand()` draws inside (seven words with the bottom
/// segment's packet, four with each one above it, `55` cycles a draw). The
/// interpreter reads a frame's calls at exactly `758 * calls + 472 * packets`
/// on Thunder Blast's bolts (`battle_jou_theeder_v3_thunder_blast_mid_cast`,
/// twelve calls over `48`, `40` and `36` packets, eight over `28`) and
/// Thunder Burst's (`battle_jou_viguro_v3_thunder_burst_mid_cast`, sixteen
/// over `52` and `56`, twelve over `44`). A ribbon priced as linked
/// triangles stood at two fifths of that, `7.6` hblanks short on a
/// twelve-bolt frame.
pub const RIBBON_CYCLES: (u32, u32) = (758, 472);

/// A census-priced battle frame on this table.
pub fn frame_terms(u: &DerivedUnits, w: &GroundedWorld) -> GroundedTerms {
    let c = |n: u32, per: u32| u64::from(n) * u64::from(per);
    let g = &u.grounded;
    let (tick_fixed, driver) = driver_cycles_of(w);
    // The effect walker and the numeral renderer run from the first body's
    // draw tick of the frame (`FUN_800480D8` `0x80048100..0x800481B0`), ahead
    // of the tick's colour test (`0x800481C0..0x800481CC`): a body faded to a
    // zero word runs them, one the dispatcher drops does not.
    let body_ticks = u.bodies > 0 || g.ghost_draws > 0 || g.dark_ticks != [0; 2];
    // The streak ribbon's calls and packets at its own law; the swept
    // bands that are neither a weapon trail's nor a ribbon's (the move-FX
    // afterimage) keep a linked triangle's price a packet.
    let other_bands = u
        .trail_packets
        .saturating_sub(u.weapon_trail_packets)
        .saturating_sub(u.ribbon_packets);
    let mut t = GroundedTerms {
        prims: u64::from(u.prims.path_cycles),
        dispatch: c(u.objects, DISPATCH_CALL_CYCLES) + c(u.prims.groups, DISPATCH_GROUP_CYCLES),
        draws: u64::from(g.draw_cycles),
        decodes: u64::from(g.decode_cycles),
        builds: c(g.shadow_builds, SHADOW_BUILD_CYCLES) + u64::from(u.effect_build_cycles),
        grid: match u.grid_cells {
            Some(_) if u.grid_walk_cycles > 0 => {
                u64::from(GRID_CALL_CYCLES) + u64::from(u.grid_walk_cycles)
            }
            Some(cells) => u64::from(GRID_CYCLES.0) + c(cells, GRID_CYCLES.1),
            None => 0,
        },
        trails: u64::from(u.trail_sweep_cycles)
            + c(u.weapon_trail_packets / 2, dc::TRAIL_BAND_CYCLES)
            + c(u.ribbon_calls, RIBBON_CYCLES.0)
            + c(u.ribbon_packets, RIBBON_CYCLES.1)
            + c(other_bands, dc::TRI_LINKED_CYCLES),
        floor: dc::floor_walk_cycles(u) + dc::shatter_walk_cycles(u),
        ticks: {
            let t = TICK_PASS_CYCLES;
            u64::from(tick_fixed)
                + c(w.living + u32::from(w.creature[0]), t.live)
                + c(w.actors.saturating_sub(w.living), t.fallen)
                + c(w.drawn.min(w.living) + u32::from(w.creature[1]), t.drawn)
                + c(w.party, t.party)
                + u64::from(driver)
                + match w.part_paths.map_or(0, |p| p.work.polls) {
                    0 => 0,
                    n => u64::from(REACH_SNAP_CYCLES.0) + c(n, REACH_SNAP_CYCLES.1),
                }
        },
        lists: u64::from(LIST_WALK_CYCLES.0)
            + match &w.part_paths {
                Some(p) => part_path_cycles(g.part_walk_cycles, p),
                None => {
                    c(w.parts, LIST_WALK_CYCLES.1)
                        + c(w.ticked, PART_TICK_CYCLES)
                        + c(w.spawned, PART_SPAWN_CYCLES)
                }
            }
            + c(w.morph_stage[0], MORPH_STAGE_CYCLES.0)
            + c(w.morph_stage[1], MORPH_STAGE_CYCLES.1)
            + c(w.morph_stage[2], MORPH_STAGE_CYCLES.2)
            + if body_ticks {
                u64::from(DRAW_TICKS_CYCLES.0)
            } else {
                0
            }
            + c(u.bodies, DRAW_TICKS_CYCLES.1)
            + c(g.dark_ticks[0], DARK_DRAW_TICK_CYCLES.0)
            + c(g.dark_ticks[1], DARK_DRAW_TICK_CYCLES.1)
            + c(g.ghost_draws, DRAW_TICKS_CYCLES.2),
        walker: match w.end {
            Some(_) => 0,
            None if !body_ticks => 0,
            None => walker_cycles(&w.walker),
        },
        hud: template_cycles(w.hud_packets),
        base: u64::from(FRAME_BASE_CYCLES),
        extra: w.extra_cycles,
        irqs: 0,
    };
    // The read's interrupts stretch the frame like its work does, so a
    // blank can land inside them.
    let work = t.work();
    let dma = dma_irq_cycles(w.table_words, w.party, driver)
        + u64::from(w.own_transfers) * DMA_IRQ_CYCLES
        + w.cd_command_cycles;
    t.irqs = match w.side_band_slot {
        // The slot's sectors that land inside the frame, which each one
        // lengthens in turn.
        Some(slot) => {
            let fixed = dma
                + if slot.issues {
                    SIDE_BAND_ISSUE_CYCLES
                } else {
                    0
                };
            let mut sectors = 0;
            loop {
                let total =
                    with_scored_interrupts(work + fixed + sectors, w.open_score, &w.blank_score);
                let landed = slot.sector_irq_cycles(total);
                if landed <= sectors {
                    break total - work;
                }
                sectors = landed;
            }
        }
        None => {
            let read = dma
                + if w.side_band_read {
                    SIDE_BAND_READ_IRQ_CYCLES
                } else {
                    0
                };
            with_scored_interrupts(work + read, w.open_score, &w.blank_score) - work
        }
    };
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The streak ribbon on the interpreter's own reading of Thunder
    /// Blast's bolts: twelve calls over `36` packets cost `26088` cycles; a
    /// swept band that is no ribbon's keeps a linked triangle's price.
    #[test]
    fn a_ribbon_costs_its_calls_and_packets() {
        let mut u = DerivedUnits {
            trail_packets: 36,
            ribbon_calls: 12,
            ribbon_packets: 36,
            ..Default::default()
        };
        let w = GroundedWorld::default();
        assert_eq!(frame_terms(&u, &w).trails, 26088);
        u.trail_packets = 40;
        assert_eq!(
            frame_terms(&u, &w).trails,
            26088 + 4 * u64::from(dc::TRI_LINKED_CYCLES)
        );
    }

    /// The first body's draw tick calls the effect walker, so a frame that
    /// dispatches no body pays neither, and one whose bodies are all faded to
    /// a zero colour word pays both.
    #[test]
    fn a_frame_with_no_body_runs_no_walker() {
        let w = GroundedWorld::default();
        let bare = frame_terms(&DerivedUnits::default(), &w);
        assert_eq!(bare.walker, 0);
        let drawn = DerivedUnits {
            bodies: 1,
            ..Default::default()
        };
        assert!(frame_terms(&drawn, &w).walker > 0);
        let mut dark = DerivedUnits::default();
        dark.grounded.dark_ticks = [1, 1];
        let dark = frame_terms(&dark, &w);
        assert_eq!(dark.walker, frame_terms(&drawn, &w).walker);
        let tick = |n: u32| u64::from(n);
        assert_eq!(
            dark.lists - bare.lists,
            tick(DRAW_TICKS_CYCLES.0 + DARK_DRAW_TICK_CYCLES.0 + DARK_DRAW_TICK_CYCLES.1)
        );
    }

    /// Bank 0 prices kinds 18 and 19 only, under bank 1's leaves.
    #[test]
    fn the_plain_bank_prices_two_leaves() {
        let path = LeafPath::Winding;
        assert_eq!(plain_leaf_pass_cycles(17, path, false), None);
        assert_eq!(plain_leaf_pass_cycles(20, path, false), None);
        let half = plain_leaf_pass_cycles(18, path, false).unwrap();
        assert_eq!(half, PRIM_BACK_EDGE_CYCLES + 68);
        assert_eq!(
            plain_leaf_pass_cycles(18, path, true),
            Some(half + QUAD_SECOND_HALF_CYCLES)
        );
    }

    /// Behind the end signal the walker, the action machine and the
    /// separation driver are out: a three-seat win's load hold reads
    /// `22_300` and `9_100` cycles of tick pass and driver in the
    /// interpreter, a lone lead's `8_200` and `8_200`.
    #[test]
    fn a_battle_ends_frames_drop_the_walker_and_the_action() {
        let u = DerivedUnits {
            bodies: 1,
            ..Default::default()
        };
        let ticks = |party, retail: u64| {
            let w = GroundedWorld {
                action_state: 0x51,
                end: Some(EndFrame::Load),
                actors: party + 1,
                party,
                living: party,
                drawn: party,
                ..Default::default()
            };
            let t = frame_terms(&u, &w);
            assert_eq!(t.walker, 0);
            assert!(t.ticks.abs_diff(retail) < 2146, "{} / {retail}", t.ticks);
            let running = frame_terms(&u, &GroundedWorld { end: None, ..w });
            assert!(running.ticks > t.ticks && running.walker > 0);
        };
        ticks(3, 22_300 + 9_100);
        ticks(1, 8_200 + 8_200);
    }

    /// The test's exits on the runner's own counts: kind 18's off-screen
    /// passes run `226` (top), `232` (bottom, first corner), `256` (left)
    /// and `266` (right) cycles, its linked ones `275`.
    #[test]
    fn the_off_screen_test_costs_its_exit() {
        let top = [(10, -5); 4];
        assert_eq!(off_screen_test(top), (true, 25));
        let bottom = [(10, 300); 4];
        assert_eq!(off_screen_test(bottom), (true, 28));
        let left = [(-5, 100); 4];
        assert_eq!(off_screen_test(left), (true, 40));
        let right = [(400, 100); 4];
        assert_eq!(off_screen_test(right), (true, 45));
        let on = [(100, 100); 4];
        assert_eq!(off_screen_test(on), (false, 38));
        let pass = |c| {
            leaf_pass_cycles(
                6,
                LeafPath::OffScreen {
                    test: off_screen_test(c).1,
                },
                false,
            )
        };
        assert_eq!(pass(top), 226 + 4);
        assert_eq!(pass(bottom), 232 + 4);
        assert_eq!(pass(left), 256 + 4);
        assert_eq!(pass(right), 266 + 4);
        let linked = leaf_pass_cycles(6, LeafPath::Linked { test: Some(38) }, false);
        assert_eq!(linked, 275 + 4);
        // A corner inside an edge later in the order runs the edge's test on.
        let late = [(100, -5), (100, -5), (100, -5), (100, 100)];
        assert_eq!(off_screen_test(late), (false, 30 + 2 * (4 + 1 + 1 + 1)));
    }

    /// The groups dominate: a made-up walk of `21` at sixteen starts. The
    /// cycles themselves are held to the routine in `retail-exec`.
    #[test]
    fn a_builder_walk_is_the_sum_of_its_steps() {
        let walk = legaia_art::BuilderWalk {
            groups: 16 * 21,
            missed: 4 * 21 + 3 * 21 + 2 * 21 + 21,
            matched: 60,
            full: 0,
        };
        let c = queue_build_cycles(&walk, &QUEUE_BUILD_CONSOLE_CYCLES);
        assert_eq!(c, 1175 + 336 * 193 + 210 * 56 + 60 * 69);
    }

    /// Three recorded shouts' first polls: Noa's Lizard Tail, Gala's Chain
    /// and Frost Breath's, from the parked bank with no decode ahead of it.
    #[test]
    fn a_shout_opens_its_polls_behind_its_commits_decode() {
        assert_eq!(shout_read_hblanks(1, cycles_of(95), false), 964);
        assert_eq!(shout_read_hblanks(2, cycles_of(105), false), 981);
        assert_eq!(shout_read_hblanks(1, 0, true), 27);
    }

    /// The polls stretch what runs under them and nothing else: a window that
    /// ends before the frame opens leaves the blanks alone, one that outlasts
    /// it takes the share throughout, and one that ends inside falls between.
    #[test]
    fn the_polls_stretch_the_work_they_cover() {
        let of = |hblanks| OpenCycles {
            work: cycles_of(hblanks),
            ..Default::default()
        };
        let open = of(600);
        let at = |wait, left| {
            polled_hblanks(
                CLIP_POLL_SHARE_MILLI,
                open,
                wait,
                left,
                0,
                &[None; SCORED_BLANKS],
            )
        };
        let bare = at(0, 0);
        assert!((624..627).contains(&bare), "{bare}");
        let full = at(0, 10_000);
        // `600 / .306`, and seven blanks of `12.5` less `.694` of `6.9`.
        assert!((2013..2017).contains(&full), "{full}");
        let half = at(0, 1000);
        assert!(bare < half && half < full, "{half}");
        // `1000` hblanks of polls hold three handlers and run `300` of work
        // in the rest, and leave some `300`, which two more lengthen.
        assert!((1323..1329).contains(&half), "{half}");
        // Work that ends ahead of the first blank pays for none.
        let short = polled_hblanks(
            CLIP_POLL_SHARE_MILLI,
            of(63),
            0,
            10_000,
            0,
            &[None; SCORED_BLANKS],
        );
        assert!((204..208).contains(&short), "{short}");
        // Every blank a long frame reaches pays for its own calc, and one
        // with no count for the mean.
        let mut late = [Some(0); SCORED_BLANKS];
        let quiet = polled_hblanks(CLIP_POLL_SHARE_MILLI, open, 0, 10_000, 0, &late);
        assert!((full - quiet).abs_diff(7) <= 1, "{full} {quiet}");
        late[6] = Some(cycles_of(20) as u32);
        assert!(
            polled_hblanks(CLIP_POLL_SHARE_MILLI, open, 0, 10_000, 0, &late).abs_diff(quiet + 20)
                <= 1
        );
        // A frame's own interrupts are not stretched either, and one that
        // shares a poll's exception takes none of its own.
        let kept = |irqs| OpenCycles {
            irq: cycles_of(8),
            irqs,
            ..of(63)
        };
        let with = |irqs| {
            polled_hblanks(
                CLIP_POLL_SHARE_MILLI,
                kept(irqs),
                0,
                10_000,
                0,
                &[None; SCORED_BLANKS],
            )
        };
        assert_eq!(with(0), short + 8);
        assert_eq!(with(4), short + 4);
        assert_eq!(at(700, 10_000), bare, "done ahead of the polls");
        let mut loud = [Some(0); SCORED_BLANKS];
        loud[0] = Some(21_463);
        let hushed = polled_hblanks(
            CLIP_POLL_SHARE_MILLI,
            open,
            0,
            0,
            0,
            &[Some(0); SCORED_BLANKS],
        );
        assert_eq!(
            polled_hblanks(CLIP_POLL_SHARE_MILLI, open, 0, 0, 0, &loud),
            hushed + 10
        );
        // Under the polls the same calc lasts what it lasts without them: no
        // poll is answered inside the handler.
        assert_eq!(
            polled_hblanks(CLIP_POLL_SHARE_MILLI, open, 0, 10_000, 0, &loud),
            quiet + 10
        );
    }

    /// Each leaf's shortest paths, as `--mode primhist` reads them.
    #[test]
    fn each_leaf_runs_its_own_paths() {
        let c = |row, path| leaf_pass_cycles(row, path, false) - PRIM_BACK_EDGE_CYCLES;
        let off = LeafPath::OffScreen { test: 25 };
        let on = LeafPath::Linked { test: Some(38) };
        let bare = LeafPath::Linked { test: None };
        assert_eq!((c(4, LeafPath::Winding), c(4, LeafPath::Near)), (68, 140));
        assert_eq!((c(4, off), c(4, on)), (214, 263));
        assert_eq!((c(5, off), c(5, on)), (192, 291));
        assert_eq!((c(7, off), c(7, on)), (220, 269));
        assert_eq!((c(8, off), c(8, on), c(8, bare)), (189, 319, 223));
        assert_eq!((c(9, LeafPath::Winding), c(9, bare)), (92, 207));
        assert_eq!((c(0, bare), c(1, bare)), (152, 169));
        assert_eq!(c(2, on), 260);
        assert_eq!(c(3, on), 299);
        // Bank 2 under bank 1, path for path: six cycles a kind-18 pass past
        // the winding test, sixteen a linked kind-19 quad, nothing else.
        for path in [LeafPath::Winding, LeafPath::Near, off, on, bare] {
            let want = u32::from(path != LeafPath::Winding) * 6;
            assert_eq!(c(6, path) - c(7, path), want, "18 {path:?}");
            let want = u32::from(matches!(path, LeafPath::Linked { .. })) * 16;
            assert_eq!(c(8, path) - c(9, path), want, "19 {path:?}");
        }
        // A quad its second half keeps.
        assert_eq!(leaf_pass_cycles(9, bare, true), 213 + 4);
    }

    /// Songi's table outlasts every seat's moves and Aluru's none, the two
    /// ends of the fights' interrupt level (`--mode dma`: two DMA interrupts
    /// a frame, and six to eight), to the tenth of a hblank the runner reads.
    #[test]
    fn a_short_table_takes_more_dma_interrupts() {
        let hb = |words, party, actors| {
            let driver = driver_cycles(0x1E, false, actors, actors);
            dc::hblanks(dma_irq_cycles(words, party, driver) * 10)
        };
        assert_eq!(hb(36_495, 3, 5), 34);
        assert_eq!(hb(33_191, 3, 5), 55, "King Frog: one seat's pair at once");
        assert_eq!(hb(25_130, 3, 5), 76, "Aluru: two seats'");
        assert_eq!(hb(24_311, 1, 2), 29, "Frog's lone member");
        let mut u = DerivedUnits::default();
        u.prims.leaves[8][0] = 100;
        u.grid_cells = Some(120);
        assert_eq!(table_words(&u), 4526 + 1300 + 120 * 52);
    }

    /// The frame driver's cycles on the library's strike states, by its seats
    /// (`--mode spans`, medians): the separation pass walks ordered pairs.
    #[test]
    fn the_driver_walks_every_pair_of_drawn_bodies() {
        for (seats, read) in [
            (2, 10_173),
            (3, 11_510),
            (4, 13_376),
            (5, 15_673),
            (6, 18_439),
        ] {
            let d = driver_cycles(0x1E, false, seats, seats);
            assert!(d.abs_diff(read) < 120, "{seats}: {d} for {read}");
        }
    }

    #[test]
    fn a_decode_follows_its_cursor() {
        assert_eq!(decode_cycles(15, 0x40), 397 + 15 * 185);
        assert_eq!(decode_cycles(15, 0x44), 434 + 15 * 544);
    }

    /// Maximum Blow's first frame under its shout: `491` hblanks of work, the
    /// polls opening `197` in behind ten of DMA interrupts, last `1217` on the
    /// recording. The interrupts ahead of the polls push that much more work
    /// under them.
    #[test]
    fn a_read_opening_part_way_in_finds_the_interrupts_done() {
        let open = |irq| OpenCycles {
            work: cycles_of(491),
            irq: cycles_of(irq),
            irqs: 4,
        };
        let cost = |irq| {
            let quiet = [None; SCORED_BLANKS];
            i32::from(polled_hblanks(
                CLIP_POLL_SHARE_MILLI,
                open(irq),
                197,
                10_000,
                0,
                &quiet,
            ))
        };
        assert!((cost(10) - 1217).abs() < 8, "{}", cost(10));
        assert_eq!(cost(10) - cost(0), 32);
    }

    /// A morphing body's pair on the runner: `7108` and `3402` cycles for a
    /// lane of `2` records and `58` vertices.
    #[test]
    fn a_clip_morph_costs_its_vertices() {
        assert_eq!(morph_cycles(0, 0, 0), 228);
        let got = i64::from(morph_cycles(1, 2, 58));
        assert!((got - (7108 + 3402)).abs() < 200, "{got}");
    }

    #[test]
    fn a_blank_inside_the_frame_adds_its_step() {
        let hb = |h: u64| cycles_of(h);
        let own = FRAME_IRQ_CYCLES;
        let (first, later) = VBLANK_IRQ_CYCLES;
        assert_eq!(with_interrupts(hb(100)), hb(100) + own);
        // Reaching the first blank with the frame's own interrupts in.
        let near = hb(252) - own - 100;
        assert_eq!(with_interrupts(near), near + own);
        let over = hb(252) - own + 100;
        assert_eq!(with_interrupts(over), over + own + first);
        // No entry stands in the gap either blank opens.
        for h in 200..560 {
            let e = dc::hblanks(with_interrupts(hb(h)));
            assert!(!(253..=261).contains(&e), "{h} -> {e}");
            assert!(!(515..=525).contains(&e), "{h} -> {e}");
        }
        let two = hb(600);
        assert_eq!(with_interrupts(two), two + own + first + later);
    }

    #[test]
    fn an_empty_frame_costs_its_fixed_routines() {
        let t = frame_terms(&DerivedUnits::default(), &GroundedWorld::default());
        assert_eq!(t.prims + t.dispatch + t.draws + t.grid, 0);
        assert_eq!(t.hud, u64::from(TEMPLATE_FLOOR_CYCLES));
        // An arts frame's two plaques, a strike's HUD, a party-wide cast's.
        assert_eq!(template_cycles(34), 1384 + 34 * 231);
        assert_eq!(template_cycles(160), 1384 + 160 * 231 + 75 * 78);
        let read = frame_terms(
            &DerivedUnits::default(),
            &GroundedWorld {
                side_band_read: true,
                ..Default::default()
            },
        );
        assert_eq!(read.irqs, t.irqs + SIDE_BAND_READ_IRQ_CYCLES);
        assert!((15..30).contains(&t.hblanks()), "{}", t.hblanks());
    }

    /// A side-band slot's sectors are paid by the frames they land in: none
    /// on the issuing pass (the second sector is `12.8` vsyncs out), the
    /// issue's own work there, and each sector's interrupt once they land.
    #[test]
    fn a_slot_read_is_paid_where_its_sectors_land() {
        let period = SIDE_BAND_SECTOR_PERIOD_CYCLES as i64;
        // Three sectors inside a window of three periods, the first two
        // behind it and the rest ahead.
        assert_eq!(side_band_sectors_in(-2 * period, 3 * period as u64, 32), 3);
        assert_eq!(side_band_sectors_in(7_229_850, 1_200_000, 32), 0);
        // The slot's last sector long gone.
        assert_eq!(side_band_sectors_in(-32 * period, 1_200_000, 32), 0);
        assert_eq!(side_band_sectors_in(-31 * period, 1_200_000, 32), 1);
        let quiet = frame_terms(&DerivedUnits::default(), &GroundedWorld::default());
        let slot = |second_sector, issues| {
            frame_terms(
                &DerivedUnits::default(),
                &GroundedWorld {
                    side_band_read: true,
                    side_band_slot: Some(SideBandSlot {
                        second_sector,
                        sectors: 33,
                        issues,
                    }),
                    ..Default::default()
                },
            )
            .irqs
        };
        assert_eq!(slot(None, false), quiet.irqs);
        assert_eq!(
            slot(Some(7_229_850), true),
            quiet.irqs + SIDE_BAND_ISSUE_CYCLES
        );
        // An empty frame is short of one sector period: a read in flight
        // lands at most one sector in it.
        assert_eq!(
            slot(Some(-period + 10), false),
            quiet.irqs + SIDE_BAND_SECTOR_IRQ_CYCLES
        );
    }

    /// The selector's seek commands lengthen the frame that sends them.
    #[test]
    fn a_selector_seek_blocks_the_frame_that_sends_it() {
        let quiet = frame_terms(&DerivedUnits::default(), &GroundedWorld::default());
        let seek = frame_terms(
            &DerivedUnits::default(),
            &GroundedWorld {
                cd_command_cycles: SELECTOR_SEEK_CYCLES.0,
                ..Default::default()
            },
        );
        assert_eq!(seek.irqs, quiet.irqs + SELECTOR_SEEK_CYCLES.0);
        assert_eq!(seek.work(), quiet.work());
        // A clip's cue sends its own ahead of its polls, which stretch the
        // frame's open cycles.
        let cue = GroundedWorld {
            cd_command_cycles: CLIP_SEEK_ISSUE_CYCLES,
            ..Default::default()
        };
        assert_eq!(
            open_cycles(&quiet, &cue).work,
            open_cycles(&quiet, &GroundedWorld::default()).work + CLIP_SEEK_ISSUE_CYCLES
        );
    }

    /// A blank whose score calc is known pays it in place of the handler's
    /// mean, and a burst can carry the frame to the next blank.
    #[test]
    fn a_blank_pays_its_own_score_calc() {
        let one = cycles_of(300);
        let mean = Some(VBLANK_SCORE_MEAN_CYCLES as u32);
        assert_eq!(
            with_scored_interrupts(one, 0, &[mean; SCORED_BLANKS]),
            with_interrupts(one)
        );
        assert_eq!(
            with_scored_interrupts(one, 0, &[Some(0); SCORED_BLANKS]),
            with_interrupts(one) - VBLANK_SCORE_MEAN_CYCLES
        );
        // Ten hblanks short of the second blank with a quiet first one, and
        // a sixteen-hblank burst on it: the second blank's handler lands too.
        let near = cycles_of(VBLANK_HBLANKS.1 - 10) - FRAME_IRQ_CYCLES - VBLANK_IRQ_CYCLES.0;
        let mut burst = [None; SCORED_BLANKS];
        burst[0] = Some(cycles_of(16) as u32);
        assert_eq!(
            with_scored_interrupts(near, 0, &burst),
            with_interrupts(near) - VBLANK_SCORE_MEAN_CYCLES + cycles_of(16) + VBLANK_IRQ_CYCLES.1
        );
    }

    /// A burst on the blank a frame opens on holds its start, so a frame a
    /// few hblanks short of a blank reaches it.
    #[test]
    fn a_burst_on_the_opening_blank_brings_the_next_one_forward() {
        let quiet = [Some(0); SCORED_BLANKS];
        let near = cycles_of(VBLANK_HBLANKS.1 - 4) - FRAME_IRQ_CYCLES - VBLANK_IRQ_CYCLES.0
            + VBLANK_SCORE_MEAN_CYCLES;
        let at = |hblanks: u64| with_scored_interrupts(near, cycles_of(hblanks) as u32, &quiet);
        assert_eq!(at(3), at(0));
        assert_eq!(
            at(5),
            at(0) + VBLANK_IRQ_CYCLES.1 - VBLANK_SCORE_MEAN_CYCLES
        );
        let open = OpenCycles {
            work: cycles_of(VBLANK_HBLANKS.0 - 4),
            ..Default::default()
        };
        assert!(
            polled_hblanks(
                CLIP_POLL_SHARE_MILLI,
                open,
                0,
                0,
                cycles_of(5) as u32,
                &quiet
            ) > polled_hblanks(CLIP_POLL_SHARE_MILLI, open, 0, 0, 0, &quiet)
        );
    }

    /// A part on the morph stage costs its calls and its vertices in the
    /// list walk: Frost Breath's breath meshes.
    #[test]
    fn a_morphing_part_costs_its_stage_in_the_list_walk() {
        let u = DerivedUnits::default();
        let rest = frame_terms(
            &u,
            &GroundedWorld {
                parts: 2,
                ..Default::default()
            },
        );
        let staged = frame_terms(
            &u,
            &GroundedWorld {
                parts: 2,
                morph_stage: [2, 60, 120],
                ..Default::default()
            },
        );
        assert_eq!(staged.lists - rest.lists, 2 * 320 + 60 * 22 + 120 * 61);
        assert_eq!(staged.prims, rest.prims);
    }
}
