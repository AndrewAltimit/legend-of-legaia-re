/* webgl-tmd-blend-pool.js - the blend pass's pooled draws and its key sort.
 *
 * Part of the TmdRenderer class (webgl-tmd.js). The blend pass draws the
 * semi-transparent prims of every overlapping placement in one far-to-near
 * order (`_semiGroups`, `_orderSemiGroup`). Neighbouring placements' prims
 * alternate in that order, and one draw reaches one mesh's buffers, so a pack
 * map with blended ground layers over every tile cost a draw for each run of
 * a few prims: tens of thousands a frame.
 *
 * The pool is one vertex buffer set that holds the blended vertices of all
 * the placements that stand still, copied on the GPU from their own meshes'
 * buffers. One index list then runs over all of them in the frame's order,
 * and one draw takes it whole. A vertex carries its placement's translation
 * and depth lift (`a_inst_m3`, u_instanced 2); the rest of the placement's
 * state must be equal across a draw (`_poolState`).
 *
 * Clean frames only. A PSX-mode frame links by entry and snaps, and keeps
 * its own draws. A placement the pool does not take draws from its own mesh,
 * in its place in the order.
 *
 * Classic script. Requires webgl-tmd-assembled-scene.js first. */

/* The streams of a pooled vertex: bytes, and the mesh record's buffer. */
const POOL_STREAMS = [
  ['pos', 12, 'posBuf'], ['ct', 8, 'ctBuf'], ['flat', 4, 'flatBuf'], ['prim', 52, 'primRefBuf'], ['norm', 12, 'normBuf'],
];
/* The most vertices the pool holds (104 bytes each): past it a placement
 * keeps its own draws. */
const POOL_MAX_VERTS = 1200000;
/* Vertices no blended prim uses that a copy takes along to stay one copy. */
const POOL_COPY_GAP = 48;
/* Keys below this sort by digits; a frame with a larger one compares. */
const POOL_KEY_BITS = 11;
const POOL_KEY_END = 1 << (2 * POOL_KEY_BITS);

/* What the pool needs of a mesh, worked out once per upload: the vertices its
 * blended prims use as copies `[from, to, count]`, each prim's three indices
 * into the copied vertices. */
function blendPoolPlan(prims, indices, vertexCount) {
  const n = prims.length / 3;
  const at = new Int32Array(vertexCount).fill(-1);
  for (let k = 0; k < n; k++) {
    const i = prims[k * 3 + 2];
    at[indices[i]] = 0; at[indices[i + 1]] = 0; at[indices[i + 2]] = 0;
  }
  const copies = [];
  let verts = 0;
  for (let v = 0; v < vertexCount;) {
    if (at[v] < 0) { v++; continue; }
    let last = v;
    for (let u = v + 1; u < vertexCount && u - last <= POOL_COPY_GAP; u++) if (at[u] >= 0) last = u;
    copies.push([v, verts, last - v + 1]);
    for (let u = v; u <= last; u++) at[u] = verts++;
    v = last + 1;
  }
  const tri = new Uint32Array(n * 3);
  for (let k = 0; k < n; k++) {
    const i = prims[k * 3 + 2];
    tri[k * 3] = at[indices[i]]; tri[k * 3 + 1] = at[indices[i + 1]]; tri[k * 3 + 2] = at[indices[i + 2]];
  }
  return { copies, verts, tri };
}

/* Each semi prim's corners as `semiPrimKey` picks them, laid out for one
 * pass: twelve floats a prim, and whether the fourth corner counts. */
function semiCorners(prims, indices, positions, plan) {
  const n = prims.length / 3;
  const xyz = new Float32Array(n * 12);
  const quad = new Uint8Array(n);
  const planned = plan && plan.length * 3 === positions.length * 5;
  for (let k = 0; k < n; k++) {
    const i = prims[k * 3 + 2];
    const v = [indices[i], indices[i + 1], indices[i + 2]];
    const r = v[0] * 5;
    if (planned && plan[r + 4] === 4) {
      const c = [plan[r], plan[r + 1], plan[r + 2], plan[r + 3]];
      if (c.includes(v[0]) && c.includes(v[1]) && c.includes(v[2])) { v.splice(0, 3, ...c); quad[k] = 1; }
    }
    for (let c = 0; c < v.length; c++) {
      const o = v[c] * 3;
      xyz[k * 12 + c * 3] = positions[o];
      xyz[k * 12 + c * 3 + 1] = positions[o + 1];
      xyz[k * 12 + c * 3 + 2] = positions[o + 2];
    }
  }
  return { xyz, quad };
}

/* `semiPrimKey` snapped (`snapDepthKey`) for every prim of `corners` into
 * `out`: the same f32 steps. A key is never negative, so the snap is a
 * plain round. */
function semiKeys(out, corners, mvp) {
  const { xyz, quad } = corners;
  const f = Math.fround;
  const mx = f(mvp[3]), my = f(mvp[7]), mz = f(mvp[11]), mw = f(mvp[15]);
  for (let k = 0, o = 0; k < quad.length; k++, o += 12) {
    let a = f(f(f(f(mx * xyz[o]) + f(my * xyz[o + 1])) + f(mz * xyz[o + 2])) + mw);
    let b = f(f(f(f(mx * xyz[o + 3]) + f(my * xyz[o + 4])) + f(mz * xyz[o + 5])) + mw);
    let c = f(f(f(f(mx * xyz[o + 6]) + f(my * xyz[o + 7])) + f(mz * xyz[o + 8])) + mw);
    if (!(a > 0)) a = 0;
    if (!(b > 0)) b = 0;
    if (!(c > 0)) c = 0;
    let sum = f(f(a + b) + c);
    if (quad[k] === 0) {
      sum = f(sum / 3);
    } else {
      let d = f(f(f(f(mx * xyz[o + 9]) + f(my * xyz[o + 10])) + f(mz * xyz[o + 11])) + mw);
      if (!(d > 0)) d = 0;
      sum = f(f(sum + d) / 4);
    }
    out[k] = Math.round(sum);
  }
}

/* Sort `n` entries by `key` (whole, 0 up to POOL_KEY_END), largest first,
 * entries of one key in the order they stand in: two digit passes. `tmp` and
 * `count` are scratch. Leaves the entry numbers in `order`. */
function sortKeysDescending(order, key, n, tmp, count) {
  const mask = (1 << POOL_KEY_BITS) - 1;
  for (let pass = 0; pass < 2; pass++) {
    const shift = pass * POOL_KEY_BITS;
    count.fill(0);
    for (let e = 0; e < n; e++) count[(key[e] >>> shift) & mask]++;
    for (let d = mask, sum = 0; d >= 0; d--) { const c = count[d]; count[d] = sum; sum += c; }
    if (pass === 0) for (let e = 0; e < n; e++) tmp[count[key[e] & mask]++] = e;
    else for (let e = 0; e < n; e++) { const x = tmp[e]; order[count[(key[x] >>> shift) & mask]++] = x; }
  }
}

window.LegaiaUtil.installMethods(TmdRenderer, class {
  /* A mark no two uploads of a scene mesh share: the pool's copy of a mesh
   * stands while the mesh carries the mark it was made under. */
  _markStreams(m) {
    m.streamMark = this._streamMarks = (this._streamMarks || 0) + 1;
    m.poolPlan = null;
    m.semiCorners = null;
  }

  /* Whether this frame's blends may draw from the pool. */
  _poolOn() {
    return !this.psxMode && !this._linkTotal && !this.gteDrawMatrix && !!this.locInstM
      && !(this.overworldCurve > 0) && !this.overworldCurveBias && !this.blendPoolOff;
  }

  /* The uniforms a pooled draw stages for `p`, as one string; null for a
   * placement with state the pool's vertices do not carry. */
  _poolState(p, m, model) {
    if (p.forceSemi !== undefined || p.strictDepth || p.hazeDeco || p.effectClip || p.model || p.psxPlaced
      || p.cue || p.decoCue || p.farLayer !== undefined || p.nearBase || p.stageFx || p.partModels) return null;
    if (!m.hasFlat || m.cpuNormals || !m.hasPrimRefs || m.lastPositions || !m.streamMark || !affineModel(model)) return null;
    if (this.dynLighting && this.locNormal >= 0 && (m.normalsDirty || !m.normBuf)) return null;
    const occl = p.noOccl ? 0 : p.occlSolid ? 2 : p.occlBody ? 3 : 1;
    let s = p._poolStateMemo;
    if (!s || s.model !== model || s.occl !== occl || s.nclip !== p.nclip || s.mean !== p.meanDepth) {
      s = p._poolStateMemo = {
        model, occl, nclip: p.nclip, mean: p.meanDepth,
        key: [occl, p.nclip, Number(p.meanDepth) || 0, ...model.subarray(0, 12)].join(),
      };
    }
    return s.key;
  }

  /* Seat this frame's blend `items` (`_semiGroups`) in the pool: each it
   * takes gets its `slot`, whose `own` names the draw state it shares. */
  _poolItems(items) {
    const lit = this.dynLighting && this.locNormal >= 0;
    if (this._pool && this._pool.lit !== lit) this._dropPool();
    const pool = this._pool || (this._pool = {
      lit, vao: null, buf: {}, cap: 0, verts: 0, prims: 0, frame: 0,
      slots: [], byMark: new Map(), owns: new Map(), tri: new Uint32Array(0), slotOf: new Uint32Array(0),
    });
    pool.frame++;
    /* A placement keeps the seat it had; one new to the frame (every one,
     * after a map is built again) takes a free seat of its mesh. */
    const loose = [];
    for (const it of items) {
      if (it.overlay || it.forced) continue;
      const state = this._poolState(it.p, it.m, this._placementModel(it.p, it.m));
      if (state === null) continue;
      const slot = it.p._poolSlot;
      if (slot && slot.pool === pool && slot.mark === it.m.streamMark && slot.frame !== pool.frame) {
        this._seatSlot(pool, slot, it, state);
      } else {
        loose.push([it, state]);
      }
    }
    const wanted = [];
    let need = 0;
    for (const [it, state] of loose) {
      const slot = (pool.byMark.get(it.m.streamMark) || []).find((s) => s.frame !== pool.frame);
      if (slot) { this._seatSlot(pool, slot, it, state); continue; }
      const plan = it.m.poolPlan || (it.m.poolPlan = blendPoolPlan(it.m.semiTail.prims, it.m.cpuIndices, it.m.vertexCount));
      need += plan.verts;
      wanted.push([it, state]);
    }
    if (!wanted.length) return;
    if (pool.verts + need > pool.cap && !(pool.full && need > pool.cap - pool.verts && pool.fullOf === this.sceneMeshes)) {
      this._repackPool(pool, need);
    }
    for (const [it, state] of wanted) {
      const { poolPlan } = it.m;
      if (pool.verts + poolPlan.verts > pool.cap) continue;
      const slot = { pool, mark: it.m.streamMark, plan: poolPlan, base: 0, first: 0, own: null, it: null, frame: 0, at: new Float32Array(4) };
      this._fillSlot(pool, slot, it.m);
      this._seatSlot(pool, slot, it, state);
    }
  }

  /* New buffers with room for `need` more vertices. The seats whose mesh is
   * still in the scene move over, copied from the meshes again; the rest,
   * of meshes an edit replaced, go. */
  _repackPool(pool, need) {
    const marks = new Map();
    for (const m of this.sceneMeshes.values()) if (m.streamMark) marks.set(m.streamMark, m);
    let kept = pool.slots.filter((s) => marks.has(s.mark));
    const sum = (list) => list.reduce((n, s) => n + s.plan.verts, 0);
    if (sum(kept) + need > POOL_MAX_VERTS) kept = kept.filter((s) => s.frame === pool.frame);
    for (const b of Object.values(pool.buf)) this.gl.deleteBuffer(b);
    if (pool.vao) this.gl.deleteVertexArray(pool.vao);
    Object.assign(pool, { buf: {}, verts: 0, prims: 0, slots: [], byMark: new Map() });
    const want = sum(kept) + need;
    this._growPool(pool, Math.min(POOL_MAX_VERTS, Math.ceil(want * 1.5)));
    /* At the limit there is no larger pool to make: the placements left out
     * draw on their own until the scene changes. */
    pool.full = want > POOL_MAX_VERTS;
    pool.fullOf = this.sceneMeshes;
    for (const slot of kept) {
      this._fillSlot(pool, slot, marks.get(slot.mark));
      if (slot.frame === pool.frame) this._seatSlot(pool, slot, slot.it, slot.own.key);
    }
  }

  _seatSlot(pool, slot, it, state) {
    slot.frame = pool.frame;
    slot.it = it;
    it.slot = slot;
    it.p._poolSlot = slot;
    let own = pool.owns.get(state);
    if (!own) { own = { key: state, p: null, m: null }; pool.owns.set(state, own); }
    own.p = it.p;
    own.m = it.m;
    slot.own = own;
    /* Where the placement draws: its lift taken out of its translation and
     * its depth word beside it, as `_liftedModel` and `_stageDepthLift`. */
    const model = this._liftedModel(it.p, this._placementModel(it.p, it.m));
    const at = slot.at, lift = Math.fround(it.p.lift ? (it.p.liftDepth || 0) : 0);
    if (at[0] === model[12] && at[1] === model[13] && at[2] === model[14] && at[3] === lift) return;
    at[0] = model[12]; at[1] = model[13]; at[2] = model[14]; at[3] = lift;
    const words = new Float32Array(slot.plan.verts * 4);
    for (let v = 0; v < words.length; v += 4) words.set(at, v);
    const gl = this.gl;
    gl.bindBuffer(gl.ARRAY_BUFFER, pool.buf.inst);
    gl.bufferSubData(gl.ARRAY_BUFFER, slot.base * 16, words);
  }

  /* Copy a mesh's blended vertices to the end of the pool, as `slot`. */
  _fillSlot(pool, slot, m) {
    const gl = this.gl;
    const { plan } = slot;
    const base = slot.base = pool.verts, first = slot.first = pool.prims, n = plan.tri.length / 3;
    slot.at.fill(NaN);
    for (const [name, size, src] of POOL_STREAMS) {
      if (!pool.buf[name]) continue;
      gl.bindBuffer(gl.COPY_READ_BUFFER, m[src]);
      gl.bindBuffer(gl.COPY_WRITE_BUFFER, pool.buf[name]);
      for (const [from, to, count] of plan.copies) {
        gl.copyBufferSubData(gl.COPY_READ_BUFFER, gl.COPY_WRITE_BUFFER, from * size, (base + to) * size, count * size);
      }
    }
    gl.bindBuffer(gl.COPY_READ_BUFFER, null);
    gl.bindBuffer(gl.COPY_WRITE_BUFFER, null);
    if ((first + n) * 3 > pool.tri.length) {
      const cap = Math.max(first + n, 2 * pool.slotOf.length);
      const tri = new Uint32Array(cap * 3), slotOf = new Uint32Array(cap);
      tri.set(pool.tri); slotOf.set(pool.slotOf);
      pool.tri = tri; pool.slotOf = slotOf;
    }
    for (let i = 0; i < n * 3; i++) pool.tri[first * 3 + i] = base + plan.tri[i];
    pool.slotOf.fill(pool.slots.length, first, first + n);
    pool.verts += plan.verts;
    pool.prims += n;
    pool.slots.push(slot);
    const same = pool.byMark.get(slot.mark);
    if (same) same.push(slot); else pool.byMark.set(slot.mark, [slot]);
  }

  _growPool(pool, cap) {
    const gl = this.gl;
    pool.cap = cap;
    pool.vao = this._sceneVao();
    gl.bindVertexArray(pool.vao);
    const make = (name, size) => {
      const b = pool.buf[name] = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, b);
      gl.bufferData(gl.ARRAY_BUFFER, cap * size, gl.DYNAMIC_DRAW);
    };
    for (const [name, size] of POOL_STREAMS) {
      if (name === 'norm' && !pool.lit) continue;
      make(name, size);
      if (name === 'ct') {
        gl.enableVertexAttribArray(this.locUvCbaTsb);
        gl.vertexAttribIPointer(this.locUvCbaTsb, 4, gl.UNSIGNED_SHORT, 0, 0);
      } else if (name === 'flat') {
        this._streamAttrib(this.locFlatRgba, 4, gl.UNSIGNED_BYTE, true, 0, 0);
      } else if (name === 'prim') {
        [[4, 0], [3, 16], [3, 28], [3, 40]].forEach(([n, at], k) => {
          this._streamAttrib(this.locPrimC[k], n, gl.FLOAT, false, 52, at);
        });
      } else {
        this._streamAttrib(name === 'pos' ? this.locPos : this.locNormal, 3, gl.FLOAT, false, 0, 0);
      }
    }
    make('inst', 16);
    this._streamAttrib(this.locInstM[3], 4, gl.FLOAT, false, 0, 0);
    pool.buf.idx = gl.createBuffer();
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, pool.buf.idx);
    gl.bindVertexArray(null);
    gl.bindBuffer(gl.ARRAY_BUFFER, null);
  }

  /* Let the pool's buffers go (a scene cleared, the renderer disposed). */
  _dropPool() {
    const pool = this._pool;
    if (!pool) return;
    for (const b of Object.values(pool.buf)) this.gl.deleteBuffer(b);
    if (pool.vao) this.gl.deleteVertexArray(pool.vao);
    this._pool = null;
  }

  /* Put prim `k` of pooled member `it` in the frame's `batches`: the last
   * batch of its own state and mode, when no batch after that one may show
   * the difference, else a new one. The rule the other entries follow, with
   * the placement's rectangle asked before the prim's. */
  _batchPooled(batches, group, it, k, mode, bit) {
    const { slot } = it;
    const e = slot.first + k;
    const box = it.rect;
    let r = null;
    let tests = 0;
    for (let b = batches.length - 1; b >= 0; b--) {
      const c = batches[b];
      if (c.slot && c.slot.own === slot.own && c.mode === mode) {
        c.prims.push(e);
        if (c.last !== it) {
          c.last = it;
          if (box[0] < c.x0) c.x0 = box[0];
          if (box[1] < c.y0) c.y0 = box[1];
          if (box[2] > c.x1) c.x1 = box[2];
          if (box[3] > c.y1) c.y1 = box[3];
        }
        return;
      }
      if (c.group !== group && !c.overlays) continue;
      if (semiUnordered(it, bit, c.it, c.bit)) continue;
      if (box[0] > c.x1 || c.x0 > box[2] || box[1] > c.y1 || c.y0 > box[3]) continue;
      if (!r) r = this._semiPrimsOf(it).rects;
      const o = k * 4;
      if (r[o] > c.x1 || c.x0 > r[o + 2] || r[o + 1] > c.y1 || c.y0 > r[o + 3]) continue;
      const held = c.prims || c.overlays;
      if (!held) break;
      tests += held.length;
      if (tests > SEMI_BATCH_BUDGET || this._semiBatchMeets(it, k, r[o], r[o + 1], r[o + 2], r[o + 3], c)) break;
    }
    batches.push({ it, slot, group, mode, bit, prims: [e], overlays: null, last: it, x0: box[0], y0: box[1], x1: box[2], y1: box[3] });
  }

  /* The pooled batches' index lists, one upload for the frame; each batch's
   * place in it goes in `c.at`. */
  _uploadPoolIndices(batches) {
    const pool = this._pool;
    let need = 0;
    for (const c of batches) if (c.slot) { c.at = need; need += c.prims.length * 3; }
    if (!need) return;
    if (!pool.out || pool.out.length < need) pool.out = new Uint32Array(Math.max(need, pool.tri.length));
    const { out, tri } = pool;
    let at = 0;
    for (const c of batches) {
      if (!c.slot) continue;
      const { prims } = c;
      for (let j = 0; j < prims.length; j++) {
        const t = prims[j] * 3;
        out[at++] = tri[t]; out[at++] = tri[t + 1]; out[at++] = tri[t + 2];
      }
    }
    const gl = this.gl;
    gl.bindVertexArray(pool.vao);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, out.subarray(0, need), gl.STREAM_DRAW);
  }

  /* `_orderSemiGroup` for a frame that keeps exact depth keys: the same
   * order without a comparison. The entries go in by submission rank, last
   * first (the screen primitives, every untextured half, then every textured
   * one), and a stable sort on the key leaves equal keys in that order.
   * Returns -1 when a key is out of the digit sort's range. */
  _orderSemiWhole(group, vp, n) {
    const item = this._mergeItem, prim = this._mergePrim;
    if (!this._mergeKey32 || this._mergeKey32.length < n) {
      this._mergeKey32 = new Uint32Array(item.length);
      this._mergeTmp = new Uint32Array(item.length);
      this._mergeCount = new Uint32Array(1 << POOL_KEY_BITS);
    }
    const key = this._mergeKey32;
    let at = 0;
    const put = (k, gi, pr) => {
      if (!(k >= 0 && k < POOL_KEY_END) || !Number.isInteger(k)) return false;
      key[at] = k; item[at] = gi; prim[at] = pr; at++;
      return true;
    };
    const lays = group.map((it, gi) => [it, gi]).filter(([it]) => it.overlay)
      .sort((a, b) => b[0].overlay.sortSeq - a[0].overlay.sortSeq);
    for (const [it, gi] of lays) if (!put(it.overlay.sortKey, gi, -2)) return -1;
    const rest = group.map((it, gi) => [it, gi]).filter(([it]) => !it.overlay)
      .sort((a, b) => (b[0].p._semiRank || 0) - (a[0].p._semiRank || 0));
    const mvp = this._semiMvp;
    for (const [it] of rest) {
      if (it.forced) continue;
      const o = this._mergeOrder(it.m);
      if (!o) continue;
      if (!o.bySeq) {
        o.bySeq = new Uint32Array(o.seq.length);
        for (let k = 0; k < o.seq.length; k++) o.bySeq[o.seq[k]] = k;
      }
      const { m } = it;
      if (!m.semiCorners || m.semiCorners.of !== m.cpuPositions) {
        m.semiCorners = semiCorners(o.prims, m.cpuIndices, m.cpuPositions, m.primPlan);
        m.semiCorners.of = m.cpuPositions;
      }
      if (!it.keys) it.keys = new Float64Array(o.seq.length);
      this._clipInto(mvp, vp, it.p, this._placementModel(it.p, m));
      semiKeys(it.keys, m.semiCorners, mvp);
    }
    for (const half of [1, 0]) {
      for (const [it, gi] of rest) {
        if (it.forced) {
          if (half) continue;
          const b = it.m.aabb;
          this._clipInto(mvp, vp, it.p, this._placementModel(it.p, it.m));
          const mx = f32(mvp[3]), my = f32(mvp[7]), mz = f32(mvp[11]), mw = f32(mvp[15]);
          const w = b ? f32(f32(f32(f32(mx * f32(b.cx)) + f32(my * f32(b.cy))) + f32(mz * f32(b.cz))) + mw) : mw;
          if (!put(snapDepthKey(w), gi, -1)) return -1;
          continue;
        }
        const o = this._mergeOrder(it.m);
        if (!o) continue;
        const off = it.prims && it.prims.off, { keys } = it, { bySeq } = o;
        const lo = half ? o.texCount : 0;
        for (let s = (half ? o.seq.length : o.texCount) - 1; s >= lo; s--) {
          const k = bySeq[s];
          if (off && off[k]) continue;
          const v = keys[k];
          if (!(v < POOL_KEY_END)) return -1;
          key[at] = v; item[at] = gi; prim[at] = k; at++;
        }
      }
    }
    sortKeysDescending(this._mergeOrderIdx, key, at, this._mergeTmp, this._mergeCount);
    return at;
  }
});
