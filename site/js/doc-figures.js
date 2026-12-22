/* Figures and tables wider than their column, on the doc pages.
 *
 * A drawing about 860 units wide cannot shrink to a phone: its labels would be 5px high.
 * On a phone each `figure.diagram` that does not fit takes the first of these that works,
 * and a button under it shows the drawing whole:
 *   1. Parts. A drawing with empty gaps between its columns is cut there, and the parts
 *      stand one under the other, left part first (foldPlan).
 *   2. A list. A drawing of boxes and arrows becomes a list of the boxes in the order the
 *      arrows give, each with the boxes it leads to (readGraph).
 *   3. Parts again, with cuts that cross arrows: an arrow leaves one part at the right
 *      edge and enters the next at the left.
 * A drawing whose bars, curves or labels leave no gap scrolls in its frame. `data-fold` on
 * the figure decides by hand: "none", "list", "parts", or the cuts in viewBox units
 * ("290 575").
 *
 * A figure or a table that scrolls fades at the edge that hides something, says so in a
 * line under it, and takes the keyboard's focus so that the arrow keys move it. That holds
 * at every width.
 *
 * With scripts off every wide figure scrolls in its frame (styles.css). */
(function () {
  const PHONE = window.matchMedia('(max-width: 720px)');  /* the width in styles.css, "Folded figures" */
  const MIN_LABEL = 11;  /* smallest label on screen, px */
  const STEP = 2;        /* candidate cuts, viewBox units */
  const SHAPES = 'text, rect, circle, ellipse, line, path, polyline, polygon, image, use';

  const words = (el) => (el.textContent || '').replace(/\s+/g, ' ').trim();
  const nameOf = (n) => words(n.texts[0].el) + (n.twin && n.texts[1] ? ' ' + words(n.texts[1].el) : '');
  const boxDist = (b, p) => Math.hypot(Math.max(b.x0 - p[0], 0, p[0] - b.x1), Math.max(b.y0 - p[1], 0, p[1] - b.y1));
  const hasMarker = (el, m) => { const v = el.getAttribute(m) || getComputedStyle(el).getPropertyValue(m); return !!v && v !== 'none'; };

  /* Every drawn shape in viewBox units. `kind`: 'text', 'solid' (a box or a dot, which a
   * cut must not touch), 'bar' (a box too wide for one part) or 'edge' (a line). */
  function shapesOf(svg, maxW) {
    const vb = svg.viewBox.baseVal;
    const frame = svg.getBoundingClientRect();
    const k0 = vb.width / frame.width;
    const out = [];
    svg.querySelectorAll(SHAPES).forEach((el) => {
      if (el.closest('defs, marker, clipPath, mask, pattern, symbol')) return;
      const r = el.getBoundingClientRect();
      if (!r.width && !r.height) return;
      const s = { el, x0: (r.left - frame.left) * k0 + vb.x, x1: (r.right - frame.left) * k0 + vb.x,
        y0: (r.top - frame.top) * k0 + vb.y, y1: (r.bottom - frame.top) * k0 + vb.y };
      const w = s.x1 - s.x0;
      const line = /^(line|polyline)$/.test(el.tagName) || (el.tagName === 'path' && getComputedStyle(el).fill === 'none');
      if (el.tagName === 'text') s.kind = 'text';
      else if (line || el.tagName === 'path') { pieces(el, s, line).forEach((x) => out.push(x)); return; }
      else s.kind = w > maxW * 0.92 ? 'bar' : 'solid';
      out.push(s);
    });
    /* What a clip path hides is not there. */
    out.forEach((s) => {
      const g = s.el.closest('[clip-path]');
      const id = g && (/#([^)"']+)/.exec(g.getAttribute('clip-path')) || [])[1];
      const c = id && svg.querySelector(`[id="${id}"] > rect`);
      if (!c) return;
      const [x, y, w, h] = ['x', 'y', 'width', 'height'].map((a) => +c.getAttribute(a));
      Object.assign(s, { x0: Math.max(s.x0, x), x1: Math.min(s.x1, x + w), y0: Math.max(s.y0, y), y1: Math.min(s.y1, y + h) });
      if (s.pts) s.pts = s.pts.filter((p) => p[0] >= x && p[0] <= x + w && p[1] >= y && p[1] <= y + h);
      if (s.x1 < s.x0 || s.y1 < s.y0 || (s.pts && !s.pts.length)) s.kind = 'none';
    });
    for (let i = out.length - 1; i >= 0; i--) if (out[i].kind === 'none') out.splice(i, 1);
    /* A small open V at the end of a line is a drawn arrowhead too. */
    out.forEach((s) => {
      if (s.kind !== 'edge' || s.x1 - s.x0 > 13 || s.y1 - s.y0 > 13 || s.heads.some(Boolean)) return;
      const bent = Math.hypot(s.pts[0][0] - s.pts[s.pts.length - 1][0], s.pts[0][1] - s.pts[s.pts.length - 1][1]);
      const run = s.pts.reduce((n, q, i) => (i ? n + Math.hypot(q[0] - s.pts[i - 1][0], q[1] - s.pts[i - 1][1]) : 0), 0);
      if (run > bent * 1.15 && out.some((o) => o !== s && o.kind === 'edge' && [o.pts[0], o.pts[o.pts.length - 1]].some((q) => boxDist(s, q) < 4))) s.kind = 'tip';
    });
    /* A line that stops at a drawn arrowhead has a head there. */
    const tips = out.filter((s) => s.kind === 'tip');
    out.filter((s) => s.kind === 'edge').forEach((s) => {
      const at = (p) => tips.some((t) => boxDist(t, p) < 4);
      s.heads[0] = s.heads[0] || at(s.pts[0]);
      s.heads[1] = s.heads[1] || at(s.pts[s.pts.length - 1]);
    });
    return out;

    /* One path may draw several lines ("M..L.. M..L.."), or several arrowheads. */
    function pieces(el, whole, line) {
      const d = el.tagName === 'path' ? el.getAttribute('d') : '';
      const subs = /^[^m]*$/.test(d) && (d.match(/M/g) || []).length > 1 ? d.split(/(?=M)/).filter((t) => /[^M\d\s.,-]/.test(t)) : [null];
      const to = el.getScreenCTM();
      const ends = [hasMarker(el, 'marker-start'), hasMarker(el, 'marker-end')];
      return subs.map((sub, k) => {
        let from = el;
        if (sub) { from = document.createElementNS('http://www.w3.org/2000/svg', 'path'); from.setAttribute('d', sub); }
        /* Where the line runs, so that a cut knows its height and slope there. */
        const length = from.getTotalLength();
        const n = Math.min(80, Math.max(4, Math.ceil(length / 8)));
        const pts = [];
        for (let i = 0; i <= n; i++) {
          const p = from.getPointAtLength(length * i / n).matrixTransform(to);
          pts.push([(p.x - frame.left) * k0 + vb.x, (p.y - frame.top) * k0 + vb.y]);
        }
        const xs = pts.map((p) => p[0]); const ys = pts.map((p) => p[1]);
        const s = sub ? { el, x0: Math.min(...xs), x1: Math.max(...xs), y0: Math.min(...ys), y1: Math.max(...ys) } : { ...whole };
        if (line) return { ...s, kind: 'edge', pts, heads: [ends[0] && k === 0, ends[1] && k === subs.length - 1] };
        if (s.x1 - s.x0 < 16 && s.y1 - s.y0 < 16) return { ...s, kind: 'tip' };
        return { ...s, kind: s.x1 - s.x0 > maxW * 0.92 ? 'bar' : 'solid' };
      });
    }
  }

  /* What a cut at x costs: Infinity through a label or a box, 1 for each arrow, more for
   * an arrow that is not level there, and 10 for a line without a head (a curve, an axis). */
  function cutCost(shapes, x) {
    let cost = 0;
    for (const s of shapes) {
      const pad = s.kind === 'text' ? 3 : 1;
      if (x <= s.x0 - pad || x >= s.x1 + pad) continue;
      if (s.kind === 'tip') { cost += 3; continue; }
      if (s.kind !== 'edge') return Infinity;
      if (s.x1 - s.x0 < 6) { cost += 6; continue; }  /* along an upright line */
      cost += s.heads.some(Boolean) ? 1 : 10;
      for (let i = 1; s.pts && i < s.pts.length; i++) {
        const [a, b] = [s.pts[i - 1], s.pts[i]];
        if ((a[0] - x) * (b[0] - x) <= 0 && Math.abs(b[1] - a[1]) > Math.abs(b[0] - a[0]) * 0.1) cost += 2;
      }
    }
    return cost;
  }

  /* The cuts of a drawing for parts at most maxW units wide: the fewest parts, then the
   * fewest arrows cut. Null when no gap allows it. */
  function foldPlan(shapes, maxW, cost = cutCost) {
    const x0 = Math.min(...shapes.map((s) => s.x0)) - 3;
    const x1 = Math.max(...shapes.map((s) => s.x1)) + 3;
    if (x1 - x0 <= maxW) return { cuts: [x0, x1], cost: 0 };
    const at = [{ x: x0, parts: 0, cost: 0, from: null }];
    for (let x = x0 + STEP; x < x1 + STEP; x += STEP) {
      const here = Math.min(x, x1);
      const c = here === x1 ? 0 : cost(shapes, here);
      if (c === Infinity) continue;
      let best = null;
      for (const p of at) {
        if (here - p.x > maxW) continue;
        const t = { x: here, parts: p.parts + 1, cost: p.cost + c, from: p };
        if (!best || t.parts < best.parts || (t.parts === best.parts && t.cost < best.cost)) best = t;
      }
      if (best) at.push(best);
    }
    const last = at[at.length - 1];
    if (last.x !== x1) return null;
    const cuts = [];
    for (let n = last; n; n = n.from) cuts.unshift(n.x);
    /* A part of labels alone has lost the rows it names. */
    for (let i = 1; i < cuts.length; i++) if (!shapes.some((s) => !/text|edge|tip/.test(s.kind) && s.x0 >= cuts[i - 1] - 1 && s.x1 <= cuts[i] + 1)) return null;
    return { cuts, cost: last.cost };
  }

  /* ---------- A box-and-arrow drawing as a list ----------
   * Reads the drawing back into boxes and the arrows between them. Returns
   * { items, why }: `items` in reading order, or null with the reason when a shape
   * is left over that a list could not state. */
  const NEAR = 15;
  const inside = (o, s, pad = 2) => s.x0 >= o.x0 - pad && s.x1 <= o.x1 + pad && s.y0 >= o.y0 - pad && s.y1 <= o.y1 + pad;

  /* Lines of loose text that belong together: one under the other, close, aligned. */
  function textBlocks(texts) {
    const blocks = [];
    texts.slice().sort((a, b) => a.y0 - b.y0 || a.x0 - b.x0).forEach((t) => {
      const b = blocks.find((c) => {
        const l = c.texts[c.texts.length - 1];
        const gap = t.y0 - l.y1;
        const aligned = Math.abs(t.x0 - l.x0) < 3 || Math.abs(t.x1 - l.x1) < 3 || Math.abs(t.x0 + t.x1 - l.x0 - l.x1) < 6;
        return aligned && gap > -6 && gap < 7;
      });
      if (!b) { blocks.push({ texts: [t], x0: t.x0, x1: t.x1, y0: t.y0, y1: t.y1, plain: true }); return; }
      b.texts.push(t);
      b.x0 = Math.min(b.x0, t.x0); b.x1 = Math.max(b.x1, t.x1); b.y1 = Math.max(b.y1, t.y1);
    });
    return blocks;
  }

  /* A drawing laid out in rows (a record's fields, layers, a table of boxes): the rows
   * from top to bottom, each with its heading and its boxes from left to right. A label
   * over or under one box goes into it. Null for a chart, whose numbers name an axis. */
  function readRows(nodes, links, notes) {
    const rows = [];
    nodes.slice().sort((a, b) => a.y0 - b.y0).forEach((n) => {
      const mid = (n.y0 + n.y1) / 2;
      const row = rows.find((w) => Math.abs(w.mid - mid) < 9);
      if (row) { row.cells.push(n); row.y1 = Math.max(row.y1, n.y1); } else rows.push({ mid, y0: n.y0, y1: n.y1, cells: [n], heads: [], tails: [] });
    });
    rows.forEach((w) => w.cells.sort((a, b) => a.x0 - b.x0));
    /* The one box that several rows start from, at their left, is read first. */
    const root = rows.length > 2 && rows.map((w) => w.cells[0]).find((n) => links.filter((l) => l.from === n).length > 1 && !links.some((l) => l.to === n) && nodes.every((o) => o === n || o.x0 >= n.x1));
    if (root) {
      const at = rows.find((w) => w.cells[0] === root);
      at.cells.shift();
      if (!at.cells.length) rows.splice(rows.indexOf(at), 1);
      rows.unshift({ mid: -Infinity, y0: -Infinity, y1: -Infinity, cells: [root], heads: [], tails: [] });
    }
    const rest = [];
    for (const t of notes.sort((a, b) => a.y0 - b.y0 || a.x0 - b.x0)) {
      const c = (t.x0 + t.x1) / 2;
      const beside = rows.find((w) => t.y0 < w.y1 && t.y1 > w.y0);
      if (beside) { (t.x1 <= beside.cells[0].x0 + 4 ? beside.heads : beside.tails).push(t); continue; }
      const first = rows.find((w) => w.y0 >= t.y1 - 4 && Math.abs(w.cells[0].x0 - t.x0) < 6);
      const title = first && first.y0 - t.y1 < 26 && !/^[+\d]/.test(words(t.texts[0].el)) && Math.abs(c - (first.cells[0].x0 + first.cells[0].x1) / 2) > 8;
      if (title) { first.heads.push(t); continue; }
      const cell = nodes.filter((n) => (c >= n.x0 && c <= n.x1 || Math.abs(t.x0 - n.x0) < 6) && t.x1 - t.x0 <= (n.x1 - n.x0) * 1.15 + 8)
        .map((n) => ({ n, d: Math.max(n.y0 - t.y1, t.y0 - n.y1) })).filter((x) => x.d < 20).sort((a, b) => a.d - b.d)[0];
      if (cell) { (cell.n.asides = cell.n.asides || []).push(t); continue; }
      if (/^[\d.,%+x-]+$/.test(words(t.texts[0].el))) return null;
      const under = rows.find((w) => w.y0 >= t.y1 - 4);
      if (under && under.y0 - t.y1 < 26) under.heads.push(t); else rest.push(t);
    }
    rows.forEach((w) => { if (w.cells.length === 1) { w.cells[0].asides = (w.cells[0].asides || []).concat(w.tails); w.tails = []; } });
    links = links.filter((l) => !l.plain || l.label.texts.length);
    const items = rows.map((w) => ({ row: w, y0: w.y0 })).concat(rest).sort((a, b) => a.y0 - b.y0);
    return { items, links, byRows: true };
  }

  function readGraph(shapes) {
    const fail = (why) => ({ items: null, why });
    const texts = shapes.filter((s) => s.kind === 'text');
    const edges = shapes.filter((s) => s.kind === 'edge');
    const solids = shapes.filter((s) => s.kind === 'solid' || s.kind === 'bar');
    const rects = solids.filter((s) => s.el.tagName === 'rect');
    if (solids.some((s) => s.el.tagName !== 'rect' && !rects.some((r) => inside(r, s)))) return fail('shape');
    /* A box that holds other boxes is a frame around them, not a stop on the way. */
    const frames = rects.filter((r) => rects.some((o) => o !== r && inside(r, o)));
    let nodes = rects.filter((r) => !frames.includes(r)).map((r) => ({ ...r, texts: [] }));
    const loose = [];
    texts.forEach((t) => {
      const c = [(t.x0 + t.x1) / 2, (t.y0 + t.y1) / 2];
      const n = nodes.find((b) => boxDist(b, c) === 0);
      (n ? n.texts : loose).push(t);
    });
    if (nodes.length < 2) return fail('no boxes');
    if (nodes.some((n) => !n.texts.length)) return fail('empty box');
    const blocks = textBlocks(loose);

    /* Join the lines into nets: a branch that starts on another line belongs to it. */
    const ends = [];
    edges.forEach((e, i) => {
      if (!e.pts || e.pts.length < 2) return;
      ends.push({ e: i, p: e.pts[0], head: e.heads[0] }, { e: i, p: e.pts[e.pts.length - 1], head: e.heads[1] });
    });
    /* A line without a head that ends on loose text is a leader: the text belongs to the
     * box or the arrow at its other end. One that touches nothing divides the drawing. */
    const onEdge = (p, self, near = 3) => edges.findIndex((o, j) => j !== self && o.pts && o.pts.some((q, k) => {
      if (!k) return false;
      const a = o.pts[k - 1]; const dx = q[0] - a[0]; const dy = q[1] - a[1]; const l = dx * dx + dy * dy;
      const t = l ? Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l)) : 0;
      return Math.hypot(a[0] + t * dx - p[0], a[1] + t * dy - p[1]) < near;
    }));
    const nearest = (list, p, d0 = NEAR) => list.map((b) => ({ b, d: boxDist(b, p) })).filter((x) => x.d <= d0).sort((a, b) => a.d - b.d).map((x) => x.b)[0];
    const leaders = [];
    const gone = new Set();
    for (let k = 0; k < ends.length; k += 2) {
      const [a, b] = [ends[k], ends[k + 1]];
      if (a.head || b.head) {
        /* An arrow beside the drawing, from nothing to nothing, gives a direction. */
        const lone = (p) => !nearest(nodes, p) && !nearest(blocks, p, NEAR + 5) && !nearest(frames, p) && onEdge(p, a.e) < 0;
        if (lone(a.p) && lone(b.p)) gone.add(a.e);
        continue;
      }
      if (Math.abs(a.p[0] - b.p[0]) < 3 && Math.abs(a.p[1] - b.p[1]) > 60 && edges[a.e].x1 - edges[a.e].x0 > 3 && edges[a.e].x1 - edges[a.e].x0 < 20) return fail('a bracket over several rows');
      const node = nearest(nodes, a.p) || nearest(nodes, b.p);
      const text = nearest(blocks, a.p, NEAR + 5) || nearest(blocks, b.p, NEAR + 5);
      const both = nearest(nodes, a.p) && nearest(nodes, b.p);
      const line = Math.max(onEdge(a.p, a.e, 9), onEdge(b.p, b.e, 9));
      if (both && both === nearest(nodes, a.p)) { gone.add(a.e); continue; }  /* a tick on one box */
      if (!both && text && (node || line >= 0)) { leaders.push({ text, node, line }); gone.add(a.e); }
      else if (!node && line < 0) gone.add(a.e);
    }
    leaders.forEach((l) => { l.text.led = true; if (l.node) l.node.asides = (l.node.asides || []).concat(l.text); });
    for (let k = ends.length - 1; k >= 0; k--) if (gone.has(ends[k].e)) ends.splice(k, 1);
    /* An arrow may point at a frame; the frame's heading stands for it. */
    const headingOf = (f) => blocks.filter((b) => inside(f, b) && b.y0 - f.y0 < 34).sort((a, b) => a.y0 - b.y0)[0];
    const net = edges.map((_, i) => i);
    const find = (i) => (net[i] === i ? i : (net[i] = find(net[i])));
    for (const n of ends) {
      n.node = nearest(nodes, n.p);
      if (n.node) continue;
      const on = onEdge(n.p, n.e);
      if (on >= 0 && !n.head) { net[find(n.e)] = find(on); n.joined = true; continue; }
      const f = frames.find((o) => Math.min(Math.abs(n.p[0] - o.x0), Math.abs(n.p[0] - o.x1), Math.abs(n.p[1] - o.y0), Math.abs(n.p[1] - o.y1)) <= NEAR && boxDist(o, n.p) <= NEAR);
      n.node = nearest(blocks, n.p, NEAR + 5) || (f && headingOf(f));
      if (!n.node && !n.head) continue;  /* the open end of a trunk */
      if (!n.node) return fail(`an end at ${n.p.map(Math.round)}`);
    }
    blocks.forEach((b) => { if (ends.some((n) => n.node === b)) nodes.push(b); });

    const links = [];
    const dim = (i) => /dim/.test(edges[i].el.getAttribute('class') || '') || (getComputedStyle(edges[i].el).strokeDasharray || 'none') !== 'none';
    const nets = {};
    ends.forEach((n) => { (nets[find(n.e)] = nets[find(n.e)] || []).push(n); });
    for (const root of Object.keys(nets)) {
      const at = nets[root].filter((n) => n.node);
      const to = at.filter((n) => n.head); const from = at.filter((n) => !n.head);
      const label = { root: +root, texts: [] };
      const both = !from.length && to.length === 2;
      if (both) { links.push({ from: to[0].node, to: to[1].node, both, dim: dim(to[0].e), label }); continue; }
      if (!to.length && from.length === 2 && from.some((f) => boxDist(f.node, f.p) > 4)) continue;  /* a bracket, not a link */
      if (!to.length && from.length === 2) { links.push({ from: from[0].node, to: from[1].node, both: true, plain: true, dim: true, label }); continue; }
      if (!to.length || !from.length) return fail(to.length ? 'arrow from nowhere' : 'line without an arrow');
      from.forEach((f) => to.forEach((t) => { if (f.node !== t.node || f.e === t.e) links.push({ from: f.node, to: t.node, dim: dim(t.e), label }); }));
    }

    if (links.some((l) => l.from === l.to && (l.plain || l.from.plain || /dg-group/.test((l.from.el && l.from.el.getAttribute('class')) || '')))) return fail('a line back to itself');

    /* Loose text beside a line names that line; any other is a heading or a note. */
    const notes = [];
    leaders.filter((l) => !l.node).forEach((l) => { const x = links.find((k) => k.label.root === find(l.line)); if (x) x.label.texts.push(l.text); else l.text.led = false; });
    blocks.filter((b) => !nodes.includes(b) && !b.led).forEach((b) => {
      let best = null;
      edges.forEach((e, i) => (e.pts || []).forEach((p) => { const d = boxDist(b, p); if (d < 13 && (!best || d < best.d)) best = { d, i }; }));
      const root = best && find(best.i);
      const l = best && links.filter((x) => x.label.root === root);
      if (l && l.length) l[0].label.texts.push(b); else notes.push({ ...b, note: true });
    });

    /* Loose text that one arrow ends on is said with the arrow. */
    links.forEach((l) => {
      if (!l.to.plain || l.both || links.some((x) => x !== l && (x.to === l.to || x.from === l.to)) || l.to.texts.length > 2) return;
      l.said = l.to.texts.map((t) => words(t.el)).join(' ');
      nodes = nodes.filter((n) => n !== l.to);
    });

    /* Reading order: one connected group after another; in it a box follows the boxes
     * that lead to it, and ties go by row, then column. */
    const group = new Map(nodes.map((n, i) => [n, i]));
    links.forEach((l) => { if (l.said) group.set(l.to, group.get(l.from)); });
    for (let moved = true; moved;) {
      moved = false;
      links.forEach((l) => { const m = Math.min(group.get(l.from), group.get(l.to));
        for (const n of [l.from, l.to]) if (group.get(n) !== m) { group.set(n, m); moved = true; } });
    }
    /* What a list would garble: boxes placed by row and column rather than by arrows, and
     * headings over the columns of several rows. */
    const groupCount = new Set(nodes.filter((n) => links.some((l) => l.from === n || l.to === n)).map((n) => group.get(n))).size;
    const alone = nodes.filter((n) => !links.some((l) => l.from === n || l.to === n)).length;
    const headings = groupCount > 1 && notes.some((a) => notes.some((b) => b.x0 - a.x1 > 60 && Math.abs(a.y0 - b.y0) < 6));
    const byRows = alone > nodes.length / 4 || headings;
    let names = nodes.map(nameOf);
    nodes.forEach((n, i) => { if (names.indexOf(names[i]) !== names.lastIndexOf(names[i])) n.twin = true; });
    names = nodes.map(nameOf);
    if (links.some((l) => names.filter((n) => n === nameOf(l.to)).length > 1)) return fail('two boxes of one name');
    if (byRows) return readRows(nodes, links, notes) || fail('rows with an axis');
    const down = links.filter((l) => Math.abs(l.to.y0 - l.from.y0) > Math.abs(l.to.x0 - l.from.x0)).length > links.length / 2;
    const byPlace = (a, b) => (down ? (Math.abs(a.y0 - b.y0) > 12 ? a.y0 - b.y0 : a.x0 - b.x0) : (Math.abs(a.x0 - b.x0) > 12 ? a.x0 - b.x0 : a.y0 - b.y0));
    const items = [];
    const groups = [...new Set(group.values())].map((g) => nodes.filter((n) => group.get(n) === g)).sort((a, b) => Math.min(...a.map((n) => n.y0)) - Math.min(...b.map((n) => n.y0)) || a[0].x0 - b[0].x0);
    groups.forEach((g) => {
      const left = g.slice().sort(byPlace);
      let last = null;
      while (left.length) {
        const ready = left.filter((n) => !links.some((l) => l.to === n && l.from !== n && left.includes(l.from)));
        const next = ready.find((n) => links.some((l) => l.from === last && l.to === n)) || ready[0] || left[0];
        left.splice(left.indexOf(next), 1);
        items.push(next);
        last = next;
      }
    });
    /* A note goes before the first box that starts below it, or right of it. */
    notes.sort((a, b) => a.y0 - b.y0 || a.x0 - b.x0).forEach((t) => {
      const first = Math.min(...nodes.map((n) => n.y0));
      let i = t.y1 <= first + 4 ? items.findIndex((n) => !n.note) : -1;
      if (i < 0) { let d = Infinity; items.forEach((n, k) => { if (n.note) return; const e = Math.hypot(Math.max(n.x0 - t.x1, 0, t.x0 - n.x1), Math.max(n.y0 - t.y1, 0, t.y0 - n.y1)); if (e < d) { d = e; i = t.y1 <= n.y0 + 4 || t.x1 <= n.x0 ? k : k + 1; } }); }
      items.splice(i, 0, t);
    });
    return { items, links };
  }

  /* ---------- Drawing the folded forms ---------- */
  const make = (tag, cls, text) => {
    const el = document.createElement(tag);
    if (cls) el.className = cls;
    if (text) el.textContent = text;
    return el;
  };

  /* One label as HTML: a link stays a link, a code label stays code. */
  function labelHtml(t, tag, cls) {
    const a = t.el.closest('a') || t.el.querySelector('a');
    const el = make(tag, cls);
    let into = el;
    if (a) { into = make('a'); into.href = a.getAttribute('href') || a.getAttribute('xlink:href'); el.appendChild(into); }
    if (t.el.classList.contains('dg-code')) into = into.appendChild(make('code'));
    into.textContent = words(t.el);
    return el;
  }

  const kindOf = (n) => (/dg-node-(accent|warn|ok)/.exec((n.el && n.el.getAttribute('class')) || '') || [])[1];
  const labelOf = (l) => l.label.texts.map((b) => b.texts.map((t) => words(t.el)).join(' ')).join('; ');

  const noteHtml = (n, el) => { n.texts.forEach((t, i) => { if (i) el.append(' '); el.appendChild(labelHtml(t, 'span')); }); return el; };

  /* One box: its lines, what a leader says about it, and where its arrows go. */
  function boxHtml(n, links, next) {
    const kind = kindOf(n);
    const li = make('li', 'fl-box' + (kind ? ' fl-' + kind : '') + (n.plain ? ' fl-plain' : ''));
    n.texts.slice().sort((a, b) => (Math.abs(a.y0 - b.y0) > 4 ? a.y0 - b.y0 : a.x0 - b.x0))
      .forEach((t, i) => li.appendChild(labelHtml(t, i ? 'span' : 'b')));
    (n.asides || []).forEach((b) => li.appendChild(noteHtml(b, make('span', 'fl-aside'))));
    const out = links.filter((l) => l.from === n || (l.both && l.to === n));
    if (next && out.length === 1 && out[0].to === next && !out[0].both && !out[0].said) {
      const down = make('li', 'fl-down' + (out[0].dim ? ' fl-dim' : ''), labelOf(out[0]));
      down.prepend(make('span', 'sr-only', 'leads to the next box: '));
      return [li, down];
    }
    out.forEach((l) => {
      const to = l.from === n ? l.to : l.from;
      const row = make('span', 'fl-to' + (l.dim ? ' fl-dim' : ''));
      row.appendChild(make('span', 'fl-arrow', l.plain ? '\u2014' : l.both ? '\u2194' : to === n ? '\u21bb' : '\u2192'));
      row.append(' ', to === n ? 'itself' : l.said || nameOf(to));
      const label = labelOf(l);
      if (label) row.append(' ', make('span', 'fl-label', '(' + label + ')'));
      li.appendChild(row);
    });
    return [li];
  }

  function drawList({ items, links, byRows }) {
    const list = make('ol', 'fig-list');
    const stops = items.filter((n) => !n.note);
    items.forEach((n) => {
      if (n.note) list.appendChild(noteHtml(n, make('li', 'fl-note')));
      else if (byRows) {
        const li = make('li', 'fl-row');
        if (n.row.heads.length) { const h = make('p', 'fl-note'); n.row.heads.forEach((t, i) => { if (i) h.append(' '); noteHtml(t, h); }); li.appendChild(h); }
        const cells = make('ol', 'fl-cells');
        n.row.cells.forEach((c) => cells.append(...boxHtml(c, links)));
        li.appendChild(cells);
        n.row.tails.forEach((t) => li.appendChild(noteHtml(t, make('p', 'fl-note'))));
        list.appendChild(li);
      } else list.append(...boxHtml(n, links, stops[stops.indexOf(n) + 1]));
    });
    return list;
  }

  /* The parts of a drawing: a copy per slice, each holding only the shapes that reach
   * into it. The copies' ids get a suffix, so an arrowhead is found in its own copy. */
  let copies = 0;
  function drawParts(svg, shapes, cuts, avail, level) {
    const box = make('div', 'fig-parts');
    const label = svg.getAttribute('aria-label') || (svg.querySelector('title') && words(svg.querySelector('title')));
    const linked = !!svg.querySelector('a');
    if (!linked) box.setAttribute('role', 'img');
    if (label) box.setAttribute(linked ? 'title' : 'aria-label', label);
    const widest = Math.max(...cuts.slice(1).map((x, i) => x - cuts[i]));
    const scale = Math.min(avail / widest, 1.15);
    const marks = new Map();
    shapes.forEach((s) => { if (!marks.has(s.el)) { marks.set(s.el, String(marks.size)); s.el.setAttribute('data-fi', marks.get(s.el)); } });
    /* A line of text under all the parts goes below them. */
    const across = shapes.filter((s) => s.kind === 'text' && cuts.slice(1, -1).some((x) => s.x0 < x - 2 && s.x1 > x + 2));
    /* Where arrows are cut, the parts keep one height so that an arrow comes in where it went out. */
    const top = Math.min(...shapes.map((s) => s.y0)); const foot = Math.max(...shapes.map((s) => s.y1));
    for (let i = 1; i < cuts.length; i++) {
      const [a, b] = [cuts[i - 1], cuts[i]];
      let y0 = Infinity; let y1 = -Infinity;
      const keep = new Set();
      shapes.forEach((s) => {
        if (s.x1 <= a + 0.5 || s.x0 >= b - 0.5 || across.includes(s)) return;
        const ys = s.pts ? s.pts.filter((p) => p[0] >= a - 6 && p[0] <= b + 6).map((p) => p[1]) : [s.y0, s.y1];
        if (!ys.length) return;
        keep.add(marks.get(s.el));
        y0 = Math.min(y0, ...ys); y1 = Math.max(y1, ...ys);
      });
      if (!keep.size) continue;
      const c = svg.cloneNode(true);
      const tail = '-p' + (++copies);
      c.querySelectorAll('[data-fi]').forEach((el) => { if (keep.has(el.getAttribute('data-fi'))) el.removeAttribute('data-fi'); else el.remove(); });
      c.querySelectorAll('title, desc').forEach((el) => el.remove());
      const ids = [...c.querySelectorAll('[id]')].map((el) => el.id);
      c.querySelectorAll('*').forEach((el) => {
        for (const at of [...el.attributes]) {
          if (at.name === 'id') continue;
          const v = at.value.replace(/url\(#([^)]+)\)/g, (m, id) => (ids.includes(id) ? `url(#${id}${tail})` : m));
          if (v !== at.value) el.setAttribute(at.name, v);
        }
        if (el.id) el.id += tail;
      });
      for (const at of ['id', 'role', 'aria-label', 'aria-labelledby', 'width', 'height']) c.removeAttribute(at);
      if (!linked) c.setAttribute('aria-hidden', 'true');
      if (level) { y0 = top; y1 = foot; }
      y0 -= 5; y1 += 5;
      c.setAttribute('viewBox', `${a} ${y0} ${b - a} ${y1 - y0}`);
      c.style.cssText = `width:${((b - a) * scale).toFixed(1)}px`;
      box.appendChild(c);
    }
    shapes.forEach((s) => s.el.removeAttribute('data-fi'));
    if (across.length) box.appendChild(make('p', 'fl-note', across.map((s) => words(s.el)).join(' ')));
    return box;
  }

  function unfold(fig) {
    fig.classList.remove('is-folded', 'show-whole');
    const svg = fig.querySelector(':scope > svg, :scope > .scroll-x > svg');
    if (fig.__viewBox && svg) { svg.setAttribute('viewBox', fig.__viewBox); svg.style.minWidth = ''; fig.__viewBox = null; }
    fig.querySelectorAll(':scope > .fig-fold').forEach((el) => el.remove());
  }

  function fold(fig) {
    unfold(fig);
    const hand = fig.dataset.fold || '';
    const svg = fig.querySelector(':scope > svg, :scope > .scroll-x > svg');
    if (!PHONE.matches || hand === 'none' || !svg || fig.matches('.dg-fit, .dg-has-alt, .stage-strip, .screen-map')) return;
    if (svg.querySelector('[tabindex], [data-i]') || svg.getBoundingClientRect().width === 0) return;
    const vb = svg.viewBox.baseVal;
    const pad = getComputedStyle(fig);
    const avail = fig.clientWidth - parseFloat(pad.paddingLeft) - parseFloat(pad.paddingRight);
    if (!vb || !vb.width || svg.getBoundingClientRect().width <= avail + 1) return;
    const sizes = [...svg.querySelectorAll('text')].map((t) => parseFloat(getComputedStyle(t).fontSize));
    const maxW = avail * Math.min(16, ...sizes) / MIN_LABEL;
    const shapes = shapesOf(svg, maxW);
    if (!shapes.length) return;
    let cuts = null; let graph = null; let level = false;
    if (/\d/.test(hand)) cuts = [Math.min(...shapes.map((s) => s.x0)) - 3, ...hand.split(/[\s,]+/).map(Number), Math.max(...shapes.map((s) => s.x1)) + 3];
    else {
      const plan = hand === 'list' ? null : foldPlan(shapes, maxW);
      if (plan && (plan.cost === 0 || hand === 'parts')) cuts = plan.cuts;
      else {
        graph = readGraph(shapes);
        if (!graph.items) graph = null;
        if (!graph && plan && plan.cost <= 4 * (plan.cuts.length - 2)) { cuts = plan.cuts; level = true; }
      }
    }
    /* Whatever still scrolls loses its empty margins and is no wider than its labels need. */
    const x0 = Math.max(vb.x, Math.min(...shapes.map((s) => s.x0)) - 4); const x1 = Math.min(vb.x + vb.width, Math.max(...shapes.map((s) => s.x1)) + 4);
    fig.__viewBox = svg.getAttribute('viewBox');
    svg.setAttribute('viewBox', `${x0} ${vb.y} ${x1 - x0} ${vb.height}`);
    svg.style.minWidth = Math.ceil(Math.max(avail, Math.min(760, (x1 - x0) * MIN_LABEL / Math.min(16, ...sizes)))) + 'px';
    if (!cuts && !graph) return;
    const box = make('div', 'fig-fold');
    box.appendChild(cuts ? drawParts(svg, shapes, cuts, avail, level) : drawList(graph));
    const button = make('button', 'fig-whole', 'Show the whole drawing');
    button.type = 'button';
    button.addEventListener('click', () => {
      const whole = fig.classList.toggle('show-whole');
      button.textContent = whole ? (cuts ? 'Show it in parts' : 'Show it as a list') : 'Show the whole drawing';
      markScrollers();
    });
    box.appendChild(button);
    fig.insertBefore(box, fig.querySelector(':scope > figcaption'));
    fig.classList.add('is-folded');
  }

  /* ---------- Boxes that scroll ---------- */
  function edges(box) {
    const left = box.scrollLeft > 2;
    const right = box.scrollLeft < box.scrollWidth - box.clientWidth - 2;
    box.classList.toggle('more-left', left);
    box.classList.toggle('more-right', right);
    if (box.__hint) box.__hint.textContent = right ? 'Scroll sideways for the rest \u2192' : '\u2190 Scroll back';
  }
  function markScroller(box, what) {
    const wide = box.clientWidth > 0 && box.scrollWidth > box.clientWidth + 1;
    if (!wide) {
      if (box.__hint) { box.__hint.remove(); box.__hint = null; }
      if (box.classList.contains('scrolls')) { box.classList.remove('scrolls', 'more-left', 'more-right', 'pin-first'); ['tabindex', 'role', 'aria-label'].forEach((a) => box.removeAttribute(a)); }
      return;
    }
    if (!box.__hint) {
      box.classList.add('scrolls');
      box.tabIndex = 0;
      box.setAttribute('role', 'region');
      box.setAttribute('aria-label', `Wide ${what}, scrolls sideways`);
      box.__hint = make('p', 'scroll-hint');
      box.__hint.setAttribute('aria-hidden', 'true');
      box.after(box.__hint);
      if (!box.__edges) { box.__edges = () => edges(box); box.addEventListener('scroll', box.__edges, { passive: true }); }
    }
    if (what === 'table') {
      const first = box.querySelector(':scope > table > tbody > tr > td:first-child:not([colspan])');
      box.classList.toggle('pin-first', !!first && first.offsetWidth < box.clientWidth * 0.42);
    }
    edges(box);
  }
  function markScrollers() {
    document.querySelectorAll('.content :is(figure.diagram, figure.pipeline, figure.overlay-strip):not(.step-figure)').forEach((fig) => {
      let box = fig.querySelector(':scope > .scroll-x');
      if (!box) {
        if (fig.scrollWidth <= fig.clientWidth + 1 || fig.clientWidth === 0) return;
        /* The caption stays out of the scroller. */
        box = make('div', 'scroll-x');
        fig.insertBefore(box, fig.firstChild);
        [...fig.children].forEach((el) => { if (el !== box && !el.matches('figcaption, .fig-fold')) box.appendChild(el); });
      }
      markScroller(box, 'figure');
    });
    document.querySelectorAll('.content .table-wrap').forEach((w) => markScroller(w, 'table'));
  }

  function run() {
    document.querySelectorAll('.content :is(figure.diagram, figure.pipeline, figure.overlay-strip)').forEach((fig) => {
      const w = fig.clientWidth;
      if (!w || fig.__foldedAt === w) return;
      fig.__foldedAt = w;
      fold(fig);
    });
    markScrollers();
  }
  window.docFigures = { shapesOf, foldPlan, readGraph };  /* for the console: why a figure did not fold */
  let queued = 0;
  const later = () => { cancelAnimationFrame(queued); queued = requestAnimationFrame(run); };
  run();
  window.addEventListener('resize', later);
  /* A figure in a closed <details> has no size until it opens. */
  document.addEventListener('toggle', later, true);
  /* The web fonts change label widths, and with them the gaps. */
  if (document.fonts && document.fonts.status !== 'loaded') {
    document.fonts.ready.then(() => {
      document.querySelectorAll('.content figure').forEach((f) => { if (!f.classList.contains('show-whole')) f.__foldedAt = 0; });
      later();
    });
  }
})();
