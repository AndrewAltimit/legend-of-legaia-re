/* webgl-tmd-assembled-scene.js - the TmdRenderer assembled-scene path.
 *
 * Part of the TmdRenderer class (webgl-tmd.js): scene meshes kept resident
 * under a caller's meshId, the ground heightfield pass, and renderAssembled,
 * which draws a placement list over both. The single-mesh inspector path
 * (uploadMesh / render) stays in webgl-tmd.js.
 *
 * Classic script. Requires webgl-tmd.js first (the class, buildSemiTail,
 * overworldDecorationCue) and site-util.js (LegaiaUtil.installMethods). */

/* A scene mesh's blend-pass order scratch (semiPrimOrder), or null: only a
 * mesh holding two semi prims that do not commute takes the per-frame order -
 * an add and a subtraction, either and an average, or two averages (mode 0) -
 * since the window's far-to-near list reorders those and the tail's mode
 * buckets do not. Keying every mesh cost a draw per run on every frame
 * (town01 rose from 44 to 550 draws): a mesh of adds alone or subtractions
 * alone keeps its runs, which land as the window's order does, and an
 * average mesh keyed keeps its one run (one mode, one draw). `sorted` holds
 * the tail rewritten in the frame's order. */
function mixedSemiOrder(tail, indices, flatRgba) {
  if (!tail) return null;
  let bits = 0, avgPrims = 0;
  for (const r of tail.ranges) {
    bits |= semiModeBit(r.mode);
    if (r.mode === 0) avgPrims += r.count / 3;
  }
  if (bits === SEMI_ADD || bits === SEMI_SUB || (bits === SEMI_AVG && avgPrims < 2)) return null;
  const o = semiPrimOrder(tail, indices, flatRgba);
  if (o) o.sorted = new Uint32Array(o.seq.length * 3);
  return o;
}

/* Which blends a set of ABR modes holds, as bits: 1 additive (`B + F`,
 * `B + F/4`), 2 subtractive (`B - F`), 4 average. Two saturating adds land
 * the same either way round, and so do two saturating subtractions; an add
 * against a subtraction does not, and nothing commutes with an average, not
 * even another average. */
const SEMI_ADD = 1, SEMI_SUB = 2, SEMI_AVG = 4;
/* How far past a side of the clip volume, in w, a PSX-mode box must lie to
 * be passed over (boxOffScreenGte): the snap moves a corner by under a
 * pixel and the native centre by half of one, 2 / 320 of w at most. */
const PSX_CULL_MARGIN = 1 / 32;
/* The model of a mesh whose corners stand in raw (Y-down) world space: the
 * frame flip, `diag(1, -1, 1)`. */
const PSX_PLACED_MODEL = new Float32Array([1, 0, 0, 0, 0, -1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
/* The cue `renderAssembled`'s opaque pass records as staged after an
 * instanced run: no placement's, so the next single draw stages its own. */
const INSTANCED_CUE = Object.freeze({ instanced: true });
/* The most instances one run carries under the GTE draw camera: the rows of
 * its `u_gte_inst` texture, well under any texture height. */
const GTE_INST_MAX = 1024;
/* The depth cue of a draw whose weight is the dispatcher's raised bit alone:
 * IR0 = 1 toward 0x808080, with no ramp (engine-render's RAISED_CUE). The
 * vertex stage reads `noRamp` (v_cue.w 2) for the lit-row skip. */
const RAISED_CUE = Object.freeze({
  far: Object.freeze([128 / 255, 128 / 255, 128 / 255]), nearZ: -1, farZ: 0, maxIr0: 1 / 4096, noRamp: true,
});
/* Whether a column-major model's last row is (0, 0, 0, 1), the shape an
 * instanced run's words carry (`_instanceRun`). */
function affineModel(m) {
  return m[3] === 0 && m[7] === 0 && m[11] === 0 && m[15] === 1;
}
function semiModeBit(mode) {
  return mode === 0 ? SEMI_AVG : mode === 2 ? SEMI_SUB : SEMI_ADD;
}
/* Whether two blend sets may draw in either order: both adds alone, or both
 * subtractions alone. Two averages that overlap are ordered as the window's
 * one list orders them (psx_blend::sort_blend_list): inside one mesh
 * (mixedSemiOrder) and across two meshes' placements (_semiGroups). */
function semiCommute(a, b) {
  const both = a | b;
  return both === SEMI_ADD || both === SEMI_SUB;
}
/* Whether the merge leaves two placements' blends in placement order: they
 * commute, or they are average prims of two placements of one mesh. The
 * window orders those too, but town01's one mesh of 182 average prims,
 * placed three times over one another, cost 44 draws a frame ordered (44 to
 * 88 under PSX rasterisation), and the host pair drew the same pixels either
 * way. Two meshes' average prims are ordered (two bodies under an average
 * whole-mesh blend), and so are two scene-sorted screen primitives, which
 * have no mesh: an additive fog sheet over an actor's average drop shadow. */
function semiUnordered(itA, a, itB, b) {
  return semiCommute(a, b)
    || ((a | b) === SEMI_AVG && !!itA.m && itA.m === itB.m && !itA.forced && !itB.forced);
}

/* Each semi prim's screen rectangle under `mvp` (x0, y0, x1, y1 in NDC, a
 * little grown; the whole screen for a prim with a corner behind the eye)
 * and its blend bit, for `semiPrimsMeet`. With `snap` (the PSX vertex snap's
 * `[w, h]` grid, on a frame with no overworld bend) also each prim's corners
 * as the snap places them (`tris`, stage pixels; NaN where a corner leaves
 * the GTE's range or the eye's side, which meets everything), so two prims
 * that only share an edge, which no pixel lies inside both of, are told
 * apart from two that overlap. A prim `off` marks (semiPrimsOff) is on no
 * pixel and takes the empty rectangle. */
function semiPrimRects(prims, indices, positions, mvp, snap, off) {
  const n = prims.length / 3;
  const rects = new Float32Array(n * 4);
  const bits = new Uint8Array(n);
  const tris = snap ? new Float32Array(n * 6) : null;
  for (let k = 0; k < n; k++) {
    bits[k] = semiModeBit(prims[k * 3]);
    if (off && off[k]) { semiNoRect(rects, k * 4); continue; }
    const i = prims[k * 3 + 2];
    let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
    let behind = 0;
    for (let c = 0; c < 3; c++) {
      const v = indices[i + c] * 3;
      const x = positions[v], y = positions[v + 1], z = positions[v + 2];
      const w = mvp[3] * x + mvp[7] * y + mvp[11] * z + mvp[15];
      if (!(w > 1e-3)) { behind++; continue; }
      const nx = (mvp[0] * x + mvp[4] * y + mvp[8] * z + mvp[12]) / w;
      const ny = (mvp[1] * x + mvp[5] * y + mvp[9] * z + mvp[13]) / w;
      if (nx < x0) x0 = nx;
      if (nx > x1) x1 = nx;
      if (ny < y0) y0 = ny;
      if (ny > y1) y1 = ny;
      if (tris) {
        /* psxSnapClip: stage pixels, rows top-down, floored past the tie bias. */
        const sx = Math.floor((nx * 0.5 + 0.5) * snap[0] + PSX_SNAP_TIE_BIAS);
        const sy = Math.floor((0.5 - ny * 0.5) * snap[1] + PSX_SNAP_TIE_BIAS);
        const far = Math.abs(sx) > 1024 || Math.abs(sy) > 1024;
        tris[k * 6 + c * 2] = far ? NaN : sx;
        tris[k * 6 + c * 2 + 1] = far ? NaN : sy;
      }
    }
    if (tris && behind) tris[k * 6] = NaN;
    /* Wholly behind the eye: on no pixel. Straddling it: anywhere. */
    if (behind === 3) { semiNoRect(rects, k * 4); continue; }
    if (behind) {
      rects[k * 4] = -1e9; rects[k * 4 + 1] = -1e9; rects[k * 4 + 2] = 1e9; rects[k * 4 + 3] = 1e9;
      continue;
    }
    rects[k * 4] = x0 - 0.01; rects[k * 4 + 1] = y0 - 0.0125;
    rects[k * 4 + 2] = x1 + 0.01; rects[k * 4 + 3] = y1 + 0.0125;
    semiOnScreen(rects, k * 4);
  }
  return { rects, bits, tris, off };
}

/* Whether snapped triangle `i` of `ta` and `j` of `tb` have a point inside
 * both (separating axes over their six edges): two that only touch along an
 * edge or at a corner share no pixel under the fill rule, and a triangle the
 * snap folded flat covers none. True where either has no snapped corners. */
function semiTrisMeet(ta, i, tb, j) {
  if (!ta || !tb) return true;
  const a = i * 6, b = j * 6;
  if (Number.isNaN(ta[a]) || Number.isNaN(ta[a + 1]) || Number.isNaN(ta[a + 2]) || Number.isNaN(ta[a + 3])
    || Number.isNaN(ta[a + 4]) || Number.isNaN(ta[a + 5])) return true;
  if (Number.isNaN(tb[b]) || Number.isNaN(tb[b + 1]) || Number.isNaN(tb[b + 2]) || Number.isNaN(tb[b + 3])
    || Number.isNaN(tb[b + 4]) || Number.isNaN(tb[b + 5])) return true;
  const area = (t, o) => (t[o + 2] - t[o]) * (t[o + 5] - t[o + 1]) - (t[o + 4] - t[o]) * (t[o + 3] - t[o + 1]);
  if (area(ta, a) === 0 || area(tb, b) === 0) return false;
  for (const [t, o] of [[ta, a], [tb, b]]) {
    for (let e = 0; e < 3; e++) {
      const p = o + e * 2, q = o + ((e + 1) % 3) * 2;
      const nx = t[q + 1] - t[p + 1], ny = t[p] - t[q];
      let amin = Infinity, amax = -Infinity, bmin = Infinity, bmax = -Infinity;
      for (let c = 0; c < 3; c++) {
        const da = nx * ta[a + c * 2] + ny * ta[a + c * 2 + 1];
        const db = nx * tb[b + c * 2] + ny * tb[b + c * 2 + 1];
        if (da < amin) amin = da;
        if (da > amax) amax = da;
        if (db < bmin) bmin = db;
        if (db > bmax) bmax = db;
      }
      /* The corners are whole pixels, so the projections are exact. */
      if (amax <= bmin || bmax <= amin) return false;
    }
  }
  return true;
}

/* Whether some prim of `a` and some prim of `b` whose blends do not commute
 * share a pixel's neighbourhood; with `sameMesh` (two placements of one
 * mesh) two average prims are no pair (semiUnordered). Past
 * SEMI_MEET_BUDGET pair tests the two are taken to meet. */
const SEMI_MEET_BUDGET = 40000;
/* The prim tests one merge entry may spend on the batches drawn after its
 * own placement's last one before it is taken to meet them. */
const SEMI_BATCH_BUDGET = 4096;
function semiPrimsMeet(a, b, sameMesh) {
  const na = a.bits.length, nb = b.bits.length;
  if (na * nb > SEMI_MEET_BUDGET) return true;
  const ra = a.rects, rb = b.rects;
  for (let i = 0; i < na; i++) {
    const ax0 = ra[i * 4], ay0 = ra[i * 4 + 1], ax1 = ra[i * 4 + 2], ay1 = ra[i * 4 + 3];
    const ab = a.bits[i];
    for (let j = 0; j < nb; j++) {
      if (semiCommute(ab, b.bits[j]) || (sameMesh && (ab | b.bits[j]) === SEMI_AVG)) continue;
      if (ax0 > rb[j * 4 + 2] || rb[j * 4] > ax1 || ay0 > rb[j * 4 + 3] || rb[j * 4 + 1] > ay1) continue;
      if (!semiTrisMeet(a.tris, i, b.tris, j)) continue;
      return true;
    }
  }
  return false;
}

/* A placement's screen rectangle in NDC, into `out` (x0, y0, x1, y1): the
 * mesh's box under `mvp`, a little grown. The whole screen when the box
 * straddles the eye plane or the mesh has no box; empty (`x0 > x1`, which
 * meets nothing) when the box is wholly behind the eye or off the screen. */
function semiScreenRect(out, mvp, b) {
  out[0] = -1e9; out[1] = -1e9; out[2] = 1e9; out[3] = 1e9;
  if (!b) return out;
  let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  let behind = 0;
  for (let c = 0; c < 8; c++) {
    const x = b.cx + (c & 1 ? 0.5 : -0.5) * b.sx;
    const y = b.cy + (c & 2 ? 0.5 : -0.5) * b.sy;
    const z = b.cz + (c & 4 ? 0.5 : -0.5) * b.sz;
    const w = mvp[3] * x + mvp[7] * y + mvp[11] * z + mvp[15];
    if (!(w > 1e-3)) { behind++; continue; }
    const nx = (mvp[0] * x + mvp[4] * y + mvp[8] * z + mvp[12]) / w;
    const ny = (mvp[1] * x + mvp[5] * y + mvp[9] * z + mvp[13]) / w;
    if (nx < x0) x0 = nx;
    if (nx > x1) x1 = nx;
    if (ny < y0) y0 = ny;
    if (ny > y1) y1 = ny;
  }
  if (behind === 8) return semiNoRect(out, 0);
  if (behind) return out;
  /* A pixel and a half at the native target, for the vertex snap. */
  out[0] = x0 - 0.01; out[1] = y0 - 0.0125; out[2] = x1 + 0.01; out[3] = y1 + 0.0125;
  return semiOnScreen(out, 0);
}

/* The empty rectangle at `at`: it meets no other. */
function semiNoRect(out, at) {
  out[at] = 2; out[at + 1] = 2; out[at + 2] = -2; out[at + 3] = -2;
  return out;
}
/* The rectangle at `at`, emptied when no part of it is on the screen. */
function semiOnScreen(out, at) {
  if (out[at] > 1 || out[at + 2] < -1 || out[at + 1] > 1 || out[at + 3] < -1) semiNoRect(out, at);
  return out;
}

window.LegaiaUtil.installMethods(TmdRenderer, class {
  /* ---------- Assembled / scene-mesh path ----------------------------- */

  /* Upload one TMD's geometry under a caller-supplied meshId and keep it
   * resident on the GPU. The world-overview page uses the kingdom pack slot
   * as the meshId, so repeated placements that share a slot share GPU buffers.
   *
   * `flatRgba` (optional): Uint8Array, 4 bytes per vertex [r, g, b, flag]
   * (flag 255 = textured / sample VRAM and modulate by the RGB, 0 = untextured
   * / fill with the RGB) - the prim's packet colour. Pass it for every mesh
   * built off a TMD; omit / pass null only for geometry with no packet colour
   * (a generated heightfield), which then reads the neutral 0x80 constant and
   * draws at the raw texel.
   *
   * `linkPlaces` (optional): each primitive's place in a link walk the mesh
   * is one part of (the battle backdrop's), in place of its own order. Its
   * placements then carry `linkOffset` and `linkSpan` (`_linkFrame`).
   *
   * Idempotent: re-upload under the same meshId overwrites. */
  uploadSceneMesh(meshId, positions, uvs, cbaTsb, indices, flatRgba, normals, key, linkPlaces) {
    const gl = this.gl;
    let m = this.sceneMeshes.get(meshId);
    if (!m) {
      m = {
        vao: this._sceneVao(),
        posBuf: gl.createBuffer(),
        ctBuf:  gl.createBuffer(),
        flatBuf: null,
        idxBuf: gl.createBuffer(),
        indexCount: 0,
        hasFlat: false,
        semiRanges: null,
        aabb: null,
      };
      this.sceneMeshes.set(meshId, m);
    }
    m.aabb = computeAabb(positions);
    this._markStreams(m);
    m.morphReach = 0;
    m.vertexCount = positions.length / 3;
    gl.bindVertexArray(m.vao);

    gl.bindBuffer(gl.ARRAY_BUFFER, m.posBuf);
    gl.bufferData(gl.ARRAY_BUFFER, positions, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(this.locPos);
    gl.vertexAttribPointer(this.locPos, 3, gl.FLOAT, false, 0, 0);

    /* The packed stream is kept so updateSceneMeshCbaTsb can rewrite its
     * CBA / TSB lanes beside the UV bytes. */
    m.uvCt = packUvCbaTsb(uvs, cbaTsb);
    gl.bindBuffer(gl.ARRAY_BUFFER, m.ctBuf);
    gl.bufferData(gl.ARRAY_BUFFER, m.uvCt, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(this.locUvCbaTsb);
    gl.vertexAttribIPointer(this.locUvCbaTsb, 4, gl.UNSIGNED_SHORT, 0, 0);

    m.hasFlat = !!(flatRgba && flatRgba.length && this.locFlatRgba >= 0);
    if (m.hasFlat) {
      if (!m.flatBuf) m.flatBuf = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, m.flatBuf);
      gl.bufferData(gl.ARRAY_BUFFER, flatRgba, gl.STATIC_DRAW);
      this._streamAttrib(this.locFlatRgba, 4, gl.UNSIGNED_BYTE, true, 0, 0);
    } else {
      this._defaultAttrib(this.locFlatRgba);
    }

    /* Semi-transparent (ABE) prims: append the per-ABR-mode blend tail. The
     * opaque pass keeps drawing 0..indices.length; the tail ranges are only
     * touched by renderAssembled's blend pass. */
    const tail = buildSemiTail(indices, cbaTsb);
    m.semiRanges = tail ? tail.ranges : null;
    /* The blend pass's per-prim order scratch (semiPrimOrder), keyed per
     * placement each frame. */
    m.semiOrder = mixedSemiOrder(tail, indices, m.hasFlat ? flatRgba : null);
    this._keepSemiTail(m, tail, m.hasFlat ? flatRgba : null);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, m.idxBuf);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, tail ? tail.indices : indices, gl.STATIC_DRAW);

    m.indexCount = indices.length;
    /* Kept so a CBA/TSB re-upload can rebuild the semi tail. */
    m.baseIndices = indices;
    if (linkPlaces || m.linkPlaces) m.primPlanFor = null;
    m.linkPlaces = (linkPlaces && linkPlaces.length) ? linkPlaces : null;
    this._bindPrimRefs(m, positions, indices);
    gl.bindVertexArray(null);
    /* The dynamic light's normal source (computed lazily, see
     * _ensureNormals); the semi tail repeats triangles, so the base list. */
    m.cpuPositions = positions;
    m.cpuIndices = indices;
    m.cpuFlat = m.hasFlat ? flatRgba : null;
    m.flatLive = false;
    /* A stream that carries the native pass's own normals (the baked FX
     * parts, `play_battle_fx_normals`) binds those instead of smoothing. */
    m.cpuNormals = (normals && normals.length === positions.length) ? normals : null;
    m.normalsDirty = true;
    /* What the whole upload was built from (`sceneMeshKey`); any later
     * change to one of its streams clears it. */
    m.meshKey = key || null;
    m.positionsKey = null;
    /* updateSceneMeshPositions's last upload: none since this one. */
    m.lastPositions = null;
  }

  /* What the cross-mesh blend merge needs of a mesh's semi tail: the tail's
   * prim records, the blends it holds (`semiModeBit`) and the flat stream
   * that splits its textured prims from its untextured ones. The order
   * scratch itself is built the first frame the mesh is merged
   * (`_mergeOrder`): most meshes never are. */
  _keepSemiTail(m, tail, flatRgba) {
    m.semiTail = tail ? { prims: tail.prims, flat: flatRgba, indices: tail.indices } : null;
    m.semiBits = 0;
    if (tail) for (const r of tail.ranges) m.semiBits |= semiModeBit(r.mode);
    m.mergeOrder = null;
    /* Where a merged run's indices go in the element buffer: past the
     * tail, in room made the first time the mesh is merged, so the tail
     * keeps the runs a frame without a merge draws from. */
    m.mergeAt = 0;
  }

  /* Room for a merged run after `m`'s semi tail (its VAO bound): the
   * element buffer again, the tail's length longer (`need` indices at least). */
  _mergeRoom(m, need) {
    if (m.mergeAt && need <= m.mergeCap) return m.mergeAt;
    const gl = this.gl;
    const full = m.semiTail.indices;
    /* A frame's runs go up in one write, so several placements of one mesh
     * need room for each of them at once. */
    m.mergeCap = Math.max(need, m.mergeAt ? m.mergeCap * 2 : full.length - m.indexCount);
    const grown = new Uint32Array(full.length + m.mergeCap);
    grown.set(full, 0);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, m.idxBuf);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, grown, gl.DYNAMIC_DRAW);
    /* A mixed mesh's own pass rewrites the tail in the frame's order; the
     * fresh copy is in mode order again, as its first frame found it. */
    m.mergeAt = full.length;
    return m.mergeAt;
  }

  /* A merged mesh's per-prim order scratch, with the count of its textured
   * prims (the window submits those ahead of every untextured one). */
  _mergeOrder(m) {
    if (m.mergeOrder) return m.mergeOrder;
    const t = m.semiTail;
    const o = semiPrimOrder({ prims: t.prims }, m.cpuIndices, t.flat);
    if (!o) return null;
    let untex = 0;
    if (t.flat && t.flat.length) {
      for (let k = 0; k < o.seq.length; k++) {
        if (t.flat[m.cpuIndices[t.prims[k * 3 + 2]] * 4 + 3] < 128) untex++;
      }
    }
    o.texCount = o.seq.length - untex;
    m.mergeOrder = o;
    return o;
  }

  /* The placements of this frame whose blends must share one order: groups
   * of two or more with a pair of prims that overlap on screen and whose
   * blends do not commute (`semiCommute`, `semiPrimsMeet`). Null when there is none, which is most frames:
   * a town's window glows and its actors' shadows sit apart on screen, and
   * a mesh alone keeps the one draw per mode it had. `seen` receives every
   * grouped placement. `overlayMeet(a, b)` (optional) is whether two
   * scene-sorted screen primitives share a pixel. */
  _semiGroups(byMesh, vp, seen, overlays, overlayMeet) {
    let all = 0;
    let count = 0;
    /* A scene-sorted screen primitive (an actor's drop shadow) is an
     * average blend of its own: it orders against every blend it meets. */
    if (overlays) for (const o of overlays) { all |= SEMI_AVG; count++; }
    for (const [meshId, list] of byMesh) {
      const m = this.sceneMeshes.get(meshId);
      if (!m || m.indexCount === 0) continue;
      for (const p of list) {
        const bits = p.forceSemi !== undefined ? semiModeBit(p.forceSemi & 3) : (m.semiRanges ? m.semiBits : 0);
        if (bits) { all |= bits; count++; }
      }
    }
    if (count < 2 || semiCommute(all, all)) return null;
    const items = this._semiItems || (this._semiItems = []);
    items.length = 0;
    const mvp = this._semiMvp || (this._semiMvp = new Float32Array(16));
    for (const [meshId, list] of byMesh) {
      const m = this.sceneMeshes.get(meshId);
      if (!m || m.indexCount === 0) continue;
      for (const p of list) {
        const forced = p.forceSemi !== undefined;
        const bits = forced ? semiModeBit(p.forceSemi & 3) : (m.semiRanges ? m.semiBits : 0);
        if (!bits) continue;
        /* A mesh with no CPU copy cannot be keyed; it keeps its own draw. */
        if (!forced && !(m.cpuPositions && m.cpuIndices && m.semiTail)) continue;
        const rect = semiScreenRect(new Float64Array(4), this._clipInto(mvp, vp, p, this._placementModel(p, m)), m.aabb);
        items.push({ p, m, bits, rect, forced, group: items.length, prims: null });
      }
    }
    if (overlays) {
      for (const o of overlays) {
        const rect = Float64Array.from(o.rect);
        items.push({
          p: null, m: null, overlay: o, bits: SEMI_AVG, rect, forced: false, group: items.length,
          prims: { rects: Float32Array.from(o.rect), bits: Uint8Array.of(SEMI_AVG) },
        });
      }
    }
    const root = (i) => { while (items[i].group !== i) i = items[i].group; return i; };
    /* The pooled placements share one order whether they meet or not: they
     * draw as one, and prims that share no pixel land the same in any. */
    this._semiVp = vp;
    if (this._poolOn()) {
      this._poolItems(items);
      let first = -1;
      for (let i = 0; i < items.length; i++) {
        if (!items[i].slot) continue;
        if (first < 0) first = i; else items[i].group = first;
      }
    }
    /* Snapped corners for the overlap test where the snap is the only rule
     * that moves a corner on the screen: the overworld's bend moves rows the
     * CPU projection does not see. */
    const snap = this.psxSnapGrid && !(this.overworldCurve > 0) && !this.overworldCurveBias
      ? this.psxSnapGrid : null;
    /* A placement's prims on screen, worked out for the first pair that
     * needs them: a forced placement is one prim, its whole box. */
    const rows = !(this.overworldCurve > 0) && !this.overworldCurveBias;
    const primsOf = (it) => {
      if (it.prims) return it.prims;
      if (it.forced) {
        it.prims = { rects: Float32Array.from(it.rect), bits: Uint8Array.of(it.bits) };
      } else {
        const mvp = this._clipInto(this._semiPrimMvp || (this._semiPrimMvp = new Float32Array(16)), vp, it.p,
          this._placementModel(it.p, it.m));
        const { prims } = it.m.semiTail;
        const off = this.psxMode ? null : semiPrimsOff(new Uint8Array(prims.length / 3), prims,
          it.m.cpuIndices, it.m.cpuPositions, mvp, rows);
        it.prims = semiPrimRects(prims, it.m.cpuIndices, it.m.cpuPositions, mvp, snap, off);
      }
      return it.prims;
    };
    const primCount = (it) => (it.forced || it.overlay ? 1 : it.m.semiTail.prims.length / 3);
    let joined = items.some((it, i) => it.group !== i);
    for (let i = 0; i < items.length; i++) {
      const a = items[i];
      for (let j = i + 1; j < items.length; j++) {
        const b = items[j];
        if (a.slot && b.slot) continue;
        if (semiUnordered(a, a.bits, b, b.bits)) continue;
        if (a.rect[0] > b.rect[2] || b.rect[0] > a.rect[2] || a.rect[1] > b.rect[3] || b.rect[1] > a.rect[3]) continue;
        const ra = root(i), rb = root(j);
        if (ra === rb) continue;
        /* The boxes meet; the prims decide. A town's ground mesh spans the
         * screen, and its window glows meet an actor's shadow nowhere. */
        if (a.overlay && b.overlay) {
          /* The cells of one shadow share edges and no pixel: their own
           * corners decide, not their grown boxes. */
          if (overlayMeet && !overlayMeet(a.overlay, b.overlay)) continue;
        } else if (primCount(a) * primCount(b) <= SEMI_MEET_BUDGET && !semiPrimsMeet(primsOf(a), primsOf(b), a.m === b.m && !!a.m && !a.forced && !b.forced)) continue;
        if (ra !== rb) { items[rb].group = ra; joined = true; }
      }
    }
    if (!joined) return null;
    const groups = new Map();
    for (let i = 0; i < items.length; i++) {
      const r = root(i);
      let g = groups.get(r);
      if (!g) { g = []; groups.set(r, g); }
      g.push(items[i]);
    }
    const out = [];
    for (const g of groups.values()) {
      if (g.length < 2) continue;
      for (const it of g) {
        if (it.overlay) it.overlay.grouped = true;
        else seen.add(it.p);
        /* Every member's prim rectangles: the draw batches read them. A
         * pooled member's are worked out when a batch first asks. */
        if (!it.slot) primsOf(it);
      }
      out.push(g);
    }
    return out.length ? out : null;
  }

  /* Whether merge entry `k` of group member `it` (its rectangle `x0..y1`)
   * shares a pixel with some prim of batch `c` of another placement. */
  _semiBatchMeets(it, k, x0, y0, x1, y1, c) {
    if (c.overlays) {
      return c.overlays.some(({ rect: r }) => !(x0 > r[2] || r[0] > x1 || y0 > r[3] || r[1] > y1));
    }
    if (c.spans) return this._poolBatchMeets(c, x0, y0, x1, y1);
    /* No snapped corners for a pooled prim: a clean frame has none. */
    const ta = it.prims && it.prims.tris;
    const cp = c.it.prims;
    for (const j of c.prims) {
      const r = cp.rects, o = j * 4;
      if (x0 > r[o + 2] || r[o] > x1 || y0 > r[o + 3] || r[o + 1] > y1) continue;
      if (semiTrisMeet(ta, k, cp.tris, j)) return true;
    }
    return false;
  }

  /* A view-depth key as an entry coordinate, in a frame drawn by entry
   * (`render.rs` `keyed`, ahead of its floor). */
  _entryOf(w) {
    return f32(f32(w * f32(this.primNear[1])) / (4 << (this.primNear[2] | 0)));
  }

  /* Key the frame's scene-sorted screen primitives as the window does, and
   * put the list in the order it draws them: far to near, a tie latest
   * first (`overlay_staging`). In a frame drawn by entry the key is the
   * entry; on a field frame the fraction of the entry coordinate is the
   * primitive's place among the frame's links, and one at the far edge is
   * the entry's last link, as every one is elsewhere. */
  _keyOverlays(overlays) {
    overlays.forEach((o, i) => { o.key0 = snapDepthKey(o.key); o.at = i; });
    overlays.sort((a, b) => (b.key0 - a.key0) || (b.at - a.at));
    const linked = this._linkTotal > 0;
    const top = linked ? this._linkTotal + overlays.length : 2 ** 50;
    overlays.forEach((o, i) => {
      o.sortKey = linked ? Math.floor(this._entryOf(o.key0)) : o.key0;
      o.sortSeq = top - 1 - i;
      if (!linked || !this.overlayEntryPlaces || !Number.isFinite(o.key)) return;
      const e = this._entryOf(o.key);
      const place = e - Math.floor(e);
      o.sortKey = Math.floor(e);
      if (!(place > 1 - 1 / 1024)) o.sortSeq = Math.floor(f32(place * this._linkTotal));
    });
    overlays.sort((a, b) => (b.sortKey - a.sortKey) || (b.sortSeq - a.sortSeq));
  }

  /* Scratch for a merged group of `n` entries. */
  _mergeRoomFor(n) {
    if (this._mergeKey && this._mergeKey.length >= n) return;
    const cap = Math.max(256, n * 2);
    this._mergeKey = new Float64Array(cap);
    this._mergeSeq = new Float64Array(cap);
    this._mergeItem = new Int32Array(cap);
    this._mergePrim = new Int32Array(cap);
    this._mergeOrderIdx = new Uint32Array(cap);
    this._mergePacked = new Float64Array(cap);
  }

  /* One group's blend entries for this frame, far to near: every semi prim
   * of every member keyed as the window keys it (`psx_blend::push_draw_prims`
   * / `push_forced_draw`: the clip w of the prim's centroid, or of a forced
   * mesh's box centre, snapped to a whole SZ), and sorted as
   * `sort_blend_list` sorts: a larger key first, and on a tie the entry
   * submitted later first. The window submits every textured draw's prims
   * and then every untextured draw's, each in draw order; a page mesh holds
   * both halves, so an entry's submission rank is (untextured, placement,
   * the prim's own rank). Returns the entry count; entry `e` of the order is
   * member `this._mergeItem[e]`, prim `this._mergePrim[e]` (-1: the forced
   * mesh's whole range). */
  _orderSemiGroup(group, vp) {
    const key = this._mergeKey, seq = this._mergeSeq, item = this._mergeItem, prim = this._mergePrim;
    const mvp = this._semiMvp;
    /* Past any mesh's prim count, so a placement's prims rank together. */
    const SPAN = 1 << 22;
    let at = 0;
    for (let gi = 0; gi < group.length; gi++) {
      const it = group[gi];
      if (it.overlay) {
        /* Its link's key (`_keyOverlays`); off a field frame the window
         * submits it after every scene draw, so it draws first among equal
         * keys. */
        key[at] = it.overlay.sortKey;
        seq[at] = it.overlay.sortSeq;
        item[at] = gi;
        prim[at] = -2;
        at++;
        continue;
      }
      this._clipInto(mvp, vp, it.p, this._placementModel(it.p, it.m));
      const rank = (it.p._semiRank || 0) * SPAN;
      if (it.forced) {
        const b = it.m.aabb;
        const mx = f32(mvp[3]), my = f32(mvp[7]), mz = f32(mvp[11]), mw = f32(mvp[15]);
        const w = b ? f32(f32(f32(f32(mx * f32(b.cx)) + f32(my * f32(b.cy))) + f32(mz * f32(b.cz))) + mw) : mw;
        const linked = this._linkTotal > 0;
        key[at] = linked ? Math.floor(this._entryOf(snapDepthKey(w))) : snapDepthKey(w);
        seq[at] = linked ? (it.p._linkBase || 0) : rank;
        item[at] = gi;
        prim[at] = -1;
        at++;
        continue;
      }
      const o = this._mergeOrder(it.m);
      if (!o) continue;
      const link = this._linkDraw(it.p, it.m);
      orderSemiPrims(o, it.m.cpuIndices, it.m.cpuPositions, mvp, it.m.primPlan, link, it.prims && it.prims.off, true);
      if (link) {
        for (const k of o.order) {
          key[at] = o.key[k];
          seq[at] = link.base + o.rank[k];
          item[at] = gi;
          prim[at] = k;
          at++;
        }
        continue;
      }
      /* The untextured half ranks after every placement's textured half. */
      const UNTEX = 2 ** 48;
      for (const k of o.order) {
        key[at] = o.key[k];
        seq[at] = (o.seq[k] >= o.texCount ? UNTEX : 0) + rank + o.seq[k];
        item[at] = gi;
        prim[at] = k;
        at++;
      }
    }
    const order = this._mergeOrderIdx.subarray(0, at);
    for (let e = 0; e < at; e++) order[e] = e;
    /* A quad's two triangles share one link, and run in mesh order. */
    const later = (p, q) => (key[q] - key[p]) || (seq[q] - seq[p]) || (p - q);
    /* The keys are whole numbers, so key and entry pack into one double and
     * sort without a comparator; only a run of one key is compared. */
    const packed = this._mergePacked.subarray(0, at);
    let whole = true;
    for (let e = 0; e < at && whole; e++) {
      packed[e] = key[e] * at + e;
      whole = Number.isInteger(key[e]) && key[e] >= 0 && packed[e] <= Number.MAX_SAFE_INTEGER;
    }
    if (!whole) { order.sort(later); return at; }
    packed.sort();
    for (let e = 0; e < at; e++) order[e] = packed[at - 1 - e] % at;
    for (let e = 0; e < at;) {
      let end = e + 1;
      while (end < at && key[order[end]] === key[order[e]]) end++;
      if (end - e > 1) order.subarray(e, end).sort(later);
      e = end;
    }
    return at;
  }

  /* Number the frame's placements in link order, when it draws by entry
   * (setLinkEntries, PSX mode, an entry scale staged in u_prim_near.yz -
   * the near reject's, or the overworld's with the reject off): each
   * takes `_linkBase`, the primitives linked ahead of it, by its `linkClass`
   * and then its place in the list. `Renderer::link_bases`. A placement of
   * one part of a longer walk (`uploadSceneMesh`'s `linkPlaces`) starts
   * `linkOffset` on and adds `linkSpan` to the count: 0 on every part but the
   * last, which adds the walk's total (the native `LinkWalk`). Returns the
   * frame's primitive count, 0 when it keeps the exact means. */
  _linkFrame(placements) {
    this._linkTotal = 0;
    if (!this.linkEntries || !this.psxMode || !(this.primNear[1] > 0)) return 0;
    const list = placements.map((p, i) => [Number(p.linkClass) || 0, i, p]);
    list.sort((a, b) => (a[0] - b[0]) || (a[1] - b[1]));
    let total = 0;
    let lead = 0;
    const npcEnds = new Map();
    for (const [cls, , p] of list) {
      const m = this.sceneMeshes.get(p.meshId);
      p._linkBase = total + (p.linkOffset || 0);
      if (p.linkSpan !== undefined) total += p.linkSpan;
      else if (m && m.primLinks) total += m.primLinks.count;
      if (cls === 0) lead = total;
      if (p.npcSlot !== undefined) npcEnds.set(p.npcSlot, total);
    }
    this._linkTotal = Math.max(total, 1);
    /* Where the first-ranked draws (a field's lead) end inside an entry:
     * the place its drop-shadow cells link at (play_set_link_lead_place), a
     * quarter of a link short of the count, as the native renderer's
     * link_first_rank_place. */
    this.linkLeadPlace = Math.max(lead - 0.25, 0) / this._linkTotal;
    /* Where each placement's draws end, for its own cells
     * (play_set_link_npc_places). */
    this.linkNpcSlots = Uint32Array.from(npcEnds.keys());
    this.linkNpcPlaces = Float32Array.from(npcEnds.values(),
      (end) => Math.max(end - 0.25, 0) / this._linkTotal);
    return this._linkTotal;
  }

  /* A placement's order word for `u_prim_mean_depth`: its `meanDepth`, and in
   * a frame drawn by entry its link base above it (LINK_WORD_STRIDE). */
  _meanWord(p) {
    const word = Number(p.meanDepth) || 0;
    if (!word || !this._linkTotal) return word;
    return word + 64 * (1 + Math.min(p._linkBase || 0, 0x3FFFE));
  }

  /* How a placement's semi prims link (`psx_blend::LinkDraw`), or null in a
   * frame that keeps the exact means. */
  _linkDraw(p, m) {
    const word = Number(p.meanDepth) || 0;
    if (!this._linkTotal || !word) return null;
    const order = word - 1;
    return {
      base: p._linkBase || 0,
      deeper: (order & 8) ? 20 : (order & 2) ? -10 : 0,
      farCorner: !!(order & 1),
      szPerW: this.primNear[1],
      shift: this.primNear[2] | 0,
      ordinals: m.primLinks && m.primLinks.ordinals,
    };
  }

  /* Re-upload just the per-vertex CBA/TSB words of an already-registered
   * scene mesh (same vertex count) and rebuild its per-ABR semi tail from
   * them. A battle body's whole-mesh blend rides this: the engine hands the
   * TSB stream with the colour word's ABE + ABR ORed in (retail
   * FUN_80043390 ORs them into every packet) when the body's blend changes.
   * No-op for an unknown meshId. */
  updateSceneMeshCbaTsb(meshId, cbaTsb) {
    const gl = this.gl;
    const m = this.sceneMeshes.get(meshId);
    if (!m || !m.baseIndices || !m.uvCt || !cbaTsb || cbaTsb.length !== m.vertexCount * 2) return;
    m.meshKey = null;
    this._markStreams(m);
    gl.bindVertexArray(m.vao);
    for (let i = 0; i < m.vertexCount; i++) {
      m.uvCt[i * 4 + 2] = cbaTsb[i * 2];
      m.uvCt[i * 4 + 3] = cbaTsb[i * 2 + 1];
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, m.ctBuf);
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, m.uvCt);
    const tail = buildSemiTail(m.baseIndices, cbaTsb);
    m.semiRanges = tail ? tail.ranges : null;
    m.semiOrder = mixedSemiOrder(tail, m.baseIndices, null);
    this._keepSemiTail(m, tail, null);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, m.idxBuf);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, tail ? tail.indices : m.baseIndices, gl.STATIC_DRAW);
    gl.bindVertexArray(null);
  }

  /* Re-send a registered scene mesh's triangles in another order (the same
   * vertices), and rebuild what is built from it: the semi tail and the
   * primitives' link ordinals. A battle body whose model table swaps a
   * variant into an attach channel links it there. No-op for an unknown
   * meshId or the order it already holds. */
  updateSceneMeshIndices(meshId, indices) {
    const gl = this.gl;
    const m = this.sceneMeshes.get(meshId);
    if (!m || !m.baseIndices || !m.uvCt || !indices || indices.length !== m.indexCount) return;
    m.meshKey = null;
    this._markStreams(m);
    const ct = new Uint16Array(m.vertexCount * 2);
    for (let i = 0; i < m.vertexCount; i++) {
      ct[i * 2] = m.uvCt[i * 4 + 2];
      ct[i * 2 + 1] = m.uvCt[i * 4 + 3];
    }
    const flat = m.hasFlat ? m.cpuFlat : null;
    gl.bindVertexArray(m.vao);
    const tail = buildSemiTail(indices, ct);
    m.semiRanges = tail ? tail.ranges : null;
    m.semiOrder = mixedSemiOrder(tail, indices, flat);
    this._keepSemiTail(m, tail, flat);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, m.idxBuf);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, tail ? tail.indices : indices, gl.STATIC_DRAW);
    m.baseIndices = indices;
    m.cpuIndices = indices;
    m.normalsDirty = true;
    this._bindPrimRefs(m, m.cpuPositions, indices);
    gl.bindVertexArray(null);
  }

  hasSceneMesh(meshId) {
    return this.sceneMeshes.has(meshId);
  }

  /* Re-upload just the positions of an already-registered scene mesh, keeping
   * its UVs / CBA-TSB / indices / flat colours. This is the animated-actor path
   * on the play page: a character's vertices are object-local, so every frame
   * its posed positions change while the rest of the vertex stream doesn't.
   * The buffer must keep its vertex count (a pose moves vertices, it never adds
   * them). No-op for an unknown meshId. `key` (optional) names what the
   * positions were built from (an exact placement's stamp,
   * `sceneMeshPositionsKey`); any upload without one clears it. */
  updateSceneMeshPositions(meshId, positions, key) {
    const gl = this.gl;
    const m = this.sceneMeshes.get(meshId);
    if (!m || !positions || positions.length === 0) return;
    m.positionsKey = key || null;
    m.meshKey = null;
    /* A pose that lands every corner where the last upload put it (a body
     * resting on a held frame) sends nothing: the buffers, the box, the
     * corner stream and the normals already hold its answer. The last
     * upload is a copy, since a caller may pose into the array it handed
     * over. */
    const last = m.lastPositions;
    if (last && last.length === positions.length && m.cpuPositions && sameFloats(last, positions)) {
      m.cpuPositions = last;
      return;
    }
    if (!last || last.length !== positions.length) m.lastPositions = new Float32Array(positions.length);
    m.lastPositions.set(positions);
    this._markStreams(m);
    gl.bindBuffer(gl.ARRAY_BUFFER, m.posBuf);
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, positions);
    m.aabb = computeAabb(positions);
    /* The primitive corners move with the pose. */
    if (m.hasPrimRefs) {
      gl.bindVertexArray(m.vao);
      this._bindPrimRefs(m, positions, m.baseIndices);
      gl.bindVertexArray(null);
    }
    /* A posed mesh re-derives its normals, as native's posed VRAM mesh
     * build does - lazily, and only while dynamic lighting is on. */
    /* The copy, not the caller's array: a battle body and its after-images are
     * posed one after another into one array, and the blend order and the
     * normals are worked out once all of them are up. */
    m.cpuPositions = m.lastPositions;
    m.normalsDirty = true;
  }

  /* The `key` the mesh's positions were last uploaded under (null: none, or
   * no such mesh): a caller holding the same key holds the same positions. */
  sceneMeshPositionsKey(meshId) {
    const m = this.sceneMeshes.get(meshId);
    return m ? (m.positionsKey || null) : null;
  }

  /* The `key` the mesh's last whole upload (uploadSceneMesh) was made under,
   * while none of its streams changed since (null: none, or no such mesh). */
  sceneMeshKey(meshId) {
    const m = this.sceneMeshes.get(meshId);
    return m ? (m.meshKey || null) : null;
  }

  /* Stand for an updateSceneMeshPositions of the positions the mesh holds
   * (the caller's key matched): nothing is sent and nothing re-derives. */
  keepSceneMeshPositions(meshId) {
    /* The normals are a function of the positions and indices the mesh
     * already holds: whatever the last upload left (computed, or dirty
     * since) still stands. */
  }

  /* Re-upload just the per-vertex packet colours of an already-registered
   * scene mesh (same vertex count). The battle actors' Rot limb dimming
   * (retail FUN_80048A08's per-object colour rule) rides this: the engine
   * hands a re-coloured stream when the dimmed set changes. No-op for an
   * unknown meshId or a mesh uploaded without a colour stream. */
  updateSceneMeshFlat(meshId, flatRgba) {
    const gl = this.gl;
    const m = this.sceneMeshes.get(meshId);
    if (!m || !m.hasFlat || !m.flatBuf || !flatRgba || flatRgba.length === 0) return;
    m.meshKey = null;
    this._markStreams(m);
    /* `cpuFlat` stays the upload's: no copy may be made from it now. */
    m.flatLive = true;
    gl.bindBuffer(gl.ARRAY_BUFFER, m.flatBuf);
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, flatRgba);
  }

  /* Draw scene mesh `meshId` once over the finished frame, sampling its own
   * VRAM texture `tex` (a mesh of another scene than the one on screen): the
   * workbench's placement ghost. `mvp` is the caller's view-projection, in the
   * same log-depth space as the frame; `alpha` < 1 blends it over the picture
   * with the depth buffer read but not written, `tint` (`[r, g, b]`) replaces
   * its colour by the texel's luminance. */
  drawMeshOver(meshId, mvp, model, tex, alpha, tint) {
    const m = this.sceneMeshes.get(meshId);
    if (!m || !m.indexCount) return;
    const gl = this.gl;
    gl.useProgram(this.program);
    gl.uniformMatrix4fv(this.locMvp, false, mvp);
    gl.uniformMatrix4fv(this.locModel, false, model);
    this._stageGteFrame(false);
    if (this.locLogDepthOn) gl.uniform1i(this.locLogDepthOn, this.lastLogDepth ? 1 : 0);
    /* The scene-pass words on the shared program: identity for this draw;
     * renderAssembled stages them again on the next frame. */
    if (this.locCurve) gl.uniform1f(this.locCurve, 0);
    if (this.locPrimNear) gl.uniform4f(this.locPrimNear, 0, 0, 0, 0);
    if (this.locGroundDrop) gl.uniform1f(this.locGroundDrop, 0);
    if (this.locGteSat) gl.uniform4f(this.locGteSat, 0, 0, 0, 0);
    if (this.locTaaJitter) gl.uniform2f(this.locTaaJitter, 0, 0);
    if (this.locNclipCull) gl.uniform1i(this.locNclipCull, 0);
    if (this.locGrade) gl.uniform4f(this.locGrade, 1, 1, 1, 0);
    if (this.locPalette) gl.uniform4f(this.locPalette, 1, 1, 1, 0);
    this._setCue(null);
    gl.uniform1i(this.locFogEnable, 0);
    gl.uniform1i(this.locNoDisc, 0);
    gl.uniform1i(this.locSemiPass, -1);
    gl.uniform1i(this.locUseFlatColors, flatColorsWord(m));
    if (tint) gl.uniform4f(this.locGhost, tint[0], tint[1], tint[2], 1);
    else gl.uniform4f(this.locGhost, 0, 0, 0, 0);
    gl.uniform4f(this.locOcclFocus, 0, 0, 0, 0);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.uniform1i(this.locVram, 0);
    gl.disable(gl.CULL_FACE);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    const over = alpha < 1;
    if (over) {
      gl.enable(gl.BLEND);
      gl.blendEquation(gl.FUNC_ADD);
      gl.blendColor(0, 0, 0, alpha);
      gl.blendFunc(gl.CONSTANT_ALPHA, gl.ONE_MINUS_CONSTANT_ALPHA);
      gl.depthMask(false);
    }
    gl.bindVertexArray(m.vao);
    gl.drawElements(gl.TRIANGLES, m.indexCount, gl.UNSIGNED_INT, 0);
    gl.bindVertexArray(null);
    if (over) {
      gl.depthMask(true);
      gl.disable(gl.BLEND);
    }
    gl.uniform4f(this.locGhost, 0, 0, 0, 0);
    /* The frame's own VRAM back on its unit. */
    gl.bindTexture(gl.TEXTURE_2D, this.tex);
  }

  /* A VRAM image as a texture of its own, for `drawMeshOver`. */
  makeVramTexture(bytes) {
    const gl = this.gl;
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.R16UI, VRAM_W, VRAM_H, 0, gl.RED_INTEGER, gl.UNSIGNED_SHORT,
      new Uint16Array(bytes.buffer, bytes.byteOffset, bytes.byteLength / 2));
    gl.bindTexture(gl.TEXTURE_2D, this.tex);
    return tex;
  }

  clearScene() {
    this.freeSceneMeshRecords(this.sceneMeshes.values());
    this.sceneMeshes.clear();
    this._dropPool();
  }

  /* Empty the scene mesh table without freeing anything: the meshes come
   * back as a meshId -> record map. A scene rebuilt from mostly the same
   * meshes (play-view-scene-build.js) hands the records it keeps back
   * (`adoptSceneMesh`) and frees the rest (`freeSceneMeshRecords`). */
  detachSceneMeshes() {
    const old = this.sceneMeshes;
    this.sceneMeshes = new Map();
    return old;
  }

  /* The record `uploadSceneMesh` made for `meshId` (null when none). */
  sceneMeshRecord(meshId) {
    return this.sceneMeshes.get(meshId) || null;
  }

  /* Register a record `detachSceneMeshes` gave out under `meshId`. */
  adoptSceneMesh(meshId, rec) {
    this.sceneMeshes.set(meshId, rec);
  }

  /* Free the GL objects of detached records nothing adopted. */
  freeSceneMeshRecords(recs) {
    const gl = this.gl;
    for (const m of recs) {
      gl.deleteVertexArray(m.vao);
      gl.deleteBuffer(m.posBuf);
      gl.deleteBuffer(m.ctBuf);
      if (m.flatBuf) gl.deleteBuffer(m.flatBuf);
      if (m.primRefBuf) gl.deleteBuffer(m.primRefBuf);
      if (m.poolBuf) gl.deleteBuffer(m.poolBuf);
      gl.deleteBuffer(m.idxBuf);
      if (m.normBuf) gl.deleteBuffer(m.normBuf);
      if (this._unweld) this._unweld(m, false);
    }
  }

  /* Upload the walk-view continent ground heightfield. Attribute layout
   * matches `uploadSceneMesh` (positions f32x3, uvs u8x2, cbaTsb u16x2,
   * indices u32). Idempotent: re-upload overwrites. Pass empty arrays to
   * clear the ground (e.g. a kingdom with no resolvable walk `.MAP`).
   *
   * `flatRefs` (optional, f32 x8 per vertex: the cell's [x0, z0, x1, z1,
   * y00, y10, y01, y11], from `field_ground_flat_refs`) lets the overworld
   * draw each cell at its ordering-table bucket's depth, which is what keeps
   * the fog sheets retail's side of the ridges; without it the ground keeps
   * per-pixel depth. */
  uploadGround(positions, uvs, cbaTsb, indices, flatRefs) {
    const gl = this.gl;
    if (!positions || positions.length === 0 || !indices || indices.length === 0) {
      this.ground = null;
      return;
    }
    let g = this.ground;
    if (!g) {
      g = {
        vao: this._sceneVao(),
        posBuf: gl.createBuffer(),
        ctBuf:  gl.createBuffer(),
        refBuf: gl.createBuffer(),
        idxBuf: gl.createBuffer(),
        indexCount: 0,
        aabb: null,
      };
      this.ground = g;
    }
    g.aabb = computeAabb(positions);
    gl.bindVertexArray(g.vao);

    gl.bindBuffer(gl.ARRAY_BUFFER, g.posBuf);
    gl.bufferData(gl.ARRAY_BUFFER, positions, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(this.locPos);
    gl.vertexAttribPointer(this.locPos, 3, gl.FLOAT, false, 0, 0);

    gl.bindBuffer(gl.ARRAY_BUFFER, g.ctBuf);
    gl.bufferData(gl.ARRAY_BUFFER, packUvCbaTsb(uvs, cbaTsb), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(this.locUvCbaTsb);
    gl.vertexAttribIPointer(this.locUvCbaTsb, 4, gl.UNSIGNED_SHORT, 0, 0);

    const haveRefs = !!(flatRefs && flatRefs.length === (positions.length / 3) * 8
      && this.locGroundRefXz >= 0 && this.locGroundRefY >= 0);
    g.hasRefs = haveRefs;
    if (haveRefs) {
      gl.bindBuffer(gl.ARRAY_BUFFER, g.refBuf);
      gl.bufferData(gl.ARRAY_BUFFER, flatRefs, gl.STATIC_DRAW);
      this._streamAttrib(this.locGroundRefXz, 4, gl.FLOAT, false, 32, 0);
      this._streamAttrib(this.locGroundRefY, 4, gl.FLOAT, false, 32, 16);
    } else {
      this._defaultAttrib(this.locGroundRefXz);
      this._defaultAttrib(this.locGroundRefY);
    }

    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, g.idxBuf);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, indices, gl.STATIC_DRAW);

    g.indexCount = indices.length;
    gl.bindVertexArray(null);
  }

  /* Replace the ground's index list without re-uploading its vertices - the
   * visible-tile crop (`field_ground_indices_cropped`) re-issues it whenever
   * the camera's cell rectangle moves. An empty list draws no ground. */
  setGroundIndices(indices) {
    const g = this.ground;
    if (!g) return;
    const gl = this.gl;
    gl.bindVertexArray(g.vao);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, g.idxBuf);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, indices, gl.DYNAMIC_DRAW);
    gl.bindVertexArray(null);
    g.indexCount = indices.length;
  }

  /* Rewrite the ground's vertex positions (and its flat bucket-depth refs,
   * which carry the cell corner heights) in place - same vertex count, same
   * order as the `uploadGround` stream. The live floor-height ladder moves
   * the ground per frame on the scenes whose script animates it. */
  updateGroundPositions(positions, flatRefs) {
    const g = this.ground;
    if (!g || !positions || positions.length === 0) return;
    const gl = this.gl;
    gl.bindBuffer(gl.ARRAY_BUFFER, g.posBuf);
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, positions);
    if (g.hasRefs && flatRefs && flatRefs.length === (positions.length / 3) * 8) {
      gl.bindBuffer(gl.ARRAY_BUFFER, g.refBuf);
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, flatRefs);
    }
    g.aabb = computeAabb(positions);
  }

  /* Return the ground heightfield AABB (null until uploadGround has run). */
  getGroundAabb() {
    return this.ground ? this.ground.aabb : null;
  }

  /* Toggle the ground pass (wired to the "show terrain" checkbox). */
  setGroundEnable(on) {
    this.groundEnable = !!on;
  }

  /* Render an assembled top-down scene. `placements` is an array of
   * `{ meshId, x, z, rotY? }` records (one draw call per record). `worldExtent`
   * is `[wx, wz]` (the full kingdom world size, e.g. [16320, 16320]). `cam`
   * is `{ centerX, centerZ, halfWidth, halfHeight, pitch }` - `pitch=0` is
   * a true top-down view, larger angles tilt toward the +Z horizon.
   *
   * No-ops when no scene meshes are registered. */
  renderAssembled(placements, worldExtent, cam) {
    const gl = this.gl;
    let w = this.canvas.width;
    let h = this.canvas.height;

    /* Orbit-3D vs legacy ortho top-down: a cam carrying a `yaw` field
     * opts into the perspective orbit path (the world-overview page and
     * viewer.html's full-map mode both do); cams without it keep the
     * ortho projection. */
    let vp = (cam && cam.yaw != null)
      ? buildWorldOrbitVp(w, h, worldExtent, cam)
      : buildTopDownVp(w, h, worldExtent, cam);
    /* Temporal AA (webgl-taa.js, an enhancement): `taaFrame(vp, w, h)` is
     * the page's hook into the engine's packet (`play_taa_frame`); it opens
     * the frame against the unjittered camera, and the scene draws through
     * the camera nudged by the frame's sub-pixel jitter. Empty = off. The
     * SSAO G-buffer this frame fills (`lastGbuf`) feeds its motion. Below
     * Native upscale quality the packet names a smaller internal size: the
     * frame's 3D passes draw into a target of that size (`taaTarget`,
     * webgl-taa.js `TaaTarget`), whose `w x h` every pixel-space term below
     * takes, as the native renderer's `temporal_pixel_scale` scales them;
     * the projection keeps the shown canvas's. */
    this.lastTaa = null;
    this.lastGbuf = null;
    if (this.taaFrame && window.LegaiaTaaPass && !this._taaBroken) {
      let packet = null;
      try { packet = this.taaFrame(vp, w, h); } catch (e) { packet = null; }
      if (packet && packet.length >= 42) {
        this.lastTaa = packet instanceof Float32Array ? packet : Float32Array.from(packet);
        vp = window.LegaiaTaaPass.jitterVp(vp, this.lastTaa[0], this.lastTaa[1]);
        const t = this.lastTaa;
        /* Only over the canvas: a VR layer's framebuffer keeps its own size. */
        if (t.length >= 45 && (t[43] !== w || t[44] !== h) && window.LegaiaTaaTarget
            && gl.getParameter(gl.FRAMEBUFFER_BINDING) === null) {
          if (!this.taaTarget) this.taaTarget = new window.LegaiaTaaTarget(gl);
          if (this.taaTarget.begin(t[43], t[44])) {
            w = t[43];
            h = t[44];
          }
        }
      }
    }
    gl.viewport(0, 0, w, h);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    gl.disable(gl.CULL_FACE);
    gl.clearColor(this.clearColor[0], this.clearColor[1], this.clearColor[2], this.clearColor[3]);
    /* A frame that builds on an earlier one (a cast's armed wash, under PSX
     * rasterisation: webgl-psx-target.js) has its picture loaded by the hook
     * and clears the depth alone. */
    gl.clear(this.loadFrameHook && this.loadFrameHook()
      ? gl.DEPTH_BUFFER_BIT
      : gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    /* Log-depth write (webgl-shaders.js LOG_DEPTH_GLSL): opt-in by the play
     * page, and only under a perspective camera - an ortho frame's w is
     * constant. The screen-prim pass reads the flag back. */
    this.lastLogDepth = !!(this.logDepth && cam && cam.yaw != null);
    /* Enhanced lighting (identity unless the play page opted in). */
    this._ownVp = !!cam && vp === cam.vp;
    this._stageLighting(vp);
    /* The one point of the frame where both this frame's camera and its lights
     * are known: the page settles what it held back until it could tell
     * whether anything will see it. One-shot, like `preSceneHook`. */
    if (this.settleHook) {
      const settle = this.settleHook;
      this.settleHook = null;
      placements = settle(placements, vp);
    }
    this._renderLightShadows(placements);

    /* Advance the water CLUT animation on wall-clock time, regardless
     * of whether the backdrop plane is enabled - the frame write also
     * lands in the VRAM CLUT row at (0, 506), which the continent
     * heightfield's water cells sample, so terrain water must shimmer
     * even when the backdrop pass is toggled off. */
    {
      const p = this.oceanParams;
      if (p.textured && p.frameCount > 0 && !p.walkerDriven) {
        const now = performance.now() / 1000;
        if (p.lastFrameAdvanceTs === 0) p.lastFrameAdvanceTs = now;
        if (now - p.lastFrameAdvanceTs >= p.frameDurationSec) {
          const steps = Math.floor((now - p.lastFrameAdvanceTs) / p.frameDurationSec);
          const next = (p.currentFrame + steps) % p.frameCount;
          this._uploadOceanFrame(next);
          p.lastFrameAdvanceTs += steps * p.frameDurationSec;
        }
      }
    }

    /* Ocean plane: drawn first so bulk-terrain meshes occlude it
     * through depth-test. Skipped when `setOceanColor(..., false)` is
     * the current state. When `setOceanAssets` has uploaded disc-side
     * data the textured pipeline takes over; otherwise we paint a
     * solid fallback colour. */
    if (this.oceanParams.enable) {
      const p = this.oceanParams;
      const ex = (worldExtent && worldExtent[0]) || 16320;
      const ez = (worldExtent && worldExtent[1]) || 16320;
      const cx = (cam && cam.centerX != null) ? cam.centerX : ex * 0.5;
      const cz = (cam && cam.centerZ != null) ? cam.centerZ : ez * 0.5;
      /* Under the perspective orbit camera a tilted view can see much
       * further toward the horizon than the ortho frame ever showed, so
       * widen the backdrop quad to keep the sea unbroken to the far
       * plane. */
      const horizonScale = (cam && cam.yaw != null)
        ? Math.max(p.extentScale, 8.0)
        : p.extentScale;
      const sx = ex * horizonScale;
      const sz = ez * horizonScale;
      /* model = T(cx, planeY, cz) * S(sx, 1, sz) */
      const model = new Float32Array([
        sx, 0,  0,  0,
        0,  1,  0,  0,
        0,  0,  sz, 0,
        cx, p.planeY, cz, 1,
      ]);
      const mvp = mulMat4(vp, model);
      gl.useProgram(this.oceanProgram);
      gl.uniformMatrix4fv(this.locOceanMvp, false, mvp);
      /* UV scale: world-units-per-quad × wraps-per-quad. The vertex
       * shader multiplies the unit-quad UV by this; the fragment
       * shader does fract() to tile. */
      const wrapsX = sx / p.tileWorldSize;
      const wrapsZ = sz / p.tileWorldSize;
      gl.uniform2f(this.locOceanUvScale, wrapsX, wrapsZ);
      /* World-anchor the pattern: offset UVs by the quad centre so the
       * waves stay put as the camera pans (the quad follows the cam). */
      gl.uniform2f(this.locOceanUvOffset,
        cx / p.tileWorldSize, cz / p.tileWorldSize);
      gl.uniform1i(this.locOceanTextured, p.textured ? 1 : 0);
      gl.uniform2f(this.locOceanSampleSize, p.sampleWidth, p.sampleHeight);
      /* Match the main program's ground water cells. Those are a generated
       * heightfield with no packet colour word, so they draw at the neutral
       * 0x80 modulation = 1.0; the backdrop plane takes the same factor and
       * the sea reads as one layer. (This tracked the old synthetic Lambert
       * shade before the textured path became retail's texel * colour / 128.) */
      gl.uniform1f(this.locOceanShade, 1.0);
      /* The ground's distance haze, so the backdrop stays one layer with
       * the water cells (origin: the camera centre unless pinned). */
      {
        const hp = this.hazeParams;
        const o = hp.origin || [cam ? cam.centerX : 0, 0, cam ? cam.centerZ : 0];
        gl.uniform4f(this.locOceanHaze, hp.enable ? 1 : 0, hp.eyeZ, hp.scale, p.tileWorldSize);
        gl.uniform2f(this.locOceanHazeOrigin, o[0], o[2]);
      }
      const c = p.color;
      gl.uniform4f(this.locOceanColor, c.r, c.g, c.b, 1.0);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, this.oceanTex);
      gl.uniform1i(this.locOceanTex, 0);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, this.oceanClutTex);
      gl.uniform1i(this.locOceanClut, 1);
      gl.bindVertexArray(this.oceanVao);
      /* No depth write: the plane is a backdrop fill, not geometry. Retail
       * has no sea plane - the open sea inside the kingdom is the ground
       * heightfield's own water cells, and its rivers / lakes sit only
       * GROUND_SINK-adjusted 0.6 units above y = 0. A depth-writing plane
       * z-fights those cells at any oblique angle (the depth step at range
       * exceeds the gap), so the sea showed through the rivers and coast as
       * the camera tilted. Everything drawn after simply covers it. */
      gl.depthMask(false);
      gl.drawElements(gl.TRIANGLES, 6, gl.UNSIGNED_SHORT, 0);
      gl.depthMask(true);
      gl.bindVertexArray(null);
    }

    /* The page's screen-primitive backdrops (`preSceneHook`, one-shot):
     * the primitives retail links into the farthest ordering-table bucket
     * - the cast colour wash, the overworld sky band - drawn before every
     * 3D draw, so a blended scene primitive (which writes no depth) lands
     * over them as it does over retail's first-drawn packets. */
    if (this.preSceneHook) {
      const hook = this.preSceneHook;
      this.preSceneHook = null;
      try { hook(); } catch (e) { /* presentation-only */ }
      gl.viewport(0, 0, w, h);
      gl.enable(gl.DEPTH_TEST);
      gl.depthFunc(gl.LEQUAL);
      gl.depthMask(true);
      gl.disable(gl.CULL_FACE);
      gl.disable(gl.BLEND);
    }

    /* Nothing to draw with the textured program (no ground, no placed
     * meshes) - the ocean pass above already ran, so bail. */
    const haveGround = this.groundEnable && this.ground && this.ground.indexCount > 0;
    const havePlacements = this.sceneMeshes.size > 0 && placements.length > 0;
    if (!haveGround && !havePlacements) return;

    gl.useProgram(this.program);
    /* The page's PSX native target draws the scene upside down into a copy
     * of the frame and flips the copy back (`sceneFlip`, a FrameFlip from
     * webgl-psx-target.js; u_flip_y in the shaders), so the rasteriser's tie
     * rule reads the window's way along every edge through pixel centres:
     * the bottom-up framebuffer gave a slanted edge's tie pixels to the
     * other side, hairlines along a cast's rotated shards. The backdrops
     * above and the glow below draw the right way up. */
    const sceneFlip = this.sceneFlip || null;
    const flipBegin = () => {
      const on = !!sceneFlip && sceneFlip.begin();
      if (this.locFlipY) gl.uniform1i(this.locFlipY, on ? 1 : 0);
      return on;
    };
    const flipEnd = (on) => {
      if (!on) return;
      sceneFlip.end(true);
      if (this.locFlipY) gl.uniform1i(this.locFlipY, 0);
    };
    let flipped = flipBegin();
    gl.uniformMatrix4fv(this.locMvp, false, vp);
    if (this.locLogDepthOn) gl.uniform1i(this.locLogDepthOn, this.lastLogDepth ? 1 : 0);
    /* Assembled VPs add the retail screen-X mirror on top of the per-model
     * Y flip (two reflections), which inverts gl_FrontFacing - a pair's
     * visible copy is the back-facing one here (see u_pair_front). */
    gl.uniform1i(this.locPairFront, 0);
    /* Retail NCLIP winding rejection (0 unless the play page staged a
     * cutscene-camera frame this tick). */
    if (this.locNclipCull) gl.uniform1i(this.locNclipCull, this.nclipCull);
    /* Overworld curvature (0 = flat unless the play page staged a scale). */
    if (this.locCurve) gl.uniform1f(this.locCurve, this.overworldCurve);
    if (this.locCurveBias) gl.uniform1f(this.locCurveBias, this.overworldCurveBias || 0);
    /* Retail's per-primitive near reject (off unless the play page staged it). */
    if (this.locPrimNear) gl.uniform4fv(this.locPrimNear, this.primNear);
    /* The field ground's depth rule (0 = retail's buckets unless the play
     * page staged a drop). */
    if (this.locGroundDrop) gl.uniform1f(this.locGroundDrop, this.groundDrop || 0);
    /* The GTE's register limits (off unless the play page staged them). */
    /* Its third word: the frame's primitive count when it draws by entry. */
    const linkTotal = this._linkFrame(placements);
    /* Its fourth: a widened stage's width (`_stageWidth`, 0 for 4:3). */
    if (this.locGteSat) {
      gl.uniform4f(this.locGteSat, this.gteSat[0], this.gteSat[1], linkTotal, this._stageWidth(w, h));
    }
    /* The frame's GTE draw camera (`setGteCamera`): its focus and eye words,
     * and each draw below its whole-register clip matrix (`_stageGteDraw`). */
    this._stageGteFrame(!!this.gteDrawMatrix);
    /* Temporal AA's de-jittered texel lookup: the frame's jitter in pixels
     * while the pass runs (packet [2..4]), zero - the identity - otherwise. */
    if (this.locTaaJitter) {
      const t = this.lastTaa;
      gl.uniform2f(this.locTaaJitter, t ? t[2] : 0, t ? t[3] : 0);
    }
    /* Prologue grade + depth cue (identity / off unless the play page
     * staged them this frame). */
    this._applyGradeCue();
    /* Camera-occlusion fade (identity unless the play page staged a focus
     * this frame; uniforms persist through the opaque + blend passes so
     * semi-transparent wall patches open up too). */
    this._applyOcclusionFade(vp, w, h);
    /* PSX rasterisation + dynamic light (identity unless the play page
     * opted in); uniforms persist through the opaque + blend passes. */
    this._applyRenderToggles(w, h);
    /* Cutout discard ON (retail semantics): texel 0 with STP 0 is fully
     * transparent, which is what makes the crossed-quad billboard trees
     * read as foliage instead of solid star-shaped slabs. The old
     * `u_no_discard = 1` silhouette fallback dated from the misaligned
     * overview-frame era when placements sampled the wrong TIMs' CLUT
     * rows; the walk-frame path uploads the kingdom's real VRAM image, so
     * CLUTs now resolve exactly like retail. */
    gl.uniform1i(this.locNoDisc, 0);
    /* Opaque pass: defer semi-transparent (ABE) fragments; the blend pass
     * after the placement loop re-draws them per ABR mode. */
    gl.uniform1i(this.locSemiPass, 0);
    /* Untextured-fill branch: off for the ground pass; re-enabled per placed
     * mesh below when it carries an untextured vertex-colour half (the
     * viewer full-map path). A mesh with no colour stream reads "textured,
     * neutral modulation" (`_initAttribDefaults`). */
    gl.uniform1i(this.locUseFlatColors, 0);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.tex);
    gl.uniform1i(this.locVram, 0);
    /* Distance haze (setDistanceHaze): the virtual walk focus is the
     * camera centre unless the page pinned one. Off (mode 0) for every
     * draw but the ground and the hazeDeco stamps. */
    {
      const hp = this.hazeParams;
      this._hazeOrigin = hp.origin || [cam ? cam.centerX : 0, 0, cam ? cam.centerZ : 0];
      gl.uniform3f(this.locFogOrigin, this._hazeOrigin[0], this._hazeOrigin[1], this._hazeOrigin[2]);
      gl.uniform1f(this.locHazeEyeZ, hp.eyeZ);
      gl.uniform1f(this.locHazeScale, hp.scale);
      gl.uniform1i(this.locFogEnable, 0);
    }

    /* Group draws by meshId so we bind each VAO once per frame. A placement
     * wholly off screen goes no further: most of a town is, and its draws
     * would cost three passes for no fragment. Nothing here changes a pixel,
     * so this is not a port's cull of retail geometry. The mesh keeps its seat
     * in the map even when none of its placements is on screen, or the meshes
     * that follow would draw in another order, and depth ties and blend runs
     * read that order. A posed mesh that stays off screen keeps its normals
     * dirty for the frame it comes back.
     *
     * PSX mode judges a box by a stricter rule (boxOffScreenGte): the GTE's
     * register limits move a corner behind the eye, too near, or saturated far
     * to the side back onto the screen (gteSaturateClip), so only a box clear
     * of every limit and past a side by a margin is passed over. The overworld's
     * curvature lowers Y by its depth's rows, so a curved frame judges Y past
     * the most and the least a box's rows move it, and X alone for a box
     * reaching behind the eye. */
    const byMesh = new Map();
    const cullOff = !this.psxMode;
    const cullGte = !!this.psxMode;
    const curved = this.overworldCurve > 0 || this.overworldCurveBias !== 0;
    const curve = curved ? { scale: this.overworldCurve, bias: this.overworldCurveBias || 0 } : null;
    const cullMvp = this._cullMvp || (this._cullMvp = new Float32Array(16));
    /* The SSAO pre-pass draws a band past the picture, from the same lists. */
    const ssao = this._stageSsao(vp, w, h);
    const reach = this.cullReach;
    let semiRank = 0;
    for (const p of placements) {
      /* The placement's place in the frame's submission order, for the
       * blend merge's bucket ties (`_orderSemiGroup`). */
      p._semiRank = semiRank++;
      const m = this.sceneMeshes.get(p.meshId);
      if (!m) continue;
      let list = byMesh.get(p.meshId);
      if (!list) { list = []; byMesh.set(p.meshId, list); }
      const b = m.aabb;
      if (cullOff && b) {
        this._clipInto(cullMvp, vp, p, this._placementModel(p, m));
        if (boxOffScreen(cullMvp, b.cx, b.cy, b.cz, b.sx * 0.5, b.sy * 0.5, b.sz * 0.5, curve, reach)) continue;
      } else if (cullGte && b) {
        /* The model the draw takes, a coplanar lift included. */
        this._clipInto(cullMvp, vp, p, this._liftedModel(p, this._placementModel(p, m)));
        if (boxOffScreenGte(cullMvp, b.cx, b.cy, b.cz, b.sx * 0.5, b.sy * 0.5, b.sz * 0.5, curve,
          this.gteSat, PSX_CULL_MARGIN, reach)) continue;
      }
      list.push(p);
    }
    let flatColorsOn = false;
    /* Which cue record is currently staged, so a frame with no per-draw cues
     * costs no extra uniform writes. `undefined` = the frame-global one. */
    let cueOn;
    /* Whether a decoration's distance-haze IR0 is staged (`_setHazeDraw`). */
    let hazeOn = false;
    /* Whether an object-effect clip is staged (`_setEffectClip`). */
    let eclipOn = this._setEffectClip(null, true);
    /* The NCLIP word staged for the current placement (`_setPlacementNclip`);
     * the frame's `nclipCull` until a placement carries its own. */
    let nclipOn = this.nclipCull;
    /* Whether the whole-draw far bucket (`u_far_slice`) is staged. */
    let farOn = 0;
    /* The clean frame's coplanar depth lift staged (`_stageDepthLift`). */
    let depthLift = 0;
    /* Whether a placement's forced ABE (`u_force_semi`) is staged. */
    let forceOn = 0;
    /* Whether this frame's effect draws take the stage by link
     * (webgl-stage-keys.js), and the word staged (`u_stage_link`). */
    let stageKeys = false;
    let stageLink = 0;
    const stageFxLink = (p) => {
      const want = stageKeys && p && p.stageFx ? (((Number(p.meanDepth) || 1) - 1) & 1 ? 3 : 2) : 0;
      if (want !== stageLink) { gl.uniform1i(this.locStageLink, want); stageLink = want; }
    };
    /* The opaque draws - the ground, then every placement - as one
     * closure, so the SSAO pre-pass can issue them a second time into its
     * G-buffer under the same uniforms (the trackers above carry across
     * both runs); `stageOnly`, the battle stage's alone, for its keys. */
    const drawOpaque = (stageOnly) => {
      /* An opaque fragment at the depth already written loses, so on an
       * exact tie the primitive drawn first keeps the pixel: the window's
       * opaque pipelines test strictly (`CompareFunction::Greater` on its
       * reversed-Z buffer). At LEQUAL the last one won, and Genocidal
       * Cannon's four overlapping octagon nodes (draw kind 4), one baked
       * stream here and four draws there, showed a different quadrant of
       * the side-band page on each host (`cast_cannon` 20% of a frame off). The blend pass keeps LEQUAL, as
       * the window's blend pipelines keep GreaterEqual. */
      gl.depthFunc(gl.LESS);
      /* Continent ground heightfield: one draw, fixed Y-flip model (the
       * mesh is already in world coords, PSX +Y down). Drawn after the
       * ocean (so land occludes water through depth-test) and before the
       * landmark placements (so they sit on top). Per-cell UVs/CBA/tpage
       * sample the kingdom slot-0 terrain atlas already in u_vram. */
      if (!stageOnly && this.groundEnable && this.ground && this.ground.indexCount > 0) {
        /* model = diag(1, -1, 1): flip PSX +Y(down) to world +Y(up), no
         * translation - matches placementModelScaled(0, 0, 0, 1). */
        const flipY = new Float32Array([
          1, 0, 0, 0,
          0, -1, 0, 0,
          0, 0, 1, 0,
          0, 0, 0, 1,
        ]);
        gl.uniformMatrix4fv(this.locModel, false, flipY);
        this._stageGteDraw(vp, flipY, true);
        /* The ground is environment: the occlusion fade may dissolve it,
         * unless this frame's fade names only the draws that hide the
         * player (`occlGroundSolid`, play-view-field-sync.js). */
        gl.uniform1i(this.locOcclAllow, this.occlGroundSolid ? 2 : 1);
        /* Retail's ground pass has no facing test: both sides
         * (engine-scene field_ground::GROUND_NCLIP). */
        nclipOn = this._setPlacementNclip(0, nclipOn);
        this._setHazeDraw(1);
        gl.bindVertexArray(this.ground.vao);
        gl.drawElements(gl.TRIANGLES, this.ground.indexCount, gl.UNSIGNED_INT, 0);
        gl.bindVertexArray(null);
        this._setHazeDraw(0);
      }

      /* Set on the first draw, then only on a change. */
      let occlAllow = -1;
      let meanDepth = -1;
      /* Clean frames draw a mesh's shared vertices (webgl-tmd-weld.js). */
      const welds = !stageOnly && !!this._weldFrame && this._weldFrame(stageKeys);
      const stageW = this._stageWidth(w, h) || 320;
      for (const [meshId, list] of byMesh) {
        const m = this.sceneMeshes.get(meshId);
        if (m.indexCount === 0 || list.length === 0) continue;
        if (stageOnly && !list[0].stageKey) continue;
        /* Hybrid env meshes carry an untextured vertex-colour half; flip the
         * FS flat branch on only for them (state-change once per mesh). */
        const wantFlat = flatColorsWord(m);
        if (wantFlat !== flatColorsOn) {
          gl.uniform1i(this.locUseFlatColors, wantFlat);
          flatColorsOn = wantFlat;
        }
        this._ensureNormals(m);
        if (!welds) this._needPrimRefs(m);
        gl.bindVertexArray(m.vao);
        for (let i = 0; i < list.length;) {
          const p = list[i];
          const model = this._liftedModel(p, this._placementModel(p, m));
          depthLift = this._stageDepthLift(p, depthLift);
          const wantCue = this._placementCue(vp, model, p);
          /* The placements after this one that draw under every uniform it
           * stages but its model and cue word go in one instanced draw. */
          /* Under a GTE draw camera each placement still takes registers of
           * its own: the run carries them per instance (u_gte_inst). */
          const run = this._instanceRun(list, i, m, vp, model, wantCue);
          if (run) {
            this._stageCueFar(run.far);
            cueOn = INSTANCED_CUE;
          } else {
            if (wantCue !== cueOn) { this._setCue(wantCue); cueOn = wantCue; }
            gl.uniformMatrix4fv(this.locModel, false, model);
            this._stagePlacementGte(vp, p, model);
          }
          if (p.hazeDeco || hazeOn) {
            this._setHazeDraw(p.hazeDeco ? 2 : 0, model[12], model[14]);
            hazeOn = !!p.hazeDeco;
          }
          /* Actor draws (the player, NPCs - `noOccl` on the placement) must
           * never dissolve; environment placements may, unless this frame's
           * fade leaves them solid (`occlSolid`: they hide nothing). */
          const wantOccl = p.noOccl ? 0 : p.occlSolid ? 2 : p.occlBody ? 3 : 1;
          if (wantOccl !== occlAllow) { gl.uniform1i(this.locOcclAllow, wantOccl); occlAllow = wantOccl; }
          nclipOn = this._setPlacementNclip(p.nclip, nclipOn);
          const wantMean = this._meanWord(p);
          if (this.locPrimMeanDepth && wantMean !== meanDepth) {
            gl.uniform1f(this.locPrimMeanDepth, wantMean);
            meanDepth = wantMean;
          }
          eclipOn = this._setEffectClip(p.effectClip, eclipOn);
          /* A placement whose colour word forces ABE (`forceSemi`, the ABR
           * mode) defers its blending texels to the blend pass. */
          const wantForce = p.forceSemi !== undefined ? 1 : 0;
          if (wantForce !== forceOn && this.locForceSemi) {
            gl.uniform1i(this.locForceSemi, wantForce);
            forceOn = wantForce;
          }
          /* A far-bucket placement (the battle ground grid) writes its depth
           * into the far slice, behind everything else on the frame; a sky
           * copy (`farLayer`, 0 the nearest) into its layer there. */
          const wantFar = p.farLayer !== undefined ? 2 + p.farLayer : p.farBucket ? 1 : 0;
          this._stageNearBase(p.nearBase);
          if (wantFar !== farOn && this.locFarSlice) {
            gl.uniform1i(this.locFarSlice, wantFar);
            farOn = wantFar;
          }
          if (!stageOnly) stageFxLink(p);
          if (run) {
            this._needPrimRefs(m);
            this._drawInstanceRun(m, run.count, run.gte);
            i += run.count;
          } else {
            const weld = welds ? this._weldOf(m, p, vp, model, stageW) : null;
            if (weld) {
              gl.bindVertexArray(weld.vao);
              gl.drawElements(gl.TRIANGLES, m.indexCount, weld.type, 0);
              if (i + 1 < list.length) gl.bindVertexArray(m.vao);
            } else {
              gl.drawElements(gl.TRIANGLES, m.indexCount, gl.UNSIGNED_INT, 0);
            }
            i++;
          }
        }
      }
      if (!stageOnly) stageFxLink(null);
      if (farOn) gl.uniform1i(this.locFarSlice, 0);
      this._stageNearBase(false);
      if (depthLift) depthLift = this._stageDepthLift(null, depthLift);
      if (forceOn) { gl.uniform1i(this.locForceSemi, 0); forceOn = 0; }
      gl.depthFunc(gl.LEQUAL);
      /* Hand the frame-global cue back before the blend pass / next frame. */
      if (cueOn !== undefined && cueOn !== this.cueParams) {
        this._setCue(this.cueParams);
        cueOn = this.cueParams;
      }
    };
    stageKeys = !!window.stageKeyPass
      && window.stageKeyPass(this, placements, vp, w, h, () => drawOpaque(true));
    drawOpaque();
    /* Screen-space ambient occlusion + contact shadows (an enhancement,
     * webgl-ssao.js): the opaque draws again into the G-buffer with the
     * program's pre-pass switch on, then the AO multiplies the frame -
     * before the blend pass, so the semi-transparent prims, the glow and
     * every later layer stay undarkened. `ssaoFrame(vp)` is the page's
     * hook into the engine's packet (`play_ssao_frame`); empty = off
     * (`_stageSsao`). */
    /* The pass resolves onto the frame the right way up; its pre-pass keeps
     * the scene pass's way up, so both cover the same pixels on an edge
     * through pixel centres. Temporal AA reads the G-buffer itself, upright. */
    if (ssao) {
      flipEnd(flipped);
      /* The G-buffer keeps each draw's own depth, as the window's does. */
      const keyed = stageKeys;
      stageKeys = false;
      this._drawSsao(ssao, w, h, drawOpaque, flipped && !this.lastTaa);
      stageKeys = keyed;
      flipped = flipped && flipBegin();
    }

    /* Blend pass: re-draw the deferred semi-transparent (ABE) prims over the
     * finished opaque scene, one fixed-function blend state per ABR mode.
     * Depth-tested against the opaque scene but not depth-written, so blend
     * prims never occlude. Mirrors the retail GPU: the ordering table draws
     * blend prims against the already-rendered background. */
    let blendOn = false;
    let strictOn = false;
    const semiMvp = this._semiMvp || (this._semiMvp = new Float32Array(16));
    let blendOccl = -1;
    let blendMean = -1;
    const beginBlend = () => {
      if (blendOn) return;
      gl.enable(gl.BLEND);
      gl.depthMask(false);
      gl.uniform1i(this.locSemiPass, 1);
      blendOn = true;
    };
    /* A mesh's VAO and flat-colour word, then a placement's own draw state:
     * what both the per-mesh loop and the merged groups stage ahead of a
     * blend draw. Returns the placement's model. */
    const stageMesh = (m) => {
      const wantFlat = flatColorsWord(m);
      if (wantFlat !== flatColorsOn) {
        gl.uniform1i(this.locUseFlatColors, wantFlat);
        flatColorsOn = wantFlat;
      }
      this._needPrimRefs(m);
      gl.bindVertexArray(m.vao);
    };
    let blendFar = 0;
    const stagePlacement = (p, m) => {
      const model = this._liftedModel(p, this._placementModel(p, m));
      depthLift = this._stageDepthLift(p, depthLift);
      const wantCue = this._placementCue(vp, model, p);
      if (wantCue !== cueOn) { this._setCue(wantCue); cueOn = wantCue; }
      /* Strictly-nearer depth test for placements that ask for it (the
       * arts after-image ghosts): at LEQUAL a ghost pose coincident with
       * the live body passes on every fragment and washes the whole mesh
       * additive; LESS rejects the equal-depth overlap so the tint only
       * builds where the delayed pose has separated - the retail look of
       * a trail drawn in a deeper OT bucket than the body. */
      const wantStrict = !!p.strictDepth;
      if (wantStrict !== strictOn) {
        gl.depthFunc(wantStrict ? gl.LESS : gl.LEQUAL);
        strictOn = wantStrict;
      }
      gl.uniformMatrix4fv(this.locModel, false, model);
      this._stagePlacementGte(vp, p, model);
      if (p.hazeDeco || hazeOn) {
        this._setHazeDraw(p.hazeDeco ? 2 : 0, model[12], model[14]);
        hazeOn = !!p.hazeDeco;
      }
      const wantOccl = p.noOccl ? 0 : p.occlSolid ? 2 : p.occlBody ? 3 : 1;
      if (wantOccl !== blendOccl) { gl.uniform1i(this.locOcclAllow, wantOccl); blendOccl = wantOccl; }
      nclipOn = this._setPlacementNclip(p.nclip, nclipOn);
      const wantMean = this._meanWord(p);
      if (this.locPrimMeanDepth && wantMean !== blendMean) {
        gl.uniform1f(this.locPrimMeanDepth, wantMean);
        blendMean = wantMean;
      }
      eclipOn = this._setEffectClip(p.effectClip, eclipOn);
      /* A sky copy's blended panels stand in its layer too. */
      const wantFar = p.farLayer !== undefined ? 2 + p.farLayer : 0;
      this._stageNearBase(p.nearBase);
      if (wantFar !== blendFar && this.locFarSlice) {
        gl.uniform1i(this.locFarSlice, wantFar);
        blendFar = wantFar;
      }
      stageFxLink(p);
      return model;
    };
    /* A forced placement blends its whole opaque range in its own mode
     * (textured prims their STP texels only); its semi tail would draw
     * those prims twice. */
    const drawForced = (p, m) => {
      if (this.locForceSemi) gl.uniform1i(this.locForceSemi, 1);
      this._setSemiBlend(p.forceSemi, this.locSemiMode);
      gl.drawElements(gl.TRIANGLES, m.indexCount, gl.UNSIGNED_INT, 0);
      if (this.locForceSemi) gl.uniform1i(this.locForceSemi, 0);
    };
    /* The placements whose blends must share one far-to-near order with
     * another mesh's (`_semiGroups`); the per-mesh loop leaves them out. */
    const mergedSet = this._semiMerged || (this._semiMerged = new Set());
    mergedSet.clear();
    /* The page's scene-sorted screen primitives (`sortedOverlayHook`,
     * one-shot): the actors' drop shadows, which retail links into the same
     * table as every effect packet. Each joins the far-to-near merge of the
     * blends it meets; one that meets none draws with any other's run. */
    let overlays = null;
    let overlayDraw = null;
    let overlayMeet = null;
    if (this.sortedOverlayHook) {
      const hook = this.sortedOverlayHook;
      this.sortedOverlayHook = null;
      try {
        const got = hook();
        if (got && got.items && got.items.length) {
          overlays = got.items;
          overlayDraw = got.draw;
          overlayMeet = got.meet || null;
          for (const o of overlays) o.grouped = false;
          this._keyOverlays(overlays);
        }
      } catch (e) { overlays = null; }
    }
    /* Draw overlays drawn back to back from inside the blend pass, in
     * order: the screen pass has a program, a flip and GL state of its own,
     * so the scene's flip closes around them and the blend pass's state
     * comes back after them. */
    const drawOverlays = (list) => {
      if (!list.length) return;
      flipEnd(flipped);
      try { overlayDraw(list); } catch (e) { /* presentation-only */ }
      /* The scene program first: reopening the flip sets its `u_flip_y`. */
      gl.useProgram(this.program);
      flipped = flipped && flipBegin();
      gl.enable(gl.DEPTH_TEST);
      gl.depthFunc(strictOn ? gl.LESS : gl.LEQUAL);
      gl.depthMask(false);
      gl.enable(gl.BLEND);
      blendOn = true;
    };
    this._turnFrame(vp);
    const groups = this._semiGroups(byMesh, vp, mergedSet, overlays, overlayMeet);
    for (const [meshId, list] of byMesh) {
      const m = this.sceneMeshes.get(meshId);
      if (!m || m.indexCount === 0 || list.length === 0) continue;
      if (!m.semiRanges && !list.some((p) => p.forceSemi !== undefined)) continue;
      let staged = false;
      for (const p of list) {
        if (groups && mergedSet.has(p)) continue;
        if (p.forceSemi === undefined && !m.semiRanges) continue;
        if (!staged) {
          beginBlend();
          stageMesh(m);
          staged = true;
        }
        const model = stagePlacement(p, m);
        if (p.forceSemi !== undefined) {
          drawForced(p, m);
          continue;
        }
        const o = m.semiOrder;
        if (o && m.cpuPositions && m.cpuIndices) {
          /* The window blends every semi prim far to near by its primitive's
           * mean depth, whatever its mode (psx_blend::sort_blend_list); blended
           * a mode at a time, Genocidal Cannon's subtractive ground shadow
           * took its amount off the additive rings drawn first, where the
           * window subtracts it from the frame under them. */
          this._clipInto(semiMvp, vp, p, model);
          const off = this.psxMode ? null : semiPrimsOff(o.off || (o.off = new Uint8Array(o.seq.length)),
            o.prims, m.cpuIndices, m.cpuPositions, semiMvp, !curved);
          orderSemiPrims(o, m.cpuIndices, m.cpuPositions, semiMvp, m.primPlan, this._linkDraw(p, m), off);
          if (!o.order.length) continue;
          /* The tail rewritten in that order, one draw per change of mode. */
          const src = m.cpuIndices, out = o.sorted;
          let at = 0;
          for (let j = 0; j < o.order.length; j++) {
            const i = o.prims[o.order[j] * 3 + 2];
            out[at++] = src[i]; out[at++] = src[i + 1]; out[at++] = src[i + 2];
          }
          gl.bufferSubData(gl.ELEMENT_ARRAY_BUFFER, m.indexCount * 4, out, 0, at);
          for (let j = 0; j < o.order.length;) {
            const mode = o.prims[o.order[j] * 3];
            const first = j;
            for (j++; j < o.order.length && o.prims[o.order[j] * 3] === mode; j++);
            this._setSemiBlend(mode, this.locSemiMode);
            gl.drawElements(gl.TRIANGLES, (j - first) * 3, gl.UNSIGNED_INT, (m.indexCount + first * 3) * 4);
          }
          continue;
        }
        for (const r of m.semiRanges) {
          this._setSemiBlend(r.mode, this.locSemiMode);
          gl.drawElements(gl.TRIANGLES, r.count, gl.UNSIGNED_INT, r.start * 4);
        }
      }
    }
    /* The merged groups: one far-to-near order across each group's meshes,
     * as the window's one blend list has across its draws
     * (psx_blend::sort_blend_list). A batch's indices go past its mesh's
     * tail. In placement order instead, a subtractive shadow under another
     * mesh's additive glow drew over the glow or under it by which mesh
     * the page listed first. */
    const loose = overlays ? overlays.filter((o) => !o.grouped) : [];
    if (groups || loose.length) {
      beginBlend();
      /* The order as draws. An entry joins the last batch of its own
       * placement and mode when every batch after that one commutes with
       * it (two adds, two subtractions) or shares no pixel with it: drawn
       * there, nothing it had to follow comes after it. An entry that cannot
       * is a new batch. The scene-sorted screen primitives join one another
       * the same way, across the groups too: each run of them is a program
       * switch, and a frame's shadows mostly touch nothing of each other's. */
      const batches = [];
      this._heldDrawn = null;
      for (const group of groups || []) {
        const key = batches.length ? null : this._heldKey(group, vp);
        const held = key && (this._heldBatches(group, key) || this._turnBatches(group, key, vp));
        if (held) { batches.push(...held); continue; }
        /* The pooled entries are about to be listed anew over the held ones. */
        if (!key && group.some((it) => it.slot)) this._held = null;
        const { ids, n } = this._semiEntries(group, vp);
        const item = this._mergeItem, prim = this._mergePrim;
        for (let e = 0; e < n; e++) {
          if (ids[e] < POOL_LONE) {
            e = this._batchPooled(batches, group, ids, e, n) - 1;
            continue;
          }
          const lone = ids[e] - POOL_LONE;
          const it = group[item[lone]], k = prim[lone];
          const mode = it.overlay ? 0 : k < 0 ? (it.p.forceSemi & 3) : it.m.mergeOrder.prims[k * 3];
          const bit = semiModeBit(mode);
          /* The entry's rectangle: a batch it does not touch is no bar. */
          const r = it.overlay ? it.rect : it.prims.rects, ro = k < 0 ? 0 : k * 4;
          const x0 = r[ro], y0 = r[ro + 1], x1 = r[ro + 2], y1 = r[ro + 3];
          let at = -1;
          if (k >= 0 || it.overlay) {
            let tests = 0;
            for (let b = batches.length - 1; b >= 0; b--) {
              const c = batches[b];
              if (it.overlay ? c.overlays : (c.it === it && c.mode === mode && c.prims)) { at = b; break; }
              /* Two groups share no pixel that their order shows in. */
              if (c.group !== group && !c.overlays) continue;
              if (semiUnordered(it, bit, c.it, c.bit)) continue;
              this._batchBox(c);
              if (x0 > c.x1 || c.x0 > x1 || y0 > c.y1 || c.y0 > y1) continue;
              /* The batch's box meets the entry's; its prims decide, the
               * snapped triangles where there are some. A batch with no prim
               * list (a forced mesh's whole range) is a bar, and so is one
               * past the budget. */
              const held = c.spans ? c.count : (c.prims || c.overlays || '').length;
              if (!held) break;
              tests += held;
              if (tests > SEMI_BATCH_BUDGET || this._semiBatchMeets(it, k, x0, y0, x1, y1, c)) break;
            }
          }
          if (at < 0) {
            batches.push({ it, group, mode, bit, prims: k < 0 ? null : [k],
              overlays: it.overlay ? [it.overlay] : null, x0, y0, x1, y1 });
          } else {
            const c = batches[at];
            if (it.overlay) c.overlays.push(it.overlay);
            else c.prims.push(k);
            if (x0 < c.x0) c.x0 = x0;
            if (y0 < c.y0) c.y0 = y0;
            if (x1 > c.x1) c.x1 = x1;
            if (y1 > c.y1) c.y1 = y1;
          }
        }
        if (key) { this._holdBatches(group, batches); this._keepTurn(group, key, vp, batches); }
      }
      /* The ones that meet no blend at all go with any run there is. */
      if (loose.length) {
        const c = batches.find((b) => b.overlays);
        if (c) c.overlays.push(...loose);
        else drawOverlays(loose);
      }
      /* Every batch's indices, one run a mesh, so a mesh's go up in one write
       * however many batches its prims fall into. */
      const runs = new Map();
      this._uploadPoolIndices(batches);
      for (const c of batches) {
        if (!c.prims) continue;
        let run = runs.get(c.it.m);
        if (!run) { run = { need: 0, up: false }; runs.set(c.it.m, run); }
        c.at = run.need;
        run.need += c.prims.length * 3;
      }
      for (const [m, run] of runs) {
        const o = m.mergeOrder;
        if (!o.sorted || o.sorted.length < run.need) o.sorted = new Uint32Array(Math.max(run.need, o.seq.length * 3));
      }
      for (const c of batches) {
        if (!c.prims) continue;
        const src = c.it.m.cpuIndices, o = c.it.m.mergeOrder, out = o.sorted;
        let at = c.at;
        for (const k of c.prims) {
          const i = o.prims[k * 3 + 2];
          out[at++] = src[i]; out[at++] = src[i + 1]; out[at++] = src[i + 2];
        }
      }
      /* The pooled state the last draw staged; null after any other draw. */
      let pooled = null;
      const endPooled = () => {
        if (pooled) gl.uniform1i(this.locInstanced, 0);
        pooled = null;
      };
      for (const c of batches) {
        if (!c.spans) endPooled();
        if (c.overlays) {
          drawOverlays(c.overlays);
          continue;
        }
        if (c.spans) {
          /* The state every pooled placement of the batch shares, from one
           * of them; its vertices carry the rest. */
          const { own } = c;
          if (own !== pooled) {
            stagePlacement(own.p, own.m);
            stageMesh(own.m);
            gl.bindVertexArray(this._pool.vao);
            if (!pooled) gl.uniform1i(this.locInstanced, 2);
            pooled = own;
          }
          this._setSemiBlend(c.mode, this.locSemiMode);
          gl.drawElements(gl.TRIANGLES, c.count * 3, gl.UNSIGNED_INT, c.at * 4);
          continue;
        }
        const it = c.it;
        stageMesh(it.m);
        stagePlacement(it.p, it.m);
        if (!c.prims) {
          drawForced(it.p, it.m);
          continue;
        }
        const run = runs.get(it.m);
        const room = this._mergeRoom(it.m, run.need);
        if (!run.up) {
          run.up = true;
          gl.bufferSubData(gl.ELEMENT_ARRAY_BUFFER, room * 4, it.m.mergeOrder.sorted, 0, run.need);
        }
        this._setSemiBlend(c.mode, this.locSemiMode);
        gl.drawElements(gl.TRIANGLES, c.prims.length * 3, gl.UNSIGNED_INT, (room + c.at) * 4);
      }
      endPooled();
    }
    if (cueOn !== undefined && cueOn !== this.cueParams) {
      this._setCue(this.cueParams);
      cueOn = this.cueParams;
    }
    if (blendOn) {
      gl.disable(gl.BLEND);
      gl.depthMask(true);
      gl.blendEquation(gl.FUNC_ADD);
      gl.uniform1i(this.locSemiPass, 0);
    }
    if (strictOn) gl.depthFunc(gl.LEQUAL);
    if (blendFar) gl.uniform1i(this.locFarSlice, 0);
    this._stageNearBase(false);
    stageFxLink(null);
    if (depthLift) depthLift = this._stageDepthLift(null, depthLift);
    if (eclipOn) this._setEffectClip(null, true);
    if (hazeOn) this._setHazeDraw(0);
    this._setPlacementNclip(undefined, nclipOn);
    if (this.locPrimMeanDepth) gl.uniform1f(this.locPrimMeanDepth, 0);
    gl.bindVertexArray(null);
    flipEnd(flipped);
    /* Enhanced lighting's halos + light shafts over the finished scene. */
    this._drawGlow(vp);
    /* The frame's view-projection, for overlay passes drawn after this
     * one into the same depth buffer (the world overview's Mist). */
    this.lastVp = vp;
  }

  /* This frame's SSAO packet and the band its pre-pass draws past each side of
   * the picture, `{ frame, full, guard }`; null unless the page installed
   * `ssaoFrame` and it returns a packet. Sets `cullReach`, what every cull of
   * the frame keeps to: null for the picture alone. */
  _stageSsao(vp, w, h) {
    this.cullReach = null;
    if (!this.ssaoFrame || this._ssaoBroken || !this.locGbuf) return null;
    if (typeof window.LegaiaSsaoPass !== 'function' || !(w > 0 && h > 0)) return null;
    let frame = null;
    try { frame = this.ssaoFrame(vp); } catch (e) { frame = null; }
    if (!frame || frame.length < 24) return null;
    if (!(frame instanceof Float32Array)) frame = Float32Array.from(frame);
    /* The packet's last word: `0` fills the G-buffer alone (temporal AA's
     * motion source while SSAO itself is off), which needs no band. */
    const full = frame.length < 25 || frame[24] > 0.5;
    /* Nor does a camera that stands still, whose motion is zero without it. */
    if (!full && this.lastTaa && this.lastTaa[5] < 0.5) return null;
    const guard = full ? window.LegaiaSsaoPass.guardPx(frame, h) : 0;
    if (guard > 0) this.cullReach = [1 + 2 * guard / w, 1 + 2 * guard / h];
    return { frame, full, guard };
  }

  /* The SSAO pre-pass and resolve inside renderAssembled, on `_stageSsao`'s
   * answer. A driver that cannot build the pass turns it off for the session. */
  _drawSsao(ssao, w, h, drawOpaque, flipped) {
    const { frame, full, guard } = ssao;
    const gl = this.gl;
    /* A WebXR session draws each eye into its own framebuffer and viewport;
     * the pass stays out of VR (an eye's G-buffer would need the eye's
     * viewport). */
    const outFbo = gl.getParameter(gl.FRAMEBUFFER_BINDING);
    if (outFbo !== null) return;
    try {
      if (!this._ssaoPass) this._ssaoPass = new window.LegaiaSsaoPass(gl);
      const pass = this._ssaoPass;
      if (pass.beginPrepass(w, h, guard, this.canvas.height)) {
        /* (Re)creating the pass's targets binds them on the active unit: a
         * pre-pass drawn over one samples a colour target through `u_vram`,
         * and every draw of that frame fails with a sampler-type mismatch. */
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, this.tex);
        gl.uniform1i(this.locGbuf, 1);
        gl.uniform4f(this.locGbufK, frame[0], frame[1], frame[2], 0);
        gl.uniform4f(this.locGbufView, 0, 0, w, h);
        gl.uniform1i(this.locGbufGuard, guard);
        if (flipped && this.locFlipY) gl.uniform1i(this.locFlipY, 1);
        drawOpaque();
        if (flipped && this.locFlipY) gl.uniform1i(this.locFlipY, 0);
        gl.uniform1i(this.locGbuf, 0);
        gl.uniform1i(this.locGbufGuard, 0);
        gl.bindVertexArray(null);
        if (full) {
          pass.resolve(frame, outFbo, !!this.ssaoDebug, !!flipped && !!this.locFlipY);
        }
        this.lastGbuf = pass.targets.gbuf;
        this.lastGbufGuard = guard;
      }
    } catch (e) {
      this._ssaoBroken = true;
      try { console.warn('ssao pass disabled:', e); } catch (_) { /* no console */ }
      /* The host says so to the player (`PlayView._passUnavailable`). */
      if (typeof this.onPassUnavailable === 'function') {
        try { this.onPassUnavailable('ssao'); } catch (_) { /* no host */ }
      }
    }
    /* Hand the frame back to the scene pass exactly as it left it. */
    gl.bindFramebuffer(gl.FRAMEBUFFER, outFbo);
    gl.viewport(0, 0, w, h);
    gl.clearColor(this.clearColor[0], this.clearColor[1], this.clearColor[2], this.clearColor[3]);
    gl.useProgram(this.program);
    if (this.locFlipY) gl.uniform1i(this.locFlipY, 0);
    gl.uniform1i(this.locGbuf, 0);
    gl.uniform1i(this.locGbufGuard, 0);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    gl.depthMask(true);
    gl.disable(gl.BLEND);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.tex);
  }

  /* Whether a sphere in the draw frame can touch no pixel and no shadow this
   * frame: past the picture (and the last frame's `cullReach`) by the sides `renderAssembled` culls on, and out of reach
   * of every light's frustum. False under PSX mode, whose vertex stage can bring
   * a far corner back on screen. */
  sphereUnseen(vp, x, y, z, r) {
    if (this.psxMode) return false;
    const wc = vp[3] * x + vp[7] * y + vp[11] * z + vp[15];
    const slack = Math.abs(wc) * 1e-3 + 1e-3;
    const xOnly = this.overworldCurve > 0 || this.overworldCurveBias !== 0;
    let off = false;
    for (let axis = 0; axis < (xOnly ? 1 : 2) && !off; axis++) {
      const pc = vp[axis] * x + vp[axis + 4] * y + vp[axis + 8] * z + vp[axis + 12];
      const k = this.cullReach ? this.cullReach[axis] : 1;
      for (let sign = 1; sign >= -1; sign -= 2) {
        const reach = r * Math.hypot(k * vp[3] + sign * vp[axis], k * vp[7] + sign * vp[axis + 4],
          k * vp[11] + sign * vp[axis + 8]);
        if (k * wc + sign * pc + reach < -slack) off = true;
      }
    }
    if (!off) return false;
    const f = this.lightFrame;
    if (!this.dynLighting || !this.dynShadows || !f || !this.shadowProgram) return true;
    const g = 1 / Math.tan(SHADOW_FOV / 2);
    for (let li = 0; li < f.count; li++) {
      const lr = f.pr[li * 4 + 3];
      const lfar = Math.max(lr, Math.max(lr * SHADOW_NEAR_FRAC, SHADOW_NEAR_MIN) * 2);
      const side = lfar / g + r;
      if (Math.abs(x - f.pr[li * 4]) <= side && Math.abs(z - f.pr[li * 4 + 2]) <= side
          && y - r <= f.pr[li * 4 + 1] && y + r >= f.pr[li * 4 + 1] - lfar) return false;
    }
    return true;
  }

  /* The instanced run of the opaque pass that starts at `list[i]`: the
   * placements from it on, in list order, that stage the same uniforms but
   * their model and their depth-cue word (`_runKey`), each model affine.
   * Instancing changes no pixel: the instances draw in order inside the one
   * draw, so a depth tie goes the way it went placement by placement, and
   * each instance's model and cue word reach the shader as the uniforms
   * did. The cue's far colour stays one uniform for the run: the cued
   * instances share it, and an uncued one has IR0 0, which takes nothing
   * from it. Fills the instance words and returns `{ count, far }` for two
   * or more placements, else null (the placement draws on its own). */
  _instanceRun(list, i, m, vp, model, cue) {
    if (!this.locInstM || i + 1 >= list.length) return null;
    const p = list[i];
    const key = this._runKey(p);
    if (key === null || !affineModel(model)) return null;
    const curve = this.overworldCurve;
    let far = null;
    let words = this._instWords || (this._instWords = new Float32Array(16 * 64));
    /* Under a GTE draw camera, each instance's whole-register matrix
     * (`play_gte_draw_matrix`, the call a lone draw makes) and whether it has
     * one: 20 words an instance, the rows of `u_gte_inst`. */
    const gte = this.gteDrawMatrix && this.locGteInst ? this.gteDrawMatrix : null;
    let gteWords = this._gteInstWords || (this._gteInstWords = new Float32Array(20 * 64));
    let n = 0;
    for (let j = i; j < list.length; j++) {
      if (gte && n >= GTE_INST_MAX) break;
      const q = list[j];
      let qModel = model, qCue = cue;
      if (j > i) {
        if (this._runKey(q) !== key) break;
        qModel = this._placementModel(q, m);
        if (!affineModel(qModel)) break;
        qCue = this._placementCue(vp, qModel, q);
      }
      const on = !!(qCue && qCue.far && qCue.maxIr0 > 0);
      if (on) {
        if (far && (far[0] !== qCue.far[0] || far[1] !== qCue.far[1] || far[2] !== qCue.far[2])) break;
        far = qCue.far;
      }
      if ((n + 1) * 16 > words.length) {
        const grown = new Float32Array(words.length * 2);
        grown.set(words);
        words = this._instWords = grown;
      }
      const o = n * 16;
      words[o] = qModel[0]; words[o + 1] = qModel[1]; words[o + 2] = qModel[2];
      words[o + 4] = qModel[4]; words[o + 5] = qModel[5]; words[o + 6] = qModel[6];
      words[o + 8] = qModel[8]; words[o + 9] = qModel[9]; words[o + 10] = qModel[10];
      words[o + 12] = qModel[12]; words[o + 13] = qModel[13]; words[o + 14] = qModel[14];
      words[o + 3] = on ? qCue.nearZ : 0;
      words[o + 7] = on ? qCue.farZ : 0;
      words[o + 11] = on ? qCue.maxIr0 : 0;
      /* Above the cue's mode (0..2), four times the instance's link word
       * (`_meanWord` over LINK_WORD_STRIDE: one more than its link base, 0
       * off a frame drawn by entry); the stage takes it in place of the
       * high part of u_prim_mean_depth, whose order bits the run shares. */
      words[o + 15] = (on ? (qCue.noRamp ? 2 : 1) : 0) + 4 * Math.floor(this._meanWord(q) / 64);
      if (gte) {
        if ((n + 1) * 20 > gteWords.length) {
          const grown = new Float32Array(gteWords.length * 2);
          grown.set(gteWords);
          gteWords = this._gteInstWords = grown;
        }
        let r = null;
        try { r = gte(mulMat4(vp, qModel), !!q.gteCell); } catch (_) { r = null; }
        const g = n * 20;
        if (r && r.length === 16) {
          gteWords.set(r, g);
          gteWords[g + 16] = 1;
        } else {
          gteWords.fill(0, g, g + 20);
        }
      }
      n++;
    }
    return n >= 2 ? { count: n, far, gte: !!gte } : null;
  }

  /* A placement's depth-cue record: its own (`p.cue`, an overworld
   * decoration's sweep cue), else the frame's (`cueParams`), with the raised
   * low bit of the weight in PSX mode (`p.cueRaised`, `_stageCueWords`). The
   * twin of engine-render's scene staging: a draw with no cue of its own on a
   * frame with none, or an own cue of weight 0, takes weight 1 toward
   * 0x808080 (RAISED_CUE, no ramp); an own constant weight takes its low bit
   * raised; a ramp keeps its own. */
  _placementCue(vp, model, p) {
    let own = p.cue || (p.decoCue && this._decoCue(vp, model, p)) || null;
    const raised = p.cueRaised && this.psxMode;
    if (!raised) return own || this.cueParams;
    const on = (c) => !!(c && c.far && c.maxIr0 > 0);
    /* The prologue's palette law holds the frame's own ramp inert. */
    const ramp = on(this.cueParams) && !(this.paletteParams && this.paletteParams.on);
    if (!own) return ramp ? this.cueParams : RAISED_CUE;
    if (!on(own)) return RAISED_CUE;
    if (own.nearZ < 0 && own.farZ === 0) {
      const w = (Math.round(own.maxIr0 * 4096) | 1) / 4096;
      if (w !== own.maxIr0) {
        if (p._raisedFrom !== own) {
          p._raisedFrom = own;
          p._raisedCue = Object.assign({}, own, { maxIr0: w });
        }
        own = p._raisedCue;
      }
    }
    return own;
  }

  /* An overworld decoration's cue: in PSX mode under the GTE camera off its
   * cell's whole registers (`decoCueExact`, the engine's
   * decoration_draw_cue_exact, its low bit raised for a flagged record), else
   * off the f32 origin depth (overworldDecorationCue). */
  _decoCue(vp, model, p) {
    if (!(this.overworldCurve > 0)) return null;
    let c;
    const exact = this.psxMode && this.gteDrawMatrix && this.decoCueExact ? this.decoCueExact : null;
    let ir0 = -1;
    if (exact) {
      try { ir0 = exact(mulMat4(vp, model), !!p.cueFlagged); } catch (_) { ir0 = -1; }
    }
    if (ir0 >= 0) {
      const far = 0xD0 / 255;
      c = ir0 > 0 ? { far: [far, far, far], nearZ: -1, farZ: 0, maxIr0: ir0 / 4096 } : null;
    } else {
      c = overworldDecorationCue(vp, model, this.overworldCurve);
    }
    return c;
  }

  /* Whether this renderer draws a merged field-FX part run (u_gte_draw 3):
   * the vertex stage reads each part's registers and model off u_gte_inst.
   * Not under the dynamic light, whose normals and shadow casters take one
   * model a placement. */
  canMergeFxParts() {
    return !!(this.locGteInst && this.gteInstTex && this.locPartVerts && this.locGteDraw && !this.dynLighting);
  }

  /* A merged part run's mesh (uploadSceneMesh, the parts' own streams back to
   * back) takes `world`, the same corners through each part's model, as its
   * CPU copy: every CPU reader (the off-screen cull, the blend pass's order
   * and its cross-mesh merge, the link count) then reads the run through
   * the placement's identity model. The GPU keeps each part's own corners,
   * which the vertex stage takes through that part's registers. `true` when
   * the run's blends commute among themselves (semiCommute), so its parts'
   * order within the one draw cannot show; `false` leaves the caller to
   * draw the parts on their own. */
  setFxPartRunWorld(meshId, world) {
    const m = this.sceneMeshes.get(meshId);
    if (!m) return false;
    m.cpuPositions = world;
    m.aabb = computeAabb(world);
    return !m.semiBits || semiCommute(m.semiBits, m.semiBits);
  }

  /* A placement's clip matrix into `out`: `vp * model`, or the ready one it
   * carries (`clip`, the camera's projection alone over eye-space corners),
   * which holds for the camera the page staged (`cam.vp`) and no other: a
   * jittered or per-eye one takes the model. */
  _clipInto(out, vp, p, model) {
    if (this._ownVp && p.clip) out.set(p.clip);
    else mulMat4Into(out, vp, model);
    return out;
  }

  /* A placement's GTE draw words: a merged part run's rows (`partModels`,
   * 16 words a part, `partVerts` vertices a part) up as u_gte_inst, each
   * part's whole-register matrix (`play_gte_draw_matrix`, the call a lone
   * part made) and its model; any other placement's lone matrix. */
  _stagePlacementGte(vp, p, model) {
    if (!p.partModels) {
      this._stageGteDraw(vp, model, p.gteCell, this._ownVp && p.clip);
      return;
    }
    const gl = this.gl;
    const count = (p.partModels.length / 16) | 0;
    let words = p._partWords;
    if (!words || p._partVp !== vp) {
      words = p._partWords = new Float32Array(count * 36);
      p._partVp = vp;
      const gte = this.gteDrawMatrix;
      for (let j = 0; j < count; j++) {
        const pm = p.partModels.subarray(j * 16, j * 16 + 16);
        let r = null;
        if (gte && vp) {
          try { r = gte(mulMat4(vp, pm), false); } catch (_) { r = null; }
        }
        const o = j * 36;
        if (r && r.length === 16) {
          words.set(r, o);
          words[o + 16] = 1;
        }
        words.set(pm, o + 20);
      }
    }
    gl.activeTexture(gl.TEXTURE0 + GTE_INST_TEX_UNIT);
    gl.bindTexture(gl.TEXTURE_2D, this.gteInstTex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, 9, count, 0, gl.RGBA, gl.FLOAT, words);
    gl.activeTexture(gl.TEXTURE0);
    gl.uniform1i(this.locPartVerts, p.partVerts | 0);
    gl.uniform1i(this.locGteDraw, 3);
    /* Neither on nor off: the next lone draw stages its own word. */
    this._gteDrawOn = null;
  }

  /* Whether the draw's actor links ten buckets nearer (`u_near_base`,
   * prim_near_reject::NEAR_BASE_OTZ); set only where it changes. */
  _stageNearBase(on) {
    const want = on ? 1 : 0;
    if (!this.locNearBase || want === (this._nearBaseOn || 0)) return;
    this.gl.uniform1i(this.locNearBase, want);
    this._nearBaseOn = want;
  }

  /* Everything the opaque pass stages per placement but its model and cue
   * word, as one string; null for a placement that never joins a run (a
   * lifted draw, a haze decoration, an object-effect clip each stage a
   * uniform of their own). */
  _runKey(p) {
    if (p.lift || p.hazeDeco || p.effectClip || p.model) return null;
    const occl = p.noOccl ? 0 : p.occlSolid ? 2 : p.occlBody ? 3 : 1;
    const nclip = (p.nclip === undefined || p.nclip === null) ? this.nclipCull : (p.nclip | 0);
    /* The order word, not `_meanWord`: a frame drawn by entry gives each
     * placement a link base of its own, which an instance carries in its
     * cue word's w lane (`_instanceRun`), so the run still forms. */
    return occl + ',' + nclip + ',' + (Number(p.meanDepth) || 0) + ','
      + (p.forceSemi !== undefined ? 1 : 0) + ',' + (p.farBucket ? 1 : 0)
      + ',' + (p.nearBase ? 1 : 0);
  }

  /* The depth cue's far colour for an instanced run (`_instanceRun`), kept in
   * step with `_setCue`'s record of what the program holds. */
  _stageCueFar(far) {
    if (!this.locCueFar) return;
    const s = this._cueStaged || (this._cueStaged = [NaN, NaN, NaN, NaN, NaN, NaN, NaN]);
    const r = far ? far[0] : 0, g = far ? far[1] : 0, b = far ? far[2] : 0;
    if (r !== s[3] || g !== s[4] || b !== s[5]) {
      this.gl.uniform3f(this.locCueFar, r, g, b);
      s[3] = r; s[4] = g; s[5] = b;
    }
  }

  /* One instanced draw of `count` placements of mesh `m`, from the words
   * `_instanceRun` filled. The instance arrays are enabled for the draw
   * alone: every other draw reads u_model and u_cue. */
  _drawInstanceRun(m, count, gte) {
    const gl = this.gl;
    if (gte) {
      /* The run's whole-register matrices (`_instanceRun`) up as
       * `u_gte_inst`, and the stage told to read them (u_gte_draw 2). */
      gl.activeTexture(gl.TEXTURE0 + GTE_INST_TEX_UNIT);
      gl.bindTexture(gl.TEXTURE_2D, this.gteInstTex);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, 5, count, 0, gl.RGBA, gl.FLOAT, this._gteInstWords.subarray(0, count * 20));
      gl.activeTexture(gl.TEXTURE0);
      gl.uniform1i(this.locGteDraw, 2);
      this._gteDrawOn = true;
    }
    if (!this._instBuf) this._instBuf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, this._instBuf);
    gl.bufferData(gl.ARRAY_BUFFER, this._instWords.subarray(0, count * 16), gl.STREAM_DRAW);
    /* The instance arrays are the mesh's VAO state: pointed at the run
     * buffer once, they stay enabled at divisor 1. A plain draw of the mesh
     * reads its first instance's words and ignores them (u_instanced 0); the
     * buffer always holds two instances or more, since a run is two
     * placements at least. */
    if (m.instVao !== m.vao) {
      const locs = this.locInstM;
      for (let k = 0; k < 4; k++) {
        gl.enableVertexAttribArray(locs[k]);
        gl.vertexAttribPointer(locs[k], 4, gl.FLOAT, false, 64, k * 16);
        gl.vertexAttribDivisor(locs[k], 1);
      }
      m.instVao = m.vao;
    }
    gl.uniform1i(this.locInstanced, 1);
    gl.drawElementsInstanced(gl.TRIANGLES, m.indexCount, gl.UNSIGNED_INT, 0, count);
    gl.uniform1i(this.locInstanced, 0);
    if (gte) {
      gl.uniform1i(this.locGteDraw, 0);
      this._gteDrawOn = false;
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, null);
  }

  /* Model matrix for one renderAssembled placement (shared by the opaque
   * and blend passes so both draw at identical transforms). */
  /* A coplanar-lifted static draw (`p.lift`, play-view-scene-build.js):
   * drawn where it stands, the lift taken out of its translation, in PSX
   * mode as on a clean frame. Every other draw keeps the model as given. */
  _liftedModel(p, model) {
    if (!p.lift || p.psxPlaced) return model;
    const out = this._liftScratch || (this._liftScratch = new Float32Array(16));
    out.set(model);
    out[12] -= p.lift[0];
    out[13] -= p.lift[1];
    out[14] -= p.lift[2];
    return out;
  }

  /* The lift in depth (`u_depth_lift`, the twin of engine-scene's
   * coplanar_draws::depth_lifted_camera): the draw tests depth as if it
   * stood that many world units nearer at its origin's depth. Zero on an
   * unlifted draw and for `p = null` (the pass's reset). Returns what is
   * staged now. */
  _stageDepthLift(p, cur) {
    /* A frame drawn by entry (_linkTotal) takes no depth lift: the link order
     * settles two coplanar draws there, as on the console, and a pulled decal
     * one entry behind a ground cell would come out in front of it (the
     * native window's FieldDrawLifts::depth_draw). */
    const want = (p && p.lift && !p.psxPlaced && !this._linkTotal) ? (p.liftDepth || 0) : 0;
    if (want !== cur && this.locDepthLift) this.gl.uniform1f(this.locDepthLift, want);
    return want;
  }

  _placementModel(p, m) {
    /* A PSX-mode posed prop whose corners the engine placed where the GTE
     * puts them, in raw world space (`field_prop_exact_positions`): the frame
     * flip alone, and no coplanar lift, as the native window draws its placed
     * props through the camera alone. */
    if (p.psxPlaced) return PSX_PLACED_MODEL;
    /* Engine-composed override: the battle FX layer hands whole model
     * matrices through (billboards ride an identity, FX parts ride the
     * native T*Ry*Rx*Rz*flip composition with the retail 4x world scale
     * already folded in), so no JS-side transform model exists to drift. */
    if (p.model) return p.model;
    const scale = (p.scale != null) ? p.scale : MESH_SCALE;
    const rotY = p.rotY || 0;
    const aabb = m.aabb;
    /* A frame asks for a placement's model once per pass and per light, and a
     * static placement's never moves: the last answer stands while its inputs
     * do. */
    const c = p._modelMemo;
    /* Only a centroid anchor reads the box, and a posed mesh's box is new with
     * every pose. */
    const memoBox = p.anchor === 'centroid' ? aabb : null;
    if (c && c.x === p.x && c.y === p.y && c.z === p.z && c.rotY === rotY && c.scale === scale
        && c.anchor === p.anchor && c.aabb === memoBox) {
      return c.model;
    }
    let model;
    if ((p.anchor === 'centroid') && aabb) {
      model = placementModelCentered(p.x, p.z, rotY, scale, aabb);
    } else if (p.y != null) {
      /* Walk-frame landmarks carry a world Y (floor-LUT height) so they
       * sit on the continent heightfield instead of the y=0 plane. */
      model = placementModelScaledY(p.x, p.y, p.z, rotY, scale);
    } else {
      model = placementModelScaled(p.x, p.z, rotY, scale);
    }
    p._modelMemo = { x: p.x, y: p.y, z: p.z, rotY, scale, anchor: p.anchor, aabb: memoBox, model };
    return model;
  }
});
