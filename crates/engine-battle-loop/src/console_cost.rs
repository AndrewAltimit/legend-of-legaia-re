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
    /// A sinking body's walk: `FUN_8002735C` (`662`) and the clip matrix
    /// `FUN_8001C204` (`1009`) by their share, over the `273` objects of the
    /// sink that ends `party_battle_vahn_string_pre`, seated off its Mednafen
    /// RAM film.
    pub const FLOOR: u64 = 686;
    /// The shatter renderer `FUN_80029888`: no film read holds one, so a
    /// whole pass's ratio.
    pub const SHATTER: u64 = 926;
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
    /// `FUN_80016444`, `FUN_80025EEC` and the pacer `FUN_80016B6C` up to its
    /// `VSync(1)`: the window less every other routine, `20_500` cycles on
    /// this clock against `12_750` over some three hundred passes of four
    /// Mednafen RAM films (half of them within `500`). The pacer is most of
    /// it, cold code and I/O writes once a frame.
    pub const BASE: u64 = 1608;
    /// The `"ME"` reader ([`crate::frame_clock::ME_DECODE_CONSOLE_CYCLES_PER_STEP_MILLI`]
    /// over its PCSX-Redux rate).
    pub const EXTRA: u64 = 512;
}

/// Tenths of a hblank a frame's CPU word reads over its work on Mednafen with
/// no vertical blank inside, and what each blank that keys no note adds. The
/// word `gp+0x3A8` less the interpreter's console clock over the same pass,
/// on passes whose own blanks and neighbours' key nothing (the interpreter's
/// vblank handler at its floor): `16.1` with one blank inside (`39` passes of
/// three films), `35.3` with two (`15`) and `51.4` with three (`4`). Over every
/// pass, loud blanks in, the same reads `18.3`, `36.8` and `54.2`: a level read
/// off those already holds the score's mean calc, so a frame whose notes are
/// counted ([`GroundedWorld::blank_score`]) would pay for them twice.
pub const FRAME_IRQ_TENTHS: i64 = -10;
/// See [`FRAME_IRQ_TENTHS`].
pub const VBLANK_IRQ_TENTHS: u64 = 177;
/// What the score's mean calc adds to a blank whose notes no host counts:
/// [`gc::VBLANK_SCORE_MEAN_CYCLES`] on this clock.
pub const VBLANK_SCORE_MEAN_TENTHS: u64 = score_tenths(gc::VBLANK_SCORE_MEAN_CYCLES);
/// Tenths of a hblank into its window at which a frame meets its first
/// vertical blank, the rest a field apart. The window opens where the frame
/// end's `VSync(n)` returns, behind the handler of the blank that ended the
/// wait, so the next is a field less that handler away: `263 - 17.7`. The same
/// reading puts PCSX-Redux's at `263 - 11.5`
/// ([`gc::VBLANK_HBLANKS`], `252`, off its recordings' gaps). On `235`
/// unpolled passes of three Mednafen films seated in the interpreter, work
/// of `489` hblanks and up takes the second blank, where PCSX-Redux's `514`
/// left `489` to `495` a handler short.
///
/// REF: FUN_800173BC
pub const FIRST_VBLANK_TENTHS: u64 = gc::VBLANK_PERIOD_HBLANKS * 10 - VBLANK_IRQ_TENTHS;

/// The score's calc `FUN_80062F98` on a console's clock, in thousandths of
/// its PCSX-Redux cycles: `25` blanks that key notes, over five strike and
/// art states run in the interpreter on both clocks.
pub const SCORE_CALC_MILLI: u64 = 1217;

/// `calc` cycles of the score on PCSX-Redux's clock, in tenths of a hblank on
/// this one.
const fn score_tenths(calc: u64) -> u64 {
    calc * SCORE_CALC_MILLI / 10 / CYCLES_PER_HBLANK_X10
}

/// `tenths` of a hblank of CPU time with the handler of every vertical blank
/// it reaches, itself lengthened by them. [`VBLANK_IRQ_TENTHS`] is a blank
/// that keys nothing; `score` holds each blank's calc over a quiet one, in
/// PCSX-Redux cycles ([`GroundedWorld::blank_score`]), and a blank with no
/// count takes the score's mean.
pub fn with_blanks(mut tenths: u64, score: &[Option<u32>; 4]) -> u64 {
    let mut blank = FIRST_VBLANK_TENTHS;
    let mut notes = score.iter();
    while tenths >= blank {
        tenths += VBLANK_IRQ_TENTHS
            + match notes.next().copied().flatten() {
                Some(calc) => score_tenths(u64::from(calc)),
                None => VBLANK_SCORE_MEAN_TENTHS,
            };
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
    let shatter = crate::derived_cost::shatter_walk_cycles(u);
    let scaled = t.dispatch * milli::DISPATCH
        + t.draws * milli::DRAWS
        + t.decodes * milli::DECODES
        + t.builds * milli::BUILDS
        + t.grid * milli::GRID
        + t.trails * milli::TRAILS
        + t.floor.saturating_sub(shatter) * milli::FLOOR
        + shatter * milli::SHATTER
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
    let tenths = with_blanks(
        (work_cycles(u, w) * 100 / CYCLES_PER_HBLANK_X10).saturating_add_signed(FRAME_IRQ_TENTHS),
        &w.blank_score,
    );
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
    // A fitted price holds the handler's mean calc and not the blank's own,
    // so its side of the ratio does too and the notes stay in the answer.
    let mean = GroundedWorld {
        blank_score: [None; 4],
        ..w
    };
    let pcsx = u64::from(gc::frame_terms(u, &mean).hblanks()).max(1);
    let console = u64::from(frame_hblanks(u, &w));
    (u64::from(price) * console / pcsx).min(u64::from(u16::MAX)) as u16
}

/// What a frame priced `price` on a console's clock, its blanks in, costs
/// while a clip's stop watch polls the drive: the work between the blanks over
/// the share the polls leave
/// ([`CONSOLE_CLOCK_POLL_SHARE_PER_MILLE`](legaia_engine_cast::cast_module_frame_step::CONSOLE_CLOCK_POLL_SHARE_PER_MILLE)),
/// and the handlers of the blanks the longer frame reaches.
///
/// REF: FUN_8003D764, FUN_8005DAB0
pub fn polled(price: u16) -> u16 {
    use legaia_engine_cast::cast_module_frame_step::CONSOLE_CLOCK_POLL_SHARE_PER_MILLE as SHARE;
    let mut work = u64::from(price) * 10;
    let mut blank = FIRST_VBLANK_TENTHS;
    while u64::from(price) * 10 >= blank {
        work = work.saturating_sub(VBLANK_IRQ_TENTHS);
        blank += gc::VBLANK_PERIOD_HBLANKS * 10;
    }
    let share = u64::from(SHARE);
    let polls = work * share / (1000 - share) / 10;
    with_added_work(price, polls.min(u64::from(u16::MAX)) as u16)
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

    /// A voiced item's frames: `405` hblanks of work and a blank.
    #[test]
    fn the_polls_stretch_the_work_between_the_blanks() {
        assert_eq!(polled(405), 451);
        // `448` and a handler of them carries the frame to its second blank.
        assert_eq!(polled(466), 537);
        assert_eq!(polled(200), 224);
    }

    /// A burst of ten PCSX-Redux hblanks on the blank a frame reaches.
    #[test]
    fn a_blank_pays_its_own_notes() {
        let quiet = [Some(0); 4];
        let burst = [Some(0), Some(21_463), Some(0), Some(0)];
        assert_eq!(with_blanks(4000, &burst), 4177);
        assert_eq!(with_blanks(4950, &burst), 4950 + 354 + 121);
        assert_eq!(with_blanks(4950, &quiet), 4950 + 354);
        // A blank no host counts takes the score's mean.
        let mean = with_blanks(4000, &[None; 4]);
        assert_eq!(mean, 4177 + VBLANK_SCORE_MEAN_TENTHS);
    }

    /// Work added to a priced frame takes the handler of a blank it carries
    /// the frame to, and none its price already holds.
    #[test]
    fn added_work_takes_the_blanks_it_reaches() {
        assert_eq!(with_added_work(612, 93), 705);
        assert_eq!(with_added_work(470, 62), 549);
        assert_eq!(with_added_work(410, 62), 472);
        assert_eq!(with_added_work(230, 0), 230);
    }
}
