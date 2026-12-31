/* webgl-math.js - pure-function math + placement helpers for the
 * WASM viewer's TMD pipeline. Split out of webgl-tmd.js for file
 * modularity; consumed by webgl-tmd.js's TmdRenderer class.
 *
 * Loads as a classic global script - exposes: IDENTITY4, MESH_SCALE,
 * mvpTurnsWinding, compileProgram, mulMat4, perspective, translate, rotateY, rotateX,
 * scaleMat, buildMvp, placementModelScaled, placementModelScaledY,
 * placementModelEuler,
 * placementModelCentered,
 * computeAabb, buildTopDownVp, buildWorldOrbitVp, ortho, lookAt,
 * occlProjScaleY, attachWorldOrbitControls. Must be loaded before
 * webgl-tmd.js.
 */

const IDENTITY4 = new Float32Array([
  1, 0, 0, 0,
  0, 1, 0, 0,
  0, 0, 1, 0,
  0, 0, 0, 1,
]);

/* Whether a view-projection turns a retail mesh's winding the other way from
 * `buildMvp` and the assembled views: which of the two faces of a sheet
 * modelled twice is the near one (`u_pair_front`). The sign of the screen
 * rows against depth, read off the W row, or off Z for an orthographic one. */
function mvpTurnsWinding(m) {
  const d = Math.hypot(m[3], m[7], m[11]) > 1e-12 ? 3 : 2;
  const det = m[0] * (m[5] * m[8 + d] - m[9] * m[4 + d])
    - m[4] * (m[1] * m[8 + d] - m[9] * m[d])
    + m[8] * (m[1] * m[4 + d] - m[5] * m[d]);
  return det < 0;
}

/* A program started ahead of its first use (`startProgram`): compiled and
 * linked with no status query, so the main thread does not wait on it, and
 * taken by the `compileProgram` call with the same two sources. */
function startProgram(gl, vsSrc, fsSrc) {
  const pending = gl.__pendingPrograms || (gl.__pendingPrograms = new Map());
  const key = vsSrc + '\u0000' + fsSrc;
  const had = pending.get(key);
  if (had) return had.prog;
  const vs = gl.createShader(gl.VERTEX_SHADER);
  gl.shaderSource(vs, vsSrc);
  gl.compileShader(vs);
  const fs = gl.createShader(gl.FRAGMENT_SHADER);
  gl.shaderSource(fs, fsSrc);
  gl.compileShader(fs);
  const prog = gl.createProgram();
  gl.attachShader(prog, vs);
  gl.attachShader(prog, fs);
  gl.linkProgram(prog);
  pending.set(key, { vs, fs, prog });
  return prog;
}

/* Whether a started program's link has finished, asked without waiting for it
 * (KHR_parallel_shader_compile, enabled on `gl.__parallelCompile`). True
 * where the context has no such query: the next status read waits. */
function programLinked(gl, prog) {
  const ext = gl.__parallelCompile;
  return !ext || !!gl.getProgramParameter(prog, ext.COMPLETION_STATUS_KHR);
}

/* A function that says, without waiting, whether the GPU process is through
 * everything asked of `gl` before this call. */
function gpuSettled(gl) {
  const sync = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
  gl.flush();
  return () => !sync || gl.isContextLost() || gl.getSyncParameter(sync, gl.SYNC_STATUS) === gl.SIGNALED;
}

/* Read the statuses of the programs started and linked now, while the GPU
 * process has nothing else to do: a pass that takes its program behind the
 * scene's first draw would wait for that draw's compile to be told them. One
 * that failed keeps its statuses for the pass to report. */
function readStartedPrograms(gl) {
  for (const p of (gl.__pendingPrograms || new Map()).values()) {
    if (p.read || !gl.getProgramParameter(p.prog, gl.LINK_STATUS)) continue;
    gl.deleteShader(p.vs);
    gl.deleteShader(p.fs);
    p.read = true;
  }
}

function compileProgram(gl, vsSrc, fsSrc) {
  const started = gl.__pendingPrograms && gl.__pendingPrograms.get(vsSrc + '\u0000' + fsSrc);
  if (started && started.read) {
    gl.__pendingPrograms.delete(vsSrc + '\u0000' + fsSrc);
    return started.prog;
  }
  if (started) {
    /* The same program, its statuses read now: the checks and their errors
     * are the ones below. */
    gl.__pendingPrograms.delete(vsSrc + '\u0000' + fsSrc);
    const { vs, fs, prog } = started;
    if (!gl.getShaderParameter(vs, gl.COMPILE_STATUS)) {
      throw new Error('vertex shader: ' + gl.getShaderInfoLog(vs));
    }
    if (!gl.getShaderParameter(fs, gl.COMPILE_STATUS)) {
      throw new Error('fragment shader: ' + gl.getShaderInfoLog(fs));
    }
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      throw new Error('link: ' + gl.getProgramInfoLog(prog));
    }
    gl.deleteShader(vs);
    gl.deleteShader(fs);
    return prog;
  }
  const vs = gl.createShader(gl.VERTEX_SHADER);
  gl.shaderSource(vs, vsSrc);
  gl.compileShader(vs);
  if (!gl.getShaderParameter(vs, gl.COMPILE_STATUS)) {
    const log = gl.getShaderInfoLog(vs);
    throw new Error('vertex shader: ' + log);
  }
  const fs = gl.createShader(gl.FRAGMENT_SHADER);
  gl.shaderSource(fs, fsSrc);
  gl.compileShader(fs);
  if (!gl.getShaderParameter(fs, gl.COMPILE_STATUS)) {
    const log = gl.getShaderInfoLog(fs);
    throw new Error('fragment shader: ' + log);
  }
  const prog = gl.createProgram();
  gl.attachShader(prog, vs);
  gl.attachShader(prog, fs);
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
    throw new Error('link: ' + gl.getProgramInfoLog(prog));
  }
  gl.deleteShader(vs);
  gl.deleteShader(fs);
  return prog;
}

/* Multiply two 4x4 column-major matrices: out = a * b. */
function mulMat4(a, b) {
  const out = new Float32Array(16);
  for (let r = 0; r < 4; r++) {
    for (let c = 0; c < 4; c++) {
      let s = 0;
      for (let k = 0; k < 4; k++) {
        s += a[k * 4 + r] * b[c * 4 + k];
      }
      out[c * 4 + r] = s;
    }
  }
  return out;
}

/* `mulMat4` into a caller-held array, for a per-draw path. */
function mulMat4Into(out, a, b) {
  for (let c = 0; c < 4; c++) {
    const b0 = b[c * 4], b1 = b[c * 4 + 1], b2 = b[c * 4 + 2], b3 = b[c * 4 + 3];
    out[c * 4] = a[0] * b0 + a[4] * b1 + a[8] * b2 + a[12] * b3;
    out[c * 4 + 1] = a[1] * b0 + a[5] * b1 + a[9] * b2 + a[13] * b3;
    out[c * 4 + 2] = a[2] * b0 + a[6] * b1 + a[10] * b2 + a[14] * b3;
    out[c * 4 + 3] = a[3] * b0 + a[7] * b1 + a[11] * b2 + a[15] * b3;
  }
  return out;
}

/* Standard right-handed perspective. Camera at origin, looking down -Z,
 * +Y up. Visible points have negative z_view; w_clip = -z_view. */
function perspective(fov, aspect, near, far) {
  const f = 1 / Math.tan(fov / 2);
  const nf = 1 / (near - far);
  return new Float32Array([
    f / aspect, 0, 0,                       0,
    0,          f, 0,                       0,
    0,          0, (far + near) * nf,      -1,
    0,          0, 2 * far * near * nf,     0,
  ]);
}

/* The projection's vertical scale P[1][1] (= 1 / tan(fovY / 2)) recovered
 * from a finished column-major view-projection.
 *
 * vp = P * V with V a rigid transform, so the product's second row is
 * P[1][1] times the view's UNIT up axis - its length is the scale. That is
 * what lets the occlusion fade size its circle in world units without the
 * renderer being handed a camera basis. Unaffected by buildWorldOrbitVp's
 * retail screen-X mirror (`P[0] = -P[0]`), which touches only row 0.
 * Column-major index = col * 4 + row, so row 1 is 1, 5, 9.
 * Rust twin: occlusion_fade::view_proj_scale_y. */
function occlProjScaleY(vp) {
  return Math.hypot(vp[1], vp[5], vp[9]);
}

/* Translation matrix as column-major. */
function translate(tx, ty, tz) {
  return new Float32Array([
    1, 0, 0, 0,
    0, 1, 0, 0,
    0, 0, 1, 0,
    tx, ty, tz, 1,
  ]);
}

function rotateY(a) {
  const c = Math.cos(a), s = Math.sin(a);
  return new Float32Array([
     c, 0, -s, 0,
     0, 1,  0, 0,
     s, 0,  c, 0,
     0, 0,  0, 1,
  ]);
}

function rotateX(a) {
  const c = Math.cos(a), s = Math.sin(a);
  return new Float32Array([
    1,  0, 0, 0,
    0,  c, s, 0,
    0, -s, c, 0,
    0,  0, 0, 1,
  ]);
}

function scaleMat(s) {
  return new Float32Array([
    s, 0, 0, 0,
    0, s, 0, 0,
    0, 0, s, 0,
    0, 0, 0, 1,
  ]);
}

/* Build a model-view-projection matrix in column-major order (matching glsl
 * mat4 layout). Centers the model at origin, scales to unit radius, rotates
 * Y then X, pushes back to camera space, perspective-projects.
 *
 * PSX TMD coords have +Y pointing down. The model scale negates Y (to bring
 * "up" back to +Y) AND X: the pair is a half turn about Z, not a reflection,
 * so the model is not mirrored. The GTE draws model +X on the left of a model
 * that faces the camera (screen x right, y down, z into the screen), and so
 * does this; a Y-only flip drew every viewer's model as its mirror image
 * (Noa's Ra-Seru on the wrong forearm against a retail battle frame). The
 * camera still sits on the model's +Z side at yaw 0.
 *
 * `fovY` (optional, radians) overrides the default 1.2-rad vertical field of
 * view - the dance stage passes a narrower PSX-like value so its interior
 * framing matches the retail camera's apparent scale. */
function buildMvp(yaw, pitch, distance, panX, panY, center, radius, viewportW, viewportH, fovY) {
  const s = 1.0 / radius;
  /* Model: translate to origin, then a half turn about Z (flip X and Y). */
  const T = translate(-center[0], -center[1], -center[2]);
  const S = new Float32Array([
   -s,  0,  0, 0,    /* flip X with Y: a rotation, so no mirror image */
    0, -s,  0, 0,    /* flip Y: PSX +Y down → screen +Y up */
    0,  0,  s, 0,
    0,  0,  0, 1,
  ]);
  const M = mulMat4(S, T);

  /* View: rotate Y, then X, then push camera away by `distance` (in unit-
   * radius units; 2.5 is the default), then apply view-space pan. The pan
   * goes after the rotate so it's relative to camera orientation: the model
   * stays oriented as you orbit, and W/A/S/D pans relative to your view.
   *
   * Distance is allowed to go below 1.0 - the camera enters the bounding
   * sphere and you fly through the model. Floor at a tiny epsilon to avoid
   * matrix singularities. */
  const cameraDist = Math.max(distance, 0.001);
  const Ry = rotateY(yaw);
  const Rx = rotateX(pitch);
  const Tv = translate(panX, panY, -cameraDist);
  const V = mulMat4(Tv, mulMat4(Rx, Ry));

  /* Projection. The near plane scales with the framing distance: a fixed
   * tiny near plane (the old 0.001) spent virtually all of the 24-bit depth
   * buffer's precision inside [0.001, 0.002] and left the model itself with
   * ~0.4-unit depth ambiguity at real mesh scale - authored ~1-unit decal
   * offsets z-fought. At `distance * 0.01` the buffer resolves sub-0.02-unit
   * separations at the default framing, while a fly-through (distance below
   * 1) still gets a small enough plane not to clip the near walls. */
  const aspect = viewportW / viewportH;
  const near = Math.max(0.0005, cameraDist * 0.01);
  const P = perspective(fovY || 1.2, aspect, near, 100.0);

  return mulMat4(P, mulMat4(V, M));
}

/* Per-placement model matrix for the assembled world view.
 *
 * Takes a TMD-local mesh (PSX +Y down, ~tens of units across) and places it at
 * world (x, z) with optional Y-axis rotation. Also flips Y so PSX +Y down
 * renders as +Y up (height above the ground plane), matching `buildMvp`.
 *
 * x / z are world coords (0..16320 per the Man asset). World-map TMDs are
 * tiny "flat" icons (|Z| <= ~64 in PSX units) and would render as
 * specks against the kingdom-scale frustum, so we scale them up by
 * `MESH_SCALE` to make landmarks legible. This is a viewer-side
 * presentation knob, not the retail engine's behaviour - the in-game
 * top-view debug camera is much closer to its meshes. */
const MESH_SCALE = 6.0;

/* Legacy per-placement model: scale by `sc`, rotate Y, place at (x, 0, z).
 * The mesh's TMD-local origin is the placement pivot; meshes with a
 * non-zero AABB centroid will render offset from the placement coord. */
function placementModelScaled(x, z, rotY, scale) {
  const c = Math.cos(rotY), s = Math.sin(rotY);
  const sc = scale;
  return new Float32Array([
     sc * c,    0,  sc * s, 0,
     0,       -sc,  0,      0,    /* flip Y so PSX +Y down -> world +Y up */
    -sc * s,    0,  sc * c, 0,
     x,         0,  z,      1,
  ]);
}

/* Per-placement model that also positions the anchor in Y (world height).
 * Same as `placementModelScaled` but translates by (x, y, z) instead of
 * (x, 0, z). Used for walk-frame landmarks, whose world Y comes from the
 * scene floor-height LUT (`-lut[nibble] + y_off`) so they sit on the
 * continent heightfield rather than the y=0 plane. The mesh-local geometry
 * is still Y-flipped (PSX +Y down -> world +Y up); the translation is applied
 * after the flip, matching the native engine's
 * `T(x, world_y, z) * S(1, -1, 1)`. */
function placementModelScaledY(x, y, z, rotY, scale) {
  const [s, c] = retailSinCos(rotY).map((v) => v / 4096);
  const sc = scale;
  return new Float32Array([
     sc * c,    0,  sc * s, 0,
     0,       -sc,  0,      0,    /* flip Y so PSX +Y down -> world +Y up */
    -sc * s,    0,  sc * c, 0,
     x,         y,  z,      1,
  ]);
}

/* [sin, cos] of a retail angle, in 4096ths: the table's truncated entries on a
 * whole 12-bit unit, the exact value between two (a frame drawn between ticks). */
function retailSinCos(rad) {
  const u = rad / (2 * Math.PI) * 4096;
  const s = Math.sin(rad) * 4096, c = Math.cos(rad) * 4096;
  if (Math.abs(u - Math.round(u)) > 0.004) return [s, c];
  const a = (Math.round(u) & 4095) * 2 * Math.PI / 4096, b = ((Math.round(u) + 1024) & 4095) * 2 * Math.PI / 4096;
  return [Math.trunc(Math.sin(a) * 4096), Math.trunc(Math.sin(b) * 4096)];
}

/* R = Rx * Ry * Rz row-major, as FUN_80026988 builds it: q3.12 with every
 * product of two entries floored (engine-camera's euler_q12). */
function eulerRows(rotX, rotY, rotZ) {
  const [sx, cx] = retailSinCos(rotX), [sy, cy] = retailSinCos(rotY), [sz, cz] = retailSinCos(rotZ);
  const whole = [sx, cx, sy, cy, sz, cz].every(Number.isInteger);
  const q = whole ? (v) => Math.floor(v / 4096) : (v) => v / 4096;
  const a = q(cz * -sy), b = q(sz * -sy);
  return [
    [q(cz * cy), q(-(sz * cy)), sy],
    [q(sz * cx) - q(a * sx), q(cz * cx) + q(b * sx), q(-(cy * sx))],
    [q(sz * sx) + q(a * cx), q(cz * sx) - q(b * cx), q(cy * cx)],
  ].map((r) => r.map((v) => v / 4096));
}

/* Per-placement model carrying all THREE authored angles from the object
 * record (`+0x08` / `+0x0A` / `+0x0C`), composed in retail's `Rx * Ry * Rz`
 * order (`FUN_80026988`). Angles are radians, positive, in the retail sense -
 * the same values the Rust side feeds `battle_intro::placement_rotation`.
 *
 * `placementModelScaledY` is the yaw-only special case of this: its linear
 * part expands to `diag(sc,-sc,sc) * Ry(angle)`, which is why it takes a
 * NEGATED yaw (its inline Ry is transposed, and the two negations cancel).
 * That cancellation does not generalise to X and Z, so a tilted placement
 * must come through here instead. */
function placementModelEuler(x, y, z, rotX, rotY, rotZ, scale) {
  const [[r00, r01, r02], [r10, r11, r12], [r20, r21, r22]] = eulerRows(rotX, rotY, rotZ);
  /* M = T * diag(sc,-sc,sc) * R; emitted column-major for WebGL. */
  const sc = scale;
  return new Float32Array([
     sc * r00, -sc * r10,  sc * r20, 0,
     sc * r01, -sc * r11,  sc * r21, 0,
     sc * r02, -sc * r12,  sc * r22, 0,
     x,         y,         z,        1,
  ]);
}

/* Centroid-anchored per-placement model. Pre-translates the mesh so its
 * AABB centroid sits at the placement coord before rotation + Y-flip
 * scale + world translation. The math expands `T_world * Sflip_scaled *
 * Ry * T(-centroid)`. Used for `kind: 'unplaced'` placements where the
 * TMD-local origin doesn't carry meaningful world-position information. */
function placementModelCentered(x, z, rotY, scale, aabb) {
  const c = Math.cos(rotY), s = Math.sin(rotY);
  const sc = scale;
  const cx = aabb.cx, cy = aabb.cy, cz = aabb.cz;
  return new Float32Array([
     sc * c,                            0,      sc * s,                          0,
     0,                                -sc,     0,                                0,
    -sc * s,                            0,      sc * c,                          0,
     sc * (-c * cx + s * cz) + x,       sc * cy, sc * (-s * cx - c * cz) + z,    1,
  ]);
}

/* Compute AABB + bounding-sphere radius over a Float32Array of vec3s.
 * Empty input collapses to a zero-extent box at origin. */
function computeAabb(positions) {
  if (!positions || positions.length < 3) {
    return { cx: 0, cy: 0, cz: 0, sx: 0, sy: 0, sz: 0, radius: 0 };
  }
  let minX = positions[0], maxX = positions[0];
  let minY = positions[1], maxY = positions[1];
  let minZ = positions[2], maxZ = positions[2];
  for (let i = 3; i < positions.length; i += 3) {
    const x = positions[i], y = positions[i + 1], z = positions[i + 2];
    if (x < minX) minX = x; else if (x > maxX) maxX = x;
    if (y < minY) minY = y; else if (y > maxY) maxY = y;
    if (z < minZ) minZ = z; else if (z > maxZ) maxZ = z;
  }
  const sx = maxX - minX, sy = maxY - minY, sz = maxZ - minZ;
  return {
    cx: (minX + maxX) * 0.5,
    cy: (minY + maxY) * 0.5,
    cz: (minZ + maxZ) * 0.5,
    sx, sy, sz,
    radius: Math.hypot(sx, sy, sz) * 0.5,
  };
}

/* Per-vertex smoothed normals for the opt-in dynamic light - the JS twin of
 * legaia_tmd::mesh::compute_smooth_normals, which builds the native VRAM
 * mesh's normal stream. Every triangle's unnormalised face normal (its
 * cross product, so the weight is the triangle's area) accumulates into a
 * bin keyed by the integer-truncated position, so prims that share a vertex
 * of the TMD's vertex table share a normal; each vertex then takes its bin's
 * normalised sum, or zero for a degenerate bin (the shader's cue to fall
 * back to the facet normal). `positions` is f32 x3 per vertex, `indices` u32
 * triangles. `flatRgba` is the mesh's colour stream, whose flag byte tells its
 * untextured prims (0): the native VRAM mesh holds none of them, so they add
 * nothing to a normal here either, and shade by the facet. Returns a
 * Float32Array the length of `positions`. */
function computeSmoothNormals(positions, indices, flatRgba) {
  const n = (positions.length / 3) | 0;
  /* An open-addressed table over the three truncated coordinates: this runs
   * per posed mesh per frame, so no string keys and no per-bin objects. */
  let cap = 16;
  while (cap < n * 2) cap *= 2;
  const mask = cap - 1;
  const s = computeSmoothNormals.scratch;
  if (s.slots.length < cap) s.slots = new Int32Array(cap);
  else s.slots.fill(0, 0, cap);
  if (s.binOf.length < n) {
    s.binOf = new Int32Array(n);
    s.bins = new Float64Array(n * 3);
    s.keys = new Int32Array(n * 3);
  }
  const slots = s.slots, binOf = s.binOf, bins = s.bins, keys = s.keys;
  let nBins = 0;
  for (let i = 0; i < n; i++) {
    const o = i * 3;
    const x = positions[o] | 0, y = positions[o + 1] | 0, z = positions[o + 2] | 0;
    let h = (Math.imul(x, 0x9E3779B1) ^ Math.imul(y, 0x85EBCA77) ^ Math.imul(z, 0xC2B2AE3D));
    h = (h ^ (h >>> 15)) & mask;
    for (;;) {
      const bin = slots[h];
      if (bin === 0) {
        keys[nBins * 3] = x; keys[nBins * 3 + 1] = y; keys[nBins * 3 + 2] = z;
        bins[nBins * 3] = 0; bins[nBins * 3 + 1] = 0; bins[nBins * 3 + 2] = 0;
        slots[h] = ++nBins;
        binOf[i] = nBins - 1;
        break;
      }
      const k = (bin - 1) * 3;
      if (keys[k] === x && keys[k + 1] === y && keys[k + 2] === z) {
        binOf[i] = bin - 1;
        break;
      }
      h = (h + 1) & mask;
    }
  }
  const triCount = (indices.length / 3) | 0;
  for (let t = 0; t < triCount; t++) {
    const a = indices[t * 3], b = indices[t * 3 + 1], c = indices[t * 3 + 2];
    if (a >= n || b >= n || c >= n) continue;
    if (flatRgba && flatRgba[a * 4 + 3] === 0) continue;
    const ax = positions[a * 3], ay = positions[a * 3 + 1], az = positions[a * 3 + 2];
    const abx = positions[b * 3] - ax, aby = positions[b * 3 + 1] - ay;
    const abz = positions[b * 3 + 2] - az;
    const acx = positions[c * 3] - ax, acy = positions[c * 3 + 1] - ay;
    const acz = positions[c * 3 + 2] - az;
    const nx = aby * acz - abz * acy;
    const ny = abz * acx - abx * acz;
    const nz = abx * acy - aby * acx;
    const ba = binOf[a] * 3, bb = binOf[b] * 3, bc = binOf[c] * 3;
    bins[ba] += nx; bins[ba + 1] += ny; bins[ba + 2] += nz;
    bins[bb] += nx; bins[bb + 1] += ny; bins[bb + 2] += nz;
    bins[bc] += nx; bins[bc + 1] += ny; bins[bc + 2] += nz;
  }
  const out = new Float32Array(n * 3);
  for (let i = 0; i < n; i++) {
    const k = binOf[i] * 3;
    const vx = bins[k], vy = bins[k + 1], vz = bins[k + 2];
    const len = Math.sqrt(vx * vx + vy * vy + vz * vz);
    if (len > 1e-6) {
      out[i * 3] = vx / len;
      out[i * 3 + 1] = vy / len;
      out[i * 3 + 2] = vz / len;
    }
  }
  return out;
}
computeSmoothNormals.scratch = {
  slots: new Int32Array(0), binOf: new Int32Array(0),
  bins: new Float64Array(0), keys: new Int32Array(0),
};

/* `prim_near_reject::prim_corner_refs` from its plan (five words per vertex:
 * the primitive's four corner vertices and corner count, zero for a vertex with
 * no single owner): 13 floats per vertex into `out`. */
/* Whether two index (or other word) lists hold the same words. */
function sameWords(a, b) {
  if (!a || !b || a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
  return true;
}

/* The vertices `[lo, hi)` of two equal-length position streams (x, y, z per
 * vertex) that hold different bits, as `[lo, hi]` with `hi` exclusive; null
 * when every word matches (a sign of zero or a NaN payload counts as a
 * difference, as in sameFloats). */
function changedVertexSpan(a, b) {
  let ua = a, ub = b;
  if (a instanceof Float32Array && b instanceof Float32Array && !(a.byteOffset & 3) && !(b.byteOffset & 3)) {
    ua = new Uint32Array(a.buffer, a.byteOffset, a.length);
    ub = new Uint32Array(b.buffer, b.byteOffset, b.length);
  } else {
    for (let i = 0; i < a.length; i++) {
      if (!Object.is(a[i], b[i])) {
        let j = a.length - 1;
        while (Object.is(a[j], b[j])) j--;
        return [(i / 3) | 0, ((j / 3) | 0) + 1];
      }
    }
    return null;
  }
  const n = ua.length;
  let i = 0;
  while (i < n && ua[i] === ub[i]) i++;
  if (i === n) return null;
  let j = n - 1;
  while (ua[j] === ub[j]) j--;
  return [(i / 3) | 0, ((j / 3) | 0) + 1];
}

/* Whether two position streams hold the same bits word for word (a sign of
 * zero or a NaN payload counts as a difference). */
function sameFloats(a, b) {
  if (!a || !b || a.length !== b.length) return false;
  if (a instanceof Float32Array && b instanceof Float32Array && !(a.byteOffset & 3) && !(b.byteOffset & 3)) {
    const ua = new Uint32Array(a.buffer, a.byteOffset, a.length);
    const ub = new Uint32Array(b.buffer, b.byteOffset, b.length);
    for (let i = 0; i < ua.length; i++) if (ua[i] !== ub[i]) return false;
    return true;
  }
  for (let i = 0; i < a.length; i++) if (!Object.is(a[i], b[i])) return false;
  return true;
}

/* `prim_near_reject::prim_link_ordinals`: each vertex's primitive's place in
 * its mesh's link order, off the plan of the same indices, and the mesh's
 * primitive count. */
function primLinkOrdinals(plan, indices) {
  const ordinals = new Uint32Array((plan.length / 5) | 0);
  let next = 0;
  let last = -1;
  for (let i = 0; i + 3 <= indices.length; i += 3) {
    const r = indices[i] * 5;
    const n = plan[r + 4] || 0;
    if (n === 0) { next++; last = -1; continue; }
    /* A record names its primitive by its first corner. */
    if (plan[r] !== last) {
      for (let k = 0; k < n; k++) ordinals[plan[r + k]] = next;
      next++;
      last = plan[r];
    }
  }
  return { ordinals, count: next };
}

/* Each vertex's ordinal to its primitive's place in the walk its mesh is one
 * part of (the native `LinkWalk::place`); an ordinal past the walk stands. */
function placeLinkOrdinals(ordinals, places) {
  for (let i = 0; i < ordinals.length; i++) {
    if (ordinals[i] < places.length) ordinals[i] = places[ordinals[i]];
  }
}

/* `prim_near_reject::mark_masked_quads`: 1 per vertex of a quad that is
 * followed by its own reversed twin, and of the twin (the mirrored battle
 * backdrop, drawn both sides); null for a mesh with none. */
function maskedQuads(plan, indices, positions) {
  const same = (v, w) => positions[v * 3] === positions[w * 3]
    && positions[v * 3 + 1] === positions[w * 3 + 1] && positions[v * 3 + 2] === positions[w * 3 + 2];
  let masked = null;
  let i = 0;
  while (i + 12 <= indices.length) {
    const q = indices[i] * 5;
    if (plan[q + 4] !== 4) { i += 3; continue; }
    const t = indices[i + 6] * 5;
    const a = plan[q], b = plan[q + 1], c = plan[q + 2], d = plan[q + 3];
    const step = plan[t] - a;
    /* The twin's triangles run the other way round; both records are the packet's. */
    if (plan[t + 4] !== 4 || step === 0 || indices[i + 7] !== indices[i + 2] + step
        || indices[i + 8] !== indices[i + 1] + step
        || plan[t + 3] !== d + step || !same(a, a + step) || !same(b, b + step)
        || !same(c, c + step) || !same(d, d + step)) {
      i += 6;
      continue;
    }
    if (!masked) masked = new Uint8Array((plan.length / 5) | 0);
    for (const v of [a, b, c, d]) masked[v] = masked[v + step] = 1;
    i += 12;
  }
  return masked;
}

/* `prim_near_reject::PRIM_ORDINAL_SCALE`: the count lane of a corner record
 * holds `count + ordinal / PRIM_ORDINAL_SCALE`, the count `5` on a
 * maskedQuads one. */
const PRIM_ORDINAL_SCALE = 2097152;

/* `prim_near_reject::corner_sz`: a model vertex's SZ under the depth row
 * (mx, my, mz, mw), the rotated vertex and the translation floored apart as
 * the vertex shader's primSz floors them. */
function cornerSz(mx, my, mz, mw, x, y, z, szPerW) {
  const qx = Math.fround(mx * szPerW) * 4096, qy = Math.fround(my * szPerW) * 4096;
  const qz = Math.fround(mz * szPerW) * 4096;
  const t = Math.floor(mw * szPerW + 1 / 64);
  const near = (v, slack) => Math.abs(v - Math.round(v)) < slack;
  let r;
  if (near(qx, 0.03) && near(qy, 0.03) && near(qz, 0.03)
      && near(x, 0.002) && near(y, 0.002) && near(z, 0.002)) {
    r = Math.floor((Math.round(qx) * Math.round(x) + Math.round(qy) * Math.round(y)
      + Math.round(qz) * Math.round(z)) / 4096);
  } else {
    r = Math.floor((Math.floor(qx + 0.0625) * x + Math.floor(qy + 0.0625) * y
      + Math.floor(qz + 0.0625) * z) / 4096 + 1 / 64);
  }
  return Math.min(Math.max(r + t, 0), 0xFFFF) || 0;
}

/* `prim_near_reject::ot_entry_sz` for one primitive's corner SZs (`n` of them
 * in `szs`, from `cornerSz`): the ordering-table entry its leaf links it at. */
function otEntry(szs, n, farCorner, shift) {
  let sum = 0;
  let far = 0;
  for (let k = 0; k < n; k++) {
    const sz = szs[k];
    sum += sz;
    if (sz > far) far = sz;
  }
  if (farCorner) return far >> (shift + 2);
  return Math.floor(((n === 4 ? 0x400 : 0x555) >> shift) * sum / 16384);
}

function fillPrimRefs(plan, positions, out, links, from, to) {
  const ordinals = links && links.ordinals;
  const masked = links && links.masked;
  const n = (plan.length / 5) | 0;
  const end = to === undefined ? n : Math.min(to, n);
  for (let i = from || 0; i < end; i++) {
    const c = i * 5, o = i * 13;
    const count = plan[c + 4];
    if (count === 0) {
      out.fill(0, o, o + 13);
      continue;
    }
    const a = plan[c] * 3, b = plan[c + 1] * 3, d = plan[c + 2] * 3, e = plan[c + 3] * 3;
    out[o] = positions[a]; out[o + 1] = positions[a + 1]; out[o + 2] = positions[a + 2];
    out[o + 3] = (masked ? count + masked[i] : count)
      + (ordinals ? Math.min(ordinals[i], 0x7FFFF) / PRIM_ORDINAL_SCALE : 0);
    out[o + 4] = positions[b]; out[o + 5] = positions[b + 1]; out[o + 6] = positions[b + 2];
    out[o + 7] = positions[d]; out[o + 8] = positions[d + 1]; out[o + 9] = positions[d + 2];
    out[o + 10] = positions[e]; out[o + 11] = positions[e + 1]; out[o + 12] = positions[e + 2];
  }
  return out;
}

/* Whether a box (centre, half extents) lies wholly outside one plane of the
 * GL clip volume under column-major `m`: each plane's distance at the centre
 * plus the extents' largest reach along it. A tiny margin keeps a corner on a
 * plane in, against float error. */
function boxOutsideClip(m, cx, cy, cz, ex, ey, ez) {
  const wc = m[3] * cx + m[7] * cy + m[11] * cz + m[15];
  const wr0 = m[3] * ex, wr1 = m[7] * ey, wr2 = m[11] * ez;
  for (let axis = 0; axis < 3; axis++) {
    const r0 = m[axis] * ex, r1 = m[axis + 4] * ey, r2 = m[axis + 8] * ez;
    const pc = m[axis] * cx + m[axis + 4] * cy + m[axis + 8] * cz + m[axis + 12];
    const slack = Math.abs(wc) * 1e-3 + 1e-3;
    /* w + p >= 0 */
    if (wc + pc + Math.abs(wr0 + r0) + Math.abs(wr1 + r1) + Math.abs(wr2 + r2) < -slack) return true;
    /* w - p >= 0 */
    if (wc - pc + Math.abs(wr0 - r0) + Math.abs(wr1 - r1) + Math.abs(wr2 - r2) < -slack) return true;
  }
  return false;
}

/* The overworld curvature's drop in screen rows for a corner at clip `w`: the
 * twin of overworldCurve / overworldCurveEntry in webgl-shaders.js (`scale` is
 * u_curve, `bias` u_curve_bias). `slack` widens the depth word up (+1) or down
 * (-1) by more than the shader's f32 rounding, so a box's extremes bound it:
 * every table entry rises with depth. */
function overworldCurveRows(w, scale, bias, slack) {
  let t = bias || 0;
  if (scale > 0 && scale !== 1 + 1 / 4096 && w > 0) {
    const raw = Math.floor(w * scale * (1 + slack * 1e-5) + 0.5 + slack);
    const sz = Math.min(Math.max(raw, 0), 0xFFFF);
    const i = (sz >> 5) + 1;
    if (i >= 2) {
      const k = Math.trunc((3 * (i - 2)) / 2);
      const y = (0x2AB980 + 20 * k * (k + 1)) >> 18;
      t += Math.min(Math.trunc((960 * y) / 2000) + 120, 1023) - 120;
    }
  }
  return t;
}

/* The rows `[lo, hi]` the overworld curvature lowers a box's corners by, for
 * a box wholly in front of the eye between clip w `wMin` and `wMax`; `null`
 * on a flat frame. */
function boxCurveRows(curve, wMin, wMax) {
  if (!curve) return null;
  return [overworldCurveRows(wMin, curve.scale, curve.bias, -1),
    overworldCurveRows(wMax, curve.scale, curve.bias, 1)];
}

/* Whether no corner of a box (centre, half extents) can land a fragment: all of
 * it lies past one side of the GL clip volume under column-major `m`. Only the
 * sides the vertex stage leaves alone count, because the depth planes move with
 * the page's depth writes. The overworld's curvature (`curve`, {scale, bias},
 * null when flat) lowers each corner by its rows (2 / 240 of w a row): a box
 * wholly in front of the eye is judged on Y past the most and the least it can
 * move, one behind it on X alone. The half-space test holds for any w, so a
 * box behind the eye reads correctly. `reach` is how far the picture and what is
 * drawn past it go on each axis, in half pictures (1 for the picture alone). */
function boxOffScreen(m, cx, cy, cz, ex, ey, ez, curve, reach) {
  const wc = m[3] * cx + m[7] * cy + m[11] * cz + m[15];
  const wr0 = m[3] * ex, wr1 = m[7] * ey, wr2 = m[11] * ez;
  const wSpan = Math.abs(wr0) + Math.abs(wr1) + Math.abs(wr2);
  const slack = Math.abs(wc) * 1e-3 + 1e-3;
  const rows = curve && wc - wSpan > 0 ? boxCurveRows(curve, wc - wSpan, wc + wSpan) : null;
  const axes = curve && !rows ? 1 : 2;
  for (let axis = 0; axis < axes; axis++) {
    const r0 = m[axis] * ex, r1 = m[axis + 4] * ey, r2 = m[axis + 8] * ez;
    const pc = m[axis] * cx + m[axis + 4] * cy + m[axis + 8] * cz + m[axis + 12];
    /* Bottom: y - t w / 120 < -w for every t the box can take, i.e. at the
     * least; top: > w at the most. Flat, both are the reach. */
    const k = reach ? reach[axis] : 1;
    const kb = rows && axis === 1 ? k - rows[0] / 120 : k;
    const kt = rows && axis === 1 ? k + rows[1] / 120 : k;
    if (kb * wc + pc + Math.abs(kb * wr0 + r0) + Math.abs(kb * wr1 + r1) + Math.abs(kb * wr2 + r2) < -slack) return true;
    if (kt * wc - pc + Math.abs(kt * wr0 - r0) + Math.abs(kt * wr1 - r1) + Math.abs(kt * wr2 - r2) < -slack) return true;
  }
  return false;
}

/* boxOffScreen for a PSX-mode draw, whose vertex stage moves a corner after
 * the camera: the GTE's register limits (gteSaturateClip, `sat` the staged
 * [sz_per_w, H] word) can seat a corner behind the eye or saturate one far to
 * the side back onto the screen, and the snap and the native centre move each
 * corner by under a pixel. So a box counts as off screen only where none of
 * that can happen anywhere in it: in front of the eye at an undivided depth
 * (SZ >= H / 2 at its nearest), no IR1 / IR2 saturated on an axis it is
 * judged by, and past that side of the clip volume by `margin` of w. Then
 * the limits return every corner as it came or push it further out (SZ past
 * 0xFFFF; SX / SY clamped to +-0x400, still off that side), and the snap and
 * the centre stay inside the margin. Each bound is a linear form, whose
 * extreme over a box is at a corner, so the box's extremes bound every
 * vertex inside it. `curve` and `reach` as for boxOffScreen. */
function boxOffScreenGte(m, cx, cy, cz, ex, ey, ez, curve, sat, margin, reach) {
  const wc = m[3] * cx + m[7] * cy + m[11] * cz + m[15];
  const wr0 = m[3] * ex, wr1 = m[7] * ey, wr2 = m[11] * ez;
  const wSpan = Math.abs(wr0) + Math.abs(wr1) + Math.abs(wr2);
  const wMin = wc - wSpan, wMax = wc + wSpan;
  if (!(wMin > 0)) return false;
  const szpw = sat ? sat[0] : 0, h = sat ? sat[1] : 0;
  const limits = szpw > 0 && h > 0;
  if (limits && wMin * szpw < h * 0.5) return false;
  const rows = boxCurveRows(curve, wMin, wMax);
  for (let axis = 0; axis < 2; axis++) {
    const r0 = m[axis] * ex, r1 = m[axis + 4] * ey, r2 = m[axis + 8] * ez;
    const pc = m[axis] * cx + m[axis + 4] * cy + m[axis + 8] * cz + m[axis + 12];
    const lo = rows && axis === 1 ? rows[0] : 0, hi = rows && axis === 1 ? rows[1] : 0;
    if (limits) {
      /* IR = (clip - bias * w) * half * sz_per_w / H, the shader's own
       * (GTE_OFY_BIAS on Y), read after the curvature: unsaturated at the
       * box's largest. */
      const bias = axis === 0 ? 0 : 0.05;
      const half = axis === 0 ? 160 : 120;
      const bend = Math.max(Math.abs(lo), Math.abs(hi)) * (2 / 240) * wMax;
      const most = Math.abs(pc - bias * wc) + Math.abs(r0 - bias * wr0)
        + Math.abs(r1 - bias * wr1) + Math.abs(r2 - bias * wr2) + bend;
      if (most * half * szpw / h > 32767) continue;
    }
    /* p - t w / 120 + k w < 0 at the box's most for the least t, or
     * p - t w / 120 - k w > 0 at its least for the most t. */
    const k = (reach ? reach[axis] : 1) + margin;
    const kb = k - lo / 120, kt = k + hi / 120;
    if (pc + kb * wc + Math.abs(r0 + kb * wr0) + Math.abs(r1 + kb * wr1) + Math.abs(r2 + kb * wr2) < 0) return true;
    if (pc - kt * wc - Math.abs(r0 - kt * wr0) - Math.abs(r1 - kt * wr1) - Math.abs(r2 - kt * wr2) > 0) return true;
  }
  return false;
}

/* Top-down orthographic view-projection.
 *
 * Camera looks straight down (-Y) by default; `cam.pitch` tilts it toward
 * the +Z horizon (radians, 0 = pure top-down). The visible frame is sized
 * around (centerX, centerZ) with the requested half-extents in world units,
 * letterboxed to fit the canvas aspect ratio.
 *
 * Z-up note: world coords on the ground plane are (X, Z). After Y-flip in
 * placementModel, mesh height contributes to Y, so we keep Y as the view's
 * vertical-clip axis when the camera tilts. */
function buildTopDownVp(viewportW, viewportH, worldExtent, cam) {
  const aspect = viewportW / viewportH;
  let hw = cam.halfWidth;
  let hh = cam.halfHeight;
  /* Letterbox to fit. Expand the shorter axis so nothing in the requested
   * window is clipped. */
  if (hw / hh < aspect) hw = hh * aspect; else hh = hw / aspect;
  /* Far plane needs to clear the world diagonal + mesh height with a
   * generous margin so terrain at the world's edge doesn't z-clip. */
  const wx = worldExtent[0], wz = worldExtent[1];
  const farPad = Math.max(wx, wz) * 2 + 4096;

  /* View: place camera above the center, look down (slightly tilted by
   * `pitch`). +Y is up after placementModel's flip. */
  const pitch = cam.pitch || 0;
  const eyeY = Math.max(wx, wz);  /* high enough to clear any mesh height */
  /* World-space target = (centerX, 0, centerZ). Camera position offset by
   * pitch toward -Z so a non-zero pitch tilts the view "forward". */
  const eyeX = cam.centerX;
  const eyeZ = cam.centerZ - eyeY * Math.tan(pitch);
  const target = [cam.centerX, 0, cam.centerZ];
  /* Rotate the top-down map 180 deg on screen. With the camera looking
   * straight down, up = +Z makes screen-up = world +Z and screen-right =
   * world -X (vs the un-rotated up = -Z, which gave screen-up = -Z /
   * screen-right = +X). */
  const up = [0, 0, 1];
  const V = lookAt([eyeX, eyeY, eyeZ], target, up);

  /* ...then mirror the horizontal screen axis to match retail. Retail
   * draws this view rotated 180 deg *and* horizontally flipped (left
   * becomes right), so after the up = +Z rotation above we negate screen
   * X by swapping ortho's left/right. The net world->screen basis becomes
   * screen-up = world +Z, screen-right = world +X. This reverses triangle
   * winding, which is harmless here (renderAssembled disables CULL_FACE).
   * The pan controls in attachTopDownControls map drag deltas back through
   * this same (post-mirror) basis. */
  const P = ortho(hw, -hw, -hh, hh, 1.0, farPad);
  return mulMat4(P, V);
}

/* The orbit camera's vertical field of view (~52 deg - close to the retail
 * world-map FOV feel). */
const WORLD_ORBIT_FOV_Y = 0.9;

/* The orbit eye's distance from its target: the vertical half-extent at the
 * target plane equals the window's (the perspective analogue of the ortho
 * window), letterboxed by the ortho path's rule. */
function worldOrbitDistance(cam, aspect) {
  const hh = Math.max(cam.halfHeight, cam.halfWidth / aspect);
  return Math.max(hh / Math.tan(WORLD_ORBIT_FOV_Y / 2), 1.0);
}

/* Perspective orbit view-projection for the assembled world view.
 *
 * The retail world map is genuinely 3D (GTE RTPT perspective; confirmed by
 * moving the camera with GameShark in retail), so the world-overview page
 * renders it with a real perspective camera instead of the ortho top-down.
 *
 * `cam` extends the top-down camera record with orbit angles:
 *   centerX / centerZ        - ground-plane target (world units)
 *   halfWidth / halfHeight   - requested half-extents at the target plane;
 *                              zoom keeps its ortho meaning (the visible
 *                              window at the target distance), so wheel
 *                              zoom and pan speed behave identically in
 *                              both camera modes.
 *   yaw                      - azimuth in radians; 0 matches the retail
 *                              screen basis (screen-up = world +Z,
 *                              screen-right = world +X).
 *   pitch                    - tilt from straight-down in radians; 0 is
 *                              the pure top-down view, larger values lean
 *                              the camera toward the horizon.
 *
 * The eye orbits the target on a sphere: at pitch=0 it sits directly
 * above (up = world +Z rotated by yaw, matching buildTopDownVp), and the
 * projection mirrors screen X the same way the ortho path does so the
 * retail horizontal flip is preserved. Winding flips with the mirror,
 * which is harmless (renderAssembled disables CULL_FACE); the one thing
 * that reads facing is the double-sided-pair discard, and renderAssembled
 * already tells it this parity via u_pair_front = 0. */
function buildWorldOrbitVp(viewportW, viewportH, worldExtent, cam) {
  /* Explicit view-projection override: a cam carrying a ready column-major
   * `vp` matrix (Float32Array(16)) bypasses the orbit construction entirely.
   * The play page's battle frame uses this to hand through the engine-built
   * retail GTE battle camera (`battle_cam_script::battle_vp` - the same
   * matrix the native window renders with) instead of remapping the pose
   * onto this orbit model. Checked here rather than in renderAssembled so
   * vr-mode.js's per-eye monkey-patch (which wraps AROUND this function)
   * still wins while an XR session presents. */
  if (cam && cam.vp) return cam.vp;
  const aspect = viewportW / viewportH;
  const dist = worldOrbitDistance(cam, aspect);

  const yaw = cam.yaw || 0;
  const pitch = Math.max(0, Math.min(1.45, cam.pitch || 0));
  const sinY = Math.sin(yaw), cosY = Math.cos(yaw);
  const sinP = Math.sin(pitch), cosP = Math.cos(pitch);

  /* Eye direction (target -> eye): pitch=0 is straight up; tilting at
   * yaw=0 moves the eye toward -Z (looking north over the map), the same
   * convention buildTopDownVp's eyeZ offset used. */
  /* `centerY` (optional, default 0) lifts the look-at off the ground plane -
   * the play page's follow camera targets the player's chest on an elevated
   * floor tier, where a y=0 target would aim under the terrain. Omit it and the
   * camera behaves exactly as the world-overview / full-map views always have. */
  const target = [cam.centerX, cam.centerY || 0, cam.centerZ];
  const eye = [
    target[0] + dist * sinP * sinY,
    target[1] + dist * cosP,
    target[2] - dist * sinP * cosY,
  ];
  /* Up = the world +Y axis projected perpendicular to the view ray; at
   * pitch=0 this degenerates to +Z rotated by yaw (the top-down up). */
  let up = [-cosP * sinY, sinP, cosP * cosY];
  /* `roll` (optional, default 0) tilts the frame about the view ray - the
   * retail op-0x45 slot-2 angle (`_DAT_8007B794`, the third factor
   * `FUN_8001CF50` composes after pitch and yaw). Retail authors it, so the
   * cutscene camera hands it through rather than dropping the term. `up` is
   * perpendicular to the ray by construction, so Rodrigues collapses to
   * `up*cos + (k x up)*sin`. */
  const roll = cam.roll || 0;
  if (roll) {
    /* k = unit view ray (target - eye), i.e. the negated eye offset. */
    const k = [-sinP * sinY, -cosP, sinP * cosY];
    const c = Math.cos(roll), sn = Math.sin(roll);
    const cx = k[1] * up[2] - k[2] * up[1];
    const cy = k[2] * up[0] - k[0] * up[2];
    const cz = k[0] * up[1] - k[1] * up[0];
    up = [up[0] * c + cx * sn, up[1] * c + cy * sn, up[2] * c + cz * sn];
  }
  const V = lookAt(eye, target, up);

  /* Near/far sized to the orbit distance + the world diagonal so tilted
   * views keep the widened ocean backdrop inside the frustum. */
  const wx = worldExtent[0], wz = worldExtent[1];
  const worldSpan = Math.max(wx, wz);
  const near = Math.max(dist / 500, 1.0);
  const far = dist + worldSpan * 10 + 4096;
  const P = perspective(WORLD_ORBIT_FOV_Y, aspect, near, far);
  /* Mirror screen X (retail horizontal flip) - the perspective matrix
   * keeps X only in element [0], so negating it is the full mirror. */
  P[0] = -P[0];
  return mulMat4(P, V);
}

/* Standard right-handed orthographic projection. Column-major. */
function ortho(l, r, b, t, n, f) {
  return new Float32Array([
    2 / (r - l),         0,                   0,                   0,
    0,                   2 / (t - b),         0,                   0,
    0,                   0,                  -2 / (f - n),         0,
    -(r + l) / (r - l), -(t + b) / (t - b), -(f + n) / (f - n),   1,
  ]);
}

/* Right-handed lookAt. eye / target / up are 3-element arrays. */
function lookAt(eye, target, up) {
  const fx = target[0] - eye[0], fy = target[1] - eye[1], fz = target[2] - eye[2];
  const fl = Math.hypot(fx, fy, fz) || 1;
  const f = [fx / fl, fy / fl, fz / fl];
  /* s = normalize(f x up) */
  let sx = f[1] * up[2] - f[2] * up[1];
  let sy = f[2] * up[0] - f[0] * up[2];
  let sz = f[0] * up[1] - f[1] * up[0];
  const sl = Math.hypot(sx, sy, sz) || 1;
  sx /= sl; sy /= sl; sz /= sl;
  /* u = s x f */
  const ux = sy * f[2] - sz * f[1];
  const uy = sz * f[0] - sx * f[2];
  const uz = sx * f[1] - sy * f[0];
  /* Column-major: rows of rotation are s, u, -f; translation = -R * eye. */
  return new Float32Array([
     sx,  ux, -f[0], 0,
     sy,  uy, -f[1], 0,
     sz,  uz, -f[2], 0,
    -(sx * eye[0] + sy * eye[1] + sz * eye[2]),
    -(ux * eye[0] + uy * eye[1] + uz * eye[2]),
     (f[0] * eye[0] + f[1] * eye[1] + f[2] * eye[2]),
     1,
  ]);
}


/* Shared pan / orbit / zoom mouse controls for the assembled world /
 * full-map orbit camera (buildWorldOrbitVp). Left-drag pans the map
 * (yaw-aware); right-drag or shift+left-drag pivots (yaw + tilt); wheel
 * zooms. Used by both the world-overview page and viewer.html's full-map
 * mode so the two assembled views handle identically.
 *
 * `cam` is the live camera record ({ centerX, centerZ, halfWidth,
 * halfHeight, yaw, pitch }) - mutated in place. `opts`:
 *   minHalf / maxHalf - wheel-zoom clamp on the half-extents
 *                       (default 200 / 20000, the kingdom-scale range).
 *   maxPitch          - orbit tilt clamp in radians (default 1.40,
 *                       just short of horizon edge-on). */
function attachWorldOrbitControls(canvas, cam, opts) {
  const minHalf = (opts && opts.minHalf != null) ? opts.minHalf : 200;
  const maxHalf = (opts && opts.maxHalf != null) ? opts.maxHalf : 20000;
  const maxPitch = (opts && opts.maxPitch != null) ? opts.maxPitch : 1.40;
  let mode = null, lastX = 0, lastY = 0;   /* mode: 'pan' | 'orbit' */
  canvas.style.cursor = 'grab';
  canvas.addEventListener('mousedown', e => {
    mode = (e.button === 2 || e.shiftKey) ? 'orbit' : 'pan';
    lastX = e.clientX; lastY = e.clientY;
    canvas.style.cursor = 'grabbing';
    e.preventDefault();
  });
  /* Right-drag is the orbit gesture; suppress the context menu. */
  canvas.addEventListener('contextmenu', e => e.preventDefault());
  window.addEventListener('mouseup', () => {
    mode = null;
    canvas.style.cursor = 'grab';
  });
  window.addEventListener('mousemove', e => {
    if (!mode) return;
    const dx = e.clientX - lastX, dy = e.clientY - lastY;
    lastX = e.clientX; lastY = e.clientY;
    if (mode === 'orbit') {
      /* Drag right rotates the view; drag down tilts toward the
       * horizon. Pitch 0 = straight-down; clamp short of the horizon
       * so the ground plane never edge-on degenerates. */
      cam.yaw += dx * 0.008;
      cam.pitch = Math.max(0, Math.min(maxPitch, cam.pitch + dy * 0.008));
      return;
    }
    /* Pan: camera grabs the map (content follows the cursor).
     * Convert pixel deltas to world units via the current camera
     * half-extents, through the yaw-rotated retail screen basis
     * (at yaw = 0: screen-right = world +X, screen-down = world -Z).
     * Apply the same letterbox rule the projection uses (expand the
     * shorter axis to the canvas aspect) so the point under the
     * cursor tracks the drag exactly. */
    const aspect = canvas.width / canvas.height;
    let hw = cam.halfWidth, hh = cam.halfHeight;
    if (hw / hh < aspect) hw = hh * aspect; else hh = hw / aspect;
    const sx = (hw * 2) / canvas.width;
    const sy = (hh * 2) / canvas.height;
    const cosY = Math.cos(cam.yaw), sinY = Math.sin(cam.yaw);
    cam.centerX += -dx * sx * cosY - dy * sy * sinY;
    cam.centerZ += -dx * sx * sinY + dy * sy * cosY;
  });
  canvas.addEventListener('wheel', e => {
    e.preventDefault();
    const f = Math.exp(e.deltaY * 0.001);
    cam.halfWidth  = Math.max(minHalf, Math.min(maxHalf, cam.halfWidth  * f));
    cam.halfHeight = Math.max(minHalf, Math.min(maxHalf, cam.halfHeight * f));
  }, { passive: false });
}
