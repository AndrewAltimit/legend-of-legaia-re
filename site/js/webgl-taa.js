/* Temporal anti-aliasing on the play page - the browser twin of the native
 * renderer's TAA (crates/engine-render/src/renderer/temporal_aa.rs). An
 * ENHANCEMENT, not retail, and off by default: the 3D frame is drawn with a
 * different sub-pixel jitter every frame (the scene pass premultiplies its
 * view-projection by the packet's NDC offset) and resolved against a
 * reprojected history, so edges, fences and foliage stop crawling.
 *
 * Drawn over the finished 3D frame - after the fog and the bloom, before
 * the screen-prim layer and the 2D HUD canvas, so the HUD never ghosts:
 *
 * 1. the default framebuffer's colour is blitted into a texture;
 * 2. prep - the motion vectors, from the SSAO pre-pass G-buffer's linear
 *    depth (`w`) and the engine's camera pair (`play_taa_frame`). With no
 *    G-buffer this frame the motion is zero and the neighbourhood clip
 *    alone holds the history to the picture;
 * 3. resolve - a Gaussian 3x3 gather, the history through a five-tap
 *    Catmull-Rom at the reprojected position, clipped to the YCoCg variance
 *    box, blended by motion; into the next history (RGBA16F);
 * 4. present - the history copied onto the frame.
 *
 * The page draws at its canvas size: no upscale (`in_rect` = `out_rect`),
 * and DLSS is native-only. GL's rows run bottom-up; the helpers below take
 * top-down pixels, as the native ones do, and `ld_color` / `ld_aux` /
 * `hist_at` flip the row. Every number arrives from the engine, and the GLSL
 * transcribes the native WGSL function for function - the `taa_parity` test
 * holds the two together. */
(function () {
  'use strict';

  const VS = `#version 300 es
void main() {
  float x = float((gl_VertexID << 1) & 2);
  float y = float(gl_VertexID & 2);
  gl_Position = vec4(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
}`;

  /* The frame block and the shared helpers. */
  const TAA_COMMON_GLSL = `
uniform vec4 u_in_rect;
uniform vec4 u_out_rect;
uniform vec4 u_jitter;
uniform vec4 u_params;
uniform vec4 u_hist;
uniform mat4 u_cur_inv;
uniform mat4 u_prev_vp;
uniform highp sampler2D u_color;
uniform highp sampler2D u_aux;
uniform highp sampler2D u_hist_tex;

vec4 ld_color(ivec2 p) {
  return texelFetch(u_color, ivec2(p.x, int(u_in_rect.w) - 1 - p.y), 0);
}

vec4 ld_aux(ivec2 p) {
  return texelFetch(u_aux, ivec2(p.x, int(u_in_rect.w) - 1 - p.y), 0);
}

vec3 hist_at(vec2 uv) {
  return textureLod(u_hist_tex, vec2(uv.x, 1.0 - uv.y), 0.0).rgb;
}

vec2 taa_motion(vec2 c, float w) {
  if (w <= 0.0 || u_jitter.w < 0.5) {
    return vec2(0.0);
  }
  vec2 cur_uv = (c - u_jitter.xy) / u_in_rect.zw;
  vec2 ndc = vec2(cur_uv.x * 2.0 - 1.0, 1.0 - cur_uv.y * 2.0);
  vec4 p = u_cur_inv * vec4(ndc.x * w, ndc.y * w, 1.0, w);
  vec4 prev = u_prev_vp * p;
  if (prev.w <= 1e-4) {
    return vec2(0.0);
  }
  vec2 prev_uv = vec2(prev.x / prev.w * 0.5 + 0.5, 0.5 - prev.y / prev.w * 0.5);
  return prev_uv - cur_uv;
}

vec3 rgb_to_ycocg(vec3 c) {
  return vec3(
    0.25 * c.r + 0.5 * c.g + 0.25 * c.b,
    0.5 * c.r - 0.5 * c.b,
    -0.25 * c.r + 0.5 * c.g - 0.25 * c.b);
}

vec3 ycocg_to_rgb(vec3 c) {
  return vec3(c.x + c.y - c.z, c.x + c.z, c.x - c.y - c.z);
}

float luma(vec3 c) {
  return dot(c, vec3(0.299, 0.587, 0.114));
}

vec3 sample_history(vec2 pos) {
  vec2 inv = u_hist.xy;
  vec2 t1 = floor(pos - 0.5) + 0.5;
  vec2 f = pos - t1;
  vec2 w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
  vec2 w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
  vec2 w2 = f * (0.5 + f * (2.0 - 1.5 * f));
  vec2 w3 = f * f * (-0.5 + 0.5 * f);
  vec2 w12 = w1 + w2;
  vec2 t0 = (t1 - 1.0) * inv;
  vec2 t3 = (t1 + 2.0) * inv;
  vec2 t12 = (t1 + w2 / max(w12, vec2(1e-5))) * inv;
  vec3 c = hist_at(vec2(t12.x, t0.y)) * (w12.x * w0.y);
  c = c + hist_at(vec2(t0.x, t12.y)) * (w0.x * w12.y);
  c = c + hist_at(vec2(t12.x, t12.y)) * (w12.x * w12.y);
  c = c + hist_at(vec2(t3.x, t12.y)) * (w3.x * w12.y);
  c = c + hist_at(vec2(t12.x, t3.y)) * (w12.x * w3.y);
  float wsum = w12.x * w0.y + w0.x * w12.y + w12.x * w12.y + w3.x * w12.y + w12.x * w3.y;
  return max(c / max(wsum, 1e-5), vec3(0.0));
}

vec3 clip_aabb(vec3 h, vec3 lo, vec3 hi) {
  vec3 centre = 0.5 * (hi + lo);
  vec3 ext = 0.5 * (hi - lo) + vec3(1e-5);
  vec3 v = h - centre;
  vec3 unit = abs(v / ext);
  float m = max(unit.x, max(unit.y, unit.z));
  if (m > 1.0) {
    return centre + v / m;
  }
  return h;
}

vec3 taa_resolve(vec2 o) {
  vec2 uv = o / u_out_rect.zw;
  vec2 size = u_in_rect.zw;
  vec2 pin = uv * size;
  vec2 base = floor(pin + u_jitter.xy);
  vec3 sum = vec3(0.0);
  float wsum = 0.0;
  vec3 m1 = vec3(0.0);
  vec3 m2 = vec3(0.0);
  vec3 nmin = vec3(1e9);
  vec3 nmax = vec3(-1e9);
  float nearest = 1e9;
  float best_w = 1e30;
  vec2 mv = vec2(0.0);
  for (int dy = -1; dy <= 1; dy = dy + 1) {
    for (int dx = -1; dx <= 1; dx = dx + 1) {
      vec2 i = clamp(base + vec2(float(dx), float(dy)), vec2(0.0), size - 1.0);
      ivec2 ip = ivec2(i);
      vec3 c = ld_color(ip).rgb;
      vec2 d = i + 0.5 - u_jitter.xy - pin;
      float d2 = dot(d, d);
      float wt = exp(-2.29 * d2);
      sum = sum + c * wt;
      wsum = wsum + wt;
      vec3 y = rgb_to_ycocg(c);
      m1 = m1 + y;
      m2 = m2 + y * y;
      nmin = min(nmin, y);
      nmax = max(nmax, y);
      nearest = min(nearest, d2);
      if (dx == 0 || dy == 0) {
        vec4 m = ld_aux(ip);
        if (m.z > 0.0 && m.z < best_w) {
          best_w = m.z;
          mv = m.xy;
        }
      }
    }
  }
  vec3 cur = sum / max(wsum, 1e-5);
  /* At the shown size the current frame is the pixel itself (its texel is
   * the unjittered one - u_taa_jitter in webgl-shaders.js). */
  if (u_hist.z >= 0.999) {
    cur = ld_color(ivec2(clamp(floor(pin), vec2(0.0), size - 1.0))).rgb;
  }
  if (u_jitter.z < 0.5) {
    return cur;
  }
  vec2 prev_uv = uv + mv;
  if (any(lessThan(prev_uv, vec2(0.0))) || any(greaterThan(prev_uv, vec2(1.0)))) {
    return cur;
  }
  vec3 hist = sample_history(u_out_rect.xy + prev_uv * u_out_rect.zw);
  vec3 mean = m1 / 9.0;
  vec3 sigma = sqrt(max(m2 / 9.0 - mean * mean, vec3(0.0)));
  vec3 lo = max(nmin, mean - sigma * u_params.w);
  vec3 hi = min(nmax, mean + sigma * u_params.w);
  vec3 clipped = ycocg_to_rgb(clip_aabb(rgb_to_ycocg(hist), lo, hi));
  float vel_px = length(mv * u_out_rect.zw);
  float alpha = mix(u_params.x, u_params.y, clamp(vel_px / u_params.z, 0.0, 1.0));
  if (u_hist.z < 0.999) {
    float r2 = u_hist.z * u_hist.z;
    alpha = alpha * max(exp(-2.29 * nearest / r2), 0.2);
  }
  float wc = alpha / (1.0 + luma(cur));
  float wh = (1.0 - alpha) / (1.0 + luma(clipped));
  return (cur * wc + clipped * wh) / max(wc + wh, 1e-5);
}
`;

  /* Prep: this GL row's motion (top-down pixel `p`), from the G-buffer at
   * the same GL texel. */
  const FS_PREP = `#version 300 es
precision highp float;
precision highp int;
${TAA_COMMON_GLSL}
out vec4 o_color;
void main() {
  vec2 p = vec2(floor(gl_FragCoord.x), u_in_rect.w - 1.0 - floor(gl_FragCoord.y));
  float w = 0.0;
  if (u_jitter.w > 0.5) {
    w = texelFetch(u_aux, ivec2(gl_FragCoord.xy), 0).w;
  }
  o_color = vec4(taa_motion(p + 0.5, w), w, 0.0);
}`;

  /* Resolve: into the next history, at the top-down pixel centre. */
  const FS_RESOLVE = `#version 300 es
precision highp float;
precision highp int;
${TAA_COMMON_GLSL}
out vec4 o_color;
void main() {
  vec2 o = vec2(gl_FragCoord.x, u_out_rect.w - gl_FragCoord.y);
  o_color = vec4(taa_resolve(o), 1.0);
}`;

  /* Present: the history onto the frame, clamped. */
  const FS_PRESENT = `#version 300 es
precision highp float;
uniform highp sampler2D u_src;
out vec4 o_color;
void main() {
  o_color = vec4(clamp(texelFetch(u_src, ivec2(gl_FragCoord.xy), 0).rgb, 0.0, 1.0), 1.0);
}`;

  function compile(gl, type, src) {
    const s = gl.createShader(type);
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
      const log = gl.getShaderInfoLog(s);
      gl.deleteShader(s);
      throw new Error('taa shader: ' + log);
    }
    return s;
  }

  const UNIFORMS = ['u_in_rect', 'u_out_rect', 'u_jitter', 'u_params', 'u_hist',
    'u_cur_inv', 'u_prev_vp', 'u_color', 'u_aux', 'u_hist_tex', 'u_src'];

  function link(gl, vs, fsSrc) {
    const fs = compile(gl, gl.FRAGMENT_SHADER, fsSrc);
    const p = gl.createProgram();
    gl.attachShader(p, vs);
    gl.attachShader(p, fs);
    gl.linkProgram(p);
    gl.deleteShader(fs);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) {
      throw new Error('taa program: ' + gl.getProgramInfoLog(p));
    }
    const loc = {};
    for (const u of UNIFORMS) loc[u] = gl.getUniformLocation(p, u);
    return { p, loc };
  }

  class TaaPass {
    constructor(gl) {
      this.gl = gl;
      if (!gl.getExtension('EXT_color_buffer_float')) {
        throw new Error('taa: no float render targets on this driver');
      }
      const vs = compile(gl, gl.VERTEX_SHADER, VS);
      this.prep = link(gl, vs, FS_PREP);
      this.resolve = link(gl, vs, FS_RESOLVE);
      this.present = link(gl, vs, FS_PRESENT);
      gl.deleteShader(vs);
      this.vao = gl.createVertexArray();
      this.targets = null;
      this.read = 0;
      /* The scene copy's format, settled on the first blit (see
       * webgl-bloom.js: an `alpha: false` canvas is RGB8 or RGBA8). */
      this.sceneRgb = null;
      const attrs = gl.getContextAttributes();
      this.preferRgb = !(attrs && attrs.alpha);
    }

    _tex(w, h, internal, format, type, linear) {
      const gl = this.gl;
      const tex = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texImage2D(gl.TEXTURE_2D, 0, internal, w, h, 0, format, type, null);
      const f = linear ? gl.LINEAR : gl.NEAREST;
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, f);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, f);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      const fbo = gl.createFramebuffer();
      gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      return { tex, fbo };
    }

    _scene(w, h, rgb) {
      const gl = this.gl;
      return rgb
        ? this._tex(w, h, gl.RGB8, gl.RGB, gl.UNSIGNED_BYTE, false)
        : this._tex(w, h, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, false);
    }

    _free() {
      const gl = this.gl;
      if (!this.targets) return;
      const t = this.targets;
      for (const x of [t.scene, t.motion, t.hist[0], t.hist[1]]) {
        gl.deleteFramebuffer(x.fbo);
        gl.deleteTexture(x.tex);
      }
      this.targets = null;
    }

    _ensure(w, h) {
      if (this.targets && this.targets.w === w && this.targets.h === h) return false;
      this._free();
      const gl = this.gl;
      this.targets = {
        w, h,
        scene: this._scene(w, h, this.sceneRgb === null ? this.preferRgb : this.sceneRgb),
        motion: this._tex(w, h, gl.RGBA16F, gl.RGBA, gl.HALF_FLOAT, false),
        hist: [
          this._tex(w, h, gl.RGBA16F, gl.RGBA, gl.HALF_FLOAT, true),
          this._tex(w, h, gl.RGBA16F, gl.RGBA, gl.HALF_FLOAT, true),
        ],
      };
      return true;
    }

    _blit(w, h) {
      const gl = this.gl;
      while (gl.getError() !== gl.NO_ERROR) { /* drain */ }
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
      gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, this.targets.scene.fbo);
      gl.blitFramebuffer(0, 0, w, h, 0, 0, w, h, gl.COLOR_BUFFER_BIT, gl.NEAREST);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      return gl.getError() === gl.NO_ERROR;
    }

    _copyScene(w, h) {
      if (this._blit(w, h)) {
        if (this.sceneRgb === null) this.sceneRgb = this.preferRgb;
        return true;
      }
      if (this.sceneRgb !== null) return false;
      const gl = this.gl;
      this.sceneRgb = !this.preferRgb;
      gl.deleteFramebuffer(this.targets.scene.fbo);
      gl.deleteTexture(this.targets.scene.tex);
      this.targets.scene = this._scene(w, h, this.sceneRgb);
      return this._blit(w, h);
    }

    _frame(prog, packet, w, h, motionOk, historyOk) {
      const gl = this.gl;
      const L = prog.loc;
      gl.useProgram(prog.p);
      gl.uniform4f(L.u_in_rect, 0, 0, w, h);
      gl.uniform4f(L.u_out_rect, 0, 0, w, h);
      gl.uniform4f(L.u_jitter, packet[2], packet[3], historyOk ? 1 : 0, motionOk ? 1 : 0);
      gl.uniform4f(L.u_params, packet[6], packet[7], packet[8], packet[9]);
      gl.uniform4f(L.u_hist, 1 / w, 1 / h, 1, 0);
      gl.uniformMatrix4fv(L.u_cur_inv, false, packet.subarray(10, 26));
      gl.uniformMatrix4fv(L.u_prev_vp, false, packet.subarray(26, 42));
    }

    _bind(unit, loc, tex) {
      const gl = this.gl;
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.uniform1i(loc, unit);
    }

    /* Resolve the frame in the default framebuffer. `packet` is the
     * engine's (`play_taa_frame`); `gbuf` the SSAO pre-pass G-buffer when it
     * ran this frame (its `w` feeds the motion), else null. */
    draw(packet, gbuf) {
      const gl = this.gl;
      const w = gl.drawingBufferWidth, h = gl.drawingBufferHeight;
      if (!(w > 0 && h > 0)) return false;
      if (!(packet instanceof Float32Array)) packet = Float32Array.from(packet);
      const fresh = this._ensure(w, h);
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
        gl.activeTexture(gl.TEXTURE0);
        gl.bindFramebuffer(gl.FRAMEBUFFER, null);
        gl.enable(gl.DEPTH_TEST);
        gl.depthMask(true);
        gl.viewport(viewport[0], viewport[1], viewport[2], viewport[3]);
        if (scissor) gl.enable(gl.SCISSOR_TEST);
      };
      if (!this._copyScene(w, h)) {
        restore();
        throw new Error('taa: the frame cannot be copied on this driver');
      }
      gl.bindVertexArray(this.vao);
      gl.viewport(0, 0, w, h);
      const motionOk = !!gbuf && packet[5] > 0.5;
      const historyOk = !fresh && packet[4] > 0.5;

      gl.bindFramebuffer(gl.FRAMEBUFFER, t.motion.fbo);
      if (motionOk) {
        this._frame(this.prep, packet, w, h, true, historyOk);
        this._bind(1, this.prep.loc.u_aux, gbuf);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
      } else {
        gl.clearColor(0, 0, 0, 0);
        gl.clear(gl.COLOR_BUFFER_BIT);
      }

      const write = 1 - this.read;
      gl.bindFramebuffer(gl.FRAMEBUFFER, t.hist[write].fbo);
      this._frame(this.resolve, packet, w, h, motionOk, historyOk);
      this._bind(0, this.resolve.loc.u_color, t.scene.tex);
      this._bind(1, this.resolve.loc.u_aux, t.motion.tex);
      this._bind(2, this.resolve.loc.u_hist_tex, t.hist[this.read].tex);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.useProgram(this.present.p);
      this._bind(0, this.present.loc.u_src, t.hist[write].tex);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      this.read = write;
      restore();
      return true;
    }

    dispose() {
      const gl = this.gl;
      this._free();
      for (const x of [this.prep, this.resolve, this.present]) gl.deleteProgram(x.p);
      gl.deleteVertexArray(this.vao);
    }
  }

  /* `vp` premultiplied by the NDC translation `(jx, jy)`: column-major, so
   * each column's x and y take jx / jy times its w. */
  TaaPass.jitterVp = function (vp, jx, jy) {
    const out = new Float32Array(vp);
    for (let c = 0; c < 4; c++) {
      out[c * 4 + 0] += jx * vp[c * 4 + 3];
      out[c * 4 + 1] += jy * vp[c * 4 + 3];
    }
    return out;
  };

  window.LegaiaTaaPass = TaaPass;
})();
