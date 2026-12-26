//! `Renderer` GPU-upload methods: mesh / textured-mesh / VRAM-mesh /
//! color-mesh / lines / font-atlas / texture uploads.

use super::buffer_pool::MeshBufferKind;
use super::*;

/// The `(min, max)` of a mesh's vertices.
fn position_bounds(positions: &[[f32; 3]]) -> ([f32; 3], [f32; 3]) {
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    for p in positions {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    (lo, hi)
}

/// A textured mesh's per-vertex streams, as [`Renderer::upload_vram_mesh`]
/// takes them.
struct VramStreams<'a> {
    positions: &'a [[f32; 3]],
    uvs: &'a [[u8; 2]],
    cba_tsb: &'a [[u16; 2]],
    normals: &'a [[f32; 3]],
    colors: &'a [[u8; 3]],
    /// Corners that skip the draw's cue ([`VERTEX_CUE_SKIP`]); empty for none.
    cue_skip: &'a [bool],
}

/// The VRAM-mesh vertex bytes ([`crate::renderer::VRAM_VERTEX_STRIDE`] per
/// vertex) appended to `bytes`, off the mesh's
/// [`prim_corner_plan`](legaia_render_kernels::prim_near_reject::prim_corner_plan):
/// the one packing a first upload and an in-place re-placement share.
fn pack_vram_vertices(
    bytes: &mut Vec<u8>,
    plan: &[[u32; 5]],
    ordinals: &[u32],
    quad_walk: bool,
    streams: VramStreams<'_>,
    flat_refs: &[[f32; 8]],
) {
    let VramStreams {
        positions,
        uvs,
        cba_tsb,
        normals,
        colors,
        cue_skip,
    } = streams;
    for (i, ((((pos, uv), ct), n), c)) in positions
        .iter()
        .zip(uvs.iter())
        .zip(cba_tsb.iter())
        .zip(normals.iter())
        .zip(colors.iter())
        .enumerate()
    {
        bytes.extend_from_slice(bytemuck::cast_slice(pos));
        // UV padded to 4 bytes (Uint8x4): the third byte is the corner's
        // cue skip ([`VERTEX_CUE_SKIP`]), the fourth unused.
        bytes.push(uv[0]);
        bytes.push(uv[1]);
        bytes.push(if cue_skip.get(i).copied().unwrap_or(false) {
            VERTEX_CUE_SKIP
        } else {
            0
        });
        bytes.push(0);
        bytes.extend_from_slice(&ct[0].to_le_bytes());
        bytes.extend_from_slice(&ct[1].to_le_bytes());
        let n = match quad_walk.then(|| plan[i]) {
            Some([c0, c1, c2, c3, 4])
                if cba_tsb[c0 as usize][1] & psx_blend::TSB_FLAT_QUAD_BIT != 0 =>
            {
                pack_quad_uvs([c0, c1, c2, c3].map(|v| uvs[v as usize]))
            }
            // Any other quad, which the instrument walks as two triangles:
            // its corner UVs, which a fragment of the half whose host
            // triangle the walk did not hand the pixel reads exactly.
            Some([c0, c1, c2, c3, 4]) => pack_quad_uvs([c0, c1, c2, c3].map(|v| uvs[v as usize])),
            // An opaque `FT3`, whose spans the instrument's vertex stage
            // covers whole.
            Some([c0, c1, c2, _, 3])
                if cba_tsb[c0 as usize][1] & psx_blend::TSB_SEMI_TRANSPARENT_BIT == 0
                    && !psx_blend::tsb_gouraud_packet(cba_tsb[c0 as usize][1])
                    && cba_tsb[c0 as usize][1] & 0x180 != 0x100
                    && colors[c0 as usize] == colors[c1 as usize]
                    && colors[c0 as usize] == colors[c2 as usize] =>
            {
                pack_quad_uvs([c0, c1, c2, c2].map(|v| uvs[v as usize]))
            }
            Some(_) => [QUAD_WALK_OFF; 3],
            None => *n,
        };
        bytes.extend_from_slice(bytemuck::cast_slice(&n));
        // Baked prim colour, raw bytes (Uint8x4; alpha slot unused).
        bytes.push(c[0]);
        bytes.push(c[1]);
        bytes.push(c[2]);
        bytes.push(0);
        let mut flat = flat_refs.get(i).copied().unwrap_or([0.0; 8]);
        // A quad the instrument splits, with no flat refs: its corners'
        // packet colours in the second half of the lane, which the shader
        // reads only while the first half is zero
        // (`split_quad_corner_colours`).
        if flat_refs.is_empty()
            && let Some([c0, c1, c2, c3, 4]) = quad_walk.then(|| plan[i])
            && cba_tsb[c0 as usize][1] & psx_blend::TSB_FLAT_QUAD_BIT == 0
        {
            for (k, v) in [c0, c1, c2, c3].into_iter().enumerate() {
                let c = colors[v as usize];
                flat[4 + k] =
                    ((u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2])) + 1) as f32;
            }
        }
        bytes.extend_from_slice(bytemuck::cast_slice(&flat));
        bytes.extend_from_slice(bytemuck::cast_slice(&linked_corner_ref(
            i, plan, ordinals, positions,
        )));
    }
}

/// Vertex `i`'s primitive-corner record with its primitive's link ordinal in
/// the count lane.
fn linked_corner_ref(
    i: usize,
    plan: &[[u32; 5]],
    ordinals: &[u32],
    positions: &[[f32; 3]],
) -> legaia_render_kernels::prim_near_reject::PrimRef {
    use legaia_render_kernels::prim_near_reject::{prim_corner_ref, prim_ref_count_lane};
    let mut rec = prim_corner_ref(plan[i], positions);
    rec[3] = prim_ref_count_lane(rec[3], ordinals[i]);
    rec
}

/// A walked half's semi-transparent primitives at their walk places, as its
/// vertices' count lanes carry them ([`MeshRewriteScratch::plan_prims`]).
fn walk_semi_prims(prims: &mut [psx_blend::SemiPrim], walk: Option<&LinkWalk>) {
    if let Some(w) = walk {
        for p in prims {
            p.ordinal = w.place(p.ordinal);
        }
    }
}

/// The colour-mesh vertex bytes ([`crate::renderer::COLOR_VERTEX_STRIDE`]
/// per vertex) appended to `bytes`, as [`pack_vram_vertices`] for the
/// untextured half.
fn pack_color_vertices(
    bytes: &mut Vec<u8>,
    plan: &[[u32; 5]],
    ordinals: &[u32],
    positions: &[[f32; 3]],
    colors: &[[u8; 3]],
    blend: &[u16],
    cue_skip: &[bool],
) {
    for (i, (pos, c)) in positions.iter().zip(colors.iter()).enumerate() {
        bytes.extend_from_slice(bytemuck::cast_slice(pos));
        bytes.push(c[0]);
        bytes.push(c[1]);
        bytes.push(c[2]);
        bytes.push(0xFF); // opaque alpha (Unorm8x4)
        let word = blend.get(i).copied().unwrap_or(0) as u32
            | if cue_skip.get(i).copied().unwrap_or(false) {
                BLEND_CUE_SKIP
            } else {
                0
            };
        bytes.extend_from_slice(&word.to_le_bytes());
        bytes.extend_from_slice(bytemuck::cast_slice(&linked_corner_ref(
            i, plan, ordinals, positions,
        )));
    }
}

/// The vertex bytes the frame's in-place re-placements
/// ([`Renderer::rewrite_vram_mesh_positions`],
/// [`Renderer::rewrite_color_mesh_positions`]) stage, and the buffers they
/// land in: one queue write of every mesh's bytes and one copy each
/// ([`Renderer::record_mesh_rewrites`]), not a queue write per mesh, whose
/// staging the driver allocates afresh every call. Kept on the renderer, so
/// a body re-placed every frame allocates nothing.
#[derive(Default)]
pub(crate) struct MeshRewriteScratch {
    staged: Vec<u8>,
    /// `(target, offset into staged, size)`, in the order written.
    copies: Vec<(wgpu::Buffer, u64, u64)>,
    plan: Vec<[u32; 5]>,
    ordinals: Vec<u32>,
    plan_scratch: legaia_render_kernels::prim_near_reject::PrimPlanScratch,
    /// The staged bytes' upload buffer, grown to the largest frame's.
    staging: Option<wgpu::Buffer>,
    /// One fresh upload's vertex bytes: effect meshes upload every frame.
    packed: Vec<u8>,
    /// One fresh upload's indices with their semi-transparent tail, and
    /// the tail's per-ABR buckets.
    tail: Vec<u32>,
    tail_buckets: [Vec<u32>; 4],
}

impl MeshRewriteScratch {
    /// Fill `plan` and `ordinals` for a mesh, each ordinal its place in
    /// `walk` when the mesh is one half of a body's walk; the places the mesh
    /// takes in the frame's link count (its primitives, or the walk's span).
    fn plan_prims(&mut self, vertex_count: usize, indices: &[u32], walk: Option<&LinkWalk>) -> u32 {
        use legaia_render_kernels::prim_near_reject as near;
        near::prim_corner_plan_into(
            vertex_count,
            indices,
            &mut self.plan,
            &mut self.plan_scratch,
        );
        let count = near::prim_link_ordinals_into(&self.plan, indices, &mut self.ordinals);
        match walk {
            Some(w) => {
                for o in self.ordinals.iter_mut() {
                    *o = w.place(*o);
                }
                w.span()
            }
            None => count,
        }
    }

    /// Mark the textured mesh's both-sided quads in the ordinals
    /// [`Self::plan_prims`] placed.
    fn mark_masked(&mut self, indices: &[u32], positions: &[[f32; 3]]) {
        legaia_render_kernels::prim_near_reject::mark_masked_quads(
            &self.plan,
            indices,
            positions,
            &mut self.ordinals,
        );
    }
}

impl Renderer {
    pub fn upload_mesh(&self, positions: &[[f32; 3]], indices: &[u32]) -> Result<UploadedMesh> {
        if !indices.len().is_multiple_of(3) {
            anyhow::bail!("mesh index count {} is not a multiple of 3", indices.len());
        }
        if let Some(&max_idx) = indices.iter().max()
            && (max_idx as usize) >= positions.len()
        {
            anyhow::bail!("mesh index {} >= vertex count {}", max_idx, positions.len());
        }
        let vertex_buf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("mesh vertex buffer"),
                contents: bytemuck::cast_slice(positions),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let index_buf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("mesh index buffer"),
                contents: bytemuck::cast_slice(indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        Ok(UploadedMesh {
            vertex_buf,
            index_buf,
            index_count: indices.len() as u32,
        })
    }

    /// Upload a textured mesh: positions + UVs (paired by index, same length)
    /// plus triangle indices. Vertex+UV data is interleaved as `[x,y,z,u,v]`
    /// so it matches the textured-mesh pipeline's vertex layout in one buffer.
    pub fn upload_textured_mesh(
        &self,
        positions: &[[f32; 3]],
        uvs: &[[f32; 2]],
        indices: &[u32],
    ) -> Result<UploadedTexturedMesh> {
        if positions.len() != uvs.len() {
            anyhow::bail!(
                "textured mesh: positions ({}) and uvs ({}) length mismatch",
                positions.len(),
                uvs.len()
            );
        }
        if !indices.len().is_multiple_of(3) {
            anyhow::bail!(
                "textured mesh: index count {} is not a multiple of 3",
                indices.len()
            );
        }
        if let Some(&max_idx) = indices.iter().max()
            && (max_idx as usize) >= positions.len()
        {
            anyhow::bail!(
                "textured mesh index {} >= vertex count {}",
                max_idx,
                positions.len()
            );
        }
        // Interleave: [x,y,z,u,v] per vertex (5 f32 = 20 bytes, matches the
        // pipeline's 20-byte stride).
        let mut interleaved = Vec::with_capacity(positions.len() * 5);
        for (p, uv) in positions.iter().zip(uvs.iter()) {
            interleaved.push(p[0]);
            interleaved.push(p[1]);
            interleaved.push(p[2]);
            interleaved.push(uv[0]);
            interleaved.push(uv[1]);
        }
        let vertex_buf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("textured mesh vertex buffer"),
                contents: bytemuck::cast_slice(&interleaved),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let index_buf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("textured mesh index buffer"),
                contents: bytemuck::cast_slice(indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        Ok(UploadedTexturedMesh {
            vertex_buf,
            index_buf,
            index_count: indices.len() as u32,
        })
    }

    /// Upload a CPU-side [`Vram`] as a 1024×512 R16Uint texture. The fragment
    /// shader reads from it via `textureLoad` (no sampler - Uint textures
    /// aren't filterable on most backends, and PSX texture lookup is
    /// integer-exact anyway).
    pub fn upload_vram(&self, vram: &Vram) -> Result<UploadedVram> {
        let size = wgpu::Extent3d {
            width: VRAM_WIDTH as u32,
            height: VRAM_HEIGHT as u32,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("psx vram"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R16Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            vram.as_bytes(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(VRAM_WIDTH as u32 * 2),
                rows_per_image: Some(VRAM_HEIGHT as u32),
            },
            size,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("psx vram bg"),
            layout: &self.vram_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            }],
        });
        let generation = self.vram_upload_counter.get() + 1;
        self.vram_upload_counter.set(generation);
        Ok(UploadedVram {
            bind_group,
            generation,
        })
    }

    /// Upload a VRAM mesh: position + per-vertex `(u, v)` (each 0..255) +
    /// per-vertex `(cba, tsb)` PSX VRAM addresses + per-vertex baked prim
    /// colour, plus triangle indices. Vertex layout matches the VRAM-mesh
    /// pipeline's [`crate::renderer::VRAM_VERTEX_STRIDE`], with the flat
    /// bucket-depth reference zeroed (see
    /// [`Self::upload_vram_mesh_with_flat_refs`]).
    ///
    /// `colors` is the TMD prim's colour word (`legaia_tmd::mesh::VramMesh`'s
    /// `colors`), uploaded as raw bytes. The fragment shader modulates the
    /// texel by it exactly as the PSX GPU does - `texel * colour / 128` - so
    /// `0x80` leaves the texel alone, below darkens and above brightens. This
    /// is retail's field lighting; there is no runtime light source.
    pub fn upload_vram_mesh(
        &self,
        positions: &[[f32; 3]],
        uvs: &[[u8; 2]],
        cba_tsb: &[[u16; 2]],
        normals: &[[f32; 3]],
        colors: &[[u8; 3]],
        indices: &[u32],
    ) -> Result<UploadedVramMesh> {
        self.upload_vram_mesh_with_flat_refs(
            positions,
            uvs,
            cba_tsb,
            normals,
            colors,
            indices,
            &[],
            None,
        )
    }

    /// [`Self::upload_vram_mesh`] for the continent ground: each vertex also
    /// carries its cell's `[x0, z0, x1, z1, y00, y10, y01, y11]`
    /// (`legaia_engine_field::overworld_draw_order::ground_flat_refs`), from
    /// which the vertex shader re-projects the cell's four corners and, on
    /// the overworld (a non-zero curvature scale), draws the whole cell at
    /// its ordering-table bucket's depth instead of its own per-pixel depth.
    /// An empty `flat_refs` uploads zeros, which the shader reads as "no
    /// flat depth". `walk` as in [`Self::upload_vram_mesh_linked`].
    #[allow(clippy::too_many_arguments)]
    pub fn upload_vram_mesh_with_flat_refs(
        &self,
        positions: &[[f32; 3]],
        uvs: &[[u8; 2]],
        cba_tsb: &[[u16; 2]],
        normals: &[[f32; 3]],
        colors: &[[u8; 3]],
        indices: &[u32],
        flat_refs: &[[f32; 8]],
        walk: Option<LinkWalk>,
    ) -> Result<UploadedVramMesh> {
        self.upload_vram_mesh_walked(
            VramStreams {
                positions,
                uvs,
                cba_tsb,
                normals,
                colors,
                cue_skip: &[],
            },
            indices,
            flat_refs,
            walk,
        )
    }

    /// [`Self::upload_vram_mesh`] for the textured half of a body drawn as
    /// two meshes, placed in its model's walk ([`LinkWalk`]); `None` is
    /// [`Self::upload_vram_mesh`]. `cue_skip` marks the corners that leave
    /// the draw's cue out ([`VERTEX_CUE_SKIP`]: a battle body's Rot-dimmed
    /// limbs, whose colours carry their own cue); empty for none.
    #[allow(clippy::too_many_arguments)]
    pub fn upload_vram_mesh_linked(
        &self,
        positions: &[[f32; 3]],
        uvs: &[[u8; 2]],
        cba_tsb: &[[u16; 2]],
        normals: &[[f32; 3]],
        colors: &[[u8; 3]],
        indices: &[u32],
        walk: Option<LinkWalk>,
        cue_skip: &[bool],
    ) -> Result<UploadedVramMesh> {
        self.upload_vram_mesh_walked(
            VramStreams {
                positions,
                uvs,
                cba_tsb,
                normals,
                colors,
                cue_skip,
            },
            indices,
            &[],
            walk,
        )
    }

    fn upload_vram_mesh_walked(
        &self,
        streams: VramStreams<'_>,
        indices: &[u32],
        flat_refs: &[[f32; 8]],
        walk: Option<LinkWalk>,
    ) -> Result<UploadedVramMesh> {
        let VramStreams {
            positions,
            uvs,
            cba_tsb,
            normals,
            colors,
            cue_skip,
        } = streams;
        if !flat_refs.is_empty() && flat_refs.len() != positions.len() {
            anyhow::bail!(
                "vram mesh flat refs: {} for {} vertices",
                flat_refs.len(),
                positions.len()
            );
        }
        if positions.len() != uvs.len()
            || positions.len() != cba_tsb.len()
            || positions.len() != normals.len()
            || positions.len() != colors.len()
        {
            anyhow::bail!(
                "vram mesh attribute length mismatch: pos={} uvs={} cba_tsb={} normals={} colors={}",
                positions.len(),
                uvs.len(),
                cba_tsb.len(),
                normals.len(),
                colors.len()
            );
        }
        if !indices.len().is_multiple_of(3) {
            anyhow::bail!(
                "vram mesh: index count {} is not a multiple of 3",
                indices.len()
            );
        }
        if let Some(&max_idx) = indices.iter().max()
            && (max_idx as usize) >= positions.len()
        {
            anyhow::bail!(
                "vram mesh index {} >= vertex count {}",
                max_idx,
                positions.len()
            );
        }
        let mut guard = self.mesh_rewrite.borrow_mut();
        let sc = &mut *guard;
        let prim_count = sc.plan_prims(positions.len(), indices, walk.as_ref());
        sc.mark_masked(indices, positions);
        sc.packed.clear();
        sc.packed
            .reserve(positions.len() * crate::renderer::VRAM_VERTEX_STRIDE as usize);
        pack_vram_vertices(
            &mut sc.packed,
            &sc.plan,
            &sc.ordinals,
            self.psx_texel_rule.get() == PsxTexelRule::PcsxRedux,
            VramStreams {
                positions,
                uvs,
                cba_tsb,
                normals,
                colors,
                cue_skip,
            },
            flat_refs,
        );
        let vertex_buf = self.mesh_buffers.upload(
            &self.device,
            &self.queue,
            "vram mesh vertex buffer",
            MeshBufferKind::Vertex,
            &sc.packed,
        );
        // Append the per-ABR-mode semi-transparent tail for the PSX-faithful
        // blend pass. The opaque pass still draws `0..indices.len()`
        // (`index_count` below), so the default path is unchanged.
        let (semi_ranges, mut semi_prims) = psx_blend::append_semi_tail_into(
            &mut sc.tail,
            &mut sc.tail_buckets,
            indices,
            cba_tsb,
            positions,
            &sc.plan,
        );
        walk_semi_prims(&mut semi_prims, walk.as_ref());
        self.mark_wrapping_prims(&mut semi_prims, &sc.tail, colors);
        let index_buf = self.mesh_buffers.upload(
            &self.device,
            &self.queue,
            "vram mesh index buffer",
            MeshBufferKind::Index,
            bytemuck::cast_slice(&sc.tail),
        );
        let cpu = self.keep_cpu_meshes.get().then(|| {
            std::sync::Arc::new(MeshCpuCopy {
                positions: positions.to_vec(),
                words: cba_tsb.to_vec(),
                colors: colors.to_vec(),
                indices: indices.to_vec(),
                textured: true,
                uvs: uvs.to_vec(),
            })
        });
        Ok(UploadedVramMesh {
            vertex_buf,
            index_buf,
            index_count: indices.len() as u32,
            bounds: position_bounds(positions),
            semi_ranges,
            semi_prims,
            prim_count,
            link_walk: walk,
            cpu,
        })
    }

    /// Swap a mesh from [`Self::upload_vram_mesh`] onto a new index list over
    /// the same vertices, without re-uploading them. `positions` and `cba_tsb`
    /// are the streams the mesh was uploaded with. Valid only for a mesh whose
    /// primitives own their vertices (no vertex shared between primitives): a
    /// vertex's corner refs then depend on its own primitive alone, so they
    /// hold under any subset of the primitives. The battle ground grid's
    /// per-frame cell cull is the caller.
    pub fn reindex_vram_mesh(
        &self,
        mesh: &mut UploadedVramMesh,
        positions: &[[f32; 3]],
        cba_tsb: &[[u16; 2]],
        indices: &[u32],
    ) -> Result<()> {
        if !indices.len().is_multiple_of(3) {
            anyhow::bail!(
                "vram mesh reindex: index count {} is not a multiple of 3",
                indices.len()
            );
        }
        if let Some(&max_idx) = indices.iter().max()
            && (max_idx as usize) >= positions.len()
        {
            anyhow::bail!(
                "vram mesh reindex: index {max_idx} >= vertex count {}",
                positions.len()
            );
        }
        let plan =
            legaia_render_kernels::prim_near_reject::prim_corner_plan(positions.len(), indices);
        let (indices_with_tail, semi_ranges, semi_prims) =
            psx_blend::append_semi_tail(indices, cba_tsb, positions, &plan);
        mesh.index_buf = self.mesh_buffers.upload(
            &self.device,
            &self.queue,
            "vram mesh index buffer",
            MeshBufferKind::Index,
            bytemuck::cast_slice(&indices_with_tail),
        );
        mesh.index_count = indices.len() as u32;
        mesh.semi_ranges = semi_ranges;
        mesh.semi_prims = semi_prims;
        if let Some(cpu) = mesh.cpu.as_mut() {
            std::sync::Arc::make_mut(cpu).indices = indices.to_vec();
        }
        Ok(())
    }

    /// Upload an untextured vertex-colour triangle mesh: position + per-vertex
    /// `[r, g, b]` (each 0..255, alpha forced opaque) + triangle indices. The
    /// inverse of [`Self::upload_vram_mesh`] for the `F*`/`G*` props that carry
    /// colours instead of UVs ([`legaia_tmd::mesh::ColorMesh`]). Every prim is
    /// treated as opaque; use [`Self::upload_color_mesh_blended`] when the
    /// source prims carry semi-transparency (ABE) state.
    pub fn upload_color_mesh(
        &self,
        positions: &[[f32; 3]],
        colors: &[[u8; 3]],
        indices: &[u32],
    ) -> Result<UploadedColorMesh> {
        self.upload_color_mesh_blended(positions, colors, indices, &[])
    }

    /// [`Self::upload_color_mesh`] plus per-vertex PSX semi-transparency
    /// state. `blend` is index-aligned with `positions`: each entry is a
    /// blend word packing the prim's ABE enable into bit 15 and its ABR
    /// blend mode into bits 5..=6 ([`psx_blend::pack_blend_word`] - the
    /// same packing the textured path rides on the TSB attribute). All
    /// corners of a triangle must share one word (the mesh builders emit
    /// fresh per-corner vertices per prim). An empty slice means "all
    /// opaque" and is what [`Self::upload_color_mesh`] passes.
    ///
    /// Semi-transparent triangles are duplicated into a per-ABR-mode index
    /// tail ([`psx_blend::append_semi_tail_words`]) drawn by the
    /// PSX-faithful blend pass; on real hardware an untextured ABE prim
    /// blends **all** its pixels (there is no per-texel STP gate), so in
    /// PSX mode the opaque pass discards those prims entirely and the
    /// blend pass owns them. The default (non-PSX) path still draws
    /// everything opaque, unchanged.
    pub fn upload_color_mesh_blended(
        &self,
        positions: &[[f32; 3]],
        colors: &[[u8; 3]],
        indices: &[u32],
        blend: &[u16],
    ) -> Result<UploadedColorMesh> {
        self.upload_color_mesh_linked(positions, colors, indices, blend, None)
    }

    /// [`Self::upload_color_mesh_blended`] for the untextured half of a body
    /// drawn as two meshes, placed in its model's walk ([`LinkWalk`]).
    pub fn upload_color_mesh_linked(
        &self,
        positions: &[[f32; 3]],
        colors: &[[u8; 3]],
        indices: &[u32],
        blend: &[u16],
        walk: Option<LinkWalk>,
    ) -> Result<UploadedColorMesh> {
        self.upload_color_mesh_walked(positions, colors, indices, blend, walk, &[])
    }

    /// [`Self::upload_color_mesh_blended`] with the corners `cue_skip` marks
    /// leaving the draw's cue out ([`BLEND_CUE_SKIP`]: a battle body's
    /// Rot-dimmed limbs, whose colours carry their own cue), at `walk`'s places.
    pub fn upload_color_mesh_cue_skipped(
        &self,
        positions: &[[f32; 3]],
        colors: &[[u8; 3]],
        indices: &[u32],
        blend: &[u16],
        walk: Option<LinkWalk>,
        cue_skip: &[bool],
    ) -> Result<UploadedColorMesh> {
        self.upload_color_mesh_walked(positions, colors, indices, blend, walk, cue_skip)
    }

    fn upload_color_mesh_walked(
        &self,
        positions: &[[f32; 3]],
        colors: &[[u8; 3]],
        indices: &[u32],
        blend: &[u16],
        walk: Option<LinkWalk>,
        cue_skip: &[bool],
    ) -> Result<UploadedColorMesh> {
        if positions.len() != colors.len() {
            anyhow::bail!(
                "color mesh: positions ({}) and colors ({}) length mismatch",
                positions.len(),
                colors.len()
            );
        }
        if !blend.is_empty() && blend.len() != positions.len() {
            anyhow::bail!(
                "color mesh: positions ({}) and blend words ({}) length mismatch",
                positions.len(),
                blend.len()
            );
        }
        if !indices.len().is_multiple_of(3) {
            anyhow::bail!(
                "color mesh: index count {} is not a multiple of 3",
                indices.len()
            );
        }
        if let Some(&max_idx) = indices.iter().max()
            && (max_idx as usize) >= positions.len()
        {
            anyhow::bail!(
                "color mesh index {} >= vertex count {}",
                max_idx,
                positions.len()
            );
        }
        let mut guard = self.mesh_rewrite.borrow_mut();
        let sc = &mut *guard;
        let prim_count = sc.plan_prims(positions.len(), indices, walk.as_ref());
        sc.packed.clear();
        sc.packed
            .reserve(positions.len() * crate::renderer::COLOR_VERTEX_STRIDE as usize);
        pack_color_vertices(
            &mut sc.packed,
            &sc.plan,
            &sc.ordinals,
            positions,
            colors,
            blend,
            cue_skip,
        );
        let vertex_buf = self.mesh_buffers.upload(
            &self.device,
            &self.queue,
            "color mesh vertex buffer",
            MeshBufferKind::Vertex,
            &sc.packed,
        );
        // Append the per-ABR-mode semi-transparent tail for the PSX-faithful
        // blend pass. The opaque pass still draws `0..indices.len()`
        // (`index_count` below), so the default path is unchanged.
        let (semi_ranges, mut semi_prims) = if blend.is_empty() {
            sc.tail.clear();
            sc.tail.extend_from_slice(indices);
            ([(0u32, 0u32); 4], Vec::new())
        } else {
            psx_blend::append_semi_tail_words_into(
                &mut sc.tail,
                &mut sc.tail_buckets,
                indices,
                blend,
                positions,
                &sc.plan,
            )
        };
        walk_semi_prims(&mut semi_prims, walk.as_ref());
        self.mark_wrapping_prims(&mut semi_prims, &sc.tail, colors);
        let index_buf = self.mesh_buffers.upload(
            &self.device,
            &self.queue,
            "color mesh index buffer",
            MeshBufferKind::Index,
            bytemuck::cast_slice(&sc.tail),
        );
        let cpu = self.keep_cpu_meshes.get().then(|| {
            std::sync::Arc::new(MeshCpuCopy {
                positions: positions.to_vec(),
                words: (0..positions.len())
                    .map(|i| [0, blend.get(i).copied().unwrap_or(0)])
                    .collect(),
                colors: colors.to_vec(),
                indices: indices.to_vec(),
                textured: false,
                uvs: Vec::new(),
            })
        });
        Ok(UploadedColorMesh {
            vertex_buf,
            index_buf,
            index_count: indices.len() as u32,
            bounds: position_bounds(positions),
            semi_ranges,
            semi_prims,
            prim_count,
            link_walk: walk,
            cpu,
        })
    }

    /// Move an uploaded VRAM mesh's vertices in place: the vertex bytes
    /// [`Self::upload_vram_mesh`] would pack for these streams, staged for
    /// the mesh's own vertex buffer ([`Self::record_mesh_rewrites`], which
    /// the next encoded frame runs ahead of any draw), and its bounds and
    /// semi-transparent prims' depth keys re-read off the new positions. The
    /// streams other than `positions` and `normals` must be the ones the mesh
    /// was uploaded with (the index tail and its ranges read no position, so
    /// they stand); a body re-placed every frame (a PSX-mode GTE placement)
    /// is the caller. Fails, leaving the mesh alone, on a vertex or index
    /// count the mesh does not have.
    #[allow(clippy::too_many_arguments)]
    pub fn rewrite_vram_mesh_positions(
        &self,
        mesh: &mut UploadedVramMesh,
        positions: &[[f32; 3]],
        uvs: &[[u8; 2]],
        cba_tsb: &[[u16; 2]],
        normals: &[[f32; 3]],
        colors: &[[u8; 3]],
        indices: &[u32],
    ) -> Result<()> {
        let n = positions.len();
        if [uvs.len(), cba_tsb.len(), normals.len(), colors.len()] != [n; 4]
            || (n as u64) * crate::renderer::VRAM_VERTEX_STRIDE != mesh.vertex_buf.size()
            || indices.len() as u32 != mesh.index_count
        {
            anyhow::bail!(
                "vram mesh rewrite: {n} vertices / {} indices onto a mesh of {} bytes / {} indices",
                indices.len(),
                mesh.vertex_buf.size(),
                mesh.index_count
            );
        }
        let mut guard = self.mesh_rewrite.borrow_mut();
        let sc = &mut *guard;
        sc.plan_prims(n, indices, mesh.link_walk.as_ref());
        sc.mark_masked(indices, positions);
        let at = sc.staged.len() as u64;
        pack_vram_vertices(
            &mut sc.staged,
            &sc.plan,
            &sc.ordinals,
            self.psx_texel_rule.get() == PsxTexelRule::PcsxRedux,
            VramStreams {
                positions,
                uvs,
                cba_tsb,
                normals,
                colors,
                cue_skip: &[],
            },
            &[],
        );
        let size = sc.staged.len() as u64 - at;
        if size > 0 {
            mesh.vertex_buf.forget_contents();
            sc.copies.push(((*mesh.vertex_buf).clone(), at, size));
        }
        mesh.bounds = position_bounds(positions);
        psx_blend::refresh_semi_centroids(
            &mut mesh.semi_prims,
            indices,
            positions,
            &sc.plan,
            |v| cba_tsb[v][1],
        );
        if let Some(cpu) = mesh.cpu.as_mut() {
            std::sync::Arc::make_mut(cpu)
                .positions
                .clone_from_slice(positions);
        }
        Ok(())
    }

    /// [`Self::rewrite_vram_mesh_positions`] for a mesh from
    /// [`Self::upload_color_mesh_blended`]: `colors`, `indices` and `blend`
    /// the streams it was uploaded with.
    pub fn rewrite_color_mesh_positions(
        &self,
        mesh: &mut UploadedColorMesh,
        positions: &[[f32; 3]],
        colors: &[[u8; 3]],
        indices: &[u32],
        blend: &[u16],
    ) -> Result<()> {
        let n = positions.len();
        if colors.len() != n
            || !(blend.is_empty() || blend.len() == n)
            || (n as u64) * crate::renderer::COLOR_VERTEX_STRIDE != mesh.vertex_buf.size()
            || indices.len() as u32 != mesh.index_count
        {
            anyhow::bail!(
                "color mesh rewrite: {n} vertices / {} indices onto a mesh of {} bytes / {} indices",
                indices.len(),
                mesh.vertex_buf.size(),
                mesh.index_count
            );
        }
        let mut guard = self.mesh_rewrite.borrow_mut();
        let sc = &mut *guard;
        sc.plan_prims(n, indices, mesh.link_walk.as_ref());
        let at = sc.staged.len() as u64;
        pack_color_vertices(
            &mut sc.staged,
            &sc.plan,
            &sc.ordinals,
            positions,
            colors,
            blend,
            &[],
        );
        let size = sc.staged.len() as u64 - at;
        if size > 0 {
            mesh.vertex_buf.forget_contents();
            sc.copies.push(((*mesh.vertex_buf).clone(), at, size));
        }
        mesh.bounds = position_bounds(positions);
        if !blend.is_empty() {
            psx_blend::refresh_semi_centroids(
                &mut mesh.semi_prims,
                indices,
                positions,
                &sc.plan,
                |v| blend[v],
            );
        }
        if let Some(cpu) = mesh.cpu.as_mut() {
            std::sync::Arc::make_mut(cpu)
                .positions
                .clone_from_slice(positions);
        }
        Ok(())
    }

    /// Land every staged in-place re-placement in its mesh's vertex buffer,
    /// ahead of whatever `enc` records next: one queue write of the staged
    /// bytes (which the queue runs before the submission that carries `enc`)
    /// and one copy per mesh. The frame's first encoder takes them
    /// (the shadow pass's, else the frame's), so every draw of the frame reads
    /// the new vertices. A no-op with nothing staged.
    ///
    /// No mesh is uploaded between [`Self::render`]'s `next_frame` and this,
    /// so a staged target its mesh dropped this frame cannot have been handed
    /// to another mesh yet; a frame that encodes nothing hands its copies to
    /// [`Self::flush_mesh_rewrites`] instead.
    pub(crate) fn record_mesh_rewrites(&self, enc: &mut wgpu::CommandEncoder) {
        let mut guard = self.mesh_rewrite.borrow_mut();
        let sc = &mut *guard;
        if sc.copies.is_empty() {
            sc.staged.clear();
            return;
        }
        let need = sc.staged.len() as u64;
        if sc.staging.as_ref().is_none_or(|b| b.size() < need) {
            sc.staging = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("mesh rewrite staging"),
                size: need.next_power_of_two(),
                usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        let staging = sc.staging.as_ref().expect("grown above");
        self.queue.write_buffer(staging, 0, &sc.staged);
        for (target, at, size) in sc.copies.drain(..) {
            enc.copy_buffer_to_buffer(staging, at, &target, 0, size);
        }
        sc.staged.clear();
    }

    /// [`Self::record_mesh_rewrites`] on an encoder of its own, submitted:
    /// for a frame that encodes nothing (an occluded window, a capture child
    /// that skips [`Self::render`]).
    pub(crate) fn flush_mesh_rewrites(&self) {
        if self.mesh_rewrite.borrow().copies.is_empty() {
            return;
        }
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("mesh rewrite copies"),
            });
        self.record_mesh_rewrites(&mut enc);
        self.submit(std::iter::once(enc.finish()));
    }

    /// Upload a wireframe line mesh: position + per-vertex `[r, g, b, a]`
    /// (each 0..255), plus line indices. Indices form a `LineList`: every
    /// 2 indices = 1 segment.
    pub fn upload_lines(
        &self,
        positions: &[[f32; 3]],
        colors: &[[u8; 4]],
        indices: &[u32],
    ) -> Result<UploadedLines> {
        if positions.len() != colors.len() {
            anyhow::bail!(
                "lines: positions ({}) and colors ({}) length mismatch",
                positions.len(),
                colors.len()
            );
        }
        if !indices.len().is_multiple_of(2) {
            anyhow::bail!(
                "lines: index count {} is not a multiple of 2",
                indices.len()
            );
        }
        if let Some(&max_idx) = indices.iter().max()
            && (max_idx as usize) >= positions.len()
        {
            anyhow::bail!(
                "lines: index {} >= vertex count {}",
                max_idx,
                positions.len()
            );
        }
        // Interleave pos (12) + color (4) = 16 bytes/vertex.
        let mut bytes = Vec::with_capacity(positions.len() * 16);
        for (p, c) in positions.iter().zip(colors.iter()) {
            bytes.extend_from_slice(bytemuck::cast_slice(p));
            bytes.extend_from_slice(c);
        }
        let vertex_buf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("lines vertex buffer"),
                contents: &bytes,
                usage: wgpu::BufferUsages::VERTEX,
            });
        let index_buf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("lines index buffer"),
                contents: bytemuck::cast_slice(indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        Ok(UploadedLines {
            vertex_buf,
            index_buf,
            index_count: indices.len() as u32,
        })
    }

    /// Upload a [`legaia_font::Font`]'s atlas to the GPU. Convenience wrapper
    /// around [`Self::upload_font_atlas`] that pulls dimensions and pixels
    /// from the parsed font directly. Use this when the caller is loading
    /// the dialog font; use the lower-level `upload_font_atlas` for custom
    /// atlases (debug fonts, sprite glyph sheets, etc).
    pub fn upload_font(&self, font: &legaia_font::Font) -> Result<UploadedFontAtlas> {
        let (w, h) = font.atlas_dimensions();
        self.upload_font_atlas(font.atlas_rgba(), w, h)
    }

    /// Upload a sprite atlas. Alias of [`Self::upload_font_atlas`] - sprites
    /// and font glyphs share the textured-quad pipeline (see [`SpriteDraw`](legaia_engine_ui::SpriteDraw)).
    pub fn upload_sprite_atlas(
        &self,
        rgba: &[u8],
        width: u32,
        height: u32,
    ) -> Result<UploadedSpriteAtlas> {
        self.upload_font_atlas(rgba, width, height)
    }

    /// Upload a font atlas. Used by the 2D text pipeline; one atlas can back
    /// many [`TextOverlay`] batches.
    pub fn upload_font_atlas(
        &self,
        rgba: &[u8],
        width: u32,
        height: u32,
    ) -> Result<UploadedFontAtlas> {
        if rgba.len() as u32 != width * height * 4 {
            anyhow::bail!(
                "font atlas RGBA length {} doesn't match {}x{} (expected {})",
                rgba.len(),
                width,
                height,
                width * height * 4
            );
        }
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("font atlas"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // UNORM: the atlas holds PSX glyph bytes and the attachment is
            // UNORM too, so the texel must reach the blend unconverted. An
            // sRGB source would be decoded to linear on sample and then
            // written verbatim, darkening every glyph.
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("font atlas bg"),
            layout: &self.text_atlas_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.text_sampler),
                },
            ],
        });
        Ok(UploadedFontAtlas {
            bind_group,
            width,
            height,
        })
    }

    pub fn upload_texture(&self, rgba: &[u8], width: u32, height: u32) -> Result<UploadedTexture> {
        let expected = (width as usize) * (height as usize) * 4;
        if rgba.len() != expected {
            anyhow::bail!(
                "rgba length mismatch: got {}, expected {}",
                rgba.len(),
                expected
            );
        }
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("uploaded texture"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // UNORM: these are TIM-decoded PSX texels (display-referred), and
            // the attachment is UNORM - no colour-space conversion anywhere on
            // the path (see `choose_surface_format`).
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            size,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("texture bg"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        Ok(UploadedTexture {
            bind_group,
            width,
            height,
        })
    }
}

/// The normal lane's mark for a primitive the quad walk leaves as triangles.
const QUAD_WALK_OFF: f32 = -1.0;

/// A quad's four corner UVs as the three whole numbers the vertex stage's
/// `quad_walk_stage` unpacks: each under `2^24`, which a float holds exactly.
fn pack_quad_uvs(uv: [[u8; 2]; 4]) -> [f32; 3] {
    let w = |a: u8, b: u8, c: u8| (u32::from(a) << 16 | u32::from(b) << 8 | u32::from(c)) as f32;
    [
        w(uv[0][0], uv[0][1], uv[1][0]),
        w(uv[1][1], uv[2][0], uv[2][1]),
        w(0, uv[3][0], uv[3][1]),
    ]
}
