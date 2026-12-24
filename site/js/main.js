/* main.js - site interactions: scroll-spy, copy buttons, search.
 * Loaded AFTER layout.js, so the DOM injected by injectLayout() is in place.
 */

(function () {
  'use strict';

  /* ---------- TOC rail scroll-spy ---------- */
  function setupTocSpy() {
    const links = Array.from(document.querySelectorAll('.toc-list a'));
    if (!links.length || !('IntersectionObserver' in window)) return;
    const map = new Map();
    links.forEach(a => {
      const id = a.dataset.target;
      const el = id && document.getElementById(id);
      /* Two lists carry each heading: the rail and the inline contents box. */
      if (el) map.set(el, (map.get(el) || []).concat(a));
    });
    if (!map.size) return;
    let active = null;
    const setActive = (a) => {
      if (active === a) return;
      links.forEach(l => l.classList.remove('active'));
      if (a) a.forEach(l => l.classList.add('active'));
      active = a;
    };
    const visible = new Set();
    const io = new IntersectionObserver(entries => {
      entries.forEach(e => {
        if (e.isIntersecting) visible.add(e.target);
        else visible.delete(e.target);
      });
      /* Pick the topmost visible heading */
      const top = Array.from(visible).sort((a, b) =>
        a.getBoundingClientRect().top - b.getBoundingClientRect().top
      )[0];
      if (top) setActive(map.get(top));
    }, { rootMargin: '-15% 0px -75% 0px', threshold: 0 });
    map.forEach((_, el) => io.observe(el));
  }

  /* ---------- Copy-to-clipboard on code blocks ---------- */
  function attachCopyButton(host, getText) {
    if (host.querySelector('.copy-btn')) return;
    const btn = document.createElement('button');
    btn.className = 'copy-btn';
    btn.type = 'button';
    btn.textContent = 'copy';
    btn.addEventListener('click', () => {
      const text = getText();
      const ok = () => {
        btn.textContent = 'copied';
        setTimeout(() => { btn.textContent = 'copy'; }, 1500);
      };
      if (navigator.clipboard?.writeText) {
        navigator.clipboard.writeText(text).then(ok).catch(() => { btn.textContent = 'err'; });
      } else {
        const ta = document.createElement('textarea');
        ta.value = text;
        document.body.appendChild(ta);
        ta.select();
        try { document.execCommand('copy'); ok(); } catch (e) { btn.textContent = 'err'; }
        document.body.removeChild(ta);
      }
    });
    host.appendChild(btn);
  }

  function setupCopyButtons() {
    document.querySelectorAll('pre').forEach(pre => {
      attachCopyButton(pre, () => (pre.querySelector('code') || pre).textContent);
    });
    /* Native-CLI command blocks: copy just the command text. */
    document.querySelectorAll('.cli').forEach(cli => {
      attachCopyButton(cli, () => (cli.querySelector('code') || cli).textContent.trim());
    });
  }

  /* ---------- Search ---------- */

  /* Words that say nothing about the subject of a question. */
  const SEARCH_STOP = new Set(('a an and are be but by can cannot cant do does doesnt doing dont for from get go '
    + 'have how i if in into is isnt it its me my no not of on or so that the there this to use using was what when '
    + 'where which who why will with wont work working you your').split(' '));

  /* Words that help when they match and cost little when they do not. */
  const SEARCH_WEAK = new Set(['game', 'legaia', 'make', 'create', 'build', 'add', 'change', 'play', 'page', 'port']);

  /* A question with one of these is about something that does not work. */
  const SEARCH_PROBLEM = /\b(not|wont|cant|cannot|doesnt|isnt|crash\w*|errors?|problems?|stuck|broken|fails?|black screen|no sound)\b/;

  /* A player's word and the word the pages use for it. */
  const SEARCH_ALIASES = {
    infinite: ['endless'], stuck: ['softlock', 'freeze'], hang: ['softlock', 'freeze'], hangs: ['softlock', 'freeze'],
    freezes: ['softlock'], frozen: ['freeze', 'softlock'], bug: ['glitch', 'problem'], fps: ['frame'], slow: ['frame', 'performance'],
    gamepad: ['controller'], joystick: ['controller'], keyboard: ['keys'], mute: ['sound'], silent: ['sound'],
    silence: ['sound'], opening: ['intro'], fmv: ['movie'], video: ['movie'], iso: ['disc', 'image'], rom: ['disc'], cd: ['disc'],
    song: ['music'], soundtrack: ['music'], subtitle: ['translation'], language: ['translation'], enemy: ['monster'],
    battle: ['fight'], make: ['packs'], create: ['make', 'packs'], build: ['make', 'packs'], level: ['levels'], texture: ['tim'], model: ['tmd'], camera: ['orbit'],
    multiplayer: ['online'], coop: ['online'], netplay: ['online'], steamdeck: ['steam', 'linux'], mac: ['macos'],
    iphone: ['phone', 'browser'], ipad: ['tablet', 'browser'], ios: ['iphone', 'browser'], mobile: ['phone', 'android'],
    xbox: ['controller'], playstation: ['ps1'], dualshock: ['controller'], dualsense: ['controller'], ps4: ['controller'], ps5: ['controller'],
    forward: ['speed'], fast: ['speed'], turbo: ['speed'], faster: ['speed'], hard: ['difficulty'], easy: ['difficulty'], easier: ['difficulty'], harder: ['difficulty'],
    money: ['gold'], lag: ['slow'], laggy: ['slow'], stutter: ['slow'], dash: ['run', 'action'], sprint: ['run'], limit: ['length', 'budget'],
    undub: ['japanese'], legal: ['disc', 'copy'], install: ['download'], unlock: ['open'], discord: ['issue'], contact: ['issue'], rate: ['chance'],
    fail: ['error'], fails: ['error'], turn: ['round'], turns: ['rounds'],
    accurate: ['accuracy', 'measuring', 'verification'], faithful: ['accuracy', 'measuring'], measured: ['measuring', 'verification'],
  };

  const searchWords = (text) => (text || '').toLowerCase().replace(/[\u2018\u2019']/g, '')
    .split(/[^\p{L}\p{N}_.+-]+/u).flatMap(w => {
      const bare = w.replace(/^[.+-]+|[.+-]+$/g, '').replace(/^0+(?=\d+$)/, '');
      const parts = bare.split(/[.\-]/).filter(Boolean);
      return parts.length > 1 ? [bare, ...parts] : bare ? [bare] : [];
    });

  /* "makes", "making" and "make" meet at their stem. */
  const searchStems = new Map();
  const searchStem = (w) => {
    let s = searchStems.get(w);
    if (s === undefined) searchStems.set(w, s = cutStem(w));
    return s;
  };
  function cutStem(w) {
    if (w.length < 5 || /[0-9_.]/.test(w)) return w.length > 3 ? w.replace(/[se]$/, '') : w;
    return w.replace(/(ations?|ating|ators?|ated?|ings?|ed|e?s|e)$/, (m) => (w.length - m.length >= 3 ? '' : m));
  }

  /* How well one query word is met by a list of words: the same word, the same
     stem, or the start of a longer word. */
  const searchHit = (word, stem, words) => {
    let best = 0;
    for (const w of words) {
      if (w === word) return 1;
      if (searchStem(w) === stem) best = Math.max(best, 0.97);
      else if (word.length >= 3 && w.startsWith(word)) best = Math.max(best, 0.55);
      else if (word.length >= 5 && w.includes(word)) best = Math.max(best, 0.35);
    }
    return best;
  };

  /* `0x801E295C`, `FUN_801e295c`, `801E295C` -> `801e295c`; null for anything else. */
  const searchAddress = (q) => {
    const m = /^(?:0x|_?(?:fun|dat|ptr|lab)_)?((?:80|1f)[0-9a-f]{6})$/i.exec(q.trim());
    return m ? m[1].toLowerCase() : null;
  };

  function rankSearch(index, query) {
    const all = searchWords(query);
    const kept = all.filter(w => !SEARCH_STOP.has(w));
    const words = [...new Set(kept.length ? kept : all)].filter((w, _, a) => !a.some(o => o !== w && o.includes('.') && o.split('.').includes(w)));
    if (!words.length) return [];
    const terms = words.map(w => ({ w, stem: searchStem(w), also: (SEARCH_ALIASES[w] || []).map(a => ({ w: a, stem: searchStem(a) })) }));
    const phrase = query.toLowerCase().trim();
    const problem = SEARCH_PROBLEM.test(phrase.replace(/[\u2018\u2019']/g, ''));
    const scored = [];
    for (const e of index) {
      /* The words of an entry are cut once and kept with it. */
      const f = e._words || (e._words = {
        title: searchWords(e.title + ' ' + (e.alt || '')), section: searchWords(e.section), snippet: searchWords(e.snippet),
        more: e.more ? e.more.split(' ') : [],
      });
      let sum = 0;
      let met = 0;
      let titled = 0;
      let weight = 0;
      for (const t of terms) {
        const field = (words) => {
          let h = searchHit(t.w, t.stem, words);
          for (const a of t.also) h = Math.max(h, 0.7 * searchHit(a.w, a.stem, words));
          return h;
        };
        const title = field(f.title);
        const best = Math.max(10 * title, 5 * field(f.section), 3 * field(f.snippet), 1.5 * field(f.more));
        const w = SEARCH_WEAK.has(t.w) ? 0.4 : 1;
        if (best > 0) met += w;
        if (title > 0.5) titled++;
        weight += w;
        sum += best * w;
      }
      if (met < 0.6 * weight) continue;
      let s = sum / weight * Math.pow(met / weight, 2);
      const title = (e.title || '').toLowerCase();
      if (title === phrase || (e.alt || '').toLowerCase().split(', ').includes(phrase)) s += e.anchor ? 5 : 12;
      else if (phrase.length > 3 && (title.includes(phrase) || (e.alt || '').toLowerCase().includes(phrase))) s += 4;
      else if (phrase.length > 3 && (e.snippet || '').toLowerCase().includes(phrase)) s += 1.5;
      if (titled === terms.length) s += 4 * Math.min(1, terms.length / Math.max(1, searchWords(e.title).filter(w => !SEARCH_STOP.has(w)).length));
      const rank = e.rank || 0;
      if (!e.anchor) s += titled ? (rank < 0 ? 1.5 : 4) : 0.5; /* the page before a section of it */
      s += 2.5 * rank;
      if (problem && /^guides\/(troubleshooting|faq)/.test(e.href)) s += 5;
      scored.push({ e, s });
    }
    scored.sort((a, b) => b.s - a.s);
    /* One page's sections do not fill the list. */
    const perPage = {};
    return scored.filter(({ e }) => (perPage[e.href] = (perPage[e.href] || 0) + 1) <= 4).slice(0, 30).map(x => x.e);
  }

  function setupSearch() {
    const overlay = document.getElementById('search-overlay');
    const input = document.getElementById('search-input');
    const results = document.getElementById('search-results');
    const closeBtn = overlay && overlay.querySelector('.search-close');
    if (!overlay || !input || !results) return;
    const depth = parseInt(overlay.dataset.depth || '0', 10);

    let index = null;
    let activeIdx = 0;
    let currentMatches = [];
    let addresses = null; /* RAM address -> entry numbers, fetched on the first address query */

    const fetchIndex = () => {
      if (index) return Promise.resolve(index);
      const url = '../'.repeat(depth) + 'search-index.json';
      return fetch(url).then(r => r.ok ? r.json() : []).then(data => {
        index = data || [];
        return index;
      }).catch(() => { index = []; return index; });
    };

    const escapeHtml = window.escapeHtml;
    const escapeRe = s => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

    const highlight = (text, query) => {
      const words = searchWords(query).filter(w => !SEARCH_STOP.has(w) && w.length > 1);
      if (!words.length) return escapeHtml(text);
      /* Matched on the plain text, so a query cannot land inside an escape. */
      const re = new RegExp('(' + words.sort((x, y) => y.length - x.length).map(escapeRe).join('|') + ')', 'ig');
      return String(text).split(re).map((part, i) => (i % 2 ? '<mark>' + escapeHtml(part) + '</mark>' : escapeHtml(part))).join('');
    };

    const render = (q) => {
      results.innerHTML = '';
      const all = index || [];
      const address = searchAddress(q);
      if (address && !addresses) {
        fetch('../'.repeat(depth) + 'address-index.json').then(r => (r.ok ? r.json() : {})).catch(() => ({}))
          .then(data => { addresses = data; if (input.value.trim() === q) render(q); });
        return;
      }
      if (!q) {
        currentMatches = all.filter(e => !e.anchor).slice(0, 30);
      } else if (address) {
        /* The function and memory directories, then the pages that explain the
           address, the companion pages, the write-ups, and the records of cases. */
        const order = (e) => (/^reference\/(functions|memory-map)/.test(e.href) ? 0 : { 0: 1, '-0.5': 2, 1: 3, '-1': 4 }[e.rank || 0]);
        currentMatches = (addresses[address] || []).map(i => all[i]).filter(Boolean)
          .sort((x, y) => order(x) - order(y)).slice(0, 60);
      } else {
        currentMatches = rankSearch(all, q);
      }
      if (!currentMatches.length) {
        results.innerHTML = '<li class="search-empty">No matches. Try fewer words.</li>';
        return;
      }
      currentMatches.forEach((e, i) => {
        const li = document.createElement('li');
        if (i === 0) li.classList.add('active');
        const hrefBase = e.href || '#';
        const href = '../'.repeat(depth) + hrefBase + (e.anchor ? '#' + e.anchor : '');
        const a = document.createElement('a');
        a.href = href;
        a.innerHTML =
          '<div>' +
            (e.section ? '<span class="res-section">' + escapeHtml(e.section) + '</span>' : '') +
            '<span class="res-title">' + highlight(e.title || '', q) + '</span>' +
          '</div>' +
          (e.snippet ? '<div class="res-snippet">' + highlight(e.snippet, q) + '</div>' : '');
        li.appendChild(a);
        results.appendChild(li);
      });
      activeIdx = 0;
    };

    const setActive = (i) => {
      const items = Array.from(results.querySelectorAll('li'));
      if (!items.length) return;
      i = Math.max(0, Math.min(items.length - 1, i));
      items.forEach(li => li.classList.remove('active'));
      items[i].classList.add('active');
      items[i].scrollIntoView({ block: 'nearest' });
      activeIdx = i;
    };

    const open = () => {
      overlay.classList.add('open');
      input.value = '';
      results.innerHTML = '<li class="search-empty">Loading index…</li>';
      fetchIndex().then(() => {
        render('');
        setTimeout(() => input.focus(), 30);
      });
    };
    const close = () => {
      overlay.classList.remove('open');
    };

    window.openSearch = open;
    window.closeSearch = close;

    if (closeBtn) closeBtn.addEventListener('click', close);

    overlay.addEventListener('click', (e) => {
      if (e.target === overlay) close();
    });

    input.addEventListener('input', () => render(input.value.trim()));

    input.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') { close(); }
      else if (e.key === 'ArrowDown') { e.preventDefault(); setActive(activeIdx + 1); }
      else if (e.key === 'ArrowUp')   { e.preventDefault(); setActive(activeIdx - 1); }
      else if (e.key === 'Enter')     {
        e.preventDefault();
        const items = Array.from(results.querySelectorAll('li a'));
        if (items[activeIdx]) window.location.href = items[activeIdx].href;
      }
    });

    document.addEventListener('keydown', (e) => {
      if (overlay.classList.contains('open') && e.key === 'Escape') close();
    });
  }

  /* ---------- No WebGL2 ---------- */

  /* Every 3D surface on this site - the asset viewer, the minigames, the play
   * page, the world overview, the monster meshes - is WebGL2 only. There has
   * never been a WebGL1 path and building one is not worth it.
   *
   * What was worth fixing is how the absence announced itself. `getContext
   * ('webgl2')` returning null used to surface as a bare `Error('WebGL2 not
   * available')`: the asset viewer caught it and dropped to its flat-shaded
   * loop (so the models came out untextured), the minigames and the play page
   * did not (so the art came out scrambled, or the canvas stayed black behind
   * a one-line status). All three read as "this site is broken" rather than
   * "this browser cannot draw it", which is the most expensive way to be
   * wrong - it sends people hunting through the renderer for a bug that is not
   * there. It has already cost that once: a graphics-driver update left a
   * browser without hardware acceleration until it was restarted, and the
   * pages answered with untextured geometry instead of saying so.
   *
   * So the null context now raises a banner that names the real condition
   * before it throws. Callers keep throwing exactly as before - the viewer's
   * fallback still runs - they just do it through here. */
  var webgl2NoticeShown = false;

  function showWebgl2Notice() {
    if (webgl2NoticeShown) return;
    webgl2NoticeShown = true;
    var host = document.querySelector('.content') || document.body;
    if (!host) return;

    var box = document.createElement('div');
    box.className = 'legaia-webgl2-notice';
    box.setAttribute('role', 'alert');
    /* Sticky, because the canvas that failed is usually well below the fold:
     * a banner pinned to the top of the page scrolls out of sight exactly when
     * the user reaches the blank/untextured area it explains. Offset by the
     * fixed top bar so the two do not overlap, and opaque so the page does not
     * show through it. */
    box.style.cssText = [
      'position:sticky;top:calc(var(--topbar-h,56px) + .5rem);z-index:40',
      'margin:1rem 0;padding:1rem 1.15rem;border-radius:8px',
      'border:1px solid var(--border,#3a4356)',
      'border-left:4px solid #d9a441',
      'background:var(--bg-code,#141a24)',
      'box-shadow:0 6px 18px rgba(0,0,0,.45)',
      'color:var(--text,#dde3ee);font-size:.92rem;line-height:1.55',
    ].join(';');

    var h = document.createElement('strong');
    h.style.cssText = 'display:block;font-size:1rem;margin-bottom:.4rem';
    h.textContent = 'This browser has no WebGL2 - the 3D views cannot draw';
    box.appendChild(h);

    var p = document.createElement('p');
    p.style.cssText = 'margin:.35rem 0';
    p.textContent =
      'Every 3D view here (asset viewer, minigames, the playable port, the '
      + 'world overview) needs WebGL2, and this browser is not providing it. '
      + 'This is a browser or graphics-driver condition, not a fault in the '
      + 'page - nothing on the site is broken, and reloading will not help '
      + 'until the browser can create a WebGL2 context again.';
    box.appendChild(p);

    var lead = document.createElement('p');
    lead.style.cssText = 'margin:.6rem 0 .25rem';
    lead.textContent = 'What to try, most likely first:';
    box.appendChild(lead);

    var ul = document.createElement('ul');
    ul.style.cssText = 'margin:.25rem 0 .25rem 1.1rem;padding:0';
    [
      ['Restart your browser - especially after a graphics-driver update. ',
       'A driver update leaves the already-running browser without hardware '
       + 'acceleration until it is restarted. This is the most common cause '
       + 'and the least obvious one, because everything else keeps working.'],
      ['Firefox: ',
       'check about:support under Graphics for a blocked or failed driver, '
       + 'and try setting webgl.force-enabled to true in about:config.'],
      ['Chrome / Chromium: ',
       'check chrome://gpu, and make sure "Use graphics acceleration when '
       + 'available" is on in Settings > System.'],
    ].forEach(function (pair) {
      var li = document.createElement('li');
      li.style.cssText = 'margin:.2rem 0';
      var b = document.createElement('strong');
      b.textContent = pair[0];
      li.appendChild(b);
      li.appendChild(document.createTextNode(pair[1]));
      ul.appendChild(li);
    });
    box.appendChild(ul);

    host.insertBefore(box, host.firstChild);
    /* The canvas that just failed is usually far down the page, so the banner
     * would sit unread above the fold the user is looking at. */
    try { box.scrollIntoView({ block: 'center' }); } catch (e) {}
  }

  /* Raise the banner and hand back the Error for the caller to throw. */
  window.legaiaWebgl2Failure = function () {
    try { showWebgl2Notice(); } catch (e) { /* never mask the real failure */ }
    var err = new Error('WebGL2 not available');
    err.noWebgl2 = true;
    return err;
  };

  /* ---------- Home hero loop ----------
   * The CSS already hides the autoplaying gameplay loop under
   * prefers-reduced-motion; this stops it decoding and downloading too. */
  function setupHeroLoop() {
    const video = document.querySelector('.hero-media video.hero-loop');
    if (!video || !window.matchMedia) return;
    const mq = window.matchMedia('(prefers-reduced-motion: reduce)');
    const apply = () => {
      if (mq.matches) {
        video.removeAttribute('autoplay');
        video.pause();
      } else if (video.paused) {
        video.play().catch(() => { /* autoplay refused: the poster stays */ });
      }
    };
    apply();
    if (mq.addEventListener) mq.addEventListener('change', apply);
  }

  /* ---------- Init ---------- */
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', () => {
      setupTocSpy();
      setupCopyButtons();
      setupSearch();
      setupHeroLoop();
    });
  } else {
    setupTocSpy();
    setupCopyButtons();
    setupSearch();
    setupHeroLoop();
  }
})();
