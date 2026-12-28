/* The field actor layer's draw path - the scene's MAN-placed actors (NPCs,
 * chests, save crystals, story actors), posed and placed every frame off the
 * engine's world. One JS path for both surfaces that draw a live field scene:
 * the play page (over `LegaiaRuntime`'s `play_npc_*` exports) and the map
 * viewer's FieldSceneView (over `LegaiaViewer`'s `field_scene_npc_*` exports).
 * Both export families are thin delegates of the one Rust type
 * `web-play::field_actors::FieldActors`, so the two pages differ only in
 * which world they read.
 *
 *   const api = LegaiaFieldActors.api(rt, 'play_npc_');
 *   const recs = LegaiaFieldActors.upload(renderer, api, MESH_BASE);
 *   LegaiaFieldActors.rebind(renderer, api, recs);              // per frame
 *   LegaiaFieldActors.frame(renderer, api, recs, draws, opts);  // per frame
 *
 * Requires webgl-math.js (placementModelEuler).
 */
(function () {
  'use strict';

  const A2R = Math.PI * 2 / 4096;     /* PSX 12-bit angle -> radians */
  /* The wall-clock animator's rate, for a WASM build without the clip-state
   * exports (the engine's world-ticked clips replace it). */
  const NPC_CLIP_FPS = 15;
  /* An actor's shatter companion mesh id is its mesh id plus this
   * (`shardMesh`): 910000 + i lands in the free 960000 band. */
  const SHARD_MESH_OFFSET = 50000;
  /* Floats per actor in a `draw_poses` export (FieldActors::DRAW_POSE_STRIDE). */
  const DRAW_POSE_STRIDE = 8;
  /* Ints per actor in a `clip_states` export (FieldActors::CLIP_STATE_STRIDE). */
  const CLIP_STATE_STRIDE = 4;
  /* Bone sets an actor's memo keeps (`frame`'s `boneMemo`) before it starts
   * over: an idle and a walk clip on the quarter-keyframe grid fit with room
   * for a script's head turns. */
  const BONE_MEMO_CAP = 512;

  /* Pose an object-local mesh into `out` from one frame of a clip: per bone,
   * `Rz . Ry . Rx . v + T`. A character TMD's vertices are relative to their
   * own joint, so without this the parts pile on the origin. */
  function poseInto(out, base, objectIds, frames, partCount, frameIdx) {
    const ff = ((frameIdx % (frames.length / (partCount * 6))) + (frames.length / (partCount * 6)))
      % (frames.length / (partCount * 6));
    const sin = new Float32Array(partCount * 3);
    const cos = new Float32Array(partCount * 3);
    const tr  = new Float32Array(partCount * 3);
    for (let p = 0; p < partCount; p++) {
      const o = (ff * partCount + p) * 6;
      for (let k = 0; k < 3; k++) {
        const a = frames[o + 3 + k] * A2R;
        sin[p * 3 + k] = Math.sin(a);
        cos[p * 3 + k] = Math.cos(a);
        tr[p * 3 + k]  = frames[o + k];
      }
    }
    const n = base.length / 3;
    for (let v = 0; v < n; v++) {
      const o = objectIds[v];
      /* An object past the clip's bone count is not drawn: retail draws as
       * many objects as the clip has bones. The engine cuts the mesh to that
       * count (`mesh_cut`, re-uploaded by `rebind` when a cue binds a clip),
       * so this only guards a pose read in the frame between a cue and the
       * re-upload: surplus objects collapse to a point rather than litter the
       * actor's feet. */
      if (partCount > 0 && o >= partCount) {
        out[v * 3] = 0;
        out[v * 3 + 1] = 0;
        out[v * 3 + 2] = 0;
        continue;
      }
      if (o >= partCount) {
        out[v * 3] = base[v * 3];
        out[v * 3 + 1] = base[v * 3 + 1];
        out[v * 3 + 2] = base[v * 3 + 2];
        continue;
      }
      const sx = sin[o * 3],     cxx = cos[o * 3];
      const sy = sin[o * 3 + 1], cyy = cos[o * 3 + 1];
      const sz = sin[o * 3 + 2], czz = cos[o * 3 + 2];
      let x = base[v * 3], y = base[v * 3 + 1], z = base[v * 3 + 2];
      let ny = y * cxx - z * sx, nz = y * sx + z * cxx; y = ny; z = nz;
      let nx = x * cyy + z * sy;  nz = -x * sy + z * cyy; x = nx; z = nz;
      nx = x * czz - y * sz;      ny = x * sz + y * czz;  x = nx; y = ny;
      out[v * 3]     = x + tr[o * 3];
      out[v * 3 + 1] = y + tr[o * 3 + 1];
      out[v * 3 + 2] = z + tr[o * 3 + 2];
    }
  }

  /* How far from the actor's origin this pose can put a vertex, before the draw's
   * scale. A bone is rigid (`R . v + T`), so an object's vertices stay within its
   * rest radius of the bone's translation; poseInto collapses an object past the
   * clip's bones onto the origin. A sound bound off the bones alone, with no
   * vertex posed. */
  function poseReach(n, bones) {
    if (n.radiiBase !== n.base || n.radiiIds !== n.objectIds) {
      const radii = [];
      for (let v = 0; v < n.objectIds.length; v++) {
        const o = n.objectIds[v];
        const r = Math.hypot(n.base[v * 3], n.base[v * 3 + 1], n.base[v * 3 + 2]);
        if (!(radii[o] >= r)) radii[o] = r;
      }
      n.radii = radii;
      n.radiiBase = n.base;
      n.radiiIds = n.objectIds;
    }
    let reach = 0;
    const parts = bones.length / 6;
    for (let p = 0; p < parts; p++) {
      const r = (n.radii[p] || 0) + Math.hypot(bones[p * 6], bones[p * 6 + 1], bones[p * 6 + 2]);
      if (r > reach) reach = r;
    }
    return reach;
  }

  /* The shatter renderer's draw (`FUN_80029888`; kernel
   * `legaia_render_kernels::shatter`): a body breaking into its triangles no
   * longer shares a vertex between two of them, so it draws from a
   * de-indexed companion mesh. Upload that companion once - every corner `k`
   * takes vertex `idx[k]`'s UV, CBA/TSB, flat colour and bone - and return
   * the record the per-frame pose writes into. The engine's shatter export
   * then hands one object-local position per index each frame. */
  function shardMesh(renderer, meshId, idx, uvs, cba, flat, objectIds, whole) {
    const n = idx.length;
    const uv2 = new Uint8Array(n * 2);
    const ct2 = new Uint16Array(n * 2);
    const fl2 = (flat && flat.length) ? new Uint8Array(n * 4) : null;
    const oid = new Uint32Array(n);
    const ind = new Uint32Array(n);
    for (let k = 0; k < n; k++) {
      const v = idx[k];
      uv2[k * 2] = uvs[v * 2]; uv2[k * 2 + 1] = uvs[v * 2 + 1];
      ct2[k * 2] = cba[v * 2]; ct2[k * 2 + 1] = cba[v * 2 + 1];
      if (fl2) for (let c = 0; c < 4; c++) fl2[k * 4 + c] = flat[v * 4 + c];
      oid[k] = objectIds.length ? objectIds[v] : 0;
      ind[k] = k;
    }
    renderer.uploadSceneMesh(meshId, new Float32Array(n * 3), uv2, ct2, ind, fl2);
    /* A shard has no smooth neighbour: zero normals, the shader's cue for the
     * facet's own, as the native `shatter_vram_mesh` leaves them. A body cut
     * but `whole` (the table renderer's fan) keeps the smoothed ones. */
    const rec = !whole && renderer.sceneMeshes && renderer.sceneMeshes.get(meshId);
    if (rec) rec.cpuNormals = new Float32Array(n * 3);
    return { meshId, objectIds: oid, out: new Float32Array(n * 3) };
  }

  /* Bind one export family by prefix. A missing export comes back as
   * `null`, so a stale cached WASM degrades the way the play page always
   * has (no clip states -> wall-clock animator, and so on). */
  function api(obj, prefix) {
    const f = (name) => (typeof obj[prefix + name] === 'function')
      ? obj[prefix + name].bind(obj) : null;
    return {
      catalog_json: f('catalog_json'),
      mesh: f('mesh'),
      mesh_positions: f('mesh_positions'),
      mesh_uvs: f('mesh_uvs'),
      mesh_cba_tsb: f('mesh_cba_tsb'),
      mesh_shard_cba_tsb: f('mesh_shard_cba_tsb'),
      mesh_indices: f('mesh_indices'),
      mesh_object_ids: f('mesh_object_ids'),
      mesh_flat_rgba: f('mesh_flat_rgba'),
      mesh_cut: f('mesh_cut'),
      live_model: f('live_model'),
      pose_frames: f('pose_frames'),
      pose_dims: f('pose_dims'),
      draw_poses: f('draw_poses'),
      tints: f('tints'),
      clip_states: f('clip_states'),
      live_bones: f('live_bones'),
      morph_states: f('morph_states'),
      morph_base: f('morph_base'),
      shatter_states: f('shatter_states'),
      shatter: f('shatter'),
      exact_positions: f('exact_positions'),
      exact_stamp: f('exact_stamp'),
    };
  }

  /* Upload every catalogued actor's mesh once (ids `meshBase + i`) and pose
   * each to frame 0 - an unposed multi-object character is a heap of limbs
   * at the origin. Uploads EVERY placement, parked ones included: a
   * header-parked placement is exactly the actor a cutscene seats mid-visit,
   * and the per-frame draw skips anyone at the off-map hide box. */
  function upload(renderer, a, meshBase) {
    const recs = [];
    if (!a.catalog_json) return recs;
    const cat = JSON.parse(a.catalog_json() || 'null');
    if (!cat) return recs;
    for (const npc of cat.npcs) {
      let ok = true;
      try { a.mesh(npc.i); } catch (e) { ok = false; }
      if (!ok) continue;
      const base = a.mesh_positions();
      const idx = a.mesh_indices();
      if (!base.length || !idx.length) continue;
      const flat = a.mesh_flat_rgba();
      const meshId = meshBase + npc.i;
      renderer.uploadSceneMesh(meshId, base, a.mesh_uvs(),
        a.mesh_cba_tsb(), idx, flat.length ? flat : null);
      const frames = a.pose_frames(npc.i);
      const dims = a.pose_dims(npc.i);
      const rec = {
        i: npc.i, slot: npc.slot, meshId, base,
        meshCut: a.mesh_cut ? a.mesh_cut(npc.i) : -1,
        objectIds: a.mesh_object_ids(),
        frames, frameCount: dims[0], partCount: dims[1],
        out: new Float32Array(base.length), lastFrame: -1, lastGen: -1,
      };
      if (rec.frameCount > 0) {
        poseInto(rec.out, rec.base, rec.objectIds, rec.frames, rec.partCount, 0);
        renderer.updateSceneMeshPositions(meshId, rec.out);
      }
      recs.push(rec);
    }
    return recs;
  }

  /* Scripted mesh re-bind (the scripted-motion VM's op `0x0E`) and mesh
   * re-cut: re-upload an actor whose live model id or object cut moved since
   * its mesh was built. The engine's own cache key carries both, so asking
   * for an unchanged actor costs one call. */
  function rebind(renderer, a, recs) {
    if (!a.live_model || !recs) return;
    for (const rec of recs) {
      const id = a.live_model(rec.i);
      const modelMoved = id >= 0 && id !== rec.liveModel;
      const cut = a.mesh_cut ? a.mesh_cut(rec.i) : rec.meshCut;
      if (!modelMoved && cut === rec.meshCut) continue;
      if (modelMoved) rec.liveModel = id;
      rec.meshCut = cut;
      let ok = true;
      try { a.mesh(rec.i); } catch (e) { ok = false; }
      if (!ok) continue;
      const base = a.mesh_positions();
      const idx = a.mesh_indices();
      if (!base.length || !idx.length) continue;
      const flat = a.mesh_flat_rgba();
      renderer.uploadSceneMesh(rec.meshId, base, a.mesh_uvs(),
        a.mesh_cba_tsb(), idx, flat.length ? flat : null);
      /* The pose buffers are sized by the mesh, so they go with it. */
      rec.base = base;
      rec.objectIds = a.mesh_object_ids();
      rec.out = new Float32Array(base.length);
      rec.lastFrame = -1;
      rec.lastGen = -1;
      rec.heldBones = null;
      /* A morph staged on the old base must be re-read onto the new one. */
      rec.morphGen = undefined;
    }
  }

  /* One frame of the actor layer: re-pose each actor to the engine's current
   * clip frame (only when it changed), fold in an op-0x4B morph, and push a
   * draw at the world's live position / heading / tilt. `opts`:
   * `advance` (the page is not paused - drives the wall-clock fallback),
   * `skipSlot(slot)` (an actor another pass draws, e.g. a tile-board cell),
   * `culled` (per-entry actor-cull mask, `1` = skip),
   * `extra` (fields merged into each draw). */
  function frame(renderer, a, recs, draws, opts) {
    if (!recs || !recs.length || !a.draw_poses) return;
    const o = opts || {};
    /* The engine's draw pose per actor (`World::field_npc_draw_pose`, the
     * native window's NPC transform): DRAW_POSE_STRIDE floats each -
     * visible, x, y (Y-up), z, yaw, pitch, roll (12-bit units), scale. The
     * page decides nothing about the transform: not the hide, not the
     * heading composition, not the render scale. */
    const np = a.draw_poses();
    /* Op `4C 81` draw tints, `[r, g, b, ir0]` per actor (empty while none
     * is tinted): a constant per-draw cue, the native NPC draw's twin. */
    const ntint = a.tints ? a.tints() : null;
    const clipStates = a.clip_states ? a.clip_states() : null;
    /* A per-entry morph generation that moves whenever the slot's staged
     * deltas do; on a move the object-local base is swapped for the
     * engine's morphed one and re-posed. `-1` = never armed. */
    const morphStates = a.morph_states ? a.morph_states() : null;
    /* Op `43 07`'s deformation, one byte per entry (empty while no actor is
     * breaking up): a marked entry draws its shards instead of its mesh. */
    const shatterStates = (a.shatter_states && a.shatter) ? a.shatter_states() : null;
    const clipFrame = Math.floor(performance.now() / 1000 * NPC_CLIP_FPS);
    for (let k = 0; k < recs.length; k++) {
      const n = recs[k];
      const base = n.i * DRAW_POSE_STRIDE;
      if (base + DRAW_POSE_STRIDE > np.length) continue;
      /* Not drawn: parked in the off-map hide box, or at zero render scale. */
      if (!np[base]) continue;
      if (o.skipSlot && o.skipSlot(n.slot | 0)) continue;
      /* Retail's actor cull under the visible-tile crop (`culled`, one byte
       * per catalog entry; empty = no crop). */
      if (o.culled && n.i < o.culled.length && o.culled[n.i]) continue;
      let morphMoved = false;
      if (morphStates && n.i < morphStates.length) {
        const mg = morphStates[n.i];
        if (mg >= 0 && mg !== n.morphGen) {
          const mb = a.morph_base(n.i);
          if (mb.length === n.base.length) {
            n.base = mb;
            morphMoved = true;
          }
          n.morphGen = mg;
        }
      }
      let posed = false;
      let deferred = null;
      let deferredReach = 0;
      /* PSX mode (`opts.exact`): the engine places the corners where the GTE
       * puts them, in world space (`exact_positions`, the native window's
       * `npc_exact` through the one kernel `ActorGtePlace`), and the draw
       * goes through the camera alone. Recomputed every frame: the GTE's
       * truncations move with the camera. Empty = pose as below. */
      let exactPlaced = false;
      if (o.exact && a.exact_positions && !(shatterStates && shatterStates[n.i])) {
        /* The placement's stamp: while it holds on the same rig, the mesh
         * keeps the corners it was sent under it, and nothing is placed or
         * sent again. */
        const stamp = a.exact_stamp ? a.exact_stamp(n.i) : 0;
        const key = stamp ? 'n' + stamp : null;
        if (key && n.exactBase === n.base && renderer.sceneMeshPositionsKey(n.meshId) === key) {
          renderer.keepSceneMeshPositions(n.meshId);
          exactPlaced = true;
          n.lastFrame = undefined;
          n.lastGen = undefined;
          n.heldBones = null;
        }
        const ex = exactPlaced ? null : a.exact_positions(n.i, n.base, n.objectIds);
        if (ex && ex.length && ex.length === n.base.length) {
          renderer.updateSceneMeshPositions(n.meshId, ex, key);
          n.exactBase = n.base;
          exactPlaced = true;
          n.lastFrame = undefined;
          n.lastGen = undefined;
          n.heldBones = null;
        }
      }
      const cs = n.i * CLIP_STATE_STRIDE;
      if (exactPlaced) {
        /* placed above */
      } else if (clipStates && cs + CLIP_STATE_STRIDE <= clipStates.length) {
        const f = clipStates[cs];
        /* The clip's identity plus the look key's two halves
         * (`ActorLook::pose_key_bits`): a re-target, or a head turning on a
         * held frame. */
        const gen = clipStates[cs + 1] + ':' + clipStates[cs + 2] + ':' + clipStates[cs + 3];
        if (f >= 0 && (morphMoved || f !== n.lastFrame || gen !== n.lastGen)) {
          /* An actor held back last frame has already asked for this pose,
           * and a key it has shown before reads its bones from the memo:
           * the key is the native window's pose-cache key (`NpcPoseKey`), so
           * its bones are a constant. */
          const memoKey = f + ':' + gen;
          let bones = n.heldBones && n.heldFrame === f && n.heldGen === gen
            ? n.heldBones : (n.boneMemo && n.boneMemo.get(memoKey));
          if (!bones) {
            bones = a.live_bones(n.i);
            if (bones.length) {
              if (!n.boneMemo || n.boneMemo.size >= BONE_MEMO_CAP) n.boneMemo = new Map();
              n.boneMemo.set(memoKey, bones);
            }
          }
          if (bones.length) {
            const pose = () => {
              poseInto(n.out, n.base, n.objectIds, bones, bones.length / 6, 0);
              renderer.updateSceneMeshPositions(n.meshId, n.out);
              n.lastFrame = f; n.lastGen = gen;
              n.heldBones = null;
            };
            /* A page that settles its draws against the frame's camera and
             * lights (`renderer.settleHook`) poses a plain actor there, when it
             * is known whether anything will read the pose. */
            if (o.deferPose && !morphMoved && !(shatterStates && shatterStates[n.i])) {
              deferred = pose;
              deferredReach = poseReach(n, bones);
              n.heldBones = bones; n.heldFrame = f; n.heldGen = gen;
            } else {
              pose();
              posed = true;
            }
          }
        }
      } else if ((o.advance || morphMoved) && n.frameCount > 1) {
        const f = clipFrame % n.frameCount;
        if (morphMoved || f !== n.lastFrame) {
          poseInto(n.out, n.base, n.objectIds, n.frames, n.partCount, f);
          renderer.updateSceneMeshPositions(n.meshId, n.out);
          n.lastFrame = f;
          posed = true;
        }
      }
      /* A clip-less entry: its frame-0 rest pose (or its bare object-local
       * mesh) re-staged with the morphed base. */
      if (morphMoved && !posed) {
        if (n.frameCount > 0) {
          poseInto(n.out, n.base, n.objectIds, n.frames, n.partCount, 0);
          renderer.updateSceneMeshPositions(n.meshId, n.out);
        } else {
          renderer.updateSceneMeshPositions(n.meshId, n.base);
        }
      }
      /* The shatter renderer: the engine's shattered object-local corners,
       * posed like the mesh (the live clip bones, else the spawn clip's
       * frame 0, else as they stand) into the de-indexed companion, drawn
       * both sides - `FUN_80029DD8` issues no NCLIP. */
      let drawMeshId = n.meshId;
      let shardNclip;
      if (shatterStates && n.i < shatterStates.length && shatterStates[n.i]) {
        const sp = a.shatter(n.i);
        if (sp.length) {
          if (!n.shard || n.shard.out.length !== sp.length) {
            /* `shatter` left this entry's mesh selected. */
            n.shard = shardMesh(renderer, n.meshId + SHARD_MESH_OFFSET, a.mesh_indices(),
              a.mesh_uvs(), a.mesh_shard_cba_tsb ? a.mesh_shard_cba_tsb(n.i) : a.mesh_cba_tsb(),
              a.mesh_flat_rgba(), a.mesh_object_ids());
          }
          let bones = null, parts = 0, f0 = 0;
          if (clipStates && a.live_bones) {
            bones = a.live_bones(n.i);
            parts = bones.length / 6;
          }
          if ((!bones || !bones.length) && n.frameCount > 0) {
            bones = n.frames; parts = n.partCount;
          }
          if (bones && bones.length && parts > 0) {
            poseInto(n.shard.out, sp, n.shard.objectIds, bones, parts, f0);
            renderer.updateSceneMeshPositions(n.shard.meshId, n.shard.out);
          } else {
            renderer.updateSceneMeshPositions(n.shard.meshId, sp);
          }
          drawMeshId = n.shard.meshId;
          shardNclip = 0;
        }
      }
      const yaw = np[base + 4], pitch = np[base + 5], roll = np[base + 6];
      const actorDraw = Object.assign({
        meshId: drawMeshId,
        x: np[base + 1], y: np[base + 2], z: np[base + 3],
        rotY: -yaw * A2R,
        scale: np[base + 7],
        /* The placement slot, for per-actor engine lookups (the
         * object-effect clip, `play_effect_clip`). */
        npcSlot: n.slot | 0,
      }, o.extra || {});
      if (shardNclip !== undefined) actorDraw.nclip = shardNclip;
      if (deferred) {
        actorDraw.pendingPose = deferred;
        actorDraw.poseReach = deferredReach;
      }
      const tk = n.i * 4;
      if (ntint && tk + 3 < ntint.length && ntint[tk + 3] > 0) {
        actorDraw.cue = { far: [ntint[tk], ntint[tk + 1], ntint[tk + 2]], nearZ: -1, farZ: 0, maxIr0: ntint[tk + 3] };
      }
      /* A tilted actor carries all three of retail's authored angles,
       * composed together (`FUN_8001ADA4` reads X at `+0`, Y at `+2`, Z at
       * `+4`); the yaw-only builder cannot express that, so it takes the
       * whole `Rx * Ry * Rz` model. */
      if (pitch || roll) {
        actorDraw.rotX = pitch * A2R;
        actorDraw.rotZ = roll * A2R;
        actorDraw.model = placementModelEuler(
          actorDraw.x, actorDraw.y, actorDraw.z,
          actorDraw.rotX, yaw * A2R, actorDraw.rotZ, actorDraw.scale);
      }
      /* Placed corners are world space: the model is the frame flip alone. */
      if (exactPlaced) actorDraw.model = placementModelEuler(0, 0, 0, 0, 0, 0, 1);
      draws.push(actorDraw);
    }
  }

  /* The after-images a leap leaves (op `4C 14`; `play_field_clones`, the
   * native window's pass): each the body of a catalogued actor in the pose it
   * was copied in, cued toward the copy's colour. `cache` maps a pool slot to
   * the mesh built for the copy on it. `opts` as `frame`'s `exact` / `extra`,
   * plus `debugCamera`. */
  const CLONE_STRIDE = 14;
  function clones(renderer, rt, a, meshBase, cache, draws, opts) {
    const list = rt.play_field_clones(!!opts.debugCamera);
    if (!list.length) return;
    for (let k = 0; k + CLONE_STRIDE <= list.length; k += CLONE_STRIDE) {
      const actor = list[k], serial = list[k + 1], entry = list[k + 2];
      const meshId = meshBase + actor;
      let c = cache.get(actor);
      if (!c || c.serial !== serial) {
        try { a.mesh(entry); } catch (e) { continue; }
        const base = a.mesh_positions();
        const idx = a.mesh_indices();
        if (!base.length || !idx.length) continue;
        const flat = a.mesh_flat_rgba();
        renderer.uploadSceneMesh(meshId, base, a.mesh_uvs(),
          a.mesh_cba_tsb(), idx, flat.length ? flat : null);
        c = { serial, base, objectIds: a.mesh_object_ids(), posed: false };
        cache.set(actor, c);
      }
      const ex = opts.exact
        ? rt.play_field_clone_exact_positions(actor, c.base, c.objectIds) : null;
      const placed = !!(ex && ex.length && ex.length === c.base.length);
      if (placed) {
        renderer.updateSceneMeshPositions(meshId, ex);
        c.posed = false;
      } else if (!c.posed) {
        const bones = rt.play_field_clone_bones(actor);
        const out = new Float32Array(c.base.length);
        poseInto(out, c.base, c.objectIds, bones, bones.length / 6, 0);
        renderer.updateSceneMeshPositions(meshId, out);
        c.posed = true;
      }
      const yaw = list[k + 6], pitch = list[k + 7], roll = list[k + 8];
      const d = Object.assign({
        meshId, x: list[k + 3], y: list[k + 4], z: list[k + 5],
        rotY: -yaw * A2R, scale: 1, linkRank: list[k + 13],
      }, opts.extra || {});
      if (list[k + 12] > 0) {
        d.cue = { far: [list[k + 9], list[k + 10], list[k + 11]], nearZ: -1, farZ: 0, maxIr0: list[k + 12] };
      }
      if (placed) d.model = placementModelEuler(0, 0, 0, 0, 0, 0, 1);
      else if (pitch || roll) {
        d.rotX = pitch * A2R;
        d.rotZ = roll * A2R;
        d.model = placementModelEuler(d.x, d.y, d.z, d.rotX, yaw * A2R, d.rotZ, 1);
      }
      draws.push(d);
    }
  }

  window.LegaiaFieldActors = { poseInto, shardMesh, api, upload, rebind, frame, clones };
})();
