//! Browser battle **effect** presentation: the browser twin of the native
//! window's per-frame FX block (`engine-shell`
//! `window/event_handler/redraw.rs` + `redraw_passes.rs` +
//! `window/geometry.rs`).
//!
//! [`crate::play_battle_render`] owns what stands *behind* the HUD (backdrop,
//! ground grid, actor meshes); this module owns what a cast, an art impact or
//! a summon puts *on top* of it. Four seams, each the same `World` API the
//! native window drains:
//!
//! * **effect-script spawns** (`BootSession::step_battle_presentation`, run
//!   from [`LegaiaRuntime::tick_battle_presentation`]):
//!   one request per effect record the per-actor effect-script walk consumed
//!   (the `FUN_801DEA50` port driven from the animation tick). The direct
//!   (`0x80`-flagged) form lands in the 2D effect pool
//!   (`World::try_spawn_effect`); the table form stages a `0x801F6324`
//!   prototype scene whose parts ride the move-VM part-draw seam
//!   (`World::spawn_action_table_effect`).
//! * **effect-pool billboards** ([`LegaiaRuntime::play_battle_fx_sync`]):
//!   camera-facing textured quads over `World::active_effect_sprites`, sized
//!   and UV-addressed from the effect bundle's inline atlas exactly like the
//!   native `effect_billboard_mesh` (retail `FUN_801E0088` pass 2). The
//!   native *diagnostic* outline has a twin here too - untextured hybrid-flat
//!   strips, because the page renderer has no Lines pipeline - behind the same
//!   default-off gate ([`FX_OUTLINE`] /
//!   [`LegaiaRuntime::set_battle_fx_outline`]).
//! * **3D FX models**: the `etmd.dat` effect meshes
//!   (`World::active_effect_models`) and the move-VM scene-graph parts
//!   (`World::active_summon_part_draws` + `active_move_fx_part_draws`), each
//!   resolved through `World::global_tmd` (the PROT 0871 effect-model
//!   library) and handed to the page as a ready model matrix.
//! * **the summon creature** ([`LegaiaRuntime::spawn_summon_creature_web`]):
//!   a player Seru-magic cast's namesake `battle_data` creature, seated in a
//!   high actor slot and drawn through the same enemy animation pipeline the
//!   monsters use - the browser twin of the native `spawn_summon_creature`.
//!
//! Everything the page receives is engine-composed: vertex arrays and 4x4
//! model matrices, never a `(position, rotation)` pair the page would have to
//! re-compose against a JS-side convention that can drift from the native
//! one.

use crate::runtime::LegaiaRuntime;
use legaia_engine_camera::psx_camera::{WORLD_FLIP, mat4_mul, mat4_scale};
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_world_views::effect_draws::facet_normals;
use wasm_bindgen::prelude::*;

/// Retail 4x uniform battle world scale - the shared value both hosts read
/// (`legaia_engine_session::battle_fx`), because every FX matrix folds it in
/// (the native `fx_cam = cam * scale(4.0)`).
use legaia_engine_session::battle_fx::BATTLE_WORLD_SCALE;

/// Outline strip width as a fraction of the billboard's larger side, with a
/// world-unit floor so a tiny sprite still reads. The native outline is a
/// `LineList`; the page has no line pipeline, so each edge draws as a thin
/// untextured quad through the hybrid-flat shader path.
const OUTLINE_FRAC: f32 = 0.03;
/// The model a part's own stream bakes through: its own frame, unmoved.
const IDENTITY_MODEL: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, //
    0.0, 1.0, 0.0, 0.0, //
    0.0, 0.0, 1.0, 0.0, //
    0.0, 0.0, 0.0, 1.0,
];
const OUTLINE_MIN: f32 = 1.0;

/// Whether the per-billboard debug outline is emitted. **Off by default**,
/// because retail draws no such rectangle.
///
/// This is the browser twin of the native window's `LEGAIA_DIAG_FX=1` gate on
/// `effect_sprite_line_geometry`. A WASM module has no process environment to
/// read, so the toggle is a module static the page (or a devtools console) can
/// flip through [`LegaiaRuntime::set_battle_fx_outline`]; the browser is
/// single-threaded, so an atomic is only for interior mutability.
///
/// # Why this needed a gate at all
///
/// The outline predates the battle-entry flame-atlas blit: it existed so a
/// spawn stayed readable when its texels were not resident. With the atlas
/// resident the textured quad draws on its own and the outline is purely in
/// the way - and it is not a faint one. Its vertices carry `flat.a = 0`, which
/// sends them down the page shader's untextured branch
/// (`site/js/webgl-shaders.js`, the `v_flat_rgba.a < 0.5` arm), and they carry
/// `cba_tsb = [0, 0]`, so `prim_semi` is clear and they rasterise in the
/// **opaque** pass at `alpha = 1.0`. The colour is R-dominant at every fade
/// (`(80 + 175f, 200f, 255f)` - dark red at the end of a sprite's animation,
/// rose in the middle), so what the page actually drew was an opaque red-ish
/// rectangle around every effect sprite in the fight.
///
/// The native window gated its twin off by default and this one was left on -
/// one edit, one host, exactly the drift shape `docs/tooling/host-drift.md`
/// describes.
static FX_OUTLINE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Flat RGBA an outline strip carries at animation fraction `age01`, matching
/// the native `effect_sprite_line_geometry` tint law. Alpha `0` is the page
/// shader's "untextured" flag, not an opacity.
fn outline_color(age01: f32) -> [u8; 4] {
    let fade = (1.0 - age01).clamp(0.0, 1.0);
    [
        (80.0 + 175.0 * fade) as u8,
        (200.0 * fade) as u8,
        (255.0 * fade) as u8,
        0,
    ]
}

/// Inward width of one outline strip for a billboard of pass-2 `size`.
fn outline_thickness(size: [f32; 2]) -> f32 {
    (size[0].max(size[1]) * OUTLINE_FRAC).max(OUTLINE_MIN)
}

/// An effect draw's `DRAW_ORDER_*` word, one under the page's `meanDepth`:
/// `1` links each primitive at its farthest corner, `2` links it ten
/// ordering-table buckets nearer.
fn link_order(far_corner: bool, near_buckets: bool) -> u8 {
    u8::from(far_corner) | (u8::from(near_buckets) << 1)
}

/// The far-corner bit of a [`link_order`] word.
const ORDER_FAR_CORNER: u8 = 1;

/// Which mesh pool an [`FxModelDraw::tmd_index`] indexes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum FxModelSource {
    /// `World::global_tmd_pool` (PROT 0871 effect library / `etmd.dat`):
    /// the page decodes + caches the mesh per fight through the
    /// `play_battle_fx_mesh_*` accessors.
    #[default]
    GlobalPool,
    /// The scene's own TMD pack (a field move-VM stager part, native
    /// `field_stager_tmds`): the page already holds env pack slot `i` as
    /// scene mesh `i`, or uploads it on demand via `field_mesh_posed(i, 0)`.
    ScenePack,
}

/// One 3D FX draw, already composed into the page's model-matrix space.
pub(crate) struct FxModelDraw {
    /// Index into the pool [`Self::source`] names - the page's mesh cache key.
    pub tmd_index: usize,
    /// The pool `tmd_index` indexes.
    pub source: FxModelSource,
    /// `scale(4) * T(pos) * Ry * Rx * Rz * scale(1,-1,1)`, column-major. The
    /// page multiplies its battle VP by this, which reproduces the native
    /// `fx_cam * model` exactly.
    pub model: [f32; 16],
    /// How the draw's primitives link ([`link_order`]).
    pub order: u8,
}

/// One frame's worth of built FX geometry, rebuilt by
/// [`LegaiaRuntime::play_battle_fx_sync`] and read back by the accessors.
#[derive(Default)]
pub(crate) struct BattleFxFrame {
    /// Billboard + outline vertex stream (world units, pre-scaled by the
    /// retail 4x so the page draws it under an identity model).
    pub positions: Vec<f32>,
    pub uvs: Vec<u8>,
    pub cba_tsb: Vec<u16>,
    pub indices: Vec<u32>,
    /// Per-vertex `[r, g, b, textured_flag]`: `255` on the billboard quads
    /// (sample VRAM, modulated by the retail brightness envelope), `0` on the
    /// outline strips (draw the flat colour).
    pub flat: Vec<u8>,
    /// Per-vertex normal, `3 x f32`: the normal the native pass lights the
    /// same vertex with ([`facet_normals`]), in the mesh's own object frame
    /// and not turned by its model matrix, as the native shader reads it. A
    /// billboard quad takes the native one face normal (`right x up` in the
    /// native frame). The enhanced light reads it; smoothed over the baked
    /// stream instead, a summon's crystal facets lit as the native frame's
    /// mirror image.
    pub normals: Vec<f32>,
    /// The billboard corners are in page space (the field twin's `Y`
    /// negated), so a quad's face normal takes the flip back to the native
    /// frame.
    pub page_space_quads: bool,
    pub models: Vec<FxModelDraw>,
    /// The baked nodes and parts whose primitives link at their farthest
    /// corner (`FxMeshModel::far_corner` / `FxPartModel::far_corner`), a
    /// stream of their own so the page draws them with that order word
    /// (`meanDepth` `2`), built on the first such draw. Its own `far` and
    /// `models` stay empty.
    pub far: Option<Box<BattleFxFrame>>,
    /// The battle ground shadows of a frame drawn in link order
    /// (`camera_frame::prim_link_entries` under PSX mode), as the caster's
    /// seat and an index into [`Self::parts`]: retail links each straight
    /// after its own body (`camera_frame::battle_body_link_rank`), ahead of
    /// the next seat's, so each is a stream of its own. Any other frame bakes
    /// them into the walk's runs.
    pub shadows: Vec<(usize, u32)>,
    /// The effect pool's billboards on a frame drawn in link order, as an
    /// index into [`Self::parts`]: retail links them ahead of every body
    /// (`BattleLinkClass::Pool`, the body draw tick's preamble runs the
    /// pool's walker). Any other frame keeps them in the main stream.
    pub pool: Option<u32>,
    /// The field move-VM parts and draw-kind-4 nodes a frame under a GTE draw
    /// camera (`play_render_gte_camera`) keeps out of the baked streams: each
    /// in its own object frame with its model, as the native field-FX pass
    /// draws each part (`FxFrame::push_draws`, `fx_cam * model`), so its
    /// clip matrix takes the whole registers retail loads for the part
    /// (`play_gte_draw_matrix`). Baked into world space, every corner of a
    /// part read as a float vertex under the page's camera matrix, and its
    /// edges left the window's.
    ///
    /// A battle frame keeps its baked runs here instead ([`Self::walk`]),
    /// already in page space under the identity model.
    pub parts: Vec<FxPartStream>,
    /// A battle frame's parts, draw-kind-4 nodes and effect models in the
    /// order they draw (`FxModelDraws::walked`): neighbours that bake and
    /// link by one rule share a run. Two draws tied in an ordering-table
    /// bucket blend in this order, so the kinds cannot each take a stream.
    pub walk: Vec<FxWalkStep>,
}

/// One draw of [`BattleFxFrame::walk`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum FxWalkStep {
    /// An index into [`BattleFxFrame::parts`].
    Run(u32),
    /// An index into [`BattleFxFrame::models`].
    Model(u32),
}

/// One field-FX part's own stream ([`BattleFxFrame::parts`]).
pub(crate) struct FxPartStream {
    /// The part's mesh in its own frame, render state applied and back faces
    /// dropped, laid out as the billboard stream.
    pub stream: BattleFxFrame,
    /// The page's model for it (`WORLD_FLIP * model`), column-major.
    pub model: [f32; 16],
    /// How its primitives link ([`link_order`]).
    pub order: u8,
    /// The draw's whole clip matrix, over corners in eye space
    /// ([`FxEye::clip`]). `model` still takes the corners to page space, for
    /// what reads a draw's place in the world.
    pub clip: Option<[f32; 16]>,
}

/// The eye space a PSX-mode battle's GTE-placed effects are drawn in, as the
/// native window draws them (`effect_draws::eye_placed`): each corner is the
/// whole eye point retail's `RTPS` holds, and the vertex stage only divides.
/// Through page space and back, a corner read a hair off its eye point and a
/// flat quad's edge took the next pixel row or column.
#[derive(Clone, Copy)]
struct FxEye {
    /// The camera's projection alone (`ActorGtePlace::eye_projection`).
    clip: [f32; 16],
    /// Eye space to page space.
    model: [f32; 16],
}

/// Eye depth under which the clean frame bakes an effect in eye space
/// ([`FxEye::close`]).
const FX_CLOSE_W: f32 = 1024.0;

impl FxEye {
    /// The eye space of the clean frame: `cam` as a projection over corners
    /// whose `z` is their eye depth. `cam` takes unscaled corners and `outer`
    /// scales them to page space. `None` for a camera with no eye point.
    fn close(cam: &[f32; 16], outer: &[f32; 16]) -> Option<Self> {
        use glam::{DMat3, DMat4, DVec3};
        let c = DMat4::from_cols_array(&cam.map(f64::from));
        let (up, ahead) = (c.row(1).truncate(), c.row(3).truncate());
        let s = ahead.length();
        let eye = c.inverse() * glam::DVec4::Z;
        if !(eye.is_finite() && s > 1e-9 && eye.w.abs() > 1e-12) {
            return None;
        }
        let z = ahead / s;
        let y = (up - z * up.dot(z)).try_normalize()?;
        let x = c.row(0).truncate().dot(y.cross(z)).signum() * y.cross(z);
        let model = DMat4::from_translation(eye.truncate() / eye.w)
            * DMat4::from_mat3(DMat3::from_cols(x, y, z))
            * DMat4::from_scale(DVec3::splat(1.0 / s));
        let mut clip = (c * model).to_cols_array().map(|v| v as f32);
        // The depth row is the corner's own z: whole, so nothing is floored off it.
        for (col, w) in [0.0, 0.0, 1.0, 0.0].into_iter().enumerate() {
            clip[col * 4 + 3] = w;
        }
        let page = DMat4::from_cols_array(&outer.map(f64::from)) * model;
        Some(Self {
            clip,
            model: page.to_cols_array().map(|v| v as f32),
        })
    }

    /// The matrix that bakes a draw into this eye space, for one that stands
    /// close to the eye. The near test floors each entry of the depth row, as
    /// the GTE's registers do: over a mesh's own corners that costs it
    /// nothing, over page-space ones up to two units of depth. Gilium's
    /// shockwave ring rides the camera at depth 64, the nearest that links,
    /// and the test dropped it from the page alone.
    fn bakes_close(&self, model: &[f32; 16]) -> Option<[f32; 16]> {
        let to_page = glam::DMat4::from_cols_array(&self.model.map(f64::from));
        let m = to_page.inverse() * glam::DMat4::from_cols_array(&model.map(f64::from));
        (m.w_axis.z < f64::from(FX_CLOSE_W)).then(|| m.to_cols_array().map(|v| v as f32))
    }
}

static EMPTY_FX_FRAME: BattleFxFrame = BattleFxFrame {
    positions: Vec::new(),
    uvs: Vec::new(),
    cba_tsb: Vec::new(),
    indices: Vec::new(),
    flat: Vec::new(),
    normals: Vec::new(),
    page_space_quads: false,
    models: Vec::new(),
    far: None,
    shadows: Vec::new(),
    pool: None,
    parts: Vec::new(),
    walk: Vec::new(),
};

impl BattleFxFrame {
    /// Where a baked draw goes: the far-corner stream or the main one.
    fn bake_target(&mut self, order: u8) -> &mut BattleFxFrame {
        if order & ORDER_FAR_CORNER != 0 {
            self.far.get_or_insert_with(Default::default)
        } else {
            self
        }
    }

    /// The baked run a battle draw joins ([`Self::walk`]): the last one when
    /// the last draw baked under the same link rule, else a new one.
    fn run_target(&mut self, order: u8, eye: Option<&FxEye>) -> &mut BattleFxFrame {
        let last = match self.walk.last() {
            Some(&FxWalkStep::Run(i))
                if self.parts[i as usize].order == order
                    && self.parts[i as usize].clip.is_some() == eye.is_some() =>
            {
                i
            }
            _ => {
                let i = self.push_part(order, eye);
                self.walk.push(FxWalkStep::Run(i));
                i
            }
        };
        &mut self.parts[last as usize].stream
    }

    /// A new baked stream, in eye space under `eye`, else in page space.
    fn push_part(&mut self, order: u8, eye: Option<&FxEye>) -> u32 {
        self.parts.push(FxPartStream {
            stream: BattleFxFrame::default(),
            model: eye.map_or(IDENTITY_MODEL, |e| e.model),
            order,
            clip: eye.map(|e| e.clip),
        });
        self.parts.len() as u32 - 1
    }

    /// The stream of the ground shadow `seat` casts ([`Self::shadows`]).
    fn shadow_target(&mut self, seat: usize, eye: Option<&FxEye>) -> &mut BattleFxFrame {
        let i = self.push_part(0, eye);
        self.shadows.push((seat, i));
        &mut self.parts[i as usize].stream
    }

    /// The pool billboards' own stream ([`Self::pool`]).
    fn pool_target(&mut self, eye: Option<&FxEye>) -> &mut BattleFxFrame {
        let i = match self.pool {
            Some(i) => i,
            None => self.push_part(0, eye),
        };
        self.pool = Some(i);
        &mut self.parts[i as usize].stream
    }

    /// Where a part or an effect model with a library mesh goes: the model
    /// list, and in a fight its place in the walk.
    fn push_model(&mut self, m: FxModelDraw, walked: bool) {
        if walked {
            self.walk.push(FxWalkStep::Model(self.models.len() as u32));
        }
        self.models.push(m);
    }

    /// Where one field-FX part bakes, and through which model: a stream of
    /// its own in its own frame under a GTE draw camera (`own`,
    /// [`Self::parts`]), else the shared stream through `model`.
    fn part_target(
        &mut self,
        own: bool,
        order: u8,
        model: [f32; 16],
    ) -> (&mut BattleFxFrame, [f32; 16]) {
        if own {
            self.parts.push(FxPartStream {
                stream: BattleFxFrame::default(),
                model,
                order,
                clip: None,
            });
            let last = self.parts.len() - 1;
            (&mut self.parts[last].stream, IDENTITY_MODEL)
        } else {
            (self.bake_target(order), model)
        }
    }

    /// The far-corner stream, empty when no draw went there.
    fn far_stream(&self) -> &BattleFxFrame {
        self.far.as_deref().unwrap_or(&EMPTY_FX_FRAME)
    }
}

/// Full 4x4 inverse (cofactor expansion), column-major. Returns `None` for a
/// singular matrix. Stands in for `glam::Mat4::inverse` - the native
/// billboard basis derivation inverts the *whole* FX camera (projection
/// included), and reproducing that exactly is what keeps the browser quads
/// facing the same way the native ones do.
fn mat4_inverse(m: &[f32; 16]) -> Option<[f32; 16]> {
    let mut inv = [0.0f32; 16];
    inv[0] = m[5] * m[10] * m[15] - m[5] * m[11] * m[14] - m[9] * m[6] * m[15]
        + m[9] * m[7] * m[14]
        + m[13] * m[6] * m[11]
        - m[13] * m[7] * m[10];
    inv[4] = -m[4] * m[10] * m[15] + m[4] * m[11] * m[14] + m[8] * m[6] * m[15]
        - m[8] * m[7] * m[14]
        - m[12] * m[6] * m[11]
        + m[12] * m[7] * m[10];
    inv[8] = m[4] * m[9] * m[15] - m[4] * m[11] * m[13] - m[8] * m[5] * m[15]
        + m[8] * m[7] * m[13]
        + m[12] * m[5] * m[11]
        - m[12] * m[7] * m[9];
    inv[12] = -m[4] * m[9] * m[14] + m[4] * m[10] * m[13] + m[8] * m[5] * m[14]
        - m[8] * m[6] * m[13]
        - m[12] * m[5] * m[10]
        + m[12] * m[6] * m[9];
    inv[1] = -m[1] * m[10] * m[15] + m[1] * m[11] * m[14] + m[9] * m[2] * m[15]
        - m[9] * m[3] * m[14]
        - m[13] * m[2] * m[11]
        + m[13] * m[3] * m[10];
    inv[5] = m[0] * m[10] * m[15] - m[0] * m[11] * m[14] - m[8] * m[2] * m[15]
        + m[8] * m[3] * m[14]
        + m[12] * m[2] * m[11]
        - m[12] * m[3] * m[10];
    inv[9] = -m[0] * m[9] * m[15] + m[0] * m[11] * m[13] + m[8] * m[1] * m[15]
        - m[8] * m[3] * m[13]
        - m[12] * m[1] * m[11]
        + m[12] * m[3] * m[9];
    inv[13] = m[0] * m[9] * m[14] - m[0] * m[10] * m[13] - m[8] * m[1] * m[14]
        + m[8] * m[2] * m[13]
        + m[12] * m[1] * m[10]
        - m[12] * m[2] * m[9];
    inv[2] = m[1] * m[6] * m[15] - m[1] * m[7] * m[14] - m[5] * m[2] * m[15]
        + m[5] * m[3] * m[14]
        + m[13] * m[2] * m[7]
        - m[13] * m[3] * m[6];
    inv[6] = -m[0] * m[6] * m[15] + m[0] * m[7] * m[14] + m[4] * m[2] * m[15]
        - m[4] * m[3] * m[14]
        - m[12] * m[2] * m[7]
        + m[12] * m[3] * m[6];
    inv[10] = m[0] * m[5] * m[15] - m[0] * m[7] * m[13] - m[4] * m[1] * m[15]
        + m[4] * m[3] * m[13]
        + m[12] * m[1] * m[7]
        - m[12] * m[3] * m[5];
    inv[14] = -m[0] * m[5] * m[14] + m[0] * m[6] * m[13] + m[4] * m[1] * m[14]
        - m[4] * m[2] * m[13]
        - m[12] * m[1] * m[6]
        + m[12] * m[2] * m[5];
    inv[3] = -m[1] * m[6] * m[11] + m[1] * m[7] * m[10] + m[5] * m[2] * m[11]
        - m[5] * m[3] * m[10]
        - m[9] * m[2] * m[7]
        + m[9] * m[3] * m[6];
    inv[7] = m[0] * m[6] * m[11] - m[0] * m[7] * m[10] - m[4] * m[2] * m[11]
        + m[4] * m[3] * m[10]
        + m[8] * m[2] * m[7]
        - m[8] * m[3] * m[6];
    inv[11] = -m[0] * m[5] * m[11] + m[0] * m[7] * m[9] + m[4] * m[1] * m[11]
        - m[4] * m[3] * m[9]
        - m[8] * m[1] * m[7]
        + m[8] * m[3] * m[5];
    inv[15] = m[0] * m[5] * m[10] - m[0] * m[6] * m[9] - m[4] * m[1] * m[10]
        + m[4] * m[2] * m[9]
        + m[8] * m[1] * m[6]
        - m[8] * m[2] * m[5];
    let det = m[0] * inv[0] + m[1] * inv[4] + m[2] * inv[8] + m[3] * inv[12];
    if det.abs() < 1e-12 {
        return None;
    }
    let d = 1.0 / det;
    for v in inv.iter_mut() {
        *v *= d;
    }
    Some(inv)
}

/// `normalize(linear3x3(m) * v)` - the `glam::Mat4::transform_vector3` +
/// `normalize_or_zero` pair the native basis derivation uses.
fn transform_dir(m: &[f32; 16], v: [f32; 3]) -> [f32; 3] {
    let x = m[0] * v[0] + m[4] * v[1] + m[8] * v[2];
    let y = m[1] * v[0] + m[5] * v[1] + m[9] * v[2];
    let z = m[2] * v[0] + m[6] * v[1] + m[10] * v[2];
    let len = (x * x + y * y + z * z).sqrt();
    if len < 1e-9 {
        [0.0, 0.0, 0.0]
    } else {
        [x / len, y / len, z / len]
    }
}

/// Push one effect-pool billboard into the page's stream: the textured quad
/// at `corners` (already in page space), then - behind the default-off
/// [`FX_OUTLINE`] diagnostic - four thin untextured strips along its edges,
/// faded by age like the native `effect_sprite_line_geometry`. `basis` is
/// the camera's world `[right, up]`; `scale` is the factor the corners took
/// on the way to page space, which the strip inset takes too.
fn push_billboard(
    frame: &mut BattleFxFrame,
    b: &legaia_engine_world_views::effect_draws::FxBillboard,
    corners: [[f32; 3]; 4],
    basis: [[f32; 3]; 2],
    scale: f32,
) {
    // The retail pass-2 brightness envelope writes `r = g = b = brightness`
    // on the GPU packet, and the page's textured branch applies retail's
    // `texel * colour / 128`, so the envelope rides the RGB lanes verbatim
    // (`0x80` neutral; see `effect_vm::pool::pass2_brightness`).
    let v = b.sprite.brightness;
    push_quad(frame, corners, b.uv, b.cba_tsb, [v, v, v, 255]);
    if !FX_OUTLINE.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let col = outline_color(b.sprite.age01);
    let t = outline_thickness(b.sprite.size) * scale;
    let [right, up] = basis;
    let inset =
        |a: [f32; 3], dir: [f32; 3]| [a[0] + dir[0] * t, a[1] + dir[1] * t, a[2] + dir[2] * t];
    let [tl, tr, bl, br] = corners;
    let down = [-up[0], -up[1], -up[2]];
    let left = [-right[0], -right[1], -right[2]];
    // (outer_a, outer_b, inward) per edge: top, bottom, left, right.
    for (a, b2, inward) in [
        (tl, tr, down),
        (bl, br, up),
        (tl, bl, right),
        (tr, br, left),
    ] {
        push_quad(
            frame,
            [a, b2, inset(a, inward), inset(b2, inward)],
            [[0, 0]; 4],
            [0, 0],
            col,
        );
    }
}

/// One quad (TL / TR / BL / BR) into the page's billboard stream.
fn push_quad(
    frame: &mut BattleFxFrame,
    corners: [[f32; 3]; 4],
    uv: [[u8; 2]; 4],
    cba_tsb: [u16; 2],
    flat: [u8; 4],
) {
    let base = (frame.positions.len() / 3) as u32;
    // The native billboard's one normal toward the viewer (`right x up`,
    // `geometry::effect_billboard_mesh`); the light takes `|N.L|`, so the
    // winding's sign does not matter.
    let mut face = quad_face_normal(&corners);
    if frame.page_space_quads {
        face[1] = -face[1];
    }
    for (p, uv) in corners.iter().zip(uv) {
        frame.positions.extend_from_slice(p);
        frame.normals.extend_from_slice(&face);
        frame.uvs.extend_from_slice(&uv);
        frame.cba_tsb.extend_from_slice(&cba_tsb);
        frame.flat.extend_from_slice(&flat);
    }
    frame
        .indices
        .extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 1, base + 3]);
}

/// The unit normal of a quad's TL / TR / BL plane, zero when degenerate.
fn quad_face_normal(c: &[[f32; 3]; 4]) -> [f32; 3] {
    unit(face_cross(c[0], c[1], c[2]))
}

/// `(b - a) x (c - a)`, unnormalised (its length is twice the area).
fn face_cross(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]
}

fn unit(n: [f32; 3]) -> [f32; 3] {
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len > 1e-12 {
        [n[0] / len, n[1] / len, n[2] / len]
    } else {
        [0.0; 3]
    }
}

/// Bake a per-frame mesh into the billboard stream through `model` (the
/// page's model list addresses library meshes by index, so a mesh only this
/// frame has rides the stream instead).
fn bake_mesh(frame: &mut BattleFxFrame, model: &[f32; 16], m: &legaia_tmd::mesh::VramMesh) {
    let normals = facet_normals(&m.positions, &m.normals, &m.indices);
    bake_mesh_lit(frame, model, m, &normals);
}

/// [`bake_mesh`] under `normals` the caller took, off the object's own
/// corners, before the GTE's placement moved them.
fn bake_mesh_lit(
    frame: &mut BattleFxFrame,
    model: &[f32; 16],
    m: &legaia_tmd::mesh::VramMesh,
    normals: &[[f32; 3]],
) {
    let base = (frame.positions.len() / 3) as u32;
    for (i, p) in m.positions.iter().enumerate() {
        let w = [
            model[0] * p[0] + model[4] * p[1] + model[8] * p[2] + model[12],
            model[1] * p[0] + model[5] * p[1] + model[9] * p[2] + model[13],
            model[2] * p[0] + model[6] * p[1] + model[10] * p[2] + model[14],
        ];
        frame.positions.extend_from_slice(&w);
        frame.uvs.extend_from_slice(&m.uvs[i]);
        frame.cba_tsb.extend_from_slice(&m.cba_tsb[i]);
        let c = m.colors[i];
        frame.flat.extend_from_slice(&[c[0], c[1], c[2], 255]);
        frame.normals.extend_from_slice(&normals[i]);
    }
    frame.indices.extend(m.indices.iter().map(|&ix| base + ix));
}

/// [`bake_mesh`] for a mesh's untextured (`F*` / `G*`) prims: `flat.a = 0`
/// sends each vertex down the page shader's untextured arm, and the TSB half
/// carries the prim's blend word (ABE bit 15, ABR bits 5..=6), the packing
/// the native colour pipeline reads off [`legaia_tmd::mesh::ColorMesh::blend`].
fn bake_color_mesh(frame: &mut BattleFxFrame, model: &[f32; 16], m: &legaia_tmd::mesh::ColorMesh) {
    let base = (frame.positions.len() / 3) as u32;
    // The native colour mesh carries no normals: each prim lights off its
    // object-space facet.
    let normals = facet_normals(&m.positions, &[], &m.indices);
    for (i, p) in m.positions.iter().enumerate() {
        let w = [
            model[0] * p[0] + model[4] * p[1] + model[8] * p[2] + model[12],
            model[1] * p[0] + model[5] * p[1] + model[9] * p[2] + model[13],
            model[2] * p[0] + model[6] * p[1] + model[10] * p[2] + model[14],
        ];
        frame.positions.extend_from_slice(&w);
        frame.uvs.extend_from_slice(&[0, 0]);
        frame
            .cba_tsb
            .extend_from_slice(&[0, m.blend.get(i).copied().unwrap_or(0)]);
        let c = m.colors[i];
        frame.flat.extend_from_slice(&[c[0], c[1], c[2], 0]);
        frame.normals.extend_from_slice(&normals[i]);
    }
    frame.indices.extend(m.indices.iter().map(|&ix| base + ix));
}

/// The effect models of `lists` into the page's model list, behind the
/// page's `outer` frame.
fn push_effect_models(
    frame: &mut BattleFxFrame,
    lists: &legaia_engine_world_views::effect_draws::FxModelDraws,
    outer: &[f32; 16],
    walked: bool,
) {
    for em in &lists.effect_models {
        let m = FxModelDraw {
            tmd_index: em.index,
            source: FxModelSource::GlobalPool,
            model: mat4_mul(outer, &em.model),
            order: 0,
        };
        frame.push_model(m, walked);
    }
}

/// Put a culled mesh on the GTE's corners and return the matrix that bakes
/// them: into page space, or as they stand when the stream is in eye space.
fn place_fx(
    g: &legaia_engine_world_views::effect_draws::FxPlacement,
    positions: &mut [[f32; 3]],
    outer: &[f32; 16],
    cam: &[f32; 16],
    eye: bool,
) -> [f32; 16] {
    if eye && g.apply_eye(positions, cam).is_some() {
        return IDENTITY_MODEL;
    }
    mat4_mul(outer, &g.apply(positions))
}

/// One summon / move-FX part behind the page's `outer` frame: baked, or a
/// library mesh in the model list. A part whose render state is not its rest
/// mesh (armed VDF morph lanes, a render scale, a colour word: the Spirit
/// aura's cones grow, spin and fade) bakes `World::part_draw_vram_mesh` - the
/// mesh the native part pass uploads. `walked` keeps the draw's place in the
/// battle's walk ([`BattleFxFrame::walk`]).
fn push_fx_part(
    frame: &mut BattleFxFrame,
    world: &legaia_engine_core::world::World,
    p: &legaia_engine_world_views::effect_draws::FxPartModel,
    outer: &[f32; 16],
    cam: &[f32; 16],
    walked: bool,
    eye: Option<&FxEye>,
) {
    if world.global_tmd(p.draw.model_index as i16).is_none() {
        return;
    }
    let eye = eye.filter(|_| {
        p.gte.is_some() && legaia_engine_world_views::effect_draws::eye_placed(p.eye_kind())
    });
    let order = link_order(p.far_corner, p.draw.near_buckets);
    let target =
        |frame: &mut BattleFxFrame, m: &legaia_tmd::mesh::VramMesh, model, normals: &[_]| {
            let to = if walked {
                frame.run_target(order, eye)
            } else {
                frame.bake_target(order)
            };
            bake_mesh_lit(to, &model, m, normals);
        };
    let model = mat4_mul(outer, &p.model);
    // A single-sided battle part keeps retail's front faces only, and a
    // bank-3 word's quads take the leaf's whole-quad rejects, as the
    // native pass uploads them (`effect_draws::part_seen_mesh`): baked,
    // rest mesh or not. `cam` times the part matrix is the draw's MVP.
    // So is a part on the GTE's corners, which no library mesh holds.
    if (p.single_sided || p.draw.colour.split_quads || p.gte.is_some())
        && let Some(mut m) =
            legaia_engine_world_views::effect_draws::part_seen_mesh(world, p, Some(cam))
    {
        let normals = facet_normals(&m.positions, &m.normals, &m.indices);
        let model = p.gte.as_ref().map_or(model, |g| {
            place_fx(g, &mut m.positions, outer, cam, eye.is_some())
        });
        target(frame, &m, model, &normals);
        return;
    }
    if !p.draw.draws_rest_mesh()
        && let Some(m) = world.part_draw_vram_mesh(&p.draw)
    {
        let normals = facet_normals(&m.positions, &m.normals, &m.indices);
        target(frame, &m, model, &normals);
        return;
    }
    let m = FxModelDraw {
        tmd_index: p.draw.model_index,
        source: FxModelSource::GlobalPool,
        model,
        order,
    };
    frame.push_model(m, walked);
}

impl LegaiaRuntime {
    /// The live FX camera: the page's battle view-projection with the retail
    /// 4x world scale composed on, i.e. the native `fx_cam`.
    fn fx_cam(&self, aspect: f32) -> Option<[f32; 16]> {
        let vp = self.play_battle_camera_vp(aspect);
        if vp.len() != 16 {
            return None;
        }
        let mut m = [0.0f32; 16];
        m.copy_from_slice(&vp);
        let scale: [f32; 16] = [
            BATTLE_WORLD_SCALE,
            0.0,
            0.0,
            0.0, //
            0.0,
            BATTLE_WORLD_SCALE,
            0.0,
            0.0, //
            0.0,
            0.0,
            BATTLE_WORLD_SCALE,
            0.0, //
            0.0,
            0.0,
            0.0,
            1.0,
        ];
        Some(mat4_mul(&m, &scale))
    }

    /// Rebuild [`Self::battle_fx`] for this frame at the page's viewport
    /// `aspect`. Returns the billboard vertex count (`0` = nothing to draw),
    /// so the page can skip the upload entirely on a quiet frame.
    ///
    /// The billboard basis comes from the inverse of the FX camera, exactly
    /// as the native `build_effect_billboards` derives it, so both hosts'
    /// quads face the camera that actually draws them.
    fn build_battle_fx(&mut self, aspect: f32) {
        use legaia_engine_world_views::effect_draws::{
            EyeKind, FxWalkDraw, effect_billboards, effect_model_draws_drawn, eye_placed,
        };
        let mut frame = BattleFxFrame::default();
        if !self.play_battle_active() {
            self.battle_fx = frame;
            return;
        }
        let Some(cam) = self.fx_cam(aspect) else {
            self.battle_fx = frame;
            return;
        };
        let Some(inv) = mat4_inverse(&cam) else {
            self.battle_fx = frame;
            return;
        };
        let right = transform_dir(&inv, [1.0, 0.0, 0.0]);
        let up = transform_dir(&inv, [0.0, 1.0, 0.0]);
        let Some(host) = self.scene_host.host() else {
            self.battle_fx = frame;
            return;
        };
        let world = &host.world;

        // --- 2D effect pool: one textured quad (+ diag outline) per child --
        // The list both hosts draw (`effect_draws::effect_billboards`): the
        // centre flipped into the battle camera's Y-up frame (a billboard has
        // no model matrix to carry the flip), the half-extents out of the 4x
        // view scale, the texel corners mirrored, the TSB semi bit set. The
        // page's VP is unscaled, so every corner takes the 4x here - the
        // battle mode's base matrix, the scale the native window takes from
        // the same kernel, stage or no stage.
        let s = legaia_engine_session::battle_fx::battle_world_scale(world);
        // PSX mode draws each quad and node on the GTE's own corners, as the native
        // window does.
        let place = self
            .page_toggles
            .psx_render
            .then(|| legaia_render_kernels::gte::ActorGtePlace::battle(&self.battle_cam_pose()));
        let by_link = self.page_toggles.psx_render
            && legaia_engine_field::camera_frame::prim_link_entries(SceneMode::Battle);
        let outer = mat4_scale(s);
        let eye = place
            .as_ref()
            .and_then(|p| p.eye_projection(&cam))
            .map(|clip| FxEye {
                clip,
                model: mat4_mul(&outer, &mat4_mul(&inv, &clip)),
            });
        let close = if self.page_toggles.psx_render {
            None
        } else {
            FxEye::close(&cam, &outer)
        };
        let sprites = effect_billboards(world, s, place.as_ref());
        let pool_eye = eye.as_ref().filter(|_| {
            by_link && eye_placed(EyeKind::Billboard) && sprites.iter().all(|b| b.eye.is_some())
        });
        for b in sprites {
            let page = b.corners(right, up).map(|c| [c[0] * s, c[1] * s, c[2] * s]);
            let corners = b.eye.filter(|_| pool_eye.is_some()).unwrap_or(page);
            let target = if by_link {
                frame.pool_target(pool_eye)
            } else {
                &mut frame
            };
            push_billboard(target, &b, corners, [right, up], s);
        }

        // --- 3D FX models ------------------------------------------------
        // The model list both hosts draw (`effect_draws::effect_model_draws`,
        // native frame), with the FX camera's 4x world scale folded in front
        // (the page multiplies its unscaled battle VP by these). Effect
        // models first, then the parts and the draw-kind-4 nodes as the
        // dispatcher walks them and the battle ground shadows
        // (`FxModelDraws::walked`) - the native order.
        let part_cam =
            legaia_render_kernels::gte::PartCameraPose::from_battle(&self.battle_cam_pose());
        let mut lists = effect_model_draws_drawn(world, Some(&part_cam), place.as_ref(), |i| {
            self.battle_draw_plan(i)
        });
        if !self.page_toggles.psx_render {
            legaia_engine_world_views::effect_draws::widen_screen_washes(
                &mut lists,
                &part_cam,
                self.page_toggles.view_widen,
            );
        }
        push_effect_models(&mut frame, &lists, &outer, true);
        for d in lists.walked(true) {
            let (n, shadow) = match d {
                FxWalkDraw::Part(p) => {
                    push_fx_part(&mut frame, world, p, &outer, &cam, true, eye.as_ref());
                    continue;
                }
                FxWalkDraw::Node(n) => (n, false),
                FxWalkDraw::Shadow(n) => (n, by_link),
            };
            let mut model = mat4_mul(&outer, &n.model);
            let mut eye = eye.filter(|_| n.gte.is_some() && eye_placed(n.eye_kind()));
            if let Some((c, m)) = close
                .filter(|_| n.gte.is_none() && n.seat.is_none())
                .and_then(|c| Some((c, c.bakes_close(&model)?)))
            {
                (eye, model) = (Some(c), m);
            }
            let target = match n.seat.filter(|_| shadow) {
                Some(seat) => frame.shadow_target(seat, eye.as_ref()),
                None => frame.run_target(link_order(n.far_corner, n.near_buckets), eye.as_ref()),
            };
            // A single-sided node keeps retail's front faces only, as the
            // native pass uploads it (`effect_draws::retail_front_faces`).
            if n.single_sided || n.gte.is_some() {
                let mut m = n.mesh.clone();
                // `cam` is the page's VP with the 4x scale `outer` composed,
                // so it times the node matrix is the draw's own MVP.
                legaia_engine_world_views::effect_draws::leaf_faces(
                    &mut m,
                    n.gte.as_ref(),
                    &mat4_mul(&cam, &n.model),
                    n.single_sided,
                );
                let normals = facet_normals(&m.positions, &m.normals, &m.indices);
                if let Some(g) = &n.gte {
                    model = place_fx(g, &mut m.positions, &outer, &cam, eye.is_some());
                }
                bake_mesh_lit(target, &model, &m, &normals);
            } else {
                bake_mesh(target, &model, &n.mesh);
            }
        }
        lists.recycle();
        self.battle_fx = frame;
    }

    /// The FIELD twin of [`Self::build_battle_fx`]: the effect-pool
    /// billboards, the `etmd` effect models, the summon / move-FX parts, the
    /// field move-VM stager parts and the draw-kind-4 nodes, out of the same
    /// list the native redraw draws on every field frame
    /// (`effect_draws`; on the overworld only the draw-kind-4 list carries
    /// anything). The page used to simulate these (`tick_world_effects`)
    /// and draw none of them, because its only FX draw call sat inside the
    /// battle branch.
    ///
    /// `vp` is the page's field view-projection (column-major, the matrix
    /// `buildWorldOrbitVp` built for this frame), in **page space**: the
    /// retail world with Y negated, which is how every field draw on the
    /// page lands (`placementModelScaledY`'s `-sc` row). So each native
    /// model matrix takes `diag(1,-1,1)` as its LAST (outermost) factor,
    /// and each billboard centre is flipped the same way before the
    /// camera-basis corners are added. Field FX carry no world scale, so
    /// half-extents are the raw pass-2 size.
    fn build_field_fx(&mut self, vp: [f32; 16]) {
        use legaia_engine_world_views::effect_draws::{
            effect_billboards, effect_model_draws_drawn,
        };
        let mut frame = BattleFxFrame::default();
        let Some(host) = self.scene_host.host() else {
            self.battle_fx = frame;
            return;
        };
        let world = &host.world;
        if world.mode == SceneMode::Battle {
            self.battle_fx = frame;
            return;
        }
        let Some(inv) = mat4_inverse(&vp) else {
            self.battle_fx = frame;
            return;
        };
        let right = transform_dir(&inv, [1.0, 0.0, 0.0]);
        let up = transform_dir(&inv, [0.0, 1.0, 0.0]);
        let flip = |p: [f32; 3]| [p[0], -p[1], p[2]];
        frame.page_space_quads = true;
        for b in effect_billboards(world, 1.0, None) {
            let corners = b.corners_at(flip(b.sprite.world_pos), right, up);
            push_billboard(&mut frame, &b, corners, [right, up], 1.0);
        }
        // The engine camera the page draws through this frame (the same
        // `resolve_field_camera` frame [`Self::play_camera_vp`] built `vp`
        // from), for the parts' `+0x52` camera-relative bits. `None` when the
        // page drew through its own orbit: nothing to undo.
        let part_cam = self
            .engine_camera
            .filter(|(m, _)| *m == vp)
            .and_then(|(_, frame)| frame.field_view())
            .map(|v| legaia_render_kernels::gte::PartCameraPose::from_field_view(&v));
        // PSX mode places each part and draw-kind-4 node on the GTE's own
        // corners (`FxPlacement`), as the native field pass does: a node's
        // `f32` matrix is not one the whole-register camera reads, and a
        // Genesis Tree burst's hub stood a pixel right of retail's.
        let place = self
            .page_toggles
            .psx_render
            .then(|| self.exact_actor_place(true).map(|(p, _)| p))
            .flatten();
        let Some(host) = self.scene_host.host() else {
            self.battle_fx = frame;
            return;
        };
        let world = &host.world;
        let lists = effect_model_draws_drawn(world, part_cam.as_ref(), place.as_ref(), |_| None);
        let outer = WORLD_FLIP;
        // The page draws this frame both-sided (`nclip: 0`), so a
        // single-sided part or node drops its back faces here, as the native
        // pass does before upload. `cull` times a native model is its MVP.
        let cull = mat4_mul(&vp, &outer);
        push_effect_models(&mut frame, &lists, &outer, false);
        for p in &lists.parts {
            push_fx_part(&mut frame, world, p, &outer, &cull, false, None);
        }
        // Field move-VM stager parts resolve against the SCENE's TMD pack
        // (`model_sel` relative to the spawn base = pack slot), not the
        // effect library - the page holds that pack as its env meshes.
        // A part with a render state of its own (scale `+0x72`, colour word
        // `+0x74` / `+0x78`: `opdeene`'s additive light cone) bakes its pack
        // mesh with that state applied, as the native field-FX pass uploads.
        // Under a GTE draw camera each part keeps its own frame and model
        // ([`BattleFxFrame::parts`]), as the native pass draws it.
        let own_parts = self.frame_gte_camera.is_some();
        // The untextured facets of the map display's pointer blend by the mode
        // the packet before each left in the GPU.
        let carried = host.map_pointer_modes(
            &glam::Mat4::from_cols_array(&cull),
            self.frame_gte_camera.as_ref(),
            part_cam.as_ref(),
            &lists,
            self.field.as_ref().map_or(0, |f| f.pack_count),
            &|slot| {
                let i = *self.field.as_ref()?.env_tmds.get(slot)?;
                let t = self.res()?.tmds.get(i)?;
                Some((&*t.tmd, &t.raw[..]))
            },
        );
        for (i, fp) in lists.field_parts.iter().enumerate() {
            let order = link_order(fp.far_corner, fp.draw.near_buckets);
            let model = mat4_mul(&outer, &fp.model);
            if (!fp.draw.draws_rest_mesh() || fp.gte.is_some())
                && let Some(rtmd) = self
                    .field
                    .as_ref()
                    .and_then(|f| f.env_tmds.get(fp.draw.model_index).copied())
                    .and_then(|i| self.res()?.tmds.get(i))
            {
                // A part with armed morph lanes bakes its own staged
                // vertices (`FUN_8001ADA4` -> `FUN_8001C604`), as the native
                // field-FX pass uploads them.
                let morphed = world.field_part_tmd(&fp.draw, &rtmd.tmd, &rtmd.raw);
                let tmd = morphed.as_ref().unwrap_or(&rtmd.tmd);
                let mut m = legaia_tmd::mesh::tmd_to_vram_mesh(tmd, &rtmd.raw);
                if !fp.draw.draws_rest_mesh() {
                    fp.draw.apply_render_state(&mut m);
                }
                if fp.single_sided {
                    legaia_engine_world_views::effect_draws::retail_front_faces(
                        &mut m,
                        &mat4_mul(&cull, &fp.model),
                    );
                }
                // On the GTE's corners in PSX mode, lit by the part's own
                // facets, as the native pass.
                let normals = facet_normals(&m.positions, &m.normals, &m.indices);
                let model = match &fp.gte {
                    Some(g) => mat4_mul(&outer, &g.apply(&mut m.positions)),
                    None => model,
                };
                let (target, bake) = frame.part_target(own_parts, order, model);
                bake_mesh_lit(target, &bake, &m, &normals);
                // The untextured prims take the same state - the native
                // field-FX pass's colour half. The map display's pointer is
                // all `F*` / `G*`, so without this it baked nothing.
                let mut c = legaia_tmd::mesh::tmd_to_color_mesh(tmd, &rtmd.raw);
                if !fp.draw.draws_rest_mesh() {
                    fp.draw.apply_render_state_color(&mut c);
                }
                if let Some(modes) = carried.get(&i) {
                    legaia_tmd::mesh::carry_untextured_prim_abrs(&mut c, tmd, &rtmd.raw, |o, n| {
                        modes.of(o, n)
                    });
                }
                if let Some(g) = &fp.gte {
                    g.apply(&mut c.positions);
                }
                bake_color_mesh(target, &bake, &c);
                continue;
            }
            frame.models.push(FxModelDraw {
                tmd_index: fp.draw.model_index,
                source: FxModelSource::ScenePack,
                model,
                order,
            });
        }
        for n in &lists.kind4 {
            let order = link_order(n.far_corner, n.near_buckets);
            if n.single_sided || n.gte.is_some() {
                let mut m = n.mesh.clone();
                legaia_engine_world_views::effect_draws::leaf_faces(
                    &mut m,
                    n.gte.as_ref(),
                    &mat4_mul(&cull, &n.model),
                    n.single_sided,
                );
                // Lit by the node's own facets, taken before the GTE moves
                // its corners, as the native pass.
                let normals = facet_normals(&m.positions, &m.normals, &m.indices);
                let model = match &n.gte {
                    Some(g) => mat4_mul(&outer, &g.apply(&mut m.positions)),
                    None => mat4_mul(&outer, &n.model),
                };
                let (target, bake) = frame.part_target(own_parts, order, model);
                bake_mesh_lit(target, &bake, &m, &normals);
            } else {
                let (target, bake) =
                    frame.part_target(own_parts, order, mat4_mul(&outer, &n.model));
                bake_mesh(target, &bake, &n.mesh);
            }
        }
        lists.recycle();
        self.battle_fx = frame;
    }

    /// Spawn a player Seru-magic cast's namesake `battle_data` creature into
    /// the live battle - the browser twin of the native window's
    /// `spawn_summon_creature`. The world half (the seat, its texture slot,
    /// idle and clip set) is the session step both hosts run
    /// (`battle_stage::seat_summon_creature`), whether or not this page holds
    /// a battle render; the render half injects the texture into the seat's
    /// slot (`battle_render_mesh`) and re-uploads the whole battle scene on
    /// the bumped generation instead of appending a single GPU mesh.
    pub(crate) fn spawn_summon_creature_web(&mut self, spell_id: u8) {
        let Some(host) = self.scene_host.host_mut() else {
            return;
        };
        let Ok(archive) = host
            .index
            .entry_bytes(legaia_engine_session::battle_stage::MONSTER_ARCHIVE_PROT_INDEX)
        else {
            return;
        };
        let Some(seat) = legaia_engine_session::battle_stage::seat_summon_creature(
            host,
            spell_id,
            &archive,
            self.summon_actor_slot,
        ) else {
            return;
        };
        self.bind_summon_mesh(seat);
    }

    /// The draw half of a seated creature: its texture into the fight's VRAM
    /// and its mesh on the seat.
    pub(crate) fn bind_summon_mesh(
        &mut self,
        seat: legaia_engine_session::battle_stage::SummonSeat,
    ) {
        self.summon_actor_slot = Some(seat.slot);
        let legaia_engine_session::battle_stage::SummonSeat {
            slot,
            tex_slot,
            asset,
        } = seat;
        let Some(br) = self.battle_render.as_ref() else {
            return;
        };
        let mut vram = br.vram.clone();
        let mesh = &asset.mesh;
        let Ok(tmd) = legaia_tmd::parse(mesh.tmd_bytes()) else {
            return;
        };
        let Some(vmesh) = mesh.battle_render_mesh(tex_slot, &mut vram) else {
            return;
        };
        if vmesh.indices.is_empty() {
            return;
        }
        let object_ids =
            legaia_tmd::mesh::tmd_to_vram_mesh_with_object_ids(&tmd, mesh.tmd_bytes()).1;
        let idle = asset.idle.clone();
        let rest_pose = idle
            .as_ref()
            .and_then(|a| a.frames.first())
            .map(|f| {
                f.iter()
                    .flat_map(|t| {
                        [
                            t.tx as i32,
                            t.ty as i32,
                            t.tz as i32,
                            t.rx as i32,
                            t.ry as i32,
                            t.rz as i32,
                        ]
                    })
                    .collect::<Vec<i32>>()
            })
            .unwrap_or_default();
        // The creature's clip morphs blend over this source, as a monster's do
        // (`play_battle_actor_morph`).
        let morph_src = std::sync::Arc::new((tmd, mesh.tmd_bytes().to_vec()));

        let Some(br) = self.battle_render.as_mut() else {
            return;
        };
        br.push_summon_actor(
            vram, tex_slot, slot, vmesh, object_ids, rest_pose, morph_src,
        );
        self.battle_render_generation = self.battle_render_generation.wrapping_add(1);
        if let Some(br) = self.battle_render.as_mut() {
            br.generation = self.battle_render_generation;
        }
    }
}

#[wasm_bindgen]
impl LegaiaRuntime {
    /// Rebuild this frame's battle FX geometry at the page's viewport
    /// `aspect` and return the billboard **vertex** count (`0` = no
    /// billboards this frame). Call once per battle frame before the
    /// `play_battle_fx_*` accessors; they read the cache this fills.
    pub fn play_battle_fx_sync(&mut self, aspect: f32) -> u32 {
        self.build_battle_fx(aspect);
        (self.battle_fx.positions.len() / 3) as u32
    }

    /// The field-frame twin of [`Self::play_battle_fx_sync`]: rebuild this
    /// frame's FIELD effect geometry (effect-pool billboards, `etmd` models,
    /// summon / move-FX parts, field stager parts) against the page's field
    /// view-projection `vp` (16 floats, column-major, page space) and return
    /// the billboard vertex count. The same `play_battle_fx_*` accessors then
    /// read the cache; a draw whose
    /// [`Self::play_battle_fx_model_is_scene_pack`] is `true` indexes the
    /// scene's env pack (already uploaded as scene mesh `tmd`) rather than
    /// the battle FX mesh cache. Empty in battle; on the overworld the
    /// draw-kind-4 nodes (the sprite-arm quads) and the field parts (the map
    /// display's pointer) draw.
    pub fn play_field_fx_sync(&mut self, vp: &[f32]) -> u32 {
        if vp.len() != 16 {
            self.battle_fx = BattleFxFrame::default();
            return 0;
        }
        let mut m = [0.0f32; 16];
        m.copy_from_slice(vp);
        self.build_field_fx(m);
        (self.battle_fx.positions.len() / 3) as u32
    }

    /// Whether FX model draw `i` indexes the scene's TMD pack (a field
    /// stager part) instead of the global effect pool. See
    /// [`Self::play_field_fx_sync`].
    pub fn play_battle_fx_model_is_scene_pack(&self, i: u32) -> bool {
        self.battle_fx
            .models
            .get(i as usize)
            .is_some_and(|m| m.source == FxModelSource::ScenePack)
    }

    /// Turn the per-billboard debug outline on or off (**off** by default).
    ///
    /// The browser twin of the native window's `LEGAIA_DIAG_FX=1` gate: it
    /// stamps a flat rectangle around every effect sprite so a spawn stays
    /// readable when its texels are not resident. Retail draws no such
    /// rectangle, so normal play leaves it off; the page never has to call
    /// this, and a devtools console can flip it for one session.
    pub fn set_battle_fx_outline(&mut self, on: bool) {
        FX_OUTLINE.store(on, std::sync::atomic::Ordering::Relaxed);
    }

    /// Whether [`Self::set_battle_fx_outline`] is currently on.
    pub fn battle_fx_outline(&self) -> bool {
        FX_OUTLINE.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Billboard + outline vertex positions, `3 x f32` per vertex, already in
    /// the page's battle-VP space (the retail 4x world scale is folded in, so
    /// the page draws them under an **identity** model matrix).
    /// The stamp of the billboard stream the last sync built
    /// (`play_battle_fx_positions` and its siblings): the same non-zero number
    /// while every stream (positions, UVs, CBA / TSB, indices, colours,
    /// normals) is word for word the last one asked about, a new one when any
    /// moves, so the page keeps the mesh it uploaded under it. `0` with no
    /// billboards.
    pub fn play_battle_fx_stamp(&mut self) -> u32 {
        let key = fx_stream_key(&self.battle_fx);
        match key {
            Some(k) => self
                .exact_stamps
                .stamp(crate::play::exact_actors::EXACT_SLOT_FX, k),
            None => 0,
        }
    }

    /// [`Self::play_battle_fx_stamp`] for the far-corner stream
    /// (`play_battle_fx_far_*`).
    pub fn play_battle_fx_far_stamp(&mut self) -> u32 {
        let key = fx_stream_key(self.battle_fx.far_stream());
        match key {
            Some(k) => self
                .exact_stamps
                .stamp(crate::play::exact_actors::EXACT_SLOT_FX + 1, k),
            None => 0,
        }
    }

    pub fn play_battle_fx_positions(&self) -> Vec<f32> {
        self.battle_fx.positions.clone()
    }

    /// Per-vertex normals, `3 x f32` ([`BattleFxFrame::normals`]): the native
    /// pass's own normal stream for each baked vertex, which the page binds
    /// for the enhanced light instead of smoothing its own.
    pub fn play_battle_fx_normals(&self) -> Vec<f32> {
        self.battle_fx.normals.clone()
    }

    pub fn play_battle_fx_uvs(&self) -> Vec<u8> {
        self.battle_fx.uvs.clone()
    }

    pub fn play_battle_fx_cba_tsb(&self) -> Vec<u16> {
        self.battle_fx.cba_tsb.clone()
    }

    pub fn play_battle_fx_indices(&self) -> Vec<u32> {
        self.battle_fx.indices.clone()
    }

    /// Per-vertex `[r, g, b, textured_flag]`: `255` on the textured billboard
    /// quads, `0` on the outline strips (the page's hybrid-flat shader path).
    pub fn play_battle_fx_flat_rgba(&self) -> Vec<u8> {
        self.battle_fx.flat.clone()
    }

    /// The far-corner stream's vertex count ([`BattleFxFrame::far`]): the
    /// baked nodes and parts whose primitives link at their farthest corner,
    /// which the page uploads as a mesh of its own and draws with
    /// `meanDepth` `2`. Read after [`Self::play_battle_fx_sync`] /
    /// [`Self::play_field_fx_sync`].
    pub fn play_battle_fx_far_vertex_count(&self) -> u32 {
        (self.battle_fx.far_stream().positions.len() / 3) as u32
    }

    /// The far-corner stream's positions (the layout of
    /// [`Self::play_battle_fx_positions`]).
    pub fn play_battle_fx_far_positions(&self) -> Vec<f32> {
        self.battle_fx.far_stream().positions.clone()
    }

    pub fn play_battle_fx_far_uvs(&self) -> Vec<u8> {
        self.battle_fx.far_stream().uvs.clone()
    }

    pub fn play_battle_fx_far_cba_tsb(&self) -> Vec<u16> {
        self.battle_fx.far_stream().cba_tsb.clone()
    }

    pub fn play_battle_fx_far_indices(&self) -> Vec<u32> {
        self.battle_fx.far_stream().indices.clone()
    }

    pub fn play_battle_fx_far_flat_rgba(&self) -> Vec<u8> {
        self.battle_fx.far_stream().flat.clone()
    }

    /// The far-corner stream's normals (the layout of
    /// [`Self::play_battle_fx_normals`]).
    pub fn play_battle_fx_far_normals(&self) -> Vec<f32> {
        self.battle_fx.far_stream().normals.clone()
    }

    /// The battle ground shadows of a frame drawn in link order
    /// ([`BattleFxFrame::shadows`]), two words each: the caster's seat, and
    /// the `play_field_fx_part_*` stream holding its shadow, which the page
    /// links straight after that seat's body. Empty on any other frame.
    pub fn play_battle_fx_shadow_parts(&self) -> Vec<u32> {
        let shadows = self.battle_fx.shadows.iter();
        shadows.flat_map(|&(seat, i)| [seat as u32, i]).collect()
    }

    /// The `play_field_fx_part_*` stream holding the effect pool's billboards
    /// on a frame drawn in link order ([`BattleFxFrame::pool`]), which the
    /// page links ahead of the bodies; `-1` on any other frame.
    pub fn play_battle_fx_pool_part(&self) -> i32 {
        self.battle_fx.pool.map_or(-1, |i| i as i32)
    }

    /// A battle frame's model, part and node draws in the order they draw
    /// ([`BattleFxFrame::walk`]), two words each: `0` and the index of a
    /// baked run (`play_field_fx_part_*`), or `1` and the index of a model
    /// draw (`play_battle_fx_model_*`).
    pub fn play_battle_fx_walk(&self) -> Vec<u32> {
        self.battle_fx
            .walk
            .iter()
            .flat_map(|s| match *s {
                FxWalkStep::Run(i) => [0, i],
                FxWalkStep::Model(i) => [1, i],
            })
            .collect()
    }

    /// How many field-FX parts drew in streams of their own this frame
    /// ([`BattleFxFrame::parts`]: a frame under a GTE draw camera). Part `i`
    /// is a mesh the page uploads (`play_field_fx_part_*(i)`, laid out as
    /// the billboard stream) and draws through
    /// [`Self::play_field_fx_part_model`].
    pub fn play_field_fx_part_count(&self) -> u32 {
        self.battle_fx.parts.len() as u32
    }

    /// Part `i`'s model, `16 x f32` column-major (the page's `vp` times it
    /// is the native `fx_cam * model`); empty past the last part.
    pub fn play_field_fx_part_model(&self, i: u32) -> Vec<f32> {
        self.fx_part(i)
            .map(|p| p.model.to_vec())
            .unwrap_or_default()
    }

    /// Part `i`'s ready clip matrix, for a part whose corners are in eye space
    /// ([`FxEye`]); empty for one drawn under the page's `vp` and its model.
    pub fn play_field_fx_part_clip(&self, i: u32) -> Vec<f32> {
        self.fx_part(i)
            .and_then(|p| p.clip)
            .map(|c| c.to_vec())
            .unwrap_or_default()
    }

    /// How part `i`'s primitives link: its `DRAW_ORDER_*` word, one under the
    /// page's `meanDepth`.
    pub fn play_field_fx_part_order(&self, i: u32) -> u8 {
        self.fx_part(i).map_or(0, |p| p.order)
    }

    /// [`Self::play_battle_fx_stamp`] for part `i`'s stream.
    pub fn play_field_fx_part_stamp(&mut self, i: u32) -> u32 {
        let key = self.fx_part(i).and_then(|p| fx_stream_key(&p.stream));
        match key {
            Some(k) => self
                .exact_stamps
                .stamp(crate::play::exact_actors::EXACT_SLOT_FX + 3 + i, k),
            None => 0,
        }
    }

    pub fn play_field_fx_part_positions(&self, i: u32) -> Vec<f32> {
        self.fx_part(i)
            .map(|p| p.stream.positions.clone())
            .unwrap_or_default()
    }

    pub fn play_field_fx_part_uvs(&self, i: u32) -> Vec<u8> {
        self.fx_part(i)
            .map(|p| p.stream.uvs.clone())
            .unwrap_or_default()
    }

    pub fn play_field_fx_part_cba_tsb(&self, i: u32) -> Vec<u16> {
        self.fx_part(i)
            .map(|p| p.stream.cba_tsb.clone())
            .unwrap_or_default()
    }

    pub fn play_field_fx_part_indices(&self, i: u32) -> Vec<u32> {
        self.fx_part(i)
            .map(|p| p.stream.indices.clone())
            .unwrap_or_default()
    }

    pub fn play_field_fx_part_flat_rgba(&self, i: u32) -> Vec<u8> {
        self.fx_part(i)
            .map(|p| p.stream.flat.clone())
            .unwrap_or_default()
    }

    pub fn play_field_fx_part_normals(&self, i: u32) -> Vec<f32> {
        self.fx_part(i)
            .map(|p| p.stream.normals.clone())
            .unwrap_or_default()
    }

    /// [`Self::play_field_fx_part_order`] for FX model draw `i`.
    pub fn play_battle_fx_model_order(&self, i: u32) -> u8 {
        self.battle_fx.models.get(i as usize).map_or(0, |m| m.order)
    }

    /// Number of 3D FX model draws this frame (`etmd` effect meshes + summon
    /// / move-FX scene-graph parts).
    pub fn play_battle_fx_model_count(&self) -> u32 {
        self.battle_fx.models.len() as u32
    }

    /// The `World::global_tmd_pool` index draw `i` resolves to - the page's
    /// mesh cache key (one upload per distinct model, reused across frames).
    pub fn play_battle_fx_model_tmd(&self, i: u32) -> u32 {
        self.battle_fx
            .models
            .get(i as usize)
            .map(|m| m.tmd_index as u32)
            .unwrap_or(0)
    }

    /// Every FX model draw's model matrix, flattened `16 x f32` per draw in
    /// draw order (column-major, WebGL `mat4` layout). The page multiplies its
    /// battle view-projection by this - the composition is engine-side so the
    /// browser cannot drift from the native `fx_cam * model`.
    pub fn play_battle_fx_model_matrices(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.battle_fx.models.len() * 16);
        for m in &self.battle_fx.models {
            out.extend_from_slice(&m.model);
        }
        out
    }

    /// Vertex stream of the FX model in `World::global_tmd_pool[tmd]`, in the
    /// page's scene-mesh shape. Fetched once per distinct model per battle.
    pub fn play_battle_fx_mesh_positions(&self, tmd: u32) -> Vec<f32> {
        self.fx_mesh(tmd)
            .map(|m| m.positions.iter().flatten().copied().collect())
            .unwrap_or_default()
    }

    pub fn play_battle_fx_mesh_uvs(&self, tmd: u32) -> Vec<u8> {
        self.fx_mesh(tmd)
            .map(|m| m.uvs.iter().flatten().copied().collect())
            .unwrap_or_default()
    }

    pub fn play_battle_fx_mesh_cba_tsb(&self, tmd: u32) -> Vec<u16> {
        self.fx_mesh(tmd)
            .map(|m| m.cba_tsb.iter().flatten().copied().collect())
            .unwrap_or_default()
    }

    pub fn play_battle_fx_mesh_indices(&self, tmd: u32) -> Vec<u32> {
        self.fx_mesh(tmd).map(|m| m.indices).unwrap_or_default()
    }

    /// Per-battle-actor target-select cursor state, flattened `6 x f32` per
    /// actor **in mesh order** (index-parallel with
    /// `play_battle_actor_transforms`): `[enable, far_r, far_g, far_b,
    /// max_ir0, model_scale]`.
    ///
    /// The ported `FUN_801DA6B4` (`target_cursor_highlight`) stamps three
    /// render words across the monster slots while the command picker points
    /// at an enemy row; this is the native redraw's *consumption* of them,
    /// resolved engine-side so both hosts saturate the same depth-cue ramp:
    /// the pointed-at monster draws on its stamped neutral word (no pulse:
    /// the tint SM has no arm for flag `5`), the rest sit dim (`far = black`,
    /// `max_ir0 = 0.55`). The `model_scale` channel is the body's render
    /// node scale `+0x72` (`BattleActor::render_scale`, `1.0` but on a cast
    /// module's creature), never the actor `+0xC` word: that is the render
    /// packet's `+0x78` tint-blend weight (`FUN_8004A908`), not a mesh
    /// scale - it weights the cue-group flash strength below instead.
    ///
    /// REF: FUN_801DA6B4
    pub fn play_battle_actor_cursor(&self) -> Vec<f32> {
        let (Some(br), Some(host)) = (self.battle_render.as_ref(), self.scene_host.host()) else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(br.actor_slots().len() * 6);
        for actor_idx in br.actor_slots() {
            let b = host.world.actors.get(actor_idx).map(|a| &a.battle);
            // Retail's tint pass (the native window's twin in `redraw.rs`
            // carries the instruction cites): the whole `FUN_8004A908`
            // word - the lanes as the GTE far colour, the blend or the
            // view-depth weight as the IR0, the depth-cue arm that darkens
            // (or, outdoors, brightens) a far body, the status colours - so
            // the mesh's modulation colour is pushed toward the far colour
            // and the texel still multiplies through. Resolved engine-side
            // by `World::battle_actor_draw_plan` so both hosts stage the
            // same word. `render_flag == 2` (the capture / defeat fade)
            // draws additive: its word's ABE + ABR ride the body's TSB
            // stream (`play_battle_body_blend`), so it takes its cue only
            // while that word raises ABE - un-cued it is never an opaque
            // black silhouette; its zero-lanes end is the draw gate in
            // `play_battle_actor_transforms`.
            //
            // Tint word first, else the cursor's dim: the one precedence
            // (`BattleActorDrawPlan::body_cue`) the native draw pass stages.
            let plan = self.battle_draw_plan(actor_idx);
            // The model-scale lane: the render node's `+0x72`
            // (`BattleActor::render_scale`), which `FUN_80048A08` scales the
            // body's matrix by - the native window's `actor_model` twin.
            let scale = b.map_or(1.0, |b| b.render_scale_q12());
            match b.and_then(|b| {
                legaia_engine_core::world::BattleActorDrawPlan::body_cue(
                    plan.as_ref(),
                    b.render_flag,
                    self.page_toggles.psx_render,
                )
            }) {
                Some((far, max_ir0)) => {
                    out.extend_from_slice(&[1.0, far[0], far[1], far[2], max_ir0, scale]);
                }
                None => out.extend_from_slice(&[0.0, 0.0, 0.0, 0.0, 0.0, scale]),
            }
        }
        out
    }

    /// Per-battle-actor NCLIP word **in mesh order** (index-parallel with
    /// `play_battle_actor_transforms`), in `TmdRenderer.setNclipCull`'s
    /// encoding: the page's placement `nclip`, which overrides the frame's
    /// both-sided battle word for that body. Retail draws a battle body
    /// single-sided unless its colour word carries the double-sided bit
    /// (`BattleActorDrawPlan::nclip_mode`); the native window stages the
    /// same word per draw (`Renderer::set_draw_nclip`). `0` for a slot with
    /// no draw plan.
    pub fn play_battle_actor_nclip(&self) -> Vec<u32> {
        let Some(br) = self.battle_render.as_ref() else {
            return Vec::new();
        };
        br.actor_slots()
            .into_iter()
            .map(|actor_idx| {
                self.battle_draw_plan(actor_idx)
                    .map_or(0, |p| p.nclip_mode())
            })
            .collect()
    }

    /// Per battle actor (mesh order, as `play_battle_actor_transforms`), the
    /// floor clip a body the defeat fade is sinking draws under, in the
    /// object-effect clip encoding `[m0, m1, m2, lo, hi, enable]` (keep
    /// `lo <= m . p <= hi` over the posed mesh-space position): its node's
    /// `+0x42` routes it through the clipping renderer under object-effect
    /// row 0, the stage floor as battle setup seeds it. All six zero for an
    /// unclipped body. The native window stages the same kernel,
    /// `legaia_engine_world_views::battle_draws::battle_actor_floor_clip`, on its draw.
    pub fn play_battle_actor_floor_clips(&self) -> Vec<f32> {
        let (Some(br), Some(host)) = (self.battle_render.as_ref(), self.scene_host.host()) else {
            return Vec::new();
        };
        br.actor_slots()
            .into_iter()
            .flat_map(|actor_idx| {
                legaia_engine_world_views::battle_draws::battle_actor_floor_clip(
                    &host.world,
                    actor_idx,
                )
                .map_or([0.0; 6], |c| c.shader_floats())
            })
            .collect()
    }

    /// [`Self::play_battle_actor_floor_clips`] in the space a placed body's
    /// corners stand in (`play_battle_actor_exact_positions`, the
    /// world-scaled render frame drawn under the identity model): the page
    /// stages this one on a body it placed. The native window stages the
    /// same kernel,
    /// `legaia_engine_world_views::battle_draws::battle_actor_placed_floor_clip`.
    pub fn play_battle_actor_placed_floor_clips(&self) -> Vec<f32> {
        let (Some(br), Some(host)) = (self.battle_render.as_ref(), self.scene_host.host()) else {
            return Vec::new();
        };
        br.actor_slots()
            .into_iter()
            .flat_map(|actor_idx| {
                legaia_engine_world_views::battle_draws::battle_actor_placed_floor_clip(
                    &host.world,
                    actor_idx,
                )
                .map_or([0.0; 6], |c| c.shader_floats())
            })
            .collect()
    }
}

impl LegaiaRuntime {
    /// Build the VRAM mesh for `World::global_tmd_pool[tmd]`, or `None` when
    /// the slot is empty / the battle render is down.
    fn fx_mesh(&self, tmd: u32) -> Option<legaia_tmd::mesh::VramMesh> {
        let host = self.scene_host.host()?;
        let gtmd = host.world.global_tmd(tmd as i16)?;
        Some(legaia_tmd::mesh::tmd_to_vram_mesh(&gtmd.tmd, &gtmd.raw))
    }
}

/// Every word of one stream the page uploads as a mesh; `None` when empty.
impl LegaiaRuntime {
    fn fx_part(&self, i: u32) -> Option<&FxPartStream> {
        self.battle_fx.parts.get(i as usize)
    }
}

fn fx_stream_key(f: &BattleFxFrame) -> Option<crate::play::exact_actors::ExactKey> {
    if f.positions.is_empty() {
        return None;
    }
    let mut key = crate::play::exact_actors::ExactKey::default();
    let ct: Vec<u32> = f.cba_tsb.iter().map(|&w| u32::from(w)).collect();
    key.words(&[f.positions.len() as u32])
        .floats(&f.positions)
        .bytes(&f.uvs)
        .words(&[ct.len() as u32])
        .words(&ct)
        .words(&[f.indices.len() as u32])
        .words(&f.indices)
        .bytes(&f.flat)
        .words(&[f.normals.len() as u32])
        .floats(&f.normals);
    Some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Neighbours under one link rule share a baked run; a library mesh or a
    /// draw of the other rule between them starts the next, so the page
    /// draws every stream in the walk's order.
    #[test]
    fn a_battle_walk_keeps_its_order_over_the_streams() {
        use FxWalkStep::{Model, Run};
        let model = || FxModelDraw {
            tmd_index: 0,
            source: FxModelSource::GlobalPool,
            model: IDENTITY_MODEL,
            order: 0,
        };
        let mut f = BattleFxFrame::default();
        for (order, tag) in [(0, 1), (0, 2), (1, 3)] {
            f.run_target(order, None).indices.push(tag);
        }
        f.push_model(model(), true);
        for (order, tag) in [(1, 4), (0, 5)] {
            f.run_target(order, None).indices.push(tag);
        }
        assert_eq!(f.walk, [Run(0), Run(1), Model(0), Run(2), Run(3)]);
        let runs: Vec<_> = f
            .parts
            .iter()
            .map(|p| (p.order, p.stream.indices.clone()))
            .collect();
        assert_eq!(
            runs,
            [(0, vec![1, 2]), (1, vec![3]), (1, vec![4]), (0, vec![5])]
        );
        f.push_model(model(), false);
        assert_eq!(f.walk.len(), 5, "a field frame keeps no walk");
    }

    /// The hand-written 4x4 inverse is the one piece of linear algebra this
    /// module does not inherit from the engine, and the billboard basis is
    /// wrong in a way no screenshot names if it drifts. Pin it against the
    /// real battle projection: `battle_vp * scale(4)` inverted and
    /// re-multiplied must land on the identity.
    #[test]
    fn fx_camera_inverse_round_trips() {
        let pose = legaia_engine_battle_vm::battle_cam_script::BOOT_POSE;
        let vp = legaia_engine_camera::projection::battle_vp(&pose, BATTLE_WORLD_SCALE, 4.0 / 3.0);
        let scale: [f32; 16] = [
            4.0, 0.0, 0.0, 0.0, //
            0.0, 4.0, 0.0, 0.0, //
            0.0, 0.0, 4.0, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ];
        let cam = mat4_mul(&vp, &scale);
        let inv = mat4_inverse(&cam).expect("invertible");
        let id = mat4_mul(&cam, &inv);
        for (i, v) in id.iter().enumerate() {
            let want = if i % 5 == 0 { 1.0 } else { 0.0 };
            assert!(
                (v - want).abs() < 1e-3,
                "identity element {i}: {v} != {want}"
            );
        }
    }

    /// A camera-facing quad has to be *flat* and *square to the basis*: the
    /// two diagonals must cross at the sprite centre and the edges must be
    /// parallel. Cheap invariant, catches a corner-order transposition.
    #[test]
    fn billboard_corners_are_a_centred_parallelogram() {
        let sprite = legaia_engine_core::world::EffectSprite {
            slot: None,
            world_pos: [10.0, -20.0, 30.0],
            size: [8.0, 4.0],
            uv: [0, 0],
            uv_size: [16, 16],
            page: 0,
            clut: 0,
            brightness: 0x80,
            flip_h: false,
            flip_v: false,
            age01: 0.0,
        };
        let right = [1.0, 0.0, 0.0];
        let up = [0.0, 1.0, 0.0];
        // The shared billboard (`effect_draws::FxBillboard`), sized by the
        // same view-scale kernel the list builder uses.
        let b = legaia_engine_world_views::effect_draws::FxBillboard {
            sprite,
            half: legaia_render_kernels::effect_billboard::world_half_extents(
                sprite.size,
                BATTLE_WORLD_SCALE,
            ),
            uv: legaia_engine_world_views::effect_draws::sprite_corner_uvs(&sprite),
            cba_tsb: [sprite.clut, sprite.packet_tsb()],
            placed: None,
            eye: None,
        };
        let [tl, tr, bl, br] = b.corners(right, up);
        for k in 0..3 {
            assert!(((tl[k] + br[k]) * 0.5 - sprite.world_pos[k]).abs() < 1e-4);
            assert!(((tr[k] + bl[k]) * 0.5 - sprite.world_pos[k]).abs() < 1e-4);
            assert!(((tr[k] - tl[k]) - (br[k] - bl[k])).abs() < 1e-4);
        }
        // The quad's WORLD extent is the pass-2 size divided by the camera's
        // own scale, because retail forms the corners in view space after the
        // camera transform (`FUN_800195A8`) - drawing them under a `4x` MVP
        // would otherwise apply that scale twice. This assertion used to read
        // `== size[0]`, which is what the oversize looked like from inside the
        // browser host.
        let (hw, hh) = legaia_render_kernels::effect_billboard::world_half_extents(
            sprite.size,
            BATTLE_WORLD_SCALE,
        );
        assert!((tr[0] - tl[0] - 2.0 * hw).abs() < 1e-4, "width = 2 * hw");
        assert!((tl[1] - bl[1] - 2.0 * hh).abs() < 1e-4, "height = 2 * hh");
        // Non-vacuity: the kernel really does shrink, so a host that skipped
        // it would fail the two assertions above rather than pass them.
        assert!(
            2.0 * hw < sprite.size[0],
            "the shared kernel must divide by the camera scale"
        );
    }

    /// Retail draws no rectangle around an effect sprite, and the native
    /// window's twin outline is off unless `LEGAIA_DIAG_FX=1`. This host had
    /// no gate at all, so every fight on the play page carried an opaque
    /// red-ish box around every billboard. The default is the whole fix.
    #[test]
    fn the_debug_outline_is_off_by_default() {
        assert!(!FX_OUTLINE.load(std::sync::atomic::Ordering::Relaxed));
    }

    /// The tint law, pinned so the "what colour was the box" question has an
    /// answer in the tree rather than in a screenshot. R dominates G and B at
    /// every fade, and the end of a sprite's animation is a dark red - which
    /// is what the box read as. Alpha is the page shader's untextured flag,
    /// not an opacity, so it stays `0` throughout.
    #[test]
    fn outline_tint_is_red_dominant_across_the_animation() {
        // age01 = 1 (animation done): the darkest, reddest end.
        assert_eq!(outline_color(1.0), [80, 0, 0, 0]);
        // age01 = 0 (just spawned): the pale end.
        assert_eq!(outline_color(0.0), [255, 200, 255, 0]);
        for step in 0..=10 {
            let c = outline_color(step as f32 / 10.0);
            assert!(c[0] >= c[1], "R >= G at age {step}");
            assert_eq!(c[3], 0, "alpha is the untextured flag at age {step}");
        }
    }

    /// The strip width has a world-unit floor, so a tiny sprite's outline does
    /// not collapse to nothing - which is why the box was visible even around
    /// the small dust puffs the Rim Elm spar fires.
    #[test]
    fn outline_thickness_has_a_floor() {
        assert_eq!(outline_thickness([4.0, 4.0]), OUTLINE_MIN);
        assert_eq!(outline_thickness([100.0, 200.0]), 200.0 * OUTLINE_FRAC);
    }
}

#[cfg(test)]
mod close_eye_tests {
    use super::*;

    /// A ring that rides a turned camera at eye depth 64 keeps that depth to
    /// the near test's slack, and lands where the page's own camera puts it,
    /// under the eye-space clip and under the page's camera and model alike.
    #[test]
    fn a_ring_at_the_near_limit_keeps_its_depth() {
        use glam::{Mat4, Vec3, Vec4, vec3, vec4};
        // `x`, `y` and a reversed depth row over `w = z`.
        let proj = Mat4::from_cols(
            vec4(1.6, 0.0, 0.0, 0.0),
            vec4(0.0, 2.1, 0.0, 0.0),
            vec4(0.0, 0.0, 0.0, 1.0),
            vec4(0.0, 0.0, 4.0, 0.0),
        );
        let view = Mat4::from_euler(glam::EulerRot::YXZ, 1.1, 0.23, 0.0)
            * Mat4::from_translation(vec3(6410.7, 377.3, -5120.9));
        let (outer, vp) = (mat4_scale(4.0), proj * view);
        let out = Mat4::from_cols_array(&outer);
        let cam = (vp * out).to_cols_array();
        // A node at unscaled eye offsets, as the engine hands its matrix over.
        let node = |z| (vp * out).inverse() * proj * Mat4::from_translation(vec3(0.0, 0.0, z));
        let eye = FxEye::close(&cam, &outer).unwrap();
        let model = eye
            .bakes_close(&(out * node(64.0)).to_cols_array())
            .unwrap();
        for p in [[1.0, -6.0, 0.0], [-7.0, 3.0, 0.0], [0.0, 90.0, 0.0]] {
            let e = Mat4::from_cols_array(&model).transform_point3(p.into());
            assert!((e.z - 64.0).abs() < 1.0 / 64.0, "depth {}", e.z);
            let want: Vec4 = proj * (Vec3::from(p) + vec3(0.0, 0.0, 64.0)).extend(1.0);
            let own = Mat4::from_cols_array(&eye.clip) * e.extend(1.0);
            let page = vp * Mat4::from_cols_array(&eye.model) * e.extend(1.0);
            assert_eq!(own.w, e.z);
            for at in [own, page] {
                assert!((at - want).abs().max_element() < 0.05, "{at} {want}");
            }
        }
        assert!(
            eye.bakes_close(&(out * node(3000.0)).to_cols_array())
                .is_none()
        );
    }
}
