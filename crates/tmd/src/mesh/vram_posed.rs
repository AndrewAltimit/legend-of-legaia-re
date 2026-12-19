//! Per-object (per-bone) posed VRAM-mesh builders.

use crate::{Tmd, legaia_prims};

use super::vram::prim_color;
use super::{compute_smooth_normals, prim_tsb_word, rot_zyx};

/// The most a textured-mesh builder emits for `tmd`: every textured
/// primitive's corners, and its triangles (two a quad). From a walk of the
/// group headers that allocates nothing, for sizing the builder's lists once.
pub(super) fn textured_capacity(tmd: &Tmd, buf: &[u8]) -> (usize, usize) {
    tmd.objects
        .iter()
        .flat_map(|o| {
            legaia_prims::group_headers_lenient_iter(
                buf,
                o.primitives_byte_offset,
                o.primitives_byte_size,
            )
        })
        .filter(|h| {
            crate::descriptor::Descriptor::for_flags(h.flags)
                .is_some_and(|d| d.packet_shape.is_textured())
        })
        .fold((0usize, 0usize), |(c, t), h| {
            let n = h.count as usize;
            let v = h.n_vertices();
            (c + n * v, t + n * if v == 4 { 2 } else { 1 })
        })
}

/// Like [`tmd_to_vram_mesh`] but applies per-object (per-bone) pose offsets
/// before emitting vertices. Each element of `bone_offsets` is a `(pos, rot)`
/// pair sourced from [`legaia_anm::PoseFrame::bone_outputs`] for the
/// corresponding TMD object index. Only the translation (`pos`) is applied;
/// rotation requires full GTE-matrix math and is deferred.
///
/// If `bone_offsets` is shorter than the TMD's object count, the remaining
/// objects are rendered at their default positions (no pose applied).
///
/// [`tmd_to_vram_mesh`]: super::tmd_to_vram_mesh
pub fn tmd_to_vram_mesh_posed(
    tmd: &Tmd,
    buf: &[u8],
    bone_offsets: &[([i16; 3], [i16; 3])],
) -> super::VramMesh {
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    let mut cba_tsb = Vec::new();
    let mut colors = Vec::new();
    let mut indices = Vec::new();

    for (o_idx, o) in tmd.objects.iter().enumerate() {
        let bone_pos: [f32; 3] = bone_offsets
            .get(o_idx)
            .map(|(p, _r)| [p[0] as f32, p[1] as f32, p[2] as f32])
            .unwrap_or([0.0; 3]);

        let object_vert_count = o.header.n_vert;
        let groups = legaia_prims::groups_lenient_iter(
            buf,
            o.primitives_byte_offset,
            o.primitives_byte_size,
        );

        for g in groups {
            for ref prim in g.prims() {
                let raw_idx = prim.vertex_indices();
                if raw_idx.is_empty() || raw_idx.iter().any(|&i| (i as u32) >= object_vert_count) {
                    continue;
                }
                if prim.uvs.is_empty() {
                    continue;
                }
                let ct = [prim.cba, prim_tsb_word(prim, &g.header)];
                let mut push_vert = |vidx: u16, uv_idx: usize| -> u32 {
                    let v = &o.vertices[vidx as usize];
                    let i = positions.len() as u32;
                    positions.push([
                        v.x as f32 + bone_pos[0],
                        v.y as f32 + bone_pos[1],
                        v.z as f32 + bone_pos[2],
                    ]);
                    let (u8v, v8v) = prim.uvs.get(uv_idx).copied().unwrap_or((0, 0));
                    uvs.push([u8v, v8v]);
                    cba_tsb.push(ct);
                    colors.push(prim_color(prim, uv_idx));
                    i
                };
                match raw_idx.len() {
                    3 => {
                        let i0 = push_vert(raw_idx[0], 0);
                        let i1 = push_vert(raw_idx[1], 1);
                        let i2 = push_vert(raw_idx[2], 2);
                        indices.extend_from_slice(&[i0, i1, i2]);
                    }
                    4 => {
                        let i0 = push_vert(raw_idx[0], 0);
                        let i1 = push_vert(raw_idx[1], 1);
                        let i2 = push_vert(raw_idx[2], 2);
                        let i3 = push_vert(raw_idx[3], 3);
                        indices.extend_from_slice(&[i0, i1, i2, i1, i3, i2]);
                    }
                    _ => {}
                }
            }
        }
    }

    let normals = compute_smooth_normals(&positions, &indices);
    super::VramMesh {
        positions,
        uvs,
        cba_tsb,
        indices,
        normals,
        colors,
    }
}

/// Like [`tmd_to_vram_mesh_posed`] but applies the full per-object **rigid
/// transform** (rotate-then-translate, `R·v + T`) instead of translation only.
///
/// Each element of `bone_offsets` is a `(pos, rot)` pair for the corresponding
/// TMD object index; `rot` holds three PSX 12-bit Euler angles (`4096` = a full
/// turn) on the X/Y/Z axes, composed `Rz·Ry·Rx` about the object's local
/// origin, then offset by `pos`. This matches the retail per-object pose
/// assembly (`FUN_8004998C` → `RotMatrixX/Y/Z`) and the site's monster /
/// character animators. Objects past the end of `bone_offsets` render at their
/// TMD-local rest position (identity transform).
///
/// Normals are recomputed from the posed positions (same as
/// [`tmd_to_vram_mesh_posed`]), so the rotation propagates to lighting without a
/// separate normal transform.
pub fn tmd_to_vram_mesh_posed_rot(
    tmd: &Tmd,
    buf: &[u8],
    bone_offsets: &[([i16; 3], [i16; 3])],
) -> super::VramMesh {
    tmd_to_vram_mesh_posed_rot_lit(tmd, buf, bone_offsets).0
}

/// [`tmd_to_vram_mesh_posed_rot`] plus each lit-row vertex's
/// [`super::LitVertex`], its normal turned by the vertex's bone rotation -
/// the posed counterpart of [`super::tmd_to_vram_mesh_filtered_lit_vertices`],
/// index-aligned with the mesh's vertices.
pub fn tmd_to_vram_mesh_posed_rot_lit(
    tmd: &Tmd,
    buf: &[u8],
    bone_offsets: &[([i16; 3], [i16; 3])],
) -> (super::VramMesh, Vec<Option<super::LitVertex>>) {
    tmd_to_vram_mesh_posed_placed(tmd, buf, bone_offsets, None)
}

/// Each textured vertex's [`super::LitVertex`] with its normal as the TMD holds
/// it, index-aligned with every textured builder's vertices; `None` for a model
/// without a light-source row (group flags `0x10..=0x17`), which costs a walk
/// of the group headers alone.
pub fn tmd_lit_vertices(tmd: &Tmd, buf: &[u8]) -> Option<Vec<Option<super::LitVertex>>> {
    has_lit_rows(tmd, buf).then(|| tmd_to_vram_mesh_posed_rot_lit(tmd, buf, &[]).1)
}

/// Whether any group of the model is a light-source row (flags
/// `0x10..=0x17`), read off the group headers.
pub fn has_lit_rows(tmd: &Tmd, buf: &[u8]) -> bool {
    tmd.objects.iter().any(|o| {
        legaia_prims::group_headers_lenient_iter(
            buf,
            o.primitives_byte_offset,
            o.primitives_byte_size,
        )
        .any(|h| (0x10..=0x17).contains(&h.flags))
    })
}

/// [`tmd_to_vram_mesh_posed_rot`] with each vertex's position taken from
/// `place(object, vertex)` instead of the `f32` rigid transform: the hook a
/// host uses to put a posed body's vertices where the GTE's integer pipeline
/// puts them (`legaia_render_kernels::gte::field_actor_bones`). The normals
/// and lit vertices still turn by the bone rotations.
pub fn tmd_to_vram_mesh_posed_with(
    tmd: &Tmd,
    buf: &[u8],
    bone_offsets: &[([i16; 3], [i16; 3])],
    place: &dyn Fn(usize, [i16; 3]) -> [f32; 3],
) -> super::VramMesh {
    tmd_to_vram_mesh_posed_placed(tmd, buf, bone_offsets, Some(place)).0
}

/// [`tmd_to_vram_mesh_posed_rot_lit`] with [`tmd_to_vram_mesh_posed_with`]'s
/// hook, when there is one.
#[allow(clippy::type_complexity)]
pub fn tmd_to_vram_mesh_posed_placed(
    tmd: &Tmd,
    buf: &[u8],
    bone_offsets: &[([i16; 3], [i16; 3])],
    place: Option<&dyn Fn(usize, [i16; 3]) -> [f32; 3]>,
) -> (super::VramMesh, Vec<Option<super::LitVertex>>) {
    let mut mesh = super::VramMesh::default();
    let mut lit = Vec::new();
    tmd_to_vram_mesh_posed_placed_into(
        tmd,
        buf,
        bone_offsets,
        place,
        &mut mesh,
        Some(&mut lit),
        &mut super::NormalBins::default(),
    );
    (mesh, lit)
}

/// [`tmd_to_vram_mesh_posed_placed`] into a caller's buffers: every list of
/// `mesh` is cleared and refilled, so a caller that keeps `mesh` and `bins`
/// between frames allocates nothing once they have grown to its largest body.
/// `lit` is filled the same way when given, and left alone (its vertices not
/// computed) when not. The output is the allocating builder's, bit for bit.
#[allow(clippy::type_complexity)]
pub fn tmd_to_vram_mesh_posed_placed_into(
    tmd: &Tmd,
    buf: &[u8],
    bone_offsets: &[([i16; 3], [i16; 3])],
    place: Option<&dyn Fn(usize, [i16; 3]) -> [f32; 3]>,
    mesh: &mut super::VramMesh,
    mut lit: Option<&mut Vec<Option<super::LitVertex>>>,
    bins: &mut super::NormalBins,
) {
    const A2R: f32 = std::f32::consts::TAU / 4096.0;
    // Sized once for what a body emits, so a body posed every frame does not
    // regrow six lists.
    let (corners, tris) = textured_capacity(tmd, buf);
    let super::VramMesh {
        positions,
        uvs,
        cba_tsb,
        indices,
        normals,
        colors,
    } = mesh;
    positions.clear();
    uvs.clear();
    cba_tsb.clear();
    colors.clear();
    indices.clear();
    positions.reserve(corners);
    uvs.reserve(corners);
    cba_tsb.reserve(corners);
    colors.reserve(corners);
    indices.reserve(tris * 3);
    if let Some(lit) = lit.as_deref_mut() {
        lit.clear();
        lit.reserve(corners);
    }

    for (o_idx, o) in tmd.objects.iter().enumerate() {
        let (bone_pos, trig) = match bone_offsets.get(o_idx) {
            Some((p, r)) => {
                let (sx, cx) = (r[0] as f32 * A2R).sin_cos();
                let (sy, cy) = (r[1] as f32 * A2R).sin_cos();
                let (sz, cz) = (r[2] as f32 * A2R).sin_cos();
                (
                    [p[0] as f32, p[1] as f32, p[2] as f32],
                    [cx, sx, cy, sy, cz, sz],
                )
            }
            None => ([0.0; 3], [1.0, 0.0, 1.0, 0.0, 1.0, 0.0]),
        };
        let [cx, sx, cy, sy, cz, sz] = trig;

        let object_vert_count = o.header.n_vert;
        let groups = legaia_prims::groups_lenient_iter(
            buf,
            o.primitives_byte_offset,
            o.primitives_byte_size,
        );

        for g in groups {
            for ref prim in g.prims() {
                let raw_idx = prim.vertex_indices();
                if raw_idx.is_empty() || raw_idx.iter().any(|&i| (i as u32) >= object_vert_count) {
                    continue;
                }
                if prim.uvs.is_empty() {
                    continue;
                }
                let ct = [prim.cba, prim_tsb_word(prim, &g.header)];
                let lit_normals = lit.as_ref().and_then(|_| {
                    super::vram_filtered::lit_prim_normals(buf, o, g.header.flags, prim)
                });
                let object_rgb = super::vram_filtered::object_rgb(o);
                let mut push_vert = |vidx: u16, uv_idx: usize| -> u32 {
                    if let Some(lit) = lit.as_deref_mut() {
                        lit.push(lit_normals.as_ref().and_then(|ns| {
                            ns.get(uv_idx).map(|n| {
                                let n = n.unwrap_or([0; 3]);
                                let r = rot_zyx(
                                    [n[0] as f32, n[1] as f32, n[2] as f32],
                                    cx,
                                    sx,
                                    cy,
                                    sy,
                                    cz,
                                    sz,
                                );
                                super::LitVertex {
                                    normal: r.map(|c| c.round().clamp(-32768.0, 32767.0) as i16),
                                    object_rgb,
                                }
                            })
                        }));
                    }
                    let v = &o.vertices[vidx as usize];
                    let i = positions.len() as u32;
                    positions.push(match place {
                        Some(f) => f(o_idx, [v.x, v.y, v.z]),
                        None => {
                            let r = rot_zyx(
                                [v.x as f32, v.y as f32, v.z as f32],
                                cx,
                                sx,
                                cy,
                                sy,
                                cz,
                                sz,
                            );
                            [r[0] + bone_pos[0], r[1] + bone_pos[1], r[2] + bone_pos[2]]
                        }
                    });
                    let (u8v, v8v) = prim.uvs.get(uv_idx).copied().unwrap_or((0, 0));
                    uvs.push([u8v, v8v]);
                    cba_tsb.push(ct);
                    colors.push(prim_color(prim, uv_idx));
                    i
                };
                match raw_idx.len() {
                    3 => {
                        let i0 = push_vert(raw_idx[0], 0);
                        let i1 = push_vert(raw_idx[1], 1);
                        let i2 = push_vert(raw_idx[2], 2);
                        indices.extend_from_slice(&[i0, i1, i2]);
                    }
                    4 => {
                        let i0 = push_vert(raw_idx[0], 0);
                        let i1 = push_vert(raw_idx[1], 1);
                        let i2 = push_vert(raw_idx[2], 2);
                        let i3 = push_vert(raw_idx[3], 3);
                        indices.extend_from_slice(&[i0, i1, i2, i1, i3, i2]);
                    }
                    _ => {}
                }
            }
        }
    }

    super::smooth_normals_into(positions, indices, bins, normals);
}

/// A posed body's two mesh halves ([`tmd_to_vram_mesh_posed_with`] and
/// [`super::tmd_to_color_mesh_posed_with`]) kept across frames, re-placed in
/// place: the corner each emitted vertex stands for is recorded once, and
/// [`Self::place`] rewrites only the positions and the normals they feed.
///
/// Everything else the builders emit (UVs, texture words, colours, blend
/// words, indices) reads the TMD alone, so a body the GTE re-places every
/// frame (`legaia_render_kernels::gte::ActorGtePlace`, the placement moving
/// with the camera) need not walk its packets again or allocate. The halves
/// after a [`Self::place`] are the builders' output for the same hook, bit for
/// bit.
#[derive(Debug, Clone)]
pub struct PosedPlacement {
    /// The textured half; its `positions` and `normals` are the last place's.
    pub vram: super::VramMesh,
    /// The untextured half; its `positions` are the last place's.
    pub color: super::ColorMesh,
    vram_corners: Vec<(u32, [i16; 3])>,
    color_corners: Vec<(u32, [i16; 3])>,
    bins: super::NormalBins,
}

impl PosedPlacement {
    /// Record the halves `tmd` emits: one walk of each builder, its hook
    /// noting each vertex's object and raw corner.
    pub fn new(tmd: &Tmd, buf: &[u8], bone_offsets: &[([i16; 3], [i16; 3])]) -> Self {
        let rec = std::cell::RefCell::new(Vec::new());
        let note = |o: usize, v: [i16; 3]| {
            rec.borrow_mut().push((o as u32, v));
            [0.0; 3]
        };
        let vram = tmd_to_vram_mesh_posed_with(tmd, buf, bone_offsets, &note);
        let vram_corners = rec.take();
        let color = super::tmd_to_color_mesh_posed_with(tmd, buf, bone_offsets, &note);
        let color_corners = rec.take();
        Self {
            vram,
            color,
            vram_corners,
            color_corners,
            bins: super::NormalBins::default(),
        }
    }

    /// Put every corner of both halves at `place(object, corner)`, and the
    /// textured half's normals after them.
    pub fn place(&mut self, place: &dyn Fn(usize, [i16; 3]) -> [f32; 3]) {
        for (p, &(o, v)) in self.vram.positions.iter_mut().zip(&self.vram_corners) {
            *p = place(o as usize, v);
        }
        for (p, &(o, v)) in self.color.positions.iter_mut().zip(&self.color_corners) {
            *p = place(o as usize, v);
        }
        super::smooth_normals_into(
            &self.vram.positions,
            &self.vram.indices,
            &mut self.bins,
            &mut self.vram.normals,
        );
    }
}
