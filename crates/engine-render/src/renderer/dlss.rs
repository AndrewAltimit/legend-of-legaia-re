//! NVIDIA DLSS Super Resolution as a temporal-AA backend (an enhancement,
//! NOT retail), through `dlss_wgpu` over wgpu's Vulkan backend. Built only
//! with the `dlss` feature; see `crates/engine-shell/README.md#dlss-builds` for the
//! SDK, the runtime library and its licence text.
//!
//! [`open_dlss_surface`] opens the device DLSS needs: a Vulkan instance and
//! device created through `dlss_wgpu` (which add NGX's instance and device
//! extensions) on an NVIDIA adapter, then the NGX SDK on it. Any step that
//! fails hands the renderer back to the ordinary device with the reason,
//! which the settings rows show as "DLSS (unavailable: reason)", and a
//! `Dlss` setting resolves with the engine's TAA.
//!
//! [`Dlss`] is the [`TemporalUpscaler`] the temporal pass hands its prep
//! outputs to: the colour, the inverted depth (`InvertedDepth`), the motion
//! at the render size (`LowResolutionMotionVectors`, scaled from render-rect
//! UV to pixels), the jitter and the reset flag. No `dlss_wgpu` type leaves
//! this module.

use super::construct::{SurfaceParts, configure_surface, device_descriptor};
use super::temporal_aa::{TemporalUpscaler, UpscaleInputs};
use super::window_surface::make_surface;
use super::*;
use dlss_wgpu::super_resolution::{
    DlssSuperResolution, DlssSuperResolutionExposure, DlssSuperResolutionRenderParameters,
};
use dlss_wgpu::{DlssFeatureFlags, DlssPerfQualityMode, DlssSdk, FeatureSupport};
use legaia_engine_camera::temporal_aa::{UpscaleQuality, internal_size};
use std::sync::Mutex;

/// The project id NGX identifies the engine by (a custom engine has one in
/// place of an NVIDIA-issued application id).
const PROJECT_ID: &str = "5d0c3a61-7f2e-4b49-9a8e-2c41e7b6f0d3";

/// PCI vendor id of NVIDIA.
const NVIDIA_VENDOR: u32 = 0x10DE;

fn project_id() -> uuid::Uuid {
    uuid::Uuid::parse_str(PROJECT_ID).expect("a constant uuid")
}

/// DLSS's quality mode for the engine's upscale ladder.
fn perf_mode(q: UpscaleQuality) -> DlssPerfQualityMode {
    match q {
        UpscaleQuality::Native => DlssPerfQualityMode::Dlaa,
        UpscaleQuality::Quality => DlssPerfQualityMode::Quality,
        UpscaleQuality::Balanced => DlssPerfQualityMode::Balanced,
        UpscaleQuality::Performance => DlssPerfQualityMode::Performance,
        UpscaleQuality::UltraPerformance => DlssPerfQualityMode::UltraPerformance,
    }
}

/// The sign the jitter is handed to NGX with: `+1` hands it the offset the
/// projection moved the geometry by (`LEGAIA_DLSS_JITTER_SIGN=-1` flips it,
/// for checking the convention on hardware).
fn jitter_sign() -> f32 {
    match std::env::var("LEGAIA_DLSS_JITTER_SIGN").as_deref() {
        Ok("-1") => -1.0,
        _ => 1.0,
    }
}

/// Open the window's surface on a DLSS-capable device, with the [`Dlss`]
/// backend; `Err` names the step that failed (the caller falls back to the
/// ordinary device).
pub(crate) async fn open_dlss_surface<W>(
    window: Arc<W>,
    width: u32,
    height: u32,
) -> Result<SurfaceParts>
where
    W: wgpu::WindowHandle + wgpu::rwh::HasDisplayHandle + 'static,
{
    let pid = project_id();
    let mut support = FeatureSupport::default();
    let instance = dlss_wgpu::create_instance(
        pid,
        &wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        },
        &mut support,
    )
    .map_err(|e| anyhow::anyhow!("no Vulkan instance for DLSS: {e}"))?;
    if !support.super_resolution_supported {
        anyhow::bail!("the Vulkan driver lacks DLSS's instance extensions");
    }
    let make = make_surface(window);
    let surface = make(&instance)?;
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        })
        .await
        .map_err(|e| anyhow::anyhow!("no Vulkan adapter: {e}"))?;
    let info = adapter.get_info();
    if info.vendor != NVIDIA_VENDOR {
        anyhow::bail!("not an NVIDIA graphics card ({})", info.name);
    }
    let desc = device_descriptor(&adapter);
    let limits = desc.required_limits.clone();
    let (device, queue) =
        dlss_wgpu::request_device(pid, &adapter, &desc, &mut support, Some(limits))
            .map_err(|e| anyhow::anyhow!("no DLSS device: {e}"))?;
    let mut parts = configure_surface(
        instance.clone(),
        (surface, make),
        &adapter,
        device.clone(),
        queue,
        (width, height),
    )
    .await?;
    if !support.super_resolution_supported {
        // The device stands; it just cannot run DLSS.
        parts.upscaler_reason = Some(format!("{} has no DLSS (needs an RTX card)", info.name));
        return Ok(parts);
    }
    match DlssSdk::new(pid, device) {
        Ok(sdk) => {
            log::info!("dlss: NGX up on {}", info.name);
            parts.upscaler = Some(Box::new(Dlss {
                sdk,
                adapter,
                ctx: None,
            }));
            parts.upscaler_reason = None;
        }
        Err(e) => parts.upscaler_reason = Some(format!("NGX did not start: {e}")),
    }
    Ok(parts)
}

/// The NGX feature for one output size and quality.
struct DlssContext {
    shown: (u32, u32),
    quality: UpscaleQuality,
    feature: DlssSuperResolution,
    /// The render size in use.
    render: (u32, u32),
}

/// The DLSS backend: the SDK, the adapter NGX's resources are described
/// against, and the feature for the current output size and quality.
pub(crate) struct Dlss {
    sdk: Arc<Mutex<DlssSdk>>,
    adapter: wgpu::Adapter,
    ctx: Option<DlssContext>,
}

impl TemporalUpscaler for Dlss {
    fn name(&self) -> &'static str {
        "DLSS"
    }

    fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        shown: (u32, u32),
        quality: UpscaleQuality,
    ) -> Result<(u32, u32), String> {
        if let Some(c) = &self.ctx
            && c.shown == shown
            && c.quality == quality
        {
            return Ok(c.render);
        }
        // NGX refuses a second feature with identical parameters: the old
        // one goes first.
        self.ctx = None;
        let flags = DlssFeatureFlags::LowResolutionMotionVectors | DlssFeatureFlags::InvertedDepth;
        let feature = DlssSuperResolution::new(
            [shown.0, shown.1],
            perf_mode(quality),
            flags,
            Arc::clone(&self.sdk),
            device,
            queue,
        )
        .map_err(|e| format!("DLSS feature: {e}"))?;
        // The engine's own ladder, held inside the range NGX accepts for the
        // mode (its `render_resolution` is not the optimal size before
        // dlss_wgpu 6.0.1).
        let range = feature.render_resolution_range();
        let (lo, hi) = (*range.start(), *range.end());
        let want = internal_size(shown, quality.ratio());
        let render = (want.0.clamp(lo[0], hi[0]), want.1.clamp(lo[1], hi[1]));
        self.ctx = Some(DlssContext {
            shown,
            quality,
            feature,
            render,
        });
        Ok(render)
    }

    fn encode(
        &mut self,
        _device: &wgpu::Device,
        enc: &mut wgpu::CommandEncoder,
        inputs: &UpscaleInputs<'_>,
    ) -> Result<Option<wgpu::CommandBuffer>, String> {
        let Some(DlssContext { feature, .. }) = self.ctx.as_mut() else {
            return Err("DLSS feature not prepared".to_string());
        };
        let (rw, rh) = inputs.render_size;
        let sign = jitter_sign();
        let params = DlssSuperResolutionRenderParameters {
            color: inputs.color,
            depth: inputs.depth,
            motion_vectors: inputs.motion,
            exposure: match inputs.exposure {
                Some(exposure) => DlssSuperResolutionExposure::Manual {
                    exposure,
                    exposure_scale: None,
                    pre_exposure: None,
                },
                None => DlssSuperResolutionExposure::Automatic,
            },
            bias: None,
            dlss_output: inputs.output,
            reset: inputs.reset,
            jitter_offset: [inputs.jitter_px[0] * sign, inputs.jitter_px[1] * sign],
            partial_texture_size: Some([rw, rh]),
            // Motion is previous minus current in render-rect UV, top-down:
            // the render size turns it into the pixels NGX reads.
            motion_vector_scale: Some([rw as f32, rh as f32]),
        };
        feature
            .render(params, enc, &self.adapter)
            .map(Some)
            .map_err(|e| format!("DLSS evaluate: {e}"))
    }
}
