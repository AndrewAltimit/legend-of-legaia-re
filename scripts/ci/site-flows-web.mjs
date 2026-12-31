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
// and a built bundle; without them it says so and passes. The European-disc flows need one of those
// images beside it, and the room flow a built `legaia-relay` (cargo build -p legaia-netplay).

import fs from 'fs';
import os from 'os';
import path from 'path';
import { spawn } from 'child_process';
import { fileURLToPath } from 'url';
import { launchChromium, playBundle, serveSite } from './browser-session.mjs';

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const arg = (name, or) => { const i = process.argv.indexOf(name); return i < 0 ? or : process.argv[i + 1]; };
const site = path.resolve(arg('--site', path.join(REPO, 'site')));
const shots = arg('--shots', '');
const only = arg('--only', '').split(',').filter(Boolean);
/* A long wait: the flows ask what happened, not how fast, and a computer busy with other gates
 * has needed over a minute for one step. */
const AT_ONCE = 3, WAIT_MS = 180000;
const DISC = process.env.LEGAIA_DISC_BIN;

if (!DISC) { console.log('site flows: [skip] LEGAIA_DISC_BIN unset'); process.exit(0); }
if (!playBundle(site)) { console.log('site flows: [skip] no play bundle built'); process.exit(0); }
if (shots) fs.mkdirSync(shots, { recursive: true });

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'site-flows-'));
const WRONG = path.join(tmp, 'holiday.bin');
fs.writeFileSync(WRONG, Buffer.alloc(3 << 20, 0x5a));

/* A disc of another release, beside the USA one. */
const PAL = ['Germany', 'France', 'Italy', 'Spain']
  .map((c) => path.join(path.dirname(DISC), `Legend of Legaia (${c}).bin`)).find((f) => fs.existsSync(f));
const RELAY = ['release', 'release-test', 'dev-fast', 'debug']
  .map((d) => path.join(REPO, 'target', d, 'legaia-relay')).find((f) => fs.existsSync(f));

/* Two patches of one byte in SYSTEM.CNF's sector, past the file's end: a PPF 3.0 and a VCDIFF. */
const varint = (n) => { const out = [n % 128]; for (n = Math.floor(n / 128); n; n = Math.floor(n / 128)) out.unshift(128 | n % 128); return Buffer.from(out); };
function patches(at, value) {
  const ppf = Buffer.alloc(0x3c + 10);
  ppf.write('PPF30\x02one byte', 0, 'latin1');
  ppf.writeBigUInt64LE(BigInt(at), 0x3c);
  ppf[0x3c + 8] = 1;
  ppf[0x3c + 9] = value;
  const size = fs.statSync(DISC).size, WINDOW = 1 << 23, parts = [Buffer.from([0xd6, 0xc3, 0xc4, 0, 0])];
  for (let from = 0; from < size; from += WINDOW) {
    const len = Math.min(WINDOW, size - from), k = at - from, inside = k >= 0 && k < len;
    /* 19 is COPY with its size after it, 1 is ADD with its size after it; address mode 0. */
    const inst = inside ? [Buffer.from([19]), varint(k), Buffer.from([1]), varint(1), Buffer.from([19]), varint(len - k - 1)]
      : [Buffer.from([19]), varint(len)];
    const addr = inside ? [varint(0), varint(k + 1)] : [varint(0)];
    const data = inside ? Buffer.from([value]) : Buffer.alloc(0), i = Buffer.concat(inst), a = Buffer.concat(addr);
    const body = Buffer.concat([varint(len), Buffer.from([0]), varint(data.length), varint(i.length), varint(a.length), data, i, a]);
    parts.push(Buffer.from([1]), varint(len), varint(from), varint(body.length), body);
  }
  return { ppf, xdelta: Buffer.concat(parts) };
}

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
const playing = async (page) => (await game(framed(page))).mode;
async function toTitle(page) {
  await page.waitForFunction(() => window.__playRuntime, null, { timeout: WAIT_MS });
  await until('the title', async () => {
    if ((await game(page)).title) return true;
    await page.keyboard.press('Enter', { delay: 60 });
    await page.waitForTimeout(500);
    return false;
  });
}
/* The engine on the page now, and the wait for another one's title. */
const keep = (page) => page.evaluate(() => { window.__before = window.__playRuntime; });
async function reloaded(page) {
  await page.waitForFunction(() => window.__playRuntime && window.__playRuntime !== window.__before, null, { timeout: WAIT_MS });
  await toTitle(page);
  await keep(page);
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
    /* Dropped on the play page, it was kept before anything had read it. */
    const page = await open('play.html');
    await toTitle(page);
    await page.evaluate(() => {
      const data = new DataTransfer();
      data.items.add(new File([new Uint8Array(3 << 20).fill(0x5a)], 'holiday.bin'));
      document.body.dispatchEvent(new DragEvent('drop', { dataTransfer: data, bubbles: true, cancelable: true }));
    });
    await until('the play page says what is wrong', () => page.evaluate(() => /holiday\.bin was not loaded/.test(document.body.textContent)), 15000);
    await page.waitForTimeout(500);
    const kept = await page.evaluate(() => window.RomCache.meta().then((m) => m && m.name));
    must(kept === path.basename(DISC), `play.html, dropped: the site's disc is now ${kept}`);
    return page;
  },

  /* The page was not told of a disc it had been handed before, so its games stayed shut. */
  async 'the disc forgotten and picked again opens the games'() {
    const ctx = await visitor();
    try {
      const page = await openPage(ctx, 'modes.html');
      const ready = page.locator('[data-play3d="tower-green"]:not([disabled])');
      await page.setInputFiles('#gm-file', DISC);
      await ready.waitFor({ timeout: WAIT_MS });
      await page.evaluate(() => window.RomCache.whenStored());
      await page.locator('button', { hasText: 'Forget' }).first().click();
      await until('the games shut', async () => !(await ready.count()));
      await page.setInputFiles('#gm-file', DISC);
      await ready.waitFor({ timeout: 20000 });
      return page;
    } finally { await ctx.close(); }
  },

  /* Every save of a card carries the whole card, and they were taken for one. */
  async 'a card with three saves is three saves, once'() {
    const ctx = await visitor();
    try {
      const page = await openPage(ctx, 'minigames.html');
      const blocks = await page.evaluate(() => {
        const card = new Uint8Array(64).fill(7);
        for (let twice = 0; twice < 2; twice++) {
          for (const block of [1, 2, 3]) window.LegaiaSaves.putSession({ kind: 'card', name: `block ${block}`, block }, card);
        }
        return window.LegaiaSaves.listSessions().map((s) => s.block).sort().join();
      });
      must(blocks === '1,2,3', `the list holds blocks ${blocks}`);
      return page;
    } finally { await ctx.close(); }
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

  /* A finished game left its player in the casino, in the middle of its opening scene. */
  async 'a finished minigame can be played again'(open) {
    const page = await open('minigames.html');
    await page.click('[data-game="dance"]');
    await page.selectOption('#mg-host', 'engine');
    const again = page.locator('.mg-over button:visible');
    for (const [game, mode] of [['dance', 'Dance'], ['muscle', 'MuscleDome']]) {
      await page.click(`[data-game="${game}"]`);
      const on = async () => (await playing(page)) === mode;
      await until(`the ${game}`, on);
      must(!(await again.count()), `the ${game} is offered again while it runs`);
      await until(`the ${game}'s end`, () => framed(page).evaluate(() => {
        const rt = window.__playRuntime;
        for (let i = 0; i < 400; i++) {
          const pad = i % 8 ? 0 : 0x4000;
          rt.play_frame_ticks(2, pad, pad);
          if (JSON.parse(rt.state_json()).mode === 'Field') return true;
        }
        return false;
      }));
      await again.click();
      await until(`the ${game} again`, on);
      must(!(await again.count()), 'the offer stays');
    }
    /* The next session at the pond goes on from the points of the last. */
    const wallet = async () => JSON.parse(await framed(page).evaluate(() => window.__playRuntime.play_mg_wallet_json())).fishing.points;
    await page.click('[data-game="fishing"]');
    await until('the pond', async () => (await playing(page)) === 'Fishing');
    await framed(page).evaluate(() => {
      const rt = window.__playRuntime;
      rt.play_fishing_stop();
      rt.play_mg_set_fishing_record(321, 0, 0, 200, 1, 5, 0);
    });
    await again.click();
    await until('the pond again', async () => (await playing(page)) === 'Fishing');
    must((await wallet()) === 321, `the pond opens again with ${await wallet()} of 321 points`);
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

  /* Play did nothing and gave no reason. */
  async 'a track pressed while the sound is off says why, and its button plays it'() {
    const ctx = await visitor();
    try {
      await ctx.addInitScript(() => localStorage.setItem('legaia-play-sound', '0'));
      const page = await openPage(ctx, 'media.html');
      await page.evaluate(() => window.LegaiaSound.setSoundOn(false));
      await page.setInputFiles('#audio-file', DISC);
      const play = page.locator('.audio-panel.is-active button[data-act=play]:visible').nth(1);
      await play.click({ timeout: WAIT_MS });
      await page.locator('.ai-silent', { hasText: 'Sound is off' }).waitFor({ timeout: 3000 });
      await page.click('.ai-silent button');
      await until('the track', () => page.evaluate(() => !!document.querySelector('.audio-list .is-playing')));
      must(await page.evaluate(() => window.LegaiaSound.isSoundOn() && !document.querySelector('.ai-silent')), 'the note stays with the sound on');
      return page;
    } finally { await ctx.close(); }
  },

  /* What was won in the engine's game stayed there. */
  async 'coins played in the engine are the coins of the session'() {
    const ctx = await visitor();
    try {
      const page = await openPage(ctx, 'minigames.html');
      await page.setInputFiles('#mg-file', DISC);
      await page.waitForFunction(() => window.__mgStatus, null, { timeout: WAIT_MS });
      await page.evaluate(() => window.RomCache.whenStored());
      await page.evaluate(() => window.LegaiaSaves.putSession({ id: 'flow', kind: 'card', name: 'Flow', block: 1, coins: 500 }, new Uint8Array(8)));
      await page.evaluate(() => window.MgSaveBar.loadSave(window.LegaiaSaves.listSessions()[0]));
      const session = () => page.evaluate(() => window.LegaiaSaves.coinSession().coins);
      const engine = () => framed(page).evaluate(() => JSON.parse(window.__playRuntime.play_mg_wallet_json()).coins);
      await page.click('[data-game="slot"]');
      await page.selectOption('#mg-host', 'engine');
      await until('the slot machine with the session\'s coins', async () => (await game(framed(page))).mode === 'SlotMachine' && (await engine()) === 500);
      await until('a spin paid for', async () => {
        await framed(page).locator('#play-canvas').press('KeyZ', { delay: 80 });
        await page.waitForTimeout(400);
        return (await engine()) !== 500;
      });
      await until('the session at the machine\'s coins', async () => (await session()) !== 500 && (await session()) === (await engine()), 10000);
      const at = await session();
      await page.click('[data-game="baka"]');
      await until('Baka Fighter', async () => (await game(framed(page))).mode === 'BakaFighter');
      must((await engine()) === at, `Baka Fighter opens with ${await engine()} coins, the session holds ${at}`);
      /* A slow disk: the duel goes on for two polls after the pond is asked for. */
      await page.evaluate(() => {
        const stored = window.RomCache.whenStored;
        window.RomCache.whenStored = () => new Promise((r) => setTimeout(r, 1200)).then(stored);
      });
      await page.click('[data-game="fishing"]');
      await until('the pond', async () => (await game(framed(page))).mode === 'Fishing');
      await page.waitForTimeout(1000);
      must((await session()) === at, `the pond left ${await session()} of the session's ${at} coins`);
      /* Won in the last moment before the page's own machine takes over. */
      await page.click('[data-game="slot"]');
      await until('the slot machine again', async () => (await game(framed(page))).mode === 'SlotMachine' && (await engine()) === at);
      await page.waitForTimeout(1000);
      await page.evaluate(() => {
        const rt = document.getElementById('mg-engine').contentWindow.__playRuntime;
        const purse = JSON.parse(rt.play_mg_wallet_json());
        purse.coins += 7;
        rt.play_mg_wallet_json = () => JSON.stringify(purse);
        const host = document.getElementById('mg-host');
        host.value = 'page';
        host.dispatchEvent(new Event('change', { bubbles: true }));
      });
      must((await session()) === at + 7, 'what was won last stayed in the engine');
      return page;
    } finally { await ctx.close(); }
  },

  async 'a patch is played over the disc, and a broken one says why'() {
    const ctx = await visitor();
    try {
      const page = await openPage(ctx, 'play.html');
      await page.setInputFiles('#play-file', DISC);
      await toTitle(page);
      const lba = await page.evaluate(() => JSON.parse(window.__playRuntime.disc_file_extent_json('SYSTEM.CNF')).lba);
      const at = lba * 2352 + 24 + 2000, byte = () => page.evaluate(async (l) => (await window.__playDisc.read(l, 1))[24 + 2000], lba);
      must((await byte()) === 0, 'the byte to patch is not free');
      const { ppf, xdelta } = patches(at, 0x4c);
      await keep(page);
      const note = () => page.evaluate(() => document.getElementById('disc-patch-status').textContent);
      for (const [name, buffer] of [['one.ppf', ppf], ['one.xdelta', xdelta]]) {
        await page.setInputFiles('#disc-patch-import', { name, mimeType: 'application/octet-stream', buffer });
        await until(`${name} applied`, async () => (await note()).startsWith(`Playing with ${name}`));
        await reloaded(page);
        /* The game that follows runs on that engine too. */
        await pick(page, 'town0c');
        await walks(page, 'town0c');
        must((await byte()) === 0x4c, `${name}: the disc read is the original`);
      }
      await page.setInputFiles('#disc-patch-import', { name: 'cut.xdelta', mimeType: 'application/octet-stream', buffer: xdelta.subarray(0, 40) });
      await until('the cut patch refused', async () => /^cut\.xdelta was not applied: ./.test(await note()));
      await reloaded(page);
      must((await byte()) === 0, 'the original disc is not back');
      return page;
    } finally { await ctx.close(); }
  },

  async 'a disc of another release picked in a game takes over'() {
    if (!PAL) return 'no European image beside the disc';
    const ctx = await visitor();
    try {
      const page = await openPage(ctx, 'play.html');
      await page.setInputFiles('#play-file', DISC);
      await toTitle(page);
      await pick(page, 'town0c');
      await walks(page, 'town0c');
      await keep(page);
      await page.setInputFiles('#play-file', PAL);
      await reloaded(page);
      await pick(page, 'town0c');
      await walks(page, 'town0c');
      return page;
    } finally { await ctx.close(); }
  },

  /* These pages read a European disc at the USA disc's addresses. */
  async 'a European disc fills the pages, and the patcher names it'() {
    if (!PAL) return 'no European image beside the disc';
    const ctx = await visitor();
    try {
      const page = await openPage(ctx, 'minigames.html');
      await page.setInputFiles('#mg-file', PAL);
      await until('all five games', () => page.evaluate(() => ['dance', 'Baka', 'slot', 'fishing', 'Dome'].every((g) => document.body.innerText.split('Tables decoded')[1].includes(g))));
      await page.evaluate(() => window.RomCache.whenStored());
      await page.goto(base + 'monsters.html');
      await until('the enemies of a disc with no boost', () => page.evaluate(() => /without a boost/.test(document.getElementById('enemy-table-status').textContent)));
      await page.goto(base + 'tooling/translation-workbench.html');
      await until('the workbench names the release', () => page.evaluate(() => /This disc is the \w+ release .*Only the USA release/.test(document.getElementById('wb-status').textContent)));
      await page.goto(base + 'tooling/rom-patcher.html');
      await page.setInputFiles('#rom-file', PAL);
      await until('the patcher names the release', () => page.evaluate(() => [...document.querySelectorAll('[role=alert]')].some((e) => /This disc is the \w+ release/.test(e.textContent))));
      return page;
    } finally { await ctx.close(); }
  },

  /* The host is a bare socket: a page can join a room and take it over, not open one. */
  async 'two players meet in a room, talk, and one leaves'(open) {
    if (!RELAY) return 'no legaia-relay built';
    const relay = spawn(RELAY, ['--bind', '127.0.0.1:0'], { stdio: ['ignore', 'pipe', 'pipe'] });
    const ctxs = [await visitor(), await visitor()];
    try {
      const at = await new Promise((res, rej) => {
        relay.stderr.on('data', (d) => { const m = /listening on (\S+?)[\s.,]*$/m.exec(String(d)); if (m) res(m[1]); });
        setTimeout(() => rej(new Error('no relay')), 5000);
      });
      const pages = await Promise.all(ctxs.map(async (ctx) => {
        const page = await openPage(ctx, 'play.html');
        await page.setInputFiles('#play-file', DISC);
        await toTitle(page);
        await pick(page, 'town01');
        await until('Rim Elm', async () => { const s = await game(page); return s.entered && s.scene === 'town01'; });
        return page;
      }));
      const label = await pages[0].evaluate(() => window.__playRuntime.play_net_build_label());
      const dev = /development build \((.*)\)/.exec(label);
      const str = (t) => Buffer.concat([varint(t.length), Buffer.from(t)]);
      const host = new WebSocket(`ws://${at}/`);
      host.binaryType = 'arraybuffer';
      const code = await new Promise((res, rej) => {
        host.onmessage = (m) => { const b = Buffer.from(m.data); if (b[0] === 2) res(b.subarray(1, 7).toString()); if (b[0] === 3) rej(new Error(`the relay refused the host (${b[1]})`)); };
        host.onopen = () => host.send(Buffer.concat([Buffer.from([1, 3, 0]),
          str(`legaia-engine/${dev ? `${dev[1]}-dev` : label.replace('release ', '')}`), str('Host'), Buffer.from([0, 0, 4])]));
        setTimeout(() => rej(new Error('the relay opened no room')), 5000);
      });
      const net = (p) => p.evaluate(() => JSON.parse(window.__playRuntime.play_net_state_json()));
      for (const [i, p] of pages.entries()) {
        if (await p.evaluate(() => document.getElementById('play-scene-card').hidden)) await p.click('.play-dock-btn[data-panel=scene]');
        await p.evaluate(() => { for (let d = document.getElementById('play-net-join').closest('details'); d; d = d.parentElement.closest('details')) d.open = true; });
        await p.fill('#play-net-url', `ws://${at}/`);
        await p.fill('#play-net-room', code);
        await p.fill('#play-net-name', ['Noa', 'Gala'][i]);
        await p.click('#play-net-join');
      }
      const names = async (p) => ((await net(p)).players || []).map((x) => x.name).sort().join();
      for (const p of pages) await until('three names in the room', async () => (await names(p)) === 'Gala,Host,Noa', 15000);
      await pages[0].fill('#play-net-chat', 'hello there');
      await pages[0].press('#play-net-chat', 'Enter');
      await until('the chat line', async () => JSON.stringify((await net(pages[1])).chat).includes('hello there'), 10000);
      host.close();
      await until('a page hosting the room', async () => (await net(pages[1])).players.some((x) => x.host && x.name !== 'Host'), 15000);
      /* Where everybody stands goes through the host. */
      for (const p of pages) await until('the other player\'s figure', () => p.evaluate(() => window.__playRuntime.play_net_avatars().length >= 5), 15000);
      await pages[1].click('#play-net-leave');
      await until('one name left', async () => (await names(pages[0])) === 'Noa', 15000);
      if (shots) await pages[0].screenshot({ path: path.join(shots, 'room.png') });
      return null;
    } finally {
      relay.kill();
      for (const c of ctxs) await c.close();
    }
  },

  /* With the loading window off a pack map is entered in slices, and the page stays live meanwhile:
   * whatever is started or turned off during one has to be what plays. */
  async 'pack maps entered with no loading window: twice, left, turned off, failing'() {
    const ctx = await visitor();
    try {
      const page = await openPage(ctx, 'play.html');
      await page.setInputFiles('#play-file', DISC);
      await toTitle(page);
      await pick(page, 'town0c');
      await walks(page, 'town0c');
      await page.evaluate(() => {
        const box = document.getElementById('play-skip-load-pauses');
        box.checked = false;
        box.dispatchEvent(new Event('change', { bubbles: true }));
        /* The slices each entry was given and how it ended. */
        window.__entries = [];
        const slices = window.PlayView.prototype.expansionMapSlices;
        window.PlayView.prototype.expansionMapSlices = function* (map, spawn) {
          const entry = { map, slices: 0, end: 'left' };
          window.__entries.push(entry);
          const run = slices.call(this, map, spawn);
          try {
            for (;;) {
              const { value, done } = run.next();
              if (done) { entry.end = 'entered'; return value; }
              entry.slices++;
              yield value;
            }
          } catch (e) { entry.end = 'failed'; throw e; }
        };
      });
      must(!(await page.evaluate(() => window.LegaiaPlayLoading.allowed(window.__playRuntime))), 'the loading window is still on');
      const enable = async () => {
        await page.evaluate(() => [...document.querySelectorAll('#expansion-library button')].find((b) => b.textContent === 'Enable').click());
        await page.waitForSelector('#play-scene-list [data-pack-map="isles_grotto"]', { state: 'attached', timeout: WAIT_MS });
      };
      await enable();
      const state = () => page.evaluate(() => {
        const s = JSON.parse(window.__playRuntime.state_json());
        return { map: s.expansion_map ? s.expansion_map.id : '', scene: s.scene, sounding: s.bgm.sounding };
      });
      const click = (map) => page.evaluate((m) => document.querySelector(`#play-scene-list [data-pack-map="${m}"]`).click(), map);
      const entries = () => page.evaluate(() => window.__entries);
      const reach = (n) => page.waitForFunction((k) => { const e = window.__entries.at(-1); return e && (e.slices >= k || e.end !== 'left'); }, n, { polling: 5, timeout: WAIT_MS });
      const on = (map) => until(`${map} entered`, async () => (await entries()).at(-1).end === 'entered' && (await state()).map === map);
      const plays = async (what) => {
        await page.locator('#play-canvas').focus();
        const from = await game(page), keys = ['ArrowDown', 'ArrowUp', 'ArrowLeft', 'ArrowRight'];
        for (let i = 0; i < 16; i++) {
          await page.keyboard.down(keys[i % 4]);
          await page.waitForTimeout(400);
          await page.keyboard.up(keys[i % 4]);
          const now = await game(page);
          if (now.x !== from.x || now.z !== from.z) return;
        }
        throw new Error(`${what}: the player does not walk`);
      };

      await click('isles_grotto');
      await on('isles_grotto');
      must((await entries())[0].slices > 3, 'the map was entered in one call');
      await plays('a map entered');

      /* Another map during one. */
      await click('isles_village');
      await reach(2);
      await click('isles_beach');
      await on('isles_beach');
      const both = (await entries()).slice(-2).map((e) => e.end).join();
      must(both === 'left,entered', `two maps picked ended as ${both}`);
      await plays('the second of two maps');

      /* A scene of the disc during one. */
      await click('isles_thornwood');
      await reach(2);
      await page.evaluate(() => document.querySelector('#play-scene-list [data-scene="town0c"]').click());
      await walks(page, 'town0c');
      must((await state()).map === '' && (await entries()).at(-1).end === 'left', 'the map left for a scene came up');

      /* A game of the pack during one: it is played once its own map is in. */
      await click('isles_village');
      await reach(2);
      await page.evaluate(() => document.querySelector('#play-scene-list [data-pack-mode]:not([data-mode-map=""])').click());
      await until('the game picked during an entry', async () => (await entries()).at(-1).end === 'entered' && (await game(page)).moded);
      await page.evaluate(() => document.querySelector('#play-scene-list [data-scene="town0c"]').click());
      await walks(page, 'town0c');

      /* The pack turned off during one: the scene behind it plays on, on through the door the
       * player was walking into, and with its music. */
      await page.keyboard.down('ArrowUp');
      /* In the doorway the player stands still while the ticks go on. The page looks for itself and
       * presses in the same frame: the fade is short, and seen from here a slow frame stands still too. */
      await page.waitForFunction(() => {
        const s = JSON.parse(window.__playRuntime.state_json()), at = s.player ? s.player.z : 0;
        const was = window.__door || { z: null, since: 0 };
        window.__door = at === was.z ? was : { z: at, since: s.ticks };
        if (at <= 5850 || s.ticks - window.__door.since < 4) return false;
        document.querySelector('#play-scene-list [data-pack-map="isles_village"]').click();
        document.getElementById('expansion-unload').click();
        return true;
      }, null, { polling: 'raf', timeout: WAIT_MS });
      await page.keyboard.up('ArrowUp');
      await until('the scene past the door', async () => { const s = await state(); return s.scene === 'map01' && s.sounding; });
      must((await state()).map === '' && (await entries()).at(-1).end === 'left', 'the map of a pack turned off came up');
      await plays('the scene behind a pack turned off');

      /* A map that is not there says so, and what was playing plays on. */
      await enable();
      await page.evaluate(() => {
        const row = document.querySelector('#play-scene-list [data-pack-map="isles_beach"]');
        row.dataset.packMap = 'no_such_map';
        row.click();
      });
      await until('the failed map', async () => (await entries()).at(-1).end === 'failed');
      must(await page.evaluate(() => /no_such_map/.test(document.getElementById('play-status').textContent)), 'the failed map gives no reason');
      await plays('the scene behind a failed map');
      await page.evaluate(() => document.getElementById('play-scene-search').dispatchEvent(new Event('input')));
      await click('isles_grotto');
      await on('isles_grotto');
      await plays('a map after a failed one');
      return page;
    } finally { await ctx.close(); }
  },

  /* A pack is read, and a running one reloaded, in slices, with the page live in between: what is
   * started or turned off during either has to be what plays. */
  async 'a pack read and reloaded in slices: a scene, a map or its end in the middle'() {
    const ctx = await visitor();
    try {
      const page = await openPage(ctx, 'play.html');
      await page.setInputFiles('#play-file', DISC);
      await toTitle(page);
      await pick(page, 'town0c');
      await walks(page, 'town0c');
      await page.evaluate(() => {
        const box = document.getElementById('play-skip-load-pauses');
        box.checked = false;
        box.dispatchEvent(new Event('change', { bubbles: true }));
        /* `__at` is run once, at the first pause it accepts: ('read' | 'prepare' | 'swap'). */
        window.__at = null;
        window.__paused = [];
        const pauses = (gen, name) => function* (...a) {
          const run = gen.apply(this, a);
          for (;;) {
            const { value, done } = run.next();
            if (done) return value;
            const what = name(value);
            window.__paused.push(what);
            if (window.__at && window.__at.what === what) { const f = window.__at.run; window.__at = null; setTimeout(f, 0); }
            yield value;
          }
        };
        const U = window.LegaiaUtil, V = window.PlayView.prototype;
        U.readPackSlices = pauses(U.readPackSlices, () => 'read');
        V.reloadExpansionSlices = pauses(V.reloadExpansionSlices, (v) => (v ? 'swap' : 'prepare'));
        const load = window.__playRuntime.load_expansion;
        window.__playRuntime.load_expansion = function (b) { window.__pack = b.slice(); return load.call(this, b); };
        window.__reload = () => new Promise((done) => {
          const ch = new BroadcastChannel('legaia-expansion-live');
          ch.onmessage = (e) => { if (e.data.type === 'reloaded') { ch.close(); done(e.data); } };
          ch.postMessage({ type: 'reload', id: 'sample', nonce: 1, bytes: window.__pack });
        });
      });
      const state = () => page.evaluate(() => {
        const s = JSON.parse(window.__playRuntime.state_json());
        const p = JSON.parse(window.__playRuntime.expansion_info_json()).pack;
        return { map: s.expansion_map ? s.expansion_map.id : '', scene: s.scene, pack: p ? p.id : '' };
      });
      const during = (what, sel) => page.evaluate(([w, q]) => {
        window.__at = { what: w, run: () => document.querySelector(q).click() };
      }, [what, sel]);
      const map = (id) => `#play-scene-list [data-pack-map="${id}"]`;
      const reload = () => page.evaluate(() => window.__reload());
      const enter = async (id) => {
        await page.evaluate((q) => document.querySelector(q).click(), map(id));
        await until(`${id} entered`, async () => (await state()).map === id);
        await plays(id);
      };
      const plays = async (what) => {
        await page.locator('#play-canvas').focus();
        const from = await game(page), keys = ['ArrowDown', 'ArrowUp', 'ArrowLeft', 'ArrowRight'];
        for (let i = 0; i < 16; i++) {
          await page.keyboard.down(keys[i % 4]);
          await page.waitForTimeout(400);
          await page.keyboard.up(keys[i % 4]);
          const now = await game(page);
          if (now.x !== from.x || now.z !== from.z) return;
        }
        throw new Error(`${what}: the player does not walk`);
      };
      const paused = async (what) => must(await page.evaluate((w) => !window.__at && window.__paused.includes(w), what), `no pause to ${what}`);
      const enable = async () => {
        await page.evaluate(() => [...document.querySelectorAll('#expansion-library button')].find((b) => b.textContent === 'Enable').click());
        await page.waitForSelector(map('isles_grotto'), { state: 'attached', timeout: WAIT_MS });
      };

      /* A scene picked while the pack is read: it plays, with the pack on. */
      await during('read', '#play-scene-list [data-scene="town0c"]');
      await enable();
      await paused('read');
      await walks(page, 'town0c');
      must((await state()).pack === 'sample', 'the pack is not on after a scene picked during its reading');

      /* The pack turned off while one is read: none is on. */
      const bytes = Buffer.from(await page.evaluate(() => Array.from(window.__pack)));
      await during('read', '#expansion-unload');
      await page.setInputFiles('#expansion-import', { name: 'sample.lxpack', mimeType: 'application/octet-stream', buffer: bytes });
      await until('the pack turned off', async () => (await state()).pack === '');
      await page.waitForTimeout(1500);
      must((await state()).pack === '' && await page.evaluate(() => document.getElementById('expansion-unload').disabled), 'a pack turned off while it was read came on');
      await enable();

      /* A reload nothing interrupts. */
      await enter('isles_grotto');
      const r = await reload();
      must(r.ok && r.reentered && r.map === 'isles_grotto', `the reload answered ${JSON.stringify(r)}`);
      await plays('a map reloaded');

      /* A scene while the new version is prepared: the pack is renewed under it. */
      await during('prepare', '#play-scene-list [data-scene="town0c"]');
      await reload();
      await paused('prepare');
      await walks(page, 'town0c');
      must((await state()).map === '' && (await state()).pack === 'sample', 'a reload took the player out of the scene picked during it');

      /* Another map while the new version takes the old one's place. */
      await enter('isles_grotto');
      await during('swap', map('isles_beach'));
      await reload();
      await paused('swap');
      await until('the map picked during a reload', async () => (await state()).map === 'isles_beach');
      await plays('the map picked during a reload');

      /* The pack turned off in either half. */
      for (const what of ['prepare', 'swap']) {
        await during(what, '#expansion-unload');
        await reload();
        await paused(what);
        await page.waitForTimeout(1500);
        const s = await state();
        must(s.pack === '' && s.map === '', `a pack turned off during a reload (${what}) is on again: ${JSON.stringify(s)}`);
        await page.evaluate(() => document.querySelector('#play-scene-list [data-scene="town0c"]').click());
        await walks(page, 'town0c');
        await enable();
        await enter('isles_grotto');
      }
      return page;
    } finally { await ctx.close(); }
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

  /* A texture goes out as a PNG, comes back painted, and is patched in with a language. */
  async 'a painted texture and a language go into one patch'(open) {
    const page = await open('tooling/rom-patcher.html');
    const text = (id) => page.evaluate((i) => document.getElementById(i).textContent, id);
    await page.evaluate(() => { for (const id of ['rom-texture-group', 'rom-lang-group']) for (let d = document.getElementById(id); d; d = d.parentElement.closest('details')) d.open = true; });
    await until('a list of languages', () => page.evaluate(() => !!document.querySelector('#rom-lang option[value="fr"]')));
    if (await page.evaluate(() => !document.getElementById('rom-file').files.length)) await page.setInputFiles('#rom-file', DISC);
    await page.selectOption('#rom-lang', 'fr');
    await page.click('#rom-lang-validate');
    await until('the pack checked against the disc', async () => /\d/.test(await text('rom-lang-status')));
    await page.click('#rom-tex-scan');
    await until('the textures', () => page.evaluate(() => document.querySelectorAll('.rom-tex-cell:not(.is-readonly)').length > 3));
    await page.locator('.rom-tex-cell:not(.is-readonly)').first().click();
    const [out] = await Promise.all([page.waitForEvent('download'), page.click('#rom-tex-export')]);
    /* Painted with the picture's own colours: its left half mirrored over its right. */
    const painted = await page.evaluate(async (b64) => {
      const img = await createImageBitmap(await (await fetch(`data:image/png;base64,${b64}`)).blob());
      const c = Object.assign(document.createElement('canvas'), { width: img.width, height: img.height }), g = c.getContext('2d');
      const px = (g.drawImage(img, 0, 0), g.getImageData(0, 0, c.width, c.height));
      for (let y = 0; y < c.height; y++) for (let x = c.width >> 1; x < c.width; x++) for (let k = 0; k < 4; k++) px.data[(y * c.width + x) * 4 + k] = px.data[(y * c.width + c.width - 1 - x) * 4 + k];
      g.putImageData(px, 0, 0);
      return c.toDataURL('image/png').split(',')[1];
    }, fs.readFileSync(await out.path()).toString('base64'));
    await page.setInputFiles('#rom-tex-png', { name: 'painted.png', mimeType: 'image/png', buffer: Buffer.from(painted, 'base64') });
    await until('the painted picture accepted', () => page.evaluate(() => !document.getElementById('rom-tex-add').disabled));
    await page.click('#rom-tex-add');
    await until('one texture waiting', () => page.evaluate(() => document.querySelectorAll('.rom-tex-queue-row').length === 1));
    await page.fill('#rom-tex-pack-name', 'Mirrored');
    const [pack] = await Promise.all([page.waitForEvent('download'), page.click('#rom-tex-pack-export')]);
    must(JSON.stringify(JSON.parse(fs.readFileSync(await pack.path(), 'utf8'))).includes('Mirrored'), 'the texture pack lost its name');
    await page.click('#rom-run');
    await until('the patch made', () => page.evaluate(() => !document.getElementById('rom-ppf').hidden || document.getElementById('rom-status').classList.contains('rom-status-err')), 120000);
    must(!(await page.evaluate(() => document.getElementById('rom-status').classList.contains('rom-status-err'))), await text('rom-status'));
    const [ppf] = await Promise.all([page.waitForEvent('download'), page.click('#rom-ppf')]);
    const bytes = fs.readFileSync(await ppf.path());
    must(bytes.subarray(0, 5).toString() === 'PPF30' && bytes.length > 100000, `a patch of ${bytes.length} bytes`);
    return page;
  },

  /* The share panel's own buttons, then the map being edited, played in its own tab. */
  async 'a pack is shared, and the map being built plays in a new tab'() {
    const ctx = await visitor();
    try {
      const page = await openPage(ctx, 'tooling/expansion-workbench.html');
      await page.setInputFiles('#xw-file', DISC);
      await until('the disc read', () => page.evaluate(() => /Disc read/.test(document.getElementById('xw-start-disc-text').textContent)));
      await page.click('#xw-empty [data-start=sample]');
      await until('the sample pack', () => page.evaluate(() => document.getElementById('xw-pack-title').textContent.length > 2));
      const more = async (id) => { if (!(await page.isVisible(id))) await page.click('#xw-more'); await page.click(id); };
      const says = (id) => page.evaluate((i) => (document.getElementById(i) || {}).textContent || '', id);
      await more('#xw-share-btn');
      const panel = page.locator('#xw-share');
      const [zip] = await Promise.all([page.waitForEvent('download'), panel.getByText('Download sources (.zip)').click()]);
      must(fs.readFileSync(await zip.path()).subarray(0, 2).toString() === 'PK', 'the sources are no zip');
      await panel.getByText('Add to play library').click();
      await until('the pack in the library', async () => /library and active/.test(await says('xw-share-status')));
      const cover = await page.evaluate(() => { const c = document.createElement('canvas'); c.width = 320; c.height = 180; c.getContext('2d').fillRect(0, 0, 320, 180); return c.toDataURL('image/png').split(',')[1]; });
      await panel.locator('input[accept="image/png"]').setInputFiles({ name: 'cover.png', mimeType: 'image/png', buffer: Buffer.from(cover, 'base64') });
      await until('the cover set', () => page.evaluate(() => /Replace cover/.test(document.getElementById('xw-share').textContent)));
      const [lx] = await Promise.all([page.waitForEvent('download'), page.click('#xw-dl')]);
      await panel.locator('input[accept^=".lxpack"]').setInputFiles({ name: 'old.lxpack', mimeType: 'application/octet-stream', buffer: fs.readFileSync(await lx.path()) });
      await until('the comparison', async () => /0 added, 0 removed, 0 changed/.test(await says('xw-share')));
      if (shots) await page.screenshot({ path: path.join(shots, 'share.png') });
      await panel.getByText('Close', { exact: true }).click();
      const opened = ctx.waitForEvent('page', { timeout: WAIT_MS });
      await more('#xw-play-here');
      const tab = await Promise.race([opened, until('a word on why not', async () => /Not sent|Open a map/.test(await says('xw-export-status')) && says('xw-export-status'))]);
      must(typeof tab !== 'string', tab);
      await tab.waitForFunction(() => window.__playRuntime, null, { timeout: WAIT_MS });
      const s = await until('the map in play', async () => { const g = await game(tab); return g.entered && g.mode === 'Field' && g; });
      must(s.x !== null, 'nobody stands on the map');
      if (shots) await tab.screenshot({ path: path.join(shots, 'play-here.png') });
      return page;
    } finally { await ctx.close(); }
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
      /* A flow that lacks something answers with what. */
      if (typeof page === 'string') { console.log(`skip ${name} (${page})`); continue; }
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
