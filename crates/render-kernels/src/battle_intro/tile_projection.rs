//! The tile shatter's projection: the intro GTE frame, the corner table and the per-tile quad emit.

use crate::gte::{GteMat3, GteVec3, ScreenXY, avsz4_with_scale, gte_divide, gte_persp_term, nclip};
use crate::screen_prim::{ScreenPrim, ScreenQuad};

// ---------------------------------------------------------------------------
// The tile shatter's projection (the dispatcher work around `FUN_801D0E54`)
// ---------------------------------------------------------------------------

/// GTE screen-centre offsets during the transition, in whole pixels.
/// `OFY = 114` is **not** `240 / 2` - pinned by the GTE control file of nine
/// save states (`crates/mednafen/tests/gte_projection_real.rs`).
pub const INTRO_OFX: i32 = 160;
/// See [`INTRO_OFX`].
pub const INTRO_OFY: i32 = 114;

/// GTE focal length the tile tick loads (`li a0,0x80` at `0x801D0D30` into
/// `FUN_8003D254`).
pub const INTRO_H: u16 = 0x80;

/// The FT4 handler's near cutoff: a primitive whose `AVSZ4` OT depth lands
/// below this is dropped (`sub v1,s2,t4; bltz` at `0x80043AF0`). The value
/// is the scratch halfword `0x1F80037E`, read as `0x10` on every frame of a
/// live shatter capture.
pub const INTRO_NEAR_OTZ: i32 = 0x10;

/// The ordering-table shift byte `0x1F8003A4` during the transition: the
/// field's `3` becomes `4` on the first frame of the intro's game mode (`9`)
/// and the fight's `2` as it leaves. Read on every style, and at the entry of
/// the dispatcher `FUN_80043390` and its leaf `FUN_80044DC8`
/// (`ropeway_field_route_walk`, `karisto_sol_pre_encounter`).
pub const INTRO_OT_SHIFT: u32 = 4;

/// `ZSF4` during the transition: the dispatcher writes `0x400 >> s` for
/// [`INTRO_OT_SHIFT`] (`0x8004356C..0x8004357C`), so `AVSZ4` yields the
/// corners' average depth `>> 4`, and [`INTRO_NEAR_OTZ`] drops a primitive
/// whose average is nearer than `0x100`.
pub const INTRO_ZSF4: i32 = 0x400 >> INTRO_OT_SHIFT;

/// Overlay VA of the tile seeder's corner-offset table (`0x801CE8BC`, four
/// words) inside PROT 0979. `parse_tile_corner_table` reads it; the values
/// decode to `[0, 1, 17, 18]` - one step right / one row down in the
/// `17 x 17` vertex grid.
pub const TILE_CORNER_TABLE_VA: u32 = 0x801C_E8BC;

/// The intro overlay's PROT entry (the transition styles' data tables).
pub const INTRO_OVERLAY_PROT: u32 = 979;

/// The tile seeder's corner offsets when PROT 0979 is not to hand - the
/// values [`TILE_CORNER_TABLE_VA`] decodes to, so a disc-free host seeds the
/// same grid.
pub const DEFAULT_TILE_CORNERS: [i32; 4] = [0, 1, 0x11, 0x12];

/// A raw PROT 0979 entry relocated to its load base, with that base - the
/// form the two in-overlay table readers take. `None` when the static
/// overlay map has no base for the entry or the image does not relocate.
pub fn intro_overlay_as_loaded(raw: &[u8]) -> Option<(Vec<u8>, u32)> {
    let rec =
        legaia_overlay_images::static_overlay::overlay_map().by_prot_index(INTRO_OVERLAY_PROT)?;
    let as_loaded = legaia_overlay_images::static_overlay::as_loaded(raw, rec).ok()?;
    Some((as_loaded, rec.base_va))
}

/// Read the tile corner-offset table out of a PROT 0979 image relocated to
/// its load base. `None` when the image is too short.
pub fn parse_tile_corner_table(as_loaded: &[u8], base_va: u32) -> Option<[i32; 4]> {
    let off = TILE_CORNER_TABLE_VA.checked_sub(base_va)? as usize;
    let bytes = as_loaded.get(off..off + 16)?;
    Some(std::array::from_fn(|i| {
        i32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap())
    }))
}

/// The SCUS Euler-triple → GTE rotation kernel `FUN_80026988`, exactly as
/// the disassembly composes it: `Rx(x) * Ry(y) * Rz(z)` with every product
/// truncated to q3.12 **per term** (each `mult` is followed by its own
/// `sra 12`; the mixed second-row/third-row terms are two-step products, so
/// they truncate twice). Angles are 12-bit (`& 0xFFF`), sin/cos from the
/// same table [`psx_sin`] reproduces.
///
/// PORT: FUN_80026988
pub fn euler_rot_psx(angles: (i16, i16, i16)) -> GteMat3 {
    let e = legaia_engine_camera::psx_camera::euler_q12(
        [angles.0, angles.1, angles.2].map(|a| i32::from(a) & 0xFFF),
    );
    GteMat3 {
        m: e.map(|r| r.map(|v| v.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16)),
    }
}

/// One projected corner: the saturated SXY plus the SZ depth bucket.
#[derive(Debug, Clone, Copy)]
pub(super) struct ProjCorner {
    pub(super) xy: ScreenXY,
    pub(super) sz: i32,
}

/// `RTPS` for one intro-packet corner: rotate by the packet's own matrix,
/// translate by the record position (the per-record MVMVA result - the
/// transition's view matrix is identity rotation with zero translation from
/// the second frame on, pinned live), perspective-divide through the UNR
/// reciprocal at [`INTRO_H`], and offset by the transition's screen centre.
/// Shared by the tile shatter, the two particle fields, the swirl and the
/// spin-up ring - all five run on the same transition GTE file.
pub(super) fn project_intro_corner(rot: &GteMat3, tr: GteVec3, c: (i16, i16, i16)) -> ProjCorner {
    let v = rot.mul_vec(GteVec3::new(i32::from(c.0), i32::from(c.1), i32::from(c.2)));
    let (x, y, z) = (v.x + tr.x, v.y + tr.y, v.z + tr.z);
    // SZ3 saturates to 0..0xFFFF; the divide then saturates at the
    // behind-camera bound exactly as hardware does.
    let sz = z.clamp(0, 0xFFFF);
    let (recip, _overflow) = gte_divide(INTRO_H, sz as u16);
    let ir = |v: i32| v.clamp(i32::from(i16::MIN), i32::from(i16::MAX));
    let sx = INTRO_OFX + gte_persp_term(ir(x), recip) as i32;
    let sy = INTRO_OFY + gte_persp_term(ir(y), recip) as i32;
    ProjCorner {
        xy: ScreenXY::new(sx, sy).saturate_sxy(),
        sz,
    }
}

/// Project one tile's ten-face packet and append the survivors to `prims`.
///
/// `FUN_801D0E54` hands the dispatcher the record's progress `+0x00` as its
/// third argument, and a non-zero one selects the depth-cue bank: the
/// slot-17 leaf is then `FUN_80044DC8`, which rejects a quad wholly off the
/// screen (`FUN_80044798`) and fades the face colour toward the far colour
/// `0` by `IR0 = progress` (`DPCS` at `0x80044F74`), so a tile darkens as it
/// flies apart. Only a tile at progress `0` takes the plain leaf
/// `FUN_800439E4`.
///
/// The accept chain is the FT4 handler's (`FUN_800439E4`, the slot-17 leaf
/// `FUN_80043390` dispatches this packet to): `NCLIP` over corners 0-2, a
/// second `NCLIP` over 1-3 after the fourth `RTPS`, **accept unless
/// `nclip1 <= 0 && nclip2 >= 0`**. A planar quad's two strip triangles wind
/// oppositely, so the straight orientation (`n1 > 0`) passes and the reversed
/// one (`n1 < 0, n2 > 0`) rejects - the faces are single-sided, which is why
/// the packet's back face reverses its corner order relative to the front:
/// each culls exactly when it faces away. Then `AVSZ4` for the OT depth
/// and the [`INTRO_NEAR_OTZ`] cutoff. Faces are appended in packet order;
/// [`crate::screen_prim::order_primitives`]'s tie-break (later-submitted
/// draws first) then reproduces `AddPrim`'s prepend, which is what lands the
/// shade set on top of its opaque siblings within a bucket.
pub fn emit_tile(rec: &crate::battle_intro_tiles::TileRecord, prims: &mut Vec<ScreenPrim>) {
    emit_tile_in_view(rec, 0, prims);
}

/// [`emit_tile`] in a view `extra` stage pixels wider than the display on
/// each side (widescreen, `BattleIntro::set_view_widen`): the depth-cue
/// leaf's off-screen reject takes the view's edges, so a tile flying out
/// of the 4:3 column keeps drawing in the margin. `extra = 0` is retail's.
pub fn emit_tile_in_view(
    rec: &crate::battle_intro_tiles::TileRecord,
    extra: i16,
    prims: &mut Vec<ScreenPrim>,
) {
    use crate::battle_intro_tiles::tile_face_quads;
    let Some(quads) = tile_face_quads(rec) else {
        return;
    };
    let rot = euler_rot_psx(rec.angles);
    let tr = GteVec3::new(
        i32::from(rec.pos.0),
        i32::from(rec.pos.1),
        i32::from(rec.pos.2),
    );
    for q in &quads {
        let p: [ProjCorner; 4] =
            std::array::from_fn(|i| project_intro_corner(&rot, tr, q.corners[i]));
        let grey = u32::from(q.grey);
        let uv = if q.tpage == crate::battle_intro_tiles::SHADE_TPAGE {
            q.uv
        } else {
            unwrap_bottom_edge_v(q.uv)
        };
        push_ft4_quad(
            &p,
            uv,
            q.clut,
            q.tpage,
            grey << 16 | grey << 8 | grey,
            q.semi_transparent,
            CullMode::SingleSided,
            (rec.progress != 0).then_some(DepthCue {
                ir0: rec.progress,
                far: 0,
                max_sz: false,
            }),
            extra,
            prims,
        );
    }
}

/// The bottom tile row's `v` without the byte wrap.
///
/// The seeder stores `v = (y + 0x800) >> 4` with `sb` (`0x801D0AC0`), so the
/// grid's bottom edge (`y = 0x800`, `v = 0x100`) is stored as `0`, and a
/// bottom-row tile's texture runs from `v = 240` back down to `0` across it -
/// a squashed, upside-down copy of the page. Retail never shows that at rest:
/// the bottom row starts on screen row `236`, below its `224`-row draw area.
/// The port draws a `240`-row frame, so its last rows would show it (the
/// band under every intro frame). Here a corner at `v = 0` on a face whose
/// other corners sit in the page's lower half is read as the `0x100` it was
/// computed as, saturated to `0xFF` - one texel short over sixteen rows - so
/// the bottom row samples the frame's last rows as every other row samples
/// its own.
///
/// PORT: the one departure from `FUN_801D081C`'s stored bytes, confined to
/// faces whose `v` straddles the wrap - only the bottom tile row's.
pub(super) fn unwrap_bottom_edge_v(mut uv: [(u8, u8); 4]) -> [(u8, u8); 4] {
    if uv.iter().any(|&(_, v)| v >= 0x80) {
        for c in &mut uv {
            if c.1 == 0 {
                c.1 = 0xFF;
            }
        }
    }
    uv
}

/// Backface handling of one dispatched packet - the dispatcher's NCLIP mask.
///
/// Double-sided is not quite every quad: the masked `n1` of an edge-on quad is
/// `0`, which still rejects (see [`push_ft4_quad`]).
///
/// `FUN_80043390` decodes bit 27 of its second argument into the mask the
/// kind handlers AND over each NCLIP result (`0x80043520..0x80043540`):
/// clear = `0xFFFFFFFF` (the plain single-sided accept), set = `0x7FFFFFFF`
/// (the sign bit is stripped, so `n <= 0 && n >= 0` can only reject a
/// degenerate quad - effectively double-sided). The tile shatter passes `0`
/// there and culls; the swirl passes `0x18808080` and does not, which is what
/// lets its x-mirrored half - whose winding is reversed - draw at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CullMode {
    SingleSided,
    DoubleSided,
}

/// The FT4 handler's accept chain (`FUN_800439E4` and its fog-bank sibling
/// share it): `NCLIP` over corners 0-2, a second `NCLIP` over 1-3 after the
/// fourth `RTPS`, reject on `n1 <= 0 && n2 >= 0` (through the [`CullMode`]
/// mask), then `AVSZ4` for the OT depth and the [`INTRO_NEAR_OTZ`] cutoff.
/// Returns whether the quad was pushed.
///
/// `cue` selects the depth-cue leaf (`FUN_80044DC8`): its depth is the
/// largest corner `SZ` instead of `AVSZ4` when [`DepthCue::max_sz`], and after
/// the near cutoff it drops a quad wholly off the screen ([`offscreen`]) and
/// moves `color` toward the far colour by `IR0` ([`dpcs`]).
#[allow(clippy::too_many_arguments)]
pub(super) fn push_ft4_quad(
    p: &[ProjCorner; 4],
    uv: [(u8, u8); 4],
    clut: u16,
    tpage: u16,
    color: u32,
    semi_transparent: bool,
    cull: CullMode,
    cue: Option<DepthCue>,
    extra: i16,
    prims: &mut Vec<ScreenPrim>,
) -> bool {
    // `MAC0` is the low 32 bits of the cross product; the leaf ANDs each
    // `NCLIP` with the dispatcher's mask and rejects on `n1 <= 0 && n2 >= 0`.
    // Under the double-sided mask `0x7FFFFFFF` both halves still run: `n2`
    // always passes, and `n1` fails only at `0`, so an edge-on quad drops.
    let mask = match cull {
        CullMode::SingleSided => -1i32,
        CullMode::DoubleSided => 0x7FFF_FFFF,
    };
    let n1 = nclip(p[0].xy, p[1].xy, p[2].xy) as i32 & mask;
    let n2 = nclip(p[1].xy, p[2].xy, p[3].xy) as i32 & mask;
    if n1 <= 0 && n2 >= 0 {
        return false;
    }
    // `0x80044EB4..0x80044F2C`: the flag byte's `0x10` takes the largest
    // corner depth, shifted by the table's shift, in place of `AVSZ4`.
    let otz = if cue.is_some_and(|c| c.max_sz) {
        p.iter().map(|c| c.sz).max().unwrap_or(0) >> INTRO_OT_SHIFT
    } else {
        avsz4_with_scale(p[0].sz, p[1].sz, p[2].sz, p[3].sz, INTRO_ZSF4)
    };
    if otz < INTRO_NEAR_OTZ {
        return false;
    }
    let color = match cue {
        Some(cue) => {
            if offscreen_in_view(
                std::array::from_fn(|i| (p[i].xy.x as i16, p[i].xy.y as i16)),
                extra,
            ) {
                return false;
            }
            let c = |shift: u32| u32::from(dpcs((color >> shift) as u8, cue.far, cue.ir0));
            c(16) << 16 | c(8) << 8 | c(0)
        }
        None => color,
    };
    // A frame drawn for the PCSX-Redux software GPU's captures takes that
    // GPU's size test, which keeps or drops the quad whole.
    let corners = std::array::from_fn(|i| (p[i].xy.x as i16, p[i].xy.y as i16));
    let kept = if crate::ui_tint::truncated_rows() {
        crate::screen_prim::gpu_draws_quad(corners, true).then_some(corners)
    } else {
        gpu_span_cut(corners)
    };
    let Some(xy) = kept else {
        return false;
    };
    prims.push(ScreenPrim::Textured(ScreenQuad {
        xy,
        uv,
        clut,
        tpage,
        color,
        gouraud: None,
        semi_transparent,
        // `andi s2,s2,0xfffc`: the byte offset of a whole table word.
        ot_index: otz as u32 & !3,
        depth: None,
    }));
    true
}

/// The depth-cue leaves' screen reject `FUN_80044798`: a quad whose four
/// corners all lie above row `0`, at or below row `0xF0`, at or left of
/// column `0`, or at or right of column `0x140` is dropped - at
/// `extra = 0`. Widescreen widens the two column bounds by `extra` stage
/// pixels each side (a draw-side reject, so it widens with the view).
pub(super) fn offscreen_in_view(xy: [(i16, i16); 4], extra: i16) -> bool {
    let (lo, hi) = (-extra, 0x140i16.saturating_add(extra));
    xy.iter().all(|c| c.1 < 0)
        || xy.iter().all(|c| c.1 >= 0xF0)
        || xy.iter().all(|c| c.0 <= lo)
        || xy.iter().all(|c| c.0 >= hi)
}

/// What `FUN_80043390` stages for its depth-cue bank, which it selects for a
/// non-zero third argument or a non-zero top byte of the second
/// (`0x800433C0..0x800433CC` ORs `1` into the third for the latter).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct DepthCue {
    /// `IR0`, the third argument.
    pub(super) ir0: i16,
    /// The far colour byte, the second argument's low byte, staged into
    /// `RFC` / `GFC` / `BFC` as `(far << 4) & 0xFFFE` (grey on every caller).
    pub(super) far: u8,
    /// The second argument's top byte carries `0x10`: the OT depth is the
    /// largest corner `SZ`.
    pub(super) max_sz: bool,
}

/// One channel of `DPCS` (`sf = 1`, `lm = 0`): `IR = ((FC << 12) - (c <<
/// 16)) >> 12` saturated to `i16`, `MAC = (c << 16) + IR * IR0`, the colour
/// `MAC >> 16` saturated to a byte.
pub(super) fn dpcs(c: u8, far: u8, ir0: i16) -> u8 {
    let c = i64::from(c);
    let fc = i64::from((u16::from(far) << 4) & 0xFFFE);
    let ir = (((fc << 12) - (c << 16)) >> 12).clamp(-0x8000, 0x7FFF);
    let mac = (c << 16) + ir * i64::from(ir0);
    ((mac >> 12) >> 4).clamp(0, 0xFF) as u8
}

/// The GPU's polygon-size limit on one projected `POLY_FT4`.
///
/// The prim leaves hand the GPU the GTE's saturated `SXY` with no clip of
/// their own, and the GPU draws a quad as the triangles `(0, 1, 2)` and
/// `(1, 2, 3)`, skipping either whose corners lie more than `1023` pixels
/// apart horizontally or `511` vertically
/// ([`crate::prim_near_reject::GPU_MAX_SPAN`]). A swirl band flying at the
/// lens projects its clamped screen-rectangle corners to the saturation
/// bounds, so on the console those quads vanish where an unclipped port
/// paints the captured frame across the screen at many times its size.
///
/// Returns the corners to draw - with a skipped triangle collapsed onto a
/// shared edge so only its partner rasterises - or `None` when both go.
pub fn gpu_span_cut(xy: [(i16, i16); 4]) -> Option<[(i16, i16); 4]> {
    use crate::prim_near_reject::GPU_MAX_SPAN;
    let over = |tri: [usize; 3]| {
        (0..2).any(|axis| {
            let v = tri.map(|i| i32::from(if axis == 0 { xy[i].0 } else { xy[i].1 }));
            let (lo, hi) = (v.iter().min().unwrap(), v.iter().max().unwrap());
            (hi - lo) as f32 > GPU_MAX_SPAN[axis]
        })
    };
    match (over([0, 1, 2]), over([1, 2, 3])) {
        (false, false) => Some(xy),
        (true, true) => None,
        // Keep `(1, 2, 3)`: corner 0 onto corner 1 degenerates the first.
        (true, false) => Some([xy[1], xy[1], xy[2], xy[3]]),
        // Keep `(0, 1, 2)`: corner 3 onto corner 2 degenerates the second.
        (false, true) => Some([xy[0], xy[1], xy[2], xy[2]]),
    }
}

#[cfg(test)]
mod tests {
    use super::{gpu_span_cut, unwrap_bottom_edge_v};

    /// A quad whose corners sit at the `SXY` saturation bounds is skipped
    /// whole; a quad with one over-wide triangle keeps its partner; an
    /// on-screen quad is untouched.
    #[test]
    fn the_gpu_span_limit_drops_saturated_quads() {
        let screen = [(0, 0), (320, 0), (0, 240), (320, 240)];
        assert_eq!(gpu_span_cut(screen), Some(screen));
        let saturated = [(-1024, -1024), (1023, -1024), (-1024, 1023), (1023, 1023)];
        assert_eq!(gpu_span_cut(saturated), None);
        // Corner 3 flung off: triangle (1, 2, 3) spans 1300 px, (0, 1, 2)
        // stays on screen.
        let one = [(0, 0), (100, 0), (0, 100), (1000, 1000)];
        assert_eq!(
            gpu_span_cut(one),
            Some([(0, 0), (100, 0), (0, 100), (0, 100)])
        );
    }

    /// The bottom tile row's stored bytes (`v = 240` top, `0` bottom - the
    /// `0x100` the seeder's `sb` wrapped) read as `240..=255`; every other
    /// row, the top row's genuine `v = 0` included, is untouched.
    #[test]
    fn only_the_wrapped_bottom_edge_unwraps() {
        let bottom = [(0, 240), (20, 240), (0, 0), (20, 0)];
        assert_eq!(
            unwrap_bottom_edge_v(bottom),
            [(0, 240), (20, 240), (0, 255), (20, 255)]
        );
        let top = [(0, 0), (20, 0), (0, 16), (20, 16)];
        assert_eq!(unwrap_bottom_edge_v(top), top);
        let middle = [(0, 112), (20, 112), (0, 128), (20, 128)];
        assert_eq!(unwrap_bottom_edge_v(middle), middle);
    }
}
