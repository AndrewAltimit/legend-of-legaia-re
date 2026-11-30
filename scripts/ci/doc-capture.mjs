#!/usr/bin/env node
// Headless screenshots of built site pages for doc review: a report tool, never a gate.
//
//   scripts/ci/doc-capture.mjs --page subsystems/battle.html[,formats/tmd.html,..]
//       [--widths 1280,390] [--themes dark,light] [--section id[,id..]] [--selector css]
//       [--out dir] [--site site] [--keep-chrome] [--height 900] [--metrics]
//       [--clip [px]] [--allow-offhost]
//
// One PNG per (page, width, theme[, section]) lands in --out (default target/doc-capture),
// named <page>--<section|full>--<width>-<theme>.png, and the path is printed.
//
// What a plain full-page screenshot gets wrong, and this fixes from the script side (the
// pages themselves carry no capture flag):
//   - the fixed top bar and the sticky table headers are painted once per viewport and
//     land in the middle of a tall capture, over the text. They are made static, and the
//     shell chrome (bar, rail, sidebar) is made invisible unless --keep-chrome; its columns
//     stay reserved, so the article is exactly as wide as a reader sees it.
//   - `--section` crops to the named `section.doc-section` (or any element id); a heading
//     id (h2 / h3 / h4) captures from that heading to the next heading of its level or
//     higher. `--selector` crops to the first match of a CSS selector instead.
//   - `--themes` sets the stored theme before first paint, the way the top-bar toggle does.
//
// A capture taller than the browser will hand back in one piece (a long section, a whole
// page) times out. `--clip` takes it as viewport-sized tiles instead: the page is scrolled
// and each screenful saved as `...--<width>-<theme>.<nn>.png`, `--clip 1600` setting the
// tile height. The tiles of one capture abut, with no overlap.
//
// Requests that leave the served site (the web fonts) are refused, so a capture does not
// wait on the network and reads the same offline; text falls back to the stack's next
// face. `--allow-offhost` lets them through when the real fonts matter.
//
// `--metrics` prints, per capture, the document's scroll width against the viewport (a
// page wider than its screen) and the measured characters per line of the first long
// paragraph, which is what a typography review wants beside the picture.
//
// Run `python3 site/_gen.py` first. Needs playwright-core (PLAYWRIGHT_CORE names its
// directory when `~/.npm/_npx` does not hold one); no wasm bundle is needed for doc pages.

import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';
import { launchChromium, serveSite } from './browser-session.mjs';

const arg = (name, dflt) => {
  const i = process.argv.indexOf('--' + name);
  return i < 0 ? dflt : (process.argv[i + 1] && !process.argv[i + 1].startsWith('--') ? process.argv[i + 1] : true);
};
const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const site = path.resolve(arg('site', path.join(REPO, 'site')));
const outDir = path.resolve(arg('out', path.join(REPO, 'target', 'doc-capture')));
const pages = String(arg('page', '')).split(',').filter(Boolean);
const widths = String(arg('widths', '1280,390')).split(',').map(Number);
const themes = String(arg('themes', 'dark,light')).split(',');
const sections = arg('section') ? String(arg('section')).split(',') : [null];
const selector = arg('selector') === true ? null : arg('selector', null);
const keepChrome = !!arg('keep-chrome');
const height = +arg('height', 900);
const metrics = !!arg('metrics');
const clip = arg('clip') ? (arg('clip') === true ? 1400 : +arg('clip')) : 0;
const allowOffhost = !!arg('allow-offhost');

if (!pages.length) {
  console.error('usage: doc-capture.mjs --page <path.html>[,..] [--widths 1280,390] [--themes dark,light] [--section id,..] [--out dir]');
  process.exit(2);
}

const STATIC_CSS = `
  .topbar { position: absolute !important; }
  .table-wrap thead th, thead th { position: static !important; }
  html { scroll-behavior: auto !important; }
  *, *::before, *::after { transition: none !important; animation: none !important; }
`;
/* Hidden, not removed: the docs grid still reserves the sidebar and TOC columns, so the
 * article keeps the width a reader sees at this viewport. */
const NO_CHROME_CSS = `
  .topbar, .rail, .sidebar, .sidebar-overlay, .search-overlay, .skip-link { visibility: hidden !important; }
  .toc-rail { position: static !important; }
`;

/* Wrap a heading and everything up to the next heading of its level or higher in one
 * box, so a single element can be cropped. Returns that box's id, or null. */
function isolateHeadingRun(id) {
  const el = document.getElementById(id);
  if (!el) return null;
  if (!/^H[2-6]$/.test(el.tagName) || (el.tagName === 'H2' && el.closest('section.doc-section'))) {
    const sec = el.tagName === 'H2' ? el.closest('section.doc-section') : el;
    sec.setAttribute('data-capture', id);
    return id;
  }
  const level = +el.tagName[1];
  const box = document.createElement('div');
  box.setAttribute('data-capture', id);
  el.parentNode.insertBefore(box, el);
  let n = el;
  while (n) {
    const next = n.nextSibling;
    box.appendChild(n);
    if (!next || (next.nodeType === 1 && /^H[2-6]$/.test(next.tagName) && +next.tagName[1] <= level)) break;
    n = next;
  }
  return id;
}

function pageMetrics() {
  const doc = document.documentElement;
  const out = { scrollWidth: doc.scrollWidth, viewport: window.innerWidth };
  const ps = [...document.querySelectorAll('section.doc-section > p')].filter((p) => p.textContent.trim().length > 400);
  if (ps.length) {
    const p = ps[0];
    const range = document.createRange();
    range.selectNodeContents(p);
    const lines = new Set([...range.getClientRects()].map((r) => Math.round(r.top)));
    const cs = getComputedStyle(p);
    out.para = {
      chars: p.textContent.trim().length,
      lines: lines.size,
      charsPerLine: Math.round(p.textContent.trim().length / Math.max(1, lines.size)),
      widthPx: Math.round(p.getBoundingClientRect().width),
      fontPx: parseFloat(cs.fontSize),
      lineHeight: +(parseFloat(cs.lineHeight) / parseFloat(cs.fontSize)).toFixed(2),
    };
  }
  return out;
}

fs.mkdirSync(outDir, { recursive: true });
const { port, stop } = await serveSite(site);
const browser = await launchChromium({ gl: 'swiftshader' });
let failed = 0;
try {
  for (const theme of themes) {
    for (const width of widths) {
      const context = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: 1 });
      if (!allowOffhost) {
        await context.route((url) => url.hostname !== '127.0.0.1', (route) => route.abort());
      }
      await context.addInitScript((t) => { try { localStorage.setItem('site-theme', t); } catch (e) { /* private */ } }, theme);
      for (const rel of pages) {
        const page = await context.newPage();
        await page.goto(`http://127.0.0.1:${port}/${rel}`, { waitUntil: 'load' });
        await page.evaluate(() => document.fonts.ready);
        await page.addStyleTag({ content: STATIC_CSS + (keepChrome ? '' : NO_CHROME_CSS) });
        /* The sticky-header decision is measured (layout.js fitTables); let it re-run. */
        await page.evaluate(() => window.dispatchEvent(new Event('resize')));
        await page.waitForTimeout(150);
        const stem = rel.replace(/\.html$/, '').replace(/\//g, '_');
        for (const sec of sections) {
          const file = path.join(outDir, `${stem}--${sec || (selector ? 'sel' : 'full')}--${width}-${theme}.png`);
          let target = null;
          if (sec) {
            const id = await page.evaluate(isolateHeadingRun, sec);
            if (!id) { console.error(`  MISSING  ${rel}#${sec}`); failed++; continue; }
            target = page.locator(`[data-capture="${sec}"]`).first();
          } else if (selector) {
            target = page.locator(selector).first();
            if (!(await target.count())) { console.error(`  MISSING  ${rel} ${selector}`); failed++; continue; }
          }
          if (clip) {
            /* Tiles: scroll the page and save each screenful of the target's box. */
            const box = target
              ? await target.evaluate((el) => { const r = el.getBoundingClientRect(); return { x: r.left + scrollX, y: r.top + scrollY, w: r.width, h: r.height }; })
              : await page.evaluate(() => ({ x: 0, y: 0, w: document.documentElement.clientWidth, h: document.documentElement.scrollHeight }));
            await page.setViewportSize({ width, height: clip });
            let n = 0;
            for (let y = box.y; y < box.y + box.h; y += clip, n++) {
              const h = Math.min(clip, box.y + box.h - y);
              await page.evaluate((top) => window.scrollTo(0, top), y);
              const at = await page.evaluate(() => scrollY);
              const tile = file.replace(/\.png$/, `.${String(n).padStart(2, '0')}.png`);
              await page.screenshot({ path: tile, clip: { x: Math.max(0, box.x), y: y - at, width: Math.max(1, Math.min(box.w, width)), height: Math.max(1, h) } });
              console.log(tile);
            }
            await page.setViewportSize({ width, height });
          } else if (target) {
            await target.screenshot({ path: file });
          } else {
            await page.screenshot({ path: file, fullPage: true });
          }
          const m = metrics ? ' ' + JSON.stringify(await page.evaluate(pageMetrics)) : '';
          if (!clip || m) console.log((clip ? file.replace(/\.png$/, '.*.png') : file) + m);
        }
        await page.close();
      }
      await context.close();
    }
  }
} finally {
  await browser.close();
  stop();
}
process.exit(failed ? 1 : 0);
