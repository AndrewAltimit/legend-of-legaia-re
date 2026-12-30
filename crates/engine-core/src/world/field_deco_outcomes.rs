//! Each decoration primitive priced by what its leaf does with it, under
//! the derived field frame cost (`WorldToggles::field_cost_prim_outcomes`).
//!
//! The decoration pass `FUN_801F7088` hands each drawn cell's pack mesh to
//! the prim dispatcher `FUN_80043390` with the colour word
//! `*(0x8007BB48) | (+0x1E != 0 ? 0x40000000) | (+0x12 & 0x800 ? 0x10000000)`
//! (`0x801F7898..0x801F78C8`) and `a2 = 0`. A non-zero top byte raises
//! `a2` and so picks the depth-cued handler set (`0x800433C0..0x800433CC`,
//! `0x80043494`), and `0x40000000` the off-screen test inside it; no
//! decoration word carries `0x08000000`, so the winding mask stays the
//! single-sided `0xFFFFFFFF` (`0x80043520..0x80043540`). Each leaf then
//! transforms the primitive (`RTPT`), tests its winding (`NCLIP`), its
//! depth (`OTZ` under the floor `0x1F80037E`) and, where it runs one, the
//! off-screen test `FUN_80044798`, in the leaf's own order, and costs what
//! the path it took costs (`field_frame_units::FIELD_UNIT_CYCLES_X10`, the
//! `prim k<kind> <bank> <outcome>` rows). The pooled per-kind figure
//! (`DECORATION_PRIM_CYCLES`) averages those outcomes over the ten profiled
//! states, which a view that rejects far more than they did overprices:
//! `conc3_ceremony_mist_pillar` drops `224` of its `240` kind-15 quads.
//!
//! A camera-facing cell (`+0x12 & 0x380`) goes through the matrix the pass
//! rebuilds for it ([`DecoTransform::facing_cell`]) under
//! `WorldToggles::field_cost_counted_paths`, and keeps the pooled figure
//! without it.
//!
//! REF: FUN_801F7088, FUN_80043390, FUN_80044798

use legaia_render_kernels::gte::{ClipCorner, EffectTransform, FieldGteView, GteMat3};

/// One decoration primitive: its corners into the mesh's flattened
/// vertices, its topology and the dispatcher's kind (`flags >> 1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecoPrim {
    pub v: [u16; 4],
    pub quad: bool,
    pub kind: u8,
    /// Its texture coordinates and texture page, for the GPU's texel
    /// fetches ([`gpu_packet_units`]); zeros on an untextured one.
    pub uv: [[u8; 2]; 4],
    pub page: u16,
}

/// What a run of primitives costs ([`price_prims`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PrimPrice {
    /// Cycles on PCSX-Redux's clock, x 10.
    pub x10: i64,
    /// A console's cycles over [`Self::x10`], x 10
    /// ([`super::field_console::prim_permille`]).
    pub console_delta_x10: i64,
    /// What the linked packets keep Mednafen's GPU, in half CPU cycles
    /// ([`gpu_packet_units`]); `0` unless the transform asks for it
    /// ([`DecoTransform::timed`]).
    pub gpu_units: u64,
    /// The primitives priced, by kind.
    pub kinds: [u32; 12],
}

/// The field's drawing area in the projection's own coordinates: the `224`
/// lines its display shows (the clip words of every captured field table).
const FIELD_CLIP: legaia_engine_system::gpu_draw_cost::mednafen::Clip = [0, 4, 319, 227];

/// What one linked packet keeps the GPU, on Mednafen's rules
/// (`gpu_draw_cost::mednafen`): the longer of its DMA and its drawing, in
/// half CPU cycles.
///
/// The texel fetches are estimated off the texture's gradients rather than
/// walked through the texture cache: a pixel misses as often as it leaves
/// the four-halfword block and the row the pixels beside it read.
pub fn gpu_packet_units(
    xy: [(i32, i32); 4],
    quad: bool,
    kind: u8,
    uv: [[u8; 2]; 4],
    page: u16,
) -> u64 {
    use legaia_engine_system::gpu_draw_cost::PolyKind;
    use legaia_engine_system::gpu_draw_cost::mednafen as med;
    // The descriptor row's shading (`0x8007326C + 8 * row`, byte `3 & 3`).
    let textured = !(12..=15).contains(&kind);
    let shaded = matches!(kind, 10 | 11 | 14 | 15 | 18 | 19);
    let kind = PolyKind {
        quad,
        shaded,
        textured,
        semi: false,
    };
    let texels_a_block = match (page >> 7) & 3 {
        0 => 16.0,
        1 => 8.0,
        _ => 4.0,
    };
    let tri = |i: [usize; 3], second: bool| {
        let c = i.map(|i| ([xy[i].0, xy[i].1], uv[i]));
        let [x0, y0, x1, y1] = FIELD_CLIP;
        let inside = c
            .iter()
            .all(|(p, _)| (x0..=x1).contains(&p[0]) && (y0..=y1).contains(&p[1]));
        let units = if inside {
            // No edge clips it: its spans add up to its area.
            let p = c.map(|(p, _)| p.map(i64::from));
            let twice = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1])
                - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
            twice.unsigned_abs() / if shaded || textured { 1 } else { 2 }
        } else {
            med::triangle_units(c, kind, FIELD_CLIP, None)
        };
        let misses = if textured && units > 0 {
            let d = |a: usize, k: usize| f64::from(c[a].0[k] - c[0].0[k]);
            let t = |a: usize, k: usize| f64::from(c[a].1[k]) - f64::from(c[0].1[k]);
            let den = d(1, 0) * d(2, 1) - d(2, 0) * d(1, 1);
            if den == 0.0 {
                0
            } else {
                let dx = |k| ((t(1, k) * d(2, 1) - t(2, k) * d(1, 1)) / den).abs();
                let dy = |k| ((t(2, k) * d(1, 0) - t(1, k) * d(2, 0)) / den).abs();
                let across = (dx(0) / texels_a_block + dx(1)).min(1.0);
                let down = (dy(1) + dy(0) / texels_a_block).min(1.0);
                // Two units a pixel, four a miss.
                (units as f64 / 2.0 * across * down * 4.0) as u64
            }
        } else {
            0
        };
        med::setup_units(kind, second) + units + misses
    };
    let mut draw = med::COMMAND_UNITS + tri([0, 1, 2], false);
    if quad {
        draw += tri([1, 2, 3], true);
    }
    draw.max(2 * (med::NODE_HEADER_CYCLES + kind.words()))
}

/// A pack mesh's primitives as the decoration pass's leaves walk them, its
/// objects' vertices flattened (each primitive indexes its own object's).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DecoGeom {
    pub verts: Vec<[i16; 3]>,
    pub prims: Vec<DecoPrim>,
    /// Each object's vertex count, in the order [`Self::verts`] holds them.
    pub object_verts: Vec<u32>,
    /// What [`PriceMemo`] knows the geometry by.
    pub stamp: GeomStamp,
}

/// A geometry's identity: fresh for every one built and every copy, so a copy
/// that is then changed ([`DecoGeom::morphed`]) is not taken for its source.
/// Two geometries compare, and print, by what they hold, whatever their stamps.
pub struct GeomStamp(u64);

impl std::fmt::Debug for GeomStamp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("_")
    }
}

impl Default for GeomStamp {
    fn default() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Self(NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }
}

impl Clone for GeomStamp {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for GeomStamp {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for GeomStamp {}

/// Everything a model's price is a function of, its bones apart.
#[derive(Debug, Clone, Copy, PartialEq)]
struct PriceKey {
    geom: u64,
    t: DecoTransform,
    cued: bool,
    offtest: bool,
    far: Option<bool>,
    /// The objects drawn of a posed model, `None` for a static mesh.
    posed: Option<Option<usize>>,
}

/// The models priced last, by everything their price depends on. A field
/// frame is priced as it opens and again behind its own tick, and a standing
/// camera sees a standing model alike frame after frame.
#[derive(Debug, Clone, Default)]
pub struct PriceMemo {
    held: Vec<Option<(PriceKey, Vec<Bone>, PrimPrice)>>,
}

/// One object's translation and Euler angles.
type Bone = ([i16; 3], [i16; 3]);

impl PriceMemo {
    /// Slots, each holding the last model that fell on it: several times what
    /// the fullest field draws.
    const SLOTS: usize = 1024;

    fn get(
        &mut self,
        key: PriceKey,
        bones: &[Bone],
        price: impl FnOnce() -> PrimPrice,
    ) -> PrimPrice {
        let mut h = key.geom;
        let mut mix =
            |v: i64| h = (h.rotate_left(5) ^ v as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
        key.t.tr.iter().for_each(|&v| mix(v));
        key.t.rot.m.iter().flatten().for_each(|&v| mix(v.into()));
        for (p, r) in bones {
            p.iter().chain(r).for_each(|&v| mix(v.into()));
        }
        if self.held.is_empty() {
            self.held.resize(Self::SLOTS, None);
        }
        let slot = &mut self.held[(h >> 54) as usize];
        if let Some((k, b, held)) = slot
            && *k == key
            && b == bones
        {
            return *held;
        }
        let new = price();
        let mut kept = slot.take().map(|(_, b, _)| b).unwrap_or_default();
        kept.clear();
        kept.extend_from_slice(bones);
        *slot = Some((key, kept, new));
        new
    }

    /// [`price_decoration`], held.
    pub fn decoration(
        &mut self,
        geom: &DecoGeom,
        t: &DecoTransform,
        cued: bool,
        offtest: bool,
        far: Option<bool>,
        scratch: &mut Vec<(i32, i32, i64)>,
    ) -> PrimPrice {
        let key = PriceKey {
            geom: geom.stamp.0,
            t: *t,
            cued,
            offtest,
            far,
            posed: None,
        };
        self.get(key, &[], || {
            price_decoration(geom, t, cued, offtest, far, scratch)
        })
    }

    /// [`PosedGeom::price`] of a model no morph lane moves, held.
    #[allow(clippy::too_many_arguments)]
    pub fn posed(
        &mut self,
        geom: &PosedGeom,
        cued: bool,
        offtest: bool,
        far: Option<bool>,
        objects: Option<usize>,
        bones: &[Bone],
        t: &DecoTransform,
        verts: &mut Vec<[i16; 3]>,
        scratch: &mut Vec<(i32, i32, i64)>,
    ) -> PrimPrice {
        let key = PriceKey {
            geom: geom.rest.stamp.0,
            t: *t,
            cued,
            offtest,
            far,
            posed: Some(objects),
        };
        self.get(key, bones, || {
            let still = |_, _| None;
            geom.price(cued, offtest, far, objects, bones, still, t, verts, scratch)
        })
    }
}

/// The field's ordering-table shift (`0x1F8003A4`) and near floor
/// (`0x1F80037E`), as the catalogued field states hold them: `ZSF3 = 0x555
/// >> 3`, `ZSF4 = 0x400 >> 3`, floor `0x10`.
const ZSF3: i64 = 0x555 >> 3;
const ZSF4: i64 = 0x400 >> 3;
const NEAR_FLOOR: i64 = 0x10;

/// How a primitive leaves its leaf.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// Dropped before any off-screen test: the winding, or the near floor.
    Rejected,
    /// Dropped by the off-screen test.
    RejectedOff,
    /// Linked, with or without the off-screen test on the way.
    Linked,
    LinkedOff,
}

/// Cycles a primitive costs by `(bank, kind, outcome)`, x 10: the
/// `prim k<kind> <bank> <outcome>` rows of the field-units table. `None`
/// where no profiled state took that path (the caller prices the pooled
/// figure there).
fn outcome_cycles_x10(cued: bool, kind: u8, o: Outcome) -> Option<i64> {
    use Outcome::*;
    let v = match (cued, kind, o) {
        (false, 12, Linked) => 1201,
        (false, 12, Rejected) => 734,
        (false, 13, Linked) => 1423,
        (false, 13, Rejected) => 978,
        (false, 14, Linked) => 1253,
        (false, 14, Rejected) => 663,
        (false, 15, Linked) => 1591,
        (false, 15, Rejected) => 965,
        (false, 16, Linked) => 1392,
        (false, 16, Rejected) => 727,
        (false, 17, Linked) => 1672,
        (false, 17, Rejected) => 969,
        (false, 18, Linked) => 1513,
        (false, 18, Rejected) => 722,
        (false, 19, Linked) => 1836,
        (false, 19, Rejected) => 967,
        (true, 12, Linked) => 1573,
        (true, 12, Rejected) => 743,
        (true, 13, Linked) => 1796,
        (true, 13, Rejected) => 975,
        (true, 14, LinkedOff) => 2642,
        (true, 14, Rejected) => 672,
        // No field state took it; the battle leaf table's off-screen
        // reject (`0x80044FDC`, `226`).
        (true, 14, RejectedOff) => 2260,
        (true, 15, LinkedOff) => 3040,
        (true, 15, Rejected) => 962,
        (true, 15, RejectedOff) => 2839,
        (true, 16, LinkedOff) => 2686,
        (true, 16, Rejected) => 724,
        (true, 16, RejectedOff) => 2390,
        (true, 17, LinkedOff) => 3022,
        (true, 17, Rejected) => 966,
        (true, 17, RejectedOff) => 2165,
        (true, 18, LinkedOff) => 2812,
        (true, 18, Rejected) => 808,
        (true, 18, RejectedOff) => 2475,
        (true, 19, Linked) => 2499,
        (true, 19, LinkedOff) => 3306,
        (true, 19, Rejected) => 961,
        (true, 19, RejectedOff) => 2096,
        _ => return None,
    };
    Some(v)
}

/// A leaf's paths, in PCSX-Redux cycles (`2` an instruction, `1` a data
/// access), counted off its disassembly from the loop's head to its
/// back-edge. Where the fate alone does not fix the path, the difference is
/// its own entry: [`QUAD_SECOND_HALF_CYCLES`], [`LeafPaths::far_sort`],
/// [`off_test_cycles`].
#[derive(Clone, Copy)]
struct LeafPaths {
    /// Dropped by the winding test.
    wound: i64,
    /// Dropped at the near floor, with no off-screen test before it.
    near: i64,
    /// Dropped by the off-screen test, the call to it apart.
    off: i64,
    /// Linked, the call to the off-screen test apart where one runs.
    linked: i64,
    /// What the far-corner sort (colour word `0x10000000`) costs over
    /// `AVSZ`, less `2` a corner that raises the maximum.
    far_sort: i64,
}

/// The paths of kind `kind`'s leaf: the opaque handlers
/// `0x80043658..0x80043F10`, the depth-cued ones `0x800448B0..0x80045584`,
/// and the light-source ones `0x8004409C..0x80044798`, which both banks
/// share. The Gouraud light-source leaves (`10` / `11`) take `AVSZ` whatever
/// the far-corner bit, and kind `11` calls the off-screen test in either
/// bank (`0x800446B4`).
/// A triangle the near floor drops runs on past its packet writes
/// (`0x800454D8..0x80045528`), so it costs twice a back face's `72`.
fn leaf_paths(cued: bool, kind: u8) -> Option<LeafPaths> {
    let p = |wound, near, off, linked, far_sort| LeafPaths {
        wound,
        near,
        off,
        linked,
        far_sort,
    };
    Some(match (cued, kind) {
        (_, 8) => p(73, 142, 0, 167, 17),
        (_, 9) => p(88, 124, 0, 202, 23),
        (_, 10) => p(67, 158, 0, 183, 0),
        (_, 11) => p(73, 107, 121, 248, 0),
        (false, 12) => p(72, 94, 0, 119, 0),
        (false, 13) => p(96, 115, 0, 140, 0),
        (false, 14) => p(66, 100, 0, 125, 0),
        (false, 15) => p(96, 109, 0, 158, 0),
        (false, 16) => p(72, 114, 0, 139, 0),
        (false, 17) => p(96, 118, 0, 165, 0),
        (false, 18) => p(72, 126, 0, 151, 0),
        (false, 19) => p(96, 109, 0, 183, 0),
        (true, 12) => p(73, 131, 0, 156, 17),
        (true, 13) => p(97, 148, 0, 173, 25),
        (true, 14) => p(67, 141, 157, 180, 17),
        (true, 15) => p(96, 125, 196, 219, 23),
        (true, 16) => p(72, 144, 160, 183, 15),
        (true, 17) => p(96, 124, 138, 211, 23),
        (true, 18) => p(72, 156, 172, 195, 17),
        (true, 19) => p(96, 129, 135, 239, 23),
        _ => return None,
    })
}

/// The paths of kind `kind`'s leaf in the kingdom overworld's bank (PROT
/// 0901, `0x801F7644..0x801F8960`), which the dispatcher picks for every
/// draw while `_DAT_1F800394 & 1` is up (`0x800435C0..0x80043600`), whatever
/// bank the colour word asks for. The leaves keep the depth-cued field ones'
/// tests and add the curvature table's screen-Y bend to every corner; the
/// off-screen test reads the bent corners, the winding the flat ones, and
/// the loose quad takes its near floor first and the test always.
fn overworld_leaf_paths(kind: u8) -> Option<LeafPaths> {
    let p = |wound, near, off, linked, far_sort| LeafPaths {
        wound,
        near,
        off,
        linked,
        far_sort,
    };
    Some(match kind {
        12 => p(73, 187, 0, 212, 17),
        13 => p(97, 227, 0, 252, 25),
        14 => p(72, 206, 222, 245, 15),
        15 => p(96, 124, 261, 292, 23),
        16 => p(67, 197, 213, 236, 17),
        17 => p(96, 125, 275, 298, 23),
        18 => p(72, 218, 234, 257, 17),
        19 => p(96, 129, 259, 320, 23),
        _ => return None,
    })
}

/// A quad kept on its second half's winding over one kept on its first.
const QUAD_SECOND_HALF_CYCLES: i64 = 6;
/// A tested kind-`19` quad the near floor drops, over an untested one
/// (`141` / `129`), and an untested one linked, under a tested one (`227` /
/// `239`): the test's call set-up.
const LOOSE_QUAD_TEST_CYCLES: i64 = 12;

/// Cycles of the off-screen test `FUN_80044798` over the corners in the
/// order it reads them: four edges in turn, each left at the first corner
/// inside it, the test ending on the first edge every corner is outside.
/// `true` when one is.
///
// REF: FUN_80044798 (its path, `0x80044798..0x800448AC`)
fn off_test_cycles(c: [(i32, i32); 4]) -> (i64, bool) {
    // The saves and the first corner unpack, then the restores.
    let mut cycles = 24 + 14;
    // Above, below, left of and right of the screen, each behind its set-up.
    for (edge, set_up) in [(0, 0), (1, 2), (2, 20), (3, 6)] {
        let outside = |&&(x, y): &&(i32, i32)| match edge {
            0 => y < 0,
            1 => y >= 0xF0,
            2 => x <= 0,
            _ => x >= 0x140,
        };
        let held = c.iter().take_while(outside).count() as i64;
        cycles += set_up + 4 * (held + 1);
        if held == 4 {
            return (cycles, true);
        }
    }
    (cycles + 2, false)
}

/// The leaf's cull shape, by kind and topology (the depth-cued handlers'
/// rules, `battle-stage-camera/frame-cost-census.md`, "The census"; the opaque handlers keep
/// the same winding and near tests and run no off-screen test).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Leaf {
    /// `NCLIP >= 0`, the near test, then (cued, kind `!= 12`) the
    /// off-screen test.
    Tri,
    /// Kinds `13` / `15` / `17`: kept on the first half's `NCLIP > 0` or the
    /// second's `< 0`, the near test, then (cued, kind `!= 13`) the
    /// off-screen test.
    QuadStrict,
    /// Kind `19`: kept on `>= 0` or the second half's `<= 0`, the off-screen
    /// test under the word's `0x40` bit, then the near test.
    QuadLoose,
    /// Kind `9`: the first half's `NCLIP >= 0` alone (`0x8004430C`), then
    /// the near test.
    QuadFirst,
    /// Kind `11`: the second half's winding alone, corners `1, 3, 2`
    /// (`0x80044668`), the near test, then the off-screen test.
    QuadSecond,
}

/// The composed transform of one decoration draw: the camera matrix times
/// the record's `Rx * Ry * Rz` (`FUN_80026988`), its translation the
/// camera's moved by the cell's world position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecoTransform {
    rot: GteMat3,
    tr: [i64; 3],
    h: u16,
    ofx: i32,
    ofy: i32,
    /// The overworld curvature table's build bias on a kingdom overworld,
    /// whose leaf bank bends every corner.
    bend: Option<i32>,
    /// The colour word's `0x08000000`: the leaves' winding mask loses its
    /// sign bit (`0x80043538..0x80043540`), so a back face is kept.
    double_sided: bool,
    /// Whether [`price_prims`] times the packets on the GPU as well.
    timed: bool,
    /// The object the model's look turns and its angles
    /// ([`Self::looking`]).
    look: Option<legaia_engine_field::actor_look::ActorLook>,
}

impl DecoTransform {
    pub fn new(view: &FieldGteView, pos: [i32; 3], angles: [u16; 3]) -> Self {
        let obj = legaia_render_kernels::battle_intro::euler_rot_psx((
            angles[0] as i16,
            angles[1] as i16,
            angles[2] as i16,
        ));
        let rot = view.rot.mul(&obj);
        let tr = std::array::from_fn(|r| {
            let s: i64 = (0..3)
                .map(|c| i64::from(view.rot.m[r][c]) * i64::from(pos[c]))
                .sum();
            i64::from(view.tr[r]) + (s >> 12)
        });
        Self {
            rot,
            tr,
            h: view.h,
            ofx: view.ofx,
            ofy: view.ofy,
            bend: None,
            look: None,
            double_sided: false,
            timed: false,
        }
    }

    /// [`Self::new`] for a camera-facing cell (`+0x12 & 0x380`): the pass
    /// builds its matrix off the base with the flagged camera turns left out
    /// (`0x801F770C..0x801F779C`), which `turned` is, and keeps the full
    /// camera's translation of the cell.
    pub fn facing_cell(
        view: &FieldGteView,
        turned: &GteMat3,
        pos: [i32; 3],
        angles: [u16; 3],
    ) -> Self {
        let placed = Self::new(view, pos, [0; 3]);
        let own = Self::new(
            &FieldGteView {
                rot: *turned,
                ..*view
            },
            [0; 3],
            angles,
        );
        Self {
            rot: own.rot,
            ..placed
        }
    }

    /// The transform of a draw through the overworld's leaf bank, its
    /// curvature table built at `bias` (`None`: the field's banks).
    pub fn bent(mut self, bias: Option<i16>) -> Self {
        self.bend = bias.map(i32::from);
        self
    }

    /// The transform of a draw whose colour word's top byte is `mode`.
    pub fn mode(mut self, mode: u32) -> Self {
        self.double_sided = mode & 8 != 0;
        self
    }

    /// The transform of a draw whose packets the GPU's time counts too.
    pub fn timed(mut self, on: bool) -> Self {
        self.timed = on;
        self
    }

    /// The transform of a posed model whose side buffer turns one object by
    /// `look` ahead of the clip's angles (`0x8001BB48..0x8001BB88`).
    pub fn looking(mut self, look: Option<legaia_engine_field::actor_look::ActorLook>) -> Self {
        self.look = look;
        self
    }

    /// The draw origin's view depth.
    pub fn depth(&self) -> i64 {
        self.tr[2]
    }

    /// The transform with the actor's render scale `+0x72` on it
    /// (`ScaleMatrix` over `(s, s, s)`, `0x8001B268..0x8001B288`). At `0`
    /// every vertex lands on the origin, so every winding product is `0`:
    /// the triangle and loose-quad leaves keep such a primitive and link it.
    pub fn scaled(mut self, s: u16) -> Self {
        if s != 0x1000 {
            for c in self.rot.m.iter_mut().flatten() {
                *c = ((i64::from(*c) * i64::from(s)) >> 12) as _;
            }
        }
        self
    }

    /// [`Self::new`] for a camera-relative node (`+0x52 & 0x780`,
    /// `FUN_8001CF50`): its matrix drops the camera's turns and keeps the
    /// base matrix's scale, so its angles turn it in eye space.
    pub fn facing(view: &FieldGteView, pos: [i32; 3], angles: [u16; 3]) -> Self {
        let mut t = Self::new(view, pos, angles);
        let base = FieldGteView::field_base().m[0][0];
        let obj = legaia_render_kernels::battle_intro::euler_rot_psx((
            angles[0] as i16,
            angles[1] as i16,
            angles[2] as i16,
        ));
        for (row, from) in t.rot.m.iter_mut().zip(obj.m) {
            for (c, v) in row.iter_mut().zip(from) {
                *c = ((i64::from(v) * i64::from(base)) >> 12) as _;
            }
        }
        t
    }

    /// This transform for object `i` of a posed model: the state the walk
    /// loads ahead of it, whose translation and turns are floored on their
    /// own (`FUN_8001BE80`). The look's turns run between the translation
    /// and the clip's own, in the order z, y, x.
    ///
    /// REF: FUN_8001BE80, FUN_8001B964
    pub(super) fn at_bone(&self, i: usize, bone: &([i16; 3], [i16; 3])) -> Self {
        use legaia_render_kernels::gte::pose_bone;
        let tr = self.tr.map(|v| v as i32);
        let placed = pose_bone(&self.rot, tr, *bone);
        let rot = match self.look.filter(|l| usize::try_from(l.object) == Ok(i)) {
            Some(l) => {
                let looked = pose_bone(&self.rot, tr, ([0; 3], l.angles)).rot;
                pose_bone(&looked, tr, *bone).rot
            }
            None => placed.rot,
        };
        Self {
            rot,
            tr: placed.tr.map(i64::from),
            look: None,
            ..*self
        }
    }

    /// Whether the off-screen test drops a quad of these corners: all four
    /// outside one edge of the screen.
    pub fn quad_off_screen(&self, verts: [[i16; 3]; 4]) -> bool {
        let bend = |sz: i64| {
            self.bend.map_or(0, |bias| {
                legaia_render_kernels::overworld_curvature::curvature_at(sz as i32) + bias
            })
        };
        off_test_cycles(verts.map(|v| {
            let (x, y, sz) = self.project(v);
            (x, y + bend(sz))
        }))
        .1
    }

    /// What the sprite arm's one quad costs in its leaf: the Gouraud one
    /// (kind `19`) or the flat one (`15`), depth-cued, sorted by its
    /// far corner (`far`), with the off-screen test its word `0xC9` asks for.
    pub fn sprite_quad_price(&self, verts: [[i16; 3]; 4], gouraud: bool, far: bool) -> PrimPrice {
        let prim = DecoPrim {
            v: [0, 1, 2, 3],
            quad: true,
            kind: if gouraud { 19 } else { 15 },
            uv: [[0; 2]; 4],
            page: 0,
        };
        let corners = verts.map(|v| self.project(v));
        price_projected(&corners, &[prim], self, true, true, Some(far))
    }

    /// `RTPS` of an object-local vertex: the screen pair and `SZ`.
    fn project(&self, v: [i16; 3]) -> (i32, i32, i64) {
        let mac: [i64; 3] = std::array::from_fn(|r| {
            let s: i64 = (0..3)
                .map(|c| i64::from(self.rot.m[r][c]) * i64::from(v[c]))
                .sum();
            ((self.tr[r] << 12) + s) >> 12
        });
        let ir = mac.map(|m| m.clamp(-0x8000, 0x7FFF));
        let sz = mac[2].clamp(0, 0xFFFF);
        let (div, _) = legaia_render_kernels::gte::divide::gte_divide(self.h, sz as u16);
        let screen = |of: i32, ir: i64| {
            (((i64::from(of) << 16) + ir * div) >> 16).clamp(-0x400, 0x3FF) as i32
        };
        (screen(self.ofx, ir[0]), screen(self.ofy, ir[1]), sz)
    }
}

/// The cycles `geom` costs through the decoration leaves under `t`, x 10,
/// with the primitives it priced by kind; a primitive with no outcome row
/// is left to the pooled figure (not counted in either).
///
/// `far` is `None` to price each fate at its profiled mean, or the colour
/// word's far-corner sort bit to price the path the primitive takes
/// (`WorldToggles::field_cost_exact_paths`).
pub fn price_decoration(
    geom: &DecoGeom,
    t: &DecoTransform,
    cued: bool,
    offtest: bool,
    far: Option<bool>,
    scratch: &mut Vec<(i32, i32, i64)>,
) -> PrimPrice {
    price_prims(&geom.verts, &geom.prims, t, cued, offtest, far, scratch)
}

/// [`price_decoration`] over a mesh's vertices and primitives held apart:
/// a [`PosedGeom`] poses its vertices each frame over primitives fixed at
/// scene entry.
pub fn price_prims(
    verts: &[[i16; 3]],
    prims: &[DecoPrim],
    t: &DecoTransform,
    cued: bool,
    offtest: bool,
    far: Option<bool>,
    scratch: &mut Vec<(i32, i32, i64)>,
) -> PrimPrice {
    scratch.clear();
    scratch.extend(verts.iter().map(|&v| t.project(v)));
    price_projected(scratch, prims, t, cued, offtest, far)
}

/// [`price_prims`] over corners already projected: the screen pair and `SZ`
/// of each vertex `prims` names.
fn price_projected(
    c: &[(i32, i32, i64)],
    prims: &[DecoPrim],
    t: &DecoTransform,
    cued: bool,
    offtest: bool,
    far: Option<bool>,
) -> PrimPrice {
    // The overworld's one bank is depth-cued and priced by its own paths.
    let (cued, far) = if t.bend.is_some() {
        (true, Some(far.unwrap_or(false)))
    } else {
        (cued, far)
    };
    let nclip = |a: (i32, i32, i64), b: (i32, i32, i64), d: (i32, i32, i64)| -> i32 {
        let (ax, ay, bx, by, cx, cy) = (
            i64::from(a.0),
            i64::from(a.1),
            i64::from(b.0),
            i64::from(b.1),
            i64::from(d.0),
            i64::from(d.1),
        );
        (ax * by + bx * cy + cx * ay - ax * cy - bx * ay - cx * by) as i32
    };
    let mut out = PrimPrice::default();
    for p in prims {
        let n = if p.quad { 4 } else { 3 };
        let mut k = [(0i32, 0i32, 0i64); 4];
        let mut whole = true;
        for (i, slot) in k.iter_mut().enumerate().take(n) {
            match c.get(usize::from(p.v[i])) {
                Some(&x) => *slot = x,
                None => whole = false,
            }
        }
        if !whole {
            continue;
        }
        let k = &k[..n];
        let leaf = match (p.quad, p.kind) {
            (false, _) => Leaf::Tri,
            (true, 19) => Leaf::QuadLoose,
            (true, 9) => Leaf::QuadFirst,
            (true, 11) => Leaf::QuadSecond,
            (true, _) => Leaf::QuadStrict,
        };
        let first = nclip(k[0], k[1], k[2]);
        // The screen corners the off-screen test reads.
        let seen: [(i32, i32); 4] = std::array::from_fn(|i| {
            k.get(i).map_or((0, 0), |x| {
                let bend = t.bend.map_or(0, |bias| {
                    legaia_render_kernels::overworld_curvature::curvature_at(x.2 as i32) + bias
                });
                (x.0, x.1 + bend)
            })
        });
        let faced = match leaf {
            Leaf::QuadStrict if t.double_sided => first != 0,
            _ if t.double_sided => true,
            Leaf::Tri => first >= 0,
            Leaf::QuadStrict => first > 0 || nclip(k[1], k[2], k[3]) < 0,
            Leaf::QuadLoose => first >= 0 || nclip(k[1], k[2], k[3]) <= 0,
            Leaf::QuadFirst => first >= 0,
            Leaf::QuadSecond => nclip(k[1], k[3], k[2]) >= 0,
        };
        let sum: i64 = k.iter().map(|x| x.2).sum();
        let otz = if p.quad {
            (ZSF4 * sum) >> 12
        } else {
            (ZSF3 * sum) >> 12
        };
        // The colour word's top byte holds the sort bit whichever bank it
        // picks, and the light-source leaves are in both.
        let far_sort = far == Some(true) && if p.kind < 12 { p.kind < 10 } else { cued };
        // The far-corner sort's key is the deepest corner's, over the same
        // shift (`0x800454C4..0x800454D4`, `0x1F8003A4`).
        let near = if far_sort {
            k.iter().map(|x| x.2).max().unwrap_or(0) >> 3 < NEAR_FLOOR
        } else {
            otz < NEAR_FLOOR
        };
        let off = || {
            let all = |f: &dyn Fn(&(i32, i32)) -> bool| seen[..n].iter().all(f);
            all(&|x| x.1 < 0)
                || all(&|x| x.1 >= 0xF0)
                || all(&|x| x.0 <= 0)
                || all(&|x| x.0 >= 0x140)
        };
        let tested = leaf == Leaf::QuadSecond
            || cued
                && match leaf {
                    Leaf::Tri => p.kind > 12,
                    Leaf::QuadStrict => p.kind != 13,
                    Leaf::QuadLoose => offtest || t.bend.is_some(),
                    Leaf::QuadFirst | Leaf::QuadSecond => false,
                };
        // Which leaves run the test ahead of the near floor.
        let test_first = leaf == Leaf::QuadLoose && t.bend.is_none();
        let o = if !faced {
            Outcome::Rejected
        } else if test_first {
            if tested && off() {
                Outcome::RejectedOff
            } else if near {
                Outcome::Rejected
            } else if tested {
                Outcome::LinkedOff
            } else {
                Outcome::Linked
            }
        } else if near {
            Outcome::Rejected
        } else if tested && off() {
            Outcome::RejectedOff
        } else if tested {
            Outcome::LinkedOff
        } else {
            Outcome::Linked
        };
        let paths = if t.bend.is_some() {
            overworld_leaf_paths(p.kind)
        } else {
            leaf_paths(cued, p.kind)
        };
        let exact = far.and(paths).map(|l| {
            if !faced {
                return l.wound * 10;
            }
            let first_kept = match leaf {
                _ if t.double_sided => true,
                Leaf::Tri => true,
                Leaf::QuadStrict => first > 0,
                Leaf::QuadLoose => first >= 0,
                Leaf::QuadFirst | Leaf::QuadSecond => true,
            };
            let mut c = if first_kept {
                0
            } else {
                QUAD_SECOND_HALF_CYCLES
            };
            if far_sort {
                // The running maximum over the corners' depths in order.
                let mut top = k[0].2;
                c += l.far_sort;
                for x in &k[1..] {
                    if x.2 > top {
                        top = x.2;
                        c += 2;
                    }
                }
            }
            // The test runs ahead of the near floor on the field's loose
            // quad only.
            let at = |i: usize| seen[i];
            let corners = if leaf == Leaf::QuadSecond {
                [at(1), at(3), at(2), at(0)]
            } else if p.quad {
                [at(0), at(1), at(2), at(3)]
            } else {
                [at(2), at(0), at(1), at(2)]
            };
            let test = |c: &mut i64| {
                let (cycles, _) = off_test_cycles(corners);
                *c += cycles;
            };
            c += match o {
                Outcome::RejectedOff => {
                    test(&mut c);
                    l.off
                }
                Outcome::LinkedOff => {
                    test(&mut c);
                    l.linked
                }
                Outcome::Linked if test_first && cued => l.linked - LOOSE_QUAD_TEST_CYCLES,
                Outcome::Linked => l.linked,
                Outcome::Rejected if test_first && tested => {
                    test(&mut c);
                    l.near + LOOSE_QUAD_TEST_CYCLES
                }
                Outcome::Rejected => l.near,
            };
            c * 10
        });
        if let Some(v) = exact.or_else(|| outcome_cycles_x10(cued, p.kind, o)) {
            use super::field_console::{Fate, prim_permille};
            let fate = match o {
                Outcome::Rejected => Fate::Rejected,
                Outcome::RejectedOff => Fate::OffScreen,
                Outcome::Linked | Outcome::LinkedOff => Fate::Linked,
            };
            out.x10 += v;
            out.console_delta_x10 += v * (prim_permille(cued, p.kind, fate) - 1000) / 1000;
            out.kinds[usize::from(p.kind - 8)] += 1;
        }
        if t.timed && matches!(o, Outcome::Linked | Outcome::LinkedOff) {
            out.gpu_units += gpu_packet_units(seen, p.quad, p.kind, p.uv, p.page);
        }
    }
    out
}

/// Each mesh's [`DecoGeom`] by its bytes ([`legaia_engine_scene::mesh_memo`]):
/// a scene built again from mostly the same meshes walks each once.
static GEOM_MEMO: legaia_engine_scene::mesh_memo::MeshMemo<DecoGeom> =
    legaia_engine_scene::mesh_memo::MeshMemo::new(32 << 20);

impl DecoGeom {
    /// Start a scene build for [`Self::shared`]'s memo.
    pub fn begin_build() {
        GEOM_MEMO.begin_build();
    }

    /// [`Self::from_tmd`], kept by the mesh's bytes across scene builds.
    pub fn shared(tmd: &legaia_tmd::Tmd, raw: &[u8]) -> std::sync::Arc<Self> {
        let key = legaia_engine_scene::mesh_memo::ContentKey::of_tmd(tmd, raw);
        GEOM_MEMO.get_or(key, || {
            let g = Self::from_tmd(tmd, raw);
            let bytes = g.verts.len() * std::mem::size_of::<[i16; 3]>()
                + g.prims.len() * std::mem::size_of::<DecoPrim>()
                + g.object_verts.len() * 4;
            (g, bytes)
        })
    }

    /// Every object of `tmd`, its vertices flattened in object order and
    /// each primitive re-based into them.
    pub fn from_tmd(tmd: &legaia_tmd::Tmd, raw: &[u8]) -> Self {
        Self::from_objects(&tmd.objects, raw)
    }

    /// [`Self::from_tmd`] over the first objects of a mesh only.
    fn from_objects(objects: &[legaia_tmd::Object], raw: &[u8]) -> Self {
        let mut out = Self::default();
        for o in objects {
            let base = out.verts.len();
            out.verts.extend(o.vertices.iter().map(|v| [v.x, v.y, v.z]));
            out.object_verts.push(o.vertices.len() as u32);
            let n_vert = o.header.n_vert;
            for g in legaia_tmd::legaia_prims::iter_groups_lenient(
                raw,
                o.primitives_byte_offset,
                o.primitives_byte_size,
            ) {
                let kind = (g.header.flags >> 1) as u8;
                if !(8..=19).contains(&kind) {
                    continue;
                }
                for p in &g.prims {
                    let idx = p.vertex_indices();
                    if idx.iter().any(|&i| u32::from(i) >= n_vert) || !(3..=4).contains(&idx.len())
                    {
                        continue;
                    }
                    let at = |i: usize| (base + usize::from(idx[i.min(idx.len() - 1)])) as u16;
                    let uvs = &p.uvs[..];
                    let uv =
                        |i: usize| uvs.get(i.min(idx.len() - 1)).map_or([0; 2], |t| [t.0, t.1]);
                    out.prims.push(DecoPrim {
                        v: [at(0), at(1), at(2), at(3)],
                        quad: idx.len() == 4,
                        kind,
                        uv: [uv(0), uv(1), uv(2), uv(3)],
                        page: p.tsb,
                    });
                }
            }
        }
        out
    }

    /// The mesh with each object's vertices moved by the deltas `morph`
    /// hands for it (the op-`0x4B` morph stage `FUN_8001C604`, which the draw
    /// walk runs ahead of the leaves).
    ///
    /// REF: FUN_8001C604
    pub fn morphed(&self, morph: impl Fn(usize, usize) -> Vec<[i16; 3]>) -> Self {
        let mut out = self.clone();
        let mut at = 0usize;
        for (i, &n) in self.object_verts.iter().enumerate() {
            let n = n as usize;
            for (v, d) in out.verts[at..at + n].iter_mut().zip(morph(i, n)) {
                *v = std::array::from_fn(|k| v[k].wrapping_add(d[k]));
            }
            at += n;
        }
        out
    }
}

/// One object's vertices posed at its bone's rigid transform `(pos, rot)`
/// (`R = Rz . Ry . Rx`, then `+ pos`).
pub(super) fn pose_object(verts: &mut [[i16; 3]], (p, r): &([i16; 3], [i16; 3])) {
    const A2R: f32 = std::f32::consts::TAU / 4096.0;
    let (sx, cx) = (f32::from(r[0]) * A2R).sin_cos();
    let (sy, cy) = (f32::from(r[1]) * A2R).sin_cos();
    let (sz, cz) = (f32::from(r[2]) * A2R).sin_cos();
    for v in verts {
        let q = legaia_tmd::mesh::rot_zyx(
            [f32::from(v[0]), f32::from(v[1]), f32::from(v[2])],
            cx,
            sx,
            cy,
            sy,
            cz,
            sz,
        );
        *v = std::array::from_fn(|k| {
            (q[k] + f32::from(p[k])).round().clamp(-32768.0, 32767.0) as i16
        });
    }
}

/// A clip-posed model as the leaves walk it: its mesh at rest and each
/// object's vertex count, posed at whatever pose the actor's clip holds on
/// the frame ([`Self::price`]). The party heads and the player draw through
/// the animated renderer at the live clip's per-object matrices
/// (`FUN_8001B964`), so their screen footprint is the pose's, not a rest key's.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PosedGeom {
    pub rest: DecoGeom,
    /// Each object's vertices and primitives, in the order [`Self::rest`]
    /// holds them.
    pub object_verts: Vec<u32>,
    pub object_prims: Vec<u32>,
}

impl PosedGeom {
    /// The first `live` objects of `tmd` (a party head's list draws its first
    /// ten, `FUN_8001E890`).
    pub fn from_tmd(tmd: &legaia_tmd::Tmd, raw: &[u8], live: usize) -> Self {
        let objects = &tmd.objects[..tmd.objects.len().min(live)];
        let mut rest = DecoGeom::default();
        let mut object_prims = Vec::with_capacity(objects.len());
        for o in objects {
            let one = DecoGeom::from_objects(std::slice::from_ref(o), raw);
            let base = rest.verts.len() as u16;
            object_prims.push(one.prims.len() as u32);
            rest.prims.extend(one.prims.into_iter().map(|mut p| {
                p.v = p.v.map(|v| v + base);
                p
            }));
            rest.verts.extend(one.verts);
            rest.object_verts.extend(one.object_verts);
        }
        Self {
            rest,
            object_verts: objects.iter().map(|o| o.vertices.len() as u32).collect(),
            object_prims,
        }
    }

    /// The cycles the mesh's first `objects` objects (all of them for
    /// `None`) cost through the depth-cued leaves (`cued`, a model drawn
    /// with a tint or a colour word's mode byte) or the opaque ones, posed
    /// at `bones` under `t`, x 10, and the primitives priced by kind
    /// ([`price_prims`]). An
    /// object past `bones` stays at rest. `morph` hands an object's vertex
    /// deltas (the op-`0x4B` morph stage, `FUN_8001C604`, which substitutes
    /// the vertices before the object's matrix applies), `None` for none.
    #[allow(clippy::too_many_arguments)]
    pub fn price(
        &self,
        cued: bool,
        offtest: bool,
        far: Option<bool>,
        objects: Option<usize>,
        bones: &[([i16; 3], [i16; 3])],
        morph: impl Fn(usize, usize) -> Option<Vec<[i16; 3]>>,
        t: &DecoTransform,
        verts: &mut Vec<[i16; 3]>,
        scratch: &mut Vec<(i32, i32, i64)>,
    ) -> PrimPrice {
        let n_prims = self.project_into(objects, bones, morph, t, verts, scratch);
        price_projected(scratch, &self.rest.prims[..n_prims], t, cued, offtest, far)
    }

    /// The cycles the same objects cost through the clip arm's renderer
    /// `FUN_8002735C`, its set-up and groups apart ([`clip_prims_cycles`]).
    #[allow(clippy::too_many_arguments)]
    pub fn clip_price(
        &self,
        objects: Option<usize>,
        bones: &[([i16; 3], [i16; 3])],
        morph: impl Fn(usize, usize) -> Option<Vec<[i16; 3]>>,
        t: &DecoTransform,
        slab: &ClipSlab,
        verts: &mut Vec<[i16; 3]>,
        scratch: &mut Vec<(i32, i32, i64)>,
        recompiler: bool,
    ) -> u32 {
        let n_prims = self.project_into(objects, bones, morph, t, verts, scratch);
        // The slab's own transform takes the clip's angles alone
        // (`0x8001C2C4..0x8001C330`), so a look does not move its corners.
        let mut at = 0usize;
        for (i, &n) in self.object_verts.iter().enumerate() {
            let end = (at + n as usize).min(verts.len());
            if let Some(bone) = bones.get(i) {
                pose_object(&mut verts[at..end], bone);
            }
            at = end;
        }
        clip_prims_cycles(
            verts,
            scratch,
            &self.rest.prims[..n_prims],
            t,
            slab,
            recompiler,
        )
    }

    /// The corners of the first `objects` objects as the leaves read them,
    /// each object through its own bone's state, into `scratch`, their
    /// object-local vertices (morphed) into `verts`, and how many primitives
    /// they hold. The matrices floor at every step, so a small primitive's
    /// winding hangs on the order: a model posed in whole model units and
    /// projected through the actor's matrix keeps a few faces more or fewer.
    fn project_into(
        &self,
        objects: Option<usize>,
        bones: &[([i16; 3], [i16; 3])],
        morph: impl Fn(usize, usize) -> Option<Vec<[i16; 3]>>,
        t: &DecoTransform,
        verts: &mut Vec<[i16; 3]>,
        scratch: &mut Vec<(i32, i32, i64)>,
    ) -> usize {
        let objects = objects.unwrap_or(usize::MAX).min(self.object_verts.len());
        let n_prims: usize = self.object_prims[..objects]
            .iter()
            .map(|&n| n as usize)
            .sum();
        verts.clear();
        scratch.clear();
        for (i, &n) in self.object_verts[..objects].iter().enumerate() {
            let (at, n) = (verts.len(), n as usize);
            verts.extend_from_slice(&self.rest.verts[at..at + n]);
            if let Some(d) = morph(i, n) {
                for (v, d) in verts[at..].iter_mut().zip(d) {
                    *v = std::array::from_fn(|k| v[k].wrapping_add(d[k]));
                }
            }
            let own = bones.get(i).map_or(*t, |b| t.at_bone(i, b));
            scratch.extend(verts[at..].iter().map(|&v| own.project(v)));
        }
        n_prims
    }
}

/// The slab an object-effect row keeps of a model, in effect space.
pub struct ClipSlab {
    pub effect: EffectTransform,
    pub lo: i32,
    pub hi: i32,
}

/// What the clip arm's renderer costs over `prims` posed at `verts`, each by
/// the path it takes, counted from the disassembly (`2` cycles an
/// instruction, `1` a data access):
///
/// - a primitive turned away (`NCLIP < 0`, `0x8002755C` / `0x8002792C`) is
///   `76`;
/// - one that faces the camera is staged (`410` a triangle, `460` a quad,
///   with its colour arm by the descriptor's kind) and walked by the slab
///   test `FUN_80027F00`: `101`, `40` a corner, `42` more for a corner
///   inside, and for one outside `11` a neighbour asked plus the crossing
///   `FUN_80029724` where the edge meets the slab;
/// - three corners or more go to the linker `FUN_80027C6C`: `51`, then a
///   triangle fan at `79` each by its packet's arm and `79` more to link one
///   inside the depth range.
///
/// PCSX-Redux's recompiler leaves one access of the slab test and two of the
/// linker free (`retail-exec frame-cost --hist` with and without
/// `--recompiler-clock`).
///
/// REF: FUN_8002735C, FUN_80027F00, FUN_80029724, FUN_80027C6C
fn clip_prims_cycles(
    verts: &[[i16; 3]],
    screen: &[(i32, i32, i64)],
    prims: &[DecoPrim],
    t: &DecoTransform,
    slab: &ClipSlab,
    recompiler: bool,
) -> u32 {
    let (slab_saved, link_saved) = if recompiler { (1, 2) } else { (0, 0) };
    // The descriptor row's shading (`0x8007326C + 8 * row`, byte `3 & 3`):
    // bit `0` textured, bit `1` Gouraud.
    const ROW_SHADING: [u8; 6] = [1, 3, 0, 2, 1, 3];
    const CULLED: u32 = 76;
    const TRI: u32 = 410;
    const QUAD: u32 = 460;
    const TRI_COLOURS: [u32; 4] = [107, 115, 134, 143];
    const QUAD_COLOURS: [u32; 4] = [107, 159, 189, 210];
    const FAN: [u32; 4] = [34, 52, 46, 76];
    let mut total = 0u32;
    for p in prims {
        let n = if p.quad { 4 } else { 3 };
        let Some(c) = p.v[..n]
            .iter()
            .map(|&i| verts.get(usize::from(i)).copied())
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        let s: [(i32, i32, i64); 3] = std::array::from_fn(|i| screen[usize::from(p.v[i])]);
        let winding = (i64::from(s[1].0) - i64::from(s[0].0))
            * (i64::from(s[2].1) - i64::from(s[0].1))
            - (i64::from(s[2].0) - i64::from(s[0].0)) * (i64::from(s[1].1) - i64::from(s[0].1));
        if winding < 0 {
            total += CULLED;
            continue;
        }
        let shading = ROW_SHADING[usize::from((p.kind.wrapping_sub(8) >> 1).min(5))];
        let colours = if p.quad { QUAD_COLOURS } else { TRI_COLOURS };
        total += if p.quad { QUAD } else { TRI } + colours[usize::from(shading)];
        // The ring in walk order: `v0, v1, v3, v2` for a quad.
        let order: &[usize] = if p.quad { &[0, 1, 3, 2] } else { &[0, 1, 2] };
        let ring: Vec<ClipCorner> = order
            .iter()
            .map(|&i| ClipCorner {
                v: c[i],
                uv: [0; 2],
                rgb: [0; 3],
                y: slab.effect.y(c[i]),
            })
            .collect();
        let crossing =
            84 + if shading & 1 != 0 { 44 } else { 0 } + 4 + if shading & 2 != 0 { 65 } else { 8 };
        total += 101 - slab_saved;
        for k in 0..n {
            let (y, prev, next) = (ring[k].y, ring[(k + n - 1) % n].y, ring[(k + 1) % n].y);
            total += 40;
            let mut side = |out: bool, prev_in: bool, next_in: bool| {
                if out {
                    total += 22;
                    total += if prev_in { 25 + crossing } else { 0 };
                    total += if next_in { 23 + 2 + crossing } else { 0 };
                }
            };
            side(y < slab.lo, slab.lo < prev, slab.lo < next);
            side(slab.hi < y, prev < slab.hi, next < slab.hi);
            if (slab.lo..=slab.hi).contains(&y) {
                total += 42;
            }
        }
        let kept = legaia_render_kernels::gte::clip_ring(&ring, slab.lo, slab.hi, false, false);
        if kept.len() < 3 {
            continue;
        }
        total += 30 + 6 + 15 + 12 + 9 - link_saved;
        let depth: Vec<i64> = kept.iter().map(|(_, c)| t.project(c.v).2).collect();
        for w in depth[1..].windows(2) {
            let otz = (ZSF3 * (depth[0] + w[0] + w[1])) >> 12;
            total += 55 + FAN[usize::from(shading)] + 14 + 10;
            if otz > NEAR_FLOOR {
                total += 4 + if otz < 0x4000 { 75 } else { 0 };
            }
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A camera at the origin looking down `+Z` (the field base matrix, no
    /// rotation), `H = 256`.
    fn view() -> FieldGteView {
        FieldGteView::from_globals(
            [0, 0, 0],
            [0, 0, 0],
            [0, 0, 0],
            &FieldGteView::field_base(),
            256,
            160,
            120,
        )
    }

    /// One kind-17 quad at depth `z`, wound so it faces the camera when
    /// `front`.
    fn quad(front: bool) -> DecoGeom {
        let v = vec![[-20, -20, 0], [20, -20, 0], [-20, 20, 0], [20, 20, 0]];
        let order = if front { [0, 1, 2, 3] } else { [1, 0, 3, 2] };
        DecoGeom {
            verts: v,
            prims: vec![DecoPrim {
                v: order,
                quad: true,
                kind: 17,
                uv: [[0; 2]; 4],
                page: 0,
            }],
            object_verts: vec![4],
            ..Default::default()
        }
    }

    /// A cell's copy of a model shares its file and draws the first object
    /// alone: neither may be priced on the geometry of the other.
    #[test]
    fn a_mesh_cut_to_its_first_object_has_its_own_geometry() {
        let object = |n: usize| legaia_tmd::Object {
            header: legaia_tmd::ObjectHeader {
                vert_top: 0,
                n_vert: n as u32,
                normal_top: 0,
                n_normal: 0,
                prim_top: 0,
                n_primitive: 0,
                scale: 0,
            },
            vertices: vec![
                legaia_tmd::Vector {
                    x: 1,
                    y: 2,
                    z: 3,
                    _pad: 0
                };
                n
            ],
            normals: Vec::new(),
            primitives_byte_offset: 0,
            primitives_byte_size: 0,
            claimed_n_primitive: 0,
            primitives_psx_walk: None,
        };
        let whole = legaia_tmd::Tmd {
            header: legaia_tmd::Header {
                id: 0x8000_0002,
                flags: 0,
                nobj: 2,
                flist_bit_set: true,
            },
            objects: vec![object(3), object(5)],
        };
        let mut cut = whole.clone();
        cut.objects.truncate(1);
        let raw = b"a_mesh_cut_to_its_first_object";
        assert_eq!(DecoGeom::shared(&whole, raw).verts.len(), 8);
        assert_eq!(DecoGeom::shared(&cut, raw).verts.len(), 3);
    }

    /// A morph lane that turns a quad over takes it off the winding reject:
    /// the leaf prices the staged vertices, not the authored ones.
    #[test]
    fn a_morphed_quad_is_priced_on_its_staged_vertices() {
        let mut scratch = Vec::new();
        let t = DecoTransform::new(&view(), [0, 0, 400], [0, 0, 0]);
        let mut price = |g: &DecoGeom| price_decoration(g, &t, true, true, None, &mut scratch).x10;
        let rest = quad(false);
        let turned = rest.morphed(|object, n| {
            assert_eq!((object, n), (0, 4));
            vec![[40, 0, 0], [-40, 0, 0], [40, 0, 0], [-40, 0, 0]]
        });
        assert_eq!(rest.verts[0], [-20, -20, 0]);
        assert!(price(&turned) > price(&rest));
        assert_eq!(price(&turned), price(&quad(true)));
    }

    #[test]
    fn a_primitive_costs_the_path_its_leaf_takes() {
        let mut scratch = Vec::new();
        let at = |z: i32| DecoTransform::new(&view(), [0, 0, z], [0, 0, 0]);
        // On screen, facing: linked through the tested cued leaf.
        let PrimPrice {
            x10: c, kinds: k, ..
        } = price_decoration(&quad(true), &at(400), true, true, None, &mut scratch);
        assert_eq!((c, k[17 - 8]), (3022, 1));
        // Back-facing: rejected before the test.
        let PrimPrice { x10: c, .. } =
            price_decoration(&quad(false), &at(400), true, true, None, &mut scratch);
        assert_eq!(c, 966);
        // The opaque bank runs no test.
        let PrimPrice { x10: c, .. } =
            price_decoration(&quad(true), &at(400), false, false, None, &mut scratch);
        assert_eq!(c, 1672);
        // Wholly off to the side: the test drops it.
        let side = DecoTransform::new(&view(), [600, 0, 400], [0, 0, 0]);
        let PrimPrice { x10: c, .. } =
            price_decoration(&quad(true), &side, true, true, None, &mut scratch);
        assert_eq!(c, 2165);
    }

    /// A kingdom overworld's leaf bank prices its own paths whatever bank the
    /// caller names, and its bend moves the corners the off-screen test reads.
    #[test]
    fn an_overworld_primitive_costs_its_own_banks_path() {
        let mut scratch = Vec::new();
        let paths = overworld_leaf_paths(17).unwrap();
        let at = |x: i32| DecoTransform::new(&view(), [x, 0, 400], [0, 0, 0]).bent(Some(0));
        let mut price = |g: &DecoGeom, t: &DecoTransform| {
            price_decoration(g, t, false, false, None, &mut scratch).x10
        };
        let back = price(&quad(false), &at(0));
        assert_eq!(back, 10 * paths.wound);
        let drawn = price(&quad(true), &at(0));
        assert!(drawn >= 10 * paths.linked, "{drawn}");
        let side = price(&quad(true), &at(600));
        assert!(side > back && side < drawn + 1000, "{side}");
        // The field's bank prices the same quad differently.
        let field = DecoTransform::new(&view(), [0, 0, 400], [0, 0, 0]);
        assert_ne!(price(&quad(true), &field), drawn);
    }

    /// At render scale `0` every corner lands on the actor's origin, so no
    /// winding rejects a loose quad: `korb3`'s bound object at
    /// `(4800, 0, 3520)` links all `72` of its primitives there on retail's
    /// walk (`retail-exec actor-units`, film state at vsync `3760`).
    #[test]
    fn a_zero_scale_object_links_every_loose_quad() {
        let mut scratch = Vec::new();
        for front in [true, false] {
            let mut g = quad(front);
            g.prims[0].kind = 19;
            let flat = DecoTransform::new(&view(), [0, 0, 400], [0, 0, 0]).scaled(0);
            let PrimPrice { x10: zero, .. } =
                price_decoration(&g, &flat, true, true, Some(false), &mut scratch);
            // The interpreter's `20676` cycles over the object's `64` quads.
            assert!((3150..3300).contains(&zero), "{front}: {zero}");
        }
        // The same quad turned away at full size is a winding reject.
        let mut back = quad(false);
        back.prims[0].kind = 19;
        back.verts.iter_mut().for_each(|v| v[2] = 0);
        let whole = DecoTransform::new(&view(), [0, 0, 400], [0, 0, 0]);
        let PrimPrice { x10: c, .. } =
            price_decoration(&back, &whole, true, true, Some(false), &mut scratch);
        assert!(c < 1000, "{c}");
    }

    /// The exact paths land on the interpreter's counts: the ordinary drawn
    /// and dropped figures of the cued quad, and a near-floor triangle at
    /// more than twice a back face.
    #[test]
    fn a_primitive_costs_its_own_path() {
        let mut scratch = Vec::new();
        let at = |z: i32| DecoTransform::new(&view(), [0, 0, z], [0, 0, 0]);
        let mut price = |g: &DecoGeom, t: &DecoTransform, far| {
            price_decoration(g, t, true, true, Some(far), &mut scratch).x10 / 10
        };
        // On screen, every edge left at its first corner: `84` of test.
        assert_eq!(price(&quad(true), &at(400), false), 211 + 84);
        assert_eq!(price(&quad(false), &at(400), false), 96);
        // One depth throughout: the far sort raises nothing.
        assert_eq!(price(&quad(true), &at(400), true), 211 + 84 + 23);
        let mut tri = quad(true);
        tri.prims[0].quad = false;
        tri.prims[0].kind = 18;
        assert_eq!(price(&tri, &at(20), false), 156);
        assert_eq!(price(&tri, &at(400), false), 195 + 84);
        // Above the screen: out on the first edge.
        let up = DecoTransform::new(&view(), [0, -600, 400], [0, 0, 0]);
        assert_eq!(price(&tri, &up, false), 172 + 38 + 20);
    }

    /// Two facing quads as two objects of one model.
    fn two_quads() -> PosedGeom {
        let a = quad(true);
        let mut rest = a.clone();
        rest.verts
            .extend(a.verts.iter().map(|v| [v[0] + 100, v[1], v[2]]));
        rest.prims.push(DecoPrim {
            v: a.prims[0].v.map(|i| i + 4),
            ..a.prims[0]
        });
        PosedGeom {
            rest,
            object_verts: vec![4, 4],
            object_prims: vec![1, 1],
        }
    }

    /// A held price answers for the model, pose and transform it was made of,
    /// and for nothing else.
    #[test]
    fn a_held_price_is_the_price_it_stands_for() {
        let (mut memo, mut verts, mut scratch) = (PriceMemo::default(), Vec::new(), Vec::new());
        let (a, b) = (quad(true), quad(false));
        let g = two_quads();
        let turned = [([0i16; 3], [0i16, 0x800, 0])];
        for (z, yaw) in [
            (400, 0),
            (400, 0),
            (20, 0),
            (400, 0x800),
            (400, 0),
            (900, 40),
        ] {
            let t = DecoTransform::new(&view(), [0, 0, z], [0, yaw, 0]);
            for (geom, cued) in [(&a, true), (&b, true), (&a, false), (&a, true)] {
                let fresh = price_decoration(geom, &t, cued, true, Some(false), &mut scratch);
                let held = memo.decoration(geom, &t, cued, true, Some(false), &mut scratch);
                assert_eq!(held, fresh, "z {z} yaw {yaw}");
            }
            for (objects, bones) in [(None, &turned[..]), (Some(1), &[]), (None, &[])] {
                let none = |_, _| None;
                let far = Some(true);
                let (v, c) = (&mut verts, &mut scratch);
                let fresh = g.price(true, true, far, objects, bones, none, &t, v, c);
                let held = memo.posed(&g, true, true, far, objects, bones, &t, v, c);
                assert_eq!(held, fresh, "z {z} yaw {yaw}");
            }
        }
        // The hold is what answers: a doctored price comes back, for the
        // model itself and not for a copy moved since.
        let t = DecoTransform::new(&view(), [0, 0, 400], [0; 3]);
        // Priced last, so that no other entry has taken its slot: the slots
        // go by the geometries' stamps, which other tests draw from too.
        memo.decoration(&a, &t, true, true, Some(false), &mut scratch);
        for e in memo.held.iter_mut().flatten() {
            e.2.x10 = 1;
        }
        let mut price = |g: &DecoGeom| {
            memo.decoration(g, &t, true, true, Some(false), &mut scratch)
                .x10
        };
        assert_eq!(price(&a), 1);
        assert_ne!(price(&a.morphed(|_, n| vec![[1, 0, 0]; n])), 1);
    }

    /// The look turns the one object it names, between the actor's own turns
    /// and the clip's, and moves no object.
    #[test]
    fn a_look_turns_its_own_object() {
        use legaia_engine_field::actor_look::ActorLook;
        let t = DecoTransform::new(&view(), [0, 0, 400], [0, 0, 0]);
        let looking = t.looking(Some(ActorLook {
            object: 1,
            angles: [0, 0x200, 0],
        }));
        let bone = ([30, -10, 5], [0x80, 0, 0x40]);
        for (i, turns) in [(0, false), (1, true)] {
            let (plain, looked) = (t.at_bone(i, &bone), looking.at_bone(i, &bone));
            assert_eq!(plain.tr, looked.tr, "object {i}");
            assert_eq!(plain.rot != looked.rot, turns, "object {i}");
        }
        // With no turn of the clip's own, the look is the bone's turn.
        let still = looking.at_bone(1, &([0; 3], [0; 3]));
        assert_eq!(still.rot, t.at_bone(1, &([0; 3], [0, 0x200, 0])).rot);
    }

    /// A posed model prices the mesh its pose and morph make: at rest it is
    /// the decoration price of its rest mesh, a cut drops the objects past
    /// it, a bone turned half round faces its object away, and a morph that
    /// pushes an object off screen sends it through the off-screen test
    /// (the depth-cued leaves'; the opaque ones run none).
    #[test]
    fn a_posed_model_prices_its_live_shape() {
        let g = two_quads();
        let t = DecoTransform::new(&view(), [0, 0, 400], [0, 0, 0]);
        let (mut verts, mut scratch) = (Vec::new(), Vec::new());
        let rest = price_decoration(&g.rest, &t, true, true, None, &mut scratch);
        let none = |_: usize, _: usize| None;
        assert_eq!(
            g.price(
                true,
                true,
                None,
                None,
                &[],
                none,
                &t,
                &mut verts,
                &mut scratch
            ),
            rest
        );
        let PrimPrice {
            x10: c, kinds: k, ..
        } = g.price(
            true,
            true,
            None,
            Some(1),
            &[],
            none,
            &t,
            &mut verts,
            &mut scratch,
        );
        assert_eq!((c, k[17 - 8]), (3022, 1));
        let turned = [([0, 0, 0], [0, 0x800, 0])];
        let PrimPrice { x10: c, .. } = g.price(
            true,
            true,
            None,
            None,
            &turned,
            none,
            &t,
            &mut verts,
            &mut scratch,
        );
        assert_eq!(c, 966 + 3022);
        let away = |o: usize, n: usize| (o == 1).then(|| vec![[500, 0, 0]; n]);
        let PrimPrice { x10: c, .. } = g.price(
            true,
            true,
            None,
            None,
            &[],
            away,
            &t,
            &mut verts,
            &mut scratch,
        );
        assert_eq!(c, 3022 + 2165);
        // Untinted, the opaque leaves run no off-screen test: the pushed
        // object links as the other does.
        let PrimPrice {
            x10: c, kinds: k, ..
        } = g.price(
            false,
            true,
            None,
            None,
            &[],
            away,
            &t,
            &mut verts,
            &mut scratch,
        );
        assert_eq!((c, k[17 - 8]), (2 * 1672, 2));
    }
}
