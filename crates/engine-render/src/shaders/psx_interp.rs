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

// The whole-byte values at the triangle's corners of a varying that reads `a`
// at `host` and steps by `dx` / `dy` per stage pixel.
fn prim_corner_bytes(t: PrimTri, a: f32, dx: f32, dy: f32, host: vec2<f32>) -> vec3<i32> {
    let v = a + dx * (vec3<f32>(t.x) - host.x) + dy * (vec3<f32>(t.y) - host.y);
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

// `(n << 10) / d` truncated toward zero, the numerator past 32 bits.
fn shl10_div(n: i32, d: i32) -> i32 {
    let q = n / d;
    let r = (n % d) * 32;
    let s = (r % d) * 32;
    return q * 1024 + (r / d) * 32 + s / d;
}

// PCSX-Redux's software GPU at pixel `p` (`setupSectionsFlatTextured3` /
// `setupSectionsShadeTextured3` and their row loops, `src/gpu/soft/soft.cc`):
// the left edge carries the value down the rows in 16.16, each row starts from
// it at pixel `left >> 16` and steps by the triangle's one `x` gradient.
fn pcsx_interp(t: PrimTri, a: vec3<i32>, p: vec2<i32>) -> i32 {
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
    return (start + step * (p.x - (left >> 16u))) >> 16u;
}

// The sample point of a fragment in the packet's own coordinates: the stage
// pixel, or the PCSX-Redux rule's span point a hair under one column right
// (`psx_native_centre_rule`).
fn prim_host_point(frag: vec2<f32>, z: f32) -> vec2<f32> {
    let p = floor(frag);
    return vec2<f32>(p.x + select(0.0, 1.0 - PCSX_SPAN_EPS, z > 2.5), p.y);
}

fn prim_interp(t: PrimTri, a: vec3<i32>, frag: vec2<f32>, z: f32) -> i32 {
    let p = vec2<i32>(floor(frag));
    if (z > 2.5) {
        return pcsx_interp(t, a, p);
    }
    return gpu_interp(t, a, p);
}

// A packet colour across its primitive, in whole bytes; `psx_packet_colour`
// of the host's value for a primitive with no corner record.
fn prim_colour(
    c: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>,
    qx: vec4<f32>, qy: vec4<f32>, n: u32, frag: vec2<f32>, z: f32,
) -> vec3<f32> {
    if (n < 3u || z < 1.5) {
        return psx_packet_colour(c, z);
    }
    let host = prim_host_point(frag, z);
    let t = prim_tri_at(qx, qy, n, host);
    var out = vec3<f32>(0.0);
    for (var i = 0; i < 3; i = i + 1) {
        let a = prim_corner_bytes(t, c[i], dx[i], dy[i], host);
        out[i] = f32(clamp(prim_interp(t, a, frag, z), 0, 255));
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
// to the chord's right.
fn quad_side(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>) -> f32 {
    var h = b.y - a.y;
    if h == 0.0 {
        h = 1.0;
    }
    return (c.y - a.y) / h * (b.x - a.x) + (a.x - c.x);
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
    if quad_side(v1, v4, v2) < 0.0 {
        if quad_side(v1, v4, v3) < 0.0 {
            if quad_side(v1, v3, v2) >= 0.0 {
                right = array<vec3<f32>, 4>(v1, v3, v4, v4);
                nr = 3;
            } else if quad_side(v2, v4, v3) >= 0.0 {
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
    } else if quad_side(v1, v4, v3) < 0.0 {
        left = array<vec3<f32>, 4>(v1, v2, v4, v4);
        right = array<vec3<f32>, 4>(v1, v3, v4, v4);
        nl = 3;
        nr = 3;
    } else if quad_side(v1, v3, v2) < 0.0 {
        left = array<vec3<f32>, 4>(v1, v3, v4, v4);
        nl = 3;
    } else if quad_side(v2, v4, v3) < 0.0 {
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
    let at = (l.yz + step * (i32(p.x) - xa)) >> vec2<u32>(16u);
    return vec2<f32>(at & vec2<i32>(255)) + vec2<f32>(0.5);
}

// Whether the walk fills pixel `p` of its row: from the left chain to the pixel
// before the right one.
fn quad_walk_covers(p: vec2<f32>, qx: vec4<f32>, qy: vec4<f32>) -> bool {
    let ch = quad_walk_chains(qx, qy);
    var none: array<vec2<f32>, 4>;
    let l = quad_chain_at(ch.left, none, ch.nl, i32(p.y));
    let r = quad_chain_at(ch.right, none, ch.nr, i32(p.y));
    return i32(p.x) >= (l.x >> 16u) && i32(p.x) < (r.x >> 16u);
}
"#;
