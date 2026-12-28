#!/usr/bin/env node
// What a visitor does on the site's interactive pages, with a disc and in a hurry.
//
//   scripts/ci/site-flows-web.mjs [--site site] [--gl egl|swiftshader] [--only name,name] [--shots dir]
//
// Each flow below is one sentence about the site that has to hold when somebody clicks twice, picks
// a second thing while the first still loads, gives the page a wrong file or goes back. They run
// three at a time on real clicks and keys, and each asks the page what it is doing afterwards.
//
// `navigator.webdriver` reads false: with it the play page loads a map in one call and takes no
// press before a screen is up, which hides most of what these flows are for. Needs LEGAIA_DISC_BIN
// and a built bundle; without them it says so and passes.

import fs from 'fs';
import os from 'os';
import path from 'path';
import { fileURLToPath } from 'url';
import { launchChromium, playBundle, serveSite } from './browser-session.mjs';

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const arg = (name, or) => { const i = process.argv.indexOf(name); return i < 0 ? or : process.argv[i + 1]; };
const site = path.resolve(arg('--site', path.join(REPO, 'site')));
const shots = arg('--shots', '');
const only = arg('--only', '').split(',').filter(Boolean);
const AT_ONCE = 3, WAIT_MS = 60000;
const DISC = process.env.LEGAIA_DISC_BIN;

if (!DISC) { console.log('site flows: [skip] LEGAIA_DISC_BIN unset'); process.exit(0); }
if (!playBundle(site)) { console.log('site flows: [skip] no play bundle built'); process.exit(0); }
if (shots) fs.mkdirSync(shots, { recursive: true });

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'site-flows-'));
const WRONG = path.join(tmp, 'holiday.bin');
fs.writeFileSync(WRONG, Buffer.alloc(3 << 20, 0x5a));

const { port, stop } = await serveSite(site);
const base = `http://127.0.0.1:${port}/`;
const browser = await launchChromium({ gl: arg('--gl', 'egl'), vsync: true });
async function visitor() {
  const ctx = await browser.newContext({ viewport: { width: 1280, height: 900 }, acceptDownloads: true });
  await ctx.addInitScript(() => Object.defineProperty(navigator, 'webdriver', { get: () => false }));
  return ctx;
}

function must(ok, what) { if (!ok) throw new Error(what); }
async function until(what, ask, ms = WAIT_MS) {
  for (const t0 = Date.now(); Date.now() - t0 < ms;) {
    const got = await Promise.resolve().then(ask).catch(() => null);
    if (got) return got;
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error(`never happened: ${what}`);
}
async function openPage(ctx, at, pages = []) {
  const page = await ctx.newPage();
  pages.push(page);
  page.on('dialog', (d) => d.accept().catch(() => {}));
  await page.goto(base + at);
  return page;
}

/* The play page's runtime, on the page or in the frame another page holds it in. */
const framed = (page) => page.frames().find((f) => f !== page.mainFrame() && /\/play\.html/.test(f.url()));
const game = (at) => at.evaluate(() => {
  const rt = window.__playRuntime;
  if (!rt) return null;
  const s = JSON.parse(rt.state_json());
  return {
    mode: s.mode, scene: s.scene, x: s.player && s.player.x, z: s.player && s.player.z,
    title: rt.boot_title_is_active(), naming: rt.name_entry_is_active(), entered: !!window.__playState,
    moded: JSON.parse(rt.play_pack_modes_json()).open,
  };
});
async function toTitle(page) {
  await page.waitForFunction(() => window.__playRuntime, null, { timeout: WAIT_MS });
  await until('the title', async () => {
    if ((await game(page)).title) return true;
    await page.keyboard.press('Enter', { delay: 60 });
    await page.waitForTimeout(500);
    return false;
  });
}
async function pick(page, scene) {
  if (await page.evaluate(() => document.getElementById('play-scene-card').hidden)) await page.click('.play-dock-btn[data-panel=scene]');
  await page.click(`#play-scene-list [data-scene="${scene}"]`);
}
async function walks(page, scene) {
  await until(`${scene} on screen`, async () => { const s = await game(page); return s.entered && s.scene === scene && s.mode === 'Field'; });
  await page.locator('#play-canvas').focus();
  /* The scene fades in first, and one side or another may be a wall. */
  const from = await game(page), keys = ['ArrowDown', 'ArrowUp', 'ArrowLeft', 'ArrowRight'];
  for (let i = 0; i < 24; i++) {
    await page.keyboard.down(keys[i % 4]);
    await page.waitForTimeout(500);
    await page.keyboard.up(keys[i % 4]);
    const now = await game(page);
    if (now.x !== from.x || now.z !== from.z) return;
  }
  throw new Error(`${scene} is up and the player does not walk`);
}

const FLOWS = {
  /* The naming prompt stayed over every later scene and held the pad. */
  async 'a scene picked over the naming prompt is played'(open) {
    const page = await open('play.html');
    await toTitle(page);
    await page.keyboard.press('KeyZ', { delay: 60 });
    /* The rules screen takes no press before it shows. */
    await until('the opening', async () => {
      if ((await game(page)).scene === 'opdeene') return true;
      await page.waitForTimeout(800);
      await page.keyboard.press('Enter', { delay: 60 });
      return false;
    });
    await until('Rim Elm', async () => {
      await page.keyboard.down('ShiftRight');
      await page.waitForTimeout(1500);
      await page.keyboard.up('ShiftRight');
      return (await game(page)).scene === 'town01';
    });
    /* The opening's walk to the prompt, without waiting for it. */
    await page.evaluate(() => {
      for (let i = 0; i < 4000 && !window.__playRuntime.name_entry_is_active(); i++) window.__playRuntime.tick_frame();
    });
    must((await game(page)).naming, 'the opening asked for no name');
    await pick(page, 'town0c');
    await walks(page, 'town0c');
    must(!(await game(page)).naming, 'the naming prompt is still up in town0c');
    return page;
  },

  /* A control answered in the Saves panel, which is shut. */
  async 'the second of two scenes picked is played, and a control says what it did'(open) {
    const page = await open('play.html');
    await toTitle(page);
    await pick(page, 'vell');
    await page.click('#play-scene-list [data-scene="town0c"]');
    await walks(page, 'town0c');
    await page.click('.play-dock-btn[data-panel=scene]');
    await page.evaluate(() => {
      for (let d = document.getElementById('play-net-join').closest('details'); d; d = d.parentElement.closest('details')) d.open = true;
    });
    await page.click('#play-net-join');
    const said = await page.evaluate(() => [...document.querySelectorAll('#play-toast, #save-status')]
      .find((e) => { const r = e.getBoundingClientRect(); return r.height && r.top >= 0 && r.bottom <= innerHeight; })?.textContent);
    must(/code/i.test(said || ''), `Join with no room code shows "${said || 'nothing'}"`);
    return page;
  },

  /* A wrong file became the disc of every page. */
  async 'a wrong file is refused and the disc stays'(open) {
    for (const [at, field] of [['characters.html', '#char-file'], ['minigames.html', '#mg-file'], ['tooling/rom-patcher.html', '#rom-file']]) {
      const page = await open(at);
      await page.waitForFunction(() => window.RomCache && document.querySelector('.disc-chip.loaded'), null, { timeout: WAIT_MS });
      await page.setInputFiles(field, WRONG);
      await until(`${at} says what is wrong`, () => page.evaluate(() => [...document.querySelectorAll('[role=alert]')]
        .some((e) => e.offsetParent && /holiday\.bin.*can't be used/.test(e.textContent))), 15000);
      await page.waitForTimeout(500);
      const kept = await page.evaluate(() => window.RomCache.meta().then((m) => m && m.name));
      must(kept === path.basename(DISC), `${at}: the site's disc is now ${kept}`);
      await page.close();
    }
  },

  /* The framed page opened before the disc was stored and waited for one of its own; and each game
   * opened in the frame was one more Back that stayed on the page. */
  async 'a game started the moment the disc is in, then another, and Back leaves'() {
    const ctx = await visitor();
    try {
      /* A slow disk: this page's database answers two seconds late, the frame's does not. */
      await ctx.addInitScript(() => {
        if (window.top !== window) return;
        const openDb = IDBFactory.prototype.open;
        IDBFactory.prototype.open = function (...a) {
          const req = openDb.apply(this, a);
          Object.defineProperty(req, 'onsuccess', { set(f) { this.addEventListener('success', (e) => setTimeout(() => f.call(this, e), 2000)); } });
          return req;
        };
      });
      const page = await openPage(ctx, 'npcs.html');
      await page.goto(base + 'modes.html');
      await page.setInputFiles('#gm-file', DISC);
      await page.click('[data-play3d="tower-high-table"]:not([disabled])', { timeout: WAIT_MS });
      await until('the first game', async () => (await game(framed(page))).moded);
      await page.click('[data-play3d="tower-green"]');
      await until('the second game', async () => { const s = await game(framed(page)); return s.moded && s.scene === 'tower'; });
      await page.goBack({ timeout: 10000 }).catch(() => {});
      must(/npcs\.html/.test(page.url()), 'Back stayed on the modes page');
      return page;
    } finally { await ctx.close(); }
  },

  /* The engine's slots opened with no coin, and the dome kept running behind the next game. */
  async 'minigames in the engine can be played, and leaving the dome ends it'(open) {
    const page = await open('minigames.html');
    await page.waitForFunction(() => window.__mgStatus, null, { timeout: WAIT_MS });
    await page.click('[data-game="muscle"]');
    await until('the dome', async () => (await game(framed(page))).mode === 'MuscleDome');
    await page.click('[data-game="slot"]');
    await page.selectOption('#mg-host', 'engine');
    await until('the slot machine', async () => (await game(framed(page))).mode === 'SlotMachine');
    must(page.frames().filter((f) => /\/play\.html/.test(f.url())).length === 1, 'the dome is still running behind the slots');
    must((await framed(page).evaluate(() => JSON.parse(window.__playRuntime.play_mg_slot_state_json()))).balance >= 3, 'the slot machine opens with no coins');
    await page.click('[data-game="fishing"]');
    await until('the pond', async () => (await game(framed(page))).mode === 'Fishing');
    return page;
  },

  /* Three quick Plays left two tracks sounding, one of them past the Stop button. */
  async 'music plays one track at a time and stops'(open) {
    const page = await open('media.html');
    await page.evaluate(() => {
      const start = AudioBufferSourceNode.prototype.start;
      window.__live = new Set();
      AudioBufferSourceNode.prototype.start = function (...a) {
        window.__live.add(this);
        this.addEventListener('ended', () => window.__live.delete(this));
        return start.apply(this, a);
      };
    });
    const plays = page.locator('.audio-panel.is-active button[data-act=play]:visible');
    await until('the track list', async () => (await plays.count()) > 4);
    for (const i of [1, 3, 4]) await plays.nth(i).click();
    await until('a track', () => page.evaluate(() => window.__live.size));
    await page.waitForTimeout(3000);
    const live = await page.evaluate(() => window.__live.size);
    must(live === 1, `${live} tracks sound at once`);
    await page.click('#bgm-stop', { timeout: 5000 });
    await until('silence', () => page.evaluate(() => !window.__live.size), 5000);
    return page;
  },

  /* The bigger pack came last and won, and a double click saved the file twice. */
  async 'the language chosen last opens, and a double click downloads once'(open) {
    const page = await open('tooling/translation-workbench.html');
    let files = 0;
    page.on('download', () => files++);
    /* The first pack is held back until the second has opened. */
    let release;
    const held = new Promise((r) => { release = r; });
    await page.route('**/lang/es.yaml', async (route) => { await held; await route.continue(); });
    await page.waitForSelector('#wb-shipped option[value="fr"]', { state: 'attached', timeout: WAIT_MS });
    await until('the disc read', () => page.evaluate(() => /Disc read/.test(document.body.textContent)));
    await page.selectOption('#wb-shipped', 'es');
    await page.selectOption('#wb-shipped', 'fr');
    const lang = () => page.inputValue('#wb-lang');
    await until('the French pack', async () => (await lang()) === 'fr');
    release();
    await page.waitForTimeout(3000);
    must((await lang()) === 'fr', `the pack open is ${await lang()}, not the last one chosen`);
    await page.dblclick('#wb-dl-share');
    await page.waitForTimeout(1500);
    must(files === 1, `a double click downloaded ${files} files`);
    return page;
  },
};

const failures = [];
let ran = 0;
const shared = await visitor();
try {
  /* One disc pick for the site, as a returning visitor has it. */
  const first = await openPage(shared, 'characters.html');
  await first.setInputFiles('#char-file', DISC);
  await until('the disc in the cache', () => first.evaluate(() => window.RomCache.meta().then((m) => !!m)));
  await first.evaluate(() => window.RomCache.whenStored());
  await first.close();
  const queue = Object.keys(FLOWS).filter((name) => !only.length || only.some((o) => name.includes(o)));
  await Promise.all(Array.from({ length: AT_ONCE }, async () => {
    while (queue.length) {
      const name = queue.shift(), t0 = Date.now();
      const pages = [];
      let page = null, why = '';
      try { page = await FLOWS[name]((at) => openPage(shared, at, pages)); } catch (e) { why = String(e.message || e).split('\n')[0]; }
      ran++;
      if (why) failures.push(`${name}: ${why}`);
      console.log(`${why ? 'FAIL' : 'ok  '} ${name} (${((Date.now() - t0) / 1000).toFixed(0)} s)${why ? ` - ${why}` : ''}`);
      page = page || pages[pages.length - 1];
      if (shots && page && !page.isClosed()) await page.screenshot({ path: path.join(shots, `${name.replace(/\W+/g, '-')}.png`) });
      for (const p of pages) if (!p.isClosed()) await p.close();
    }
  }));
} finally {
  await browser.close();
  stop();
  fs.rmSync(tmp, { recursive: true, force: true });
}
console.log(`site flows: ${ran - failures.length} of ${ran} hold`);
process.exit(failures.length ? 1 : 0);
