//! The native-resolution frame target: every pass of a frame drawn into an
//! offscreen texture the size of the PSX display, then presented fitted to
//! the window.
//!
//! Retail's GPU rasterises at the display's own size - `320 x 240` in every
//! mode the engine draws - and each stage pixel is one primitive's. Drawn at
//! a window-sized target the host covers a framebuffer pixel wherever a
//! triangle crosses one of its sample points, a supersample of the stage
//! pixel, so thin geometry and every edge land on different pixels. With
//! this target on, the frame *is* the display: the 3D pass, the screen
//! primitives, the text / sprite overlays and the fades all draw at stage
//! scale 1, and the window only magnifies the finished picture.
//!
//! The hosts lay their 2D out against [`Renderer::surface_size`], which
//! reports the native size while the target is on, so nothing above the
//! renderer needs to know the window is larger.

use super::*;
use legaia_render_kernels::display_filter::filtered_present_rect;

/// The PSX display the native target reproduces: the `320 x 240` screen
/// the GTE projects onto, the stage every host draws in.
pub const PSX_DISPLAY_SIZE: (u32, u32) = (320, 240);

/// Which texel PSX mode on the native target takes for a fragment's UV.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PsxTexelRule {
    /// The console's: the UV at the integer sample point plus half a texel
    /// on both axes (the GPU's interpolators start from the vertex value
    /// plus one half), so the texel is the UV rounded. Mednafen captures
    /// match it.
    #[default]
    Gpu,
    /// PCSX-Redux's software GPU: no half-texel bias - the texel at the
    /// pixel centre along the row and at the row itself. Not a player mode:
    /// the retail-compare image child takes it on a PCSX-Redux capture, so
    /// the score measures the engine and not that emulator's rasteriser
    /// (`LEGAIA_PSX_CAPTURE_RASTER=pcsx-redux`).
    PcsxRedux,
}

use legaia_render_kernels::frame_persist::{self, FRAME_RING_SLOTS};

/// How far back a persisting frame reads by default: two pages at frame step
/// `4` ([`Renderer::set_frame_persist_depth`]).
pub(crate) const FRAME_PERSIST_VSYNCS: usize = frame_persist::DEFAULT_PERSIST_VSYNCS;

fn copy_frame(
    enc: &mut wgpu::CommandEncoder,
    from: &wgpu::Texture,
    to: &wgpu::Texture,
    native: &NativeTarget,
) {
    enc.copy_texture_to_texture(
        from.as_image_copy(),
        to.as_image_copy(),
        wgpu::Extent3d {
            width: native.width,
            height: native.height,
            depth_or_array_layers: 1,
        },
    );
}

/// The offscreen frame of [`Renderer::set_native_resolution`].
pub(crate) struct NativeTarget {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) texture: wgpu::Texture,
    pub(super) view: wgpu::TextureView,
    /// The frame as the blit pipeline's group 0 (texture + nearest sampler).
    pub(super) blit_bg: wgpu::BindGroup,
    /// The frame as the display filter's source, built on the first
    /// filtered present (`renderer::display_filter`).
    pub(super) filter_bg: std::cell::OnceCell<wgpu::BindGroup>,
}

/// The size a clean (non-PSX) window lays its frame out in when the 320x240
/// stage does not fit it a whole number of times (`1920 x 1080` holds it 4.5
/// times): the window's shape with the stage at the nearest whole step, so
/// every 2D surface keeps its whole-pixel grid. The renderer draws at the
/// window's own size and maps this layout onto all of it
/// ([`Renderer::set_layout_size`]): the 3D pass rasterises at full
/// resolution, and the 2D quads are magnified by the odd fraction with their
/// texels box-filtered, so columns stay even. `None`: the stage fits whole
/// and the window is its own layout.
///
/// The short axis is exactly the stage's; the long one rounds to an even
/// count, which keeps the stage centred on a pixel boundary.
pub fn layout_size_for(sw: u32, sh: u32) -> Option<(u32, u32)> {
    let (pw, ph) = PSX_DISPLAY_SIZE;
    let (sw, sh) = (sw.max(1), sh.max(1));
    let (fx, fy) = (f64::from(sw) / f64::from(pw), f64::from(sh) / f64::from(ph));
    let fit = fx.min(fy);
    // Half way between two steps takes the lower: 1080 lines lay out as 960.
    let step = (fit - 0.5).ceil().max(1.0);
    if fit == step {
        return None;
    }
    let even = |v: f64| ((v / 2.0).round() * 2.0) as u32;
    let n = step as u32;
    Some(if fy <= fx {
        (even(f64::from(sw) / fit * step).max(pw * n), ph * n)
    } else {
        (pw * n, even(f64::from(sh) / fit * step).max(ph * n))
    })
}

/// The centred rect a `(nw, nh)` frame is presented in on a `(sw, sh)`
/// surface: the largest fit at the frame's shape, or with `whole_steps`
/// (*Pixel-exact scaling*) the largest whole multiple the surface holds.
pub(crate) fn native_present_rect(
    sw: u32,
    sh: u32,
    nw: u32,
    nh: u32,
    whole_steps: bool,
) -> (f32, f32, f32, f32) {
    filtered_present_rect(sw, sh, nw, nh, whole_steps)
}

/// [`native_present_rect`] for a frame whose pixels are `k` times narrower
/// than tall-for-tall stage pixels (the slot machine's 640-wide display on a
/// `640 x 240` target, `k = 2`): laid out as the `nw / k`-wide picture the
/// display shows, then stretched over its pixels.
pub(crate) fn native_present_rect_wide(
    (sw, sh): (u32, u32),
    (nw, nh): (u32, u32),
    k: u32,
    whole_steps: bool,
) -> (f32, f32, f32, f32) {
    native_present_rect(sw, sh, (nw / k.max(1)).max(1), nh, whole_steps)
}

/// The inverse of [`native_present_rect_wide`]: window pixel `(x, y)` in the
/// pixels of the `(nw, nh)` frame shown on an `(sw, sh)` surface.
fn window_to_native(
    (x, y): (f64, f64),
    (sw, sh): (u32, u32),
    (nw, nh): (u32, u32),
    k: u32,
    whole_steps: bool,
) -> (f64, f64) {
    let (rx, ry, rw, rh) = native_present_rect_wide((sw, sh), (nw, nh), k, whole_steps);
    (
        (x - f64::from(rx)) * f64::from(nw) / f64::from(rw.max(1.0)),
        (y - f64::from(ry)) * f64::from(nh) / f64::from(rh.max(1.0)),
    )
}

impl Renderer {
    /// Draw every frame at a native `(width, height)` target and present it
    /// fitted to the window (`Some`: nearest-neighbour at a whole step,
    /// sharp-bilinear between two), or straight onto
    /// the surface at its own size (`None`, the default). PSX mode
    /// ([`Self::set_psx_mode`]) is meant to run on it: the vertex snap, the
    /// fill rule and the dither are retail's only at stage scale 1.
    ///
    /// While it is on, [`Self::surface_size`] and every capture
    /// ([`Self::capture_rgba`]) are the native size; the window's own size is
    /// [`Self::presented_size`].
    pub fn set_native_resolution(&mut self, size: Option<(u32, u32)>) {
        self.native = size.map(|(w, h)| self.build_native_target(w.max(1), h.max(1)));
        self.frame_ring.borrow_mut().clear();
        self.frame_ring_next.set(0);
        let (w, h) = self.target_size();
        self.depth_view = create_depth_view(&self.device, w, h);
        self.prefer_look();
    }

    /// The native target's size, when one is set.
    pub fn native_resolution(&self) -> Option<(u32, u32)> {
        self.native.as_ref().map(|n| (n.width, n.height))
    }

    /// The window surface's own size, whatever the frame is drawn at.
    pub fn presented_size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    /// Where window pixel `(x, y)` falls on the frame, in the pixels the
    /// frame's passes draw at: a click on the window, as a place in the
    /// picture. Outside the presented rect it runs past the frame's edges.
    pub fn window_to_frame(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let (sw, sh) = self.presented_size();
        let Some((nw, nh)) = self.native_resolution() else {
            let (lw, lh) = self.surface_size();
            return (
                x * f64::from(lw) / f64::from(sw.max(1)),
                y * f64::from(lh) / f64::from(sh.max(1)),
            );
        };
        window_to_native(
            (x, y),
            (sw, sh),
            (nw, nh),
            self.native_columns_per_pixel(),
            self.display_filter_whole_steps.get(),
        )
    }

    /// Lay the coming frames out in `size` ([`layout_size_for`]) while they
    /// draw at the window's own size; `None` lays them out in the window's
    /// pixels. [`Self::surface_size`], [`Self::set_scene_viewport`] and every
    /// overlay's rectangles are then in layout pixels. Set aside while a
    /// native target is on, whose frame is its own layout.
    pub fn set_layout_size(&self, size: Option<(u32, u32)>) {
        self.layout.set(size);
    }

    /// The layout in force: [`Self::set_layout_size`]'s, off a native target.
    pub(crate) fn layout_override(&self) -> Option<(u32, u32)> {
        self.layout.get().filter(|_| self.native.is_none())
    }

    /// Whether the 2D layers are magnified by an odd fraction this frame and
    /// box-filter their texels.
    pub(crate) fn layout_is_fractional(&self) -> bool {
        self.layout_override()
            .is_some_and(|l| l != self.target_size())
    }

    /// A layout rect in the pixels the frame draws at, its edges rounded so
    /// rects that meet still do.
    pub(crate) fn layout_rect_to_target(
        &self,
        (x, y, w, h): (u32, u32, u32, u32),
    ) -> (u32, u32, u32, u32) {
        let Some((lw, lh)) = self.layout_override() else {
            return (x, y, w, h);
        };
        let (tw, th) = self.target_size();
        let map = |v: u32, t: u32, l: u32| {
            ((u64::from(v) * u64::from(t) * 2 + u64::from(l)) / (u64::from(l) * 2)) as u32
        };
        let (x0, x1) = (map(x, tw, lw), map(x + w, tw, lw));
        let (y0, y1) = (map(y, th, lh), map(y + h, th, lh));
        (x0, y0, x1 - x0, y1 - y0)
    }

    /// How many target columns one presented stage column holds: `2` while
    /// the native target carries the slot machine's 640-wide display
    /// ([`Self::set_screen_display_width`]), `1` otherwise - and `1` for the
    /// boot pass's 640x480 display, whose rows double with its columns
    /// ([`Self::set_screen_display_height`]).
    pub(crate) fn native_columns_per_pixel(&self) -> u32 {
        let tall = (self.screen_display_h.get()
            / legaia_render_kernels::vram_capture::PSX_SCREEN_HEIGHT as u32)
            .max(1);
        let wide = self.screen_display_w.get()
            / legaia_render_kernels::vram_capture::PSX_SCREEN_WIDTH as u32
            / tall;
        match self.native.as_ref() {
            Some(n) if wide > 1 && n.width >= wide * 320 => wide,
            _ => 1,
        }
    }

    /// The size every pass of a frame draws at: the native target's when
    /// one is set, the surface's otherwise.
    pub(crate) fn target_size(&self) -> (u32, u32) {
        self.native_resolution()
            .unwrap_or((self.config.width, self.config.height))
    }

    fn build_native_target(&self, width: u32, height: u32) -> NativeTarget {
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("native frame target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // The attachment format every pipeline renders through, so the
            // passes draw into it unchanged and the blit copies its bytes.
            format: self.view_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let blit_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("native frame blit bg"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    // Nearest: each stage pixel becomes a solid block.
                    resource: wgpu::BindingResource::Sampler(&self.text_sampler),
                },
            ],
        });
        NativeTarget {
            width,
            height,
            texture: tex,
            view,
            blit_bg,
            filter_bg: std::cell::OnceCell::new(),
        }
    }

    /// Build the coming frames on the pixels an earlier one left instead of a
    /// clear, as retail's battle frames do: its draw environment never clears,
    /// so whatever a frame's opaque draws leave uncovered still holds the buffer
    /// from an earlier frame. Only the native target outlives its frame; on any
    /// other target this does nothing.
    ///
    /// Retail's "earlier frame" is the same page two game frames back, which at
    /// the frame step a heavy arm runs at (`4`) is eight vsyncs. The engine
    /// draws one frame a vsync, so each frame builds on the one
    /// [`FRAME_PERSIST_VSYNCS`] back: built on the last frame, an additive layer
    /// fills the buffer eight times too fast.
    ///
    /// The depth is two battle frames' worth of vsyncs, which a host passes
    /// ([`Self::set_frame_persist_depth`]).
    ///
    /// A ring kept since before the run ([`Self::set_frame_ring_keep`]) already
    /// holds the frames it reads; otherwise the run starts on copies of the
    /// last frame.
    pub fn set_frame_persist(&self, on: bool) {
        let was = self.frame_persist.replace(on);
        if on && !was && !self.frame_ring_keep.get() && self.psx_mode.get() {
            self.seed_frame_ring();
        }
    }

    /// What a [`RenderTarget::Texture`](super::RenderTarget::Texture) or
    /// [`RenderTarget::Clear`](super::RenderTarget::Clear) frame shows where
    /// it draws nothing: black for a movie's bars, or (the default) the dark
    /// backdrop the asset viewers put behind a texture.
    pub fn set_black_backdrop(&self, on: bool) {
        self.black_backdrop.set(on);
    }

    /// How many presented frames back a persisting frame reads: retail's same
    /// page two battle frames back, so twice the span of the frame the engine
    /// runs. A frame that overruns its step (a pass under a streaming clip
    /// runs one vsync past it) spans more vsyncs, and read at the step's eight
    /// a frame built on a page one frame newer than retail's: Genocidal
    /// Cannon's arm 6 decays its white a frame ahead at span `5`. Clamped to
    /// the ring.
    pub fn set_frame_persist_depth(&self, vsyncs: u64) {
        self.frame_persist_depth
            .set(frame_persist::persist_depth(vsyncs));
    }

    /// Keep every presented frame in the ring while `keep` holds, persisting
    /// or not. Retail's page two game frames back is whatever that frame
    /// drew, armed wash or clear: a cast whose arm arms the wash on its
    /// second pass builds that pass on the frame before the arm, not on the
    /// arm's first. Seeded from the last frame, the run's first frames read
    /// the one frame the target held (Thunder Storm's arm 4 stood its second
    /// pass on its first pass's white). Hosts keep it while a cast module is
    /// resident.
    pub fn set_frame_ring_keep(&self, keep: bool) {
        let was = self.frame_ring_keep.replace(keep);
        if keep && !was && !self.frame_persist.get() && self.psx_mode.get() {
            self.seed_frame_ring();
        }
    }

    /// The ring takes what the target holds now: the frames before a persisting
    /// run are all the earlier frames it has.
    fn seed_frame_ring(&self) {
        let Some(native) = &self.native else {
            return;
        };
        let mut ring = self.frame_ring.borrow_mut();
        if ring.is_empty() {
            *ring = (0..FRAME_RING_SLOTS)
                .map(|_| {
                    self.device.create_texture(&wgpu::TextureDescriptor {
                        label: Some("frame persist ring"),
                        size: wgpu::Extent3d {
                            width: native.width,
                            height: native.height,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: self.view_format,
                        usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
                        view_formats: &[],
                    })
                })
                .collect();
        }
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame ring seed"),
            });
        for t in ring.iter() {
            copy_frame(&mut enc, &native.texture, t, native);
        }
        self.submit(std::iter::once(enc.finish()));
    }

    /// The frame a persisting frame builds on, the one
    /// [`Self::set_frame_persist_depth`] presented frames back, loaded into
    /// `dest`.
    pub(super) fn load_persisted_frame(&self, dest: &wgpu::Texture) {
        let Some(native) = &self.native else {
            return;
        };
        let ring = self.frame_ring.borrow();
        let Some(oldest) = frame_persist::ring_read_slot(
            self.frame_ring_next.get(),
            ring.len(),
            self.frame_persist_depth.get(),
        )
        .and_then(|i| ring.get(i)) else {
            return;
        };
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame ring load"),
            });
        copy_frame(&mut enc, oldest, dest, native);
        self.submit(std::iter::once(enc.finish()));
    }

    /// The presented frame takes the oldest slot of the ring.
    pub(super) fn store_persisted_frame(&self) {
        let Some(native) = &self.native else {
            return;
        };
        let ring = self.frame_ring.borrow();
        let next = self.frame_ring_next.get();
        let Some(slot) = ring.get(next) else {
            return;
        };
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame ring store"),
            });
        copy_frame(&mut enc, &native.texture, slot, native);
        self.submit(std::iter::once(enc.finish()));
        self.frame_ring_next.set((next + 1) % ring.len());
    }

    /// Whether the native frame reaches the window at a whole step, where a
    /// nearest-neighbour magnify is exact. Between two steps the present goes
    /// through the sharp-bilinear filter, or some pixel columns would be one
    /// wider than their neighbours.
    pub(super) fn native_presents_whole(&self, native: &NativeTarget) -> bool {
        let k = self.native_columns_per_pixel();
        let (_, _, w, h) = native_present_rect_wide(
            (self.config.width, self.config.height),
            (native.width, native.height),
            k,
            self.display_filter_whole_steps.get(),
        );
        let (sx, sy) = (w * k as f32 / native.width as f32, h / native.height as f32);
        sx.fract() == 0.0 && sy.fract() == 0.0 && sx >= 1.0 && sy >= 1.0
    }

    /// Magnify the finished native frame onto `present` at a whole step:
    /// black around the centred picture.
    pub(super) fn present_native(&self, native: &NativeTarget, present: &wgpu::TextureView) {
        self.queue.write_buffer(
            &self.uniforms_buf,
            0,
            bytemuck::cast_slice(&[Uniforms {
                scale: [1.0, 1.0, 0.0, 0.0],
            }]),
        );
        let (x, y, w, h) = native_present_rect_wide(
            (self.config.width, self.config.height),
            (native.width, native.height),
            self.native_columns_per_pixel(),
            self.display_filter_whole_steps.get(),
        );
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("native present encoder"),
            });
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("native present pass"),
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
                timestamp_writes: super::gpu_time::pass("native present pass"),
            });
            rp.set_viewport(x, y, w, h, 0.0, 1.0);
            rp.set_pipeline(if self.scanout_15bit() {
                &self.scanout_pipeline
            } else {
                &self.pipeline
            });
            rp.set_bind_group(0, &native.blit_bg, &[]);
            rp.set_bind_group(1, &self.uniforms_bg, &[]);
            rp.draw(0..4, 0..1);
        }
        self.submit(std::iter::once(enc.finish()));
    }
}

#[cfg(test)]
mod tests {
    use super::{layout_size_for, native_present_rect, window_to_native};

    #[test]
    fn a_window_point_lands_on_the_frame_pixel_shown_there() {
        // Pixel-exact: 1440x1080 shows the frame at 4x, 80 / 60 px around it.
        let at = |x, y| window_to_native((x, y), (1440, 1080), (320, 240), 1, true);
        assert_eq!(at(80.0, 60.0), (0.0, 0.0));
        assert_eq!(at(84.0, 68.0), (1.0, 2.0));
        assert_eq!(at(1360.0, 1020.0), (320.0, 240.0));
        assert!(at(0.0, 0.0).0 < 0.0, "the border is off the frame");
        // Fitted: the frame covers the window.
        let at = |x, y| window_to_native((x, y), (1440, 1080), (320, 240), 1, false);
        assert_eq!(at(0.0, 0.0), (0.0, 0.0));
        assert_eq!(at(1440.0, 1080.0), (320.0, 240.0));
        assert_eq!(at(9.0, 4.5), (2.0, 1.0));
    }

    /// The window sizes players have: each layout keeps the stage at a whole
    /// step, is the window's shape to a pixel, and needs no layout of its own
    /// where the stage fits whole.
    #[test]
    fn a_layout_is_the_windows_shape_at_a_whole_step() {
        for (w, h, want) in [
            (1366, 768, Some((1280, 720))),
            (1600, 900, Some((1706, 960))),
            (1920, 1080, Some((1706, 960))),
            (1920, 1200, None),
            (2560, 1080, Some((2276, 960))),
            (2560, 1440, None),
            (3440, 1440, None),
            (3840, 2160, None),
            (960, 699, Some((988, 720))),
            (960, 720, None),
            (1280, 1024, None),
            (1200, 1000, Some((1280, 1066))),
            (300, 200, Some((360, 240))),
        ] {
            assert_eq!(layout_size_for(w, h), want, "{w}x{h}");
            if let Some((lw, lh)) = want {
                assert!(lw % 320 == 0 || lh % 240 == 0);
                let (kx, ky) = (w as f32 / lw as f32, h as f32 / lh as f32);
                // Under one layout pixel across the whole window.
                assert!((kx / ky - 1.0).abs() * lw.max(lh) as f32 <= 1.5, "{w}x{h}");
            }
        }
    }

    #[test]
    fn the_native_frame_fits_the_window_unless_whole_steps_are_asked() {
        let fit = |w, h| native_present_rect(w, h, 320, 240, false);
        assert_eq!(fit(960, 720), (0.0, 0.0, 960.0, 720.0));
        assert_eq!(fit(1440, 1080), (0.0, 0.0, 1440.0, 1080.0));
        assert_eq!(fit(1920, 1080), (240.0, 0.0, 1440.0, 1080.0));
        assert_eq!(fit(160, 240), (0.0, 60.0, 160.0, 120.0));
        let whole = |w, h| native_present_rect(w, h, 320, 240, true);
        assert_eq!(whole(1440, 1080), (80.0, 60.0, 1280.0, 960.0));
    }
}
