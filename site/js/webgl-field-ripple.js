/* The field ripple on the play page - the browser twin of the native
 * renderer's row warp (crates/engine-render/src/renderer/field_ripple.rs).
 * Retail's field overlay (`FUN_801D7EA0`) redraws each of the frame's first
 * 224 display rows from its own copy, stretched across the row's band
 * `x_a .. x_c` (`u 0 .. 255` over `x_a .. x_b`, then `255 .. 319` over
 * `x_b .. x_c`), and clears the rest of the row to black. In a widened view
 * the row's two slopes run on to the view's own edges instead. The rows are the
 * engine's (`play_field_ripple_rows`, empty while no ripple is up).
 *
 * Drawn over the finished 3D frame (after bloom and the temporal resolve,
 * before the spatial post chain, the screen prims and the HUD), as the
 * native pass is. The default framebuffer cannot be sampled, so its colour
 * is blitted into a texture first. */
(function () {
  'use strict';

  const VS = `#version 300 es
void main() {
  float x = float((gl_VertexID << 1) & 2);
  float y = float(gl_VertexID & 2);
  gl_Position = vec4(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
}`;

  const FS = `#version 300 es
precision highp float;
uniform sampler2D u_src;
uniform sampler2D u_rows;
// The stage column: x, top (from the frame's top), target pixels a display
// column and a display row span.
uniform vec4 u_vp;
// x = 1 on the PSX native canvas (the GPU's truncated texel column);
// y = the frame's height, z = the display columns a widened view shows past
// each side.
uniform vec4 u_mode;
out vec4 o_color;
void main() {
  ivec2 here = ivec2(gl_FragCoord.xy);
  float fy = u_mode.y - gl_FragCoord.y;
  float dx = (gl_FragCoord.x - u_vp.x) / u_vp.z;
  float dy = (fy - u_vp.y) / u_vp.w;
  int row = int(floor(dy));
  float margin = u_mode.z;
  if (row < 0 || row >= 224 || dx < -margin || dx >= 320.0 + margin) {
    o_color = texelFetch(u_src, here, 0);
    return;
  }
  vec4 r = texelFetch(u_rows, ivec2(row, 0), 0);
  float x = u_mode.x > 0.5 ? floor(dx) : dx;
  if (margin <= 0.0 && (x < r.x || x >= r.z)) {
    o_color = vec4(0.0, 0.0, 0.0, 1.0);
    return;
  }
  float u = x < r.y
    ? (x - r.x) * 255.0 / max(r.y - r.x, 1.0)
    : 255.0 + (x - r.y) * 64.0 / max(r.z - r.y, 1.0);
  if (u_mode.x > 0.5) u = floor(u) + 0.5;
  int sx = clamp(int(floor(u_vp.x + u * u_vp.z)), 0, textureSize(u_src, 0).x - 1);
  o_color = texelFetch(u_src, ivec2(sx, here.y), 0);
}`;

  class LegaiaFieldRipplePass {
    constructor(gl) {
      this.gl = gl;
      const sh = (type, src) => {
        const s = gl.createShader(type);
        gl.shaderSource(s, src);
        gl.compileShader(s);
        if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
          throw new Error('field ripple shader: ' + gl.getShaderInfoLog(s));
        }
        return s;
      };
      const p = gl.createProgram();
      gl.attachShader(p, sh(gl.VERTEX_SHADER, VS));
      gl.attachShader(p, sh(gl.FRAGMENT_SHADER, FS));
      gl.linkProgram(p);
      if (!gl.getProgramParameter(p, gl.LINK_STATUS)) {
        throw new Error('field ripple link: ' + gl.getProgramInfoLog(p));
      }
      this.prog = p;
      this.loc = {
        src: gl.getUniformLocation(p, 'u_src'),
        rows: gl.getUniformLocation(p, 'u_rows'),
        vp: gl.getUniformLocation(p, 'u_vp'),
        mode: gl.getUniformLocation(p, 'u_mode'),
      };
      this.vao = gl.createVertexArray();
      this.rowsTex = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, this.rowsTex);
      this._nearest();
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, 224, 1, 0, gl.RGBA, gl.FLOAT, null);
      gl.bindTexture(gl.TEXTURE_2D, null);
      this.scene = null;
      this.rowData = new Float32Array(224 * 4);
    }

    _nearest() {
      const gl = this.gl;
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    }

    _ensure(w, h) {
      const gl = this.gl;
      if (this.scene && this.scene.w === w && this.scene.h === h) return;
      if (this.scene) {
        gl.deleteFramebuffer(this.scene.fbo);
        gl.deleteTexture(this.scene.tex);
      }
      const attrs = gl.getContextAttributes();
      const rgb = !(attrs && attrs.alpha);
      const tex = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texImage2D(gl.TEXTURE_2D, 0, rgb ? gl.RGB8 : gl.RGBA8, w, h, 0,
        rgb ? gl.RGB : gl.RGBA, gl.UNSIGNED_BYTE, null);
      this._nearest();
      const fbo = gl.createFramebuffer();
      gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.bindTexture(gl.TEXTURE_2D, null);
      this.scene = { tex, fbo, w, h };
    }

    /* `rows`: the engine's flat `x_a, x_b, x_c` per display row; `psx`:
     * whether the canvas is the PSX native frame. Returns whether it drew. */
    draw(rows, psx) {
      const gl = this.gl;
      if (!rows || rows.length < 224 * 3) return false;
      const w = gl.drawingBufferWidth, h = gl.drawingBufferHeight;
      if (!(w > 0 && h > 0)) return false;
      this._ensure(w, h);
      while (gl.getError() !== gl.NO_ERROR) { /* drain */ }
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
      gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, this.scene.fbo);
      gl.blitFramebuffer(0, 0, w, h, 0, 0, w, h, gl.COLOR_BUFFER_BIT, gl.NEAREST);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      if (gl.getError() !== gl.NO_ERROR) throw new Error('field ripple: the frame cannot be copied');
      const d = this.rowData;
      for (let i = 0; i < 224; i++) {
        d[i * 4] = rows[i * 3];
        d[i * 4 + 1] = rows[i * 3 + 1];
        d[i * 4 + 2] = rows[i * 3 + 2];
        d[i * 4 + 3] = 0;
      }
      gl.bindTexture(gl.TEXTURE_2D, this.rowsTex);
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 224, 1, gl.RGBA, gl.FLOAT, d);
      const column = Math.min(w, Math.round(h * 4 / 3));
      const viewport = gl.getParameter(gl.VIEWPORT);
      const scissor = gl.isEnabled(gl.SCISSOR_TEST);
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.DEPTH_TEST);
      gl.depthMask(false);
      gl.disable(gl.CULL_FACE);
      gl.disable(gl.BLEND);
      gl.viewport(0, 0, w, h);
      gl.useProgram(this.prog);
      gl.uniform4f(this.loc.vp, (w - column) / 2, 0, column / 320, h / 240);
      gl.uniform4f(this.loc.mode, psx ? 1 : 0, h, (w - column) / 2 * 320 / column, 0);
      gl.uniform1i(this.loc.src, 0);
      gl.uniform1i(this.loc.rows, 1);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, this.scene.tex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, this.rowsTex);
      gl.bindVertexArray(this.vao);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.bindVertexArray(null);
      gl.bindTexture(gl.TEXTURE_2D, null);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, null);
      gl.enable(gl.DEPTH_TEST);
      gl.depthMask(true);
      gl.viewport(viewport[0], viewport[1], viewport[2], viewport[3]);
      if (scissor) gl.enable(gl.SCISSOR_TEST);
      return true;
    }
  }

  window.LegaiaFieldRipplePass = LegaiaFieldRipplePass;
})();
