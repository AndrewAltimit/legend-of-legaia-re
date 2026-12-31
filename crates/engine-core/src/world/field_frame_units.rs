//! What one repetition of each unit of the field frame's render passes
//! costs on PCSX-Redux's clock (two cycles an instruction, one a data
//! access, GTE and GPU free), derived from instruction counts rather than
//! fitted: `psx-retail-exec`'s `field-units` runner resumes a library state,
//! times every loop iteration of the decoration pass `FUN_801F7088`, the
//! ground emitter `FUN_801F6D48`, the actor render pass `FUN_8001D140`, the
//! fog record walk `FUN_8003F3FC`, the prim dispatcher `FUN_80043390` and
//! each prim leaf, and names the path it took. The figures are the pooled
//! means over ten library field states; the units, their classes and the
//! engine count each needs are in `docs/tooling/retail-frame-cost.md`
//! (section "Per-unit costs"), and `crates/retail-exec/tests/field_units.rs`
//! holds them against the runner.
//!
//! [`derived_field_frame_cost`] prices a field frame from these figures,
//! under `WorldToggles::derived_frame_cost` (on by default; down, the fitted
//! `world::field_frame_cost` prices it).

/// `(unit, cycles x 10, repetitions the pool saw)`. Unit names are
/// `pass.loop[class]` (a loop iteration by the marks it passed),
/// `pass.call` (a call's own work outside its loops), `dispatch.draw` /
/// `dispatch.group decode` (the prim dispatcher), `leaf group k<kind> <bank>
/// <tri|quad>` (a leaf's set-up for one prim group) and `prim k<kind> <bank>
/// <tri|quad> <outcome>` (one primitive through a leaf: `rejected` - a back
/// face or a near / off-screen reject the leaf makes without the off-screen
/// test - `rejected+offtest`, `linked`, `linked+offtest`). Banks: `0`
/// opaque, `cued` the depth-cued handler set, `lit` the light-source rows.
pub const FIELD_UNIT_CYCLES_X10: &[(&str, u32, u32)] = &[
    ("actor.actor[-]", 610, 414),
    ("actor.actor[gate1+gate2+kind+model]", 1479, 43),
    ("actor.actor[gate1+gate2+kind+placed]", 12022, 58),
    ("actor.actor[gate1+gate2+kind]", 8986, 19),
    ("actor.actor[gate1]", 500, 55),
    ("actor.call", 1203, 50),
    ("actor.model[-]", 12967, 43),
    ("actor.morph lane[-]", 60, 34),
    ("actor.morph vertex[-]", 610, 2215),
    ("actor.placed mesh[drawn]", 748, 87),
    ("actor.morph stage[-]", 2532, 69),
    ("actor.morph copy[-]", 220, 1939),
    ("decoration.call", 16220, 10),
    ("decoration.cell[-]", 543, 4420),
    ("decoration.cell[drawn+inbox+record]", 5031, 461),
    ("decoration.cell[inbox+record]", 1303, 125),
    ("decoration.cell[inbox]", 990, 14256),
    ("decoration.row[-]", 240, 436),
    ("dispatch.draw", 1995, 891),
    ("dispatch.group decode", 710, 2260),
    ("fog.call", 40, 86),
    ("fog.half-sheet[culled]", 1486, 57),
    ("fog.half-sheet[kept]", 2330, 115),
    ("fog.record[-]", 6350, 18),
    ("fog.record[near1+wind]", 6770, 10),
    ("fog.record[near1]", 6556, 57),
    ("fog.record[wind]", 6710, 1),
    ("ground.call", 1290, 10),
    ("ground.cell[-]", 350, 4052),
    ("ground.cell[near+sorted+walk]", 3143, 3676),
    ("ground.cell[near+walk]", 2820, 2305),
    ("ground.row[-]", 240, 294),
    ("leaf group k11 lit quad", 460, 2),
    ("leaf group k12 0 tri", 400, 184),
    ("leaf group k12 cued tri", 400, 8),
    ("leaf group k13 0 quad", 460, 184),
    ("leaf group k13 cued quad", 460, 13),
    ("leaf group k14 0 tri", 400, 275),
    ("leaf group k14 cued tri", 400, 10),
    ("leaf group k15 0 quad", 460, 289),
    ("leaf group k15 cued quad", 460, 23),
    ("leaf group k16 0 tri", 400, 59),
    ("leaf group k16 cued tri", 400, 58),
    ("leaf group k17 0 quad", 460, 260),
    ("leaf group k17 cued quad", 460, 136),
    ("leaf group k18 0 tri", 400, 122),
    ("leaf group k18 cued tri", 400, 184),
    ("leaf group k19 0 quad", 460, 148),
    ("leaf group k19 cued quad", 460, 303),
    ("leaf group k8 lit tri", 440, 1),
    ("leaf group k9 lit quad", 460, 1),
    ("prim k11 lit quad rejected", 743, 6),
    ("prim k11 lit quad rejected+offtest", 2090, 5),
    ("prim k12 0 tri linked", 1201, 316),
    ("prim k12 0 tri rejected", 734, 279),
    ("prim k12 cued tri linked", 1573, 15),
    ("prim k12 cued tri rejected", 743, 9),
    ("prim k13 0 quad linked", 1423, 140),
    ("prim k13 0 quad rejected", 978, 296),
    ("prim k13 cued quad linked", 1796, 56),
    ("prim k13 cued quad rejected", 975, 44),
    ("prim k14 0 tri linked", 1253, 2444),
    ("prim k14 0 tri rejected", 663, 1302),
    ("prim k14 cued tri linked+offtest", 2642, 124),
    ("prim k14 cued tri rejected", 672, 73),
    ("prim k15 0 quad linked", 1591, 1005),
    ("prim k15 0 quad rejected", 965, 1208),
    ("prim k15 cued quad linked+offtest", 3040, 55),
    ("prim k15 cued quad rejected", 962, 121),
    ("prim k15 cued quad rejected+offtest", 2839, 56),
    ("prim k16 0 tri linked", 1392, 551),
    ("prim k16 0 tri rejected", 727, 284),
    ("prim k16 cued tri linked+offtest", 2686, 107),
    ("prim k16 cued tri rejected", 724, 170),
    ("prim k16 cued tri rejected+offtest", 2390, 420),
    ("prim k17 0 quad linked", 1672, 417),
    ("prim k17 0 quad rejected", 969, 290),
    ("prim k17 cued quad linked+offtest", 3022, 79),
    ("prim k17 cued quad rejected", 966, 647),
    ("prim k17 cued quad rejected+offtest", 2165, 418),
    ("prim k18 0 tri linked", 1513, 1140),
    ("prim k18 0 tri rejected", 722, 968),
    ("prim k18 cued tri linked+offtest", 2812, 548),
    ("prim k18 cued tri rejected", 808, 1270),
    ("prim k18 cued tri rejected+offtest", 2475, 1672),
    ("prim k19 0 quad linked", 1836, 1041),
    ("prim k19 0 quad rejected", 967, 604),
    ("prim k19 cued quad linked", 2499, 27),
    ("prim k19 cued quad linked+offtest", 3306, 755),
    ("prim k19 cued quad rejected", 961, 1930),
    ("prim k19 cued quad rejected+offtest", 2096, 3907),
    ("prim k8 lit tri linked", 1674, 10),
    ("prim k8 lit tri rejected", 730, 10),
    ("prim k9 lit quad linked", 2040, 2),
];

/// The cycles one repetition of `unit` costs, if the table has it.
pub fn unit_cycles(unit: &str) -> Option<f64> {
    if let Some(classes) = unit
        .strip_prefix("actor.object[")
        .and_then(|c| c.strip_suffix(']'))
    {
        return object_unit_cycles(classes);
    }
    FIELD_UNIT_CYCLES_X10
        .iter()
        .find(|(u, _, _)| *u == unit)
        .map(|(_, c, _)| f64::from(*c) / 10.0)
}

/// The vblank interrupt on PCSX-Redux, kernel dispatch and libetc's
/// callbacks with the pad exchange: `24400..26200` cycles (`11.4..12.2`
/// hblanks) on every vblank of the profiled field states.
pub const VBLANK_INTERRUPT_CYCLES: u32 = 24_900;

/// The other interrupts (DMA completion, CD-ROM) a field vsync takes on
/// PCSX-Redux: `2081..4500` cycles each, `0.6..3.8` hblanks a vsync over
/// the profiled states (mean `2.3`).
pub const OTHER_INTERRUPT_CYCLES_PER_VSYNC: u32 = 5_000;

use super::field_console as fc;
use super::field_frame_cost::{
    COST_PER_CYCLER_CALL, COST_PER_CYCLER_TEXEL, COST_PER_CYCLER_ZERO_TEXEL,
    COST_SAVED_PER_CYCLER_GREY_TEXEL, FIELD_FRAME_COST_MAX, FieldFrameFeatures,
};
use legaia_engine_battle_loop::derived_cost::BATTLE_SHATTER_CYCLES;

/// PCSX-Redux cycles a scanline, x 100 (`33868800 / 60 / 263`).
pub(crate) const CYCLES_PER_HBLANK_X100: i64 = 214_631;

/// What a primitive costs through its leaf, by kind (`flags >> 1`, index
/// `kind - 8`), pooled over the outcomes (back face, off screen, linked)
/// and banks the ten states' decoration draws took: the depth-cued leaves
/// with the off-screen test, mostly. Kinds the decoration never drew take
/// the actor figure.
pub const DECORATION_PRIM_CYCLES: [i64; 12] =
    [120, 204, 120, 141, 157, 137, 100, 166, 179, 152, 168, 188];
/// The same for the actor render passes' opaque leaves (an actor whose colour
/// word `+0x74` has a zero high byte: the models, and the placed meshes with
/// no cull radius), pooled over the fourteen profiled states.
pub const ACTOR_PRIM_CYCLES: [i64; 12] =
    [120, 204, 120, 141, 98, 112, 104, 125, 118, 130, 122, 152];
/// The actor passes' depth-cued leaves with the off-screen test, which a
/// placed mesh with a cull radius takes (`+0x1E != 0` ORs `+0x74` bit
/// `0x40000000`), pooled the same way. Kinds `12`/`13` never drew there and
/// take kinds `14`/`15`'s figures; the light-source kinds are bank-invariant
/// but for kind `11`'s test.
pub const ACTOR_OFFTEST_PRIM_CYCLES: [i64; 12] =
    [120, 184, 151, 213, 133, 145, 189, 209, 199, 188, 196, 199];

/// A primitive group through the dispatcher: its decode (`71`) and the
/// leaf's set-up (`40` a triangle group, `46` a quad one).
const GROUP_CYCLES: i64 = 71 + 43;
/// A group of kind `kind` over [`GROUP_CYCLES`]' mean: a triangle leaf's
/// set-up is `40` and a quad leaf's `46`; the light-source leaves' are `44`,
/// `46`, `46` and `46`, and their decode skips the three far-colour writes
/// (`0x800435AC..0x800435BC`, `6`).
pub(super) fn group_extra_cycles(kind: usize) -> i16 {
    match kind {
        8 => -5,
        9..=11 => -3,
        k if k % 2 == 0 => -3,
        _ => 3,
    }
}
/// The return pair (`jr ra` and its delay slot) of a leaf, one a group
/// (`0x80043760`, `0x800438B0` and their siblings), and of the dispatcher
/// `FUN_80043390`, one a draw (`0x80043650`). [`GROUP_CYCLES`] and the draw
/// prices stop short of it: on `credits_edbylon`'s crowd the dispatcher's
/// blocks add to `180` a plain draw and `71` a group. A kingdom overworld
/// takes none: its draw and primitive prices are what is left of whole
/// measured calls, the returns among them.
const LEAF_RETURN_CYCLES: i64 = 4;
/// A drawn decoration cell's own path (`503`) and its dispatcher draw
/// (`200`).
const DECORATION_DRAW_CYCLES: i64 = 503 + 200;

/// One drawn decoration cell by the path `FUN_801F7088` takes on it: its
/// loop iteration and the prim dispatcher's set-up (`0x801F74DC..0x801F78E8`,
/// `retail-exec field-units`' `decoration.cell[drawn..]` and `dispatch.draw`
/// rows over the library's field states).
///
/// The straight path is `452` cycles and the dispatcher's `176` with no top
/// byte in its colour word, `243` with one. On top of those:
///
/// - each record angle `+0x08` / `+0x0A` / `+0x0C` that is not zero calls its
///   turn (`FUN_800461A4` `126`, `FUN_8004629C` `122`, `FUN_8004638C` `134`)
///   from a four-cycle arm (`0x801F779C..0x801F77E0`);
/// - a camera-facing record (`+0x12 & 0x380`) loads the base matrix and
///   undoes the camera's turns its bits leave clear (`0x801F7718..0x801F7798`);
/// - a mesh whose first object carries normals composes the light matrix:
///   three turns, four matrix copies and a load (`0x801F7814..0x801F7878`),
///   `638` cycles. `cave01`'s twenty-seven cells are all such meshes and cost
///   `1090` each.
pub(super) fn decoration_draw_cycles(
    angles: [u16; 3],
    view_skip: u16,
    lit: bool,
    cued: bool,
) -> u32 {
    const TURNS: [u32; 3] = [126, 122, 134];
    let turned: u32 = angles
        .iter()
        .zip(TURNS)
        .filter(|(a, _)| **a != 0)
        .map(|(_, c)| c + 4)
        .sum();
    let facing: u32 = if view_skip & 0x380 == 0 {
        0
    } else {
        70 + TURNS
            .iter()
            .enumerate()
            .filter(|(i, _)| view_skip & (0x80 << i) == 0)
            .map(|(_, c)| c + 9)
            .sum::<u32>()
    };
    452 + turned + facing + if lit { 638 } else { 0 } + if cued { 243 } else { 176 }
}
/// A ground walk cell: the plain path (`282`), the depth-sorted one
/// (`314`), and one the near test drops after its corners' transform
/// (`221`).
const GROUND_WALK_CELL_CYCLES: i64 = 282;
const GROUND_SORTED_CELL_CYCLES: i64 = 314;
const GROUND_FAR_CELL_CYCLES: i64 = 221;
/// A corner that raises a depth-sorted cell's running maximum
/// (`move t9,t8` and its two siblings, `0x801F6FB8..0x801F6FD8`).
const GROUND_SORT_MOVE_CYCLES: i64 = 2;
/// A model object off the morph stage, the ten states' `287` such objects'
/// mean (`919`), and its dispatcher draw (`200`).
const NPC_OBJECT_CYCLES: i64 = 919 + DISPATCH_DRAW_CYCLES;
const DISPATCH_DRAW_CYCLES: i64 = 200;
/// A model object by the path the model draw `FUN_8001B964` takes on it
/// (`retail-exec field-units`' `actor.object[..]` classes, every class within
/// `3` cycles of the sum on the ten profiled states, at vsync `430` of
/// `nilboa` `P2[11]` too): the frame blender `FUN_8001BE80`'s plain read
/// and the object loop's own path, [`OBJECT_PLAIN_CYCLES`]; the blender's
/// blend arm (`0x8001BF84..0x8001C1D0`: the translation lerp and three
/// `FUN_8001D088` angle lerps), taken whenever the clip's byte `+1` bit `0`
/// is up; one turn call (`FUN_800461A4` / `8004629C` / `8004638C`) for each
/// posed angle that is not zero (`0x8001BB8C..0x8001BBE8`, x / y / z); the
/// record's turned object (`+0x9A`, three turns at `0x8001BB58`); a morph's
/// gate test and save (`0x8001BC44..0x8001BC60`, the stage apart).
pub const OBJECT_PLAIN_CYCLES: i64 = 429;
pub const OBJECT_BLEND_CYCLES: i64 = 400;
/// The object loop's own pass, the frame blender's call and the turns apart
/// (`0x8001BB14..0x8001BDC8`).
const OBJECT_LOOP_CYCLES: i64 = 183;
pub const OBJECT_TURN_CYCLES: [i64; 3] = [135, 125, 141];
pub const OBJECT_HEAD_CYCLES: i64 = 413;
pub const OBJECT_MORPH_CYCLES: i64 = 22;

/// What the first `objects` objects of a model posed at `bones` cost by
/// their path ([`OBJECT_PLAIN_CYCLES`]), dispatcher draws apart. An object
/// past the pose keeps its rest angles, which no turn reads.
///
/// `samples` is what each bone cost the frame blender
/// (`legaia_actor_formats::player_anm::sampler_cycles`); a bone past it takes
/// the profiled mean of `blend`'s arm.
pub fn object_path_cycles(
    blend: bool,
    samples: &[u32],
    bones: &[([i16; 3], [i16; 3])],
    objects: usize,
) -> u32 {
    let mean = OBJECT_PLAIN_CYCLES + if blend { OBJECT_BLEND_CYCLES } else { 0 };
    (0..objects)
        .map(|i| {
            let turns: i64 = bones.get(i).map_or(0, |(_, r)| {
                r.iter()
                    .zip(OBJECT_TURN_CYCLES)
                    .filter(|(a, _)| **a & 0xFFF != 0)
                    .map(|(_, c)| c)
                    .sum()
            });
            samples
                .get(i)
                .map_or(mean, |&c| OBJECT_LOOP_CYCLES + i64::from(c))
                + turns
        })
        .sum::<i64>() as u32
}

/// An object that carries normals (TMD object `+0xC`, tested at
/// `0x8001BC1C`): the light matrix `FUN_8001D184` builds, a copy, six turns
/// and two loads (`1112..1127`, `op_newgame`, `son_doman` and `bylon_mist`'s
/// sixteen such objects), and the dispatcher's light-colour arm
/// (a depth-cued lit draw is `325` against a depth-cued one's `243`).
const OBJECT_LIT_CYCLES: i64 = 1117 + DISPATCH_LIT_CYCLES;
/// The dispatcher's light-colour arm (`0x800433F4..0x80043484`).
const DISPATCH_LIT_CYCLES: i64 = 82;
/// A model's entry the draw walk drops at its near reject (`0x8001AE9C`),
/// and one whose render scale `+0x72` is `0`, which `FUN_8001B964` leaves at
/// its head for the shadow test (`beq v0,zero,0x8001BE20` at `0x8001B9A0`).
pub const MODEL_NEAR_ENTRY_CYCLES: u32 = 111;
pub const MODEL_SCALE0_ENTRY_CYCLES: u32 = 220;

/// What a drawn model costs past its objects' poses and primitives: its lit
/// objects, and the object its look turns (`look`, the side buffer's
/// `+0x9A`, tested at `0x8001BB48` whatever the angles hold).
pub fn model_path_cycles(m: &super::field_frame_cost::MeshCost, look: i16) -> u32 {
    let looks = (0..i32::from(m.objects)).contains(&i32::from(look));
    (i64::from(m.lit_objects) * OBJECT_LIT_CYCLES + if looks { OBJECT_HEAD_CYCLES } else { 0 })
        as u32
}

/// [`object_path_cycles`]'s terms for one `actor.object[..]` class, `None`
/// for a path no profiled state took (the blender's Euler-flip retry).
fn object_unit_cycles(classes: &str) -> Option<f64> {
    let mut c = OBJECT_PLAIN_CYCLES;
    for k in classes.split('+') {
        c += match k {
            "-" => 0,
            "blend" => OBJECT_BLEND_CYCLES,
            "rx" => OBJECT_TURN_CYCLES[0],
            "ry" => OBJECT_TURN_CYCLES[1],
            "rz" => OBJECT_TURN_CYCLES[2],
            "head" => OBJECT_HEAD_CYCLES,
            "morph" => OBJECT_MORPH_CYCLES,
            _ => return None,
        };
    }
    Some(c as f64)
}
/// A drawn model actor: its list entry's path (`148`) and the model set-up
/// `FUN_8001B964` runs around its objects, on its straight path
/// (`0x8001B964..0x8001BB10`, `0x8001BDCC..0x8001BE7C`).
const NPC_CYCLES: i64 = 148 + MODEL_SETUP_CYCLES;
const MODEL_SETUP_CYCLES: i64 = 680;
/// What the model set-up's branches add for flag word `flags` (`+0x10`) and
/// render scale `scale` (`+0x72`): the nearer ordering-table base
/// (`& 0x80800000`, `0x8001B9C8`), the shadow test's second half where the
/// opt-out bit answers it (`0x8001BE34..0x8001BE44`; the cast itself is
/// [`MODEL_SHADOW_CYCLES`]) and the scaled matrix (`0x8001BA80..0x8001BAAC`
/// and `FUN_8005B4E8`).
pub(super) fn model_setup_extra_cycles(flags: u32, scale: u16) -> i32 {
    let near = if flags & 0x8080_0000 != 0 { 5 } else { 0 };
    let class = legaia_render_kernels::drop_shadow::SHADOW_CLASS_BITS;
    let opted_out = if flags & class != 0
        && flags & legaia_render_kernels::drop_shadow::SHADOW_SUPPRESS_BIT != 0
    {
        11
    } else {
        0
    };
    near + opted_out + if scale != 0x1000 { 32 + 159 } else { 0 }
}
/// What the static arm adds for a mesh whose first object has normals: the
/// inverted angles' matrix `FUN_80026988` and its product with the light's
/// (`0x8001B2F4..0x8001B368`), beside each lit object's light colours in the
/// dispatcher.
pub(super) fn static_light_cycles(m: &super::field_frame_cost::MeshCost) -> i32 {
    let first = if m.first_lit { 71 + 252 + 153 } else { 0 };
    first + i32::from(m.lit_objects) * DISPATCH_LIT_CYCLES as i32
}
/// [`static_light_cycles`] and what a placed mesh's loop pass and dispatcher
/// draw cost under [`PLACED_MESH_CYCLES`].
pub(super) fn static_mesh_extra_cycles(m: &super::field_frame_cost::MeshCost) -> i32 {
    let own = PLACED_MESH_LOOP_CYCLES + PLAIN_DISPATCH_DRAW_CYCLES - PLACED_MESH_CYCLES;
    static_light_cycles(m) + i32::from(m.objects) * own as i32
}
/// The drop shadow a model's flag word asks for (`+0x10 & 0x01020000` with
/// `0x00200000` clear, `0x8001BE20..0x8001BE4C`), drawn at the end of the
/// model's own pass: `FUN_8001C394`'s four cells. Every shadowed model of
/// `concnow_field_door_hop`, `balden2_field_door_hop` and
/// `koin1_field_route_walk` costs `1772` (`retail-exec actor-units`) where
/// a shadowless one costs `680`.
const MODEL_SHADOW_CYCLES: i64 = 1772 - MODEL_SETUP_CYCLES;
/// A model object's dispatcher draw through the plain set-up (`176`), and
/// what the depth-cued one adds (`243`, the colour word split and the far
/// colour loaded, `0x80043498..0x8004351C`).
const PLAIN_DISPATCH_DRAW_CYCLES: i64 = 176;
const CUED_DISPATCH_EXTRA_CYCLES: i64 = 243 - 176;
/// A model object a raised `+0x42` sends through the clip arm
/// (`0x8001BC34..0x8001BD88`): the object path's own share (`919`, no
/// dispatcher draw), `FUN_8001C204` (`1610`, every call) and the TMD
/// renderer `FUN_8002735C`'s set-up (`600`).
///
/// Each primitive the renderer walks costs [`CLIP_PRIM_CYCLES`] whether or
/// not its corners survive the slab, and a primitive of a model whose anchor
/// stands inside it ([`World::effect_clip_keeps_anchor`]) costs
/// [`CLIP_KEPT_PRIM_CYCLES`] more: the corners `FUN_80027F00` keeps, the
/// projection and the link (`0x80027C6C..0x80027EFC`, which a dropped
/// primitive never reaches). Fitted on `rugi` `P2[72]` (`retail-exec
/// frame-cost` on states a retail film of the flight kept): the three flyers'
/// `30` objects, the engine's `1041` primitives, cost `499526` cycles in the
/// renderer while every anchor is short of the slab (no primitive linked) and
/// `745087` once all three are through it (`714..739` linked). `garmel`'s
/// Zeto (six objects, `145` primitives, `112..118` linked) prices at `104800`
/// against retail's `107301..111747`.
///
/// [`World::effect_clip_keeps_anchor`]: crate::world::World::effect_clip_keeps_anchor
const CLIP_OBJECT_CYCLES: i64 = 919 + 1610 + 600;
/// The arm's own cost on an object whose primitives are priced one by one
/// (`field_deco_outcomes::clip_prims_cycles`): `FUN_8001C204`, the
/// renderer's entry and return, and the object loop's shorter way round the
/// dispatcher; then a primitive group's header (`111` a triangle group,
/// `130` a quad one).
pub(super) const CLIP_OBJECT_ARM_CYCLES: u32 = 1_610 + 163 - 9;
pub(super) const CLIP_GROUP_CYCLES: u32 = 120;
/// What a raised `+0x42` adds to the model's own set-up: the slab matrix's
/// clear and copy (`FUN_8003D178` and `FUN_8003D20C`, called at
/// `0x8001B9F0..0x8001BA00`).
pub(super) const CLIP_SETUP_CYCLES: u32 = 10 + 22 + 44;
const CLIP_PRIM_CYCLES: i64 = 462;
/// A quad through the clip arm: its fourth corner through `FUN_80027F00`'s
/// two slab tests and the renderer's walk. Fitted with the triangle at
/// [`CLIP_PRIM_CYCLES`] on three bodies none of whose primitives the slab
/// keeps or few: `kor5` `P2[5]`'s two raised models at vsync `77` of the
/// raise (`retail-exec actor-draws`, `149014` cycles for `10` objects,
/// `130` triangles and `95` quads; `50104` for one object, `79` and `16`)
/// and Zeto at vsync `700` of his line (`102780` for `6` objects, `63` and
/// `82`, `14` kept); each lands within `2%` (`607`, `655` and `629` a quad
/// alone). Priced as triangles, `kor5`'s pair read `17000` cycles short and
/// the raise's first clone frame missed the `0x2D0` rung retail's crosses.
const CLIP_QUAD_CYCLES: i64 = 617;
const CLIP_KEPT_PRIM_CYCLES: i64 = 236;
/// A model object a non-zero `+0x7A` sends through the shatter renderer
/// (`0x8001BC94..0x8001BD78`): the object path's own share (`919`), the
/// deformation row's copy and the call (`132`), and the renderer's own rates,
/// the ones a battle reads ([`BATTLE_SHATTER_CYCLES`]): its offset loop runs
/// once a corner of each primitive (`0x80029B24..0x80029D64`), so the mesh's
/// vertex count is no term. Songi's tree body on a `noaru` `P2[31]` film
/// state (vsync `3900`; `10` objects, `100` triangles, `97` quads) costs
/// `325200` cycles against the `322745` these give, and `conc3`'s generator
/// housing lands within a hblank of its film.
const SHATTER_OBJECT_CYCLES: i64 = 919 + 132 + BATTLE_SHATTER_CYCLES[0] as i64;
const SHATTER_TRI_CYCLES: i64 = BATTLE_SHATTER_CYCLES[1] as i64;
const SHATTER_QUAD_CYCLES: i64 = BATTLE_SHATTER_CYCLES[2] as i64;
/// A placed actor (`1202`), and each of its meshes (`75` and a dispatcher
/// draw, `200`).
const PLACED_CYCLES: i64 = 1202;
const PLACED_MESH_CYCLES: i64 = PLACED_MESH_OWN_CYCLES + 200;
const PLACED_MESH_OWN_CYCLES: i64 = 75;
/// The mesh loop's pass alone (`0x8001B430..0x8001B5D4`).
const PLACED_MESH_LOOP_CYCLES: i64 = 72;
/// The field ripple's band emitter `FUN_801D7EA0`: a fixed `224` bands of
/// two `POLY_FT4` each, `896` linked primitives, `119574` cycles on every
/// frame of a `ropeway` `P2[31]` retail state (`retail-exec frame-cost
/// --funcs 801D7EA0`, vsync `60` of the cutscene film).
const RIPPLE_BANDS_CYCLES: i64 = 119_574;
/// The draw's morph substitution `FUN_8001C604`, one call an object: its
/// own path (`140`) and its call site (`22`, `0x8001BC54..0x8001BC60`), each
/// armed lane (`40`, `0x8001C6D8..0x8001C768`), each group record of the
/// lane's entry (`26`, `0x8001C70C..0x8001C754`) and each record that names
/// the object (`28`, its set-up and `FUN_8005B038`'s ends). `son` `P2`'s
/// models read `235` a call on one lane of two records, `bubu2` `P2[2]`'s
/// `422` on three lanes that all match.
pub fn morph_call_cycles(objects: u32, lanes: u32, records: u32, matched: u32) -> u32 {
    objects * (162 + 40 * lanes + 26 * records) + 28 * matched
}
/// A vertex the substitution copies, and one `FUN_8005B038` blends.
const MORPH_COPY_CYCLES: i64 = 22;
const MORPH_VERTEX_CYCLES: i64 = 61;
/// A move-VM part on draw kind `4`, its sprite-emitter draw through the
/// actor pass: `3300` drawn, `705` off screen, `3071` at
/// `uru2_field_door_hop`'s `62` drawn of `68`.
const SPRITE_PART_CYCLES: i64 = 3071;
/// The sprite arm split by what the walk does with the part, under
/// [`WorldToggles::field_cost_sprite_near`](super::WorldToggles::field_cost_sprite_near)
/// (`retail-exec actor-draws`, one row a list entry): a plain quad drawn
/// `2859..2889` at scale `0x1000` (`garmel` `P2[0]`'s and `doman` `P2[7]`'s
/// thirty-five parts each, `doman_field_card_boot`'s five); one on another
/// scale takes the scale matrix (`beq v1,v0` at `0x8001B248`,
/// [`STATIC_ARM_SCALED_CYCLES`] more), `3291..3300` on every such part of
/// `uru2_field_door_hop`; and a kingdom overworld's leaf bank adds
/// `132..165` (`map03`'s scaled parts `3432`, `map02`'s `3465`), the two
/// scenes' mean taken. Built and dropped at the
/// near reject `705` (`map03_field_door_hop`'s `39` behind the camera). A
/// keyframe-sheet part (`+0x5A == 6`) dropped there `832`, and drawn `9446..9458`
/// with eight sheets on `map01_field_door_hop` and `11596..11718` on
/// `overworld_into_town_man_load`: `832` and `1215` a sheet, the two states'
/// mean.
const SPRITE_PART_DRAWN_CYCLES: i64 = 2_868;
const SPRITE_PART_OVERWORLD_CYCLES: i64 = 148;
/// What a plain quad the leaf's off-screen test drops saves: the thirty-five
/// such parts of `songi_pre` at vsync `500` cost `2638` each. The probe
/// `FUN_8001B73C` passes each of them on its first point; a part it misses
/// runs all nine (`420` cycles to `141`), which takes the saving back:
/// `2844..2853` on `garmel`'s thirty-two, `2884` on `koin6`'s twelve.
const SPRITE_PART_OFF_CYCLES: i64 = 230;
/// The cull radius `+0x58` the part spawner `FUN_80021B04` writes
/// (`0x80021C7C..0x80021C84`): the probe's box reaches `0x2000` either side
/// of a part.
pub(super) const SPAWNED_PART_RADIUS: i16 = 0x7F;
/// A plain quad's list entry outside its on-screen probe and its leaf:
/// `retail-exec frame-cost --marks` leaves the same `2245` on every such
/// part of `doman`, `songi`, `nilboa`, `koin6` and `garmel`.
pub(super) const SPRITE_ARM_CYCLES: i64 = 2_245;
/// The part of a sprite's entry its position decides: the on-screen probe
/// `FUN_8001B73C`, `11` more when it misses (the `+0x10 & 4` test,
/// `0x8001B1F0..0x8001B200`), and its quad's `leaf`.
pub(super) fn sprite_path_cycles((hit, probe): (bool, i32), leaf: u32) -> u32 {
    probe as u32 + if hit { 0 } else { 11 } + leaf
}
const SPRITE_PART_NEAR_CYCLES: i64 = 705;
const SHEET_PART_CYCLES: i64 = 832;
const SHEET_CYCLES: i64 = 1_215;
/// A move-VM part on the static-mesh draw kind `5`, its walk entry, box
/// test and object set-up beside its groups and primitives: `rugi`
/// `P2[72]`'s ten model-45 parts (one object, one group of twelve kind-`18`
/// quads) cost `5143` cycles each on retail's draw walk.
const MESH_PART_CYCLES: i64 = 5143 - GROUP_CYCLES - 12 * ACTOR_PRIM_CYCLES[10];
/// One the walk leaves at its near reject, ahead of its model draw: every
/// rejected part of `juui1_vortex`'s states (`retail-exec actor-draws`).
const MESH_PART_NEAR_CYCLES: i64 = 120;
/// A move-VM part on the default arm (`+0x9E & 0x6000` clear), priced by the
/// packets its build `FUN_80028158` writes and the model draw dispatches.
/// Per actor on retail's draw walk (`retail-exec frame-cost` marks at
/// `0x8001AE60`): `rugi` `P2[72]`'s plain rings cost `17063` (24 columns),
/// `21914..22057` (32) and `24370` (36), `2450` a part and `609` a packet;
/// `kor5` `P2[5]`'s textured 32-column rings (`128` packets, each quad split
/// four ways) `95072..95215`, `724` a packet. [`SPRITE_PART_CYCLES`] keeps
/// the sprite arm.
const DEFAULT_ARM_PART_CYCLES: i64 = 2450;
const DEFAULT_ARM_PACKET_CYCLES: i64 = 609;
const DEFAULT_ARM_TEXTURED_PACKET_CYCLES: i64 = 724;
/// A shape-`3` build's packet (`+0x9E = 0x18`): `uru` `P2[34]`'s op-`4C 60`
/// emitter parts, `15` packets each, cost `13177` cycles a part on retail's
/// draw walk (`retail-exec actor-draws` on the walk-film state at vsync
/// `446`, `captures/film-retail/_w77-s2/uru_p2_34`, all `27` drawn parts
/// alike), `715` a packet past [`DEFAULT_ARM_PART_CYCLES`]: the build
/// `FUN_80028158` runs `6881` of it, `459` a packet.
const DEFAULT_ARM_SHAPE3_PACKET_CYCLES: i64 = 715;
/// A default-arm part the draw-kind-`4` tail drops at its near reject
/// (`0x8001B1A8..0x8001B1DC`) after the build: its walk entry and the build
/// `FUN_80028158` alone. On `ropeway` `P2[31]`'s state at vsync `3226`
/// (`captures/film-retail/_w79-s3c/states_ropeway_p2_31`, `retail-exec
/// frame-cost --funcs 80028158 --calls` and `actor-draws`) the three plain
/// builds of `24`, `32` and `36` packets run `7772`, `10100` and `11264`
/// cycles, `788 + 291` a packet to the cycle, and the two dropped rings'
/// entries `233` past their builds. A shape-`3` build's packet is
/// `uru` `P2[34]`'s `6881` over `15` past the same set-up; a textured
/// build's is priced as a plain one's (unmeasured).
const DEFAULT_ARM_NEAR_PART_CYCLES: i64 = 233 + 788;
/// A drawn plain shape-`0` build by its columns: `2260` a part, `233` a
/// column the vertex loop runs over and `381` a packet, which land
/// `garmel_zeto_appears_rising`'s eight arcs (`65..95` columns, one packet
/// each, `17799..24793` cycles) and seven rings, and `rugi` `P2[72]`'s plain
/// rings, within a few cycles of retail's draw walk.
const DEFAULT_ARM_COLUMN_PART_CYCLES: i64 = 2277;
/// A part whose columns outnumber its packets (an open arc, one packet)
/// builds in `7` more, and a colour word with the far-corner sort bit
/// (`0xDA...`) takes each packet's quad through the sort: `23` cycles and
/// `2` a corner that raises the running maximum.
pub(super) fn default_arm_column_extra_cycles(packets: u32, columns: u32, far: bool) -> u32 {
    (if columns > packets { 7 } else { 0 }) + if far { packets * 25 } else { 0 }
}
/// A drawn default-arm part outside its build, its on-screen probe and its
/// packets' leaves: the list entry on the static arm's path (`924`), the
/// depth-cued dispatcher draw of the build's one group (`315`) and the leaf's
/// group header and return (`60`). `retail-exec frame-cost --marks` leaves
/// the same figures on every drawn part of `rugi`, `juui1`, `vozz` and `uru`;
/// `map01`'s dispatcher takes `6` more to pick the overworld's leaf bank.
const DEFAULT_ARM_DRAWN_CYCLES: i64 = 924 + 315 + 60;
/// A drawn default-arm part's whole list entry: [`DEFAULT_ARM_DRAWN_CYCLES`],
/// `build` for its object, the on-screen probe with the `+0x10 & 4` test a
/// miss takes, the matrix by its scale `+0x72` and its word `+0x52`, the
/// nearer table base its flag word `+0x10` asks for, and its packets'
/// `leaves`.
///
/// REF: FUN_8001ADA4, FUN_80028158, FUN_8001B73C, FUN_80043390
pub(super) fn default_arm_drawn_cycles(
    st: &legaia_engine_vm::move_vm::ActorState,
    build: u32,
    probe: (bool, i32),
    leaves: u32,
    overworld: bool,
) -> u32 {
    let scaled = st.field_72 != 0x1000;
    let own = DEFAULT_ARM_DRAWN_CYCLES
        + if scaled { STATIC_ARM_SCALED_CYCLES } else { 0 }
        + i64::from(facing_cycles(st.field_52))
        + if st.flags & 0x8080_0000 != 0 { 5 } else { 0 }
        + if overworld { 6 } else { 0 };
    own as u32 + build + sprite_path_cycles(probe, leaves)
}
/// A drawn keyframe-sheet part (`+0x5A == 6`), which the animated renderer
/// `FUN_8001B964` draws: its entry with the quad's build (`821`), the
/// renderer's set-up and its return (`694`), then for each sheet the frame
/// blender's plain read, the depth-cued dispatcher draw and the group
/// (`753`), its posed turns and its quad's `leaves`. `retail-exec frame-cost
/// --marks` reads the same stretches on every such part of `vozz`,
/// `map01_field_door_hop` and `overworld_into_town_man_load`, all on the
/// overworld's leaf bank (`6` more a sheet), all scaled and camera-relative.
const SHEET_DRAWN_CYCLES: i64 = 821 + 694;
const SHEET_DRAW_CYCLES: i64 = 753 + 60;
/// What the camera-relative matrix saves the animated renderer over
/// [`facing_cycles`], whose plain arm multiplies once.
const SHEET_FACING_SAVED_CYCLES: i32 = 185;
/// [`SHEET_DRAWN_CYCLES`] and what the part's words and its sheets' poses add.
///
/// REF: FUN_8001B964, FUN_8001BE80, FUN_80043390
pub(super) fn sheet_part_cycles(
    st: &legaia_engine_vm::move_vm::ActorState,
    turns: impl Iterator<Item = [i16; 3]>,
    leaves: u32,
    overworld: bool,
) -> u32 {
    let mut c = SHEET_DRAWN_CYCLES + i64::from(leaves);
    if st.field_72 != 0x1000 {
        c += 191;
    }
    if st.field_52 & 0x780 != 0 {
        c += i64::from(facing_cycles(st.field_52) - SHEET_FACING_SAVED_CYCLES);
    }
    if st.flags & 0x8080_0000 != 0 {
        c += 5;
    }
    for r in turns {
        c += SHEET_DRAW_CYCLES + if overworld { 6 } else { 0 };
        c += r
            .iter()
            .zip(OBJECT_TURN_CYCLES)
            .filter(|(a, _)| **a & 0xFFF != 0)
            .map(|(_, t)| t)
            .sum::<i64>();
    }
    c as u32
}
/// What the builder `FUN_80028158` runs for a default-arm part: a plain
/// ring's by the columns its vertex loop walks and the packets it links,
/// another shape's by its count
/// ([`ring_build_cycles`](legaia_engine_effects::effect_default_arm::ring_build_cycles)).
pub(super) fn default_arm_build_cycles(mode: u32, packed: u32, columns: u32, packets: u32) -> u32 {
    if columns > 0 && mode >> 8 == 0 {
        let arc = if columns > packets { 7 } else { 0 };
        return 786 + 233 * columns + 58 * packets + arc;
    }
    legaia_engine_effects::effect_default_arm::ring_build_cycles(mode, packed)
}
/// A mesh part's dispatcher draws outside its primitives, by the static
/// arm's mesh loop.
pub(super) fn mesh_part_draw_cycles(m: &super::field_frame_cost::MeshCost, cued: bool) -> u32 {
    let one = PLACED_MESH_LOOP_CYCLES
        + PLAIN_DISPATCH_DRAW_CYCLES
        + LEAF_RETURN_CYCLES
        + if cued { CUED_DISPATCH_EXTRA_CYCLES } else { 0 };
    let groups = i64::from(m.groups) * (GROUP_CYCLES + LEAF_RETURN_CYCLES);
    let own = i64::from(m.objects) * one + groups + i64::from(m.group_extra);
    own as u32 + static_light_cycles(m) as u32
}
/// The static arm's two matrix branches (`FUN_8001ADA4`), timed per entry on
/// the interpreter (`retail-exec frame-cost --marks
/// 8001B1E0,8001B1E8,8001B240,8001B2D4,8001B36C,8001B3A8`) over `uru`
/// `P2[34]`'s state at vsync `790` and `garmel_zeto_appears_rising`:
/// a render scale `+0x72` other than `0x1000` takes the scaled set-up
/// (`bne` at `0x8001B248`, `0x8001B250..0x8001B2C0`: two matrix helpers, a
/// scale `FUN_8005B4E8` and a multiply) at `699` cycles against `267`, and a
/// camera-relative node (`+0x52 & 0x780`, `0x8001B378`) builds its matrix
/// in `FUN_8001CF50` at `646` against the plain multiply's `176`. The column
/// price above was read off `garmel`'s and `rugi`'s rings, which take
/// neither; `uru`'s six rings take both and cost `13243` on retail's walk
/// where the plain price reads `12084`.
pub const STATIC_ARM_SCALED_CYCLES: i64 = 699 - 267;
pub const STATIC_ARM_FACING_CYCLES: i64 = 646 - 176;
/// The on-screen probe `FUN_8001B73C` as those plain rings ran it: a hit on
/// its third point.
pub const ONSCREEN_PROBE_RING_CYCLES: i32 = 179;
/// Where a probe point fails (`0x8001B7EC..0x8001B824` and its two copies):
/// off the screen's columns, above its rows, or below them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeMiss {
    Column,
    Above,
    Below,
}
impl ProbeMiss {
    const fn cycles(self) -> i32 {
        match self {
            Self::Column => 19,
            Self::Above => 28,
            Self::Below => 32,
        }
    }
}
/// What the on-screen probe `FUN_8001B73C` costs over the points it tests:
/// each point's miss, `None` for the hit it leaves on. Counted off the
/// disassembly: `117` for the call and its first `RTPT`, `77` and `45` for
/// the second and third, a miss by the test that takes it, and `24` for the
/// hit. `retail-exec marks` reads the same on every actor of `uru`, `korb3`,
/// `nilboa` and `conc3` (`141` on a first-point hit; `410` with all nine off
/// the columns, `9` more for each one above and `13` for each below).
pub fn onscreen_probe_cycles(points: impl IntoIterator<Item = Option<ProbeMiss>>) -> i32 {
    let mut c = 117;
    for (i, p) in points.into_iter().enumerate() {
        c += match i {
            3 => 77,
            6 => 45,
            _ => 0,
        };
        match p {
            Some(miss) => c += miss.cycles(),
            None => return c + 24,
        }
    }
    c
}
/// An object the static arm draws (draw kind `5`), its whole list entry
/// outside its meshes, by the branches it takes (`0x8001ADF4..0x8001B704`):
/// `747` cycles, `11` less at render scale `0` (which skips the depth test)
/// and `11` more when the probe misses (the `+0x10 & 4` test), beside the
/// probe, the scaled set-up and the camera-relative matrix. `retail-exec
/// marks` reads each stretch the same on every static object of `korb3`,
/// `uru`, `nilboa`, `conc3` and `vozz`.
const STATIC_ARM_CYCLES: i32 = 747;
///
/// `facing` is the actor's `+0x52`.
pub fn placed_static_arm_cycles(probe: (bool, i32), scale: u16, facing: u16) -> u32 {
    let (hit, probe) = probe;
    (STATIC_ARM_CYCLES + probe + if hit { 0 } else { 11 } - if scale == 0 { 11 } else { 0 }
        + if scale != 0x1000 {
            STATIC_ARM_SCALED_CYCLES as i32
        } else {
            0
        }
        + facing_cycles(facing)) as u32
}
/// What a camera-relative actor's matrix `FUN_8001CF50` costs over the plain
/// product, by its `+0x52`: a turn for each of `0x80` / `0x100` / `0x200`
/// that is down (`0x8001CF88..0x8001CFE8`), or under `0x400` the stored
/// matrix and no turn (`0x8001D018..0x8001D030`). `0` with `0x780` down.
pub(super) fn facing_cycles(word: u16) -> i32 {
    if word & 0x780 == 0 {
        return 0;
    }
    if word & 0x400 != 0 {
        return 355 - 157;
    }
    let turns: i32 = [(0x80, 126), (0x100, 122), (0x200, 134)]
        .iter()
        .filter(|(bit, _)| word & bit == 0)
        .map(|(_, c)| c + 9)
        .sum();
    484 - 157 + turns
}
/// A list entry whose `+0x10 & 4` box test finds it off screen: the probe
/// and the walk around it.
pub const PROBE_CULLED_ENTRY_CYCLES: i32 = 128;
/// What the same test adds to a model that passes it
/// (`0x8001AED0..0x8001AED8`, `0x8001B190`).
pub const PROBE_MODEL_ENTRY_CYCLES: i32 = 18;
/// An entry the walk drops at its flag test (`0x8001AE58`), one of the
/// system entries that skip the view transform too (`0x8001AE04`), and how
/// many of those the lists hold.
const LIST_DROPPED_CYCLES: i64 = 61;
const LIST_SYSTEM_CYCLES: i64 = 50;
const LIST_SYSTEM_ENTRIES: i64 = 5;
/// What an animated actor (draw kind `1`) at render scale `0` adds to a
/// dropped entry: `FUN_8001B964` entered and left at its `+0x72` test
/// (`209` cycles the entry, `retail-exec actor-units` on `balden2`).
pub(super) const POSED_ZERO_SCALE_CYCLES: i32 = 209 - LIST_DROPPED_CYCLES as i32;
/// A CLUT-walk actor's list entry (`FUN_8001ADA4` case `0xB`): `103` cycles
/// while its accumulator is under the frame's hold, `1541..1544` on the
/// frame it copies its cell (`retail-exec actor-draws` on `map01`'s and
/// `map03`'s eight). The copy is libgpu's `MoveImage`, whose queue then waits
/// on the GPU ([`GPU_TRANSFER_WAIT_CYCLES`]): `1305` cycles a call without the
/// GPU's DMA timed and `3710` with it on `son`'s two.
const CLUT_WALK_CYCLES: i64 = 103;
const CLUT_WALK_COPY_CYCLES: i64 = 1541 - CLUT_WALK_CYCLES;
/// A drawn model's own entry, where [`NPC_CYCLES`] holds [`LIST_ENTRY_CYCLES`]
/// apart.
const MODEL_ENTRY_CYCLES: i64 = 123;
/// A placed object posed through a clip (draw kind `1`), outside its mesh:
/// its entry, the model set-up without a shadow (`687`) and the blended
/// pose (`563`, `korb3_field_walk`'s seven such objects), less the
/// [`PLACED_MESH_OWN_CYCLES`] the mesh count carries.
const PLACED_POSED_CYCLES: i64 = MODEL_ENTRY_CYCLES + 687 + 563 - PLACED_MESH_OWN_CYCLES;
/// A placed object the clip arm draws, outside its dispatcher draws'
/// primitives: a model's entry and set-up around each object's own path
/// ([`object_path_cycles`]). The mesh count prices each object at
/// [`PLACED_MESH_CYCLES`], which stands for the static arm's loop, so the
/// difference to a model's dispatcher draw is taken here.
///
/// REF: FUN_8001B964
pub fn placed_clip_arm_cycles(
    m: &super::field_frame_cost::MeshCost,
    blend: bool,
    samples: &[u32],
    bones: &[([i16; 3], [i16; 3])],
) -> u32 {
    let own = MODEL_ENTRY_CYCLES
        + MODEL_SETUP_CYCLES
        + i64::from(object_path_cycles(
            blend,
            samples,
            bones,
            usize::from(m.objects),
        ))
        + i64::from(model_path_cycles(m, -1));
    let counted = i64::from(m.objects) * (PLACED_MESH_CYCLES - PLAIN_DISPATCH_DRAW_CYCLES);
    (own - counted).max(0) as u32
}
const DEFAULT_ARM_COLUMN_CYCLES: i64 = 233;
const DEFAULT_ARM_COLUMN_PACKET_CYCLES: i64 = 381;
const DEFAULT_ARM_BUILD_PACKET_CYCLES: i64 = 291;
const DEFAULT_ARM_SHAPE3_BUILD_PACKET_CYCLES: i64 = (6881 - 788) / 15;
/// A shape-`2` build's packet past a plain one's: the fan writes six
/// vertices a packet (`0x8002833C`, `nvert = count * 6`) where a plain ring
/// writes two a column. The Door of Wind's sparkles (`0x801F2658`, `+0x9E =
/// 0x10`, four packets) each run `FUN_80028158` for `3519` cycles on the
/// retail state at vsync `300` of the lift
/// (`captures/film-retail/_w84-s2c/menu_doorwind`, `retail-exec frame-cost
/// --funcs 80028158 --calls`), against the plain build's `788 + 291` a
/// packet.
const DEFAULT_ARM_SHAPE2_BUILD_PACKET_EXTRA_CYCLES: i64 = (3519 - 788) / 4 - 291;
/// What PROT 0901's leaf bank adds to a drawn default-arm part's model
/// draw on a kingdom overworld, a part and a packet: on the same state the
/// draw walk's rest past the build and the camera-relative matrix
/// (`FUN_8001CF50`, `627` cycles a part) is `3194` cycles for a four-packet
/// sparkle and `11274` for a 24-packet ring (`retail-exec actor-draws`),
/// against the field's `1486 + 318` a packet (`rugi` `P2[72]`'s rings, the
/// prices above less their build and plain multiply).
const OVERWORLD_DEFAULT_ARM_PART_EXTRA_CYCLES: i64 = 92;
const OVERWORLD_DEFAULT_ARM_PACKET_EXTRA_CYCLES: i64 = 86;
/// A fog record's step `FUN_8003F3FC` outside its two half-sheets
/// (`retail-exec frame-cost --hist 8003F3FC`: `580..593` a record on
/// `map03_field_door_hop`, `son_arrival_from_doman`, `bubu2_field_door_hop`
/// and `retona_field_card_boot`), and a half-sheet by its exit from
/// `FUN_8003F86C`, counted off the disassembly: linked (`255`, `30` more for
/// the overworld's bend at `0x8003F96C..0x8003F9A0`; one under the visible
/// rows skips the link and costs `4` more), or dropped at a side (`147` /
/// `155`).
const FOG_RECORD_CYCLES: i64 = 585;
const FOG_KEPT_CYCLES: i64 = 255;
const FOG_BEND_CYCLES: i64 = 30;
const FOG_CULLED_CYCLES: i64 = 149;

/// The player's model when the scene's table lacks it: one model
/// actor of `10` objects and `388` primitives at the actor pool's mean
/// (`136` a primitive), the shape of `stone_field_door_hop`'s only model.
const PLAYER_OBJECTS: i64 = 10;
const PLAYER_PRIMS: i64 = 388;
const PLAYER_CYCLES: i64 = NPC_CYCLES
    + PLAYER_OBJECTS * NPC_OBJECT_CYCLES
    + PLAYER_OBJECTS * GROUP_CYCLES
    + PLAYER_PRIMS * 136;
/// A render-list entry the walk tests (`50..61` cycles, mean `59`).
const LIST_ENTRY_CYCLES: i64 = 59;
/// The lists' entries besides the script actors and the parts: the player
/// and the system actors.
const LIST_FIXED_ENTRIES: i64 = 5;

/// The tick passes (`FUN_8002519C`, `retail-exec actor-ticks`): the
/// player's (`FUN_801D1344`: `5071` standing, `31115` walking or running,
/// `3106..44018` in all), the system actors' (the sum of each one's mean over
/// the `130` cost states: `FUN_801DA51C` `4452`, the ambient emitter
/// `FUN_801D6058` `4245`, `FUN_801D84D0` `3109`, `FUN_80036D80` and
/// `FUN_801E76D4` `109` each, `FUN_8002504C` `39`), a sprite part's
/// (`1475`), and a cycler part's own tick off an upload (`689..3940`, mean
/// `2243` over `35`; an upload frame adds the cycler terms).
const TICK_ACTOR_CYCLES: i64 = 350;
/// The per-kind entries of the tick passes, the mean of each class over the
/// `130` cost states `retail-exec actor-ticks` runs (`field-cost-films.py`'s
/// state set): a script actor on draw kind `5` (`350`, `4180` entries) and
/// on kind `1`, a model (`551`, `3837`); a move-VM part on mode `0`
/// (`1303`, `159`), the VRAM scroller's mode `4` (`4120`, `41`), the sound
/// emitter's mode `5` (`1023`, `54`) and a library mesh on draw kind `5`
/// (`1437`, `5`; `rugi` `P2[72]`'s model-45 parts `611..613`). A cycler
/// part (mode `3`) keeps [`TICK_PART_CYCLES`] beside its upload terms.
const TICK_MODEL_ACTOR_CYCLES: i64 = 551;
const TICK_PLAIN_PART_CYCLES: i64 = 1_303;
const TICK_SCROLL_PART_CYCLES: i64 = 4_120;
/// A VRAM scroller's tick by whether its period fires on it
/// ([`FieldFrameFeatures::scroll_fire_split`]): `720` cycles for the arm
/// alone (`retail-exec actor-ticks` on a `tunnelc` `P2[14]` film state at
/// vsync `1752` and the four frames after it). A tick that rotates its strip
/// runs `StoreImage`, `MoveImage` and `LoadImage` (`0x80022D68..0x80022EDC`):
/// `5305` cycles of CPU there, and each transfer waits on the GPU (libgpu's
/// sync polls `VSync(-1)` and three GPU interrupts land inside the tick on
/// the interpreter's profile), which the CPU count leaves out: a fire pays
/// [`GPU_TRANSFER_WAIT_CYCLES`] for each of the three. The recompiler film
/// agrees within its spread: `tunnelc`'s two scrollers (periods `3` and `7`
/// at step `2`) put `9` hblanks on a frame one fires on and `14` on one both
/// fire on.
const TICK_SCROLL_PART_WAIT_CYCLES: i64 = 720;
const TICK_SCROLL_PART_FIRE_CYCLES: i64 = 5_305 + 3 * GPU_TRANSFER_WAIT_CYCLES;
const TICK_EMITTER_PART_CYCLES: i64 = 1_023;
const TICK_STATIC_PART_CYCLES: i64 = 1_437;
/// What a sheet of a keyframe-sheet part (`+0x5A == 6`) adds to its part's
/// tick: the pose blend of its record. Seven parts of eight sheets each tick
/// in `2046` cycles on `vozz`'s overworld state at vsync `3574`
/// (`retail-exec actor-ticks`), where a waiting sprite part's is `889`.
const TICK_SHEET_POSE_CYCLES: i64 = (2_046 - 889) / 8;
/// The screen-mask widget's tick `FUN_801F811C` with its edges at rest: its
/// four border quads (`556` cycles with its call, `retail-exec actor-ticks`
/// on both credits films).
const TICK_MASK_WIDGET_CYCLES: i64 = 556;
/// A library-mesh part's tick (draw kind `5`) with its wait holding the move
/// VM shut: `733` cycles on each of `juui1_vortex_entry`'s `48` waiting parts
/// and `rugi_p2_72_flyin_crossing`'s six (`retail-exec actor-ticks`). One
/// that enters the VM costs `748` and its call (`noaru_field_card_walk`
/// `1182` over a call of `434`, `s1_newgame_field` `950` over `202`).
const TICK_STATIC_PART_WAIT_CYCLES: i64 = 733;
/// Move-VM op `0x40` (`0x80023F3C`): the libgpu `MoveImage` `FUN_80058490`,
/// whose queue waits the copy out on the GPU's status. With the GPU's DMA
/// timed as PCSX-Redux times it, a call runs `3833` cycles, seventy status
/// polls among them, on every one of the six `conc2`'s strip part makes a
/// frame (`retail-exec frame-cost --interrupts --pad-exchange --gpu-dma
/// --calls --funcs 80058490`); `1380` are the CPU's own.
const MOVE_IMAGE_CYCLES: i64 = 3_833;
/// What one libgpu transfer waits on the GPU past its own cycles, on that
/// timing: `3833 - 1380`. A scroller's `StoreImage`, `MoveImage` and
/// `LoadImage` each take it. A cycler's upload takes it only when it is long
/// enough to go by DMA: `LoadImage`'s leaf sends `(w * h + 1) >> 5` blocks
/// of sixteen words and writes the rest to the port itself
/// (`0x80059C78..0x80059D9C`), so a sixteen-entry CLUT cell never waits.
/// `koin3`'s three wide cells do (`28855` cycles of recolour against `31308`
/// with the GPU's DMA timed) and its other eighteen do not.
const GPU_TRANSFER_WAIT_CYCLES: i64 = 2_453;
/// An attached light's tick `FUN_801E4470`, which draws from the tick: the
/// parent's position, the projection `FUN_800195A8` and the light pool
/// `FUN_801E3984`, whose sixteen fan and sixteen ring pieces cost `7930`
/// cycles and each full-width band above or below the rim `112` (one band
/// priced). `drake_castle_to_worldmap` reads `12108` a tick with the side
/// fill and no band, `jiji_field_door_hop` `12220` with one, `juui1_vortex`
/// `10465` with a script, two bands and no fill.
const LIGHT_CYCLES: i64 = 1_459 + 7_930 + 112;
/// The keyframe script `FUN_801E3E00` on a light that carries one (`+0x94`).
const LIGHT_SCRIPT_CYCLES: i64 = 848;
/// The sixteen side-fill quads `FUN_801E3894` links when the rim colour is
/// not black (`beq v0,zero` at `0x801E3D24`).
const LIGHT_SIDE_FILL_CYCLES: i64 = 2_719;
/// A light whose parent is hidden: the tick leaves at `0x801E44B8`.
const LIGHT_HIDDEN_CYCLES: i64 = 79;
/// The op-`0x49` subsystem actor `FUN_801F159C` with the name-entry screen
/// `FUN_801F03F0` open: the panel's glyphs and grid, `296` packets, built from
/// the tick (`95751` cycles on `op_town01` with the grid up). Retail's
/// `frame_cost` holds `147..149` through the screen, where the scene under it
/// draws nothing.
const NAME_ENTRY_CYCLES: i64 = 95_751;
/// The player's tick `FUN_801D1344` with the engaged bit `+0x10 & 0x80000`
/// up: the pad's locomotion (`0x801D0550..0x801D090C`) never runs, whether
/// or not a script walks him, and what is left is the fixed path and the
/// contact scan over the actor list (`0x801CF700..0x801CF898`). Least
/// squares over `25` library states under a script (`2421..4841` cycles,
/// `retail-exec actor-ticks`), where a player on the pad costs
/// [`TICK_PLAYER_STILL_CYCLES`] standing.
const TICK_PLAYER_LOCKED_CYCLES: i64 = 2_670;
const TICK_PLAYER_LOCKED_ACTOR_CYCLES: i64 = 15;
/// The locked player's tick outside its contact scan and its elevation
/// table, counted off the instructions it runs (`retail-exec frame-cost
/// --hist 801D1344` over `40` recorded cutscene states: `2184..2237`): the
/// handler's own blocks from `0x801D1344` (`886`) and the clip advance, the
/// pose and the floor sample it calls (`1313`).
const TICK_PLAYER_LOCKED_PATH_CYCLES: i64 = 886 + 1_313;
/// What a stair tile adds to it past the table itself: the lookup
/// `FUN_801D5630` around the walk (`70`) and the sampler's stair arm over its
/// flat one (`78`).
const TICK_PLAYER_STAIR_CYCLES: i64 = 70 + 78;
/// The contact scan `FUN_801CF754` outside its loop: the head
/// (`0x801CF754..0x801CF78C`) and the return.
pub(super) const CONTACT_SCAN_CYCLES: u32 = 33 + 4;

/// One actor of the contact scan `FUN_801CF754`, counted by the test it
/// leaves on: the flag test every actor takes (`0x801CF790..0x801CF7A0`,
/// `0x801CF89C`), the position arm - the live words under `+0x10 &
/// 0x01020000`, the tile record's otherwise - and the window's four compares,
/// low then high on each axis. A candidate inside all four is stored.
/// Returns the cycles and whether the scan stored it.
///
// REF: FUN_801CF754
pub(super) fn contact_scan_cycles(skipped: bool, direct: bool, dx: i32, dz: i32) -> (u32, bool) {
    use legaia_engine_field::contact_candidates::CULL_WINDOW as W;
    const EACH: u32 = 12 + 4;
    if skipped {
        return (EACH, false);
    }
    let position = 6 + if direct { 10 } else { 42 + 10 };
    let (tests, stored) = if dx <= -W {
        (13, false)
    } else if dx >= W {
        (13 + 6, false)
    } else if dz <= -W {
        (13 + 6 + 17, false)
    } else if dz >= W {
        (13 + 6 + 17 + 6, false)
    } else {
        (13 + 6 + 17 + 6 + 21, true)
    };
    (EACH + position + tests, stored)
}
const TICK_PLAYER_STILL_CYCLES: i64 = 5_071;
const TICK_PLAYER_MOVING_CYCLES: i64 = 31_115;
/// The player's tick with a direction on the pad, over the standing one: the
/// pad controller `FUN_801D01B0` walks its frame step two units at a time and
/// probes ahead of each sub-step. Counted on the interpreter (`retail-exec
/// frame-cost --calls --funcs 801D1344,801D01B0,801CFE4C,801CFC40`) over six
/// states of a PCSX-Redux film of `doman` under a held pad: the player's tick
/// is `17933..42829` cycles, `10452..32220` of them in `FUN_801CFE4C`.
///
/// A sub-step's own path is `198` cycles refused, about `225` with its store.
pub(super) const WALK_SUB_STEP_CYCLES: u32 = 198;
/// What a frame that moves the player adds behind the controller: the stores
/// of its nine sub-steps, the follow in `FUN_801D1BA0` and the settle
/// `FUN_801DB510` with its two contact probes (`7492..7660` cycles past the
/// sub-steps against `5055..5121` on a refused walk).
pub(super) const WALK_MOVED_CYCLES: u32 = 2_700;
/// The wall half of `FUN_801CFE4C` past its three contact probes: all three
/// points clear, and the point it leaves on.
pub(super) const WALL_PROBE_CLEAR_CYCLES: u32 = 404;
pub(super) const WALL_PROBE_HIT_CYCLES: [u32; 3] = [220, 312, 404];

/// One contact probe `FUN_801CFC40` at `p` against the frame's candidate
/// table (`FUN_801CF754`), each candidate its centre and whether its box is
/// the moving class's: `107` cycles with the table empty, and for each
/// candidate its position (the live words, or the tile record's of a placed
/// object) and the box's four edge tests up to the first it fails
/// (`0x801CFCD8..0x801CFE1C`).
pub(super) fn contact_probe_cycles(p: (i32, i32), candidates: &[((i32, i32), bool)]) -> u32 {
    let table: u32 = candidates
        .iter()
        .map(|&((cx, cz), moving)| {
            let half = if moving { 40 } else { 80 };
            let edges = if p.0 >= cx + half {
                0
            } else if p.0 <= cx - half {
                10
            } else if p.1 >= cz + half {
                32
            } else {
                42
            };
            (if moving { 53 } else { 96 }) + edges
        })
        .sum();
    107 + if candidates.is_empty() { 0 } else { 4 + table }
}
const TICK_SYSTEM_CYCLES: i64 =
    TICK_SYSTEM_SCRIPT_CYCLES + TICK_EMITTER_MEAN_CYCLES + TICK_PAGER_MEAN_CYCLES + 109 + 109 + 39;
/// The ambient emitter's tick `FUN_801D6058`: its mean over the cost states,
/// and by its gate `_DAT_8007B854` (`0x801D608C`): `110` cycles with it down
/// (`24` of `66` talk states), else a mean `6751` over the other `42`, which
/// only the frame ahead of the emitter's first tick pays.
const TICK_EMITTER_MEAN_CYCLES: i64 = 4_245;
const TICK_EMITTER_OFF_CYCLES: u32 = 110;
const TICK_EMITTER_ON_CYCLES: u32 = 6_751;
/// The pager's tick `FUN_801D84D0` in the system actors' sum: its mean over
/// the cost states, some of which hold a box up. On a frame its box is
/// priced ([`FieldFrameFeatures::box_drawn`]), the sum carries its idle call
/// instead, `971` cycles (`retail-exec actor-ticks` on
/// `jouind_field_card_boot` and `bylon_field_door_hop`: the head's tests and
/// the return, `936` inside the call), and the box adds what it draws.
const TICK_PAGER_MEAN_CYCLES: i64 = 3_109;
const TICK_PAGER_IDLE_CYCLES: i64 = 971;

/// From the frame driver's entry `0x80016444` to the first list walk
/// (`177`), and the idle nodes the first walk passes ahead of the scripts:
/// `FUN_8002504C` (`39`), `FUN_80036D80` (`393`) and `FUN_801E76D4` (`107`).
const TICK_HEAD_CYCLES: i64 = 177 + 39 + 393 + 107;

/// The cycles a frame spends before its first script record ticks: the
/// driver's head, the player, the pager, the ambient emitter (`standing`,
/// [`standing_system_tick_cycles`]), the system script and the morph-weight
/// actors, which a cutscene links ahead of the records.
///
/// A record's op runs that far into its frame. `retail-exec marks` stamps the
/// clip starter `FUN_8003D53C` at `27757` cycles in `garmel`'s pre-Zeto
/// record, `30294` and `29084` in the two lines of his defeat and `9798` in
/// `noaru` `P2[31]`, the ops ahead of it in the record included.
///
/// REF: FUN_80016444, FUN_8002519C, FUN_8003D53C
pub(super) fn cycles_before_records(f: &FieldFrameFeatures, standing: u32) -> i64 {
    let n = i64::from;
    TICK_HEAD_CYCLES
        + TICK_PLAYER_LOCKED_PATH_CYCLES
        + n(f.contact_scan_cycles.unwrap_or(0))
        + if f.floor_scan_cycles > 0 {
            TICK_PLAYER_STAIR_CYCLES + n(f.floor_scan_cycles)
        } else {
            0
        }
        + n(standing)
        + SYSTEM_TICK_LOCKED_CYCLES
        + n(f.morph_weight_actors) * MORPH_WEIGHT_ACTOR_CYCLES
        + n(f.morph_weight_rest_vertices) * MORPH_WEIGHT_COPY_CYCLES
        + n(f.morph_weight_deltas) * MORPH_VERTEX_CYCLES
}

/// One script actor's tick `FUN_8003BC08` by its arms, without its floor
/// sample's table scan ([`World::field_floor_scan_cycles`](super::World))
/// or a script running on it.
///
/// The figures are the paths' own (`retail-exec actor-ticks` over `66` talk
/// states, the height arms at their modal cost). The visibility cull at the head
/// (`jal 0x801D79E8` at `0x8003BC34`) returns from the first test the actor
/// fails, a rung of [`CULLED_TICK_CYCLES`] each, and ends the height arm.
/// Past it the actor holds its height (`+0x10 & 0x20000000`), samples the
/// floor (`0x20200`, or a scene that allows a save) or does neither. What
/// its clip and its motion program add is [`TickClip`]'s.
pub(super) fn script_actor_tick_cycles(arm: TickHeightArm, clip: TickClip) -> u32 {
    let height = match arm {
        TickHeightArm::Culled(test) => CULLED_TICK_CYCLES[test.min(7)],
        TickHeightArm::Bare => 371,
        TickHeightArm::Held => 360,
        TickHeightArm::Sampled => 573,
    };
    height
        + match clip {
            TickClip::None => 0,
            TickClip::Object => 148,
            TickClip::IdleNpc => 160,
            TickClip::Npc => 265,
            TickClip::Advance => 245,
        }
}

/// One tick of an actor's motion program `FUN_80038158` (`0x8003BD98`), by
/// the op it stands on: `None` where the head's gates return before the
/// first op (`0x80038188..0x800381F4`). Each is the op's mean call over the
/// cost states and the film states (`retail-exec frame-cost --calls` with
/// the op byte marked at `0x80038308`, `750` calls): `111` gated, `263`
/// waiting (sd `34`), `520` in a wander (sd `125`), `316` in a facing ramp.
/// The other ops are too few to part and take their pooled mean. The call
/// is `4` more.
pub(super) fn motion_program_tick_cycles(op: Option<u8>) -> u32 {
    4 + match op {
        None => 111,
        Some(0x05) => 263,
        Some(0x18) => 520,
        Some(0x04) => 316,
        Some(0x03 | 0x19 | 0x20) => 459,
        Some(_) => 560,
    }
}

/// A culled actor's tick by the cull test it fails first: the region box's
/// four, then the window's.
const CULLED_TICK_CYCLES: [u32; 8] = [245, 258, 271, 284, 300, 313, 326, 341];

/// What a script actor's tick runs past its height arm: the motion program
/// (`+0x80`, `FUN_80038158` at `0x8003BD98`) and the clip advance
/// (`FUN_800204F8`, `0x8003BDA0..0x8003BDC4`). Each adds its class's mean
/// over the same talk states, less the height arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TickClip {
    /// No clip (`+0x5C` zero) and `+0x10 & 0x1000` down.
    None,
    /// A bound or window object holding one (`344` entries, sd `28`).
    Object,
    /// A placement holding one with `+0x10 & 0x0100_0000` raised (`358`,
    /// sd `38`).
    IdleNpc,
    /// Any other placement holding one (`1120`, sd `155`: the clip's wraps
    /// and the motion program's steps).
    Npc,
    /// No clip, `+0x10 & 0x1000` raised (`297`, sd `107`).
    Advance,
}

/// The height arm a script actor's tick takes ([`script_actor_tick_cycles`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TickHeightArm {
    /// Culled, on the test of this index
    /// ([`field_actor_cull_test`](super::field_npc_cull::field_actor_cull_test)).
    Culled(usize),
    Bare,
    Held,
    Sampled,
}

/// The ambient emitter's tick and the pager's idle call: with its gate up,
/// the time of the tick it ran (`ran`, [`ElementFrame::emitter_cycles`]), and
/// its mean ahead of the first.
///
/// [`ElementFrame::emitter_cycles`]: super::ElementFrame::emitter_cycles
pub(super) fn standing_system_tick_cycles(emitter_up: bool, ran: Option<u32>) -> u32 {
    TICK_PAGER_IDLE_CYCLES as u32
        + if emitter_up {
            ran.unwrap_or(TICK_EMITTER_ON_CYCLES)
        } else {
            TICK_EMITTER_OFF_CYCLES
        }
}
const TICK_SYSTEM_SCRIPT_CYCLES: i64 = 4_452;
/// The system script's tick `FUN_801DA51C` by the ops its frame runs: the
/// tick around the runner, a field-VM op, and what an op addressed to another
/// actor adds. Least squares over the `121` cost states that tick it
/// (`retail-exec actor-ticks`, `472..19687` cycles, against the port's count
/// of the same frame): `rms` `706` cycles, where the mean alone leaves
/// `4063`.
const SYSTEM_TICK_CYCLES: i64 = 1197;
/// The same tick with the player engaged: `FUN_801DA51C` leaves ahead of the
/// runner. The median of `27` library states under a script (`472..979`, and
/// `1203..1416` on four).
const SYSTEM_TICK_LOCKED_CYCLES: i64 = 690;
const SYSTEM_OP_CYCLES: i64 = 200;
const SYSTEM_ADDRESSED_OP_CYCLES: i64 = 147;
const TICK_SPRITE_PART_CYCLES: i64 = 1_475;
/// A sprite part's tick split by its move-VM call, under
/// [`WorldToggles::field_cost_sprite_vm`](super::WorldToggles::field_cost_sprite_vm):
/// the part tick `FUN_80021DF4` with its wait holding the VM shut
/// (`bgez` at `0x80022B9C`) runs `888..891` cycles (`retail-exec
/// actor-ticks`: `map02_field_door_hop`'s eighteen, `garmel`'s and
/// `map03`'s waiting sparks), and the dispatch loop `FUN_80023070` costs
/// `120` a pass of its fetch at `0x800230B0`, the call's entry and exit
/// folded in (`retail-exec frame-cost --marks 80023070,800230B0,80024164`:
/// `uru2` `37695` cycles over `308` passes, `jagaroom` `9846` over `82`,
/// `map03` `2937` over `25`, `garmel` `1714` over `14`). The flat
/// [`TICK_SPRITE_PART_CYCLES`] was `uru2`'s mean, whose parts run four
/// passes a tick; `garmel`'s sparks run none.
const TICK_SPRITE_PART_WAIT_CYCLES: i64 = 888;
const MOVE_VM_PASS_CYCLES: i64 = 120;
/// A default-arm part's tick (draw kind `4`, `+0x9E & 0x6000` clear):
/// `782..894` over `kor5` `P2[5]`'s and `rugi` `P2[72]`'s rings
/// (`retail-exec actor-ticks`).
const TICK_DEFAULT_ARM_PART_CYCLES: i64 = 870;
const TICK_PART_CYCLES: i64 = 2_243;
/// A cycler part's tick beside its recolour `FUN_80019D50`: `517..520`
/// cycles with its wait holding the move VM shut and `12` more and its call
/// on a tick that enters it (`retail-exec actor-ticks` less `frame-cost
/// --calls --funcs 80019D50,80023070`, on sixty parts of `korb3`, `kor5`,
/// `taiku`, `koin1b` and `doman` film states). [`TICK_PART_CYCLES`] is the
/// class mean the uploads' own terms were first set beside.
const TICK_CYCLER_PART_WAIT_CYCLES: i64 = 520;
const TICK_CYCLER_PART_VM_CYCLES: i64 = 12;
/// A plain part's tick (no draw kind, sub-mode `0`) split as a sprite
/// part's is, under
/// [`WorldToggles::field_cost_plain_part_vm`](super::WorldToggles::field_cost_plain_part_vm):
/// `uru` `P2[34]`'s three op-`4C 60` spawners cost `838` cycles a tick
/// waiting and `3515` on the tick that seats a child, their three
/// companions `1016` with a VM call of `312` (`retail-exec actor-ticks` and
/// `frame-cost --calls --funcs 80023070` on the walk-film states at vsyncs
/// `722` and `790`, `captures/film-retail/_w81-s3/uru_p2_34_states`). The
/// one mean, [`TICK_PLAIN_PART_CYCLES`], holds the spawning ticks of the
/// states it was read off.
const TICK_PLAIN_PART_WAIT_CYCLES: i64 = 838;
/// A part's tick with its VM entered, less the call: `1016 - 312`.
const TICK_PLAIN_PART_VM_CYCLES: i64 = 704;
/// What seating an op-`0x25` child costs without its first run: the call of
/// `FUN_80021B04` is `2341` cycles in `uru_p2_34` round a move-VM call of
/// `1079`, and `1960` in `attack_wall` round one of `722`
/// (`retail-exec frame-cost --calls`), `1262` and `1238` of its own.
const PART_CHILD_SEAT_CYCLES: u32 = 1_250;

/// What an op-`0x25` child whose first run dispatched `vm_cycles` adds to
/// the tick that seats it.
///
/// REF: FUN_80021B04
pub(super) fn part_child_spawn_cycles(vm_cycles: u32) -> u32 {
    PART_CHILD_SEAT_CYCLES + legaia_engine_vm::move_vm::VM_CALL_CYCLES + vm_cycles
}

/// A morph-weight actor's tick `FUN_8002174C` (`4C D8`): its own path and
/// the blend's call (`230` cycles), the rest-pose copy (`38` a vertex,
/// `lwl` / `lwr` + `swl` / `swr` at `0x80021794..0x8002180C`) and each
/// delta through the GTE blend `FUN_8005B038` (`61`, the morph stage's
/// figure). Counted off `jagaroom_field_door_hop`'s six flesh-wall actors on
/// the interpreter (`retail-exec frame-cost --hist 8002174C`: `580`
/// vertices, `58800` cycles against the `59010` the tick pass spends on
/// them), which the model priced as plain parts.
const MORPH_WEIGHT_ACTOR_CYCLES: i64 = 230;
const MORPH_WEIGHT_COPY_CYCLES: i64 = 38;

/// The field party HUD's panel (`FUN_801D0D38`) on a frame it is built:
/// the routine's own path, a column per member and each digit the column's
/// number draws print (`FUN_80034B78`, five numbers a column: level, HP,
/// HP max, MP, MP max). Measured on the interpreter
/// (`retail-exec frame-cost --funcs 801D0D38`) over the `41` library field
/// states that build it: one member `12688` cycles, three `33107..38239`,
/// each state within `200` cycles of the three terms. The suppress and
/// countdown arms (`214` cycles) stay in the player's tick.
const HUD_PANEL_CYCLES: i64 = 2_501;

/// The dialogue reading box, drawn by the pager's actor tick `FUN_801D84D0`
/// on every frame a box is up, counted by code block on the interpreter
/// (`retail-exec frame-cost --hist 801D84D0`) over film states of
/// `attack_wall`, `uru_p2_34`, `urudre2_jette`, `korb3_p2_2` and
/// `songi_pre`: pages at rest of two and three rows and pages still typing:
///
/// - the skin emitter `FUN_8002C69C` with its nine-patch and links is `6248`
///   on every framed box (`36` packets), and the pager's own path `381` over
///   the idle call the tick passes already hold;
/// - the row printer `FUN_80036888` walks every byte of a row (`77`), prints
///   a shown one (`93`, `60` of them its placement and its advance) and links
///   a packet for one that is no blank (`69` more), and passes over one the
///   typewriter has not shown (`10`): `239`, `170` and `87` a byte in all,
///   `290` a row, and `250` once any byte is shown;
/// - a page still typing takes the typewriter `FUN_80036044` once more over
///   its row, `300` and `52` a byte (`737`, `989` and `1461` cycles at
///   `9`, `15` and `22`);
/// - the page mark `FUN_8002B994` is `287..309`.
///
/// The frame a page's first byte is due draws the row with none shown and
/// leaves the typewriter for the next (`attack_wall` at vsync `1188`: `9833`
/// cycles, then `11980`). Between two rows the page stands at the finished
/// ones: the call that finds a row's end still walks it, a short row's hold
/// types nothing, and the next row is not printed until its first byte is
/// due (`korb3_p2_2` at vsyncs `702` and `741`).
///
/// A whole three-row page is `20000..23000` cycles, about ten hblanks, which
/// a light scene's frame carries across the `263`-hblank rung. Frameless
/// text (frame word `1`, the opening's title cards) draws no skin: the pager
/// branches over the emitter's call, so the box is priced without
/// [`BOX_SKIN_CYCLES`] ([`FieldFrameFeatures::box_unframed`]).
///
/// REF: FUN_801D84D0, FUN_80036888, FUN_80036044
const BOX_SKIN_CYCLES: i64 = 6_248;
const BOX_PAGER_CYCLES: i64 = 381;
const BOX_ROW_CYCLES: i64 = 290;
const BOX_SHOWN_CYCLES: i64 = 250;
const BOX_GLYPH_CYCLES: i64 = 239;
const BOX_SPACE_CYCLES: i64 = 170;
const BOX_HIDDEN_GLYPH_CYCLES: i64 = 87;
const BOX_TYPING_CYCLES: i64 = 300;
const BOX_TYPING_BYTE_CYCLES: i64 = 52;
const BOX_MARK_CYCLES: i64 = 290;

/// A side tile of the box's border, one a side for each started `16` lines of
/// the centre rect, and the two quads of its fill, which a rect folded to no
/// height drops: the skin emitter `FUN_8002C69C` costs `6197` cycles on the
/// recompiler's clock at three rows (`42` lines), `5825` folded to `21`,
/// `5453` at `5` and `4570` at none (`retail-exec frame-cost --calls --funcs
/// 8002C69C,801D84D0` over the fold behind `uru` `P2[32]`'s box at vsync
/// `1377`).
const BOX_SIDE_TILE_CYCLES: i64 = 186;
const BOX_FILL_CYCLES: i64 = 511;
/// The pager around a folding box's emitter, over its idle call.
const BOX_FOLD_PAGER_CYCLES: i64 = -38;
/// What the pager's call on the rest behind a box spares of its idle call:
/// it returns ahead of its dispatch (`457` cycles against `937`).
const PAGER_REST_SAVED_CYCLES: i64 = 480;

/// What a closed box's fold adds to the pager's tick at collapse `ramp`: the
/// skin alone, on a centre rect three rows tall less the ramp's share.
fn box_fold_cycles(ramp: i64) -> i64 {
    use legaia_engine_dialog::dialog_window::WINDOW_ROWS;
    let full = WINDOW_ROWS as i64 * 0xF - 3;
    let height = (full * (0x1000 - ramp)) >> 12;
    let tiles = |h: i64| h.div_euclid(16) + i64::from(h % 16 != 0);
    BOX_SKIN_CYCLES + BOX_FOLD_PAGER_CYCLES
        - 2 * (tiles(full) - tiles(height)) * BOX_SIDE_TILE_CYCLES
        - if height == 0 { BOX_FILL_CYCLES } else { 0 }
}

/// What the dialogue box adds to the pager's tick.
fn box_cycles(f: &FieldFrameFeatures) -> i64 {
    let n = i64::from;
    if f.box_drawn == 0 {
        return if f.pager_resting {
            -PAGER_REST_SAVED_CYCLES
        } else {
            0
        };
    }
    if f.box_fold_ramp > 0 && !f.box_unframed {
        return box_fold_cycles(n(f.box_fold_ramp));
    }
    let first = f.box_typing && f.box_glyphs <= 1;
    let (glyphs, hidden) = if first {
        (0, n(f.box_hidden_glyphs) + n(f.box_glyphs))
    } else {
        (n(f.box_glyphs), n(f.box_hidden_glyphs))
    };
    let spaces = n(f.box_spaces);
    (if f.box_unframed { 0 } else { BOX_SKIN_CYCLES })
        + BOX_PAGER_CYCLES
        + n(f.box_rows) * BOX_ROW_CYCLES
        + if glyphs > 0 { BOX_SHOWN_CYCLES } else { 0 }
        + glyphs * BOX_GLYPH_CYCLES
        + spaces * BOX_SPACE_CYCLES
        + if f.box_typing {
            hidden * BOX_HIDDEN_GLYPH_CYCLES
        } else {
            0
        }
        + match f.box_walked {
            Some(0) => 0,
            Some(bytes) => BOX_TYPING_CYCLES + n(bytes) * BOX_TYPING_BYTE_CYCLES,
            None if f.box_typing && !first => {
                BOX_TYPING_CYCLES + (glyphs + spaces + hidden) * BOX_TYPING_BYTE_CYCLES
            }
            None => 0,
        }
        + if f.box_mark { BOX_MARK_CYCLES } else { 0 }
}
/// The option picker's rows and glyphs, fitted beside its skin over the
/// library's prompts.
const PICKER_ROW_CYCLES: i64 = 1_077;
const PICKER_GLYPH_CYCLES: i64 = 232;
/// The option picker beside the box: its frame's emitter call (`34` packets
/// on a two-row picker, `189` cycles each, a border tile more a side for
/// each row past the second) and the pager's own path around it. Read off
/// `bylon` `P2[17]`'s state at vsync `4080` (`retail-exec frame-cost
/// --calls`): `5926` cycles in the emitter, and `2989` in the pager's own
/// path where a page at rest takes `1679`. Its rows go through the box's
/// row printer ([`BOX_ROW_CYCLES`], [`BOX_GLYPH_CYCLES`]).
const PICKER_SKIN_CYCLES: i64 = 5_926;
const PICKER_SKIN_ROW_CYCLES: i64 = 6_304 - PICKER_SKIN_CYCLES;
const PICKER_PAGER_CYCLES: i64 = 2_989 - 1_679;
const HUD_MEMBER_CYCLES: i64 = 6_565;

/// The narration crawl's roller `FUN_80037174`, an actor tick on every frame
/// a crawl is up. Each pass walks the retired pages a byte at a time to find
/// its first live one (`0x800374F8..0x80037540`: `10` instructions and a
/// load a byte, `12` and a load a page, so `21` and `4` over a `21`-cycle
/// byte), then draws every text slot: the width measure `FUN_80035F04`, the
/// row printer `FUN_80036888` and a second byte walk of the page. Measured
/// on the interpreter (`retail-exec actor-ticks`) over the `27` states of a
/// PCSX-Redux film of `ropeway` `P2[31]`'s fourteen-page crawl
/// (`ropeway_field_route_walk`, vsyncs `1500..2850` every `50`): less the
/// exact walk past the retired pages, the pass fits `285` cycles, `3808` a
/// drawn line and `323` a byte of its page within `1300` cycles but one
/// state (`8909` over, a line-step frame); the full crawl is `106000`
/// cycles, `49` hblanks.
const CRAWL_PASS_CYCLES: i64 = 285;
const CRAWL_LINE_CYCLES: i64 = 3_808;
const CRAWL_LINE_BYTE_CYCLES: i64 = 323;
const CRAWL_RETIRED_PAGE_CYCLES: i64 = 4;
const CRAWL_RETIRED_BYTE_CYCLES: i64 = 21;
const HUD_DIGIT_CYCLES: i64 = 330;

/// A cell of the kingdom overworld's ground window (`FUN_801F89B8`): the
/// cell loop's `RTPT` of the cell's two new corners and its screen tests
/// (`0x801F8B28..0x801F8C60`, `79` instructions), then the link or the drop
/// each cell's projection takes. Measured on the interpreter
/// (`retail-exec frame-cost --funcs 801F89B8`) over the library's
/// overworld states: `292.4..315.7` cycles a cell (`map01` `216.1` hblanks
/// over its `1584`-cell window, `map03` `224.7`, the credits' walk-away
/// `388.3` over `2850`), mean `300`.
const OVERWORLD_GROUND_CELL_CYCLES: i64 = 300;

/// A cell of the overworld's ground window by the path `FUN_801F89B8` takes
/// on it, in PCSX-Redux cycles counted off the disassembly
/// (`0x801F8B28..0x801F8E74`). `prev` holds the cell's two corners on the
/// column before (row `r`, row `r + 1`) and `new` the two it transforms, each
/// the screen pair after the curvature table's bend and `SZ`. The tests run in
/// order - every corner under the screen, left of it, right of it, the first
/// new corner nearer than `0x40`, both windings of the bent corners - and the
/// cell that passes them links under the depth cue past `0x5000` and the
/// deepest corner's bucket. The flag is whether the cell links its quad.
pub(super) fn overworld_ground_cell_cycles(
    prev: [(i32, i32, i32); 2],
    new: [(i32, i32, i32); 2],
) -> (i64, bool) {
    /// The loop's head, the transform and the first edge's first corner.
    const HEAD: i64 = 170;
    /// The step to the next column.
    const TAIL: i64 = 22;
    // The order each edge test reads the corners in.
    let c = [new[0], new[1], prev[0], prev[1]];
    let mut cycles = HEAD;
    // An edge's set-up and first corner (the head holds the first edge's),
    // then `4` a further corner, and `4` to leave once every one is outside.
    for (edge, set_up) in [(0, 0), (1, 20), (2, 10)] {
        let outside = |&&(x, y, _): &&(i32, i32, i32)| match edge {
            0 => y >= 0xF0,
            1 => x <= 0,
            _ => x >= 0x140,
        };
        let held = c.iter().take_while(outside).count() as i64;
        cycles += set_up + 4 * held;
        if held == 4 {
            return (cycles + TAIL, false);
        }
    }
    cycles += 10;
    if new[0].2 < 0x40 {
        return (cycles + TAIL, false);
    }
    let nclip = |a: (i32, i32, i32), b: (i32, i32, i32), d: (i32, i32, i32)| {
        i64::from(a.0) * i64::from(b.1 - d.1)
            + i64::from(b.0) * i64::from(d.1 - a.1)
            + i64::from(d.0) * i64::from(a.1 - b.1)
    };
    cycles += 25;
    if nclip(new[0], new[1], prev[1]) <= 0 {
        cycles += 6;
    } else {
        cycles += 25;
        if nclip(new[0], prev[0], prev[1]) < 0 {
            return (cycles + 4 + TAIL, false);
        }
    }
    // The packet: the cue's clamp and each corner past the deepest so far.
    cycles += 115 + if new[0].2 <= 0x5000 { 2 } else { 0 };
    let mut top = prev[0].2;
    for z in [new[0].2, new[1].2, prev[1].2] {
        if z > top {
            top = z;
            cycles += 2;
        }
    }
    (cycles + TAIL, true)
}
/// A row of it: the first two corners' transform (`0x801F8A48..0x801F8B24`)
/// and the row's step (`0x801F8E78..0x801F8E8C`), then the emitter's own
/// entry and return.
const OVERWORLD_GROUND_ROW_CYCLES: i64 = 138;
const OVERWORLD_GROUND_FIXED_CYCLES: i64 = 122;

/// What a drawn overworld cell costs past the field's drawn cell: the depth
/// cue it takes off its own view depth (`0x801F71F8..0x801F7220`).
const OVERWORLD_CELL_CUE_CYCLES: i64 = 26;
/// The sweep outside its cells: the prologue, the window clamp and the
/// camera and light matrices around the loop.
const OVERWORLD_SWEEP_FIXED_CYCLES: i64 = 3_979;
/// A primitive group's bank pick on the overworld over the field's: the
/// curvature table's pointer loaded and stored (`0x800435E8..0x80043600`
/// against `0x800435D4..0x800435E4`).
const OVERWORLD_GROUP_EXTRA_CYCLES: i64 = 6;

/// A kingdom overworld's decoration draw (`FUN_801F69D8`): a drawn cell's own
/// path past the loop's test (`363` cycles, `0x801F6ED8..0x801F7230`), and
/// its dispatcher draw and primitives through PROT 0901's leaf bank, which
/// cost more than the field's: `1115` a draw and `224` a primitive over the
/// library's six overworld states (`retail-exec frame-cost --hist 801F69D8`,
/// each within `10` hblanks).
const OVERWORLD_DRAWN_CELL_CYCLES: i64 = 363;
const OVERWORLD_DRAW_CYCLES: i64 = 1_115;
const OVERWORLD_PRIM_CYCLES: i64 = 224;
/// A model's primitive through PROT 0901's leaf bank on a kingdom overworld
/// (the actor draw walk `FUN_8001ADA4`): the player's `380`-primitive model
/// costs `109071..110612` cycles on the walked overworld states
/// (`retail-exec actor-draws`), its draw, objects and groups at the field's
/// prices and `244` a primitive.
const OVERWORLD_ACTOR_PRIM_CYCLES: i64 = 244;

/// Which CPU a field frame is priced on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CostClock {
    /// PCSX-Redux's interpreter: two cycles an instruction, one an access.
    #[default]
    Interpreter,
    /// PCSX-Redux's recompiler ([`recompiler_saved_cycles`]).
    Recompiler,
    /// The R3000 as Mednafen models it ([`super::field_console`]).
    Console,
}

impl CostClock {
    /// Where a frame's time starts in its vsync ([`VSYNC_RETURN_OFFSET_X100`]).
    pub fn vsync_return_offset_x100(self) -> i64 {
        match self {
            Self::Console => fc::VSYNC_RETURN_OFFSET_X100,
            _ => VSYNC_RETURN_OFFSET_X100,
        }
    }
}

/// The interrupts a field frame's time takes on PCSX-Redux's interpreter, in
/// hblanks x 100, by the vblanks the time spans: none, one, two. A vblank
/// lands in the frame's time whole or not at all, so the time steps by the
/// interrupt's cost as it crosses each `263` hblanks, rather than growing a
/// share of one per hblank of work. Read as [`RECOMPILER_INTERRUPT_X100`] is:
/// over the same states each figure stands `0.3..0.5` hblanks above the
/// recompiler's. A third vblank adds its handler (`11` hblanks).
const FRAME_INTERRUPT_X100: [i64; 3] = [290, 1445, 2625];
const VBLANK_HANDLER_X100: i64 = 1100;
/// [`FRAME_INTERRUPT_X100`] on the recompiler's clock
/// ([`recompiler_saved_cycles`]): the ring sample `retail-exec frame-cost
/// --recompiler-clock` reads with the interrupts, the pad exchange and the
/// GPU's DMA taken, less the one it reads with none, over the quiet frames
/// of `160` states. A vblank adds `11.6` hblanks and the second costs what
/// the first does; the rest is the DMA completions'.
const RECOMPILER_INTERRUPT_X100: [i64; 3] = [260, 1420, 2580];

/// The interrupt time by the vblanks a frame's time spans, on each clock.
fn interrupt_by_vblanks_x100(n: i64, clock: CostClock) -> i64 {
    let (table, handler) = match clock {
        CostClock::Recompiler => (&RECOMPILER_INTERRUPT_X100, VBLANK_HANDLER_X100),
        CostClock::Interpreter => (&FRAME_INTERRUPT_X100, VBLANK_HANDLER_X100),
        CostClock::Console => (&fc::INTERRUPT_X100, fc::VBLANK_X100),
    };
    match n {
        0..=2 => table[n as usize],
        _ => table[2] + (n - 2) * handler,
    }
}

/// What one vblank adds to a frame's interrupt time, in hblanks x 100.
pub(super) fn vblank_interrupt_x100(clock: CostClock) -> i64 {
    interrupt_by_vblanks_x100(1, clock) - interrupt_by_vblanks_x100(0, clock)
}

/// The cycles PCSX-Redux's recompiler leaves off the frame `f` describes.
///
/// Every per-unit figure in this module is on the interpreter's clock: two
/// cycles an instruction and one a data access. The recompiler, which the
/// walk films run on, charges no access whose base register it knows as a
/// constant in the block it is compiling (`recompileLoad`, `recSW`), so a
/// routine that reads globals through `lui` costs less there and a leaf that
/// walks pointers costs the same. Each saving is one path's cycles on the
/// two clocks (`retail-exec field-units` and `frame-cost`, with and without
/// `--recompiler-clock`).
fn recompiler_saved_cycles(f: &FieldFrameFeatures) -> i64 {
    let n = |v: u32| i64::from(v);
    let drawn = n(f.decoration_draws);
    let boxed = (n(f.decoration_box_cells) - drawn).max(0);
    let outside = (n(f.decoration_loop_cells) - n(f.decoration_box_cells)).max(0);
    // The box test loads a corner bound through `lui` ahead of each of its
    // four compares, so a cell saves one an executed compare: five with the
    // test's tail in the box, one to four outside it by the test that drops
    // it, `17` a drawn cell.
    let decoration = 87
        + boxed * 5
        + f.decoration_outside_compares
            .map_or(outside * 29 / 10, i64::from)
        + drawn * 17;
    let ground = 20;
    let fog = n(f.fog_walked) * (16 + 2 * 9);
    let objects = n(f.npc_objects)
        + f.player
            .filter(|_| !f.player_near_rejected && !f.player_scale0)
            .map_or(0, |m| i64::from(m.objects));
    // A dispatcher call saves `10` (`FUN_80043390`) and `1` more with
    // normals, a model object `3` (`0x8001BC04..0x8001BC10`) and `8` more on
    // a blended clip (`FUN_8001BE80`, `FUN_8001D088`), a model's entry
    // `12`, a drop shadow `12`, a static entry `3` and a default-arm build
    // `FUN_80028158` `14` and its table reads.
    let models = n(f.npc_models) + i64::from(f.player.is_some());
    let actors = objects * 13
        + n(f.blended_objects) * 8
        + models * 12
        + n(f.model_shadows) * 12
        + n(f.placed_draws) * 3
        + n(f.placed_objects) * 10
        + n(f.mesh_part_paths) * 13
        // A sprite part's entry, matrix and dispatcher draw; a default arm's
        // the same beside its build's columns; a keyframe sheet's dispatcher
        // draw and object pass, its part the renderer's set-up.
        + n(f.sprite_parts) * 14
        + n(f.sprite_sheets_pathed) * 13
        + n(f.sprite_sheet_pathed_parts) * 10
        + n(f.default_arm_saved_columns)
        + n(f.clut_walkers)
        + n(f.clut_walkers_fired) * 75;
    // The tick handlers: the player's, a script actor's, the system
    // script's, the pager's, a part's, a cycler's recolour `FUN_80019D50`
    // and an image move's `MoveImage`.
    // Every actor the pass ticks reads its cull window and its own words
    // (`FUN_801D79E8` `4`, `FUN_8003BC08` `3`), a clip's tick `FUN_80019278`
    // `2`, and the ambient emitter's loop `180` while it is up.
    let tick = 64
        + f.tick_path_cycles
            .map_or(n(f.tick_actors) * 8, |(_, actors)| {
                n(actors) * 7 + n(f.npc_models) * 2
            })
        + if f.emitter_up { 180 } else { 0 }
        + 31
        + match (f.box_drawn, f.box_fold_ramp) {
            (0, _) => 34,
            (_, 0) => 336,
            // The emitter's `51` beside the idle call's.
            _ => 34 + 51,
        }
        + n(f.parts) * 5
        + n(f.cycler_parts) * 90
        + n(f.part_image_moves) * 75
        + n(f.lights_scripted) * 293
        + n(f.lights_filled) * 415
        + if f.hud_members > 0 { 440 } else { 0 };
    decoration + ground + fog + actors + tick
}

/// The interrupt time, in hblanks x 100, inside a field frame whose time
/// (interrupts in) is `total_x100`: [`frame_interrupt_x100`] read the other
/// way, by the vblanks the time spans. What a priced frame's own work is,
/// interrupts out, is `total - frame_interrupt_in_x100(total)`.
pub fn frame_interrupt_in_x100(total_x100: i64, clock: CostClock) -> i64 {
    interrupt_by_vblanks_x100((total_x100 / (263 * 100)).clamp(0, 8), clock)
}

/// The score calc's price of one note-on, on PCSX-Redux's scale: the
/// vblank handler runs `FUN_80062F98` every vsync (`8068` cycles a call
/// over its sequence slots and volume slides), and each note the vsync keys
/// adds a call of the note trigger `FUN_80066308` (`3413` cycles inclusive,
/// its voice scan `FUN_80066B00` among them) and the calc's own event path
/// and the flush's key-on (`FUN_80065BAC`): `4935` a note-on in all.
/// `retail-exec frame-cost --interrupts --calls` over sixteen field states,
/// `1805` frames, `786` note-ons: calc cycles `= 8068` a vsync `+ 4935` a
/// note-on, residual rms `1711` cycles a frame. The vsync's base is already
/// in [`FRAME_INTERRUPT_X100`] (the films' mean is `0.17` note-ons a
/// vsync, `0.39` hblanks); a burst is not: `korout`'s ten at once take a
/// `489`-hblank frame past the `0x1FE` rung.
///
/// Shared by the field and battle models: both frames run on the same
/// vblank handler.
pub const SCORE_NOTE_ON_CYCLES: i64 = 4_935;

/// The score calc's price of a channel volume or pan change (controls
/// `0x07` and `0x0A`), inclusive of its event decode `FUN_80063CEC`: the
/// controller dispatch `FUN_8006171C` hands it to `FUN_80060EBC` /
/// `FUN_80060F8C`, whose `FUN_8006861C` walks the voice records and re-mixes
/// every voice of the channel's program. On `koin1b` `P2[5]`'s section start
/// at vsync `3746` (walk-film state at vsync `3744`,
/// `captures/film-retail/_w80-s2x11/koin1b_p2_5_states`, `retail-exec
/// frame-cost --interrupts --calls --funcs 80062F98,80063CEC,...`) the calc
/// runs `99440` cycles against `7605` quiet, every cycle of the rise in one
/// decode or another: eight note-ons keying nine tones (`36659`), sixteen
/// such changes at `1957..3743` cycles each (`35812`, `2238` mean; the dear
/// ones re-mix more voices), three bends (`10971`), two note-offs (`3268`),
/// eight program changes (`2272`), two other controls (`1171`), the flush of
/// the vblank before's one key-on (`1134`) and the loop's own `548`.
pub const SCORE_MIX_CYCLES: i64 = 2_238;

/// The score calc's price of a pitch bend, inclusive of its decode
/// (`FUN_8006166C` into `FUN_80067C1C`, which re-pitches each voice of the
/// channel through `FUN_80067A1C`): `3353..4265` cycles on the same burst,
/// `3657` mean.
pub const SCORE_BEND_CYCLES: i64 = 3_657;

/// The score calc's price of a note-off (a note-off event or a note-on of
/// velocity zero), inclusive of its decode: the note handler `FUN_80061B24`
/// keys off every voice holding the key through `FUN_80067480`. `1726`
/// (two voices) and `1542` cycles on `koin1b` `P2[5]`'s burst, `1580` on
/// `ropeway` `P2[31]`'s vsync-`2238` state (`_w80-s3x8/ropeway_p2_31_states`):
/// `1616` mean.
pub const SCORE_NOTE_OFF_CYCLES: i64 = 1_616;

/// The score calc's price of a program change, inclusive of its decode
/// (`FUN_80061BF8`, `118` cycles of its own): `284` cycles each, all eight of
/// `koin1b` `P2[5]`'s section start.
pub const SCORE_PROGRAM_CYCLES: i64 = 284;

/// The score calc's price of a control change other than channel volume and
/// pan, inclusive of its decode (`FUN_8006171C`'s other arms store a value
/// and return): `413` and `758` cycles on `koin1b` `P2[5]`'s burst, `586`
/// mean.
pub const SCORE_CONTROL_CYCLES: i64 = 586;

/// The score calc's price of a note's second and later tones: the note
/// trigger `FUN_80066308` runs the allocation scan `FUN_80066B00` and the
/// key-on `FUN_80065978` once for each tone of the program that covers the
/// key (`0x800664F0..0x8006684C`). `koin1b` `P2[5]`'s burst keys nine tones
/// from eight notes; the two-tone note's trigger runs `6902` cycles against
/// `3844` for the seven one-tone ones (`3321..3999`), `3058` a tone more.
pub const SCORE_EXTRA_LAYER_CYCLES: i64 = 3_058;

/// What a voice record the score owns adds to the first calc behind a start
/// or a replay. `FUN_80026478` sets the sequence's volume twice, each walk
/// (`FUN_80067E9C`) flags every record the sequence owns, whichever track
/// keyed it, and the next calc's flush `FUN_80065BAC` writes each flagged
/// voice's attributes. `retail-exec frame-cost --recompiler-clock --interrupts
/// --calls` on the frame that re-attaches the slot reads that flush at
/// `21600` cycles for `16` records (`ropeway` `P2[31]`), `22585` for `18`
/// (`kor5` `P2[5]`) and `25885` for `21` (`garmel`'s rising Zeto), against
/// `5925..6085` with none flagged: `945` a record.
///
/// REF: FUN_80026478, FUN_80067E9C, FUN_80065BAC
pub const SCORE_REATTACH_FLUSH_CYCLES: i64 = 945;

/// The score calc's events of one vblank besides its note-ons, as the host's
/// sequencer counts them (`Sequencer::vsync_mixes` and the rest).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScoreEvents {
    /// Channel volume and pan changes ([`SCORE_MIX_CYCLES`]).
    pub mixes: u32,
    /// Pitch bends ([`SCORE_BEND_CYCLES`]).
    pub bends: u32,
    /// Note-offs ([`SCORE_NOTE_OFF_CYCLES`]).
    pub note_offs: u32,
    /// Program changes ([`SCORE_PROGRAM_CYCLES`]).
    pub programs: u32,
    /// Other control changes ([`SCORE_CONTROL_CYCLES`]).
    pub controls: u32,
    /// Tones keyed past each note-on's first ([`SCORE_EXTRA_LAYER_CYCLES`]).
    pub extra_layers: u32,
    /// Voice records a start or replay of the score re-levelled ahead of
    /// this calc ([`SCORE_REATTACH_FLUSH_CYCLES`]).
    pub reattached: u32,
    /// The cycles the note-ons' allocation scans spent on busy voices
    /// (`Sequencer::vsync_walks`).
    pub scan_cycles: u32,
    /// Voices the volume and pan changes re-mixed.
    pub remixed: u32,
    /// Voices the note-offs released.
    pub released: u32,
}

/// The score calc's prices on PCSX-Redux's recompiler, the core the films are
/// recorded on, by the path each event takes (`retail-exec frame-cost
/// --recompiler-clock --interrupts --calls` over the vblanks of 111 film
/// states). Every event adds `11` for the calc's own loop pass.
///
/// - `NOTE`: a one-tone note-on outside its voice scan (`2544`) and the scan
///   `FUN_80066B00` returning the first voice (`994`).
/// - `LAYER`: a further tone (`2084`) and its scan.
/// - The busy voices a scan passes are counted by path as it runs
///   ([`ScoreEvents::scan_cycles`]).
/// - `FLUSH`: a keyed voice in the next calc's flush `FUN_80065BAC`.
/// - `MIX`, `REMIXED`: a volume or pan change that matches no record, and
///   each record it re-mixes in `FUN_8006861C`.
/// - `BEND`: a pitch bend's mean (`3319..4207`).
/// - `NOTE_OFF`, `RELEASED`: a note-off, and each voice it releases.
///
/// REF: FUN_80062F98, FUN_80066308, FUN_80066B00, FUN_80065BAC, FUN_8006861C, FUN_80067480
mod recompiler_score {
    pub const NOTE: i64 = 2_544 + 994 + 11;
    pub const LAYER: i64 = 2_084 + 994;
    pub const FLUSH: i64 = 995;
    pub const MIX: i64 = 1_950 + 11;
    pub const REMIXED: i64 = 450;
    pub const BEND: i64 = 3_615 + 11;
    pub const NOTE_OFF: i64 = 1_365 + 11;
    pub const RELEASED: i64 = 160;
    pub const PROGRAM: i64 = 284 + 11;
    pub const CONTROL: i64 = 580 + 11;
}

/// The calc's cycles for a vblank's events besides its note-ons.
pub fn score_event_cycles(ev: ScoreEvents) -> u32 {
    (i64::from(ev.mixes) * SCORE_MIX_CYCLES
        + i64::from(ev.bends) * SCORE_BEND_CYCLES
        + i64::from(ev.note_offs) * SCORE_NOTE_OFF_CYCLES
        + i64::from(ev.programs) * SCORE_PROGRAM_CYCLES
        + i64::from(ev.controls) * SCORE_CONTROL_CYCLES
        + i64::from(ev.extra_layers) * SCORE_EXTRA_LAYER_CYCLES
        + i64::from(ev.reattached) * SCORE_REATTACH_FLUSH_CYCLES)
        .clamp(0, i64::from(u32::MAX)) as u32
}

/// [`score_event_cycles`] on the CPU `clock` names: by path on the
/// recompiler ([`recompiler_score`]), the interpreter's means elsewhere.
pub fn score_event_cycles_on(ev: ScoreEvents, clock: CostClock) -> u32 {
    use recompiler_score as r;
    if clock != CostClock::Recompiler {
        return score_event_cycles(ev);
    }
    let n = |v: u32| i64::from(v);
    (n(ev.mixes) * r::MIX
        + n(ev.remixed) * r::REMIXED
        + n(ev.bends) * r::BEND
        + n(ev.note_offs) * r::NOTE_OFF
        + n(ev.released) * r::RELEASED
        + n(ev.programs) * r::PROGRAM
        + n(ev.controls) * r::CONTROL
        + n(ev.extra_layers) * r::LAYER
        + n(ev.scan_cycles)
        + n(ev.reattached) * SCORE_REATTACH_FLUSH_CYCLES)
        .clamp(0, i64::from(u32::MAX)) as u32
}

/// The note-on's price split by the vblank that pays it. The calc keys the
/// note in its own vblank (the trigger `FUN_80066308`, the voice scan
/// `FUN_80066B00`); the flush `FUN_80065BAC` that writes the keyed voice to
/// the SPU runs at the head of the next vblank's calc, one
/// `SpuSetVoiceAttr` (`FUN_8006C048`) and one `_SpuAddrAlign`
/// (`FUN_80069EE0`) a flagged voice, the KON after them. On a `ropeway`
/// `P2[31]` film state at vsync `2234` (`retail-exec frame-cost
/// --interrupts --marks 80062F98,80066B00,8006C048`, recording
/// `_w80-s3x8/ropeway_p2_31_states`) the vblank that keys nine notes runs
/// the calc `44909` cycles against `9119` on a quiet one (`3977` a note),
/// and the next one `16591` against `7465`, nine attribute writes (`1014` a
/// note); the twelve-note vblank at vsync `2184` trails `13202` into the
/// next (`1015`). A frame whose time takes the keying vblank but not the
/// next (its flush falls in the pacer's wait) pays the first part only:
/// `ropeway`'s nine-note frame measures `505` hblanks against `488`.
pub const SCORE_KEY_ON_CYCLES: i64 = 3_977;
pub const SCORE_KEY_ON_FLUSH_CYCLES: i64 = 1_014;

/// What a note-on costs a PCSX-Redux film's frame past
/// [`SCORE_NOTE_ON_CYCLES`], the interpreter's price of its calls. Read off
/// the frame-cost films: each frame's measured time less the model's price,
/// less its film's median over frames that span no note, against the
/// note-ons of the vblanks the frame's time spans, rises `0.13` hblanks a
/// note (the median ratio over the frames with a burst). The vblank's other
/// score work (attribute events, layered voices, the flush) has prices of
/// its own; read without them, the same ratio is `0.43` and charges that
/// work twice. The films measure the whole
/// interrupt on the emulator's clock, as [`FRAME_INTERRUPT_X100`] is read,
/// so this is the same scale's share of a note that the profiled calls do
/// not see.
pub const SCORE_NOTE_ON_FILM_EXCESS_CYCLES: i64 = 280;

/// What the score's volume fade adds to one vblank's calc, in cycles:
/// `FUN_80062F98` runs `24551` cycles while `FUN_80062004`'s decrescendo is
/// up against `7625` after it (`retail-exec frame-cost --interrupts --calls`).
pub const SCORE_FADE_CYCLES: i64 = 24_551 - 7_625;

/// [`SCORE_FADE_CYCLES`] in hblanks x 100, charged once a vblank the frame's
/// time spans. The films agree where the work beside it is known: on `korb3`
/// `P2[2]` states saved on the film's own core (vsyncs `759..777`) retail's
/// one-vblank frames sample `19` hblanks over the interpreter's work inside
/// the fade and `10..11` past it. A median over whole films read `13.5`,
/// which carried the other work of the frames it was taken from.
///
/// REF: FUN_80062F98, FUN_80062004
pub const SCORE_FADE_X100: i64 = SCORE_FADE_CYCLES * 10_000 / CYCLES_PER_HBLANK_X100;

/// The vsyncs the score's volume fade runs from its arm: libsnd's
/// decrescendo over `v_time = deadline | 1` ticks by `vol`, the level the
/// arm hands `FUN_80062004` (`(level << 15) >> 16`). With `v_time` at or past
/// `vol` it steps the volume by one every `v_time / vol` ticks to the floor
/// (`korb3` `P2[2]`'s `121` over `107`: `107` vsyncs, `jouind` `P2[4]`'s
/// `321`: `321`); otherwise it steps `vol / v_time` a tick for `v_time`
/// ticks (`91`, `61`, `33` in the films' records).
pub fn score_fade_vsyncs(deadline: i32, vol: i32) -> u16 {
    let v_time = (deadline | 1).max(1);
    let vol = vol.max(1);
    let n = if v_time >= vol {
        vol * (v_time / vol)
    } else {
        v_time
    };
    n.clamp(0, i32::from(u16::MAX)) as u16
}

/// The vsyncs between two volume steps of the fade [`score_fade_vsyncs`]
/// counts, and what is left over them: `FUN_8006352C` steps the volume where
/// its tick count divides by `v_time / vol` (`0x800636E4..0x80063718`), and
/// on every tick where `v_time` is under `vol`.
///
/// REF: FUN_8006352C
pub fn score_fade_steps(deadline: i32, vol: i32) -> (u16, u16) {
    let v_time = (deadline | 1).max(1);
    let vol = vol.max(1);
    let period = (v_time / vol).max(1);
    let over = if v_time >= vol { v_time % vol } else { 0 };
    let short = |v: i32| v.clamp(0, i32::from(u16::MAX)) as u16;
    (short(period), short(over))
}

/// What a volume step of the score's fade adds to a vblank's calc, in
/// cycles: `FUN_8006352C` with its `FUN_80067E9C` walk, `1605` and `554` a
/// voice record the sequence owns, and `812` a voice for the flush
/// `FUN_80065BAC`, which writes each through `FUN_8006C048`. Read off
/// `retail-exec frame-cost` over fades of `15`, `16`, `17`, `22` and `24`
/// records (`13730` and `23995` at `22`, `9915` and `18320` at `15`); the
/// `16926` of [`SCORE_FADE_CYCLES`] is the same line at `11`.
///
/// REF: FUN_8006352C, FUN_80067E9C, FUN_80065BAC
pub fn score_fade_step_cycles(voices: u32) -> i64 {
    1605 + i64::from(voices) * (554 + 812)
}

/// A fade's tick that steps no volume (`FUN_8006352C` alone).
pub const SCORE_FADE_IDLE_CYCLES: i64 = 191;

/// What a note-on keyed in a frame's opening vblank holds the frame's start
/// back by, in hblanks x 100 (`World::delay_frame_for_opening_score`): the
/// handler's whole time on PCSX-Redux's clock, before the pacer's return,
/// where [`score_note_ons_x100`] is the share a spanning frame's sample
/// shows past its neighbours. The emulator's frames measure a note-on at
/// `3.5..4.9` hblanks (`korout_field_door_hop`'s nine at `44`,
/// `doman_field_card_boot`'s four and five at `10..22`), and the cutscene
/// films bound the opening hold under `4.0` (an eight-note vblank opens a
/// `494`-hblank frame at step `2` that stays two vsyncs, `ropeway` `P2[31]`
/// vsync `2338`) and over `1.75` (a twelve-note one carries a `505`-hblank
/// frame to three, vsync `2184`).
pub const SCORE_OPENING_NOTE_X100: i64 = 350;

/// What `n` note-ons in one vblank add to the frame that spans it, in
/// hblanks x 100 ([`SCORE_NOTE_ON_CYCLES`] plus
/// [`SCORE_NOTE_ON_FILM_EXCESS_CYCLES`]).
pub fn score_note_ons_x100(n: u32) -> i64 {
    i64::from(n) * (SCORE_NOTE_ON_CYCLES + SCORE_NOTE_ON_FILM_EXCESS_CYCLES) * 10_000
        / CYCLES_PER_HBLANK_X100
}

/// What one vblank's score calc adds to the frame that spans it, in
/// hblanks x 100: the `keyed` note-ons it keys ([`SCORE_KEY_ON_CYCLES`]
/// and the films' [`SCORE_NOTE_ON_FILM_EXCESS_CYCLES`]) and the `flushed`
/// ones the vblank before keyed, whose voices its flush writes
/// ([`SCORE_KEY_ON_FLUSH_CYCLES`]).
pub fn score_vblank_x100(keyed: u32, flushed: u32) -> i64 {
    (i64::from(keyed) * (SCORE_KEY_ON_CYCLES + SCORE_NOTE_ON_FILM_EXCESS_CYCLES)
        + i64::from(flushed) * SCORE_KEY_ON_FLUSH_CYCLES)
        * 10_000
        / CYCLES_PER_HBLANK_X100
}

/// [`score_vblank_x100`] on the CPU `clock` names ([`score_event_cycles_on`]).
pub fn score_vblank_x100_on(keyed: u32, flushed: u32, clock: CostClock) -> i64 {
    if clock != CostClock::Recompiler {
        return score_vblank_x100(keyed, flushed);
    }
    (i64::from(keyed) * recompiler_score::NOTE + i64::from(flushed) * recompiler_score::FLUSH)
        * 10_000
        / CYCLES_PER_HBLANK_X100
}

/// One vblank's score calc over a quiet one, in cycles: the `keyed` note-ons
/// it keys, the `flushed` voices the vblank before keyed and the other
/// events it decodes ([`score_vblank_x100`] and [`score_event_cycles`] on
/// one scale). The battle frame's grounded table charges it to the frame
/// whose time spans the blank (`grounded_cost::with_scored_interrupts`).
pub fn score_vblank_cycles(keyed: u32, flushed: u32, events: ScoreEvents) -> u32 {
    (i64::from(keyed) * (SCORE_KEY_ON_CYCLES + SCORE_NOTE_ON_FILM_EXCESS_CYCLES)
        + i64::from(flushed) * SCORE_KEY_ON_FLUSH_CYCLES
        + i64::from(score_event_cycles(events)))
    .clamp(0, i64::from(u32::MAX)) as u32
}

/// Where a frame's time starts in its vsync, in hblanks x 100: the pacer's
/// `VSync(step)` returns once the vblank's handler has run, and the frame
/// time `FUN_800173BC` reads (`VSync(1)`) counts from that return, so the
/// next vblank lands `263` less this into the frame's work, not `263`.
/// Read off the PCSX-Redux films' frame times (the cutscene, field-sound and
/// lane walk films, every distinct ring sample): the times stand thick to
/// `251` and resume at `263`, with `252..257` all but empty (`16`, `1`,
/// `10`, `2`, `10`, `9` against `113` at `251`); a frame that crosses a
/// second vblank does the same, `514` then nothing to `521` and none
/// thick before `526`. A frame whose time with no vblank inside would pass
/// `252` takes the vblank, so the return sits a vblank handler
/// ([`VBLANK_HANDLER_X100`]) into its vsync. The frame-span trace on Zeto's
/// line reads the same offset (`11.6..12.6`) for the vblank's entry
/// through the exception vector.
pub const VSYNC_RETURN_OFFSET_X100: i64 = VBLANK_HANDLER_X100;

/// What the pacer still runs behind its cost read, in cycles on PCSX-Redux's
/// interpreter, its recompiler and a console: from the counter `VSync(1)`
/// reads (`0x8005FBB4`), through the ring's update and the step
/// (`0x80017044..0x800171C0`), to the vblank count `VSync(step)` holds its
/// wait against (`0x8005FC34`). A vblank that lands inside it is counted
/// already when the wait starts, so the frame runs on to the next one.
/// `retail-exec marks` reads `2957..2966`, `2913..2922` and `3018..3025`.
///
/// REF: FUN_800173BC, FUN_80016B6C, FUN_8005FB84
pub const PACER_TAIL_CYCLES: [i64; 3] = [2960, 2916, 3020];

/// [`PACER_TAIL_CYCLES`] on `clock`, in hblanks x 100.
pub fn pacer_tail_x100(clock: CostClock) -> i64 {
    let cycles = match clock {
        CostClock::Interpreter => PACER_TAIL_CYCLES[0],
        CostClock::Recompiler => PACER_TAIL_CYCLES[1],
        CostClock::Console => PACER_TAIL_CYCLES[2],
    };
    cycles * 10_000 / CYCLES_PER_HBLANK_X100
}

/// The interrupt time, in hblanks x 100, of a frame whose work is
/// `work_x100`: the count of vblanks its time `work + interrupts` spans,
/// solved upward from none. With `from_return` the time counts from the
/// `VSync` return [`VSYNC_RETURN_OFFSET_X100`] into the vsync, so each
/// vblank lands that much sooner in the work.
pub fn frame_interrupt_x100(work_x100: i64, from_return: bool, clock: CostClock) -> i64 {
    let irq = |n: i64| interrupt_by_vblanks_x100(n, clock);
    let offset = if from_return {
        clock.vsync_return_offset_x100()
    } else {
        0
    };
    let mut n = 0;
    while n < 8 && work_x100 + irq(n) + offset >= 263 * 100 * (n + 1) {
        n += 1;
    }
    irq(n)
}

/// The vblanks a priced frame's time `cost` (hblanks) spans, counted from
/// its `VSync` return.
pub fn vblanks_spanned(cost: i32, clock: CostClock) -> u16 {
    let from_edge = i64::from(cost) * 100 + clock.vsync_return_offset_x100();
    (from_edge / (263 * 100)).clamp(0, 8) as u16
}

/// A frame of `x100` hblanks x 100 that already takes `n` vblanks, with its start
/// held `delay_x100` past the quiet return: each further vblank it now
/// reaches adds that vblank's interrupt ([`frame_interrupt_x100`]'s step),
/// which can reach the next. The settled cost and count.
pub fn settle_vblanks(mut x100: i64, n: u16, delay_x100: i64, clock: CostClock) -> (i64, u16) {
    let mut n = n.max(vblanks_spanned((x100 / 100) as i32, clock));
    let irq = |n: u16| interrupt_by_vblanks_x100(i64::from(n), clock);
    let start = clock.vsync_return_offset_x100() + delay_x100;
    while n < 8 && x100 + start >= 263 * 100 * (i64::from(n) + 1) {
        x100 += irq(n + 1) - irq(n);
        n += 1;
    }
    (x100, n)
}

/// A data-ready interrupt of a streaming CD read, on PCSX-Redux's clock:
/// the response dispatcher `FUN_8005DAB0` into the driver's poller
/// `FUN_8003EF14`, through the exception vector. A cycle-stamped
/// PCSX-Redux profile (`autorun_field_frame_profile.lua`) of `koin1b`
/// `P2[5]`'s BGM swap read (walk-film state at vsync `3736`,
/// `captures/film-retail/_w80-s2x11/koin1b_p2_5_states`) reads one every
/// `0.4` vsyncs, a double-speed sector
/// ([`READ_SECTOR_CYCLES`](legaia_engine_field::scene_transition_actor::READ_SECTOR_CYCLES)),
/// each `3771` cycles, until the read's last sector; the vsync's other
/// interrupts stand as they do with no read. `kor4`'s pre-stage read
/// measures the same `3771`.
pub const CD_SECTOR_IRQ_CYCLES: i64 = 3_771;

/// The sector interrupts a frame's time takes while a CD read streams, in
/// hblanks x 100: a share of the time, since a sector lands every
/// `READ_SECTOR_CYCLES` whatever the frame does, and the interrupts lengthen
/// the time they land in.
pub fn cd_sector_irq_x100(total_x100: i64) -> i64 {
    let period = legaia_engine_field::scene_transition_actor::READ_SECTOR_CYCLES as i64;
    total_x100 * CD_SECTOR_IRQ_CYCLES / (period - CD_SECTOR_IRQ_CYCLES)
}

/// What the interrupts of a battle pre-stage read of `sectors` add to a
/// frame of `total_x100` hblanks x 100 that opens `age` vsyncs after the
/// frame that issued it, on PCSX-Redux's drive.
///
/// The loader's pass `4` hblanks into its frame issues the read
/// (`FUN_8003E800`). The drive answers the three commands within `8`
/// hblanks, and the first sector's data-ready interrupt comes
/// [`PRESTAGE_FIRST_SECTOR_CYCLES`] on. The others come a sector time apart
/// up to the read's end
/// ([`PRESTAGE_READ_FIRST_CYCLES`](super::battle_prestage::PRESTAGE_READ_FIRST_CYCLES)),
/// the last with the `CdlPause` it sends and that command's two answers. A
/// cycle-stamped PCSX-Redux profile (`autorun_field_frame_profile.lua`) of
/// `rugi` `P2[72]` from its film's vsync `280` reads eighteen such reads of
/// `3` to `16` sectors on this schedule.
///
/// REF: FUN_800243F0, FUN_80052770, FUN_8003E800, FUN_8005DAB0, FUN_8003EF14
pub fn prestage_read_irq_x100(total_x100: i64, sectors: u16, age: i32) -> i64 {
    use super::battle_prestage::PRESTAGE_READ_FIRST_CYCLES;
    use legaia_engine_field::scene_transition_actor::{READ_SECTOR_CYCLES, VSYNC_CYCLES};
    if sectors == 0 || age < 0 {
        return 0;
    }
    let n = i64::from(sectors);
    let end = PRESTAGE_READ_FIRST_CYCLES as i64 + (n - 1) * READ_SECTOR_CYCLES as i64;
    let opens = i64::from(age) * VSYNC_CYCLES as i64 - PRESTAGE_ISSUE_CYCLES;
    let mut length = total_x100 * CYCLES_PER_HBLANK_X100 / 10_000;
    let mut added = 0;
    let mut land = |at: i64, cycles: i64| {
        if (opens..opens + length).contains(&at) {
            added += cycles;
            length += cycles;
        }
    };
    land(0, PRESTAGE_COMMAND_IRQ_CYCLES);
    land(PRESTAGE_FIRST_SECTOR_CYCLES, CD_SECTOR_IRQ_CYCLES);
    for left in (1..n - 1).rev() {
        let at = end - PRESTAGE_PAUSE_CYCLES - left * READ_SECTOR_CYCLES as i64;
        land(at, CD_SECTOR_IRQ_CYCLES);
    }
    land(end - PRESTAGE_PAUSE_CYCLES, PRESTAGE_LAST_SECTOR_IRQ_CYCLES);
    added * 10_000 / CYCLES_PER_HBLANK_X100
}

/// How far into its frame the loader's pass issues a read.
const PRESTAGE_ISSUE_CYCLES: i64 = 4 * CYCLES_PER_HBLANK_X100 / 100;
/// The three command answers behind an issue (`4274`, `3621` and `2888`
/// cycles) less the interrupt of the frame's own DMA they are taken with
/// (`2592`).
const PRESTAGE_COMMAND_IRQ_CYCLES: i64 = 4_274 + 3_621 + 2_888 - 2_592;
/// From the issue to the first sector's interrupt.
const PRESTAGE_FIRST_SECTOR_CYCLES: i64 = 217 * CYCLES_PER_HBLANK_X100 / 100;
/// The last sector's interrupt, which sends the pause, and the pause's two
/// answers.
const PRESTAGE_LAST_SECTOR_IRQ_CYCLES: i64 = 4_500 + 2_773 + 2_870;
/// From the last sector's interrupt to the read's end.
const PRESTAGE_PAUSE_CYCLES: i64 = 6 * CYCLES_PER_HBLANK_X100 / 100;

/// Fitted, not derived: the frame driver's work outside the priced passes
/// and the pacer's measure past it (`2..6` hblanks over the ten states).
const OTHER_HBLANKS: i64 = 4;
/// The same work measured, in hblanks x 100: the interpreter's ring sample
/// with no interrupt taken less its tick, draw, decoration and fog passes,
/// on the first whole frame of each film-state set under
/// `captures/film-retail/` (`retail-exec frame-cost`). Thirty sets with no
/// pass of their own outside those four read `4.4..6.4`, median `5.5`
/// (`uru` `5.4..6.1`, `garmel` `5.3..6.4`, `kor5` `4.4..5.1`, `korb3`
/// `5.6..6.3`): the master driver around its passes (`2.4..2.6`) and the
/// pacer's measure past it (`3.6..4.0`).
const OTHER_MEASURED_X100: i64 = 550;
/// The same work on the recompiler's clock: the frame driver around its
/// passes (`2.2`), the pacer's measure past it (`3.75`, the ring sample over
/// the driver's own cycles) and `0.75` more that the walk films' samples
/// hold over the same frames replayed from their own states, the same
/// whether the frame spans no vblank, one or two (`546` samples; its source
/// is not traced).
const RECOMPILER_OTHER_X100: i64 = 220 + 375 + 75;
/// [`RECOMPILER_OTHER_X100`] with the tick pass counted by its paths: the
/// driver around its passes is `1.43` hblanks (`1.35..1.48` over `4122`
/// frames of the recorded cutscene states, `retail-exec frame-cost
/// --recompiler-clock`); the `2.2` stood in for the ticks the pass means
/// left out.
const RECOMPILER_COUNTED_OTHER_X100: i64 = 143 + 375 + 75;

/// The frame time, in hblanks, a field frame that draws `f` costs on
/// PCSX-Redux's clock, priced from the derived per-unit table: the work of
/// each pass from its counts, the tick passes, the fitted other work, and the interrupts the
/// work spans (`VBLANK_INTERRUPT_CYCLES` and `OTHER_INTERRUPT_CYCLES_PER_VSYNC`
/// once every `263` hblanks of work).
///
/// A primitive is priced at its kind's pooled outcome mix, not at what the
/// camera makes of it: retail transforms every primitive of a drawn mesh
/// and links only the visible part, and across the ten states the mix
/// moves a pass's price by up to `6%`.
pub fn derived_field_frame_cost(f: &FieldFrameFeatures) -> i32 {
    derived_field_frame_parts(f)[5]
}

/// [`derived_field_frame_cost`] in hblanks x 100, unrounded.
pub fn derived_field_frame_cost_x100(f: &FieldFrameFeatures) -> i64 {
    derived_field_frame_split(f).1
}

/// A decoration-loop cell outside the walk box, by the test that drops it
/// (`0x801F74DC..0x801F7544`, then the inner tail `0x801F78D4`): column
/// under the box, column past it, row under it, row past it. Counted off the
/// disassembly; `nivora_cutscene_delilas_intro`'s `528` cells all fail the
/// last and cost `73.0` each on `retail-exec field-units`, where the mean
/// over the profiled states is `54`.
pub const OUTSIDE_CELL_CYCLES: [i64; 4] = [29, 42, 60, 73];

/// The elevation-table scan `FUN_801D5AE0` by step: the call, a record on
/// another column, one on the column and another row, and the record found.
pub const FLOOR_SCAN_CALL_CYCLES: u32 = 35;
pub const FLOOR_SCAN_MISS_CYCLES: u32 = 17;
pub const FLOOR_SCAN_COLUMN_CYCLES: u32 = 26;
pub const FLOOR_SCAN_HIT_CYCLES: u32 = 22;

/// The runner's own loop around one more op of a slice (`FUN_80039B7C`,
/// `0x80039C84..0x80039D64` and back): the gap between one dispatcher call's
/// return and the next one's entry on the recompiler clock.
pub const RECORD_OP_LOOP_CYCLES: u32 = 43;
/// Op `0x23`'s arm (`0x801DEBBC..0x801DECE4`) less the floor sample it takes
/// for an actor: the seat, the tile bytes and the relink `FUN_801D81E0`.
pub const PLACE_ACTOR_OP_CYCLES: u32 = 571;

/// One call of the field VM's dispatcher `FUN_801DE840` on the op at `code`,
/// less its actor find and less what an arm hands to a routine priced on its
/// own (op `0x23`'s floor sample, op `0x35`'s replay, a re-centre).
///
/// Read call by call off film and save states with `retail-exec frame-cost
/// --recompiler-clock --calls --funcs 801DE840,8003C83C`, over `4,500` ops of
/// town, dungeon and cutscene scripts. The cost follows the opcode: the flag
/// families, the jumps, the waits and the tests each read one value whatever
/// the scene. Where an arm has several paths the entry is the common one
/// (`0x22` reads `393..702`, `4C 51` `813..1141`, `4C 70` `230..1468`).
/// An op not sampled takes `245`, the mean of a plain arm.
///
/// REF: FUN_801DE840
pub fn record_op_cycles(code: &[u8]) -> u32 {
    let Some(&op) = code.first() else {
        return 0;
    };
    let operand = |i: usize| {
        code.get(1 + usize::from(op & 0x80 != 0) + i)
            .copied()
            .unwrap_or(0)
    };
    match op & 0x7F {
        0x21 => 123,
        0x22 => 410,
        0x23 => PLACE_ACTOR_OP_CYCLES,
        0x26 => 135,
        0x2B..=0x2D => 188,
        0x2E | 0x2F => 141,
        0x31 | 0x32 | 0x38 => 200,
        0x33 => 154,
        // The spawn by the operand's class.
        0x34 => match operand(0) >> 4 {
            0 => 2069,
            1 => 2363,
            3 => 6148,
            _ => 245,
        },
        // Sub-op 1 prints the track's name (`FUN_800567A8` at `0x801E0128`),
        // sub-op 2 is priced less the stop it calls (`BGM_SLOT_STOP_CYCLES`).
        0x35 if operand(2) == 1 => 10_361,
        0x35 if operand(2) == 2 => 165,
        0x35 => 190,
        0x36 => 240,
        0x40 => 128,
        0x42 => 145,
        0x43 if operand(0) == 0x0A => 2348,
        0x43 if operand(0) == 0x17 => 11_470,
        0x44 => 2821,
        // A camera snap or a glide of the masked fields; a mask with the
        // `0x80` bit writes one pair more on the snap's path.
        0x45 => match (
            u16::from_le_bytes([operand(2), operand(3)]),
            operand(1) & 0x80,
        ) {
            (0, 0) => 1291,
            (0, _) => 1732,
            (_, 0) => 2370,
            (_, _) => 2483,
        },
        0x46 => 172,
        0x47 => 215,
        0x49 => 131,
        0x4A => 159,
        0x4B => 448,
        0x4C => match operand(0) {
            0x13 => 237,
            0x14 => 1612,
            0x20 => 161,
            0x25 | 0x26 => 174,
            0x30 | 0x31 => 180,
            0x38 => 2081,
            0x40 | 0x49 => 271,
            0x42 => 287,
            0x45 => 526,
            0x48 => 388,
            0x50 => 599,
            0x51 => 1029,
            0x53 => 265,
            0x60 => 1606,
            0x61 => 967,
            0x70 => 330,
            0x71 => 253,
            0x72 => 245,
            0x73 => 520,
            // A light write of no colour returns early.
            0x81 if code.get(3..6).is_some_and(|c| c == [0, 0, 0]) => 299,
            0x81 => 593,
            0x83 => 438,
            0x85 => 268,
            0xC0 => 501,
            0xC2 => 228,
            0xC6 => 235,
            0xCB => 219,
            0xCD => 418,
            0xCF => 206,
            _ => 245,
        },
        0x4D => 237,
        0x4E => 252,
        0x50..=0x5F => 161,
        0x60..=0x6F => 167,
        0x70..=0x7F => 172,
        _ => 245,
    }
}
/// The actor find `FUN_8003C83C`: its fixed path and an actor it passes.
pub const ACTOR_FIND_CYCLES: u32 = 37;
pub const ACTOR_FIND_STEP_CYCLES: u32 = 18;

/// A mid-scene camera re-centre `FUN_80017EC8` less its window sweep: the
/// region latch `FUN_800180EC` and the `32 x 32` per-cell emit through the
/// empty stub `FUN_8002B96C` (`0x80017F18..0x80017F78`), the same every call.
/// A cycle-stamped PCSX-Redux profile of `son_arrival_from_doman`'s first
/// field frame reads `39721` cycles (`810503` for the call, `770782` for the
/// sweep); the disassembly's paths count `39708`.
pub const RECENTRE_CYCLES: u32 = 39_721;

/// The window sweep `FUN_801D7B50` by path, on PCSX-Redux's scale (`2` an
/// instruction and `1` a data access, counted off the disassembly): the
/// prologue, the empty-list exit and the epilogue; a row of the box
/// (`0x801D7C2C..0x801D7C48`, `0x801D7E58..0x801D7E6C`); a cell without
/// the spawn bit (`0x801D7C4C..0x801D7C84` and the inner tail); a cell
/// whose anchor leaves the grid, by the test that drops it; one the init
/// sweep owns; a spawning cell less its spawn call, and each optional actor
/// flag it raises (`0x801D7D78`, `0x801D7DA8`, `0x801D7DD8`); and an actor
/// the sweep frees off the old list (`0x801D7BC4..0x801D7BFC` with the free
/// pair `FUN_80024DFC` / `FUN_800204A4`, `7` and `39` cycles on `kor5`).
const SWEEP_FIXED_CYCLES: u32 = 73 + 24 + 34;
const SWEEP_ROW_CYCLES: u32 = 31;
const SWEEP_PLAIN_CELL_CYCLES: u32 = 46;
const SWEEP_OFF_GRID_CELL_CYCLES: [u32; 4] = [58, 62, 66, 70];
const SWEEP_OWNED_CELL_CYCLES: u32 = 89;
const SWEEP_SPAWN_CELL_CYCLES: u32 = 273;
const SWEEP_SPAWN_FLAG_CYCLES: u32 = 10;
const SWEEP_FREE_CYCLES: u32 = 26 + 7 + 39;
/// The spawn call `FUN_80024C88` (`FUN_80020DE0`'s actor create from the
/// template and the `FUN_8003D344` copy), from the disassembly's straight
/// path: no profiled re-centre spawns.
const SWEEP_SPAWN_CALL_CYCLES: u32 = 1_200;

/// The two system actors every field frame's tick pass runs with nothing to
/// do: the ramp pool's walk `FUN_80036D80` on an empty list (`56`) and
/// `FUN_801E76D4` past its mode test (`109`), on every one of the recorded
/// cutscene states (`retail-exec actor-ticks`).
const TICK_IDLE_POOLS_CYCLES: i64 = 56 + 109;
/// The camera mover's tick `FUN_801DC0BC` outside its moving axes, and one
/// axis on the linear curve: `430`, `489` and `548` cycles with one, two and
/// three moving (`retail-exec actor-ticks`).
const CAMERA_MOVER_CYCLES: i64 = 371;
const CAMERA_MOVER_AXIS_CYCLES: i64 = 59;
/// One scripted leg stepped by the walk kernel `FUN_8003774C`: a compass walk
/// along one axis, and a turn (`retail-exec frame-cost --calls`: `409..422`
/// and `326`).
const MOTION_WALK_LEG_CYCLES: i64 = 412;
const MOTION_TURN_LEG_CYCLES: i64 = 326;
/// The list walk's visit to a halted part (`0x800251E8..0x800252BC`): the one
/// that raises the mark `0x02000000`, and the one that frees the part
/// (`retail-exec actor-ticks`: `44` and `316`).
pub(super) const PART_MARK_CYCLES: u32 = 44;
pub(super) const PART_FREE_CYCLES: u32 = 316;
/// What `ops` passes of the move VM at `cycles` in all cost a part's tick
/// over [`MOVE_VM_PASS_CYCLES`] each. A sprite part's tick prices its entry
/// as a waiting one, so the call's own path past `0x80022B9C` (`15`) is added
/// (`genesis_vozz_touch` at vsync `920`: seventeen passes in `1053` cycles,
/// a tick of `1956` against `888`).
///
/// REF: FUN_80023070, FUN_80021DF4
pub(super) fn part_vm_extra_cycles(sprite: bool, ops: u16, cycles: u32) -> i32 {
    legaia_engine_vm::move_vm::VM_CALL_CYCLES as i32 + cycles as i32 + if sprite { 15 } else { 0 }
        - i32::from(ops) * MOVE_VM_PASS_CYCLES as i32
}
/// The tick a part halts on, `ops` move-VM passes with the halt's own the
/// last (`989` cycles on `uru`'s sprite parts, `888` of them the tick around
/// the call).
pub(super) fn part_halting_tick_cycles(sprite: bool, ops: u16) -> u32 {
    let own = if sprite {
        TICK_SPRITE_PART_WAIT_CYCLES
    } else {
        TICK_PLAIN_PART_VM_CYCLES
    };
    own as u32 + 101 + (u32::from(ops) - 1) * MOVE_VM_PASS_CYCLES as u32
}
/// A spawned record's own actor on list `0`, ticked by `FUN_8003BC08` with no
/// model and no clip: `508` cycles with the runner on a waiting op, and `259`
/// while the record is parked on its text (`retail-exec actor-ticks` over
/// `1200` film states' frames: every one of the `156` at `259` with a box up,
/// the box-less ones at `508` and a multiple of an op more). The ops past the
/// first are [`record_op_cycles`]'s.
const RECORD_CONTEXT_CYCLES: i64 = 508;
const RECORD_CONTEXT_TEXT_CYCLES: i64 = 259;

/// The cycles one window sweep `FUN_801D7B50` over `paths` costs, `freed`
/// actors coming off the old list first.
pub fn window_sweep_cycles(
    paths: &legaia_engine_field::field_regions::WindowSweepPaths,
    freed: u32,
) -> u32 {
    SWEEP_FIXED_CYCLES
        + freed * SWEEP_FREE_CYCLES
        + paths.rows * SWEEP_ROW_CYCLES
        + paths.plain * SWEEP_PLAIN_CELL_CYCLES
        + paths
            .off_grid
            .iter()
            .zip(SWEEP_OFF_GRID_CELL_CYCLES)
            .map(|(n, c)| n * c)
            .sum::<u32>()
        + paths.owned * SWEEP_OWNED_CELL_CYCLES
        + paths.spawns * (SWEEP_SPAWN_CELL_CYCLES + SWEEP_SPAWN_CALL_CYCLES)
        + paths.spawn_flags * SWEEP_SPAWN_FLAG_CYCLES
}

/// One clip-arm primitive's price: kept models link theirs.
const fn clip_prim(kept: bool) -> i64 {
    if kept {
        CLIP_PRIM_CYCLES + CLIP_KEPT_PRIM_CYCLES
    } else {
        CLIP_PRIM_CYCLES
    }
}

/// [`derived_field_frame_cost`] by part, in hblanks: the decoration pass,
/// the ground emitter, the actor render passes, the fog walk, the tick share
/// (the tick passes, the cyclers and the fitted other work), and the whole price
/// with the interrupt term.
pub fn derived_field_frame_parts(f: &FieldFrameFeatures) -> [i32; 6] {
    derived_field_frame_split(f).0
}

/// The frame's work on a console's CPU with no interrupt taken, in hblanks x
/// 100, whatever clock `f` is priced on. The primitives' share stands only
/// where `f` was built on a console's timing.
pub fn console_frame_work_x100(f: &FieldFrameFeatures) -> i64 {
    derived_field_frame_split(&FieldFrameFeatures {
        console: true,
        ..*f
    })
    .3
}

/// The price's passes in cycles on the interpreter's clock, in the order of
/// [`derived_field_frame_parts`], and last the cycles PCSX-Redux's recompiler
/// leaves off them ([`recompiler_saved_cycles`]): the figures a comparison with
/// `retail-exec frame-cost` reads.
pub fn derived_field_frame_cycles(f: &FieldFrameFeatures) -> [i64; 6] {
    derived_field_frame_split(f).2
}

/// [`derived_field_frame_cycles`]' actor passes by whose model a cycle draws:
/// the player, the placements, the placed objects, and the rest (the parts,
/// the list walk and the morphs). Each class is what the price loses with its
/// own counts cleared, for a film to set beside `retail-exec actor-draws`.
pub fn derived_actor_pass_cycles(f: &FieldFrameFeatures) -> [i64; 4] {
    let whole = derived_field_frame_split(f).2[2];
    let none = FieldFrameFeatures::default();
    let without = |f: FieldFrameFeatures| whole - derived_field_frame_split(&f).2[2];
    let player = without(FieldFrameFeatures {
        player_near_rejected: true,
        ..*f
    });
    let npc = without(FieldFrameFeatures {
        npc_prims: none.npc_prims,
        npc_cued_outcome_kinds: none.npc_cued_outcome_kinds,
        npc_plain_outcome_kinds: none.npc_plain_outcome_kinds,
        npc_outcome_cycles_x10: none.npc_outcome_cycles_x10,
        npc_models: none.npc_models,
        npc_objects: none.npc_objects,
        npc_path_objects: none.npc_path_objects,
        npc_object_path_cycles: none.npc_object_path_cycles,
        npc_static_cycles: none.npc_static_cycles,
        npc_static_objects: none.npc_static_objects,
        npc_static_models: none.npc_static_models,
        npc_groups: none.npc_groups,
        npc_kinds: none.npc_kinds,
        npc_cued_kinds: none.npc_cued_kinds,
        npc_clip_objects: none.npc_clip_objects,
        npc_clip_path_cycles: none.npc_clip_path_cycles,
        npc_clip_prims: none.npc_clip_prims,
        npc_shatter_objects: none.npc_shatter_objects,
        npc_shatter_tris: none.npc_shatter_tris,
        npc_shatter_quads: none.npc_shatter_quads,
        npc_clip_kept_prims: none.npc_clip_kept_prims,
        npc_clip_quads: none.npc_clip_quads,
        model_shadows: none.model_shadows,
        actor_extra_cycles: none.actor_extra_cycles,
        ..*f
    });
    let placed = without(FieldFrameFeatures {
        placed_draws: none.placed_draws,
        placed_prims: none.placed_prims,
        placed_verts: none.placed_verts,
        placed_quads: none.placed_quads,
        placed_lit: none.placed_lit,
        placed_unlisted_draws: none.placed_unlisted_draws,
        placed_unlisted_prims: none.placed_unlisted_prims,
        placed_parked_draws: none.placed_parked_draws,
        placed_near_draws: none.placed_near_draws,
        placed_near_prims: none.placed_near_prims,
        placed_objects: none.placed_objects,
        placed_groups: none.placed_groups,
        placed_kinds: none.placed_kinds,
        placed_offtest_kinds: none.placed_offtest_kinds,
        placed_outcome_kinds: none.placed_outcome_kinds,
        placed_offtest_outcome_kinds: none.placed_offtest_outcome_kinds,
        placed_outcome_cycles_x10: none.placed_outcome_cycles_x10,
        placed_static_draws: none.placed_static_draws,
        placed_static_cycles: none.placed_static_cycles,
        ..*f
    });
    [player, npc, placed, whole - player - npc - placed]
}

/// [`derived_field_frame_parts`], the whole frame's time in hblanks x 100 and
/// [`derived_field_frame_cycles`].
fn derived_field_frame_split(f: &FieldFrameFeatures) -> ([i32; 6], i64, [i64; 6], i64) {
    // On a kingdom overworld every mesh primitive the actor passes and the
    // sweep draw goes through PROT 0901's leaf bank.
    let kinds = |k: &[u32; 12], w: &[i64; 12]| -> i64 {
        if f.overworld {
            k.iter().map(|&n| i64::from(n)).sum::<i64>() * OVERWORLD_ACTOR_PRIM_CYCLES
        } else {
            k.iter().zip(w).map(|(n, c)| i64::from(*n) * c).sum()
        }
    };
    let n = |v: u32| i64::from(v);
    // Each term goes in twice: at its cycles on PCSX-Redux's clock, which is
    // what `k` hands back, and at its class's share of them on a console's
    // (`field_console`).
    let console = std::cell::Cell::new(0i64);
    let k = |cycles: i64, permille: i64| {
        console.set(console.get() + cycles * permille);
        cycles
    };
    // The dispatcher's and the leaves' returns, by draws and groups.
    let returns = |draws: u32, groups: u32| {
        if f.counted_paths && !f.overworld {
            k((n(draws) + n(groups)) * LEAF_RETURN_CYCLES, 1000)
        } else {
            0
        }
    };
    let outside = n(f.decoration_loop_cells)
        .saturating_sub(n(f.decoration_box_cells))
        .max(0);
    // The sweep's loop, its cells by the test that ends them, and what the
    // drawn ones cost: the same on the field and the overworld.
    let loop_cells = |fixed: i64, boxed: i64| {
        k(fixed, fc::SWEEP_CALL)
            + k(n(f.decoration_rows) * 24, fc::SWEEP_ROW)
            + k(boxed * 99, fc::SWEEP_BOX_CELL)
            + k(
                f.decoration_outside_cycles.map_or(outside * 54, i64::from),
                fc::SWEEP_OUTSIDE_CELL,
            )
    };
    // A drawn cell's path (`503`) is the whole iteration, its box test
    // among it: the box's other cells take the `99` one.
    let undrawn = (n(f.decoration_box_cells) - n(f.decoration_draws)).max(0);
    // A kingdom overworld's sweep (`FUN_801F69D8`, PROT 0901): the field
    // pass's loop, every cell of the span on its `99`-cycle test and a drawn
    // cell `363` more, and its draws through the dispatcher into PROT 0901's
    // leaf bank (`0x801F7644..0x801F8690`).
    let decoration = if f.overworld && f.overworld_paths {
        // The same loop as the field's: a drawn cell's own path, the box's
        // tests and the drops cost what the field's do.
        let rest: i64 = f
            .decoration_kinds
            .iter()
            .zip(&f.decoration_outcome_kinds)
            .map(|(a, b)| n(a.saturating_sub(*b)))
            .sum();
        loop_cells(OVERWORLD_SWEEP_FIXED_CYCLES, undrawn)
            + k(n(f.decoration_drop_cycles), fc::SWEEP_DROPPED_CELL)
            + k(
                n(f.decoration_draw_cycles) + n(f.decoration_draws) * OVERWORLD_CELL_CUE_CYCLES,
                fc::SWEEP_DRAWN_CELL,
            )
            + k(
                n(f.decoration_groups) * (GROUP_CYCLES + OVERWORLD_GROUP_EXTRA_CYCLES),
                fc::SWEEP_GROUP,
            )
            + k(rest * OVERWORLD_PRIM_CYCLES, fc::OVERWORLD_PRIM)
            + k((f.decoration_outcome_cycles_x10 / 10) as i64, 1000)
    } else if f.overworld {
        loop_cells(790, n(f.decoration_box_cells))
            + k(
                n(f.decoration_draws) * (OVERWORLD_DRAWN_CELL_CYCLES + OVERWORLD_DRAW_CYCLES),
                fc::SWEEP_DRAWN_CELL,
            )
            + k(
                n(f.decoration_prims) * OVERWORLD_PRIM_CYCLES,
                fc::OVERWORLD_PRIM,
            )
    } else {
        loop_cells(1622, undrawn)
            + k(n(f.decoration_drop_cycles), fc::SWEEP_DROPPED_CELL)
            + k(
                if f.decoration_draw_cycles > 0 && f.tick_path_cycles.is_some() {
                    n(f.decoration_draw_cycles)
                } else {
                    n(f.decoration_draws) * DECORATION_DRAW_CYCLES
                },
                fc::SWEEP_DRAWN_CELL,
            )
            + k(
                n(f.decoration_groups) * GROUP_CYCLES + i64::from(f.decoration_group_extra),
                fc::SWEEP_GROUP,
            )
            // The primitives priced by their leaf outcome
            // (`super::field_deco_outcomes`) at what their path costs, the rest
            // at the kind's pooled mix.
            + k(
                kinds(
                    &std::array::from_fn(|i| {
                        f.decoration_kinds[i].saturating_sub(f.decoration_outcome_kinds[i])
                    }),
                    &DECORATION_PRIM_CYCLES,
                ),
                fc::POOLED_PRIM,
            )
            + k((f.decoration_outcome_cycles_x10 / 10) as i64, 1000)
    } + returns(f.decoration_draws, f.decoration_groups);
    let ground = k(129, fc::GROUND_CALL)
        + k(n(f.ground_rows) * 24, fc::GROUND_ROW)
        + k(
            (n(f.ground_window_cells) - n(f.ground_cells)).max(0) * 35,
            fc::GROUND_EMPTY_CELL,
        )
        + k(
            n(f.ground_far_cells) * GROUND_FAR_CELL_CYCLES,
            fc::GROUND_FAR_CELL,
        )
        + k(
            n(f.ground_sorted_cells) * GROUND_SORTED_CELL_CYCLES
                + n(f.ground_sort_moves) * GROUND_SORT_MOVE_CYCLES,
            fc::GROUND_SORTED_CELL,
        )
        + k(
            (n(f.ground_cells) - n(f.ground_far_cells) - n(f.ground_sorted_cells)).max(0)
                * GROUND_WALK_CELL_CYCLES,
            fc::GROUND_WALK_CELL,
        );
    // A kingdom overworld's ground (`FUN_801F89B8`): a cell of the window
    // costs its two corners' `RTPT` and the link or the early drop that
    // follows.
    let ground = ground
        + k(
            if f.overworld_ground_cycles > 0 {
                OVERWORLD_GROUND_FIXED_CYCLES
                    + n(f.overworld_ground_rows) * OVERWORLD_GROUND_ROW_CYCLES
                    + n(f.overworld_ground_cycles)
            } else {
                n(f.overworld_ground_cells) * OVERWORLD_GROUND_CELL_CYCLES
            },
            fc::OVERWORLD_GROUND,
        );
    // The actor passes' groups take the overworld bank's pick too.
    let overworld_groups = if f.overworld_paths {
        n(f.npc_groups)
            + n(f.placed_groups)
            + n(f.mesh_part_groups)
            + f.player
                .filter(|_| !f.player_near_rejected && !f.player_clipped)
                .map_or(0, |m| i64::from(m.groups))
    } else {
        0
    };
    let actors = k(5 * 120, fc::PASS_CALL)
        + returns(f.npc_path_objects + f.npc_static_objects, f.npc_groups)
        + returns(f.placed_objects, f.placed_groups)
        + k(overworld_groups * OVERWORLD_GROUP_EXTRA_CYCLES, fc::GROUP)
        + k(n(f.clut_walkers) * CLUT_WALK_CYCLES, fc::TEXEL_LOOP)
        + k(
            n(f.clut_walkers_fired)
                * (CLUT_WALK_COPY_CYCLES
                    + if f.counted_paths {
                        GPU_TRANSFER_WAIT_CYCLES
                    } else {
                        0
                    }),
            1000,
        )
        + match f.list_dropped {
            // The entries by what the walk does with them: a drawn one's
            // stands in its own price.
            Some(dropped) => {
                k(
                    n(dropped) * LIST_DROPPED_CYCLES
                        + n(f.parts) * LIST_ENTRY_CYCLES
                        + LIST_SYSTEM_ENTRIES * LIST_SYSTEM_CYCLES,
                    fc::LIST_ENTRY,
                ) + k(n(f.list_probe_cycles), 1000)
                    - k(
                        (n(f.npc_models) + 1)
                            * (NPC_CYCLES - MODEL_ENTRY_CYCLES - MODEL_SETUP_CYCLES),
                        fc::MODEL,
                    )
            }
            None => {
                k(
                    (n(f.tick_actors) + n(f.parts) + LIST_FIXED_ENTRIES) * LIST_ENTRY_CYCLES,
                    fc::LIST_ENTRY,
                )
            }
        }
        + match (f.player, f.player_clipped) {
            // Its list entry is among the fixed ones.
            _ if f.player_near_rejected || f.player_scale0 => 0,
            (None, false) => k(PLAYER_CYCLES, 1000),
            (None, true) => {
                k(NPC_CYCLES, fc::MODEL)
                    + k(
                        PLAYER_OBJECTS * CLIP_OBJECT_CYCLES
                            + PLAYER_PRIMS * clip_prim(f.player_clip_kept),
                        fc::CLIP_ARM,
                    )
            }
            (Some(m), false) => {
                let by_kind: [u32; 12] = m.kinds.map(u32::from);
                k(NPC_CYCLES, fc::MODEL)
                    + match f.player_object_path_cycles {
                        Some(c) => {
                            k(
                                i64::from(m.objects) * PLAIN_DISPATCH_DRAW_CYCLES,
                                fc::DISPATCH,
                            ) + k(i64::from(c), fc::MODEL_OBJECT)
                        }
                        None => k(i64::from(m.objects) * NPC_OBJECT_CYCLES, fc::MODEL_OBJECT),
                    }
                    + k(i64::from(m.groups) * GROUP_CYCLES, fc::GROUP)
                    + returns(u32::from(m.objects), u32::from(m.groups))
                    // The primitives priced by their leaf outcome at the
                    // player's live pose, the rest at the pooled mix of the
                    // leaf bank they take.
                    + k(
                        kinds(
                            &std::array::from_fn(|i| {
                                by_kind[i].saturating_sub(f.player_outcome_kinds[i])
                            }),
                            if f.player_cued {
                                &ACTOR_OFFTEST_PRIM_CYCLES
                            } else {
                                &ACTOR_PRIM_CYCLES
                            },
                        ),
                        fc::POOLED_PRIM,
                    )
                    + k((f.player_outcome_cycles_x10 / 10) as i64, 1000)
            }
            (Some(_), true) if f.player_clip_path_cycles.is_some() => {
                k(NPC_CYCLES, fc::MODEL)
                    + k(n(f.player_clip_path_cycles.unwrap_or(0)), fc::CLIP_ARM)
            }
            (Some(m), true) => {
                let prims: i64 = m.kinds.iter().map(|&k| i64::from(k)).sum();
                k(NPC_CYCLES, fc::MODEL)
                    + k(
                        i64::from(m.objects) * CLIP_OBJECT_CYCLES
                            + prims * clip_prim(f.player_clip_kept),
                        fc::CLIP_ARM,
                    )
            }
        }
        + k(
            n(f.mesh_near_parts) * MESH_PART_NEAR_CYCLES + n(f.mesh_parts) * MESH_PART_CYCLES,
            fc::PLACED,
        )
        // Its primitives' own difference is in `console_path_delta_x10`.
        + k(n(f.mesh_part_path_cycles), 1000)
        + k(n(f.mesh_part_groups) * GROUP_CYCLES, fc::GROUP)
        + k(
            kinds(&f.mesh_part_kinds, &ACTOR_PRIM_CYCLES)
                + kinds(&f.mesh_part_cued_kinds, &ACTOR_OFFTEST_PRIM_CYCLES),
            fc::POOLED_PRIM,
        )
        + k(
            n(f.placed_draws).saturating_sub(n(f.placed_static_draws))
                * if f.list_dropped.is_some() {
                    PLACED_POSED_CYCLES
                } else {
                    PLACED_CYCLES
                },
            fc::PLACED,
        )
        + k(n(f.placed_static_cycles), fc::PLACED)
        + k(
            n(f.placed_objects) * PLACED_MESH_OWN_CYCLES,
            fc::PLACED_MESH,
        )
        + k(
            n(f.placed_objects) * (PLACED_MESH_CYCLES - PLACED_MESH_OWN_CYCLES),
            fc::DISPATCH,
        )
        + k(n(f.placed_groups) * GROUP_CYCLES, fc::GROUP)
        // The primitives priced by their leaf outcome
        // (`World::price_placed_outcomes`) at what their path costs, the
        // rest at the kind's pooled mix.
        + k(
            kinds(
                &std::array::from_fn(|i| {
                    f.placed_kinds[i].saturating_sub(f.placed_outcome_kinds[i])
                }),
                &ACTOR_PRIM_CYCLES,
            ) + kinds(
                &std::array::from_fn(|i| {
                    f.placed_offtest_kinds[i].saturating_sub(f.placed_offtest_outcome_kinds[i])
                }),
                &ACTOR_OFFTEST_PRIM_CYCLES,
            ),
            fc::POOLED_PRIM,
        )
        + k((f.placed_outcome_cycles_x10 / 10) as i64, 1000)
        + k(n(f.model_path_cycles), fc::MODEL)
        + k(i64::from(f.actor_extra_cycles), 1000)
        + k(n(f.npc_models) * NPC_CYCLES, fc::MODEL)
        + k(n(f.model_shadows) * MODEL_SHADOW_CYCLES, 1000)
        + k(n(f.cued_objects) * CUED_DISPATCH_EXTRA_CYCLES, fc::DISPATCH)
        + k(n(f.npc_static_cycles), fc::PLACED)
        + k(
            n(f.npc_static_objects) * PLACED_MESH_OWN_CYCLES,
            fc::PLACED_MESH,
        )
        + k(
            (n(f.npc_static_objects) + n(f.npc_path_objects)) * PLAIN_DISPATCH_DRAW_CYCLES,
            fc::DISPATCH,
        )
        + k(
            (n(f.npc_objects) - n(f.npc_path_objects) - n(f.npc_static_objects)).max(0)
                * NPC_OBJECT_CYCLES
                + n(f.npc_object_path_cycles),
            fc::MODEL_OBJECT,
        )
        + k(n(f.npc_groups) * GROUP_CYCLES, fc::GROUP)
        + k(
            kinds(
                &std::array::from_fn(|i| {
                    f.npc_kinds[i].saturating_sub(f.npc_plain_outcome_kinds[i])
                }),
                &ACTOR_PRIM_CYCLES,
            ) + kinds(
                &std::array::from_fn(|i| {
                    f.npc_cued_kinds[i].saturating_sub(f.npc_cued_outcome_kinds[i])
                }),
                &ACTOR_OFFTEST_PRIM_CYCLES,
            ),
            fc::POOLED_PRIM,
        )
        + k((f.npc_outcome_cycles_x10 / 10) as i64, 1000)
        + k(
            n(f.npc_clip_path_cycles)
                + n(f.npc_clip_objects) * CLIP_OBJECT_CYCLES
                + n(f.npc_clip_prims) * CLIP_PRIM_CYCLES
                + n(f.npc_clip_quads) * (CLIP_QUAD_CYCLES - CLIP_PRIM_CYCLES)
                + n(f.npc_clip_kept_prims) * CLIP_KEPT_PRIM_CYCLES
                + n(f.npc_shatter_objects) * SHATTER_OBJECT_CYCLES
                + n(f.npc_shatter_tris) * SHATTER_TRI_CYCLES
                + n(f.npc_shatter_quads) * SHATTER_QUAD_CYCLES,
            fc::CLIP_ARM,
        )
        + k(if !f.sprite_split {
            n(f.sprite_parts)
                .saturating_sub(n(f.default_arm_parts))
                .saturating_sub(n(f.sprite_skipped_parts))
                * SPRITE_PART_CYCLES
        } else {
            n(f.sprite_parts)
                .saturating_sub(n(f.default_arm_parts))
                .saturating_sub(n(f.sprite_skipped_parts))
                .saturating_sub(n(f.sprite_near_parts))
                .saturating_sub(n(f.sprite_sheet_parts))
                .saturating_sub(n(f.sprite_pathed_parts))
                * (SPRITE_PART_DRAWN_CYCLES
                    + if f.overworld {
                        SPRITE_PART_OVERWORLD_CYCLES
                    } else {
                        0
                    })
                + n(f.sprite_scaled_parts) * STATIC_ARM_SCALED_CYCLES
                - n(f.sprite_off_parts) * SPRITE_PART_OFF_CYCLES
                + n(f.sprite_pathed_parts) * SPRITE_ARM_CYCLES
                + n(f.sprite_path_cycles)
                + n(f.sprite_near_parts).saturating_sub(n(f.sprite_sheet_near_parts))
                    * SPRITE_PART_NEAR_CYCLES
                + (n(f.sprite_sheet_near_parts) + n(f.sprite_sheet_parts)
                    - n(f.sprite_sheet_pathed_parts))
                    * SHEET_PART_CYCLES
                + n(f.sprite_sheet_path_cycles)
                + n(f.sprite_sheets) * SHEET_CYCLES
        }, fc::PART)
        // The drawn parts at their whole price, the near-rejected ones at
        // their builds.
        + k(n(f.default_arm_path_cycles)
        + (n(f.default_arm_parts)
            - n(f.default_arm_near_parts)
            - n(f.default_arm_column_parts)
            - n(f.default_arm_pathed_parts))
            * DEFAULT_ARM_PART_CYCLES
        + n(f.default_arm_column_parts) * DEFAULT_ARM_COLUMN_PART_CYCLES
        + n(f.default_arm_columns) * DEFAULT_ARM_COLUMN_CYCLES
        + n(f.default_arm_column_extra_cycles)
        + n(f.default_arm_column_packets) * DEFAULT_ARM_COLUMN_PACKET_CYCLES
        + if f.static_arm_paths {
            n(f.default_arm_column_scaled_parts) * STATIC_ARM_SCALED_CYCLES
                + n(f.default_arm_column_facing_parts) * STATIC_ARM_FACING_CYCLES
                + i64::from(f.default_arm_column_probe_cycles)
        } else {
            0
        }
        + (n(f.default_arm_packets) - n(f.default_arm_near_packets) - n(f.default_arm_column_packets))
            .saturating_sub(n(f.default_arm_textured_packets) - n(f.default_arm_near_textured_packets))
            * DEFAULT_ARM_PACKET_CYCLES
        + (n(f.default_arm_textured_packets) - n(f.default_arm_near_textured_packets))
            * DEFAULT_ARM_TEXTURED_PACKET_CYCLES
        + (n(f.default_arm_shape3_packets) - n(f.default_arm_near_shape3_packets))
            * (DEFAULT_ARM_SHAPE3_PACKET_CYCLES - DEFAULT_ARM_PACKET_CYCLES)
        + n(f.default_arm_near_parts) * DEFAULT_ARM_NEAR_PART_CYCLES
        + n(f.default_arm_near_packets) * DEFAULT_ARM_BUILD_PACKET_CYCLES
        + n(f.default_arm_near_shape3_packets)
            * (DEFAULT_ARM_SHAPE3_BUILD_PACKET_CYCLES - DEFAULT_ARM_BUILD_PACKET_CYCLES)
        + if f.default_arm_paths {
            n(f.default_arm_shape2_packets) * DEFAULT_ARM_SHAPE2_BUILD_PACKET_EXTRA_CYCLES
                + n(f.default_arm_facing_parts) * STATIC_ARM_FACING_CYCLES
                + n(f.default_arm_overworld_parts) * OVERWORLD_DEFAULT_ARM_PART_EXTRA_CYCLES
                + n(f.default_arm_overworld_packets) * OVERWORLD_DEFAULT_ARM_PACKET_EXTRA_CYCLES
        } else {
            0
        }
        , fc::DEFAULT_ARM)
        + k(n(f.morph_call_cycles), 1000)
        + k(n(f.morph_copied) * MORPH_COPY_CYCLES, fc::MORPH_COPY)
        + k(n(f.morph_vertices) * MORPH_VERTEX_CYCLES, fc::MORPH_VERTEX);
    let fog = n(f.fog_walked) * FOG_RECORD_CYCLES
        + n(f.fog_kept) * (FOG_KEPT_CYCLES + if f.overworld { FOG_BEND_CYCLES } else { 0 })
        + (2 * n(f.fog_walked) - n(f.fog_kept)).max(0) * FOG_CULLED_CYCLES;
    let fog = k(f.fog_walk_cycles.map_or(fog, i64::from), fc::FOG);
    let tick = k(
        if let (true, Some(scan)) = (f.player_locked, f.contact_scan_cycles) {
            TICK_PLAYER_LOCKED_PATH_CYCLES
                + i64::from(scan)
                + if f.floor_scan_cycles > 0 {
                    TICK_PLAYER_STAIR_CYCLES
                } else {
                    0
                }
        } else if let (true, Some((_, actors))) = (f.player_locked, f.tick_path_cycles) {
            TICK_PLAYER_LOCKED_CYCLES + n(actors) * TICK_PLAYER_LOCKED_ACTOR_CYCLES
        } else if let (Some(_), walk) = (f.tick_path_cycles, f.player_walk_cycles) {
            TICK_PLAYER_STILL_CYCLES + i64::from(walk.unwrap_or(0))
        } else if f.player_moving {
            TICK_PLAYER_MOVING_CYCLES
        } else {
            TICK_PLAYER_STILL_CYCLES
        },
        fc::TICK_PLAYER,
    ) + k(
        if let Some((paths, _)) = f.tick_path_cycles {
            // The two paths the sum holds stand for the means they replace.
            n(paths) + TICK_SYSTEM_CYCLES - TICK_EMITTER_MEAN_CYCLES - TICK_PAGER_MEAN_CYCLES
        } else {
            n(f.tick_actors).saturating_sub(n(f.tick_model_actors)) * TICK_ACTOR_CYCLES
                + n(f.tick_model_actors) * TICK_MODEL_ACTOR_CYCLES
                + TICK_SYSTEM_CYCLES
                - if f.box_drawn > 0 {
                    TICK_PAGER_MEAN_CYCLES - TICK_PAGER_IDLE_CYCLES
                } else {
                    0
                }
        },
        fc::TICK_ACTOR,
    ) + k(
        f.system_ops.map_or(0, |(ops, addressed)| {
            if f.player_locked && f.tick_path_cycles.is_some() {
                SYSTEM_TICK_LOCKED_CYCLES - TICK_SYSTEM_SCRIPT_CYCLES
            } else {
                SYSTEM_TICK_CYCLES - TICK_SYSTEM_SCRIPT_CYCLES
                    + n(ops) * SYSTEM_OP_CYCLES
                    + n(addressed) * SYSTEM_ADDRESSED_OP_CYCLES
            }
        }),
        fc::TICK_ACTOR,
    ) + k(
        if f.sprite_vm_split {
            n(f.sprite_parts).saturating_sub(n(f.default_arm_parts)) * TICK_SPRITE_PART_WAIT_CYCLES
                + n(f.sprite_sheets_ticked) * TICK_SHEET_POSE_CYCLES
                + n(f.sprite_vm_ops) * MOVE_VM_PASS_CYCLES
        } else {
            n(f.sprite_parts).saturating_sub(n(f.default_arm_parts)) * TICK_SPRITE_PART_CYCLES
        } + if f.default_arm_vm_split {
            n(f.default_arm_parts) * TICK_SPRITE_PART_WAIT_CYCLES
                + n(f.default_arm_vm_ops) * MOVE_VM_PASS_CYCLES
        } else {
            n(f.default_arm_parts) * TICK_DEFAULT_ARM_PART_CYCLES
        },
        fc::TICK_PART,
    ) + k(n(f.part_image_moves) * MOVE_IMAGE_CYCLES, 1000)
        + k(
            n(f.lights_hidden) * LIGHT_HIDDEN_CYCLES
                + n(f.lights_drawn) * LIGHT_CYCLES
                + n(f.lights_scripted) * LIGHT_SCRIPT_CYCLES
                + n(f.lights_filled) * LIGHT_SIDE_FILL_CYCLES
                + i64::from(f.name_entry) * NAME_ENTRY_CYCLES,
            fc::TICK_LIGHT,
        )
        + k(
            if f.tick_path_cycles.is_some() {
                n(f.static_parts) * TICK_STATIC_PART_WAIT_CYCLES
                    + n(f.static_vm_ops) * MOVE_VM_PASS_CYCLES
            } else {
                n(f.static_parts) * TICK_STATIC_PART_CYCLES
            } + if f.tick_path_cycles.is_some() {
                n(f.cycler_parts) * TICK_CYCLER_PART_WAIT_CYCLES
                    + n(f.cycler_vm_parts) * TICK_CYCLER_PART_VM_CYCLES
                    + n(f.cycler_vm_ops) * MOVE_VM_PASS_CYCLES
            } else {
                n(f.cycler_parts) * TICK_PART_CYCLES
            } + if f.scroll_fire_split {
                n(f.scroll_parts).saturating_sub(n(f.scroll_fired_parts))
                    * TICK_SCROLL_PART_WAIT_CYCLES
                    + n(f.scroll_fired_parts) * TICK_SCROLL_PART_FIRE_CYCLES
            } else {
                n(f.scroll_parts) * TICK_SCROLL_PART_CYCLES
            } + n(f.emitter_parts) * TICK_EMITTER_PART_CYCLES,
            fc::TICK_WAITING_PART,
        )
        + k(
            if f.tick_path_cycles.is_some() {
                n(f.cycler_dma_uploads) * GPU_TRANSFER_WAIT_CYCLES
            } else {
                0
            },
            1000,
        )
        + k(
            {
                let plain = n(f.parts)
                    .saturating_sub(n(f.sprite_parts))
                    .saturating_sub(n(f.static_parts))
                    .saturating_sub(n(f.cycler_parts))
                    .saturating_sub(n(f.scroll_parts))
                    .saturating_sub(n(f.emitter_parts));
                if f.plain_vm_split {
                    (plain - n(f.plain_vm_parts)).max(0) * TICK_PLAIN_PART_WAIT_CYCLES
                        + n(f.plain_vm_parts) * TICK_PLAIN_PART_VM_CYCLES
                        + n(f.plain_vm_ops) * MOVE_VM_PASS_CYCLES
                } else {
                    plain * TICK_PLAIN_PART_CYCLES
                }
            },
            fc::TICK_WAITING_PART,
        );
    // The frame's mid-scene camera re-centres, whose sweep the field VM runs
    // inside the tick pass.
    let tick = tick + k(n(f.event_cycles), fc::EVENT);
    let tick = tick + k(n(f.floor_scan_cycles) + n(f.ramp_walk_cycles), 1000);
    let tick = tick
        + if f.mask_widget && f.counted_paths {
            k(TICK_MASK_WIDGET_CYCLES, 1000)
        } else {
            0
        };
    let tick =
        tick + k(
            f.camera_mover_axes.map_or(0, |axes| {
                CAMERA_MOVER_CYCLES + n(axes) * CAMERA_MOVER_AXIS_CYCLES
            }),
            fc::TICK_CAMERA_MOVER,
        ) + k(
            n(f.motion_legs.0) * MOTION_WALK_LEG_CYCLES
                + n(f.motion_legs.1) * MOTION_TURN_LEG_CYCLES
                + n(f.part_halt_cycles)
                + i64::from(f.part_vm_extra_cycles),
            fc::TICK_PART,
        );
    let tick = tick
        + if f.counted_paths {
            k(TICK_IDLE_POOLS_CYCLES, fc::TICK_IDLE_POOLS)
        } else {
            0
        };
    let tick =
        tick + k(
            n(f.record_contexts) * RECORD_CONTEXT_CYCLES,
            fc::TICK_RECORD,
        ) - if f.record_contexts > 0 && f.box_drawn > 0 {
            k(
                RECORD_CONTEXT_CYCLES - RECORD_CONTEXT_TEXT_CYCLES,
                fc::TICK_RECORD,
            )
        } else {
            0
        };
    // The field ripple's `224` bands, drawn from the overlay's player
    // handler outside the actor and render passes.
    let tick = tick
        + if f.ripple_bands {
            k(RIPPLE_BANDS_CYCLES, 1000)
        } else {
            0
        };
    // The morph-weight actors' apply pass.
    let tick = tick
        + k(
            n(f.morph_weight_actors) * MORPH_WEIGHT_ACTOR_CYCLES
                + n(f.morph_weight_rest_vertices) * MORPH_WEIGHT_COPY_CYCLES
                + n(f.morph_weight_deltas) * MORPH_VERTEX_CYCLES,
            fc::MORPH_WEIGHT,
        );
    // The party HUD's panel, built inside the player's tick.
    let tick = tick
        + if f.hud_members > 0 {
            k(
                HUD_PANEL_CYCLES
                    + n(f.hud_members) * HUD_MEMBER_CYCLES
                    + n(f.hud_digits) * HUD_DIGIT_CYCLES,
                fc::BOX,
            )
        } else {
            0
        };
    // The dialogue box, drawn by the pager's actor tick.
    let tick = tick + k(box_cycles(f), fc::BOX);
    // The option picker's own window.
    let tick = tick
        + if f.picker_rows > 0 {
            k(
                PICKER_SKIN_CYCLES
                    + (n(f.picker_rows) - 2).max(0) * PICKER_SKIN_ROW_CYCLES
                    + PICKER_PAGER_CYCLES
                    + n(f.picker_rows) * PICKER_ROW_CYCLES
                    + n(f.picker_glyphs) * PICKER_GLYPH_CYCLES,
                fc::BOX,
            )
        } else {
            0
        };
    // The narration crawl's roller.
    let tick = tick
        + if f.crawl_live {
            k(
                CRAWL_PASS_CYCLES
                    + n(f.crawl_lines) * CRAWL_LINE_CYCLES
                    + n(f.crawl_line_bytes) * CRAWL_LINE_BYTE_CYCLES
                    + n(f.crawl_retired_pages) * CRAWL_RETIRED_PAGE_CYCLES
                    + n(f.crawl_retired_bytes) * CRAWL_RETIRED_BYTE_CYCLES,
                fc::CRAWL,
            )
        } else {
            0
        };
    let cycles = decoration + ground + actors + fog + tick;
    // The cyclers' terms, in 1/1024 hblank: counted by path, or at the
    // measured rates.
    let ticked = match f.cycler_cycles {
        Some(c) => n(c) * 102_400 / CYCLES_PER_HBLANK_X100,
        None => {
            n(f.cycler_calls) * COST_PER_CYCLER_CALL
                + n(f.cycler_texels) * COST_PER_CYCLER_TEXEL
                + n(f.cycler_zero_texels) * COST_PER_CYCLER_ZERO_TEXEL
                - n(f.cycler_grey_texels) * COST_SAVED_PER_CYCLER_GREY_TEXEL
        }
    };
    let other_x100 = match (f.other_measured, f.recompiler) {
        (true, true) if f.contact_scan_cycles.is_some() => RECOMPILER_COUNTED_OTHER_X100,
        (true, true) => RECOMPILER_OTHER_X100,
        (true, false) => OTHER_MEASURED_X100,
        _ => OTHER_HBLANKS * 100,
    };
    let saved = if f.recompiler && !f.console {
        recompiler_saved_cycles(f)
    } else {
        0
    };
    let clock = f.clock();
    let work_x100 = if clock == CostClock::Console {
        let cycles = console.get() / 1000 + f.console_path_delta_x10 / 10;
        cycles * 10_000 / CYCLES_PER_HBLANK_X100
            + (ticked >> 10) * fc::TEXEL_LOOP / 10
            + fc::OTHER_X100
    } else {
        (cycles - saved) * 10_000 / CYCLES_PER_HBLANK_X100 + ((ticked * 100) >> 10) + other_x100
    };
    // Each 263 hblanks of work takes one vblank interrupt and the vsync's
    // others.
    let irq = i64::from(VBLANK_INTERRUPT_CYCLES + OTHER_INTERRUPT_CYCLES_PER_VSYNC);
    let total_x100 = if f.irq_by_vblank {
        work_x100 + frame_interrupt_x100(work_x100, f.irq_from_return, clock)
    } else {
        work_x100 + work_x100 * irq * 100 / (263 * CYCLES_PER_HBLANK_X100)
    };
    let total_x100 = if f.cd_sector_stream {
        total_x100 + cd_sector_irq_x100(total_x100)
    } else {
        total_x100
    };
    let total_x100 = total_x100
        + f.data_read.map_or(0, |(sectors, age)| {
            prestage_read_irq_x100(total_x100, sectors, age)
        });
    let total_x100 = total_x100.clamp(0, FIELD_FRAME_COST_MAX * 100);
    let hb = |c: i64| (c * 100 / CYCLES_PER_HBLANK_X100) as i32;
    let parts = [
        hb(decoration),
        hb(ground),
        hb(actors),
        hb(fog),
        hb(tick) + ((ticked >> 10) + OTHER_HBLANKS) as i32,
        (total_x100 / 100) as i32,
    ];
    // The cyclers' terms are in 1/1024 hblank and run inside the tick passes.
    let uploads = ticked * CYCLES_PER_HBLANK_X100 / 102_400;
    let split = [
        decoration,
        ground,
        actors,
        fog,
        tick + uploads,
        recompiler_saved_cycles(f),
    ];
    (parts, total_x100, split, work_x100)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A record op is charged by its opcode, past an extended op's target
    /// byte, and never by one figure for all.
    #[test]
    fn a_record_op_costs_what_its_arm_does() {
        assert_eq!(record_op_cycles(&[]), 0);
        assert_eq!(record_op_cycles(&[0x26, 0, 0]), 135);
        assert_eq!(record_op_cycles(&[0x23, 1, 2, 3, 4]), PLACE_ACTOR_OP_CYCLES);
        assert_eq!(
            record_op_cycles(&[0x4C, 0x51, 0]),
            record_op_cycles(&[0xCC, 0xF8, 0x51, 0])
        );
        assert_eq!(record_op_cycles(&[0x4C, 0x81, 0, 0, 0, 0]), 299);
        assert_eq!(record_op_cycles(&[0x4C, 0x81, 0, 8, 8, 8]), 593);
    }

    /// A folding box costs the skin emitter's walk of the rect left: a tile a
    /// side less as each `16` lines go, and no fill at no height. The totals
    /// are `FUN_8002C69C`'s over `uru` `P2[32]`'s fold.
    #[test]
    fn a_folding_box_costs_the_rect_it_has_left() {
        let open = box_fold_cycles(1);
        assert_eq!(open - box_fold_cycles(0x800), 6197 - 5825);
        assert_eq!(open - box_fold_cycles(0xE00), 6197 - 5453);
        assert_eq!(open - box_fold_cycles(0x1000), 6197 - 4570);
        let f = |fold: u16, rest| FieldFrameFeatures {
            box_drawn: u32::from(fold > 0),
            box_fold_ramp: fold.into(),
            pager_resting: rest,
            ..Default::default()
        };
        assert_eq!(box_cycles(&f(0x800, false)), box_fold_cycles(0x800));
        assert_eq!(box_cycles(&f(0, true)), -PAGER_REST_SAVED_CYCLES);
        assert_eq!(box_cycles(&f(0, false)), 0);
    }

    /// The fade lengths the cutscene films' retail sides read off the
    /// libsnd play flags (`0x21` from the arm to the floor): `korb3` `P2[2]`'s
    /// `120`-vsync release fades for `107`, `jouind` `P2[4]`'s `320` for `321`,
    /// and the shorter deadlines for their own `| 1`.
    #[test]
    fn the_fade_runs_the_films_lengths() {
        assert_eq!(score_fade_vsyncs(120, 107), 107);
        assert_eq!(score_fade_vsyncs(320, 107), 321);
        assert_eq!(score_fade_vsyncs(90, 107), 91);
        assert_eq!(score_fade_vsyncs(60, 107), 61);
        assert_eq!(score_fade_vsyncs(32, 107), 33);
    }

    /// A held start carries a frame over a vblank its work alone does not
    /// reach, and that vblank's interrupt joins its time.
    #[test]
    fn a_held_start_takes_the_vblank_it_reaches() {
        // The frame's edge from the return is at `515`.
        assert_eq!(vblanks_spanned(507, CostClock::Interpreter), 1);
        assert_eq!(vblanks_spanned(516, CostClock::Interpreter), 2);
        assert_eq!(
            settle_vblanks(50_700, 1, 0, CostClock::Interpreter),
            (50_700, 1),
            "a quiet start"
        );
        let (x100, n) = settle_vblanks(50_800, 1, 800, CostClock::Interpreter);
        let cost = x100 / 100;
        assert_eq!(n, 2);
        assert_eq!(
            cost,
            508 + (FRAME_INTERRUPT_X100[2] - FRAME_INTERRUPT_X100[1]) / 100
        );
        // A frame whose price already took the vblank pays it once.
        assert_eq!(
            settle_vblanks(x100, 2, 800, CostClock::Interpreter),
            (x100, 2)
        );
    }

    /// The hundredths a price carries decide a frame at the edge: truncated
    /// to whole hblanks, this one ends a vblank early.
    #[test]
    fn the_hundredths_carry_a_frame_over_the_edge() {
        let edge = 263 * 100 * 2 - VSYNC_RETURN_OFFSET_X100;
        let delay = 790;
        assert_eq!(
            settle_vblanks(edge - delay - 1, 1, delay, CostClock::Interpreter).1,
            1
        );
        assert_eq!(
            settle_vblanks(edge - delay, 1, delay, CostClock::Interpreter).1,
            2
        );
    }

    /// `FUN_8001C604` walks every blend lane's records on each object: its
    /// fixed work, a lane's, a record's and a matching record's.
    #[test]
    fn a_morph_call_costs_its_lanes_and_records() {
        assert_eq!(morph_call_cycles(1, 0, 0, 0), 162);
        assert_eq!(morph_call_cycles(10, 1, 2, 3), 10 * (162 + 40 + 52) + 84);
    }

    /// A probe costs its call with no candidate, and each candidate by the
    /// edge test that drops it.
    #[test]
    fn a_contact_probe_costs_the_edges_it_tests() {
        assert_eq!(contact_probe_cycles((0, 0), &[]), 107);
        let at = |c: (i32, i32), moving| contact_probe_cycles((0, 0), &[(c, moving)]) - 111;
        assert_eq!(at((-200, 0), false), 96, "past the first edge");
        assert_eq!(at((200, 0), false), 96 + 10);
        assert_eq!(at((0, -200), false), 96 + 32);
        assert_eq!(at((0, 200), true), 53 + 42);
        assert_eq!(at((-60, 0), true), 53, "the moving class's box is half");
    }

    /// The drawn cell's branches: `cave01`'s lit cells cost `1090` before the
    /// dispatcher, a turned one its axis, and a camera-facing one the turns
    /// its bits leave clear.
    #[test]
    fn a_drawn_cell_costs_the_path_it_takes() {
        let base = decoration_draw_cycles([0; 3], 0, false, false);
        assert_eq!(base, 452 + 176);
        assert_eq!(
            decoration_draw_cycles([0; 3], 0, true, false) - 176,
            452 + 638
        );
        assert_eq!(
            decoration_draw_cycles([0, 0x400, 0], 0, false, false),
            base + 126
        );
        assert_eq!(
            decoration_draw_cycles([0; 3], 0x380, false, true),
            452 + 70 + 243
        );
        assert_eq!(
            decoration_draw_cycles([0; 3], 0x300, false, false),
            base + 70 + 126 + 9
        );
    }

    #[test]
    fn the_table_holds_each_unit_once() {
        let mut seen = std::collections::BTreeSet::new();
        for (u, c, n) in FIELD_UNIT_CYCLES_X10 {
            assert!(seen.insert(*u), "{u} twice");
            assert!(*n > 0 && *c > 0, "{u}");
        }
        assert_eq!(unit_cycles("decoration.cell[inbox]"), Some(99.0));
    }

    /// A model object costs its path's terms: the classes `retail-exec
    /// field-units` reads on `nilboa` `P2[11]` at vsync `430` (`1228`,
    /// `1090`, `962`, `1642`) and the profiled states' plain ones (`429`,
    /// `564`, `828`), each within `3` cycles; a pose turns only its
    /// non-zero angles.
    #[test]
    fn a_model_object_costs_its_path() {
        for (unit, run) in [
            ("actor.object[blend+rx+ry+rz]", 1228.0),
            ("actor.object[blend+rx+ry]", 1090.0),
            ("actor.object[blend+rx]", 962.0),
            ("actor.object[blend+head+rx+ry+rz]", 1642.0),
            ("actor.object[-]", 429.0),
            ("actor.object[rx]", 564.0),
            ("actor.object[rx+ry+rz]", 828.0),
            ("actor.object[blend+morph+rx+ry+rz]", 1251.9),
        ] {
            let got = unit_cycles(unit).expect(unit);
            assert!((got - run).abs() <= 3.0, "{unit}: {got} against {run}");
        }
        assert_eq!(unit_cycles("actor.object[blend+flip]"), None);
        let bones = [([0; 3], [0x100, 0, 0x1000]), ([5; 3], [1, 2, 3])];
        assert_eq!(
            object_path_cycles(true, &[], &bones, 3),
            3 * (429 + 400) + 135 + 135 + 125 + 141
        );
        assert_eq!(object_path_cycles(false, &[], &bones, 1), 429 + 135);
    }

    /// The system script prices by its ops: `chitei2`'s `79`, `21` of them
    /// addressed, ran `19687` cycles on retail.
    #[test]
    fn the_system_script_prices_by_its_ops() {
        let tick = |ops| {
            derived_field_frame_parts(&FieldFrameFeatures {
                system_ops: ops,
                ..FieldFrameFeatures::default()
            })[4]
        };
        assert!(tick(Some((79, 21))) > tick(None));
        assert!(tick(Some((0, 0))) < tick(None));
        let cycles = SYSTEM_TICK_CYCLES + 79 * SYSTEM_OP_CYCLES + 21 * SYSTEM_ADDRESSED_OP_CYCLES;
        assert!((cycles - 19_687).abs() < 1_000, "{cycles}");
    }

    /// The dialogue box prices into the tick share: on its frames the
    /// pager's idle call stands in for the system sum's pager mean, and the
    /// box adds what it draws over the idle call. A two-row page at rest with
    /// its mark (`town01_npc16_dialogue_first_page`'s `45` glyphs, `20639`
    /// cycles on the pager's tick against `971` idle) is
    /// `6304 + 708 + 2 * 1077 + 45 * 232 + 290 = 19896` cycles over the idle
    /// call, `17758` over the mean, about `8.3` hblanks; a row still typing
    /// adds `1957` and `52` a glyph it has not shown.
    #[test]
    fn the_dialogue_box_prices_its_rows_and_glyphs() {
        let tick = |f: &FieldFrameFeatures| derived_field_frame_parts(f)[4];
        let none = FieldFrameFeatures::default();
        let page = FieldFrameFeatures {
            box_drawn: 1,
            box_rows: 2,
            box_glyphs: 45,
            box_mark: true,
            ..none
        };
        let typing = FieldFrameFeatures {
            box_typing: true,
            box_mark: false,
            box_hidden_glyphs: 20,
            ..page
        };
        let d = tick(&page) - tick(&none);
        assert!((8..=9).contains(&d), "{d}");
        // Frame word `1`: the rows without the skin's `6304` cycles.
        let unframed = FieldFrameFeatures {
            box_unframed: true,
            ..page
        };
        assert!(tick(&unframed) < tick(&page), "no skin is cheaper");
        assert!(tick(&unframed) > tick(&none));
        assert!(tick(&typing) > tick(&page), "typing costs more");
        // `bylon` `P2[17]` at vsync `4080`: three rows of `53` glyphs and a
        // picker of two rows, `43206` cycles in the pager.
        let asked = FieldFrameFeatures {
            box_rows: 3,
            box_glyphs: 53,
            box_mark: false,
            picker_rows: 2,
            picker_glyphs: 46,
            ..page
        };
        let d = derived_field_frame_split(&asked).1 - derived_field_frame_split(&none).1;
        // The idle call and the class mean it replaces leave the sum.
        let want = (43_206 - TICK_PAGER_MEAN_CYCLES) * 100 / 2146;
        assert!((d - want).abs() < 150, "{d} against {want}");
    }

    /// A default-arm part's tick is the same routine's: `uru` `P2[34]`'s
    /// thirty emitter parts run two passes a tick (`1118..1124` cycles on
    /// retail's tick pass) and its six rings wait (`888`), `38.9k` cycles
    /// where the one figure prices the thirty-six `31.3k`.
    #[test]
    fn a_default_arm_part_tick_takes_its_vm_passes_under_its_toggle() {
        let flat = FieldFrameFeatures {
            sprite_parts: 36,
            default_arm_parts: 36,
            parts: 36,
            sprite_vm_split: true,
            ..FieldFrameFeatures::default()
        };
        let split = FieldFrameFeatures {
            default_arm_vm_split: true,
            default_arm_vm_ops: 60,
            ..flat
        };
        let cycles = |f: &FieldFrameFeatures| {
            i64::from(derived_field_frame_parts(f)[4]) * CYCLES_PER_HBLANK_X100 / 100
        };
        let d = cycles(&split) - cycles(&flat);
        let want = 36 * (TICK_SPRITE_PART_WAIT_CYCLES - TICK_DEFAULT_ARM_PART_CYCLES)
            + 60 * MOVE_VM_PASS_CYCLES;
        // Whole hblanks: within one of the cycles' difference.
        assert!(
            (d - want).abs() <= CYCLES_PER_HBLANK_X100 / 100,
            "{d} against {want}"
        );
        assert_eq!(want, 7_848);
    }

    /// A default-arm column part pays the static arm's paths it takes:
    /// `uru` `P2[34]`'s six rings (scaled, camera-relative, every probe point
    /// off screen) cost `13243` cycles on retail's walk where the plain
    /// rings' price reads `12084`.
    #[test]
    fn a_column_part_pays_the_static_arm_paths_it_takes() {
        let probe = |misses: &[ProbeMiss], hit: bool| {
            onscreen_probe_cycles(misses.iter().map(|&m| Some(m)).chain(hit.then_some(None)))
        };
        use ProbeMiss::{Above, Below, Column};
        assert_eq!(probe(&[], true), 141);
        assert_eq!(probe(&[Column; 2], true), ONSCREEN_PROBE_RING_CYCLES);
        assert_eq!(probe(&[Column; 9], false), 410);
        assert_eq!(probe(&[Above; 9], false), 491);
        assert_eq!(
            probe(
                &[
                    Below, Below, Below, Below, Below, Below, Below, Below, Column
                ],
                false
            ),
            514
        );
        let plain = FieldFrameFeatures {
            sprite_parts: 6,
            default_arm_parts: 6,
            parts: 6,
            default_arm_packets: 96,
            default_arm_column_parts: 6,
            default_arm_column_packets: 96,
            default_arm_columns: 96,
            ..FieldFrameFeatures::default()
        };
        let uru = FieldFrameFeatures {
            static_arm_paths: true,
            default_arm_column_scaled_parts: 6,
            default_arm_column_facing_parts: 6,
            default_arm_column_probe_cycles: 6 * (410 - ONSCREEN_PROBE_RING_CYCLES),
            ..plain
        };
        let cycles = |f: &FieldFrameFeatures| {
            i64::from(derived_field_frame_parts(f)[2]) * CYCLES_PER_HBLANK_X100 / 100
        };
        let want = 6 * (STATIC_ARM_SCALED_CYCLES + STATIC_ARM_FACING_CYCLES + 231);
        assert_eq!(want, 6 * 1133);
        let d = cycles(&uru) - cycles(&plain);
        assert!(
            (d - want).abs() <= CYCLES_PER_HBLANK_X100 / 100,
            "{d} against {want}"
        );
    }

    /// A plain part's tick under its split: the wait, or the entered tick
    /// and its passes.
    #[test]
    fn a_plain_part_tick_is_its_wait_or_its_vm_passes_under_its_toggle() {
        let mean = FieldFrameFeatures {
            parts: 6,
            ..FieldFrameFeatures::default()
        };
        let split = FieldFrameFeatures {
            plain_vm_split: true,
            plain_vm_parts: 3,
            plain_vm_ops: 6,
            ..mean
        };
        let cycles = |f: &FieldFrameFeatures| {
            i64::from(derived_field_frame_parts(f)[4]) * CYCLES_PER_HBLANK_X100 / 100
        };
        let want = 3 * TICK_PLAIN_PART_WAIT_CYCLES
            + 3 * TICK_PLAIN_PART_VM_CYCLES
            + 6 * MOVE_VM_PASS_CYCLES
            - 6 * TICK_PLAIN_PART_CYCLES;
        let d = cycles(&split) - cycles(&mean);
        assert!(
            (d - want).abs() <= CYCLES_PER_HBLANK_X100 / 100,
            "{d} against {want}"
        );
        assert_eq!(part_child_spawn_cycles(722 - 73), 1_972);
        assert_eq!(part_child_spawn_cycles(1_079 - 73), 2_329);
    }

    /// Under the sprite-VM split a sprite part's tick costs its waiting
    /// path plus a price a dispatch pass: `chapter2_garmel_pre_zeto`'s
    /// thirty-six waiting sparks (`888` cycles each on retail's tick pass,
    /// `31968` in all) cost `14.9` hblanks, where the one mean priced them
    /// `24.7`; a part running four passes costs `uru2`'s `1368`.
    #[test]
    fn a_sprite_part_tick_is_its_wait_plus_its_vm_passes() {
        let waiting = FieldFrameFeatures {
            sprite_parts: 36,
            parts: 36,
            sprite_vm_split: true,
            ..FieldFrameFeatures::default()
        };
        let flat = FieldFrameFeatures {
            sprite_vm_split: false,
            ..waiting
        };
        let base = FieldFrameFeatures {
            sprite_vm_split: true,
            ..FieldFrameFeatures::default()
        };
        let tick = |f: &FieldFrameFeatures| derived_field_frame_parts(f)[4];
        let t0 = tick(&base);
        // `36 * 888` cycles at PCSX-Redux's `2146.31` an hblank.
        assert!(
            (14..=15).contains(&(tick(&waiting) - t0)),
            "{}",
            tick(&waiting) - t0
        );
        assert!(
            (24..=25).contains(&(tick(&flat) - t0)),
            "{}",
            tick(&flat) - t0
        );
        let running = FieldFrameFeatures {
            sprite_vm_ops: 36 * 4,
            ..waiting
        };
        // Four passes a part, `120` cycles each.
        assert!(
            (22..=24).contains(&(tick(&running) - t0)),
            "{}",
            tick(&running) - t0
        );
    }

    /// `son_field_door_hop`'s first frame as retail counts it (the runner's
    /// units: `2480` decoration primitives in `92` draws and `247` groups,
    /// `2173` span cells all in the box over `53` rows, `1333` ground window
    /// cells none walkable, `6` models besides the player's with `76` objects and `285` groups,
    /// `2158` actor primitives, the player's among them, and four models' `56`
    /// objects through the morph stage: `893` vertices copied, `120` blended)
    /// prices within a tenth of its ring (`610..621` hblanks with interrupts).
    #[test]
    fn son_prices_near_its_ring() {
        let mut f = FieldFrameFeatures {
            decoration_draws: 92,
            decoration_loop_cells: 2173,
            decoration_box_cells: 2173,
            decoration_rows: 53,
            decoration_groups: 247,
            ground_window_cells: 1333,
            ground_rows: 43,
            npcs: 6,
            npc_models: 6,
            npc_objects: 76,
            npc_groups: 285,
            list_actors: 41,
            parts: 1,
            morph_call_cycles: morph_call_cycles(56, 1, 2, 8),
            morph_copied: 893,
            morph_vertices: 120,
            ..FieldFrameFeatures::default()
        };
        f.decoration_kinds[17 - 8] = 504;
        f.decoration_kinds[18 - 8] = 736;
        f.decoration_kinds[19 - 8] = 1240;
        // Less the player's `388`, which the table prices apart.
        f.npc_kinds[14 - 8] = 422;
        f.npc_kinds[15 - 8] = 369;
        f.npc_kinds[18 - 8] = 436;
        f.npc_kinds[19 - 8] = 180;
        f.npc_kinds[12 - 8] = 208;
        f.npc_kinds[13 - 8] = 111;
        f.npc_kinds[17 - 8] = 44;
        let c = derived_field_frame_cost(&f);
        assert!((560..680).contains(&c), "{c}");
    }

    /// `garmel`'s Zeto under a raised `+0x42` (six objects, `145`
    /// primitives) costs what retail's clip arm spends on him: `FUN_8001C204`
    /// and `FUN_8002735C` ran `90356..121407` cycles a frame over the four
    /// profiled frames, beside the objects' own path, where the dispatcher
    /// price of the same model is about a third of that.
    #[test]
    fn a_raised_model_prices_the_clip_arm() {
        let clipped = FieldFrameFeatures {
            npc_models: 1,
            npc_clip_objects: 6,
            npc_clip_prims: 145,
            npc_clip_kept_prims: 145,
            ..FieldFrameFeatures::default()
        };
        let plain = FieldFrameFeatures {
            npc_clip_objects: 0,
            npc_clip_prims: 0,
            npc_clip_kept_prims: 0,
            npc_objects: 6,
            npc_groups: 19,
            npc_kinds: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 145],
            ..clipped
        };
        let base = FieldFrameFeatures::default();
        let n = |v: u32| i64::from(v);
        let arm = n(clipped.npc_clip_objects) * (CLIP_OBJECT_CYCLES - 919)
            + n(clipped.npc_clip_prims) * CLIP_PRIM_CYCLES
            + n(clipped.npc_clip_kept_prims) * CLIP_KEPT_PRIM_CYCLES;
        assert!((90_356..=121_407).contains(&arm), "{arm}");
        let hb =
            |f: &FieldFrameFeatures| derived_field_frame_cost(f) - derived_field_frame_cost(&base);
        assert!(
            hb(&clipped) > hb(&plain) + 20,
            "{} {}",
            hb(&clipped),
            hb(&plain)
        );
    }

    /// The player's raised `+0x42` takes the clip arm too: on a retail
    /// `rugi` state the switch moves the actor passes by `123` hblanks
    /// (`150.7` to `274.0`); the table-less player's price moves by about
    /// as much.
    #[test]
    fn a_raised_player_prices_the_clip_arm() {
        let plain = FieldFrameFeatures::default();
        let raised = FieldFrameFeatures {
            player_clipped: true,
            player_clip_kept: true,
            ..plain
        };
        let d = derived_field_frame_cost(&raised) - derived_field_frame_cost(&plain);
        assert!((90..=140).contains(&d), "{d}");
    }

    /// `rugi` `P2[72]`'s three flyers short of their slab link nothing, and
    /// retail's renderer spends `499526` cycles on them a frame against
    /// `745087` once they are through it: about `114` hblanks between the
    /// two.
    #[test]
    fn a_model_short_of_its_slab_links_nothing() {
        let out = FieldFrameFeatures {
            npc_models: 2,
            npc_clip_objects: 20,
            npc_clip_prims: 617,
            player_clipped: true,
            ..FieldFrameFeatures::default()
        };
        let through = FieldFrameFeatures {
            npc_clip_kept_prims: 617,
            player_clip_kept: true,
            ..out
        };
        let d = derived_field_frame_cost(&through) - derived_field_frame_cost(&out);
        assert!((100..=125).contains(&d), "{d}");
    }

    /// `kor5` `P2[5]`'s five portal rings (two textured, 128 packets each;
    /// three plain, 32 each) cost retail `258139` cycles in the actor pass,
    /// where the flat sprite price had them at `15355`.
    #[test]
    fn default_arm_rings_price_by_their_packets() {
        let flat = FieldFrameFeatures {
            sprite_parts: 5,
            ..FieldFrameFeatures::default()
        };
        let rings = FieldFrameFeatures {
            default_arm_parts: 5,
            default_arm_packets: 2 * 128 + 3 * 32,
            default_arm_textured_packets: 2 * 128,
            ..flat
        };
        let cycles = (derived_field_frame_cost(&rings) - derived_field_frame_cost(&flat)) * 2146
            + 5 * SPRITE_PART_CYCLES as i32;
        assert!((240_000..=275_000).contains(&cycles), "{cycles}");
    }

    /// `kor5` `P2[3]`'s model-45 part at the film's seat: its `32` kind-`18`
    /// and `96` kind-`19` quads through the depth-cued leaves (`+0x74 =
    /// 0x40905010`), `28954` cycles on retail's walk.
    #[test]
    fn a_cued_mesh_part_prices_on_the_tested_leaves() {
        let mut k = [0u32; 12];
        k[10] = 32;
        k[11] = 96;
        let part = |cued: bool| FieldFrameFeatures {
            mesh_parts: 1,
            mesh_part_objects: 1,
            mesh_part_groups: 2,
            mesh_part_kinds: if cued { [0; 12] } else { k },
            mesh_part_cued_kinds: if cued { k } else { [0; 12] },
            ..FieldFrameFeatures::default()
        };
        let cycles = |f: &FieldFrameFeatures| i64::from(derived_field_frame_parts(f)[2]) * 2146;
        let base = cycles(&FieldFrameFeatures::default());
        assert!(
            (cycles(&part(true)) - base - 28954).abs() < 2200,
            "{}",
            cycles(&part(true)) - base
        );
        assert!(cycles(&part(false)) < cycles(&part(true)));
    }

    /// An arc costs the ring it is cut from: one packet over `84` columns is
    /// about `22k` cycles (`garmel_zeto_appears_rising`'s `65..95`-column
    /// arcs run `17799..24793`), where its packet alone priced `3059`; a
    /// plain ring lands where its packets did.
    #[test]
    fn an_arc_prices_its_columns() {
        let arm = |packets, columns| -> i64 {
            let f = FieldFrameFeatures {
                sprite_parts: 1,
                default_arm_parts: 1,
                default_arm_packets: packets,
                default_arm_column_parts: 1,
                default_arm_column_packets: packets,
                default_arm_columns: columns,
                ..FieldFrameFeatures::default()
            };
            i64::from(derived_field_frame_parts(&f)[2])
        };
        let base = i64::from(derived_field_frame_parts(&FieldFrameFeatures::default())[2]);
        let arc = (arm(1, 84) - base) * 2146;
        assert!((20_000..24_000).contains(&arc), "{arc}");
        let ring = (arm(24, 24) - base) * 2146;
        assert!(
            (ring - (DEFAULT_ARM_PART_CYCLES + 24 * DEFAULT_ARM_PACKET_CYCLES)).abs() < 2200,
            "{ring}"
        );
    }

    /// `ropeway` `P2[31]`'s rings at vsync `3226`: the drawn one's `32`
    /// packets at the whole price, the two behind the camera (`24` and `36`)
    /// at their builds, `8005` and `11497` cycles on retail's walk.
    #[test]
    fn a_near_rejected_ring_prices_its_build() {
        let parts = |near_parts, near_packets| -> i64 {
            let f = FieldFrameFeatures {
                sprite_parts: 3,
                default_arm_parts: 3,
                default_arm_packets: 92,
                default_arm_near_parts: near_parts,
                default_arm_near_packets: near_packets,
                ..FieldFrameFeatures::default()
            };
            i64::from(derived_field_frame_parts(&f)[2])
        };
        let rings = (DEFAULT_ARM_PART_CYCLES + 32 * DEFAULT_ARM_PACKET_CYCLES)
            + 2 * DEFAULT_ARM_NEAR_PART_CYCLES
            + 60 * DEFAULT_ARM_BUILD_PACKET_CYCLES;
        assert!((22334 + 8005 + 11497 - rings).abs() < 600, "{rings}");
        // The two dropped rings take about ten hblanks off the pass.
        assert!(
            (9..=11).contains(&(parts(0, 0) - parts(2, 60))),
            "{}",
            parts(0, 0) - parts(2, 60)
        );
    }

    /// A sprite part the walk drops at its near reject costs its build
    /// (`705` cycles on `map03_field_door_hop`), not a drawn quad's `3300`;
    /// a keyframe-sheet part its sheets.
    /// The Door of Wind's sparkles on `map03` (`retail-exec actor-draws` on
    /// the retail state at vsync `300` of the lift): a four-packet shape-`2`
    /// build on a camera-relative node through PROT 0901's leaf bank costs
    /// `7340` cycles on the draw walk, which the default arm's plain price
    /// (`4886`) read `33%` short.
    #[test]
    fn an_overworld_sparkle_prices_its_shape_matrix_and_bank() {
        let n = 20;
        let plain = FieldFrameFeatures {
            overworld: true,
            sprite_parts: n,
            default_arm_parts: n,
            default_arm_packets: 4 * n,
            ..FieldFrameFeatures::default()
        };
        let paths = FieldFrameFeatures {
            default_arm_paths: true,
            default_arm_shape2_packets: 4 * n,
            default_arm_facing_parts: n,
            default_arm_overworld_parts: n,
            default_arm_overworld_packets: 4 * n,
            ..plain
        };
        let none = FieldFrameFeatures {
            overworld: true,
            ..FieldFrameFeatures::default()
        };
        let part = |f: &FieldFrameFeatures| {
            (derived_field_frame_parts(f)[2] - derived_field_frame_parts(&none)[2]) as f64 * 2146.3
                / f64::from(n)
        };
        assert!((part(&plain) - 4886.0).abs() < 120.0, "{}", part(&plain));
        assert!(
            (part(&paths) - 7340.0).abs() < 7340.0 * 0.02,
            "{}",
            part(&paths)
        );
    }

    #[test]
    fn sprite_parts_price_by_what_the_walk_does() {
        let drawn = FieldFrameFeatures {
            sprite_parts: 41,
            sprite_split: true,
            ..FieldFrameFeatures::default()
        };
        let behind = FieldFrameFeatures {
            sprite_near_parts: 41,
            ..drawn
        };
        let cycles = (derived_field_frame_cost(&drawn) - derived_field_frame_cost(&behind)) * 2146;
        let want = 41 * (SPRITE_PART_DRAWN_CYCLES - SPRITE_PART_NEAR_CYCLES) as i32;
        // The frame's interrupts and the rounding move it by a few hblanks.
        assert!((cycles - want).abs() < 4 * 2146, "{cycles} {want}");
        let sheets = FieldFrameFeatures {
            sprite_parts: 1,
            sprite_sheet_parts: 1,
            sprite_sheets: 8,
            sprite_split: true,
            ..FieldFrameFeatures::default()
        };
        let one = (derived_field_frame_cost(&sheets)
            - derived_field_frame_cost(&FieldFrameFeatures {
                sprite_split: true,
                ..FieldFrameFeatures::default()
            }))
            * 2146;
        // `map01`'s eight-sheet puffs `9446..9458`, `overworld_into_town`'s
        // `11596..11718`, beside a sprite part's tick.
        let tick = TICK_SPRITE_PART_CYCLES as i32;
        assert!((9_000..=12_500).contains(&(one - tick)), "{one}");
    }

    /// `rugi` `P2[72]`'s eight-sector read, a frame every three vsyncs.
    #[test]
    fn a_pre_stage_read_prices_the_interrupts_a_frame_spans() {
        let at = |age| prestage_read_irq_x100(700 * 100, 8, age) * CYCLES_PER_HBLANK_X100 / 10_000;
        let near = |a: i64, b: i64| assert!((a - b).abs() < 25, "{a} {b}");
        // The issuing frame: the commands and the first sector.
        near(at(0), 8_191 + 3_771);
        // The head's travel: nothing.
        near(at(3), 0);
        // Two frames across the other seven sectors and the pause; one
        // sector lands in the wait between them, which no frame pays for.
        near(at(10) + at(13), 5 * 3_771 + 10_143);
        near(at(16), 0);
    }

    /// `koin1b` `P2[5]`'s BGM swap read: a sector interrupt of `3771`
    /// cycles every `0.4` vsyncs lifts a two-vsync frame of `460` hblanks
    /// by about `8`, the PCSX-Redux profile's `9428` cycles a vsync.
    #[test]
    fn a_streaming_read_prices_its_sector_interrupts() {
        assert_eq!(cd_sector_irq_x100(0), 0);
        let add = cd_sector_irq_x100(460 * 100);
        assert!((770..=800).contains(&add), "{add}");
    }

    /// The flush behind a re-attach on `kor5` `P2[5]`, eighteen records:
    /// `16500` cycles over one with none flagged.
    #[test]
    fn a_reattached_score_flushes_its_records() {
        let c = score_event_cycles(ScoreEvents {
            reattached: 18,
            ..Default::default()
        });
        assert!((16_000..=17_500).contains(&c), "{c}");
    }

    /// The same burst's events besides its note-ons: sixteen volume / pan
    /// changes, three bends, two note-offs, eight program changes, two other
    /// controls and a second tone: `56.5k` cycles, the `56.6k` their decodes
    /// measure.
    #[test]
    fn a_burst_prices_its_events() {
        assert_eq!(score_event_cycles(ScoreEvents::default()), 0);
        let c = score_event_cycles(ScoreEvents {
            mixes: 16,
            bends: 3,
            note_offs: 2,
            programs: 8,
            controls: 2,
            extra_layers: 1,
            ..Default::default()
        });
        assert!((56_300..=56_700).contains(&c), "{c}");
    }

    /// `ropeway` `P2[31]`'s nine-note vblank: the keys in the frame that
    /// spans it (`505` hblanks against `488` around it), the flush in the
    /// frame that spans the next.
    #[test]
    fn a_vblank_prices_its_keys_and_the_flush_before() {
        assert_eq!(score_vblank_x100(0, 0), 0);
        let keys = score_vblank_x100(9, 0);
        assert!((1_700..=1_800).contains(&keys), "{keys}");
        let flush = score_vblank_x100(0, 9);
        assert!((420..=430).contains(&flush), "{flush}");
        assert!(keys + flush <= score_note_ons_x100(9) + 50);
    }

    /// Ten note-ons in one vblank: `korout_field_door_hop`'s burst, about
    /// `23` hblanks of score calc on the interpreter's scale and `1.3` more
    /// on the films'.
    #[test]
    fn a_note_burst_prices_its_note_ons() {
        assert_eq!(score_note_ons_x100(0), 0);
        let ten = score_note_ons_x100(10);
        assert!((2_400..=2_450).contains(&ten), "{ten}");
    }

    /// The crawl prices its pass, its drawn lines and their bytes, and the
    /// retired pages each pass walks past: `ropeway` `P2[31]`'s nine full
    /// slots (`217` bytes) with none retired are `104711` cycles on the fit,
    /// against `103398` measured.
    #[test]
    fn the_crawl_prices_its_lines_and_the_pages_it_walks_past() {
        let base = derived_field_frame_parts(&FieldFrameFeatures::default())[4];
        let crawl = |lines, bytes, pages, retired| {
            derived_field_frame_parts(&FieldFrameFeatures {
                crawl_live: true,
                crawl_lines: lines,
                crawl_line_bytes: bytes,
                crawl_retired_pages: pages,
                crawl_retired_bytes: retired,
                ..FieldFrameFeatures::default()
            })[4]
                - base
        };
        let full = crawl(9, 217, 0, 0);
        let want = (285 + 9 * 3808 + 217 * 323) * 100 / CYCLES_PER_HBLANK_X100;
        assert!((full - want as i32).abs() <= 1, "{full} vs {want}");
        assert!(
            crawl(9, 217, 13, 347) > full,
            "the walk past retired pages costs"
        );
        assert!(crawl(0, 0, 0, 0) <= 1, "a bare pass is under an hblank");
    }

    /// A player behind the near reject draws nothing: `garmel`'s Zeto
    /// rising holds Vahn (`10` objects, `380` primitives) at view depth
    /// `-3943`, and retail's draw walk spends `111` cycles on his entry.
    #[test]
    fn a_near_rejected_player_draws_nothing() {
        let player = Some(crate::world::field_frame_cost::MeshCost {
            objects: 10,
            verts: 270,
            groups: 41,
            kinds: [0, 0, 0, 0, 21, 12, 197, 96, 3, 1, 43, 7],
            ..Default::default()
        });
        let drawn = FieldFrameFeatures {
            player,
            ..FieldFrameFeatures::default()
        };
        let rejected = FieldFrameFeatures {
            player_near_rejected: true,
            ..drawn
        };
        let d = derived_field_frame_cost(&drawn) - derived_field_frame_cost(&rejected);
        // The model's `59993` cycles of his draw, the interrupts on them.
        assert!((27..=31).contains(&d), "{d}");
        // The lists' fixed entries alone.
        assert_eq!(derived_field_frame_parts(&rejected)[2], 0);
    }

    /// A sprite part the walk's first gate passes over (`+0x10 & 0xA`)
    /// costs no draw.
    #[test]
    fn a_gated_sprite_part_draws_nothing() {
        let drawn = FieldFrameFeatures {
            sprite_parts: 12,
            ..FieldFrameFeatures::default()
        };
        let gated = FieldFrameFeatures {
            sprite_skipped_parts: 12,
            ..drawn
        };
        let d = derived_field_frame_parts(&drawn)[2] - derived_field_frame_parts(&gated)[2];
        // Twelve sprite draws at `3071` cycles.
        assert!((16..=18).contains(&d), "{d}");
    }

    /// A frame's interrupts step with the vblanks its time spans: none
    /// inside one vblank, a vblank's handler and the vsync's others across
    /// each boundary.
    #[test]
    fn a_frames_interrupts_step_by_the_vblanks_it_spans() {
        assert_eq!(
            frame_interrupt_x100(200 * 100, false, CostClock::Interpreter),
            290
        );
        // `260 + 2.9` stays inside the first vblank; `261 + 2.9` crosses it.
        assert_eq!(
            frame_interrupt_x100(260 * 100, false, CostClock::Interpreter),
            290
        );
        assert_eq!(
            frame_interrupt_x100(261 * 100, false, CostClock::Interpreter),
            1445
        );
        assert_eq!(
            frame_interrupt_x100(480 * 100, false, CostClock::Interpreter),
            1445
        );
        assert_eq!(
            frame_interrupt_x100(662 * 100, false, CostClock::Interpreter),
            2625
        );
        assert_eq!(
            frame_interrupt_x100(780 * 100, false, CostClock::Interpreter),
            2625 + 1100
        );
        // From the `VSync` return the first vblank lands `11` hblanks
        // sooner: `249 + 2.9` stays inside it, `250 + 2.9` crosses, and so
        // on past each rung (`nilboa` `P2[11]`'s box frames, about `257` of
        // work, run `269..286` on retail).
        assert_eq!(
            frame_interrupt_x100(249 * 100, true, CostClock::Interpreter),
            290
        );
        assert_eq!(
            frame_interrupt_x100(250 * 100, true, CostClock::Interpreter),
            1445
        );
        assert_eq!(
            frame_interrupt_x100(257 * 100, true, CostClock::Interpreter),
            1445
        );
        assert_eq!(
            frame_interrupt_x100(500 * 100, true, CostClock::Interpreter),
            1445
        );
        assert_eq!(
            frame_interrupt_x100(504 * 100, true, CostClock::Interpreter),
            2625
        );
    }

    /// On the recompiler's clock the second vblank costs what the first does,
    /// and only the loads it leaves off come out of the work.
    #[test]
    fn the_recompiler_clock_charges_a_vblank_alike() {
        let at = |n| interrupt_by_vblanks_x100(n, CostClock::Recompiler);
        assert_eq!((at(1) - at(0), at(2) - at(1)), (1160, 1160));
        let f = FieldFrameFeatures {
            decoration_draws: 40,
            decoration_box_cells: 60,
            decoration_loop_cells: 100,
            ..FieldFrameFeatures::default()
        };
        let more = FieldFrameFeatures {
            decoration_draws: 41,
            decoration_box_cells: 61,
            decoration_loop_cells: 101,
            ..f
        };
        assert_eq!(
            recompiler_saved_cycles(&more) - recompiler_saved_cycles(&f),
            17
        );
    }

    /// The figures `retail-exec` reads: a part off the screen's top whose
    /// probe misses on all nine points (`doman`), one off its side whose
    /// second point hits (`songi`), one drawn with a point above
    /// (`nilboa`).
    #[test]
    fn a_sprite_part_costs_its_probe_and_its_leaf() {
        let part = |probe, leaf| SPRITE_ARM_CYCLES as u32 + sprite_path_cycles(probe, leaf);
        assert_eq!(part((false, 410), 193), 2_859);
        assert_eq!(part((true, 160), 233), 2_638);
        assert_eq!(part((false, 419), 323), 2_998);
    }

    /// A motion program's call goes by the op it stands on.
    #[test]
    fn a_motion_program_costs_its_op() {
        let ops = [None, Some(5), Some(4), Some(3), Some(0x18), Some(1)];
        let c = ops.map(motion_program_tick_cycles);
        assert!(c.is_sorted(), "{c:?}");
    }

    /// An actor of the contact scan costs more the later the compare it
    /// leaves on, and a skipped one the loop alone (`0x801CF790..0x801CF89C`).
    #[test]
    fn the_contact_scan_costs_the_test_an_actor_leaves_on() {
        let w = legaia_engine_field::contact_candidates::CULL_WINDOW;
        assert_eq!(contact_scan_cycles(true, true, 0, 0), (16, false));
        let leaves = [(-w, 0), (w, 0), (0, -w), (0, w), (0, 0)]
            .map(|(dx, dz)| contact_scan_cycles(false, true, dx, dz));
        assert!(leaves.is_sorted_by_key(|l| l.0), "{leaves:?}");
        assert_eq!(leaves.map(|l| l.1), [false, false, false, false, true]);
        let tile = contact_scan_cycles(false, false, -w, 0);
        assert_eq!((leaves[0].0, tile.0), (16 + 16 + 13, 16 + 58 + 13));
    }

    /// The return pairs of a field's draws and groups, none on an overworld.
    #[test]
    fn a_draw_and_a_group_pay_their_return_on_the_field_only() {
        let decoration = |counted_paths, overworld| {
            derived_field_frame_cycles(&FieldFrameFeatures {
                decoration_draws: 3,
                decoration_groups: 5,
                counted_paths,
                overworld,
                ..FieldFrameFeatures::default()
            })[0]
        };
        assert_eq!(decoration(true, false) - decoration(false, false), 32);
        assert_eq!(decoration(true, true), decoration(false, true));
    }

    /// The party HUD's panel costs its column per member and each printed
    /// digit, in the player's tick.
    #[test]
    fn the_party_hud_panel_prices_its_columns() {
        let off = FieldFrameFeatures::default();
        let three = FieldFrameFeatures {
            hud_members: 3,
            hud_digits: 48,
            ..off
        };
        let one = FieldFrameFeatures {
            hud_members: 1,
            hud_digits: 11,
            ..off
        };
        let tick = |f: &FieldFrameFeatures| derived_field_frame_parts(f)[4];
        // `bubu1`'s three columns measure `38207` cycles (`17.8` hblanks),
        // `bubu2`'s one `12688` (`5.9`).
        assert!(
            (17..=18).contains(&(tick(&three) - tick(&off))),
            "{}",
            tick(&three)
        );
        assert!(
            (5..=6).contains(&(tick(&one) - tick(&off))),
            "{}",
            tick(&one)
        );
    }

    /// A kingdom overworld prices its ground by the window and its draws
    /// through PROT 0901's leaves.
    #[test]
    fn an_overworld_frame_prices_its_window_and_its_leaf_bank() {
        let f = FieldFrameFeatures {
            overworld: true,
            overworld_ground_rows: 44,
            overworld_ground_cells: 1584,
            decoration_rows: 54,
            decoration_box_cells: 2484,
            decoration_loop_cells: 2484,
            decoration_draws: 90,
            decoration_prims: 899,
            ..FieldFrameFeatures::default()
        };
        let p = derived_field_frame_parts(&f);
        // `field_walled_collision_pin` (`map03`): the ground `224.3`
        // hblanks, the sweep less its ground `262.2`.
        assert!((218..=226).contains(&p[1]), "{}", p[1]);
        assert!((255..=275).contains(&p[0]), "{}", p[0]);
    }

    /// A morph-weight actor's apply pass costs its rest-pose copy and its
    /// blend every frame.
    #[test]
    fn morph_weight_actors_price_their_apply_pass() {
        let off = FieldFrameFeatures::default();
        let six = FieldFrameFeatures {
            morph_weight_actors: 6,
            morph_weight_rest_vertices: 580,
            morph_weight_deltas: 580,
            ..off
        };
        let d = derived_field_frame_parts(&six)[4] - derived_field_frame_parts(&off)[4];
        // `jagaroom`'s six flesh-wall actors: `58800` cycles, `27.4` hblanks.
        assert!((26..=28).contains(&d), "{d}");
    }
}
