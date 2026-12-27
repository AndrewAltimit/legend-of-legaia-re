/* play-atlas-blitter.js - tinted atlas blits onto a 2D canvas.
 *
 * AtlasBlitter draws sub-rects of a font or chrome atlas with a per-quad
 * colour multiply. The play page's overlay (play-view-overlay.js) and the
 * boot-title controller in play.html both draw through it
 * (window.LegaiaAtlasBlitter).
 *
 * Classic script; loads before play-app.js. */
(function () {
  'use strict';

  /* Blits sub-rects of a source atlas (font glyphs or the menu-chrome sheet)
   * with a per-quad RGBA multiply tint, over a 2D canvas. The retail pause menu
   * emits its geometry as `{ dst, src, color }` quads (the shipped
   * `legaia-engine-ui` draw builders); this is the browser twin of the native
   * window's textured-quad overlay pass.
   *
   * The tint is a colour MULTIPLY that preserves the source alpha - identity for
   * white (`(1,1,1)`), so plain chrome blits straight through, while the
   * whitewashed font atlas takes the ink colour and the navy filigree takes its
   * darkening tint. Multiplied full-atlas copies are cached per colour, so the
   * per-quad cost is a single `drawImage`.
   *
   * `tinter` (optional, `AtlasBlitter.tinterFor(runtime)`) builds each tinted
   * copy through the engine's shared overlay kernel instead of a canvas
   * multiply: retail's 5-bit modulation and the font CLUTs' own shadow under
   * each ink (`legaia_render_kernels::ui_tint`, the same law the native text
   * shader runs). Without it - an older wasm bundle - the canvas multiply
   * stands in. */
  class AtlasBlitter {
    /* `lazyRects`: this sheet takes many tints over a few of its rects (the window
     * bands of the menu chrome), so a tinted copy fills only the rects it is asked
     * for. Same canvas, same coordinates, same pixels where any draw reads them. */
    constructor(rgba, w, h, tinter, lazyRects) {
      this.lazyRects = !!lazyRects;
      this.w = w; this.h = h;
      this.rgba = new Uint8Array(rgba);
      this.tinter = typeof tinter === 'function' ? tinter : null;
      this.base = document.createElement('canvas');
      this.base.width = w; this.base.height = h;
      const bctx = this.base.getContext('2d');
      bctx.putImageData(new ImageData(new Uint8ClampedArray(rgba), w, h), 0, 0);
      this.cache = new Map();
      /* The draw lists blitted so far, and the list each tint last drew in
       * (`_trim`). */
      this.lists = 0;
      this.usedAt = new Map();
      /* The tinted copies with pixels their canvas does not hold yet. */
      this.unput = [];
      /* While the page is entering a scene, not on the first menu's frame. */
      if (this.tinter) this._indexTexels();
    }
    /* A tinter over the runtime's `psx_tint_atlas`, or null when the loaded
     * bundle predates it. */
    static tinterFor(rt) {
      if (!rt || typeof rt.psx_tint_atlas !== 'function') return null;
      return (rgba, r, g, b) => rt.psx_tint_atlas(rgba, r, g, b);
    }
    /* Forget the tinted copies (after the runtime's tint mode changed). */
    invalidate() { this.cache.clear(); this.usedAt.clear(); this.unput.length = 0; }
    /* After a list: past `TINTS_KEPT` copies, the ones longest unused go. A
     * fade or a pulse asks for a new colour every few frames, and each copy is
     * the whole sheet. The colours of the list just drawn always stay. */
    _trim() {
      const list = this.lists++;
      if (this.cache.size <= TINTS_KEPT) return;
      const old = [...this.cache.keys()].filter((k) => this.usedAt.get(k) !== list)
        .sort((a, b) => (this.usedAt.get(a) || 0) - (this.usedAt.get(b) || 0));
      for (const k of old.slice(0, this.cache.size - (TINTS_KEPT >> 1))) {
        this.cache.delete(k);
        this.usedAt.delete(k);
      }
    }
    /* The tint kernel reads one texel and the colour, and an atlas holds few
     * distinct texels, most of them nothing: the kernel sees the palette, not the
     * sheet, and the answer goes only to the texels with any coverage. A transparent
     * texel stays transparent under every tint, and a canvas holds no colour under
     * alpha 0. Tinting a new colour is what a first menu, dialog or results screen
     * stalls on. */
    _indexTexels() {
      const px = new Uint32Array(this.rgba.buffer, this.rgba.byteOffset, this.rgba.byteLength >> 2);
      let solid = 0;
      for (let i = 0; i < px.length; i++) if (px[i] >>> 24) solid++;
      const at = new Uint32Array(solid);
      const index = new Uint16Array(solid);
      const seen = new Map();
      const palette = [];
      let last = 0, lastAt = -1, n = 0;
      for (let i = 0; i < px.length; i++) {
        const v = px[i];
        if (!(v >>> 24)) continue;
        if (v !== last || lastAt < 0) {
          let k = seen.get(v);
          if (k === undefined) {
            k = palette.length;
            seen.set(v, k);
            palette.push(v);
          }
          last = v;
          lastAt = k;
        }
        at[n] = i;
        index[n++] = lastAt;
      }
      /* A true-colour sheet past the index's reach goes through whole. */
      this.texelIndex = palette.length < 0xFFFF ? index : null;
      this.texelAt = at;
      this.texelPalette = new Uint8Array(new Uint32Array(palette).buffer);
      if (this.lazyRects && this.texelIndex) {
        const dense = new Uint16Array(this.w * this.h).fill(0xFFFF);
        for (let i = 0; i < n; i++) dense[at[i]] = index[i];
        this.texelDense = dense;
      }
    }
    /* The copy for tint `col`; `s` joins its pixels, which `_flushTints` puts on the canvas. */
    _tintedRect(col, s) {
      const key = col[0] + ',' + col[1] + ',' + col[2];
      this.usedAt.set(key, this.lists);
      let e = this.cache.get(key);
      if (!e) {
        const tinted = this.tinter(this.texelPalette, col[0], col[1], col[2]);
        const canvas = document.createElement('canvas');
        canvas.width = this.w; canvas.height = this.h;
        const image = new ImageData(this.w, this.h);
        e = { canvas, ctx: canvas.getContext('2d'), filled: new Set(), image, out: new Uint32Array(image.data.buffer), dirty: null,
          lut: new Uint32Array(tinted.buffer, tinted.byteOffset, tinted.byteLength >> 2) };
        this.cache.set(key, e);
      }
      const rect = s[0] + ',' + s[1] + ',' + s[2] + ',' + s[3];
      if (!e.filled.has(rect)) {
        e.filled.add(rect);
        const x0 = Math.max(0, Math.floor(s[0])), y0 = Math.max(0, Math.floor(s[1]));
        const x1 = Math.min(this.w, Math.ceil(s[0] + s[2])), y1 = Math.min(this.h, Math.ceil(s[1] + s[3]));
        if (x1 > x0 && y1 > y0) {
          const dense = this.texelDense, lut = e.lut, out = e.out;
          for (let y = y0; y < y1; y++) {
            for (let o = y * this.w + x0, end = o + x1 - x0; o < end; o++) {
              const k = dense[o];
              if (k !== 0xFFFF) out[o] = lut[k];
            }
          }
          const d = e.dirty;
          if (!d) { e.dirty = [x0, y0, x1, y1]; this.unput.push(e); }
          else { d[0] = Math.min(d[0], x0); d[1] = Math.min(d[1], y0); d[2] = Math.max(d[2], x1); d[3] = Math.max(d[3], y1); }
        }
      }
      return e.canvas;
    }
    /* Once a tint and draw list, ahead of its first draw: a write between two draws
     * off one canvas makes the browser copy the whole of it. */
    _flushTints() {
      for (const e of this.unput) {
        const [x0, y0, x1, y1] = e.dirty;
        e.dirty = null;
        e.ctx.putImageData(e.image, 0, 0, x0, y0, x1 - x0, y1 - y0);
      }
      this.unput.length = 0;
    }
    _tintThroughPalette(col) {
      if (this.texelIndex === null) {
        const whole = this.tinter(this.rgba, col[0], col[1], col[2]);
        return new Uint32Array(whole.buffer, whole.byteOffset, whole.byteLength >> 2);
      }
      const tinted = this.tinter(this.texelPalette, col[0], col[1], col[2]);
      const lut = new Uint32Array(tinted.buffer, tinted.byteOffset, tinted.byteLength >> 2);
      const index = this.texelIndex, at = this.texelAt;
      const out = new Uint32Array(this.w * this.h);
      for (let i = 0; i < index.length; i++) out[at[i]] = lut[index[i]];
      return out;
    }
    _tinted(col) {
      const r = Math.round(col[0] * 255), g = Math.round(col[1] * 255), b = Math.round(col[2] * 255);
      if (this.tinter) {
        /* Keyed on the tint as given: an ink is stored on the 5-bit grid, and
         * rounding it to 8 bits first would lose what the kernel reads. */
        const key = col[0] + ',' + col[1] + ',' + col[2];
        this.usedAt.set(key, this.lists);
        let cv = this.cache.get(key);
        if (cv) return cv;
        const out = this._tintThroughPalette(col);
        cv = document.createElement('canvas');
        cv.width = this.w; cv.height = this.h;
        cv.getContext('2d').putImageData(
          new ImageData(new Uint8ClampedArray(out.buffer, out.byteOffset, out.byteLength), this.w, this.h), 0, 0);
        this.cache.set(key, cv);
        return cv;
      }
      if (r === 255 && g === 255 && b === 255) return this.base;   /* identity multiply */
      const key = (r << 16) | (g << 8) | b;
      this.usedAt.set(key, this.lists);
      let cv = this.cache.get(key);
      if (cv) return cv;
      cv = document.createElement('canvas');
      cv.width = this.w; cv.height = this.h;
      const cx = cv.getContext('2d');
      cx.drawImage(this.base, 0, 0);
      cx.globalCompositeOperation = 'multiply';
      cx.fillStyle = 'rgb(' + r + ',' + g + ',' + b + ')';
      cx.fillRect(0, 0, this.w, this.h);
      /* Restore the source alpha the flat fill just clobbered on the transparent
       * texels, so only the glyph / sprite footprint remains. */
      cx.globalCompositeOperation = 'destination-in';
      cx.drawImage(this.base, 0, 0);
      cx.globalCompositeOperation = 'source-over';
      this.cache.set(key, cv);
      return cv;
    }
    blit(ctx, draws) {
      if (!draws) return;
      const perRect = this.tinter && this.texelDense;
      const copies = [];
      if (perRect) {
        for (const d of draws) copies.push(d.src && d.src[2] > 0 && d.src[3] > 0 ? this._tintedRect(d.color || [1, 1, 1, 1], d.src) : null);
        this._flushTints();
      }
      let n = 0;
      for (const d of draws) {
        const s = d.src, dst = d.dst, col = d.color, copy = copies[n++];
        if (!s || !dst || s[2] <= 0 || s[3] <= 0 || dst[2] <= 0 || dst[3] <= 0) continue;
        /* An alpha past 1 is a draw marker the native shader reads
         * (`ui_tint::ALPHA_WALKED_QUAD` on the D-pad glyph), an opaque tint
         * to this page. The canvas ignores a globalAlpha outside 0..1 and
         * keeps the last draw's, so it is clamped here. */
        ctx.globalAlpha = col ? Math.min(1, Math.max(0, col[3])) : 1;
        const c = col || [1, 1, 1, 1];
        ctx.drawImage(copy || this._tinted(c),
          s[0], s[1], s[2], s[3], dst[0], dst[1], dst[2], dst[3]);
      }
      ctx.globalAlpha = 1;
      this._trim();
    }
    /* A draw list carrying the save screen's subtractive darkening
     * (`darken: {at, level}`, the engine's `SaveScreenDarken`): retail pushes
     * one `B - F` quad under its active panel. Blit the sprites under the
     * quad, subtract `level` from every channel of what the canvas holds
     * (`subtractFlat`, on the GPU), then blit the rest past the quad itself.
     * The native window draws the same quad through its ABR-2 pipeline.
     * `font` / `texts` are the list's texts, drawn here too: a text whose
     * tint alpha is the subtract marker (`ui_tint::ALPHA_SUBTRACT_BASE`, a
     * text under the quad) is blitted opaque before the subtraction, as
     * retail draws it under the quad, and the rest after the sprites. */
    blitDarkened(ctx, draws, darken, font, texts) {
      const under = [], over = [];
      for (const t of texts || []) {
        const a = t.color ? t.color[3] : 1;
        if (a >= SUBTRACT_ALPHA_BASE && a < SUBTRACT_ALPHA_BASE + 1) {
          under.push({ dst: t.dst, src: t.src, color: [t.color[0], t.color[1], t.color[2], 1] });
        } else {
          over.push(t);
        }
      }
      const list = draws || [];
      if (!darken || !(darken.level > 0)) {
        this.blit(ctx, list);
        if (font) { font.blit(ctx, under); font.blit(ctx, over); }
        return;
      }
      const at = Math.max(0, Math.min(list.length, darken.at | 0));
      this.blit(ctx, list.slice(0, at));
      if (font) font.blit(ctx, under);
      subtractFlat(ctx, Math.min(255, darken.level | 0));
      this.blit(ctx, list.slice(at + 1));
      if (font) font.blit(ctx, over);
    }
  }

  /* The tinted copies a sheet keeps: twice what the busiest screen draws. */
  const TINTS_KEPT = 160;

  /* `ui_tint::ALPHA_SUBTRACT_BASE`: a text tint alpha from here to one past
   * it marks a text drawn under the save screen's darkening quad. */
  const SUBTRACT_ALPHA_BASE = 8;

  /* `max(0, B - g)` on every channel of `ctx`'s whole canvas, without reading
   * a pixel back: `max(0, B - g)` is `1 - min(1, (1 - B) + g)`, so invert
   * ('difference' with white), add g ('lighter'), invert back, all on the
   * GPU and exact in 8-bit on opaque pixels (`LegaiaUtil.subtractShade` is
   * the same law over a banded ramp). It runs on a scratch canvas so the
   * canvas's own alpha can be put back ('destination-in' with the original):
   * the inverts make every pixel opaque. The save screen draws it every frame
   * its panel is up; reading the canvas back instead (getImageData /
   * putImageData) stalled each of those frames for hundreds of milliseconds
   * on a GPU-backed canvas, the Load screen running at a few frames a
   * second. */
  let darkScratch = null;
  function subtractFlat(ctx, g) {
    const w = ctx.canvas.width, h = ctx.canvas.height;
    if (!(g > 0) || w <= 0 || h <= 0) return;
    if (!darkScratch) darkScratch = document.createElement('canvas');
    const o = darkScratch;
    if (o.width !== w || o.height !== h) { o.width = w; o.height = h; }
    const og = o.getContext('2d');
    if (!og) return;
    og.save();
    og.globalAlpha = 1;
    og.globalCompositeOperation = 'copy';
    og.drawImage(ctx.canvas, 0, 0);
    og.globalCompositeOperation = 'difference';
    og.fillStyle = '#fff';
    og.fillRect(0, 0, w, h);
    og.globalCompositeOperation = 'lighter';
    og.fillStyle = 'rgb(' + g + ',' + g + ',' + g + ')';
    og.fillRect(0, 0, w, h);
    og.globalCompositeOperation = 'difference';
    og.fillStyle = '#fff';
    og.fillRect(0, 0, w, h);
    og.globalCompositeOperation = 'destination-in';
    og.drawImage(ctx.canvas, 0, 0);
    og.restore();
    ctx.save();
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.globalAlpha = 1;
    ctx.globalCompositeOperation = 'copy';
    ctx.drawImage(o, 0, 0);
    ctx.restore();
  }
  AtlasBlitter.subtractFlat = subtractFlat;

  /* Shared by the boot-title controller in play.html, which renders the retail
   * title card onto the same overlay canvas before a scene exists. */
  window.LegaiaAtlasBlitter = AtlasBlitter;
})();
