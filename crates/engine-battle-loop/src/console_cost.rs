//! The grounded table ([`crate::grounded_cost`]) on a console's CPU clock.
//!
//! The table prices a battle frame in PCSX-Redux's cycles, two an
//! instruction and one a data access whatever the code does. A console (and
//! Mednafen, which models it) runs cached code at one cycle an instruction
//! and spends its time on cache-line fills, main-RAM loads and the GTE, so
//! the two clocks part by routine and not by one factor: the ground grid's
//! scratchpad walk costs `.64` of its PCSX-Redux cycles, a primitive the
//! winding test drops `1.35` times them (the CPU waits out the transform it
//! throws away).
//!
//! Every ratio here is the retail interpreter's: the same frames priced on
//! both clocks (`retail-exec battle-cost --mode parts`, with and without
//! `--console-clock`) over the `87` strike and arts film states, three frames
//! each. Held out, on the frames of two Mednafen RAM films seated in the
//! interpreter (`--frame-image`), the console clock plus the interrupts below
//! reads Mednafen's own CPU word `gp+0x3A8` to about a hblank
//! (`docs/tooling/retail-frame-cost.md`, "A Mednafen frame in the
//! interpreter").
//!
//! REF: FUN_80043390, FUN_801D02C0, FUN_80048A08, FUN_800173BC

use crate::derived_cost::DerivedUnits;
use crate::grounded_cost::{self as gc, GroundedWorld};

/// Cycles a primitive costs on the console clock over its PCSX-Redux price,
/// by leaf ([`crate::derived_cost::LEAF_COSTS`]' order) and fate (linked, off
/// screen, culled).
pub const LEAF_CONSOLE_DELTA: [[i64; 3]; 10] = [
    [-22, 0, -12],
    [15, 0, 38],
    [-11, -43, 3],
    [-18, -30, 36],
    [-83, -74, 0],
    [-55, -22, 35],
    [-62, -57, 3],
    [-7, -5, 25],
    [12, -16, 32],
    [-11, 0, 30],
];

/// A term's console cycles in thousandths of its PCSX-Redux ones.
pub mod milli {
    /// `FUN_80043390`'s calls (`949`) and groups (`912`).
    pub const DISPATCH: u64 = 930;
    /// `FUN_80048A08`.
    pub const DRAWS: u64 = 1005;
    /// `FUN_8004998C`.
    pub const DECODES: u64 = 981;
    /// `FUN_80028158`.
    pub const BUILDS: u64 = 706;
    /// `FUN_801D02C0`.
    pub const GRID: u64 = 641;
    /// `FUN_8002735C`, off the two RAM films (no library state draws a trail).
    pub const TRAILS: u64 = 650;
    /// No state read holds a sinking body's walk: a whole pass's ratio.
    pub const FLOOR: u64 = 926;
    /// `FUN_8002519C` (`1196`) and `FUN_80046A20` (`1289`).
    pub const TICKS: u64 = 1230;
    /// `FUN_8001ADA4` (`1135`), `FUN_800480D8` (`1232`), `FUN_80049348`
    /// (`1602`) and `FUN_80021DF4` (`1150`), by their share.
    pub const LISTS: u64 = 1190;
    /// `FUN_801E0080`'s call and sweeps.
    pub const WALKER: u64 = 732;
    /// A child's step, wait or overrun advance.
    pub const CHILD_STEP: u64 = 1235;
    /// A child's draw.
    pub const CHILD_DRAW: u64 = 809;
    /// `FUN_8004DA00`.
    pub const HUD: u64 = 1038;
    /// `FUN_80016444` and `FUN_80025EEC` (`1396`) with the pacer's own share
    /// at par.
    pub const BASE: u64 = 1120;
    /// The `"ME"` reader ([`crate::frame_clock::ME_DECODE_CONSOLE_CYCLES_PER_STEP_MILLI`]
    /// over its PCSX-Redux rate).
    pub const EXTRA: u64 = 512;
}

/// Tenths of a hblank the interrupts add to a frame's window on Mednafen:
/// the frame's own, and each vertical blank it reaches. The CPU word of two
/// films less the interpreter's console clock over the same frames reads
/// `19.2` with one blank inside (`31` frames), `37.6` with two (`130`) and
/// `54.7` with three (`55`), flat between the blanks.
pub const FRAME_IRQ_TENTHS: u64 = 12;
/// See [`FRAME_IRQ_TENTHS`].
pub const VBLANK_IRQ_TENTHS: u64 = 180;
/// Tenths of a hblank into its window at which a frame meets its first
/// vertical blank, the rest a field apart. The window opens where the frame
/// end's `VSync(n)` returns, behind the handler of the blank that ended the
/// wait, so the next is a field less that handler away: `263 - 18`. The same
/// reading puts PCSX-Redux's at `263 - 11.5`
/// ([`gc::VBLANK_HBLANKS`], `252`, off its recordings' gaps). On `235`
/// unpolled passes of three Mednafen films seated in the interpreter, work
/// of `489` hblanks and up takes the second blank, where PCSX-Redux's `514`
/// left `489` to `495` a handler short.
///
/// REF: FUN_800173BC
pub const FIRST_VBLANK_TENTHS: u64 = gc::VBLANK_PERIOD_HBLANKS * 10 - VBLANK_IRQ_TENTHS;

/// `tenths` of a hblank of CPU time with the handler of every vertical blank
/// it reaches, itself lengthened by them.
pub fn with_blanks(mut tenths: u64) -> u64 {
    let mut blank = FIRST_VBLANK_TENTHS;
    while tenths >= blank {
        tenths += VBLANK_IRQ_TENTHS;
        blank += gc::VBLANK_PERIOD_HBLANKS * 10;
    }
    tenths
}

/// `price`, a frame's entry with its own blanks in, with `added` hblanks of
/// work more and the handlers of the blanks that work carries it to.
pub fn with_added_work(price: u16, added: u16) -> u16 {
    let field = gc::VBLANK_PERIOD_HBLANKS * 10;
    let mut tenths = u64::from(price) * 10;
    // The first blank the price has not met.
    let mut blank = FIRST_VBLANK_TENTHS;
    while tenths >= blank {
        blank += field;
    }
    tenths += u64::from(added) * 10;
    while tenths >= blank {
        tenths += VBLANK_IRQ_TENTHS;
        blank += field;
    }
    (tenths / 10).min(u64::from(u16::MAX)) as u16
}

/// Ten times the CPU cycles of a line (`3412.5` GPU clocks).
const CYCLES_PER_HBLANK_X10: u64 = 21_526;

/// A census-priced frame's work on the console clock, in cycles, interrupts
/// out: [`gc::frame_terms`]' terms at their own ratios.
pub fn work_cycles(u: &DerivedUnits, w: &GroundedWorld) -> u64 {
    let t = gc::frame_terms(u, w);
    let delta: i64 = u
        .prims
        .leaves
        .iter()
        .zip(LEAF_CONSOLE_DELTA.iter())
        .flat_map(|(n, d)| n.iter().zip(d.iter()))
        .map(|(&n, &d)| i64::from(n) * d)
        .sum();
    let prims = t.prims.saturating_add_signed(delta);
    let draws = u64::from(w.walker.drawn) * u64::from(gc::CHILD_DRAW_CYCLES);
    let sweeps = u64::from(gc::WALKER_CYCLES.0)
        + u64::from(w.walker.live_sweeps.max(1)) * u64::from(gc::WALKER_CYCLES.1);
    let steps = t.walker.saturating_sub(draws + sweeps);
    let scaled = t.dispatch * milli::DISPATCH
        + t.draws * milli::DRAWS
        + t.decodes * milli::DECODES
        + t.builds * milli::BUILDS
        + t.grid * milli::GRID
        + t.trails * milli::TRAILS
        + t.floor * milli::FLOOR
        + t.ticks * milli::TICKS
        + t.lists * milli::LISTS
        + sweeps * milli::WALKER
        + steps * milli::CHILD_STEP
        + draws * milli::CHILD_DRAW
        + t.hud * milli::HUD
        + t.base * milli::BASE
        + t.extra * milli::EXTRA;
    prims + scaled / 1000
}

/// The frame's window on a console's clock, interrupts in, in hblanks: what
/// `FUN_800173BC`'s first `VSync(1)` reads.
pub fn frame_hblanks(u: &DerivedUnits, w: &GroundedWorld) -> u16 {
    let tenths = with_blanks(work_cycles(u, w) * 100 / CYCLES_PER_HBLANK_X10 + FRAME_IRQ_TENTHS);
    ((tenths + 5) / 10).min(u64::from(u16::MAX)) as u16
}

/// `price`, hblanks of PCSX-Redux's clock over the frame `u` / `w` count, on
/// a console's: the frame's own ratio of the two clocks over the grounded
/// table. A pricing keeps its level and takes the machine's scale. The
/// caller's extra cycles are left out; it prices those on the machine itself.
pub fn rescale(price: u16, u: &DerivedUnits, w: &GroundedWorld) -> u16 {
    let w = GroundedWorld {
        extra_cycles: 0,
        ..*w
    };
    let pcsx = u64::from(gc::frame_terms(u, &w).hblanks()).max(1);
    let console = u64::from(frame_hblanks(u, &w));
    (u64::from(price) * console / pcsx).min(u64::from(u16::MAX)) as u16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::derived_cost::PrimTally;

    fn strike(grid: bool) -> (DerivedUnits, GroundedWorld) {
        // About an arts strike's frame with two ghosts in view.
        let mut leaves = [[0u32; 3]; 10];
        leaves[4] = [320, 85, 324];
        leaves[6] = [417, 339, 645];
        leaves[8] = [585, 49, 388];
        leaves[7] = [264, 353, 543];
        leaves[9] = [516, 0, 474];
        let path_cycles = leaves
            .iter()
            .zip(crate::derived_cost::LEAF_COSTS)
            .map(|(n, l)| n[0] * l.linked + n[1] * l.off_screen + n[2] * l.culled)
            .sum();
        let u = DerivedUnits {
            prims: PrimTally {
                leaves,
                path_cycles,
                groups: 191,
                ..Default::default()
            },
            objects: 101,
            bodies: 5,
            grid_cells: grid.then_some(110),
            ..Default::default()
        };
        let w = GroundedWorld {
            action_state: 0x1E,
            actors: 8,
            party: 3,
            parts: 1,
            ..Default::default()
        };
        (u, w)
    }

    /// The grid's walk is the cheapest routine a console runs against
    /// PCSX-Redux, so a frame without it keeps more of its price.
    #[test]
    fn a_frames_ratio_follows_its_mix() {
        let (u, w) = strike(true);
        let (v, _) = strike(false);
        let with = rescale(1000, &u, &w);
        let without = rescale(1000, &v, &w);
        assert!((900..960).contains(&with), "{with}");
        assert!(without > with + 10, "{without} {with}");
    }

    #[test]
    fn each_blank_the_window_reaches_adds_its_handler() {
        let u = DerivedUnits::default();
        // Cycles of the reader at `512` thousandths.
        let at = |hb: u64| {
            let w = GroundedWorld {
                extra_cycles: hb * CYCLES_PER_HBLANK_X10 * 100 / milli::EXTRA,
                ..Default::default()
            };
            frame_hblanks(&u, &w)
        };
        for hb in 0..700 {
            let e = at(hb);
            assert!(!(246..262).contains(&e) && !(509..525).contains(&e), "{e}");
        }
        assert_eq!(at(600) - at(590), 10);
    }

    /// Work added to a priced frame takes the handler of a blank it carries
    /// the frame to, and none its price already holds.
    #[test]
    fn added_work_takes_the_blanks_it_reaches() {
        assert_eq!(with_added_work(612, 93), 705);
        assert_eq!(with_added_work(470, 62), 550);
        assert_eq!(with_added_work(410, 62), 472);
        assert_eq!(with_added_work(230, 0), 230);
    }
}
