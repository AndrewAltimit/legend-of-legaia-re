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
    /// `FUN_80048A08`.
    pub const DRAWS: u64 = 1005;
    /// `FUN_8004998C`.
    pub const DECODES: u64 = 981;
    /// `FUN_80028158`.
    pub const BUILDS: u64 = 706;
    /// The effect nodes' mesh builders over the summons and Seru in the
    /// interpreter, `1_462` calls of `FUN_80028158` (`756`) and `86` of the
    /// ribbon emitter `FUN_801CFA48` (`775`).
    pub const EFFECT_BUILDS: u64 = 760;
    /// `FUN_801D02C0`.
    pub const GRID: u64 = 641;
    /// `FUN_8002735C`, off the two RAM films (no library state draws a trail).
    pub const TRAILS: u64 = 650;
    /// A sinking body's walk: `FUN_8002735C` (`662`) and the clip matrix
    /// `FUN_8001C204` (`1009`) by their share, over the `273` objects of the
    /// sink that ends `party_battle_vahn_string_pre`, seated off its Mednafen
    /// RAM film.
    pub const FLOOR: u64 = 686;
    /// The same renderer walked path by path, its clip matrix in: `307`
    /// objects of eleven summons and Seru (`621`, the matrix `1036`).
    pub const TABLE: u64 = 640;
    /// The shatter renderer `FUN_80029888`, over six frames of Gola Gola
    /// breaking up at the end of its summon (a Mednafen RAM film of
    /// `gola_gola_summon_mid_cast`, arm 14, `27` renderer calls a frame with
    /// the two ghosts' in): `642` to `663`.
    pub const SHATTER: u64 = 648;
    /// The same renderer under a sweep, whose shards each build a matrix of
    /// their own: `740` to `798` over four states of three casts, where the
    /// default word reads `633` to `651` over twelve.
    pub const SHATTER_SWEEP: u64 = 785;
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
    /// The `"ME"` reader ([`crate::frame_clock::ME_DECODE_CONSOLE_CYCLES_PER_STEP_MILLI`]
    /// over its PCSX-Redux rate).
    pub const EXTRA: u64 = 512;
}

/// What a quad the tessellating leaf `0x80045BB4` splits saves on this clock:
/// `4891` cycles on PCSX-Redux's and `2551` here, over `7_813` quads of `22`
/// summons and Seru. A quad it drops costs the same on both.
///
/// REF: FUN_80045BB4
pub const SPLIT_QUAD_CONSOLE_SAVED: u64 = 2340;

/// The scanline wash `FUN_801F2410` on this clock, a call and a strip
/// ([`crate::frame_clock::scanline_wash_cycles`]): `80_200` cycles at `448`
/// strips and `97_700` at `672`.
pub const fn scanline_wash_cycles(strips: u32) -> u64 {
    if strips == 0 {
        return 0;
    }
    45_190 + 78 * strips as u64
}

/// The CLUT-cell HSV writer `FUN_80019D50` with its upload, and PROT 0920's
/// rain `FUN_801F7B88`, in thousandths of their PCSX-Redux cycles (`19`
/// calls over five casts, `650` to `790`; two calls).
pub const CLUT_CELL_MILLI: u64 = 674;
/// See [`CLUT_CELL_MILLI`].
pub const RAIN_MILLI: u64 = 1046;

/// What a primitive's loop pass saves on this clock beside its leaf's delta:
/// the back edge, a `bgtz` and its delay slot out of the cache, at a cycle
/// each where PCSX-Redux charges two.
pub const BACK_EDGE_CONSOLE_SAVED: u64 = 2;

/// The dispatcher `FUN_80043390` on this clock: a call with its groups, and
/// more for each group whose leaf shares the dispatcher's lines of the 4 KiB
/// instruction cache. Bank 1's leaves of kinds 18 and 19 (`0x800453BC..`,
/// `0x80045584..`) fall on the lines of `0x80043390..0x80043620`, so the
/// group head is fetched again behind each; bank 2's do not. Over `241`
/// passes of three Mednafen RAM films in the interpreter, back edges out, the
/// two read a frame's dispatch to `249` cycles rms of a mean `32_500`. A
/// group that evicts nothing cannot be told from its call there: two go with
/// every call.
pub const DISPATCH_CONSOLE_CYCLES: (u64, u64) = (428, 109);

/// `FUN_80016444`, `FUN_80025EEC` and the pacer `FUN_80016B6C` up to its
/// `VSync(1)` on this clock: the window less every other routine, at the
/// median of the same `241` passes (`22_100`, `21_400` and `18_500` by film).
/// The pacer is most of it, cold code and I/O writes once a frame.
pub const FRAME_BASE_CONSOLE_CYCLES: u64 = 21_400;

/// One poll of the acting member's walk onto the edge of its reach
/// (`FUN_8004AD80` `0x8004BF7C..0x8004C118`: the range law `FUN_8004E2F0`, the
/// bearing `FUN_80019B28` and the step). Seven commits of `4` to `34` polls in
/// the interpreter: `503` a poll over `1150` a commit, to `30` cycles
/// (PCSX-Redux's clock `504` over `310`).
///
/// REF: FUN_8004AD80, FUN_8004E2F0, FUN_80019B28
pub const REACH_SNAP_POLL_CYCLES: u64 = 503;

/// The action seed's arm (`0x0C`) over the driver's usual pass, its queue
/// builder left out ([`gc::QUEUE_BUILD_CONSOLE_CYCLES`]): the name and target
/// plaques `FUN_801E6D84` raises, each string measured glyph by glyph
/// (`FUN_80035F04`, `15_900` cycles in all), and the arm's own cold code. The
/// driver runs `35_341` cycles on the seed of Noa's string against `17_126`
/// on the passes behind it. Vahn's seed, the round's first, also draws the
/// command window's last frame, `3_500` more.
///
/// REF: FUN_801E295C, FUN_801E6D84
pub const SEED_ARM_CYCLES: u64 = 18_200;

/// A part's seating on this clock, for a pricing that counts no births
/// ([`gc::PART_SPAWN_CYCLES`] at this clock's rate: a burst's thirteen parts
/// cost `29_100` cycles over a tick on eight strikes).
///
/// REF: FUN_80021B04, FUN_80023070
pub const PART_BIRTH_CYCLES: u64 = 2237;

/// What a sector of a data read costs the pass it lands in on this clock: its
/// data-ready interrupt into the read poller `FUN_8003EF14` and the transfer
/// of its `2048` bytes, which the CPU stands out. Mednafen's CPU word over the
/// interpreter's on `23` passes that a side-band slot streams through (Noa's
/// Done band and Theeder's opening, two films) grows `5.5` hblanks a sector
/// that lands inside the pass's own work, from nothing (`.07`).
///
/// REF: FUN_8005DAB0, FUN_8003EF14
pub const READ_SECTOR_CYCLES: u64 = 11_840;

/// A word of a sound bank's DMA into the SPU, which the game waits out
/// (`SsVabTransCompleted(1)` spins on the transfer's event, `0x8006BC28`):
/// Mednafen `1.29.0` holds channel 4 `47` cycles behind each word it moves
/// (`psx/dma.cpp`, `RunChannelI`), whatever the CPU does meanwhile. Its author
/// notes the machine's average nearer `69`.
///
/// REF: FUN_8006BBC8, FUN_80069B18
pub const SPU_DMA_WORD_CYCLES: u64 = 48;

/// The wait on a VAB body of `bytes` going to the SPU: `FUN_80069B18` sends it
/// in blocks of `0x40` bytes (`0x80069D24..0x80069D5C`).
pub const fn spu_bank_transfer_cycles(bytes: u32) -> u64 {
    bytes.div_ceil(0x40) as u64 * 16 * SPU_DMA_WORD_CYCLES
}

/// `price` with the sectors of a data read that land inside the pass, the
/// first of its `count` so many cycles past the pass's start: each lengthens
/// the pass, which can bring the next one in.
pub fn with_read_sectors(price: u16, first: i64, count: u64) -> u16 {
    let mut sectors = 0;
    loop {
        let longer = with_added_work(price, hblanks(sectors * READ_SECTOR_CYCLES));
        let span = u64::from(longer) * CYCLES_PER_HBLANK_X10 / 10;
        let landed = gc::side_band_sectors_in(first, span, count);
        if landed <= sectors {
            return longer;
        }
        sectors = landed;
    }
}

/// `cycles` of this clock in whole hblanks.
pub const fn hblanks(cycles: u64) -> u16 {
    let h = (cycles * 10 + CYCLES_PER_HBLANK_X10 / 2) / CYCLES_PER_HBLANK_X10;
    if h > u16::MAX as u64 {
        u16::MAX
    } else {
        h as u16
    }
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
pub fn with_blanks(mut tenths: u64, score: &gc::BlankScore) -> u64 {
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

/// A census-priced frame's work on the console clock, term by term, in
/// cycles, interrupts out: [`gc::frame_terms`]' terms at their own ratios, in
/// [`gc::GroundedTerms::columns`]' order without its interrupts.
pub fn work_terms(u: &DerivedUnits, w: &GroundedWorld) -> [u64; 14] {
    let t = gc::frame_terms(u, w);
    let delta: i64 = u
        .prims
        .leaves
        .iter()
        .zip(LEAF_CONSOLE_DELTA.iter())
        .flat_map(|(n, d)| n.iter().zip(d.iter()))
        .map(|(&n, &d)| i64::from(n) * d)
        .sum();
    let passes: u64 = u.prims.leaves.iter().flatten().map(|&n| u64::from(n)).sum();
    // Behind a battle's end signal the walker does not run at all.
    let draws = if t.walker == 0 {
        0
    } else {
        u64::from(w.walker.drawn) * u64::from(gc::CHILD_DRAW_CYCLES)
    };
    let sweeps = if t.walker == 0 {
        0
    } else {
        u64::from(gc::WALKER_CYCLES.0)
            + u64::from(w.walker.live_sweeps.max(1)) * u64::from(gc::WALKER_CYCLES.1)
    };
    let steps = t.walker.saturating_sub(draws + sweeps);
    let shatter = crate::derived_cost::shatter_walk_cycles(u);
    let swept = u64::from(u.shatter_sweep_cycles).min(shatter);
    let effect_builds = u64::from(u.effect_build_cycles).min(t.builds);
    // The walk by its paths, or on the sink's means.
    let table = if u.table_walk_cycles > 0 {
        milli::TABLE
    } else {
        milli::FLOOR
    };
    [
        t.prims
            .saturating_add_signed(delta)
            .saturating_sub(passes * BACK_EDGE_CONSOLE_SAVED)
            .saturating_sub(u64::from(u.prims.split_quads) * SPLIT_QUAD_CONSOLE_SAVED),
        u64::from(u.objects) * DISPATCH_CONSOLE_CYCLES.0
            + u64::from(u.prims.evicting_groups) * DISPATCH_CONSOLE_CYCLES.1,
        t.draws * milli::DRAWS / 1000,
        t.decodes * milli::DECODES / 1000,
        ((t.builds - effect_builds) * milli::BUILDS + effect_builds * milli::EFFECT_BUILDS) / 1000,
        t.grid * milli::GRID / 1000,
        t.trails * milli::TRAILS / 1000,
        (t.floor.saturating_sub(shatter) * table
            + (shatter - swept) * milli::SHATTER
            + swept * milli::SHATTER_SWEEP)
            / 1000,
        t.ticks * milli::TICKS / 1000,
        t.lists * milli::LISTS / 1000,
        (sweeps * milli::WALKER + steps * milli::CHILD_STEP + draws * milli::CHILD_DRAW) / 1000,
        t.hud * milli::HUD / 1000,
        FRAME_BASE_CONSOLE_CYCLES,
        t.extra * milli::EXTRA / 1000 + w.own_console_cycles,
    ]
}

/// The sum of [`work_terms`].
pub fn work_cycles(u: &DerivedUnits, w: &GroundedWorld) -> u64 {
    work_terms(u, w).iter().sum()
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
        own_console_cycles: 0,
        ..*w
    };
    // A fitted price holds the handler's mean calc and not the blank's own,
    // so its side of the ratio does too and the notes stay in the answer.
    let mean = GroundedWorld {
        blank_score: [None; gc::SCORED_BLANKS],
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

    /// The routines whose ratio is not their term's own: a quad the
    /// tessellating leaf splits, an effect node's build, a swept shatter, and
    /// the cycles a caller counted on this clock.
    #[test]
    fn a_casts_own_routines_take_their_own_ratios() {
        let w = GroundedWorld::default();
        let base = work_cycles(&DerivedUnits::default(), &w);
        let over = |u: DerivedUnits| work_cycles(&u, &w) - base;
        let split = DerivedUnits {
            prims: PrimTally {
                path_cycles: 10 * gc::split_quad_pass_cycles(false),
                split_quads: 10,
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(over(split), 10 * (4894 - 2340));
        let build = DerivedUnits {
            effect_build_cycles: 10_000,
            ..Default::default()
        };
        assert_eq!(over(build), 7_600);
        let shatter = |swept| DerivedUnits {
            shatter_path_cycles: 100_000,
            shatter_sweep_cycles: swept,
            ..Default::default()
        };
        assert_eq!(over(shatter(0)), 64_800);
        assert_eq!(over(shatter(100_000)), 78_500);
        let own = GroundedWorld {
            own_console_cycles: 5_000,
            ..w
        };
        assert_eq!(work_cycles(&DerivedUnits::default(), &own), base + 5_000);
    }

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
        let quiet = [Some(0); gc::SCORED_BLANKS];
        let mut burst = [Some(0); gc::SCORED_BLANKS];
        burst[1] = Some(21_463);
        assert_eq!(with_blanks(4000, &burst), 4177);
        assert_eq!(with_blanks(4950, &burst), 4950 + 354 + 121);
        assert_eq!(with_blanks(4950, &quiet), 4950 + 354);
        // A blank no host counts takes the score's mean.
        let mean = with_blanks(4000, &[None; gc::SCORED_BLANKS]);
        assert_eq!(mean, 4177 + VBLANK_SCORE_MEAN_TENTHS);
    }

    /// Noa's clip, the reward bank, and the `4864` words the retail runner
    /// counts on Vahn's `19440` bytes.
    #[test]
    fn a_banks_transfer_runs_at_the_channels_rate() {
        assert_eq!(hblanks(spu_bank_transfer_cycles(19_648)), 110);
        assert_eq!(hblanks(spu_bank_transfer_cycles(19_344)), 108);
        assert_eq!(
            spu_bank_transfer_cycles(19_440),
            4_864 * SPU_DMA_WORD_CYCLES
        );
    }

    /// Noa's Done band under a slot: three sectors land inside a pass of `306`
    /// hblanks whose first is due `160_000` cycles in, and Mednafen reads
    /// `318` to `326`.
    #[test]
    fn a_slots_sectors_lengthen_the_pass_they_land_in() {
        let period = gc::SIDE_BAND_SECTOR_PERIOD_CYCLES as i64;
        assert_eq!(with_read_sectors(306, 160_000, 33), 306 + 17);
        assert_eq!(with_read_sectors(306, 160_000 - 4 * period, 33), 306 + 17);
        // Not started, and over.
        assert_eq!(with_read_sectors(306, 3 * period + 700_000, 33), 306);
        assert_eq!(with_read_sectors(306, -33 * period, 33), 306);
        // Five sectors carry the pass to its second blank, and the `17.7`
        // hblanks of that handler with them.
        assert_eq!(with_read_sectors(495, 100_000, 33), 540);
    }

    /// Bank 1's Gouraud-textured groups cost the dispatcher its cache lines
    /// and bank 2's do not.
    #[test]
    fn a_group_that_evicts_the_dispatcher_costs_more() {
        let w = GroundedWorld::default();
        let mut u = DerivedUnits {
            objects: 56,
            ..Default::default()
        };
        u.prims.groups = 100;
        let bare = work_terms(&u, &w)[1];
        u.prims.evicting_groups = 10;
        assert_eq!(bare, 56 * 428);
        assert_eq!(work_terms(&u, &w)[1], bare + 1090);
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
