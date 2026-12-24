//! TMD → triangulated mesh conversion.
//!
//! Produces engine-agnostic position + index buffers suitable for upload to a
//! GPU. Quads are split into two triangles using the standard PSX SDK winding
//! `(v0, v1, v2)` + `(v1, v3, v2)` - Sony's libgs draws GT4/FT4 as two
//! triangles that share the (v1, v2) diagonal.
//!
//! Out-of-range vertex indices and prims with no decoded indices (i.e. the
//! `legaia_prims::vertex_offset_bytes` lookup returned None) are skipped
//! silently. Validated against the full TMD corpus, where this hasn't been
//! observed in practice.

mod baked;
mod basic;
mod color;
mod coplanar;
mod textured;
mod vram;
mod vram_filtered;
mod vram_posed;

pub use baked::*;
pub use basic::*;
pub use color::*;
pub use coplanar::*;
pub use textured::*;
pub use vram::*;
pub use vram_filtered::*;
pub use vram_posed::*;

use std::collections::HashMap;

/// Bit 15 of the per-vertex TSB attribute carries the prim's
/// semi-transparency enable (the group mode byte's ABE bit; see
/// [`legaia_prims::GroupHeader::abe`]). A TMD TSB word only uses bits
/// 0..=8 (texture-page x/y, ABR blend mode, pixel depth), so bit 15 is
/// free for this engine-side packing. The engine-render VRAM-mesh shader
/// reads the bit per prim; consumers that decode the TSB
/// ([`legaia_prims::Prim::tpage_xy`]-style masked reads) are unaffected.
/// `legaia_engine_render::psx_blend::TSB_SEMI_TRANSPARENT_BIT` mirrors
/// this constant and is kept in lockstep.
pub const TSB_SEMI_TRANSPARENT_BIT: u16 = 0x8000;

/// Bit 11 of the per-vertex TSB attribute marks a **runtime-emitted packet
/// colour**: a primitive whose colour word a draw-time builder wrote (the
/// render dispatcher's draw-kind-4 sprite arm `FUN_8002A5A4` and default arm
/// `FUN_80028158`, which build their packets from the node's `+0xA0` block
/// every frame), not a baked colour word of a resident TMD. A battle body cut by
/// the table renderer (`FUN_8002735C`) carries it too: the dispatcher's leaves did
/// not write its packets, so their off-screen test does not apply to them.
///
/// The prologue grade's packet half rewrites only the resident TMDs' words
/// (`4C E6` -> `FUN_801D8280` walks `DAT_8007C018[0..=DAT_8007BB38]`), so a
/// runtime word keeps its colour while its texels still go through the
/// palette law. `opdeene`'s caption quads carry the word `0x7F7F7F`, which
/// the shaders' exact-neutral test cannot tell from an authored word: the
/// white "It was the Seru." drew amber. Bits 9..=11 are outside every TSB
/// field the shaders decode (page x/y, ABR, depth) and the engine's other
/// tags (`0x1000` window, `0x2000` emissive, `0x8000` semi).
pub const TSB_RUNTIME_PACKET_BIT: u16 = 0x0800;

/// Bit 14 of the per-vertex TSB attribute marks a **Gouraud packet whose
/// corners may agree**: a draw-time `GT3` / `GT4` built with one colour on
/// every corner. The shaders tell a flat-shaded textured draw from a Gouraud
/// one by the packet colour's screen derivative, which is zero on both when
/// the corners agree, and the PCSX-Redux instrument dithers the Gouraud one
/// whatever its corners (`getTextureTransColShadeXDither`). PROT 0920's storm
/// clouds are such packets: the render dispatcher's sprite arm builds each
/// as a `GT4` with one colour (`FUN_8002A5A4`), handler bank 3 splits it into
/// sixteen `GT3`s, and eight of them stack additively, each floored to five
/// bits where retail's dither keeps its low bits. Outside every TSB field the
/// shaders decode and the other tags above.
pub const TSB_GOURAUD_BIT: u16 = 0x4000;

/// Bit 12 of a colour mesh's per-vertex blend word marks a **Gouraud packet**
/// (`POLY_G3` / `POLY_G4`), whatever its corner colours hold. The GPU dithers
/// a Gouraud fill and writes a flat one (`POLY_F3` / `POLY_F4`) truncated, and
/// a Gouraud packet of one colour looks flat to the shaders' derivative test.
/// A hybrid mesh carries the word in its TSB lane, where bit 12 of a *textured*
/// prim is the lit-window tag: read it with the prim's textured flag.
pub const BLEND_GOURAUD_BIT: u16 = 0x1000;

/// The blend word of an untextured TMD group's prims: the group's ABE in bit
/// 15 ([`pack_tsb_semi`]) and [`BLEND_GOURAUD_BIT`].
pub(crate) fn fill_blend_word(abe: bool, desc: Option<crate::descriptor::Descriptor>) -> u16 {
    let gouraud = desc.is_some_and(|d| d.packet_shape.is_gouraud());
    pack_tsb_semi(0, abe) | if gouraud { BLEND_GOURAUD_BIT } else { 0 }
}

/// Pack the prim semi-transparency enable into bit 15 of a TSB word (see
/// [`TSB_SEMI_TRANSPARENT_BIT`]). Clears the bit first so on-disc garbage
/// in the unused high bits can't leak through as a phantom enable.
pub fn pack_tsb_semi(tsb: u16, abe: bool) -> u16 {
    (tsb & !TSB_SEMI_TRANSPARENT_BIT) | if abe { TSB_SEMI_TRANSPARENT_BIT } else { 0 }
}

/// Bit 10 of the per-vertex TSB attribute marks a **flat-shaded textured quad**
/// (`POLY_FT4`): one colour word over four corners. The console draws it as two
/// triangles like every other quad, and the shaders' texture path takes no
/// notice. PCSX-Redux's software GPU does not: it walks that one primitive kind
/// along its outline (`Renderer::set_psx_texel_rule`), a Gouraud quad of four
/// equal colours included among the kinds it splits, so the colours cannot say
/// which kind a quad is. Beside [`TSB_GOURAUD_BIT`] it outranks it: the pair is
/// a Gouraud group's primitive on the handler bank that writes flat packets,
/// whose leaf keeps a quad on a half of no area where a flat group's does not.
/// Outside every field and tag [`TSB_RUNTIME_PACKET_BIT`]
/// lists.
pub const TSB_FLAT_QUAD_BIT: u16 = 0x0400;

/// Bit 9 of the per-vertex TSB attribute marks a **light-source row's** packet
/// colour (group flags `0x10..=0x17`), shaded by the host through the GTE light
/// for this draw. Its leaf takes no depth cue at the dispatcher's raised weight
/// of `1`. The host that shades the row sets it; no builder here does. Outside
/// every field and tag [`TSB_RUNTIME_PACKET_BIT`] lists.
pub const TSB_LIT_ROW_BIT: u16 = 0x0200;

/// The per-vertex TSB word of a TMD primitive: its page word, the group's ABE
/// ([`pack_tsb_semi`]), [`TSB_FLAT_QUAD_BIT`] and [`TSB_GOURAUD_BIT`].
///
/// A group whose packet shape is Gouraud goes out as `POLY_GT3` / `POLY_GT4`
/// whatever its corner colours hold, and most textured groups hold one grey
/// on every corner: a retail ordering table of PROT 0934's creature in
/// battle links nothing but `0x34` packets on its eight CLUTs. The tag keeps
/// such a group Gouraud for the instrument that dithers by packet kind.
pub(crate) fn prim_tsb_word(
    prim: &crate::legaia_prims::Prim,
    group: &crate::legaia_prims::GroupHeader,
) -> u16 {
    let shape = crate::descriptor::Descriptor::for_flags(group.flags).map(|d| d.packet_shape);
    shape_tsb_word(prim.tsb, group.abe(), shape)
}

/// [`prim_tsb_word`] off the raw page word, the group's ABE and its packet
/// shape (`None` for a group outside the descriptor table).
pub(crate) fn shape_tsb_word(
    tsb: u16,
    abe: bool,
    shape: Option<crate::descriptor::PacketShape>,
) -> u16 {
    let flat_quad = shape.is_some_and(|s| s.is_quad() && !s.is_gouraud());
    let gouraud = shape.is_some_and(|s| s.is_gouraud());
    (pack_tsb_semi(tsb, abe) & !(TSB_FLAT_QUAD_BIT | TSB_GOURAUD_BIT))
        | if flat_quad { TSB_FLAT_QUAD_BIT } else { 0 }
        | if gouraud { TSB_GOURAUD_BIT } else { 0 }
}

/// Rotate a vector by the PSX `Rz · Ry · Rx` Euler composition, given the
/// per-axis cos/sin. Mirrors the byte-for-byte order the retail engine applies
/// (`RotMatrixX` then `Y` then `Z`, i.e. the matrix product `Rz·Ry·Rx`) and the
/// visually-validated site animator (`monsters.html` `_assemble`). Shared by
/// vertex and normal transforms.
#[inline]
pub fn rot_zyx(v: [f32; 3], cx: f32, sx: f32, cy: f32, sy: f32, cz: f32, sz: f32) -> [f32; 3] {
    let (mut x, mut y, mut z) = (v[0], v[1], v[2]);
    // Rx
    let ny = y * cx - z * sx;
    let nz = y * sx + z * cx;
    y = ny;
    z = nz;
    // Ry
    let nx = x * cy + z * sy;
    let nz = -x * sy + z * cy;
    x = nx;
    z = nz;
    // Rz
    let nx = x * cz - y * sz;
    let ny = x * sz + y * cz;
    [nx, ny, z]
}

/// Build per-vertex normals from triangle geometry. Triangles whose three
/// vertices share an integer-quantized position with another triangle's
/// vertices contribute to a per-position normal bin; the per-vertex normal
/// is the normalised average of all face normals sharing that position.
///
/// Quantization uses the source TMD coordinate space (i32 of the f32
/// position) so two prims that reference the same vertex of the underlying
/// SVECTOR table land in the same bin. Returns the zero vector for
/// positions in singleton-face bins (which the renderer treats as "fall
/// back to screen-space derivatives").
/// Re-cut every quad of a mesh the builders emitted (`[i0, i1, i2, i1, i3,
/// i2]` over four corners the quad pushed in a row) as the table renderer
/// `FUN_8002735C` links it: two triangles fanned from the first corner,
/// `(v0, v1, v3)` + `(v0, v3, v2)`, each its own primitive. The renderer's
/// quad arm hands every primitive to the ring clip `FUN_80027F00` as the loop
/// `(v0, v1, v3, v2)` (`a0 = 4` at `0x80027864`) and the packet call
/// `FUN_80027C6C` fans the clipped loop from its first corner, one `GT3` a
/// triangle under its own `AVSZ3`. The dispatcher's leaves link a `GT4`, which
/// the GPU cuts along `v1 - v2` as the builders do.
///
/// The second triangle takes its own copies of `v0` and `v3` (`dup` appends a
/// copy of a vertex to every per-vertex stream and returns its index), so no
/// corner is shared and each triangle stands as its own three-corner
/// primitive to the per-primitive plan (`prim_corner_plan`), its link and its
/// interpolation. Returns how many quads it re-cut; triangles and any other
/// index shape are left as they are.
///
/// REF: FUN_8002735C, FUN_80027C6C
pub fn fan_quads_from_first_corner(indices: &mut [u32], mut dup: impl FnMut(u32) -> u32) -> usize {
    let mut k = 0;
    let mut n = 0;
    while k + 3 <= indices.len() {
        if k + 6 <= indices.len() {
            let a = indices[k];
            let q = [a, a + 1, a + 2, a + 1, a + 3, a + 2];
            if indices[k..k + 6] == q {
                let (b0, b3) = (dup(a), dup(a + 3));
                indices[k..k + 6].copy_from_slice(&[a, a + 1, a + 3, b0, b3, a + 2]);
                n += 1;
                k += 6;
                continue;
            }
        }
        k += 3;
    }
    n
}

impl VramMesh {
    /// [`fan_quads_from_first_corner`] over this mesh, every per-vertex
    /// stream copied for the second triangle's corners.
    pub fn fan_quads_from_first_corner(&mut self) -> usize {
        self.fan_quads_from_first_corner_sources().len() / 2
    }

    /// [`Self::fan_quads_from_first_corner`], returning the vertex each
    /// appended corner copies, in append order: a caller's own per-vertex
    /// stream follows the mesh by pushing each source's entry.
    pub fn fan_quads_from_first_corner_sources(&mut self) -> Vec<u32> {
        let mut indices = std::mem::take(&mut self.indices);
        let mut sources = Vec::new();
        fan_quads_from_first_corner(&mut indices, |v| {
            sources.push(v);
            let v = v as usize;
            let i = self.positions.len() as u32;
            self.positions.push(self.positions[v]);
            self.uvs.push(self.uvs[v]);
            self.cba_tsb.push(self.cba_tsb[v]);
            if let Some(&nrm) = self.normals.get(v) {
                self.normals.push(nrm);
            }
            if let Some(&c) = self.colors.get(v) {
                self.colors.push(c);
            }
            i
        });
        self.indices = indices;
        sources
    }
}

impl ColorMesh {
    /// [`fan_quads_from_first_corner`] over this mesh, every per-vertex
    /// stream copied for the second triangle's corners.
    pub fn fan_quads_from_first_corner(&mut self) -> usize {
        self.fan_quads_from_first_corner_sources().len() / 2
    }

    /// [`Self::fan_quads_from_first_corner`], returning the vertex each
    /// appended corner copies, in append order.
    pub fn fan_quads_from_first_corner_sources(&mut self) -> Vec<u32> {
        let mut indices = std::mem::take(&mut self.indices);
        let mut sources = Vec::new();
        fan_quads_from_first_corner(&mut indices, |v| {
            sources.push(v);
            let v = v as usize;
            let i = self.positions.len() as u32;
            self.positions.push(self.positions[v]);
            self.colors.push(self.colors[v]);
            if let Some(&b) = self.blend.get(v) {
                self.blend.push(b);
            }
            i
        });
        self.indices = indices;
        sources
    }
}

pub(crate) fn compute_smooth_normals(positions: &[[f32; 3]], indices: &[u32]) -> Vec<[f32; 3]> {
    let mut out = Vec::new();
    smooth_normals_into(positions, indices, &mut NormalBins::default(), &mut out);
    out
}

/// The position bins [`smooth_normals_into`] reuses between calls.
///
/// Summed in `f64`: the two faces of a sheet drawn from both sides cancel, and
/// a posed sheet's corners are not whole numbers, so in `f32` the two sums
/// leave a rounding residue that normalises to a direction of its own (a
/// windmill's sails lit as if they faced elsewhere). In `f64` the residue is
/// far below the zero test, and the sheet lights by its facet. The browser's
/// twin (`computeSmoothNormals`) sums the same way.
#[derive(Debug, Clone, Default)]
pub struct NormalBins(FastMap<(i32, i32, i32), [f64; 3]>);

/// [`compute_smooth_normals`] into a caller's buffers: `out` is cleared and
/// refilled, and a caller that keeps `out` and `bins` between frames
/// allocates nothing once they have grown to its largest mesh. Each bin
/// sums its face normals in the same triangle order, so the normals are the
/// same bits either way.
pub(crate) fn smooth_normals_into(
    positions: &[[f32; 3]],
    indices: &[u32],
    bins: &mut NormalBins,
    out: &mut Vec<[f32; 3]>,
) {
    type Key = (i32, i32, i32);
    let key_of = |p: &[f32; 3]| -> Key { (p[0] as i32, p[1] as i32, p[2] as i32) };
    // The bins are only ever looked up, never walked, so the hasher cannot
    // change the result: a multiply-rotate hash in place of SipHash.
    let bins = &mut bins.0;
    bins.clear();
    bins.reserve(positions.len());
    for tri in indices.as_chunks::<3>().0 {
        let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if a >= positions.len() || b >= positions.len() || c >= positions.len() {
            continue;
        }
        let pa = positions[a].map(f64::from);
        let pb = positions[b].map(f64::from);
        let pc = positions[c].map(f64::from);
        let ab = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
        let ac = [pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]];
        let n = [
            ab[1] * ac[2] - ab[2] * ac[1],
            ab[2] * ac[0] - ab[0] * ac[2],
            ab[0] * ac[1] - ab[1] * ac[0],
        ];
        // Triangles weight their face normal by area (length of unnormalised
        // cross product) - this is the standard angle-independent average
        // recommended by Max '99 ("Weights for Computing Vertex Normals from
        // Facet Normals"). Larger faces contribute more.
        for &idx in &[a, b, c] {
            let bin = bins.entry(key_of(&positions[idx])).or_insert([0.0; 3]);
            bin[0] += n[0];
            bin[1] += n[1];
            bin[2] += n[2];
        }
    }
    out.clear();
    out.extend(positions.iter().map(|p| {
        let v = bins.get(&key_of(p)).copied().unwrap_or([0.0; 3]);
        let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        if len > 1e-6 {
            [
                (v[0] / len) as f32,
                (v[1] / len) as f32,
                (v[2] / len) as f32,
            ]
        } else {
            [0.0, 0.0, 0.0]
        }
    }));
}

/// A fast non-cryptographic hasher for integer keys (the FxHash mix): the
/// smooth-normal bins key on quantised positions a mesh build hashes once
/// per corner, where SipHash was a measurable share of a scene build.
#[derive(Default)]
pub(crate) struct BinHasher(u64);

/// A map hashed with [`BinHasher`], for the mesh passes' keyed lookups whose
/// result never depends on the map's iteration order.
pub(crate) type FastMap<K, V> = HashMap<K, V, std::hash::BuildHasherDefault<BinHasher>>;

impl std::hash::Hasher for BinHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u64(u64::from(b));
        }
    }
    fn write_u32(&mut self, v: u32) {
        self.write_u64(u64::from(v));
    }
    fn write_i32(&mut self, v: i32) {
        self.write_u64(u64::from(v as u32));
    }
    fn write_usize(&mut self, v: usize) {
        self.write_u64(v as u64);
    }
    fn write_i64(&mut self, v: i64) {
        self.write_u64(v as u64);
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}

#[cfg(test)]
mod tests;
