#!/usr/bin/env node
// The play page's loading window against a start that replaces another.
//
//   scripts/ci/play-loading-check.mjs
//
// Runs site/js/play-loading.js as the page does, over a stand-in engine that keeps the one
// window both loads share (`LoadWindow`'s states), and no browser. A load that gave way must
// leave that window alone: not mark it loaded, not fail it, not start its own game.

import assert from 'assert';
import fs from 'fs';
import path from 'path';
import vm from 'vm';
import { fileURLToPath } from 'url';

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const tick = (ms) => new Promise((r) => setTimeout(r, ms));

function page(webdriver = false, search = '') {
  const raf = (f) => setTimeout(() => f(performance.now()), 2);
  const canvas = () => ({ style: {}, setAttribute() {}, addEventListener() {}, remove() {}, after() {},
    width: 320, height: 240, getContext: () => ({ fillRect() {} }) });
  const window = { addEventListener() {}, removeEventListener() {}, LegaiaAtlasBlitter: class { blit() {} } };
  vm.runInNewContext(fs.readFileSync(path.join(REPO, 'site/js/play-loading.js'), 'utf8'), {
    window, document: { createElement: canvas }, performance, setTimeout, requestAnimationFrame: raf,
    cancelAnimationFrame: clearTimeout, console: { warn() {} }, Promise, Set, Math, JSON,
    navigator: { webdriver }, location: { search }, URLSearchParams,
  });
  return { run: window.LegaiaPlayLoading.run, allowed: window.LegaiaPlayLoading.allowed, over: canvas() };
}

/* The engine's half: one window, and the calls it was given. */
function engine() {
  const e = { state: 'idle', done: false, calls: [], held: [], cuts: 0 };
  e.rt = {
    play_load_frame() {
      if (e.state === 'leave') e.state = 'idle';
      else if (e.state === 'hold' && e.done) e.state = 'leave';
      return e.state;
    },
    play_load_done() { e.calls.push('done'); e.done = true; },
    play_load_fail() { e.calls.push('fail'); e.state = 'failed'; },
    play_load_dismiss() { e.state = 'idle'; },
    play_load_hold_audio(ms) { e.held.push(ms); }, play_load_cut_audio() { e.cuts++; }, play_load_progress() {},
    play_load_draws_json: () => '{"open":false}',
    play_menu_font_dims: () => [1, 1], play_menu_font_rgba: () => [], play_menu_has_chrome: () => false,
  };
  e.begin = () => { e.state = 'hold'; e.done = false; };
  return e;
}

/* A load whose second step is `last`, replaced after its first by one of three steps. */
async function replacedBy(last) {
  const { run, over } = page();
  const e = engine();
  let live = 1, left = [];
  e.begin();
  const a = run(e.rt, { over, alive: () => live === 1, onLeave: () => left.push('a'), steps: [() => tick(20), last] });
  await tick(5);
  live = 2;
  e.begin();
  let steps = 0;
  const slow = () => { steps++; return tick(30); };
  const b = run(e.rt, { over, alive: () => live === 2, steps: [slow, slow, slow],
    onLeave: () => { assert.equal(steps, 3, 'the window leaves once its own load is done'); left.push('b'); } });
  assert.equal(await a, 'replaced');
  assert.equal(await b, 'done');
  assert.deepEqual(left, ['b']);
  assert.deepEqual(e.calls, ['done']);
}

await replacedBy(() => { throw new Error('a replaced load runs no further step'); });

{
  /* A step that rejects once its load has been replaced says nothing on the other's window. */
  const { run, over } = page();
  const e = engine();
  let live = true;
  e.begin();
  const a = run(e.rt, { over, alive: () => live, onError: () => assert.fail('reported'),
    steps: [() => tick(20).then(() => { throw new Error('late'); })] });
  await tick(5);
  live = false;
  assert.equal(await a, 'replaced');
  await tick(40);
  assert.deepEqual(e.calls, []);
}

/* A visitor's load has the window; an automated browser's only when it asks. */
{
  const rt = { play_load_window_allowed: () => true };
  assert.equal(page().allowed(rt), true);
  assert.equal(page(true).allowed(rt), false);
  assert.equal(page(true, '?load-window=1').allowed(rt), true);
}

/* A first load holds the page for seconds at a time: the music is queued that deep before
 * each step, and what is left of it is cut as the window goes. */
{
  const { run, over } = page();
  const e = engine();
  e.begin();
  const depths = [];
  const step = () => { depths.push(Math.max(...e.held)); return tick(5); };
  assert.equal(await run(e.rt, { over, cold: true, alive: () => true,
    steps: [step, step, () => { e.rt.play_load_done(); }] }), 'done');
  assert.ok(depths[0] >= 3000, `the first step runs on ${depths[0]} ms of music`);
  assert.equal(e.cuts, 1);
}

console.log('[play-loading-check] ok');
