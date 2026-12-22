#!/usr/bin/env node
// The browser half of a film of the play page (`cast-sequence.py --page`).
//
//   node scripts/ci/page-film.mjs --port-file <file> --scene <name> [--site site]
//                                 [--mode retail|default] [--gl swiftshader|egl]
//
// `legaia-page-film` runs the film and holds the play page's runtime; this opens the
// site's play page in a headless Chromium with every `LegaiaRuntime` export the native
// side bridges sent there instead of to the wasm instance, enters the film's scene, and
// then, for each tick the native side shoots, runs the page's own frame over that tick's
// game and posts the 320x240 picture back.
//
// LEGAIA_DIAG_PAGE_FILM_GL: `--gl` for a run started by `cast-sequence.py`.
// LEGAIA_DIAG_PAGE_FILM_INSPECT: a JavaScript expression over `view` and `tick`, evaluated after
// every drawn frame and printed when its value changes.
// docs/tooling/cast-sequence-oracle/page-film.md

import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';
import { launchChromium, playBundle, serveSite } from './browser-session.mjs';

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const arg = (name, dflt) => {
  const i = process.argv.indexOf('--' + name);
  return i < 0 ? dflt : process.argv[i + 1];
};

/* Runs in the page ahead of its scripts. */
function bridge({ port }) {
  const P = (window.__film = { virtual: false, vt: 1e6, calls: 0, waited: 0, real: null });
  const real = performance.now.bind(performance);
  performance.now = () => (P.virtual ? P.vt : real());
  P.real = real;
  const get = HTMLCanvasElement.prototype.getContext;
  HTMLCanvasElement.prototype.getContext = function (kind, attrs) {
    return get.call(this, kind, /^webgl/.test(kind)
      ? { ...attrs, preserveDrawingBuffer: true, antialias: false }
      : (kind === '2d' ? { ...attrs, willReadFrequently: true } : attrs));
  };
  const base = `http://127.0.0.1:${port}/`;
  const LANES = { B: Uint8Array, H: Uint16Array, h: Int16Array, I: Uint32Array, i: Int32Array, f: Float32Array };
  const enc = new TextEncoder();
  /* A synchronous request, whose answer comes as text one byte a character:
   * a window's synchronous request may not ask for an ArrayBuffer. */
  const post = (route, body) => {
    P.calls++;
    const t0 = real();
    const x = new XMLHttpRequest();
    x.open('POST', base + route, false);
    x.overrideMimeType('text/plain; charset=x-user-defined');
    x.send(body);
    P.waited += real() - t0;
    const t = x.responseText, bytes = new Uint8Array(t.length);
    for (let i = 0; i < t.length; i++) bytes[i] = t.charCodeAt(i) & 0xff;
    return bytes;
  };
  const read = (route, bytes) => {
    const tag = String.fromCharCode(bytes[0]), rest = bytes.slice(1);
    if (LANES[tag]) return new LANES[tag](rest.buffer);
    const text = new TextDecoder().decode(rest);
    if (tag === '!') throw new Error(`${route}: ${text}`);
    const v = JSON.parse(text);
    return v === null ? undefined : v;
  };
  const ask = (route, body) => read(route, post(route, body));
  const pack = (args) => {
    const raw = [];
    let at = 0;
    const list = args.map((v) => {
      if (Array.isArray(v)) v = Float32Array.from(v);
      if (!ArrayBuffer.isView(v)) return v === undefined ? null : v;
      const u = new Uint8Array(v.buffer, v.byteOffset, v.byteLength);
      raw.push(u);
      at += u.length;
      return { o: at - u.length, l: u.length };
    });
    const json = enc.encode(JSON.stringify(list));
    const out = new Uint8Array(4 + json.length + at);
    new DataView(out.buffer).setUint32(0, json.length, true);
    out.set(json, 4);
    let o = 4 + json.length;
    for (const u of raw) { out.set(u, o); o += u.length; }
    return out;
  };
  P.post = post;
  /* A frame asks some hundreds of questions, most of them the last frame's again. The game
   * stands still while the page draws, and an export taking `&self` changes nothing, so a
   * call is sent together with the `&self` calls that followed it last frame and their
   * answers kept until the page asks or calls an export that may change the runtime. */
  let pure = new Set(), kept = new Map(), last = [], now = [], at = 0;
  P.newFrame = () => { kept.clear(); last = now; now = []; at = 0; };
  const keyOf = (name, args) => name + '|' + args.map((v) => (ArrayBuffer.isView(v) ? '[' + v.join() + ']' : String(v))).join('|');
  const ahead = (name, key) => {
    let i = at;
    while (i < last.length && last[i].key !== key) i++;
    if (i === last.length) for (i = at; i < last.length && last[i].name !== name;) i++;
    if (i === last.length) return [];
    at = i + 1;
    const out = [];
    for (i = at; i < last.length && last[i].pure; i++) {
      if (!kept.has(last[i].key) && !out.some((c) => c.key === last[i].key)) out.push(last[i]);
    }
    return out;
  };
  const call = (name, args) => {
    const c = { name, key: keyOf(name, args), pure: pure.has(name), body: null };
    now.push(c);
    c.body = pack(args);
    if (c.pure && kept.has(c.key)) return read(name, kept.get(c.key));
    if (!c.pure) kept.clear();
    const calls = [c, ...ahead(name, c.key)];
    const parts = [];
    for (const x of calls) {
      const n = enc.encode(x.name), head = new Uint8Array(8 + n.length), v = new DataView(head.buffer);
      v.setUint32(0, n.length, true);
      v.setUint32(4, x.body.length, true);
      head.set(n, 8);
      parts.push(head, x.body);
    }
    const all = new Uint8Array(parts.reduce((n, q) => n + q.length, 0));
    let o = 0;
    for (const q of parts) { all.set(q, o); o += q.length; }
    const got = post('calls', all), v = new DataView(got.buffer);
    o = 0;
    let first;
    for (const x of calls) {
      const n = v.getUint32(o, true), a = got.subarray(o + 4, o + 4 + n);
      o += 4 + n;
      if (x === c) first = a;
      if (x.pure) kept.set(x.key, a);
    }
    return read(name, first);
  };
  /* Called by the bundle's glue as it loads (the route in `main` appends the call). */
  P.patch = (Runtime) => {
    const { bridged, unbridged, readers } = ask('exports', null);
    pure = new Set(readers);
    const views = ['field_vram_view', 'field_vram_rows_view', 'play_battle_vram_rows_view'];
    for (const n of [...bridged, ...views]) {
      Runtime.prototype[n] = (...args) => call(n, args);
    }
    for (const n of unbridged) {
      if (!views.includes(n)) Runtime.prototype[n] = () => { throw new Error('not bridged: ' + n); };
    }
    /* The disc is read from its path on the native side. */
    Runtime.prototype.disc_image_missing = () => new Uint32Array(0);
    Runtime.prototype.load_disc_image = Runtime.prototype.load_disc_spans = () => ask('load', null);
    /* The film's game has had its tick: the page draws what it left. */
    const ticks = Runtime.prototype.play_frame_ticks;
    Runtime.prototype.play_frame_ticks = (...args) => (P.virtual
      ? JSON.stringify({ ticks: 1, menu_ticked: false, menu_opened: false, name_committed: false, scenes: [], player_rig_rebuilt: false, quit: false })
      : ticks(...args));
  };
}

/* The film: a frame of the page for each tick the native side shoots. */
async function film(cfg) {
  const P = window.__film;
  for (const [id, on] of Object.entries(cfg.boxes)) {
    const el = document.getElementById(id);
    if (!el) throw new Error('no box ' + id);
    if (el.checked !== on) el.click();
  }
  const pick = document.querySelector(`[data-scene="${cfg.scene}"]`);
  (pick || document.querySelector('[data-scene="town01"]')).click();
  const view = window.__playView;
  view.stop();
  view.setPaused(true);
  if (!pick) view.enter(cfg.scene);
  const canvas = document.getElementById('play-canvas');
  /* A pixel for a pixel: between whole scales the page lays its magnifier over the frame. */
  canvas.style.cssText += ';width: 320px !important; height: 240px !important';
  const comp = document.createElement('canvas');
  comp.width = 320; comp.height = 240;
  const cx = comp.getContext('2d', { willReadFrequently: true });
  cx.imageSmoothingEnabled = false;
  const px = new Uint8Array(4);
  let shots = 0, seen;
  const notes = [], inspect = cfg.inspect && new Function('view', 'tick', `return (${cfg.inspect});`);
  const sizes = new Set(), spent = { draw: 0, calls: 0 };
  P.virtual = true;
  for (;;) {
    let next;
    try {
      const r = await fetch(P.base + 'next', { method: 'POST' });
      next = JSON.parse((await r.text()).slice(1));
    } catch (e) { break; } /* the film is over and its program gone */
    const t0 = P.real(), w0 = P.waited;
    P.vt += 1000 / 60;
    P.newFrame();
    view.step();
    view._frame();
    const gl = canvas.getContext('webgl2');
    gl.finish();
    gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px);
    spent.draw += P.real() - t0 - (P.waited - w0);
    spent.calls += P.waited - w0;
    sizes.add(`${canvas.width}x${canvas.height}`);
    cx.fillStyle = '#000';
    cx.fillRect(0, 0, 320, 240);
    cx.drawImage(canvas, 0, 0, 320, 240);
    for (const c of canvas.parentNode.querySelectorAll('canvas')) {
      if (c !== canvas && !c.hidden && c.style.visibility !== 'hidden' && c.style.display !== 'none') cx.drawImage(c, 0, 0, 320, 240);
    }
    P.post('shot/' + next.tick, new Uint8Array(cx.getImageData(0, 0, 320, 240).data.buffer));
    shots++;
    if (inspect) {
      const v = JSON.stringify(inspect(view, next.tick));
      if (v !== seen) notes.push(`tick ${next.tick}: ${seen = v}`);
    }
  }
  return { notes, spent, shots, sizes: [...sizes], calls: P.calls };
}

const BOXES = {
  retail: { 'play-retail-mode': true, 'play-psx-render': true },
  default: {},
};

async function main() {
  const site = path.resolve(arg('site', path.join(REPO, 'site')));
  const bundle = playBundle(site);
  if (!bundle) throw new Error('no play bundle: scripts/ci/build-wasm.sh --fast --only play');
  const portFile = arg('port-file');
  for (let i = 0; !fs.existsSync(portFile); i++) {
    if (i > 600) throw new Error('no port from legaia-page-film');
    await new Promise((res) => setTimeout(res, 50));
  }
  const port = +fs.readFileSync(portFile, 'utf8');
  const { port: web, stop } = await serveSite(site);
  const browser = await launchChromium({ gl: arg('gl', process.env.LEGAIA_DIAG_PAGE_FILM_GL || 'egl') });
  const problems = [];
  try {
    const page = await (await browser.newContext({ viewport: { width: 1280, height: 900 } })).newPage();
    page.on('pageerror', (e) => problems.push('page error: ' + e.message));
    page.on('console', (m) => { if (/error|warning/.test(m.type())) problems.push(`${m.type()}: ${m.text()}`); });
    await page.addInitScript(bridge, { port });
    await page.addInitScript((b) => { window.__film.base = b; }, `http://127.0.0.1:${port}/`);
    await page.route(/legaia_web_play_bundle\.js/, (r) => r.fulfill({
      contentType: 'text/javascript',
      body: fs.readFileSync(bundle.glue, 'utf8') + '\nglobalThis.__film.patch(LegaiaRuntime);\n',
    }));
    await page.goto(`http://127.0.0.1:${web}/play.html`);
    await (await page.$('input[type=file]')).setInputFiles(process.env.LEGAIA_DISC_BIN);
    await page.waitForFunction(() => !!window.__playRuntime, null, { timeout: 120000 });
    await page.waitForFunction(() => window.__playDisc && (window.__playDisc.fillMs !== undefined || !window.__playDisc.startFill), null, { timeout: 120000 });
    /* A route in force passes every request of the page through this process, calls included. */
    await page.unrouteAll();
    const t0 = Date.now();
    const r = await page.evaluate(film, { scene: arg('scene', 'town01'), boxes: BOXES[arg('mode', 'retail')], inspect: process.env.LEGAIA_DIAG_PAGE_FILM_INSPECT || '' });
    for (const n of r.notes) console.log(n);
    console.log(`page film: ${r.shots} frames at ${r.sizes.join(', ')}, ${r.calls} calls, ${((Date.now() - t0) / 1000).toFixed(1)} s `
      + `(page ${(r.spent.draw / 1000).toFixed(1)}, runtime ${(r.spent.calls / 1000).toFixed(1)})`);
  } catch (e) {
    problems.push(e.message);
    /* The native side is waiting on a frame. */
    await fetch(`http://127.0.0.1:${port}/failed`, { method: 'POST', body: e.message }).catch(() => {});
    process.exitCode = 1;
  } finally {
    for (const p of problems.slice(0, 20)) console.log(p.slice(0, 600));
    await browser.close();
    stop();
  }
}

await main();
