/* play-view-scene-build.js - PlayView's scene upload.
 *
 * Part of the PlayView class (play-app.js): _rebuild, which uploads a scene
 * on entry - VRAM, the static map and ground, the player and NPC meshes -
 * and the tile-board mesh sync.
 *
 * Classic script. Requires play-view-constants.js and play-app.js first. */
(function () {
  'use strict';

  const {
    A2R, PLAYER_MESH_ID, NPC_MESH_BASE, TILE_MESH_BASE,
  } = window.LegaiaPlayShared;

  /* Where `envMeshSlices` keeps a mesh until the rebuild takes it, past
   * every id a scene uses. */
  const AHEAD_MESH_BASE = 9000000;

  /* How much the meshes of the maps before may take, on the GPU and in the
   * page together: about one large map's. A machine that says it has little
   * memory keeps none. */
  const PARKED_BYTES = (navigator.deviceMemory || 4) >= 8 ? 640 << 20
    : (navigator.deviceMemory || 4) >= 4 ? 256 << 20 : 0;

  /* What a mesh record holds, about: its streams in the page, and on the GPU
   * them and, once sent, 52 bytes of corner words a vertex. */
  function recordBytes(m) {
    let n = 0;
    for (const v of Object.values(m)) if (ArrayBuffer.isView(v)) n += v.byteLength;
    return n + m.vertexCount * (m.primRefsDue ? 40 : 92) + (m.poolBuf ? m.poolPlan.verts * 52 : 0) + (m.weld ? m.weld.verts * 36 + m.indexCount * 4 : 0);
  }

  window.LegaiaUtil.installMethods(window.PlayView, class {

    /* The meshes are built for one of the two looks (`play_set_psx_camera`):
     * this view's, or before the page has set it, the remembered one. */
    _stageMeshLook() {
      const rt = this.rt;
      const psx = this.psxRender === undefined && typeof rt.psx_render === 'function'
        ? rt.psx_render() : !!this.psxRender;
      if (typeof rt.play_set_psx_camera === 'function') rt.play_set_psx_camera(psx);
      this._meshPsx = psx;
    }

    /* Whether a rebuild keeps the meshes whose content it had (`_rebuild`). */
    _keepsEnvMeshes() {
      return typeof this.rt.field_mesh_key === 'function'
        && typeof this.renderer.detachSceneMeshes === 'function';
    }

    /* Build the static meshes `_rebuild` is about to ask for, one a step
     * (`[done, total]`), into the table it keeps meshes from: a scene of
     * hundreds of large cells is seconds of mesh building, and this lets the
     * page answer in between. Nothing here is drawn; what the rebuild does
     * not take it frees. */
    * envMeshSlices() {
      if (!this._keepsEnvMeshes()) return;
      const rt = this.rt, R = this.renderer;
      this._stageMeshLook();
      if (!this._envMeshKeys || this._envMeshKeys.renderer !== R) this._envMeshKeys = { renderer: R, byKey: new Map() };
      const { byKey } = this._envMeshKeys;
      const parked = this._parkedMeshes && this._parkedMeshes.renderer === R ? this._parkedMeshes.maps : [];
      const slots = new Set(rt.field_terrain_slots());
      const placed = rt.field_placement_slots(), anims = rt.field_placement_anim_ids();
      for (let i = 0; i < placed.length; i++) if (!anims[i]) slots.add(placed[i]);
      let done = 0;
      for (const slot of slots) {
        done++;
        /* A lit mesh is built per rotation. */
        if (rt.field_mesh_has_lit_rows(slot)) continue;
        const key = rt.field_mesh_key(slot);
        if (!key || byKey.has(key)) continue;
        const id = AHEAD_MESH_BASE + done;
        const was = parked.find((p) => p.has(key));
        if (was) {
          const rec = was.get(key);
          was.delete(key);
          R.adoptSceneMesh(id, rec);
          byKey.set(key, rec);
          continue;
        }
        if (this._uploadEnvMesh(id, slot)) {
          byKey.set(key, R.sceneMeshRecord(id));
          /* The first lit frame would make the normals of the whole map. */
          R._ensureNormals(R.sceneMeshRecord(id));
        }
        yield [done, slots.size];
      }
    }

    /* Build env slot `slot`'s mesh, posed at the first frame of `anim` (0 for
     * none), and upload it as `meshId`. False when it draws nothing. */
    _uploadEnvMesh(meshId, slot, anim) {
      const rt = this.rt;
      try { rt.field_mesh_posed(slot, anim || 0); }
      catch (e) { return false; }
      const pos = rt.field_mesh_positions();
      const idx = rt.field_mesh_indices();
      if (!pos.length || !idx.length) return false;
      const flat = rt.field_mesh_flat_rgba();
      const R = this.renderer;
      /* A posed mesh fills its corner words again every pose; another sends
       * them when a draw first reads them. */
      R.deferPrimRefs = !anim;
      try {
        R.uploadSceneMesh(meshId, pos, rt.field_mesh_uvs(),
          rt.field_mesh_cba_tsb(), idx, flat.length ? flat : null);
      } finally { R.deferPrimRefs = false; }
      if (!anim && !this._meshPsx) R.prepareBlends(R.sceneMeshRecord(meshId));
      return true;
    }

    /* Keep the meshes of the map just left, by content, for the way back to
     * it: what `prev` still holds. The oldest maps' go when they come to more
     * than `PARKED_BYTES`. Returns the records kept. */
    _parkEnvMeshes(prev) {
      const R = this.renderer;
      if (!this._parkedMeshes || this._parkedMeshes.renderer !== R) this._parkedMeshes = { renderer: R, maps: [] };
      const maps = this._parkedMeshes.maps = this._parkedMeshes.maps.filter((p) => p.size);
      const byKey = new Map();
      /* A lit mesh is shaded for the light it stood in, and is not kept. */
      for (const [key, rec] of prev) if (!key.startsWith('lit:')) byKey.set(key, rec);
      if (byKey.size) maps.push(byKey);
      const kept = new Set(byKey.values());
      const sizes = maps.map((p) => [...p.values()].reduce((n, m) => n + recordBytes(m), 0));
      let sum = sizes.reduce((n, b) => n + b, 0);
      while (maps.length && sum > PARKED_BYTES) {
        const old = maps.shift();
        sum -= sizes.shift();
        /* Freed with the rest of the last build's when they are of it. */
        R.freeSceneMeshRecords([...old.values()].filter((m) => !kept.has(m)));
        for (const m of old.values()) kept.delete(m);
      }
      return kept;
    }

    /* Rebuild the GPU-side scene from whatever the engine currently holds.
     * Runs on entry and whenever the engine walks through a door. */
    _rebuild() {
      /* The slots name another scene's meshes now. */
      this._morphHeld.clear();
      /* Per-scene FX mesh caches + dynamic actor set (mesh ids are per
       * scene upload; a rebuild replaces the whole scene mesh table). */
      this._fieldFx = { fxMeshes: new Map(), packMeshes: new Map() };
      this._dynActors = new Set();
      const rt = this.rt;
      this._stageMeshLook();
      /* The static env meshes the last build uploaded, by content key
       * (`field_mesh_key`: the TMD's bytes and the texels it samples): a slot
       * whose key is unchanged keeps its upload instead of being built
       * again - a pack map rebuilt after an edit (the expansion workbench's
       * preview) re-enters mostly the same meshes. Every other mesh is
       * freed once the static layers are up. */
      const keyOf = this._keepsEnvMeshes() ? (slot) => rt.field_mesh_key(slot) : null;
      const litKeyOf = keyOf && typeof rt.field_lit_mesh_key === 'function'
        ? (slot) => rt.field_lit_mesh_key(slot) : null;
      const prev = this._envMeshKeys && this._envMeshKeys.renderer === this.renderer
        ? this._envMeshKeys.byKey : new Map();
      const detached = keyOf ? this.renderer.detachSceneMeshes() : null;
      if (!keyOf) this.renderer.clearScene();
      const envByKey = new Map();
      const adopted = new Set();
      this._envMeshKeys = { renderer: this.renderer, byKey: envByKey };
      this.staticDraws = [];
      /* Own-object morph meshes (`_applyObjectMorphs`) re-upload for the new scene. */
      this._objMorphUploaded = new Set();
      this._terrainByIdx = null;
      this._terrainFacingLive = null;
      this._staticWindowStamp = undefined;
      this._viewWindowStamp = undefined;
      this._placementCullStamp = undefined;
      this.player = null;
      this.npcs = [];
      this._cloneMeshes = null;
      this.tileMeshSlots = [];   /* board-owned actor slots with an uploaded mesh */
      this.tileActorSlots = new Set();   /* every board-owned slot, drawn or not */
      this.animProps = [];
      this._battle = null;   /* scene swap invalidates the battle upload */

      this.renderer.uploadVram(rt.field_vram_bytes());

      if (rt.field_ground_quad_count() > 0) {
        this.renderer.uploadGround(
          rt.field_ground_positions(), rt.field_ground_uvs(),
          rt.field_ground_cba_tsb(), rt.field_ground_indices(),
          (typeof rt.field_ground_flat_refs === 'function')
            ? rt.field_ground_flat_refs() : null);
      } else {
        this.renderer.uploadGround(new Float32Array(0), null, null, new Uint32Array(0));
      }

      /* Environment meshes, uploaded once per (slot, anim) pair and instanced
       * per placement. `anim` selects the frame-0 **posed** variant of the
       * slot's mesh: a placed prop whose object bind names a clip is a
       * multi-object mesh whose parts are that clip's bones - cupboard doors
       * only sit on the cabinet's front face, and windmill sails on their hub,
       * once the pose is applied (the WASM side falls back to the raw mesh
       * when the pose can't resolve, exactly as the native window does). */
      const POSED_MESH_BASE = 700000;   /* + slot*256 + anim */
      const empty = new Set(), used = new Set();
      const ensure = (slot, anim) => {
        const meshId = anim ? POSED_MESH_BASE + slot * 256 + anim : slot;
        const key = meshId;
        if (used.has(key)) return meshId;
        if (empty.has(key)) return -1;
        const content = (!anim && keyOf) ? keyOf(slot) : '';
        const kept = content ? prev.get(content) : null;
        if (kept) {
          /* Each kept record has one owner. */
          prev.delete(content);
          adopted.add(kept);
          this.renderer.adoptSceneMesh(meshId, kept);
          envByKey.set(content, kept);
          used.add(key);
          return meshId;
        }
        if (!this._uploadEnvMesh(meshId, slot, anim)) { empty.add(key); return -1; }
        if (content && !envByKey.has(content)) envByKey.set(content, this.renderer.sceneMeshRecord(meshId));
        used.add(key);
        return meshId;
      };
      /* The env-slot uploader, kept for `_applyObjectModels` (a motion
       * stream's op-0x0E model swap draws a placed object with another
       * slot's mesh). */
      this._ensureEnvMesh = (slot) => ensure(slot, 0);
      /* Per-animated-placement mesh id space (above the shared env-slot ids and
       * the posed frame-0 variants, below the player / NPC ids). One mesh per
       * animated placement so two props sharing an env slot can sit on
       * different clip frames. */
      const ANIM_PROP_BASE = 800000;
      const uploadPosedInstance = (meshId, slot, anim) => this._uploadEnvMesh(meshId, slot, anim);
      /* Kept for `_applyObjectModels`, which rebuilds a re-staged prop. */
      this._uploadPosedInstance = uploadPosedInstance;
      /* Light-source rows (TMD group flags 0x10..0x17): retail shades each
       * corner through the GTE light against the draw's world normal, so a
       * slot carrying them gets one shaded copy per draw rotation - the
       * `field_lit_mesh` kernel the native window runs. `_syncFieldLight`
       * re-shades them when the live light changes (op 4C 8A). */
      const LIT_MESH_BASE = 1400000;
      this.litEnvMeshes = [];
      this._fieldLightKey = (typeof rt.field_light_key === 'function') ? rt.field_light_key() : '';
      const litSlot = new Map(), litIds = new Map();
      /* `cell`: a terrain / decoration cell, whose record angles fold into
       * the light in the per-cell prep's own order (field_mesh_cell_lit). */
      const ensureLit = (slot, ry, rx, rz, cell) => {
        if (typeof rt.field_mesh_lit !== 'function') return -1;
        let has = litSlot.get(slot);
        if (has === undefined) {
          has = !!rt.field_mesh_has_lit_rows(slot);
          litSlot.set(slot, has);
        }
        if (!has) return -1;
        const rec = { meshId: 0, slot, rx: rx & 0xFFF, ry: ry & 0xFFF, rz: rz & 0xFFF, cell: !!cell };
        const key = `${slot}:${rec.rx}:${rec.ry}:${rec.rz}:${rec.cell ? 1 : 0}`;
        const known = litIds.get(key);
        if (known !== undefined) return known;
        rec.meshId = LIT_MESH_BASE + this.litEnvMeshes.length;
        const light = litKeyOf ? litKeyOf(slot) : '';
        rec.content = light ? `lit:${light}:${key}` : '';
        const kept = rec.content ? prev.get(rec.content) : null;
        if (kept) {
          prev.delete(rec.content);
          adopted.add(kept);
          this.renderer.adoptSceneMesh(rec.meshId, kept);
        } else if (!this._uploadLitEnvMesh(rt, rec)) return -1;
        if (rec.content) envByKey.set(rec.content, kept || this.renderer.sceneMeshRecord(rec.meshId));
        this.litEnvMeshes.push(rec);
        litIds.set(key, rec.meshId);
        return rec.meshId;
      };
      /* `floorBase` is where this list starts inside the concatenated
       * floor-wave offset array (`rt.field_floor_wave_offsets()`, terrain then
       * placements), so a draw the loop below SKIPS - a mesh with
       * no renderable prims - does not shift every later draw's rung. */
      /* Each draw's coplanar lift, already in `pos`: the scene pass draws
       * the tile where it stands and takes the lift in depth only
       * (renderAssembled's `_stageDepthLift`, the native window's
       * FieldDrawLifts), so a lifted tile opens no crack against the
       * neighbour it abuts, in PSX mode as on a clean frame. */
      const liftPerUnit = rt.coplanar_depth_lift_per_unit ? rt.coplanar_depth_lift_per_unit() : 0;
      const push = (slots, pos, rots, anims, rotsX, rotsZ, floorBase, placed, scales, decoStart, lifts) => {
        for (let i = 0; i < slots.length; i++) {
          const anim = anims ? anims[i] : 0;
          let meshId, animRec = null;
          if (anim) {
            /* Animated prop: its own instance, uploaded at the rest pose
             * (frame 0) and re-posed per frame from the engine's live cursor. */
            meshId = ANIM_PROP_BASE + i;
            /* A prop carrying light-source rows is shaded at frame 0 and
             * at its own rotation (`field_mesh_posed_lit`); each re-pose
             * re-shades it (`field_mesh_posed_frame_lit_rgba`), as the
             * native window's off-rest rebuild does. */
            const litRec = (typeof rt.field_mesh_posed_lit === 'function'
              && rt.field_mesh_has_lit_rows(slots[i]))
              ? { meshId, slot: slots[i], anim,
                  rx: rotsX ? (rotsX[i] & 0xFFF) : 0, ry: rots ? (rots[i] & 0xFFF) : 0,
                  rz: rotsZ ? (rotsZ[i] & 0xFFF) : 0 }
              : null;
            if (litRec) {
              if (!this._uploadLitEnvMesh(rt, litRec)) continue;
              this.litEnvMeshes.push(litRec);
            } else if (!uploadPosedInstance(meshId, slots[i], anim)) continue;
            animRec = { meshId, i, slot: slots[i], baseSlot: slots[i], anim, lastFrame: 0, lit: litRec };
          } else {
            meshId = ensureLit(slots[i], rots ? rots[i] : 0,
              rotsX ? rotsX[i] : 0, rotsZ ? rotsZ[i] : 0,
              !placed || (decoStart !== undefined && i >= decoStart));
            if (meshId < 0) meshId = ensure(slots[i], 0);
            if (meshId < 0) continue;
          }
          /* Sky domes and kilometre-wide horizon planes are scene geometry
           * like any other placement: retail draws them, and so does the
           * native window, whose field pass has no sky classifier. The page
           * used to drop them here (the full-map viewer's classifier), which
           * left the opdeene prologue's sepia sky and ridge line a navy void
           * behind the tableau. */
          const draw = {
            meshId,
            x: pos[i * 3], y: -pos[i * 3 + 1], z: pos[i * 3 + 2],
            rotY: -(rots[i] & 0xFFF) * A2R,
            /* The bind record's render scale (`actor[+0x72]`, retail's
             * case-5 `ScaleMatrix`) - 1.0 for nearly every placement. */
            scale: (scales && scales.length > i) ? scales[i] : 1.0,
            /* A terrain or decoration cell: under a GTE draw camera its
             * translation floors under the eye words (GtePlacement::Cell,
             * the native draws' DRAW_ORDER_CELL). */
            gteCell: !placed || (decoStart !== undefined && i >= decoStart),
          };
          /* A placement with an authored X/Z tilt cannot go through the
           * yaw-only path: that builder's negated-yaw convention is a
           * cancellation specific to Ry (see webgl-math.js). Hand it a whole
           * model matrix composed in retail's Rx*Ry*Rz order instead - the
           * same composition crates/engine-render battle_intro::
           * placement_rotation applies natively. Most placements are pure
           * yaw and keep the cheaper path. */
          const rx = rotsX ? (rotsX[i] & 0xFFF) : 0;
          const rz = rotsZ ? (rotsZ[i] & 0xFFF) : 0;
          if (rx || rz) {
            draw.model = placementModelEuler(
              draw.x, draw.y, draw.z,
              rx * A2R, (rots[i] & 0xFFF) * A2R, rz * A2R, draw.scale);
          }
          /* Floor-wave bookkeeping: the rung index this draw's Y came from,
           * and the Y the scene's baked ladder gave it. `_applyFloorWave`
           * re-derives `y` from these when the ladder moves. */
          if (floorBase !== undefined) {
            draw.floorIdx = floorBase + i;
            draw.baseY = draw.y;
            draw.eulerY = (rx || rz)
              ? [rx * A2R, (rots[i] & 0xFFF) * A2R, rz * A2R] : null;
          }
          /* Placed layer only: the index into the engine's per-placement
           * live mask (`_syncStaticWindow`). */
          if (placed) {
            draw.placeIdx = i;
            /* The mesh the placement draws with no model swap live. */
            if (!anim) draw.baseMeshId = meshId;
            /* Where the record put it, for `_applyObjectLive`'s release. */
            draw.baseX = draw.x;
            draw.baseZ = draw.z;
            /* Overworld decorations (the placed list past the landmarks):
             * retail's decoration sweep hazes each one toward 0xD0 by its
             * origin's camera depth - staged per draw by renderAssembled
             * (`decoCue`, the native `world_map_deco_start` twin). */
            if (decoStart !== undefined && i >= decoStart) draw.decoCue = true;
          } else {
            /* Terrain layer only: the index into the engine's visible-tile
             * crop mask (`_syncViewWindow`). This was the `else` of the
             * decoration test, so every non-decoration PLACED draw took a
             * terrain index too, and at retail framing the crop hid
             * placements by the mask entry of an unrelated terrain tile. */
            draw.terrainIdx = i;
          }
          if (lifts && liftPerUnit > 0) {
            const lx = lifts[i * 3], ly = lifts[i * 3 + 1], lz = lifts[i * 3 + 2];
            if (lx || ly || lz) {
              /* The page frame negates Y, as `draw.y` above does. */
              draw.lift = [lx, -ly, lz];
              /* World units of depth pull, taken at the draw origin's
               * depth in the vertex stage (`u_depth_lift`). */
              draw.liftDepth = Math.hypot(lx, ly, lz) * liftPerUnit;
            }
          }
          this.staticDraws.push(draw);
          if (animRec) {
            /* The draw PSX mode places through the GTE (`psxPlaced`). */
            animRec.draw = draw;
            this.animProps.push(animRec);
          }
        }
      };
      const terrainSlots = rt.field_terrain_slots();
      /* Terrain cells carry the record's authored pitch / roll too (vell's
       * trees, bubu1's tilted slabs); the native window composes all three. */
      push(terrainSlots, rt.field_terrain_positions(), rt.field_terrain_rot_y(), null,
        rt.field_terrain_rot_x ? rt.field_terrain_rot_x() : null,
        rt.field_terrain_rot_z ? rt.field_terrain_rot_z() : null, 0, false, null, undefined,
        rt.field_terrain_lifts ? rt.field_terrain_lifts() : null);
      push(rt.field_placement_slots(), rt.field_placement_positions(), rt.field_placement_rot_y(),
        rt.field_placement_anim_ids(),
        rt.field_placement_rot_x ? rt.field_placement_rot_x() : null,
        rt.field_placement_rot_z ? rt.field_placement_rot_z() : null,
        terrainSlots.length, true,
        rt.field_placement_scales ? rt.field_placement_scales() : null,
        rt.field_decoration_start ? rt.field_decoration_start() : undefined,
        rt.field_placement_lifts ? rt.field_placement_lifts() : null);
      /* The last build's meshes this one did not keep. */
      if (detached) {
        const parked = this._parkOnRebuild ? this._parkEnvMeshes(prev) : null;
        this.renderer.freeSceneMeshRecords(
          Array.from(detached.values()).filter((m) => !adopted.has(m) && !(parked && parked.has(m))));
        /* Freed: a later model swap's upload must not adopt one. */
        prev.clear();
      }
      this._floorWaveLive = false;
      this._objectLive = false;
      this._objectTintsLive = false;

      /* Player: geometry once, positions re-uploaded per frame from the pose. */
      this._uploadPlayer();

      /* NPCs: the scene's MAN placements. Upload EVERY placement, parked
       * ones included, and let the per-frame draw skip anyone whose live
       * position is the off-map hide box - the native window's upload rule
       * (`upload_assets`). A header-parked placement is exactly the actor a
       * cutscene seats mid-visit (`A3 <ch> x z`, `CC <ch> 37` - Maya's first
       * meeting in bylon, Noa / Gala materializing beside the player), long
       * after this bind ran; skipping it here left the actor meshless for the
       * whole visit while the engine had it standing on stage. */
      /* The shared actor draw path (js/field-actors.js) over this page's
       * `play_npc_*` exports - the same path, over the same Rust actor layer,
       * the map viewer runs. */
      this._actorApi = window.LegaiaFieldActors.api(rt, 'play_npc_');
      this.npcs = window.LegaiaFieldActors.upload(this.renderer, this._actorApi, NPC_MESH_BASE);

      /* Frame the camera on the player straight away so the first painted frame
       * is already looking at them. */
      this._stageEngineCamera();
    }

    /* Upload a scene mesh for every board-owned actor slot the engine reports,
     * once each. Cheap when no board is installed: the engine returns an empty
     * slot list and this is two array reads.
     *
     * `tileActorSlots` is the exclusion set the generic actor loop consults -
     * the browser twin of the native redraw pass's `is_tile_actor_slot` skip.
     * Teardown (the script closing the board) empties both lists, so a second
     * board in the same scene re-uploads rather than drawing the first one's
     * meshes at the new cells. */
    /* Upload the lead's rig geometry. Runs at scene build, and again when
     * the engine reports a mid-scene rig rebuild (`player_rig_rebuilt`: a
     * lead change, a `CC F8 50` re-stage) - the per-frame pose only
     * replaces positions, so a new rig needs its indices / UVs / texture
     * words too. The native window re-uploads on the same signal. */
    _uploadPlayer() {
      const rt = this.rt;
      this.player = null;
      /* The netplay avatars are copies of this rig: a new rig re-uploads
       * them on next sight (play-view-frame.js). */
      this.netAvatarMeshes = new Set();
      if (!rt.player_has_mesh()) return;
      const base = rt.player_mesh_positions();
      const idx = rt.player_mesh_indices();
      if (!base.length || !idx.length) return;
      const flat = rt.player_mesh_flat_rgba();
      this.renderer.uploadSceneMesh(PLAYER_MESH_ID, base, rt.player_mesh_uvs(),
        rt.player_mesh_cba_tsb(), idx, flat.length ? flat : null);
      this.player = { verts: base.length / 3 };
    }

    _syncTileBoard(rt) {
      const owned = rt.play_tile_actor_slots();
      if (!owned.length) {
        if (this.tileMeshSlots.length) this.tileMeshSlots = [];
        if (this.tileActorSlots.size) this.tileActorSlots = new Set();
        return;
      }
      this.tileActorSlots = new Set(Array.from(owned, (s) => s | 0));
      const want = rt.play_tile_board_slots();
      for (let i = 0; i < want.length; i++) {
        const slot = want[i] | 0;
        if (this.tileMeshSlots.indexOf(slot) >= 0) continue;
        let ok = true;
        try { rt.play_tile_actor_mesh(slot); } catch (e) { ok = false; }
        if (!ok) continue;
        const pos = rt.play_tile_actor_mesh_positions();
        const idx = rt.play_tile_actor_mesh_indices();
        if (!pos.length || !idx.length) continue;
        const flat = rt.play_tile_actor_mesh_flat_rgba();
        this.renderer.uploadSceneMesh(TILE_MESH_BASE + slot, pos,
          rt.play_tile_actor_mesh_uvs(), rt.play_tile_actor_mesh_cba_tsb(),
          idx, flat.length ? flat : null);
        this.tileMeshSlots.push(slot);
      }
    }
  });
})();
