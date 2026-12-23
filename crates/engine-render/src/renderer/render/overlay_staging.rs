//! Text / sprite quad overlays and the screen-space primitive overlay: staging and draw.

use super::*;

/// Number of quads in `text` capped at u32::MAX/6, or `None` if there's
/// nothing to draw. Pulled out so the pre-pass staging and the in-pass draw
/// agree on what counts as renderable.
fn text_quad_count(text: &TextOverlay<'_>) -> Option<u32> {
    let n = text.draws.len();
    if n == 0 {
        return None;
    }
    Some(n as u32)
}

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
struct TextVertex {
    pos: [f32; 2],
    uv: [f32; 2],
    color: [f32; 4],
    /// The quad's texels `x0, y0, x1, y1` in the atlas while the 2D layers
    /// are magnified by an odd fraction ([`Renderer::layout_is_fractional`]):
    /// what the fragment box-filters inside. Zero samples nearest, as a
    /// whole-step frame always does.
    texels: [f32; 4],
}

/// How far short of its rect a quad axis reads the atlas, in texels.
///
/// At a fractional magnification (*Wide Large* draws a 720-line frame's HUD
/// at 3.5) some pixel centres stand exactly on a texel boundary. The quad's
/// two triangles interpolate that boundary from different corners and round
/// it to different texels, which notched the glyphs and panels along the
/// quad's diagonal. The nudge puts every such pixel on the texel before the
/// boundary, as the browser page's canvas does. It is under the distance from
/// a boundary to any other pixel centre, so nothing else moves, and a
/// whole-step quad, which has no centre there, takes none.
pub(crate) fn texel_tie_nudge(dst: u32, src: u32) -> f32 {
    if src != 0 && !dst.is_multiple_of(src) {
        TEXEL_TIE_NUDGE.min(0.25 / dst as f32)
    } else {
        0.0
    }
}

/// [`texel_tie_nudge`]'s step, at most.
const TEXEL_TIE_NUDGE: f32 = 1.0 / 256.0;

/// [`TextVertex`]'s stride.
pub(crate) const TEXT_VERTEX_STRIDE: u64 = std::mem::size_of::<TextVertex>() as u64;

impl Renderer {
    /// Build the per-frame text vertex/index buffers from one or more 2D
    /// quad overlays (sprite batches and text batches share the same
    /// pipeline; the only per-batch difference is the bound atlas). Quads
    /// are concatenated in input order; the returned `[(base_quad, count)]`
    /// pairs let the render pass issue one `draw_indexed` per overlay with
    /// the matching atlas bind group.
    ///
    /// Pixel coords are converted to NDC using the current surface size;
    /// atlas pixel coords are converted to `[0, 1]` UVs using each
    /// overlay's atlas size.
    pub(super) fn stage_quad_overlays(&self, overlays: &[&TextOverlay<'_>]) -> Vec<(u32, u32)> {
        let mut total_quads: u32 = 0;
        let mut ranges: Vec<(u32, u32)> = Vec::with_capacity(overlays.len());
        for o in overlays {
            let n = text_quad_count(o).unwrap_or(0);
            ranges.push((total_quads, n));
            total_quads = total_quads.saturating_add(n);
        }
        if total_quads == 0 {
            return ranges;
        }
        let needed_v = total_quads * 4;
        let needed_i = total_quads * 6;
        if needed_v > self.text_vertex_capacity.get() {
            let cap = needed_v.next_power_of_two().max(needed_v);
            *self.text_vbuf.borrow_mut() = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("quad2d vertex buffer (resized)"),
                size: (cap as u64) * TEXT_VERTEX_STRIDE,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.text_vertex_capacity.set(cap);
        }
        if needed_i > self.text_index_capacity.get() {
            let cap = needed_i.next_power_of_two().max(needed_i);
            *self.text_ibuf.borrow_mut() = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("quad2d index buffer (resized)"),
                size: (cap as u64) * 4,
                usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.text_index_capacity.set(cap);
        }

        // The rects are layout pixels; clip space carries them onto the
        // frame whatever its size.
        let surf_w = self.surface_size().0.max(1) as f32;
        let surf_h = self.surface_size().1.max(1) as f32;
        let smooth = self.layout_is_fractional();
        let ties = self.texel_ties.get() && !self.psx_mode.get();

        let mut verts: Vec<TextVertex> = Vec::with_capacity(needed_v as usize);
        let mut idxs: Vec<u32> = Vec::with_capacity(needed_i as usize);
        let mut quad_idx: u32 = 0;
        for overlay in overlays {
            let atlas_w = overlay.atlas.width.max(1) as f32;
            let atlas_h = overlay.atlas.height.max(1) as f32;
            for draw in overlay.draws {
                let (dx, dy, dw, dh) = draw.dst;
                let (sx, sy, sw, sh) = draw.src;
                let nx0 = (dx as f32 / surf_w) * 2.0 - 1.0;
                let ny0 = 1.0 - (dy as f32 / surf_h) * 2.0;
                let nx1 = ((dx + dw as i32) as f32 / surf_w) * 2.0 - 1.0;
                let ny1 = 1.0 - ((dy + dh as i32) as f32 / surf_h) * 2.0;
                // PSX mode's texel rules are the console's own.
                let tie = |dst, src| {
                    if ties { texel_tie_nudge(dst, src) } else { 0.0 }
                };
                let (tu, tv) = (tie(dw, sw), tie(dh, sh));
                let u0 = (sx as f32 - tu) / atlas_w;
                let v0 = (sy as f32 - tv) / atlas_h;
                let u1 = ((sx + sw) as f32 - tu) / atlas_w;
                let v1 = ((sy + sh) as f32 - tv) / atlas_h;
                let color = draw.color;
                let texels = if smooth {
                    [sx as f32, sy as f32, (sx + sw) as f32, (sy + sh) as f32]
                } else {
                    [0.0; 4]
                };
                let base = quad_idx * 4;
                verts.push(TextVertex {
                    pos: [nx0, ny0],
                    uv: [u0, v0],
                    color,
                    texels,
                });
                verts.push(TextVertex {
                    pos: [nx1, ny0],
                    uv: [u1, v0],
                    color,
                    texels,
                });
                verts.push(TextVertex {
                    pos: [nx0, ny1],
                    uv: [u0, v1],
                    color,
                    texels,
                });
                verts.push(TextVertex {
                    pos: [nx1, ny1],
                    uv: [u1, v1],
                    color,
                    texels,
                });
                idxs.extend_from_slice(&[base, base + 2, base + 1, base + 1, base + 2, base + 3]);
                quad_idx += 1;
            }
        }
        let vbuf_borrow = self.text_vbuf.borrow();
        let ibuf_borrow = self.text_ibuf.borrow();
        self.queue
            .write_buffer(&vbuf_borrow, 0, bytemuck::cast_slice(&verts));
        self.queue
            .write_buffer(&ibuf_borrow, 0, bytemuck::cast_slice(&idxs));
        ranges
    }

    /// Build one frame's screen-overlay geometry from `prims` (see
    /// [`legaia_render_kernels::screen_prim::build_geometry`]), grow the dynamic
    /// vertex/index buffers if needed, upload the geometry, and cache the
    /// per-run draw list for [`Self::draw_screen_overlay`]. The staging pass
    /// of [`RenderTarget::ScreenOverlay`].
    /// The geometry space is the **PSX display** (320x240), not the window:
    /// every retail screen-space emitter authors there and clamps against it,
    /// so handing `build_geometry` the surface size would pin the overlay into
    /// the top-left corner of a larger frame. See
    /// [`legaia_render_kernels::screen_prim::build_geometry`].
    pub(super) fn stage_screen_overlay(
        &self,
        prims: &[legaia_render_kernels::screen_prim::ScreenPrim],
    ) {
        self.stage_screen_overlay_split(&[], prims);
    }

    /// Stage two ordering-table lists into the one overlay buffer: `under`
    /// (drawn before the 2D sprite / text overlays) first, then `over`. Each
    /// list is ordered on its own by the shared builder; the split point is
    /// the number of runs `under` produced. `under`'s backdrops
    /// ([`legaia_render_kernels::screen_prim::split_backdrop`]) lead the
    /// buffer as a list of their own, which the scene pass draws first.
    pub(super) fn stage_screen_overlay_split(
        &self,
        under: &[legaia_render_kernels::screen_prim::ScreenPrim],
        over: &[legaia_render_kernels::screen_prim::ScreenPrim],
    ) {
        let (w, h) = (self.screen_display_w.get(), self.screen_display_h.get());
        use legaia_render_kernels::screen_prim::{
            DitherCut, OverlayGeometry, append_geometry_each_cut, build_geometry_widened_cut,
            run_tris, split_backdrop,
        };
        let widen = self.screen_widen();
        let cut = self
            .dither_cut
            .get()
            .map(|(through, _)| DitherCut { through });
        let build_geometry = |list: &[legaia_render_kernels::screen_prim::ScreenPrim], w, h| {
            build_geometry_widened_cut(list, w, h, widen, cut)
        };
        let append =
            |geo: &mut OverlayGeometry, list: &[legaia_render_kernels::screen_prim::ScreenPrim]| {
                if list.is_empty() {
                    return;
                }
                let tail = build_geometry(list, w, h);
                let (vbase, ibase) = (geo.vertices.len() as u32, geo.indices.len() as u32);
                geo.vertices.extend(tail.vertices);
                geo.indices.extend(tail.indices.iter().map(|i| i + vbase));
                geo.runs.extend(tail.runs.into_iter().map(|mut r| {
                    r.index_start += ibase;
                    r
                }));
            };
        let (backdrop, mut under) = split_backdrop(under);
        // The scene-sorted primitives, into working lists that live on
        // between frames.
        let mut scratch = self.screen_overlay_sorted_staging.borrow_mut();
        let (sorted, order) = &mut *scratch;
        sorted.clear();
        sorted.extend(under.iter().filter(|p| p.scene_key().is_some()).copied());
        under.retain(|p| p.scene_key().is_none());
        let mut geo = build_geometry(&backdrop, w, h);
        self.screen_overlay_backdrop_runs.set(geo.runs.len());
        // Each scene-sorted primitive stages alone, so the blend pass can
        // draw it at its own key, and in the order that pass draws them: key
        // far to near, a tie latest first (`psx_blend::sort_blend_list` on
        // their list positions). A stretch the pass draws back to back is
        // then one stretch of runs, which merges into few draws.
        {
            let key = |p: &legaia_render_kernels::screen_prim::ScreenPrim| {
                crate::psx_blend::snap_depth_key(p.scene_key().unwrap_or(f32::NAN))
            };
            // `(source index, primitive)` in draw order.
            order.clear();
            order.extend(sorted.iter().copied().enumerate());
            order.sort_by(|(a, pa), (b, pb)| key(pb).total_cmp(&key(pa)).then(b.cmp(a)));
            sorted.clear();
            sorted.extend(order.iter().map(|&(_, p)| p));
            let mut spans = self.screen_overlay_sorted.borrow_mut();
            spans.clear();
            append_geometry_each_cut(&mut geo, sorted, w, h, widen, cut, |k, runs| {
                spans.push(crate::renderer::state::SortedOverlay {
                    key: key(&sorted[k]),
                    scene_key: sorted[k].scene_key().unwrap_or(f32::NAN),
                    runs,
                    tris: None,
                    untextured: matches!(
                        sorted[k],
                        legaia_render_kernels::screen_prim::ScreenPrim::Flat(_)
                    ),
                    source: order[k].0,
                });
            });
            for o in spans.iter_mut() {
                o.tris = match &geo.runs[o.runs.clone()] {
                    [r] => run_tris(&geo, r),
                    _ => None,
                };
            }
        }
        self.screen_overlay_sorted_drawn.set(false);
        append(&mut geo, &under);
        self.screen_overlay_under_runs.set(geo.runs.len());
        append(&mut geo, over);
        // PSX mode on the native target: the corners take the GPU's pixel
        // centre and the texels its half-texel bias, as the 3D pass's do
        // (`psx_native_centre` / `psx_texel_uv`). A sprite drawn one texel
        // per pixel samples the same texels either way; a scaled quad (an
        // ending vignette's shrunk photo panel) samples the GPU's.
        //
        // Under the PCSX-Redux texel rule (an instrument for that emulator's
        // captures, `PsxTexelRule::PcsxRedux`) a textured quad takes no
        // half-texel bias. A flat `POLY_FT4` is walked whole from the left
        // edge's `U` / `V` at the first column (`SoftRenderer::drawPoly4TEx4`:
        // `posX = m_leftU`) and the row's own `V`; a `POLY_GT4` splits into
        // two triangles, which take the texel at the pixel centre along the
        // row and at the row itself (the 3D pass's rule, `psx_texel_uv`). One
        // texel per pixel reads the same texel either way; a scaled quad - a
        // fog sheet - reads its emulator's. The [`PCSX_TEXEL_NUDGE`] keeps an
        // exact texel boundary from rounding down through the host's
        // interpolation.
        let (snap, dither) = self.psx_snap_params();
        // PSX mode's blend rule rides each vertex's flags (the overlay shader
        // has no uniforms): bit 8 the GPU's 5-bit arithmetic, bit 9 the
        // PCSX-Redux instrument's, bit 10 that emulator's dither
        // (`blend_out` in the overlay shader), bit 11 the console's dither
        // (a Gouraud quad's opaque write, `opaque_out`).
        // The bits are the shared kernel's decision (`screen_prim::psx_rule_flags`),
        // which the play page's stream stamps too.
        use legaia_render_kernels::screen_prim::{PsxScreenRule, psx_rule_flags, stamp_rule_flags};
        let rule_bits = psx_rule_flags(
            match self.psx_blend_rule() {
                0 => PsxScreenRule::Off,
                1 => PsxScreenRule::Gpu,
                _ => PsxScreenRule::PcsxRedux,
            },
            dither >= 0.5,
        );
        if rule_bits != 0 {
            for v in geo.vertices.iter_mut() {
                v.flags = stamp_rule_flags(v.flags, rule_bits);
            }
        }
        use legaia_render_kernels::screen_prim::{QuadPacket, quad_packet};
        let mut packets: Vec<QuadPacket> = Vec::new();
        if snap >= 1.5 {
            // The quad's packet, for the fragment's integer interpolation.
            // The biases below serve a quad that has none. A widened view's
            // stage is as wide as its viewport (`psx_stage_w`), and the
            // packets count its columns where that viewport is the target.
            let view_w = (w as f32 * widen).round() as u32;
            if self.target_size() == (view_w, h) {
                packets.extend(geo.vertices.chunks(4).map(|q| quad_packet(q, view_w, h)));
            }
            let pcsx = snap >= 2.5;
            // The sample point of `psx_native_centre_rule`: the console's
            // integer point, or the PCSX-Redux span's.
            let dx = if pcsx {
                -(1.0 - 2.0 / 256.0) / view_w as f32
            } else {
                1.0 / view_w as f32
            };
            let dy = 1.0 / h as f32;
            for (quad_n, quad) in geo.vertices.chunks_mut(4).enumerate() {
                let flags = quad[0].flags;
                let bias = if !pcsx {
                    [0.5; 2]
                } else if flags & legaia_render_kernels::screen_prim::FLAG_GOURAUD != 0
                    && quad.len() == 4
                {
                    // Half a pixel's step along the top edge, the row's.
                    let px = (quad[1].pos[0] - quad[0].pos[0]) * view_w as f32 * 0.5;
                    if px.abs() > f32::EPSILON {
                        [
                            0.5 * (quad[1].uv[0] - quad[0].uv[0]) / px + PCSX_TEXEL_NUDGE,
                            0.5 * (quad[1].uv[1] - quad[0].uv[1]) / px + PCSX_TEXEL_NUDGE,
                        ]
                    } else {
                        [PCSX_TEXEL_NUDGE; 2]
                    }
                } else {
                    [PCSX_TEXEL_NUDGE; 2]
                };
                // The PCSX-Redux walk fills the polygon its chains bound,
                // whatever the packet's two triangles cover: the host
                // offers the packet's box and the fragment keeps the
                // walk's pixels (`overlay_walked`).
                // A quad that splits is two such walks: `v0` and `v3` stand
                // together on the box's corner and the two corners they share
                // far out along its sides, so each half's triangle holds the
                // whole box.
                if pcsx
                    && quad.len() == 4
                    && quad.iter().all(|v| v.depth == quad[0].depth)
                    && let Some(&p) = packets.get(quad_n)
                    && p.n == 4
                {
                    use legaia_render_kernels::screen_prim as sp;
                    let lo = |c: [i16; 4]| f32::from(c.into_iter().min().unwrap_or(0));
                    let hi = |c: [i16; 4]| f32::from(c.into_iter().max().unwrap_or(0));
                    let (x0, x1) = (lo(p.x) - 1.0, hi(p.x) + 1.0);
                    let (y0, y1) = (lo(p.y) - 1.0, hi(p.y) + 1.0);
                    let (corners, bit) = if sp::walks_whole(flags) {
                        (
                            [[x0, y0], [x1, y0], [x0, y1], [x1, y1]],
                            sp::FLAG_WALK_BOXED,
                        )
                    } else {
                        let (far_x, far_y) = (2.0 * x1 - x0, 2.0 * y1 - y0);
                        (
                            [[x0, y0], [far_x, y0], [x0, far_y], [x0, y0]],
                            sp::FLAG_HALVES_BOXED,
                        )
                    };
                    for (v, [x, y]) in quad.iter_mut().zip(corners) {
                        v.pos = [2.0 * x / view_w as f32 - 1.0, 1.0 - 2.0 * y / h as f32];
                        v.flags |= bit;
                    }
                }
                for v in quad {
                    v.pos[0] += dx;
                    v.pos[1] -= dy;
                    if v.flags & legaia_render_kernels::screen_prim::FLAG_TEXTURED != 0 {
                        v.uv[0] += bias[0];
                        v.uv[1] += bias[1];
                    }
                }
            }
        }
        if self.layout_is_fractional() && !self.psx_mode.get() {
            packets.extend(geo.vertices.chunks(4).map(texel_bounds));
            // The nearest texel decides whether a pixel draws at all: one on
            // a boundary reads the same side from both triangles
            // (`texel_tie_nudge`). The bounds above are the quad's own.
            let ties = self.texel_ties.get();
            for v in geo.vertices.iter_mut().filter(|_| ties) {
                if v.flags & legaia_render_kernels::screen_prim::FLAG_TEXTURED != 0 {
                    v.uv = v.uv.map(|t| t - TEXEL_TIE_NUDGE);
                }
            }
        }
        self.screen_overlay_runs.borrow_mut().clone_from(&geo.runs);
        if geo.is_empty() {
            return;
        }
        let needed_v = geo.vertices.len() as u32;
        let needed_i = geo.indices.len() as u32;
        if needed_v > self.screen_overlay_vcap.get() {
            let cap = needed_v.next_power_of_two().max(needed_v);
            *self.screen_overlay_vbuf.borrow_mut() =
                self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("screen overlay vertex buffer (resized)"),
                    size: (cap as u64) * OVERLAY_VERTEX_STRIDE,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
            self.screen_overlay_vcap.set(cap);
        }
        if needed_i > self.screen_overlay_icap.get() {
            let cap = needed_i.next_power_of_two().max(needed_i);
            *self.screen_overlay_ibuf.borrow_mut() =
                self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("screen overlay index buffer (resized)"),
                    size: (cap as u64) * 4,
                    usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
            self.screen_overlay_icap.set(cap);
        }
        let vbuf_borrow = self.screen_overlay_vbuf.borrow();
        let ibuf_borrow = self.screen_overlay_ibuf.borrow();
        self.queue
            .write_buffer(&vbuf_borrow, 0, &overlay_vertices(&geo.vertices, &packets));
        self.queue
            .write_buffer(&ibuf_borrow, 0, bytemuck::cast_slice(&geo.indices));
    }

    /// Draw the runs staged by [`Self::stage_screen_overlay`]: one indexed
    /// draw per [`legaia_render_kernels::screen_prim::DrawRun`], binding the opaque
    /// pipeline or the matching per-ABR blend pipeline. Groups 0 = the shared
    /// PSX VRAM texture.
    /// Stage the scene-viewport fill for this frame: when the target is a
    /// scene with a non-black clear colour and a
    /// [`scene viewport`](Self::set_scene_viewport) narrower than the target,
    /// write one flat quad in that colour over the viewport and return the
    /// colour. The render pass then clears the whole target black and draws
    /// the quad first, so only the stage rect reads as the clear colour -
    /// before this, a stage battle's sky clear filled the letterbox bars too.
    pub(super) fn stage_viewport_fill(&self, target: &RenderTarget<'_>) -> Option<[f32; 4]> {
        let RenderTarget::Scene(scene) = target else {
            return None;
        };
        let c = scene.clear_color?;
        if c[0] == 0.0 && c[1] == 0.0 && c[2] == 0.0 {
            return None;
        }
        let (x, y, w, h) = self.scene_viewport.get()?;
        let (full_w, full_h) = self.target_size();
        if w == 0 || h == 0 || x + w > full_w || y + h > full_h || (w, h) == (full_w, full_h) {
            return None;
        }
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let (sw, sh) = (
            legaia_render_kernels::vram_capture::PSX_SCREEN_WIDTH as i16,
            legaia_render_kernels::vram_capture::PSX_SCREEN_HEIGHT as i16,
        );
        let quad = legaia_render_kernels::screen_prim::ScreenPrim::Flat(
            legaia_render_kernels::screen_prim::FlatQuad {
                xy: [(0, 0), (sw, 0), (0, sh), (sw, sh)],
                color: [byte(c[0]), byte(c[1]), byte(c[2]), 255],
                gouraud: None,
                semi_transparent: false,
                abr_mode: 0,
                ot_index: 0,
                depth: None,
            },
        );
        let geo = legaia_render_kernels::screen_prim::build_geometry(&[quad], sw as u32, sh as u32);
        self.queue.write_buffer(
            &self.viewport_fill_vbuf,
            0,
            &overlay_vertices(&geo.vertices, &[]),
        );
        self.queue.write_buffer(
            &self.viewport_fill_ibuf,
            0,
            bytemuck::cast_slice(&geo.indices),
        );
        Some(c)
    }

    /// Draw one staged quad overlay (`count` quads from `base_quad` of the
    /// buffers [`Self::stage_quad_overlays`] filled, already bound): the
    /// alpha pipeline outside the overlay's [`OverlayBlendSpan`]s, the
    /// span's ABR pipeline inside one, in draw order.
    pub(super) fn draw_quad_overlay(
        &self,
        rp: &mut wgpu::RenderPass<'_>,
        overlay: &TextOverlay<'_>,
        base_quad: u32,
        count: u32,
    ) {
        if count == 0 {
            return;
        }
        rp.set_bind_group(0, &overlay.atlas.bind_group, &[]);
        for (start, n, abr) in OverlayBlendSpan::segments(overlay.blend, count) {
            match abr {
                None => rp.set_pipeline(
                    &self.text_pipeline[usize::from(self.ui_psx_tint.get())][self.psx_blend_rule()],
                ),
                Some(mode) => {
                    rp.set_blend_constant(self.mode0_blend_color());
                    rp.set_pipeline(
                        &self.text_blend_pipelines[usize::from(self.ui_psx_tint.get())]
                            [self.psx_blend_rule()][mode as usize],
                    );
                }
            }
            let first = (base_quad + start) * 6;
            rp.draw_indexed(first..first + n * 6, 0, 0..1);
        }
    }

    pub(super) fn draw_screen_overlay(&self, rp: &mut wgpu::RenderPass<'_>, vram: &UploadedVram) {
        self.draw_screen_overlay_runs(rp, vram, false);
    }

    /// Draw one half of the staged runs: `under == true` draws the runs of
    /// the `under` list [`Self::stage_screen_overlay_split`] staged, `false`
    /// the rest.
    pub(super) fn draw_screen_overlay_runs(
        &self,
        rp: &mut wgpu::RenderPass<'_>,
        vram: &UploadedVram,
        under: bool,
    ) {
        let all = self.screen_overlay_runs.borrow();
        let split = self.screen_overlay_under_runs.get().min(all.len());
        let back = self.screen_overlay_backdrop_runs.get().min(split);
        // The scene-sorted primitives follow the backdrops; the blend pass
        // drew them already unless no blend pass ran, and then they draw
        // here first, in their list order.
        let sorted = self.screen_overlay_sorted.borrow();
        let sorted_end = sorted
            .iter()
            .map(|o| o.runs.end)
            .max()
            .unwrap_or(back)
            .clamp(back, split);
        let runs = if under {
            if !self.screen_overlay_sorted_drawn.get() && !sorted.is_empty() {
                let mut by_source: Vec<&crate::renderer::state::SortedOverlay> =
                    sorted.iter().collect();
                by_source.sort_by_key(|o| o.source);
                for o in by_source {
                    if let Some(runs) = all.get(o.runs.clone()) {
                        self.draw_runs(rp, vram, runs);
                    }
                }
            }
            &all[sorted_end..split]
        } else {
            &all[split..]
        };
        self.draw_runs(rp, vram, runs);
    }

    /// Draw the scene-sorted primitives `spans` of
    /// [`Self::screen_overlay_sorted`] (indices into that list, which the
    /// blend pass draws in list order) from inside the scene pass's blend
    /// pass, and mark them drawn. Their runs merge where no two quads of a
    /// merged run share a pixel, or none is textured
    /// (`screen_prim::merge_disjoint_runs`), so the
    /// stretch costs a draw per merged run, not per primitive.
    pub(super) fn draw_screen_overlay_sorted(
        &self,
        rp: &mut wgpu::RenderPass<'_>,
        vram: &UploadedVram,
        spans: std::ops::Range<usize>,
    ) {
        let all = self.screen_overlay_runs.borrow();
        let sorted = self.screen_overlay_sorted.borrow();
        let mut scratch = self.screen_overlay_sorted_scratch.borrow_mut();
        let (merged, chain) = &mut *scratch;
        merged.clear();
        legaia_render_kernels::screen_prim::merge_disjoint_runs(
            sorted.get(spans).unwrap_or_default().iter().flat_map(|o| {
                all.get(o.runs.clone())
                    .unwrap_or_default()
                    .iter()
                    .map(|r| (*r, o.tris, o.untextured))
            }),
            merged,
            chain,
        );
        self.draw_runs(rp, vram, merged);
        self.screen_overlay_sorted_drawn.set(true);
    }

    /// Draw the staged backdrops - the screen primitives at the far plane,
    /// retail's farthest ordering-table bucket - ahead of the scene's 3D
    /// draws, so blended scene primitives (which write no depth) land over
    /// them as they do over retail's first-drawn packets.
    pub(super) fn draw_screen_overlay_backdrop_runs(
        &self,
        rp: &mut wgpu::RenderPass<'_>,
        vram: &UploadedVram,
    ) {
        let all = self.screen_overlay_runs.borrow();
        let back = self.screen_overlay_backdrop_runs.get().min(all.len());
        self.draw_runs(rp, vram, &all[..back]);
    }

    fn draw_runs(
        &self,
        rp: &mut wgpu::RenderPass<'_>,
        vram: &UploadedVram,
        runs: &[legaia_render_kernels::screen_prim::DrawRun],
    ) {
        use legaia_render_kernels::screen_prim::BlendClass;
        if runs.is_empty() {
            return;
        }
        // Mode 0's background factor (`psx_blend::blend_state`).
        rp.set_blend_constant(self.mode0_blend_color());
        rp.set_bind_group(0, &vram.bind_group, &[]);
        let vbuf_borrow = self.screen_overlay_vbuf.borrow();
        let ibuf_borrow = self.screen_overlay_ibuf.borrow();
        rp.set_vertex_buffer(0, vbuf_borrow.slice(..));
        rp.set_index_buffer(ibuf_borrow.slice(..), wgpu::IndexFormat::Uint32);
        // A semi-transparent run draws twice: its textured prims' STP-clear
        // texels solid first (`fs_semi_opaque`), then the blend pipeline for
        // the STP-set texels and the untextured prims - the PSX per-texel
        // rule, which a single fixed-function blend state cannot express.
        let mut bound_opaque = false;
        for run in runs.iter() {
            let range = run.index_start..run.index_start + run.index_count;
            match run.class {
                BlendClass::Opaque => {
                    if !bound_opaque {
                        rp.set_pipeline(&self.screen_overlay_pipeline);
                        bound_opaque = true;
                    }
                }
                BlendClass::Semi(mode) => {
                    rp.set_pipeline(&self.screen_overlay_semi_opaque_pipeline);
                    rp.draw_indexed(range.clone(), 0, 0..1);
                    rp.set_pipeline(&self.screen_overlay_blend_pipelines[(mode & 0x3) as usize]);
                    bound_opaque = false;
                }
            }
            rp.draw_indexed(range, 0, 0..1);
        }
    }
}

/// The `n` of a packet that carries only a textured quad's texel bounds.
const PACKET_TEXEL_BOUNDS: u32 = 5;

/// A quad's first and last texels as the packet fields the overlay shader
/// box-filters inside (`smooth_word`): a stage magnified by an odd fraction
/// must not blend in the sprite packed beside this one.
fn texel_bounds(
    q: &[legaia_render_kernels::screen_prim::ScreenVertex],
) -> legaia_render_kernels::screen_prim::QuadPacket {
    let mut p = legaia_render_kernels::screen_prim::QuadPacket::default();
    if q[0].flags & legaia_render_kernels::screen_prim::FLAG_TEXTURED == 0 {
        return p;
    }
    let span = |axis: usize| {
        let (lo, hi) = q.iter().fold((f32::MAX, f32::MIN), |(lo, hi), v| {
            (lo.min(v.uv[axis]), hi.max(v.uv[axis]))
        });
        let byte = |v: f32| v.clamp(0.0, 255.0) as u8;
        [byte(lo.floor()), byte((hi.ceil() - 1.0).max(lo.floor()))]
    };
    (p.u[..2]).copy_from_slice(&span(0));
    (p.v[..2]).copy_from_slice(&span(1));
    p.n = PACKET_TEXEL_BOUNDS;
    p
}

/// The texel offset a composited screen quad samples with under the
/// PCSX-Redux texel rule: that emulator takes none, and this sliver only
/// keeps a texel the walk lands on exactly from reading as the one before
/// through the host's interpolation.
const PCSX_TEXEL_NUDGE: f32 = 1.0 / 64.0;

/// Byte stride of the overlay pipelines' vertex: the shared
/// [`legaia_render_kernels::screen_prim::ScreenVertex`], then its quad's
/// [`legaia_render_kernels::screen_prim::QuadPacket`].
pub(crate) const OVERLAY_VERTEX_STRIDE: u64 =
    legaia_render_kernels::screen_prim::SCREEN_VERTEX_STRIDE
        + legaia_render_kernels::screen_prim::QUAD_PACKET_STRIDE;

/// The overlay's vertex bytes: each vertex with quad `i / 4`'s packet behind
/// it, a zero one where `packets` has none.
pub(crate) fn overlay_vertices(
    vertices: &[legaia_render_kernels::screen_prim::ScreenVertex],
    packets: &[legaia_render_kernels::screen_prim::QuadPacket],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(vertices.len() * OVERLAY_VERTEX_STRIDE as usize);
    for (i, v) in vertices.iter().enumerate() {
        let p = packets.get(i / 4).copied().unwrap_or_default();
        out.extend_from_slice(bytemuck::bytes_of(v));
        out.extend_from_slice(bytemuck::bytes_of(&p));
    }
    out
}
