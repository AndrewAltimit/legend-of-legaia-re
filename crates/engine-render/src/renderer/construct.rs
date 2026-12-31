//! The [`Renderer`] constructor. [`Renderer::new_async`] is the ordered list
//! of what a renderer is built from; each line is one builder in the
//! submodule of its resource family, returning the pieces the renderer
//! keeps and the ones a later builder needs.
//!
//! The order is the order the wgpu objects are created in, and a builder
//! takes what an earlier one made by reference, so a new resource goes in at
//! its place in the list.

use super::*;

mod blend;
mod lighting;
mod mesh;
mod quad;
mod scene;
mod screen_overlay;
#[cfg(test)]
pub(crate) use screen_overlay::overlay_attributes;
mod surface;
mod text;

pub(in crate::renderer) use mesh::{vram_vertex_attributes, vram_vertex_layout};
pub(in crate::renderer) use scene::{color_mesh_vertex_attributes, color_mesh_vertex_layout};
#[cfg(feature = "dlss")]
pub(in crate::renderer) use surface::{SurfaceParts, configure_surface};
pub(in crate::renderer) use surface::{device_descriptor, fixed_frame_latency, power_preference};

/// Builds a static-offset uniform bind group: a one-entry `BindGroupLayout`,
/// a `create_buffer_init` buffer, and the matching one-entry bind group.
/// Shared by the quad (`uniforms_*`) and mesh (`mesh_uniforms_*`) setups,
/// which are identical apart from the label, shader `visibility`, and the
/// buffer `contents`. Labels reproduce the original `"{base} bgl"` /
/// `"{base}"` / `"{base} bg"` naming exactly. The dynamic-offset
/// `scene_uniforms` bind group is deliberately NOT built here (different BGL:
/// `has_dynamic_offset: true` + a non-None `min_binding_size`).
fn make_uniform_bind_group(
    device: &wgpu::Device,
    label: &str,
    contents: &[u8],
    visibility: wgpu::ShaderStages,
) -> (wgpu::BindGroupLayout, wgpu::Buffer, wgpu::BindGroup) {
    let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(&format!("{label} bgl")),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(&format!("{label} bg")),
        layout: &bgl,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buf.as_entire_binding(),
        }],
    });
    (bgl, buf, bg)
}

/// Whether a texel of `format` is four 8-bit channels, which is what
/// [`Renderer::capture_rgba`] reads back.
pub(crate) fn reads_as_bytes(format: wgpu::TextureFormat) -> bool {
    use wgpu::TextureFormat as F;
    matches!(format.remove_srgb_suffix(), F::Bgra8Unorm | F::Rgba8Unorm)
}

/// Pick the swapchain format to configure, and the format the frame is
/// *viewed* (and so rendered) as.
///
/// The shaders emit **PSX framebuffer values**, not linear light. The final
/// stage of every 3D shader is [`psx_dither`](crate::psx_dither), which
/// quantises each channel to 5 bits and expands it back with
/// `(c5 << 3) | (c5 >> 2)` - exactly the 8-bit value the console clocks out to
/// the display. Those values are already display-referred, so the attachment
/// must not re-encode them: an sRGB view treats the shader's output as linear
/// and applies the linear->sRGB transfer on store, which lifts every midtone
/// (a 5-bit `16`, retail byte `132`, would present as `192`) and rounds the
/// 5-bit quantisation the dither exists to model straight back out. It also
/// forces the PSX semi-transparency blends ([`psx_blend`](crate::psx_blend))
/// to happen in linear space, where retail blends the raw 5-bit values.
///
/// So the frame is always viewed as UNORM: what a shader writes is what the
/// display gets. The two formats differ only when the surface offers nothing
/// but sRGB formats, in which case the sRGB surface texture is viewed as its
/// UNORM twin (declared in `view_formats`).
///
/// An 8-bit format wins wherever it stands in the list. A driver on a
/// high-dynamic-range desktop can list `Rgba16Float` or `Rgb10a2Unorm` first,
/// and a frame drawn through one cannot be read back as the four bytes a
/// texel the captures (a fight's opening, a scene crossing) work on.
pub(crate) fn choose_surface_format(
    formats: &[wgpu::TextureFormat],
) -> (wgpu::TextureFormat, wgpu::TextureFormat) {
    let first = |wanted: fn(wgpu::TextureFormat) -> bool| {
        let mut offered = formats.iter().copied();
        offered.find(|&f| wanted(f))
    };
    let format = first(|f| reads_as_bytes(f) && !f.is_srgb())
        .or_else(|| first(reads_as_bytes))
        .or_else(|| first(|f| !f.is_srgb()))
        .unwrap_or(formats[0]);
    (format, format.remove_srgb_suffix())
}

impl Renderer {
    /// Constructs a renderer attached to a winit-style window. Caller passes
    /// an `Arc<Window>` so the Surface can outlive the borrow.
    ///
    /// The pipelines are built ahead on a background thread, in the order
    /// declared below, while the caller goes on; a draw waits only for the
    /// pipelines it uses ([`super::pipes`]).
    pub fn new<W>(window: Arc<W>, width: u32, height: u32) -> Result<Self>
    where
        W: wgpu::WindowHandle + wgpu::rwh::HasDisplayHandle + 'static,
    {
        Self::new_with(window, width, height, true)
    }

    /// [`Self::new`] for a window that draws few of the pipelines (the
    /// launcher's text): with `warm_pipelines` off none is built ahead, each
    /// is built by its first draw.
    pub fn new_with<W>(
        window: Arc<W>,
        width: u32,
        height: u32,
        warm_pipelines: bool,
    ) -> Result<Self>
    where
        W: wgpu::WindowHandle + wgpu::rwh::HasDisplayHandle + 'static,
    {
        pollster::block_on(Self::new_async(window, width, height, warm_pipelines))
    }

    async fn new_async<W>(
        window: Arc<W>,
        width: u32,
        height: u32,
        warm_pipelines: bool,
    ) -> Result<Self>
    where
        W: wgpu::WindowHandle + wgpu::rwh::HasDisplayHandle + 'static,
    {
        let parts = surface::open_surface(window, width, height).await?;
        Ok(Self::from_parts(parts, warm_pipelines))
    }

    /// Fill the pipeline cache with no window: build every pipeline the game
    /// draws with ahead, on the graphics card and for the screen format a
    /// window's [`Self::pipeline_needs`] named, telling `progress` how much
    /// is done of how much ([`Self::pipelines_built`]) until it answers
    /// `false`: the pipeline being built is then finished, what there is kept
    /// and the rest left. Returns whether all were built: none are on another
    /// graphics card than the window's.
    ///
    /// Runs while the launcher waits for *Play*, on a thread of its own: in a
    /// process of its own too on a computer, because beside the launcher's
    /// window it would hold up a resize for as long as one pipeline compiles
    /// (`pipes::driver_lock`).
    pub fn prepare_pipelines(
        needs: &str,
        mut progress: impl FnMut(usize, usize) -> bool,
    ) -> Result<bool> {
        crate::profile::background_thread();
        let (format, adapter) = pipes::split_needs(needs).context("unknown screen format")?;
        let parts = pollster::block_on(surface::open_offscreen(format))?;
        if !adapter.is_empty() && parts.adapter_line != adapter {
            log::info!("pipelines: {} is not {adapter}", parts.adapter_line);
            return Ok(false);
        }
        let r = Self::from_parts(parts, true);
        loop {
            let (built, total) = r.pipelines_built_for(PipelineTier::OtherLook);
            let go_on = progress(built, total);
            if built >= total {
                return Ok(true);
            }
            if !go_on {
                return Ok(false);
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    /// [`Self::prepare_pipelines`] on this machine's own card at the usual
    /// screen format, and the pipelines no player's start builds ahead too
    /// (an instrument's picture mode, the viewers). A run of many windowed
    /// processes starts with it: each would compile what the cache lacks.
    /// Returns how many there are.
    pub fn prepare_every_pipeline() -> Result<usize> {
        let format = wgpu::TextureFormat::Bgra8Unorm;
        let parts = pollster::block_on(surface::open_offscreen(format))?;
        Ok(Self::from_parts(parts, false).pipe_keeper.build_all())
    }

    /// The renderer on an opened device; `warm_pipelines` as in
    /// [`Self::new_with`].
    fn from_parts(parts: surface::SurfaceParts, warm_pipelines: bool) -> Self {
        let surface::SurfaceParts {
            instance,
            adapter_line,
            adapter_info,
            surface,
            device,
            queue,
            config,
            view_format,
            upscaler,
            upscaler_reason,
        } = parts;
        let (width, height) = (config.width, config.height);
        temporal_aa::set_dlss_status(upscaler_reason.clone());
        crate::profile::startup("surface + device");
        let mut pipes = pipes::Pipes::new(&device, &adapter_info);
        // The 2D screens' pipelines are the warm-up's first tier: a host
        // can end its loading screen on them while the 3D ones go on.
        pipes.set_tier(pipes::PipelineTier::Ui);
        // The text pipelines first: the launcher and the game's first frames
        // draw text before any mesh, so the warm-up builds them first.
        let text = text::build_text_overlay(&device, &mut pipes, view_format);
        let quad = quad::build_quad(&device, &mut pipes, view_format);
        pipes.set_tier(pipes::PipelineTier::Scene);

        // Depth convention: **reversed-Z** across every 3D pipeline. The MVP
        // upload sites post-multiply [`reverse_z`] (clip z' = w - z), the pass
        // clears depth to 0.0, and the compare functions below are the
        // mirrored Greater / GreaterEqual. With the Depth32Float attachment
        // this makes depth resolution proportional to view depth (~z * 2^-23)
        // instead of collapsing quadratically toward the far plane, which is
        // what lets sub-unit coplanar-separation nudges (see
        // `legaia_tmd::mesh::coplanar`) hold at every camera distance.

        pipes.set_tier(pipes::PipelineTier::Viewer);
        let flat_mesh = mesh::build_flat_mesh(&device, &mut pipes, view_format, width, height);
        let textured_mesh_pipeline = mesh::build_textured_mesh(
            &device,
            view_format,
            &flat_mesh.uniforms_bgl,
            &quad.bind_group_layout,
            &mut pipes,
        );
        let vram_vertex_layout = mesh::vram_vertex_layout(&mesh::VRAM_VERTEX_ATTRIBUTES);
        let vram_mesh = mesh::build_vram_mesh(
            &device,
            view_format,
            &flat_mesh.uniforms_bgl,
            &vram_vertex_layout,
            &mut pipes,
        );
        let lines =
            mesh::build_wireframe(&device, view_format, &flat_mesh.uniforms_bgl, &mut pipes);

        pipes.set_tier(pipes::PipelineTier::Scene);
        let scene_uniforms = scene::build_scene_uniforms(&device);
        let light_layer = lighting::build_light_layer(&device);
        let shadow_pass =
            lighting::build_shadow_pass(&device, scene_uniforms.offset_alignment, &mut pipes);
        let glow = lighting::build_glow_sprites(&device, &mut pipes, view_format);

        let scene_vram = scene::build_scene_vram_mesh(
            &device,
            view_format,
            &scene_uniforms.bgl,
            &vram_mesh.bgl,
            &light_layer.bgl,
            &vram_vertex_layout,
            &mut pipes,
        );
        pipes.set_tier(pipes::PipelineTier::Viewer);
        let vram_mesh_blend_pipelines = blend::blend_pipelines(
            &mut pipes,
            view_format,
            "legaia vram mesh blend pipeline",
            &vram_mesh.layout,
            &vram_mesh.shader,
            &vram_vertex_layout,
        );
        pipes.set_tier(pipes::PipelineTier::Scene);
        let scene_lines_pipeline = scene::build_scene_wireframe(
            &device,
            view_format,
            &scene_uniforms.bgl,
            &lines.shader,
            &mut pipes,
        );
        let color_mesh = scene::build_scene_color_mesh(
            &device,
            view_format,
            &scene_uniforms.bgl,
            &vram_mesh.bgl,
            &light_layer.bgl,
            &mut pipes,
        );
        // The phone builds one pipeline at a time under a driver guard, so its
        // warm-up leaves out a pass it may never draw.
        if cfg!(target_os = "android") {
            pipes.set_tier(pipes::PipelineTier::Viewer);
        }
        let ssao_pass = super::ssao::SsaoPass::new(
            &device,
            view_format,
            [&scene_uniforms.bgl, &vram_mesh.bgl, &light_layer.bgl],
            &mut pipes,
        );
        pipes.set_tier(pipes::PipelineTier::Battle);
        let stage_links = stage_links::build(
            &device,
            view_format,
            [&scene_uniforms.bgl, &vram_mesh.bgl, &light_layer.bgl],
            &mut pipes,
        );
        pipes.set_tier(pipes::PipelineTier::Ui);
        let overlay =
            screen_overlay::build_screen_overlay(&device, view_format, &vram_mesh.bgl, &mut pipes);
        pipes.set_tier(pipes::PipelineTier::Scene);
        let (viewport_fill_vbuf, viewport_fill_ibuf) = screen_overlay::build_viewport_fill(&device);

        let depth_view = create_depth_view(&device, config.width, config.height);
        let pipe_keeper = pipes.finish(
            &adapter_info,
            view_format,
            &adapter_line,
            warm_pipelines,
            surface.is_some(),
        );
        crate::profile::startup("shaders + layouts (pipelines deferred)");
        Self {
            pipe_keeper,
            fog_volume_pass: std::cell::RefCell::new(None),
            #[cfg(feature = "test-control")]
            presented_copy: Default::default(),
            fog_volume_active: std::cell::Cell::new(false),
            bloom_pass: std::cell::RefCell::new(None),
            bloom_on: std::cell::Cell::new(false),
            temporal: std::cell::RefCell::new(temporal_aa::TemporalState::with_upscaler(
                upscaler,
                upscaler_reason,
            )),
            temporal_frame: std::cell::Cell::new(None),
            post_fx_pass: std::cell::RefCell::new(None),
            field_ripple_rows: std::cell::RefCell::new(None),
            field_ripple_pass: std::cell::RefCell::new(None),
            post_fx: std::cell::Cell::new(post_fx::PostFx::default()),
            display_filter_pass: std::cell::RefCell::new(None),
            display_filter: std::cell::Cell::new(display_filter::DisplayFilter::Off),
            display_filter_whole_steps: std::cell::Cell::new(false),
            texture_filter: std::cell::Cell::new(Default::default()),
            ssao_pass: std::cell::RefCell::new(ssao_pass),
            ssao_on: std::cell::Cell::new(false),
            ssao_camera: std::cell::Cell::new(None),
            ssao_params: std::cell::Cell::new(ssao::SsaoParams::default()),
            ssao_debug: std::cell::Cell::new(false),
            stage_links,
            pcsx_wrap: std::cell::RefCell::new(None),
            stage_key_target: std::cell::RefCell::new(None),
            stage_fx_from: std::cell::Cell::new(None),
            instance,
            adapter_line,
            surface,
            wait: std::cell::Cell::new(std::time::Duration::ZERO),
            latency_due: std::cell::Cell::new(false),
            unseen: std::cell::Cell::new(false),
            hidden: std::cell::Cell::new(false),
            window_overlay: std::cell::RefCell::new(None),
            device,
            queue,
            config,
            view_format,
            pipeline: quad.pipeline,
            scanout_pipeline: quad.scanout_pipeline,
            sampler: quad.sampler,
            bind_group_layout: quad.bind_group_layout,
            uniforms_buf: quad.uniforms_buf,
            uniforms_bg: quad.uniforms_bg,
            mesh_pipeline: flat_mesh.pipeline,
            mesh_uniforms_buf: flat_mesh.uniforms_buf,
            mesh_uniforms_bg: flat_mesh.uniforms_bg,
            textured_mesh_pipeline,
            vram_mesh_pipeline: vram_mesh.pipeline,
            vram_mesh_blend_pipelines,
            vram_bgl: vram_mesh.bgl,
            scene_vram_mesh_pipeline: scene_vram.pipeline,
            scene_vram_mesh_blend_pipelines: scene_vram.blend_pipelines,
            scene_lines_pipeline,
            scene_color_mesh_pipeline: color_mesh.pipeline,
            scene_color_mesh_blend_pipelines: color_mesh.blend_pipelines,
            scene_uniforms_bgl: scene_uniforms.bgl,
            scene_lights_bgl: light_layer.bgl,
            scene_uniforms_bg: std::cell::RefCell::new(scene_uniforms.bg),
            scene_uniforms_buf: std::cell::RefCell::new(scene_uniforms.buf),
            scene_uniforms_capacity: std::cell::Cell::new(scene_uniforms.initial_capacity),
            uniform_offset_alignment: scene_uniforms.offset_alignment,
            lines_pipeline: lines.pipeline,
            text_pipeline: text.pipeline,
            text_blend_pipelines: text.blend_pipelines,
            text_atlas_bgl: text.atlas_bgl,
            text_sampler: text.sampler,
            text_vbuf: std::cell::RefCell::new(text.vbuf),
            text_ibuf: std::cell::RefCell::new(text.ibuf),
            text_vertex_capacity: std::cell::Cell::new(text.initial_quads * 4),
            text_index_capacity: std::cell::Cell::new(text.initial_quads * 6),
            scene_quad_ranges: std::cell::RefCell::new(Vec::new()),
            blend_list: std::cell::RefCell::new(Vec::new()),
            depth_view,
            frame_persist: std::cell::Cell::new(false),
            black_backdrop: std::cell::Cell::new(false),
            frame_ring_keep: std::cell::Cell::new(false),
            frame_ring: std::cell::RefCell::new(Vec::new()),
            frame_persist_depth: std::cell::Cell::new(super::native_target::FRAME_PERSIST_VSYNCS),
            frame_ring_next: std::cell::Cell::new(0),
            native: None,
            psx_texel_rule: std::cell::Cell::new(PsxTexelRule::Gpu),
            keep_cpu_meshes: std::cell::Cell::new(false),
            psx_mode: std::cell::Cell::new(false),
            draw_dither: std::cell::Cell::new(true),
            dither_cut: std::cell::Cell::new(None),
            ground_diag: std::cell::Cell::new(0),
            ui_psx_tint: std::cell::Cell::new(true),
            texel_ties: std::cell::Cell::new(true),
            vram_upload_counter: std::cell::Cell::new(0),
            tex_window: std::cell::Cell::new([0; 4]),
            draw_clips: std::cell::RefCell::new((Vec::new(), Vec::new())),
            draw_nclip: std::cell::RefCell::new(Vec::new()),
            color_draw_nclip: std::cell::RefCell::new(Vec::new()),
            color_grade: std::cell::Cell::new([1.0, 1.0, 1.0, 0.0]),
            depth_cue: std::cell::Cell::new([0.0, 0.0, 0.0, 0.0]),
            cue_ramp: std::cell::Cell::new([0.0, 0.0, 0.0, 0.0]),
            palette_grade: std::cell::Cell::new([0.0, 0.0, 0.0, 0.0]),
            backface_cull: std::cell::Cell::new(0.0),
            overworld_curve: std::cell::Cell::new(0.0),
            overworld_curve_bias: std::cell::Cell::new(0.0),
            prim_near: std::cell::Cell::new([0.0; 4]),
            ground_drop: std::cell::Cell::new([0.0; 4]),
            gte_sat: std::cell::Cell::new([0.0; 4]),
            gte_camera: std::cell::Cell::new(None),
            // Semi-transparency (ABE) blending on by default: retail's GPU
            // always blends ABE prims, so field water / glass / effects should
            // composite in the clean render, not just under LEGAIA_PSX_RENDER.
            semi_blend: std::cell::Cell::new(true),
            scene_viewport: std::cell::Cell::new(None),
            layout: std::cell::Cell::new(None),
            stage_viewport: std::cell::Cell::new(None),
            screen_display_w: std::cell::Cell::new(
                legaia_render_kernels::vram_capture::PSX_SCREEN_WIDTH as u32,
            ),
            screen_display_h: std::cell::Cell::new(
                legaia_render_kernels::vram_capture::PSX_SCREEN_HEIGHT as u32,
            ),
            dyn_lighting: std::cell::Cell::new(false),
            // Shadow sub-toggle defaults ON - it only bites while dynamic
            // lighting is enabled and lights are staged.
            dyn_shadows: std::cell::Cell::new(true),
            lighting_mood: std::cell::Cell::new(
                legaia_render_kernels::scene_lighting::LightingMood::DAY,
            ),
            glow_sprites: std::cell::RefCell::new(Vec::new()),
            // Camera-occlusion fade off by default: parity oracles and every
            // non-play-window consumer stay on the faithful render; the play
            // window opts in explicitly.
            occl_fade: std::cell::Cell::new(false),
            occl_focus: std::cell::Cell::new(None),
            occl_env_counts: std::cell::Cell::new((usize::MAX, usize::MAX)),
            occl_fade_draws: std::cell::RefCell::new(None),
            field_prim_order: std::cell::Cell::new(false),
            draw_order: std::cell::RefCell::new((Vec::new(), Vec::new())),
            link_entries: std::cell::Cell::new(false),
            draw_link_rank: std::cell::RefCell::new((Vec::new(), Vec::new())),
            link_bases: std::cell::RefCell::new((Vec::new(), None)),
            overlay_entry_places: std::cell::Cell::new(false),
            scene_lights: std::cell::RefCell::new(Vec::new()),
            scene_view_proj: std::cell::Cell::new(None),
            scene_lights_buf: light_layer.buf,
            scene_lights_bg: light_layer.bg,
            shadow_layer_views: light_layer.shadow_layer_views,
            shadow_vram_pipeline: shadow_pass.vram_pipeline,
            shadow_color_pipeline: shadow_pass.color_pipeline,
            glow_pipeline: glow.pipeline,
            glow_uniforms_buf: glow.uniforms_buf,
            glow_uniforms_bg: glow.uniforms_bg,
            shadow_uniforms_bgl: shadow_pass.uniforms_bgl,
            shadow_uniforms_buf: std::cell::RefCell::new(shadow_pass.uniforms_buf),
            shadow_uniforms_bg: std::cell::RefCell::new(shadow_pass.uniforms_bg),
            shadow_uniforms_capacity: std::cell::Cell::new(shadow_pass.initial_capacity),
            shadow_scratch: Default::default(),
            mesh_buffers: buffer_pool::BufferPool::new(),
            mesh_rewrite: Default::default(),
            screen_overlay_pipeline: overlay.pipeline,
            screen_overlay_semi_opaque_pipeline: overlay.semi_opaque_pipeline,
            screen_overlay_blend_pipelines: overlay.blend_pipelines,
            screen_overlay_vbuf: std::cell::RefCell::new(overlay.vbuf),
            screen_overlay_ibuf: std::cell::RefCell::new(overlay.ibuf),
            screen_overlay_vcap: std::cell::Cell::new(overlay.initial_quads * 4),
            screen_overlay_icap: std::cell::Cell::new(overlay.initial_quads * 6),
            screen_overlay_runs: std::cell::RefCell::new(Vec::new()),
            screen_overlay_under_runs: std::cell::Cell::new(0),
            screen_overlay_backdrop_runs: std::cell::Cell::new(0),
            screen_overlay_sorted: std::cell::RefCell::new(Vec::new()),
            screen_overlay_sorted_scratch: std::cell::RefCell::default(),
            screen_overlay_sorted_staging: std::cell::RefCell::default(),
            screen_overlay_sorted_drawn: std::cell::Cell::new(false),
            viewport_fill_vbuf,
            viewport_fill_ibuf,
        }
    }
}
