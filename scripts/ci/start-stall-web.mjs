#!/usr/bin/env node
// How long the browser play page stands still between the title and the game, and what the
// player hears meanwhile: the page's half of start-stall.py.
//
//   scripts/ci/start-stall-web.mjs [--site site] [--gl swiftshader|egl] [--cpu-throttle n]
//       [--title-wait ms] [--rules-wait ms] [--cache dir] [--no-prepare]
//       [--gpu-delay ms] [--sync-draws] [--json out.json] [--trace out.json]
//       [--fault main|gpu] [--check]
//
// Drives the page as a player's browser runs it (`navigator.webdriver` reads false, so the
// loading window and the screen gate are on) from a disc on, with LEGAIA_DISC_BIN, on a new
// profile with no shader cache: past the logos, New Game, the rules screen with a direction
// pressed on it every 400 ms, Begin, and six seconds of the opening.
//
// It records every animation frame and the screen it drew, every task that held the main
// thread past 50 ms with the calls inside it that took long, how long each press on the rules
// screen took to change the picture, and the level of the page's sound as the audio thread
// plays it, in 10 ms steps. `--gpu-delay` makes the WebGL context's creation and each of the
// scene programs take that much longer inside the GPU process's reply, which is what a slow
// shader compiler does to the page; headless Linux has a fast one.
//
// `--sync-draws` asks the context for its error after every draw, so a wait for the GPU process
// is charged to the draw that caused it, with the programs and target it drew with, and not to
// the next call that asks anything. It slows the page: read the calls, not the frames.
//
// `--cache` keeps the driver's shader cache there: a second run on it is a second visit.
// `--no-prepare` unticks "Prepare graphics before the title".
//
// `--check` fails (exit 1) when a screen that looks interactive stands still for more than
// MAX_GAP_MS or the title's music has a hole of more than MAX_HOLE_MS before it fades.
// A second browser beside the page's shows an empty page with one small canvas. When that one
// stands still for at least half of a freeze too, the freeze is the machine's (another process
// on the GPU, the disk or the CPUs): the check prints it as MACHINE and runs again, up to TRIES
// times. A machine that never gave a clean run is exit 2, not a pass, and a freeze the empty page
// did not share fails at once. On Linux each freeze also comes with what the threads that make a
// picture did in it: time on a CPU, in the queue for one, and blocked in the kernel on a disk.
//
// `--fault main|gpu` puts a freeze of its own on the rules screen, on the page's thread or with
// a shader on the GPU: the check has to fail (or give up with exit 2) with it.
// Without LEGAIA_DISC_BIN or a built bundle it says so and passes.

import fs from 'fs';
import os from 'os';
import path from 'path';
import { fileURLToPath } from 'url';
import { chromiumProcesses, largestOf, launchChromium, playBundle, rendererString, serveSite } from './browser-session.mjs';

const arg = (name, dflt) => {
  const i = process.argv.indexOf('--' + name);
  return i < 0 ? dflt : (process.argv[i + 1] && !process.argv[i + 1].startsWith('--') ? process.argv[i + 1] : true);
};
const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const site = path.resolve(arg('site', path.join(REPO, 'site')));
const TITLE_WAIT = +arg('title-wait', 1500);
const RULES_WAIT = +arg('rules-wait', 6000);
const GPU_DELAY = +arg('gpu-delay', 0);
const SYNC_DRAWS = !!arg('sync-draws', false);

/* The longest a screen that takes presses may stand still, and the longest hole in the music. */
const MAX_GAP_MS = 150;
const MAX_HOLE_MS = 60;
/* The share of a freeze the empty page has to share to blame the machine, and how often a run
 * spoiled that way is made. */
const MACHINE_SHARE = 0.5;
const TRIES = 3;

/* Samples the threads a picture passes through (the page's main thread and compositor, the GPU
 * process's main thread and display compositor) every 10 ms: `{ samples, stop }`. */
function watchThreads() {
  const samples = [];
  if (process.platform !== 'linux') return { samples, stop() {} };
  const procs = chromiumProcesses();
  const watched = [];
  for (const [role, names] of [['renderer', ['Compositor']], ['gpu-process', ['VizCompositorTh']]]) {
    const p = largestOf(procs, role);
    if (!p) continue;
    watched.push([`${role} main`, `/proc/${p.pid}/task/${p.pid}`]);
    for (const tid of fs.readdirSync(`/proc/${p.pid}/task`)) {
      try {
        const name = fs.readFileSync(`/proc/${p.pid}/task/${tid}/comm`, 'latin1').trim();
        if (names.includes(name)) watched.push([`${role} ${name}`, `/proc/${p.pid}/task/${tid}`]);
      } catch (e) { /* gone */ }
    }
  }
  const timer = setInterval(() => {
    const threads = {};
    for (const [name, dir] of watched) {
      try {
        const stat = fs.readFileSync(`${dir}/stat`, 'latin1');
        const [ran, queued] = fs.readFileSync(`${dir}/schedstat`, 'latin1').split(' ');
        threads[name] = { disk: stat[stat.lastIndexOf(')') + 2] === 'D', ran: ran / 1e6, queued: queued / 1e6 };
      } catch (e) { /* gone */ }
    }
    samples.push([Date.now(), threads]);
  }, 10);
  return { samples, stop: () => clearInterval(timer) };
}

/* What the watched threads did in [from, to] (the page's clock). */
function threadsIn(r, from, to) {
  const inside = (r.threads || []).filter(([t]) => t >= r.origin + from - 15 && t <= r.origin + to + 15);
  if (inside.length < 2) return 'threads not sampled';
  const first = inside[0][1], last = inside[inside.length - 1][1];
  return Object.keys(first).filter((k) => last[k]).map((k) => {
    let disk = 0;
    for (let i = 1; i < inside.length; i++) if (inside[i][1][k] && inside[i][1][k].disk) disk += inside[i][0] - inside[i - 1][0];
    return `${k}: ran ${Math.round(last[k].ran - first[k].ran)}, queued ${Math.round(last[k].queued - first[k].queued)}, disk ${Math.round(disk)}`;
  }).join('; ');
}

/* How long the empty page stood still inside [from, to], counting its gaps over two frames. */
export function witnessed(r, from, to) {
  const a = r.origin + from, b = r.origin + to;
  return (r.witness || []).reduce((n, [x, y]) => n + Math.max(0, Math.min(b, y) - Math.max(a, x)), 0);
}

/* The empty page: its gaps over two frames as `[from, to]` on the wall clock. */
async function openWitness(gl) {
  const browser = await launchChromium({ gl, vsync: true });
  const page = await browser.newPage({ viewport: { width: 640, height: 480 } });
  await page.setContent('<canvas width="320" height="240"></canvas>');
  await page.evaluate(() => {
    const ctx = document.querySelector('canvas').getContext('2d');
    window.gaps = [];
    let last = performance.now(), n = 0;
    const frame = () => {
      const t = performance.now();
      if (t - last > 40) window.gaps.push([performance.timeOrigin + last, performance.timeOrigin + t]);
      last = t;
      ctx.fillStyle = `hsl(${n++ % 360} 50% 50%)`;
      ctx.fillRect(n % 300, 100, 20, 20);
      requestAnimationFrame(frame);
    };
    requestAnimationFrame(frame);
  });
  return { gaps: () => page.evaluate(() => window.gaps), close: () => browser.close() };
}

/* `--fault`: a freeze of the page's own, for the check to catch. */
function freeze(kind) {
  if (kind === 'main') { const t = performance.now(); while (performance.now() - t < 400) { /* held */ } return; }
  const gl = document.createElement('canvas').getContext('webgl2');
  gl.canvas.width = gl.canvas.height = 2048;
  gl.viewport(0, 0, 2048, 2048);
  const p = gl.createProgram();
  for (const [type, src] of [
    [gl.VERTEX_SHADER, 'void main() { gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4. - 1., 0., 1.); }'],
    [gl.FRAGMENT_SHADER, 'uniform int n; out vec4 o; void main() { float a = gl_FragCoord.x; for (int i = 0; i < n; i++) a = sin(a + gl_FragCoord.y); o = vec4(a); }'],
  ]) {
    const sh = gl.createShader(type);
    gl.shaderSource(sh, `#version 300 es\nprecision highp float;\n${src}`);
    gl.compileShader(sh);
    gl.attachShader(p, sh);
  }
  gl.linkProgram(p);
  gl.useProgram(p);
  gl.uniform1i(gl.getUniformLocation(p, 'n'), 20000);
  gl.drawArrays(gl.TRIANGLES, 0, 3);
  gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
}

/* Runs in the page ahead of its scripts. */
function instrument([gpuDelay, syncDraws]) {
  Object.defineProperty(Navigator.prototype, 'webdriver', { get: () => false });
  const S = window.__stall = { frames: [], calls: [], tasks: [], keys: [], pictures: [], sound: [], marks: [] };
  const now = () => performance.now();
  const spin = (ms) => { const t = now(); while (now() - t < ms) { /* the GPU process's reply */ } };
  new PerformanceObserver((l) => { for (const e of l.getEntries()) S.tasks.push([e.startTime, e.duration]); })
    .observe({ entryTypes: ['longtask'] });
  const time = (o, k, name, after) => {
    const was = o[k];
    o[k] = function (...a) {
      const t = now();
      try { return was.apply(this, a); } finally {
        if (after) after(a);
        const d = now() - t;
        if (d > 15) S.calls.push([t, d, name + (d > 100 ? ' ' + (new Error().stack.split('\n').slice(2, 5).map((l) => (/at (\S+)/.exec(l) || [])[1]).join('<')) : '')]);
      }
    };
  };
  const GL = WebGL2RenderingContext.prototype;
  for (const k of Object.getOwnPropertyNames(GL)) {
    const d = Object.getOwnPropertyDescriptor(GL, k);
    if (d && typeof d.value === 'function') time(GL, k, 'gl.' + k);
  }
  if (syncDraws) {
    const ids = new WeakMap();
    let n = 0;
    const id = (o) => { if (!o) return 'none'; if (!ids.has(o)) ids.set(o, ++n); return ids.get(o); };
    for (const k of ['drawArrays', 'drawElements', 'drawArraysInstanced', 'drawElementsInstanced', 'drawRangeElements']) {
      const was = GL[k];
      GL[k] = function (...a) {
        const t = now();
        was.apply(this, a);
        this.getError();
        const d = now() - t;
        if (d > 30) {
          const at = new Error().stack.split('\n').slice(2, 6).map((l) => (/at (\S+)/.exec(l) || [])[1]).join('<');
          S.calls.push([t, d, `draw ${k} program ${id(this.getParameter(this.CURRENT_PROGRAM))} target ${id(this.getParameter(this.FRAMEBUFFER_BINDING))} blend ${this.isEnabled(this.BLEND)} cull ${this.isEnabled(this.CULL_FACE)} ${at}`]);
        }
      };
    }
  }
  let contexts = 0;
  time(HTMLCanvasElement.prototype, 'getContext', 'getContext', (a) => {
    if (gpuDelay && /webgl/.test(a[0]) && contexts++ === 0) spin(gpuDelay);
  });
  const raf = window.requestAnimationFrame.bind(window);
  const tick = (t) => { S.frames.push([now(), window.__stallScreen ? window.__stallScreen() : '']); raf(tick); };
  raf(tick);
  window.addEventListener('keydown', (e) => S.keys.push([e.timeStamp, now(), e.code]), true);
  /* The page's output as the audio thread plays it. */
  const src = `class T extends AudioWorkletProcessor { constructor() { super(); this.s = 0; this.n = 0; this.b = []; }
    process(i) { const c = i[0]; let s = 0; if (c.length) for (const ch of c) for (const v of ch) s = Math.max(s, Math.abs(v));
      this.s = Math.max(this.s, s); this.n += 128;
      if (this.n >= sampleRate / 100) { this.b.push([currentTime, this.s]); this.s = 0; this.n = 0; }
      if (this.b.length >= 10) { this.port.postMessage(this.b); this.b = []; } return true; } }
    registerProcessor('stall-tap', T);`;
  const connect = AudioNode.prototype.connect;
  const taps = new WeakMap();
  AudioNode.prototype.connect = function (to, ...r) {
    const out = connect.call(this, to, ...r);
    if (to instanceof AudioDestinationNode) {
      const ctx = to.context;
      if (!taps.has(ctx)) {
        taps.set(ctx, ctx.audioWorklet.addModule(URL.createObjectURL(new Blob([src], { type: 'text/javascript' }))).then(() => {
          const n = new AudioWorkletNode(ctx, 'stall-tap', { numberOfOutputs: 1 });
          connect.call(n, ctx.destination);
          n.port.onmessage = (e) => {
            if (S.epoch === undefined) { const s = ctx.getOutputTimestamp ? ctx.getOutputTimestamp() : null; S.epoch = s && s.performanceTime ? s.performanceTime - s.contextTime * 1e3 : now() - ctx.currentTime * 1e3; }
            for (const [t, v] of e.data) S.sound.push([S.epoch + t * 1e3, v]);
          };
          return n;
        }));
      }
      taps.get(ctx).then((n) => connect.call(this, n)).catch(() => {});
    }
    return out;
  };
}

/* Once the runtime is up: name the screen, and time the engine's own calls. */
function wrapRuntime() {
  const S = window.__stall, rt = window.__playRuntime;
  if (!rt || rt.__stalled) return !!rt;
  rt.__stalled = true;
  let screen = '', handed = '';
  window.__stallScreen = () => screen;
  const proto = Object.getPrototypeOf(rt);
  for (const k of Object.getOwnPropertyNames(proto)) {
    if (k === 'constructor' || typeof proto[k] !== 'function' || k.startsWith('__')) continue;
    const was = proto[k];
    rt[k] = function (...a) {
      const t = performance.now();
      const r = was.apply(this, a);
      const d = performance.now() - t;
      if (d > 15) S.calls.push([t, d, 'rt.' + k]);
      if (k === 'boot_title_step') screen = 'title';
      else if (k === 'boot_logos_step') screen = 'logos';
      else if (k === 'boot_continue_step') screen = 'continue';
      else if (k === 'play_run_rules_draws_json') {
        screen = 'rules';
        if (r !== handed) { handed = r; S.pictures.push(t); }
      } else if (k === 'play_load_frame') { if (r !== 'idle') screen = 'loading'; else if (screen === 'loading') screen = 'game'; }
      else if (k === 'play_new_game' || k === 'play_resume_save') S.marks.push([t, k]);
      return r;
    };
  }
  return true;
}

const say = (s) => console.log(`[start-stall-web] ${s}`);

export async function run() {
  const disc = process.env.LEGAIA_DISC_BIN;
  if (!disc || !fs.existsSync(disc)) { say('skipped: LEGAIA_DISC_BIN is not set'); return null; }
  if (!playBundle(site)) { say('skipped: no play bundle (scripts/ci/build-wasm.sh --only play)'); return null; }
  /* The driver's shader cache is a file per user: a new one makes the start a first one. In RAM:
   * the GPU process writes it, and would wait for whatever else the machine has on its disk. */
  const kept = arg('cache', '');
  if (kept) fs.mkdirSync(kept, { recursive: true });
  const cache = kept ? path.resolve(kept) : fs.mkdtempSync(path.join(fs.existsSync('/dev/shm') ? '/dev/shm' : os.tmpdir(), 'legaia-stall-'));
  process.env.__GL_SHADER_DISK_CACHE_PATH = cache;
  process.env.MESA_SHADER_CACHE_DIR = cache;
  const srv = await serveSite(site);
  const browser = await launchChromium({ gl: arg('gl', 'egl'), vsync: true });
  const witness = await openWitness(arg('gl', 'egl'));
  let watch = null;
  try {
    const page = await (await browser.newContext({ viewport: { width: 1280, height: 800 } })).newPage();
    page.on('pageerror', (e) => say(`page error: ${e.message}`));
    await page.addInitScript(instrument, [GPU_DELAY, SYNC_DRAWS]);
    if (arg('no-prepare', false)) await page.addInitScript(() => { try { localStorage.setItem('legaia-play-prewarm-title', '0'); } catch (_) {} });
    await page.goto(`http://127.0.0.1:${srv.port}/play.html`);
    if (arg('cpu-throttle', 0)) {
      const cdp = await page.context().newCDPSession(page);
      await cdp.send('Emulation.setCPUThrottlingRate', { rate: +arg('cpu-throttle') });
    }
    await page.evaluate(() => { window.__stall.disc = performance.now(); });
    await page.locator('input[type=file]').first().setInputFiles(disc);
    await page.waitForFunction(wrapRuntime, null, { timeout: 180000, polling: 20 });
    const press = async (key, ms = 60) => { await page.keyboard.down(key); await page.waitForTimeout(ms); await page.keyboard.up(key); };
    const at = (s) => page.waitForFunction((x) => window.__stallScreen && window.__stallScreen() === x, s, { timeout: 60000 });
    const toLogos = await page.evaluate(() => new Promise((done) => {
      const look = () => (window.__stallScreen() !== '' ? done(Math.round(performance.now() - window.__stall.disc)) : requestAnimationFrame(look));
      look();
    }));
    const trace = arg('trace', '');
    if (trace) {
      await browser.startTracing(page, { path: path.resolve(trace), categories: TRACED });
      /* One moment on both clocks, the trace's and the page's. */
      await page.evaluate(() => { window.__stall.marked = performance.mark('stall-clock').startTime; });
    }
    watch = watchThreads();
    await page.waitForTimeout(1800);
    await press('Enter');
    await at('title');
    await page.waitForTimeout(TITLE_WAIT);
    const picked = await page.evaluate(() => performance.now());
    await press('Enter');
    await at('rules');
    const shot = arg('shots', '');
    for (let t = 0, n = 0; t < RULES_WAIT; t += 400, n++) {
      await page.waitForTimeout(340);
      await press(n % 2 ? 'ArrowUp' : 'ArrowDown');
      if (n === 7 && arg('fault', '')) await page.evaluate(freeze, arg('fault'));
      if (shot && n === 1) await page.screenshot({ path: path.join(shot, 'rules.png') });
    }
    await page.waitForTimeout(600);
    const begun = await page.evaluate(() => performance.now());
    if (trace) await browser.stopTracing();
    await press('Enter');
    await page.waitForTimeout(500);
    if (shot) await page.screenshot({ path: path.join(shot, 'loading.png') });
    await at('game');
    await page.waitForTimeout(6000);
    if (shot) await page.screenshot({ path: path.join(shot, 'game.png') });
    const raw = await page.evaluate(() => ({ ...window.__stall, origin: performance.timeOrigin }));
    raw.threads = watch.samples;
    raw.witness = await witness.gaps();
    return { gl: await rendererString(page), toLogos, picked, begun, ...raw };
  } finally {
    if (watch) watch.stop();
    await witness.close();
    await browser.close();
    srv.stop();
    if (!kept) fs.rmSync(cache, { recursive: true, force: true });
  }
}

/* The stretches of `sound` quieter than `floor`, inside [from, to]. */
export function holes(sound, from, to, floor = 1e-4) {
  const out = [];
  let since = null;
  for (const [t, v] of sound) {
    if (t < from || t > to) continue;
    if (v <= floor) { if (since === null) since = t; } else if (since !== null) { out.push([since, t - since]); since = null; }
  }
  if (since !== null) out.push([since, to - since]);
  return out;
}

export function judge(r) {
  const gaps = {};
  for (let i = 1; i < r.frames.length; i++) {
    const [t, screen] = r.frames[i];
    if (!screen) continue;
    const held = t - r.frames[i - 1][0];
    const g = gaps[screen] = gaps[screen] || { frames: 0, longest: 0, over100: 0, stood: 0 };
    g.frames++;
    if (held > g.longest) { g.longest = held; g.at = t - held - r.picked; }
    if (held > 100) { g.over100++; g.stood += held; }
  }
  /* A press is answered by the first picture that differs after it, counted from the press itself
   * and not from when the page got round to it. */
  const rules = r.keys.filter(([t, , code]) => /^Arrow/.test(code) && t > r.picked && t < r.begun);
  const answers = rules.map(([t], i) => {
    const until = i + 1 < rules.length ? rules[i + 1][0] : r.begun;
    const p = r.pictures.find((x) => x > t && x < until + 50);
    return p === undefined ? null : p - t;
  });
  const firstGame = r.frames.find(([t, s]) => t > r.begun && s === 'game');
  const hole = holes(r.sound, r.picked, r.begun).reduce((a, h) => (h[1] > a[1] ? h : a), [0, 0]);
  const after = holes(r.sound, r.begun, firstGame ? firstGame[0] : r.begun).reduce((a, h) => (h[1] > a[1] ? h : a), [0, 0]);
  return {
    gl: r.gl, gaps, answers: answers.map((a) => (a === null ? null : Math.round(a))),
    worstAnswer: Math.max(0, ...answers.map((a) => (a === null ? Infinity : a))),
    musicHole: { ms: hole[1], at: hole[0] - r.picked }, loadHole: { ms: after[1], at: after[0] - r.begun },
    beginToGame: firstGame ? firstGame[0] - r.begun : null,
    toLogos: r.toLogos,
    longestTask: r.tasks.filter(([t]) => t > r.picked).reduce((a, x) => (x[1] > a[1] ? x : a), [r.picked, 0]).map((v, i) => (i ? v : v - r.picked)),
    blockers: r.calls.filter(([t, d]) => t > r.picked - 3000 && d > 30).map(([t, d, n]) => `${Math.round(t - r.picked)}ms ${n} ${Math.round(d)}ms`),
  };
}

/* Every freeze and hole past the limits, as `{ text, machine }`. A hole is the machine's when it
 * goes with a freeze that is, or with one of the empty page's. */
export function faults(r, v) {
  const out = [];
  const judged = (text, from, to, need) => {
    const shared = witnessed(r, from, to);
    out.push({ text: `${text} (the empty page stood still for ${Math.round(shared)} ms of it; ${threadsIn(r, from, to)})`, machine: shared >= need });
  };
  for (let i = 1; i < r.frames.length; i++) {
    const [t, screen] = r.frames[i], from = r.frames[i - 1][0];
    if (!['title', 'rules', 'continue'].includes(screen) || t - from <= MAX_GAP_MS) continue;
    judged(`the ${screen} screen stood still for ${Math.round(t - from)} ms at ${Math.round(from - r.picked)}`, from, t, MACHINE_SHARE * (t - from));
  }
  if (v.musicHole.ms > MAX_HOLE_MS) {
    const at = v.musicHole.at + r.picked, to = at + v.musicHole.ms;
    judged(`the music stopped for ${Math.round(v.musicHole.ms)} ms at ${Math.round(v.musicHole.at)} on the rules screen`, at - 200, to, MACHINE_SHARE * v.musicHole.ms);
  }
  return out;
}

function report(r, v) {
  say(`GL: ${v.gl}`);
  if (process.platform !== 'win32') say(`load average ${os.loadavg().map((x) => x.toFixed(1)).join(' ')}`);
  for (const [s, g] of Object.entries(v.gaps)) {
    say(`${s.padEnd(8)} ${String(g.frames).padStart(5)} frames, longest gap ${Math.round(g.longest)} ms (at ${Math.round(g.at)} ms from New Game), ${g.over100} over 100 ms, ${Math.round(g.stood)} ms of them`);
  }
  const still = (r.witness || []).map(([a, b]) => [a - r.origin, b - a]).filter(([a, d]) => a > r.picked - TITLE_WAIT && a < r.begun && d > 100);
  say(`empty page: ${still.length} over 100 ms under the title and the rules: ${still.map(([a, d]) => `${Math.round(d)} at ${Math.round(a - r.picked)}`).join(', ') || 'none'}`);
  say(`disc picked to the logos: ${v.toLogos} ms`);
  say(`rules: presses answered after ${v.answers.join(', ')} ms`);
  say(`music: longest hole ${Math.round(v.musicHole.ms)} ms (at ${Math.round(v.musicHole.at)}) from New Game to Begin, ${Math.round(v.loadHole.ms)} ms from Begin to the game's first frame`);
  say(`Begin to the game's first frame: ${v.beginToGame === null ? 'never' : Math.round(v.beginToGame) + ' ms'}`);
  say(`longest main-thread task ${Math.round(v.longestTask[1])} ms (at ${Math.round(v.longestTask[0])})`);
  say(`calls over 30 ms: ${v.blockers.join('; ') || 'none'}`);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const check = !!arg('check', false);
  for (let n = 1; ; n++) {
    const r = await run();
    if (!r) break;
    const v = judge(r);
    if (arg('json', '')) fs.writeFileSync(arg('json'), JSON.stringify({ verdict: v, raw: r }));
    report(r, v);
    if (!check) break;
    const bad = faults(r, v);
    for (const b of bad) say(`${b.machine ? 'MACHINE' : 'FAIL'} ${b.text}`);
    if (bad.some((b) => !b.machine)) process.exit(1);
    if (!bad.length) { say('ok'); break; }
    if (n === TRIES) { say(`not judged: the machine held the browser up in all ${TRIES} runs`); process.exit(2); }
    say(`run ${n} was held up by the machine; running again`);
  }
}
