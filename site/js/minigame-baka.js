/* Baka Fighter view - the cabinet as the engine draws it, off the visitor's
 * disc.
 *
 * One WebGL canvas carries the whole picture:
 *   - the 3D scene is the engine's duel surface
 *     (`engine-minigame-scenes::baka_duel_scene`): the two fighters at the
 *     round setup's stand-offs, posed by the duel's own display clips, the
 *     special's ghosts, the arena walls and floor, the PLAYER SELECT lineup,
 *     all under the arena camera's matrix (`DuelCamera::vp_raw`);
 *   - over it, the cabinet's screen layer (`baka_prims_stage`, drawn by
 *     js/minigame-prims.js): the title card, the life bars and counters, the
 *     round banners, the wipes and fades, the tally sheet, the NEXT GAME /
 *     PAY OUT sheet and the all-clear.
 * The native window and the play page draw the same two lists. A 2D canvas on
 * top carries the pause menu's text, which is the browser's own font.
 *
 * Requires webgl-math.js + webgl-shaders.js + webgl-tmd.js and
 * minigame-prims.js first.
 */
(function () {
  'use strict';

  /* Retail's 320x240 screen. */
  const HUD_W = 320, HUD_H = 240;

  class MinigameBakaView {
    constructor(glCanvas, hudCanvas) {
      this.glCanvas = glCanvas;
      this.hudCanvas = hudCanvas;
      this.renderer = null;
      this.prims = null;
      this.ok = false;
      this.api = null;
    }

    /* Stand the view up for the live cabinet run. False when the duel's art
     * did not decode: the page keeps its text readout and says why. */
    load(api) {
      this.api = api;
      this.ok = false;
      if (!api.baka_presentation_ready()) return false;
      if (!this.renderer) {
        this.renderer = new window.TmdRenderer(this.glCanvas);
        this.renderer.clearColor = [0, 0, 0, 1];
        this.prims = new window.MinigamePrims(this.renderer);
      }
      const gen = api.baka_scene_frame();
      if (gen < 0 || !this._upload(gen)) return false;
      this.ok = true;
      return true;
    }

    /* Upload the surface's static buffers and VRAM for generation `gen` (a
     * new pairing or a cameo wink). The arena's lamp glow is semi-transparent
     * (ABE) prims, so the two-pass draw keeps them from painting opaque. */
    _upload(gen) {
      const r = this.renderer;
      r.semiTwoPass = true;
      r.cullBackfaces = false;
      r.uploadVram(this.api.baka_scene_vram());
      if (!this._uploadMesh()) return false;
      this.gen = gen;
      return true;
    }

    _uploadMesh() {
      const api = this.api;
      const pos = api.baka_scene_positions();
      if (!pos.length) return false;
      this.renderer.uploadMesh(pos, api.baka_scene_uvs(), api.baka_scene_cba_tsb(),
        api.baka_scene_indices(), api.baka_scene_flat_rgba());
      this.attrGen = api.baka_scene_attr_generation();
      return true;
    }

    /* One frame. `pause` is baka_cabinet_json's pause panel, or null. */
    frame(pause) {
      if (!this.ok) return;
      const api = this.api, r = this.renderer;
      const gen = api.baka_scene_frame();
      if (gen < 0) return;
      if (gen !== this.gen && !this._upload(gen)) return;
      /* Same buffers, new attributes (the impact flip-book's cells and fades). */
      if (api.baka_scene_attr_generation() !== this.attrGen) this._uploadMesh();
      r.updatePositions(api.baka_scene_positions());
      const c = r.canvas;
      const vp = api.baka_scene_vp(c.width / Math.max(c.height, 1));
      r.mvpOverride = vp.length === 16 ? Float32Array.from(vp) : null;
      r.render(0, 0, 1, 0, 0, [0, 0, 0], 1);
      r.mvpOverride = null;
      this.prims.draw(api, api.baka_prims_stage());
      this._drawPause(pause);
    }

    /* The pause menu's lines at retail's pens; the layer draws its shade. */
    _drawPause(pause) {
      const cv = this.hudCanvas, g = cv.getContext('2d');
      g.setTransform(cv.width / HUD_W, 0, 0, cv.height / HUD_H, 0, 0);
      g.clearRect(0, 0, HUD_W, HUD_H);
      if (!pause) return;
      g.fillStyle = '#fff';
      g.font = '11px sans-serif';
      g.textBaseline = 'top';
      for (const l of pause.lines) g.fillText(l.t, l.x, l.y);
    }
  }

  window.MinigameBakaView = MinigameBakaView;
})();
