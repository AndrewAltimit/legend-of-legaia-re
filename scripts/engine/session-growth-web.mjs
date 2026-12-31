#!/usr/bin/env node
// What grows in the browser play page over many scene changes, the sibling of
// session-growth.py.
//
//   scripts/engine/session-growth-web.mjs [--site site] [--rounds 20] [--hold 1500]
//       [--scene town01,..] [--gl egl|swiftshader] [--keys seconds [--seed 1]]
//
// Serves `site/`, loads the disc named by LEGAIA_DISC_BIN, then runs the same round
// again and again: each scene through the page's own scene list, `--hold` milliseconds
// in it, the pause menu, and a fight in every second one, three holds long. After a round it
// collects garbage and prints the module's memory, the JS heap, DOM nodes, event
// listeners, live WebGL objects by kind, the renderer's and the GPU process's resident
// memory, and the mean time of the page's frame function. A figure that climbs from round
// to round is a leak; one that settles is a cache. It prints numbers and asserts
// nothing.
//
// `--keys` sends random keys, window sizes, scene picks and fights for that many seconds
// instead, and prints page errors as they come and, every ten seconds, how many frames
// the page drew. See docs/tooling/soak-harness.md.

import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';
import { chromiumProcesses, largestOf, launchChromium, playBundle, serveSite } from '../ci/browser-session.mjs';

const arg = (name, dflt) => {
  const i = process.argv.indexOf('--' + name);
  return i < 0 ? dflt : process.argv[i + 1];
};
const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const site = path.resolve(arg('site', path.join(REPO, 'site')));
const ROUNDS = +arg('rounds', 20);
const HOLD = +arg('hold', 1500);
const SCENES = arg('scene', 'town01,map01,keikoku,koin1,vell,rikuroa,jou,town0b,garmel,retock,nilboa,doman').split(',');
const disc = process.env.LEGAIA_DISC_BIN;
if (!disc || !fs.existsSync(disc) || !playBundle(site)) {
  console.log('[skip] session-growth-web needs LEGAIA_DISC_BIN and a built site/wasm bundle');
  process.exit(0);
}

// Runs in the page, before any of its scripts: live WebGL objects and the module's memory.
function instrument() {
  const live = (window.__glLive = {});
  const P = WebGL2RenderingContext.prototype;
  for (const kind of ['Buffer', 'Texture', 'VertexArray', 'Framebuffer', 'Renderbuffer', 'Program', 'Shader', 'Query']) {
    live[kind] = 0;
    const make = P['create' + kind], drop = P['delete' + kind];
    P['create' + kind] = function (...a) { live[kind]++; return make.apply(this, a); };
    P['delete' + kind] = function (o) { if (o) live[kind]--; return drop.call(this, o); };
  }
  for (const k of ['instantiate', 'instantiateStreaming']) {
    const orig = WebAssembly[k];
    WebAssembly[k] = async function (...a) {
      const r = await orig.apply(this, a);
      const x = (r.instance || r).exports;
      if (x && x.memory) (window.__wasmMemories = window.__wasmMemories || []).push(x.memory);
      return r;
    };
  }
}

const errors = [];
const { port, stop } = await serveSite(site);
const browser = await launchChromium({ gl: arg('gl', 'egl') });
const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
const said = (e) => { errors.push(e); console.log('  page error: ' + e.slice(0, 600)); };
page.on('pageerror', (e) => said(String(e.stack || e)));
page.on('console', (m) => { if (m.type() === 'error') said(m.text()); });
await page.addInitScript(instrument);
await page.goto(`http://127.0.0.1:${port}/play.html?autoquality=0`);
await (await page.waitForSelector('input[type=file]', { state: 'attached' })).setInputFiles(disc);
await page.waitForFunction(() => !!window.__playRuntime, null, { timeout: 300000 });
const cdp = await page.context().newCDPSession(page);
await cdp.send('Performance.enable');

const KEYS = arg('keys') ? await randomKeys(+arg('keys'), +arg('seed', 1)) : false;

async function randomKeys(seconds, seed) {
  /* mulberry32 */
  const rnd = () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const pick = (a) => a[Math.floor(rnd() * a.length)];
  const HELD = 'ArrowUp ArrowDown ArrowLeft ArrowRight z x a s q w e Enter Shift'.split(' ');
  /* F5 reloads, F11 and F12 are the browser's. */
  const TAPS = HELD.concat('Escape Backspace Space Tab F1 F2 F3 F4 F6 F7 F8 F9 F10 Insert Home PageUp PageDown b c g i m n o p r t v 1 2 3 4 5 6 7 8 9'.split(' '));
  await page.evaluate((label) => {
    document.querySelector(`[data-scene="${label}"]`).click();
    window.__drawn = 0;
    const count = () => { window.__drawn++; requestAnimationFrame(count); };
    requestAnimationFrame(count);
  }, SCENES[0]);
  await page.focus('#play-canvas').catch(() => {});
  const end = Date.now() + seconds * 1000;
  let sent = 0, told = Date.now();
  while (Date.now() < end) {
    const roll = rnd();
    if (roll < 0.01) await page.setViewportSize({ width: 200 + Math.floor(rnd() * 2200), height: 150 + Math.floor(rnd() * 1300) });
    else if (roll < 0.015) await page.evaluate((l) => { const b = document.querySelector(`[data-scene="${l}"]`); if (b) b.click(); }, pick(SCENES));
    else if (roll < 0.02) await page.evaluate(() => { window.__playRuntime.debug_force_battle(-1); });
    else if (roll < 0.35) await page.keyboard.down(pick(HELD));
    else if (roll < 0.6) await page.keyboard.up(pick(HELD));
    else await page.keyboard.press(pick(TAPS));
    sent++;
    await new Promise((r) => setTimeout(r, pick([0, 5, 20, 100])));
    if (Date.now() - told > 10000) {
      told = Date.now();
      const at = await page.evaluate(() => { const n = window.__drawn; window.__drawn = 0;
        return { drawn: n, battle: !!(window.__playView && window.__playView._battle), url: location.pathname }; });
      console.log(JSON.stringify({ sent, ...at, errors: errors.length }));
    }
  }
  return true;
}

for (let round = 0; round < ROUNDS && !KEYS; round++) {
  const t0 = Date.now();
  const { frameMs, fights } = await page.evaluate(async ({ SCENES, HOLD }) => {
    const frames = (n) => new Promise((res) => {
      const step = () => (n-- > 0 ? requestAnimationFrame(step) : res());
      requestAnimationFrame(step);
    });
    /* The game runs on the clock, the frames of an uncapped browser do not. */
    const hold = (t) => new Promise((res) => setTimeout(res, t));
    let ms = 0, n = 0, fights = 0;
    for (const [i, label] of [...SCENES, SCENES[0]].entries()) {
      const btn = document.querySelector(`[data-scene="${label}"]`);
      if (!btn) throw new Error('no scene button ' + label);
      btn.click();
      const view = window.__playView;
      if (view && !view.__timed) {
        const orig = view._frame;
        view.__timed = { ms: 0, n: 0 };
        view._frame = function (...a) {
          const t = performance.now();
          try { return orig.apply(this, a); } finally { view.__timed.ms += performance.now() - t; view.__timed.n++; }
        };
      }
      await hold(HOLD);
      const rt = window.__playRuntime;
      if (rt.play_menu_open) { rt.play_menu_open(); await hold(300); rt.play_menu_close(); await hold(300); }
      if (i % 2 === 0) {
        rt.debug_force_battle(-1);
        for (let k = 0; k < 80 && !window.__playView._battle; k++) await hold(100);
        if (window.__playView._battle) { fights++; await hold(3 * HOLD); }
      }
      if (view && view.__timed) { ms = view.__timed.ms; n = view.__timed.n; }
    }
    /* Back in the first scene, out of the last fight. */
    document.querySelector(`[data-scene="${SCENES[0]}"]`).click();
    await frames(60);
    const t = window.__playView.__timed;
    if (t) { t.ms = 0; t.n = 0; await frames(300); ms = t.ms; n = t.n; }
    return { frameMs: n ? ms / n : null, fights };
  }, { SCENES, HOLD });
  await cdp.send('HeapProfiler.collectGarbage');
  const m = Object.fromEntries((await cdp.send('Performance.getMetrics')).metrics.map((x) => [x.name, x.value]));
  const held = await page.evaluate(() => ({
    wasm: (window.__wasmMemories || []).map((x) => x.buffer.byteLength / 1048576), gl: window.__glLive }));
  const procs = chromiumProcesses();
  const mb = (p) => p && Math.round(p.rssMb);
  console.log(JSON.stringify({ round, s: Math.round((Date.now() - t0) / 1000), fights, wasm_mb: held.wasm,
    js_mb: +(m.JSHeapUsedSize / 1048576).toFixed(2), nodes: m.Nodes, listeners: m.JSEventListeners, gl: held.gl,
    renderer_mb: mb(largestOf(procs, 'renderer')), gpu_mb: mb(largestOf(procs, 'gpu-process')),
    frame_ms: frameMs && +frameMs.toFixed(2), errors: errors.length }));
}
await browser.close();
stop();
