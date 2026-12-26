//! Per-frame scene staging: glow sprites, the point lights and their shadow maps, and the scene uniforms.

use super::*;
use bytemuck::Zeroable;

/// The depth cue of a draw whose weight is the dispatcher's raised bit alone:
/// `IR0 = 1` toward `0x808080`.
const RAISED_CUE: [f32; 4] = [128.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0, 1.0 / 4096.0];

impl Renderer {
    /// Expand the staged glow sprites against the registered scene camera
    /// into a one-frame vertex buffer and stage the glow VP uniform.
    /// `None` unless dynamic lighting is on, a scene camera is registered
    /// and sprites are staged.
    pub(super) fn stage_glow_sprites(&self) -> Option<(wgpu::Buffer, u32)> {
        if !self.dyn_lighting.get() {
            return None;
        }
        let vp = self.scene_view_proj.get()?;
        let sprites = self.glow_sprites.borrow();
        if sprites.is_empty() {
            return None;
        }
        // Camera basis in world space, recovered from the VP itself so every
        // reflection the field frame folds into it is honoured.
        let inv = vp.inverse();
        let at = |x: f32, y: f32| inv.project_point3(glam::Vec3::new(x, y, 0.5));
        let o = at(0.0, 0.0);
        let right = (at(0.1, 0.0) - o).normalize_or_zero();
        let up = (at(0.0, 0.1) - o).normalize_or_zero();
        let verts = legaia_render_kernels::scene_lighting::glow_vertices(
            &sprites,
            right.to_array(),
            up.to_array(),
        );
        if verts.is_empty() {
            return None;
        }
        let mut bytes: Vec<f32> = Vec::with_capacity(verts.len() * 9);
        for v in &verts {
            bytes.extend_from_slice(&v.pos);
            bytes.extend_from_slice(&v.uv);
            bytes.extend_from_slice(&v.color);
        }
        self.queue.write_buffer(
            &self.glow_uniforms_buf,
            0,
            bytemuck::cast_slice(&[self.temporal_jitter(reverse_z(vp)).to_cols_array_2d()]),
        );
        let buf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("glow sprites"),
                contents: bytemuck::cast_slice(&bytes),
                usage: wgpu::BufferUsages::VERTEX,
            });
        Some((buf, verts.len() as u32))
    }

    /// True when the per-scene point-light layer should shade this frame:
    /// dynamic lighting on, lights staged, and a scene camera registered.
    /// The shadow sub-toggle is NOT part of this gate: with it off the lamps
    /// still light the scene, they just cast no shadow (each light's `color.w = 0`, no
    /// shadow pass) - the same meaning as the play page's "Lamp shadows" box.
    pub(in crate::renderer) fn scene_lights_active(&self) -> bool {
        self.dyn_lighting.get()
            && self.scene_view_proj.get().is_some()
            && !self.scene_lights.borrow().is_empty()
    }

    /// Stage the scene-lights uniform for the current frame and, when the
    /// layer is live, render one shadow-map layer per light over the
    /// scene's geometry (its own encoder, submitted ahead of the frame
    /// encoder). With the layer inert this writes a zero light count and
    /// encodes nothing - the faithful path's whole cost.
    pub(super) fn stage_scene_lights_and_shadows(&self, scene: &Scene<'_>) {
        use crate::scene_lights::light_view_proj;
        use legaia_render_kernels::scene_lighting::MAX_SCENE_LIGHTS;
        let active = self.scene_lights_active();
        let lights = self.scene_lights.borrow();
        let n = if active {
            lights.len().min(MAX_SCENE_LIGHTS)
        } else {
            0
        };
        let mut u = SceneLightsUniform::zeroed();
        // The enhanced-lighting mood's ambient floor + emissive gain - read
        // by `dyn_light` only while the enhancement is on - and its window
        // glow (`params.w`, read by `dyn_window` under the same gate).
        let mood = self.lighting_mood.get();
        u.params = [
            n as f32,
            1.0 / SHADOW_MAP_DIM as f32,
            SHADOW_COMPARE_BIAS,
            mood.window_word()[0],
        ];
        u.ambient = mood.uniforms(true)[2];
        u.prim_near = self.prim_near.get();
        u.gte_sat = self.gte_sat.get();
        // The frame's primitive count, when it draws by entry
        // (`prim_mean_depth`).
        u.gte_sat[2] = self
            .link_bases()
            .as_ref()
            .map_or(0.0, |b| b.total.max(1) as f32);
        u.gte_sat[3] = self.psx_stage_width();
        if let Some(c) = self.active_gte_camera() {
            let [fx, fy, fz] = c.focus.map(|v| v as f32);
            let [ex, ey, ez] = c.eye.map(|v| v as f32);
            u.gte_focus = [fx, fy, fz, 1.0];
            u.gte_eye = [ex, ey, ez, self.overworld_curve_bias.get()];
        }
        u.ground_drop = self.ground_drop.get();
        u.ground_drop[1] = self.dither_cut.get().map_or(0.0, |(_, depth)| depth);
        // The stage's origin in the target (`psx_stage_origin`).
        if let Some((x, y, _, _)) = self.drawn_scene_viewport() {
            u.ground_drop[2] = x as f32;
            u.ground_drop[3] = y as f32;
        }
        // A temporal frame's jitter: the textured entries undo it on the
        // texel lookup so a magnified texel keeps its footprint frame to
        // frame (zero, and so inert, whenever the temporal pass is off).
        if let Some(f) = self.temporal_frame.get() {
            u.taa_jitter = [f.jitter_px[0], f.jitter_px[1], 0.0, 0.0];
        }
        // The battle ground diagnostic (`set_ground_diag`, zero = none).
        u.taa_jitter[2] = self.ground_diag.get() as f32;
        // Camera-occlusion fade focus: project the host-staged player clip
        // position to framebuffer pixels + view depth, carrying the host's
        // eased fade strength in `.w`. The zeroed default (strength 0) is
        // the identity, so the faithful path pays one uniform read.
        // `w <= 0` = the player is behind the camera plane - no meaningful
        // projection, leave the fade inert for the frame.
        if self.occl_fade.get()
            && let Some(f) = self.occl_focus.get()
            && f.clip[3] > 1e-3
            && f.strength > 0.004
        {
            use crate::occlusion_fade as of;
            let c = f.clip;
            // A temporal frame draws the 3D half at the target scaled by
            // its upscale ratio; the focus is in those pixels.
            let [ksx, ksy] = self.temporal_pixel_scale();
            let vw = self.target_size().0 as f32 * ksx;
            let vh = self.target_size().1 as f32 * ksy;
            let px = (c[0] / c[3] * 0.5 + 0.5) * vw;
            // WebGPU NDC y is up, framebuffer y is down.
            let py = (0.5 - c[1] / c[3] * 0.5) * vh;
            u.occl_focus = [px, py, c[3], f.strength];
            // Radius is authored in world units and projected here, at the
            // focus depth, so the hole tracks the character through zoom.
            let radius = of::radius_px(c[3], f.proj_scale_y, vh);
            u.occl_params = [
                radius,
                of::OCCL_MIN_KEEP,
                of::OCCL_DEPTH_MARGIN,
                of::feather_px(radius),
            ];
            // Feet-line rule: the feet pixel + the feet -> centre lift axis.
            // Feet behind the lens leave the rule off (zero axis).
            let fc = f.feet_clip;
            if fc[3] > 1e-3 {
                let feet = [
                    (fc[0] / fc[3] * 0.5 + 0.5) * vw,
                    (0.5 - fc[1] / fc[3] * 0.5) * vh,
                ];
                let axis = of::lift_axis(feet, [px, py]);
                u.occl_lift = [feet[0], feet[1], axis[0], axis[1]];
            }
        }
        let light_vps: Vec<Mat4> = lights[..n].iter().map(light_view_proj).collect();
        for (i, l) in lights[..n].iter().enumerate() {
            u.lights[i] = ScenePointLightUniform {
                pos_radius: [l.pos[0], l.pos[1], l.pos[2], l.radius],
                // The mood scales every lamp (stronger at night than noon).
                color: [
                    l.color[0] * mood.point_scale,
                    l.color[1] * mood.point_scale,
                    l.color[2] * mood.point_scale,
                    // Shadows on (1) / off (0): the `Y` toggle. Off, the
                    // lamp still shades, unshadowed.
                    if self.dyn_shadows.get() { 1.0 } else { 0.0 },
                ],
                viewproj: light_vps[i].to_cols_array_2d(),
            };
        }
        self.queue
            .write_buffer(&self.scene_lights_buf, 0, bytemuck::bytes_of(&u));
        // Shadows off: the lamps shade unshadowed (`scene_light_shadow`
        // answers 1.0 on a light's `color.w == 0`), so no shadow map is rendered.
        if n == 0 || !self.dyn_shadows.get() {
            return;
        }
        // Per-(light, draw) light-space MVPs. `model = view_proj^-1 * mvp`
        // (same recovery as the main pass), so
        // `light_mvp = light_vp * model`. The product keeps that order: the
        // main pass shades `model * p` from the same `inv_vp * mvp`, and
        // regrouping it as `(light_vp * inv_vp) * mvp` rounds the recovered
        // model differently, by enough at field coordinates to sink a whole
        // draw under its own shadow depth on some frames (a ground tile
        // blinking dark under a lamp).
        // A coplanar lift and the depth row's rounding come out first, in both
        // (`without_depth_lift`).
        let Some(vp) = self.scene_view_proj.get() else {
            return;
        };
        let inv_vp = vp.inverse();
        let n_draws = scene.draws.len() + scene.color_draws.len();
        if n_draws == 0 {
            return;
        }
        // Only the draws a light's frustum touches: a body wholly outside it
        // writes no depth into that light's layer, so leaving it out moves no
        // shadow. A lamp reaches a few props of the scene's hundreds of draws.
        let mut scratch = self.shadow_scratch.borrow_mut();
        let ShadowScratch { bytes, slots } = &mut *scratch;
        slots.clear();
        bytes.clear();
        let stride = self.uniform_offset_alignment as usize;
        let su_size = std::mem::size_of::<ShadowUniforms>();
        for (li, lvp) in light_vps.iter().enumerate() {
            let mut stage = |di: usize, mvp: Mat4, bounds: &([f32; 3], [f32; 3])| {
                let caster = crate::scene_lights::without_depth_lift(mvp, &vp);
                let smvp = *lvp * (inv_vp * caster);
                if !crate::scene_lights::bounds_touch_frustum(&smvp, bounds) {
                    return;
                }
                let su = ShadowUniforms {
                    mvp: smvp.to_cols_array_2d(),
                };
                let start = bytes.len();
                bytes.resize(start + stride, 0);
                bytes[start..start + su_size].copy_from_slice(bytemuck::bytes_of(&su));
                slots.push((li as u32, di as u32));
            };
            for (di, d) in scene.draws.iter().enumerate() {
                stage(di, d.mvp, &d.mesh.bounds);
            }
            for (ci, d) in scene.color_draws.iter().enumerate() {
                stage(scene.draws.len() + ci, d.mvp, &d.mesh.bounds);
            }
        }
        let needed = slots.len().max(1);
        let mut cap = self.shadow_uniforms_capacity.get();
        if cap < needed {
            cap = needed.next_power_of_two().max(needed);
            let new_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("shadow uniforms (resized)"),
                size: (cap * stride) as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let new_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("shadow uniforms bg (resized)"),
                layout: &self.shadow_uniforms_bgl,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &new_buf,
                        offset: 0,
                        size: std::num::NonZeroU64::new(
                            std::mem::size_of::<ShadowUniforms>() as u64
                        ),
                    }),
                }],
            });
            *self.shadow_uniforms_buf.borrow_mut() = new_buf;
            *self.shadow_uniforms_bg.borrow_mut() = new_bg;
            self.shadow_uniforms_capacity.set(cap);
        }
        {
            let buf = self.shadow_uniforms_buf.borrow();
            self.queue.write_buffer(&buf, 0, bytes);
        }
        // Depth-only passes, one per light layer. Full opaque index range
        // of every draw; the light's near plane keeps the emitting flame
        // quads themselves from occluding (see `scene_lights`).
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("shadow encoder"),
            });
        // The frame's first encoder: the meshes re-placed in place land
        // here, ahead of the depth passes that draw them.
        self.record_mesh_rewrites(&mut enc);
        let bg_borrow = self.shadow_uniforms_bg.borrow();
        let mut cursor = 0usize;
        for li in 0..n {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene light shadow pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_layer_views[li],
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                occlusion_query_set: None,
                multiview_mask: None,
                timestamp_writes: super::super::gpu_time::pass("scene light shadow pass"),
            });
            // `slots` runs light by light, VRAM draws ahead of colour draws.
            let n_vram = scene.draws.len() as u32;
            let mut bound_vram = None;
            while let Some(&(l, di)) = slots.get(cursor) {
                if l as usize != li {
                    break;
                }
                let off = (cursor * stride) as u32;
                cursor += 1;
                let vram = di < n_vram;
                if bound_vram != Some(vram) {
                    rp.set_pipeline(if vram {
                        &self.shadow_vram_pipeline
                    } else {
                        &self.shadow_color_pipeline
                    });
                    bound_vram = Some(vram);
                }
                rp.set_bind_group(0, &*bg_borrow, &[off]);
                let (vb, ib, count) = if vram {
                    let m = scene.draws[di as usize].mesh;
                    (&m.vertex_buf, &m.index_buf, m.index_count)
                } else {
                    let m = scene.color_draws[(di - n_vram) as usize].mesh;
                    (&m.vertex_buf, &m.index_buf, m.index_count)
                };
                rp.set_vertex_buffer(0, vb.slice(..));
                rp.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                rp.draw_indexed(0..count, 0, 0..1);
            }
            drop(rp);
        }
        drop(bg_borrow);
        self.submit(std::iter::once(enc.finish()));
        crate::profile::mark("shadow");
    }

    /// Resize the scene-uniforms buffer (and its bind group) to hold at
    /// least `slots` `MeshUniforms` entries, then write each entry.
    pub(super) fn stage_scene_uniforms(&self, scene: &Scene<'_>) {
        let stride = self.uniform_offset_alignment as usize;
        let needed =
            scene.draws.len() + scene.overlay_lines.is_some() as usize + scene.color_draws.len();
        if needed == 0 {
            return;
        }
        let mut cap = self.scene_uniforms_capacity.get();
        if cap < needed {
            // Grow geometrically so we don't churn on small N.
            cap = needed.next_power_of_two().max(needed);
            let new_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("scene mesh uniforms (resized)"),
                size: (cap * stride) as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let new_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("scene mesh uniforms bg (resized)"),
                layout: &self.scene_uniforms_bgl,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &new_buf,
                        offset: 0,
                        size: std::num::NonZeroU64::new(std::mem::size_of::<MeshUniforms>() as u64),
                    }),
                }],
            });
            *self.scene_uniforms_buf.borrow_mut() = new_buf;
            *self.scene_uniforms_bg.borrow_mut() = new_bg;
            self.scene_uniforms_capacity.set(cap);
        }
        // Build a flat byte buffer with one MeshUniforms entry per slot,
        // padded to `stride`. wgpu rejects overlapping writes, so we hand
        // the queue a single contiguous range.
        let total = needed * stride;
        let mut bytes = vec![0u8; total];
        let (snap, dither) = self.psx_snap_params();
        // A temporal frame draws at the target scaled by its upscale ratio
        // (`1` otherwise), and its clip matrices carry the frame's jitter.
        let [ksx, ksy] = self.temporal_pixel_scale();
        let psx_params = [
            self.target_size().0 as f32 * ksx,
            self.target_size().1 as f32 * ksy,
            snap,
            dither, // .w = dither_enable (the psx_mode flag)
        ];
        let tex_window_packed = self.tex_window_word();
        let (clips_textured, clips_color) = self.draw_clips.borrow().clone();
        let nclip_textured = self.draw_nclip.borrow().clone();
        let nclip_color = self.color_draw_nclip.borrow().clone();
        let (order_textured, order_color) = self.draw_order.borrow().clone();
        let links = self.link_bases();
        let field_prim_order = self.field_prim_order.get() && psx_params[2] >= 0.5;
        let grade = self.color_grade.get();
        // flags[2] is set per draw below: the occlusion word
        // (`occlusion_fade::OCCL_WORD_*`) - environment geometry the fade may
        // dissolve, environment it leaves solid (`set_occlusion_fade_draws`),
        // or an actor draw (player / NPCs) that keeps every fragment
        // (`set_occlusion_env_draws`).
        let flags_base = [
            self.backface_cull.get(),
            if self.semi_blend.get() { 1.0 } else { 0.0 },
            0.0,
            self.overworld_curve.get(),
        ];
        let gte_camera = self.active_gte_camera();
        // With the GTE's registers staged the vertex stage adds the rows to
        // the whole `SY` (`overworld_table_rows`), as retail's leaves do.
        let curve_bias = match gte_camera {
            Some(_) => 0.0,
            None => self.overworld_curve_bias.get(),
        };
        // `LEGAIA_DIAG_GTE_DRAWS=<path>`: each draw's clip matrix in and the
        // whole-register matrix out, rewritten every frame (the host pair's
        // per-draw diff against the page).
        let gte_log_path = std::env::var_os("LEGAIA_DIAG_GTE_DRAWS");
        let gte_log = gte_log_path
            .as_ref()
            .map(|_| std::cell::RefCell::new(String::new()));
        let (occl_env_textured, occl_env_color) = self.occl_env_counts.get();
        let occl_fade = self.occl_fade_draws.borrow();
        let occl_word = |i: usize, env: usize, color: bool| -> f32 {
            use crate::occlusion_fade::{OCCL_WORD_ACTOR, OCCL_WORD_ENV_FADE, OCCL_WORD_ENV_SOLID};
            if i >= env {
                return OCCL_WORD_ACTOR;
            }
            occl_fade.as_ref().map_or(OCCL_WORD_ENV_FADE, |(t, c)| {
                let list = if color { c } else { t };
                list.get(i).copied().unwrap_or(OCCL_WORD_ENV_SOLID)
            })
        };
        let light_dir = self.dyn_light_dir_uniform();
        let light_color = self.dyn_light_color_uniform();
        let cue_ramp = self.cue_ramp.get();
        let palette = self.palette_grade.get();
        // Per-draw model matrix for the point-light layer: recovered from
        // the draw's MVP through the registered scene camera
        // (`model = view_proj^-1 * mvp`). Identity when no camera is
        // registered or the layer is inert - the shader then shades the
        // lights in mesh space, but with a zero light count it never reads
        // the matrix at all.
        let inv_vp = if self.scene_lights_active() {
            self.scene_view_proj.get().map(|vp| (vp, vp.inverse()))
        } else {
            None
        };
        let effects = match self.stage_fx_from.get() {
            Some(from) if !self.psx_mode.get() => from..scene.draws.len(),
            _ => 0..0,
        };
        let push = |bytes: &mut [u8],
                    slot: usize,
                    mvp: Mat4,
                    cue: Option<crate::DrawCue>,
                    occl: f32,
                    clip: Option<DrawClip>,
                    nclip: Option<u32>,
                    order: Option<u8>,
                    link_base: Option<u32>| {
            let [c0, c1, c2] = pack_draw_clip(clip);
            // A clean frame's link at the farthest corner rides a lane only
            // an effect clip reads (`stage_links`).
            let c2 = if clip.is_none()
                && psx_params[2] < 0.5
                && order.is_some_and(|o| o & crate::DRAW_ORDER_FAR_CORNER != 0)
            {
                1
            } else {
                c2
            };
            // So does the mark of a draw whose ordering-table base is ten
            // buckets nearer, in every mode (`prim_near_floor`).
            let c2 = if clip.is_none()
                && order.is_some_and(|o| o & crate::DRAW_ORDER_NEAR_BUCKETS != 0)
            {
                c2 | crate::DRAW_NEAR_BASE_LANE
            } else {
                c2
            };
            let tex_window = [tex_window_packed, c0, c1, c2];
            let mut flags = flags_base;
            flags[2] = occl;
            // A colour word forcing semi-transparency on every prim: the
            // opaque pass defers what the blend pass draws (`flags.y >= 1.5`
            // reads as every prim's ABE set; `0.0`, the blend pass off,
            // stays off).
            if flags[1] >= 0.5 && cue.is_some_and(|c| c.blend.is_some()) {
                flags[1] = 2.0;
            }
            let placement = if order.is_some_and(|o| o & crate::DRAW_ORDER_CELL != 0) {
                legaia_render_kernels::gte::GtePlacement::Cell
            } else {
                legaia_render_kernels::gte::GtePlacement::Actor
            };
            let cue_raised = psx_params[2] >= 0.5
                && order.is_some_and(|o| o & crate::DRAW_ORDER_CUE_RAISED != 0);
            let order = order.map(|o| o & !(crate::DRAW_ORDER_CELL | crate::DRAW_ORDER_CUE_RAISED));
            // A clean field frame keeps per-pixel depth; only the clean
            // near shift rides through (`prim_mean_depth`'s first arm).
            let order = match order {
                Some(o) if !field_prim_order => {
                    if o & crate::DRAW_ORDER_NEAR_CLEAN != 0 && flags[3] == 0.0 {
                        flags[3] = crate::CLEAN_NEAR_FLAG_W;
                    }
                    None
                }
                other => other,
            };
            if let Some(o) = order {
                if flags[3] > 0.0 {
                    // The overworld's curve holds `flags.w`, so its primitive
                    // order rides above `flags.z`'s occlusion bit.
                    flags[2] += 2.0 * (1.0 + f32::from(o));
                } else {
                    flags[3] = -1.0 - f32::from(o);
                }
            }
            if let Some(mode) = nclip {
                flags[0] = (mode & !crate::DRAW_WORD_MEAN_DEPTH).min(2) as f32;
                if mode & crate::DRAW_WORD_MEAN_DEPTH != 0 && psx_params[2] >= 0.5 {
                    flags[3] = -1.0;
                }
            }
            if let Some(base) = link_base
                && order.is_some()
            {
                if flags[3] < 0.0 {
                    flags[3] -= (crate::LINK_WORD_STRIDE * (1 + base.min(0x3_FFFE))) as f32;
                } else if flags[3] > 0.0 {
                    // The overworld's order word rides in `flags.z / 2`
                    // above the occlusion bit; its link base rides with it,
                    // held where the half-step occlusion word stays exact.
                    flags[2] += (2 * crate::LINK_WORD_STRIDE * (1 + base.min(0xFFFE))) as f32;
                }
            }
            let model = match inv_vp {
                Some((vp, inv)) => {
                    model_rows(&(inv * crate::scene_lights::standing_place(mvp, &vp)))
                }
                None => MODEL_ROWS_IDENTITY,
            };
            // A per-draw cue overrides both the far colour and the
            // view-depth ramp for this slot only (retail stages the DPCS
            // far colour + IR0 per drawn object, so one draw fogging says
            // nothing about the others - the battle ground grid's SZ >> 2
            // cue is the worked case). `max_ir0` is deliberately NOT
            // clamped to 1: retail's manual `mtc2` IR0 load never
            // saturates, the DPCS output clamp does (see `psx_depth_cue`).
            let (depth_cue, cue_ramp) = match cue {
                Some(c) => {
                    let inv_range = if c.far_z > c.near_z {
                        1.0 / (c.far_z - c.near_z)
                    } else {
                        0.0
                    };
                    let global = self.depth_cue.get();
                    (
                        [
                            c.far[0].clamp(0.0, 1.0),
                            c.far[1].clamp(0.0, 1.0),
                            c.far[2].clamp(0.0, 1.0),
                            global[3],
                        ],
                        [c.near_z, inv_range, c.max_ir0.max(0.0), 1.0],
                    )
                }
                None => (self.depth_cue.get(), cue_ramp),
            };
            // The raised low bit of the cue weight, toward the word's own
            // `0x808080` when the draw stages no weight (an actor's colour word
            // is born with it, and a word written for its primitive flags alone
            // keeps it).
            let (depth_cue, cue_ramp) = match cue {
                _ if !cue_raised => (depth_cue, cue_ramp),
                // The palette law holds the scene's own ramp inert: retail's
                // prologue nodes carry a weight of `0`, so the raised bit is
                // all there is.
                None if palette[3] > 0.5 || (depth_cue[3] <= 0.0 && cue_ramp[3] <= 0.0) => {
                    (RAISED_CUE, [0.0; 4])
                }
                Some(c) if c.max_ir0 <= 0.0 => (RAISED_CUE, [0.0; 4]),
                // A constant weight (`near_z < 0 = far_z`).
                Some(c) if c.near_z < 0.0 && c.far_z == 0.0 => {
                    let w = ((c.max_ir0 * 4096.0).round() as u32) | 1;
                    let [near, inv, _, on] = cue_ramp;
                    (depth_cue, [near, inv, w as f32 / 4096.0, on])
                }
                _ => (depth_cue, cue_ramp),
            };
            let whole = gte_camera.and_then(|c| c.whole_register_matrix(&mvp, placement));
            if let Some(log) = gte_log.as_ref() {
                use std::fmt::Write as _;
                let mut l = log.borrow_mut();
                let _ = write!(
                    l,
                    "{slot} {} in",
                    u8::from(placement == legaia_render_kernels::gte::GtePlacement::Cell)
                );
                for v in mvp.to_cols_array() {
                    let _ = write!(l, " {v:e}");
                }
                match whole {
                    Some(w) => {
                        let _ = write!(l, " out");
                        for v in w.to_cols_array() {
                            let _ = write!(l, " {v:e}");
                        }
                    }
                    None => {
                        let _ = write!(l, " none");
                    }
                }
                let _ = writeln!(l, " cue {depth_cue:?} ramp {cue_ramp:?} flags {flags:?}");
            }
            let mvp = whole.unwrap_or(mvp);
            let clip_matrix = fold_screen_rows(mvp, curve_bias);
            // A frame linked by entry (PSX mode) keys every draw on one law; a
            // clean battle's effect billboards share planes facing the eye.
            // No draw is both.
            let clip_matrix = if link_base.is_some() {
                reverse_z_exact(clip_matrix)
            } else if effects.contains(&slot) {
                reverse_z_by_w(clip_matrix)
            } else {
                reverse_z(clip_matrix)
            };
            let u = MeshUniforms {
                // Reversed-Z applied centrally (see `reverse_z`).
                // The model rows above were recovered from the unbiased
                // matrix; only the staged clip matrix carries the offset.
                mvp: self.temporal_jitter(clip_matrix).to_cols_array_2d(),
                depth_cue,
                psx_params,
                tex_window,
                grade,
                flags,
                light_dir,
                light_color,
                cue_ramp,
                palette,
                model_rows: model,
            };
            let off = slot * stride;
            let n = std::mem::size_of::<MeshUniforms>();
            bytes[off..off + n].copy_from_slice(bytemuck::bytes_of(&u));
        };
        for (i, draw) in scene.draws.iter().enumerate() {
            let clip = clips_textured.get(i).copied().flatten();
            push(
                &mut bytes,
                i,
                draw.mvp,
                draw.cue,
                occl_word(i, occl_env_textured, false),
                clip,
                nclip_textured.get(i).copied().flatten(),
                Some(order_textured.get(i).copied().unwrap_or(0)),
                links.as_ref().map(|l| l.textured[i]),
            );
        }
        if let Some((_, mvp)) = scene.overlay_lines {
            push(
                &mut bytes,
                scene.draws.len(),
                mvp,
                None,
                crate::occlusion_fade::OCCL_WORD_ACTOR,
                None,
                None,
                None,
                None,
            );
        }
        // Colour-mesh slots follow the draws + the optional overlay-lines slot.
        let color_base = scene.draws.len() + scene.overlay_lines.is_some() as usize;
        for (i, draw) in scene.color_draws.iter().enumerate() {
            push(
                &mut bytes,
                color_base + i,
                draw.mvp,
                draw.cue,
                occl_word(i, occl_env_color, true),
                clips_color.get(i).copied().flatten(),
                nclip_color.get(i).copied().flatten(),
                Some(order_color.get(i).copied().unwrap_or(0)),
                links.as_ref().map(|l| l.color[i]),
            );
        }
        if let (Some(path), Some(log)) = (gte_log_path, gte_log) {
            let _ = std::fs::write(path, log.into_inner());
        }
        let buf_borrow = self.scene_uniforms_buf.borrow();
        let buf: &wgpu::Buffer = &buf_borrow;
        self.queue.write_buffer(buf, 0, &bytes);
    }
}
