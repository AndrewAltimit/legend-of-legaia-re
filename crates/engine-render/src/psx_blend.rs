//! PSX GPU semi-transparency (per-prim blend modes) for the VRAM-mesh path.
//!
//! A PSX primitive is semi-transparent when its packet's ABE bit is set; for
//! textured prims the texel's own BGR555 STP bit (bit 15) then decides *per
//! pixel*: STP=1 texels blend, STP=0 texels draw opaque even inside a
//! semi-transparent prim (texel `0x0000` is never drawn at all, and `0x8000`
//! - black with STP - blends). The blend equation comes from texpage (TSB)
//!   bits 5..=6 ("ABR"):
//!
//! | ABR | equation            | wgpu mapping                                  |
//! |-----|---------------------|-----------------------------------------------|
//! | 0   | `0.5*B + 0.5*F`     | src=One, dst=Constant, Add; F pre-scaled 0.5  |
//! | 1   | `B + F`             | src=One, dst=One, Add                         |
//! | 2   | `B - F`             | src=One, dst=One, ReverseSubtract             |
//! | 3   | `B + 0.25*F`        | src=One, dst=One, Add; F pre-scaled 0.25      |
//!
//! (`B` = destination/background, `F` = source/foreground.) The foreground's
//! factor is the fragment shader's ([`src_shader_scale`]), so the shader can
//! hand the blender a foreground term it has already reduced itself, which is
//! how PSX mode reaches the GPU's 5-bit arithmetic (below).
//!
//! ## The GPU's 5-bit arithmetic
//!
//! The PSX GPU blends on 5-bit channels, and it truncates. A fixed-function
//! blend on an 8-bit target cannot floor, but it does not need to: every
//! PSX-mode draw leaves a channel `v` whose 5-bit value is `v >> 3` (the
//! dither's `(c5 << 3) | (c5 >> 2)`, or a foreground written as `8 * f5`,
//! both inside `8 * c5 ..= 8 * c5 + 7`), so the blend only has to land its
//! result inside the right 8-wide bin. The shader writes the foreground term
//! as a whole number of bins (or half bins for mode 0) and the background
//! carries its own low bits:
//!
//! | ABR | console (Mednafen, DuckStation) | foreground term written       |
//! |-----|---------------------------------|-------------------------------|
//! | 0   | `(B + F) >> 1`                  | `4 * F` over `K * B`          |
//! | 1   | `min(B + F, 31)`                | `8 * F`                       |
//! | 2   | `max(B - F, 0)`                 | `8 * F`                       |
//! | 3   | `min(B + (F >> 2), 31)`         | `8 * (F >> 2)`                |
//!
//! Mode 0's background factor `K` is [`MODE0_PSX_BLEND_CONSTANT`], a hair
//! under one half: at exactly `0.5` a background at `8 * c5 + 7` with `c5`
//! odd lands on a half level that rounds into the next bin. The PCSX-Redux
//! software GPU (`src/gpu/soft/soft.cc`) averages a flat textured polygon as
//! the console does, but halves each term before the sum on a sprite or an
//! untextured flat polygon, `(B >> 1) + (F >> 1)`, and blends a Gouraud
//! foreground in 8 bits before its own dither (`getShadeTransColDither`,
//! `getTextureTransColShadeXDither`); its terms are in [`pcsx_flat_term`] and
//! [`pcsx_dithered_term`]. [`gpu_blend5`] / [`pcsx_blend5`] are the
//! reference results, and the unit tests run every background bin through
//! the blend state with an 8-bit target's rounding against them.
//!
//! The mesh builders (`legaia_tmd::mesh`) pack the per-prim ABE bit into bit
//! 15 of the per-vertex TSB attribute ([`TSB_SEMI_TRANSPARENT_BIT`]), which
//! is unused by the TMD TSB encoding. With one fixed blend state per
//! pipeline, per-texel STP inside one prim is handled with **two passes**:
//! the opaque pass draws every triangle and discards STP texels of
//! semi-transparent prims in the shader, then a blend pass re-draws only the
//! semi-transparent triangles (grouped per ABR mode by
//! [`append_semi_tail`]) and discards everything *except* STP texels.
//!
//! Both the shader discard and the blend pass are gated on `semi_blend`
//! ([`Renderer::set_semi_blend`]), which is **on by default** and
//! deliberately independent of the strict-PS1 knobs: blending is correct in
//! the clean render, so it does not wait on [`Renderer::set_psx_mode`]. An
//! earlier version of this note said `set_psx_mode` gated it, which sends a
//! reader hunting for a disabled pass that is in fact running - and a
//! deferred fragment looks exactly like a culled one from the outside.
//! `LEGAIA_DIAG_NOSEMI` turns the blend pass off so a deferred fragment
//! draws opaque instead of vanishing, which is how to tell the two apart.

/// Bit 15 of the per-vertex TSB attribute = "prim is semi-transparent"
/// (the TMD mode byte's ABE bit). Engine-side packing; kept in lockstep
/// with `legaia_tmd::mesh::TSB_SEMI_TRANSPARENT_BIT`.
pub const TSB_SEMI_TRANSPARENT_BIT: u16 = 0x8000;

/// `legaia_tmd::mesh::TSB_FLAT_QUAD_BIT`, kept in lockstep: the primitive is a
/// `POLY_FT4`, the one kind PCSX-Redux's software GPU walks along its outline.
pub const TSB_FLAT_QUAD_BIT: u16 = 0x0400;

/// `legaia_tmd::mesh::TSB_GOURAUD_BIT`, kept in lockstep: a Gouraud packet
/// whose corners may agree, which the VRAM-mesh shader dithers under the
/// PCSX-Redux instrument where its colour derivative alone reads flat.
pub const TSB_GOURAUD_BIT: u16 = 0x4000;

/// `legaia_tmd::mesh::TSB_LIT_ROW_BIT`, kept in lockstep: a light-source
/// row's packet, shaded by the host for this draw.
pub const TSB_LIT_ROW_BIT: u16 = 0x0200;

/// `legaia_tmd::mesh::BLEND_GOURAUD_BIT`, kept in lockstep: an untextured
/// Gouraud packet, whatever its corners hold.
pub const BLEND_GOURAUD_BIT: u16 = 0x1000;

/// `legaia_tmd::mesh::CBA_DOUBLE_SIDED_BIT`, kept in lockstep: one face of a
/// sheet modelled twice, once a side.
pub const CBA_DOUBLE_SIDED_BIT: u16 = 0x8000;

/// Whether a TSB word's primitive goes out as a Gouraud packet. The flat tag
/// outranks the Gouraud one: the two together are a Gouraud group's primitive
/// on the bank that writes flat packets.
pub fn tsb_gouraud_packet(tsb: u16) -> bool {
    tsb & (TSB_GOURAUD_BIT | TSB_FLAT_QUAD_BIT) == TSB_GOURAUD_BIT
}

/// Blend constant bound while drawing ABR mode 0 (`0.5*B + 0.5*F`) off PSX
/// mode: the background's factor (`BlendFactor::Constant`); the foreground's
/// half is the shader's ([`src_shader_scale`]).
pub const MODE0_BLEND_CONSTANT: f64 = 0.5;

/// Mode 0's background factor in PSX mode, where the shader writes the
/// foreground term of the GPU's 5-bit result (module docs). Just under one
/// half, so the background's own low bits never round its half into the
/// next 5-bit bin.
pub const MODE0_PSX_BLEND_CONSTANT: f64 = 0.4985;

/// The mode-0 blend constant a pass binds: [`MODE0_PSX_BLEND_CONSTANT`] when
/// its shaders run the GPU's 5-bit arithmetic, [`MODE0_BLEND_CONSTANT`]
/// otherwise.
pub fn mode0_blend_constant(psx: bool) -> f64 {
    if psx {
        MODE0_PSX_BLEND_CONSTANT
    } else {
        MODE0_BLEND_CONSTANT
    }
}

/// The blend-pass fragment entry for an ABR mode. Every shader with a blend
/// pass (VRAM mesh, colour mesh, screen overlay, text) names its four entries
/// this way; each hands the blender its mode's foreground term.
pub fn blend_entry(mode: u8) -> &'static str {
    match mode & 3 {
        0 => "fs_blend_half",
        1 => "fs_blend",
        2 => "fs_blend_sub",
        _ => "fs_blend_quarter",
    }
}

/// The console GPU's semi-transparency result on one 5-bit channel
/// (background `b`, foreground `f`, both `0..=31`), as Mednafen and
/// DuckStation compute it.
pub fn gpu_blend5(mode: u8, b: u8, f: u8) -> u8 {
    let (b, f) = (i32::from(b), i32::from(f));
    let r = match mode & 3 {
        0 => (b + f) >> 1,
        1 => b + f,
        2 => b - f,
        _ => b + (f >> 2),
    };
    r.clamp(0, 31) as u8
}

/// The PCSX-Redux software GPU's result for an untextured flat polygon or a
/// sprite: mode 0 halves each term, `(B >> 1) + (F >> 1)`
/// (`getShadeTransCol`, `getTextureTransColShadeSemi`, the texel halved
/// before the modulate on a sprite). A flat textured polygon it walks in
/// pixel pairs (`getTextureTransColShade32`), whose mode 0 is the console's
/// average, [`gpu_blend5`], while the modulate stays inside 31, and
/// [`pcsx_textured_half5`] past it.
pub fn pcsx_blend5(mode: u8, b: u8, f: u8) -> u8 {
    let (b, f) = (i32::from(b), i32::from(f));
    let r = match mode & 3 {
        0 => (b >> 1) + (f >> 1),
        1 => b + f,
        2 => b - f,
        _ => b + (f >> 2),
    };
    r.clamp(0, 31) as u8
}

/// The PCSX-Redux software GPU's mode-0 result for a flat textured polygon:
/// texel `t5` under packet colour `c8` over background `b`,
/// `(128 * B + t5 * c8) >> 8` saturated at 31 (`getTextureTransColShade32`,
/// the `HalfBackAndHalfFront` arm). The product is not saturated first, so a
/// colour above `0x80` carries a foreground past 31 into the average: a body
/// under the white tint arm (`0xFF`) reads up to four steps over the
/// console's `(B + min(F, 31)) >> 1`. The blend pass writes it as half a bin
/// per whole step of the product, `(B + (t5 * c8 >> 7)) >> 1`, the same
/// number for an integer `B`.
pub fn pcsx_textured_half5(b: u8, t5: u8, c8: u8) -> u8 {
    (((128 * u32::from(b) + u32::from(t5) * u32::from(c8)) >> 8).min(31)) as u8
}

/// The foreground term (8-bit units) a PSX-mode blend pass writes for the
/// console rule, from the 5-bit foreground `f5` (module docs).
pub fn gpu_term(mode: u8, f5: u8) -> f32 {
    let f = f32::from(f5);
    match mode & 3 {
        0 => 4.0 * f,
        3 => 8.0 * (f5 >> 2) as f32,
        _ => 8.0 * f,
    }
}

/// The PCSX-Redux term (8-bit units) for [`pcsx_blend5`]'s primitives and a
/// 5-bit foreground `f5`: mode 0 adds `F >> 1` over the background's `K * B`
/// (which lands on `B >> 1`), mode 3 `F >> 2`. A textured primitive's
/// shift is the texel's, before the modulate, so its shader takes `f5` from
/// there.
pub fn pcsx_flat_term(mode: u8, f5: u8) -> f32 {
    8.0 * f32::from(match mode & 3 {
        0 => f5 >> 1,
        3 => f5 >> 2,
        _ => f5,
    })
}

/// The largest Gouraud foreground the PCSX-Redux software GPU blends: the
/// 8-bit modulate `(t5 * c8) >> 4` at a full texel and a full packet colour,
/// `(31 * 255) >> 4`. The emulator does not saturate the modulate before the
/// blend (`getTextureTransColShadeXDither` adds or quarters the raw product
/// and clamps only the sum), so a packet colour above `0x80` carries a
/// foreground past `255` into the blend: a mode-3 layer at colour `246`
/// over texel `28` adds `107`, not the `63` a saturated foreground would.
pub const PCSX_MODULATE_MAX: u16 = (31 * 255) >> 4;

/// The PCSX-Redux dithered term (8-bit units) for an 8-bit-scale foreground
/// `m8` (`0..=`[`PCSX_MODULATE_MAX`], unsaturated) at a pixel whose dither
/// offset is `d` (`0..=7`, that emulator's table read as `7 - coeff`): the
/// emulator sums `B8 = b5 << 3` with the foreground and rounds the sum's low
/// bits up against the table (`applyDither`).
pub fn pcsx_dithered_term(mode: u8, m8: u16, d: u8) -> f32 {
    let (m, d) = (i32::from(m8), i32::from(d));
    let t = match mode & 3 {
        // (4 * b5 + (m >> 1) + d) >> 3 = (4 * b5 + 4 * ((m >> 1) + d) / 4) >> 3.
        0 => 4 * (((m >> 1) + d) >> 2),
        1 => 8 * ((m + d) >> 3),
        // (8 * b5 - m + d) >> 3 = b5 - ceil((m - d) / 8).
        2 => 8 * ((m - d + 7).max(0) >> 3),
        _ => 8 * (((m >> 2) + d) >> 3),
    };
    t as f32
}

/// The PCSX-Redux software GPU's undithered textured `B - F` subtrahend, in
/// 5-bit steps, for texel `t5` under packet colour `c` (an `[r, g, b]`
/// pair each): `getTextureTransColShadeX` subtracts each channel's modulate
/// in place in the 15-bit word, `XCOL(dest) - ((XCOL(texel) * c) >> 7)`, and
/// masks the difference back to the channel. Red sits at bit 0, so its
/// modulate truncates, `(t5 * c) >> 7`; green and blue keep the fraction
/// their shift leaves room for, which the mask then takes out of the
/// difference, rounding the subtrahend up: green `ceil(((t5 * c) >> 2) /
/// 32)`, blue `ceil(t5 * c / 128)`. The text shader's `pcsx_sub_term`.
pub fn pcsx_sub_term(t5: [u8; 3], c: [u8; 3]) -> [u8; 3] {
    let p: [u32; 3] = std::array::from_fn(|k| u32::from(t5[k]) * u32::from(c[k]));
    [
        (p[0] >> 7).min(255) as u8,
        (p[1] >> 2).div_ceil(32).min(255) as u8,
        p[2].div_ceil(128).min(255) as u8,
    ]
}

/// The PCSX-Redux dithered result on one channel: background `b5`, 8-bit
/// foreground `m8`, dither offset `d`.
pub fn pcsx_dithered5(mode: u8, b5: u8, m8: u16, d: u8) -> u8 {
    let (b8, m, d) = (i32::from(b5) << 3, i32::from(m8), i32::from(d));
    let r = match mode & 3 {
        0 => (b8 >> 1) + (m >> 1),
        1 => b8 + m,
        2 => (b8 - m).max(0),
        _ => b8 + (m >> 2),
    }
    .min(255);
    ((r + d) >> 3).min(31) as u8
}

/// True when the prim that produced this TSB attribute had its ABE
/// (semi-transparency) bit set.
pub fn prim_semi_transparent(tsb: u16) -> bool {
    tsb & TSB_SEMI_TRANSPARENT_BIT != 0
}

/// ABR blend mode from TSB bits 5..=6 (0..=3).
pub fn abr_mode(tsb: u16) -> u8 {
    ((tsb >> 5) & 0x3) as u8
}

/// The colour-mesh blend words of a hybrid scene buffer's untextured
/// prims: each vertex's TSB attribute (`cba_tsb[i][1]`) reduced to its ABE
/// bit and ABR mode, the packing [`pack_blend_word`] produces, and its packet
/// kind ([`BLEND_GOURAUD_BIT`]).
///
/// A hybrid mesh (`legaia_tmd::mesh::tmd_to_vram_mesh_field_hybrid`) stores
/// an untextured prim's TSB as the word `tmd_to_color_mesh` emits, so the
/// minigame surfaces' untextured draws honour the TMD's ABE bit as every
/// other colour-mesh caller does. A draw that rewrites the TSB (the Baka
/// afterimage's colour word: ABE + ABR `1`) carries its blend through too.
/// The packet kind is what dithers a Gouraud fill of one colour, as the GPU
/// does; on a textured vertex the same bit is the lit-window tag, which no
/// colour draw indexes. The CBA word's double-sided tag moves onto the blend
/// word's (`legaia_tmd::mesh::BLEND_DOUBLE_SIDED_BIT`).
pub fn blend_words_of_tsb(cba_tsb: &[[u16; 2]]) -> Vec<u16> {
    cba_tsb
        .iter()
        .map(|ct| {
            pack_blend_word(prim_semi_transparent(ct[1]), abr_mode(ct[1]))
                | (ct[1] & BLEND_GOURAUD_BIT)
                | ((ct[0] & CBA_DOUBLE_SIDED_BIT) >> 1)
        })
        .collect()
}

/// Pack a prim's semi-transparency state into a blend word using the
/// same bit positions the textured path rides on the TSB attribute:
/// ABE → bit 15 ([`TSB_SEMI_TRANSPARENT_BIT`]), ABR → bits 5..=6.
/// The inverse of [`prim_semi_transparent`] + [`abr_mode`]. This is
/// the per-vertex word [`crate::Renderer::upload_color_mesh_blended`]
/// consumes for untextured prims (which carry no real TSB - their ABE
/// comes from the TMD group mode byte, and the blend mode from the
/// GPU's texpage register as the packet stream left it - the last `E1` or
/// textured polygon - which the caller resolves).
pub fn pack_blend_word(abe: bool, abr: u8) -> u16 {
    (if abe { TSB_SEMI_TRANSPARENT_BIT } else { 0 }) | (((abr & 0x3) as u16) << 5)
}

/// One semi-transparent prim's blend-pass metadata, recorded once at
/// mesh upload time by [`append_semi_tail`] /
/// [`append_semi_tail_words`]. The PSX-faithful blend pass re-keys
/// these per frame ([`SemiPrim::depth_key`]) to reproduce the retail
/// ordering table at per-primitive granularity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SemiPrim {
    /// Model-space corners of the primitive the triangle belongs to: a
    /// quad's four when the triangle is one half of a split quad (the
    /// grouping [`legaia_render_kernels::prim_near_reject::prim_corner_plan`]
    /// reads), else the triangle's own three (the fourth slot repeats the
    /// third). Retail links the whole quad at the `AVSZ4` mean of its four
    /// corners, so both halves take that one key.
    pub corners: [[f32; 3]; 4],
    /// Corners in use: `4` for a quad, `3` for a triangle.
    pub corner_count: u8,
    /// It links at its mean on a draw that links at the farthest corner
    /// ([`tsb_links_at_mean`]).
    pub links_at_mean: bool,
    /// The primitive's place in its mesh's link order
    /// ([`legaia_render_kernels::prim_near_reject::prim_link_ordinals`]).
    pub ordinal: u32,
    /// ABR blend mode 0..=3 (selects the blend pipeline).
    pub mode: u8,
    /// First index of this triangle inside the mesh's semi tail
    /// (absolute position in the extended index buffer; the triangle
    /// spans `first_index..first_index + 3`).
    pub first_index: u32,
    /// Its corners differ in colour and the PCSX-Redux instrument draws it
    /// (`renderer::pcsx_wrap`). `false` for every player's picture.
    pub wraps: bool,
}

impl SemiPrim {
    /// The primitive's ordering-table depth key under `mvp`: the mean of its
    /// corners' clip `w`, each floored at `0` first.
    ///
    /// Retail's quad leaf projects the four corners (`RTPT` then `RTPS`,
    /// `0x80043CC4` / `0x80043D28` in `FUN_80043C6C`), each `SZ` saturating
    /// at `0` on the GTE, runs `AVSZ4` (`0x80043D58`) and links the packet at
    /// `OTZ & 0xFFFC` (`0x80043D64..0x80043D78`); a triangle leaf does the
    /// same over three corners with `AVSZ3`. So a quad's two triangles share
    /// one key, the four corners' mean, where each triangle's own centroid
    /// weights its corners `1/3` apiece: on a fan quad whose first and third
    /// corners coincide, the real triangle's centroid weights the rim `2/3`
    /// where the mean weights it `1/2`.
    pub fn depth_key(&self, mvp: &glam::Mat4) -> f32 {
        let n = self.corner_count.clamp(1, 4) as usize;
        let mut sum = 0.0f32;
        for &c in &self.corners[..n] {
            sum += prim_depth_key(mvp, c).max(0.0);
        }
        sum / n as f32
    }

    /// The ordering-table entry the primitive links at under `mvp`
    /// ([`legaia_render_kernels::prim_near_reject::ot_entry`]), the key of a
    /// frame drawn by entry ([`LinkDraw`]).
    pub fn link_entry(&self, mvp: &glam::Mat4, draw: &LinkDraw) -> i32 {
        let n = self.corner_count.clamp(1, 4) as usize;
        use legaia_render_kernels::prim_near_reject::{corner_sz, ot_entry_sz};
        let row = mvp.row(3).to_array();
        let sz = self.corners.map(|c| corner_sz(row, c, draw.sz_per_w));
        ot_entry_sz(
            &sz[..n],
            draw.far_corner && !self.links_at_mean,
            draw.ot_shift,
        )
    }
}

/// Whether a packet of TSB word `tsb` links at its corners' mean even on a
/// draw whose colour word asks for the farthest corner (`0x10000000`): a
/// light-source Gouraud row's (group flags `0x14..=0x17`). Its handlers
/// `FUN_80044434` and `FUN_800445B0` run `AVSZ` and never read the bit, where
/// the flat light-source rows (`FUN_8004409C`, `FUN_8004423C`) and every
/// baked-colour row's cued handler do.
pub fn tsb_links_at_mean(tsb: u16) -> bool {
    const ROW: u16 = TSB_LIT_ROW_BIT | TSB_GOURAUD_BIT;
    tsb & ROW == ROW
}

/// How one draw links in a frame drawn by entry
/// ([`crate::Renderer::set_link_entries`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinkDraw {
    /// Primitives linked ahead of the draw's first.
    pub base: u32,
    /// Entries the draw links deeper than its corners put it.
    pub deeper: i32,
    /// Its primitives link at their farthest corner.
    pub far_corner: bool,
    /// `prim_near_reject::shader_params`' view depth to `SZ` factor.
    pub sz_per_w: f32,
    /// The ordering table's shift.
    pub ot_shift: u32,
}

/// [`push_draw_prims`] for a frame drawn by entry: the key is the entry and
/// the sequence the primitive's place in the frame's link order, so one
/// entry draws its last-linked primitive first.
pub fn push_linked_draw_prims(
    list: &mut Vec<BlendListEntry>,
    untextured: bool,
    draw_index: u32,
    mvp: &glam::Mat4,
    prims: &[SemiPrim],
    draw: &LinkDraw,
) {
    for p in prims {
        list.push(BlendListEntry {
            key: (p.link_entry(mvp, draw) + draw.deeper) as f32,
            seq: draw.base + p.ordinal,
            untextured,
            draw_index,
            mode: p.mode,
            first_index: p.first_index,
            count: 3,
            wraps: p.wraps,
        });
    }
}

/// Per-prim ordering-table depth key: the clip-space `w` of the prim's
/// model-space centroid under `mvp` (for the standard projection,
/// clip `w` = view depth). By linearity of `mvp` this equals the
/// average of the prim's vertices' clip-space `w`, matching the PSX
/// OT semantics of binning a prim by its vertices' average Z. The
/// model origin's key is `mvp.w_axis.w` - the depth convention the
/// rest of the renderer (and the previous per-draw ordering) uses.
pub fn prim_depth_key(mvp: &glam::Mat4, centroid: [f32; 3]) -> f32 {
    mvp.x_axis.w * centroid[0]
        + mvp.y_axis.w * centroid[1]
        + mvp.z_axis.w * centroid[2]
        + mvp.w_axis.w
}

/// One entry of the per-frame blend-pass ordering list: a single semi
/// prim of a single draw, keyed for the global back-to-front sort.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlendListEntry {
    /// Depth key ([`prim_depth_key`]); larger = farther = drawn earlier.
    pub key: f32,
    /// Submission sequence number (list push order). Ties on `key`
    /// draw in *descending* `seq`: a retail OT bucket is LIFO
    /// (`AddPrim` prepends to the bucket list, `DrawOTag` walks it
    /// head-first), so prims inserted later draw first within a bucket.
    pub seq: u32,
    /// `true` when the prim belongs to an untextured colour-mesh draw
    /// (selects the colour-mesh blend pipelines / draw list).
    pub untextured: bool,
    /// Index of the owning draw inside its scene draw list.
    pub draw_index: u32,
    /// ABR blend mode 0..=3 (selects the blend pipeline).
    pub mode: u8,
    /// First index of the prim's triangle in its mesh's semi tail.
    pub first_index: u32,
    /// Indices the entry draws from `first_index`: `3` for one prim, the
    /// mesh's whole opaque range for a draw whose colour word forces
    /// semi-transparency on every prim ([`push_forced_draw`]).
    pub count: u32,
    /// [`SemiPrim::wraps`]: the entry draws alone.
    pub wraps: bool,
}

/// A depth key snapped to the GTE's depth resolution: the nearest whole
/// `SZ` unit (clip `w` is the eye-space depth, one unit per `SZ` on the
/// field and battle cameras - `prim_near_reject::shader_params`).
///
/// Retail bins a primitive by an integer `OTZ` (the mean corner `SZ`, an
/// integer, shifted by the table's shift), so two primitives at one depth
/// share a bucket and draw in insertion order. The port's key is an `f32`
/// computed through the frame's matrix chain, and the same depth reached
/// through two different model matrices can come out a thousandth apart:
/// `opdeene`'s "It was the Seru." caption is two camera-locked sprite-arm
/// quads at view depth `792` (`+0x52 & 0x400`, PROT 0749 stager records 21 /
/// 22, the shadow one unit right and down), and the shadow's key read
/// `791.999`. Ordered by that noise, the subtractive shadow (`ABR 2`) drew
/// over the additive face (`ABR 1`) and the white text came out black; one
/// bucket, the LIFO order puts the face on top as retail's ordering table
/// does (`new_game_cutscene_intro_a`).
pub fn snap_depth_key(key: f32) -> f32 {
    if key.is_finite() { key.round() } else { key }
}

/// Append one draw's semi prims to the per-frame blend ordering list,
/// keying each prim by [`SemiPrim::depth_key`] under the draw's `mvp`,
/// snapped to a whole `SZ` ([`snap_depth_key`]).
/// `prims` must be in original mesh order (as recorded by
/// [`append_semi_tail`]) so `seq` reflects submission order.
pub fn push_draw_prims(
    list: &mut Vec<BlendListEntry>,
    untextured: bool,
    draw_index: u32,
    mvp: &glam::Mat4,
    prims: &[SemiPrim],
) {
    push_seen_draw_prims(list, untextured, draw_index, mvp, prims, |_| true);
}

/// [`push_draw_prims`] of the primitives `seen` keeps. The rest hold their
/// order, so leaving out one that reaches no pixel changes no picture.
pub fn push_seen_draw_prims(
    list: &mut Vec<BlendListEntry>,
    untextured: bool,
    draw_index: u32,
    mvp: &glam::Mat4,
    prims: &[SemiPrim],
    seen: impl Fn(&SemiPrim) -> bool,
) {
    for p in prims.iter().filter(|p| seen(p)) {
        list.push(BlendListEntry {
            key: snap_depth_key(p.depth_key(mvp)),
            seq: list.len() as u32,
            untextured,
            draw_index,
            mode: p.mode,
            first_index: p.first_index,
            count: 3,
            wraps: p.wraps,
        });
    }
}

/// Append a draw whose primitive flags force semi-transparency on every prim
/// as one blend-list entry over the mesh's whole opaque index range
/// (`0..index_count`), in ABR `mode`, keyed at the model-space point
/// `centre`.
///
/// Retail's prim dispatcher `FUN_80043390` reads the colour word's top byte
/// as primitive flags: bit 31 ORs the semi-transparency bit into every
/// packet's command (`0x80043510..0x8004351C`, stored at `0x1F800034`) and
/// bits 24..=25 OR into every textured packet's texpage ABR
/// (`0x80043504..0x80043518`, `0x1F800030`, OR'd at e.g. `0x80044D44`). The
/// textured blend pass already keeps only STP texels, so the main range
/// blends exactly the texels retail blends; the prims are keyed as one
/// (retail bins each), and a prim whose own texpage carries a non-zero ABR
/// blends in `mode` rather than in the OR of the two (no shipped carrier: the
/// one forced mode on the disc is `3`, which the OR leaves at `3`).
pub fn push_forced_draw(
    list: &mut Vec<BlendListEntry>,
    untextured: bool,
    draw_index: u32,
    mvp: &glam::Mat4,
    centre: [f32; 3],
    mode: u8,
    index_count: u32,
) {
    if index_count == 0 {
        return;
    }
    list.push(BlendListEntry {
        key: snap_depth_key(prim_depth_key(mvp, centre)),
        seq: list.len() as u32,
        untextured,
        draw_index,
        mode: mode & 3,
        first_index: 0,
        count: index_count,
        wraps: false,
    });
}

/// Far-to-near (descending key) sort of the per-prim blend list, the
/// per-primitive mirror of the retail ordering table's back-to-front
/// blend. Equal keys (one OT bucket) draw in descending `seq` - the
/// retail LIFO bucket order (later-submitted prims draw first). Uses
/// IEEE `total_cmp` so degenerate keys still give a deterministic
/// order (positive NaN sorts farthest). A quad's two triangles share one
/// `seq` in a frame drawn by entry and run in index order.
pub fn sort_blend_list(list: &mut [BlendListEntry]) {
    list.sort_unstable_by(|a, b| {
        b.key
            .total_cmp(&a.key)
            .then(b.seq.cmp(&a.seq))
            .then(a.first_index.cmp(&b.first_index))
    });
}

/// Walk a sorted blend list and emit one GPU draw per *run*:
/// consecutive entries from the same draw + ABR mode whose tail
/// triangles are contiguous in the index buffer merge into a single
/// indexed range. `emit(head, first_index, index_count)` receives the
/// run's first entry (carrying the draw identity + mode) and the
/// merged index range. An entry with [`BlendListEntry::wraps`] is a run of
/// its own.
pub fn coalesce_sorted(list: &[BlendListEntry], mut emit: impl FnMut(&BlendListEntry, u32, u32)) {
    let mut i = 0;
    while i < list.len() {
        let head = list[i];
        let start = head.first_index;
        let mut count = head.count;
        let mut j = i + 1;
        while j < list.len() {
            let e = &list[j];
            if !(head.wraps || e.wraps)
                && e.untextured == head.untextured
                && e.draw_index == head.draw_index
                && e.mode == head.mode
                && e.first_index == start + count
            {
                count += e.count;
                j += 1;
            } else {
                break;
            }
        }
        emit(&head, start, count);
        i = j;
    }
}

/// Foreground pre-scale applied in the blend-pass fragment shader for
/// the given ABR mode off PSX mode: mode 0 (`0.5*B + 0.5*F`) halves and mode
/// 3 (`B + 0.25*F`) quarters; the blend state adds the foreground at one.
pub fn src_shader_scale(mode: u8) -> f32 {
    match mode & 3 {
        0 => 0.5,
        3 => 0.25,
        _ => 1.0,
    }
}

/// wgpu blend state for one ABR mode (see the module table). The alpha
/// component always replaces (the surface alpha is unused).
pub fn blend_state(mode: u8) -> wgpu::BlendState {
    use wgpu::{BlendComponent, BlendFactor, BlendOperation};
    let color = match mode {
        0 => BlendComponent {
            // The foreground's half is the shader's (`src_shader_scale`, or
            // the 5-bit term in PSX mode); the background's is the constant.
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::Constant,
            operation: BlendOperation::Add,
        },
        2 => BlendComponent {
            // ReverseSubtract = dst - src = B - F.
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::ReverseSubtract,
        },
        // Modes 1 and 3 are both plain additive; mode 3's 0.25 factor
        // is the shader's (`src_shader_scale`).
        _ => BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        },
    };
    wgpu::BlendState {
        color,
        alpha: wgpu::BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::Zero,
            operation: BlendOperation::Add,
        },
    }
}

/// Reference PSX blend arithmetic for one colour channel (`b` =
/// background, `f` = foreground, both `[0, 1]`). The GPU clamps the
/// 5-bit result; so does every wgpu blend op on a normalized target.
/// Unit tests evaluate [`blend_state`] + [`src_shader_scale`] against
/// this to keep the pipeline mapping honest.
pub fn blend_apply(mode: u8, b: f32, f: f32) -> f32 {
    let v = match mode {
        0 => 0.5 * b + 0.5 * f,
        1 => b + f,
        2 => b - f,
        _ => b + 0.25 * f,
    };
    v.clamp(0.0, 1.0)
}

/// One channel of a PSX-mode frame read as the 15-bit framebuffer it models:
/// the level's 5-bit bin `v >> 3`, expanded `(c5 << 3) | (c5 >> 2)` as the
/// dither writes it. The native target's present (`fs_scanout15`) and its
/// capture read the frame this way.
pub fn scanout15(v: u8) -> u8 {
    let c5 = v >> 3;
    (c5 << 3) | (c5 >> 2)
}

/// Append a per-ABR-mode "semi tail" to a triangle index list: the
/// original indices stay untouched at the front (the opaque pass draws
/// `0..indices.len()` exactly as before), and every semi-transparent
/// triangle is *duplicated* into one of four contiguous tail buckets,
/// one per ABR mode. Returns the extended index list,
/// `[(first_index, index_count); 4]` tail ranges, and one [`SemiPrim`]
/// per semi triangle (in original mesh order) carrying its primitive's
/// model-space corners + tail location for the per-frame ordering list.
///
/// `plan` is the mesh's
/// [`legaia_render_kernels::prim_near_reject::prim_corner_plan`] over the
/// same `indices` (one record per vertex), which names the quad a split
/// triangle belongs to; a plan of the wrong length (an empty slice) keys
/// every triangle on its own corners.
///
/// A triangle's prim flags are read from its first vertex - the mesh
/// builders emit fresh per-corner vertices per prim, so all corners
/// share one `(cba, tsb)`.
pub fn append_semi_tail(
    indices: &[u32],
    cba_tsb: &[[u16; 2]],
    positions: &[[f32; 3]],
    plan: &[[u32; 5]],
) -> (Vec<u32>, [(u32, u32); 4], Vec<SemiPrim>) {
    let mut out = Vec::new();
    let (ranges, prims) = append_semi_tail_by(
        &mut out,
        &mut Default::default(),
        indices,
        positions,
        plan,
        |v| cba_tsb[v][1],
    );
    (out, ranges, prims)
}

/// [`append_semi_tail`] writing the indices with their tail into `out`
/// (cleared first), each ABR mode's triangles gathered in `buckets`, so an
/// upload that runs every frame reuses its lists.
pub(crate) fn append_semi_tail_into(
    out: &mut Vec<u32>,
    buckets: &mut [Vec<u32>; 4],
    indices: &[u32],
    cba_tsb: &[[u16; 2]],
    positions: &[[f32; 3]],
    plan: &[[u32; 5]],
) -> ([(u32, u32); 4], Vec<SemiPrim>) {
    append_semi_tail_by(out, buckets, indices, positions, plan, |v| cba_tsb[v][1])
}

/// [`append_semi_tail_words`] into `out`, as [`append_semi_tail_into`].
pub(crate) fn append_semi_tail_words_into(
    out: &mut Vec<u32>,
    buckets: &mut [Vec<u32>; 4],
    indices: &[u32],
    blend: &[u16],
    positions: &[[f32; 3]],
    plan: &[[u32; 5]],
) -> ([(u32, u32); 4], Vec<SemiPrim>) {
    append_semi_tail_by(out, buckets, indices, positions, plan, |v| blend[v])
}

/// [`append_semi_tail`] for the untextured colour-mesh path, whose
/// vertices carry a bare per-vertex blend word ([`pack_blend_word`])
/// instead of a `(cba, tsb)` pair. Same bucketing semantics.
pub fn append_semi_tail_words(
    indices: &[u32],
    blend: &[u16],
    positions: &[[f32; 3]],
    plan: &[[u32; 5]],
) -> (Vec<u32>, [(u32, u32); 4], Vec<SemiPrim>) {
    let mut out = Vec::new();
    let (ranges, prims) = append_semi_tail_by(
        &mut out,
        &mut Default::default(),
        indices,
        positions,
        plan,
        |v| blend[v],
    );
    (out, ranges, prims)
}

/// A semi triangle's primitive corners: the quad's four when `plan` names
/// one that holds every corner of `tri`, else the triangle's own three.
fn prim_corners(tri: &[u32; 3], positions: &[[f32; 3]], plan: &[[u32; 5]]) -> ([[f32; 3]; 4], u8) {
    let at = |v: u32| positions.get(v as usize).copied().unwrap_or([0.0; 3]);
    if plan.len() == positions.len()
        && let Some(rec) = plan.get(tri[0] as usize)
        && rec[4] == 4
        && tri.iter().all(|v| rec[..4].contains(v))
    {
        return ([at(rec[0]), at(rec[1]), at(rec[2]), at(rec[3])], 4);
    }
    ([at(tri[0]), at(tri[1]), at(tri[2]), at(tri[2])], 3)
}

/// Re-key `prims` (an [`append_semi_tail`] / [`append_semi_tail_words`]
/// result over the same `indices`, `plan` and blend words) on moved
/// `positions`: each semi triangle's primitive corners, in the order the
/// tail recorded them. The tail's indices and ranges read no position, so
/// they stand.
pub(crate) fn refresh_semi_centroids(
    prims: &mut [SemiPrim],
    indices: &[u32],
    positions: &[[f32; 3]],
    plan: &[[u32; 5]],
    word_of: impl Fn(usize) -> u16,
) {
    let mut next = prims.iter_mut();
    for tri in indices.as_chunks::<3>().0 {
        if prim_semi_transparent(word_of(tri[0] as usize)) {
            let Some(p) = next.next() else { return };
            (p.corners, p.corner_count) = prim_corners(tri, positions, plan);
        }
    }
}

/// Shared bucketing core: `word_of` maps a vertex index to its packed
/// blend word (ABE bit 15, ABR bits 5..=6).
fn append_semi_tail_by(
    out: &mut Vec<u32>,
    buckets: &mut [Vec<u32>; 4],
    indices: &[u32],
    positions: &[[f32; 3]],
    plan: &[[u32; 5]],
    word_of: impl Fn(usize) -> u16,
) -> ([(u32, u32); 4], Vec<SemiPrim>) {
    for b in buckets.iter_mut() {
        b.clear();
    }
    // One prim per semi triangle, kept in original mesh order so the
    // per-frame blend list sees retail's prim submission order; its
    // `first_index` holds the triangle's slot in its bucket until the
    // buckets are laid out. Sized by a first count, so it is one allocation.
    let semi_count = indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|tri| prim_semi_transparent(word_of(tri[0] as usize)))
        .count();
    let mut semi_prims: Vec<SemiPrim> = Vec::with_capacity(semi_count);
    // `prim_near_reject::prim_link_ordinals`, per triangle.
    let mut linked = 0u32;
    let mut last: Option<[u32; 5]> = None;
    for tri in indices.as_chunks::<3>().0 {
        let rec = plan
            .get(tri[0] as usize)
            .copied()
            .filter(|r| r[4] != 0 && tri.iter().all(|v| r[..4].contains(v)));
        if rec.is_none() || rec != last {
            linked += 1;
        }
        last = rec;
        let word = word_of(tri[0] as usize);
        if prim_semi_transparent(word) {
            let mode = abr_mode(word);
            let slot = (buckets[mode as usize].len() / 3) as u32;
            buckets[mode as usize].extend_from_slice(tri);
            let (corners, corner_count) = prim_corners(tri, positions, plan);
            semi_prims.push(SemiPrim {
                corners,
                corner_count,
                links_at_mean: tsb_links_at_mean(word),
                ordinal: linked - 1,
                mode,
                first_index: slot,
                wraps: false,
            });
        }
    }
    out.clear();
    out.extend_from_slice(indices);
    let mut ranges = [(0u32, 0u32); 4];
    for (mode, bucket) in buckets.iter().enumerate() {
        ranges[mode] = (out.len() as u32, bucket.len() as u32);
        out.extend_from_slice(bucket);
    }
    for p in &mut semi_prims {
        p.first_index = ranges[p.mode as usize].0 + p.first_index * 3;
    }
    (ranges, semi_prims)
}

#[cfg(test)]
mod textured_half_tests {
    use super::*;

    /// The flat textured mode-0 pair walk averages the raw product: the
    /// shader's half-bin term over a whole step of it is the emulator's
    /// number at every background, texel and colour, and above `0x80` it
    /// passes the console's saturated average.
    #[test]
    fn pcsx_textured_half_takes_the_unsaturated_product() {
        for b in 0..=31u8 {
            for t in 0..=31u8 {
                for c in [0x40u8, 0x80, 0xC8, 0xF0, 0xFF] {
                    let whole = (u32::from(t) * u32::from(c)) >> 7;
                    let term = ((u32::from(b) + whole) >> 1).min(31) as u8;
                    assert_eq!(pcsx_textured_half5(b, t, c), term, "b {b} t {t} c {c}");
                }
            }
        }
        assert_eq!(pcsx_textured_half5(3, 31, 0xFF), 31);
        assert_eq!(pcsx_textured_half5(3, 20, 0xFF), 21);
        assert_eq!(gpu_blend5(0, 3, 31), 17);
    }
}
