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
/* A merge entry's id from here up is a prim outside the pool. */
const POOL_LONE = 0x80000000;
/* A pooled batch of more prims than this is taken to meet whatever its
 * rectangle meets: a draw more costs less than the tests. */
const POOL_SHORT_BATCH = 16;
/* How long a turning view of `easyView` draws its blends in one order: until it
 * has turned this far (the cosine of 6 degrees), or this many milliseconds. */
const TURN_COS = Math.cos(6 * Math.PI / 180);
const TURN_MS = 250;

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
 * pass in submission rank, last first (`o`, a `_mergeOrder` record): the
 * prim's slot, twelve floats, and whether the fourth corner counts. The
 * first `untex` are the untextured ones. */
function semiCorners(o, indices, positions, plan) {
  const { prims, seq } = o;
  const n = seq.length;
  const slot = new Uint32Array(n);
  const xyz = new Float32Array(n * 12);
  const quad = new Uint8Array(n);
  const planned = plan && plan.length * 3 === positions.length * 5;
  for (let k = 0; k < n; k++) slot[n - 1 - seq[k]] = k;
  for (let j = 0; j < n; j++) {
    const i = prims[slot[j] * 3 + 2];
    const v = [indices[i], indices[i + 1], indices[i + 2]];
    const r = v[0] * 5;
    if (planned && plan[r + 4] === 4) {
      const c = [plan[r], plan[r + 1], plan[r + 2], plan[r + 3]];
      if (c.includes(v[0]) && c.includes(v[1]) && c.includes(v[2])) { v.splice(0, 3, ...c); quad[j] = 1; }
    }
    for (let c = 0; c < v.length; c++) {
      const p = v[c] * 3;
      xyz[j * 12 + c * 3] = positions[p];
      xyz[j * 12 + c * 3 + 1] = positions[p + 1];
      xyz[j * 12 + c * 3 + 2] = positions[p + 2];
    }
  }
  return { slot, xyz, quad, untex: n - o.texCount, of: positions };
}

/* The positions of each blended prim's three corners, nine a prim. */
function rectCorners(prims, indices, positions) {
  const n = prims.length / 3;
  const out = new Float32Array(n * 9);
  for (let k = 0; k < n; k++) {
    const i = prims[k * 3 + 2];
    for (let c = 0; c < 3; c++) {
      const v = indices[i + c] * 3;
      out[k * 9 + c * 3] = positions[v];
      out[k * 9 + c * 3 + 1] = positions[v + 1];
      out[k * 9 + c * 3 + 2] = positions[v + 2];
    }
  }
  return out;
}

/* `semiPrimKey` snapped (`snapDepthKey`) for the prims `from..to` of
 * `corners`, with `first` + the prim's slot, onto the end (`at`) of `key` and
 * `ids`: the same f32 steps, a key never negative, so the snap is a plain
 * round. A prim `off` marks is left out. Returns the new end, or -1 for a key
 * past the digit sort's range. */
function pushSemiKeys(key, ids, at, corners, from, to, first, mvp, off) {
  const { slot, xyz, quad } = corners;
  const f = Math.fround;
  const mx = f(mvp[3]), my = f(mvp[7]), mz = f(mvp[11]), mw = f(mvp[15]);
  for (let j = from, o = from * 12; j < to; j++, o += 12) {
    if (off !== null && off[slot[j]] !== 0) continue;
    let a = f(f(f(f(mx * xyz[o]) + f(my * xyz[o + 1])) + f(mz * xyz[o + 2])) + mw);
    let b = f(f(f(f(mx * xyz[o + 3]) + f(my * xyz[o + 4])) + f(mz * xyz[o + 5])) + mw);
    let c = f(f(f(f(mx * xyz[o + 6]) + f(my * xyz[o + 7])) + f(mz * xyz[o + 8])) + mw);
    if (!(a > 0)) a = 0;
    if (!(b > 0)) b = 0;
    if (!(c > 0)) c = 0;
    let sum = f(f(a + b) + c);
    if (quad[j] === 0) {
      sum = f(sum / 3);
    } else {
      let d = f(f(f(f(mx * xyz[o + 9]) + f(my * xyz[o + 10])) + f(mz * xyz[o + 11])) + mw);
      if (!(d > 0)) d = 0;
      sum = f(f(sum + d) / 4);
    }
    if (!(sum < POOL_KEY_END - 1)) return -1;
    key[at] = Math.round(sum);
    ids[at] = first + slot[j];
    at++;
  }
  return at;
}

/* The mean of each semi prim's corners, three floats a prim, in the order of
 * `corners` (`semiCorners`). */
function semiMiddles(corners) {
  const { xyz, quad } = corners;
  const out = new Float32Array(quad.length * 3);
  for (let j = 0, o = 0; j < quad.length; j++, o += 12) {
    const n = quad[j] ? 4 : 3;
    for (let a = 0; a < 3; a++) {
      let sum = 0;
      for (let c = 0; c < n; c++) sum += xyz[o + c * 3 + a];
      out[j * 3 + a] = sum / n;
    }
  }
  return out;
}

/* `pushSemiKeys` off the prims' middles, for a turning view: the same key but
 * for its rounding and for a prim that reaches behind the eye. */
function pushMiddleKeys(key, ids, at, corners, from, to, first, mvp) {
  const mid = corners.mid || (corners.mid = semiMiddles(corners));
  const { slot } = corners;
  const mx = mvp[3], my = mvp[7], mz = mvp[11], mw = mvp[15] + 0.5;
  for (let j = from, o = from * 3; j < to; j++, o += 3) {
    const w = mx * mid[o] + my * mid[o + 1] + mz * mid[o + 2] + mw;
    if (!(w < POOL_KEY_END - 1)) return -1;
    key[at] = w > 0 ? w : 0;
    ids[at] = first + slot[j];
    at++;
  }
  return at;
}

/* Sort the `n` entries `ids` by `key` (whole, 0 up to POOL_KEY_END), largest
 * first, entries of one key in the order they stand in: two digit passes.
 * `tmp` and `count` are scratch. Leaves the sorted ids in `out`. */
function sortKeysDescending(out, ids, key, n, tmp, count) {
  const mask = (1 << POOL_KEY_BITS) - 1;
  for (let pass = 0; pass < 2; pass++) {
    const shift = pass * POOL_KEY_BITS;
    count.fill(0);
    for (let e = 0; e < n; e++) count[(key[e] >>> shift) & mask]++;
    for (let d = mask, sum = 0; d >= 0; d--) { const c = count[d]; count[d] = sum; sum += c; }
    if (pass === 0) for (let e = 0; e < n; e++) tmp[count[key[e] & mask]++] = e;
    else for (let e = 0; e < n; e++) { const x = tmp[e]; out[count[(key[x] >>> shift) & mask]++] = ids[x]; }
  }
}

window.LegaiaUtil.installMethods(TmdRenderer, class {
  /* A mark no two uploads of a scene mesh share: the pool's copy of a mesh
   * stands while the mesh carries the mark it was made under. */
  _markStreams(m) {
    m.streamMark = this._streamMarks = (this._streamMarks || 0) + 1;
    m.poolPlan = null;
    m.semiCorners = null;
    m.rectCorners = null;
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
      lit, vao: null, buf: {}, due: [], cap: 0, verts: 0, prims: 0, frame: 0,
      slots: [], byMark: new Map(), owns: new Map(), tri: new Uint32Array(0), slotOf: new Uint32Array(0), tag: new Uint32Array(0),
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
    if (!wanted.length) { this._sendPool(pool); return; }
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
    this._sendPool(pool);
  }

  /* What the first frame would make of a mesh's blended prims, made as the
   * mesh is uploaded: a map's hundreds at once hold the page. */
  prepareBlends(m) {
    if (!m.semiTail || !m.primPlan || !m.primRefsDue) return;
    const plan = m.poolPlan || (m.poolPlan = blendPoolPlan(m.semiTail.prims, m.cpuIndices, m.vertexCount));
    this._poolPrimBuf(m, plan);
    const o = this._mergeOrder(m);
    if (!o) return;
    m.semiCorners = semiCorners(o, m.cpuIndices, m.cpuPositions, m.primPlan);
    m.semiCorners.order = o;
  }

  /* The corner words of a mesh's pooled vertices, in a buffer of their own
   * the pool copies from while the mesh has not sent all of its words. */
  _poolPrimBuf(m, plan) {
    if (m.poolBuf) return m.poolBuf;
    const gl = this.gl;
    const words = new Float32Array(plan.verts * 13);
    for (const [from, to, count] of plan.copies) words.set(this._primRefWords(m, from, from + count), to * 13);
    m.poolBuf = gl.createBuffer();
    gl.bindBuffer(gl.COPY_READ_BUFFER, m.poolBuf);
    gl.bufferData(gl.COPY_READ_BUFFER, words, gl.STATIC_DRAW);
    gl.bindBuffer(gl.COPY_READ_BUFFER, null);
    return m.poolBuf;
  }

  /* Send where the frame's seats stand (`_seatSlot`), neighbours in one call: a write to a
   * buffer the GPU still reads may wait for it, and a map come back to seats
   * hundreds at once. */
  _sendPool(pool) {
    const gl = this.gl;
    const list = pool.due;
    if (!list.length) return;
    list.sort((a, b) => a[0] - b[0]);
    gl.bindBuffer(gl.ARRAY_BUFFER, pool.buf.inst);
    for (let i = 0; i < list.length;) {
      let j = i, end = list[i][0];
      while (j < list.length && list[j][0] === end) end += list[j++][1].length / 4;
      const words = j === i + 1 ? list[i][1] : new Float32Array((end - list[i][0]) * 4);
      if (j > i + 1) for (let k = i; k < j; k++) words.set(list[k][1], (list[k][0] - list[i][0]) * 4);
      gl.bufferSubData(gl.ARRAY_BUFFER, list[i][0] * 16, words);
      i = j;
    }
    pool.due = [];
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
    Object.assign(pool, { buf: {}, due: [], verts: 0, prims: 0, slots: [], byMark: new Map() });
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
    if (!own) { own = { key: state, id: pool.owns.size, p: null, m: null }; pool.owns.set(state, own); }
    own.p = it.p;
    own.m = it.m;
    if (slot.own !== own) {
      slot.own = own;
      this._tagSlot(pool, slot, it.m);
    }
    /* Where the placement draws: its lift taken out of its translation and
     * its depth word beside it, as `_liftedModel` and `_stageDepthLift`. */
    const model = this._liftedModel(it.p, this._placementModel(it.p, it.m));
    /* A member whose box is off the screen, lifted or not, is on no pixel:
     * the order leaves its prims out. */
    it.unseen = it.rect[0] > it.rect[2];
    if (it.unseen && it.p.lift) {
      const mvp = this._clipInto(this._unseenMvp || (this._unseenMvp = new Float32Array(16)), this._semiVp, it.p, model);
      const box = semiScreenRect(this._unseenBox || (this._unseenBox = new Float64Array(4)), mvp, it.m.aabb);
      it.unseen = box[0] > box[2];
    }
    const at = slot.at, lift = Math.fround(it.p.lift ? (it.p.liftDepth || 0) : 0);
    if (at[0] === model[12] && at[1] === model[13] && at[2] === model[14] && at[3] === lift) return;
    at[0] = model[12]; at[1] = model[13]; at[2] = model[14]; at[3] = lift;
    const words = new Float32Array(slot.plan.verts * 4);
    const [x, y, z, w] = at;
    for (let v = 0; v < words.length; v += 4) { words[v] = x; words[v + 1] = y; words[v + 2] = z; words[v + 3] = w; }
    pool.due.push([slot.base, words]);
  }

  /* Name each of a seat's prims by its draw state and blend mode, which the
   * batches compare. */
  _tagSlot(pool, slot, m) {
    const { prims } = m.semiTail;
    for (let k = 0; k * 3 < prims.length; k++) pool.tag[slot.first + k] = slot.own.id * 4 + prims[k * 3];
  }

  /* Copy a mesh's blended vertices to the end of the pool, as `slot`. */
  _fillSlot(pool, slot, m) {
    const gl = this.gl;
    const { plan } = slot;
    const base = slot.base = pool.verts, first = slot.first = pool.prims, n = plan.tri.length / 3;
    slot.at.fill(NaN);
    for (const [name, size, src] of POOL_STREAMS) {
      if (!pool.buf[name]) continue;
      gl.bindBuffer(gl.COPY_WRITE_BUFFER, pool.buf[name]);
      if (name === 'prim' && m.primRefsDue) {
        gl.bindBuffer(gl.COPY_READ_BUFFER, this._poolPrimBuf(m, plan));
        gl.copyBufferSubData(gl.COPY_READ_BUFFER, gl.COPY_WRITE_BUFFER, 0, base * size, plan.verts * size);
        continue;
      }
      gl.bindBuffer(gl.COPY_READ_BUFFER, m[src]);
      for (const [from, to, count] of plan.copies) {
        gl.copyBufferSubData(gl.COPY_READ_BUFFER, gl.COPY_WRITE_BUFFER, from * size, (base + to) * size, count * size);
      }
    }
    gl.bindBuffer(gl.COPY_READ_BUFFER, null);
    gl.bindBuffer(gl.COPY_WRITE_BUFFER, null);
    if ((first + n) * 3 > pool.tri.length) {
      const cap = Math.max(first + n, 2 * pool.slotOf.length);
      const tri = new Uint32Array(cap * 3), slotOf = new Uint32Array(cap), tag = new Uint32Array(cap);
      tri.set(pool.tri); slotOf.set(pool.slotOf); tag.set(pool.tag);
      pool.tri = tri; pool.slotOf = slotOf; pool.tag = tag;
    }
    for (let i = 0; i < n * 3; i++) pool.tri[first * 3 + i] = base + plan.tri[i];
    pool.slotOf.fill(pool.slots.length, first, first + n);
    if (slot.own) this._tagSlot(pool, slot, m);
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

  /* The entry `ids[e]` and those after it that draw as it does, put in the
   * frame's `batches`: the last batch of their state and mode while no batch
   * after that one (a bar) may show the difference, else a new one. The rule
   * the other entries follow, with a placement's rectangle asked before its
   * prims'. A batch holds its prims as spans of `ids`. Returns the first
   * entry not placed. */
  _batchPooled(batches, group, ids, e, n) {
    const { slots, slotOf, tag } = this._pool;
    const want = tag[ids[e]];
    const head = slots[slotOf[ids[e]]];
    const bit = semiModeBit(want & 3);
    let at = null;
    const bars = [];
    for (let b = batches.length - 1; b >= 0 && !at; b--) {
      const c = batches[b];
      if (c.tag === want) at = c;
      else if ((c.group === group || c.overlays) && !semiUnordered(head.it, bit, c.it, c.bit)) bars.push(c);
    }
    let end = e;
    if (at) {
      for (const c of bars) this._batchBox(c);
      const stamp = this._barStamp = (this._barStamp || 0) + 1;
      for (; end < n && ids[end] < POOL_LONE && tag[ids[end]] === want; end++) {
        if (!bars.length) continue;
        const { it, first } = slots[slotOf[ids[end]]];
        if (it.barStamp !== stamp) {
          it.barStamp = stamp;
          const r = it.rect;
          it.bars = bars.filter((c) => !(r[0] > c.x1 || c.x0 > r[2] || r[1] > c.y1 || c.y0 > r[3]));
        }
        if (it.bars.length && this._primBarred(it, ids[end] - first)) break;
      }
    }
    if (end === e) {
      at = { it: head.it, tag: want, own: head.own, ids, spans: [], count: 0, at: 0, group, mode: want & 3, bit,
        prims: null, overlays: null, x0: 2, y0: 2, x1: -2, y1: -2, boxSpan: 0, boxEnd: 0 };
      batches.push(at);
      while (end < n && ids[end] < POOL_LONE && tag[ids[end]] === want) end++;
    }
    const { spans } = at;
    if (spans.length && spans[spans.length - 1] === e) spans[spans.length - 1] = end;
    else spans.push(e, end);
    at.count += end - e;
    return end;
  }

  /* Bring a pooled batch's rectangle up to the prims it holds, for a test
   * against it: most batches are never tested. A short batch's rectangle is
   * its prims'; a long one's is all the pooled placements' at once. */
  _batchBox(c) {
    const { spans } = c;
    if (!spans || c.boxEnd === spans[spans.length - 1]) return;
    if (c.count <= POOL_SHORT_BATCH) {
      const { slots, slotOf } = this._pool;
      for (let s = c.boxSpan; s < spans.length; s += 2) {
        for (let x = Math.max(c.boxEnd, spans[s]); x < spans[s + 1]; x++) {
          const { it, first } = slots[slotOf[c.ids[x]]];
          const r = this._primRect(it, c.ids[x] - first);
          if (r[0] < c.x0) c.x0 = r[0];
          if (r[1] < c.y0) c.y0 = r[1];
          if (r[2] > c.x1) c.x1 = r[2];
          if (r[3] > c.y1) c.y1 = r[3];
        }
      }
    } else {
      [c.x0, c.y0, c.x1, c.y1] = this._poolRect(c.group);
    }
    c.boxSpan = spans.length - 2;
    c.boxEnd = spans[spans.length - 1];
  }

  /* Whether prim `k` of pooled member `it` may share a pixel with one of the
   * batches its placement's rectangle meets (`it.bars`). */
  _primBarred(it, k) {
    const r = this._primRect(it, k);
    const x0 = r[0], y0 = r[1], x1 = r[2], y1 = r[3];
    let tests = 0;
    for (const c of it.bars) {
      if (x0 > c.x1 || c.x0 > x1 || y0 > c.y1 || c.y0 > y1) continue;
      if (c.spans) {
        if (c.count > POOL_SHORT_BATCH || this._poolBatchMeets(c, x0, y0, x1, y1)) return true;
      } else if (c.overlays) {
        for (const { rect: b } of c.overlays) if (!(x0 > b[2] || b[0] > x1 || y0 > b[3] || b[1] > y1)) return true;
      } else if (c.prims) {
        tests += c.prims.length;
        if (tests > SEMI_BATCH_BUDGET) return true;
        const b = c.it.prims.rects;
        for (const p of c.prims) {
          const o = p * 4;
          if (!(x0 > b[o + 2] || b[o] > x1 || y0 > b[o + 3] || b[o + 1] > y1)) return true;
        }
      } else {
        return true;
      }
    }
    return false;
  }

  /* The rectangle over every pooled member of `group`. */
  _poolRect(group) {
    if (group.poolRect) return group.poolRect;
    const u = group.poolRect = [Infinity, Infinity, -Infinity, -Infinity];
    for (const { slot, rect } of group) {
      if (!slot) continue;
      u[0] = Math.min(u[0], rect[0]); u[1] = Math.min(u[1], rect[1]);
      u[2] = Math.max(u[2], rect[2]); u[3] = Math.max(u[3], rect[3]);
    }
    return u;
  }

  /* One prim's rectangle as `semiPrimRects` makes it, for a pooled member:
   * most frames ask for few of its prims. The answer is good until the next
   * call. */
  _primRect(it, k) {
    const { m } = it;
    if (!it.mvp) it.mvp = this._clipInto(new Float32Array(16), this._semiVp, it.p, this._placementModel(it.p, m));
    const out = this._primRectOut || (this._primRectOut = new Float64Array(4));
    const { mvp } = it;
    let at = m.rectCorners;
    if (!at || at.of !== m.cpuPositions) {
      at = m.rectCorners = rectCorners(m.semiTail.prims, m.cpuIndices, m.cpuPositions);
      at.of = m.cpuPositions;
    }
    const m0 = mvp[0], m1 = mvp[1], m3 = mvp[3], m4 = mvp[4], m5 = mvp[5], m7 = mvp[7];
    const m8 = mvp[8], m9 = mvp[9], m11 = mvp[11], m12 = mvp[12], m13 = mvp[13], m15 = mvp[15];
    let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
    let behind = 0;
    for (let v = k * 9, end = v + 9; v < end; v += 3) {
      const x = at[v], y = at[v + 1], z = at[v + 2];
      const w = m3 * x + m7 * y + m11 * z + m15;
      if (!(w > 1e-3)) { behind++; continue; }
      const nx = (m0 * x + m4 * y + m8 * z + m12) / w;
      const ny = (m1 * x + m5 * y + m9 * z + m13) / w;
      if (nx < x0) x0 = nx;
      if (nx > x1) x1 = nx;
      if (ny < y0) y0 = ny;
      if (ny > y1) y1 = ny;
    }
    if (behind === 3) return semiNoRect(out, 0);
    if (behind) {
      out[0] = -1e9; out[1] = -1e9; out[2] = 1e9; out[3] = 1e9;
      return out;
    }
    /* Rounded to f32, as `semiPrimRects` keeps them. */
    const f = Math.fround;
    out[0] = f(x0 - 0.01); out[1] = f(y0 - 0.0125); out[2] = f(x1 + 0.01); out[3] = f(y1 + 0.0125);
    return semiOnScreen(out, 0);
  }

  /* Whether a prim with the rectangle `x0..y1` shares one with a prim of the
   * pooled batch `c`. */
  _poolBatchMeets(c, x0, y0, x1, y1) {
    const { slots, slotOf } = this._pool;
    for (let s = 0; s < c.spans.length; s += 2) {
      for (let e = c.spans[s]; e < c.spans[s + 1]; e++) {
        const { it, first } = slots[slotOf[c.ids[e]]];
        const b = it.rect;
        if (x0 > b[2] || b[0] > x1 || y0 > b[3] || b[1] > y1) continue;
        const r = this._primRect(it, c.ids[e] - first);
        if (!(x0 > r[2] || r[0] > x1 || y0 > r[3] || r[1] > y1)) return true;
      }
    }
    return false;
  }

  /* The pooled batches' index lists, one upload for the frame; each batch's
   * place in it goes in `c.at`. */
  _uploadPoolIndices(batches) {
    const pool = this._pool;
    let need = 0;
    for (const c of batches) if (c.spans) { c.at = need; need += c.count * 3; }
    if (!need) return;
    /* A standing view's list is in the buffer already (`_heldBatches`). */
    if (pool.sent && pool.sent === this._heldDrawn) {
      this.gl.bindVertexArray(pool.vao);
      return;
    }
    pool.sent = this._heldDrawn;
    if (!pool.out || pool.out.length < need) pool.out = new Uint32Array(Math.max(need, pool.tri.length));
    const { out, tri } = pool;
    let at = 0;
    for (const c of batches) {
      if (!c.spans) continue;
      const { ids, spans } = c;
      for (let s = 0; s < spans.length; s += 2) {
        for (let e = spans[s]; e < spans[s + 1]; e++) {
          const t = ids[e] * 3;
          out[at++] = tri[t]; out[at++] = tri[t + 1]; out[at++] = tri[t + 2];
        }
      }
    }
    const gl = this.gl;
    gl.bindVertexArray(pool.vao);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, out.subarray(0, need), gl.STREAM_DRAW);
  }

  /* Everything the order and the batches of a group of pooled members and
   * screen primitives follow from, by value: each member's seat, draw state,
   * rank and clip matrix, each screen primitive's key and rectangle. Null for
   * a group with any other member, which may be posed anew every frame. */
  _heldKey(group, vp) {
    if (this._linkTotal || !group.some((it) => it.slot)) return null;
    const refs = [this._pool.buf], words = new Float64Array(group.length * 18);
    let at = 0;
    for (const it of group) {
      if (it.slot) {
        if (!it.mvp) it.mvp = this._clipInto(new Float32Array(16), vp, it.p, this._placementModel(it.p, it.m));
        refs.push(it.slot, it.slot.own);
        words.set(it.mvp, at);
        words[at + 16] = it.p._semiRank || 0;
        words[at + 17] = it.prims && it.prims.off ? 1 : 0;
      } else if (it.overlay) {
        refs.push(null, null);
        words.set(it.overlay.rect, at);
        words[at + 4] = it.overlay.sortKey;
        words[at + 5] = it.overlay.sortSeq;
      } else {
        return null;
      }
      at += 18;
    }
    return { refs, words, batches: null };
  }

  /* The batches of the frame's first merged group, when it stands as it stood
   * in the last frame: the camera is still, and so is all it holds. `key` is
   * its `_heldKey`. Returns null when they are to be made; `_holdBatches`
   * then keeps them from the second equal frame on, so a moving camera pays
   * for no copy. */
  _heldBatches(group, key) {
    const was = this._held;
    this._heldDrawn = null;
    this._held = key;
    if (!key || !was || was.refs.length !== key.refs.length) return null;
    for (let i = 0; i < key.refs.length; i++) if (was.refs[i] !== key.refs[i]) return null;
    for (let i = 0; i < key.words.length; i++) if (was.words[i] !== key.words[i]) return null;
    this._held = this._heldDrawn = was;
    return was.batches ? this._keptBatches(was, group) : null;
  }

  _keptBatches(held, group) {
    return held.batches.map(({ c, gi, lays }) => ({
      ...c, it: group[gi], group, spans: c.spans && c.spans.slice(), overlays: lays && lays.map((i) => group[i].overlay),
    }));
  }
  _holdBatches(group, batches) {
    const held = this._heldDrawn;
    if (held) this._keepBatches(held, group, batches);
  }

  /* Whether the view is turning: a host that lets it (`easyView`, the
   * expansion workbench's editor camera) moved the camera since the last
   * frame. Such a frame may draw its blends in the order of one a moment
   * ago. The first frame of a camera that stands sorts them as ever. */
  _turnFrame(vp) {
    const was = this._turnVp;
    this._turning = !!this.easyView && !!was && !was.every((x, i) => x === vp[i]);
    if (this.easyView) this._turnVp = Float32Array.from(vp);
    if (!this._turning) this._turn = null;
  }

  /* The batches a turning view made a moment ago for the same members, or
   * null when it has turned too far since. */
  _turnBatches(group, key, vp) {
    const t = this._turn;
    if (!this._turning || !t || t.refs.length !== key.refs.length) return null;
    const n = Math.hypot(vp[3], vp[7], vp[11]) || 1;
    if ((t.dir[0] * vp[3] + t.dir[1] * vp[7] + t.dir[2] * vp[11]) / n < TURN_COS || performance.now() - t.made > TURN_MS) return null;
    for (let i = 0; i < key.refs.length; i++) if (t.refs[i] !== key.refs[i]) return null;
    this._heldDrawn = t;
    return this._keptBatches(t, group);
  }

  _keepTurn(group, key, vp, batches) {
    if (!this._turning) return;
    const n = Math.hypot(vp[3], vp[7], vp[11]) || 1;
    this._turn = { refs: key.refs, dir: [vp[3] / n, vp[7] / n, vp[11] / n], made: performance.now(), batches: null };
    this._heldDrawn = this._turn;
    this._keepBatches(this._turn, group, batches);
  }

  /* `batches` by their members' places in `group`, on `held`. */
  _keepBatches(held, group, batches) {
    const at = new Map();
    group.forEach((it, i) => { at.set(it, i); if (it.overlay) at.set(it.overlay, i); });
    held.batches = batches.map((c) => ({
      c: { ...c, spans: c.spans && c.spans.slice() }, gi: at.get(c.it), lays: c.overlays && c.overlays.map((o) => at.get(o)),
    }));
  }

  /* A merged group's entries in the frame's order, as ids: a pooled prim's
   * number in the pool, or POOL_LONE + e for entry `e` of
   * `_mergeItem` / `_mergePrim`. Returns `{ ids, n }`. */
  _semiEntries(group, vp) {
    let n = 0;
    for (const it of group) n += it.forced || it.overlay ? 1 : it.m.semiTail.prims.length / 3;
    this._mergeRoomFor(n);
    /* The pooled prims are all in one group, and its batches read the list
     * after the other groups are done. */
    const pooled = group.some((it) => it.slot);
    const name = pooled ? '_idsPooled' : '_idsLone';
    if (!this[name] || this[name].length < n) this[name] = new Uint32Array(Math.max(256, n * 2));
    const ids = this[name];
    let at = this._linkTotal ? -1 : this._orderSemiWhole(group, vp, ids);
    if (at < 0) {
      at = this._orderSemiGroup(group, vp);
      const order = this._mergeOrderIdx;
      for (let e = 0; e < at; e++) {
        const x = order[e], { slot } = group[this._mergeItem[x]];
        ids[e] = slot ? slot.first + this._mergePrim[x] : POOL_LONE + x;
      }
    }
    return { ids, n: at };
  }

  /* `_orderSemiGroup` for a frame that keeps exact depth keys: the same
   * order without a comparison, as ids in `out`. The entries go in by
   * submission rank, last first (the screen primitives, every untextured
   * half, then every textured one), and a stable sort on the key leaves
   * equal keys in that order. Returns -1 when a key is out of the digit
   * sort's range. */
  _orderSemiWhole(group, vp, out) {
    const item = this._mergeItem, prim = this._mergePrim;
    if (!this._mergeKey32 || this._mergeKey32.length < item.length) {
      this._mergeKey32 = new Uint32Array(item.length);
      this._mergeIds = new Uint32Array(item.length);
      this._mergeTmp = new Uint32Array(item.length);
      this._mergeCount = new Uint32Array(1 << POOL_KEY_BITS);
    }
    const key = this._mergeKey32, ids = this._mergeIds;
    let at = 0;
    const one = (k, gi, pr) => {
      if (!(k >= 0 && k < POOL_KEY_END) || !Number.isInteger(k)) return false;
      key[at] = k; ids[at] = POOL_LONE + at; item[at] = gi; prim[at] = pr; at++;
      return true;
    };
    const all = group.map((it, gi) => ({ it, gi }));
    const lays = all.filter(({ it }) => it.overlay).sort((a, b) => b.it.overlay.sortSeq - a.it.overlay.sortSeq);
    for (const { it, gi } of lays) if (!one(it.overlay.sortKey, gi, -2)) return -1;
    const rest = all.filter(({ it }) => !it.overlay).sort((a, b) => (b.it.p._semiRank || 0) - (a.it.p._semiRank || 0));
    const mvp = this._semiMvp;
    for (const half of [1, 0]) {
      for (const { it, gi } of rest) {
        /* A turning view keeps the order while other placements come on. */
        if (it.slot && it.unseen && !this._turning) continue;
        const { m } = it;
        if (it.forced && half) continue;
        const o = it.forced ? null : this._mergeOrder(m);
        if (!it.forced && !o) continue;
        this._clipInto(mvp, vp, it.p, this._placementModel(it.p, m));
        if (it.forced) {
          const b = m.aabb;
          const mx = f32(mvp[3]), my = f32(mvp[7]), mz = f32(mvp[11]), mw = f32(mvp[15]);
          const w = b ? f32(f32(f32(f32(mx * f32(b.cx)) + f32(my * f32(b.cy))) + f32(mz * f32(b.cz))) + mw) : mw;
          if (!one(snapDepthKey(w), gi, -1)) return -1;
          continue;
        }
        if (!m.semiCorners || m.semiCorners.of !== m.cpuPositions || m.semiCorners.order !== o) {
          m.semiCorners = semiCorners(o, m.cpuIndices, m.cpuPositions, m.primPlan);
          m.semiCorners.order = o;
        }
        const c = m.semiCorners;
        const from = half ? 0 : c.untex, to = half ? c.untex : c.slot.length;
        const was = at;
        at = this._turning && it.slot
          ? pushMiddleKeys(key, ids, at, c, from, to, it.slot.first, mvp)
          : pushSemiKeys(key, ids, at, c, from, to, it.slot ? it.slot.first : 0, mvp, (it.prims && it.prims.off) || null);
        if (at < 0) return -1;
        if (it.slot) continue;
        for (let e = was; e < at; e++) { item[e] = gi; prim[e] = ids[e]; ids[e] = POOL_LONE + e; }
      }
    }
    sortKeysDescending(out, ids, key, at, this._mergeTmp, this._mergeCount);
    return at;
  }
});
