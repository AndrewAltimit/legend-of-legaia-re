//! The texture-filter enhancement: how a VRAM-textured fragment takes its
//! texel. Retail's GPU reads one texel, nearest the UV; the opt-in filters
//! (`legaia_render_kernels::texture_filter::TextureFilter`) read the
//! fragment's neighbourhood through the CLUT and blend it. Appended to
//! [`super::VRAM_MESH_SHADER_SRC`], whose `MeshUniforms`, `fetch_vram_word`
//! and `vram_texel_word` it reads.

/// The filter's WGSL, as a literal `concat!` can take (the VRAM-mesh source
/// ends with it): its `sample_prim_texel` is the one call the textured entries (`fs_main`, the blend pass, the SSAO
/// pre-pass) take their texel through.
///
/// **Nearest** (mode 0, the retail rule) is the word `fetch_vram_word` reads
/// with the prologue palette law applied - the exact arithmetic the entries
/// ran inline before the filter existed, so the faithful frame is unchanged.
///
/// **Bilinear** and **xBR** never filter VRAM bytes: a texel is a CLUT
/// index, so each tap is resolved through the CLUT to its BGR555 word first,
/// then blended. Every tap stays inside the primitive's own UV rectangle
/// (`prim_uv_limits`), so an atlas neighbour never bleeds in. Each tap has a
/// class - transparent (`0x0000`), opaque, or semi-transparent (STP set on a
/// prim whose STP texels the blend pass draws) - and the fragment takes the
/// class with the most weight, blending only that class's taps: a cutout's
/// edge is the smooth 50% contour of its coverage with no dark fringe from
/// the transparent black, and the opaque pass and the blend pass split the
/// prim on the same contour, so no fragment draws twice or not at all.
macro_rules! texture_filter_wgsl {
    () => {
        r#"
// The draw's texture filter: bits 5..6 of `tex_window.x`, clear of the
// texture window's 5-bit mask (`Renderer::set_texture_filter`).
// 0 = nearest (retail), 1 = bilinear, 2 = xBR.
fn tex_filter_mode() -> u32 {
    return (u.tex_window.x >> 5u) & 3u;
}

// The fragment's texel. `word` is what the entries route on: under the
// nearest rule the decoded VRAM word itself, under a filter a stand-in of
// the winning class (0 transparent, 1 opaque, 0x8001 semi-transparent).
struct PrimTexel {
    word: u32,
    color: vec4<f32>,
};

// Whether the prim's STP texels belong to the blend pass (the opaque pass's
// deferral test, `fs_main`).
fn stp_routes_to_blend(tsb: u32) -> bool {
    return u.flags.y >= 0.5 && ((tsb & 0x8000u) != 0u || u.flags.y >= 1.5);
}

// One tap's class: 0 transparent, 1 opaque, 2 semi-transparent.
fn tap_class(word: u32, stp_routes: bool) -> u32 {
    if word == 0u {
        return 0u;
    }
    if stp_routes && ((word >> 15u) & 1u) == 1u {
        return 2u;
    }
    return 1u;
}

// The texels a primitive's filter taps may read: `lo..=hi` per axis, and
// per axis the period a tiled rectangle wraps over (0 = clamp).
struct UvRect {
    lo: vec2<f32>,
    hi: vec2<f32>,
    wrap: vec2<f32>,
};

// One tap at a whole texel, kept inside the primitive's rectangle `r`
// (wrapped on a tiled axis, clamped otherwise): its CLUT-resolved word, the
// palette law applied.
fn filter_tap_word(t: vec2<f32>, r: UvRect, cba: u32, tsb: u32, palette_on: bool) -> u32 {
    let period = max(r.wrap, vec2<f32>(1.0));
    let wrapped = r.lo + (t - r.lo) - period * floor((t - r.lo) / period);
    let c = select(clamp(t, r.lo, r.hi), wrapped, r.wrap > vec2<f32>(0.0));
    var w = vram_texel_word(u32(c.x) & 0xFFu, u32(c.y) & 0xFFu, cba, tsb);
    if palette_on && palette_law_reaches(cba, tsb) {
        w = palette_law_word(w);
    }
    return w;
}

fn filter_tap_rgb(w: u32) -> vec3<f32> {
    return vec3<f32>(
        f32(w & 0x1Fu),
        f32((w >> 5u) & 0x1Fu),
        f32((w >> 10u) & 0x1Fu),
    ) / 31.0;
}

fn class_word(cls: u32) -> u32 {
    if cls == 0u {
        return 0u;
    }
    if cls == 2u {
        return 0x8001u;
    }
    return 1u;
}

// The UV rectangle of the fragment's primitive, in whole texels, the open
// page when it cannot be read.
//
// The corners' UVs are not on the fragment, but both the UV and the corner
// weights (`prim_bary`, one-hot at each corner) are affine across the
// triangle, so three of their screen gradients give the corner UVs back:
// with live weights `a, b, c` (`c = 1 - a - b`),
// `uv = uv_c + a (uv_a - uv_c) + b (uv_b - uv_c)`. A vertex with no
// primitive record weighs all ones (zero gradients) and reads the open page.
// The far bound is one short of the largest corner UV, the texel the
// rasteriser stops before - DuckStation's UV-limit rule.
//
// An axis whose span is a whole power-of-two tile (`8..=256` texels, from a
// multiple of its size; the span ending on the tile's last texel or one
// past it) is a tiled surface - the ground's repeating cells - and wraps
// over the tile instead, so the blend crosses from one cell into the next
// as the texture was drawn to; a clamp there draws every cell's edge as a
// seam.
fn uv_axis_period(lo: f32, hi: f32) -> f32 {
    for (var k = 3u; k <= 8u; k = k + 1u) {
        let p = f32(1u << k);
        if (hi - lo == p || hi - lo == p - 1.0) && (lo - p * floor(lo / p)) == 0.0 {
            return p;
        }
    }
    return 0.0;
}

fn prim_uv_limits(
    uv: vec2<f32>,
    uv_dx: vec2<f32>,
    uv_dy: vec2<f32>,
    bary: vec4<f32>,
    bary_dx: vec4<f32>,
    bary_dy: vec4<f32>,
) -> UvRect {
    var open: UvRect;
    open.lo = vec2<f32>(0.0);
    open.hi = vec2<f32>(255.0);
    open.wrap = vec2<f32>(0.0);
    var live = array<i32, 4>(0, 0, 0, 0);
    var n = 0;
    for (var i = 0; i < 4; i = i + 1) {
        if bary_dx[i] != 0.0 || bary_dy[i] != 0.0 {
            if n < 4 {
                live[n] = i;
            }
            n = n + 1;
        }
    }
    if n != 3 {
        return open;
    }
    let ia = live[0];
    let ib = live[1];
    let ax = bary_dx[ia];
    let ay = bary_dy[ia];
    let bx = bary_dx[ib];
    let by = bary_dy[ib];
    let det = ax * by - bx * ay;
    if abs(det) < 1e-12 {
        return open;
    }
    let da = (by * uv_dx - bx * uv_dy) / det;
    let db = (ax * uv_dy - ay * uv_dx) / det;
    let uc = uv - bary[ia] * da - bary[ib] * db;
    let ua = uc + da;
    let ub = uc + db;
    let lo = round(min(ua, min(ub, uc)));
    let hi = round(max(ua, max(ub, uc)));
    let ok = all(lo >= vec2<f32>(-1.0)) && all(hi <= vec2<f32>(257.0)) && all(lo <= hi);
    if !ok {
        return open;
    }
    var r: UvRect;
    r.lo = clamp(lo, vec2<f32>(0.0), vec2<f32>(255.0));
    r.hi = clamp(select(hi, hi - 1.0, hi > lo), r.lo, vec2<f32>(255.0));
    r.wrap = vec2<f32>(uv_axis_period(r.lo.x, hi.x), uv_axis_period(r.lo.y, hi.y));
    return r;
}

// Bilinear: the four texels around the sample, each through the CLUT, the
// winning class's taps blended at their renormalised weights.
fn bilinear_prim_texel(p_uv: vec2<f32>, lim: UvRect, cba: u32, tsb: u32, palette_on: bool) -> PrimTexel {
    let stp_routes = stp_routes_to_blend(tsb);
    let p = p_uv - vec2<f32>(0.5);
    let base = floor(p);
    let f = p - base;
    var cw = array<f32, 3>(0.0, 0.0, 0.0);
    var crgb = array<vec3<f32>, 3>(vec3<f32>(0.0), vec3<f32>(0.0), vec3<f32>(0.0));
    for (var k = 0; k < 4; k = k + 1) {
        let o = vec2<f32>(f32(k & 1), f32(k >> 1u));
        let wx = select(1.0 - f.x, f.x, o.x > 0.5);
        let wy = select(1.0 - f.y, f.y, o.y > 0.5);
        let w = wx * wy;
        let word = filter_tap_word(base + o, lim, cba, tsb, palette_on);
        let cls = tap_class(word, stp_routes);
        cw[cls] = cw[cls] + w;
        crgb[cls] = crgb[cls] + filter_tap_rgb(word) * w;
    }
    // Ties go opaque, then semi-transparent, then transparent.
    var cls = 1u;
    if cw[2] > cw[1] {
        cls = 2u;
    }
    if cw[0] > max(cw[1], cw[2]) {
        cls = 0u;
    }
    var out: PrimTexel;
    out.word = class_word(cls);
    if cls == 0u {
        out.color = vec4<f32>(0.0);
    } else {
        out.color = vec4<f32>(crgb[cls] / max(cw[cls], 1e-6), 1.0);
    }
    return out;
}

// xBR's colour distance (Hyllian's YUV weights), with a class change far
// apart from any colour change.
fn xbr_dist(a: u32, b: u32, stp_routes: bool) -> f32 {
    let ca = tap_class(a, stp_routes);
    let cb = tap_class(b, stp_routes);
    let d = filter_tap_rgb(a) - filter_tap_rgb(b);
    let y = abs(0.299 * d.r + 0.587 * d.g + 0.114 * d.b);
    let cu = abs(-0.169 * d.r - 0.331 * d.g + 0.5 * d.b);
    let cv = abs(0.5 * d.r - 0.419 * d.g - 0.081 * d.b);
    return 48.0 * y + 7.0 * cu + 6.0 * cv + select(0.0, 64.0, ca != cb);
}

// xBR (level 1), per fragment: the texel under the sample keeps its colour
// except in the quarter toward the nearest corner, where an edge running
// across that corner (the two neighbours either side of it alike, the
// texel unlike them) cuts the corner off along a 45-degree line through
// the quarter's midpoints, anti-aliased over the fragment's texel
// footprint. Flat regions stay as crisp as the nearest rule; only staircase
// edges smooth. The line separates two real texels, so a cutout edge is a
// clean diagonal with no fringe, and its class is the side the fragment is
// on.
fn xbr_prim_texel(
    p_uv: vec2<f32>,
    uv_dx: vec2<f32>,
    uv_dy: vec2<f32>,
    lim: UvRect,
    cba: u32,
    tsb: u32,
    palette_on: bool,
) -> PrimTexel {
    let stp_routes = stp_routes_to_blend(tsb);
    let e0 = floor(p_uv);
    let fr = p_uv - e0;
    // Mirror the quarter onto the bottom-right corner.
    let s = select(vec2<f32>(-1.0), vec2<f32>(1.0), fr >= vec2<f32>(0.5));
    let q = select(vec2<f32>(1.0) - fr, fr, fr >= vec2<f32>(0.5));
    let E = filter_tap_word(e0, lim, cba, tsb, palette_on);
    let B = filter_tap_word(e0 + s * vec2<f32>(0.0, -1.0), lim, cba, tsb, palette_on);
    let C = filter_tap_word(e0 + s * vec2<f32>(1.0, -1.0), lim, cba, tsb, palette_on);
    let D = filter_tap_word(e0 + s * vec2<f32>(-1.0, 0.0), lim, cba, tsb, palette_on);
    let F = filter_tap_word(e0 + s * vec2<f32>(1.0, 0.0), lim, cba, tsb, palette_on);
    let G = filter_tap_word(e0 + s * vec2<f32>(-1.0, 1.0), lim, cba, tsb, palette_on);
    let H = filter_tap_word(e0 + s * vec2<f32>(0.0, 1.0), lim, cba, tsb, palette_on);
    let I = filter_tap_word(e0 + s * vec2<f32>(1.0, 1.0), lim, cba, tsb, palette_on);
    let F4 = filter_tap_word(e0 + s * vec2<f32>(2.0, 0.0), lim, cba, tsb, palette_on);
    let H5 = filter_tap_word(e0 + s * vec2<f32>(0.0, 2.0), lim, cba, tsb, palette_on);
    let I4 = filter_tap_word(e0 + s * vec2<f32>(2.0, 1.0), lim, cba, tsb, palette_on);
    let I5 = filter_tap_word(e0 + s * vec2<f32>(1.0, 2.0), lim, cba, tsb, palette_on);
    // Weighted differences along the corner's anti-diagonal (an edge
    // through the corner) and along its diagonal (no edge).
    let wd_edge = xbr_dist(E, C, stp_routes) + xbr_dist(E, G, stp_routes)
        + xbr_dist(I, F4, stp_routes) + xbr_dist(I, H5, stp_routes)
        + 4.0 * xbr_dist(H, F, stp_routes);
    let wd_flat = xbr_dist(H, D, stp_routes) + xbr_dist(H, I5, stp_routes)
        + xbr_dist(F, B, stp_routes) + xbr_dist(F, I4, stp_routes)
        + 4.0 * xbr_dist(E, I, stp_routes);
    let ef = xbr_dist(E, F, stp_routes);
    let eh = xbr_dist(E, H, stp_routes);
    let ce = tap_class(E, stp_routes);
    var out: PrimTexel;
    out.word = class_word(ce);
    out.color = vec4<f32>(filter_tap_rgb(E), select(1.0, 0.0, ce == 0u));
    if !(wd_edge < wd_flat && ef > 0.0 && eh > 0.0) {
        return out;
    }
    let P = select(H, F, ef <= eh);
    let cp = tap_class(P, stp_routes);
    // Coverage of the cut, smoothed over the fragment's footprint in texels.
    let foot = 0.5 * (abs(uv_dx.x) + abs(uv_dx.y) + abs(uv_dy.x) + abs(uv_dy.y));
    let wdt = clamp(0.5 * foot, 0.002, 0.5);
    let t = smoothstep(-wdt, wdt, q.x + q.y - 1.5);
    if cp == ce {
        if ce != 0u {
            out.color = vec4<f32>(mix(filter_tap_rgb(E), filter_tap_rgb(P), t), 1.0);
        }
    } else if t >= 0.5 {
        out.word = class_word(cp);
        out.color = vec4<f32>(filter_tap_rgb(P), select(1.0, 0.0, cp == 0u));
    }
    return out;
}

// The texel a textured fragment draws: `sample_uv` is the texel rule's UV
// (`fragment_sample_uv` / `psx_texel_uv`); the interpolated UV, the corner
// weights and their gradients locate the primitive for a filter.
fn sample_prim_texel(
    sample_uv: vec2<f32>,
    uv: vec2<f32>,
    uv_dx: vec2<f32>,
    uv_dy: vec2<f32>,
    bary: vec4<f32>,
    bary_dx: vec4<f32>,
    bary_dy: vec4<f32>,
    cba: u32,
    tsb: u32,
    palette_on: bool,
) -> PrimTexel {
    let mode = tex_filter_mode();
    if mode == 0u {
        var word = fetch_vram_word(sample_uv, cba, tsb);
        if palette_on && palette_law_reaches(cba, tsb) {
            word = palette_law_word(word);
        }
        var out: PrimTexel;
        out.word = word;
        out.color = bgr555_to_rgba(word);
        return out;
    }
    let lim = prim_uv_limits(uv, uv_dx, uv_dy, bary, bary_dx, bary_dy);
    if mode == 1u {
        return bilinear_prim_texel(sample_uv, lim, cba, tsb, palette_on);
    }
    return xbr_prim_texel(sample_uv, uv_dx, uv_dy, lim, cba, tsb, palette_on);
}
"#
    };
}
pub(crate) use texture_filter_wgsl;
