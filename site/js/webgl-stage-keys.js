/* Battle effects against the stage by retail's link order in a clean
 * (depth-buffered) frame - the browser twin of the native renderer's
 * crates/engine-render/src/renderer/stage_links.rs, whose header has the rule.
 *
 * Retail links every primitive into one ordering table at its corners' mean
 * depth, so an effect lying in the floor, or reaching a little under it,
 * paints over the floor whole. A depth buffer cuts it off along the floor.
 *
 * `TmdRenderer.renderAssembled` calls `stageKeyPass` between its opaque stage
 * and the rest: the battle stage's draws (`stageKey` placements) again, through
 * the scene program with `u_gbuf` at 2, into an RGBA32F target of their own.
 * Each texel is the stage's surface there: its depth w, the w its primitive
 * links at, and its plane. The effect draws (`stageFx` placements) read it
 * (`stage_fx_w`, webgl-shaders.js). A frame with no effect reaching behind the
 * stage runs no pass (`reaches`), and PSX mode draws the order itself and runs none of this. */
(function () {
  'use strict';

  /* A mesh's triangles under a placement, as clip-space points (x, y, w), nine
   * words a triangle. The eye is the origin there and depth is linear, so
   * planes and sides read off them exactly. Null where the CPU copy is gone
   * or a lift moves the draw's depth off its corners. */
  function clipTris(r, p, vp) {
    const m = r.sceneMeshes.get(p.meshId);
    if (!m || !m.indexCount) return new Float64Array(0);
    const pos = m.cpuPositions, idx = m.cpuIndices;
    if (!pos || !idx || p.lift) return null;
    const c = mulMat4(vp, r._placementModel(p, m));
    const n = pos.length / 3;
    const at = new Float64Array(n * 3);
    for (let v = 0; v < n; v++) {
      const x = pos[v * 3], y = pos[v * 3 + 1], z = pos[v * 3 + 2];
      at[v * 3] = c[0] * x + c[4] * y + c[8] * z + c[12];
      at[v * 3 + 1] = c[1] * x + c[5] * y + c[9] * z + c[13];
      at[v * 3 + 2] = c[3] * x + c[7] * y + c[11] * z + c[15];
    }
    const out = new Float64Array(idx.length * 3);
    for (let i = 0; i < idx.length; i++) {
      const v = idx[i] * 3;
      out[i * 3] = at[v]; out[i * 3 + 1] = at[v + 1]; out[i * 3 + 2] = at[v + 2];
    }
    return out;
  }

  /* The rectangle on the screen, into `rect` (NDC, a little grown), of the part
   * of the triangle at `o` in front of the eye. False when none of it is on
   * the screen. */
  const EYE_W = 1e-3;
  function triRect(t, o, rect) {
    let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
    const at = (x, y, w) => {
      if (x / w < x0) x0 = x / w;
      if (x / w > x1) x1 = x / w;
      if (y / w < y0) y0 = y / w;
      if (y / w > y1) y1 = y / w;
    };
    for (let c = 0; c < 9; c += 3) {
      const p = o + c, q = o + (c + 3) % 9;
      const pw = t[p + 2], qw = t[q + 2];
      if (pw > EYE_W) at(t[p], t[p + 1], pw);
      /* An edge through the eye plane is cut there. */
      if ((pw > EYE_W) !== (qw > EYE_W)) {
        const k = (EYE_W - pw) / (qw - pw);
        at(t[p] + k * (t[q] - t[p]), t[p + 1] + k * (t[q + 1] - t[p + 1]), EYE_W);
      }
    }
    rect[0] = x0 - 0.01; rect[1] = y0 - 0.01; rect[2] = x1 + 0.01; rect[3] = y1 + 0.01;
    return rect[0] < 1 && rect[2] > -1 && rect[1] < 1 && rect[3] > -1;
  }

  /* The triangle pairs a frame may test before its effects are taken to reach
   * behind the stage. */
  const PAIR_BUDGET = 60000;
  /* How near a stage triangle's plane a corner may come and still be in front
   * of it, as a share of its depth: past the depth varying's rounding. */
  const PLANE_SLACK = 1e-3;

  /* Whether some effect triangle may have a point the stage hides. The keys
   * change nothing else (`stage_fx_w` keeps a fragment no stage surface is
   * nearer than), and most frames' only effects are ground shadows standing
   * clear of the backdrop: they are spared the pass. A point behind a stage
   * triangle is past its plane as the eye sees it, so one of its own
   * triangle's corners is. */
  function reaches(r, stage, fx, vp) {
    if (r.overworldCurve > 0 || r.overworldCurveBias) return true;
    const rf = [0, 0, 0, 0], rs = [0, 0, 0, 0];
    const tris = [];
    for (const p of fx) {
      const t = clipTris(r, p, vp);
      if (!t) return true;
      for (let o = 0; o < t.length; o += 9) if (triRect(t, o, rf)) tris.push(t.subarray(o, o + 9), rf.slice());
    }
    if (!tris.length) return false;
    let tests = 0;
    for (const p of stage) {
      const t = clipTris(r, p, vp);
      if (!t) return true;
      for (let o = 0; o < t.length; o += 9) {
        if (!triRect(t, o, rs)) continue;
        tests += tris.length / 2;
        if (tests > PAIR_BUDGET) return true;
        const ax = t[o + 3] - t[o], ay = t[o + 4] - t[o + 1], aw = t[o + 5] - t[o + 2];
        const bx = t[o + 6] - t[o], by = t[o + 7] - t[o + 1], bw = t[o + 8] - t[o + 2];
        const nx = ay * bw - aw * by, ny = aw * bx - ax * bw, nw = ax * by - ay * bx;
        const d = nx * t[o] + ny * t[o + 1] + nw * t[o + 2];
        /* Edge on to the eye: on no pixel. */
        if (d === 0) continue;
        const past = (1 - PLANE_SLACK) * Math.abs(d), sign = d > 0 ? 1 : -1;
        for (let k = 0; k < tris.length; k += 2) {
          const q = tris[k + 1];
          if (rs[0] > q[2] || q[0] > rs[2] || rs[1] > q[3] || q[1] > rs[3]) continue;
          const f = tris[k];
          if (sign * (nx * f[0] + ny * f[1] + nw * f[2]) > past
            || sign * (nx * f[3] + ny * f[4] + nw * f[5]) > past
            || sign * (nx * f[6] + ny * f[7] + nw * f[8]) > past) return true;
        }
      }
    }
    return false;
  }

  /* Whether a frame's placements hold an effect the stage may hide. */
  function wanted(r, placements, vp) {
    if (r.psxMode || !r.lastLogDepth || !r.locStageLink || r._stageKeysBroken) return false;
    const stage = [], fx = [];
    for (const p of placements) {
      if (p.stageKey) stage.push(p);
      else if (p.stageFx) fx.push(p);
    }
    return stage.length > 0 && fx.length > 0 && reaches(r, stage, fx, vp);
  }

  function target(r, w, h) {
    const gl = r.gl;
    let t = r._stageKeyTarget;
    if (t && t.w === w && t.h === h) return t;
    if (!gl.getExtension('EXT_color_buffer_float')) throw new Error('float render targets unsupported');
    if (t) { gl.deleteFramebuffer(t.fbo); gl.deleteRenderbuffer(t.depth); }
    /* The texture lives on its unit for the program's life
     * (TmdRenderer's constructor); only its size changes. */
    gl.activeTexture(gl.TEXTURE0 + STAGE_KEY_TEX_UNIT);
    gl.bindTexture(gl.TEXTURE_2D, r.stageKeyTex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, w, h, 0, gl.RGBA, gl.FLOAT, null);
    gl.activeTexture(gl.TEXTURE0);
    const depth = gl.createRenderbuffer();
    gl.bindRenderbuffer(gl.RENDERBUFFER, depth);
    gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT24, w, h);
    gl.bindRenderbuffer(gl.RENDERBUFFER, null);
    const fbo = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, r.stageKeyTex, 0);
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, depth);
    t = r._stageKeyTarget = { w, h, fbo, depth };
    if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
      throw new Error('incomplete framebuffer');
    }
    return t;
  }

  /* Draw the stage's keys for this frame (`drawStage` issues the stage's
   * opaque draws under the scene program). Returns whether the frame's effects
   * take them: false leaves every draw at its per-pixel depth. A WebXR eye
   * draws into a viewport of its own, which the keys do not follow. */
  window.stageKeyPass = function (r, placements, vp, w, h, drawStage) {
    const gl = r.gl;
    const want = wanted(r, placements, vp);
    if (!want || gl.getParameter(gl.FRAMEBUFFER_BINDING) !== null) return false;
    let ok = false;
    try {
      const t = target(r, w, h);
      /* A texture may not be sampled while it is drawn into: the program's
       * sampler reads a 1x1 stand-in meanwhile. */
      gl.activeTexture(gl.TEXTURE0 + STAGE_KEY_TEX_UNIT);
      gl.bindTexture(gl.TEXTURE_2D, r.gteInstTex);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindFramebuffer(gl.FRAMEBUFFER, t.fbo);
      gl.viewport(0, 0, w, h);
      gl.clearColor(0, 0, 0, 0);
      gl.depthMask(true);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      gl.uniform1i(r.locGbuf, 2);
      gl.uniform1i(r.locStageLink, 1);
      gl.uniform4f(r.locGbufView, 0, 0, w, h);
      /* World down (this page's world is Y-up) as a clip-space direction. */
      gl.uniform3f(r.locStageDown, -vp[4], -vp[5], -vp[7]);
      drawStage();
      ok = true;
    } catch (e) {
      r._stageKeysBroken = true;
      try { console.warn('stage keys disabled:', e); } catch (_) { /* no console */ }
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.activeTexture(gl.TEXTURE0 + STAGE_KEY_TEX_UNIT);
    gl.bindTexture(gl.TEXTURE_2D, r.stageKeyTex);
    gl.activeTexture(gl.TEXTURE0);
    gl.viewport(0, 0, w, h);
    gl.clearColor(r.clearColor[0], r.clearColor[1], r.clearColor[2], r.clearColor[3]);
    gl.uniform1i(r.locGbuf, 0);
    gl.uniform1i(r.locStageLink, 0);
    gl.bindVertexArray(null);
    return ok;
  };
})();
