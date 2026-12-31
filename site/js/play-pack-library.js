/* play-pack-library.js - the "installed packs" list: expansion packs kept in
 * this browser, any number of them on at once, in the player's order.
 *
 * Storage (a per-viewer convenience; every access is wrapped and the page
 * works without it): IndexedDB database `legaia-expansion`, store `packs` -
 * the same database and store as the workbench's hand-off slot (key `play`),
 * so neither side has to bump the schema version. Library keys:
 *
 *   `lib:<id>`  { id, name, version, authors, description, requires,
 *                 conflicts, bytes, cover, installedAt }   (`bytes` the
 *                 .lxpack, `cover` PNG bytes or null; `requires` /
 *                 `conflicts` the manifest's entries, `id` or `id@range`)
 *   `active`    the id of the pack last enabled here. Nothing loads it
 *               on its own: every visit starts with no pack (the game as
 *               it shipped) until the player presses a row's Enable, so
 *               the rows show the engine's loaded pack as "on", never
 *               this key
 *
 * The page never trusts the stored copy: every load goes back through the
 * engine (`load_expansion`), which re-runs the import gates and the
 * validator. Metadata for a new install comes from
 * `LegaiaRuntime.expansion_bundle_info` / `expansion_bundle_cover`, which
 * read the bundle through the same gates without activating it.
 *
 * Each row runs the format's dependency check against the rest of the
 * library (`LegaiaRuntime.expansion_library_check`, over
 * `manifest::check_dependencies`): an unmet `requires` (missing, or the
 * wrong version) and a `conflicts` entry naming an installed pack - the
 * active one called out - show under the pack. The engine plays one pack at
 * a time (docs/formats/expansion-pack.md#one-active-pack), so a met
 * requirement is listed but not loaded beside it.
 *
 * Built-in packs (BUILTIN): the packs the site itself serves - the sample pack -
 * listed whether or not anything is installed. The site serves the pack
 * tree (`packs/<id>.json`, written by site/_gen.py from packs/<id>/ on
 * every site build, so it is never older than the page) and the engine
 * bundles it (`LegaiaRuntime.expansion_bundle_from_files`, the writer
 * `asset expansion bundle` uses for the release archive). A built-in is
 * never copied into the library: `active` names it by id and every load
 * fetches the site's current tree. An installed pack with the same id hides
 * the built-in row. The tree holds disc coordinates and the pack's own art
 * and audio, no disc bytes (the validator's no-disc-bytes rule refuses
 * anything else).
 *
 * A row's Enable adds the pack to the set that is on and loads the set into
 * the engine: its maps and custom game modes join the page's Scenes list and
 * New Game plays with it; a row's Disable takes it out again, and the
 * card's Disable turns every pack off. Several packs play as one set
 * (`LegaiaRuntime.expansion_set_check` / `expansion_set_bundle`, over
 * `legaia_expansion_format::stack`, the native window's repeated
 * `--expansion`): the set loads in `requires` order, ties in the order the
 * rows' Up / Down buttons give, and a set whose packs define the same thing
 * is refused with each clash named, the running set left as it was. The set
 * is this visit's only, like a single pack: every visit starts with none.
 *
 * Classic script: `window.LegaiaPackLibrary` = { list, get, put, remove,
 * active, setActive, recordFor, attach, BUILTIN }. The workbench calls `put` /
 * `recordFor` for "Add to library"; the play page calls `attach(api)` once:
 *   runtime()           the live LegaiaRuntime (or null)
 *   load(bytes, from, setLabel)  load + activate a pack (a set: `setLabel` names
 *                       each member with its version); the engine's info JSON
 *   status(text, bad)   the page's expansion status line
 *   mount               the element the list renders into
 */
(function () {
  'use strict';

  const DB = 'legaia-expansion';
  const STORE = 'packs';
  const PREFIX = 'lib:';
  const ACTIVE = 'active';

  /* The packs the site serves itself. */
  const BUILTIN = [{
    id: 'sample',
    name: 'Sample Expansion Pack',
    by: 'built in',
    blurb: 'The tower that rose where the Mist died: a climb from level 60 to 99, new quests, bosses and game modes.',
    tree: 'packs/sample.json',
  }];
  const builtin = (id) => BUILTIN.find((b) => b.id === id) || null;

  function tx(mode, fn) {
    return new Promise((resolve) => {
      let req;
      try { req = indexedDB.open(DB, 1); } catch (e) { resolve(null); return; }
      req.onupgradeneeded = () => {
        try { req.result.createObjectStore(STORE); } catch (e) { /* exists */ }
      };
      req.onerror = () => resolve(null);
      req.onsuccess = () => {
        try {
          const t = req.result.transaction(STORE, mode);
          const r = fn(t.objectStore(STORE));
          let out = null;
          if (r) r.onsuccess = () => { out = r.result; };
          t.oncomplete = () => resolve(out);
          t.onerror = () => resolve(null);
          t.onabort = () => resolve(null);
        } catch (e) {
          resolve(null);
        }
      };
    });
  }

  /* Every installed pack, newest install first. */
  async function list() {
    const keys = (await tx('readonly', (s) => s.getAllKeys())) || [];
    const out = [];
    for (const k of keys) {
      if (typeof k !== 'string' || !k.startsWith(PREFIX)) continue;
      const rec = await tx('readonly', (s) => s.get(k));
      if (rec && rec.id) out.push(rec);
    }
    out.sort((a, b) => (b.installedAt || 0) - (a.installedAt || 0));
    return out;
  }

  const get = (id) => tx('readonly', (s) => s.get(PREFIX + id));
  const put = (rec) => tx('readwrite', (s) => s.put(rec, PREFIX + rec.id));
  /* Built-in ids the site has renamed (the sample pack was `rebirth`): a
   * stored `active` choice or a `?lib=` hand-off naming the old id opens
   * the built-in under its current id, unless a pack is installed under
   * the old one. */
  const RENAMED = { rebirth: 'sample' };
  async function currentId(id) {
    if (typeof id !== 'string' || !RENAMED[id] || (await get(id))) return id;
    return RENAMED[id];
  }
  const active = async () => currentId(await tx('readonly', (s) => s.get(ACTIVE)));
  const setActive = (id) => tx('readwrite', (s) => (id ? s.put(id, ACTIVE) : s.delete(ACTIVE)));
  async function remove(id) {
    await tx('readwrite', (s) => s.delete(PREFIX + id));
    if ((await active()) === id) await setActive(null);
  }

  /* A library record from `.lxpack` bytes and the engine's reading of them
   * (`expansion_bundle_info`'s summary). */
  function recordFor(bytes, summary, cover) {
    return {
      id: summary.id,
      name: summary.name || summary.id,
      version: summary.version || '',
      authors: summary.authors || [],
      description: summary.description || '',
      requires: Array.isArray(summary.requires) ? summary.requires.slice() : [],
      conflicts: Array.isArray(summary.conflicts) ? summary.conflicts.slice() : [],
      party: summary.party || null,
      bytes,
      cover: cover && cover.length ? cover : null,
      installedAt: Date.now(),
    };
  }

  // --- The play page's list ------------------------------------------------------

  function el(tag, attrs, ...kids) {
    const e = document.createElement(tag);
    for (const [k, v] of Object.entries(attrs || {})) {
      if (k === 'onclick') e.addEventListener('click', v);
      else if (k === 'class') e.className = v;
      else e.setAttribute(k, v);
    }
    for (const k of kids) if (k != null) e.append(k);
    return e;
  }

  function attach(api) {
    const mount = api.mount;
    let urls = [];
    /* The ids on, in the player's order (this visit only), and the engine's
     * report on them: `{ ok, order, errors, warnings }`, null with fewer
     * than two. */
    let enabled = [];
    let setReport = null;
    /* The last set refused for a clash by target (two packs changing the
     * same game data under different ids): its report's `clashes`, kept so
     * the rows can name them until the next load. */
    let refusedClashes = [];
    /* Bytes installed this visit, for a browser that keeps no storage. */
    const memBytes = {};

    /* The `.lxpack` bytes of an installed or built-in pack. */
    async function bytesOf(id) {
      if (memBytes[id]) return memBytes[id];
      const rec = await get(id);
      if (rec && rec.bytes) return rec.bytes instanceof Uint8Array ? rec.bytes : new Uint8Array(rec.bytes);
      const b = builtin(id);
      return b ? builtinBytes(b) : null;
    }

    /* Load `ids` (in the player's order) as the set that is on: one pack as
     * it is, several composed into one. Refused, the running set stays and
     * the status line names each clash. Returns whether it loaded. */
    async function loadSet(ids, from, had) {
      const rt = api.runtime();
      const Ctor = rt && rt.constructor;
      if (!ids.length) return false;
      const parts = [];
      const names = [];
      const labels = [];
      for (const id of ids) {
        let b = null;
        try { b = (had && had[id]) || await bytesOf(id); } catch (e) { b = null; }
        if (!b) { api.status(`${id} is no longer stored in this browser.`, true); return false; }
        parts.push(b);
        const rec = (await get(id)) || builtin(id);
        names.push((rec && rec.name) || id);
        labels.push(rec && rec.version ? `${rec.name || id} ${rec.version}` : ((rec && rec.name) || id));
      }
      let bytes = parts[0];
      setReport = null;
      if (parts.length > 1) {
        if (!Ctor || typeof Ctor.expansion_set_check !== 'function') {
          api.status('This build of the engine plays one pack at a time.', true);
          return false;
        }
        try { setReport = JSON.parse(Ctor.expansion_set_check(parts)); } catch (e) { setReport = null; }
        if (!setReport || !setReport.ok) {
          refusedClashes = (setReport && setReport.clashes) || [];
          /* A refused clash by its packs' names, as the rows word it; the
           * report's own line names them by id. Any other error as given. */
          const nameOf = (pid) => names[ids.indexOf(pid)] || pid;
          const refused = refusedClashes.filter((c) => c.outcome === 'refused');
          const clashLines = refused.map((c) => `${nameOf(c.earlier)} and ${nameOf(c.later)} both change ${c.target}`);
          const other = ((setReport && setReport.errors) || ['the packs could not be read'])
            .filter((e) => !refused.length || !/ both change /.test(e));
          const errs = clashLines.concat(other);
          api.status(`These packs cannot play together: ${errs.slice(0, 3).join('; ')}. The packs that were on stay on.`, true);
          return false;
        }
        bytes = Ctor.expansion_set_bundle(parts);
      }
      /* A party pack re-installs the disc as it loads: the one party that
       * applies is the last carrier's in load order. Say so first when it
       * changes the party the disc runs with. */
      const order = setReport && setReport.order ? setReport.order : ids;
      let party = null;
      for (const id of order) {
        const i = ids.indexOf(id);
        if (i >= 0 && !(await read(parts[i]))) return false;
        const sum = i >= 0 ? inspect(parts[i]) : null;
        if (sum && sum.ok && sum.summary.party) party = sum.summary.party;
      }
      let installed = null;
      try { installed = rt && typeof rt.installed_party_json === 'function' ? JSON.parse(rt.installed_party_json()) : null; } catch (e) { installed = null; }
      const line = (p) => (p && p.line) || 'the original party';
      /* Back to the original party (a party pack left the set) re-installs
       * the disc as well. */
      if ((party || installed) && line(party) !== line(installed)
        && !window.confirm(party
          ? `${line(party)}: this loads the disc again with that party and ends the game in progress (export a save first to keep it). Load it?`
          /* The question the card's Disable asks when the last pack goes. */
          : 'Put the original party back? The disc loads again and the game in progress ends (export a save first to keep it).')) {
        api.status('Not loaded: the party would have changed.');
        return false;
      }
      /* A set's status line names each member with its own version (the
       * composed manifest carries the first member's). */
      const info = await api.load(bytes, from || names.join(' + '), parts.length > 1 ? labels.join(' + ') : null);
      const ok = !!(info && info.ok);
      if (ok) {
        refusedClashes = [];
        enabled = ids.slice();
        await setActive(ids[0]);
        if (setReport && setReport.warnings && setReport.warnings.length) {
          api.status(`On, loading in the order ${setReport.order.join(', ')}. Overrides: ${setReport.warnings.slice(0, 3).join('; ')}.`);
        }
      }
      return ok;
    }

    /* Have the engine read `bytes` in slices, so that what asks for them next
     * finds them read. False when another pack, or none, was asked for
     * meanwhile. */
    const read = async (bytes) => !api.read || api.read(bytes);

    /* One after another: a button pressed while a pack is still loading works
     * on the set that load leaves. */
    let last = Promise.resolve();
    const inTurn = (f) => (...a) => { last = last.then(() => f(...a), () => f(...a)); return last; };

    /* Read `bytes` through the engine's import gates: the summary, or the
     * refusal worded for the player. */
    function inspect(bytes) {
      const rt = api.runtime();
      if (!rt || typeof rt.expansion_bundle_info !== 'function') {
        return { ok: false, error: { kind: 'no_engine', message: 'load the disc first' } };
      }
      try { return JSON.parse(rt.expansion_bundle_info(bytes)); } catch (e) {
        return { ok: false, error: { kind: 'corrupt', message: String(e && e.message ? e.message : e) } };
      }
    }

    function cover(bytes) {
      const rt = api.runtime();
      try { return rt && rt.expansion_bundle_cover ? rt.expansion_bundle_cover(bytes) : null; } catch (e) { return null; }
    }

    /* A record installed before the library kept `requires` / `conflicts`:
     * read them off its bytes once (and store them). */
    async function backfill(p) {
      if (Array.isArray(p.requires) && Array.isArray(p.conflicts) && p.party !== undefined) return p;
      const info = p.bytes ? inspect(p.bytes instanceof Uint8Array ? p.bytes : new Uint8Array(p.bytes)) : null;
      if (!info || !info.ok) return p;
      p.requires = info.summary.requires || [];
      p.conflicts = info.summary.conflicts || [];
      p.party = info.summary.party || null;
      await put(p);
      return p;
    }

    /* The versions of the built-in packs, read off the tree the site serves
     * (its pack.toml), so a pack that requires one finds it installed. */
    const builtinVersions = {};
    async function learnBuiltinVersions() {
      for (const b of BUILTIN) {
        if (builtinVersions[b.id]) continue;
        try {
          const res = await fetch(new URL(b.tree, document.baseURI).href);
          const doc = res.ok ? await res.json() : null;
          const toml = doc && (doc.files || []).find((f) => f.path === 'pack.toml');
          const m = toml && toml.text && toml.text.match(/^version\s*=\s*"([^"]+)"/m);
          if (m) builtinVersions[b.id] = m[1];
        } catch (e) { /* the dependency line stays as it is */ }
      }
    }

    /* The dependency report per pack id, `{}` before the engine is up. */
    function check(packs, on) {
      const rt = api.runtime();
      if (!rt || typeof rt.expansion_library_check !== 'function') return {};
      const rows = packs.map((p) => ({ id: p.id, version: p.version || '', requires: p.requires || [], conflicts: p.conflicts || [] }));
      for (const b of BUILTIN) {
        if (builtinVersions[b.id] && !rows.some((r) => r.id === b.id)) {
          rows.push({ id: b.id, version: builtinVersions[b.id], requires: [], conflicts: [] });
        }
      }
      const lib = {
        active: on || null,
        packs: rows,
      };
      try { return JSON.parse(rt.expansion_library_check(JSON.stringify(lib))); } catch (e) { return {}; }
    }

    /* One line per problem, worded for a player. */
    function depLines(rep, byId, id) {
      const out = [];
      for (const pr of (rep && rep.problems) || []) {
        const id = String(pr.dep).split('@')[0];
        const name = byId[id] ? byId[id].name : id;
        if (pr.kind === 'missing') {
          out.push({ bad: true, text: `Needs ${pr.dep}: not installed in this browser.` });
        } else if (pr.kind === 'wrong_version') {
          out.push({ bad: true, text: `Needs ${pr.dep}: ${name} ${pr.installed} is installed.` });
        } else if (pr.kind === 'conflict') {
          out.push({ bad: !!pr.active, warn: !pr.active, text: pr.active
            ? `Conflicts with ${name} ${pr.installed}, the active pack.`
            : `Conflicts with ${name} ${pr.installed} (installed).` });
        }
      }
      for (const u of (rep && rep.uses) || []) {
        const id = String(u.dep).split('@')[0];
        const name = byId[id] ? byId[id].name : id;
        out.push({ text: enabled.includes(id)
          ? `Builds on ${name} ${u.installed}, which loads before it.`
          : `Builds on ${name} ${u.installed}: turn it on too, or this pack cannot be loaded.` });
      }
      /* Clashes by target: the set refused last, or the overrides the set
       * that is on plays with. */
      const clashes = refusedClashes.length ? refusedClashes : ((setReport && setReport.clashes) || []);
      for (const c of clashes) {
        if (c.earlier !== id && c.later !== id) continue;
        const mine = c.later === id;
        const other = mine ? c.earlier : c.later;
        const name = byId[other] ? byId[other].name : other;
        const entry = mine ? c.later_entry : c.earlier_entry;
        if (c.outcome === 'refused') {
          out.push({ bad: true, text: `Clashes with ${name}: both change ${c.target} (here: ${entry}). Turn one off.` });
        } else if (c.outcome === 'later_wins') {
          out.push({ warn: !mine, text: mine
            ? `Replaces ${name}'s ${c.target}.`
            : `${name} replaces this pack's ${c.target}.` });
        } else {
          out.push({ warn: true, text: `${name} also changes ${c.target}; both are kept.` });
        }
      }
      return out;
    }

    /* A built-in pack's `.lxpack` bytes: the site's tree, bundled by the
     * engine. Fetched again on every load (the browser's cache decides
     * whether that costs a request). */
    async function builtinBytes(b) {
      const rt = api.runtime();
      const Ctor = rt && rt.constructor;
      if (!Ctor || typeof Ctor.expansion_bundle_from_files !== 'function') {
        throw new Error('this build of the engine cannot open built-in packs');
      }
      const res = await fetch(new URL(b.tree, document.baseURI).href, { cache: 'no-cache' });
      if (!res.ok) throw new Error(`could not fetch ${b.tree} (${res.status})`);
      const doc = await res.json();
      const enc = new TextEncoder();
      const paths = [];
      const data = [];
      for (const f of doc.files || []) {
        paths.push(f.path);
        data.push(f.text != null ? enc.encode(f.text) : Uint8Array.from(atob(f.base64), (c) => c.charCodeAt(0)));
      }
      return Ctor.expansion_bundle_from_files(paths, data);
    }

    /* Play built-in pack `id`: bundle the site's copy and load it. */
    async function playBuiltin(id) {
      const b = builtin(id);
      if (!b) return false;
      api.status(`Opening ${b.name} ...`);
      let bytes = null;
      try { bytes = await builtinBytes(b); } catch (e) {
        api.status(`${b.name} could not be opened: ${e && e.message ? e.message : e}`, true);
        return false;
      }
      const ids = enabled.includes(id) ? enabled.slice() : enabled.concat([id]);
      const ok = await loadSet(ids, ids.length > 1 ? null : b.name, memBytes[id] || await get(id) ? null : { [id]: bytes });
      await render();
      return ok;
    }

    /* A row's Disable: the set without `id` (none left: every pack off). */
    async function disable(id) {
      const rec = await get(id);
      const ids = enabled.filter((x) => x !== id);
      if (!ids.length) {
        if (typeof api.unload === 'function') await api.unload();
        enabled = [];
        setReport = null;
        refusedClashes = [];
        await setActive(null);
      } else if (!(await loadSet(ids))) {
        await render();
        return;
      }
      /* The party a pack gave is in the installed boot files: the page
       * loads the disc again to take it out (the unload asks first; a set
       * that still loads re-installs it through the engine's answer). */
      if (rec && rec.party && rec.party.line) {
        let still = null;
        const rt = api.runtime();
        try { still = rt && typeof rt.installed_party_json === 'function' ? JSON.parse(rt.installed_party_json()) : null; } catch (e) { still = null; }
        api.status(still && still.line === rec.party.line
          ? `${rec.name} is off. Its party (${rec.party.line}) stays until the disc is loaded again.`
          : `${rec.name} is off, and the original party is back: enter the game again.`);
      }
      await render();
    }

    /* A row's Up / Down: move an enabled pack in the player's order. */
    async function move(id, dir) {
      const i = enabled.indexOf(id);
      const j = i + dir;
      if (i < 0 || j < 0 || j >= enabled.length) return;
      const ids = enabled.slice();
      [ids[i], ids[j]] = [ids[j], ids[i]];
      await loadSet(ids);
      await render();
    }

    /* The Up / Down / Disable buttons of an enabled row. */
    function onButtons(id, name) {
      const n = enabled.indexOf(id);
      if (n < 0) return [];
      const out = [];
      if (enabled.length > 1) {
        out.push(el('button', { type: 'button', title: `Load ${name} earlier (a pack another one requires always loads first)`, onclick: () => inTurn(move)(id, -1) }, 'Up'));
        out.push(el('button', { type: 'button', title: `Load ${name} later`, onclick: () => inTurn(move)(id, 1) }, 'Down'));
      }
      out.push(el('button', { type: 'button', title: `Turn ${name} off; the other packs stay on`, onclick: () => inTurn(disable)(id) }, 'Disable'));
      return out;
    }

    /* "on 2 of 3" for an enabled row. */
    const onLabel = (id) => {
      const n = enabled.indexOf(id);
      if (n < 0) return ' - off';
      return enabled.length > 1 ? ` - on, ${n + 1} of ${enabled.length}` : ' - on';
    };

    let lastReport = {};
    async function render() {
      if (!mount) return;
      for (const u of urls) URL.revokeObjectURL(u);
      urls = [];
      const packs = await list();
      const on = loadedId();
      /* The engine dropped the pack some other way (the card's Disable, a
       * rebuilt runtime): the set follows it. */
      if (!on) { enabled = []; setReport = null; } else if (!enabled.length) enabled = [on];
      for (const p of packs) await backfill(p);
      /* A pack requires a built-in: learn its version first. */
      if (packs.some((p) => (p.requires || []).some((r) => BUILTIN.some((b) => String(r).split('@')[0] === b.id)))) {
        await learnBuiltinVersions();
      }
      const byId = {};
      for (const p of packs) byId[p.id] = p;
      lastReport = check(packs, on);
      mount.innerHTML = '';
      if (enabled.length > 1 && setReport && setReport.ok) {
        mount.append(el('div', { class: 'play-lib-set' }, `Load order: ${setReport.order.join(' > ')}`
          + (setReport.warnings && setReport.warnings.length ? ` (${setReport.warnings.length} override(s): ${setReport.warnings.join('; ')})` : '')));
      }
      /* Built-in rows first, unless an installed pack has the same id. */
      for (const b of BUILTIN) {
        if (byId[b.id]) continue;
        const isOn = enabled.includes(b.id);
        mount.append(el('div', { class: 'play-lib-row is-builtin' + (isOn ? ' is-active' : ''), 'data-pack': b.id },
          el('div', { class: 'play-lib-cover is-blank', 'aria-hidden': 'true' }, b.name.replace(/^Legend of Legaia: /, '').slice(0, 1)),
          el('div', { class: 'play-lib-meta', title: b.blurb },
            el('div', { class: 'play-lib-name' }, b.name),
            el('div', { class: 'play-lib-by' }, b.by + onLabel(b.id))),
          el('div', { class: 'play-lib-actions' },
            ...(isOn ? onButtons(b.id, b.name) : [el('button', { type: 'button', title: `Turn on ${b.name} (experimental, incomplete), from this site, together with any packs already on: its maps and custom game modes join the Scenes list and New Game plays with it`, onclick: () => inTurn(playBuiltin)(b.id) }, 'Enable')]))));
      }
      if (!packs.length) {
        mount.append(el('div', { class: 'play-lib-empty' }, 'No packs installed in this browser yet.'));
        return;
      }
      for (const p of packs) {
        let img;
        if (p.cover && p.cover.byteLength) {
          const url = URL.createObjectURL(new Blob([p.cover], { type: 'image/png' }));
          urls.push(url);
          img = el('img', { class: 'play-lib-cover', src: url, alt: '' });
        } else {
          img = el('div', { class: 'play-lib-cover is-blank', 'aria-hidden': 'true' }, (p.name || '?').slice(0, 1));
        }
        const by = p.authors && p.authors.length ? ` by ${p.authors.join(', ')}` : '';
        const isOn = enabled.includes(p.id);
        const row = el('div', { class: 'play-lib-row' + (isOn ? ' is-active' : ''), 'data-pack': p.id },
          img,
          el('div', { class: 'play-lib-meta' },
            el('div', { class: 'play-lib-name' }, p.name, ' ', el('span', { class: 'play-lib-ver' }, p.version)),
            el('div', { class: 'play-lib-by' }, (by ? by.slice(4) : p.id) + onLabel(p.id))),
          el('div', { class: 'play-lib-actions' },
            ...(isOn ? onButtons(p.id, p.name) : [el('button', { type: 'button', title: `Turn on ${p.name} together with any packs already on: its maps and custom game modes join the Scenes list and New Game plays with it`, onclick: () => inTurn(play)(p.id) }, 'Enable')]),
            el('button', { type: 'button', title: `Remove ${p.name} from this browser (your saves keep its progress)`, onclick: () => inTurn(drop)(p.id, p.name) }, 'Remove')));
        const lines = depLines(lastReport[p.id], byId, p.id);
        if (p.party && p.party.line) {
          const dropped = isOn && setReport && (setReport.warnings || []).some((w) => w.startsWith('only one party applies') && w.endsWith(`replaces ${p.id}'s`));
          lines.unshift({ warn: dropped, text: dropped
            ? `${p.party.line} - not applied: a later pack's party is.`
            : `${p.party.line}. Loading it loads the disc again, so the party is there from the start.` });
        }
        if (lines.length) {
          row.append(el('div', { class: 'play-lib-deps' }, ...lines.map((l) =>
            el('div', { class: 'play-lib-dep' + (l.bad ? ' is-bad' : l.warn ? ' is-warn' : '') }, l.text))));
        }
        mount.append(row);
      }
    }

    async function play(id) {
      const rec = await get(id);
      if ((!rec || !rec.bytes) && builtin(id)) return playBuiltin(id);
      if (!rec || !rec.bytes) {
        api.status('That pack is no longer stored in this browser.', true);
        return render();
      }
      const ids = enabled.includes(id) ? enabled.slice() : enabled.concat([id]);
      const ok = await loadSet(ids, ids.length > 1 ? null : `${rec.name} ${rec.version}`);
      if (ok && ids.length === 1) warnDeps(id);
      await render();
      return ok;
    }

    /* After a load: say what the pack's dependency check found, on the
     * status line (the row lists it too). */
    function warnDeps(id) {
      const rep = lastReport[id];
      const bad = rep && (rep.problems || []).filter((p) => p.kind !== 'conflict' || p.active);
      if (bad && bad.length) {
        api.status(`Loaded, but ${bad.map((p) => p.text).join('; ')}. Content it takes from those packs is missing.`, true);
      }
    }

    /* Play installed pack `id` (the workbench's hand-off, `?lib=<id>`). */
    async function loadId(id) {
      return play(await currentId(id));
    }

    /* `End` on the play page: reload the active pack from its library copy
     * in place (`live.reload`, the workbench's hot reload), with the
     * notice the native window shows (`pack_reload_notice`'s wording). */
    let reloadRetry = null;
    async function reloadActive(live, retry) {
      clearTimeout(reloadRetry);
      reloadRetry = null;
      const notice = (t) => { if (typeof window.__playShowNotice === 'function') window.__playShowNotice(t); };
      /* The pack the engine is playing, not the library's choice: with
       * none loaded (a retail New game or Scene picker), End loads none. */
      const id = loadedId();
      let rec = id ? await get(id) : null;
      /* A set reloads composed again from the library's copies. */
      if (id && enabled.length > 1 && live) {
        const Ctor = api.runtime() && api.runtime().constructor;
        try {
          const parts = [];
          for (const x of enabled) parts.push(await bytesOf(x));
          rec = { id, version: 'set', name: enabled.join(' + '), bytes: Ctor.expansion_set_bundle(parts) };
        } catch (e) {
          notice(`Reload pack refused: ${String(e && e.message ? e.message : e)}`.slice(0, 56));
          return false;
        }
      }
      if ((!rec || !rec.bytes) && builtin(id) && live) {
        try {
          rec = { id, version: 'built in', name: builtin(id).name, bytes: await builtinBytes(builtin(id)) };
        } catch (e) { rec = null; }
      }
      if (!rec || !rec.bytes || !live) { notice('Reload pack: no expansion pack is loaded'); return false; }
      const bytes = rec.bytes instanceof Uint8Array ? rec.bytes : new Uint8Array(rec.bytes);
      const r = await live.reload(bytes, `${rec.name} ${rec.version}`);
      if (r && r.ok) {
        notice(`Reload pack: ${rec.id} ${rec.version} (${r.totalMs} ms)`);
      } else if (r && r.busy) {
        /* The notice says it waits, so it does: tried again until the
         * field is back (the window's BUSY_RETRY). */
        if (!retry) notice('Reload pack: waiting for the fight, screen or cutscene to end');
        reloadRetry = setTimeout(() => { reloadActive(live, true); }, 750);
      } else {
        notice(`Reload pack refused: ${((r && r.errors) || []).slice(0, 1).join('')}`.slice(0, 56));
      }
      return !!(r && r.ok);
    }

    async function drop(id, name) {
      if (enabled.includes(id)) await disable(id);
      await remove(id);
      api.status(`Removed ${name} from this browser. A pack still active stays loaded until you unload it or leave the page.`);
      await render();
    }

    /* Install `bytes` (a file the player chose or dropped) and play it. A
     * pack already installed under the same id is replaced: the library
     * holds one version of each pack. */
    async function install(bytes, from) {
      if (!(await read(bytes))) return false;
      const info = inspect(bytes);
      if (!info.ok) {
        api.status(`${from} was not installed: ${info.error.message}`, true);
        return false;
      }
      const s = info.summary;
      const prev = await get(s.id);
      memBytes[s.id] = bytes;
      const ok = await put(recordFor(bytes, s, cover(bytes)));
      if (ok === null && !window.indexedDB) {
        api.status('This browser does not store data for this site, so the pack is loaded but not installed.', true);
      }
      const ids = enabled.includes(s.id) ? enabled.slice() : enabled.concat([s.id]);
      const loaded = { ok: await loadSet(ids, ids.length > 1 ? null : from) };
      if (loaded && loaded.ok) {
        if (prev && prev.version && prev.version !== s.version) {
          api.status(`${s.name} updated ${prev.version} -> ${s.version} and is active. Saves made with ${prev.version} keep what still exists in ${s.version}.`);
        }
      }
      await render();
      return !!(loaded && loaded.ok);
    }

    /* The pack the engine has loaded now (its id), or null. */
    function loadedId() {
      try {
        const rt = api.runtime();
        return rt ? (JSON.parse(rt.expansion_info_json()).pack || {}).id || null : null;
      } catch (e) {
        return null;
      }
    }

    /* The player unloaded the pack: none is active next visit either. */
    async function deactivate() {
      enabled = [];
      setReport = null;
      await setActive(null);
      await render();
    }

    render();
    return { install: inTurn(install), loadId: inTurn(loadId), playBuiltin: inTurn(playBuiltin), reloadActive, deactivate, render };
  }

  window.LegaiaPackLibrary = { list, get, put, remove, active, setActive, recordFor, attach, BUILTIN };
})();
