#!/usr/bin/env node
// The custom game modes page's Play in 3D, for every game the sample pack lays out.
//
//   scripts/ci/pack-modes-web.mjs [--site site] [--gl egl|swiftshader] [--only id,id] [--shots dir]
//
// Loads the disc on modes.html as a visitor does and presses each card, three at a time. The game
// has to hold the seat once its map is in, and still hold it two seconds later: an entry clears the
// seat, so a game seated too early leaves the player walking about the map. One more run picks a
// second game on the play page while the first one's map loads.
//
// `navigator.webdriver` reads false: with it the page loads a map in one call, without the loading
// window, and a game seated too early passes. Needs LEGAIA_DISC_BIN and a built bundle; without
// them it says so and passes.

import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';
import { launchChromium, playBundle, serveSite } from './browser-session.mjs';

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const arg = (name, or) => { const i = process.argv.indexOf(name); return i < 0 ? or : process.argv[i + 1]; };
const site = path.resolve(arg('--site', path.join(REPO, 'site')));
const shots = arg('--shots', '');
const only = arg('--only', '').split(',').filter(Boolean);
const AT_ONCE = 3, ENTER_MS = 60000, HOLD_MS = 2000;

if (!process.env.LEGAIA_DISC_BIN) { console.log('pack modes: [skip] LEGAIA_DISC_BIN unset'); process.exit(0); }
if (!playBundle(site)) { console.log('pack modes: [skip] no play bundle built'); process.exit(0); }
if (shots) fs.mkdirSync(shots, { recursive: true });

const { port, stop } = await serveSite(site);
const browser = await launchChromium({ gl: arg('--gl', 'egl'), vsync: true });
const ctx = await browser.newContext({ viewport: { width: 1280, height: 900 } });
await ctx.addInitScript(() => Object.defineProperty(navigator, 'webdriver', { get: () => false }));
const url = `http://127.0.0.1:${port}/modes.html`;

/* What the framed play page runs: `seated` is the name of the game on the seat. */
const read = (frame) => frame.evaluate(() => {
  let open = false;
  try { open = JSON.parse(window.__playRuntime.play_pack_modes_json()).open; } catch (e) { /* no engine yet */ }
  const map = window.__playState && window.__playState.expansion_map;
  return { open, entered: !!window.__playState, map: (map && map.id) || '', says: document.getElementById('play-status').textContent };
}).catch(() => null);
const framed = (page) => page.frames().find((f) => /\/play\.html/.test(f.url()));
async function until(page, ok, ms) {
  let last = null;
  for (const t0 = Date.now(); Date.now() - t0 < ms;) {
    const frame = framed(page);
    last = (frame && await read(frame)) || last;
    if (last && ok(last)) return last;
    await page.waitForTimeout(100);
  }
  return last;
}

async function play(game, then) {
  const page = await ctx.newPage();
  try {
    await page.goto(url);
    await page.waitForSelector(`[data-play3d="${game.id}"]:not([disabled])`, { timeout: ENTER_MS });
    await page.click(`[data-play3d="${game.id}"]`);
    let want = game;
    if (then) {
      /* The second pick lands while the first one's map loads. */
      await page.waitForFunction(() => {
        const w = document.getElementById('gm-3d-frame').contentWindow;
        return w.document.querySelector && w.document.querySelector('[data-pack-mode]') && /^Entering/.test(w.document.getElementById('play-status').textContent);
      }, null, { timeout: ENTER_MS, polling: 20 });
      const early = await framed(page).evaluate((id) => {
        const loading = !window.__playState;
        document.querySelector(`[data-pack-mode="${id}"]`).click();
        return loading;
      }, then.id);
      if (!early) return `${game.id}: its map was in before ${then.id} could be picked, nothing was tested`;
      want = then;
    }
    const there = (s) => s.entered && (!want.map || s.map === want.map);
    const got = await until(page, (s) => there(s) && s.open, ENTER_MS);
    if (!got || !there(got)) return `${want.id}: its map never came (${got ? got.says : 'no page'})`;
    if (!got.open) return `${want.id}: the map is in and no game is on it`;
    await page.waitForTimeout(HOLD_MS);
    const later = await read(framed(page));
    if (shots) await page.locator('#gm-3d-frame').screenshot({ path: path.join(shots, `${then ? 'second-' : ''}${want.id}.png`) });
    return later && later.open ? '' : `${want.id}: the game left its seat by itself`;
  } catch (e) {
    return `${game.id}: ${String(e).split('\n')[0]}`;
  } finally {
    await page.close();
  }
}

const failures = [];
let played = 0;
try {
  const page = await ctx.newPage();
  await page.goto(url);
  await page.waitForFunction(() => window.__gm && window.__gm.modes().length, null, { timeout: ENTER_MS });
  await page.setInputFiles('#gm-file', process.env.LEGAIA_DISC_BIN);
  await page.waitForSelector('[data-play3d]:not([disabled])', { timeout: 120000 });
  const games = (await page.evaluate(() => window.__gm.modes().map(({ id, map, scene }) => ({ id, map, scene }))))
    .filter((g) => (g.map || g.scene) && (!only.length || only.includes(g.id)));
  await page.close();
  const runs = games.map((g) => [g]);
  const maps = games.filter((g) => g.map);
  const other = maps.find((g) => g.map !== maps[0].map);
  if (other) runs.push([maps[0], other]);
  await Promise.all(Array.from({ length: AT_ONCE }, async () => {
    while (runs.length) {
      const bad = await play(...runs.shift());
      played++;
      if (bad) failures.push(bad);
    }
  }));
  if (!games.length) failures.push('the page lists no game');
} finally {
  await browser.close();
  stop();
}
for (const f of failures) console.log(`FAIL ${f}`);
console.log(`pack modes: ${played - failures.length} of ${played} picks started their game`);
process.exit(failures.length ? 1 : 0);
