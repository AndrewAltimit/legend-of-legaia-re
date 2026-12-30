#!/usr/bin/env node
// What the browser play page really plays, live, as a visitor's browser runs it.
//
//   scripts/ci/page-sound-web.mjs --out DIR [--site site] [--scene name,...] [--gl egl|swiftshader]
//       [--load ms/every] [--script] [--seconds n] [--idle ms]
//
// host-pair.mjs --audio steps the page by hand and calls its mixer itself, so it compares the
// mixes and nothing behind them. This one leaves the page alone: its own animation frames, its
// AudioWorklet (or, with --script, the script processor), its loading window
// (`navigator.webdriver` reads false) and the context's own rate. It records two streams:
//
//   posted   every block the engine hands to the worklet, with the frame count it starts at
//   played   what arrives at the context's destination, off an AudioWorklet of its own, which
//            writes every render quantum with its frame number
//
// and a log of the page's ticks against the context's clock. page-sound-compare.py reads the
// folder: played against posted sample by sample (gaps, cuts, gain), and played against the
// native window's mix of the same scene by band and second.
//
// A scene is a list of steps on the page's own ticks since the entry (SCENES below): a pad
// press, a fight, a cast, the sound switch, the settings sheet, a hidden tab, a second track.
// `--load 40/100` holds the main thread for 40 ms every 100 ms from the scene's entry on.
//
// `--idle` leaves the boot screens up that long before the scene is picked: the page has had no
// gesture then, and its title has no sound yet.
//
// Needs LEGAIA_DISC_BIN and a built play bundle, else it says so and passes. DIR is
// Sony-derived: scratch only. See docs/tooling/host-drift/page-sound.md.

import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';
import { launchChromium, playBundle, serveSite } from './browser-session.mjs';

const arg = (name, dflt) => {
  const i = process.argv.indexOf('--' + name);
  return i < 0 ? dflt : (process.argv[i + 1] && !process.argv[i + 1].startsWith('--') ? process.argv[i + 1] : true);
};
const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const KEY = { Up: 'ArrowUp', Down: 'ArrowDown', Left: 'ArrowLeft', Right: 'ArrowRight', Cross: 'KeyZ', Circle: 'KeyX', Triangle: 'KeyC', Square: 'KeyV', Start: 'Enter', L1: 'KeyQ' };
const taps = (from, to, step, b) => { const t = []; for (let n = from; n <= to; n += step) t.push([n, n + 3, b]); return t; };
const walk = [[30, 110, 'Down'], [120, 200, 'Up'], [210, 290, 'Left']];

/* `pad` [from, to, button]; `at` [tick, what, ...]: `battle`, `cast`, `warp`, `scene`, and the page's own
 * controls `switch` (on / off), `settings` (open / close), `hide` (milliseconds away). `native` is how
 * play-window reaches the same thing. */
export const SCENES = {
  town: { scene: 'town01', seconds: 20, pad: walk },
  map: { scene: 'map01', seconds: 20, pad: walk },
  /* Two doors' worth of tracks: the second replaces the first on the page's loading window. */
  second: { scene: 'town01', seconds: 24, at: [[600, 'scene', 'map01']] },
  menu: { scene: 'town01', seconds: 20, pad: [[90, 99, 'Start'], [240, 243, 'Down'], [270, 273, 'Down'], [300, 303, 'Cross'], [420, 423, 'Circle'], [480, 483, 'Circle'], [540, 543, 'Circle']] },
  fight: { scene: 'map01', seconds: 45, at: [[30, 'battle']], pad: taps(300, 2600, 40, 'Cross') },
  cast: { scene: 'map01', seconds: 25, at: [[30, 'battle', 0, 0x81, 3]] },
  slots: { scene: 'town01', seconds: 25, coins: 300, at: [[20, 'warp', 3, 'O']], pad: taps(200, 1400, 60, 'Cross') },
  baka: { scene: 'town01', seconds: 30, coins: 300, at: [[20, 'warp', 4, 'B']], pad: taps(60, 1700, 60, 'Cross') },
  switch: { scene: 'town01', seconds: 20, at: [[300, 'switch', false], [600, 'switch', true]] },
  settings: { scene: 'town01', seconds: 22, at: [[300, 'settings', 4000]] },
  hidden: { scene: 'town01', seconds: 22, at: [[300, 'hide', 5000]] },
  title: { boot: true, seconds: 25 },
};

/* Ahead of the page's scripts. */
function instrument(script) {
  Object.defineProperty(Navigator.prototype, 'webdriver', { get: () => false, configurable: true });
  if (script) window.__LEGAIA_AUDIO_PATH = 'script';
  const S = window.__sound = { posted: [], played: [], ticks: [], marks: [], stats: [], rate: 0, sent: 0, gains: [] };
  const TAP = `class T extends AudioWorkletProcessor {
    constructor() { super(); this.at = -1; this.n = 0; this.b = new Float32Array(128 * 2 * 200); }
    process(inputs) {
      const c = inputs[0];
      /* A chunk ends where the audio thread skipped ahead. */
      if (this.at >= 0 && currentFrame !== this.at + this.n / 2) this.flush();
      if (this.at < 0) this.at = currentFrame;
      for (let i = 0; i < 128; i++) { this.b[this.n++] = c[0] ? c[0][i] : 0; this.b[this.n++] = c[1] ? c[1][i] : c[0] ? c[0][i] : 0; }
      if (this.n === this.b.length) this.flush();
      return true;
    }
    flush() { const b = this.b.slice(0, this.n); this.port.postMessage([this.at, b], [b.buffer]); this.n = 0; this.at = -1; } }
    registerProcessor('page-tap', T);`;
  const post = MessagePort.prototype.postMessage;
  MessagePort.prototype.postMessage = function (data, ...rest) {
    if (data instanceof Float32Array && data.length) { S.posted.push([S.sent, data.slice()]); S.sent += data.length / 2; }
    else if (data && data.cut !== undefined) S.marks.push([S.ctx ? S.ctx.currentTime : 0, 'cut ' + data.cut + (data.cross ? ' cross' : ''), S.sent]);
    return post.call(this, data, ...rest);
  };
  const connect = AudioNode.prototype.connect;
  const taps = new WeakMap();
  AudioNode.prototype.connect = function (to, ...r) {
    const out = connect.call(this, to, ...r);
    if (to instanceof AudioDestinationNode) {
      const ctx = to.context;
      if (!taps.has(ctx)) {
        S.ctx = ctx; S.rate = ctx.sampleRate;
        taps.set(ctx, ctx.audioWorklet.addModule(URL.createObjectURL(new Blob([TAP], { type: 'text/javascript' }))).then(() => {
          const n = new AudioWorkletNode(ctx, 'page-tap', { numberOfOutputs: 1, channelCount: 2, channelCountMode: 'explicit' });
          connect.call(n, ctx.destination);
          n.port.onmessage = (e) => S.played.push(e.data);
          return n;
        }));
      }
      if (this.gain) S.gains.push(this.gain);
      taps.get(ctx).then((n) => connect.call(this, n)).catch((e) => S.marks.push([0, 'tap: ' + e]));
    }
    return out;
  };
}

/* In the page: watch the ticks and play the scene's steps on them. */
function play([sc, key, load]) {
  const S = window.__sound;
  const send = (type, code) => window.dispatchEvent(new KeyboardEvent(type, { code, key: code, bubbles: true }));
  const mark = (what) => S.marks.push([S.ctx ? S.ctx.currentTime : 0, what, S.sent]);
  const todo = [...(sc.at || [])], held = new Set();
  const seen = () => { try { return JSON.parse(window.__playRuntime.state_json()).ticks || 0; } catch (e) { return -1; } };
  const from = seen();
  mark('entry');
  if (sc.coins) window.__playRuntime.cheat_apply('coins', sc.coins, '');
  let last = 0;
  const hide = (gone) => {
    Object.defineProperty(document, 'hidden', { configurable: true, get: () => gone });
    document.dispatchEvent(new Event('visibilitychange'));
  };
  const step = () => {
    const rt = window.__playRuntime, n = seen() - from, now = performance.now();
    S.ticks.push([S.ctx ? S.ctx.currentTime : 0, n, now]);
    if (S.ticks.length % 15 === 0) S.stats.push([n, JSON.parse(rt.audio_stats_json()), S.gains.map((g) => g.value), JSON.parse(rt.state_json()).bgm]);
    if (load && now - last > load[1]) { last = now; while (performance.now() - now < load[0]) { /* the page's thread held */ } }
    const down = new Set((sc.pad || []).filter(([a, b]) => n >= a && n <= b).map((p) => key[p[2]]));
    for (const k of held) if (!down.has(k)) { send('keyup', k); held.delete(k); }
    for (const k of down) if (!held.has(k)) { send('keydown', k); held.add(k); }
    while (todo.length && n >= todo[0][0]) {
      const [, what, ...a] = todo.shift();
      mark(what + ' ' + a.join(' '));
      if (what === 'battle') { if (a.length) rt.debug_seed_inflight_cast(...a); rt.debug_force_battle(-1); }
      else if (what === 'warp') rt.play_mg_debug_warp(a[0]);
      else if (what === 'scene') document.querySelector(`[data-scene="${a[0]}"]`).click();
      else if (what === 'switch') window.LegaiaSound.setSoundOn(a[0]);
      else if (what === 'settings') {
        const open = () => document.dispatchEvent(new KeyboardEvent('keydown', { key: '?', code: 'Slash', shiftKey: true, bubbles: true }));
        open(); setTimeout(() => { mark('settings close'); open(); }, a[0]);
      } else if (what === 'hide') { hide(true); S.away = true; setTimeout(() => { S.away = false; mark('shown'); hide(false); }, a[0]); }
    }
    requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}

async function main() {
  const disc = process.env.LEGAIA_DISC_BIN;
  const site = path.resolve(arg('site', path.join(REPO, 'site')));
  if (!disc || !fs.existsSync(disc) || !playBundle(site)) { console.log('[skip] page-sound-web needs LEGAIA_DISC_BIN and a built play bundle'); return; }
  const out = path.resolve(arg('out', 'page-sound-out'));
  const load = arg('load') ? String(arg('load')).split('/').map(Number) : null;
  const { port, stop } = await serveSite(site);
  const browser = await launchChromium({ gl: arg('gl', 'egl'), vsync: true });
  try {
    for (const name of String(arg('scene', Object.keys(SCENES).join(','))).split(',')) {
      const sc = SCENES[name];
      if (!sc) throw new Error('unknown scene ' + name);
      const dir = path.join(out, name);
      fs.mkdirSync(dir, { recursive: true });
      const context = await browser.newContext({ viewport: { width: 1280, height: 900 } });
      const page = await context.newPage();
      const problems = [];
      page.on('pageerror', (e) => problems.push(e.message));
      await page.addInitScript(instrument, !!arg('script'));
      await page.goto(`http://127.0.0.1:${port}/play.html`);
      await page.locator('input[type=file]').first().setInputFiles(disc);
      await page.waitForFunction(() => !!window.__playRuntime, null, { timeout: 300000 });
      const seconds = +arg('seconds', sc.seconds);
      if (sc.boot) {
        await page.waitForTimeout(1800);
        await page.keyboard.press('Enter', { delay: 60 });
        await page.evaluate(() => window.__sound.marks.push([window.__sound.ctx ? window.__sound.ctx.currentTime : 0, 'entry', window.__sound.sent]));
        await page.waitForTimeout(seconds * 1000);
      } else {
        await page.waitForFunction((s) => !!document.querySelector(`[data-scene="${s}"]`), sc.scene, { timeout: 120000 });
        if (arg('idle')) await page.waitForTimeout(+arg('idle'));
        /* The page opens its context on a visitor's gesture: a real click, then the picker's row,
         * which may sit in a closed list. */
        await page.locator('h1').first().click();
        await page.evaluate((s) => document.querySelector(`[data-scene="${s}"]`).click(), sc.scene);
        await page.waitForFunction(() => { try { return JSON.parse(window.__playRuntime.state_json()).ticks > 1; } catch (e) { return false; } }, null, { timeout: 120000, polling: 16 });
        await page.evaluate(play, [sc, KEY, load]);
        await page.waitForTimeout(seconds * 1000);
      }
      const r = await page.evaluate(() => {
        const S = window.__sound;
        const b64 = (list) => { let n = 0; for (const [, b] of list) n += b.length; const all = new Float32Array(n); let at = 0; for (const [, b] of list) { all.set(b, at); at += b.length; } const u = new Uint8Array(all.buffer); let s = ''; for (let i = 0; i < u.length; i += 0x8000) s += String.fromCharCode.apply(null, u.subarray(i, i + 0x8000)); return btoa(s); };
        return { rate: S.rate, posted: b64(S.posted), playedAt: S.played.map(([a, b]) => [a, b.length / 2]), played: b64(S.played), ticks: S.ticks, marks: S.marks, stats: S.stats };
      });
      fs.writeFileSync(path.join(dir, 'posted.f32'), Buffer.from(r.posted, 'base64'));
      fs.writeFileSync(path.join(dir, 'played.f32'), Buffer.from(r.played, 'base64'));
      const { posted, played, ...log } = r;
      fs.writeFileSync(path.join(dir, 'page.json'), JSON.stringify({ name, scene: sc, seconds, problems, ...log }));
      const s = r.stats.length ? r.stats[r.stats.length - 1][1] : {};
      console.log(`${name}: ${r.rate} Hz, ${r.ticks.length ? r.ticks[r.ticks.length - 1][1] : '-'} ticks, path ${s.path || '-'}, target ${s.target || '-'}, dry ${s.dry_frames ?? '-'}${problems.length ? '; ' + problems.join('; ') : ''}`);
      await context.close();
    }
  } finally {
    await browser.close();
    stop();
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main().catch((e) => { console.error(e); process.exit(1); });
