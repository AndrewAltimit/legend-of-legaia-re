//! The display filter (NOT retail): the last pass over the whole presented
//! frame - the 3D, the screen layers, the HUD and the text - which
//! magnifies the finished picture onto the window.
//!
//! [`Renderer::set_display_filter`] picks it
//! ([`legaia_engine_camera::display_filter::DisplayFilter`]):
//!
//! - **Sharp bilinear** - each stage pixel a crisp block with a
//!   one-window-pixel blend at its edges, so a non-integer scale neither
//!   shimmers nor leaves blocks of uneven width. At a whole-step scale it is
//!   the nearest-neighbour present exactly.
//! - **Scanlines** - a beam profile across each of the display's 240 lines,
//!   its width following the line's brightness (a dark line thins, a bright
//!   one fills its gap), normalised to unit area so a flat field keeps its
//!   brightness.
//! - **CRT** - the same beam at full strength, a three-pixel aperture-grille
//!   mask, a slight barrel curvature with rounded corners, a vignette and a
//!   mild glow, worked in linear light (`2.2` gamma in and out). Written for
//!   this port in the spirit of Timothy Lottes' public-domain `crt-lottes`;
//!   no shader source is transcribed.
//! - **LCD** - the stage pixel grid drawn as thin dark gaps.
//!
//! Every filter keys to the display's 240 lines whatever the frame was
//! drawn at, and fades its line structure out on a picture too small to draw
//! it without moire (`legaia_render_kernels::display_filter`, which also
//! holds the uniform block both hosts run on).
//!
//! Where it runs: on the native target the filter replaces the
//! nearest-neighbour magnify ([`Renderer::present_native`]) and fills the
//! window at the frame's aspect (whole steps only under *Pixel-exact
//! scaling*); on a full-resolution frame the frame draws into an offscreen
//! target of the window's size and the filter copies it onto the window.
//! Only [`Renderer::render`] presents through it: every capture
//! ([`Renderer::capture_rgba`], the screenshot key, the retail-compare
//! readback, the framebuffer grab) reads the unfiltered frame.
//!
//! Off, none of this runs and the present is the one it always was. The play
//! page draws the same pass through `site/js/webgl-display-filter.js`, a
//! GLSL transcription held to this one by the `display_filter_parity` test.

use super::*;

pub use legaia_engine_camera::display_filter::DisplayFilter;
pub use legaia_render_kernels::display_filter::{FilterUniforms, filtered_present_rect};

pub(crate) const DISPLAY_FILTER_SHADER_SRC: &str = r#"
struct FilterU {
    // [src_w, src_h, 1 / src_w, 1 / src_h]
    src: vec4<f32>,
    // [out_w, out_h, lines, cols]: the picture rect and the line grid.
    outp: vec4<f32>,
    // [mode, recon, scanout15, sharp_x]
    mode: vec4<f32>,
    // [curvature, mask, scanline strength, glow]
    look: vec4<f32>,
};
@group(0) @binding(0) var<uniform> fu: FilterU;
@group(0) @binding(1) var t_src: texture_2d<f32>;
@group(0) @binding(2) var s_src: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// One triangle over the viewport (the picture rect); uv runs 0..1 over it,
// top-left origin.
@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VOut {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    var out: VOut;
    out.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    out.uv = vec2<f32>(x, y);
    return out;
}

// PSX mode's 15-bit scanout (`fs_scanout15`), when the frame is read so.
fn scan15(c: vec3<f32>) -> vec3<f32> {
    let c5 = floor(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0 / 8.0 + 0.001);
    let q = (c5 * 8.0 + floor(c5 / 4.0)) / 255.0;
    return mix(c, q, fu.mode.z);
}

fn fetch(uv: vec2<f32>) -> vec3<f32> {
    return scan15(textureSampleLevel(t_src, s_src, uv, 0.0).rgb);
}

fn to_lin(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

fn to_gamma(c: vec3<f32>) -> vec3<f32> {
    return pow(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(0.4545454545));
}

// Sharp-bilinear along one axis: `t` in texels (centres at i + 0.5), `scale`
// window pixels per texel. Inside a texel the coordinate holds its centre;
// the last half window pixel either side blends to the neighbour.
fn sharp_axis(t: f32, scale: f32) -> f32 {
    let s = max(scale, 1.0);
    let i = floor(t);
    let cd = t - i - 0.5;
    let r = 0.5 - 0.5 / s;
    return i + (cd - clamp(cd, -r, r)) * s + 0.5;
}

// The beam across a line at distance `d` (line units) from its centre, per
// channel: wider for a brighter channel, unit area, so a flat field keeps
// its brightness.
fn beam(d: f32, c: vec3<f32>) -> vec3<f32> {
    let sigma = mix(vec3<f32>(0.22), vec3<f32>(0.36), clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)));
    return exp(-0.5 * d * d / (sigma * sigma)) / (sigma * 2.5066283);
}

// The two nearest lines' beams at line-space height `yl`, linear light.
// `x` is the frame's horizontal coordinate (0..1); `uv_y` the pixel's own
// height on the frame, which a frame taller than the grid samples at.
fn scan_rows(x: f32, uv_y: f32, yl: f32) -> vec3<f32> {
    let lines = fu.outp.z;
    let i = floor(yl);
    let d = yl - i - 0.5;
    let j = i + select(1.0, -1.0, d < 0.0);
    let yi = mix(uv_y, (i + 0.5) / lines, fu.mode.y);
    let yj = mix(uv_y, (j + 0.5) / lines, fu.mode.y);
    let ci = to_lin(fetch(vec2<f32>(x, yi)));
    let cj = to_lin(fetch(vec2<f32>(x, yj)));
    let beamed = ci * beam(abs(d), ci) + cj * beam(1.0 - abs(d), cj);
    // The flat colour the strength mixes from: the pixel's own line.
    return mix(ci, beamed, fu.look.z);
}

// The scanlined colour (linear) at picture position `uv`, the beam averaged
// over two points of the window pixel's height.
fn scanlined(uv: vec2<f32>) -> vec3<f32> {
    let x = sharp_axis(uv.x * fu.src.x, fu.mode.w) * fu.src.z;
    let lines = fu.outp.z;
    let half_px = 0.25 / fu.outp.y;
    let a = scan_rows(x, uv.y - half_px, (uv.y - half_px) * lines);
    let b = scan_rows(x, uv.y + half_px, (uv.y + half_px) * lines);
    return (a + b) * 0.5;
}

// Barrel curvature: the nominal bulge is 1/32 across and 1/24 down at the
// corners, times `k`.
fn warp(uv: vec2<f32>, k: f32) -> vec2<f32> {
    let c = uv * 2.0 - 1.0;
    let w = c * vec2<f32>(1.0 + c.y * c.y * 0.03125 * k, 1.0 + c.x * c.x * 0.0416666667 * k);
    return w * 0.5 + 0.5;
}

// Coverage of a rounded-corner picture at `uv` (one window pixel of
// anti-aliasing at its edge).
fn corner_cover(uv: vec2<f32>) -> f32 {
    let size = fu.outp.xy;
    let rad = 0.03 * size.y;
    let q = abs(uv - 0.5) * size - (0.5 * size - vec2<f32>(rad));
    let dist = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - rad;
    return clamp(0.5 - dist, 0.0, 1.0);
}

// The aperture grille: three window-pixel stripes, red / green / blue, the
// two dimmed by `m` and the lit one raised so the stripe averages to one.
fn grille(px: f32, m: f32) -> vec3<f32> {
    let k = px - 3.0 * floor(px / 3.0);
    let dark = 1.0 - m;
    let light = 1.0 + 2.0 * m;
    return vec3<f32>(
        select(dark, light, k < 1.0),
        select(dark, light, k >= 1.0 && k < 2.0),
        select(dark, light, k >= 2.0),
    );
}

// The glow: the frame around the point, a line and a half out, linear.
fn glow_at(uv: vec2<f32>) -> vec3<f32> {
    let o = vec2<f32>(1.5 / fu.outp.w, 1.5 / fu.outp.z);
    let g = to_lin(fetch(uv + vec2<f32>(-o.x, -o.y)))
        + to_lin(fetch(uv + vec2<f32>(o.x, -o.y)))
        + to_lin(fetch(uv + vec2<f32>(-o.x, o.y)))
        + to_lin(fetch(uv + vec2<f32>(o.x, o.y)));
    return g * 0.25;
}

fn crt(uv0: vec2<f32>) -> vec3<f32> {
    let uv = warp(uv0, fu.look.x);
    var c = scanlined(uv) + glow_at(uv) * fu.look.w;
    c = c * grille(floor(uv0.x * fu.outp.x), fu.look.y);
    let v = uv.x * (1.0 - uv.x) * uv.y * (1.0 - uv.y) * 16.0;
    c = c * pow(clamp(v, 0.0, 1.0), 0.15);
    return to_gamma(c) * corner_cover(uv);
}

// The LCD: the stage pixel grid as thin dark gaps, a window pixel wide, the
// cell's light raised by `look.w` so the picture keeps its brightness.
fn lcd(uv: vec2<f32>) -> vec3<f32> {
    let tx = uv * fu.src.xy;
    let tc = vec2<f32>(sharp_axis(tx.x, fu.outp.x * fu.src.z), sharp_axis(tx.y, fu.outp.y * fu.src.w)) * fu.src.zw;
    let c = fetch(tc);
    let cell = uv * vec2<f32>(fu.outp.w, fu.outp.z);
    let f = cell - floor(cell);
    let px = vec2<f32>(fu.outp.w, fu.outp.z) / fu.outp.xy;
    let edge = min(f, 1.0 - f) / px;
    let gap = clamp(min(edge.x, edge.y), 0.0, 1.0);
    return min(c * (1.0 - fu.look.z * (1.0 - gap)) * fu.look.w, vec3<f32>(1.0));
}

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let mode = fu.mode.x;
    if mode < 1.5 {
        let tx = uv * fu.src.xy;
        let tc = vec2<f32>(sharp_axis(tx.x, fu.outp.x * fu.src.z), sharp_axis(tx.y, fu.outp.y * fu.src.w)) * fu.src.zw;
        return vec4<f32>(fetch(tc), 1.0);
    }
    if mode < 2.5 {
        return vec4<f32>(to_gamma(scanlined(uv)), 1.0);
    }
    if mode < 3.5 {
        return vec4<f32>(crt(uv), 1.0);
    }
    return vec4<f32>(lcd(uv), 1.0);
}
"#;

/// The pass's GPU resources, built on the first filtered frame.
pub(crate) struct DisplayFilterPass {
    pipeline: wgpu::RenderPipeline,
    bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    ubuf: wgpu::Buffer,
    /// A full-resolution frame's offscreen target and its bind group, sized
    /// to the window.
    frame: Option<FilterFrame>,
}

struct FilterFrame {
    size: (u32, u32),
    view: wgpu::TextureView,
    bg: wgpu::BindGroup,
}

impl DisplayFilterPass {
    pub(crate) fn new(device: &wgpu::Device, view_format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("display filter shader"),
            source: wgpu::ShaderSource::Wgsl(DISPLAY_FILTER_SHADER_SRC.into()),
        });
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("display filter bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("display filter layout"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let pipeline = super::pipes::create_pipeline(
            device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("display filter pipeline"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: view_format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            },
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("display filter sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let ubuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("display filter uniforms"),
            size: 64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline,
            bgl,
            sampler,
            ubuf,
            frame: None,
        }
    }

    pub(crate) fn bind_group(
        &self,
        device: &wgpu::Device,
        src: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("display filter bg"),
            layout: &self.bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.ubuf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(src),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        })
    }

    /// (Re)build the full-resolution frame target for a `w x h` window.
    fn ensure_frame(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        w: u32,
        h: u32,
    ) -> &FilterFrame {
        if !self.frame.as_ref().is_some_and(|f| f.size == (w, h)) {
            let view = device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("display filter frame"),
                    size: wgpu::Extent3d {
                        width: w.max(1),
                        height: h.max(1),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default());
            let bg = self.bind_group(device, &view);
            self.frame = Some(FilterFrame {
                size: (w, h),
                view,
                bg,
            });
        }
        self.frame.as_ref().expect("built above")
    }
}

#[cfg(test)]
impl DisplayFilterPass {
    /// Filter `src` into the whole of `target` under `u` (the GPU test's
    /// entry: the same pipeline and uniform block the window presents with).
    pub(crate) fn draw_for_test(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        src: &wgpu::TextureView,
        target: &wgpu::TextureView,
        u: &FilterUniforms,
    ) {
        queue.write_buffer(&self.ubuf, 0, bytemuck::cast_slice(&u.to_array()));
        let bg = self.bind_group(device, src);
        let mut enc =
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                multiview_mask: None,
                timestamp_writes: super::gpu_time::pass("display filter backdrop"),
            });
            rp.set_pipeline(&self.pipeline);
            rp.set_bind_group(0, &bg, &[]);
            rp.draw(0..3, 0..1);
        }
        queue.submit(std::iter::once(enc.finish()));
    }
}

/// How [`Renderer::render`] puts a finished frame on the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PresentPlan {
    /// The full-resolution frame draws straight onto the window.
    Direct,
    /// The native target's nearest-neighbour whole-step magnify.
    NativeBlit,
    /// The frame (native or full-resolution) through the display filter.
    Filtered,
}

/// The plan for a frame: the filter when one is chosen, or when a native
/// frame (`native`: whether it presents at a whole step) needs the
/// sharp-bilinear one to land between two steps with even columns; with it
/// off, the present the renderer always had.
pub(crate) fn present_plan(filter: DisplayFilter, native: Option<bool>) -> PresentPlan {
    match (filter, native) {
        (DisplayFilter::Off, None) => PresentPlan::Direct,
        (DisplayFilter::Off, Some(true)) => PresentPlan::NativeBlit,
        _ => PresentPlan::Filtered,
    }
}

impl Renderer {
    /// Choose the **display filter** (see the module docs). Off by default,
    /// and off presents the frame exactly as without the feature. The play
    /// hosts mirror the persisted `OptionsState::display_filter` into it.
    pub fn set_display_filter(&self, filter: DisplayFilter) {
        self.display_filter.set(filter);
    }

    /// The display filter in force.
    pub fn display_filter(&self) -> DisplayFilter {
        self.display_filter.get()
    }

    /// Hold a native frame to whole-step scales (*Pixel-exact scaling*,
    /// `OptionsState::integer_scale`). Off, the default, it fills the window
    /// at its aspect.
    pub fn set_display_filter_whole_steps(&self, on: bool) {
        self.display_filter_whole_steps.set(on);
    }

    /// The window-sized target a full-resolution frame draws into while a
    /// filter is on.
    pub(super) fn display_filter_frame_view(&self) -> wgpu::TextureView {
        let mut slot = self.display_filter_pass.borrow_mut();
        let pass =
            slot.get_or_insert_with(|| DisplayFilterPass::new(&self.device, self.view_format));
        pass.ensure_frame(
            &self.device,
            self.view_format,
            self.config.width,
            self.config.height,
        )
        .view
        .clone()
    }

    /// Filter the finished frame onto `present`: the native target's when
    /// one is set, else the full-resolution frame
    /// [`Self::display_filter_frame_view`] handed out.
    pub(super) fn present_filtered(&self, present: &wgpu::TextureView) {
        let mut slot = self.display_filter_pass.borrow_mut();
        let pass =
            slot.get_or_insert_with(|| DisplayFilterPass::new(&self.device, self.view_format));
        let (sw, sh) = (self.config.width, self.config.height);
        if self.native.is_none() {
            pass.ensure_frame(&self.device, self.view_format, sw, sh);
        }
        let pass = &*pass;
        let (src, rect, native_bg) = match self.native.as_ref() {
            Some(n) => (
                (n.width, n.height),
                filtered_present_rect(
                    sw,
                    sh,
                    // The picture the display shows: a 640-wide display's
                    // pixels are half as wide (`native_columns_per_pixel`).
                    (n.width / self.native_columns_per_pixel()).max(1),
                    n.height,
                    self.display_filter_whole_steps.get(),
                ),
                Some(
                    n.filter_bg
                        .get_or_init(|| pass.bind_group(&self.device, &n.view)),
                ),
            ),
            None => ((sw, sh), (0.0, 0.0, sw as f32, sh as f32), None),
        };
        let filter = match self.display_filter.get() {
            DisplayFilter::Off => DisplayFilter::SharpBilinear,
            f => f,
        };
        let u = FilterUniforms::for_frame(filter, src, (rect.2, rect.3), self.scanout_15bit());
        self.queue
            .write_buffer(&pass.ubuf, 0, bytemuck::cast_slice(&u.to_array()));
        let bg = match native_bg {
            Some(bg) => bg,
            None => &pass.frame.as_ref().expect("built above").bg,
        };
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("display filter encoder"),
            });
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("display filter pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: present,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                multiview_mask: None,
                timestamp_writes: super::gpu_time::pass("display filter pass"),
            });
            rp.set_viewport(rect.0, rect.1, rect.2, rect.3, 0.0, 1.0);
            rp.set_pipeline(&pass.pipeline);
            rp.set_bind_group(0, bg, &[]);
            rp.draw(0..3, 0..1);
        }
        self.submit(std::iter::once(enc.finish()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_keeps_the_present_the_renderer_always_had() {
        assert_eq!(present_plan(DisplayFilter::Off, None), PresentPlan::Direct);
        assert_eq!(
            present_plan(DisplayFilter::Off, Some(true)),
            PresentPlan::NativeBlit
        );
        for f in DisplayFilter::ALL.into_iter().skip(1) {
            for native in [None, Some(false), Some(true)] {
                assert_eq!(present_plan(f, native), PresentPlan::Filtered);
            }
        }
        // Between two whole steps a nearest magnify would draw uneven columns.
        assert_eq!(
            present_plan(DisplayFilter::Off, Some(false)),
            PresentPlan::Filtered
        );
    }
}
