//! A field frame's price on a console's CPU.
//!
//! `field_frame_units` counts a frame on PCSX-Redux's clock: two cycles an
//! instruction and one a data access. The R3000 charges an instruction one
//! cycle, a load its bus wait and an instruction-cache miss its line fill, so
//! no one factor carries a frame from one clock to the other: a loop over
//! cells the camera leaves out runs at half of PCSX-Redux's price, and a
//! routine entered once a frame at a third over it. Whole field frames read
//! `0.71` to `1.09`.
//!
//! Each constant here is one class of work's console cycles over its
//! PCSX-Redux cycles, times a thousand. They are read off retail's own code
//! run on both clocks: `retail-exec field-units` and `actor-ticks`, with and
//! without `--console-clock`, over `171` field states (`frame-cost --funcs`
//! for the routines those two do not split). The console clock is Mednafen's
//! CPU model (`psx_retail_exec::console_clock`); over Mednafen's own frame
//! images it lands within about two hblanks of the CPU word Mednafen stores.
//! No recording of a console confirms it.
//!
//! See `docs/subsystems/engine/derived-frame-cost.md`.

/// The sweep outside its cells (`FUN_801F7088`), a row, and a cell by the
/// test that ends it: in the box with nothing to draw, outside it, and what
/// a record the window drops costs past its box test.
pub const SWEEP_CALL: i64 = 1_312;
pub const SWEEP_ROW: i64 = 594;
pub const SWEEP_BOX_CELL: i64 = 529;
pub const SWEEP_OUTSIDE_CELL: i64 = 452;
pub const SWEEP_DROPPED_CELL: i64 = 1_090;
/// A drawn cell's own path and its dispatcher call.
pub const SWEEP_DRAWN_CELL: i64 = 1_090;
/// A primitive group: the dispatcher's decode and its leaf's set-up. The
/// sweep's groups miss the instruction cache more than a model's.
pub const SWEEP_GROUP: i64 = 1_430;
pub const GROUP: i64 = 1_190;
/// A primitive no leaf path prices, at its kind's pooled mix.
pub const POOLED_PRIM: i64 = 1_000;
/// One through the kingdom overworld's leaf bank.
pub const OVERWORLD_PRIM: i64 = 930;

/// The ground emitter `FUN_801F6D48`: its call, a row, and a cell by path.
pub const GROUND_CALL: i64 = 1_132;
pub const GROUND_ROW: i64 = 441;
pub const GROUND_EMPTY_CELL: i64 = 659;
pub const GROUND_FAR_CELL: i64 = 635;
pub const GROUND_SORTED_CELL: i64 = 625;
pub const GROUND_WALK_CELL: i64 = 602;
/// The overworld's ground emitter `FUN_801F89B8`.
pub const OVERWORLD_GROUND: i64 = 571;

/// The actor draw walk `FUN_8001ADA4`.
pub const PASS_CALL: i64 = 955;
pub const LIST_ENTRY: i64 = 790;
/// A model's entry and set-up, and one of its objects.
pub const MODEL: i64 = 1_125;
pub const MODEL_OBJECT: i64 = 1_110;
/// A dispatcher call `FUN_80043390`, its groups apart.
pub const DISPATCH: i64 = 977;
/// A placed object's static arm, and its mesh record's loop.
pub const PLACED: i64 = 988;
pub const PLACED_MESH: i64 = 1_922;
/// The clip arm's renderer `FUN_8002735C`.
pub const CLIP_ARM: i64 = 778;
/// A sprite part, and a default-arm part with its build `FUN_80028158`.
pub const PART: i64 = 886;
pub const DEFAULT_ARM: i64 = 850;
/// The morph stage `FUN_8001C604`: a vertex copied, and one moved.
pub const MORPH_COPY: i64 = 963;
pub const MORPH_VERTEX: i64 = 674;
/// The morph-weight tick `FUN_8002174C`.
pub const MORPH_WEIGHT: i64 = 774;

/// The fog walk `FUN_8003F348`.
pub const FOG: i64 = 671;

/// The tick handlers: the player's, a script actor's, a move-VM part's, a
/// part that waits, the lights', the camera mover's, the empty pools', a
/// spawned record's context, a dialogue box or HUD panel, the narration
/// crawl.
pub const TICK_PLAYER: i64 = 1_037;
pub const TICK_ACTOR: i64 = 1_020;
pub const TICK_PART: i64 = 1_085;
pub const TICK_WAITING_PART: i64 = 1_330;
pub const TICK_LIGHT: i64 = 910;
pub const TICK_CAMERA_MOVER: i64 = 1_930;
pub const TICK_IDLE_POOLS: i64 = 1_600;
pub const TICK_RECORD: i64 = 1_262;
pub const BOX: i64 = 870;
pub const CRAWL: i64 = 1_088;
/// A texel or palette loop: a cycler's recolour `FUN_80019D50`.
pub const TEXEL_LOOP: i64 = 776;
/// One-off work (a camera re-centre, a score install, a palette fade): no
/// state profiled here runs one, so it keeps PCSX-Redux's price.
pub const EVENT: i64 = 1_000;

/// The frame driver's work outside the passes, in hblanks x 100.
pub const OTHER_X100: i64 = 700;

/// The interrupts a frame's time takes by the vblanks inside it (none, one,
/// two), in hblanks x 100: Mednafen's stored CPU word less the console
/// clock's work on the same frame, over `25` recorded field scenes.
pub const INTERRUPT_X100: [i64; 3] = [450, 2_100, 3_550];
/// A vblank past the second.
pub const VBLANK_X100: i64 = 1_500;
/// Where the frame's time starts in its vsync, past the vblank's handler
/// (the console clock's `17.7` hblanks a blank, as the battle's
/// `console_cost` takes it).
pub const VSYNC_RETURN_OFFSET_X100: i64 = 1_770;

/// How a primitive leaves its leaf, for [`prim_permille`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    /// The winding or the near floor drops it.
    Rejected,
    /// The off-screen test drops it.
    OffScreen,
    Linked,
}

/// A primitive's share by its leaf bank, its kind and its fate. A back face
/// costs a console more, its few instructions behind a `RTPT` the CPU waits
/// on; a linked one less, its packet's stores passing through the write
/// queue.
pub fn prim_permille(cued: bool, kind: u8, fate: Fate) -> i64 {
    use Fate::*;
    match (cued, kind, fate) {
        (_, 8, _) => 963,
        (_, 9, Linked) => 1_120,
        (_, 9, _) => 1_010,
        (_, 10, Linked) => 1_217,
        (_, 10, _) => 1_003,
        (_, 11, Linked) => 806,
        (_, 11, _) => 990,
        (false, 12, Linked) => 889,
        (false, 13, Linked) => 1_113,
        (false, 14, Linked) => 952,
        (false, 15, Linked) => 1_096,
        (false, 16, Linked) => 892,
        (false, 17, Linked) => 1_100,
        (false, 18, Linked) => 917,
        (false, 19, Linked) => 1_085,
        (false, 12, _) => 1_029,
        (false, 13, _) => 1_339,
        (false, 14, _) => 1_167,
        (false, 15, _) => 1_303,
        (false, 16, _) => 1_057,
        (false, 17, _) => 1_365,
        (false, 18, _) => 1_030,
        (false, 19, _) => 1_320,
        (true, 12, Linked) => 855,
        (true, 13, Linked) => 1_040,
        (true, 14, Linked) => 757,
        (true, 15, Linked) => 875,
        (true, 16, Linked) => 712,
        (true, 17, Linked) => 795,
        (true, 18, Linked) => 775,
        (true, 19, Linked) => 1_000,
        (true, 14, OffScreen) => 765,
        (true, 15, OffScreen) => 890,
        (true, 16, OffScreen) => 717,
        (true, 17, OffScreen) => 892,
        (true, 18, OffScreen) => 785,
        (true, 19, OffScreen) => 954,
        (true, 12, _) => 1_035,
        (true, 13, _) => 1_300,
        (true, 14, _) => 1_110,
        (true, 15, _) => 1_330,
        (true, 16, _) => 990,
        (true, 17, _) => 1_300,
        (true, 18, _) => 1_000,
        (true, 19, _) => 1_320,
        _ => 1_000,
    }
}

#[cfg(test)]
mod tests {
    use super::super::field_deco_outcomes::gpu_packet_units;
    use super::super::field_frame_cost::FieldFrameFeatures;
    use super::super::field_frame_units::{
        CostClock, console_frame_work_x100, derived_field_frame_cost, derived_field_frame_cost_x100,
    };
    use crate::world::{CdTiming, World};

    /// A view over an open field: most of the sweep's cells hold nothing.
    fn open_field() -> FieldFrameFeatures {
        FieldFrameFeatures {
            decoration_box_cells: 2_000,
            decoration_loop_cells: 2_400,
            decoration_rows: 48,
            ground_window_cells: 700,
            ground_cells: 400,
            ground_rows: 28,
            irq_by_vblank: true,
            irq_from_return: true,
            ..FieldFrameFeatures::default()
        }
    }

    #[test]
    fn a_console_sweeps_empty_cells_at_half_the_price() {
        let f = open_field();
        let console = FieldFrameFeatures { console: true, ..f };
        let (a, b) = (
            derived_field_frame_cost(&f),
            derived_field_frame_cost(&console),
        );
        assert!(b * 10 < a * 7, "{b} of {a}");
        assert_eq!(console.clock(), CostClock::Console);
        assert_eq!(
            console_frame_work_x100(&f),
            console_frame_work_x100(&console)
        );
    }

    /// The console's figures ride beside PCSX-Redux's and move neither core's
    /// price.
    #[test]
    fn pcsx_reduxs_price_reads_no_console_figure() {
        for recompiler in [false, true] {
            let f = FieldFrameFeatures {
                recompiler,
                ..open_field()
            };
            let noted = FieldFrameFeatures {
                console_path_delta_x10: -500_000,
                gpu_units: 9_000_000,
                ..f
            };
            assert_eq!(
                derived_field_frame_cost_x100(&f),
                derived_field_frame_cost_x100(&noted)
            );
        }
    }

    #[test]
    fn only_a_consoles_timing_prices_on_its_clock() {
        let mut w = World::new();
        assert_eq!(w.toggles.field_cd_timing, CdTiming::PcsxRedux);
        assert_eq!(w.field_cost_clock(), CostClock::Recompiler);
        for timing in [CdTiming::Console, CdTiming::Mednafen] {
            w.toggles.field_cd_timing = timing;
            assert_eq!(w.field_cost_clock(), CostClock::Console);
        }
        w.toggles.field_console_frame_cost = false;
        assert_eq!(w.field_cost_clock(), CostClock::Recompiler);
    }

    #[test]
    fn a_packet_costs_the_longer_of_its_dma_and_its_drawing() {
        let quad = |w: i32| [(10, 20), (10 + w, 20), (10, 20 + w), (10 + w, 20 + w)];
        // Off the display: a flat textured quad's set-up alone.
        let off = quad(8).map(|(x, y)| (x + 400, y));
        let set_up = gpu_packet_units(off, true, 17, [[0; 2]; 4], 0);
        assert_eq!(set_up, 2 + (82 + 180) + (46 + 180));
        // Two units a textured pixel over it, a flat one one.
        let textured = gpu_packet_units(quad(100), true, 17, [[0; 2]; 4], 0) - set_up;
        assert!((19_800..=20_200).contains(&textured), "{textured}");
        let flat = gpu_packet_units(quad(100), true, 13, [[0; 2]; 4], 0);
        assert!((9_900..=10_300).contains(&flat), "{flat}");
        // A flat triangle off the display is all DMA.
        assert_eq!(gpu_packet_units(off, false, 12, [[0; 2]; 4], 0), 2 + 82);
    }
}
