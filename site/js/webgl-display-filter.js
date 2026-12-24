/* The display filter on the play page - the browser twin of the native
 * renderer's display filter (crates/engine-render/src/renderer/display_filter.rs).
 * An ENHANCEMENT, not retail, and off by default: the last pass over the whole
 * presented picture - the 3D, the screen layers, the HUD and the text - which
 * magnifies it onto the screen as sharp-bilinear blocks, scanlines, a
 * consumer-TV CRT or a handheld LCD grid.
 *
 * It draws on a canvas of its own, laid over the GL canvas and the menu
 * overlay at the screen's own pixel size: the GL canvas keeps the frame as
 * drawn (320 x 240 under PSX rasterisation), so every read of the frame - the
 * battle-intro capture, the photo grab, the screenshot key - reads it
 * unfiltered, as the native window's captures do. Each frame the finished GL
 * canvas (with the menu overlay composited into it) is uploaded as a texture
 * and filtered onto this canvas. Off, the canvas is hidden and nothing here
 * runs.
 *
 * The uniform block is the engine's (`legaia_render_kernels::display_filter::
 * FilterUniforms`, `play_display_filter_uniforms`), so both hosts key the same
 * 240-line grid and fade it the same way on a small picture. The GLSL below is
 * a transcription of the native WGSL - the `display_filter_parity` test holds
 * the two together.
 *
 * The CRT is written for this port in the spirit of Timothy Lottes'
 * public-domain crt-lottes; no shader source is transcribed. */
(function () {
  'use strict';

  /* One triangle over the canvas; v_uv runs 0..1 with a top-left origin, the
   * texture's own (a canvas uploads with its top row at t = 0). */
  const VS = `#version 300 es
out vec2 v_uv;
void main() {
  float x = float((gl_VertexID << 1) & 2);
  float y = float(gl_VertexID & 2);
  v_uv = vec2(x, y);
  gl_Position = vec4(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}`;

  const FS_FILTER = `#version 300 es
precision highp float;
uniform sampler2D u_tex;
uniform vec4 u_src;
uniform vec4 u_out;
uniform vec4 u_mode;
uniform vec4 u_look;
in vec2 v_uv;
out vec4 o_color;
vec3 scan15(vec3 c) {
  vec3 c5 = floor(clamp(c, vec3(0.0), vec3(1.0)) * 255.0 / 8.0 + 0.001);
  vec3 q = (c5 * 8.0 + floor(c5 / 4.0)) / 255.0;
  return mix(c, q, u_mode.z);
}
vec3 fetch(vec2 uv) {
  return scan15(textureLod(u_tex, uv, 0.0).rgb);
}
vec3 to_lin(vec3 c) {
  return pow(max(c, vec3(0.0)), vec3(2.2));
}
vec3 to_gamma(vec3 c) {
  return pow(clamp(c, vec3(0.0), vec3(1.0)), vec3(0.4545454545));
}
float sharp_axis(float t, float scale) {
  float s = max(scale, 1.0);
  float i = floor(t);
  float cd = t - i - 0.5;
  float r = 0.5 - 0.5 / s;
  return i + (cd - clamp(cd, -r, r)) * s + 0.5;
}
vec3 beam(float d, vec3 c) {
  vec3 sigma = mix(vec3(0.22), vec3(0.36), clamp(c, vec3(0.0), vec3(1.0)));
  return exp(-0.5 * d * d / (sigma * sigma)) / (sigma * 2.5066283);
}
vec3 scan_rows(float x, float uv_y, float yl) {
  float lines = u_out.z;
  float i = floor(yl);
  float d = yl - i - 0.5;
  float j = i + (d < 0.0 ? -1.0 : 1.0);
  float yi = mix(uv_y, (i + 0.5) / lines, u_mode.y);
  float yj = mix(uv_y, (j + 0.5) / lines, u_mode.y);
  vec3 ci = to_lin(fetch(vec2(x, yi)));
  vec3 cj = to_lin(fetch(vec2(x, yj)));
  vec3 beamed = ci * beam(abs(d), ci) + cj * beam(1.0 - abs(d), cj);
  return mix(ci, beamed, u_look.z);
}
vec3 scanlined(vec2 uv) {
  float x = sharp_axis(uv.x * u_src.x, u_mode.w) * u_src.z;
  float lines = u_out.z;
  float half_px = 0.25 / u_out.y;
  vec3 a = scan_rows(x, uv.y - half_px, (uv.y - half_px) * lines);
  vec3 b = scan_rows(x, uv.y + half_px, (uv.y + half_px) * lines);
  return (a + b) * 0.5;
}
vec2 warp(vec2 uv, float k) {
  vec2 c = uv * 2.0 - 1.0;
  vec2 w = c * vec2(1.0 + c.y * c.y * 0.03125 * k, 1.0 + c.x * c.x * 0.0416666667 * k);
  return w * 0.5 + 0.5;
}
float corner_cover(vec2 uv) {
  vec2 size = u_out.xy;
  float rad = 0.03 * size.y;
  vec2 q = abs(uv - 0.5) * size - (0.5 * size - vec2(rad));
  float dist = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - rad;
  return clamp(0.5 - dist, 0.0, 1.0);
}
vec3 grille(float px, float m) {
  float k = px - 3.0 * floor(px / 3.0);
  float dark = 1.0 - m;
  float light = 1.0 + 2.0 * m;
  return vec3(
    k < 1.0 ? light : dark,
    (k >= 1.0 && k < 2.0) ? light : dark,
    k >= 2.0 ? light : dark);
}
vec3 glow_at(vec2 uv) {
  vec2 o = vec2(1.5 / u_out.w, 1.5 / u_out.z);
  vec3 g = to_lin(fetch(uv + vec2(-o.x, -o.y)))
    + to_lin(fetch(uv + vec2(o.x, -o.y)))
    + to_lin(fetch(uv + vec2(-o.x, o.y)))
    + to_lin(fetch(uv + vec2(o.x, o.y)));
  return g * 0.25;
}
vec3 crt(vec2 uv0) {
  vec2 uv = warp(uv0, u_look.x);
  vec3 c = scanlined(uv) + glow_at(uv) * u_look.w;
  c = c * grille(floor(uv0.x * u_out.x), u_look.y);
  float v = uv.x * (1.0 - uv.x) * uv.y * (1.0 - uv.y) * 16.0;
  c = c * pow(clamp(v, 0.0, 1.0), 0.15);
  return to_gamma(c) * corner_cover(uv);
}
vec3 lcd(vec2 uv) {
  vec2 tx = uv * u_src.xy;
  vec2 tc = vec2(sharp_axis(tx.x, u_out.x * u_src.z), sharp_axis(tx.y, u_out.y * u_src.w)) * u_src.zw;
  vec3 c = fetch(tc);
  vec2 cell = uv * vec2(u_out.w, u_out.z);
  vec2 f = cell - floor(cell);
  vec2 px = vec2(u_out.w, u_out.z) / u_out.xy;
  vec2 edge = min(f, 1.0 - f) / px;
  float gap = clamp(min(edge.x, edge.y), 0.0, 1.0);
  return min(c * (1.0 - u_look.z * (1.0 - gap)) * u_look.w, vec3(1.0));
}
void main() {
  vec2 uv = v_uv;
  float mode = u_mode.x;
  if (mode < 1.5) {
    vec2 tx = uv * u_src.xy;
    vec2 tc = vec2(sharp_axis(tx.x, u_out.x * u_src.z), sharp_axis(tx.y, u_out.y * u_src.w)) * u_src.zw;
    o_color = vec4(fetch(tc), 1.0);
    return;
  }
  if (mode < 2.5) {
    o_color = vec4(to_gamma(scanlined(uv)), 1.0);
    return;
  }
  if (mode < 3.5) {
    o_color = vec4(crt(uv), 1.0);
    return;
  }
  o_color = vec4(lcd(uv), 1.0);
}`;

  function compile(gl, type, src) {
    const s = gl.createShader(type);
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
      const log = gl.getShaderInfoLog(s);
      gl.deleteShader(s);
      throw new Error('display filter shader: ' + log);
    }
    return s;
  }

  class DisplayFilterPass {
    /* `under`: the GL canvas the frame is drawn on. The filter's canvas is
     * inserted just after `after` (the menu overlay, else the GL canvas), so
     * the page's notices and the movie layer stay above it. */
    constructor(under, after) {
      this.under = under;
      const cv = document.createElement('canvas');
      cv.className = 'play-display-filter';
      cv.dataset.displayFilter = '1';
      cv.setAttribute('aria-hidden', 'true');
      cv.style.cssText = 'position:absolute;inset:0;width:100%;height:100%;'
        + 'pointer-events:none;display:none;';
      (after || under).insertAdjacentElement('afterend', cv);
      this.canvas = cv;
      const gl = cv.getContext('webgl2', { alpha: false, antialias: false, depth: false,
        premultipliedAlpha: false, preserveDrawingBuffer: false });
      if (!gl) throw new Error('display filter: no WebGL2 context');
      this.gl = gl;
      const vs = compile(gl, gl.VERTEX_SHADER, VS);
      const fs = compile(gl, gl.FRAGMENT_SHADER, FS_FILTER);
      const p = gl.createProgram();
      gl.attachShader(p, vs);
      gl.attachShader(p, fs);
      gl.linkProgram(p);
      gl.deleteShader(vs);
      gl.deleteShader(fs);
      if (!gl.getProgramParameter(p, gl.LINK_STATUS)) {
        throw new Error('display filter program: ' + gl.getProgramInfoLog(p));
      }
      this.prog = p;
      this.loc = {
        tex: gl.getUniformLocation(p, 'u_tex'),
        src: gl.getUniformLocation(p, 'u_src'),
        out: gl.getUniformLocation(p, 'u_out'),
        mode: gl.getUniformLocation(p, 'u_mode'),
        look: gl.getUniformLocation(p, 'u_look'),
      };
      this.vao = gl.createVertexArray();
      this.tex = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, this.tex);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    }

    /* Show or hide the filter's canvas. */
    show(on) {
      this.canvas.style.display = on ? 'block' : 'none';
    }

    /* The screen-pixel size the filter draws at: the canvas box times the
     * device pixel ratio. */
    _fit() {
      const cv = this.canvas;
      const dpr = window.devicePixelRatio || 1;
      const w = Math.max(1, Math.round((cv.clientWidth || this.under.clientWidth || 1) * dpr));
      const h = Math.max(1, Math.round((cv.clientHeight || this.under.clientHeight || 1) * dpr));
      if (cv.width !== w || cv.height !== h) { cv.width = w; cv.height = h; }
      return [w, h];
    }

    /* Filter the GL canvas's finished frame onto this canvas. `uniformsFn(srcW,
     * srcH, outW, outH)` answers the engine's 16-float block
     * (`play_display_filter_uniforms`). */
    draw(uniformsFn) {
      const gl = this.gl;
      const src = this.under;
      if (!src.width || !src.height || gl.isContextLost()) return false;
      const [w, h] = this._fit();
      const u = uniformsFn(src.width, src.height, w, h);
      if (!u || u.length < 16) return false;
      gl.bindTexture(gl.TEXTURE_2D, this.tex);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, src);
      gl.viewport(0, 0, w, h);
      gl.useProgram(this.prog);
      gl.uniform1i(this.loc.tex, 0);
      gl.uniform4f(this.loc.src, u[0], u[1], u[2], u[3]);
      gl.uniform4f(this.loc.out, u[4], u[5], u[6], u[7]);
      gl.uniform4f(this.loc.mode, u[8], u[9], u[10], u[11]);
      gl.uniform4f(this.loc.look, u[12], u[13], u[14], u[15]);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindVertexArray(this.vao);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.bindVertexArray(null);
      return true;
    }

    dispose() {
      const gl = this.gl;
      gl.deleteProgram(this.prog);
      gl.deleteTexture(this.tex);
      gl.deleteVertexArray(this.vao);
      if (this.canvas.parentNode) this.canvas.parentNode.removeChild(this.canvas);
    }
  }

  window.LegaiaDisplayFilterPass = DisplayFilterPass;
})();
