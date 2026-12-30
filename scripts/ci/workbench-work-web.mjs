#!/usr/bin/env node
// How much work the expansion workbench's 3D preview does on the sample pack's heaviest map,
// counted rather than timed, so a loaded machine gives the same answer.
//
//   scripts/ci/workbench-work-web.mjs [--site site] [--map isles_thornwood] [--from isles_beach]
//
// Opens the sample pack over the disc named by LEGAIA_DISC_BIN, opens `--from` and then
// `--map`, goes back and forth between them once, turns the camera, paints one tile and takes it back, moves
// every prop, and fails when:
//
//   - a frame of the turning camera makes more draw calls, or uploads more, than the limit:
//     the standing blended prims have left their pooled buffer;
//   - the repainted tile sends more than a few meshes to the GPU: the rebuild has stopped
//     keeping the meshes it did not change;
//   - the opaque meshes run the vertex shader for more than their distinct vertices;
//   - a turning camera sorts the blended prims every frame, or leaves display frames out
//     after a slow one;
//   - opening the map sends the GPU corner words no draw reads, or opening it a second
//     time sends its meshes again;
//   - a camera that stands still goes on uploading index lists: the blend order it had is
//     not kept;
//   - the map opens, or the repainted tile is rebuilt, in fewer slices than the limit: the
//     build holds the editor's thread;
//   - one painted tile fills more than a few cells of the 2D painter;
//   - the page reads a picture back from the GPU in place, which waits for it;
//   - the maps next door are prepared while the editor camera is on;
//   - an edit the frame was too busy to take is not sent again;
//   - moved props, animated ones among them, rebuild the map;
//   - the undone edit leaves the pack other than it was.
//
// Prints each count with its limit. Skips without the disc or a built site/wasm bundle.

import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';
import { launchChromium, playBundle, serveSite } from './browser-session.mjs';

const arg = (name, dflt) => {
  const i = process.argv.indexOf('--' + name);
  return i < 0 ? dflt : process.argv[i + 1];
};
const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const site = path.resolve(arg('site', path.join(REPO, 'site')));
const MAP = arg('map', 'isles_thornwood');
const FROM = arg('from', 'isles_beach');
const disc = process.env.LEGAIA_DISC_BIN;
if (!disc || !fs.existsSync(disc) || !playBundle(site)) {
  console.log('[skip] workbench-work-web needs LEGAIA_DISC_BIN and a built site/wasm bundle');
  process.exit(0);
}

// About twice what the map needs: a frame without the pooled buffer makes some 50 000 draw
// calls, and a rebuild that keeps no mesh uploads all four hundred.
const LIMITS = {
  'draw calls a frame': 3500,
  'MB uploaded a frame': 8,
  'MB uploaded by the opening': 230,
  'MB uploaded by the second opening': 60,
  'meshes uploaded by the second opening': 60,
  'percent of the vertices left once shared': 45,
  'blend orders made in 12 turning frames': 3,
  'meshes uploaded by one repainted tile': 24,
  'painter fills for one repainted tile': 200,
};
const MIN_SLICES = 12;
/** How long to wait for the page before calling a build lost. The checks count work, not
 * time, and a computer busy with other gates has taken over a minute to open the map. */
const WAIT_MS = 180000;
const MIN_EDIT_SLICES = 4;

const srv = await serveSite(site);
const browser = await launchChromium();
let failed = 0;
const check = (name, got, ok, limit) => {
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${name}: ${got} (${limit})`);
  if (!ok) failed++;
};
try {
  const ctx = await browser.newContext({ viewport: { width: 1400, height: 900 } });
  // The page under test is the visitor's, not the one an automated browser gets.
  await ctx.addInitScript(() => {
    Object.defineProperty(Navigator.prototype, 'webdriver', { get: () => false, configurable: true });
    const C = window.__work = { draws: 0, bytes: 0, index: 0, reads: 0, fills: 0, slices: 0 };
    const gl = WebGL2RenderingContext.prototype;
    const count = (name, f) => {
      const inner = gl[name];
      gl[name] = function (...a) { f(a); return inner.apply(this, a); };
    };
    for (const n of ['drawArrays', 'drawElements', 'drawArraysInstanced', 'drawElementsInstanced']) count(n, () => { C.draws++; });
    count('bufferData', (a) => {
      C.bytes += (a[1] && a[1].byteLength) || 0;
      if (a[0] === gl.ELEMENT_ARRAY_BUFFER) C.index += (a[1] && a[1].byteLength) || 0;
    });
    // Into an array, the read waits for the GPU; into a buffer it does not.
    count('readPixels', (a) => { if (ArrayBuffer.isView(a[6])) C.reads++; });
    const fill = CanvasRenderingContext2D.prototype.fillRect;
    CanvasRenderingContext2D.prototype.fillRect = function (...a) { C.fills++; return fill.apply(this, a); };
    count('bufferSubData', (a) => { C.bytes += (a[2] && a[2].byteLength) || 0; });
    window.addEventListener('message', (e) => { if (e.data && e.data.type === 'xw-progress') C.slices++; });
  });
  const page = await ctx.newPage();
  page.on('pageerror', (e) => { console.log('FAIL page error:', e.message); failed++; });
  await page.goto(`http://127.0.0.1:${srv.port}/tooling/expansion-workbench.html`);
  await page.waitForFunction(() => window.__xwState && window.__xwState.preview);
  await page.setInputFiles('#xw-file', disc);
  await page.waitForFunction(() => window.__xwValidator.ready, null, { timeout: 180000 });
  await page.evaluate(() => document.querySelector('#xw-sample').click());
  await page.waitForFunction(() => window.__xwState.preview.state().last, null, { timeout: 180000 });
  const settled = (map, after) => page.waitForFunction(([map, after]) => {
    const s = window.__xwState.preview.state();
    return s.last.ok && s.last.map === map && s.last.n > after && !s.dirty && !s.building;
  }, [map, after], { timeout: 180000 });
  const builds = () => page.evaluate(() => window.__xwState.preview.state().last.n);
  const open = async (map) => {
    await page.evaluate((m) => window.__xwCtx.jump({ path: `maps/${m}.toml`, field: null }), map);
    await settled(map, 0);
  };
  const frame = page.frames().find((f) => f.url().includes('xwpreview'));
  await open(FROM);
  await frame.evaluate(() => {
    const W = window.__work;
    const v = window.__xwView();
    const R = Object.getPrototypeOf(v.renderer);
    const upload = R.uploadSceneMesh;
    W.meshes = 0;
    R.uploadSceneMesh = function (...a) { W.meshes++; return upload.apply(this, a); };
    W.preload = null;
    const rt = Object.getPrototypeOf(v.rt);
    const set = rt.expansion_set_preload;
    const step = rt.step_expansion_reload;
    W.steps = 0;
    if (step) rt.step_expansion_reload = function (...a) { W.steps++; return step.apply(this, a); };
    if (set) rt.expansion_set_preload = function (on) { W.preload = on; return set.call(this, on); };
  });
  await page.evaluate(() => { window.__work.slices = 0; });
  const under = (name, got) => check(name, got, got <= LIMITS[name] && got > 0, `at most ${LIMITS[name]}`);
  // Until every mesh asked for has its shared vertices (a base without them never does).
  const shared = () => frame.waitForFunction(() => {
    const r = window.__xwView().renderer;
    return r._weldList && !r._weldList.length && !r._weldWant.size;
  }, null, { timeout: WAIT_MS });
  const sent = async (map) => {
    await frame.evaluate(() => { window.__work.bytes = 0; window.__work.meshes = 0; });
    await open(map);
    return frame.evaluate(() => ({ mb: Math.round(window.__work.bytes / 1e6), meshes: window.__work.meshes }));
  };
  const first = await sent(MAP);
  const slices = await page.evaluate(() => window.__work.slices);
  check('slices the map opened in', slices, slices >= MIN_SLICES, `at least ${MIN_SLICES}`);

  under('MB uploaded by the opening', first.mb);
  await shared();
  await open(FROM);
  const second = await sent(MAP);
  under('MB uploaded by the second opening', second.mb);
  under('meshes uploaded by the second opening', second.meshes);
  await shared();
  under('percent of the vertices left once shared', await frame.evaluate(() => {
    const v = window.__xwView();
    let all = 0, left = 0;
    for (const id of new Set(v.staticDraws.map((d) => d.meshId))) {
      const m = v.renderer.sceneMeshes.get(id);
      all += m.indexCount;
      left += m.weld ? m.weld.verts : m.indexCount;
    }
    return Math.round(100 * left / all);
  }));
  // The picture's own frames, each made slow: a display frame left out is a tick that draws nothing.
  const turn = await frame.evaluate(async () => {
    const v = window.__xwView();
    const R = v.renderer;
    const proto = Object.getPrototypeOf(R);
    let draws = 0, ticks = 0, orders = 0;
    const draw = R.renderAssembled, order = proto._orderSemiWhole;
    R.renderAssembled = function (...a) {
      draws++;
      const t = performance.now();
      while (performance.now() - t < 20);
      return draw.apply(this, a);
    };
    proto._orderSemiWhole = function (...a) { orders++; return order.apply(this, a); };
    const inner = v._frame;
    v._frame = function (...a) { ticks++; v.cam.yaw += 0.002; return inner.apply(this, a); };
    await new Promise((go) => { const f = () => (draws >= 4 ? go() : requestAnimationFrame(f)); f(); });
    draws = ticks = 0;
    await new Promise((go) => { const f = () => (ticks >= 12 ? go() : requestAnimationFrame(f)); f(); });
    const left = ticks - draws;
    v._frame = inner;
    R.renderAssembled = draw;
    // The same turn by hand, off the clock: a slow machine's 250 ms are no fewer frames.
    v.stop();
    const now = performance.now;
    const at = performance.now();
    performance.now = () => at;
    R._turn = null;
    orders = 0;
    try {
      for (let i = 0; i < 12; i++) { v.cam.yaw += 0.002; v.drawHeldFrame(); }
    } finally { performance.now = now; }
    proto._orderSemiWhole = order;
    v.start();
    return { left, orders };
  });
  check('display frames a turning camera left out', turn.left, turn.left === 0, 'none');
  under('blend orders made in 12 turning frames', turn.orders);

  const cam = await frame.evaluate(async () => {
    const v = window.__xwView();
    const W = window.__work;
    v.stop();
    let draws = 0, bytes = 0;
    const N = 12;
    for (let i = 0; i <= N; i++) {
      v.cam.yaw += 0.05;
      // A tick or none, as the clock has it; the first frame seats what the turn needs.
      const d = W.draws, b = W.bytes;
      v.drawHeldFrame();
      if (i) { draws = Math.max(draws, W.draws - d); bytes = Math.max(bytes, W.bytes - b); }
      await new Promise((r) => setTimeout(r, 0));
    }
    // The camera at rest: the frames after the first two find their order kept.
    let still = 0;
    for (let i = 0; i < 12; i++) {
      const x = W.index;
      v.drawHeldFrame();
      if (i >= 6) still += W.index - x;
      await new Promise((r) => setTimeout(r, 0));
    }
    v.start();
    return { draws, mb: +(bytes / 1e6).toFixed(2), still };
  });
  under('draw calls a frame', cam.draws);
  under('MB uploaded a frame', cam.mb);
  check('index bytes uploaded by a still camera', cam.still, cam.still < 100000, 'under 100000');

  const packJson = () => page.evaluate(() => JSON.stringify(window.__xwState.pack));
  const before = await packJson();
  const edit = async (f) => {
    const n = await builds();
    await page.evaluate(f);
    await settled(MAP, n);
  };
  await frame.evaluate(() => { window.__work.meshes = 0; window.__work.steps = 0; });
  await page.evaluate(() => { window.__work.fills = 0; });
  await edit(() => {
    const S = window.__xwState;
    const m = S.pack.maps[S.preview.state().map];
    const keys = Object.keys(m.tiles.legend).filter((k) => m.tiles.legend[k].walls !== 'all');
    const r = m.tiles.rows.length >> 1;
    const row = [...m.tiles.rows[r]];
    const c = row.length >> 1;
    row[c] = keys.find((k) => k !== row[c]);
    m.tiles.rows[r] = row.join('');
    window.__xwCtx.changed(true);
  });
  under('meshes uploaded by one repainted tile', await frame.evaluate(() => window.__work.meshes));
  under('painter fills for one repainted tile', await page.evaluate(() => window.__work.fills));
  const steps = await frame.evaluate(() => window.__work.steps);
  check('slices the repainted tile was rebuilt in', steps, steps >= MIN_EDIT_SLICES, `at least ${MIN_EDIT_SLICES}`);
  await edit(() => window.__xwCtx.undo());
  check('the pack after the undo', (await packJson()) === before ? 'as it was' : 'changed', (await packJson()) === before, 'as it was');
  // The frame turns the first build down, as it does in a fight or a cutscene.
  await frame.evaluate(() => {
    const V = Object.getPrototypeOf(window.__xwView());
    const inner = V.reloadExpansionSlices;
    V.reloadExpansionSlices = function* (...a) {
      V.reloadExpansionSlices = inner;
      return { ok: false, busy: true, errors: [] };
    };
  });
  const n = await builds();
  await page.evaluate(() => {
    const S = window.__xwState, rows = S.pack.maps[S.preview.state().map].tiles.rows;
    rows[0] = rows[0].slice(1) + rows[0][0];
    rows[1] = [...rows[1]].reverse().join('');
    window.__xwCtx.changed(true);
  });
  const asked = Date.now();
  const arrived = await page.waitForFunction((n) => {
    const s = window.__xwState.preview.state();
    return s.last.n > n + 1 && s.last.ok;
  }, n, { timeout: WAIT_MS }).then(() => true, () => false);
  console.log(`     that edit took ${Date.now() - asked} ms`);
  check('an edit made while the frame was busy', arrived ? 'built' : 'never built', arrived, 'built');
  if (arrived) await edit(() => window.__xwCtx.undo());
  // A dropped prop, with the defaults its form and the drag write into it.
  const built = await builds();
  const moves = await page.evaluate(async () => {
    const S = window.__xwState;
    const m = S.pack.maps[S.preview.state().map];
    const moved = m.props.filter((p) => !p.on && !m.props.some((q) => q.on === p.id));
    for (const p of moved) {
      const o = p.offset || [0, 0, 0];
      p.offset = [o[0] + 8, o[1], o[2]];
      p.rotation = p.rotation || [0, 0, 0];
      p.gone = p.gone || {};
    }
    window.__xwCtx.changed(true);
    for (let i = 0; i < 100 && !S.preview.state().lastMove; i++) await new Promise((r) => setTimeout(r, 50));
    const last = S.preview.state().lastMove;
    return { want: moved.length, got: last && last.ok ? last.props : 0 };
  });
  check('props moved in place', moves.got, moves.got === moves.want && moves.got > 0, `all ${moves.want}`);
  const again = (await builds()) - built;
  check('rebuilds for the moved props', again, again === 0, 'none');
  const reads = await page.evaluate(() => window.__work.reads);
  check('pictures the page read back in place', reads, reads === 0, 'none');
  // Test play turns it on; coming back to the editor turns it off.
  const mode = (m) => page.evaluate((m) => {
    const f = document.querySelector('.xw-3d-frame');
    f.contentWindow.postMessage({ type: 'xw-camera', mode: m }, location.origin);
    return new Promise((r) => setTimeout(r, 200));
  }, m);
  await mode('player');
  const walking = await frame.evaluate(() => window.__work.preload);
  check('maps next door prepared in Test play', walking, walking === true, 'true');
  await mode('orbit');
  const preload = await frame.evaluate(() => window.__work.preload);
  check('maps next door prepared under the editor camera', preload, preload === false, 'false');
} finally {
  await browser.close();
  srv.stop();
}
process.exit(failed ? 1 : 0);
