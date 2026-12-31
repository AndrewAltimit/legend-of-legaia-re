/* webgl-tmd.js - WebGL2 textured TMD renderer for the WASM viewer.
 *
 * Mirrors the engine-render VRAM-mesh pipeline: a 1024x512 R16UI VRAM
 * texture, per-vertex (position, uv, cba_tsb) attributes, and a fragment
 * shader that does 4bpp/8bpp/15bpp + CLUT lookup against the VRAM texture.
 *
 * Required script load order (classic globals):
 *   1. webgl-shaders.js  - VS/FS shader sources + VRAM/FOG constants
 *   2. webgl-math.js     - matrix + placement helpers + compileProgram
 *   3. webgl-tmd.js      - this file (TmdRenderer class)
 *   4. webgl-tmd-frame-state.js     - TmdRenderer methods: fog / grade /
 *      depth-cue / lighting / occlusion / ocean state the frame draws with
 *   5. webgl-tmd-assembled-scene.js - TmdRenderer methods: scene meshes,
 *      the ground pass and renderAssembled
 *   6. webgl-tmd-blend-pool.js - TmdRenderer methods: the blend pass's
 *      pooled draws and key sort
 *
 * Files 4 to 6 add methods to the class this file declares
 * (LegaiaUtil.installMethods, site-util.js). A page that loads this file
 * loads all three, directly after it.
 *
 * Public API:
 *   const r = new TmdRenderer(canvas);
 *   r.uploadVram(vramBytes);                                   // 1MB Uint8Array
 *   r.uploadMesh(positions, uvs, cbaTsb, indices);
 *   r.render(yaw, pitch, center, radius);
 *   r.uploadSceneMesh(meshId, positions, uvs, cbaTsb, indices, flatRgba?);
 *   r.getMeshAabb(meshId);   // null until uploadSceneMesh has run
 *   r.setDistanceHaze({ enable, eyeZ, scale });               // optional
 *   r.renderAssembled(placements, worldExtent, cam);
 *   r.dispose();
 *
 * Each `placement` for `renderAssembled` is:
 *   { meshId, x, z, y?, rotY?, scale?, anchor?, model?, cue? }
 *     scale  - per-placement world-scale (defaults to MESH_SCALE).
 *     y      - optional world height for the anchor (walk-frame landmarks
 *              pass the floor-LUT height so they sit on the heightfield;
 *              omitted -> anchor on the y=0 plane). Ignored when anchor is
 *              'centroid'.
 *     anchor - 'origin' (default) uses the mesh's TMD-local origin as the
 *              placement pivot; 'centroid' first translates the mesh so
 *              its AABB centroid sits at (x, 0, z).
 *     model  - explicit column-major mat4 (Float32Array(16)) that REPLACES
 *              the whole x/y/z/rotY/scale/anchor construction. The battle FX
 *              layer passes engine-composed matrices through this so the
 *              browser cannot drift from the native `fx_cam * model`.
 *     decoCue - overworld decoration: stage retail's per-object cue
 *              (overworldDecorationCue) from the draw origin's depth.
 *     hazeDeco - world-overview decoration stamp: under setDistanceHaze it
 *              takes one IR0 from its origin and hazes toward 0xD0.
 *     nclip  - per-draw NCLIP word (setNclipCull's encoding) overriding the
 *              frame's for this draw only - the battle bodies' single-sided
 *              rule (BattleActorDrawPlan::nclip_mode) over the both-sided
 *              battle pass.
 *     meanDepth - in PSX mode the draw's prims take the depth of their
 *              ordering-table link: true or 1 the corners' mean, the key
 *              retail links a battle shell or field prim by; 1 + a
 *              DRAW_ORDER_* word on the field (2 farthest corner, 3 ten
 *              buckets nearer, 4 both). Word bit 4 (DRAW_ORDER_NEAR_CLEAN,
 *              meanDepth 7 on an NPC) keeps the ten-bucket shift on a clean
 *              frame too, per vertex.
 *     cue    - per-draw GTE depth cue { far: [r,g,b], nearZ, farZ, maxIr0 },
 *              overriding the frame-global `setDepthCue` for this draw only.
 *              The engine's `DrawCue` seam: the battle ground grid's per-stage
 *              far colour and the target-select cursor tint both ride it.
 *
 * Distance haze (setDistanceHaze({ enable, origin, eyeZ, scale })), the world
 * overview's stand-in for the overworld walk view's depth cue:
 *   enable  - draw it (renderAssembled only; every other page leaves it off).
 *   origin  - [x, y, z] virtual walk focus; the camera centre when omitted.
 *   eyeZ    - the walk eye's TRZ; scale - SZ per world unit of XZ distance.
 */

/* The overworld decoration cells' depth cue - the page twin of
 * legaia_engine_field::overworld_ground_cue::decoration_draw_cue. Retail's
 * decoration sweep (FUN_801F69D8, PROT 0901) takes one IR0 per object from
 * the camera depth of its origin, IR0 = min(max(TRZ - 0x5000, 0) >> 3,
 * 0x1000), and hazes every prim of it toward the far colour 0xD0 (the
 * dispatcher FUN_80043390 stages a1 = 0x00D0D0D0 as the far colour). TRZ
 * is the origin's clip w times the frame's clip.w-to-SZ factor (the
 * u_curve the ground cue reads); 0 - every page but the play page on an
 * overworld - is no cue. Returns a per-draw cue record (a flat blend: the
 * ramp saturates at any positive depth) or null. vp and model are
 * column-major. */
function overworldDecorationCue(vp, model, curve) {
  if (!(curve > 0)) return null;
  const w = vp[3] * model[12] + vp[7] * model[13] + vp[11] * model[14] + vp[15] * model[15];
  const trz = Math.round(w * curve);
  const ir0 = Math.min(Math.max(trz - 0x5000, 0) >> 3, 0x1000);
  if (ir0 <= 0) return null;
  const far = 0xD0 / 255;
  return { far: [far, far, far], nearZ: -1, farZ: 0, maxIr0: ir0 / 4096 };
}

/* The model program's a_uv_cba_tsb stream: per vertex [u, v, cba, tsb] as
 * four unsigned shorts, from the mesh's UV bytes (two a vertex) and its
 * CBA / TSB words (two a vertex). One attribute carries both because the
 * vertex stage sits at the sixteen-attribute minimum (see the declaration in
 * webgl-shaders.js). */
function packUvCbaTsb(uvs, cbaTsb) {
  const n = cbaTsb.length >> 1;
  const out = new Uint16Array(n * 4);
  for (let i = 0; i < n; i++) {
    out[i * 4] = uvs[i * 2];
    out[i * 4 + 1] = uvs[i * 2 + 1];
    out[i * 4 + 2] = cbaTsb[i * 2];
    out[i * 4 + 3] = cbaTsb[i * 2 + 1];
  }
  return out;
}

/* PSX semi-transparency (ABE) tail for a scene mesh's index list: bucket
 * every semi-transparent triangle (first vertex's TSB bit 15, packed by the
 * Rust mesh builders) into one of four per-ABR-mode runs appended after the
 * original indices. The opaque pass draws the original range (the fragment
 * shader defers the blending texels via u_semi_pass = 0); the blend pass
 * re-draws each tail run with the matching GL blend state. The browser
 * mirror of engine-render's psx_blend::append_semi_tail.
 *
 * Returns null when the mesh has no semi prims, so pure-opaque meshes
 * upload their index list untouched. */
function buildSemiTail(indices, cbaTsb) {
  const buckets = [[], [], [], []];
  /* Each semi prim in mesh order: its mode, its slot in its bucket and its
   * first index in the source list (the per-prim order's records). */
  const prims = [];
  for (let i = 0; i + 2 < indices.length; i += 3) {
    const tsb = cbaTsb[indices[i] * 2 + 1];
    if ((tsb & 0x8000) === 0) continue;
    const mode = (tsb >> 5) & 3;
    prims.push(mode, buckets[mode].length, i);
    buckets[mode].push(indices[i], indices[i + 1], indices[i + 2]);
  }
  let tailLen = 0;
  for (const b of buckets) tailLen += b.length;
  if (tailLen === 0) return null;
  const out = new Uint32Array(indices.length + tailLen);
  out.set(indices, 0);
  const ranges = [];
  const bucketStart = [0, 0, 0, 0];
  let at = indices.length;
  for (let mode = 0; mode < 4; mode++) {
    const b = buckets[mode];
    bucketStart[mode] = at;
    if (b.length === 0) continue;
    ranges.push({ mode, start: at, count: b.length });
    out.set(b, at);
    at += b.length;
  }
  /* [mode, first tail index, first source index] per prim. */
  const prim = new Uint32Array(prims.length);
  for (let k = 0; k < prims.length; k += 3) {
    prim[k] = prims[k];
    prim[k + 1] = bucketStart[prims[k]] + prims[k + 1];
    prim[k + 2] = prims[k + 2];
    /* `psx_blend::tsb_links_at_mean`, by prim slot; absent when none is. */
    if ((cbaTsb[indices[prims[k + 2]] * 2 + 1] & 0x4200) === 0x4200) {
      (prim.linksAtMean || (prim.linksAtMean = new Uint8Array(prims.length / 3)))[k / 3] = 1;
    }
  }
  return { indices: out, ranges, prims: prim };
}

/* A scene mesh's `u_use_flat_colors` word: 0 with no untextured half, 1
 * with one, 2 when its stream also carries the native pass's own normals
 * (`uploadSceneMesh`'s `normals`, the baked FX parts): its untextured prims
 * then light off that normal - their object-space facet - where every other
 * mesh's take the screen-space facet of their own positions. */
function flatColorsWord(m) {
  return m.hasFlat ? (m.cpuNormals ? 2 : 1) : 0;
}

/* The single-mesh blend pass's per-prim order: the page twin of
 * engine-render's psx_blend push_draw_prims / sort_blend_list /
 * coalesce_sorted, which the native window's scene pass blends every semi
 * prim through. Each prim is keyed by the clip w of its centroid (the GTE
 * avg-Z its ordering-table bucket comes from) snapped to a whole SZ, drawn
 * far to near, and an equal key (one bucket) draws later-submitted first.
 *
 * The window uploads a venue's textured and untextured halves as two
 * draws, the textured one first, so its submission order is every textured
 * prim and then every untextured one; `flatRgba` (alpha 0 = untextured)
 * splits the one page mesh the same way. Ordering by mode bucket instead
 * drew the Baka duel's additive floor glow under its fighters' subtractive
 * shadows everywhere, where retail and the window blend the glow's near
 * half after them: the glow saturated red and green, the shadow took the
 * same amount off all three, and the near floor read grey.
 *
 * Returns { prims, seq, key, order } scratch for `orderSemiPrims`, or null. */
function semiPrimOrder(tail, indices, flatRgba) {
  if (!tail || !tail.prims || tail.prims.length === 0) return null;
  const n = tail.prims.length / 3;
  const seq = new Uint32Array(n);
  const untex = (k) => !!(flatRgba && flatRgba.length && flatRgba[indices[tail.prims[k * 3 + 2]] * 4 + 3] < 128);
  let next = 0;
  for (let k = 0; k < n; k++) if (!untex(k)) seq[k] = next++;
  for (let k = 0; k < n; k++) if (untex(k)) seq[k] = next++;
  return { prims: tail.prims, seq, key: new Float64Array(n), order: new Uint32Array(n) };
}

const f32 = Math.fround;

/* `psx_blend::snap_depth_key`: the nearest whole SZ, half away from zero. */
function snapDepthKey(k) {
  return Number.isFinite(k) ? Math.sign(k) * Math.round(Math.abs(k)) : k;
}

/* `psx_blend::SemiPrim::depth_key`: the mean of the primitive's corners'
 * clip w, each floored at 0 (the GTE saturates SZ), in f32 as the window
 * computes it. A triangle that `plan` (the shared
 * `prim_near_reject::prim_corner_plan`, five words per vertex) puts in a quad
 * takes the quad's four corners - retail links a quad at its AVSZ4 mean -
 * else its own three. */
function semiPrimKey(indices, i, positions, plan, mx, my, mz, mw) {
  const a = indices[i], b = indices[i + 1], c = indices[i + 2];
  let v0 = a, v1 = b, v2 = c, v3 = -1;
  if (plan && plan.length * 3 === positions.length * 5 && plan[a * 5 + 4] === 4) {
    const r = a * 5;
    const has = (v) => plan[r] === v || plan[r + 1] === v || plan[r + 2] === v || plan[r + 3] === v;
    if (has(a) && has(b) && has(c)) {
      v0 = plan[r]; v1 = plan[r + 1]; v2 = plan[r + 2]; v3 = plan[r + 3];
    }
  }
  const w = (v) => {
    const o = v * 3;
    const k = f32(f32(f32(f32(mx * positions[o]) + f32(my * positions[o + 1])) + f32(mz * positions[o + 2])) + mw);
    return k > 0 ? k : 0;
  };
  let sum = f32(f32(w(v0) + w(v1)) + w(v2));
  if (v3 < 0) return f32(sum / 3);
  sum = f32(sum + w(v3));
  return f32(sum / 4);
}

/* `psx_blend::SemiPrim::link_entry`: the entry the primitive of the triangle
 * at `indices[i]` links at, its corners found as `semiPrimKey` finds them. */
const linkSz = new Int32Array(4);
function semiPrimEntry(indices, i, positions, plan, mx, my, mz, mw, link, atMean) {
  const a = indices[i], b = indices[i + 1], c = indices[i + 2];
  let n = 3, v0 = a, v1 = b, v2 = c, v3 = c;
  if (plan && plan.length * 3 === positions.length * 5 && plan[a * 5 + 4] === 4) {
    const r = a * 5;
    const has = (v) => plan[r] === v || plan[r + 1] === v || plan[r + 2] === v || plan[r + 3] === v;
    if (has(a) && has(b) && has(c)) {
      n = 4; v0 = plan[r]; v1 = plan[r + 1]; v2 = plan[r + 2]; v3 = plan[r + 3];
    }
  }
  const sz = (v) => {
    const o = v * 3;
    return cornerSz(mx, my, mz, mw, positions[o], positions[o + 1], positions[o + 2], link.szPerW);
  };
  linkSz[0] = sz(v0); linkSz[1] = sz(v1); linkSz[2] = sz(v2); linkSz[3] = sz(v3);
  return otEntry(linkSz, n, link.farCorner && !atMean, link.shift) + link.deeper;
}

/* The slack on an edge of the picture, as a share of w, a semi prim is judged
 * by (engine-render's `view_cull::SLACK`): more than a temporal frame's jitter. */
const SEMI_OFF_SLACK = 0.02;

/* Marks in `out` (1 a prim) each semi prim whose corners all lie outside one
 * edge of the picture under `mvp`: on no pixel, so a clean frame neither sorts
 * nor draws it (engine-render's `view_cull`). `rows` is whether the top and
 * bottom edges may be judged: not where the vertex stage bends the overworld. */
function semiPrimsOff(out, prims, indices, positions, mvp, rows) {
  const n = prims.length / 3;
  for (let k = 0; k < n; k++) {
    const i = prims[k * 3 + 2];
    let all = rows ? 31 : 7;
    for (let c = 0; c < 3 && all; c++) {
      const v = indices[i + c] * 3;
      const x = positions[v], y = positions[v + 1], z = positions[v + 2];
      const w = mvp[3] * x + mvp[7] * y + mvp[11] * z + mvp[15];
      const cx = mvp[0] * x + mvp[4] * y + mvp[8] * z + mvp[12];
      const edge = w + Math.abs(w) * SEMI_OFF_SLACK;
      let bits = 0;
      if (w <= 0) bits |= 1;
      if (cx > edge) bits |= 2;
      if (-cx > edge) bits |= 4;
      if (rows) {
        const cy = mvp[1] * x + mvp[5] * y + mvp[9] * z + mvp[13];
        if (cy > edge) bits |= 8;
        if (-cy > edge) bits |= 16;
      }
      all &= bits;
    }
    out[k] = all ? 1 : 0;
  }
  return out;
}

/* Key and sort a mesh's semi prims for this frame's `mvp` (column-major)
 * over `positions`, in f32 as the window keys them; `o.order` holds the
 * prim slots far to near. `plan` is the mesh's primitive-corner plan
 * (`m.primPlan`), or null to key each triangle on its own corners. With
 * `link` (`_linkDraw`, a frame drawn by entry) a prim keys at its entry and
 * ties on its link ordinal (`psx_blend::push_linked_draw_prims`), left in
 * `o.rank`. A prim `off` marks (semiPrimsOff) is left out of the order.
 * `keysOnly` leaves the slots in `o.order` in mesh order, for a caller that
 * sorts them with other meshes'. */
function orderSemiPrims(o, indices, positions, mvp, plan, link, off, keysOnly) {
  const n = o.seq.length;
  const slots = o.slots || (o.slots = o.order);
  let live = 0;
  const mx = f32(mvp[3]), my = f32(mvp[7]), mz = f32(mvp[11]), mw = f32(mvp[15]);
  if (link) {
    const atMean = o.prims.linksAtMean;
    const rank = o.rank || (o.rank = new Uint32Array(n));
    for (let k = 0; k < n; k++) {
      if (off && off[k]) continue;
      const i = o.prims[k * 3 + 2];
      o.key[k] = semiPrimEntry(indices, i, positions, plan, mx, my, mz, mw, link.of ? link.of(k) : link,
        !!atMean && atMean[k] === 1);
      rank[k] = link.ordinals ? link.ordinals[indices[i]] : 0;
      slots[live++] = k;
    }
    o.order = live === n ? slots : slots.subarray(0, live);
    if (keysOnly) return;
    const key = o.key;
    o.order.sort((p, q) => (key[q] - key[p]) || (rank[q] - rank[p]) || (p - q));
    return;
  }
  for (let k = 0; k < n; k++) {
    if (off && off[k]) continue;
    o.key[k] = snapDepthKey(semiPrimKey(indices, o.prims[k * 3 + 2], positions, plan, mx, my, mz, mw));
    slots[live++] = k;
  }
  o.order = live === n ? slots : slots.subarray(0, live);
  if (keysOnly) return;
  const key = o.key, seq = o.seq;
  o.order.sort((p, q) => (key[q] - key[p]) || (seq[q] - seq[p]));
}

/* Enhanced lighting's shadow maps - the native renderer's constants
 * (engine-render helpers.rs SHADOW_MAP_DIM / SHADOW_COMPARE_BIAS and
 * scene_lights.rs SHADOW_FOV / SHADOW_NEAR_FRAC / SHADOW_NEAR_MIN). */
const SHADOW_MAP_DIM = 512;
const SHADOW_COMPARE_BIAS = 0.0015;
const SHADOW_FOV = 2.1;
const SHADOW_NEAR_FRAC = 0.04;
const SHADOW_NEAR_MIN = 24.0;
/* The texture unit the shadow array lives on for the program's life. */
const SHADOW_TEX_UNIT = 4;
/* The GTE draw camera's per-instance matrices (`u_gte_inst`): a unit of
 * their own, so the vertex stage's sampler never shares unit 0 with the
 * VRAM's integer texture. */
const GTE_INST_TEX_UNIT = 5;
/* The battle stage's keys (`u_stage_keys`, webgl-stage-keys.js): a unit of
 * their own for the program's life, like the two above. */
const STAGE_KEY_TEX_UNIT = 8;
/* Words of mood at the head of the engine's lighting packet
 * (`play_lighting_frame`): the three `LightingMood::uniforms` words, then
 * `window_word` (the window glow). The light and glow counts follow. */
const MOOD_WORDS = 16;

/* The write masks and the viewport, read back from a copy the page keeps
 * rather than from the context. Chromium answers getParameter for these
 * three by a synchronous round trip to the GPU process, which waits out
 * every command queued before it; the PSX target's frame flips read the
 * masks four times a frame, and that wait was most of a PSX frame's main
 * thread. The copy follows the context's own setters (installed as own
 * properties, the way the PSX target hooks bindFramebuffer), so it holds
 * what the context holds; a restored context starts from the defaults. */
function shadowGlWriteState(gl) {
  if (gl.__writeShadow) return;
  const realColor = gl.colorMask.bind(gl);
  const realDepth = gl.depthMask.bind(gl);
  const realViewport = gl.viewport.bind(gl);
  const realGet = gl.getParameter.bind(gl);
  const s = {
    color: realGet(gl.COLOR_WRITEMASK),
    depth: realGet(gl.DEPTH_WRITEMASK),
    viewport: realGet(gl.VIEWPORT),
  };
  gl.__writeShadow = s;
  gl.colorMask = (r, g, b, a) => {
    s.color = [!!r, !!g, !!b, !!a];
    realColor(r, g, b, a);
  };
  gl.depthMask = (on) => {
    s.depth = !!on;
    realDepth(on);
  };
  gl.viewport = (x, y, w, h) => {
    s.viewport = Int32Array.of(x, y, w, h);
    realViewport(x, y, w, h);
  };
  gl.getParameter = (p) => {
    if (p === gl.COLOR_WRITEMASK) return s.color.slice();
    if (p === gl.DEPTH_WRITEMASK) return s.depth;
    if (p === gl.VIEWPORT) return Int32Array.from(s.viewport);
    return realGet(p);
  };
  gl.canvas.addEventListener('webglcontextrestored', () => {
    /* The programs and the extension object went with the old context. */
    delete gl.__parallelCompile;
    delete gl.__pendingPrograms;
    s.color = realGet(gl.COLOR_WRITEMASK);
    s.depth = realGet(gl.DEPTH_WRITEMASK);
    s.viewport = realGet(gl.VIEWPORT);
  });
}

/* Scalar and 4x4 uniform writes that store the value a uniform already
 * holds are not sent. A uniform is program state: it keeps its value across
 * draws and program switches until it is written or the program relinks, so
 * a write of the same value changes nothing the GPU draws with, and the
 * per-draw staging writes the same sampler units, flags and matrices draw
 * after draw. Each call is a trip into the command buffer.
 *
 * The copy is keyed by program and uniform name, tagged on the location as
 * it is looked up (two lookups of one name are two objects naming one
 * uniform), with an array's `[0]` folded onto its bare name. Anything the
 * copy cannot follow lets the write through: a location looked up before
 * this ran, a program not the one in use (the context refuses that write),
 * a vector or array setter (which also forgets the program's copy, since it
 * can write elements the copy holds), a relink, a restored context. */
function elideSameUniforms(gl) {
  if (gl.__uniformElide) return;
  const realUse = gl.useProgram.bind(gl);
  const realLink = gl.linkProgram.bind(gl);
  const realDelete = gl.deleteProgram.bind(gl);
  const realLoc = gl.getUniformLocation.bind(gl);
  const st = { prog: gl.getParameter(gl.CURRENT_PROGRAM), held: new WeakMap(), sent: 0, elided: 0 };
  gl.__uniformElide = st;
  const copyOf = (p) => {
    let c = st.held.get(p);
    if (!c) { c = new Map(); st.held.set(p, c); }
    return c;
  };
  gl.useProgram = (p) => { st.prog = p; realUse(p); };
  gl.linkProgram = (p) => { st.held.delete(p); realLink(p); };
  gl.deleteProgram = (p) => { st.held.delete(p); if (st.prog === p) st.prog = null; realDelete(p); };
  gl.getUniformLocation = (p, name) => {
    const loc = realLoc(p, name);
    if (loc) {
      loc.__elideProg = p;
      loc.__elideName = name.endsWith('[0]') ? name.slice(0, -3) : name;
    }
    return loc;
  };
  /* The copy this write may use, or null to send it as it is. */
  const held = (loc) => (loc && loc.__elideProg && loc.__elideProg === st.prog
    ? copyOf(st.prog) : null);
  const scalar = (name, n) => {
    const real = gl[name].bind(gl);
    gl[name] = (loc, ...v) => {
      const c = held(loc);
      if (c && v.length === n) {
        const k = loc.__elideName;
        const was = c.get(k);
        if (was && was.kind === name && was.v.every((x, i) => x === v[i])) { st.elided++; return; }
        c.set(k, { kind: name, v });
      } else if (st.prog) {
        st.held.delete(st.prog);
      }
      st.sent++;
      real(loc, ...v);
    };
  };
  for (const name of ['uniform1i', 'uniform1f', 'uniform2f', 'uniform3f', 'uniform4f']) scalar(name, +name[7]);
  const realMat = gl.uniformMatrix4fv.bind(gl);
  gl.uniformMatrix4fv = (loc, transpose, data, ...rest) => {
    const c = held(loc);
    if (c && rest.length === 0 && data && data.length === 16) {
      const k = loc.__elideName;
      const was = c.get(k);
      if (was && was.kind === 'm4' && was.t === transpose && was.v.every((x, i) => x === data[i])) {
        st.elided++;
        return;
      }
      c.set(k, { kind: 'm4', t: transpose, v: Array.from(data) });
    } else if (st.prog) {
      st.held.delete(st.prog);
    }
    st.sent++;
    realMat(loc, transpose, data, ...rest);
  };
  /* Every other uniform setter is sent, and forgets the program's copy. */
  const proto = Object.getPrototypeOf(gl);
  for (const name of Object.getOwnPropertyNames(proto)) {
    if (!name.startsWith('uniform') || name === 'uniformBlockBinding'
      || Object.prototype.hasOwnProperty.call(gl, name) || typeof gl[name] !== 'function') continue;
    const real = gl[name].bind(gl);
    gl[name] = (...a) => {
      if (st.prog) st.held.delete(st.prog);
      return real(...a);
    };
  }
  gl.canvas.addEventListener('webglcontextrestored', () => {
    st.held = new WeakMap();
    st.prog = null;
  });
}

/* The attributes of a context the scene renderer draws on. Multisampled, but
 * for one driver path that shows some of those frames as black: Chromium's
 * GLES backend resolves a multisampled canvas through
 * EXT_multisampled_render_to_texture, and NVIDIA's GLES driver loses the
 * picture there on a few frames in a hundred
 * (docs/tooling/host-drift/host-pair.md#black-copies-of-a-multisampled-canvas).
 * A context's samples are fixed at creation, so the driver is asked for
 * through a context of its own, once, and only where that path exists. */
let nvidiaGles;
function sceneContextAttributes() {
  if (nvidiaGles === undefined) {
    nvidiaGles = false;
    if (/Linux|CrOS/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent)) {
      try {
        const gl = document.createElement('canvas').getContext('webgl2');
        const info = gl && gl.getExtension('WEBGL_debug_renderer_info');
        nvidiaGles = !!info && /NVIDIA.*OpenGL ES/.test(gl.getParameter(info.UNMASKED_RENDERER_WEBGL));
        const lose = gl && gl.getExtension('WEBGL_lose_context');
        if (lose) lose.loseContext();
      } catch (e) { /* keep the multisampled context */ }
    }
  }
  return { antialias: !nvidiaGles, alpha: false };
}

class TmdRenderer {
  /* The renderer's slow first steps, started ahead of the constructor on
   * `canvas` and left to finish off the main thread: the context, and the
   * scene, glow and ocean programs compiling in parallel where the context
   * offers KHR_parallel_shader_compile. Returns a check that is true once
   * those links are done, when `new TmdRenderer(canvas)` waits on nothing
   * they cover; null with no WebGL2. A second call starts nothing new. The
   * constructor takes the same context and programs, so what it builds is
   * the same. `passes` are pass classes whose programs the first frame needs
   * as well (each a `static start(gl)`). */
  static startPrewarm(canvas, passes) {
    const gl = canvas.getContext('webgl2', sceneContextAttributes());
    if (!gl) return null;
    if (gl.__parallelCompile === undefined) {
      gl.__parallelCompile = gl.getExtension('KHR_parallel_shader_compile') || null;
    }
    /* Asked for ahead of the programs: the first ask is answered by the GPU
     * process, and behind a compile that answer takes as long as it does. */
    gl.getExtension('EXT_color_buffer_float');
    const progs = [
      startProgram(gl, VS_SRC, FS_SRC),
      startProgram(gl, GLOW_VS_SRC, GLOW_FS_SRC),
      startProgram(gl, OCEAN_VS_SRC, OCEAN_FS_SRC),
      ...(passes || []).flatMap((p) => p.start(gl)),
    ];
    /* A context that cannot be asked about a link is asked whether the GPU
     * process is through everything above. */
    if (!gl.__parallelCompile) {
      const settled = gpuSettled(gl);
      return () => [settled() ? progs.length : 0, progs.length];
    }
    return () => [progs.filter((p) => programLinked(gl, p)).length, progs.length];
  }

  /* A function that says whether the GPU process is through what this context
   * has asked of it so far. */
  startSettle() { return gpuSettled(this.gl); }

  /* The passes' started programs, their links read ahead of the first draw. */
  readStarted() { readStartedPrograms(this.gl); }

  /* Queue the scene program's first draw, a triangle of no size, and answer a
   * function that says whether the GPU process is through it. Some drivers
   * compile at a program's first draw, not at its link, and a frame that then
   * asks the context anything waits for that on the main thread. */
  startFirstDraw() {
    const gl = this.gl;
    gl.useProgram(this.program);
    /* The inputs a scene mesh draws with (`_sceneVao`): a driver may compile
     * again for a set of arrays it has not drawn before. */
    const vao = this._sceneVao();
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.attribDefaults.buf);
    this._streamAttrib(this.locPos, 3, gl.FLOAT, false, 0, 0);
    gl.enableVertexAttribArray(this.locUvCbaTsb);
    gl.vertexAttribIPointer(this.locUvCbaTsb, 4, gl.UNSIGNED_SHORT, 0, 0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    /* And into the ambient-occlusion pre-pass's kind of target
     * (webgl-ssao.js), which a driver compiles for on its own: the same
     * attachments in the same formats as `SsaoPass._ensure`'s, or the
     * compile lands on the loading screen. */
    if (gl.getExtension('EXT_color_buffer_float')) {
      const tex = gl.createTexture(), word = gl.createTexture();
      const depth = gl.createRenderbuffer(), fbo = gl.createFramebuffer();
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA32F, 1, 1);
      gl.bindTexture(gl.TEXTURE_2D, word);
      gl.texStorage2D(gl.TEXTURE_2D, 1, gl.R32F, 1, 1);
      gl.bindTexture(gl.TEXTURE_2D, null);
      gl.bindRenderbuffer(gl.RENDERBUFFER, depth);
      gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT24, 1, 1);
      gl.bindRenderbuffer(gl.RENDERBUFFER, null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT1, gl.TEXTURE_2D, word, 0);
      gl.drawBuffers([gl.COLOR_ATTACHMENT0, gl.COLOR_ATTACHMENT1]);
      gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, depth);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.deleteFramebuffer(fbo);
      gl.deleteRenderbuffer(depth);
      gl.deleteTexture(tex);
      gl.deleteTexture(word);
    }
    gl.bindVertexArray(null);
    gl.deleteVertexArray(vao);
    return gpuSettled(gl);
  }

  constructor(canvas) {
    const gl = canvas.getContext('webgl2', sceneContextAttributes());
    /* Still a throw, so every existing caller behaves exactly as before - but
     * routed through the shared notice, which puts the real cause on screen
     * first. Of the twelve construction sites only viewer.html catches this,
     * and its flat-shaded fallback is what made a missing WebGL2 context look
     * like an untextured-model bug in the renderer. See main.js. */
    if (!gl) {
      throw (window.legaiaWebgl2Failure
        ? window.legaiaWebgl2Failure()
        : new Error('WebGL2 not available'));
    }
    this.canvas = canvas;
    this.gl = gl;
    shadowGlWriteState(gl);
    elideSameUniforms(gl);

    /* A driver that counts gl_InstanceID as a vertex attribute (Firefox on
     * some GPUs: "Too many attributes (gl_InstanceID)") cannot link the full
     * program at the sixteen-attribute minimum; the fallback drops the
     * instanced runs' inputs and draws every placement on its own. */
    try {
      this.program = compileProgram(gl, VS_SRC, FS_SRC);
    } catch (e) {
      if (!/^link:/.test(e && e.message)) throw e;
      console.warn('TmdRenderer: full program did not link (' + e.message
        + '); drawing without instanced runs');
      this.program = compileProgram(gl,
        VS_SRC.replace(/^#version 300 es\n/, '#version 300 es\n#define LEGAIA_NO_INSTANCING\n'),
        FS_SRC);
    }
    this.locMvp     = gl.getUniformLocation(this.program, 'u_mvp');
    this.locModel   = gl.getUniformLocation(this.program, 'u_model');
    this.locVram    = gl.getUniformLocation(this.program, 'u_vram');
    this.locNoDisc  = gl.getUniformLocation(this.program, 'u_no_discard');
    this.locSemiPass = gl.getUniformLocation(this.program, 'u_semi_pass');
    this.locSemiMode = gl.getUniformLocation(this.program, 'u_semi_mode');
    this.locForceSemi = gl.getUniformLocation(this.program, 'u_force_semi');
    this.locFogEnable   = gl.getUniformLocation(this.program, 'u_fog_enable');
    this.locFogOrigin   = gl.getUniformLocation(this.program, 'u_fog_origin');
    this.locHazeEyeZ    = gl.getUniformLocation(this.program, 'u_haze_eye_z');
    this.locHazeScale   = gl.getUniformLocation(this.program, 'u_haze_scale');
    this.locHazeIr0     = gl.getUniformLocation(this.program, 'u_haze_ir0');
    this.locHazeFar     = gl.getUniformLocation(this.program, 'u_haze_far');
    this.locUseFlatColors = gl.getUniformLocation(this.program, 'u_use_flat_colors');
    this.locGhost   = gl.getUniformLocation(this.program, 'u_ghost');
    /* SSAO pre-pass (webgl-ssao.js, driven by renderAssembled). */
    this.locGbuf     = gl.getUniformLocation(this.program, 'u_gbuf');
    this.locGbufK    = gl.getUniformLocation(this.program, 'u_gbuf_k');
    this.locGbufView = gl.getUniformLocation(this.program, 'u_gbuf_view');
    this.locGbufGuard = gl.getUniformLocation(this.program, 'u_gbuf_guard');
    /* Battle effects over the stage by link (webgl-stage-keys.js). */
    this.locStageLink = gl.getUniformLocation(this.program, 'u_stage_link');
    this.locStageDown = gl.getUniformLocation(this.program, 'u_stage_down');
    this.locGrade   = gl.getUniformLocation(this.program, 'u_grade');
    this.locCue     = gl.getUniformLocation(this.program, 'u_cue');
    this.locCueFar  = gl.getUniformLocation(this.program, 'u_cue_far');
    this.locPalette = gl.getUniformLocation(this.program, 'u_palette');
    this.locPairFront = gl.getUniformLocation(this.program, 'u_pair_front');
    this.locNclipCull = gl.getUniformLocation(this.program, 'u_nclip_cull');
    this.locPrimMeanDepth = gl.getUniformLocation(this.program, 'u_prim_mean_depth');
    this.locCurve = gl.getUniformLocation(this.program, 'u_curve');
    this.locCurveBias = gl.getUniformLocation(this.program, 'u_curve_bias');
    this.locPrimNear = gl.getUniformLocation(this.program, 'u_prim_near');
    this.locGroundDrop = gl.getUniformLocation(this.program, 'u_ground_drop');
    this.locGteSat = gl.getUniformLocation(this.program, 'u_gte_sat');
    this.locGteDraw = gl.getUniformLocation(this.program, 'u_gte_draw');
    this.locGteMvp = gl.getUniformLocation(this.program, 'u_gte_mvp');
    this.locGteFocus = gl.getUniformLocation(this.program, 'u_gte_focus');
    this.locGteEye = gl.getUniformLocation(this.program, 'u_gte_eye');
    this.locTaaJitter = gl.getUniformLocation(this.program, 'u_taa_jitter');
    this.locOcclFocus  = gl.getUniformLocation(this.program, 'u_occl_focus');
    this.locOcclParams = gl.getUniformLocation(this.program, 'u_occl_params');
    this.locOcclAllow  = gl.getUniformLocation(this.program, 'u_occl_allow');
    this.locEclipM     = gl.getUniformLocation(this.program, 'u_eclip_m');
    this.locEclipB     = gl.getUniformLocation(this.program, 'u_eclip_b');
    this.locOcclLift   = gl.getUniformLocation(this.program, 'u_occl_lift');
    this.locPsx      = gl.getUniformLocation(this.program, 'u_psx');
    this.locTrueTexels = gl.getUniformLocation(this.program, 'u_true_texels');
    this.locDitherCut = gl.getUniformLocation(this.program, 'u_dither_cut_w');
    this.locTexFilter = gl.getUniformLocation(this.program, 'u_tex_filter');
    /* The scene pass drawn upside down (renderAssembled's `sceneFlip`). */
    this.locFlipY    = gl.getUniformLocation(this.program, 'u_flip_y');
    this.sceneFlip = null;
    this.locDynDir   = gl.getUniformLocation(this.program, 'u_dyn_dir');
    this.locLogDepthOn = gl.getUniformLocation(this.program, 'u_log_depth_on');
    /* Whole-draw far bucket (a placement's `farBucket`, the battle grid). */
    this.locFarSlice = gl.getUniformLocation(this.program, 'u_far_slice');
    this.locNearBase = gl.getUniformLocation(this.program, 'u_near_base');
    /* A coplanar-lifted draw's depth pull on a clean frame (`_stageDepthLift`). */
    this.locDepthLift = gl.getUniformLocation(this.program, 'u_depth_lift');
    /* Opt-in log-depth write (setLogDepth); off on every page but play. */
    this.logDepth = false;
    this.lastLogDepth = false;
    this.locDynColor = gl.getUniformLocation(this.program, 'u_dyn_color');
    this.locDynAmbient = gl.getUniformLocation(this.program, 'u_dyn_ambient');
    this.locDynWindow = gl.getUniformLocation(this.program, 'u_dyn_window');
    this.locLightCount = gl.getUniformLocation(this.program, 'u_light_count');
    this.locLightPr  = gl.getUniformLocation(this.program, 'u_light_pr');
    this.locLightCol = gl.getUniformLocation(this.program, 'u_light_col');
    /* Enhanced lighting's per-frame state, staged by the play page through
     * `lightingProvider(right, up)` (which asks the engine's
     * `play_lighting_frame`): the mood's four shader words, the picked
     * point lights in this page's frame, and the glow-sprite quads. null on
     * every other page - and the enable word stays 0, the identity. */
    this.lightingProvider = null;
    this.lightFrame = null;
    this.glowProgram = compileProgram(gl, GLOW_VS_SRC, GLOW_FS_SRC);
    this.locGlowMvp = gl.getUniformLocation(this.glowProgram, 'u_mvp');
    this.locGlowLogDepth = gl.getUniformLocation(this.glowProgram, 'u_log_depth_on');
    this.glowVao = gl.createVertexArray();
    this.glowBuf = gl.createBuffer();
    gl.bindVertexArray(this.glowVao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.glowBuf);
    {
      const stride = 9 * 4;
      const lp = gl.getAttribLocation(this.glowProgram, 'a_position');
      const lu = gl.getAttribLocation(this.glowProgram, 'a_uv');
      const lc = gl.getAttribLocation(this.glowProgram, 'a_color');
      gl.enableVertexAttribArray(lp);
      gl.vertexAttribPointer(lp, 3, gl.FLOAT, false, stride, 0);
      gl.enableVertexAttribArray(lu);
      gl.vertexAttribPointer(lu, 2, gl.FLOAT, false, stride, 12);
      gl.enableVertexAttribArray(lc);
      gl.vertexAttribPointer(lc, 4, gl.FLOAT, false, stride, 20);
    }
    gl.bindVertexArray(null);
    /* Enhanced lighting's point-light shadow maps (the native renderer's
     * scene-light shadow array + depth-only pass). The array texture is
     * created here, at 1x1 until a frame needs real layers, and stays bound
     * on its own unit for the program's life: a sampler2DArrayShadow left on
     * unit 0 would share it with the VRAM TEXTURE_2D, which WebGL rejects at
     * every draw. */
    this.locShadowMaps = gl.getUniformLocation(this.program, 'u_shadow_maps');
    this.locLightVp = gl.getUniformLocation(this.program, 'u_light_vp');
    this.locShadow = gl.getUniformLocation(this.program, 'u_shadow');
    this.dynShadows = true;
    this.shadowDim = 0;
    this.shadowTex = gl.createTexture();
    gl.activeTexture(gl.TEXTURE0 + SHADOW_TEX_UNIT);
    gl.bindTexture(gl.TEXTURE_2D_ARRAY, this.shadowTex);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_COMPARE_MODE, gl.COMPARE_REF_TO_TEXTURE);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_COMPARE_FUNC, gl.LEQUAL);
    gl.texImage3D(gl.TEXTURE_2D_ARRAY, 0, gl.DEPTH_COMPONENT24, 1, 1, 1, 0,
      gl.DEPTH_COMPONENT, gl.UNSIGNED_INT, null);
    gl.activeTexture(gl.TEXTURE0);
    gl.useProgram(this.program);
    gl.uniform1i(this.locShadowMaps, SHADOW_TEX_UNIT);
    gl.useProgram(null);
    this.shadowFbo = gl.createFramebuffer();
    {
      /* Bound at the main program's a_position slot so every mesh VAO
       * (built against the main program) feeds the shadow pass as is. */
      const posLoc = gl.getAttribLocation(this.program, 'a_position');
      const vs = gl.createShader(gl.VERTEX_SHADER);
      gl.shaderSource(vs, SHADOW_VS_SRC);
      gl.compileShader(vs);
      const fs = gl.createShader(gl.FRAGMENT_SHADER);
      gl.shaderSource(fs, SHADOW_FS_SRC);
      gl.compileShader(fs);
      const prog = gl.createProgram();
      gl.attachShader(prog, vs);
      gl.attachShader(prog, fs);
      gl.bindAttribLocation(prog, posLoc >= 0 ? posLoc : 0, 'a_position');
      gl.linkProgram(prog);
      gl.deleteShader(vs);
      gl.deleteShader(fs);
      this.shadowProgram = gl.getProgramParameter(prog, gl.LINK_STATUS) ? prog : null;
      this.locShadowMvp = this.shadowProgram
        ? gl.getUniformLocation(this.shadowProgram, 'u_mvp') : null;
    }
    this.lightVps = new Float32Array(16 * 8);
    this.shadowCount = 0;
    /* The two native-only render toggles, both OFF by default and both the
     * identity when off (see setPsxMode / setDynamicLighting). */
    this.psxMode = false;
    this.textureFilter = 0;
    this.dynLighting = false;
    /* What the 3D pass clears to, as linear RGBA. The default is the dark
     * ground every viewer page draws on; the play page overwrites it per
     * frame from the engine (`play_scene_clear_color`), because in a battle
     * the stage dome is a FRONT HALF and the open band above it is read as
     * sky. Hard-coding one clear here made every browser battle draw that
     * band black while the native window showed sky. */
    this.clearColor = [0.04, 0.05, 0.08, 1.0];
    /* Prologue colour grade + depth-cue ramp, staged per frame by the play
     * page (identity / off by default - no other page is affected). */
    this.gradeParams = { rgb: null, strength: 0 };
    this.cueParams = { far: null, nearZ: 0, farZ: 0, maxIr0: 0 };
    /* Prologue palette-collapse grade (the native renderer's
     * `set_palette_grade`): `mul` = the op-`4C 12` screen tint, `on` = the
     * mode flag. Off by default, so every other page draws unchanged. */
    this.paletteParams = { mul: null, on: false };
    /* Retail NCLIP winding rejection mode (the native renderer's
     * `set_backface_cull`), staged per frame by the play page. 0 = both
     * sides, the default every other page keeps. */
    this.nclipCull = 0;
    this.settleHook = null;
    this.overworldCurve = 0;
    this.overworldCurveBias = 0;
    /* Retail's per-primitive near reject for the assembled scene pass:
     * [enable, sz_per_w, ot_shift, near_otz] (setPrimNear), and the hook
     * that builds a mesh's per-vertex primitive-corner stream
     * (positions, indices) -> Float32Array of 13 floats per vertex - the
     * play page points it at the engine's prim_corner_refs. Off / null on
     * every other page. */
    this.primNear = [0, 0, 0, 0];
    this.gteSat = [0, 0, 0, 0];
    /* A widened PSX stage's width (PlayView._psxWideStage), 0 for 4:3. */
    this.psxWideStage = 0;
    /* Whether the canvas is the game's own view (false in VR). */
    this.viewStage = true;
    /* Perspective-correct texels and colours, set by a VR session
     * (vr-mode.js); off, they walk linearly in screen space as on the GPU. */
    this.trueTexels = false;
    /* The single-mesh path's link order (the dance hall's frame, as the
     * native window's prim_link_order for SceneMode::Dance): under PSX mode
     * and an engine view-projection each primitive takes its corners' mean
     * depth, so a beam linked nearer than the sign behind it draws over it. */
    this.singlePrimLink = false;
    /* Enhanced lighting reads the single mesh's face normals: no smooth
     * ones are built. The play page's minigame venues set it, whose meshes
     * the native window uploads with zero normals (the shader's word for
     * "take the face's"), and hands `singleNormals` where that mesh has its
     * own (the dance hall): used while it fits the uploaded vertices. */
    this.singleFaceNormals = false;
    this.singleNormals = null;
    /* Under that link order, the run of the single mesh's original index
     * list `[start, count]` whose records link at their farthest corner
     * (record flag 0x800, the native window's second hall draw), or null. */
    this.singleFarRange = null;
    /* The frame's primitive count where the single mesh draws by entry
     * (`setLinkEntries`), else 0. */
    this._singleLinkTotal = 0;
    this._singleDeepOn = false;
    this._singleCullOn = false;
    this._singleFlipped = false;
    /* The single mesh drawn as several placements (the play page's dance
     * hall, the native window's one draw per hall record): null, or
     * [{ start, count, psx, clean, cell, word }] over its original index
     * list, each run drawn under its own model matrix - `psx` where the link
     * order is on, `clean` (the coplanar lift) otherwise - and, under a GTE
     * draw camera, its own whole registers (`cell` for a terrain or
     * decoration cell); `word` is its link word (2 = farthest corner).
     * `singleOrderPositions` is the mesh in world space, which the blend
     * pass keys its primitives over. Supersedes `singleFarRange`. */
    this.singleDraws = null;
    this.singleOrderPositions = null;
    this._singleLinkOn = false;
    this.gteCamWords = null;
    this.gteDrawMatrix = null;
    this._gteDrawOn = false;
    /* Draw by ordering-table entry (setLinkEntries). */
    this.linkEntries = false;
    /* The field ground's depth rule (setGroundDrop); 0 = retail's buckets. */
    this.groundDrop = 0;
    this.primRefsFn = null;
    /* Camera-occlusion fade focus: the player's WORLD-space body centre
     * (draw frame, i.e. the Y-flipped coords every placement uses), staged
     * per frame by the play page via setOcclusionFocus / cleared with
     * clearOcclusionFocus. null (the default) disables the fade, so no
     * other consumer of this renderer is affected. renderAssembled
     * projects it through the same view-projection it builds for the
     * scene draws - the page never duplicates camera math. */
    this.occlFocus = null;
    this.locPos     = gl.getAttribLocation(this.program, 'a_position');
    /* The UV bytes and the CBA / TSB words in one integer attribute (see
     * a_uv_cba_tsb in webgl-shaders.js, packUvCbaTsb above). */
    this.locUvCbaTsb = gl.getAttribLocation(this.program, 'a_uv_cba_tsb');
    this.locFlatRgba = gl.getAttribLocation(this.program, 'a_flat_rgba');
    /* The continent ground's flat bucket-depth reference (see
     * overworldFlatDepth in webgl-shaders.js); -1 when the driver dropped
     * the unused attributes. */
    this.locGroundRefXz = gl.getAttribLocation(this.program, 'a_ground_ref_xz');
    this.locGroundRefY  = gl.getAttribLocation(this.program, 'a_ground_ref_y');
    /* Smoothed normals for the dynamic light; -1 if the driver dropped it. */
    this.locNormal = gl.getAttribLocation(this.program, 'a_normal');
    /* Retail's per-primitive near reject: each vertex's primitive corners
     * (see primNearRejected in webgl-shaders.js); -1 where dropped. */
    this.locPrimC = ['a_prim_c0', 'a_prim_c1', 'a_prim_c2', 'a_prim_c3']
      .map(n => gl.getAttribLocation(this.program, n));
    /* renderAssembled's instanced runs (`u_instanced`, a_inst_m0..3: each
     * instance's model columns and cue word); null where the driver dropped
     * any of them, and every placement then draws on its own. */
    this.locInstanced = gl.getUniformLocation(this.program, 'u_instanced');
    {
      const locs = ['a_inst_m0', 'a_inst_m1', 'a_inst_m2', 'a_inst_m3']
        .map(n => gl.getAttribLocation(this.program, n));
      this.locInstM = this.locInstanced && locs.every(l => l >= 0) ? locs : null;
    }
    this._initAttribDefaults();
    /* An instanced run's whole-register matrices under the GTE draw camera
     * (`u_gte_inst`, RGBA32F, five texels a row, one row per instance). */
    this.locGteInst = gl.getUniformLocation(this.program, 'u_gte_inst');
    /* A merged field-FX part run's vertices a part (u_gte_draw 3). */
    this.locPartVerts = gl.getUniformLocation(this.program, 'u_part_verts');
    if (this.locGteInst) {
      this.gteInstTex = gl.createTexture();
      gl.activeTexture(gl.TEXTURE0 + GTE_INST_TEX_UNIT);
      gl.bindTexture(gl.TEXTURE_2D, this.gteInstTex);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, 5, 1, 0, gl.RGBA, gl.FLOAT, new Float32Array(20));
      gl.activeTexture(gl.TEXTURE0);
      gl.useProgram(this.program);
      gl.uniform1i(this.locGteInst, GTE_INST_TEX_UNIT);
    }
    /* One empty texel until a battle frame needs the keys. */
    this.stageKeyTex = gl.createTexture();
    gl.activeTexture(gl.TEXTURE0 + STAGE_KEY_TEX_UNIT);
    gl.bindTexture(gl.TEXTURE_2D, this.stageKeyTex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, 1, 1, 0, gl.RGBA, gl.FLOAT, new Float32Array(4));
    gl.activeTexture(gl.TEXTURE0);
    gl.useProgram(this.program);
    gl.uniform1i(gl.getUniformLocation(this.program, 'u_stage_keys'), STAGE_KEY_TEX_UNIT);

    /* Field-character hybrid mode: when set, draws bind the per-vertex
     * a_flat_rgba colours and the FS uses them for untextured prims. Off for
     * every other consumer (scene, world map, monsters, battle characters). */
    this.useFlatColors = false;

    /* Opt-in backface culling for the single-mesh `render()` path. Off by
     * default (Legaia TMDs have inconsistent winding across the corpus, so
     * the viewer relies on the depth buffer); the dance stage turns it on -
     * retail's NCLIP pass culls the hall's inward-facing panels (the crowd
     * billboard right behind its camera) and the interior only reads
     * correctly with the same rule. Winding choice via `cullFrontFace`
     * ('cw' | 'ccw'). */
    this.cullBackfaces = false;
    this.cullFrontFace = 'ccw';

    /* Two-pass semi-transparency for the single-mesh `render()` path:
     * pass 0 draws the opaque prims, pass 1 re-draws only the ABE prims
     * (TSB bit 15) from the per-ABR-mode index tail `uploadMesh` appends
     * (`buildSemiTail`), each run under its own blend equation
     * (`_setSemiBlend`) with the depth buffer read-only - the dance hall's
     * smoke columns and spotlight glows are ABE prims that read as opaque
     * grey slabs without it, the Baka duel's drop shadows are `B - F` prims
     * that a single additive stand-in drew as pools of light, and a model
     * viewer's ABE prims (a character's or summon's see-through parts, an
     * effect's glow) draw solid. On by default; a mesh with no ABE prim
     * draws as the one pass did. `false` draws every prim opaque. */
    this.semiTwoPass = true;
    /* The single mesh's semi tail runs ({ mode, start, count }) and the
     * CBA/TSB stream it was bucketed from, kept for `updateIndices`. */
    this.singleSemiRanges = null;
    this.singleCbaTsb = null;
    /* The blend pass's per-prim order records (semiPrimOrder). */
    this.singleSemiOrder = null;
    this.singleFlatRgba = null;

    /* After-image trail for the single-mesh `render()` path (the arts page's
     * per-character tinted echoes). `{ passes: [{ positions, tint: [r,g,b],
     * alpha }], restore: Float32Array }` or null. Each pass re-draws the mesh
     * additively at a delayed pose; `restore` puts the live pose back in the
     * position buffer afterwards (MeshView only re-uploads on frame change). */
    this.ghostTrail = null;

    this.vao    = this._sceneVao();
    this.posBuf = gl.createBuffer();
    this.ctBuf  = gl.createBuffer();
    this.flatBuf = gl.createBuffer();
    this.idxBuf = gl.createBuffer();
    this.tex    = gl.createTexture();
    /* Per-mesh GL state for the assembled (multi-mesh world) path. Indexed
     * by a caller-supplied meshId (typically the kingdom pack slot). Each
     * entry holds its own VAO + buffers so we can switch meshes cheaply
     * inside a single render frame. Each entry also carries an AABB so
     * placements can opt into centroid-anchored layout instead of using
     * the TMD-local origin as the placement pivot. */
    this.sceneMeshes = new Map();

    /* Walk-view continent ground: one big heightfield mesh (per-cell
     * terrain-atlas UVs + [clut, tpage]) that textures against the same
     * VRAM as the landmark meshes. Built once per kingdom by
     * `uploadGround`, drawn by `renderAssembled` before the placement
     * loop so landmarks sit on top. `null` until uploaded. The mesh is
     * already in world coords (col*128, -lut[nibble], row*128), so it
     * draws with a fixed Y-flip model (scale 1, no offset) - the same
     * (1,-1,1) flip the placement models apply. */
    this.ground = null;
    this.groundEnable = true;

    /* Allocate the VRAM texture once (R16UI 1024x512). */
    gl.bindTexture(gl.TEXTURE_2D, this.tex);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.R16UI, VRAM_W, VRAM_H);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

    /* Distance haze (setDistanceHaze); off on every page by default. */
    this.hazeParams = { enable: 0, origin: null, eyeZ: 0, scale: 0 };

    /* Ocean plane: 4bpp indexed texture sampled with a 16-entry CLUT
     * that gets swapped every animation frame. The plane lives at
     * y = 0 and spans a single unit square in world units; per-frame
     * we multiply through u_mvp to extend it across the kingdom's
     * world extent + margin. */
    this.oceanProgram   = compileProgram(gl, OCEAN_VS_SRC, OCEAN_FS_SRC);
    this.locOceanMvp        = gl.getUniformLocation(this.oceanProgram, 'u_mvp');
    this.locOceanUvScale    = gl.getUniformLocation(this.oceanProgram, 'u_uv_scale');
    this.locOceanUvOffset   = gl.getUniformLocation(this.oceanProgram, 'u_uv_offset');
    this.locOceanColor      = gl.getUniformLocation(this.oceanProgram, 'u_color');
    this.locOceanTex        = gl.getUniformLocation(this.oceanProgram, 'u_ocean_tex');
    this.locOceanClut       = gl.getUniformLocation(this.oceanProgram, 'u_ocean_clut');
    this.locOceanTextured   = gl.getUniformLocation(this.oceanProgram, 'u_ocean_textured');
    this.locOceanSampleSize = gl.getUniformLocation(this.oceanProgram, 'u_ocean_sample_size');
    this.locOceanShade      = gl.getUniformLocation(this.oceanProgram, 'u_shade');
    this.locOceanHaze       = gl.getUniformLocation(this.oceanProgram, 'u_haze');
    this.locOceanHazeOrigin = gl.getUniformLocation(this.oceanProgram, 'u_haze_origin');
    this.locOceanPos        = gl.getAttribLocation(this.oceanProgram, 'a_position');
    this.locOceanUv         = gl.getAttribLocation(this.oceanProgram, 'a_uv_world');
    this.oceanVao           = gl.createVertexArray();
    this.oceanPosBuf        = gl.createBuffer();
    this.oceanUvBuf         = gl.createBuffer();
    this.oceanIdxBuf        = gl.createBuffer();
    gl.bindVertexArray(this.oceanVao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.oceanPosBuf);
    /* Unit quad in XZ at y=0, centred at origin (extents -0.5..+0.5). */
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([
      -0.5, 0, -0.5,
       0.5, 0, -0.5,
       0.5, 0,  0.5,
      -0.5, 0,  0.5,
    ]), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(this.locOceanPos);
    gl.vertexAttribPointer(this.locOceanPos, 3, gl.FLOAT, false, 0, 0);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.oceanUvBuf);
    /* UV matches XZ position so it's easy to compute world-space tiling. */
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([
      -0.5, -0.5,
       0.5, -0.5,
       0.5,  0.5,
      -0.5,  0.5,
    ]), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(this.locOceanUv);
    gl.vertexAttribPointer(this.locOceanUv, 2, gl.FLOAT, false, 0, 0);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.oceanIdxBuf);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER,
      new Uint16Array([0, 1, 2, 0, 2, 3]), gl.STATIC_DRAW);
    gl.bindVertexArray(null);

    /* Ocean texture: 128×256 R8UI (4bpp 256-pixel-wide tile packed 2/byte). */
    this.oceanTex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, this.oceanTex);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.R8UI, 128, 256);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.REPEAT);

    /* Ocean CLUT: 16×1 R16UI (16 BGR555 entries, rewritten per frame). */
    this.oceanClutTex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, this.oceanClutTex);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.R16UI, 16, 1);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

    /* Per-kingdom ocean override. The viewer pushes
     * `setOceanColor({ r, g, b }, enable)` once per kingdom switch so the
     * plane swaps to the captured tint without a per-frame uniform set.
     * When `setOceanAssets()` has uploaded a real texture + animation
     * frames, the textured pipeline takes over and the fallback colour
     * only matters where the CLUT samples to entry 0 (transparent). */
    this.oceanParams = {
      enable: 0,
      color: { r: 0.12, g: 0.14, b: 0.39 },  /* #1F2466, the retail fallback */
      planeY: 0.0,
      extentScale: 2.5,    /* world-extent multiplier so the quad reaches past clip */
      tileWorldSize: 256,  /* world units per ocean-texture wrap */
      /* Logical-pixel region of the texture page that holds ocean data.
       * The retail TIM uploads a 256×256 page but only the top-left
       * 96×96 holds the wave-ramp ocean tile; the rest is shared with
       * other tiles in 4bpp mode and reads as CLUT-entry-0 padding
       * inside the kingdom bundle. Tunable via setOceanAssets. */
      sampleWidth: 96,
      sampleHeight: 96,
      /* Set when setOceanAssets() has uploaded real disc data. */
      textured: false,
      animationFrames: null,   /* Uint16Array, 13×16 entries flat */
      frameCount: 0,
      currentFrame: 0,
      /* How many wall-clock seconds between animation steps. Matches
       * the live engine's tuned cadence (OCEAN_ANIM_TICKS_PER_FRAME = 6
       * sim ticks at 60 Hz = 0.1 s/frame, full 13-frame cycle ~1.3 s). */
      frameDurationSec: 6 / 60,
      lastFrameAdvanceTs: 0,
    };

    this.indexCount = 0;
  }

  /* `owner` names the source a later uploadVramRows may diff against: the
   * play page's field re-upload passes 'field'; every other caller none, so
   * a row upload after any other upload (a battle page, a minigame venue)
   * falls back to a whole one. */
  uploadVram(bytes, owner) {
    this._vramOwner = owner || null;
    const gl = this.gl;
    /* bytes is a Uint8Array of 1024*512*2 = 1,048,576. View as Uint16Array. */
    if (bytes.byteLength !== VRAM_W * VRAM_H * 2) {
      console.warn('[webgl-tmd] unexpected VRAM size:', bytes.byteLength);
    }
    const u16 = new Uint16Array(bytes.buffer, bytes.byteOffset, bytes.byteLength / 2);
    gl.bindTexture(gl.TEXTURE_2D, this.tex);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    /* The texture's contents, kept: a CLUT walk moves a few rows of the
     * megabyte, so a re-upload sends only the rows that differ. */
    const whole = VRAM_W * VRAM_H;
    let shadow = this._vramShadow;
    if (!shadow || u16.length !== whole) {
      if (u16.length === whole) {
        this._vramShadow = shadow = this._vramShadowStore || new Uint16Array(whole);
        this._vramShadowStore = shadow;
        shadow.set(u16);
      }
      gl.texSubImage2D(
        gl.TEXTURE_2D, 0,
        0, 0, VRAM_W, VRAM_H,
        gl.RED_INTEGER, gl.UNSIGNED_SHORT,
        u16,
      );
      return;
    }
    let runStart = -1;
    for (let y = 0; y <= VRAM_H; y++) {
      let differs = false;
      if (y < VRAM_H) {
        const start = y * VRAM_W, end = start + VRAM_W;
        for (let i = start; i < end; i++) {
          if (u16[i] !== shadow[i]) { differs = true; break; }
        }
      }
      if (differs) {
        if (runStart < 0) runStart = y;
      } else if (runStart >= 0) {
        const off = runStart * VRAM_W, h = y - runStart;
        gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, runStart, VRAM_W, h,
          gl.RED_INTEGER, gl.UNSIGNED_SHORT, u16, off);
        shadow.set(u16.subarray(off, off + h * VRAM_W), off);
        runStart = -1;
      }
    }
  }

  /* Rows `y0..` of the VRAM image (whole 1024-word rows) from the source
   * `owner` last sent through uploadVram: diffs those rows only against the
   * kept contents and sends the runs that differ. The caller vouches that
   * no other row moved since. Returns false, sending nothing, when the kept
   * contents are not that source's: the caller then uploads the whole image. */
  uploadVramRows(bytes, y0, owner) {
    const shadow = this._vramShadow;
    if (!shadow || !owner || this._vramOwner !== owner) return false;
    const gl = this.gl;
    const u16 = new Uint16Array(bytes.buffer, bytes.byteOffset, bytes.byteLength >> 1);
    const rows = Math.min((u16.length / VRAM_W) | 0, VRAM_H - y0);
    gl.bindTexture(gl.TEXTURE_2D, this.tex);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    let runStart = -1;
    for (let r = 0; r <= rows; r++) {
      let differs = false;
      if (r < rows) {
        const start = r * VRAM_W, at = (y0 + r) * VRAM_W;
        for (let i = 0; i < VRAM_W; i++) {
          if (u16[start + i] !== shadow[at + i]) { differs = true; break; }
        }
      }
      if (differs) {
        if (runStart < 0) runStart = r;
      } else if (runStart >= 0) {
        const off = runStart * VRAM_W, h = r - runStart;
        gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, y0 + runStart, VRAM_W, h,
          gl.RED_INTEGER, gl.UNSIGNED_SHORT, u16, off);
        shadow.set(u16.subarray(off, off + h * VRAM_W), (y0 + runStart) * VRAM_W);
        runStart = -1;
      }
    }
    return true;
  }

  /* Return the AABB this renderer computed for an uploaded scene mesh.
   * Returns null if the meshId has never been uploaded. */
  getMeshAabb(meshId) {
    const m = this.sceneMeshes.get(meshId);
    return m ? m.aabb : null;
  }

  /* Vertex count of an uploaded scene mesh (0 until uploadSceneMesh has
   * run). The sky-mesh classifier's density guard reads it: a genuine sky
   * shell is a few dozen verts stretched over kilometres, while big REAL
   * geometry (kor5's 459-vert town paving) is dense. */
  getMeshVertexCount(meshId) {
    const m = this.sceneMeshes.get(meshId);
    return m ? (m.vertexCount || 0) : 0;
  }

  /* `flatRgba` (optional): Uint8Array, 4 bytes per vertex
   * [r, g, b, textured_flag] - the prim's PSX packet colour plus which job it
   * does. Textured verts (flag 255) MODULATE their texel by it
   * (`texel * colour / 128`, retail's whole lighting model); untextured verts
   * (flag 0) are FILLED with it. Omit it only for geometry that has no packet
   * colour at all (a generated heightfield): the attribute then falls back to
   * the neutral 0x80 constant and the draw is `texel * 1.0`. */
  uploadMesh(positions, uvs, cbaTsb, indices, flatRgba, groundRefs) {
    const gl = this.gl;
    gl.bindVertexArray(this.vao);

    /* Optional ground cells, 8 floats a vertex (engine-render's flat refs,
     * `[x0, z0, x1, z1, y00, y10, y01, y11]`; zeros off the ground): a cell
     * then stands at its ordering-table bucket, as the native window's
     * `upload_vram_mesh_with_flat_refs` draws it, and what links on it (the
     * fishing pond's rings) draws over it. Without them the attributes read
     * zeros: no vertex is a ground cell. */
    const locXz = this.locGroundRefXz, locY = this.locGroundRefY;
    if (locXz >= 0 && locY >= 0) {
      if (groundRefs && groundRefs.length === (positions.length / 3) * 8) {
        if (!this.groundRefBuf) this.groundRefBuf = gl.createBuffer();
        gl.bindBuffer(gl.ARRAY_BUFFER, this.groundRefBuf);
        gl.bufferData(gl.ARRAY_BUFFER, groundRefs, gl.DYNAMIC_DRAW);
        this._streamAttrib(locXz, 4, gl.FLOAT, false, 32, 0);
        this._streamAttrib(locY, 4, gl.FLOAT, false, 32, 16);
      } else {
        this._defaultAttrib(locXz);
        this._defaultAttrib(locY);
      }
    }

    gl.bindBuffer(gl.ARRAY_BUFFER, this.posBuf);
    gl.bufferData(gl.ARRAY_BUFFER, positions, gl.DYNAMIC_DRAW);
    gl.enableVertexAttribArray(this.locPos);
    gl.vertexAttribPointer(this.locPos, 3, gl.FLOAT, false, 0, 0);

    /* UV bytes and CBA / TSB words, one u16x4 integer stream. */
    gl.bindBuffer(gl.ARRAY_BUFFER, this.ctBuf);
    gl.bufferData(gl.ARRAY_BUFFER, packUvCbaTsb(uvs, cbaTsb), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(this.locUvCbaTsb);
    gl.vertexAttribIPointer(this.locUvCbaTsb, 4, gl.UNSIGNED_SHORT, 0, 0);

    /* Optional per-vertex flat colours (normalised u8 → 0..1). */
    this.useFlatColors = !!(flatRgba && flatRgba.length && this.locFlatRgba >= 0);
    if (this.useFlatColors) {
      gl.bindBuffer(gl.ARRAY_BUFFER, this.flatBuf);
      gl.bufferData(gl.ARRAY_BUFFER, flatRgba, gl.STATIC_DRAW);
      this._streamAttrib(this.locFlatRgba, 4, gl.UNSIGNED_BYTE, true, 0, 0);
    } else {
      this._defaultAttrib(this.locFlatRgba);
    }

    /* The original index range, then the per-ABR-mode semi tail the
     * two-pass draw blends from (the opaque pass draws the original range). */
    this.singleCbaTsb = cbaTsb;
    this.singleFlatRgba = this.useFlatColors ? flatRgba : null;
    const tail = buildSemiTail(indices, cbaTsb);
    this.singleSemiRanges = tail ? tail.ranges : null;
    this.singleSemiOrder = semiPrimOrder(tail, indices, this.singleFlatRgba);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.idxBuf);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, tail ? tail.indices : indices, gl.STATIC_DRAW);

    this.indexCount = indices.length;
    this.posByteLength = positions.byteLength;
    this._singleLastPos = null;
    gl.bindVertexArray(null);
    /* The single-mesh path's normal record (see _ensureNormals). */
    if (!this.single) this.single = { vao: this.vao, normBuf: null };
    this.single.cpuPositions = positions;
    this.single.cpuIndices = indices;
    this.single.cpuFlat = (flatRgba && flatRgba.length) ? flatRgba : null;
    this.single.normalsDirty = true;
    this._singlePrimRefs();
  }

  /* The single mesh's original index range, with its farthest-corner run
   * (`singleFarRange`) under link word 2 where the link order is on: the
   * native window draws those records as a draw of their own with
   * DRAW_ORDER_FAR_CORNER. The uniform goes back to word 1 after. */
  _drawSingleOpaque() {
    const gl = this.gl;
    if (this.singleDraws) {
      for (const d of this.singleDraws) {
        if (!(d.count > 0)) continue;
        this._stageSingleDraw(d);
        gl.drawElements(gl.TRIANGLES, d.count, gl.UNSIGNED_INT, d.start * 4);
      }
      this._stageSingleDraw(null);
      return;
    }
    const far = this.singleFarRange;
    const n = this.indexCount;
    if (!this._singleLinkOn || !far || !(far[1] > 0) || !this.locPrimMeanDepth) {
      gl.drawElements(gl.TRIANGLES, n, gl.UNSIGNED_INT, 0);
      return;
    }
    const start = Math.min(far[0], n);
    const end = Math.min(far[0] + far[1], n);
    if (start > 0) gl.drawElements(gl.TRIANGLES, start, gl.UNSIGNED_INT, 0);
    gl.uniform1f(this.locPrimMeanDepth, 2);
    if (end > start) gl.drawElements(gl.TRIANGLES, end - start, gl.UNSIGNED_INT, start * 4);
    gl.uniform1f(this.locPrimMeanDepth, 1);
    if (n > end) gl.drawElements(gl.TRIANGLES, n - end, gl.UNSIGNED_INT, end * 4);
  }

  /* One placement of the single mesh (`singleDraws`) up: its model, its
   * whole registers under a GTE draw camera and its link word; `null` puts
   * the mesh's own identity placement back. `render` leaves the frame's
   * view-projection and GTE state in `_singleMvp` / `_singleGteOn`. */
  _stageSingleDraw(d) {
    const gl = this.gl;
    const model = d ? (this._singleLinkOn ? d.psx : d.clean) : IDENTITY4;
    gl.uniformMatrix4fv(this.locModel, false, model);
    if (this._singleGteOn) this._stageGteDraw(this._singleMvp, model, !!(d && d.cell));
    if (this._singleLinkOn && this.locPrimMeanDepth) {
      gl.uniform1f(this.locPrimMeanDepth, (d && d.word ? d.word : 1) + (this._singleLinkTotal ? 64 : 0));
    } else if (this.locPrimMeanDepth) {
      /* A clean frame keeps per-pixel depth but for a run marked with the
       * near shift (DRAW_ORDER_NEAR_CLEAN, `cleanWord` 5). */
      gl.uniform1f(this.locPrimMeanDepth, d && d.cleanWord ? d.cleanWord : 0);
    }
    /* A run at the table's deep end, behind everything else on the frame (the
     * native window's draw under `pin_to_far_bucket`). */
    const deep = !!(d && d.deep && this._singleLinkOn);
    if (this.locFarSlice && deep !== this._singleDeepOn) {
      gl.uniform1i(this.locFarSlice, deep ? 1 : 0);
      this._singleDeepOn = deep;
    }
    /* A run whose back faces retail's NCLIP drops, in a frame that culls none
     * of its own: the field pass's parity, as the dance hall's cull takes. */
    const culled = !!(d && d.culled);
    if (culled !== this._singleCullOn) {
      if (culled) {
        gl.enable(gl.CULL_FACE);
        gl.frontFace(gl.CW);
        gl.cullFace(this._singleFlipped ? gl.FRONT : gl.BACK);
      } else {
        gl.disable(gl.CULL_FACE);
        gl.frontFace(gl.CCW);
      }
      this._singleCullOn = culled;
    }
  }

  /* How the single mesh's semi prims link (`_linkDraw`), per blend-pass
   * primitive where `drawOf` names each one's placement. */
  _singleLinks(drawOf) {
    const of = (word) => {
      const order = (word || 1) - 1;
      return {
        base: 0, deeper: (order & 2) ? -10 : 0, farCorner: !!(order & 1),
        szPerW: this.primNear[1], shift: this.primNear[2] | 0,
        ordinals: this.single.primLinks.ordinals,
      };
    };
    const link = of(1);
    if (drawOf) {
      const per = this.singleDraws.map((d) => of(d.word));
      link.of = (k) => per[drawOf[k]] || link;
    }
    return link;
  }

  /* The `singleDraws` placement each blend-pass primitive of `o`
   * (`semiPrimOrder`) belongs to, by the source index it starts at; cached
   * on the order scratch for the draw list it was built against. */
  _singleSemiDraws(o) {
    const draws = this.singleDraws;
    if (!draws || !o) return null;
    if (o.drawsFor === draws && o.drawOf) return o.drawOf;
    const n = o.seq.length;
    const of = new Int32Array(n);
    for (let k = 0; k < n; k++) {
      const i = o.prims[k * 3 + 2];
      let lo = 0, hi = draws.length - 1, at = -1;
      while (lo <= hi) {
        const mid = (lo + hi) >> 1;
        if (draws[mid].start <= i) { at = mid; lo = mid + 1; } else hi = mid - 1;
      }
      of[k] = at >= 0 && i < draws[at].start + draws[at].count ? at : -1;
    }
    o.drawOf = of;
    o.drawsFor = draws;
    return of;
  }

  /* Rebuild the single mesh's primitive-corner stream (`_bindPrimRefs`) for
   * its link order; a no-op unless `singlePrimLink` is on. */
  _singlePrimRefs(span) {
    const m = this.single;
    if (!this.singlePrimLink || !m || !m.cpuPositions || !m.cpuIndices) return;
    const gl = this.gl;
    gl.bindVertexArray(this.vao);
    this._bindPrimRefs(m, m.cpuPositions, m.cpuIndices, span);
    gl.bindVertexArray(null);
  }

  /* GL blend state for one PSX ABR semi-transparency mode (B = backbuffer,
   * F = fragment): 0 = 0.5B + 0.5F, 1 = B + F, 2 = B - F, 3 = B + 0.25F.
   * Constant-alpha factors carry the 0.5 / 0.25 weights, so no shader
   * pre-scale is needed. In PSX mode the blend pass writes its mode's term
   * of the GPU's 5-bit result instead (engine-render's psx_blend, "The
   * GPU's 5-bit arithmetic"): the foreground adds at one and mode 0's
   * background takes 0.4985. `modeLoc` is the bound program's u_semi_mode,
   * which learns the mode (-1 off PSX mode); a caller drawing through
   * another program passes its own. Same table as engine-render's
   * psx_blend. Shared by the single-mesh two-pass draw, `renderAssembled`'s
   * blend pass and the screen-primitive pass. */
  _setSemiBlend(mode, modeLoc) {
    const gl = this.gl;
    const psx = !!this.psxMode;
    gl.blendEquation(mode === 2 ? gl.FUNC_REVERSE_SUBTRACT : gl.FUNC_ADD);
    if (psx && mode === 0) {
      gl.blendColor(0, 0, 0, 0.4985);
      gl.blendFunc(gl.ONE, gl.CONSTANT_ALPHA);
    } else if (psx) {
      gl.blendFunc(gl.ONE, gl.ONE);
    } else if (mode === 0) {
      gl.blendColor(0, 0, 0, 0.5);
      gl.blendFunc(gl.CONSTANT_ALPHA, gl.ONE_MINUS_CONSTANT_ALPHA);
    } else if (mode === 3) {
      gl.blendColor(0, 0, 0, 0.25);
      gl.blendFunc(gl.CONSTANT_ALPHA, gl.ONE);
    } else {
      gl.blendFunc(gl.ONE, gl.ONE);
    }
    if (modeLoc) gl.uniform1i(modeLoc, psx ? mode : -1);
  }

  /* Replace just the position buffer in-place (DYNAMIC_DRAW). For animation:
   * UVs / CBA-TSB / indices stay the same per-frame, only positions change.
   * `positions` must match the byte length of the last `uploadMesh` call. */
  updatePositions(positions) {
    const gl = this.gl;
    if (positions.byteLength !== this.posByteLength) return;
    /* Against the last upload (a copy: the play page poses into the array
     * it hands over): a pose that moved nothing sends nothing, since the
     * buffer, the corner stream and the normals already hold its answer,
     * and one that moved some vertices (the dance hall's bodies, its hall
     * still) re-sends only their span and the corners that read them. */
    const last = this._singleLastPos;
    const span = last && last.length === positions.length ? changedVertexSpan(last, positions) : undefined;
    if (span === null) {
      if (this.single) this.single.cpuPositions = positions;
      return;
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, this.posBuf);
    if (span) {
      gl.bufferSubData(gl.ARRAY_BUFFER, span[0] * 12, positions, span[0] * 3, (span[1] - span[0]) * 3);
      last.set(positions.subarray(span[0] * 3, span[1] * 3), span[0] * 3);
    } else {
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, positions);
      this._singleLastPos = Float32Array.from(positions);
    }
    if (this.single) {
      this.single.cpuPositions = positions;
      this.single.normalsDirty = true;
    }
    this._singlePrimRefs(span);
  }

  /* Replace just the ground cells of the last `uploadMesh` that carried
   * them: a ground whose corners move by the frame (the pond's swell) links
   * at the corners it is drawn at, as the native window's per-frame upload
   * does. A length that does not fit the last upload is refused. */
  updateGroundRefs(groundRefs) {
    if (!groundRefs || !this.groundRefBuf || groundRefs.length * 3 !== this.posByteLength * 2) return;
    const gl = this.gl;
    gl.bindBuffer(gl.ARRAY_BUFFER, this.groundRefBuf);
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, groundRefs);
  }

  /* Replace just the index buffer of the last `uploadMesh` (the vertex
   * streams stay). For a scene that draws a per-frame subset of its
   * triangles - the dance hall, cut to what the PSX GPU draws from the
   * frame's eye. */
  updateIndices(indices) {
    const gl = this.gl;
    const tail = this.singleCbaTsb ? buildSemiTail(indices, this.singleCbaTsb) : null;
    this.singleSemiRanges = tail ? tail.ranges : null;
    this.singleSemiOrder = semiPrimOrder(tail, indices, this.singleFlatRgba);
    gl.bindVertexArray(this.vao);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.idxBuf);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, tail ? tail.indices : indices, gl.DYNAMIC_DRAW);
    gl.bindVertexArray(null);
    this.indexCount = indices.length;
    if (this.single) {
      this.single.cpuIndices = indices;
      this.single.normalsDirty = true;
    }
    this._singlePrimRefs();
  }

  /* center: [cx, cy, cz]; radius: bounding-sphere half-extent;
   * distance: camera distance in unit-radius units (default 2.5);
   * panX/panY: view-space pan in unit-radius units (default 0);
   * fovY (optional, radians): vertical field of view (default 1.2). */
  render(yaw, pitch, distance, panX, panY, center, radius, fovY) {
    const gl = this.gl;
    const w = this.canvas.width;
    const h = this.canvas.height;
    gl.viewport(0, 0, w, h);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    /* Legaia TMDs have inconsistent winding; by default let the depth buffer
     * sort it out. Consumers that need retail's NCLIP cull opt in. */
    if (this.cullBackfaces) {
      gl.enable(gl.CULL_FACE);
      gl.cullFace(gl.BACK);
      gl.frontFace(this.cullFrontFace === 'cw' ? gl.CW : gl.CCW);
    } else {
      gl.disable(gl.CULL_FACE);
    }
    gl.clearColor(this.clearColor[0], this.clearColor[1], this.clearColor[2], this.clearColor[3]);
    /* A minigame venue that builds on an earlier frame (the Baka duel's
     * secret rungs arm the casts' wash) loads it here, as renderAssembled
     * does, and its backdrop primitives go under the mesh. */
    gl.clear(this.loadFrameHook && this.loadFrameHook()
      ? gl.DEPTH_BUFFER_BIT
      : gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    if (this.preSceneHook) {
      const hook = this.preSceneHook;
      this.preSceneHook = null;
      try { hook(); } catch (e) { /* presentation-only */ }
      gl.viewport(0, 0, w, h);
      gl.enable(gl.DEPTH_TEST);
      gl.depthFunc(gl.LEQUAL);
      gl.depthMask(true);
      gl.disable(gl.BLEND);
      if (this.cullBackfaces) gl.enable(gl.CULL_FACE);
      else gl.disable(gl.CULL_FACE);
    }

    if (this.indexCount === 0) return;

    /* `mvpOverride` (a column-major Float32Array(16)), when a caller sets
     * one, replaces the orbit framing for this draw: a page whose engine
     * hands it a ready view-projection (the Baka duel's arena camera) draws
     * through it instead of re-framing the mesh. */
    const mvp = this.mvpOverride
      || buildMvp(yaw, pitch, distance, panX, panY, center, radius, w, h, fovY);

    /* Enhanced lighting's packet for this frame, as renderAssembled stages
     * it: without it a minigame venue drew under the last field frame's, the
     * walked-in town's lamps shining on the fishing pond. */
    this._stageLighting(mvp);

    gl.useProgram(this.program);
    gl.uniformMatrix4fv(this.locMvp, false, mvp);
    gl.uniformMatrix4fv(this.locModel, false, IDENTITY4);
    /* The GTE draw camera (`setGteCamera`) reaches only a draw under an
     * engine view-projection - the play page's dance hall and Baka duel,
     * whose frame stages it as the native window's `active_gte_camera` does
     * for those venues: the one mesh, world space under the identity model,
     * takes the whole registers of that camera. */
    const gteOn = !!(this.mvpOverride && this.gteDrawMatrix);
    this._stageGteFrame(gteOn);
    if (gteOn) this._stageGteDraw(mvp, IDENTITY4, false);
    this._singleMvp = mvp;
    this._singleGteOn = gteOn;
    /* The single-mesh viewer never bends (the curve is an overworld
     * scene-pass term, staged by renderAssembled). */
    if (this.locCurve) gl.uniform1f(this.locCurve, 0);
    /* Nor near-reject: another scene-pass word on the shared program, whose
     * scale lanes alone an entry-linked frame reads. */
    if (this.locPrimNear) {
      const p = this.mvpOverride && !(this.primNear[0] > 0) ? this.primNear : [0, 0, 0, 0];
      gl.uniform4f(this.locPrimNear, p[0], p[1], p[2], p[3]);
    }
    if (this.locGroundDrop) gl.uniform1f(this.locGroundDrop, 0);
    /* The link order (`singlePrimLink`): the corners' mean, word 1, only
     * under PSX mode and an engine view-projection, on a mesh whose corner
     * stream is bound; per-pixel depth otherwise (the uniform persists on
     * the shared program). */
    if (this.locPrimMeanDepth) {
      const link = this.singlePrimLink && !!this.psxMode && !!this.mvpOverride
        && !!(this.single && this.single.hasPrimRefs);
      /* A frame drawn by entry: the one mesh is the frame's
       * whole link list, its primitives in order from place 0 (`_meanWord`
       * with a base of 0). */
      const links = link && this.linkEntries && this.primNear[1] > 0
        ? this.single.primLinks : null;
      this._singleLinkTotal = links ? Math.max(links.count, 1) : 0;
      gl.uniform1f(this.locPrimMeanDepth, link ? (links ? 65 : 1) : 0);
      this._singleLinkOn = link;
    }
    /* A linked primitive's one depth is a view depth (`v_depth_w`), which only
     * the log-of-w scale writes; per-pixel depth keeps the rasterised one.
     * `lastLogDepth` tells the passes over this frame which scale it wrote:
     * left at the field's, the dancers' drop shadows tested log depths
     * against rasterised ones and lay over their shoes. */
    const cleanNear = !this._singleLinkOn && !!this.singleDraws
      && this.singleDraws.some((d) => d.cleanWord);
    this.lastLogDepth = !!((this._singleLinkOn || cleanNear) && this.logDepth && this.locPrimMeanDepth);
    if (this.locLogDepthOn) gl.uniform1i(this.locLogDepthOn, this.lastLogDepth ? 1 : 0);
    /* The GTE's register limits (the same scene-pass staging): only a draw
     * under an engine view-projection takes the frame's word - the play
     * page's dance hall and Baka duel, whose frame stages it from the shared
     * `camera_frame::gte_saturation` as the native window's
     * `set_gte_saturation` does for those venues (zero for every other mode,
     * and on a page that never stages one). The orbit framing has no GTE. */
    if (this.locGteSat) {
      const g = this.mvpOverride && this.gteSat ? this.gteSat : null;
      gl.uniform4f(this.locGteSat, g ? g[0] : 0, g ? g[1] : 0, this._singleLinkTotal, this._stageWidth(w, h));
    }
    if (this.locTaaJitter) gl.uniform2f(this.locTaaJitter, 0, 0);
    /* Nor does it NCLIP-reject: `u_nclip_cull` is a scene-pass word too
     * (renderAssembled stages `nclipCull`), and the uniform persists on the
     * shared program. Left at the field's `2`, the play page's in-world
     * minigames (the Muscle Dome's arena shell, drawn through this path
     * after a field frame) lost every front-facing wall fragment - the
     * dome read as a bare dirt floor. */
    if (this.locNclipCull) gl.uniform1i(this.locNclipCull, 0);
    /* The prologue grade / palette collapse / depth cue are scene-pass
     * state of the same kind (play-app stages them per field frame and only
     * renderAssembled pushes them): stage the identity so a field's grade
     * or cue cannot tint a minigame drawn here. Every other page leaves the
     * params at their identity defaults, so this is a no-op there. */
    if (this.locGrade) gl.uniform4f(this.locGrade, 1, 1, 1, 0);
    if (this.locPalette) gl.uniform4f(this.locPalette, 1, 1, 1, 0);
    this._setCue(null);
    /* The far face of a sheet modelled twice goes by this matrix's own
     * parity. An engine view-projection under PSX mode judges every
     * primitive's winding itself, and `keepTwins` (the play page's
     * No enhancements) draws both faces. */
    gl.uniform1i(this.locPairFront, this.mvpOverride && (this.psxMode || this.keepTwins)
      ? 2 : mvpTurnsWinding(mvp) ? 1 : 0);
    gl.uniform1i(this.locNoDisc, 0);  /* per-mesh inspector: keep cutout discard */
    /* Single-mesh inspector: legacy single pass (no semi-transparency defer,
     * ABE prims draw opaque) - only renderAssembled runs the blend pass. */
    gl.uniform1i(this.locSemiPass, -1);
    /* Untextured-fill branch: untextured prims are filled from their vertex
     * colour. Set explicitly every frame (the uniform persists on the shared
     * program). The textured path's packet modulation is unconditional. */
    gl.uniform1i(this.locUseFlatColors, this.useFlatColors ? 1 : 0);
    /* Ghost tint OFF for the opaque pose (the trail pass sets it per echo). */
    gl.uniform4f(this.locGhost, 0, 0, 0, 0);
    /* Occlusion fade OFF on the single-mesh inspector path (uniforms
     * persist on the shared program; a play-page focus must not leak). */
    gl.uniform4f(this.locOcclFocus, 0, 0, 0, 0);
    /* PSX rasterisation + dynamic light (identity unless a page opted in). */
    this._applyRenderToggles(w, h);
    if (this.single) {
      const pos = this.single.cpuPositions;
      const have = this.single.cpuNormals;
      const own = this.singleNormals;
      let want = null;
      if (this.singleFaceNormals && pos) {
        if (own && own.length === pos.length) want = own;
        else want = have && have !== own && have.length === pos.length ? have : new Float32Array(pos.length);
      }
      if (want !== (have || null)) {
        this.single.cpuNormals = want;
        this.single.normalsDirty = true;
      }
    }
    this._ensureNormals(this.single);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.tex);
    gl.uniform1i(this.locVram, 0);

    /* Upside down on the play page's PSX native target, as renderAssembled
     * draws (`sceneFlip`): the window's fill rule on every edge. Mirroring y
     * turns every winding over, so an opted-in cull culls the front-facing
     * side instead; the winding stays, so gl_FrontFacing turns over with it
     * and the shader's frontFacing() turns it back. */
    const flipped = !!this.sceneFlip && this.sceneFlip.begin();
    this._singleFlipped = flipped;
    if (this.locFlipY) gl.uniform1i(this.locFlipY, flipped ? 1 : 0);
    if (flipped && this.cullBackfaces) gl.cullFace(gl.FRONT);

    gl.bindVertexArray(this.vao);
    /* The opaque pass tests strictly, as renderAssembled's does: on an exact
     * tie the primitive drawn first keeps the pixel, so a venue body's two
     * coplanar faces (a Baka fighter's crest) resolve as on the window. */
    gl.depthFunc(gl.LESS);
    if (this.semiTwoPass) {
      /* Pass 0: opaque prims only. */
      gl.uniform1i(this.locSemiPass, 0);
      gl.disable(gl.BLEND);
      this._drawSingleOpaque();
      gl.depthFunc(gl.LEQUAL);
      /* Pass 1: each ABR mode's run of ABE prims under that mode's blend
       * equation, depth-tested but not depth-written - engine-render's
       * per-mode blend pipelines (`psx_blend::blend_state`). */
      if (this.singleSemiRanges) {
        gl.uniform1i(this.locSemiPass, 1);
        gl.enable(gl.BLEND);
        gl.depthMask(false);
        const o = this.singleSemiOrder;
        const single = this.single;
        if (o && single && single.cpuPositions && single.cpuIndices) {
          /* Far to near per prim, a run per stretch of one mode contiguous
           * in its bucket (semiPrimOrder). */
          /* The corner plan names each split quad (semiPrimKey); one
           * wasm call per index list, where the page has the hook. */
          if (this.primPlanFn && single.primPlanFor !== single.cpuIndices) {
            try { single.primPlan = this.primPlanFn((single.cpuPositions.length / 3) | 0, single.cpuIndices); } catch (_) { single.primPlan = null; }
            single.primPlanFor = single.cpuIndices;
          }
          /* A mesh drawn as several placements keys its primitives in
           * world space, and each run stays inside one placement. */
          const drawOf = this._singleSemiDraws(o);
          const keyPos = drawOf && this.singleOrderPositions
            && this.singleOrderPositions.length === single.cpuPositions.length
            ? this.singleOrderPositions : single.cpuPositions;
          orderSemiPrims(o, single.cpuIndices, keyPos, mvp, single.primPlan,
            this._singleLinkTotal ? this._singleLinks(drawOf) : null);
          let bound = -1;
          let boundDraw = -2;
          for (let j = 0; j < o.order.length;) {
            const k = o.order[j];
            const mode = o.prims[k * 3];
            const start = o.prims[k * 3 + 1];
            const dk = drawOf ? drawOf[k] : -1;
            let count = 3;
            for (j++; j < o.order.length; j++) {
              const e = o.order[j];
              if (o.prims[e * 3] !== mode || o.prims[e * 3 + 1] !== start + count) break;
              if (drawOf && drawOf[e] !== dk) break;
              count += 3;
            }
            if (mode !== bound) {
              this._setSemiBlend(mode, this.locSemiMode);
              bound = mode;
            }
            if (drawOf && dk !== boundDraw) {
              this._stageSingleDraw(dk >= 0 ? this.singleDraws[dk] : null);
              boundDraw = dk;
            }
            gl.drawElements(gl.TRIANGLES, count, gl.UNSIGNED_INT, start * 4);
          }
          if (drawOf) this._stageSingleDraw(null);
        } else {
          for (const r of this.singleSemiRanges) {
            this._setSemiBlend(r.mode, this.locSemiMode);
            gl.drawElements(gl.TRIANGLES, r.count, gl.UNSIGNED_INT, r.start * 4);
          }
        }
        gl.blendEquation(gl.FUNC_ADD);
        gl.depthMask(true);
        gl.disable(gl.BLEND);
      }
      gl.uniform1i(this.locSemiPass, -1);
    } else {
      gl.uniform1i(this.locSemiPass, -1);
      this._drawSingleOpaque();
      gl.depthFunc(gl.LEQUAL);
    }

    /* After-image trail: re-draw the mesh at each delayed pose, tinted and
     * additive (PSX ABE mode 1 - the retail arts after-image is a delayed
     * mesh copy drawn as a semi-transparent prim). Depth-tested against the
     * opaque pose but not depth-written, so echoes never occlude it. */
    const trail = this.ghostTrail;
    if (trail && trail.passes && trail.passes.length) {
      gl.enable(gl.BLEND);
      gl.blendEquation(gl.FUNC_ADD);
      gl.blendFunc(gl.ONE, gl.ONE);
      gl.depthMask(false);
      /* Strictly-nearer depth test: where an echo coincides with the live
       * pose (equal depth) it is rejected, so the character stays readable
       * and the tint only builds where the delayed pose has separated -
       * matching the retail look of a trail *behind* the motion. */
      gl.depthFunc(gl.LESS);
      gl.uniform1i(this.locSemiPass, -1);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.posBuf);
      /* The echoes overwrite the buffer: the next updatePositions sends whole. */
      this._singleLastPos = null;
      for (const p of trail.passes) {
        if (!p.positions || p.positions.byteLength !== this.posByteLength) continue;
        gl.bufferSubData(gl.ARRAY_BUFFER, 0, p.positions);
        gl.uniform4f(this.locGhost, p.tint[0], p.tint[1], p.tint[2], p.alpha);
        gl.drawElements(gl.TRIANGLES, this.indexCount, gl.UNSIGNED_INT, 0);
      }
      gl.uniform4f(this.locGhost, 0, 0, 0, 0);
      gl.depthMask(true);
      gl.depthFunc(gl.LEQUAL);
      gl.disable(gl.BLEND);
      /* Put the live pose back - MeshView only re-uploads on frame change. */
      if (trail.restore && trail.restore.byteLength === this.posByteLength) {
        gl.bufferSubData(gl.ARRAY_BUFFER, 0, trail.restore);
      }
    }
    gl.bindVertexArray(null);
    if (flipped) {
      this.sceneFlip.end(true);
      if (this.locFlipY) gl.uniform1i(this.locFlipY, 0);
      gl.cullFace(gl.BACK);
    }
    /* The winding goes back with the cull. The scene pass reads gl_FrontFacing
     * for retail's NCLIP (`nclipCull`) and states no winding of its own, so a
     * `cullFrontFace: 'cw'` left behind (the dance hall) inverts the field's
     * cull for the rest of the session: the ground gone, the bodies inside out. */
    gl.disable(gl.CULL_FACE);
    gl.frontFace(gl.CCW);
  }

  dispose() {
    const gl = this.gl;
    this.clearScene();
    if (this.ground) {
      gl.deleteVertexArray(this.ground.vao);
      gl.deleteBuffer(this.ground.posBuf);
      gl.deleteBuffer(this.ground.ctBuf);
      gl.deleteBuffer(this.ground.refBuf);
      gl.deleteBuffer(this.ground.idxBuf);
      this.ground = null;
    }
    gl.deleteProgram(this.program);
    gl.deleteVertexArray(this.vao);
    gl.deleteBuffer(this.posBuf);
    gl.deleteBuffer(this.ctBuf);
    gl.deleteBuffer(this.idxBuf);
    gl.deleteTexture(this.tex);
    gl.deleteProgram(this.oceanProgram);
    gl.deleteVertexArray(this.oceanVao);
    gl.deleteBuffer(this.oceanPosBuf);
    gl.deleteBuffer(this.oceanUvBuf);
    gl.deleteBuffer(this.oceanIdxBuf);
    gl.deleteTexture(this.oceanTex);
    gl.deleteTexture(this.oceanClutTex);
  }
}

/* One TmdRenderer kept with its canvas, for a page that shows one model (or
 * scene) after another in the same place. A new renderer means a new GL
 * context, and the driver then builds every shader again on the first draw:
 * seconds on some machines. `take` puts the kept canvas where `old` stands
 * and returns the renderer with no scene meshes; the caller uploads what it
 * shows. `onNew(canvas)` runs once per canvas made: attach listeners there. */
class TmdRendererSlot {
  constructor() { this.canvas = null; this.renderer = null; }

  take(old, width, height, onNew) {
    if (!this.renderer || this.renderer.gl.isContextLost()) {
      const canvas = document.createElement('canvas');
      canvas.width = width;
      canvas.height = height;
      this.renderer = null;
      this.renderer = new TmdRenderer(canvas);
      this.canvas = canvas;
      if (onNew) onNew(canvas);
    }
    const { canvas, renderer } = this;
    canvas.id = old.id;
    canvas.className = old.className;
    if (old !== canvas) old.replaceWith(canvas);
    renderer.clearScene();
    return renderer;
  }
}

window.TmdRenderer = TmdRenderer;
window.TmdRendererSlot = TmdRendererSlot;
