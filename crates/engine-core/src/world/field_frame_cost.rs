//! What a field frame draws, read off engine state: the inputs of the field
//! frame-cost model that stands in for the frame time retail's pacer
//! `FUN_80016B6C` measures.
//!
//! Retail steps a field frame by the longest of its last sixteen frame times
//! (`DAT_80084098`) against the `0xF0` / `0x1FE` / `0x2D0` hblank rungs, over
//! the floor of `2` the field init stores (`0x801D6990`). The engine ports
//! that law (`FrameStepTelemetry::resolve`) but has no frame time to measure,
//! so without a cost it holds the floor. This module counts, from the scene's
//! static tables and the cull view the follow camera publishes, what the
//! frame's render passes walk:
//!
//! - the decoration pass `FUN_801F7088`'s per-cell pack meshes that pass its
//!   gate ([`ViewCells::decoration_visible`]), as draws and as primitives;
//! - the ground emitter's walk-visible cells ([`ViewCells::ground_visible`]
//!   over the `.MAP` grid's `0x1000` bit);
//! - the placed objects and the placement NPCs the actor cull `FUN_801D79E8`
//!   leaves visible;
//! - the live fog records and the live ambient move-VM parts.
//!
//! None of it reads renderer state: the table is built from the scene's
//! `.MAP` and pack meshes at scene entry, the gates are the ported retail
//! gates, so the native window, the headless runs and the browser page see the
//! same numbers.
//!
//! REF: FUN_80016B6C, FUN_801F7088, FUN_801F6D48, FUN_801D79E8

use super::World;
use super::npc_morph::MorphOwner;
use legaia_engine_field::actor_look::LookKey;
use legaia_engine_scene::field_view_window::{ViewCells, view_cells};

/// What a mesh hands the prim dispatcher `FUN_80043390`: its TMD objects
/// (one dispatcher draw each), its primitive groups (a group decode and a
/// leaf set-up each) and its primitives by leaf kind (`flags >> 1`, kinds
/// `8..=19`, index `kind - 8`), the units the derived frame cost prices
/// ([`super::field_frame_units`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MeshCost {
    pub objects: u16,
    /// The vertices of all its objects.
    pub verts: u16,
    pub groups: u16,
    pub kinds: [u16; 12],
    /// The objects that carry normals (TMD object `+0xC`): the model draw
    /// builds a light matrix for each (`0x8001BC1C..0x8001BC30`).
    pub lit_objects: u16,
    /// Whether its first object is one of them: the static arm builds one
    /// light matrix, off that object (`0x8001B2D4..0x8001B368`).
    pub first_lit: bool,
    /// The groups' own decodes and leaf set-ups over the mean group's
    /// (`field_frame_units::group_extra_cycles`).
    pub group_extra: i16,
}

impl MeshCost {
    /// What one mesh hands the prim dispatcher: its first `live` objects,
    /// their groups and their primitives by leaf kind (`flags >> 1`, kinds
    /// `8..=19`).
    pub fn from_tmd(tmd: &legaia_tmd::Tmd, raw: &[u8], live: usize) -> Self {
        let clamp16 = |v: u32| v.min(u32::from(u16::MAX)) as u16;
        let objects = &tmd.objects[..tmd.objects.len().min(live)];
        let mut m = MeshCost {
            objects: clamp16(objects.len() as u32),
            verts: clamp16(objects.iter().map(|o| o.vertices.len() as u32).sum()),
            lit_objects: clamp16(objects.iter().filter(|o| o.header.n_normal != 0).count() as u32),
            first_lit: objects.first().is_some_and(|o| o.header.n_normal != 0),
            ..Default::default()
        };
        for o in objects {
            for g in legaia_tmd::legaia_prims::group_headers_lenient_iter(
                raw,
                o.primitives_byte_offset,
                o.primitives_byte_size,
            ) {
                m.groups = m.groups.saturating_add(1);
                let kind = usize::from(g.flags >> 1);
                m.group_extra = m
                    .group_extra
                    .saturating_add(super::field_frame_units::group_extra_cycles(kind));
                if (8..=19).contains(&kind) {
                    m.kinds[kind - 8] = m.kinds[kind - 8].saturating_add(g.count);
                }
            }
        }
        m
    }

    /// The primitives of `tmd`'s first `i + 1` objects, at `[i]` (what
    /// [`Self::cut_to`] reads).
    pub fn prims_through(tmd: &legaia_tmd::Tmd) -> Vec<u16> {
        tmd.objects
            .iter()
            .scan(0u32, |acc, o| {
                *acc += o.header.n_primitive;
                Some((*acc).min(u32::from(u16::MAX)) as u16)
            })
            .collect()
    }

    /// The mesh's primitives, over every kind.
    pub fn prims(&self) -> u16 {
        let n: u32 = self.kinds.iter().map(|&k| u32::from(k)).sum();
        n.min(u32::from(u16::MAX)) as u16
    }

    /// The mesh as an actor whose clip binds `bones` objects draws it: the
    /// object loop runs over the clip's bone count (`FUN_8001B964`), so the
    /// objects past it are not drawn. Groups and primitives by kind scale by
    /// the drawn objects' share of the primitives.
    /// `prims_through[i]` is the primitives of its first `i + 1` objects.
    pub fn cut_to(&self, bones: usize, prims_through: &[u16]) -> MeshCost {
        let n = usize::from(self.objects);
        if bones == 0 || bones >= n || prims_through.len() < n {
            return *self;
        }
        let total = u32::from(prims_through[n - 1]).max(1);
        let kept = u32::from(prims_through[bones - 1]);
        let scale = |v: u16| (u32::from(v) * kept / total) as u16;
        MeshCost {
            objects: bones as u16,
            verts: scale(self.verts),
            groups: scale(self.groups),
            kinds: self.kinds.map(scale),
            lit_objects: self.lit_objects.min(bones as u16),
            first_lit: self.first_lit,
            group_extra: (i32::from(self.group_extra) * kept as i32 / total as i32) as i16,
        }
    }
}

/// One decoration draw of the scene's terrain layer: its `.MAP` cell, its
/// record's cull radius and its pack mesh's size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CostCell {
    pub col: u8,
    pub row: u8,
    /// The rungs [`Self::pos`]'s height was resolved from, so it follows a
    /// ladder a script moved.
    pub floor: legaia_engine_scene::field_env::FloorAnchor,
    pub radius: u8,
    pub prims: u16,
    pub verts: u16,
    /// Of [`Self::prims`]: the quads, and the light-source rows (group
    /// flags `0x10..=0x17`, the dispatcher's `NCCS` / `NCCT` handlers).
    pub quads: u16,
    pub lit: u16,
    pub mesh: MeshCost,
    /// The draw's world position and record angles (`+0x08 / +0x0A /
    /// +0x0C`), its camera-facing bits (`+0x12 & 0x380`) and its leaf bank:
    /// the colour word's top byte is non-zero (`cued`: a cull radius or
    /// `+0x12 & 0x800`) and carries the off-screen-test bit `0x40000000`
    /// (`offtest`: a cull radius), `FUN_801F7088` at `0x801F7898..0x801F78C8`.
    pub pos: [i32; 3],
    pub angles: [u16; 3],
    pub view_skip: u16,
    pub cued: bool,
    pub offtest: bool,
    /// `+0x12 & 0x800`: the colour word's far-corner sort bit.
    pub far: bool,
    /// Index into [`FieldCostTable::decoration_geoms`], `u32::MAX` for none.
    pub geom: u32,
}

/// One placed object: its world position, cull radius, how the draw walk
/// treats it, and its mesh size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CostPlaced {
    pub x: i16,
    pub y: i16,
    pub z: i16,
    pub radius: u8,
    /// Posed through a bound clip (draw kind `1`, `+0x5C != 0`); else the
    /// static single-transform arm (draw kind `5`).
    pub posed: bool,
    /// The record's `+0x12 & 0x20` (actor `+0x52 & 0x20`): the walk's near
    /// reject passes over it.
    pub near_exempt: bool,
    /// The record's camera-facing bits (`+0x12 & 0x380`, actor
    /// `+0x52 & 0x380`): the draw builds its matrix in `FUN_8001CF50`.
    pub facing: u16,
    /// The window sweep's key for a placement it owns (no object bind on the
    /// anchor tile, `field_env::placed_window_key`); `None` for the
    /// scene-init sweep's, whose actor lives for the whole scene.
    pub window: Option<legaia_engine_scene::field_env::PlacedWindowKey>,
    /// The object key the bound actor's state is found under
    /// (`field_env::placed_object_key`); `None` for a window-owned placement.
    pub object: Option<usize>,
    /// The partition-0 record the anchor tile binds, which owns the actor's
    /// op-`0x4B` morph lanes ([`MorphOwner::Object`]).
    pub bind: Option<u16>,
    pub prims: u16,
    pub verts: u16,
    /// Of [`Self::prims`]: the quads, and the light-source rows (group
    /// flags `0x10..=0x17`, the dispatcher's `NCCS` / `NCCT` handlers).
    pub quads: u16,
    pub lit: u16,
    pub mesh: MeshCost,
    /// The record's angles (`+0x08 / +0x0A / +0x0C`), which the case-5 draw
    /// composes as the decoration's are (`FUN_80026988`), and its mesh in
    /// [`FieldCostTable::decoration_geoms`] (`None` for none).
    pub angles: [u16; 3],
    pub geom: Option<u32>,
    /// A clip-posed placement's mesh in [`FieldCostTable::posed_geoms`], its
    /// anchor tile (the prop bank's key) and its bind's clip, which it poses
    /// at until the bank drives another.
    pub posed_geom: Option<u32>,
    pub anchor: (u8, u8),
    pub anim: u8,
    /// The record's `+0x12 & 0x800`: the colour word's far-corner sort bit
    /// (`0x10000000`), which also sends its primitives through the
    /// depth-cued leaves.
    pub far: bool,
}

/// A field scene's static cost inputs, built once at scene entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FieldCostTable {
    /// The terrain layer's decoration draws.
    pub decorations: Vec<CostCell>,
    /// The placed-object layer.
    pub placed: Vec<CostPlaced>,
    /// The walk-visible ground cells, one bit a cell: row `r`'s bit `c`.
    /// Empty for a scene with no `.MAP` grid.
    pub ground: Vec<u128>,
    /// The ground emitter's per-cell inputs beside [`Self::ground`]: each
    /// cell's height tier (the low nibble of the `.MAP` byte at `+0x4000`,
    /// `128 * row + col`), and its depth-sorted bit (object-grid word bit
    /// `0x8000`) one bit a cell as `ground` holds them. Empty when the scene
    /// has no grid.
    pub ground_tiers: Vec<u8>,
    pub ground_sorted: Vec<u128>,
    /// Each placement slot's spawn mesh size in primitives, by slot (`0` for
    /// a slot with no resolvable mesh).
    pub npc_prims: Vec<u16>,
    /// Each placement slot's spawn mesh as the dispatcher sees it, by slot.
    pub npc_meshes: Vec<MeshCost>,
    /// Each placement slot's spawn tile centre `(x, z)`, by slot.
    pub npc_spawns: Vec<(i16, i16)>,
    /// Each placement slot's spawn mesh, the primitives of its first
    /// `i + 1` objects at `[i]` ([`MeshCost::cut_to`]).
    pub npc_prims_through: Vec<Vec<u16>>,
    /// The player's model (PROT 0874 §0 head `0`), which the actor passes
    /// draw every field frame and no placement holds.
    pub player: Option<MeshCost>,
    /// The scene pack's meshes by pack slot (retail `DAT_8007C018[5..]`), the
    /// library a move-VM part's record names (`record[+0] - 5`).
    pub part_meshes: Vec<MeshCost>,
    /// The same meshes as their leaves walk them.
    pub part_geoms: Vec<std::sync::Arc<super::field_deco_outcomes::DecoGeom>>,
    /// The decoration and placed draws' pack meshes as their leaves walk
    /// them, one per distinct mesh ([`CostCell::geom`], [`CostPlaced::geom`]).
    pub decoration_geoms: Vec<std::sync::Arc<super::field_deco_outcomes::DecoGeom>>,
    /// The field models as the leaves walk them, posed each frame at the live
    /// clip and morph: each placement's spawn mesh ([`Self::npc_posed`]) and
    /// the player's ([`Self::player_posed`]).
    pub posed_geoms: Vec<super::field_deco_outcomes::PosedGeom>,
    /// The scene's clips, which the posed placements draw at.
    pub prop_clips: Option<std::sync::Arc<legaia_actor_formats::player_anm::PlayerAnmBundle>>,
    /// Each placement slot's spawn mesh in [`Self::posed_geoms`], by slot,
    /// `u32::MAX` where the slot has none.
    pub npc_posed: Vec<u32>,
    /// The player's model in [`Self::posed_geoms`].
    pub player_posed: Option<u32>,
    /// The placement slots that draw a player-bank head (model `0xF0 + i`),
    /// as `(slot, i)`: [`Self::refresh_heads`] prices them again when the
    /// bank's mesh changes.
    pub npc_heads: Vec<(usize, usize)>,
    /// A kingdom overworld's table (`map01..map03`): its decoration cells
    /// are the field sweep's, run by PROT 0901's clone of it
    /// (`FUN_801F69D8`), and its ground is the overworld emitter
    /// `FUN_801F89B8`'s, which walks every cell of the window
    /// ([`FieldFrameFeatures::overworld_ground_cells`]); [`Self::ground`] is
    /// empty.
    pub overworld: bool,
}

impl FieldCostTable {
    /// How many of head `i`'s objects the draw walks: `FUN_8001E890` caps the
    /// party heads (slots `0..=2`) at their live groups, past which the two
    /// equipment templates lie.
    pub fn live_head_objects(i: usize) -> usize {
        if i < legaia_actor_formats::character_pack::equipment_swap::ACTIVE_PARTY_SLOTS.len() {
            legaia_actor_formats::character_pack::PARTY_LIVE_GROUPS
        } else {
            usize::MAX
        }
    }

    /// Count the player's and the placements' heads again off `pool`, after
    /// the Ra-Seru mesh swap (`FUN_8001EBEC`) wrote another group into one:
    /// retail's leaves walk the swapped object table, so the table follows it.
    pub fn refresh_heads(
        &mut self,
        pool: &[Option<std::sync::Arc<legaia_engine_scene::model_bank::GlobalTmd>>],
    ) {
        use super::field_deco_outcomes::PosedGeom;
        let mesh_of = |i: usize| {
            let g = pool.get(i)?.as_ref()?;
            Some((
                g,
                MeshCost::from_tmd(&g.tmd, &g.raw, Self::live_head_objects(i)),
            ))
        };
        // The models that share a head share its geometry, so each is posed
        // once.
        let mut posed: Vec<(u32, usize)> = Vec::new();
        if let Some((_, mesh)) = mesh_of(0) {
            self.player = Some(mesh);
            posed.extend(self.player_posed.map(|pi| (pi, 0)));
        }
        for &(slot, head) in &self.npc_heads {
            let Some((g, mesh)) = mesh_of(head) else {
                continue;
            };
            if let Some(p) = self.npc_prims.get_mut(slot) {
                *p = mesh.prims();
            }
            if let Some(t) = self.npc_prims_through.get_mut(slot) {
                *t = MeshCost::prims_through(&g.tmd);
            }
            if let Some(m) = self.npc_meshes.get_mut(slot) {
                *m = mesh;
            }
            posed.extend(self.npc_posed.get(slot).map(|&pi| (pi, head)));
        }
        posed.sort_unstable();
        posed.dedup();
        for (pi, head) in posed {
            if let (Some(geom), Some(Some(g))) =
                (self.posed_geoms.get_mut(pi as usize), pool.get(head))
            {
                *geom = PosedGeom::from_tmd(&g.tmd, &g.raw, Self::live_head_objects(head));
            }
        }
    }

    /// The walk-visible bits of a `.MAP` image's object grid (`+0x8000`,
    /// cell bit `0x1000`), the cells the ground emitter draws a quad on.
    pub fn ground_from_map(map: &[u8]) -> Vec<u128> {
        use legaia_scene_formats::field_objects::{
            CELL_WALK_VISIBLE, GRID_DIM, OBJECT_GRID_OFFSET,
        };
        let Some(grid) = map.get(OBJECT_GRID_OFFSET..) else {
            return Vec::new();
        };
        (0..GRID_DIM)
            .map(|row| {
                (0..GRID_DIM).fold(0u128, |bits, col| {
                    let off = (row * GRID_DIM + col) * 2;
                    let cell = grid
                        .get(off..off + 2)
                        .map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
                    if cell & CELL_WALK_VISIBLE != 0 {
                        bits | (1u128 << col)
                    } else {
                        bits
                    }
                })
            })
            .collect()
    }

    /// The `.MAP` image's height tiers and depth-sorted bits
    /// ([`Self::ground_tiers`], [`Self::ground_sorted`]).
    pub fn ground_tiers_from_map(map: &[u8]) -> (Vec<u8>, Vec<u128>) {
        use legaia_scene_formats::field_objects::{
            CELL_GROUND_DEPTH_SORTED, COLLISION_GRID_OFFSET, GRID_DIM, OBJECT_GRID_OFFSET,
        };
        let (Some(tiers), Some(grid)) = (
            map.get(COLLISION_GRID_OFFSET..COLLISION_GRID_OFFSET + GRID_DIM * GRID_DIM),
            map.get(OBJECT_GRID_OFFSET..OBJECT_GRID_OFFSET + GRID_DIM * GRID_DIM * 2),
        ) else {
            return (Vec::new(), Vec::new());
        };
        let sorted = (0..GRID_DIM)
            .map(|row| {
                (0..GRID_DIM).fold(0u128, |bits, col| {
                    let off = (row * GRID_DIM + col) * 2;
                    let cell = u16::from_le_bytes([grid[off], grid[off + 1]]);
                    bits | (u128::from(cell & CELL_GROUND_DEPTH_SORTED != 0) << col)
                })
            })
            .collect();
        (tiers.iter().map(|b| b & 0xF).collect(), sorted)
    }

    fn ground_sorted_at(&self, col: i32, row: i32) -> bool {
        (0..128).contains(&col)
            && self
                .ground_sorted
                .get((row & 0x7F) as usize)
                .is_some_and(|bits| bits >> col & 1 != 0)
    }

    /// The height of the corner at `(col, row)` under the live floor ladder.
    fn ground_height(&self, col: i32, row: i32, lut: &[i16; 16]) -> i16 {
        let i = ((row & 0x7F) * 128 + (col & 0x7F)) as usize;
        self.ground_tiers
            .get(i)
            .map_or(0, |&t| lut[usize::from(t & 0xF)])
    }

    fn ground_at(&self, col: i32, row: i32) -> bool {
        if !(0..128).contains(&col) {
            return false;
        }
        self.ground
            .get((row & 0x7F) as usize)
            .is_some_and(|bits| bits >> col & 1 != 0)
    }
}

/// The frame time, in hblanks, a field frame that draws `f` costs.
///
/// Every weight but the cyclers' is **fitted**, not read off a routine: the counts are what
/// the ported gates say the frame's passes walk, and the weights price them
/// against retail's measured frame times (PCSX-Redux walk films' `frame_cost`
/// and `step` columns, and the sixteen-sample ring of every retail library
/// field state). The weights start from the frame profile's per-routine
/// times (`autorun_field_frame_profile.lua`: the decoration pass's
/// primitives and the cells its loop visits, the ground emitter's cells, the
/// actor draw pass's primitives and NPCs, the fog walk's flat cost) and
/// climb on how many measured frames land on retail's rung of the step law.
/// The CLUT-cell cyclers' recolour is priced at what the kernel was measured
/// to cost a texel. Integer arithmetic, so every host prices a frame alike; weights in
/// 1/1024 hblank.
///
/// Not capped: a frame priced past the `0x2D0` rung is a spike, which the
/// pacer stores as `0x2BC` and steps at `4` on the frame itself
/// (`0x8001709C`, `0x800170F8`), as retail runs `concend` on every frame.
pub fn field_frame_cost(f: &FieldFrameFeatures) -> i32 {
    let terms: [(u32, i64); 8] = [
        (f.decoration_prims, COST_PER_DECORATION_PRIM),
        (f.decoration_loop_cells, COST_PER_DECORATION_LOOP_CELL),
        (f.ground_cells, COST_PER_GROUND_CELL),
        (f.placed_prims, COST_PER_PLACED_PRIM),
        (f.npcs, COST_PER_NPC),
        (f.fog, COST_PER_FOG_RECORD),
        (f.fog_quads, COST_PER_FOG_HALF_SHEET),
        (f.parts, COST_PER_PART),
    ];
    let cycler: [(u32, i64); 4] = [
        (f.cycler_calls, COST_PER_CYCLER_CALL),
        (f.cycler_texels, COST_PER_CYCLER_TEXEL),
        (f.cycler_zero_texels, COST_PER_CYCLER_ZERO_TEXEL),
        (f.cycler_grey_texels, -COST_SAVED_PER_CYCLER_GREY_TEXEL),
    ];
    let sum: i64 = terms
        .iter()
        .chain(&cycler)
        .map(|&(n, w)| i64::from(n) * w)
        .sum::<i64>()
        // The re-centres' measured cycles, at PCSX-Redux's `2146.31` an hblank.
        + i64::from(f.event_cycles) * 102_400 / 214_631;
    (FIELD_FRAME_BASE_COST + (sum >> 10)).clamp(0, FIELD_FRAME_COST_MAX) as i32
}

/// The hblanks a field frame costs with nothing in view (fitted).
pub const FIELD_FRAME_BASE_COST: i64 = 33;
/// The most [`field_frame_cost`] prices a frame at: a bound on the integer,
/// far past the `0x2D0` rung, not a model term.
pub const FIELD_FRAME_COST_MAX: i64 = 0x7FFF;
/// Weights of [`field_frame_cost`], 1/1024 hblank a unit (fitted): a
/// decoration primitive, a cell of the decoration loop's span, a ground
/// cell, a placed-object primitive, a visible placement NPC, a live fog
/// record, an emitted fog half-sheet and a live ambient part.
pub const COST_PER_DECORATION_PRIM: i64 = 93;
pub const COST_PER_DECORATION_LOOP_CELL: i64 = 55;
pub const COST_PER_GROUND_CELL: i64 = 162;
pub const COST_PER_PLACED_PRIM: i64 = 121;
pub const COST_PER_NPC: i64 = 25_364;
pub const COST_PER_FOG_RECORD: i64 = 207;
pub const COST_PER_FOG_HALF_SHEET: i64 = 6;
pub const COST_PER_PART: i64 = 1_426;
/// What the CLUT-cell recolour `FUN_80019D50` costs, 1/1024 hblank a unit
/// (measured, not fitted): a call, a non-zero texel (`RGB -> HSV -> RGB`,
/// `FUN_8001A78C` / `FUN_8001A6C8`) and a zero texel, which the kernel
/// copies through (`0x80019DF4`). Cycle-stamped on PCSX-Redux across
/// `opstati`'s `320 x 34` and `320 x 2` strips and `jou`'s sixteen-texel
/// rows: `1185`, `74` and `5` hblanks a call.
pub const COST_PER_CYCLER_CALL: i64 = 1_311;
pub const COST_PER_CYCLER_TEXEL: i64 = 234;
pub const COST_PER_CYCLER_ZERO_TEXEL: i64 = 38;
/// What an achromatic texel spares of [`COST_PER_CYCLER_TEXEL`], 1/1024
/// hblank (counted, not fitted): `FUN_8001A78C` returns after its
/// saturation test (seven instructions and three stores or loads from
/// `0x8001A7F8`) where a chromatic texel runs the hue division of its
/// largest channel (`22`, `25` or `27` instructions and five accesses for
/// red, green or blue), `32..42` cycles more on PCSX-Redux's two a
/// instruction and one an access: `36` cycles, `17/1024` hblank.
pub const COST_SAVED_PER_CYCLER_GREY_TEXEL: i64 = 17;

/// Whether the field draw walk `FUN_8001ADA4` drops placed object `p`
/// before its primitives under the frame's camera `gte`, past the tile cull.
///
/// The walk transforms each actor's origin (`RTPS` at `0x8001AE20`, the
/// view-space result into `+0x2C..+0x34`; every placed object carries
/// `+0x10 & 0x80`) and its draw arms then test the depth `+0x34`:
///
/// ```text
/// kind 5 (0x8001B1A8): +0x72 != 0 && depth < 0xA0 && !(+0x52 & 0x20) -> skip
/// kind 1 (0x8001AE94): depth < 0xA1 && !(+0x52 & 0x20)              -> skip
/// ```
///
/// A skipped object costs its origin's transform and none of its
/// primitives. The render scale `+0x72` is the spawn's `0x1000`
/// (`0x80020F30`), so the model takes the kind-5 test as live. A retail
/// capture of `vahn_walks_out` (Mednafen) holds the four `town01` cliff
/// sections at `(1408..5632, 0, 960)` at depths `-9999..-3731`, past the
/// tile cull and dropped here.
///
/// REF: FUN_8001ADA4
pub fn placed_near_rejected(
    p: &CostPlaced,
    gte: &legaia_render_kernels::gte::FieldGteView,
) -> bool {
    if p.near_exempt {
        return false;
    }
    let depth = gte.rtps([p.x, p.y, p.z]).mac[2];
    walker_near_rejected(depth, p.posed, false)
}

/// The draw walk's near reject on an actor's view depth `+0x34`: under
/// `0xA1` on the posed arms (kind 1, `slti v0,v0,0xa1` at `0x8001AE9C`; a
/// kind-4 node in mode 6), under `0xA0` on the scaled model arm, unless
/// `+0x52 & 0x20` exempts the actor (`near_exempt`).
///
/// PORT: FUN_8001ADA4 (`0x8001AE94..0x8001AEB8`, the kind-1 near reject)
pub fn walker_near_rejected(depth: i32, posed: bool, near_exempt: bool) -> bool {
    !near_exempt && depth < if posed { 0xA1 } else { 0xA0 }
}

/// [`actor_box_probe`]'s points in the probe's own order, each its miss
/// and `None` the one on screen, where the probe leaves.
// PORT: FUN_8001B73C
fn actor_box_points(
    g: &legaia_render_kernels::gte::FieldGteView,
    [x, y, z]: [i16; 3],
    r: i16,
) -> impl Iterator<Item = Option<super::field_frame_units::ProbeMiss>> + '_ {
    use super::field_frame_units::ProbeMiss;
    let h = r.wrapping_add(1).wrapping_shl(6);
    let top = y.wrapping_sub(r.wrapping_add(1).wrapping_shl(7));
    let (x0, x1) = (x.wrapping_sub(h), x.wrapping_add(h));
    let (z0, z1) = (z.wrapping_sub(h), z.wrapping_add(h));
    [
        [x0, y, z0],
        [x1, y, z0],
        [x0, y, z1],
        [x0, top, z0],
        [x1, top, z0],
        [x0, top, z1],
        [x1, y, z1],
        [x1, top, z1],
        [x, top.wrapping_add(h), z],
    ]
    .into_iter()
    .map(|v| {
        let (sx, sy) = g.rtps(v).sxy;
        if (sx as u16) >= 0x140 {
            Some(ProbeMiss::Column)
        } else if sy < 0 {
            Some(ProbeMiss::Above)
        } else if sy >= 0xF1 {
            Some(ProbeMiss::Below)
        } else {
            None
        }
    })
}

/// The render dispatcher's on-screen probe `FUN_8001B73C` for an actor at
/// `[x, y, z]` with cull radius `r` (`+0x58`): with `h = (r + 1) * 64`, the
/// eight corners of the box `h` either side of its origin in X and Z, from
/// `y` up to `y - 2h`, and the point `h` above the box's top centre (four
/// `RTPT`s, the last re-projecting the third's three points), each in 16-bit
/// stack words; on screen when any lands at `0..320` across (an unsigned
/// test) and `0..=240` down.
///
/// The verdict, and what the call costs
/// ([`super::field_frame_units::onscreen_probe_cycles`]).
// PORT: FUN_8001B73C
pub fn actor_box_probe(
    g: &legaia_render_kernels::gte::FieldGteView,
    at: [i16; 3],
    r: i16,
) -> (bool, i32) {
    let mut hit = false;
    let cycles = super::field_frame_units::onscreen_probe_cycles(
        actor_box_points(g, at, r).inspect(|p| hit |= p.is_none()),
    );
    (hit, cycles)
}

/// The matrix `FUN_800172C0` builds from the camera globals `g`: the field
/// base matrix times the angles' rotation, the eye trio as `TR` past the
/// focus. Only its `MAC3` is read, so the screen constants are the field's.
///
/// REF: FUN_800172C0
pub fn placed_cull_gte(
    g: &legaia_engine_camera::retail_cam::RetailCamGlobals,
) -> legaia_render_kernels::gte::FieldGteView {
    use legaia_render_kernels::gte::FieldGteView;
    let a = g.angles().map(|v| (v & 0xFFF) as u16);
    FieldGteView::from_globals(
        a,
        g.tr_eye(),
        g.focus_stored(),
        &FieldGteView::field_base(),
        g.h().clamp(0, 0xFFFF) as u16,
        legaia_render_kernels::gte::FIELD_OFX,
        legaia_engine_camera::projection::GTE_OFY as i32,
    )
}

/// The camera rotation on the base matrix a camera-facing cell draws with:
/// the pitch left out under `0x80`, the yaw under `0x100`, the roll under
/// `0x200` of its record's `+0x12`.
///
/// REF: FUN_801F7088 (`0x801F7720..0x801F7798`)
fn facing_cell_turn(
    g: &legaia_engine_camera::retail_cam::RetailCamGlobals,
    view_skip: u16,
) -> legaia_render_kernels::gte::GteMat3 {
    let mut turned = *g;
    for (axis, bit) in [0x80, 0x100, 0x200].into_iter().enumerate() {
        if view_skip & bit != 0 {
            turned.0[axis] = 0;
        }
    }
    placed_cull_gte(&turned).rot
}

impl FieldFrameFeatures {
    /// The CPU the frame is priced on.
    pub fn clock(&self) -> super::field_frame_units::CostClock {
        use super::field_frame_units::CostClock;
        match (self.console, self.recompiler) {
            (true, _) => CostClock::Console,
            (false, true) => CostClock::Recompiler,
            (false, false) => CostClock::Interpreter,
        }
    }

    /// Note a run of primitives' console share and GPU time, and hand back
    /// its cycles on PCSX-Redux's clock, x 10.
    fn take_path(&mut self, price: &super::field_deco_outcomes::PrimPrice) -> u64 {
        self.console_path_delta_x10 += price.console_delta_x10;
        self.gpu_units += price.gpu_units;
        price.x10 as u64
    }

    fn sweep_counts(&self) -> SweepCounts {
        SweepCounts {
            draws: self.decoration_draws,
            draw_cycles: self.decoration_draw_cycles,
            prims: self.decoration_prims,
            verts: self.decoration_verts,
            quads: self.decoration_quads,
            lit: self.decoration_lit,
            groups: self.decoration_groups,
            group_extra: self.decoration_group_extra,
            kinds: self.decoration_kinds,
            drop_cycles: self.decoration_drop_cycles,
        }
    }

    fn take_sweep_counts(&mut self, c: &SweepCounts) {
        self.decoration_draws = c.draws;
        self.decoration_draw_cycles = c.draw_cycles;
        self.decoration_prims = c.prims;
        self.decoration_verts = c.verts;
        self.decoration_quads = c.quads;
        self.decoration_lit = c.lit;
        self.decoration_groups = c.groups;
        self.decoration_group_extra = c.group_extra;
        self.decoration_kinds = c.kinds;
        self.decoration_drop_cycles = c.drop_cycles;
    }

    fn add_morph(&mut self, [cycles, copied, verts]: [u32; 3]) {
        self.morph_call_cycles += cycles;
        self.morph_copied += copied;
        self.morph_vertices += verts;
    }

    fn add_placed(&mut self, p: &CostPlaced) {
        self.placed_objects += u32::from(p.mesh.objects);
        self.placed_groups += u32::from(p.mesh.groups);
        self.actor_extra_cycles += i32::from(p.mesh.group_extra);
        // A cull radius raises the colour word's off-screen-test bit, which
        // sends every primitive through the depth-cued leaves' test.
        let bank = if p.radius != 0 {
            &mut self.placed_offtest_kinds
        } else {
            &mut self.placed_kinds
        };
        for (k, n) in bank.iter_mut().zip(p.mesh.kinds) {
            *k += u32::from(n);
        }
        self.placed_draws += 1;
        self.placed_prims += u32::from(p.prims);
        self.placed_verts += u32::from(p.verts);
        self.placed_quads += u32::from(p.quads);
        self.placed_lit += u32::from(p.lit);
    }

    /// Count mesh `m` for the shatter renderer `FUN_80029888`, which splits
    /// every primitive itself: no dispatcher draw, group decode or leaf. The
    /// TMD kinds alternate triangle and quad.
    fn add_shatter(&mut self, m: &MeshCost) {
        self.npc_shatter_objects += u32::from(m.objects);
        for (i, &k) in m.kinds.iter().enumerate() {
            if i % 2 == 0 {
                self.npc_shatter_tris += u32::from(k);
            } else {
                self.npc_shatter_quads += u32::from(k);
            }
        }
    }
}

/// The frame's camera and the bound objects' live draw state, for
/// [`World::price_placed_outcomes`].
struct PlacedOutcomeView<'a> {
    gte: &'a legaia_render_kernels::gte::FieldGteView,
    /// The curvature table's bias where the draws take the overworld's leaf
    /// bank.
    bend: Option<i16>,
    turns: std::collections::HashMap<usize, [u16; 3]>,
    tints: std::collections::HashMap<usize, (u32, u16)>,
    moves: std::collections::HashMap<usize, [i32; 3]>,
    /// The draw keys at a render scale other than `0` and `1.0`, which keep
    /// the pooled figure off [`Self::live`].
    scales: &'a [usize],
    /// The draw keys at render scale `0`.
    zero_scales: &'a [usize],
    /// Each bound object's `(draw key, +0x72, +0x74)`, under
    /// [`WorldToggles::field_cost_placed_live`](super::WorldToggles::field_cost_placed_live).
    live: Option<&'a [(usize, u16, u32)]>,
}

/// What one field frame draws ([`World::field_frame_features`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FieldFrameFeatures {
    pub decoration_draws: u32,
    /// The drawn cells' own paths and dispatcher draws, each by its record's
    /// turns, camera-facing bits and light set-up
    /// (`field_frame_units::decoration_draw_cycles`).
    pub decoration_draw_cycles: u32,
    pub decoration_prims: u32,
    pub decoration_verts: u32,
    pub ground_cells: u32,
    pub placed_draws: u32,
    pub placed_prims: u32,
    pub placed_verts: u32,
    pub decoration_quads: u32,
    pub decoration_lit: u32,
    pub placed_quads: u32,
    pub placed_lit: u32,
    /// Placed objects past the tile cull that retail's draw walk never
    /// reaches, with their primitives: window-owned ones the window list
    /// does not hold (`unlisted`), and ones the walk's near reject drops
    /// ([`placed_near_rejected`], `near`). Counted whether or not
    /// [`WorldToggles::field_cost_placed_walk`] takes them out of the placed
    /// counts.
    ///
    /// [`WorldToggles::field_cost_placed_walk`]: super::WorldToggles::field_cost_placed_walk
    pub placed_unlisted_draws: u32,
    pub placed_unlisted_prims: u32,
    /// Of the `unlisted`: bound placements whose actor its spawn prologue
    /// parked at the off-map hide box or retired.
    pub placed_parked_draws: u32,
    pub placed_near_draws: u32,
    pub placed_near_prims: u32,
    pub npcs: u32,
    /// Of [`Self::npcs`]: their spawn meshes' primitives.
    pub npc_prims: u32,
    /// The decoration pass's loop: the cells its pre-clamp extents visit
    /// (`ViewCells::span`), each a gate test whether it draws or not.
    pub decoration_loop_cells: u32,
    pub fog: u32,
    /// Of [`Self::fog`]'s records: the half-sheets the last walk emitted
    /// (`FUN_8003F86C` past its screen cull), each a `POLY_FT4` the GPU
    /// fills.
    pub fog_quads: u32,
    /// The fog walk's own path (`FogPool::walk_cycles`), under
    /// [`WorldToggles::field_cost_counted_paths`](super::WorldToggles::field_cost_counted_paths).
    pub fog_walk_cycles: Option<u32>,
    /// Spawned records with an actor of their own on the script list, under
    /// the same switch.
    pub record_contexts: u32,
    /// The axes the standing camera mover moves
    /// (`CameraMover::moving_axes`), `None` with no mover.
    pub camera_mover_axes: Option<u32>,
    /// The scripted legs the walk kernel steps this frame, walks and turns.
    pub motion_legs: (u32, u32),
    /// Cycles the parts past their halt cost the tick pass: the tick that
    /// halted them, the walk that marks them and the walk that frees them.
    pub part_halt_cycles: u32,
    /// The move-VM passes of the parts that enter it, priced by opcode, over
    /// what their count at the mean pass comes to.
    pub part_vm_extra_cycles: i32,
    /// [`WorldToggles::field_cost_counted_paths`](super::WorldToggles::field_cost_counted_paths)
    /// is on.
    pub counted_paths: bool,
    /// The records the last fog walk visited and the half-sheets it kept
    /// (`FogPool::walked`, `FogPool::kept_halves`).
    pub fog_walked: u32,
    pub fog_kept: u32,
    pub parts: u32,
    /// The CLUT-cell cyclers uploading on the frame's tick, and the
    /// non-zero and zero texels of their captures (`FUN_80019D50`).
    pub cycler_calls: u32,
    /// Of [`Self::cycler_calls`]: the uploads long enough to go by DMA.
    pub cycler_dma_uploads: u32,
    pub cycler_texels: u32,
    pub cycler_zero_texels: u32,
    /// Of [`Self::cycler_texels`]: the achromatic ones, which leave the
    /// `RGB -> HSV` conversion before its hue division
    /// ([`super::ambient::achromatic_texels`]).
    pub cycler_grey_texels: u32,
    /// What those uploads cost by the paths their texels take, on
    /// PCSX-Redux's clock (`clut_cell_fx::hsv_cell_cycles`), in place of the
    /// four counts' stamped rates.
    pub cycler_cycles: Option<u32>,
    /// The derived cost's finer counts ([`super::field_frame_units`]): the
    /// decoration loop's rows and the cells of its span inside the walk
    /// box; the ground window's rows and cells; each layer's dispatcher
    /// objects, primitive groups and primitives by leaf kind (`kind - 8`);
    /// and the actors the five render lists walk.
    pub decoration_rows: u32,
    pub decoration_box_cells: u32,
    /// What the loop's cells outside the box cost by the test each fails
    /// (`WorldToggles::field_cost_exact_paths`); `None` prices the mean.
    pub decoration_outside_cycles: Option<u32>,
    /// The box compares those cells run, one to four each.
    pub decoration_outside_compares: Option<u32>,
    /// What the in-box cells whose record the window drops cost past an empty
    /// cell's path ([`ViewCells::decoration_drop_cycles`]).
    pub decoration_drop_cycles: u32,
    /// The elevation-table scans of the frame's floor samples
    /// (`World::field_floor_scan_cycles`).
    pub floor_scan_cycles: u32,
    /// The tick passes' script actors, ambient emitter and idle pager by
    /// their paths, with the count of the script actors
    /// (`World::field_tick_path_cycles`); `None` prices the class means.
    pub tick_path_cycles: Option<(u32, u32)>,
    /// The contact scan of the player's tick, by the test each actor on the
    /// list leaves on, under `WorldToggles::field_cost_counted_paths`.
    pub contact_scan_cycles: Option<u32>,
    /// The field ripple's band emitter ran this frame (`FUN_801D7EA0`,
    /// armed by `FUN_801D1344` while the op-`4C 4A` / `4C 4B` words are up):
    /// [`World::field_ripple_rows`].
    pub ripple_bands: bool,
    pub decoration_groups: u32,
    pub decoration_kinds: [u32; 12],
    /// Of [`Self::decoration_kinds`]: the primitives priced by their leaf
    /// outcome ([`super::field_deco_outcomes`]), and what they cost, in
    /// cycles x 10.
    pub decoration_outcome_kinds: [u32; 12],
    pub decoration_outcome_cycles_x10: u64,
    pub ground_rows: u32,
    pub ground_window_cells: u32,
    /// Of [`Self::ground_cells`]: those the emitter's near test drops before
    /// the quad, and those it draws through the depth-sorted path.
    pub ground_far_cells: u32,
    pub ground_sorted_cells: u32,
    /// The depth-sorted cells' farthest-corner updates: the sort keeps a
    /// running maximum over the four corners (`0x801F6FA0..0x801F6FDC`) and
    /// each corner that raises it runs one move more.
    pub ground_sort_moves: u32,
    pub placed_objects: u32,
    pub placed_groups: u32,
    /// The placed meshes' primitives through the opaque leaves.
    pub placed_kinds: [u32; 12],
    /// The placed meshes' primitives that take the off-screen-tested
    /// depth-cued leaves (a non-zero cull radius).
    pub placed_offtest_kinds: [u32; 12],
    /// Of [`Self::placed_kinds`] and [`Self::placed_offtest_kinds`]: the
    /// primitives priced by their leaf outcome under the frame's camera
    /// ([`super::field_deco_outcomes`]), and what they cost, in cycles x 10.
    pub placed_outcome_kinds: [u32; 12],
    pub placed_offtest_outcome_kinds: [u32; 12],
    pub placed_outcome_cycles_x10: u64,
    /// Of [`Self::placed_draws`], those the static arm draws priced by the
    /// branches they take (`field_frame_units::placed_static_arm_cycles`),
    /// and what those cost.
    pub placed_static_draws: u32,
    pub placed_static_cycles: u32,
    /// The field models' depth-cued primitives priced by their leaf outcome
    /// ([`WorldToggles::field_cost_actor_outcomes`](super::WorldToggles::field_cost_actor_outcomes)),
    /// by kind, and what their paths cost, x 10.
    pub npc_cued_outcome_kinds: [u32; 12],
    /// The untinted models' primitives priced the same way through the
    /// opaque leaves, by kind.
    pub npc_plain_outcome_kinds: [u32; 12],
    pub npc_outcome_cycles_x10: u64,
    /// The placements whose meshes the hosts draw this frame (the derived
    /// model's count; [`Self::npcs`] is the fitted model's).
    pub npc_models: u32,
    /// The models, the player's among them, whose flag word casts the drop
    /// shadow (`FUN_8001C394`), and the model objects drawn through the
    /// dispatcher's depth-cued set-up.
    pub model_shadows: u32,
    pub cued_objects: u32,
    /// What the actor passes' groups and draws cost over their pooled unit
    /// ([`MeshCost::group_extra`], the model and static arms' branches), and
    /// the decoration's groups.
    pub actor_extra_cycles: i32,
    /// The model objects posed on a clip with the blend gate, whose angle
    /// calls the recompiler charges less for (`FUN_8001D088`, three calls an object).
    pub blended_objects: u32,
    pub decoration_group_extra: i32,
    pub npc_objects: u32,
    /// Of [`Self::npc_objects`], those priced by their draw's path
    /// ([`WorldToggles::field_cost_object_paths`](super::WorldToggles::field_cost_object_paths)),
    /// and what those paths cost, dispatcher draws apart.
    pub npc_path_objects: u32,
    pub npc_object_path_cycles: u32,
    /// The placement models the walk's static arm draws (draw kind `5`):
    /// their own path ([`super::field_frame_units::placed_static_arm_cycles`])
    /// and their objects.
    pub npc_static_cycles: u32,
    pub npc_static_objects: u32,
    pub npc_static_models: u32,
    /// The render lists' entries the draw walk drops at its flag test
    /// (`None` prices every entry at one mean), the unbound placements among
    /// the lists' actors, and the box tests of the entries that ask for one.
    pub list_dropped: Option<u32>,
    pub list_unbound: u32,
    pub list_probe_cycles: u32,
    /// The scene's CLUT-walk actors (draw kind `0xB`), and those that copy a
    /// cell on this frame.
    pub clut_walkers: u32,
    pub clut_walkers_fired: u32,
    /// The player's objects by their draw's path, the same way; `None`
    /// prices them at the mean.
    pub player_object_path_cycles: Option<u32>,
    pub npc_groups: u32,
    pub npc_kinds: [u32; 12],
    /// The models' primitives through the depth-cued leaves (a colour word
    /// with a non-zero mode byte).
    pub npc_cued_kinds: [u32; 12],
    /// Of the models: the objects, and their primitives, that a raised
    /// `+0x42` (field-VM `4C C2`) sends through the object-effect clip arm,
    /// `FUN_8001C204` and the TMD renderer `FUN_8002735C`, in place of the
    /// dispatcher (`0x8001BC34..0x8001BC64`, `0x8001BD80..0x8001BD88`).
    pub npc_clip_objects: u32,
    pub npc_clip_prims: u32,
    /// The clip arm's models priced primitive by primitive, their objects'
    /// own paths included; the pooled counts above leave them out.
    pub npc_clip_path_cycles: u32,
    /// Of the models: the objects, their vertices, and their triangles and
    /// quads, that a non-zero `+0x7A` (field-VM `43 07`) sends through the
    /// shatter renderer `FUN_80029888` / `FUN_80029DD8` in place of the
    /// dispatcher (`0x8001BC6C..0x8001BD78`), under
    /// [`WorldToggles::field_cost_shatter`](super::WorldToggles::field_cost_shatter).
    pub npc_shatter_objects: u32,
    pub npc_shatter_tris: u32,
    pub npc_shatter_quads: u32,
    /// Of [`Self::npc_clip_prims`]: those of models whose anchor stands
    /// inside the row's slab, which the renderer keeps and links
    /// ([`World::effect_clip_keeps_anchor`]).
    pub npc_clip_kept_prims: u32,
    /// Of [`Self::npc_clip_prims`]: the quads, priced apart under
    /// [`WorldToggles::field_cost_clip_quads`](super::WorldToggles::field_cost_clip_quads).
    pub npc_clip_quads: u32,
    pub list_actors: u32,
    /// The live script actors (field-VM channels: placements and bound
    /// objects), each an entry of the tick and render lists.
    pub tick_actors: u32,
    /// Of [`Self::tick_actors`]: the model actors (draw kind `1`, a channel
    /// with a move id), whose tick runs dearer than a placed static's.
    pub tick_model_actors: u32,
    /// The live move-VM parts by the tick's arm, beside the draw-kind-`4`
    /// counts: draw kind `5` (a library mesh), mode `3` (the CLUT-cell
    /// cycler), mode `4` (the VRAM scroller) and mode `5` (the sound
    /// emitter). The rest tick on mode `0`.
    pub static_parts: u32,
    pub cycler_parts: u32,
    pub scroll_parts: u32,
    pub emitter_parts: u32,
    /// Of [`Self::scroll_parts`]: those whose period fired on the frame's
    /// part tick, so the tick ran the strip rotation
    /// ([`WorldToggles::field_cost_scroll_fire`](super::WorldToggles::field_cost_scroll_fire)).
    pub scroll_fired_parts: u32,
    /// Price the scrollers by whether they fired
    /// ([`Self::scroll_fired_parts`]) rather than at the class mean.
    pub scroll_fire_split: bool,
    /// Whether the player moved on the last tick.
    pub player_moving: bool,
    /// What the pad's walk adds to the player's standing tick, by its
    /// sub-steps and probes. `None` with no direction driving him.
    pub player_walk_cycles: Option<u32>,
    /// Of [`Self::cycler_parts`]: those whose tick enters the move VM on the
    /// frame's tick, and the passes they run.
    pub cycler_vm_parts: u32,
    pub cycler_vm_ops: u32,
    /// The player holds the engaged bit `+0x10 & 0x80000`: a script, a box
    /// or a menu has the pad, and the player's tick and the system script's
    /// both leave early.
    pub player_locked: bool,
    /// The `MoveImage` calls the live move-VM parts' runs make on the
    /// frame's tick ([`AmbientPart::last_image_moves`](crate::world::ambient::AmbientPart::last_image_moves)).
    pub part_image_moves: u32,
    /// The sprite arm's quads drawn on a scale other than `0x1000`.
    pub sprite_scaled_parts: u32,
    /// The drawn ones the on-screen probe passes and whose quad the leaf's
    /// off-screen test then drops.
    pub sprite_off_parts: u32,
    /// The drawn ones priced by the path they take
    /// ([`super::field_frame_units::SPRITE_ARM_CYCLES`]), and those paths'
    /// own cycles: each part's on-screen probe and its quad's leaf.
    pub sprite_pathed_parts: u32,
    pub sprite_path_cycles: u32,
    /// Library-mesh parts the walk leaves at its near reject.
    pub mesh_near_parts: u32,
    /// The attached lights (`FUN_801E4470`) by the path of their tick: held
    /// off by a hidden parent, drawn, drawn with a keyframe script running,
    /// and drawn with the side fill to the screen edge.
    pub lights_hidden: u32,
    pub lights_drawn: u32,
    pub lights_scripted: u32,
    pub lights_filled: u32,
    /// The name-entry screen is open under the op-`0x49` subsystem actor
    /// `FUN_801F159C`.
    pub name_entry: bool,
    /// The move-VM passes the library-mesh parts ([`Self::static_parts`]) run
    /// on the frame's tick.
    pub static_vm_ops: u32,
    /// The live move-VM parts on draw kind `4` (the sprite emitter).
    pub sprite_parts: u32,
    /// Of [`Self::sprite_parts`] off the default arm: those the draw walk
    /// passes over at its first gate (`+0x10 & 0xA`, `0x8001AE54`), whose
    /// list entry is all they cost.
    pub sprite_skipped_parts: u32,
    /// Of [`Self::sprite_parts`]: those on the default arm (`+0x9E & 0x6000`
    /// clear), and the packets their builds write
    /// (`effect_default_arm::default_arm_packet_count`).
    pub default_arm_parts: u32,
    /// Of [`Self::sprite_parts`] off the default arm: the move-VM dispatch
    /// passes their last ticks ran (`AmbientPart::last_vm_ops`).
    pub sprite_vm_ops: u32,
    /// Of [`Self::default_arm_parts`]: the parts whose tick enters the move
    /// VM this frame, and the dispatch passes their last ticks ran
    /// (`AmbientPart::last_vm_ops`), under
    /// [`Self::default_arm_vm_split`].
    pub default_arm_vm_ops: u32,
    /// The default-arm parts' ticks are priced by their move-VM passes
    /// ([`Self::default_arm_vm_ops`]) rather than at the waiting tick's
    /// price.
    pub default_arm_vm_split: bool,
    /// Of [`Self::sprite_parts`]: sprite-arm parts the draw walk builds and
    /// then drops at its near reject (`0x8001B160..0x8001B1DC`, the view
    /// depth under `0xA0`, or `0xA1` on a keyframe-sheet part), whose model
    /// draw never runs. Counted under
    /// [`WorldToggles::field_cost_sprite_near`](super::WorldToggles::field_cost_sprite_near).
    pub sprite_near_parts: u32,
    /// Of [`Self::sprite_parts`]: keyframe-sheet parts (`+0x5A == 6`, the
    /// animated renderer `FUN_8001B964` draws one sheet a keyframe entry)
    /// past the near reject, and the sheets they draw.
    pub sprite_sheet_parts: u32,
    pub sprite_sheets: u32,
    /// Of [`Self::sprite_sheet_parts`]: those priced at the path each sheet's
    /// quad takes, their sheets and what they cost.
    pub sprite_sheet_pathed_parts: u32,
    /// The sheets of every keyframe-sheet part, drawn or not, whose poses the
    /// tick pass blends.
    pub sprite_sheets_ticked: u32,
    /// The screen-mask widget is up.
    pub mask_widget: bool,
    /// The property-ramp pool's walk over its live slots
    /// (`World::field_ramp_walk_cycles`).
    pub ramp_walk_cycles: u32,
    /// The ambient emitter's loop ran in the frame's tick pass.
    pub emitter_up: bool,
    pub sprite_sheets_pathed: u32,
    pub sprite_sheet_path_cycles: u32,
    /// Of [`Self::sprite_near_parts`]: the keyframe-sheet ones.
    pub sprite_sheet_near_parts: u32,
    /// The sprite parts are priced by what the walk does with each (the
    /// three counts above) rather than at one mixed price.
    pub sprite_split: bool,
    /// The sprite parts' ticks are priced by their move-VM passes
    /// ([`Self::sprite_vm_ops`]) rather than at one mean.
    pub sprite_vm_split: bool,
    pub default_arm_packets: u32,
    /// Of [`Self::default_arm_packets`]: those built under a texture mode.
    pub default_arm_textured_packets: u32,
    /// [`Self::default_arm_packets`] a shape-`3` build wrote (`+0x9E >> 3 & 0xF`).
    pub default_arm_shape3_packets: u32,
    /// Of [`Self::default_arm_parts`]: those the walk builds and then drops
    /// at the draw-kind-`4` tail's near reject (`0x8001B1A8..0x8001B1DC`,
    /// the view depth under `0xA0` with a render scale), whose model draw
    /// never runs; with the packets their builds wrote, and of those the
    /// shape-`3` and textured ones. Counted under
    /// [`WorldToggles::field_cost_sprite_near`](super::WorldToggles::field_cost_sprite_near).
    pub default_arm_near_parts: u32,
    pub default_arm_near_packets: u32,
    pub default_arm_near_shape3_packets: u32,
    pub default_arm_near_textured_packets: u32,
    /// Under [`Self::default_arm_paths`]: the default-arm builds on shape `2`
    /// (`+0x9E >> 3 & 0xF`), whose fan writes six vertices a packet
    /// (`0x8002833C`), drawn or dropped, with their packets; the drawn parts
    /// off the column price that are camera-relative nodes (`+0x52 &
    /// 0x780`); and, on a kingdom overworld, the drawn parts and their
    /// packets, which the model draw hands to PROT 0901's leaf bank.
    pub default_arm_shape2_packets: u32,
    pub default_arm_facing_parts: u32,
    pub default_arm_overworld_parts: u32,
    pub default_arm_overworld_packets: u32,
    /// The default-arm parts are priced by the build's shape, the static
    /// arm's matrix and the overworld's leaf bank (the four counts above),
    /// under [`WorldToggles::field_cost_default_arm_paths`](super::WorldToggles::field_cost_default_arm_paths).
    pub default_arm_paths: bool,
    /// Of [`Self::default_arm_parts`]: the drawn plain shape-`0` builds,
    /// priced by the columns their vertex loop runs over and the packets
    /// they write (`effect_default_arm::default_arm_build_counts`).
    pub default_arm_column_parts: u32,
    pub default_arm_column_packets: u32,
    pub default_arm_columns: u32,
    /// What those parts cost over their column price: an open arc's build,
    /// and the far-corner sort of a colour word with `0x10000000`.
    pub default_arm_column_extra_cycles: u32,
    /// The table reads of the parts' vertex loops, two a column
    /// (`0x80028618`, `0x80028648`), one a packet on the other builds.
    pub default_arm_saved_columns: u32,
    /// Of [`Self::default_arm_column_parts`], under
    /// [`Self::static_arm_paths`]: those drawn at a render scale other than
    /// `0x1000` (`+0x72`), those a camera-relative node (`+0x52 & 0x780`),
    /// and what their on-screen probes cost past the plain rings' the
    /// column price was read off
    /// ([`super::field_frame_units::onscreen_probe_cycles`]).
    /// The plain parts (no draw kind, sub-mode `0`) whose tick enters the
    /// move VM this frame and the passes their last runs took, under
    /// [`Self::plain_vm_split`].
    pub plain_vm_parts: u32,
    pub plain_vm_ops: u32,
    /// The plain parts' ticks are priced by their wait and their move-VM
    /// passes rather than at one mean.
    pub plain_vm_split: bool,
    /// The drawn default-arm parts priced at the path each packet takes, and
    /// what they cost; their packets are in none of the counts above.
    pub default_arm_pathed_parts: u32,
    pub default_arm_path_cycles: u32,
    pub default_arm_column_scaled_parts: u32,
    pub default_arm_column_facing_parts: u32,
    pub default_arm_column_probe_cycles: i32,
    /// The default-arm column parts are priced by the static arm's paths
    /// (the three counts above).
    pub static_arm_paths: bool,
    /// The live move-VM parts on the static-mesh draw kind `5` (a library
    /// mesh record, `SpawnSubmode::draw_kind_and_mode`), with their meshes'
    /// objects, groups and primitives by leaf kind: the walk's case `5`
    /// draws them through the same arm as the placed statics (`0x8001B1A8`).
    pub mesh_parts: u32,
    /// The parts' draws counted along the static arm instead: what they
    /// cost, and their objects.
    pub mesh_part_path_cycles: u32,
    pub mesh_part_paths: u32,
    pub mesh_part_objects: u32,
    pub mesh_part_groups: u32,
    pub mesh_part_kinds: [u32; 12],
    /// Of [`Self::mesh_part_kinds`]: a part whose colour word `+0x74` has a
    /// non-zero high byte, which sends its primitives through the depth-cued
    /// leaves with the off-screen test, as a placed mesh's cull radius does.
    pub mesh_part_cued_kinds: [u32; 12],
    /// The draws' morph substitution: `FUN_8001C604` calls, the vertices
    /// they copy, and the vertices `FUN_8005B038` blends.
    pub morph_call_cycles: u32,
    pub morph_copied: u32,
    pub morph_vertices: u32,
    /// The cycles of the one-off work the frame's tick pass runs: a
    /// mid-scene camera re-centre (`FUN_80017EC8` and its window sweep
    /// `FUN_801D7B50`, [`World::note_field_recentre`]) and the BGM swap
    /// poller's install (`FUN_8001E54C`, [`World::tick_bgm_swap`]).
    pub event_cycles: u32,
    /// The ops the system script's last game frame ran and those addressed
    /// to another actor ([`crate::world::FieldVmState::system_slice_ops`]);
    /// `None` prices the actor at its mean.
    pub system_ops: Option<(u32, u32)>,
    /// The player's model, when the scene's table holds it.
    /// The player's model draws through the depth-cued leaves: its draw
    /// tint's blend `+0x78` is non-zero (op `4C 81`), under
    /// [`WorldToggles::field_cost_tint_bank`](super::WorldToggles::field_cost_tint_bank).
    pub player_cued: bool,
    pub player: Option<MeshCost>,
    /// The player's depth-cued primitives priced by their leaf outcome at
    /// its live pose
    /// ([`WorldToggles::field_cost_actor_outcomes`](super::WorldToggles::field_cost_actor_outcomes)),
    /// by kind, and what their paths cost, x 10.
    pub player_outcome_kinds: [u32; 12],
    pub player_outcome_cycles_x10: u64,
    /// The player's `+0x42` is raised: its model takes the clip arm.
    pub player_clipped: bool,
    /// The draw walk's near reject drops the player's model (view depth
    /// under `0xA1`, `0x8001AE9C`): only its list entry runs.
    pub player_near_rejected: bool,
    /// The player's render scale `+0x72` is `0`: the animated renderer
    /// `FUN_8001B964` returns at its head (`beq v0,zero` at `0x8001B9A0`),
    /// ahead of every object, so the model costs nothing past its entry.
    pub player_scale0: bool,
    /// What the models' draws cost past their counts
    /// ([`WorldToggles::field_cost_counted_paths`](super::WorldToggles::field_cost_counted_paths)):
    /// the light matrices, the looks (op `4C 45`) and the entry of a player
    /// the draw leaves at its head.
    pub model_path_cycles: u32,
    /// The raised player's anchor stands inside its row's slab.
    pub player_clip_kept: bool,
    /// The clipped player's objects and primitives priced one by one, as
    /// [`Self::npc_clip_path_cycles`] is; `None` takes the pooled figures.
    pub player_clip_path_cycles: Option<u32>,
    /// The field party HUD's panel the player's tick builds this frame
    /// (`FUN_801D0D38`): its members, and the digits of the five numbers
    /// each column prints (level, HP, HP max, MP, MP max). Zero members when
    /// the panel is not built.
    pub hud_members: u32,
    pub hud_digits: u32,
    /// The dialogue reading box the pager draws this frame (`FUN_801D84D0`,
    /// an actor tick): `1` while a box is up. Its rows of text
    /// (`FUN_80036888`, a call a row), the glyphs those rows link, whether
    /// the pager is still typing the page, and whether it draws the page
    /// mark.
    pub box_drawn: u32,
    pub box_rows: u32,
    pub box_glyphs: u32,
    pub box_typing: bool,
    pub box_mark: bool,
    /// The box register's frame style is `1`: the pager draws the rows and
    /// skips the frame's emitter (`beq a1,v0` at `0x801D9960`).
    pub box_unframed: bool,
    /// A closed box's collapse ramp on the frame its fold draws
    /// (`_DAT_801F274C`, `0x1000` the last), `0` on any other: the skin
    /// links fewer side tiles as it folds.
    pub box_fold_ramp: u32,
    /// The pager's call returns on the rest behind a closed box
    /// ([`PagerRest::resting`](legaia_engine_dialog::dialog_window::PagerRest::resting)).
    pub pager_resting: bool,
    /// The typing row's glyphs the typewriter has not shown yet: the row
    /// printer walks them without linking them.
    pub box_hidden_glyphs: u32,
    /// The blanks among the bytes the page shows: walked and advanced over,
    /// linking nothing.
    pub box_spaces: u32,
    /// The bytes the typewriter walked on the pager's last call
    /// (`RowWindow::walked`), under
    /// [`WorldToggles::field_cost_counted_paths`](super::WorldToggles::field_cost_counted_paths);
    /// `None` prices it over the page.
    pub box_walked: Option<u32>,
    /// The option picker the pager draws in a frame of its own beside the
    /// box (`FUN_801D84D0`'s second `FUN_8002C69C` call): its rows, none
    /// with no picker up, and the glyphs they link.
    pub picker_rows: u32,
    pub picker_glyphs: u32,
    /// The narration crawl's roller (`FUN_80037174`, an actor tick), live
    /// this frame: the text slots it draws and their pages' bytes, and the
    /// retired pages it walks past to reach them
    /// (`legaia_engine_field::cutscene_narration::CrawlPassCensus`).
    pub crawl_live: bool,
    pub crawl_lines: u32,
    pub crawl_line_bytes: u32,
    pub crawl_retired_pages: u32,
    pub crawl_retired_bytes: u32,
    /// The morph-weight actors (`4C D8`, tick handler `FUN_8002174C`): each
    /// restores its group's rest pose and blends its deltas every frame,
    /// whatever its weight. Their count, the rest-pose vertices they copy
    /// and the deltas they blend.
    pub morph_weight_actors: u32,
    pub morph_weight_rest_vertices: u32,
    pub morph_weight_deltas: u32,
    /// A kingdom overworld's frame: the sweep's draws take PROT 0901's leaf
    /// bank, and its ground is the overworld emitter's.
    pub overworld: bool,
    /// A kingdom overworld's ground: the window rows and cells the
    /// overworld emitter `FUN_801F89B8` walks.
    pub overworld_ground_rows: u32,
    pub overworld_ground_cells: u32,
    /// Its cells by the path each takes
    /// (`field_frame_units::overworld_ground_cell_cycles`), and whether the
    /// sweep's and the actors' draws are priced by path as well
    /// (`WorldToggles::field_cost_overworld_paths`).
    pub overworld_ground_cycles: u32,
    pub overworld_paths: bool,
    /// Charge the frame the interrupts of the vblanks its time spans
    /// ([`WorldToggles::field_cost_irq_count`](super::WorldToggles::field_cost_irq_count))
    /// rather than a share per hblank of work.
    pub irq_by_vblank: bool,
    /// The vblanks counted from the frame's `VSync` return
    /// ([`WorldToggles::field_cost_vsync_return`](super::WorldToggles::field_cost_vsync_return)).
    pub irq_from_return: bool,
    /// The work outside the priced passes at its measured figure
    /// ([`WorldToggles::field_cost_other_measured`](super::WorldToggles::field_cost_other_measured)).
    pub other_measured: bool,
    /// Price the frame on the recompiler's clock
    /// ([`WorldToggles::field_cost_recompiler_core`](super::WorldToggles::field_cost_recompiler_core)).
    pub recompiler: bool,
    /// Price the frame on a console's CPU
    /// ([`WorldToggles::field_console_frame_cost`](super::WorldToggles::field_console_frame_cost)).
    pub console: bool,
    /// What a console's CPU takes over PCSX-Redux's for the primitives priced
    /// by their leaf path, x 10
    /// ([`PrimPrice::console_delta_x10`](super::field_deco_outcomes::PrimPrice)).
    pub console_path_delta_x10: i64,
    /// What the frame's packets keep the GPU, in half CPU cycles.
    pub gpu_units: u64,
    /// A CD data read streams through the frame
    /// ([`WorldToggles::field_cost_cd_sectors`](super::WorldToggles::field_cost_cd_sectors)):
    /// its sector interrupts land in the frame's time.
    pub cd_sector_stream: bool,
    /// The swap poller's data read as the frame opened, a track's, a
    /// second-slot bank's or the battle pre-stage's: its sectors and the
    /// vsyncs since its issue
    /// ([`field_frame_units::prestage_read_irq_x100`](super::field_frame_units::prestage_read_irq_x100)).
    pub data_read: Option<(u16, i32)>,
}

/// The swap poller's stage-6 pass on PCSX-Redux's scale, the re-attach
/// `FUN_80026478` included (its volume sets and `SsSeqPlay` through
/// `FUN_80062880`): `retail-exec frame-cost --funcs 800243F0,80026478` on the
/// frame after `ropeway` `P2[31]`'s install (walk-film states at vsyncs `100`
/// to `102`, `captures/film-retail/_w77-s2/ropeway_p2_31`) reads `34483` and
/// `22879` cycles. The stage's other work is its latch and the battle
/// pre-stage's re-arm (`0x800247B4..0x800247EC`).
///
/// REF: FUN_800243F0, FUN_80026478
pub const BGM_STAGE6_PASS_CYCLES: u32 = 34_483;
/// One game frame of a `4C 61` CLUT cross-fade's job on PCSX-Redux's scale:
/// the stepper `FUN_801E4794` blends the cell's row and uploads it through
/// `LoadImage` (`FUN_800583C8`, `1629` of it). `retail-exec frame-cost
/// --funcs 801E4794,800583C8` on `uru` `P2[34]` walk-film states at vsyncs
/// `414`, `430` and `446` (`captures/film-retail/_w77-s2/uru_p2_34`) reads
/// twelve calls at `40908` cycles on every frame the record's twelve fades
/// (`+0x1F5..+0x2A5`) run, and none at `470` once they are done.
///
/// REF: FUN_801E4794, FUN_800583C8
pub const CLUT_CROSS_FADE_CALL_CYCLES: u32 = 3_409;
/// A `4C 61` cross-fade's first frame: with its counter `+0x54` at zero
/// (`bne v1,zero,0x801e49fc` at `0x801E47D0`) the stepper allocates its
/// `0xE0`-byte scratch (`FUN_80017888`), reads both cells back
/// (`StoreImage`, `FUN_8005842C` at `0x801E4820` and `0x801E4860`), waits out
/// the queue (`DrawSync`, `FUN_80058104`) and builds each channel's delta
/// (`0x801E4884..0x801E49F4`) before the step it runs every frame.
/// `retail-exec frame-cost --funcs 801E4794 --calls` on an `uru` `P2[34]`
/// walk-film state at vsync `808`
/// (`captures/film-retail/_w81-s3/uru_p2_34_states`) reads the twelve calls
/// of the frame the record arms its second run of fades on at
/// `10663..10667` cycles each, and `3409` on the frame after.
///
/// REF: FUN_801E4794
pub const CLUT_CROSS_FADE_ARM_CYCLES: u32 = 10_664;

/// The swap poller's stage-2 pass for a track over its settled one: the read
/// kick `FUN_8001FC00`. `autorun_field_frame_profile.lua` on `ropeway`
/// `P2[31]` reads the pass at `3404` cycles less its interrupts and the
/// settled one at `248`.
///
/// REF: FUN_800243F0, FUN_8001FC00
pub const BGM_KICK_PASS_CYCLES: u32 = 3_404 - 248;
/// The BGM slot's stop `FUN_800266E0` over an open source, nearly all of it
/// `SsSeqStop` (`FUN_80064370`, `3852`): `retail-exec frame-cost
/// --recompiler-clock --calls` on `vozz`'s Genesis Tree touch, whose record
/// stops the outgoing score by op `0x35` sub-op 2.
///
/// REF: FUN_800266E0, FUN_80064370
pub const BGM_SLOT_STOP_CYCLES: u32 = 3_942;
/// The volume set ahead of it on a slot still up: its fixed path and a voice
/// record of the walk `FUN_80067E9C`.
///
/// REF: FUN_8002657C, FUN_80067E9C
const BGM_SLOT_MUTE_CYCLES: u32 = 1_662;
const BGM_SLOT_MUTE_VOICE_CYCLES: u32 = 554;
/// What stage 2's close of the outgoing track adds to its frame's ring
/// sample. The sample counts from the return of the close's `VSync(0)`
/// (`0x8002654C`): behind it run `SsSeqStop` and `SsSeqClose`
/// (`FUN_80064370`, `FUN_80061E94`), `21273` cycles to the routine's return,
/// and the `10486` from the frame's entry to the poller drop out. Off the
/// same scene's frame at vsync `1191`.
///
/// REF: FUN_800243F0, FUN_80026520, FUN_80064370, FUN_80061E94
pub const BGM_SLOT_CLOSE_CYCLES: u32 = 21_273 - 10_486;
/// The same pass for the second slot, which prints its bank's name first
/// (`FUN_800567A8` at `0x800249B8`): `15134` cycles on `uru` `P2[29]`'s
/// request of `2055`.
///
/// REF: FUN_800243F0, FUN_8001FC00, FUN_800567A8
pub const SIDE_BAND_KICK_PASS_CYCLES: u32 = 15_134 - 248;
/// The pass that leaves the track's stage 4: `DrawSync`, the voice stop and
/// the close of the parked source (`0x80024730..0x8002475C`), `8591` cycles
/// on `ropeway` `P2[31]`.
///
/// REF: FUN_800243F0, FUN_8002614C, FUN_800266E0, FUN_80026520
pub const BGM_STAGE4_PASS_CYCLES: u32 = 8_591 - 248;

/// [`BGM_STAGE6_PASS_CYCLES`]'s re-attach, which a paused slot (sound-flag
/// bit 1, `0x8002479C`) skips. `ropeway`'s score owned
/// [`BGM_REATTACH_VOICES`] records.
pub const BGM_REATTACH_CYCLES: u32 = 22_879;
/// The voice records the measured re-attach walked: `FUN_80067E9C` reads
/// `10489` cycles, `1605` and `554` a record
/// ([`super::field_frame_units::score_fade_step_cycles`]).
const BGM_REATTACH_VOICES: u32 = 16;

/// The call that starts or replays the slot's score (`FUN_80026478`) with
/// `voices` records keyed by a score: it sets the volume twice, and each set
/// walks the records (`FUN_80067E9C`). Films' states read `24842` cycles at
/// `18` records (`kor5` `P2[5]`), `25066` on `bubu2` `P2[2]`'s replay and
/// `28254` at `21` (`garmel`'s rising Zeto).
///
/// REF: FUN_80026478, FUN_80062A0C, FUN_80067E9C
pub fn bgm_reattach_cycles(voices: u32) -> u32 {
    const WALKS: u32 = 2 * 554;
    BGM_REATTACH_CYCLES - BGM_REATTACH_VOICES * WALKS + voices * WALKS
}

/// The score calc's cycles over a quiet vblank for each vblank a battle
/// frame can reach ([`World::note_score_blank_cycles`]).
pub type ScoreBlanks = [u32; super::SCORED_BLANKS];

impl World {
    /// A CD data read streams sectors this frame on a drive that seeks: the
    /// BGM swap poller's payload read (stage `3`, [`BgmSwapPoller::reading`])
    /// or the second slot's. Each sector raises a data-ready interrupt
    /// ([`field_frame_units::CD_SECTOR_IRQ_CYCLES`]). On PCSX-Redux's drive
    /// the read's own schedule prices it ([`Self::field_poller_read`]).
    ///
    /// [`BgmSwapPoller::reading`]: legaia_engine_system::sound_state::BgmSwapPoller::reading
    ///
    /// [`field_frame_units::CD_SECTOR_IRQ_CYCLES`]: super::field_frame_units::CD_SECTOR_IRQ_CYCLES
    ///
    /// REF: FUN_800243F0, FUN_8001FC00, FUN_8005DAB0
    pub fn field_cd_read_streaming(&self) -> bool {
        // The sectors come behind a seek of twelve vsyncs, one every `0.4`.
        let side_band = !self.audio.bgm_swap.in_flight()
            && self.audio.side_band_load.in_flight()
            && self
                .audio
                .poller_read
                .is_some_and(|(n, age)| (12..12 + i32::from(n) * 2 / 5).contains(&age));
        // A departure's chunk: the read's last stretch, behind the seek.
        let chunk = self.scene_transition_hold.as_ref().is_some_and(|h| {
            h.chunk_read()
                .is_some_and(|(n, age)| age > 0 && h.stream_left() <= u32::from(n) * 2 / 5)
        });
        self.field_drive_seeks() && (self.audio.bgm_swap.reading() || side_band || chunk)
    }

    /// The drive's read as the frame in flight met it, the swap poller's
    /// payload for either slot or a departure's scene chunk
    /// ([`SceneTransitionHold::chunk_read`]): its sectors and the vsyncs since the frame that kicked it,
    /// which is this one when the pass ahead is stage `2`'s. `reprice` asks a
    /// vsync on. `None` with no read or on a drive that seeks.
    ///
    /// Both slots read through `FUN_8001FC00` on the drive the battle
    /// pre-stage reads on, and raise the same interrupts: profiles
    /// (`autorun_field_frame_profile.lua`) of `ropeway` `P2[31]`'s track and
    /// of `uru` `P2[29]`'s bank `2055` read the three command answers behind
    /// the kick, a sector `0.83` vsyncs on, the others from `12.83` vsyncs
    /// every `0.4`, and the pause's answers at `54.05`.
    ///
    /// [`SceneTransitionHold::chunk_read`]: legaia_engine_field::scene_transition_actor::SceneTransitionHold::chunk_read
    ///
    /// REF: FUN_800243F0, FUN_8001FC00, FUN_8005DAB0, FUN_80021934
    fn field_poller_read(&self, reprice: bool) -> Option<(u16, i32)> {
        if self.field_drive_seeks() {
            return None;
        }
        if !reprice {
            if self.audio.bgm_swap.kicks_next() {
                return Some((Self::BGM_SWAP_READ_SECTORS, 0));
            }
            if !self.audio.bgm_swap.in_flight() && self.audio.side_band_load.kicks_next() {
                return Some((self.side_band_read_sectors(), 0));
            }
        }
        // A departure's chunk read owns the drive: its state `1` waits out
        // any other.
        let (sectors, age) = self
            .scene_transition_hold
            .as_ref()
            .and_then(|h| h.chunk_read())
            .or(self.audio.poller_read)?;
        let age = age - i32::from(reprice);
        (age <= i32::from(super::battle_prestage::prestage_read_vsyncs(sectors)))
            .then_some((sectors, age))
    }

    /// What the swap poller's pass on the frame about to open costs over the
    /// settled poller's `248` cycles: either slot's read kick, the track's
    /// stage `4` and its install (stage `5`), and the bank's install (stage
    /// `4`). The re-attach is owed by the install.
    ///
    /// REF: FUN_800243F0, FUN_8001E54C
    fn price_poller_pass(&mut self) {
        let mut cycles = 0;
        let bgm = &self.audio.bgm_swap;
        if bgm.in_flight() {
            if bgm.kicks_next() {
                cycles += BGM_KICK_PASS_CYCLES;
                if std::mem::take(&mut self.audio.bgm_slot_close_due) {
                    cycles += BGM_SLOT_CLOSE_CYCLES;
                    self.field_cost_vsync_wait = true;
                }
            } else if bgm.settles_next() {
                cycles += BGM_STAGE4_PASS_CYCLES;
            } else if bgm.installs_next() {
                cycles += self.audio.bgm_install_cycles;
                self.audio.bgm_reattach_price_due = self.toggles.field_cost_bgm_reattach;
            }
        } else if self.audio.side_band_load.kicks_next() {
            cycles += SIDE_BAND_KICK_PASS_CYCLES;
        } else if self.audio.side_band_load.installs_next() {
            cycles += self.audio.side_band_install_cycles;
        }
        self.field_cost_event_cycles = self.field_cost_event_cycles.saturating_add(cycles);
    }

    /// Install the scene's static cost inputs (a scene entry's), or drop them.
    /// The pacer's ring starts the scene empty: the mode transition
    /// `FUN_80016230` zeroes all sixteen entries (`0x80016234..0x80016274`)
    /// on every mode change, a field load's included, and retail's ring reads
    /// `0` on the first field frame after one (`doman_arrival_from_korb2`,
    /// `son_arrival_from_doman`).
    pub fn install_field_cost_table(&mut self, table: Option<FieldCostTable>) {
        self.field_cost_live_models.get_mut().clear();
        let scratch = self.field_cost_scratch.get_mut();
        scratch.sweep = None;
        scratch.ground = None;
        self.field_cost_offset = 0;
        self.field_drawn_table_cost = None;
        self.field_table_built = 0;
        self.field_table_wait = 0;
        // A re-price owed to the departing scene's last frame is not the
        // new scene's.
        self.field_cost_reprice_due = false;
        self.field_cost_event_cycles = 0;
        self.field_cost_vsync_wait = false;
        // The readout the departing scene built is not the new scene's:
        // `FUN_801D0D38` rearms its idle countdown on the scene change, so
        // the new scene's first frames build no panel until a host says so.
        self.field_cost_hud_drawn = false;
        if table.is_some() {
            self.clock.frame_step_telemetry =
                legaia_engine_vm::actor_tick::FrameStepTelemetry::new();
        }
        self.field_cost_table = table;
    }

    /// The Ra-Seru mesh swap changed a player-bank mesh: the cost table and
    /// the live models priced off that bank follow it.
    pub(crate) fn refresh_field_cost_heads(&mut self) {
        self.field_cost_live_models.get_mut().clear();
        if let Some(table) = self.field_cost_table.as_mut() {
            table.refresh_heads(&self.field_head_pool);
        }
    }

    /// Price the field frame about to open, when the model is on
    /// ([`WorldToggles::field_frame_cost`](super::WorldToggles::field_frame_cost)):
    /// the frame cost [`FrameClock::open_costed_game_frame`] resolves the
    /// next step with. A frame with no published view keeps the last price.
    ///
    /// [`FrameClock::open_costed_game_frame`]: legaia_engine_vm::frame_clock::FrameClock::open_costed_game_frame
    ///
    /// Only a field or cutscene frame is priced. A minigame screen keeps its
    /// own step: a price the model left from the field it opened over is
    /// dropped there, and the step holds where it is.
    pub(in crate::world) fn price_field_frame(&mut self) {
        if !self.toggles.field_frame_cost {
            return;
        }
        if !self.field_frame_priced_mode() {
            return;
        }
        self.field_cost_vsync_wait = false;
        // The one-off work owed is what this frame's own tick runs: a
        // re-centre outside a priced frame (a seed's replay, a frame the
        // model left unpriced) is no frame's.
        self.field_cost_event_cycles = 0;
        // Each live `4C 61` cross-fade's job runs once on this frame's tick.
        if self.toggles.field_cost_clut_fades {
            let live = self
                .ambient
                .clut_fx
                .iter()
                .filter(|fx| !matches!(fx.phase, crate::world::ClutCellFxPhase::Immediate))
                .count() as u32;
            self.field_cost_event_cycles = self
                .field_cost_event_cycles
                .saturating_add(live * CLUT_CROSS_FADE_CALL_CYCLES);
        }
        // Stage 6, the frame after, re-attaches the slot (`FUN_80026478`).
        if std::mem::take(&mut self.audio.bgm_reattach_price_due) {
            let mut cycles = BGM_STAGE6_PASS_CYCLES - BGM_REATTACH_CYCLES;
            if !self.audio.bgm_script_paused {
                cycles += bgm_reattach_cycles(u32::from(self.score_voices));
            }
            self.field_cost_event_cycles = self.field_cost_event_cycles.saturating_add(cycles);
        }
        self.price_poller_pass();
        if let Some(cost) = self.field_frame_price_now(false) {
            self.clock.frame_cost = Some(cost);
            self.field_cost_priced = true;
            self.field_cost_reprice_due = self.toggles.field_cost_own_draw;
        } else if self.field_cost_table.is_some() {
            // No camera stands yet, and this frame's own tick may seat it:
            // `opurud`'s record does, on the frame its first palette upload
            // runs. The re-price then finds the view.
            self.field_cost_reprice_due = self.toggles.field_cost_own_draw;
        }
    }

    /// A mid-scene camera re-centre ran (`FUN_80017EC8`): its fixed work and
    /// the window sweep it just planned, `freed` actors off the old list
    /// first, go into the price of the frame whose scripts ran it.
    ///
    /// A PCSX-Redux profile of `son_arrival_from_doman` puts `378` hblanks
    /// of the first `son` frame inside the arrival record's player move, the
    /// re-centre, nearly all of it the sweep's cell loop. That frame costs `1005` hblanks to the `616` after it: past the
    /// `0x2D0` rung, so it runs `4` vsyncs and so does the next.
    ///
    /// REF: FUN_80017EC8, FUN_801D7B50
    pub(in crate::world) fn note_field_recentre(
        &mut self,
        paths: &legaia_engine_field::field_regions::WindowSweepPaths,
        freed: u32,
    ) {
        if !self.toggles.field_frame_cost {
            return;
        }
        let cycles = super::field_frame_units::RECENTRE_CYCLES
            + super::field_frame_units::window_sweep_cycles(paths, freed);
        self.field_cost_event_cycles = self.field_cost_event_cycles.saturating_add(cycles);
    }

    /// A `4C 61` cross-fade was spawned on this frame's tick: retail's fade
    /// actor runs its stepper's set-up arm on the frame the op spawns it
    /// ([`CLUT_CROSS_FADE_ARM_CYCLES`]; the film state's arming frame runs
    /// the record's ops and the twelve set-up calls in one tick pass), so the
    /// frame in flight pays it
    /// ([`WorldToggles::field_cost_clut_fade_arm`](super::WorldToggles::field_cost_clut_fade_arm)).
    ///
    /// REF: FUN_801E4794, FUN_801E4C58
    pub(in crate::world) fn note_field_clut_fade_armed(&mut self) {
        if !self.toggles.field_frame_cost
            || !self.toggles.field_cost_clut_fades
            || !self.toggles.field_cost_clut_fade_arm
        {
            return;
        }
        self.field_cost_event_cycles = self
            .field_cost_event_cycles
            .saturating_add(CLUT_CROSS_FADE_ARM_CYCLES);
    }

    /// Op `0x35` sub-op `4` replayed the score on this frame's tick: the
    /// replay `FUN_80026478` runs inside the op. `retail-exec frame-cost
    /// --funcs 80026478 --calls` on `bubu2` `P2[2]`'s walk-film state at
    /// vsync `5106` (`captures/film-retail/_w82-s5b/bubu2_p2_2`) reads the
    /// one call at `25066` cycles; the swap's stage-6 re-attach is the same
    /// routine ([`bgm_reattach_cycles`],
    /// [`WorldToggles::field_cost_bgm_reattach`](super::WorldToggles::field_cost_bgm_reattach)).
    ///
    /// REF: FUN_80026478
    pub(in crate::world) fn note_field_bgm_replayed(&mut self) {
        if !self.toggles.field_frame_cost || !self.toggles.field_cost_bgm_reattach {
            return;
        }
        self.field_cost_event_cycles = self
            .field_cost_event_cycles
            .saturating_add(bgm_reattach_cycles(u32::from(self.score_voices)));
    }

    /// The slot's open source was stopped on this frame's tick, by op `0x35`
    /// sub-op `2` or a timed release's expiry ([`BGM_SLOT_STOP_CYCLES`]).
    ///
    /// The first stop since the slot was attached also takes its volume down
    /// (`FUN_8002657C`, which returns at once on a slot already at `0`): that
    /// walks the score's voice records, and the next vblank's calc writes
    /// each of them to the SPU, as it does a keyed voice. `korb3` `P2[2]`'s
    /// expiry on the frame of vsync `3879` runs `17238` cycles over `21`
    /// records and the vblank behind it `28227` against `7167`.
    ///
    /// REF: FUN_800266E0, FUN_800267FC, FUN_8002657C, FUN_80065BAC
    pub(in crate::world) fn note_field_bgm_stopped(&mut self) {
        if !self.toggles.field_frame_cost || !self.toggles.field_cost_exact_paths {
            return;
        }
        let mut cycles = BGM_SLOT_STOP_CYCLES;
        let attach = self.audio.bgm_attach_count();
        if self.audio.bgm_muted_attach.replace(attach) != Some(attach) {
            let voices = u32::from(self.score_voices);
            cycles += BGM_SLOT_MUTE_CYCLES + voices * BGM_SLOT_MUTE_VOICE_CYCLES;
            if self.toggles.field_cost_score_flush_voices {
                self.score_vsync_layers = self.score_vsync_layers.saturating_add(self.score_voices);
            }
        }
        self.field_cost_event_cycles = self.field_cost_event_cycles.saturating_add(cycles);
    }

    /// A part's op `0x25` seated a child on this frame's tick: the spawn and
    /// the child's first run happen inside the op
    /// ([`super::field_frame_units::part_child_spawn_cycles`]), so they go
    /// into the price of the frame in flight
    /// ([`WorldToggles::field_cost_plain_part_vm`](super::WorldToggles::field_cost_plain_part_vm)).
    ///
    /// REF: FUN_80021B04, FUN_80023070 (`0x80023900`)
    pub(in crate::world) fn note_field_part_child_spawned(&mut self, child: usize) {
        if !self.toggles.field_frame_cost || !self.toggles.field_cost_plain_part_vm {
            return;
        }
        self.field_cost_event_cycles = self.field_cost_event_cycles.saturating_add(
            super::field_frame_units::part_child_spawn_cycles(
                self.ambient.fx.get(child).map_or(0, |p| p.last_vm_cycles),
            ),
        );
    }

    /// A spawned record's slice reached the op at `code`: its dispatch goes
    /// into the price of the frame in flight.
    ///
    /// The runner's loop is the same around every op and the dispatcher's
    /// path goes by the opcode
    /// ([`record_op_cycles`](super::field_frame_units::record_op_cycles));
    /// the slice's `first` op is in the record actor's own tick, priced as a
    /// script context's. An op addressed to another actor (`0x80` up), the
    /// first one too, walks the script-actor list from its head for the
    /// target's id (`FUN_8003C83C`, `18` cycles an actor passed,
    /// [`Self::actors_ahead_of`]). `town01`'s attack record runs seven at
    /// targets near the list's tail, `88` actors a walk. Op `0x23` samples
    /// the floor under the actor it places (`0x801DEC60`), which on a stair
    /// tile scans the elevation table: `uru` `P2[32]` places eight in one
    /// frame, `1154..3651` cycles a sample.
    ///
    /// `channels` is the scene's channel set, which the runner holds out of
    /// the world while a slice runs.
    ///
    // REF: FUN_801DE840, FUN_80039B7C, FUN_8003C83C, FUN_80019278
    pub(in crate::world) fn note_record_op(
        &mut self,
        channels: &[legaia_engine_field::field_channels::FieldChannel],
        code: &[u8],
        first: bool,
    ) {
        use super::field_frame_units as u;
        if !self.toggles.field_frame_cost || !self.toggles.field_cost_exact_paths {
            return;
        }
        let Some(&op) = code.first() else {
            return;
        };
        let mut cycles = if first {
            0
        } else {
            u::RECORD_OP_LOOP_CYCLES + u::record_op_cycles(code)
        };
        if op == 0xA3
            && let &[_, target, x, z, ..] = code
            && let Some(c) = channels
                .iter()
                .find(|c| c.ctx.script_id == u16::from(target))
            && c.ctx.flags & 0x2000_0000 == 0
            && (c.ctx.flags & 0x0002_0200 != 0 || self.party.scene_save_allowed)
        {
            // `grid_to_world`'s seat, which the arm stores ahead of the call.
            let seat = |b: u8| i16::from(b & 0x7F) * 128 + 64 + i16::from(b >> 7) * 64;
            cycles += self.floor_sample_cycles(seat(x), seat(z), c.ctx.flags);
        }
        if op & 0x80 != 0
            && let Some(&target) = code.get(1)
            && target < 0xF8
        {
            cycles += u::ACTOR_FIND_CYCLES
                + self.actors_ahead_of(channels, target) * u::ACTOR_FIND_STEP_CYCLES;
        }
        self.field_cost_event_cycles = self.field_cost_event_cycles.saturating_add(cycles);
    }

    /// How many nodes of the script-actor list `_DAT_8007C354` stand ahead
    /// of the one with script id `target`, all of them when none has it.
    ///
    /// The list holds the placements the spawn loop linked, then the bound
    /// objects, then the placements a seat linked back at the tail, oldest
    /// first ([`FieldNpcState::tail_relinks`](super::FieldNpcState::tail_relinks)).
    /// A node whose retire bit is up is off the list by the next walk.
    ///
    // REF: FUN_8003C83C, FUN_80020454, FUN_801D81E0
    fn actors_ahead_of(
        &self,
        channels: &[legaia_engine_field::field_channels::FieldChannel],
        target: u8,
    ) -> u32 {
        use legaia_engine_field::field_channels::{CONTEXT_RETIRE_BIT, FieldChannel};
        let relinks = &self.npcs.tail_relinks;
        let relink = |c: &FieldChannel| {
            let slot = u8::try_from(c.placement_index)
                .ok()
                .filter(|_| !c.object_bind);
            slot.and_then(|s| relinks.iter().position(|&r| r == s))
        };
        let live = |c: &&FieldChannel| c.ctx.flags & CONTEXT_RETIRE_BIT == 0;
        let is_target = |c: &FieldChannel| c.ctx.script_id == u16::from(target);
        let mut ahead = 0;
        for objects in [false, true] {
            for c in channels.iter().filter(live) {
                if c.object_bind == objects && relink(c).is_none() {
                    if is_target(c) {
                        return ahead;
                    }
                    ahead += 1;
                }
            }
        }
        let mut tail: Vec<(usize, bool)> = channels
            .iter()
            .filter(live)
            .filter_map(|c| relink(c).map(|at| (at, is_target(c))))
            .collect();
        tail.sort_unstable();
        ahead + tail.iter().position(|&(_, hit)| hit).unwrap_or(tail.len()) as u32
    }

    /// The frame in flight's scripts closed a sound source through
    /// `FUN_80026520`, whose `VSync(0)` (`0x8002654C`) waits for the next
    /// vblank before `SsSeqClose`.
    ///
    /// The wait costs the frame wall time and nothing in its ring sample:
    /// libetc's `VSync` stores the root counter and the vblank count on its
    /// return (`0x8005FC9C..0x8005FCB0`), so the pacer's `VSync(1)` in
    /// `FUN_800173BC` measures the frame's time from that vblank, and its
    /// `VSync(step)` counts the step from it. A frame whose work before the
    /// close fits inside its first vsync runs one vsync longer than its step
    /// law says. `kor5`'s BGM swap commit (`0x801E0264`, the close at
    /// `0x801E029C`) runs `4` vsyncs at step `3` on a ring sample of `562`
    /// on PCSX-Redux, its field VM's own work `25` hblanks before the wait.
    ///
    /// REF: FUN_80026520, FUN_8005FB84, FUN_80016B6C
    pub fn note_field_frame_vsync_wait(&mut self) {
        if !self.field_cost_priced || !self.toggles.field_frame_cost {
            return;
        }
        if !std::mem::replace(&mut self.field_cost_vsync_wait, true) {
            self.field_cost_reprice_due |= self.toggles.field_cost_own_draw;
        }
    }

    /// The host built the field party HUD's panel on the game frame in flight,
    /// or did not. `FUN_801D0D38` runs inside the player's tick
    /// (`jal 0x801D0D38` at `0x801D1660`) and, once its idle countdown runs
    /// out, prints a column per party member: `214` cycles a frame on its
    /// suppress or countdown arm, `12688` with one member and `33107..38239`
    /// with three (`retail-exec frame-cost --funcs 801D0D38` over the
    /// library's field states). The frame-cost model prices it under
    /// [`WorldToggles::field_cost_hud`](super::WorldToggles::field_cost_hud)
    /// ([`FieldFrameFeatures::hud_members`]); a host calls this once a frame
    /// with what its own HUD decided.
    ///
    /// REF: FUN_801D0D38
    pub fn note_field_hud_drawn(&mut self, drawn: bool) {
        self.field_cost_hud_drawn = drawn;
    }

    /// The members and printed digits of the party HUD's panel
    /// ([`FieldFrameFeatures::hud_members`]): the party count `0x80084594`
    /// the column loop walks (`0x801D1010..0x801D1174`), each column's level
    /// and HP / MP pairs. `(0, 0)` while no panel is built.
    fn field_cost_hud_panel(&self) -> (u32, u32) {
        if !self.field_cost_hud_drawn || !self.toggles.field_cost_hud {
            return (0, 0);
        }
        let digits = |v: u32| v.max(1).ilog10() + 1;
        let count = usize::from(self.party.party_count).min(3);
        let mut n = 0;
        let mut d = 0;
        for ordinal in 0..count {
            let slot = self.party_roster_slot(ordinal);
            let Some(rec) = self.party.roster.members.get(slot) else {
                continue;
            };
            let h = rec.hp_mp_sp();
            n += 1;
            d += digits(u32::from(rec.magic_rank()))
                + [h.hp_cur, h.hp_max, h.mp_cur, h.mp_max]
                    .into_iter()
                    .map(|v| digits(u32::from(v)))
                    .sum::<u32>();
        }
        (n, d)
    }

    /// The panel the pager's box is drawn off this frame, in
    /// [`Self::field_cost_dialog_box`]'s order.
    fn field_cost_live_panel(&self) -> Option<&legaia_engine_dialog::dialog::OwnedDialogPanel> {
        self.card_pager_panel()
            .or_else(|| self.script_dialog_panel())
            .or_else(|| self.card_held_panel())
            .or_else(|| {
                let inline = self.dialog.inline.as_ref()?;
                inline
                    .panel
                    .as_ref()
                    .or(inline.held_box.as_ref().map(|h| &h.panel))
            })
    }

    /// The option picker drawn beside the box, for
    /// [`FieldFrameFeatures::picker_rows`]: its rows and the glyphs they
    /// link, `(0, 0)` with none up or with its slide not started.
    fn field_cost_picker(&self) -> (u32, u32) {
        let up = self.toggles.field_cost_box && self.toggles.field_cost_picker;
        let Some(panel) = self
            .field_cost_live_panel()
            .filter(|p| up && p.picker_rect().is_some())
        else {
            return (0, 0);
        };
        let labels = panel.picker_labels();
        let glyphs = labels
            .iter()
            .map(|l| {
                // A `0xCE` / `0xCF` pair is not a letter; a printed counter's
                // digits are.
                let l = legaia_font::numeral_escape_plain(l);
                let (mut n, mut i) = (0u32, 0);
                while let Some(&b) = l.get(i) {
                    let pair = matches!(b, 0xCE | 0xCF);
                    n += u32::from(!pair && b != b' ');
                    i += 1 + usize::from(pair);
                }
                n
            })
            .sum();
        (labels.len() as u32, glyphs)
    }

    /// Cycles the ramp pool's ticker `FUN_80036D80` spends on its live slots
    /// this frame
    /// ([`RampKind::walk_cycles`](legaia_engine_motion_vm::ambient_motion::RampKind::walk_cycles)).
    /// Retail runs every script tween through the one pool `0x801C66A0`; the
    /// port keeps each family's beside the state it moves. `taiku` `P2[13]`'s
    /// `21` slots cost `2692` cycles, over an hblank.
    ///
    /// REF: FUN_80036D80, FUN_8003C5F0
    fn field_ramp_walk_cycles(&self) -> u32 {
        use legaia_engine_field::object_tint::ObjectRampSlot;
        use legaia_engine_motion_vm::ambient_motion::RampKind;
        let speed = self.clock.frame_step;
        let last = |remaining: i32| remaining <= i32::from(speed);
        let objects: u32 = self
            .field_vm
            .object_slot_ramps
            .iter()
            .map(|r| {
                let kind = match r.slot {
                    ObjectRampSlot::TintColour => RampKind::Rgb,
                    _ => RampKind::U16,
                };
                kind.walk_cycles(last(r.remaining))
            })
            .sum();
        let tints: u32 = self
            .field_vm
            .actor_tints
            .values()
            .map(|t| {
                let lane = |r: Option<legaia_engine_field::object_tint::TintRamp>,
                            kind: RampKind| {
                    r.map_or(0, |r| kind.walk_cycles(last(r.remaining)))
                };
                lane(t.colour_ramp, RampKind::Rgb) + lane(t.blend_ramp, RampKind::U16)
            })
            .sum();
        let streams: u32 = self
            .npcs
            .ambient
            .values()
            .map(|a| a.vm.ramps.walk_cycles(speed))
            .sum();
        let pools = [
            &self.camera.offset_ramps,
            &self.terrain.floor_ladder_ramps,
            &self.npcs.heading_ramps,
            &self.npcs.slot_ramps,
            &self.npcs.face_ramps,
            &self.locomotion.player_scale_ramps,
            &self.locomotion.player_slot_ramps,
        ];
        objects
            + tints
            + streams
            + pools.iter().map(|p| p.walk_cycles(speed)).sum::<u32>()
            + self.npcs.looks.walk_cycles(speed)
            + self.rumble.ramp_walk_cycles(speed)
            + self.field_ripple.ramp_walk_cycles(speed)
    }

    /// The dialogue box the pager draws this frame, for
    /// [`FieldFrameFeatures::box_drawn`]: the box both hosts draw (a title
    /// card's pager first, then the script panel, a card's held rows and the
    /// inline talk's, a held box between two pages included), its rows and
    /// the glyphs they link (a space and a row break link nothing), whether
    /// a row is still being typed and whether the page mark is up - never on
    /// a card, whose automatic press is counting. A closed box still folding
    /// ([`DialogState::closing_box`](legaia_engine_field::dialog_state::DialogState::closing_box))
    /// draws its rows on the press's own frame and its skin alone after it:
    /// state `0xA` branches past the rows and the mark (`0x801D966C`).
    /// `None` with no box, or with
    /// [`WorldToggles::field_cost_box`](super::WorldToggles::field_cost_box)
    /// down.
    ///
    /// REF: FUN_801D84D0, FUN_80036888
    fn field_cost_dialog_box(&self) -> Option<(u32, u32, bool, bool, u32, u32)> {
        if !self.toggles.field_cost_box {
            return None;
        }
        let card = self.card_pager_panel();
        let live = self.field_cost_live_panel();
        let folding = live.is_none();
        let panel = match live {
            Some(panel) => panel,
            None => {
                let ramp = self.dialog.pager_rest.box_ramp()?;
                let panel = self.dialog.closing_box.as_ref()?;
                if ramp > 0 {
                    return Some((0, 0, false, false, 0, 0));
                }
                panel
            }
        };
        let page = panel.page_bytes();
        let glyphs = page.iter().filter(|&&b| b != b' ' && b != b'|').count() as u32;
        let rows = if page.is_empty() {
            0
        } else {
            page.iter().filter(|&&b| b == b'|').count() as u32 + 1
        };
        let typed = panel.window().and_then(|w| w.typing_row());
        // The pager draws the row it types only once a unit of it is due
        // (`beq a2,zero` at `0x801D9728` on the reveal counter): between two
        // rows the page stands at the finished ones.
        let unbegun = self.toggles.field_cost_counted_paths
            && rows > 1
            && typed.is_some_and(|(_, units)| units == 0);
        Some((
            rows - u32::from(unbegun),
            glyphs,
            typed.is_some(),
            card.is_none() && !folding && panel.advance_icon().is_some(),
            if unbegun {
                0
            } else {
                panel.typing_row_hidden_glyphs()
            },
            page.iter().filter(|&&b| b == b' ').count() as u32,
        ))
    }

    /// The model's price of what the field draws now, CD-XA load included,
    /// recording its work and load ([`Self::field_cost_work`],
    /// [`Self::field_cost_xa_loaded`]). `None` with no published view.
    ///
    /// `reprice` keeps the CLUT-cell cycler uploads the frame opened with:
    /// that count already names the uploads the frame's own tick runs (the
    /// parts whose gate reads past `1` as the frame opens), and counted
    /// again after the tick it names the next frame's.
    fn field_frame_price_now(&mut self, reprice: bool) -> Option<i32> {
        // Neither count needs a camera, so a frame that opens with none still
        // keeps them for its re-price.
        if !reprice {
            self.field_cost_open_cyclers = self.field_cost_cycler_uploads();
            self.field_cost_open_xa_left = self.audio.field_xa_busy_frames;
            self.field_cost_open_ramp_walk = if self.toggles.field_cost_counted_paths {
                self.field_ramp_walk_cycles()
            } else {
                0
            };
        }
        self.field_cost_repricing = reprice;
        let features = self.field_frame_features();
        self.field_cost_repricing = false;
        let mut f = features?;
        (
            f.cycler_calls,
            f.cycler_dma_uploads,
            f.cycler_texels,
            f.cycler_zero_texels,
            f.cycler_grey_texels,
            f.cycler_cycles,
        ) = self.field_cost_open_cyclers;
        f.ramp_walk_cycles = self.field_cost_open_ramp_walk;
        self.field_cost_last_priced = Some(f);
        let x100 = self.field_price_x100(&f) + i64::from(self.field_cost_offset) * 100;
        self.field_cost_exact_x100 = x100;
        let cost = (x100 / 100) as i32;
        // Retail's entry is `max(cpu, gpu of the previous table)`.
        let cost = match self.field_drawn_table_cost {
            Some(gpu) if self.toggles.field_gpu_cost_step => cost.max(i32::from(gpu)),
            _ => cost,
        };
        self.field_cost_work = cost;
        // A read that ends inside the frame ends where it stood as the frame
        // opened. The re-price runs a vsync on, with the drive's count a
        // vsync lower: read there, `retock`'s inn stay priced the frame its
        // rest clip's `Pause` falls in `621` where the opening price read
        // `804` and retail's frame costs `734` (`--cd-trace`, the `Pause`
        // `2.5` vsyncs in), so the frame behind it ran three vsyncs to
        // retail's four and the stay's replay keyed a vsync early.
        self.field_cost_xa_left_open =
            (reprice && self.field_cost_open_xa_left > 0).then_some(self.field_cost_open_xa_left);
        self.field_cost_xa_loaded =
            self.field_cost_xa_left_open.is_some() || self.field_xa_reading();
        let priced = self.field_xa_polled_cost(cost).clamp(0, 0x7FFF);
        // On a console the entry is read behind `DrawSync(0)`
        // (`0x800174D8`): a frame lasts until the GPU is done with the table
        // the frame before it linked.
        if self.toggles.field_console_clock() {
            if !reprice {
                self.field_table_wait = std::mem::take(&mut self.field_table_built);
            }
            self.field_table_built = field_table_hblanks(f.gpu_units);
        } else {
            self.field_table_wait = 0;
        }
        let gpu_bound = priced < i32::from(self.field_table_wait);
        let priced = priced.max(i32::from(self.field_table_wait));
        if gpu_bound {
            self.field_cost_exact_x100 = i64::from(priced) * 100;
        }
        self.field_cost_xa_left_open = None;
        self.field_cost_vblanks =
            super::field_frame_units::vblanks_spanned(priced, self.field_cost_clock());
        Some(priced)
    }

    /// Re-price the game frame in flight off its own draw, on the vsync after
    /// it opened, under
    /// [`WorldToggles::field_cost_own_draw`](super::WorldToggles::field_cost_own_draw).
    ///
    /// The pacer stores the frame's own time (`FUN_80016B6C`, the ring write
    /// at the frame's end), and that time is the work of a frame whose draw
    /// walk `FUN_8001ADA4` runs after its actor ticks: what the frame's
    /// scripts stage, it draws. The engine prices a frame as it opens, before
    /// its scripts, so a change a script makes was priced a frame late.
    /// `garmel`'s Zeto's-defeat record arms the op-`0x4B` lanes on Noa's
    /// placement (`2637` morph vertices) on the frame retail's work steps
    /// from `317` to `435` hblanks and the frame runs `6` vsyncs to the `5`
    /// before it; priced off the frame before, the port ran that frame at `5`
    /// and every later frame of the line one vsync behind retail's.
    ///
    /// The frame's length and its ring sample both take the new price: the
    /// wait still to run ([`FrameClock::pass_wait`]) and the step the next
    /// frame resolves ([`FrameStepTelemetry::revise_last`]).
    ///
    /// [`FrameClock::pass_wait`]: legaia_engine_vm::frame_clock::FrameClock::pass_wait
    /// [`FrameStepTelemetry::revise_last`]: legaia_engine_vm::actor_tick::FrameStepTelemetry::revise_last
    ///
    /// REF: FUN_80016B6C, FUN_8001ADA4
    pub(in crate::world) fn reprice_field_frame_in_flight(&mut self) {
        // A frame that opened with no camera may be the first the model
        // prices, so no earlier price is asked for.
        if !std::mem::take(&mut self.field_cost_reprice_due)
            || !self.toggles.field_frame_cost
            || !self.field_frame_priced_mode()
        {
            return;
        }
        // The frame draws through the camera its own tick moved, which the
        // camera published after the world tick it opened on.
        let routed = match self
            .npcs
            .frame_view
            .filter(|_| self.toggles.field_cost_frame_view)
        {
            Some((view, globals)) => Some((
                std::mem::replace(&mut self.npcs.cull_view, view),
                std::mem::replace(&mut self.npcs.cull_camera, globals),
            )),
            None => None,
        };
        let priced = self.field_frame_price_now(true);
        let mut last = std::mem::take(&mut self.npcs.priced_positions);
        last.clone_from(&self.npcs.positions);
        self.npcs.priced_positions = last;
        if let Some((view, globals)) = routed {
            self.npcs.cull_view = view;
            self.npcs.cull_camera = globals;
        }
        let Some(cost) = priced else {
            return;
        };
        self.field_cost_priced = true;
        self.field_cost_event_cycles = 0;
        let wait = u8::from(self.field_cost_vsync_wait);
        if self.clock.frame_cost == Some(cost) && wait == 0 {
            return;
        }
        self.clock.frame_cost = Some(cost);
        let step = self.clock.frame_step;
        self.clock.pass_wait = Some(
            legaia_engine_vm::frame_clock::frame_wall_vsyncs(step, self.field_frame_end(cost))
                + wait,
        );
        let floor = self.clock.frame_step_floor;
        self.clock.next_frame_step = Some(
            self.clock
                .frame_step_telemetry
                .revise_last(cost, true, floor)
                .vsyncs_per_tick(),
        );
    }

    /// The host's sequencer keyed `note_ons` notes in the vblank that opens
    /// the vsync about to tick (`legaia_engine_audio`'s
    /// `Sequencer::vsync_note_ons`, stepped in lockstep with the world).
    /// Hosts call it once a vsync, before [`Self::tick`]; the field model
    /// charges it to the frame whose time spans that vblank
    /// ([`Self::charge_score_vblank`]), and the battle model can read the
    /// same count ([`Self::score_vsync_note_ons`]).
    ///
    /// REF: FUN_80062F98, FUN_80066308
    pub fn note_score_vsync(&mut self, note_ons: u32) {
        self.score_vsync_pending = note_ons.min(u32::from(u8::MAX)) as u8;
    }

    /// How many voices the score's records own, which a running volume fade
    /// walks every step ([`super::field_frame_units::score_fade_step_cycles`]).
    pub fn note_score_voices(&mut self, voices: u32) {
        self.score_voices = voices.min(u32::from(u8::MAX)) as u8;
    }

    /// The host's sequencer's events besides its note-ons in the vblank that
    /// opens the vsync about to tick: channel volume / pan changes, pitch
    /// bends, note-offs, program changes, other controls and the extra tones
    /// of layered notes (`Sequencer::vsync_mixes` and the rest). Hosts call
    /// it beside [`Self::note_score_vsync`]; the field model charges the
    /// calc's cycles for them with its note-ons ([`Self::charge_score_vblank`],
    /// [`super::field_frame_units::score_event_cycles_on`]) under
    /// [`WorldToggles::field_cost_score_events`](super::WorldToggles::field_cost_score_events).
    ///
    /// REF: FUN_80062F98, FUN_80063CEC, FUN_8006861C, FUN_80067C1C, FUN_80067480
    pub fn note_score_vsync_events(&mut self, events: super::field_frame_units::ScoreEvents) {
        self.score_vsync_layers_pending = if self.toggles.field_cost_score_flush_voices {
            events.extra_layers.min(u32::from(u8::MAX)) as u8
        } else {
            0
        };
        self.score_vsync_events_pending = if self.toggles.field_cost_score_events {
            super::field_frame_units::score_event_cycles_on(events, self.field_cost_clock())
        } else {
            0
        };
    }

    /// The score calc's cycles over a quiet vblank for the vblank that opens
    /// the vsync about to tick and the ones behind it
    /// ([`super::field_frame_units::score_vblank_cycles`]). A host whose
    /// sequencer runs ahead of the world hands them over once a vsync beside
    /// [`Self::note_score_vsync`] (`ScoreShadow::blank_cycles`); the battle
    /// frame's grounded table reads them for the blanks a pass's time spans
    /// ([`Self::score_blank_cycles_at`]), which lie ahead of the pass that
    /// is priced as it opens.
    ///
    /// REF: FUN_80062F98
    pub fn note_score_blank_cycles(&mut self, cycles: super::ScoreBlanks) {
        self.score_blanks_pending = Some(cycles);
    }

    /// The score calc's cycles over a quiet vblank for the vblank that opens
    /// world tick `tick` (`World::score_tick`), where a
    /// host handed it over.
    pub(in crate::world) fn score_blank_cycles_at(&self, tick: u64) -> Option<u32> {
        let at = |base: u64, c: &super::ScoreBlanks| {
            tick.checked_sub(base)
                .and_then(|i| c.get(usize::try_from(i).ok()?).copied())
        };
        self.score_blanks_pending
            .as_ref()
            .and_then(|c| at(self.score_tick + 1, c))
            .or_else(|| {
                self.score_blanks
                    .as_ref()
                    .and_then(|(base, c)| at(*base, c))
            })
    }

    /// The note-ons of the vblank that opened the vsync in progress, as
    /// [`Self::note_score_vsync`] handed them over before the tick (`0` when
    /// the host handed none). A frame model prices them with
    /// [`super::field_frame_units::score_note_ons_x100`]; the battle model's
    /// frame clock can read the same count, since both modes' frames run on
    /// the one vblank handler.
    pub fn score_vsync_note_ons(&self) -> u8 {
        self.score_vsync_note_ons
    }

    /// Charge the game frame in flight the score's note-ons of the vblank
    /// this vsync opens on, when the frame's time spans it, under
    /// [`WorldToggles::field_cost_score_notes`](super::WorldToggles::field_cost_score_notes).
    ///
    /// A frame's work starts on the vblank its pacer's wait returns on, so
    /// the `k`-th vblank after lands inside its time when the time reaches
    /// `263 k` hblanks. That vblank's handler runs the score calc
    /// `FUN_80062F98`, and every note the calc keys costs the frame
    /// [`SCORE_NOTE_ON_CYCLES`](super::field_frame_units::SCORE_NOTE_ON_CYCLES)
    /// more. `korout_field_door_hop`'s frame over a ten-note vsync measures
    /// `535` hblanks against `489` around it, and the ring holds step `3`
    /// for sixteen frames after.
    ///
    /// The frame's length and its ring sample both take the new price, as
    /// [`Self::reprice_field_frame_in_flight`]'s do.
    ///
    /// REF: FUN_80062F98, FUN_80066308, FUN_80016B6C
    pub(in crate::world) fn charge_score_vblank(&mut self) {
        let extra = self.score_vblank_extra_x100();
        if extra == 0
            || !self.field_cost_priced
            || !self.toggles.field_frame_cost
            || !self.toggles.derived_frame_cost
            || !self.toggles.field_cost_score_notes
            || !self.field_frame_priced_mode()
            || self.field_frame_gpu_bound()
        {
            return;
        }
        let (Some(cost), k) = (self.clock.frame_cost, self.clock.actor_vsync_accum) else {
            return;
        };
        let spans = if self.score_vblanks_settle() {
            self.field_cost_vblanks
                .max(super::field_frame_units::vblanks_spanned(
                    cost,
                    self.field_cost_clock(),
                ))
                >= u16::from(k)
        } else {
            i64::from(cost) >= 263 * i64::from(k)
        };
        if k == 0 || !spans {
            return;
        }
        self.revise_frame_in_flight(self.field_cost_x100(cost) + extra);
        self.settle_frame_vblanks();
    }

    /// What the vblank opening the vsync in progress adds to the score calc
    /// `FUN_80062F98` over a quiet one, in hblanks x 100: the notes it keys,
    /// the voices it flushes for the vblank before (a voice a keyed tone, a
    /// layered note's second among them), its other events and a running
    /// volume fade.
    fn score_vblank_extra_x100(&self) -> i64 {
        use super::field_frame_units as units;
        let flushed = self
            .score_prev_vsync_note_ons
            .saturating_add(self.score_prev_vsync_layers);
        let fade = self.toggles.field_cost_score_fade && self.audio.bgm_fade_vsyncs > 0;
        units::score_vblank_x100_on(
            u32::from(self.score_vsync_note_ons),
            u32::from(flushed),
            self.field_cost_clock(),
        ) + i64::from(self.score_vsync_event_cycles) * 10_000 / units::CYCLES_PER_HBLANK_X100
            + if fade { self.score_fade_x100() } else { 0 }
    }

    /// A running fade's share of the vblank opening the vsync in progress: by
    /// the voices it walks and whether this tick steps the volume under
    /// [`WorldToggles::field_cost_counted_paths`](super::WorldToggles::field_cost_counted_paths),
    /// else the one measured fade's.
    fn score_fade_x100(&self) -> i64 {
        use super::field_frame_units as units;
        if !self.toggles.field_cost_counted_paths {
            return units::SCORE_FADE_X100;
        }
        let (period, over) = self.audio.bgm_fade_period;
        let left = self.audio.bgm_fade_vsyncs + over;
        let cycles = if left.is_multiple_of(period.max(1)) {
            units::score_fade_step_cycles(u32::from(self.score_voices))
        } else {
            units::SCORE_FADE_IDLE_CYCLES
        };
        cycles * 10_000 / units::CYCLES_PER_HBLANK_X100
    }

    /// Whether a frame's vblanks are counted again once the score has moved
    /// its start or its end ([`Self::settle_frame_vblanks`]): only where its
    /// length counts from the `VSync` return and its opening vblank's calc
    /// holds it.
    fn score_vblanks_settle(&self) -> bool {
        self.toggles.field_cost_wall_from_return
            && self.toggles.field_cost_vsync_return
            && self.toggles.field_cost_irq_count
            && self.toggles.field_cost_score_notes
            && self.toggles.field_cost_score_opening
            && self.toggles.derived_frame_cost
            && self.toggles.field_frame_cost
    }

    /// Give the frame in flight the vblanks the score pushes it over.
    ///
    /// The model counts a frame's vblanks from its work alone, with the
    /// frame starting one quiet handler into its vsync. The handler of the
    /// vblank it opens on also runs that vblank's score calc, so a burst or a
    /// running fade starts the frame later in its vsync, and the calc of
    /// each vblank inside the frame lengthens it: either can carry the
    /// frame's end over one more vblank, whose interrupt its time then takes.
    /// `korb3` `P2[2]` releases its score over vsyncs `667..770` and costs
    /// `494..500` hblanks before the fade and `527..535` with it, where one
    /// vblank's fade is `7.9`: the opening handler's `18.9` hblanks and the
    /// frame's `486` of work, `13.8` of interrupts and `7.9` of fade reach
    /// past the vblank at `526`, which adds `8.9` and a second `7.9`.
    ///
    /// REF: FUN_80062F98, FUN_8005FB84, FUN_800173BC
    pub(in crate::world) fn settle_frame_vblanks(&mut self) {
        if !self.score_vblanks_settle()
            || !self.field_cost_priced
            || self.field_cost_xa_loaded
            || !self.field_frame_priced_mode()
            || self.field_frame_gpu_bound()
        {
            return;
        }
        let Some(cost) = self.clock.frame_cost else {
            return;
        };
        let x100 = self.field_cost_x100(cost);
        let (settled, n) = super::field_frame_units::settle_vblanks(
            x100,
            self.field_cost_vblanks,
            self.field_cost_open_delay_x100,
            self.field_cost_clock(),
        );
        self.field_cost_vblanks = n;
        if settled != x100 {
            self.revise_frame_in_flight(settled);
        }
    }

    /// The frame in flight's opening hold in hblanks x 100
    /// ([`Self::delay_frame_for_opening_score`]) and the vblanks its time
    /// spans, for the walk film's cost rows.
    pub fn field_frame_hold(&self) -> (i64, u16) {
        (self.field_cost_open_delay_x100, self.field_cost_vblanks)
    }

    /// Whether the frame in flight lasts as long as the GPU's wait: work that
    /// lands in it runs inside that wait.
    fn field_frame_gpu_bound(&self) -> bool {
        self.field_table_wait > 0 && self.clock.frame_cost == Some(i32::from(self.field_table_wait))
    }

    /// Set the frame in flight's time to `cost`: its length and its ring
    /// sample both take it.
    /// `x100`, in hblanks x 100.
    fn revise_frame_in_flight(&mut self, x100: i64) {
        let x100 = x100.clamp(0, 0x7FFF * 100);
        self.field_cost_exact_x100 = x100;
        let cost = (x100 / 100) as i32;
        self.clock.frame_cost = Some(cost);
        let step = self.clock.frame_step;
        let wait = u8::from(self.field_cost_vsync_wait);
        self.clock.pass_wait = Some(
            legaia_engine_vm::frame_clock::frame_wall_vsyncs(step, self.field_frame_end(cost))
                + wait,
        );
        let floor = self.clock.frame_step_floor;
        self.clock.next_frame_step = Some(
            self.clock
                .frame_step_telemetry
                .revise_last(cost, true, floor)
                .vsyncs_per_tick(),
        );
    }

    /// What a frame's length counts past its price, in hblanks, under
    /// [`WorldToggles::field_cost_wall_from_return`](super::WorldToggles::field_cost_wall_from_return):
    /// the pacer's `VSync(step)` returns once the vblank's handler has run,
    /// so the frame's work starts
    /// [`VSYNC_RETURN_OFFSET_X100`](super::field_frame_units::VSYNC_RETURN_OFFSET_X100)
    /// into its first vsync and reaches the vblank that ends its step that
    /// much sooner than its time says. A frame priced `514..525` at step `2`
    /// is past that vblank and runs three vsyncs, the band retail's ring
    /// never reads (`514`, then nothing before `526`).
    ///
    /// REF: FUN_8005FB84, FUN_800173BC
    fn field_wall_return_offset_x100(&self) -> i64 {
        if !self.toggles.field_cost_wall_from_return || !self.toggles.field_cost_vsync_return {
            return 0;
        }
        // A frame a CD-XA read loads already carries the handler of every
        // vblank it reaches from the return (`field_xa_loaded_frame_cost`),
        // so its price alone tells which vblank it ends behind (`garmel`'s
        // pre-Zeto line opens on frames; ring pushes at
        // `385`, `390`, `395`, `400`, `406`).
        if self.field_cost_xa_loaded {
            return 0;
        }
        self.field_cost_clock().vsync_return_offset_x100()
    }

    /// The CPU this session's field frames are priced on: a console's on a
    /// console's or Mednafen's timing
    /// ([`WorldToggles::field_console_frame_cost`](super::WorldToggles::field_console_frame_cost)),
    /// else one of PCSX-Redux's two cores.
    pub(in crate::world) fn field_cost_clock(&self) -> super::field_frame_units::CostClock {
        use super::field_frame_units::CostClock;
        if self.toggles.field_console_clock() {
            CostClock::Console
        } else if self.toggles.field_cost_recompiler_core {
            CostClock::Recompiler
        } else {
            CostClock::Interpreter
        }
    }

    /// The frame in flight's price in hblanks x 100. The ring samples whole
    /// hblanks; the frame's own time runs on, so the vblank it ends before
    /// or after is read off the unrounded price while `cost` is its whole
    /// part.
    pub(in crate::world) fn field_cost_x100(&self, cost: i32) -> i64 {
        if self.field_cost_exact_x100 / 100 == i64::from(cost) {
            self.field_cost_exact_x100
        } else {
            i64::from(cost) * 100
        }
    }

    /// Where the frame in flight ends, in hblanks from the vblank it opened
    /// on: its price, its start's hold, the `VSync` return and what the pacer
    /// runs behind its cost read ([`Self::field_pacer_tail_x100`]).
    fn field_frame_end(&self, cost: i32) -> i32 {
        let end = self.field_cost_x100(cost)
            + self.field_cost_open_delay_x100
            + self.field_wall_return_offset_x100()
            + self.field_pacer_tail_x100();
        (end / 100) as i32
    }

    /// The pacer's time behind its cost read
    /// ([`super::field_frame_units::PACER_TAIL_CYCLES`]), stretched by a
    /// clip's polls as the rest of the frame is. `0` where a frame's length
    /// does not count from the `VSync` return.
    fn field_pacer_tail_x100(&self) -> i64 {
        if !self.toggles.field_cost_wall_from_return || !self.toggles.field_cost_vsync_return {
            return 0;
        }
        let tail = super::field_frame_units::pacer_tail_x100(self.field_cost_clock());
        if self.field_cost_xa_loaded && !self.toggles.field_console_clock() {
            let share = legaia_engine_battle_loop::grounded_cost::clip_poll_share_milli(
                self.toggles.field_cost_recompiler_core,
            );
            return tail * 1000 / (1000 - share as i64);
        }
        tail
    }

    /// Hold the game frame just opened for the score's note-ons of the
    /// vblank it opened on, under
    /// [`WorldToggles::field_cost_score_opening`](super::WorldToggles::field_cost_score_opening).
    ///
    /// The pacer's `VSync(step)` returns once that vblank's handler has run
    /// (`0x8005FB84`, the counters stored on the return at
    /// `0x8005FC9C..0x8005FCB0`), so the handler's score calc
    /// `FUN_80062F98` and each note trigger `FUN_80066308` it calls come
    /// before the frame's work starts: they push the frame's end later and
    /// stay out of its ring sample, which `VSync(1)` in `FUN_800173BC`
    /// measures from that return. `ropeway` `P2[31]`'s frame opened on a
    /// twelve-note vblank (vsync `2184`) measures `505` hblanks at step `2`
    /// and runs `3` vsyncs; over the cutscene films no frame opened on an
    /// eight-note vblank under a `494`-hblank sample crosses its step, so
    /// the hold lies between `1.75` and `4.0` hblanks a note
    /// ([`super::field_frame_units::SCORE_OPENING_NOTE_X100`]).
    ///
    /// REF: FUN_80062F98, FUN_80066308, FUN_8005FB84, FUN_800173BC
    pub(in crate::world) fn delay_frame_for_opening_score(&mut self) {
        self.field_cost_open_delay_x100 = 0;
        let n = self.score_vsync_note_ons;
        let from_return =
            self.toggles.field_cost_wall_from_return && self.toggles.field_cost_vsync_return;
        // Counted from the return, the hold is the handler's whole calc:
        // the vblank's flush, its other events and a running fade come
        // before the return as its key-ons do.
        let extra = if from_return {
            self.score_vblank_extra_x100()
        } else {
            i64::from(n) * super::field_frame_units::SCORE_OPENING_NOTE_X100
        };
        if extra == 0
            || !self.field_cost_priced
            || !self.toggles.field_frame_cost
            || !self.toggles.derived_frame_cost
            || !self.toggles.field_cost_score_notes
            || !self.toggles.field_cost_score_opening
            || !self.field_frame_priced_mode()
        {
            return;
        }
        let Some(cost) = self.clock.frame_cost else {
            return;
        };
        // The fitted figure stood in for the return's offset too; with the
        // length counted from the return the hold is the calc's own price.
        self.field_cost_open_delay_x100 = extra;
        let step = self.clock.frame_step;
        let wall =
            legaia_engine_vm::frame_clock::frame_wall_vsyncs(step, self.field_frame_end(cost))
                + u8::from(self.field_cost_vsync_wait);
        self.clock.pass_wait = Some(self.clock.pass_wait.unwrap_or(step).max(wall));
    }

    /// Stretch the game frame in flight when its own scripts started a
    /// CD-XA one-shot after the frame was priced. Retail's one-shot
    /// `FUN_8003D53C` issues its seek and read commands inside the frame and
    /// the clip's polls load the rest of it, so the starting frame already
    /// runs as long as the loaded frames after it: a PCSX-Redux trace of
    /// `garmel_zeto_defeat_pre_line` (`autorun_field_cd_trace.lua`) reads
    /// the one-shot at vsync `166`, that frame's CPU time `1109` hblanks
    /// against `347..361` for the frames before it and `1122..1167` after,
    /// and its length `5` vsyncs at step `2`. The port priced the frame
    /// before its scripts ran, so it stayed `2` vsyncs long and every
    /// loaded frame after it fell two vsyncs ahead of retail's grid.
    ///
    /// REF: FUN_8003D53C, FUN_8003D764, FUN_80016B6C
    pub(in crate::world) fn stretch_frame_for_xa_start(&mut self) {
        if !self.field_cost_priced
            || self.field_cost_xa_loaded
            || !self.toggles.field_frame_span_law
            || !self.field_xa_reading()
        {
            return;
        }
        self.field_cost_xa_loaded = true;
        let loaded = self.field_xa_polled_cost(self.field_cost_work);
        let step = self.clock.frame_step;
        let tail = (self.field_pacer_tail_x100() / 100) as i32;
        let wall = legaia_engine_vm::frame_clock::frame_wall_vsyncs(step, loaded + tail);
        self.clock.pass_wait = Some(self.clock.pass_wait.unwrap_or(step).max(wall));
        // The pacer reads the frame's own time into its ring at the frame's
        // end, so the step after it is the loaded frame's.
        let floor = self.clock.frame_step_floor;
        self.clock.next_frame_step = Some(
            self.clock
                .frame_step_telemetry
                .revise_last(loaded, true, floor)
                .vsyncs_per_tick(),
        );
    }

    /// A field frame's cost while a CD-XA one-shot reads, under
    /// [`WorldToggles::field_frame_span_law`](super::WorldToggles::field_frame_span_law):
    /// the clip's stop watch `FUN_8003D764` polls the drive from the CD
    /// interrupt for the whole read, so the frame's work runs in what the
    /// polls leave of the CPU. PCSX-Redux's polls take about seven tenths
    /// ([`field_xa_loaded_frame_cost`]), a console's
    /// `.065` (`console_poll_cost`), Mednafen's `.22` (`mednafen_poll_cost`:
    /// `garmel_zeto_threshold`'s frames step from `377` hblanks to `492` as the
    /// clip starts to read). `garmel` `P2[12]`'s voice line on
    /// PCSX-Redux: frames of `6` to `7` vsyncs at step `4` over a work of
    /// about `440` hblanks, from the clip's start to the drive word's clear.
    ///
    /// REF: FUN_8003D53C, FUN_8003D764
    pub(in crate::world) fn field_xa_polled_cost(&self, cost: i32) -> i32 {
        if !self.toggles.field_frame_span_law
            || !(self.field_xa_reading() || self.field_cost_xa_left_open.is_some())
        {
            return cost;
        }
        // The one-shot's own seek runs first, and its polls start once it
        // completes: the work before that runs unloaded.
        let seek = self.audio.field_xa_seek_left;
        if seek > 0 {
            let seek = i32::try_from(seek).unwrap_or(i32::MAX);
            if cost <= seek {
                return cost;
            }
            return seek.saturating_add(self.field_xa_loaded_cost(cost - seek));
        }
        // A clip its own frame's record started: the frame's work up to the
        // record ran before the first poll.
        let lead = if self.field_cost_open_xa_left == 0 {
            self.field_work_before_records().min(cost)
        } else {
            0
        };
        lead + self.field_xa_loaded_cost(cost - lead)
    }

    /// The frame in flight's work ahead of its script records, in hblanks
    /// ([`super::field_frame_units::cycles_before_records`]); `0` where the
    /// frame is not priced path by path.
    fn field_work_before_records(&self) -> i32 {
        use super::field_frame_units as units;
        let Some(f) = self
            .field_cost_last_priced
            .as_ref()
            .filter(|f| f.counted_paths)
        else {
            return 0;
        };
        let standing = units::standing_system_tick_cycles(
            self.fog.gate,
            self.cutscene.element_frame.emitter_cycles,
        );
        let cycles = units::cycles_before_records(f, standing);
        (cycles * 100 / units::CYCLES_PER_HBLANK_X100) as i32
    }

    /// [`Self::field_xa_polled_cost`] on a frame the polls load from its
    /// opening.
    fn field_xa_loaded_cost(&self, cost: i32) -> i32 {
        use legaia_engine_battle_loop::frame_clock::CdTiming;
        let work = cost.clamp(0, i32::from(u16::MAX)) as u16;
        let loaded = match self.toggles.field_cd_timing {
            CdTiming::PcsxRedux => {
                field_xa_loaded_frame_cost(work, self.toggles.field_cost_recompiler_core)
            }
            CdTiming::Console => {
                legaia_engine_cast::cast_module_frame_step::console_poll_cost(work)
            }
            CdTiming::Mednafen => {
                legaia_engine_cast::cast_module_frame_step::mednafen_poll_cost(work)
            }
        };
        // A read that ends inside the frame loads only its first vsyncs: the
        // stop watch pauses the drive once the head passes the end sector,
        // and the frame's work past that runs at full speed. Record 14's
        // line (Zeto's defeat) clears the drive word `3.4` vsyncs into the
        // frame that opens `378` vsyncs after its one-shot, and that frame
        // runs `5` vsyncs where a frame loaded throughout runs `6`.
        let left = u32::from(
            self.field_cost_xa_left_open
                .unwrap_or(self.audio.field_xa_busy_frames),
        );
        i32::from(legaia_engine_battle_loop::frame_clock::xa_poll_tail_cost(
            left, work, loaded,
        ))
    }

    /// Whether the draw walk's near reject drops field NPC model `slot`
    /// (spawned at `spawn`) this frame: its live anchor
    /// ([`Self::field_npc_live_anchor`]) at a view depth under `0xA1` through
    /// the camera the cull view publishes. A placement model is a posed
    /// actor (draw kind `1`), whose arm skips the whole actor there
    /// (`0x8001AE94..0x8001AEB4`) unless its `+0x52 & 0x20` exempts it; no
    /// placement model on the disc's captured states carries that bit. The
    /// frame-cost model drops the same models (`npc_models`). `false` with
    /// no published camera or while the model is not drawn.
    ///
    /// REF: FUN_8001ADA4
    /// `Some(())` when placement `slot` is a static model (draw kind `5`, no
    /// move id) at render scale `0`. The animated renderer
    /// refuses a zero `+0x72` (`0x8001B9A0`), but the draw walk's case `5`
    /// does not: it takes the box test and dispatches every primitive at
    /// scale `0` (`0x8001B1A8..0x8001B1E0`). `koin1`'s ten model-162
    /// placements cost `3172..3879` cycles each that way on retail's walk.
    fn field_npc_scale0_static(&self, slot: u8) -> Option<()> {
        (self.field_npc_static_arm(slot)
            && self.field_npc_render_scale(usize::from(slot)) == Some(0))
        .then_some(())
    }

    /// Whether the draw walk takes placement `slot` through its static arm
    /// (draw kind `5`) and not the animated renderer.
    pub(crate) fn field_npc_static_arm(&self, slot: u8) -> bool {
        self.field_vm
            .channels
            .iter()
            .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
            // The kind is the one op `0x22` leaves (`5` for move id `0`, else
            // `1`); every seated actor starts on `5`, and one that holds a
            // move id is on `1` by the time it draws (`koin1`'s scale-`0`
            // model-157 placements, `+0x5C = 48`, stand on kind `1`).
            .is_some_and(|c| c.ctx.move_substate == 5 && c.ctx.move_id == 0)
    }

    pub fn field_npc_near_rejected(&self, slot: u8, spawn: (i16, i16)) -> bool {
        let (Some(cam), Some([x, y, z])) = (
            self.draw_walk_camera(),
            self.field_npc_live_anchor(slot, spawn),
        ) else {
            return false;
        };
        let depth = placed_cull_gte(&cam)
            .rtps([x as i16, y as i16, z as i16])
            .mac[2];
        walker_near_rejected(depth, true, false)
    }

    /// The camera globals this frame's actor draw walk reads: the published
    /// field view, or the survey pose the world map display stores over it
    /// (`0x801CE8EC..0x801CE928`). Measured by the walk camera behind the
    /// display, Zora's Floating Castle over `map03` (`y = -900`) stood inside the near reject
    /// and the survey lost it.
    ///
    /// REF: FUN_801CE850, FUN_8001ADA4
    pub(super) fn draw_walk_camera(
        &self,
    ) -> Option<legaia_engine_camera::retail_cam::RetailCamGlobals> {
        use legaia_engine_field::map_display::{CAMERA_H, CAMERA_ROT, CAMERA_TR};
        let mut cam = self.npcs.cull_camera?;
        if let Some(d) = &self.world_map.map_display
            && d.camera_staged
        {
            let g = &mut cam.0;
            g[..3].copy_from_slice(&CAMERA_ROT.map(i32::from));
            g[3..6].copy_from_slice(&CAMERA_TR);
            (g[6], g[7], g[8], g[9]) = (d.cam_x, 0, d.cam_z, CAMERA_H);
        }
        Some(cam)
    }

    /// Whether a raised actor's anchor `at` (world units) stands inside the
    /// slab of the object-effect row its `+0x42 = kind` names, at render
    /// scale `scale` (`+0x72`, `1.0 = 0x1000`, `0` read as `1.0`).
    ///
    /// The renderer behind the clip arm keeps a vertex whose effect-space `Y`
    /// lies inside the row's bounds and drops one past them
    /// (`FUN_80027F00`, `0x80027F60..0x80028098`); a primitive left with no
    /// corner links nothing, and one inside is projected and linked
    /// (`0x80027C6C..0x80027EFC`). A model's corners sit close about its
    /// anchor along the row's axis, so the anchor decides the model: on
    /// `rugi` `P2[72]` each of the three flyers links nothing while its
    /// anchor is outside the slab and most of its primitives from the frame
    /// its anchor crosses in. A row the port does not track keeps.
    // REF: FUN_8001C204, FUN_80027F00
    pub fn effect_clip_keeps_anchor(&self, kind: u16, scale: u16, at: [f32; 3]) -> bool {
        let Some(clip) = self
            .object_effect
            .clip_for(kind, &self.sin_lut, &self.cos_lut)
        else {
            return true;
        };
        let s = match scale {
            0 => 1.0,
            s => f32::from(s) / 4096.0,
        };
        let y = s * (0..3).map(|i| clip.n[i] * at[i]).sum::<f32>();
        y >= clip.lo && y <= clip.hi
    }

    /// The model's price of a frame that draws `f`: the fitted weights, or
    /// the derived per-unit table under
    /// [`WorldToggles::derived_frame_cost`](super::WorldToggles::derived_frame_cost).
    pub fn field_price(&self, f: &FieldFrameFeatures) -> i32 {
        (self.field_price_x100(f) / 100) as i32
    }

    /// [`Self::field_price`] in hblanks x 100, unrounded.
    fn field_price_x100(&self, f: &FieldFrameFeatures) -> i64 {
        if self.toggles.derived_frame_cost {
            super::field_frame_units::derived_field_frame_cost_x100(f)
        } else {
            i64::from(field_frame_cost(f)) * 100
        }
    }

    /// Whether the field model prices this mode's frames: a field or a
    /// cutscene, and a kingdom overworld under
    /// [`WorldToggles::world_map_frame_cost`](super::WorldToggles::world_map_frame_cost).
    pub fn field_frame_priced_mode(&self) -> bool {
        match self.mode {
            legaia_engine_mode::mode::SceneMode::Field
            | legaia_engine_mode::mode::SceneMode::Cutscene => true,
            // A kingdom overworld's frames, once its table is installed.
            legaia_engine_mode::mode::SceneMode::WorldMap => {
                self.toggles.world_map_frame_cost
                    && self.field_cost_table.as_ref().is_some_and(|t| t.overworld)
            }
            _ => false,
        }
    }

    /// Drop the model's price once the world has left the modes it prices
    /// (a minigame screen, a battle): every vsync, ahead of the cadence test,
    /// so no other mode's wait runs on a field price. The ring goes with it,
    /// as `FUN_80016230` zeroes it on the mode change, so a field the world
    /// comes back to measures its step afresh.
    pub(in crate::world) fn release_field_frame_cost(&mut self) {
        if self.field_cost_priced && !self.field_frame_priced_mode() {
            self.field_cost_priced = false;
            // Nor does a panel the field built outlive the mode it left (a
            // battle, a minigame screen): the field it comes back to rearms
            // the readout's countdown.
            self.field_cost_hud_drawn = false;
            self.clock.clear_frame_cost();
            self.clock.frame_step_telemetry =
                legaia_engine_vm::actor_tick::FrameStepTelemetry::new();
        }
    }

    /// Anchor the model on a capture's measured frame time: from here on a
    /// field frame costs what the model prices it at plus what the capture's
    /// newest frame cost over the model's price of the frame it stands on
    /// now. A harness seat for a walk film standing on a retail state, whose
    /// ring says what that scene costs where the model is off; the model then
    /// carries only the change. A scene entry drops it. `None` without a
    /// published view.
    pub fn anchor_field_frame_cost(&mut self, measured: i32) -> Option<i32> {
        // The level is the frame's standing work, not a one-off its tick ran:
        // no re-centre, and only the strip rotations that run on every tick.
        // The anchor's ring sample is one of the ring's lowest, a frame no
        // scroller on a longer period fired on; one whose period is under
        // the frame step fires on every tick (`dolk`'s two waterfall strips).
        let step = u16::from(self.clock.frame_step.max(1));
        let every_tick = self
            .ambient
            .fx
            .iter()
            .filter(|p| {
                !p.finished
                    && p.state.move_substate != 4
                    && p.state.move_submode == legaia_engine_field::vram_scroll::RENDER_MODE_SCROLL
                    && legaia_engine_field::vram_scroll::period(&p.state) < step
            })
            .count() as u32;
        let f = FieldFrameFeatures {
            event_cycles: 0,
            scroll_fired_parts: every_tick,
            // Nor a pre-stage read the state stands in: its interrupts end
            // with it, and the level is a frame that took the fewest.
            data_read: None,
            ..self.field_frame_features()?
        };
        self.field_cost_offset = measured - self.field_price(&f);
        Some(self.field_cost_offset)
    }

    /// What the draw's morph substitution runs for `owner`'s mesh `mesh`
    /// while its `+0x10 & 0x1000` gate is up (`FUN_8001ADA4` `0x8001B424..`),
    /// whatever the lane weights: per TMD object, one `FUN_8001C604` call
    /// copying the object's vertices; per record of every armed lane's VDF
    /// entry, `FUN_8005B038` over its deltas. `[calls, copied vertices,
    /// morphed vertices]`.
    // REF: FUN_8001C604, FUN_8005B038
    /// Price placed object `p`'s primitives by their leaf outcome: the
    /// case-5 draw transforms the mesh at the actor's position and angles
    /// (`FUN_8001ADA4`, the matrix `FUN_80026988` composes as the decoration
    /// pass does) and hands it to the dispatcher `FUN_80043390` with the
    /// colour word `+0x74`, whose off-screen-test bit a cull radius raises.
    /// The bound actor's live turn and move are its own; a scaled one keeps
    /// the pooled figure.
    ///
    /// REF: FUN_8001ADA4, FUN_80026988, FUN_80043390
    fn price_placed_outcomes(
        &self,
        f: &mut FieldFrameFeatures,
        p: &CostPlaced,
        view: &PlacedOutcomeView<'_>,
        geom: &super::field_deco_outcomes::DecoGeom,
        scratch: &mut Vec<(i32, i32, i64)>,
        prices: &mut super::field_deco_outcomes::PriceMemo,
    ) {
        let word = view
            .live
            .and_then(|l| l.iter().find(|w| Some(w.0) == p.object));
        if self.toggles.field_cost_counted_paths && !p.posed {
            // The live words hold the scale; without them a scaled object is
            // only known to be off `1.0`.
            let scale = match (word, p.object) {
                (Some(w), _) => w.1,
                (None, Some(k)) if view.zero_scales.contains(&k) => 0,
                (None, Some(k)) if view.scales.contains(&k) => 0x800,
                _ => 0x1000,
            };
            let d = p
                .object
                .and_then(|k| view.moves.get(&k).copied())
                .unwrap_or([0; 3]);
            let c = |v: i16, d: i32| (i32::from(v) + d).clamp(-0x8000, 0x7FFF) as i16;
            let at = [c(p.x, d[0]), c(p.y, d[1]), c(p.z, d[2])];
            f.placed_static_draws += 1;
            f.placed_static_cycles += super::field_frame_units::placed_static_arm_cycles(
                actor_box_probe(view.gte, at, i16::from(p.radius)),
                scale,
                p.facing,
            );
            f.actor_extra_cycles += super::field_frame_units::static_mesh_extra_cycles(&p.mesh);
        }
        if view.live.is_none() && p.object.is_some_and(|k| view.scales.contains(&k)) {
            return;
        }
        let angles = p
            .object
            .and_then(|k| view.turns.get(&k).copied())
            .unwrap_or(p.angles);
        let d = p
            .object
            .and_then(|k| view.moves.get(&k).copied())
            .unwrap_or([0; 3]);
        let pos = [
            i32::from(p.x) + d[0],
            i32::from(p.y) + d[1],
            i32::from(p.z) + d[2],
        ];
        // The colour word the actor holds now, not the spawn's: a script's
        // op `4C 1A` rewrites its top byte, which picks the leaf bank, the
        // off-screen test and the far-corner sort (`0x800433C0..0x800433D8`).
        let mode = word.map_or(0, |w| w.2 >> 24);
        let scale = word.map_or(0x1000, |w| w.1);
        let t = super::field_deco_outcomes::DecoTransform::new(view.gte, pos, angles)
            .scaled(scale)
            .mode(mode)
            .bent(view.bend)
            .timed(f.console);
        let offtest = p.radius != 0 || mode & 0x40 != 0;
        let far = p.far || mode & 0x10 != 0;
        // A tint's blend `+0x78` picks the depth-cued set on its own.
        let tinted = p
            .object
            .and_then(|k| view.tints.get(&k))
            .is_some_and(|t| t.1 != 0);
        let cued = offtest || far || mode != 0 || tinted;
        if self.toggles.field_cost_counted_paths && cued {
            f.cued_objects += u32::from(p.mesh.objects);
        }
        // The walk stages the bound actor's morph lanes onto the vertices
        // before the leaves run (`FUN_8001C604`), so the winding and the
        // off-screen test see the morphed mesh.
        let morphed = p
            .bind
            .and_then(|r| self.live_morph_lanes(MorphOwner::Object(r)))
            .map(|l| geom.morphed(|o, n| self.morph_deltas_for(&l, o as u32, n)));
        let geom = morphed.as_ref().unwrap_or(geom);
        let exact_far = self.toggles.field_cost_exact_paths.then_some(far);
        let price = match self.placed_live_pose(p) {
            // The clip arm: each object at its bone of the clip's live frame
            // (`FUN_8001B964`), as a model's are.
            Some((posed, bones, samples, blend)) => {
                if self.toggles.field_cost_counted_paths {
                    f.placed_static_draws += 1;
                    if blend {
                        f.blended_objects += u32::from(p.mesh.objects);
                    }
                    f.placed_static_cycles += super::field_frame_units::placed_clip_arm_cycles(
                        &p.mesh, blend, &samples, &bones,
                    );
                }
                let lanes = p
                    .bind
                    .and_then(|r| self.live_morph_lanes(MorphOwner::Object(r)));
                posed.price(
                    cued,
                    offtest,
                    exact_far,
                    None,
                    &bones,
                    |o, n| {
                        lanes
                            .as_ref()
                            .map(|l| self.morph_deltas_for(l, o as u32, n))
                    },
                    &t,
                    &mut Vec::new(),
                    scratch,
                )
            }
            None if morphed.is_some() => super::field_deco_outcomes::price_decoration(
                geom, &t, cued, offtest, exact_far, scratch,
            ),
            None => prices.decoration(geom, &t, cued, offtest, exact_far, scratch),
        };
        f.placed_outcome_cycles_x10 += f.take_path(&price);
        // The bank the counts went in under (`FieldFrameFeatures::add_placed`).
        let bank = if p.radius != 0 {
            &mut f.placed_offtest_outcome_kinds
        } else {
            &mut f.placed_outcome_kinds
        };
        for (a, b) in bank.iter_mut().zip(price.kinds) {
            *a += b;
        }
    }

    /// A clip-posed placement's mesh, its bones at the clip's live cursor
    /// (the prop bank's, as [`Self::props`] hands the hosts) and the clip's
    /// blend gate. `None` for a static one, or one whose clip and mesh
    /// disagree on the part count, which draws unposed.
    ///
    /// REF: FUN_8001B964
    #[allow(clippy::type_complexity)]
    fn placed_live_pose(
        &self,
        p: &CostPlaced,
    ) -> Option<(
        &super::field_deco_outcomes::PosedGeom,
        Vec<([i16; 3], [i16; 3])>,
        Vec<u32>,
        bool,
    )> {
        use legaia_engine_scene::field_env::{PropPoseKey, posed_prop_offsets};
        if !p.posed {
            return None;
        }
        let table = self.field_cost_table.as_ref()?;
        let clips = table.prop_clips.as_deref()?;
        let posed = table.posed_geoms.get(p.posed_geom? as usize)?;
        let live = self.props.bank.props.get(&p.anchor).map(|s| &s.anim);
        let (anim, key) = live.map_or((p.anim, PropPoseKey::REST), |a| (a.anim_id, a.pose_key()));
        let bones = posed_prop_offsets(clips, anim, key, posed.object_verts.len())?;
        let record = usize::from(anim) - 1;
        let blend = clips.record(record).ok()?.blends();
        let samples = (0..bones.len())
            .filter_map(|b| clips.sample_cycles(record, key.cursor, key.hold_at_end, b))
            .collect();
        Some((posed, bones, samples, blend))
    }

    fn field_morph_work(&self, owner: MorphOwner, mesh: &MeshCost) -> [u32; 3] {
        use legaia_engine_vm::move_buffer::STATUS_FLAG_ENVELOPE_ACTIVE;
        let armed = self
            .npcs
            .morphs
            .get(&owner)
            .filter(|st| st.flags & STATUS_FLAG_ENVELOPE_ACTIVE != 0);
        let Some(st) = armed else {
            // The draw substitutes on `+0x10 & 0x1000` alone and copies the
            // rest pose before it reads the lane count (`0x8001C680`,
            // `0x8001C6CC`): `uru`'s `197`-vertex tomb object raises the bit
            // with no lane.
            let raised = self.toggles.field_cost_counted_paths
                && self.morph_channel(owner).is_some_and(|ci| {
                    self.field_vm.channels[ci].ctx.flags & STATUS_FLAG_ENVELOPE_ACTIVE != 0
                });
            if !raised {
                return [0; 3];
            }
            let calls =
                super::field_frame_units::morph_call_cycles(u32::from(mesh.objects), 0, 0, 0);
            return [calls, u32::from(mesh.verts), 0];
        };
        // The lanes and records walked in place: this runs every frame for
        // each gated actor, so it allocates nothing.
        let lanes =
            usize::from(st.keyframe_count).min(legaia_engine_vm::vdf_morph::ACTOR_MORPH_LANES);
        let word = |b: &[u8], o: usize| {
            b.get(o..o + 4)
                .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]) as usize)
        };
        let (mut verts, mut records, mut matched) = (0u32, 0u32, 0u32);
        for lane in 0..lanes {
            let Some(entry) = self.vdf_record_bytes(st.anim_block_u8(0x04 + lane)) else {
                continue;
            };
            let mut off = 4;
            for _ in 0..word(entry, 0).unwrap_or(0) {
                let (Some(group), Some(n)) = (word(entry, off), word(entry, off + 8)) else {
                    break;
                };
                records += 1;
                off += 12 + n * 8;
                if off > entry.len() {
                    break;
                }
                if group < usize::from(mesh.objects) {
                    verts += n as u32;
                    matched += 1;
                }
            }
        }
        let calls = super::field_frame_units::morph_call_cycles(
            u32::from(mesh.objects),
            lanes as u32,
            records,
            matched,
        );
        [calls, u32::from(mesh.verts), verts]
    }

    /// The model a script re-staged onto placement `slot`
    /// ([`Self::field_npc_live_model`]) as the frame-cost model walks it, or
    /// `None` while the slot draws its spawn mesh. The id resolves as both
    /// hosts resolve it for the draw: a scene-bank id through
    /// [`Self::field_scene_bank`], a player-bank one (`0xF0 + i`) through
    /// [`Self::field_head_pool`], a party head capped at its live objects
    /// (`FUN_8001E890`).
    ///
    /// REF: FUN_80024E08 (the re-stage writes `+0x64` and reloads the mesh)
    pub fn field_live_model_cost(&self, slot: u8) -> Option<std::sync::Arc<LiveModelCost>> {
        self.field_model_id_cost(*self.npcs.models.get(&slot)?)
    }

    /// The player's model where it is not head `0`'s: another lead's field
    /// form (`uru`'s Noa, `380` primitives to Vahn's `388`), or the pool
    /// model `CC F8 50` re-staged him on (`urudre1`'s child form, `257`).
    ///
    /// REF: FUN_80024E08, FUN_8001E890
    fn field_player_model_cost(&self) -> Option<std::sync::Arc<LiveModelCost>> {
        use super::PlayerRigSource;
        let id = match self.player_rig_source() {
            PlayerRigSource::PartySlot { slot: 0, .. } => return None,
            PlayerRigSource::PartySlot { slot, .. } => 0xF0 + i16::try_from(slot).ok()?,
            PlayerRigSource::SceneModel(id) => id,
        };
        self.field_model_id_cost(id)
    }

    /// The mesh live model id `id` names, as the frame-cost model walks it
    /// ([`Self::field_live_model_cost`]), cached per id.
    pub fn field_model_id_cost(&self, id: i16) -> Option<std::sync::Arc<LiveModelCost>> {
        if let Some(c) = self.field_cost_live_models.borrow().get(&id) {
            return c.clone();
        }
        let r = legaia_engine_scene::model_bank::resolve_model_id(id);
        let index = usize::from(r.index);
        let (g, live) = match r.bank {
            legaia_engine_scene::model_bank::ModelBank::Scene => (
                self.field_scene_bank.get(index).cloned().flatten(),
                usize::MAX,
            ),
            legaia_engine_scene::model_bank::ModelBank::Player => (
                self.field_head_pool.get(index).cloned().flatten(),
                if index
                    < legaia_actor_formats::character_pack::equipment_swap::ACTIVE_PARTY_SLOTS.len()
                {
                    legaia_actor_formats::character_pack::PARTY_LIVE_GROUPS
                } else {
                    usize::MAX
                },
            ),
        };
        let cost = g.map(|g| {
            std::sync::Arc::new(LiveModelCost {
                mesh: MeshCost::from_tmd(&g.tmd, &g.raw, live),
                through: MeshCost::prims_through(&g.tmd),
                posed: super::field_deco_outcomes::PosedGeom::from_tmd(&g.tmd, &g.raw, live),
            })
        });
        self.field_cost_live_models
            .borrow_mut()
            .insert(id, cost.clone());
        cost
    }

    /// What the field frame about to run draws, counted through the retail
    /// gates against the cull view the follow camera last published. `None`
    /// without a cost table or a published view.
    pub fn field_frame_features(&self) -> Option<FieldFrameFeatures> {
        let table = self.field_cost_table.as_ref()?;
        let view = self.npcs.cull_view.as_ref()?;
        // The player's model: the lead's field form or the one a script
        // re-staged him on ([`World::player_rig_source`]). The table holds
        // head `0`'s.
        let player_live = self.field_player_model_cost();
        let player_mesh = player_live.as_deref().map(|l| l.mesh).or(table.player);
        let player_geom = player_live.as_deref().map(|l| &l.posed).or_else(|| {
            table
                .player_posed
                .and_then(|pi| table.posed_geoms.get(pi as usize))
        });
        let cells: ViewCells = view_cells(view);
        let (hud_members, hud_digits) = self.field_cost_hud_panel();
        let mut morph_weights = [0u32; 3];
        for m in self
            .actors
            .iter()
            .filter(|a| a.active)
            .filter_map(|a| a.morph_weights.as_ref())
        {
            // Every shipped block is one record: `[count][group][first]
            // [delta_count]`, the deltas after.
            let deltas = m
                .block
                .get(12..16)
                .map_or(0, |w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]));
            morph_weights[0] += 1;
            morph_weights[1] += (m.rest_pose.len() / 8) as u32;
            morph_weights[2] += deltas.min(0xFFFF);
        }
        // The frame that opens a box draws none: its text op seats the pager's
        // page behind the pager's own visit to the list, so no row is out yet
        // (`attack_wall` at vsync `1185` and `uru_p2_34` at `1620` tick the
        // pager at its idle price). A closing box's fold has no rows either
        // and is no longer typing.
        let dialog_box = self.field_cost_dialog_box().filter(|b| b.0 > 0 || !b.2);
        let picker = self.field_cost_picker();
        let crawl = self
            .cutscene
            .narration
            .as_ref()
            .filter(|_| self.toggles.field_cost_crawl)
            .and_then(|n| n.pass_census());
        let mut f = FieldFrameFeatures {
            event_cycles: self.field_cost_event_cycles,
            counted_paths: self.toggles.field_cost_counted_paths,
            record_contexts: if self.toggles.field_cost_counted_paths {
                u32::from(self.cutscene.timeline.is_some())
                    + self.field_vm.helper_contexts.len() as u32
            } else {
                0
            },
            hud_members,
            hud_digits,
            box_drawn: u32::from(dialog_box.is_some()),
            box_rows: dialog_box.map_or(0, |b| b.0),
            box_glyphs: dialog_box.map_or(0, |b| b.1),
            box_typing: dialog_box.is_some_and(|b| b.2),
            box_mark: dialog_box.is_some_and(|b| b.3),
            box_unframed: dialog_box.is_some() && self.dialog.box_register.frame_skin().is_none(),
            box_fold_ramp: dialog_box
                .filter(|b| b.0 == 0 && self.field_cost_live_panel().is_none())
                .and_then(|_| self.dialog.pager_rest.box_ramp())
                .map_or(0, |r| r as u32),
            pager_resting: self.toggles.field_cost_box
                && dialog_box.is_none()
                && self.dialog.pager_rest.resting(),
            box_hidden_glyphs: dialog_box.map_or(0, |b| b.4),
            box_spaces: dialog_box.map_or(0, |b| b.5),
            box_walked: self.toggles.field_cost_counted_paths.then(|| {
                self.field_cost_live_panel()
                    .and_then(|p| p.window())
                    .map_or(0, |w| w.walked)
            }),
            picker_rows: picker.0,
            picker_glyphs: picker.1,
            crawl_live: crawl.is_some(),
            crawl_lines: crawl.map_or(0, |c| c.lines),
            crawl_line_bytes: crawl.map_or(0, |c| c.line_bytes),
            crawl_retired_pages: crawl.map_or(0, |c| c.retired_pages),
            crawl_retired_bytes: crawl.map_or(0, |c| c.retired_bytes),
            morph_weight_actors: morph_weights[0],
            morph_weight_rest_vertices: morph_weights[1],
            morph_weight_deltas: morph_weights[2],
            irq_by_vblank: self.toggles.field_cost_irq_count,
            irq_from_return: self.toggles.field_cost_vsync_return,
            other_measured: self.toggles.field_cost_other_measured,
            recompiler: self.toggles.field_cost_recompiler_core,
            console: self.field_cost_clock() == super::field_frame_units::CostClock::Console,
            cd_sector_stream: self.toggles.field_cost_cd_sectors && self.field_cd_read_streaming(),
            data_read: self
                .field_poller_read(self.field_cost_repricing)
                .or_else(|| self.field_prestage_read(self.field_cost_repricing))
                .filter(|_| self.toggles.field_cost_cd_sectors),
            ripple_bands: self.toggles.field_cost_ripple && self.field_ripple_rows().is_some(),
            scroll_fire_split: self.toggles.field_cost_scroll_fire,
            floor_scan_cycles: if self.toggles.field_cost_exact_paths {
                self.field_floor_scan_cycles()
            } else {
                0
            },
            tick_path_cycles: self
                .toggles
                .field_cost_tick_paths
                .then(|| self.field_tick_path_cycles()),
            ..FieldFrameFeatures::default()
        };
        let outcome_gte = (self.toggles.derived_frame_cost
            && self.toggles.field_cost_prim_outcomes)
            .then(|| self.npcs.cull_camera.as_ref().map(placed_cull_gte))
            .flatten();
        if self.toggles.field_cost_counted_paths && f.tick_path_cycles.is_some() {
            f.contact_scan_cycles = Some(self.field_contact_scan_cycles());
        }
        let mut live_words = std::mem::take(&mut self.field_cost_scratch.borrow_mut().live_words);
        let mut samples = std::mem::take(&mut self.field_cost_scratch.borrow_mut().samples);
        let (mut scratch, mut posed_verts, mut bones, mut bound_seen, mut zero_scale, mut scaled) = {
            let mut s = self.field_cost_scratch.borrow_mut();
            (
                std::mem::take(&mut s.projected),
                std::mem::take(&mut s.posed_verts),
                std::mem::take(&mut s.bones),
                std::mem::take(&mut s.bound_seen),
                std::mem::take(&mut s.zero_scale),
                std::mem::take(&mut s.scaled),
            )
        };
        // A kingdom overworld's draws go through PROT 0901's leaf bank, bent
        // by the curvature table its scene load (or the map display) built.
        let bend = (table.overworld && self.toggles.field_cost_overworld_paths)
            .then_some(self.world_map.curve_bias);
        let angles = (self.npcs.cull_camera.as_ref()).map_or([0; 3], |c| c.angles());
        let sweep_view = outcome_gte.as_ref().map(|g| SweepView {
            gte: *g,
            angles,
            cells,
            bend,
            exact_paths: self.toggles.field_cost_exact_paths,
            counted_paths: self.toggles.field_cost_counted_paths,
            console: f.console,
            lut: self.terrain.floor_height_lut,
            baked: self.terrain.floor_height_lut_header,
        });
        let (mut ground_row, last_sweep, mut held_ground, mut ground_corners, mut prices) = {
            let mut s = self.field_cost_scratch.borrow_mut();
            (
                std::mem::take(&mut s.ground_row),
                s.sweep.take(),
                s.ground.take(),
                std::mem::take(&mut s.ground_corners),
                std::mem::take(&mut s.prices),
            )
        };
        let held_sweep = last_sweep.filter(|s| Some(&s.view) == sweep_view.as_ref());
        if let Some(s) = &held_sweep {
            f.decoration_outcome_cycles_x10 = s.outcome_cycles_x10;
            f.decoration_outcome_kinds = s.outcome_kinds;
            f.console_path_delta_x10 = s.console_delta_x10;
            f.gpu_units = s.gpu_units;
            f.take_sweep_counts(&s.counts);
        }
        // The camera a facing cell's matrix is rebuilt off, and that matrix by
        // the turns the cell leaves out.
        let facing_cells = self
            .npcs
            .cull_camera
            .as_ref()
            .filter(|_| self.toggles.field_cost_counted_paths && bend.is_none());
        let mut facing_turns = [None; 8];
        // The pass takes each cell's height off the live ladder
        // (`0x801F7668..0x801F76E0`), and a door's record can install another
        // one (op `4C 9E`): `retona`'s far rooms stand on `-64` a rung.
        let wave = (self.toggles.field_cost_counted_paths && !table.overworld)
            .then(|| {
                legaia_engine_scene::field_env::FloorWave::from_scene_and_world(
                    Some(self.terrain.floor_height_lut_header.map(i16::wrapping_neg)),
                    &self.terrain.floor_height_lut,
                )
            })
            .flatten();
        let decorations = match held_sweep {
            Some(_) => &[][..],
            None => &table.decorations[..],
        };
        for d in decorations {
            if cells.decoration_visible(i32::from(d.col), i32::from(d.row), d.radius) {
                if let (Some(g), Some(geom)) = (
                    outcome_gte
                        .as_ref()
                        .filter(|_| d.view_skip == 0 || facing_cells.is_some()),
                    table.decoration_geoms.get(d.geom as usize).map(|g| &**g),
                ) {
                    use super::field_deco_outcomes::DecoTransform;
                    let [x, y, z] = d.pos;
                    let pos = [x, y + wave.map_or(0, |w| w.offset(&d.floor)), z];
                    let t = match facing_cells.filter(|_| d.view_skip != 0) {
                        Some(camera) => {
                            let turned = facing_turns[usize::from(d.view_skip >> 7 & 7)]
                                .get_or_insert_with(|| facing_cell_turn(camera, d.view_skip));
                            DecoTransform::facing_cell(g, turned, pos, d.angles)
                        }
                        None => DecoTransform::new(g, pos, d.angles),
                    }
                    .bent(bend)
                    .timed(f.console);
                    let price = super::field_deco_outcomes::price_decoration(
                        geom,
                        &t,
                        d.cued,
                        d.offtest,
                        self.toggles.field_cost_exact_paths.then_some(d.far),
                        &mut scratch,
                    );
                    f.decoration_outcome_cycles_x10 += f.take_path(&price);
                    for (a, b) in f.decoration_outcome_kinds.iter_mut().zip(price.kinds) {
                        *a += b;
                    }
                }
                f.decoration_draws += 1;
                // The overworld's sweep hands the dispatcher a depth-cue
                // blend past `SZ 0x5000` (`0x801F71F8..0x801F7220`), which
                // takes the cued set-up as a colour word's top byte does.
                let cued = d.cued
                    || bend.is_some()
                        && outcome_gte.as_ref().is_some_and(|g| {
                            super::field_deco_outcomes::DecoTransform::new(g, d.pos, [0; 3]).depth()
                                >= 0x5008
                        });
                f.decoration_draw_cycles += super::field_frame_units::decoration_draw_cycles(
                    d.angles,
                    d.view_skip,
                    d.lit > 0,
                    cued,
                );
                f.decoration_prims += u32::from(d.prims);
                f.decoration_verts += u32::from(d.verts);
                f.decoration_quads += u32::from(d.quads);
                f.decoration_lit += u32::from(d.lit);
                f.decoration_groups += u32::from(d.mesh.groups);
                f.decoration_group_extra += i32::from(d.mesh.group_extra);
                for (k, n) in f.decoration_kinds.iter_mut().zip(d.mesh.kinds) {
                    *k += u32::from(n);
                }
            } else if self.toggles.field_cost_counted_paths && (!table.overworld || bend.is_some())
            {
                f.decoration_drop_cycles += cells
                    .decoration_drop_cycles(i32::from(d.col), i32::from(d.row), d.radius)
                    .unwrap_or(0);
            }
        }
        {
            // The loop's span against the walk box it tests each cell on
            // (`0x801F74DC..0x801F7540`): col `first - 1 + i`, row
            // `first - 3 + j`, inside when `r0 <= col < r2`, `r1 - 1 <= row < r3`.
            let [r0, r1, r2, r3] = cells.region.map(i32::from);
            let c0 = cells.first[0] - 1;
            let w0 = cells.first[1] - 3;
            let cols = (c0.max(r0)..(c0 + cells.span[0].max(0)).min(r2)).len() as u32;
            let rows = (w0.max(r1 - 1)..(w0 + cells.span[1].max(0)).min(r3)).len() as u32;
            f.decoration_box_cells = cols * rows;
            f.decoration_rows = cells.span[1].max(0) as u32;
            if self.toggles.field_cost_exact_paths {
                // A cell outside the box costs by the test that drops it:
                // column low, column high, row low, row high.
                let (w, h) = (cells.span[0].max(0), cells.span[1].max(0));
                let below = |lo: i32, n: i32, edge: i32| (edge - lo).clamp(0, n);
                let col_low = below(c0, w, r0);
                let col_high = w - below(c0, w, r2).max(col_low);
                let row_low = below(w0, h, r1 - 1);
                let row_high = h - below(w0, h, r3).max(row_low);
                let kept = w - col_low - col_high;
                let out = [col_low * h, col_high * h, kept * row_low, kept * row_high];
                f.decoration_outside_cycles = Some(
                    out.iter()
                        .zip(super::field_frame_units::OUTSIDE_CELL_CYCLES)
                        .map(|(&n, c)| i64::from(n) * c)
                        .sum::<i64>() as u32,
                );
                f.decoration_outside_compares =
                    Some((1..).zip(&out).map(|(k, &n)| k * n).sum::<i32>() as u32);
            }
        }
        if table.overworld {
            f.overworld = true;
            // The overworld emitter walks the window's columns by its rows
            // (`0x801F89FC..0x801F8A24`, the row loop at `0x801F8A48`, the
            // cell loop at `0x801F8B28`), every cell an `RTPT` of its two
            // new corners whatever it then links.
            let cols = (i32::from(cells.window[2]) - i32::from(cells.window[0])).max(1);
            let rows = (i32::from(cells.window[3]) - i32::from(cells.window[1])).max(1);
            f.overworld_ground_rows = rows as u32;
            f.overworld_ground_cells = (cols * rows) as u32;
            f.overworld_paths = bend.is_some() && outcome_gte.is_some();
            if let Some(s) = &held_sweep {
                f.overworld_ground_cycles = s.ground_cycles;
            } else if let (Some(bias), Some(g)) = (bend, outcome_gte.as_ref()) {
                let lut = &self.terrain.floor_height_lut;
                let (c0, r0) = (cells.first[0], cells.first[1]);
                let at = |v: i32| (v * 128).clamp(-0x8000, 0x7FFF) as i16;
                let corner = |col: i32, row: i32| {
                    let y = table.ground_height(col, row, lut);
                    let p = g.rtps([at(col), y, at(row)]);
                    let sz = i32::from(p.sz);
                    let bend = legaia_render_kernels::overworld_curvature::curvature_at(sz)
                        + i32::from(bias);
                    (i32::from(p.sxy.0), i32::from(p.sxy.1) + bend, sz)
                };
                // A row's lower corners are the next row's upper ones.
                ground_row.clear();
                ground_row.extend((c0..=c0 + cols).map(|col| corner(col, r0)));
                let mut cycles = 0i64;
                for row in r0 + 1..=r0 + rows {
                    let low = corner(c0, row);
                    let mut prev = [std::mem::replace(&mut ground_row[0], low), low];
                    for (col, top) in (c0 + 1..).zip(&mut ground_row[1..]) {
                        let low = corner(col, row);
                        let new = [std::mem::replace(top, low), low];
                        let (cell, linked) =
                            super::field_frame_units::overworld_ground_cell_cycles(prev, new);
                        cycles += cell;
                        if f.console && linked {
                            f.gpu_units += ground_quad_units(
                                [prev[0], new[0], prev[1], new[1]]
                                    .map(|c| (c.0 as i16, c.1 as i16)),
                            );
                        }
                        prev = new;
                    }
                }
                f.overworld_ground_cycles = cycles as u32;
            }
        }
        let sweep = held_sweep.or_else(|| {
            sweep_view.map(|view| SweepCost {
                view,
                outcome_cycles_x10: f.decoration_outcome_cycles_x10,
                outcome_kinds: f.decoration_outcome_kinds,
                ground_cycles: f.overworld_ground_cycles,
                console_delta_x10: f.console_path_delta_x10,
                gpu_units: f.gpu_units,
                counts: f.sweep_counts(),
            })
        });
        if !table.ground.is_empty() {
            let cols = (i32::from(cells.window[2]) - i32::from(cells.window[0])).max(1);
            let rows = (i32::from(cells.window[3]) - i32::from(cells.window[1])).max(1);
            f.ground_rows = rows as u32;
            f.ground_window_cells = (cols * rows) as u32;
            let view = GroundView {
                gte: self.npcs.cull_camera.as_ref().map(placed_cull_gte),
                cells,
                lut: self.terrain.floor_height_lut,
                timed: f.console,
                sort_moves: self.toggles.field_cost_counted_paths,
            };
            let ground = match held_ground.filter(|g| g.view == view) {
                Some(g) => g,
                None => table.ground_cost(view, &mut ground_corners),
            };
            f.ground_cells += ground.cells;
            f.ground_far_cells += ground.far_cells;
            f.ground_sorted_cells += ground.sorted_cells;
            f.ground_sort_moves += ground.sort_moves;
            f.gpu_units += ground.gpu_units;
            held_ground = Some(ground);
        }
        let gte = self.npcs.cull_camera.as_ref().map(placed_cull_gte);
        scaled.clear();
        let placed_outcomes_on =
            self.toggles.field_cost_placed_outcomes && (!table.overworld || bend.is_some());
        if placed_outcomes_on && outcome_gte.is_some() {
            self.object_scaled_keys_into(&mut scaled);
        }
        live_words.clear();
        if placed_outcomes_on && self.toggles.field_cost_placed_live {
            self.object_draw_words_into(&mut live_words);
        }
        // A bound object at render scale `0` skips the static arm's depth
        // test (`0x8001B1A8..0x8001B1E0`): `uru`'s hidden one-primitive
        // props (`+0x72 = 0`) behind the camera at vsync `1394` of
        // `uru_p2_32` each cost `2524` cycles on retail's walk.
        zero_scale.clear();
        self.object_zero_scale_keys_into(&mut zero_scale);
        let placed_outcomes = outcome_gte
            .as_ref()
            .filter(|_| placed_outcomes_on)
            .map(|g| PlacedOutcomeView {
                gte: g,
                bend,
                turns: self.object_draw_turns(),
                tints: self.object_draw_tints(),
                moves: self.object_draw_displacements(),
                scales: &scaled,
                zero_scales: &zero_scale,
                live: self
                    .toggles
                    .field_cost_placed_live
                    .then_some(live_words.as_slice()),
            });
        let sw = &self.terrain.static_window;
        // The draw walk's tests read the actor where it stands: a script
        // that moved it (`43 xx` moves, `World::object_draw_displacements`)
        // carries its tile cull and its near reject with it, as
        // `FUN_8001ADA4` reads the actor's own `+0x14..+0x18` and view depth
        // `+0x34`, whatever prices its primitives. `nilboa` `P2[11]` stands
        // six of its rock pieces behind the camera at vsync `605` (view depth
        // `-2458` / `-6273`), which retail's walk drops for `61` cycles each;
        // priced at their record seats they read `26` hblanks a frame.
        let moves = (!table.overworld).then(|| self.object_draw_displacements());
        // A re-staged placed object draws the mesh the re-stage loaded: op
        // `4C 50` from the object's own script, or a bound stream's op
        // `0x0E`, both through `FUN_80024E08`, which writes the id to `+0x64`,
        // clears the clip (`sh zero,0x5c(s0)` at `0x80024E24`) and reloads
        // the mesh (`FUN_80020F88`). With no clip the walk takes the static
        // arm (draw kind `5`) over the new mesh's one transform. Only the
        // first placement of a bind record carries the record's actor
        // (`field_env::stream_bound_draws`), as the hosts draw it. `korb3`'s
        // two far-corner panels at `(4800, 3520)` (records `0x11` / `0x13`)
        // hold models `56` / `55` there, `48` primitives each, where their
        // `.MAP` meshes carry `156`.
        bound_seen.clear();
        let shatters = if self.toggles.field_cost_shatter {
            self.object_shatters()
        } else {
            Default::default()
        };
        for p in &table.placed {
            let restaged = p
                .bind
                .filter(|&r| {
                    let first = !bound_seen.contains(&r);
                    if first {
                        bound_seen.push(r);
                    }
                    first
                })
                .and_then(|r| self.npcs.object_models.get(&usize::from(r)).copied())
                .filter(|id| (0..0xF0).contains(id))
                .and_then(|id| self.field_model_id_cost(id));
            let live_placed;
            let (p, live_geom) = match restaged.as_deref() {
                Some(l) => {
                    live_placed = l.as_placed(p);
                    (&live_placed, Some(&l.posed.rest))
                }
                None => (p, None),
            };
            let moved = moves
                .as_ref()
                .and_then(|m| p.object.and_then(|k| m.get(&k).copied()));
            let c = |v: i16, d: i32| (i32::from(v) + d).clamp(-0x8000, 0x7FFF) as i16;
            let at = moved.map_or(*p, |d| CostPlaced {
                x: c(p.x, d[0]),
                y: c(p.y, d[1]),
                z: c(p.z, d[2]),
                ..*p
            });
            // An unbound placement is its own actor, outside the channels
            // [`FieldFrameFeatures::tick_actors`] counts: the scene-init
            // sweep's for the whole scene, a window-owned one while the last
            // re-centre's list holds it.
            if p.bind.is_none()
                && p.window
                    .as_ref()
                    .is_none_or(|k| sw.window.is_none() || sw.draws(k))
            {
                f.list_unbound += 1;
            }
            if self.field_actor_culled_at(at.x, at.z, i16::from(p.radius)) {
                continue;
            }
            // Which of retail's reasons, if any, keeps the draw walk off
            // this placement's primitives: no actor (a bound one parked or
            // retired, a window-owned one the list the last re-centre
            // planned does not hold, `FUN_801D7B50`), or the near reject.
            // A parked actor stands at the hide box (`0x3FC0, 0x3FC0`), where
            // the tile cull drops it; a retired one is off the list.
            let is_parked = p.object.is_some_and(|k| self.placed_object_parked(k));
            let unlisted = is_parked
                || p.window
                    .as_ref()
                    .is_some_and(|k| sw.window.is_some() && !sw.draws(k));
            if unlisted {
                f.placed_unlisted_draws += 1;
                f.placed_unlisted_prims += u32::from(p.prims);
                f.placed_parked_draws += u32::from(is_parked);
            } else if p.posed && p.object.is_some_and(|k| zero_scale.contains(&k)) {
                // The animated walk returns at its scale test, before its
                // matrix and its meshes (`0x8001B998..0x8001B9A0`): `balden2`
                // keeps four such props in view at `209` cycles each.
                f.actor_extra_cycles += super::field_frame_units::POSED_ZERO_SCALE_CYCLES;
            } else if !(!p.posed && p.object.is_some_and(|k| zero_scale.contains(&k)))
                && gte.as_ref().is_some_and(|g| placed_near_rejected(&at, g))
            {
                f.placed_near_draws += 1;
                f.placed_near_prims += u32::from(p.prims);
            } else if p.object.is_some_and(|k| shatters.contains_key(&k)) {
                // A non-zero `+0x7A` hands the object to the shatter
                // renderer as it does a placement's model: `conc3`'s
                // generator housing (`P2[90]` from vsync `6287`) costs `117`
                // hblanks a frame over the leaves' price.
                f.placed_draws += 1;
                f.add_shatter(&p.mesh);
                continue;
            } else {
                f.add_placed(p);
                if let Some((g, geom)) = placed_outcomes.as_ref().zip(live_geom.or_else(|| {
                    p.geom
                        .and_then(|i| table.decoration_geoms.get(i as usize))
                        .map(|g| &**g)
                })) {
                    self.price_placed_outcomes(&mut f, p, g, geom, &mut scratch, &mut prices);
                }
                if let Some(r) = p.bind {
                    f.add_morph(self.field_morph_work(MorphOwner::Object(r), &p.mesh));
                }
                continue;
            }
            if !self.toggles.field_cost_placed_walk {
                f.add_placed(p);
            }
        }
        f.decoration_loop_cells = (cells.span[0].max(0) * cells.span[1].max(0)) as u32;
        for (&slot, &(x, z)) in &self.npcs.positions {
            if !self.field_npc_culled(x, z) {
                f.npcs += 1;
                f.npc_prims +=
                    u32::from(table.npc_prims.get(usize::from(slot)).copied().unwrap_or(0));
            }
        }
        // The derived counts take every placement the hosts draw a mesh for
        // (a placement with no talk text, such as `teien`'s Genesis tree
        // `P1[1]`, holds no `npcs.positions` anchor and stands at its spawn),
        // where the hosts draw it (`field_npc_live_anchor`: none while
        // parked or at zero scale).
        for (i, m) in table.npc_meshes.iter().enumerate() {
            let (Ok(slot), Some(&spawn)) = (u8::try_from(i), table.npc_spawns.get(i)) else {
                continue;
            };
            // A model re-stage (op `4C 50`, motion-VM op `0x0E`) re-binds the
            // actor's mesh (`FUN_80024E08` writes `+0x64` and reloads it), and
            // the draw walks the new one: `uru` `P2[35]`'s eight bodies
            // (`CC 1C..23 50 4B 00`) draw their textured mesh (group flags
            // `0x20..0x26`, the leaves of kinds `16..19`) where the spawn mesh
            // holds the untextured `0x18..0x1E`.
            let live = self.field_live_model_cost(slot);
            let (m, through, posed_geom) = match live.as_deref() {
                Some(l) => (&l.mesh, &l.through[..], Some(&l.posed)),
                None => (
                    m,
                    table.npc_prims_through.get(i).map_or(&[][..], |v| &v[..]),
                    table
                        .npc_posed
                        .get(i)
                        .and_then(|&pi| table.posed_geoms.get(pi as usize)),
                ),
            };
            if m.objects == 0 {
                continue;
            }
            let scale0 = self.field_npc_scale0_static(slot);
            let anchor = self.field_npc_live_anchor(slot, spawn).or_else(|| {
                // A static model at render scale `0` draws nothing, but the
                // walk still dispatches it (below).
                scale0?;
                let hide = legaia_engine_field::man_field_scripts::FIELD_OFFMAP_HIDE_XZ;
                let (x, z) = self.npcs.positions.get(&slot).copied().unwrap_or(spawn);
                ((x, z) != (hide, hide)).then(|| {
                    [
                        f32::from(x),
                        self.field_npc_render_y(slot, x, z) as f32,
                        f32::from(z),
                    ]
                })
            });
            let Some([x, y, z]) = anchor else {
                continue;
            };
            let (cx, cz) = self.npc_cull_position(slot, (x as i16, z as i16));
            if self.field_npc_culled(cx, cz) {
                continue;
            }
            // The dispatcher's near reject on the actor's view depth
            // (`slti v0,v0,0xa1` at `0x8001AE9C`), the one both play hosts
            // ask (`World::field_npc_near_rejected`). Case `5` skips its own
            // depth test when `+0x72` is `0` (`beq v0,zero,0x8001B1E0` at
            // `0x8001B1B0`).
            let at = [x as i16, y as i16, z as i16];
            if scale0.is_none()
                && gte
                    .as_ref()
                    .is_some_and(|g| walker_near_rejected(g.rtps(at).mac[2], true, false))
            {
                continue;
            }
            // A model whose `+0x10 & 4` is up draws only when its box
            // reaches the screen (`0x8001AEBC..0x8001AED8`).
            let probed = self.field_vm.channels.iter().any(|c| {
                !c.object_bind && c.placement_index == usize::from(slot) && c.ctx.flags & 4 != 0
            });
            if probed && let Some(g) = gte.as_ref() {
                use super::field_frame_units::{
                    PROBE_CULLED_ENTRY_CYCLES, PROBE_MODEL_ENTRY_CYCLES,
                };
                let (hit, cycles) = actor_box_probe(g, at, 0);
                if !hit {
                    // The dropped entry's `61` is counted with the others.
                    f.list_probe_cycles += (cycles + PROBE_CULLED_ENTRY_CYCLES - 61) as u32;
                    continue;
                }
                if !self.field_npc_static_arm(slot) {
                    f.list_probe_cycles += (cycles + PROBE_MODEL_ENTRY_CYCLES) as u32;
                }
            }
            let cut;
            let m = match self.npcs.clip_bones.get(&slot) {
                Some(&bones) => {
                    cut = m.cut_to(bones, through);
                    &cut
                }
                None => m,
            };
            f.add_morph(self.field_morph_work(MorphOwner::Placement(slot), m));
            let render_scale = self
                .field_npc_render_scale(usize::from(slot))
                .unwrap_or(0x1000);
            // A static model goes through the walk's case `5`, not the
            // animated renderer: its own path and no drop shadow.
            let static_arm =
                self.toggles.field_cost_counted_paths && self.field_npc_static_arm(slot);
            if static_arm && let Some(g) = outcome_gte.as_ref() {
                f.npc_static_cycles += super::field_frame_units::placed_static_arm_cycles(
                    actor_box_probe(g, at, 0),
                    render_scale,
                    0,
                );
                f.actor_extra_cycles += super::field_frame_units::static_light_cycles(m);
                f.npc_static_models += 1;
                f.npc_static_objects += u32::from(m.objects);
            } else {
                f.npc_models += 1;
            }
            let flags = self
                .field_vm
                .channels
                .iter()
                .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
                .map_or(0, |c| c.ctx.flags);
            if !static_arm {
                f.actor_extra_cycles += super::field_frame_units::model_setup_extra_cycles(
                    flags | super::drop_shadow_render::PLACEMENT_CLASS_BIT,
                    render_scale,
                );
            }
            f.model_shadows += u32::from(
                !static_arm
                    && legaia_render_kernels::drop_shadow::casts_shadow(
                        flags | super::drop_shadow_render::PLACEMENT_CLASS_BIT,
                    ),
            );
            // A clip of another bone count poses and draws no object
            // (`0x8001BAF0`): the setup above is all the body costs.
            if !self.npc_clip_fits_node(slot) {
                continue;
            }
            // A raised `+0x42` (`lhu s2,0x42(s0)` at `0x8001B9E0`, kept as
            // `s7` at `0x8001BB00`) takes every object of the model through
            // the clip arm: `FUN_8001C204` (`0x8001BC3C`), then the TMD
            // renderer `FUN_8002735C` over the object's primitives
            // (`0x8001BC64` -> `0x8001BD88`), none of them through the
            // dispatcher `FUN_80043390`.
            let clipped = self.field_vm.channels.iter().find(|c| {
                !c.object_bind && c.placement_index == usize::from(slot) && c.ctx.field_42 != 0
            });
            if let Some(c) = clipped
                && self.toggles.field_cost_counted_paths
                && let Some(g) = outcome_gte.as_ref()
                && let Some(geom) = posed_geom
                && let Some(row) = i16::try_from(c.ctx.field_42)
                    .ok()
                    .and_then(|k| self.object_effect.row(k - 1))
            {
                use super::field_frame_units::{
                    CLIP_GROUP_CYCLES, CLIP_OBJECT_ARM_CYCLES, CLIP_SETUP_CYCLES,
                };
                let yaw = (i32::from(self.npcs.heading(slot)) - 0x800) as i16 & 0xFFF;
                let (pitch, roll) = self.field_npc_tilt(slot).unwrap_or((0, 0));
                let t = super::field_deco_outcomes::DecoTransform::new(
                    g,
                    [x as i32, y as i32, z as i32],
                    [pitch as u16 & 0xFFF, yaw as u16, roll as u16 & 0xFFF],
                )
                .scaled(render_scale)
                .bent(bend)
                .looking(self.actor_look(LookKey::Npc(slot)));
                let slab = super::field_deco_outcomes::ClipSlab {
                    effect: legaia_render_kernels::gte::EffectTransform::compose(
                        render_scale,
                        [row[0], row[1], row[2]],
                        at,
                        [pitch, yaw, roll],
                        ([0; 3], [0; 3]),
                    ),
                    lo: i32::from(row[3]),
                    hi: i32::from(row[4]),
                };
                bones.clear();
                samples.clear();
                let blend = match self.npcs.clip_players.get(&slot) {
                    Some(c) => {
                        c.drawn_pose_into(None, &mut bones);
                        c.sampler_cycles_into(None, &mut samples);
                        c.step_gate().0
                    }
                    None => false,
                };
                let lanes = self.live_morph_lanes(MorphOwner::Placement(slot));
                f.npc_clip_path_cycles += geom.clip_price(
                    self.npcs.clip_bones.get(&slot).copied(),
                    &bones,
                    |o, n| {
                        lanes
                            .as_ref()
                            .map(|l| self.morph_deltas_for(l, o as u32, n))
                    },
                    &t,
                    &slab,
                    &mut posed_verts,
                    &mut scratch,
                    self.toggles.field_cost_recompiler_core,
                ) + super::field_frame_units::object_path_cycles(
                    blend,
                    &samples,
                    &bones,
                    usize::from(m.objects),
                ) + u32::from(m.objects) * CLIP_OBJECT_ARM_CYCLES
                    + u32::from(m.groups) * CLIP_GROUP_CYCLES
                    + CLIP_SETUP_CYCLES;
                continue;
            }
            if let Some(c) = clipped {
                let prims = m.kinds.iter().map(|&k| u32::from(k)).sum::<u32>();
                f.npc_clip_objects += u32::from(m.objects);
                f.npc_clip_prims += prims;
                if self.toggles.field_cost_clip_quads {
                    // The TMD kinds alternate triangle and quad.
                    f.npc_clip_quads += m
                        .kinds
                        .iter()
                        .skip(1)
                        .step_by(2)
                        .map(|&k| u32::from(k))
                        .sum::<u32>();
                }
                if self.effect_clip_keeps_anchor(c.ctx.field_42, c.ctx.field_72, [x, y, z]) {
                    f.npc_clip_kept_prims += prims;
                }
                continue;
            }
            // A non-zero `+0x7A` takes every object through the shatter
            // renderer (`bne v0,zero,0x8001BC94` at `0x8001BC74`, the call
            // at `0x8001BD70`), which splits each primitive itself: no
            // dispatcher draw, group decode or leaf.
            if self.toggles.field_cost_shatter && self.field_npc_shatter(slot).is_some() {
                f.add_shatter(m);
                continue;
            }
            f.npc_objects += u32::from(m.objects);
            f.npc_groups += u32::from(m.groups);
            f.actor_extra_cycles += i32::from(m.group_extra);
            if self.toggles.field_cost_counted_paths && !static_arm {
                f.model_path_cycles += super::field_frame_units::model_path_cycles(
                    m,
                    self.npcs.looks.get(LookKey::Npc(slot)).object,
                );
            }
            // Each object's pose comes off the frame blender `FUN_8001BE80`
            // (`jal 0x8001BE80` at `0x8001BB20`), whose path the clip's
            // blend gate and the posed angles fix.
            if self.toggles.field_cost_object_paths
                && !static_arm
                && let Some(c) = self.npcs.clip_players.get(&slot)
            {
                c.drawn_pose_into(None, &mut bones);
                c.sampler_cycles_into(None, &mut samples);
                f.npc_path_objects += u32::from(m.objects);
                if c.step_gate().0 {
                    f.blended_objects += u32::from(m.objects);
                }
                f.npc_object_path_cycles += super::field_frame_units::object_path_cycles(
                    c.step_gate().0,
                    &samples,
                    &bones,
                    usize::from(m.objects),
                );
            }
            // The actor's colour word `+0x74` (the channel's `field_74`): a
            // non-zero mode byte sends its primitives through the depth-cued
            // leaves (`koin1b`'s `0x10808080` models). So does a non-zero
            // `+0x78`, the draw tint's blend (op `4C 81`): the dispatcher
            // takes the depth-cued handler set whenever its `a2` is
            // non-zero (`beq zero,a2` at `0x80043494`, the table offset
            // `0x50` at `0x800434E4`; `FUN_8001B964` passes `+0x78` at
            // `0x8001BC80`). `bubu2` `P2[2]`'s tinted bodies (`+0x78` of
            // `0x200`, `0xBB8`, `0x12C`) draw every primitive there.
            let colour = self
                .field_vm
                .channels
                .iter()
                .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
                .map_or(0, |c| c.ctx.field_74);
            let cued = (self.toggles.field_cost_tint_bank
                && self.field_npc_draw_tint(usize::from(slot)).is_some())
                || colour & 0xFF00_0000 != 0;
            let bank = if cued {
                f.cued_objects += u32::from(m.objects);
                &mut f.npc_cued_kinds
            } else {
                &mut f.npc_kinds
            };
            for (k, n) in bank.iter_mut().zip(m.kinds) {
                *k += u32::from(n);
            }
            // Tinted or not: an untinted model's primitives take the opaque
            // leaves (`a2 = 0`), whose fates move with the camera as the
            // depth-cued ones' do. `nilboa` `P2[11]`'s three untinted party
            // bodies run `50166..60787` cycles at vsync `430`.
            if self.toggles.field_cost_actor_outcomes
                && let Some(g) = outcome_gte.as_ref()
                && let Some(geom) = posed_geom
            {
                // The model arm draws the actor at its position and its
                // `+0x24..+0x28` angles (`FUN_8001B964`); the engine's
                // heading reads `0x800` where retail's `+0x26` reads `0`.
                let yaw = (i32::from(self.npcs.heading(slot)) - 0x800) as u16 & 0xFFF;
                let (pitch, roll) = self.field_npc_tilt(slot).unwrap_or((0, 0));
                let (pitch, roll) = (pitch as u16 & 0xFFF, roll as u16 & 0xFFF);
                let t = super::field_deco_outcomes::DecoTransform::new(
                    g,
                    [x as i32, y as i32, z as i32],
                    [pitch, yaw, roll],
                )
                .scaled(render_scale)
                .mode(colour >> 24)
                .bent(bend)
                .looking(self.actor_look(LookKey::Npc(slot)))
                .timed(f.console);
                // The mesh as the hosts draw it: cut to its clip's bone
                // count, each object posed at the live clip (the world's clip
                // player, `World::run_field_npc_clips`), its vertices moved
                // by the op-`0x4B` morph first (`FUN_8001C604` substitutes
                // them ahead of the object's matrix).
                match self.npcs.clip_players.get(&slot) {
                    Some(c) => c.drawn_pose_into(None, &mut bones),
                    None => bones.clear(),
                }
                let lanes = self.live_morph_lanes(MorphOwner::Placement(slot));
                // The kind-`19` leaf runs the off-screen test only under the
                // colour word's `0x40` bit (`lbu v1,-0x2d1(t2)`, the word's
                // top byte the dispatcher stored at `0x800433D8`; `andi
                // v1,v1,0x40` at `0x800456EC`); the other cued leaves test
                // every kept primitive.
                let offtest = colour & 0x4000_0000 != 0;
                let far = (self.toggles.field_cost_exact_paths || bend.is_some())
                    .then_some(colour & 0x1000_0000 != 0);
                let objects = self.npcs.clip_bones.get(&slot).copied();
                let (verts, corners) = (&mut posed_verts, &mut scratch);
                let price = match lanes.as_ref() {
                    Some(l) => {
                        let morph = |o, n| Some(self.morph_deltas_for(l, o as u32, n));
                        geom.price(
                            cued, offtest, far, objects, &bones, morph, &t, verts, corners,
                        )
                    }
                    None => prices.posed(
                        geom, cued, offtest, far, objects, &bones, &t, verts, corners,
                    ),
                };
                f.npc_outcome_cycles_x10 += f.take_path(&price);
                let priced = if cued {
                    &mut f.npc_cued_outcome_kinds
                } else {
                    &mut f.npc_plain_outcome_kinds
                };
                for (a, b) in priced.iter_mut().zip(price.kinds) {
                    *a += b;
                }
            }
        }
        // Each live clone draws its source's body again (`FUN_801D835C`
        // copies `src[+0x4C]`), through the same model arm.
        if self.toggles.field_cost_clones {
            for a in self.actors.iter().filter(|a| a.active) {
                let mesh = match a.clone_of {
                    Some(crate::world::EasedMoveTarget::Placement(slot)) => {
                        match self.field_live_model_cost(slot) {
                            Some(l) => Some(l.mesh),
                            None => table.npc_meshes.get(usize::from(slot)).copied(),
                        }
                    }
                    Some(crate::world::EasedMoveTarget::Player) => player_mesh,
                    _ => None,
                };
                let Some(m) = mesh.filter(|m| m.objects > 0) else {
                    continue;
                };
                let at = a.clone_pose.at.map_or(
                    [
                        a.move_state.world_x,
                        a.move_state.world_y,
                        a.move_state.world_z,
                    ],
                    |p| p.pos.map(|c| c as i16),
                );
                if gte
                    .as_ref()
                    .is_some_and(|g| walker_near_rejected(g.rtps(at).mac[2], true, false))
                {
                    continue;
                }
                f.npc_models += 1;
                f.npc_objects += u32::from(m.objects);
                f.npc_groups += u32::from(m.groups);
                f.actor_extra_cycles += i32::from(m.group_extra)
                    + super::field_frame_units::model_setup_extra_cycles(
                        a.move_state.flags,
                        a.move_state.field_72,
                    );
                if self.toggles.field_cost_counted_paths {
                    f.model_path_cycles += super::field_frame_units::model_path_cycles(&m, -1);
                    // The frozen pose goes through the frame blender as the
                    // source's live one does.
                    samples.clear();
                    let blend = match a.clone_of {
                        Some(crate::world::EasedMoveTarget::Placement(slot)) => {
                            let clip = self.npcs.clip_players.get(&slot);
                            if let Some(c) = clip {
                                c.sampler_cycles_into(Some(a.clone_pose.cursor), &mut samples);
                            }
                            clip.is_some_and(|c| c.step_gate().0)
                        }
                        _ => true,
                    };
                    f.npc_path_objects += u32::from(m.objects);
                    if blend {
                        f.blended_objects += u32::from(m.objects);
                    }
                    f.npc_object_path_cycles += super::field_frame_units::object_path_cycles(
                        blend,
                        &samples,
                        &a.clone_pose.bones,
                        usize::from(m.objects),
                    );
                }
                // The clone's fade fraction is its `+0x78` (the tick
                // `FUN_801D820C` adds the rate to it every frame), which the
                // model arm hands the dispatcher as its blend (`lhu a2,0x78(s0)`
                // at `0x8001BC80`): a clone past its first tick draws every
                // primitive through the depth-cued leaves, as a tinted body does.
                let cued = self.toggles.field_cost_tint_bank && a.physics.focal_envelope != 0;
                f.model_shadows += u32::from(legaia_render_kernels::drop_shadow::casts_shadow(
                    a.move_state.flags,
                ));
                let bank = if cued {
                    f.cued_objects += u32::from(m.objects);
                    &mut f.npc_cued_kinds
                } else {
                    &mut f.npc_kinds
                };
                for (k, n) in bank.iter_mut().zip(m.kinds) {
                    *k += u32::from(n);
                }
                // Its primitives by their leaf outcome at the pose it froze,
                // as its source's are above.
                let live;
                let geom = match a.clone_of {
                    Some(crate::world::EasedMoveTarget::Placement(slot)) => {
                        live = self.field_live_model_cost(slot);
                        match live.as_deref() {
                            Some(l) => Some(&l.posed),
                            None => table
                                .npc_posed
                                .get(usize::from(slot))
                                .and_then(|&pi| table.posed_geoms.get(pi as usize)),
                        }
                    }
                    _ => player_geom,
                };
                if self.toggles.field_cost_actor_outcomes
                    && let Some(g) = outcome_gte.as_ref()
                    && let Some(geom) = geom
                {
                    let pose = &a.clone_pose;
                    let t = super::field_deco_outcomes::DecoTransform::new(
                        g,
                        at.map(i32::from),
                        pose.at.map_or([0; 3], |p| [p.pitch, p.yaw, p.roll]),
                    )
                    .bent(bend)
                    .timed(f.console);
                    let price = prices.posed(
                        geom,
                        cued,
                        false,
                        self.toggles.field_cost_exact_paths.then_some(false),
                        match a.clone_of {
                            Some(crate::world::EasedMoveTarget::Placement(slot)) => {
                                self.npcs.clip_bones.get(&slot).copied()
                            }
                            _ => None,
                        },
                        &pose.bones,
                        &t,
                        &mut posed_verts,
                        &mut scratch,
                    );
                    f.npc_outcome_cycles_x10 += f.take_path(&price);
                    let priced = if cued {
                        &mut f.npc_cued_outcome_kinds
                    } else {
                        &mut f.npc_plain_outcome_kinds
                    };
                    for (a, b) in priced.iter_mut().zip(price.kinds) {
                        *a += b;
                    }
                }
            }
        }
        f.list_actors = self.actors.iter().filter(|a| a.active).count() as u32;
        if self.toggles.field_cost_clut_walk {
            f.clut_walkers = self.terrain.clut_walk_clocks.len() as u32;
            f.clut_walkers_fired = self.clut_walkers_due(self.field_cost_repricing);
        }
        // The tick passes' entries (`FUN_8002519C`), one per live script
        // actor: the placements and the bound objects.
        f.tick_actors = self
            .field_vm
            .channels
            .iter()
            .filter(|c| c.is_live())
            .count() as u32;
        if self.toggles.field_cost_counted_paths && outcome_gte.is_some() {
            f.list_dropped = Some(
                (f.tick_actors + f.list_unbound)
                    .saturating_sub(f.placed_draws + f.npc_models + f.npc_static_models),
            );
        }
        f.tick_model_actors = self
            .field_vm
            .channels
            .iter()
            .filter(|c| c.is_live() && c.ctx.move_substate == 1)
            .count() as u32;
        if self.toggles.field_cost_counted_paths {
            f.camera_mover_axes = self.locomotion.camera_mover_axes;
            f.motion_legs = self.field_motion_legs();
            f.part_halt_cycles = self.part_halt_cycles();
            f.part_vm_extra_cycles = self
                .ambient
                .fx
                .iter()
                .filter(|p| !p.finished && p.last_vm_ops > 0 && self.part_enters_vm(p))
                .map(|p| {
                    super::field_frame_units::part_vm_extra_cycles(
                        p.state.move_substate == 4,
                        p.last_vm_ops,
                        p.last_vm_cycles,
                    )
                })
                .sum();
        }
        for p in self.ambient.fx.iter().filter(|p| !p.finished) {
            let s = &p.state;
            let enters = self.part_enters_vm(p);
            if enters && self.toggles.field_cost_tick_paths {
                f.part_image_moves += u32::from(p.last_image_moves);
                if s.move_substate == 5 {
                    f.static_vm_ops += u32::from(p.last_vm_ops.max(1));
                }
            }
            if s.move_substate == 4 {
                continue;
            }
            match (s.move_substate, s.move_submode) {
                (5, _) => f.static_parts += 1,
                (_, 3) => {
                    f.cycler_parts += 1;
                    if enters {
                        f.cycler_vm_parts += 1;
                        f.cycler_vm_ops += u32::from(p.last_vm_ops.max(1));
                    }
                }
                (_, 4) => {
                    f.scroll_parts += 1;
                    f.scroll_fired_parts += u32::from(p.scroll_fired);
                }
                (_, 5) => f.emitter_parts += 1,
                // A plain part whose wait runs out on this frame's drain
                // enters the move VM for the passes its last run took.
                _ if self.toggles.field_cost_plain_part_vm => {
                    f.plain_vm_split = true;
                    if enters {
                        f.plain_vm_parts += 1;
                        f.plain_vm_ops += u32::from(p.last_vm_ops.max(1));
                    }
                }
                _ => {}
            }
        }
        self.field_light_cost(&mut f);
        f.name_entry = self.name_entry_active();
        f.player_moving = self
            .player_actor_slot
            .is_some_and(|s| self.locomotion.actor_moving.contains(&s));
        f.player_locked = self.field_player_movement_locked();
        f.player_walk_cycles = self.field_player_walk_cycles();
        f.player = player_mesh;
        // The player's objects by their draw's path: the clip playing (the
        // party bank's records carry the blend gate) at the pose it emitted.
        f.player_object_path_cycles = self
            .toggles
            .field_cost_object_paths
            .then(|| {
                let a = self.actors.get(usize::from(self.player_actor_slot?))?;
                let pose = a.pose_frame.as_ref()?;
                let blends = self
                    .locomotion
                    .player_anim
                    .as_ref()
                    .is_none_or(|p| p.active_blends());
                let objects = f.player.map_or(0, |m| usize::from(m.objects));
                samples.clear();
                if let Some(p) = self.locomotion.player_anim.as_ref() {
                    p.active_sampler_cycles_into(&mut samples);
                }
                if blends {
                    f.blended_objects += objects as u32;
                }
                Some(super::field_frame_units::object_path_cycles(
                    blends,
                    &samples,
                    &pose.bone_outputs,
                    objects,
                ))
            })
            .flatten();
        f.player_cued = self.toggles.field_cost_tint_bank && self.player_draw_tint().is_some();
        // The player's model takes the kind-1 arm's near reject as every
        // walker's does (`slti v0,v0,0xa1` at `0x8001AE9C`, unless
        // `+0x52 & 0x20`): a cutscene camera turned past it draws none of
        // it. `garmel`'s Zeto rising holds Vahn at view depth `-3943`, his
        // list entry `111` cycles on retail's draw walk.
        f.player_near_rejected = self
            .player_actor_slot
            .and_then(|s| self.actors.get(usize::from(s)))
            .zip(gte.as_ref())
            .is_some_and(|(a, g)| {
                let m = &a.move_state;
                walker_near_rejected(
                    g.rtps([m.world_x, m.world_y, m.world_z]).mac[2],
                    true,
                    m.field_52 & 0x20 != 0,
                )
            });
        // A hidden player (`CC F8 40 00 00 ..`, render scale `0`) passes the
        // walk's gates and is refused by the renderer at its head:
        // `taiku2_field_door_hop` holds Vahn at `+0x72 = 0` and retail's
        // walk spends `220` cycles on him.
        f.player_scale0 = self.player_actor_slot.is_some() && self.player_scale_word() == 0;
        // The player's model takes the clip arm on its own `+0x42` too
        // (`CC F8 C2`, `World::field_vm.player_field_42`): the animated
        // renderer reads the word off whichever actor it draws.
        f.player_clipped = self.field_vm.player_field_42 != 0;
        f.player_clip_kept = f.player_clipped
            && self
                .player_actor_slot
                .and_then(|s| self.actors.get(usize::from(s)))
                .is_some_and(|a| {
                    let m = &a.move_state;
                    self.effect_clip_keeps_anchor(
                        self.field_vm.player_field_42,
                        m.field_72,
                        [m.world_x, m.world_y, m.world_z].map(f32::from),
                    )
                });
        if let Some(a) = self
            .player_actor_slot
            .and_then(|s| self.actors.get(usize::from(s)))
            .filter(|_| {
                f.player.is_some()
                    && !f.player_near_rejected
                    && (!f.player_scale0 || self.toggles.field_cost_counted_paths)
                    // The clip arm rejoins the straight path ahead of the
                    // shadow test (`0x8001BE20`).
                    && (!f.player_clipped || self.toggles.field_cost_counted_paths)
            })
        {
            let flags = a.move_state.flags | super::drop_shadow_render::PARTY_CLASS_BIT;
            f.actor_extra_cycles +=
                super::field_frame_units::model_setup_extra_cycles(flags, 0x1000)
                    + f.player
                        .filter(|_| !f.player_clipped)
                        .map_or(0, |m| i32::from(m.group_extra));
            f.model_shadows += u32::from(legaia_render_kernels::drop_shadow::casts_shadow(flags));
            if f.player_cued {
                f.cued_objects += f.player.map_or(0, |m| u32::from(m.objects));
            }
        }
        if self.toggles.field_cost_counted_paths && self.player_actor_slot.is_some() {
            use super::field_frame_units::{
                MODEL_NEAR_ENTRY_CYCLES, MODEL_SCALE0_ENTRY_CYCLES, model_path_cycles,
            };
            f.model_path_cycles += if f.player_near_rejected {
                MODEL_NEAR_ENTRY_CYCLES
            } else if f.player_scale0 {
                MODEL_SCALE0_ENTRY_CYCLES
            } else {
                f.player.filter(|_| !f.player_clipped).map_or(0, |m| {
                    model_path_cycles(&m, self.npcs.looks.get(LookKey::Player).object)
                })
            };
        }
        // The player's primitives by their leaf outcome at its live
        // pose (the pose its clip emitted this tick, `Actor::pose_frame`),
        // drawn at its position and its `+0x26` heading. A kingdom
        // overworld draws every model through PROT 0901's leaf bank, whose
        // pooled mix prices it.
        if self.toggles.field_cost_actor_outcomes
            && (f.player_cued || !table.overworld || bend.is_some())
            && !f.player_clipped
            && !f.player_near_rejected
            && !f.player_scale0
            && let Some(g) = outcome_gte.as_ref()
            && let Some(geom) = player_geom
            && let Some(actor) = self
                .player_actor_slot
                .and_then(|s| self.actors.get(usize::from(s)))
            && let Some(pose) = actor.pose_frame.as_ref()
        {
            let m = &actor.move_state;
            let yaw = (i32::from(m.render_26) - 0x800) as u16 & 0xFFF;
            let t = super::field_deco_outcomes::DecoTransform::new(
                g,
                [
                    i32::from(m.world_x),
                    i32::from(m.world_y),
                    i32::from(m.world_z),
                ],
                [m.render_24 as u16 & 0xFFF, yaw, m.render_28 as u16 & 0xFFF],
            )
            .bent(bend)
            .looking(self.actor_look(LookKey::Player))
            .timed(f.console);
            let price = prices.posed(
                geom,
                f.player_cued,
                f.player_cued,
                self.toggles.field_cost_exact_paths.then_some(false),
                None,
                &pose.bone_outputs,
                &t,
                &mut posed_verts,
                &mut scratch,
            );
            f.player_outcome_cycles_x10 = f.take_path(&price);
            f.player_outcome_kinds = price.kinds;
        }
        if self.toggles.field_cost_counted_paths
            && f.player_clipped
            && !f.player_near_rejected
            && !f.player_scale0
            && let Some(g) = outcome_gte.as_ref()
            && let Some(geom) = player_geom
            && let Some(mesh) = f.player
            && let Some(paths) = f.player_object_path_cycles
            && let Some(row) = i16::try_from(self.field_vm.player_field_42)
                .ok()
                .and_then(|k| self.object_effect.row(k - 1))
            && let Some(actor) = self
                .player_actor_slot
                .and_then(|s| self.actors.get(usize::from(s)))
            && let Some(pose) = actor.pose_frame.as_ref()
        {
            use super::field_frame_units::{
                CLIP_GROUP_CYCLES, CLIP_OBJECT_ARM_CYCLES, CLIP_SETUP_CYCLES,
            };
            let m = &actor.move_state;
            let yaw = (i32::from(m.render_26) - 0x800) as i16 & 0xFFF;
            let (pitch, roll) = (m.render_24 & 0xFFF, m.render_28 & 0xFFF);
            let at = [m.world_x, m.world_y, m.world_z];
            let t = super::field_deco_outcomes::DecoTransform::new(
                g,
                at.map(i32::from),
                [pitch as u16, yaw as u16, roll as u16],
            )
            .bent(bend)
            .looking(self.actor_look(LookKey::Player));
            let slab = super::field_deco_outcomes::ClipSlab {
                effect: legaia_render_kernels::gte::EffectTransform::compose(
                    m.field_72,
                    [row[0], row[1], row[2]],
                    at,
                    [pitch, yaw, roll],
                    ([0; 3], [0; 3]),
                ),
                lo: i32::from(row[3]),
                hi: i32::from(row[4]),
            };
            f.player_clip_path_cycles = Some(
                geom.clip_price(
                    None,
                    &pose.bone_outputs,
                    |_, _| None,
                    &t,
                    &slab,
                    &mut posed_verts,
                    &mut scratch,
                    self.toggles.field_cost_recompiler_core,
                ) + paths
                    + u32::from(mesh.objects) * CLIP_OBJECT_ARM_CYCLES
                    + u32::from(mesh.groups) * CLIP_GROUP_CYCLES
                    + CLIP_SETUP_CYCLES,
            );
        }
        f.system_ops = self
            .toggles
            .field_cost_exact_paths
            .then_some(self.field_vm.system_slice_ops);
        // The render pass calls the walk `FUN_8003F348` only in game mode `3`
        // with the particle gate `_DAT_8007B854` up (`0x80026EB0`,
        // `0x80026EC4`), the same test `fog_render_step` takes. A closed
        // gate walks no record: `fog.live` is then the survivors' count a
        // walk of an earlier scene left (`gp+0x990`, which no init clears),
        // and the opening's `town01`, gate down, carried `map01`'s `72`.
        let fog_walks =
            Self::fog_mode(self.mode) && self.fog.gate && self.world_map.map_display.is_none();
        f.fog = if fog_walks {
            u32::from(self.fog.live)
        } else {
            0
        };
        // The quads the last walk left.
        if fog_walks {
            f.fog_walked = u32::from(self.fog.walked);
            f.fog_kept = u32::from(self.fog.kept_halves);
            f.fog_walk_cycles = self
                .toggles
                .field_cost_counted_paths
                .then_some(self.fog.walk_cycles);
            if f.console {
                f.gpu_units += self
                    .fog
                    .quads
                    .iter()
                    .map(|q| {
                        super::field_deco_outcomes::gpu_packet_units(
                            q.xy.map(|(x, y)| (i32::from(x), i32::from(y))),
                            true,
                            17,
                            q.uv.map(|(u, v)| [u, v]),
                            q.tpage,
                        )
                    })
                    .sum::<u64>();
            }
        }
        f.fog_quads = if fog_walks {
            self.fog.quads.len() as u32
        } else {
            0
        };
        f.parts = self.ambient.fx.iter().filter(|p| !p.finished).count() as u32;
        // The move-VM parts the actor passes draw through the procedural
        // sprite emitter (draw kind `+0x56 == 4`).
        f.sprite_parts = self
            .ambient
            .fx
            .iter()
            .filter(|p| !p.finished && p.state.move_substate == 4)
            .count() as u32;
        f.sprite_vm_ops = self
            .ambient
            .fx
            .iter()
            .filter(|p| {
                !p.finished
                    && p.state.move_substate == 4
                    && !legaia_engine_effects::effect_default_arm::is_default_arm(&p.state)
                    && self.part_enters_vm(p)
            })
            .map(|p| u32::from(p.last_vm_ops.max(1)))
            .sum();
        // The walk's first gate (`andi v0,v0,0xa` at `0x8001AE54`) passes
        // over a part whose `+0x10` holds `0x2` or `0x8` before its kind's
        // arm: `jagaroom`'s twelve kind-`4` parts (`+0x10 = 0x00044882`) cost
        // `61` cycles each on retail's draw walk.
        f.sprite_skipped_parts = self
            .ambient
            .fx
            .iter()
            .filter(|p| {
                !p.finished
                    && p.state.move_substate == 4
                    && p.state.flags & 0xA != 0
                    && !legaia_engine_effects::effect_default_arm::is_default_arm(&p.state)
            })
            .count() as u32;
        // The sprite arm's tail: the walk builds the part's quad, then its
        // model draw takes the near reject on the view depth the walk
        // measured (`FUN_8001ADA4`, `0x8001B160..0x8001B1DC`), and a
        // keyframe-sheet part hands each sheet to the animated renderer
        // `FUN_8001B964`. `map03_field_door_hop`'s `41` smoke parts stand
        // behind the camera for the film's first frames and cost `705` cycles
        // each on retail's walk, against `3432` drawn later in the walk.
        f.sprite_split = self.toggles.field_cost_sprite_near;
        f.mask_widget = self.presentation.fx.mask.is_some();
        if self.toggles.field_cost_counted_paths {
            f.sprite_sheets_ticked = self
                .ambient
                .fx
                .iter()
                .filter(|p| !p.finished && p.state.move_substate == 4 && p.state.move_submode == 6)
                .map(|p| p.state.keyframe_pose.len() as u32)
                .sum();
        }
        f.emitter_up = self.cutscene.element_frame.emitter_cycles.is_some();
        f.sprite_vm_split = self.toggles.field_cost_sprite_vm;
        // The same tick on a default-arm part: `uru` `P2[34]`'s emitter
        // parts run their VM on every frame (`1118..1124` cycles a tick on
        // the film state at vsync `790`), its six columns wait (`888`).
        f.default_arm_vm_split = self.toggles.field_cost_default_arm_vm;
        if f.default_arm_vm_split {
            f.default_arm_vm_ops = self
                .ambient
                .fx
                .iter()
                .filter(|p| {
                    !p.finished
                        && p.state.move_substate == 4
                        && legaia_engine_effects::effect_default_arm::is_default_arm(&p.state)
                        && self.part_enters_vm(p)
                })
                .map(|p| u32::from(p.last_vm_ops.max(1)))
                .sum();
        }
        if f.sprite_split {
            // One list for every sheet part: an overworld frame draws dozens.
            let mut poses: Vec<([i16; 3], [i16; 3])> = Vec::new();
            for p in self.ambient.fx.iter().filter(|p| {
                !p.finished
                    && p.state.move_substate == 4
                    && p.state.flags & 0xA == 0
                    && legaia_engine_effects::effect_sprite_arm::is_sprite_arm(&p.state)
            }) {
                let st = &p.state;
                let sheet = st.move_submode == 6;
                // The test the hosts' draw makes
                // (`effect_ribbon::node_near_reject_depth`), on the part's
                // origin through the camera the cull view publishes.
                let near = legaia_engine_effects::effect_ribbon::node_near_reject_depth(st)
                    .zip(gte.as_ref())
                    .is_some_and(|(floor, g)| {
                        (g.rtps([st.world_x, st.world_y, st.world_z]).mac[2] as f32) < floor
                    });
                match (sheet, near) {
                    (false, true) => f.sprite_near_parts += 1,
                    (true, true) => {
                        f.sprite_near_parts += 1;
                        f.sprite_sheet_near_parts += 1;
                    }
                    // Each sheet by the path its quad's leaf takes.
                    (true, false)
                        if self.toggles.field_cost_counted_paths
                            && self.toggles.field_cost_exact_paths
                            && st.field_42 == 0
                            && st.field_72 != 0
                            && outcome_gte.is_some() =>
                    {
                        use super::field_deco_outcomes::DecoTransform;
                        let (Some(g), Some(q)) = (
                            outcome_gte.as_ref(),
                            legaia_render_kernels::sprite_arm::sprite_arm_quad(st.field_9e, st),
                        ) else {
                            continue;
                        };
                        let at = [st.world_x, st.world_y, st.world_z].map(i32::from);
                        let turn = [st.render_24, st.render_26, st.render_28].map(|a| a as u16);
                        let mode = st.field_74 >> 24;
                        let t = if st.field_52 & 0x780 != 0 {
                            DecoTransform::facing(g, at, turn)
                        } else {
                            DecoTransform::new(g, at, turn)
                        }
                        .scaled(st.field_72)
                        .bent(bend)
                        .mode(mode)
                        .timed(f.console);
                        poses.clear();
                        poses.extend(legaia_engine_vm::move_vm::keyframe_pose_iter(st).map(|e| {
                            let b = legaia_actor_formats::player_anm::BoneTransform::decode(&e);
                            (
                                [b.t_x as i16, b.t_y as i16, b.t_z as i16],
                                [b.r_x as i16, b.r_y as i16, b.r_z as i16],
                            )
                        }));
                        let mut leaves = 0;
                        for pose in &poses {
                            let price = t.at_bone(0, pose).sprite_quad_price(
                                q.verts,
                                q.gouraud,
                                mode & 0x10 != 0,
                            );
                            leaves += (f.take_path(&price) / 10) as u32;
                        }
                        f.sprite_sheet_parts += 1;
                        f.sprite_sheets_pathed += poses.len() as u32;
                        f.sprite_sheet_path_cycles += super::field_frame_units::sheet_part_cycles(
                            st,
                            poses.iter().map(|p| p.1),
                            leaves,
                            f.overworld,
                        );
                        f.sprite_sheet_pathed_parts += 1;
                    }
                    (true, false) => {
                        f.sprite_sheet_parts += 1;
                        f.sprite_sheets += st.keyframe_pose.len() as u32;
                    }
                    (false, false) => {
                        f.sprite_scaled_parts += u32::from(st.field_72 != 0x1000);
                        if let Some(g) = outcome_gte.as_ref()
                            && let Some(q) =
                                legaia_render_kernels::sprite_arm::sprite_arm_quad(st.field_9e, st)
                        {
                            use super::field_deco_outcomes::DecoTransform;
                            let at = [st.world_x, st.world_y, st.world_z].map(i32::from);
                            let turn = [st.render_24, st.render_26, st.render_28].map(|a| a as u16);
                            let t = if st.field_52 & 0x780 != 0 {
                                DecoTransform::facing(g, at, turn)
                            } else {
                                DecoTransform::new(g, at, turn)
                            }
                            .scaled(st.field_72)
                            .bent(bend);
                            let probe = actor_box_probe(
                                g,
                                [st.world_x, st.world_y, st.world_z],
                                super::field_frame_units::SPAWNED_PART_RADIUS,
                            );
                            if self.toggles.field_cost_counted_paths {
                                let mode = st.field_74 >> 24;
                                let leaf = t.mode(mode).timed(f.console).sprite_quad_price(
                                    q.verts,
                                    q.gouraud,
                                    mode & 0x10 != 0,
                                );
                                f.actor_extra_cycles +=
                                    super::field_frame_units::facing_cycles(st.field_52)
                                        - super::field_frame_units::STATIC_ARM_FACING_CYCLES as i32;
                                f.sprite_pathed_parts += 1;
                                f.sprite_path_cycles +=
                                    super::field_frame_units::sprite_path_cycles(
                                        probe,
                                        (f.take_path(&leaf) / 10) as u32,
                                    );
                            } else {
                                // A probe that misses costs about what the
                                // dropped quad saves, so such a part stays
                                // on the drawn mean.
                                f.sprite_off_parts +=
                                    u32::from(probe.0 && t.quad_off_screen(q.verts));
                            }
                        }
                    }
                }
            }
        }
        // The walk's first gate passes over a static-mesh part as it does a
        // sprite part (`andi v0,v0,0xa` at `0x8001AE54`): `kor5` `P2[3]`'s
        // model-45 part draws its `128` primitives at the film's seat
        // (`+0x10 = 0x08044880`, `28954` cycles) and by vsync `2800` reads
        // `0x08044882` and costs its `61`-cycle entry.
        for p in self
            .ambient
            .fx
            .iter()
            .filter(|p| !p.finished && p.state.move_substate == 5 && p.state.flags & 0xA == 0)
        {
            let pack_slot = super::ambient::pack_slot_of_model_sel(p.model_sel);
            let Some(m) = pack_slot.and_then(|i| table.part_meshes.get(i)) else {
                continue;
            };
            // The near reject ahead of the model draw, on the part's origin:
            // `juui1_vortex`'s floor tiles behind the camera cost `120`
            // cycles each where a drawn one costs `18480..24773`.
            if legaia_engine_effects::effect_ribbon::node_near_reject_depth(&p.state)
                .zip(gte.as_ref())
                .is_some_and(|(floor, g)| {
                    let st = &p.state;
                    (g.rtps([st.world_x, st.world_y, st.world_z]).mac[2] as f32) < floor
                })
            {
                f.mesh_near_parts += 1;
                continue;
            }
            // The static arm again, its primitives by their leaves.
            if self.toggles.field_cost_counted_paths
                && self.toggles.field_cost_exact_paths
                && let Some(g) = outcome_gte.as_ref()
                && let Some(geom) = pack_slot.and_then(|i| table.part_geoms.get(i))
            {
                use super::field_deco_outcomes::{DecoTransform, price_decoration};
                use super::field_frame_units::{
                    SPAWNED_PART_RADIUS, mesh_part_draw_cycles, placed_static_arm_cycles,
                };
                let st = &p.state;
                let at = [st.world_x, st.world_y, st.world_z];
                let turn = [st.render_24, st.render_26, st.render_28].map(|a| a as u16);
                let mode = st.field_74 >> 24;
                let t = if st.field_52 & 0x780 != 0 {
                    DecoTransform::facing(g, at.map(i32::from), turn)
                } else {
                    DecoTransform::new(g, at.map(i32::from), turn)
                }
                .scaled(st.field_72)
                .mode(mode)
                .bent(bend)
                .timed(f.console);
                let price = price_decoration(
                    geom,
                    &t,
                    mode != 0,
                    mode & 0x40 != 0,
                    Some(mode & 0x10 != 0),
                    &mut scratch,
                );
                f.mesh_part_path_cycles += placed_static_arm_cycles(
                    actor_box_probe(g, at, SPAWNED_PART_RADIUS),
                    st.field_72,
                    st.field_52,
                ) + mesh_part_draw_cycles(m, mode != 0)
                    + (f.take_path(&price) / 10) as u32;
                f.mesh_part_paths += u32::from(m.objects);
                continue;
            }
            f.mesh_parts += 1;
            f.mesh_part_objects += u32::from(m.objects);
            f.mesh_part_groups += u32::from(m.groups);
            // `kor5` `P2[3]`'s model-45 part (`+0x74 = 0x40905010`) runs
            // `28954` cycles at the film's seat on retail's walk: its `32`
            // kind-`18` and `96` kind-`19` quads at the depth-cued leaves'
            // figures, where the opaque ones read `22289`.
            let bank = if p.state.field_74 & 0xFF00_0000 != 0 {
                &mut f.mesh_part_cued_kinds
            } else {
                &mut f.mesh_part_kinds
            };
            for (k, n) in bank.iter_mut().zip(m.kinds) {
                *k += u32::from(n);
            }
        }
        let mut packets: Vec<super::field_deco_outcomes::DecoPrim> = Vec::new();
        for p in self.ambient.fx.iter().filter(|p| {
            !p.finished && legaia_engine_effects::effect_default_arm::is_default_arm(&p.state)
        }) {
            let (built, columns, textured) =
                legaia_engine_effects::effect_default_arm::default_arm_decoded(&p.state);
            let n = built.packets.len() as u32;
            f.default_arm_parts += 1;
            let shape3 = (p.state.field_9e >> 3) & 0xF == 3;
            // The tail's near reject runs after the build (`jal 0x80028158`
            // at `0x8001B158`, then `0x8001B1A8..0x8001B1DC`), on the same
            // test the sprite arm takes: `ropeway` `P2[31]`'s two rings behind
            // the camera at vsync `3226` (view depth `-7505`, `24` and `36`
            // packets) cost `8005` and `11497` cycles on retail's walk, the
            // build and the entry, where a drawn ring's `32` cost `22334`.
            let near = f.sprite_split
                && legaia_engine_effects::effect_ribbon::node_near_reject_depth(&p.state)
                    .zip(gte.as_ref())
                    .is_some_and(|(floor, g)| {
                        let st = &p.state;
                        (g.rtps([st.world_x, st.world_y, st.world_z]).mac[2] as f32) < floor
                    });
            // Each packet by the path its leaf takes, where the draw is the
            // plain dispatcher's: a ring whose quads the screen or the near
            // floor drops costs a third of a linked one's leaves.
            if !near
                && self.toggles.field_cost_counted_paths
                && self.toggles.field_cost_exact_paths
                && self.toggles.field_cost_static_arm_paths
                && self.toggles.field_cost_default_arm_paths
                && let Some(g) = outcome_gte.as_ref()
                && let Some((mode, packed, _)) =
                    legaia_engine_effects::effect_default_arm::call_args(&p.state)
                && p.state.field_42 == 0
                && legaia_engine_effects::part_shatter::part_shatter_word(&p.state) == 0
                && p.state.field_74 & 0x2000_0000 == 0
            {
                use super::field_deco_outcomes::{DecoPrim, DecoTransform, price_prims};
                use super::field_frame_units as units;
                let st = &p.state;
                let at = [st.world_x, st.world_y, st.world_z];
                let turn = [st.render_24, st.render_26, st.render_28].map(|a| a as u16);
                let word = st.field_74 >> 24;
                let t = if st.field_52 & 0x780 != 0 {
                    DecoTransform::facing(g, at.map(i32::from), turn)
                } else {
                    DecoTransform::new(g, at.map(i32::from), turn)
                }
                .scaled(st.field_72)
                .mode(word)
                .bent(bend)
                .timed(f.console);
                packets.clear();
                packets.extend(built.packets.iter().map(|q| DecoPrim {
                    v: q.verts.map(|i| i as u16),
                    quad: true,
                    kind: 19,
                    uv: q.uvs,
                    page: q.tpage,
                }));
                let price = price_prims(
                    &built.verts,
                    &packets,
                    &t,
                    word != 0,
                    word & 0x40 != 0,
                    Some(word & 0x10 != 0),
                    &mut scratch,
                );
                f.default_arm_pathed_parts += 1;
                f.default_arm_path_cycles += units::default_arm_drawn_cycles(
                    st,
                    units::default_arm_build_cycles(mode, packed, columns, n),
                    actor_box_probe(g, at, units::SPAWNED_PART_RADIUS),
                    (f.take_path(&price) / 10) as u32,
                    f.overworld,
                );
                f.default_arm_saved_columns += if textured || columns == 0 {
                    n
                } else {
                    2 * columns
                };
                continue;
            }
            if textured {
                f.default_arm_textured_packets += n;
            }
            if shape3 {
                f.default_arm_shape3_packets += n;
            }
            f.default_arm_packets += n;
            if self.toggles.field_cost_default_arm_paths {
                f.default_arm_paths = true;
                if (p.state.field_9e >> 3) & 0xF == 2 {
                    f.default_arm_shape2_packets += n;
                }
                if !near {
                    // The column price and the shape-`3` packet price were
                    // read off parts that take the matrix already (`uru`
                    // `P2[34]`'s emitter parts read `+0x52 = 0x180`).
                    if !(!textured && columns > 0) && !shape3 && p.state.field_52 & 0x780 != 0 {
                        f.default_arm_facing_parts += 1;
                    }
                    if f.overworld {
                        f.default_arm_overworld_parts += 1;
                        f.default_arm_overworld_packets += n;
                    }
                }
            }
            if !near && !textured && columns > 0 {
                f.default_arm_column_parts += 1;
                f.default_arm_column_packets += n;
                f.default_arm_columns += columns;
                f.default_arm_column_extra_cycles +=
                    super::field_frame_units::default_arm_column_extra_cycles(
                        n,
                        columns,
                        p.state.field_74 & 0x1000_0000 != 0,
                    );
                if self.toggles.field_cost_static_arm_paths {
                    let st = &p.state;
                    f.static_arm_paths = true;
                    f.default_arm_saved_columns += 2 * columns;
                    f.default_arm_column_scaled_parts += u32::from(st.field_72 != 0x1000);
                    if st.field_52 & 0x780 != 0 {
                        f.default_arm_column_facing_parts += 1;
                        f.actor_extra_cycles +=
                            super::field_frame_units::facing_cycles(st.field_52)
                                - super::field_frame_units::STATIC_ARM_FACING_CYCLES as i32;
                    }
                    if let Some(g) = gte.as_ref() {
                        let at = [st.world_x, st.world_y, st.world_z];
                        f.default_arm_column_probe_cycles += actor_box_probe(
                            g,
                            at,
                            if self.toggles.field_cost_counted_paths {
                                super::field_frame_units::SPAWNED_PART_RADIUS
                            } else {
                                0
                            },
                        )
                        .1
                            - super::field_frame_units::ONSCREEN_PROBE_RING_CYCLES;
                    }
                }
            }
            if textured || columns == 0 {
                f.default_arm_saved_columns += n;
            } else if near {
                f.default_arm_saved_columns += 2 * columns;
            }
            if near {
                f.default_arm_near_parts += 1;
                f.default_arm_near_packets += n;
                if textured {
                    f.default_arm_near_textured_packets += n;
                }
                if shape3 {
                    f.default_arm_near_shape3_packets += n;
                }
            }
        }
        (
            f.cycler_calls,
            f.cycler_dma_uploads,
            f.cycler_texels,
            f.cycler_zero_texels,
            f.cycler_grey_texels,
            f.cycler_cycles,
        ) = self.field_cost_cycler_uploads();
        *self.field_cost_scratch.borrow_mut() = FieldCostScratch {
            projected: scratch,
            posed_verts,
            bones,
            bound_seen,
            zero_scale,
            scaled,
            live_words,
            samples,
            ground_row,
            sweep,
            ground: held_ground,
            ground_corners,
            prices,
        };
        Some(f)
    }

    /// Where the cull tested placement `slot`, now at `at`: its tick
    /// `FUN_8003BC08` calls `FUN_801D79E8` (`0x8003BC34`) ahead of the walk
    /// that moves it, so a frame priced after the tick asks for the position
    /// before the step. An actor `son_doman` walks into the window at vsync
    /// `2671` draws on the next frame. A move past a tile is a seat a script
    /// made before the actor's own tick, tested where it landed.
    ///
    /// REF: FUN_8003BC08, FUN_801D79E8
    fn npc_cull_position(&self, slot: u8, at: (i16, i16)) -> (i16, i16) {
        let near = |a: i16, b: i16| (i32::from(a) - i32::from(b)).abs() <= 0x80;
        self.npcs
            .priced_positions
            .get(&slot)
            .copied()
            .filter(|p| self.field_cost_repricing && near(p.0, at.0) && near(p.1, at.1))
            .unwrap_or(at)
    }

    /// The scripted legs `FUN_8003774C` steps on their actors' own ticks: the
    /// compass walks and walks to a tile, and the turns.
    ///
    /// REF: FUN_8003774C, FUN_8003BC08
    fn field_motion_legs(&self) -> (u32, u32) {
        let n = &self.npcs;
        let mut walks = n.glide_legs.len() + n.motions.len();
        let mut turns = n.rotate_legs.len() + n.face_legs.len();
        for tl in self
            .cutscene
            .timeline
            .iter()
            .chain(&self.field_vm.helper_contexts)
        {
            walks += tl.npc_glides.len() + usize::from(tl.player_glide.is_some());
            turns += tl.npc_faces.len() + usize::from(tl.player_face.is_some());
        }
        (walks as u32, turns as u32)
    }

    /// What the parts past their halt cost the frame's tick pass. A frame
    /// priced after its own tick finds the part its tick halted unmarked, the
    /// one its walk marked with [`HALT_SEEN_FLAG`](super::ambient::HALT_SEEN_FLAG)
    /// up, and the freed ones gone from the list.
    ///
    /// REF: FUN_8002519C, FUN_80021DF4
    fn part_halt_cycles(&self) -> u32 {
        use super::field_frame_units as units;
        let halted = self.ambient.fx.iter().filter(|p| p.finished).map(|p| {
            let marked = p.state.flags & super::ambient::HALT_SEEN_FLAG != 0;
            match (marked, self.field_cost_repricing) {
                (true, true) | (false, false) => units::PART_MARK_CYCLES,
                (true, false) => units::PART_FREE_CYCLES,
                (false, true) => units::part_halting_tick_cycles(
                    p.state.move_substate == 4,
                    p.last_vm_ops.max(1),
                ),
            }
        });
        let freed = if self.field_cost_repricing {
            self.ambient.torn_down * units::PART_FREE_CYCLES
        } else {
            0
        };
        halted.sum::<u32>() + freed
    }

    /// Whether the frame's tick runs part `p`'s move VM: its wait runs out on
    /// the frame's drain (`bgez` at `0x80022B9C`, after the decrement at the
    /// tick's head). A re-price stands behind that tick and reads what it did.
    fn part_enters_vm(&self, p: &super::ambient::AmbientPart) -> bool {
        if self.field_cost_repricing {
            return p.vm_entered;
        }
        let drain = i32::from(self.clock.frame_step.max(1))
            * legaia_engine_field::clut_cell_fx::SPEED_SCALAR as i32;
        i32::from(p.state.wait_timer) - drain < 0
    }

    /// What the player's tick adds for a walk under the pad: the sub-step
    /// loop of `FUN_801D01B0`, two units a sub-step, with one probe
    /// `FUN_801CFE4C` per held axis in each. `None` when no direction drove
    /// him on the frame's tick.
    ///
    /// The probes are priced where the player stands, for the whole walk: a
    /// run's frame step is `36` units.
    ///
    /// REF: FUN_801D01B0, FUN_801CFE4C, FUN_801CFC40
    fn field_player_walk_cycles(&self) -> Option<u32> {
        use super::field_frame_units as units;
        let walk = self.locomotion.cost_walk;
        if walk.dirs & 0xF000 == 0 || walk.units <= 0 {
            return None;
        }
        let m = &self
            .actors
            .get(usize::from(self.player_actor_slot?))?
            .move_state;
        let (x, z) = (m.world_x, m.world_z);
        let window = legaia_engine_field::contact_candidates::CULL_WINDOW;
        let mut candidates: Vec<((i32, i32), bool)> = self
            .field_moving_actor_centres()
            .map(|c| (c, true))
            .collect();
        candidates.extend(self.props.colliders.iter().filter(|c| c.solid).map(|c| {
            if c.moving_box {
                (c.live, true)
            } else {
                (c.center, false)
            }
        }));
        candidates.retain(|&((cx, cz), _)| {
            (cx - i32::from(x)).abs() < window && (cz - i32::from(z)).abs() < window
        });
        candidates.truncate(legaia_engine_field::contact_candidates::VISIBLE_ACTOR_CAP);
        let mut sub_step = units::WALK_SUB_STEP_CYCLES;
        // One direction an axis, up before down and right before left
        // (`0x801D062C..0x801D0774`).
        for axis in [[(0x1000, 2usize), (0x4000, 0)], [(0x2000, 3), (0x8000, 1)]] {
            let Some((_, dir)) = axis.into_iter().find(|&(bit, _)| walk.dirs & bit != 0) else {
                continue;
            };
            sub_step += self.wall_probe_cycles(x, z, dir);
            for &(dx, dz) in &super::config::FIELD_ACTOR_PROBES[dir] {
                let p = (i32::from(x) + i32::from(dx), i32::from(z) - i32::from(dz));
                sub_step += units::contact_probe_cycles(p, &candidates);
            }
        }
        let sub_steps = (walk.units as u32).div_ceil(2);
        let moved = if walk.moved {
            units::WALK_MOVED_CYCLES
        } else {
            0
        };
        Some(sub_steps * sub_step + moved)
    }

    /// The wall half of a probe `FUN_801CFE4C`, which leaves at the first of
    /// its three points on a wall (`0x801CFFBC`, `0x801D0098`, `0x801D0174`).
    fn wall_probe_cycles(&self, x: i16, z: i16, dir: usize) -> u32 {
        use super::field_frame_units as units;
        super::config::FIELD_WALL_PROBES[dir]
            .iter()
            .position(|&(dx, dz)| {
                self.field_tile_is_wall(x.saturating_add(dx), z.saturating_sub(dz))
            })
            .map_or(units::WALL_PROBE_CLEAR_CYCLES, |i| {
                units::WALL_PROBE_HIT_CYCLES[i]
            })
    }

    /// The CLUT-cell cyclers that upload on the tick of the frame opening
    /// now, and the texels they recolour, clear and keep grey
    /// ([`FieldFrameFeatures::cycler_calls`] and the three behind it): the arm
    /// runs `FUN_80019D50` on a part whose gate `+0x9C` already reads past `1`
    /// (the tick has not run yet, so the gate is the last tick's). The last
    /// is their cycles under
    /// [`WorldToggles::field_cost_counted_paths`](super::WorldToggles::field_cost_counted_paths).
    fn field_cost_cycler_uploads(&self) -> (u32, u32, u32, u32, u32, Option<u32>) {
        use legaia_engine_field::clut_cell_fx::hsv_upload_cycles;
        let (mut calls, mut dma, mut lit, mut zero, mut grey) = (0, 0, 0, 0, 0);
        let mut cycles = 0;
        for p in &self.ambient.fx {
            if p.finished || p.state.move_submode != 3 || p.state.field_9c < 2 {
                continue;
            }
            calls += 1;
            let d = p.state.keyframe_desc;
            // `LoadImage`'s leaf sends whole blocks of sixteen words by DMA
            // and writes what is left by hand (`0x80059C78..0x80059D9C`).
            dma += u32::from((u32::from(d[2]) * u32::from(d[3]) + 1) >> 5 != 0);
            cycles += hsv_upload_cycles(usize::from(d[2]) * usize::from(d[3])) as u32;
            match p.cycler.texels.as_ref() {
                Some(t) => {
                    lit += p.cycler.lit;
                    grey += p.cycler.grey;
                    zero += t.len() as u32 - p.cycler.lit;
                    cycles += p.cycler.cycles;
                }
                None => {
                    zero += u32::from(d[2]) * u32::from(d[3]);
                    // The routine's own `161` and `24` a clear texel.
                    cycles += 161 + 24 * u32::from(d[2]) * u32::from(d[3]);
                }
            }
        }
        let cycles = self.toggles.field_cost_counted_paths.then_some(cycles);
        (calls, dma, lit, zero, grey, cycles)
    }
}

/// The model a script re-staged onto a placement, as the frame-cost model
/// walks it: the scene-bank or player-bank mesh the live id names
/// (`World::field_npc_live_model`), its primitives through each object, and
/// its leaf-walk geometry. Built the first frame a slot draws it and kept
/// until the scene's bank or cost table is replaced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveModelCost {
    pub mesh: MeshCost,
    pub through: Vec<u16>,
    pub posed: super::field_deco_outcomes::PosedGeom,
}

impl LiveModelCost {
    /// Placement `p` drawing this mesh on the static arm: the re-stage
    /// cleared its clip, so its objects take the actor's one transform.
    pub fn as_placed(&self, p: &CostPlaced) -> CostPlaced {
        let m = &self.mesh;
        let sum = |k: &[u16], skip: usize, step: usize| -> u16 {
            let n: u32 = k
                .iter()
                .skip(skip)
                .step_by(step)
                .map(|&n| u32::from(n))
                .sum();
            n.min(u32::from(u16::MAX)) as u16
        };
        CostPlaced {
            posed: false,
            prims: sum(&m.kinds, 0, 1),
            verts: m.verts,
            // The kinds alternate triangle and quad; kinds `8..=11` are the
            // light-source rows (group flags `0x10..=0x17`).
            quads: sum(&m.kinds, 1, 2),
            lit: sum(&m.kinds[..4], 0, 1),
            mesh: *m,
            geom: None,
            posed_geom: None,
            ..*p
        }
    }
}

/// [`World::field_frame_features`]' buffers, kept on the world between
/// frames so the outcome pricing allocates nothing once they have grown:
/// the projected corners, the posed vertices, a clip's bone outputs, the
/// bind records whose first placement the walk has passed and the draw keys
/// at render scale `0` and at any other but `1.0`.
#[derive(Debug, Default, Clone)]
pub struct FieldCostScratch {
    pub projected: Vec<(i32, i32, i64)>,
    pub posed_verts: Vec<[i16; 3]>,
    pub bones: Vec<([i16; 3], [i16; 3])>,
    pub bound_seen: Vec<u16>,
    pub zero_scale: Vec<usize>,
    pub scaled: Vec<usize>,
    pub live_words: Vec<(usize, u16, u32)>,
    pub samples: Vec<u32>,
    /// A row of the overworld ground's transformed corners.
    pub ground_row: Vec<(i32, i32, i32)>,
    /// The last sweep's totals under the view they were taken in.
    pub sweep: Option<SweepCost>,
    /// The ground cells' totals under theirs.
    pub ground: Option<GroundCost>,
    /// Two rows of the ground's corners.
    pub ground_corners: Vec<Option<legaia_render_kernels::gte::Rtps>>,
    /// The models priced last.
    pub prices: super::field_deco_outcomes::PriceMemo,
}

/// What [`GroundCost`] is taken under, beside the scene's table.
#[derive(Debug, Clone, PartialEq)]
struct GroundView {
    gte: Option<legaia_render_kernels::gte::FieldGteView>,
    cells: ViewCells,
    lut: [i16; 16],
    /// Count the quads' GPU time.
    timed: bool,
    /// Count the depth-sorted cells' maximum moves.
    sort_moves: bool,
}

/// What the ground emitter does with the window's cells, held as
/// [`SweepCost`] is.
#[derive(Debug, Clone, PartialEq)]
pub struct GroundCost {
    view: GroundView,
    cells: u32,
    far_cells: u32,
    sorted_cells: u32,
    sort_moves: u32,
    gpu_units: u64,
}

impl FieldCostTable {
    /// Walk the ground window's cells under `view`.
    ///
    /// The emitter's near test (`0x801F6F60..0x801F6F6C`): after the `RTPT`
    /// of the cell's corners, a third corner (`(col, row + 1)`) nearer than
    /// `SZ 0x40` drops the cell before its quad; the depth-sorted bit then
    /// picks the far corner's sort (`0x801F6F94..`).
    fn ground_cost(
        &self,
        view: GroundView,
        corners: &mut Vec<Option<legaia_render_kernels::gte::Rtps>>,
    ) -> GroundCost {
        let (cells, lut) = (view.cells, view.lut);
        let cols = (i32::from(cells.window[2]) - i32::from(cells.window[0])).max(1);
        let rows = (i32::from(cells.window[3]) - i32::from(cells.window[1])).max(1);
        let c0 = cells.first[0];
        let r0 = (cells.first[1] - 1) & 0x7F;
        let mut out = GroundCost {
            view,
            cells: 0,
            far_cells: 0,
            sorted_cells: 0,
            sort_moves: 0,
            gpu_units: 0,
        };
        // The corners asked for so far, the row's upper line then its lower:
        // the lower one is the next row's upper.
        let width = cols as usize + 1;
        corners.clear();
        corners.resize(2 * width, None);
        for j in 0..rows {
            if j > 0 {
                corners.copy_within(width.., 0);
                corners[width..].fill(None);
            }
            for i in 0..cols {
                let (col, row) = (c0 + i, (r0 + j) & 0x7F);
                if !self.ground_at(col, row) {
                    continue;
                }
                out.cells += 1;
                let Some(g) = out.view.gte.as_ref() else {
                    continue;
                };
                let mut corner = |dc: i32, dr: i32| {
                    *corners[dr as usize * width + (i + dc) as usize].get_or_insert_with(|| {
                        let at = |v: i32| (v * 128).clamp(-0x8000, 0x7FFF) as i16;
                        let y = self.ground_height(col + dc, row + dr, &lut);
                        g.rtps([at(col + dc), y, at(r0 + j + dr)])
                    })
                };
                let third = corner(0, 1);
                if third.sz < 0x40 {
                    out.far_cells += 1;
                    continue;
                }
                if out.view.timed {
                    out.gpu_units += ground_quad_units([
                        corner(0, 0).sxy,
                        corner(1, 0).sxy,
                        third.sxy,
                        corner(1, 1).sxy,
                    ]);
                }
                if self.ground_sorted_at(col, row) {
                    out.sorted_cells += 1;
                    if out.view.sort_moves {
                        let (second, fourth) = (corner(1, 0).sz, corner(1, 1).sz);
                        out.sort_moves +=
                            u32::from(second > third.sz) + u32::from(fourth > second.max(third.sz));
                    }
                }
            }
        }
        out
    }
}

/// The decorations' leaf outcomes and the overworld ground's cells, with
/// everything they depend on beside the scene's table. A frame is priced as it
/// opens and again behind its own tick, and a standing camera draws the same
/// sweep frame after frame, so an equal view takes the totals as they are.
#[derive(Debug, Clone, PartialEq)]
pub struct SweepCost {
    view: SweepView,
    outcome_cycles_x10: u64,
    outcome_kinds: [u32; 12],
    ground_cycles: u32,
    console_delta_x10: i64,
    gpu_units: u64,
    counts: SweepCounts,
}

/// What a ground cell's quad keeps the GPU, in half CPU cycles: a flat
/// textured packet over a `32`-texel tile.
fn ground_quad_units(xy: [(i16, i16); 4]) -> u64 {
    const TILE: [[u8; 2]; 4] = [[0, 0], [31, 0], [0, 31], [31, 31]];
    super::field_deco_outcomes::gpu_packet_units(
        xy.map(|(x, y)| (i32::from(x), i32::from(y))),
        true,
        17,
        TILE,
        0,
    )
}

/// What a field frame's table keeps Mednafen's GPU past its model and ground
/// packets, in half CPU cycles: the `2048` empty bucket headers, and the
/// `320 x 224` clear sprite the table opens with.
const FIELD_TABLE_UNITS: u64 = 2 * 2048 * 10 + 18 + 320 * 224;

/// The GPU's wait over a table whose packets take `units` half CPU cycles, in
/// hblanks.
fn field_table_hblanks(units: u64) -> u16 {
    use legaia_engine_system::gpu_draw_cost::mednafen::HBLANK_CPU_CYCLES;
    let cycles = (units + FIELD_TABLE_UNITS) as f64 / 2.0;
    (cycles / HBLANK_CPU_CYCLES)
        .round()
        .clamp(0.0, 0x7FFF as f64) as u16
}

/// What [`SweepCost`] is taken under.
#[derive(Debug, Clone, PartialEq)]
struct SweepView {
    gte: legaia_render_kernels::gte::FieldGteView,
    /// The camera's angles, which a camera-facing cell leaves one of out
    /// ([`facing_cell_turn`]): other angles can make the same matrix.
    angles: [i32; 3],
    cells: legaia_engine_scene::field_view_window::ViewCells,
    bend: Option<i16>,
    exact_paths: bool,
    counted_paths: bool,
    console: bool,
    lut: [i16; 16],
    /// The ladder the cells were baked on, which [`Self::lut`] is read against.
    baked: [i16; 16],
}

/// What the decoration sweep's walk of the scene's cells counts, whatever the
/// frame: [`FieldFrameFeatures`]' fields of the same names.
#[derive(Debug, Clone, Copy, PartialEq)]
struct SweepCounts {
    draws: u32,
    draw_cycles: u32,
    prims: u32,
    verts: u32,
    quads: u32,
    lit: u32,
    groups: u32,
    group_extra: i32,
    kinds: [u32; 12],
    drop_cycles: u32,
}

/// What a field frame priced at `work` hblanks (interrupts in) costs while
/// a clip's polls load it on PCSX-Redux. The stop watch's polls take a fixed
/// share of the time
/// ([`legaia_engine_battle_loop::grounded_cost::clip_poll_share_milli`], read
/// off the battle's recordings), so the frame's own work, the interrupts of
/// the unloaded price taken out
/// ([`super::field_frame_units::frame_interrupt_in_x100`]), stretches by what
/// they leave. Each vblank the frame reaches adds its handler unstretched,
/// less the pad exchange where it lands inside a poll
/// ([`legaia_engine_battle_loop::grounded_cost::polled_blank_saving`]), the
/// first a `VSync` return short of `263` hblanks in.
///
/// Zeto's defeat, `juui1`'s vortex and `rugi`'s flight in hold `266` loaded
/// frames of `1073` to `2672` hblanks whose measured time it reads within
/// `2.1` hblanks in the mean. No floor: the battle's
/// ([`legaia_engine_battle_loop::frame_clock::XA_STREAM_FRAME_COST`],
/// `1063`) ran `retock`'s inn stay, whose loaded frames are priced `276`, at
/// `5` vsyncs where retail's run `4` (`829..879` hblanks).
pub fn field_xa_loaded_frame_cost(work: u16, recompiler: bool) -> u16 {
    use super::field_frame_units::{self as units, CostClock};
    let clock = if recompiler {
        CostClock::Recompiler
    } else {
        CostClock::Interpreter
    };
    let share = legaia_engine_battle_loop::grounded_cost::clip_poll_share_milli(recompiler);
    let total_x100 = i64::from(work) * 100;
    let own_x100 = (total_x100 - units::frame_interrupt_in_x100(total_x100, clock)).max(0);
    let saving = legaia_engine_battle_loop::grounded_cost::polled_blank_saving(share);
    let handler = units::vblank_interrupt_x100(clock)
        - saving as i64 * 10_000 / units::CYCLES_PER_HBLANK_X100;
    let mut c = units::frame_interrupt_in_x100(0, clock) + own_x100 * 1000 / (1000 - share as i64);
    let mut blank = 263 * 100 - clock.vsync_return_offset_x100();
    while c >= blank {
        c += handler;
        blank += 263 * 100;
    }
    ((c + 50) / 100).clamp(0, i64::from(u16::MAX)) as u16
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_field::camera::FieldCullView;

    /// A loaded frame takes the vblanks it spans whole: just short of the
    /// fifth it pays four, and past it five (`zeto`'s defeat, frames of
    /// `1275..1300` and `1320..1349` hblanks off `388..409` of work).
    #[test]
    fn a_loaded_frame_takes_whole_vblanks() {
        // `390` and `402` hblanks of own work, the unloaded price's
        // interrupts (one vblank) on top.
        let priced = |own: u16| field_xa_loaded_frame_cost(own + 14, true);
        assert!((1262..=1302).contains(&priced(390)), "{}", priced(390));
        assert!((1320..=1349).contains(&priced(402)), "{}", priced(402));
        // `324` runs `1073..1077`, `344` runs `1142..1145`.
        assert!((1068..=1082).contains(&priced(324)), "{}", priced(324));
        assert!((1130..=1156).contains(&priced(344)), "{}", priced(344));
    }

    /// The walk to a record op's target passes the placements, the bound
    /// objects behind them and then the placements linked back at the tail;
    /// a retired node is off the list and a missing id walks all of it.
    #[test]
    fn a_record_ops_walk_counts_the_nodes_ahead_of_its_target() {
        use legaia_engine_field::field_channels::{CONTEXT_RETIRE_BIT, FieldChannel};
        let node = |index: usize, id: u16, object_bind: bool, flags: u32| FieldChannel {
            placement_index: index,
            ctx: legaia_engine_vm::field::FieldCtx {
                script_id: id,
                flags,
                ..Default::default()
            },
            record_offset: 0,
            pc: 0,
            done: false,
            object_bind,
        };
        let channels = [
            node(1, 1, false, 0),
            node(2, 2, false, 0),
            node(3, 3, false, CONTEXT_RETIRE_BIT),
            node(4, 4, false, 0),
            node(0, 0x40, true, 0),
        ];
        let mut w = World::new();
        let at = |w: &World, id| w.actors_ahead_of(&channels, id);
        assert_eq!([at(&w, 1), at(&w, 4), at(&w, 0x40)], [0, 2, 3]);
        assert_eq!(at(&w, 0x70), 4, "no such id");
        w.npcs.tail_relinks.push(1);
        assert_eq!([at(&w, 2), at(&w, 0x40), at(&w, 1)], [0, 2, 3]);
    }

    /// A closed box keeps its rows, without the mark, on the press's own
    /// frame, its skin alone while it folds, and nothing once it is gone.
    #[test]
    fn a_folding_box_is_priced_while_it_is_drawn() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        let bytes = std::sync::Arc::new(b"\x1FHi\0\x48".to_vec());
        let mut panel = legaia_engine_dialog::dialog::OwnedDialogPanel::at_segment(bytes, 0);
        for _ in 0..200 {
            panel.tick();
        }
        let held = legaia_engine_field::inline_dialogue::HeldBox::after_press(&panel, Some(0x48));
        assert!(w.field_cost_dialog_box().is_none());
        w.dialog.close_box(&held);
        let press = w.field_cost_dialog_box().expect("the press's own frame");
        assert_eq!((press.0, press.1, press.3), (1, 2, false));
        for _ in 0..4 {
            w.dialog.step_pager_rest(2);
            assert_eq!(w.field_cost_dialog_box(), Some((0, 0, false, false, 0, 0)));
        }
        w.dialog.step_pager_rest(2);
        assert!(w.field_cost_dialog_box().is_none());
    }

    #[test]
    fn the_gates_count_what_the_view_reaches() {
        let mut w = World::new();
        let mut ground = vec![0u128; 128];
        ground[92] = 1 << 32;
        w.install_field_cost_table(Some(FieldCostTable {
            decorations: vec![
                CostCell {
                    col: 32,
                    row: 92,
                    radius: 0,
                    prims: 10,
                    verts: 12,
                    quads: 0,
                    lit: 0,
                    mesh: MeshCost::default(),
                    ..CostCell::default()
                },
                CostCell {
                    col: 100,
                    row: 10,
                    radius: 0,
                    prims: 99,
                    verts: 99,
                    quads: 0,
                    lit: 0,
                    mesh: MeshCost::default(),
                    ..CostCell::default()
                },
            ],
            placed: vec![CostPlaced {
                x: 4160,
                y: 0,
                z: 11840,
                radius: 0,
                posed: false,
                near_exempt: false,
                facing: 0,
                window: None,
                object: None,
                bind: None,
                prims: 7,
                verts: 9,
                quads: 0,
                lit: 0,
                mesh: MeshCost::default(),
                ..CostPlaced::default()
            }],
            ground,
            ground_tiers: Vec::new(),
            ground_sorted: Vec::new(),
            npc_prims: Vec::new(),
            npc_meshes: Vec::new(),
            npc_spawns: Vec::new(),
            npc_prims_through: Vec::new(),
            player: None,
            part_meshes: Vec::new(),
            part_geoms: Vec::new(),
            decoration_geoms: Vec::new(),
            prop_clips: None,
            posed_geoms: Vec::new(),
            npc_posed: Vec::new(),
            player_posed: None,
            npc_heads: Vec::new(),
            overworld: false,
        }));
        assert_eq!(w.field_frame_features(), None, "no view published");
        w.npcs.cull_view = Some(FieldCullView {
            focus_stored: [-4160, -11840],
            attr_box: [20, 77, 44, 108],
            window: [-8, -6, 8, 12],
        });
        let f = w.field_frame_features().unwrap();
        assert_eq!((f.decoration_draws, f.decoration_prims), (1, 10));
        assert_eq!((f.placed_draws, f.placed_prims), (1, 7));
        assert_eq!(f.ground_cells, 1);
        // The survivors' count an earlier scene's walk left walks nothing
        // while the particle gate is down; raised, the walk takes them.
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.fog.live = 72;
        w.fog.gate = false;
        assert_eq!(w.field_frame_features().unwrap().fog, 0);
        w.fog.gate = true;
        assert_eq!(w.field_frame_features().unwrap().fog, 72);
    }

    /// A placement model whose `+0x7A` is raised leaves the dispatcher's
    /// counts for the shatter renderer's: its objects, and its triangles and quads by leaf kind parity.
    #[test]
    fn a_shattering_model_is_priced_through_the_shatter_renderer() {
        let mut w = World::new();
        let mut kinds = [0u16; 12];
        kinds[4] = 6;
        kinds[5] = 4;
        w.install_field_cost_table(Some(FieldCostTable {
            npc_meshes: vec![MeshCost {
                objects: 2,
                verts: 30,
                groups: 4,
                kinds,
                ..Default::default()
            }],
            npc_spawns: vec![(4160, 11840)],
            ..FieldCostTable::default()
        }));
        w.npcs.positions.insert(0, (4160, 11840));
        w.npcs.cull_view = Some(town01_view());
        let plain = w.field_frame_features().unwrap();
        assert_eq!((plain.npc_models, plain.npc_objects), (1, 2));
        assert_eq!(plain.npc_shatter_objects, 0);
        w.npcs.faces.insert(0, (1, 0x100));
        let f = w.field_frame_features().unwrap();
        assert_eq!((f.npc_models, f.npc_objects, f.npc_groups), (1, 0, 0));
        assert_eq!(
            (
                f.npc_shatter_objects,
                f.npc_shatter_tris,
                f.npc_shatter_quads
            ),
            (2, 6, 4)
        );
        assert!(
            super::super::field_frame_units::derived_field_frame_cost(&f)
                > super::super::field_frame_units::derived_field_frame_cost(&plain)
        );
        w.toggles.field_cost_shatter = false;
        assert_eq!(w.field_frame_features().unwrap().npc_objects, 2);
    }

    /// A placed object under a raised `+0x7A` goes to the shatter renderer as
    /// a placement's model does (`conc3`'s generator housing).
    #[test]
    fn a_shattering_object_is_priced_through_the_shatter_renderer() {
        let mut w = World::new();
        let mut kinds = [0u16; 12];
        kinds[5] = 144;
        w.install_field_cost_table(Some(FieldCostTable {
            placed: vec![CostPlaced {
                x: 4160,
                z: 11840,
                object: Some(5),
                prims: 144,
                quads: 144,
                mesh: MeshCost {
                    objects: 3,
                    kinds,
                    ..Default::default()
                },
                ..CostPlaced::default()
            }],
            ..FieldCostTable::default()
        }));
        w.npcs.cull_view = Some(town01_view());
        w.field_vm.channels = vec![legaia_engine_field::field_channels::FieldChannel {
            placement_index: 5,
            ctx: Default::default(),
            record_offset: 0,
            pc: 0,
            done: false,
            object_bind: true,
        }];
        let plain = w.field_frame_features().unwrap();
        assert_eq!((plain.placed_draws, plain.placed_prims), (1, 144));
        assert_eq!(plain.npc_shatter_objects, 0);
        w.field_vm.channels[0].ctx.field_7a = 0x100;
        w.field_vm.channels[0].ctx.face_rotation = 1;
        let f = w.field_frame_features().unwrap();
        assert_eq!((f.placed_draws, f.placed_prims), (1, 0));
        assert_eq!((f.npc_shatter_objects, f.npc_shatter_quads), (3, 144));
        w.toggles.field_cost_shatter = false;
        assert_eq!(w.field_frame_features().unwrap().placed_prims, 144);
    }

    /// A player at render scale `0` costs its list entry only: the renderer
    /// returns at its head (`0x8001B9A0`), as a near-rejected one does.
    #[test]
    fn a_hidden_player_prices_no_model() {
        use super::super::field_frame_units::derived_field_frame_cost;
        let mesh = MeshCost {
            objects: 10,
            verts: 200,
            groups: 40,
            kinds: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 380, 0],
            ..Default::default()
        };
        let drawn = FieldFrameFeatures {
            player: Some(mesh),
            ..FieldFrameFeatures::default()
        };
        let hidden = FieldFrameFeatures {
            player_scale0: true,
            ..drawn
        };
        let rejected = FieldFrameFeatures {
            player_near_rejected: true,
            ..drawn
        };
        assert!(derived_field_frame_cost(&hidden) < derived_field_frame_cost(&drawn));
        assert_eq!(
            derived_field_frame_cost(&hidden),
            derived_field_frame_cost(&rejected)
        );
    }

    /// A placed primitive priced by its leaf outcome leaves the pooled mix
    /// for what its path costs: `275` linked kind-`17` quads at `316`
    /// cycles each cost more than the pool's `188`.
    #[test]
    fn a_placed_outcome_replaces_the_pooled_figure() {
        use super::super::field_frame_units::derived_field_frame_cost;
        let mut kinds = [0u32; 12];
        kinds[9] = 275;
        let pooled = FieldFrameFeatures {
            placed_offtest_kinds: kinds,
            ..FieldFrameFeatures::default()
        };
        let priced = FieldFrameFeatures {
            placed_offtest_outcome_kinds: kinds,
            placed_outcome_cycles_x10: 275 * 3160,
            ..pooled
        };
        let none = FieldFrameFeatures::default();
        let d =
            |f: &FieldFrameFeatures| derived_field_frame_cost(f) - derived_field_frame_cost(&none);
        // The pool prices kind 17 at `188`: the outcome adds `128` a quad.
        assert!((d(&priced) - d(&pooled) - 275 * 128 / 2146).abs() <= 2);
    }

    /// A model with a draw tint's blend up (`+0x78`, op `4C 81`) draws
    /// through the depth-cued leaves, as a colour word with a mode byte does.
    #[test]
    fn a_tinted_model_is_priced_on_the_depth_cued_leaves() {
        use legaia_engine_field::object_tint::{ActorTint, ActorTintKey};
        let mut w = World::new();
        let mut kinds = [0u16; 12];
        kinds[10] = 8;
        w.install_field_cost_table(Some(FieldCostTable {
            npc_meshes: vec![MeshCost {
                objects: 1,
                verts: 10,
                groups: 1,
                kinds,
                ..Default::default()
            }],
            npc_spawns: vec![(4160, 11840)],
            ..FieldCostTable::default()
        }));
        w.npcs.positions.insert(0, (4160, 11840));
        w.npcs.cull_view = Some(town01_view());
        let plain = w.field_frame_features().unwrap();
        assert_eq!((plain.npc_kinds[10], plain.npc_cued_kinds[10]), (8, 0));
        w.field_vm.actor_tints.insert(
            ActorTintKey::Npc(0),
            ActorTint {
                colour: 0x98_5252,
                blend: 0xBB8,
                ..ActorTint::default()
            },
        );
        let f = w.field_frame_features().unwrap();
        assert_eq!((f.npc_kinds[10], f.npc_cued_kinds[10]), (0, 8));
        w.toggles.field_cost_tint_bank = false;
        assert_eq!(w.field_frame_features().unwrap().npc_kinds[10], 8);
    }

    fn town01_view() -> FieldCullView {
        FieldCullView {
            focus_stored: [-4160, -11840],
            attr_box: [20, 77, 44, 108],
            window: [-8, -6, 8, 12],
        }
    }

    /// The steps of the first `frames` game frames of a field world with
    /// `table` installed and the model `on`.
    fn steps(table: FieldCostTable, on: bool, frames: usize) -> Vec<u8> {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.toggles.field_frame_cost = on;
        w.set_frame_step_floor(2);
        w.install_field_cost_table(Some(table));
        w.npcs.cull_view = Some(town01_view());
        let mut out = Vec::new();
        for _ in 0..frames * 6 {
            let _ = w.tick();
            w.npcs.cull_view = Some(town01_view());
            if w.clock.game_tick_fired {
                out.push(w.clock.frame_step);
            }
            if out.len() == frames {
                break;
            }
        }
        out
    }

    /// A cheap view holds the field floor; one priced past `0x1FE` runs at
    /// `3` once its cost is the ring's longest, and the model off holds the
    /// floor whatever the view.
    /// The camera globals of a retail `vahn_walks_out` capture (Mednafen):
    /// angles `(186, -170, 0)`, eye `(-2585, 3994, -380)`, stored focus
    /// `(-3940, 0, -2014)`, `H = 0x200`.
    fn vahn_camera() -> legaia_engine_camera::retail_cam::RetailCamGlobals {
        legaia_engine_camera::retail_cam::RetailCamGlobals([
            186, -170, 0, -2585, 3994, -380, -3940, 0, -2014, 0x200,
        ])
    }

    fn placed(x: i16, y: i16, z: i16, prims: u16) -> CostPlaced {
        CostPlaced {
            x,
            y,
            z,
            radius: 0,
            posed: false,
            near_exempt: false,
            facing: 0,
            window: None,
            object: None,
            bind: None,
            prims,
            verts: 0,
            quads: 0,
            lit: 0,
            mesh: MeshCost::default(),
            ..CostPlaced::default()
        }
    }

    /// An actor the walk camera would drop as too near stays in the map
    /// display's survey, which looks down from far above.
    #[test]
    fn the_map_display_measures_actors_from_its_survey_camera() {
        let mut w = World::new();
        w.npcs.cull_camera = Some(vahn_camera());
        let castle = [2880.0, -192.0, 2368.0];
        assert!(w.field_clone_near_rejected(castle));
        let mut d = legaia_engine_field::map_display::MapDisplay::enter();
        w.world_map.map_display = Some(d.clone());
        assert!(
            w.field_clone_near_rejected(castle),
            "before the survey pose"
        );
        d.camera_staged = true;
        (d.cam_x, d.cam_z) = (-2880, -2368);
        w.world_map.map_display = Some(d);
        assert!(!w.field_clone_near_rejected(castle));
    }

    #[test]
    fn the_near_reject_reads_the_walks_view_depth() {
        let g = placed_cull_gte(&vahn_camera());
        // The capture's `+0x2C..+0x34` for three placed actors.
        assert_eq!(g.rtps([1408, 0, 960]).mac, [-15632, 6813, -9999]);
        assert_eq!(g.rtps([2880, -192, 2368]).mac, [-9278, 2772, -310]);
        assert_eq!(g.rtps([4864, -192, 3208]).mac, [923, 539, 7305]);
        // The cliff section behind the eye is dropped; Vahn's house is not.
        assert!(placed_near_rejected(&placed(1408, 0, 960, 91), &g));
        assert!(!placed_near_rejected(&placed(4864, -192, 3208, 177), &g));
        // `+0x52 & 0x20` exempts it.
        let exempt = CostPlaced {
            near_exempt: true,
            facing: 0,
            ..placed(1408, 0, 960, 91)
        };
        assert!(!placed_near_rejected(&exempt, &g));
    }

    #[test]
    fn the_walk_count_drops_what_retail_never_draws() {
        let mut w = World::new();
        let listed = legaia_engine_scene::field_env::PlacedWindowKey {
            anchor: (36, 37),
            world_x: 4672,
            world_z: 4800,
        };
        let unlisted = legaia_engine_scene::field_env::PlacedWindowKey {
            anchor: (30, 44),
            world_x: 3136,
            world_z: 5696,
        };
        w.install_field_cost_table(Some(FieldCostTable {
            placed: vec![
                placed(4864, -192, 3208, 177),
                placed(1408, 0, 960, 91),
                CostPlaced {
                    window: Some(listed),
                    ..placed(4672, -128, 4800, 101)
                },
                CostPlaced {
                    window: Some(unlisted),
                    ..placed(3136, -128, 5696, 21)
                },
            ],
            ..FieldCostTable::default()
        }));
        w.npcs.cull_view = Some(FieldCullView {
            focus_stored: [-3940, -2014],
            attr_box: [0, 0, 0x7F, 0x7F],
            window: [-40, -40, 40, 40],
        });
        w.npcs.cull_camera = Some(vahn_camera());
        w.terrain.static_window.window = Some([9, 0, 45, 60]);
        w.terrain.static_window.set_drawn_for_test([listed]);
        w.toggles.field_cost_placed_walk = false;
        let f = w.field_frame_features().unwrap();
        assert_eq!((f.placed_draws, f.placed_prims), (4, 390));
        assert_eq!((f.placed_near_draws, f.placed_near_prims), (1, 91));
        assert_eq!((f.placed_unlisted_draws, f.placed_unlisted_prims), (1, 21));
        w.toggles.field_cost_placed_walk = true;
        let f = w.field_frame_features().unwrap();
        assert_eq!((f.placed_draws, f.placed_prims), (2, 278));
    }

    #[test]
    fn the_scene_cost_sets_the_step_over_the_floor() {
        let cheap = FieldCostTable::default();
        assert!(steps(cheap, true, 24).iter().all(|&x| x == 2));
        // Several thousand quads of decoration in view price a frame past 0x1FE.
        let heavy = FieldCostTable {
            decorations: (0..12)
                .map(|i| CostCell {
                    col: 30 + i,
                    row: 92,
                    radius: 0,
                    prims: 500,
                    verts: 500,
                    quads: 500,
                    lit: 0,
                    mesh: MeshCost {
                        objects: 1,
                        groups: 20,
                        kinds: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 500],
                        ..MeshCost::default()
                    },
                    ..CostCell::default()
                })
                .collect(),
            ..FieldCostTable::default()
        };
        let s = steps(heavy.clone(), true, 24);
        assert_eq!(s[0], 2, "the first frame runs on the step it opened with");
        assert!(s[1..].iter().all(|&x| x == 3), "{s:?}");
        assert!(steps(heavy, false, 24).iter().all(|&x| x == 2));
    }

    /// The opt-in field GPU step prices a frame at the larger of the model
    /// and the drawn table's GPU wait; down (the default) the drawn table
    /// changes nothing, and a scene entry forgets it.
    #[test]
    fn the_field_gpu_step_takes_the_larger_wait() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.toggles.field_frame_cost = true;
        w.install_field_cost_table(Some(FieldCostTable::default()));
        w.npcs.cull_view = Some(town01_view());
        w.price_field_frame();
        let model = w.clock.frame_cost.unwrap();
        w.note_drawn_table_cost(600);
        w.price_field_frame();
        assert_eq!(w.clock.frame_cost, Some(model), "off by default");
        w.toggles.field_gpu_cost_step = true;
        w.price_field_frame();
        assert_eq!(w.clock.frame_cost, Some(600));
        w.note_drawn_table_cost(1);
        w.price_field_frame();
        assert_eq!(w.clock.frame_cost, Some(model));
        w.note_drawn_table_cost(600);
        w.install_field_cost_table(Some(FieldCostTable::default()));
        w.price_field_frame();
        assert_eq!(w.clock.frame_cost, Some(model));
    }

    /// The readout decision a host handed the world is the scene's and the
    /// mode's: a scene install and a mode the model leaves drop it, so no
    /// frame after a scene change or a battle prices the departed panel.
    #[test]
    fn the_readout_decision_does_not_outlive_its_scene_or_mode() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.toggles.field_frame_cost = true;
        w.install_field_cost_table(Some(FieldCostTable::default()));
        w.npcs.cull_view = Some(town01_view());
        w.note_field_hud_drawn(true);
        w.install_field_cost_table(Some(FieldCostTable::default()));
        assert!(!w.field_cost_hud_drawn, "a scene install drops it");
        w.note_field_hud_drawn(true);
        w.price_field_frame();
        assert!(w.field_cost_priced);
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.release_field_frame_cost();
        assert!(!w.field_cost_hud_drawn, "leaving the priced modes drops it");
    }

    /// The ground's hold follows what moves its cells: the ladder, the camera
    /// and the window. A line past the map's last row wraps to its first.
    #[test]
    fn held_ground_cells_are_the_cells_of_their_view() {
        let mut w = World::new();
        w.install_field_cost_table(Some(FieldCostTable {
            ground: vec![0x5FFF_FFFF_FFFF_FFFF_FFFF_FFF7_FFFF_FFFF; 128],
            ground_sorted: vec![0x3333 << 24; 128],
            ground_tiers: (0..128 * 128).map(|i| (i % 7) as u8).collect(),
            ..FieldCostTable::default()
        }));
        w.toggles.field_cost_counted_paths = true;
        w.toggles.field_console_frame_cost = true;
        w.toggles.field_cd_timing = crate::world::CdTiming::Mednafen;
        w.npcs.cull_view = Some(town01_view());
        w.npcs.cull_camera = Some(vahn_camera());
        let count = |w: &World| {
            let f = w.field_frame_features().unwrap();
            let sorts = (f.ground_sorted_cells, f.ground_sort_moves);
            (f.ground_cells, f.ground_far_cells, sorts, f.gpu_units)
        };
        let same_as_fresh = |w: &World| {
            let held = count(w);
            assert_eq!(count(w), held);
            w.field_cost_scratch.borrow_mut().ground = None;
            assert_eq!(count(w), held);
            held
        };
        let first = same_as_fresh(&w);
        assert!(first.0 > 0);
        w.field_cost_scratch
            .borrow_mut()
            .ground
            .as_mut()
            .unwrap()
            .cells = 1;
        assert_eq!(count(&w).0, 1);
        w.terrain.floor_height_lut = std::array::from_fn(|i| i as i16 * -90);
        assert_eq!(same_as_fresh(&w).0, first.0);
        w.npcs.cull_camera.as_mut().unwrap().0[5] += 2600;
        same_as_fresh(&w);
        w.npcs.cull_view.as_mut().unwrap().focus_stored = [-4160, -200];
        same_as_fresh(&w);
    }

    /// A decoration cell is priced where the live ladder stands it: a door's
    /// record that lifts its rung prices as the cell baked that much higher.
    #[test]
    fn a_moved_ladder_carries_the_decorations() {
        use super::super::field_deco_outcomes::{DecoGeom, DecoPrim};
        let world = |y: i32| {
            let mut w = World::new();
            w.toggles.field_frame_cost = true;
            let mut geom = DecoGeom {
                verts: vec![[-40, 0, 0], [40, 0, 0], [0, -80, 0]],
                ..DecoGeom::default()
            };
            geom.prims.push(DecoPrim {
                v: [0, 2, 1, 0],
                quad: false,
                kind: 18,
                uv: [[0; 2]; 4],
                page: 0,
            });
            w.install_field_cost_table(Some(FieldCostTable {
                decoration_geoms: vec![std::sync::Arc::new(geom)],
                decorations: vec![CostCell {
                    col: 32,
                    row: 92,
                    floor: legaia_engine_scene::field_env::FloorAnchor {
                        corners: Some([3; 4]),
                        nibble: None,
                    },
                    pos: [32 * 128 + 64, y, 92 * 128 + 64],
                    cued: true,
                    offtest: true,
                    ..CostCell::default()
                }],
                ..FieldCostTable::default()
            }));
            w.npcs.cull_view = Some(town01_view());
            w.npcs.cull_camera = Some(vahn_camera());
            w
        };
        let price = |w: &World| {
            let f = w.field_frame_features().unwrap();
            assert_eq!(f.decoration_draws, 1);
            f.decoration_outcome_cycles_x10
        };
        let mut w = world(0);
        let at_rest = price(&w);
        w.terrain.floor_height_lut[3] = -4000;
        let lifted = price(&w);
        assert_ne!(lifted, at_rest, "off the top of the screen");
        assert_eq!(lifted, price(&world(-4000)));
    }

    /// Two sets of angles make one matrix, but a camera-facing cell that
    /// leaves the pitch out is turned differently by each: the sweep of one is
    /// not held for the other.
    #[test]
    fn a_held_sweep_is_not_another_camera_of_the_same_matrix() {
        let geom = super::super::field_deco_outcomes::DecoGeom {
            verts: vec![[-90, 0, 0], [90, 0, 0], [-90, -200, 0], [90, -200, 0]],
            prims: vec![super::super::field_deco_outcomes::DecoPrim {
                v: [0, 1, 2, 3],
                quad: true,
                kind: 17,
                uv: [[0, 0], [31, 0], [0, 31], [31, 31]],
                page: 0,
            }],
            ..Default::default()
        };
        let cell = |i: u8| CostCell {
            col: 22 + i % 20,
            row: 80 + i / 20,
            pos: [
                (22 + i32::from(i % 20)) * 128,
                0,
                (80 + i32::from(i / 20)) * 128,
            ],
            prims: 1,
            verts: 4,
            quads: 1,
            view_skip: 0x80,
            ..CostCell::default()
        };
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.toggles.field_frame_cost = true;
        w.toggles.field_cost_counted_paths = true;
        w.install_field_cost_table(Some(FieldCostTable {
            decorations: (0..200).map(cell).collect(),
            decoration_geoms: vec![std::sync::Arc::new(geom)],
            ..FieldCostTable::default()
        }));
        w.npcs.cull_view = Some(town01_view());
        let one = vahn_camera();
        let mut other = one;
        let [p, y, r] = one.angles();
        other.0[..3].copy_from_slice(&[p + 0x800, 0x800 - y, r + 0x800]);
        assert_eq!(placed_cull_gte(&one), placed_cull_gte(&other));
        w.npcs.cull_camera = Some(other);
        let fresh = w.field_frame_features().unwrap();
        w.field_cost_scratch.borrow_mut().sweep = None;
        w.npcs.cull_camera = Some(one);
        assert_ne!(w.field_frame_features().unwrap(), fresh);
        w.npcs.cull_camera = Some(other);
        assert_eq!(w.field_frame_features().unwrap(), fresh);
    }

    /// Every figure of a frame whose sweep is held is the one a fresh sweep
    /// gives, under a view, a camera and a path count that each move.
    #[test]
    fn a_held_sweep_counts_what_a_fresh_one_does() {
        let geom = super::super::field_deco_outcomes::DecoGeom {
            verts: vec![[-90, 0, 0], [90, 0, 0], [-90, -200, 0], [90, -200, 0]],
            prims: [(17, true), (16, false), (19, true)]
                .map(|(kind, quad)| super::super::field_deco_outcomes::DecoPrim {
                    v: [0, 1, 2, 3],
                    quad,
                    kind,
                    uv: [[0, 0], [31, 0], [0, 31], [31, 31]],
                    page: 0,
                })
                .to_vec(),
            ..Default::default()
        };
        let cell = |i: u8| CostCell {
            col: 22 + i % 20,
            row: 80 + i / 20,
            radius: i % 3,
            pos: [
                (22 + i32::from(i % 20)) * 128,
                0,
                (80 + i32::from(i / 20)) * 128,
            ],
            prims: 3,
            verts: 4,
            quads: 2,
            lit: u16::from(i.is_multiple_of(5)),
            view_skip: if i.is_multiple_of(7) { 0x80 } else { 0 },
            ..CostCell::default()
        };
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.toggles.field_frame_cost = true;
        w.install_field_cost_table(Some(FieldCostTable {
            decorations: (0..200).map(cell).collect(),
            decoration_geoms: vec![std::sync::Arc::new(geom)],
            ..FieldCostTable::default()
        }));
        w.npcs.cull_view = Some(town01_view());
        w.npcs.cull_camera = Some(vahn_camera());
        let mut seen = Vec::new();
        for step in 0..6 {
            match step {
                1 => w.npcs.cull_camera.as_mut().unwrap().0[5] += 900,
                2 => w.npcs.cull_view.as_mut().unwrap().focus_stored = [-3600, -11600],
                3 => w.toggles.field_cost_counted_paths ^= true,
                4 => w.toggles.field_console_frame_cost ^= true,
                5 => w.toggles.field_cost_exact_paths ^= true,
                _ => {}
            }
            let first = w.field_frame_features().unwrap();
            assert!(w.field_cost_scratch.borrow().sweep.is_some());
            assert_eq!(
                w.field_frame_features().unwrap(),
                first,
                "step {step}, held"
            );
            w.field_cost_scratch.borrow_mut().sweep = None;
            assert_eq!(
                w.field_frame_features().unwrap(),
                first,
                "step {step}, fresh"
            );
            assert!(first.decoration_draws > 0 && first.decoration_prims > 0);
            seen.push(first);
        }
        assert!(seen.windows(2).filter(|p| p[0] != p[1]).count() >= 3);
    }

    /// A frame priced again through the same view takes the last sweep's
    /// totals; a moved camera, or another floor table, prices it afresh.
    #[test]
    fn an_equal_view_holds_the_sweeps_totals() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::WorldMap;
        w.toggles.field_frame_cost = true;
        w.install_field_cost_table(Some(FieldCostTable {
            overworld: true,
            ground_tiers: (0..128 * 128).map(|i| (i % 7) as u8).collect(),
            ..FieldCostTable::default()
        }));
        w.terrain.floor_height_lut = std::array::from_fn(|i| i as i16 * -24);
        w.npcs.cull_view = Some(town01_view());
        w.npcs.cull_camera = Some(vahn_camera());
        let ground = |w: &World| w.field_frame_features().unwrap().overworld_ground_cycles;
        let fresh = |w: &World| {
            w.field_cost_scratch.borrow_mut().sweep = None;
            ground(w)
        };
        let first = ground(&w);
        assert!(first > 0);
        assert_eq!(ground(&w), first);
        // The hold is what answers: a doctored total comes back.
        let doctor = |w: &World| {
            let mut s = w.field_cost_scratch.borrow_mut();
            s.sweep.as_mut().unwrap().ground_cycles = 1;
        };
        doctor(&w);
        assert_eq!(ground(&w), 1);
        w.terrain.floor_height_lut[3] = -400;
        let raised = ground(&w);
        assert_eq!(raised, fresh(&w));
        assert_ne!(raised, 1);
        doctor(&w);
        w.npcs.cull_camera.as_mut().unwrap().0[9] += 40;
        let zoomed = ground(&w);
        assert_ne!(zoomed, 1);
        assert_eq!(zoomed, fresh(&w));
    }

    /// A note burst in a vblank the frame spans goes into its price; one in
    /// a vblank past its time, or with the knob off, does not.
    #[test]
    fn a_note_burst_lands_in_the_frame_that_spans_its_vblank() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.toggles.field_frame_cost = true;
        w.toggles.field_cost_score_notes = true;
        w.install_field_cost_table(Some(FieldCostTable::default()));
        w.npcs.cull_view = Some(town01_view());
        w.price_field_frame();
        w.clock.frame_cost = Some(489);
        w.clock.actor_vsync_accum = 1;
        w.note_score_vsync(10);
        assert_eq!(w.score_vsync_note_ons(), 0, "the count is the next tick's");
        w.score_vsync_note_ons = std::mem::take(&mut w.score_vsync_pending);
        w.charge_score_vblank();
        // The keys alone, `1.65` hblanks each: the flush lands in the next
        // vblank's calc, and the voices a trigger scans are counted apart.
        let burst = w.clock.frame_cost.unwrap();
        assert!((504..=506).contains(&burst), "{burst}");
        // The second vblank lies past a `505`-hblank frame's time.
        w.clock.actor_vsync_accum = 2;
        w.charge_score_vblank();
        assert_eq!(w.clock.frame_cost, Some(burst));
        w.toggles.field_cost_score_notes = false;
        w.clock.actor_vsync_accum = 1;
        w.charge_score_vblank();
        assert_eq!(w.clock.frame_cost, Some(burst));
    }

    /// A running fade that carries a frame past a vblank charges that
    /// vblank's interrupt and its own calc: `korb3` `P2[2]`'s frames of
    /// `494..500` hblanks read `527..535` inside the fade, eleven voices
    /// sounding.
    #[test]
    fn a_fade_carries_a_frame_over_the_vblank_it_reaches() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.toggles.field_frame_cost = true;
        w.install_field_cost_table(Some(FieldCostTable::default()));
        w.npcs.cull_view = Some(town01_view());
        w.price_field_frame();
        let mut run = |fade: u16| {
            w.clock.frame_step = 2;
            w.clock.frame_cost = Some(502);
            w.field_cost_vblanks = 1;
            w.audio.bgm_fade_vsyncs = fade;
            w.note_score_voices(11);
            w.score_vsync_note_ons = 0;
            w.score_prev_vsync_note_ons = 0;
            w.score_vsync_event_cycles = 0;
            w.delay_frame_for_opening_score();
            w.settle_frame_vblanks();
            for k in 1..=2 {
                w.clock.actor_vsync_accum = k;
                w.charge_score_vblank();
            }
            (w.clock.frame_cost.unwrap(), w.field_cost_vblanks)
        };
        assert_eq!(run(0), (502, 1));
        let (cost, n) = run(100);
        assert_eq!(n, 2);
        assert!((520..=535).contains(&cost), "{cost}");
    }

    /// A burst on the vblank a frame opens on holds the frame's end and
    /// leaves its price (the ring sample) alone: `ropeway` `P2[31]`'s
    /// twelve notes under a `505`-hblank frame at step `2` run it `3`
    /// vsyncs, and an eight-note vblank under a `494` stays two. The hold is
    /// the calc's own price with the length counted from the `VSync`
    /// return, and the fitted `3.5` hblanks a note without.
    #[test]
    fn a_burst_on_the_opening_vblank_holds_the_frame_out_of_its_sample() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.toggles.field_frame_cost = true;
        w.toggles.field_cost_score_notes = true;
        w.install_field_cost_table(Some(FieldCostTable::default()));
        w.npcs.cull_view = Some(town01_view());
        w.price_field_frame();
        w.clock.frame_step = 2;
        let open = |w: &mut World, cost: i32, notes: u8| {
            w.clock.frame_cost = Some(cost);
            w.clock.pass_wait = Some(2);
            w.score_vsync_note_ons = notes;
            w.delay_frame_for_opening_score();
            (w.clock.pass_wait, w.clock.frame_cost)
        };
        assert!(w.toggles.field_cost_wall_from_return);
        assert_eq!(open(&mut w, 505, 12), (Some(3), Some(505)));
        assert_eq!(w.field_cost_open_delay_x100 / 100, 19);
        assert_eq!(open(&mut w, 494, 8), (Some(2), Some(494)));
        assert_eq!(w.field_cost_open_delay_x100 / 100, 13);
        assert_eq!(open(&mut w, 485, 0), (Some(2), Some(485)));
        assert_eq!(
            w.field_cost_open_delay_x100, 0,
            "a quiet opening holds nothing"
        );
        // The vblank's other events come before the return too.
        w.score_vsync_event_cycles = 16 * 2_238;
        assert_eq!(open(&mut w, 494, 8), (Some(3), Some(494)));
        assert_eq!(w.field_cost_open_delay_x100 / 100, 29);
        w.score_vsync_event_cycles = 0;
        w.toggles.field_cost_wall_from_return = false;
        assert_eq!(open(&mut w, 485, 12), (Some(3), Some(485)));
        assert_eq!(open(&mut w, 481, 8), (Some(2), Some(481)));
        assert_eq!(w.field_cost_open_delay_x100 / 100, 28);
        w.toggles.field_cost_score_opening = false;
        assert_eq!(open(&mut w, 485, 12), (Some(2), Some(485)));
    }

    /// The flush writes a voice a keyed tone: the vblank before's layered
    /// tones join its note-ons in the next vblank's charge.
    #[test]
    fn the_flush_counts_the_vblank_befores_layered_tones() {
        use super::super::field_frame_units::{ScoreEvents, score_vblank_x100};
        let charge = |voices: bool| {
            let mut w = World::new();
            w.mode = legaia_engine_mode::mode::SceneMode::Field;
            w.toggles.field_frame_cost = true;
            w.toggles.field_cost_score_notes = true;
            w.toggles.field_cost_score_flush_voices = voices;
            w.install_field_cost_table(Some(FieldCostTable::default()));
            w.npcs.cull_view = Some(town01_view());
            w.price_field_frame();
            w.note_score_vsync_events(ScoreEvents {
                extra_layers: 4,
                ..ScoreEvents::default()
            });
            w.score_vsync_layers = std::mem::take(&mut w.score_vsync_layers_pending);
            w.score_prev_vsync_layers = std::mem::take(&mut w.score_vsync_layers);
            w.score_prev_vsync_note_ons = 8;
            w.score_vsync_note_ons = 0;
            w.score_vsync_event_cycles = 0;
            w.clock.frame_cost = Some(600);
            w.clock.actor_vsync_accum = 1;
            w.charge_score_vblank();
            w.clock.frame_cost.unwrap() - 600
        };
        assert_eq!(i64::from(charge(false)), score_vblank_x100(0, 8) / 100);
        assert_eq!(i64::from(charge(true)), score_vblank_x100(0, 12) / 100);
    }

    /// A frame's length counts from the `VSync` return: a price inside the
    /// return's offset of the vblank that ends its step runs a vsync longer
    /// (`514..525` at step `2`, the band retail's ring never reads).
    #[test]
    fn a_frame_past_the_vblank_from_the_return_runs_a_vsync_longer() {
        let mut w = World::new();
        assert_eq!(w.field_wall_return_offset_x100(), 1100);
        let wall = |w: &World, step: u8, cost: i32| {
            legaia_engine_vm::frame_clock::frame_wall_vsyncs(step, w.field_frame_end(cost))
        };
        assert_eq!(wall(&w, 2, 513), 2);
        assert_eq!(wall(&w, 2, 514), 3, "the vblank lands in the pacer's tail");
        assert_eq!(wall(&w, 2, 523), 3);
        assert_eq!(wall(&w, 3, 776), 3);
        assert_eq!(wall(&w, 3, 777), 4);
        assert_eq!(wall(&w, 2, 250), 2, "the step is the floor");
        w.toggles.field_cost_wall_from_return = false;
        assert_eq!(wall(&w, 2, 523), 2);
        w.toggles.field_cost_wall_from_return = true;
        w.toggles.field_cost_vsync_return = false;
        assert_eq!(wall(&w, 2, 523), 2, "only under the return's offset");
    }

    /// The first stop of an attached track takes its volume down too, and the
    /// next vblank's calc writes every record that walked; a second stop over
    /// the same attach is the stop alone.
    #[test]
    fn a_stop_walks_the_slots_volume_once_an_attach() {
        let mut w = World::new();
        w.toggles.field_frame_cost = true;
        w.toggles.field_cost_exact_paths = true;
        w.toggles.field_cost_score_flush_voices = true;
        w.score_voices = 21;
        w.note_field_bgm_stopped();
        assert_eq!(
            w.field_cost_event_cycles, 17_238,
            "`korb3` `P2[2]`'s expiry over 21 records"
        );
        assert_eq!(w.score_vsync_layers, 21);
        w.field_cost_event_cycles = 0;
        w.note_field_bgm_stopped();
        assert_eq!(w.field_cost_event_cycles, BGM_SLOT_STOP_CYCLES);
        assert_eq!(w.score_vsync_layers, 21);
        w.field_cost_event_cycles = 0;
        w.audio.bgm_replays += 1;
        w.note_field_bgm_stopped();
        assert!(w.field_cost_event_cycles > BGM_SLOT_STOP_CYCLES);
    }

    /// The poller's stage 2 closes the outgoing track, whose `VSync(0)` holds
    /// the frame a vblank, once.
    #[test]
    fn the_stage_two_close_holds_its_frame_a_vblank() {
        let run = |due: bool| {
            let mut w = World::new();
            w.toggles.field_frame_cost = true;
            w.toggles.field_cost_exact_paths = true;
            w.audio.bgm_slot_close_due = due;
            w.audio.bgm_swap.start(8);
            let mut cycles = 0;
            for _ in 0..6 {
                if w.audio.bgm_swap.kicks_next() {
                    w.field_cost_event_cycles = 0;
                    w.price_poller_pass();
                    cycles = w.field_cost_event_cycles;
                    break;
                }
                w.audio.bgm_swap.drive_pass(false);
            }
            assert!(!w.audio.bgm_slot_close_due);
            (cycles, w.field_cost_vsync_wait)
        };
        let ((quiet, held), (closing, waits)) = (run(false), run(true));
        assert!(quiet >= BGM_KICK_PASS_CYCLES);
        assert_eq!(closing - quiet, BGM_SLOT_CLOSE_CYCLES);
        assert_eq!((held, waits), (false, true));
    }

    /// A cross-fade pays its stepper's set-up call on the frame the op
    /// spawns it; a one-shot pays none.
    #[test]
    fn a_spawned_cross_fade_charges_its_set_up_to_the_frame_in_flight() {
        let mut w = World::new();
        w.toggles.field_frame_cost = true;
        let mut payload = [0u8; 14];
        w.spawn_clut_cell_fx(&payload);
        assert_eq!(
            w.field_cost_event_cycles, 0,
            "a zero frame count is the one-shot"
        );
        payload[12] = 8;
        w.spawn_clut_cell_fx(&payload);
        assert_eq!(w.field_cost_event_cycles, CLUT_CROSS_FADE_ARM_CYCLES);
        w.toggles.field_cost_clut_fade_arm = false;
        w.spawn_clut_cell_fx(&payload);
        assert_eq!(w.field_cost_event_cycles, CLUT_CROSS_FADE_ARM_CYCLES);
    }

    /// A mid-scene re-centre the frame's scripts run goes into its re-price
    /// and no later frame's, priced by the sweep's paths.
    #[test]
    fn a_recentre_prices_the_frame_its_scripts_run_it_in() {
        use legaia_engine_field::field_regions::WindowSweepPaths;
        let son = WindowSweepPaths {
            rows: 128,
            plain: 16_128,
            ..WindowSweepPaths::default()
        };
        let sweep = super::super::field_frame_units::window_sweep_cycles(&son, 0);
        assert_eq!(sweep, 131 + 128 * 31 + 16_128 * 46);
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.toggles.field_frame_cost = true;
        w.install_field_cost_table(Some(FieldCostTable::default()));
        w.npcs.cull_view = Some(town01_view());
        w.price_field_frame();
        let plain = w.clock.frame_cost.unwrap();
        w.note_field_recentre(&son, 0);
        w.reprice_field_frame_in_flight();
        let priced = w.clock.frame_cost.unwrap();
        assert!(priced - plain > 360, "{plain} -> {priced}");
        w.price_field_frame();
        assert_eq!(
            w.clock.frame_cost,
            Some(plain),
            "the next frame pays nothing"
        );
    }

    /// A frame that opens with no camera is priced off the one its own tick
    /// seats: `opurud`'s second frame, whose record sets the shot while its
    /// first palette upload runs.
    #[test]
    fn a_frame_that_opens_without_a_view_is_priced_on_the_vsync_after() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.toggles.field_frame_cost = true;
        w.install_field_cost_table(Some(FieldCostTable::default()));
        w.npcs.cull_view = Some(town01_view());
        w.price_field_frame();
        w.reprice_field_frame_in_flight();
        let plain = w.clock.frame_cost.unwrap();
        w.npcs.cull_view = None;
        w.price_field_frame();
        assert_eq!(w.clock.frame_cost, Some(plain), "nothing to price it off");
        w.field_cost_event_cycles = 2_000_000;
        w.npcs.cull_view = Some(town01_view());
        w.reprice_field_frame_in_flight();
        let priced = w.clock.frame_cost.unwrap();
        assert!(priced > plain + 900, "{plain} -> {priced}");

        // The first frame of a world no frame was priced in before.
        let mut cold = World::new();
        cold.mode = legaia_engine_mode::mode::SceneMode::Field;
        cold.toggles.field_frame_cost = true;
        cold.install_field_cost_table(Some(FieldCostTable::default()));
        cold.price_field_frame();
        assert!(!cold.field_cost_priced);
        cold.npcs.cull_view = Some(town01_view());
        cold.reprice_field_frame_in_flight();
        assert_eq!(cold.clock.frame_cost, Some(plain));
        assert!(cold.field_cost_priced);
    }

    /// Each live `4C 61` cross-fade costs its job's frame
    /// (`CLUT_CROSS_FADE_CALL_CYCLES`); a one-shot costs none.
    #[test]
    fn a_live_cross_fade_prices_its_job() {
        let price = |fades: usize, one_shot: bool| {
            let mut w = World::new();
            w.mode = legaia_engine_mode::mode::SceneMode::Field;
            w.toggles.field_frame_cost = true;
            w.install_field_cost_table(Some(FieldCostTable::default()));
            w.npcs.cull_view = Some(town01_view());
            let op = legaia_engine_field::clut_fx::ClutCellFxOp {
                a: (0, 495),
                b: (16912, 0),
                dest: (0, 478),
                frames: 64,
            };
            for _ in 0..fades {
                w.ambient.clut_fx.push(crate::world::ClutCellFx {
                    op,
                    phase: if one_shot {
                        crate::world::ClutCellFxPhase::Immediate
                    } else {
                        crate::world::ClutCellFxPhase::Pending
                    },
                    holder: None,
                });
            }
            w.price_field_frame();
            w.clock.frame_cost.unwrap()
        };
        let base = price(0, false);
        assert_eq!(price(12, true), base, "a one-shot runs no job");
        let twelve = price(12, false) - base;
        // `40908` cycles, about `19` hblanks.
        assert!((18..=21).contains(&twelve), "{twelve}");
    }

    /// A sound-source close in the frame's scripts holds the frame a vblank
    /// past its step law, and leaves its price alone.
    #[test]
    fn a_vsync_wait_holds_the_frame_one_vblank() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.toggles.field_frame_cost = true;
        w.install_field_cost_table(Some(FieldCostTable::default()));
        w.npcs.cull_view = Some(town01_view());
        w.price_field_frame();
        let cost = w.clock.frame_cost.unwrap();
        let wall = legaia_engine_vm::frame_clock::frame_wall_vsyncs(w.clock.frame_step, cost);
        w.note_field_frame_vsync_wait();
        w.reprice_field_frame_in_flight();
        assert_eq!(w.clock.frame_cost, Some(cost));
        assert_eq!(w.clock.pass_wait, Some(wall + 1));
        w.price_field_frame();
        assert!(!w.field_cost_vsync_wait, "the next frame opens without it");
    }

    /// The re-attach walks the records a score has keyed, twice: retail's
    /// calls read `24842`, `25066` and `28254` cycles.
    #[test]
    fn a_reattach_is_priced_by_the_records_it_walks() {
        for (voices, cycles) in [(16, 22_410), (18, 24_842), (18, 25_066), (21, 28_254)] {
            let c = bgm_reattach_cycles(voices);
            assert!(c.abs_diff(cycles) <= 500, "{voices}: {c} for {cycles}");
        }
    }

    /// The pass that installs a track pays for it, and a track installed with
    /// the model off (a retail-compare seed's replay) owes no later frame.
    #[test]
    fn an_install_is_paid_by_the_frame_whose_pass_runs_it() {
        let run = |model_on: bool| {
            let mut w = World::new();
            w.mode = legaia_engine_mode::mode::SceneMode::Field;
            w.install_field_cost_table(Some(FieldCostTable::default()));
            w.npcs.cull_view = Some(town01_view());
            w.toggles.field_frame_cost = model_on;
            w.set_bgm_install_cycles(400_000);
            w.audio.bgm_swap.start(1);
            let mut costs = Vec::new();
            for _ in 0..80 {
                if costs.is_empty() && w.audio.bgm_swap.installs_next() {
                    w.price_field_frame();
                    costs.push(w.clock.frame_cost);
                }
                w.step_bgm_swap_vsync();
            }
            assert!(!w.audio.bgm_swap.in_flight(), "the walk installed");
            w.toggles.field_frame_cost = true;
            // The re-attach is the frame after's, then the poller is settled.
            for _ in 0..3 {
                w.price_field_frame();
                costs.push(w.clock.frame_cost);
            }
            costs
        };
        let off = run(false);
        assert_eq!(off[0], None);
        assert_eq!(off[1], off[3], "{off:?}");
        let on = run(true);
        assert_eq!(on[3], off[3]);
        assert!(on[0].unwrap() > off[3].unwrap() + 180, "{on:?}");
    }

    /// The second slot's walk on the frame's price: the kick, the sector
    /// interrupts of its read and the bank's install, each on its own frames
    /// (`uru` `P2[29]`'s request of `2055`: `12` hblanks at the kick, `9` a
    /// frame under the sectors, `34` at the install).
    #[test]
    fn a_second_slot_load_is_priced_through_its_walk() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.toggles.field_frame_cost = true;
        w.toggles.field_battle_prestage = false;
        w.install_field_cost_table(Some(FieldCostTable::default()));
        w.npcs.cull_view = Some(town01_view());
        w.price_field_frame();
        let quiet = w.clock.frame_cost.unwrap();
        assert!(w.request_side_band(2055));
        let owed = w.take_side_band_install_price_owed().unwrap();
        assert_eq!((owed.request, owed.slot), (2055, 3));
        w.set_side_band_install_cycles(68_908);
        w.clock.game_tick_live = true;
        let mut costs = Vec::new();
        for v in 0..80 {
            w.tick_bgm_swap(1);
            w.clock.game_tick_fired = v % 2 == 0;
            if w.clock.game_tick_fired {
                w.price_field_frame();
                costs.push(w.clock.frame_cost.unwrap() - quiet);
            }
            w.tick_side_band_load(1);
        }
        let kick = costs.iter().position(|&c| c > 0).unwrap();
        assert_eq!(kick, 2, "stages 0 and 1 cost nothing: {costs:?}");
        assert!((7..=13).contains(&costs[kick]), "{costs:?}");
        assert_eq!(costs[kick + 3], 0, "the drive seeks: {costs:?}");
        assert!(costs[kick + 10] > 0, "the sectors: {costs:?}");
        let install = costs.iter().position(|&c| c > 25).unwrap();
        assert_eq!(costs[install], 32, "{costs:?}");
        assert!(costs[install + 1..].iter().all(|&c| c == 0), "{costs:?}");
    }

    /// A field init runs a read in flight to its end: the next scene's frames
    /// carry none of its sectors.
    #[test]
    fn a_field_init_ends_the_read_it_lands() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.toggles.field_frame_cost = true;
        w.toggles.field_battle_prestage = false;
        w.install_field_cost_table(Some(FieldCostTable::default()));
        w.npcs.cull_view = Some(town01_view());
        w.price_field_frame();
        let quiet = w.clock.frame_cost;
        for init in [
            World::release_field_init_voices,
            World::open_battle_return_field_init,
        ] {
            w.audio.poller_read = Some((World::BGM_SWAP_READ_SECTORS, 20));
            w.price_field_frame();
            assert!(w.clock.frame_cost > quiet, "the sectors");
            init(&mut w);
            w.price_field_frame();
            assert_eq!(w.clock.frame_cost, quiet);
        }
    }

    /// The derived per-unit table prices the frame under its toggle (the
    /// default); down, the fitted weights do.
    #[test]
    fn the_toggle_picks_the_derived_or_fitted_model() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.toggles.field_frame_cost = true;
        assert!(w.toggles.derived_frame_cost, "on by default");
        w.toggles.derived_frame_cost = false;
        w.install_field_cost_table(Some(FieldCostTable::default()));
        w.npcs.cull_view = Some(town01_view());
        w.price_field_frame();
        let f = w.field_frame_features().unwrap();
        assert_eq!(w.clock.frame_cost, Some(field_frame_cost(&f)));
        w.toggles.derived_frame_cost = true;
        w.price_field_frame();
        assert_eq!(
            w.clock.frame_cost,
            Some(super::super::field_frame_units::derived_field_frame_cost(
                &f
            ))
        );
        assert_ne!(field_frame_cost(&f), w.clock.frame_cost.unwrap());
    }

    /// Leaving the field for a mode the model does not price drops its price
    /// and empties the ring, as the mode transition `FUN_80016230` zeroes it.
    #[test]
    fn a_mode_change_drops_the_price_and_empties_the_ring() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.toggles.field_frame_cost = true;
        w.set_frame_step_floor(2);
        w.install_field_cost_table(Some(FieldCostTable::default()));
        w.npcs.cull_view = Some(town01_view());
        for _ in 0..8 {
            let _ = w.tick();
        }
        assert!(w.clock.frame_cost.is_some());
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.release_field_frame_cost();
        assert_eq!(w.clock.frame_cost, None);
        assert_eq!(
            w.clock.frame_step_telemetry,
            legaia_engine_vm::actor_tick::FrameStepTelemetry::new()
        );
    }

    /// The model is not capped at the ring's clamp: `concend`'s view (a
    /// `2704`-cell ground and a `4900`-cell loop span, two NPCs) prices past
    /// the `0x2D0` rung, so the pacer steps it at `4` as retail does on every
    /// frame of its film, while `son`'s (retail `613`, step `3`) prices past
    /// `0x1FE` and `retona_field_card_boot`'s (retail `454`, step `2`) stays
    /// under it.
    #[test]
    fn concend_prices_past_the_spike_rung_and_son_runs_at_three() {
        let concend = FieldFrameFeatures {
            decoration_prims: 24,
            decoration_loop_cells: 4900,
            ground_cells: 2704,
            npcs: 2,
            ..FieldFrameFeatures::default()
        };
        assert!(field_frame_cost(&concend) > 0x2D0);
        let son = FieldFrameFeatures {
            decoration_prims: 2480,
            decoration_loop_cells: 2173,
            npcs: 6,
            parts: 1,
            ..FieldFrameFeatures::default()
        };
        assert!((0x1FF..0x2D0).contains(&field_frame_cost(&son)));
        let retona = FieldFrameFeatures {
            decoration_prims: 2649,
            decoration_loop_cells: 2244,
            ground_cells: 205,
            placed_prims: 43,
            npcs: 2,
            fog: 27,
            fog_quads: 45,
            ..FieldFrameFeatures::default()
        };
        assert!(field_frame_cost(&retona) <= 0x1FE);
        assert_eq!(
            field_frame_cost(&FieldFrameFeatures::default()),
            FIELD_FRAME_BASE_COST as i32
        );
        let mut t = legaia_engine_vm::actor_tick::FrameStepTelemetry::new();
        let step = t
            .resolve(field_frame_cost(&concend), true, 2)
            .vsyncs_per_tick();
        assert_eq!(step, 4);
    }
}
