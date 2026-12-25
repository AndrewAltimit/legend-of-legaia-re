/* play-kept-game.js - the play page's copy of the running game against a
 * closed tab.
 *
 * A phone's browser drops a background tab without asking, and a crash or a
 * closed window ends a game anywhere. The desktop and the Android app keep
 * the running game in `interrupted.lgsf` for the launcher to offer again;
 * this is the page's twin. The copy is taken by the engine
 * (`play_interrupted_copy`, empty in a fight or a scripted scene, where the
 * last one stands) every twenty seconds and when the tab is hidden, and goes
 * into this browser's storage beside the saves. The title card offers it the
 * next time.
 *
 * Only a game the player started or loaded is kept: a scene from the picker
 * is not one. Leaving for the title by choice forgets the copy. Another game
 * started over an unanswered one moves that one to the saves list first.
 * When an ironman run's party falls, the copies of that run go, here and in
 * the saves list, as its card saves do.
 *
 * Global API (`window.LegaiaKeptGame`):
 *   install({ el, runtime, describe, resume }) -> {
 *     offer(on)    the title card is up (or no longer): show the offer when
 *                  a copy is stored
 *     begin()      the running game is one to keep
 *     pause()      it no longer is (a picked scene, a minigame link)
 *     forget()     the player left the running game by choice
 *     latest()     the running game's last copy, `{ bytes, ago }`, or null:
 *                  what a rebuilt engine goes on from
 *   }
 *   `runtime()` answers the engine or null, `describe(bytes)` the copy's
 *   `{ place, scene, party, money, run }`, `resume(bytes, landed)` lands it
 *   and calls `landed()` once its game runs.
 *
 * Classic script. Requires legaia-saves.js first. */
(function () {
  'use strict';

  /* Outside the saves index: written every twenty seconds, it must not
   * re-draw the saves bar. */
  const KEY = 'legaia.saves.v1.interrupted';
  const EVERY_MS = 20000;
  const ASIDE = 'Interrupted game';

  function read() {
    try {
      const kept = JSON.parse(localStorage.getItem(KEY) || 'null');
      return kept && kept.data ? kept : null;
    } catch (e) { return null; }
  }

  function clear() {
    try { localStorage.removeItem(KEY); } catch (e) { /* blocked */ }
  }

  function install({ el, runtime, describe, resume }) {
    let keeping = false;
    /* The stored copy is of the game running here, not one from before. */
    let ours = false;
    let offering = false;

    const hide = () => { el.hidden = true; el.textContent = ''; };

    /* Move the copy of an earlier game to the saves list, so that this one
     * does not write over it. False when the browser had no room for it. */
    const setAside = () => {
      const kept = read();
      if (!kept) return true;
      const id = LegaiaSaves.putSession({
        kind: 'lgsf', name: ASIDE, scene: kept.scene, location: kept.place,
        party: kept.party, money: kept.money,
      }, LegaiaSaves.b64decode(kept.data));
      return !!id;
    };

    /* The ironman run whose party fell last: gone from here too, before the
     * title comes up, so that closing the tab does not bring it back. */
    let erased = '';
    const eraseFallen = (rt) => {
      let run = '';
      try { run = rt.play_fallen_run(); } catch (e) { return; }
      if (!run || run === erased) return;
      const isOfRun = (bytes) => {
        try { return describe(bytes).run === run; } catch (e) { return false; }
      };
      const kept = read();
      if (kept && isOfRun(LegaiaSaves.b64decode(kept.data))) clear();
      for (const s of LegaiaSaves.listSessions()) {
        if (s.kind !== 'lgsf' || s.name !== ASIDE) continue;
        const stored = LegaiaSaves.getSession(s.id);
        if (stored && isOfRun(stored.bytes)) LegaiaSaves.deleteSession(s.id);
      }
      erased = run;
    };

    const take = () => {
      const rt = runtime();
      if (rt) eraseFallen(rt);
      if (!keeping || !rt || typeof rt.play_interrupted_copy !== 'function') return;
      let bytes;
      /* A trapped engine keeps the last copy. */
      try { bytes = rt.play_interrupted_copy(); } catch (e) { return; }
      if (!bytes.length) return;
      if (!ours && !setAside()) return;
      ours = true;
      const kept = Object.assign({}, describe(bytes), { updated: Date.now(), data: LegaiaSaves.b64encode(bytes) });
      try { localStorage.setItem(KEY, JSON.stringify(kept)); } catch (e) { /* full: the last one stands */ }
    };

    setInterval(() => { if (!document.hidden) take(); }, EVERY_MS);
    document.addEventListener('visibilitychange', () => { if (document.hidden) take(); });
    window.addEventListener('pagehide', take);

    const button = (text, title, onClick) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.textContent = text;
      b.title = title;
      b.addEventListener('click', onClick);
      return b;
    };

    return {
      offer(on) {
        if (on === offering) return;
        offering = on;
        const kept = on ? read() : null;
        if (!kept) { hide(); return; }
        el.textContent = '';
        const text = document.createElement('span');
        const when = new Date(kept.updated).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' });
        text.textContent = `Your last game was interrupted${kept.place ? ` at ${kept.place}` : ''} (${when}).`;
        el.append(text,
          button('Continue it', 'Go on from the last copy this browser kept of it', () => {
            hide();
            /* Still the only copy of that game until it runs again. */
            resume(LegaiaSaves.b64decode(kept.data), () => { ours = true; });
          }),
          button('Discard', 'Delete the kept copy. Saves on the memory card are not touched.', () => {
            clear();
            hide();
          }));
        el.hidden = false;
      },
      begin() { keeping = true; },
      pause() { keeping = false; },
      forget() {
        keeping = false;
        const rt = runtime();
        if (rt) eraseFallen(rt);
        if (ours) clear();
        ours = false;
      },
      latest() {
        const kept = keeping && ours ? read() : null;
        if (!kept) return null;
        const s = Math.max(1, Math.round((Date.now() - kept.updated) / 1000));
        return { bytes: LegaiaSaves.b64decode(kept.data), ago: s < 5 ? 'a few seconds' : s < 90 ? `${s} seconds` : `${Math.round(s / 60)} minutes` };
      },
    };
  }

  window.LegaiaKeptGame = { install, KEY, EVERY_MS };
})();
