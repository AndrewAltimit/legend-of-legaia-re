//! GPU-resident render resources ([`UploadedTexture`], [`UploadedMesh`],
//! [`UploadedVram`], ...) and the [`Renderer`] pipeline host. Extracted
//! from the crate root; see the crate-level docs for the pipeline overview.

use crate::shaders::*;
use crate::*;
use anyhow::{Context, Result};
use glam::Mat4;
use psx_tim::{VRAM_HEIGHT, VRAM_WIDTH, Vram};
use std::sync::Arc;
use wgpu::util::DeviceExt;

// --- lane L ---
pub mod bloom;
mod buffer_pool;
mod construct;
#[cfg(test)]
pub(crate) use construct::overlay_attributes;
mod depth;
pub mod display_filter;
#[cfg(feature = "dlss")]
mod dlss;
mod field_ripple;
mod fog_volume;
mod gpu_guard;
pub(crate) mod gpu_time;
mod letterbox;
mod look;
mod native_target;
mod pcsx_wrap;
#[cfg(feature = "test-control")]
mod test_control;
#[cfg(test)]
pub(crate) use gpu_guard::guarded_source;
pub use gpu_guard::{GuardLevel, gpu_guard_level, gpu_workaround_notice, note_app_suspended};
mod pipeline_probe;
mod pipeline_store;
pub(crate) mod pipes;
use look::{Look, PerLook, look_source};
pub use pipeline_probe::{ShaderWorkaround, run_pipeline_probe};
use pipes::{Module, Pipe, PipeKeeper, Pipes};
pub use pipes::{
    PipelineTier, frames_wait_for_warmup, hold_warmup, set_pipeline_cache_dir,
    set_pipeline_cache_dir_unguarded, skip_other_look, stop_pipeline_warmup,
};
pub mod post_fx;
mod render;
#[cfg(test)]
pub(crate) use render::texel_tie_nudge;
#[cfg(test)]
pub(crate) use render::{OVERLAY_VERTEX_STRIDE, TEXT_VERTEX_STRIDE, overlay_vertices};
pub mod ssao;
mod stage_links;
#[cfg(test)]
pub(crate) use stage_links::{
    fx_source as stage_fx_source, key_vram_source as stage_key_vram_source,
};
mod state;
pub mod temporal_aa;
mod upload;
mod uploaded;
mod view_cull;
mod window_overlay;
mod window_surface;
pub use window_surface::WINDOW_REFUSED;

/// Re-exported for `tests::color_space`; `new_async` calls it via `construct`.
#[cfg(test)]
pub(crate) use construct::choose_surface_format;
use depth::*;
pub use depth::{FAR_BUCKET_DEPTH, pin_to_far_bucket, pin_to_far_bucket_layer};
#[cfg(test)]
pub(crate) use depth::{SHADOW_COMPARE_BIAS, SHADOW_MAP_DIM};
pub use fog_volume::{FogGroundTexture, FogVolumeDraw};
// The fog sheets' WGSL, for the host-parity test that evaluates it.
#[cfg(test)]
pub(crate) use fog_volume::FOG_SHADER_SRC;
// The bloom passes' WGSL, for the host-parity test.
#[cfg(test)]
pub(crate) use bloom::BLOOM_SHADER_SRC;
// The display filter's WGSL, for the host-parity test.
#[cfg(test)]
pub(crate) use display_filter::DISPLAY_FILTER_SHADER_SRC;
pub use display_filter::DisplayFilter;
pub(crate) use letterbox::letterbox_scale;
pub use native_target::{PSX_DISPLAY_SIZE, PsxTexelRule, layout_size_for};
// The spatial post-processing passes' WGSL, for the host-parity test.
#[cfg(test)]
pub(crate) use post_fx::POST_FX_SHADER_SRC;
pub use render::CaptureImage;
pub use state::*;
// The temporal resolve's WGSL, for the host-parity test.
#[cfg(test)]
pub(crate) use temporal_aa::TAA_SHADER_SRC;
pub use temporal_aa::{TemporalUpscaler, UpscaleInputs, dlss_unavailable_reason};
pub use uploaded::*;
pub use window_overlay::WindowOverlayQuad;

/// Bytes per vertex of a VRAM mesh: position, UV, CBA/TSB, normal, prim
/// colour, the two-vec4 flat bucket-depth reference
/// ([`Renderer::upload_vram_mesh_with_flat_refs`]), and the primitive's
/// corners for retail's per-primitive near reject
/// ([`legaia_render_kernels::prim_near_reject`], [`PRIM_REF_BYTES`]).
pub(crate) const VRAM_VERTEX_STRIDE: u64 = 68 + PRIM_REF_BYTES;

/// Byte stride of one glow-sprite vertex: position (3 x f32) + falloff uv
/// (2 x f32) + additive colour / kind (4 x f32).
const GLOW_VERTEX_STRIDE: u64 = 36;

/// A VRAM-mesh corner's third UV byte when the corner leaves its draw's cue
/// (`SceneDraw::cue`, the frame cue) out: the vertex and fragment stages run
/// no cue on it. A battle body's Rot-dimmed limb is the case - retail's body
/// draw `FUN_80048A08` hands such an object the Rot colour word and blend
/// `0xC00` in place of the body's own `+0x74` / `+0x78` (`0x80048D68..
/// 0x80048DA8`), the pair the host stages as the whole draw's cue, so the
/// corner colour carries the Rot cue baked
/// (`legaia_engine_battle_vm::battle_actor_draw::LimbDimPlan`) and takes no
/// second one.
pub const VERTEX_CUE_SKIP: u8 = 1;

/// [`VERTEX_CUE_SKIP`] on a colour mesh: the blend word's bit 16, above
/// every bit of the TSB-shaped word ([`Renderer::upload_color_mesh_cue_skipped`]).
pub const BLEND_CUE_SKIP: u32 = 0x1_0000;

/// Bytes per vertex of a colour mesh: position, colour, blend word, and the
/// primitive-corner record.
pub(crate) const COLOR_VERTEX_STRIDE: u64 = 20 + PRIM_REF_BYTES;

/// Bytes of one per-vertex primitive-corner record: `vec4` (corner 0 +
/// count) and three `vec3` corners.
pub(crate) const PRIM_REF_BYTES: u64 = 52;

/// The four vertex attributes (locations 7..=10) carrying a primitive-corner
/// record that starts at byte `base` of the vertex.
pub(crate) const fn prim_ref_attributes(base: u64) -> [wgpu::VertexAttribute; 4] {
    [
        wgpu::VertexAttribute {
            offset: base,
            shader_location: 7,
            format: wgpu::VertexFormat::Float32x4,
        },
        wgpu::VertexAttribute {
            offset: base + 16,
            shader_location: 8,
            format: wgpu::VertexFormat::Float32x3,
        },
        wgpu::VertexAttribute {
            offset: base + 28,
            shader_location: 9,
            format: wgpu::VertexFormat::Float32x3,
        },
        wgpu::VertexAttribute {
            offset: base + 40,
            shader_location: 10,
            format: wgpu::VertexFormat::Float32x3,
        },
    ]
}
