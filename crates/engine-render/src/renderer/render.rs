//! The per-frame draw path: [`Renderer::render`], scene/text uniform
//! staging, and the internal text-quad helpers.

use super::view_cull::Seen;
use super::*;

mod capture;
mod overlay_staging;
pub(crate) use overlay_staging::{OVERLAY_VERTEX_STRIDE, TEXT_VERTEX_STRIDE};
#[cfg(test)]
pub(crate) use overlay_staging::{overlay_vertices, texel_tie_nudge};
mod scene_staging;

pub use capture::*;

/// Panic message for the two arms that `encode_frame`'s normalisation makes
/// unreachable. Kept as one constant so the invariant is stated once.
const NORMALISED: &str =
    "RenderTarget::SceneWithScreenPrims is rebound to Scene before these matches";

/// The blend-list `draw_index` of a scene-sorted screen primitive
/// (`Renderer::screen_overlay_sorted`): its `first_index` is the primitive's
/// index in that list.
const SORTED_OVERLAY_DRAW: u32 = u32::MAX;

impl Renderer {
    /// Render the scene. Dispatches by [`RenderTarget`]:
    /// * `Clear` - clear to dark gray, no draws.
    /// * `Texture(t)` - letterboxed quad (Phase 1 TIM viewer).
    /// * `Mesh { mesh, mvp }` - depth-tested 3D mesh draw (Phase 1 TMD viewer).
    pub fn render(&self, target: RenderTarget<'_>) -> Result<()> {
        if self.hidden.get() {
            // The meshes re-placed for the frame land all the same.
            self.mesh_buffers.next_frame();
            self.flush_mesh_rewrites();
            return Ok(());
        }
        self.mesh_buffers.next_frame();
        if !self.surface.is_some() {
            self.flush_mesh_rewrites();
            return Ok(());
        }
        if self.unseen.get() {
            let (width, height) = (self.config.width.max(1), self.config.height.max(1));
            let target_view = match &self.native {
                Some(native) => native.view.clone(),
                None => self
                    .device
                    .create_texture(&wgpu::TextureDescriptor {
                        label: Some("legaia unseen frame"),
                        size: wgpu::Extent3d {
                            width,
                            height,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: self.view_format,
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                            | wgpu::TextureUsages::TEXTURE_BINDING
                            | wgpu::TextureUsages::COPY_SRC,
                        view_formats: &[],
                    })
                    .create_view(&wgpu::TextureViewDescriptor::default()),
            };
            return self.encode_frame(target, &target_view);
        }
        let held = self.surface.take_held();
        let Some(frame) = held.map_or_else(|| self.acquire(), Ok).inspect_err(|_| {
            self.flush_mesh_rewrites();
        })?
        else {
            // Nothing to present this frame, but the meshes re-placed for it
            // land all the same.
            self.flush_mesh_rewrites();
            return Ok(());
        };
        // Viewed as UNORM even when the surface itself is sRGB: the shaders
        // write PSX framebuffer bytes, which must reach the display unencoded
        // (see `choose_surface_format`).
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.view_format),
            ..Default::default()
        });
        // `acquire` is the swapchain wait: under vsync (and under a full frame
        // queue with vsync off) this is where the CPU blocks, so keeping it as
        // its own profiler stage stops it from being misread as GPU-submit cost.
        crate::profile::mark("acquire");
        let plan = display_filter::present_plan(
            self.display_filter.get(),
            self.native.as_ref().map(|n| self.native_presents_whole(n)),
        );
        match &self.native {
            // The native target: the frame draws at the display's own size,
            // then the window magnifies it (or the display filter does).
            Some(native) => {
                let persist = self.frame_persist.get() && self.psx_mode.get();
                if persist {
                    self.load_persisted_frame(&native.texture);
                }
                self.encode_frame(target, &native.view)?;
                if persist || (self.frame_ring_keep.get() && self.psx_mode.get()) {
                    self.store_persisted_frame();
                }
                if plan == display_filter::PresentPlan::Filtered {
                    self.present_filtered(&view);
                } else {
                    self.present_native(native, &view);
                }
            }
            // A full-resolution frame under a display filter draws into the
            // filter's window-sized target, which the filter then presents.
            None if plan == display_filter::PresentPlan::Filtered => {
                let frame_view = self.display_filter_frame_view();
                self.encode_frame(target, &frame_view)?;
                self.present_filtered(&view);
            }
            None => self.encode_frame(target, &view)?,
        }
        self.draw_window_overlay(&view);
        super::gpu_time::end_frame(&self.device, &self.queue);
        #[cfg(feature = "test-control")]
        self.copy_presented(&frame.texture);
        self.waiting(|| {
            {
                let _driver = super::pipes::frame_lock();
                self.queue.present(frame);
            }
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(slow) = crate::profile::slow_card() {
                std::thread::sleep(slow);
            }
        });
        crate::profile::mark("present");
        Ok(())
    }

    /// Wait for the display's next picture now, ahead of [`Self::render`],
    /// which then draws into it.
    ///
    /// This wait is where a frame blocks under vsync. A host that calls this
    /// before it reads its input and runs its ticks keeps the wait out of the
    /// time between a press and its picture; one that does not has the wait
    /// inside `render`, after both. Calling it again before the frame is drawn
    /// does nothing. A picture survives a frame that draws nothing, and is
    /// given up when the surface is configured again.
    pub fn begin_frame(&self) {
        if self.surface.frame_begun() || !self.surface.is_some() || self.unseen.get() {
            return;
        }
        let frame = self.acquire().unwrap_or_else(|e| {
            log::error!("render: {e:#}");
            None
        });
        self.surface.hold(frame);
    }

    /// The display's next picture, or `None` when this frame goes without one.
    fn acquire(&self) -> Result<Option<wgpu::SurfaceTexture>> {
        // Not beside a compile, which holds the configure up for as long as it
        // takes (`pipes::driver_lock`), but for a window that shows nothing yet.
        if self.latency_due.get() && (!self.warming_up() || !self.surface.asked()) {
            self.configure_surface();
        }
        let Some(surface) = self
            .surface
            .current(&self.instance, &self.device, &self.config)
        else {
            return Ok(None);
        };
        Ok(
            match self.waiting(|| {
                let _driver = super::pipes::frame_lock();
                surface.get_current_texture()
            }) {
                wgpu::CurrentSurfaceTexture::Success(frame)
                | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => Some(frame),
                // A hidden or minimised window, or a display server that did not
                // answer in time.
                wgpu::CurrentSurfaceTexture::Occluded | wgpu::CurrentSurfaceTexture::Timeout => {
                    None
                }
                // The window changed under the surface with no resize event taken
                // for it (a hidden window resized): configure it again, so the
                // next frame has one. The wait stands in for the vsync this frame
                // did not get, or a surface that stays outdated spins the loop.
                wgpu::CurrentSurfaceTexture::Outdated => {
                    drop(surface);
                    self.configure_surface();
                    #[cfg(not(target_arch = "wasm32"))]
                    std::thread::sleep(std::time::Duration::from_millis(16));
                    None
                }
                // The driver took the surface away: the next frame makes another.
                wgpu::CurrentSurfaceTexture::Lost => {
                    drop(surface);
                    self.surface.lost();
                    log::warn!("window: the graphics driver lost its picture; making it again");
                    None
                }
                other => {
                    anyhow::bail!("get current swapchain texture: {other:?}")
                }
            },
        )
    }

    /// Render one frame into `color_view` and submit it - the shared body of
    /// the on-screen [`Self::render`] (swapchain view) and the offscreen
    /// [`Self::capture_rgba`] (readback texture view). Does not present.
    fn encode_frame(&self, target: RenderTarget<'_>, color_view: &wgpu::TextureView) -> Result<()> {
        // `SceneWithScreenPrims` is a `Scene` plus a composited ordering-table
        // pass; unwrap it here so the scene arms below stay single-purpose and
        // the overlay is drawn as a tail on top of whatever the scene emitted.
        let empty: &[legaia_render_kernels::screen_prim::ScreenPrim] = &[];
        let (target, composited_prims, under_prims) = match target {
            RenderTarget::SceneWithScreenPrims {
                scene,
                prims,
                under_overlay,
            } => (RenderTarget::Scene(scene), prims, under_overlay),
            other => (other, empty, empty),
        };
        let composited_vram = match &target {
            RenderTarget::Scene(s) => Some(s.vram),
            _ => None,
        };
        // Which build of the scene shaders this frame draws with (`look`).
        let look = self.look();
        let composite_overlay =
            composited_vram.is_some() && !(composited_prims.is_empty() && under_prims.is_empty());
        if composited_vram.is_some() {
            self.stage_screen_overlay_split(under_prims, composited_prims);
        }
        // The temporal enhancement decides its frame first: the jitter and
        // the internal rect reach the staged uniforms below. `None` (off,
        // PSX mode, a non-scene target) stages nothing new.
        let temporal = self.temporal_begin(matches!(target, RenderTarget::Scene(_)));
        // Stage uniform writes before begin_render_pass.
        match &target {
            RenderTarget::Texture(t) => {
                let (sx, sy) = {
                    let (w, h) = self.target_size();
                    letterbox_scale(w, h, t.width, t.height)
                };
                self.queue.write_buffer(
                    &self.uniforms_buf,
                    0,
                    bytemuck::cast_slice(&[Uniforms {
                        scale: [sx, sy, 0.0, 0.0],
                    }]),
                );
            }
            RenderTarget::Mesh { mvp, .. }
            | RenderTarget::TexturedMesh { mvp, .. }
            | RenderTarget::VramMesh { mvp, .. }
            | RenderTarget::Lines { mvp, .. } => {
                let (snap, dither) = self.psx_snap_params();
                self.queue.write_buffer(
                    &self.mesh_uniforms_buf,
                    0,
                    bytemuck::cast_slice(&[MeshUniforms {
                        // Reversed-Z applied centrally (see `reverse_z`).
                        mvp: reverse_z(fold_screen_rows(*mvp, self.overworld_curve_bias.get()))
                            .to_cols_array_2d(),
                        // Light coming from upper-back-left in world space.
                        depth_cue: self.depth_cue.get(),
                        psx_params: [
                            self.target_size().0 as f32,
                            self.target_size().1 as f32,
                            snap,
                            dither, // .w = dither_enable (the psx_mode flag)
                        ],
                        tex_window: [self.tex_window_word(), 0, 0, 0],
                        grade: self.color_grade.get(),
                        flags: [
                            self.backface_cull.get(),
                            if self.semi_blend.get() { 1.0 } else { 0.0 },
                            0.0,
                            self.overworld_curve.get(),
                        ],
                        light_dir: self.dyn_light_dir_uniform(),
                        light_color: self.dyn_light_color_uniform(),
                        cue_ramp: self.cue_ramp.get(),
                        palette: self.palette_grade.get(),
                        model_rows: MODEL_ROWS_IDENTITY,
                    }]),
                );
            }
            RenderTarget::Scene(scene) => {
                self.stage_link_bases(scene);
                self.stage_scene_uniforms(scene);
                self.stage_scene_lights_and_shadows(scene);
                let mut overlays: Vec<&TextOverlay<'_>> = Vec::with_capacity(4);
                if let Some(s) = scene.overlay_sprites {
                    overlays.push(s);
                }
                if let Some(s) = scene.overlay_sprites_2 {
                    overlays.push(s);
                }
                if let Some(t) = scene.overlay_text {
                    overlays.push(t);
                }
                if let Some(t) = scene.overlay_chrome {
                    overlays.push(t);
                }
                if !overlays.is_empty() {
                    self.scene_quad_ranges
                        .borrow_mut()
                        .clone_from(&self.stage_quad_overlays(&overlays));
                } else {
                    self.scene_quad_ranges.borrow_mut().clear();
                }
            }
            RenderTarget::TextOnly(overlay) => {
                self.scene_quad_ranges
                    .borrow_mut()
                    .clone_from(&self.stage_quad_overlays(&[overlay]));
            }
            RenderTarget::Overlays(overlays) => {
                self.scene_quad_ranges
                    .borrow_mut()
                    .clone_from(&self.stage_quad_overlays(overlays));
            }
            RenderTarget::ScreenOverlay { prims, .. } => {
                self.stage_screen_overlay(prims);
            }
            RenderTarget::Clear => {}
            // Rebound to `Scene` at the top of this function.
            RenderTarget::SceneWithScreenPrims { .. } => unreachable!("{NORMALISED}"),
        }
        crate::profile::mark("uniforms");
        // Enhanced lighting's glow sprites: expanded to camera-facing quads
        // against this frame's scene camera. `None` (the faithful path, any
        // non-scene target, no staged sprites) draws nothing.
        let glow = match &target {
            RenderTarget::Scene(_) => self.stage_glow_sprites(),
            _ => None,
        };

        let view = color_view;
        // The bloom enhancement: the scene half of the frame renders into
        // an offscreen target the bloom passes read, and their composite
        // lands on `view`. `None` (bloom off, a non-scene target) is the
        // single pass straight onto `view` the frame always was.
        let bloom_target = match &target {
            RenderTarget::Scene(_) => self.bloom_scene_target(),
            _ => None,
        };
        // The spatial post-processing enhancement (anti-aliasing,
        // sharpening, the colour grade): the finished 3D half - bloom's
        // composite and the temporal resolve included - lands in its input,
        // and its chain writes `view`. `None` (every knob off, a non-scene
        // target) leaves the frame as it was.
        let post_target = match &target {
            RenderTarget::Scene(_) => self.post_fx_scene_target(),
            _ => None,
        };
        // The field ripple (`FUN_801D7EA0`, the world's rows): the finished
        // 3D half lands in its input and its row warp writes the spatial
        // chain's input, or `view`. `None` (no ripple up, a non-scene
        // target) leaves the frame as it was.
        let ripple_target = match &target {
            RenderTarget::Scene(_) => self.field_ripple_scene_target(),
            _ => None,
        };
        let ripple_out: &wgpu::TextureView = post_target.as_ref().unwrap_or(view);
        // The ripple's input, the spatial chain's, or `view`: where the
        // temporal resolve (or, without it, bloom's composite or the 3D
        // half) lands.
        let resolved_view: &wgpu::TextureView = ripple_target.as_ref().unwrap_or(ripple_out);
        // The temporal enhancement: the 3D half (and the bloom composite)
        // lands on its offscreen target, and its resolve writes
        // `resolved_view`.
        let temporal_target = temporal.and_then(|_| self.temporal_scene_target());
        // Where bloom's composite (or, without bloom, the 3D half) lands.
        let composite_view: &wgpu::TextureView = temporal_target.as_ref().unwrap_or(resolved_view);
        let scene_view: &wgpu::TextureView = bloom_target.as_ref().unwrap_or(composite_view);
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame encoder"),
            });
        // The meshes re-placed in place this frame, ahead of every draw (the
        // shadow pass took them already when it ran).
        self.record_mesh_rewrites(&mut enc);
        // The SSAO enhancement: a depth + normal pre-pass and the AO passes
        // ahead of the main pass, applied inside it after the opaque draws.
        // Off (the default), no camera staged or a non-scene target: nothing
        // is encoded and the frame is the one it always was.
        // The temporal pass reads the pre-pass's linear depth for its
        // motion, so it runs the pre-pass alone when SSAO itself is off.
        let ssao_on = match &target {
            // Nothing to occlude on a front-end screen, and the pass's
            // pipelines may still be building behind it.
            RenderTarget::Scene(scene)
                if temporal.is_none() && scene.draws.is_empty() && scene.color_draws.is_empty() =>
            {
                false
            }
            RenderTarget::Scene(scene) => {
                let (full_w, full_h) = self.target_size();
                let vp = match temporal {
                    Some(f) => Some(f.internal),
                    None => self.scene_viewport.get().filter(|&(x, y, w, h)| {
                        w > 0 && h > 0 && x + w <= full_w && y + h <= full_h
                    }),
                };
                match self.ssao_stage(vp, temporal) {
                    Some(full) => {
                        crate::profile::mark("encode");
                        self.encode_ssao_passes(&mut enc, scene, vp, full);
                        crate::profile::mark("ssao");
                        full
                    }
                    None => false,
                }
            }
            _ => false,
        };
        // The stage's key pass, on a clean battle frame that draws effects.
        let stage_fx = match &target {
            RenderTarget::Scene(scene) => self.stage_fx_start(scene).inspect(|&from| {
                let (full_w, full_h) = self.target_size();
                let vp = temporal
                    .map(|f| f.internal)
                    .or(self.scene_viewport.get().filter(|&(x, y, w, h)| {
                        w > 0 && h > 0 && x + w <= full_w && y + h <= full_h
                    }));
                self.encode_stage_keys(&mut enc, scene, vp, from);
            }),
            _ => None,
        };
        {
            // Mesh paths use the depth attachment; texture/clear paths skip it
            // (it would just sit unused, but keeping the depth-stencil-attachment
            // optional avoids needing wgpu to validate it for 2D-only frames).
            // The volumetric ground fog splits the scene pass in two around a
            // fog pass of its own (it samples the scene depth, which an open
            // pass that writes depth cannot). With no bank staged the frame
            // is the single pass it always was.
            let fog_split =
                self.fog_volume_active.get() && matches!(target, RenderTarget::Scene(_));
            // Any of these enhancements ends the 3D half in a pass of its own.
            let scene_split = fog_split
                || bloom_target.is_some()
                || temporal_target.is_some()
                || ripple_target.is_some()
                || post_target.is_some();
            let depth_attachment = matches!(
                target,
                RenderTarget::Mesh { .. }
                    | RenderTarget::TexturedMesh { .. }
                    | RenderTarget::VramMesh { .. }
                    | RenderTarget::Lines { .. }
                    | RenderTarget::Scene(_)
                    | RenderTarget::TextOnly(_)
                    | RenderTarget::Overlays(_)
                    | RenderTarget::ScreenOverlay { .. }
            )
            .then(|| wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth_view,
                depth_ops: Some(wgpu::Operations {
                    // Reversed-Z: 0.0 is the far plane (see `reverse_z`).
                    load: wgpu::LoadOp::Clear(DEPTH_CLEAR),
                    // Kept when the ground-fog pass will sample it after the
                    // 3D draws, or the instrument opens the pass again
                    // (`pcsx_wrap`); discarded otherwise, as it always was.
                    store: if scene_split || self.pcsx_wraps() {
                        wgpu::StoreOp::Store
                    } else {
                        wgpu::StoreOp::Discard
                    },
                }),
                stencil_ops: None,
            });
            // With a scene viewport set, the clear colour belongs to the
            // stage rect only: the letterbox around it is black (retail has
            // no letterbox - its clear colour covers exactly the 320x240
            // display), and the stage rect is filled with the clear colour
            // by `viewport_fill` as the scene pass's first draw.
            let viewport_fill = self.stage_viewport_fill(&target);
            let clear_rgba = match &target {
                RenderTarget::Scene(_) if viewport_fill.is_some() => wgpu::Color::BLACK,
                RenderTarget::Scene(s) => s
                    .clear_color
                    .map(|c| wgpu::Color {
                        r: c[0] as f64,
                        g: c[1] as f64,
                        b: c[2] as f64,
                        a: c[3] as f64,
                    })
                    .unwrap_or(wgpu::Color {
                        r: 0.05,
                        g: 0.05,
                        b: 0.07,
                        a: 1.0,
                    }),
                _ if self.black_backdrop.get() => wgpu::Color::BLACK,
                _ => wgpu::Color {
                    r: 0.05,
                    g: 0.05,
                    b: 0.07,
                    a: 1.0,
                },
            };
            // A frame that builds on the last one ([`Self::set_frame_persist`]):
            // only the native target outlives its frame, and a scene alone
            // draws into it.
            // PSX mode's native target alone: a clean window's fixed render
            // scale (`frame_target`) is a presentation size, not retail's
            // never-cleared buffer.
            let persist = self.frame_persist.get()
                && self.native.is_some()
                && self.psx_mode.get()
                && bloom_target.is_none()
                && temporal_target.is_none()
                && post_target.is_none()
                && ripple_target.is_none()
                && matches!(target, RenderTarget::Scene(_));
            let viewport_fill = viewport_fill.is_some() && !persist;
            let mut rp = enc
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("legaia frame pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: scene_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: if persist {
                                wgpu::LoadOp::Load
                            } else {
                                wgpu::LoadOp::Clear(clear_rgba)
                            },
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: depth_attachment,
                    occlusion_query_set: None,
                    multiview_mask: None,
                    timestamp_writes: super::gpu_time::pass("legaia frame pass"),
                })
                // The instrument ends the pass and opens it again among its draws
                // (`pcsx_wrap`).
                .forget_lifetime();
            // The stage rect the 3D pass and the screen-primitive overlay are
            // confined to (see `set_scene_viewport`); the text / sprite
            // overlays are in surface pixels and take the whole target.
            let (full_w, full_h) = self.target_size();
            let scene_vp = self
                .scene_viewport
                .get()
                .filter(|&(x, y, w, h)| w > 0 && h > 0 && x + w <= full_w && y + h <= full_h);
            let set_scene_vp = |rp: &mut wgpu::RenderPass<'_>| {
                if let Some((x, y, w, h)) = scene_vp {
                    rp.set_viewport(x as f32, y as f32, w as f32, h as f32, 0.0, 1.0);
                }
            };
            // The rect the 3D half draws in: the scene viewport, or the
            // temporal frame's internal rect (the viewport scaled by the
            // upscale ratio) while that runs. Every screen layer after the
            // resolve takes the scene viewport itself.
            let draw_vp = temporal.map(|f| f.internal).or(scene_vp);
            let set_draw_vp = |rp: &mut wgpu::RenderPass<'_>| {
                if let Some((x, y, w, h)) = draw_vp {
                    rp.set_viewport(x as f32, y as f32, w as f32, h as f32, 0.0, 1.0);
                }
            };
            let set_full_vp = |rp: &mut wgpu::RenderPass<'_>| {
                if scene_vp.is_some() {
                    rp.set_viewport(0.0, 0.0, full_w as f32, full_h as f32, 0.0, 1.0);
                }
            };
            match target {
                RenderTarget::Clear => {}
                RenderTarget::Texture(t) => {
                    rp.set_pipeline(&self.pipeline);
                    rp.set_bind_group(0, &t.bind_group, &[]);
                    rp.set_bind_group(1, &self.uniforms_bg, &[]);
                    rp.draw(0..4, 0..1);
                }
                RenderTarget::Mesh { mesh, .. } => {
                    rp.set_pipeline(&self.mesh_pipeline);
                    rp.set_bind_group(0, &self.mesh_uniforms_bg, &[]);
                    rp.set_vertex_buffer(0, mesh.vertex_buf.slice(..));
                    rp.set_index_buffer(mesh.index_buf.slice(..), wgpu::IndexFormat::Uint32);
                    rp.draw_indexed(0..mesh.index_count, 0, 0..1);
                }
                RenderTarget::TexturedMesh { mesh, texture, .. } => {
                    rp.set_pipeline(&self.textured_mesh_pipeline);
                    rp.set_bind_group(0, &self.mesh_uniforms_bg, &[]);
                    rp.set_bind_group(1, &texture.bind_group, &[]);
                    rp.set_vertex_buffer(0, mesh.vertex_buf.slice(..));
                    rp.set_index_buffer(mesh.index_buf.slice(..), wgpu::IndexFormat::Uint32);
                    rp.draw_indexed(0..mesh.index_count, 0, 0..1);
                }
                RenderTarget::VramMesh { mesh, vram, mvp } => {
                    rp.set_pipeline(&self.vram_mesh_pipeline);
                    rp.set_bind_group(0, &self.mesh_uniforms_bg, &[]);
                    rp.set_bind_group(1, &vram.bind_group, &[]);
                    rp.set_vertex_buffer(0, mesh.vertex_buf.slice(..));
                    rp.set_index_buffer(mesh.index_buf.slice(..), wgpu::IndexFormat::Uint32);
                    rp.draw_indexed(0..mesh.index_count, 0, 0..1);
                    // PSX-faithful semi-transparency blend pass (see
                    // [`psx_blend`]): re-draw the semi prims back-to-front
                    // by per-prim depth (the retail ordering-table walk),
                    // selecting the matching ABR blend pipeline per run.
                    // Gated like the rest of the faithful extras.
                    if self.semi_blend.get() && mesh.has_semi_prims() {
                        rp.set_blend_constant(self.mode0_blend_color());
                        let mut list = self.blend_list.borrow_mut();
                        list.clear();
                        psx_blend::push_draw_prims(&mut list, false, 0, &mvp, mesh.semi_prims());
                        psx_blend::sort_blend_list(&mut list);
                        let mut bound_mode: Option<u8> = None;
                        psx_blend::coalesce_sorted(&list, |head, start, count| {
                            if bound_mode != Some(head.mode) {
                                rp.set_pipeline(
                                    &self.vram_mesh_blend_pipelines[head.mode as usize],
                                );
                                bound_mode = Some(head.mode);
                            }
                            rp.draw_indexed(start..start + count, 0, 0..1);
                        });
                    }
                }
                RenderTarget::Lines { mesh, .. } => {
                    rp.set_pipeline(&self.lines_pipeline);
                    rp.set_bind_group(0, &self.mesh_uniforms_bg, &[]);
                    rp.set_vertex_buffer(0, mesh.vertex_buf.slice(..));
                    rp.set_index_buffer(mesh.index_buf.slice(..), wgpu::IndexFormat::Uint32);
                    rp.draw_indexed(0..mesh.index_count, 0, 0..1);
                }
                RenderTarget::Scene(scene) => {
                    set_draw_vp(&mut rp);
                    if viewport_fill {
                        // Depth test passes against the cleared far plane and
                        // the pipeline writes no depth, so every 3D draw
                        // below still lands over the fill.
                        rp.set_pipeline(&self.screen_overlay_pipeline);
                        rp.set_bind_group(0, &scene.vram.bind_group, &[]);
                        rp.set_vertex_buffer(0, self.viewport_fill_vbuf.slice(..));
                        rp.set_index_buffer(
                            self.viewport_fill_ibuf.slice(..),
                            wgpu::IndexFormat::Uint32,
                        );
                        rp.draw_indexed(0..6, 0, 0..1);
                    }
                    // The composited backdrops (the colour wash, the
                    // overworld sky band): retail's farthest bucket, drawn
                    // before every 3D primitive of the frame.
                    if composite_overlay {
                        self.draw_screen_overlay_backdrop_runs(&mut rp, scene.vram);
                    }
                    let bg_borrow = self.scene_uniforms_bg.borrow();
                    let bg: &wgpu::BindGroup = &bg_borrow;
                    // Set only for a draw: a scene with no mesh (the front
                    // end's 2D screens) then never needs the pipeline, which
                    // may still be building ([`super::pipes`]).
                    if !scene.draws.is_empty() {
                        rp.set_pipeline(self.scene_vram_mesh_pipeline.get(look));
                    }
                    rp.set_bind_group(1, &scene.vram.bind_group, &[]);
                    // Point-light layer (lights uniform + shadow array +
                    // comparison sampler). Always bound - the uniform's
                    // light count is zero whenever the layer is inert, and
                    // every scene pipeline (VRAM + colour, opaque + blend)
                    // shares the same three-group layout so the binding
                    // stays valid across the whole pass.
                    rp.set_bind_group(2, &self.scene_lights_bg, &[]);
                    let stride = self.uniform_offset_alignment;
                    let view_cull = self.view_cull();
                    for (i, draw) in scene.draws.iter().enumerate() {
                        if stage_fx == Some(i) {
                            rp.set_pipeline(&self.stage_links.fx);
                            self.bind_stage_keys(&mut rp);
                        }
                        if view_cull.draw(&draw.mvp, &draw.mesh.bounds) == Seen::Out {
                            continue;
                        }
                        let off = (i as u32) * stride;
                        rp.set_bind_group(0, bg, &[off]);
                        rp.set_vertex_buffer(0, draw.mesh.vertex_buf.slice(..));
                        rp.set_index_buffer(
                            draw.mesh.index_buf.slice(..),
                            wgpu::IndexFormat::Uint32,
                        );
                        rp.draw_indexed(0..draw.mesh.index_count, 0, 0..1);
                    }
                    if let Some((lines, _mvp)) = scene.overlay_lines {
                        // Overlay-lines uniforms live at slot N (one past
                        // the last actor), staged by `stage_scene_uniforms`.
                        let off = (scene.draws.len() as u32) * stride;
                        rp.set_pipeline(&self.scene_lines_pipeline);
                        rp.set_bind_group(0, bg, &[off]);
                        rp.set_vertex_buffer(0, lines.vertex_buf.slice(..));
                        rp.set_index_buffer(lines.index_buf.slice(..), wgpu::IndexFormat::Uint32);
                        rp.draw_indexed(0..lines.index_count, 0, 0..1);
                    }
                    if !scene.color_draws.is_empty() {
                        // Untextured F*/G* props: slots follow the draws + the
                        // optional overlay-lines slot (see stage_scene_uniforms).
                        let color_base =
                            scene.draws.len() as u32 + scene.overlay_lines.is_some() as u32;
                        rp.set_pipeline(self.scene_color_mesh_pipeline.get(look));
                        for (i, draw) in scene.color_draws.iter().enumerate() {
                            if view_cull.draw(&draw.mvp, &draw.mesh.bounds) == Seen::Out {
                                continue;
                            }
                            let off = (color_base + i as u32) * stride;
                            rp.set_bind_group(0, bg, &[off]);
                            rp.set_vertex_buffer(0, draw.mesh.vertex_buf.slice(..));
                            rp.set_index_buffer(
                                draw.mesh.index_buf.slice(..),
                                wgpu::IndexFormat::Uint32,
                            );
                            rp.draw_indexed(0..draw.mesh.index_count, 0, 0..1);
                        }
                    }
                    // SSAO: the framebuffer times the AO, over the opaque
                    // draws only - every blended, glowing, fogged and
                    // screen-space layer below lands after it. Its pipeline
                    // has a layout of its own, so the scene groups the
                    // blend pass relies on are bound again.
                    if ssao_on {
                        self.draw_ssao_apply(&mut rp);
                        rp.set_bind_group(1, &scene.vram.bind_group, &[]);
                        rp.set_bind_group(2, &self.scene_lights_bg, &[]);
                    }
                    // PSX-faithful semi-transparency blend pass (see
                    // [`psx_blend`]): after every opaque draw, re-draw the
                    // semi-transparent prims with the matching blend
                    // pipelines. Runs last among the 3D draws so blended
                    // fragments (which don't write depth) can't be
                    // overwritten by later opaque geometry.
                    //
                    // Ordering: retail inserts each semi prim into the
                    // depth-bucketed ordering table and blends back-to-front,
                    // interleaved across actors. The engine mirrors that at
                    // per-PRIMITIVE granularity - every semi prim of every
                    // semi-carrying draw (textured + untextured alike) is
                    // keyed by its primitive's mean corner `w` under the
                    // draw's MVP (a split quad's two triangles on the
                    // quad's four corners, the GTE `AVSZ4` the OT bins on;
                    // `SemiPrim::depth_key`) and the whole list is
                    // blended far-to-near, regardless of draw boundaries.
                    // Equal keys (one OT bucket) draw later-submitted-first,
                    // the retail LIFO bucket order (`AddPrim` prepends).
                    let forced = |cue: Option<crate::DrawCue>| cue.and_then(|c| c.blend);
                    let any_semi = scene
                        .draws
                        .iter()
                        .any(|d| d.mesh.has_semi_prims() || forced(d.cue).is_some())
                        || scene
                            .color_draws
                            .iter()
                            .any(|d| d.mesh.has_semi_prims() || forced(d.cue).is_some());
                    // The composited primitives retail links into the same
                    // table (the actors' drop shadows) sort in with them.
                    let sorted_overlay = self.screen_overlay_sorted.borrow();
                    let sorted_overlay: &[_] = if composite_overlay {
                        &sorted_overlay
                    } else {
                        &[]
                    };
                    if self.semi_blend.get() && (any_semi || !sorted_overlay.is_empty()) {
                        rp.set_blend_constant(self.mode0_blend_color());
                        let color_base =
                            scene.draws.len() as u32 + scene.overlay_lines.is_some() as u32;
                        let mut list = self.blend_list.borrow_mut();
                        list.clear();
                        // A draw whose colour word forces ABE blends its
                        // whole opaque range instead of its own semi tail.
                        let centre = |(lo, hi): ([f32; 3], [f32; 3])| {
                            [
                                (lo[0] + hi[0]) * 0.5,
                                (lo[1] + hi[1]) * 0.5,
                                (lo[2] + hi[2]) * 0.5,
                            ]
                        };
                        // A draw linked twenty buckets deeper
                        // (`DRAW_ORDER_FAR_BUCKETS`) keys its semi prims
                        // there too, as its opaque depth does.
                        let far_buckets = self.prim_link_order_active().then(|| {
                            legaia_render_kernels::prim_near_reject::ot_buckets_view_depth(
                                self.prim_near.get(),
                                20,
                            )
                        });
                        let draw_order = self.draw_order.borrow();
                        let order_textured = &draw_order.0;
                        // Drawn by entry, each draw's semi prims key at their
                        // integer entry and their place in the link order,
                        // as the vertex stage keys every prim.
                        let links = self.link_bases();
                        let near = self.prim_near.get();
                        let link_draw = |color: bool, i: usize| -> Option<psx_blend::LinkDraw> {
                            let links = links.as_ref()?;
                            let (bases, orders) = if color {
                                (&links.color, &draw_order.1)
                            } else {
                                (&links.textured, &draw_order.0)
                            };
                            let order = orders.get(i).copied().unwrap_or(0);
                            Some(psx_blend::LinkDraw {
                                base: bases[i],
                                deeper: if order & crate::DRAW_ORDER_FAR_BUCKETS != 0 {
                                    20
                                } else if order & crate::DRAW_ORDER_NEAR_BUCKETS != 0 {
                                    -10
                                } else {
                                    0
                                },
                                far_corner: order & crate::DRAW_ORDER_FAR_CORNER != 0,
                                sz_per_w: near[1],
                                ot_shift: near[2] as u32,
                            })
                        };
                        // A key held in view depth (a forced draw's centre,
                        // a scene-sorted overlay) as an entry.
                        let keyed = |w: f32| -> f32 {
                            if links.is_none() {
                                return w;
                            }
                            (w * near[1] / (4u32 << near[2] as u32) as f32).floor()
                        };
                        for (i, draw) in scene.draws.iter().enumerate() {
                            let seen = view_cull.draw(&draw.mvp, &draw.mesh.bounds);
                            if seen == Seen::Out {
                                continue;
                            }
                            if let Some(mode) = forced(draw.cue) {
                                psx_blend::push_forced_draw(
                                    &mut list,
                                    false,
                                    i as u32,
                                    &draw.mvp,
                                    centre(draw.mesh.bounds),
                                    mode,
                                    draw.mesh.index_count,
                                );
                                if let (Some(l), Some(e)) = (link_draw(false, i), list.last_mut()) {
                                    e.key = keyed(e.key);
                                    e.seq = l.base;
                                }
                                continue;
                            }
                            if let Some(l) = link_draw(false, i) {
                                psx_blend::push_linked_draw_prims(
                                    &mut list,
                                    false,
                                    i as u32,
                                    &draw.mvp,
                                    draw.mesh.semi_prims(),
                                    &l,
                                );
                                continue;
                            }
                            let from = list.len();
                            psx_blend::push_seen_draw_prims(
                                &mut list,
                                false,
                                i as u32,
                                &draw.mvp,
                                draw.mesh.semi_prims(),
                                |p| view_cull.prim(seen, &draw.mvp, &p.corners),
                            );
                            if let Some(shift) = far_buckets
                                && order_textured
                                    .get(i)
                                    .is_some_and(|o| o & crate::DRAW_ORDER_FAR_BUCKETS != 0)
                            {
                                for e in &mut list[from..] {
                                    e.key += shift;
                                }
                            }
                        }
                        for (i, draw) in scene.color_draws.iter().enumerate() {
                            let seen = view_cull.draw(&draw.mvp, &draw.mesh.bounds);
                            if seen == Seen::Out {
                                continue;
                            }
                            if let Some(mode) = forced(draw.cue) {
                                psx_blend::push_forced_draw(
                                    &mut list,
                                    true,
                                    i as u32,
                                    &draw.mvp,
                                    centre(draw.mesh.bounds),
                                    mode,
                                    draw.mesh.index_count,
                                );
                                if let (Some(l), Some(e)) = (link_draw(true, i), list.last_mut()) {
                                    e.key = keyed(e.key);
                                    e.seq = l.base;
                                }
                                continue;
                            }
                            if let Some(l) = link_draw(true, i) {
                                psx_blend::push_linked_draw_prims(
                                    &mut list,
                                    true,
                                    i as u32,
                                    &draw.mvp,
                                    draw.mesh.semi_prims(),
                                    &l,
                                );
                                continue;
                            }
                            psx_blend::push_seen_draw_prims(
                                &mut list,
                                true,
                                i as u32,
                                &draw.mvp,
                                draw.mesh.semi_prims(),
                                |p| view_cull.prim(seen, &draw.mvp, &p.corners),
                            );
                        }
                        // Staged in draw order: a tie draws the earlier
                        // entry first, so it takes the higher `seq`.
                        let seq_top = links.as_ref().map_or(list.len() as u32, |l| l.total)
                            + sorted_overlay.len() as u32;
                        // One wholly off the screen draws nothing, so it
                        // splits no run of the scene's.
                        let overlay_off = |o: &SortedOverlay| {
                            o.tris
                                .as_ref()
                                .is_some_and(legaia_render_kernels::screen_prim::quad_off_screen)
                        };
                        for (i, o) in sorted_overlay.iter().enumerate() {
                            if overlay_off(o) {
                                continue;
                            }
                            // A field overlay carries its place inside
                            // its entry (`set_overlay_entry_places`): the
                            // fraction of the entry coordinate, as a count
                            // of the frame's links. One at the far edge is
                            // the entry's last link, as every overlay is on
                            // any other frame.
                            let placed = links
                                .as_ref()
                                .filter(|_| {
                                    self.overlay_entry_places.get() && o.scene_key.is_finite()
                                })
                                .map(|l| {
                                    let e = o.scene_key * near[1] / (4u32 << near[2] as u32) as f32;
                                    let place = (e - e.floor()).clamp(0.0, 1.0);
                                    let seq = if place > 1.0 - 1.0 / 1024.0 {
                                        seq_top - 1 - i as u32
                                    } else {
                                        (place * l.total as f32) as u32
                                    };
                                    (e.floor(), seq)
                                });
                            let (key, seq) =
                                placed.unwrap_or((keyed(o.key), seq_top - 1 - i as u32));
                            list.push(psx_blend::BlendListEntry {
                                key,
                                seq,
                                untextured: false,
                                draw_index: SORTED_OVERLAY_DRAW,
                                mode: 0,
                                first_index: i as u32,
                                count: 1,
                                wraps: false,
                            });
                        }
                        psx_blend::sort_blend_list(&mut list);
                        // Emit with state caching: rebind buffers + uniform
                        // offset only when the owning draw changes, switch
                        // pipelines only when the (path, ABR mode) changes;
                        // contiguous tail runs merge into one draw call
                        // (`coalesce_sorted`).
                        let entry_buffers = |e: &psx_blend::BlendListEntry| {
                            if e.untextured {
                                let m = scene.color_draws[e.draw_index as usize].mesh;
                                (
                                    &m.vertex_buf,
                                    &m.index_buf,
                                    (color_base + e.draw_index) * stride,
                                )
                            } else {
                                let m = scene.draws[e.draw_index as usize].mesh;
                                (&m.vertex_buf, &m.index_buf, e.draw_index * stride)
                            }
                        };
                        let mut bound_draw: Option<(bool, u32)> = None;
                        let mut bound_pipe: Option<(bool, bool, u8)> = None;
                        // The scene-sorted primitives the order draws back
                        // to back, drawn as one stretch when a scene draw or
                        // the end comes. Between two of its pieces lie only
                        // primitives left out as off the screen, which draw
                        // nothing wherever they go.
                        let mut overlay_stretch: Option<std::ops::Range<usize>> = None;
                        let flush_overlays =
                            |rp: &mut wgpu::RenderPass<'_>,
                             stretch: &mut Option<std::ops::Range<usize>>| {
                                let Some(r) = stretch.take() else {
                                    return false;
                                };
                                self.draw_screen_overlay_sorted(rp, scene.vram, r);
                                // The overlay pipeline rebound group 0 and the
                                // buffers; the scene draws after it bind
                                // theirs again.
                                rp.set_bind_group(1, &scene.vram.bind_group, &[]);
                                rp.set_bind_group(2, &self.scene_lights_bg, &[]);
                                true
                            };
                        let wrap =
                            (!scene_split && self.pcsx_wraps() && list.iter().any(|e| e.wraps))
                                .then(|| self.wrap_pass(scene_view))
                                .flatten();
                        let mut open = Some(rp);
                        if let Some(wrap) = wrap.as_ref() {
                            // Ends the pass.
                            open = None;
                            let shared = |rp: &mut wgpu::RenderPass<'_>| {
                                set_draw_vp(rp);
                                rp.set_bind_group(1, &scene.vram.bind_group, &[]);
                                rp.set_bind_group(2, &self.scene_lights_bg, &[]);
                            };
                            self.probe_wraps(&mut enc, wrap, &mut list, shared, |rp, e| {
                                let (vbuf, ibuf, off) = entry_buffers(e);
                                rp.set_vertex_buffer(0, vbuf.slice(..));
                                rp.set_index_buffer(ibuf.slice(..), wgpu::IndexFormat::Uint32);
                                rp.set_bind_group(0, bg, &[off]);
                            });
                        }
                        psx_blend::coalesce_sorted(&list, |head, start, count| {
                            let wrap = wrap.as_ref().filter(|_| head.wraps);
                            if let Some(wrap) = wrap {
                                if let Some(rp) = open.as_mut() {
                                    flush_overlays(rp, &mut overlay_stretch);
                                }
                                // Ends the pass.
                                open = None;
                                self.copy_under(&mut enc, wrap, scene_view);
                                bound_draw = None;
                                bound_pipe = None;
                            }
                            let rp = open.get_or_insert_with(|| {
                                let mut rp = self.resume_scene_pass(&mut enc, scene_view);
                                set_draw_vp(&mut rp);
                                rp.set_blend_constant(self.mode0_blend_color());
                                rp.set_bind_group(1, &scene.vram.bind_group, &[]);
                                rp.set_bind_group(2, &self.scene_lights_bg, &[]);
                                rp
                            });
                            if head.draw_index == SORTED_OVERLAY_DRAW {
                                let (start, count) = (start as usize, count as usize);
                                // A stretch runs on only through primitives
                                // left out as off the screen: one placed
                                // inside its entry
                                // (`set_overlay_entry_places`) can come out
                                // of list order, and the pieces between two
                                // such draw at their own turn.
                                let joins = overlay_stretch.as_ref().is_none_or(|r| {
                                    start >= r.end
                                        && sorted_overlay
                                            .get(r.end..start)
                                            .is_some_and(|gap| gap.iter().all(overlay_off))
                                });
                                if !joins && flush_overlays(rp, &mut overlay_stretch) {
                                    bound_draw = None;
                                    bound_pipe = None;
                                }
                                overlay_stretch = Some(match overlay_stretch.take() {
                                    Some(r) => r.start..start + count,
                                    None => start..start + count,
                                });
                                return;
                            }
                            if flush_overlays(rp, &mut overlay_stretch) {
                                bound_draw = None;
                                bound_pipe = None;
                            }
                            let draw_key = (head.untextured, head.draw_index);
                            if bound_draw != Some(draw_key) {
                                let (vbuf, ibuf, off) = entry_buffers(head);
                                rp.set_vertex_buffer(0, vbuf.slice(..));
                                rp.set_index_buffer(ibuf.slice(..), wgpu::IndexFormat::Uint32);
                                rp.set_bind_group(0, bg, &[off]);
                                bound_draw = Some(draw_key);
                            }
                            let fx = !head.untextured
                                && stage_fx.is_some_and(|f| head.draw_index as usize >= f);
                            let pipe_key = (head.untextured, fx, head.mode);
                            if bound_pipe != Some(pipe_key) {
                                let pipelines = if fx {
                                    self.bind_stage_keys(rp);
                                    &self.stage_links.fx_blend
                                } else if head.untextured {
                                    self.scene_color_mesh_blend_pipelines.get(look)
                                } else {
                                    self.scene_vram_mesh_blend_pipelines.get(look)
                                };
                                rp.set_pipeline(&pipelines[head.mode as usize]);
                                bound_pipe = Some(pipe_key);
                            }
                            rp.draw_indexed(start..start + count, 0, 0..1);
                            if let Some(wrap) = wrap {
                                rp.set_pipeline(wrap.pipeline(head.untextured, head.mode));
                                rp.set_bind_group(3, &wrap.bg, &[]);
                                rp.draw_indexed(start..start + count, 0, 0..1);
                                bound_pipe = None;
                            }
                        });
                        rp = open.expect("a wrapped draw opens the pass again");
                        flush_overlays(&mut rp, &mut overlay_stretch);
                    }
                    // Enhanced lighting's glow sprites (halos + light shafts):
                    // additive, depth-tested, after every opaque and blended
                    // 3D draw so they bloom over the lamps they surround.
                    if let Some((buf, count)) = &glow {
                        rp.set_pipeline(&self.glow_pipeline);
                        rp.set_bind_group(0, &self.glow_uniforms_bg, &[]);
                        rp.set_vertex_buffer(0, buf.slice(..));
                        rp.draw(0..*count, 0..1);
                    }
                    // The volumetric ground-fog enhancement: after every 3D
                    // draw (depth-tested against them, writing none), before
                    // every screen-space layer and the HUD.
                    // Bloom then reads that finished 3D half and composites
                    // it onto the presented target - or the post chain's
                    // input, which the chain carries onto the presented
                    // target - under every screen layer.
                    if scene_split {
                        drop(rp);
                        if fog_split {
                            self.encode_fog_volume_pass(&mut enc, scene_view, draw_vp);
                        }
                        if bloom_target.is_some() {
                            self.encode_bloom_passes(&mut enc, composite_view);
                        }
                        // Temporal AA: the finished 3D half, resolved
                        // against the history onto the spatial chain's input
                        // (or `view`).
                        if temporal_target.is_some() {
                            self.encode_temporal(&mut enc, resolved_view, clear_rgba);
                            crate::profile::mark("taa");
                        }
                        // The field ripple's row warp onto the spatial
                        // chain's input (or `view`).
                        if ripple_target.is_some() {
                            self.encode_field_ripple(&mut enc, ripple_out);
                        }
                        // The spatial chain (AA, sharpen, grade) onto `view`.
                        if post_target.is_some() {
                            self.encode_post_fx_passes(&mut enc, view);
                        }
                        rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("legaia frame pass (after fog / bloom / taa)"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view,
                                depth_slice: None,
                                resolve_target: None,
                                ops: wgpu::Operations {
                                    load: wgpu::LoadOp::Load,
                                    store: wgpu::StoreOp::Store,
                                },
                            })],
                            depth_stencil_attachment: Some(
                                wgpu::RenderPassDepthStencilAttachment {
                                    view: &self.depth_view,
                                    depth_ops: Some(wgpu::Operations {
                                        load: wgpu::LoadOp::Load,
                                        store: wgpu::StoreOp::Discard,
                                    }),
                                    stencil_ops: None,
                                },
                            ),
                            occlusion_query_set: None,
                            multiview_mask: None,
                            timestamp_writes: super::gpu_time::pass("overlay pass"),
                        });
                        set_scene_vp(&mut rp);
                    }
                    // The composited prims that sit UNDER the 2D overlays
                    // (`SceneWithScreenPrims::under_overlay`): the field
                    // attached-light pools, which retail draws beneath the
                    // party HUD.
                    if composite_overlay {
                        set_scene_vp(&mut rp);
                        self.draw_screen_overlay_runs(&mut rp, scene.vram, true);
                    }
                    let mut overlays: Vec<&TextOverlay<'_>> = Vec::with_capacity(4);
                    if let Some(s) = scene.overlay_sprites {
                        overlays.push(s);
                    }
                    if let Some(s) = scene.overlay_sprites_2 {
                        overlays.push(s);
                    }
                    if let Some(t) = scene.overlay_text {
                        overlays.push(t);
                    }
                    if let Some(t) = scene.overlay_chrome {
                        overlays.push(t);
                    }
                    if !overlays.is_empty() {
                        set_full_vp(&mut rp);
                        let ranges = self.scene_quad_ranges.borrow();
                        if !ranges.iter().all(|(_, n)| *n == 0) {
                            let vbuf_borrow = self.text_vbuf.borrow();
                            let ibuf_borrow = self.text_ibuf.borrow();
                            rp.set_vertex_buffer(0, vbuf_borrow.slice(..));
                            rp.set_index_buffer(ibuf_borrow.slice(..), wgpu::IndexFormat::Uint32);
                            for (overlay, (base_quad, count)) in overlays.iter().zip(ranges.iter())
                            {
                                self.draw_quad_overlay(&mut rp, overlay, *base_quad, *count);
                            }
                        }
                    }
                }
                RenderTarget::TextOnly(text) => {
                    let ranges = self.scene_quad_ranges.borrow();
                    if let Some(&(base_quad, count)) = ranges.first()
                        && count > 0
                    {
                        let vbuf_borrow = self.text_vbuf.borrow();
                        let ibuf_borrow = self.text_ibuf.borrow();
                        rp.set_vertex_buffer(0, vbuf_borrow.slice(..));
                        rp.set_index_buffer(ibuf_borrow.slice(..), wgpu::IndexFormat::Uint32);
                        self.draw_quad_overlay(&mut rp, text, base_quad, count);
                    }
                }
                RenderTarget::Overlays(overlays) => {
                    let ranges = self.scene_quad_ranges.borrow();
                    let vbuf_borrow = self.text_vbuf.borrow();
                    let ibuf_borrow = self.text_ibuf.borrow();
                    rp.set_vertex_buffer(0, vbuf_borrow.slice(..));
                    rp.set_index_buffer(ibuf_borrow.slice(..), wgpu::IndexFormat::Uint32);
                    for (overlay, &(base_quad, count)) in overlays.iter().zip(ranges.iter()) {
                        self.draw_quad_overlay(&mut rp, overlay, base_quad, count);
                    }
                }
                RenderTarget::ScreenOverlay { vram, .. } => {
                    set_scene_vp(&mut rp);
                    self.draw_screen_overlay(&mut rp, vram);
                }
                // Rebound to `Scene` at the top of this function.
                RenderTarget::SceneWithScreenPrims { .. } => unreachable!("{NORMALISED}"),
            }
            // The composited ordering-table tail of `SceneWithScreenPrims`:
            // drawn last so the quads sit over the scene's meshes, sprites and
            // text, at the reversed-Z near plane.
            if let (true, Some(vram)) = (composite_overlay, composited_vram) {
                set_scene_vp(&mut rp);
                self.draw_screen_overlay_runs(&mut rp, vram, false);
            }
        }
        crate::profile::mark("encode");
        self.submit(std::iter::once(enc.finish()));
        crate::profile::mark("submit");
        Ok(())
    }
}
