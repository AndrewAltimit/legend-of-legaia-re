//! Offscreen readback: frame capture into RGBA and into the software VRAM.

use super::*;

/// A CPU-side RGBA8 readback of one rendered frame, produced by
/// [`Renderer::capture_rgba`]. `rgba` is exactly `width * height * 4`
/// bytes, row-major, top-to-bottom, no row padding.
#[derive(Debug, Clone)]
pub struct CaptureImage {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Cut an `(x, y, w, h)` window out of a captured frame. The caller has
/// bounded the window by the image.
fn crop_capture(img: &CaptureImage, x: u32, y: u32, w: u32, h: u32) -> CaptureImage {
    let stride = img.width as usize * 4;
    let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
    for row in y..y + h {
        let start = row as usize * stride + x as usize * 4;
        rgba.extend_from_slice(&img.rgba[start..start + w as usize * 4]);
    }
    CaptureImage {
        rgba,
        width: w,
        height: h,
    }
}

impl CaptureImage {
    /// Whether any pixel is not opaque. Every pass the frame encodes writes
    /// alpha `1` (the clear, and each blend state's alpha replaces), so a
    /// rendered frame is opaque everywhere; the damaged readback the
    /// harnesses have caught is a band of `(0, 0, 0, 0)` texels - tiles of
    /// the target the copy took before the frame had written them.
    pub fn has_unwritten_texels(&self) -> bool {
        self.rgba.as_chunks::<4>().0.iter().any(|px| px[3] != 0xFF)
    }
}

/// How many readbacks [`Renderer::capture_rgba_settled`] takes at most.
pub const SETTLED_CAPTURE_TRIES: usize = 8;

/// The first of [`SETTLED_CAPTURE_TRIES`] readbacks with every texel written,
/// else the last one.
fn first_opaque(mut read: impl FnMut() -> Result<CaptureImage>) -> Result<CaptureImage> {
    let mut img = read()?;
    for _ in 1..SETTLED_CAPTURE_TRIES {
        if !img.has_unwritten_texels() {
            break;
        }
        img = read()?;
    }
    Ok(img)
}

impl Renderer {
    /// Render one frame offscreen and land it in the **software PSX VRAM** at
    /// `dst`, quantised to BGR555 - the port's equivalent of the console's
    /// framebuffer living inside the same page textures are read from.
    ///
    /// This is what makes a drawn frame addressable as a texture. Retail's
    /// field-to-battle curtain slices a captured field frame into row and
    /// column strips and stretches them apart; its strips' texture pages
    /// decode to [`legaia_render_kernels::vram_capture::FIELD_CAPTURE_ROWS`] /
    /// `FIELD_CAPTURE_COLS`, so a caller reproducing that style captures into
    /// those rects and then draws the strips through
    /// [`RenderTarget::SceneWithScreenPrims`] (or `ScreenOverlay`) against the
    /// re-uploaded VRAM.
    ///
    /// The written page is the CPU-side [`Vram`], not a GPU-only copy, so the
    /// capture is equally visible to `Vram::move_image`, the VRAM parity
    /// oracle and `region_has_data`. Push it back to the GPU with
    /// [`Self::upload_vram`] before drawing against it.
    ///
    /// Cost: one offscreen frame plus a full readback and a resample, so this
    /// is a transition-frame primitive, not something to run every frame.
    pub fn capture_into_vram(
        &self,
        target: RenderTarget<'_>,
        vram: &mut Vram,
        dst: legaia_render_kernels::vram_capture::VramRect,
        opts: legaia_render_kernels::vram_capture::CaptureOpts,
    ) -> Result<usize> {
        let img = self.capture_scene_rgba(target)?;
        Ok(legaia_render_kernels::vram_capture::blit_rgba_into_vram(
            &img.rgba, img.width, img.height, vram, dst, opts,
        ))
    }

    /// [`Self::capture_rgba`], cropped to the scene viewport
    /// ([`Self::set_scene_viewport`]) when one is set: the picture the 3D
    /// pass drew, without the letterbox around it - the 4:3 stage column of
    /// a widened view ([`Self::set_stage_viewport`]). What a frame-into-VRAM
    /// capture wants - retail's framebuffer *is* the 320x240 display, so the
    /// bars are not part of it.
    pub fn capture_scene_rgba(&self, target: RenderTarget<'_>) -> Result<CaptureImage> {
        let img = self.capture_rgba(target)?;
        // A widened view (widescreen) captures its 4:3 stage column: the
        // projection is horizontal-plus, so that column is the display.
        let rect = match (self.scene_viewport.get(), self.stage_viewport.get()) {
            (Some(scene), Some(stage)) if scene.2 > stage.2 => Some(stage),
            (scene, _) => scene,
        };
        let Some((x, y, w, h)) = rect
            .filter(|&(x, y, w, h)| w > 0 && h > 0 && x + w <= img.width && y + h <= img.height)
        else {
            return Ok(img);
        };
        Ok(crop_capture(&img, x, y, w, h))
    }

    /// [`Self::capture_rgba`] cropped to the whole widened scene viewport
    /// (widescreen) and how many times the stage's width it is: the field
    /// frame the battle intro shatters, whose centred 4:3 column is what
    /// [`Self::capture_scene_rgba`] reads
    /// (`BattleIntro::land_capture_rgba_widened` lands the column where
    /// retail's capture lands and the margins beside it). Without a widened
    /// view it is [`Self::capture_scene_rgba`] with a widening of `1`.
    pub fn capture_view_rgba(&self, target: RenderTarget<'_>) -> Result<(CaptureImage, f32)> {
        let (Some(scene), Some(stage)) = (self.scene_viewport.get(), self.stage_viewport.get())
        else {
            return Ok((self.capture_scene_rgba(target)?, 1.0));
        };
        if scene.2 <= stage.2 || stage.2 == 0 {
            return Ok((self.capture_scene_rgba(target)?, 1.0));
        }
        let img = self.capture_rgba(target)?;
        let (x, y, w, h) = scene;
        if w == 0 || h == 0 || x + w > img.width || y + h > img.height {
            return Ok((img, 1.0));
        }
        Ok((crop_capture(&img, x, y, w, h), w as f32 / stage.2 as f32))
    }

    /// [`Self::capture_rgba`] read until it is a frame the scene drew: the
    /// first opaque readback ([`CaptureImage::has_unwritten_texels`]) that
    /// the next opaque one reproduces byte for byte, within
    /// [`SETTLED_CAPTURE_TRIES`] readbacks (the last opaque one otherwise,
    /// and the first one when none is opaque).
    ///
    /// Re-rendering an unchanged target is deterministic, yet under heavy
    /// GPU contention (the runners share one GPU) a readback has come back
    /// with tiles of its top rows still zero: a band of 1 to 16 rows whose
    /// lower edge steps every 32 columns, the rest byte-identical. Two
    /// consecutive readbacks can carry the same band, so agreement alone
    /// let it through; the alpha channel cannot be zero in a drawn frame.
    /// The retail-compare corpus scored `palma_summon_mid_cast` and
    /// `jedo_summon_mid_cast`, white flash frames, `0.036` low on such runs:
    /// the band is one stage row of black across the forty top blocks.
    pub fn capture_rgba_settled<'a>(
        &self,
        target: &dyn Fn() -> RenderTarget<'a>,
    ) -> Result<CaptureImage> {
        let mut last: Option<CaptureImage> = None;
        let mut last_err = None;
        for _ in 0..SETTLED_CAPTURE_TRIES {
            match self.capture_rgba(target()) {
                Ok(img) if img.has_unwritten_texels() => {
                    if last.is_none() {
                        last = Some(img);
                    }
                }
                Ok(img) => {
                    if let Some(prev) = &last
                        && !prev.has_unwritten_texels()
                        && prev.rgba == img.rgba
                    {
                        return Ok(img);
                    }
                    last = Some(img);
                }
                Err(e) => last_err = Some(e),
            }
        }
        match (last, last_err) {
            (Some(img), _) => Ok(img),
            (None, Some(e)) => Err(e),
            (None, None) => anyhow::bail!("no capture taken"),
        }
    }

    /// Hand the queue a frame's uploads without drawing anything. A frame's
    /// meshes are written through the queue, and only a submission flushes
    /// those writes and retires the buffers the last frame dropped: a capture
    /// child that skips [`Self::render`] for thousands of frames calls this
    /// instead, or it holds every frame's meshes until its capture.
    ///
    /// It opens a frame of the buffer pool as [`Self::render`] does. A pool
    /// left on one frame takes no dropped mesh buffer back into use: every
    /// frame makes its buffers anew, and the pool holds the old ones up to its
    /// cap, a quarter of a gigabyte of graphics memory a child.
    pub fn flush_frame_uploads(&self) {
        self.mesh_buffers.next_frame();
        self.flush_mesh_rewrites();
        self.submit(std::iter::empty());
        let _ = self.device.poll(wgpu::PollType::Poll);
    }

    /// [`Self::capture_rgba`] drawn once: the first readback that is opaque
    /// everywhere, within [`SETTLED_CAPTURE_TRIES`]. A recorder that takes
    /// every frame of a film reads here, where [`Self::capture_rgba_settled`]
    /// would draw each frame at least twice. The damage that function
    /// describes leaves transparent texels, which this one retries on too; what
    /// it gives up is the comparison of two drawings.
    pub fn capture_rgba_opaque<'a>(
        &self,
        target: &dyn Fn() -> RenderTarget<'a>,
    ) -> Result<CaptureImage> {
        first_opaque(|| self.capture_rgba(target()))
    }

    /// Whether [`Self::draw_kept_frame`] stands in for [`Self::render`]: the
    /// frame draws into the native target, and PSX mode keeps it for the
    /// frames that build on it ([`Self::set_frame_ring_keep`]).
    fn keeps_frames_unpresented(&self) -> bool {
        self.native.is_some()
            && self.psx_mode.get()
            && (self.frame_persist.get() || self.frame_ring_keep.get())
    }

    /// Draw a frame as [`Self::render`] does and keep it for the frames that
    /// build on it, without showing it: a capture child's window is seen by
    /// nobody, and its present waits for the display's refresh. Where no frame
    /// is kept (no native target, or PSX mode off) this is [`Self::render`].
    pub fn draw_kept_frame(&self, target: RenderTarget<'_>) -> Result<()> {
        match &self.native {
            Some(native) if self.keeps_frames_unpresented() => {
                self.mesh_buffers.next_frame();
                if self.frame_persist.get() {
                    self.load_persisted_frame(&native.texture);
                }
                self.encode_frame(target, &native.view)?;
                self.store_persisted_frame();
                super::super::gpu_time::end_frame(&self.device, &self.queue);
                Ok(())
            }
            _ => self.render(target),
        }
    }

    /// [`Self::draw_kept_frame`] and the frame it drew, read back as
    /// [`Self::capture_rgba_opaque`] reads one: one drawing where a capture
    /// and a kept frame are two. `None` where no frame is kept, with nothing
    /// drawn.
    pub fn capture_kept_frame<'a>(
        &self,
        target: &dyn Fn() -> RenderTarget<'a>,
    ) -> Option<Result<CaptureImage>> {
        let native = self
            .native
            .as_ref()
            .filter(|_| self.keeps_frames_unpresented())?;
        self.mesh_buffers.next_frame();
        // The ring takes the frame after it is read: a second try starts from
        // the same earlier frame.
        let img = first_opaque(|| {
            if self.frame_persist.get() {
                self.load_persisted_frame(&native.texture);
            }
            self.encode_frame(target(), &native.view)?;
            self.read_drawn_frame(&native.texture, native.width, native.height)
        });
        self.store_persisted_frame();
        super::super::gpu_time::end_frame(&self.device, &self.queue);
        Some(img)
    }

    /// Render one frame into an offscreen texture at the current surface
    /// size and read it back to a CPU RGBA8 buffer (no window / no present).
    /// This is the headless screenshot path - the deterministic replacement
    /// for scrapping the on-screen window with `scrot`. The returned image
    /// is exactly `width * height * 4` bytes, row-major, no padding.
    pub fn capture_rgba(&self, target: RenderTarget<'_>) -> Result<CaptureImage> {
        let (width, height) = self.target_size();
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("capture target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // UNORM, like the presented frame: a screenshot must read back the
            // exact bytes the window shows (see `choose_surface_format`).
            format: self.view_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        // A frame that builds on an earlier one starts from it, as the
        // presented frame will.
        if self.frame_persist.get() {
            self.load_persisted_frame(&tex);
        }
        self.encode_frame(target, &view)?;
        self.read_drawn_frame(&tex, width, height)
    }

    /// The frame just submitted into `tex`, as the window presents it.
    fn read_drawn_frame(
        &self,
        tex: &wgpu::Texture,
        width: u32,
        height: u32,
    ) -> Result<CaptureImage> {
        // Let the frame's own submission finish before the copy is encoded.
        // The queue orders the two, but under heavy GPU contention a
        // retail-compare readback has come back with whole 32-px-wide tile
        // columns of its top rows still zero - a black band of 1 to 15 rows
        // whose lower edge steps every 32 columns, the rest of the frame
        // byte-identical. Waiting here keeps the copy off tiles the frame
        // is still writing; the screenshot harness also re-reads until two
        // readbacks agree.
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .context("poll device for the captured frame")?;

        let mut rgba = self.read_texture(tex, width, height, self.view_format)?;
        // The frame as the window presents it (`fs_scanout15`).
        if self.scanout_15bit() {
            for px in rgba.as_chunks_mut::<4>().0 {
                for c in &mut px[..3] {
                    *c = psx_blend::scanout15(*c);
                }
            }
        }
        Ok(CaptureImage {
            rgba,
            width,
            height,
        })
    }

    /// `tex`'s bytes as tightly packed RGBA8. The texture carries
    /// `COPY_SRC` and holds `width` x `height` texels of `format`.
    pub(in crate::renderer) fn read_texture(
        &self,
        tex: &wgpu::Texture,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
    ) -> Result<Vec<u8>> {
        // copy_texture_to_buffer requires bytes_per_row aligned to 256.
        let bpp = 4u32;
        let unpadded = width * bpp;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded = unpadded.div_ceil(align) * align;
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("capture readback"),
            size: (padded as u64) * (height as u64),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("capture encoder"),
            });
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.submit(std::iter::once(enc.finish()));

        let (tx, rx) = std::sync::mpsc::channel();
        buf.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .context("poll device for capture readback")?;
        rx.recv()
            .context("capture readback channel closed")?
            .context("map capture readback buffer")?;

        let data = buf
            .slice(..)
            .get_mapped_range()
            .context("view the mapped capture readback")?;
        // Swizzle BGRA->RGBA when the surface uses a Bgra format (typical on
        // desktop swapchains); Rgba formats pass through unchanged.
        let bgra = matches!(
            format,
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
        );
        let mut rgba = Vec::with_capacity((unpadded as usize) * (height as usize));
        for row in 0..height as usize {
            let start = row * padded as usize;
            let line = &data[start..start + unpadded as usize];
            if bgra {
                for px in line.as_chunks::<4>().0 {
                    rgba.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
                }
            } else {
                rgba.extend_from_slice(line);
            }
        }
        drop(data);
        buf.unmap();
        Ok(rgba)
    }
}
