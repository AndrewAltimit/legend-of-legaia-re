/* play-view-battle.js - PlayView's battle branch.
 *
 * Part of the PlayView class (play-app.js): the battle frame (_battleFrame),
 * the battle effect draws and the battle scene upload.
 *
 * Classic script. Requires play-view-constants.js and play-app.js first. */
(function () {
  'use strict';

  const {
    poseInto, BATTLE_FX_BILLBOARD_MESH, IDENTITY_MODEL,
    BATTLE_FX_MODEL_BASE, BATTLE_MESH_BASE, BATTLE_BACKDROP_SPUN_MESH, BATTLE_BACKDROP_SPUN_B_MESH,
    BATTLE_FX_FAR_MESH, uploadFxStream,
  } = window.LegaiaPlayShared;

  /* `camera_frame::BattleLinkClass`: the order retail links a battle's draws
   * in. The bodies run a seat at a time inside class 0, a seat's ghosts ahead
   * of its body and its ground shadow behind it (`battle_body_link_rank`).
   * The effect pool's billboards link ahead of the bodies (the body draw
   * tick's preamble runs the pool's walker). */
  const LINK_POOL = -1, LINK_STAGE = 1, LINK_EFFECT = 2;
  const GHOSTS = 0, BODY = 1, SHADOW = 2;
  const linkSeat = (seat, part) => (1 + 3 * seat + part) / 4096;

  /* Collapse the vertices of the objects a battle body leaves out this frame
   * to a point - the page's not-drawn convention. The list is the engine's:
   * the objects the per-channel model table does not name for the playing
   * stream's channels (FUN_80048A08 after the mesh-variant swap
   * FUN_8004CCD4). Returns whether anything was hidden. */
  function hideObjects(out, objectIds, hidden) {
    if (!hidden || !hidden.length) return false;
    const set = new Set(hidden);
    for (let v = 0; v < objectIds.length; v++) {
      if (set.has(objectIds[v])) {
        out[v * 3] = 0;
        out[v * 3 + 1] = 0;
        out[v * 3 + 2] = 0;
      }
    }
    return true;
  }

  /* The engine's hide list for battle mesh `i` (or its ghost `g`); empty on
   * a cached WASM without the export. */
  function hiddenOf(rt, i, g) {
    try {
      if (g === undefined) {
        return (typeof rt.play_battle_actor_hidden === 'function')
          ? rt.play_battle_actor_hidden(i) : null;
      }
      return (typeof rt.play_battle_actor_ghost_hidden === 'function')
        ? rt.play_battle_actor_ghost_hidden(i, g) : null;
    } catch (e) { return null; }
  }

  /* Battle mesh `i`'s floor clip out of a six-float-per-actor list
   * (`[m0, m1, m2, lo, hi, enable]`), or undefined when it draws unclipped. */
  function clipOf(clips, i) {
    return (clips && clips.length >= (i + 1) * 6 && clips[i * 6 + 5] > 0.5)
      ? clips.subarray(i * 6, i * 6 + 6) : undefined;
  }

  window.LegaiaUtil.installMethods(window.PlayView, class {

    /* ---------- battle 3D scene ---------- */

    /* One battle frame: upload the battle scene on its generation edge, pose
     * each bound actor from the engine's live battle-animation `pose_frame`,
     * take the engine-built battle view-projection (cam.vp), and draw. Returns
     * `false` outside battle (restoring the field VRAM texture on the exit
     * edge) so `_frame` runs its normal field path; `false` too when the
     * engine built no battle render (no monsters decoded) - the field scene
     * then keeps drawing behind the battle HUD, the old behaviour. Guarded
     * against a cached WASM without the battle exports. */
    _battleFrame(rt, skipDraw) {
      if (typeof rt.play_battle_active !== 'function') return false;
      let active = false;
      try { active = !!rt.play_battle_active(); } catch (e) { return false; }
      if (!active) {
        /* Drop the battle VP override whenever battle isn't drawing, even if
         * the battle state was torn down elsewhere (scene swap, trap
         * recovery). The field branch re-stages its own `cam.vp` from the
         * engine camera the same frame. */
        if (this.cam.vp) this.cam.vp = null;
        /* The field ground heightfield is the renderer's own retained pass
         * (`uploadGround`), not a member of the draw list: hand it back on
         * every non-battle frame, not only on the teardown edge below - a
         * scene swap out of a fight clears `_battle` in `_rebuild` first,
         * and the edge then never fires. */
        this.renderer.groundEnable = true;
        this._vrStand = null;
        if (this._battle) {
          /* Battle just ended: drop the battle scene and restore the field
           * VRAM texture. The engine's field-side VRAM was never touched -
           * the battle worked on a throwaway copy, the native exit contract. */
          this._battle = null;
          this.renderer.uploadVram(rt.field_vram_bytes());
          /* Hand the orbit camera back the way the fight found it. */
          if (this._camBeforeBattle) {
            Object.assign(this.cam, this._camBeforeBattle);
            this._camBeforeBattle = null;
          }
        }
        return false;
      }
      const gen = rt.play_battle_generation();
      if (!this._battle || this._battle.gen !== gen) this._uploadBattleScene(rt, gen);
      /* The field scene's ground heightfield (`uploadGround` in `_rebuild`)
       * is a RETAINED renderer pass that `renderAssembled` draws before any
       * placement, whatever the draw list holds - so a battle over a field
       * scene with ground cells drew that field terrain through the battle
       * camera, textured from the battle VRAM: the flat yellow strips and
       * the stray grass / gravel patches around the monster. The native
       * battle pass draws the stage dome, the ground grid, the actors and
       * the FX only. Gate the field pass off for as long as the battle
       * draws; the non-battle branch above turns it back on. */
      this.renderer.setGroundEnable(false);
      const b = this._battle;
      if (!b) return false;
      /* Where a headset stands for this fight, taken from the camera's first
       * pose whether or not one is on: it may be put on later in the fight.
       * Guarded against a cached WASM without the export. */
      if (!this._vrStand && typeof rt.play_battle_vr_stand === 'function') {
        const stand = rt.play_battle_vr_stand();
        if (stand.length) this._vrStand = stand;
      }
      /* Mid-battle VRAM re-stamps (facial animation, status-effect actor
       * recolour, effect CLUT stage): the engine mutated the battle VRAM
       * this tick; re-upload only when texels really changed. Guarded so a
       * cached bundle predating the export still runs. */
      if (typeof rt.play_battle_vram_take_dirty === 'function' && rt.play_battle_vram_take_dirty()) {
        /* Only the rows the re-stamps wrote, where the texture still holds
         * this fight's image; else the whole megabyte. */
        const rows = typeof rt.play_battle_vram_take_rows === 'function' ? rt.play_battle_vram_take_rows() : null;
        if (!(rows && rows.length === 2 && this.renderer.uploadVramRows && this.renderer.uploadVramRows(
          rt.play_battle_vram_rows_view(rows[0], rows[1]), rows[0], 'battle'))) {
          const vram = rt.play_battle_vram_bytes();
          if (vram.length) this.renderer.uploadVram(vram, 'battle');
        }
        if (typeof rt.play_battle_vram_serial === 'function') b.vramSerial = rt.play_battle_vram_serial();
      } else if (typeof rt.play_battle_vram_serial === 'function' &&
                 b.vramSerial != null && rt.play_battle_vram_serial() !== b.vramSerial) {
        /* Residency guard - the page-side half of the native
         * `check_battle_vram_residency`: the engine's battle VRAM moved
         * past the copy the GPU holds (a re-stamp the dirty edge did not
         * report, or an upload the page missed), so re-upload it. */
        const vram = rt.play_battle_vram_bytes();
        if (vram.length) this.renderer.uploadVram(vram, 'battle');
        b.vramSerial = rt.play_battle_vram_serial();
      }
      /* The entry fade stands at full over the whole scene (the
       * retail-faithful load, some 150 vsyncs): the frame is the clear under
       * the fade, and the scene is neither posed nor drawn. Only with no
       * pass that reads the finished scene: bloom's glow adds over the fade. */
      if (this.psxRender && !this.ssao && !this.bloom && !this._postFxWords(rt)
          && typeof rt.play_battle_scene_covered === 'function'
          && rt.play_battle_scene_covered()) {
        return this._renderBattleDraws(rt, [], skipDraw);
      }

      const draws = [];
      /* Backdrop (both copies pre-appended engine-side) + ground grid draw
       * at raw battle world coordinates; actors compose the retail 4x world
       * scale (base matrix 0x8007BF10), pre-scaled here because the page's
       * per-draw `scale` only scales the mesh, not its translation. */
      /* The backdrop pair's own depth cue (`FUN_80050120`'s `+0x78` ramp):
       * pulled toward black through a summon close-up, off the draw at full
       * weight (PROT 0903's fire tunnel). Guarded against a cached WASM
       * without the export. */
      let backdropCue = null;
      let backdropHidden = false;
      if (typeof rt.play_battle_backdrop_cue_json === 'function') {
        try {
          const c = JSON.parse(rt.play_battle_backdrop_cue_json());
          if (c && c.hidden) backdropHidden = true;
          else if (c && c.far) {
            backdropCue = { far: c.far, nearZ: c.near_z, farZ: c.far_z, maxIr0: c.max_ir0 };
          }
        } catch (e) { /* draw uncued */ }
      }
      if (b.backdrop && !backdropHidden) {
        /* Copy A keeps its front faces only; the mesh carries a both-sided
         * copy B once per winding (`backdrop_shell_mesh`), so the cull leaves
         * it both-sided. Guarded against a cached WASM without the export. */
        const shellNclip = (typeof rt.play_battle_backdrop_nclip === 'function')
          ? rt.play_battle_backdrop_nclip() : undefined;
        draws.push({
          meshId: b.backdrop, x: 0, y: 0, z: 0, rotY: 0, scale: 1.0, cue: backdropCue,
          nclip: shellNclip, meanDepth: true, linkClass: LINK_STAGE, stageKey: true,
          linkSpan: b.backdropLinks && b.backdropSpun ? 0 : b.backdropLinks || undefined,
        });
      }
      /* The backdrop's drawn slot 1 (on a stage that keeps object 1, the
       * horizon mist ribbon) turns about Y every battle frame, so it is one
       * copy drawn under the two per-frame models the engine composes -
       * the native window's two draws. */
      if (b.backdropSpun && !backdropHidden
          && typeof rt.play_battle_backdrop_spun_models === 'function') {
        const models = rt.play_battle_backdrop_spun_models();
        /* Copy A culls its back faces (the camera stands outside the
         * ribbon's ring, so its near quads drop); a mirrored copy B draws
         * both sides (`backdrop_copy_nclip`). Guarded against a cached WASM. */
        const spunNclip = (typeof rt.play_battle_backdrop_spun_nclip === 'function')
          ? rt.play_battle_backdrop_spun_nclip() : null;
        for (let o = 0, k = 0; o + 16 <= models.length; o += 16, k++) {
          const spunId = k ? BATTLE_BACKDROP_SPUN_B_MESH : b.backdropSpun;
          /* A wide view thins the mist out ahead of the edge it ends on; the
           * copy takes its own colours back once. */
          const fade = (typeof rt.play_battle_backdrop_spun_fade === 'function')
            ? rt.play_battle_backdrop_spun_fade(k === 1) : [];
          if (fade.length || b.spunFaded[k]) {
            this.renderer.updateSceneMeshFlat(spunId,
              fade.length ? fade : rt.play_battle_backdrop_spun_flat_rgba());
            b.spunFaded[k] = fade.length > 0;
          }
          draws.push({
            meshId: spunId, model: models.slice(o, o + 16), cue: backdropCue,
            nclip: (spunNclip && k < spunNclip.length) ? spunNclip[k] : undefined,
            meanDepth: true, linkClass: LINK_STAGE, stageKey: true,
            linkOffset: k * b.backdropLinks / 2,
            linkSpan: b.backdropLinks ? (o + 32 <= models.length ? 0 : b.backdropLinks) : undefined,
          });
        }
      }
      /* The grid rides the stage's own GTE depth cue (`DAT_80078C1C` outdoor
       * table / indoor grey), as a PER-DRAW cue - nothing else in the frame
       * fogs. The engine resolved the far colour + ramp window at battle
       * entry; the page just attaches it. */
      if (b.ground) {
        /* Battle ambient (`0x8007B7B0`): a summon close-up ramps it down, and
         * the grid's packet colour and cue far colour both follow it. Re-read
         * both only when the engine's key moves - the limb-key pattern.
         * Guarded against a cached WASM without the export. */
        if (typeof rt.play_battle_ground_ambient_key === 'function') {
          const ambientKey = rt.play_battle_ground_ambient_key();
          if (ambientKey !== b.groundAmbientKey) {
            /* One colour over the whole grid, so the page fills the stream
             * it holds. A cached WASM hands the live stream itself, already
             * in the scene's upload the first time. */
            if (b.groundFlat && typeof rt.play_battle_ground_colour === 'function') {
              new Uint32Array(b.groundFlat.buffer).fill((rt.play_battle_ground_colour() | 0xFF000000) >>> 0);
              this.renderer.updateSceneMeshFlat(b.ground, b.groundFlat);
            } else if (b.groundAmbientKey !== undefined) {
              this.renderer.updateSceneMeshFlat(b.ground, rt.play_battle_ground_flat_rgba());
            }
            try {
              const cue = JSON.parse(rt.play_battle_ground_cue_json());
              if (cue && cue.far) {
                b.groundCue = {
                  far: cue.far, nearZ: cue.near_z, farZ: cue.far_z, maxIr0: cue.max_ir0,
                };
              }
            } catch (e) { /* keep the last cue */ }
            b.groundAmbientKey = ambientKey;
          }
        }
        /* Retail's two cell culls (`World::battle_ground_cell_mask`, PSX
         * mode only): the far bracket and the screen reject, over the cells
         * standing at the focus shift. The engine hands the
         * grid with each dropped cell collapsed when the drawn set moves - the
         * native window's masked index list. Guarded against a cached WASM
         * without the export. */
        if (typeof rt.play_battle_ground_cull_key === 'function') {
          /* Both judge the cells from the game's camera, which a headset
           * does not look through. */
          const psx = !!this.psxRender && !(this.vr && this.vr.isActive());
          const cullKey = rt.play_battle_ground_cull_key(psx);
          if (cullKey !== (b.groundCullKey || 0) && b.groundPositions) {
            /* Collapse each dropped cell (sixteen vertices) onto its first
             * vertex, from the positions held since the grid's upload. */
            const mask = rt.play_battle_ground_cull_mask(psx);
            const src = b.groundPositions;
            const pos = b.groundCulled || (b.groundCulled = new Float32Array(src.length));
            pos.set(src);
            const cellFloats = 16 * 3;
            for (let c = 0; c < mask.length; c++) {
              if (mask[c]) continue;
              const o = c * cellFloats;
              for (let v = o + 3; v < o + cellFloats && v < pos.length; v += 3) {
                pos[v] = pos[o]; pos[v + 1] = pos[o + 1]; pos[v + 2] = pos[o + 2];
              }
            }
            this.renderer.updateSceneMeshPositions(b.ground, pos);
            b.groundCullKey = cullKey;
          }
        }
        /* A cast holding `ctx[+0x278]` bit 0 on the floor ambient takes the
         * grid off the screen (`World::battle_ground_grid_drawn`). Guarded
         * against a cached WASM without the export. */
        const groundDrawn = (typeof rt.play_battle_ground_drawn !== 'function')
          || rt.play_battle_ground_drawn();
        if (groundDrawn) {
          /* The grid stands off the origin by the camera focus rounded up
           * to a whole cell, and at the focus height: the translation
           * retail's render pass gives it alone
           * (`World::battle_ground_grid_shift`, in scaled world units).
           * The shift is Y-down as the engine holds it and a placement's
           * `y` is Y-up, so the lift goes in negated: the window's
           * `battle_stage_model` carries the same flip.
           * Guarded against a cached WASM without the exports. */
          const shift = (typeof rt.play_battle_ground_shift_x === 'function')
            ? [rt.play_battle_ground_shift_x(), rt.play_battle_ground_shift_z()] : null;
          const lift = (typeof rt.play_battle_ground_shift_y === 'function')
            ? rt.play_battle_ground_shift_y() : 0;
          /* Retail links every grid quad into one far ordering-table entry
           * (`0x3FEC >> otshift`): the floor never hides what is drawn after
           * it - the native host's `pin_to_far_bucket`. */
          draws.push({
            meshId: b.ground, x: shift ? shift[0] : 0, y: -lift, z: shift ? shift[1] : 0,
            rotY: 0, scale: 1.0, cue: b.groundCue, farBucket: true,
            linkSpan: 0, /* keyed on no entry, so it takes no link place */
          });
        }
      }
      const S = b.scale;
      const tf = rt.play_battle_actor_transforms();
      const seats = typeof rt.play_battle_actor_seats === 'function' ? rt.play_battle_actor_seats() : null;
      const seatOf = (i) => (seats && i < seats.length ? seats[i] : i);
      /* Target-select cursor: the engine resolves `FUN_801DA6B4`'s three
       * render words into a ready [enable, far rgb, max_ir0, model scale] row
       * per actor - the pointed-at monster pulses bright, the rest dim, and
       * the q12 render scale composes about the actor origin. Guarded against
       * a cached WASM without the export. */
      let cursor = null;
      try {
        if (typeof rt.play_battle_actor_cursor === 'function') {
          cursor = rt.play_battle_actor_cursor();
        }
      } catch (e) { /* no cursor tint this frame */ }
      /* Retail draws a battle body single-sided unless its colour word
       * carries the double-sided bit (BattleActorDrawPlan::nclip_mode): one
       * NCLIP word per actor, riding the placement over the battle pass's
       * both-sided word. Guarded against a cached WASM without the export. */
      let nclip = null;
      try {
        if (typeof rt.play_battle_actor_nclip === 'function') {
          nclip = rt.play_battle_actor_nclip();
        }
      } catch (e) { /* frame word only */ }
      /* A body the defeat fade is sinking draws clipped at the stage floor
       * (its node's `+0x42`, World::battle_actor_floor_clip): six floats per
       * actor, `[m0, m1, m2, lo, hi, enable]`, all zero when unclipped.
       * Guarded against a cached WASM without the export. */
      /* A body a cast module tipped (`+0x48`, Mule's wave front) carries a
       * roll the yaw-only placement cannot express: the engine sends it per
       * actor in radians and the draw composes it on the mesh side, the
       * native actor_model twin. Guarded against a cached WASM without the
       * export. */
      let rolls = null;
      try {
        if (typeof rt.play_battle_actor_rolls === 'function') {
          rolls = rt.play_battle_actor_rolls();
        }
      } catch (e) { /* unrolled */ }
      /* A body a cast module pitched (`+0x44`, Barra's dive) turns about X
       * through its origin outside the facing: Rx(-pitch) in this frame, the
       * native actor_model twin. Guarded against a cached WASM without the
       * export. */
      let pitches = null;
      try {
        if (typeof rt.play_battle_actor_pitches === 'function') {
          pitches = rt.play_battle_actor_pitches();
        }
      } catch (e) { /* unpitched */ }
      let floorClips = null;
      try {
        if (typeof rt.play_battle_actor_floor_clips === 'function') {
          floorClips = rt.play_battle_actor_floor_clips();
        }
      } catch (e) { /* draw unclipped */ }
      /* The same clips in the placed space (`battle_actor_placed_floor_clip`):
       * a body drawn on its GTE-placed corners stages this one, as the native
       * window does. A cached WASM without the export keeps such a body's
       * mesh-space clip, which only matches an unplaced draw. Asked only on
       * a frame that clips a body. */
      let placedClips = null;
      try {
        let anyClip = false;
        for (let k = 5; floorClips && k < floorClips.length; k += 6) {
          if (floorClips[k] > 0.5) { anyClip = true; break; }
        }
        if (anyClip && typeof rt.play_battle_actor_placed_floor_clips === 'function') {
          placedClips = rt.play_battle_actor_placed_floor_clips();
        }
      } catch (e) { /* mesh-space clips only */ }
      /* PSX mode places each body's corners where the GTE puts them
       * (`play_battle_actor_exact_positions`, the native window's battle
       * placement through the one kernel `ActorGtePlace::battle`), drawn
       * under the identity model. `window.__psxFloatBattle = true` keeps the
       * f32 pose, the native `LEGAIA_DIAG_FLOAT_BATTLE` probe. */
      const exactOn = !!this.psxRender && !window.__psxFloatBattle
        && typeof rt.play_battle_actor_exact_positions === 'function';
      for (let i = 0; i < b.actors.length; i++) {
        const a = b.actors[i];
        const o = i * 5;
        if (!a || o + 4 >= tf.length || tf[o + 4] < 0.5) continue;   /* inactive */
        let placed = false;
        if (a.objectIds.length) {
          /* Live battle pose (idle loop / hit reaction / staged swing), the
           * same per-bone R.v+T composition every other animator here runs. */
          const pose = rt.play_battle_actor_pose(i);
          /* The playing clip's morph lanes (FUN_800495C8): object-local
           * positions with the lanes' deltas blended in, posed in place of
           * the rest upload this frame. Empty = no lane active. Guarded
           * against a cached WASM without the export. */
          let src = a.base;
          if (typeof rt.play_battle_actor_morph === 'function') {
            const m = rt.play_battle_actor_morph(i);
            if (m.length === a.base.length) src = m;
          }
          /* A swapped-in variant links in its channel, not where its object is
           * stored: the triangles go up again when that order moves. Guarded
           * against a cached WASM without the export. */
          if (typeof rt.play_battle_actor_index_key === 'function') {
            const order = rt.play_battle_actor_index_key(i);
            if (order !== a.indexKey) {
              this.renderer.updateSceneMeshIndices(a.meshId, rt.play_battle_actor_indices(i));
              a.indexKey = order;
            }
          }
          const hidden = hiddenOf(rt, i);
          /* The placement's stamp, with the hidden objects: while both hold
           * on the rest rig, the mesh keeps the corners it was sent under
           * them, and nothing is placed or sent again. */
          const stamp = exactOn && src === a.base
            && typeof rt.play_battle_actor_exact_stamp === 'function'
            ? rt.play_battle_actor_exact_stamp(i) : 0;
          const key = stamp ? stamp + '/' + (hidden && hidden.length ? Array.from(hidden).join(',') : '') : null;
          const kept = !!key && this.renderer.sceneMeshPositionsKey(a.meshId) === key;
          const ex = exactOn && !kept ? rt.play_battle_actor_exact_positions(i, src, a.objectIds) : null;
          if (kept) {
            this.renderer.keepSceneMeshPositions(a.meshId);
            placed = true;
          } else if (ex && ex.length && ex.length === src.length) {
            a.out.set(ex);
            hideObjects(a.out, a.objectIds, hidden);
            this.renderer.updateSceneMeshPositions(a.meshId, a.out, key);
            placed = true;
          } else if (pose.length) {
            poseInto(a.out, src, a.objectIds, pose, pose.length / 6, 0);
            hideObjects(a.out, a.objectIds, hidden);
            this.renderer.updateSceneMeshPositions(a.meshId, a.out);
          } else if (hidden && hidden.length) {
            a.out.set(src);
            hideObjects(a.out, a.objectIds, hidden);
            this.renderer.updateSceneMeshPositions(a.meshId, a.out);
          } else if (src !== a.base || a.morphed) {
            this.renderer.updateSceneMeshPositions(a.meshId, src);
          }
          a.morphed = src !== a.base || !!(hidden && hidden.length && !pose.length);
          a.rig = src;
          /* The untextured half takes the same pose, morph and hidden
           * objects through its own rig. */
          if (a.color) {
            const c = a.color;
            let csrc = c.base;
            if (src !== a.base && typeof rt.play_battle_actor_color_morph === 'function') {
              const cm = rt.play_battle_actor_color_morph(i);
              if (cm.length === c.base.length) csrc = cm;
            }
            c.rig = csrc;
            const ckey = key && csrc === c.base ? key : null;
            if (ckey && this.renderer.sceneMeshPositionsKey(c.meshId) === ckey) {
              this.renderer.keepSceneMeshPositions(c.meshId);
            } else {
              const cex = placed ? rt.play_battle_actor_exact_positions(i, csrc, c.objectIds) : null;
              const cplaced = !!(cex && cex.length === csrc.length);
              if (cplaced) {
                c.out.set(cex);
              } else if (pose.length) {
                poseInto(c.out, csrc, c.objectIds, pose, pose.length / 6, 0);
              } else {
                c.out.set(csrc);
              }
              hideObjects(c.out, c.objectIds, hidden);
              this.renderer.updateSceneMeshPositions(c.meshId, c.out, cplaced ? ckey : null);
            }
          }
        }
        /* Rot limb dimming (FUN_80048A08's per-object colour rule) and the
         * near-camera ghost's flat packets (handler bank 2, one colour per
         * primitive): re-send the actor's packet colours only when the
         * engine's stream changes. Guarded against a cached WASM without the
         * export. */
        if (typeof rt.play_battle_actor_limb_key === 'function') {
          const limbKey = rt.play_battle_actor_limb_key(i);
          if (limbKey !== (a.limbKey || 0)) {
            this.renderer.updateSceneMeshFlat(a.meshId, rt.play_battle_actor_limb_rgba(i));
            if (a.color) {
              this.renderer.updateSceneMeshFlat(a.color.meshId, rt.play_battle_actor_color_rgba(i));
            }
            a.limbKey = limbKey;
          }
        }
        /* Whole-mesh blend (the near-camera ghost pass FUN_8004DC68, the
         * capture / defeat fade): re-send the actor's TSB stream with the
         * colour word's ABE + ABR ORed in when the engine's blend changes.
         * Guarded against a cached WASM without the export. */
        if (typeof rt.play_battle_actor_blend_key === 'function') {
          const blendKey = rt.play_battle_actor_blend_key(i);
          if (blendKey !== (a.blendKey || 0)) {
            this.renderer.updateSceneMeshCbaTsb(a.meshId, rt.play_battle_actor_blend_cba_tsb(i));
            if (a.color) {
              this.renderer.updateSceneMeshCbaTsb(a.color.meshId,
                rt.play_battle_actor_color_cba_tsb(i));
              this.renderer.updateSceneMeshFlat(a.color.meshId, rt.play_battle_actor_color_rgba(i));
            }
            a.blendKey = blendKey;
          }
          /* The draw mode each untextured primitive finds in the GPU's
           * register moves with the frame's links, not with the word. */
          if (a.color && typeof rt.play_battle_actor_color_mode_key === 'function') {
            const modeKey = rt.play_battle_actor_color_mode_key(i);
            if (modeKey !== (a.color.modeKey || 0)) {
              this.renderer.updateSceneMeshCbaTsb(a.color.meshId,
                rt.play_battle_actor_color_cba_tsb(i));
              a.color.modeKey = modeKey;
            }
          }
        }
        /* The shatter renderer (the body's `+0x1BA` word; FUN_80029888):
         * the engine's shattered object-local corners, posed with the live
         * pose into a de-indexed companion mesh drawn in the body's place.
         * Its NCLIP word is already the both-sides one
         * (`play_battle_actor_nclip`). Guarded against a cached WASM. */
        let drawMeshId = a.meshId;
        let shardPlaced = false;
        if (a.objectIds.length && typeof rt.play_battle_actor_shatter === 'function') {
          const sp = rt.play_battle_actor_shatter(i);
          if (sp.length) {
            /* The companion carries the body's live colour and blend
             * streams (the Rot limb dimming, the defeat fade's additive
             * word), so it is rebuilt whenever either moves. */
            const shardKey = (a.limbKey || 0) + ':' + (a.blendKey || 0);
            if (!a.shard || a.shard.out.length !== sp.length || a.shard.key !== shardKey) {
              const ct = (a.blendKey && typeof rt.play_battle_actor_blend_cba_tsb === 'function')
                ? rt.play_battle_actor_blend_cba_tsb(i) : rt.play_battle_actor_cba_tsb(i);
              const fl = (a.limbKey && typeof rt.play_battle_actor_limb_rgba === 'function')
                ? rt.play_battle_actor_limb_rgba(i)
                : ((typeof rt.play_battle_actor_flat_rgba === 'function')
                  ? rt.play_battle_actor_flat_rgba(i) : null);
              a.shard = window.LegaiaFieldActors.shardMesh(this.renderer,
                BATTLE_MESH_BASE + 128 + i, rt.play_battle_actor_indices(i),
                rt.play_battle_actor_uvs(i), ct, fl, a.objectIds);
              a.shard.key = shardKey;
            }
            /* PSX mode stands each shard corner where the GTE puts it, as it
             * does a whole body's. Guarded against a cached WASM. */
            const sx = exactOn && typeof rt.play_battle_actor_shatter_exact === 'function'
              ? rt.play_battle_actor_shatter_exact(i) : null;
            const pose = rt.play_battle_actor_pose(i);
            if (sx && sx.length === sp.length) {
              a.shard.out.set(sx);
              hideObjects(a.shard.out, a.shard.objectIds, hiddenOf(rt, i));
              this.renderer.updateSceneMeshPositions(a.shard.meshId, a.shard.out);
              shardPlaced = true;
            } else if (pose.length) {
              poseInto(a.shard.out, sp, a.shard.objectIds, pose, pose.length / 6, 0);
              hideObjects(a.shard.out, a.shard.objectIds, hiddenOf(rt, i));
              this.renderer.updateSceneMeshPositions(a.shard.meshId, a.shard.out);
            } else {
              this.renderer.updateSceneMeshPositions(a.shard.meshId, sp);
            }
            drawMeshId = a.shard.meshId;
          }
        }
        /* Under PSX mode the table renderer's slab clip writes new corners,
         * their vertices, texels and colours stepped in retail's integers:
         * both halves of a placed raised body are the engine's clipped
         * corners, uploaded as companions of this frame and drawn without
         * the shader clip (`play_battle_clip_build`, the native window's
         * `table_clip_vram_mesh`). A count of 0 is a half the slab keeps
         * none of. Guarded against a cached WASM without the export. */
        let cut = null;
        if (placed && exactOn && drawMeshId === a.meshId && a.rig
            && typeof rt.play_battle_clip_build === 'function') {
          const hid = Uint32Array.from(hiddenOf(rt, i) || []);
          const half = (color, rig, ids, meshId) => {
            const n = rt.play_battle_clip_build(i, color, rig, ids, hid);
            if (n > 0) {
              this.renderer.uploadSceneMesh(meshId, rt.play_battle_clip_positions(),
                rt.play_battle_clip_uvs(), rt.play_battle_clip_cba_tsb(),
                rt.play_battle_clip_indices(), rt.play_battle_clip_flat_rgba());
            }
            return n;
          };
          const n = half(false, a.rig, a.objectIds, BATTLE_MESH_BASE + 192 + i);
          if (n >= 0) {
            a.fan = null;   /* its mesh slot holds the clipped corners now */
            const c = a.color;
            cut = {
              body: n,
              color: c && c.rig ? half(true, c.rig, c.objectIds, BATTLE_MESH_BASE + 224 + i) : 0,
            };
            drawMeshId = BATTLE_MESH_BASE + 192 + i;
          }
        }
        /* A body whose node's `+0x42` is raised draws through the table
         * renderer, which links each quad as two triangles fanned from its
         * first corner, each its own primitive
         * (`play_battle_actor_table_rendered`, the native window's re-cut
         * posed mesh). The page draws a companion broken into those
         * triangles over the corners the body mesh holds this frame.
         * Guarded against a cached WASM without the exports. */
        if (drawMeshId === a.meshId && typeof rt.play_battle_actor_table_rendered === 'function'
            && rt.play_battle_actor_table_rendered(i)) {
          const body = this.renderer.sceneMeshes && this.renderer.sceneMeshes.get(a.meshId);
          const now = body && body.cpuPositions;
          if (now) {
            const fanKey = (a.limbKey || 0) + ':' + (a.blendKey || 0);
            if (!a.fan || a.fan.key !== fanKey) {
              const fidx = rt.play_battle_actor_fan_indices(i);
              const ct = (a.blendKey && typeof rt.play_battle_actor_blend_cba_tsb === 'function')
                ? rt.play_battle_actor_blend_cba_tsb(i) : rt.play_battle_actor_cba_tsb(i);
              const fl = (a.limbKey && typeof rt.play_battle_actor_limb_rgba === 'function')
                ? rt.play_battle_actor_limb_rgba(i)
                : ((typeof rt.play_battle_actor_flat_rgba === 'function')
                  ? rt.play_battle_actor_flat_rgba(i) : null);
              a.fan = window.LegaiaFieldActors.shardMesh(this.renderer,
                BATTLE_MESH_BASE + 192 + i, fidx, rt.play_battle_actor_uvs(i), ct, fl, a.objectIds, true);
              a.fan.idx = fidx;
              a.fan.key = fanKey;
            }
            const fi = a.fan.idx;
            for (let k = 0; k < fi.length; k++) {
              const v = fi[k] * 3;
              a.fan.out[k * 3] = now[v]; a.fan.out[k * 3 + 1] = now[v + 1]; a.fan.out[k * 3 + 2] = now[v + 2];
            }
            this.renderer.updateSceneMeshPositions(a.fan.meshId, a.fan.out);
            drawMeshId = a.fan.meshId;
          }
        }
        const c = (cursor && cursor.length >= (i + 1) * 6) ? i * 6 : -1;
        const roll = (rolls && i < rolls.length) ? rolls[i] : 0;
        draws.push({
          meshId: drawMeshId, linkClass: linkSeat(seatOf(i), BODY),
          /* Retail translation with the frame flip on its Y (`T(F pos)`, like
           * the native actor_model): the battle VP ends in a Y-flip, and the
           * placement model's own flip only turns the mesh, so a body's
           * height `+0x36` (Y-down) is negated here - unnegated, a killed
           * monster the defeat fade sinks rose out of the floor instead. */
          x: tf[o] * S, y: -tf[o + 1] * S, z: tf[o + 2] * S,
          /* Every mesh rests facing +Z and turns by the live battle facing
           * `+0x46` (a seated monster's half-turn, a fleeing party's back).
           * The engine sends glam's yaw; this placement model takes it
           * negated (see placementModelScaledY). */
          rotY: -tf[o + 3],
          scale: (c >= 0) ? S * cursor[c + 5] : S,
          /* The clipped halves went through the table renderer's own winding
           * test, whose survivors draw both-sided. */
          nclip: cut ? 0 : (nclip && i < nclip.length) ? nclip[i] : undefined,
          effectClip: cut ? undefined : clipOf((placed || shardPlaced) && placedClips ? placedClips : floorClips, i),
          cue: (c >= 0 && cursor[c] > 0.5)
            ? {
              far: [cursor[c + 1], cursor[c + 2], cursor[c + 3]],
              nearZ: -1, farZ: 0, maxIr0: cursor[c + 4],
            }
            : null,
          /* A battle body is an actor draw: no ambient occlusion on its own
           * pixels (the native watermark after the backdrop). */
          noOccl: true,
        });
        if (roll) {
          /* Retail's Rz (glam's from_rotation_z), nearest the raw vertices. */
          const d = draws[draws.length - 1];
          const cr = Math.cos(roll), sr = Math.sin(roll);
          d.model = mulMat4(
            placementModelScaledY(d.x, d.y, d.z, d.rotY, d.scale),
            new Float32Array([cr, sr, 0, 0, -sr, cr, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]));
        }
        const pitch = (pitches && i < pitches.length) ? pitches[i] : 0;
        if (shardPlaced
            || (placed && (cut || drawMeshId === a.meshId || (a.fan && drawMeshId === a.fan.meshId)))) {
          /* Placed corners are the world-scaled render frame already. The
           * table renderer's fan companion holds the body mesh's corners of
           * this frame, so it is placed whenever the body is: under the
           * placement model its corners were placed twice, and a summon
           * creature whose node's +0x42 is raised left the screen. */
          draws[draws.length - 1].model = IDENTITY_MODEL;
        } else if (pitch) {
          /* glam's from_rotation_x(-pitch) about the placement point,
           * outermost: T * Rx * T^-1 * model. */
          const d = draws[draws.length - 1];
          const base = d.model || placementModelScaledY(d.x, d.y, d.z, d.rotY, d.scale);
          const c = Math.cos(-pitch), s = Math.sin(-pitch);
          const ty = d.y - (c * d.y - s * d.z), tz = d.z - (s * d.y + c * d.z);
          d.model = mulMat4(
            new Float32Array([1, 0, 0, 0, 0, c, s, 0, 0, -s, c, 0, 0, ty, tz, 1]),
            base);
        }
        /* The body's untextured half: the same draw (placement, cue, clip,
         * NCLIP word) on its companion mesh. A shattering body draws none. */
        if (cut) {
          const body = cut.body > 0 ? draws[draws.length - 1] : draws.pop();
          if (cut.color > 0) {
            draws.push(Object.assign({}, body, { meshId: BATTLE_MESH_BASE + 224 + i }));
          }
        } else if (a.color && (drawMeshId === a.meshId || (a.fan && drawMeshId === a.fan.meshId))) {
          draws.push(Object.assign({}, draws[draws.length - 1], { meshId: a.color.meshId }));
        }
        /* Arts after-image ghosts: the engine's ghost plan (rate-scheduled
         * pose-history depths + per-character colour with the per-ghost
         * decay) drawn as additive copies behind the body - the saturated
         * cue (nearZ -1, maxIr0 1) is the walk's full weight, so every
         * texel is modulated by the ghost RGB (`texel * rgb / 128`) in
         * place of its packet colour, and the mesh's ABE|ABR1 prims ride the blend
         * pass with `strictDepth` (gl.LESS), so a ghost pose coincident
         * with the live body is rejected fragment-for-fragment instead of
         * additively washing the whole mesh - the retail look of a trail
         * in a deeper OT bucket than the body. */
        if (a.ghostMeshIds && a.ghostMeshIds.length && a.objectIds.length
            && typeof rt.play_battle_actor_ghosts === 'function') {
          const gh = rt.play_battle_actor_ghosts(i);
          /* 7 floats per ghost: pushed position, RGB, and the eye-push
           * scale k (the engine already moved the position to
           * eye + k*(pos - eye); multiplying the draw scale by k completes
           * the scale-about-the-eye, so the silhouette is unchanged while
           * the depth sits behind the live body). */
          const STRIDE = 7;
          const count = Math.min(gh.length / STRIDE, a.ghostMeshIds.length);
          for (let g = 0; g < count; g++) {
            const pose = rt.play_battle_actor_ghost_pose(i, g);
            if (!pose.length) continue;
            /* The ghost frame's own clip morph: the walk's draw blends the
             * lanes at the ghost's entry and cursor (FUN_80049348 swaps both
             * before FUN_80048A08). Empty = no lane active on that frame.
             * Guarded against a cached WASM without the export. */
            let gsrc = a.base;
            if (typeof rt.play_battle_actor_ghost_morph === 'function') {
              const gm = rt.play_battle_actor_ghost_morph(i, g);
              if (gm.length === a.base.length) gsrc = gm;
            }
            /* A shattering body's ghost breaks up with it (the walk's draw
             * routes it through the shatter renderer on the node's +0x7A):
             * the engine's shattered corners at the ghost's pose, posed into
             * a de-indexed companion of the ghost mesh, as the body's shards
             * are. Guarded against a cached WASM without the export. */
            let ghostMeshId = a.ghostMeshIds[g];
            let ghostPlaced = false;
            const gsp = (typeof rt.play_battle_actor_ghost_shatter === 'function')
              ? rt.play_battle_actor_ghost_shatter(i, g) : null;
            if (gsp && gsp.length) {
              a.ghostShards = a.ghostShards || [];
              let gs = a.ghostShards[g];
              if (!gs || gs.out.length !== gsp.length) {
                gs = window.LegaiaFieldActors.shardMesh(this.renderer,
                  BATTLE_MESH_BASE + 160 + i * 2 + g, rt.play_battle_actor_indices(i),
                  rt.play_battle_actor_uvs(i), a.ghostCt, a.ghostFlat, a.objectIds);
                a.ghostShards[g] = gs;
              }
              /* PSX mode stands them where the GTE puts them, as the body's.
               * Guarded against a cached WASM without the export. */
              const gsx = exactOn && typeof rt.play_battle_actor_ghost_shatter_exact === 'function'
                ? rt.play_battle_actor_ghost_shatter_exact(i, g) : null;
              if (gsx && gsx.length === gsp.length) {
                gs.out.set(gsx);
                ghostPlaced = true;
              } else {
                poseInto(gs.out, gsp, gs.objectIds, pose, pose.length / 6, 0);
              }
              hideObjects(gs.out, gs.objectIds, hiddenOf(rt, i, g));
              this.renderer.updateSceneMeshPositions(gs.meshId, gs.out);
              ghostMeshId = gs.meshId;
            } else {
              /* PSX mode places a ghost's corners as it places the body's
               * (the walk re-runs the body's own draw on the live node, so
               * its rotation trio and +0x72 scale ride along, at the ghost's
               * ring position), drawn under the identity model. Guarded
               * against a cached WASM without the export. */
              const gex = (exactOn && typeof rt.play_battle_actor_ghost_exact_positions === 'function')
                ? rt.play_battle_actor_ghost_exact_positions(i, g, gsrc, a.objectIds) : null;
              if (gex && gex.length === gsrc.length) {
                a.out.set(gex);
                ghostPlaced = true;
              } else {
                poseInto(a.out, gsrc, a.objectIds, pose, pose.length / 6, 0);
              }
              hideObjects(a.out, a.objectIds, hiddenOf(rt, i, g));
              this.renderer.updateSceneMeshPositions(a.ghostMeshIds[g], a.out);
              /* Its light-source rows shade under the ghost's own word (and a
               * dimmed limb's), so their colours are sent again when either
               * changes. Guarded against a cached WASM without the export. */
              if (typeof rt.play_battle_actor_ghost_lit_rgba === 'function') {
                const j = g * STRIDE;
                const litKey = `${gh[j + 3]},${gh[j + 4]},${gh[j + 5]},${a.limbKey || 0}`;
                a.ghostLitKeys = a.ghostLitKeys || [];
                if (a.ghostLitKeys[g] !== litKey) {
                  const lit = rt.play_battle_actor_ghost_lit_rgba(i, g);
                  if (lit.length) this.renderer.updateSceneMeshFlat(a.ghostMeshIds[g], lit);
                  a.ghostLitKeys[g] = litKey;
                }
              }
            }
            const j = g * STRIDE;
            /* Drawn by link (PSX mode), a ghost stands at its own pose and
             * links twenty buckets behind its corners (meanDepth 1 +
             * DRAW_ORDER_FAR_BUCKETS, the walk's 0x50-byte table offset), as
             * the native window draws it; the eye push is the depth buffer's
             * stand-in. Guarded against a cached WASM. */
            const link = this.psxRender && typeof rt.play_battle_actor_ghost_link_pos === 'function'
              && typeof rt.play_field_prim_order === 'function' && rt.play_field_prim_order()
              ? rt.play_battle_actor_ghost_link_pos(i, g) : null;
            const at = link && link.length === 3 ? link : null;
            draws.push({
              meshId: ghostMeshId, linkClass: linkSeat(seatOf(i), GHOSTS),
              x: (at ? at[0] : gh[j]) * S, y: (at ? at[1] : gh[j + 1]) * S, z: (at ? at[2] : gh[j + 2]) * S,
              rotY: -tf[o + 3],
              scale: at ? S : S * gh[j + 6],
              meanDepth: at ? 1 + 8 : undefined,
              /* Single-sided, as the live body (`BattleGhostDraw::
               * nclip_mode`): both shells additive read twice retail's
               * ghost. Guarded against a cached WASM. */
              nclip: (typeof rt.play_battle_actor_ghost_nclip === 'function')
                ? rt.play_battle_actor_ghost_nclip(i, g) : undefined,
              strictDepth: true,
              cue: {
                far: [gh[j + 3], gh[j + 4], gh[j + 5]],
                /* PSX mode cues at the dispatcher's 0x1001
                 * (battle_afterimage::ghost_ir0); the shatter renderer
                 * takes the weight as stored. */
                nearZ: -1, farZ: 0,
                maxIr0: this.psxRender && !(gsp && gsp.length) ? 4097 / 4096 : 1,
              },
            });
            /* Placed corners are the world-scaled render frame already. */
            if (ghostPlaced) draws[draws.length - 1].model = IDENTITY_MODEL;
            /* The ghost's untextured half: the walk re-runs the body's whole
             * draw, so its F / G prims take the ghost word too (the native
             * window's `BattleGhostUpload::color_mesh`). A shattering ghost
             * draws none. */
            const gc = a.color && a.color.ghostMeshIds[g];
            if (gc && ghostMeshId === a.ghostMeshIds[g]) {
              const c = a.color;
              const cm = rt.play_battle_actor_ghost_color_morph(i, g);
              const csrc = cm.length === c.base.length ? cm : c.base;
              const cex = ghostPlaced
                ? rt.play_battle_actor_ghost_exact_positions(i, g, csrc, c.objectIds) : null;
              if (cex && cex.length === csrc.length) {
                c.out.set(cex);
              } else {
                poseInto(c.out, csrc, c.objectIds, pose, pose.length / 6, 0);
              }
              hideObjects(c.out, c.objectIds, hiddenOf(rt, i, g));
              this.renderer.updateSceneMeshPositions(gc, c.out);
              if (typeof rt.play_battle_actor_color_mode_key === 'function') {
                const modeKey = rt.play_battle_actor_color_mode_key(i, g);
                c.ghostModeKeys = c.ghostModeKeys || [];
                if (modeKey !== (c.ghostModeKeys[g] || 0)) {
                  this.renderer.updateSceneMeshCbaTsb(gc, rt.play_battle_actor_ghost_color_cba_tsb(i, g));
                  c.ghostModeKeys[g] = modeKey;
                }
              }
              draws.push(Object.assign({}, draws[draws.length - 1], { meshId: gc }));
            }
          }
        }
      }
      const fxAt = draws.length;
      this._battleFxDraws(rt, b, draws);
      for (let i = fxAt; i < draws.length; i++) {
        if (draws[i].linkClass === undefined) draws[i].linkClass = LINK_EFFECT;
        draws[i].stageFx = true;
        /* An effect takes no ambient occlusion, as every draw past the native
         * stage's does: a body in front of a card left a halo on it. */
        draws[i].noOccl = true;
      }
      /* Retail links every battle mesh primitive - bodies, ghosts, effect
       * parts, the backdrop shell - at its corners' mean in one ordering
       * table (renderer-port.md, "The battle sorts by each primitive's
       * link"): PSX mode draws each at that depth, as the native window's
       * `set_field_prim_order` does. The grid keeps its far slice. */
      if (this.psxRender && typeof rt.play_field_prim_order === 'function'
          && rt.play_field_prim_order()) {
        for (const d of draws) if (!d.meanDepth) d.meanDepth = 1;
      }

      return this._renderBattleDraws(rt, draws, skipDraw);
    }

    /* Stage the battle camera and draw `draws` under it. */
    _renderBattleDraws(rt, draws, skipDraw) {
      /* Camera: the engine hands the page a READY view-projection - the
       * shared retail phase script's live pose (dialogue close-up / far
       * menu framing + idle orbit / per-character submenu close-up)
       * projected through `battle_cam_script::battle_vp`, the exact matrix
       * the native window renders with. `cam.vp` overrides the orbit
       * construction in buildWorldOrbitVp (and still yields to the VR
       * per-eye override), so the old orbit-remap fudge is gone. Guarded
       * against a cached WASM without the export: the previous camera is
       * kept rather than re-approximated. */
      try {
        if (typeof rt.play_battle_camera_vp === 'function') {
          const c = this.renderer.canvas;
          const vp = rt.play_battle_camera_vp(c.width / Math.max(c.height, 1));
          if (vp && vp.length === 16) this.cam.vp = Float32Array.from(vp);
        }
      } catch (e) { /* keep the previous camera */ }

      this._applySceneClear(rt);
      this._draws = draws;
      if (!skipDraw) this.renderer.renderAssembled(draws, this._ext, this.cam);
      this._fogFrameOk = true;
      return true;
    }

    _battleFxDraws(rt, b, draws) {
      if (typeof rt.play_battle_fx_sync !== 'function') return;
      const c = this.renderer.canvas;
      const aspect = c.width / Math.max(c.height, 1);
      let verts = 0;
      try { verts = rt.play_battle_fx_sync(aspect); } catch (e) { return; }
      if (verts > 0) {
        uploadFxStream(rt, this.renderer, BATTLE_FX_BILLBOARD_MESH, 'play_battle_fx_');
        draws.push({ meshId: BATTLE_FX_BILLBOARD_MESH, model: IDENTITY_MODEL });
      }
      /* In link order the pool's billboards are a stream of their own, linked
       * ahead of the bodies, and each ground shadow one, linked straight after
       * its caster. Guarded against a cached WASM. */
      const linked = (part, linkClass) => {
        const at = draws.length;
        this._fieldFxPartDraw(rt, draws, part);
        if (draws.length > at) draws[at].linkClass = linkClass;
      };
      if (typeof rt.play_battle_fx_pool_part === 'function') {
        const pool = rt.play_battle_fx_pool_part();
        if (pool >= 0) linked(pool, LINK_POOL);
      }
      if (typeof rt.play_battle_fx_shadow_parts === 'function') {
        const shadows = rt.play_battle_fx_shadow_parts();
        for (let i = 0; i < shadows.length; i += 2) linked(shadows[i + 1], linkSeat(shadows[i], SHADOW));
      }
      /* The parts, the draw-kind-4 nodes and the effect models in the one order
       * the engine walks them, as the native window draws them: a baked run, or
       * a model off the fight's mesh cache. */
      const walk = rt.play_battle_fx_walk();
      const mats = rt.play_battle_fx_model_matrices();
      for (let i = 0; i < walk.length; i += 2) {
        if (walk[i] === 0) this._fieldFxPartDraw(rt, draws, walk[i + 1]);
        else this._battleFxModelDraw(rt, b, draws, walk[i + 1], mats);
      }
    }

    /* Effect model or rest-mesh part `i`, uploaded once a fight. */
    _battleFxModelDraw(rt, b, draws, i, mats) {
      const tmd = rt.play_battle_fx_model_tmd(i);
      const meshId = BATTLE_FX_MODEL_BASE + tmd;
      if (!b.fxMeshes.has(tmd)) {
        const pos = rt.play_battle_fx_mesh_positions(tmd);
        const idx = rt.play_battle_fx_mesh_indices(tmd);
        /* Cache the miss too: a pool slot that yields no geometry must not
         * be re-decoded every frame for the life of the fight. */
        b.fxMeshes.set(tmd, !!(pos.length && idx.length));
        if (pos.length && idx.length) {
          this.renderer.uploadSceneMesh(meshId, pos,
            rt.play_battle_fx_mesh_uvs(tmd), rt.play_battle_fx_mesh_cba_tsb(tmd),
            idx, null);
        }
      }
      if (!b.fxMeshes.get(tmd)) return;
      const order = rt.play_battle_fx_model_order(i);
      draws.push({ meshId, model: mats.subarray(i * 16, i * 16 + 16),
        meanDepth: order ? 1 + order : undefined });
    }

    /* The FX batch's far-corner stream: the baked parts and nodes whose
     * colour word links each primitive at its farthest corner
     * (`ColourWord::links_at_far_corner`), drawn with that order word
     * (`meanDepth` 2, read only in PSX mode) - the native window's
     * DRAW_ORDER_FAR_CORNER mark on the same draws. Guarded against a cached
     * WASM without the export. */
    _fxFarDraw(rt, draws, extra) {
      if (typeof rt.play_battle_fx_far_vertex_count !== 'function'
          || rt.play_battle_fx_far_vertex_count() === 0) return;
      uploadFxStream(rt, this.renderer, BATTLE_FX_FAR_MESH, 'play_battle_fx_far_');
      draws.push(Object.assign({ meshId: BATTLE_FX_FAR_MESH, model: IDENTITY_MODEL,
        meanDepth: 2, fxOrder: 1 }, extra));
    }

    /* Upload the freshly-built battle scene: the battle VRAM (stage + flame
     * atlas + monster/party texture bands), the backdrop, the ground grid
     * and one mesh per bound battle actor. Actor slots that fail to decode
     * keep a null placeholder so the array stays index-parallel with the
     * engine's transform/pose exports. */
    _uploadBattleScene(rt, gen) {
      this._battle = null;
      const vram = rt.play_battle_vram_bytes();
      if (!vram.length) return;
      this.renderer.uploadVram(vram, 'battle');
      const vramSerial = (typeof rt.play_battle_vram_serial === 'function')
        ? rt.play_battle_vram_serial() : null;
      const up = (meshId, pos, uvs, ct, idx, flat, linkPlaces, normals) => {
        if (!pos.length || !idx.length) return 0;
        this.renderer.uploadSceneMesh(meshId, pos, uvs, ct, idx,
          (flat && flat.length) ? flat : null, normals, undefined, linkPlaces);
        return meshId;
      };
      const b = {
        gen,
        vramSerial,
        scale: (typeof rt.play_battle_world_scale === 'function')
          ? rt.play_battle_world_scale() : 4.0,
        backdrop: 0, backdropSpun: 0, spunFaded: [false, false], ground: 0, actors: [],
        /* global-TMD-pool index -> "this slot uploaded geometry", so an FX
         * model decodes once per fight (and a dud slot is not retried). */
        fxMeshes: new Map(),
        /* The ground grid's per-stage depth cue, in the renderer's per-draw
         * cue shape. Resolved engine-side (`play_battle_ground_cue_json` =
         * the SCUS outdoor table / indoor grey), null when no grid is up. */
        groundCue: null,
      };
      try {
        const cue = JSON.parse(rt.play_battle_ground_cue_json());
        if (cue && cue.far) {
          b.groundCue = {
            far: cue.far, nearZ: cue.near_z, farZ: cue.far_z, maxIr0: cue.max_ir0,
          };
        }
      } catch (e) { /* an unreadable cue just leaves the grid uncued */ }
      /* The pair links a copy at a time, the spun slot inside its own copy's
       * walk: the shell's and the slot's primitives take their places in it.
       * Guarded against a cached WASM without the exports. */
      const walked = typeof rt.play_battle_backdrop_link_places === 'function';
      b.backdropLinks = walked ? rt.play_battle_backdrop_link_total() : 0;
      const shell = rt.play_battle_backdrop_positions();
      /* How far the stage reaches, for a headset's far plane. */
      b.span = 2 * shell.reduce((m, v) => Math.max(m, Math.abs(v)), 0);
      b.backdrop = up(BATTLE_MESH_BASE, shell,
        rt.play_battle_backdrop_uvs(), rt.play_battle_backdrop_cba_tsb(),
        rt.play_battle_backdrop_indices(), rt.play_battle_backdrop_flat_rgba(),
        walked ? rt.play_battle_backdrop_link_places() : undefined,
        (typeof rt.play_battle_backdrop_normals === 'function')
          ? rt.play_battle_backdrop_normals() : undefined);
      /* Guarded against a cached WASM without the exports. */
      if (typeof rt.play_battle_backdrop_spun_positions === 'function') {
        const spun = (id) => up(id,
          rt.play_battle_backdrop_spun_positions(), rt.play_battle_backdrop_spun_uvs(),
          rt.play_battle_backdrop_spun_cba_tsb(), rt.play_battle_backdrop_spun_indices(),
          rt.play_battle_backdrop_spun_flat_rgba(),
          walked ? rt.play_battle_backdrop_spun_link_places() : undefined);
        b.backdropSpun = spun(BATTLE_BACKDROP_SPUN_MESH);
        spun(BATTLE_BACKDROP_SPUN_B_MESH);
      }
      b.groundCullKey = 0;
      b.groundCulled = null;
      b.groundPositions = Float32Array.from(rt.play_battle_ground_positions());
      b.groundFlat = (typeof rt.play_battle_ground_flat_rgba === 'function')
        ? Uint8Array.from(rt.play_battle_ground_flat_rgba()) : null;
      b.ground = up(BATTLE_MESH_BASE + 1, b.groundPositions,
        rt.play_battle_ground_uvs(), rt.play_battle_ground_cba_tsb(),
        rt.play_battle_ground_indices(), b.groundFlat);
      const n = rt.play_battle_actor_count();
      for (let i = 0; i < n; i++) {
        const base = rt.play_battle_actor_positions(i);
        const idx = rt.play_battle_actor_indices(i);
        if (!base.length || !idx.length) { b.actors.push(null); continue; }
        const meshId = BATTLE_MESH_BASE + 16 + i;
        /* Actors carry their packet colours like every other TMD draw - the
         * shader's `texel * colour / 128` is retail's only lighting term, so
         * an actor uploaded without them reads flat against a modulated
         * backdrop. Older bundles have no export: fall back to null. */
        const actorFlat = (typeof rt.play_battle_actor_flat_rgba === 'function')
          ? rt.play_battle_actor_flat_rgba(i) : null;
        this.renderer.uploadSceneMesh(meshId, base, rt.play_battle_actor_uvs(i),
          rt.play_battle_actor_cba_tsb(i), idx,
          (actorFlat && actorFlat.length) ? actorFlat : null);
        const rec = {
          meshId, base,
          objectIds: rt.play_battle_actor_object_ids(i),
          indexKey: (typeof rt.play_battle_actor_index_key === 'function')
            ? rt.play_battle_actor_index_key(i) : 0,
          out: new Float32Array(base.length),
          ghostMeshIds: [],
        };
        /* Arts after-image ghosts (retail FUN_80049348, plan from the shared
         * `World::battle_ghost_draws`): two extra copies of the actor mesh on
         * the body's own textured path, every prim raised to
         * semi-transparent additive (the ABE bit and ABR mode 1 ORed into
         * its TSB, as FUN_80043390 ORs the ghost word's mode byte into each
         * packet), posed per frame from the engine's pose-history ring.
         * Retail's ghost is not a flat fill: the walk hands the ordinary
         * object draw a colour word and a full weight, and the prim bank it
         * selects still emits textured packets, so the ghost is the body's
         * texture modulated by the ghost colour - the per-draw cue below.
         * Guarded so a cached WASM without the export just skips the
         * layer. */
        if (rec.objectIds.length
            && typeof rt.play_battle_actor_ghosts === 'function') {
          const gcb = rt.play_battle_actor_cba_tsb(i);
          const ghostCt = new Uint16Array(gcb.length);
          for (let k = 0; k + 1 < gcb.length; k += 2) {
            ghostCt[k] = gcb[k];
            ghostCt[k + 1] = gcb[k + 1] | 0x8020;   /* ABE | ABR 1 (B + F) */
          }
          /* The ghost word's handler bank writes flat packets. Guarded
           * against a cached WASM. */
          const ghostRgba = (typeof rt.play_battle_actor_ghost_rgba === 'function')
            ? rt.play_battle_actor_ghost_rgba(i) : actorFlat;
          for (let g = 0; g < 2; g++) {
            const gid = up(BATTLE_MESH_BASE + 32 + i * 2 + g, base,
              rt.play_battle_actor_uvs(i), ghostCt, idx,
              (ghostRgba && ghostRgba.length) ? ghostRgba : null);
            if (gid) rec.ghostMeshIds.push(gid);
          }
          /* Kept for a shattering ghost's de-indexed companion. */
          rec.ghostCt = ghostCt;
          rec.ghostFlat = (actorFlat && actorFlat.length) ? actorFlat : null;
        }
        /* Pose to the rest/idle frame immediately: an unposed multi-part
         * character is a heap of limbs at the origin. (Empty objectIds =
         * the engine uploaded a statically-posed fallback mesh.) */
        if (rec.objectIds.length) {
          const pose = rt.play_battle_actor_pose(i);
          if (pose.length) {
            poseInto(rec.out, rec.base, rec.objectIds, pose, pose.length / 6, 0);
            hideObjects(rec.out, rec.objectIds, hiddenOf(rt, i));
            this.renderer.updateSceneMeshPositions(meshId, rec.out);
          }
        }
        /* The body's untextured half (its F / G prims, which the textured
         * upload skips): a second scene mesh, every vertex an untextured fill
         * (alpha 0), posed by its own object ids with the body's pose each
         * frame and drawn beside it (`play_battle_actor_color_*`; the native
         * window's `build_battle_body_color_meshes`). Guarded against a
         * cached WASM without the exports. */
        if (rec.objectIds.length
            && typeof rt.play_battle_actor_color_positions === 'function') {
          const cp = rt.play_battle_actor_color_positions(i);
          if (cp.length) {
            const cid = BATTLE_MESH_BASE + 64 + i;
            this.renderer.uploadSceneMesh(cid, cp, new Uint8Array((cp.length / 3) * 2),
              rt.play_battle_actor_color_cba_tsb(i), rt.play_battle_actor_color_indices(i),
              rt.play_battle_actor_color_rgba(i));
            rec.color = {
              meshId: cid, base: cp,
              objectIds: rt.play_battle_actor_color_object_ids(i),
              out: new Float32Array(cp.length),
              ghostMeshIds: [],
            };
            /* Its after-image twins, under the ghost word. */
            if (rec.ghostMeshIds.length
                && typeof rt.play_battle_actor_ghost_color_cba_tsb === 'function') {
              for (let g = 0; g < 2; g++) {
                const gid = BATTLE_MESH_BASE + 80 + i * 2 + g;
                this.renderer.uploadSceneMesh(gid, cp, new Uint8Array((cp.length / 3) * 2),
                  rt.play_battle_actor_ghost_color_cba_tsb(i), rt.play_battle_actor_color_indices(i),
                  rt.play_battle_actor_ghost_color_rgba(i));
                rec.color.ghostMeshIds.push(gid);
              }
            }
          }
        }
        if (rec.color) {
          const pose = rt.play_battle_actor_pose(i);
          if (pose.length) {
            const c = rec.color;
            poseInto(c.out, c.base, c.objectIds, pose, pose.length / 6, 0);
            hideObjects(c.out, c.objectIds, hiddenOf(rt, i));
            this.renderer.updateSceneMeshPositions(c.meshId, c.out);
          }
        }
        b.actors.push(rec);
      }
      /* Remember the field camera so battle exit can restore its framing. */
      if (!this._camBeforeBattle) {
        this._camBeforeBattle = Object.assign({}, this.cam);
      }
      this._battle = b;
    }
  });
})();
