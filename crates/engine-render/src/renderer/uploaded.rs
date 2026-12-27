//! GPU-resident data types: the uniform blocks, all `Uploaded*` GPU
//! resources, and the [`RenderTarget`] / [`Scene`] draw descriptors.

use super::*;

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Uniforms {
    /// (scale_x, scale_y, _pad, _pad) - multiplied with the unit quad to
    /// produce final NDC coordinates. Set by the host based on window vs
    /// texture aspect ratio.
    pub(super) scale: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct MeshUniforms {
    pub(super) mvp: [[f32; 4]; 4],
    /// GTE **depth cue** (`DPCS`, `cop2 0x780010`) - the only colour op the
    /// retail TMD renderers run.
    ///
    /// `[0..3]` = the far colour (GTE `RFC`/`GFC`/`BFC`, control registers
    /// cr21-23), normalized to `0..1`. `[3]` = `IR0`, the blend factor, also
    /// `0..1` (the hardware's `0..0x1000`). The shaded colour is
    /// `c + (fc - c) * ir0`, so `ir0 = 0` is the identity - which is what the
    /// field passes for an unfogged scene, and what a town0c retail capture
    /// shows (the baked colours come back out of the GTE's RGB FIFO
    /// unmodified).
    pub(super) depth_cue: [f32; 4],
    /// PSX-faithful rendering knobs:
    /// - `[0]` viewport width in pixels (used for the sub-pixel snap)
    /// - `[1]` viewport height in pixels
    /// - `[2]` `1.0` to snap clip-space x/y to integer pixels (PSX-style
    ///   "vertex jitter"); `0.0` for smooth modern subpixel positions
    /// - `[3]` `1.0` to ordered-dither the shaded colour to 15-bit BGR555
    ///   (PSX framebuffer depth); `0.0` for full-precision colour
    pub(super) psx_params: [f32; 4],
    /// GP0(0xE2) "Texture Window setting" - per-frame scene state.
    /// `[0..4]` = `(mask_x, mask_y, offset_x, offset_y)` each in 8-pixel
    /// steps (0..=31). The fragment shader applies, per texel:
    ///   `tex_x = (tex_x AND NOT (mask_x*8)) OR ((offset_x AND mask_x)*8)`
    ///   (and the same for Y), which clamps texture sampling to a smaller
    ///   window inside the texture page. No-op when all zero.
    ///
    /// Set with [`Renderer::set_texture_window`]. Defaults to all-zero so
    /// existing callers aren't affected.
    ///
    /// Packed: `[0]` carries the four window fields one byte each
    /// ([`pack_tex_window`]); `[1..4]` carry the draw's object-effect clip
    /// ([`DrawClip`], [`pack_draw_clip`]) as three `pack2x16float` pairs -
    /// `(m0, m1)`, `(m2, enable)`, `(lo, hi)` - all zero (no clip) unless the
    /// host staged one for the draw with [`Renderer::set_draw_clips`].
    pub(super) tex_window: [u32; 4],
    /// Full-scene colour grade - `(gold_r, gold_g, gold_b, strength)`. The
    /// textured / VRAM / colour fragment shaders cross-fade the shaded pixel
    /// toward the multiply `rgb * gold` by `strength` (`0.0` = no grade,
    /// the default; `1.0` = full tint). Drives the opening prologue's
    /// gold/amber sepia grade (`opdeene` cutscene) without touching the text /
    /// UI overlays (they use separate shaders). Set with
    /// [`Renderer::set_color_grade`]. Defaults to `(1, 1, 1, 0)` = identity.
    pub(super) grade: [f32; 4],
    /// Render flags. `[0]` = backface cull: `0.0` = draw both sides (the
    /// default - the engine's pipelines don't rasterizer-cull because winding
    /// parity differs per render frame), `1.0` = discard back-facing
    /// fragments, `2.0` = discard front-facing fragments. Implements retail's
    /// GTE **NCLIP** screen-winding rejection as a fragment `discard` on the
    /// VRAM / colour mesh shaders, so a camera placed inside a closed shell
    /// (the opdeene crater's cave-wall backdrop) sees through the near wall
    /// exactly as retail does. Set with [`Renderer::set_backface_cull`].
    /// `[1]` = semi-transparency (ABE) blend enable. `[2]` = per-draw
    /// occlusion-fade permission: `1.0` on environment draws below the
    /// [`Renderer::set_occlusion_env_draws`] watermark, `0.0` on actor
    /// draws (the player / NPCs), which the see-through fade must never
    /// dissolve; the SSAO pre-pass reads the same `0.0` as "an actor, no
    /// AO on its pixels". `[3]` = the overworld's per-vertex screen-Y curvature: the
    /// frame's `clip.w`-to-`SZ` factor, `0.0` (the default) the identity.
    /// Set with [`Renderer::set_overworld_curvature`].
    pub(super) flags: [f32; 4],
    /// Enhanced-lighting enhancement (NON-RETAIL - the field path has no
    /// light source; see the `dyn_light` WGSL helper). `[0..3]` = unit key
    /// light direction of the staged mood, `[3]` = master enable: `0.0`
    /// (the default) is the identity, keeping the faithful path
    /// pixel-identical. Set with [`Renderer::set_dynamic_lighting`].
    pub(super) light_dir: [f32; 4],
    /// The mood's key light: `[0..3]` = key colour x strength, `[3]` = the
    /// screen-pool weight. Only read when `light_dir[3]` is set. (The
    /// ambient floor rides the per-frame scene-lights block, which keeps
    /// this struct at one 256-byte slot.)
    pub(super) light_color: [f32; 4],
    /// View-depth IR0 ramp for the per-render-node depth cue -
    /// `(near_z, inv_range, max_ir0, enable)`, consumed by the `cue_ramp_ir0`
    /// WGSL helper. Retail stages the DPCS far colour + `IR0` per render node
    /// (`+0x74` / `+0x78`); the engine reproduces the depth dependence with a
    /// linear view-depth ramp on the fragment's projected depth. `enable = 0`
    /// (the default) falls back to the constant [`Self::depth_cue`]`[3]`.
    /// Set with [`Renderer::set_depth_cue_ramp`]. Drives the opening
    /// prologue's far-field gold crush.
    pub(super) cue_ramp: [f32; 4],
    /// Prologue **palette-collapse grade** - `(tint_r, tint_g, tint_b,
    /// enable)`. When enabled (`[3] > 0.5`) the textured / colour mesh
    /// shaders reproduce the retail gold prologue at its true altitude: the
    /// capture-pinned CLUT law `(L, L-1, L>>1), L = max(r,g,b)` applied per
    /// decoded texel, the gold collapse of non-neutral packet colours, the
    /// global screen tint in `[0..3]`, and an inert view-depth cue ramp.
    /// `apply_grade`'s pixel multiply is bypassed. All-zero (the default)
    /// keeps every path bit-identical. Set with
    /// [`Renderer::set_palette_grade`].
    pub(super) palette: [f32; 4],
    /// The draw's model (mesh -> world) matrix as its three affine ROWS
    /// (`world = [dot(r0, p4), dot(r1, p4), dot(r2, p4)]`), recovered per
    /// draw as `view_proj^-1 * mvp` when a scene camera is registered via
    /// [`Renderer::set_scene_lights`] (identity otherwise). Row form keeps
    /// the struct at exactly 256 bytes - one dynamic-offset uniform slot.
    /// Read only by the per-scene point-light layer, which shades and
    /// shadow-tests in world space.
    pub(super) model_rows: [[f32; 4]; 3],
}

/// One dynamic-offset uniform slot: `MeshUniforms` must stay exactly 256
/// bytes (the universal `min_uniform_buffer_offset_alignment`) - the scene
/// staging packs one struct per aligned slot, so growing past this would
/// silently overlap slots on 256-alignment adapters.
const _: () = assert!(std::mem::size_of::<MeshUniforms>() == 256);

/// The texture-window register `(mask_x, mask_y, off_x, off_y)` packed one
/// byte per field into the uniform's first lane.
pub(super) fn pack_tex_window(w: [u32; 4]) -> u32 {
    (w[0] & 0xFF) | ((w[1] & 0xFF) << 8) | ((w[2] & 0xFF) << 16) | ((w[3] & 0xFF) << 24)
}

/// The draws' texture-window lane: [`pack_tex_window`] with the texture
/// filter's shader code in bits 5..6 (`tex_filter_mode`), clear of the
/// window's 5-bit mask. Nearest - and any filter under PSX mode - adds
/// nothing, so the lane is the unfiltered renderer's word bit for bit.
pub(super) fn tex_window_word_for(
    w: [u32; 4],
    filter: legaia_engine_camera::texture_filter::TextureFilter,
    psx_mode: bool,
) -> u32 {
    let code = if psx_mode { 0 } else { filter.shader_code() };
    pack_tex_window(w) | (code << 5)
}

/// IEEE half of `v` (round to nearest), for the shader's `unpack2x16float`.
fn f16_bits(v: f32) -> u32 {
    let b = v.to_bits();
    let sign = (b >> 16) & 0x8000;
    let exp = ((b >> 23) & 0xFF) as i32 - 127 + 15;
    let man = b & 0x7F_FFFF;
    if v.is_nan() {
        return 0x7E00;
    }
    if exp >= 0x1F {
        return sign | 0x7C00;
    }
    if exp <= 0 {
        if exp < -10 {
            return sign;
        }
        let m = (man | 0x80_0000) >> (1 - exp + 13);
        return sign | m;
    }
    let mut h = sign | ((exp as u32) << 10) | (man >> 13);
    if man & 0x1000 != 0 {
        h += 1;
    }
    h
}

/// A [`DrawClip`] in the uniform's three clip lanes (all zero = no clip).
pub(crate) fn pack_draw_clip(clip: Option<DrawClip>) -> [u32; 3] {
    match clip {
        None => [0; 3],
        Some(c) => [
            f16_bits(c.m[0]) | (f16_bits(c.m[1]) << 16),
            f16_bits(c.m[2]) | (f16_bits(1.0) << 16),
            f16_bits(c.lo) | (f16_bits(c.hi) << 16),
        ],
    }
}

/// One draw's **object-effect clip**, in its mesh space: the fragment is
/// kept while `lo <= m . p <= hi` for mesh-space point `p`. Retail clips
/// the primitives of an actor whose `+0x42` is raised against the bound of
/// its object-effect row (`FUN_8001C204` / `FUN_80027F00`); the engine-core
/// kernel `legaia_engine_effects::object_effect` hands the host this slab per
/// draw, and the textured / colour mesh shaders discard outside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawClip {
    pub m: [f32; 3],
    pub lo: f32,
    pub hi: f32,
}

/// The per-draw clips of one scene render: `(textured, colour)`, parallel to
/// `Scene::draws` / `Scene::color_draws`.
pub type DrawClipLists = (Vec<Option<DrawClip>>, Vec<Option<DrawClip>>);

/// The three affine rows of `m` for [`MeshUniforms::model_rows`].
pub(super) fn model_rows(m: &Mat4) -> [[f32; 4]; 3] {
    [
        m.row(0).to_array(),
        m.row(1).to_array(),
        m.row(2).to_array(),
    ]
}

/// Identity [`MeshUniforms::model_rows`].
pub(super) const MODEL_ROWS_IDENTITY: [[f32; 4]; 3] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
];

/// One point light of the [`SceneLightsUniform`] block - matches the WGSL
/// `ScenePointLightU` layout.
#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct ScenePointLightUniform {
    /// xyz = world position, w = influence radius.
    pub(super) pos_radius: [f32; 4],
    /// rgb = gain colour, w = shadows on (1) / off (0, the `Y` toggle).
    pub(super) color: [f32; 4],
    /// The light's shadow view-projection ([`crate::scene_lights::light_view_proj`]).
    pub(super) viewproj: [[f32; 4]; 4],
}

/// The per-frame scene point-light uniform block (WGSL `SceneLightsU`).
/// Also carries the camera-occlusion fade focus: it is the one per-frame,
/// non-dynamic-offset uniform both scene fragment shaders already read
/// (group 2), and it is staged every scene frame whether or not the
/// point-light layer is live.
#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct SceneLightsUniform {
    /// x = active light count, y = shadow-map texel size, z = compare
    /// bias, w = the enhanced-lighting mood's window glow
    /// (`scene_lighting::LightingMood::window_word`).
    pub(super) params: [f32; 4],
    /// Camera-occlusion fade (see [`crate::occlusion_fade`]): `[0..2]` =
    /// the player's projected framebuffer pixel, `[2]` = the player's
    /// view-space depth, `[3]` = enable. All-zero (the `Zeroable` default)
    /// is the identity - the shaders' `occl_keep` returns 1.0.
    pub(super) occl_focus: [f32; 4],
    /// `(radius_px, min_keep, depth_margin, feather_px)` - the
    /// [`crate::occlusion_fade`] constants with radius/feather scaled to
    /// the viewport height. Only read while `occl_focus[3]` is set.
    pub(super) occl_params: [f32; 4],
    /// Feet-line rule: `[0..2]` = the player's projected feet pixel,
    /// `[2..4]` = [`crate::occlusion_fade::lift_axis`]. Zero = rule off.
    pub(super) occl_lift: [f32; 4],
    /// The enhanced-lighting mood's `(ambient_r, ambient_g, ambient_b,
    /// emissive_gain)` - the third word of
    /// [`legaia_render_kernels::scene_lighting::LightingMood::uniforms`].
    pub(super) ambient: [f32; 4],
    /// Retail's per-primitive near reject, read by the mesh vertex stages:
    /// [`legaia_render_kernels::prim_near_reject::shader_params`]. All-zero (the
    /// `Zeroable` default) never rejects.
    pub(super) prim_near: [f32; 4],
    /// The GTE's register limits the mesh vertex stages apply under PSX
    /// mode: [`legaia_render_kernels::prim_near_reject::gte_saturation_params`].
    /// All-zero (the `Zeroable` default) leaves every corner unclamped.
    pub(super) gte_sat: [f32; 4],
    /// The frame's focus and eye words ([`crate::Renderer::set_gte_camera`]):
    /// `gte_focus[3]` is `1` while the staged clip matrices hold whole GTE
    /// registers. All-zero (the `Zeroable` default) keeps the host's floats.
    pub(super) gte_focus: [f32; 4],
    pub(super) gte_eye: [f32; 4],
    /// The field ground's depth rule and the frame's dither cut
    /// (`[drop, cut depth, 0, 0]`, see
    /// [`crate::Renderer::set_field_ground_drop`] and
    /// [`crate::Renderer::set_dither_cut`]). All-zero (the `Zeroable`
    /// default) keeps retail's buckets and dither.
    pub(super) ground_drop: [f32; 4],
    /// The temporal frame's jitter in internal pixels (`[x, y, 0, 0]`,
    /// `+y` down), which the textured scene entries take their texel at the
    /// unjittered pixel by (`taa_dejittered`). All-zero (the `Zeroable`
    /// default, every frame the temporal pass does not run) samples where
    /// the fragment sits.
    pub(super) taa_jitter: [f32; 4],
    pub(super) lights:
        [ScenePointLightUniform; legaia_render_kernels::scene_lighting::MAX_SCENE_LIGHTS],
}

/// Per-(light, draw) shadow-pass uniform: the light-space MVP.
#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct ShadowUniforms {
    pub(super) mvp: [[f32; 4]; 4],
}

pub struct UploadedTexture {
    pub(super) bind_group: wgpu::BindGroup,
    pub(super) width: u32,
    pub(super) height: u32,
}

impl UploadedTexture {
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
}

/// A 3D mesh uploaded to the GPU. Built from
/// `(positions: Vec<[f32;3]>, indices: Vec<u32>)` where indices form
/// independent triangles (3 indices = 1 tri). Per-vertex normals are
/// computed at upload time by averaging adjacent face normals - adequate
/// for the TMD viewer where the source format only stores per-object
/// normals (not per-vertex).
pub struct UploadedMesh {
    pub(super) vertex_buf: wgpu::Buffer,
    pub(super) index_buf: wgpu::Buffer,
    pub(super) index_count: u32,
}

impl UploadedMesh {
    pub fn index_count(&self) -> u32 {
        self.index_count
    }

    pub fn triangle_count(&self) -> u32 {
        self.index_count / 3
    }
}

/// GPU-resident textured mesh: position+UV per vertex (interleaved), index
/// buffer, plus a bind-group holding the texture+sampler used to paint it.
/// Uploaded by [`Renderer::upload_textured_mesh`].
pub struct UploadedTexturedMesh {
    pub(super) vertex_buf: wgpu::Buffer,
    pub(super) index_buf: wgpu::Buffer,
    pub(super) index_count: u32,
}

impl UploadedTexturedMesh {
    pub fn index_count(&self) -> u32 {
        self.index_count
    }

    pub fn triangle_count(&self) -> u32 {
        self.index_count / 3
    }
}

/// GPU-resident PSX VRAM (1024×512 R16Uint texture). Built by
/// [`Renderer::upload_vram`] from a CPU-side [`Vram`]. Bound at @group(2)
/// of the VRAM-mesh pipeline so the fragment shader can do faithful PSX
/// texture-page + CLUT lookups (4bpp / 8bpp / 15bpp) using each prim's
/// per-vertex CBA + TSB.
pub struct UploadedVram {
    pub(super) bind_group: wgpu::BindGroup,
    /// Monotonic per-[`Renderer`] upload stamp. Lets a host that expects a
    /// specific VRAM upload to stay GPU-resident (e.g. the battle texture
    /// across battle frames) detect that another path re-uploaded over it.
    pub(super) generation: u64,
}

impl UploadedVram {
    /// The renderer-wide upload stamp this texture was created under.
    /// Strictly increasing across [`Renderer::upload_vram`] calls.
    pub fn generation(&self) -> u64 {
        self.generation
    }
}

/// One half of a body the port draws as two meshes (textured, untextured),
/// placed in one walk of its model: retail's prim dispatcher links each packet
/// as the walk meets it, the two kinds interleaved, where two meshes would
/// otherwise link as two blocks. [`Self::place`] is the walk place of the
/// mesh's `i`-th primitive and [`Self::span`] the places the mesh adds to the
/// frame's link count: `0` on the half that links first and the walk's total
/// on the other, so both halves count from one base. The two halves must take
/// neighbouring link ranks ([`Renderer::set_draw_link_rank`]), the first
/// ahead. [`LinkWalk::halves`] builds the pair from
/// `legaia_tmd::mesh::hybrid_link_walk`.
///
/// One pointer wide (`Option<LinkWalk>` too): every uploaded mesh carries
/// one, and the hosts hold per-actor vectors of uploaded meshes each frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkWalk(Arc<LinkWalkPlaces>);

#[derive(Debug, PartialEq, Eq)]
struct LinkWalkPlaces {
    places: Box<[u32]>,
    span: u32,
}

impl LinkWalk {
    /// The walk of a mesh rebuilt from this one's: its `i`-th primitive takes
    /// the place of the source primitive `from` names (a slab clip's fan
    /// links every piece where the whole primitive would have linked).
    pub fn rebuilt(&self, from: impl Iterator<Item = usize>) -> Self {
        let places = &self.0.places;
        let last = places.last().copied().unwrap_or(0);
        Self::placed(
            from.map(|i| places.get(i).copied().unwrap_or(last))
                .collect(),
            self.0.span,
        )
    }

    /// The `(textured, untextured)` walks of a body whose halves both draw,
    /// the textured one linking first; `None` when either half is empty
    /// (one mesh is its own walk).
    pub fn halves(textured: &[u32], untextured: &[u32], total: u32) -> Option<(Self, Self)> {
        if textured.is_empty() || untextured.is_empty() {
            return None;
        }
        let half = |places: &[u32], span| Self::placed(places.to_vec(), span);
        Some((half(textured, 0), half(untextured, total)))
    }

    /// [`Self::halves`] of one mesh over `vertex_count` vertices whose
    /// triangles `whole`, in link order, are split into `textured` and
    /// `untextured`, each half keeping that order.
    pub fn split(
        vertex_count: usize,
        whole: &[u32],
        textured: &[u32],
        untextured: &[u32],
    ) -> Option<(Self, Self)> {
        use legaia_render_kernels::prim_near_reject::{prim_corner_plan, prim_link_ordinals};
        let ordinals = |idx: &[u32]| prim_link_ordinals(&prim_corner_plan(vertex_count, idx), idx);
        let (place, total) = ordinals(whole);
        let half = |idx: &[u32]| {
            let (own, count) = ordinals(idx);
            let mut places = vec![0u32; count as usize];
            for &v in idx {
                if let Some(p) = places.get_mut(own[v as usize] as usize) {
                    *p = place[v as usize];
                }
            }
            places
        };
        Self::halves(&half(textured), &half(untextured), total)
    }

    /// One mesh of a model drawn as several, its `i`-th primitive at walk
    /// place `places[i]`. `span` is `0` on every mesh of the model but the
    /// one that links last, which takes the walk's total.
    pub fn placed(places: Vec<u32>, span: u32) -> Self {
        Self(Arc::new(LinkWalkPlaces {
            places: places.into_boxed_slice(),
            span,
        }))
    }

    /// Local primitive `ordinal`'s walk place.
    pub fn place(&self, ordinal: u32) -> u32 {
        self.0
            .places
            .get(ordinal as usize)
            .copied()
            .unwrap_or(ordinal)
    }

    /// The places the mesh adds to the frame's link count.
    pub fn span(&self) -> u32 {
        self.0.span
    }
}

/// VRAM-mesh: position + per-vertex UV (u8) + per-vertex CBA + TSB (u16).
/// Combined with an [`UploadedVram`] this lets the fragment shader do a
/// proper PSX texture lookup that selects the right texture page + CLUT
/// per primitive, regardless of which TIM the texels came from.
pub struct UploadedVramMesh {
    pub(super) vertex_buf: super::buffer_pool::PooledBuffer,
    pub(super) index_buf: super::buffer_pool::PooledBuffer,
    pub(super) index_count: u32,
    /// The vertices' `(min, max)` in model space, which the shadow pass tests
    /// against each light's frustum.
    pub(super) bounds: ([f32; 3], [f32; 3]),
    /// `[(first_index, index_count); 4]` ranges of the per-ABR-mode
    /// semi-transparent "tail" appended past `index_count` in `index_buf`
    /// (see [`psx_blend::append_semi_tail`]). Describes the tail layout;
    /// all-zero counts when the mesh has no semi prims.
    pub(super) semi_ranges: [(u32, u32); 4],
    /// Per-prim blend-pass metadata, one entry per semi-transparent
    /// triangle in original mesh order (see [`psx_blend::SemiPrim`]). The
    /// PSX-faithful blend pass re-orders these per frame by projected
    /// depth, mirroring the retail ordering table.
    pub(super) semi_prims: Vec<psx_blend::SemiPrim>,
    /// The places in the frame's link order the mesh takes: its primitives
    /// as uploaded ([`legaia_render_kernels::prim_near_reject::prim_link_ordinals`]),
    /// or a [`LinkWalk`]'s span.
    pub(super) prim_count: u32,
    /// The mesh's half of its body's walk ([`LinkWalk`]), which every
    /// re-placement of its vertices keeps.
    pub(super) link_walk: Option<LinkWalk>,
    /// The upload's CPU streams, kept while [`Renderer::set_keep_cpu_meshes`]
    /// is up (the frame-cost model prices the drawn triangles off them).
    ///
    /// [`Renderer::set_keep_cpu_meshes`]: super::Renderer::set_keep_cpu_meshes
    pub(super) cpu: Option<std::sync::Arc<MeshCpuCopy>>,
}

/// The CPU streams of one uploaded mesh, what the frame-cost model reads
/// (`legaia_engine_system::gpu_draw_cost`). A textured mesh carries its
/// per-vertex `[cba, tsb]` words in `words` and its UVs in `uvs`; an untextured one its blend
/// words (`[0, blend]`, ABE in bit 15 of the second).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MeshCpuCopy {
    pub positions: Vec<[f32; 3]>,
    pub words: Vec<[u16; 2]>,
    pub colors: Vec<[u8; 3]>,
    pub indices: Vec<u32>,
    pub textured: bool,
    /// A textured mesh's corner UVs (the mednafen price walks the texture
    /// cache with them); empty on an untextured one.
    pub uvs: Vec<[u8; 2]>,
}

impl UploadedVramMesh {
    /// The mesh's half of its body's walk, for a copy of the same
    /// `index_count` corners under other colours or places to link at; `None`
    /// for a copy that is not the same primitives.
    pub fn link_walk_of(&self, index_count: usize) -> Option<LinkWalk> {
        (self.index_count as usize == index_count)
            .then(|| self.link_walk.clone())
            .flatten()
    }

    /// The upload's CPU streams, when the renderer kept them.
    pub fn cpu_copy(&self) -> Option<&MeshCpuCopy> {
        self.cpu.as_deref()
    }

    pub fn index_count(&self) -> u32 {
        self.index_count
    }

    pub fn triangle_count(&self) -> u32 {
        self.index_count / 3
    }

    /// Per-ABR-mode index ranges of the semi-transparent tail (see
    /// [`psx_blend::append_semi_tail`]).
    pub fn semi_ranges(&self) -> [(u32, u32); 4] {
        self.semi_ranges
    }

    /// Per-prim blend-pass metadata in original mesh order (see
    /// [`psx_blend::SemiPrim`]).
    pub fn semi_prims(&self) -> &[psx_blend::SemiPrim] {
        &self.semi_prims
    }

    /// True when any prim in this mesh carries the semi-transparency enable.
    pub fn has_semi_prims(&self) -> bool {
        !self.semi_prims.is_empty()
    }
}

/// GPU-resident **untextured** triangle mesh: per-vertex position + RGB colour,
/// flat face-shaded with no VRAM lookup. Built by [`Renderer::upload_color_mesh`]
/// from a [`legaia_tmd::mesh::ColorMesh`] for the `F*`/`G*` props whose prims
/// carry per-vertex colours instead of UVs (which the textured VRAM-mesh path
/// drops).
pub struct UploadedColorMesh {
    pub(super) vertex_buf: super::buffer_pool::PooledBuffer,
    pub(super) index_buf: super::buffer_pool::PooledBuffer,
    pub(super) index_count: u32,
    /// The vertices' `(min, max)` in model space, which the shadow pass tests
    /// against each light's frustum.
    pub(super) bounds: ([f32; 3], [f32; 3]),
    /// `[(first_index, index_count); 4]` ranges of the per-ABR-mode
    /// semi-transparent "tail" appended past `index_count` in `index_buf`
    /// (see [`psx_blend::append_semi_tail_words`]). Describes the tail
    /// layout; all-zero counts when the mesh has no semi prims (always the
    /// case via [`Renderer::upload_color_mesh`] - blend words come in
    /// through [`Renderer::upload_color_mesh_blended`]).
    pub(super) semi_ranges: [(u32, u32); 4],
    /// Per-prim blend-pass metadata, one entry per semi-transparent
    /// triangle in original mesh order (see [`psx_blend::SemiPrim`]). The
    /// PSX-faithful blend pass re-orders these per frame by projected
    /// depth, mirroring the retail ordering table.
    pub(super) semi_prims: Vec<psx_blend::SemiPrim>,
    /// The places in the frame's link order the mesh takes: its primitives
    /// as uploaded ([`legaia_render_kernels::prim_near_reject::prim_link_ordinals`]),
    /// or a [`LinkWalk`]'s span.
    pub(super) prim_count: u32,
    /// The mesh's half of its body's walk ([`LinkWalk`]), which every
    /// re-placement of its vertices keeps.
    pub(super) link_walk: Option<LinkWalk>,
    /// As [`UploadedVramMesh::cpu_copy`].
    pub(super) cpu: Option<std::sync::Arc<MeshCpuCopy>>,
}

impl UploadedColorMesh {
    /// [`UploadedVramMesh::link_walk_of`] of the untextured half.
    pub fn link_walk_of(&self, index_count: usize) -> Option<LinkWalk> {
        (self.index_count as usize == index_count)
            .then(|| self.link_walk.clone())
            .flatten()
    }

    /// The upload's CPU streams, when the renderer kept them.
    pub fn cpu_copy(&self) -> Option<&MeshCpuCopy> {
        self.cpu.as_deref()
    }
}

impl UploadedColorMesh {
    pub fn index_count(&self) -> u32 {
        self.index_count
    }

    pub fn triangle_count(&self) -> u32 {
        self.index_count / 3
    }

    /// Per-ABR-mode index ranges of the semi-transparent tail (see
    /// [`psx_blend::append_semi_tail_words`]).
    pub fn semi_ranges(&self) -> [(u32, u32); 4] {
        self.semi_ranges
    }

    /// Per-prim blend-pass metadata in original mesh order (see
    /// [`psx_blend::SemiPrim`]).
    pub fn semi_prims(&self) -> &[psx_blend::SemiPrim] {
        &self.semi_prims
    }

    /// True when any prim in this mesh carries the semi-transparency enable.
    pub fn has_semi_prims(&self) -> bool {
        !self.semi_prims.is_empty()
    }
}

/// GPU-resident font atlas. Built by [`Renderer::upload_font_atlas`] from a
/// pre-decoded RGBA8 buffer. Used as the texture binding for the 2D text
/// pipeline.
pub struct UploadedFontAtlas {
    pub(super) bind_group: wgpu::BindGroup,
    pub(super) width: u32,
    pub(super) height: u32,
}

impl UploadedFontAtlas {
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
}

/// A wireframe line mesh: position + per-vertex RGB color, drawn as
/// `LineList` (every pair of indices is one line segment). Unlit and
/// depth-tested. Used by the stage-geometry viewer.
pub struct UploadedLines {
    pub(super) vertex_buf: wgpu::Buffer,
    pub(super) index_buf: wgpu::Buffer,
    pub(super) index_count: u32,
}

impl UploadedLines {
    pub fn index_count(&self) -> u32 {
        self.index_count
    }

    pub fn line_count(&self) -> u32 {
        self.index_count / 2
    }
}

/// What to draw this frame.
pub enum RenderTarget<'a> {
    /// Clear-only - the PROT browser uses this for entries with no preview.
    Clear,
    /// 2D textured quad (TIM viewer, sprite previews).
    Texture(&'a UploadedTexture),
    /// 3D triangulated mesh (TMD viewer). `mvp` is the full
    /// model-view-projection matrix, supplied per-frame so the host can
    /// drive rotation/zoom without re-uploading geometry.
    Mesh { mesh: &'a UploadedMesh, mvp: Mat4 },
    /// 3D textured mesh: same as `Mesh` but samples a bound texture using
    /// per-vertex UVs. Used by the TMD viewer when a paired TIM is found.
    TexturedMesh {
        mesh: &'a UploadedTexturedMesh,
        texture: &'a UploadedTexture,
        mvp: Mat4,
    },
    /// 3D mesh with full PSX VRAM emulation: per-vertex UV/CBA/TSB
    /// addresses into a 1024×512 software VRAM, with 4/8/15bpp + CLUT
    /// decode in the fragment shader.
    VramMesh {
        mesh: &'a UploadedVramMesh,
        vram: &'a UploadedVram,
        mvp: Mat4,
    },
    /// Wireframe line mesh (stage-geometry viewer). Same depth-tested 3D
    /// pipeline; per-vertex color, no lighting.
    Lines { mesh: &'a UploadedLines, mvp: Mat4 },
    /// Multi-actor scene: N VRAM meshes drawn in one render pass with a
    /// shared VRAM and per-actor MVPs. Optionally overlays a single
    /// wireframe-lines mesh (stage geometry / debug grid) drawn after the
    /// solid actors.
    ///
    /// Used by the `world` viewer to render every active actor in the
    /// World composite per frame.
    Scene(&'a Scene<'a>),
    /// 2D text-only frame: clear to background, then draw a single
    /// [`TextOverlay`]. Used by the dialog viewer / any UI mode that
    /// has no 3D scene to render.
    TextOnly(&'a TextOverlay<'a>),
    /// [`Self::TextOnly`] with several overlays, drawn in order: a window
    /// whose frame and text come off two atlases, with no scene behind it.
    Overlays(&'a [&'a TextOverlay<'a>]),
    /// Screen-space 2D overlay frame (see [`crate::screen_overlay`]): clear
    /// to background, then draw a list of PSX `POLY_FT4` textured quads +
    /// flat quads in ordering-table order (back-to-front by OT index) with
    /// per-ABR semi-transparency, sampling `vram`. This is the draw path the
    /// afterimage streak ([`legaia_render_kernels::afterimage`]) and future engine-core
    /// `screen_fx` widgets ride; `prims` are typically produced by
    /// [`crate::screen_overlay::afterimage_screen_quad`] et al.
    ScreenOverlay {
        vram: &'a UploadedVram,
        prims: &'a [legaia_render_kernels::screen_prim::ScreenPrim],
    },
    /// A [`Scene`] with a screen-space ordering-table pass **composited over
    /// it in the same frame**, sampling the scene's own VRAM.
    ///
    /// [`Self::ScreenOverlay`] is a whole-frame mode: it clears and draws
    /// nothing but quads, so it cannot put a streak over a battle scene or a
    /// transition strip over a field scene - which is what every consumer of
    /// the ordering table actually needs. This variant is the compositing
    /// form. The quads draw last, after the meshes, sprites and text, at the
    /// reversed-Z near plane, so they pass the depth test against any scene
    /// geometry.
    ///
    /// Retail has no equivalent distinction: on the console the 3D primitives
    /// and the screen-space packets go into the *same* ordering table and
    /// `DrawOTag` walks it once. Two draw paths is a port artifact, and this
    /// variant is where they meet.
    SceneWithScreenPrims {
        scene: &'a Scene<'a>,
        prims: &'a [legaia_render_kernels::screen_prim::ScreenPrim],
        /// Prims drawn after the scene's meshes but **before** its 2D sprite
        /// and text overlays - the field attached-light pools, whose
        /// darkness mask retail draws beneath the party HUD. Ordered on its
        /// own by the same builder.
        under_overlay: &'a [legaia_render_kernels::screen_prim::ScreenPrim],
    },
}

/// Per-actor draw inside a [`Scene`].
pub struct SceneDraw<'a> {
    pub mesh: &'a UploadedVramMesh,
    pub mvp: Mat4,
    /// Per-draw GTE depth cue. `None` (the ordinary case) leaves the draw
    /// on the frame-global constant cue / ramp; `Some` stages this draw's
    /// own far colour + view-depth `IR0` ramp, the way retail sets the
    /// DPCS inputs per drawn object. See [`DrawCue`].
    pub cue: Option<DrawCue>,
}

/// A single draw's GTE depth-cue staging - the DPCS far colour
/// (cr21-23) plus a linear view-depth `IR0` ramp.
///
/// `ir0(z) = clamp((z - near_z) / (far_z - near_z), 0, 1) * max_ir0`,
/// evaluated per fragment on the projected view depth. Unlike the
/// frame-global [`Renderer::set_depth_cue_ramp`], `max_ir0` may exceed
/// `1.0`: retail loads `IR0` with a bare `mtc2` (no saturation - the
/// battle ground grid's `SZ >> 2` does exactly this), and the DPCS
/// *output* clamp is what bounds the blended colour, which
/// `psx_depth_cue`'s extrapolate-then-clamp mirrors.
///
/// [`Renderer::set_depth_cue_ramp`]: super::Renderer::set_depth_cue_ramp
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawCue {
    /// Far colour (GTE `RFC`/`GFC`/`BFC`) in display `0..1` units.
    pub far: [f32; 3],
    /// View depth where the ramp starts (`IR0 = 0`).
    pub near_z: f32,
    /// View depth where the ramp reaches `max_ir0`.
    pub far_z: f32,
    /// `IR0` at `far_z`, in `1.0 = 0x1000` units. May exceed `1.0`.
    pub max_ir0: f32,
    /// The colour word's primitive flags forcing semi-transparency: `Some(abr)`
    /// when bit 31 of the staged word is set, `abr` its bits 24..=25. Every
    /// prim of the draw then blends in that ABR mode (textured prims their
    /// STP texels only, as any semi prim) - the actor draw's `+0x74` top byte
    /// that field-VM `4C D6` writes ([`crate::psx_blend::push_forced_draw`]).
    /// `None` leaves each prim's own ABE / ABR.
    pub blend: Option<u8>,
}

/// An untextured, vertex-coloured mesh draw inside a [`Scene`] (the `F*`/`G*`
/// props). Drawn after the textured [`SceneDraw`]s, on the same depth buffer.
pub struct ColorSceneDraw<'a> {
    pub mesh: &'a UploadedColorMesh,
    pub mvp: Mat4,
    /// Per-draw GTE depth cue, as [`SceneDraw::cue`]. An untextured prim
    /// fills with the cued packet colour, so the far term is the far colour
    /// itself.
    pub cue: Option<DrawCue>,
}

/// Multi-actor scene payload. Drawn against a single shared VRAM with one
/// MVP per actor. Optionally overlays a [`UploadedLines`] mesh (e.g. a
/// stage-geometry wireframe) using the supplied MVP, and/or a 2D text
/// batch (HUD / debug text / dialog).
///
/// `Copy` because every field is a reference or a small value: a caller that
/// has to re-draw the same scene against a *different* VRAM page in the same
/// frame - which is what the field-to-battle capture does - can then write
/// `Scene { vram: &captured, ..scene }` instead of rebuilding the draw lists.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub vram: &'a UploadedVram,
    pub draws: &'a [SceneDraw<'a>],
    /// Untextured vertex-coloured meshes (`F*`/`G*` props), drawn after
    /// [`Self::draws`] on the shared depth buffer. Usually empty.
    pub color_draws: &'a [ColorSceneDraw<'a>],
    pub overlay_lines: Option<(&'a UploadedLines, Mat4)>,
    /// 2D sprite batch drawn after the 3D meshes and lines, before
    /// [`Self::overlay_text`]. Used by the actor sprite pipeline.
    pub overlay_sprites: Option<&'a SpriteOverlay<'a>>,
    pub overlay_text: Option<&'a TextOverlay<'a>>,
    /// Text drawn over [`Self::overlay_text`] from its own atlas: the play
    /// window's chrome on a light scrim, lettered without the font's shadow.
    pub overlay_chrome: Option<&'a TextOverlay<'a>>,
    /// Optional second sprite-overlay slot drawn between
    /// [`Self::overlay_sprites`] and [`Self::overlay_text`]. Used when
    /// two distinct sprite atlases need to render on the same frame
    /// (e.g. title-art bands + menu-glyph atlas during the title
    /// menu phase).
    pub overlay_sprites_2: Option<&'a SpriteOverlay<'a>>,
    /// Optional override of the surface clear colour (linear RGBA). When
    /// `None` the renderer falls back to its default dark-grey clear.
    /// Used during the boot publisher-logos phase to force pure black.
    pub clear_color: Option<[f32; 4]>,
}

#[cfg(test)]
mod clip_pack_tests {
    use super::*;

    #[test]
    fn a_body_walk_counts_both_halves_from_one_base() {
        // Textured places 0, 2, 3 and untextured 1, 4 of one walk of five.
        let (t, c) = LinkWalk::halves(&[0, 2, 3], &[1, 4], 5).unwrap();
        // The first half adds nothing to the count, so the second starts at
        // the same base and the pair spans the walk.
        assert_eq!((t.span(), c.span()), (0, 5));
        assert_eq!((t.place(1), c.place(0), c.place(1)), (2, 1, 4));
        // A place past the walk keeps the mesh's own ordinal.
        assert_eq!(t.place(9), 9);
        // One half alone is its own walk.
        assert!(LinkWalk::halves(&[0, 1], &[], 2).is_none());
        assert!(LinkWalk::halves(&[], &[0], 1).is_none());
    }

    #[test]
    fn half_floats_round_trip_the_values_a_clip_carries() {
        assert_eq!(f16_bits(1.0), 0x3C00);
        assert_eq!(f16_bits(0.5), 0x3800);
        assert_eq!(f16_bits(-4096.0), 0xEC00);
        assert_eq!(f16_bits(0.0), 0);
        assert_eq!(pack_draw_clip(None), [0; 3]);
        let p = pack_draw_clip(Some(DrawClip {
            m: [0.0, 1.0, 0.0],
            lo: -4096.0,
            hi: 0.0,
        }));
        assert_eq!(p, [0x3C00 << 16, 0x3C00 << 16, 0xEC00]);
        assert_eq!(pack_tex_window([1, 2, 3, 4]), 0x0403_0201);
    }

    #[test]
    fn nearest_and_psx_mode_leave_the_window_lane_unfiltered() {
        use legaia_engine_camera::texture_filter::TextureFilter;
        for w in [[0; 4], [31, 31, 31, 31], [1, 2, 3, 4], [16, 0, 31, 8]] {
            let plain = pack_tex_window(w);
            assert_eq!(
                plain & (3 << 5),
                0,
                "the window never reaches the filter bits"
            );
            assert_eq!(tex_window_word_for(w, TextureFilter::Nearest, false), plain);
            for f in TextureFilter::ALL {
                assert_eq!(
                    tex_window_word_for(w, f, true),
                    plain,
                    "PSX mode samples nearest"
                );
                let lane = tex_window_word_for(w, f, false);
                assert_eq!((lane >> 5) & 3, f.shader_code());
                assert_eq!(lane & !(3 << 5), plain);
            }
        }
    }

    /// A quad, an untextured triangle and a textured one: each half's
    /// primitives keep their places in the whole.
    #[test]
    fn a_split_mesh_keeps_its_walk_places() {
        let quad = [0, 1, 2, 1, 3, 2];
        let (fill, tri) = ([4, 5, 6], [7, 8, 9]);
        let whole = [&quad[..], &fill, &tri].concat();
        let textured = [&quad[..], &tri].concat();
        let (t, u) = LinkWalk::split(10, &whole, &textured, &fill).expect("both halves draw");
        assert_eq!([t.place(0), t.place(1), u.place(0)], [0, 2, 1]);
        assert_eq!((t.span(), u.span()), (0, 3));
        assert!(LinkWalk::split(10, &textured, &textured, &[]).is_none());
    }
}
