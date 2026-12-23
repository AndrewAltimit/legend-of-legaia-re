//! The spatial post-processing enhancement (NOT retail): anti-aliasing,
//! contrast-adaptive sharpening and a colour grade over the resolved 3D
//! frame.
//!
//! With any knob on ([`Renderer::set_post_fx`]) the scene half of a
//! [`RenderTarget::Scene`] frame - the 3D draws, the glow sprites, the
//! volumetric fog and bloom's composite - lands in an offscreen colour
//! target instead of the presented one, and this chain carries it there:
//!
//! 1. **anti-aliasing** ([`SpatialAa`]): FXAA, one pass after the 3.11
//!    "quality" variant (luma edge test, end-of-edge search along the
//!    span, sub-pixel blend); or SMAA 1x, three passes - luma edge
//!    detection into an `RG8` edge target, blend-weight calculation (the
//!    diagonal and orthogonal searches, corner rounding, the area and
//!    search lookup tables of [`legaia_render_kernels::post_fx`]), and
//!    neighbourhood blending;
//! 2. **sharpening**: AMD FidelityFX's robust contrast-adaptive sharpening
//!    (RCAS, MIT licence: Copyright (c) 2021 Advanced Micro Devices, Inc.),
//!    a five-tap cross whose negative lobe is limited so it cannot ring past
//!    its neighbours, damped where the cross reads as noise;
//! 3. **colour grade** ([`ColorGrade`]): a preset response from
//!    [`GradeParams`].
//!
//! Sharpening and the grade share the closing pass, which writes the
//! presented target; with neither on, the anti-aliasing pass writes it
//! directly. The SMAA port follows the reference implementation's HLSL
//! (Jorge Jimenez et al., MIT licence: Copyright (C) 2013 Jorge Jimenez,
//! Jose I. Echevarria, Belen Masia, Fernando Navarro, Diego Gutierrez) at
//! its HIGH preset.
//!
//! The screen-space layers (the attached-light pools, sprites, text, the
//! composited ordering-table tail) draw after, straight onto the presented
//! target, so the HUD is never filtered. Off - every knob at its default -
//! none of this runs and the frame is the single pass it always was. The
//! browser play page draws the same passes through
//! `site/js/webgl-post-fx.js`, a GLSL transcription held to this one by the
//! `post_fx_parity` test.

use super::*;

pub use legaia_engine_camera::post_fx::{ColorGrade, SpatialAa};
pub use legaia_render_kernels::post_fx::{GradeParams, PostFx, rcas_sharpness};
use legaia_render_kernels::post_fx::{
    SMAA_AREA_SIZE, SMAA_SEARCH_SIZE, smaa_area_tex, smaa_search_tex,
};

pub(crate) const POST_FX_SHADER_SRC: &str = r#"
struct PostU {
    // 1 / width, 1 / height, width, height of the frame.
    rt: vec4<f32>,
    // x = the RCAS lobe weight (0 = no sharpening), y = grade on (0 / 1).
    sharp: vec4<f32>,
    // rgb = the grade's white-balance gain, w = its display exponent.
    tint: vec4<f32>,
    // x = vibrance, y = saturation, z = the S-curve share.
    look: vec4<f32>,
};
@group(0) @binding(0) var<uniform> pu: PostU;
@group(0) @binding(1) var t_src: texture_2d<f32>;
@group(0) @binding(2) var s_lin: sampler;
@group(0) @binding(3) var t_aux: texture_2d<f32>;
@group(0) @binding(4) var t_area: texture_2d<f32>;
@group(0) @binding(5) var t_search: texture_2d<f32>;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// One triangle over the whole target; uv runs 0..1 over the visible part.
@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VOut {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    var out: VOut;
    out.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    out.uv = vec2<f32>(x, y);
    return out;
}

fn src_at(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(t_src, s_lin, uv, 0.0);
}

fn aux_at(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(t_aux, s_lin, uv, 0.0);
}

// ---- FXAA (after the 3.11 quality variant, preset 29) ----

const FXAA_SUBPIX: f32 = 0.5;
const FXAA_EDGE_THRESHOLD: f32 = 0.166;
const FXAA_EDGE_THRESHOLD_MIN: f32 = 0.0833;
const FXAA_STEPS: i32 = 12;

fn fxaa_luma(uv: vec2<f32>) -> f32 {
    return dot(src_at(uv).rgb, vec3<f32>(0.299, 0.587, 0.114));
}

// The search's step length at step `i` (`FXAA_QUALITY_P*`).
fn fxaa_step(i: i32) -> f32 {
    if (i == 0) {
        return 1.0;
    }
    if (i == 1) {
        return 1.5;
    }
    if (i < 10) {
        return 2.0;
    }
    if (i == 10) {
        return 4.0;
    }
    return 8.0;
}

@fragment
fn fs_fxaa(in: VOut) -> @location(0) vec4<f32> {
    let rcp = pu.rt.xy;
    var pos_m = in.uv;
    let rgb_m = src_at(pos_m);
    let luma_m = dot(rgb_m.rgb, vec3<f32>(0.299, 0.587, 0.114));
    var luma_s = fxaa_luma(pos_m + vec2<f32>(0.0, 1.0) * rcp);
    let luma_e = fxaa_luma(pos_m + vec2<f32>(1.0, 0.0) * rcp);
    var luma_n = fxaa_luma(pos_m + vec2<f32>(0.0, -1.0) * rcp);
    let luma_w = fxaa_luma(pos_m + vec2<f32>(-1.0, 0.0) * rcp);
    let range_max = max(max(luma_n, luma_w), max(luma_e, max(luma_s, luma_m)));
    let range_min = min(min(luma_n, luma_w), min(luma_e, min(luma_s, luma_m)));
    let range = range_max - range_min;
    if (range < max(FXAA_EDGE_THRESHOLD_MIN, range_max * FXAA_EDGE_THRESHOLD)) {
        return vec4<f32>(rgb_m.rgb, 1.0);
    }
    let luma_nw = fxaa_luma(pos_m + vec2<f32>(-1.0, -1.0) * rcp);
    let luma_se = fxaa_luma(pos_m + vec2<f32>(1.0, 1.0) * rcp);
    let luma_ne = fxaa_luma(pos_m + vec2<f32>(1.0, -1.0) * rcp);
    let luma_sw = fxaa_luma(pos_m + vec2<f32>(-1.0, 1.0) * rcp);

    let luma_ns = luma_n + luma_s;
    let luma_we = luma_w + luma_e;
    let edge_horz1 = -2.0 * luma_m + luma_ns;
    let edge_vert1 = -2.0 * luma_m + luma_we;
    let luma_nese = luma_ne + luma_se;
    let luma_nwne = luma_nw + luma_ne;
    let edge_horz2 = -2.0 * luma_e + luma_nese;
    let edge_vert2 = -2.0 * luma_n + luma_nwne;
    let luma_nwsw = luma_nw + luma_sw;
    let luma_swse = luma_sw + luma_se;
    let edge_horz3 = -2.0 * luma_w + luma_nwsw;
    let edge_vert3 = -2.0 * luma_s + luma_swse;
    let edge_horz = abs(edge_horz3) + abs(edge_horz1) * 2.0 + abs(edge_horz2);
    let edge_vert = abs(edge_vert3) + abs(edge_vert1) * 2.0 + abs(edge_vert2);
    let horz_span = edge_horz >= edge_vert;

    // Sub-pixel aliasing: how far the centre stands off its 3x3 mean.
    let subpix_a = (luma_ns + luma_we) * 2.0 + luma_nwsw + luma_nese;
    let subpix_b = subpix_a * (1.0 / 12.0) - luma_m;
    let subpix_c = clamp(abs(subpix_b) / range, 0.0, 1.0);
    let subpix_f = (-2.0 * subpix_c + 3.0) * subpix_c * subpix_c;
    let subpix_h = subpix_f * subpix_f * FXAA_SUBPIX;

    var length_sign = rcp.x;
    if (!horz_span) {
        luma_n = luma_w;
        luma_s = luma_e;
    } else {
        length_sign = rcp.y;
    }
    let gradient_n = luma_n - luma_m;
    let gradient_s = luma_s - luma_m;
    let pair_n = abs(gradient_n) >= abs(gradient_s);
    let gradient = max(abs(gradient_n), abs(gradient_s));
    var luma_nn = luma_n + luma_m;
    if (pair_n) {
        length_sign = -length_sign;
    } else {
        luma_nn = luma_s + luma_m;
    }

    var pos_b = pos_m;
    var off_np = vec2<f32>(0.0, rcp.y);
    if (horz_span) {
        off_np = vec2<f32>(rcp.x, 0.0);
        pos_b.y = pos_b.y + length_sign * 0.5;
    } else {
        pos_b.x = pos_b.x + length_sign * 0.5;
    }
    let gradient_scaled = gradient * 0.25;
    let luma_mm = luma_m - luma_nn * 0.5;
    let luma_mltzero = luma_mm < 0.0;

    // Walk both ways along the edge until its luma pair breaks.
    var pos_n = pos_b - off_np * fxaa_step(0);
    var pos_p = pos_b + off_np * fxaa_step(0);
    var luma_end_n = fxaa_luma(pos_n) - luma_nn * 0.5;
    var luma_end_p = fxaa_luma(pos_p) - luma_nn * 0.5;
    var done_n = abs(luma_end_n) >= gradient_scaled;
    var done_p = abs(luma_end_p) >= gradient_scaled;
    if (!done_n) {
        pos_n = pos_n - off_np * fxaa_step(1);
    }
    if (!done_p) {
        pos_p = pos_p + off_np * fxaa_step(1);
    }
    for (var i = 2; i < FXAA_STEPS; i = i + 1) {
        if (done_n && done_p) {
            break;
        }
        if (!done_n) {
            luma_end_n = fxaa_luma(pos_n) - luma_nn * 0.5;
            done_n = abs(luma_end_n) >= gradient_scaled;
        }
        if (!done_p) {
            luma_end_p = fxaa_luma(pos_p) - luma_nn * 0.5;
            done_p = abs(luma_end_p) >= gradient_scaled;
        }
        if (!done_n) {
            pos_n = pos_n - off_np * fxaa_step(i);
        }
        if (!done_p) {
            pos_p = pos_p + off_np * fxaa_step(i);
        }
    }

    var dst_n = pos_m.x - pos_n.x;
    var dst_p = pos_p.x - pos_m.x;
    if (!horz_span) {
        dst_n = pos_m.y - pos_n.y;
        dst_p = pos_p.y - pos_m.y;
    }
    let good_span_n = (luma_end_n < 0.0) != luma_mltzero;
    let good_span_p = (luma_end_p < 0.0) != luma_mltzero;
    let span_length = dst_p + dst_n;
    let direction_n = dst_n < dst_p;
    let dst = min(dst_n, dst_p);
    var good_span = good_span_p;
    if (direction_n) {
        good_span = good_span_n;
    }
    var pixel_offset = 0.0;
    if (good_span) {
        pixel_offset = dst * (-1.0 / span_length) + 0.5;
    }
    let offset = max(pixel_offset, subpix_h);
    if (horz_span) {
        pos_m.y = pos_m.y + offset * length_sign;
    } else {
        pos_m.x = pos_m.x + offset * length_sign;
    }
    return vec4<f32>(src_at(pos_m).rgb, 1.0);
}

// ---- SMAA 1x (the reference HLSL at its HIGH preset) ----

const SMAA_THRESHOLD: f32 = 0.1;
const SMAA_MAX_SEARCH_STEPS: f32 = 16.0;
const SMAA_MAX_SEARCH_STEPS_DIAG: f32 = 8.0;
const SMAA_CORNER_ROUNDING_NORM: f32 = 0.25;
const SMAA_LOCAL_CONTRAST_FACTOR: f32 = 2.0;
const SMAA_AREATEX_MAX_DISTANCE: f32 = 16.0;
const SMAA_AREATEX_MAX_DISTANCE_DIAG: f32 = 20.0;
const SMAA_AREATEX_PIXEL: vec2<f32> = vec2<f32>(1.0 / 160.0, 1.0 / 560.0);
const SMAA_SEARCHTEX_SIZE: vec2<f32> = vec2<f32>(66.0, 33.0);
const SMAA_SEARCHTEX_PACKED: vec2<f32> = vec2<f32>(64.0, 16.0);

fn smaa_luma(uv: vec2<f32>) -> f32 {
    return dot(src_at(uv).rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// Pass 1: luma edges, left (r) and top (g), with local contrast adaptation.
@fragment
fn fs_smaa_edge(in: VOut) -> @location(0) vec4<f32> {
    let t = pu.rt.xy;
    let uv = in.uv;
    let l = smaa_luma(uv);
    let l_left = smaa_luma(uv + vec2<f32>(-1.0, 0.0) * t);
    let l_top = smaa_luma(uv + vec2<f32>(0.0, -1.0) * t);
    let delta_lt = abs(vec2<f32>(l, l) - vec2<f32>(l_left, l_top));
    var edges = step(vec2<f32>(SMAA_THRESHOLD, SMAA_THRESHOLD), delta_lt);
    if (dot(edges, vec2<f32>(1.0, 1.0)) == 0.0) {
        discard;
    }
    let l_right = smaa_luma(uv + vec2<f32>(1.0, 0.0) * t);
    let l_bottom = smaa_luma(uv + vec2<f32>(0.0, 1.0) * t);
    let delta_rb = abs(vec2<f32>(l, l) - vec2<f32>(l_right, l_bottom));
    var max_delta = max(delta_lt, delta_rb);
    let l_leftleft = smaa_luma(uv + vec2<f32>(-2.0, 0.0) * t);
    let l_toptop = smaa_luma(uv + vec2<f32>(0.0, -2.0) * t);
    let delta_2 = abs(vec2<f32>(l_left, l_top) - vec2<f32>(l_leftleft, l_toptop));
    max_delta = max(max_delta, delta_2);
    let final_delta = max(max_delta.x, max_delta.y);
    edges = edges * step(vec2<f32>(final_delta, final_delta), SMAA_LOCAL_CONTRAST_FACTOR * delta_lt);
    return vec4<f32>(edges, 0.0, 0.0);
}

fn smaa_decode_diag(e: vec4<f32>) -> vec4<f32> {
    var r = e;
    r.x = r.x * abs(5.0 * r.x - 5.0 * 0.75);
    r.z = r.z * abs(5.0 * r.z - 5.0 * 0.75);
    return round(r);
}

// `SMAASearchDiag1`: `(coord.zw, e)` of the walk along `dir`.
fn smaa_search_diag1(uv: vec2<f32>, dir: vec2<f32>) -> vec4<f32> {
    var coord = vec4<f32>(uv, -1.0, 1.0);
    let t = vec3<f32>(pu.rt.xy, 1.0);
    var e = vec2<f32>(0.0, 0.0);
    loop {
        if (!(coord.z < SMAA_MAX_SEARCH_STEPS_DIAG - 1.0 && coord.w > 0.9)) {
            break;
        }
        let xyz = t * vec3<f32>(dir, 1.0) + coord.xyz;
        coord = vec4<f32>(xyz, coord.w);
        e = aux_at(coord.xy).rg;
        coord.w = dot(e, vec2<f32>(0.5, 0.5));
    }
    return vec4<f32>(coord.zw, e);
}

// `SMAASearchDiag2`: both edges of a step in one bilinear fetch.
fn smaa_search_diag2(uv: vec2<f32>, dir: vec2<f32>) -> vec4<f32> {
    var coord = vec4<f32>(uv, -1.0, 1.0);
    coord.x = coord.x + 0.25 * pu.rt.x;
    let t = vec3<f32>(pu.rt.xy, 1.0);
    var e = vec2<f32>(0.0, 0.0);
    loop {
        if (!(coord.z < SMAA_MAX_SEARCH_STEPS_DIAG - 1.0 && coord.w > 0.9)) {
            break;
        }
        let xyz = t * vec3<f32>(dir, 1.0) + coord.xyz;
        coord = vec4<f32>(xyz, coord.w);
        e = smaa_decode_diag(vec4<f32>(aux_at(coord.xy).rg, 0.0, 0.0)).xy;
        coord.w = dot(e, vec2<f32>(0.5, 0.5));
    }
    return vec4<f32>(coord.zw, e);
}

fn smaa_area_diag(dist: vec2<f32>, e: vec2<f32>) -> vec2<f32> {
    var tc = vec2<f32>(SMAA_AREATEX_MAX_DISTANCE_DIAG, SMAA_AREATEX_MAX_DISTANCE_DIAG) * e + dist;
    tc = SMAA_AREATEX_PIXEL * tc + 0.5 * SMAA_AREATEX_PIXEL;
    tc.x = tc.x + 0.5;
    return textureSampleLevel(t_area, s_lin, tc, 0.0).rg;
}

fn smaa_diag_weights(uv: vec2<f32>, e: vec2<f32>) -> vec2<f32> {
    let t = pu.rt.xy;
    var weights = vec2<f32>(0.0, 0.0);
    var d = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    if (e.x > 0.0) {
        let r = smaa_search_diag1(uv, vec2<f32>(-1.0, 1.0));
        d.x = r.x + f32(r.w > 0.9);
        d.z = r.y;
    }
    let r2 = smaa_search_diag1(uv, vec2<f32>(1.0, -1.0));
    d.y = r2.x;
    d.w = r2.y;
    if (d.x + d.y > 2.0) {
        let coords = vec4<f32>(-d.x + 0.25, d.x, d.y, -d.y - 0.25) * vec4<f32>(t, t) + vec4<f32>(uv, uv);
        let c0 = vec4<f32>(
            aux_at(coords.xy + vec2<f32>(-1.0, 0.0) * t).rg,
            aux_at(coords.zw + vec2<f32>(1.0, 0.0) * t).rg,
        );
        let dc = smaa_decode_diag(c0);
        let c = vec4<f32>(dc.y, dc.x, dc.w, dc.z);
        var cc = vec2<f32>(2.0, 2.0) * c.xz + c.yw;
        if (d.z >= 0.9) {
            cc.x = 0.0;
        }
        if (d.w >= 0.9) {
            cc.y = 0.0;
        }
        weights = weights + smaa_area_diag(d.xy, cc);
    }
    let r3 = smaa_search_diag2(uv, vec2<f32>(-1.0, -1.0));
    d.x = r3.x;
    d.z = r3.y;
    if (aux_at(uv + vec2<f32>(1.0, 0.0) * t).r > 0.0) {
        let r4 = smaa_search_diag2(uv, vec2<f32>(1.0, 1.0));
        d.y = r4.x + f32(r4.w > 0.9);
        d.w = r4.y;
    } else {
        d.y = 0.0;
        d.w = 0.0;
    }
    if (d.x + d.y > 2.0) {
        let coords = vec4<f32>(-d.x, -d.x, d.y, d.y) * vec4<f32>(t, t) + vec4<f32>(uv, uv);
        let c = vec4<f32>(
            aux_at(coords.xy + vec2<f32>(-1.0, 0.0) * t).g,
            aux_at(coords.xy + vec2<f32>(0.0, -1.0) * t).r,
            aux_at(coords.zw + vec2<f32>(1.0, 0.0) * t).gr,
        );
        var cc = vec2<f32>(2.0, 2.0) * c.xz + c.yw;
        if (d.z >= 0.9) {
            cc.x = 0.0;
        }
        if (d.w >= 0.9) {
            cc.y = 0.0;
        }
        weights = weights + smaa_area_diag(d.xy, cc).yx;
    }
    return weights;
}

fn smaa_search_length(e: vec2<f32>, offset: f32) -> f32 {
    var scale = SMAA_SEARCHTEX_SIZE * vec2<f32>(0.5, -1.0);
    var bias = SMAA_SEARCHTEX_SIZE * vec2<f32>(offset, 1.0);
    scale = scale + vec2<f32>(-1.0, 1.0);
    bias = bias + vec2<f32>(0.5, -0.5);
    scale = scale / SMAA_SEARCHTEX_PACKED;
    bias = bias / SMAA_SEARCHTEX_PACKED;
    return textureSampleLevel(t_search, s_lin, scale * e + bias, 0.0).r;
}

fn smaa_search_x_left(uv: vec2<f32>, end: f32) -> f32 {
    var tc = uv;
    var e = vec2<f32>(0.0, 1.0);
    loop {
        if (!(tc.x > end && e.y > 0.8281 && e.x == 0.0)) {
            break;
        }
        e = aux_at(tc).rg;
        tc = -vec2<f32>(2.0, 0.0) * pu.rt.xy + tc;
    }
    let offset = -(255.0 / 127.0) * smaa_search_length(e, 0.0) + 3.25;
    return pu.rt.x * offset + tc.x;
}

fn smaa_search_x_right(uv: vec2<f32>, end: f32) -> f32 {
    var tc = uv;
    var e = vec2<f32>(0.0, 1.0);
    loop {
        if (!(tc.x < end && e.y > 0.8281 && e.x == 0.0)) {
            break;
        }
        e = aux_at(tc).rg;
        tc = vec2<f32>(2.0, 0.0) * pu.rt.xy + tc;
    }
    let offset = -(255.0 / 127.0) * smaa_search_length(e, 0.5) + 3.25;
    return -pu.rt.x * offset + tc.x;
}

fn smaa_search_y_up(uv: vec2<f32>, end: f32) -> f32 {
    var tc = uv;
    var e = vec2<f32>(1.0, 0.0);
    loop {
        if (!(tc.y > end && e.x > 0.8281 && e.y == 0.0)) {
            break;
        }
        e = aux_at(tc).rg;
        tc = -vec2<f32>(0.0, 2.0) * pu.rt.xy + tc;
    }
    let offset = -(255.0 / 127.0) * smaa_search_length(e.yx, 0.0) + 3.25;
    return pu.rt.y * offset + tc.y;
}

fn smaa_search_y_down(uv: vec2<f32>, end: f32) -> f32 {
    var tc = uv;
    var e = vec2<f32>(1.0, 0.0);
    loop {
        if (!(tc.y < end && e.x > 0.8281 && e.y == 0.0)) {
            break;
        }
        e = aux_at(tc).rg;
        tc = vec2<f32>(0.0, 2.0) * pu.rt.xy + tc;
    }
    let offset = -(255.0 / 127.0) * smaa_search_length(e.yx, 0.5) + 3.25;
    return -pu.rt.y * offset + tc.y;
}

fn smaa_area(dist: vec2<f32>, e1: f32, e2: f32) -> vec2<f32> {
    var tc = vec2<f32>(SMAA_AREATEX_MAX_DISTANCE, SMAA_AREATEX_MAX_DISTANCE) * round(4.0 * vec2<f32>(e1, e2)) + dist;
    tc = SMAA_AREATEX_PIXEL * tc + 0.5 * SMAA_AREATEX_PIXEL;
    return textureSampleLevel(t_area, s_lin, tc, 0.0).rg;
}

fn smaa_corner_h(weights: vec2<f32>, tc: vec4<f32>, d: vec2<f32>) -> vec2<f32> {
    let t = pu.rt.xy;
    let left_right = step(d.xy, d.yx);
    var rounding = (1.0 - SMAA_CORNER_ROUNDING_NORM) * left_right;
    rounding = rounding / (left_right.x + left_right.y);
    var factor = vec2<f32>(1.0, 1.0);
    factor.x = factor.x - rounding.x * aux_at(tc.xy + vec2<f32>(0.0, 1.0) * t).r;
    factor.x = factor.x - rounding.y * aux_at(tc.zw + vec2<f32>(1.0, 1.0) * t).r;
    factor.y = factor.y - rounding.x * aux_at(tc.xy + vec2<f32>(0.0, -2.0) * t).r;
    factor.y = factor.y - rounding.y * aux_at(tc.zw + vec2<f32>(1.0, -2.0) * t).r;
    return weights * clamp(factor, vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0));
}

fn smaa_corner_v(weights: vec2<f32>, tc: vec4<f32>, d: vec2<f32>) -> vec2<f32> {
    let t = pu.rt.xy;
    let left_right = step(d.xy, d.yx);
    var rounding = (1.0 - SMAA_CORNER_ROUNDING_NORM) * left_right;
    rounding = rounding / (left_right.x + left_right.y);
    var factor = vec2<f32>(1.0, 1.0);
    factor.x = factor.x - rounding.x * aux_at(tc.xy + vec2<f32>(1.0, 0.0) * t).g;
    factor.x = factor.x - rounding.y * aux_at(tc.zw + vec2<f32>(1.0, 1.0) * t).g;
    factor.y = factor.y - rounding.x * aux_at(tc.xy + vec2<f32>(-2.0, 0.0) * t).g;
    factor.y = factor.y - rounding.y * aux_at(tc.zw + vec2<f32>(-2.0, 1.0) * t).g;
    return weights * clamp(factor, vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0));
}

// Pass 2: blend weights from the edges (`t_aux`).
@fragment
fn fs_smaa_weight(in: VOut) -> @location(0) vec4<f32> {
    let t = pu.rt.xy;
    let uv = in.uv;
    let pixcoord = uv * pu.rt.zw;
    let offset0 = vec4<f32>(t, t) * vec4<f32>(-0.25, -0.125, 1.25, -0.125) + vec4<f32>(uv, uv);
    let offset1 = vec4<f32>(t, t) * vec4<f32>(-0.125, -0.25, -0.125, 1.25) + vec4<f32>(uv, uv);
    let offset2 = vec4<f32>(t.x, t.x, t.y, t.y) * vec4<f32>(-2.0, 2.0, -2.0, 2.0) * SMAA_MAX_SEARCH_STEPS
        + vec4<f32>(offset0.x, offset0.z, offset1.y, offset1.w);
    var weights = vec4<f32>(0.0, 0.0, 0.0, 0.0);
    var e = aux_at(uv).rg;
    if (e.y > 0.0) {
        let dw = smaa_diag_weights(uv, e);
        weights.x = dw.x;
        weights.y = dw.y;
        if (weights.x == -weights.y) {
            var coords = vec3<f32>(0.0, 0.0, 0.0);
            coords.x = smaa_search_x_left(offset0.xy, offset2.x);
            coords.y = offset1.y;
            var d = vec2<f32>(coords.x, 0.0);
            let e1 = aux_at(coords.xy).r;
            coords.z = smaa_search_x_right(offset0.zw, offset2.y);
            d.y = coords.z;
            d = abs(round(pu.rt.zz * d - pixcoord.xx));
            let sqrt_d = sqrt(d);
            let e2 = aux_at(coords.zy + vec2<f32>(1.0, 0.0) * t).r;
            var w = smaa_area(sqrt_d, e1, e2);
            coords.y = uv.y;
            w = smaa_corner_h(w, coords.xyzy, d);
            weights.x = w.x;
            weights.y = w.y;
        } else {
            e.x = 0.0;
        }
    }
    if (e.x > 0.0) {
        var coords = vec3<f32>(0.0, 0.0, 0.0);
        coords.y = smaa_search_y_up(offset1.xy, offset2.z);
        coords.x = offset0.x;
        var d = vec2<f32>(coords.y, 0.0);
        let e1 = aux_at(coords.xy).g;
        coords.z = smaa_search_y_down(offset1.zw, offset2.w);
        d.y = coords.z;
        d = abs(round(pu.rt.ww * d - pixcoord.yy));
        let sqrt_d = sqrt(d);
        let e2 = aux_at(coords.xz + vec2<f32>(0.0, 1.0) * t).g;
        var w = smaa_area(sqrt_d, e1, e2);
        coords.x = uv.x;
        w = smaa_corner_v(w, coords.xyxz, d);
        weights.z = w.x;
        weights.w = w.y;
    }
    return weights;
}

// Pass 3: blend each pixel with the neighbour its weights (`t_aux`) name.
@fragment
fn fs_smaa_blend(in: VOut) -> @location(0) vec4<f32> {
    let t = pu.rt.xy;
    let uv = in.uv;
    let offset = vec4<f32>(t, t) * vec4<f32>(1.0, 0.0, 0.0, 1.0) + vec4<f32>(uv, uv);
    let here = aux_at(uv);
    let a = vec4<f32>(aux_at(offset.xy).a, aux_at(offset.zw).g, here.z, here.x);
    if (dot(a, vec4<f32>(1.0, 1.0, 1.0, 1.0)) < 1e-5) {
        return vec4<f32>(src_at(uv).rgb, 1.0);
    }
    let h = max(a.x, a.z) > max(a.y, a.w);
    var blending_offset = vec4<f32>(0.0, a.y, 0.0, a.w);
    var blending_weight = a.yw;
    if (h) {
        blending_offset = vec4<f32>(a.x, 0.0, a.z, 0.0);
        blending_weight = a.xz;
    }
    blending_weight = blending_weight / dot(blending_weight, vec2<f32>(1.0, 1.0));
    let bc = blending_offset * vec4<f32>(t, -t) + vec4<f32>(uv, uv);
    let c = blending_weight.x * src_at(bc.xy) + blending_weight.y * src_at(bc.zw);
    return vec4<f32>(c.rgb, 1.0);
}

// ---- Closing pass: RCAS sharpening, then the colour grade ----

const RCAS_LIMIT: f32 = 0.1875;

fn rcas_luma2(c: vec3<f32>) -> f32 {
    return c.b * 0.5 + (c.r * 0.5 + c.g);
}

fn rcas(uv: vec2<f32>, e: vec3<f32>, sharpness: f32) -> vec3<f32> {
    let t = pu.rt.xy;
    let b = src_at(uv + vec2<f32>(0.0, -1.0) * t).rgb;
    let d = src_at(uv + vec2<f32>(-1.0, 0.0) * t).rgb;
    let f = src_at(uv + vec2<f32>(1.0, 0.0) * t).rgb;
    let h = src_at(uv + vec2<f32>(0.0, 1.0) * t).rgb;
    let mn4 = min(min(b, d), min(f, h));
    let mx4 = max(max(b, d), max(f, h));
    // The strongest negative lobe that keeps the result inside the cross's
    // own range, per channel.
    let hit_min = min(mn4, e) / max(4.0 * mx4, vec3<f32>(1.0 / 65536.0));
    let hit_max = (vec3<f32>(1.0) - max(mx4, e)) / min(4.0 * mn4 - vec3<f32>(4.0), vec3<f32>(-1.0 / 65536.0));
    let lobe_rgb = max(-hit_min, hit_max);
    var lobe = max(-RCAS_LIMIT, min(max(lobe_rgb.r, max(lobe_rgb.g, lobe_rgb.b)), 0.0)) * sharpness;
    // Noise damping: a centre far off its cross's mean, against the cross's
    // range, sharpens less.
    let bl = rcas_luma2(b);
    let dl = rcas_luma2(d);
    let el = rcas_luma2(e);
    let fl = rcas_luma2(f);
    let hl = rcas_luma2(h);
    let range = max(max(max(bl, dl), max(el, fl)), hl) - min(min(min(bl, dl), min(el, fl)), hl);
    var nz = 0.25 * bl + 0.25 * dl + 0.25 * fl + 0.25 * hl - el;
    nz = clamp(abs(nz) / max(range, 1.0 / 65536.0), 0.0, 1.0);
    nz = -0.5 * nz + 1.0;
    lobe = lobe * nz;
    let rcp_l = 1.0 / (4.0 * lobe + 1.0);
    let c = (lobe * b + lobe * d + lobe * h + lobe * f + e) * rcp_l;
    return clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
}

fn grade(c: vec3<f32>) -> vec3<f32> {
    var x = pow(max(c, vec3<f32>(0.0)), vec3<f32>(pu.tint.w)) * pu.tint.rgb;
    let l = dot(x, vec3<f32>(0.2126, 0.7152, 0.0722));
    let sat = clamp(max(x.r, max(x.g, x.b)) - min(x.r, min(x.g, x.b)), 0.0, 1.0);
    let k = pu.look.y * (1.0 + pu.look.x * (1.0 - sat));
    x = clamp(vec3<f32>(l) + (x - vec3<f32>(l)) * k, vec3<f32>(0.0), vec3<f32>(1.0));
    let s = x * x * (vec3<f32>(3.0) - 2.0 * x);
    return x + (s - x) * pu.look.z;
}

@fragment
fn fs_finish(in: VOut) -> @location(0) vec4<f32> {
    var c = src_at(in.uv).rgb;
    if (pu.sharp.x > 0.0) {
        c = rcas(in.uv, c, pu.sharp.x);
    }
    if (pu.sharp.y > 0.5) {
        c = grade(c);
    }
    return vec4<f32>(c, 1.0);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct PostUniforms {
    pub(crate) rt: [f32; 4],
    pub(crate) sharp: [f32; 4],
    pub(crate) tint: [f32; 4],
    pub(crate) look: [f32; 4],
}

impl PostUniforms {
    /// The block for a `w x h` frame under `fx`.
    pub(crate) fn new(fx: &PostFx, w: u32, h: u32) -> Self {
        let p = fx.page_words();
        Self {
            rt: [1.0 / w as f32, 1.0 / h as f32, w as f32, h as f32],
            sharp: [p[1], p[2], 0.0, 0.0],
            tint: [p[4], p[5], p[6], p[7]],
            look: [p[8], p[9], p[10], p[11]],
        }
    }
}

const EDGE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg8Unorm;
const WEIGHT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The size-dependent half: the offscreen input the scene lands in, the
/// intermediate the anti-aliasing writes when a closing pass follows, the
/// SMAA edge and weight targets, and the bind groups over them.
struct PostTargets {
    size: (u32, u32),
    /// Kept for a test to fill ([`PostFxPass::input_texture`]).
    #[cfg_attr(not(test), allow(dead_code))]
    input_tex: wgpu::Texture,
    input_view: wgpu::TextureView,
    tmp_view: wgpu::TextureView,
    edges_view: wgpu::TextureView,
    weights_view: wgpu::TextureView,
    /// Reads the input (FXAA, the SMAA edge pass, a closing pass with no
    /// anti-aliasing before it).
    bg_input: wgpu::BindGroup,
    /// Reads the edges (the SMAA weight pass).
    bg_weight: wgpu::BindGroup,
    /// Reads the input and the weights (the SMAA blend).
    bg_blend: wgpu::BindGroup,
    /// Reads the anti-aliased intermediate (a closing pass after AA).
    bg_tmp: wgpu::BindGroup,
}

/// The chain's GPU resources, built on the first frame it runs.
pub(crate) struct PostFxPass {
    fxaa: wgpu::RenderPipeline,
    smaa_edge: wgpu::RenderPipeline,
    smaa_weight: wgpu::RenderPipeline,
    smaa_blend: wgpu::RenderPipeline,
    finish: wgpu::RenderPipeline,
    bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    ubuf: wgpu::Buffer,
    area_view: wgpu::TextureView,
    search_view: wgpu::TextureView,
    format: wgpu::TextureFormat,
    fx: PostFx,
    targets: Option<PostTargets>,
}

impl PostFxPass {
    pub(crate) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Self {
        use wgpu::util::DeviceExt;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("post fx shader"),
            source: wgpu::ShaderSource::Wgsl(POST_FX_SHADER_SRC.into()),
        });
        let tex_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post fx bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                tex_entry(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                tex_entry(3),
                tex_entry(4),
                tex_entry(5),
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("post fx layout"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let pipeline = |entry: &str, format: wgpu::TextureFormat| {
            super::pipes::create_pipeline(
                device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some("post fx pipeline"),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some("vs_main"),
                        buffers: &[],
                        compilation_options: Default::default(),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(entry),
                        targets: &[Some(wgpu::ColorTargetState {
                            format,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                        compilation_options: Default::default(),
                    }),
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    multiview_mask: None,
                    cache: None,
                },
            )
        };
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("post fx sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let lut = |label, (w, h): (usize, usize), format, data: &[u8]| {
            device
                .create_texture_with_data(
                    queue,
                    &wgpu::TextureDescriptor {
                        label: Some(label),
                        size: wgpu::Extent3d {
                            width: w as u32,
                            height: h as u32,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    },
                    wgpu::util::TextureDataOrder::LayerMajor,
                    data,
                )
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let area_view = lut(
            "smaa area texture",
            SMAA_AREA_SIZE,
            wgpu::TextureFormat::Rg8Unorm,
            smaa_area_tex(),
        );
        let search_view = lut(
            "smaa search texture",
            SMAA_SEARCH_SIZE,
            wgpu::TextureFormat::R8Unorm,
            smaa_search_tex(),
        );
        let ubuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("post fx uniforms"),
            size: std::mem::size_of::<PostUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            fxaa: pipeline("fs_fxaa", format),
            smaa_edge: pipeline("fs_smaa_edge", EDGE_FORMAT),
            smaa_weight: pipeline("fs_smaa_weight", WEIGHT_FORMAT),
            smaa_blend: pipeline("fs_smaa_blend", format),
            finish: pipeline("fs_finish", format),
            bgl,
            sampler,
            ubuf,
            area_view,
            search_view,
            format,
            fx: PostFx::default(),
            targets: None,
        }
    }

    /// Stage a `w x h` frame under `fx`: (re)build the targets and write the
    /// uniform block. Returns the input view the scene renders into.
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        w: u32,
        h: u32,
        fx: PostFx,
    ) -> wgpu::TextureView {
        self.ensure_targets(device, w, h);
        self.fx = fx;
        let u = PostUniforms::new(&fx, w, h);
        queue.write_buffer(&self.ubuf, 0, bytemuck::cast_slice(&[u]));
        self.targets
            .as_ref()
            .map(|t| t.input_view.clone())
            .expect("targets just built")
    }

    fn ensure_targets(&mut self, device: &wgpu::Device, w: u32, h: u32) {
        if self.targets.as_ref().is_some_and(|t| t.size == (w, h)) {
            return;
        }
        let texture = |label, format| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: w.max(1),
                    height: h.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let tex = |label, format| {
            texture(label, format).create_view(&wgpu::TextureViewDescriptor::default())
        };
        let input_tex = texture("post fx input", self.format);
        let input_view = input_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let tmp_view = tex("post fx intermediate", self.format);
        let edges_view = tex("smaa edges", EDGE_FORMAT);
        let weights_view = tex("smaa weights", WEIGHT_FORMAT);
        let bg = |src: &wgpu::TextureView, aux: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("post fx bg"),
                layout: &self.bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.ubuf.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(src),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(aux),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(&self.area_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::TextureView(&self.search_view),
                    },
                ],
            })
        };
        // A pass that reads no aux texture binds the weights there; nothing
        // binds a target it writes.
        self.targets = Some(PostTargets {
            size: (w, h),
            bg_input: bg(&input_view, &weights_view),
            bg_weight: bg(&input_view, &edges_view),
            bg_blend: bg(&input_view, &weights_view),
            bg_tmp: bg(&tmp_view, &edges_view),
            input_tex,
            input_view,
            tmp_view,
            edges_view,
            weights_view,
        })
    }

    /// The staged input texture, for a test to fill.
    #[cfg(test)]
    pub(crate) fn input_texture(&self) -> Option<&wgpu::Texture> {
        self.targets.as_ref().map(|t| &t.input_tex)
    }

    fn fullscreen(
        enc: &mut wgpu::CommandEncoder,
        pipeline: &wgpu::RenderPipeline,
        bg: &wgpu::BindGroup,
        target: &wgpu::TextureView,
    ) {
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("post fx pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            occlusion_query_set: None,
            multiview_mask: None,
            timestamp_writes: super::gpu_time::pass("post fx pass"),
        });
        rp.set_pipeline(pipeline);
        rp.set_bind_group(0, bg, &[]);
        rp.draw(0..3, 0..1);
    }

    /// Encode the chain from the staged input onto `present`.
    pub(crate) fn encode(&self, enc: &mut wgpu::CommandEncoder, present: &wgpu::TextureView) {
        let Some(t) = self.targets.as_ref() else {
            return;
        };
        let finishes = self.fx.finishes();
        let aa_out = if finishes { &t.tmp_view } else { present };
        match self.fx.aa {
            SpatialAa::Off => {}
            SpatialAa::Fxaa => Self::fullscreen(enc, &self.fxaa, &t.bg_input, aa_out),
            SpatialAa::Smaa => {
                Self::fullscreen(enc, &self.smaa_edge, &t.bg_input, &t.edges_view);
                Self::fullscreen(enc, &self.smaa_weight, &t.bg_weight, &t.weights_view);
                Self::fullscreen(enc, &self.smaa_blend, &t.bg_blend, aa_out);
            }
        }
        if finishes {
            let bg = if self.fx.aa == SpatialAa::Off {
                &t.bg_input
            } else {
                &t.bg_tmp
            };
            Self::fullscreen(enc, &self.finish, bg, present);
        }
    }
}

impl Renderer {
    /// Set the **spatial post-processing enhancement** (see the module
    /// docs): anti-aliasing, sharpening and the colour grade. All off by
    /// default, and off draws the frame exactly as without the feature. The
    /// play hosts mirror the persisted `OptionsState::spatial_aa`,
    /// `sharpen` and `color_grade` into it.
    pub fn set_post_fx(&self, fx: PostFx) {
        self.post_fx.set(fx);
    }

    /// The spatial post-processing settings in force.
    pub fn post_fx(&self) -> PostFx {
        self.post_fx.get()
    }

    /// The settings this frame draws with: [`Self::post_fx`] with PSX
    /// mode's rule applied (`PostFx::under_psx`: no anti-aliasing).
    pub(super) fn post_fx_in_force(&self) -> PostFx {
        self.post_fx.get().under_psx(self.psx_mode.get())
    }

    /// The offscreen target the scene half of a post-processed frame
    /// renders into (bloom's composite included), staging the chain first.
    /// `None` while every knob is off.
    pub(super) fn post_fx_scene_target(&self) -> Option<wgpu::TextureView> {
        let fx = self.post_fx_in_force();
        if !fx.active() {
            return None;
        }
        let mut slot = self.post_fx_pass.borrow_mut();
        let pass = slot
            .get_or_insert_with(|| PostFxPass::new(&self.device, &self.queue, self.view_format));
        let (w, h) = self.target_size();
        Some(pass.prepare(&self.device, &self.queue, w, h, fx))
    }

    /// Encode the chain from the target staged by
    /// [`Self::post_fx_scene_target`] onto `present`.
    pub(super) fn encode_post_fx_passes(
        &self,
        enc: &mut wgpu::CommandEncoder,
        present: &wgpu::TextureView,
    ) {
        if let Some(pass) = self.post_fx_pass.borrow().as_ref() {
            pass.encode(enc, present);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn post_fx_shader_parses_and_validates() {
        use wgpu::naga;
        let module = naga::front::wgsl::parse_str(POST_FX_SHADER_SRC)
            .unwrap_or_else(|e| panic!("post fx shader failed to parse: {e:?}"));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("post fx shader failed to validate: {e:?}"));
    }

    #[test]
    fn uniform_block_matches_the_wgsl_struct() {
        assert_eq!(std::mem::size_of::<PostUniforms>(), 4 * 16);
    }
}
