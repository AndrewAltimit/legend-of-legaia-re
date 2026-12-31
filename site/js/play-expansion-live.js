/* play-expansion-live.js - the play page's end of the expansion workbench's
 * edit-test loop.
 *
 * Two ways in, one engine call:
 *
 *   - **Play here** (an ordinary play tab): the workbench posts the working
 *     pack's `.lxpack` bytes on BroadcastChannel `legaia-expansion-live`. A
 *     tab whose active pack has the same id hot-reloads it in place
 *     (`PlayView.reloadExpansion` -> `LegaiaRuntime::reload_expansion`): the
 *     engine re-activates the pack and, when the player stands on one of its
 *     maps, re-enters that map with the player where they stood. The tab
 *     answers, so the workbench opens a new tab only when none did.
 *   - **The 3D preview** (`play.html?xwpreview=1`, framed by the workbench):
 *     the same page, embedded, driven by `postMessage` from its parent - load
 *     a pack and enter a map, reload it after an edit, set the editor
 *     overlay (play-view-editor-overlay.js), switch between the free orbit
 *     camera and the player's follow camera, stand the player on a tile,
 *     play a cutscene, move props and NPCs in place after an object-only
 *     edit (`xw-move`). A click in the picture answers with the map tile under
 *     it, and the preview reports its frame cost once a second.
 *
 * Messages, both directions, are `{ type, ... }` objects; the channel ones
 * carry a `nonce` the answer repeats. Nothing here reads or writes storage:
 * the bytes travel in the message.
 *
 * Classic script. `attach(api)` is called by play.html once, with:
 *   runtime()             the live LegaiaRuntime (or null)
 *   view()                the PlayView (or null)
 *   loadPack(bytes, from) load + activate a pack; the engine's info JSON
 *   enterMap(map, spawn)  enter a pack map through the page's entry path
 *   openMap(map, spawn, progress)  the same in slices, as a promise
 *   reloadMap(bytes)      hot-reload the running pack in slices, as a promise of
 *                         the engine's report; undefined where only one call will do
 *   status(text, bad)     the page's expansion status line
 *   adopted(bytes)        a hot reload took (the page keeps the bytes)
 */
(function () {
  'use strict';

  const CHANNEL = 'legaia-expansion-live';

  function packId(rt) {
    try {
      const info = JSON.parse(rt.expansion_info_json());
      return { id: info.pack ? info.pack.id : null, map: info.map || null };
    } catch (e) {
      return { id: null, map: null };
    }
  }

  function attach(api) {
    const preview = /[?&]xwpreview=1\b/.test(location.search);
    let channel = null;
    try { channel = new BroadcastChannel(CHANNEL); } catch (e) { channel = null; }

    /* Reload `bytes` into the running engine. A tab not yet on any pack
     * loads it; one on the pack hot-reloads. */
    function reload(bytes, from) {
      const rt = api.runtime();
      const v = api.view();
      if (!rt) return { ok: false, errors: ['load the disc first'] };
      const t0 = performance.now();
      const cur = packId(rt);
      let r;
      if (!v || !cur.id) {
        const info = api.loadPack(bytes, from);
        r = Object.assign({ reentered: false, map: null }, info || {});
      } else {
        try { r = v.reloadExpansion(bytes); } catch (e) { r = { ok: false, errors: [String(e && e.message ? e.message : e)] }; }
        r = reloaded(r, bytes, from, t0);
      }
      r.totalMs = Math.round(performance.now() - t0);
      if (v && typeof v.refreshEditorOverlay === 'function') v.refreshEditorOverlay();
      return r;
    }

    /* `reload` for a page whose game plays on: the new version is read and
     * prepared in slices, and takes the running one's place in a few more.
     * In one call where the page will not share its thread. */
    async function reloadInSlices(bytes, from) {
      const rt = api.runtime();
      const v = api.view();
      const t0 = performance.now();
      if (!rt || !v || !packId(rt).id || !api.reloadMap) return reload(bytes, from);
      let r;
      try { r = await api.reloadMap(bytes); } catch (e) { r = { ok: false, errors: [String(e && e.message ? e.message : e)] }; }
      if (r === undefined) return reload(bytes, from);
      if (!r.left) r = reloaded(r, bytes, from, t0);
      r.totalMs = Math.round(performance.now() - t0);
      if (typeof v.refreshEditorOverlay === 'function') v.refreshEditorOverlay();
      return r;
    }

    /* The engine answered a reload of `bytes` with `r`: what the page does
     * about it. */
    function reloaded(r, bytes, from, t0) {
      /* The edit changed the party (added, changed or dropped
       * `party.toml`): the party is in the boot files, so the page's full
       * load takes it - the disc re-installed, the game in progress
       * ended - instead of a reload in place. */
      if (!r.ok && (r.party_restore || r.party_needed)) {
        return Object.assign({ reentered: false, map: null }, api.loadPack(bytes, from) || {});
      }
      if (r.ok) {
        if (api.adopted) api.adopted(bytes);
        api.status(`Reloaded ${from}${r.reentered ? ` on ${r.map}` : ''} (${Math.round(performance.now() - t0)} ms).`);
      } else {
        api.status(`${from} was not reloaded: ${(r.errors || []).slice(0, 2).join(' | ')}`, true);
      }
      return r;
    }

    /* --- Play here: an ordinary play tab --- */
    if (channel && !preview) {
      channel.onmessage = async (ev) => {
        const m = ev.data || {};
        const rt = api.runtime();
        if (m.type === 'reload') {
          if (!rt) return;
          const cur = packId(rt);
          if (cur.id !== m.id) return;
          const r = await reloadInSlices(m.bytes, `${m.id}.lxpack`);
          channel.postMessage({
            type: 'reloaded', nonce: m.nonce, ok: !!r.ok, map: r.map || null,
            reentered: !!r.reentered, ms: r.totalMs, errors: r.errors || [],
          });
        }
      };
    }

    if (!preview) return { reload: reloadInSlices };
    // Headless-verification hook: the framed PlayView.
    window.__xwView = () => api.view();

    /* --- The workbench's 3D preview --- */
    const parentWin = window.parent && window.parent !== window ? window.parent : null;
    const post = (msg, transfer) => {
      if (parentWin) parentWin.postMessage(msg, location.origin, transfer || []);
    };
    let wantOrbit = true;
    let focusTile = null;
    let pendingEdit = null;
    /* The orbit view turned and mirrored to read as the painter's grid
     * (`xw-camera` `painter`), and whether an entry plays the map's arrival
     * (`xw-arrival`): off, the preview enters quietly. */
    let matchPainter = true;
    let arrival = false;
    /* Whether the mode seat was opened by the workbench (`xw-mode`). */
    let previewMode = false;
    const modeOpen = () => {
      const rt = api.runtime();
      try { return !!(rt && JSON.parse(rt.play_pack_modes_json()).open); } catch (e) { return false; }
    };

    let editBackdrop = null;
    /* When the author last dragged or turned the wheel in the picture. */
    let moved = 0;
    /* Display frames to leave undrawn (viewReady). */
    let rest = 0;
    /* The rebuild under way (`rebuild`), or null. */
    let building = null;

    function viewReady() {
      const v = api.view();
      if (!v) return null;
      v.editorOverlayOn = true;
      v.maxOrbitHalf = 16000;
      /* Draw at the size the frame shows, not the play page's 960 x 720:
       * the picture is a panel in the editor, and the fill is the cost. */
      if (!v._xwSized && !v.psxRender) {
        v._xwSized = true;
        sizeCanvas(v);
        /* The workbench's view switch resizes the frame (a dock, a split
         * column, the whole view): follow it, a moment after it settles. */
        let t = null;
        window.addEventListener('resize', () => {
          clearTimeout(t);
          t = setTimeout(() => sizeCanvas(v), 150);
        });
      }
      if (!v._xwClearHooked) {
        /* The editor's backdrop, under the editor camera only: Test play and
         * fights draw the scene's own clear. */
        v._xwClearHooked = true;
        const sceneClear = v._applySceneClear;
        v._applySceneClear = function (rt) {
          if (editBackdrop && this.editorNoPlayer) { this.renderer.clearColor = editBackdrop; return undefined; }
          return sceneClear.call(this, rt);
        };
      }
      if (!v._xwFrameHooked) {
        /* Frame cost: the CPU time of each `_frame`, averaged over a second,
         * and the display rate. */
        v._xwFrameHooked = true;
        const inner = v._frame;
        let acc = 0, n = 0, worst = 0, last = performance.now(), seat = '';
        for (const type of ['pointermove', 'pointerdown', 'wheel']) {
          window.addEventListener(type, (e) => { if (type !== 'pointermove' || e.buttons) moved = performance.now(); }, { capture: true, passive: true });
        }
        v._frame = function (skipDraw) {
          /* The frame shares the workbench's main thread (a same-origin
           * frame runs on its parent's), so a frame that cost more than a
           * display frame buys idle frames after it while the picture
           * stands: the editor keeps answering on a heavy map. The sim clock is wall time
           * (`play_drain_sim_steps`), so the world keeps its speed. */
          if (building && building.held) return undefined;
          if (rest > 0 && !skipDraw) { rest--; return undefined; }
          const t = performance.now();
          this.renderer.easyView = !!this.editorNoPlayer;
          const out = inner.call(this, skipDraw);
          const d = performance.now() - t;
          /* The keys move the camera too, inside the frame. */
          const c = this.cam;
          const at = [c.yaw, c.pitch, c.centerX, c.centerY, c.centerZ, c.halfWidth].join();
          if (at !== seat) { seat = at; moved = t; }
          /* Every display frame while the camera turns or an object is
           * dragged, whatever one costs: a frame left out then is what the
           * author sees. Else at most every other (30 fps on a 60 Hz screen):
           * an editor's preview, not the game. */
          rest = t - moved < 250 ? 0 : Math.max(1, Math.min(3, Math.floor(d / 16)));
          /* A still picture leaves the thread to the rebuild. */
          if (building && t - moved >= 250) rest = 8;
          acc += d; n++; if (d > worst) worst = d;
          if (t - last >= 1000) {
            /* A mode the workbench started that the player left (Start):
             * the editor's volumes come back. */
            if (previewMode && !modeOpen()) { previewMode = false; this.editorOverlayOn = true; }
            post({ type: 'xw-stats', frameMs: acc / Math.max(n, 1), worstMs: worst, fps: n * 1000 / (t - last) });
            acc = 0; n = 0; worst = 0; last = t;
          }
          return out;
        };
      }
      /* The map editor's layer (play-view-editor-gizmos.js): its pointer
       * handlers go on first, so an edit drag is not also a camera turn. */
      if (typeof v.attachEditorEditing === 'function') {
        v.attachEditorEditing(post);
        if (pendingEdit) { v.setEditorEdit(pendingEdit); pendingEdit = null; }
      }
      return v;
    }

    /* The canvas resolution: the size the frame shows it at, the frame's
     * own shape, up to 1600 wide (the workbench's view fills its window), so
     * the fill is what is seen. */
    function sizeCanvas(v) {
      if (v.psxRender) return;
      for (const c of [v.canvas, v.menuOverlay].filter(Boolean)) {
        const cw = Math.max(1, c.clientWidth || 640), ch = Math.max(1, c.clientHeight || cw * 3 / 4);
        const k = Math.min(1, 1600 / cw);
        const w = Math.max(320, Math.round(cw * k)), hgt = Math.max(120, Math.round(ch * k));
        if (c.width === w && c.height === hgt) continue;
        c.width = w;
        c.height = hgt;
      }
    }

    function applyCamera(v) {
      setPreload(!wantOrbit);
      v.debugCamera = wantOrbit;
      /* The orbit camera is the editor's: no lead on the map and no key
       * reaching the pad (play-view-editor-gizmos.js takes the mouse and
       * keys). The field camera is Test play, a cutscene, a fight or a mode:
       * the party is there and the game's own input drives it. */
      v.editorNoPlayer = wantOrbit;
      /* The game's own screen text (a quest toast, a place name) belongs to
       * Test play, not to the picture being edited. */
      if (v.menuOverlay) v.menuOverlay.style.visibility = wantOrbit ? 'hidden' : '';
      if (!wantOrbit) {
        // Test play is the first time the preview may sound.
        if (!v.editorAudio) { v.editorAudio = true; if (typeof v._enableAudio === 'function') v._enableAudio(); }
        if (v._edTop && typeof v.editorTopDown === 'function') v.editorTopDown(false);
        try { v.canvas.focus({ preventScroll: true }); } catch (_) { /* no focus */ }
      }
      if (typeof v.syncEditorHud === 'function') v.syncEditorHud();
      /* Match painter: the orbit sits on the map's high-Z side
       * (`focusEditorTile`, yaw pi) and the canvas is mirrored, so screen
       * right is +X and the painter's row 0 is the far edge at the top. The
       * mirror is the canvas's (CSS), so the renderer's own winding parity
       * is untouched; picking and panning read it back (`mirrorView`). */
      if (v.matchPainter !== matchPainter) {
        if (v.matchPainter !== undefined) v.cam.yaw += Math.PI;
        v.matchPainter = matchPainter;
      }
      v.mirrorView = wantOrbit && matchPainter;
      v.canvas.style.transform = v.mirrorView ? 'scaleX(-1)' : '';
      if (wantOrbit) {
        if (focusTile) v.focusEditorTile(focusTile[0], focusTile[1]);
        else if (!v.editorFocus) v.focusEditorTile();
      }
    }

    /* The maps next door are prepared for a walk through an exit, on this
     * thread, which is the editor's too: only while the author walks. */
    let preloadOn = null;
    let preloadRt = null;
    function setPreload(on) {
      const rt = api.runtime();
      if (!rt || typeof rt.expansion_set_preload !== 'function' || (preloadOn === on && preloadRt === rt)) return;
      rt.expansion_set_preload(on);
      preloadOn = on;
      preloadRt = rt;
    }

    function setQuiet() {
      const rt = api.runtime();
      if (rt && typeof rt.expansion_set_quiet_arrivals === 'function') rt.expansion_set_quiet_arrivals(!arrival);
    }

    function enter(map, spawn) {
      const t0 = performance.now();
      setQuiet();
      setPreload(!wantOrbit);
      api.enterMap(map, spawn || '');
      return entered(map, t0);
    }

    /* Map `map` is in: frame it for the editor. Returns the entry's time. */
    function entered(map, t0) {
      if (packId(api.runtime()).map !== map) throw new Error(`map ${map} did not enter`);
      const v = viewReady();
      if (v) {
        /* A new map: frame it whole, not the last map's focus. */
        v.editorFocus = null;
        focusTile = null;
        v.refreshEditorOverlay();
        applyCamera(v);
      }
      return Math.round(performance.now() - t0);
    }

    /* An object-only edit from the workbench, applied to the running map:
     *  - a prop's draw is found by where it stands now (its placed draw at
     *    `from`, world x / z) and moved to `to`, turned by `turn` degrees and
     *    raised by `dy` (the floor's change between the two tiles, up); the
     *    engine's copy (`expansion_place_prop`: its closed tile in the
     *    collision grid, its standable top, its light) takes `tile`,
     *    `offset` and `yaw`;
     *  - an NPC goes through `expansion_place_npc` (its anchor and heading);
     *  - a spawn through `expansion_place_spawn`, a lamp through
     *    `expansion_place_lamp` (the light is read every frame).
     * A prop with no single plain placed draw at `from` (a tilted or a
     * script-moved one, two draws on one spot) or an object the engine
     * refuses answers `ok: false`, and the workbench rebuilds instead. The
     * props are matched before anything moves. `collision` is false when
     * the bundle cannot move a prop's engine copy (an older wasm). */
    /* The engine's collision reading of the map just built or moved
     * (`blocked`, play-view-editor-overlay.js), for the painter's
     * Collision marks. */
    function postCollision(v) {
      const ov = v && v._editorMap;
      if (!ov || !Array.isArray(ov.blocked)) return;
      post({ type: 'xw-collision', map: ov.map, width: ov.width, height: ov.height, blocked: ov.blocked, walls: ov.walls });
    }

    function moveInPlace(rt, v, m) {
      if (!rt || !v || !v.staticDraws) return { ok: false, why: 'no map' };
      const picks = [];
      const own = typeof rt.expansion_move_prop_draw === 'function';
      for (const p of m.props || []) {
        const at = own && Number.isInteger(p.i) ? rt.expansion_prop_placement(p.i) : -1;
        const hits = v.staticDraws.filter((d) => d.placeIdx !== undefined && (at < 0 || d.placeIdx === at)
          && Math.abs(d.baseX - p.from[0]) <= 2 && Math.abs(d.baseZ - p.from[1]) <= 2);
        /* An animated prop's model is the engine's, composed each frame from
         * the placement moved below; a model the page baked is not. */
        const baked = hits.length === 1 && (hits[0].liveModel ? at < 0 || !!hits[0].bakedModel : !!hits[0].model);
        if (hits.length !== 1 || baked) return { ok: false, why: `prop at ${p.from} has ${hits.length} draw(s)` };
        picks.push([hits[0], p]);
      }
      const has = (f) => typeof rt[f] === 'function';
      if ((m.npcs || []).length && !has('expansion_place_npc')) return { ok: false, why: 'no in-place NPC move in this bundle' };
      if (((m.spawns || []).length && !has('expansion_place_spawn')) || ((m.lamps || []).length && !has('expansion_place_lamp'))) return { ok: false, why: 'no in-place spawn / lamp move in this bundle' };
      const collision = has('expansion_place_prop');
      for (const [d, p] of picks) {
        const dx = p.to[0] - p.from[0], dz = p.to[1] - p.from[1];
        /* The engine's own draw goes first, from where its definition still
         * has the prop, and says how far the floor rose under it. */
        const rise = own && p.tile ? rt.expansion_move_prop_draw(p.i, p.tile[0], p.tile[1], (p.offset && p.offset[0]) || 0, (p.offset && p.offset[2]) || 0, p.yaw || 0) : undefined;
        const dy = rise == null ? p.dy : rise;
        d.x += dx; d.z += dz; d.baseX += dx; d.baseZ += dz;
        if (dy) { d.y += dy; if (d.baseY !== undefined) d.baseY += dy; }
        if (p.turn) d.rotY -= p.turn * Math.PI / 180;
        if (collision && p.tile && !rt.expansion_place_prop(p.i, p.tile[0], p.tile[1], (p.offset && p.offset[0]) || 0, (p.offset && p.offset[2]) || 0, p.yaw || 0)) {
          return { ok: false, why: `prop ${p.i} refused`, partial: true };
        }
      }
      for (const nv of m.npcs || []) {
        if (!rt.expansion_place_npc(nv.n, nv.tile[0], nv.tile[1], nv.facing || 0)) return { ok: false, why: `npc ${nv.n} refused`, partial: true };
      }
      for (const s of m.spawns || []) {
        if (!rt.expansion_place_spawn(s.n, s.tile[0], s.tile[1], s.facing || 0)) return { ok: false, why: `spawn ${s.n} refused`, partial: true };
      }
      for (const l of m.lamps || []) {
        const o = l.offset || [0, 96, 0];
        if (!rt.expansion_place_lamp(l.n, l.tile[0], l.tile[1], o[0] || 0, o[1] || 0, o[2] || 0)) return { ok: false, why: `lamp ${l.n} refused`, partial: true };
      }
      if (typeof v.refreshEditorOverlay === 'function') { v.refreshEditorOverlay(); postCollision(v); }
      return { ok: true, collision, props: picks.length, npcs: (m.npcs || []).length, spawns: (m.spawns || []).length, lamps: (m.lamps || []).length };
    }

    /* The messages that came while a map was opening, in order. */
    let waiting = null;

    /* Another map of the pack, in slices: the editor answers while it opens
     * and says how far it is (`xw-progress`). The frame takes no input
     * meanwhile - its picture is still the last map's - and what the
     * workbench sends waits its turn. */
    async function open(m, t0) {
      waiting = [];
      document.documentElement.inert = true;
      const r = { ok: false, errors: [], reentered: false };
      try {
        /* The status line of the last build has to be painted first. */
        post({ type: 'xw-progress', map: m.map, what: 'pack', done: 0, total: 0 });
        await new Promise((go) => setTimeout(go, 0));
        for (const _ of window.LegaiaUtil.readPackSlices(api.runtime(), m.bytes, false, () => 10)) await turn();
        const info = api.loadPack(m.bytes, `${m.id || 'pack'}.lxpack`) || {};
        r.ok = !!info.ok;
        r.errors = info.errors || [];
        if (r.ok) {
          setQuiet();
          setPreload(!wantOrbit);
          await api.openMap(m.map, m.spawn || '', (what, done, total) => post({ type: 'xw-progress', map: m.map, what, done, total }));
          entered(m.map, t0);
          r.map = m.map;
          r.reentered = true;
        }
      } catch (e) {
        r.ok = false;
        r.errors = [String(e && e.message ? e.message : e)];
      }
      document.documentElement.inert = false;
      loaded(r, t0);
      takeWaiting();
    }

    function takeWaiting() {
      const later = waiting || [];
      waiting = null;
      for (const l of later) {
        /* One of them may open another map, or start a rebuild. */
        if (waiting) hear(l); else take(l);
      }
    }

    /* The next turn of the event loop: input and the display's frames get
     * theirs in between. */
    const turns = new MessageChannel();
    let turnTaken = null;
    turns.port1.onmessage = () => { const go = turnTaken; turnTaken = null; if (go) go(); };
    const turn = () => new Promise((go) => { turnTaken = go; turns.port2.postMessage(0); });

    /* The running map built again from the edited pack, in slices
     * (`PlayView.reloadExpansionSlices`): the old map stays up, and the
     * camera on it answers, until the new one is ready to take its place. */
    async function rebuild(m, t0) {
      const v = api.view(), from = `${m.id || 'pack'}.lxpack`;
      const own = { held: false, next: null, moves: [] };
      building = own;
      const slice = () => (performance.now() - moved < 250 ? 8 : 20);
      let r;
      try {
        const steps = v.reloadExpansionSlices(m.bytes, m.checked, slice);
        for (;;) {
          const { value, done } = steps.next();
          if (done) { r = value; break; }
          if (value && !own.held) { own.held = true; waiting = []; }
          await turn();
        }
        r = reloaded(r, m.bytes, from, t0);
      } catch (e) {
        r = { ok: false, reentered: false, errors: [String(e && e.message ? e.message : e)] };
        api.status(`${from} was not reloaded: ${r.errors[0]}`, true);
      }
      building = null;
      rest = 0;
      loaded(r, t0);
      if (own.next) take(own.next);
      /* What was moved since stands on the old map only. */
      for (const mv of own.moves) take(mv);
      if (own.held) takeWaiting();
    }

    /* A build went in, or was refused: show it and tell the workbench. */
    function loaded(r, t0) {
      const v = viewReady();
      if (v) {
        v.refreshEditorOverlay();
        postCollision(v);
        if (r.ok && typeof v.editorRebuilt === 'function') v.editorRebuilt();
        applyCamera(v);
      }
      post({
        type: 'xw-loaded', ok: !!r.ok, busy: !!r.busy, map: r.map || null, reentered: !!r.reentered,
        errors: r.errors || [], engineMs: r.ms != null ? r.ms : null,
        ms: Math.round(performance.now() - t0),
      });
    }

    window.addEventListener('message', (ev) => {
      if (ev.origin !== location.origin || ev.source !== parentWin) return;
      hear(ev.data || {});
    });

    function hear(m) {
      if (!waiting) { take(m); return; }
      /* A build holds every edit before it. */
      if (m.type === 'xw-load' || m.type === 'xw-reload') {
        waiting = waiting.filter((w) => !/^xw-(load|reload|move)$/.test(w.type));
      }
      waiting.push(m);
    }

    function take(m) {
      const rt = api.runtime();
      const v = api.view();
      if (building && (m.type === 'xw-load' || m.type === 'xw-reload')) {
        /* A build holds every edit before it. */
        building.next = m;
        building.moves = [];
        return;
      }
      if (m.type === 'xw-load' || m.type === 'xw-reload') {
        if (!rt) { post({ type: 'xw-loaded', ok: false, errors: ['the preview has no disc yet'] }); return; }
        const t0 = performance.now();
        const cur = packId(rt);
        /* A mode the workbench started is the preview's own session, not
         * anybody's game: leave it, so the build is not held up by it. */
        if (previewMode) {
          previewMode = false;
          if (modeOpen()) rt.play_pack_mode_exit();
          if (v) v.editorOverlayOn = true;
        }
        let r;
        /* A first load, or the workbench moved to another map: activate and
         * enter it. Otherwise the same map hot-reloads where the player is. */
        if (cur.id && v && m.map && cur.map !== m.map && api.openMap && typeof rt.play_load_prepare_map === 'function') {
          open(m, t0);
          return;
        }
        if (m.type === 'xw-load' || !cur.id || !v || (m.map && cur.map !== m.map)) {
          const info = api.loadPack(m.bytes, `${m.id || 'pack'}.lxpack`) || {};
          r = { ok: !!info.ok, errors: info.errors || [], reentered: false };
          if (r.ok && m.map) {
            try { r.enterMs = enter(m.map, m.spawn); r.map = m.map; r.reentered = true; }
            catch (e) { r.ok = false; r.errors = [String(e && e.message ? e.message : e)]; }
          }
        } else {
          /* The binder the workbench opened is the preview's own screen:
           * close it rather than wait for it. */
          try {
            if (typeof rt.play_cards_json === 'function' && JSON.parse(rt.play_cards_json()).open) rt.play_cards_close();
          } catch (e) { /* no card screen */ }
          if (typeof rt.stage_expansion_reload === 'function' && typeof v.reloadExpansionSlices === 'function') {
            rebuild(m, t0);
            return;
          }
          r = reload(m.bytes, `${m.id || 'pack'}.lxpack`);
        }
        loaded(r, t0);
      } else if (m.type === 'xw-move') {
        /* Object-only edit: move the drawn props and the NPCs where they
         * stand, without rebuilding the map (moveInPlace). */
        const out = moveInPlace(rt, v, m);
        /* A rebuild sent before it is under way: seen now where the old map
         * can show it, and made again, and answered, on the new one. */
        if (building) { building.moves.push(m); return; }
        post(Object.assign({ type: 'xw-moved', seq: m.seq }, out));
      } else if (m.type === 'xw-edit') {
        if (v && typeof v.setEditorEdit === 'function') v.setEditorEdit(m);
        else pendingEdit = Object.assign(pendingEdit || {}, m);
      } else if (m.type === 'xw-backdrop') {
        editBackdrop = m.color;
      } else if (m.type === 'xw-ghost') {
        if (v && typeof v.setEditorGhost === 'function') v.setEditorGhost(m);
      } else if (m.type === 'xw-overlay') {
        if (v) v.setEditorOverlay(m);
      } else if (m.type === 'xw-arrival') {
        arrival = !!m.on;
        setQuiet();
      } else if (m.type === 'xw-camera') {
        wantOrbit = m.mode !== 'player';
        if (m.painter !== undefined) matchPainter = !!m.painter;
        if (m.focus !== undefined) focusTile = m.focus;
        if (v) {
          if (m.focus === null) v.editorFocus = null;
          applyCamera(v);
          if (m.top !== undefined && wantOrbit && typeof v.editorTopDown === 'function') v.editorTopDown(!!m.top);
        }
      } else if (m.type === 'xw-seat') {
        if (rt && m.tile && typeof rt.expansion_seat_player === 'function') {
          rt.expansion_seat_player(m.tile[0], m.tile[1]);
        }
      } else if (m.type === 'xw-cutscene') {
        const ok = !!(rt && typeof rt.expansion_preview_cutscene === 'function' && rt.expansion_preview_cutscene(m.id));
        if (ok && v) { wantOrbit = false; applyCamera(v); }
        post({ type: 'xw-action', what: 'cutscene', id: m.id, ok });
      } else if (m.type === 'xw-mode') {
        /* A pack mode instance, as the play page's own mode list enters it. */
        let why = 'this page build has no game modes';
        if (rt && typeof rt.play_pack_mode_enter === 'function') why = rt.play_pack_mode_enter(m.id);
        /* The mode's own picture: the editor's volumes stand down. */
        if (!why) { previewMode = true; if (v) { v.editorOverlayOn = false; wantOrbit = false; applyCamera(v); } }
        post({ type: 'xw-action', what: 'mode', id: m.id, ok: !why, why });
      } else if (m.type === 'xw-fight') {
        const ok = !!(rt && typeof rt.expansion_preview_fight === 'function' && rt.expansion_preview_fight(m.kind, m.id));
        if (ok && v) { wantOrbit = false; applyCamera(v); }
        post({ type: 'xw-action', what: 'fight', id: m.id, ok });
      } else if (m.type === 'xw-cards') {
        const n = rt && typeof rt.expansion_preview_cards === 'function' ? rt.expansion_preview_cards() : -1;
        post({ type: 'xw-action', what: 'cards', ok: n >= 0, added: n });
      } else if (m.type === 'xw-run') {
        /* The workbench hides the preview off the Maps and Cutscenes tabs:
         * stop the loop there rather than draw into a hidden frame. */
        if (v) { if (m.on) v.start(); else v.stop(); }
      }
    }

    return {
      reload,
      /* play.html calls this once the disc is up. */
      ready() { post({ type: 'xw-ready' }); },
    };
  }

  window.LegaiaExpansionLive = { attach, CHANNEL };
})();
