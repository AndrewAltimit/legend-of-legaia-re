//! Player-visibility gate for the camera-occlusion fade (the see-through
//! walls enhancement): a CPU ray-cast of eye-to-player segments against the
//! assembled field scene's **static** geometry, in retail Y-down world
//! coordinates.
//!
//! The fade's per-fragment rule alone cannot know whether the character is
//! actually hidden - geometry that merely sits *near* the eye-to-player
//! corridor (an upper-tier floor beside a tower pit, a wall the player walks
//! past in the open) satisfies "nearer than the player, inside the circle"
//! while the character is plainly visible. This gate answers the global
//! question: the fade arms only when **every** sample point on the
//! character's body (head, centre, hips, both shoulders) is blocked by scene
//! geometry - "not completely occluded" means no fade at all.
//!
//! Per-TRIANGLE on purpose. The browser play page's abandoned occluder cull
//! tested the same segment against per-placement AABBs, and whole-tile boxes
//! made neighbouring bodies read as occluders (see
//! `engine-render::occlusion_fade` and `docs/subsystems/renderer/occlusion-fade.md`). Here
//! the AABB is only a broad phase; the verdict is Möller-Trumbore against
//! the instanced triangles - the geometry the renderers actually draw.
//!
//! Scope: terrain tiles + static placements + their untextured colour halves
//! (the same both-halves union `coplanar_draws::draw_plane_summaries` walks).
//! Posed/animated props (`EnvDraw::anim_id != 0`), NPCs and spawned actor
//! meshes do not arm the gate - a windmill blade or a bystander briefly
//! crossing the corridor should not pop the fade on.
//!
//! Only what the camera sees counts. The ray-cast is **one-sided**: the field
//! pass culls back faces, so a triangle whose back faces the eye is see-through
//! and hides nothing - a sky panel the camera has been orbited out past, the
//! outside of a shell. The fade then opens only the meshes that stand on the
//! eye-to-body segments ([`FieldOccluders::occluding_draws_where`],
//! [`FadeDraws`]): the hosts stage every other environment draw solid, so a
//! wall beside or behind the character never dissolves with the one in front.
//!
//! Both hosts run this one kernel: the native play-window directly (built at
//! `upload_assets`, queried per field frame with the analytically-derived
//! follow-camera eye), the browser play page through the wasm runtime's
//! `field_player_occluded` export (the page passes its orbit-camera eye,
//! converted to retail Y-down).

use crate::field_env::EnvDraw;
use crate::mesh_memo::{ContentKey, KEEP_BUILDS, MeshMemo, PackedTris};
use crate::scene_resources::SceneResources;

/// Half a standing character's height, world units (the mesh is ~130 tall).
///
/// The fade has two halves that must name the SAME point: the visibility
/// gate ray-casts to it, and the host stages it as the shader's focus. Both
/// hosts used to spell it out locally, and the browser page's focus read the
/// actor's own `world_y` while its gate read the floor tier, so on any tile
/// where the two differ the dissolve hole sat off the character.
pub const HALF_CHAR_HEIGHT: f32 = 65.0;

/// Fraction of the remaining gap the fade strength closes per frame.
pub const FADE_STRENGTH_EASE: f32 = 0.25;
/// Below this distance from its target the strength snaps onto it; a
/// strength at or below it is not staged at all.
pub const FADE_STRENGTH_SNAP: f32 = 0.01;

/// The fade's per-frame **strength ramp**: eased toward the visibility gate's
/// verdict a quarter of the gap per frame so the screen-door dissolves in and
/// out instead of popping while the gate flips at cover edges.
///
/// One value per host, stepped once per drawn field frame. Both play hosts
/// used to carry their own copy of the ease and the snap (the page in JS).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FadeRamp {
    strength: f32,
}

impl FadeRamp {
    /// The current strength, `0.0..=1.0`.
    pub fn strength(&self) -> f32 {
        self.strength
    }

    /// Drop to zero: the fade did not arm this frame.
    pub fn reset(&mut self) {
        self.strength = 0.0;
    }

    /// Step one frame toward `fully_hidden`'s target and answer the strength
    /// to stage, `None` when it is too faint to stage.
    pub fn step(&mut self, fully_hidden: bool) -> Option<f32> {
        let target = if fully_hidden { 1.0 } else { 0.0 };
        let mut s = self.strength + (target - self.strength) * FADE_STRENGTH_EASE;
        if (s - target).abs() < FADE_STRENGTH_SNAP {
            s = target;
        }
        self.strength = s;
        (s > FADE_STRENGTH_SNAP).then_some(s)
    }
}

/// Vertical half-extent of the sample cross (world units): head/hip samples
/// sit this far above/below the body centre. The character mesh is ~130
/// units tall; sampling slightly inside the extremes keeps a grazing floor
/// edge or low kerb from counting the whole character as visible.
pub const SAMPLE_HALF_HEIGHT: f32 = 55.0;

/// Lateral half-extent of the sample cross (world units), applied
/// perpendicular to the eye ray in the ground plane - the shoulder samples.
pub const SAMPLE_HALF_WIDTH: f32 = 25.0;

/// Segment-parameter trim: intersections within this fraction of either
/// endpoint are ignored, so the surface the player stands flush against
/// (or a near-plane sliver at the eye) cannot self-occlude the test.
const SEG_T_MIN: f32 = 0.002;
const SEG_T_MAX: f32 = 0.998;

/// Minimum opaque-texel fraction (over the prim's UV bbox - see
/// `Vram::prim_opaque_fraction`) for a textured prim to count as an
/// occluder. Below it the prim is a cutout the shaders discard per texel:
/// visually see-through, so it must not arm the gate.
pub const OCCLUDER_MIN_OPACITY: f32 = 0.55;

/// The draw an occluder range was instanced from, as a host's per-frame
/// draw gate sees it: which list of [`FieldOccluders::build`] it came from
/// (the hosts pass `[terrain, placements]`), its crop key and its world
/// position. [`FieldOccluders::fully_occluded_where`] hands it to the host's
/// gate, so a draw the visible-tile crop or the actor cull dropped this frame
/// cannot hide the character.
///
/// A placed draw also carries the two keys the hosts' own draw loops test
/// before they draw it: its windowed static-object key ([`Self::window`],
/// the sub-area window sweep's ownership, `field_env::placed_window_key`) and
/// its per-object key ([`Self::object`], `field_env::placed_object_key`), so
/// an object off the windowed list or parked at the hide box occludes no
/// more than it draws.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OccluderDraw {
    /// Index of the draw list in [`FieldOccluders::build`]'s `draw_lists`.
    pub list: usize,
    /// The draw's visible-tile crop key.
    pub key: crate::field_view_window::CellKey,
    /// The draw's world X (retail units).
    pub world_x: i32,
    /// The draw's world Z (retail units).
    pub world_z: i32,
    /// The draw's windowed static-object key: `Some` for a placed draw the
    /// sub-area window sweep owns, `None` for one the scene-init sweep owns
    /// and for every terrain draw.
    pub window: Option<crate::field_env::PlacedWindowKey>,
    /// The draw's per-object key (`World::hidden_object_records` is keyed
    /// on it): `Some` for a bound placed draw, `None` otherwise.
    pub object: Option<usize>,
}

/// How wide a hole the fade opens in a draw ([`FadeDraws::hole`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FadeHole {
    /// Upright walls and nothing else: the wide circle, so what the character
    /// is walking toward shows as well.
    Wide = 1,
    /// A mesh with ground or a roof in it: the character and a rim. The wide
    /// circle dissolved a cliff's whole grass top with the lip that hid the
    /// character, and nothing is modelled under grass but a flat brown tile.
    Body = 2,
}

/// How far up a triangle's drawn side must face to be ground or a roof
/// rather than a wall (the cosine off straight up), and the share of a
/// mesh's drawn area that makes it one that holds some.
const FLAT_UP: f32 = 0.35;
const FLAT_SHARE: f32 = 0.05;

/// A static draw's key in a [`FadeDraws`]: its list and object-grid cell.
type DrawKey = (u8, (u8, u8));

/// The draws the fade may dissolve this frame: every static draw with a
/// triangle on one of the gate's eye-to-body segments, keyed by the list it
/// came from ([`OCCLUDER_LIST_TERRAIN`] / [`OCCLUDER_LIST_PLACEMENTS`]) and
/// its object-grid cell ([`crate::field_env::EnvDraw::cell`]).
///
/// The fade's screen-space circle says *where* on screen the hole opens; this
/// set says *which meshes* it may open in. A wall beside or behind the
/// character projects inside the circle and nearer than the character just
/// as the wall in front does, so without the set the whole neighbourhood
/// dissolved once anything at all hid the character. With it only the
/// meshes that stand between the eye and the body open up.
///
/// Keyed on `(list, cell)` rather than on a draw index because the hosts
/// re-bake the static lists into their own per-host draw lists (split into
/// textured and colour halves, posed props, lit copies); every one of those
/// keeps the source draw's cell. A cell's several draws (a multi-object
/// record) fade together, as one object.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FadeDraws {
    keys: Vec<(DrawKey, FadeHole)>,
    /// The per-object keys ([`OccluderDraw::object`]) of the placed draws in
    /// the set: a posed prop's draw carries only its object key.
    objects: Vec<(usize, FadeHole)>,
}

impl FadeDraws {
    /// Whether the draw of `list` at `cell` may fade.
    pub fn contains(&self, list: usize, cell: (u8, u8)) -> bool {
        self.hole(list, cell).is_some()
    }

    /// The hole the fade opens in the draw of `list` at `cell`, if it may
    /// fade.
    pub fn hole(&self, list: usize, cell: (u8, u8)) -> Option<FadeHole> {
        let key = (u8::try_from(list).ok()?, cell);
        let at = self.keys.binary_search_by_key(&key, |k| k.0).ok()?;
        Some(self.keys[at].1)
    }

    /// Whether the placed object keyed `object`
    /// (`field_env::placed_object_key`, the key a posed prop draws under)
    /// may fade.
    pub fn contains_object(&self, object: usize) -> bool {
        self.object_hole(object).is_some()
    }

    /// [`Self::hole`] for the placed object keyed `object`.
    pub fn object_hole(&self, object: usize) -> Option<FadeHole> {
        let at = self.objects.binary_search_by_key(&object, |o| o.0).ok()?;
        Some(self.objects[at].1)
    }

    /// No draw may fade.
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// How many `(list, cell)` keys the set holds (diagnostics).
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    /// Add `d`. A key several draws share takes the smaller hole of theirs.
    fn insert(&mut self, d: &OccluderDraw, hole: FadeHole) {
        fn put<K: Ord + Copy>(list: &mut Vec<(K, FadeHole)>, key: K, hole: FadeHole) {
            match list.binary_search_by_key(&key, |k| k.0) {
                Ok(at) if hole == FadeHole::Body => list[at].1 = hole,
                Ok(_) => {}
                Err(at) => list.insert(at, (key, hole)),
            }
        }
        let Ok(l) = u8::try_from(d.list) else {
            return;
        };
        put(&mut self.keys, (l, d.key.cell), hole);
        if let Some(o) = d.object {
            put(&mut self.objects, o, hole);
        }
    }
}

/// One host's per-frame fade state: the strength ramp ([`FadeRamp`]) and the
/// draws the fade may dissolve ([`FadeDraws`]).
///
/// The set is the last one the gate armed with, held while the ramp eases
/// out, so the meshes that were opening close again instead of snapping
/// shut the frame the character steps clear; it empties when the strength
/// reaches zero. Both play hosts step one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FadeFrame {
    ramp: FadeRamp,
    draws: FadeDraws,
}

impl FadeFrame {
    /// The current strength, `0.0..=1.0`.
    pub fn strength(&self) -> f32 {
        self.ramp.strength()
    }

    /// The draws the fade may dissolve this frame.
    pub fn draws(&self) -> &FadeDraws {
        &self.draws
    }

    /// Drop to zero: the fade did not arm this frame.
    pub fn reset(&mut self) {
        self.ramp.reset();
        self.draws = FadeDraws::default();
    }

    /// Step one frame on the gate's verdict
    /// ([`FieldOccluders::occluding_draws_where`]: `Some` = the character
    /// is completely hidden, by these draws) and answer the strength to
    /// stage, `None` when it is too faint to stage.
    pub fn step(&mut self, verdict: Option<FadeDraws>) -> Option<f32> {
        let hidden = verdict.is_some();
        if let Some(d) = verdict {
            self.draws = d;
        }
        let s = self.ramp.step(hidden);
        if s.is_none() {
            self.draws = FadeDraws::default();
        }
        s
    }
}

/// The list index [`FieldOccluders::build`]'s callers give the terrain draws.
pub const OCCLUDER_LIST_TERRAIN: usize = 0;
/// The list index [`FieldOccluders::build`]'s callers give the placed objects.
pub const OCCLUDER_LIST_PLACEMENTS: usize = 1;

/// One instanced draw's triangle range + world AABB (the broad phase).
#[derive(Debug, PartialEq)]
struct DrawRange {
    lo: [f32; 3],
    hi: [f32; 3],
    start: usize,
    end: usize,
    /// Source mesh identity (diagnostics - see [`FieldOccluders::first_hit`]).
    res_tmd: usize,
    /// Whether this draw can arm the gate. A posed (animated) prop cannot:
    /// its rest-pose triangles are not where its clip draws it. It still
    /// joins the fade's mesh set ([`FieldOccluders::occluding_draws_where`]),
    /// so a door hung on a dissolving house dissolves with it.
    arms: bool,
    /// The hole the fade opens in it.
    hole: FadeHole,
    /// The draw it was instanced from.
    source: OccluderDraw,
}

/// Each mesh's occluder triangles, by its bytes and the VRAM they were
/// gated against ([`crate::mesh_memo`]).
static OCCLUDER_MEMO: MeshMemo<PackedTris> = MeshMemo::new(64 << 20).keeping(KEEP_BUILDS);

/// `rt`'s occluder triangles, kept by content.
pub(crate) fn occluder_mesh(
    rt: &crate::scene_resources::ResolvedTmd,
    res: &SceneResources,
) -> std::sync::Arc<PackedTris> {
    let key = ContentKey::of_mesh_in_vram(&rt.tmd, &rt.raw, &res.vram);
    OCCLUDER_MEMO.get_or(key, || {
        let (positions, indices) = occluder_triangles(rt, &res.vram);
        let t = PackedTris::new(&positions, &indices);
        let bytes = t.bytes();
        (t, bytes)
    })
}

/// [`FieldOccluders::build_with_binds`] a part at a time, for a host whose
/// frames share the thread.
#[derive(Default)]
pub struct OccluderJob {
    started: bool,
    /// The draw to look at next, counted over every list.
    at: usize,
    /// Each drawn mesh's triangles; `None` for a mesh the scene has not.
    meshes: std::collections::HashMap<usize, Option<std::sync::Arc<PackedTris>>>,
    /// Whether [`Self::meshes`] is whole: the draws are being instanced.
    placing: bool,
    out: FieldOccluders,
}

impl OccluderJob {
    /// Take in about `work` triangles, over the same draws, binds and VRAM
    /// every time. `true` while more is left.
    pub fn step_with_binds(
        &mut self,
        draw_lists: &[&[EnvDraw]],
        res: &SceneResources,
        binds: Option<&std::collections::HashMap<(u8, u8), crate::field_env::ObjectBind>>,
        work: usize,
    ) -> bool {
        if !std::mem::replace(&mut self.started, true) {
            OCCLUDER_MEMO.begin_build();
            crate::mesh_memo::begin_keys_build();
        }
        let draws = || {
            let lists = draw_lists.iter().enumerate();
            lists.flat_map(|(list, draws)| draws.iter().map(move |d| (list, d)))
        };
        let mut done = 0;
        if !self.placing {
            for (_, d) in draws().skip(self.at) {
                self.at += 1;
                let Self { meshes, .. } = self;
                meshes.entry(d.res_tmd).or_insert_with(|| {
                    let t = res.tmds.get(d.res_tmd)?;
                    // Its key reads the mesh and the texels it samples.
                    done += t.raw.len() / 16;
                    Some(occluder_mesh(t, res))
                });
                if done >= work {
                    return true;
                }
            }
            let tris = |d: &EnvDraw| Some(self.meshes.get(&d.res_tmd)?.as_ref()?.len());
            self.out
                .tris
                .reserve(draws().filter_map(|(_, d)| tris(d)).sum());
            (self.at, self.placing) = (0, true);
        }
        for (list, d) in draws().skip(self.at) {
            if done >= work {
                return true;
            }
            self.at += 1;
            if let Some(Some(m)) = self.meshes.get(&d.res_tmd) {
                self.out.add_tris_bound(m.iter(), d, list, binds);
                done += m.len();
            }
        }
        false
    }

    /// The set, once [`Self::step_with_binds`] has nothing left.
    pub fn finish(self) -> FieldOccluders {
        self.out
    }
}

/// One mesh's occluder triangles in object space (both halves, the
/// filters [`FieldOccluders::build`] lists applied): positions and the
/// kept triangles' indices.
fn occluder_triangles(
    rt: &crate::scene_resources::ResolvedTmd,
    vram: &psx_tim::Vram,
) -> (Vec<[f32; 3]>, Vec<u32>) {
    let semi = legaia_tmd::mesh::TSB_SEMI_TRANSPARENT_BIT;
    // By palette, page and box of UVs, which is all either test reads: most
    // of a mesh's prims repeat a few.
    let mut opaque: legaia_tmd::mesh::FastMap<(u16, u16, [u8; 4]), bool> = Default::default();
    let mesh = legaia_tmd::mesh::tmd_to_vram_mesh_filtered_no_normals(
        &rt.tmd,
        &rt.raw,
        |cba, tsb, uvs| {
            let uv_box = (uvs.iter()).fold([u8::MAX, 0, u8::MAX, 0], |b, &(u, v)| {
                [b[0].min(u), b[1].max(u), b[2].min(v), b[3].max(v)]
            });
            *opaque.entry((cba, tsb, uv_box)).or_insert_with(|| {
                vram.prim_has_texture_data(cba, tsb, uvs)
                    && vram.prim_opaque_fraction(cba, tsb, uvs) >= OCCLUDER_MIN_OPACITY
            })
        },
    );
    let mut positions = mesh.positions;
    let mut indices = Vec::with_capacity(mesh.indices.len());
    // ABE gate on the BUILT stream: the filter closure above receives the
    // prim's raw TSB, but the ABE enable is a mode-byte bit the builder
    // packs into the per-vertex attribute afterwards - so the
    // semi-transparency exclusion must read the packed cba_tsb, not the
    // closure argument.
    for tri in mesh.indices.as_chunks::<3>().0 {
        let abe = mesh
            .cba_tsb
            .get(tri[0] as usize)
            .is_some_and(|ct| ct[1] & semi != 0);
        if !abe {
            indices.extend_from_slice(tri);
        }
    }
    let cmesh = legaia_tmd::mesh::tmd_to_color_mesh(&rt.tmd, &rt.raw);
    let base = positions.len() as u32;
    positions.extend_from_slice(&cmesh.positions);
    // Colour half: same ABE gate on the blend word (all corners of a prim
    // share one word).
    for tri in cmesh.indices.as_chunks::<3>().0 {
        let abe = cmesh
            .blend
            .get(tri[0] as usize)
            .is_some_and(|w| w & semi != 0);
        if !abe {
            indices.extend(tri.iter().map(|i| i + base));
        }
    }
    (positions, indices)
}

/// The triangles `indices` makes of `positions`; one naming a corner past
/// the stream is left out.
fn mesh_tris<'a>(
    positions: &'a [[f32; 3]],
    indices: &'a [u32],
) -> impl Iterator<Item = [[f32; 3]; 3]> + 'a {
    (indices.as_chunks::<3>().0.iter()).filter_map(|t| {
        let corner = |i: u32| positions.get(i as usize).copied();
        Some([corner(t[0])?, corner(t[1])?, corner(t[2])?])
    })
}

/// World-space static-occluder set for one assembled field scene.
#[derive(Debug, Default, PartialEq)]
pub struct FieldOccluders {
    /// Instanced triangles, retail Y-down world space.
    tris: Vec<[[f32; 3]; 3]>,
    draws: Vec<DrawRange>,
}

impl FieldOccluders {
    /// Build from the scene's resolved static draw lists (terrain +
    /// placements) and the parsed TMD pool. Per distinct `res_tmd`, the
    /// textured and untextured halves are concatenated into one triangle
    /// stream (the both-halves union `coplanar_draws` walks), then
    /// instanced per draw with retail's `T * Ry` (unit scale - no
    /// placement scales; see `field_env`). Animated draws join the set at
    /// their rest pose but never arm the gate ([`DrawRange::arms`]).
    ///
    /// Both halves are filtered past the raw triangle walk, because "in
    /// the draw list" is not "hides the character":
    ///
    /// * **semi-transparent (ABE) prims are not occluders** - a blended
    ///   surface is see-through by construction (the keikoku canyon's mist
    ///   veils span the whole corridor and armed the gate while the
    ///   character was plainly on screen). Textured half: TSB bit 15
    ///   ([`legaia_tmd::mesh::TSB_SEMI_TRANSPARENT_BIT`]); colour half:
    ///   the same bit on the per-vertex blend word.
    /// * the VRAM-coverage filter (`Vram::prim_has_texture_data`, the same
    ///   predicate the renderers' mesh builds use) - a prim whose texture
    ///   data never loaded is never drawn, so it must never occlude;
    /// * an **opacity floor** (`Vram::prim_opaque_fraction` >=
    ///   [`OCCLUDER_MIN_OPACITY`]) - a prim that draws but whose texels are
    ///   mostly the transparent `0x0000` word is a cutout the shaders
    ///   `discard` per texel (foliage, grates, tile skirts); the character
    ///   reads straight through it on screen, so it must not arm the gate.
    ///
    /// Each mesh's filtered triangles are kept by content across builds
    /// ([`OCCLUDER_MEMO`]), so a scene rebuilt from the same meshes and VRAM
    /// derives them once.
    pub fn build(draw_lists: &[&[EnvDraw]], res: &SceneResources) -> Self {
        Self::build_with_binds(draw_lists, res, None)
    }

    /// [`Self::build`] with the scene's object binds, which key each draw of
    /// the [`OCCLUDER_LIST_PLACEMENTS`] list ([`OccluderDraw::window`],
    /// [`OccluderDraw::object`]) the way the hosts key the draws they draw.
    pub fn build_with_binds(
        draw_lists: &[&[EnvDraw]],
        res: &SceneResources,
        binds: Option<&std::collections::HashMap<(u8, u8), crate::field_env::ObjectBind>>,
    ) -> Self {
        let mut job = OccluderJob::default();
        while job.step_with_binds(draw_lists, res, binds, usize::MAX) {}
        job.finish()
    }

    /// Instance one mesh's triangles under an [`EnvDraw`] transform and add
    /// them to the occluder set. Public so tests (and future hosts holding
    /// raw geometry) can compose a set without a [`SceneResources`].
    pub fn add_instanced_mesh(&mut self, positions: &[[f32; 3]], indices: &[u32], d: &EnvDraw) {
        self.add_instanced_mesh_from(positions, indices, d, 0);
    }

    /// [`Self::add_instanced_mesh_from`] keyed by the scene's object binds: a
    /// draw of [`OCCLUDER_LIST_PLACEMENTS`] carries its windowed static-object
    /// key and its per-object key ([`OccluderDraw::window`],
    /// [`OccluderDraw::object`]), as [`Self::build_with_binds`] keys it.
    pub fn add_instanced_mesh_bound(
        &mut self,
        positions: &[[f32; 3]],
        indices: &[u32],
        d: &EnvDraw,
        list: usize,
        binds: Option<&std::collections::HashMap<(u8, u8), crate::field_env::ObjectBind>>,
    ) {
        self.add_tris_bound(mesh_tris(positions, indices), d, list, binds);
    }

    fn add_tris_bound(
        &mut self,
        tris: impl Iterator<Item = [[f32; 3]; 3]>,
        d: &EnvDraw,
        list: usize,
        binds: Option<&std::collections::HashMap<(u8, u8), crate::field_env::ObjectBind>>,
    ) {
        let start = self.draws.len();
        self.add_tris(tris, d, list);
        if list == OCCLUDER_LIST_PLACEMENTS
            && let Some(dr) = self.draws.get_mut(start)
        {
            dr.source.window = crate::field_env::placed_window_key(d, binds);
            dr.source.object = crate::field_env::placed_object_key(d, binds);
        }
    }

    /// [`Self::add_instanced_mesh`] for a draw of `list`
    /// ([`OccluderDraw::list`]).
    pub fn add_instanced_mesh_from(
        &mut self,
        positions: &[[f32; 3]],
        indices: &[u32],
        d: &EnvDraw,
        list: usize,
    ) {
        self.add_tris(mesh_tris(positions, indices), d, list);
    }

    fn add_tris(&mut self, tris: impl Iterator<Item = [[f32; 3]; 3]>, d: &EnvDraw, list: usize) {
        // The draw's own placement (`Rx * Ry * Rz` then the world position,
        // `EnvDraw::place_point`), so a tilted placement occludes where it is
        // drawn rather than where a yaw-only bake would stand it.
        let xf = d.placer();
        let arms = d.anim_id == 0;
        let start = self.tris.len();
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        // The drawn area, and the part of it that faces up.
        let (mut area, mut flat) = (0.0f32, 0.0f32);
        for tri in tris {
            let w = tri.map(xf);
            if faces_only_down(&w) {
                continue;
            }
            let n = cross(sub(w[1], w[0]), sub(w[2], w[0]));
            let size = dot(n, n).sqrt();
            area += size;
            if n[1] > FLAT_UP * size {
                flat += size;
            }
            for v in &w {
                for ax in 0..3 {
                    lo[ax] = lo[ax].min(v[ax]);
                    hi[ax] = hi[ax].max(v[ax]);
                }
            }
            self.tris.push(w);
        }
        if self.tris.len() > start {
            self.draws.push(DrawRange {
                lo,
                hi,
                start,
                end: self.tris.len(),
                res_tmd: d.res_tmd,
                arms,
                hole: if flat > FLAT_SHARE * area {
                    FadeHole::Body
                } else {
                    FadeHole::Wide
                },
                source: OccluderDraw {
                    list,
                    key: crate::field_view_window::CellKey::of_draw_reaching(
                        d,
                        crate::field_view_window::reach_of_extent(
                            d.cell,
                            [lo[0], lo[2]],
                            [hi[0], hi[2]],
                        ),
                    ),
                    world_x: d.world_x,
                    world_z: d.world_z,
                    window: None,
                    object: None,
                },
            });
        }
    }

    /// No occluders collected (scene without static env geometry). The gate
    /// then never arms - with nothing to ray-cast, "fully occluded" is
    /// unprovable and the fade stays off rather than guessing.
    pub fn is_empty(&self) -> bool {
        self.tris.is_empty()
    }

    /// Total instanced triangle count (diagnostics / logs).
    pub fn triangle_count(&self) -> usize {
        self.tris.len()
    }

    /// Is the open segment `eye -> point` blocked by any occluder triangle?
    /// Both endpoints are trimmed by [`SEG_T_MIN`]/[`SEG_T_MAX`] so surfaces
    /// flush against either end don't self-occlude.
    pub fn segment_blocked(&self, eye: [f32; 3], point: [f32; 3]) -> bool {
        self.segment_blocked_where(eye, point, &|_| true)
    }

    /// [`Self::segment_blocked`] over the draws `drawn` keeps.
    fn segment_blocked_where(
        &self,
        eye: [f32; 3],
        point: [f32; 3],
        drawn: &dyn Fn(&OccluderDraw) -> bool,
    ) -> bool {
        let dir = [point[0] - eye[0], point[1] - eye[1], point[2] - eye[2]];
        for dr in &self.draws {
            if !dr.arms || !segment_hits_aabb(eye, dir, dr.lo, dr.hi) || !drawn(&dr.source) {
                continue;
            }
            for tri in &self.tris[dr.start..dr.end] {
                if segment_hits_triangle(eye, dir, tri) {
                    return true;
                }
            }
        }
        false
    }

    /// How many of `segments` a drawn, opaque face stands on.
    pub fn blocked_count(
        &self,
        segments: impl IntoIterator<Item = ([f32; 3], [f32; 3])>,
        drawn: impl Fn(&OccluderDraw) -> bool,
    ) -> usize {
        segments
            .into_iter()
            .filter(|(from, to)| self.segment_blocked_where(*from, *to, &drawn))
            .count()
    }

    /// The 5-point body sample cross: centre, head, hips, and both
    /// shoulders (lateral = perpendicular to the eye ray in the ground
    /// plane). `centre` is the body centre in retail Y-down world
    /// coordinates (up = negative Y).
    pub fn sample_points(eye: [f32; 3], centre: [f32; 3]) -> [[f32; 3]; 5] {
        // Lateral axis: perpendicular to eye->centre in the XZ plane.
        let dx = centre[0] - eye[0];
        let dz = centre[2] - eye[2];
        let len = (dx * dx + dz * dz).sqrt().max(1e-3);
        let (px, pz) = (-dz / len, dx / len);
        [
            centre,
            // Y-down world: head is negative-Y of the centre.
            [centre[0], centre[1] - SAMPLE_HALF_HEIGHT, centre[2]],
            [centre[0], centre[1] + SAMPLE_HALF_HEIGHT * 0.7, centre[2]],
            [
                centre[0] + px * SAMPLE_HALF_WIDTH,
                centre[1],
                centre[2] + pz * SAMPLE_HALF_WIDTH,
            ],
            [
                centre[0] - px * SAMPLE_HALF_WIDTH,
                centre[1],
                centre[2] - pz * SAMPLE_HALF_WIDTH,
            ],
        ]
    }

    /// Per-sample verdicts of the 5-point cross (diagnostics; order matches
    /// [`Self::sample_points`]: centre, head, hips, shoulder+, shoulder-).
    pub fn sample_hits(&self, eye: [f32; 3], centre: [f32; 3]) -> [bool; 5] {
        let pts = Self::sample_points(eye, centre);
        std::array::from_fn(|i| self.segment_blocked(eye, pts[i]))
    }

    /// Diagnostics: the blocking triangle + its source `res_tmd` for the
    /// first hit on `eye -> point` (any draw order - not the nearest).
    pub fn first_hit(&self, eye: [f32; 3], point: [f32; 3]) -> Option<([[f32; 3]; 3], usize)> {
        let dir = [point[0] - eye[0], point[1] - eye[1], point[2] - eye[2]];
        for dr in &self.draws {
            if !dr.arms || !segment_hits_aabb(eye, dir, dr.lo, dr.hi) {
                continue;
            }
            for tri in &self.tris[dr.start..dr.end] {
                if segment_hits_triangle(eye, dir, tri) {
                    return Some((*tri, dr.res_tmd));
                }
            }
        }
        None
    }

    /// Every triangle the ray `eye + t * dir`, `t` in `0..=1`, passes through
    /// from its drawn side, nearest first: what the lens looks at along one
    /// pixel (diagnostics, and the fade's own measure).
    pub fn crossings(
        &self,
        eye: [f32; 3],
        dir: [f32; 3],
        drawn: impl Fn(&OccluderDraw) -> bool,
    ) -> Vec<Crossing> {
        let mut out = Vec::new();
        for dr in &self.draws {
            if !segment_hits_aabb(eye, dir, dr.lo, dr.hi) || !drawn(&dr.source) {
                continue;
            }
            for tri in &self.tris[dr.start..dr.end] {
                if let Some(t) = segment_triangle(eye, dir, tri) {
                    let n = cross(sub(tri[1], tri[0]), sub(tri[2], tri[0]));
                    out.push(Crossing {
                        t,
                        up: n[1] / dot(n, n).sqrt().max(1e-6),
                        draw: dr.source,
                        tri: *tri,
                    });
                }
            }
        }
        out.sort_by(|a, b| a.t.total_cmp(&b.t));
        out
    }

    /// The gate: is the character **completely** occluded from `eye`?
    /// Arms only when every sample of the 5-point cross is blocked.
    pub fn fully_occluded(&self, eye: [f32; 3], centre: [f32; 3]) -> bool {
        self.fully_occluded_where(eye, centre, |_| true)
    }

    /// The gate and the fade's mesh set in one: `Some` with every draw that
    /// stands on one of the 5-point cross's segments when the character is
    /// completely hidden ([`Self::fully_occluded_where`]), `None` otherwise.
    ///
    /// The set is what keeps the fade off the walls beside and behind the
    /// character: only a draw with a triangle between the eye and the body
    /// may dissolve ([`FadeDraws`]).
    pub fn occluding_draws_where(
        &self,
        eye: [f32; 3],
        centre: [f32; 3],
        drawn: impl Fn(&OccluderDraw) -> bool,
    ) -> Option<FadeDraws> {
        self.occluding_draws_over_ground(eye, centre, drawn, |_, _| false)
    }

    /// [`Self::occluding_draws_where`] with the walk ground, which is in no
    /// draw list here: `ground_hides(eye, point)` says whether the floor
    /// stands over that segment. It is asked for the hips alone, and only once
    /// the draws hide the rest of the body: a character on a path sunk behind a
    /// lip shows nothing when the lip hides the head and the slope under it
    /// hides the legs. The ground itself never dissolves.
    pub fn occluding_draws_over_ground(
        &self,
        eye: [f32; 3],
        centre: [f32; 3],
        drawn: impl Fn(&OccluderDraw) -> bool,
        ground_hides: impl Fn([f32; 3], [f32; 3]) -> bool,
    ) -> Option<FadeDraws> {
        const HIPS: usize = 2;
        let hidden = !self.is_empty()
            && Self::sample_points(eye, centre)
                .iter()
                .enumerate()
                // The hips last: the ground is the dearer question.
                .filter(|&(i, _)| i != HIPS)
                .all(|(_, p)| self.segment_blocked_where(eye, *p, &drawn))
            && {
                let hips = Self::sample_points(eye, centre)[HIPS];
                self.segment_blocked_where(eye, hips, &drawn) || ground_hides(eye, hips)
            };
        if !hidden {
            return None;
        }
        let mut out = FadeDraws::default();
        for p in Self::sample_points(eye, centre) {
            let dir = [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]];
            for dr in &self.draws {
                let had = out.hole(dr.source.list, dr.source.key.cell);
                if (had.is_some_and(|h| h == dr.hole || h == FadeHole::Body)
                    && dr.source.object.is_none_or(|o| out.contains_object(o)))
                    || !segment_hits_aabb(eye, dir, dr.lo, dr.hi)
                    || !drawn(&dr.source)
                {
                    continue;
                }
                if self.tris[dr.start..dr.end]
                    .iter()
                    .any(|tri| segment_hits_triangle(eye, dir, tri))
                {
                    out.insert(&dr.source, dr.hole);
                }
            }
        }
        Some(out)
    }

    /// [`Self::fully_occluded`] against only the draws `drawn` says this
    /// frame draws. The set is built once per scene from every static draw,
    /// but the visible-tile crop and the actor cull drop draws per frame; a
    /// dropped wall is not on screen, so it must not open a hole over the
    /// character. Both hosts pass the same gate
    /// (`engine-world-views::field_view_window::OccluderGate`).
    pub fn fully_occluded_where(
        &self,
        eye: [f32; 3],
        centre: [f32; 3],
        drawn: impl Fn(&OccluderDraw) -> bool,
    ) -> bool {
        if self.is_empty() {
            return false;
        }
        Self::sample_points(eye, centre)
            .iter()
            .all(|p| self.segment_blocked_where(eye, *p, &drawn))
    }
}

/// One triangle on a ray ([`FieldOccluders::crossings`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crossing {
    /// Where along the ray, `0` at the eye.
    pub t: f32,
    /// How far the drawn side faces up: `1` a floor, `0` a wall, `-1` a
    /// ceiling.
    pub up: f32,
    /// The draw it is part of.
    pub draw: OccluderDraw,
    pub tri: [[f32; 3]; 3],
}

/// Slab test: does the segment `a + t*dir`, `t in [SEG_T_MIN, SEG_T_MAX]`,
/// pierce the AABB?
fn segment_hits_aabb(a: [f32; 3], dir: [f32; 3], lo: [f32; 3], hi: [f32; 3]) -> bool {
    let (mut t0, mut t1) = (SEG_T_MIN, SEG_T_MAX);
    for ax in 0..3 {
        if dir[ax].abs() < 1e-6 {
            if a[ax] < lo[ax] || a[ax] > hi[ax] {
                return false;
            }
            continue;
        }
        let inv = 1.0 / dir[ax];
        let (mut ta, mut tb) = ((lo[ax] - a[ax]) * inv, (hi[ax] - a[ax]) * inv);
        if ta > tb {
            std::mem::swap(&mut ta, &mut tb);
        }
        t0 = t0.max(ta);
        t1 = t1.min(tb);
        if t0 > t1 {
            return false;
        }
    }
    true
}

/// Whether a world-space triangle is a flat face wound to be seen only from
/// beneath (a ceiling's underside): its visible side, `-cross(e1, e2)` of the
/// emitted winding, points straight down (`+Y`, the frame is Y-down).
///
/// The field pass culls back faces (`camera_frame::nclip_cull_mode`), so
/// from any eye above such a face it is not drawn, and the gate's segments
/// all come down from the eye to the player: a face of this kind can never
/// be what hides the character. Left in, a pack map's ceiling under the
/// follow camera's eye blocked every sample and armed the fade over a
/// plainly visible player.
fn faces_only_down(t: &[[f32; 3]; 3]) -> bool {
    let c = cross(sub(t[1], t[0]), sub(t[2], t[0]));
    let len = dot(c, c).sqrt();
    len > 1e-6 && -c[1] / len > 0.99
}

/// Möller-Trumbore, **one-sided**, over the trimmed segment parameter range:
/// a triangle counts only when the segment's start (the eye) is on its
/// visible side, `-cross(e1, e2)` of the emitted winding - the side
/// [`faces_only_down`] names too.
///
/// The field pass culls back faces (`camera_frame::nclip_cull_mode` arms
/// retail's NCLIP rejection on every field draw; a double-sided prim is a
/// pair of opposed copies, `legaia_tmd::mesh::mark_double_sided_pairs`), so
/// a triangle whose back faces the eye is not drawn and the camera sees
/// straight through it. Counted anyway, it hid the character from an eye
/// that saw them plainly: a follow camera orbited out past a scene's sky
/// shell looks through the shell's culled outside, and the gate armed the
/// fade over every wall around the character.
///
/// `det = dot(e1, cross(dir, e2)) = -dot(dir, cross(e1, e2))`, so the eye
/// sits on the visible side exactly when the segment runs along the face
/// normal, `det < 0`.
fn segment_hits_triangle(a: [f32; 3], dir: [f32; 3], tri: &[[f32; 3]; 3]) -> bool {
    segment_triangle(a, dir, tri).is_some()
}

/// [`segment_hits_triangle`], answering where along the segment.
fn segment_triangle(a: [f32; 3], dir: [f32; 3], tri: &[[f32; 3]; 3]) -> Option<f32> {
    let e1 = sub(tri[1], tri[0]);
    let e2 = sub(tri[2], tri[0]);
    let p = cross(dir, e2);
    let det = dot(e1, p);
    if det > -1e-8 {
        return None;
    }
    let inv = 1.0 / det;
    let s = sub(a, tri[0]);
    let u = dot(s, p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = cross(s, e1);
    let v = dot(dir, q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = dot(e2, q) * inv;
    (SEG_T_MIN..=SEG_T_MAX).contains(&t).then_some(t)
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field_env::EnvDraw;

    fn draw_at(x: i32, y: i32, z: i32, rot_y: u16) -> EnvDraw {
        EnvDraw {
            env_slot: 0,
            res_tmd: 0,
            world_x: x,
            world_y: y,
            world_z: z,
            rot_y,
            rot_x: 0,
            rot_z: 0,
            anim_id: 0,
            anchor: (0, 0),
            floor: Default::default(),
            cell: (0, 0),
            cull_radius: 0,
            far_corner_order: false,
            near_reject_exempt: false,
            view_skip: 0,
        }
    }

    /// A wall quad in the local XY plane (facing +/-Z), 400 wide x 800
    /// tall: high enough that the eye-to-player segment (which crosses the
    /// wall plane well above the player's own height) stays inside it.
    fn wall() -> (Vec<[f32; 3]>, Vec<u32>) {
        let p = vec![
            [-200.0, -400.0, 0.0],
            [200.0, -400.0, 0.0],
            [200.0, 400.0, 0.0],
            [-200.0, 400.0, 0.0],
        ];
        (p, vec![0, 1, 2, 0, 2, 3])
    }

    const EYE: [f32; 3] = [0.0, -500.0, -1000.0];
    const PLAYER: [f32; 3] = [0.0, -65.0, 500.0];

    fn set_with_wall_at(z: i32) -> FieldOccluders {
        let (p, i) = wall();
        let mut o = FieldOccluders::default();
        o.add_instanced_mesh(&p, &i, &draw_at(0, 0, z, 0));
        o
    }

    /// A wall crossing the corridor blocks every sample; the gate arms.
    #[test]
    fn wall_across_the_corridor_arms_the_gate() {
        let o = set_with_wall_at(0);
        assert!(o.segment_blocked(EYE, PLAYER));
        assert!(o.fully_occluded(EYE, PLAYER));
    }

    /// A wall the frame does not draw (cropped or culled) hides nothing: the
    /// gate asks the host's draw test per occluder range, with the list and
    /// position of the draw it came from.
    #[test]
    fn an_undrawn_wall_does_not_arm_the_gate() {
        let (p, i) = wall();
        let mut o = FieldOccluders::default();
        o.add_instanced_mesh_from(&p, &i, &draw_at(0, 0, 0, 0), OCCLUDER_LIST_PLACEMENTS);
        assert!(o.fully_occluded_where(EYE, PLAYER, |_| true));
        assert!(!o.fully_occluded_where(EYE, PLAYER, |_| false));
        let seen = std::cell::Cell::new(None);
        o.fully_occluded_where(EYE, PLAYER, |d| {
            seen.set(Some(*d));
            true
        });
        let d = seen.get().expect("the gate asks about the wall");
        assert_eq!(d.list, OCCLUDER_LIST_PLACEMENTS);
        assert_eq!((d.world_x, d.world_z), (0, 0));
    }

    /// A placed draw carries the keys its host's own draw loop tests: a
    /// bindless anchor is the window sweep's (a window key, no object key),
    /// a bound one the init sweep's (no window key, an object key), and a
    /// terrain draw carries neither.
    #[test]
    fn a_placed_occluder_carries_its_window_and_object_keys() {
        use crate::field_env::{ObjectBind, PlacedWindowKey};
        let (p, i) = wall();
        let mut bound = draw_at(0, 0, 0, 0);
        bound.anchor = (3, 4);
        bound.cell = (3, 4);
        let free = draw_at(100, 0, 0, 0);
        let binds: std::collections::HashMap<(u8, u8), ObjectBind> = [(
            (3, 4),
            ObjectBind {
                record: 7,
                anim_id: 0,
            },
        )]
        .into_iter()
        .collect();
        let mut o = FieldOccluders::default();
        o.add_instanced_mesh_bound(&p, &i, &bound, OCCLUDER_LIST_PLACEMENTS, Some(&binds));
        o.add_instanced_mesh_bound(&p, &i, &free, OCCLUDER_LIST_PLACEMENTS, Some(&binds));
        o.add_instanced_mesh_bound(&p, &i, &free, OCCLUDER_LIST_TERRAIN, Some(&binds));
        let src: Vec<OccluderDraw> = o.draws.iter().map(|d| d.source).collect();
        assert_eq!(src[0].window, None);
        assert_eq!(
            src[0].object,
            Some(legaia_engine_field::field_channels::object_instance_key((
                3, 4
            )))
        );
        assert_eq!(src[1].window, Some(PlacedWindowKey::of_draw(&free)));
        assert_eq!(src[1].object, None);
        assert_eq!((src[2].window, src[2].object), (None, None));
    }

    /// The same wall BEHIND the player does not block (the segment ends at
    /// the player), and neither does one behind the eye.
    #[test]
    fn walls_outside_the_segment_do_not_block() {
        assert!(!set_with_wall_at(800).fully_occluded(EYE, PLAYER));
        assert!(!set_with_wall_at(-1500).fully_occluded(EYE, PLAYER));
    }

    /// A wall covering only one side of the body: the centre ray is blocked
    /// but a shoulder sample clears it - partial cover must NOT arm the
    /// gate ("not completely occluded" = no fade at all).
    #[test]
    fn partial_cover_does_not_arm_the_gate() {
        let (p, i) = wall();
        let mut o = FieldOccluders::default();
        // Shift the wall so its edge splits the body: covers centre +
        // right shoulder, leaves the left shoulder sample visible.
        o.add_instanced_mesh(&p, &i, &draw_at(-190, 0, 0, 0));
        assert!(o.segment_blocked(EYE, PLAYER));
        assert!(!o.fully_occluded(EYE, PLAYER));
    }

    /// A ceiling's underside (wound to face down) between the eye and the
    /// player is not an occluder; the same slab wound to face up - a roof
    /// the eye looks down on - is.
    #[test]
    fn an_underside_seen_from_above_does_not_arm_the_gate() {
        // A 4000-wide slab at Y -300 (between the eye at -500 and the
        // player at -65), perimeter-ordered so `-cross(e1, e2)` is `+Y`.
        let p = vec![
            [-2000.0, -300.0, -2000.0],
            [2000.0, -300.0, -2000.0],
            [2000.0, -300.0, 2000.0],
            [-2000.0, -300.0, 2000.0],
        ];
        let down = vec![0, 1, 2, 0, 2, 3];
        let up = vec![0, 2, 1, 0, 3, 2];
        let mut o = FieldOccluders::default();
        o.add_instanced_mesh(&p, &down, &draw_at(0, 0, 0, 0));
        assert!(o.is_empty(), "the underside is left out");
        assert!(!o.fully_occluded(EYE, PLAYER));
        let mut o = FieldOccluders::default();
        o.add_instanced_mesh(&p, &up, &draw_at(0, 0, 0, 0));
        assert!(o.fully_occluded(EYE, PLAYER), "a roof still hides");
    }

    /// Yaw instancing: the wall rotated a quarter turn lies along the
    /// corridor instead of across it - nothing blocks.
    #[test]
    fn rotated_wall_clears_the_corridor() {
        let (p, i) = wall();
        let mut o = FieldOccluders::default();
        o.add_instanced_mesh(&p, &i, &draw_at(0, 0, 0, 1024));
        assert!(!o.fully_occluded(EYE, PLAYER));
    }

    /// Animated draws are not occluders; an empty set never arms.
    #[test]
    fn animated_and_empty_sets_never_arm() {
        let o = FieldOccluders::default();
        assert!(o.is_empty());
        assert!(!o.fully_occluded(EYE, PLAYER));
    }

    /// A wall seen from its back hides nothing: the field pass culls back
    /// faces, so the camera looks straight through it (a sky panel the
    /// follow camera was orbited out past). The same wall wound to face the
    /// eye still hides the player.
    #[test]
    fn a_back_facing_wall_is_not_an_occluder() {
        let (p, _) = wall();
        // Emitted winding `0, 2, 1`: `-cross(e1, e2)` points +Z, away from
        // the eye at -Z.
        let back = vec![0, 2, 1, 0, 3, 2];
        let mut o = FieldOccluders::default();
        o.add_instanced_mesh(&p, &back, &draw_at(0, 0, 0, 0));
        assert!(!o.is_empty());
        assert!(!o.segment_blocked(EYE, PLAYER));
        assert!(!o.fully_occluded(EYE, PLAYER));
        assert_eq!(o.occluding_draws_where(EYE, PLAYER, |_| true), None);
        // From the far side the same triangles face the eye.
        let eye_behind = [0.0, -500.0, 2000.0];
        let player_front = [0.0, -65.0, -500.0];
        assert!(o.fully_occluded(eye_behind, player_front));
    }

    /// Only the draws on the eye-to-body segments may fade: the wall in
    /// front of the player is in the set; a wall beside them and one behind
    /// them - both inside any screen circle around the player, the one
    /// beside nearer the lens than they are - are not.
    #[test]
    fn only_the_walls_between_the_eye_and_the_player_may_fade() {
        let (p, i) = wall();
        let mut front = draw_at(0, 0, 0, 0);
        front.cell = (10, 10);
        // Beside: a wall along the corridor 400 units to the player's side.
        let mut beside = draw_at(400, 0, 300, 1024);
        beside.cell = (11, 10);
        // Behind: across the corridor past the player.
        let mut behind = draw_at(0, 0, 800, 0);
        behind.cell = (12, 10);
        let mut o = FieldOccluders::default();
        for d in [&front, &beside, &behind] {
            o.add_instanced_mesh_from(&p, &i, d, OCCLUDER_LIST_TERRAIN);
        }
        let set = o
            .occluding_draws_where(EYE, PLAYER, |_| true)
            .expect("the front wall hides the player");
        assert!(set.contains(OCCLUDER_LIST_TERRAIN, front.cell));
        assert!(!set.contains(OCCLUDER_LIST_TERRAIN, beside.cell));
        assert!(!set.contains(OCCLUDER_LIST_TERRAIN, behind.cell));
        assert!(!set.contains(OCCLUDER_LIST_PLACEMENTS, front.cell));
        assert_eq!(set.len(), 1);
        // Without the front wall nothing hides the player and nothing fades.
        let mut o = FieldOccluders::default();
        for d in [&beside, &behind] {
            o.add_instanced_mesh_from(&p, &i, d, OCCLUDER_LIST_TERRAIN);
        }
        assert_eq!(o.occluding_draws_where(EYE, PLAYER, |_| true), None);
    }

    /// Two walls stacked in front of the player both open; a wall the frame
    /// does not draw neither arms the gate nor joins the set.
    #[test]
    fn every_stacked_occluder_joins_the_set_and_undrawn_ones_do_not() {
        let (p, i) = wall();
        let mut near = draw_at(0, 0, -300, 0);
        near.cell = (1, 1);
        let mut far = draw_at(0, 0, 200, 0);
        far.cell = (2, 2);
        let mut o = FieldOccluders::default();
        o.add_instanced_mesh_from(&p, &i, &near, OCCLUDER_LIST_PLACEMENTS);
        o.add_instanced_mesh_from(&p, &i, &far, OCCLUDER_LIST_PLACEMENTS);
        let set = o.occluding_draws_where(EYE, PLAYER, |_| true).unwrap();
        assert!(set.contains(OCCLUDER_LIST_PLACEMENTS, near.cell));
        assert!(set.contains(OCCLUDER_LIST_PLACEMENTS, far.cell));
        let set = o
            .occluding_draws_where(EYE, PLAYER, |d| d.key.cell != near.cell)
            .unwrap();
        assert!(!set.contains(OCCLUDER_LIST_PLACEMENTS, near.cell));
        assert!(set.contains(OCCLUDER_LIST_PLACEMENTS, far.cell));
    }

    /// A posed prop never arms the gate (its rest pose is not where its
    /// clip draws it), but on a frame something else arms it, a prop on
    /// the segments joins the set - by cell and by object key, the key a
    /// host's posed-prop draw carries.
    #[test]
    fn a_posed_prop_joins_the_set_but_never_arms_the_gate() {
        use crate::field_env::ObjectBind;
        let (p, i) = wall();
        let mut prop = draw_at(0, 0, -300, 0);
        prop.anim_id = 2;
        prop.anchor = (5, 6);
        prop.cell = (5, 6);
        let binds: std::collections::HashMap<(u8, u8), ObjectBind> = [(
            (5, 6),
            ObjectBind {
                record: 3,
                anim_id: 2,
            },
        )]
        .into_iter()
        .collect();
        let mut o = FieldOccluders::default();
        o.add_instanced_mesh_bound(&p, &i, &prop, OCCLUDER_LIST_PLACEMENTS, Some(&binds));
        assert!(!o.fully_occluded(EYE, PLAYER), "a prop alone never arms");
        assert_eq!(o.occluding_draws_where(EYE, PLAYER, |_| true), None);
        let mut wall_d = draw_at(0, 0, 0, 0);
        wall_d.cell = (9, 9);
        o.add_instanced_mesh_from(&p, &i, &wall_d, OCCLUDER_LIST_TERRAIN);
        let set = o.occluding_draws_where(EYE, PLAYER, |_| true).unwrap();
        assert!(set.contains(OCCLUDER_LIST_TERRAIN, wall_d.cell));
        assert!(set.contains(OCCLUDER_LIST_PLACEMENTS, prop.cell));
        let key = crate::field_env::placed_object_key(&prop, Some(&binds)).unwrap();
        assert!(set.contains_object(key));
    }

    /// A surface flush against the player (their own floor tier / the wall
    /// they hug) is trimmed by the segment-parameter epsilon.
    #[test]
    fn surface_flush_with_the_player_does_not_self_occlude() {
        // Wall exactly at the player's Z: intersection t = 1.0, trimmed.
        let o = set_with_wall_at(PLAYER[2] as i32);
        assert!(!o.segment_blocked(EYE, PLAYER));
    }
}

#[cfg(test)]
mod fade_ramp_tests {
    use super::*;

    /// The ramp both hosts step: a quarter of the gap per frame, snapped
    /// onto the target inside `FADE_STRENGTH_SNAP`, and not staged at or
    /// below it.
    #[test]
    fn ramp_eases_snaps_and_gates_staging() {
        let mut r = FadeRamp::default();
        assert_eq!(r.step(true), Some(0.25));
        assert_eq!(r.step(true), Some(0.4375));
        for _ in 0..20 {
            r.step(true);
        }
        assert_eq!(r.strength(), 1.0, "snaps onto the target");
        let mut down = r;
        assert_eq!(down.step(false), Some(0.75));
        for _ in 0..20 {
            down.step(false);
        }
        assert_eq!(down.strength(), 0.0);
        assert_eq!(down.step(false), None, "a zero strength stages nothing");
        r.reset();
        assert_eq!(r.strength(), 0.0);
    }

    /// The fade frame keeps the set the gate last armed with while the
    /// strength eases out, so the meshes that were opening close again
    /// instead of snapping solid, and drops it once nothing is staged.
    #[test]
    fn fade_frame_holds_its_set_through_the_ease_out() {
        let mut set = FadeDraws::default();
        set.insert(
            &OccluderDraw {
                list: OCCLUDER_LIST_TERRAIN,
                key: crate::field_view_window::CellKey {
                    cell: (4, 7),
                    ..Default::default()
                },
                world_x: 0,
                world_z: 0,
                window: None,
                object: None,
            },
            FadeHole::Wide,
        );
        let mut f = FadeFrame::default();
        assert_eq!(f.step(Some(set.clone())), Some(0.25));
        assert!(f.draws().contains(OCCLUDER_LIST_TERRAIN, (4, 7)));
        // The gate drops; the set rides the ease-out.
        assert!(f.step(None).is_some());
        assert_eq!(f.draws(), &set);
        for _ in 0..30 {
            f.step(None);
        }
        assert_eq!(f.strength(), 0.0);
        assert!(f.draws().is_empty());
        f.step(Some(set));
        f.reset();
        assert!(f.draws().is_empty());
        assert_eq!(f.strength(), 0.0);
    }
}
