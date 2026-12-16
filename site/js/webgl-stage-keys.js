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
 * (`stage_fx_w`, webgl-shaders.js). PSX mode draws the order itself and runs none of this. */
(function () {
  'use strict';

  /* Whether a frame's placements hold an effect the stage may hide. */
  function wanted(r, placements) {
    if (r.psxMode || !r.lastLogDepth || !r.locStageLink || r._stageKeysBroken) return false;
    let stage = false, fx = false;
    for (const p of placements) {
      if (p.stageKey) stage = true;
      else if (p.stageFx) fx = true;
    }
    return stage && fx;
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
    const want = wanted(r, placements);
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
