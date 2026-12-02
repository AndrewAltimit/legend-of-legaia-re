/* Spatial post-processing on the play page - the browser twin of the native
 * renderer's post chain (crates/engine-render/src/renderer/post_fx.rs). An
 * ENHANCEMENT, not retail, and off by default: anti-aliasing (FXAA after
 * the 3.11 quality variant, or SMAA 1x), AMD FidelityFX RCAS sharpening and
 * a colour-grade preset over the finished 3D frame.
 *
 * Drawn after the volumetric fog and bloom, before the screen-prim layer
 * and the 2D HUD canvas, so the HUD is never filtered. The default
 * framebuffer cannot be sampled, so its colour is blitted into a texture
 * first; the anti-aliasing then writes an intermediate (or the frame, with
 * no closing pass after it), and the closing pass - sharpening, then the
 * grade - writes the frame.
 *
 * The settings and the grade's response are the engine's
 * (`legaia_render_kernels::post_fx`, `play_post_fx_params`), and so are
 * SMAA's two lookup tables (`play_smaa_area_tex`, `play_smaa_search_tex`),
 * generated rather than shipped. The GLSL below is a transcription of the
 * native WGSL - the `post_fx_parity` test holds the two together.
 *
 * SMAA: Copyright (C) 2013 Jorge Jimenez, Jose I. Echevarria, Belen Masia,
 * Fernando Navarro, Diego Gutierrez (MIT). RCAS: Copyright (c) 2021 Advanced
 * Micro Devices, Inc. (MIT). */
(function () {
  'use strict';

  /* SMAA's lookup texture sizes (`SMAA_AREA_SIZE`, `SMAA_SEARCH_SIZE`). */
  const AREA_W = 160;
  const AREA_H = 560;
  const SEARCH_W = 64;
  const SEARCH_H = 16;

  const VS = `#version 300 es
out vec2 v_uv;
void main() {
  float x = float((gl_VertexID << 1) & 2);
  float y = float(gl_VertexID & 2);
  v_uv = vec2(x, y);
  gl_Position = vec4(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
}`;

  const COMMON = `
uniform vec4 u_rt;
uniform vec4 u_sharp;
uniform vec4 u_tint;
uniform vec4 u_look;
uniform sampler2D u_src;
uniform sampler2D u_aux;
uniform sampler2D u_area;
uniform sampler2D u_search;
in vec2 v_uv;
out vec4 o_color;
vec4 src_at(vec2 uv) {
  return textureLod(u_src, uv, 0.0);
}
vec4 aux_at(vec2 uv) {
  return textureLod(u_aux, uv, 0.0);
}`;

  const FS_FXAA = `#version 300 es
precision highp float;
${COMMON}
const float FXAA_SUBPIX = 0.5;
const float FXAA_EDGE_THRESHOLD = 0.166;
const float FXAA_EDGE_THRESHOLD_MIN = 0.0833;
const int FXAA_STEPS = 12;
float fxaa_luma(vec2 uv) {
  return dot(src_at(uv).rgb, vec3(0.299, 0.587, 0.114));
}
float fxaa_step(int i) {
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
void main() {
  vec2 rcp = u_rt.xy;
  vec2 pos_m = v_uv;
  vec4 rgb_m = src_at(pos_m);
  float luma_m = dot(rgb_m.rgb, vec3(0.299, 0.587, 0.114));
  float luma_s = fxaa_luma(pos_m + vec2(0.0, 1.0) * rcp);
  float luma_e = fxaa_luma(pos_m + vec2(1.0, 0.0) * rcp);
  float luma_n = fxaa_luma(pos_m + vec2(0.0, -1.0) * rcp);
  float luma_w = fxaa_luma(pos_m + vec2(-1.0, 0.0) * rcp);
  float range_max = max(max(luma_n, luma_w), max(luma_e, max(luma_s, luma_m)));
  float range_min = min(min(luma_n, luma_w), min(luma_e, min(luma_s, luma_m)));
  float range = range_max - range_min;
  if (range < max(FXAA_EDGE_THRESHOLD_MIN, range_max * FXAA_EDGE_THRESHOLD)) {
    o_color = vec4(rgb_m.rgb, 1.0);
    return;
  }
  float luma_nw = fxaa_luma(pos_m + vec2(-1.0, -1.0) * rcp);
  float luma_se = fxaa_luma(pos_m + vec2(1.0, 1.0) * rcp);
  float luma_ne = fxaa_luma(pos_m + vec2(1.0, -1.0) * rcp);
  float luma_sw = fxaa_luma(pos_m + vec2(-1.0, 1.0) * rcp);

  float luma_ns = luma_n + luma_s;
  float luma_we = luma_w + luma_e;
  float edge_horz1 = -2.0 * luma_m + luma_ns;
  float edge_vert1 = -2.0 * luma_m + luma_we;
  float luma_nese = luma_ne + luma_se;
  float luma_nwne = luma_nw + luma_ne;
  float edge_horz2 = -2.0 * luma_e + luma_nese;
  float edge_vert2 = -2.0 * luma_n + luma_nwne;
  float luma_nwsw = luma_nw + luma_sw;
  float luma_swse = luma_sw + luma_se;
  float edge_horz3 = -2.0 * luma_w + luma_nwsw;
  float edge_vert3 = -2.0 * luma_s + luma_swse;
  float edge_horz = abs(edge_horz3) + abs(edge_horz1) * 2.0 + abs(edge_horz2);
  float edge_vert = abs(edge_vert3) + abs(edge_vert1) * 2.0 + abs(edge_vert2);
  bool horz_span = edge_horz >= edge_vert;

  float subpix_a = (luma_ns + luma_we) * 2.0 + luma_nwsw + luma_nese;
  float subpix_b = subpix_a * (1.0 / 12.0) - luma_m;
  float subpix_c = clamp(abs(subpix_b) / range, 0.0, 1.0);
  float subpix_f = (-2.0 * subpix_c + 3.0) * subpix_c * subpix_c;
  float subpix_h = subpix_f * subpix_f * FXAA_SUBPIX;

  float length_sign = rcp.x;
  if (!horz_span) {
    luma_n = luma_w;
    luma_s = luma_e;
  } else {
    length_sign = rcp.y;
  }
  float gradient_n = luma_n - luma_m;
  float gradient_s = luma_s - luma_m;
  bool pair_n = abs(gradient_n) >= abs(gradient_s);
  float gradient = max(abs(gradient_n), abs(gradient_s));
  float luma_nn = luma_n + luma_m;
  if (pair_n) {
    length_sign = -length_sign;
  } else {
    luma_nn = luma_s + luma_m;
  }

  vec2 pos_b = pos_m;
  vec2 off_np = vec2(0.0, rcp.y);
  if (horz_span) {
    off_np = vec2(rcp.x, 0.0);
    pos_b.y = pos_b.y + length_sign * 0.5;
  } else {
    pos_b.x = pos_b.x + length_sign * 0.5;
  }
  float gradient_scaled = gradient * 0.25;
  float luma_mm = luma_m - luma_nn * 0.5;
  bool luma_mltzero = luma_mm < 0.0;

  vec2 pos_n = pos_b - off_np * fxaa_step(0);
  vec2 pos_p = pos_b + off_np * fxaa_step(0);
  float luma_end_n = fxaa_luma(pos_n) - luma_nn * 0.5;
  float luma_end_p = fxaa_luma(pos_p) - luma_nn * 0.5;
  bool done_n = abs(luma_end_n) >= gradient_scaled;
  bool done_p = abs(luma_end_p) >= gradient_scaled;
  if (!done_n) {
    pos_n = pos_n - off_np * fxaa_step(1);
  }
  if (!done_p) {
    pos_p = pos_p + off_np * fxaa_step(1);
  }
  for (int i = 2; i < FXAA_STEPS; i = i + 1) {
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

  float dst_n = pos_m.x - pos_n.x;
  float dst_p = pos_p.x - pos_m.x;
  if (!horz_span) {
    dst_n = pos_m.y - pos_n.y;
    dst_p = pos_p.y - pos_m.y;
  }
  bool good_span_n = (luma_end_n < 0.0) != luma_mltzero;
  bool good_span_p = (luma_end_p < 0.0) != luma_mltzero;
  float span_length = dst_p + dst_n;
  bool direction_n = dst_n < dst_p;
  float dst = min(dst_n, dst_p);
  bool good_span = good_span_p;
  if (direction_n) {
    good_span = good_span_n;
  }
  float pixel_offset = 0.0;
  if (good_span) {
    pixel_offset = dst * (-1.0 / span_length) + 0.5;
  }
  float offset = max(pixel_offset, subpix_h);
  if (horz_span) {
    pos_m.y = pos_m.y + offset * length_sign;
  } else {
    pos_m.x = pos_m.x + offset * length_sign;
  }
  o_color = vec4(src_at(pos_m).rgb, 1.0);
}`;

  const SMAA_COMMON = `
const float SMAA_THRESHOLD = 0.1;
const float SMAA_MAX_SEARCH_STEPS = 16.0;
const float SMAA_MAX_SEARCH_STEPS_DIAG = 8.0;
const float SMAA_CORNER_ROUNDING_NORM = 0.25;
const float SMAA_LOCAL_CONTRAST_FACTOR = 2.0;
const float SMAA_AREATEX_MAX_DISTANCE = 16.0;
const float SMAA_AREATEX_MAX_DISTANCE_DIAG = 20.0;
const vec2 SMAA_AREATEX_PIXEL = vec2(1.0 / 160.0, 1.0 / 560.0);
const vec2 SMAA_SEARCHTEX_SIZE = vec2(66.0, 33.0);
const vec2 SMAA_SEARCHTEX_PACKED = vec2(64.0, 16.0);
float smaa_luma(vec2 uv) {
  return dot(src_at(uv).rgb, vec3(0.2126, 0.7152, 0.0722));
}`;

  const FS_SMAA_EDGE = `#version 300 es
precision highp float;
${COMMON}
${SMAA_COMMON}
void main() {
  vec2 t = u_rt.xy;
  vec2 uv = v_uv;
  float l = smaa_luma(uv);
  float l_left = smaa_luma(uv + vec2(-1.0, 0.0) * t);
  float l_top = smaa_luma(uv + vec2(0.0, -1.0) * t);
  vec2 delta_lt = abs(vec2(l, l) - vec2(l_left, l_top));
  vec2 edges = step(vec2(SMAA_THRESHOLD, SMAA_THRESHOLD), delta_lt);
  if (dot(edges, vec2(1.0, 1.0)) == 0.0) {
    discard;
  }
  float l_right = smaa_luma(uv + vec2(1.0, 0.0) * t);
  float l_bottom = smaa_luma(uv + vec2(0.0, 1.0) * t);
  vec2 delta_rb = abs(vec2(l, l) - vec2(l_right, l_bottom));
  vec2 max_delta = max(delta_lt, delta_rb);
  float l_leftleft = smaa_luma(uv + vec2(-2.0, 0.0) * t);
  float l_toptop = smaa_luma(uv + vec2(0.0, -2.0) * t);
  vec2 delta_2 = abs(vec2(l_left, l_top) - vec2(l_leftleft, l_toptop));
  max_delta = max(max_delta, delta_2);
  float final_delta = max(max_delta.x, max_delta.y);
  edges = edges * step(vec2(final_delta, final_delta), SMAA_LOCAL_CONTRAST_FACTOR * delta_lt);
  o_color = vec4(edges, 0.0, 0.0);
}`;

  const FS_SMAA_WEIGHT = `#version 300 es
precision highp float;
${COMMON}
${SMAA_COMMON}
vec4 smaa_decode_diag(vec4 e) {
  vec4 r = e;
  r.x = r.x * abs(5.0 * r.x - 5.0 * 0.75);
  r.z = r.z * abs(5.0 * r.z - 5.0 * 0.75);
  return round(r);
}
vec4 smaa_search_diag1(vec2 uv, vec2 dir) {
  vec4 coord = vec4(uv, -1.0, 1.0);
  vec3 t = vec3(u_rt.xy, 1.0);
  vec2 e = vec2(0.0, 0.0);
  for (;;) {
    if (!(coord.z < SMAA_MAX_SEARCH_STEPS_DIAG - 1.0 && coord.w > 0.9)) {
      break;
    }
    vec3 xyz = t * vec3(dir, 1.0) + coord.xyz;
    coord = vec4(xyz, coord.w);
    e = aux_at(coord.xy).rg;
    coord.w = dot(e, vec2(0.5, 0.5));
  }
  return vec4(coord.zw, e);
}
vec4 smaa_search_diag2(vec2 uv, vec2 dir) {
  vec4 coord = vec4(uv, -1.0, 1.0);
  coord.x = coord.x + 0.25 * u_rt.x;
  vec3 t = vec3(u_rt.xy, 1.0);
  vec2 e = vec2(0.0, 0.0);
  for (;;) {
    if (!(coord.z < SMAA_MAX_SEARCH_STEPS_DIAG - 1.0 && coord.w > 0.9)) {
      break;
    }
    vec3 xyz = t * vec3(dir, 1.0) + coord.xyz;
    coord = vec4(xyz, coord.w);
    e = smaa_decode_diag(vec4(aux_at(coord.xy).rg, 0.0, 0.0)).xy;
    coord.w = dot(e, vec2(0.5, 0.5));
  }
  return vec4(coord.zw, e);
}
vec2 smaa_area_diag(vec2 dist, vec2 e) {
  vec2 tc = vec2(SMAA_AREATEX_MAX_DISTANCE_DIAG, SMAA_AREATEX_MAX_DISTANCE_DIAG) * e + dist;
  tc = SMAA_AREATEX_PIXEL * tc + 0.5 * SMAA_AREATEX_PIXEL;
  tc.x = tc.x + 0.5;
  return textureLod(u_area, tc, 0.0).rg;
}
vec2 smaa_diag_weights(vec2 uv, vec2 e) {
  vec2 t = u_rt.xy;
  vec2 weights = vec2(0.0, 0.0);
  vec4 d = vec4(0.0, 0.0, 0.0, 0.0);
  if (e.x > 0.0) {
    vec4 r = smaa_search_diag1(uv, vec2(-1.0, 1.0));
    d.x = r.x + float(r.w > 0.9);
    d.z = r.y;
  }
  vec4 r2 = smaa_search_diag1(uv, vec2(1.0, -1.0));
  d.y = r2.x;
  d.w = r2.y;
  if (d.x + d.y > 2.0) {
    vec4 coords = vec4(-d.x + 0.25, d.x, d.y, -d.y - 0.25) * vec4(t, t) + vec4(uv, uv);
    vec4 c0 = vec4(
      aux_at(coords.xy + vec2(-1.0, 0.0) * t).rg,
      aux_at(coords.zw + vec2(1.0, 0.0) * t).rg);
    vec4 dc = smaa_decode_diag(c0);
    vec4 c = vec4(dc.y, dc.x, dc.w, dc.z);
    vec2 cc = vec2(2.0, 2.0) * c.xz + c.yw;
    if (d.z >= 0.9) {
      cc.x = 0.0;
    }
    if (d.w >= 0.9) {
      cc.y = 0.0;
    }
    weights = weights + smaa_area_diag(d.xy, cc);
  }
  vec4 r3 = smaa_search_diag2(uv, vec2(-1.0, -1.0));
  d.x = r3.x;
  d.z = r3.y;
  if (aux_at(uv + vec2(1.0, 0.0) * t).r > 0.0) {
    vec4 r4 = smaa_search_diag2(uv, vec2(1.0, 1.0));
    d.y = r4.x + float(r4.w > 0.9);
    d.w = r4.y;
  } else {
    d.y = 0.0;
    d.w = 0.0;
  }
  if (d.x + d.y > 2.0) {
    vec4 coords = vec4(-d.x, -d.x, d.y, d.y) * vec4(t, t) + vec4(uv, uv);
    vec4 c = vec4(
      aux_at(coords.xy + vec2(-1.0, 0.0) * t).g,
      aux_at(coords.xy + vec2(0.0, -1.0) * t).r,
      aux_at(coords.zw + vec2(1.0, 0.0) * t).gr);
    vec2 cc = vec2(2.0, 2.0) * c.xz + c.yw;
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
float smaa_search_length(vec2 e, float offset) {
  vec2 scale = SMAA_SEARCHTEX_SIZE * vec2(0.5, -1.0);
  vec2 bias = SMAA_SEARCHTEX_SIZE * vec2(offset, 1.0);
  scale = scale + vec2(-1.0, 1.0);
  bias = bias + vec2(0.5, -0.5);
  scale = scale / SMAA_SEARCHTEX_PACKED;
  bias = bias / SMAA_SEARCHTEX_PACKED;
  return textureLod(u_search, scale * e + bias, 0.0).r;
}
float smaa_search_x_left(vec2 uv, float end) {
  vec2 tc = uv;
  vec2 e = vec2(0.0, 1.0);
  for (;;) {
    if (!(tc.x > end && e.y > 0.8281 && e.x == 0.0)) {
      break;
    }
    e = aux_at(tc).rg;
    tc = -vec2(2.0, 0.0) * u_rt.xy + tc;
  }
  float offset = -(255.0 / 127.0) * smaa_search_length(e, 0.0) + 3.25;
  return u_rt.x * offset + tc.x;
}
float smaa_search_x_right(vec2 uv, float end) {
  vec2 tc = uv;
  vec2 e = vec2(0.0, 1.0);
  for (;;) {
    if (!(tc.x < end && e.y > 0.8281 && e.x == 0.0)) {
      break;
    }
    e = aux_at(tc).rg;
    tc = vec2(2.0, 0.0) * u_rt.xy + tc;
  }
  float offset = -(255.0 / 127.0) * smaa_search_length(e, 0.5) + 3.25;
  return -u_rt.x * offset + tc.x;
}
float smaa_search_y_up(vec2 uv, float end) {
  vec2 tc = uv;
  vec2 e = vec2(1.0, 0.0);
  for (;;) {
    if (!(tc.y > end && e.x > 0.8281 && e.y == 0.0)) {
      break;
    }
    e = aux_at(tc).rg;
    tc = -vec2(0.0, 2.0) * u_rt.xy + tc;
  }
  float offset = -(255.0 / 127.0) * smaa_search_length(e.yx, 0.0) + 3.25;
  return u_rt.y * offset + tc.y;
}
float smaa_search_y_down(vec2 uv, float end) {
  vec2 tc = uv;
  vec2 e = vec2(1.0, 0.0);
  for (;;) {
    if (!(tc.y < end && e.x > 0.8281 && e.y == 0.0)) {
      break;
    }
    e = aux_at(tc).rg;
    tc = vec2(0.0, 2.0) * u_rt.xy + tc;
  }
  float offset = -(255.0 / 127.0) * smaa_search_length(e.yx, 0.5) + 3.25;
  return -u_rt.y * offset + tc.y;
}
vec2 smaa_area(vec2 dist, float e1, float e2) {
  vec2 tc = vec2(SMAA_AREATEX_MAX_DISTANCE, SMAA_AREATEX_MAX_DISTANCE) * round(4.0 * vec2(e1, e2)) + dist;
  tc = SMAA_AREATEX_PIXEL * tc + 0.5 * SMAA_AREATEX_PIXEL;
  return textureLod(u_area, tc, 0.0).rg;
}
vec2 smaa_corner_h(vec2 weights, vec4 tc, vec2 d) {
  vec2 t = u_rt.xy;
  vec2 left_right = step(d.xy, d.yx);
  vec2 rounding = (1.0 - SMAA_CORNER_ROUNDING_NORM) * left_right;
  rounding = rounding / (left_right.x + left_right.y);
  vec2 factor = vec2(1.0, 1.0);
  factor.x = factor.x - rounding.x * aux_at(tc.xy + vec2(0.0, 1.0) * t).r;
  factor.x = factor.x - rounding.y * aux_at(tc.zw + vec2(1.0, 1.0) * t).r;
  factor.y = factor.y - rounding.x * aux_at(tc.xy + vec2(0.0, -2.0) * t).r;
  factor.y = factor.y - rounding.y * aux_at(tc.zw + vec2(1.0, -2.0) * t).r;
  return weights * clamp(factor, vec2(0.0, 0.0), vec2(1.0, 1.0));
}
vec2 smaa_corner_v(vec2 weights, vec4 tc, vec2 d) {
  vec2 t = u_rt.xy;
  vec2 left_right = step(d.xy, d.yx);
  vec2 rounding = (1.0 - SMAA_CORNER_ROUNDING_NORM) * left_right;
  rounding = rounding / (left_right.x + left_right.y);
  vec2 factor = vec2(1.0, 1.0);
  factor.x = factor.x - rounding.x * aux_at(tc.xy + vec2(1.0, 0.0) * t).g;
  factor.x = factor.x - rounding.y * aux_at(tc.zw + vec2(1.0, 1.0) * t).g;
  factor.y = factor.y - rounding.x * aux_at(tc.xy + vec2(-2.0, 0.0) * t).g;
  factor.y = factor.y - rounding.y * aux_at(tc.zw + vec2(-2.0, 1.0) * t).g;
  return weights * clamp(factor, vec2(0.0, 0.0), vec2(1.0, 1.0));
}
void main() {
  vec2 t = u_rt.xy;
  vec2 uv = v_uv;
  vec2 pixcoord = uv * u_rt.zw;
  vec4 offset0 = vec4(t, t) * vec4(-0.25, -0.125, 1.25, -0.125) + vec4(uv, uv);
  vec4 offset1 = vec4(t, t) * vec4(-0.125, -0.25, -0.125, 1.25) + vec4(uv, uv);
  vec4 offset2 = vec4(t.x, t.x, t.y, t.y) * vec4(-2.0, 2.0, -2.0, 2.0) * SMAA_MAX_SEARCH_STEPS
    + vec4(offset0.x, offset0.z, offset1.y, offset1.w);
  vec4 weights = vec4(0.0, 0.0, 0.0, 0.0);
  vec2 e = aux_at(uv).rg;
  if (e.y > 0.0) {
    vec2 dw = smaa_diag_weights(uv, e);
    weights.x = dw.x;
    weights.y = dw.y;
    if (weights.x == -weights.y) {
      vec3 coords = vec3(0.0, 0.0, 0.0);
      coords.x = smaa_search_x_left(offset0.xy, offset2.x);
      coords.y = offset1.y;
      vec2 d = vec2(coords.x, 0.0);
      float e1 = aux_at(coords.xy).r;
      coords.z = smaa_search_x_right(offset0.zw, offset2.y);
      d.y = coords.z;
      d = abs(round(u_rt.zz * d - pixcoord.xx));
      vec2 sqrt_d = sqrt(d);
      float e2 = aux_at(coords.zy + vec2(1.0, 0.0) * t).r;
      vec2 w = smaa_area(sqrt_d, e1, e2);
      coords.y = uv.y;
      w = smaa_corner_h(w, coords.xyzy, d);
      weights.x = w.x;
      weights.y = w.y;
    } else {
      e.x = 0.0;
    }
  }
  if (e.x > 0.0) {
    vec3 coords = vec3(0.0, 0.0, 0.0);
    coords.y = smaa_search_y_up(offset1.xy, offset2.z);
    coords.x = offset0.x;
    vec2 d = vec2(coords.y, 0.0);
    float e1 = aux_at(coords.xy).g;
    coords.z = smaa_search_y_down(offset1.zw, offset2.w);
    d.y = coords.z;
    d = abs(round(u_rt.ww * d - pixcoord.yy));
    vec2 sqrt_d = sqrt(d);
    float e2 = aux_at(coords.xz + vec2(0.0, 1.0) * t).g;
    vec2 w = smaa_area(sqrt_d, e1, e2);
    coords.x = uv.x;
    w = smaa_corner_v(w, coords.xyxz, d);
    weights.z = w.x;
    weights.w = w.y;
  }
  o_color = weights;
}`;

  const FS_SMAA_BLEND = `#version 300 es
precision highp float;
${COMMON}
void main() {
  vec2 t = u_rt.xy;
  vec2 uv = v_uv;
  vec4 offset = vec4(t, t) * vec4(1.0, 0.0, 0.0, 1.0) + vec4(uv, uv);
  vec4 here = aux_at(uv);
  vec4 a = vec4(aux_at(offset.xy).a, aux_at(offset.zw).g, here.z, here.x);
  if (dot(a, vec4(1.0, 1.0, 1.0, 1.0)) < 1e-5) {
    o_color = vec4(src_at(uv).rgb, 1.0);
    return;
  }
  bool h = max(a.x, a.z) > max(a.y, a.w);
  vec4 blending_offset = vec4(0.0, a.y, 0.0, a.w);
  vec2 blending_weight = a.yw;
  if (h) {
    blending_offset = vec4(a.x, 0.0, a.z, 0.0);
    blending_weight = a.xz;
  }
  blending_weight = blending_weight / dot(blending_weight, vec2(1.0, 1.0));
  vec4 bc = blending_offset * vec4(t, -t) + vec4(uv, uv);
  vec4 c = blending_weight.x * src_at(bc.xy) + blending_weight.y * src_at(bc.zw);
  o_color = vec4(c.rgb, 1.0);
}`;

  const FS_FINISH = `#version 300 es
precision highp float;
${COMMON}
const float RCAS_LIMIT = 0.1875;
float rcas_luma2(vec3 c) {
  return c.b * 0.5 + (c.r * 0.5 + c.g);
}
vec3 rcas(vec2 uv, vec3 e, float sharpness) {
  vec2 t = u_rt.xy;
  vec3 b = src_at(uv + vec2(0.0, -1.0) * t).rgb;
  vec3 d = src_at(uv + vec2(-1.0, 0.0) * t).rgb;
  vec3 f = src_at(uv + vec2(1.0, 0.0) * t).rgb;
  vec3 h = src_at(uv + vec2(0.0, 1.0) * t).rgb;
  vec3 mn4 = min(min(b, d), min(f, h));
  vec3 mx4 = max(max(b, d), max(f, h));
  vec3 hit_min = min(mn4, e) / max(4.0 * mx4, vec3(1.0 / 65536.0));
  vec3 hit_max = (vec3(1.0) - max(mx4, e)) / min(4.0 * mn4 - vec3(4.0), vec3(-1.0 / 65536.0));
  vec3 lobe_rgb = max(-hit_min, hit_max);
  float lobe = max(-RCAS_LIMIT, min(max(lobe_rgb.r, max(lobe_rgb.g, lobe_rgb.b)), 0.0)) * sharpness;
  float bl = rcas_luma2(b);
  float dl = rcas_luma2(d);
  float el = rcas_luma2(e);
  float fl = rcas_luma2(f);
  float hl = rcas_luma2(h);
  float range = max(max(max(bl, dl), max(el, fl)), hl) - min(min(min(bl, dl), min(el, fl)), hl);
  float nz = 0.25 * bl + 0.25 * dl + 0.25 * fl + 0.25 * hl - el;
  nz = clamp(abs(nz) / max(range, 1.0 / 65536.0), 0.0, 1.0);
  nz = -0.5 * nz + 1.0;
  lobe = lobe * nz;
  float rcp_l = 1.0 / (4.0 * lobe + 1.0);
  vec3 c = (lobe * b + lobe * d + lobe * h + lobe * f + e) * rcp_l;
  return clamp(c, vec3(0.0), vec3(1.0));
}
vec3 grade(vec3 c) {
  vec3 x = pow(max(c, vec3(0.0)), vec3(u_tint.w)) * u_tint.rgb;
  float l = dot(x, vec3(0.2126, 0.7152, 0.0722));
  float sat = clamp(max(x.r, max(x.g, x.b)) - min(x.r, min(x.g, x.b)), 0.0, 1.0);
  float k = u_look.y * (1.0 + u_look.x * (1.0 - sat));
  x = clamp(vec3(l) + (x - vec3(l)) * k, vec3(0.0), vec3(1.0));
  vec3 s = x * x * (vec3(3.0) - 2.0 * x);
  return x + (s - x) * u_look.z;
}
void main() {
  vec3 c = src_at(v_uv).rgb;
  if (u_sharp.x > 0.0) {
    c = rcas(v_uv, c, u_sharp.x);
  }
  if (u_sharp.y > 0.5) {
    c = grade(c);
  }
  o_color = vec4(c, 1.0);
}`;

  function compile(gl, type, src) {
    const s = gl.createShader(type);
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
      const log = gl.getShaderInfoLog(s);
      gl.deleteShader(s);
      throw new Error('post-fx shader: ' + log);
    }
    return s;
  }

  function link(gl, vs, fsSrc) {
    const fs = compile(gl, gl.FRAGMENT_SHADER, fsSrc);
    const p = gl.createProgram();
    gl.attachShader(p, vs);
    gl.attachShader(p, fs);
    gl.linkProgram(p);
    gl.deleteShader(fs);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) {
      throw new Error('post-fx program: ' + gl.getProgramInfoLog(p));
    }
    const loc = {};
    for (const n of ['u_rt', 'u_sharp', 'u_tint', 'u_look', 'u_src', 'u_aux', 'u_area', 'u_search']) {
      loc[n] = gl.getUniformLocation(p, n);
    }
    return { p, loc };
  }

  class PostFxPass {
    /* `luts` is `{ area, search }`: SMAA's lookup tables as byte arrays
     * (`play_smaa_area_tex`, `play_smaa_search_tex`), or `null` - SMAA then
     * draws FXAA instead. */
    constructor(gl, luts) {
      this.gl = gl;
      const vs = compile(gl, gl.VERTEX_SHADER, VS);
      this.fxaa = link(gl, vs, FS_FXAA);
      this.finish = link(gl, vs, FS_FINISH);
      this.smaa = null;
      if (luts && luts.area && luts.search
          && luts.area.length === AREA_W * AREA_H * 2
          && luts.search.length === SEARCH_W * SEARCH_H) {
        this.smaa = {
          edge: link(gl, vs, FS_SMAA_EDGE),
          weight: link(gl, vs, FS_SMAA_WEIGHT),
          blend: link(gl, vs, FS_SMAA_BLEND),
          area: this._lut(AREA_W, AREA_H, gl.RG8, gl.RG, luts.area),
          search: this._lut(SEARCH_W, SEARCH_H, gl.R8, gl.RED, luts.search),
        };
      }
      gl.deleteShader(vs);
      this.vao = gl.createVertexArray();
      this.targets = null;
      /* The scene copy's format, settled on the first blit as bloom's is
       * (`webgl-bloom.js`). */
      this.sceneRgb = null;
      const attrs = gl.getContextAttributes();
      this.preferRgb = !(attrs && attrs.alpha);
    }

    _lut(w, h, internal, format, bytes) {
      const gl = this.gl;
      const tex = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, tex);
      const flip = gl.getParameter(gl.UNPACK_FLIP_Y_WEBGL);
      const align = gl.getParameter(gl.UNPACK_ALIGNMENT);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
      gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
      gl.texImage2D(gl.TEXTURE_2D, 0, internal, w, h, 0, format, gl.UNSIGNED_BYTE,
        bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes));
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, flip);
      gl.pixelStorei(gl.UNPACK_ALIGNMENT, align);
      this._filter();
      gl.bindTexture(gl.TEXTURE_2D, null);
      return tex;
    }

    _filter() {
      const gl = this.gl;
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    }

    _target(w, h, internal, format) {
      const gl = this.gl;
      const tex = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texImage2D(gl.TEXTURE_2D, 0, internal, w, h, 0, format, gl.UNSIGNED_BYTE, null);
      this._filter();
      const fbo = gl.createFramebuffer();
      gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      return { tex, fbo, w, h };
    }

    _sceneTarget(w, h, rgb) {
      const gl = this.gl;
      return rgb ? this._target(w, h, gl.RGB8, gl.RGB) : this._target(w, h, gl.RGBA8, gl.RGBA);
    }

    _free() {
      const gl = this.gl;
      if (!this.targets) return;
      for (const t of [this.targets.scene, this.targets.tmp, this.targets.edges, this.targets.weights]) {
        gl.deleteFramebuffer(t.fbo);
        gl.deleteTexture(t.tex);
      }
      this.targets = null;
    }

    _ensure(w, h) {
      if (this.targets && this.targets.w === w && this.targets.h === h) return;
      this._free();
      const gl = this.gl;
      this.targets = {
        w, h,
        scene: this._sceneTarget(w, h, this.sceneRgb === null ? this.preferRgb : this.sceneRgb),
        tmp: this._target(w, h, gl.RGBA8, gl.RGBA),
        edges: this._target(w, h, gl.RG8, gl.RG),
        weights: this._target(w, h, gl.RGBA8, gl.RGBA),
      };
    }

    _blitScene(w, h) {
      const gl = this.gl;
      while (gl.getError() !== gl.NO_ERROR) { /* drain */ }
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
      gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, this.targets.scene.fbo);
      gl.blitFramebuffer(0, 0, w, h, 0, 0, w, h, gl.COLOR_BUFFER_BIT, gl.NEAREST);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      return gl.getError() === gl.NO_ERROR;
    }

    _copyScene(w, h) {
      if (this._blitScene(w, h)) {
        if (this.sceneRgb === null) this.sceneRgb = this.preferRgb;
        return true;
      }
      if (this.sceneRgb !== null) return false;
      const gl = this.gl;
      this.sceneRgb = !this.preferRgb;
      gl.deleteFramebuffer(this.targets.scene.fbo);
      gl.deleteTexture(this.targets.scene.tex);
      this.targets.scene = this._sceneTarget(w, h, this.sceneRgb);
      return this._blitScene(w, h);
    }

    /* One fullscreen pass of `prog` reading `src` (and `aux`) into `dst`
     * (`null` = the default framebuffer). */
    _pass(prog, words, src, aux, dst) {
      const gl = this.gl;
      const t = this.targets;
      gl.bindFramebuffer(gl.FRAMEBUFFER, dst ? dst.fbo : null);
      if (dst && (dst === t.edges || dst === t.weights)) {
        gl.clearColor(0, 0, 0, 0);
        gl.clear(gl.COLOR_BUFFER_BIT);
      }
      gl.useProgram(prog.p);
      const l = prog.loc;
      gl.uniform4f(l.u_rt, 1 / t.w, 1 / t.h, t.w, t.h);
      gl.uniform4f(l.u_sharp, words[1], words[2], 0, 0);
      gl.uniform4f(l.u_tint, words[4], words[5], words[6], words[7]);
      gl.uniform4f(l.u_look, words[8], words[9], words[10], words[11]);
      gl.uniform1i(l.u_src, 0);
      gl.uniform1i(l.u_aux, 1);
      gl.uniform1i(l.u_area, 2);
      gl.uniform1i(l.u_search, 3);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, src.tex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, aux ? aux.tex : null);
      if (this.smaa) {
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, this.smaa.area);
        gl.activeTexture(gl.TEXTURE3);
        gl.bindTexture(gl.TEXTURE_2D, this.smaa.search);
      }
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    }

    /* Post-process the frame in the default framebuffer. `words` is the
     * engine's 12-word packet (`play_post_fx_params`). Returns `false`
     * when nothing is on. */
    draw(words) {
      const gl = this.gl;
      if (!words || words.length < 12) return false;
      let aa = words[0] | 0;
      if (aa === 2 && !this.smaa) aa = 1;
      const finishes = words[1] > 0 || words[2] > 0.5;
      if (aa === 0 && !finishes) return false;
      const w = gl.drawingBufferWidth, h = gl.drawingBufferHeight;
      if (!(w > 0 && h > 0)) return false;
      this._ensure(w, h);
      const t = this.targets;
      const viewport = gl.getParameter(gl.VIEWPORT);
      const scissor = gl.isEnabled(gl.SCISSOR_TEST);
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.DEPTH_TEST);
      gl.depthMask(false);
      gl.disable(gl.CULL_FACE);
      gl.disable(gl.BLEND);
      const restore = () => {
        gl.bindVertexArray(null);
        for (let u = 3; u >= 0; u--) {
          gl.activeTexture(gl.TEXTURE0 + u);
          gl.bindTexture(gl.TEXTURE_2D, null);
        }
        gl.enable(gl.DEPTH_TEST);
        gl.depthMask(true);
        gl.viewport(viewport[0], viewport[1], viewport[2], viewport[3]);
        if (scissor) gl.enable(gl.SCISSOR_TEST);
      };
      if (!this._copyScene(w, h)) {
        restore();
        throw new Error('post-fx: the frame cannot be copied on this driver');
      }
      gl.bindVertexArray(this.vao);
      gl.viewport(0, 0, w, h);
      const aaOut = finishes ? t.tmp : null;
      if (aa === 1) {
        this._pass(this.fxaa, words, t.scene, null, aaOut);
      } else if (aa === 2) {
        this._pass(this.smaa.edge, words, t.scene, null, t.edges);
        this._pass(this.smaa.weight, words, t.scene, t.edges, t.weights);
        this._pass(this.smaa.blend, words, t.scene, t.weights, aaOut);
      }
      if (finishes) {
        this._pass(this.finish, words, aa === 0 ? t.scene : t.tmp, null, null);
      }
      restore();
      return true;
    }

    dispose() {
      const gl = this.gl;
      this._free();
      gl.deleteProgram(this.fxaa.p);
      gl.deleteProgram(this.finish.p);
      if (this.smaa) {
        gl.deleteProgram(this.smaa.edge.p);
        gl.deleteProgram(this.smaa.weight.p);
        gl.deleteProgram(this.smaa.blend.p);
        gl.deleteTexture(this.smaa.area);
        gl.deleteTexture(this.smaa.search);
      }
      gl.deleteVertexArray(this.vao);
    }
  }

  window.LegaiaPostFxPass = PostFxPass;
})();
