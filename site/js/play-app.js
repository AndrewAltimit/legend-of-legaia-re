/* Play the port in the browser.
 *
 * The WASM side (`LegaiaRuntime`) is the *engine*: a real `SceneHost` running
 * the field VM, the free-movement controller against the scene's walkability
 * grid, floor-height sampling, NPC motion, the interaction probe, the dialogue
 * runner. This module is the *shell*: keyboard -> PSX pad word, one engine tick
 * per animation frame, and a draw of whatever the engine reports.
 *
 * Rendering reuses the shared `TmdRenderer` scene path (the same plumbing the
 * world-overview continents and the viewer's full-map button run on):
 *
 *   - static map   - terrain tiles + placed objects + the ground heightfield,
 *                    uploaded once per scene;
 *   - player       - one scene mesh whose positions are re-uploaded each frame
 *                    from the engine's live pose (idle / walk locomotion clip);
 *   - NPCs         - one scene mesh each, posed from the scene's ANM bundle and
 *                    drawn at the world's live NPC position / heading.
 *
 * Requires webgl-math.js + webgl-shaders.js + webgl-tmd.js to be loaded first.
 *
 * The page's script is split by job. This file holds the screen-space
 * primitive pass (ScreenPrimPass and its shaders) and declares PlayView - its
 * construction, scene entry, the run loop, audio and teardown. The rest of
 * the class body is installed onto it by the files the page loads directly
 * after (LegaiaUtil.installMethods, site-util.js):
 *
 *   play-view-scene-build.js the scene upload on entry: static map, ground,
 *                            player, NPCs, tile board
 *   play-view-input.js       keyboard / pad input, the pause menu, name
 *                            entry and shop sessions, the fishing toggle
 *   play-view-overlay.js     the 2D overlay canvas (menus, HUD, text wash)
 *   play-view-field-sync.js  per-frame field state the engine reports:
 *                            placement windows, floor waves, object moves
 *   play-view-frame.js       _frame, the staged frame state, screen
 *                            primitives, the fog volume, field effects
 *   play-view-battle.js      the battle branch of the frame
 *
 * Loaded before this file: play-view-constants.js (mesh-id spaces, VR scale,
 * pad aliases, occlusion geometry) and play-atlas-blitter.js (AtlasBlitter).
 */
(function () {
  'use strict';

  const {
    adoptPadBindings, VR_FP_FALLBACK_MESH_HEIGHT, VR_UNITS_PER_METER,
    PLAYER_MESH_ID, VAHN_HEIGHT_M, VR_FP_EYE_HEIGHT_M, A2R,
  } = window.LegaiaPlayShared;

  /* ------------------------------------------------------------------ */
  /* Screen-space PSX primitive pass (2D `POLY_FT4` / `POLY_GT4` quads).   */
  /* ------------------------------------------------------------------ */

  /* The 2D half of the PSX GPU, which this page did not have.
   *
   * The engine hands over a vertex/index/run triple built by the SHARED
   * `legaia_render_kernels::screen_prim` builder - the same code the native window
   * feeds to wgpu. Positions arrive already in NDC and the triangles already
   * in ordering-table order (farthest OT bucket first, LIFO within a bucket),
   * so there is nothing here to project and nothing here to sort: this class
   * uploads three arrays and issues one draw per run.
   *
   * The fragment path is the 3D VRAM-mesh decode with the texture-window
   * remap dropped (screen sprites never use GP0(E2)): 4/8/15-bpp texture
   * pages out of the same 1024x512 R16UI VRAM texture, CLUT lookup through
   * CBA, BGR555 -> RGBA, `0x0000` discarded. `flags` bit 0 picks textured vs
   * flat; `a_color` is a `/128` modulation factor on the textured path and a
   * straight `/255` colour on the flat one.
   *
   * The per-run blend state is NOT a table in this file - it is
   * `TmdRenderer._setSemiBlend`, the same four ABR equations the 3D blend
   * pass binds. A second copy here is precisely how the two halves of one
   * GPU model drift apart.
   *
   * See docs/tooling/host-drift.md for what this pass can and cannot draw. */
  const VS_SCREEN_PRIM = `#version 300 es
precision highp float;
precision highp int;

in vec2 a_pos;          /* already NDC - built by the shared Rust builder */
in vec2 a_uv;           /* texel coordinates inside the texture page */
in uvec2 a_cba_tsb;     /* GP0 CLUT base + texpage words */
in vec4 a_color;        /* textured: /128 factor. flat: /255 colour. */
in uint a_flags;        /* bit 0 = textured, bit 1 = depth-tested */
in float a_depth;       /* scene depth, read only with flags bit 1 */
/* The quad's own packet (screen_prim::QuadPacket), PSX rasterisation on the
 * native canvas only: corners in whole stage pixels, their texels and colour
 * bytes by channel. a_pkt_n is 0 without one. */
in ivec4 a_pkt_x;
in ivec4 a_pkt_y;
in uvec4 a_pkt_u;
in uvec4 a_pkt_v;
in uvec4 a_pkt_r;
in uvec4 a_pkt_g;
in uvec4 a_pkt_b;
in uint a_pkt_n;

flat out ivec4 v_pkt_x;
flat out ivec4 v_pkt_y;
flat out uvec4 v_pkt_u;
flat out uvec4 v_pkt_v;
flat out uvec4 v_pkt_r;
flat out uvec4 v_pkt_g;
flat out uvec4 v_pkt_b;
flat out uint v_pkt_n;
/* The first corner's weight: zero across a quad's second half (v1, v2, v3),
 * which is how a fragment knows the half it was rasterised for. */
out float v_first_corner;
out vec2 v_uv;
flat out uvec2 v_cba_tsb;
out vec4 v_color;
flat out uint v_flags;
out float v_log_depth;

/* Log depth (LOG_DEPTH_GLSL in webgl-shaders.js): x = on, yz = the (a, b)
 * of ndc = a + b / w the engine projected these corners' depths through
 * (play_fx_depth_affine), so a corner's depth goes back to its exact w and
 * onto the scale the mesh program writes. x = 0 keeps the rasterised depth. */
uniform vec3 u_log_depth;
/* -1 while the pass draws upside down, else 1; and the tie nudge of a
 * textured (x) and an untextured (y) primitive when it does not. */
uniform float u_flip_y;
uniform vec2 u_tie;
${LOG_DEPTH_GLSL}

void main() {
  v_uv = a_uv;
  v_cba_tsb = a_cba_tsb;
  v_color = a_color;
  v_flags = a_flags;
  v_pkt_x = a_pkt_x;
  v_pkt_y = a_pkt_y;
  v_pkt_u = a_pkt_u;
  v_pkt_v = a_pkt_v;
  v_pkt_r = a_pkt_r;
  v_pkt_g = a_pkt_g;
  v_pkt_b = a_pkt_b;
  v_pkt_n = a_pkt_n;
  /* Every screen primitive is a quad of four vertices in packet order. */
  v_first_corner = gl_VertexID % 4 == 0 ? 1.0 : 0.0;
  /* A depth-tested quad (the overworld markers) carries the shared
   * view-projection's clip z / w - the value the 3D pass's gl_Position
   * produces for the same world point - so it hides behind nearer terrain.
   * Every other quad sits on the near plane (-1) and passes against any
   * scene depth, which is how it composited before the channel existed. */
  float z = (a_flags & 2u) != 0u ? a_depth : -1.0;
  /* The fill rule's tie on the native canvas (u_tie), or the whole pass
   * upside down (u_flip_y, ScreenPrimPass.drawRuns). */
  float tie = (a_flags & 1u) != 0u ? u_tie.x : u_tie.y;
  gl_Position = vec4(a_pos.x, (a_pos.y + tie) * u_flip_y, z, 1.0);
  v_log_depth = 0.0;
  if (u_log_depth.x > 0.5 && (a_flags & 2u) != 0u) {
    float den = a_depth - u_log_depth.y;
    v_log_depth = abs(den) > 0.0 ? logDepthOfW(u_log_depth.z / den) : 1.0;
    /* The far plane itself (the overworld sky band) is the clear value
     * exactly, so it lands only where the scene drew nothing - including
     * in front of nothing in the far-bucket slice just short of it. */
    if (a_depth >= 1.0) v_log_depth = 1.0;
  }
}
`;

  const FS_SCREEN_PRIM = `#version 300 es
precision highp float;
precision highp int;
precision highp usampler2D;

uniform usampler2D u_vram;

in vec2 v_uv;
flat in uvec2 v_cba_tsb;
in vec4 v_color;
flat in ivec4 v_pkt_x;
flat in ivec4 v_pkt_y;
flat in uvec4 v_pkt_u;
flat in uvec4 v_pkt_v;
flat in uvec4 v_pkt_r;
flat in uvec4 v_pkt_g;
flat in uvec4 v_pkt_b;
flat in uint v_pkt_n;
in float v_first_corner;
flat in uint v_flags;
in float v_log_depth;

out vec4 o_color;

uniform vec3 u_log_depth;
/* The blend run's ABR mode when PSX mode runs the GPU's 5-bit arithmetic,
 * -1 otherwise (TmdRenderer._setSemiBlend stages it; the native overlay
 * shader's blend_out). */
uniform int u_semi_mode;
/* Which half of a semi-transparent run this draw is (PSX semi-transparency
 * is per texel: inside an ABE prim only the STP-set texels blend, an
 * STP-clear texel draws opaque; an untextured ABE prim blends every pixel).
 * 0 = an opaque run, everything draws; 1 = the semi run's opaque half, only
 * the textured prims' STP-clear texels; 2 = its blend half, the rest. */
uniform int u_stp_pass;
/* The framebuffer's height: the dither matrix's rows run top-down, the
 * native renderer's clip position, and gl_FragCoord counts from the bottom. */
uniform float u_fb_h;
uniform float u_flip_y;

/* The fragment's texel and colour: the host's own values, or the GPU's off
 * the quad's packet (gpuFragment). */
vec2 g_uv;
vec4 g_color;

/* The console's interpolator on one packet channel - engine-render's
 * gpu_interp: both gradients in q12, truncated, stepped from the corner the
 * GPU starts at off its value plus one half. */
int packetInterp(ivec3 x, ivec3 y, ivec3 a, ivec2 p) {
  int den = (x.y - x.x) * (y.z - y.y) - (x.z - x.y) * (y.y - y.x);
  int k = 0;
  if (x.y <= x.x) k = x.z <= x.y ? 2 : 1;
  else if (x.z < x.x) k = 2;
  if (den == 0) return a[k];
  int gx = ((a.y - a.x) * (y.z - y.y) - (a.z - a.y) * (y.y - y.x)) * 4096 / den;
  int gy = ((x.y - x.x) * (a.z - a.y) - (x.z - x.y) * (a.y - a.x)) * 4096 / den;
  return (a[k] * 4096 + 2048 + gx * (p.x - x[k]) + gy * (p.y - y[k])) >> 12;
}

/* engine-render's gpu_fragment, its console arm. */
void gpuFragment() {
  g_uv = v_uv;
  g_color = v_color;
  if (v_pkt_n == 6u) {
    /* The quad's own texels (screen_prim::texel_bounds): a pixel centre on
     * its edge must not read the one packed before them. */
    g_uv = clamp(v_uv, vec2(float(v_pkt_u.x), float(v_pkt_v.x)),
                 vec2(float(v_pkt_u.y), float(v_pkt_v.y)) + 0.99609375);
    return;
  }
  if (v_pkt_n != 4u) return;
  ivec2 p = ivec2(int(gl_FragCoord.x),
                  int(u_flip_y < 0.0 ? gl_FragCoord.y : u_fb_h - gl_FragCoord.y));
  ivec2 e = ivec2(v_pkt_x.z - v_pkt_x.y, v_pkt_y.z - v_pkt_y.y);
  int here = e.x * (p.y - v_pkt_y.y) - e.y * (p.x - v_pkt_x.y);
  int apex = e.x * (v_pkt_y.x - v_pkt_y.y) - e.y * (v_pkt_x.x - v_pkt_x.y);
  int far = e.x * (v_pkt_y.w - v_pkt_y.y) - e.y * (v_pkt_x.w - v_pkt_x.y);
  bool second = (here != 0 && apex != 0 && (here < 0) != (apex < 0)) || (apex == 0 && far != 0);
  if ((apex < 0 && far < 0) || (apex > 0 && far > 0)) {
    /* A folded quad (quad_folded): both halves lie on one side of the shared
     * edge and both are drawn, so each fragment keeps its own. */
    second = v_first_corner == 0.0;
  } else if (here == 0) {
    /* A pixel on the shared edge goes to the half on its right, or below it
     * on a level edge: the fill rule's (overlay_tie_second). */
    second = second || far * (e.y == 0 ? e.x : -e.y) > 0;
  }
  ivec3 x = second ? v_pkt_x.yzw : v_pkt_x.xyz;
  ivec3 y = second ? v_pkt_y.yzw : v_pkt_y.xyz;
  bool textured = (v_flags & 1u) != 0u;
  if (textured) {
    ivec4 u4 = ivec4(v_pkt_u), v4 = ivec4(v_pkt_v);
    g_uv = vec2(float(packetInterp(x, y, second ? u4.yzw : u4.xyz, p) & 255),
                float(packetInterp(x, y, second ? v4.yzw : v4.xyz, p) & 255)) + 0.5;
  }
  if ((v_flags & 4u) != 0u) {
    ivec4 r = ivec4(v_pkt_r), g = ivec4(v_pkt_g), b = ivec4(v_pkt_b);
    ivec3 c = ivec3(packetInterp(x, y, second ? r.yzw : r.xyz, p),
                    packetInterp(x, y, second ? g.yzw : g.xyz, p),
                    packetInterp(x, y, second ? b.yzw : b.xyz, p));
    g_color = vec4(vec3(clamp(c, 0, 255)) / (textured ? 128.0 : 255.0), v_color.a);
  }
}

vec4 bgr555_to_rgba(uint c) {
  float r = float(c & 31u) / 31.0;
  float g = float((c >> 5u) & 31u) / 31.0;
  float b = float((c >> 10u) & 31u) / 31.0;
  uint stp = (c >> 15u) & 1u;
  float a = (c == 0u && stp == 0u) ? 0.0 : 1.0;
  return vec4(r, g, b, a);
}

uint fetch_vram_word(vec2 uv, uint cba, uint tsb) {
  uint u_pix = uint(max(uv.x, 0.0)) & 255u;
  uint v_pix = uint(max(uv.y, 0.0)) & 255u;
  uint tpage_x = (tsb & 15u) * 64u;
  uint tpage_y = ((tsb >> 4u) & 1u) * 256u;
  uint depth   = (tsb >> 7u) & 3u;   /* 0=4bpp, 1=8bpp, 2=15bpp */
  if (depth == 0u) {
    int vx = int(tpage_x + (u_pix >> 2u));
    int vy = int(tpage_y + v_pix);
    uint word = texelFetch(u_vram, ivec2(vx, vy), 0).r;
    uint nibble = u_pix & 3u;
    uint pal_idx = (word >> (nibble * 4u)) & 15u;
    int cx = int((cba & 63u) * 16u + pal_idx);
    int cy = int((cba >> 6u) & 511u);
    return texelFetch(u_vram, ivec2(cx, cy), 0).r;
  } else if (depth == 1u) {
    int vx = int(tpage_x + (u_pix >> 1u));
    int vy = int(tpage_y + v_pix);
    uint word = texelFetch(u_vram, ivec2(vx, vy), 0).r;
    uint byte_sel = u_pix & 1u;
    uint pal_idx = (word >> (byte_sel * 8u)) & 255u;
    int cx = int((cba & 63u) * 16u + pal_idx);
    int cy = int((cba >> 6u) & 511u);
    return texelFetch(u_vram, ivec2(cx, cy), 0).r;
  }
  int vx = int(tpage_x + u_pix);
  int vy = int(tpage_y + v_pix);
  return texelFetch(u_vram, ivec2(vx, vy), 0).r;
}

/* The PSX texture blend at the framebuffer's 5-bit depth - the twin of
 * engine-render's psx_texture_blend (legaia_render_kernels::screen_prim::
 * psx_texture_blend): (t5 * c8) >> 7, saturated at 31, so a dim packet
 * colour drops a faint texel to zero. Exact at the neutral 0x80. It is what
 * keeps the additive overworld fog sheets sparse. */
vec3 psxTextureBlend(vec3 texel, vec3 factor) {
  uvec3 t5 = uvec3(round(texel * 31.0));
  uvec3 c8 = uvec3(round(clamp(factor, vec3(0.0), vec3(255.0 / 128.0)) * 128.0));
  return vec3(min((t5 * c8) >> 7u, uvec3(31u))) / 31.0;
}

/* Whether the fragment's polygon takes the console's ordered dither - the
 * native overlay shader's poly_dithered (screen_prim::dithers_opaque_write): a
 * POLY_G4 / POLY_GT4 (flags bit 2, bit 4 clear) or a flat textured POLY_FT4 behind the 2D
 * chrome (bit 3), since the console dithers every texture-blended polygon.
 * The engine stamps the console's dither bit (screen_prim::FLAG_CONSOLE_DITHER,
 * bit 11) on the stream only under PSX mode with the draw mode's dither up
 * (screen_prim::psx_rule_flags). */
bool polyDithered() {
  return ((v_flags & 20u) == 4u || (v_flags & 8u) != 0u) && (v_flags & 0x800u) != 0u;
}

/* The polygon's 8-bit channel (an untextured quad's interpolated colour, a
 * textured one's modulated texel (t5 * c8) >> 4) through the 4x4 offset and
 * the cut to 5 bits. */
vec3 dithered5() {
  vec3 m = floor(clamp(g_color.rgb, 0.0, 1.0) * 255.0 + 0.5);
  if ((v_flags & 1u) != 0u) {
    uint word = fetch_vram_word(g_uv, v_cba_tsb.x, v_cba_tsb.y);
    vec3 t5 = round(bgr555_to_rgba(word).rgb * 31.0);
    vec3 c8 = floor(clamp(g_color.rgb, vec3(0.0), vec3(255.0 / 128.0)) * 128.0 + 0.5);
    m = min(floor(t5 * c8 / 16.0), vec3(255.0));
  }
  float dm[16] = float[16](${PSX_DITHER_MATRIX.map(glslFloat).join(', ')});
  int xi = int(gl_FragCoord.x) & 3;
  /* Upside down, the row from the bottom is the stage row. */
  int yi = (u_flip_y < 0.0 ? int(gl_FragCoord.y) : int(u_fb_h - gl_FragCoord.y)) & 3;
  return floor(clamp(m + dm[yi * 4 + xi], 0.0, 255.0) / 8.0);
}

vec4 opaqueOut(vec4 c) {
  if (!polyDithered()) return c;
  vec3 c5 = dithered5();
  return vec4((c5 * 8.0 + floor(c5 / 4.0)) / 255.0, c.a);
}

void main() {
  gpuFragment();
  gl_FragDepth = (u_log_depth.x > 0.5 && (v_flags & 2u) != 0u)
    ? v_log_depth : gl_FragCoord.z;
  if ((v_flags & 1u) != 0u) {
    uint word = fetch_vram_word(g_uv, v_cba_tsb.x, v_cba_tsb.y);
    if (word == 0u) discard;
    bool stp = (word & 0x8000u) != 0u;
    if ((u_stp_pass == 1 && stp) || (u_stp_pass == 2 && !stp)) discard;
    vec4 texel = bgr555_to_rgba(word);
    o_color = vec4(psxTextureBlend(texel.rgb, g_color.rgb), g_color.a * texel.a);
  } else {
    if (u_stp_pass == 1) discard;
    o_color = g_color;
  }
  /* The blend half in PSX mode writes its mode's term of the GPU's 5-bit
   * result (engine-render's psx_blend, "The GPU's 5-bit arithmetic"). */
  if (u_stp_pass == 2 && u_semi_mode >= 0) {
    vec3 f5 = min(floor(clamp(o_color.rgb, 0.0, 1.0) * 255.0 / 8.0 + 0.001), vec3(31.0));
    if (polyDithered()) f5 = dithered5();
    if (u_semi_mode == 0) o_color = vec4(f5 * (4.0 / 255.0), 1.0);
    else if (u_semi_mode == 3) o_color = vec4(floor(f5 / 4.0) * (8.0 / 255.0), 1.0);
    else o_color = vec4(f5 * (8.0 / 255.0), 1.0);
  } else if (u_stp_pass != 2) {
    /* An opaque write: an opaque run, or a semi run's STP-clear texels. */
    o_color = opaqueOut(o_color);
  }
}
`;

  /* The text-layer composite (`ScreenPrimPass.drawLayer`): one oversized
   * triangle over the viewport, sampling the 2D canvas texel for texel. */
  const VS_LAYER = `#version 300 es
out vec2 v_uv;
void main() {
  vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
  v_uv = p;
  gl_Position = vec4(p * 2.0 - 1.0, -1.0, 1.0);
}
`;
  const FS_LAYER = `#version 300 es
precision mediump float;
uniform sampler2D u_layer;
in vec2 v_uv;
out vec4 o_color;
void main() { o_color = texture(u_layer, v_uv); }
`;

  /* One row of the dialogue window's fill: the native text shader's
   * `dialog_fill`. Retail draws a dithered mode-0 POLY_G4 twice, which comes to
   * (B + 3F) >> 2 on 5-bit channels; source-over lands that in its 8-wide bin. */
  const FS_DIALOG_FILL = `#version 300 es
precision highp float;
uniform vec3 u_rgb;
uniform float u_fb_h;
out vec4 o_color;
void main() {
  float dm[16] = float[16](${PSX_DITHER_MATRIX.map(glslFloat).join(', ')});
  int xi = int(gl_FragCoord.x) & 3;
  int yi = int(u_fb_h - gl_FragCoord.y) & 3;
  vec3 f5 = floor(clamp(u_rgb + dm[yi * 4 + xi], 0.0, 255.0) / 8.0);
  o_color = vec4(f5 * (6.0 / 255.0), 0.7515);
}
`;

  /* The field readout's half-black plate in PSX mode: a mode-0 `POLY_F4` of
   * colour 0, `B >> 1` on 5-bit channels. Source-over at just over one half
   * keeps a bright odd background's low bits from rounding into the next bin:
   * the native text shader's HALF_BLACK_ALPHA (`1 -
   * psx_blend::MODE0_PSX_BLEND_CONSTANT`). */
  const FS_HALF_BLACK = `#version 300 es
precision highp float;
out vec4 o_color;
void main() {
  o_color = vec4(0.0, 0.0, 0.0, 0.5015);
}
`;

  /* Byte layout of `legaia_render_kernels::screen_prim::ScreenVertex`. Pinned on
   * the Rust side by `the_vertex_field_offsets_match_the_layout_hosts_read_as_bytes`
   * so a field reorder fails a test rather than a shader. */
  const SCREEN_VERTEX_STRIDE = 48;
  const SCREEN_VERTEX_OFF_POS = 0;
  const SCREEN_VERTEX_OFF_UV = 8;
  const SCREEN_VERTEX_OFF_CBA_TSB = 16;
  const SCREEN_VERTEX_OFF_COLOR = 24;
  const SCREEN_VERTEX_OFF_FLAGS = 40;
  const SCREEN_VERTEX_OFF_DEPTH = 44;
  /* Byte layout of `screen_prim::QuadPacket`: x and y at 0 and 8 (4 x i16), u,
   * v, r, g, b from 16 (4 x u8 each), n at 36. */
  const QUAD_PACKET_STRIDE = 40;

  /* Each vertex's quad packet (`screen_prim::quad_packet`) off a stream the
   * native canvas's moves are already on (`PlayView._psxScreenVertices`),
   * corners in that canvas's pixels (a widened view's is wider than 320). */
  function quadPackets(vertexBytes, width) {
    const vb = (vertexBytes.byteOffset & 3) ? vertexBytes.slice() : vertexBytes;
    const f = new Float32Array(vb.buffer, vb.byteOffset, vb.byteLength >> 2);
    const w = new Uint32Array(vb.buffer, vb.byteOffset, vb.byteLength >> 2);
    const S = SCREEN_VERTEX_STRIDE >> 2;
    const quads = Math.floor(f.length / (S * 4));
    const out = new ArrayBuffer(Math.floor(f.length / S) * QUAD_PACKET_STRIDE);
    const i16 = new Int16Array(out), u8 = new Uint8Array(out), u32 = new Uint32Array(out);
    const byte = (v) => Math.min(255, Math.max(0, Math.round(v)));
    for (let q = 0; q < quads; q++) {
      const at = q * 4 * S, to = q * 4 * QUAD_PACKET_STRIDE;
      const textured = (w[at + 10] & 1) !== 0;
      let whole = true;
      for (let c = 0; c < 4; c++) {
        const o = at + c * S;
        const x = (f[o] + 1) * 0.5 * width - 0.5, y = (1 - f[o + 1]) * 120 - 0.5;
        if (Math.abs(x - Math.round(x)) > 0.01 || Math.abs(y - Math.round(y)) > 0.01) { whole = false; break; }
        i16[(to >> 1) + c] = Math.round(x);
        i16[(to >> 1) + 4 + c] = Math.round(y);
        if (textured) {
          u8[to + 16 + c] = f[o + 2];
          u8[to + 20 + c] = f[o + 3];
        }
        for (let k = 0; k < 3; k++) u8[to + 24 + k * 4 + c] = byte(f[o + 6 + k] * (textured ? 128 : 255));
      }
      u32[(to >> 2) + 9] = whole ? 4 : 0;
      for (let c = 1; c < 4; c++) u8.copyWithin(to + c * QUAD_PACKET_STRIDE, to, to + QUAD_PACKET_STRIDE);
    }
    return u8;
  }

  /* Each vertex's quad packet on a clean frame: the first and last texels a
   * textured quad draws (`screen_prim::texel_bounds`, `n` =
   * `PACKET_TEXEL_CLAMP`), nothing for an untextured one. */
  const PACKET_TEXEL_CLAMP = 6;
  function quadTexelBounds(vertexBytes) {
    const vb = (vertexBytes.byteOffset & 3) ? vertexBytes.slice() : vertexBytes;
    const f = new Float32Array(vb.buffer, vb.byteOffset, vb.byteLength >> 2);
    const w = new Uint32Array(vb.buffer, vb.byteOffset, vb.byteLength >> 2);
    const S = SCREEN_VERTEX_STRIDE >> 2;
    const quads = Math.floor(f.length / (S * 4));
    const out = new ArrayBuffer(Math.floor(f.length / S) * QUAD_PACKET_STRIDE);
    const u8 = new Uint8Array(out), u32 = new Uint32Array(out);
    const byte = (v) => Math.min(255, Math.max(0, v));
    for (let q = 0; q < quads; q++) {
      const at = q * 4 * S, to = q * 4 * QUAD_PACKET_STRIDE;
      if ((w[at + 10] & 1) === 0) continue;
      for (let k = 0; k < 2; k++) {
        const o = at + 2 + k;
        const lo = Math.floor(Math.min(f[o], f[o + S], f[o + 2 * S], f[o + 3 * S]));
        const hi = Math.ceil(Math.max(f[o], f[o + S], f[o + 2 * S], f[o + 3 * S])) - 1;
        u8[to + 16 + k * 4] = byte(lo);
        u8[to + 17 + k * 4] = byte(Math.max(hi, lo));
      }
      u32[(to >> 2) + 9] = PACKET_TEXEL_CLAMP;
      for (let c = 1; c < 4; c++) u8.copyWithin(to + c * QUAD_PACKET_STRIDE, to, to + QUAD_PACKET_STRIDE);
    }
    return u8;
  }

  /* Whether two staged quads (two triangles each, `[x, y]` x 6) share
   * interior: some pair of their triangles with no separating edge normal,
   * projections that only touch counting as separated. A triangle wholly off
   * the clip square draws no pixel and meets nothing; a corner that is not
   * finite meets everything (`screen_prim::tris_meet`). Each side is a
   * `screenQuad`, whose per-triangle words are worked out once: a HUD's
   * chain of quads tests every pair, every frame. */
  function screenQuadsMeet(a, b) {
    for (let i = 0; i < 2; i++) {
      for (let j = 0; j < 2; j++) {
        if (screenTrisMeet(a, i, b, j)) return true;
      }
    }
    return false;
  }

  /* One quad's corners (`q`, `[x, y]` x 6, two triangles) and, per
   * triangle, whether its corners are all finite and whether it lies wholly
   * off the clip square. `axes` holds each edge's normal with the triangle's
   * own projection on it (four words an edge: nx, ny, lo, hi), in the f32
   * steps the native test takes, worked out on an edge's first use (`known`):
   * most pairs part on an early one. `upload` is the upload a kept record is
   * of (`_quadOf`). */
  function newScreenQuad() {
    return { q: new Float64Array(12), fin: [true, true], off: [false, false],
      axes: new Float64Array(24), known: 0, upload: 0 };
  }
  /* The rest of record `r` from its corners. */
  function screenQuad(r) {
    const q = r.q;
    r.known = 0;
    for (let t = 0; t < 2; t++) {
      const o = t * 6;
      const x0 = q[o], y0 = q[o + 1], x1 = q[o + 2], y1 = q[o + 3], x2 = q[o + 4], y2 = q[o + 5];
      r.fin[t] = Number.isFinite(x0) && Number.isFinite(y0) && Number.isFinite(x1)
        && Number.isFinite(y1) && Number.isFinite(x2) && Number.isFinite(y2);
      r.off[t] = (x0 >= 1 && x1 >= 1 && x2 >= 1) || (x0 <= -1 && x1 <= -1 && x2 <= -1)
        || (y0 >= 1 && y1 >= 1 && y2 >= 1) || (y0 <= -1 && y1 <= -1 && y2 <= -1);
    }
    return r;
  }
  function screenAxis(r, t, e) {
    const q = r.q, o = t * 6, f = e === 2 ? 0 : e + 1;
    const nx = Math.fround(q[o + f * 2 + 1] - q[o + e * 2 + 1]);
    const ny = Math.fround(q[o + e * 2] - q[o + f * 2]);
    const at = (t * 3 + e) * 4;
    r.axes[at] = nx;
    r.axes[at + 1] = ny;
    r.axes[at + 2] = screenSpanLo(q, o, nx, ny);
    r.axes[at + 3] = screenSpanHi(q, o, nx, ny);
    r.known |= 1 << (t * 3 + e);
  }
  function screenSpanLo(q, o, nx, ny) {
    let lo = Infinity;
    for (let k = 0; k < 3; k++) {
      const d = Math.fround(Math.fround(q[o + k * 2] * nx) + Math.fround(q[o + k * 2 + 1] * ny));
      if (d < lo) lo = d;
    }
    return lo;
  }
  function screenSpanHi(q, o, nx, ny) {
    let hi = -Infinity;
    for (let k = 0; k < 3; k++) {
      const d = Math.fround(Math.fround(q[o + k * 2] * nx) + Math.fround(q[o + k * 2 + 1] * ny));
      if (d > hi) hi = d;
    }
    return hi;
  }
  /* Triangle `i` of quad `a` against triangle `j` of quad `b`. */
  function screenTrisMeet(a, i, b, j) {
    if (!a.fin[i] || !b.fin[j]) return true;
    /* A triangle wholly off the clip square draws no pixel. */
    if (a.off[i] || b.off[j]) return false;
    for (let s = 0; s < 2; s++) {
      const own = s ? b : a, ot = s ? j : i;
      const other = s ? a : b, oo = (s ? i : j) * 6;
      for (let e = 0; e < 3; e++) {
        if (!(own.known & (1 << (ot * 3 + e)))) screenAxis(own, ot, e);
        const at = (ot * 3 + e) * 4;
        const nx = own.axes[at], ny = own.axes[at + 1];
        const lo = own.axes[at + 2], hi = own.axes[at + 3];
        let olo = Infinity, ohi = -Infinity;
        for (let k = 0; k < 3; k++) {
          const d = Math.fround(Math.fround(other.q[oo + k * 2] * nx) + Math.fround(other.q[oo + k * 2 + 1] * ny));
          if (d < olo) olo = d;
          if (d > ohi) ohi = d;
        }
        if (hi <= olo || ohi <= lo) return false;
      }
    }
    return true;
  }

  class ScreenPrimPass {
    /* Begin the pass's programs without waiting for them
     * (`TmdRenderer.startPrewarm`): its own and the 2D layers' under it. */
    static start(gl) {
      return [startProgram(gl, VS_SCREEN_PRIM, FS_SCREEN_PRIM),
        ...[FS_LAYER, FS_DIALOG_FILL, FS_HALF_BLACK].map((fs) => startProgram(gl, VS_LAYER, fs))];
    }

    /* `renderer` is the live TmdRenderer: this pass borrows its GL context,
     * its uploaded VRAM texture and its ABR blend table rather than keeping
     * a second copy of any of the three. `texture`, when given, is a VRAM
     * texture of the same R16UI shape to sample instead of the renderer's
     * (the dome hub's own, play-minigames.js `drawHub`). */
    constructor(renderer, texture) {
      const gl = renderer.gl;
      this.renderer = renderer;
      this.texture = texture || null;
      this.gl = gl;
      this.program = compileScreenPrimProgram(gl);
      this.locVram = gl.getUniformLocation(this.program, 'u_vram');
      this.locLogDepth = gl.getUniformLocation(this.program, 'u_log_depth');
      this.locStpPass = gl.getUniformLocation(this.program, 'u_stp_pass');
      this.locSemiMode = gl.getUniformLocation(this.program, 'u_semi_mode');
      this.locFbH = gl.getUniformLocation(this.program, 'u_fb_h');
      this.locFlipY = gl.getUniformLocation(this.program, 'u_flip_y');
      this.locTie = gl.getUniformLocation(this.program, 'u_tie');
      /* The stream is PSX rasterisation's on the native 320 x 240 canvas
       * (`PlayView._psxScreenVertices`): its corners sit on the GPU's sample
       * points, and `drawRuns` owes them the window's fill rule. */
      this.psxNative = false;
      /* `_quadOf`'s records by place in the index list, each filled once an
       * upload. */
      this.quadPool = [];
      this.uploads = 0;
      /* The upside-down copy `drawRuns` draws such a stream into
       * (webgl-psx-target.js). */
      this.flip = new window.LegaiaFrameFlip(gl);
      this.vao = gl.createVertexArray();
      this.vbo = gl.createBuffer();
      this.ibo = gl.createBuffer();
      gl.bindVertexArray(this.vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.vbo);
      const s = SCREEN_VERTEX_STRIDE;
      /* A driver is free to optimise an attribute away and hand back -1;
       * `enableVertexAttribArray(-1)` is an INVALID_VALUE, so bind by name and
       * skip the missing ones rather than taking the pass down. */
      const bindF = (name, size, off) => {
        const l = gl.getAttribLocation(this.program, name);
        if (l < 0) return;
        gl.enableVertexAttribArray(l);
        gl.vertexAttribPointer(l, size, gl.FLOAT, false, s, off);
      };
      const bindI = (name, size, off) => {
        const l = gl.getAttribLocation(this.program, name);
        if (l < 0) return;
        gl.enableVertexAttribArray(l);
        gl.vertexAttribIPointer(l, size, gl.UNSIGNED_INT, s, off);
      };
      bindF('a_pos', 2, SCREEN_VERTEX_OFF_POS);
      bindF('a_uv', 2, SCREEN_VERTEX_OFF_UV);
      bindI('a_cba_tsb', 2, SCREEN_VERTEX_OFF_CBA_TSB);
      bindF('a_color', 4, SCREEN_VERTEX_OFF_COLOR);
      bindI('a_flags', 1, SCREEN_VERTEX_OFF_FLAGS);
      bindF('a_depth', 1, SCREEN_VERTEX_OFF_DEPTH);
      this.packetVbo = gl.createBuffer();
      /* One packet of zeros, for the frames that carry none. */
      this.noPacketVbo = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, this.noPacketVbo);
      gl.bufferData(gl.ARRAY_BUFFER, new Uint8Array(QUAD_PACKET_STRIDE), gl.STATIC_DRAW);
      this.packetAttribs = [
        ['a_pkt_x', 4, gl.SHORT, 0], ['a_pkt_y', 4, gl.SHORT, 8],
        ['a_pkt_u', 4, gl.UNSIGNED_BYTE, 16], ['a_pkt_v', 4, gl.UNSIGNED_BYTE, 20],
        ['a_pkt_r', 4, gl.UNSIGNED_BYTE, 24], ['a_pkt_g', 4, gl.UNSIGNED_BYTE, 28],
        ['a_pkt_b', 4, gl.UNSIGNED_BYTE, 32], ['a_pkt_n', 1, gl.UNSIGNED_INT, 36],
      ].map(([name, size, type, off]) => [gl.getAttribLocation(this.program, name), size, type, off])
        .filter(([l]) => l >= 0);
      for (const [l] of this.packetAttribs) gl.enableVertexAttribArray(l);
      this._bindPackets(false);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.ibo);
      gl.bindVertexArray(null);
    }

    /* Point the packet attributes (this pass's VAO bound) at the frame's
     * packets, or at the one of zeros for every vertex: stepped per instance,
     * a plain draw reads its first element throughout. Never a disabled array:
     * its constant is the context's, not the VAO's, and the mesh programs read
     * theirs at the same locations. */
    _bindPackets(on) {
      const gl = this.gl;
      gl.bindBuffer(gl.ARRAY_BUFFER, on ? this.packetVbo : this.noPacketVbo);
      for (const [l, size, type, off] of this.packetAttribs) {
        gl.vertexAttribIPointer(l, size, type, QUAD_PACKET_STRIDE, off);
        gl.vertexAttribDivisor(l, on ? 0 : 1);
      }
      this.packetsBound = on;
    }

    /* Upload one frame's screen primitives. `vertexBytes` is a Uint8Array in
     * the ScreenVertex layout, `indices` a Uint32Array, `runs` a Uint32Array
     * of `[class_code, index_start, index_count]` triples where class_code 0
     * is opaque and `1 + abr` is semi-transparent. The runs are drawn by
     * `drawRuns`, in two halves with the page's text layer between them. */
    upload(vertexBytes, indices, runs, depthAffine) {
      const gl = this.gl;
      gl.bindVertexArray(this.vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.vbo);
      gl.bufferData(gl.ARRAY_BUFFER, vertexBytes, gl.STREAM_DRAW);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.packetVbo);
      gl.bufferData(gl.ARRAY_BUFFER, this.psxNative
        ? quadPackets(vertexBytes, gl.drawingBufferWidth) : quadTexelBounds(vertexBytes), gl.STREAM_DRAW);
      if (!this.packetsBound) this._bindPackets(true);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.ibo);
      /* As much again past the indices, for the merged runs `_mergeRuns`
       * gathers out of order. */
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, indices.byteLength * 2, gl.STREAM_DRAW);
      gl.bufferSubData(gl.ELEMENT_ARRAY_BUFFER, 0, indices);
      gl.bindVertexArray(null);
      this.scratchAt = indices.length;
      this.scratchEnd = indices.length * 2;
      this.runs = runs;
      this.depthAffine = depthAffine;
      /* The corners and indices on the CPU side too, for `_mergeRuns`. */
      const vb = (vertexBytes.byteOffset & 3) ? vertexBytes.slice() : vertexBytes;
      this.cpuPos = new Float32Array(vb.buffer, vb.byteOffset, vb.byteLength >> 2);
      this.cpuIdx = indices;
      this.uploads++;
    }

    /* Draw runs `[from, to)` of the uploaded frame over whatever is already
     * in the framebuffer. With `spans` (a list of `[from, to)` run ranges,
     * drawn in order in place of `from, to`), runs drawn one after another
     * merge into one draw where the picture allows (`_mergeRuns`). */
    drawRuns(from, to, spans) {
      const gl = this.gl;
      let runs = this.runs;
      const depthAffine = this.depthAffine;
      if (runs && spans) {
        gl.bindVertexArray(this.vao);
        runs = this._mergeRuns(spans);
        from = 0;
        to = runs.length / 3;
      }
      if (!runs || to <= from) return;
      gl.bindVertexArray(this.vao);
      gl.useProgram(this.program);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, this.texture || this.renderer.tex);
      gl.uniform1i(this.locVram, 0);
      if (this.locFbH) gl.uniform1f(this.locFbH, gl.drawingBufferHeight);
      /* A corner on the GPU's sample point puts an edge exactly through
       * pixel centres, and the rasteriser's fill rule decides who gets them.
       * The window's target runs top-down and this framebuffer bottom-up, so
       * the rule read the other way: a flat edge drew a row low, and along a
       * slanted edge and the seam of a rotated quad's two triangles the
       * pixels went to the other triangle (the battle intro's shards, 2.2%
       * of a frame in hairlines on a real GPU). The runs are drawn upside
       * down into a copy of the frame and the copy is flipped back, which
       * gives every edge the window's rule. Where the copy cannot be made
       * the flat edges at least take the tie nudge. */
      const flipped = this.psxNative && window.__psxFlipPrims !== false && this.flip.begin();
      gl.uniform1f(this.locFlipY, flipped ? -1 : 1);
      if (this.psxNative && !flipped) gl.uniform2f(this.locTie, PSX_TIE_NDC_Y, PSX_TIE_FLAT_NDC_Y);
      else gl.uniform2f(this.locTie, 0, 0);
      /* The log-depth scale the mesh program wrote this frame: a depth-tested
       * corner goes back to its w through the engine's own (a, b). */
      if (this.locLogDepth) {
        const on = this.renderer.lastLogDepth && depthAffine && depthAffine.length === 2;
        gl.uniform3f(this.locLogDepth, on ? 1 : 0,
          on ? depthAffine[0] : 0, on ? depthAffine[1] : 0);
      }
      /* Retail screen-space packets carry no depth: they composite in
       * ordering-table order over the finished scene, on the near plane, so
       * the test always passes for them. The test is armed (no write) for
       * the one kind that does carry a depth - the overworld markers, which
       * must hide behind the terrain the frame already drew. */
      const depthWasOn = gl.isEnabled(gl.DEPTH_TEST);
      gl.enable(gl.DEPTH_TEST);
      gl.depthFunc(gl.LEQUAL);
      gl.depthMask(false);
      gl.disable(gl.CULL_FACE);
      let blendOn = false;
      for (let i = from * 3; i + 2 < runs.length && i < to * 3; i += 3) {
        const code = runs[i], start = runs[i + 1], count = runs[i + 2];
        if (!count) continue;
        if (code === 0) {
          if (blendOn) { gl.disable(gl.BLEND); blendOn = false; }
          gl.uniform1i(this.locStpPass, 0);
        } else {
          /* A semi run draws twice: its STP-clear texels solid, then the
           * blend for the rest (the native renderer's draw_runs). */
          if (blendOn) { gl.disable(gl.BLEND); blendOn = false; }
          gl.uniform1i(this.locStpPass, 1);
          gl.drawElements(gl.TRIANGLES, count, gl.UNSIGNED_INT, start * 4);
          gl.enable(gl.BLEND); blendOn = true;
          /* One ABR table on this page, and it lives in webgl-tmd.js. */
          this.renderer._setSemiBlend((code - 1) & 3, this.locSemiMode);
          gl.uniform1i(this.locStpPass, 2);
          /* A layer drawn on a clear background keeps its own coverage. */
          if (this.keepAlpha) gl.colorMask(true, true, true, false);
        }
        gl.drawElements(gl.TRIANGLES, count, gl.UNSIGNED_INT, start * 4);
        if (this.keepAlpha) gl.colorMask(true, true, true, true);
      }
      if (blendOn) {
        gl.disable(gl.BLEND);
        gl.blendEquation(gl.FUNC_ADD);
      }
      gl.depthMask(true);
      if (!depthWasOn) gl.disable(gl.DEPTH_TEST);
      gl.bindVertexArray(null);
      if (flipped) this.flip.end(false);
    }

    /* The runs of `spans` as `[code, start, count]` triples, a run joining
     * the first one of its class drawn before it when it draws one quad, its
     * triangles share no interior with any run drawn between the two and -
     * semi-transparent - none with the merged run's (a separating axis;
     * touching is not sharing). A semi run
     * draws in two passes (STP-clear texels, then the blend), so quads that
     * share no pixel draw the same in one run as in two; opaque quads draw
     * in order either way. The native renderer's rule
     * (`screen_prim::merge_disjoint_runs`). A merged run whose pieces do not
     * follow on in the index buffer is gathered, in order, past the frame's
     * indices (the VAO bound). */
    _mergeRuns(spans) {
      const gl = this.gl;
      const runs = this.runs, idx = this.cpuIdx;
      /* Which runs merge is a function of the uploaded frame and the spans
       * alone: while the upload stands (a held stamp keeps it frame after
       * frame), the same spans take the last answer instead of testing
       * every pair of a chain's quads again. */
      if (!this._mergeMemo || this._mergeFor !== runs || this._mergePos !== this.cpuPos || this._mergeIdx !== idx
          || this._mergeMemo.size > 64) {
        this._mergeMemo = new Map();
        this._mergeFor = runs;
        this._mergePos = this.cpuPos;
        this._mergeIdx = idx;
      }
      let key = '';
      for (const [from, to] of spans) key += from + ':' + to + ',';
      let groups = this._mergeMemo.get(key);
      if (!groups) {
        groups = this._mergeGroups(spans);
        this._mergeMemo.set(key, groups);
      }
      const out = [];
      for (const g of groups) {
        const p = g.parts;
        let total = 0, follows = true;
        for (let k = 0; k < p.length; k += 2) {
          total += p[k + 1];
          if (k && p[k - 2] + p[k - 1] !== p[k]) follows = false;
        }
        if (follows) {
          out.push(g.code, p[0], total);
        } else if (idx && this.scratchAt + total <= this.scratchEnd) {
          const gather = new Uint32Array(total);
          let at = 0;
          for (let k = 0; k < p.length; k += 2) {
            gather.set(idx.subarray(p[k], p[k] + p[k + 1]), at);
            at += p[k + 1];
          }
          gl.bufferSubData(gl.ELEMENT_ARRAY_BUFFER, this.scratchAt * 4, gather);
          out.push(g.code, this.scratchAt, total);
          this.scratchAt += total;
        } else {
          for (let k = 0; k < p.length; k += 2) out.push(g.code, p[k], p[k + 1]);
        }
      }
      return out;
    }

    /* The uploaded frame's run of `count` indices at `start` as a
     * `screenQuad`, or null for a run that draws something else. */
    _quadOf(start, count) {
      const pos = this.cpuPos, idx = this.cpuIdx;
      const S = SCREEN_VERTEX_STRIDE >> 2;
      if (count !== 6 || !pos || !idx || start + 6 > idx.length) return null;
      const slot = start / 6;
      const keep = Number.isInteger(slot);
      const r = (keep && this.quadPool[slot]) || newScreenQuad();
      if (keep && r.upload === this.uploads) return r;
      for (let k = 0; k < 6; k++) {
        const v = idx[start + k] * S;
        if (v + 1 >= pos.length) return null;
        r.q[k * 2] = pos[v];
        r.q[k * 2 + 1] = pos[v + 1];
      }
      r.upload = this.uploads;
      if (keep) this.quadPool[slot] = r;
      return screenQuad(r);
    }

    /* Whether run spans `a` and `b` (`{ a, b }`, `[a, b)` runs of the
     * uploaded frame; `quads` is kept on each) share a pixel. A run that is
     * no quad meets everything. */
    spansMeet(a, b) {
      for (const s of [a, b]) {
        if (s.quads) continue;
        s.quads = [];
        for (let i = s.a; i < s.b; i++) {
          if (this.runs[i * 3 + 2]) s.quads.push(this._quadOf(this.runs[i * 3 + 1], this.runs[i * 3 + 2]));
        }
      }
      return a.quads.some((p) => b.quads.some((q) => !p || !q || screenQuadsMeet(p, q)));
    }

    /* `_mergeRuns`' groups for `spans`: `{ code, parts: [start, count, ...] }`. */
    _mergeGroups(spans) {
      const runs = this.runs;
      const groups = [];
      for (const [from, to] of spans) {
        for (let i = from; i < to && i * 3 + 2 < runs.length; i++) {
          const code = runs[i * 3], start = runs[i * 3 + 1], count = runs[i * 3 + 2];
          if (!count) continue;
          const q = this._quadOf(start, count);
          /* Back past the groups it shares no pixel with, to the first one of
           * its class it can draw in: a shadow's cells then take as many
           * draws as they lie deep. */
          let at = -1;
          for (let k = q ? groups.length - 1 : -1; k >= 0; k--) {
            const g = groups[k];
            if (!g.quads) break;
            const meets = g.quads.some((c) => screenQuadsMeet(c, q));
            if (g.code === code && (!meets || (code === 0 && at < 0))) at = k;
            if (meets) break;
          }
          if (at < 0) groups.push({ code, parts: [start, count], quads: q ? [q] : null });
          else {
            groups[at].parts.push(start, count);
            groups[at].quads.push(q);
          }
        }
      }
      return groups;
    }

    /* Composite a 2D canvas (the page's text / HUD layer) into the GL frame,
     * pixel for pixel over the whole viewport. Used only on a frame whose
     * `over` list is not empty: those primitives draw AFTER the text (a warp
     * fade, the pause wipe, the cinematic bars cover it, as on the native
     * window), which a DOM canvas stacked above the GL view cannot be under.
     * The canvas holds premultiplied colour, so the blend is `ONE,
     * ONE_MINUS_SRC_ALPHA`. */
    drawLayer(canvas) {
      const gl = this.gl;
      if (!this.layerProgram) {
        this.layerProgram = compileProgramPair(gl, VS_LAYER, FS_LAYER, 'layer');
        this.locLayer = gl.getUniformLocation(this.layerProgram, 'u_layer');
        this.layerTex = gl.createTexture();
        gl.bindTexture(gl.TEXTURE_2D, this.layerTex);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      }
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, this.layerTex);
      /* The unpack flags are context state every other upload on the page
       * relies on being off: set for this one call, restored after it. */
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true);
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, canvas);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
      gl.bindVertexArray(null);
      gl.useProgram(this.layerProgram);
      gl.uniform1i(this.locLayer, 0);
      const depthWasOn = gl.isEnabled(gl.DEPTH_TEST);
      gl.disable(gl.DEPTH_TEST);
      gl.depthMask(false);
      gl.disable(gl.CULL_FACE);
      gl.enable(gl.BLEND);
      gl.blendEquation(gl.FUNC_ADD);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.disable(gl.BLEND);
      gl.depthMask(true);
      if (depthWasOn) gl.enable(gl.DEPTH_TEST);
    }

    /* The dialogue window's fill, `[x, y, w, h, r, g, b]` a row in surface
     * pixels (`play_dialog_draws_json`), blended into the frame. */
    drawDialogFill(rows) {
      const gl = this.gl;
      if (!this.fillProgram) {
        this.fillProgram = compileProgramPair(gl, VS_LAYER, FS_DIALOG_FILL, 'dialog fill');
        this.locFillRgb = gl.getUniformLocation(this.fillProgram, 'u_rgb');
        this.locFillH = gl.getUniformLocation(this.fillProgram, 'u_fb_h');
      }
      const fbH = gl.drawingBufferHeight;
      gl.bindVertexArray(null);
      gl.useProgram(this.fillProgram);
      gl.uniform1f(this.locFillH, fbH);
      const depthWasOn = gl.isEnabled(gl.DEPTH_TEST);
      gl.disable(gl.DEPTH_TEST);
      gl.depthMask(false);
      gl.disable(gl.CULL_FACE);
      gl.enable(gl.BLEND);
      gl.blendEquation(gl.FUNC_ADD);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      gl.enable(gl.SCISSOR_TEST);
      for (const [x, y, w, h, r, g, b] of rows) {
        if (w <= 0 || h <= 0) continue;
        gl.scissor(x, fbH - y - h, w, h);
        gl.uniform3f(this.locFillRgb, r, g, b);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
      }
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.BLEND);
      gl.depthMask(true);
      if (depthWasOn) gl.enable(gl.DEPTH_TEST);
    }

    /* The field readout's plates, `[x, y, w, h]` a rect in surface pixels
     * (`play_overlay_draws_json`'s `half_black`), blended into the frame. */
    drawHalfBlack(rects) {
      const gl = this.gl;
      if (!this.halfBlackProgram) {
        this.halfBlackProgram = compileProgramPair(gl, VS_LAYER, FS_HALF_BLACK, 'half black');
      }
      const fbH = gl.drawingBufferHeight;
      gl.bindVertexArray(null);
      gl.useProgram(this.halfBlackProgram);
      const depthWasOn = gl.isEnabled(gl.DEPTH_TEST);
      gl.disable(gl.DEPTH_TEST);
      gl.depthMask(false);
      gl.disable(gl.CULL_FACE);
      gl.enable(gl.BLEND);
      gl.blendEquation(gl.FUNC_ADD);
      gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
      gl.enable(gl.SCISSOR_TEST);
      for (const [x, y, w, h] of rects) {
        if (w <= 0 || h <= 0) continue;
        gl.scissor(x, fbH - y - h, w, h);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
      }
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.BLEND);
      gl.depthMask(true);
      if (depthWasOn) gl.enable(gl.DEPTH_TEST);
    }

    dispose() {
      const gl = this.gl;
      gl.deleteProgram(this.program);
      if (this.fillProgram) gl.deleteProgram(this.fillProgram);
      if (this.halfBlackProgram) gl.deleteProgram(this.halfBlackProgram);
      if (this.layerProgram) gl.deleteProgram(this.layerProgram);
      if (this.layerTex) gl.deleteTexture(this.layerTex);
      gl.deleteVertexArray(this.vao);
      gl.deleteBuffer(this.vbo);
      gl.deleteBuffer(this.packetVbo);
      gl.deleteBuffer(this.noPacketVbo);
      gl.deleteBuffer(this.ibo);
    }
  }

  /* Through `compileProgram` (webgl-math.js), which takes a program
   * `ScreenPrimPass.start` began ahead of the first frame. */
  function compileProgramPair(gl, vsSrc, fsSrc, tag) {
    try { return compileProgram(gl, vsSrc, fsSrc); }
    catch (e) { throw new Error(tag + ' ' + e.message); }
  }

  function compileScreenPrimProgram(gl) {
    return compileProgramPair(gl, VS_SCREEN_PRIM, FS_SCREEN_PRIM, 'screen-prim');
  }

  /* ---- the view's shape ----
   * A shape host is what the canvases are sized for: the running PlayView, or
   * - before a scene exists - the page's front end (the logos, the title, the
   * Continue and rules screens, the attract movie: `legaiaFrontEndShape`). It
   * holds `rt`, `canvas`, `menuOverlay`, the four fields below and `psxRender`,
   * and both take the one rule, so a game starts on the canvas its title had. */

  /* Each canvas's line count as the page authored it. */
  const windowSizes = new WeakMap();

  /* Widescreen: the persisted aspect and render scale, a `?aspect=` /
   * `?render-scale=` URL override, and an automated browser held at 4:3
   * unless its URL names one. */
  function initViewShape(host, runtime) {
    const q = new URLSearchParams(window.location.search);
    const read = (fn, dflt) => {
      try { return typeof runtime[fn] === 'function' ? runtime[fn]() : dflt; } catch (e) { return dflt; }
    };
    host.viewAspectLabel = q.get('aspect') || read('view_aspect', 'window');
    host.renderScaleLabel = q.get('render-scale') || read('render_scale', 'window');
    host.viewAutomated = !!navigator.webdriver && !q.get('aspect');
    if (host.viewAutomated && !q.get('render-scale')) host.renderScaleLabel = 'window';
    /* The UI layout preset: a `?ui-layout=` override for the session, or
     * the original layout for an automated browser that names none (the
     * window's scripted-run rule). Neither is persisted. */
    if (typeof runtime.set_ui_layout_session === 'function') {
      const ui = q.get('ui-layout') || (navigator.webdriver ? 'original' : '');
      try { runtime.set_ui_layout_session(ui); } catch (e) {}
    }
    host.viewWiden = 1;
  }

  /* Sound kept queued while a map is prepared under the loading window, in
   * milliseconds: past one slice and the frame after it. */
  const PREPARE_HOLD_MS = 400;
  /* One slice of `expansionMapSlices`, in milliseconds. */
  const SLICE_MS = 16;
  /* The lines the *Window* resolution draws the scene with: what the canvas
   * covers on the display, as the native window's surface is its own size, and
   * never fewer than the page authored. A phone or tablet keeps the authored
   * lines (its display holds more pixels than its GPU fills at this picture),
   * and so does an automated browser whose URL names no `?render-scale=`. A
   * canvas not laid out yet keeps the lines it had. */
  const WINDOW_LINES_MAX = 2160;
  function windowLines(host) {
    const authored = windowSizes.get(host.canvas);
    const named = new URLSearchParams(window.location.search).get('render-scale');
    if ((navigator.webdriver && !named)
        || (typeof matchMedia === 'function' && matchMedia('(pointer: coarse)').matches)) return authored;
    const shown = Math.round(host.canvas.clientHeight * (window.devicePixelRatio || 1));
    const last = host.windowLines || authored;
    if (!(shown > 0)) return last;
    const lines = Math.max(authored, Math.min(shown, WINDOW_LINES_MAX));
    /* Laid out from its own backing store's ratio, a canvas can answer a line
     * off what it was just given. */
    host.windowLines = Math.abs(lines - last) <= 1 ? last : lines;
    return host.windowLines;
  }

  function applyViewShape(host) {
    const canvases = [host.canvas, host.menuOverlay].filter(Boolean);
    for (const c of canvases) if (!windowSizes.has(c)) windowSizes.set(c, c.height);
    /* A quality step scales the 3D canvas alone: the overlay canvas keeps
     * its text at the window's size. */
    const qualityOff = (id) => !!host._qualityOff && host._qualityOff(id);
    const cap = qualityOff('scale50') ? 360 : qualityOff('scale75') ? 540 : qualityOff('lines720') ? 720 : Infinity;
    /* Widescreen (the window's `view_frame`): the canvases take the view's
     * ratio at their line count - 240 under PSX rasterisation, a fixed
     * render scale's 240 n, or the window's own (`windowLines`; the overlay
     * canvas keeps 720, three pixels a stage pixel) - and the engine
     * keeps every 2D draw in the centred 4:3 stage. 4:3 is the size the
     * canvas always had. */
    const ratio = viewRatio(host);
    const fixedLines = { native: 240, '2x': 480, '3x': 720, '4x': 960 }[host.renderScaleLabel];
    host.sceneLines = fixedLines || (host.canvas ? windowLines(host) : 0);
    /* The engine's own rule (`widescreen::page_canvas`, the one the
     * window's frame target follows and the host-parity test pins) when
     * the bundle has it; the same arithmetic in JS otherwise. */
    const label = host.viewAutomated && !{ '16:9': 1, '16:10': 1, '21:9': 1 }[host.viewAspectLabel]
      ? '4:3' : (host.viewAspectLabel || 'window');
    const engineCanvas = (lines) => {
      if (!host.rt || typeof host.rt.view_canvas_size !== 'function') return null;
      try {
        return host.rt.view_canvas_size(label, window.innerWidth || 4, window.innerHeight || 3, lines);
      } catch (e) { return null; }
    };
    const widthAt = (lines) => {
      const c = engineCanvas(lines);
      if (c && c.length >= 3) return c[0];
      return ratio <= 4 / 3 + 1e-6 ? Math.round(lines * 4 / 3) : Math.round(lines * ratio / 2) * 2;
    };
    /* The display retail runs (`play_screen_display_width`): under PSX
     * rasterisation the slot machine's 640-wide mode is the canvas, its
     * 640 x 240 shown at 4:3 with its pixels half as wide - the native
     * window's frame target (`wanted_frame_target`). */
    const displayW = host.psxRender && host.rt && typeof host.rt.play_screen_display_width === 'function'
      ? (host.rt.play_screen_display_width() >>> 0) || 320 : 320;
    /* ... and its height: the boot logo pass's own 640 x 480 display, which
     * is then the overlay the logos draw on as well. */
    const displayH = host.psxRender && host.rt && typeof host.rt.play_screen_display_height === 'function'
      ? (host.rt.play_screen_display_height() >>> 0) || 240 : 240;
    host.displayW = displayW;
    host.displayH = displayH;
    const hires = displayW > 320 || displayH > 240;
    canvases.forEach((c) => {
      const wh = windowSizes.get(c);
      const lines = host.psxRender ? 240 : c === host.canvas ? Math.min(host.sceneLines, cap) : wh;
      const [w, h] = hires && (c === host.canvas || displayH > 240) ? [displayW, displayH]
        : [widthAt(lines), lines];
      if (c.width !== w || c.height !== h) { c.width = w; c.height = h; }
      c.style.imageRendering = host.psxRender ? 'pixelated' : '';
    });
    /* The widening is the shown canvas's own, whole columns over its 4:3
     * width: 1280 / 960 on 720 lines, where 240 lines give 426 / 320, which
     * set every 2D draw up to three quarters of a pixel off its column. */
    const viewCanvas = engineCanvas(host.psxRender ? 240 : fixedLines || windowSizes.get(host.canvas) || 240);
    host.viewWiden = hires ? 1 : viewCanvas && viewCanvas.length >= 3 ? viewCanvas[2]
      : ratio <= 4 / 3 + 1e-6 ? 1 : ratio / (4 / 3);
    /* The canvas column takes the view's shape (`--play-aspect`, read by
     * the page's canvas and fullscreen layout rules); 4:3 clears it. A
     * 640-wide display names its 4:3, which its backing store is not. */
    const shape = host.viewWiden > 1 ? String(ratio) : '';
    if (host.canvas) host.canvas.style.aspectRatio = hires ? '4 / 3' : shape;
    if (shape) document.documentElement.style.setProperty('--play-aspect', shape);
    else document.documentElement.style.removeProperty('--play-aspect');
    if (host.rt && typeof host.rt.set_view_widen === 'function') {
      try { host.rt.set_view_widen(host.viewWiden); } catch (e) { /* presentation-only */ }
    }
    if (typeof host.onViewShape === 'function') host.onViewShape(ratio);
  }

  /* The view's ratio: the persisted aspect's, or - *Match window* - the
   * browser window's own shape (the screen's in fullscreen), never
   * narrower than 4:3. An automated browser (a page gate, a parity child)
   * draws 4:3 unless its URL names `?aspect=`, as the window's scripted
   * runs do. */
  function viewRatio(host) {
    const label = host.viewAspectLabel || 'window';
    const fixed = { '4:3': 4 / 3, '16:9': 16 / 9, '16:10': 16 / 10, '21:9': 21 / 9 }[label];
    if (fixed) return fixed;
    if (host.viewAutomated) return 4 / 3;
    const w = window.innerWidth || 4, h = window.innerHeight || 3;
    return Math.max(4 / 3, Math.min(w / h, 32 / 9));
  }

  /* The front end's shape host, shaped on the spot. */
  window.legaiaFrontEndShape = function (runtime, canvas, menuOverlay, psxRender) {
    const host = {
      rt: runtime, canvas, menuOverlay, psxRender: !!psxRender,
      setViewAspect(label) { this.viewAspectLabel = label; applyViewShape(this); },
      setRenderScale(label) { this.renderScaleLabel = label; applyViewShape(this); },
      setPsxRender(on) { this.psxRender = !!on; applyViewShape(this); },
      _applyNativeResolution() { applyViewShape(this); },
    };
    initViewShape(host, runtime);
    applyViewShape(host);
    return host;
  };

  class PlayView {
    /* `runtime` is the WASM LegaiaRuntime (disc already loaded); `canvas` an
     * unused <canvas> in the DOM. `opts.onState` fires once per frame with the
     * engine's state JSON (already parsed) for the HUD. */
    constructor(runtime, canvas, opts) {
      this._fieldFx = { fxMeshes: new Map(), packMeshes: new Map() };
      this._dynActors = new Set();
      if (typeof window.TmdRenderer === 'undefined') {
        throw new Error('TmdRenderer global missing (webgl-tmd.js not loaded?)');
      }
      this.rt = runtime;
      initViewShape(this, runtime);
      /* One binding table, read from the engine rather than typed here. */
      adoptPadBindings(runtime);
      this.canvas = canvas;
      /* The page may have built it while idle (`play.html`, `prewarmFirstEntry`):
       * the same object on the same canvas, its shaders already compiled. */
      this.renderer = (opts && opts.renderer) || new window.TmdRenderer(canvas);
      this.renderer.onPassUnavailable = (id) => this._passUnavailable(id);
      /* PSX rasterisation's frame goes through a single-sample framebuffer of
       * its own (webgl-psx-target.js). A skipped draw neither draws nor copies. */
      this._psxTarget = new window.LegaiaPsxTarget(this.renderer.gl,
        typeof runtime.play_frame_ring_slots === 'function' ? runtime.play_frame_ring_slots() : 0);
      const drawFrame = this._frame;
      this._frame = (skipDraw) => {
        const psx = this.psxRender && !skipDraw && !this._movieCovers() && !(this.vr && this.vr.isActive());
        /* A widened view's stage width, for the renderer's native rules. */
        this.renderer.psxWideStage = psx ? this._psxWideStage() : 0;
        this.renderer.viewStage = !(this.vr && this.vr.isActive());
        /* The display width follows the game (the slot machine's 640-wide
         * mode), so the canvas is re-shaped on the frame it changes. */
        if (this.psxRender && typeof this.rt.play_screen_display_width === 'function'
            && ((this.rt.play_screen_display_width() >>> 0) !== (this.displayW || 320)
              || (typeof this.rt.play_screen_display_height === 'function'
                && (this.rt.play_screen_display_height() >>> 0) !== (this.displayH || 240)))) {
          this._applyNativeResolution();
        }
        if (psx) {
          /* A cast's frames build on earlier ones, the native window's
           * `Renderer::set_frame_persist`. The question is asked at the scene's
           * clear, after this frame's ticks, as the window asks it after its
           * own; bloom and the post chain read the frame they filter, so they
           * stand the frames down, as the native renderer's targets do. */
          const rt = this.rt;
          this._fogDrew = false;
          this._psxTarget.begin(typeof rt.play_cast_module_resident === 'function'
            && rt.play_cast_module_resident(), !this.ssao && !this.bloom && !this._postFxWords(rt));
          this.renderer.loadFrameHook = () => {
            if (this.bloom || this._postFxWords(rt) || typeof rt.play_cast_frame_persists !== 'function'
              || !rt.play_cast_frame_persists()) return false;
            /* Two battle frames back, in presented frames: the native window's
             * `set_frame_persist_depth` off the same world word. */
            if (typeof rt.play_cast_frame_persist_depth === 'function') {
              this._psxTarget.setPersistDepth(rt.play_cast_frame_persist_depth());
            }
            return this._psxTarget.loadEarlierFrame();
          };
          /* On the native 320 x 240 target the scene pass draws upside down
           * and is flipped back (webgl-tmd-assembled-scene.js `sceneFlip`), as
           * the screen primitives do: the window's fill rule on every edge.
           * `--page-init "window.__psxFlipScene=false"` draws it the right way
           * up with the tie nudge, for a comparison. */
          if (this._psxNativePrims() && window.__psxFlipScene !== false) {
            if (!this._sceneFlip) this._sceneFlip = new window.LegaiaFrameFlip(this.renderer.gl);
            this.renderer.sceneFlip = this._sceneFlip;
          }
        }
        const r = drawFrame.call(this, skipDraw);
        if (psx) {
          this.renderer.sceneFlip = null;
          this.renderer.loadFrameHook = null;
          /* The 15-bit readout, on the native gate (`Renderer::scanout_15bit`):
           * off under SSAO, bloom and the spatial post chain, which the window
           * keys on their options, and under a frame the volumetric fog drew
           * over. */
          if (this._pictureHeld) this._psxTarget.drop();
          else this._psxTarget.present(!this.ssao && !this.bloom && !this._fogDrew && !this._postFxWords(this.rt));
        }
        /* The display filter, last, over the finished picture; a held one has it. */
        if (!this._pictureHeld) this._drawDisplayFilter(skipDraw);
        return r;
      };
      /* Every scene mesh carries its primitives' corners for retail's
       * per-primitive near reject, built by the engine's kernel (read
       * through this.rt so a recovered runtime keeps serving it). */
      this.renderer.primPlanFn = this.rt && typeof this.rt.prim_corner_plan === 'function'
        ? (n, i) => this.rt.prim_corner_plan(n, i) : null;
      this.renderer.primRefsFn = (p, i) => (this.rt && typeof this.rt.prim_corner_refs === 'function'
        ? this.rt.prim_corner_refs(p, i) : null);
      this.opts = opts || {};
      this.raf = 0;
      this.paused = false;
      this.focusPaused = false;
      this._drawnAt = 0;
      this.settingsPaused = false;
      this.stepOnce = false;
      this.pad = 0;
      this.held = new Set();
      /* Keys that went down since the last engine tick. A tap shorter than one
       * frame (the browser delivers keydown+keyup between two animation frames)
       * would otherwise be sampled as "never pressed" - and the engine's
       * just-pressed edge, which is what talking to an NPC rides on, would never
       * fire. Latching the edge here means a tap always lands on exactly one
       * tick, however fast it was. */
      this.pulse = new Set();
      /* While the loading window is up the pad is its own (`holdPad`), and
       * what is still down when it goes stays out until it is let go. */
      this.padHeldOff = false;
      this.padStale = new Set();
      this.scene = null;
      this.staticDraws = [];
      this._terrainByIdx = null;
      this._terrainFacingLive = null;
      this.player = null;    /* { basePositions } */
      this.npcs = [];        /* [{ meshId, base, objectIds, frames, partCount, frameCount, out }] */
      this.tileMeshSlots = [];
      this.tileActorSlots = new Set();
      /* Animated environment props (a placement whose object bind names a
       * clip: the Rim Elm windmill, swinging house doors). Each gets its own
       * mesh instance so its clip advances independently; re-posed per frame
       * from the engine's live prop-bank cursor. See `_frame`. */
      this.animProps = [];   /* [{ meshId, i, slot, anim, lastFrame }] */
      /* Battle 3D scene, `{ gen, scale, backdrop, ground, actors }` while the
       * engine is in a battle whose render state built (see `_battleFrame`);
       * null otherwise. `_camBeforeBattle` restores the field framing after. */
      this._battle = null;
      this._camBeforeBattle = null;
      /* Screen-space PSX primitive pass (the 2D half of the GPU), built on
       * the first frame that carries a primitive. `_screenPrimBroken` latches
       * a driver that could not link it, so a failure costs the effect and
       * not the session. */
      this._screenPrims = null;
      this._screenPrimBroken = false;
      /* Camera-occlusion fade (see-through walls) - the browser twin of the
       * native play-window's default-on enhancement: field geometry between
       * the camera and the player screen-doors open around the character
       * (per-fragment, in the shared FS - not a per-body cull, which
       * blinked neighbouring bodies out). The page's checkbox drives setOcclusionFade;
       * the focus itself is staged per field frame in `_frame` and never
       * during battle or VR first-person. */
      this.occlusionFade = true;
      /* Retail pause menu (Start): the state + navigation live in the engine
       * (`LegaiaRuntime::play_menu_*`), which serves the byte-pinned window
       * chrome + font glyphs as `{ dst, src, color }` quads. This page owns only
       * the two atlas textures + a 2D overlay canvas the quads blit onto; the
       * field freezes while the menu is up (retail's `SceneMode::Menu`). */
      this.menuOverlay = (opts && opts.menuOverlay) || null;   /* <canvas> over the GL view */
      this._menuCtx = null;
      this._menuFont = null;      /* AtlasBlitter for the dialog-font atlas */
      this._menuChrome = undefined;  /* AtlasBlitter | null (null once resolved to "no chrome") */
      this._overlayActive = false;
      /* Env-pack slots whose morph waits for a viewer (`_settleMorphs`), to
       * whether a frame has already passed it over. */
      this._morphHeld = new Map();
      /* The key of what `_drawOverlayBase` last painted (play-view-overlay.js). */
      this._overlayPainted = null;
      /* Whether this session CAN draw the retail reading box on the overlay
       * canvas: the engine exports the draw builder and the font atlas is
       * uploaded. The page's DOM `.play-dialog` fallback keys off this.
       *
       * A *capability*, deliberately, not a per-frame "did we draw it". The
       * flag used to be the latter, and it produced a visible defect: the HUD
       * DOM update runs earlier in `_frame` than `_drawOverlay`, so on the
       * frame a box opened the page read last frame's value (false), unhid the
       * DOM box - which CSS anchors at `bottom: 5%` - and only hid it again a
       * frame later, once the canvas had drawn the real box at the TOP
       * (`dialog_reading_box_layout`: `(0x26, 0x10, ...)`, FUN_801D84D0). One
       * frame of an empty-looking window at the bottom, on every box open and
       * every page break. A capability cannot race a draw: it settles once,
       * before the first conversation, and never flickers. */
      this.dialogCanvasCapable = false;
      /* Last engine state handed to the HUD - lets the menu gate on Field
       * mode / no-dialog before opening. */
      this._hudState = null;
      /* Follow camera. `halfWidth` is the ortho-equivalent half-window the shared
       * orbit projection consumes (smaller = closer); 520 frames a ~130-unit
       * character at roughly the on-screen height retail's follow camera gives
       * them. */
      this.cam = {
        centerX: 0, centerY: 0, centerZ: 0,
        halfWidth: 520, halfHeight: 520,
        yaw: 0, pitch: 0.62,
      };
      /* Debug orbit vantage, the browser twin of the native window's `F3`
       * (`PlayWindowApp::field_debug_camera`): off by default, so the page's
       * default projection is the ENGINE camera - the retail follow view, the
       * op-0x45 cutscene shot, the overworld walk view or the world map's
       * top-view debug camera, whichever `camera_view::resolve_field_camera`
       * says owns the frame. On, the page frames the scene with the orbit
       * above instead, which is the wide vantage for eyeballing scene
       * completeness. `cam.vp` is what selects between them: the shared
       * projection sets it, the debug orbit clears it. */
      this.debugCamera = false;
      this.fps = 0;
      this._fpsAccum = 0;
      this._fpsFrames = 0;
      this._fpsLast = performance.now();
      /* Fixed-timestep sim clock. The engine's field / motion VMs are authored
       * for a fixed 60 Hz tick (retail's vsync-locked field loop; the native
       * window drives it off a wall-clock accumulator, `Window::drain_ticks`,
       * `TICK_DT = 1/60`). requestAnimationFrame fires at the DISPLAY refresh -
       * 120/144 Hz on a high-refresh monitor - so ticking once per rAF ran the
       * whole world (NPC walkers included) at 2-2.4x speed, which is the "NPCs
       * zip around" symptom. Accumulate real elapsed time and run only as many
       * 1/60 s ticks as have actually elapsed (capped so a stall can't spiral). */
      this._simAccum = 0;
      this._simLast = performance.now();
      /* Last frame's draw list + world extent, kept on the instance so the VR
       * loop can re-issue the same draw once per eye without re-ticking the
       * engine. */
      this._draws = [];
      this._ext = [16384, 16384];
      this._attachInput();

      /* Measured standing height of the player mesh (world units), refreshed
       * per scene in `_rebuild`; drives the first-person world scale. */
      this.playerHeight = VR_FP_FALLBACK_MESH_HEIGHT;
      /* While the VR first-person mode is live: `_vrFp` filters the player
       * mesh out of the eye draws (you are inside it) and disables the
       * occluder cull (there is no third-person lens to occlude); `_vrDrive`
       * carries this frame's VR-stick pad word + gaze azimuth into the engine
       * tick. */
      this._vrFp = false;
      this._vrDrive = null;
      this._vrPrecise = false;

      /* VR: walk the live scene in a headset. The engine keeps ticking (the XR
       * frame loop drives it), so NPCs move and the keyboard still steers the
       * character. Two viewing modes (toggle button next to Enter VR):
       *   - Spectator: the headset is a free-flying camera in the running
       *     world, spawned where the follow camera sits.
       *   - First-person: the rig is anchored at the player's position at eye
       *     height ("what Vahn sees"); the left stick drives the REAL player
       *     through the engine's collision / walkability grid.
       * The button is always visible; without an immersive-vr device it reads
       * "VR unavailable" and click / hover explain why. */
      this.vr = window.LegaiaVr ? window.LegaiaVr.attach({
        mount: (this.opts.vrMount || document.querySelector('.play-btn-row')
          || canvas.parentElement),
        unitsPerMeter: VR_UNITS_PER_METER,
        renderer: () => this.renderer,
        cam: () => this.cam,
        extent: () => this._ext,
        /* The follow camera owns cam.center* every frame - don't fight it. */
        syncCamCenter: false,
        update: () => this._frame(true),
        draw: () => {
          const draws = this._vrFp
            ? this._draws.filter(d => d.meshId !== PLAYER_MESH_ID)
            : this._draws;
          this.renderer.renderAssembled(draws, this._ext, this.cam);
        },
        /* The 2D layer (battle menus and gauges, talk windows, menus). */
        panel: () => (this._vrPanelShown && this._vrPanel ? this._vrPanel : null),
        modes: [
          /* Spawn where the third-person camera sits (behind the character,
           * looking at them), feet on the character's floor. */
          {
            id: 'spectator', label: 'Spectator',
            unitsPerMeter: VR_UNITS_PER_METER,
            start: () => {
              const eye = this._eye();
              const pt = this.rt.player_transform();
              return {
                x: eye[0], y: -pt[1], z: eye[2],
                yaw: Math.PI - this.cam.yaw,
              };
            },
          },
          /* First-person: floor origin pinned to the player's feet, world
           * scaled so the measured mesh height reads as a 1.7 m adult. The
           * spawn faces the player's current heading (engine heading 0 =
           * travelling +Z = world dir (sin, cos); the rig's yaw 0 faces -Z
           * through the mirrored world transform, hence the half-turn). */
          {
            id: 'first-person', label: 'First-person',
            unitsPerMeter: () => this._measurePlayerHeight() / VAHN_HEIGHT_M,
            eyeHeightHint: VR_FP_EYE_HEIGHT_M,
            start: () => {
              const pt = this.rt.player_transform();
              return {
                x: pt[0], y: -pt[1], z: pt[2],
                yaw: Math.PI + pt[3] * A2R,
              };
            },
            anchor: () => {
              const pt = this.rt.player_transform();
              return { x: pt[0], y: -pt[1], z: pt[2] };
            },
            drive: (d) => this._vrDriveInput(d),
          },
        ],
        takeover: () => this._vrFightMode(),
        onMode: (id) => this._setVrMode(id),
        onEnter: () => { this._setVrView(true); this.stop(); },
        onExit: () => { this._setVrView(false); this._setVrMode(null); this.start(); },
      }) : null;
    }

    /* Standing height of the LIVE posed player mesh (world Y extent), the
     * first-person scale anchor. Measured lazily at VR placement time - at
     * `_rebuild` the just-uploaded geometry is still the unposed object-local
     * vertex pile (parts relative to their own joints, ~half the standing
     * height); once the engine has posed a frame the extent is the real
     * standing figure (~130 units). Cached on the instance for the harness. */
    _measurePlayerHeight() {
      let h = 0;
      try {
        const pos = this.rt.player_mesh_positions();
        let yMin = Infinity, yMax = -Infinity;
        for (let i = 1; i < pos.length; i += 3) {
          if (pos[i] < yMin) yMin = pos[i];
          if (pos[i] > yMax) yMax = pos[i];
        }
        h = yMax - yMin;
      } catch (e) { /* fall through to the anchor constant */ }
      /* Guard well above the ~64-unit unposed pile: a not-yet-posed mesh (or
       * a failed accessor) falls back to the 130-unit standing anchor. */
      this.playerHeight = (Number.isFinite(h) && h > 90)
        ? h : VR_FP_FALLBACK_MESH_HEIGHT;
      return this.playerHeight;
    }

    /* The VR mode toggled (or the session ended, id = null). Arm / disarm the
     * first-person state and hand the engine's input path back to the
     * keyboard when leaving first-person. */
    _setVrMode(id) {
      this._vrFp = (id === 'first-person');
      this._vrPulse = this._vrHeld = 0;
      if (!this._vrFp) {
        this._vrDrive = null;
        if (this._vrPrecise) {
          this._vrPrecise = false;
          /* Lift the session-only override: the player's own persisted
           * setting rules again. (Writing `false` through the persisting
           * setter used to save "off" over whatever they had chosen.) */
          if (typeof this.rt.set_precise_movement_override === 'function') {
            this.rt.set_precise_movement_override(undefined);
            this.rt.set_left_stick(0, 0);
          }
        }
      }
    }

    _setVrView(on) {
      /* The overlay paints some of its plates differently for the panel. */
      this._overlayPainted = null;
      this._vrPanelShown = false;
      if (typeof this.rt.set_vr_view === 'function') this.rt.set_vr_view(on);
    }

    /* The place a headset holds through a fight, in either viewing mode: the
     * floor under the spot the battle camera opened from, facing the enemies
     * (`_vrStand`, taken as the fight opened: `_battleFrame`). It stays there
     * while the battle camera cuts and sweeps. Null outside a fight, which
     * hands the picked mode its own place again. One object per fight and
     * mode, since the VR module places the viewer when the object changes. */
    _vrFightMode() {
      const stand = this._battle && this._vrStand;
      if (!stand) { this._vrFight = null; return null; }
      if (!this._vrFight || this._vrFight.stand !== stand || this._vrFight.fp !== this._vrFp) {
        const scale = this._battle.scale;
        this._vrFight = {
          id: 'battle', stand, fp: this._vrFp,
          unitsPerMeter: VR_UNITS_PER_METER * scale,
          eyeHeightHint: VR_FP_EYE_HEIGHT_M,
          extent: [this._battle.span, this._battle.span],
          start: () => ({
            x: stand[0], y: stand[1], z: stand[2],
            yaw: Math.PI + Math.atan2(stand[3] - stand[0], stand[4] - stand[2]),
          }),
          /* First-person hands the controllers to the game here too: its
           * battle menus read the pad. Spectator keeps its free flight. */
          drive: this._vrFp ? (d) => this._vrBattleInput(d) : undefined,
        };
      }
      return this._vrFight;
    }

    _vrPadButtons(d) {
      return (d.buttons.trigger || d.buttons.a ? 0x4000 : 0)  /* Cross */
        | (d.buttons.b ? 0x2000 : 0)                          /* Circle */
        | (d.buttons.x ? 0x1000 : 0)                          /* Triangle */
        | (d.buttons.y ? 0x0008 : 0);                         /* Start */
    }

    /* Whether something on the 2D layer has the pad in the field. */
    _vrMenuUp() {
      if (this._hudState && this._hudState.dialog) return true;
      try { return this.rt.play_menu_is_open() || this.rt.play_screen_covers_scene(); } catch (e) { return false; }
    }

    /* The first-person controllers in a fight: the battle menus read the
     * d-pad, so the left stick presses one direction of it. */
    _vrBattleInput(d) {
      let pad = this._vrPadButtons(d);
      if (Math.hypot(d.x, d.z) > 0.5) {
        pad |= Math.abs(d.x) > Math.abs(d.z)
          ? (d.x > 0 ? 0x0020 : 0x0080)
          : (d.z > 0 ? 0x0010 : 0x0040);
      }
      if (this._vrPrecise) this.rt.set_left_stick(0, 0);
      this._vrDrive = { pad, azimuth: this._vrDrive ? this._vrDrive.azimuth : 0 };
    }

    /* One VR first-person input sample (called once per XR frame by the VR
     * module's drive hook). Routes the left stick into the ENGINE's
     * free-movement controller - the same collision-checked path the keyboard
     * uses - by (a) pointing the engine's camera azimuth along the gaze so
     * "stick forward" walks where the user looks, and (b) feeding the stick
     * as the analog axes of the engine's precise-locomotion decode (falling
     * back to 8-way d-pad bits on a stale cached WASM without that API).
     * Trigger / A = Cross (talk / confirm), B = Circle (cancel). */
    _vrDriveInput(d) {
      /* Azimuth a makes screen-up walk along world (sin a, cos a). */
      const azRad = Math.atan2(d.forward[0], d.forward[1]);
      const azimuth = ((Math.round(azRad / (Math.PI * 2) * 4096) % 4096) + 4096) % 4096;
      /* A menu, a shop or a talk window reads the d-pad, as a fight does. */
      if (this._vrMenuUp()) { this._vrBattleInput(d); return; }
      let pad = this._vrPadButtons(d);
      const hasPrecise = typeof this.rt.set_precise_movement_override === 'function'
        && typeof this.rt.set_left_stick === 'function';
      if (hasPrecise) {
        if (!this._vrPrecise) {
          /* Session-only: never persisted over the player's option. */
          this.rt.set_precise_movement_override(true);
          this._vrPrecise = true;
        }
        const clamp = (v) => Math.max(-127, Math.min(127, Math.round(v * 127)));
        /* PSX stick: +Y is DOWN; our z is forward(+). */
        this.rt.set_left_stick(clamp(d.x), clamp(-d.z));
      } else if (Math.hypot(d.x, d.z) > 0.3) {
        const ang = Math.atan2(d.x, d.z);   /* 0 = forward, + = right */
        const oct = ((Math.round(ang / (Math.PI / 4)) % 8) + 8) % 8;
        const DIR = [0x0010, 0x0030, 0x0020, 0x0060,
          0x0040, 0x00C0, 0x0080, 0x0090];
        pad |= DIR[oct];
      }
      this._vrDrive = { pad, azimuth };
    }

    /* ---------- scene ---------- */

    /* Boot a CDNAME scene through the engine and (re)build everything drawn.
     * Throws the engine's error message when the label doesn't resolve. */
    enter(label) {
      /* A picked scene is that scene's free-roam, never the next leg of an
       * opening the picker interrupted: abandon a live opening chain first
       * (the chain's own hand-offs - the intro-skip, the post-movie leg -
       * bypass this method). `enter_field` itself resets the engine camera
       * so the interrupted shot cannot frame the new scene. Guarded for a
       * cached WASM without the export. */
      if (typeof this.rt.play_abandon_opening_chain === 'function') {
        try { this.rt.play_abandon_opening_chain(); } catch (_) {}
      }
      const state = JSON.parse(this.rt.enter_field(label));
      return this._adopt(state, label);
    }

    /* Enter map `mapId` of the active expansion pack at `spawn` (the map's
     * first when empty) through the engine (`enter_expansion_map`, the twin
     * of the native `play-window --expansion <pack> --map <id>`), then
     * rebuild like any scene entry. */
    enterExpansionMap(mapId, spawn) {
      const state = JSON.parse(this.rt.enter_expansion_map(mapId, spawn || ''));
      return this._adopt(state, state && state.scene);
    }

    /* Hot-reload the active pack from `.lxpack` bytes (the expansion
     * workbench's preview and its Play here): the engine re-activates the
     * pack and, when the player is on one of its maps, re-enters it with the
     * player where they stood (`reload_expansion`); the page then rebuilds
     * like any scene entry. Returns the engine's JSON report. */
    reloadExpansion(bytes) {
      const r = JSON.parse(this.rt.reload_expansion(bytes));
      if (r.reentered) this._adopt(null, this.scene);
      return r;
    }

    /* Land the save a Load / import parked, through the engine's one resume
     * entry (`play_resume_save`: the saved scene, else the running scene,
     * else the opening town - never a New Game; the native window's
     * `BootSession::resume_save`). Rebuilds only when the landing entered a
     * scene. Returns the landing JSON (`landing`, `scene`, `entered`,
     * `state`). */
    resumeSave() {
      const r = JSON.parse(this.rt.play_resume_save());
      if (r.entered) this._adopt(r.state, r.scene);
      else if (r.scene) this.scene = r.scene;
      return r;
    }

    /* Start a New Game through the engine's one entry (`play_new_game`: the
     * seeded slate, then `opdeene`, else `town01`; the native
     * `BootSession::start_new_game`). Same return shape as `resumeSave`. */
    newGame() {
      const r = JSON.parse(this.rt.play_new_game());
      this._adopt(r.state, r.scene);
      return r;
    }

    /* `newGame` / `resumeSave` as the steps the loading window paints between
     * (js/play-loading.js): the entry, the render state it leaves for a second
     * call, the upload, and one undrawn-over frame, so the passes the first
     * frame builds are built under the window. The game does not tick in any
     * of them. */
    newGameSteps() { return this._entrySteps(() => JSON.parse(this.rt.play_new_game())); }

    resumeSteps() {
      return this._entrySteps(() => {
        const r = JSON.parse(this.rt.play_resume_save());
        if (r.landing === 'nowhere') throw new Error('no scene could be entered for this save');
        return r;
      });
    }

    /* `enterExpansionMap` in steps: the map's preparation a slice at a time,
     * with a frame of the window between, then the entry. The first answers
     * how long it worked. */
    expansionMapSteps(mapId, spawn) {
      const prepare = async () => {
        let worked = 0;
        for (let more = true; more;) {
          this.rt.play_load_hold_audio(PREPARE_HOLD_MS);
          const t0 = performance.now();
          more = this.rt.play_load_prepare_map(mapId);
          worked += performance.now() - t0;
          /* A hidden tab gets no animation frame. */
          await new Promise((r) => { requestAnimationFrame(r); setTimeout(r, 100); });
        }
        return worked;
      };
      return [prepare, ...this._entrySteps(() => {
        const state = JSON.parse(this.rt.enter_expansion_map(mapId, spawn || ''));
        return { entered: true, state, scene: state && state.scene };
      })];
    }

    /* `enterExpansionMap` a slice at a time, for a host whose own page shares
     * this thread (the workbench's 3D preview): a generator that yields
     * `[what, done, total]` between slices of about `SLICE_MS` and returns the
     * engine's state. The caller stops the frames first and leaves the engine
     * alone until it is through. */
    * expansionMapSlices(mapId, spawn) {
      let t0 = performance.now();
      const due = () => performance.now() - t0 >= SLICE_MS;
      yield ['prepare', 0, 0];
      t0 = performance.now();
      while (this.rt.play_load_prepare_map(mapId)) {
        if (due()) { yield ['prepare', 0, 0]; t0 = performance.now(); }
      }
      yield ['enter', 0, 0];
      this.rt.play_load_split_entry();
      const state = JSON.parse(this.rt.enter_expansion_map(mapId, spawn || ''));
      yield ['enter', 0, 0];
      while (this.rt.play_load_step_render_state(SLICE_MS)) yield ['enter', 0, 0];
      yield ['meshes', 0, 1];
      t0 = performance.now();
      for (const [done, total] of this.envMeshSlices()) {
        if (due()) { yield ['meshes', done, total]; t0 = performance.now(); }
      }
      yield ['meshes', 1, 1];
      /* The editor goes back and forth between maps: the one left keeps its
       * meshes. A game prepares the maps its exits lead to instead. */
      this._parkOnRebuild = !!this.editorNoPlayer;
      try { this._adopt(state, state && state.scene); } finally { this._parkOnRebuild = false; }
      yield ['draw', 0, 0];
      this.drawHeldFrame();
      yield ['draw', 0, 0];
      return state;
    }

    /* `reloadExpansion` a slice at a time, for the same host: the new version
     * is prepared beside the running map, which goes on drawing, then takes
     * its place in a few calls. A generator that yields `false` between
     * slices of the preparation and `true` once the running map is gone and
     * no frame may be drawn or ticked until it is through; it returns the
     * engine's JSON report. `checked`: the sender validated the pack. `slice`
     * answers how long the next slice may work, in milliseconds. */
    * reloadExpansionSlices(bytes, checked, slice) {
      const rt = this.rt;
      for (const _ of window.LegaiaUtil.readPackSlices(rt, bytes, checked, slice)) yield false;
      let r = JSON.parse(rt.stage_expansion_reload(bytes, !!checked));
      if (!r.staged) return r;
      do yield false; while (rt.step_expansion_reload(slice()));
      yield false;
      r = JSON.parse(rt.commit_expansion_reload());
      if (!r.reentered) return r;
      do yield true; while (rt.play_load_step_render_state(SLICE_MS));
      yield true;
      let t0 = performance.now();
      for (const _ of this.envMeshSlices()) {
        if (performance.now() - t0 >= SLICE_MS) { yield true; t0 = performance.now(); }
      }
      yield true;
      this._adopt(null, this.scene);
      this.resyncClock();
      return r;
    }

    _entrySteps(entry) {
      let r = null;
      return [
        () => { this.rt.play_load_split_entry(); r = entry(); },
        () => { this.rt.play_load_build_render_state(); },
        () => {
          if (r.entered) this._adopt(r.state, r.scene);
          else if (r.scene) this.scene = r.scene;
        },
        () => { this.drawHeldFrame(); },
      ];
    }

    /* Draw the scene as it stands, with no tick: a paused frame. */
    drawHeldFrame() {
      const was = this.paused;
      this.paused = true;
      try { this._frame(); } finally { this.paused = was; }
      this.resyncClock();
    }

    /* The next frame's ticks count from now: a load is not play time. */
    resyncClock() {
      this._simLast = performance.now();
      if (typeof this.rt.play_resync_sim_clock === 'function') this.rt.play_resync_sim_clock();
    }

    /* Rebuild the page-side scene after the engine entered one. */
    _adopt(state, label) {
      this._rebuild();
      this.scene = (state && state.scene) || label;
      /* Demo tile board (`?tileboard=1`): the browser's twin of the native
       * window's `LEGAIA_TILE_BOARD_DEMO=1`, which no browser can set. No
       * retail scene installs a board, so without a trigger the per-cell
       * draw pass is unreachable on this host. */
      if (/[?&]tileboard=1\b/.test(location.search)
          && typeof this.rt.play_install_demo_tile_board === 'function') {
        try { this.rt.play_install_demo_tile_board(); } catch (e) {}
      }
      if (this.vr) {
        this.vr.setReady(true);
        /* A live session survives a scene swap (same canvas / GL context) - just
         * re-place the viewer in the new map. */
        this.vr.respawn();
      }
      return state;
    }

    /* Swap in a freshly-instantiated engine (after a WASM trap poisoned the
     * previous one) and re-enter `label`, then resume the loop. Reuses the
     * existing GL renderer + canvas + input listeners - only the engine handle
     * changes, so every callback that reads `this.rt` picks up the new one.
     * The page's `recoverRuntime` builds the fresh runtime from cached disc
     * bytes and drives this (Bug-3 recovery). */
    recover(newRuntime, label) {
      this.rt = newRuntime;
      if (typeof this.rt.set_view_widen === 'function') {
        try { this.rt.set_view_widen(this.viewWiden || 1); } catch (e) { /* presentation-only */ }
      }
      this.stop();               /* the trapped loop is dead; clear its raf id */
      this._vrDrive = null;
      this._audioUp = false;     /* fresh engine has no audio output yet */
      const st = this.enter(label);
      this.start();
      return st;
    }

    /* Take over the running scene from `old`, whose graphics context was lost
     * and given back empty: the engine is untouched, so everything drawn is
     * uploaded again from it and the game goes on where it stood. */
    continueFrom(old) {
      this.paused = old.paused;
      this.focusPaused = old.focusPaused;
      this.settingsPaused = old.settingsPaused;
      this.debugCamera = old.debugCamera;
      this.cam = old.cam;
      this._adopt(null, old.scene);
      this._audioUp = old._audioUp;
      this.start();
    }

    /* ---------- loop ---------- */

    start() {
      if (this.raf) return;
      if (this.vr && this.vr.isActive()) return;   /* the XR loop is driving */
      const tick = () => {
        this.raf = requestAnimationFrame(tick);
        /* Ahead of the draw: resizing the canvas after one would throw its frame away. */
        const t0 = performance.now();
        /* Paused with another window in front, the picture stands still: 30 draws a
         * second, as the desktop window makes. */
        if (this.focusPaused && t0 - this._drawnAt < 30) return;
        this._drawnAt = t0;
        if (this._quality) this._sampleQuality(t0);
        /* An engine call the frame does not guard itself: a trap there left a
         * dead engine under a loop that threw on every frame for good. Any
         * other error is the page's own, and the next frame may be fine. */
        try { this._frame(); } catch (e) {
          if (!(e instanceof WebAssembly.RuntimeError) && !/recursive use of an object/.test(e && e.message)) throw e;
          this._onEngineTrap('frame', e);
        }
        this._frameCost = performance.now() - t0;
        /* What is left of the frame goes to sharing the scene's vertices
         * (webgl-tmd-weld.js), a mesh or so at a time. */
        const r = this.renderer;
        if (r && r.weldStep) r.weldStep(Math.max(2, Math.min(6, 10 - this._frameCost), this._frameCost * 0.15));
      };
      this.raf = requestAnimationFrame(tick);
    }

    stop() {
      /* The boot screens paint the overlay canvas while the view is stopped. */
      this._overlayPainted = null;
      /* And they paint it as a DOM canvas: a last frame that composited the
       * layers into GL (one carrying `over` screen primitives - a party
       * wipe's held black is one) left the canvas hidden, and the title the
       * wipe lands on then drew every frame into a canvas nobody saw. */
      if (this._layersInGl) {
        this._layersInGl = false;
        if (this.menuOverlay) this.menuOverlay.style.visibility = '';
      }
      if (this.raf) cancelAnimationFrame(this.raf);
      this.raf = 0;
    }

    setPaused(on) { this.paused = !!on; }
    step() { this.stepOnce = true; }

    /* Bring up the WebAudio BGM backend from inside a user gesture (browser
     * autoplay policy), on the page's one AudioContext (`legaiaPlayAudioInit`
     * below); a call ahead of the page's first gesture waits for it. Idempotent: initialises the output once, then always
     * resumes the AudioContext (browsers open it suspended even in a gesture).
     * The scene's music plays itself - every engine tick routes the field VM's
     * op-0x35 BGM events into the output - so there is nothing to start here.
     * Tolerant of a stale cached WASM without the audio methods. */
    _enableAudio() {
      const rt = this.rt;
      if (!rt || typeof rt.audio_init !== 'function') return;
      try {
        if (typeof rt.audio_ready === 'function' ? !rt.audio_ready() : !this._audioUp) {
          if (!this._audioRetry) this._audioRetry = () => this._enableAudio();
          if (!window.legaiaPlayAudioInit(rt, this._audioRetry)) return;
          this._audioUp = true;
        }
        if (typeof rt.audio_resume === 'function') rt.audio_resume();
        /* `audio_init` parks the engine's default gain on the GainNode, which
         * would silently override wherever the page's volume slider is sitting
         * (and does, after a trap-recovery rebuild). Re-assert the control. */
        if (typeof window.__playApplyVolume === 'function') window.__playApplyVolume();
        /* Same for the dev-menu opt-in: a rebuilt runtime starts with it off,
         * so re-assert whatever the page checkbox says. */
        if (typeof window.__playApplyDevMenu === 'function') window.__playApplyDevMenu();
      } catch (e) { console.warn('play audio enable', e); }
    }

    /* A movie is up: read before the frame's service and ticks, so a frame and its
     * PSX target agree. The overlay shows in the same frame this first reads true
     * (`LegaiaPlayFmv.service`) and goes in the frame after this last does. */
    _movieCovers() {
      return !!this.rt && typeof this.rt.play_fmv_active === 'function' && this.rt.play_fmv_active();
    }

    /* Serve one lazy CD-XA staging request per frame, oldest first: the engine
     * names a file's read span (`play_xa_stage_requests_json`), the page hands
     * those raw 2352-byte sectors back (`play_xa_install_span`), which decodes
     * that one channel and replays the clip request. A scene's and a round's
     * likely lines are listed before they are raised, so every listed file is read
     * now (js/play-disc.js), widest span per file, and the disc holds it until no
     * row names that file. A span that will not read is installed empty, which
     * drops its row: the engine counts the clip unstaged, and the rows behind it
     * go on. No disc on the page means nothing is served. */
    _serveXaStage(rt) {
      if (typeof rt.play_xa_stage_requests_json !== 'function') return;
      const disc = window.__playDisc;
      if (!disc) return;
      let reqs = [];
      try { reqs = JSON.parse(rt.play_xa_stage_requests_json()) || []; } catch (e) { return; }
      const want = this._xaWant(disc, reqs);
      const req = reqs[0];
      if (!req) return;
      let sectors = disc.span(req.lba, req.sectors);
      if (!sectors) {
        const widest = want.get(req.lba);
        if (!disc.failedSpan(req.lba, widest)) return;
        console.warn('xa stage: the disc would not read', req.path);
        disc.release(req.lba, widest);
        want.delete(req.lba);
        sectors = new Uint8Array(0);
      } else if (!sectors.length) {
        return;
      }
      try { rt.play_xa_install_span(req.path, sectors, req.channel); }
      catch (e) { console.warn('xa stage', req.path, e); }
    }

    /* Have the disc read and hold what these rows name, within what may stay
     * resident (the oldest row is read whatever its size), and let go of what no
     * row names any more. Rows of one file share its widest read, since each
     * span starts at the file's first sector. */
    _xaWant(disc, reqs) {
      const want = new Map();
      for (const r of reqs) want.set(r.lba, Math.max(want.get(r.lba) || 0, r.sectors));
      const held = this._xaHeld;
      if (held) {
        for (const [lba, n] of held.want) {
          if (held.disc !== disc || want.get(lba) !== n) held.disc.release(lba, n);
        }
      }
      const { RAW, RESIDENT_CAP } = window.LegaiaPlayDisc;
      let room = RESIDENT_CAP, oldest = true;
      for (const [lba, n] of want) {
        if (!oldest && n * RAW > room) { want.delete(lba); continue; }
        room -= n * RAW;
        oldest = false;
        disc.prefetch(lba, n);
      }
      this._xaHeld = { disc, want };
      return want;
    }

    /* A WASM trap (or any throw from an engine call) during the frame poisons
     * the engine instance. Stop the dead loop and hand the message to the page,
     * whose `onError` rebuilds a fresh runtime from cached disc bytes and
     * resumes - no page reload (Bug-3 recovery). Unifies every in-frame engine
     * call (tick, scene rebuild, per-frame pose reads, draw) onto one path so
     * none can escape uncaught and freeze the loop. */
    _onEngineTrap(where, e) {
      console.warn(where, e);
      this.stop();
      if (this.opts.onError) this.opts.onError((e && e.message) || String(e));
    }

    /* This frame's world-space lens, in the page's Y-UP draw frame.
     *
     * The engine answers it analytically for every retail-model camera
     * (`camera_view::frame_eye` - the inverse of the same view composition
     * `play_camera_vp` uploads), in raw retail Y-down world, so the Y flips
     * on the way out. Only the page's own debug orbit falls through to the
     * orbit formula below. */
    _eye() {
      if (!this.debugCamera && typeof this.rt.play_camera_eye === 'function') {
        try {
          const e = this.rt.play_camera_eye();
          if (e && e.length === 3) return [e[0], -e[1], e[2]];
        } catch (_) { /* fall through to the orbit eye */ }
      }
      const FOV_Y = 0.9;
      const dist = Math.max(this.cam.halfHeight / Math.tan(FOV_Y / 2), 1);
      const sy = Math.sin(this.cam.yaw), cy = Math.cos(this.cam.yaw);
      const sp = Math.sin(this.cam.pitch), cp = Math.cos(this.cam.pitch);
      return [
        this.cam.centerX + dist * sp * sy,
        this.cam.centerY + dist * cp,
        this.cam.centerZ - dist * sp * cy,
      ];
    }

    /* Toggle the camera-occlusion fade (the page's "See-through walls"
     * checkbox; default on, matching the native play-window). Off drops
     * the staged focus immediately so the next frame is fully solid. */
    setOcclusionFade(on) {
      this.occlusionFade = !!on;
      if (!this.occlusionFade) {
        if (this.renderer) this.renderer.clearOcclusionFocus();
      }
    }

    /* The two opt-in render toggles the native window carries
     * (LEGAIA_PSX_RENDER and the `I` key / --dynamic-lighting): PSX
     * rasterisation (vertex snap + 15-bit dither) and the dynamic light.
     * Both default off and both are the identity when off; the page's
     * checkboxes drive them and re-apply on every view rebuild; the
     * renderer picks them up in `_stageFrameState`.
     *
     * PSX rasterisation also draws at the display's own size, the native
     * window's `Renderer::set_native_resolution`: the GL canvas and the 2D
     * overlay canvas take a 320 x 240 backing store, which every pass reads
     * its size from (the viewport, the snap grid, the overlay layout), and
     * the browser magnifies them nearest-neighbour. The snap, the fill rule
     * and the dither are retail's only at stage scale 1, and on a single-sample
     * framebuffer (webgl-psx-target.js). */
    setPsxRender(on) {
      this.psxRender = !!on;
      this._applyNativeResolution();
      if (this.temporalAa) this.setTemporalAa(true);
    }

    _applyNativeResolution() { applyViewShape(this); }

    /* The *Aspect* and *Resolution* rows (`OptionsState::view_aspect` /
     * `render_scale`); the page persists them through the runtime. */
    setViewAspect(label) {
      this.viewAspectLabel = label;
      this._applyNativeResolution();
    }

    setRenderScale(label) {
      this.renderScaleLabel = label;
      this._applyNativeResolution();
    }

    setDynamicLighting(on) {
      this.dynLighting = !!on;
    }

    /* The point lights' shadow sub-layer (the native window's `Y`); on
     * unless the "Lamp shadows" box is cleared. */
    setDynShadows(on) {
      this._dynShadowsWanted = !!on;
      this.dynShadows = this._dynShadowsWanted && !this._qualityOff('shadows');
    }

    /* Bloom (the native window's F10): drawn by `_drawBloom` over the
     * finished 3D frame. Off unless the player ticked it. */
    setBloom(on) {
      this.bloom = !!on;
    }

    /* The display filter (`OptionsState::display_filter`, the window's row of
     * the same name): `off`, `sharp-bilinear`, `scanlines`, `crt` or `lcd`,
     * drawn by `_drawDisplayFilter` over the finished picture. */
    setDisplayFilter(label) {
      this.displayFilter = String(label || 'off');
    }

    /* Texture filter (the native window's Texture filter row): the shader
     * code of `rt.texture_filter_code` - 0 nearest, 1 bilinear, 2 xBR. The
     * renderer samples nearest under PSX rasterisation whatever is set. */
    setTextureFilter(code) {
      this.renderer.setTextureFilter(code | 0);
    }

    /* Ambient occlusion + contact shadows (the native window's Home): the
     * scene pass asks the engine for this frame's packet through the hook
     * (`play_ssao_frame`, empty while the persisted option is off) and runs
     * webgl-ssao.js between its opaque and blend draws. */
    setSsao(on) {
      this.ssao = !!on;
      /* Temporal AA reads the pass's G-buffer for its motion, so the hook
       * stays installed while either is on; the engine's packet says
       * whether the AO itself runs (`play_ssao_frame`). */
      const gbufForTaa = !!this.temporalAa && !this.psxRender;
      this.renderer.ssaoFrame = (this.ssao && !this._qualityOff('ssao')) || gbufForTaa
        ? (vp) => (this.rt && typeof this.rt.play_ssao_frame === 'function'
          ? this.rt.play_ssao_frame(vp) : null)
        : null;
    }

    /* Temporal AA (the native window's Insert): the scene pass asks the
     * engine for this frame's packet through the hook (`play_taa_frame`,
     * empty while the persisted option is off), jitters its camera by it,
     * and the frame loop resolves it (webgl-taa.js). Off under the
     * PlayStation pixel look, as on the native window. */
    setTemporalAa(on) {
      this.temporalAa = !!on;
      const active = this.temporalAa && !this.psxRender;
      this.renderer.taaFrame = active
        ? (vp, w, h) => (this.rt && typeof this.rt.play_taa_frame === 'function'
          ? this.rt.play_taa_frame(vp, w, h) : null)
        : null;
      this.setSsao(this.ssao);
    }

    /* The automatic step-down (play-quality-ladder.js), armed by the play page.
     *
     * A rung is a view-side state over the player's option, which it never
     * touches: `rt.set_ssao` and the rest persist, so nothing here calls them,
     * and the option box keeps reading what the player chose. The setters above
     * fold the rung in, so a page re-apply cannot lift it. Retail mode and PSX
     * rasterisation are `exempt`: no rung steps, and one already stepped stops
     * counting while they hold. Lives only as long as the page.
     *
     * `onStep(ids, stepped)` tells the page what is off now, for its note;
     * `stepped` is true when the ladder just took a step. */
    armQualityLadder(exempt, onStep) {
      this._qualityExempt = exempt;
      this._qualityNote = onStep;
      this._quality = new window.LegaiaQualityLadder(QUALITY_RUNGS.map((r) => ({
        id: r.id,
        applicable: () => r.applicable(this),
        apply: () => this._applyQuality(),
      })), exempt, displayRate.missMs ? { missMs: displayRate.missMs } : undefined);
    }

    _qualityOff(id) {
      const q = this._quality;
      return !!q && q.stepped.includes(id) && !q.chosen.has(id) && !this._qualityExempt();
    }

    _applyQuality() {
      this.setSsao(this.ssao);
      this.setDynShadows(this._dynShadowsWanted !== false);
      this._applyNativeResolution();
    }

    /* The player decided about this rung (its box or its key). */
    noteQualityChoice(id) {
      if (!this._quality) return;
      this._quality.choose(id);
      this._applyQuality();
      if (this._qualityNote) this._qualityNote(this.qualitySteps());
    }

    /* The rungs in force, for the note and for a check. */
    qualitySteps() {
      return this._quality ? this._quality.stepped.filter((id) => this._qualityOff(id)) : [];
    }

    /* The *Automatic quality* box: off puts everything back, on watches anew. */
    setAutoQuality(on) {
      if (!this._quality) return;
      this.restoreQuality();
      if (on) this._quality.arm();
    }

    /* The note's undo: everything back, and no more steps this session. */
    restoreQuality() {
      if (!this._quality) return;
      this._quality.disarm();
      this._quality.stepped.length = 0;
      this._applyQuality();
      if (this._qualityNote) this._qualityNote([]);
    }

    _sampleQuality(t0) {
      const counts = !this.paused && !this.focusPaused && !document.hidden && !this._fmvUp();
      if (this._quality.sample(t0, this._frameCost || 0, counts) && this._qualityNote) {
        this._qualityNote(this.qualitySteps(), true);
      }
    }

    _fmvUp() {
      try { return typeof this.rt.play_fmv_active === 'function' && this.rt.play_fmv_active(); }
      catch (e) { return false; }
    }

    /* Stage this frame's camera.
     *
     * Default: the ENGINE's. `play_camera_vp` resolves which camera owns the
     * frame and returns the retail view-projection for it, which goes on
     * `cam.vp` - the explicit override `buildWorldOrbitVp` checks first, the
     * same channel the battle frame already used for `battle_cam_script`.
     * The orbit fields are kept in step underneath it so the debug vantage,
     * the VR spawn and the FX billboards read a sane camera basis if the
     * engine ever hands back nothing.
     *
     * Debug orbit (`F3`): the page's own vantage frames the scene, mirroring
     * the native window's `field_debug_camera`. The engine builds its matrix
     * too (`play_debug_orbit_vp`), so the effects it projects land on the
     * meshes; without the export `buildWorldOrbitVp` frames it alone. */
    _stageEngineCamera(pt) {
      const t = pt || this.rt.player_transform();
      this.cam.centerX = t[0];
      /* Retail Y is down-positive, and the draw frame flips it; target a little
       * above the floor so the camera looks at the character, not their feet. */
      this.cam.centerY = -t[1] + 60;
      this.cam.centerZ = t[2];
      /* The expansion workbench preview's free camera turns around its own
       * focus (draw frame, Y up) instead of the player. */
      if (this.debugCamera && this.editorFocus) {
        this.cam.centerX = this.editorFocus[0];
        this.cam.centerY = this.editorFocus[1];
        this.cam.centerZ = this.editorFocus[2];
      }
      this.cam.roll = 0;
      if (this.debugCamera || typeof this.rt.play_camera_vp !== 'function') {
        this.cam.vp = null;
        if (this.debugCamera && typeof this.rt.play_debug_orbit_vp === 'function') {
          const c = this.renderer.canvas;
          const aspect = c.width / Math.max(c.height, 1);
          const cam = this.cam;
          const m = this.rt.play_debug_orbit_vp(
            Float32Array.of(cam.centerX, cam.centerY, cam.centerZ), cam.yaw || 0,
            Math.max(0, Math.min(1.45, cam.pitch || 0)),
            worldOrbitDistance(cam, aspect), WORLD_ORBIT_FOV_Y, aspect);
          if (m.length === 16) cam.vp = Float32Array.from(m);
        }
        return;
      }
      if (typeof this.rt.play_clear_debug_orbit === 'function') this.rt.play_clear_debug_orbit();
      let vp = null;
      try {
        const c = this.renderer.canvas;
        const m = this.rt.play_camera_vp(c.width, Math.max(c.height, 1));
        if (m && m.length === 16) vp = Float32Array.from(m);
      } catch (e) { vp = null; }
      this.cam.vp = vp;
    }

    dispose() {
      this.stop();
      if (this.vr) { this.vr.destroy(); this.vr = null; }
      window.removeEventListener('keydown', this._onDown);
      window.removeEventListener('keyup', this._onUp);
      window.removeEventListener('keydown', this._onHotkey);
      window.removeEventListener('keyup', this._onShotUp);
      window.removeEventListener('blur', this._onBlur);
      if (this._canvasInput) this._canvasInput.abort();
      if (this._displayFilter) { this._displayFilter.dispose(); this._displayFilter = null; }
      if (this._screenPrims) { this._screenPrims.dispose(); this._screenPrims = null; }
      if (this._fogPass) { this._fogPass.dispose(); this._fogPass = null; }
      if (this._psxTarget) { this._psxTarget.dispose(); this._psxTarget = null; }
      if (this.renderer) { this.renderer.dispose(); this.renderer = null; }
    }
  }

  /* The display's own rate, off the page's first animation frames, before
   * there is a game to slow them: the ladder's cadence is then the desktop
   * window's (`quality_ladder::miss_ms_for`: a quarter over the display's gap,
   * one faster than 60 counting as 60). Nothing until they are counted, or on
   * a page that opened hidden, which leaves the ladder its default. */
  const displayRate = { missMs: 0 };
  (function measureDisplayRate() {
    const gaps = [];
    let last = 0;
    const step = (now) => {
      const gap = now - last;
      if (last && gap > 2 && gap < 200) gaps.push(gap);
      last = now;
      if (gaps.length < 60) { requestAnimationFrame(step); return; }
      gaps.sort((a, b) => a - b);
      const hz = 1000 / gaps[15];
      if (hz >= 20) displayRate.missMs = 1250 / Math.min(hz, 60);
    };
    requestAnimationFrame(step);
  })();

  /* The rungs, in the order the ladder spends them; see browser-host.md for
   * what each is measured to pay. `applicable` skips a rung already off. */
  const QUALITY_RUNGS = [
    /* A pass the driver could not build is already off; spending a rung on
     * it would buy nothing. */
    { id: 'ssao', applicable: (v) => !!v.ssao && !(v.renderer && v.renderer._ssaoBroken) },
    { id: 'lines720', applicable: (v) => !v.psxRender && v.sceneLines > 720 },
    { id: 'scale75', applicable: (v) => !v.psxRender && v.sceneLines > 540 },
    { id: 'scale50', applicable: (v) => !v.psxRender && v.sceneLines > 360 },
    { id: 'shadows', applicable: (v) => !!v.dynLighting && v._dynShadowsWanted !== false },
  ];

  /* Open the engine's audio output on the page's one AudioContext
   * (`LegaiaSound.context()`, js/audio-toggle.js), the context the FMV
   * fallback and the embedded minigames' BGM use too. Ahead of the page's
   * first gesture there is no context to open on: `retry` runs on that
   * gesture instead, and this answers false. A bundle without
   * `audio_init_on`, a page without the shared module, and the workbench's
   * same-origin preview frame (whose gesture lands in the parent document,
   * not here) take the engine's own context, as before. */
  const audioRetries = new Set();
  window.legaiaPlayAudioInit = function (rt, retry) {
    const shared = window.LegaiaSound && LegaiaSound.context;
    const framed = window.parent !== window;
    if (shared && typeof rt.audio_init_on === 'function' && !framed) {
      const ctx = LegaiaSound.context();
      if (!ctx) {
        if (typeof retry === 'function' && !audioRetries.has(retry)) {
          audioRetries.add(retry);
          LegaiaSound.onUnlock(() => { audioRetries.delete(retry); retry(); });
        }
        return false;
      }
      return !!rt.audio_init_on(ctx);
    }
    return !!rt.audio_init();
  };

  window.PlayView = PlayView;
  /* Drawn by PlayView._drawScreenPrims (play-view-frame.js). */
  window.LegaiaScreenPrimPass = ScreenPrimPass;
})();
