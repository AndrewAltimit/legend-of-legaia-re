//! Temporal anti-aliasing and upscaling (an enhancement, NOT retail): the 3D
//! half of a frame drawn with a per-frame sub-pixel jitter, at an internal
//! size up to the shown one, and resolved against a reprojected history.
//!
//! With the knob on ([`Renderer::set_temporal_aa`]) a [`RenderTarget::Scene`]
//! frame (PSX mode excepted) runs:
//!
//! 1. **scene** - every 3D draw, the SSAO apply, the blend pass, the glow
//!    sprites, the fog and the bloom composite, unchanged, into an offscreen
//!    colour target, inside the *internal rect*: the shown scene rect scaled
//!    about the target origin by the upscale ratio
//!    (`legaia_engine_camera::temporal_aa::UpscaleQuality`). Every staged
//!    clip matrix (the scene draws, the glow sprites) is premultiplied by the
//!    frame's jitter translation, a Halton (2, 3) offset in internal pixels,
//!    and the textured entries take their texel at the unjittered pixel
//!    (`taa_dejittered`, the jitter staged in the scene-lights block), so a
//!    magnified point-sampled texel keeps its footprint frame to frame;
//! 2. **resolve** - at the shown rect: the current pixel at Native, below it
//!    a Gaussian-weighted 3x3 gather of the internal pixels around each
//!    shown pixel (the upsample), the motion of the nearest surface beside it
//!    (the SSAO pre-pass G-buffer's linear depth, run alone when SSAO itself
//!    is off, and the unjittered pixel give the world point through the current
//!    camera ([`legaia_render_kernels::temporal_aa::reproject_basis`]); the
//!    previous camera puts it where it was), the history
//!    fetched at the reprojected position through a five-tap Catmull-Rom,
//!    clipped to the neighbourhood's YCoCg variance box, and blended at a
//!    weight that grows with the pixel's motion; written to the presented
//!    target and to the next history.
//!
//! The history is dropped - the resolve takes the current frame alone - on
//! a camera cut ([`legaia_render_kernels::temporal_aa::camera_cut`]), a
//! change of size, rect, ratio or backend, a frame that is not a scene
//! (menus, the title, a fade drawn as a screen overlay), and on
//! [`Renderer::reset_temporal_history`], which the hosts call on a scene
//! change. Every screen-space layer - the attached-light pools, sprites,
//! text, the composited ordering-table tail - draws after the resolve,
//! straight onto the presented target, so the HUD never ghosts.
//!
//! **Motion is the camera's.** A moving actor's own motion is not in the
//! vectors; the neighbourhood clip is what keeps it from trailing (a faint
//! softening on a fast-moving body, not a ghost).
//!
//! The upscaler seam ([`TemporalUpscaler`]) runs in place of the resolve:
//! NVIDIA DLSS on a build with the `dlss` feature. A **prep** pass of its own
//! hands it the internal rect's colour, motion vectors and an inverted depth.
//! Without one (or when it is unavailable) the `Dlss` setting resolves with
//! the engine's TAA.
//!
//! Off, none of this runs: no jitter, no target, no pass, and the frame is
//! the one it always was. The browser play page resolves through
//! `site/js/webgl-taa.js`, a GLSL transcription held to this one by the
//! `taa_parity` test.

use super::*;

use legaia_engine_camera::temporal_aa::{self as ltaa, TemporalAa, UpscaleQuality};
use legaia_render_kernels::temporal_aa as ktaa;

/// Why DLSS cannot run in this process, as the settings rows word it;
/// `None` while it can (or may: before a renderer has come up on a `dlss`
/// build). Set by the renderer as it brings the backend up or drops it.
static DLSS_STATUS: std::sync::Mutex<Option<Option<String>>> = std::sync::Mutex::new(None);

/// The build's own reason DLSS cannot run (`None` on a `dlss` build).
pub(crate) fn dlss_build_reason() -> Option<String> {
    if cfg!(feature = "dlss") {
        None
    } else {
        Some("not built with DLSS".to_string())
    }
}

/// Why the DLSS backend cannot run in this process: the build's reason
/// until a renderer has tried it, the renderer's after. The launcher and the
/// settings panel show "DLSS (uses TAA)" then, which is what a `Dlss` setting
/// resolves with.
pub fn dlss_unavailable_reason() -> Option<String> {
    DLSS_STATUS
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .unwrap_or_else(dlss_build_reason)
}

pub(crate) fn set_dlss_status(reason: Option<String>) {
    if let Ok(mut g) = DLSS_STATUS.lock() {
        *g = Some(reason);
    }
}

/// The history's format, and an upscaler's colour, motion and output.
const TAA_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The inverted-depth format an upscaler reads.
const TAA_DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;

pub(crate) const TAA_SHADER_SRC: &str = r#"
struct TaaU {
    // xy = the internal rect's origin in the scene target, zw = its size.
    in_rect: vec4<f32>,
    // The shown rect in the presented target (x, y, w, h).
    out_rect: vec4<f32>,
    // xy = this frame's jitter in internal pixels (+y down), z = 1 while
    // the history holds, w = 1 when a G-buffer and a camera feed motion.
    jitter: vec4<f32>,
    // (alpha_min, alpha_max, velocity_full_px, clip_gamma).
    params: vec4<f32>,
    // xy = 1 / the presented target's size, z = internal / shown ratio, w = the
    // band the G-buffer holds past each side of the target.
    hist: vec4<f32>,
    // The current camera's reprojection basis and the previous camera.
    cur_inv: mat4x4<f32>,
    prev_vp: mat4x4<f32>,
};
@group(0) @binding(0) var<uniform> tu: TaaU;
@group(0) @binding(1) var t_color: texture_2d<f32>;
@group(0) @binding(2) var t_aux: texture_2d<f32>;
@group(0) @binding(3) var t_hist: texture_2d<f32>;
@group(0) @binding(4) var s_lin: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// The texel reads, in top-down pixels (the page's twins flip GL's rows).
// `p` counts from the internal rect's origin.
fn ld_color(p: vec2<i32>) -> vec4<f32> {
    return textureLoad(t_color, vec2<i32>(tu.in_rect.xy) + p, 0);
}

// The linear depth the SSAO pre-pass left there, past its band; 0 = no surface.
fn ld_depth(p: vec2<i32>) -> f32 {
    return textureLoad(t_aux, vec2<i32>(tu.in_rect.xy) + p + vec2<i32>(i32(tu.hist.w)), 0).r;
}

fn hist_at(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(t_hist, s_lin, uv, 0.0).rgb;
}

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VOut {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    var out: VOut;
    out.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    out.uv = vec2<f32>(x, y);
    return out;
}

// The shown-rect UV offset from the internal pixel centre `c` (linear depth
// `w`) to where its world point stood last frame.
fn taa_motion(c: vec2<f32>, w: f32) -> vec2<f32> {
    if (w <= 0.0 || tu.jitter.w < 0.5) {
        return vec2<f32>(0.0);
    }
    let cur_uv = (c - tu.jitter.xy) / tu.in_rect.zw;
    let ndc = vec2<f32>(cur_uv.x * 2.0 - 1.0, 1.0 - cur_uv.y * 2.0);
    let p = tu.cur_inv * vec4<f32>(ndc.x * w, ndc.y * w, 1.0, w);
    let prev = tu.prev_vp * p;
    if (prev.w <= 1e-4) {
        return vec2<f32>(0.0);
    }
    let prev_uv = vec2<f32>(prev.x / prev.w * 0.5 + 0.5, 0.5 - prev.y / prev.w * 0.5);
    return prev_uv - cur_uv;
}

fn upscaler_depth(w: f32) -> f32 {
    if (w <= 0.0) {
        return 0.0;
    }
    return 1.0 / (1.0 + w);
}

struct PrepOut {
    @location(0) color: vec4<f32>,
    @location(1) motion: vec4<f32>,
    @location(2) depth: vec4<f32>,
};

// Prep, for an upscaler alone: the internal rect's colour, its motion and its
// depth, at the internal size from the origin. With no motion source the depth
// is never read.
@fragment
fn fs_prep(in: VOut) -> PrepOut {
    let p = floor(in.pos.xy);
    var out: PrepOut;
    out.color = vec4<f32>(ld_color(vec2<i32>(p)).rgb, 1.0);
    var w = 0.0;
    if (tu.jitter.w > 0.5) {
        w = ld_depth(vec2<i32>(p));
    }
    out.motion = vec4<f32>(taa_motion(p + 0.5, w), w, 0.0);
    out.depth = vec4<f32>(upscaler_depth(w), 0.0, 0.0, 0.0);
    return out;
}

fn rgb_to_ycocg(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        0.25 * c.r + 0.5 * c.g + 0.25 * c.b,
        0.5 * c.r - 0.5 * c.b,
        -0.25 * c.r + 0.5 * c.g - 0.25 * c.b,
    );
}

fn ycocg_to_rgb(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(c.x + c.y - c.z, c.x + c.z, c.x - c.y - c.z);
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.299, 0.587, 0.114));
}

// The history at `pos` (presented-target pixels) through a five-tap
// Catmull-Rom.
fn sample_history(pos: vec2<f32>) -> vec3<f32> {
    let inv = tu.hist.xy;
    let t1 = floor(pos - 0.5) + 0.5;
    let f = pos - t1;
    // On a pixel the five taps are that pixel, to the filter's own precision:
    // every pixel of a camera that stands still.
    if (all(abs(f) < vec2<f32>(1.0 / 512.0))) {
        return max(hist_at(t1 * inv), vec3<f32>(0.0));
    }
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let t0 = (t1 - 1.0) * inv;
    let t3 = (t1 + 2.0) * inv;
    let t12 = (t1 + w2 / max(w12, vec2<f32>(1e-5))) * inv;
    var c = hist_at(vec2<f32>(t12.x, t0.y)) * (w12.x * w0.y);
    c = c + hist_at(vec2<f32>(t0.x, t12.y)) * (w0.x * w12.y);
    c = c + hist_at(vec2<f32>(t12.x, t12.y)) * (w12.x * w12.y);
    c = c + hist_at(vec2<f32>(t3.x, t12.y)) * (w3.x * w12.y);
    c = c + hist_at(vec2<f32>(t12.x, t3.y)) * (w12.x * w3.y);
    let wsum = w12.x * w0.y + w0.x * w12.y + w12.x * w12.y + w3.x * w12.y + w12.x * w3.y;
    return max(c / max(wsum, 1e-5), vec3<f32>(0.0));
}

// Clip `h` toward the box centre until it lies inside `[lo, hi]`.
fn clip_aabb(h: vec3<f32>, lo: vec3<f32>, hi: vec3<f32>) -> vec3<f32> {
    let centre = 0.5 * (hi + lo);
    let ext = 0.5 * (hi - lo) + vec3<f32>(1e-5);
    let v = h - centre;
    let unit = abs(v / ext);
    let m = max(unit.x, max(unit.y, unit.z));
    if (m > 1.0) {
        return centre + v / m;
    }
    return h;
}

struct ResolveOut {
    @location(0) color: vec4<f32>,
    @location(1) history: vec4<f32>,
};

// The resolved colour of the shown pixel `o` (centre, shown-rect pixels).
// The motion is that of the nearest surface among the five internal pixels
// about it, worked out for that one alone.
fn taa_resolve(o: vec2<f32>) -> vec3<f32> {
    let uv = o / tu.out_rect.zw;
    let size = tu.in_rect.zw;
    let pin = uv * size;
    let base = floor(pin + tu.jitter.xy);
    var sum = vec3<f32>(0.0);
    var wsum = 0.0;
    var m1 = vec3<f32>(0.0);
    var m2 = vec3<f32>(0.0);
    var nmin = vec3<f32>(1e9);
    var nmax = vec3<f32>(-1e9);
    var nearest = 1e9;
    var best_w = 1e30;
    var best = vec2<f32>(0.0);
    let up = tu.hist.z < 0.999;
    let moves = tu.jitter.w > 0.5;
    for (var dy = -1; dy <= 1; dy = dy + 1) {
        for (var dx = -1; dx <= 1; dx = dx + 1) {
            let i = clamp(base + vec2<f32>(f32(dx), f32(dy)), vec2<f32>(0.0), size - 1.0);
            let ip = vec2<i32>(i);
            let c = ld_color(ip).rgb;
            if (up) {
                let d = i + 0.5 - tu.jitter.xy - pin;
                let d2 = dot(d, d);
                let wt = exp(-2.29 * d2);
                sum = sum + c * wt;
                wsum = wsum + wt;
                nearest = min(nearest, d2);
            }
            let y = rgb_to_ycocg(c);
            m1 = m1 + y;
            m2 = m2 + y * y;
            nmin = min(nmin, y);
            nmax = max(nmax, y);
            if (moves && (dx == 0 || dy == 0)) {
                let w = ld_depth(ip);
                if (w > 0.0 && w < best_w) {
                    best_w = w;
                    best = i;
                }
            }
        }
    }
    var cur = sum / max(wsum, 1e-5);
    // At the shown size the current frame is the pixel itself: its texel is
    // already the unjittered one (`taa_dejittered` in the scene shaders), so
    // the jitter-shifted gather would only blur the texture; the edges, whose
    // coverage still moves with the jitter, average out in the history.
    if (!up) {
        cur = ld_color(vec2<i32>(clamp(floor(pin), vec2<f32>(0.0), size - 1.0))).rgb;
    }
    if (tu.jitter.z < 0.5) {
        return cur;
    }
    var mv = vec2<f32>(0.0);
    if (best_w < 1e29) {
        mv = taa_motion(best + 0.5, best_w);
    }
    let prev_uv = uv + mv;
    if (any(prev_uv < vec2<f32>(0.0)) || any(prev_uv > vec2<f32>(1.0))) {
        return cur;
    }
    let hist = sample_history(tu.out_rect.xy + prev_uv * tu.out_rect.zw);
    let mean = m1 / 9.0;
    let sigma = sqrt(max(m2 / 9.0 - mean * mean, vec3<f32>(0.0)));
    let lo = max(nmin, mean - sigma * tu.params.w);
    let hi = min(nmax, mean + sigma * tu.params.w);
    let clipped = ycocg_to_rgb(clip_aabb(rgb_to_ycocg(hist), lo, hi));
    let vel_px = length(mv * tu.out_rect.zw);
    var alpha = mix(tu.params.x, tu.params.y, clamp(vel_px / tu.params.z, 0.0, 1.0));
    // Upsampling: a shown pixel no internal sample landed near leans on
    // the history.
    if (up) {
        let r2 = tu.hist.z * tu.hist.z;
        alpha = alpha * max(exp(-2.29 * nearest / r2), 0.2);
    }
    let wc = alpha / (1.0 + luma(cur));
    let wh = (1.0 - alpha) / (1.0 + luma(clipped));
    return (cur * wc + clipped * wh) / max(wc + wh, 1e-5);
}

@fragment
fn fs_resolve(in: VOut) -> ResolveOut {
    let c = taa_resolve(in.pos.xy - tu.out_rect.xy);
    var out: ResolveOut;
    out.color = vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
    out.history = vec4<f32>(c, 1.0);
    return out;
}

// An upscaler's output (shown size, from the origin) onto the shown rect.
@fragment
fn fs_blit(in: VOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(in.pos.xy - tu.out_rect.xy);
    return vec4<f32>(clamp(textureLoad(t_color, p, 0).rgb, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct TaaUniforms {
    in_rect: [f32; 4],
    out_rect: [f32; 4],
    jitter: [f32; 4],
    params: [f32; 4],
    hist: [f32; 4],
    cur_inv: [[f32; 4]; 4],
    prev_vp: [[f32; 4]; 4],
}

/// A rect in target pixels `(x, y, w, h)`.
pub(crate) type Rect = (u32, u32, u32, u32);

/// One temporal frame, decided before anything is staged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TemporalFrame {
    /// The rect the resolved 3D half is shown in (target pixels).
    pub(crate) shown: Rect,
    /// The rect the 3D half is drawn in (target pixels): [`Self::shown`]
    /// scaled about the origin by [`Self::ratio`].
    pub(crate) internal: Rect,
    /// `internal / shown` per axis (`1` at native).
    pub(crate) ratio: f32,
    /// This frame's jitter in internal pixels, `+y` down.
    pub(crate) jitter_px: [f32; 2],
    /// The same as an NDC translation.
    pub(crate) jitter_ndc: [f32; 2],
    /// Whether last frame's history may be read.
    pub(crate) history_ok: bool,
    /// Whether the upscaler resolves this frame (TAA otherwise).
    pub(crate) upscaler: bool,
    /// Whether the resolve reads the G-buffer's depth: not while the camera
    /// stands still, when every motion vector is zero.
    pub(crate) moves: bool,
}

impl TemporalFrame {
    /// The jitter as the translation every staged clip matrix takes.
    pub(crate) fn jitter_matrix(&self) -> Mat4 {
        Mat4::from_translation(glam::Vec3::new(self.jitter_ndc[0], self.jitter_ndc[1], 0.0))
    }
}

/// What an upscaler is handed for one frame: the prep pass's outputs at the
/// render size (from the texture origin), and the texture it writes at the
/// shown size.
pub struct UpscaleInputs<'a> {
    /// The 3D half's colour (`Rgba16Float`, display-referred `0..1`).
    pub color: &'a wgpu::TextureView,
    /// Inverted depth (`R32Float`, `1` near falling to `0`, `0` = nothing).
    pub depth: &'a wgpu::TextureView,
    /// Motion (`Rgba16Float`, `xy` = previous minus current position in
    /// render-rect UV; scale by [`Self::render_size`] for pixels).
    pub motion: &'a wgpu::TextureView,
    /// An exposure texture, when the renderer has one (it has none: the
    /// frame is display-referred).
    pub exposure: Option<&'a wgpu::TextureView>,
    /// The output (`Rgba16Float`, storage-capable, the shown size).
    pub output: &'a wgpu::TextureView,
    /// The jitter the projection carried, in render pixels, `+y` down: the
    /// geometry moved by this much.
    pub jitter_px: [f32; 2],
    /// Drop the upscaler's history this frame.
    pub reset: bool,
    /// The render (internal) size.
    pub render_size: (u32, u32),
    /// The shown (output) size.
    pub output_size: (u32, u32),
}

/// A temporal upscaler backend the renderer can hand the prep pass's
/// outputs to in place of its own resolve (DLSS via NGX today; the seam a
/// later backend slots in beside it).
pub trait TemporalUpscaler {
    /// The backend's name for logs and the settings row (`DLSS`).
    fn name(&self) -> &'static str;
    /// The render size the backend wants for a `shown` output at `quality`,
    /// (re)building whatever it keeps per output size. `Err` disables the
    /// backend for the run.
    fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        shown: (u32, u32),
        quality: UpscaleQuality,
    ) -> Result<(u32, u32), String>;
    /// Encode the upscale. The returned command buffer, if any, is
    /// submitted right after `enc` and before anything that reads the
    /// output.
    fn encode(
        &mut self,
        device: &wgpu::Device,
        enc: &mut wgpu::CommandEncoder,
        inputs: &UpscaleInputs<'_>,
    ) -> Result<Option<wgpu::CommandBuffer>, String>;
}

/// The size-dependent half.
struct TaaTargets {
    target: (u32, u32),
    scene_view: wgpu::TextureView,
    hist_views: [wgpu::TextureView; 2],
    /// Built on an upscaler's first frame.
    up: Option<UpscalerTargets>,
}

/// What an upscaler reads, at the render size, and writes, at the shown one.
struct UpscalerTargets {
    key: ((u32, u32), (u32, u32)),
    color: wgpu::TextureView,
    motion: wgpu::TextureView,
    depth: wgpu::TextureView,
    out: wgpu::TextureView,
}

impl UpscalerTargets {
    fn new(device: &wgpu::Device, internal: (u32, u32), shown: (u32, u32)) -> Self {
        let (iw, ih) = internal;
        let at_internal = |label, format| make_texture(device, label, iw, ih, format, false);
        Self {
            key: (internal, shown),
            color: at_internal("taa colour", TAA_FORMAT),
            motion: at_internal("taa motion", TAA_FORMAT),
            depth: at_internal("taa depth", TAA_DEPTH_FORMAT),
            out: make_texture(
                device,
                "taa upscaler output",
                shown.0,
                shown.1,
                TAA_FORMAT,
                true,
            ),
        }
    }
}

/// The pass's GPU resources, built on the first temporal frame.
pub(crate) struct TaaPass {
    /// The prep pass and the blit, where the device has an upscaler to run them for.
    upscale: Option<[wgpu::RenderPipeline; 2]>,
    resolve: wgpu::RenderPipeline,
    bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    ubuf: wgpu::Buffer,
    /// A 1x1 texture bound where a pass reads nothing.
    dummy: wgpu::TextureView,
    scene_format: wgpu::TextureFormat,
    targets: Option<TaaTargets>,
}

/// The CPU-side temporal state.
pub(crate) struct TemporalState {
    pub(crate) mode: TemporalAa,
    pub(crate) quality: UpscaleQuality,
    pub(crate) pass: Option<TaaPass>,
    /// Which history texture the last frame wrote.
    last_hist: usize,
    /// The history bookkeeping shared with the play page.
    tracker: ktaa::TemporalTracker,
    /// This frame's previous camera (`None`: no reprojection).
    prev_cam: Option<Mat4>,
    /// The upscaler backend, when one is built in and came up.
    pub(crate) upscaler: Option<Box<dyn TemporalUpscaler>>,
    /// Why the upscaler is unavailable (`None` while it is usable).
    pub(crate) upscaler_unavailable: Option<String>,
}

impl Default for TemporalState {
    fn default() -> Self {
        Self {
            mode: TemporalAa::Off,
            quality: UpscaleQuality::Native,
            pass: None,
            last_hist: 0,
            tracker: ktaa::TemporalTracker::default(),
            prev_cam: None,
            upscaler: None,
            upscaler_unavailable: dlss_build_reason(),
        }
    }
}

impl TemporalState {
    /// The state a renderer starts in: off, with the upscaler its device
    /// came up with (or why there is none).
    pub(crate) fn with_upscaler(
        upscaler: Option<Box<dyn TemporalUpscaler>>,
        reason: Option<String>,
    ) -> Self {
        Self {
            upscaler,
            upscaler_unavailable: reason,
            ..Self::default()
        }
    }
}

impl TaaPass {
    fn new(device: &wgpu::Device, view_format: wgpu::TextureFormat, upscaler: bool) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("taa shader"),
            source: wgpu::ShaderSource::Wgsl(TAA_SHADER_SRC.into()),
        });
        let tex = |binding, filterable| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("taa bgl"),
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
                tex(1, false),
                tex(2, false),
                tex(3, true),
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("taa layout"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let pipeline = |entry: &str, formats: &[wgpu::TextureFormat]| {
            let targets: Vec<Option<wgpu::ColorTargetState>> = formats
                .iter()
                .map(|&format| {
                    Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })
                })
                .collect();
            super::pipes::create_pipeline(
                device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some("taa pipeline"),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some("vs_main"),
                        buffers: &[],
                        compilation_options: Default::default(),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(entry),
                        targets: &targets,
                        compilation_options: Default::default(),
                    }),
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    multiview_mask: None,
                    cache: None,
                },
            )
        };
        let resolve = pipeline("fs_resolve", &[view_format, TAA_FORMAT]);
        let upscale = upscaler.then(|| {
            [
                pipeline("fs_prep", &[TAA_FORMAT, TAA_FORMAT, TAA_DEPTH_FORMAT]),
                pipeline("fs_blit", &[view_format]),
            ]
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("taa history sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let ubuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("taa uniforms"),
            size: std::mem::size_of::<TaaUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let dummy = make_texture(device, "taa dummy", 1, 1, TAA_FORMAT, false);
        Self {
            upscale,
            resolve,
            bgl,
            sampler,
            ubuf,
            dummy,
            scene_format: view_format,
            targets: None,
        }
    }

    fn ensure_targets(&mut self, device: &wgpu::Device, target: (u32, u32)) {
        if self.targets.as_ref().is_some_and(|t| t.target == target) {
            return;
        }
        let (tw, th) = target;
        self.targets = Some(TaaTargets {
            target,
            scene_view: make_texture(device, "taa scene", tw, th, self.scene_format, false),
            hist_views: [
                make_texture(device, "taa history a", tw, th, TAA_FORMAT, false),
                make_texture(device, "taa history b", tw, th, TAA_FORMAT, false),
            ],
            up: None,
        });
    }

    fn bind(
        &self,
        device: &wgpu::Device,
        color: &wgpu::TextureView,
        aux: &wgpu::TextureView,
        hist: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("taa bg"),
            layout: &self.bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.ubuf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(color),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(aux),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(hist),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        })
    }
}

fn make_texture(
    device: &wgpu::Device,
    label: &str,
    w: u32,
    h: u32,
    format: wgpu::TextureFormat,
    storage: bool,
) -> wgpu::TextureView {
    let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    if storage {
        usage |= wgpu::TextureUsages::STORAGE_BINDING;
    }
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: w.max(1),
                height: h.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

/// Whether a frame runs the temporal pass: the knob on, PSX mode off (its
/// vertex snap and dither are retail's own picture, which a jittered
/// accumulation would smear), and a scene target (menus, the title and every
/// screen-overlay frame draw as they always did).
pub(crate) fn temporal_applies(mode: TemporalAa, psx_mode: bool, scene: bool) -> bool {
    scene && mode.is_on() && !psx_mode
}

/// The internal rect for a `shown` rect at `ratio`: scaled about the target
/// origin, so every pixel-space term the scene shaders derive from the
/// target size scales with it.
pub(crate) fn internal_rect(shown: Rect, ratio: f32) -> Rect {
    let (x, y, w, h) = shown;
    let (iw, ih) = ltaa::internal_size((w, h), ratio);
    let sx = iw as f32 / w.max(1) as f32;
    let sy = ih as f32 / h.max(1) as f32;
    (
        (x as f32 * sx).round() as u32,
        (y as f32 * sy).round() as u32,
        iw,
        ih,
    )
}

fn draw_fullscreen(
    enc: &mut wgpu::CommandEncoder,
    label: &'static str,
    pipeline: &wgpu::RenderPipeline,
    bg: &wgpu::BindGroup,
    targets: &[(&wgpu::TextureView, wgpu::Color)],
    viewport: Option<Rect>,
) {
    let attachments: Vec<Option<wgpu::RenderPassColorAttachment<'_>>> = targets
        .iter()
        .map(|(view, clear)| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(*clear),
                    store: wgpu::StoreOp::Store,
                },
            })
        })
        .collect();
    let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &attachments,
        depth_stencil_attachment: None,
        occlusion_query_set: None,
        multiview_mask: None,
        timestamp_writes: super::gpu_time::pass(label),
    });
    if let Some((x, y, w, h)) = viewport {
        rp.set_viewport(x as f32, y as f32, w as f32, h as f32, 0.0, 1.0);
    }
    rp.set_pipeline(pipeline);
    rp.set_bind_group(0, bg, &[]);
    rp.draw(0..3, 0..1);
}

impl Renderer {
    /// Select the **temporal anti-aliasing enhancement** (see the module
    /// docs). [`TemporalAa::Off`] - the default - draws the frame exactly as
    /// without the feature. [`TemporalAa::Dlss`] resolves with the upscaler
    /// when one is built in and came up, with the engine's TAA otherwise
    /// ([`Self::dlss_unavailable_reason`]). The play hosts mirror the
    /// persisted `OptionsState::temporal_aa` into it.
    pub fn set_temporal_aa(&self, mode: TemporalAa) {
        let mut t = self.temporal.borrow_mut();
        if t.mode != mode {
            if mode == TemporalAa::Dlss
                && let Some(why) = &t.upscaler_unavailable
            {
                log::info!("temporal aa: DLSS unavailable ({why}); resolving with TAA");
            }
            t.mode = mode;
            t.tracker.reset();
        }
    }

    /// The selected temporal backend.
    pub fn temporal_aa(&self) -> TemporalAa {
        self.temporal.borrow().mode
    }

    /// How many pixels the 3D half is drawn with against the shown frame
    /// while the temporal pass runs. Inert while it is off.
    pub fn set_temporal_aa_quality(&self, quality: UpscaleQuality) {
        let mut t = self.temporal.borrow_mut();
        if t.quality != quality {
            t.quality = quality;
            t.tracker.reset();
        }
    }

    /// The upscale quality in use.
    pub fn temporal_aa_quality(&self) -> UpscaleQuality {
        self.temporal.borrow().quality
    }

    /// Drop the temporal history: the next frame resolves from itself
    /// alone. Hosts call it on a scene change, so the old scene never
    /// bleeds into the new one.
    pub fn reset_temporal_history(&self) {
        self.temporal.borrow_mut().tracker.reset();
    }

    /// Name the scene the frames belong to (any stable key: the hosts hash
    /// the mode and the scene's name). A changed key drops the history, as
    /// [`Self::reset_temporal_history`] does.
    pub fn set_temporal_scene(&self, key: u64) {
        self.temporal.borrow_mut().tracker.set_scene(key);
    }

    /// Why the DLSS backend cannot run on this build and machine (`None`
    /// while it can): the settings rows show it as "DLSS (unavailable:
    /// reason)".
    pub fn dlss_unavailable_reason(&self) -> Option<String> {
        self.temporal.borrow().upscaler_unavailable.clone()
    }

    /// `m` as this frame stages it: premultiplied by the jitter translation
    /// while a temporal frame runs, untouched (not even multiplied by an
    /// identity) otherwise, so the faithful frame's matrices stay
    /// bit-identical.
    pub(super) fn temporal_jitter(&self, m: Mat4) -> Mat4 {
        match self.temporal_frame.get() {
            Some(f) => f.jitter_matrix() * m,
            None => m,
        }
    }

    /// The per-axis factor the scene's pixel-space terms (the target size
    /// the shaders read, the occlusion-fade focus) scale by this frame.
    pub(super) fn temporal_pixel_scale(&self) -> [f32; 2] {
        match self.temporal_frame.get() {
            Some(f) => {
                let (_, _, sw, sh) = f.shown;
                let (_, _, iw, ih) = f.internal;
                [iw as f32 / sw.max(1) as f32, ih as f32 / sh.max(1) as f32]
            }
            None => [1.0, 1.0],
        }
    }

    /// Decide this frame's temporal state: `Some` when the knob is on, PSX
    /// mode is off and the target is a scene. Builds the pass and its
    /// targets, picks the jitter, and drops the history when the frame
    /// cannot read it. Clears the staged frame otherwise.
    pub(super) fn temporal_begin(&self, scene: bool) -> Option<TemporalFrame> {
        let mut guard = self.temporal.borrow_mut();
        let t = &mut *guard;
        if !temporal_applies(t.mode, self.psx_mode.get(), scene) {
            t.tracker.idle();
            self.temporal_frame.set(None);
            return None;
        }
        let (tw, th) = self.target_size();
        let shown = self
            .scene_viewport
            .get()
            .filter(|&(x, y, w, h)| w > 0 && h > 0 && x + w <= tw && y + h <= th)
            .unwrap_or((0, 0, tw, th));
        let mut upscaler = t.mode == TemporalAa::Dlss && t.upscaler.is_some();
        let mut internal = internal_rect(shown, t.quality.ratio());
        if upscaler && let Some(up) = t.upscaler.as_mut() {
            match up.prepare(&self.device, &self.queue, (shown.2, shown.3), t.quality) {
                Ok((rw, rh)) => {
                    let (rw, rh) = (rw.clamp(1, shown.2), rh.clamp(1, shown.3));
                    let sx = rw as f32 / shown.2 as f32;
                    let sy = rh as f32 / shown.3 as f32;
                    internal = (
                        (shown.0 as f32 * sx).round() as u32,
                        (shown.1 as f32 * sy).round() as u32,
                        rw,
                        rh,
                    );
                }
                Err(e) => {
                    log::warn!(
                        "temporal aa: {} failed ({e}); resolving with TAA",
                        up.name()
                    );
                    set_dlss_status(Some(e.clone()));
                    t.upscaler_unavailable = Some(e);
                    t.upscaler = None;
                    upscaler = false;
                }
            }
        }
        let ratio = internal.2 as f32 / shown.2.max(1) as f32;
        let key = [
            tw,
            th,
            shown.0,
            shown.1,
            shown.2,
            shown.3,
            internal.2,
            internal.3,
            upscaler as u32,
        ];
        let tracked = t.tracker.begin(&key, self.ssao_camera.get());
        t.prev_cam = tracked.prev_cam;
        let history_ok = tracked.history_ok;
        let pass = t.pass.get_or_insert_with(|| {
            TaaPass::new(&self.device, self.view_format, t.upscaler.is_some())
        });
        pass.ensure_targets(&self.device, (tw, th));
        let jitter_px = ltaa::jitter(tracked.index, ratio);
        let frame = TemporalFrame {
            shown,
            internal,
            ratio,
            jitter_px,
            jitter_ndc: ltaa::jitter_ndc(jitter_px, (internal.2, internal.3)),
            history_ok,
            upscaler,
            // An upscaler reads the depth whether or not anything moves.
            moves: upscaler || t.prev_cam != self.ssao_camera.get(),
        };
        self.temporal_frame.set(Some(frame));
        Some(frame)
    }

    /// The offscreen target the 3D half of a temporal frame renders into
    /// (or the bloom composite lands on).
    pub(super) fn temporal_scene_target(&self) -> Option<wgpu::TextureView> {
        self.temporal_frame.get()?;
        let t = self.temporal.borrow();
        t.pass
            .as_ref()?
            .targets
            .as_ref()
            .map(|x| x.scene_view.clone())
    }

    /// Encode the resolve (or the upscaler, its prep and its blit) onto
    /// `present`, whose area outside the shown rect takes `clear`. An
    /// upscaler's command buffer is submitted here, after everything `enc`
    /// holds, and `enc` is replaced by a fresh encoder for the rest of the
    /// frame.
    pub(super) fn encode_temporal(
        &self,
        enc: &mut wgpu::CommandEncoder,
        present: &wgpu::TextureView,
        clear: wgpu::Color,
    ) {
        let Some(frame) = self.temporal_frame.get() else {
            return;
        };
        let (gbuf, band) = self.ssao_depth_view().unzip();
        let cam = self.ssao_camera.get();
        let mut guard = self.temporal.borrow_mut();
        let t = &mut *guard;
        let prev_cam = t.prev_cam;
        let basis = cam.and_then(ktaa::reproject_basis);
        let motion_ok = frame.moves && gbuf.is_some() && basis.is_some() && prev_cam.is_some();
        let (tw, th) = self.target_size();
        let (sx, sy, sw, sh) = frame.shown;
        let (ix, iy, iw, ih) = frame.internal;
        let u = TaaUniforms {
            in_rect: [ix as f32, iy as f32, iw as f32, ih as f32],
            out_rect: [sx as f32, sy as f32, sw as f32, sh as f32],
            jitter: [
                frame.jitter_px[0],
                frame.jitter_px[1],
                if frame.history_ok { 1.0 } else { 0.0 },
                if motion_ok { 1.0 } else { 0.0 },
            ],
            params: ktaa::resolve_params(),
            hist: [
                1.0 / tw as f32,
                1.0 / th as f32,
                frame.ratio,
                band.unwrap_or(0) as f32,
            ],
            cur_inv: basis.unwrap_or(Mat4::IDENTITY).to_cols_array_2d(),
            prev_vp: prev_cam.unwrap_or(Mat4::IDENTITY).to_cols_array_2d(),
        };
        let read = t.last_hist;
        let write = 1 - read;
        let Some(pass) = t.pass.as_mut() else {
            return;
        };
        self.queue
            .write_buffer(&pass.ubuf, 0, bytemuck::cast_slice(&[u]));
        let Some(tg) = pass.targets.as_ref() else {
            return;
        };
        let aux = gbuf.as_ref().unwrap_or(&pass.dummy);
        let black = wgpu::Color::BLACK;
        if frame.upscaler
            && let Some(up) = t.upscaler.as_mut()
            && let Some([prep, blit]) = pass.upscale.clone()
        {
            let bg_prep = pass.bind(&self.device, &tg.scene_view, aux, &pass.dummy);
            let key = ((iw, ih), (sw, sh));
            let slot = &mut pass.targets.as_mut().expect("targets").up;
            if slot.as_ref().is_none_or(|u| u.key != key) {
                *slot = Some(UpscalerTargets::new(&self.device, key.0, key.1));
            }
            let tg = pass.targets.as_ref().expect("targets");
            let ut = tg.up.as_ref().expect("built above");
            draw_fullscreen(
                enc,
                "taa prep",
                &prep,
                &bg_prep,
                &[(&ut.color, black), (&ut.motion, black), (&ut.depth, black)],
                None,
            );
            let out = &ut.out;
            let inputs = UpscaleInputs {
                color: &ut.color,
                depth: &ut.depth,
                motion: &ut.motion,
                exposure: None,
                output: out,
                jitter_px: frame.jitter_px,
                reset: !frame.history_ok,
                render_size: (iw, ih),
                output_size: (sw, sh),
            };
            match up.encode(&self.device, enc, &inputs) {
                Ok(cb) => {
                    let next =
                        self.device
                            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                                label: Some("frame encoder (after upscaler)"),
                            });
                    let done = std::mem::replace(enc, next);
                    self.submit(std::iter::once(done.finish()).chain(cb));
                    let bg = pass.bind(&self.device, out, &pass.dummy, &pass.dummy);
                    draw_fullscreen(
                        enc,
                        "taa upscaler blit",
                        &blit,
                        &bg,
                        &[(present, clear)],
                        Some(frame.shown),
                    );
                    return;
                }
                Err(e) => {
                    log::warn!(
                        "temporal aa: {} failed ({e}); resolving with TAA",
                        up.name()
                    );
                    set_dlss_status(Some(e.clone()));
                    t.upscaler_unavailable = Some(e);
                    t.upscaler = None;
                }
            }
        }
        let tg = pass.targets.as_ref().expect("targets");
        let aux = gbuf.as_ref().unwrap_or(&pass.dummy);
        let bg = pass.bind(&self.device, &tg.scene_view, aux, &tg.hist_views[read]);
        draw_fullscreen(
            enc,
            "taa resolve",
            &pass.resolve,
            &bg,
            &[(present, clear), (&tg.hist_views[write], black)],
            Some(frame.shown),
        );
        t.last_hist = write;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taa_shader_parses_and_validates() {
        use wgpu::naga;
        let module = naga::front::wgsl::parse_str(TAA_SHADER_SRC).unwrap_or_else(|e| {
            panic!(
                "taa shader failed to parse: {}",
                e.emit_to_string(TAA_SHADER_SRC)
            )
        });
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("taa shader failed to validate: {e:?}"));
    }

    #[test]
    fn uniform_block_matches_the_wgsl_struct() {
        assert_eq!(std::mem::size_of::<TaaUniforms>(), 5 * 16 + 2 * 64);
    }

    /// Off is the faithful frame: no frame is staged for any target or
    /// mode, so no matrix is touched and no pass is encoded.
    #[test]
    fn off_and_psx_mode_never_run_the_pass() {
        for scene in [false, true] {
            for psx in [false, true] {
                assert!(!temporal_applies(TemporalAa::Off, psx, scene));
            }
            assert!(!temporal_applies(TemporalAa::Taa, true, scene));
            assert!(!temporal_applies(TemporalAa::Dlss, true, scene));
        }
        assert!(!temporal_applies(TemporalAa::Taa, false, false));
        assert!(temporal_applies(TemporalAa::Taa, false, true));
        assert!(temporal_applies(TemporalAa::Dlss, false, true));
    }

    #[test]
    fn the_internal_rect_scales_about_the_origin() {
        assert_eq!(internal_rect((0, 0, 1920, 1080), 1.0), (0, 0, 1920, 1080));
        assert_eq!(internal_rect((0, 0, 1920, 1080), 0.5), (0, 0, 960, 540));
        assert_eq!(internal_rect((160, 0, 1280, 960), 0.5), (80, 0, 640, 480));
        let jm = TemporalFrame {
            shown: (0, 0, 320, 240),
            internal: (0, 0, 320, 240),
            ratio: 1.0,
            jitter_px: [0.25, -0.25],
            jitter_ndc: ltaa::jitter_ndc([0.25, -0.25], (320, 240)),
            history_ok: false,
            upscaler: false,
            moves: true,
        }
        .jitter_matrix();
        // A point at the centre moves a quarter pixel right and up.
        let c = jm * glam::Vec4::new(0.0, 0.0, 0.5, 2.0);
        assert!((c.x / c.w - 0.5 / 320.0).abs() < 1e-6);
        assert!((c.y / c.w - 0.5 / 240.0).abs() < 1e-6);
    }
}
