/* Keyboard -> PSX pad bits, for every page on this site.
 *
 * Deliberately not a table. There used to be three of them - play-app.js,
 * play.html's title loop and minigames.html - and none agreed with the
 * engine's own layout or with each other: `X` was Square in the native window
 * and Circle on the pages, `S` was Circle natively and Down here, and
 * minigames.html bound `A`/`S`/`D` to the three face buttons the engine binds
 * to Left / Down / Right. None of that shows up in a diff, because no file
 * held two of the columns.
 *
 * So every page reads the binding table out of the engine instead
 * (`legaia_engine_system::input::Mapping::web_default` through
 * `pad_bindings_json`). A rebind now lands on every host at once and a
 * disagreement can no longer be written down.
 *
 * `web_default`, not `default`: the play page walks on WASD as well as the
 * arrows, and the desktop layout spends A / S / W on Triangle / Circle / R1.
 * One `HashMap<key, button>` cannot hold both `S -> Down` and `S -> Circle`,
 * so the engine carries two *named layouts* rather than one layout plus an
 * override table here - which is the whole point, since an override table in
 * a page file is the thing that drifted last time. The face buttons live on
 * Z / X / C / V and the shoulders on Q / E.
 *
 * That layout is now the DEFAULT rather than the whole story: the pause
 * menu's Options > Key Config screen rebinds keys, and the engine persists the
 * edited table to localStorage. A page that folded this table into `PAD` at
 * load therefore has to re-read it - `legaiaSyncPadBindings(rt)` does that off
 * the engine's own revision counter. Still no table in this file.
 *
 * Loaded before play-app.js and before each page's own script. */
(function () {
  'use strict';

  let PAD = null;
  let PAD_BTN = null;
  let SWALLOW = new Set(['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Space']);

  /* Bindings of last resort, used only against a cached wasm bundle that
   * predates the export. Deliberately a bare minimum - walk, confirm, cancel,
   * menu - because this is a degraded mode, not a second layout to maintain.
   * The console line is the point: a silent fallback here is how the tables
   * diverged the first time. */
  const PAD_STALE_FALLBACK = {
    ArrowUp: 0x0010, ArrowRight: 0x0020, ArrowDown: 0x0040, ArrowLeft: 0x0080,
    KeyZ: 0x4000, KeyX: 0x2000, Enter: 0x0008,
  };

  /* Adopt the engine's binding table. `src` is a LegaiaRuntime, a
   * LegaiaMinigames or the wasm module namespace - all three export the same
   * two calls. Idempotent unless `force` is set. */
  function adoptPadBindings(src, force) {
    /* The controller fold's sources follow the newest holder even when the
     * table is already adopted: the title loop adopts the module namespace,
     * the runtime that arrives later is the one with the dead zone and the
     * Key Config capture. */
    adoptPadSources(src);
    if (PAD && !force) return PAD;
    let table = null, buttons = null;
    try {
      if (src && typeof src.pad_bindings_json === 'function') {
        table = JSON.parse(src.pad_bindings_json());
        buttons = JSON.parse(src.pad_buttons_json());
      }
    } catch (e) { table = null; }
    if (!table || !Object.keys(table).length) {
      console.warn('[legaia] engine pad bindings unavailable (stale wasm bundle?) - '
        + 'falling back to arrows + Z/X/Enter only. Rebuild site/wasm/.');
      table = PAD_STALE_FALLBACK;
      buttons = null;
    }
    PAD = table;
    PAD_BTN = buttons;
    adoptGamepadLayout(src);
    /* Keys the canvas swallows so the page doesn't scroll under the player. */
    SWALLOW = new Set(Object.keys(PAD).concat(['ArrowUp', 'ArrowDown',
      'ArrowLeft', 'ArrowRight', 'Space']));
    return PAD;
  }

  /* PSX digital-pad word layout. Hardware, not a binding choice: these bits
   * are the same in the engine, the recomp and the console, and the runtime's
   * `set_pad` doc lists them. Used only to answer `legaiaPadButton` against a
   * stale bundle that has no button table to serve. */
  const PAD_BITS = {
    Select: 0x0001, L3: 0x0002, R3: 0x0004, Start: 0x0008,
    Up: 0x0010, Right: 0x0020, Down: 0x0040, Left: 0x0080,
    L2: 0x0100, R2: 0x0200, L1: 0x0400, R1: 0x0800,
    Triangle: 0x1000, Circle: 0x2000, Cross: 0x4000, Square: 0x8000,
  };

  /* Fold a set of key codes into a pad word. A `Gamepad:<Button>` entry
   * (see `legaiaPollGamepad`) names a pad button directly. */
  function padMaskOf(keys) {
    let mask = 0;
    for (const k of keys) {
      if (k.startsWith('Gamepad:')) mask |= window.legaiaPadButton(k.slice(8));
      else mask |= (PAD && PAD[k]) || 0;
    }
    return mask;
  }

  /* Gamepad API -> the PSX pad. Not a table here either: the engine reads each
   * pad's button values and axes into named buttons (`gamepad_read`,
   * `legaia_engine_controllers::browser`), finding the d-pad and the triggers
   * wherever a pad that does not report the `standard` mapping has them, and
   * folds the names (`gamepad_fold`), as the native window does gilrs', over
   * the player's controller table (rebound in Options > Key Config, stored
   * with the keys) at the player's stick dead zone.
   *
   * Against a bundle that predates `gamepad_read` the page falls back to the
   * fixed layout (`gamepad_layout_json`), standard order, every pad; against
   * one that predates that too no controller is read - a degraded mode, said
   * so on the console, rather than a second layout here. */
  let GP_LAYOUT = null;
  /* The object whose `gamepad_read` / `gamepad_fold` (and `play_menu_pad_button`, for a Key
   * Config capture) this page calls: the runtime, or the module namespace. */
  let FOLD_SRC = null;
  let CAPTURE_SRC = null;
  /* The module namespace, for the pictures of the pad's buttons. */
  let PICTURE_SRC = null;
  function adoptPadSources(src) {
    if (!src) return;
    if (typeof src.pad_button_cell === 'function') {
      PICTURE_SRC = src;
      /* The *Controller buttons* option as the play page stored it. */
      try { src.pad_adopt_options(); } catch (e) {}
    }
    if (typeof src.play_menu_pad_button === 'function') CAPTURE_SRC = src;
    /* A runtime outranks the module namespace: it also serves the dead zone. */
    if (typeof src.gamepad_read === 'function'
        && (!FOLD_SRC || typeof src.stick_dead_zone === 'function')) FOLD_SRC = src;
  }
  function adoptGamepadLayout(src) {
    let layout = null;
    try {
      if (src && typeof src.gamepad_layout_json === 'function') {
        layout = JSON.parse(src.gamepad_layout_json());
      }
    } catch (e) { layout = null; }
    if (!layout || !Array.isArray(layout.buttons) || !layout.buttons.length) {
      if (src) console.warn('[legaia] engine gamepad layout unavailable (stale wasm bundle?) - '
        + 'controllers are not read. Rebuild site/wasm/.');
      return;
    }
    GP_LAYOUT = layout;
  }
  let gamepadHeld = new Set();

  /* Buttons an on-screen control holds (the play page's touch pad,
   * touch-pad.js), by pad button name. They join the controller poll below
   * rather than keeping a path of their own: every page already merges that
   * poll into its pad word, so a touch press is a controller press to every
   * reader - the field tick, the menus, the title card, the minigames page's
   * named-button handlers - and needs no call site of its own. */
  const virtualHeld = new Set();
  /* Pressed since the last poll: a tap shorter than a display frame is down
   * and up between two polls, and is held for the one that follows. A button
   * let go and pressed again between two polls is a press of its own. */
  const virtualTaps = new Set();
  window.legaiaVirtualPad = {
    press(name) {
      virtualHeld.add(name);
      virtualTaps.add(name);
      /* Prompts name the on-screen buttons from here, not keys. */
      try { if (FOLD_SRC && typeof FOLD_SRC.pad_note_touch === 'function') FOLD_SRC.pad_note_touch(); } catch (e) {}
      noteDevice('touch');
    },
    release(name) { virtualHeld.delete(name); },
    releaseAll() { virtualHeld.clear(); virtualTaps.clear(); },
    held() { return Array.from(virtualHeld); },
  };

  /* Per connected pad (keyed by index and id): the buttons held at the last
   * poll, those held at the last look between two polls (`now`) and those
   * pressed since the poll (`taps`), all by capture name. */
  const padState = new Map();
  const padKey = (gp) => gp.index + '|' + gp.id;
  function connectedPads() {
    let pads = [];
    try { pads = Array.from((navigator.getGamepads && navigator.getGamepads()) || []); } catch (e) { pads = []; }
    return pads.filter((gp) => gp && gp.connected);
  }
  /* The names of the buttons `gp` holds now. Without the engine's reader (a
   * stale bundle, or none loaded yet) the buttons alone, by number. */
  function heldNames(gp) {
    const vals = gp.buttons.map((b) => (b.pressed ? 1 : (b.value || 0)));
    const standard = gp.mapping === 'standard';
    if (!FOLD_SRC) {
      return new Set(vals.map((v, i) => (v > 0.5 ? (standard ? 'Pad' : 'Raw') + i : '')).filter(Boolean));
    }
    let names = '';
    try {
      names = FOLD_SRC.gamepad_read(gp.index, standard, gp.id, navigator.userAgent || '', vals, Array.from(gp.axes));
    } catch (e) { names = ''; }
    return new Set(names ? names.split(',') : []);
  }
  /* The player's stick dead zone in percent. */
  function deadZone() {
    try { if (typeof FOLD_SRC.stick_dead_zone === 'function') return FOLD_SRC.stick_dead_zone() | 0; } catch (e) {}
    return 50;
  }
  /* Look at every pad: a button that went down since the last look is a tap
   * until the next poll. */
  function samplePads() {
    const seen = new Set();
    for (const gp of connectedPads()) {
      const key = padKey(gp);
      seen.add(key);
      let st = padState.get(key);
      if (!st) {
        st = { held: new Set(), now: new Set(), taps: new Set() };
        padState.set(key, st);
      }
      const now = heldNames(gp);
      for (const name of now) if (!st.now.has(name)) st.taps.add(name);
      st.now = now;
      st.gp = gp;
    }
    for (const key of Array.from(padState.keys())) if (!seen.has(key)) dropPad(key);
  }
  /* The controller the page's rebind list is labelled for: the one pressed
   * last, or the first there is. */
  let lastPad = '';
  window.legaiaPadForRebind = () => {
    const live = connectedPads();
    const gp = live.find((p) => padKey(p) === lastPad) || live[0];
    if (!gp) return { standard: true, id: '' };
    const standard = gp.mapping === 'standard';
    if (!standard && FOLD_SRC) { try { FOLD_SRC.gamepad_guess(gp.buttons.length); } catch (e) {} }
    return { standard, id: gp.id };
  };
  function dropPad(key) {
    padState.delete(key);
    try { if (FOLD_SRC) FOLD_SRC.gamepad_forget(parseInt(key, 10)); } catch (e) {}
  }
  /* The Gamepad API has no events for buttons, so one that is down and up
   * again between two display frames is only seen by looking in between. The
   * browsers read the hardware about every 4 ms; so does this, while a pad is
   * connected and the page polls and is shown. */
  const SAMPLE_MS = 4;
  let sampler = 0, polledAt = 0;
  function stopSampler() { clearInterval(sampler); sampler = 0; }
  function armSampler() {
    polledAt = performance.now();
    if (sampler || !padState.size || document.hidden) return;
    sampler = setInterval(() => {
      if (!padState.size || document.hidden || performance.now() - polledAt > 500) stopSampler();
      else samplePads();
    }, SAMPLE_MS);
  }
  /* A hidden page gets no frames: what was tapped before it went is not
   * played when it comes back. */
  if (document.addEventListener) {
    document.addEventListener('visibilitychange', () => {
      if (!document.hidden) return;
      stopSampler();
      for (const st of padState.values()) st.taps.clear();
      virtualTaps.clear();
    });
  }
  /* Controller presses since the last flush, for Key Config. */
  let captures = [];
  /* Which device the prompts follow: the engine decides the label
   * (`pad_prompt_label`), the page only notices the switch to re-label. */
  let lastDevice = 'keyboard';
  function noteDevice(dev) {
    if (dev === lastDevice) return;
    lastDevice = dev;
    try { window.dispatchEvent(new CustomEvent('legaia-input-device', { detail: dev })); } catch (e) {}
  }

  function bitNames(mask, out) {
    const table = PAD_BTN || PAD_BITS;
    for (const name of Object.keys(table)) if (mask & table[name]) out.add(name);
  }

  /* The pad buttons every connected gamepad holds now, through the engine's
   * fold, and the on-screen control's. A button pressed and let go since the
   * last poll counts as held for this one. `taps`, if given, takes the
   * buttons with a press of their own since then, held at the last poll or
   * not. */
  function gamepadButtons(taps) {
    const out = new Set([...virtualHeld, ...virtualTaps]);
    virtualTaps.clear();
    /* A swallowed button is let go once no controller holds it: a second
     * controller beside the one that made the bind never held it. */
    if (captureSwallow.size) {
      const now = captureNow();
      for (const name of Array.from(captureSwallow)) if (!now.has(name)) captureSwallow.delete(name);
    }
    if (FOLD_SRC) {
      samplePads();
      armSampler();
      /* Asked for only with a pad connected: a frame with none makes no call
       * into the engine. */
      let dz = -1;
      for (const st of padState.values()) {
        const gp = st.gp;
        if (dz < 0) dz = deadZone();
        const tapped = st.taps;
        const held = new Set([...st.now, ...tapped]);
        st.taps = new Set();
        /* An out-of-game rebind wait has the controllers: nothing reaches
         * the game while it is open, and the button that made the bind
         * stays out until let go. */
        if (captureHeld) { st.held = held; continue; }
        for (const name of captureSwallow) held.delete(name);
        /* A button held through a rebind stays out until let go
         * (`swallowHeldPads`). */
        const before = st.held;
        st.held = new Set(held);
        if (st.swallow) {
          for (const name of Array.from(st.swallow)) {
            if (st.now.has(name)) held.delete(name); else st.swallow.delete(name);
          }
        }
        const standard = gp.mapping === 'standard';
        const again = [];
        for (const name of held) {
          if (before.has(name) && !tapped.has(name)) continue;
          captures.push({ standard, name, id: gp.id });
          again.push(name);
        }
        /* A controller button went down: the on-screen controls' Auto rule
         * hides them (the native `Event::PadPress`). */
        if (again.length) {
          lastPad = padKey(gp);
          try { window.dispatchEvent(new CustomEvent('legaia-pad-press')); } catch (e) {}
        }
        const fold = (names, x, y) => {
          try {
            return FOLD_SRC.gamepad_fold(standard, Array.from(names).join(','), x, y, gp.id, dz);
          } catch (e) { return 0; }
        };
        /* The table's guess is by the pad, so before each one's fold. */
        if (!standard) { try { FOLD_SRC.gamepad_guess(gp.buttons.length); } catch (e) {} }
        const mask = fold(held, gp.axes[0] || 0, gp.axes[1] || 0);
        if (mask) noteDevice('pad');
        bitNames(mask, out);
        if (taps && again.length) bitNames(fold(again, 0, 0), taps);
      }
      return out;
    }
    if (!GP_LAYOUT) return out;
    const names = GP_LAYOUT.buttons;
    const dead = GP_LAYOUT.stick_dead_zone;
    for (const gp of connectedPads()) {
      if (captureHeld) continue;
      for (const held of heldNames(gp)) {
        const name = names[parseInt(held.slice(3), 10)];
        if (name && !captureSwallow.has(held)) out.add(name);
      }
      const [x, y] = [gp.axes[0] || 0, gp.axes[1] || 0];
      if (x <= -dead) out.add('Left');
      if (x >= dead) out.add('Right');
      if (y <= -dead) out.add('Up');
      if (y >= dead) out.add('Down');
    }
    return out;
  }

  /* One poll of the controllers: the button names held now, and those newly
   * held / newly released since the last poll (`StandardGamepad::update`).
   * The edge half both helpers below share. Call once per display frame. */
  function pollGamepadEdges() {
    const taps = new Set(virtualTaps);
    const now = gamepadButtons(taps);
    const pressed = [], released = [];
    for (const name of now) if (!gamepadHeld.has(name) || taps.has(name)) pressed.push(name);
    for (const name of gamepadHeld) if (!now.has(name)) released.push(name);
    gamepadHeld = now;
    return { now, pressed, released };
  }
  /* The picture of a pad button for a page that draws one itself, by the one
   * rule the prompts follow: `{ cell }` for the disc's own sprite of that
   * index, `{ image }` (a 16x16 canvas) for another maker's button. */
  const buttonImages = new Map();
  window.legaiaPadButtonPicture = (name) => {
    if (!PICTURE_SRC) return null;
    const cell = PICTURE_SRC.pad_button_cell(name);
    if (cell < 0) return null;
    if (cell < 8) return { cell };
    if (!buttonImages.has(cell)) {
      const c = document.createElement('canvas');
      c.width = 16; c.height = 16;
      const g = c.getContext('2d');
      const px = g.createImageData(16, 16);
      px.data.set(PICTURE_SRC.pad_button_cell_rgba(cell));
      g.putImageData(px, 0, 0);
      buttonImages.set(cell, c);
    }
    return { image: buttonImages.get(cell) };
  };

  /* A rebind just landed: every controller button held now stays out of
   * the fold until it is let go. The button that made a Key Config bind is
   * still down, and through the new table it is another PSX button - read
   * as a fresh press of it, a bind onto Cross re-opened the row's wait
   * (the native window's `GamepadHost::swallow_held`). */
  function swallowHeldPads() {
    for (const st of padState.values()) st.swallow = new Set(st.held);
  }
  /* Hand this poll's controller presses to Key Config
   * (`play_menu_pad_button`, which only a waiting rebind row consumes). */
  function flushCaptures() {
    const list = captures;
    captures = [];
    if (!CAPTURE_SRC) return;
    for (const c of list) {
      try { CAPTURE_SRC.play_menu_pad_button(c.standard, c.name, c.id); } catch (e) { return; }
    }
  }
  /* For a page whose controls are named buttons (the minigames page): it
   * dispatches each edge through the same handler a key's button takes. */
  window.legaiaGamepadEdges = () => {
    const { pressed, released } = pollGamepadEdges();
    captures = [];
    return { pressed, released };
  };

  /* Merge this frame's gamepad state into a page's keyboard `held` / `pulse`
   * sets as `Gamepad:<Button>` entries: a newly held button lands in both
   * (a press edge, like a keydown), a released one leaves `held`. Returns
   * `true` when anything changed, so the caller re-packs its pad word. Call
   * once per display frame, before the frame reads `pulse`. */
  window.legaiaPollGamepad = (held, pulse) => {
    /* No layout (a stale bundle) reads no controller, but the on-screen
     * control still names its buttons directly. */
    if (!GP_LAYOUT && !virtualHeld.size && !virtualTaps.size && !gamepadHeld.size) return false;
    const { now, pressed, released } = pollGamepadEdges();
    flushCaptures();
    let changed = false;
    for (const name of now) {
      /* Re-asserted every frame, not only on the edge: a page clears its
       * `held` set on a modal hand-off, and a key's auto-repeat refills it
       * where a button held through the hand-off would otherwise read as
       * released until pressed again. */
      const key = 'Gamepad:' + name;
      if (!held.has(key)) { held.add(key); changed = true; }
    }
    if (pulse) for (const name of pressed) { pulse.add('Gamepad:' + name); changed = true; }
    for (const name of released) { held.delete('Gamepad:' + name); changed = true; }
    return changed;
  };
  /* A rebind wait outside the game (the play page's *Rebind keys and
   * buttons* list): `legaiaPadCaptureStart` notes what every controller
   * holds as the wait opens, and each `legaiaPadCapturePoll` answers the
   * first button pressed since, as its capture name (`Pad<i>` on a
   * standard-mapped pad, `Raw<i>` otherwise:
   * `legaia_engine_system::gamepad::capture_name`), or `null`. A button
   * held as the wait opens counts once let go and pressed again. */
  let captureHeld = null;
  /* The capture names held when a wait ended (the bind's own press among
   * them): each stays out of the fold until released. */
  let captureSwallow = new Set();
  function captureNow() {
    const out = new Set();
    for (const gp of connectedPads()) {
      for (const name of heldNames(gp)) out.add(name);
    }
    return out;
  }
  window.legaiaPadCaptureStart = () => { captureHeld = captureNow(); };
  window.legaiaPadCapturePoll = () => {
    if (!captureHeld) return null;
    const now = captureNow();
    let hit = null;
    for (const name of now) if (!captureHeld.has(name)) { hit = name; break; }
    captureHeld = now;
    if (hit) {
      captureHeld = null;
      captureSwallow = now;
      /* The bind is of the table as this pad has it. */
      const by = connectedPads().find((gp) => heldNames(gp).has(hit));
      if (by) { lastPad = padKey(by); window.legaiaPadForRebind(); }
    }
    return hit;
  };
  /* A wait called off (Esc, the list closed): the controllers go back to
   * the game, what is held now staying out until let go. */
  window.legaiaPadCaptureEnd = () => {
    if (!captureHeld) return;
    captureSwallow = captureNow();
    captureHeld = null;
  };

  /* A page that clears its `held` set (focus loss) forgets the pad too, so
   * a still-held button re-enters as a fresh press rather than a stuck one
   * (`StandardGamepad::reset`, the native window's focus rule). */
  window.legaiaResetGamepad = () => { gamepadHeld = new Set(); };

  /* Controller rumble: the two motor levels the engine's frame left
   * (`play_rumble_levels`, the native window's gilrs force-feedback source
   * too) onto every connected pad with a `vibrationActuator`. A level that
   * holds is re-sent before the last effect runs out; a drop to zero stops
   * the motors. A browser without the haptics API rumbles nothing. */
  const RUMBLE_EFFECT_MS = 200;
  let rumbleLast = { strong: 0, weak: 0, at: 0 };
  window.legaiaSetRumble = (strong, weak) => {
    if (!navigator.getGamepads) return;
    const now = performance.now();
    const same = Math.abs(strong - rumbleLast.strong) < 1 / 64
      && Math.abs(weak - rumbleLast.weak) < 1 / 64;
    const idle = strong <= 0 && weak <= 0;
    if (same && (idle || now - rumbleLast.at < RUMBLE_EFFECT_MS / 2)) return;
    rumbleLast = { strong, weak, at: now };
    for (const gp of connectedPads()) {
      const act = gp.vibrationActuator;
      if (!act) continue;
      /* A pad that refuses the effect, at once or in its promise, plays on
       * without it. */
      try {
        const done = idle
          ? (typeof act.reset === 'function' ? act.reset() : null)
          : act.playEffect('dual-rumble', {
            duration: RUMBLE_EFFECT_MS, strongMagnitude: strong, weakMagnitude: weak,
          });
        if (done && typeof done.catch === 'function') done.catch(() => {});
      } catch (e) { /* as above */ }
    }
  };

  /* What a prompt names for a pad button: the key, or the last pressed
   * controller's button in its maker's labels (`pad_prompt_label`,
   * `Mapping::prompt_label`); `''` against a bundle without it. */
  window.legaiaPadPromptFor = (name) => {
    if (!FOLD_SRC || typeof FOLD_SRC.pad_prompt_label !== 'function') return '';
    try { return FOLD_SRC.pad_prompt_label(name) || ''; } catch (e) { return ''; }
  };
  window.legaiaLastInputDevice = () => lastDevice;
  /* A key press hands the prompts back to the keyboard. */
  window.addEventListener('keydown', () => {
    if (lastDevice === 'keyboard') return;
    try { if (FOLD_SRC && typeof FOLD_SRC.pad_note_keyboard === 'function') FOLD_SRC.pad_note_keyboard(); } catch (e) {}
    noteDevice('keyboard');
  }, true);

  /* Hot-plug. Every connected controller drives the one player (their words
   * are ORed, as natively), so a pad picked up mid-game works at once; the
   * page says which came and went on its notice line, and a pad with no
   * `standard` mapping is told its buttons are a guess. `#play-pad-status`,
   * where a page has one, lists what is connected. A browser only reports a
   * controller after its first button press. */
  const shortId = (id) => String(id || 'controller').replace(/\s*\(.*$/, '').slice(0, 48);
  function padNotice(text) {
    if (typeof window.__playShowNotice === 'function') window.__playShowNotice(text);
    else console.info('[legaia] ' + text);
  }
  const GUESSED = 'This browser does not know this controller, so its buttons are guessed.';
  function padStatus() {
    const el = document.getElementById('play-pad-status');
    if (!el) return;
    const live = connectedPads();
    el.textContent = live.length
      ? live.map((gp) => shortId(gp.id) + (gp.mapping === 'standard' ? '' : ' (buttons guessed)')).join(', ')
      : 'No controller (press a button on one)';
    const guess = document.getElementById('play-pad-guess');
    if (guess) {
      guess.hidden = !live.some((gp) => gp.mapping !== 'standard');
      guess.textContent = GUESSED + ' Press each one to see what arrives, and change a wrong one under Rebind keys and buttons.';
    }
    padHeld();
    if (live.length && !heldTimer) heldTimer = setInterval(padHeld, 50);
  }
  /* `#play-pad-held`, where a page has one: what each controller holds, as the
   * controller numbers or names it, so a player can press every button and
   * see what arrives. Looked at only while the line is in view on the page. */
  let heldTimer = 0;
  function padHeld() {
    const el = document.getElementById('play-pad-held');
    const live = connectedPads();
    if (!el || !live.length) {
      clearInterval(heldTimer);
      heldTimer = 0;
      if (el) el.hidden = true;
      return;
    }
    el.hidden = false;
    if (document.hidden || (el.getClientRects && !el.getClientRects().length)) return;
    const text = live.map((gp) => {
      const names = Array.from(heldNames(gp)).join(',');
      try {
        return FOLD_SRC.gamepad_held_words(names, gp.axes[0] || 0, gp.axes[1] || 0, gp.id, deadZone());
      } catch (e) { return names.replace(/(?:Raw|Pad)(\d+)/g, (_, n) => ' Btn ' + (+n + 1)).trim(); }
    }).filter(Boolean).join(' / ');
    const line = 'Pressed: ' + (text || 'nothing');
    if (el.textContent !== line) el.textContent = line;
  }
  /* The always-visible controller badge (`[data-pad-badge]`: a gamepad icon
   * and one line), so a player sees at a glance that a controller works and
   * whether the browser has found theirs. */
  function padBadge() {
    const live = connectedPads();
    document.querySelectorAll('[data-pad-badge]').forEach((badge) => {
      badge.dataset.state = live.length ? 'on' : 'off';
      const text = badge.querySelector('[data-pad-badge-text]');
      if (!text) return;
      text.textContent = live.length
        ? (live.length === 1 ? 'Controller detected: ' + shortId(live[0].id) : live.length + ' controllers detected')
        : 'No controller detected - connect one and press any button';
    });
  }
  window.legaiaPadBadge = padBadge;
  window.legaiaPadStatus = () => { padStatus(); padBadge(); };
  /* How many controllers are connected now (the on-screen controls' Auto
   * rule, native `Platform::controllers`). */
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', padBadge);
  else padBadge();
  window.legaiaPadCount = () => connectedPads().length;
  window.addEventListener('gamepadconnected', (e) => {
    const gp = e.gamepad;
    padNotice('Controller connected: ' + shortId(gp.id)
      + (gp.mapping === 'standard' ? '' : '. Its buttons are guessed; set them in Options > Key Config'));
    padStatus();
    padBadge();
  });
  window.addEventListener('gamepaddisconnected', (e) => {
    const gp = e.gamepad;
    dropPad(padKey(gp));
    padNotice('Controller disconnected: ' + shortId(gp.id));
    padStatus();
    padBadge();
  });

  window.legaiaAdoptPadBindings = adoptPadBindings;
  /* Re-read the engine's table after the options screen's Key Config screen
   * rebound something. The table above is folded into `PAD` once at load, so
   * nothing about the engine serving new bindings would reach a running page;
   * `pad_bindings_revision` is the engine's own change counter and this is the
   * only thing that acts on it.
   *
   * Cheap enough to call once a frame: it compares one integer and returns. */
  let padRev = -1;
  window.legaiaSyncPadBindings = (src) => {
    if (!src || typeof src.pad_bindings_revision !== 'function') return false;
    let rev;
    try { rev = src.pad_bindings_revision() | 0; } catch (e) { return false; }
    if (rev === padRev) return false;
    const first = padRev < 0;
    padRev = rev;
    if (first) return false;       /* the load-time read is not a rebind */
    adoptPadBindings(src, true);
    swallowHeldPads();
    return true;
  };
  window.legaiaPadTable = () => PAD;
  window.legaiaPadMaskOf = padMaskOf;
  window.legaiaPadButton = (name) => (PAD_BTN && PAD_BTN[name]) || PAD_BITS[name] || 0;
  window.legaiaPadSwallows = (code) => SWALLOW.has(code);
  /* The button a `KeyboardEvent.code` is bound to, or `''`. The shape a page
   * whose controls are named buttons ("Cross casts") wants: it asks for the
   * button, never for the key. */
  window.legaiaPadButtonOf = (code) => {
    const bit = (PAD && PAD[code]) || 0;
    if (!bit) return '';
    for (const name of Object.keys(PAD_BTN || PAD_BITS)) {
      if (((PAD_BTN && PAD_BTN[name]) || PAD_BITS[name]) === bit) return name;
    }
    return '';
  };
  /* The `KeyboardEvent.code`s bound to a named button, for a page that has to
   * *print* its controls ("Square = V"). Derived, never typed. */
  window.legaiaPadKeysFor = (name) => {
    const bit = window.legaiaPadButton(name);
    if (!bit || !PAD) return [];
    return Object.keys(PAD).filter((code) => PAD[code] === bit);
  };
}());
