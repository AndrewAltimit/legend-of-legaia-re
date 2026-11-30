/* wipe-compare.js - the before / after wipe slider (`figure.wipe-compare`).
 *
 * One video (or still) behind a draggable vertical divider. Left of the
 * divider a mask shows the "before" view, right of it the picture is shown
 * as it is. The widescreen comparison uses it with one 16:9 video: the mask
 * blacks out the sides down to the centre 4:3 column, which is exactly the
 * original picture (the port's widescreen is horizontal-plus, so the 4:3
 * view is the centre of the 16:9 frame), and the dashed guides on the right
 * mark the old edges. Both views are the same frames, so they cannot drift.
 *
 *   <figure class="wipe-compare">
 *     <div class="wipe-stage">
 *       <video class="wipe-video" loop muted playsinline preload="none" poster="...">...</video>
 *       <img class="wipe-poster" src="..." alt="...">
 *       <div class="wipe-before" aria-hidden="true"></div>
 *       <div class="wipe-guides" aria-hidden="true"></div>
 *       <span class="wipe-label wipe-label-before">4:3 original</span>
 *       <span class="wipe-label wipe-label-after">16:9 widescreen</span>
 *       <div class="wipe-handle" role="slider" tabindex="0" aria-label="..."></div>
 *       <button class="wipe-toggle" type="button">...</button>
 *     </div>
 *     <figcaption>...</figcaption>
 *   </figure>
 *
 * The divider is `--wipe-pos` (0..100) on the stage. Pointer drag anywhere
 * on the stage moves it (touch keeps vertical page scroll: `touch-action:
 * pan-y`); the handle is a keyboard slider (arrows, Page Up / Down, Home,
 * End). The video plays only while the figure is on screen, never under
 * prefers-reduced-motion (the CSS shows the still poster there, and the
 * wipe still works over it), and the pause button holds it still.
 */
(function () {
  'use strict';

  const STEP = 2;
  const PAGE_STEP = 10;

  function clamp(v) { return Math.max(0, Math.min(100, v)); }

  function setup(fig) {
    if (fig.dataset.wipeReady) return;
    fig.dataset.wipeReady = '1';
    const stage = fig.querySelector('.wipe-stage');
    const handle = fig.querySelector('.wipe-handle');
    const video = fig.querySelector('video.wipe-video');
    const toggle = fig.querySelector('.wipe-toggle');
    if (!stage || !handle) return;
    const before = (fig.querySelector('.wipe-label-before') || {}).textContent || 'before';
    const after = (fig.querySelector('.wipe-label-after') || {}).textContent || 'after';

    let pos = clamp(parseFloat(fig.dataset.start || '50'));
    function render() {
      stage.style.setProperty('--wipe-pos', pos + '%');
      /* A label the divider has pushed off the picture fades out. */
      stage.classList.toggle('wipe-at-start', pos < 14);
      stage.classList.toggle('wipe-at-end', pos > 86);
      const p = Math.round(pos);
      handle.setAttribute('aria-valuenow', String(p));
      handle.setAttribute('aria-valuetext',
        p >= 100 ? before + ' across the whole picture'
          : p <= 0 ? after + ' across the whole picture'
            : before + ' on the left ' + p + '%, ' + after + ' on the right');
    }
    handle.setAttribute('aria-valuemin', '0');
    handle.setAttribute('aria-valuemax', '100');
    render();

    /* Pointer: press anywhere on the picture, then drag. */
    let dragging = null;
    function fromEvent(e) {
      const r = stage.getBoundingClientRect();
      if (r.width > 0) pos = clamp(Math.round((e.clientX - r.left) / r.width * 1000) / 10);
      render();
    }
    stage.addEventListener('pointerdown', (e) => {
      if (e.button !== 0 || (toggle && toggle.contains(e.target))) return;
      dragging = e.pointerId;
      try { stage.setPointerCapture(e.pointerId); } catch (err) { /* old engines */ }
      stage.classList.add('dragging');
      fromEvent(e);
      /* Keyboard focus follows the drag, without the focus ring a key press shows. */
      handle.focus({ preventScroll: true, focusVisible: false });
      e.preventDefault();
    });
    stage.addEventListener('pointermove', (e) => {
      if (dragging === e.pointerId) fromEvent(e);
    });
    const end = (e) => {
      if (dragging !== e.pointerId) return;
      dragging = null;
      stage.classList.remove('dragging');
    };
    stage.addEventListener('pointerup', end);
    stage.addEventListener('pointercancel', end);
    stage.addEventListener('lostpointercapture', end);

    handle.addEventListener('keydown', (e) => {
      let next = null;
      switch (e.key) {
        case 'ArrowLeft': case 'ArrowDown': next = pos - (e.shiftKey ? PAGE_STEP : STEP); break;
        case 'ArrowRight': case 'ArrowUp': next = pos + (e.shiftKey ? PAGE_STEP : STEP); break;
        case 'PageDown': next = pos - PAGE_STEP; break;
        case 'PageUp': next = pos + PAGE_STEP; break;
        case 'Home': next = 0; break;
        case 'End': next = 100; break;
        default: return;
      }
      e.preventDefault();
      pos = clamp(next);
      render();
    });

    if (!video) return;
    const mq = window.matchMedia ? window.matchMedia('(prefers-reduced-motion: reduce)') : null;
    let visible = false;
    let held = false;
    function sync() {
      const still = (mq && mq.matches) || held || !visible;
      if (still) {
        if (!video.paused) video.pause();
      } else if (video.paused) {
        video.play().catch(() => { /* playback refused: the poster stays */ });
      }
      if (toggle) {
        toggle.setAttribute('aria-pressed', held ? 'true' : 'false');
        toggle.setAttribute('aria-label', held ? 'Play the video' : 'Pause the video');
        toggle.classList.toggle('is-held', held);
      }
    }
    if (toggle) {
      toggle.addEventListener('click', () => { held = !held; sync(); });
    }
    if ('IntersectionObserver' in window) {
      new IntersectionObserver((entries) => {
        entries.forEach((en) => { visible = en.isIntersecting; });
        sync();
      }, { threshold: 0.2 }).observe(fig);
    } else {
      visible = true;
    }
    if (mq && mq.addEventListener) mq.addEventListener('change', sync);
    sync();
  }

  function init() {
    document.querySelectorAll('figure.wipe-compare').forEach(setup);
  }
  window.legaiaWipeCompare = { init };
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }
})();
