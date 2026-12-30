//! The effect clip and per-primitive near-reject WGSL chunks.

/// Retail's per-primitive near reject, evaluated in the vertex stage (see
/// `legaia_render_kernels::prim_near_reject`). Every vertex carries its
/// primitive's corners (`c0.w` = corner count, `0` = no single owner), so
/// each corner reaches the same verdict and the whole primitive drops
/// together. `m` is the draw's matrix: its `w` row is the eye depth. The
/// mean is over GTE `SZ` - each corner floored and saturated to
/// `0..=0xFFFF`, a corner behind the eye counting as `0` - weighted by
/// `ZSF3 = 0x555 >> s` / `ZSF4 = 0x400 >> s` exactly as `AVSZ3` / `AVSZ4`.
/// The **object-effect clip** of an actor whose `+0x42` is raised: retail's
/// `FUN_8002735C` clips each primitive against the slab its object-effect
/// row stages (`FUN_8001C204` -> `0x1F800380`, `FUN_80027F00`), which the
/// mesh shaders reproduce as a fragment discard on the mesh-space position.
/// Lanes `tex_window.yzw` hold `(m0, m1)`, `(m2, enable)`, `(lo, hi)` as
/// half floats ([`crate::renderer`]'s `pack_draw_clip`); enable `0` (every
/// draw a host did not stage a clip for) keeps every fragment.
pub(crate) const EFFECT_CLIP_WGSL: &str = r#"
fn effect_clipped(p: vec3<f32>) -> bool {
    let e = unpack2x16float(u.tex_window.z);
    if (e.y < 0.5) {
        return false;
    }
    let m = unpack2x16float(u.tex_window.y);
    let b = unpack2x16float(u.tex_window.w);
    let y = m.x * p.x + m.y * p.y + e.x * p.z;
    return y < b.x || y > b.y;
}

// Whether the fragment stage holds each primitive to the PCSX-Redux walk's own
// pixels (`winding_dropped`): that instrument, on a battle or field frame whose
// draws link at their primitives (`flags.w < 0`; the battle's `SZ` scale `1`,
// the field's `6`). The overworld's map display shares the battle's `SZ` scale
// and does not.
fn pcsx_exact_spans() -> bool {
    let p = gte_sat_params();
    return u.psx_params.z > 2.5 && p.x > 0.0 && (p.x < 1.5 || p.x > 5.5) && u.flags.w < 0.0;
}

// Whether a primitive of such a frame has one depth, so a vertex may stand away
// from its corner: every frame that links its primitives. The near shift
// (`-32`, `prim_mean_depth`) keeps each vertex's own.
fn pcsx_one_depth() -> bool {
    return pcsx_exact_spans() && !(u.flags.w < -31.5 && u.flags.w > -32.5);
}

// Whether that instrument draws a primitive's halves apart (`pcsx_half_corner`).
// A draw under an object-effect clip keeps its corners, whose positions the
// clip reads.
fn pcsx_drawn_apart() -> bool {
    return pcsx_one_depth() && unpack2x16float(u.tex_window.z).y < 0.5;
}
"#;

pub(crate) const PRIM_NEAR_WGSL: &str = r#"
// Retail's per-primitive painter order (`flags.w < 0`,
// `Renderer::DRAW_WORD_MEAN_DEPTH` on the battle shell,
// `Renderer::set_field_prim_order` on the field): a primitive links at the
// mean `SZ` of its corners, so its whole area sorts as that mean. `-flags.w - 1`
// is the draw's `DRAW_ORDER_*` word: bit 0 sorts at the farthest corner
// instead (colour word bit `0x10000000`, `FUN_80045194` at
// `0x800452AC..0x800452F8`), bit 3 twenty buckets deeper (a ghost's table
// offset, `FUN_80048A08` at `0x80048E7C`), bit 1 draws ten ordering-table buckets nearer
// (`actor[+0x10] & 0x80800000`, `FUN_8001ADA4` at `0x8001B204..0x8001B21C`:
// the table base less `0x28`, ten slots of `32` `SZ`, `320 / 6` port units on
// the field's 6x scale). The depth row is `z = a * w + b` in clip space, read
// as `depth_affine` reads it.
//
// In a frame that draws each ordering-table entry in link order
// (`Renderer::set_link_entries`, `gte_sat_params().z` the frame's primitive
// count) the word also carries `LINK_WORD_STRIDE` times one more than the
// number of primitives linked ahead of the draw, and the primitive's own
// ordinal is the fraction of `c0.w` (`prim_near_reject::prim_ref_count_lane`).
// The primitive then keys at its integer entry, stepped back inside it by its
// place in the link order: `AddPrim` prepends, so the first linked draws last
// and stands nearest, whatever its blend.
const LINK_WORD_STRIDE: u32 = 64u;
// The scene projection's planes (`projection::PSX_NEAR`, `SCENE_FAR`).
const SCENE_NEAR: f32 = 4.0;
const SCENE_FAR: f32 = 1000000.0;

// The view depth `place` of the way through ordering-table entry `entry`:
// `4 << shift` `SZ` an entry. `SZ` saturates at `0xFFFF`, so every triangle
// past it links at one entry (`0xFFB` at shift `2`), and a shower of thousands
// stands inside that one: at such a distance an `f32` depth holds hardly one
// link apart from the next. Nothing is measured out there, so from that entry
// on each takes the room of `256`: its links the far half, by `place`, and the
// ground grid, which links ahead of them all, the near half
// (`far_pinned_entry_depth`). A battle's rule (`SZ` scale `1`): a field's
// ground keys its cells by its own bucket at that distance.
fn prim_entry_w(entry: i32, place: f32, shift: u32, sz_per_w: f32) -> f32 {
    let full = ((0x555 >> shift) * 3 * 0xFFFF) >> 14u;
    if (entry < full || sz_per_w != 1.0) {
        return (f32(entry) + place) * f32(4u << shift) / sz_per_w;
    }
    let at = 256.0 * (f32(entry - full) + 0.5 + 0.5 * place);
    return (f32(full) + at) * f32(4u << shift) / sz_per_w;
}

fn prim_link_entry_w(
    m: mat4x4<f32>,
    c0: vec4<f32>,
    c1: vec3<f32>,
    c2: vec3<f32>,
    c3: vec3<f32>,
    far_corner: bool,
    base: u32,
    total: f32,
) -> f32 {
    let p = prim_near_params();
    let shift = u32(p.z);
    let z0 = prim_sz(m, c0.xyz, p.y);
    let z1 = prim_sz(m, c1, p.y);
    let z2 = prim_sz(m, c2, p.y);
    var sum = z0 + z1 + z2;
    var far = max(max(z0, z1), z2);
    var zsf = 0x555 >> shift;
    if (c0.w > 3.5) {
        let z3 = prim_sz(m, c3, p.y);
        sum = sum + z3;
        far = max(far, z3);
        zsf = 0x400 >> shift;
    }
    var entry = (zsf * sum) >> 14u;
    if (far_corner) {
        entry = far >> (shift + 2u);
    }
    let ordinal = fract(c0.w) * 2097152.0;
    let place = clamp((f32(base) + ordinal + 0.5) / total, 0.0, 1.0);
    return prim_entry_w(entry, place, shift, p.y);
}

// The depth of the ground grid's one entry, `0x3FEC >> shift`, in a frame drawn
// by entry. The table runs on past it to `0xFFFF >> shift`, so a primitive
// linked farther paints first and the grid covers it. The grid takes no place
// among the frame's links (`upload_ground_grid`): it links ahead of them, so its
// tiles stand in front of the entry's others and cover them, `GRID_TILES`
// places apart over the unit below an entry's `place`, the first linked nearest. The pin left no camera
// in the depth row: the constants are the projection's own (`reverse_z_exact`).
const GRID_TILES: f32 = 4096.0;
fn far_pinned_entry_depth(c0_w: f32) -> f32 {
    let p = prim_near_params();
    let shift = u32(p.z);
    let place = min((fract(c0_w) * 2097152.0 + 0.5) / GRID_TILES, 1.0) - 1.0;
    let slope = -SCENE_NEAR / (SCENE_FAR - SCENE_NEAR);
    return slope + SCENE_NEAR * (1.0 - slope) / prim_entry_w(0x3FEC >> shift, place, shift, p.y);
}

// The primitive's group is a light-source Gouraud row, whose handlers never
// read the far-corner bit: it links at its mean whatever the draw's order word
// says (`psx_blend::tsb_links_at_mean`). A stage with the packet's page word at
// hand sets it ahead of `prim_mean_depth`; an untextured group has no such row.
var<private> prim_links_at_mean: bool = false;

fn prim_mean_depth(clip: vec4<f32>, c0: vec4<f32>, c1: vec3<f32>, c2: vec3<f32>, c3: vec3<f32>) -> vec4<f32> {
    // A clean frame's near shift (`DRAW_ORDER_NEAR_CLEAN`, staged as
    // `flags.w = -32` on any frame that does not link its primitives: a
    // clean one, or a PSX one under the dropped floor): each vertex tests
    // depth ten buckets nearer than it stands, so a seated actor paints over
    // the furniture it sits in. No link word is `-32`: a draw's own word is
    // `-1..=-16` and an entry-linked one lies below `-64`.
    if (u.flags.w < -31.5 && u.flags.w > -32.5) {
        if (clip.w <= 0.0) {
            return clip;
        }
        let ab = clip_depth_affine(u.mvp);
        let near_w = max(clip.w - 320.0 / 6.0, 1.0);
        return vec4<f32>(clip.x, clip.y, keyed_clip_depth(ab, near_w, clip.w) * clip.w, clip.w);
    }
    // The overworld keeps `flags.w` for its curve: its order word rides in
    // `flags.z / 2`, above the occlusion bit.
    let z_word = u32(u.flags.z / 2.0);
    if ((u.flags.w >= 0.0 && z_word == 0u) || c0.w < 2.5 || clip.w <= 0.0) {
        return clip;
    }
    let m = u.mvp;
    // Each corner as the GTE's `SZ` holds it: a corner behind the eye counts
    // as `0`, not as a negative depth.
    let w0 = max((m * vec4<f32>(c0.xyz, 1.0)).w, 0.0);
    let w1 = max((m * vec4<f32>(c1, 1.0)).w, 0.0);
    let w2 = max((m * vec4<f32>(c2, 1.0)).w, 0.0);
    var w = w0 + w1 + w2;
    var far = max(max(w0, w1), w2);
    var n = 3.0;
    if (c0.w > 3.5) {
        let w3 = max((m * vec4<f32>(c3, 1.0)).w, 0.0);
        w = w + w3;
        far = max(far, w3);
        n = 4.0;
    }
    let word = select(u32(round(-u.flags.w)), z_word, u.flags.w >= 0.0);
    let linked = word / LINK_WORD_STRIDE;
    let order = word % LINK_WORD_STRIDE - 1u;
    let at_far = (order & 1u) != 0u && !prim_links_at_mean;
    var mean_w = w / n;
    if (at_far) {
        mean_w = far;
    }
    let total = gte_sat_params().z;
    if (linked > 0u && total > 0.0) {
        mean_w = prim_link_entry_w(m, c0, c1, c2, c3, at_far, linked - 1u, total);
    }
    if ((order & 2u) != 0u) {
        // Ten buckets are `320` `SZ` units: `320 / 6` port units on the field's
        // 6x scale, `320 / flags.w` on the overworld's frame scale. A frame
        // drawn by entry takes ten of its own table's entries, which are half
        // as deep in a battle.
        var near = 320.0 / 6.0;
        if (u.flags.w > 0.0) {
            near = 320.0 / u.flags.w;
        } else if (linked > 0u) {
            let p = prim_near_params();
            near = 10.0 * f32(4u << u32(p.z)) / p.y;
        }
        mean_w = max(mean_w - near, 1.0);
    }
    if ((order & 8u) != 0u) {
        // Twenty buckets deeper (`DRAW_ORDER_FAR_BUCKETS`, the ghost's
        // `0x50`-byte table offset): twenty slots of `4 << shift` `SZ` over
        // the frame's `sz_per_w`, read as the battle camera's (`320`) when
        // the near-reject parameters are off
        // (`prim_near_reject::ot_buckets_view_depth`).
        let p = prim_near_params();
        var far_shift = 320.0;
        if (p.x >= 0.5 && p.y > 0.0) {
            far_shift = 20.0 * f32(4u << u32(p.z)) / p.y;
        }
        mean_w = mean_w + far_shift;
    }
    if (mean_w <= 0.0) {
        return clip;
    }
    let ab = clip_depth_affine(m);
    return vec4<f32>(clip.x, clip.y, keyed_clip_depth(ab, mean_w, clip.w) * clip.w, clip.w);
}

// The normalised depth a vertex at view depth `w` tests at when its order key
// is `key_w`. A key moves the depth test, not the clip volume: a key nearer
// than the near plane (a near shift on a vertex within ten buckets of the eye)
// would put the reversed-Z depth past `1` and clip the vertex, cutting open
// what retail draws at its nearest slot (the lead's hair under `edbylon`'s
// close shot). Such a key tests at the near plane instead, as the browser
// host's log-of-`w` depth, which never reaches the clip, already did; a vertex
// that is itself nearer than the plane keeps its own depth and clips as before.
fn keyed_clip_depth(ab: vec2<f32>, key_w: f32, w: f32) -> f32 {
    let keyed = ab.x + ab.y / key_w;
    let own = ab.x + ab.y / w;
    return min(keyed, max(own, 1.0));
}

// `z = a * w + b` of `m`'s depth row over its w row, read the way
// `legaia_engine_field::overworld_draw_order::depth_affine` reads it: the
// column with the largest w weight gives `a`, the translation column `b`.
fn clip_depth_affine(m: mat4x4<f32>) -> vec2<f32> {
    var col = m[2];
    if (abs(m[0].w) > abs(col.w) && abs(m[0].w) >= abs(m[1].w)) {
        col = m[0];
    } else if (abs(m[1].w) > abs(col.w)) {
        col = m[1];
    }
    var a = 0.0;
    if (abs(col.w) > 1.0e-7) {
        a = col.z / col.w;
    }
    return vec2<f32>(a, m[3].z - a * m[3].w);
}

// A corner's `SZ`: the depth row of `gte_eye_point`, its matrix floored to
// q3.12 and its translation to a whole unit, since a unit moves a primitive to
// the next ordering-table entry. `SZ_FLOAT_SLACK` (and the matrix's
// `GTE_MATRIX_SLACK`): a value a float's error under an integer floors to it.
fn prim_sz(m: mat4x4<f32>, c: vec3<f32>, sz_per_w: f32) -> i32 {
    let row = vec4<f32>(m[0].w, m[1].w, m[2].w, m[3].w) * sz_per_w;
    if (gte_whole_registers(row, c)) {
        let z = gte_mvmva(vec3<i32>(round(row.xyz * 4096.0)), vec3<i32>(round(c)));
        return clamp(z + i32(round(row.w)), 0, 0xFFFF);
    }
    let t = floor(row.w + 0.015625);
    if (gte_whole_row(row, c)) {
        // The backdrop's rows: the margin reads a product standing under the
        // next unit as that unit, and four corners' sum then as the next entry.
        let z = gte_mvmva(vec3<i32>(round(row.xyz * 4096.0)), vec3<i32>(round(c)));
        return clamp(z + i32(t), 0, 0xFFFF);
    }
    let r = floor(row.xyz * 4096.0 + 0.0625) / 4096.0;
    let sz = floor(dot(r, c) + 0.015625) + t;
    return clamp(i32(sz), 0, 0xFFFF);
}

// `prim_near_reject::LONG_REACH_SZ`.
const PRIM_LONG_REACH: i32 = 800;
// `prim_near_reject::SKY_REACH_SZ`.
const PRIM_SKY_REACH: i32 = 8192;

// Whether the draw is pinned to the far bucket (`pin_to_far_bucket`, whose
// depth row is `FAR_BUCKET_DEPTH` times its `w` row, or a sky copy's layer,
// `pin_to_far_bucket_layer`; a camera's depth row is zero there or runs
// against its `w` row):
// the battle ground grid.
// Its emitter `FUN_801D02C0` runs no `OTZ` test on a tile (`RTPT` / `RTPS`,
// then `DPCS` and the link at `0x801D05F0..0x801D0700`), only its two cell
// culls, so a tile under or behind the camera still goes to the GPU.
fn draw_far_pinned(m: mat4x4<f32>) -> bool {
    let w = vec3<f32>(m[0].w, m[1].w, m[2].w);
    let z = vec3<f32>(m[0].z, m[1].z, m[2].z);
    return any(z != vec3<f32>(0.0)) && all(z * w >= vec3<f32>(0.0))
        && all(abs(z) <= abs(w) * 1.0e-4);
}

// `prim_near_reject::NEAR_BASE_OTZ`.
const NEAR_BASE_OTZ: i32 = 0x28;

// The `OTZ` floor of this draw's primitives (`prim_near_reject::field_near_otz`):
// a field actor that draws ten buckets nearer loses the ones that link in
// front of the table's first slot. The mark rides bit 1 of `tex_window.w`,
// free on a draw with no effect clip (`DRAW_NEAR_BASE_LANE`).
fn prim_near_floor(p: vec4<f32>) -> i32 {
    let near_base = p.y > 5.5 && u.tex_window.z == 0u && (u.tex_window.w & 2u) != 0u;
    return select(i32(abs(p.w)), NEAR_BASE_OTZ, near_base);
}

fn prim_near_rejected(
    m: mat4x4<f32>,
    c0: vec4<f32>,
    c1: vec3<f32>,
    c2: vec3<f32>,
    c3: vec3<f32>,
) -> bool {
    let p = prim_near_params();
    if (p.x < 0.5 || c0.w < 2.5) {
        return false;
    }
    let shift = u32(p.z);
    var sum = prim_sz(m, c0.xyz, p.y) + prim_sz(m, c1, p.y) + prim_sz(m, c2, p.y);
    var zsf = 0x555 >> shift;
    if (c0.w > 3.5) {
        sum = sum + prim_sz(m, c3, p.y);
        zsf = 0x400 >> shift;
    }
    let otz = (zsf * sum) >> 12u;
    if (otz < prim_near_floor(p) && !draw_far_pinned(m)) {
        return true;
    }
    // The GPU polygon-size limit (`prim_near_reject::gpu_span_rejected`),
    // armed when the enable lane carries the projection's `H`. A quad is
    // split `[0,1,2]` / `[1,3,2]`; it drops only when both halves would.
    if (p.x < 1.5) {
        return false;
    }
    let s0 = prim_sxy(m, c0.xyz, p.y, p.x);
    let s1 = prim_sxy(m, c1, p.y, p.x);
    let s2 = prim_sxy(m, c2, p.y, p.x);
    // A clean or enhanced frame (no PSX snap) is not bound by the console's
    // limit: it skips an oversize half only when the half is an artefact the
    // limit keeps off a retail screen - one of its corners is garbled by the
    // projection (`prim_corner_garbled`), or it runs past the limit from a
    // corner off the screen's top or left edge, the pairs PCSX-Redux's limit
    // measures (a pillar beside the camera in `conc3_ceremony_mist_pillar`).
    // A long ray drawn wholly in front of the eye and below that edge (the
    // Genesis Tree burst's in `vozz_tree_burst`) stays.
    // One that shows more than retail's picture also keeps a long panel that
    // runs far ahead (`prim_near_reject::keep_long`), and every panel of the
    // sky copies it draws behind the frame (`render-kernels::sky_fill`). The
    // battle's ground grid (`SZ` scale 1) keeps every cell: one under the lens
    // is cut at the near plane, and skipped it left a black corner in a wide
    // view of a low camera.
    if (u.psx_params.z < 0.5) {
        if ((p.w < 0.0 || p.y < 1.5) && draw_far_pinned(m)) {
            return false;
        }
        if (p.w < 0.0) {
            var far = max(prim_sz(m, c0.xyz, p.y), max(prim_sz(m, c1, p.y), prim_sz(m, c2, p.y)));
            if (c0.w > 3.5) {
                far = max(far, prim_sz(m, c3, p.y));
            }
            if (far >= select(PRIM_LONG_REACH, PRIM_SKY_REACH, fract(-p.w) > 0.25)) {
                return false;
            }
        }
        let g0 = prim_corner_garbled(m, c0.xyz, p.y, p.x);
        let g1 = prim_corner_garbled(m, c1, p.y, p.x);
        let g2 = prim_corner_garbled(m, c2, p.y, p.x);
        if (!clean_half_rejected(s0, s1, s2, g0 || g1 || g2)) {
            return false;
        }
        if (c0.w > 3.5) {
            let g3 = prim_corner_garbled(m, c3, p.y, p.x);
            return clean_half_rejected(s1, prim_sxy(m, c3, p.y, p.x), s2, g1 || g3 || g2);
        }
        return true;
    }
    // A PCSX-Redux capture runs its own limit in place of the console's: it
    // drops more (a whole quad on one corner pair) and less (no pair counts
    // unless one of its corners is negative). PSX mode takes it with that
    // emulator's texel rule (`psx_params.z = 3`).
    let q0 = packet_sxy(m, c0.xyz, p.y, p.x);
    let q1 = packet_sxy(m, c1, p.y, p.x);
    let q2 = packet_sxy(m, c2, p.y, p.x);
    if (u.psx_params.z > 2.5) {
        if (c0.w > 3.5) {
            return pcsx_quad_rejected(q0, q1, q2, packet_sxy(m, c3, p.y, p.x));
        }
        return pcsx_tri_rejected(q0, q1, q2);
    }
    if (!span_too_big(q0, q1, q2)) {
        return false;
    }
    if (c0.w > 3.5) {
        return span_too_big(q1, packet_sxy(m, c3, p.y, p.x), q2);
    }
    return true;
}

// Whether retail's flat-textured quad leaf drops this primitive under the
// double-sided `NCLIP` mask (`prim_near_reject::masked_flat_quad_dropped`):
// its first half has no area on the packet's corners. `c0.w` holds `5` on such
// a quad (`prim_near_reject::MASKED_QUAD`); only an `FT4` (`TSB_FLAT_QUAD_BIT`
// without `TSB_GOURAUD_BIT`) takes that leaf. PSX mode only: a clean frame has
// the resolution to show the sliver the console's whole units flatten.
fn masked_flat_quad_dropped(
    m: mat4x4<f32>,
    c0: vec4<f32>,
    c1: vec3<f32>,
    c2: vec3<f32>,
    tsb: u32,
) -> bool {
    if (c0.w < 4.5 || u.psx_params.z < 0.5 || (tsb & 0x4400u) != 0x0400u) {
        return false;
    }
    let p = prim_near_params();
    if (p.x < 1.5) {
        return false;
    }
    let a = packet_sxy(m, c0.xyz, p.y, p.x);
    let e = packet_sxy(m, c1, p.y, p.x) - a;
    let f = packet_sxy(m, c2, p.y, p.x) - a;
    return e.x * f.y == e.y * f.x;
}

// The clean frame's span test on one triangle
// (`prim_near_reject::clean_span_rejected`): past the console's limit and
// either holding a garbled corner or rejected by PCSX-Redux's limit.
fn clean_half_rejected(a: vec2<f32>, b: vec2<f32>, c: vec2<f32>, garbled: bool) -> bool {
    return span_too_big(a, b, c) && (garbled || pcsx_tri_rejected(a, b, c));
}

// Whether the GTE garbles this corner's screen point
// (`prim_near_reject::gte_corner_garbled`): its divide is capped (`SZ`
// under `H / 2`, a corner at, behind or just in front of the eye) or its
// `SX` / `SY` saturates. Such a corner lands where the scene does not put
// it, so a polygon spanning past the limit from it is a projection artefact.
fn prim_corner_garbled(m: mat4x4<f32>, c: vec3<f32>, sz_per_w: f32, h: f32) -> bool {
    let cl = m * vec4<f32>(c, 1.0);
    let sz = cl.w * sz_per_w;
    if (sz < h * 0.5) {
        return true;
    }
    let half = vec2<f32>(160.0, 120.0);
    let off = cl.xy * vec2<f32>(gte_stage_half_w(), half.y) * sz_per_w / sz;
    let sx = half.x + off.x;
    let sy = half.y - off.y;
    return sx < -1024.0 || sx > 1023.0 || sy < -1024.0 || sy > 1023.0;
}

// A PCSX-Redux capture's polygon limit (`PsxTexelRule::PcsxRedux`, an
// instrument). Its software GPU measures a corner pair only from a corner
// that is negative, so a primitive wholly on the positive side of the screen
// origin is drawn at any size, where the console skips a triangle past
// `1023 x 511`. Triangles: `SoftRenderer::checkCoord3`.
// A `prim_sxy` offset (Y up) as the packet's screen corner (Y down), the
// frame the emulator's sign tests read.
fn pcsx_screen(a: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(160.0 + a.x, 120.0 - a.y);
}

fn pcsx_tri_rejected(a0: vec2<f32>, a1: vec2<f32>, a2: vec2<f32>) -> bool {
    let p0 = pcsx_screen(a0);
    let p1 = pcsx_screen(a1);
    let p2 = pcsx_screen(a2);
    let lim = vec2<f32>(1024.0, 512.0);
    for (var k = 0; k < 2; k++) {
        let l = lim[k];
        if (p0[k] < 0.0 && (p1[k] - p0[k] > l || p2[k] - p0[k] > l)) {
            return true;
        }
        if (p1[k] < 0.0 && (p0[k] - p1[k] > l || p2[k] - p1[k] > l)) {
            return true;
        }
        if (p2[k] < 0.0 && (p0[k] - p2[k] > l || p1[k] - p2[k] > l)) {
            return true;
        }
    }
    return false;
}

// Quads (`SoftRenderer::checkCoord4`): one corner pair past the limit drops
// the whole quad, where the console skips the one triangle.
fn pcsx_quad_rejected(a0: vec2<f32>, a1: vec2<f32>, a2: vec2<f32>, a3: vec2<f32>) -> bool {
    let p0 = pcsx_screen(a0);
    let p1 = pcsx_screen(a1);
    let p2 = pcsx_screen(a2);
    let p3 = pcsx_screen(a3);
    const X: f32 = 1024.0;
    const Y: f32 = 512.0;
    if (p0.x < 0.0 && (p1.x - p0.x > X || p2.x - p0.x > X) && p3.x < 0.0
        && (p1.x - p3.x > X || p2.x - p3.x > X)) {
        return true;
    }
    if (p1.x < 0.0 && (p0.x - p1.x > X || p2.x - p1.x > X || p3.x - p1.x > X)) {
        return true;
    }
    if (p2.x < 0.0 && (p0.x - p2.x > X || p1.x - p2.x > X || p3.x - p2.x > X)) {
        return true;
    }
    if (p3.x < 0.0 && (p1.x - p3.x > X || p2.x - p3.x > X) && p0.x < 0.0
        && (p1.x - p0.x > X || p2.x - p0.x > X)) {
        return true;
    }
    if (p0.y < 0.0 && (p1.y - p0.y > Y || p2.y - p0.y > Y)) {
        return true;
    }
    if (p1.y < 0.0 && (p0.y - p1.y > Y || p2.y - p1.y > Y || p3.y - p1.y > Y)) {
        return true;
    }
    if (p2.y < 0.0 && (p0.y - p2.y > Y || p1.y - p2.y > Y || p3.y - p2.y > Y)) {
        return true;
    }
    return p3.y < 0.0 && (p1.y - p3.y > Y || p2.y - p3.y > Y);
}

// The `SXY` the GPU receives (`prim_near_reject::gte_screen_offset`): `IR1`
// / `IR2` saturate before the divide, `SZ` to `0..=0xFFFF`, then the capped
// divide and `SX` / `SY`.
fn prim_sxy(m: mat4x4<f32>, c: vec3<f32>, sz_per_w: f32, h: f32) -> vec2<f32> {
    let cl = m * vec4<f32>(c, 1.0);
    let half = vec2<f32>(160.0, 120.0);
    let ir = clamp(
        vec2<f32>(cl.x * gte_stage_half_w(), -(cl.y - GTE_OFY_BIAS * cl.w) * half.y) * sz_per_w / h,
        vec2<f32>(-32768.0),
        vec2<f32>(32767.0),
    );
    let d = max(clamp(cl.w * sz_per_w, 0.0, 65535.0), h * 0.5);
    let sx = clamp(half.x + h * ir.x / d, -1024.0, 1023.0);
    let sy = clamp(half.y - GTE_OFY_BIAS * half.y + h * ir.y / d, -1024.0, 1023.0);
    return vec2<f32>(sx - half.x, half.y - sy);
}

fn span_too_big(a: vec2<f32>, b: vec2<f32>, c: vec2<f32>) -> bool {
    let lo = min(min(a, b), c);
    let hi = max(max(a, b), c);
    return hi.x - lo.x > 1023.0 || hi.y - lo.y > 511.0;
}

// The GTE's register limits on one projected corner
// (`prim_near_reject::gte_saturated_clip`): `IR1` / `IR2` saturate to
// `-0x8000..=0x7FFF`, `SZ` to `0..=0xFFFF`, the divide at `H / SZ = 2` and
// `SX` / `SY` to `-0x400..=0x3FF`, in GTE units (`sz_per_w` times the eye
// space; `gte_sat_params()` = `(sz_per_w, H)`, zero off), and its precision
// inside them: the eye-space point in whole units, the quotient in 16.16 and
// the screen point floored, so a corner lands on the pixel retail's packet
// holds. `w` is kept.
//
// A corner on or behind the eye has `SZ = 0`, so the capped divide puts it at
// `OF + 2 * IR`, a real screen point the GPU draws the primitive to - not a
// point a near-plane clip trims the primitive at. Such a corner is returned
// at the depth the cap stands for (`SZ = H / 2`), its depth word the
// primitive's mean (`prim_mean_depth`) or, with none, the nearest.
const GTE_OFY_BIAS: f32 = 0.05;

// How far above its exact value an eye-space coordinate is read before the
// floor, in GTE units. The exact value is a multiple of `1 / 4096`; the host
// carries it in an f32 whose error at the register's range is under a
// hundredth of a unit, and a coordinate that is whole must floor to itself.
const GTE_FLOAT_SLACK: f32 = 0.015625;

// The GTE's `H / SZ` quotient in 16.16, at most `0x1FFFF`: its
// Newton-Raphson divide off the 257-entry reciprocal table, which is a closed
// form of its index. `legaia_render_kernels::gte::gte_divide` is the CPU twin.
fn gte_quotient(h: u32, sz: u32) -> u32 {
    if (h >= sz * 2u) {
        return 0x1FFFFu;
    }
    let z = countLeadingZeros(sz) - 16u;
    let n = h << z;
    let d = sz << z;
    let i = (d - 0x7FC0u) >> 7u;
    let t = u32(max((0x40000 / (i32(i) + 0x100) + 1) / 2 - 0x101, 0)) + 0x101u;
    let r = (0x2000080u - d * t) >> 8u;
    let f = (0x80u + r * t) >> 8u;
    // `(n * f + 0x8000) >> 16`, whose product takes 34 bits.
    let lo = f & 0xFFFFu;
    let part = (n >> 1u) * lo + (((n & 1u) * lo + 0x8000u) >> 1u);
    return min(n * (f >> 16u) + (part >> 15u), 0x1FFFFu);
}

// `gte_saturate_clip` for a mesh vertex: a corner behind the eye is seated
// on screen only when its primitive reaches in front of the eye. A
// primitive wholly behind it, or a vertex with no single owner (`c0.w`
// below 3: a welded ground mesh, whose own emitter culls such cells), keeps
// the near-plane clip.
fn gte_saturate_prim(clip: vec4<f32>, e: vec3<f32>, c0: vec4<f32>, c1: vec3<f32>, c2: vec3<f32>, c3: vec3<f32>) -> vec4<f32> {
    if (clip.w > 0.0) {
        return gte_saturate_clip(clip, e);
    }
    if (c0.w < 2.5) {
        return clip;
    }
    let m = u.mvp;
    var front = (m * vec4<f32>(c0.xyz, 1.0)).w > 0.0
        || (m * vec4<f32>(c1, 1.0)).w > 0.0
        || (m * vec4<f32>(c2, 1.0)).w > 0.0;
    if (c0.w > 3.5) {
        front = front || (m * vec4<f32>(c3, 1.0)).w > 0.0;
    }
    // The ground grid's tiles have no `OTZ` test to drop one behind the eye:
    // the GTE seats all four corners, and the GPU draws what they span.
    // Its depth is the far bucket's at any corner.
    if (draw_far_pinned(m)) {
        return gte_saturate_clip(clip, e);
    }
    if (!front) {
        return clip;
    }
    // The seated corner's depth word: the primitive's mean when the draw
    // links at it (`prim_mean_depth` read at `w = 1`), else the nearest.
    // Only here - a corner left to the near-plane clip keeps its own depth,
    // since the clip's crossing point depends on it.
    var c = clip;
    if (clip.w < 0.0) {
        let md = prim_mean_depth(vec4<f32>(clip.xy, 2.0, 1.0), c0, c1, c2, c3);
        var z = 1.0;
        if (md.z >= 0.0 && md.z <= 1.0) {
            z = md.z;
        }
        c.z = z * clip.w;
    }
    return gte_saturate_clip(c, e);
}

// An eye depth no vertex reaches: past it stands only a host's own backdrop,
// 2D in retail (`prim_near_reject::GTE_REACH`).
const GTE_REACH: f32 = 1048576.0;

// How many stage pixels one unit of clip `x / w` spans from the screen's
// centre: the PSX screen's `160`, or half a widened stage
// (`psx_stage_w`). A widened projection narrows clip `x` by `320` over the
// stage's width, so this reads the eye-space `x` - the GTE's `IR1` - back
// as retail's, and `SX` stays the register retail writes for the same
// point, centre `160` included: the GTE's limits and the GPU's polygon
// size limit then measure what the console measures, and only the step
// back to clip space spreads the screen over the wider stage.
fn gte_stage_half_w() -> f32 {
    return psx_stage_w() * 0.5;
}

// An `SX` back on clip `x / w`. A 4:3 stage divides by the literal `160`,
// as the shader always did, so a driver that folds the constant draws the
// 4:3 frame bit for bit as before.
fn gte_stage_ndc_x(sx: f32) -> f32 {
    if psx_stage_w() > PSX_STAGE_W {
        return (sx - 160.0) / gte_stage_half_w();
    }
    return (sx - 160.0) / 160.0;
}

// The `SXY` of an eye-space point under the projection distance `h`, with the
// GTE's register limits.
fn gte_screen_point(e: vec3<f32>, h: f32) -> vec2<f32> {
    let irc = clamp(e.xy, vec2<f32>(-32768.0), vec2<f32>(32767.0));
    let sz = clamp(e.z, 0.0, 65535.0);
    let d = max(sz, h * 0.5);
    let centre = vec2<f32>(160.0, 120.0 - GTE_OFY_BIAS * 120.0);
    let lo = vec2<f32>(-1024.0);
    let hi = vec2<f32>(1023.0);
    let s = clamp(centre + h * irc / d, lo, hi);
    // On the stage's side of a limit the product fits 32 bits: take it as
    // the GTE does, `(OF << 16 + IR * quotient) >> 16`, one register at a
    // time. `SY` keeps its floor where `SX` stands on the limit: under the
    // capped quotient `0x1FFFF` an `IR2` of `32` is `63` rows, not `64`.
    let q = i32(gte_quotient(u32(h), u32(sz)));
    let whole = round(centre) + vec2<f32>((vec2<i32>(irc) * q) >> vec2<u32>(16u));
    return clamp(select(s, whole, (s > lo) & (s < hi)), lo, hi);
}

// The packet's whole corner, as an offset from the screen's centre with Y up
// (`prim_sxy`'s frame): what a PSX-mode size limit measures. The fraction
// `prim_sxy` carries put a panel `512` rows tall past the limit it stands on.
fn packet_sxy(m: mat4x4<f32>, c: vec3<f32>, sz_per_w: f32, h: f32) -> vec2<f32> {
    let half = vec2<f32>(160.0, 120.0);
    let p = gte_sat_params();
    var s: vec2<f32>;
    if (p.x > 0.0 && p.y > 0.0) {
        s = gte_screen_point(gte_eye_point(c, false), p.y);
    } else {
        let a = prim_sxy(m, c, sz_per_w, h);
        s = vec2<f32>(half.x + a.x, half.y - a.y);
    }
    s = floor(s);
    return vec2<f32>(s.x - half.x, half.y - s.y);
}

fn gte_saturate_clip(clip: vec4<f32>, e: vec3<f32>) -> vec4<f32> {
    let p = gte_sat_params();
    let w = clip.w;
    if (p.x <= 0.0 || p.y <= 0.0 || e.z >= GTE_REACH) {
        return clip;
    }
    let d = max(clamp(e.z, 0.0, 65535.0), p.y * 0.5);
    let s = gte_screen_point(e, p.y);
    if (w <= 0.0) {
        let wc = d / p.x;
        var z = 1.0;
        if (w < 0.0 && clip.z / w >= 0.0 && clip.z / w <= 1.0) {
            z = clip.z / w;
        }
        return vec4<f32>(gte_stage_ndc_x(s.x) * wc, (120.0 - s.y) / 120.0 * wc, z * wc, wc);
    }
    return vec4<f32>(gte_stage_ndc_x(s.x) * w, (120.0 - s.y) / 120.0 * w, clip.z, w);
}

// The eye-space point `MAC1..3` hold for a vertex of this draw, in whole GTE
// units. `u.mvp` is the projection over the object's eye matrix, whose rows
// give back the GTE's `RT` and `TR`: `MulMatrix` floors each entry of the
// camera matrix times the object's rotation to q3.12, `MVMVA` floors the
// object's position under the camera to whole units, and `RTPS` floors the
// sum of the two (`FUN_8001ADA4`, `FUN_8001B964`). The camera and the object
// rotations come in as retail's q3.12 entries, so the exact product floors to
// the GTE's own.
//
// A ground cell (`ground`) skips the translation's floor: its emitters load
// the eye words as `TR` and hand the GTE corners relative to the focus
// (`FUN_801F89B8`), so nothing but the final sum is floored.
//
// Under a retail camera PSX mode stages the registers themselves
// (`legaia_render_kernels::gte::GteDrawCamera`): whole entries, which the
// f32 carries exactly, over whole corners. The product then runs in integers
// (`gte_mvmva`), and a ground cell takes the frame's focus and eye words. With
// whole entries alone (`gte_whole_row`) the product runs the same way under the
// floored translation. A draw off that grid keeps the floats, read a margin
// past each floor.
const GTE_MATRIX_SLACK: f32 = 0.0625;

// `(r . v) >> 12` over q3.12 entries, the shift flooring the exact sum, whose
// terms fit 32 bits and whose sum may not.
fn gte_mvmva(r: vec3<i32>, v: vec3<i32>) -> i32 {
    let p = r * v;
    let hi = p >> vec3<u32>(12u);
    let lo = p & vec3<i32>(4095);
    return hi.x + hi.y + hi.z + ((lo.x + lo.y + lo.z) >> 12u);
}

// Whether an eye-space row holds whole q3.12 entries and the corner is a
// whole vertex: the product then runs in integers.
fn gte_whole_row(row: vec4<f32>, v: vec3<f32>) -> bool {
    let q = row.xyz * 4096.0;
    return all(abs(q - round(q)) < vec3<f32>(0.03)) && all(abs(v - round(v)) < vec3<f32>(0.002));
}

// Whether the row's translation is a whole register too, under a frame that
// stages the registers themselves.
fn gte_whole_registers(row: vec4<f32>, v: vec3<f32>) -> bool {
    return gte_focus_word().w >= 0.5 && abs(row.w - round(row.w)) < 0.03 && gte_whole_row(row, v);
}

fn gte_eye_point(v: vec3<f32>, ground: bool) -> vec3<f32> {
    let p = gte_sat_params();
    let m = u.mvp;
    let s = p.x / p.y;
    let rw = vec4<f32>(m[0].w, m[1].w, m[2].w, m[3].w);
    let rx = vec4<f32>(m[0].x, m[1].x, m[2].x, m[3].x) * (gte_stage_half_w() * s);
    let ry = (rw * GTE_OFY_BIAS - vec4<f32>(m[0].y, m[1].y, m[2].y, m[3].y)) * (120.0 * s);
    let rz = rw * p.x;
    if (gte_whole_registers(rx, v) && gte_whole_registers(ry, v) && gte_whole_registers(rz, v)) {
        var c = vec3<i32>(round(v));
        var tr = vec3<i32>(round(vec3<f32>(rx.w, ry.w, rz.w)));
        if (ground) {
            c = c - vec3<i32>(gte_focus_word().xyz);
            tr = vec3<i32>(gte_eye_word().xyz);
        }
        return vec3<f32>(tr + vec3<i32>(
            gte_mvmva(vec3<i32>(round(rx.xyz * 4096.0)), c),
            gte_mvmva(vec3<i32>(round(ry.xyz * 4096.0)), c),
            gte_mvmva(vec3<i32>(round(rz.xyz * 4096.0)), c),
        ));
    }
    if (ground) {
        let g = vec4<f32>(v, 1.0);
        return floor(vec3<f32>(dot(rx, g), dot(ry, g), dot(rz, g)) + GTE_FLOAT_SLACK);
    }
    let t = floor(vec3<f32>(rx.w, ry.w, rz.w) + GTE_FLOAT_SLACK);
    if (gte_whole_row(rx, v) && gte_whole_row(ry, v) && gte_whole_row(rz, v)) {
        // A draw under the camera's own rotation (the battle's ground grid
        // and backdrop): the floats lose the product's low bits on a far
        // corner, which the margin below would read a unit up.
        let c = vec3<i32>(round(v));
        return t + vec3<f32>(vec3<i32>(
            gte_mvmva(vec3<i32>(round(rx.xyz * 4096.0)), c),
            gte_mvmva(vec3<i32>(round(ry.xyz * 4096.0)), c),
            gte_mvmva(vec3<i32>(round(rz.xyz * 4096.0)), c),
        ));
    }
    let q = vec3<f32>(GTE_MATRIX_SLACK);
    let r0 = floor(rx.xyz * 4096.0 + q) / 4096.0;
    let r1 = floor(ry.xyz * 4096.0 + q) / 4096.0;
    let r2 = floor(rz.xyz * 4096.0 + q) / 4096.0;
    return floor(vec3<f32>(dot(r0, v), dot(r1, v), dot(r2, v)) + GTE_FLOAT_SLACK) + t;
}

// The build offset every entry of the overworld's curvature table carries once
// the map display has rebuilt it (`overworld_curvature::REBUILD_BIAS`), while
// the GTE's registers are staged (`gte_eye.w`): retail adds the entry to the
// `SY` word, after the divide. Folded into the clip matrix, as a frame without
// the registers takes it, it left the `y` row off whole entries.
fn overworld_table_rows() -> f32 {
    return gte_eye_word().w;
}

// One corner as the packet holds it: the GTE's screen point of the vertex,
// then the overworld bend's whole rows on its `SY`, the order the overworld
// leaves run them in. Off a retail camera (`gte_sat_params()` zero) the bend
// alone.
fn gte_place_clip(v: vec3<f32>, ground: bool) -> vec4<f32> {
    let clip = u.mvp * vec4<f32>(v, 1.0);
    let p = gte_sat_params();
    if (p.x <= 0.0 || p.y <= 0.0) {
        return overworld_curve_clip(clip, u.flags.w);
    }
    let e = gte_eye_point(v, ground);
    let c = gte_saturate_clip(clip, e);
    let rows = overworld_curve_rows(e.z / p.x, u.flags.w) + overworld_table_rows();
    return vec4<f32>(c.x, c.y - rows * (2.0 / 240.0) * c.w, c.z, c.w);
}

// `gte_place_clip` for a mesh vertex (`gte_saturate_prim`): `clip` carries the
// bent vertex and the depth its draw links at.
fn gte_place_prim(
    clip: vec4<f32>,
    v: vec3<f32>,
    ground: bool,
    c0: vec4<f32>,
    c1: vec3<f32>,
    c2: vec3<f32>,
    c3: vec3<f32>,
) -> vec4<f32> {
    let p = gte_sat_params();
    if (p.x <= 0.0 || p.y <= 0.0) {
        return clip;
    }
    let e = gte_eye_point(v, ground);
    let placed = gte_saturate_prim(clip, e, c0, c1, c2, c3);
    let rows = overworld_curve_rows(e.z / p.x, u.flags.w) + overworld_table_rows();
    return vec4<f32>(placed.x, placed.y - rows * (2.0 / 240.0) * placed.w, placed.z, placed.w);
}

// Where a rejected primitive's corners go: one point outside the clip
// volume, so the triangle has no area and is clipped.
const PRIM_REJECTED_CLIP: vec4<f32> = vec4<f32>(2.0, 2.0, 2.0, 1.0);

// One corner where the GTE put it, before the overworld bend: the screen point
// the kingdom overworld's leaves (PROT 0901, `0x801F7644..0x801F8690`) run
// `NCLIP` on. On the snapped stage in PSX mode, as clip `xy / w`; `z < 0` for
// a corner with no screen position.
fn unbent_corner_ndc(v: vec3<f32>) -> vec3<f32> {
    var clip = u.mvp * vec4<f32>(v, 1.0);
    let p = gte_sat_params();
    if (p.x > 0.0 && p.y > 0.0) {
        clip = gte_saturate_clip(clip, gte_eye_point(v, false));
    }
    if (clip.w <= 0.0) {
        return vec3<f32>(0.0, 0.0, -1.0);
    }
    if (u.psx_params.z >= 0.5) {
        clip = psx_snap_stage(clip);
    }
    return vec3<f32>(clip.xy / clip.w, 1.0);
}

// `front_facing` of the triangle `a b c` under the pipelines' counter-clockwise
// front face, as a signed area: `> 0` front, `0` edge-on.
fn ndc_turn(a: vec2<f32>, b: vec2<f32>, c: vec2<f32>) -> f32 {
    return (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
}

// The winding verdict of `vs_main` for a primitive the fragment stage would
// judge on bent corners: `WOUND_HOST` leaves it to `front_facing`,
// `WOUND_KEPT` draws both of a quad's halves whatever their bent winding,
// `WOUND_DROPPED` rejects the primitive.
const WOUND_HOST: u32 = 0u;
const WOUND_KEPT: u32 = 1u;
const WOUND_DROPPED: u32 = 2u;

// The overworld leaves test the winding on the **unbent** corners: `NCLIP`
// runs on the `RTPT` screen points, and the bend is added to each corner's
// `SY` after it, for the packet only (`world_map_prim_leaves` holds the rule
// against the overlay). The bend moves each corner by its own depth's rows,
// so a primitive seen near edge-on can turn over between the two; the
// rasteriser's `front_facing` reads the bent one. Under an armed `NCLIP` and
// an overworld bend this judges the record's corners as the leaves do - a
// triangle drops when it faces away, a quad only when both halves
// (`[0,1,2]`, `[1,3,2]`, the mesh's own split) do - and the fragment stage
// keeps a primitive it passes. An edge-on half stays the fragment stage's.
fn overworld_unbent_winding(c0: vec4<f32>, c1: vec3<f32>, c2: vec3<f32>, c3: vec3<f32>, ground: bool) -> u32 {
    if (u.flags.x < 0.5 || ground || c0.w < 2.5 || u.flags.w <= 0.0
        || u.flags.w == 1.0 + 1.0 / 4096.0) {
        return WOUND_HOST;
    }
    let a = unbent_corner_ndc(c0.xyz);
    let b = unbent_corner_ndc(c1);
    let c = unbent_corner_ndc(c2);
    var d = c;
    if (c0.w > 3.5) {
        d = unbent_corner_ndc(c3);
    }
    if (min(min(a.z, b.z), min(c.z, d.z)) < 0.0) {
        return WOUND_HOST;
    }
    // Mode 1 drops a back face, mode 2 a front one (`winding_dropped`).
    let front_dropped = u.flags.x >= 1.5;
    let t0 = ndc_turn(a.xy, b.xy, c.xy);
    var keep = t0 != 0.0 && (t0 > 0.0) != front_dropped;
    var edge = t0 == 0.0;
    if (c0.w > 3.5) {
        let t1 = ndc_turn(b.xy, d.xy, c.xy);
        keep = keep || (t1 != 0.0 && (t1 > 0.0) != front_dropped);
        edge = edge || t1 == 0.0;
    }
    if (keep) {
        return WOUND_KEPT;
    }
    return select(WOUND_DROPPED, WOUND_HOST, edge);
}

// Whether the depth cue runs on the packet's corner colours, as retail's
// `DPCS` does before the GPU interpolates them: every cued PSX-mode draw but
// the palette-law ones. The prologue's nodes stage no weight of their own, so
// those take the dispatcher's raised bit alone.
fn cue_at_vertex() -> bool {
    return u.psx_params.z >= 0.5 && (u.palette.w <= 0.5 || cue_weight_raised())
        && (u.depth_cue.a > 0.0 || u.cue_ramp.w > 0.0);
}

// Whether the draw's weight is the raised bit alone: `FUN_80043390` ORs `1`
// into the weight of any object whose colour word has a bit in its top byte
// (`0x800433C0..0x800433CC`), whatever has been done to the resident colours.
fn cue_weight_raised() -> bool {
    return u.cue_ramp.w <= 0.0 && u.depth_cue.a > 0.0 && u.depth_cue.a * 4096.0 < 1.5;
}

// The near colour a corner's cue starts from: the graded word, or under the
// palette law the rewritten word, which carries the grade already.
fn vertex_cue_near(word: vec3<f32>) -> vec3<f32> {
    if u.palette.w > 0.5 {
        return word;
    }
    return apply_grade(word, u.grade);
}

// The corner's `IR0`: the draw's one value, or its view-depth ramp at the
// corner's own floored `SZ` (the battle ground grid's `SZ >> 2`,
// `battle_ground_grid::grid_ir0_raw`), in whole 4096ths as `mtc2` loads it.
//
// A corner on or behind the eye reads the ramp at depth zero. A draw whose
// object carries one `IR0` (`DrawCue` with `near_z = -1`, `far_z = 0`: the
// battle backdrop's `+0x78`, an actor's tint) stages it as a ramp that has
// reached its top at the eye, and retail's leaf loads that one word for every
// packet whatever its corners' depths (`lwc2` into `IR0` at `0x80044F5C`
// ahead of `DPCS` in the flat-textured quad leaf `FUN_80044DC8`): a packet
// the GTE's `SX` / `SY` clamp folded, two corners behind the eye, keeps the
// draw's colour. A real depth ramp starts past the eye, so zero is its floor
// either way.
fn vertex_ir0(v: vec3<f32>) -> f32 {
    if (u.cue_ramp.w <= 0.0) {
        return u.depth_cue.a;
    }
    let p = gte_sat_params();
    var z = (u.mvp * vec4<f32>(v, 1.0)).w;
    if (p.x > 0.0 && p.y > 0.0) {
        z = gte_eye_point(v, false).z / p.x;
    }
    z = max(z, 0.0);
    let ir0 = clamp((z - u.cue_ramp.x) * u.cue_ramp.y, 0.0, 1.0) * u.cue_ramp.z;
    return floor(ir0 * 4096.0 + 0.02) / 4096.0;
}
"#;

#[cfg(test)]
mod tests {
    /// The WGSL's `GTE_OFY_BIAS` literal is the projection's `OFY` term.
    #[test]
    fn the_saturation_centre_is_the_projection_ofy() {
        let lit = format!(
            "const GTE_OFY_BIAS: f32 = {:?};",
            legaia_engine_camera::projection::GTE_OFY_NDC_BIAS
        );
        assert!(super::PRIM_NEAR_WGSL.contains(&lit), "{lit}");
    }

    /// The WGSL's planes are the scene projection's.
    #[test]
    fn the_scene_planes_are_the_projections() {
        use legaia_engine_camera::projection::{PSX_NEAR, SCENE_FAR};
        for lit in [
            format!("const SCENE_NEAR: f32 = {PSX_NEAR:?};"),
            format!("const SCENE_FAR: f32 = {SCENE_FAR:?};"),
        ] {
            assert!(super::PRIM_NEAR_WGSL.contains(&lit), "{lit}");
        }
    }
}
