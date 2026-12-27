//! Untextured flat / gouraud colour meshes (vertex-colour render path).

use crate::{Tmd, legaia_prims};

use super::{fill_blend_word, rot_zyx};

/// A flat / gouraud, **untextured** mesh: per-vertex position + RGB colour,
/// no UVs or VRAM lookup. Built from a TMD's `F*`/`G*` primitives for the
/// engine's vertex-colour render path (the props whose prims carry colours
/// instead of texture coordinates, which the textured VRAM-mesh builder drops).
#[derive(Debug, Clone, Default)]
pub struct ColorMesh {
    /// Per-vertex object-local position (one entry per emitted corner).
    pub positions: Vec<[f32; 3]>,
    /// Per-vertex RGB colour (0..=255), index-aligned with `positions`.
    pub colors: Vec<[u8; 3]>,
    /// Triangle indices into `positions` (quads emitted as two triangles).
    pub indices: Vec<u32>,
    /// Per-vertex PSX blend word, index-aligned with `positions`: the group
    /// mode byte's ABE bit packed into bit 15 (the same
    /// [`TSB_SEMI_TRANSPARENT_BIT`] convention the textured path rides on
    /// TSB), ABR blend mode in bits 5..=6. Legaia's untextured prims carry
    /// no texpage/ABR field: the GPU blends one in the ABR its texpage
    /// register holds, which the last `E1` or textured polygon set. That is
    /// mode 0 (B/2+F/2) for every untextured semi prim the hosts draw
    /// (`docs/subsystems/renderer-port/psx-rendering.md`, "The GPU carries its draw
    /// mode"), so ABR is 0 here; only the ABE enable varies. All corners of
    /// a prim share one word.
    ///
    /// [`TSB_SEMI_TRANSPARENT_BIT`]: super::TSB_SEMI_TRANSPARENT_BIT
    pub blend: Vec<u16>,
}

impl ColorMesh {
    /// `true` when there is nothing to draw.
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Append a second instance of `src`, scaled per axis. Colours and blend
    /// words are copied verbatim - only positions and winding change.
    ///
    /// The colour twin of [`VramMesh::append_scaled`], and it exists for the
    /// same caller: the battle backdrop shell is an authored half drawn
    /// twice, and its untextured sky / flat-colour panels have to take the
    /// same second-copy transform as its textured rock or the shell closes
    /// on one half and not the other.
    ///
    /// A negative-determinant scale reverses triangle winding, so the
    /// appended indices are emitted in reverse corner order - the mesh-side
    /// equivalent of retail's `0x40000000 -> 0x48000000` draw-mode swap.
    ///
    /// [`VramMesh::append_scaled`]: super::VramMesh::append_scaled
    pub fn append_scaled(&mut self, src: &ColorMesh, scale: [f32; 3]) {
        let base = self.positions.len() as u32;
        let flip = scale[0] * scale[1] * scale[2] < 0.0;
        self.positions.extend(
            src.positions
                .iter()
                .map(|p| [p[0] * scale[0], p[1] * scale[1], p[2] * scale[2]]),
        );
        self.colors.extend_from_slice(&src.colors);
        self.blend.extend_from_slice(&src.blend);
        for t in src.indices.as_chunks::<3>().0 {
            if flip {
                self.indices
                    .extend_from_slice(&[base + t[0], base + t[2], base + t[1]]);
            } else {
                self.indices
                    .extend_from_slice(&[base + t[0], base + t[1], base + t[2]]);
            }
        }
    }
}

/// Build a [`ColorMesh`] from a TMD's **untextured** primitives only (the
/// `F*`/`G*` flat / gouraud prims that carry a per-vertex colour block instead
/// of UVs - see [`legaia_prims::Prim::colors`]). Textured prims are skipped:
/// they belong to the VRAM-mesh path, so a caller can render the textured part
/// via [`tmd_to_vram_mesh_filtered`] and the untextured part via this without
/// double-drawing. Mirrors the walk / winding of [`tmd_to_vram_mesh_field_hybrid`]
/// (quad → `[0,1,2, 1,3,2]`), but emits a standalone colour mesh.
///
/// [`tmd_to_vram_mesh_filtered`]: super::tmd_to_vram_mesh_filtered
/// [`tmd_to_vram_mesh_field_hybrid`]: super::tmd_to_vram_mesh_field_hybrid
pub fn tmd_to_color_mesh(tmd: &Tmd, buf: &[u8]) -> ColorMesh {
    tmd_to_color_mesh_with_object_ids(tmd, buf).0
}

/// [`tmd_to_color_mesh`] plus a per-vertex **object id** (the TMD object each
/// emitted vertex came from), parallel to `mesh.positions` - the colour twin
/// of [`super::tmd_to_vram_mesh_with_object_ids`]. `tmd_to_color_mesh` is
/// this function's mesh half, so the two never drift.
pub fn tmd_to_color_mesh_with_object_ids(tmd: &Tmd, buf: &[u8]) -> (ColorMesh, Vec<u32>) {
    use crate::descriptor::Descriptor;

    let mut out = ColorMesh::default();
    let mut object_ids = Vec::new();
    for (o_idx, o) in tmd.objects.iter().enumerate() {
        let object_vert_count = o.header.n_vert;
        let groups = legaia_prims::groups_lenient_iter(
            buf,
            o.primitives_byte_offset,
            o.primitives_byte_size,
        );
        for g in groups {
            let desc = Descriptor::for_flags(g.header.flags);
            // Only untextured prims have a colour block; textured ones go
            // through the VRAM-mesh path.
            if desc.is_none_or(|d| d.packet_shape.is_textured()) {
                continue;
            }
            let blend_word = fill_blend_word(g.header.abe(), desc);
            for ref prim in g.prims() {
                let raw_idx = prim.vertex_indices();
                if raw_idx.is_empty() || raw_idx.iter().any(|&i| (i as u32) >= object_vert_count) {
                    continue;
                }
                let mut push_vert = |corner: usize, vidx: u16| -> u32 {
                    let v = &o.vertices[vidx as usize];
                    let i = out.positions.len() as u32;
                    out.positions.push([v.x as f32, v.y as f32, v.z as f32]);
                    out.colors
                        .push(prim.colors.get(corner).copied().unwrap_or([128, 128, 128]));
                    out.blend.push(blend_word);
                    object_ids.push(o_idx as u32);
                    i
                };
                match raw_idx.len() {
                    3 => {
                        let i0 = push_vert(0, raw_idx[0]);
                        let i1 = push_vert(1, raw_idx[1]);
                        let i2 = push_vert(2, raw_idx[2]);
                        out.indices.extend_from_slice(&[i0, i1, i2]);
                    }
                    4 => {
                        let i0 = push_vert(0, raw_idx[0]);
                        let i1 = push_vert(1, raw_idx[1]);
                        let i2 = push_vert(2, raw_idx[2]);
                        let i3 = push_vert(3, raw_idx[3]);
                        out.indices.extend_from_slice(&[i0, i1, i2, i1, i3, i2]);
                    }
                    _ => {}
                }
            }
        }
    }
    (out, object_ids)
}

/// Like [`tmd_to_color_mesh`] but applies the per-object **rigid transform**
/// (`R·v + T`, same convention as [`tmd_to_vram_mesh_posed_rot`]) before
/// emitting each vertex. The character field meshes are hybrids - textured
/// prims (head / shirt / hands) plus untextured F*/G* colour prims (pants /
/// sleeves) - so a posed character draw needs both halves: this one on the
/// colour pipeline, the textured half via [`tmd_to_vram_mesh_posed_rot`].
/// Objects past the end of `bone_offsets` render at their TMD-local rest
/// position (identity transform).
///
/// [`tmd_to_vram_mesh_posed_rot`]: super::tmd_to_vram_mesh_posed_rot
pub fn tmd_to_color_mesh_posed_rot(
    tmd: &Tmd,
    buf: &[u8],
    bone_offsets: &[([i16; 3], [i16; 3])],
) -> ColorMesh {
    tmd_to_color_mesh_posed_placed(tmd, buf, bone_offsets, None)
}

/// [`tmd_to_color_mesh_posed_rot`] with each vertex's position taken from
/// `place(object, vertex)`, the colour half of
/// [`super::tmd_to_vram_mesh_posed_with`].
pub fn tmd_to_color_mesh_posed_with(
    tmd: &Tmd,
    buf: &[u8],
    bone_offsets: &[([i16; 3], [i16; 3])],
    place: &dyn Fn(usize, [i16; 3]) -> [f32; 3],
) -> ColorMesh {
    tmd_to_color_mesh_posed_placed(tmd, buf, bone_offsets, Some(place))
}

fn tmd_to_color_mesh_posed_placed(
    tmd: &Tmd,
    buf: &[u8],
    bone_offsets: &[([i16; 3], [i16; 3])],
    place: Option<&dyn Fn(usize, [i16; 3]) -> [f32; 3]>,
) -> ColorMesh {
    use crate::descriptor::Descriptor;
    const A2R: f32 = std::f32::consts::TAU / 4096.0;

    // Sized once for what a body emits (an untextured primitive's corners,
    // three indices a triangle) from a walk of the group headers, as the
    // textured half is, so a body posed every frame does not regrow its lists.
    let (corners, tris) = tmd
        .objects
        .iter()
        .flat_map(|o| {
            legaia_prims::group_headers_lenient_iter(
                buf,
                o.primitives_byte_offset,
                o.primitives_byte_size,
            )
        })
        .filter(|h| Descriptor::for_flags(h.flags).is_some_and(|d| !d.packet_shape.is_textured()))
        .fold((0usize, 0usize), |(c, t), h| {
            let n = h.count as usize;
            let v = h.n_vertices();
            (c + n * v, t + n * if v == 4 { 2 } else { 1 })
        });
    let mut out = ColorMesh::default();
    out.positions.reserve(corners);
    out.colors.reserve(corners);
    out.blend.reserve(corners);
    out.indices.reserve(tris * 3);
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
            let desc = Descriptor::for_flags(g.header.flags);
            if desc.is_none_or(|d| d.packet_shape.is_textured()) {
                continue;
            }
            let blend_word = fill_blend_word(g.header.abe(), desc);
            for ref prim in g.prims() {
                let raw_idx = prim.vertex_indices();
                if raw_idx.is_empty() || raw_idx.iter().any(|&i| (i as u32) >= object_vert_count) {
                    continue;
                }
                let mut push_vert = |corner: usize, vidx: u16| -> u32 {
                    let v = &o.vertices[vidx as usize];
                    let i = out.positions.len() as u32;
                    out.positions.push(match place {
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
                    out.colors
                        .push(prim.colors.get(corner).copied().unwrap_or([128, 128, 128]));
                    out.blend.push(blend_word);
                    i
                };
                match raw_idx.len() {
                    3 => {
                        let i0 = push_vert(0, raw_idx[0]);
                        let i1 = push_vert(1, raw_idx[1]);
                        let i2 = push_vert(2, raw_idx[2]);
                        out.indices.extend_from_slice(&[i0, i1, i2]);
                    }
                    4 => {
                        let i0 = push_vert(0, raw_idx[0]);
                        let i1 = push_vert(1, raw_idx[1]);
                        let i2 = push_vert(2, raw_idx[2]);
                        let i3 = push_vert(3, raw_idx[3]);
                        out.indices.extend_from_slice(&[i0, i1, i2, i1, i3, i2]);
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

/// Whether any object of `tmd` holds an untextured (`F*` / `G*`) group: the
/// prims [`tmd_to_color_mesh`] emits. Walks the group headers only, so a
/// caller can skip the colour build for a mesh with no untextured half.
pub fn has_untextured_prims(tmd: &Tmd, buf: &[u8]) -> bool {
    use crate::descriptor::Descriptor;
    tmd.objects.iter().any(|o| {
        legaia_prims::group_headers_lenient_iter(
            buf,
            o.primitives_byte_offset,
            o.primitives_byte_size,
        )
        .any(|h| Descriptor::for_flags(h.flags).is_some_and(|d| !d.packet_shape.is_textured()))
    })
}

/// Each primitive's place in one walk of `tmd`'s model, for the two halves
/// the port draws it as: `(textured, untextured, total)`, where
/// `textured[i]` is the walk place of the `i`-th primitive
/// [`super::tmd_to_vram_mesh`] (or any posed twin) emits and `untextured[i]`
/// that of the `i`-th one [`tmd_to_color_mesh`] emits. Retail's prim
/// dispatcher walks a body object by object, group by group, primitive by
/// primitive, and links each packet as it goes, textured and untextured
/// interleaved (`conc3_ceremony_gala_box`'s table); the play page's hybrid
/// mesh (`tmd_to_vram_mesh_field_hybrid`) keeps that order whole. A primitive
/// neither half emits takes no place.
pub fn hybrid_link_walk(tmd: &Tmd, buf: &[u8]) -> (Vec<u32>, Vec<u32>, u32) {
    hybrid_link_walk_in(tmd, buf, None)
}

/// [`hybrid_link_walk`] of a body whose objects link in the order of
/// `channels` (each object's channel, the battle body draw's walk) where that
/// is not the order the TMD stores them in. The textured half is the mesh put
/// in that order, the untextured one as its builder emits it.
pub fn hybrid_link_walk_in(
    tmd: &Tmd,
    buf: &[u8],
    channels: Option<&[u32]>,
) -> (Vec<u32>, Vec<u32>, u32) {
    link_walk(tmd, buf, channels, |_, _, _| true)
}

/// [`hybrid_link_walk`] of a mesh whose textured half
/// [`super::tmd_to_vram_mesh_filtered_lit_vertices`] built with `keep_prim`:
/// a primitive the filter drops takes no place, so the walk's `i`-th
/// textured place is the built mesh's `i`-th primitive.
pub fn hybrid_link_walk_filtered(
    tmd: &Tmd,
    buf: &[u8],
    keep_prim: impl FnMut(u16, u16, &[(u8, u8)]) -> bool,
) -> (Vec<u32>, Vec<u32>, u32) {
    link_walk(tmd, buf, None, keep_prim)
}

fn link_walk(
    tmd: &Tmd,
    buf: &[u8],
    channels: Option<&[u32]>,
    mut keep_prim: impl FnMut(u16, u16, &[(u8, u8)]) -> bool,
) -> (Vec<u32>, Vec<u32>, u32) {
    use crate::descriptor::Descriptor;
    let mut order: Vec<usize> = (0..tmd.objects.len()).collect();
    if let Some(ch) = channels {
        order.sort_by_key(|&o| ch.get(o).copied().unwrap_or(u32::MAX));
    }
    let mut textured = Vec::new();
    let mut untextured: Vec<(usize, u32)> = Vec::new();
    let mut place = 0u32;
    for o_idx in order {
        let o = &tmd.objects[o_idx];
        let object_vert_count = o.header.n_vert;
        for g in
            legaia_prims::groups_lenient_iter(buf, o.primitives_byte_offset, o.primitives_byte_size)
        {
            let colour_group = Descriptor::for_flags(g.header.flags)
                .is_some_and(|d| !d.packet_shape.is_textured());
            for ref prim in g.prims() {
                let raw_idx = prim.vertex_indices();
                if !matches!(raw_idx.len(), 3 | 4)
                    || raw_idx.iter().any(|&i| (i as u32) >= object_vert_count)
                {
                    continue;
                }
                // The textured half's rule (`vram_mesh_walk`), then the
                // colour half's (`tmd_to_color_mesh_with_object_ids`); a
                // primitive both emit is one packet, one place.
                let t = !prim.uvs.is_empty() && keep_prim(prim.cba, prim.tsb, &prim.uvs);
                let c = colour_group;
                if t {
                    textured.push(place);
                }
                if c {
                    untextured.push((o_idx, place));
                }
                place += u32::from(t || c);
            }
        }
    }
    untextured.sort_by_key(|&(o, _)| o);
    let untextured = untextured.into_iter().map(|(_, p)| p).collect();
    (textured, untextured, place)
}

/// The ABR the GPU's texpage register holds after `tmd`'s textured prims:
/// the blend mode an untextured prim drawn among them takes. An untextured
/// packet has no page of its own, and every textured polygon's page halfword
/// rewrites the register's ABR (`docs/subsystems/renderer-port/psx-rendering.md`, "The GPU
/// carries its draw mode"). The first textured prim's page names it; every
/// battle body on the disc carries one ABR across its textured prims. `0`
/// for a mesh with none.
pub fn textured_abr(tmd: &Tmd, buf: &[u8]) -> u8 {
    use crate::descriptor::Descriptor;
    for o in &tmd.objects {
        for g in
            legaia_prims::groups_lenient_iter(buf, o.primitives_byte_offset, o.primitives_byte_size)
        {
            let textured =
                Descriptor::for_flags(g.header.flags).is_some_and(|d| d.packet_shape.is_textured());
            if let Some(p) = g.prims().next().filter(|_| textured) {
                return ((p.tsb >> 5) & 3) as u8;
            }
        }
    }
    0
}

/// Carry `abr` into every blend word of an untextured colour mesh's prims
/// (bits 5..=6), the mode the GPU's texpage register hands them
/// ([`textured_abr`]). Inert while a word's ABE bit is down; a draw whose
/// colour word raises ABE ORs its own ABR over it, as the prim dispatcher
/// ORs the word's mode into the textured packets that set the register.
pub fn carry_untextured_abr(blend: &mut [u16], abr: u8) {
    for b in blend {
        *b = (*b & !0x60) | (u16::from(abr & 3) << 5);
    }
}

/// Give each primitive of an untextured colour mesh its own ABR:
/// `abr(object, n)` names the mode of the object's `n`th untextured
/// primitive, `None` leaves the word it has. `mesh` is `tmd`'s own build in
/// file order, unclipped ([`tmd_to_color_mesh_with_object_ids`] and its posed
/// twins); one with another corner count is left alone.
pub fn carry_untextured_prim_abrs(
    mesh: &mut ColorMesh,
    tmd: &Tmd,
    buf: &[u8],
    mut abr: impl FnMut(usize, usize) -> Option<u8>,
) {
    use crate::descriptor::Descriptor;
    let mut words = Vec::with_capacity(mesh.blend.len());
    for (oi, o) in tmd.objects.iter().enumerate() {
        let mut n = 0;
        for g in
            legaia_prims::groups_lenient_iter(buf, o.primitives_byte_offset, o.primitives_byte_size)
        {
            if Descriptor::for_flags(g.header.flags).is_none_or(|d| d.packet_shape.is_textured()) {
                continue;
            }
            for p in g.prims() {
                let idx = p.vertex_indices();
                if idx.is_empty() || idx.iter().any(|&i| u32::from(i) >= o.header.n_vert) {
                    continue;
                }
                if matches!(idx.len(), 3 | 4) {
                    let mode = abr(oi, n);
                    words.extend(idx.iter().map(|_| mode));
                }
                n += 1;
            }
        }
    }
    if words.len() == mesh.blend.len() {
        for (b, m) in mesh.blend.iter_mut().zip(words) {
            if let Some(m) = m {
                *b = (*b & !0x60) | (u16::from(m & 3) << 5);
            }
        }
    }
}
