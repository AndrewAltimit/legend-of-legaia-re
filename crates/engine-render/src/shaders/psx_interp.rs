//! The GPU's own interpolation of a primitive's UV and colour across its
//! pixels, in integers.

/// The host interpolates a varying in floats and lands within about a
/// thousandth of the exact plane. The GPU does not draw the exact plane: its
/// gradients are fixed-point quotients, truncated, stepped from one corner,
/// so across a wide primitive the texel it takes drifts up to a tenth from
/// the exact one, and every texel boundary that falls in that gap reads
/// differently. A frame drawn with exact gradients is about a hundredth of
/// its pixels off one drawn by the GPU.
///
/// The fragment has the primitive's corners as whole stage pixels
/// (`PrimCorners`, flat varyings) and the varying with its two derivatives.
/// The corner values are whole bytes, so extrapolating the varying to a
/// corner and rounding gives them back exactly, and the GPU's arithmetic runs
/// on integers from there: the console's under `z < 2.5`, the PCSX-Redux
/// software GPU's under the instrument's `z > 2.5`.
pub(crate) const PSX_INTERP_WGSL: &str = r#"
// One triangle's corners in whole stage pixels, in packet order.
struct PrimTri {
    x: vec3<i32>,
    y: vec3<i32>,
};

// The packet's triangle a point lies in. The GPU draws a quad as
// `(v0, v1, v2)` then `(v1, v2, v3)`; the point is in the second half when it
// and `v0` lie on opposite sides of the shared edge, or the first half has no
// area (a battle shadow's wedge is a quad with `v0` on `v2`).
fn prim_tri_at(qx: vec4<f32>, qy: vec4<f32>, n: u32, host: vec2<f32>) -> PrimTri {
    let x = vec4<i32>(qx);
    let y = vec4<i32>(qy);
    if (n >= 4u) {
        let e = vec2<f32>(qx.z - qx.y, qy.z - qy.y);
        let here = e.x * (host.y - qy.y) - e.y * (host.x - qx.y);
        let apex = e.x * (qy.x - qy.y) - e.y * (qx.x - qx.y);
        let far = e.x * (qy.w - qy.y) - e.y * (qx.w - qx.y);
        if (here * apex < 0.0 || (apex == 0.0 && far != 0.0)) {
            return PrimTri(x.yzw, y.yzw);
        }
    }
    return PrimTri(x.xyz, y.xyz);
}

// The packet's triangle that paints pixel `p` under the PCSX-Redux walk
// (`pcsx_exact_spans`). That emulator draws a split quad's second half
// `(v1, v3, v2)` first and its first half `(v0, v1, v2)` over it
// (`drawPoly4TGEx4`, `drawPolyShade4`, `drawPolyFlat4`), each by its own
// truncated edge walk. The halves meet where the walks put the shared edge,
// not where the exact edge passes, so a pixel the first half's walk fills takes
// its texel and colour even when its sample point lies past the exact edge.
fn prim_tri_walked(qx: vec4<f32>, qy: vec4<f32>, n: u32, host: vec2<f32>, p: vec2<i32>, walked: bool) -> PrimTri {
    if (!walked || n != 4u) {
        return prim_tri_at(qx, qy, n, host);
    }
    let x = vec4<i32>(qx);
    let y = vec4<i32>(qy);
    let s = pcsx_tri_span(PrimTri(x.xyz, y.xyz), p.y);
    if (p.x >= s.x && p.x < s.y) {
        return PrimTri(x.xyz, y.xyz);
    }
    return PrimTri(x.yzw, y.yzw);
}

// Whether a quad's two halves face opposite ways on screen (a cell folded by
// its slope, a panel seen along its diagonal). Retail's quad leaves run `NCLIP`
// on the first half and, when that faces away, on the second, and link the
// whole packet if either faces the eye, so neither half of such a quad is
// culled on its own.
fn quad_folded(qx: vec4<f32>, qy: vec4<f32>, n: u32) -> bool {
    if (n < 4u) {
        return false;
    }
    let a = (qx.y - qx.x) * (qy.z - qy.x) - (qx.z - qx.x) * (qy.y - qy.x);
    let b = (qx.w - qx.y) * (qy.z - qy.y) - (qx.z - qx.y) * (qy.w - qy.y);
    return a * b < 0.0;
}

// How the vertex stage places a primitive's corners: on the packet's own, a hair
// past them (`pcsx_edge_margin`), or with each of a quad's halves over the whole
// packet (`pcsx_half_corner`).
const DRAWN_AT_PACKET: u32 = 0u;
const DRAWN_WIDENED: u32 = 1u;
const DRAWN_APART: u32 = 2u;

// Where the host's rasteriser had a triangle's corners.
struct PrimAt {
    x: vec3<f32>,
    y: vec3<f32>,
};

fn prim_drawn_at(t: PrimTri, qx: vec4<f32>, qy: vec4<f32>, n: u32, drawn: u32) -> PrimAt {
    var at = PrimAt(vec3<f32>(t.x), vec3<f32>(t.y));
    if (drawn == DRAWN_AT_PACKET || n < 3u || n > 4u) {
        return at;
    }
    var first = 0;
    if (n == 4u && all(at.x == qx.yzw) && all(at.y == qy.yzw)) {
        first = 1;
    }
    for (var i = 0; i < 3; i = i + 1) {
        if (drawn == DRAWN_APART) {
            let c = pcsx_half_corner(qx, qy, first + i);
            at.x[i] = c.x;
            at.y[i] = c.y;
            continue;
        }
        let o = pcsx_edge_margin(qx, qy, n, first + i);
        at.x[i] = at.x[i] + o.x;
        at.y[i] = at.y[i] + o.y;
    }
    return at;
}

// The whole-byte values at the triangle's corners of a varying that reads `a`
// at `host` and steps by `dx` / `dy` per stage pixel.
fn prim_corner_bytes(t: PrimAt, a: f32, dx: f32, dy: f32, host: vec2<f32>) -> vec3<i32> {
    let v = a + dx * (t.x - host.x) + dy * (t.y - host.y);
    return clamp(vec3<i32>(round(v)), vec3<i32>(0), vec3<i32>(255));
}

// The console's value at pixel `p`: both gradients in q12, truncated, stepped
// from the corner the GPU starts at (its leftmost, ties as it breaks them)
// off that corner's value plus one half. `dx = 0` area returns the corner.
fn gpu_interp(t: PrimTri, a: vec3<i32>, p: vec2<i32>) -> i32 {
    let den = (t.x.y - t.x.x) * (t.y.z - t.y.y) - (t.x.z - t.x.y) * (t.y.y - t.y.x);
    var k = 0;
    if (t.x.y <= t.x.x) {
        k = select(1, 2, t.x.z <= t.x.y);
    } else if (t.x.z < t.x.x) {
        k = 2;
    }
    if (den == 0) {
        return a[k];
    }
    let gx = ((a.y - a.x) * (t.y.z - t.y.y) - (a.z - a.y) * (t.y.y - t.y.x)) * 4096 / den;
    let gy = ((t.x.y - t.x.x) * (a.z - a.y) - (t.x.z - t.x.y) * (a.y - a.x)) * 4096 / den;
    return (a[k] * 4096 + 2048 + gx * (p.x - t.x[k]) + gy * (p.y - t.y[k])) >> 12u;
}

// `(n << 10) / d` truncated toward zero, the numerator past 32 bits. Three bits
// at a time: `d` is a span in 16.16, up to `2^28` on corners the GTE clamped to
// the two ends of its range, and a remainder has to fit shifted.
fn shl10_div(n: i32, d: i32) -> i32 {
    let a = (n % d) * 8;
    let b = (a % d) * 8;
    let c = (b % d) * 8;
    return (n / d) * 1024 + (a / d) * 128 + (b / d) * 16 + (c / d) * 2 + ((c % d) * 2) / d;
}

// PCSX-Redux's software GPU at pixel `p` (`setupSectionsFlatTextured3` /
// `setupSectionsShadeTextured3` and their row loops, `src/gpu/soft/soft.cc`):
// the left edge carries the value down the rows in 16.16, each row starts from
// it at pixel `left >> 16` and steps by the triangle's one `x` gradient.
//
// `pair`: the emulator writes an undithered opaque Gouraud texture two pixels
// at a time (`drawPoly3TGEx4i`, `getTextureTransColShadeX32Solid`) and hands
// the pair's colours down in one `int16_t` each, which keeps the first pixel's,
// so the second takes its neighbour's colour. Pairs count from the span's
// first drawn column.
fn pcsx_interp(t: PrimTri, a: vec3<i32>, p: vec2<i32>, pair: bool) -> i32 {
    var v = array<vec3<i32>, 3>(
        vec3<i32>(t.x.x, t.y.x, a.x), vec3<i32>(t.x.y, t.y.y, a.y), vec3<i32>(t.x.z, t.y.z, a.z),
    );
    if (v[0].y > v[1].y) {
        let s = v[0]; v[0] = v[1]; v[1] = s;
    }
    if (v[0].y > v[2].y) {
        let s = v[0]; v[0] = v[2]; v[2] = s;
    }
    if (v[1].y > v[2].y) {
        let s = v[1]; v[1] = v[2]; v[2] = s;
    }
    let height = v[2].y - v[0].y;
    if (height == 0) {
        return a.x;
    }
    let temp = ((v[1].y - v[0].y) << 16u) / height;
    var longest = temp * (v[2].x - v[0].x) + ((v[0].x - v[1].x) << 16u);
    var top = v[0];
    var bottom = v[2];
    if (longest < 0) {
        longest = min(longest, -0x1000);
    } else {
        longest = max(longest, 0x1000);
        if (p.y < v[1].y) {
            bottom = v[1];
        } else {
            top = v[1];
        }
    }
    let h = max(bottom.y - top.y, 1);
    let row = p.y - top.y;
    let left = (top.x << 16u) + (((bottom.x - top.x) << 16u) / h) * row;
    let start = (top.z << 16u) + (((bottom.z - top.z) << 16u) / h) * row;
    let step = shl10_div(temp * ((v[2].z - v[0].z) << 6u) + ((v[0].z - v[1].z) << 22u), longest);
    var column = p.x - (left >> 16u);
    if (pair) {
        let first = max(left >> 16u, 0) - (left >> 16u);
        column = first + ((column - first) & ~1);
    }
    return (start + step * column) >> 16u;
}

// The row `y` of a triangle in that emulator's walk: the pixel its left edge
// opens the span at and the one its right edge closes it before, the closing
// pixel left of the opening one where the triangle has no such row
// (`setupSectionsFlatTextured3`, its edges stepped by truncated quotients).
fn pcsx_tri_span(t: PrimTri, y: i32) -> vec2<i32> {
    let none = vec2<i32>(0, -1);
    var v = array<vec2<i32>, 3>(
        vec2<i32>(t.x.x, t.y.x), vec2<i32>(t.x.y, t.y.y), vec2<i32>(t.x.z, t.y.z),
    );
    if (v[0].y > v[1].y) {
        let s = v[0]; v[0] = v[1]; v[1] = s;
    }
    if (v[0].y > v[2].y) {
        let s = v[0]; v[0] = v[2]; v[2] = s;
    }
    if (v[1].y > v[2].y) {
        let s = v[1]; v[1] = v[2]; v[2] = s;
    }
    let height = v[2].y - v[0].y;
    if (height == 0 || y < v[0].y || y >= v[2].y) {
        return none;
    }
    let temp = ((v[1].y - v[0].y) << 16u) / height;
    let longest = temp * (v[2].x - v[0].x) + ((v[0].x - v[1].x) << 16u);
    if (longest == 0) {
        return none;
    }
    var top = v[0];
    var bottom = v[1];
    if (y >= v[1].y) {
        top = v[1];
        bottom = v[2];
    }
    let bent = ((top.x << 16u) + (((bottom.x - top.x) << 16u) / max(bottom.y - top.y, 1)) * (y - top.y)) >> 16u;
    let long = ((v[0].x << 16u) + (((v[2].x - v[0].x) << 16u) / height) * (y - v[0].y)) >> 16u;
    return select(vec2<i32>(bent, long), vec2<i32>(long, bent), longest < 0);
}

// Whether `drawPoly3TEx4` / `drawPoly3TEx8` paint pixel `p` of an opaque flat
// triangle (`drawPoly3TD`, a direct-colour page, has no such row). Their fast loop takes the closing pixel off a span only
// where that leaves one (`if (xmax > xmin) xmax--`), so a row whose edges meet
// in one pixel still paints it: a body's edge-on slivers show as hairlines that
// no coverage rule of a sample point draws.
fn pcsx_tri_covers(t: PrimTri, p: vec2<i32>) -> bool {
    let s = pcsx_tri_span(t, p.y);
    return p.x >= s.x && s.y >= s.x && p.x < max(s.y, s.x + 1);
}

// Whether a cued `FT3` leaf drops the packet for lying past the left edge of the
// frame, which stands at `left`: every `SX <= 0` (kind 16, `jal 0x80044798` at
// `0x80044D80`; `bgtz` at `0x8004483C..0x80044854`), so a corner on column `0`
// counts as off it, and an edge-on packet there would else paint the column
// (`pcsx_tri_covers`). The other three edges leave no pixel to a packet past
// them. The caller asks it of a cued draw alone (`cued_leaf_packet`): at cue weight
// `0` the dispatcher takes bank 0 (`beq zero,a2` at `0x80043494`), whose leaf
// (`0x800438B8`) makes no such test.
fn tri_past_left_edge(qx: vec4<f32>, left: f32) -> bool {
    return all(qx.xyz <= vec3<f32>(left));
}

// Whether the walk fills pixel `p` of any other packet drawn as triangles: a
// span ends before its closing pixel, and a row with none is empty. A quad is
// its halves `(v0, v1, v2)` and `(v1, v2, v3)`.
fn pcsx_prim_covers(qx: vec4<f32>, qy: vec4<f32>, n: u32, p: vec2<i32>) -> bool {
    let x = vec4<i32>(qx);
    let y = vec4<i32>(qy);
    let a = pcsx_tri_span(PrimTri(x.xyz, y.xyz), p.y);
    if (p.x >= a.x && p.x < a.y) {
        return true;
    }
    if (n < 4u) {
        return false;
    }
    let b = pcsx_tri_span(PrimTri(x.yzw, y.yzw), p.y);
    return p.x >= b.x && p.x < b.y;
}

// Where corner `k` of a split quad (or a triangle, its last corner given twice)
// stands so that each half's host triangle holds the whole packet: the lone corners `v0` and `v3` together off the packet's box,
// the two the halves share far out along its sides. The host then offers every
// pixel once per half, and the fragment keeps those its own half's walk fills
// (`winding_dropped`). A margin past the outline cannot do that: a folded quad's
// outside is the inside of one half, and a sliver's edges run together faster
// than any margin parts them. The first half is wound as the packet is and the
// second the other way (`packet_facing`).
fn pcsx_half_corner(qx: vec4<f32>, qy: vec4<f32>, k: i32) -> vec2<f32> {
    // A vertex knows its corner by its place, so a corner standing on another is
    // that one, and `v0` on a shared corner stands in for it: the first half has
    // no area then.
    var j = k;
    for (var i = k - 1; i >= 0; i = i - 1) {
        if (qx[i] == qx[k] && qy[i] == qy[k]) {
            j = i;
        }
    }
    if (j == 0 && qx.x == qx.y && qy.x == qy.y) {
        j = 1;
    } else if (j == 0 && qx.x == qx.z && qy.x == qy.z) {
        j = 2;
    }
    var turn = (qx.y - qx.x) * (qy.z - qy.x) - (qx.z - qx.x) * (qy.y - qy.x);
    if (turn == 0.0) {
        turn = (qx.w - qx.y) * (qy.z - qy.y) - (qx.z - qx.y) * (qy.w - qy.y);
    }
    if (turn < 0.0 && (j == 1 || j == 2)) {
        j = 3 - j;
    }
    // The box a pixel wider than the packet, kept near the largest stage.
    let far = vec2<f32>(656.0, 528.0);
    let near = vec2<f32>(-16.0);
    let lo = clamp(
        vec2<f32>(min(min(qx.x, qx.y), min(qx.z, qx.w)), min(min(qy.x, qy.y), min(qy.z, qy.w))) - vec2<f32>(1.0),
        near, far,
    );
    let hi = clamp(
        vec2<f32>(max(max(qx.x, qx.y), max(qx.z, qx.w)), max(max(qy.x, qy.y), max(qy.z, qy.w))) + vec2<f32>(2.0),
        near, far,
    );
    if (j == 1) {
        return vec2<f32>(2.0 * hi.x - lo.x, lo.y);
    }
    if (j == 2) {
        return vec2<f32>(lo.x, 2.0 * hi.y - lo.y);
    }
    return lo;
}

// Which of its quad's four corners a vertex is; `-1` for none.
fn quad_corner_slot(p: vec3<f32>, c0: vec3<f32>, c1: vec3<f32>, c2: vec3<f32>, c3: vec3<f32>) -> i32 {
    if all(p == c0) {
        return 0;
    }
    if all(p == c1) {
        return 1;
    }
    if all(p == c2) {
        return 2;
    }
    if all(p == c3) {
        return 3;
    }
    return -1;
}

// Whether the walk of triangle `t` fills pixel `p`.
fn tri_span_has(t: PrimTri, p: vec2<i32>) -> bool {
    let s = pcsx_tri_span(t, p.y);
    return p.x >= s.x && p.x < s.y;
}

// How far past its outline a primitive's corner `k` stands, in stage pixels, so
// that the host's rasteriser offers every pixel that emulator's walk may fill
// and the fragment keeps the ones it does. The walk steps an edge by a truncated
// quotient: where the exact edge passes through a whole pixel the stepped one
// sits a hair to its left, and the span opens a pixel sooner. The margin is two
// of a host rasteriser's 1/256 steps, one past `PCSX_SPAN_EPS`.
const PCSX_EDGE_MARGIN: f32 = 1.0 / 128.0;
// The sharpest apex widened in full, as the squared angle between its edges: a
// column's width in a stage and a half. Its corner moves 8 pixels.
const PCSX_MARGIN_MIN_TURN: f32 = 4.0e-6;

// Whether two corners of a quad stand in one place, which leaves it one
// triangle and no cut.
fn quad_corners_meet(q: array<vec2<f32>, 4>) -> bool {
    return all(q[0] == q[1]) || all(q[0] == q[2]) || all(q[0] == q[3])
        || all(q[1] == q[2]) || all(q[1] == q[3]) || all(q[2] == q[3]);
}
fn pcsx_edge_margin(qx: vec4<f32>, qy: vec4<f32>, n: u32, k: i32) -> vec2<f32> {
    let q = array<vec2<f32>, 4>(
        vec2<f32>(qx.x, qy.x), vec2<f32>(qx.y, qy.y), vec2<f32>(qx.z, qy.z), vec2<f32>(qx.w, qy.w),
    );
    // The outline's order: `0 1 2`, or a quad's `0 1 3 2`.
    var next = array<i32, 4>(1, 2, 0, 0);
    var prev = array<i32, 4>(2, 0, 1, 0);
    if (n >= 4u) {
        next = array<i32, 4>(1, 3, 0, 2);
        prev = array<i32, 4>(2, 0, 3, 1);
    }
    var area = 0.0;
    var i = 0;
    for (var s = 0u; s < min(n, 4u); s = s + 1u) {
        let j = next[i];
        area = area + q[i].x * q[j].y - q[j].x * q[i].y;
        i = j;
    }
    if (area == 0.0) {
        return vec2<f32>(0.0);
    }
    // A corner another corner stands on (a fan's apex, written twice by the
    // ring builder `FUN_80028158`) is one corner of the outline: its edges run
    // to the nearest corners that stand elsewhere. Both copies then stand a hair
    // out along the same two edges, whichever of them the vertex stage's
    // position match names (`quad_corner_slot` takes the first).
    var p = prev[k];
    var nx = next[k];
    for (var s = 0u; s < 2u; s = s + 1u) {
        if (all(q[p] == q[k])) {
            p = prev[p];
        }
        if (all(q[nx] == q[k])) {
            nx = next[nx];
        }
    }
    let a = q[k] - q[p];
    let b = q[nx] - q[k];
    let side = sign(area);
    var na = vec2<f32>(a.y, -a.x) * side;
    var nb = vec2<f32>(b.y, -b.x) * side;
    if (all(a == vec2<f32>(0.0))) {
        na = nb;
    } else if (all(b == vec2<f32>(0.0))) {
        nb = na;
    }
    if (all(na == vec2<f32>(0.0))) {
        return vec2<f32>(0.0);
    }
    na = normalize(na);
    nb = normalize(nb);
    // The point the margin away from both edges, held within half a pixel.
    let turn = 1.0 + dot(na, nb);
    let cut_corner = k == 1 || k == 2 || quad_corners_meet(q);
    if (n < 4u || turn >= 0.0005 || cut_corner || quad_folded(qx, qy, n)) {
        return (na + nb) * PCSX_EDGE_MARGIN / max(turn, 0.0005);
    }
    // Held there, a ray's apex left its edges unwidened, and the host skipped the
    // pixels the stepped edge adds along them: it moves the whole way. Four kinds
    // of corner stay held. The two a quad's halves share carry the cut between
    // the halves with them. The outline's outside is the inside of one half of a
    // folded quad. And a triangle's colours are read back off the host's plane
    // (`prim_corner_bytes`), a step off once its tip moves that far, where a
    // quad has its packet's (`split_quad_colour`). The fourth is a quad closed to
    // a triangle, two corners in one place. A battle frame's halves need no
    // margin (`pcsx_half_corner`). `dot(s, s)` is `2 * turn`
    // without the cancellation near-opposite normals bring.
    let s = na + nb;
    return s * 2.0 * PCSX_EDGE_MARGIN / max(dot(s, s), PCSX_MARGIN_MIN_TURN);
}

// The sample point of a fragment in the packet's own coordinates: the stage
// pixel, or the PCSX-Redux rule's span point a hair under one column right
// (`psx_native_centre_rule`).
fn prim_host_point(frag: vec2<f32>, z: f32) -> vec2<f32> {
    let p = floor(frag);
    return vec2<f32>(p.x + select(0.0, 1.0 - PCSX_SPAN_EPS, z > 2.5), p.y);
}

// The texel rule `z` a colour is interpolated under: 4 for PCSX-Redux's
// undithered opaque Gouraud texture, which colours pixel pairs (`pcsx_interp`).
fn prim_colour_rule(z: f32, paired: bool) -> f32 {
    return select(z, 4.0, z > 2.5 && paired);
}

fn prim_interp(t: PrimTri, a: vec3<i32>, frag: vec2<f32>, z: f32) -> i32 {
    let p = vec2<i32>(floor(frag));
    if (z > 2.5) {
        return pcsx_interp(t, a, p, z > 3.5);
    }
    return gpu_interp(t, a, p);
}

// A packet colour across its primitive, in whole bytes; `psx_packet_colour`
// of the host's value for a primitive with no corner record.
fn prim_colour(
    c: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>,
    qx: vec4<f32>, qy: vec4<f32>, n: u32, frag: vec2<f32>, z: f32, drawn: u32,
) -> vec3<f32> {
    if (n < 3u || z < 1.5) {
        return psx_packet_colour(c, z);
    }
    let t = prim_tri_walked(qx, qy, n, prim_host_point(frag, z), vec2<i32>(floor(frag)), drawn != DRAWN_AT_PACKET);
    return prim_colour_on(t, c, dx, dy, qx, qy, n, frag, z, drawn);
}

// The fragment's packet colour as the PCSX-Redux instrument's walk steps it,
// before the clamp to a byte. A gradient is stepped from the span's own left
// edge, so at a sliver's end a channel can run past its corner's value, below
// zero or above 255. The console saturates it; that emulator does not
// (`pcsx_wrapped`).
var<private> prim_raw: vec3<i32> = vec3<i32>(0);

// The channels whose stepped colour left a byte's range.
fn prim_raw_outside() -> vec3<bool> {
    return prim_raw != clamp(prim_raw, vec3<i32>(0), vec3<i32>(255));
}

// `prim_colour` with the packet's triangle named.
fn prim_colour_on(
    t: PrimTri, c: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>,
    qx: vec4<f32>, qy: vec4<f32>, n: u32, frag: vec2<f32>, z: f32, drawn: u32,
) -> vec3<f32> {
    let host = prim_host_point(frag, z);
    let at = prim_drawn_at(t, qx, qy, n, drawn);
    var out = vec3<f32>(0.0);
    for (var i = 0; i < 3; i = i + 1) {
        let a = prim_corner_bytes(at, c[i], dx[i], dy[i], host);
        prim_raw[i] = prim_interp(t, a, frag, z);
        out[i] = f32(clamp(prim_raw[i], 0, 255));
    }
    return out;
}

// How far short of a whole stage pixel the PCSX-Redux span sample sits
// (`psx_native_centre_rule`), in stage pixels: far below any edge's
// fixed-point step and far above the float error of a snapped corner.
const PCSX_SPAN_EPS: f32 = 1.0 / 256.0;

// The packet colour a pixel's arithmetic reads, in whole bytes. The GPU's
// colour interpolators start from the vertex value plus one half, as its UV
// interpolators do, and the pixel takes the integer part: the interpolated
// byte rounded. PCSX-Redux's software GPU (`z > 2.5`) starts from the vertex
// value itself and truncates (`cR1 >> 16`). Identity off PSX mode, and on a
// flat packet, whose colour is whole already.
// `PSX_COLOUR_TIE` settles a value the interpolation should land on exactly.
const PSX_COLOUR_TIE: f32 = 0.00390625;
fn psx_packet_colour(c: vec3<f32>, z: f32) -> vec3<f32> {
    if (z < 0.5) {
        return c;
    }
    let bias = select(0.5, 0.0, z > 2.5);
    return clamp(floor(c + vec3<f32>(bias + PSX_COLOUR_TIE)), vec3<f32>(0.0), vec3<f32>(255.0));
}

// Which side of the chord `a -> b` corner `c` falls on, as
// `SoftRenderer::setupSectionsFlatTextured4` tests it: negative means `c` is
// to the chord's right. In 16.16 with the quotient truncated first, so a corner
// that stands on the chord falls to its right wherever the quotient is inexact.
fn quad_side(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>) -> i32 {
    var h = i32(b.y) - i32(a.y);
    if h == 0 {
        h = 1;
    }
    return (((i32(c.y) - i32(a.y)) << 16u) / h) * (i32(b.x) - i32(a.x)) + ((i32(a.x) - i32(c.x)) << 16u);
}

// A chain of up to four corners at row `y`, in 16.16: `x`, `u`, `v`, each
// edge stepped from its own top corner by a truncated per-row quotient
// (`leftSectionFlatTextured4` / `rightSectionFlatTextured4`).
fn quad_chain_at(chain: array<vec3<f32>, 4>, uvs: array<vec2<f32>, 4>, n: i32, y: i32) -> vec3<i32> {
    for (var i = 0; i < n - 1; i = i + 1) {
        let a = chain[i];
        let b = chain[i + 1];
        let ya = i32(a.y);
        let h = i32(b.y) - ya;
        if y < i32(b.y) && h > 0 {
            let top = vec3<i32>(i32(a.x), vec2<i32>(uvs[i])) << vec3<u32>(16u);
            let end = vec3<i32>(i32(b.x), vec2<i32>(uvs[i + 1])) << vec3<u32>(16u);
            return top + ((end - top) / h) * (y - ya);
        }
    }
    return vec3<i32>(i32(chain[n - 1].x), vec2<i32>(uvs[n - 1])) << vec3<u32>(16u);
}

// PCSX-Redux's software GPU (`PsxTexelRule::PcsxRedux`) draws a textured quad
// whole where the console draws two triangles: `drawPoly4TEx*` walks the
// outline's left and right chains (`setupSectionsFlatTextured4`) and steps U and
// V linearly along each row between them, so a quad whose corners do not lie on
// one UV plane maps its texture differently. An instrument, so the score
// measures the engine and not that emulator's rasteriser.
//
// The chains, top corner first, each corner's `z` its index in the packet
// (`0..=3`); `nl` / `nr` corners on each.
struct QuadChains {
    left: array<vec3<f32>, 4>,
    right: array<vec3<f32>, 4>,
    nl: i32,
    nr: i32,
};

fn quad_walk_chains(qx: vec4<f32>, qy: vec4<f32>) -> QuadChains {
    // The call's corner order (`v0, v1, v3, v2`) and its exchange sort by row.
    var v = array<vec3<f32>, 4>(
        vec3<f32>(qx.x, qy.x, 0.0),
        vec3<f32>(qx.y, qy.y, 1.0),
        vec3<f32>(qx.w, qy.w, 3.0),
        vec3<f32>(qx.z, qy.z, 2.0),
    );
    let order = array<vec2<i32>, 6>(
        vec2<i32>(0, 1), vec2<i32>(0, 2), vec2<i32>(0, 3),
        vec2<i32>(1, 2), vec2<i32>(1, 3), vec2<i32>(2, 3),
    );
    for (var i = 0; i < 6; i = i + 1) {
        let o = order[i];
        if v[o.x].y > v[o.y].y {
            let t = v[o.x];
            v[o.x] = v[o.y];
            v[o.y] = t;
        }
    }
    let v1 = v[0];
    let v2 = v[1];
    let v3 = v[2];
    let v4 = v[3];
    var left = array<vec3<f32>, 4>(v1, v4, v4, v4);
    var right = array<vec3<f32>, 4>(v1, v4, v4, v4);
    var nl = 2;
    var nr = 2;
    if quad_side(v1, v4, v2) < 0 {
        if quad_side(v1, v4, v3) < 0 {
            if quad_side(v1, v3, v2) >= 0 {
                right = array<vec3<f32>, 4>(v1, v3, v4, v4);
                nr = 3;
            } else if quad_side(v2, v4, v3) >= 0 {
                right = array<vec3<f32>, 4>(v1, v2, v4, v4);
                nr = 3;
            } else {
                right = array<vec3<f32>, 4>(v1, v2, v3, v4);
                nr = 4;
            }
        } else {
            left = array<vec3<f32>, 4>(v1, v3, v4, v4);
            right = array<vec3<f32>, 4>(v1, v2, v4, v4);
            nl = 3;
            nr = 3;
        }
    } else if quad_side(v1, v4, v3) < 0 {
        left = array<vec3<f32>, 4>(v1, v2, v4, v4);
        right = array<vec3<f32>, 4>(v1, v3, v4, v4);
        nl = 3;
        nr = 3;
    } else if quad_side(v1, v3, v2) < 0 {
        left = array<vec3<f32>, 4>(v1, v3, v4, v4);
        nl = 3;
    } else if quad_side(v2, v4, v3) < 0 {
        left = array<vec3<f32>, 4>(v1, v2, v4, v4);
        nl = 3;
    } else {
        left = array<vec3<f32>, 4>(v1, v2, v3, v4);
        nl = 4;
    }
    return QuadChains(left, right, nl, nr);
}

// The packet corner a quad's corner `k` stands in for, so the two triangles
// cover what the walk fills. The console's triangles `[0,1,2]` / `[1,3,2]` cover
// the outline `0 -> 1 -> 3 -> 2`; the walk fills the polygon its chains bound
// (top corner, down the right chain, bottom corner, up the left). The two are
// one shape unless the outline twists: a quad whose corners the GTE's `SX` /
// `SY` clamp folded (the far backdrop panel of
// `balden_devil_pump_pre_multi_cutter`, two corners at `(-1024, -146)` and
// `(1023, 147)`), where the walk fills the corners' hull and the console's
// triangles overlap. There the triangles take the walk's outline, wound as the
// packet's first triangle is. `k` itself when nothing changes, and for any
// outline that does not cross itself: the walk of a simple but bent quad is
// not two triangles of its corners, and the split stands nearer it.
fn quad_walk_outline_corner(k: i32, qx: vec4<f32>, qy: vec4<f32>) -> i32 {
    let q = array<vec2<f32>, 4>(
        vec2<f32>(qx.x, qy.x),
        vec2<f32>(qx.y, qy.y),
        vec2<f32>(qx.z, qy.z),
        vec2<f32>(qx.w, qy.w),
    );
    // The outline `0 -> 1 -> 3 -> 2` crosses itself when edge `0-1` meets
    // edge `3-2`, or edge `1-3` meets edge `2-0`.
    if !quad_edges_cross(q[0], q[1], q[3], q[2]) && !quad_edges_cross(q[1], q[3], q[2], q[0]) {
        return k;
    }
    let ch = quad_walk_chains(qx, qy);
    var o = array<i32, 4>(0, 0, 0, 0);
    var n = 0;
    for (var i = 0; i < ch.nr - 1; i = i + 1) {
        o[n] = i32(ch.right[i].z);
        n = n + 1;
    }
    for (var i = ch.nl - 1; i > 0; i = i - 1) {
        o[n] = i32(ch.left[i].z);
        n = n + 1;
    }
    // Rotate corner 0 to the front; the console's outline, either way round,
    // is `0 1 3 2` or `0 2 3 1`.
    var r = 0;
    for (var i = 0; i < 4; i = i + 1) {
        if o[i] == 0 {
            r = i;
        }
    }
    let a = o[r];
    let b = o[(r + 1) % 4];
    let c = o[(r + 2) % 4];
    let d = o[(r + 3) % 4];
    if c == 3 && ((b == 1 && d == 2) || (b == 2 && d == 1)) {
        return k;
    }
    // Slots `0 1 3 2` take the outline in order; reversed when the first
    // triangle would turn the other way from the packet's `[0,1,2]`.
    var s = array<i32, 4>(a, b, d, c);
    let p = array<vec2<f32>, 4>(
        vec2<f32>(qx.x, qy.x),
        vec2<f32>(qx.y, qy.y),
        vec2<f32>(qx.z, qy.z),
        vec2<f32>(qx.w, qy.w),
    );
    let want = quad_turn(p[0], p[1], p[2]);
    if quad_turn(p[s[0]], p[s[1]], p[s[2]]) * want < 0.0 {
        s = array<i32, 4>(a, d, b, c);
    }
    return s[k];
}

// A walk-ground cell's stand-in corners. A twisted cell takes the outline
// (`quad_walk_outline_corner`). One that is simple but bent, a corner inside
// the triangle of the other three, the walk fills as that triangle: its chains
// pass the bent corner by, where the two halves stop at it. `map01`'s near
// hill in the Genesis Tree's revival foots on such a cell. The first half's
// three slots take the triangle, wound as the two halves are between them (a
// field pass drops a half that turns away), and the fourth repeats a corner, so
// the second half has no area.
fn ground_cell_walk_corners(qx: vec4<f32>, qy: vec4<f32>) -> vec4<i32> {
    let ch = quad_walk_chains(qx, qy);
    if ch.nl + ch.nr == 5 {
        var mid = i32(ch.left[1].z);
        if ch.nr == 3 {
            mid = i32(ch.right[1].z);
        }
        let top = i32(ch.left[0].z);
        let bottom = i32(ch.left[ch.nl - 1].z);
        let halves = quad_turn(vec2<f32>(qx.x, qy.x), vec2<f32>(qx.y, qy.y), vec2<f32>(qx.z, qy.z))
            + quad_turn(vec2<f32>(qx.y, qy.y), vec2<f32>(qx.w, qy.w), vec2<f32>(qx.z, qy.z));
        let hull = quad_turn(
            vec2<f32>(qx[top], qy[top]), vec2<f32>(qx[mid], qy[mid]), vec2<f32>(qx[bottom], qy[bottom]),
        );
        if hull * halves < 0.0 {
            return vec4<i32>(bottom, mid, top, mid);
        }
        return vec4<i32>(top, mid, bottom, mid);
    }
    return vec4<i32>(
        quad_walk_outline_corner(0, qx, qy), quad_walk_outline_corner(1, qx, qy),
        quad_walk_outline_corner(2, qx, qy), quad_walk_outline_corner(3, qx, qy),
    );
}

// Whether a ground cell is drawn by its first half alone
// (`ground_cell_walk_corners`).
fn ground_cell_bent(qx: vec4<f32>, qy: vec4<f32>) -> bool {
    let ch = quad_walk_chains(qx, qy);
    return ch.nl + ch.nr == 5;
}

// Twice the signed area of the screen triangle `a, b, c`.
fn quad_turn(a: vec2<f32>, b: vec2<f32>, c: vec2<f32>) -> f32 {
    return (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
}

// Whether segments `a-b` and `c-d` cross at a point inside both.
fn quad_edges_cross(a: vec2<f32>, b: vec2<f32>, c: vec2<f32>, d: vec2<f32>) -> bool {
    return quad_turn(a, b, c) * quad_turn(a, b, d) < 0.0
        && quad_turn(c, d, a) * quad_turn(c, d, b) < 0.0;
}

fn quad_walk_uv(p: vec2<f32>, qx: vec4<f32>, qy: vec4<f32>, qu: vec4<f32>, qv: vec4<f32>) -> vec2<f32> {
    return quad_walk_page_uv(p, qx, qy, qu, qv, 0u);
}

// `quad_walk_uv` of a packet on page `tsb`. The walk's 8-bit loops
// (`drawPoly4TEx8`, `drawPoly4TEx8_S`) read the pixel an odd span ends on from
// the `V` of the one after it (`posY + difY` beside the bare `posX`), so a sky
// panel's last column takes the next texel row wherever `V` is about to turn.
// The 4-bit and direct-colour loops have no such step.
fn quad_walk_page_uv(
    p: vec2<f32>, qx: vec4<f32>, qy: vec4<f32>, qu: vec4<f32>, qv: vec4<f32>, tsb: u32,
) -> vec2<f32> {
    let ch = quad_walk_chains(qx, qy);
    let left = ch.left;
    let right = ch.right;
    let nl = ch.nl;
    let nr = ch.nr;
    var left_uv: array<vec2<f32>, 4>;
    var right_uv: array<vec2<f32>, 4>;
    for (var i = 0; i < 4; i = i + 1) {
        let li = i32(left[i].z);
        let ri = i32(right[i].z);
        left_uv[i] = vec2<f32>(qu[li], qv[li]);
        right_uv[i] = vec2<f32>(qu[ri], qv[ri]);
    }
    let l = quad_chain_at(left, left_uv, nl, i32(p.y));
    let r = quad_chain_at(right, right_uv, nr, i32(p.y));
    let xa = l.x >> 16u;
    let num = max((r.x >> 16u) - xa, 1);
    let step = (r.yz - l.yz) / num;
    var pos = l.yz + step * (i32(p.x) - xa);
    if ((tsb >> 7u) & 3u) == 1u && pcsx_span_odd_pixel(vec2<i32>(xa, r.x >> 16u), i32(p.x)) {
        pos.y = pos.y + step.y;
    }
    let at = pos >> vec2<u32>(16u);
    return vec2<f32>(at & vec2<i32>(255)) + vec2<f32>(0.5);
}

// The walk's row `y`: the pixel its left chain opens the span at and the one
// its right chain closes it before.
fn quad_walk_span(qx: vec4<f32>, qy: vec4<f32>, y: i32) -> vec2<i32> {
    let ch = quad_walk_chains(qx, qy);
    var none: array<vec2<f32>, 4>;
    let l = quad_chain_at(ch.left, none, ch.nl, y);
    let r = quad_chain_at(ch.right, none, ch.nr, y);
    return vec2<i32>(l.x >> 16u, r.x >> 16u);
}

// Whether the walk fills pixel `p` of its row: the rows from the top corner's
// (`m_yMin`) to the one above the bottom corner's, where the chains meet.
fn quad_walk_covers(p: vec2<f32>, qx: vec4<f32>, qy: vec4<f32>) -> bool {
    if (p.y < min(min(qy.x, qy.y), min(qy.z, qy.w))) {
        return false;
    }
    let s = quad_walk_span(qx, qy, i32(p.y));
    return i32(p.x) >= s.x && i32(p.x) < s.y;
}

// Whether column `x` is the pixel a flat span ends on alone: the flat textured
// loops draw two pixels at a time and, where the drawn width is odd, the last by
// itself (`if (j == xmax)`).
fn pcsx_span_odd_pixel(s: vec2<i32>, x: i32) -> bool {
    let first = max(s.x, 0);
    let last = min(s.y - 1, 319);
    return x == last && ((last - first) & 1) == 0;
}

// The foreground, in 5-bit steps, that single pixel blends
// (`getTextureTransColShade`), as does every pixel of an undithered Gouraud
// polygon (`getTextureTransColShadeX`, the same arithmetic): `t5` its texel,
// `k` the packet colour over `128`.
// The routine leaves green and blue in their places in the word, so its mode-3
// shift and its mode-2 subtraction keep fractions the red channel, at bit 0, and
// the pair routine drop; its mode 0 halves the texel ahead of the modulate.
fn pcsx_odd_pixel_foreground(t5: vec3<f32>, k: vec3<f32>, mode: u32) -> vec3<f32> {
    let tie = vec3<f32>(0.001);
    if (mode == 0u) {
        return floor(floor(t5 / 2.0) * k + tie);
    }
    if (mode == 2u) {
        // Green sits five bits up the word and blue ten.
        let unit = vec3<f32>(1.0, 32.0, 1024.0);
        let v = floor(t5 * unit * k + tie) / unit;
        return vec3<f32>(floor(t5.r * k.r + 0.001), ceil(v.g), ceil(v.b));
    }
    if (mode == 3u) {
        let v = floor(t5 * k / 4.0 + tie / 4.0);
        return vec3<f32>(floor(floor(t5.r / 4.0) * k.r + 0.001), v.g, v.b);
    }
    return floor(t5 * k + tie);
}
"#;
