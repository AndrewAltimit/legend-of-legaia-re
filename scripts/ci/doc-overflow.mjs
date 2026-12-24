#!/usr/bin/env node
// Which figures and tables of the built doc pages are wider than their column: a report.
//
//   scripts/ci/doc-overflow.mjs [--widths 1280,768,390] [--page subsystems/battle.html[,..]]
//       [--list] [--labels] [--json file] [--max W:figures:tables[,..]] [--site site] [--jobs 6]
//
// Every page under subsystems, formats, reference, tooling, guides and writeups is opened
// once and resized through the widths, widest first. All `<details>` are opened, so a
// folded table counts. Printed per width: the figures and tables that scroll sideways
// inside their frame, grouped by kind, and the figures cropped with no way to scroll;
// then the script errors and the pages that are themselves wider than the window.
//
//   --list     one line per box: page, kind, pixels hidden, the caption or first header
//   --labels   also the SVG labels under 11px on screen, labels of one figure that
//              overlap, and labels that leave the drawing (checked at the widest width)
//   --json     every record, for a script
//   --max      exit 1 when a width has more scrolling figures or tables than given
//
// The kinds. Figures: `svg` a drawing, `strip` a timing strip, `html` any other markup.
// Tables: `layout` a byte layout, `words` a column of 24 or more characters, `numbers`
// the rest.
//
// It needs playwright-core and a Chromium, which the doc gates' CI job does not have, so
// it is run by hand. Requests that leave the served site are refused: the text is measured in
// the fallback fonts, as doc-capture.mjs does. Run `python3 site/_gen.py` first.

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
const widths = String(arg('widths', '1280,768,390')).split(',').map(Number).sort((a, b) => b - a);
const jobs = +arg('jobs', 6);
const SECTIONS = ['subsystems', 'formats', 'reference', 'tooling', 'guides', 'writeups'];

function docPages() {
  const out = [];
  const walk = (dir) => {
    for (const e of fs.readdirSync(path.join(site, '_content', dir), { withFileTypes: true })) {
      const rel = `${dir}/${e.name}`;
      if (e.isDirectory()) walk(rel);
      else if (e.name.endsWith('.html') && fs.existsSync(path.join(site, rel))) out.push(rel);
    }
  };
  SECTIONS.forEach(walk);
  return out.sort();
}
const pages = arg('page') ? String(arg('page')).split(',') : docPages();

/* Runs in the page. */
function measure({ labels }) {
  const text = (el) => (el ? el.textContent.replace(/\s+/g, ' ').trim() : '');
  const shown = (el) => el.getClientRects().length > 0 && el.clientWidth > 0;
  const out = { boxes: [], labels: [] };
  document.querySelectorAll('.content figure').forEach((f, i) => {
    if (!shown(f)) return;
    const svg = f.querySelector(':scope > svg, :scope > * > svg');
    const kind = f.classList.contains('timing-strip') ? 'strip' : svg ? 'svg' : 'html';
    let hidden = f.scrollWidth - f.clientWidth;
    let clipped = 0;
    /* A scroller inside the frame counts for the figure; its table is counted as a table. */
    f.querySelectorAll('div, ol, ul').forEach((d) => {
      if (d.closest('.table-wrap') || !shown(d)) return;
      const over = d.scrollWidth - d.clientWidth;
      const how = getComputedStyle(d).overflowX;
      if (over > 1 && (how === 'auto' || how === 'scroll')) hidden = Math.max(hidden, over);
      else if (over > 1 && how === 'hidden') clipped = Math.max(clipped, over);
    });
    const vb = svg && svg.viewBox.baseVal ? svg.viewBox.baseVal.width : 0;
    const rec = { what: 'figure', i, kind, cls: f.className, hidden, clipped, vb, svgs: f.querySelectorAll('svg').length, name: text(f.querySelector('figcaption')).slice(0, 110) };
    out.boxes.push(rec);
    if (!labels) return;
    f.querySelectorAll('svg').forEach((s) => {
      const box = s.getBoundingClientRect();
      if (!box.width) return;
      const ts = [...s.querySelectorAll('text')].map((t) => {
        const m = t.getScreenCTM();
        return { t: text(t), r: t.getBoundingClientRect(), px: parseFloat(getComputedStyle(t).fontSize) * Math.hypot(m.a, m.b) };
      }).filter((t) => t.t && t.r.width);
      const say = (issue, t, extra) => out.labels.push({ i, issue, label: t.t.slice(0, 60), extra, name: rec.name });
      const small = ts.filter((t) => t.px < 10.95);
      if (small.length) say('small', small.reduce((a, b) => (a.px < b.px ? a : b)), `${Math.min(...small.map((t) => t.px)).toFixed(1)}px, ${small.length} of ${ts.length}`);
      ts.forEach((a, k) => {
        if (a.r.left < box.left - 1.5 || a.r.right > box.right + 1.5 || a.r.bottom > box.bottom + 2 || a.r.top < box.top - 2) say('outside', a, '');
        for (const b of ts.slice(k + 1)) {
          const w = Math.min(a.r.right, b.r.right) - Math.max(a.r.left, b.r.left);
          const h = Math.min(a.r.bottom, b.r.bottom) - Math.max(a.r.top, b.r.top);
          if (w > 2 && h > 0.45 * Math.min(a.r.height, b.r.height)) say('overlap', a, b.t.slice(0, 60));
        }
      });
    });
  });
  document.querySelectorAll('.content .table-wrap').forEach((w, i) => {
    const t = w.querySelector(':scope > table');
    if (!t || !shown(w)) return;
    const kind = t.matches('.layout, .byte-layout') ? 'layout' : t.querySelector('.tc-prose, .tc-text') ? 'words' : 'numbers';
    const cols = Math.max(0, ...[...t.rows].slice(0, 6).map((r) => r.cells.length));
    out.boxes.push({ what: 'table', i, kind, cls: t.className, hidden: Math.max(w.scrollWidth - w.clientWidth, 0), clipped: 0, cols, rows: t.rows.length, name: text(t.rows[0]).slice(0, 110) });
  });
  out.wide = document.documentElement.scrollWidth - document.documentElement.clientWidth;
  return out;
}

const { port, stop } = await serveSite(site);
const browser = await launchChromium({ gl: 'swiftshader' });
const records = [];
const labelRecords = [];
const problems = [];
try {
  const queue = pages.slice();
  await Promise.all(Array.from({ length: Math.min(jobs, pages.length) }, async () => {
    const context = await browser.newContext({ viewport: { width: widths[0], height: 900 } });
    await context.route((url) => url.hostname !== '127.0.0.1', (route) => route.abort());
    const page = await context.newPage();
    let at = '';
    page.on('pageerror', (e) => problems.push(`${at}: ${String(e).slice(0, 120)}`));
    for (let rel = queue.shift(); rel; rel = queue.shift()) {
      at = rel;
      await page.setViewportSize({ width: widths[0], height: 900 });
      await page.goto(`http://127.0.0.1:${port}/${rel}`, { waitUntil: 'load' });
      await page.evaluate(() => { document.querySelectorAll('.content details').forEach((d) => { d.open = true; }); });
      for (const width of widths) {
        await page.setViewportSize({ width, height: 900 });
        await page.evaluate(() => { window.dispatchEvent(new Event('resize')); return new Promise((r) => setTimeout(r, 120)); });
        const got = await page.evaluate(measure, { labels: !!arg('labels') });
        if (got.wide > 1) problems.push(`${rel}: the page is ${got.wide}px wider than a ${width}px window`);
        got.boxes.forEach((b) => records.push({ page: rel, width, ...b }));
        got.labels.forEach((l) => labelRecords.push({ page: rel, width, ...l }));
      }
    }
    await context.close();
  }));
} finally {
  await browser.close();
  stop();
}

records.sort((a, b) => b.width - a.width || (a.page < b.page ? -1 : a.page > b.page ? 1 : a.i - b.i));
const median = (xs) => xs.sort((a, b) => a - b)[Math.floor(xs.length / 2)] || 0;
const totals = {};
for (const width of widths) {
  console.log(`\n${width}px`);
  for (const what of ['figure', 'table']) {
    const all = records.filter((r) => r.width === width && r.what === what);
    const wide = all.filter((r) => r.hidden > 1);
    (totals[width] = totals[width] || {})[what] = wide.length;
    const kinds = [...new Set(all.map((r) => r.kind))].sort().map((k) => {
      const of = wide.filter((r) => r.kind === k);
      return of.length ? `${k} ${of.length} (median ${median(of.map((r) => r.hidden))}px hidden)` : null;
    }).filter(Boolean);
    const cut = all.filter((r) => r.clipped > 1).length;
    console.log(`  ${what}s: ${wide.length} of ${all.length} scroll${kinds.length ? ': ' + kinds.join(', ') : ''}${cut ? `; ${cut} cropped` : ''}`);
    if (arg('list')) for (const r of all.filter((x) => x.hidden > 1 || x.clipped > 1)) console.log(`    ${r.page} [${r.i}] ${r.kind} ${r.hidden || r.clipped}px  ${r.name}`);
  }
}
if (arg('labels')) {
  console.log(`\nlabels at ${widths[0]}px`);
  for (const l of labelRecords.filter((x) => x.width === widths[0])) console.log(`  ${l.issue} ${l.page} [${l.i}] "${l.label}" ${l.extra}`);
}
problems.forEach((x) => console.log(`problem ${x}`));
if (typeof arg('json') === 'string') fs.writeFileSync(arg('json'), JSON.stringify({ boxes: records, labels: labelRecords }, null, 1));

let over = 0;
for (const lim of String(arg('max', '')).split(',').filter(Boolean)) {
  const [w, f, t] = lim.split(':').map(Number);
  if (!totals[w]) continue;
  if (totals[w].figure > f || totals[w].table > t) { console.error(`${w}px: more boxes scroll than the limit of ${f} figures and ${t} tables`); over = 1; }
}
process.exit(over);
