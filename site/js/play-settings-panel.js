/* The play page's settings over the picture: the page's own option panels, moved
 * into a sheet inside `#play-screen` while it is open, the twin of the native
 * window's settings panel (`F12` there, which is the browser's own key here).
 *
 * The panels sit beside the canvas, which full screen does not show and a
 * controller cannot reach. The sheet holds the same elements and not a second
 * list, so every setting, its handlers and its stored value are the page's.
 *
 * `?` (a key the window takes too), Select + Start on a controller, or the
 * button full screen shows opens it. Up / Down pick a control, Left / Right
 * change it, Cross or Enter uses it, L1 / R1 jump a section, Circle, Start or
 * Esc closes. Links stay out of the controller's walk: one leaves the game.
 *
 * Every reader of a controller on the page goes through `legaiaPollGamepad`
 * (pad-bindings.js), so the wrapper below is the one place that takes the pad
 * from the game while the sheet is open. */
(function () {
  'use strict';

  const CONTROLS = 'input, select, button, summary';
  const TYPED = 'input[type="text"], input[type="number"], input:not([type]), textarea';

  /* `screen` is the element full screen presents, `canvas` the game's, `parts`
   * the elements to show, in order. `onToggle(open)` holds the game. */
  function install({ screen, canvas, parts, onToggle }) {
    const sheet = document.createElement('div');
    sheet.className = 'play-settings-sheet';
    sheet.hidden = true;
    sheet.setAttribute('role', 'dialog');
    sheet.setAttribute('aria-label', 'Settings');
    const head = document.createElement('div');
    head.className = 'play-settings-head';
    const title = document.createElement('strong');
    title.textContent = 'Settings';
    const closeBtn = document.createElement('button');
    closeBtn.type = 'button';
    closeBtn.textContent = 'Close';
    const hint = document.createElement('span');
    hint.textContent = 'Up / Down choose, Left / Right change, L1 / R1 jump, Circle or Esc closes';
    head.append(title, hint, closeBtn);
    sheet.append(head);
    const opener = document.createElement('button');
    opener.type = 'button';
    opener.className = 'play-settings-open';
    opener.textContent = 'Settings';
    opener.title = 'Settings (?, or Select + Start on a controller)';
    screen.append(opener, sheet);

    let open = false;
    let at = null;
    /* Where each part goes back to: a stand-in of its height, so the page
     * under the sheet does not move. */
    let homes = [];

    const shown = (el) => el.getClientRects().length > 0;
    const controls = () => Array.from(sheet.querySelectorAll(CONTROLS))
      .filter((el) => !el.disabled && shown(el));
    const focusAt = (el) => {
      if (!el) return;
      if (at) at.classList.remove('is-at');
      at = el;
      at.classList.add('is-at');
      at.focus({ preventScroll: true });
      at.scrollIntoView({ block: 'nearest' });
    };
    const move = (by) => {
      const list = controls();
      if (!list.length) return;
      const i = list.indexOf(at);
      focusAt(list[i < 0 ? 0 : (i + by + list.length) % list.length]);
    };
    const section = (by) => {
      const heads = parts.map((p) => controls().find((c) => p.contains(c))).filter(Boolean);
      if (!heads.length) return;
      const now = parts.filter((p) => heads.some((h) => p.contains(h))).findIndex((p) => p.contains(at));
      focusAt(heads[(Math.max(now, 0) + by + heads.length) % heads.length]);
    };
    const tell = (el, ...types) => {
      for (const type of types) el.dispatchEvent(new Event(type, { bubbles: true }));
    };
    /* One step of the control at the cursor. */
    const change = (by) => {
      const el = at;
      if (!el || !el.isConnected || el.disabled) return;
      if (el.tagName === 'SELECT') {
        const n = el.options.length;
        for (let k = 1; k <= n; k++) {
          const i = (((el.selectedIndex + by * k) % n) + n) % n;
          if (el.options[i].disabled || el.options[i].hidden) continue;
          if (i !== el.selectedIndex) { el.selectedIndex = i; tell(el, 'input', 'change'); }
          break;
        }
      } else if (el.type === 'range' || el.type === 'number') {
        const was = el.value;
        if (by > 0) el.stepUp(); else el.stepDown();
        if (el.value !== was) tell(el, 'input', 'change');
      } else if (el.type === 'checkbox') {
        el.click();
      } else if (el.tagName === 'SUMMARY') {
        if (el.parentElement.open !== (by > 0)) el.click();
      }
    };
    const use = () => {
      const el = at;
      if (!el || !el.isConnected || el.disabled) return;
      if (el.tagName === 'SELECT') change(1);
      else if (el.matches('button, summary, input[type="checkbox"], input[type="radio"]')) el.click();
    };

    function setOpen(on) {
      if (on === open) return;
      open = on;
      if (on) {
        homes = parts.map((part) => {
          const home = document.createElement('div');
          const box = part.getBoundingClientRect();
          home.style.height = box.height + 'px';
          part.replaceWith(home);
          sheet.append(part);
          return home;
        });
        sheet.hidden = false;
        /* Focus leaving the canvas is what lets go of the game's held keys. */
        focusAt(at && sheet.contains(at) && shown(at) ? at : controls().find((c) => c !== closeBtn));
      } else {
        homes.forEach((home, i) => home.replaceWith(parts[i]));
        homes = [];
        sheet.hidden = true;
        if (at) at.classList.remove('is-at');
        canvas.focus({ preventScroll: true });
      }
      onToggle(on);
    }

    const ACT = {
      Up: () => move(-1), Down: () => move(1),
      Left: () => change(-1), Right: () => change(1),
      Cross: use, L1: () => section(-1), R1: () => section(1),
      Circle: () => setOpen(false), Start: () => setOpen(false),
    };
    const KEYS = {
      ArrowUp: 'Up', ArrowDown: 'Down', ArrowLeft: 'Left', ArrowRight: 'Right',
      Enter: 'Cross', PageUp: 'L1', PageDown: 'R1', Escape: 'Circle',
    };

    window.addEventListener('keydown', (e) => {
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      const typed = e.target instanceof Element && e.target.matches(TYPED);
      if (!open) {
        if (e.key !== '?' || typed || document.activeElement !== canvas) return;
        e.preventDefault();
        e.stopImmediatePropagation();
        if (!e.repeat) setOpen(true);
        return;
      }
      if (e.key === '?' && !typed) { e.preventDefault(); e.stopImmediatePropagation(); setOpen(false); return; }
      const act = KEYS[e.code];
      /* A text field keeps its own keys but the ones that leave it. */
      if (!act || (typed && !['Up', 'Down', 'Circle'].includes(act))) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      ACT[act]();
    }, true);

    /* A setting's own handler hands the focus back to the canvas, which is right
     * beside the picture and wrong in here. */
    canvas.addEventListener('focus', () => {
      if (open) queueMicrotask(() => { if (open && at) at.focus({ preventScroll: true }); });
    });
    sheet.addEventListener('focusin', (e) => {
      if (e.target !== at && e.target.matches(CONTROLS)) focusAt(e.target);
    });
    opener.addEventListener('click', () => setOpen(true));
    closeBtn.addEventListener('click', () => setOpen(false));
    canvas.addEventListener('pointerdown', () => setOpen(false), true);
    for (const type of ['fullscreenchange', 'webkitfullscreenchange']) {
      document.addEventListener(type, () => {
        if (!(document.fullscreenElement || document.webkitFullscreenElement)) setOpen(false);
        else wake();
      });
    }
    /* The button shows for a moment after the pointer moves in full screen. */
    let sleep = 0;
    const wake = () => {
      opener.classList.add('is-awake');
      clearTimeout(sleep);
      sleep = setTimeout(() => opener.classList.remove('is-awake'), 3000);
    };
    screen.addEventListener('pointermove', wake, { passive: true });
    screen.addEventListener('pointerdown', wake, { passive: true });

    const poll = window.legaiaPollGamepad;
    if (poll) {
      const held = new Set();
      const pulse = new Set();
      /* The buttons the sheet took: the game sees each once it is let go. */
      const taken = new Set();
      let since = 0;
      window.legaiaPollGamepad = (gameHeld, gamePulse) => {
        pulse.clear();
        poll(held, pulse);
        const has = (name) => held.has('Gamepad:' + name);
        /* A button held since before is no press, whatever the poll says: the
         * canvas losing the focus makes it start over (`legaiaResetGamepad`). */
        const hit = (name) => pulse.has('Gamepad:' + name) && !taken.has('Gamepad:' + name);
        let changed = false;
        const wasOpen = open;
        if (open) {
          const now = performance.now();
          let acted = false;
          for (const name of Object.keys(ACT)) {
            if (open && hit(name)) { ACT[name](); acted = true; }
          }
          /* A held direction repeats, after a wait. */
          if (acted) since = now + 400;
          else if (open && now >= since) {
            /* Left / Right on a slider alone: a choice held over a slow frame
             * (a look that builds its shaders) would step twice. */
            const slides = at && (at.type === 'range' || at.type === 'number');
            const dir = (slides ? ['Up', 'Down', 'Left', 'Right'] : ['Up', 'Down']).find(has);
            if (dir) ACT[dir]();
            since = now + 90;
          }
        } else if (has('Select') && hit('Start') && !has('L1') && !has('R1')) {
          setOpen(true);
        }
        if (open || wasOpen) for (const k of held) taken.add(k);
        for (const k of taken) if (!held.has(k)) taken.delete(k);
        for (const k of Array.from(gameHeld)) {
          if (k.startsWith('Gamepad:') && (!held.has(k) || taken.has(k))) { gameHeld.delete(k); changed = true; }
        }
        for (const k of held) {
          if (!taken.has(k) && !gameHeld.has(k)) { gameHeld.add(k); changed = true; }
        }
        if (gamePulse) for (const k of pulse) if (!taken.has(k) && !(open || wasOpen)) { gamePulse.add(k); changed = true; }
        return changed;
      };
    }
    return { open: () => setOpen(true), close: () => setOpen(false), isOpen: () => open };
  }

  window.LegaiaPlaySettings = { install };
})();
