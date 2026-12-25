//! The window surface and its device: instance, adapter, device + queue,
//! swapchain format and the configured surface.

use super::*;

/// The configured surface and the device it presents from.
pub(crate) struct SurfaceParts {
    /// What a surface lost with its window is made again from.
    pub(crate) instance: wgpu::Instance,
    /// The adapter in one line, as the log names it.
    pub(crate) adapter_line: String,
    /// The adapter's identity, which keys its pipeline cache.
    pub(crate) adapter_info: wgpu::AdapterInfo,
    /// `None` for [`open_offscreen`], which presents nothing.
    pub(crate) surface: Option<wgpu::Surface<'static>>,
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    pub(crate) config: wgpu::SurfaceConfiguration,
    /// The format the frame is viewed (and rendered) as; see
    /// [`choose_surface_format`].
    pub(crate) view_format: wgpu::TextureFormat,
    /// The temporal upscaler the device came up with (DLSS on a `dlss`
    /// build), if any.
    pub(crate) upscaler: Option<Box<dyn super::super::temporal_aa::TemporalUpscaler>>,
    /// Why there is none (`None` while there is).
    pub(crate) upscaler_reason: Option<String>,
}

/// Create the surface for `window`, request a device for it and configure
/// the swapchain at `width` x `height`.
///
/// A build with the `dlss` feature first tries the device DLSS needs - a
/// Vulkan instance and device carrying NGX's extensions on an NVIDIA
/// adapter ([`super::super::dlss`]) - and falls back to the ordinary device
/// when any step of that fails, recording why for the settings rows.
/// `LEGAIA_DLSS=0` skips the attempt.
pub(super) async fn open_surface<W>(window: Arc<W>, width: u32, height: u32) -> Result<SurfaceParts>
where
    W: wgpu::WindowHandle + wgpu::rwh::HasDisplayHandle + 'static,
{
    #[cfg(feature = "dlss")]
    let upscaler_reason = if std::env::var("LEGAIA_DLSS").is_ok_and(|v| v.trim() == "0") {
        Some("turned off by LEGAIA_DLSS=0".to_string())
    } else {
        match super::super::dlss::open_dlss_surface(window.clone(), width, height).await {
            Ok(parts) => return Ok(parts),
            Err(e) => {
                log::info!("dlss: not available ({e:#}); opening the ordinary device");
                Some(format!("{e:#}"))
            }
        }
    };
    #[cfg(not(feature = "dlss"))]
    let upscaler_reason = super::super::temporal_aa::dlss_build_reason();
    // No instance-wide display handle: the surface takes the window's own
    // (Vulkan, Metal and DX12 ignore the instance one; it matters only to a
    // GLES instance presenting on Wayland, which PRIMARY does not select).
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::PRIMARY,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let surface = instance
        .create_surface(window)
        .context("create wgpu surface")?;
    crate::profile::startup("instance + surface");
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: power_preference(),
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        })
        .await
        .context("request adapter")?;
    crate::profile::startup("adapter");
    let (device, queue) = adapter
        .request_device(&device_descriptor(&adapter))
        .await
        .context("request device")?;
    crate::profile::startup("device");
    let mut parts = configure_surface(instance, surface, &adapter, device, queue, width, height);
    parts.upscaler_reason = upscaler_reason;
    Ok(parts)
}

/// Which of several graphics cards every window and the launcher's pipeline
/// preparation ask for: the fast one. A laptop with two lists its integrated
/// one first under a low-power request, and that one draws a full-HD field
/// well under the display's rate. `LEGAIA_GPU=low` asks for the integrated one.
pub(crate) fn power_preference() -> wgpu::PowerPreference {
    power_preference_of(std::env::var("LEGAIA_GPU").ok().as_deref())
}

fn power_preference_of(value: Option<&str>) -> wgpu::PowerPreference {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("low" | "integrated") => wgpu::PowerPreference::LowPower,
        _ => wgpu::PowerPreference::HighPerformance,
    }
}

/// The device every host renders through: no optional features but the
/// pipeline cache where a host keeps one ([`super::super::pipes`]), the
/// downlevel limits raised to the adapter's texture sizes.
pub(crate) fn device_descriptor(adapter: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> {
    wgpu::DeviceDescriptor {
        label: Some("legaia engine device"),
        required_features: super::super::pipes::cache_features(adapter)
            | super::super::gpu_time::features(adapter),
        required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
        memory_hints: wgpu::MemoryHints::default(),
        trace: wgpu::Trace::Off,
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
    }
}

/// Log the adapter and configure `surface` on `device` at `width` x
/// `height`; no upscaler.
pub(crate) fn configure_surface(
    instance: wgpu::Instance,
    surface: wgpu::Surface<'static>,
    adapter: &wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    width: u32,
    height: u32,
) -> SurfaceParts {
    let info = adapter.get_info();
    let adapter_line = adapter_line(&info);
    legaia_app_theme::crash_report::set_gpu(&adapter_line);
    log::info!("wgpu adapter: {adapter_line}");

    let caps = surface.get_capabilities(adapter);
    #[cfg(feature = "test-control")]
    super::super::test_control::note_surface_usages(caps.usages);
    let (format, view_format) = choose_surface_format(&caps.formats);
    // `LEGAIA_VSYNC=off` uncaps the present rate so a profiling run reads the
    // engine's own frame cost rather than the display's refresh interval.
    // Default stays vsync'd (tear-free, and the sim is fixed-timestep anyway).
    let present_mode = if crate::profile::no_vsync() {
        wgpu::PresentMode::AutoNoVsync
    } else {
        wgpu::PresentMode::AutoVsync
    };
    let config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        // The backend's historical choice (sRGB for an 8-bit format): the
        // frame is written as PSX framebuffer bytes, see
        // `choose_surface_format`.
        color_space: wgpu::SurfaceColorSpace::Auto,
        width: width.max(1),
        height: height.max(1),
        present_mode,
        desired_maximum_frame_latency: 2,
        alpha_mode: caps.alpha_modes[0],
        view_formats: if view_format == format {
            vec![]
        } else {
            vec![view_format]
        },
    };
    {
        // Another renderer of this process can be warming up already.
        let _driver = super::super::pipes::driver_lock();
        surface.configure(&device, &config);
    }
    super::super::gpu_time::init(&device, &queue);
    SurfaceParts {
        instance,
        adapter_line,
        adapter_info: info,
        surface: Some(surface),
        device,
        queue,
        config,
        view_format,
        upscaler: None,
        upscaler_reason: super::super::temporal_aa::dlss_build_reason(),
    }
}

/// An adapter in one line: its name, type, backend and driver.
fn adapter_line(info: &wgpu::AdapterInfo) -> String {
    format!(
        "{} ({:?}, {:?} backend, driver {})",
        info.name,
        info.device_type,
        info.backend,
        // The version is in `driver_info`, where the backend gives one.
        format!("{} {}", info.driver, info.driver_info).trim()
    )
}

/// The adapter and device a window would get, with no window: what a run that
/// only fills the pipeline cache needs ([`Renderer::prepare_pipelines`]).
/// `format` is the view format the windows on this screen use.
pub(super) async fn open_offscreen(format: wgpu::TextureFormat) -> Result<SurfaceParts> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::PRIMARY,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: power_preference(),
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        })
        .await
        .context("request adapter")?;
    let (device, queue) = adapter
        .request_device(&device_descriptor(&adapter))
        .await
        .context("request device")?;
    let info = adapter.get_info();
    Ok(SurfaceParts {
        instance,
        adapter_line: adapter_line(&info),
        adapter_info: info,
        surface: None,
        device,
        queue,
        config: wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: 1,
            height: 1,
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![],
        },
        view_format: format,
        upscaler: None,
        upscaler_reason: super::super::temporal_aa::dlss_build_reason(),
    })
}

#[cfg(test)]
mod power_tests {
    use super::power_preference_of as of;
    use wgpu::PowerPreference::{HighPerformance, LowPower};

    #[test]
    fn the_fast_card_is_asked_for_unless_the_player_says_otherwise() {
        assert_eq!(of(None), HighPerformance);
        assert_eq!(of(Some("")), HighPerformance);
        assert_eq!(of(Some("high")), HighPerformance);
        assert_eq!(of(Some(" Low ")), LowPower);
        assert_eq!(of(Some("integrated")), LowPower);
    }
}
