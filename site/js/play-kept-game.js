/* play-kept-game.js - the play page's copies of its running games against a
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
 * started over an unanswered one moves that one to the saves list.
 *
 * Every running game has a copy of its own, since the page can be open in
 * two tabs at once. A tab holds a Web Lock on its game's copy for as long as
 * it lives, so a title offers, and a new game sets aside, only the copies no
 * tab is playing. Where the browser has no Web Locks (a page served over
 * plain http) a running tab's copy is offered too; the tab that finds its
 * copy taken over goes on under a new one, so neither game is lost.
 *
 * When an ironman run's party falls, every copy of that run goes, here and
 * in the saves list, as its card saves do. The run's name stays on a list of
 * fallen runs, so that a second tab with the same run cannot write it back:
 * that tab's game ends too.
 *
 * Global API (`window.LegaiaKeptGame`):
 *   install({ el, runtime, describe, resume, fell }) -> {
 *     offer(on)    the title card is up (or no longer): show the offer while
 *                  a copy is stored that no tab plays
 *     begin()      the running game is one to keep
 *     pause()      it no longer is (a picked scene, a minigame link)
 *     forget()     the player left the running game by choice
 *     latest()     the running game's last copy, `{ bytes, ago }`, or null:
 *                  what a rebuilt engine goes on from
 *   }
 *   `runtime()` answers the engine or null, `describe(bytes)` the copy's
 *   `{ place, scene, party, money, run }`. `resume(bytes, landed)` lands it
 *   and calls `landed()` once its game runs; it answers false for a copy
 *   that did not load. `fell()` is told that the ironman run played here
 *   ended in another tab. `unkept(when)` is told once that the browser
 *   refused to store a copy; `when` is the time of the one it still has.
 *
 * Classic script. Requires legaia-saves.js first. */
(function () {
  'use strict';

  /* Outside the saves index: written every twenty seconds, it must not
   * re-draw the saves bar. A copy is stored under `KEY.<id>`; one under the
   * bare key is from before each game had its own. */
  const KEY = 'legaia.saves.v1.interrupted';
  const FALLEN_KEY = 'legaia.saves.v1.fallen';
  const EVERY_MS = 20000;
  const OFFER_MS = 2000;
  const ASIDE = 'Interrupted game';
  const FALLEN_KEPT = 64;

  const keyOf = (id) => (id ? `${KEY}.${id}` : KEY);
  const newId = () => Date.now().toString(36) + Math.random().toString(36).slice(2, 10);

  function parse(raw) {
    try {
      const kept = JSON.parse(raw || 'null');
      return kept && kept.data ? kept : null;
    } catch (e) { return null; }
  }

  function read(id) {
    try { return parse(localStorage.getItem(keyOf(id))); } catch (e) { return null; }
  }

  function write(id, kept) {
    try { localStorage.setItem(keyOf(id), JSON.stringify(kept)); return true; } catch (e) { return false; }
  }

  function clear(id) {
    try { localStorage.removeItem(keyOf(id)); } catch (e) { /* blocked */ }
  }

  /* Every stored copy, `{ id, kept }`, the newest first. */
  function copies() {
    const out = [];
    try {
      for (let i = 0; i < localStorage.length; i++) {
        const key = localStorage.key(i);
        if (key !== KEY && !key.startsWith(`${KEY}.`)) continue;
        const id = key.slice(KEY.length + 1);
        const kept = read(id);
        if (kept) out.push({ id, kept });
      }
    } catch (e) { /* storage blocked: nothing kept */ }
    return out.sort((a, b) => (b.kept.updated || 0) - (a.kept.updated || 0));
  }

  function fallenRuns() {
    try {
      const runs = JSON.parse(localStorage.getItem(FALLEN_KEY) || '[]');
      return Array.isArray(runs) ? runs : [];
    } catch (e) { return []; }
  }

  /* ---------------- which copies a tab is playing ---------------- */

  const LOCK = 'legaia-kept-game.';
  const locks = () => (window.navigator && window.navigator.locks) || null;

  /* Hold copy `id` for this tab. `got` answers whether no other tab has it;
   * the browser lets go when the tab ends, however it ends. `release()`
   * resolves once it is let go. */
  function holdCopy(id) {
    let release = () => {};
    let gone = Promise.resolve();
    const got = new Promise((answer) => {
      if (!locks()) { answer(true); return; }
      const held = new Promise((done) => { release = done; });
      gone = locks().request(LOCK + id, { ifAvailable: true }, (lock) => {
        answer(!!lock);
        return lock ? held : undefined;
      }).catch(() => answer(true));
    });
    return { id, got, release: () => { release(); return gone; } };
  }

  async function playedCopies() {
    if (!locks()) return new Set();
    try {
      const { held } = await locks().query();
      return new Set(held.filter((l) => l.name.startsWith(LOCK)).map((l) => l.name.slice(LOCK.length)));
    } catch (e) { return new Set(); }
  }

  function install({ el, runtime, describe, resume, fell, unkept }) {
    const tab = newId();
    let keeping = false;
    /* This tab's hold on a copy, and whether that copy is of the game that
     * runs here: not yet, while a continued one has still to land. */
    let hold = null;
    let mine = false;
    /* The ironman run played here, by its last copy. */
    let run = '';
    let settled = false;
    /* The browser turned the last write down. */
    let refused = false;
    let offering = false;
    let offerTimer = 0;
    let offered = '';

    const hide = () => { el.hidden = true; el.textContent = ''; offered = ''; };

    const letGo = () => {
      if (hold) hold.release();
      hold = null;
      mine = false;
      run = '';
      settled = false;
    };

    const isOfRun = (bytes, name) => {
      try { return describe(bytes).run === name; } catch (e) { return false; }
    };
    const runOf = (kept) => {
      if (kept.run !== undefined) return kept.run;
      try { return describe(LegaiaSaves.b64decode(kept.data)).run || ''; } catch (e) { return ''; }
    };

    /* The copies no tab is playing. One of a fallen run goes at once. */
    const waiting = async () => {
      const played = await playedCopies();
      const fallen = fallenRuns();
      return copies().filter(({ id, kept }) => {
        if (played.has(id) || (hold && hold.id === id)) return false;
        const of = runOf(kept);
        if (!of || !fallen.includes(of)) return true;
        clear(id);
        return false;
      });
    };

    /* Another game runs here now: move the unanswered copies to the saves
     * list. One the browser has no room for stays where it is. */
    const setAside = async () => {
      for (const { id, kept } of await waiting()) {
        const stored = LegaiaSaves.putSession({
          kind: 'lgsf', name: ASIDE, scene: kept.scene, location: kept.place,
          party: kept.party, money: kept.money,
        }, LegaiaSaves.b64decode(kept.data));
        if (stored) clear(id);
      }
    };

    /* The ironman run whose party fell last: gone from here too, before the
     * title comes up, so that closing the tab does not bring it back. */
    let erased = '';
    const eraseFallen = (rt) => {
      let name = '';
      try { name = rt.play_fallen_run(); } catch (e) { return; }
      if (!name || name === erased) return;
      erased = name;
      keeping = false;
      run = '';
      const runs = fallenRuns().filter((r) => r !== name).concat(name).slice(-FALLEN_KEPT);
      try { localStorage.setItem(FALLEN_KEY, JSON.stringify(runs)); } catch (e) { /* full: the copies still go */ }
      for (const { id, kept } of copies()) {
        if (isOfRun(LegaiaSaves.b64decode(kept.data), name)) clear(id);
      }
      for (const s of LegaiaSaves.listSessions()) {
        if (s.kind !== 'lgsf' || s.name !== ASIDE) continue;
        const stored = LegaiaSaves.getSession(s.id);
        if (stored && isOfRun(stored.bytes, name)) LegaiaSaves.deleteSession(s.id);
      }
    };

    /* The run played here fell in another tab: it is over here too. */
    const endedElsewhere = () => {
      if (!keeping || !run || !fallenRuns().includes(run)) return false;
      keeping = false;
      if (hold && mine) clear(hold.id);
      letGo();
      if (fell) fell();
      return true;
    };

    const take = () => {
      const rt = runtime();
      if (rt) eraseFallen(rt);
      if (!keeping || !rt || typeof rt.play_interrupted_copy !== 'function') return;
      if (endedElsewhere()) return;
      let bytes;
      /* A trapped engine keeps the last copy. */
      try { bytes = rt.play_interrupted_copy(); } catch (e) { return; }
      if (!bytes.length) return;
      const about = describe(bytes);
      run = about.run || '';
      if (endedElsewhere()) return;
      const stored = hold && read(hold.id);
      /* Another tab went on from this copy: it is that game's now. */
      if (!hold || !mine || (stored && stored.tab !== tab)) {
        if (hold) hold.release();
        hold = holdCopy(newId());
        mine = true;
      }
      const kept = Object.assign({}, about, { updated: Date.now(), tab, data: LegaiaSaves.b64encode(bytes) });
      if (!write(hold.id, kept)) {
        /* Full or blocked: the last one stands, and the player is told once. */
        const before = read(hold.id);
        if (!refused && unkept) unkept(before && before.updated);
        refused = true;
        return;
      }
      refused = false;
      if (!settled) {
        settled = true;
        setAside();
      }
    };

    setInterval(() => { if (!document.hidden) take(); }, EVERY_MS);
    /* A fall is acted on at once: the tab can be closed on the defeat. */
    setInterval(() => { const rt = runtime(); if (rt) eraseFallen(rt); }, 500);
    document.addEventListener('visibilitychange', () => { if (document.hidden) take(); });
    window.addEventListener('pagehide', take);
    window.addEventListener('storage', (storageEvent) => {
      const key = storageEvent.key || '';
      if (key === FALLEN_KEY) endedElsewhere();
      if (offering && (key.startsWith(KEY) || key === FALLEN_KEY)) refresh();
    });

    const button = (text, title, onClick) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.textContent = text;
      b.title = title;
      b.addEventListener('click', onClick);
      return b;
    };

    const goOn = async (id) => {
      const taken = holdCopy(id);
      const free = await taken.got;
      const kept = free ? read(id) : null;
      if (!kept) {
        /* Another tab was faster, or it is gone. */
        await taken.release();
        refresh();
        return;
      }
      letGo();
      hold = taken;
      hide();
      /* Still the only copy of that game until it runs again. */
      const ok = resume(LegaiaSaves.b64decode(kept.data), () => {
        if (hold !== taken) return;
        mine = true;
        run = runOf(kept);
        write(id, Object.assign({}, read(id) || kept, { tab }));
      });
      if (ok === false) {
        letGo();
        await taken.release();
        refresh();
      }
    };

    const line = ({ id, kept }) => {
      const row = document.createElement('div');
      const text = document.createElement('span');
      const when = new Date(kept.updated).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' });
      text.textContent = `Your last game was interrupted${kept.place ? ` at ${kept.place}` : ''} (${when}).`;
      row.append(text,
        button('Continue it', 'Continue from the last copy this browser kept', () => goOn(id)),
        button('Discard', 'Delete the kept copy. Saves on the memory card are not touched.', () => {
          clear(id);
          refresh();
        }));
      return row;
    };

    async function refresh() {
      const list = await waiting();
      if (!offering) return;
      const now = JSON.stringify(list.map(({ id, kept }) => [id, kept.updated]));
      if (now === offered) return;
      hide();
      if (!list.length) return;
      offered = now;
      el.append(...list.map(line));
      el.hidden = false;
    }

    return {
      offer(on) {
        if (on === offering) return;
        offering = on;
        clearInterval(offerTimer);
        if (!on) { hide(); return; }
        /* A continued copy that never landed is on offer again. */
        if (hold && !mine) letGo();
        refresh();
        /* A tab that closes tells nobody. */
        offerTimer = setInterval(refresh, OFFER_MS);
      },
      begin() {
        keeping = true;
        if (hold && !mine) letGo();
        settled = false;
      },
      pause() { keeping = false; },
      forget() {
        keeping = false;
        const rt = runtime();
        if (rt) eraseFallen(rt);
        if (hold && mine) {
          const stored = read(hold.id);
          if (stored && stored.tab === tab) clear(hold.id);
        }
        letGo();
      },
      latest() {
        const kept = keeping && mine ? read(hold.id) : null;
        if (!kept) return null;
        const s = Math.max(1, Math.round((Date.now() - kept.updated) / 1000));
        return { bytes: LegaiaSaves.b64decode(kept.data), ago: s < 5 ? 'a few seconds' : s < 90 ? `${s} seconds` : `${Math.round(s / 60)} minutes` };
      },
    };
  }

  window.LegaiaKeptGame = { install, KEY, FALLEN_KEY, EVERY_MS };
})();
