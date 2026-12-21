/* play-loading.js - the play page's loading window.
 *
 * The window is the engine's (`play_load_*`, crates/web-play/src/
 * play_loading.rs), the one the native window draws: when it is up, how long
 * it stays, what it says and the music under it. This file runs a load as a
 * list of steps with a painted frame between them, because the engine, its
 * audio mix and the picture share the page's main thread: a load made in one
 * call froze the page and ran the sound dry.
 *
 *   LegaiaPlayLoading.allowed(rt)   -> may this session show the window?
 *   LegaiaPlayLoading.run(rt, o)    -> Promise<'done' | 'failed' | 'replaced'>
 *     o.over      the overlay canvas the window covers
 *     o.steps     [() => value | Promise], run in order
 *     o.reason    what the window says when a step throws
 *     o.alive     () => false once another start replaced this load
 *     o.onLeave   the steps are done and the window starts to fade: start
 *                 the game's frames (their first ones are black)
 *     o.onError   (err) a step threw, before the window says so
 *   The caller has called `rt.play_load_begin` and got `true`.
 *
 * Classic script. */
(function () {
  'use strict';

  /* Sound kept queued ahead of a step, in milliseconds: enough for a slow
   * machine ahead of the first, then twice the longest step so far. */
  const HOLD_MS = 500;
  const HOLD_MIN_MS = 150;
  const HOLD_MAX_MS = 1500;
  /* How far the queue may still be ahead when the music starts to fade, and
   * the longest the page waits for it to get there. */
  const LAG_MS = 40;
  const LAG_WAIT_MS = 1200;

  /* A frame has been drawn and handed to the browser. A hidden tab gets no
   * animation frame, so a timer stands in for one there. */
  function painted() {
    return new Promise((resolve) => {
      let done = false;
      const go = () => { if (!done) { done = true; resolve(); } };
      requestAnimationFrame(() => setTimeout(go, 0));
      setTimeout(go, 150);
    });
  }

  function allowed(rt) {
    /* The workbench's 3D preview reads the map back as soon as it has entered
     * it (js/play-expansion-live.js) and words the wait itself. */
    if (/[?&]xwpreview=1\b/.test(location.search)) return false;
    /* An automated browser is a parity child or a page gate, whose frames and
     * timing are the test: it loads in one call, as it always did
     * (`?load-window=1` opens the window for a check of it). */
    if (navigator.webdriver && !new URLSearchParams(location.search).has('load-window')) return false;
    try { return typeof rt.play_load_window_allowed === 'function' && rt.play_load_window_allowed(); }
    catch (e) { return false; }
  }

  async function run(rt, o) {
    /* First of all: what follows builds a canvas and two atlases. */
    rt.play_load_hold_audio(HOLD_MS);
    const canvas = document.createElement('canvas');
    canvas.className = o.over.className;
    canvas.style.cssText = o.over.style.cssText;
    canvas.style.visibility = '';
    canvas.setAttribute('aria-hidden', 'true');
    o.over.after(canvas);
    const ctx = canvas.getContext('2d');
    const dims = rt.play_menu_font_dims();
    const font = new window.LegaiaAtlasBlitter(rt.play_menu_font_rgba(), dims[0], dims[1]);
    let chrome = null;
    if (rt.play_menu_has_chrome()) {
      const cd = rt.play_menu_chrome_dims();
      chrome = new window.LegaiaAtlasBlitter(rt.play_menu_chrome_rgba(), cd[0], cd[1],
        window.LegaiaAtlasBlitter.tinterFor(rt));
    }

    /* Keys that go down while the window is up belong to it. The ones still
     * down when it goes are the view's to ignore until they are let go. */
    const down = new Set();
    let pressed = false;
    const onDown = (e) => {
      down.add(e.code);
      if (!e.repeat) pressed = true;
      if (window.legaiaPadSwallows && window.legaiaPadSwallows(e.code)) e.preventDefault();
    };
    const onUp = (e) => { down.delete(e.code); };
    const onPointer = () => { pressed = true; };
    window.addEventListener('keydown', onDown, true);
    window.addEventListener('keyup', onUp, true);
    canvas.addEventListener('pointerdown', onPointer);
    const padHeld = new Set(), padPulse = new Set();

    /* Another start has the engine's window: only that one may move it on. */
    const replaced = () => !!o.alive && !o.alive();
    let state = 'hold';
    let raf = 0;
    let settle = null;
    const finished = new Promise((resolve) => { settle = resolve; });
    let failedAt = 0;
    const draw = (now) => {
      if (canvas.width !== o.over.width || canvas.height !== o.over.height) {
        canvas.width = o.over.width;
        canvas.height = o.over.height;
      }
      canvas.style.imageRendering = o.over.style.imageRendering;
      ctx.imageSmoothingEnabled = false;
      const d = JSON.parse(rt.play_load_draws_json(now, canvas.width, canvas.height));
      ctx.fillStyle = '#000';
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      if (!d.open) return;
      if (chrome) chrome.blit(ctx, d.sprites);
      font.blit(ctx, d.texts);
    };
    const frame = () => {
      if (replaced()) { settle('replaced'); return; }
      const now = performance.now();
      const was = state;
      state = rt.play_load_frame(now);
      if (state === 'idle') { settle('done'); return; }
      raf = requestAnimationFrame(frame);
      if (state === 'leave' && was !== 'leave' && o.onLeave) o.onLeave();
      if (state === 'failed') {
        if (!failedAt) { failedAt = now; canvas.style.pointerEvents = 'auto'; }
        if (window.legaiaPollGamepad) window.legaiaPollGamepad(padHeld, padPulse);
        /* Long enough up to be read, not pressed away by the confirm. */
        if ((pressed || padPulse.size) && now - failedAt > 500) { settle('failed'); return; }
        if (now - failedAt <= 500) { pressed = false; padPulse.clear(); }
      }
      draw(now);
    };

    let result;
    try {
      frame();
      await painted();
      let hold = HOLD_MS, longest = 0;
      for (const step of o.steps) {
        if (replaced()) break;
        rt.play_load_hold_audio(hold);
        const t0 = performance.now();
        const wait = step();
        const ran = performance.now() - t0;
        if (wait && typeof wait.then === 'function') await wait;
        if (o.onStep) o.onStep(ran);
        longest = Math.max(longest, ran);
        hold = Math.max(HOLD_MIN_MS, Math.min(HOLD_MAX_MS, longest * 2));
        await painted();
      }
      /* The queue plays back down before the fade: a fade mixed behind half
       * a second of sound would be heard after the picture has gone. */
      if (!replaced()) rt.play_load_hold_audio(0);
      const t0 = performance.now();
      while (!replaced() && rt.play_load_audio_lag_ms() > LAG_MS
        && performance.now() - t0 < LAG_WAIT_MS) await painted();
      if (replaced()) settle('replaced');
      else rt.play_load_done();
    } catch (err) {
      console.warn('load', err);
      if (replaced()) settle('replaced');
      else {
        if (o.onError) o.onError(err);
        try { rt.play_load_hold_audio(0); rt.play_load_fail(o.reason || 'The scene did not load.'); }
        catch (e) { settle('failed'); /* a trapped engine draws nothing more */ }
      }
    }
    try {
      result = await finished;
    } finally {
      cancelAnimationFrame(raf);
      window.removeEventListener('keydown', onDown, true);
      window.removeEventListener('keyup', onUp, true);
      canvas.remove();
      /* A load that gave way to another left the window to it. */
      if (result === 'failed') { try { rt.play_load_dismiss(); } catch (e) { /* trapped */ } }
    }
    if (result === 'done' && o.onGone) o.onGone(down);
    return result;
  }

  window.LegaiaPlayLoading = { allowed, run };
})();
