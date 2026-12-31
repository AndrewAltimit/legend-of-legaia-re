//! The [`Renderer`] struct field definitions plus its small state
//! accessors (PSX-mode toggle, texture-window register, resize, surface
//! size).

use super::*;

/// One frame's camera-occlusion fade focus, as staged by the host - see
/// [`Renderer::set_occlusion_focus`] and [`crate::occlusion_fade`].
///
/// A named struct rather than a tuple because two of the three fields are
/// bare `f32`s that a caller could silently transpose.
#[derive(Clone, Copy)]
pub(super) struct OcclFocus {
    /// The player's clip-space position under the frame's scene camera.
    pub(super) clip: [f32; 4],
    /// The floor point under the player (their feet), same camera - the
    /// feet-line rule's anchor ([`crate::occlusion_fade::lift_axis`]).
    pub(super) feet_clip: [f32; 4],
    /// The host's eased visibility-gate output, 0..1.
    pub(super) strength: f32,
    /// That camera's vertical projection scale `P[1][1]`, which turns the
    /// world-space fade radius into pixels at the focus depth.
    pub(super) proj_scale_y: f32,
}

#[derive(Default)]
pub(super) struct ShadowScratch {
    pub(super) bytes: Vec<u8>,
    pub(super) slots: Vec<(u32, u32)>,
}

/// One draw in [`Renderer::stage_link_bases`]'s sort: its rank, whether it
/// is a colour draw, its index and its primitive count.
pub(super) type LinkSortKey = (u32, bool, usize, u32);

/// [`Renderer::link_bases`]'s answer.
pub(super) struct LinkBases {
    pub(super) textured: Vec<u32>,
    pub(super) color: Vec<u32>,
    pub(super) total: u32,
}

pub struct Renderer {
    /// Stops the pipeline warm-up and writes the pipeline cache back when
    /// the renderer goes ([`super::pipes`]).
    pub(super) pipe_keeper: PipeKeeper,
    /// The volumetric ground-fog enhancement pass, built on the first frame
    /// a host stages a bank ([`Renderer::set_fog_volume`]); `None` until
    /// then, so a renderer that never sees one builds nothing.
    pub(super) fog_volume_pass: std::cell::RefCell<Option<fog_volume::FogVolumePass>>,
    /// Whether this frame has a bank staged.
    pub(super) fog_volume_active: std::cell::Cell<bool>,
    // --- lane L ---
    /// The bloom enhancement's passes and targets, built on the first
    /// bloomed frame ([`Renderer::set_bloom`]).
    pub(super) bloom_pass: std::cell::RefCell<Option<bloom::BloomPass>>,
    /// Whether bloom is on (default off).
    pub(super) bloom_on: std::cell::Cell<bool>,
    /// The temporal anti-aliasing enhancement's state, pass and targets
    /// ([`Renderer::set_temporal_aa`]).
    pub(super) temporal: std::cell::RefCell<temporal_aa::TemporalState>,
    /// This frame's temporal decision (`None` while no temporal frame runs).
    pub(super) temporal_frame: std::cell::Cell<Option<temporal_aa::TemporalFrame>>,
    /// The spatial post-processing chain's passes and targets, built on the
    /// first frame it runs ([`Renderer::set_post_fx`]).
    pub(super) post_fx_pass: std::cell::RefCell<Option<post_fx::PostFxPass>>,
    /// The field ripple's rows this frame ([`Renderer::set_field_ripple`]).
    pub(super) field_ripple_rows: std::cell::RefCell<Option<Vec<[i16; 3]>>>,
    /// The field ripple's pass, built on its first frame.
    pub(super) field_ripple_pass: std::cell::RefCell<Option<field_ripple::FieldRipplePass>>,
    /// The spatial post-processing settings (default: every knob off).
    pub(super) post_fx: std::cell::Cell<post_fx::PostFx>,
    /// The display filter's pass and its full-resolution frame target,
    /// built on the first filtered frame ([`Renderer::set_display_filter`]).
    pub(super) display_filter_pass: std::cell::RefCell<Option<display_filter::DisplayFilterPass>>,
    /// The display filter in force (default off).
    pub(super) display_filter: std::cell::Cell<display_filter::DisplayFilter>,
    /// Whether a filtered native frame keeps whole-step scales.
    pub(super) display_filter_whole_steps: std::cell::Cell<bool>,
    /// The SSAO enhancement's pre-pass, passes and targets; the
    /// pipelines build with the renderer's others ([`Renderer::set_ssao`]).
    pub(super) ssao_pass: std::cell::RefCell<ssao::SsaoPass>,
    /// Whether SSAO is on (default off).
    pub(super) ssao_on: std::cell::Cell<bool>,
    /// The 3D scene's texture filter ([`Renderer::set_texture_filter`]).
    pub(super) texture_filter: std::cell::Cell<legaia_engine_camera::texture_filter::TextureFilter>,
    /// The scene camera SSAO reconstructs view space from
    /// ([`Renderer::set_ssao_camera`]); `None` leaves the pass inert.
    pub(super) ssao_camera: std::cell::Cell<Option<Mat4>>,
    /// The SSAO response ([`Renderer::set_ssao_params`]).
    pub(super) ssao_params: std::cell::Cell<ssao::SsaoParams>,
    /// SSAO's AO-only tuning view ([`Renderer::set_ssao_debug_view`]).
    pub(super) ssao_debug: std::cell::Cell<bool>,
    /// The battle effects' pipelines against the stage ([`stage_links`]),
    /// the stage's key target (built on the first frame it runs) and the
    /// first effect draw of the frame
    /// ([`Renderer::set_stage_effect_draws`]).
    pub(super) stage_links: stage_links::StageLinkPipes,
    /// The PCSX-Redux instrument's second draw of a Gouraud blend
    /// (`pcsx_wrap`), built by the first frame that needs it.
    pub(super) pcsx_wrap: std::cell::RefCell<Option<super::pcsx_wrap::WrapPass>>,
    pub(super) stage_key_target: std::cell::RefCell<Option<stage_links::StageKeyTarget>>,
    pub(super) stage_fx_from: std::cell::Cell<Option<usize>>,
    pub(super) instance: wgpu::Instance,
    pub(super) adapter_line: String,
    /// `None` while the platform holds the window back
    /// ([`Renderer::release_surface`]).
    pub(super) surface: super::window_surface::WindowSurface,
    /// Time spent waiting on the display and the graphics card since
    /// [`Renderer::take_wait`].
    pub(super) wait: std::cell::Cell<std::time::Duration>,
    /// The surface waits to be configured with another
    /// [`Self::set_frame_latency`].
    pub(super) latency_due: std::cell::Cell<bool>,
    /// [`Self::set_unseen`].
    pub(super) unseen: std::cell::Cell<bool>,
    /// [`Self::set_hidden`].
    pub(super) hidden: std::cell::Cell<bool>,
    /// What [`Renderer::set_window_overlay`] draws over the finished frame.
    pub(super) window_overlay: std::cell::RefCell<Option<window_overlay::WindowOverlayPass>>,
    pub(super) device: wgpu::Device,
    pub(super) queue: wgpu::Queue,
    pub(super) config: wgpu::SurfaceConfiguration,
    /// The presented picture's copy ([`Renderer::ask_presented`]).
    #[cfg(feature = "test-control")]
    pub(super) presented_copy: test_control::PresentedCopy,
    /// Format every colour attachment is rendered through - the UNORM twin of
    /// [`Self::config`]'s format (see `choose_surface_format`). The shaders
    /// emit PSX framebuffer bytes, so the attachment must never re-encode
    /// them to sRGB.
    pub(super) view_format: wgpu::TextureFormat,
    /// Quad pipeline (Phase 1 TIM viewer).
    pub(super) pipeline: Pipe,
    /// The blit's 15-bit scanout twin (`fs_scanout15`).
    pub(super) scanout_pipeline: Pipe,
    pub(super) sampler: wgpu::Sampler,
    pub(super) bind_group_layout: wgpu::BindGroupLayout,
    pub(super) uniforms_buf: wgpu::Buffer,
    pub(super) uniforms_bg: wgpu::BindGroup,
    /// Mesh pipeline (Phase 1 TMD viewer).
    pub(super) mesh_pipeline: Pipe,
    pub(super) mesh_uniforms_buf: wgpu::Buffer,
    pub(super) mesh_uniforms_bg: wgpu::BindGroup,
    /// Textured-mesh pipeline (Phase 1 TMD viewer with paired TIM).
    /// Reuses [`Self::bind_group_layout`] for the per-mesh texture binding.
    pub(super) textured_mesh_pipeline: Pipe,
    /// VRAM-mesh pipeline: per-vertex CBA/TSB + R16Uint VRAM texture lookup.
    pub(super) vram_mesh_pipeline: Pipe,
    /// PSX semi-transparency blend pipelines for [`Self::vram_mesh_pipeline`],
    /// one per ABR mode 0..=3 (see [`psx_blend`]). Drawn as a second pass
    /// over each mesh's semi-transparent index tail when PSX-faithful mode
    /// is on ([`Self::set_psx_mode`]).
    pub(super) vram_mesh_blend_pipelines: [Pipe; 4],
    pub(super) vram_bgl: wgpu::BindGroupLayout,
    /// Multi-actor "scene" VRAM-mesh pipeline. Identical to
    /// [`Self::vram_mesh_pipeline`] but binds [`Self::scene_uniforms_bgl`]
    /// at group 0 (with `has_dynamic_offset = true`) so a single render
    /// pass can draw N actors with one bind group + N dynamic offsets.
    pub(super) scene_vram_mesh_pipeline: PerLook<Pipe>,
    /// Scene-layout twins of [`Self::vram_mesh_blend_pipelines`].
    pub(super) scene_vram_mesh_blend_pipelines: PerLook<[Pipe; 4]>,
    /// Lines pipeline shadowing the scene path (uses the scene-uniforms
    /// dynamic-offset layout). Used by [`Self::render`] when a `Scene`
    /// carries `overlay_lines`.
    pub(super) scene_lines_pipeline: Pipe,
    /// Untextured vertex-colour mesh pipeline shadowing the scene path (same
    /// scene-uniforms dynamic-offset layout, no VRAM group). Draws a `Scene`'s
    /// `color_draws` (`F*`/`G*` props).
    pub(super) scene_color_mesh_pipeline: PerLook<Pipe>,
    /// PSX semi-transparency blend pipelines for
    /// [`Self::scene_color_mesh_pipeline`], one per ABR mode 0..=3 (see
    /// [`psx_blend`]). Unlike the textured blend pass there is no per-texel
    /// STP gate: an untextured ABE prim blends *all* its pixels, so the
    /// fragment entries just emit the interpolated vertex colour (mode 3
    /// pre-scaled by 0.25) and the fixed-function blend state does the rest.
    pub(super) scene_color_mesh_blend_pipelines: PerLook<[Pipe; 4]>,
    pub(super) scene_uniforms_bgl: wgpu::BindGroupLayout,
    pub(super) scene_lights_bgl: wgpu::BindGroupLayout,
    pub(super) scene_uniforms_bg: std::cell::RefCell<wgpu::BindGroup>,
    pub(super) scene_uniforms_buf: std::cell::RefCell<wgpu::Buffer>,
    /// Capacity (in `MeshUniforms` slots) of [`Self::scene_uniforms_buf`].
    pub(super) scene_uniforms_capacity: std::cell::Cell<usize>,
    /// `min_uniform_buffer_offset_alignment` reported by the adapter.
    /// Per-actor uniform writes are padded up to this stride.
    pub(super) uniform_offset_alignment: u32,
    /// Lines pipeline: LineList topology, per-vertex color, depth-tested.
    /// Used for wireframe rendering of stage geometry.
    pub(super) lines_pipeline: Pipe,
    /// Text pipeline: 2D textured quads, alpha-blended, no depth. Group 0
    /// binds a sampled font atlas. Used for HUD / debug / dialog overlays.
    /// Indexed by [`Self::ui_psx_tint`] (`[smooth, retail]`).
    pub(super) text_pipeline: [[Pipe; 3]; 2],
    /// The text pipeline's quads through each PSX ABR equation, indexed by
    /// [`Self::ui_psx_tint`] then mode (`OverlayBlendSpan`).
    pub(super) text_blend_pipelines: [[[Pipe; 4]; 3]; 2],
    /// Bind-group layout for the font-atlas texture binding (group 0 of
    /// [`Self::text_pipeline`]). Reused when uploading new atlases.
    pub(super) text_atlas_bgl: wgpu::BindGroupLayout,
    /// Sampler used by the text pipeline. Nearest-neighbour to keep PSX
    /// pixel-art glyphs crisp.
    pub(super) text_sampler: wgpu::Sampler,
    /// Per-frame text vertex / index buffers (RefCell-borrowed from the
    /// non-mut `render` API; resized geometrically on demand).
    pub(super) text_vbuf: std::cell::RefCell<wgpu::Buffer>,
    pub(super) text_ibuf: std::cell::RefCell<wgpu::Buffer>,
    /// Capacity of [`Self::text_vbuf`] in vertex slots and
    /// [`Self::text_ibuf`] in index slots. Both grow together - one quad
    /// per `TextDraw` is 4 vertices and 6 indices.
    pub(super) text_vertex_capacity: std::cell::Cell<u32>,
    pub(super) text_index_capacity: std::cell::Cell<u32>,
    /// Per-overlay quad ranges from the most recent staging call -
    /// `[(base_quad, count), ...]` in the same order overlays were passed.
    /// Drained by the in-pass draw to issue one `draw_indexed` per overlay
    /// with the matching atlas bound.
    pub(super) scene_quad_ranges: std::cell::RefCell<Vec<(u32, u32)>>,
    /// Per-frame blend-pass ordering list (see
    /// [`psx_blend::BlendListEntry`]). RefCell-borrowed from the non-mut
    /// `render` API; cleared and refilled each frame, capacity persists so
    /// the per-prim sort allocates nothing in steady state.
    pub(super) blend_list: std::cell::RefCell<Vec<psx_blend::BlendListEntry>>,
    /// Depth target - recreated on resize, at [`Self::target_size`].
    pub(super) depth_view: wgpu::TextureView,
    /// The native-resolution frame target ([`Self::set_native_resolution`]);
    /// `None` draws straight onto the surface.
    /// The next frames build on the last one's pixels instead of a clear
    /// ([`Renderer::set_frame_persist`]).
    pub(super) frame_persist: std::cell::Cell<bool>,
    /// Black, not the viewers' backdrop, behind a texture or an empty frame
    /// ([`Renderer::set_black_backdrop`]).
    pub(super) black_backdrop: std::cell::Cell<bool>,
    /// Every presented frame enters the ring, so a persisting run that starts
    /// later reads the frames before it ([`Renderer::set_frame_ring_keep`]).
    pub(super) frame_ring_keep: std::cell::Cell<bool>,
    /// The frames a persisting frame reads back from, oldest at
    /// [`Self::frame_ring_next`].
    pub(super) frame_ring: std::cell::RefCell<Vec<wgpu::Texture>>,
    /// How many presented frames back a persisting frame reads
    /// ([`Renderer::set_frame_persist_depth`]).
    pub(super) frame_persist_depth: std::cell::Cell<usize>,
    pub(super) frame_ring_next: std::cell::Cell<usize>,
    pub(super) native: Option<super::native_target::NativeTarget>,
    /// The texel rule of PSX mode on the native target
    /// ([`Self::set_psx_texel_rule`]).
    pub(super) psx_texel_rule: std::cell::Cell<PsxTexelRule>,
    /// Keep each mesh upload's CPU streams ([`Self::set_keep_cpu_meshes`]).
    pub(super) keep_cpu_meshes: std::cell::Cell<bool>,
    /// PSX-faithful rendering mode. When `true`, the VRAM-mesh shader uses
    /// affine (linear-in-screen-space) UV interpolation instead of
    /// perspective-correct, and snaps clip-space x/y to integer pixel
    /// positions to reproduce the GTE's per-vertex sub-pixel-truncation
    /// "vertex jitter." Default `false` for clean smooth rendering.
    pub(super) psx_mode: std::cell::Cell<bool>,
    /// The game's dither word ([`Self::set_draw_dither`]).
    pub(super) draw_dither: std::cell::Cell<bool>,
    /// The frame's dither cut ([`Self::set_dither_cut`]).
    pub(super) dither_cut: std::cell::Cell<Option<(u32, f32)>>,
    /// The battle ground diagnostic (`Renderer::set_ground_diag`).
    pub(super) ground_diag: std::cell::Cell<u32>,
    /// Retail's 5-bit texture modulation on the 2D overlay
    /// ([`Self::set_ui_psx_tint`]). Default `true`.
    pub(super) ui_psx_tint: std::cell::Cell<bool>,
    /// One texel a boundary pixel on the 2D overlay
    /// ([`Self::set_texel_ties`]). Default `true`.
    pub(super) texel_ties: std::cell::Cell<bool>,
    /// Count of [`Self::upload_vram`] calls; stamps each [`UploadedVram`]
    /// with a strictly-increasing generation (see
    /// [`UploadedVram::generation`]).
    pub(super) vram_upload_counter: std::cell::Cell<u64>,
    /// GP0(0xE2) "Texture Window setting" - `(mask_x, mask_y, off_x, off_y)`
    /// each in 8-pixel steps (0..=31). Applied per-fragment in the
    /// VRAM-mesh shader. Defaults to all-zero (no-op), which matches
    /// retail Legaia's typical state - the register only gets non-zero
    /// values from a handful of effect / scene-init scripts.
    pub(super) tex_window: std::cell::Cell<[u32; 4]>,
    /// Per-draw object-effect clips for the next scene render, parallel to
    /// the scene's `draws` and `color_draws` ([`Renderer::set_draw_clips`]).
    /// Held until the next [`Renderer::set_draw_clips`]; a host that stages
    /// clips restages them (possibly empty) on every scene frame.
    pub(super) draw_clips: std::cell::RefCell<DrawClipLists>,
    /// Per-draw NCLIP overrides for the next scene render, parallel to the
    /// scene's textured `draws` ([`Renderer::set_draw_nclip`]). A `Some`
    /// entry replaces the frame's [`Renderer::set_backface_cull`] word for
    /// that draw; held until the next call.
    pub(super) draw_nclip: std::cell::RefCell<Vec<Option<u32>>>,
    /// [`Self::draw_nclip`] for the scene's untextured `color_draws`
    /// ([`Renderer::set_color_draw_nclip`]).
    pub(super) color_draw_nclip: std::cell::RefCell<Vec<Option<u32>>>,
    /// Full-scene colour grade `(gold_r, gold_g, gold_b, strength)` staged
    /// into every field `MeshUniforms` (see [`super::uploaded::MeshUniforms`]).
    /// Defaults to `(1, 1, 1, 0)` = identity (no grade). Set with
    /// [`Renderer::set_color_grade`]; drives the opening prologue sepia.
    pub(super) color_grade: std::cell::Cell<[f32; 4]>,
    /// GTE depth cue `(far_r, far_g, far_b, ir0)` staged into every field
    /// `MeshUniforms`. Defaults to all-zero = `ir0 = 0` = identity, which is
    /// what the field passes for an unfogged scene. Set with
    /// [`Renderer::set_depth_cue`].
    pub(super) depth_cue: std::cell::Cell<[f32; 4]>,
    /// View-depth IR0 ramp `(near_z, inv_range, max_ir0, enable)` staged into
    /// every field `MeshUniforms` (see [`super::uploaded::MeshUniforms`]).
    /// Defaults to all-zero = disabled (constant-`IR0` fallback). Set with
    /// [`Renderer::set_depth_cue_ramp`] / cleared with
    /// [`Renderer::clear_depth_cue_ramp`]; drives the opening prologue's
    /// per-render-node far-colour crush.
    pub(super) cue_ramp: std::cell::Cell<[f32; 4]>,
    /// Prologue palette-collapse grade `(tint_r, tint_g, tint_b, enable)`
    /// staged into every field `MeshUniforms.palette`. Defaults to all-zero =
    /// disabled (the bit-identical multiply-grade path). Set with
    /// [`Renderer::set_palette_grade`]; drives the opening prologue's gold
    /// look at the retail mechanism's true altitude (CLUT/texel law + packet
    /// collapse), superseding the view-depth cue-ramp approximation while
    /// active.
    pub(super) palette_grade: std::cell::Cell<[f32; 4]>,
    /// Backface-cull mode staged into `MeshUniforms.flags[0]` (see there).
    /// `0.0` (default) = draw both sides; `1.0` / `2.0` = discard back /
    /// front-facing fragments. Set with [`Renderer::set_backface_cull`].
    pub(super) backface_cull: std::cell::Cell<f32>,
    /// The kingdom overworld's per-vertex screen-Y curvature, staged into
    /// `MeshUniforms.flags[3]`: the `clip.w`-to-`SZ` factor, `0.0` (the
    /// default) = identity. Set with [`Renderer::set_overworld_curvature`].
    pub(super) overworld_curve: std::cell::Cell<f32>,
    /// The curvature table's build offset in screen rows, folded into every
    /// scene draw's clip matrix (`depth::fold_screen_rows`). `0.0` (the
    /// default) = identity. Set with [`Renderer::set_overworld_curve_bias`].
    pub(super) overworld_curve_bias: std::cell::Cell<f32>,
    /// Retail's per-primitive near reject, staged into the scene-lights
    /// block's `prim_near` word (see [`Renderer::set_prim_near_reject`]).
    pub(super) prim_near: std::cell::Cell<[f32; 4]>,
    /// The scene-lights block's `gte_sat` word (see
    /// [`Renderer::set_gte_saturation`]).
    pub(super) gte_sat: std::cell::Cell<[f32; 4]>,
    /// The frame's camera in the GTE's words (see
    /// [`Renderer::set_gte_camera`]).
    pub(super) gte_camera: std::cell::Cell<Option<legaia_render_kernels::gte::GteDrawCamera>>,
    /// The scene-lights block's `ground_drop` word (see
    /// [`Renderer::set_field_ground_drop`]).
    pub(super) ground_drop: std::cell::Cell<[f32; 4]>,
    /// PSX semi-transparency (ABE) blending, staged into `MeshUniforms.flags[1]`.
    /// When `true` (the default), a semi-transparent prim's blended fragments
    /// are deferred out of the opaque pass and re-drawn by the per-ABR-mode
    /// blend pass, so water / glass / additive effects composite with the
    /// framebuffer as they do on retail. When `false` those prims draw fully
    /// opaque. This is decoupled from [`Self::psx_mode`] on purpose: the
    /// modulation-correct blend is retail behaviour worth having in the clean
    /// "enhanced" render too, whereas the GTE vertex jitter / affine UVs /
    /// 15-bit dither that `psx_mode` also enables are strict-PS1 artefacts.
    /// Set with [`Renderer::set_semi_blend`].
    pub(super) semi_blend: std::cell::Cell<bool>,
    /// Where the 3D pass and the screen-primitive overlay draw inside the
    /// target, as `(x, y, w, h)` in target pixels; `None` = the whole target.
    /// Set with [`Renderer::set_scene_viewport`], in the frame's own pixels.
    pub(super) scene_viewport: std::cell::Cell<Option<(u32, u32, u32, u32)>>,
    /// The size hosts lay the frame out in, when not the size it draws at
    /// ([`Renderer::set_layout_size`]).
    pub(super) layout: std::cell::Cell<Option<(u32, u32)>>,
    /// The 2D stage rect inside a widened [`Self::scene_viewport`]
    /// (widescreen): the screen-primitive pass keeps its 320x240 coordinates
    /// in this column. `None` = the stage is the scene viewport. Set with
    /// [`Renderer::set_stage_viewport`].
    pub(super) stage_viewport: std::cell::Cell<Option<(u32, u32, u32, u32)>>,
    /// The width of the display the screen primitives are authored in
    /// (`320`, or the slot machine's `640`). Set with
    /// [`Renderer::set_screen_display_width`].
    pub(super) screen_display_w: std::cell::Cell<u32>,
    /// The display's height (`240`, or the boot logo pass's `480`). Set
    /// with [`Renderer::set_screen_display_height`].
    pub(super) screen_display_h: std::cell::Cell<u32>,
    /// Opt-in dynamic-lighting enhancement, staged into
    /// `MeshUniforms.light_dir[3]`. `false` (the default) keeps every mesh
    /// path pixel-identical to the faithful baked-shading render - retail's
    /// field path has NO light source (see [`crate::psx_light`]), so this is
    /// explicitly a non-retail enhancement. When `true` the VRAM / colour
    /// mesh shaders layer a soft warm directional light (off the smoothed
    /// per-vertex normals) + a screen-space light pool over the baked
    /// colours, capped at ~1.3x. Set with [`Renderer::set_dynamic_lighting`].
    pub(super) dyn_lighting: std::cell::Cell<bool>,
    /// Shadow sub-toggle of the dynamic-lighting enhancement: when `true`
    /// (the default) AND [`Self::dyn_lighting`] is on AND the host staged
    /// scene lights ([`Self::set_scene_lights`]), the derived per-scene
    /// point lights shade with per-light PCF shadow maps. `false` drops
    /// the whole point-light layer (lights + shadows), leaving the global
    /// gain only. Irrelevant while dynamic lighting is off.
    pub(super) dyn_shadows: std::cell::Cell<bool>,
    /// The mood the enhancement lights the frame under (ambient, key light,
    /// lamp strength, emissive gain, glow) - see
    /// [`legaia_render_kernels::scene_lighting::LightingMood`]. Staged by the host per scene
    /// / time-of-day change via [`Self::set_lighting_mood`]; defaults to
    /// daylight. Irrelevant while dynamic lighting is off.
    pub(super) lighting_mood: std::cell::Cell<legaia_render_kernels::scene_lighting::LightingMood>,
    /// This frame's glow sprites (halos + light shafts) in world space,
    /// expanded to camera-facing quads at stage time. Empty unless dynamic
    /// lighting is on and the host staged sprites.
    pub(super) glow_sprites:
        std::cell::RefCell<Vec<legaia_render_kernels::scene_lighting::GlowSprite>>,
    /// Camera-occlusion fade master toggle (the opt-in see-through-walls
    /// enhancement, NON-RETAIL - see [`crate::occlusion_fade`]). `false`
    /// (the default) keeps every mesh path bit-identical to the faithful
    /// render; the host's play window enables it. Set with
    /// [`Self::set_occlusion_fade`]. Only bites while a focus is staged
    /// ([`Self::set_occlusion_focus`]).
    pub(super) occl_fade: std::cell::Cell<bool>,
    /// This frame's camera-occlusion focus, staged per field frame via
    /// [`Self::set_occlusion_focus`]; `None` (cleared on non-field modes /
    /// cutscenes / a disarmed visibility gate) leaves the fade inert
    /// regardless of the toggle.
    pub(super) occl_focus: std::cell::Cell<Option<OcclFocus>>,
    /// Occlusion-fade draw watermark `(textured, colour)`: scene draw slots
    /// BELOW these counts are environment geometry (fadeable); slots at or
    /// past them are actors (the player, NPCs), which the fade must never
    /// dissolve. Staged per frame by the host via
    /// [`Self::set_occlusion_env_draws`]; defaults to "everything fadeable"
    /// for hosts that stage a focus without counts.
    pub(super) occl_env_counts: std::cell::Cell<(usize, usize)>,
    /// [`Self::set_occlusion_fade_draws`]: which environment slots the fade
    /// may dissolve this frame `(textured, colour)`; `None` = every one.
    pub(super) occl_fade_draws: std::cell::RefCell<Option<(Vec<f32>, Vec<f32>)>>,
    /// [`Self::set_field_prim_order`].
    pub(super) field_prim_order: std::cell::Cell<bool>,
    /// [`Self::set_draw_order`]: textured, colour.
    pub(super) draw_order: std::cell::RefCell<(Vec<u8>, Vec<u8>)>,
    /// [`Self::set_link_entries`].
    pub(super) link_entries: std::cell::Cell<bool>,
    /// [`Self::set_draw_link_rank`]: textured, colour.
    pub(super) draw_link_rank: std::cell::RefCell<(Vec<u32>, Vec<u32>)>,
    /// [`Self::stage_link_bases`]: the sort's scratch and the scene's
    /// answer, kept so a frame reuses their buffers.
    pub(super) link_bases: std::cell::RefCell<(Vec<LinkSortKey>, Option<LinkBases>)>,
    /// [`Self::set_overlay_entry_places`].
    pub(super) overlay_entry_places: std::cell::Cell<bool>,
    /// Derived per-scene point lights (world space), staged by the host
    /// via [`Self::set_scene_lights`]. Cleared on scene change.
    pub(super) scene_lights:
        std::cell::RefCell<Vec<legaia_render_kernels::scene_lighting::ScenePointLight>>,
    /// The scene camera's view-projection registered with the lights -
    /// inverted per frame to recover each draw's model matrix from its MVP
    /// (`model = view_proj^-1 * mvp`).
    pub(super) scene_view_proj: std::cell::Cell<Option<Mat4>>,
    /// Per-frame scene-lights uniform buffer (one [`SceneLightsUniform`]).
    pub(super) scene_lights_buf: wgpu::Buffer,
    /// Group-2 bind group of the scene pipelines: lights uniform + shadow
    /// depth array + comparison sampler.
    pub(super) scene_lights_bg: wgpu::BindGroup,
    /// Per-layer render-target views of the shadow-map depth array (one
    /// layer per possible light).
    pub(super) shadow_layer_views: Vec<wgpu::TextureView>,
    /// Depth-only shadow pipelines: VRAM-mesh vertex layout and colour-mesh
    /// vertex layout (position attribute only).
    pub(super) shadow_vram_pipeline: Pipe,
    pub(super) shadow_color_pipeline: Pipe,
    /// Enhanced lighting's glow-sprite pipeline (additive camera-facing
    /// halos + shafts, [`legaia_render_kernels::scene_lighting::glow_vertices`]) and its
    /// view-projection uniform.
    pub(super) glow_pipeline: Pipe,
    pub(super) glow_uniforms_buf: wgpu::Buffer,
    pub(super) glow_uniforms_bg: wgpu::BindGroup,
    /// Dynamic-offset uniform buffer for the shadow passes: one
    /// [`ShadowUniforms`] slot per (light, draw), grown on demand.
    pub(super) shadow_uniforms_bgl: wgpu::BindGroupLayout,
    pub(super) shadow_uniforms_buf: std::cell::RefCell<wgpu::Buffer>,
    pub(super) shadow_uniforms_bg: std::cell::RefCell<wgpu::BindGroup>,
    pub(super) shadow_uniforms_capacity: std::cell::Cell<usize>,
    /// The shadow stage's per-frame uniforms and `(light, draw)` list, kept.
    pub(super) shadow_scratch: std::cell::RefCell<ShadowScratch>,
    /// Recycled buffers for the meshes a frame builds and drops.
    pub(super) mesh_buffers: buffer_pool::BufferPool,
    /// The working buffers a mesh's in-place re-placement packs through
    /// ([`Renderer::rewrite_vram_mesh_positions`]), kept between frames.
    pub(super) mesh_rewrite: std::cell::RefCell<super::upload::MeshRewriteScratch>,
    /// Screen-space 2D overlay pass (see [`crate::screen_overlay`]): PSX
    /// `POLY_FT4` textured quads + flat quads in NDC, ordering-table order,
    /// per-ABR semi-transparency. Opaque pipeline (replace).
    pub(super) screen_overlay_pipeline: Pipe,
    /// The opaque half of a semi-transparent screen-overlay run: its textured
    /// prims' STP-clear texels (`fs_semi_opaque`).
    pub(super) screen_overlay_semi_opaque_pipeline: Pipe,
    /// Per-ABR-mode blend pipelines for the screen-overlay pass (mode 0..=3).
    pub(super) screen_overlay_blend_pipelines: [Pipe; 4],
    /// Per-frame screen-overlay vertex/index buffers, grown geometrically on
    /// demand (RefCell-borrowed from the non-mut `render` API, like the text
    /// path).
    pub(super) screen_overlay_vbuf: std::cell::RefCell<wgpu::Buffer>,
    pub(super) screen_overlay_ibuf: std::cell::RefCell<wgpu::Buffer>,
    /// Capacity of [`Self::screen_overlay_vbuf`] in vertices and
    /// [`Self::screen_overlay_ibuf`] in indices.
    pub(super) screen_overlay_vcap: std::cell::Cell<u32>,
    pub(super) screen_overlay_icap: std::cell::Cell<u32>,
    /// Draw runs staged for the current frame's screen overlay (one indexed
    /// draw per run; see [`legaia_render_kernels::screen_prim::DrawRun`]).
    pub(super) screen_overlay_runs:
        std::cell::RefCell<Vec<legaia_render_kernels::screen_prim::DrawRun>>,
    /// How many of [`Self::screen_overlay_runs`] belong to the list drawn
    /// under the 2D overlays (`SceneWithScreenPrims::under_overlay`),
    /// backdrops included.
    pub(super) screen_overlay_under_runs: std::cell::Cell<usize>,
    /// How many of [`Self::screen_overlay_runs`] - the first ones - are the
    /// under list's backdrops (`ScreenPrim::is_backdrop`), which the scene
    /// pass draws before any 3D draw.
    pub(super) screen_overlay_backdrop_runs: std::cell::Cell<usize>,
    /// The under list's scene-sorted primitives (`ScreenPrim::scene_key`),
    /// one entry each, staged in the order the blend pass draws them (key
    /// far to near, a tie in reverse list order, as `sort_blend_list` orders
    /// them): see [`SortedOverlay`]. They follow the backdrops in
    /// [`Self::screen_overlay_runs`]. The scene pass's semi-transparency
    /// blend pass draws each at its key among the blended 3D primitives.
    pub(super) screen_overlay_sorted: std::cell::RefCell<Vec<SortedOverlay>>,
    /// Working lists for staging [`Self::screen_overlay_sorted`]: the
    /// primitives in draw order, and each with its index in the under list's
    /// scene-sorted ones.
    pub(super) screen_overlay_sorted_staging: std::cell::RefCell<SortedStaging>,
    /// Working lists for drawing a stretch of
    /// [`Self::screen_overlay_sorted`]: its merged runs and the triangles of
    /// the one being extended (`screen_prim::merge_disjoint_runs`).
    pub(super) screen_overlay_sorted_scratch: std::cell::RefCell<(
        Vec<legaia_render_kernels::screen_prim::DrawRun>,
        Vec<legaia_render_kernels::screen_prim::QuadTris>,
    )>,
    /// Whether this frame's blend pass drew [`Self::screen_overlay_sorted`];
    /// when it did not (no blend pass ran), the under list draws them first.
    pub(super) screen_overlay_sorted_drawn: std::cell::Cell<bool>,
    /// One flat quad covering the scene viewport, drawn first in a scene pass
    /// in the frame's clear colour when a [`Self::scene_viewport`] is set.
    /// Separate from the screen-overlay buffers because those hold the
    /// composited ordering-table tail of the same frame.
    pub(super) viewport_fill_vbuf: wgpu::Buffer,
    pub(super) viewport_fill_ibuf: wgpu::Buffer,
}

impl Renderer {
    /// Toggle PSX-style rendering on the 3D mesh pipelines. With
    /// `psx_mode = true` the pipeline mimics the retail GTE/GPU: UVs
    /// interpolate linearly in screen space (no perspective correction → the
    /// characteristic surface-warp on slanted surfaces), clip-space X/Y are
    /// snapped to integer pixels (the GTE's per-vertex jitter), and the
    /// shaded colour is ordered-dithered down to 15-bit BGR555 (the PSX
    /// framebuffer depth - see `PSX_DITHER_WGSL` / [`psx_dither`]). Default
    /// `false` (smooth, full-precision modern rendering).
    pub fn set_psx_mode(&self, enable: bool) {
        self.psx_mode.set(enable);
        self.prefer_look();
    }

    /// The game's own dither word (`_DAT_8007BA66`, field op `4C ED`), which
    /// gates PSX mode's dither and nothing else. Default on, retail's boot value.
    pub fn set_draw_dither(&self, on: bool) {
        self.draw_dither.set(on);
    }

    /// The frame's dither cut: a draw-mode packet with the dither bit down
    /// linked part of the way down the ordering table, so every primitive
    /// linked at entry `cut.0` or nearer draws undithered. `cut.1` is that
    /// stretch's far edge as a scene depth (the convention
    /// [`legaia_render_kernels::screen_prim::CornerDepth`] holds), which the
    /// mesh passes compare a primitive's link depth with; the screen overlay
    /// compares the entry. `None` (the default) leaves the frame on
    /// [`Self::set_draw_dither`] alone.
    pub fn set_dither_cut(&self, cut: Option<(u32, f32)>) {
        self.dither_cut.set(cut);
    }

    /// A diagnostic on the battle ground grid's fragments (the CLUT `0x77C0`
    /// page `0x0D` tile), a bit set: `0` none (the default), `1` no
    /// view-depth cue, `2` one texel of the tile for every fragment, `4` a
    /// fixed packet colour, `8` no enhanced lighting, `16` no occlusion fade,
    /// `32` the interpolated packet colour shown raw. A host's diagnostic
    /// build cycles it; nothing else sets it.
    pub fn set_ground_diag(&self, mode: u32) {
        self.ground_diag.set(mode);
    }

    /// Read current PSX-mode flag.
    pub fn psx_mode(&self) -> bool {
        self.psx_mode.get()
    }

    /// Pick the texel rule PSX mode on the native target samples with:
    /// [`PsxTexelRule::Gpu`] (the default, the console's) or
    /// [`PsxTexelRule::PcsxRedux`], an instrument for scoring a frame
    /// against a PCSX-Redux capture. No effect off the native target.
    pub fn set_psx_texel_rule(&self, rule: PsxTexelRule) {
        self.psx_texel_rule.set(rule);
        self.prefer_look();
    }

    /// The texel rule in force ([`Self::set_psx_texel_rule`]).
    pub fn psx_texel_rule(&self) -> PsxTexelRule {
        self.psx_texel_rule.get()
    }

    /// The adapter this renderer draws on: its name and backend.
    pub fn adapter_name(&self) -> String {
        let i = self.device.adapter_info();
        format!("{} ({:?})", i.name, i.backend)
    }

    /// `psx_params.z` / `.w` of a mesh uniform: the vertex snap (`0` off,
    /// `1` on, `2` on with the native target's pixel centre - see
    /// [`Self::set_native_resolution`]) and the dither enable.
    pub(super) fn psx_snap_params(&self) -> (f32, f32) {
        let dither = if self.draw_dither.get() { 1.0 } else { 0.0 };
        match (self.psx_mode.get(), self.native.is_some()) {
            (false, _) => (0.0, 0.0),
            (true, false) => (1.0, dither),
            (true, true) => match self.psx_texel_rule.get() {
                PsxTexelRule::Gpu => (2.0, dither),
                // The instrument dithers on that emulator's table too
                // (`psx_dither`, `dither_on >= 1.5`).
                PsxTexelRule::PcsxRedux => (3.0, dither * 2.0),
            },
        }
    }

    /// The semi-transparency rule PSX mode's blend passes run
    /// (`psx_blend`, "The GPU's 5-bit arithmetic"): `0` off PSX mode, `1`
    /// the console's 5-bit arithmetic, `2` the PCSX-Redux software GPU's
    /// (the [`PsxTexelRule::PcsxRedux`] instrument on the native target).
    /// The mesh passes read the same rule off `psx_params.z`.
    pub(super) fn psx_blend_rule(&self) -> usize {
        match self.psx_snap_params().0 {
            z if z > 2.5 => 2,
            z if z >= 0.5 => 1,
            _ => 0,
        }
    }

    /// Whether the frame is read out as the 15-bit framebuffer PSX mode
    /// models (`psx_blend::scanout15`): PSX mode on the native target with
    /// none of the enhancement passes that lay a smooth term over that frame
    /// (SSAO, bloom, spatial post-processing, the volumetric fog). The native
    /// present and the capture both read it so.
    pub(super) fn scanout_15bit(&self) -> bool {
        self.psx_blend_rule() != 0
            && self.native.is_some()
            && !self.ssao_on.get()
            && !self.bloom_on.get()
            && !self.post_fx_in_force().active()
            && !self.fog_volume_active.get()
    }

    /// The mode-0 blend constant every blend pass binds
    /// ([`psx_blend::mode0_blend_constant`]).
    pub(super) fn mode0_blend_color(&self) -> wgpu::Color {
        let c = psx_blend::mode0_blend_constant(self.psx_blend_rule() != 0);
        wgpu::Color {
            r: c,
            g: c,
            b: c,
            a: c,
        }
    }

    /// Tint the 2D overlay (menus, HUD, dialogue, every text and sprite
    /// quad) the way retail's GPU does: the tinted texel truncated to the
    /// 5-bit grid (`legaia_render_kernels::ui_tint::modulate5`). Default
    /// `true` - it is retail behaviour; `false` keeps the plain 8-bit
    /// multiply, up to a grid step brighter. The font CLUTs' own shadow
    /// colours apply either way.
    pub fn set_ui_psx_tint(&self, enable: bool) {
        self.ui_psx_tint.set(enable);
    }

    /// Read a scaled overlay quad's boundary pixels from one side in both its
    /// triangles (`texel_tie_nudge`). Default `true`; a `--retail` session
    /// turns it off. PSX mode never takes it.
    pub fn set_texel_ties(&self, enable: bool) {
        self.texel_ties.set(enable);
    }

    /// Read the overlay tint mode ([`Self::set_ui_psx_tint`]).
    pub fn ui_psx_tint(&self) -> bool {
        self.ui_psx_tint.get()
    }

    /// Toggle PSX semi-transparency (ABE) blending on the VRAM / colour mesh
    /// passes. When `true` (the default) a semi-transparent prim's blended
    /// texels are deferred out of the opaque pass and composited by the
    /// per-ABR-mode blend pass, so field water (e.g. the Hunter's Spring
    /// fountain), glass and additive effects show the framebuffer through
    /// them the way retail's GPU blend does. When `false` those prims draw
    /// fully opaque (the harsh-edged "solid water" look). Independent of
    /// [`Self::set_psx_mode`]: blending is correct in the clean render, so it
    /// is on regardless of the strict-PS1 jitter / dither knobs.
    pub fn set_semi_blend(&self, enable: bool) {
        self.semi_blend.set(enable);
    }

    /// Choose how the 3D scene's VRAM-textured draws sample their textures
    /// (the texture-filter enhancement; see `shaders/texture_filter.rs`).
    /// Nearest (`legaia_engine_camera::texture_filter::TextureFilter`), the
    /// default, is retail's rule and draws the frame exactly as without the
    /// feature; PSX mode ([`Self::set_psx_mode`]) always samples
    /// nearest, whatever is set here. The 2D layers (text, menu sprites, the
    /// screen-primitive overlay) are never filtered. The play hosts mirror
    /// the persisted `OptionsState::texture_filter` into it.
    pub fn set_texture_filter(&self, filter: legaia_engine_camera::texture_filter::TextureFilter) {
        self.texture_filter.set(filter);
    }

    /// The texture filter set with [`Self::set_texture_filter`].
    pub fn texture_filter(&self) -> legaia_engine_camera::texture_filter::TextureFilter {
        self.texture_filter.get()
    }

    /// The draws' packed texture-window word with the filter's mode in bits
    /// 5..6 (`tex_filter_mode` in the shader): nearest under PSX mode.
    pub(super) fn tex_window_word(&self) -> u32 {
        tex_window_word_for(
            self.tex_window.get(),
            self.texture_filter.get(),
            self.psx_mode.get(),
        )
    }

    /// Confine the **3D scene pass** and the **screen-primitive overlay** to a
    /// sub-rectangle of the target (`(x, y, w, h)` in the pixels of
    /// [`Self::surface_size`]), or give
    /// them the whole target again with `None`.
    ///
    /// The play window passes its 2D stage rect here: every stage-anchored
    /// draw (text, menu sprites, the field party HUD, the naming screen's
    /// windows) sits in the integer-scaled, centred 320x240 stage, and the 3D
    /// that has to line up with it (the naming screen's actor, the HUD's
    /// projected-player row) must use the same rect. The text and sprite
    /// overlays keep the whole target - they are already in surface pixels.
    /// A caller that sets a rect also composes its projection at the rect's
    /// aspect, not the target's.
    pub fn set_scene_viewport(&self, rect: Option<(u32, u32, u32, u32)>) {
        self.scene_viewport
            .set(rect.map(|r| self.layout_rect_to_target(r)));
    }

    /// The 2D stage rect when the [`scene viewport`](Self::set_scene_viewport)
    /// is widened past it (widescreen, `legaia_engine_camera::widescreen`):
    /// the screen primitives stay in this centred 4:3 column, and an
    /// untextured full-display quad (a fade, a wash, a tint) stretches to the
    /// widened rect's edges
    /// (`legaia_render_kernels::screen_prim::build_geometry_widened`).
    /// `None`, or a rect as wide as the scene viewport, draws them as
    /// before.
    pub fn set_stage_viewport(&self, rect: Option<(u32, u32, u32, u32)>) {
        self.stage_viewport
            .set(rect.map(|r| self.layout_rect_to_target(r)));
    }

    /// The width of the display this frame's screen primitives are authored
    /// in: `320`, the stage (the default), or `640`, the slot machine's
    /// hi-res mode (`legaia_engine_screens::minigame_hud::display_width`),
    /// which a PSX-mode host draws on a `640 x 240` native target. The
    /// primitive pass maps that width across the target, and the target is
    /// presented at the display's own 4:3, its pixels half as wide.
    pub fn set_screen_display_width(&self, w: u32) {
        self.screen_display_w.set(w.max(1));
    }

    /// [`Self::set_screen_display_width`]'s width.
    pub fn screen_display_width(&self) -> u32 {
        self.screen_display_w.get()
    }

    /// The height of the display this frame's screen primitives are
    /// authored in: `240`, or `480`, the boot logo pass's 640x480 display
    /// (`FUN_8001DAF8(0x400)`), which a PSX-mode host draws on a `640 x 480`
    /// native target with the width at `640`. The primitive pass maps that
    /// height down the target.
    pub fn set_screen_display_height(&self, h: u32) {
        self.screen_display_h.set(h.max(1));
    }

    /// [`Self::set_screen_display_height`]'s height.
    pub fn screen_display_height(&self) -> u32 {
        self.screen_display_h.get()
    }

    /// The scene stage's width in stage pixels as the scene-lights block
    /// stages it (`psx_stage_w` in the mesh shaders): the 240-line display at
    /// the [scene viewport](Self::set_scene_viewport)'s ratio when that is
    /// wider than 4:3 (widescreen, horizontal-plus: the same pixel scale,
    /// more of them), `0` for the PSX screen's own `320` otherwise. PSX mode
    /// snaps every corner to this grid and rebuilds a primitive's UVs and
    /// colours from corners on it, so on a widened native target it must be
    /// the target's own pixel width.
    pub(crate) fn psx_stage_width(&self) -> f32 {
        legaia_render_kernels::prim_near_reject::psx_stage_width(self.drawn_scene_viewport())
    }

    /// The [scene viewport](Self::set_scene_viewport) the 3D pass draws in:
    /// the one set, when it lies inside the target.
    pub(crate) fn drawn_scene_viewport(&self) -> Option<(u32, u32, u32, u32)> {
        let (full_w, full_h) = self.target_size();
        self.scene_viewport
            .get()
            .filter(|&(x, y, w, h)| w > 0 && h > 0 && x + w <= full_w && y + h <= full_h)
    }

    /// How many times wider than the stage the scene viewport is (`1.0`
    /// without widescreen).
    pub fn screen_widen(&self) -> f32 {
        match (self.scene_viewport.get(), self.stage_viewport.get()) {
            (Some((_, _, sw, _)), Some((_, _, tw, _))) if sw > tw && tw > 0 => {
                sw as f32 / tw as f32
            }
            _ => 1.0,
        }
    }

    /// Read the current semi-transparency-blend flag.
    pub fn semi_blend(&self) -> bool {
        self.semi_blend.get()
    }

    /// Toggle the opt-in **dynamic-lighting enhancement** on the VRAM /
    /// colour mesh passes. Off by default, and OFF IS RETAIL: the field
    /// path has no runtime light source (shading is baked into the TMD
    /// colour words - see [`crate::psx_light`]), so the disabled path is
    /// pixel-identical to the faithful render and the parity oracles are
    /// unaffected.
    ///
    /// Toggle the **enhanced-lighting** enhancement (NON-RETAIL; default
    /// off, and off is the faithful baked-shading render, pixel-identical).
    /// When on, the VRAM / colour mesh shaders shade the baked colours under
    /// the staged [`legaia_render_kernels::scene_lighting::LightingMood`] (ambient floor +
    /// soft key light off the smoothed normals + a screen-centred pool),
    /// add the per-scene point lights ([`Self::set_scene_lights`]), draw
    /// emissive-tagged prims at the mood's emissive gain, and composite the
    /// staged glow sprites ([`Self::set_glow_sprites`]).
    pub fn set_dynamic_lighting(&self, enable: bool) {
        self.dyn_lighting.set(enable);
    }

    /// Read the current dynamic-lighting flag.
    pub fn dynamic_lighting(&self) -> bool {
        self.dyn_lighting.get()
    }

    /// Stage the mood the enhancement lights frames under (see
    /// [`legaia_render_kernels::scene_lighting::LightingMood`] / `TimeOfDay`).
    pub fn set_lighting_mood(&self, mood: legaia_render_kernels::scene_lighting::LightingMood) {
        self.lighting_mood.set(mood);
    }

    /// The staged lighting mood.
    pub fn lighting_mood(&self) -> legaia_render_kernels::scene_lighting::LightingMood {
        self.lighting_mood.get()
    }

    /// Stage this frame's glow sprites (halos + light shafts, world space -
    /// [`legaia_render_kernels::scene_lighting::glow_sprites`]). Drawn additively, depth
    /// tested, after the scene's blend pass, and only while dynamic
    /// lighting is on and a scene camera is registered
    /// ([`Self::set_scene_lights`]). Pass an empty slice to clear.
    pub fn set_glow_sprites(&self, sprites: &[legaia_render_kernels::scene_lighting::GlowSprite]) {
        let mut cur = self.glow_sprites.borrow_mut();
        cur.clear();
        cur.extend_from_slice(sprites);
    }

    /// Toggle the **point lights' shadows** (default on). Shadows only: with
    /// this off the dynamic-lighting enhancement's point lights still shade
    /// the scene, unshadowed, and no shadow-map pass runs - the same meaning
    /// as the browser play page's "Lamp shadows" box. Effective only while
    /// [`Self::set_dynamic_lighting`] is on and the host has staged scene
    /// lights via [`Self::set_scene_lights`]; without both the point-light
    /// uniform stages a zero count, so the faithful path stays
    /// pixel-identical and pays nothing.
    pub fn set_dyn_shadows(&self, enable: bool) {
        self.dyn_shadows.set(enable);
    }

    /// Read the current shadow sub-toggle.
    pub fn dyn_shadows(&self) -> bool {
        self.dyn_shadows.get()
    }

    /// Toggle the **camera-occlusion fade enhancement** (see-through
    /// walls; see [`crate::occlusion_fade`] for the model). Off by
    /// default, and OFF IS RETAIL: scene fragments render exactly as the
    /// faithful path does. When on AND a focus is staged
    /// ([`Self::set_occlusion_focus`]), scene fragments that sit between
    /// the camera and the player - nearer by more than
    /// [`crate::occlusion_fade::OCCL_DEPTH_MARGIN`], within the
    /// screen-space fade circle around the player's projected centre and
    /// above the player's projected feet -
    /// dissolve to a 4x4-Bayer screen-door at
    /// [`crate::occlusion_fade::OCCL_MIN_KEEP`] density, so the character
    /// stays visible behind walls / roofs / props. Pure presentation:
    /// depth writes, the blend pass and the simulation are untouched.
    pub fn set_occlusion_fade(&self, enable: bool) {
        self.occl_fade.set(enable);
    }

    /// Read the current camera-occlusion fade toggle.
    pub fn occlusion_fade(&self) -> bool {
        self.occl_fade.get()
    }

    /// Stage the player's **clip-space position** under this frame's scene
    /// camera (`view_proj * world_pos`, the same matrix the scene draw
    /// MVPs compose against - pre reversed-Z, which only remaps `z` and
    /// leaves the `x/y/w` this consumer reads untouched) together with the
    /// host's **fade strength** (0..1: the eased output of the visibility
    /// gate - the shaders blend the screen-door keep toward the identity by
    /// it, so the fade dissolves in/out instead of popping) and that
    /// camera's **vertical projection scale**
    /// ([`crate::occlusion_fade::view_proj_scale_y`] of the same matrix).
    ///
    /// The scale is what lets the renderer size the fade circle in world
    /// units instead of in screen space, so the opening tracks the
    /// character as the camera pushes in - see
    /// [`crate::occlusion_fade::radius_px`]. The renderer projects the focus
    /// to framebuffer pixels + view depth when staging the per-frame scene
    /// uniform. Call every field frame; stale foci would fade the wrong
    /// screen region, so clear on mode changes
    /// ([`Self::clear_occlusion_focus`]).
    ///
    /// `feet_clip` is the floor point under the character under the same
    /// camera: the fade only reaches fragments above the line through it
    /// (the character's projected feet), so the ground in front of them and
    /// the foot of a wall never dissolve - see
    /// [`crate::occlusion_fade::lift_factor`].
    pub fn set_occlusion_focus(
        &self,
        clip_pos: [f32; 4],
        feet_clip: [f32; 4],
        strength: f32,
        proj_scale_y: f32,
    ) {
        self.occl_focus.set(Some(OcclFocus {
            clip: clip_pos,
            feet_clip,
            strength: strength.clamp(0.0, 1.0),
            proj_scale_y,
        }));
    }

    /// Drop the staged occlusion-fade focus: the fade goes inert (every
    /// fragment keeps) until the next [`Self::set_occlusion_focus`].
    pub fn clear_occlusion_focus(&self) {
        self.occl_focus.set(None);
    }

    /// Stage the occlusion-fade draw watermark for the current frame: the
    /// first `textured` scene draws and the first `color` colour draws are
    /// environment geometry the fade may dissolve; every later slot is an
    /// actor (the player's own halves, NPCs, spawned meshes) and keeps
    /// every fragment. This is what lets [`crate::occlusion_fade::
    /// OCCL_DEPTH_MARGIN`] stay small enough that a wall hugging the
    /// character still opens up - the player mesh is protected by the
    /// watermark, not by depth slack.
    ///
    /// The same watermark keeps SSAO off actor pixels: the pre-pass writes
    /// an actor slot's depth with a zero normal, so the character still
    /// occludes the ground around it but receives no AO itself.
    pub fn set_occlusion_env_draws(&self, textured: usize, color: usize) {
        self.occl_env_counts.set((textured, color));
    }

    /// The watermark [`Self::set_occlusion_env_draws`] staged.
    pub fn occlusion_env_draws(&self) -> (usize, usize) {
        self.occl_env_counts.get()
    }

    /// Stage which **environment** draws the occlusion fade may dissolve this
    /// frame, by their words
    /// ([`crate::occlusion_fade::OCCL_WORD_ENV_FADE`] and its siblings):
    /// `textured[i]` for `Scene::draws[i]`, `color[i]` for
    /// `Scene::color_draws[i]`; a missing entry is solid. `None` (the
    /// default) lets every environment slot below the
    /// [`Self::set_occlusion_env_draws`] watermark fade.
    ///
    /// The field hosts pass the meshes that stand between the eye and the
    /// character (`engine_scene::field_occlusion::FadeDraws`), so a wall
    /// beside or behind the character - inside the fade circle and nearer
    /// the lens than the character, but hiding nothing - stays solid. A slot
    /// left out is still environment to every other pass (SSAO keeps it as
    /// a receiver); it is only exempt from the fade. Held until the next
    /// call.
    pub fn set_occlusion_fade_draws(&self, draws: Option<(Vec<f32>, Vec<f32>)>) {
        *self.occl_fade_draws.borrow_mut() = draws;
    }

    /// Stage the derived per-scene point lights (see
    /// [`crate::scene_lights`]) together with the scene camera's
    /// view-projection for the current frame. The renderer recovers each
    /// scene draw's model matrix as `view_proj^-1 * mvp`, renders one
    /// shadow-map layer per light over the scene's opaque geometry, and
    /// the scene fragment shaders add the shadowed point-light gain on
    /// top of the global dynamic light. At most
    /// [`legaia_render_kernels::scene_lighting::MAX_SCENE_LIGHTS`] lights are consumed.
    ///
    /// Call every frame the lights should apply (the camera moves);
    /// [`Self::clear_scene_lights`] drops them (scene change / non-field
    /// modes).
    pub fn set_scene_lights(
        &self,
        lights: &[legaia_render_kernels::scene_lighting::ScenePointLight],
        view_proj: Mat4,
    ) {
        let mut cur = self.scene_lights.borrow_mut();
        cur.clear();
        cur.extend_from_slice(
            &lights[..lights
                .len()
                .min(legaia_render_kernels::scene_lighting::MAX_SCENE_LIGHTS)],
        );
        self.scene_view_proj.set(Some(view_proj));
    }

    /// Drop the staged scene lights (and the registered camera): the
    /// point-light layer goes inert until the next
    /// [`Self::set_scene_lights`].
    pub fn clear_scene_lights(&self) {
        self.scene_lights.borrow_mut().clear();
        self.scene_view_proj.set(None);
    }

    /// Number of currently staged scene lights (for HUD / logs).
    pub fn scene_light_count(&self) -> usize {
        self.scene_lights.borrow().len()
    }

    /// The `MeshUniforms.light_dir` word for the current frame:
    /// `[key_x, key_y, key_z, enable]` of the staged mood. Zero `w` = the
    /// identity (default off) path.
    pub(super) fn dyn_light_dir_uniform(&self) -> [f32; 4] {
        self.lighting_mood.get().uniforms(self.dyn_lighting.get())[0]
    }

    /// The `MeshUniforms.light_color` word: `[key_r, key_g, key_b, pool]`
    /// of the staged mood. Only read by the shader when the enable is set.
    pub(super) fn dyn_light_color_uniform(&self) -> [f32; 4] {
        self.lighting_mood.get().uniforms(true)[1]
    }

    /// Set the GP0(0xE2) "Texture Window setting" register state used by
    /// the VRAM-mesh fragment shader. Values are in 8-pixel steps
    /// (0..=31): `mask` selects which texel-coordinate bits get forced
    /// from `offset` (the standard PSX wrap-window mechanic). All-zero
    /// (the default) is a no-op - texel coords pass through unchanged.
    ///
    /// Retail Legaia leaves this register at zero almost everywhere; a
    /// handful of effect / scene-init scripts in the move-VM extension
    /// table touch it. Exposed primarily so that future work driving the
    /// runtime LoadImage / DMA-to-VRAM trace can replay the register
    /// state faithfully.
    pub fn set_texture_window(&self, mask_x: u8, mask_y: u8, off_x: u8, off_y: u8) {
        self.tex_window.set([
            (mask_x as u32) & 0x1F,
            (mask_y as u32) & 0x1F,
            (off_x as u32) & 0x1F,
            (off_y as u32) & 0x1F,
        ]);
    }

    /// Stage the object-effect clip ([`DrawClip`]) of each draw of the next
    /// scene render: `textured[i]` for `Scene::draws[i]`, `color[i]` for
    /// `Scene::color_draws[i]`; a missing or `None` entry draws unclipped.
    /// Held until the next call.
    pub fn set_draw_clips(&self, textured: Vec<Option<DrawClip>>, color: Vec<Option<DrawClip>>) {
        *self.draw_clips.borrow_mut() = (textured, color);
    }

    /// Draw every primitive of the next scene render in retail's field
    /// painter order: at the depth of its ordering-table link
    /// (`DRAW_ORDER_*`, per draw by [`Self::set_draw_order`]) rather than per
    /// pixel. Takes effect only in PSX mode; a clean frame keeps per-pixel
    /// depth, since a primitive's single depth pops as the camera turns.
    /// Held until the next call.
    pub fn set_field_prim_order(&self, on: bool) {
        self.field_prim_order.set(on);
    }

    /// Whether the next scene render draws by link: the order
    /// [`Self::set_field_prim_order`] asked for, under PSX mode (the gate
    /// the per-draw `DRAW_ORDER_*` words are staged under).
    pub fn prim_link_order_active(&self) -> bool {
        self.field_prim_order.get() && self.psx_mode.get()
    }

    /// Stage each draw's `DRAW_ORDER_*` word for
    /// [`Self::set_field_prim_order`]: `textured[i]` for `Scene::draws[i]`,
    /// `color[i]` for `Scene::color_draws[i]`; a missing entry is `0`, the
    /// corners' mean. Held until the next call.
    pub fn set_draw_order(&self, textured: Vec<u8>, color: Vec<u8>) {
        *self.draw_order.borrow_mut() = (textured, color);
    }

    /// Draw each ordering-table entry of the next link-ordered scene in
    /// retail's link order: every primitive at its integer entry, and inside
    /// one entry the later-linked first (`AddPrim` prepends), opaque and
    /// semi-transparent alike. Off, primitives sort by their exact mean and
    /// every semi-transparent one draws after the opaque ones of its depth.
    /// Takes effect with [`Self::set_field_prim_order`] under PSX mode, and
    /// needs the entry's `SZ` scale: the near reject's parameters
    /// ([`Self::set_prim_near_reject`]) or a link scale
    /// ([`Self::set_prim_near_reject_linked`]).
    /// Held until the next call.
    pub fn set_link_entries(&self, on: bool) {
        self.link_entries.set(on);
    }

    /// Whether a scene-sorted screen primitive's key carries its place
    /// inside its ordering-table entry on a frame drawn by entry: the whole
    /// part of the key's entry coordinate is the entry, the fraction where
    /// among the entry's links it stands (`0` the first linked, towards `1`
    /// the last). The field stages its fog sheets at the far edge of their
    /// entry and the lead's drop-shadow cells where the lead's own
    /// primitives end, so the blend pass draws a sheet first and a cell
    /// after the primitives linked behind it. Off (a battle, the overworld),
    /// a sorted primitive is its entry's last link, as it was.
    /// Held until the next call.
    pub fn set_overlay_entry_places(&self, on: bool) {
        self.overlay_entry_places.set(on);
    }

    /// Whether the next scene render draws by entry.
    pub fn link_entries_active(&self) -> bool {
        self.link_entries.get() && self.prim_link_order_active() && self.prim_near.get()[1] > 0.0
    }

    /// Stage each draw's place in the frame's link order for
    /// [`Self::set_link_entries`]: draws link in ascending rank, a textured
    /// draw ahead of a colour draw of one rank and an earlier draw ahead of a
    /// later one. A missing entry is `0`. Held until the next call.
    pub fn set_draw_link_rank(&self, textured: Vec<u32>, color: Vec<u32>) {
        *self.draw_link_rank.borrow_mut() = (textured, color);
    }

    /// [`Self::set_draw_link_rank`] from marks, into the last frame's
    /// buffers: `textured.0` draws ranked `fill` but for each `(draw, rank)`
    /// of `textured.1` (a mark past the draws is dropped), the same for
    /// `color`.
    pub fn set_draw_link_rank_marks(
        &self,
        fill: u32,
        textured: (usize, &[(usize, u32)]),
        color: (usize, &[(usize, u32)]),
    ) {
        let mut ranks = self.draw_link_rank.borrow_mut();
        let (t, c) = &mut *ranks;
        for (v, (n, marks)) in [(t, textured), (c, color)] {
            v.clear();
            v.resize(n, fill);
            for &(i, rank) in marks {
                if let Some(slot) = v.get_mut(i) {
                    *slot = rank;
                }
            }
        }
    }

    /// Stage the number of primitives linked ahead of each draw of `scene`
    /// (textured, colour) and the frame's total, when it draws by entry:
    /// the render's one reckoning of it, which [`Self::link_bases`] then
    /// reads for every pass of the scene. Reuses the last scene's buffers.
    pub(super) fn stage_link_bases(&self, scene: &crate::Scene<'_>) {
        let mut cache = self.link_bases.borrow_mut();
        let (order, slot) = &mut *cache;
        if !self.link_entries_active() {
            *slot = None;
            return;
        }
        let ranks = self.draw_link_rank.borrow();
        let rank = |v: &[u32], i: usize| v.get(i).copied().unwrap_or(0);
        order.clear();
        order.extend(
            scene
                .draws
                .iter()
                .enumerate()
                .map(|(i, d)| (rank(&ranks.0, i), false, i, d.mesh.prim_count))
                .chain(
                    scene
                        .color_draws
                        .iter()
                        .enumerate()
                        .map(|(i, d)| (rank(&ranks.1, i), true, i, d.mesh.prim_count)),
                ),
        );
        order.sort_unstable();
        let out = slot.get_or_insert_with(|| LinkBases {
            textured: Vec::new(),
            color: Vec::new(),
            total: 0,
        });
        out.textured.clear();
        out.textured.resize(scene.draws.len(), 0);
        out.color.clear();
        out.color.resize(scene.color_draws.len(), 0);
        out.total = 0;
        for &(_, color, i, n) in order.iter() {
            let slot = if color {
                &mut out.color[i]
            } else {
                &mut out.textured[i]
            };
            *slot = out.total;
            out.total += n;
        }
    }

    /// Where the draws ranked under `below` end inside an ordering-table
    /// entry, as a fraction of the entry: their primitives
    /// ([`Self::set_draw_link_rank`]) over the lists' total. A field's lead
    /// ranks under the effect nodes (`OverworldLinkClass::Player`), so with
    /// `below` their rank this is the place its drop-shadow cells link at,
    /// straight after its body. `None` while the frame does not draw by
    /// entry.
    pub fn link_first_rank_place(
        &self,
        draws: &[crate::SceneDraw<'_>],
        color_draws: &[crate::ColorSceneDraw<'_>],
        below: u32,
    ) -> Option<f32> {
        if !self.link_entries_active() {
            return None;
        }
        let ranks = self.draw_link_rank.borrow();
        let rank = |v: &[u32], i: usize| v.get(i).copied().unwrap_or(0);
        let (mut first, mut total) = (0u32, 0u32);
        for (i, d) in draws.iter().enumerate() {
            total += d.mesh.prim_count;
            if rank(&ranks.0, i) < below {
                first += d.mesh.prim_count;
            }
        }
        for (i, d) in color_draws.iter().enumerate() {
            total += d.mesh.prim_count;
            if rank(&ranks.1, i) < below {
                first += d.mesh.prim_count;
            }
        }
        // A quarter of a link short of the count: behind the last of them
        // (`first - 0.5`) and ahead of the next draw's first (`first + 0.5`),
        // and still that last link's own count when floored.
        (total > 0).then(|| (first as f32 - 0.25).max(0.0) / total as f32)
    }

    /// The scene's link bases [`Self::stage_link_bases`] reckoned, `None`
    /// when it does not draw by entry.
    pub(super) fn link_bases(&self) -> std::cell::Ref<'_, Option<LinkBases>> {
        std::cell::Ref::map(self.link_bases.borrow(), |c| &c.1)
    }

    /// Keep a CPU copy of every mesh uploaded from here on
    /// ([`UploadedVramMesh::cpu_copy`]): the opt-in battle frame cost prices
    /// the triangles a frame draws off them. Off by default; uploads made
    /// before the call keep none.
    pub fn set_keep_cpu_meshes(&self, on: bool) {
        self.keep_cpu_meshes.set(on);
    }

    /// Stage a per-draw NCLIP word for the next scene render: `textured[i]`
    /// for `Scene::draws[i]`, in [`Renderer::set_backface_cull`]'s encoding.
    /// A missing or `None` entry keeps the frame's word. Battle bodies use
    /// it: retail's prim dispatcher culls a body's back faces unless its
    /// colour word carries the double-sided bit, while the battle pass as a
    /// whole stays both-sided. Held until the next call.
    pub fn set_draw_nclip(&self, textured: Vec<Option<u32>>) {
        *self.draw_nclip.borrow_mut() = textured;
    }

    /// [`Self::set_draw_nclip`] for the untextured colour pipeline:
    /// `color[i]` for `Scene::color_draws[i]`. The battle backdrop's
    /// untextured half takes copy A's word there, as its textured half does.
    /// Held until the next call.
    pub fn set_color_draw_nclip(&self, color: Vec<Option<u32>>) {
        *self.color_draw_nclip.borrow_mut() = color;
    }

    /// Read the current `(mask_x, mask_y, off_x, off_y)` texture window
    /// register state, in 8-pixel steps (0..=31). All zero means no-op.
    pub fn texture_window(&self) -> [u32; 4] {
        self.tex_window.get()
    }

    /// Set the full-scene colour grade applied by the field mesh shaders:
    /// each shaded pixel is cross-faded toward the per-channel multiply
    /// `rgb * (gold_r, gold_g, gold_b)` by `strength`. `strength = 0.0`
    /// (the default) leaves the scene untouched; `1.0` is the full tint.
    /// Reproduces the opening prologue's gold/amber grade (the `opdeene`
    /// "It was the Seru." cutscene), which renders the whole 3D scene in
    /// warm amber while the narration text stays white.
    ///
    /// A multiply matches the retail mechanism: the amber is baked into the
    /// drawn gouraud / texture-modulation colour words (measured on-geometry
    /// ratio ≈ `255:240:110`), while backdrop textures draw at neutral
    /// modulation and keep their pre-baked warm texel chroma - which a
    /// multiply preserves and a luminance collapse would flatten.
    pub fn set_color_grade(&self, gold: [f32; 3], strength: f32) {
        self.color_grade
            .set([gold[0], gold[1], gold[2], strength.clamp(0.0, 1.0)]);
    }

    /// Set the GTE **depth cue** the field mesh shaders apply after the
    /// texture-modulation pass - a port of `DPCS` (`cop2 0x780010`), the only
    /// colour op either retail TMD renderer (`FUN_8002735c`, `FUN_80029888`)
    /// executes.
    ///
    /// `far` is the GTE far colour (cr21-23) in `0..1`; `ir0` is the blend
    /// factor (`IR0`, hardware `0..0x1000`) in `0..1`. Each shaded pixel
    /// becomes `c + (far - c) * ir0`, so `ir0 = 0` (the default) is the
    /// identity. Retail sets both per drawn object; an unfogged field scene
    /// passes `ir0 = 0`, which is why a town0c capture shows the baked prim
    /// colours emerging from the GTE's RGB FIFO byte-unchanged.
    pub fn set_depth_cue(&self, far: [f32; 3], ir0: f32) {
        self.depth_cue.set([
            far[0].clamp(0.0, 1.0),
            far[1].clamp(0.0, 1.0),
            far[2].clamp(0.0, 1.0),
            ir0.clamp(0.0, 1.0),
        ]);
    }

    /// Read the current depth cue `(far_r, far_g, far_b, ir0)`.
    pub fn depth_cue(&self) -> [f32; 4] {
        self.depth_cue.get()
    }

    /// Stage the **per-render-node depth-cue pull** as a view-depth `IR0`
    /// ramp: far colour `far` (display `0..1`, written into the
    /// [`Self::set_depth_cue`] far slot) plus a linear ramp that takes each
    /// fragment's projected view depth to
    /// `ir0 = clamp((z - near_z) / (far_z - near_z), 0, 1) * max_ir0`.
    ///
    /// Retail stages the DPCS far colour and `IR0` per render node (`+0x74` /
    /// `+0x78` into GTE cr21-23 / `IR0`, `FUN_8002735C`); the cutscene host
    /// sets a gold far colour with depth-graded `IR0`s across the opening
    /// prologue so far scenery crushes toward gold while near ground keeps
    /// the modulation tint. The ramp reproduces that depth dependence
    /// per-fragment. The constant-`IR0` fog path ([`Self::set_depth_cue`]) is
    /// unaffected when the ramp is cleared.
    pub fn set_depth_cue_ramp(&self, far: [f32; 3], near_z: f32, far_z: f32, max_ir0: f32) {
        let cur = self.depth_cue.get();
        self.depth_cue.set([
            far[0].clamp(0.0, 1.0),
            far[1].clamp(0.0, 1.0),
            far[2].clamp(0.0, 1.0),
            cur[3],
        ]);
        let inv_range = if far_z > near_z {
            1.0 / (far_z - near_z)
        } else {
            0.0
        };
        self.cue_ramp
            .set([near_z, inv_range, max_ir0.clamp(0.0, 1.0), 1.0]);
    }

    /// Disable the view-depth `IR0` ramp (the default): the shaders fall back
    /// to the constant `IR0` staged by [`Self::set_depth_cue`], which is `0`
    /// (identity) unless a fog op set it.
    pub fn clear_depth_cue_ramp(&self) {
        self.cue_ramp.set([0.0, 0.0, 0.0, 0.0]);
    }

    /// Read the current cue ramp `(near_z, inv_range, max_ir0, enable)`.
    pub fn depth_cue_ramp(&self) -> [f32; 4] {
        self.cue_ramp.get()
    }

    /// Enable/disable the prologue **palette-collapse grade** - the retail
    /// gold-prologue mechanism at its true altitude. A live capture of the
    /// retail opening (recomp VRAM peek vs the disc TIMs) shows the scene's
    /// uploaded CLUT rows rewritten entry-for-entry to
    /// `L = max(r, g, b) -> (L, max(L-1, 0), L >> 1)` (5-bit, STP kept, zero
    /// mismatches across the graded rows), every resident TMD colour word
    /// rewritten by the prologue's two `4C E6` HSV ops to
    /// `(V, V*246 >> 8, V*112 >> 8)`, `V = min(max, 0xF8) - 30` (a retail
    /// `opdeene` state holds every resident word on that curve), with
    /// runtime-emitted neutral `0x80` words untouched, and **no** render node
    /// carrying a DPCS `IR0` (node `+0x78` holds `0` all prologue). When
    /// `enable` is on the mesh shaders apply exactly that: the texel law +
    /// packet collapse (the `4C E6` sepia rewrite,
    /// `psx_light::prologue_sepia_word`),
    /// a global screen `tint` multiply (the op `0x4C 0x12` fade), and an
    /// inert view-depth cue ramp. When off (the default) every path is
    /// bit-identical to the multiply-grade render.
    pub fn set_palette_grade(&self, tint: [f32; 3], enable: bool) {
        self.palette_grade.set([
            tint[0].max(0.0),
            tint[1].max(0.0),
            tint[2].max(0.0),
            if enable { 1.0 } else { 0.0 },
        ]);
    }

    /// Read the current palette grade `(tint_r, tint_g, tint_b, enable)`.
    pub fn palette_grade(&self) -> [f32; 4] {
        self.palette_grade.get()
    }

    /// Enable/disable the shader-side backface cull on the VRAM / colour
    /// mesh passes - the port of retail's GTE **NCLIP** screen-winding
    /// rejection (`FUN_8002735c` skips a prim whose projected winding is
    /// negative). The engine's rasterizer pipelines draw both sides
    /// (`cull_mode: None`) because winding parity differs per render frame
    /// (battle composes a per-model Y-flip, field a camera-side one), so
    /// this is a per-fragment discard keyed off `front_facing` instead:
    /// mode `1` discards back-facing fragments, `2` front-facing (pick the
    /// one that matches the active frame's parity), `0` (default) draws
    /// both sides.
    ///
    /// Without it a camera placed *inside* a closed mesh shell renders the
    /// shell's near wall over the whole scene - the opdeene prologue's
    /// crater-rim tableau shot sits inside the cave-wall backdrop mesh, and
    /// retail's NCLIP is what makes the near wall invisible.
    pub fn set_backface_cull(&self, mode: u32) {
        self.backface_cull.set(mode.min(2) as f32);
    }

    /// Bend every scene draw's vertices down the screen by the overworld
    /// curvature table (`FUN_800271A8`, `OVERWORLD_CURVE_WGSL`): retail's
    /// overworld prim leaves add the depth-indexed entry to each vertex's
    /// `SY`, so the continent falls away over the horizon. `sz_scale` is the
    /// frame's `clip.w`-to-`SZ` factor
    /// (`legaia_engine_field::camera_frame::frame_curve_scale`); `0.0`
    /// (the default) is the identity, which every scene but the kingdom
    /// overworld (retail's overworld bit `_DAT_1F800394 & 1`) keeps.
    pub fn set_overworld_curvature(&self, sz_scale: f32) {
        self.overworld_curve.set(sz_scale.max(0.0));
    }

    /// Offset every scene draw by the curvature table's build offset, in
    /// PSX stage rows (negative is up the screen). Retail's table carries
    /// the `OFY` it was built under less `120` on every entry: `0` from a
    /// scene load, `-6` once the map display has rebuilt it
    /// (`legaia_engine_core::world::World::overworld_curve_bias`). It
    /// applies whatever the curvature scale is - the map display's flat
    /// table is the offset alone. `0.0` (the default) is the identity.
    pub fn set_overworld_curve_bias(&self, rows: f32) {
        self.overworld_curve_bias.set(rows);
    }

    /// Arm retail's per-primitive near reject for the scene pass
    /// ([`legaia_render_kernels::prim_near_reject`]): `Some((sz_per_w,
    /// ot_shift))` drops every textured / colour mesh primitive whose mean
    /// corner `SZ` (the frame's clip `w` times `sz_per_w`) falls under
    /// `0x10 << ot_shift`; `None` (the default) never rejects. Hosts arm it
    /// under the retail field and battle cameras and leave it off for
    /// cameras retail never had (the debug orbit) and for the viewers.
    ///
    /// `span_h` arms the GPU's polygon-size limit on top
    /// ([`legaia_render_kernels::prim_near_reject::gpu_span_rejected`]).
    pub fn set_prim_near_reject(&self, cut: Option<(f32, u32)>, span_h: Option<f32>) {
        self.set_prim_near_reject_linked(cut, span_h, None, Default::default());
    }

    /// [`Self::set_prim_near_reject`], with the `(sz_per_w, ot_shift)` a
    /// frame that links by entry ([`Self::set_link_entries`]) keys on when
    /// it runs no near reject (`link`, the overworld's
    /// `camera_frame::prim_link_scale`;
    /// [`legaia_render_kernels::prim_near_reject::shader_params_linked`]).
    /// `reach`: the oversize primitives a frame that shows more than
    /// retail's picture keeps
    /// ([`legaia_render_kernels::prim_near_reject::keep_long`]).
    pub fn set_prim_near_reject_linked(
        &self,
        cut: Option<(f32, u32)>,
        span_h: Option<f32>,
        link: Option<(f32, u32)>,
        reach: legaia_render_kernels::prim_near_reject::LongReach,
    ) {
        use legaia_render_kernels::prim_near_reject as pnr;
        let params = pnr::shader_params_linked(cut, span_h, link);
        self.prim_near.set(pnr::keep_long(params, reach));
    }

    /// The GTE's register limits under PSX mode
    /// ([`legaia_render_kernels::prim_near_reject::gte_saturated_clip`]):
    /// `Some((sz_per_w, h))` moves a corner whose eye-space X / Y or depth
    /// passes the GTE's `IR` / `SZ` saturation to where `RTPS` wrote it;
    /// `None` (the default) leaves every corner where it projects. Read only
    /// while PSX mode is on.
    pub fn set_gte_saturation(&self, gte: Option<(f32, f32)>) {
        self.gte_sat
            .set(legaia_render_kernels::prim_near_reject::gte_saturation_params(gte));
    }

    /// The frame's camera in the GTE's own words, for a PSX-mode frame under
    /// [`Self::set_gte_saturation`]: each draw's clip matrix is then staged
    /// with the whole registers retail loads for it
    /// ([`legaia_render_kernels::gte::GteDrawCamera`]). `None` (the default)
    /// leaves the vertex stage to floor the host's `f32` matrix.
    pub fn set_gte_camera(&self, cam: Option<legaia_render_kernels::gte::GteDrawCamera>) {
        self.gte_camera.set(cam);
    }

    /// [`Self::set_gte_camera`]'s words while PSX mode draws through them.
    pub(super) fn active_gte_camera(&self) -> Option<legaia_render_kernels::gte::GteDrawCamera> {
        self.gte_camera
            .get()
            .filter(|_| self.psx_mode.get() && self.gte_sat.get()[0] > 0.0)
    }

    /// The field ground's depth rule: `None` (the default) draws a bucketed
    /// ground cell at its retail ordering-table bucket - the far slice, or
    /// two buckets behind its farthest corner; `Some(drop)` depth-tests a
    /// far-bucket cell (flat or sloped) and a flat sorted cell as the level
    /// plane `drop` units beyond the cell's corner farthest from the eye,
    /// along each pixel's ray (`legaia_engine_scene::field_ground::
    /// dropped_floor_w` / `dropped_floor_ref`), and leaves a sloped sorted
    /// cell at its own depth. Hosts pass
    /// `legaia_engine_world_views::field_view_window::field_ground_drop`.
    pub fn set_field_ground_drop(&self, drop: Option<f32>) {
        self.ground_drop
            .set([drop.filter(|d| *d > 0.0).unwrap_or(0.0), 0.0, 0.0, 0.0]);
    }

    /// Read the current colour grade `(gold_r, gold_g, gold_b, strength)`.
    pub fn color_grade(&self) -> [f32; 4] {
        self.color_grade.get()
    }

    /// Give the window's surface back: Android destroys the native window
    /// whenever the app leaves the screen, and everything made from it has to
    /// be gone first. The device and every upload stay; [`Self::render`]
    /// presents nothing until [`Self::attach_surface`].
    pub fn release_surface(&mut self) {
        self.surface = super::window_surface::WindowSurface::none();
    }

    /// Present to `window` again after [`Self::release_surface`], at its size
    /// now. No upload is repeated.
    pub fn attach_surface<W>(
        &mut self,
        window: std::sync::Arc<W>,
        width: u32,
        height: u32,
    ) -> anyhow::Result<()>
    where
        W: wgpu::WindowHandle + wgpu::rwh::HasDisplayHandle + 'static,
    {
        let make = super::window_surface::make_surface(window);
        let surface = make(&self.instance)?;
        self.surface = super::window_surface::WindowSurface::new(surface, make);
        self.resize(width, height);
        Ok(())
    }

    /// How much of the building of the game's render pipelines is done, of
    /// how much, each counted by about how long it takes: a host whose
    /// renderer builds them ahead ([`Renderer::new`]) can show a loading
    /// screen until the two are equal instead of waiting in a draw.
    pub fn pipelines_built(&self) -> (usize, usize) {
        self.pipe_keeper.built(PipelineTier::Battle)
    }

    /// [`Self::pipelines_built`] counting only the pipelines of `tier` and
    /// the tiers before it ([`PipelineTier`]), which the warm-up builds
    /// first.
    pub fn pipelines_built_for(&self, tier: PipelineTier) -> (usize, usize) {
        self.pipe_keeper.built(tier)
    }

    /// What a process of its own needs to be told to fill the pipeline cache
    /// for the game's window ([`Renderer::prepare_pipelines`]), or `None`
    /// with nothing to do: this program has filled it for this screen format
    /// and driver before, or there is no cache to fill (no directory named,
    /// not Vulkan).
    pub fn pipeline_needs(&self) -> Option<String> {
        self.pipe_keeper.needs()
    }

    /// The pixel size a [`TextOverlay`]'s draw rectangles are laid out in:
    /// [`Self::surface_size`].
    pub fn overlay_size(&self) -> (u32, u32) {
        self.surface_size()
    }

    /// The window is minimised: [`Self::render`] draws nothing until it is back.
    pub fn set_hidden(&self, hidden: bool) {
        self.hidden.set(hidden);
    }

    /// Draw the frames from here on into a target nobody sees, leaving the
    /// window's picture as it is; `false` goes back to the window. A driver
    /// that compiles at a pipeline's first draw does that work in one, behind
    /// a host's loading picture.
    pub fn set_unseen(&self, unseen: bool) {
        self.unseen.set(unseen);
    }

    /// How long [`Self::render`] has waited on the display and the graphics
    /// card since the last call: the swapchain's acquire and present, where
    /// a frame blocks when the card is behind. The rest of a frame's time is
    /// the host's own. Always zero in a browser, whose frames never block.
    pub fn take_wait(&self) -> std::time::Duration {
        self.wait.take()
    }

    /// How many pictures are queued ahead of the display (two until this is
    /// called). With one, a press is shown a refresh sooner, and a frame
    /// whose own time and the graphics card's do not fit one refresh together
    /// misses it; two let them overlap. A driver that insists on more gives
    /// more. The surface is configured anew when the next picture is asked
    /// for, with none held, and while the game runs not before the pipelines
    /// built ahead are done ([`Self::warming_up`]).
    pub fn set_frame_latency(&mut self, pictures: u32) {
        let pictures = super::construct::fixed_frame_latency().unwrap_or(pictures);
        if self.config.desired_maximum_frame_latency != pictures {
            self.config.desired_maximum_frame_latency = pictures;
            self.latency_due.set(true);
        }
    }

    /// Whether pipelines are being built ahead now, those no loading screen
    /// counts among them.
    pub fn warming_up(&self) -> bool {
        self.pipe_keeper.warming()
    }

    /// Wait until the graphics card has done everything handed to it, a tenth
    /// of a second at most. Before [`Self::begin_frame`] with one picture
    /// queued this costs nothing: that wait ends later.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn finish_frame(&self) {
        self.waiting(|| {
            let _ = self.device.poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(std::time::Duration::from_millis(100)),
            });
        });
    }

    /// Run `f`, its time counted as waiting ([`Self::take_wait`]).
    pub(super) fn waiting<T>(&self, f: impl FnOnce() -> T) -> T {
        #[cfg(target_arch = "wasm32")]
        return f();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let began = std::time::Instant::now();
            let out = f();
            self.wait.set(self.wait.get() + began.elapsed());
            out
        }
    }

    /// Hand `work` to the graphics card (`pipes::frame_lock`).
    pub(super) fn submit(&self, work: impl IntoIterator<Item = wgpu::CommandBuffer>) {
        let _driver = pipes::frame_lock();
        self.queue.submit(work);
    }

    /// The graphics adapter, its backend and its driver.
    pub fn adapter_line(&self) -> &str {
        &self.adapter_line
    }

    /// Whether there is a surface to present to.
    pub fn has_surface(&self) -> bool {
        self.surface.is_some()
    }

    /// Configure the window's surface as [`Self::config`] says, if there is
    /// one.
    pub(super) fn configure_surface(&self) {
        self.latency_due.set(false);
        self.surface
            .configure(&self.instance, &self.device, &self.config);
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width.max(1);
        self.config.height = height.max(1);
        self.configure_surface();
        let (w, h) = self.target_size();
        self.depth_view = create_depth_view(&self.device, w, h);
    }

    /// The size the hosts lay a frame out in: the surface's, the layout's
    /// while one is set ([`Self::set_layout_size`]), or the native target's
    /// ([`Self::set_native_resolution`]) - the 2D stage then sits at scale 1
    /// and the window only magnifies the frame. The window's own size is
    /// [`Self::presented_size`].
    pub fn surface_size(&self) -> (u32, u32) {
        self.layout_override().unwrap_or_else(|| self.target_size())
    }
}

/// [`Renderer::screen_overlay_sorted_staging`]: the scene-sorted primitives in
/// draw order, and each with its index among them as staged.
pub(super) type SortedStaging = (
    Vec<legaia_render_kernels::screen_prim::ScreenPrim>,
    Vec<(usize, legaia_render_kernels::screen_prim::ScreenPrim)>,
);

/// One scene-sorted screen primitive of [`Renderer::screen_overlay_sorted`].
#[derive(Debug, Clone)]
pub(super) struct SortedOverlay {
    /// Its blend-list key (`psx_blend::snap_depth_key` of the scene key).
    pub key: f32,
    /// The scene key itself, in view depth: on a frame whose overlays carry
    /// their place inside an entry ([`Renderer::set_overlay_entry_places`])
    /// the whole part of its entry coordinate is the entry and the fraction
    /// the place.
    pub scene_key: f32,
    /// Its span of [`Renderer::screen_overlay_runs`].
    pub runs: std::ops::Range<usize>,
    /// Its quad's triangles when it stages as one quad
    /// (`screen_prim::run_tris`); `None` draws it unmerged.
    pub tris: Option<legaia_render_kernels::screen_prim::QuadTris>,
    /// It samples no texture: such quads merge whether or not they overlap.
    pub untextured: bool,
    /// Its index in the under list's scene-sorted primitives, the order a
    /// frame with no blend pass draws them in.
    pub source: usize,
}
