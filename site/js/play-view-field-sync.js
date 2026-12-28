/* play-view-field-sync.js - PlayView's per-frame field state sync.
 *
 * Part of the PlayView class (play-app.js): what the engine reports about
 * the field scene each frame and the renderer has to follow - the static
 * placement window and cull, the field light, the view window, ground and
 * floor waves, and the live (moved / turned), parked, re-modelled and tinted
 * objects.
 *
 * Classic script. Requires play-app.js first. */
(function () {
  'use strict';

  window.LegaiaUtil.installMethods(window.PlayView, class {

    /* One engine frame + one draw (the draw is skipped while VR presents). */
    /* Re-derive every static draw's Y from the engine's LIVE floor-height
     * ladder.
     *
     * The sixteen-rung ladder a scene loads from its MAN header is not static:
     * field-VM op `0x4C` nibble-9 sub-`0xE` rewrites all sixteen rungs and
     * sub-`0..2` sets one oscillating every frame, which is the travelling
     * wave under `jou`'s organic Seru interior. Retail's per-cell terrain
     * emitters re-read the ladder every frame; this page bakes its draw
     * positions once per scene, so the engine hands back a per-draw Y offset
     * instead (`field_floor_wave_offsets`, terrain draws then placement draws)
     * and this folds it in. The array comes back EMPTY while the ladder sits
     * where the scene loaded it, so the common scene pays one call and no
     * iteration; `_floorWaveLive` is what returns the draws to their baked Y on
     * the falling edge.
     *
     * The page's world frame negates retail Y, so the offset subtracts. */
    /* The sub-area window sweep's placements live on the engine's windowed
     * static-object list (retail FUN_801D7B50, re-planned on every camera
     * re-centre). The engine answers which placement draws are live through
     * the same `field_env::placed_draw_live` kernel the native window asks;
     * the page re-reads that mask only when the list or the retail-windowing
     * option changed. With windowing off (the default) every entry is live. */
    _syncStaticWindow(rt) {
      if (typeof rt.field_placement_live !== 'function') return;
      const stamp = rt.field_static_window_stamp();
      if (stamp === this._staticWindowStamp) return;
      this._staticWindowStamp = stamp;
      const live = rt.field_placement_live();
      for (const d of this.staticDraws) {
        if (d.placeIdx === undefined) continue;
        d.winHidden = d.placeIdx < live.length && live[d.placeIdx] === 0;
        d.hidden = d.winHidden || !!d.cullHidden || !!d.parkHidden;
      }
    }

    /* The camera-occlusion fade's per-draw mask: only the static draws that
     * stand between the eye and the player may dissolve
     * (`field_occlusion_fade_draws`, terrain draws then placements - the
     * `FadeDraws` set the native window tests per draw). The rest of the
     * environment, the walk ground included, stays solid (`occlSolid`,
     * staged as `u_occl_allow == 2`), so a wall beside or behind the player
     * never dissolves with the one in front. With no fade staged every
     * draw returns to plain environment. */
    _syncOcclusionDraws(rt, staged) {
      const mask = staged && typeof rt.field_occlusion_fade_draws === 'function'
        ? rt.field_occlusion_fade_draws() : null;
      const live = !!(mask && mask.length);
      if (!live && !this._occlMaskLive) return;
      this._occlMaskLive = live;
      const nTerrain = live ? rt.field_terrain_slots().length : 0;
      for (const d of this.staticDraws) {
        if (!live) { d.occlSolid = false; d.occlBody = false; continue; }
        const i = d.terrainIdx !== undefined ? d.terrainIdx
          : d.placeIdx !== undefined ? nTerrain + d.placeIdx : -1;
        const hole = i >= 0 && i < mask.length ? mask[i] : 0;
        d.occlSolid = hole === 0;
        /* 2 = ground or a roof in it: a hole the character's size. */
        d.occlBody = hole === 2;
      }
      this.renderer.occlGroundSolid = live;
    }

    /* Every placed object is a field actor, and retail's actor tick culls it
     * (FUN_801D79E8: outside the region box, or outside the visible tile
     * window widened by its record's cull radius) - the draw walk then skips
     * it. The engine answers through the same
     * `field_view_window::placed_actor_visible` kernel the native window asks;
     * the mask is empty while the visible-tile crop does not apply, and the
     * page re-reads it only when the cull view moves. */
    _syncPlacementCull(rt) {
      if (typeof rt.field_placement_cull_stamp !== 'function') return;
      const stamp = rt.field_placement_cull_stamp(this.debugCamera);
      if (stamp === this._placementCullStamp) return;
      this._placementCullStamp = stamp;
      const culled = stamp ? rt.field_placement_culled(this.debugCamera) : [];
      for (const d of this.staticDraws) {
        if (d.placeIdx === undefined) continue;
        d.cullHidden = d.placeIdx < culled.length && culled[d.placeIdx] === 1;
        d.hidden = !!d.winHidden || d.cullHidden || !!d.parkHidden;
      }
    }

    /* Retail's visible-tile crop (FUN_801F7088 and the ground emitters it
     * calls): only the cells the camera's tile window reaches are drawn. The
     * engine answers through the same `field_view_window` kernel the native
     * window asks - a per-terrain-draw mask plus a cropped ground index list -
     * and the page re-reads both only when the rectangle's stamp moves. At
     * the Retail distance preset it walks retail's window, at Far / Farther
     * (no drag / tilt / zoom) the window widened to the preset; a dragged,
     * tilted or zoomed camera and `F3` lift the window and keep the walk
     * region, so another region's cells never draw. */
    /* Upload one lit env copy: slot `rec.slot` shaded at the draw rotation
     * `(rec.rx, rec.ry, rec.rz)` under the world's live field light. */
    _uploadLitEnvMesh(rt, rec) {
      try {
        if (rec.anim) rt.field_mesh_posed_lit(rec.slot, rec.anim, rec.rx, rec.ry, rec.rz);
        else if (rec.cell && typeof rt.field_mesh_cell_lit === 'function') {
          rt.field_mesh_cell_lit(rec.slot, rec.rx, rec.ry, rec.rz);
        } else rt.field_mesh_lit(rec.slot, rec.rx, rec.ry, rec.rz);
      }
      catch (e) { return false; }
      const pos = rt.field_mesh_positions();
      const idx = rt.field_mesh_indices();
      if (!pos.length || !idx.length) return false;
      const flat = rt.field_mesh_flat_rgba();
      this.renderer.uploadSceneMesh(rec.meshId, pos, rt.field_mesh_uvs(),
        rt.field_mesh_cba_tsb(), idx, flat.length ? flat : null);
      return true;
    }

    /* Re-shade the lit env copies when the live field light moves (op
     * 4C 8A - koin3's cutscene records drop it to black and back). */
    _syncFieldLight(rt) {
      if (!this.litEnvMeshes || !this.litEnvMeshes.length
          || typeof rt.field_light_key !== 'function') return;
      const key = rt.field_light_key();
      if (key === this._fieldLightKey) return;
      this._fieldLightKey = key;
      for (const rec of this.litEnvMeshes) {
        this._uploadLitEnvMesh(rt, rec);
        /* The record a rebuild would keep holds another light's shading now. */
        if (rec.content && this._envMeshKeys) this._envMeshKeys.byKey.delete(rec.content);
        rec.content = '';
      }
      /* An animated lit prop went back to its rest pose with the upload:
       * the next frame re-poses and re-shades it at its live cursor. */
      if (this.animProps) {
        for (const p of this.animProps) if (p.lit) { p.lastFrame = -1; p.litFrame = -1; }
      }
    }

    _syncViewWindow(rt) {
      if (typeof rt.field_view_window_stamp !== 'function') return;
      const stamp = rt.field_view_window_stamp(this.debugCamera);
      if (stamp === this._viewWindowStamp) return;
      this._viewWindowStamp = stamp;
      const live = rt.field_terrain_live(this.debugCamera);
      for (const d of this.staticDraws) {
        if (d.terrainIdx === undefined) continue;
        d.hidden = d.terrainIdx < live.length && live[d.terrainIdx] === 0;
      }
      if (this.renderer.setGroundIndices && rt.field_ground_quad_count() > 0) {
        this.renderer.setGroundIndices(rt.field_ground_indices_cropped(this.debugCamera));
      }
    }

    /* The ground surface itself under the live ladder: retail's ground pass
     * (PROT 0900 `FUN_801F6D48`) takes each cell's four corner tiers through
     * the ladder on every frame it draws, so the walk ground deforms per
     * vertex - jouina's pulsing path, concnow's flesh pits - not just the
     * meshes standing on it. `field_ground_live_positions` comes back empty
     * on a frame the ladder did not move. */
    _applyGroundWave(rt) {
      if (!rt.field_ground_live_positions || !this.renderer.updateGroundPositions) return;
      const pos = rt.field_ground_live_positions();
      if (!pos.length) return;
      this.renderer.updateGroundPositions(pos,
        (typeof rt.field_ground_flat_refs === 'function') ? rt.field_ground_flat_refs() : null);
    }

    _applyFloorWave(rt) {
      if (!rt.field_floor_wave_offsets) return;
      const wave = rt.field_floor_wave_offsets();
      if (!wave.length) {
        if (!this._floorWaveLive) return;
        for (const d of this.staticDraws) {
          if (d.floorIdx === undefined || d.liveModel) continue;
          d.y = d.baseY;
          if (d.model) d.model[13] = d.y;
        }
        this._floorWaveLive = false;
        return;
      }
      for (const d of this.staticDraws) {
        if (d.floorIdx === undefined || d.floorIdx >= wave.length || d.liveModel) continue;
        d.y = d.baseY - wave[d.floorIdx];
        if (d.model) d.model[13] = d.y;
      }
      this._floorWaveLive = true;
    }

    /* A placed object a script has moved (an `A3` seat, an op-`4C 42` lift -
     * chitei2's falling boulder) or turned (op 0x38, `4C 48` - town0c's exit
     * rocks) draws at its actor, as retail's case-5 draw does. The engine
     * composes the whole model - spawn transform, floor offset, turn about
     * the draw's origin, displacement - through the kernel the native window
     * runs (`field_env::live_placed_model`) and hands it over in the page's
     * frame: 16 floats per placement, all zero for one nothing has touched,
     * EMPTY while nothing is live. The page does no matrix math here; it
     * adopts the model or returns the draw to the one it baked. Runs BEFORE
     * `_applyFloorWave`, which leaves a live draw's Y to the engine and
     * re-seats a draw this pass has just released. */
    _applyObjectLive(rt) {
      if (!rt.field_placement_live_models) return;
      const live = rt.field_placement_live_models();
      if (!live.length && !this._objectLive) return;
      let released = false;
      for (const d of this.staticDraws) {
        if (d.placeIdx === undefined) continue;
        const k = d.placeIdx * 16;
        if (k + 15 < live.length && live[k + 15] !== 0) {
          if (!d.liveModel) {
            d.liveModel = true;
            /* Not the camera-facing model the last frame drew. */
            const faced = d.faceModel && d.model === d.faceModel;
            d.bakedModel = (faced ? d.faceBase : d.model) || null;
          }
          d.model = live.subarray(k, k + 16);
          d.x = d.model[12];
          d.y = d.model[13];
          d.z = d.model[14];
        } else if (d.liveModel) {
          d.liveModel = false;
          if (d.bakedModel) d.model = d.bakedModel; else delete d.model;
          d.bakedModel = null;
          d.x = d.baseX;
          d.z = d.baseZ;
          released = true;
        }
      }
      /* A released draw's Y is the floor pass's again. */
      if (released) this._floorWaveLive = true;
      this._objectLive = live.length > 0;
    }

    /* A camera-facing terrain / decoration cell (record flags +0x12 & 0x380:
     * rugi's candle glows, the vell forest trees) is rebuilt against this
     * frame's engine camera: retail's decoration pass FUN_801F7088 drops the
     * flagged axes from the camera rotation before the cell's own. The engine
     * hands back [terrain index, 9 column-major floats] per cell - the linear
     * part in the page frame - or an EMPTY array (no such cell, or the page
     * drew through its own orbit, when every cell returns to its baked
     * model). The native window rebuilds the same draws
     * (`gte::decoration_cell_basis`). Runs after the camera is staged. */
    _applyTerrainFacing(rt) {
      this._applyPlacementFacing(rt);
      if (!rt || typeof rt.field_terrain_facing !== 'function') return;
      const vp = this.cam && this.cam.vp;
      const m = vp ? rt.field_terrain_facing(vp) : [];
      if (!m.length && !this._terrainFacingLive) return;
      if (!this._terrainByIdx) {
        this._terrainByIdx = new Map();
        for (const d of this.staticDraws) {
          if (d.terrainIdx !== undefined) this._terrainByIdx.set(d.terrainIdx, d);
        }
      }
      const seen = new Set();
      for (let k = 0; k + 9 < m.length; k += 10) {
        const d = this._terrainByIdx.get(m[k]);
        if (!d) continue;
        if (d.facingBase === undefined) d.facingBase = d.model || null;
        d.model = new Float32Array([
          m[k + 1], m[k + 2], m[k + 3], 0,
          m[k + 4], m[k + 5], m[k + 6], 0,
          m[k + 7], m[k + 8], m[k + 9], 0,
          d.x, d.y, d.z, 1,
        ]);
        seen.add(d);
      }
      if (this._terrainFacingLive) {
        for (const d of this._terrainFacingLive) {
          if (seen.has(d)) continue;
          if (d.facingBase) d.model = d.facingBase; else delete d.model;
          delete d.facingBase;
        }
      }
      this._terrainFacingLive = seen.size ? seen : null;
    }

    /* A placed object whose record turns it to the camera (+0x12 & 0x380 in
     * the actor's +0x52: doman's light in the tube) is rebuilt the same
     * way, over the actor's live matrix: FUN_8001ADA4's static arm hands it
     * to FUN_8001CF50 (`gte::placed_object_facing_model`). A draw no longer
     * listed returns to the model `_applyObjectLive` left it, unless that
     * pass re-seated it this frame. */
    _applyPlacementFacing(rt) {
      if (!rt || typeof rt.field_placement_facing !== 'function') return;
      const vp = this.cam && this.cam.vp;
      const m = vp ? rt.field_placement_facing(vp) : [];
      const was = this._placementFacingLive;
      if (!m.length && !was) return;
      const at = new Map();
      for (let k = 0; k + 9 < m.length; k += 10) at.set(m[k], k);
      const live = new Set();
      for (const d of this.staticDraws) {
        if (d.placeIdx === undefined) continue;
        const k = at.get(d.placeIdx);
        /* Still holding last frame's facing: its own model comes back first. */
        if (d.faceModel && d.model === d.faceModel) {
          if (d.faceBase) d.model = d.faceBase; else delete d.model;
        }
        delete d.faceModel;
        delete d.faceBase;
        if (k === undefined) continue;
        d.faceBase = d.model || null;
        d.faceModel = new Float32Array([
          m[k + 1], m[k + 2], m[k + 3], 0,
          m[k + 4], m[k + 5], m[k + 6], 0,
          m[k + 7], m[k + 8], m[k + 9], 0,
          d.x, d.y, d.z, 1,
        ]);
        d.model = d.faceModel;
        live.add(d);
      }
      this._placementFacingLive = live.size > 0;
    }

    /* A placed object a script parks at the hide box after the scene built
     * its draws (rugi's entry script runs `A3 06 7F 7F` on the stone block the
     * opened wall leaves behind) stops drawing: retail's case-5 draw reads the
     * actor, which now stands off the map. The engine hands back a
     * per-placement mask (1 = parked) ending at the last parked one, or an
     * EMPTY array while none is;
     * `_objectParkedLive` clears the flags on the falling edge. The native
     * window skips the same set (`World::hidden_object_records`). */
    _applyObjectParked(rt) {
      if (!rt.field_placement_parked) return;
      const m = rt.field_placement_parked();
      if (!m.length && !this._objectParkedLive) return;
      for (const d of this.staticDraws) {
        if (d.placeIdx === undefined) continue;
        const parked = d.placeIdx < m.length && m[d.placeIdx] === 1;
        if (parked === !!d.parkHidden) continue;
        d.parkHidden = parked;
        d.hidden = !!d.winHidden || !!d.cullHidden || parked;
      }
      this._objectParkedLive = m.length > 0;
    }

    /* A placed object whose actor carries a draw tint (op `4C 81`: the
     * `+0x74` colour / `+0x78` blend retail stages as the far colour and
     * IR0 - chitei2's hologram panels go black once the generator is down)
     * draws with a constant per-draw cue. The engine hands back a
     * per-placement [r, g, b, ir0] or an EMPTY array while nothing is
     * tinted. The native window stages the same table
     * (`World::object_draw_tints`) on its placed draws. */
    /* A placed object whose scripted-motion stream swapped its model (op
     * 0x0E - koin3's video wall cycles its panels) draws with the swapped-in
     * env slot's mesh. The engine hands back a per-placement slot (-1 =
     * none) or an EMPTY array while no stream has swapped one; the native
     * window draws through the same table (`World::object_live_models`). */
    _applyObjectModels(rt) {
      if (!rt.field_placement_models || !this._ensureEnvMesh) return;
      const m = rt.field_placement_models();
      if (!m.length && !this._objectModelsLive) return;
      for (const d of this.staticDraws) {
        if (d.placeIdx === undefined || d.baseMeshId === undefined) continue;
        const slot = d.placeIdx < m.length ? m[d.placeIdx] : -1;
        let id = d.baseMeshId;
        if (slot >= 0) {
          const swapped = this._ensureEnvMesh(slot);
          if (swapped >= 0) id = swapped;
        }
        /* An own-object morph (`_applyObjectMorphs`) is staged on the
         * drawn model already. */
        d.meshId = d.ownMorphId !== undefined ? d.ownMorphId : id;
      }
      /* An animated prop re-staged with its clip bound poses the new model
       * off that clip (`World::placed_prop_live_model`, the native posed
       * pass's rule): its own instance is rebuilt on the swapped slot. */
      for (const p of this.animProps) {
        const want = p.i < m.length && m[p.i] >= 0 ? m[p.i] : p.baseSlot;
        if (want === p.slot || want === p.badSlot) continue;
        const from = p.slot;
        p.slot = want;
        if (p.lit) p.lit.slot = want;
        const up = p.lit ? this._uploadLitEnvMesh(rt, p.lit)
          : this._uploadPosedInstance(p.meshId, want, p.anim);
        if (!up) {
          p.slot = from;
          p.badSlot = want; /* not retried every frame */
          if (p.lit) p.lit.slot = from;
          continue;
        }
        p.lastFrame = p.litFrame = -1;
      }
      this._objectModelsLive = m.length > 0;
    }

    _applyObjectTints(rt) {
      if (!rt.field_placement_tints) return;
      const t = rt.field_placement_tints();
      if (!t.length && !this._objectTintsLive) return;
      for (const d of this.staticDraws) {
        if (d.placeIdx === undefined) continue;
        const k = d.placeIdx * 4;
        if (k + 3 < t.length && t[k + 3] > 0) {
          d.cue = { far: [t[k], t[k + 1], t[k + 2]], nearZ: -1, farZ: 0, maxIr0: t[k + 3] };
        } else if (d.cue) {
          delete d.cue;
        }
      }
      this._objectTintsLive = t.length > 0;
      /* The word's primitive-flag byte (field-VM `4C D6`, chitei2's corridor
       * pillars): a placed object forcing every prim semi-transparent in one
       * ABR mode, as FUN_80043390 ORs the byte into each packet. Guarded
       * against a cached WASM without the export. */
      if (typeof rt.field_placement_blends !== 'function') return;
      const b = rt.field_placement_blends();
      if (!b.length && !this._objectBlendsLive) return;
      for (const d of this.staticDraws) {
        if (d.placeIdx === undefined) continue;
        const m = d.placeIdx < b.length ? b[d.placeIdx] : -1;
        if (m >= 0) d.forceSemi = m;
        else if (d.forceSemi !== undefined) delete d.forceSemi;
      }
      this._objectBlendsLive = b.length > 0;
    }

    /* Object-effect clip (field-VM `4C C2` raises an actor's `+0x42`):
     * retail clips that actor's mesh to the slab its object-effect row
     * stages. Each placed object (`placeIdx`) and NPC (`npcSlot`) draw asks
     * the engine's `play_effect_clip` for its mesh-space slab, handing the
     * page model it will draw with; the native window stages the same
     * kernel (`World::object_effect_mesh_clip`) on its draws. One cheap
     * `play_effect_clip_live` call a frame while no actor has it raised. */
    _applyEffectClips(rt, draws) {
      if (typeof rt.play_effect_clip_live !== 'function') return;
      let live = false;
      try { live = rt.play_effect_clip_live(); } catch (e) { live = false; }
      if (!live && !this._effectClipsLive) return;
      for (const d of draws) {
        let kind = -1, key = 0;
        if (d.placeIdx !== undefined) { kind = 0; key = d.placeIdx; }
        else if (d.npcSlot !== undefined) { kind = 1; key = d.npcSlot; }
        else if (d.effectPlayer) { kind = 2; key = 0; }
        if (kind < 0) continue;
        if (!live) { delete d.effectClip; continue; }
        const m = this.renderer.sceneMeshes && this.renderer.sceneMeshes.get(d.meshId);
        if (!m) continue;
        const model = this.renderer._placementModel(d, m);
        let c = null;
        try { c = rt.play_effect_clip(kind, key >>> 0, model); } catch (e) { c = null; }
        if (c && c.length >= 6) d.effectClip = c; else delete d.effectClip;
      }
      this._effectClipsLive = live;
    }

    /* Scripted mesh re-bind (the scripted-motion VM's op `0x0E`): the engine
     * records the actor's new model id per placement slot, and
     * `play_npc_live_model` reports it per catalog entry (`-1` = still the
     * spawn model). An NPC's mesh is uploaded once at scene build, so a swap
     * the script makes later needs this re-upload; the engine's own cache key
     * carries the bound id, so asking for an unswapped NPC costs one call and
     * hands back the same mesh. The native window's twin is
     * `rebind_live_npc_models` in its asset uploader - same world field, same
     * `SceneModelBank` resolve.
     *
     * The same re-upload follows a move in the mesh's object cut
     * (`play_npc_mesh_cut`): retail draws as many objects as the actor's clip
     * has bones, and a placement whose first clip came from a later ANIMATE
     * cue (rikuroa's party Noa) was built uncut - the native window cuts it
     * at pose time. */
    _rebindLiveNpcModels(rt) {
      if (!this._actorApi) this._actorApi = window.LegaiaFieldActors.api(rt, 'play_npc_');
      window.LegaiaFieldActors.rebind(this.renderer, this._actorApi, this.npcs);
    }
  });
})();
