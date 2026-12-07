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
"#;
