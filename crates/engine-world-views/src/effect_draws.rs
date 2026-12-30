//! The live effect layer's draw lists, read off a running `World` once for
//! both play hosts: the effect-pool billboards, the `etmd` effect models, the
//! move-VM scene-graph parts (summon, battle move-FX, field stagers), the
//! draw-kind-4 nodes and the battle ground shadows, each with its placement
//! composed.
//!
//! The native window and the browser page each carried this selection and
//! composition (about 250 lines apiece: `build_effect_billboards`,
//! `build_effect_model_draws`, `build_summon_and_move_fx_part_draws`,
//! `build_field_fx_part_draws` against `build_battle_fx` / `build_field_fx`),
//! one in glam, one in hand-rolled `[f32; 16]` math. What stays with each host
//! is the renderer: resolving a mesh source to an upload (or to the page's
//! model list) and the outer frame (the page's 4x world scale in battle and
//! its page-space Y flip on the field).
//!
//! # Frames
//!
//! Every matrix here is in the frame the **native** draw consumes:
//!
//! - **battle** - the Y-up actor frame the battle camera reads (its trailing
//!   flip cancels the per-model one), **before** the 4x world-scale base the
//!   camera composes ahead of the projection. Models carry the per-model Y
//!   flip (`WORLD_FLIP`) as their last factor; a part's placement takes the
//!   frame flip on its translation and its camera-relative prefix
//!   (`gte::part_model_place`), the rotation its conjugate
//!   (`gte::part_rotation(rot, true)`). A billboard centre is flipped the same
//!   way (`effect_billboard::battle_billboard_centre`), since a billboard has
//!   no model matrix to carry it.
//! - **field and overworld** - the raw retail Y-down frame the field cameras
//!   consume (they compose the world flip themselves): no per-model flip.
//!
//! The page multiplies its own outer frame on the left of each model: the 4x
//! world scale in battle (it projects through the unscaled battle VP), the
//! page-space `diag(1, -1, 1)` on the field.

use legaia_engine_camera::psx_camera::{WORLD_FLIP, mat4_mul, mat4_translation};
use legaia_engine_core::world::{BattleActorDrawPlan, EffectSprite, World};
use legaia_engine_effects::summon::SummonPartDraw;
use legaia_engine_mode::mode::SceneMode;
use legaia_render_kernels::gte::{
    ActorGteBone, ActorGtePlace, PartCameraPose, nclip_area, node_model_prefix, part_model_place,
    part_model_place_node, part_rotation,
};

const IDENTITY: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, //
    0.0, 1.0, 0.0, 0.0, //
    0.0, 0.0, 1.0, 0.0, //
    0.0, 0.0, 0.0, 1.0,
];

/// One effect-pool child as a camera-facing quad (retail `FUN_801E0080`
/// pass 2, one GP0 `0x2E` semi-transparent quad per child).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FxBillboard {
    /// The child, its `world_pos` already in the draw frame (flipped in
    /// battle, raw on the field).
    pub sprite: EffectSprite,
    /// View-space half-extents (`effect_billboard::world_half_extents`).
    pub half: (f32, f32),
    /// Texel corners, TL / TR / BL / BR, with the child's random UV mirror
    /// applied.
    pub uv: [[u8; 2]; 4],
    /// `[clut, tsb]` with the prim-ABE enable in bit 15
    /// (`EffectSprite::packet_tsb`): every child is semi-transparent.
    pub cba_tsb: [u16; 2],
    /// The quad's corners (TL / TR / BL / BR, draw frame) where the projector
    /// `FUN_800195A8` forms them, in PSX mode
    /// ([`ActorGtePlace::billboard`]).
    pub placed: Option<[[f32; 3]; 4]>,
    /// [`Self::placed`] in eye space ([`ActorGtePlace::billboard_eye`]), for
    /// a battle draw under the camera's projection alone
    /// ([`ActorGtePlace::eye_projection`]).
    pub eye: Option<[[f32; 3]; 4]>,
}

impl FxBillboard {
    /// The quad's corners around `centre` (TL / TR / BL / BR) on the drawing
    /// camera's world-space `right` / `up` basis.
    pub fn corners_at(&self, centre: [f32; 3], right: [f32; 3], up: [f32; 3]) -> [[f32; 3]; 4] {
        let (hw, hh) = self.half;
        let mut out = [[0.0f32; 3]; 4];
        for (i, (sr, su)) in [(-1.0f32, 1.0f32), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
            .into_iter()
            .enumerate()
        {
            for k in 0..3 {
                out[i][k] = centre[k] + right[k] * hw * sr + up[k] * hh * su;
            }
        }
        out
    }

    /// The GTE's corners where the frame placed them, else
    /// [`Self::corners_at`] around the billboard's own centre.
    pub fn corners(&self, right: [f32; 3], up: [f32; 3]) -> [[f32; 3]; 4] {
        self.placed
            .unwrap_or_else(|| self.corners_at(self.sprite.world_pos, right, up))
    }
}

/// The texel corners of a pool child, TL / TR / BL / BR: the atlas rect with
/// the child's random UV-mirror (retail pass 2) swapping the base column /
/// row.
pub fn sprite_corner_uvs(s: &EffectSprite) -> [[u8; 2]; 4] {
    let [u0, v0] = s.uv;
    let u1 = u0.saturating_add(s.uv_size[0].saturating_sub(1)).min(255) as u8;
    let v1 = v0.saturating_add(s.uv_size[1].saturating_sub(1)).min(255) as u8;
    let (mut u0, mut u1) = ((u0 & 0xFF) as u8, u1);
    let (mut v0, mut v1) = ((v0 & 0xFF) as u8, v1);
    if s.flip_h {
        std::mem::swap(&mut u0, &mut u1);
    }
    if s.flip_v {
        std::mem::swap(&mut v0, &mut v1);
    }
    [[u0, v0], [u1, v0], [u0, v1], [u1, v1]]
}

/// The effect-pool billboards this frame owes. `view_scale` is the uniform
/// scale the drawing camera composes ahead of the projection (the 4x battle
/// base, `1.0` elsewhere), which the half-extents must not take twice.
///
/// Empty on the overworld: retail's pool walker has one caller on the disc,
/// the battle draw tick `FUN_800480D8`, and the field-run overworld never
/// reaches it. `place` is the frame's GTE camera in PSX mode
/// ([`FxBillboard::placed`]).
pub fn effect_billboards(
    world: &World,
    view_scale: f32,
    place: Option<&ActorGtePlace>,
) -> Vec<FxBillboard> {
    if world.mode == SceneMode::WorldMap {
        return Vec::new();
    }
    let battle = world.mode == SceneMode::Battle;
    world
        .active_effect_sprites()
        .into_iter()
        .map(|mut sprite| {
            let (mut placed, mut eye) = (None, None);
            if battle {
                // The smooth battle camera's frame: the child where it stood
                // on the drawn phase (`World::battle_sprite_shift`), so a
                // spark riding a body stays on it.
                if let Some(slot) = sprite.slot {
                    let d = world.battle_sprite_shift(slot);
                    for (p, d) in sprite.world_pos.iter_mut().zip(d) {
                        *p += d;
                    }
                }
                placed = place.map(|g| g.billboard(sprite.world_pos, sprite.size));
                eye = place.map(|g| g.billboard_eye(sprite.world_pos, sprite.size));
                sprite.world_pos = legaia_render_kernels::effect_billboard::battle_billboard_centre(
                    sprite.world_pos,
                );
            }
            FxBillboard {
                half: legaia_render_kernels::effect_billboard::world_half_extents(
                    sprite.size,
                    view_scale,
                ),
                uv: sprite_corner_uvs(&sprite),
                cba_tsb: [sprite.clut, sprite.packet_tsb()],
                placed,
                eye,
                sprite,
            }
        })
        .collect()
}

/// A node's GTE state under PSX mode: where the render dispatcher's integer
/// matrices put its corners ([`ActorGtePlace::node`]). The model matrix beside it
/// is exact where retail floors, up to a unit of eye space per stage, which
/// moves a corner a pixel: a glow's fan centred on the camera's axis stands on
/// column `159` on retail's packets and on `160` through the matrix.
#[derive(Debug, Clone)]
pub struct FxPlacement {
    /// The frame's one placement, shared by every node of the frame: a copy
    /// a node would make each node's row of the draw lists a few hundred
    /// bytes wider.
    place: std::sync::Arc<ActorGtePlace>,
    node: ActorGteBone,
    scale: u16,
    /// [`Self::apply`] aims each corner at the middle of the pixel retail's
    /// `RTPS` writes ([`ActorGtePlace::place_node_on_pixels`]).
    on_pixels: bool,
    /// The burst offset a shattering node's corners are handed over with
    /// ([`legaia_engine_effects::part_shatter::shard_offset`]); `node`'s
    /// translation already stands `M * off` back.
    shard_off: [i16; 3],
    /// The corners a keyframe-mesh node's object poses
    /// ([`legaia_engine_effects::effect_ribbon::ObjectPose::rest`]), which
    /// `node` places in the stead of the mesh's own: those carry the pose in
    /// floats, where retail composes it in whole units.
    rest: Option<std::sync::Arc<[[f32; 3]]>>,
}

impl FxPlacement {
    fn new(
        place: &std::sync::Arc<ActorGtePlace>,
        flags: u16,
        pos: [f32; 3],
        rot: [f32; 3],
        scale: u16,
    ) -> FxPlacement {
        FxPlacement {
            place: place.clone(),
            node: place.node(flags, pos, rot, scale),
            scale,
            on_pixels: false,
            shard_off: [0; 3],
            rest: None,
        }
    }

    /// The placement of one object of a keyframe-mesh node
    /// ([`ActorGtePlace::posed_node`]): map01's mist puffs, eight sheets a
    /// node. Posed in floats, a sheet's edge could stand a row off retail's.
    fn posed(
        mut self,
        flags: u16,
        pos: [f32; 3],
        rot: [f32; 3],
        pose: &legaia_engine_effects::effect_ribbon::ObjectPose,
    ) -> FxPlacement {
        self.node = self
            .place
            .posed_node(flags, pos, rot, self.scale, pose.entry);
        self.rest = Some(std::sync::Arc::clone(&pose.rest));
        self
    }

    /// The placement of a node whose shatter row bursts from `off`: the
    /// object's translation less `M * off`, over corners `off` is added to,
    /// each product floored on its own
    /// (`legaia_render_kernels::shatter::shard_eye_point`).
    fn bursting_from(mut self, off: [i16; 3]) -> FxPlacement {
        let m_off = legaia_render_kernels::gte::mvmva(&self.node.rot, [0; 3], off);
        for (t, m) in self.node.tr.iter_mut().zip(m_off) {
            *t = t.wrapping_sub(m);
        }
        self.shard_off = off;
        self
    }

    /// The `SXY` words `RTPS` writes for a corner, off its whole eye
    /// point: `IR1` / `IR2` and `SZ` saturated, the GTE's own divide, `SX` /
    /// `SY` held to eleven bits.
    pub fn screen_point(&self, position: [f32; 3]) -> [i32; 2] {
        let mut p = [position];
        self.shift(&mut p);
        self.place.place_node_eye(&self.node, self.scale, &mut p);
        self.place.battle_screen_point(p[0].map(|c| c as i32))
    }

    /// [`Self::screen_point`] of every corner of a mesh.
    pub fn screen_points(&self, positions: &[[f32; 3]]) -> Vec<[i32; 2]> {
        self.eye_points(positions)
            .into_iter()
            .map(|e| self.place.battle_screen_point(e.map(|c| c as i32)))
            .collect()
    }

    /// The frame a shattering node's sweep row measures its front in: `M`
    /// from the node's origin, whose translation the measure takes back off
    /// (`0x8002A000`).
    fn sweep_frame(&self) -> legaia_render_kernels::shatter::SweepFrame {
        legaia_render_kernels::shatter::SweepFrame {
            rot: self.node.rot,
            tr: [0; 3],
            node_t: [0; 3],
        }
    }

    /// The scaled mesh corners in the frame the node places them from.
    fn shift(&self, positions: &mut [[f32; 3]]) {
        if let Some(rest) = &self.rest
            && rest.len() == positions.len()
        {
            positions.copy_from_slice(rest);
        }
        if self.shard_off == [0; 3] {
            return;
        }
        let k = f32::from(self.scale) / 4096.0;
        for p in positions {
            for (c, o) in p.iter_mut().zip(self.shard_off) {
                *c += f32::from(o) * k;
            }
        }
    }

    /// Put a node's culled mesh on the GTE's corners and return the model
    /// matrix it then draws under. The winding tests read the mesh before
    /// this, through the node's own model matrix.
    pub fn apply(&self, positions: &mut [[f32; 3]]) -> [f32; 16] {
        self.shift(positions);
        if self.on_pixels && fx_pixels_wants("mid") {
            self.place
                .place_node_on_units(&self.node, self.scale, positions);
        } else if self.on_pixels {
            self.place
                .place_node_on_pixels(&self.node, self.scale, positions);
        } else {
            self.place.place_node(&self.node, self.scale, positions);
        }
        self.place.placed_model()
    }

    /// [`Self::apply_eye`]'s corners alone: the whole eye points of
    /// `positions`, for a host that bakes them into a stream of its own.
    pub fn eye_points(&self, positions: &[[f32; 3]]) -> Vec<[f32; 3]> {
        let mut eye = Vec::with_capacity(positions.len());
        self.eye_points_into(positions, &mut eye);
        eye
    }

    /// [`Self::eye_points`] into a buffer the caller keeps.
    fn eye_points_into(&self, positions: &[[f32; 3]], eye: &mut Vec<[f32; 3]>) {
        eye.clear();
        eye.extend_from_slice(positions);
        self.shift(eye);
        self.place.place_node_eye(&self.node, self.scale, eye);
    }

    /// A diagnostic row (`LEGAIA_DIAG_FX_READBACK`): how the PSX vertex
    /// stage's float read of this node's corners under `cam` (the host's
    /// camera over [`ActorGtePlace::placed_model`]) parts from the eye
    /// points the chain holds. Returns the corners read, how many read off
    /// their eye point, how many of those land on another pixel, and the
    /// summed eye-space offset.
    pub fn diag_readback(
        &self,
        positions: &[[f32; 3]],
        cam: &[f32; 16],
    ) -> (usize, usize, usize, [i32; 3]) {
        let mut eye = positions.to_vec();
        self.shift(&mut eye);
        self.place.place_node_eye(&self.node, self.scale, &mut eye);
        let mvp = glam::Mat4::from_cols_array(cam)
            * glam::Mat4::from_cols_array(&self.place.placed_model());
        let h = self.place.gte_h();
        let pixel = |e: [i32; 3]| {
            if 2 * e[2] <= i32::from(h) || e[2] > 0xFFFF {
                return [i64::MIN; 2];
            }
            let q = legaia_render_kernels::gte::gte_divide(h, e[2] as u16).0;
            [e[0], e[1]].map(|c| (i64::from(c.clamp(-0x8000, 0x7FFF)) * q) >> 16)
        };
        let (mut off, mut moved, mut sum) = (0, 0, [0i32; 3]);
        for e in &eye {
            let e = e.map(|c| c as i32);
            let w = self.place.world_of_eye(e);
            let r = legaia_render_kernels::gte::stage_eye_read(&mvp, f32::from(h), 1.0, w);
            if r != e {
                off += 1;
                moved += usize::from(pixel(r) != pixel(e));
                for k in 0..3 {
                    sum[k] += r[k] - e[k];
                }
            }
        }
        (eye.len(), off, moved, sum)
    }

    /// The camera rows the chain places under: `RT` and `TR`.
    pub fn diag_camera(&self) -> ([[i16; 3]; 3], [i32; 3]) {
        self.place.gte_registers()
    }

    /// [`Self::apply`] in eye space: the culled mesh's corners become the
    /// whole eye-space points the node's `RTPS` holds, and the returned
    /// matrix is the draw's whole clip matrix, `cam`'s projection alone
    /// ([`ActorGtePlace::eye_projection`]), not a model under `cam`. `None`,
    /// with the mesh untouched, where `cam` has no such projection.
    pub fn apply_eye(&self, positions: &mut [[f32; 3]], cam: &[f32; 16]) -> Option<[f32; 16]> {
        let p = self.place.eye_projection(cam)?;
        self.shift(positions);
        self.place.place_node_eye(&self.node, self.scale, positions);
        Some(p)
    }
}

/// Whether a draw-kind-4 node's corners go on retail's pixels
/// ([`FxPlacement::on_pixels`]): the sprite arm's one quad. `FUN_8002A5A4`
/// writes its four corners as whole halfwords, the half-extents `+0x18` /
/// `+0x1A` halved toward zero (`0x8002A674..0x8002A6C8`); case 4 falls into the
/// model draw (`0x8001B160`), which loads the camera times the node's scaled
/// rotation and the translation its `MVMVA` stored (`0x8001B240..0x8001B408`),
/// and the quad leaf runs `RTPT` on those corners. Death Game's face cards are
/// such quads (`taiku_puera_death_game`). A quad the colour word sends to bank
/// 3's split leaf (`FUN_80045BB4`) keeps the camera's read, which already puts
/// its sixteen pieces on the same pixels (Bubble Crush's bubbles, `s84`).
fn sprite_quad_on_pixels(rb: &legaia_engine_effects::effect_ribbon::RibbonDraw) -> bool {
    use legaia_engine_effects::effect_ribbon::Kind4Builder as B;
    let plain = !rb.tessellated && !rb.shattered && rb.object_effect_kind == 0;
    if rb.builder == B::Sprite && plain {
        return true;
    }
    let kind = match rb.builder {
        B::Sprite => "spriteother",
        B::Ring if plain && rb.flags_52 & 0x780 != 0 => "ringrel",
        B::Ring if plain => "ring",
        B::Ring => "ringother",
        B::Ribbon if plain => "ribbon",
        B::Ribbon => "ribbonother",
    };
    fx_pixels_wants(kind)
}

/// `LEGAIA_DIAG_FX_PIXELS`: a comma list of further draw kinds whose corners
/// go on retail's pixels ([`FxPlacement::on_pixels`]) where they draw on the
/// float read ([`FxPlacement::apply`]): a battle kind [`eye_placed`] takes
/// off the eye points, or the field's parts. A PSX-mode battle on the native
/// window eye-places every kind by default, so there the probe moves nothing
/// unless `LEGAIA_DIAG_FX_EYE` narrows that. A probe - `ring`,
/// `ribbon` (unsplit, unshattered), `ringrel` (a camera-relative ring),
/// `ringother`, `ribbonother`, `spriteother`, `parts`, `partssplit`,
/// `partsrel`, `shadows`, `fieldparts`; `all` every one. Every kind falls
/// into the same model draw as the sprite arm (`0x8001B160`), but none
/// lands by default: on a pixel's middle the plain rings gain on ground
/// discs (`s91` arm 8) and lose on ray fans near the eye (`s82` arm 9),
/// where the vertex stage's floor takes the point off its pixel.
///
/// `mid` beside the kinds aims each corner inside its eye unit instead
/// ([`ActorGtePlace::place_node_on_units`]), the sprite arm's quads
/// included: the ray fans then read as on the float read and no Seru film
/// falls with every kind on (`all,mid`), but four frames that match retail
/// exactly stop matching, so it is a probe too.
fn fx_pixels_wants(kind: &str) -> bool {
    static KINDS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    KINDS
        .get_or_init(|| {
            std::env::var("LEGAIA_DIAG_FX_PIXELS")
                .map(|v| v.split(',').map(|k| k.trim().to_string()).collect())
                .unwrap_or_default()
        })
        .iter()
        .any(|k| k == kind || (k == "all" && kind != "mid"))
}

/// The kinds of GTE-placed battle draw [`eye_placed`] sorts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EyeKind {
    /// An effect-pool quad (`FUN_800195A8`).
    Billboard,
    /// A move-VM part under the camera.
    Parts,
    /// A camera-relative part (`+0x52 & 0x780`, `FUN_8001CF50`).
    PartsRel,
    /// The sprite arm's unsplit quad (`FUN_8002A5A4`).
    K4Sprite,
    /// A sprite arm's quad through bank 3's split leaf.
    K4SpriteSplit,
    /// A ribbon node (`FUN_80027768`).
    K4Ribbon,
    /// A ring builder node (`FUN_80028158`).
    K4Ring,
    /// A battle ground shadow.
    Shadows,
}

impl EyeKind {
    /// The kind's name in `LEGAIA_DIAG_FX_EYE`.
    pub fn token(self) -> &'static str {
        match self {
            EyeKind::Billboard => "billboard",
            EyeKind::Parts => "parts",
            EyeKind::PartsRel => "partsrel",
            EyeKind::K4Sprite => "k4sprite",
            EyeKind::K4SpriteSplit => "k4spritesplit",
            EyeKind::K4Ribbon => "k4ribbon",
            EyeKind::K4Ring => "k4ring",
            EyeKind::Shadows => "shadows",
        }
    }
}

/// Whether a PSX-mode battle hands the vertex stage this kind's corners as
/// the whole eye points retail's `RTPS` holds ([`FxPlacement::apply_eye`],
/// [`FxBillboard::eye`]), under the camera's projection alone
/// ([`ActorGtePlace::eye_projection`]): the stage then only divides, and the
/// corner stands on the pixel the GTE writes by construction. Handed back
/// in world space instead, the corner reaches the divide through the
/// stage's read of the camera's `f32` rows, which lands some corners a
/// pixel off.
///
/// Every kind does, on the native window and on the browser page.
/// `LEGAIA_DIAG_FX_EYE` narrows it for a measurement: `0` none (every kind
/// back on the float read), a comma list only the kinds it names
/// ([`EyeKind::token`], `kind4` for the three draw-kind-4 emitters), `1` all.
pub fn eye_placed(kind: EyeKind) -> bool {
    static KINDS: std::sync::OnceLock<Option<Vec<String>>> = std::sync::OnceLock::new();
    let Some(list) = KINDS.get_or_init(|| {
        std::env::var("LEGAIA_DIAG_FX_EYE")
            .ok()
            .map(|v| v.split(',').map(|k| k.trim().to_string()).collect())
    }) else {
        return true;
    };
    let kind4 = matches!(
        kind,
        EyeKind::K4Sprite | EyeKind::K4SpriteSplit | EyeKind::K4Ribbon | EyeKind::K4Ring
    );
    list.iter()
        .any(|k| k == "1" || k == kind.token() || (kind4 && k == "kind4"))
}

/// A model drawn from a mesh library by index, with its placement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FxIndexedModel {
    /// The mesh index: the `etmd` effect-model library (`World::global_tmd`)
    /// for effect models, the scene TMD pack for field stager parts.
    pub index: usize,
    /// Column-major model matrix in the draw frame (module note).
    pub model: [f32; 16],
}

/// A move-VM scene-graph part with its placement. The mesh is the host's to
/// resolve: `World::part_draw_vram_mesh` (the morphed or rest mesh with the
/// part's render scale and colour word applied), or the library mesh when
/// `SummonPartDraw::draws_rest_mesh`.
#[derive(Debug, Clone)]
pub struct FxPartModel {
    /// The part.
    pub draw: SummonPartDraw,
    /// Column-major model matrix in the draw frame.
    pub model: [f32; 16],
    /// The part's mesh keeps retail's `NCLIP` winding rejection: the model
    /// draw (`0x8001B160`) hands the prim dispatcher the part's own colour
    /// word, so a word without `0x08000000` draws front faces only. A host
    /// resolves the mesh, drops its back faces with [`retail_front_faces`]
    /// and draws what is left both-sided, in every pass. PROT 0922's crystals
    /// (`0x801F989C`, word `0xC1000000`, additive) are one: both-sided, each
    /// added its far wall over its near one and drew white, not pink.
    pub single_sided: bool,
    /// The part's primitives link at their farthest corner
    /// (`ColourWord::links_at_far_corner`): in PSX mode a host draws it with
    /// the far-corner order word (`DRAW_ORDER_FAR_CORNER`, the page's
    /// `meanDepth` `2`).
    pub far_corner: bool,
    /// The GTE's own placement, in PSX mode ([`FxPlacement`]).
    pub gte: Option<FxPlacement>,
}

impl FxPartModel {
    /// The part's [`EyeKind`].
    pub fn eye_kind(&self) -> EyeKind {
        if self.draw.flags_52 & 0x780 != 0 {
            EyeKind::PartsRel
        } else {
            EyeKind::Parts
        }
    }
}

/// A node that carries its own per-frame mesh (a draw-kind-4 ribbon or
/// sprite arm, a battle ground shadow), with its placement.
#[derive(Debug, Clone)]
pub struct FxMeshModel {
    /// The node's mesh, in model space.
    pub mesh: legaia_tmd::mesh::VramMesh,
    /// Column-major model matrix in the draw frame.
    pub model: [f32; 16],
    /// The draw keeps retail's `NCLIP` winding rejection
    /// ([`legaia_engine_effects::effect_ribbon::RibbonDraw::single_sided`]).
    /// A host draws only its front faces, the battle bodies' parity
    /// ([`legaia_engine_core::world::BATTLE_BODY_NCLIP`]), and the rest
    /// both-sided: a node whose word carries `0x08000000` keeps every face
    /// on the field too, where the pass's own cull would drop the
    /// camera-facing sheets that wind away from the eye. Clear on the
    /// overworld and the minigame venues, which draw both sides.
    pub single_sided: bool,
    /// The node's primitives link at their farthest corner
    /// ([`legaia_engine_effects::effect_ribbon::RibbonDraw::far_corner`]).
    pub far_corner: bool,
    /// The node's primitives link ten buckets nearer
    /// ([`legaia_engine_effects::effect_ribbon::RibbonDraw::near_buckets`]).
    pub near_buckets: bool,
    /// The GTE's own placement, in PSX mode ([`FxPlacement`]).
    pub gte: Option<FxPlacement>,
    /// The draw-kind-4 emitter that built the mesh; `None` for a ground
    /// shadow.
    pub builder: Option<legaia_engine_effects::effect_ribbon::Kind4Builder>,
    /// The quads go through handler bank 3's split leaf
    /// ([`legaia_engine_effects::effect_ribbon::RibbonDraw::tessellated`]).
    pub tessellated: bool,
    /// The mesh is the shatter renderer's shards
    /// ([`legaia_engine_effects::effect_ribbon::RibbonDraw::shattered`]).
    pub shattered: bool,
    /// The mesh went through the table renderer's winding test and clip: a
    /// node whose `+0x42` is raised
    /// ([`legaia_engine_effects::effect_ribbon::RibbonDraw::object_effect_kind`]).
    pub far_arm: bool,
    /// The quad leaves test each quad against the screen's edges
    /// ([`legaia_engine_effects::effect_ribbon::RibbonDraw::off_screen_test`]).
    pub off_screen_test: bool,
    /// The actor slot whose body casts a ground shadow: the shadow links
    /// straight after it. `None` on a node.
    pub seat: Option<usize>,
    /// Where the dispatcher's walk reaches the node ([`legaia_engine_core::world::fx_walk_rank`]).
    pub walk: u64,
}

impl FxMeshModel {
    /// The node's [`EyeKind`].
    pub fn eye_kind(&self) -> EyeKind {
        use legaia_engine_effects::effect_ribbon::Kind4Builder as B;
        match self.builder {
            None => EyeKind::Shadows,
            Some(B::Sprite) if self.tessellated => EyeKind::K4SpriteSplit,
            Some(B::Sprite) => EyeKind::K4Sprite,
            Some(B::Ribbon) => EyeKind::K4Ribbon,
            Some(B::Ring) => EyeKind::K4Ring,
        }
    }
}

/// Drop the triangles of `mesh` that retail's `NCLIP` winding test rejects
/// under the draw matrix `mvp` (column-major, model to clip space): the
/// faces a [`FxMeshModel::single_sided`] draw does not show. A triangle
/// counter-clockwise in normalised device coordinates (y up) is a retail
/// back face, the parity the battle bodies' fragment discard keeps
/// ([`legaia_engine_core::world::BATTLE_BODY_NCLIP`]); one with a vertex at
/// or behind the eye plane is kept for the clip to handle. Both hosts run
/// it, so the kind-4 meshes they bake hold the same faces.
pub fn retail_front_faces(mesh: &mut legaia_tmd::mesh::VramMesh, mvp: &[f32; 16]) {
    let ndc = |p: [f32; 3]| -> Option<[f32; 2]> {
        let c = |r: usize| mvp[r] * p[0] + mvp[4 + r] * p[1] + mvp[8 + r] * p[2] + mvp[12 + r];
        let w = c(3);
        (w > 1e-6).then(|| [c(0) / w, c(1) / w])
    };
    let keep: Vec<u32> = mesh
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|t| {
            let v = |k: usize| mesh.positions.get(t[k] as usize).copied().and_then(ndc);
            match [v(0), v(1), v(2)] {
                [Some(a), Some(b), Some(c)] => {
                    (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]) <= 0.0
                }
                _ => true,
            }
        })
        .flatten()
        .copied()
        .collect();
    mesh.indices = keep;
}

/// [`retail_front_faces`] as the prim dispatcher's leaves judge them: on the
/// screen words the GTE writes where the node is GTE-placed, its register
/// limits in them, and a quad as one primitive.
///
/// A node past a limit is squashed on screen (Zenoir's meteors, `0x9A` arm
/// 15, stand at eye `x` past `0x7FFF` and depth past `0xFFFF`), and the
/// squash turns faces: judged on the float projection, the meteors lose the
/// faces retail's frame shows along the clamped edge. A quad's leaf tests its
/// first half and, when that faces away, its second, and links or drops the
/// packet whole: a flat one (kinds 13, 15 and 17) keeps on a first `NCLIP`
/// above zero or a second below it (`blez` / `bgez` at `0x80044E78` /
/// `0x80044EAC`), the Gouraud textured one (kind 19) on zero too (`bltz` /
/// `bgtz` at `0x80045634` / `0x80045668`). A triangle keeps at zero.
///
/// A node that is not `single_sided` is drawn under the double-sided mask
/// (colour word bit `0x08000000`), which makes every area non-negative. A flat
/// quad whose first half stands edge-on is dropped then, whichever way its
/// second half faces
/// ([`legaia_render_kernels::prim_near_reject::masked_flat_quad_dropped`]);
/// everything else is linked. That test reads whole screen units, so it runs
/// only where the node is GTE-placed, in PSX mode.
pub fn leaf_faces(
    mesh: &mut legaia_tmd::mesh::VramMesh,
    gte: Option<&FxPlacement>,
    mvp: &[f32; 16],
    single_sided: bool,
) {
    let Some(g) = gte else {
        if single_sided {
            retail_front_faces(mesh, mvp);
        }
        return;
    };
    let sxy = g.screen_points(&mesh.positions);
    let ix = &mesh.indices;
    let mut keep = Vec::with_capacity(ix.len());
    for p in leaf_prims(mesh) {
        let corners = p.corners.map(|v| sxy[v as usize]);
        if leaf_links(&corners[..p.sides], p.flat_quad, single_sided) {
            keep.extend_from_slice(&ix[p.indices]);
        }
    }
    mesh.indices = keep;
}

/// Whether [`leaf_faces`] can take a face from `mesh`, asked before a host
/// copies it: always for a `single_sided` node; for any other GTE-placed one,
/// only while a flat quad of it stands edge-on. `eye` is the caller's buffer
/// for the node's eye points.
pub fn leaf_faces_drops(
    mesh: &legaia_tmd::mesh::VramMesh,
    gte: Option<&FxPlacement>,
    single_sided: bool,
    eye: &mut Vec<[f32; 3]>,
) -> bool {
    if single_sided {
        return true;
    }
    let Some(g) = gte else {
        return false;
    };
    if !leaf_prims(mesh).any(|p| p.flat_quad) {
        return false;
    }
    g.eye_points_into(&mesh.positions, eye);
    leaf_prims(mesh).filter(|p| p.flat_quad).any(|p| {
        let corners = p.corners.map(|v| {
            g.place
                .battle_screen_point(eye[v as usize].map(|c| c as i32))
        });
        !leaf_links(&corners, true, false)
    })
}

/// One packet of a mesh's index stream, as its leaf takes it.
struct LeafPrim {
    /// The vertices in packet order; a triangle's last is its third again.
    corners: [u32; 4],
    sides: usize,
    /// A quad of the flat textured bank.
    flat_quad: bool,
    indices: std::ops::Range<usize>,
}

/// The packets of `mesh`: two triangles over four corners in a row are one quad.
fn leaf_prims(mesh: &legaia_tmd::mesh::VramMesh) -> impl Iterator<Item = LeafPrim> + '_ {
    use legaia_tmd::mesh::{TSB_FLAT_QUAD_BIT, TSB_GOURAUD_BIT};
    let ix = &mesh.indices;
    let mut i = 0;
    std::iter::from_fn(move || {
        let tri = ix.get(i..i + 3)?;
        let b = tri[0];
        let quad = matches!(ix.get(i..i + 6), Some(&[_, p, q, r, s, t])
            if p == b + 1
                && q == b + 2
                && ((r, s, t) == (b + 2, b + 1, b + 3) || (r, s, t) == (b + 1, b + 3, b + 2)));
        let sides = if quad { 4 } else { 3 };
        let at = i;
        i += if quad { 6 } else { 3 };
        Some(LeafPrim {
            corners: if quad {
                [b, b + 1, b + 2, b + 3]
            } else {
                [b, tri[1], tri[2], tri[2]]
            },
            sides,
            flat_quad: quad
                && mesh.cba_tsb[b as usize][1] & (TSB_FLAT_QUAD_BIT | TSB_GOURAUD_BIT)
                    == TSB_FLAT_QUAD_BIT,
            indices: at..i,
        })
    })
}

/// Whether the dispatcher's leaf links the primitive standing on `sxy`, three
/// corners or a quad's four in packet order: `flat_quad` for a flat-bank
/// textured quad, `single_sided` for a node not under the double-sided mask
/// ([`leaf_faces`]).
fn leaf_links(sxy: &[[i32; 2]], flat_quad: bool, single_sided: bool) -> bool {
    use legaia_render_kernels::prim_near_reject::{masked_flat_quad_dropped, nclip};
    let first = nclip(sxy[0], sxy[1], sxy[2]);
    if !single_sided {
        return !(flat_quad && masked_flat_quad_dropped(sxy[0], sxy[1], sxy[2]));
    }
    match sxy.get(3) {
        None => first >= 0,
        Some(&d) if flat_quad => first > 0 || nclip(sxy[1], sxy[2], d) < 0,
        Some(&d) => first >= 0 || nclip(sxy[1], sxy[2], d) <= 0,
    }
}

/// The sweep frame of a battle part's shatter: its GTE matrix under the
/// frame's camera - the battle world scale, the camera's `Rx(pitch) *
/// Ry(yaw)` ([`crate::battle_draws::battle_shatter_view`] with no facing),
/// the node's `Rx * Ry * Rz` (`FUN_80026988`'s order, [`part_rotation`] in
/// retail's frame) and its render scale `+0x72` - measured from the node's
/// origin, which is where its view translation `+0x2C..+0x34` stands
/// (`0x8002A000`). Palma's crystal (PROT 0928 `0x801F9260`) breaks on row 1,
/// flags `0xC` (sweep along view Y, shrink) with `h3 = -0x600`: measured along
/// its own axes most of it fell past the front at once and burst across the
/// screen, where retail's front climbs the crystal from below. `None` for a
/// camera-relative node (`+0x52 & 0x780`), which keeps its own axes.
pub fn part_shatter_sweep(
    world: &World,
    draw: &SummonPartDraw,
) -> Option<legaia_render_kernels::shatter::SweepFrame> {
    if draw.flags_52 & 0x780 != 0 {
        return None;
    }
    let pose = world.battle_draw_pose();
    let view = crate::battle_draws::battle_shatter_view(
        world,
        usize::MAX,
        Some(&pose),
        legaia_engine_camera::projection::BATTLE_WORLD_SCALE,
    );
    let r = part_rotation(draw.rot, false);
    let k = f32::from(draw.scale) / 4096.0;
    let mut m = [[0i16; 3]; 3];
    for (row, out) in m.iter_mut().enumerate() {
        for (c, e) in out.iter_mut().enumerate() {
            // `part_rotation` is column-major: element (k, c) at `c * 4 + k`.
            let x: f32 = (0..3).map(|j| view[row][j] * r[c * 4 + j]).sum();
            *e = (x * k * 4096.0).round().clamp(-32768.0, 32767.0) as i16;
        }
    }
    Some(legaia_render_kernels::shatter::SweepFrame {
        rot: legaia_render_kernels::gte::GteMat3 { m },
        tr: [0; 3],
        node_t: [0; 3],
    })
}

/// Drop the shards of a shattered battle part that `FUN_80029DD8`'s depth
/// window skips ([`legaia_render_kernels::shatter::shard_in_depth_window`]):
/// each triangle's corners through `mvp` (the part's local-to-clip matrix,
/// whose `w` is the GTE's `SZ` in battle).
fn shards_in_depth_window(mesh: &mut legaia_tmd::mesh::VramMesh, mvp: &[f32; 16]) {
    shards_in_window_by(mesh, |p| {
        mvp[3] * p[0] + mvp[7] * p[1] + mvp[11] * p[2] + mvp[15]
    });
}

/// [`shards_in_depth_window`] with each local corner's view depth from `depth`.
fn shards_in_window_by(mesh: &mut legaia_tmd::mesh::VramMesh, depth: impl Fn([f32; 3]) -> f32) {
    let sz = |i: u32| -> i32 {
        legaia_render_kernels::prim_near_reject::screen_z(depth(mesh.positions[i as usize]))
    };
    let keep: Vec<u32> = mesh
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|t| legaia_render_kernels::shatter::shard_in_depth_window(t.map(sz)))
        .flatten()
        .copied()
        .collect();
    mesh.indices = keep;
}

/// The local-space mesh a summon / move-FX part draws under the camera `cam`
/// (column-major, the draw frame to clip space; the part's own matrix is
/// [`FxPartModel::model`]), the faces retail's leaves reject already gone.
/// Both hosts draw what comes back both-sided.
///
/// A battle part whose colour word sends its `GT4`s to handler bank 3
/// (`ColourWord::split_quads`) takes the bank-3 leaf's whole-quad rejects
/// ahead of the split, on each quad's own corners: its winding over corners
/// `0..=2` (unless the word carries `0x08000000`) and all four corners off one
/// screen edge
/// ([`legaia_render_kernels::prim_near_reject::bank3_quad_rejected`]). Its
/// sixteen triangles then take no winding test, only the near reject the
/// vertex stage runs. Every other single-sided part drops its back faces
/// primitive by primitive ([`leaf_faces`]).
///
/// `None` when the part's mesh is not in the pool; with no `cam` (a host
/// vantage) the mesh comes back with every face.
pub fn part_seen_mesh(
    world: &World,
    p: &FxPartModel,
    cam: Option<&[f32; 16]>,
) -> Option<legaia_tmd::mesh::VramMesh> {
    let Some(cam) = cam else {
        return world.part_draw_vram_mesh(&p.draw);
    };
    let mvp = mat4_mul(cam, &p.model);
    let quad_view = || {
        let h = legaia_engine_field::camera_frame::BATTLE_GTE_H;
        legaia_render_kernels::prim_near_reject::QuadView {
            mvp,
            sz_per_w: 1.0,
            h,
            aspect_fix: legaia_render_kernels::prim_near_reject::projection_aspect_fix(cam, h),
            cull_back: p.single_sided,
        }
    };
    // A GTE-placed part's tests read the screen words of its own registers: the
    // float projection turns a face seen on edge the other way.
    let point = p.gte.as_ref().map(|g| |c: [f32; 3]| g.screen_point(c));
    let at = point.as_ref().map(|f| f as &dyn Fn([f32; 3]) -> [i32; 2]);
    // A raised `+0x42` goes down the far arm before the shatter word is read
    // (`bne s7,zero` at `0x8001B454`), and the arm runs its own winding test
    // on each quad's first three corners.
    if world.part_takes_far_arm(&p.draw) {
        return world.part_draw_vram_mesh_viewed(&p.draw, Some(&quad_view()), at);
    }
    // A shattering part leaves the prim dispatcher for `FUN_80029DD8`, which
    // measures a sweep row's front along a view axis, runs no `NCLIP` and
    // drops every shard outside its own depth window.
    if world.mode == SceneMode::Battle && p.draw.shatter != 0 {
        let mut draw = p.draw;
        // Under the GTE placement the front is measured through the part's
        // own loaded matrix, to the unit.
        draw.shatter_sweep = match p.gte.as_ref() {
            Some(g) if draw.flags_52 & 0x780 == 0 => Some(g.sweep_frame()),
            _ => part_shatter_sweep(world, &draw),
        };
        let mut m = world.part_draw_vram_mesh(&draw)?;
        shards_in_depth_window(&mut m, &mvp);
        return Some(m);
    }
    if world.mode == SceneMode::Battle && p.draw.colour.split_quads && p.draw.shatter == 0 {
        return world.part_draw_vram_mesh_viewed(&p.draw, Some(&quad_view()), at);
    }
    let mut m = world.part_draw_vram_mesh(&p.draw)?;
    leaf_faces(&mut m, p.gte.as_ref(), &mvp, p.single_sided);
    Some(m)
}

/// The normal enhanced lighting reads at each vertex of an object-space
/// mesh: its smoothed mesh normal, or where that is the zero sentinel (a
/// double-sided part's paired copies cancel in the smoothing; a colour mesh
/// has none, `normals` empty) the facet's. The window's shaders take that
/// facet off the object-space position themselves (`vram_mesh.wgsl`,
/// `color_mesh.wgsl`), so this serves a mesh whose positions stop being the
/// object's: one the page bakes into a stream, and one whose corners the GTE
/// placement moves to the world or to eye space, where the facet turns with
/// the camera. Per vertex over the triangles that hold it, one facet on a
/// planar quad.
pub fn facet_normals(
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    indices: &[u32],
) -> Vec<[f32; 3]> {
    use glam::Vec3;
    let mut out: Vec<[f32; 3]> = (0..positions.len())
        .map(|i| normals.get(i).copied().unwrap_or([0.0; 3]))
        .collect();
    let need: Vec<bool> = out
        .iter()
        .map(|&n| Vec3::from(n).length_squared() < 1e-8)
        .collect();
    if !need.contains(&true) {
        return out;
    }
    let mut acc = vec![Vec3::ZERO; positions.len()];
    for tri in indices.as_chunks::<3>().0 {
        let v = tri.map(|i| i as usize);
        if v.iter().any(|&i| i >= positions.len()) || !v.iter().any(|&i| need[i]) {
            continue;
        }
        let [a, b, c] = v.map(|i| Vec3::from(positions[i]));
        let f = (b - a).cross(c - a);
        for i in v {
            acc[i] += f;
        }
    }
    for (i, n) in out.iter_mut().enumerate() {
        if need[i] {
            *n = acc[i].normalize_or_zero().to_array();
        }
    }
    out
}

/// The live effect layer's 3D draws for this frame, by source.
#[derive(Debug, Clone, Default)]
pub struct FxModelDraws {
    /// `etmd.dat` effect meshes (`World::active_effect_models`), indexed
    /// into the effect-model library. None on the overworld.
    pub effect_models: Vec<FxIndexedModel>,
    /// Summon parts, then battle move-FX parts (both resolve into the
    /// effect-model library). None on the overworld.
    pub parts: Vec<FxPartModel>,
    /// Draw-kind-4 nodes: effect ribbons (move-VM op `0x42`) and `0x4000`
    /// sprite-arm quads (op `0x23`). These draw on the overworld too:
    /// retail's per-actor dispatcher `FUN_8001ADA4` makes no mode test on its
    /// case-4 arm (`0x8001B060..0x8001B160`).
    pub kind4: Vec<FxMeshModel>,
    /// Battle ground shadows (`FUN_80048A08`'s disc, built by the default
    /// arm `FUN_80028158`), one per drawn body. Empty outside battle.
    pub shadows: Vec<FxMeshModel>,
    /// Field move-VM stager parts (op `0x34` sub 3) and the scene's
    /// mesh-bearing ambient parts, `draw.model_index` a scene-pack slot
    /// (`DAT_8007C018[5 + slot]`). The host applies the part's render state
    /// (`SummonPartDraw::apply_render_state`) unless it draws its rest mesh.
    /// On the overworld too: the map display's pointer is one.
    pub field_parts: Vec<FxPartModel>,
}

impl FxModelDraws {
    /// Done with these: the node sheets' storage goes to the next frame's
    /// ([`legaia_engine_effects::effect_sprite_arm::reuse_sheet`]).
    pub fn recycle(self) {
        for n in self.kind4 {
            legaia_engine_effects::effect_sprite_arm::reuse_sheet(n.mesh);
        }
    }
}

/// One draw of the part dispatcher's walk ([`FxModelDraws::walked`]).
#[derive(Debug, Clone, Copy)]
pub enum FxWalkDraw<'a> {
    /// A mesh part.
    Part(&'a FxPartModel),
    /// A draw-kind-4 node.
    Node(&'a FxMeshModel),
    /// A battle ground shadow.
    Shadow(&'a FxMeshModel),
}

impl FxModelDraws {
    /// The parts, the draw-kind-4 nodes and the ground shadows in the order a
    /// host draws them. In a fight (`battle`) the parts and the nodes stand
    /// interleaved as the dispatcher `FUN_8001ADA4` walks them, one list
    /// whatever the emitter ([`legaia_engine_core::world::fx_walk_rank`]): two
    /// draws tied in an ordering-table bucket paint the one walked first last.
    /// Elsewhere the parts stand ahead of the nodes. The shadows stay last.
    pub fn walked(&self, battle: bool) -> Vec<FxWalkDraw<'_>> {
        let parts = self.parts.iter().map(FxWalkDraw::Part);
        let mut out: Vec<_> = parts
            .chain(self.kind4.iter().map(FxWalkDraw::Node))
            .collect();
        if battle {
            out.sort_by_key(|d| match d {
                FxWalkDraw::Part(p) => legaia_engine_core::world::fx_walk_rank(p.draw.node),
                FxWalkDraw::Node(n) | FxWalkDraw::Shadow(n) => n.walk,
            });
        }
        out.extend(self.shadows.iter().map(FxWalkDraw::Shadow));
        out
    }
}

/// A raised draw-kind-4 node's mesh through the far arm's winding test and
/// clip ([`legaia_engine_effects::object_effect::far_arm_mesh`]). The clip
/// measures in retail's world frame off the node's own rotation and position;
/// the winding is read through the draw's model matrix, so a camera-relative
/// node judges where it stands. Off retail's camera (`part_cam` `None`) every
/// face stays.
///
/// Where the node is GTE-placed, in PSX mode, the area is taken on the whole
/// pixels `RTPT` writes, as the arm's `NCLIP` takes it. A quad seen all but
/// edge-on can face the camera on the exact projection and away from it on
/// whole pixels: Stone Circle's pillars (PROT 0941) show such quads as
/// one-pixel slivers that retail drops.
fn far_arm_node_mesh(
    world: &World,
    rb: &legaia_engine_effects::effect_ribbon::RibbonDraw,
    model: &[f32; 16],
    part_cam: Option<&PartCameraPose>,
    battle: bool,
    place: Option<&FxPlacement>,
) -> legaia_tmd::mesh::VramMesh {
    let slab = world.object_effect.node_slab(
        rb.object_effect_kind,
        (rb.object_effect_scale * 4096.0).round() as u16,
        rb.world_pos,
        rb.rot,
    );
    let to_draw = |p: [f32; 3]| -> [f32; 3] {
        std::array::from_fn(|i| {
            model[i] * p[0] + model[4 + i] * p[1] + model[8 + i] * p[2] + model[12 + i]
        })
    };
    let front = |corners: [[f32; 3]; 3]| {
        if let Some(g) = place {
            let sxy = g.screen_points(&corners);
            return legaia_render_kernels::prim_near_reject::nclip(sxy[0], sxy[1], sxy[2]) >= 0;
        }
        part_cam.is_none_or(|cam| {
            let eye = corners.map(|p| cam.eye_point(to_draw(p), battle));
            nclip_area(eye, 256.0) >= 0.0
        })
    };
    legaia_engine_effects::object_effect::far_arm_mesh(
        &rb.mesh,
        slab.as_ref(),
        rb.object_effect_scale,
        front,
    )
}

/// The byte offset of the ordering table's last entry, `ot + 0x3FFC`: the
/// bucket the GPU walks first.
pub const FAR_BUCKET_OTZ: i32 = 0x3FFC;

/// The link a quad leaf computes off its four corners' eye depths: `SZ`
/// saturated to `0..=0xFFFF`, then `AVSZ4` under the battle's `ZSF4 =
/// 0x400 >> 2` (`0x80043568..0x8004357C`), which is the sum over `16`. The
/// table holds `4096` words, so four saturated corners link at its last one
/// (`0x3FFF & 0xFFFC`); no triangle's `AVSZ3` (`ZSF3 = 0x555 >> 2`) reaches it.
pub fn quad_link_otz(eye_z: [f32; 4]) -> i32 {
    let sum: i32 = eye_z.iter().map(|&z| z.clamp(0.0, 65535.0) as i32).sum();
    (sum * 0x100) >> 12
}

/// Drop the quads of a draw-kind-4 node's mesh that link into the farthest
/// bucket while the cast wash covers it
/// ([`World::cast_wash_covers_far_bucket`]). Retail links them there and
/// paints the wash over them; here the mesh would draw over the wash at its
/// own depth. `eye_z` reads a mesh-space corner's eye depth (`SZ`). A quad is
/// the default arm's four fresh corners (`[0, 1, 2]` + `[2, 1, 3]`); anything
/// else stays.
///
/// Kemaro's arm-17 streak records (PROT 0918, `0x801F911C` / `0x801F9160`)
/// are the case: discs `0x8000` out along their axis, turned by the shot's
/// trio onto the view axis, whose corners stand past `SZ 0xFFFF`. A retail
/// table of arm `0x12` holds their `32` `GT4`s in bucket `4095`, after the
/// fill and before the wash's two `G4`s, and its raster with or without them
/// is the same picture.
pub fn drop_far_bucket_quads(
    mesh: &mut legaia_tmd::mesh::VramMesh,
    eye_z: impl Fn([f32; 3]) -> f32,
) {
    // Compacted in place: the kept indices never pass the ones still read.
    let (ix, positions) = (&mut mesh.indices, &mesh.positions);
    let (mut k, mut w) = (0, 0);
    while k + 3 <= ix.len() {
        let a = ix[k];
        let quad = ix.get(k..k + 6) == Some(&[a, a + 1, a + 2, a + 2, a + 1, a + 3][..]);
        let n = if quad { 6 } else { 3 };
        let keep = !quad || {
            let z = std::array::from_fn(|c| eye_z(positions[a as usize + c]));
            quad_link_otz(z) & 0xFFFC != FAR_BUCKET_OTZ
        };
        if keep {
            ix.copy_within(k..k + n, w);
            w += n;
        }
        k += n;
    }
    ix.truncate(w);
}

/// The plane a node's mesh lies on in the draw frame, `(normal, distance)`
/// with a unit normal: `None` for a mesh with any depth along its own `z`,
/// the axis a ring or disc of the draw-kind-4 arm faces along.
fn sheet_plane(n: &FxMeshModel) -> Option<([f32; 3], f32)> {
    let z = n.mesh.positions.first()?[2];
    if n.mesh.positions.iter().any(|p| p[2] != z) {
        return None;
    }
    let m = &n.model;
    let len = (m[8] * m[8] + m[9] * m[9] + m[10] * m[10]).sqrt();
    if len <= 0.0 {
        return None;
    }
    let normal = [m[8] / len, m[9] / len, m[10] / len];
    let d = (0..3).map(|i| normal[i] * (m[12 + i] + m[8 + i] * z)).sum();
    Some((normal, d))
}

/// Keep a clean battle frame's blended sheet over the opaque one on its
/// plane.
///
/// Retail orders the two by the table: both link in one bucket and the
/// earlier in the walk paints last. A depth buffer holds them equal but for
/// rounding, so the blended sheet was cut into stripes: Gilium's portal (PROT
/// 0923) lays its glow, radii `650..715`, on the plane of a black disc of
/// `704` once the disc's cone goes flat (arm 5). The blended one comes nearer
/// by the tessellated link's share, a scale about the eye, which moves no
/// pixel of it.
fn lift_blended_sheets(nodes: &mut [FxMeshModel], cam: &PartCameraPose) {
    let blended = |n: &FxMeshModel| {
        let semi = |ct: &[u16; 2]| ct[1] & legaia_tmd::mesh::TSB_SEMI_TRANSPARENT_BIT != 0;
        !n.mesh.cba_tsb.is_empty() && n.mesh.cba_tsb.iter().all(semi)
    };
    let sheets: Vec<_> = nodes
        .iter()
        .map(|n| sheet_plane(n).map(|p| (p, blended(n), n.walk)))
        .collect();
    let nearer = cam.tessellated_link_nearer(true);
    for (n, sheet) in nodes.iter_mut().zip(&sheets) {
        let Some(((normal, d), true, walk)) = sheet else {
            continue;
        };
        let over = sheets.iter().flatten().any(|((m, e), blends, w)| {
            !blends
                && w > walk
                && (0..3).all(|i| (normal[i] - m[i]).abs() < 1.0e-4)
                && (d - e).abs() < 0.01
        });
        if over && !n.tessellated {
            n.model = mat4_mul(&nearer, &n.model);
        }
    }
}

/// Grow a battle's screen washes to a view `widen` times the 4:3 one.
///
/// A cast washes the picture with a ring of one colour, no hole and four
/// segments, square to the lens and just larger than the 4:3 picture: Jedo's
/// flash (PROT 0931) spans columns `-21..341`, and a wider view showed its
/// edges as two bars. Such a disc has nothing on it to stretch, so it grows
/// about its own centre, on its own plane and at its own depth. A disc that
/// leaves part of the 4:3 picture bare is a thing in the scene and stays.
///
/// A flat ring square to the lens whose lit outer rim stands round the whole
/// 4:3 picture is a tunnel's mouth, and its wall is carried on past the rim
/// ([`carry_ring_past_rim`]).
///
/// For the clean view: a node on the GTE's placement keeps retail's corners.
pub fn widen_screen_washes(draws: &mut FxModelDraws, cam: &PartCameraPose, widen: f32) {
    if widen <= 1.0 {
        return;
    }
    let to_eye = |model: [f32; 16]| {
        move |p: [f32; 3]| {
            cam.eye_point(
                std::array::from_fn(|i| {
                    model[i] * p[0] + model[4 + i] * p[1] + model[8 + i] * p[2] + model[12 + i]
                }),
                true,
            )
        }
    };
    let mut carried = Vec::new();
    for (i, n) in draws.kind4.iter_mut().enumerate() {
        if n.gte.is_some() {
            continue;
        }
        let eye = to_eye(n.model);
        if is_screen_wash(&n.mesh, eye) {
            let count = n.mesh.positions.len() as f32;
            let centre: [f32; 3] =
                std::array::from_fn(|k| n.mesh.positions.iter().map(|p| p[k]).sum::<f32>() / count);
            // The margin over `widen` covers a centre off the screen's own.
            let grow = widen * 1.25;
            for p in &mut n.mesh.positions {
                *p = std::array::from_fn(|k| centre[k] + (p[k] - centre[k]) * grow);
            }
        } else if carry_ring_past_rim(&mut n.mesh, eye, widen) {
            carried.push(i);
        }
    }
    // Sheets that share a plane keep it: their faces would cross.
    if let [i] = carried[..] {
        let n = &mut draws.kind4[i];
        let eye = to_eye(n.model);
        bring_margin_faces_nearer(&mut n.mesh, eye);
    }
}

/// Bring the faces of a flat sheet that lie outside the 4:3 picture as near as
/// its corners are far from the eye.
///
/// A plane square to the lens recedes toward the sides of a wide view while the
/// battle stage's shell curves in: at 21:9 the shell's foot stood in front of
/// Swordie's wash as a dark wedge at the right edge. Each face moves whole,
/// along its own view rays, so it covers the same pixels with the same texels.
fn bring_margin_faces_nearer(
    mesh: &mut legaia_tmd::mesh::VramMesh,
    eye: impl Fn([f32; 3]) -> [f32; 3],
) {
    use glam::{Mat3, Vec3};
    let Some(at) = square_to_lens(mesh, &eye) else {
        return;
    };
    let origin = Vec3::from(eye([0.0; 3]));
    let axis = |k: usize| {
        let mut p = [0.0; 3];
        p[k] = 1.0;
        Vec3::from(eye(p)) - origin
    };
    let m = Mat3::from_cols(axis(0), axis(1), axis(2));
    if m.determinant() == 0.0 {
        return;
    }
    // The lens in the mesh's own frame.
    let lens = m.inverse() * -origin;
    // A face is the triangles that share corners: `face[i]` is the lowest
    // corner of `i`'s.
    let mut face: Vec<usize> = (0..at.len()).collect();
    loop {
        let mut moved = false;
        for t in mesh.indices.as_chunks::<3>().0 {
            let t = t.map(|i| i as usize);
            let low = t.map(|i| face[i]).into_iter().min().unwrap_or(0);
            for i in t {
                moved |= face[i] != low;
                face[i] = low;
            }
        }
        if !moved {
            break;
        }
    }
    let mut boxes = std::collections::HashMap::new();
    for (p, f) in at.iter().zip(&face) {
        let b = boxes.entry(*f).or_insert([*p, *p]);
        for k in 0..2 {
            (b[0][k], b[1][k]) = (b[0][k].min(p[k]), b[1][k].max(p[k]));
        }
    }
    let h = legaia_engine_field::camera_frame::BATTLE_GTE_H;
    let corner = h.hypot(160.0f32.hypot(120.0));
    for (p, f) in mesh.positions.iter_mut().zip(&face) {
        let [min, max] = boxes[f];
        if max[0] < -160.0 || min[0] > 160.0 || max[1] < -120.0 || min[1] > 120.0 {
            let far = |k: usize| min[k].abs().max(max[k].abs());
            let share = corner / h.hypot(far(0).hypot(far(1))).max(corner);
            *p = lens.lerp(Vec3::from(*p), share).into();
        }
    }
}

/// The mesh's corners on the 4:3 picture's axes (origin at its centre), where
/// it lies square to the lens in front of the eye.
fn square_to_lens(
    mesh: &legaia_tmd::mesh::VramMesh,
    eye: impl Fn([f32; 3]) -> [f32; 3],
) -> Option<Vec<[f32; 2]>> {
    let h = legaia_engine_field::camera_frame::BATTLE_GTE_H;
    let z = eye(*mesh.positions.first()?)[2];
    if z <= 0.0 {
        return None;
    }
    mesh.positions
        .iter()
        .map(|&p| {
            let e = eye(p);
            ((e[2] - z).abs() <= z * 1.0e-3).then(|| [e[0] * h / z, e[1] * h / z])
        })
        .collect()
}

/// The sides of a ring's lit outer rim: the edges one triangle alone holds
/// whose two corners reach the colour level `floor`. A pack mesh repeats its corners per face, so
/// edges are matched by position.
fn lit_rim(mesh: &legaia_tmd::mesh::VramMesh, floor: u8) -> Vec<[usize; 2]> {
    // `+ 0.0` makes one point of `-0.0` and `0.0`.
    let at = |i: usize| mesh.positions[i].map(|v| (v + 0.0).to_bits());
    let mut seen = std::collections::HashMap::new();
    for t in mesh.indices.as_chunks::<3>().0 {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let (a, b) = (a as usize, b as usize);
            let key = if at(a) < at(b) {
                (at(a), at(b))
            } else {
                (at(b), at(a))
            };
            seen.entry(key).or_insert(([a, b], 0)).1 += 1;
        }
    }
    let level = |i: usize| mesh.colors[i].into_iter().max().unwrap_or(0);
    seen.into_values()
        .filter(|(e, n)| *n == 1 && e.iter().all(|&i| level(i) >= floor))
        .map(|(e, _)| e)
        .collect()
}

/// How far out, of the way to its rim, a disc's bands carry on past it
/// ([`carry_ring_past_rim`]).
const DISC_BAND: f32 = 0.2;

/// Carry a flat ring's wall on past its outer rim, for a view `widen` times
/// the 4:3 one.
///
/// Gimard's fire tunnel (PROT 0903 arm 3's rings, seen by arms `4..=6`) is two
/// rings square to the lens, black at the inner rim and lit at the outer one,
/// and the outer rim stands just past the corners of the 4:3 picture: a wide
/// view showed it as the edges of twelve-sided panels at both sides. The copy
/// is the ring turned inside out about that rim, so the texture runs on
/// without a seam, in the rim's own colour. The ring itself is not touched.
///
/// Iota's vortex (PROT 0921 arm 5) is two textured discs on one plane, a
/// hexagon brightest at its rim and a decagon brightest in the middle. A disc
/// has no hole to turn out, so its bands past [`DISC_BAND`] of the way to the
/// rim stand in for the wall.
///
/// Only a rim that is lit and stands round the picture is taken. Anything
/// smaller has an edge the game shows. Returns whether the mesh was taken.
fn carry_ring_past_rim(
    mesh: &mut legaia_tmd::mesh::VramMesh,
    eye: impl Fn([f32; 3]) -> [f32; 3],
    widen: f32,
) -> bool {
    let Some(at) = square_to_lens(mesh, eye) else {
        return false;
    };
    let lit = mesh.colors.iter().flatten().copied().max().unwrap_or(0);
    let spans = |k: usize, by: f32| at.iter().any(|p| p[k] < -by) && at.iter().any(|p| p[k] > by);
    if lit < 0x10 || !spans(0, 160.0) || !spans(1, 112.0) {
        return false;
    }
    let mut rim = lit_rim(mesh, lit - lit / 4);
    // A disc may fall off toward its rim, and still ends in a visible edge.
    let falls_off = rim.is_empty();
    if falls_off {
        rim = lit_rim(mesh, 0x10.max(lit / 3));
    }
    if rim.len() < 6 {
        return false;
    }
    // Every side counts each of its two corners, and so does its neighbour.
    let count = 2.0 * rim.len() as f32;
    let centre: [f32; 3] = std::array::from_fn(|k| {
        rim.iter()
            .flatten()
            .map(|&i| mesh.positions[i][k])
            .sum::<f32>()
            / count
    });
    let mid: [f32; 2] =
        std::array::from_fn(|k| rim.iter().flatten().map(|&i| at[i][k]).sum::<f32>() / count);
    // One closed loop turns once about its middle. A spray of loose shards
    // round the picture (Vera's entrance, PROT 0905) has as many lit edges,
    // which turn back and forth.
    let turned: f32 = rim
        .iter()
        .map(|e| {
            let [a, b] = e.map(|i| (at[i][1] - mid[1]).atan2(at[i][0] - mid[0]));
            let d = (b - a).abs();
            d.min(std::f32::consts::TAU - d)
        })
        .sum();
    if (turned - std::f32::consts::TAU).abs() > 0.5 {
        return false;
    }
    // How far out a point stands, `1` on the rim: `p = u a + v b` on the side
    // `a..b` it lies toward, and that side's line is `u + v = 1`.
    let outward = |p: [f32; 2]| -> f32 {
        let cross = |a: [f32; 2], b: [f32; 2]| a[0] * b[1] - a[1] * b[0];
        let from = |q: [f32; 2]| [q[0] - mid[0], q[1] - mid[1]];
        let p = from(p);
        let toward = |e: &[usize; 2]| {
            let (a, b) = (from(at[e[0]]), from(at[e[1]]));
            let area = cross(a, b);
            (cross(p, b) / area, cross(a, p) / area)
        };
        rim.iter()
            .map(toward)
            .max_by(|x, y| x.0.min(x.1).total_cmp(&y.0.min(y.1)))
            .map_or(f32::INFINITY, |(u, v)| u + v)
    };
    // A turning rim's flat sides cross the picture's last few columns at the
    // corners in retail's own frame, so the test stops short of those.
    let corners = [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0f32]];
    if corners
        .iter()
        .any(|c| outward([c[0] * 140.0, c[1] * 105.0]) > 1.0)
    {
        return false;
    }
    let out: Vec<f32> = at.iter().map(|&p| outward(p)).collect();
    let rim_colour = mesh.colors[rim[0][0]];
    let hole = out.iter().copied().fold(1.0, f32::min);
    // A thin band is a shockwave on its way out, whose edge crosses the
    // margins: over every cast on the disc the tunnels' holes run
    // `0.10..=0.74` of the rim and the shockwaves' (Vera, Iota's gold ring,
    // Gilium) `0.82..=0.94`.
    let disc = hole < 0.1;
    if hole >= 0.78 || (falls_off && !disc) {
        return false;
    }
    let (faces, _) = mesh.indices.as_chunks::<3>();
    let mut faces = faces.to_vec();
    let hole = if disc {
        faces.retain(|t| t.iter().all(|&i| out[i as usize] >= DISC_BAND));
        let inner = faces.iter().flatten().map(|&i| out[i as usize]);
        inner.fold(1.0, f32::min)
    } else {
        hole
    };
    // A plain fan has only its hub inside the rim.
    if hole > 0.9 {
        return false;
    }
    // The copy ends just past the wide picture's corners. Carried further, a
    // side of a hexagon stands over 512 lines tall, and the renderer drops a
    // triangle past the GPU's size limit.
    let reach = corners
        .iter()
        .map(|c| outward([c[0] * 160.0 * widen, c[1] * 120.0]))
        .fold(1.0, f32::max)
        * 1.05;
    let stretch = ((reach - 1.0) / (1.0 - hole)).max(1.0);
    let base = mesh.positions.len() as u32;
    for (i, t) in out.iter().enumerate() {
        // A disc's hub has no direction to go, and no face kept here names it.
        let to = (1.0 + (1.0 - t) * stretch) / t.max(0.05);
        let p = mesh.positions[i];
        mesh.positions
            .push(std::array::from_fn(|k| centre[k] + (p[k] - centre[k]) * to));
        mesh.colors.push(rim_colour);
    }
    mesh.uvs.extend_from_within(..);
    mesh.cba_tsb.extend_from_within(..);
    mesh.normals.extend_from_within(..);
    // Turned inside out, a face keeps its side by winding the other way.
    for t in faces {
        let [a, b, c] = t.map(|i| i + base);
        mesh.indices.extend([a, c, b]);
    }
    true
}

/// Whether `mesh` is one flat colour, square to the lens, over every corner of
/// the 4:3 picture. `eye` takes a mesh corner to eye space.
fn is_screen_wash(mesh: &legaia_tmd::mesh::VramMesh, eye: impl Fn([f32; 3]) -> [f32; 3]) -> bool {
    let Some(first) = mesh.colors.first() else {
        return false;
    };
    if mesh.colors.iter().any(|c| c != first) {
        return false;
    }
    let at: Vec<[f32; 3]> = mesh.positions.iter().map(|&p| eye(p)).collect();
    let z = at[0][2];
    if z <= 0.0 || at.iter().any(|p| (p[2] - z).abs() > z * 1.0e-3) {
        return false;
    }
    let h = legaia_engine_field::camera_frame::BATTLE_GTE_H;
    let on = |i: u32| {
        let p = at[i as usize];
        [p[0] * h / z, p[1] * h / z]
    };
    [
        [-160.0, -120.0],
        [160.0, -120.0],
        [-160.0, 120.0],
        [160.0, 120.0],
    ]
    .iter()
    .all(|c: &[f32; 2]| {
        mesh.indices.as_chunks::<3>().0.iter().any(|t| {
            let v = t.map(on);
            let side = |a: [f32; 2], b: [f32; 2]| {
                (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
            };
            let s = [side(v[0], v[1]), side(v[1], v[2]), side(v[2], v[0])];
            // A ring with no hole has a triangle of no area at its hub.
            s.iter().any(|&x| x != 0.0)
                && (s.iter().all(|&x| x >= 0.0) || s.iter().all(|&x| x <= 0.0))
        })
    })
}

/// The share of its depth one step of [`order_tied_sheets`] brings a sheet
/// nearer by: past the rounding of two model matrices on one plane, and under
/// a third of a table entry at the depths a cast plays at.
const TIED_SHEET_SHARE: f32 = 1.0 / 1024.0;

/// The most steps [`order_tied_sheets`] gives one sheet.
const TIED_SHEET_STEPS: u32 = 16;

/// [`TIED_SHEET_SHARE`] at depth `z`, or eight steps of the depth buffer where
/// those are wider. A clean frame's depth is `1 - near / z` in an `f32`, whose
/// steps just under `1` are `2^-24`: at `32768`, where Iota's vortex stands,
/// one is 16 units of depth, and a share of `1/1024` is two of them.
fn tied_sheet_share(z: f32) -> f32 {
    const DEPTH_STEP: f32 = 1.0 / 16_777_216.0;
    let resolved = 8.0 * DEPTH_STEP * z / legaia_engine_camera::projection::PSX_NEAR;
    TIED_SHEET_SHARE.max(resolved)
}

/// Order a clean battle's flat, camera-facing nodes that stand on one plane as
/// retail's table does.
///
/// Two primitives in one ordering-table entry paint the one the dispatcher
/// walked first last ([`FxModelDraws::walked`]). A depth buffer has no such
/// rule: on one plane the rounding of the two model matrices decides, pixel for
/// pixel. Ozma's cast (`0xA0`) throws its stones and its smoke as flat sprites
/// on one plane `4838` deep, the stones opaque and black on half their frames.
/// Rounded nearer than the smoke walked ahead of it, a stone showed as a black
/// disc in it.
///
/// Each sheet moves toward the eye along its own view rays, a step past every
/// sheet it overlaps on screen that retail paints under it: one in a farther
/// entry, or one of its own entry walked behind it. It lands on the pixels it
/// had. A sheet that already stands a step clear of those stays put.
fn order_tied_sheets(nodes: &mut [FxMeshModel], cam: &PartCameraPose) {
    struct Sheet {
        node: usize,
        entry: i32,
        min: [f32; 2],
        max: [f32; 2],
        /// Its own depth, and the one it ends on.
        own: f32,
        z: f32,
    }
    let mut sheets: Vec<Sheet> = Vec::new();
    let eye = cam.eye_view(true);
    for (node, n) in nodes.iter().enumerate() {
        let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in &n.mesh.positions {
            let m = &n.model;
            let d = std::array::from_fn(|i| {
                m[i] * p[0] + m[4 + i] * p[1] + m[8 + i] * p[2] + m[12 + i]
            });
            for (k, c) in eye.point(d).into_iter().enumerate() {
                (min[k], max[k]) = (min[k].min(c), max[k].max(c));
            }
            // Not flat, whatever the rest of it does.
            if max[2] - min[2] >= 1.0 {
                break;
            }
        }
        if max[2] - min[2] < 1.0 && min[2] > 0.0 {
            sheets.push(Sheet {
                node,
                entry: (min[2].round() as i32) >> 4,
                min: [min[0], min[1]],
                max: [max[0], max[1]],
                own: min[2],
                z: min[2],
            });
        }
    }
    // Painted first to last: a sheet's depth is final before the ones over it
    // read it.
    sheets.sort_by_key(|s| std::cmp::Reverse((s.entry, nodes[s.node].walk, s.node)));
    for i in 1..sheets.len() {
        let (under, rest) = sheets.split_at_mut(i);
        let s = &mut rest[0];
        let share = tied_sheet_share(s.own);
        // The corners of two entries stand on two planes: compared as seen.
        let seen = |c: f32, of: &Sheet| c / of.own;
        let over = under.iter().filter(|b| {
            (0..2).all(|k| {
                seen(b.min[k], b) < seen(s.max[k], s) && seen(s.min[k], s) < seen(b.max[k], b)
            })
        });
        let clear = over.map(|b| b.z * (1.0 - share)).fold(s.own, f32::min);
        s.z = clear.max(s.own * (1.0 - TIED_SHEET_STEPS as f32 * share));
        if s.z < s.own {
            let n = &mut nodes[s.node];
            n.model = mat4_mul(&cam.nearer_by(1.0 - s.z / s.own, true), &n.model);
        }
    }
}

/// Compose this frame's effect model draws. `part_cam` is the retail camera
/// a part's `+0x52 & 0x780` camera-relative bits resolve against
/// (`FUN_8001CF50`), `None` under a host vantage; `plan_of` is the battle
/// actor pass's draw plan, which decides which bodies cast a shadow.
pub fn effect_model_draws(
    world: &World,
    part_cam: Option<&PartCameraPose>,
    plan_of: impl Fn(usize) -> Option<BattleActorDrawPlan>,
) -> FxModelDraws {
    let kind4 = world.active_effect_kind4_draws();
    effect_model_draws_at(world, part_cam, None, plan_of, false, kind4)
}

/// [`effect_model_draws`] without the ground shadows, over `kind4`, the
/// frame's `World::active_effect_kind4_draws`: a caller that reads that list
/// itself has it built once.
pub fn effect_model_draws_over(
    world: &World,
    part_cam: Option<&PartCameraPose>,
    kind4: Vec<legaia_engine_effects::effect_ribbon::RibbonDraw>,
) -> FxModelDraws {
    effect_model_draws_at(world, part_cam, None, |_| None, false, kind4)
}

/// [`effect_model_draws`] as the hosts draw them: under the smooth battle
/// camera each scene part and draw-kind-4 node stands where the drawn phase
/// puts it (`World::battle_fx_shift`), on the phase the bodies and the
/// camera draw on. [`effect_model_draws`] keeps the live placement, which is
/// what the frame census counts. `place` is the frame's GTE camera in PSX mode:
/// each node then carries its integer placement ([`FxPlacement`]).
pub fn effect_model_draws_drawn(
    world: &World,
    part_cam: Option<&PartCameraPose>,
    place: Option<&ActorGtePlace>,
    plan_of: impl Fn(usize) -> Option<BattleActorDrawPlan>,
) -> FxModelDraws {
    let kind4 = world.active_effect_kind4_draws();
    effect_model_draws_at(world, part_cam, place, plan_of, true, kind4)
}

/// A draw's node carried onto the drawn phase.
fn drawn_node(world: &World, node: Option<u32>, pos: &mut [f32; 3], rot: &mut [f32; 3]) {
    if let Some((dp, dr)) = node.and_then(|n| world.battle_fx_shift(n)) {
        for k in 0..3 {
            pos[k] += dp[k];
            rot[k] += dr[k];
        }
    }
}

fn effect_model_draws_at(
    world: &World,
    part_cam: Option<&PartCameraPose>,
    place: Option<&ActorGtePlace>,
    plan_of: impl Fn(usize) -> Option<BattleActorDrawPlan>,
    drawn: bool,
    kind4: Vec<legaia_engine_effects::effect_ribbon::RibbonDraw>,
) -> FxModelDraws {
    let battle = world.mode == SceneMode::Battle;
    let drawn = drawn && battle;
    let overworld = world.draw_mode() == SceneMode::WorldMap;
    // The passes whose draws keep retail's per-word winding test: battle and
    // the field-shaped ones. The prim dispatcher `FUN_80043390` lowers its
    // `NCLIP` mask only for a word carrying `0x08000000`
    // (`0x80043520..0x80043540`); the overworld swaps the prim handlers
    // (PROT 0901) and the minigame venues draw both sides.
    let per_word_cull = battle
        || matches!(
            world.draw_mode(),
            SceneMode::Field | SceneMode::Cutscene | SceneMode::Dance
        );
    let model_flip = if battle { WORLD_FLIP } else { IDENTITY };
    // A node's placement: `T(F world_pos)`, or - for a `+0x52 & 0x780`
    // node - the camera-relative prefix `FUN_8001CF50` resolves to; then
    // the rotation and the per-model flip.
    let node_scaled = |flags: u16, pos: [f32; 3], rot: [f32; 3], scale: u16| -> [f32; 16] {
        mat4_mul(
            &part_model_place_node(flags, pos, rot, scale, part_cam, battle),
            &mat4_mul(&part_rotation(rot, battle), &model_flip),
        )
    };
    let node = |flags: u16, pos: [f32; 3], rot: [f32; 3]| node_scaled(flags, pos, rot, 0x1000);
    // The dispatcher's case 5 skips a node whose origin stands nearer than its
    // view-depth floor (`effect_ribbon::node_near_reject_depth`), read off the
    // view depth its `MVMVA` stored: the world position `+0x14` under the
    // camera (`0x8001AE0C..0x8001AE34`), whatever camera-relative prefix the
    // node's draw takes after.
    let too_near = |pos: [f32; 3], rot: [f32; 3], floor: Option<f32>| {
        let (Some(cam), Some(floor)) = (part_cam, floor) else {
            return false;
        };
        let origin = node(0, pos, rot);
        cam.eye_point([origin[12], origin[13], origin[14]], battle)[2] < floor
    };
    let mut out = FxModelDraws::default();
    let shared_place = place.map(|g| std::sync::Arc::new(*g));
    let shared_place = shared_place.as_ref();
    if !overworld {
        out.effect_models = world
            .active_effect_models()
            .into_iter()
            .filter(|em| world.global_tmd(em.tmd_index as i16).is_some())
            .map(|em| FxIndexedModel {
                index: em.tmd_index,
                model: mat4_mul(&mat4_translation(em.world_pos), &model_flip),
            })
            .collect();
        out.parts = world
            .active_summon_part_draws()
            .into_iter()
            .chain(world.active_move_fx_part_draws())
            .map(|mut draw| {
                if drawn {
                    drawn_node(world, draw.node, &mut draw.world_pos, &mut draw.rot);
                }
                draw
            })
            .filter(|d| !too_near(d.world_pos, d.rot, d.near_reject_depth))
            .map(|draw| {
                // The part's render scale `+0x72` rides in its mesh; the
                // placement needs it only where retail's halfword lanes wrap.
                let model = node_scaled(draw.flags_52, draw.world_pos, draw.rot, draw.scale);
                FxPartModel {
                    model: match part_cam.filter(|_| draw.colour.split_quads) {
                        Some(cam) => mat4_mul(&cam.tessellated_link_nearer(battle), &model),
                        None => model,
                    },
                    // The far arm of a raised `+0x42` has no double-sided mask.
                    single_sided: per_word_cull
                        && (!draw.colour.double_sided || draw.object_effect_kind != 0),
                    far_corner: draw.links_at_far_corner(),
                    gte: shared_place.map(|g| FxPlacement {
                        on_pixels: fx_pixels_wants(if draw.flags_52 & 0x780 != 0 {
                            "partsrel"
                        } else if draw.colour.split_quads {
                            "partssplit"
                        } else {
                            "parts"
                        }),
                        ..FxPlacement::new(g, draw.flags_52, draw.world_pos, draw.rot, draw.scale)
                            .bursting_from(match draw.object_effect_kind {
                                0 => legaia_engine_effects::part_shatter::shard_offset(
                                    draw.shatter,
                                    draw.shatter_row,
                                ),
                                _ => [0; 3],
                            })
                    }),
                    draw,
                }
            })
            .collect();
    }
    let wash_cam = part_cam.filter(|_| battle && world.cast_wash_covers_far_bucket());
    out.kind4 = kind4
        .into_iter()
        .map(|mut rb| {
            if drawn {
                drawn_node(world, rb.node, &mut rb.world_pos, &mut rb.rot);
            }
            rb
        })
        .filter_map(|rb| {
            // The draw-kind-4 arm falls into the model draw (`case 5`), so
            // its node takes the render scale `+0x72` the mesh carries.
            let scale = (rb.object_effect_scale * 4096.0).round() as u16;
            let model = node_scaled(rb.flags_52, rb.world_pos, rb.rot, scale);
            (!too_near(rb.world_pos, rb.rot, rb.near_reject_depth)).then_some((rb, model))
        })
        .map(|(mut rb, model)| {
            if rb.object_effect_kind != 0 {
                let place = shared_place.map(|g| {
                    let scale = (rb.object_effect_scale * 4096.0).round() as u16;
                    FxPlacement::new(g, rb.flags_52, rb.world_pos, rb.rot, scale)
                });
                rb.mesh = far_arm_node_mesh(world, &rb, &model, part_cam, battle, place.as_ref());
                // The arm has run its own winding test on the quad.
                rb.single_sided = false;
            }
            // A shattering node's shards outside `FUN_80029DD8`'s depth
            // window (`shard_in_depth_window`), each corner's depth its view
            // depth under retail's camera.
            if battle
                && rb.shattered
                && rb.flags_52 & 0x780 == 0
                && let Some(cam) = part_cam
            {
                let eye = cam.eye_view(battle);
                shards_in_window_by(&mut rb.mesh, |p| {
                    let d = std::array::from_fn(|i| {
                        model[i] * p[0] + model[4 + i] * p[1] + model[8 + i] * p[2] + model[12 + i]
                    });
                    eye.point(d)[2]
                });
            }
            if let Some(cam) = wash_cam {
                let eye = cam.eye_view(battle);
                drop_far_bucket_quads(&mut rb.mesh, |p| {
                    let d = std::array::from_fn(|i| {
                        model[i] * p[0] + model[4 + i] * p[1] + model[8 + i] * p[2] + model[12 + i]
                    });
                    eye.point(d)[2]
                });
            }
            FxMeshModel {
                seat: None,
                walk: legaia_engine_core::world::fx_walk_rank(rb.node),
                model: match part_cam.filter(|_| rb.tessellated) {
                    Some(cam) => mat4_mul(&cam.tessellated_link_nearer(battle), &model),
                    None => model,
                },
                single_sided: per_word_cull && rb.single_sided,
                far_corner: rb.far_corner,
                near_buckets: rb.near_buckets,
                gte: shared_place.map(|g| {
                    let scale = (rb.object_effect_scale * 4096.0).round() as u16;
                    let place = FxPlacement::new(g, rb.flags_52, rb.world_pos, rb.rot, scale);
                    // The far arm and the shatter renderer cut the posed mesh.
                    let whole = rb.object_effect_kind == 0 && !rb.shattered;
                    let place = match rb.pose.as_ref().filter(|_| whole) {
                        Some(p) => place.posed(rb.flags_52, rb.world_pos, rb.rot, p),
                        None => place.bursting_from(rb.shard_off),
                    };
                    FxPlacement {
                        on_pixels: sprite_quad_on_pixels(&rb),
                        ..place
                    }
                }),
                builder: Some(rb.builder),
                tessellated: rb.tessellated,
                shattered: rb.shattered,
                far_arm: rb.object_effect_kind != 0,
                off_screen_test: rb.off_screen_test,
                mesh: rb.mesh,
            }
        })
        .collect();
    if let Some(cam) = part_cam.filter(|_| battle && place.is_none()) {
        order_tied_sheets(&mut out.kind4, cam);
    }
    out.shadows = crate::battle_draws::battle_ground_shadows_at(world, plan_of, place)
        .into_iter()
        .map(|(seat, rb, node)| FxMeshModel {
            walk: u64::MAX,
            seat: Some(seat),
            // Placed like a part (the frame flip on the translation too),
            // with no rotation: a bare `T(world_pos)` put the disc's lift on
            // the wrong side of the floor in the Y-up frame.
            model: mat4_mul(
                &part_model_place(rb.flags_52, rb.world_pos, part_cam, battle),
                &model_flip,
            ),
            single_sided: battle && rb.single_sided,
            far_corner: rb.far_corner,
            near_buckets: rb.near_buckets,
            gte: shared_place.zip(node).map(|(g, node)| FxPlacement {
                place: g.clone(),
                node,
                scale: 0x1000,
                on_pixels: fx_pixels_wants("shadows"),
                shard_off: [0; 3],
                rest: None,
            }),
            builder: None,
            tessellated: false,
            shattered: false,
            far_arm: false,
            off_screen_test: false,
            mesh: rb.mesh,
        })
        .collect();
    if let Some(cam) = part_cam.filter(|_| battle && shared_place.is_none()) {
        lift_blended_sheets(&mut out.kind4, cam);
    }
    // Field frame: the models compose on the raw retail frame, so the
    // camera-relative prefix takes no flip. The overworld draws these too:
    // the render dispatcher's case-5 model arm (`FUN_8001ADA4`) makes no mode
    // test, and the map display's pointer is one.
    out.field_parts = world
        .active_field_fx_part_draws()
        .into_iter()
        .map(|fp| {
            let at =
                node_model_prefix(fp.flags_52, fp.world_pos, fp.rot, fp.scale, part_cam, false)
                    .unwrap_or_else(|| mat4_translation(fp.world_pos));
            FxPartModel {
                model: mat4_mul(&at, &mat4_mul(&part_rotation(fp.rot, false), &model_flip)),
                // The native field pass culls these on the GPU under the
                // part's own double-sided bit (`FxFrame::push_draws`); the
                // play page bakes them, so it drops the back faces itself.
                single_sided: per_word_cull && !fp.colour.double_sided,
                far_corner: fp.links_at_far_corner(),
                gte: shared_place.map(|g| FxPlacement {
                    on_pixels: fx_pixels_wants("fieldparts"),
                    ..FxPlacement::new(g, fp.flags_52, fp.world_pos, fp.rot, fp.scale)
                }),
                draw: fp,
            }
        })
        .collect();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lit twelve-sided ring round the 4:3 picture grows a wall past its
    /// rim that covers a wide view, and keeps its own corners; a ring that
    /// ends inside the picture, a tilted one, one dark at the rim and a
    /// shockwave's thin band stay.
    #[test]
    fn a_tunnel_ring_round_the_picture_is_carried_past_its_rim() {
        let h = legaia_engine_field::camera_frame::BATTLE_GTE_H;
        let ring = |inner: f32, outer: f32, tilt: f32, rim: [u8; 3]| {
            let mut m = legaia_tmd::mesh::VramMesh::default();
            for i in 0..12 {
                let (sin, cos) = (i as f32 * std::f32::consts::TAU / 12.0).sin_cos();
                for (r, c) in [(inner, [0; 3]), (outer, rim)] {
                    m.positions.push([r * cos, r * sin, h + tilt * cos]);
                    m.colors.push(c);
                    m.uvs.push([0, 0]);
                    m.cba_tsb.push([0, 0]);
                    m.normals.push([0.0; 3]);
                }
                let (a, b) = (2 * i, 2 * ((i + 1) % 12));
                m.indices.extend([a, a + 1, b, b, a + 1, b + 1]);
            }
            m
        };
        let mut m = ring(90.0, 212.0, 0.0, [0x5F; 3]);
        let (had, faces) = (m.positions.clone(), m.indices.len());
        carry_ring_past_rim(&mut m, |p| p, 16.0 / 9.0 * 0.75);
        assert_eq!(m.positions[..had.len()], had[..]);
        assert_eq!(m.indices.len(), 2 * faces);
        for (i, p) in m.positions[had.len()..].iter().enumerate() {
            let r = p[0].hypot(p[1]);
            // The rim's corners stay on the rim, the inner ones go out past
            // the wide picture's corners.
            if i % 2 == 1 {
                assert!((r - 212.0).abs() < 0.01, "{r}");
            } else {
                assert!(r > 245.0 / (std::f32::consts::PI / 12.0).cos(), "{r}");
            }
            assert_eq!(m.colors[had.len() + i], [0x5F; 3]);
        }
        // The same ring's outer corners as twelve loose shards.
        let mut shards = ring(212.0, 260.0, 0.0, [0x5F; 3]);
        shards.colors.fill([0x5F; 3]);
        shards.indices = (0..12)
            .flat_map(|i| [2 * i, 2 * i + 1, 2 * i + 1])
            .collect();
        for i in 0..12usize {
            let mut p = shards.positions[2 * i + 1];
            p[0] += 9.0;
            shards.positions.push(p);
            shards.colors.push([0x5F; 3]);
            shards.uvs.push([0, 0]);
            shards.cba_tsb.push([0, 0]);
            shards.normals.push([0.0; 3]);
            shards.indices[3 * i + 2] = 24 + i as u32;
        }
        for mut keeps in [
            shards,
            ring(60.0, 120.0, 0.0, [0x5F; 3]),
            ring(90.0, 212.0, 40.0, [0x5F; 3]),
            ring(90.0, 212.0, 0.0, [0; 3]),
            ring(212.0 * 0.82, 212.0, 0.0, [0xFE, 0xBF, 0x0F]),
            ring(280.0 * 0.93, 280.0, 0.0, [0xBF, 0xBF, 0x5F]),
        ] {
            let n = keeps.positions.len();
            carry_ring_past_rim(&mut keeps, |p| p, 4.0 / 3.0);
            assert_eq!(keeps.positions.len(), n);
        }
    }

    /// A disc of several bands, brightest in the middle, carries its outer
    /// bands on past the rim of a wide view; one that ends dark at the rim
    /// and a plain fan stay.
    #[test]
    fn a_textured_disc_round_the_picture_is_carried_past_its_rim() {
        let h = legaia_engine_field::camera_frame::BATTLE_GTE_H;
        let disc = |radii: &[f32], levels: &[u8]| {
            let mut m = legaia_tmd::mesh::VramMesh::default();
            for (&r, &l) in radii.iter().zip(levels) {
                for i in 0..10 {
                    let (sin, cos) = (i as f32 * std::f32::consts::TAU / 10.0).sin_cos();
                    m.positions.push([r * cos, r * sin, h]);
                    m.colors.push([l; 3]);
                    m.uvs.push([0, 0]);
                    m.cba_tsb.push([0, 0]);
                    m.normals.push([0.0; 3]);
                }
            }
            for band in 0..radii.len() as u32 - 1 {
                for i in 0..10 {
                    let (a, b) = (10 * band + i, 10 * band + (i + 1) % 10);
                    m.indices.extend([a, a + 10, b, b, a + 10, b + 10]);
                }
            }
            m
        };
        let radii = [0.0, 56.0, 112.0, 168.0, 223.0];
        let mut m = disc(&radii, &[63, 55, 47, 39, 31]);
        let (had, faces) = (m.positions.clone(), m.indices.len());
        carry_ring_past_rim(&mut m, |p| p, 1.75);
        assert_eq!(m.positions[..had.len()], had[..]);
        // Three of the four bands: the hub's stays behind.
        assert_eq!(m.indices.len(), faces + faces / 4 * 3);
        let reach = m.indices[faces..]
            .iter()
            .map(|&i| m.positions[i as usize][0].hypot(m.positions[i as usize][1]))
            .fold(0.0, f32::max);
        assert!(
            reach * (std::f32::consts::PI / 10.0).cos() > 305.0,
            "{reach}"
        );
        for mut keeps in [
            disc(&radii, &[63, 47, 31, 15, 0]),
            disc(&[0.0, 223.0], &[63, 63]),
        ] {
            let n = keeps.positions.len();
            carry_ring_past_rim(&mut keeps, |p| p, 1.75);
            assert_eq!(keeps.positions.len(), n);
        }
    }

    /// Four corners past `SZ 0xFFFF` link in the table's last word; one
    /// corner back inside the range does not, and a triangle never does.
    #[test]
    fn saturated_quads_link_in_the_far_bucket() {
        assert_eq!(quad_link_otz([140_000.0; 4]) & 0xFFFC, FAR_BUCKET_OTZ);
        assert_eq!(quad_link_otz([65535.0; 4]) & 0xFFFC, FAR_BUCKET_OTZ);
        assert_ne!(
            quad_link_otz([140_000.0, 140_000.0, 140_000.0, 60_000.0]) & 0xFFFC,
            FAR_BUCKET_OTZ
        );
        assert_eq!(quad_link_otz([-5.0; 4]), 0);
    }

    /// Jedo's flash, a disc of four segments `0x8000` out: one colour over the
    /// 4:3 picture is a wash. Two colours, a disc short of a corner and one
    /// turned off the lens are not.
    #[test]
    fn a_one_colour_disc_over_the_picture_is_a_wash() {
        let disc = |half: f32, tilt: f32| {
            let rim = [[1.0, -1.0], [-1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]];
            let mut m = legaia_tmd::mesh::VramMesh::default();
            for k in 0..4 {
                let (a, b) = (rim[k], rim[(k + 1) % 4]);
                let base = m.positions.len() as u32;
                m.positions.extend([
                    [0.0, 0.0, 32768.0],
                    [0.0, 0.0, 32768.0],
                    [a[0] * half, a[1] * half, 32768.0 + a[0] * tilt],
                    [b[0] * half, b[1] * half, 32768.0 + b[0] * tilt],
                ]);
                m.colors.extend([[254; 3]; 4]);
                m.indices.extend([0, 1, 2, 2, 1, 3].map(|i: u32| base + i));
            }
            m
        };
        assert!(is_screen_wash(&disc(23168.0, 0.0), |p| p));
        assert!(!is_screen_wash(&disc(20000.0, 0.0), |p| p));
        assert!(!is_screen_wash(&disc(23168.0, 4096.0), |p| p));
        let mut lit = disc(23168.0, 0.0);
        lit.colors[0] = [0; 3];
        assert!(!is_screen_wash(&lit, |p| p));
    }

    /// Under the double-sided mask only the flat quad whose first half stands
    /// edge-on goes: `korb2_aluru_cannon`'s packets on vsync 325 lack this one.
    #[test]
    fn a_double_sided_flat_quad_on_an_edge_on_half_is_dropped() {
        let edge_on = [[144, 35], [129, 15], [147, 39], [133, 20]];
        let open = [[133, 20], [116, 17], [127, 22], [111, 20]];
        let away = [open[1], open[0], open[3], open[2]];
        assert!(!leaf_links(&edge_on, true, false));
        assert!(leaf_links(&edge_on, false, false), "a GT4 stays");
        assert!(
            leaf_links(&edge_on[..3], false, false),
            "so does a triangle"
        );
        assert!(leaf_links(&open, true, false) && leaf_links(&away, true, false));
        assert_ne!(leaf_links(&open, true, true), leaf_links(&away, true, true));
    }

    /// A flat quad turned past edge-on under a battle camera: the question a
    /// host asks before it copies the mesh answers what the copy would lose.
    #[test]
    fn asking_first_agrees_with_the_faces_that_go() {
        use legaia_tmd::mesh::TSB_FLAT_QUAD_BIT;
        let pose = legaia_engine_camera::projection::BattleCamPose {
            pitch: 0.0,
            yaw: 0.0,
            roll: 0.0,
            tr: [0.0, 0.0, 2000.0],
            focus: [0.0; 3],
        };
        let place = std::sync::Arc::new(ActorGtePlace::battle(&pose));
        let g = FxPlacement::new(&place, 0, [0.0; 3], [0.0; 3], 0x1000);
        let (mut eye, mut went, mut stayed) = (Vec::new(), 0, 0);
        for deg in 0..360 {
            let (s, c) = (deg as f32).to_radians().sin_cos();
            let at = |x: f32, y: f32| [x * c, y, x * s];
            let mut mesh = legaia_tmd::mesh::VramMesh {
                positions: vec![at(-9., -90.), at(9., -90.), at(-9., 90.), at(9., 90.)],
                cba_tsb: vec![[0, TSB_FLAT_QUAD_BIT]; 4],
                indices: vec![0, 1, 2, 2, 1, 3],
                ..Default::default()
            };
            let drops = leaf_faces_drops(&mesh, Some(&g), false, &mut eye);
            leaf_faces(&mut mesh, Some(&g), &[0.0; 16], false);
            assert_eq!(drops, mesh.indices.is_empty(), "{deg} degrees");
            if drops { went += 1 } else { stayed += 1 }
        }
        assert!(went > 0 && stayed > 0, "{went} went, {stayed} stayed");
    }

    /// Three sheets on one plane: the two that overlap stand in walk order,
    /// the one walked first nearest, on the pixels they had. The third
    /// overlaps neither and stays, and so does a sheet of another entry.
    #[test]
    fn sheets_on_one_plane_stand_in_walk_order() {
        let cam = PartCameraPose::from_battle(&legaia_engine_camera::projection::BattleCamPose {
            pitch: 0.0,
            yaw: 0.0,
            roll: 0.0,
            tr: [0.0, 0.0, 4838.0],
            focus: [0.0; 3],
        });
        let sheet = |x: f32, z: f32, walk: u64| FxMeshModel {
            mesh: legaia_tmd::mesh::VramMesh {
                positions: vec![
                    [-9.0, -9.0, 0.0],
                    [9.0, -9.0, 0.0],
                    [-9.0, 9.0, 0.0],
                    [9.0, 9.0, 0.0],
                ],
                ..Default::default()
            },
            model: mat4_translation([x, 0.0, z]),
            single_sided: false,
            far_corner: false,
            near_buckets: false,
            gte: None,
            builder: None,
            tessellated: false,
            shattered: false,
            far_arm: false,
            off_screen_test: false,
            seat: None,
            walk,
        };
        let eye = |n: &FxMeshModel| cam.eye_point(std::array::from_fn(|i| n.model[12 + i]), true);
        let mut nodes = [
            sheet(4.0, 0.0, 7),
            sheet(0.0, 0.0, 3),
            sheet(60.0, 0.0, 1),
            sheet(2.0, 400.0, 0),
        ];
        let was = nodes.clone();
        order_tied_sheets(&mut nodes, &cam);
        let (first, last) = (eye(&nodes[1]), eye(&nodes[0]));
        assert!(first[2] < last[2] - 1.0, "{first:?} {last:?}");
        for (n, w) in nodes.iter().zip(&was) {
            let (n, w) = (eye(n), eye(w));
            assert!((n[0] / n[2] - w[0] / w[2]).abs() < 1e-5, "{n:?} {w:?}");
        }
        for i in [0, 2, 3] {
            assert_eq!(nodes[i].model, was[i].model, "sheet {i}");
        }

        // Far off, where the depth buffer's own steps are tens of units, the
        // sheets still part by several of them, and one a little nearer stays
        // in front of the pile. The camera looks along the draw frame's `-z`
        // or `+z`: the depth decides which.
        let away = if eye(&sheet(0.0, 400.0, 0))[2] > eye(&sheet(0.0, 0.0, 0))[2] {
            1.0
        } else {
            -1.0
        };
        let far = away * (32768.0 - eye(&sheet(0.0, 0.0, 0))[2]);
        let mut nodes = [
            sheet(0.0, far, 7),
            sheet(0.0, far, 6),
            sheet(0.0, far, 5),
            sheet(0.0, far - away * 128.0, 8),
        ];
        order_tied_sheets(&mut nodes, &cam);
        let near = legaia_engine_camera::projection::PSX_NEAR;
        let depth = nodes.each_ref().map(|n| 1.0 - near / eye(n)[2]);
        for w in depth.windows(2) {
            assert!(w[0] - w[1] > 6.0 / 16_777_216.0, "{depth:?}");
        }
    }

    /// A sheet's faces in the margins come nearer whole and keep their pixels;
    /// one that reaches into the 4:3 picture stays.
    #[test]
    fn margin_faces_come_nearer_on_their_pixels() {
        let was = [
            [100.0, 0.0, 0.0],
            [250.0, 90.0, 0.0],
            [250.0, -90.0, 0.0],
            [220.0, 0.0, 0.0],
            [290.0, 90.0, 0.0],
            [290.0, -90.0, 0.0],
        ];
        let mut mesh = legaia_tmd::mesh::VramMesh {
            positions: was.to_vec(),
            indices: (0..6).collect(),
            ..Default::default()
        };
        // Drawn at 40 times the size, 40 times the plate distance off.
        let eye = |p: [f32; 3]| [p[0] * 40.0, -p[1] * 40.0, (p[2] + 256.0) * 40.0];
        bring_margin_faces_nearer(&mut mesh, eye);
        for (n, w) in mesh.positions.iter().zip(&was) {
            let (n, w) = (eye(*n), eye(*w));
            assert!((n[0] / n[2] - w[0] / w[2]).abs() < 1e-5, "{n:?} {w:?}");
            assert!((n[1] / n[2] - w[1] / w[2]).abs() < 1e-5, "{n:?} {w:?}");
        }
        assert_eq!(mesh.positions[..3], was[..3]);
        let z: Vec<f32> = mesh.positions[3..].iter().map(|p| eye(*p)[2]).collect();
        assert!(z.iter().all(|v| (v - z[0]).abs() < 0.1), "{z:?}");
        assert!(z[0] < 256.0 * 40.0 * 0.9, "{z:?}");
    }

    /// The far quads go, the near quad and every triangle stay.
    #[test]
    fn far_bucket_quads_are_dropped() {
        let quad = |z: f32| [[0.0, 0.0, z], [1.0, 0.0, z], [0.0, 1.0, z], [1.0, 1.0, z]];
        let mut mesh = legaia_tmd::mesh::VramMesh {
            positions: Vec::new(),
            uvs: Vec::new(),
            cba_tsb: Vec::new(),
            indices: Vec::new(),
            normals: Vec::new(),
            colors: Vec::new(),
        };
        for z in [200_000.0, 100.0] {
            let b = mesh.positions.len() as u32;
            mesh.positions.extend(quad(z));
            mesh.indices
                .extend_from_slice(&[b, b + 1, b + 2, b + 2, b + 1, b + 3]);
        }
        let b = mesh.positions.len() as u32;
        mesh.positions.extend(&quad(200_000.0)[..3]);
        mesh.indices.extend_from_slice(&[b, b + 1, b + 2]);
        drop_far_bucket_quads(&mut mesh, |p| p[2]);
        assert_eq!(mesh.indices, [4, 5, 6, 6, 5, 7, 8, 9, 10]);
    }

    /// A blended sheet on an opaque one's plane comes nearer the eye along
    /// its own rays when it stands ahead in the walk; one behind it, one on
    /// another plane and the opaque sheet itself stay.
    #[test]
    fn a_blended_sheet_is_lifted_over_the_opaque_one_on_its_plane() {
        let sheet = |walk: u64, blended: bool, z: f32, cone: f32| FxMeshModel {
            mesh: legaia_tmd::mesh::VramMesh {
                positions: vec![[0.0, 0.0, cone], [704.0, 0.0, 0.0], [0.0, 704.0, 0.0]],
                uvs: vec![[0; 2]; 3],
                cba_tsb: vec![[0, legaia_tmd::mesh::pack_tsb_semi(0, blended)]; 3],
                indices: vec![0, 1, 2],
                normals: vec![[0.0; 3]; 3],
                colors: vec![[0; 3]; 3],
            },
            model: mat4_translation([0.0, 0.0, z]),
            single_sided: false,
            far_corner: false,
            near_buckets: false,
            gte: None,
            builder: None,
            tessellated: false,
            shattered: false,
            far_arm: false,
            off_screen_test: false,
            seat: None,
            walk,
        };
        let cam = PartCameraPose {
            pitch: 0.0,
            yaw: 0.0,
            roll: 0.0,
            focus: [0.0; 3],
            tr_unit: [0.0, 0.0, 2000.0],
            base_scale: legaia_render_kernels::gte::BATTLE_BASE_SCALE,
        };
        let lifted = |nodes: &[FxMeshModel]| {
            let mut out = nodes.to_vec();
            lift_blended_sheets(&mut out, &cam);
            out.iter()
                .zip(nodes)
                .map(|(a, b)| a.model != b.model)
                .collect::<Vec<_>>()
        };
        let (glow, disc) = (sheet(1, true, -384.0, 0.0), sheet(4, false, -384.0, 0.0));
        assert_eq!(lifted(&[glow.clone(), disc.clone()]), [true, false]);
        assert_eq!(
            lifted(&[sheet(9, true, -384.0, 0.0), disc.clone()]),
            [false, false],
            "retail paints the later one first"
        );
        assert_eq!(lifted(&[sheet(1, true, -380.0, 0.0), disc]), [false, false]);
        assert_eq!(
            lifted(&[glow.clone(), sheet(4, false, -384.0, -2048.0)]),
            [false, false],
            "a cone is no sheet"
        );
        // Nearer, and on the pixels it had.
        let mut out = vec![glow.clone(), sheet(4, false, -384.0, 0.0)];
        lift_blended_sheets(&mut out, &cam);
        let at = |m: &[f32; 16]| {
            let p = [704.0f32, 0.0, 0.0];
            cam.eye_point(
                std::array::from_fn(|i| {
                    m[i] * p[0] + m[4 + i] * p[1] + m[8 + i] * p[2] + m[12 + i]
                }),
                true,
            )
        };
        let (was, now) = (at(&glow.model), at(&out[0].model));
        assert!(now[2] < was[2] - 1.0, "{was:?} -> {now:?}");
        assert!((now[0] / now[2] - was[0] / was[2]).abs() < 1.0e-5);
    }

    /// In a fight the parts and nodes interleave by their place in the list
    /// the dispatcher walks, a node without one behind them, and the shadows
    /// close the list; elsewhere each kind stands whole.
    #[test]
    fn a_fights_parts_and_nodes_stand_in_one_walk() {
        use legaia_engine_core::world::fx_walk_rank;
        let part = |node| FxPartModel {
            draw: SummonPartDraw {
                model_index: 0,
                node: Some(node),
                world_pos: [0.0; 3],
                rot: [0.0; 3],
                flags_52: 0,
                morph: Default::default(),
                scale: 0x1000,
                colour: legaia_render_kernels::sprite_arm::ColourWord::from_words(0, 0),
                shatter: 0,
                shatter_row: Default::default(),
                shatter_sweep: None,
                object_effect_kind: 0,
                near_buckets: false,
                near_reject_depth: None,
            },
            model: [0.0; 16],
            single_sided: false,
            far_corner: false,
            gte: None,
        };
        let node = |node| FxMeshModel {
            mesh: legaia_tmd::mesh::VramMesh {
                positions: Vec::new(),
                uvs: Vec::new(),
                cba_tsb: Vec::new(),
                indices: Vec::new(),
                normals: Vec::new(),
                colors: Vec::new(),
            },
            model: [0.0; 16],
            single_sided: false,
            far_corner: false,
            near_buckets: false,
            gte: None,
            builder: None,
            tessellated: false,
            shattered: false,
            far_arm: false,
            off_screen_test: false,
            seat: None,
            walk: fx_walk_rank(node),
        };
        let lists = FxModelDraws {
            parts: vec![part(0x1_0001), part(0x1_0004)],
            kind4: vec![node(Some(0x1_0000)), node(Some(0x1_0002)), node(None)],
            shadows: vec![node(None)],
            ..Default::default()
        };
        let order = |battle| -> Vec<(char, u64)> {
            let walked = lists.walked(battle);
            let key = |d: &FxWalkDraw| match d {
                FxWalkDraw::Part(p) => ('p', fx_walk_rank(p.draw.node) & 0xFF),
                FxWalkDraw::Node(n) => ('n', n.walk & 0xFF),
                FxWalkDraw::Shadow(_) => ('s', 0),
            };
            walked.iter().map(key).collect()
        };
        let last = [('n', 0xFF), ('s', 0)];
        assert_eq!(
            order(true),
            [&[('n', 0), ('p', 1), ('n', 2), ('p', 4)][..], &last].concat()
        );
        assert_eq!(
            order(false),
            [&[('p', 1), ('p', 4), ('n', 0), ('n', 2)][..], &last].concat()
        );
    }

    /// Under the identity draw matrix a clockwise triangle (y up) is a
    /// retail front face and stays, its reverse winding goes, and a triangle
    /// reaching behind the eye plane is left to the clip.
    #[test]
    fn retail_front_faces_keeps_the_clockwise_winding() {
        let id = [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ];
        let mut m = legaia_tmd::mesh::VramMesh {
            positions: vec![[0.0, 0.0, 0.5], [0.0, 1.0, 0.5], [1.0, 0.0, 0.5]],
            uvs: vec![[0, 0]; 3],
            cba_tsb: vec![[0, 0]; 3],
            indices: vec![0, 1, 2, 0, 2, 1],
            normals: vec![[0.0; 3]; 3],
            colors: vec![[0; 3]; 3],
        };
        retail_front_faces(&mut m, &id);
        assert_eq!(m.indices, vec![0, 1, 2]);
        let mut behind = id;
        behind[15] = -1.0;
        m.indices = vec![0, 2, 1];
        retail_front_faces(&mut m, &behind);
        assert_eq!(
            m.indices,
            vec![0, 2, 1],
            "no w > 0 vertex: kept for the clip"
        );
    }

    fn sprite() -> EffectSprite {
        EffectSprite {
            slot: None,
            world_pos: [10.0, -20.0, 30.0],
            size: [8.0, 4.0],
            uv: [16, 32],
            uv_size: [8, 4],
            page: 0,
            clut: 0,
            brightness: 0x80,
            flip_h: false,
            flip_v: false,
            age01: 0.0,
        }
    }

    #[test]
    fn the_uv_mirror_swaps_the_base_column_and_row() {
        let s = sprite();
        assert_eq!(
            sprite_corner_uvs(&s),
            [[16, 32], [23, 32], [16, 35], [23, 35]]
        );
        let m = EffectSprite {
            flip_h: true,
            flip_v: true,
            ..s
        };
        assert_eq!(
            sprite_corner_uvs(&m),
            [[23, 35], [16, 35], [23, 32], [16, 32]]
        );
    }

    #[test]
    fn corners_straddle_the_centre_by_the_half_extents() {
        let b = FxBillboard {
            sprite: sprite(),
            half: (2.0, 1.0),
            uv: [[0, 0]; 4],
            cba_tsb: [0, 0],
            placed: None,
            eye: None,
        };
        let [tl, tr, bl, br] = b.corners([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        assert_eq!(tl, [8.0, -19.0, 30.0]);
        assert_eq!(tr, [12.0, -19.0, 30.0]);
        assert_eq!(bl, [8.0, -21.0, 30.0]);
        assert_eq!(br, [12.0, -21.0, 30.0]);
    }

    /// A field ambient sprite-arm sheet (move-VM op `0x23`) with colour
    /// word `word`.
    fn field_sheet(word: u32) -> legaia_engine_core::world::ambient::AmbientPart {
        let mut st = legaia_engine_vm::move_vm::ActorState::new();
        st.move_substate = 4;
        st.field_9e = 0x4000;
        st.field_72 = 0x1000;
        st.field_74 = word;
        st.set_actor_u16(0xB4, 0x200);
        st.set_actor_u16(0xB6, 0x60);
        legaia_engine_core::world::ambient::AmbientPart {
            record_off: 0,
            model_sel: 0x4000,
            reserved: 0,
            buf: Vec::new(),
            state: st,
            finished: false,
            cell_fx: None,
            scroll_fx: Vec::new(),
            cycler: Default::default(),
            prev_morph_weights: Vec::new(),
            last_vm_ops: 0,
            last_vm_cycles: 0,
            vm_entered: false,
            last_image_moves: 0,
            scroll_fired: false,
            behind_walk: false,
        }
    }

    /// The prim dispatcher lowers its `NCLIP` mask only for a word carrying
    /// `0x08000000`, whatever the pass: a field sheet with the bit
    /// (`kor`'s steam, `0xC9000000`) keeps both faces, one without keeps its
    /// front faces, and the overworld draws both sides as before.
    #[test]
    fn a_kind4_nodes_word_decides_its_faces_on_the_field() {
        for (mode, word, single) in [
            (SceneMode::Field, 0xC900_0000, false),
            (SceneMode::Field, 0xC100_0000, true),
            (SceneMode::Cutscene, 0xC100_0000, true),
            (SceneMode::WorldMap, 0xC100_0000, false),
            (SceneMode::Fishing, 0xC100_0000, false),
        ] {
            let mut w = World {
                mode,
                ..World::default()
            };
            w.ambient.fx.push(field_sheet(word));
            let lists = effect_model_draws(&w, None, |_| None);
            assert_eq!(lists.kind4.len(), 1, "{mode:?}");
            assert_eq!(lists.kind4[0].single_sided, single, "{mode:?} {word:#x}");
        }
    }

    #[test]
    fn the_overworld_draws_no_pool_children() {
        let w = World {
            mode: SceneMode::WorldMap,
            ..World::default()
        };
        assert!(effect_billboards(&w, 1.0, None).is_empty());
        let lists = effect_model_draws(&w, None, |_| None);
        assert!(lists.effect_models.is_empty() && lists.parts.is_empty());
        assert!(lists.field_parts.is_empty());
    }
}
