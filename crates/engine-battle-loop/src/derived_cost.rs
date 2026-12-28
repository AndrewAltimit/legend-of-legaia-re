//! A battle frame's CPU work by unit, derived from retail's own code rather
//! than fitted to films: each constant is the PCSX-Redux price (two cycles
//! an instruction, one a data access, the GTE and GPU free) of one unit of
//! retail work, counted in `retail-exec` by resuming library battle states
//! and timing each part of their frames (`psx_retail_exec::battle_cost`).
//! Priced under `WorldToggles::battle_derived_frame_cost` (`derived_cost::frame_hblanks`, off by default); the fitted census line
//! ([`crate::frame_clock::linked_frame_work`]) stays the model the engine
//! prices with. `docs/tooling/retail-frame-cost.md` ("Battle frames by
//! unit") has the method and the residual check, and
//! `docs/subsystems/battle-stage-camera/frame-cost-census.md` ("The census") sets these beside
//! the fitted terms.
//!
//! Every price is in CPU cycles on PCSX-Redux's clock, interrupts out: the
//! runner takes no interrupt, so a frame's measured ring entry also carries
//! [`VBLANK_IRQ_CYCLES`] for each vblank that lands inside its work.
//!
//! REF: FUN_80043390, FUN_80044798, FUN_80048A08, FUN_8004998C, FUN_80049348
//! REF: FUN_800480D8, FUN_8001ADA4, FUN_80028158, FUN_80021DF4, FUN_801D02C0
//! REF: FUN_8004DA00, FUN_801E0080, FUN_8001D140, FUN_8002735C, FUN_8002B28C, FUN_8002519C

/// PCSX-Redux's CPU cycles in one scanline, as a fraction: `33868800 / 60
/// / 263` (`PCSX_CYCLES_PER_HBLANK` in `retail-exec`), the unit the pacer's
/// ring counts in. [`crate::frame_clock::CYCLES_PER_HBLANK`] (`2172`, the
/// video clock's `3413 * 7 / 11`) is `1.2%` longer.
pub const PCSX_CYCLES_PER_HBLANK_NUM: u64 = 33_868_800;
/// See [`PCSX_CYCLES_PER_HBLANK_NUM`].
pub const PCSX_CYCLES_PER_HBLANK_DEN: u64 = 60 * 263;

/// `cycles` in hblanks on PCSX-Redux's clock, rounded.
pub const fn hblanks(cycles: u64) -> u64 {
    (cycles * PCSX_CYCLES_PER_HBLANK_DEN + PCSX_CYCLES_PER_HBLANK_NUM / 2)
        / PCSX_CYCLES_PER_HBLANK_NUM
}

/// How a primitive leaves the dispatcher's leaf.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PrimFate {
    /// A packet written and linked into the ordering table.
    Linked,
    /// Through the winding and near tests, dropped by the off-screen reject
    /// `FUN_80044798` (every corner past one screen edge).
    OffScreen,
    /// Dropped by the winding test or under the near floor, before the
    /// off-screen test.
    Culled,
}

/// One leaf of the per-primitive dispatcher `FUN_80043390`'s table: what a
/// primitive costs in its loop, from the loop head to the `bgtz t3` back
/// edge, by how it leaves (`0` where no library state reached that path).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeafCost {
    pub entry: u32,
    /// Primitive kind (`flags >> 1`): even a triangle, odd a quad.
    pub kind: u8,
    /// The alpha bank the leaf serves (`0` opaque, `1..=3` depth-cued).
    pub bank: u8,
    pub linked: u32,
    pub off_screen: u32,
    pub culled: u32,
}

const fn leaf(
    entry: u32,
    kind: u8,
    bank: u8,
    linked: u32,
    off_screen: u32,
    culled: u32,
) -> LeafCost {
    LeafCost {
        entry,
        kind,
        bank,
        linked,
        off_screen,
        culled,
    }
}

/// The leaves the library's battle frames reach, mean cycles a primitive.
/// Each path is nearly fixed: a linked primitive's cost spreads over a few
/// cycles (a far corner's depth-cue arm), a culled one's over the winding
/// reject (cheap) and the near reject (up to twice that). A row is its
/// leaf's own mix of paths, so two rows do not compare two leaves' price of
/// one primitive: [`crate::grounded_cost::LEAF_PATHS`] does. Measured over
/// `36` battle states, `8` frames each, about `800000` primitives.
pub const LEAF_COSTS: &[LeafCost] = &[
    leaf(0x8004_48B0, 12, 1, 152, 0, 112),
    leaf(0x8004_4A3C, 13, 1, 169, 0, 93),
    leaf(0x8004_4FDC, 14, 1, 260, 226, 130),
    leaf(0x8004_5194, 15, 1, 301, 260, 92),
    leaf(0x8004_4C14, 16, 1, 263, 243, 80),
    leaf(0x8004_4DC8, 17, 1, 292, 221, 92),
    leaf(0x8004_53BC, 18, 1, 275, 254, 92),
    leaf(0x8004_57C4, 18, 2, 269, 251, 68),
    leaf(0x8004_5584, 19, 1, 236, 206, 92),
    leaf(0x8004_5988, 19, 2, 208, 0, 92),
];

/// The leaf at `entry`, if the table has it.
pub fn leaf_cost(entry: u32) -> Option<&'static LeafCost> {
    LEAF_COSTS.iter().find(|l| l.entry == entry)
}

/// A dispatcher call (one object): its register save, colour and depth-cue
/// set-up and its exit, over its groups.
pub const DISPATCH_CALL_CYCLES: u32 = 252;
/// A primitive group: the dispatcher's group head (`0x80043580..0x80043614`)
/// and the leaf's set-up and first loads, over its primitives.
pub const DISPATCH_GROUP_CYCLES: u32 = 226;

/// A body's object draw `FUN_80048A08`, its own work outside the dispatcher:
/// a fixed part a draw and the per-object matrix set-up
/// (`FUN_800461A4` / `FUN_8004629C` / `FUN_8004638C` and the GTE loads).
pub const BODY_DRAW_CYCLES: u32 = 1412;
/// See [`BODY_DRAW_CYCLES`].
pub const BODY_OBJECT_CYCLES: u32 = 679;
/// The same draw re-run by the ghost walk `FUN_80049348` for an after-image,
/// a drawn object of the ghost (its own work, outside the dispatcher).
pub const GHOST_OBJECT_CYCLES: u32 = 1159;
/// The body's keyframe decode `FUN_8004998C`, once a draw (ghosts included);
/// it spreads `2400..11300` with the playing stream's parts.
pub const KEYFRAME_DECODE_CYCLES: u32 = 6241;
/// The per-actor draw tick `FUN_800480D8`'s own work, a call.
pub const DRAW_TICK_CYCLES: u32 = 1703;
/// The ghost walk `FUN_80049348` with no ghost to draw, a call.
pub const GHOST_WALK_CYCLES: u32 = 304;
/// The actor render's list walk `FUN_8001ADA4`, its own work a call (five a
/// frame, one a list: each actor's view cull and set-up); a frame's mean
/// spreads with what the lists hold.
pub const ACTOR_DRAW_CYCLES: u32 = 2254;

/// A kind-4 node's procedural mesh build `FUN_80028158`: fixed, and a
/// segment of a shape-`0` ring (`count & 0xFF`). A shape-`3` build (thirty-two
/// segments in every frame read) costs [`MESH_BUILD_SHAPE3_CYCLES`]. The census
/// counts what such a node links and nothing of its build.
pub const MESH_BUILD_CYCLES: u32 = 6386;
/// See [`MESH_BUILD_CYCLES`].
pub const MESH_BUILD_SEGMENT_CYCLES: u32 = 59;
/// See [`MESH_BUILD_CYCLES`].
pub const MESH_BUILD_SHAPE3_CYCLES: u32 = 46_577;

/// The render dispatcher's `0x4000` sprite arm `FUN_8002A5A4` (`jal` at
/// `0x8001B0E8`), one textured quad's build, in place of the ring builder a
/// draw-kind-`4` node without the bit runs. `retail-exec battle-cost --mode
/// reached` on a Dragon Fangs state from mid-strike (`0x1E`, twelve sprite
/// nodes live) reads `12` calls in `5664` cycles; priced at
/// [`MESH_BUILD_CYCLES`] they ran some `33` hblanks over the frame.
pub const SPRITE_ARM_CYCLES: u32 = 472;
/// A live move-VM part's node tick `FUN_80021DF4`, mean. It runs the part's
/// bytecode, so a frame's mean spreads `650..28000` with the op mix.
pub const PART_TICK_CYCLES: u32 = 1578;

/// The ground grid `FUN_801D02C0`: its walk of every cell (the culls) is
/// fixed, each visible cell's four `POLY_GT4` on top. About `90` hblanks on
/// every stage read, `113..124` visible cells.
pub const GRID_FIXED_CYCLES: u32 = 145_452;
/// See [`GRID_FIXED_CYCLES`].
pub const GRID_CELL_CYCLES: u32 = 389;
/// The battle template's tick `FUN_8004DA00` (the HUD's packets and the
/// per-frame sweeps), a packet it links. A body's ground shadow is not here:
/// it is a shape-`0` mesh build of `24` segments inside the body draw
/// ([`MESH_BUILD_CYCLES`]) and its packets through the dispatcher.
pub const TEMPLATE_TICK_PACKET_CYCLES: u32 = 266;
/// What the template tick costs a frame on the library's states (mean; it
/// links `20..211` packets), for a model that does not count its packets.
pub const TEMPLATE_TICK_CYCLES: u32 = 23_750;

/// The effect walker `FUN_801E0080` timed visit by visit inside its frames:
/// a call, a sweep of the first pass (all `32` master and `128` child slots),
/// a live child's step (its countdown, or one frame advance: `143` and
/// `164`), each advance of a retired child's overrun past its batch, and a
/// live child's second-pass draw (its `POLY_FT4` built, projected and
/// linked). The interpreter fit over random walks
/// ([`crate::frame_clock::EFFECT_WALK_SWEEP_CYCLES`] and the rest) reads the
/// same branches within `5%`.
pub const WALKER_CALL_CYCLES: u32 = 2820;
/// See [`WALKER_CALL_CYCLES`].
pub const WALKER_SWEEP_CYCLES: u32 = 4446;
/// See [`WALKER_CALL_CYCLES`].
pub const CHILD_STEP_CYCLES: u32 = 150;
/// See [`WALKER_CALL_CYCLES`].
pub const CHILD_OVERRUN_ADVANCE_CYCLES: u32 = 150;
/// See [`WALKER_CALL_CYCLES`].
pub const CHILD_DRAW_CYCLES: u32 = 665;

/// The frame's work outside every unit above (the frame driver, the actor
/// tick pass, the battle VMs, the HUD and the pacer up to its mark): fixed,
/// and a body draw. Spread `12` hblanks rms over the library's frames.
pub const FRAME_BASE_CYCLES: u32 = 39_760;
/// See [`FRAME_BASE_CYCLES`].
pub const FRAME_BASE_BODY_CYCLES: u32 = 4394;

/// What PCSX-Redux's vblank interrupt (the kernel's dispatch, libetc's
/// callbacks and the pad exchange) adds to the frame whose work it lands in:
/// `11.6` hblanks, measured on the field states' profiles
/// (`docs/tooling/retail-frame-cost.md`, "What the interrupts cost").
pub const VBLANK_IRQ_CYCLES: u32 = 24_900;

/// The interrupt time a battle frame takes besides one [`VBLANK_IRQ_CYCLES`]
/// a vblank its window crosses: `10.3` hblanks. The ring entry PCSX-Redux
/// records for a frame runs over the interpreter's interrupt-free run of the
/// same frame by `18..22` hblanks on frames under two vblanks and `33..35`
/// on frames across two (the library's film states, `894` frames over `114`
/// films, and `220` frames resumed from inside six films), a step at each
/// vblank and none with the frame's length between them, so a
/// per-vblank term alone read `10` hblanks under on every frame. With this
/// term the interpreter's own work plus the interrupts lands on the
/// recording at rms `4.6` hblanks.
pub const FRAME_IRQ_CYCLES: u32 = 22_100;

/// The `"ME"` keyframe reader `FUN_8002B28C` (an art's commit pass) on
/// PCSX-Redux: `2.27` cycles an instruction with its data accesses, as
/// [`crate::frame_clock::me_decode_work`] charges it there.
pub const ME_DECODE_CYCLES_PER_PART_FRAME: u32 = 1162;

/// The floor-clipped walk (`FUN_8002735C` through `FUN_8001C204`) of a
/// sinking body's object, a primitive: `445` once most of the body is under
/// the floor, `740` as the sink opens, against `273` the same body's
/// primitive costs through the dispatcher.
pub const FLOOR_CLIP_PRIM_CYCLES: (u32, u32) = (445, 740);

/// The floor-clipped walk of a sinking body by what its corners do against
/// the floor: an object costs the clip matrix `FUN_8001C204` (`1610`
/// cycles) and the TMD renderer's set-up (`2161`), every primitive the
/// renderer's transform and slab test (`436`), a primitive with every
/// corner kept its draw on top (`251`) and one the slab cuts the ring clip
/// `FUN_80027F00` (`556`). Read off the retail interpreter
/// (`retail-exec battle-cost --mode bodies` and `--mode parts`) over states
/// inside three films' sinks - Killer Bee (`17` objects, `293` primitives),
/// Theeder (`8`, `232`) and Slash Kick's target (`11`, `384`), `47` frames
/// from the sink's first pass to the body wholly under the floor - against
/// the engine census's corner fates on the paired pass: rms `6.6k` cycles
/// (`3` hblanks) a frame. A body wholly under the floor still costs its
/// transforms: the Bee's walk reads `164k` cycles there against `250k` on
/// the sink's first pass. [`FLOOR_CLIP_PRIM_CYCLES`] is the same walk's
/// mean per primitive at either end.
pub const FLOOR_WALK_OBJECT_CYCLES: u32 = 1610 + 2161;
/// See [`FLOOR_WALK_OBJECT_CYCLES`].
pub const FLOOR_WALK_PRIM_CYCLES: u32 = 436;
/// See [`FLOOR_WALK_OBJECT_CYCLES`].
pub const FLOOR_WALK_KEPT_CYCLES: u32 = 251;
/// See [`FLOOR_WALK_OBJECT_CYCLES`].
pub const FLOOR_WALK_CUT_CYCLES: u32 = 556;

/// An object of the table renderer's walk, in cycles off the retail
/// interpreter's call spans (`retail-exec battle-cost --mode spans`): the clip
/// matrix `FUN_8001C204`, `FUN_8002735C` outside its primitives, and each
/// primitive group.
///
/// REF: FUN_8001C204, FUN_8002735C
pub const TABLE_OBJECT_CYCLES: (u32, u32, u32) = (1610, 129, 149);

/// A primitive the table renderer's winding test drops
/// (`bltz v0,0x80027be8` at `0x8002792C`), ahead of its transform.
pub const TABLE_CULLED_CYCLES: u32 = 76;

/// A primitive that passes the winding test (the first three corners' `NCLIP`
/// alone, a quad's too): its loop, transform and depth cue, the clip
/// `FUN_80027F00` by the corners it keeps and the edges that cross a bound,
/// and the fan `FUN_80027C6C` emits of what is left. `cued` is a packet with a
/// colour a corner and a texture, whose corners are each cued on their own;
/// `kept` flags the corners inside the slab, in the packet's order. Exact on
/// the interpreter's spans over ten summon states.
///
/// REF: FUN_8002735C, FUN_80027F00, FUN_80027C6C, FUN_80029724
pub fn table_prim_cycles(quad: bool, cued: bool, kept: [bool; 4]) -> u32 {
    let k = if quad { 4 } else { 3 };
    // The packet's corners run in a Z; the clip walks the ring.
    let ring: [bool; 4] = if quad {
        [kept[0], kept[1], kept[3], kept[2]]
    } else {
        [kept[0], kept[1], kept[2], kept[0]]
    };
    let inside = ring[..k].iter().filter(|&&x| x).count() as u32;
    let crossings = (0..k).filter(|&i| ring[i] != ring[(i + 1) % k]).count() as u32;
    let out = inside + crossings;
    let load = match (quad, cued) {
        (false, false) => 117 + 408,
        (false, true) => 117 + 436,
        (true, false) => 134 + 485,
        (true, true) => 134 + 536,
    };
    let clip = if quad { 349 } else { 287 } + 20 * inside + 165 * crossings;
    let emit = if out < 3 {
        0
    } else {
        30 + 6
            + if cued {
                270 + 234 * (out - 3)
            } else {
                246 + 210 * (out - 3)
            }
    };
    load + clip + emit
}

/// What a fan triangle of [`table_prim_cycles`] saves where its depth keeps
/// it out of the ordering table: `FUN_80027C6C` runs `AVSZ3` over the
/// triangle and leaves ahead of the packet's link with `OTZ` at or under the
/// near floor or at `0x4000` and up (`0x80027E50`, `0x80027E58`). On the
/// interpreter a cued fan's spans read `270` and `191` for a triangle, `504`,
/// `425` and `346` for a quad.
///
/// REF: FUN_80027C6C
pub const TABLE_FAN_UNLINKED_CYCLES: u32 = 79;

/// An object of the shatter renderer in a fight, outside its primitives: the
/// prologue, each primitive group, and the scale a shrinking word takes there.
///
/// REF: FUN_80029888
pub const SHATTER_OBJECT_CYCLES: (u32, u32, u32) = (597, 154, 170);

/// What decides one shard's path through `FUN_80029DD8`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shard {
    /// Past the sweep front; `None` under a word with no sweep flag.
    pub past: Option<bool>,
    /// Inside the depth window, so its packet links.
    pub linked: bool,
}

/// A primitive of the shatter renderer: its corner loop and depth cue, the
/// call, and its shards (a quad's two). A sweep measures each shard against
/// its front and builds its own matrix, one past it turned and shrunk. Exact
/// on the interpreter's spans over forty summon states, whose words are the
/// default and the shrinking sweep; a word that neither spins nor pushes
/// takes the default's price.
///
/// REF: FUN_80029888, FUN_80029DD8
pub fn shatter_prim_cycles(cued: bool, shards: &[Shard]) -> u32 {
    let own = match (shards.len() > 1, cued) {
        (false, false) => 279,
        (false, true) => 346,
        (true, false) => 337,
        (true, true) => 430,
    };
    own + 123
        + shards
            .iter()
            .map(|s| {
                let path = match s.past {
                    None => 663,
                    Some(false) => 1011,
                    Some(true) => 1011 + 240,
                };
                path + if s.linked { 82 } else { 0 } + if cued { 28 } else { 0 }
            })
            .sum::<u32>()
}

/// The cycles of [`DerivedUnits`]'s floor-clipped walk: by path
/// ([`table_prim_cycles`]) where the census counted it, else by the means of
/// [`FLOOR_WALK_OBJECT_CYCLES`].
pub const fn floor_walk_cycles(u: &DerivedUnits) -> u64 {
    if u.table_walk_cycles > 0 {
        return u.table_walk_cycles as u64;
    }
    u.floor_clip_objects as u64 * FLOOR_WALK_OBJECT_CYCLES as u64
        + u.floor_clip_prims as u64 * FLOOR_WALK_PRIM_CYCLES as u64
        + u.floor_clip_kept as u64 * FLOOR_WALK_KEPT_CYCLES as u64
        + u.floor_clip_cut as u64 * FLOOR_WALK_CUT_CYCLES as u64
}

/// The shatter renderer on the retail interpreter, in cycles: an object
/// (`FUN_80029888` outside its vertex loop: the spin matrix, the translation
/// and the group walk), a vertex its offset loop moves, and `FUN_80029DD8` a
/// triangle and a quad (two shards), whether the shards link or not. Read on
/// a field state (Songi's tree body, `325200` cycles); Gimard breaking up at
/// the end of his summon (`11` objects, `182` triangles, `87` quads) reads
/// `388051` in battle, `298307` of it in `FUN_80029DD8`.
///
/// The field's model reads this split. A battle's bodies and effects are
/// priced on [`BATTLE_SHATTER_CYCLES`].
pub const SHATTER_CYCLES: [u32; 4] = [4774, 50, 855, 1625];

/// The shatter renderer in a fight, in cycles: an object, a triangle and a
/// quad, `FUN_80029DD8` and the loop over the primitive's own corners ahead of
/// it (`0x80029B24..0x80029D64`) both in. That loop runs once a corner of each
/// primitive, so no term counts the mesh's vertices. Off the retail
/// interpreter on Water Crystals' shell (`8` objects of `736` quads in all,
/// `1551184` cycles; `4` of `512`, `1068336`) and Gimard breaking up (`11`,
/// `182` triangles, `87` quads, `388051`). Gola Gola breaking up with its two
/// ghosts (`27` objects, `824` and `352`, `1658831`) and Songi's tree body
/// (`10`, `100` and `97`, `325200`), left out of it, come within a hundredth.
///
/// REF: FUN_80029888, FUN_80029DD8
pub const BATTLE_SHATTER_CYCLES: [u32; 3] = [1100, 1095, 2085];

/// The cycles of [`DerivedUnits`]'s shattering bodies
/// ([`DerivedUnits::shatter_objects`]) through the shatter renderer
/// `FUN_80029888` / `FUN_80029DD8`: by path ([`shatter_prim_cycles`]) where the
/// census counted it, else [`BATTLE_SHATTER_CYCLES`].
pub const fn shatter_walk_cycles(u: &DerivedUnits) -> u64 {
    if u.shatter_path_cycles > 0 {
        return u.shatter_path_cycles as u64;
    }
    u.shatter_objects as u64 * BATTLE_SHATTER_CYCLES[0] as u64
        + u.shatter_tris as u64 * BATTLE_SHATTER_CYCLES[1] as u64
        + u.shatter_quads as u64 * BATTLE_SHATTER_CYCLES[2] as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hblanks_round_on_pcsx_redux_clock() {
        assert_eq!(hblanks(0), 0);
        assert_eq!(hblanks(2146), 1);
        assert_eq!(hblanks(u64::from(GRID_FIXED_CYCLES)), 68);
        assert_eq!(hblanks(u64::from(VBLANK_IRQ_CYCLES)), 12);
    }

    /// The renderer whole on the retail interpreter, over the five
    /// shattering bodies and effects [`BATTLE_SHATTER_CYCLES`] names.
    #[test]
    fn a_shattering_body_follows_the_runner() {
        let units = |objects, tris, quads| DerivedUnits {
            shatter_objects: objects,
            shatter_tris: tris,
            shatter_quads: quads,
            ..Default::default()
        };
        for (u, retail) in [
            (units(8, 0, 736), 1_551_184),
            (units(4, 0, 512), 1_068_336),
            (units(11, 182, 87), 388_051),
            (units(27, 824, 352), 1_658_831),
            (units(10, 100, 97), 325_200),
        ] {
            let got = shatter_walk_cycles(&u) as i64;
            assert!((got - retail).abs() * 80 < retail, "{got} {retail}");
        }
        let prims = units(11, 182, 87);
        assert_eq!(shatter_walk_cycles(&DerivedUnits::default()), 0);
        // The frame's units and the grounded table both carry it.
        let base = units_cycles(&DerivedUnits::default());
        assert_eq!(units_cycles(&prims) - base, shatter_walk_cycles(&prims));
    }

    /// The two walks by path against the interpreter's own calls: Gimard
    /// breaking up (`388051`), one built node of `48` quads (`101532`), and
    /// the table renderer's calls on Rogue's body.
    #[test]
    fn a_walk_by_path_follows_the_runner() {
        let on = Shard {
            past: None,
            linked: true,
        };
        let object = |groups: u32| SHATTER_OBJECT_CYCLES.0 + SHATTER_OBJECT_CYCLES.1 * groups;
        let gimard = (0..11).map(|i| object(1 + u32::from(i < 9))).sum::<u32>()
            + 182 * shatter_prim_cycles(false, &[on])
            + 87 * shatter_prim_cycles(false, &[on, on]);
        assert_eq!(gimard, 388_051);
        let node = object(1) + 48 * shatter_prim_cycles(true, &[on, on]);
        assert!(node.abs_diff(101_532) <= 40, "{node}");
        // A shard past the front, one short of it, and one off the window.
        let sweep = |past, linked| {
            shatter_prim_cycles(
                false,
                &[Shard {
                    past: Some(past),
                    linked,
                }],
            ) - 279
        };
        assert_eq!(
            [sweep(true, true), sweep(false, true), sweep(true, false)],
            [1456, 1216, 1374]
        );
        // Every corner kept, none, and a corner either side of the bound.
        let t = |quad, kept| table_prim_cycles(quad, false, kept);
        assert_eq!(t(false, [false; 4]), 117 + 408 + 287);
        assert_eq!(t(true, [false; 4]), 134 + 485 + 349);
        assert_eq!(t(false, [true; 4]), 117 + 408 + 377 + 6 + 246);
        assert_eq!(t(true, [true; 4]), 134 + 485 + 459 + 6 + 456);
        assert_eq!(
            t(false, [true, false, false, false]),
            117 + 408 + 667 + 6 + 246
        );
        assert_eq!(
            t(true, [true, true, true, false]),
            134 + 485 + 769 + 6 + 666
        );
        assert_eq!(
            table_prim_cycles(true, true, [true; 4]),
            134 + 536 + 459 + 6 + 504
        );
    }

    #[test]
    fn interrupts_land_once_a_vblank() {
        let frame = u64::from(FRAME_IRQ_CYCLES);
        let vblank = u64::from(VBLANK_IRQ_CYCLES);
        assert_eq!(with_vblank_irqs(1000), 1000 + frame);
        let one = VBLANK_CYCLES + 10;
        assert_eq!(with_vblank_irqs(one), one + frame + vblank);
        // Done short of the vblank with the frame's own interrupts in: no
        // vblank's lands inside it.
        let near = VBLANK_CYCLES - frame - 100;
        assert_eq!(with_vblank_irqs(near), near + frame);
        // The frame's own interrupts carry it past the vblank.
        let carried = VBLANK_CYCLES - frame + 100;
        assert_eq!(with_vblank_irqs(carried), carried + frame + vblank);
        // Past two vblanks once the first interrupt is in.
        let two = 2 * VBLANK_CYCLES - frame - 10_000;
        assert_eq!(with_vblank_irqs(two), two + frame + 2 * vblank);
    }

    /// A near-floor reject runs the leaf past the winding test.
    /// Each kind takes its own row of the leaf table, and bank 2 swaps only
    /// kinds 18 and 19.
    #[test]
    fn a_primitive_kind_picks_its_leaf_row() {
        for kind in 12..=19u8 {
            for bank2 in [false, true] {
                let row = leaf_row(kind, bank2).unwrap();
                assert_eq!(LEAF_COSTS[row].kind, kind);
                let bank = if bank2 && kind >= 18 { 2 } else { 1 };
                assert_eq!(LEAF_COSTS[row].bank, bank, "kind {kind} bank2 {bank2}");
            }
        }
        assert_eq!(leaf_row(11, false), None);
        assert_eq!(leaf_row(20, true), None);
    }

    #[test]
    fn a_near_reject_costs_its_longer_path() {
        let winding = PrimTally {
            tris_culled: 10,
            quads_culled: 10,
            ..Default::default()
        };
        let near = PrimTally {
            near_culled: 6,
            near_tris: 4,
            ..winding
        };
        assert_eq!(winding.cycles(), 10 * 68 + 10 * 92);
        assert_eq!(near.cycles(), 6 * 68 + 4 * 149 + 8 * 92 + 2 * 124);
    }

    /// The runner's keyframe decodes, call for call (`retail-exec
    /// frame-cost --funcs 8004998C --calls`): an unpack within `40` cycles
    /// of its line, a tween's mean within `5%` of its own.
    #[test]
    fn a_keyframe_decode_follows_the_runner() {
        for (objects, cycles) in [(8, 1886), (11, 2449), (14, 2989), (15, 3182), (16, 3384)] {
            let got = keyframe_decode_cycles(objects, 0x40) as i64;
            assert!(
                (got - cycles).abs() <= 40,
                "unpack {objects}: {got} vs {cycles}"
            );
        }
        for (objects, cycles) in [(8, 4763), (15, 9074), (16, 9203)] {
            let got = keyframe_decode_cycles(objects, 0x44) as i64;
            assert!(
                (got - cycles).abs() * 20 <= cycles,
                "tween {objects}: {got} vs {cycles}"
            );
        }
    }

    /// Tri-Somersault's sixteen-step sweeps on the runner: `174481` cycles
    /// with every other cursor on a keyframe and `226873` with none, their
    /// seventeen band calls in.
    #[test]
    fn a_trail_sweep_follows_the_runner() {
        let walk = |cursor: i16| -> Vec<i16> { (0..16).map(|k| cursor - 8 * k).collect() };
        let bands = 17 * TRAIL_BAND_CYCLES;
        for (cursor, cycles) in [(168, 174_481i64), (180, 226_873)] {
            let got = i64::from(trail_sweep_cycles(15, &walk(cursor)) + bands);
            assert!(
                (got - cycles).abs() * 100 <= cycles * 7,
                "cursor {cursor}: {got} vs {cycles}"
            );
        }
        assert_eq!(trail_sweep_cycles(15, &[]), 0);
    }

    #[test]
    fn an_empty_frame_costs_its_base() {
        let u = DerivedUnits::default();
        let w = crate::frame_clock::EffectWalkCounts::default();
        let h = frame_hblanks(&u, 0, &w, 0);
        // The base, the list walks, the template tick, an idle walk and
        // the frame's interrupts.
        assert!((40..55).contains(&h), "{h}");
    }

    /// A sprite-arm node (`+0x9E & 0x4000`) costs `FUN_8002A5A4`'s quad,
    /// not the ring builder's fixed part and segment.
    #[test]
    fn a_sprite_arm_node_costs_its_own_quad() {
        let base = units_cycles(&DerivedUnits::default());
        let sprite = DerivedUnits {
            sprite_builds: 12,
            ..Default::default()
        };
        assert_eq!(units_cycles(&sprite) - base, 12 * 472);
        let ring = DerivedUnits {
            builds: 12,
            build_segments: 12,
            ..Default::default()
        };
        assert_eq!(units_cycles(&ring) - base, 12 * (6386 + 59));
    }

    #[test]
    fn every_leaf_is_a_cued_kind_with_a_linked_price() {
        for l in LEAF_COSTS {
            assert!((12..=19).contains(&l.kind), "{:08X}", l.entry);
            assert!(l.linked > l.culled, "{:08X}", l.entry);
        }
        assert!(leaf_cost(0x8004_57C4).is_some());
        assert!(leaf_cost(0x8004_409C).is_none());
    }
}

/// The dispatcher's primitives by topology, each class's mean over the leaves
/// the library's battle frames reach, weighted by how often each leaf ran:
/// for a count that knows a primitive's topology and fate but not its leaf
/// (the engine's census).
pub const TRI_LINKED_CYCLES: u32 = 270;
/// See [`TRI_LINKED_CYCLES`].
pub const TRI_OFF_SCREEN_CYCLES: u32 = 254;
/// A triangle the winding test drops (`68` on every triangle leaf).
pub const TRI_CULLED_CYCLES: u32 = 68;
/// A triangle the near floor drops: it runs the leaf's `AVSZ3` and the
/// floor's compare past the winding test, `127..152` cycles by leaf
/// (`140` kind `16`, `152` kind `18`), against [`TRI_CULLED_CYCLES`] for
/// the winding reject. Their weighted mean over the film states' frames;
/// one culled triangle in six was a near reject there, so the two-path
/// mean the table once held (`78`) under-priced a close shot's stage.
pub const TRI_NEAR_CULLED_CYCLES: u32 = 149;
/// See [`TRI_LINKED_CYCLES`].
pub const QUAD_LINKED_CYCLES: u32 = 230;
/// See [`TRI_LINKED_CYCLES`].
pub const QUAD_OFF_SCREEN_CYCLES: u32 = 211;
/// A quad the winding test drops (`92` on every quad leaf).
pub const QUAD_CULLED_CYCLES: u32 = 92;
/// A quad the near floor drops (`120..144` by leaf; rare).
pub const QUAD_NEAR_CULLED_CYCLES: u32 = 124;
/// A drawn object's primitive groups, in hundredths: the measured ratio of
/// dispatcher groups to dispatcher calls (`13900` to `7246`), for a count
/// that knows objects but not their groups.
pub const GROUPS_PER_OBJECT_CENTI: u32 = 192;
/// The actor render's five list walks (`FUN_8001D140` / `FUN_8001ADA4`) a
/// frame, their own work at [`ACTOR_DRAW_CYCLES`] each. The walks' own cost
/// spreads `3300..37800` cycles a frame and follows no count the census
/// keeps (not the live parts: on one strike fourteen live parts read `1.9`
/// hblanks a frame and three read `15`), so the mean stands in.
pub const ACTOR_LISTS: u32 = 5;
/// The segments of a body's ground-shadow disc (`FUN_80028158` mode `1`).
pub const SHADOW_SEGMENTS: u32 = 24;
/// The walker's per-branch prices this table does not time in-frame (a
/// master visit, a spawn record), the random-walk fit's
/// ([`crate::frame_clock::EFFECT_WALK_MASTER_CYCLES`],
/// [`crate::frame_clock::EFFECT_WALK_SPAWN_CYCLES`]).
pub const WALKER_MASTER_CYCLES: u32 = crate::frame_clock::EFFECT_WALK_MASTER_CYCLES;
/// See [`WALKER_MASTER_CYCLES`].
pub const WALKER_SPAWN_CYCLES: u32 = crate::frame_clock::EFFECT_WALK_SPAWN_CYCLES;
/// A PCSX-Redux vblank in cycles (`263` hblanks).
pub const VBLANK_CYCLES: u64 = 263 * PCSX_CYCLES_PER_HBLANK_NUM / PCSX_CYCLES_PER_HBLANK_DEN;

/// Dispatcher primitives by topology and fate.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PrimTally {
    pub tris_linked: u32,
    pub tris_off_screen: u32,
    pub tris_culled: u32,
    pub quads_linked: u32,
    pub quads_off_screen: u32,
    pub quads_culled: u32,
    /// Of the culled, those the near floor (or a corner behind the eye)
    /// dropped rather than the winding test.
    pub near_culled: u32,
    /// Of [`Self::near_culled`], the triangles; the rest are quads. Each is
    /// priced on the near path ([`TRI_NEAR_CULLED_CYCLES`],
    /// [`QUAD_NEAR_CULLED_CYCLES`]).
    pub near_tris: u32,
    /// The same primitives by the leaf that runs them, in [`LEAF_COSTS`]'
    /// order, and by fate (linked, off screen, culled): what a per-leaf price
    /// reads. A kind the table lacks is left out.
    pub leaves: [[u32; 3]; 10],
    /// What handler bank 2 saves on the bank-2 primitives of kinds 18 and 19,
    /// in cycles: each pass at its own path through bank 1's leaf less the
    /// same path through bank 2's ([`crate::grounded_cost::leaf_pass_cycles`];
    /// `6` a kind-18 pass past the winding test, `16` a linked kind-19 quad,
    /// nothing on a winding reject).
    pub bank2_saved_cycles: u32,
    /// Every primitive's loop pass at the path it takes through its leaf,
    /// back edge in, in cycles ([`crate::grounded_cost::leaf_pass_cycles`]):
    /// the grounded table's count, filled on the leaves' own rules.
    pub path_cycles: u32,
    /// The quads the tessellating leaf `0x80045BB4` split and linked, whose
    /// passes are in [`Self::path_cycles`]: a console runs them at about half
    /// ([`crate::console_cost::SPLIT_QUAD_CONSOLE_SAVED`]).
    pub split_quads: u32,
    /// The primitive groups the dispatcher walked.
    pub groups: u32,
    /// Those whose leaf evicts the dispatcher from a console's instruction
    /// cache: kinds 18 and 19 on handler bank 1
    /// ([`crate::console_cost::DISPATCH_CONSOLE_CYCLES`]).
    pub evicting_groups: u32,
}

/// The row of [`LEAF_COSTS`] that runs a primitive of `kind` (the group flags
/// `>> 1`): bank 1's leaf, or bank 2's for a ghost's kinds 18 and 19 (its tint
/// word sends the body to handler bank 2). `None` for a kind the table lacks.
pub const fn leaf_row(kind: u8, bank2: bool) -> Option<usize> {
    match kind {
        12..=17 => Some(kind as usize - 12),
        18 => Some(if bank2 { 7 } else { 6 }),
        19 => Some(if bank2 { 9 } else { 8 }),
        _ => None,
    }
}

impl PrimTally {
    pub fn add(&mut self, o: &Self) {
        self.near_culled += o.near_culled;
        self.near_tris += o.near_tris;
        self.path_cycles += o.path_cycles;
        self.split_quads += o.split_quads;
        self.groups += o.groups;
        self.evicting_groups += o.evicting_groups;
        for (a, b) in self.leaves.iter_mut().zip(o.leaves.iter()) {
            for (x, y) in a.iter_mut().zip(b.iter()) {
                *x += y;
            }
        }
        self.bank2_saved_cycles += o.bank2_saved_cycles;
        self.tris_linked += o.tris_linked;
        self.tris_off_screen += o.tris_off_screen;
        self.tris_culled += o.tris_culled;
        self.quads_linked += o.quads_linked;
        self.quads_off_screen += o.quads_off_screen;
        self.quads_culled += o.quads_culled;
    }
    pub fn linked(&self) -> u32 {
        self.tris_linked + self.quads_linked
    }
    pub fn cycles(&self) -> u64 {
        let c = |n: u32, per: u32| u64::from(n) * u64::from(per);
        let near_tris = self.near_tris.min(self.tris_culled);
        let near_quads = self
            .near_culled
            .saturating_sub(self.near_tris)
            .min(self.quads_culled);
        c(self.tris_linked, TRI_LINKED_CYCLES)
            + c(self.tris_off_screen, TRI_OFF_SCREEN_CYCLES)
            + c(self.tris_culled - near_tris, TRI_CULLED_CYCLES)
            + c(near_tris, TRI_NEAR_CULLED_CYCLES)
            + c(self.quads_linked, QUAD_LINKED_CYCLES)
            + c(self.quads_off_screen, QUAD_OFF_SCREEN_CYCLES)
            + c(self.quads_culled - near_quads, QUAD_CULLED_CYCLES)
            + c(near_quads, QUAD_NEAR_CULLED_CYCLES)
    }
}

/// What the engine's census counts of a battle frame for the derived
/// pricing: the dispatcher's primitives by fate, the objects they come in,
/// the bodies and ghosts drawn, the grid, the kind-4 builds, the floor-clipped
/// walk. The effect pool, the move-VM parts and the `"ME"` decodes are the
/// world's own counts and are priced beside it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DerivedUnits {
    pub prims: PrimTally,
    /// Objects through the dispatcher (bodies', ghosts', the stage's, the
    /// effects').
    pub objects: u32,
    pub bodies: u32,
    pub body_objects: u32,
    pub ghosts: u32,
    pub ghost_objects: u32,
    /// The ground grid's visible cells, `None` while it does not draw.
    pub grid_cells: Option<u32>,
    /// The emitter's walk by the branches it took
    /// (`legaia_engine_battle_vm::battle_ground_grid::grid_walk`), in cycles:
    /// the grounded table's price. `0` where only the cells were counted.
    pub grid_walk_cycles: u32,
    /// Kind-4 mesh builds (the shadows' among them) and their segments:
    /// the ring builder `FUN_80028158`'s.
    pub builds: u32,
    pub build_segments: u32,
    /// The ring builder's own cycles over the effect nodes' builds (the
    /// shadows' left out), each on its shape's law
    /// (`legaia_engine_effects::effect_default_arm::ring_build_cycles`).
    pub effect_build_cycles: u32,
    /// Kind-4 nodes the sprite arm `FUN_8002A5A4` builds (`+0x9E & 0x4000`),
    /// one quad each, at [`SPRITE_ARM_CYCLES`].
    pub sprite_builds: u32,
    /// Packets the swept bands link (weapon trails, streaks, ribbons).
    pub trail_packets: u32,
    /// Of [`Self::trail_packets`], the weapon trails' own: two a call of the
    /// band emitter `FUN_800485BC`.
    pub weapon_trail_packets: u32,
    /// The streak ribbon `FUN_801E1D98`'s calls this frame (a cast ring's
    /// points, a homing flight's bolts, Gala's clip-tag ribbon, the move-FX
    /// streak's ribbon arm) and, of [`Self::trail_packets`], the packets they
    /// link; priced by the grounded table ([`crate::grounded_cost`]).
    pub ribbon_calls: u32,
    /// See [`Self::ribbon_calls`].
    pub ribbon_packets: u32,
    /// The weapon-trail sweeps' capture walks in cycles
    /// ([`trail_sweep_cycles`]): every pose the sweep driver `FUN_80048310`
    /// decodes again this frame.
    pub trail_sweep_cycles: u32,
    /// Primitives of floor-clipped bodies, walked by `FUN_8002735C`.
    pub floor_clip_prims: u32,
    /// The floor-clipped bodies' drawn objects, each through
    /// `FUN_8001C204` and the renderer's set-up.
    pub floor_clip_objects: u32,
    /// Of [`Self::floor_clip_prims`], those with every posed corner on the
    /// kept side of the floor, and those the floor cuts.
    pub floor_clip_kept: u32,
    pub floor_clip_cut: u32,
    /// The drawn objects of the bodies whose `+0x7A` is up, their vertices,
    /// triangles and quads: `FUN_80048A08` hands each object to the shatter
    /// renderer (`0x80048EE0..0x80048FC4`), not the dispatcher, so none of
    /// them is in [`Self::prims`] or [`Self::objects`].
    pub shatter_objects: u32,
    /// See [`Self::shatter_objects`].
    pub shatter_verts: u32,
    /// See [`Self::shatter_objects`].
    pub shatter_tris: u32,
    /// See [`Self::shatter_objects`].
    pub shatter_quads: u32,
    /// The table renderer's walk over floor-clipped bodies and raised parts,
    /// primitive by primitive ([`table_prim_cycles`]).
    pub table_walk_cycles: u32,
    /// The shatter renderer's, shard by shard ([`shatter_prim_cycles`]).
    pub shatter_path_cycles: u32,
    /// Of [`Self::shatter_path_cycles`], the objects under a sweep, which a
    /// console runs at its own rate.
    pub shatter_sweep_cycles: u32,
    /// What the grounded table reads beside these
    /// ([`crate::grounded_cost::GroundedCounts`]).
    pub grounded: crate::grounded_cost::GroundedCounts,
}

/// The battle keyframe decode `FUN_8004998C` on a cursor that stands on a
/// keyframe (`cursor & 0xF == 0`, `beq v0,zero,0x8004a284` at `0x80049A1C`):
/// it unpacks one keyframe's nine bytes an object. Fixed, and an object.
/// The retail interpreter reads `97` such calls over the arts and strike
/// film states (objects `4..=17`) on this line within `37` cycles.
pub const KEYFRAME_UNPACK_CYCLES: (u32, u32) = (406, 185);
/// [`KEYFRAME_UNPACK_CYCLES`] for a cursor between two keyframes: both are
/// unpacked and every channel is interpolated by the cursor's low nibble.
/// `166` calls on the same states read this line at rms `445` cycles, the
/// spread the channels' sign tests.
pub const KEYFRAME_TWEEN_CYCLES: (u32, u32) = (310, 564);

/// One call of the battle keyframe decode `FUN_8004998C` for a stream of
/// `objects` at `cursor` (12.4): [`KEYFRAME_UNPACK_CYCLES`] on a keyframe,
/// [`KEYFRAME_TWEEN_CYCLES`] between two.
pub const fn keyframe_decode_cycles(objects: u32, cursor: u16) -> u32 {
    let (fixed, each) = if cursor & 0xF == 0 {
        KEYFRAME_UNPACK_CYCLES
    } else {
        KEYFRAME_TWEEN_CYCLES
    };
    fixed + each * objects
}

/// What the weapon-trail sweep driver `FUN_80048310` spends a captured step
/// outside the decode it calls: the three control points copied out of the
/// pose pool and the cursor's rewind (`0x80048374..0x80048408`). The runner's
/// sixteen-step sweep inside Tri-Somersault
/// (`battle_jou_party_vahn_tri_somersault_super_open`, `702` vsyncs in)
/// costs `174481` cycles, `102006` of them its sixteen decodes and `66965`
/// its seventeen band calls.
pub const TRAIL_SWEEP_STEP_CYCLES: u32 = 344;
/// One call of the trail's band emitter `FUN_800485BC`, which links two
/// packets: `3925..3949` cycles on the same frame.
pub const TRAIL_BAND_CYCLES: u32 = 3940;

/// The capture walk of one weapon-trail sweep (`FUN_80048310`,
/// `0x80048348..0x80048408`): the playing clip decoded again at every
/// cursor of the walk (`legaia_render_kernels::battle_trail::sweep_cursors`),
/// each on the path its cursor takes, over a stream of `objects`.
pub fn trail_sweep_cycles(objects: u32, cursors: &[i16]) -> u32 {
    cursors
        .iter()
        .map(|&c| keyframe_decode_cycles(objects, c as u16) + TRAIL_SWEEP_STEP_CYCLES)
        .sum()
}

/// The cycles of what [`DerivedUnits`] counts, the frame's base included
/// (its fixed part, its share a body, the actor-list walks and the template
/// tick), interrupts out.
pub fn units_cycles(u: &DerivedUnits) -> u64 {
    let c = |n: u32, per: u32| u64::from(n) * u64::from(per);
    let groups = u64::from(u.objects) * u64::from(GROUPS_PER_OBJECT_CENTI) / 100;
    let draws = u.bodies + u.ghosts;
    let mut s = u.prims.cycles()
        + groups * u64::from(DISPATCH_GROUP_CYCLES)
        + c(u.objects, DISPATCH_CALL_CYCLES)
        + c(
            u.bodies,
            BODY_DRAW_CYCLES + DRAW_TICK_CYCLES + GHOST_WALK_CYCLES + FRAME_BASE_BODY_CYCLES,
        )
        + c(u.body_objects, BODY_OBJECT_CYCLES)
        + c(u.ghost_objects, GHOST_OBJECT_CYCLES)
        + c(draws, KEYFRAME_DECODE_CYCLES)
        + c(u.builds, MESH_BUILD_CYCLES)
        + c(u.build_segments, MESH_BUILD_SEGMENT_CYCLES)
        + c(u.sprite_builds, SPRITE_ARM_CYCLES)
        + c(u.trail_packets, TRI_LINKED_CYCLES)
        + floor_walk_cycles(u)
        + shatter_walk_cycles(u)
        + u64::from(FRAME_BASE_CYCLES)
        + c(ACTOR_LISTS, ACTOR_DRAW_CYCLES)
        + u64::from(TEMPLATE_TICK_CYCLES);
    if let Some(cells) = u.grid_cells {
        s += u64::from(GRID_FIXED_CYCLES) + c(cells, GRID_CELL_CYCLES);
    }
    s
}

/// The effect walker's branches over a frame, priced in-frame.
pub fn walker_cycles(w: &crate::frame_clock::EffectWalkCounts) -> u64 {
    let c = |n: u32, per: u32| u64::from(n) * u64::from(per);
    u64::from(WALKER_CALL_CYCLES)
        + c(w.live_sweeps.max(1), WALKER_SWEEP_CYCLES)
        + c(w.masters, WALKER_MASTER_CYCLES)
        + c(w.spawns, WALKER_SPAWN_CYCLES)
        + c(w.child_waits + w.advances, CHILD_STEP_CYCLES)
        + c(w.overruns, CHILD_OVERRUN_ADVANCE_CYCLES)
        + c(w.drawn, CHILD_DRAW_CYCLES)
}

/// An art commit's `"ME"` decode of `parts * frames` part-frames.
pub const fn me_decode_cycles(parts: u32, frames: u32) -> u64 {
    parts as u64 * frames as u64 * ME_DECODE_CYCLES_PER_PART_FRAME as u64
}

/// The decode of a stream whose reader runs `steps` instructions
/// (`legaia_actor_formats::me_archive::reader_steps`), at the retail
/// interpreter's cycles over every archive entry.
pub const fn me_decode_steps_cycles(steps: u32) -> u64 {
    steps as u64 * crate::frame_clock::ME_DECODE_CYCLES_PER_STEP_MILLI / 1000
}

/// `work` cycles with the interrupts that land inside them: the frame's own
/// ([`FRAME_IRQ_CYCLES`]), and each vblank the work (interrupts in) reaches
/// past the `VSync` return the window opens on adds [`VBLANK_IRQ_CYCLES`].
pub fn with_vblank_irqs(work: u64) -> u64 {
    let work = work + u64::from(FRAME_IRQ_CYCLES);
    let mut total = work;
    loop {
        let n = total / VBLANK_CYCLES;
        let next = work + n * u64::from(VBLANK_IRQ_CYCLES);
        if next == total {
            return total;
        }
        total = next;
    }
}

/// A frame's derived price by term, in cycles, for a recorder that holds
/// each term against retail's (interrupts apart).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DerivedTerms {
    pub units: u64,
    pub parts: u64,
    pub walker: u64,
    pub extra: u64,
    pub irqs: u64,
}

/// [`frame_hblanks`]'s terms.
pub fn frame_terms(
    units: &DerivedUnits,
    parts: u32,
    walker: &crate::frame_clock::EffectWalkCounts,
    extra_cycles: u64,
) -> DerivedTerms {
    let mut t = DerivedTerms {
        units: units_cycles(units),
        parts: u64::from(parts) * u64::from(PART_TICK_CYCLES),
        walker: walker_cycles(walker),
        extra: extra_cycles,
        irqs: 0,
    };
    let work = t.units + t.parts + t.walker + t.extra;
    t.irqs = with_vblank_irqs(work) - work;
    t
}

/// A battle frame's work in hblanks on PCSX-Redux's clock: the census's
/// units, the move-VM part ticks, the walker's branches, the `"ME"` decodes'
/// cycles and any other cycles the caller holds, with their interrupts.
pub fn frame_hblanks(
    units: &DerivedUnits,
    parts: u32,
    walker: &crate::frame_clock::EffectWalkCounts,
    extra_cycles: u64,
) -> u16 {
    let work = units_cycles(units)
        + u64::from(parts) * u64::from(PART_TICK_CYCLES)
        + walker_cycles(walker)
        + extra_cycles;
    hblanks(with_vblank_irqs(work)).min(u64::from(u16::MAX)) as u16
}
