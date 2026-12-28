//! Which PROT entry a battle is fought inside, resolved from the live scene
//! host - the one call both play hosts build the backdrop from.
//!
//! Retail does not look the backdrop up per scene. The region reader
//! `FUN_801D9E1C` stamps the stage variant `_DAT_8007BD60 = region[+8] &
//! 0x1F` for the region the player stands in - every step, and again on the
//! op-`0x3E` scripted-battle install - and battle init `FUN_800513F0` loads
//! entry `scene_index + variant` through `FUN_8001FA88`
//! ([`legaia_scene_formats::battle_backdrop::battle_stage_entry_for_variant`]). So a scene
//! with several sub-area backdrops fights in whichever one the region names.

use std::sync::Arc;

use super::SceneHost;
use legaia_engine_scene::scene::Scene;
use legaia_engine_scene::scene_resources::{
    BuildOptions, FIELD_SHARED_BLOCKS, SceneLoadKind, SceneResources,
};
use legaia_scene_formats::battle_backdrop::SecondCopy;

/// What a fight's stage loads off the disc: the part of the stage the
/// `Field -> Battle` edge can reuse from the last fight in the same place.
pub struct BattleStageResources {
    /// The PROT entry of the stage stream the fight's region names.
    pub stage_entry: u32,
    /// Scene + stage-dome textures resident - becomes the battle VRAM base.
    pub vram: psx_tim::Vram,
    /// The backdrop shell TMD plus the raw bytes it was parsed from.
    pub dome: (legaia_tmd::Tmd, Vec<u8>),
    /// How many stage TIMs the stage stream re-uploaded over its siblings.
    pub restored_tims: usize,
}

/// What [`BattleStageResources`] are a pure function of, past the disc: the
/// block the stage comes from, the stage stream and a pack's tint. A scene
/// standing over an expansion map's synthetic layer is not memoised.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct BattleStageKey {
    scene: String,
    start: u32,
    end: u32,
    stage_entry: u32,
    tint: Option<[u8; 3]>,
}

/// The last stage built, by [`BattleStageKey`].
pub(super) type MemoisedStage = (BattleStageKey, Arc<BattleStageResources>);

/// Build a stage's resources off the disc: the battle-kind scene build over
/// the shared field blocks, then the stage's own TIMs back on top.
fn build_stage_resources(
    host: &SceneHost,
    scene: &Scene,
    stage_entry: u32,
    tint: Option<[u8; 3]>,
) -> Option<BattleStageResources> {
    let shared: Vec<Scene> = FIELD_SHARED_BLOCKS
        .iter()
        .filter_map(|name| Scene::load(&host.index, name).ok())
        .collect();
    let refs: Vec<&Scene> = shared.iter().collect();
    let system_ui = host.index.system_ui_bundle().ok();
    let (res, _) = SceneResources::build_targeted_with_options(
        scene,
        &refs,
        BuildOptions {
            kind: SceneLoadKind::Battle,
            upload_all_tims: true,
            // Boot-resident system-UI bundle: resident through battle in
            // retail (uploaded once at boot, never evicted).
            system_ui: system_ui.as_deref(),
        },
    )
    .ok()?;
    // The stage dome is the leading TMD of the scene_tmd_stream stage entry.
    let dome = res.tmds.iter().find(|t| t.entry_idx == stage_entry)?;
    // Take back the VRAM this stage owns. A bundle carries one stream per
    // sub-area and they all declare the SAME pages + CLUT rows, so the
    // DMA-every-TIM build leaves whichever sibling was written last holding
    // them. Retail only ever has the recorded stream resident.
    let mut vram = res.vram.clone();
    // An expansion pack's stage tint rides the stage's own palettes, so the
    // shell and the ground tile take it on both hosts alike.
    let restored_tims = legaia_engine_scene::scene::upload_battle_stage_tims_into_vram_tinted(
        scene,
        stage_entry,
        &mut vram,
        tint,
    );
    Some(BattleStageResources {
        stage_entry,
        vram,
        dome: ((*dome.tmd).clone(), dome.raw.to_vec()),
        restored_tims,
    })
}

/// A backdrop's drawn objects split by whether the backdrop draw spins them.
///
/// `FUN_8001ADA4`'s backdrop arm (draw kind 3, `0x8001AF04`) walks the
/// actor's object table and, ahead of each object's prim walk, post-rotates
/// the composed matrix about Y through `FUN_8004629C` by a per-**slot** angle
/// read from the table at `0x800891C8` (`lh a0,0x2(s1)` at `0x8001AFEC` /
/// `0x8001B004`, `s1` stepping `8` a slot). Only slot 1's angle is ever
/// written ([`legaia_engine_core::world::World::tick_battle_backdrop_spin`]), so slot 1
/// turns and every other slot stands still. On nilboa's stage that slot is
/// the kept object 1, the horizon mist ribbon - an arc of twelve quads, not
/// a full ring, so where it stands is the angle.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BattleStageLayers {
    /// The objects of every slot but 1, in draw order.
    pub fixed: Vec<usize>,
    /// The object in drawn slot 1; empty on a one-object draw list.
    pub spun: Vec<usize>,
}

impl BattleStageLayers {
    /// Split a backdrop draw list (the edited object table, in slot order)
    /// at slot 1.
    ///
    /// REF: FUN_8001ADA4
    pub fn split(objects: &[usize]) -> Self {
        let mut out = Self::default();
        for (slot, &o) in objects.iter().enumerate() {
            if slot == 1 {
                out.spun.push(o);
            } else {
                out.fixed.push(o);
            }
        }
        out
    }
}

/// The object-space transform the backdrop draw gives drawn slot 1 under one
/// of its two copies, as the rows of a 3x3 applied to a raw stage vertex
/// (PSX axes, before the host's stage model).
///
/// Copy A is `Ry(yaw)`. Copy B carries the pair's second-copy transform
/// ahead of it: the actor's own half turn (`+0x26 = 0x800`, built by
/// `FUN_80026988`), or the X reflection `ScaleMatrix` applies for
/// `+0x5A & 2` - and on a reflected copy the draw negates the angle
/// (`subu a0,zero,a0` at `0x8001AFF4`, under `+0x5A & 0xE`). Since
/// `S * Ry(-a) = Ry(a) * S`, that is the mirrored object turned the same way
/// round the arena as copy A, so the two halves travel together.
///
/// `FUN_8004629C` multiplies the current rotation by the columns
/// `(cos, 0, -sin)`, `(0, 1, 0)`, `(sin, 0, cos)` - three `MVMVA`s over the
/// sine table at `0x80070A2C` - which is `x' = c*x + s*z`, `z' = c*z - s*x`.
///
/// REF: FUN_8001ADA4, FUN_8004629C
pub fn backdrop_slot_1_basis(second: SecondCopy, yaw: u16, copy_b: bool) -> [[f32; 3]; 3] {
    let mirrored = copy_b && second == SecondCopy::MirrorX;
    let units = i32::from(yaw & 0xFFF);
    let a = (if mirrored { -units } else { units }) as f32 / 4096.0 * std::f32::consts::TAU;
    let (s, c) = a.sin_cos();
    let [sx, sy, sz] = if copy_b {
        second.scale()
    } else {
        [1.0, 1.0, 1.0]
    };
    [
        [sx * c, 0.0, sx * s],
        [0.0, sy, 0.0],
        [-sz * s, 0.0, sz * c],
    ]
}

/// [`backdrop_slot_1_basis`] as PSX mode draws it: the whole model matrix
/// (column-major, over raw stage vertices) under which the battle camera `pose`
/// puts the slot's corners where the GTE does
/// ([`legaia_render_kernels::gte::backdrop_spun_model`]).
///
/// REF: FUN_8001ADA4, FUN_8004629C
pub fn backdrop_slot_1_gte_model(
    second: SecondCopy,
    yaw: u16,
    copy_b: bool,
    pose: &legaia_engine_camera::projection::BattleCamPose,
) -> [f32; 16] {
    let units = (yaw & 0xFFF) as i16;
    let mirrored = copy_b && second == SecondCopy::MirrorX;
    legaia_render_kernels::gte::backdrop_spun_model(
        pose,
        if copy_b { second.scale() } else { [1.0; 3] },
        if mirrored { -units } else { units },
    )
}

/// The NCLIP word (`Renderer::set_backface_cull` encoding) one backdrop copy
/// draws its slot-1 object with.
///
/// The backdrop arm hands the prim dispatcher `FUN_80043390` the node's
/// colour word ORed with `0x40000000` for copy A and with `0x48000000` for a
/// copy whose `+0x5A` reflection bits are up (`lui a1,0x4000` at `0x8001B014`
/// against `lui a1,0x4800` at `0x8001AFFC`). Bit `0x08000000` lowers the
/// winding mask to `0x7FFFFFFF` (`0x80043520..0x80043540`), which every
/// textured leaf's two-half `NCLIP` test then can no longer fail (the
/// flat-textured quad leaf `FUN_80044DC8` at `0x80044E68..0x80044EAC`). So the
/// mirrored copy draws both sides - a reflection reverses its winding - and
/// every other copy draws only its front faces, under the same parity as a
/// battle body ([`legaia_engine_core::world::BATTLE_BODY_NCLIP`]).
///
/// A half-ring layer such as nilboa's horizon mist ribbon is where that shows:
/// the camera stands outside the ring, so copy A's near quads face away and
/// retail drops them, leaving the band behind the combatants.
///
/// REF: FUN_8001ADA4, FUN_80043390, FUN_80044DC8
pub fn backdrop_copy_nclip(second: SecondCopy, copy_b: bool) -> u32 {
    if copy_b && second == SecondCopy::MirrorX {
        0
    } else {
        legaia_engine_core::world::BATTLE_BODY_NCLIP
    }
}

/// The facing, as the cosine between a ribbon panel's inward side and the line
/// to the eye, at which a wide view's mist is gone and at which it is whole.
/// The panels stand some 18 degrees apart, so the last one that still faces
/// the camera can end up to half of that short of edge-on: `sin 9`.
const RIBBON_FADE: (f32, f32) = (0.16, 0.5);

/// How much of a mist ribbon's light each vertex of the backdrop's slot 1
/// keeps on a clean view wider than 4:3, `0.0..=1.0`; `None` when all of it
/// does.
///
/// The ribbon is a ring of upright panels round the arena that face inward.
/// A camera backed out past the ring sees its near panels from behind, where
/// retail's `NCLIP` drops them ([`backdrop_copy_nclip`]): the mist ends on the
/// last panel that faces the camera, on a hard vertical edge that stands
/// outside a 4:3 picture and inside a wide one. This thins it out ahead of
/// that edge. Only an additive blend fades by its colour, and a mirrored copy
/// B shows both sides and has no such edge, so either gives `None`.
pub fn backdrop_ribbon_fade(
    second: SecondCopy,
    yaw: u16,
    copy_b: bool,
    pose: &legaia_engine_camera::projection::BattleCamPose,
    positions: &[[f32; 3]],
    cba_tsb: &[[u16; 2]],
) -> Option<Vec<f32>> {
    use legaia_engine_camera::projection::{BATTLE_WORLD_SCALE, battle_vp};
    let additive = |[_, tsb]: &[u16; 2]| tsb & 0x8000 != 0 && matches!((tsb >> 5) & 3, 1 | 3);
    if backdrop_copy_nclip(second, copy_b) == 0 || !cba_tsb.iter().all(additive) {
        return None;
    }
    // The eye does not move with the aspect.
    let vp = battle_vp(pose, BATTLE_WORLD_SCALE, 4.0 / 3.0);
    let eye = legaia_engine_battle::battle_afterimage::camera_eye_from_vp(&vp)?
        .map(|c| c / BATTLE_WORLD_SCALE);
    let rows = backdrop_slot_1_basis(second, yaw, copy_b);
    let (gone, whole) = RIBBON_FADE;
    let keep: Vec<f32> = positions
        .iter()
        .map(|p| {
            let at = |r: [f32; 3]| r[0] * p[0] + r[1] * p[1] + r[2] * p[2];
            let (x, z) = (at(rows[0]), at(rows[2]));
            let (ex, ez) = (eye[0] - x, eye[2] - z);
            let len = x.hypot(z) * ex.hypot(ez);
            if len <= 0.0 {
                return 1.0;
            }
            let facing = -(x * ex + z * ez) / len;
            let t = ((facing - gone) / (whole - gone)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        })
        .collect();
    keep.iter().any(|&k| k < 1.0).then_some(keep)
}

/// The fixed backdrop shell's textured mesh, both copies in one draw: copy A,
/// then copy B under the second-copy transform, and - when copy B draws both
/// sides ([`backdrop_copy_nclip`]) - copy B once more with its winding
/// reversed. Drawn under [`backdrop_shell_nclip`], so copy A keeps its front
/// faces only and copy B shows both: of each reversed pair exactly one
/// triangle survives the cull, which is a both-sided draw.
///
/// Every copy of the backdrop goes through the one arm and the one word rule
/// ([`backdrop_copy_nclip`]), not only the spun slot 1. On nilboa's stage the
/// fixed object's additive ice crystals (tpage `0x2C`, ABR 1) show it: the
/// mirrored copy's crystal behind Koru draws both its faces, copy A's only the
/// ones facing the camera (`koru_strip_forced`).
///
/// Both twins carry [`legaia_tmd::mesh::CBA_DOUBLE_SIDED_BIT`]. Retail links
/// one packet for the two, so the shaders keep one twin even where a body's
/// own Gouraud quad with an edge-on half would keep both sides. Which flat quads
/// that mask drops, the vertex stages read off the twins themselves
/// (`legaia_render_kernels::prim_near_reject::mark_masked_quads`).
///
/// REF: FUN_8001ADA4, FUN_80043390
pub fn backdrop_shell_mesh(
    first: &legaia_tmd::mesh::VramMesh,
    second: SecondCopy,
) -> legaia_tmd::mesh::VramMesh {
    let mut out = first.clone();
    out.append_scaled(first, second.scale());
    if backdrop_copy_nclip(second, true) == 0 {
        let mut reversed = first.clone();
        for t in reversed.indices.as_chunks_mut::<3>().0 {
            t.swap(1, 2);
        }
        out.append_scaled(&reversed, second.scale());
        interleave_both_sided_copy(&mut out.indices, first.indices.len());
        for w in &mut out.cba_tsb[first.cba_tsb.len()..] {
            w[0] |= legaia_tmd::mesh::CBA_DOUBLE_SIDED_BIT;
        }
    }
    out
}

/// [`backdrop_shell_mesh`] for the shell's untextured `F*` / `G*` half (the
/// native window's colour pipeline): the same copies, so the same
/// [`backdrop_shell_nclip`] word leaves it both-sided exactly where the
/// textured half is.
pub fn backdrop_shell_color_mesh(
    first: &legaia_tmd::mesh::ColorMesh,
    second: SecondCopy,
) -> legaia_tmd::mesh::ColorMesh {
    let mut out = first.clone();
    out.append_scaled(first, second.scale());
    if backdrop_copy_nclip(second, true) == 0 {
        let mut reversed = first.clone();
        for t in reversed.indices.as_chunks_mut::<3>().0 {
            t.swap(1, 2);
        }
        out.append_scaled(&reversed, second.scale());
        interleave_both_sided_copy(&mut out.indices, first.indices.len());
    }
    out
}

/// Which primitives of a backdrop object a host's mesh holds: the window
/// draws the textured and the untextured ones as two meshes, the play page
/// all of them as one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackdropHalf {
    Textured,
    Untextured,
    Hybrid,
}

/// Where each backdrop primitive stands in the pair's link order.
///
/// Each copy is an actor node of its own, and its draw walks the object slots
/// in ascending order (`0x8001AFC4..0x8001B044` in `FUN_8001ADA4`), so the
/// spun slot `1` links inside its own copy's walk: after slot `0`, ahead of
/// slot `2` and of the whole second copy. The hosts bake the fixed slots of
/// both copies into one mesh and draw the spun slot on its own; these places
/// put every primitive of either back where retail's walk links it.
///
/// REF: FUN_8001ADA4
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BackdropLinkWalk {
    /// Per drawn slot: its first place in a copy, the places of its textured
    /// and of its untextured primitives, and its primitive count.
    slots: Vec<(u32, Vec<u32>, Vec<u32>, u32)>,
    /// The places one copy takes.
    copy: u32,
    /// Copy B's fixed slots carry a reversed twin of every primitive
    /// ([`backdrop_shell_mesh`]).
    twins: bool,
}

impl BackdropLinkWalk {
    /// The walk of the edited object table `objects` (in slot order).
    pub fn new(tmd: &legaia_tmd::Tmd, raw: &[u8], objects: &[usize], second: SecondCopy) -> Self {
        let mut out = Self {
            twins: backdrop_copy_nclip(second, true) == 0,
            ..Self::default()
        };
        for &o in objects {
            let one = legaia_scene_formats::battle_backdrop::objects_tmd(tmd, &[o]);
            let (t, u, n) = legaia_tmd::mesh::hybrid_link_walk(&one, raw);
            out.slots.push((out.copy, t, u, n));
            out.copy += n;
        }
        out
    }

    /// The places both copies take.
    pub fn total(&self) -> u32 {
        2 * self.copy
    }

    fn push_slot(&self, slot: usize, half: BackdropHalf, copy_b: bool, out: &mut Vec<u32>) {
        let Some((first, t, u, n)) = self.slots.get(slot) else {
            return;
        };
        let base = first + if copy_b { self.copy } else { 0 };
        // The spun slot's mesh holds one copy and no twins: its draw's own
        // NCLIP word shows both sides.
        let each = if copy_b && self.twins && slot != 1 {
            2
        } else {
            1
        };
        let mut push = |p: u32| out.extend(std::iter::repeat_n(base + p, each));
        match half {
            BackdropHalf::Textured => t.iter().copied().for_each(&mut push),
            BackdropHalf::Untextured => u.iter().copied().for_each(&mut push),
            BackdropHalf::Hybrid => (0..*n).for_each(&mut push),
        }
    }

    /// The place of each primitive of the fixed shell's mesh
    /// ([`backdrop_shell_mesh`] / [`backdrop_shell_color_mesh`]), in mesh
    /// order: every fixed slot of copy A, then of copy B, a twin beside its
    /// primitive at the same place (the cull leaves one of the two).
    pub fn shell(&self, half: BackdropHalf) -> Vec<u32> {
        let mut out = Vec::new();
        for copy_b in [false, true] {
            for slot in (0..self.slots.len()).filter(|&s| s != 1) {
                self.push_slot(slot, half, copy_b, &mut out);
            }
        }
        out
    }

    /// The place of each primitive of the spun slot's mesh under one copy.
    pub fn spun(&self, half: BackdropHalf, copy_b: bool) -> Vec<u32> {
        let mut out = Vec::new();
        self.push_slot(1, half, copy_b, &mut out);
        out
    }
}

/// Reorder a both-sided copy B's two index runs (`[n, 2n)` forward,
/// `[2n, 3n)` reversed) so each triangle's reversed twin follows it, keeping
/// the copy in its primitives' own order.
///
/// Under the `0x48000000` word retail draws both windings of every prim, so a
/// TMD that authors one wall twice - once a side, the two faces over one
/// outline - has both faces on screen at one ordering-table link, and the face
/// linked first paints last and wins whichever way it winds (a bucket draws
/// its newest link first). The engine keeps the first-drawn face of a depth
/// tie, so it needs each face's survivor of the cull at that face's own place
/// in the list: with the reversed run appended whole, a face that winds away
/// in the forward run only reached the frame after every forward face, and
/// lost the tie to its twin. Garmel's stage wall band (CLUT `0x7643`) is two
/// such faces, top colours `87` / `127` and `47`, and retail's frame shows the
/// `47` face its table holds last (`battle_garmel_party_vahn_tornado_flame_open`).
///
/// The unit is the primitive, not the triangle: a quad is two consecutive
/// triangles sharing an edge, the pairing the renderer reads its corners
/// from (`legaia_render_kernels::prim_near_reject::prim_corner_plan`), so
/// each run moves a quad's two triangles together.
fn interleave_both_sided_copy(indices: &mut Vec<u32>, n: usize) {
    if indices.len() != 3 * n {
        return;
    }
    let tail = indices.split_off(n);
    let (fwd, rev) = tail.split_at(n);
    let (fwd, rev) = (fwd.as_chunks::<3>().0, rev.as_chunks::<3>().0);
    let mut i = 0;
    while i < fwd.len() {
        let quad = fwd
            .get(i + 1)
            .is_some_and(|b| b.iter().filter(|v| fwd[i].contains(v)).count() == 2);
        let len = if quad { 2 } else { 1 };
        for t in &fwd[i..i + len] {
            indices.extend_from_slice(t);
        }
        for t in &rev[i..i + len] {
            indices.extend_from_slice(t);
        }
        i += len;
    }
}

/// The NCLIP word the fixed backdrop shell ([`backdrop_shell_mesh`]) draws
/// under: copy A's, which keeps front faces only.
pub fn backdrop_shell_nclip(second: SecondCopy) -> u32 {
    backdrop_copy_nclip(second, false)
}

/// The CDNAME block a Muscle Dome leg's battle stage comes from: the arena
/// data file `data\field\other6.lzs`, whose only `scene_tmd_stream` is the
/// arena backdrop.
pub const ARENA_STAGE_SCENE: &str = "other6";

impl SceneHost {
    /// Spoil the held stage's VRAM, so a test can see the verify switch catch
    /// a hit that differs. `false` with no stage held.
    #[cfg(test)]
    pub(crate) fn corrupt_battle_stage_memo(&self) -> bool {
        let mut memo = self
            .battle_stage_memo
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let Some((_, res)) = memo.as_mut() else {
            return false;
        };
        let mut vram = res.vram.clone();
        let word = vram.pixel(0, 0) ^ 1;
        vram.write_block(0, 0, 1, 1, &word.to_le_bytes());
        *res = Arc::new(BattleStageResources {
            stage_entry: res.stage_entry,
            vram,
            dome: res.dome.clone(),
            restored_tims: res.restored_tims,
        });
        true
    }

    /// The stage resources for a fight starting now, from the last fight's
    /// when it stood on the same stage. `None` when the scene has no stage
    /// entry for the fight's region.
    ///
    /// `WorldToggles::battle_memo_verify` rebuilds behind every hit and panics
    /// on a difference.
    pub fn battle_stage_resources(&self) -> Option<Arc<BattleStageResources>> {
        // A Muscle Dome leg fights on the arena backdrop, which lives in its
        // own data block rather than the departure scene's
        // (`SceneHost::battle_stage_scene`).
        let other;
        let scene = match self.battle_stage_scene() {
            Some(name) => {
                other = Scene::load(&self.index, name).ok()?;
                &other
            }
            None => self.scene.as_ref()?,
        };
        // Not the block's first stage stream: a scene bundle carries one per
        // sub-area, and the region the fight starts in names which one
        // (`SceneHost::battle_stage_entry`, the region reader's stage variant
        // `_DAT_8007BD60`).
        let stage_entry = self.battle_stage_entry()?;
        let tint = self.battle_stage_tint();
        let key = scene.overrides.is_none().then(|| BattleStageKey {
            scene: scene.name.clone(),
            start: scene.start,
            end: scene.end,
            stage_entry,
            tint,
        });
        let mut memo = self
            .battle_stage_memo
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let (Some(key), Some((held, res))) = (&key, memo.as_ref())
            && key == held
        {
            if self.world.toggles.battle_memo_verify {
                let fresh = build_stage_resources(self, scene, stage_entry, tint)?;
                assert!(
                    fresh.vram.as_bytes() == res.vram.as_bytes()
                        && fresh.vram.written_bytes() == res.vram.written_bytes()
                        && fresh.dome.1 == res.dome.1,
                    "memoised battle stage differs from a fresh build: {key:?}"
                );
            }
            return Some(res.clone());
        }
        let res = Arc::new(build_stage_resources(self, scene, stage_entry, tint)?);
        if let Some(key) = key {
            *memo = Some((key, res.clone()));
        }
        Some(res)
    }

    /// The battle-stage backdrop entry for a fight starting now: the entry the
    /// last region setup's stage variant names in the loaded scene, falling
    /// back to [`legaia_engine_scene::scene::ProtIndex::battle_stage_entry_for_scene`] when
    /// no region setup has been applied (a scene with no region section) or
    /// the variant does not name a stage stream.
    ///
    /// REF: FUN_800513F0, FUN_801D9E1C
    pub fn battle_stage_entry(&self) -> Option<u32> {
        // An expansion pack's fight names its own stage by coordinate: the
        // `index`-th stage stream of a block, or the block's own pick.
        if let Some(st) = self.pack_stage_resolved() {
            return match st.index {
                Some(i) => self
                    .index
                    .battle_stage_entries(&st.scene)
                    .get(usize::from(i))
                    .copied(),
                None => self.index.battle_stage_entry_for_scene(&st.scene),
            };
        }
        let variant = self.world.encounters.region_setup.map(|s| s.stage_variant);
        let (scene, variant) = match self.battle_stage_scene() {
            // A Muscle Dome leg's battle: the arena's fight start leaves the
            // map id at `other6` (`_DAT_80084540 = 0x4C6`) and the stage
            // variant at `DAT_8007BD60 & 0x7F = 0` (`0x80`), so the loader's
            // `scene_index + variant` names the arena backdrop.
            Some(name) if self.world.muscle_leg_in_battle() => (name, Some(0)),
            Some(name) => (name, variant),
            None => (self.scene.as_ref()?.name.as_str(), variant),
        };
        variant
            .and_then(|v| self.index.battle_stage_entry_for_region(scene, v))
            .or_else(|| self.index.battle_stage_entry_for_scene(scene))
    }

    /// The CDNAME block the fight's stage stream comes from when it is not
    /// the loaded scene: the arena data file on a Muscle Dome leg, or the
    /// block a seeded map id names
    /// ([`legaia_engine_battle::encounter_state::EncounterState::battle_map_define`]).
    /// `None` - the loaded scene's own block.
    ///
    /// REF: FUN_800513F0
    pub fn battle_stage_scene(&self) -> Option<&str> {
        if self.world.muscle_leg_in_battle() {
            return Some(ARENA_STAGE_SCENE);
        }
        if let Some(st) = self.pack_stage_resolved() {
            return Some(st.scene.as_str())
                .filter(|name| self.scene.as_ref().is_none_or(|s| s.name != *name));
        }
        let define = self.world.encounters.battle_map_define?;
        self.index
            .block_name_for_define(u32::from(define))
            .filter(|name| self.scene.as_ref().is_none_or(|s| s.name != *name))
    }

    /// Whether battle init keeps the backdrop shell's object 1: retail
    /// `_DAT_8007B64B`, bit 5 of the last long-layout region record's
    /// `+8` byte (`FUN_800513F0` skips its drop-object-1 pass when set,
    /// `0x80051ABC`). `false` - the drop - until a long-layout region says
    /// otherwise.
    pub fn battle_stage_keeps_object_1(&self) -> bool {
        if let Some(st) = self.pack_stage_resolved() {
            return st.keep_object_1;
        }
        self.world
            .encounters
            .region_setup
            .and_then(|s| s.keep_backdrop_object_1)
            .unwrap_or(false)
    }

    /// The pack's stage for the fight under way when it names a stage stream
    /// on this disc ([`legaia_engine_core::world::World::expansion_battle_stage`]);
    /// a coordinate that names none leaves the room's own stage standing.
    pub fn pack_stage_resolved(&self) -> Option<&legaia_expansion_format::battle::BattleStageRef> {
        let st = self.world.expansion_battle_stage()?;
        let entries = self.index.battle_stage_entries(&st.scene);
        let ok = match st.index {
            Some(i) => usize::from(i) < entries.len(),
            None => !entries.is_empty(),
        };
        ok.then_some(st)
    }

    /// The stage tint the pack names for the fight under way
    /// ([`legaia_expansion_format::battle::BattleStageRef::tint`]); `None`
    /// with no pack stage or no tint.
    pub fn battle_stage_tint(&self) -> Option<[u8; 3]> {
        self.pack_stage_resolved()?.tint
    }

    /// The backdrop TMD objects the two stage actors draw right now, in draw
    /// order: battle init's object edit (object 1 dropped unless
    /// [`Self::battle_stage_keeps_object_1`]) and, once the evolved-Cort
    /// arrival has handed back, its slot-0 rebind
    /// (`legaia_engine_battle_loop::battle_state::BattleState::backdrop_rebound`). The one kernel both
    /// hosts build the stage shell from; a host rebuilds its shell when the
    /// list changes mid-fight.
    ///
    /// REF: FUN_800513F0, FUN_801F69F4
    pub fn battle_stage_object_indices(&self, object_count: usize) -> Vec<usize> {
        legaia_scene_formats::battle_backdrop::drawn_object_indices_rebound(
            object_count,
            self.battle_stage_keeps_object_1(),
            self.world.battle.backdrop_rebound,
        )
    }

    /// [`Self::battle_stage_object_indices`] split at the slot the backdrop
    /// draw spins ([`BattleStageLayers`]) - the one kernel both hosts build
    /// their backdrop draws from.
    ///
    /// REF: FUN_800513F0, FUN_8001ADA4
    pub fn battle_stage_layers(&self, object_count: usize) -> BattleStageLayers {
        BattleStageLayers::split(&self.battle_stage_object_indices(object_count))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_1_is_the_spun_layer_whatever_object_sits_in_it() {
        // nilboa's two-object shell with the keep bit: slot 1 is object 1.
        assert_eq!(
            BattleStageLayers::split(&[0, 1]),
            BattleStageLayers {
                fixed: vec![0],
                spun: vec![1],
            }
        );
        // The ordinary drop on a two-object shell: nothing in slot 1.
        assert_eq!(
            BattleStageLayers::split(&[0]),
            BattleStageLayers {
                fixed: vec![0],
                spun: vec![],
            }
        );
        // A four-object overworld dome after the drop: slot 1 is object 2.
        assert_eq!(
            BattleStageLayers::split(&[0, 2, 3]),
            BattleStageLayers {
                fixed: vec![0, 3],
                spun: vec![2],
            }
        );
    }

    fn apply(m: [[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
        [0, 1, 2].map(|r| m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2])
    }

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3)
    }

    #[test]
    fn the_shell_mesh_doubles_only_a_both_sided_copy_b() {
        let first = legaia_tmd::mesh::VramMesh {
            positions: vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            uvs: vec![[0, 0]; 3],
            cba_tsb: vec![[0, 0]; 3],
            indices: vec![0, 1, 2],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            colors: vec![[128, 128, 128]; 3],
        };
        let half = backdrop_shell_mesh(&first, SecondCopy::HalfTurn);
        assert_eq!(half.indices.len(), 6, "copy A and copy B, both one-sided");
        let mirror = backdrop_shell_mesh(&first, SecondCopy::MirrorX);
        assert_eq!(mirror.indices.len(), 9, "the mirrored copy twice");
        // Copy B's corners are marked as twins, copy A's are not.
        let bit = legaia_tmd::mesh::CBA_DOUBLE_SIDED_BIT;
        assert!(mirror.cba_tsb[..3].iter().all(|w| w[0] & bit == 0));
        assert!(mirror.cba_tsb[3..].iter().all(|w| w[0] & bit != 0));
        assert!(half.cba_tsb.iter().all(|w| w[0] & bit == 0));
        // Copy B's two triangles wind opposite ways over the same corners.
        let b = &mirror.indices[3..6];
        let b_rev = &mirror.indices[6..9];
        let at = |i: u32| mirror.positions[i as usize];
        assert_eq!(
            [at(b[0]), at(b[1]), at(b[2])],
            [at(b_rev[0]), at(b_rev[2]), at(b_rev[1])]
        );
        assert_eq!(
            backdrop_shell_nclip(SecondCopy::MirrorX),
            legaia_engine_core::world::BATTLE_BODY_NCLIP
        );
    }

    /// The spun slot links inside its own copy's walk: behind slot 0 and
    /// ahead of slot 2 and of the second copy. A twin shares its
    /// primitive's place.
    #[test]
    fn the_spun_slot_links_inside_its_own_copy() {
        let walk = BackdropLinkWalk {
            // Slot 0: textured 0, untextured 1. Slot 1: one textured.
            // Slot 2: untextured 0, textured 1.
            slots: vec![
                (0, vec![0], vec![1], 2),
                (2, vec![0], vec![], 1),
                (3, vec![1], vec![0], 2),
            ],
            copy: 5,
            twins: true,
        };
        use BackdropHalf as H;
        assert_eq!(walk.shell(H::Textured), [0, 4, 5, 5, 9, 9]);
        assert_eq!(walk.shell(H::Untextured), [1, 3, 6, 6, 8, 8]);
        assert_eq!(walk.shell(H::Hybrid), [0, 1, 3, 4, 5, 5, 6, 6, 8, 8, 9, 9]);
        assert_eq!(walk.spun(H::Textured, false), [2]);
        assert_eq!(walk.spun(H::Hybrid, true), [7], "no twin on the spun mesh");
        assert_eq!(walk.total(), 10);
    }

    /// Two faces over one outline (a wall authored once a side): each face's
    /// reversed twin follows it, a quad's two triangles together, so the face first in the TMD keeps the
    /// depth tie whichever way it winds, as its first link paints last in
    /// retail's bucket.
    #[test]
    fn a_both_sided_copy_keeps_each_faces_twin_beside_it() {
        let first = legaia_tmd::mesh::VramMesh {
            positions: vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            uvs: vec![[0, 0]; 3],
            cba_tsb: vec![[0, 0]; 3],
            indices: vec![0, 2, 1, 0, 1, 2],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            colors: vec![[128, 128, 128]; 3],
        };
        let mirror = backdrop_shell_mesh(&first, SecondCopy::MirrorX);
        assert_eq!(mirror.indices.len(), 18);
        // Copy B's run: face 0, its twin, face 1, its twin.
        let at = |i: u32| mirror.positions[i as usize];
        let tri = |k: usize| {
            let t = &mirror.indices[6 + 3 * k..9 + 3 * k];
            [at(t[0]), at(t[1]), at(t[2])]
        };
        let rev = |t: [[f32; 3]; 3]| [t[0], t[2], t[1]];
        assert_eq!(tri(1), rev(tri(0)));
        assert_eq!(tri(3), rev(tri(2)));
        assert_eq!(tri(2), rev(tri(0)), "face 1 is face 0's other side");
        // A quad's two triangles stay together, then their twins.
        let quad = legaia_tmd::mesh::VramMesh {
            positions: vec![[0.0; 3]; 4],
            uvs: vec![[0, 0]; 4],
            cba_tsb: vec![[0, 0]; 4],
            indices: vec![0, 1, 2, 1, 3, 2],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            colors: vec![[128, 128, 128]; 4],
        };
        let q = backdrop_shell_mesh(&quad, SecondCopy::MirrorX);
        let b = &q.indices[6..];
        assert_eq!(&b[0..6], &[4, 6, 5, 5, 6, 7]);
        assert_eq!(&b[6..12], &[8, 9, 10, 9, 11, 10]);
    }

    #[test]
    fn only_the_mirrored_copy_draws_both_sides() {
        let one_sided = legaia_engine_core::world::BATTLE_BODY_NCLIP;
        assert_eq!(backdrop_copy_nclip(SecondCopy::MirrorX, true), 0);
        assert_eq!(backdrop_copy_nclip(SecondCopy::MirrorX, false), one_sided);
        assert_eq!(backdrop_copy_nclip(SecondCopy::HalfTurn, true), one_sided);
        assert_eq!(backdrop_copy_nclip(SecondCopy::HalfTurn, false), one_sided);
    }

    #[test]
    fn copy_a_turns_by_the_slot_angle() {
        // A quarter turn (0x400) under FUN_8004629C's columns:
        // x' = c*x + s*z, z' = c*z - s*x.
        let m = backdrop_slot_1_basis(SecondCopy::HalfTurn, 0x400, false);
        assert!(near(apply(m, [1.0, 5.0, 0.0]), [0.0, 5.0, -1.0]));
        assert!(near(apply(m, [0.0, 5.0, 1.0]), [1.0, 5.0, 0.0]));
        // No angle is the identity; the angle wraps at a full turn.
        let id = backdrop_slot_1_basis(SecondCopy::MirrorX, 0, false);
        assert!(near(apply(id, [3.0, 4.0, 5.0]), [3.0, 4.0, 5.0]));
        let wrapped = backdrop_slot_1_basis(SecondCopy::HalfTurn, 0x1400, false);
        assert!(near(
            apply(wrapped, [1.0, 0.0, 0.0]),
            apply(m, [1.0, 0.0, 0.0])
        ));
    }

    #[test]
    fn a_reflected_copy_b_is_the_mirrored_object_under_copy_a_s_turn() {
        // The reflected copy negates the angle and then flips X, and
        // `S * Ry(-a) = Ry(a) * S`: the mirrored half turns the same way
        // round the arena as the half it mirrors, so the two stay one ring.
        for yaw in [0u16, 0x155, 0x400, 0x9A3, 0xFFF] {
            let a = backdrop_slot_1_basis(SecondCopy::MirrorX, yaw, false);
            let b = backdrop_slot_1_basis(SecondCopy::MirrorX, yaw, true);
            for v in [[1.0, 2.0, 3.0], [-7.0, 0.5, 2.0]] {
                let pa = apply(a, [-v[0], v[1], v[2]]);
                assert!(near(apply(b, v), pa), "yaw {yaw:#x}");
            }
        }
    }

    #[test]
    fn copy_b_is_copy_a_half_a_turn_on_on_a_half_turn_stage() {
        for yaw in [0u16, 0x155, 0x400, 0x9A3] {
            let a = backdrop_slot_1_basis(SecondCopy::HalfTurn, yaw, false);
            let b = backdrop_slot_1_basis(SecondCopy::HalfTurn, yaw, true);
            let pa = apply(a, [1.0, 2.0, 3.0]);
            assert!(near(apply(b, [1.0, 2.0, 3.0]), [-pa[0], pa[1], -pa[2]]));
        }
    }

    #[test]
    fn a_ribbon_thins_out_only_past_the_ring() {
        use legaia_engine_camera::projection::BattleCamPose;
        // A ring of one vertex every 18 degrees, 2578 out, additive.
        let ring: Vec<[f32; 3]> = (0..20)
            .map(|i| {
                let (s, c) = (i as f32 * std::f32::consts::TAU / 20.0).sin_cos();
                [2578.0 * s, 0.0, 2578.0 * c]
            })
            .collect();
        let words = vec![[0, 0x802D]; ring.len()];
        let at = |back: f32| BattleCamPose {
            pitch: 0.0,
            yaw: 0.0,
            tr: [0.0, 0.0, back],
            focus: [0.0; 3],
            roll: 0.0,
        };
        let fade = |second, b, back, w: &[[u16; 2]]| {
            backdrop_ribbon_fade(second, 0, b, &at(back), &ring, w)
        };
        // From inside, every panel is looked at squarely enough.
        assert_eq!(fade(SecondCopy::HalfTurn, false, 4000.0, &words), None);
        // From outside, the near side is gone and the far side whole.
        let keep = fade(SecondCopy::HalfTurn, false, 16000.0, &words).expect("past the ring");
        let (min, max) = keep
            .iter()
            .fold((1.0f32, 0.0f32), |(a, b), &k| (a.min(k), b.max(k)));
        assert_eq!((min, max), (0.0, 1.0));
        // A copy shown from both sides has no edge; a blend its colour does
        // not fade keeps it.
        assert_eq!(fade(SecondCopy::MirrorX, true, 16000.0, &words), None);
        let mean = vec![[0, 0x800D]; ring.len()];
        assert_eq!(fade(SecondCopy::HalfTurn, false, 16000.0, &mean), None);
    }
}
