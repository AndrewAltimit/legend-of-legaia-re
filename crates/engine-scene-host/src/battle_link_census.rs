//! What a battle frame links into its ordering table, counted from world
//! state alone.
//!
//! Retail's battle pass sends every primitive of every drawn object through
//! the dispatcher `FUN_80043390`, whose per-group handlers transform, cull and
//! link each one, so a frame's CPU work follows the polygons it links
//! (`docs/subsystems/battle-stage-camera/frame-step.md`, "a frame's work is what it
//! links"). The frame-cost model prices from that count
//! (`World::note_linked_polys`). This module counts it with no renderer: the
//! geometry is the disc's (the stage TMD, each body's TMD), built once a
//! fight by the scene host ([`BattleLinkGeometry`]), and everything that
//! moves - the camera, each body's placement and pose, which objects it draws,
//! the grid's cell culls - is read off the [`World`] through the kernels the
//! play hosts draw with. Every host that ticks a `SceneHost` - the native
//! window, a headless session, the play page - counts the same number.
//!
//! The per-primitive rules are the dispatcher's:
//!
//! - **Near reject.** A primitive whose `OTZ` (mean corner `SZ` over the
//!   battle's ordering-table shift `2`) is under the floor `0x10` is not
//!   linked ([`BATTLE_NEAR_SZ`]); one with a corner behind the eye is not
//!   either.
//! - **Winding.** A single-sided draw word drops a back-facing primitive
//!   (`NCLIP` over corners `0..=2`), a double-sided one keeps both.
//! - **The ground grid** links four `POLY_GT4` a visible cell
//!   ([`legaia_engine_battle_vm::battle_ground_grid::grid_walk`]).
//!
//! What is not counted: the effect parts and billboards, and the 2D layers
//! (the HUD, the menus, the readouts). Those reach the frame cost through its
//! fitted base.
//!
//! REF: FUN_80043390, FUN_80048A08, FUN_8001ADA4, FUN_801D02C0

use std::sync::Arc;

use crate::leaf_walks;
use glam::{Mat3, Mat4, Vec3};
use legaia_engine_battle_loop::derived_cost::{DerivedUnits, PrimTally};
use legaia_engine_battle_loop::grounded_cost::LeafPath;
use legaia_engine_core::world::World;
use legaia_engine_system::gpu_draw_cost::{
    Faces, GHOST_BUCKETS, LinkedPacket, PolyKind, TexWords, link_bucket,
};
use legaia_render_kernels::shatter::{SweepFrame, bone_sweep_frame};

/// The `SZ` a primitive's corner mean must reach to be linked in battle: the
/// near floor `0x10` (`0x1F80037E`) on `OTZ = mean SZ >> 2`.
pub const BATTLE_NEAR_SZ: f32 = 64.0;

/// One primitive of a census mesh: its corners into the object's vertices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LinkPrim {
    pub(crate) v: [u16; 4],
    pub(crate) quad: bool,
    /// The dispatcher's primitive kind (the group flags `>> 1`), which picks
    /// the leaf and so its cull rules ([`RetailLeaf`]).
    pub(crate) kind: u8,
    /// What the GPU draws of it once linked ([`LinkedPacket`]).
    pub(crate) gpu: PrimGpu,
}

impl LinkPrim {
    /// A packet with a colour a corner and a texture (kinds `18` and `19`),
    /// whose corners the table and shatter renderers cue one by one.
    pub(crate) fn cued(&self) -> bool {
        self.gpu.gouraud && self.gpu.textured
    }
}

/// A census primitive's packet as the GPU prices it: the group's packet
/// shape and ABE, the prim's page, palette and UVs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct PrimGpu {
    pub(crate) textured: bool,
    gouraud: bool,
    abe: bool,
    pub(crate) tsb: u16,
    cba: u16,
    uv: [[u8; 2]; 4],
}

impl PrimGpu {
    fn of(p: &legaia_tmd::legaia_prims::Prim, g: &legaia_tmd::legaia_prims::GroupHeader) -> Self {
        let shape = legaia_tmd::descriptor::Descriptor::for_flags(g.flags).map(|d| d.packet_shape);
        let mut uv = [[0u8; 2]; 4];
        for (o, &(u, v)) in uv.iter_mut().zip(p.uvs.iter()) {
            *o = [u, v];
        }
        Self {
            textured: shape.is_some_and(|s| s.is_textured()),
            gouraud: shape.is_some_and(|s| s.is_gouraud()),
            abe: g.abe(),
            tsb: p.tsb,
            cba: p.cba,
            uv,
        }
    }
}

/// One TMD object's vertices and primitives.
#[derive(Debug, Clone, Default)]
pub struct LinkObject {
    /// What [`HeldTally`] knows this object's geometry by: unique to each
    /// object read off a TMD, `0` for one whose vertices were staged since,
    /// which is counted afresh every time.
    id: u64,
    pub(crate) verts: Vec<[f32; 3]>,
    pub(crate) prims: Vec<LinkPrim>,
    /// The object's primitive groups, each one a pass of the dispatcher's
    /// group head.
    pub(crate) groups: u32,
    /// Those of kinds 18 and 19.
    gouraud_textured_groups: u32,
    /// Whether any of its primitives carries no texture.
    untextured: bool,
}

/// A TMD's primitives, object by object, as the census walks them.
#[derive(Debug, Clone, Default)]
pub struct LinkMesh {
    pub(crate) objects: Vec<LinkObject>,
}

impl LinkMesh {
    /// Whether any primitive carries no texture.
    pub(crate) fn has_untextured(&self) -> bool {
        self.objects.iter().any(|o| o.untextured)
    }

    /// The mesh at `tmd`'s corners: a part whose morph lanes are armed hands
    /// the dispatcher the vertices `FUN_8001C604` staged, not its mesh at
    /// rest.
    ///
    /// REF: FUN_8001C604
    fn at_corners_of(&self, tmd: &legaia_tmd::Tmd) -> Self {
        let mut out = self.clone();
        for (o, m) in out.objects.iter_mut().zip(&tmd.objects) {
            o.id = 0;
            if o.verts.len() == m.vertices.len() {
                for (v, w) in o.verts.iter_mut().zip(&m.vertices) {
                    *v = [w.x, w.y, w.z].map(f32::from);
                }
            }
        }
        out
    }

    /// Every object of `tmd`, textured and untextured primitives alike (the
    /// dispatcher links both kinds).
    pub fn from_tmd(tmd: &legaia_tmd::Tmd, raw: &[u8]) -> Self {
        Self::from_objects(tmd, raw, 0..tmd.objects.len())
    }

    /// The named objects of `tmd`, in that order.
    pub fn from_objects(
        tmd: &legaia_tmd::Tmd,
        raw: &[u8],
        objects: impl IntoIterator<Item = usize>,
    ) -> Self {
        let mut out = Self::default();
        for oi in objects {
            let Some(o) = tmd.objects.get(oi) else {
                continue;
            };
            let verts = o
                .vertices
                .iter()
                .map(|v| [f32::from(v.x), f32::from(v.y), f32::from(v.z)])
                .collect::<Vec<_>>();
            let n_vert = o.header.n_vert;
            let mut prims = Vec::new();
            let mut groups = 0;
            let mut gouraud_textured_groups = 0;
            for g in legaia_tmd::legaia_prims::groups_lenient_iter(
                raw,
                o.primitives_byte_offset,
                o.primitives_byte_size,
            ) {
                groups += 1;
                let kind = (g.header.flags >> 1) as u8;
                gouraud_textured_groups += u32::from(matches!(kind, 18 | 19));
                for ref p in g.prims() {
                    let idx = p.vertex_indices();
                    if idx.iter().any(|&i| u32::from(i) >= n_vert) {
                        continue;
                    }
                    let gpu = PrimGpu::of(p, &g.header);
                    match idx.len() {
                        3 => prims.push(LinkPrim {
                            v: [idx[0], idx[1], idx[2], 0],
                            quad: false,
                            kind,
                            gpu,
                        }),
                        4 => prims.push(LinkPrim {
                            v: [idx[0], idx[1], idx[2], idx[3]],
                            quad: true,
                            kind,
                            gpu,
                        }),
                        _ => {}
                    }
                }
            }
            static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            out.objects.push(LinkObject {
                id: NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
                untextured: prims.iter().any(|p: &LinkPrim| !p.gpu.textured),
                verts,
                prims,
                groups,
                gouraud_textured_groups,
            });
        }
        out
    }

    /// The object count.
    pub fn object_count(&self) -> usize {
        self.objects.len()
    }

    /// Every primitive, whatever is drawn.
    pub fn prim_count(&self) -> usize {
        self.objects.iter().map(|o| o.prims.len()).sum()
    }
}

/// The stage's census geometry: the backdrop shell's fixed objects and the
/// slot-1 object the backdrop draw turns, with the per-stage second copy.
#[derive(Debug, Clone)]
pub struct StageLink {
    pub fixed: LinkMesh,
    pub spun: Option<LinkMesh>,
    pub second: legaia_scene_formats::battle_backdrop::SecondCopy,
}

/// What a fight's census reads off the disc, built once a fight by the scene
/// host: the stage and each seat's body.
#[derive(Debug, Clone, Default)]
pub struct BattleLinkGeometry {
    /// The battle entry serial (`World::battle.entry_serial`) it was built for.
    pub serial: u32,
    pub stage: Option<StageLink>,
    /// The backdrop's drawn objects [`Self::stage`] was built from
    /// (`SceneHost::battle_stage_object_indices`): the draw re-reads them
    /// every frame, so a fight whose backdrop drops or rebinds an object
    /// (`World::battle.backdrop_rebound`) rebuilds the stage from them.
    pub stage_objects: Option<Vec<usize>>,
    /// The two inputs besides the shell's object count that
    /// [`Self::stage_objects`] is a function of: the object-1 keep bit
    /// (`SceneHost::battle_stage_keeps_object_1`) and the slot-0 rebind
    /// (`World::battle.backdrop_rebound`). A frame whose pair matches reuses
    /// the held set without rebuilding the list or reading the stage
    /// resources, so the per-frame check allocates nothing.
    pub stage_gate: (bool, bool),
    /// Per actor slot: the body's identity key and its mesh.
    pub bodies: Vec<Option<(u32, Arc<LinkMesh>)>>,
    /// The effect-model library's meshes the parts have drawn, by pool index,
    /// each under the identity of the pool entry it was built from.
    pub parts: std::collections::HashMap<usize, (usize, Arc<LinkMesh>)>,
}

impl BattleLinkGeometry {
    /// The mesh seated at `slot` under `key`, if one is.
    pub fn body(&self, slot: usize, key: u32) -> Option<&LinkMesh> {
        match self.bodies.get(slot)? {
            Some((k, m)) if *k == key => Some(m),
            _ => None,
        }
    }
}

/// One frame's linked polygons by class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LinkCount {
    pub stage: u32,
    pub grid: u32,
    pub bodies: u32,
    pub ghosts: u32,
    /// The drawn bodies' ground shadows, [`SHADOW_COLUMNS`] packets each.
    pub shadows: u32,
    /// The effects: the summon and move-FX parts, the effect models, the
    /// draw-kind-4 nodes.
    pub effects: u32,
    /// The effect-pool sprites, one `POLY_FT4` each.
    pub sprites: u32,
    /// The swept bands the hosts draw as screen primitives: the weapon
    /// trails, the move-FX after-image streak and the cast ribbons, one
    /// packet a quad.
    pub trails: u32,
    /// The primitives the floor-clipped bodies' meshes hold: a sinking body
    /// (`+0x42` non-zero, `0x800504AC`) draws through the full-TMD renderer
    /// `FUN_8002735C` behind `FUN_8001C204` (`FUN_80048A08`'s `+0x42` arm),
    /// which transforms every primitive of each drawn object, not the
    /// dispatcher's per-primitive leaves. Its work, not a link count: left
    /// out of [`Self::total`] and priced on its own
    /// (`World::note_floor_clip_walk`).
    pub floor_clip_walk: u32,
    /// [`Self::floor_clip_walk`]'s primitives by where their posed corners
    /// stand against the floor clip (`FUN_80027F00`'s slab): every corner
    /// kept, some, none.
    pub floor_clip_fates: [u32; 3],
    /// The same frame by the units the derived pricing reads
    /// (`legaia_engine_battle_loop::derived_cost`): every primitive the
    /// dispatcher walks by topology and fate, the objects, bodies, ghosts,
    /// grid cells and kind-4 builds.
    pub units: legaia_engine_battle_loop::derived_cost::DerivedUnits,
    /// The stage's and the bodies' own tallies, for holding the census's
    /// fates against retail's (`retail-exec battle-cost --mode fates`).
    pub stage_tally: PrimTally,
    pub body_tally: PrimTally,
}

impl LinkCount {
    pub fn total(&self) -> u32 {
        self.stage
            + self.grid
            + self.bodies
            + self.ghosts
            + self.shadows
            + self.effects
            + self.sprites
            + self.trails
    }
}

/// The packets a body's ground shadow links: the 24-column disc
/// `FUN_80028158` builds in mode `1`
/// (`legaia_engine_effects::effect_default_arm::ground_shadow_mesh`).
pub const SHADOW_COLUMNS: u32 = 24;

/// Whether drawn body `i` casts its ground shadow this frame: the gate of
/// `legaia_engine_world_views::battle_draws::battle_ground_shadow`, without
/// building the disc.
fn casts_shadow(
    a: &legaia_engine_core::world::Actor,
    plan: &legaia_engine_core::world::BattleActorDrawPlan,
) -> bool {
    use legaia_engine_battle_vm::battle_actor_draw::{body_shadow_skip, shadow_plan};
    let m = &a.move_state;
    let pitch = if a.battle.render_pitch != 0 {
        a.battle.render_pitch as i16
    } else {
        m.render_24
    };
    let roll = if a.battle.render_roll != 0 {
        a.battle.render_roll as i16
    } else {
        m.render_28
    };
    shadow_plan(
        body_shadow_skip(plan.seat, false),
        plan.draw_colour,
        m.world_y,
        plan.radius,
        pitch,
        roll,
    )
    .is_some_and(|s| s.drawn)
}

/// The census's reusable buffers: one projected corner a vertex. Held by the
/// caller so a frame allocates nothing once it has grown.
#[derive(Debug, Default)]
pub struct LinkScratch {
    clip: Vec<[f32; 3]>,
    /// The clip corners as the GTE leaves them ([`tally_retail`]).
    corners: Vec<(i32, i32, i32)>,
    /// Decide each primitive by the leaves' own rules ([`tally_retail`]):
    /// under `WorldToggles::battle_derived_frame_cost` or
    /// `WorldToggles::battle_census_retail_culls`, set each count.
    retail_rules: bool,
    /// The handler bank the objects being counted run on.
    bank: LeafBank,
    /// The objects being counted go to the tessellating bank, whose quad
    /// leaf `0x80045BB4` links sixteen `GT3` a quad at its own price.
    split: bool,
    /// Each drawn body's seat and tally this count, for
    /// `LEGAIA_DIAG_CENSUS_FATES`.
    bodies: Vec<(usize, PrimTally)>,
    /// Collect the packets the objects being counted link
    /// ([`Self::packets`]), and whether their draw word blends them.
    collect: Option<bool>,
    /// The bodies' and ghosts' linked packets this count, in link order, at their GTE
    /// corners ([`battle_body_packets`]).
    packets: Vec<LinkedPacket>,
    /// Buckets the packets being collected stand behind their own: a ghost's.
    deeper: u32,
    /// The objects this count tallied, in order, and the count before it
    /// with its packets.
    tallies: Vec<HeldTally>,
    held: Vec<HeldTally>,
    held_packets: Vec<LinkedPacket>,
    /// The last ground grid walked, by its camera.
    grid: Option<(
        legaia_engine_camera::projection::BattleCamPose,
        legaia_engine_battle_vm::battle_ground_grid::GridWalk,
    )>,
}

/// Everything an object's tally is a function of.
#[derive(Debug, Clone, Copy, PartialEq)]
struct TallyKey {
    object: u64,
    bone: Option<Bone>,
    rotate: bool,
    /// The clip transform's bits.
    m: [u32; 16],
    faces: Faces,
    offscreen_reject: bool,
    retail_rules: bool,
    bank: LeafBank,
    split: bool,
    collect: Option<bool>,
    deeper: u32,
}

/// One object's tally and where its packets stand in the count that made it.
/// The game steps every two vsyncs or more and the census runs on each, so
/// most counts find the camera, the placements and the poses where the last
/// one left them.
#[derive(Debug, Clone, Copy)]
struct HeldTally {
    key: TallyKey,
    tally: PrimTally,
    packets: (usize, usize),
}

impl LinkScratch {
    /// Open a count: the last one's tallies and packets become the held ones.
    fn begin(&mut self) {
        self.bodies.clear();
        std::mem::swap(&mut self.held, &mut self.tallies);
        std::mem::swap(&mut self.held_packets, &mut self.packets);
        self.tallies.clear();
        self.packets.clear();
    }

    /// The packets the drawn bodies linked on the last count, in link
    /// order, at their GTE corners: the bodies' share of the frame's table
    /// as retail's leaves build it, every face whose `NCLIP` is zero among
    /// them. Empty unless the count ran on the leaves' own rules.
    pub fn body_packets(&self) -> &[LinkedPacket] {
        &self.packets
    }
}

/// The body key the summon creature's seat is counted under.
pub const SUMMON_BODY_KEY: u32 = 0x4000_0000;

/// The body key a seat's mesh is built under: the monster id, a party
/// member's roster slot with the high bit set, or [`SUMMON_BODY_KEY`] for
/// the summon creature's seat. `None` for a seat with no body.
pub fn body_key(world: &World, slot: usize) -> Option<u32> {
    let a = world.actors.get(slot)?;
    if world.casting.summon_actor_slot.map(usize::from) == Some(slot) {
        return Some(SUMMON_BODY_KEY);
    }
    if let Some(id) = a.battle_monster_id {
        return Some(u32::from(id));
    }
    (slot < usize::from(world.party.party_count))
        .then(|| 0x8000_0000 | world.party_roster_slot(slot) as u32)
}

/// Count one object's primitives under `m` (column-major clip transform),
/// its vertices first posed by `bone` (`R v + T`, the `Rz Ry Rx` Euler
/// triple of `tmd_to_vram_mesh_posed_rot`, or a translation alone), by
/// topology and fate: the linked primitives, those the off-screen reject
/// drops, and those the near floor or the winding test drops before it.
fn tally_object(
    obj: &LinkObject,
    bone: Option<&([i16; 3], [i16; 3])>,
    rotate: bool,
    m: &[f32; 16],
    faces: Faces,
    offscreen_reject: bool,
    scratch: &mut LinkScratch,
) -> PrimTally {
    let key = TallyKey {
        object: obj.id,
        bone: bone.copied(),
        rotate,
        m: m.map(f32::to_bits),
        faces,
        offscreen_reject,
        retail_rules: scratch.retail_rules,
        bank: scratch.bank,
        split: scratch.split,
        collect: scratch.collect,
        deeper: scratch.deeper,
    };
    let from = scratch.packets.len();
    // The count before walked the same objects in the same order, but for a
    // body that came or went.
    let held = scratch
        .held
        .get(scratch.tallies.len())
        .filter(|h| obj.id != 0 && h.key == key);
    let tally = match held {
        Some(h) => {
            let (a, b) = h.packets;
            scratch
                .packets
                .extend_from_slice(&scratch.held_packets[a..b]);
            h.tally
        }
        None => {
            let t = tally_afresh(obj, bone, rotate, m, faces, offscreen_reject, scratch);
            for p in &mut scratch.packets[from..] {
                p.bucket += scratch.deeper;
            }
            t
        }
    };
    scratch.tallies.push(HeldTally {
        key,
        tally,
        packets: (from, scratch.packets.len()),
    });
    tally
}

/// [`tally_object`]'s count itself.
fn tally_afresh(
    obj: &LinkObject,
    bone: Option<&([i16; 3], [i16; 3])>,
    rotate: bool,
    m: &[f32; 16],
    faces: Faces,
    offscreen_reject: bool,
    scratch: &mut LinkScratch,
) -> PrimTally {
    const A2R: f32 = std::f32::consts::TAU / 4096.0;
    let (pos, trig) = match bone {
        Some((p, r)) if rotate => {
            let (sx, cx) = (f32::from(r[0]) * A2R).sin_cos();
            let (sy, cy) = (f32::from(r[1]) * A2R).sin_cos();
            let (sz, cz) = (f32::from(r[2]) * A2R).sin_cos();
            (p.map(f32::from), Some([cx, sx, cy, sy, cz, sz]))
        }
        Some((p, _)) => (p.map(f32::from), None),
        None => ([0.0; 3], None),
    };
    scratch.clip.clear();
    for v in &obj.verts {
        let r = match trig {
            Some([cx, sx, cy, sy, cz, sz]) => legaia_tmd::mesh::rot_zyx(*v, cx, sx, cy, sy, cz, sz),
            None => *v,
        };
        let p = [r[0] + pos[0], r[1] + pos[1], r[2] + pos[2]];
        let x = m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12];
        let y = m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13];
        let w = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15];
        scratch.clip.push([x, y, w]);
    }
    if scratch.retail_rules {
        let collect = scratch.collect.map(|semi| (&mut scratch.packets, semi));
        scratch.corners.clear();
        scratch
            .corners
            .extend(scratch.clip.iter().map(|&c| gte_corner(c)));
        return tally_retail(
            obj,
            &scratch.corners,
            faces,
            offscreen_reject,
            scratch.bank,
            scratch.split,
            LinkSinks {
                packets: collect,
                pages: None,
            },
        );
    }
    let clip = &scratch.clip;
    let mut t = PrimTally::default();
    for p in &obj.prims {
        let k = if p.quad { 4 } else { 3 };
        let mut sz = 0.0;
        let mut behind = false;
        for &i in &p.v[..k] {
            let w = clip[usize::from(i)][2];
            behind |= w <= 1e-3;
            sz += w.max(0.0);
        }
        let fate = if behind || sz < BATTLE_NEAR_SZ * k as f32 {
            t.near_culled += 1;
            t.near_tris += u32::from(!p.quad);
            Fate::Culled
        } else if offscreen_reject && {
            // The leaves' off-screen reject (`FUN_80044798` on the quad
            // leaves), called under a colour word carrying `0x40` in its top
            // byte, as the backdrop's is: every corner past one edge of the
            // frame. Retail's tables drop the backdrop's off-screen triangles
            // too.
            let mut edges = [true; 4];
            for &i in &p.v[..k] {
                let c = clip[usize::from(i)];
                let sx = (c[0] / c[2] * 0.5 + 0.5) * 320.0;
                let sy = (0.5 - c[1] / c[2] * 0.5) * 240.0;
                edges[0] &= sy < 0.0;
                edges[1] &= sy >= 240.0;
                edges[2] &= sx <= 0.0;
                edges[3] &= sx >= 320.0;
            }
            edges.iter().any(|&e| e)
        } {
            Fate::OffScreen
        } else {
            let kept = match faces {
                Faces::Both => true,
                single => {
                    let ndc = |i: u16| {
                        let c = clip[usize::from(i)];
                        [c[0] / c[2], c[1] / c[2]]
                    };
                    let side = |a: [f32; 2], b: [f32; 2], d: [f32; 2]| {
                        let cross = (b[0] - a[0]) * (d[1] - a[1]) - (d[0] - a[0]) * (b[1] - a[1]);
                        match single {
                            Faces::Ccw => cross > 0.0,
                            _ => cross < 0.0,
                        }
                    };
                    let (a, b, d) = (ndc(p.v[0]), ndc(p.v[1]), ndc(p.v[2]));
                    // A quad leaf tests both halves (`0x80045A38..0x80045A6C`).
                    side(a, b, d) || (p.quad && side(b, ndc(p.v[3]), d))
                }
            };
            if kept { Fate::Linked } else { Fate::Culled }
        };
        match (p.quad, fate) {
            (false, Fate::Linked) => t.tris_linked += 1,
            (false, Fate::OffScreen) => t.tris_off_screen += 1,
            (false, Fate::Culled) => t.tris_culled += 1,
            (true, Fate::Linked) => t.quads_linked += 1,
            (true, Fate::OffScreen) => t.quads_off_screen += 1,
            (true, Fate::Culled) => t.quads_culled += 1,
        }
    }
    t
}

/// The battle GTE's projection of a clip-space corner `[x, y, w]` (the
/// hosts' battle matrix, `psx_projection` at `H = 256`, `OFX` / `OFY`
/// `160` / `114`) the way `RTPS` / `RTPT` land it: the eye-space `IR1` /
/// `IR2` clamped to `i16`, `SZ3` clamped to `0..=0xFFFF`, the `H / SZ`
/// quotient capped at `0x1FFFF` (whenever `SZ * 2 <= H`, a corner at or
/// behind the eye among them), the screen pair truncated and clamped to
/// `-0x400..=0x3FF`.
pub(crate) fn gte_corner(c: [f32; 3]) -> (i32, i32, i32) {
    use legaia_engine_camera::projection::{GTE_H, GTE_OFY_NDC_BIAS};
    let ex = (c[0] * 160.0 / GTE_H).floor().clamp(-32768.0, 32767.0);
    let ey = (-(c[1] - GTE_OFY_NDC_BIAS * c[2]) * 120.0 / GTE_H)
        .floor()
        .clamp(-32768.0, 32767.0);
    let sz = c[2].floor().clamp(0.0, 65535.0);
    let q = if sz * 2.0 > GTE_H {
        (GTE_H * 65536.0 / sz).min(131071.0).floor()
    } else {
        131071.0
    };
    let px = |ofs: f32, ir: f32| -> i32 {
        let mac0 = ofs * 65536.0 + ir * q;
        ((mac0 / 65536.0).floor() as i32).clamp(-0x400, 0x3FF)
    };
    (px(160.0, ex), px(114.0, ey), sz as i32)
}

/// The leaf a primitive kind runs through on the battle's depth-cued banks,
/// by its cull rules (`docs/subsystems/battle-stage-camera/frame-cost-census.md`, "The
/// census").
#[derive(Clone, Copy, PartialEq, Eq)]
enum RetailLeaf {
    /// A triangle (`0x80044C14`, `0x80044FDC`, `0x800453BC`,
    /// `0x800457C4`): kept on `NCLIP >= 0`, the near test, then the
    /// off-screen test whatever the word. Kind `12` (`0x800448B0`) has no
    /// off-screen test.
    Tri { off_screen: bool },
    /// A quad of kinds `13` / `15` / `17` (`0x80044A3C`, `0x80045194`,
    /// `0x80044DC8`): kept on its first half's `NCLIP > 0` or, failing that,
    /// its second half's `< 0` (`blez` / `bgez`), the near test, then the
    /// off-screen test (none on kind `13`).
    QuadStrict { off_screen: bool },
    /// A kind-`19` quad (`0x80045584`, `0x80045988`): kept on `>= 0` or the
    /// second half's `<= 0` (`bltz` / `bgtz`), the off-screen test only under
    /// a word carrying `0x40` in its top byte, then the near test.
    QuadLoose,
}

impl RetailLeaf {
    fn of(kind: u8, quad: bool) -> Self {
        match (quad, kind) {
            (false, 12) => Self::Tri { off_screen: false },
            (false, _) => Self::Tri { off_screen: true },
            (true, 13) => Self::QuadStrict { off_screen: false },
            (true, 15 | 17) => Self::QuadStrict { off_screen: true },
            (true, _) => Self::QuadLoose,
        }
    }
}

/// Where [`tally_retail`] records the primitives it links: their packets
/// (with whether the draw word blends them) and their draw modes.
#[derive(Default)]
pub(crate) struct LinkSinks<'a> {
    pub packets: Option<(&'a mut Vec<LinkedPacket>, bool)>,
    pub pages: Option<&'a mut crate::draw_mode_walk::DrawModeWalk>,
}

/// What a leaf's loop pass costs by the way a primitive leaves it: the lines
/// of `grounded_cost::leaf_pass_cycles` (or bank 0's) for one leaf, read once
/// a run of primitives of one kind.
#[derive(Clone, Copy, Default)]
struct PassCosts {
    winding: u32,
    near: u32,
    /// Dropped by the off-screen test: fixed, and an instruction of the test.
    off: (u32, u32),
    /// Linked past the test, the same.
    tested: (u32, u32),
    /// Linked by a leaf that runs no test.
    untested: u32,
    /// Over those three, a quad its second half kept.
    half: u32,
}

impl PassCosts {
    fn of(pass: impl Fn(LeafPath, bool) -> u32) -> Self {
        let line = |at: &dyn Fn(u32) -> LeafPath| {
            let fixed = pass(at(0), false);
            (fixed, pass(at(1), false) - fixed)
        };
        let untested = pass(LeafPath::Linked { test: None }, false);
        Self {
            winding: pass(LeafPath::Winding, false),
            near: pass(LeafPath::Near, false),
            off: line(&|test| LeafPath::OffScreen { test }),
            tested: line(&|test| LeafPath::Linked { test: Some(test) }),
            untested,
            half: pass(LeafPath::Linked { test: None }, true) - untested,
        }
    }

    fn pass(&self, path: LeafPath, second_half: bool) -> u32 {
        let half = if second_half { self.half } else { 0 };
        match path {
            LeafPath::Winding => self.winding,
            LeafPath::Near => self.near,
            LeafPath::OffScreen { test } => self.off.0 + self.off.1 * test + half,
            LeafPath::Linked { test: Some(test) } => self.tested.0 + self.tested.1 * test + half,
            LeafPath::Linked { test: None } => self.untested + half,
        }
    }
}

/// One kind's leaf in a bank: how it culls, where its passes are tallied and
/// what they cost.
#[derive(Clone, Copy)]
struct LeafRun {
    kind: u8,
    quad: bool,
    leaf: RetailLeaf,
    /// The row of `PrimTally::leaves` its fates are counted on.
    tallied: Option<usize>,
    /// Its passes, `None` for a kind the table lacks.
    costs: Option<PassCosts>,
    /// The leaf bank 1 would run the kind on, where bank 2 runs another.
    bank_1: Option<PassCosts>,
}

impl LeafRun {
    fn of(kind: u8, quad: bool, bank: LeafBank) -> Self {
        use legaia_engine_battle_loop::derived_cost::leaf_row;
        use legaia_engine_battle_loop::grounded_cost::{leaf_pass_cycles, plain_leaf_pass_cycles};
        let bank2 = bank == LeafBank::Flat;
        let row = leaf_row(kind, bank2);
        // Bank 0's two leaves run on a console within a dozen cycles of what
        // the flat triangle's and the cued quad's do, which stand in there.
        let tallied = leaf_row(kind, bank2 || (bank == LeafBank::Plain && kind == 18));
        Self {
            kind,
            quad,
            leaf: RetailLeaf::of(kind, quad),
            tallied,
            costs: row.map(|row| {
                PassCosts::of(|path, half| {
                    match bank {
                        LeafBank::Plain => plain_leaf_pass_cycles(kind, path, half),
                        _ => None,
                    }
                    .unwrap_or_else(|| leaf_pass_cycles(row, path, half))
                })
            }),
            bank_1: leaf_row(kind, false)
                .filter(|&one| bank2 && Some(one) != row)
                .map(|one| PassCosts::of(|path, half| leaf_pass_cycles(one, path, half))),
        }
    }
}

/// [`tally_object`] by the leaves' own decisions on the GTE's integer
/// corners: the winding test on `NCLIP` (with a double-sided word's
/// `0x7FFFFFFF` mask, so a degenerate half still decides a strict quad),
/// the near floor on `OTZ = ZSF * sum SZ >> 12` against `0x10` (the
/// battle's shift `2`: `ZSF3 = 0x155`, `ZSF4 = 0x100`), and the off-screen
/// test `FUN_80044798` (every corner past one edge) where the leaf runs it,
/// in the leaf's order. `quad_off_screen` is the word's `0x40` bit, set on
/// the backdrop's draws. A corner at or behind the eye is not dropped as
/// such: it projects as the GTE saturates it.
///
/// Every corner is one [`gte_corner`] (or `RTPS`) lands: a screen pair in
/// `-0x400..=0x3FF` and an `SZ` in `0..=0xFFFF`, so the products fit `i32`.
pub(crate) fn tally_retail(
    obj: &LinkObject,
    corners: &[(i32, i32, i32)],
    faces: Faces,
    quad_off_screen: bool,
    bank: LeafBank,
    split: bool,
    mut sinks: LinkSinks,
) -> PrimTally {
    use legaia_engine_battle_loop::grounded_cost::{off_screen_test, split_quad_pass_cycles};
    let bank2 = bank == LeafBank::Flat;
    let mut t = PrimTally {
        groups: obj.groups,
        // The tessellating bank's leaf (`0x80045BB4`) stands clear of the
        // dispatcher's lines, as bank 0's and bank 2's do.
        evicting_groups: if bank != LeafBank::Cued || split {
            0
        } else {
            obj.gouraud_textured_groups
        },
        ..Default::default()
    };
    // The census's winding sign against retail's: `Faces::Ccw` keeps a
    // counter-clockwise turn in NDC (y up), which is a negative `NCLIP` on
    // the screen (y down).
    let (sign, mask) = match faces {
        Faces::Both => (1i32, 0x7FFF_FFFFi32),
        Faces::Ccw => (-1, -1),
        Faces::Cw => (1, -1),
    };
    let nclip = |a: (i32, i32, i32), b: (i32, i32, i32), c: (i32, i32, i32)| -> i32 {
        (sign * ((b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1))) & mask
    };
    // The primitives of a topology by fate: linked, off screen, culled.
    let mut fates = [[0u32; 3]; 2];
    let mut run: Option<LeafRun> = None;
    for p in &obj.prims {
        let run = match run {
            Some(r) if r.kind == p.kind && r.quad == p.quad => r,
            _ => *run.insert(LeafRun::of(p.kind, p.quad, bank)),
        };
        let at = |i: usize| corners[usize::from(p.v[i])];
        let (c0, c1, c2) = (at(0), at(1), at(2));
        let c3 = if p.quad { at(3) } else { c2 };
        let first = nclip(c0, c1, c2);
        // A quad whose first half fails runs the second half's test.
        let (faced, second_half) = match run.leaf {
            RetailLeaf::Tri { .. } => (first >= 0, false),
            RetailLeaf::QuadStrict { .. } if first > 0 => (true, false),
            RetailLeaf::QuadStrict { .. } => (nclip(c1, c2, c3) < 0, true),
            RetailLeaf::QuadLoose if first >= 0 => (true, false),
            RetailLeaf::QuadLoose => (nclip(c1, c2, c3) <= 0, true),
        };
        // The corners' `SZ` together, and the `OTZ` the leaf sorts by.
        let depth = || {
            let sum = c0.2 + c1.2 + c2.2 + if p.quad { c3.2 } else { 0 };
            (sum, (if p.quad { 0x100 } else { 0x155 } * sum) >> 12)
        };
        // The off-screen test on the corners in the order it reads them: a
        // quad's four as the leaf projects them, a triangle's last (`mfc2
        // s3,0x7000`) ahead of its three.
        let off = || {
            let xy = |c: (i32, i32, i32)| (c.0, c.1);
            off_screen_test(if p.quad {
                [xy(c0), xy(c1), xy(c2), xy(c3)]
            } else {
                [xy(c2), xy(c0), xy(c1), xy(c2)]
            })
        };
        let (fate, path) = if !faced {
            (Fate::Culled, LeafPath::Winding)
        } else {
            let (tests, test_first) = match run.leaf {
                RetailLeaf::QuadLoose => (quad_off_screen, true),
                RetailLeaf::Tri { off_screen } | RetailLeaf::QuadStrict { off_screen } => {
                    (off_screen, false)
                }
            };
            let near = depth().1 < 0x10;
            match (tests && (test_first || !near)).then(off) {
                Some((true, test)) => (Fate::OffScreen, LeafPath::OffScreen { test }),
                _ if near => {
                    t.near_culled += 1;
                    t.near_tris += u32::from(!p.quad);
                    (Fate::Culled, LeafPath::Near)
                }
                tested => (
                    Fate::Linked,
                    LeafPath::Linked {
                        test: tested.map(|x| x.1),
                    },
                ),
            }
        };
        if split && p.quad {
            // The leaf's own rejects, the first half's winding and the
            // off-screen test whatever the word, price the quad; the tally
            // keeps the kind-19 reading of it.
            let dropped = first < 0 || off().0;
            t.path_cycles += split_quad_pass_cycles(dropped);
            t.split_quads += u32::from(!dropped);
        } else if let Some(costs) = &run.costs {
            let half = second_half && !matches!(path, LeafPath::Winding | LeafPath::Near);
            let pass = costs.pass(path, half);
            t.path_cycles += pass;
            // The same pass on bank 1's leaf, which the kind would run there.
            if let Some(one) = &run.bank_1 {
                t.bank2_saved_cycles += one.pass(path, half).saturating_sub(pass);
            }
        }
        if let (Fate::Linked, Some((out, semi))) = (fate, sinks.packets.as_mut()) {
            out.push(LinkedPacket {
                bucket: link_bucket(i64::from(depth().0), p.quad),
                ..linked_packet(p, &[c0, c1, c2, c3], bank2, *semi)
            });
        }
        if let Some(w) = sinks.pages.as_mut() {
            let link = || {
                let far = c0.2.max(c1.2).max(c2.2).max(c3.2);
                (i64::from(depth().1), far)
            };
            match (fate, p.gpu.textured) {
                (Fate::Linked, true) => {
                    let (otz, far) = link();
                    w.link(otz, far, p.gpu.tsb);
                }
                (_, true) => {}
                (Fate::Linked, false) => w.untextured(Some(link())),
                (_, false) => w.untextured(None),
            }
        }
        if let Some(row) = run.tallied {
            t.leaves[row][fate as usize] += 1;
        }
        fates[usize::from(p.quad)][fate as usize] += 1;
    }
    [t.tris_linked, t.tris_off_screen, t.tris_culled] = fates[0];
    [t.quads_linked, t.quads_off_screen, t.quads_culled] = fates[1];
    t
}

/// The packet a linked census primitive puts in the table: its GTE corners,
/// the group's shape (bank 2's leaves write flat packets) and the group's
/// ABE or the body's draw word's.
fn linked_packet(p: &LinkPrim, c: &[(i32, i32, i32); 4], bank2: bool, semi: bool) -> LinkedPacket {
    let g = &p.gpu;
    LinkedPacket {
        xy: c.map(|v| [v.0, v.1]),
        uv: g.uv,
        kind: PolyKind {
            quad: p.quad,
            shaded: g.gouraud && !bank2,
            textured: g.textured,
            semi: g.abe || semi,
        },
        tex: g.textured.then_some(TexWords {
            tsb: g.tsb,
            cba: g.cba & 0x7FFF,
        }),
        bucket: 0,
    }
}

/// The dispatcher's handler bank of a call.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum LeafBank {
    /// Bank 0: no far colour and no weight, so no depth cue.
    Plain,
    /// Bank 1.
    #[default]
    Cued,
    /// Bank 2, whose kind-18 / kind-19 leaves are the flat `0x800457C4` /
    /// `0x80045988`.
    Flat,
}

impl LeafBank {
    /// The bank `FUN_80043390` stages for a body's word (`+0x74`) and weight
    /// (`+0x78`): bank 0 where the word's top byte and the weight are both
    /// zero (`0x800433C0..0x800433CC`, `0x80043494`), bank 2 (`0xA0`) for a
    /// word with `0x04000000` and without `0x20000000`
    /// (`0x800434D8..0x800434E8`).
    fn of(word: u32, weight: u16) -> Self {
        if word >> 24 == 0 && weight == 0 {
            Self::Plain
        } else if word & 0x0400_0000 != 0 && word & 0x2000_0000 == 0 {
            Self::Flat
        } else {
            Self::Cued
        }
    }
}

/// How a census primitive leaves its leaf, in the order `PrimTally::leaves`
/// counts them.
#[derive(Clone, Copy)]
enum Fate {
    Linked,
    OffScreen,
    Culled,
}

/// Count a whole mesh (every object, unposed) under one transform, each
/// object one dispatcher call into `units`.
fn count_mesh(
    mesh: &LinkMesh,
    m: &Mat4,
    faces: Faces,
    offscreen_reject: bool,
    units: &mut DerivedUnits,
    scratch: &mut LinkScratch,
) -> u32 {
    let m = m.to_cols_array();
    let mut n = 0;
    for o in &mesh.objects {
        let t = tally_object(o, None, false, &m, faces, offscreen_reject, scratch);
        n += t.linked();
        units.prims.add(&t);
        units.objects += 1;
    }
    n
}

/// The packets a mesh links under one transform when its quads go to the
/// bank-3 leaf, sixteen `GT3`s each
/// (`legaia_engine_effects::summon::split_bank3_quads`): a kept quad counts
/// sixteen. Its units count the quad's sixteen links as triangles.
fn count_split_mesh(
    mesh: &LinkMesh,
    m: &Mat4,
    faces: Faces,
    units: &mut DerivedUnits,
    scratch: &mut LinkScratch,
) -> u32 {
    let m = m.to_cols_array();
    let mut n = 0;
    for o in &mesh.objects {
        scratch.split = true;
        let mut t = tally_object(o, None, false, &m, faces, false, scratch);
        scratch.split = false;
        n += t.tris_linked + t.quads_linked * 16;
        t.tris_linked += t.quads_linked * 16;
        t.quads_linked = 0;
        units.prims.add(&t);
        units.objects += 1;
    }
    n
}

/// A posed body under `mvp`: each drawn object through its bone. Returns the
/// links, the drawn objects and their tally.
fn count_body(
    mesh: &LinkMesh,
    bones: Option<&[([i16; 3], [i16; 3])]>,
    rotate: bool,
    drawn: Option<&[bool]>,
    mvp: &Mat4,
    faces: Faces,
    scratch: &mut LinkScratch,
) -> (u32, u32, PrimTally) {
    let m = mvp.to_cols_array();
    let (mut objects, mut tally) = (0, PrimTally::default());
    for (oi, o) in mesh.objects.iter().enumerate() {
        if drawn.is_some_and(|d| !d.get(oi).copied().unwrap_or(false)) {
            continue;
        }
        let bone = bones.and_then(|b| b.get(oi));
        tally.add(&tally_object(o, bone, rotate, &m, faces, false, scratch));
        objects += 1;
    }
    (tally.linked(), objects, tally)
}

/// Count `mesh`'s drawn objects as the shatter renderer walks them
/// (`FUN_80048A08` hands it each object of a body whose `+0x7A` is up,
/// `0x80048EAC..0x80048FC4`; `FUN_8001B964` the same of an effect node).
/// Returns the shards: one a triangle, two a quad.
///
/// REF: FUN_80029888, FUN_80029DD8
fn count_shatter(mesh: &LinkMesh, drawn: Option<&[bool]>, units: &mut DerivedUnits) -> u32 {
    let mut shards = 0;
    for (oi, o) in mesh.objects.iter().enumerate() {
        if drawn.is_some_and(|d| !d.get(oi).copied().unwrap_or(false)) {
            continue;
        }
        let quads = o.prims.iter().filter(|p| p.quad).count() as u32;
        units.shatter_objects += 1;
        units.shatter_verts += o.verts.len() as u32;
        units.shatter_quads += quads;
        units.shatter_tris += o.prims.len() as u32 - quads;
        shards += o.prims.len() as u32 + quads;
    }
    shards
}

/// The body-to-view map body `i`'s sweep measures its front through.
fn body_shatter_view(
    world: &World,
    i: usize,
    pose: &legaia_engine_camera::projection::BattleCamPose,
) -> [[f32; 3]; 3] {
    legaia_engine_world_views::battle_draws::battle_shatter_view(
        world,
        i,
        Some(pose),
        legaia_engine_camera::projection::BATTLE_WORLD_SCALE,
    )
}

/// A floor-clipped body's drawn primitives by their posed corners against
/// `clip` (mesh space, [`legaia_engine_world_views::battle_draws::battle_actor_floor_clip`]):
/// `[all kept, some kept, none kept]`.
fn floor_clip_fates(
    mesh: &LinkMesh,
    bones: Option<&[([i16; 3], [i16; 3])]>,
    rotate: bool,
    drawn: Option<&[bool]>,
    clip: &legaia_engine_effects::object_effect::MeshClip,
) -> [u32; 3] {
    const A2R: f32 = std::f32::consts::TAU / 4096.0;
    let mut out = [0u32; 3];
    let mut kept: Vec<bool> = Vec::new();
    for (oi, o) in mesh.objects.iter().enumerate() {
        if drawn.is_some_and(|d| !d.get(oi).copied().unwrap_or(false)) {
            continue;
        }
        let (pos, trig) = match bones.and_then(|b| b.get(oi)) {
            Some((p, r)) if rotate => {
                let (sx, cx) = (f32::from(r[0]) * A2R).sin_cos();
                let (sy, cy) = (f32::from(r[1]) * A2R).sin_cos();
                let (sz, cz) = (f32::from(r[2]) * A2R).sin_cos();
                (p.map(f32::from), Some([cx, sx, cy, sy, cz, sz]))
            }
            Some((p, _)) => (p.map(f32::from), None),
            None => ([0.0; 3], None),
        };
        kept.clear();
        kept.extend(o.verts.iter().map(|v| {
            let r = match trig {
                Some([cx, sx, cy, sy, cz, sz]) => {
                    legaia_tmd::mesh::rot_zyx(*v, cx, sx, cy, sy, cz, sz)
                }
                None => *v,
            };
            clip.keeps([r[0] + pos[0], r[1] + pos[1], r[2] + pos[2]])
        }));
        for p in &o.prims {
            let k = if p.quad { 4 } else { 3 };
            let n = p.v[..k]
                .iter()
                .filter(|&&i| kept.get(usize::from(i)).copied().unwrap_or(false))
                .count();
            out[if n == k {
                0
            } else if n == 0 {
                2
            } else {
                1
            }] += 1;
        }
    }
    out
}

/// One decoded channel of a pose: its translation and its Euler angles.
type Bone = ([i16; 3], [i16; 3]);

/// What a draw's decoded pose decides of its cost: the stream's objects
/// (the pose's channels up to the body's drawn `objects`, or all of those
/// for a body with no stream),
/// the non-zero angles on each axis (the draw composes an object's matrix
/// with one rotation call an angle that is not zero), and the 12.4 cursor's
/// low nibble as the decode reads it (`0` on a keyframe).
fn draw_pose_units(pose: Option<(&[Bone], u8)>, objects: u32) -> (u32, [u32; 3], u16) {
    let Some((bones, factor)) = pose else {
        return (objects, [0; 3], 0);
    };
    // The draw and its decode walk the stream's objects (`[stream][0]`): a
    // party member's pose holds channels past them (its `15` or `16`
    // objects decode on the retail interpreter where the pose carries `17`
    // or `19`), which are not among the draw's.
    let bones = &bones[..bones.len().min(objects as usize)];
    let mut rotations = [0u32; 3];
    for (_, r) in bones {
        for (n, &a) in rotations.iter_mut().zip(r) {
            *n += u32::from(a & 0xFFF != 0);
        }
    }
    (bones.len() as u32, rotations, u16::from(factor >> 4))
}

/// The battle stage model: the 4x base matrix with the frame's Y flip.
pub(crate) fn stage_model() -> Mat4 {
    let s = legaia_engine_camera::projection::BATTLE_WORLD_SCALE;
    Mat4::from_scale(Vec3::new(s, -s, s))
}

/// A battle body's model, the play hosts' placement law (`actor_model`'s
/// battle arm): `T(F pos) Ry(facing) F`, the pitch about the origin, the roll
/// nearest the mesh, the render scale.
fn body_model(a: &legaia_engine_core::world::Actor) -> Mat4 {
    use legaia_engine_battle::battle_afterimage::placement_pos;
    let pos = placement_pos([
        a.move_state.world_x as f32,
        a.move_state.world_y as f32,
        a.move_state.world_z as f32,
    ]);
    let rot = Mat4::from_rotation_y(
        f32::from(a.battle.facing_angle & 0xFFF) / 4096.0 * std::f32::consts::TAU,
    );
    let t = Mat4::from_translation(Vec3::from(pos));
    let mut model = t * rot * Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0));
    if a.battle.render_pitch & 0xFFF != 0 {
        model = t * Mat4::from_rotation_x(-a.battle.render_pitch_radians()) * t.inverse() * model;
    }
    if a.battle.render_roll & 0xFFF != 0 {
        model *= Mat4::from_rotation_z(a.battle.render_roll_radians());
    }
    model * Mat4::from_scale(Vec3::splat(a.battle.render_scale_q12()))
}

/// The polygons the battle frame `world` stands on links, by class. Zero
/// outside a battle.
pub fn battle_link_count(
    world: &World,
    geom: &BattleLinkGeometry,
    scratch: &mut LinkScratch,
) -> LinkCount {
    use legaia_engine_battle_vm::battle_ground_grid as grid;
    use legaia_engine_camera::projection::{BATTLE_WORLD_SCALE, battle_vp};
    let mut out = LinkCount::default();
    if world.mode != legaia_engine_mode::mode::SceneMode::Battle {
        return out;
    }
    let mut units = DerivedUnits::default();
    scratch.retail_rules = world.toggles.battle_derived_frame_cost
        || world.toggles.battle_grounded_frame_cost
        || world.toggles.battle_census_retail_culls;
    scratch.begin();
    let pose = world.battle_cam_pose();
    // The camera the window composes, `cam` (the focus on the scaled stage);
    // the aspect does not move a cull.
    let cam = Mat4::from_cols_array(&battle_vp(&pose, BATTLE_WORLD_SCALE, 320.0 / 240.0));
    // The backdrop pair, while the backdrop draws at all.
    if world.battle_backdrop_cue().is_some()
        && let Some(st) = geom.stage.as_ref()
    {
        use crate::scene_host::{backdrop_copy_nclip, backdrop_slot_1_basis};
        let base = cam * stage_model();
        let second = Mat4::from_scale(Vec3::from(st.second.scale()));
        out.stage += count_mesh(
            &st.fixed,
            &base,
            Faces::of_word(backdrop_copy_nclip(st.second, false)),
            true,
            &mut units,
            scratch,
        );
        out.stage += count_mesh(
            &st.fixed,
            &(base * second),
            Faces::of_word(backdrop_copy_nclip(st.second, true)),
            true,
            &mut units,
            scratch,
        );
        if let Some(spun) = st.spun.as_ref() {
            let yaw = world.battle_backdrop_slot_1_yaw();
            for copy_b in [false, true] {
                let rows = backdrop_slot_1_basis(st.second, yaw, copy_b);
                let basis = Mat4::from_mat3(Mat3::from_cols_array_2d(&rows).transpose());
                out.stage += count_mesh(
                    spun,
                    &(base * basis),
                    Faces::of_word(backdrop_copy_nclip(st.second, copy_b)),
                    true,
                    &mut units,
                    scratch,
                );
            }
        }
    }
    out.stage_tally = units.prims;
    if world.battle_ground_grid_drawn() {
        let cells = legaia_scene_formats::battle_backdrop::GRID_CELLS as i16;
        let walk = match &scratch.grid {
            Some((at, walk)) if *at == pose => *walk,
            _ => grid::grid_walk(&pose, BATTLE_WORLD_SCALE, cells, cells),
        };
        scratch.grid = Some((pose, walk));
        out.grid = (walk.kept * grid::QUADS_PER_CELL) as u32;
        units.grid_cells = Some(walk.kept as u32);
        units.grid_walk_cycles = walk.cycles;
    }
    let actor_cam = cam * Mat4::from_scale(Vec3::splat(BATTLE_WORLD_SCALE));
    let outdoor = world.battle.stage_outdoor;
    for (i, a) in world.actors.iter().enumerate() {
        if a.tmd_binding.is_none() || !world.actor_slot_drawn(i) {
            continue;
        }
        if world.battle_body_hidden(i) {
            // Off screen on a zero colour word, which its draw tick tests
            // behind the frame's effect walker.
            if world.battle_body_node_dark(i)
                && let Some(plan) =
                    world.battle_actor_draw_plan(i, Some(&pose), BATTLE_WORLD_SCALE, outdoor)
                && plan.dispatched
            {
                units.grounded.dark_ticks[usize::from((3..7).contains(&plan.seat))] += 1;
                units.grounded.tinted_nodes[1] |= 1u16.checked_shl(i as u32).unwrap_or(0);
            }
            continue;
        }
        let Some(key) = body_key(world, i) else {
            continue;
        };
        let Some(mesh) = geom.body(i, key) else {
            continue;
        };
        let Some(plan) = world.battle_actor_draw_plan(i, Some(&pose), BATTLE_WORLD_SCALE, outdoor)
        else {
            continue;
        };
        if !plan.drawn {
            if plan.dispatched {
                units.grounded.dark_ticks[usize::from((3..7).contains(&plan.seat))] += 1;
                units.grounded.tinted_nodes[1] |= 1u16.checked_shl(i as u32).unwrap_or(0);
            }
            continue;
        }
        units.grounded.tinted_nodes[0] |= 1u16.checked_shl(i as u32).unwrap_or(0);
        if a.active && casts_shadow(a, &plan) {
            out.shadows += SHADOW_COLUMNS;
            // The disc is a shape-`0` build inside the body draw, linked
            // through the dispatcher as one object.
            units.builds += 1;
            units.build_segments += legaia_engine_battle_loop::derived_cost::SHADOW_SEGMENTS;
            units.prims.quads_linked += SHADOW_COLUMNS;
            // Its quads link on the kind-19 leaf (`0x80045584` on the
            // retail runner's shadow objects).
            units.prims.leaves[8][0] += SHADOW_COLUMNS;
            units.prims.path_cycles +=
                SHADOW_COLUMNS * legaia_engine_battle_loop::grounded_cost::KIND4_QUAD_CYCLES;
            units.prims.groups += 1;
            units.prims.evicting_groups += 1;
            units.objects += 1;
        }
        let drawn = legaia_engine_world_views::battle_draws::battle_drawn_objects(
            world,
            i,
            mesh.object_count(),
        );
        let rotate = a.battle_animation.is_some() || world.player_actor_slot == Some(i as u8);
        let bones = a.pose_frame.as_ref().map(|p| p.bone_outputs.as_slice());
        scratch.bank = LeafBank::of(plan.draw_colour, plan.tint.weight);
        let t = &world.toggles;
        scratch.collect = (t.battle_gpu_census_bodies
            && (t.battle_mednafen_gpu_wait() || t.battle_gpu_cost_step))
            .then(|| plan.semi_mode().is_some());
        let (nb, objects, tally) = count_body(
            mesh,
            bones,
            rotate,
            drawn.as_deref(),
            &(actor_cam * body_model(a)),
            Faces::of_word(plan.nclip_mode()),
            scratch,
        );
        scratch.bank = LeafBank::default();
        scratch.collect = None;
        // The floor clip's test (`+0x42`) stands ahead of the shatter's
        // (`0x80048E9C`, then `0x80048EAC`).
        let shatters = !a.battle.floor_clip
            && world.toggles.battle_leaf_shatter
            && world.battle_actor_shatter(i).is_some();
        if shatters {
            out.bodies += count_shatter(mesh, drawn.as_deref(), &mut units);
            if let Some(input) = world.battle_actor_shatter(i) {
                let view = body_shatter_view(world, i, &pose);
                leaf_walks::shatter_mesh(
                    mesh,
                    drawn.as_deref(),
                    bones,
                    &(actor_cam * body_model(a)),
                    &input,
                    |o| bone_sweep_frame(bones.unwrap_or(&[]), o, true, &view),
                    &mut units,
                );
            }
        } else {
            out.bodies += nb;
        }
        units.bodies += 1;
        units.body_objects += objects;
        // The draw's own work (`grounded_cost::body_draw_cycles`): the
        // stream's objects, each decoded angle that is not zero, the clip
        // morph's walk, and the decode on the cursor's path. The shadow's
        // disc is built whether or not it is then linked.
        {
            use legaia_engine_battle_loop::grounded_cost as gc;
            let (stream, rotations, nibble) = draw_pose_units(
                a.pose_frame
                    .as_ref()
                    .map(|p| (p.bone_outputs.as_slice(), p.factor)),
                objects,
            );
            let (lanes, records, verts) = world.battle_clip_morph_walk(i);
            let party = key & 0x8000_0000 != 0;
            units.grounded.draw_cycles += gc::body_draw_cycles(
                stream,
                party,
                rotations,
                false,
                gc::morph_cycles(lanes, records, verts),
            );
            units.grounded.decode_cycles += gc::decode_cycles(stream, nibble);
            // Behind the skip flag's own branch (`+0x6A` at `0x80049034`): the
            // summon creature's slot `7` keeps it and builds none.
            units.grounded.shadow_builds += u32::from(
                legaia_engine_battle_vm::battle_actor_draw::body_shadow_skip(plan.seat, false) == 0,
            );
        }
        // A floor-clipped body's objects go through the full-TMD renderer,
        // not the dispatcher.
        out.body_tally.add(&tally);
        scratch.bodies.push((i, tally));
        if !a.battle.floor_clip && !shatters {
            units.prims.add(&tally);
            units.objects += objects;
        }
        if a.battle.floor_clip
            && let Some(clip) =
                legaia_engine_world_views::battle_draws::battle_actor_floor_clip(world, i)
        {
            let f = floor_clip_fates(mesh, bones, rotate, drawn.as_deref(), &clip);
            for (o, n) in out.floor_clip_fates.iter_mut().zip(f) {
                *o += n;
            }
            units.floor_clip_objects += objects;
            units.floor_clip_kept += f[0];
            units.floor_clip_cut += f[1];
            let mvp = actor_cam * body_model(a);
            for (oi, o) in mesh.objects.iter().enumerate() {
                if drawn
                    .as_deref()
                    .is_some_and(|d| !d.get(oi).copied().unwrap_or(false))
                {
                    continue;
                }
                let pose = leaf_walks::ObjectPose {
                    bone: bones.and_then(|b| b.get(oi)),
                    rotate,
                    mvp: &mvp,
                };
                leaf_walks::table_object(o, pose, |p| clip.keeps(p), &mut units);
            }
        }
        if a.battle.floor_clip {
            out.floor_clip_walk += mesh
                .objects
                .iter()
                .enumerate()
                .filter(|(oi, _)| {
                    drawn
                        .as_deref()
                        .is_none_or(|d| d.get(*oi).copied().unwrap_or(false))
                })
                .map(|(_, o)| o.prims.len() as u32)
                .sum::<u32>();
        }
    }
    for g in legaia_engine_world_views::battle_draws::battle_ghost_draws_live(world) {
        let i = usize::from(g.actor_slot);
        let Some(a) = world.actors.get(i) else {
            continue;
        };
        if a.tmd_binding.is_none() {
            continue;
        }
        let Some(mesh) = body_key(world, i).and_then(|k| geom.body(i, k)) else {
            continue;
        };
        let gpos = legaia_engine_battle::battle_afterimage::placement_pos(g.pos.map(|c| c as f32));
        let rot = Mat4::from_rotation_y(
            f32::from(a.battle.facing_angle & 0xFFF) / 4096.0 * std::f32::consts::TAU,
        );
        let model = Mat4::from_translation(Vec3::from(gpos))
            * rot
            * Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0));
        let drawn = g.drawn_objects(mesh.object_count());
        // The walk's word blends every packet (`GHOST_WORD_MODE`'s ABE bit).
        let t = &world.toggles;
        scratch.collect = (t.battle_gpu_census_bodies
            && (t.battle_mednafen_gpu_wait() || t.battle_gpu_cost_step))
            .then_some(true);
        let word = legaia_engine_battle::battle_afterimage::ghost_draw_word(g.color);
        scratch.bank = LeafBank::of(word, 1);
        scratch.deeper = GHOST_BUCKETS;
        let (n, objects, tally) = count_body(
            mesh,
            Some(&g.pose.bone_outputs),
            true,
            drawn.as_deref(),
            &(actor_cam * model),
            Faces::of_word(g.nclip_mode()),
            scratch,
        );
        scratch.bank = LeafBank::default();
        scratch.collect = None;
        scratch.deeper = 0;
        // The ghost walk re-draws through the body's node, whose `+0x7A` it
        // leaves alone.
        let shatters = world.toggles.battle_leaf_shatter && world.battle_actor_shatter(i).is_some();
        if shatters {
            out.ghosts += count_shatter(mesh, drawn.as_deref(), &mut units);
            if let Some(input) = world.battle_actor_shatter(i) {
                let view = body_shatter_view(world, i, &pose);
                let bones = &g.pose.bone_outputs;
                leaf_walks::shatter_mesh(
                    mesh,
                    drawn.as_deref(),
                    Some(bones),
                    &(actor_cam * model),
                    &input,
                    |o| bone_sweep_frame(bones, o, true, &view),
                    &mut units,
                );
            }
        } else {
            out.ghosts += n;
        }
        units.ghosts += 1;
        units.ghost_objects += objects;
        {
            use legaia_engine_battle_loop::grounded_cost as gc;
            let (stream, rotations, nibble) = draw_pose_units(
                Some((g.pose.bone_outputs.as_slice(), g.pose.factor)),
                objects,
            );
            let (lanes, records, verts) = world.battle_clip_morph_walk(i);
            let party = body_key(world, i).is_some_and(|k| k & 0x8000_0000 != 0);
            units.grounded.draw_cycles += gc::body_draw_cycles(
                stream,
                party,
                rotations,
                true,
                gc::morph_cycles(lanes, records, verts),
            );
            units.grounded.decode_cycles += gc::decode_cycles(stream, nibble);
            units.grounded.ghost_draws += 1;
        }
        if !shatters {
            units.objects += objects;
            units.prims.add(&tally);
        }
    }
    units.grounded.part_walk_cycles = part_walk_cycles(world, &actor_cam);
    out.effects = count_effects(
        world,
        geom,
        &pose,
        &actor_cam,
        &mut units,
        &mut out.floor_clip_walk,
        scratch,
    );
    out.sprites = world.active_effect_sprites().len() as u32;
    {
        use legaia_engine_world_views::screen_passes::{
            cast_ribbon_prims, move_fx_streak_quads, weapon_trail_prims,
        };
        let ot = legaia_render_kernels::streak_pass::MOVE_FX_STREAK_OT;
        let weapon = weapon_trail_prims(world).len();
        units.weapon_trail_packets = weapon as u32;
        units.trail_sweep_cycles =
            legaia_engine_world_views::battle_draws::battle_weapon_trail_sweep_walks(world)
                .iter()
                .map(|(objects, cursors)| {
                    legaia_engine_battle_loop::derived_cost::trail_sweep_cycles(*objects, cursors)
                })
                .sum();
        let streak = move_fx_streak_quads(world, &actor_cam).len();
        let ring = cast_ribbon_prims(world, &actor_cam, ot).len();
        out.trails = (weapon + streak + ring) as u32;
        let (calls, packets) = ribbon_work(world, ring as u32);
        units.ribbon_calls = calls;
        units.ribbon_packets = packets;
    }
    units.trail_packets = out.trails;
    units.floor_clip_prims = out.floor_clip_walk;
    out.units = units;
    out
}

/// The on-screen probe `FUN_8001B73C` on a battle node at `at` (its radius
/// `+0x58` is `0` on every part): the box corner it leaves on.
///
/// REF: FUN_8001B73C
fn part_probe(actor_cam: &Mat4, at: [i16; 3]) -> Option<u32> {
    let [x, y, z] = at.map(f32::from);
    let (l, r, top) = (x - 64.0, x + 64.0, y - 128.0);
    let (n, f) = (z - 64.0, z + 64.0);
    [
        [l, y, n],
        [r, y, n],
        [l, y, f],
        [l, top, n],
        [r, top, n],
        [l, top, f],
        [r, y, f],
        [r, top, f],
        [x, top + 64.0, z],
    ]
    .into_iter()
    .position(|v| {
        let p = legaia_engine_battle::battle_afterimage::placement_pos(v);
        let c = *actor_cam * Vec3::from(p).extend(1.0);
        let (sx, sy, _) = gte_corner([c.x, c.y, c.w]);
        (0..0x140).contains(&sx) && (0..0xF1).contains(&sy)
    })
    .map(|i| i as u32)
}

/// The live move-VM parts' nodes in the actor render's list walk, each by
/// its path (`legaia_engine_effects::part_cost::NodePath`).
fn part_walk_cycles(world: &World, actor_cam: &Mat4) -> u32 {
    use legaia_engine_effects::part_cost::{
        NODE_HIDDEN_CYCLES, NODE_NEAR_CYCLES, NODE_NEAR_DEPTH, NodePath,
    };
    world
        .battle_live_part_states()
        .map(|p| {
            let s = &p.state;
            let kind4 = s.move_substate == 4;
            if s.flags & 0xA != 0 || !(kind4 || p.holds_mesh()) {
                return NODE_HIDDEN_CYCLES;
            }
            let at = [s.world_x, s.world_y, s.world_z];
            let eye = *actor_cam
                * Vec3::from(legaia_engine_battle::battle_afterimage::placement_pos(
                    at.map(f32::from),
                ))
                .extend(1.0);
            // Only a node with `+0x10 & 0x80` is put through the view; any other
            // stands at depth `0x7D0` (`0x8001ADF8..0x8001AE48`). The seat raises
            // the bit and a lock to the camera clears it
            // (`0x80023574..0x80023594`).
            let near = s.field_52 & 0x400 == 0 && eye.w < NODE_NEAR_DEPTH;
            if near && s.field_72 != 0 && s.field_52 & 0x20 == 0 {
                return NODE_NEAR_CYCLES;
            }
            NodePath {
                kind4,
                scaled: s.field_72 != 0x1000,
                placement: s.field_52,
                probe: part_probe(actor_cam, at),
            }
            .cycles()
        })
        .sum()
}

/// The effects' packets: each part and effect model through the library mesh
/// it draws, under its own model and winding rule; each draw-kind-4 node's
/// quads.
/// The streak ribbon `FUN_801E1D98`'s calls this frame and the packets
/// they link: a call a point of the cast ring and of a homing flight's bolts
/// (`ring_packets`, [`cast_ribbon_prims`]'s count), Gala's clip-tag ribbon,
/// and the move-FX streak's four when its loop takes the ribbon arm (a
/// monster acting, or a party member's counter under `0x201`; at `0x281` and
/// over a party member's pass calls the afterimage `FUN_801E1AB0` once).
///
/// [`cast_ribbon_prims`]: legaia_engine_world_views::screen_passes::cast_ribbon_prims
fn ribbon_work(world: &World, ring_packets: u32) -> (u32, u32) {
    let ring_calls: u32 = [world.battle.cast_ribbons, world.battle.flight_ribbons]
        .iter()
        .flatten()
        .map(|r| u32::from(r.count))
        .sum();
    let (mut calls, mut packets) = (ring_calls, ring_packets);
    if let Some(q) = world.battle.clip_ribbon_quads.as_ref() {
        calls += 1;
        packets += q.len() as u32;
    }
    if let Some(q) = world.battle.move_fx_streak_quads.as_ref() {
        let party = world
            .battle_seat_map()
            .is_party(world.battle_ctx.active_actor);
        if !q.is_empty() && !(party && world.casting.move_fx_streak.counter_word >= 0x281) {
            calls += 4;
            packets += q.len() as u32;
        }
    }
    (calls, packets)
}

fn count_effects(
    world: &World,
    geom: &BattleLinkGeometry,
    pose: &legaia_engine_camera::projection::BattleCamPose,
    fx_cam: &Mat4,
    units: &mut DerivedUnits,
    table_walk: &mut u32,
    scratch: &mut LinkScratch,
) -> u32 {
    use legaia_engine_core::world::BATTLE_BODY_NCLIP;
    let part_cam = geom
        .stage
        .as_ref()
        .map(|_| legaia_render_kernels::gte::PartCameraPose::from_battle(pose));
    let mut n = 0;
    let kind4 = world.active_effect_kind4_draws();
    for k in &kind4 {
        // A node's mesh holds its quads as triangle pairs, or, under the
        // tessellating bank, each quad as the sixteen `GT3`s it links.
        let tris = (k.mesh.indices.len() / 3) as u32;
        let links = if k.tessellated { tris } else { tris / 2 };
        tally_kind4_build(k.builder, tris, k.tessellated, units);
        units.effect_build_cycles += k.build_cycles;
        // A node with its `+0x7A` up hands the mesh it built to the shatter
        // renderer (`0x8001BD70`), one object of the builder's quads: Water
        // Crystals' shell is `8` nodes of `736` quads.
        if k.shattered && world.toggles.battle_leaf_shatter {
            units.shatter_objects += 1;
            units.shatter_quads += tris / 2;
            leaf_walks::shatter_node(tris / 2, units);
            n += tris;
            continue;
        }
        // One with its `+0x42` up hands it to the table renderer, as a part.
        if k.object_effect_kind != 0 && world.toggles.battle_far_arm_parts {
            units.floor_clip_objects += 1;
            leaf_walks::table_node(tris / 2, units);
            continue;
        }
        n += links;
        units.objects += 1;
        units.prims.groups += 1;
        units.prims.evicting_groups += u32::from(!k.tessellated);
        if k.tessellated {
            units.prims.tris_linked += links;
        } else {
            units.prims.quads_linked += links;
        }
    }
    // No shadows here: the body pass counts them.
    let fx = legaia_engine_world_views::effect_draws::effect_model_draws_over(
        world,
        part_cam.as_ref(),
        kind4,
    );
    let single = Faces::of_word(BATTLE_BODY_NCLIP);
    for p in &fx.parts {
        let Some((_, mesh)) = geom.parts.get(&p.draw.model_index) else {
            continue;
        };
        let morphed = world
            .morphed_part_tmd(&p.draw)
            .map(|g| mesh.at_corners_of(&g.tmd));
        let mesh = morphed.as_ref().unwrap_or(mesh);
        let m = *fx_cam * Mat4::from_cols_array(&p.model);
        // A part with its `+0x42` raised leaves the prim dispatcher for the
        // model loop's far arm (`0x8001B454`): the table renderer
        // `FUN_8002735C` walks its objects whole, as a floor-clipped body's.
        if p.draw.object_effect_kind != 0 && world.toggles.battle_far_arm_parts {
            let prims: u32 = mesh.objects.iter().map(|o| o.prims.len() as u32).sum();
            *table_walk += prims;
            units.floor_clip_objects += mesh.objects.len() as u32;
            units.floor_clip_kept += prims;
            let slab = world.object_effect.node_slab(
                p.draw.object_effect_kind,
                p.draw.scale,
                p.draw.world_pos,
                p.draw.rot,
            );
            for o in &mesh.objects {
                let pose = leaf_walks::ObjectPose {
                    bone: None,
                    rotate: false,
                    mvp: &m,
                };
                let keeps = |v: [f32; 3]| {
                    slab.is_none_or(|s| {
                        let y = s.effect.y(v.map(|c| c.round() as i32 as i16));
                        y >= s.lo && y <= s.hi
                    })
                };
                leaf_walks::table_object(o, pose, keeps, units);
            }
            continue;
        }
        if p.draw.shatter != 0 && world.toggles.battle_leaf_shatter {
            n += count_shatter(mesh, None, units);
            if let Some(input) = legaia_render_kernels::shatter::ShatterInput::new(
                p.draw.shatter,
                p.draw.shatter_row,
            ) {
                let sweep = p.draw.shatter_sweep.unwrap_or(SweepFrame::MODEL);
                leaf_walks::shatter_mesh(mesh, None, None, &m, &input, |_| sweep, units);
            }
            continue;
        }
        let faces = if p.single_sided { single } else { Faces::Both };
        n += if p.draw.colour.split_quads {
            count_split_mesh(mesh, &m, faces, units, scratch)
        } else {
            let off_screen = p.draw.colour.quads_off_screen;
            count_mesh(mesh, &m, faces, off_screen, units, scratch)
        };
    }
    for e in &fx.effect_models {
        if let Some((_, mesh)) = geom.parts.get(&e.index) {
            let m = *fx_cam * Mat4::from_cols_array(&e.model);
            n += count_mesh(mesh, &m, Faces::Both, false, units, scratch);
        }
    }
    // What those nodes' quads cost, each by the way it leaves its leaf, on
    // the nodes the dispatcher does not skip whole (their view-depth floor).
    for k in &fx.kind4 {
        if k.shattered && world.toggles.battle_leaf_shatter {
            continue;
        }
        // The quads the table renderer kept, over the winding's price they
        // were walked at.
        if k.far_arm && world.toggles.battle_far_arm_parts {
            let kept = (k.mesh.indices.len() / 6) as u32;
            n += kept;
            leaf_walks::table_node_kept(kept, units);
            continue;
        }
        let faces = if k.single_sided { single } else { Faces::Both };
        let m = *fx_cam * Mat4::from_cols_array(&k.model);
        let (cycles, split) =
            kind4_path_cycles(&k.mesh, &m, faces, k.tessellated, k.off_screen_test);
        units.prims.path_cycles += cycles;
        units.prims.split_quads += split;
    }
    n
}

/// The dispatcher's cycles over a draw-kind-`4` node's quads, each by the
/// way it leaves its leaf on the GTE's integer corners.
///
/// Under the tessellating bank the leaf `0x80045BB4` drops a quad whole on
/// its first half's winding or with all four corners past one edge, ahead of
/// the split: a ring round the eye loses more than half its quads there, at
/// `160` cycles against a kept one's `4890`. The mesh holds a kept-or-not
/// quad as the split's sixteen triangles, whose second, sixth, tenth and
/// fourteenth open on the packet corners `0`, `1`, `3` and `2`
/// (`legaia_render_kernels::sprite_arm::subdivide_quad`). A plain node's
/// quad runs the kind-`19` leaf: either half's winding, then the near test.
/// A mesh the far arm or the shatter renderer cut keeps no quads, and each
/// pair of its triangles counts as one linked. The second number is the
/// quads split and linked.
///
/// REF: FUN_80045BB4, FUN_80045584
fn kind4_path_cycles(
    mesh: &legaia_tmd::mesh::VramMesh,
    m: &Mat4,
    faces: Faces,
    tessellated: bool,
    off_screen_test: bool,
) -> (u32, u32) {
    use legaia_engine_battle_loop::grounded_cost as gc;
    use legaia_render_kernels::prim_near_reject::{nclip, quad_off_screen};
    let corner = |i: u32| {
        let c = *m * Vec3::from(mesh.positions[i as usize]).extend(1.0);
        gte_corner([c.x, c.y, c.w])
    };
    let xy = |c: (i32, i32, i32)| [c.0, c.1];
    // `Faces::Ccw` keeps a negative `NCLIP` on the screen, as `tally_retail`.
    let turns_back = |v: i64| match faces {
        Faces::Both => false,
        Faces::Ccw => v > 0,
        Faces::Cw => v < 0,
    };
    let tris = mesh.indices.as_chunks::<3>().0;
    if tessellated {
        return tris
            .chunks(16)
            .map(|q| {
                let dropped = q.len() == 16 && {
                    let c = [q[1][0], q[5][0], q[13][0], q[9][0]].map(|i| xy(corner(i)));
                    turns_back(nclip(c[0], c[1], c[2])) || quad_off_screen(c)
                };
                (gc::split_quad_pass_cycles(dropped), u32::from(!dropped))
            })
            .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    }
    let row = legaia_engine_battle_loop::derived_cost::leaf_row(19, false);
    let plain = tris
        .chunks(2)
        .map(|q| {
            let (Some(row), [a, b]) = (row, q) else {
                return gc::KIND4_QUAD_CYCLES;
            };
            if a[2] != b[0] || a[1] != b[1] {
                return gc::KIND4_QUAD_CYCLES;
            }
            let c = [a[0], a[1], a[2], b[2]].map(corner);
            let first = !turns_back(nclip(xy(c[0]), xy(c[1]), xy(c[2])));
            // The second half's turn runs the other way round.
            let second = !turns_back(-nclip(xy(c[1]), xy(c[2]), xy(c[3])));
            let sz: i64 = c.iter().map(|x| i64::from(x.2)).sum();
            let off = off_screen_test.then(|| gc::off_screen_test(c.map(|x| (x.0, x.1))));
            let path = if !first && !second {
                gc::LeafPath::Winding
            } else if let Some((true, test)) = off {
                gc::LeafPath::OffScreen { test }
            } else if (0x100 * sz) >> 12 < 0x10 {
                gc::LeafPath::Near
            } else {
                gc::LeafPath::Linked {
                    test: off.map(|x| x.1),
                }
            };
            let half = !first
                && matches!(
                    path,
                    gc::LeafPath::Linked { .. } | gc::LeafPath::OffScreen { .. }
                );
            gc::leaf_pass_cycles(row, path, half)
        })
        .sum();
    (plain, 0)
}

/// A draw-kind-`4` node's build, by the emitter its `+0x9E` word picks
/// (`FUN_8001ADA4`, `0x8001B0B8..0x8001B15C`): the ring builder
/// `FUN_80028158` runs every frame at a segment a quad of the node's mesh
/// (`tris` triangles, sixteen to a quad under the tessellating bank), the
/// sprite arm `FUN_8002A5A4` builds its one quad at its own price.
///
/// REF: FUN_8001ADA4
fn tally_kind4_build(
    builder: legaia_engine_effects::effect_ribbon::Kind4Builder,
    tris: u32,
    tessellated: bool,
    units: &mut DerivedUnits,
) {
    use legaia_engine_effects::effect_ribbon::Kind4Builder;
    match builder {
        Kind4Builder::Sprite => units.sprite_builds += 1,
        Kind4Builder::Ring | Kind4Builder::Ribbon => {
            units.builds += 1;
            units.build_segments += if tessellated { tris / 32 } else { tris / 2 };
        }
    }
}

impl crate::scene_host::SceneHost {
    /// The drawn bodies' linked packets on the last census
    /// ([`LinkScratch::body_packets`]).
    pub fn battle_body_packets(&self) -> &[LinkedPacket] {
        self.battle_link_scratch.body_packets()
    }

    /// Record the second backdrop copy the battle edge resolved for this
    /// fight's stage (`DAT_80078B50`), which the census's stage draws.
    pub fn set_battle_link_second(
        &mut self,
        second: Option<legaia_scene_formats::battle_backdrop::SecondCopy>,
    ) {
        self.battle_link_second = second;
        self.battle_link = None;
    }

    /// Seat the summon creature's census body (`slot`, its mesh), dropping
    /// whatever body the seat was counted under before.
    pub fn seat_battle_link_creature(&mut self, slot: usize, mesh: LinkMesh) {
        self.battle_link_creature = Some((slot, Arc::new(mesh)));
        if let Some(Some(b)) = self
            .battle_link
            .as_mut()
            .and_then(|g| g.bodies.get_mut(slot))
        {
            *b = (u32::MAX, Arc::default());
        }
    }

    /// Keep the census geometry current and count the frame the world now
    /// stands on, handing the total to the world
    /// (`World::note_linked_polys`). Runs every battle tick on every host;
    /// counts only while the frame cost reads it
    /// (`WorldToggles::battle_poly_frame_cost`) or `LEGAIA_DIAG_GPU_COST`
    /// logs it.
    pub fn refresh_battle_link_census(&mut self) {
        if !self.world.toggles.battle_poly_frame_cost
            && !self.world.toggles.battle_derived_frame_cost
            && !census_diag()
            && std::env::var_os("LEGAIA_DIAG_CENSUS_FATES").is_none()
        {
            return;
        }
        let serial = self.world.battle.entry_serial;
        // The objects the backdrop draws this frame, which the stage's census
        // counts: a stage built on the fight's first frame kept a rebound
        // object set it no longer draws (`jou_cort_181_strike` linked `104`
        // stage primitives at its gate where retail's dispatcher links `8`).
        // The set is a function of the shell's object count and `gate`, so a
        // held stage whose gate is unchanged is current without listing it.
        let gate = (
            self.battle_stage_keeps_object_1(),
            self.world.battle.backdrop_rebound,
        );
        let fresh = self.battle_link.as_ref().is_none_or(|g| g.serial != serial);
        let held = !fresh
            && self
                .battle_link
                .as_ref()
                .is_some_and(|g| g.stage_objects.is_some() && g.stage_gate == gate);
        let res = (!held).then(|| self.battle_stage_resources()).flatten();
        let stage_objects = res
            .as_ref()
            .map(|r| self.battle_stage_object_indices(r.dome.0.objects.len()));
        let restage = !held
            && (fresh
                || self
                    .battle_link
                    .as_ref()
                    .is_some_and(|g| g.stage_objects != stage_objects));
        if !held
            && !restage
            && let Some(g) = self.battle_link.as_mut()
        {
            g.stage_gate = gate;
        }
        if restage {
            let stage = res.map(|res| {
                let (tmd, raw) = &res.dome;
                let layers = self.battle_stage_layers(tmd.objects.len());
                StageLink {
                    fixed: LinkMesh::from_objects(tmd, raw, layers.fixed.iter().copied()),
                    spun: (!layers.spun.is_empty())
                        .then(|| LinkMesh::from_objects(tmd, raw, layers.spun.iter().copied())),
                    second: self
                        .battle_link_second
                        .unwrap_or(legaia_scene_formats::battle_backdrop::SecondCopy::HalfTurn),
                }
            });
            match self.battle_link.as_mut().filter(|_| !fresh) {
                Some(g) => {
                    g.stage = stage;
                    g.stage_objects = stage_objects;
                    g.stage_gate = gate;
                }
                None => {
                    self.battle_link = Some(BattleLinkGeometry {
                        serial,
                        stage,
                        stage_objects,
                        stage_gate: gate,
                        bodies: Vec::new(),
                        parts: Default::default(),
                    });
                }
            }
        }
        // Each seat's body, built the first frame it is seated under its key.
        let n = self.world.actors.len();
        for slot in 0..n {
            let Some(key) = body_key(&self.world, slot) else {
                continue;
            };
            if self
                .battle_link
                .as_ref()
                .is_some_and(|g| g.body(slot, key).is_some())
            {
                continue;
            }
            let mesh = self.build_body_link_mesh(slot);
            let Some(g) = self.battle_link.as_mut() else {
                return;
            };
            if g.bodies.len() < n {
                g.bodies.resize(n, None);
            }
            // A seat with no buildable body keeps an empty mesh, so it is
            // not tried again every frame.
            g.bodies[slot] = Some((key, Arc::new(mesh.unwrap_or_default())));
        }
        // The library meshes the live parts and effect models draw.
        let wanted = self
            .world
            .active_summon_part_draws()
            .into_iter()
            .chain(self.world.active_move_fx_part_draws())
            .map(|d| d.model_index)
            .chain(
                self.world
                    .active_effect_models()
                    .into_iter()
                    .map(|e| e.tmd_index),
            );
        for idx in wanted {
            let Some(g) = i16::try_from(idx)
                .ok()
                .and_then(|i| self.world.global_tmd(i))
            else {
                continue;
            };
            let id = Arc::as_ptr(g) as usize;
            let Some(geom) = self.battle_link.as_mut() else {
                return;
            };
            if geom.parts.get(&idx).is_none_or(|(k, _)| *k != id) {
                geom.parts
                    .insert(idx, (id, Arc::new(LinkMesh::from_tmd(&g.tmd, &g.raw))));
            }
        }
        let Some(geom) = self.battle_link.as_ref() else {
            return;
        };
        let count = battle_link_count(&self.world, geom, &mut self.battle_link_scratch);
        self.battle_link_last = count;
        let (trail, bodies) = if self.world.toggles.battle_census_retail_culls {
            crate::draw_mode_walk::frame_draw_modes(&self.world, geom, &mut self.battle_link_pages)
        } else {
            Default::default()
        };
        self.world.battle.trail_draw_modes = trail;
        self.world.battle.body_draw_modes = bodies;
        self.world.note_linked_polys(count.total());
        self.world
            .note_link_classes(legaia_engine_battle_loop::frame_clock::LinkClasses {
                stage: count.stage,
                grid: count.grid,
                bodies: count.bodies,
                ghosts: count.ghosts,
                shadows: count.shadows,
                effects: count.effects,
                sprites: count.sprites,
                trails: count.trails,
            });
        self.world.note_floor_clip_walk(count.floor_clip_walk);
        self.world.note_derived_units(count.units);
        let hud = legaia_engine_battle_hud::battle_hud_surfaces(&self.world);
        self.world.note_hud_surfaces(hud);
        // `LEGAIA_DIAG_CENSUS_FATES=<file>`: each count's stage and body
        // tallies (linked, off-screen, culled, near), a line a refresh, for
        // holding the census against retail's own per-fate counts
        // (`retail-exec battle-cost --mode fates`).
        if let Some(path) = std::env::var_os("LEGAIA_DIAG_CENSUS_FATES") {
            use std::io::Write as _;
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
            {
                let row = |t: &PrimTally| {
                    format!(
                        "{},{},{},{}",
                        t.tris_linked + t.quads_linked,
                        t.tris_off_screen + t.quads_off_screen,
                        t.tris_culled + t.quads_culled,
                        t.near_culled
                    )
                };
                let bodies: Vec<String> = self
                    .battle_link_scratch
                    .bodies
                    .iter()
                    .map(|(i, t)| format!("{i}:{}", row(t).replace(',', "/")))
                    .collect();
                let _ = writeln!(
                    f,
                    "{},{},{},{}",
                    self.world.battle_ctx.action_state,
                    row(&count.stage_tally),
                    row(&count.body_tally),
                    bodies.join(" ")
                );
            }
        }
    }

    /// A seat's body mesh: a party member's battle form, a monster's archive
    /// mesh. `None` for anything else (a summon creature).
    fn build_body_link_mesh(&mut self, slot: usize) -> Option<LinkMesh> {
        if body_key(&self.world, slot) == Some(SUMMON_BODY_KEY) {
            return self
                .battle_link_creature
                .as_ref()
                .filter(|(s, _)| *s == slot)
                .map(|(_, m)| LinkMesh::clone(m));
        }
        let a = self.world.actors.get(slot)?;
        if let Some(id) = a.battle_monster_id {
            let archive = self.monster_archive_bytes()?;
            let mesh = legaia_actor_formats::monster_archive::mesh(&archive, id).ok()??;
            let tmd = legaia_tmd::parse(mesh.tmd_bytes()).ok()?;
            return Some(LinkMesh::from_tmd(&tmd, mesh.tmd_bytes()));
        }
        let form = self
            .battle_party_forms()?
            .forms
            .iter()
            .find(|f| f.member == slot)?;
        Some(LinkMesh::from_tmd(&form.tmd, &form.tmd_bytes))
    }
}

/// `LEGAIA_DIAG_GPU_COST` set: the census runs for the log whatever the
/// frame cost reads. Read once.
fn census_diag() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("LEGAIA_DIAG_GPU_COST").is_some())
}

#[cfg(test)]
mod plain_tally_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// A clip transform that maps `(x, y, z)` to clip `(x, y, _, z)`: the
    /// corner's `w` is its `z`, so `SZ` reads straight off the vertex.
    const EYE: [f32; 16] = [
        1.0, 0.0, 0.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 0.0, 1.0, //
        0.0, 0.0, 0.0, 0.0,
    ];

    #[test]
    fn a_bodys_word_and_weight_pick_the_handler_bank() {
        assert_eq!(LeafBank::of(0x0080_8080, 0), LeafBank::Plain);
        assert_eq!(LeafBank::of(0x0080_8080, 1), LeafBank::Cued);
        assert_eq!(LeafBank::of(0x0480_8080, 0), LeafBank::Flat);
        assert_eq!(LeafBank::of(0x2480_8080, 0), LeafBank::Cued);
    }

    fn quad_object(z: f32, half: f32, centre: [f32; 2]) -> LinkObject {
        let [cx, cy] = centre;
        LinkObject {
            id: 0,
            // Counter-clockwise in NDC as (v0, v1, v2).
            verts: vec![
                [(cx - half) * z, (cy - half) * z, z],
                [(cx + half) * z, (cy - half) * z, z],
                [(cx - half) * z, (cy + half) * z, z],
                [(cx + half) * z, (cy + half) * z, z],
            ],
            prims: vec![LinkPrim {
                v: [0, 1, 2, 3],
                quad: true,
                kind: 19,
                gpu: PrimGpu::default(),
            }],
            groups: 1,
            gouraud_textured_groups: 1,
            untextured: false,
        }
    }

    fn count(o: &LinkObject, faces: Faces, offscreen: bool) -> u32 {
        tally_object(
            o,
            None,
            false,
            &EYE,
            faces,
            offscreen,
            &mut LinkScratch::default(),
        )
        .linked()
    }

    /// A held tally answers for the object it was made of under the same
    /// transform, packets and all, and for nothing else.
    #[test]
    fn a_held_tally_is_the_count_it_stands_for() {
        let retail = || LinkScratch {
            retail_rules: true,
            collect: Some(true),
            ..Default::default()
        };
        let object = |id: u64, z: f32| LinkObject {
            id,
            ..quad_object(z, 0.2, [0.0, 0.0])
        };
        let moved = [([4i16, 0, 9], [0i16, 300, 0])];
        let (near, far) = (object(1, 400.0), object(2, 900.0));
        let mut held = retail();
        // Each frame's draws: the object, its bone and how deep it links.
        type Draw<'a> = (&'a LinkObject, Option<&'a Bone>, u32);
        let still: [Draw; 3] = [(&near, None, 0), (&far, None, 0), (&near, None, 20)];
        let posed: [Draw; 3] = [
            (&near, Some(&moved[0]), 0),
            (&far, None, 0),
            (&near, None, 7),
        ];
        let fewer: [Draw; 2] = [(&far, None, 0), (&near, None, 20)];
        for frame in [&still[..], &still, &posed, &posed, &fewer, &still, &fewer] {
            held.begin();
            let mut fresh = retail();
            for &(o, bone, deeper) in frame {
                (held.deeper, fresh.deeper) = (deeper, deeper);
                let count =
                    |s: &mut LinkScratch| tally_object(o, bone, true, &EYE, Faces::Both, false, s);
                assert_eq!(count(&mut held), count(&mut fresh));
            }
            assert_eq!(held.packets, fresh.packets);
            assert_eq!(held.packets.len(), frame.len());
        }
        // The hold is what answers: a doctored tally comes back.
        held.begin();
        held.held[0].tally.path_cycles = 1;
        held.deeper = 0;
        let mut count = |o: &LinkObject| {
            tally_object(o, None, true, &EYE, Faces::Both, false, &mut held).path_cycles
        };
        assert_eq!(count(&far), 1);
        // One whose vertices were staged since is counted every time.
        assert_ne!(count(&object(0, 400.0)), 1);
    }

    /// A shattering mesh counts its drawn objects, vertices and shards, and
    /// nothing of the dispatcher's.
    #[test]
    fn a_shattering_mesh_counts_shards_not_links() {
        let mesh = LinkMesh {
            objects: vec![quad_object(1.0, 0.5, [0.0, 0.0]); 3],
        };
        let mut u = DerivedUnits::default();
        assert_eq!(count_shatter(&mesh, Some(&[true, false, true]), &mut u), 4);
        assert_eq!(
            (u.shatter_objects, u.shatter_verts, u.shatter_quads),
            (2, 8, 2)
        );
        assert_eq!((u.shatter_tris, u.objects, u.prims.linked()), (0, 0, 0));
    }

    /// The units count the primitives the links leave out: the off-screen
    /// ones and the culled ones apart.
    #[test]
    fn the_retail_rules_follow_the_leaves() {
        let retail = || LinkScratch {
            retail_rules: true,
            ..Default::default()
        };
        let tri = |z: f32, half: f32, centre: [f32; 2]| {
            let mut o = quad_object(z, half, centre);
            o.prims[0] = LinkPrim {
                v: [0, 1, 2, 0],
                quad: false,
                kind: 18,
                gpu: PrimGpu::default(),
            };
            o
        };
        // A triangle wholly off the right edge: a body's draw tests it too.
        let past = tri(1000.0, 0.2, [1.5, 0.0]);
        let t = tally_object(&past, None, false, &EYE, Faces::Both, false, &mut retail());
        assert_eq!((t.tris_linked, t.tris_off_screen), (0, 1));
        // A kind-19 quad off screen is tested only under the word's `0x40`.
        let q = quad_object(1000.0, 0.2, [1.5, 0.0]);
        let t = tally_object(&q, None, false, &EYE, Faces::Both, false, &mut retail());
        assert_eq!((t.quads_linked, t.quads_off_screen), (1, 0));
        let t = tally_object(&q, None, false, &EYE, Faces::Both, true, &mut retail());
        assert_eq!((t.quads_linked, t.quads_off_screen), (0, 1));
        // A triangle whose corners land on one pixel has `NCLIP = 0`, which
        // the leaf keeps on either winding.
        let dot = tri(1000.0, 1e-6, [0.0, 0.0]);
        for faces in [Faces::Ccw, Faces::Cw] {
            let t = tally_object(&dot, None, false, &EYE, faces, false, &mut retail());
            assert_eq!(t.tris_linked, 1, "{faces:?}");
            let t = tally_object(
                &dot,
                None,
                false,
                &EYE,
                faces,
                false,
                &mut LinkScratch::default(),
            );
            assert_eq!(t.linked(), u32::from(faces == Faces::Ccw), "the float rule");
        }
        // The dot's packet is collected for the GPU's price at its GTE
        // corners, whatever its winding.
        let mut s = LinkScratch {
            collect: Some(false),
            ..retail()
        };
        tally_object(&dot, None, false, &EYE, Faces::Cw, false, &mut s);
        assert_eq!(s.body_packets().len(), 1);
        assert!(!s.body_packets()[0].kind.quad);
        // Under the near floor (mean `SZ` under `64`), culled either way.
        let near = tri(40.0, 0.2, [0.0, 0.0]);
        let t = tally_object(&near, None, false, &EYE, Faces::Both, false, &mut retail());
        assert_eq!((t.tris_culled, t.near_culled), (1, 1));
    }

    /// On the leaves' rules each primitive adds its own pass to the grounded
    /// table's cycles: a kind-19 quad links at `223`, and under the
    /// backdrop's word it runs the off-screen test (`319` on screen, `229`
    /// off the right edge), each with its back edge.
    #[test]
    fn the_census_prices_each_primitive_on_its_path() {
        use legaia_engine_battle_loop::grounded_cost::PRIM_BACK_EDGE_CYCLES as EDGE;
        let retail = || LinkScratch {
            retail_rules: true,
            ..Default::default()
        };
        let on = quad_object(1000.0, 0.2, [0.0, 0.0]);
        let t = tally_object(&on, None, false, &EYE, Faces::Both, false, &mut retail());
        assert_eq!((t.quads_linked, t.groups), (1, 1));
        assert_eq!(t.path_cycles, 223 + EDGE);
        let t = tally_object(&on, None, false, &EYE, Faces::Both, true, &mut retail());
        assert_eq!(t.path_cycles, 319 + EDGE, "linked past the test");
        let right = quad_object(1000.0, 0.2, [1.5, 0.0]);
        let t = tally_object(&right, None, false, &EYE, Faces::Both, true, &mut retail());
        assert_eq!(t.quads_off_screen, 1);
        assert_eq!(t.path_cycles, 139 + 2 * 45 + EDGE, "off the right edge");
        // The float rules price nothing: the table reads the leaves' own.
        let t = tally_object(
            &on,
            None,
            false,
            &EYE,
            Faces::Both,
            false,
            &mut LinkScratch::default(),
        );
        assert_eq!(t.path_cycles, 0);
    }

    /// A draw's pose decides its stream's objects, the rotations it calls
    /// and the decode's path.
    #[test]
    fn a_draws_pose_counts_its_angles() {
        let bones: Vec<Bone> = vec![
            ([0; 3], [0x100, 0, 0x1000]),
            ([0; 3], [0, 0x20, 0x30]),
            ([0; 3], [1, 1, 1]),
        ];
        // Two drawn objects: the third channel is not the draw's. An angle
        // of a whole turn is zero.
        assert_eq!(draw_pose_units(Some((&bones, 0x48)), 2), (2, [1, 1, 1], 4));
        assert_eq!(
            draw_pose_units(Some((&bones, 0x04)), 3).2,
            0,
            "on a keyframe"
        );
        assert_eq!(draw_pose_units(None, 5), (5, [0; 3], 0));
    }

    /// A tessellated node's quad past an edge of the screen costs the leaf's
    /// drop, not its sixteen triangles.
    #[test]
    fn a_split_node_prices_the_quads_the_leaf_drops() {
        use legaia_engine_battle_loop::grounded_cost as gc;
        use legaia_render_kernels::sprite_arm::{SplitVertex, subdivide_quad_quad_wound};
        let mut mesh = legaia_tmd::mesh::VramMesh {
            positions: Vec::new(),
            uvs: Vec::new(),
            cba_tsb: Vec::new(),
            indices: Vec::new(),
            normals: Vec::new(),
            colors: Vec::new(),
        };
        // One quad on the axis, one wide of the right edge (`x > z`).
        for x in [0i16, 4000] {
            let c = [[0, 0], [100, 0], [0, 100], [100, 100]].map(|p: [i16; 2]| SplitVertex {
                pos: [x + p[0], p[1], 1000],
                rgb: [0; 3],
                uv: [0; 2],
            });
            for t in subdivide_quad_quad_wound(c) {
                for v in t {
                    mesh.indices.push(mesh.positions.len() as u32);
                    mesh.positions.push(v.pos.map(f32::from));
                }
            }
        }
        let eye = Mat4::from_cols_array(&EYE);
        assert_eq!(
            kind4_path_cycles(&mesh, &eye, Faces::Both, true, false).0,
            gc::split_quad_pass_cycles(false) + gc::split_quad_pass_cycles(true),
        );
        let one_side = |f| kind4_path_cycles(&mesh, &eye, f, true, false).0;
        assert_ne!(
            one_side(Faces::Cw),
            one_side(Faces::Ccw),
            "a single-sided word keeps the quad from one side alone"
        );
    }

    /// A sprite-arm node counts its own build, not the ring builder's.
    #[test]
    fn a_sprite_arm_node_is_not_a_ring_build() {
        use legaia_engine_effects::effect_ribbon::Kind4Builder;
        let mut u = DerivedUnits::default();
        tally_kind4_build(Kind4Builder::Sprite, 2, false, &mut u);
        assert_eq!((u.sprite_builds, u.builds, u.build_segments), (1, 0, 0));
        tally_kind4_build(Kind4Builder::Ring, 48, false, &mut u);
        assert_eq!((u.sprite_builds, u.builds, u.build_segments), (1, 1, 24));
        tally_kind4_build(Kind4Builder::Ring, 64, true, &mut u);
        assert_eq!((u.builds, u.build_segments), (2, 26));
    }

    #[test]
    fn the_units_tally_each_fate() {
        let past = quad_object(1000.0, 0.2, [1.5, 0.0]);
        let t = tally_object(
            &past,
            None,
            false,
            &EYE,
            Faces::Both,
            true,
            &mut LinkScratch::default(),
        );
        assert_eq!(
            (t.quads_linked, t.quads_off_screen, t.quads_culled),
            (0, 1, 0)
        );
        let q = quad_object(1000.0, 0.2, [0.0, 0.0]);
        let t = tally_object(
            &q,
            None,
            false,
            &EYE,
            Faces::Cw,
            false,
            &mut LinkScratch::default(),
        );
        assert_eq!(
            (t.quads_linked, t.quads_off_screen, t.quads_culled),
            (0, 0, 1)
        );
    }

    #[test]
    fn a_front_facing_quad_links_once() {
        let q = quad_object(1000.0, 0.2, [0.0, 0.0]);
        assert_eq!(count(&q, Faces::Both, false), 1);
        assert_eq!(count(&q, Faces::Ccw, false), 1);
        assert_eq!(count(&q, Faces::Cw, false), 0, "its back face is culled");
    }

    /// `OTZ` is the mean corner `SZ >> 2`; under the floor `0x10` the
    /// primitive is not linked.
    #[test]
    fn the_near_floor_drops_a_primitive_under_sz_64() {
        assert_eq!(
            count(&quad_object(63.0, 0.2, [0.0, 0.0]), Faces::Both, false),
            0
        );
        assert_eq!(
            count(&quad_object(64.0, 0.2, [0.0, 0.0]), Faces::Both, false),
            1
        );
        assert_eq!(
            count(&quad_object(-500.0, 0.2, [0.0, 0.0]), Faces::Both, false),
            0
        );
    }

    /// The backdrop's off-screen reject drops a primitive wholly past one
    /// edge and keeps one that straddles it.
    #[test]
    fn the_off_screen_reject_needs_every_corner_past_one_edge() {
        let past = quad_object(1000.0, 0.2, [1.5, 0.0]);
        assert_eq!(count(&past, Faces::Both, false), 1, "a body links it");
        assert_eq!(count(&past, Faces::Both, true), 0, "the backdrop does not");
        let straddle = quad_object(1000.0, 0.4, [1.0, 0.0]);
        assert_eq!(count(&straddle, Faces::Both, true), 1);
    }

    /// A bone's rotation and offset move the vertices before the transform:
    /// a half turn about Y reverses the quad's winding.
    #[test]
    fn a_bone_poses_the_object() {
        let q = quad_object(1.0, 0.2, [0.0, 0.0]);
        // Rest at z = 1, posed by a half turn about Y to z = -1, then offset
        // 1000 out: the mirrored quad faces the other way.
        let bone = ([0i16, 0, 1000], [0i16, 2048, 0]);
        let n = |faces| {
            tally_object(
                &q,
                Some(&bone),
                true,
                &EYE,
                faces,
                false,
                &mut LinkScratch::default(),
            )
            .linked()
        };
        assert_eq!(n(Faces::Both), 1);
        assert_eq!(n(Faces::Ccw), 0);
        assert_eq!(n(Faces::Cw), 1);
    }

    #[test]
    fn outside_a_battle_nothing_is_counted() {
        let w = World::new();
        let n = battle_link_count(
            &w,
            &BattleLinkGeometry::default(),
            &mut LinkScratch::default(),
        );
        assert_eq!(n, LinkCount::default());
    }
}
