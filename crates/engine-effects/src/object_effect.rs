//! The **object-effect parameter table** at `0x80083FF8` and the per-actor
//! clip it stages for a raised `actor[+0x42]`.
//!
//! An actor whose `+0x42` is non-zero draws through the far arm of
//! `FUN_8001ADA4` / `FUN_8001B964`: `FUN_8001C204` composes a working
//! transform from row `+0x42 - 1` of this table, and `FUN_8002735C` clips
//! each primitive against the row's two bound words before it projects it
//! (`FUN_80027F00`, interpolating through `FUN_80029724`). Field-VM `4C C2`
//! raises the halfword on placed actors in nine scenes, and each of those
//! scenes' prescript writes row 0 through move-VM ext `0x17..0x1A` first.
//!
//! What the disassembly pins:
//!
//! * **The row.** Stride `0x14`: three rotation angles at `+0` / `+2` /
//!   `+4` and the two bounds at `+0x10` (`lo`) / `+0x12` (`hi`). The boot
//!   init `FUN_8001D424` seeds row 0 as angles `0`, bounds `(-100, -20)`
//!   (`0x8001D618..0x8001D648`) and row 1 at `+0x14` / `+0x26`; the battle
//!   scene setup `FUN_80055B6C` re-seeds row 0 as angles `0`, `lo = -0x7FFF`,
//!   `hi = 0` (`0x80055DDC..0x80055DF8`).
//! * **The space.** `FUN_8001ADA4` stores the identity (`FUN_8003D178`, rot
//!   and zero translation) at `0x1F8002F4` (`0x8001B230..0x8001B238`) and
//!   scales it by the render scale `+0x72` with the actor matrix.
//!   `FUN_8001C204` loads it, post-multiplies `RotMatrixZ(row+4)`,
//!   `RotMatrixY(row+2)`, `RotMatrixX(row+0)` (`FUN_8004638C` / `629C` /
//!   `61A4`), runs the actor position `+0x14` through it as the translation,
//!   then post-multiplies the actor Euler. So a vertex's effect-space point
//!   is `s * Rrow * (Ractor * v + pos)` - **world** space turned by the row,
//!   not view space.
//! * **The clip.** `FUN_80027F00` drops a vertex whose effect-space `Y`
//!   (record `+4`, the `MVMVA` through `0x1F800314`) is below `lo`
//!   (`[0x1F800314]+0x6C` = `0x1F800380`) or above `hi` (`+0x6E`), and
//!   synthesises the crossing on each edge; the kept geometry is projected
//!   through the actor's ordinary matrix. So the visible part of the mesh is
//!   the slab `lo <= y_eff <= hi`.
//!
//! The port draws the same slab with a per-draw fragment discard rather than
//! retail's per-edge polygon clip, which keeps the same pixels.

/// Rows the table holds that the port tracks. Every shipped write names row
/// `0`; row 1 is boot-seeded and read by no shipped `4C C2`.
pub const OBJECT_EFFECT_ROWS: usize = 8;

/// One row: `[ang_x (+0), ang_y (+2), ang_z (+4), lo (+0x10), hi (+0x12)]`.
pub type ObjectEffectRow = [i16; 5];

/// Row 0 as the boot init `FUN_8001D424` seeds it.
pub const BOOT_ROW0: ObjectEffectRow = [0, 0, 0, -100, -20];
/// Row 1 as the boot init seeds it (`+0x14 = -0x400`, `+0x26 = 0x1388`).
pub const BOOT_ROW1: ObjectEffectRow = [-0x400, 0, 0, 0, 0x1388];
/// Row 0 as the battle scene setup `FUN_80055B6C` re-seeds it.
pub const BATTLE_ROW0: ObjectEffectRow = [0, 0, 0, -0x7FFF, 0];

/// The table (`0x80083FF8`, stride `0x14`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectEffectTable {
    rows: [ObjectEffectRow; OBJECT_EFFECT_ROWS],
}

impl Default for ObjectEffectTable {
    fn default() -> Self {
        Self::boot()
    }
}

impl ObjectEffectTable {
    /// The table as the boot init leaves it.
    pub fn boot() -> Self {
        let mut rows = [[0; 5]; OBJECT_EFFECT_ROWS];
        rows[0] = BOOT_ROW0;
        rows[1] = BOOT_ROW1;
        Self { rows }
    }

    /// The battle scene setup's re-seed of row 0.
    pub fn reseed_for_battle(&mut self) {
        self.rows[0] = BATTLE_ROW0;
    }

    /// Row `index`, if the port tracks it.
    pub fn row(&self, index: i16) -> Option<ObjectEffectRow> {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.rows.get(i))
            .copied()
    }

    /// Ext `0x17` / `0x18` / `0x1A`: store five halfwords.
    pub fn write(&mut self, index: i16, values: ObjectEffectRow) {
        if let Some(r) = usize::try_from(index)
            .ok()
            .and_then(|i| self.rows.get_mut(i))
        {
            *r = values;
        }
    }

    /// Ext `0x19`: add five halfwords (`addu` + `sh`, so 16-bit wrap).
    pub fn add(&mut self, index: i16, deltas: ObjectEffectRow) {
        if let Some(r) = usize::try_from(index)
            .ok()
            .and_then(|i| self.rows.get_mut(i))
        {
            for (v, d) in r.iter_mut().zip(deltas) {
                *v = v.wrapping_add(d);
            }
        }
    }

    /// The clip an actor with `+0x42 = kind` draws under, or `None` while the
    /// gate is down (`kind == 0`) or names a row the port does not track.
    /// `sin` / `cos` are the retail trig LUT pair (`0x1000` entries each).
    pub fn clip_for(&self, kind: u16, sin: &[i16], cos: &[i16]) -> Option<EffectClip> {
        let row = self.row(i16::try_from(kind).ok()?.checked_sub(1)?)?;
        Some(EffectClip::from_row(row, sin, cos))
    }
}

/// The clip one actor draws under: effect-space `Y = scale * (n . world)`
/// kept inside `[lo, hi]`, with `n` the second row of the row rotation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectClip {
    /// Row 1 of `Rz(row+4) * Ry(row+2) * Rx(row+0)`, unit length.
    pub n: [f32; 3],
    /// `+0x10`.
    pub lo: f32,
    /// `+0x12`.
    pub hi: f32,
}

/// Retail trig sample in `1.0 = 0x1000` units (`angle & 0xFFF`).
fn trig(lut: &[i16], angle: i16) -> f32 {
    let i = (angle as u16 & 0xFFF) as usize;
    f32::from(lut.get(i).copied().unwrap_or(0)) / 4096.0
}

impl EffectClip {
    /// The clip a row stages. `RotMatrixZ` is `[[c,-s,0],[s,c,0],[0,0,1]]`,
    /// `RotMatrixY` `[[c,0,s],[0,1,0],[-s,0,c]]`, `RotMatrixX`
    /// `[[1,0,0],[0,c,-s],[0,s,c]]` (the columns `FUN_8004638C` /
    /// `FUN_8004629C` / `FUN_800461A4` feed `MVMVA`), composed as
    /// `Rz * Ry * Rx`; only that product's row 1 reaches the clip.
    pub fn from_row(row: ObjectEffectRow, sin: &[i16], cos: &[i16]) -> Self {
        let (sx, cx) = (trig(sin, row[0]), trig(cos, row[0]));
        let (sy, cy) = (trig(sin, row[1]), trig(cos, row[1]));
        let (sz, cz) = (trig(sin, row[2]), trig(cos, row[2]));
        // Row 1 of Rz = (sz, cz, 0); times Ry = (sz*cy, cz, sz*sy);
        // times Rx.
        let a = [sz * cy, cz, sz * sy];
        let n = [a[0], a[1] * cx + a[2] * sx, -a[1] * sx + a[2] * cx];
        Self {
            n,
            lo: f32::from(row[3]),
            hi: f32::from(row[4]),
        }
    }

    /// The same slab in a draw's **mesh** space, for a host shader that only
    /// sees mesh-space positions.
    ///
    /// `model_rows` are the draw's model matrix rows (`world = rows . [p, 1]`)
    /// and `actor_scale` the actor's render scale `+0x72` in `1.0 = 0x1000`
    /// units. Retail measures `s * n . (Ractor * v + pos)`; a port draw places
    /// the same vertex at `A * p + t` with `A` already carrying its own
    /// scale `s_A`, so the effect value is `(s / s_A) * n . (A p) + s * n . t`
    /// - the returned `m . p` against `[lo, hi]` shifted by the constant.
    pub fn in_mesh_space(&self, model_rows: [[f32; 4]; 3], actor_scale: f32) -> MeshClip {
        let col0 = [model_rows[0][0], model_rows[1][0], model_rows[2][0]];
        let s_a = (col0[0] * col0[0] + col0[1] * col0[1] + col0[2] * col0[2])
            .sqrt()
            .max(1e-6);
        let k = actor_scale / s_a;
        let mut m = [0.0f32; 3];
        for (j, mj) in m.iter_mut().enumerate() {
            *mj = k
                * (self.n[0] * model_rows[0][j]
                    + self.n[1] * model_rows[1][j]
                    + self.n[2] * model_rows[2][j]);
        }
        let nt = self.n[0] * model_rows[0][3]
            + self.n[1] * model_rows[1][3]
            + self.n[2] * model_rows[2][3];
        let c = actor_scale * nt;
        MeshClip {
            m,
            lo: self.lo - c,
            hi: self.hi - c,
        }
    }
}

/// [`EffectClip`] in one draw's mesh space: keep `lo <= m . p <= hi`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshClip {
    pub m: [f32; 3],
    pub lo: f32,
    pub hi: f32,
}

impl MeshClip {
    /// Whether mesh-space point `p` survives the clip.
    pub fn keeps(&self, p: [f32; 3]) -> bool {
        let y = self.m[0] * p[0] + self.m[1] * p[1] + self.m[2] * p[2];
        y >= self.lo && y <= self.hi
    }

    /// The six floats a host shader reads, `[m0, m1, m2, lo, hi, 1]`.
    pub fn shader_floats(&self) -> [f32; 6] {
        [self.m[0], self.m[1], self.m[2], self.lo, self.hi, 1.0]
    }
}

/// A raised node's slab in retail's integers: the effect transform
/// `FUN_8001C204` composes for the node and the row's two bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeSlab {
    pub effect: legaia_render_kernels::gte::EffectTransform,
    pub lo: i32,
    pub hi: i32,
}

impl ObjectEffectTable {
    /// The slab a node with `+0x42 = kind` draws under: its render scale
    /// `+0x72` (q12), position `+0x14` and angles `+0x24` (radians). The model
    /// loop zeroes the keyframe block ahead of the composer
    /// (`0x8001B570..0x8001B588`), so a part's mesh is turned by the node
    /// alone, and by `Rz * Ry * Rx` where the draw's own matrix is
    /// `Rx * Ry * Rz` (`FUN_80026988`).
    // REF: FUN_8001C204
    pub fn node_slab(
        &self,
        kind: u16,
        scale: u16,
        pos: [f32; 3],
        rot: [f32; 3],
    ) -> Option<NodeSlab> {
        let row = self.row(i16::try_from(kind).ok()?.checked_sub(1)?)?;
        let half = |v: f32| v.round() as i32 as i16;
        Some(NodeSlab {
            effect: legaia_render_kernels::gte::EffectTransform::compose(
                scale,
                [row[0], row[1], row[2]],
                pos.map(half),
                rot.map(|r| half(r * 4096.0 / std::f32::consts::TAU)),
                ([0; 3], [0; 3]),
            ),
            lo: i32::from(row[3]),
            hi: i32::from(row[4]),
        })
    }
}

static FAN_TRIANGLES_APART: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Whether [`far_arm_mesh`] gives each triangle of its fans corners of its
/// own, a setting the hosts raise with PSX mode (the native window's
/// `--psx-render` and its settings row, the page's PSX box). The far arm
/// links a kept quad as two `GT3` packets fanned on `v0`-`v3`, each in its own
/// bucket. Sharing corners, the fan `[b, b+1, b+2]` + `[b, b+2, b+3]` reads to
/// the primitive plan
/// (`legaia_render_kernels::prim_near_reject::prim_corner_plan`) as one `GT4`
/// recorded in outline order where it reads packet order (halves `[0, 1, 2]`
/// and `[1, 3, 2]`), and every PSX raster rule reads that record. The
/// console's (`prim_tri_at`) tests the point against the outline edge
/// `v1`-`v2`, so it interpolates the fan's second triangle over the first
/// one's corners, its third corner's UV and colour extrapolated and clamped to
/// a byte, and links the pair at one `AVSZ4` depth. The PCSX-Redux instrument
/// took every such quad as folded: its widening margins pointed inward, and
/// the shared edges of abutting quads opened into one-pixel gaps and double
/// rows (Freed's crystals, `0x8A` arm 4). Apart, each triangle records as the
/// packet it is. Off PSX mode the fan keeps its corners shared, so the clean
/// output (whose near reject and mean-depth order read the record too) is
/// unchanged.
pub fn set_fan_triangles_apart(on: bool) {
    FAN_TRIANGLES_APART.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn fan_triangles_apart() -> bool {
    FAN_TRIANGLES_APART.load(std::sync::atomic::Ordering::Relaxed)
}

/// A raised node's mesh as the far arm `FUN_8002735C` links it. Each
/// corner carries retail's order, and `front` is the arm's winding test on the
/// projected first three corners: `NCLIP` then `bltz` at `0x80027548..0x8002755C`
/// for a quad, with no double-sided mask, so an area of exactly zero stays and
/// the quad's second triangle is never tested. A kept quad goes round
/// `FUN_80027F00`'s ring `(v0, v1, v3, v2)` against the slab, which synthesises a
/// corner on each crossing edge with its UV and colour (`FUN_80029724`), in
/// retail's corner order ([`legaia_render_kernels::gte::clip_ring`]), and is
/// fanned from its first corner, so a quad the slab leaves whole is cut on
/// `v0`-`v3`. Fewer than three corners draw nothing (`sltiu v0,a0,3` at
/// `0x80027884`).
///
/// The walk runs on the object-local integer vertices and on the packet
/// colours after their cue, as retail's does (`DPCS` at
/// `0x80027654..0x800277D0`, the walk's call at `0x80027878`), so a caller
/// whose colours take a cue applies it to `mesh` first. `unit` is the render scale a
/// caller's positions already carry (`1.0` for a mesh straight off its TMD):
/// it comes off each corner before the walk and goes back on what is kept.
///
/// A quad is four fresh corners, indexed `[b, b + 1, b + 2, b + 2, b + 1,
/// b + 3]` by the draw-kind-4 emitters and `[.., b + 1, b + 3, b + 2]` by the
/// TMD builder; anything else is a triangle.
///
/// PORT: FUN_80027F00, FUN_80029724
/// REF: FUN_8002735C
pub fn far_arm_mesh(
    mesh: &legaia_tmd::mesh::VramMesh,
    slab: Option<&NodeSlab>,
    unit: f32,
    front: impl FnMut([[f32; 3]; 3]) -> bool,
) -> legaia_tmd::mesh::VramMesh {
    far_arm_mesh_fanned(mesh, slab, unit, front, fan_triangles_apart())
}

/// [`far_arm_mesh`] with the fan's triangles apart or not ([`set_fan_triangles_apart`]).
fn far_arm_mesh_fanned(
    mesh: &legaia_tmd::mesh::VramMesh,
    slab: Option<&NodeSlab>,
    unit: f32,
    mut front: impl FnMut([[f32; 3]; 3]) -> bool,
    apart: bool,
) -> legaia_tmd::mesh::VramMesh {
    use legaia_render_kernels::gte::{ClipCorner, clip_ring};
    /// One corner of what is drawn: position, texel, colour.
    type Corner = ([f32; 3], [u8; 2], [u8; 3]);
    let corner = |i: u32| -> Corner {
        let i = i as usize;
        (mesh.positions[i], mesh.uvs[i], mesh.colors[i])
    };
    // A node scaled to nothing has no object-local corner to recover.
    let slab = slab.filter(|_| unit != 0.0);
    // Sized for an unclipped walk (a fanned quad's six corners apart), the
    // most a mesh rebuilt every frame emits short of a clip.
    let idx = &mesh.indices;
    let n = idx.len();
    let mut out = legaia_tmd::mesh::VramMesh {
        positions: Vec::with_capacity(n),
        uvs: Vec::with_capacity(n),
        cba_tsb: Vec::with_capacity(n),
        indices: Vec::with_capacity(n),
        normals: Vec::with_capacity(n),
        colors: Vec::with_capacity(n),
    };
    let mut i = 0;
    while i + 3 <= idx.len() {
        let b = idx[i];
        let quad = matches!(idx.get(i..i + 6), Some(&[_, p, q, r, s, t])
            if p == b + 1
                && q == b + 2
                && ((r, s, t) == (b + 2, b + 1, b + 3) || (r, s, t) == (b + 1, b + 3, b + 2)));
        let (ring, ring_len) = if quad {
            ([b, b + 1, b + 3, b + 2], 4)
        } else {
            ([idx[i], idx[i + 1], idx[i + 2], idx[i + 2]], 3)
        };
        let ring = &ring[..ring_len];
        let first = [idx[i], idx[i + 1], idx[i + 2]];
        i += if quad { 6 } else { 3 };
        if !front(first.map(|c| mesh.positions[c as usize])) {
            continue;
        }
        let corners: [Corner; 4] = std::array::from_fn(|k| corner(ring[k.min(ring_len - 1)]));
        let corners = &corners[..ring_len];
        let clipped: Vec<Corner>;
        let poly: &[Corner] = match slab {
            Some(s) => {
                let walk: [ClipCorner; 4] = std::array::from_fn(|k| {
                    let (pos, uv, rgb) = corners[k.min(ring_len - 1)];
                    let v = pos.map(|c| (c / unit).round() as i32 as i16);
                    ClipCorner {
                        v,
                        uv,
                        rgb,
                        y: s.effect.y(v),
                    }
                });
                clipped = clip_ring(&walk[..ring_len], s.lo, s.hi, true, true)
                    .into_iter()
                    .map(|(_, c)| (c.v.map(|v| f32::from(v) * unit), c.uv, c.rgb))
                    .collect();
                &clipped
            }
            None => corners,
        };
        if poly.len() < 3 {
            continue;
        }
        let attr = ring[0] as usize;
        let push = |out: &mut legaia_tmd::mesh::VramMesh, c: &Corner| {
            out.positions.push(c.0);
            out.uvs.push(c.1);
            out.cba_tsb.push(mesh.cba_tsb[attr]);
            out.normals.push([0.0; 3]);
            out.colors.push(c.2);
        };
        if apart {
            for k in 1..poly.len() - 1 {
                for c in [&poly[0], &poly[k], &poly[k + 1]] {
                    push(&mut out, c);
                }
                let base = out.positions.len() as u32 - 3;
                out.indices.extend_from_slice(&[base, base + 1, base + 2]);
            }
            continue;
        }
        let base = out.positions.len() as u32;
        for c in poly {
            push(&mut out, c);
        }
        for k in 1..poly.len() as u32 - 1 {
            out.indices
                .extend_from_slice(&[base, base + k, base + k + 1]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Apart, each fan triangle records as a triangle of its own corners;
    /// sharing them, the fan records one quad whose packet halves are not
    /// the triangles drawn.
    #[test]
    fn fan_triangles_apart_record_as_triangles() {
        let m = quad_mesh([
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
            [10.0, 10.0, 0.0],
        ]);
        let plan = |out: &legaia_tmd::mesh::VramMesh| {
            legaia_render_kernels::prim_near_reject::prim_corner_plan(
                out.positions.len(),
                &out.indices,
            )
        };
        let tri = |out: &legaia_tmd::mesh::VramMesh, t: &[u32]| {
            let mut v: Vec<[i32; 3]> = t
                .iter()
                .map(|&i| out.positions[i as usize].map(|x| x as i32))
                .collect();
            v.sort();
            v
        };
        let shared = far_arm_mesh_fanned(&m, None, 1.0, |_| true, false);
        let rec = plan(&shared)[shared.indices[0] as usize];
        assert_eq!(rec[4], 4);
        assert_ne!(
            tri(&shared, &[rec[1], rec[3], rec[2]]),
            tri(&shared, &shared.indices[3..6])
        );
        let apart = far_arm_mesh_fanned(&m, None, 1.0, |_| true, true);
        assert_eq!(apart.positions.len(), 6);
        let p = plan(&apart);
        for t in apart.indices.chunks(3) {
            let rec = p[t[0] as usize];
            assert_eq!(rec[4], 3);
            assert_eq!(tri(&apart, &rec[..3]), tri(&apart, t));
        }
        // The same two triangles, wound the same way.
        let wound = |out: &legaia_tmd::mesh::VramMesh| {
            let mut t: Vec<Vec<[i32; 3]>> = out
                .indices
                .chunks(3)
                .map(|c| {
                    let mut v: Vec<[i32; 3]> = c
                        .iter()
                        .map(|&i| out.positions[i as usize].map(|x| x as i32))
                        .collect();
                    let k = (0..3).min_by_key(|&k| v[k]).unwrap();
                    v.rotate_left(k);
                    v
                })
                .collect();
            t.sort();
            t
        };
        assert_eq!(wound(&shared), wound(&apart));
    }

    fn quad_mesh(corners: [[f32; 3]; 4]) -> legaia_tmd::mesh::VramMesh {
        legaia_tmd::mesh::VramMesh {
            positions: corners.to_vec(),
            uvs: vec![[0, 0], [100, 0], [0, 100], [100, 100]],
            cba_tsb: vec![[1, 2]; 4],
            indices: vec![0, 1, 2, 2, 1, 3],
            normals: vec![[0.0; 3]; 4],
            colors: vec![[0; 3], [100; 3], [0; 3], [100; 3]],
        }
    }

    /// The arm's winding test reads only the first three corners, and a
    /// rejected quad leaves nothing.
    #[test]
    fn the_far_arm_judges_a_quad_on_its_first_three_corners() {
        let m = quad_mesh([
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
        ]);
        let mut seen = Vec::new();
        let out = far_arm_mesh(&m, None, 1.0, |c| {
            seen.push(c);
            false
        });
        assert_eq!(seen, vec![[m.positions[0], m.positions[1], m.positions[2]]]);
        assert!(out.indices.is_empty());
        let out = far_arm_mesh(&m, None, 1.0, |_| true);
        assert_eq!(out.indices.len(), 6);
    }

    /// `FUN_80027F00` synthesises the crossing with its UV and colour; the
    /// half under `hi = 0` (the battle floor row, Y-down) is what stays.
    #[test]
    fn the_far_arm_clip_keeps_the_slab_and_lerps_the_crossing() {
        let m = quad_mesh([
            [0.0, -1.0, 0.0],
            [1.0, -1.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
        ]);
        let mut t = ObjectEffectTable::boot();
        t.reseed_for_battle();
        let slab = t.node_slab(1, 0x1000, [0.0; 3], [0.0; 3]).unwrap();
        let out = far_arm_mesh(&m, Some(&slab), 1.0, |_| true);
        assert_eq!(out.positions.len(), 4);
        assert!(out.positions.iter().all(|p| p[1] <= 0.0));
        let crossing = out.positions.iter().position(|p| p[1] == 0.0).unwrap();
        assert_eq!(out.uvs[crossing][1], 50);
        // Wholly past the bound: fewer than three corners draw nothing.
        let below = t.node_slab(1, 0x1000, [0.0, 5.0, 0.0], [0.0; 3]).unwrap();
        assert!(
            far_arm_mesh(&m, Some(&below), 1.0, |_| true)
                .indices
                .is_empty()
        );
    }

    /// A TMD quad (`0, 1, 2, 1, 3, 2`) the slab leaves whole is fanned on
    /// `v0`-`v3`, and a mesh that carries its render scale is walked on the
    /// object-local corners.
    #[test]
    fn a_tmd_quad_is_one_ring_on_its_local_corners() {
        let mut m = quad_mesh([
            [0.0, -9.0, 0.0],
            [9.0, -9.0, 0.0],
            [0.0, 9.0, 0.0],
            [9.0, 9.0, 0.0],
        ]);
        m.indices = vec![0, 1, 2, 1, 3, 2];
        let mut t = ObjectEffectTable::boot();
        t.reseed_for_battle();
        let whole = t.node_slab(1, 0x1000, [0.0, -40.0, 0.0], [0.0; 3]).unwrap();
        let out = far_arm_mesh_fanned(&m, Some(&whole), 1.0, |_| true, true);
        let at = |i: usize| out.positions[i];
        assert_eq!(out.positions.len(), 6);
        assert_eq!((at(0), at(3)), ([0.0, -9.0, 0.0], [0.0, -9.0, 0.0]));
        assert_eq!((at(2), at(4)), ([9.0, 9.0, 0.0], [9.0, 9.0, 0.0]));
        for p in &mut m.positions {
            *p = p.map(|v| v * 1.5);
        }
        // At scale 1.5 the ends stand at effect `Y` -14 and 13 (floored), so
        // the crossing is 2123 / 4096 of the edge: local 0, texel 51.
        let cut = t.node_slab(1, 0x1800, [0.0; 3], [0.0; 3]).unwrap();
        let out = far_arm_mesh_fanned(&m, Some(&cut), 1.5, |_| true, false);
        assert_eq!(out.positions.len(), 4);
        assert_eq!(out.positions[2], [13.5, 0.0, 0.0]);
        assert_eq!(out.uvs[2], [100, 51]);
    }

    /// The arm cues a corner before it clips, and the two floors do not
    /// commute: under a quarter cue to black, this crossing of an edge from
    /// `0x60` to `0x9F` lands a unit over the same crossing cued afterwards.
    #[test]
    fn a_crossing_is_stepped_between_cued_colours() {
        let mut m = quad_mesh([
            [0.0, -20.0, 0.0],
            [9.0, -20.0, 0.0],
            [0.0, 29.0, 0.0],
            [9.0, 29.0, 0.0],
        ]);
        m.colors = vec![[0x60; 3], [0x60; 3], [0x9F; 3], [0x9F; 3]];
        let mut t = ObjectEffectTable::boot();
        t.reseed_for_battle();
        let slab = t.node_slab(1, 0x1000, [0.0; 3], [0.0; 3]).unwrap();
        let cue = |c: [u8; 3]| c.map(|v| (u32::from(v) * 3 / 4) as u8);
        let crossed = |m: &legaia_tmd::mesh::VramMesh| {
            let out = far_arm_mesh_fanned(m, Some(&slab), 1.0, |_| true, false);
            out.colors[2]
        };
        let after = cue(crossed(&m));
        for c in &mut m.colors {
            *c = cue(*c);
        }
        assert_eq!((crossed(&m), after), ([0x5B; 3], [0x5A; 3]));
    }

    fn luts() -> (Vec<i16>, Vec<i16>) {
        let sin: Vec<i16> = (0..0x1000)
            .map(|i| ((i as f64 * std::f64::consts::TAU / 4096.0).sin() * 4096.0) as i16)
            .collect();
        let cos: Vec<i16> = (0..0x1000)
            .map(|i| ((i as f64 * std::f64::consts::TAU / 4096.0).cos() * 4096.0) as i16)
            .collect();
        (sin, cos)
    }

    #[test]
    fn boot_and_battle_seeds() {
        let mut t = ObjectEffectTable::boot();
        assert_eq!(t.row(0), Some(BOOT_ROW0));
        t.reseed_for_battle();
        assert_eq!(t.row(0), Some([0, 0, 0, -0x7FFF, 0]));
        assert_eq!(t.row(-1), None);
    }

    #[test]
    fn add_wraps_and_kind_zero_is_no_clip() {
        let (s, c) = luts();
        let mut t = ObjectEffectTable::boot();
        t.add(0, [1, 2, 3, 4, 5]);
        assert_eq!(t.row(0), Some([1, 2, 3, -96, -15]));
        assert!(t.clip_for(0, &s, &c).is_none(), "+0x42 = 0 draws unclipped");
        assert!(t.clip_for(1, &s, &c).is_some());
    }

    /// Zero angles: the clip is world `Y` (Y-down), garmel's `0x17` row
    /// keeps everything between `-4096` and the floor at `0`.
    #[test]
    fn a_flat_row_clips_world_y() {
        let (s, c) = luts();
        let clip = EffectClip::from_row([0, 0, 0, -4096, 0], &s, &c);
        assert_eq!(clip.n, [0.0, 1.0, 0.0]);
        // An unscaled actor standing at y = -50: mesh y = -100 is world -150.
        let rows = [
            [1.0, 0.0, 0.0, 10.0],
            [0.0, 1.0, 0.0, -50.0],
            [0.0, 0.0, 1.0, 7.0],
        ];
        let mc = clip.in_mesh_space(rows, 1.0);
        assert!(mc.keeps([0.0, -100.0, 0.0]));
        assert!(!mc.keeps([0.0, 60.0, 0.0]), "below the floor is clipped");
    }

    /// The `0x1A` yaw seat (`+4 = 0x400`): row 1 of `Rz(90)*Ry(yaw)` is
    /// `(cos yaw, 0, sin yaw)`, a vertical wipe plane.
    #[test]
    fn a_yaw_seat_is_a_vertical_plane() {
        let (s, c) = luts();
        let clip = EffectClip::from_row([0, 0x400, 0x400, -4096, 0], &s, &c);
        assert!(clip.n[0].abs() < 1e-3);
        assert!(clip.n[1].abs() < 1e-3);
        assert!((clip.n[2] - 1.0).abs() < 1e-3);
    }

    /// A render-scaled actor: retail scales the position term too.
    #[test]
    fn render_scale_shifts_the_bound_by_the_position() {
        let (s, c) = luts();
        let clip = EffectClip::from_row([0, 0, 0, -100, 100], &s, &c);
        let rows = [
            [1.25, 0.0, 0.0, 0.0],
            [0.0, 1.25, 0.0, -40.0],
            [0.0, 0.0, 1.25, 0.0],
        ];
        let mc = clip.in_mesh_space(rows, 1.25);
        // effect y = 1.25 * (p.y + -40) for unscaled mesh point p.
        assert!(mc.keeps([0.0, 0.0, 0.0])); // 1.25 * -40 = -50
        assert!(mc.keeps([0.0, 119.0, 0.0])); // 1.25 * 79 = 98.75
        assert!(!mc.keeps([0.0, 121.0, 0.0])); // 1.25 * 81 = 101.25
    }
}
