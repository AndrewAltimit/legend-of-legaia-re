//! What the play window's test control server reads off the renderer
//! (`legaia_engine_shell::control`): the picture a frame handed to the
//! display, byte for byte, and GPU pass times on demand.
//!
//! [`Renderer::capture_rgba`] draws the frame a second time into a texture of
//! its own. A fault of the driver or of the window's own surface may not
//! happen in that second draw, so [`Renderer::ask_presented`] copies the
//! swapchain texture itself, after every pass and before the present.

use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Default)]
pub(super) struct PresentedCopy {
    asked: std::cell::Cell<bool>,
    got: std::cell::RefCell<Option<Result<CaptureImage>>>,
}

/// Whether the display's surface lets its textures be read.
static READABLE: AtomicBool = AtomicBool::new(false);

pub(super) fn note_surface_usages(usages: wgpu::TextureUsages) {
    READABLE.store(
        usages.contains(wgpu::TextureUsages::COPY_SRC),
        Ordering::Relaxed,
    );
}

impl Renderer {
    /// Copy the next frame presented; [`Self::take_presented`] has it once
    /// that frame is out. The surface is configured to be readable on the
    /// first call and stays so, and no earlier: a driver may lay a readable
    /// surface out differently. An error where the surface cannot be read.
    pub fn ask_presented(&mut self) -> Result<()> {
        let surface = self.surface.as_ref().context("no surface")?;
        anyhow::ensure!(
            READABLE.load(Ordering::Relaxed),
            "this display's surface cannot be read back"
        );
        if !self.config.usage.contains(wgpu::TextureUsages::COPY_SRC) {
            self.config.usage |= wgpu::TextureUsages::COPY_SRC;
            let _driver = pipes::driver_lock();
            surface.configure(&self.device, &self.config);
        }
        self.presented_copy.got.take();
        self.presented_copy.asked.set(true);
        Ok(())
    }

    /// The picture [`Self::ask_presented`] asked for, once.
    pub fn take_presented(&self) -> Option<Result<CaptureImage>> {
        self.presented_copy.got.take()
    }

    /// Whether the surface has been made readable.
    pub fn presented_readable(&self) -> bool {
        self.config.usage.contains(wgpu::TextureUsages::COPY_SRC)
    }

    pub(super) fn copy_presented(&self, tex: &wgpu::Texture) {
        // A frame acquired before the surface was made readable is not.
        if !self.presented_copy.asked.get() || !tex.usage().contains(wgpu::TextureUsages::COPY_SRC)
        {
            return;
        }
        self.presented_copy.asked.set(false);
        let (width, height) = (tex.width(), tex.height());
        let img = self
            .read_texture(tex, width, height, self.view_format)
            .map(|rgba| CaptureImage {
                rgba,
                width,
                height,
            });
        *self.presented_copy.got.borrow_mut() = Some(img);
    }

    /// Start timing every GPU pass; `false` where the device cannot.
    pub fn start_gpu_times(&self) -> bool {
        gpu_time::start()
    }

    /// Stop timing: mean milliseconds a frame by pass, as JSON.
    pub fn stop_gpu_times(&self) -> Option<String> {
        gpu_time::stop()
    }

    /// The driver's identity and the surface's shape, for a report.
    pub fn adapter_facts(&self) -> Vec<(&'static str, String)> {
        let i = self.device.adapter_info();
        vec![
            ("name", i.name.clone()),
            ("type", format!("{:?}", i.device_type)),
            ("backend", format!("{:?}", i.backend)),
            ("driver", i.driver.clone()),
            ("driver_info", i.driver_info.clone()),
            ("vendor", format!("{:#06x}", i.vendor)),
            ("device", format!("{:#06x}", i.device)),
            ("surface_format", format!("{:?}", self.config.format)),
            ("present_mode", format!("{:?}", self.config.present_mode)),
        ]
    }

    /// The renderer's own switches as they stand this frame, by name: what
    /// the picture was drawn with, whatever the options say.
    pub fn live_switches(&self) -> Vec<(&'static str, bool)> {
        vec![
            ("psx_mode", self.psx_mode.get()),
            ("dynamic_lighting", self.dyn_lighting.get()),
            ("lamp_shadows", self.dyn_shadows.get()),
            ("occlusion_fade", self.occl_fade.get()),
            ("ssao", self.ssao_on.get()),
            ("bloom", self.bloom_on.get()),
            ("ground_fog", self.fog_volume_active.get()),
        ]
    }
}
