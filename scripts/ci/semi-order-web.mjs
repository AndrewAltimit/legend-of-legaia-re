#!/usr/bin/env node
// The play page's blend-pass order rules, under node: which semi prims the scene pass orders.
//
//   scripts/ci/semi-order-web.mjs
//
// The window blends every semi prim of a frame far to near as one list
// (engine-render psx_blend::sort_blend_list). The page orders only where the order can
// show (docs/tooling/host-drift/host-pair-findings.md#the-cross-mesh-blend-merge), so its two predicates must
// say "unordered" only for blends that land the same either way round:
//
// - `semiCommute`, over every pair of ABR modes, against the blend equations themselves:
//   two modes commute exactly when compositing F1 then F2 over B equals F2 then F1 at every
//   point of a grid, clamped as the framebuffer clamps;
// - `mixedSemiOrder`, over one-mode and two-mode meshes: a mesh takes the per-frame order
//   exactly when two of its prims do not commute, and an average mesh's order is the
//   window's key, far to near;
// - `semiTrisMeet`, the overlap test on snapped corners: a shared edge or corner is no
//   shared pixel, a folded triangle covers none, and an unsnapped one meets everything;
// - `semiUnordered`, the one exception the merge takes: average prims of two placements
//   of one mesh.
//
// Needs node only (no browser, no disc). Exit 1 with every failure listed.

import fs from 'fs';
import path from 'path';
import vm from 'vm';
import { fileURLToPath } from 'url';

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const failures = [];
const check = (ok, what) => {
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
  if (!ok) failures.push(what);
};

/* The page's top-level blend helpers: webgl-tmd.js up to its class, then the
 * assembled-scene file's helpers ahead of its methods. */
const sandbox = { console };
vm.createContext(sandbox);
const tmd = fs.readFileSync(path.join(REPO, 'site/js/webgl-tmd.js'), 'utf8');
const scene = fs.readFileSync(path.join(REPO, 'site/js/webgl-tmd-assembled-scene.js'), 'utf8');
const cut = (src, marker) => {
  const at = src.indexOf(marker);
  if (at < 0) throw new Error(`marker not found: ${marker}`);
  return src.slice(0, at);
};
vm.runInContext(`${cut(tmd, '\nclass TmdRenderer')}
${cut(scene, '/* A placement\'s screen rectangle in NDC')}
Object.assign(globalThis, { buildSemiTail, orderSemiPrims, mixedSemiOrder, semiCommute, semiModeBit, semiTrisMeet, semiUnordered });`, sandbox);
const { buildSemiTail, orderSemiPrims, mixedSemiOrder, semiCommute, semiModeBit, semiTrisMeet, semiUnordered } = sandbox;

/* The ABR equations off PSX mode, as both hosts' blend states compute them. */
const blend = (mode, b, f) => {
  const r = mode === 0 ? 0.5 * b + 0.5 * f : mode === 1 ? b + f : mode === 2 ? b - f : b + 0.25 * f;
  return Math.min(1, Math.max(0, r));
};
const grid = [0, 0.1, 0.25, 0.4, 0.5, 0.6, 0.75, 0.9, 1];
const commutes = (m1, m2) => {
  for (const b of grid) for (const f1 of grid) for (const f2 of grid) {
    if (Math.abs(blend(m2, blend(m1, b, f1), f2) - blend(m1, blend(m2, b, f2), f1)) > 1e-9) return false;
  }
  return true;
};
for (let m1 = 0; m1 < 4; m1++) for (let m2 = 0; m2 < 4; m2++) {
  const want = commutes(m1, m2);
  check(semiCommute(semiModeBit(m1), semiModeBit(m2)) === want,
    `modes ${m1} and ${m2} ${want ? 'commute' : 'do not commute'}, and semiCommute says so`);
}

/* A mesh of triangles at the given view depths (clip w = z under `MVP`), each in the given
 * ABR mode, in index order. */
const MVP = new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0]);
const mesh = (prims) => {
  const pos = new Float32Array(prims.length * 9);
  const idx = new Uint32Array(prims.length * 3);
  const ct = new Uint16Array(prims.length * 6);
  prims.forEach(([z, mode], k) => {
    pos.set([0, 0, z, 1, 0, z, 0, 1, z], k * 9);
    idx.set([k * 3, k * 3 + 1, k * 3 + 2], k * 3);
    for (let c = 0; c < 3; c++) ct[(k * 3 + c) * 2 + 1] = 0x8000 | (mode << 5);
  });
  return { pos, idx, tail: buildSemiTail(idx, ct) };
};
for (const [what, prims] of [
  ['three average prims', [[10, 0], [30, 0], [20, 0]]],
  ['three additive prims', [[10, 1], [30, 1], [20, 3]]],
  ['three subtractive prims', [[10, 2], [30, 2], [20, 2]]],
  ['an additive and a subtractive prim', [[10, 1], [30, 2]]],
  ['one average prim', [[10, 0]]],
]) {
  const m = mesh(prims);
  const modes = prims.map((p) => p[1]);
  const need = modes.some((a, i) => modes.some((b, j) => i < j && !commutes(a, b)));
  check(!!mixedSemiOrder(m.tail, m.idx, null) === need,
    `${what}: ${need ? 'take' : 'keep their tail without'} the per-frame order`);
}
const avg = mesh([[10, 0], [30, 0], [20, 0]]);
const o = mixedSemiOrder(avg.tail, avg.idx, null);
orderSemiPrims(o, avg.idx, avg.pos, MVP);
check(Array.from(o.order).join() === '1,2,0', `an average mesh draws far to near (got ${Array.from(o.order)})`);

/* A split quad keys on its four corners' mean (psx_blend::SemiPrim::depth_key), with the
 * plan naming the quad: Mystic Shield's fan quad, centre (depth 100) at corners 0 and 2, near
 * rim (40) at 1 and 3, behind a smoke triangle at 65. Its real triangle's centroid is 60. */
{
  const pos = Float32Array.from([0, 0, 100, -1, 0, 40, 0, 0, 100, 1, 0, 40, 0, 1, 65, 1, 1, 65, 0, 2, 65]);
  const idx = Uint32Array.from([0, 1, 2, 1, 3, 2, 4, 5, 6]);
  const ct = new Uint16Array(14);
  for (let v = 0; v < 7; v++) ct[v * 2 + 1] = 0x8000 | ((v < 4 ? 2 : 1) << 5);
  const tail = buildSemiTail(idx, ct);
  const plan = Uint32Array.from([0, 1, 2, 3, 4, 0, 1, 2, 3, 4, 0, 1, 2, 3, 4, 0, 1, 2, 3, 4,
    4, 5, 6, 6, 3, 4, 5, 6, 6, 3, 4, 5, 6, 6, 3]);
  const q = mixedSemiOrder(tail, idx, null);
  orderSemiPrims(q, idx, pos, MVP, plan);
  check(Array.from(q.key).join() === '70,70,65' && Array.from(q.order).join() === '1,0,2',
    `a split quad keys both halves on its corner mean, behind the smoke (got ${Array.from(q.key)} / ${Array.from(q.order)})`);
  orderSemiPrims(q, idx, pos, MVP, null);
  check(q.key[1] === 60, `without a plan each half keys on its own corners (got ${q.key[1]})`);
}

/* The merge's overlap test on snapped corners: a shared edge or corner is no shared pixel. */
const tri = (...c) => Float32Array.from(c);
const quadA = tri(0, 0, 10, 0, 0, 10), quadB = tri(10, 0, 10, 10, 0, 10);
check(!semiTrisMeet(quadA, 0, quadB, 0), 'two triangles that share an edge share no pixel');
check(!semiTrisMeet(quadA, 0, tri(10, 0, 20, 0, 10, 10), 0), 'two triangles that share a corner share no pixel');
check(semiTrisMeet(quadA, 0, tri(5, 1, 15, 1, 5, 11), 0), 'two overlapping triangles meet');
check(!semiTrisMeet(quadA, 0, tri(2, 2, 4, 4, 6, 6), 0), 'a triangle the snap folded flat meets nothing');
check(semiTrisMeet(quadA, 0, tri(NaN, 0, 1, 1, 2, 2), 0), 'a triangle with an unsnapped corner meets everything');
check(semiTrisMeet(quadA, 0, null, 0), 'a placement with no snapped corners meets everything');

/* Which placements' pairs the merge leaves in placement order. */
const meshA = {}, meshB = {};
check(semiUnordered({ m: meshA }, 4, { m: meshA }, 4), "two placements of one mesh leave their average prims unordered");
check(!semiUnordered({ m: meshA }, 4, { m: meshB }, 4), "two meshes' average prims are ordered");
check(!semiUnordered({ m: meshA, forced: true }, 4, { m: meshA }, 4), 'a forced placement is ordered against its mesh');
check(!semiUnordered({ m: meshA }, 1, { m: meshA }, 2), 'an add and a subtraction are ordered, one mesh or two');
/* A scene-sorted screen primitive (an actor's drop shadow, `m: null`) is an average blend
 * of its own: ordered against any mesh's additive rays, as the window's one list orders it. */
check(!semiUnordered({ m: null, overlay: {} }, 4, { m: meshA }, 1), "a drop shadow is ordered against a mesh's additive prims");
check(!semiUnordered({ m: null, overlay: {} }, 4, { m: null, overlay: {} }, 4), 'two scene-sorted screen primitives are ordered');

if (failures.length) {
  console.error(`\n${failures.length} failure(s):\n  ${failures.join('\n  ')}`);
  process.exit(1);
}
