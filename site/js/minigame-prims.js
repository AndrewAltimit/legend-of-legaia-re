/* The minigames' screen-space layer on the standalone page.
 *
 * The engine builds each game's layer - HUD, banners, wipes, fades - as one
 * list of PlayStation screen primitives (`engine-screens::minigame_hud`, the
 * lists the native window and the play page draw) and stages it as a vertex
 * stream (crates/web-minigames/src/screen_prims.rs). This file uploads that
 * stream and draws it over the game's 3D view with the play page's own pass,
 * which samples the view's VRAM and blends each run by its PSX mode.
 *
 * Requires webgl-tmd.js and play-app.js (`LegaiaScreenPrimPass`) first. */
(function () {
  'use strict';

  class MinigamePrims {
    /* `renderer` is the view's TmdRenderer; its VRAM holds the layer's art. */
    constructor(renderer) {
      this.pass = new window.LegaiaScreenPrimPass(renderer);
    }

    /* Draw the layer a `*_prims_stage` call just staged `count` primitives of. */
    draw(api, count) {
      if (!count) return;
      const runs = api.prims_runs();
      this.pass.upload(api.prims_vertex_bytes(), api.prims_indices(), runs, null);
      this.pass.drawRuns(0, (runs.length / 3) | 0);
    }
  }

  window.MinigamePrims = MinigamePrims;
})();
