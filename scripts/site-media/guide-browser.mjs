#!/usr/bin/env node
// The guides' browser pictures: one PNG per shot, of a site page (served from
// `site/`) or a public web page, after a short list of steps.
//
//   node scripts/site-media/guide-browser.mjs SHOTS.json OUT_DIR
//
// SHOTS.json is `{ "site": "<dir>", "shots": [ ... ] }`, written by
// guide-shots.py from media.toml's `[[guide]]` rows with `kind = "page"`.
// Every shot shares one browser context, so a disc (LEGAIA_DISC_BIN, given to
// the first shot with `disc` set) is read once and later pages take it from
// the site's own disc cache. A shot is
//   { name, url, viewport: [w, h], scheme: "dark"|"light", steps: [...],
//     clip: "<selector>" | [x, y, w, h], pad: px, disc: "<selector>" }
// `url` is a site path (`play.html`) or an absolute `https://` address.
// `clip` as a selector shoots that element's box (grown by `pad`); as a
// rectangle, that part of the viewport; left out, the whole viewport.
//
// Steps, in order:
//   { wait: ms }               let the page run
//   { waitFor: "js" }          wait until the expression is truthy (300 s)
//   { waitForSel: "sel" }      wait until the selector is visible
//   { click: "sel" }           click the first match
//   { scrollTo: "sel" }        put an element at the top, under the site's 56 px header
//   { select: ["sel", value] } pick a <select> option
//   { type: "text", into: "sel" }   type into a field
//   { eval: "js" }             run a page expression (awaited)
//   { hide: "sel" }            hide every match (a cookie banner, a toast)
//   { upload: ["sel", "path"] }   give a file input a file (a path from the repo root)

import fs from 'fs';
import path from 'path';
import { launchChromium, serveSite } from '../ci/browser-session.mjs';

const [shotsFile, outDir] = process.argv.slice(2);
if (!shotsFile || !outDir) {
  console.error('usage: guide-browser.mjs SHOTS.json OUT_DIR');
  process.exit(2);
}
const spec = JSON.parse(fs.readFileSync(shotsFile, 'utf8'));
const disc = process.env.LEGAIA_DISC_BIN;
const log = (m) => console.error(`guide-browser: ${m}`);
fs.mkdirSync(outDir, { recursive: true });

const { port, stop } = await serveSite(path.resolve(spec.site));
const base = `http://127.0.0.1:${port}/`;
const browser = await launchChromium({ gl: 'egl', vsync: true });
const contexts = {};
const contextFor = async (scheme) => {
  if (!contexts[scheme]) {
    contexts[scheme] = await browser.newContext({ viewport: { width: 1280, height: 800 }, colorScheme: scheme });
  }
  return contexts[scheme];
};

async function step(page, s) {
  if (s.wait !== undefined) return page.waitForTimeout(s.wait);
  if (s.waitFor) return page.waitForFunction(s.waitFor, null, { timeout: 300000 });
  if (s.waitForSel) return page.locator(s.waitForSel).first().waitFor({ state: 'visible', timeout: 300000 });
  if (s.click) return page.click(s.click, { timeout: 30000 });
  if (s.scrollTo) {
    return page.evaluate((sel) => {
      const el = document.querySelector(sel);
      if (el) window.scrollTo({ top: el.getBoundingClientRect().top + window.scrollY - 72, behavior: 'instant' });
    }, s.scrollTo);
  }
  if (s.select) return page.selectOption(s.select[0], s.select[1]);
  if (s.type !== undefined) {
    if (s.into) await page.click(s.into);
    return page.keyboard.type(s.type, { delay: 20 });
  }
  if (s.eval) return page.evaluate(`(async () => { ${s.eval} })()`);
  if (s.hide) {
    return page.evaluate((sel) => document.querySelectorAll(sel).forEach((e) => { e.style.display = 'none'; }), s.hide);
  }
  if (s.upload) return page.setInputFiles(s.upload[0], path.resolve(spec.repo || '.', s.upload[1]));
  throw new Error(`unknown step ${JSON.stringify(s)}`);
}

let failed = 0;
for (const shot of spec.shots) {
  const context = await contextFor(shot.scheme || 'dark');
  const page = await context.newPage();
  const [w, h] = shot.viewport || [1280, 800];
  await page.setViewportSize({ width: w, height: h });
  try {
    const url = /^https?:/.test(shot.url) ? shot.url : base + shot.url;
    log(`${shot.name}: ${url}`);
    await page.goto(url, { waitUntil: 'networkidle', timeout: 120000 });
    if (shot.disc) {
      if (!disc) throw new Error('LEGAIA_DISC_BIN unset');
      await page.setInputFiles(shot.disc, disc);
    }
    for (const s of shot.steps || []) await step(page, s);
    const out = path.join(outDir, `${shot.name}.png`);
    if (typeof shot.clip === 'string') {
      const box = await page.locator(shot.clip).first().boundingBox();
      if (!box) throw new Error(`no ${shot.clip}`);
      const pad = shot.pad || 0;
      const x = Math.max(0, box.x - pad), y = Math.max(0, box.y - pad);
      await page.screenshot({ path: out, clip: { x, y, width: Math.min(w - x, box.width + 2 * pad), height: box.height + 2 * pad } });
    } else if (Array.isArray(shot.clip)) {
      const [x, y, cw, ch] = shot.clip;
      await page.screenshot({ path: out, clip: { x, y, width: cw, height: ch } });
    } else {
      await page.screenshot({ path: out });
    }
    log(`${shot.name}: wrote ${out}`);
  } catch (e) {
    failed++;
    log(`${shot.name}: FAILED ${e.message}`);
  }
  await page.close();
}
await browser.close();
stop();
process.exit(failed ? 1 : 0);
