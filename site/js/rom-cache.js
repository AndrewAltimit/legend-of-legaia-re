/* rom-cache.js - shared IndexedDB-backed cache for the user-supplied
 * Legend of Legaia disc image (.bin Mode2/2352 or PROT.DAT).
 *
 * Several interactive pages (viewer, world-overview, monsters, audio) ask
 * the user to pick a disc image and then read it into the WASM build.
 * Re-picking the file on every navigation or reload is tedious, so the
 * picked Blob is stashed in IndexedDB - the only browser store that
 * comfortably holds a hundreds-of-MB disc - under a single shared key.
 * All pages read the same slot, so one pick serves the whole site and no
 * Sony bytes ever leave the machine (IndexedDB is same-origin local).
 *
 * Global API (`window.RomCache`):
 *   put(file)        -> Promise<void>                cache a picked File/Blob
 *   get()            -> Promise<{name,size,blob}|null>
 *   meta()           -> Promise<{name,size,savedAt}|null>   (no blob handle)
 *   clear()          -> Promise<void>
 *   whenStored()     -> Promise<void>   the puts this page has started are over
 *   resolve(input)   -> Promise<source|null>          picked file, else cache
 *   attach(input,opts) wire a file <input> to the cache (see below)
 *   problem(source)  -> Promise<string>  why the file is no disc of the game,
 *                       '' when it looks like one (`disc_image_problem`)
 *
 * A committed put() or clear() fires `legaia-disc-cache` on `window`, with
 * `detail` = the new {name,size,savedAt} or null. The top-bar disc chip
 * (layout.js) reads the cache once at page load, so without the event a
 * disc picked through a page's own input left it saying no disc was in.
 *
 * A `source` is shaped `{ name, size, arrayBuffer() }` so existing
 * handlers that do `f.name / f.size / await f.arrayBuffer()` work
 * unchanged whether the bytes came from a fresh pick or the cache.
 *
 * attach(input, { onLoad, autoLoad, check, uncached, onRefused }):
 *   - on `change`, asks what the file is, caches it, then calls onLoad(file).
 *     A file that is no disc of the game goes no further: the disc in the
 *     cache stays, and a line under the input says what is wrong (or
 *     `onRefused(file, problem)` does). `uncached`, a RegExp on the file name,
 *     passes a page's other files to onLoad without making them the site's disc.
 *     A cached file is asked too, and one that fails leaves the cache.
 *   - `check: false` is for a page whose onLoad does the asking (the play
 *     page): the pick is cached once onLoad has taken it.
 *   - on init, if a disc is already cached, renders a small chip next to
 *     the input ("Auto-loaded cached disc: NAME (SIZE)  [Forget]") and,
 *     unless autoLoad === false, calls onLoad(cachedSource) so the page
 *     renders with zero clicks. With autoLoad:false the chip still shows
 *     (so a button-driven loader can pull the disc via resolve()).
 *   - an onLoad whose promise resolves to `{ rejected: true }` found the file is
 *     no disc it can use: it leaves the cache, so the next visit does not fail
 *     on it again with nothing picked. The disc that was in before it is put back.
 *
 * One disc, one delivery. `attach` has two mouths - the cached-disc auto-load
 * and the input's own `change` - and they are not exclusive: a returning
 * visitor whose disc is already cached, who then picks that same file anyway,
 * used to get BOTH. Every page rebuilds its whole engine per delivery, so the
 * second one lands on top of whatever the first one started. On the play page
 * that is fatal and looks like a page bug rather than a double load: the title
 * card comes up, then a few seconds later the status snaps back to "Pick a
 * boot mode" over a dead canvas, because the second `LegaiaRuntime` replaced
 * the one the live title session was running on. So deliveries are keyed by
 * (name, size) and sequenced: the same disc is never handed over twice, and a
 * genuinely different disc waits for the delivery in flight so the newer one
 * is the one that wins.
 */
(function () {
  'use strict';

  var DB_NAME = 'legaia-rom-cache';
  var STORE = 'disc';
  var KEY = 'current';

  var hasIdb = typeof indexedDB !== 'undefined';

  function openDb() {
    return new Promise(function (resolve, reject) {
      var req = indexedDB.open(DB_NAME, 1);
      req.onupgradeneeded = function () {
        var db = req.result;
        if (!db.objectStoreNames.contains(STORE)) db.createObjectStore(STORE);
      };
      req.onsuccess = function () { resolve(req.result); };
      req.onerror = function () { reject(req.error); };
    });
  }

  /* Run `fn(store)` inside a transaction and resolve with the request's
   * result once the transaction commits. */
  function tx(db, mode, fn) {
    return new Promise(function (resolve, reject) {
      var t = db.transaction(STORE, mode);
      var req = fn(t.objectStore(STORE));
      var out;
      if (req) req.onsuccess = function () { out = req.result; };
      t.oncomplete = function () { resolve(out); };
      t.onerror = function () { reject(t.error); };
      t.onabort = function () { reject(t.error); };
    });
  }

  function announce(detail) {
    try {
      window.dispatchEvent(new CustomEvent('legaia-disc-cache', { detail: detail }));
    } catch (e) { /* no CustomEvent: the chip catches up on the next load */ }
  }

  /* The puts under way. A disc is hundreds of megabytes: a page opened in a
   * frame straight after the pick would find the cache still empty. */
  var storing = Promise.resolve();
  function whenStored() { return storing; }

  function put(file) {
    if (!hasIdb) return Promise.resolve();
    var done = write(file);
    storing = Promise.all([storing, done]).then(function () {}, function () {});
    return done;
  }

  function write(file) {
    var rec = {
      name: file.name || 'disc.bin',
      size: file.size,
      type: file.type || '',
      savedAt: Date.now(),
      blob: file, // a File is a Blob; structured-cloneable into IndexedDB
    };
    return openDb().then(function (db) {
      return tx(db, 'readwrite', function (s) { return s.put(rec, KEY); })
        .finally(function () { db.close(); });
    }).then(function () {
      announce({ name: rec.name, size: rec.size, savedAt: rec.savedAt });
    });
  }

  function getRecord() {
    if (!hasIdb) return Promise.resolve(null);
    return openDb().then(function (db) {
      return tx(db, 'readonly', function (s) { return s.get(KEY); })
        .finally(function () { db.close(); });
    });
  }

  function get() {
    return getRecord().then(function (rec) {
      if (!rec || !rec.blob) return null;
      return { name: rec.name, size: rec.size, blob: rec.blob };
    });
  }

  function meta() {
    return getRecord().then(function (rec) {
      if (!rec) return null;
      return { name: rec.name, size: rec.size, savedAt: rec.savedAt };
    });
  }

  function clear() {
    if (!hasIdb) return Promise.resolve();
    return openDb().then(function (db) {
      return tx(db, 'readwrite', function (s) { return s.delete(KEY); })
        .finally(function () { db.close(); });
    }).then(function () { announce(null); });
  }

  /* Wrap a cache record's Blob as a File-shaped source. */
  function sourceFromRecord(rec) {
    return {
      name: rec.name,
      size: rec.size,
      blob: rec.blob,
      arrayBuffer: function () { return rec.blob.arrayBuffer(); },
    };
  }

  /* Best available disc for a button-driven loader: a freshly-picked
   * file wins; otherwise fall back to the cached disc. */
  function resolve(input) {
    if (input && input.files && input.files[0]) return Promise.resolve(input.files[0]);
    return get().then(function (rec) { return rec ? sourceFromRecord(rec) : null; });
  }

  /* What is wrong with a picked file, by its first sectors and its length.
   * A module that will not load gives no verdict: the page's own reader says. */
  function problem(src) {
    var blob = src instanceof Blob ? src : src && src.blob;
    if (!(blob instanceof Blob) || !window.LegaiaWasm) return Promise.resolve('');
    return window.LegaiaWasm.load().then(function (mod) {
      if (typeof mod.disc_image_problem !== 'function') return '';
      return blob.slice(0, mod.disc_problem_head_len()).arrayBuffer().then(function (head) {
        return mod.disc_image_problem(src.name || '', new Uint8Array(head), blob.size);
      });
    }).catch(function (e) {
      console.warn('RomCache: could not check the file -', e);
      return '';
    });
  }

  // ---------------- UI chip ----------------

  function ensureStyle() {
    if (document.getElementById('rom-cache-style')) return;
    var s = document.createElement('style');
    s.id = 'rom-cache-style';
    s.textContent = [
      '.rom-cache-chip{display:inline-flex;align-items:center;gap:.5rem;margin:.5rem 0;',
      'padding:.35rem .65rem;border:1px solid var(--border,#334);border-radius:6px;',
      'background:rgba(110,200,150,.08);font-family:var(--font-mono,monospace);',
      'font-size:.8rem;color:var(--text-muted,#9aa);max-width:100%;}',
      '.rom-cache-chip .rom-cache-name{color:var(--text,#dde);font-weight:600;',
      'overflow:hidden;text-overflow:ellipsis;white-space:nowrap;max-width:18rem;}',
      '.rom-cache-chip .rom-cache-dot{flex:0 0 auto;width:.5rem;height:.5rem;',
      'border-radius:50%;background:#5b8;}',
      '.rom-cache-chip button{cursor:pointer;border:1px solid var(--border,#334);',
      'background:transparent;color:inherit;border-radius:4px;padding:.1rem .5rem;',
      'font:inherit;flex:0 0 auto;white-space:nowrap;}',
      '.rom-cache-note{margin:.5rem 0;font-size:.9rem;color:var(--text-muted,#9aa);}',
      '.rom-cache-note.is-bad{color:#d84b4b;}',
      '.rom-cache-chip button:hover{background:rgba(200,90,90,.18);color:#fff;}',
    ].join('');
    document.head.appendChild(s);
  }

  function makeChip(input) {
    ensureStyle();
    var chip = document.createElement('div');
    chip.className = 'rom-cache-chip';
    chip.style.display = 'none';
    var anchor = (input.closest && input.closest('.file-input-group')) || input;
    anchor.insertAdjacentElement('afterend', chip);
    return chip;
  }

  function fmtSize(n) { return (n / 1024 / 1024).toFixed(1) + ' MB'; }

  function renderChip(chip, rec, auto, onForget) {
    chip.textContent = '';
    chip.style.display = 'inline-flex';

    var dot = document.createElement('span');
    dot.className = 'rom-cache-dot';
    chip.appendChild(dot);

    var label = document.createElement('span');
    label.appendChild(document.createTextNode(
      auto ? 'Auto-loaded cached disc: ' : 'Cached disc ready: '));
    var name = document.createElement('span');
    name.className = 'rom-cache-name';
    name.textContent = rec.name;
    label.appendChild(name);
    label.appendChild(document.createTextNode(' (' + fmtSize(rec.size) + ')'));
    chip.appendChild(label);

    var forget = document.createElement('button');
    forget.type = 'button';
    forget.textContent = 'Forget';
    forget.title = 'Remove the cached disc from this browser';
    forget.addEventListener('click', function () {
      clear().catch(function () {}).then(function () {
        chip.style.display = 'none';
        if (onForget) onForget();
      });
    });
    chip.appendChild(forget);
  }

  function attach(input, opts) {
    if (!input) return;
    opts = opts || {};
    var onLoad = opts.onLoad || function () {};
    var autoLoad = opts.autoLoad !== false;
    var checks = opts.check !== false;
    var chip = makeChip(input);
    var note = null;

    /* Which disc has been handed to `onLoad`, and the delivery still running.
     * See the header note: without these, the auto-load and the pick both
     * fire and the loser of the race overwrites the winner's engine. */
    var delivered = null;
    var inFlight = null;

    function keyOf(src) { return (src.name || '') + '\u0000' + src.size; }

    /* `taken(rejected)` runs once `onLoad` has finished with the disc. */
    function deliver(src, taken) {
      var key = keyOf(src);
      taken = taken || function () {};
      if (key === delivered) { taken(false); return; }   /* same disc - the page already has it */
      var before = delivered;
      delivered = key;
      /* A different disc while one is still loading: let the running delivery
       * finish first, so "last picked wins" is true rather than "last to
       * finish wins". */
      var start = function () {
        var r;
        try {
          r = onLoad(src);
        } catch (e) {
          console.warn('RomCache: load handler threw -', e);
          if (delivered === key) delivered = null;   /* let a retry through */
          taken(false);
          return;
        }
        if (!r || typeof r.then !== 'function') { taken(false); return; }
        inFlight = r;
        r.then(function (v) {
          var rejected = !!(v && v.rejected);
          if (inFlight === r) inFlight = null;
          /* `emptied`: the page let go of the disc before it as well. */
          if (rejected && delivered === key) delivered = v.emptied ? null : before;
          taken(rejected);
        }, function () {
          if (inFlight === r) inFlight = null;
          if (delivered === key) delivered = null;
          taken(false);
        });
      };
      if (inFlight) inFlight.then(start, start);
      else start();
    }

    /* Optional identity panel (js/disc-info.js). Fires on BOTH mouths -
     * unlike deliver() it is not gated on autoLoad, because reading the few
     * sectors the panel needs is cheap even when the page itself waits for a
     * button press. DiscInfo dedupes by (name, size) internally. */
    function notifyInfo(src) {
      if (window.DiscInfo) {
        try { window.DiscInfo.onDisc(src, input); } catch (e) {
          console.warn('RomCache: disc-info hook threw -', e);
        }
      }
    }

    /* Forget empties the input too: a browser fires no `change` for the file
     * the input already holds, so re-picking the same disc after Forget would
     * otherwise neither cache it nor update the top-bar chip. */
    function forgotten() { try { input.value = ''; } catch (e) { /* read-only */ } }

    function say(text, bad) {
      if (!note) {
        note = document.createElement('p');
        note.className = 'rom-cache-note';
        note.setAttribute('role', 'alert');
        chip.insertAdjacentElement('beforebegin', note);
      }
      note.textContent = text;
      note.classList.toggle('is-bad', !!bad);
      note.hidden = !text;
    }

    function refuse(src, why) {
      forgotten();
      if (opts.onRefused) { say(''); opts.onRefused(src, why); return; }
      say((src.name || 'That file') + " can't be used. " + why
        + (delivered ? ' The disc you had loaded is still in.' : ''), true);
    }

    function store(f) {
      return put(f).then(function () {
        renderChip(chip, { name: f.name, size: f.size }, false, forgotten);
      }).catch(function (e) {
        console.warn('RomCache: could not cache disc -', e);
      });
    }

    /* The page refused the disc it was handed: put back what was in before.
     * `caching` is the put of the refused file, or null when it had none. */
    function putBack(caching, before) {
      Promise.resolve(caching).then(function () {
        if (!caching && before && before.blob) return undefined;
        return before && before.blob ? store(sourceOfRecord(before)) : clear();
      }).catch(function () {}).then(function () {
        forgotten();
        if (window.DiscInfo && window.DiscInfo.clearFor) window.DiscInfo.clearFor(input);
        if (before && before.blob) notifyInfo(sourceFromRecord(before));
        else chip.style.display = 'none';
      });
    }
    /* A record back in the form it was picked in: `put` reads a File. */
    function sourceOfRecord(rec) {
      return rec.blob instanceof File && rec.blob.name === rec.name
        ? rec.blob : new File([rec.blob], rec.name, { type: rec.type || '' });
    }

    /* The last file picked: a slower check of an earlier one is dropped. */
    var picks = 0;
    input.addEventListener('change', function () {
      var f = input.files && input.files[0];
      if (!f) return;
      var mine = ++picks;
      if (opts.uncached && opts.uncached.test(f.name)) { say(''); deliver(f); return; }
      if (!checks) {
        notifyInfo(f);
        var had = hasIdb ? getRecord().catch(function () { return null; }) : Promise.resolve(null);
        had.then(function (before) {
          deliver(f, function (rejected) {
            if (rejected) putBack(null, before);
            else if (mine === picks) store(f);
          });
        });
        return;
      }
      say('Checking ' + f.name + '…');
      problem(f).then(function (why) {
        if (mine !== picks) return;
        if (why) { refuse(f, why); return; }
        say('');
        var had = hasIdb ? getRecord().catch(function () { return null; }) : Promise.resolve(null);
        had.then(function (before) {
          var caching = store(f);
          notifyInfo(f);
          deliver(f, function (rejected) { if (rejected) putBack(caching, before); });
        });
      });
    });

    if (!hasIdb) return;
    get().then(function (rec) {
      if (!rec || !rec.blob || picks) return;
      var src = sourceFromRecord(rec);
      return (checks ? problem(src) : Promise.resolve('')).then(function (why) {
        if (picks) return;
        if (why) { return clear().then(function () { refuse(src, why); }); }
        renderChip(chip, rec, autoLoad, forgotten);
        notifyInfo(src);
        if (autoLoad) deliver(src, function (rejected) { if (rejected) putBack(null, null); });
      });
    }).catch(function (e) {
      console.warn('RomCache: cache read failed -', e);
    });
  }

  window.RomCache = {
    put: put,
    get: get,
    meta: meta,
    clear: clear,
    whenStored: whenStored,
    resolve: resolve,
    problem: problem,
    attach: attach,
  };
})();
