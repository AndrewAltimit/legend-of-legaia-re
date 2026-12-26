/* touch-pad.js - an on-screen PSX pad for touch screens.
 *
 * A phone or tablet has no keyboard and usually no controller, so the play
 * page could show the game but not play it. This draws a D-pad, the four face
 * buttons, the shoulders and Start / Select over the picture, and holds each
 * pressed button through `window.legaiaVirtualPad` (pad-bindings.js). That
 * source joins the controller poll every page already folds into its pad
 * word, so a touch press reaches the field tick, the menus and the title card
 * exactly as a controller button does. No binding table here: the control
 * names pad buttons, and the engine's own button bits answer them.
 *
 * The D-pad is one surface, read by angle from its centre, so a thumb can
 * roll from Up to Up-Right to Right without lifting. Each other button holds
 * while any finger is down on it.
 *
 * Global API (`window.LegaiaTouchPad`):
 *   install(wrap, opts)  build the pad inside `wrap` (positioned); returns
 *                        { setShown(bool), shown(), setCastOffer(text),
 *                          setLook({ opacity, size, vibrate }) }.
 *                        `opts.onPress()` runs
 *                        on every first touch (the page takes focus and
 *                        unlocks audio there, as a canvas click does).
 *   wantedByDefault()    true on a device whose only pointer is coarse.
 *   Visibility           the *On-screen controls* rule (Auto / Always /
 *                        Never), the native touch host's
 *                        `legaia_engine_touch::visibility` state machine.
 *
 * Classic script. Requires pad-bindings.js first. */
(function () {
  'use strict';

  const FACE = [
    ['Triangle', '△'], ['Circle', '○'], ['Cross', '✕'], ['Square', '□'],
  ];
  const SHOULDERS = [['L2', 'L2'], ['L1', 'L1'], ['R1', 'R1'], ['R2', 'R2']];
  const MIDDLE = [['Select', 'SELECT'], ['Start', 'START']];
  /* Inside this fraction of the D-pad's radius nothing is held, so a thumb
   * resting on the centre does not walk. */
  const DEAD = 0.22;
  /* A direction's axis counts while its share of the offset is above this:
   * 0.38 gives each diagonal about a 45-degree wedge. */
  const AXIS = 0.38;

  function pad() { return window.legaiaVirtualPad; }

  function wantedByDefault() {
    try {
      return matchMedia('(pointer: coarse)').matches && !matchMedia('(any-pointer: fine)').matches;
    } catch (e) { return false; }
  }

  function el(tag, cls, text) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text) e.textContent = text;
    return e;
  }

  /* A held button: pressed while any pointer is down on it. */
  function holdButton(node, name, onPress) {
    const down = new Set();
    const set = (on) => {
      node.classList.toggle('is-held', on);
      if (!pad()) return;
      if (on) pad().press(name); else pad().release(name);
    };
    node.addEventListener('pointerdown', (e) => {
      /* No focus move, no synthetic mouse events, no scroll. */
      e.preventDefault();
      try { node.setPointerCapture(e.pointerId); } catch (_) {}
      if (!down.size) set(true);
      down.add(e.pointerId);
      if (onPress) onPress();
    });
    const up = (e) => {
      if (!down.delete(e.pointerId)) return;
      if (!down.size) set(false);
    };
    node.addEventListener('pointerup', up);
    node.addEventListener('pointercancel', up);
    node.addEventListener('lostpointercapture', up);
    return () => { down.clear(); set(false); };
  }

  /* The D-pad: one surface, the held directions from the pointer's angle. */
  function holdDpad(node, onPress) {
    let pointer = null;
    let held = new Set();
    const apply = (next) => {
      for (const d of held) if (!next.has(d) && pad()) pad().release(d);
      for (const d of next) if (!held.has(d) && pad()) pad().press(d);
      held = next;
      for (const d of ['Up', 'Down', 'Left', 'Right']) {
        node.classList.toggle('is-' + d.toLowerCase(), held.has(d));
      }
    };
    const read = (e) => {
      const r = node.getBoundingClientRect();
      const rad = Math.min(r.width, r.height) / 2;
      const x = (e.clientX - (r.left + r.width / 2)) / rad;
      const y = (e.clientY - (r.top + r.height / 2)) / rad;
      const len = Math.hypot(x, y);
      const next = new Set();
      if (len >= DEAD) {
        if (x / len > AXIS) next.add('Right');
        if (x / len < -AXIS) next.add('Left');
        if (y / len > AXIS) next.add('Down');
        if (y / len < -AXIS) next.add('Up');
      }
      apply(next);
    };
    node.addEventListener('pointerdown', (e) => {
      e.preventDefault();
      if (pointer !== null) return;
      pointer = e.pointerId;
      try { node.setPointerCapture(e.pointerId); } catch (_) {}
      read(e);
      if (onPress) onPress();
    });
    node.addEventListener('pointermove', (e) => { if (e.pointerId === pointer) read(e); });
    const up = (e) => {
      if (e.pointerId !== pointer) return;
      pointer = null;
      apply(new Set());
    };
    node.addEventListener('pointerup', up);
    node.addEventListener('pointercancel', up);
    node.addEventListener('lostpointercapture', up);
    return () => { pointer = null; apply(new Set()); };
  }

  function install(wrap, opts) {
    if (!wrap) return null;
    const onPress = opts && opts.onPress;
    const root = el('div', 'touch-pad is-hidden');
    root.setAttribute('aria-hidden', 'true');
    const releases = [];

    const shoulders = el('div', 'tp-shoulders');
    for (const [name, label] of SHOULDERS) {
      const b = el('div', 'tp-btn tp-shoulder tp-' + name.toLowerCase(), label);
      releases.push(holdButton(b, name, onPress));
      shoulders.appendChild(b);
    }
    root.appendChild(shoulders);

    const dpad = el('div', 'tp-dpad');
    for (const d of ['up', 'right', 'down', 'left']) dpad.appendChild(el('span', 'tp-arm tp-arm-' + d));
    releases.push(holdDpad(dpad, onPress));
    root.appendChild(dpad);

    const middle = el('div', 'tp-middle');
    for (const [name, label] of MIDDLE) {
      const b = el('div', 'tp-btn tp-small tp-' + name.toLowerCase(), label);
      releases.push(holdButton(b, name, onPress));
      middle.appendChild(b);
    }
    root.appendChild(middle);

    const face = el('div', 'tp-face');
    const faceButtons = {};
    for (const [name, label] of FACE) {
      const b = el('div', 'tp-btn tp-round tp-' + name.toLowerCase(), label);
      b.title = name;
      faceButtons[name] = { node: b, label };
      releases.push(holdButton(b, name, onPress));
      face.appendChild(b);
    }
    root.appendChild(face);

    /* A long press must not open the browser's context menu over the game. */
    root.addEventListener('contextmenu', (e) => e.preventDefault());
    wrap.appendChild(root);

    /* How the player holds the device, the native touch rows' three that a
     * page can honour: opacity, size (each cluster grows from the corner it
     * is anchored to, so nothing moves off the picture) and a short motor
     * tick under each press where the browser has one. */
    let tick = false;
    let want = 1;
    /* A size over 100% grows the D-pad and the face buttons only as far as
     * every button stays clear of the ones it was clear of at 100% and
     * inside the pad: a phone held upright has little room. */
    const fit = () => {
      const scale = (z) => root.style.setProperty('--tp-scale', String(z));
      scale(want);
      if (want <= 1 || !shown) return;
      const rect = (n) => n.getBoundingClientRect();
      const meet = (a, b) => a.left < b.right + 4 && b.left < a.right + 4 && a.top < b.bottom + 4 && b.top < a.bottom + 4;
      const grown = [dpad, face];
      const fixed = [...shoulders.children, middle];
      scale(1);
      const box = rect(root);
      /* Every pair clear at 100%: the shoulders over the D-pad and the face
       * buttons move up with them in the layout that stacks them. */
      const all = [...grown, ...fixed];
      const clear = [];
      for (let i = 0; i < all.length; i++) {
        for (let j = i + 1; j < all.length; j++) {
          if (!meet(rect(all[i]), rect(all[j]))) clear.push([all[i], all[j]]);
        }
      }
      for (let z = want; z > 1; z = Math.round((z - 0.05) * 100) / 100) {
        scale(z);
        const out = all.some((g) => {
          const r = rect(g);
          return r.left < box.left - 1 || r.top < box.top - 1 || r.right > box.right + 1 || r.bottom > box.bottom + 1;
        });
        if (!out && !clear.some(([g, o]) => meet(rect(g), rect(o)))) return;
      }
      scale(1);
    };
    const setLook = (look) => {
      const o = Math.min(100, Math.max(20, +look.opacity || 100));
      want = Math.min(150, Math.max(60, +look.size || 100)) / 100;
      root.style.opacity = o === 100 ? '' : String(o / 100);
      tick = !!look.vibrate && typeof navigator.vibrate === 'function';
      fit();
    };
    if (typeof ResizeObserver === 'function') new ResizeObserver(() => fit()).observe(root);
    root.addEventListener('pointerdown', (e) => {
      if (tick && e.target !== root) { try { navigator.vibrate(12); } catch (_) {} }
    }, true);

    let shown = false;
    const setShown = (on) => {
      shown = !!on;
      root.classList.toggle('is-hidden', !shown);
      fit();
      /* Hiding the pad under a held thumb must not leave the button held. */
      if (!shown) for (const r of releases) r();
    };
    /* The cast speed controls (`play_cast_pace_offer`): while a cast is
     * under them, Cross reads what it would do to the speed and Triangle
     * SKIP, for as long as each is on offer. */
    let offer = '';
    const setCastOffer = (next) => {
      if (next === offer) return;
      offer = next;
      const [speed, skip] = next.split(' ');
      for (const [name, text] of [['Cross', speed], ['Triangle', skip && 'SKIP']]) {
        const b = faceButtons[name];
        b.node.textContent = text || b.label;
        b.node.classList.toggle('is-word', !!text);
      }
    };
    /* Turning the device lays the page out again under the same scroll offset,
     * which leaves the game above or below the screen. A game that was on the
     * screen before the turn is brought back to the middle of it. `seen` is
     * still the answer from before the turn when the query changes: the
     * observer reports after layout. */
    let seen = false;
    if (typeof IntersectionObserver === 'function') {
      new IntersectionObserver((es) => { seen = es[es.length - 1].intersectionRatio >= 0.5; },
        { threshold: [0, 0.5, 1] }).observe(wrap);
    }
    const turned = matchMedia('(orientation: portrait)');
    turned.addEventListener('change', () => {
      if (!shown || !seen || document.fullscreenElement) return;
      /* The picture's own scroll margins hold the room the top bar and the
       * pad's band take. */
      const picture = wrap.querySelector('canvas') || wrap;
      const centre = () => picture.scrollIntoView({ block: 'center', behavior: 'instant' });
      requestAnimationFrame(() => requestAnimationFrame(centre));
    });
    return { setShown, shown: () => shown, setCastOffer, setLook };
  }

  /* When the controls are on the screen: the native touch host's kernel
   * (`legaia_engine_touch::visibility`), the same three switches and the
   * same transitions. Only `auto` has state: it starts from whether a
   * controller is connected (a browser reports one only after its first
   * press), then follows the last thing used - a controller press or a key
   * hides the controls, a touch brings them back. */
  const SHOWS = ['auto', 'always', 'never'];
  class Visibility {
    constructor(hidden) { this.hidden = !!hidden; this.controllers = 0; }
    /* rules: { show, returnOnTouch, hideOnPad } */
    setControllers(n, rules) {
      if (n > this.controllers && rules.hideOnPad) this.hidden = true;
      /* The last one went: nothing else works the game, so they come back. */
      else if (n === 0 && this.controllers > 0) this.hidden = false;
      this.controllers = n;
    }
    padUsed(rules) { if (rules.hideOnPad) this.hidden = true; }
    /* True when the touch brought the controls back. */
    touched(rules) {
      const back = rules.show === 'auto' && this.hidden && rules.returnOnTouch;
      if (back) this.hidden = false;
      return back;
    }
    rulesChanged(rules) { this.hidden = this.controllers > 0 && rules.hideOnPad; }
    shown(rules) {
      if (rules.show === 'always') return true;
      if (rules.show === 'never') return false;
      return !this.hidden;
    }
  }

  window.LegaiaTouchPad = { install, wantedByDefault, Visibility, SHOWS };
})();
