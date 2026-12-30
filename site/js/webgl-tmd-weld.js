/* webgl-tmd-weld.js - scene meshes with their equal vertices shared.
 *
 * Part of the TmdRenderer class (webgl-tmd.js). A scene mesh is uploaded with
 * three vertices of its own per triangle, because each vertex carries the
 * corners of its primitive (`a_prim_c0..3`) for the rules that judge a
 * primitive whole. A clean frame asks those rules of few meshes: only one
 * that may reach the near limit or the polygon-size limit. For every other
 * draw a triangle's corners are plain vertices, two thirds of them repeats,
 * and the scene's vertex stage is what the GPU spends the frame on: a pack
 * map seen whole is a million triangles, drawn twice.
 *
 * `weldStep` makes, a mesh at a time and between frames, a second vertex and
 * index buffer in which equal vertices are one. Triangles keep their order
 * and each its first and last corner, so every fragment gets the values it
 * had. The opaque pass and its ambient-occlusion pre-pass draw it where
 * `_weldOf` allows; every other pass, and every PSX-mode frame, draws the
 * mesh as it was uploaded.
 *
 * Classic script. Requires webgl-tmd-assembled-scene.js first. A page without
 * it draws every mesh as uploaded. */

/* Bytes of a shared vertex: position 12, UV and CLUT words 8, colour 4,
 * normal 12. */
const WELD_STRIDE = 36;
const WELD_WORDS = WELD_STRIDE / 4;
/* A mesh of fewer indices costs the GPU too little to keep twice. */
const WELD_MIN_INDICES = 96;
/* A mesh whose streams changed this often is animated: it stays as it is. */
const WELD_MAX_DROPS = 3;

/* `indices` over the `n` vertices of `words` (WELD_WORDS u32 each) with equal
 * vertices as one: `{ verts, index }`, the kept vertices in the order the
 * triangles first use them. `scratch` keeps its tables between calls. */
function weldVertices(words, n, indices, scratch) {
  let size = 1024;
  while (size < n * 2) size *= 2;
  if (!scratch.table || scratch.table.length < size) scratch.table = new Int32Array(size);
  if (!scratch.at || scratch.at.length < n) scratch.at = new Int32Array(n);
  if (!scratch.out || scratch.out.length < words.length) scratch.out = new Uint32Array(words.length);
  const { table, at, out } = scratch;
  const mask = size - 1;
  table.fill(0, 0, size);
  at.fill(-1, 0, n);
  const index = new Uint32Array(indices.length);
  let kept = 0;
  for (let i = 0; i < indices.length; i++) {
    const v = indices[i];
    let to = at[v];
    if (to < 0) {
      const a = v * WELD_WORDS;
      let h = 0x811c9dc5;
      for (let k = 0; k < WELD_WORDS; k++) { h = Math.imul(h ^ words[a + k], 0x9e3779b1); h ^= h >>> 15; }
      for (let slot = h & mask; ; slot = (slot + 1) & mask) {
        const had = table[slot];
        if (had === 0) {
          to = kept++;
          table[slot] = kept;
          const b = to * WELD_WORDS;
          for (let k = 0; k < WELD_WORDS; k++) out[b + k] = words[a + k];
          break;
        }
        const b = (had - 1) * WELD_WORDS;
        let k = 0;
        while (k < WELD_WORDS && out[b + k] === words[a + k]) k++;
        if (k === WELD_WORDS) { to = had - 1; break; }
      }
      at[v] = to;
    }
    index[i] = to;
  }
  return { verts: out.subarray(0, kept * WELD_WORDS), index: kept <= 0xFFFF ? Uint16Array.from(index) : index };
}

window.LegaiaUtil.installMethods(TmdRenderer, class {
  /* Whether this frame may draw shared vertices at all: a clean frame off the
   * overworld, whose vertex stage reads a primitive's corners for the near
   * and size limits alone. */
  _weldFrame(stageKeys) {
    this._weldOn = !this.weldOff && !this.psxMode && !stageKeys && !this._linkTotal
      && !this.gteDrawMatrix && !(this.overworldCurve > 0) && !this.overworldCurveBias;
    return this._weldOn;
  }

  /* Whether no primitive of the mesh can meet the near or the size limit
   * (`primNearRejected`), judged by its box in the draw's clip space: every
   * corner deeper than the depth the limit needs, and the whole box spanning
   * less than the largest primitive the GPU draws. */
  _weldClear(mvp, b, nearBase, stageW) {
    const near = this.primNear;
    if (!(near[0] >= 0.5)) return true;
    const s = near[1], shift = near[2] | 0;
    const floor = Math.max(Math.abs(near[3]), nearBase ? 0x28 : 0) + 1;
    /* The least SZ at which three corners, and four, reach the floor. */
    const each = Math.min((0x555 >> shift) * 3, (0x400 >> shift) * 4) / 4096;
    /* The stage floors each matrix entry to a 4096th: what that can take off. */
    const far = Math.max(Math.abs(b.cx) + b.sx, Math.abs(b.cy) + b.sy, Math.abs(b.cz) + b.sz);
    const least = Math.max(floor / each, near[0] * 0.5) + 4 + 3 * far / 4096;
    const hx = b.sx * 0.5, hy = b.sy * 0.5, hz = b.sz * 0.5;
    let x0 = Infinity, x1 = -Infinity, y0 = Infinity, y1 = -Infinity;
    for (let k = 0; k < 8; k++) {
      const x = b.cx + (k & 1 ? hx : -hx), y = b.cy + (k & 2 ? hy : -hy), z = b.cz + (k & 4 ? hz : -hz);
      const w = mvp[3] * x + mvp[7] * y + mvp[11] * z + mvp[15];
      if (!(w * s > least)) return false;
      const sx = (mvp[0] * x + mvp[4] * y + mvp[8] * z + mvp[12]) / w;
      const sy = (mvp[1] * x + mvp[5] * y + mvp[9] * z + mvp[13]) / w;
      if (sx < x0) x0 = sx;
      if (sx > x1) x1 = sx;
      if (sy < y0) y0 = sy;
      if (sy > y1) y1 = sy;
    }
    return near[0] < 1.5 || ((x1 - x0) * stageW * 0.5 < 1000 && (y1 - y0) * 120 < 500);
  }

  /* The shared-vertex form of `m` for placement `p`, or null to draw it as
   * uploaded, with its corner words when the draw reads them. A mesh met
   * without one is put down for `weldStep`. */
  _weldOf(m, p, vp, model, stageW) {
    const k = this._weldMade(m);
    if (!this._weldOn || !(k || m.primRefsDue)) return null;
    if (this.primNear[0] >= 0.5) {
      const mvp = this._weldMvp || (this._weldMvp = new Float32Array(16));
      this._clipInto(mvp, vp, p, model);
      if (!m.aabb || !this._weldClear(mvp, m.aabb, p.nearBase, stageW)) {
        this._needPrimRefs(m);
        return null;
      }
    }
    return k;
  }

  _weldMade(m) {
    if (!this._weldOn) return null;
    const k = m.weld;
    if (!k || k.mark !== m.streamMark || k.normals !== this._weldNormals(m)) {
      if (m.indexCount >= WELD_MIN_INDICES && !m.lastPositions && !m.flatLive && m.hasFlat && !(m.weldDrops > WELD_MAX_DROPS)) {
        (this._weldWant || (this._weldWant = new Set())).add(m);
      }
      return null;
    }
    return k;
  }

  /* Whether a draw of the mesh reads its normals now. */
  _weldNormals(m) { return !!m.normBuf && !m.normalsDirty; }

  /* Share the vertices of the meshes the last frames asked for, the largest
   * first, for about `ms`. Returns how many are left. */
  weldStep(ms) {
    const want = this._weldWant;
    if (!want || !want.size) return 0;
    const t0 = performance.now();
    let list = this._weldList;
    if (!list || !list.length) {
      list = this._weldList = [...want].sort((a, b) => a.indexCount - b.indexCount);
      want.clear();
    }
    while (list.length) {
      const m = list.pop();
      if (m.vao && !m.gone) this._weld(m);
      if (performance.now() - t0 >= ms) break;
    }
    return list.length + want.size;
  }

  _weld(m) {
    const n = m.vertexCount;
    if (m.lastPositions || m.flatLive || !m.hasFlat || !m.cpuPositions || !m.cpuIndices || !m.cpuFlat || !m.uvCt) return;
    const normals = this._weldNormals(m);
    /* The normals were let go with the last form: this mesh changes. */
    if (normals && (!m.smoothed || m.smoothed.length !== n * 3)) { m.weldDrops = WELD_MAX_DROPS + 1; return; }
    if (m.cpuPositions.length !== n * 3 || m.uvCt.length !== n * 4 || m.cpuFlat.length !== n * 4) return;
    this._unweld(m, true);
    const gl = this.gl;
    const S = this._weldScratch || (this._weldScratch = {});
    if (!S.words || S.words.length < n * WELD_WORDS) {
      S.words = new Uint32Array(n * WELD_WORDS);
      S.f32 = new Float32Array(S.words.buffer);
      S.u16 = new Uint16Array(S.words.buffer);
      S.u8 = new Uint8Array(S.words.buffer);
    }
    const { f32, u16, u8 } = S;
    const pos = m.cpuPositions, ct = m.uvCt, flat = m.cpuFlat, norm = normals ? m.smoothed : null;
    for (let v = 0, o = 0; v < n; v++, o += WELD_WORDS) {
      const p = v * 3, q = v * 4;
      f32[o] = pos[p]; f32[o + 1] = pos[p + 1]; f32[o + 2] = pos[p + 2];
      const h = o * 2 + 6, b = o * 4 + 20;
      u16[h] = ct[q]; u16[h + 1] = ct[q + 1]; u16[h + 2] = ct[q + 2]; u16[h + 3] = ct[q + 3];
      u8[b] = flat[q]; u8[b + 1] = flat[q + 1]; u8[b + 2] = flat[q + 2]; u8[b + 3] = flat[q + 3];
      f32[o + 6] = norm ? norm[p] : 0; f32[o + 7] = norm ? norm[p + 1] : 0; f32[o + 8] = norm ? norm[p + 2] : 0;
    }
    const { verts, index } = weldVertices(S.words.subarray(0, n * WELD_WORDS), n, m.cpuIndices, S);
    m.smoothed = null;
    const vao = this._sceneVao();
    const buf = gl.createBuffer(), idx = gl.createBuffer();
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, verts, gl.STATIC_DRAW);
    this._streamAttrib(this.locPos, 3, gl.FLOAT, false, WELD_STRIDE, 0);
    gl.enableVertexAttribArray(this.locUvCbaTsb);
    gl.vertexAttribIPointer(this.locUvCbaTsb, 4, gl.UNSIGNED_SHORT, WELD_STRIDE, 12);
    this._streamAttrib(this.locFlatRgba, 4, gl.UNSIGNED_BYTE, true, WELD_STRIDE, 20);
    if (normals) this._streamAttrib(this.locNormal, 3, gl.FLOAT, false, WELD_STRIDE, 24);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, idx);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, index, gl.STATIC_DRAW);
    gl.bindVertexArray(null);
    gl.bindBuffer(gl.ARRAY_BUFFER, null);
    m.weld = {
      vao, buf, idx, mark: m.streamMark, normals, verts: verts.length / WELD_WORDS,
      type: index.BYTES_PER_ELEMENT === 2 ? gl.UNSIGNED_SHORT : gl.UNSIGNED_INT,
    };
  }

  /* Free the shared form of `m`; `again` when a changed mesh gets another. */
  _unweld(m, again) {
    const k = m.weld;
    if (!again) m.gone = true;
    if (!k) return;
    const gl = this.gl;
    gl.deleteVertexArray(k.vao);
    gl.deleteBuffer(k.buf);
    gl.deleteBuffer(k.idx);
    m.weld = null;
    if (again) m.weldDrops = (m.weldDrops || 0) + 1;
  }
});
