/* play-view-frame.js - PlayView's frame.
 *
 * Part of the PlayView class (play-app.js): _frame (input, engine tick,
 * camera, the field draw), the screen-primitive and fog-volume passes, the
 * renderer state staged once ahead of every draw branch (_stageFrameState),
 * the scene clear and the field effect draws.
 *
 * Classic script. Requires play-view-constants.js and play-app.js (which
 * also holds ScreenPrimPass) first. */
(function () {
  'use strict';

  const {
    padMaskOf, azimuthUnits, PLAYER_MESH_ID, A2R, TILE_MESH_BASE,
    DYN_ACTOR_MESH_BASE, CLONE_MESH_BASE, BATTLE_FX_BILLBOARD_MESH, IDENTITY_MODEL,
    FIELD_FX_PACK_MESH_BASE, FIELD_FX_PART_MESH_BASE, FIELD_FX_PART_RUN_BASE, BATTLE_FX_MODEL_BASE,
    uploadFxStream,
  } = window.LegaiaPlayShared;
  const ScreenPrimPass = window.LegaiaScreenPrimPass;

  window.LegaiaUtil.installMethods(window.PlayView, class {

    /* One display frame's sim ticks through the engine's `play_frame_ticks`,
     * then the page's follow-up its report names. Returns `false` after an
     * engine trap (the loop is already stopped). */
    _frameTicks(rt, steps) {
      /* The page speaks over the engine camera's compass azimuth only where
       * it has something the engine cannot know: the VR gaze, and its own
       * orbit vantage (`F3`, or a frame the engine handed no matrix). */
      let pad = this.pad;
      /* The workbench's map editor (`?xwpreview=1`) has no player: no pad
       * reaches the lead until its Test play (`editorNoPlayer`). */
      if (this.editorNoPlayer) { pad = 0; this.pulse.clear(); }
      if (this._vrDrive) {
        rt.set_camera_azimuth(this._vrDrive.azimuth);
        const vr = this._vrDrive.pad;
        pad = this.pad | vr;
        /* A menu reads presses, not levels: a controller's are kept, as a
         * key's are, for the next tick to take. */
        this._vrPulse = (this._vrPulse || 0) | (vr & ~(this._vrHeld || 0));
        this._vrHeld = vr;
      } else if (this.debugCamera || !this.cam.vp) {
        rt.set_camera_azimuth(azimuthUnits(this.cam.yaw));
      }
      /* While the on-screen pad is up its own Cross and Triangle read what
       * they do to a cast, in place of the engine's hint line. */
      const touchPad = window.__playTouchPad;
      const touch = !!(touchPad && touchPad.shown());
      if (touch && typeof rt.play_cast_pace_offer === 'function') {
        touchPad.setCastOffer(rt.play_cast_pace_offer());
      }
      if (touch !== this._touchPrompts && typeof rt.play_set_touch_prompts === 'function') {
        this._touchPrompts = touch;
        rt.play_set_touch_prompts(touch);
      }
      /* A button let go and pressed again since the last tick: the field and
       * a fight read the pad's levels, which would show it held throughout.
       * This frame's ticks see it up, the next frame's see the press. */
      const again = [...this.pulse].filter((k) => this._tickHeld && this._tickHeld.has(k));
      const up = padMaskOf(again);
      let r;
      try { r = JSON.parse(rt.play_frame_ticks(steps, (padMaskOf(this.pulse) & ~up) | (this._vrPulse || 0), pad & ~up)); } catch (e) {
        this._onEngineTrap('engine tick', e);
        return false;
      }
      /* A frame that ran a tick spent its edges; one that ran none keeps
       * them for the next. */
      if (r.ticks > 0) {
        this._tickHeld = new Set([...this.held, ...this.pulse]);
        this.pulse.clear();
        this._vrPulse = 0;
        for (const k of again) { this.pulse.add(k); this._tickHeld.delete(k); }
        this._repack();
      }
      /* A game asked for in the address has come up. Noted by the step that
       * brought it: a page that frames this one looks now and then, and could
       * miss a game that ended between two looks. */
      if (window.__playMinigameUp && !window.__playMinigameBegun) {
        const { mode } = JSON.parse(rt.state_json());
        window.__playMinigameBegun = mode !== 'Field' && mode !== 'WorldMap';
      }
      /* The frame's controller rumble (`BootSession::rumble_frame`). */
      if (window.legaiaSetRumble && typeof rt.play_rumble_levels === 'function') {
        try {
          const lv = rt.play_rumble_levels();
          window.legaiaSetRumble(lv[0] || 0, lv[1] || 0);
        } catch (e) { /* no rumble this frame */ }
      }
      if (r.menu_opened) this._ensureMenuBlitters();
      if (r.name_committed) this._nameCommitted();
      this._serveXaStage(rt);
      /* The post-tick presentation state: the grade, tint and depth cue
       * this frame stages are the ones the ticks left. */
      if (typeof rt.play_cutscene_state_json === 'function') {
        try { this._cut = JSON.parse(rt.play_cutscene_state_json()); }
        catch (e) { /* keep the pre-tick read */ }
      }
      /* The engine entered a scene (the intro skip's hand-off, a door): its
       * geometry swapped under the page. */
      if (r.scenes && r.scenes.length) {
        try {
          this.scene = r.scenes[r.scenes.length - 1];
          this._rebuild();
          if (this.vr) this.vr.respawn();
          if (this.opts.onScene) for (const sc of r.scenes) this.opts.onScene(sc);
        } catch (e) {
          this._onEngineTrap('scene rebuild', e);
          return false;
        }
      } else if (r.player_rig_rebuilt) {
        /* The lead's rig swapped mid-scene (cave01 hands the party to
         * Noa): re-upload its whole geometry, not just the pose. */
        try { this._uploadPlayer(); } catch (e) {
          this._onEngineTrap('player rig upload', e);
          return false;
        }
      } else if (this._fieldFrame && this.psxRender !== undefined && this._meshPsx !== this.psxRender) {
        /* The PlayStation pixel look was switched: the scene's meshes are
         * built for one of the two. A fight or a minigame owns the VRAM
         * while it runs, so one switched there waits for the field. */
        try { this._rebuild(); } catch (e) {
          this._onEngineTrap('scene rebuild', e);
          return false;
        }
      }
      /* The party wipe returned to the title (the engine started the title
       * theme): hand back to the page, which re-runs the boot title. */
      const handedOver = !!(r.quit && this.opts.onQuit);
      if (handedOver) this.opts.onQuit();
      /* The page's title owns the screen from here, and paints the overlay
       * canvas the stopped view has just handed back: this frame draws
       * nothing more, or its `over` pass would hide that canvas again. */
      if (handedOver) return false;
      /* A card Load closed the menu and is being landed: the menu's last
       * picture stands until the landing draws, or the scene being left
       * would flash up, lit, for one frame in between. */
      if (r.menu_ticked && this._afterMenuTicks()) return false;
      return true;
    }

    _frame(skipDraw) {
      const rt = this.rt;
      /* A movie's opaque overlay covers the GL view and the engine holds the
       * world under it: the frame syncs with the engine as ever and issues no
       * GL draw, as a VR session's does. Every pass that reads the frame reads
       * one drawn earlier in the same frame, so the first frame after the movie
       * draws what it would have. The 2D overlay and the transition readback's
       * declaration follow what the page would otherwise show. */
      const presenting = !skipDraw;
      /* An encounter's load window: the display keeps an earlier frame (held),
       * or this frame is kept for the transition to sample. */
      let introHeld = false, introKeep = false;
      this._pictureHeld = false;
      if (this._movieCovers()) skipDraw = true;
      /* Ahead of the tick, not after the draw: the engine leaves the transition
       * layer off the arming frame only for a host that will read it back (a VR
       * session, which skips the read, keeps the transition from its first frame),
       * and a fight armed on the runtime's very first frame had no declaration
       * yet, so its readback took the transition's own strips over stale VRAM. */
      if (typeof rt.play_set_intro_readback === 'function') {
        rt.play_set_intro_readback(presenting);
      }
      /* Gamepad buttons enter the same held / pulse sets the keyboard
       * fills, so every reader below (menu, name entry, field tick) sees
       * one pad word whichever device pressed it. */
      if (window.legaiaPollGamepad && window.legaiaPollGamepad(this.held, this.pulse)) {
        this._repack();
      }
      this._dropHeldOffPad();
      const stepping = this.stepOnce;
      /* `focusPaused`: the page's *Pause when not focused* (play.html);
       * `settingsPaused`: the option panels are over the picture
       * (play-settings-panel.js). */
      const advance = (!this.paused && !this.focusPaused && !this.settingsPaused) || stepping;
      this.stepOnce = false;

      /* Opening-chain / cutscene presentation state (narration crawl, title
       * card, prologue grade, intro-skip availability). Read before the menu
       * and the ticks: while the timeline owns the scene the pad is frozen
       * and the pause menu stays shut, exactly as the native window gates. */
      this._cut = null;
      /* A frame that ticks reads it after them (`_frameTicks`), and nothing
       * between here and there reads it. */
      if (!advance && typeof rt.play_cutscene_state_json === 'function') {
        try { this._cut = JSON.parse(rt.play_cutscene_state_json()); }
        catch (e) { this._cut = null; }
      }

      /* FMV beats (STR / MDEC): the engine holds the world in
       * `SceneMode::Cutscene` while a movie is open; the movie lane reads
       * the segment off the page's disc, installs it, draws the
       * frames over the GL view and finishes the beat. The sim keeps
       * ticking - the hold is engine-side. */
      if (window.LegaiaPlayFmv) {
        try { window.LegaiaPlayFmv.service(rt, this.canvas.parentNode); }
        catch (e) { console.warn('play fmv', e); }
      }

      /* Drain this display frame's SIM steps once, before anything reads
       * them. Whichever arm owns the frame spends them - the field tick
       * below, or a modal overlay that freezes it - which is the native
       * window's own shape: it drains its ticks first and each tick routes
       * to whichever arm is active.
       *
       * THE DENOMINATION LAW, and it is shared with the native host: one
       * `World::tick` advances the simulation by exactly ONE RETAIL DISPLAY
       * FRAME. How many ticks a display frame runs is the engine's rule, not
       * this page's: `play_drain_sim_steps` is the same kernel the native
       * redraw drains through (`engine-core::frame_step::SimStepper` - whole
       * 1/60 s ticks, at most four a frame, and a longer gap dropped rather
       * than carried). Two local spellings of that rule drifted once already
       * (the native one carried its backlog, this one dropped it) - see
       * `docs/tooling/host-drift.md` and the units-per-second oracle
       * `crates/engine-core/tests/sim_cadence_wall_speed.rs`
       * (retail walk = 480 world units/second, run = 720). The JavaScript
       * accumulator below survives only for a cached wasm bundle that
       * predates the export. */
      let simSteps = 0;
      const shared = typeof rt.play_drain_sim_steps === 'function';
      if (advance) {
        const TICK_DT = 1000 / 60;
        const now = performance.now();
        if (stepping) {
          simSteps = 1;
          this._simAccum = 0;
          if (shared) rt.play_resync_sim_clock();
        } else if (shared) {
          simSteps = rt.play_drain_sim_steps(now - this._simLast);
        } else {
          this._simAccum += now - this._simLast;
          if (this._simAccum > TICK_DT * 4) this._simAccum = TICK_DT * 4;
          simSteps = Math.floor(this._simAccum / TICK_DT);
          this._simAccum -= simSteps * TICK_DT;
        }
        this._simLast = now;
      }

      /* The screens the engine has up need their blitters staged. */
      this._stageScreenBlitters();
      if (advance) {
        /* The frame's ticks, owner by owner, in the engine
         * (`play_frame_ticks` over `BootSession::claim_tick`, the order the
         * native window's `sim_tick` hands its ticks through): a host
         * screen (the pause menu, the party-wipe hold), the naming prompt,
         * the intro skip, the pause press, a menu-overlay screen, then the
         * field. What follows here is the page's own part. */
        if (!this._frameTicks(rt, simSteps)) return;
      } else {
        /* Keep the sim clock current while paused so unpausing doesn't dump the
         * accumulated wall-clock gap as a burst of catch-up ticks. */
        this._simLast = performance.now();
        /* Paused only - a modal overlay above already spent this frame's
         * drain, and its sub-tick remainder must carry or an overlay stepped
         * by `simSteps` would never step on a display above 60 Hz. */
        if (!advance && typeof rt.play_resync_sim_clock === 'function') {
          rt.play_resync_sim_clock();
        }
      }

      /* The scene's floor-height ladder is script-animated (field-VM op `0x4C`
       * nibble-9): fold its live rungs into the baked static draws so the drawn
       * ground undulates with the walk heightfield. Costs one WASM call per
       * frame and nothing else on a scene whose script never moves the ladder. */
      this._applyObjectLive(rt);
      this._applyFloorWave(rt);
      this._applyObjectParked(rt);
      this._applyObjectModels(rt);
      this._applyObjectTints(rt);
      this._applyGroundWave(rt);

      /* A camera re-centre this frame may have re-planned the windowed
       * static-object list. */
      this._syncStaticWindow(rt);

      /* Retail's visible-tile crop may have moved with the camera. */
      this._syncViewWindow(rt);
      this._syncFieldLight(rt);
      this._syncPlacementCull(rt);

      /* A script may have re-bound an NPC's mesh this frame. */
      this._rebindLiveNpcModels(rt);

      /* The per-frame READ of the engine's live pose + NPC transforms runs the
       * WASM engine too, so a trap here poisons the instance exactly like the
       * tick does - and, being outside the tick's guard, would otherwise escape
       * uncaught and freeze the loop without ever reaching recovery. Guard the
       * whole draw-build so any engine trap routes through `onError`. */
      try {
      /* Battle 3D scene: while a random encounter owns the world, the battle
       * layer (backdrop dome drawn twice, ground grid, monster + party
       * battle forms under the shared phase-scripted retail camera) replaces
       * the field draw list - the browser twin of the native redraw's
       * battle branch. `_battleFrame` returns false outside battle (and
       * restores the field VRAM texture on the exit edge), handing the
       * frame back to the field path in the `else`. The text HUD overlay
       * further below runs either way, on top. */
      /* Occlusion-fade focus is per-frame state: drop it before whichever
       * mode draws, and let the field branch below re-stage it. Battle and
       * VR first-person never fade (battle frames its own subjects; in
       * first-person the eye IS the player, nothing can sit between). */
      /* An encounter's load window under retail's pacing: the display holds the
       * field's last frame until the transition's style has drawn. Nothing is
       * drawn, so the canvas keeps what it last showed. A VR session draws
       * every frame. */
      const introPicture = (presenting && typeof rt.play_intro_picture === 'function')
        ? rt.play_intro_picture() : 0;
      introHeld = introPicture === 2 && !!this._introKept;
      introKeep = introPicture === 1 || (introPicture === 2 && !this._introKept);
      if (introPicture === 0 && !(typeof rt.play_intro_wants_capture === 'function'
          && rt.play_intro_wants_capture())) {
        this._introKept = null;
      }
      if (introHeld) { skipDraw = true; this._pictureHeld = true; }
      /* The pause menu and the shop family paint the overlay canvas black
       * from edge to edge: the scene under it is not drawn, as on the native
       * window. A screenshot reads the scene's canvas too, so that frame
       * draws. */
      if (presenting && this.menuOverlay && !this._shotPending
          && typeof rt.play_screen_covers_scene === 'function' && rt.play_screen_covers_scene()) {
        /* A frame with screen primitives over its text layer composes in the
         * scene's canvas (`_drawScreenPrimsOver`) and draws whole. */
        this._screenStaged = false;
        const sp = this._stageScreenPrims(rt);
        skipDraw = !sp || sp.split === sp.total;
      }
      this.renderer.clearOcclusionFocus();
      /* The renderer's sticky per-frame state, staged ahead of EVERY draw
       * branch (see `_stageFrameState`). */
      this._stageFrameState(rt);
      /* The frame's screen-primitive backdrops draw inside the 3D pass,
       * after its clear and before its first draw (`preSceneHook`). */
      this._screenStaged = false;
      this.renderer.preSceneHook = skipDraw ? null : () => this._drawScreenPrimsBackdrop(rt);
      /* Its scene-sorted ones (the actors' drop shadows) draw inside the 3D
       * pass's blend pass, each at its key (`sortedOverlayHook`). */
      this.renderer.sortedOverlayHook = skipDraw ? null : () => this._screenSortedOverlays(rt);
      /* The scene clear colour too: the engine's `World::frame_clear_rgb`
       * already answers black for the four minigame modes (the native
       * window clears every venue to it), but the page applied it only on
       * the field and battle branches, so a minigame drawn through the
       * renderer's own clear (the Baka title card, before its arena is in
       * shot) kept the walked-in scene's colour - town01's brown. */
      this._applySceneClear(rt);
      /* The volumetric ground fog draws over the field and battle frames
       * only - never over a minigame venue, which owns its own VRAM and
       * camera. Raised by the two branches below after their scene draw. */
      this._fogFrameOk = false;
      /* Bloom covers every 3D frame the native renderer draws as a scene
       * target - field, battle and the minigame venues alike (its
       * `bloom_scene_target` asks no mode). It used to ride the fog's
       * field-and-battle flag, so a venue never bloomed on this page. */
      this._venueFrame = false;
      /* Temporal AA: the scene pass (renderAssembled) raises its packet
       * when it draws; a frame that draws none (a menu, the title) leaves
       * it null and the history starts over. */
      if (this.renderer) this.renderer.lastTaa = null;
      /* The expansion editor's volumes (play-view-editor-overlay.js) go
       * over field frames only; the field branch raises this. */
      this._editorFrame = false;
      this._fieldFrame = false;
      if (window.LegaiaPlayMinigames && window.LegaiaPlayMinigames.frame(rt, this, skipDraw)) {
        this._venueFrame = true;
        /* An in-world minigame (casino slots, Muscle Dome, Baka Fighter,
         * dance hall) owns the 3D frame; HUD/overlay below still run. Runs
         * before the battle branch: it also handles the VRAM restore on
         * exit and the fishing prize-exchange affordance. */
      } else if (this._battleFrame(rt, skipDraw)) {
        /* Battle owns the 3D frame; FPS/HUD/overlay below still run. */
      } else {
      this._fieldFrame = true;
      /* Live VRAM effects - water CLUT-walk shimmer, jou's ambient palette
       * cyclers + lightning, scripted CLUT fx. The engine mutated the scene
       * VRAM during the ticks above; re-upload the texture only when texels
       * really changed (the take call clears the engine-side flag). Guarded
       * so a cached wasm bundle predating the export still runs statically. */
      if (typeof rt.field_vram_take_dirty === 'function' && rt.field_vram_take_dirty()) {
        /* Only the rows a write touched since the last re-upload, where the
         * texture still holds that upload; else the whole image, as a view
         * of the engine's own where the bundle has one (no megabyte copied
         * onto the JS heap per CLUT step). */
        const rows = typeof rt.field_vram_take_rows === 'function' ? rt.field_vram_take_rows() : null;
        const some = rows && rows.length === 2;
        if (!(rows && this.renderer.uploadVramRows && this.renderer.uploadVramRows(
          some ? rt.field_vram_rows_view(rows[0], rows[1]) : new Uint8Array(0), some ? rows[0] : 0, 'field'))) {
          this.renderer.uploadVram(typeof rt.field_vram_view === 'function'
            ? rt.field_vram_view() : rt.field_vram_bytes(), 'field');
        }
      }
      /* VDF vertex morphs: env-pack meshes whose morph deltas moved this
       * tick (retail-armed ambient parts + the scene-entry pulse) get just
       * their positions re-uploaded - env mesh id == pack slot here. */
      if (typeof rt.field_morph_slots === 'function') {
        const morphSlots = rt.field_morph_slots();
        const settles = !skipDraw && !this.psxRender && typeof rt.field_morph_reach === 'function';
        for (let i = 0; i < morphSlots.length; i++) {
          if (settles) {
            if (!this._morphHeld.has(morphSlots[i])) this._morphHeld.set(morphSlots[i], false);
          } else {
            this._morphNow(rt, morphSlots[i]);
          }
        }
        if (!settles) this._flushMorphHeld(rt);
      }
      /* A placed object whose own morph lanes part from its slot's shared
       * morph draws a mesh of its own (retail stages each actor's lanes onto
       * its own draw): jou's two flesh mounds by the save statue share one
       * slot on envelopes of different rates. */
      if (typeof rt.field_object_morph_draws === 'function') {
        const objMorph = rt.field_object_morph_draws();
        if (objMorph.length) this._applyObjectMorphs(rt, objMorph);
      }
      /* A placed object the op-`43 07` deformation is breaking up (Rugi's
       * warp pads) draws its shards instead of its mesh. */
      if (typeof rt.field_object_shatter_draws === 'function') {
        const shards = rt.field_object_shatter_draws();
        if (shards.length || this._objShards) this._applyObjectShards(rt, shards);
      }
      const pt = rt.player_transform();
      let draws;
      /* In VR first-person there is no third-person lens: the eye IS the
       * player, so nothing can "sit between" them - the fade stays off. */
      const fpLive = this._vrFp && this.vr && this.vr.isActive();
      /* Camera-occlusion fade (see-through walls): the engine's
       * `play_occlusion_fade` runs the whole frame - the shared arming
       * kernel (`field_occlusion::host_fade_armed`) over this page's terms,
       * the 5-point visibility gate against the eye (retail Y-down, so the
       * draw-frame `_eye()` Y negates on the way in) and the `FadeRamp`
       * the native window steps. It answers `[strength, centre, feet]`
       * when a focus is to be staged. The centre is the point the gate
       * tested (`field_occlusion::player_body_centre`); the feet anchor the
       * feet-line rule. A bundle predating the export draws no fade. */
      /* The screen term is the page's own screens only - it has none left;
       * the pause menu, a shop / inn / exchange and the naming prompt are
       * engine state the export folds in itself. A throw here is logged
       * once: this `try` once swallowed a ReferenceError every frame, and
       * the fade silently never staged. */
      if (typeof rt.play_occlusion_fade === 'function') {
        let f = null;
        try {
          const eye = this._eye();
          f = rt.play_occlusion_fade(eye[0], -eye[1], eye[2], !!this.occlusionFade,
            !!(fpLive || this.debugCamera), false);
        } catch (e) {
          f = null;
          if (!this._occlWarned) { this._occlWarned = true; console.warn('occlusion fade', e); }
        }
        const staged = !!(f && f.length >= 7);
        if (staged) {
          this.renderer.setOcclusionFocus([f[1], f[2], f[3]], f[0], [f[4], f[5], f[6]]);
        }
        this._syncOcclusionDraws(rt, staged);
      }
      /* Every body the scene loads draws every frame, as natively: no
       * per-body occlusion cull (docs/subsystems/renderer.md). */
      draws = this.staticDraws.filter(d => !d.hidden);

      /* Player: the engine's live posed vertices + its world transform. The
       * world frame is retail's (+Y down), so the draw negates Y the way every
       * placement does. The mesh's rest pose faces -Z while the engine's heading
       * has 0 = travelling +Z, hence the half-turn. */
      /* The scene may hide the lead outright (`play_player_drawn`: the
       * opening prologue's vignette shots have none), the native actor
       * pass's skip. */
      const leadDrawn = !this.editorNoPlayer
        && (typeof rt.play_player_drawn !== 'function' || rt.play_player_drawn());
      /* A field prop hunt's hider is drawn as its prop instead of the lead
       * (`play_net_self_disguise`, the env-pack slot's mesh). */
      const selfProp = typeof rt.play_net_self_disguise === 'function'
        ? rt.play_net_self_disguise() : -1;
      if (selfProp >= 0 && this._ensureEnvMesh) {
        const meshId = this._ensureEnvMesh(selfProp);
        if (meshId >= 0) {
          draws.push({ meshId, x: pt[0], y: -pt[1], z: pt[2],
            rotY: -(pt[3] + 2048) * A2R, scale: 1.0, noOccl: true });
        }
      }
      if (this.player && leadDrawn && selfProp < 0) {
        /* PSX mode: the corners where the GTE puts them, world space
         * (`player_exact_positions`, the native window's placed player);
         * empty = the f32 pose. */
        const exactOn = this.psxRender && !window.__psxFloatActors
          && typeof rt.player_exact_positions === 'function';
        /* The placement's stamp: while it holds, the mesh keeps the corners
         * it was sent under it, and nothing is placed or sent again. */
        const stamp = exactOn && typeof rt.player_exact_stamp === 'function'
          ? rt.player_exact_stamp() : 0;
        const key = stamp ? 'p' + stamp : null;
        let placed;
        if (key && this.renderer.sceneMeshPositionsKey(PLAYER_MESH_ID) === key) {
          this.renderer.keepSceneMeshPositions(PLAYER_MESH_ID);
          placed = true;
        } else {
          const exact = exactOn ? rt.player_exact_positions() : null;
          placed = !!(exact && exact.length);
          if (placed) {
            this.renderer.updateSceneMeshPositions(PLAYER_MESH_ID, exact, key);
          } else {
            /* The f32 pose's stamp, the same rule on the posed vertices. */
            const ms = typeof rt.player_mesh_stamp === 'function' ? rt.player_mesh_stamp() : 0;
            const mkey = ms ? 'm' + ms : null;
            if (mkey && this.renderer.sceneMeshPositionsKey(PLAYER_MESH_ID) === mkey) {
              this.renderer.keepSceneMeshPositions(PLAYER_MESH_ID);
            } else {
              const posed = rt.player_mesh_positions();
              if (posed.length) this.renderer.updateSceneMeshPositions(PLAYER_MESH_ID, posed, mkey);
            }
          }
        }
        const playerDraw = {
          meshId: PLAYER_MESH_ID,
          x: pt[0], y: -pt[1], z: pt[2],
          rotY: -(pt[3] + 2048) * A2R,
          scale: 1.0,
          /* Actor draw: the occlusion fade must never dissolve the player. */
          noOccl: true,
          /* The player's object-effect clip (`CC F8 C2`, play_effect_clip). */
          effectPlayer: true,
        };
        /* The player's op `4C 81` draw tint (a cutscene's fade to black, a
         * red flash) as a constant per-draw cue - the native window's
         * `player_tint_cue`. Empty while untinted. */
        /* The player's `+0x24` / `+0x28` tilt (`CC F8 43` / `44`), lanes 4
         * and 5 of `player_transform`: a tilted player takes the whole
         * `Rx * Ry * Rz` model, the tilted-NPC path (`field-actors.js`) and
         * the native player matrix. A bundle predating the lanes has none. */
        const ppitch = pt.length >= 6 ? pt[4] : 0, proll = pt.length >= 6 ? pt[5] : 0;
        if (ppitch || proll) {
          playerDraw.rotX = ppitch * A2R;
          playerDraw.rotZ = proll * A2R;
          playerDraw.model = placementModelEuler(
            playerDraw.x, playerDraw.y, playerDraw.z,
            playerDraw.rotX, (pt[3] + 2048) * A2R, playerDraw.rotZ, playerDraw.scale);
        }
        const ptint = typeof rt.play_player_tint === 'function' ? rt.play_player_tint() : null;
        if (ptint && ptint.length === 4 && ptint[3] > 0) {
          playerDraw.cue = { far: [ptint[0], ptint[1], ptint[2]], nearZ: -1, farZ: 0, maxIr0: ptint[3] };
        }
        /* Placed corners are world space: the model is the frame flip alone. */
        if (placed) playerDraw.model = placementModelEuler(0, 0, 0, 0, 0, 0, 1);
        draws.push(playerDraw);
      }
      /* The overworld's object draws - landmarks, decoration cells, posed
       * props and the leader, everything above but the ground - go through
       * retail's PROT 0901 leaves, which cull by winding
       * (`play_world_map_object_nclip`, the native world-map draw marks'
       * `camera_frame::world_map_object_nclip`). The static draws persist
       * across frames, so a word this sets is taken back off them. */
      const wmNclip = typeof rt.play_world_map_object_nclip === 'function'
        ? rt.play_world_map_object_nclip() : 0;
      {
        for (const d of draws) {
          if (wmNclip) {
            if (d.nclip === undefined || d.wmNclip) { d.nclip = wmNclip; d.wmNclip = true; }
          } else if (d.wmNclip) {
            delete d.nclip;
            delete d.wmNclip;
          }
        }
      }

      /* Netplay: the other players walking this scene, each a copy of the
       * lead's rig posed at the avatar's reported clip frame
       * (`play_net_avatars` / `play_net_avatar_positions`, the native
       * window's remote-avatar draws). Mesh ids PLAYER_MESH_ID+1..+16. A
       * field prop hunt's hider (lane 4, an env-pack slot) draws as that
       * slot's mesh instead. */
      if (this.player && typeof rt.play_net_avatars === 'function') {
        const av = rt.play_net_avatars();
        const S = 5;
        if (!this.netAvatarMeshes) this.netAvatarMeshes = new Set();
        for (let i = 0; i * S < av.length && i < 16; i++) {
          const slot = av[i * S + 4];
          if (slot >= 0 && this._ensureEnvMesh) {
            const meshId = this._ensureEnvMesh(slot);
            if (meshId >= 0) {
              draws.push({ meshId, x: av[i * S], y: -av[i * S + 1], z: av[i * S + 2],
                rotY: -(av[i * S + 3] + 2048) * A2R, scale: 1.0, noOccl: true });
            }
            continue;
          }
          const id = PLAYER_MESH_ID + 1 + i;
          const posed = rt.play_net_avatar_positions(i);
          if (!posed.length) continue;
          if (!this.netAvatarMeshes.has(id)) {
            const flat = rt.player_mesh_flat_rgba();
            this.renderer.uploadSceneMesh(id, posed, rt.player_mesh_uvs(),
              rt.player_mesh_cba_tsb(), rt.player_mesh_indices(), flat.length ? flat : null);
            this.netAvatarMeshes.add(id);
          } else {
            this.renderer.updateSceneMeshPositions(id, posed);
          }
          draws.push({
            meshId: id,
            x: av[i * S], y: -av[i * S + 1], z: av[i * S + 2],
            rotY: -(av[i * S + 3] + 2048) * A2R,
            scale: 1.0,
            noOccl: true,
          });
        }
      }

      /* Animated environment props: advance each to the engine's live prop-bank
       * cursor. The windmill's sails spin continuously; a house door swings on
       * contact. A prop resting on frame 0 is left as its uploaded rest pose,
       * and one whose cursor has moved is re-posed - only when the frame
       * actually changed, not once per rendered frame. */
      /* PSX mode poses every prop, resting or not, where the GTE puts its
       * corners (`field_prop_exact_positions`, the native window's PSX-mode
       * prop re-pose through the one `ActorGtePlace`): raw world space, drawn
       * through the frame flip alone (`psxPlaced`). The placement's stamp
       * keeps the corners while camera, model and pose hold. An empty answer
       * (no field camera, a scaled prop) poses the prop as below. */
      const exactProps = this.psxRender && !window.__psxFloatActors
        && typeof rt.field_prop_exact_positions === 'function';
      if ((advance || exactProps) && this.animProps.length) {
        /* The animated props' keys alone (`field_placement_frames_at`, in
         * animProps order), not every placement's; a cached WASM without it
         * takes the whole list. */
        let at = null, pf = null;
        if (typeof rt.field_placement_frames_at === 'function') {
          let ix = this._animPropIdx;
          if (!ix || ix.props !== this.animProps || ix.n !== this.animProps.length) {
            ix = this._animPropIdx = {
              props: this.animProps, n: this.animProps.length,
              idx: Uint32Array.from(this.animProps, (p) => p.i),
            };
          }
          at = rt.field_placement_frames_at(ix.idx);
        } else {
          pf = rt.field_placement_frames();
        }
        for (let k = 0; k < this.animProps.length; k++) {
          const p = this.animProps[k];
          const f = at ? (k < at.length ? at[k] : -1) : (p.i < pf.length) ? pf[p.i] : -1;
          if (exactProps && f >= 0) {
            const stamp = rt.field_prop_exact_stamp(p.i, p.slot, p.anim, f);
            const key = stamp ? 'x' + stamp : null;
            let placed = !!key && this.renderer.sceneMeshPositionsKey(p.meshId) === key;
            if (placed) {
              this.renderer.keepSceneMeshPositions(p.meshId);
            } else if (key) {
              const ex = rt.field_prop_exact_positions(p.i, p.slot, p.anim, f);
              placed = ex.length > 0;
              if (placed) this.renderer.updateSceneMeshPositions(p.meshId, ex, key);
            }
            if (placed) {
              if (p.draw) p.draw.psxPlaced = true;
              if (p.lit && p.litFrame !== f && typeof rt.field_mesh_posed_frame_lit_rgba === 'function') {
                const flat = rt.field_mesh_posed_frame_lit_rgba(p.slot, p.anim, f, p.lit.rx, p.lit.ry, p.lit.rz);
                if (flat.length) this.renderer.updateSceneMeshFlat(p.meshId, flat);
                p.litFrame = f;
              }
              /* Back on the f32 pose, the prop is re-posed whatever its frame. */
              p.lastFrame = -1;
              continue;
            }
          }
          if (p.draw && p.draw.psxPlaced) p.draw.psxPlaced = false;
          if (!advance || f < 0 || f === p.lastFrame) continue;
          const posed = rt.field_mesh_posed_frame_positions(p.slot, p.anim, f);
          if (posed.length) {
            this.renderer.updateSceneMeshPositions(p.meshId, posed);
            /* A prop with light-source rows re-shades at the pose: the lit
             * rows' normals turn with the bones (a house door's swing). */
            if (p.lit && typeof rt.field_mesh_posed_frame_lit_rgba === 'function') {
              const flat = rt.field_mesh_posed_frame_lit_rgba(p.slot, p.anim, f, p.lit.rx, p.lit.ry, p.lit.rz);
              if (flat.length) this.renderer.updateSceneMeshFlat(p.meshId, flat);
              p.litFrame = f;
            }
            p.lastFrame = f;
          }
        }
      }

      /* NPCs: show each clip's CURRENT engine frame and draw at the world's
       * live position. The playhead lives in the engine and advances one step
       * per SIM tick (`tick_frame` -> `drive_npc_clips`), so clip cadence is
       * the retail 60 Hz-tick rate however fast the display refreshes - the
       * native window's sim-tick anim contract. The pose only rebuilds when
       * the engine's frame (or the clip itself, via an ANIMATE cue re-target -
       * the `generation` bump) actually changed. Falls back to the wall-clock
       * animator against a cached WASM without the clip-state API. */
      /* Tile board (field-VM op 0x49), synced BEFORE the NPC loop because
       * that loop consults `tileActorSlots` to skip board-owned actors -
       * syncing after it would leave the exclusion set one frame stale, which
       * is exactly one frame of ghosted tiles per board install. */
      if (typeof rt.play_tile_actor_slots === 'function') this._syncTileBoard(rt);
      /* The actor layer through the shared draw path (js/field-actors.js):
       * each clip's CURRENT engine frame (the playhead advances one step per
       * SIM tick in `tick_frame`, so clip cadence is the retail rate however
       * fast the display refreshes), op-0x4B morphs, the world's live
       * position / heading / tilt, the off-map hide skip. Board-owned actors
       * draw once per board cell through the tile pass below - drawing them
       * here too ghosts a tile at whichever cell the refresh touched last
       * (the native redraw skips the same slots, `is_tile_actor_slot`). */
      if (!this._actorApi) this._actorApi = window.LegaiaFieldActors.api(rt, 'play_npc_');
      window.LegaiaFieldActors.frame(this.renderer, this._actorApi, this.npcs, draws, {
        advance,
        skipSlot: (slot) => this.tileActorSlots.has(slot),
        /* Retail's actor cull under the visible-tile crop - the native NPC
         * pass's `npc_actor_visible` gate. */
        culled: typeof rt.play_npc_culled === 'function'
          ? rt.play_npc_culled(this.debugCamera) : null,
        /* Actor draw: exempt from the occlusion fade, like the player. The
         * overworld's placed actors go through the PROT 0901 leaves as the
         * leader does. */
        extra: wmNclip ? { noOccl: true, nclip: wmNclip } : { noOccl: true },
        /* Settled in `_settleDraws`, which a VR session's own draws and PSX
         * mode's vertex stage go without. */
        deferPose: !skipDraw && !this.psxRender,
        /* PSX mode places each body where the GTE puts it
         * (`play_npc_exact_positions`); `window.__psxFloatActors = true`
         * keeps the f32 pose, the native `LEGAIA_DIAG_FLOAT_ACTORS` probe. */
        exact: !!this.psxRender && !window.__psxFloatActors,
      });
      if (typeof rt.play_field_clones_live === 'function' && rt.play_field_clones_live()) {
        if (!this._cloneMeshes) this._cloneMeshes = new Map();
        window.LegaiaFieldActors.clones(this.renderer, rt, this._actorApi, CLONE_MESH_BASE,
          this._cloneMeshes, draws, {
            debugCamera: !!this.debugCamera,
            extra: { noOccl: true },
            exact: !!this.psxRender && !window.__psxFloatActors,
          });
      }

      /* Tile board (field-VM op 0x49). A board is installed at RUNTIME by the
       * scene's script, not at scene load, so the upload is checked here per
       * frame rather than in `_rebuild` - the native window's redraw pass does
       * the same. Without this the page ran the walk state machine against a
       * board it never drew: the wall cells still blocked, so the player
       * walked into nothing and stopped.
       *
       * A cell whose mesh never uploaded is SKIPPED, not drawn at the origin
       * (the native `drained_spawn_slots` gate); the generic actor loop skips
       * board-owned slots entirely, because a tile actor's own transform only
       * carries the last repositioned cell. */
      if (typeof rt.play_tile_board_transforms === 'function') {
        /* Stride 5: slot, x, y, z, scale (TILE_DRAW_STRIDE in
         * play_tile_board.rs) - the board fade scales each tile. */
        const tb = rt.play_tile_board_transforms();
        for (let i = 0; i + 4 < tb.length; i += 5) {
          const slot = tb[i] | 0;
          if (this.tileMeshSlots.indexOf(slot) < 0) continue;
          draws.push({
            meshId: TILE_MESH_BASE + slot,
            x: tb[i + 1], y: -tb[i + 2], z: tb[i + 3],
            rotY: 0, scale: tb[i + 4],
            /* A tile actor: an actor draw, as natively (after the
             * watermark) - no occlusion fade, no ambient occlusion. */
            noOccl: true,
          });
        }
      }

      /* This frame's camera. The engine resolves WHICH camera owns the frame
       * and what its retail GTE inputs are (`camera_view::resolve_field_camera`
       * - follow / op-0x45 cutscene shot / overworld walk / world-map
       * top-view), and hands back the matrix; the page uploads it. The page
       * used to run its own orbit projection here and re-map the cutscene
       * params onto it, which is a second camera model beside the engine's. */
      this._stageEngineCamera(pt);
      this._applyTerrainFacing(this.rt);
      /* The frame's camera in the GTE's words (`play_render_gte_camera`,
       * after the view above recorded the frame's field view): under PSX
       * mode each draw's clip matrix is rebuilt with the whole registers
       * retail loads for it (`play_gte_draw_matrix`), as the native
       * renderer stages its per-draw mvp (`active_gte_camera`).
       * `--page-init "window.__psxGteCamera=false"` keeps the f32 matrices,
       * for a comparison. */
      if (this.renderer.setGteCamera && window.__psxGteCamera !== false) {
        let words = null;
        if (typeof rt.play_render_gte_camera === 'function' && typeof rt.play_gte_draw_matrix === 'function') {
          try { words = rt.play_render_gte_camera(!this.debugCamera); } catch (_) { words = null; }
        }
        const on = !!(words && words.length === 8);
        this.renderer.setGteCamera(on ? words : null, on ? (mvp, cell) => rt.play_gte_draw_matrix(mvp, cell) : null);
        /* An overworld decoration's cue off its cell's registers
         * (`play_decoration_cue_ir0`), the native window's PSX-mode `deco_cue`. */
        this.renderer.decoCueExact = on && typeof rt.play_decoration_cue_ir0 === 'function'
          ? (mvp, flagged) => rt.play_decoration_cue_ir0(mvp, flagged) : null;
      }

      /* This frame's field view-projection, built exactly as the renderer
       * will build it (`buildWorldOrbitVp`, or the VR/battle override). Two
       * consumers below need it before the draw: the field FX billboards
       * (camera-facing quads need the camera basis) and the field party
       * HUD's projected player Y. */
      let fieldVp = null;
      try {
        const c = this.renderer.canvas;
        fieldVp = buildWorldOrbitVp(c.width, Math.max(c.height, 1), this._ext, this.cam);
      } catch (e) { fieldVp = null; }

      /* Retail's placed-object near reject (FUN_8001ADA4's draw-kind 5
       * arm): a placed object whose origin sits within 160 units of the eye,
       * or behind it, is not drawn at all - retail has no near-plane clip, so
       * the port would otherwise paint the inside of a prop the camera stands
       * in (nilboa's mist shell). Judged by the engine's
       * `field_env::placed_origin_near_culled` kernel, the one the native
       * window asks, and only under the engine's retail camera. */
      if (fieldVp && this.cam.vp && !this.debugCamera
          && typeof rt.field_placed_near_culled === 'function') {
        const m = fieldVp;
        draws = draws.filter(d => d.placeIdx === undefined
          || !rt.field_placed_near_culled(m[3] * d.x + m[7] * d.y + m[11] * d.z + m[15], d.placeIdx));
      }

      draws = this._pushGroundSheets(rt, draws, fieldVp);
      draws = this._pushBackdropSides(rt, draws, fieldVp);
      draws = this._pushSkyBacking(rt, draws, fieldVp);

      /* Field party-status HUD: retail's decision kernel compares the
       * lead's PROJECTED screen Y against a band (the native window's
       * `field_hud_projected_player_y`). Project the same point the native
       * pass projects - the actor origin raised 128 units - through this
       * frame's VP into 240-line stage space, and hand it to the engine. */
      if (typeof rt.play_field_hud_project === 'function') {
        const c = this.renderer.canvas;
        try { rt.play_field_hud_project(c.width, Math.max(c.height, 1)); } catch (_) {}
      } else if (fieldVp && typeof rt.set_field_player_screen_y === 'function') {
        /* Cached-bundle fallback only. The live path is the export above:
         * retail's band test reads the FOLLOW camera, and projecting through
         * this frame's draw VP put it under the cutscene shot instead. */
        const px = pt[0], py = -(pt[1] - 128), pz = pt[2];
        const m = fieldVp;
        const cy = m[1] * px + m[5] * py + m[9] * pz + m[13];
        const cw = m[3] * px + m[7] * py + m[11] * pz + m[15];
        /* -2147483648 is the engine's NO_FIELD_PROJECTION sentinel. A plain
         * negative will not do: a lead projected above the top of the stage
         * has a negative stage Y and is a number the kernel compares. */
        rt.set_field_player_screen_y(cw > 0 ? Math.round((1 - cy / cw) * 120) : -2147483648);
      }

      /* Script-spawned actors (field-VM 0x4C 0xD8): the engine hands over
       * each slot that gained a TMD once; upload its rest pose and draw it
       * from the live actor transform every frame after. The native window
       * drains the same queue in its redraw pass. */
      if (typeof rt.play_take_dynamic_mesh_slots === 'function') {
        const fresh = rt.play_take_dynamic_mesh_slots();
        /* Morph-weight actors (the same opcode) re-stage every frame: the
         * engine's envelope ramps on every tick, so their blended mesh is
         * never the one already uploaded. The native window re-uploads the
         * same slots in its redraw pass. */
        let restage = fresh;
        const morphSlots = new Set();
        if (typeof rt.play_morph_weight_slots === 'function') {
          const morph = rt.play_morph_weight_slots();
          for (let i = 0; i < morph.length; i++) morphSlots.add(morph[i]);
          if (morph.length) restage = Array.from(new Set([...fresh, ...morph]));
        }
        for (let i = 0; i < restage.length; i++) {
          const slot = restage[i];
          try {
            if (!rt.play_dynamic_actor_mesh(slot)) continue;
            const pos = rt.play_dynamic_mesh_positions();
            const idx = rt.play_dynamic_mesh_indices();
            if (!pos.length || !idx.length) continue;
            const flat = rt.play_dynamic_mesh_flat_rgba();
            this.renderer.uploadSceneMesh(DYN_ACTOR_MESH_BASE + slot, pos,
              rt.play_dynamic_mesh_uvs(), rt.play_dynamic_mesh_cba_tsb(), idx,
              flat.length ? flat : null);
            /* Retail blends the resident model in place: the blend shows on
             * the environment's instances of it, and the actor draws nothing. */
            if (morphSlots.has(slot) && typeof rt.play_morph_env_slots === 'function') {
              const envSlots = rt.play_morph_env_slots(slot);
              for (let k = 0; k < envSlots.length; k++) {
                const meshId = this._ensureEnvMesh ? this._ensureEnvMesh(envSlots[k]) : -1;
                if (meshId >= 0) {
                  this.renderer.uploadSceneMesh(meshId, pos, rt.play_dynamic_mesh_uvs(),
                    rt.play_dynamic_mesh_cba_tsb(), idx, flat.length ? flat : null);
                  /* Not the authored rest a VDF morph's reach is measured from. */
                  const blended = this.renderer.sceneMeshes.get(meshId);
                  if (blended) blended.blendedRest = true;
                }
              }
              continue;
            }
            this._dynActors.add(slot);
          } catch (e) { /* a slot with no drawable mesh just stays unlisted */ }
        }
        if (this._dynActors.size) {
          const dt = rt.play_dynamic_actor_transforms();
          for (let o = 0; o + 5 < dt.length; o += 6) {
            const slot = dt[o] | 0;
            if (!this._dynActors.has(slot) || dt[o + 5] < 0.5) continue;
            if (this.tileActorSlots.has(slot)) continue;
            draws.push({
              meshId: DYN_ACTOR_MESH_BASE + slot,
              x: dt[o + 1], y: -dt[o + 2], z: dt[o + 3],
              rotY: -(dt[o + 4] + 2048) * A2R,
              scale: 1.0,
              noOccl: true,
            });
          }
        }
      }

      /* Field effects - the effect-pool billboards, `etmd` models, summon /
       * move-FX parts and the scene's own move-VM stager parts the native
       * redraw draws on every field frame. The engine builds the geometry
       * against this frame's VP (billboards face the camera that draws
       * them); scene-pack parts reuse the env meshes already uploaded. */
      if (fieldVp && typeof rt.play_field_fx_sync === 'function') {
        this._fieldFxDraws(rt, fieldVp, draws);
      }
      /* Every draw the frame holds takes its link word, the script-spawned
       * actors and the field effects above included: the native window
       * stages a word on every draw (`set_draw_order`, a missing entry the
       * corners' mean). Staged ahead of them, `rugi`'s landing tunnel (a
       * spawned actor's semi-transparent rings) tested per pixel against
       * NPCs drawn by link, and no field effect model took its far-corner
       * word. */
      this._stageFieldPrimOrder(rt, draws);
      this._stageCueWords(rt, draws);
      this._applyEffectClips(rt, draws);
      this._applySceneClear(rt);
      this._draws = draws;
      /* `skipDraw`: a VR session owns the framebuffer and re-issues this draw
       * once per eye with the XR view matrices. */
      if (!skipDraw) {
        this.renderer.settleHook = (placements, vp) => this._settleDraws(rt, placements, vp);
        this.renderer.renderAssembled(this._draws, this._ext, this.cam);
      }
      this._fogFrameOk = true;
      this._editorFrame = !skipDraw;
      }
      } catch (e) {
        this._onEngineTrap('engine draw', e);
        return;
      }

      /* Screen-space PSX primitives over the finished 3D frame: the
       * field-to-battle transition's five style bodies + backdrop + fade,
       * emitted by the shared `legaia_render_kernels::battle_intro` and ordered by
       * the shared `screen_prim` builder. Outside the try/catch above
       * only in the sense that it has its own: a shader link failure on some
       * driver must not take the whole play loop down with it. */
      /* Volumetric ground fog (the engine's `fog_volume` bank, an
       * enhancement - the native renderer's fog pass twin): over the
       * finished 3D frame, under the screen-prim layer and the HUD canvas. */
      if (!skipDraw && this._fogFrameOk) this._drawFogVolume(rt);
      /* Bloom (an enhancement, off by default - the native renderer's bloom
       * pass twin): over the fogged 3D frame, under the screen prims and HUD. */
      if (!skipDraw && (this._fogFrameOk || this._venueFrame) && this.bloom) this._drawBloom(rt);
      /* Temporal AA (an enhancement, off by default - the native renderer's
       * resolve twin): over the bloomed 3D frame, under the screen prims and
       * HUD, so the HUD never ghosts. */
      if (!skipDraw && (this._fogFrameOk || this._venueFrame) && this.renderer.lastTaa) {
        this._drawTaa();
      } else if (typeof rt.play_taa_idle === 'function') {
        rt.play_taa_idle();
      }
      /* An upscaled frame the resolve did not take (a pass that failed, a
       * frame that stopped short) still reaches the canvas, stretched. */
      if (this.renderer.taaTarget && this.renderer.taaTarget.live) this.renderer.taaTarget.endStretched();
      /* Spatial post-processing (anti-aliasing, sharpening, the colour grade
       * - an enhancement, off by default, the native renderer's post chain
       * twin): over the bloomed, temporally resolved 3D frame, under the
       * screen prims and HUD. */
      /* The field ripple (`FUN_801D7EA0`, the native renderer's row warp
       * twin): over the 3D frame, under the post chain, the screen prims
       * and the HUD. Drawn only while a scene script holds it up. */
      if (!skipDraw && this._fogFrameOk) this._drawFieldRipple(rt);
      if (!skipDraw && (this._fogFrameOk || this._venueFrame)) this._drawPostFx(rt);
      /* The expansion workbench preview's editor volumes, over the finished
       * field picture and under the screen prims (a no-op elsewhere). */
      if (this._editorFrame && this.editorOverlayOn) this._drawEditorOverlay();
      if (!skipDraw) this._drawPillarbox(rt);
      if (!skipDraw) this._drawScreenPrims(rt);
      /* The dome's hub screens, over the screen primitives and under the text
       * layer: the same pass over the hub's own VRAM. */
      if (!skipDraw && window.LegaiaPlayMinigames && window.LegaiaPlayMinigames.drawHub) {
        try {
          window.LegaiaPlayMinigames.drawHub(rt, this);
        } catch (e) {
          try { console.warn('play-minigames: hub draw failed', e); } catch (_) { /* no console */ }
        }
      }

      /* FPS + HUD, sampled twice a second. */
      this._fpsFrames++;
      const now = performance.now();
      if (now - this._fpsLast >= 500) {
        this.fps = Math.round(this._fpsFrames * 1000 / (now - this._fpsLast));
        this._fpsFrames = 0;
        this._fpsLast = now;
      }
      if (this.opts.onState) {
        try {
          const st = JSON.parse(rt.state_json());
          this._hudState = st;
          this.opts.onState(st, this.fps);
        } catch (e) { /* a malformed frame must not kill the loop */ }
      }

      /* The retail pause menu / dialog reading box overlay: engine-driven,
       * blitted onto the 2D overlay canvas over the GL view. A headset does
       * not show that canvas: its frame puts the same picture on a panel. */
      const vrShows = this._vrShows();
      if (vrShows) this._drawVrPanel(rt);
      else if (presenting && !introHeld) this._drawOverlay();
      /* ... and the screen primitives that cover it. */
      if (!introHeld) this._drawScreenPrimsOver(presenting);

      /* Field-to-battle transition capture: every intro style textures its
       * geometry with the field frame the player was just looking at, so on
       * the frame the emitter arms, read back the FINISHED frame - after the
       * 3D pass, the volumetric fog, both screen-prim lists (the fog-pool
       * particles, drop shadows, light pools, fades) - and land it. The
       * engine composes that frame without the transition's own layer
       * (`tick_battle_intro`), so what is read is the field as shown, every
       * enhancement included, the native window's capture target. Read
       * earlier, straight after the 3D pass, the capture dropped the fog
       * and every screen layer. readPixels hands rows bottom-up; the
       * engine's blit flips them. The VRAM texture re-uploads at once so
       * the next frame's strips sample the capture, not stale texels.
       * One-shot per transition; the curtain's per-frame intermediate
       * afterwards rides the ordinary field_vram_take_dirty re-upload.
       * The page declares the readback at the top of every frame.
       * Under retail's pacing the frame is an earlier one, kept as it was
       * drawn (`introKeep`, `World::intro_picture`). */
      const introWants = typeof rt.play_intro_wants_capture === 'function' &&
          rt.play_intro_wants_capture();
      if (introWants && presenting && this._introKept) {
        const k = this._introKept;
        try {
          rt.play_intro_land_capture(k.buf, k.w, k.h);
          this.renderer.uploadVram(rt.field_vram_bytes());
        } catch (e) { /* presentation-only; keep playing without the capture */ }
      } else if (!skipDraw && (introWants || introKeep)) {
        try {
          const gl = this.renderer.gl;
          /* The text layer is part of the frame the player sees - a
           * place-name banner still up when the fight starts shatters with
           * the field, as on the native window, whose capture target holds
           * it. Off the GL frame here (a frame with no `over` primitives
           * keeps it a DOM canvas), it goes in now, and the DOM copy hides
           * for this frame so it is not drawn twice; the next frame's
           * `_drawScreenPrimsOver` sets it back. */
          const ov = this.menuOverlay;
          if (!this._layersInGl && ov && !ov.hidden && ov.width > 0 && ov.height > 0
              && !this._screenPrimBroken) {
            if (!this._screenPrims) this._screenPrims = new ScreenPrimPass(this.renderer);
            this._screenPrims.drawLayer(ov);
            this._layersInGl = true;
            ov.style.visibility = 'hidden';
          }
          const cw = gl.drawingBufferWidth, ch = gl.drawingBufferHeight;
          const buf = new Uint8Array(cw * ch * 4);
          gl.readPixels(0, 0, cw, ch, gl.RGBA, gl.UNSIGNED_BYTE, buf);
          if (introKeep) this._introKept = { buf, w: cw, h: ch };
          if (introWants) {
            rt.play_intro_land_capture(buf, cw, ch);
            this.renderer.uploadVram(rt.field_vram_bytes());
          }
        } catch (e) { /* presentation-only; keep playing without the capture */ }
      }
      /* A field-VM `43 12` copy that reads the display framebuffer (the
       * ending vignettes' photo grab into VRAM (512, 0)) waits on the drawn
       * frame: read back the FINISHED frame - after the volumetric fog and
       * both screen-prim lists, as retail's copy reads what is displayed -
       * and land it; the next field-VRAM pass runs the copy and the
       * ordinary dirty re-upload carries it. The native window's twin is
       * its redraw's `framebuffer_grab_pending` block, which reads its
       * presented target. */
      if (!skipDraw && typeof rt.play_frame_grab_pending === 'function' &&
          rt.play_frame_grab_pending()) {
        try {
          /* Read the PSX display rect, not the canvas: the largest centred
           * 4:3 rect of the drawing buffer, which is the 320 x 240 screen the
           * engine projects onto. A canvas that is not 4:3 (fullscreen, a
           * resized window) would otherwise squash or widen the photo; read
           * this way both hosts land the same texels. */
          const gl = this.renderer.gl;
          const bw = gl.drawingBufferWidth, bh = gl.drawingBufferHeight;
          const cw = Math.min(bw, Math.floor(bh * 4 / 3));
          const ch = Math.min(bh, Math.floor(cw * 3 / 4));
          const x0 = Math.floor((bw - cw) / 2), y0 = Math.floor((bh - ch) / 2);
          const buf = new Uint8Array(cw * ch * 4);
          gl.readPixels(x0, y0, cw, ch, gl.RGBA, gl.UNSIGNED_BYTE, buf);
          rt.play_land_frame_grab(buf, cw, ch);
        } catch (e) { /* presentation-only */ }
      }
      /* `Print Screen` (`_runHotkey`): read this finished frame now, while
       * the GL drawing buffer still holds it. */
      if (!skipDraw && this._shotPending) {
        this._shotPending = false;
        this._savePlayerShot();
      }
    }

    /* The player's screenshot: the GL canvas and every visible layer stacked
     * on it (the menu overlay, a minigame's hub layer), at the GL canvas's
     * size, downloaded as `legaia-<scene>-<time>.png`. The native window
     * writes the same frame into the player's pictures folder
     * (`window::player_screenshot`). */
    _savePlayerShot() {
      const src = this.canvas;
      if (!src || !src.width || !src.height) return;
      const out = document.createElement('canvas');
      out.width = src.width; out.height = src.height;
      const ctx = out.getContext('2d');
      ctx.imageSmoothingEnabled = false;
      try {
        /* A multisampled canvas copied straight after its draws comes back
         * all black on a share of frames on a real GPU (ANGLE over an NVIDIA
         * driver: a fight with anti-aliasing on). A one-pixel read first
         * settles the frame, and the copy is the picture
         * (docs/tooling/host-drift/host-pair.md#black-copies-of-a-multisampled-canvas). */
        const gl = this.renderer && this.renderer.gl;
        if (gl) gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
        ctx.drawImage(src, 0, 0);
        /* The display filter's canvas is a presentation of this frame, not a
         * layer of it: a shot is the unfiltered frame, as on the window. */
        for (const c of src.parentNode ? src.parentNode.querySelectorAll('canvas') : []) {
          if (c !== src && !c.hidden && c.style.visibility !== 'hidden'
              && c.style.display !== 'none' && !c.dataset.displayFilter) {
            ctx.drawImage(c, 0, 0, out.width, out.height);
          }
        }
      } catch (e) { return; }
      const scene = String((this._hudState && this._hudState.scene) || '').replace(/[^A-Za-z0-9_]/g, '');
      const name = 'legaia-' + (scene ? scene + '-' : '') + Math.floor(Date.now() / 1000) + '.png';
      out.toBlob((blob) => {
        if (!blob) return;
        const a = document.createElement('a');
        a.href = URL.createObjectURL(blob);
        a.download = name;
        document.body.appendChild(a);
        a.click();
        a.remove();
        setTimeout(() => URL.revokeObjectURL(a.href), 10000);
        if (typeof window.__playShowNotice === 'function') window.__playShowNotice('Screenshot saved: ' + name);
      }, 'image/png');
    }

    /* The field draws' work that only a viewer needs, done or dropped now that
     * this frame's camera and lights are known (`renderer.settleHook`).
     *
     * An actor whose pose moved and that nothing can see stays out of the frame:
     * no pose, no upload, no normals and no draw. Its `lastFrame` has not moved,
     * so the first frame anything can see it poses it to its current frame. A
     * morph's mesh build waits the same way, and the slot stays held. Neither
     * mesh is read by anything but its draws in this file's frame, and the engine
     * keeps its own copies of what it tests against: nothing on a later frame
     * reads what this frame did not build. */
    /* Retail's field links each primitive in the ordering table rather than
     * testing depth (renderer-port.md, "The field sorts by each primitive's
     * link"). PSX mode only; the engine's words, as the native window's
     * `set_draw_order` marks. */
    /* Each placed object's and terrain cell's depth-cue word
     * (`field_placement_cue_words`, `field_terrain_cue_words`): the raised low
     * bit of the cue weight that `FUN_80043390` sets for a colour word with a
     * flag (`ori a2,a2,1` at `0x800433CC`), and the flag itself, which an
     * overworld decoration's own cue reads. The native window's
     * `DRAW_ORDER_CUE_RAISED` mark; the renderer reads both in PSX mode only
     * (`_placementCue`). */
    _stageCueWords(rt, draws) {
      if (!this.psxRender || typeof rt.field_placement_cue_words !== 'function') return;
      const placed = rt.field_placement_cue_words();
      const terrain = rt.field_terrain_cue_words();
      for (const d of draws) {
        let w = 0;
        if (d.placeIdx !== undefined) w = placed[d.placeIdx] | 0;
        else if (d.terrainIdx !== undefined) w = terrain[d.terrainIdx] | 0;
        d.cueRaised = (w & 1) !== 0;
        d.cueFlagged = (w & 2) !== 0;
      }
    }

    _stageFieldPrimOrder(rt, draws) {
      if (typeof rt.play_field_prim_order !== 'function'
          || !rt.play_field_prim_order()) return;
      /* An actor that links ten buckets nearer loses the primitives that
       * would link in front of the ordering table, in every mode
       * (prim_near_reject::NEAR_BASE_OTZ). */
      const placedOrder = rt.field_placement_draw_order();
      const nearSlots = typeof rt.play_npc_near_slots === 'function' ? rt.play_npc_near_slots() : [];
      const playerBase = typeof rt.play_player_near_buckets === 'function' && rt.play_player_near_buckets();
      for (const d of draws) {
        d.nearBase = d.placeIdx !== undefined ? (placedOrder[d.placeIdx] & 2) !== 0
          : d.npcSlot !== undefined ? nearSlots.includes(d.npcSlot)
            : !!d.effectPlayer && playerBase;
      }
      /* Under the PSX look the meshes link per primitive only where the
       * ground keeps retail's buckets (field_prim_link_order_under): a
       * swung, tilted or wheeled camera or F3 takes the dropped floor, and
       * its meshes depth-test per pixel as a clean frame's do. Guarded
       * against a cached WASM. */
      const linked = this.psxRender
        && (typeof rt.play_field_prim_order_at !== 'function'
          || rt.play_field_prim_order_at(!!this.debugCamera));
      /* A clean frame keeps per-pixel depth, but an actor carrying the
       * near-bucket bit (an NPC, or the player on a cell without object-grid
       * bit 0x1000) still tests depth ten buckets nearer per vertex
       * (DRAW_ORDER_NEAR_CLEAN, word 4): it paints over the placed object
       * it stands on or sits in, as the native window draws it. An unlinked
       * PSX frame marks the word with bit 16, which no link word carries, so
       * the shader reads it as that shift and not as a link. */
      if (!linked) {
        if (typeof rt.play_npc_near_slots !== 'function') return;
        const nearWord = this.psxRender ? 1 + 6 + 16 : 1 + 6;
        const near = rt.play_npc_near_slots();
        const playerNear = rt.play_player_near_buckets() ? nearWord : 0;
        for (const d of draws) {
          if (d.npcSlot !== undefined) d.meanDepth = near.includes(d.npcSlot) ? nearWord : 0;
          else if (d.effectPlayer) d.meanDepth = playerNear;
          else if (this.psxRender) d.meanDepth = 0;
        }
        return;
      }
      const terrain = rt.field_terrain_draw_order();
      const placed = rt.field_placement_draw_order();
      const npcs = rt.play_npc_near_slots();
      const playerNear = rt.play_player_near_buckets() ? 6 : 0;
      for (const d of draws) {
        let order = 0;
        if (d.placeIdx !== undefined) order = placed[d.placeIdx] | 0;
        else if (d.terrainIdx !== undefined) order = terrain[d.terrainIdx] | 0;
        else if (d.npcSlot !== undefined) order = npcs.includes(d.npcSlot) ? 6 : 0;
        else if (d.effectPlayer) order = playerNear;
        else if (d.fxOrder) order = d.fxOrder;
        d.meanDepth = 1 + order;
      }
      /* The field and the overworld draw each ordering-table entry in link
       * order (camera_frame::prim_link_entries): the lead first, then the
       * actor lists (placed objects, landmarks, NPCs), then the decoration
       * cells in the sweep's order (field_placement_link_ranks,
       * field_terrain_link_ranks, camera_frame::overworld_link_rank, the
       * native window's link_rank_marks), anything else with the effect
       * nodes. Guarded against a cached WASM. */
      if (typeof rt.field_placement_link_ranks !== 'function'
          || typeof rt.play_render_link_entries !== 'function'
          || !rt.play_render_link_entries()) return;
      /* The ranks are the field build's (its placements and where the
       * decorations start), so they are read once per scene build: the
       * build hands the frame a new staticDraws list. */
      let rc = this._linkRanks;
      if (!rc || rc.draws !== this.staticDraws) {
        rc = this._linkRanks = {
          draws: this.staticDraws,
          ranks: rt.field_placement_link_ranks(),
          terrain: (typeof rt.field_terrain_link_ranks === 'function')
            ? rt.field_terrain_link_ranks() : null,
        };
      }
      /* The lead's place in an entry on the frame last drawn, for its
       * drop-shadow cells (the native window's link_first_rank_place). */
      if (typeof rt.play_set_link_lead_place === 'function') {
        rt.play_set_link_lead_place(this.renderer.linkLeadPlace || 0);
      }
      if (typeof rt.play_set_link_npc_places === 'function' && this.renderer.linkNpcSlots) {
        rt.play_set_link_npc_places(this.renderer.linkNpcSlots, this.renderer.linkNpcPlaces);
      }
      const ranks = rc.ranks;
      const terrainRanks = rc.terrain;
      const EFFECT_RANK = 1 << 20;
      const ACTOR_RANK = 2 << 20;
      const npcRanked = typeof rt.play_npc_link_rank === 'function';
      for (const d of draws) {
        if (d.linkRank !== undefined) d.linkClass = d.linkRank;
        else if (d.placeIdx !== undefined) d.linkClass = ranks[d.placeIdx] | 0;
        else if (d.terrainIdx !== undefined && terrainRanks) {
          d.linkClass = terrainRanks[d.terrainIdx] | 0;
        } else if (d.npcSlot !== undefined) {
          /* A placement's place on the actor list: the spawn loop's order,
           * or the tail after a seat relinked it (field_npc_link_rank). */
          d.linkClass = npcRanked ? rt.play_npc_link_rank(d.npcSlot) : ACTOR_RANK;
        }
        else if (d.effectPlayer) d.linkClass = 0;
        else d.linkClass = EFFECT_RANK;
      }
    }

    /* A view wider than 4:3 runs open ground on past the sheet the map ends
     * it with, and the water that sheet ends at past the water's own edges
     * (`field_ground_sheet_copies`, engine-scene ground_sheet, the native
     * window's field passes): copies behind everything else on the frame. PSX mode keeps the authored map alone.
     * Guarded against a cached WASM. */
    _pushGroundSheets(rt, draws, vp) {
      if (!vp || this.psxRender || typeof rt.field_ground_sheet_copies !== 'function') return draws;
      const copies = rt.field_ground_sheet_copies(vp);
      if (!copies.length) return draws;
      const r = this.renderer, out = [];
      for (let k = 0; k + 9 <= copies.length; k += 9) {
        const n = copies[k];
        const d = this.staticDraws.find((t) => (n < 0 ? t.placeIdx === -1 - n : t.terrainIdx === n));
        if (n < 0 && d && (d.winHidden || d.parkHidden)) continue;
        const mesh = d && r.sceneMeshes.get(d.meshId);
        if (!mesh) continue;
        const model = Float32Array.from(r._placementModel(d, mesh));
        for (let c = 0; c < 16; c += 4) {
          /* The slope to a shore, Y-down in the kernel and Y-up here. */
          model[c + 1] -= model[c] * copies[k + 6] + model[c + 2] * copies[k + 7];
          model[c] *= copies[k + 2];
          model[c + 2] *= copies[k + 3];
        }
        model[12] += copies[k + 4];
        model[13] -= copies[k + 8];
        model[14] += copies[k + 5];
        out.push({
          meshId: d.meshId, model, nclip: copies[k + 1], farLayer: 0,
          x: model[12], y: model[13], z: model[14], cue: d.cue, occlSolid: true,
        });
      }
      return draws.concat(out);
    }

    /* A backdrop an actor carries (`edson`'s evening sky) runs on past its two
     * ends in a view wider than 4:3 (`field_backdrop_sides`, engine-scene
     * ground_sheet, the native window's actor pass), behind the frame. */
    _pushBackdropSides(rt, draws, vp) {
      if (!vp || this.psxRender || !(this.viewWiden > 1)
          || typeof rt.field_backdrop_sides !== 'function') return draws;
      const r = this.renderer, out = [];
      for (const rec of this.npcs) {
        if (rec.sidesOf !== rec.base) {
          rec.sidesOf = rec.base;
          rec.backdrop = rt.field_backdrop_sides(rec.base).length > 0;
        }
        if (!rec.backdrop) continue;
        const d = draws.find((t) => t.meshId === rec.meshId && t.npcSlot !== undefined);
        const mesh = d && r.sceneMeshes.get(d.meshId);
        if (!mesh) continue;
        const sides = rt.field_backdrop_sides(rec.base);
        const m = r._placementModel(d, mesh);
        for (let k = 0; k + 5 <= sides.length; k += 5) {
          const [nclip, sx, sz, x, z] = sides.subarray(k, k + 5);
          const model = Float32Array.from(m);
          for (let c = 0; c < 3; c++) {
            model[12 + c] += m[c] * x + m[8 + c] * z;
            model[c] *= sx;
            model[8 + c] *= sz;
          }
          out.push({
            meshId: d.meshId, model, nclip, farLayer: 0,
            x: model[12], y: model[13], z: model[14], cue: d.cue, noOccl: true,
          });
        }
      }
      return out.length ? draws.concat(out) : draws;
    }

    /* A view wider than 4:3 continues the scene's sky past its end
     * (`field_sky_backing`, render-kernels sky_fill, the native window's
     * field passes): copies behind everything else on the frame, each
     * in its own far layer in the engine's order. A dome whose foot the frame
     * sees stands on its mirror image (`field_sky_feet`). PSX mode keeps the authored
     * sky alone.
     * Guarded against a cached WASM. */
    _pushSkyBacking(rt, draws, vp) {
      if (!vp || this.psxRender || typeof rt.field_sky_backing !== 'function') return draws;
      let sky = this._skySlots;
      if (!sky || sky.draws !== this.staticDraws) {
        sky = this._skySlots = { draws: this.staticDraws, slots: new Set(rt.field_sky_slots()) };
      }
      if (!sky.slots.size) return draws;
      const out = [];
      const copy = (keep, ask) => {
        const skies = draws.filter((d) => keep(d) && sky.slots.has(d.meshId)
          && this.renderer.sceneMeshes.has(d.meshId));
        if (!skies.length) return;
        const models = new Float32Array(skies.length * 16);
        skies.forEach((d, i) => models.set(
          this.renderer._placementModel(d, this.renderer.sceneMeshes.get(d.meshId)), i * 16));
        const copies = ask(Uint32Array.from(skies, (d) => d.meshId), models);
        const COPY = 19; /* sky_fill::SKY_COPY_FLOATS */
        for (let k = 0; k + COPY <= copies.length; k += COPY) {
          const d = skies[copies[k]], model = copies.subarray(k + 3, k + COPY);
          out.push({
            meshId: d.meshId, model, nclip: copies[k + 2], farLayer: copies[k + 1],
            /* The scene's environment, as natively: the see-through fade never
             * opens it and it takes ambient occlusion like the dome it copies. */
            x: model[12], y: model[13], z: model[14], cue: d.cue, occlSolid: true,
          });
        }
      };
      copy((d) => d.placeIdx !== undefined, (s, m) => rt.field_sky_backing(s, m, vp));
      /* The feet of the domes, the terrain's too (sky_fill::sky_feet). */
      if (typeof rt.field_sky_feet === 'function') {
        copy((d) => d.placeIdx !== undefined || d.terrainIdx !== undefined,
          (s, m) => rt.field_sky_feet(s, m, vp));
      }
      return draws.concat(out);
    }

    _settleDraws(rt, placements, vp) {
      const r = this.renderer;
      let out = placements;
      for (let i = 0; i < placements.length; i++) {
        const p = placements[i];
        if (!p.pendingPose) {
          if (out !== placements) out.push(p);
          continue;
        }
        const pose = p.pendingPose;
        p.pendingPose = null;
        const scale = p.scale != null ? p.scale : 1;
        if (r.sphereUnseen(vp, p.x, p.y, p.z, (p.poseReach + 1) * Math.abs(scale))) {
          if (out === placements) out = placements.slice(0, i);
          continue;
        }
        pose();
        if (out !== placements) out.push(p);
      }
      if (this._morphHeld.size) this._settleMorphs(rt, out, vp);
      return out;
    }

    /* A held morph builds on the first frame one of its placements can be seen.
     * Until then every vertex lies within the reach of the last state uploaded
     * and the reach of the current one from the mesh the buffer holds, so a sphere
     * round that box bounds both the stale mesh and the true one, with room for
     * the coplanar resolve's nudges (half a unit per layer). */
    _settleMorphs(rt, placements, vp) {
      const r = this.renderer;
      const held = this._morphHeld;
      let byMesh = null;
      for (const slot of held.keys()) {
        let reach = rt.field_morph_reach(slot);
        /* The lanes are gone: the slot's state is its rest pose (retail
         * stages the rest vertices afresh on every draw), and the bound
         * covers the mesh the buffer may still hold. */
        if (reach < 0) reach = -1 - reach;
        const m = r.sceneMeshes.get(slot);
        if (m && m.aabb && !m.blendedRest) {
          if (!byMesh) {
            byMesh = new Map();
            for (const p of placements) {
              if (!held.has(p.meshId)) continue;
              if (!byMesh.has(p.meshId)) byMesh.set(p.meshId, []);
              byMesh.get(p.meshId).push(p);
            }
          }
          const b = m.aabb;
          const bound = b.radius + ((m.morphReach || 0) + reach) * Math.sqrt(3) + 16;
          const list = byMesh.get(slot) || [];
          let unseen = true;
          for (let i = 0; i < list.length && unseen; i++) {
            const mm = r._placementModel(list[i], m);
            const s = Math.hypot(mm[0], mm[1], mm[2]);
            unseen = r.sphereUnseen(vp,
              mm[0] * b.cx + mm[4] * b.cy + mm[8] * b.cz + mm[12],
              mm[1] * b.cx + mm[5] * b.cy + mm[9] * b.cz + mm[13],
              mm[2] * b.cx + mm[6] * b.cy + mm[10] * b.cz + mm[14], bound * s);
          }
          if (unseen) { held.set(slot, true); continue; }
        }
        this._morphBuild(rt, slot, reach);
        held.delete(slot);
      }
    }

    /* Re-stage the own-object morph meshes the engine names this frame
     * (`field_object_morph_draws`): an empty answer hands the draw back to
     * its slot's shared mesh. Each object's mesh is uploaded once, from the
     * slot's plain build, and then takes positions only. */
    _applyObjectMorphs(rt, idxs) {
      const OBJ_MORPH_MESH_BASE = 1600000;
      for (const d of this.staticDraws) {
        if (d.placeIdx === undefined || d.baseMeshId === undefined) continue;
        if (!idxs.includes(d.placeIdx)) continue;
        const pos = rt.field_object_morph_positions(d.placeIdx);
        if (!pos.length) {
          if (d.ownMorphId !== undefined) {
            d.ownMorphId = undefined;
            d.meshId = d.baseMeshId;
          }
          continue;
        }
        const id = OBJ_MORPH_MESH_BASE + d.placeIdx;
        if (!this._objMorphUploaded) this._objMorphUploaded = new Set();
        if (!this._objMorphUploaded.has(id)) {
          const models = rt.field_placement_models();
          const slots = rt.field_placement_slots();
          const slot = (d.placeIdx < models.length && models[d.placeIdx] >= 0)
            ? models[d.placeIdx] : slots[d.placeIdx];
          try { rt.field_mesh_posed(slot, 0); } catch (e) { continue; }
          const idx = rt.field_mesh_indices();
          if (!idx.length) continue;
          const flat = rt.field_mesh_flat_rgba();
          this.renderer.uploadSceneMesh(id, pos, rt.field_mesh_uvs(),
            rt.field_mesh_cba_tsb(), idx, flat.length ? flat : null);
          this._objMorphUploaded.add(id);
        } else {
          this.renderer.updateSceneMeshPositions(id, pos);
        }
        d.ownMorphId = id;
        d.meshId = id;
      }
    }

    /* Swap each named placement draw onto its de-indexed shard mesh
     * (`field_object_shatter`), and hand the draws that are whole again back
     * to theirs. Drawn both sides: the shatter renderer issues no NCLIP. */
    _applyObjectShards(rt, idxs) {
      const OBJ_SHARD_MESH_BASE = 1700000;
      const live = this._objShards || (this._objShards = new Map());
      for (const d of this.staticDraws) {
        if (d.placeIdx === undefined) continue;
        const held = d.shardOf;
        const sp = idxs.includes(d.placeIdx) ? rt.field_object_shatter(d.placeIdx) : [];
        if (!sp.length) {
          if (held) { d.meshId = held.meshId; d.nclip = held.nclip; d.shardOf = undefined; }
          continue;
        }
        let rec = live.get(d.placeIdx);
        if (!rec || rec.out.length !== sp.length) {
          /* `field_object_shatter` left the draw's mesh selected. */
          rec = window.LegaiaFieldActors.shardMesh(this.renderer,
            OBJ_SHARD_MESH_BASE + d.placeIdx, rt.field_mesh_indices(), rt.field_mesh_uvs(),
            rt.field_mesh_shard_cba_tsb(d.placeIdx), rt.field_mesh_flat_rgba(), []);
          live.set(d.placeIdx, rec);
        }
        this.renderer.updateSceneMeshPositions(rec.meshId, sp);
        if (!held) d.shardOf = { meshId: d.meshId, nclip: d.nclip };
        d.meshId = rec.meshId;
        d.nclip = 0;
      }
      if (!idxs.length) this._objShards = null;
    }

    _morphBuild(rt, slot, reach) {
      const pos = rt.field_morph_positions(slot);
      if (!pos.length) return;
      const m = this.renderer.sceneMeshes.get(slot);
      if (m) m.morphReach = reach;
      this.renderer.updateSceneMeshPositions(slot, pos);
    }

    /* A morph with no settling to wait for: the mesh now - the live state, or the rest pose once the lanes are gone. */
    _morphNow(rt, slot) {
      const reach = typeof rt.field_morph_reach === 'function' ? rt.field_morph_reach(slot) : 0;
      /* Negative: the lanes are gone and the build is the rest pose. */
      this._morphBuild(rt, slot, reach >= 0 ? reach : -1 - reach);
    }

    /* What was held back when the frame stopped settling (PSX mode came on, a VR
     * session began): draw it as it stands. */
    _flushMorphHeld(rt) {
      for (const slot of this._morphHeld.keys()) {
        const reach = rt.field_morph_reach(slot);
        this._morphBuild(rt, slot, reach >= 0 ? reach : -1 - reach);
      }
      this._morphHeld.clear();
    }

    /* One frame of the screen-space PSX primitive pass.
     *
     * The engine builds the whole draw list - the ordering-table sort and the
     * NDC vertex stream both come out of the shared
     * `legaia_render_kernels::screen_prim` builder, so this method has nothing to
     * order and nothing to project. It asks how many primitives the frame
     * carries, early-outs on none (every frame outside a transition), and
     * otherwise uploads three arrays and lets `ScreenPrimPass` draw the runs.
     *
     * Guarded against a cached WASM bundle predating the exports, and against
     * a driver that cannot link the pass: either way the page keeps playing
     * with the pass switched off for the session. */
    /* Upload this frame's screen primitives once and work out its three
     * spans: `[0, back)` the backdrops (drawn before the 3D scene), then
     * `[back, split)` the rest of the under list, `[split, total)` the over
     * list. Returns null when the frame carries none. */
    _stageScreenPrims(rt) {
      if (this._screenStaged) return this._screenSpans;
      this._screenStaged = true;
      this._screenSpans = null;
      if (this._screenPrimBroken) return null;
      if (typeof rt.play_screen_prim_count !== 'function') return null;
      let n = 0;
      try { n = rt.play_screen_prim_count() | 0; } catch (e) { return null; }
      if (n <= 0) return null;
      if (!this._screenPrims) this._screenPrims = new ScreenPrimPass(this.renderer);
      /* The answer's stamp: while it holds, the pass keeps what it uploaded
       * and the spans are the last frame's; nothing crosses again. */
      const stamp = typeof rt.play_screen_prim_stamp === 'function' ? rt.play_screen_prim_stamp() : 0;
      const psxNative = this._psxNativePrims();
      const kept = this._screenPrimKept;
      if (stamp && kept && kept.stamp === stamp && kept.pass === this._screenPrims
          && kept.psxNative === psxNative && this._screenPrims.cpuIdx) {
        this._screenPrims.psxNative = psxNative;
        this._screenPrims.scratchAt = this._screenPrims.cpuIdx.length;
        this._screenSpans = { back: kept.back, split: kept.split, total: kept.total, backDrawn: false,
          sorted: kept.sorted.map((o) => Object.assign({}, o)), sortedEnd: kept.sortedEnd, sortedDrawn: false };
        return this._screenSpans;
      }
      this._screenPrimKept = null;
      const runs = rt.play_screen_prim_runs();
      const total = (runs.length / 3) | 0;
      /* A cached WASM predating the split draws everything here, under
       * the text - the order this page had before it. */
      const split = (typeof rt.play_screen_prim_over_run_start === 'function')
        ? Math.min(rt.play_screen_prim_over_run_start() >>> 0, total) : total;
      const back = (typeof rt.play_screen_prim_backdrop_run_end === 'function')
        ? Math.min(rt.play_screen_prim_backdrop_run_end() >>> 0, split) : 0;
      this._screenPrims.psxNative = this._psxNativePrims();
      this._screenPrims.upload(
        this._psxScreenVertices(rt.play_screen_prim_vertex_bytes()),
        rt.play_screen_prim_indices(),
        runs,
        (typeof rt.play_fx_depth_affine === 'function') ? rt.play_fx_depth_affine() : null,
      );
      /* The scene-sorted primitives (`play_screen_prim_sorted`): seven
       * words each - key, run span, NDC box - staged right after the
       * backdrops. A cached WASM predating them has none. */
      const sorted = [];
      let sortedEnd = back;
      if (typeof rt.play_screen_prim_sorted === 'function') {
        const words = rt.play_screen_prim_sorted();
        for (let i = 0; i + 6 < words.length; i += 7) {
          const a = words[i + 1] >>> 0, b = words[i + 2] >>> 0;
          if (a < back || b > split || b <= a) continue;
          sorted.push({ key: words[i], a, b, rect: [words[i + 3], words[i + 4], words[i + 5], words[i + 6]] });
          if (b > sortedEnd) sortedEnd = b;
        }
      }
      this._screenSpans = { back, split, total, backDrawn: false, sorted, sortedEnd, sortedDrawn: false };
      if (stamp) {
        this._screenPrimKept = { stamp, pass: this._screenPrims, psxNative, back, split, total,
          sorted: sorted.map((o) => Object.assign({}, o)), sortedEnd };
      }
      return this._screenSpans;
    }

    /* A screen-primitive vertex stream as this frame draws it. PSX
     * rasterisation on the native 320 x 240 canvas: the corners take the
     * GPU's pixel centre and the textured corners its half-texel bias, the
     * native renderer's `stage_screen_overlay_split`. ScreenVertex: pos at
     * byte 0, uv at 8, flags at 40, 48-byte stride. Which row a corner on a
     * sample point lands in is the pass's to settle (`ScreenPrimPass.drawRuns`,
     * told by `psxNative`). Every screen-primitive stream the page draws
     * takes it: the frame's own and the dome hub's (play-minigames.js
     * `drawHub`). */
    _psxScreenVertices(vbytes) {
      if (this._psxNativePrims()) {
        vbytes = new Uint8Array(vbytes);
        const f = new Float32Array(vbytes.buffer, vbytes.byteOffset, vbytes.byteLength >> 2);
        const u = new Uint32Array(vbytes.buffer, vbytes.byteOffset, vbytes.byteLength >> 2);
        for (let o = 0; o + 12 <= f.length; o += 12) {
          f[o] += 1 / this.canvas.width;
          f[o + 1] -= 1 / 240;
          if (u[o + 10] & 1) { f[o + 2] += 0.5; f[o + 3] += 0.5; }
        }
      }
      return vbytes;
    }

    /* Whether screen primitives draw as PSX rasterisation's on the native
     * canvas (a pass's `psxNative`): 320 x 240, a widened view's 240-line
     * canvas (`_psxWideStage`), or the slot machine's 640-wide display
     * (`play_screen_display_width`). */
    _psxNativePrims() {
      if (this._vrShows()) return false;
      return !!(this.psxRender && this.canvas && this.canvas.width === (this.displayW || 320)
        && this.canvas.height === (this.displayH || 240)) || this._psxWideStage() > 0;
    }

    /* The widened stage's width under PSX rasterisation: the canvas's own,
     * when a widened view draws the 320 x 240 display's 240 lines wider
     * (`applyViewShape`), and 0 otherwise. The native window draws such a
     * frame on its native target with every native rule and a stage as wide
     * as the target (engine-render's `psx_stage_w`); the renderer stages it
     * (`_applyRenderToggles`) and the shader reads it off `u_psx`. */
    _psxWideStage() {
      const c = this.canvas;
      return this.psxRender && c && (this.displayW || 320) === 320 && (this.displayH || 240) === 240
        && c.height === 240 && c.width > 320 ? c.width : 0;
    }

    /* The backdrops, from inside the 3D pass (`preSceneHook`). */
    _drawScreenPrimsBackdrop(rt) {
      try {
        const sp = this._stageScreenPrims(rt);
        if (!sp) return;
        this._screenPrims.drawRuns(0, sp.back);
        sp.backDrawn = true;
      } catch (e) {
        this._screenPrimBroken = true;
        try { console.warn('screen-prim pass disabled:', e); } catch (_) { /* no console */ }
      }
    }

    /* The scene-sorted screen primitives for the 3D pass's blend pass
     * (`sortedOverlayHook`): the items and the draw the renderer calls for
     * each list of them it draws back to back. Handing them over commits the
     * renderer to drawing every one, so the under list starts past them. */
    _screenSortedOverlays(rt) {
      const sp = this._stageScreenPrims(rt);
      if (!sp || !sp.sorted.length || !sp.backDrawn) return null;
      sp.sortedDrawn = true;
      return { items: sp.sorted, draw: (list) => this._drawSortedOverlays(list),
        meet: (a, b) => this._screenPrims.spansMeet(a, b) };
    }

    /* Draw scene-sorted primitives back to back, in order. Each is staged
     * as runs of its own; the list draws as one call whose runs merge where
     * no two quads of a merged run share a pixel (`ScreenPrimPass.drawRuns`'
     * `spans`, the native renderer's `merge_disjoint_runs`), so the picture
     * is the one drawn a primitive at a time. */
    _drawSortedOverlays(list) {
      const spans = [];
      for (const o of list) {
        const last = spans[spans.length - 1];
        if (last && last[1] === o.a) last[1] = o.b;
        else spans.push([o.a, o.b]);
      }
      this._screenPrims.drawRuns(0, 0, spans);
    }

    /* *Pillarbox cutscenes* (the native window's `view_frame` ease): while
     * a script owns the field shot, black bars ease in over the widened
     * canvas's side margins. The projection is horizontal-plus, so the
     * column between them is the 4:3 view itself; the bars sit under the
     * screen primitives and the HUD canvas, as the native rect's edges do. */
    _drawPillarbox(rt) {
      const held = this.viewWiden > 1 && typeof rt.play_cutscene_pillarboxed === 'function'
        && (() => { try { return rt.play_cutscene_pillarboxed(); } catch (e) { return false; } })();
      const step = 1 / 10;
      this._pillarBlend = Math.max(0, Math.min(1, (this._pillarBlend || 0) + (held ? step : -step)));
      const t = this._pillarBlend;
      if (t <= 0) return;
      const gl = this.renderer.gl;
      const w = gl.drawingBufferWidth, h = gl.drawingBufferHeight;
      const column = Math.min(w, Math.round(h * 4 / 3));
      const side = (w - column) / 2;
      const ease = t * t * (3 - 2 * t);
      const bar = Math.round(side * ease);
      if (bar <= 0) return;
      gl.enable(gl.SCISSOR_TEST);
      gl.clearColor(0, 0, 0, 1);
      gl.scissor(0, 0, bar, h);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.scissor(w - bar, 0, bar, h);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.disable(gl.SCISSOR_TEST);
    }

    _drawScreenPrims(rt) {
      this._screenOver = null;
      try {
        const sp = this._stageScreenPrims(rt);
        this._screenStaged = false;
        if (!sp) return;
        /* A frame whose 3D pass never ran the hook (no scene drawn) still
         * draws its backdrops, here, first. */
        if (!sp.backDrawn) this._screenPrims.drawRuns(0, sp.back);
        this._screenPrims.drawRuns(sp.sortedDrawn ? sp.sortedEnd : sp.back, sp.split);
        if (sp.split < sp.total) this._screenOver = [sp.split, sp.total];
      } catch (e) {
        this._screenPrimBroken = true;
        this._screenOver = null;
        try { console.warn('screen-prim pass disabled:', e); } catch (_) { /* no console */ }
      }
    }

    /* The `over` half of the frame's screen primitives: the ones the engine
     * places AFTER the text layer (`screen_layers::compose_screen_prims`) -
     * a warp's fade, the shop and pause wipes, the cinematic bars, the
     * battle numerals, the minigame chrome. The native window presents
     * scene, `under`, 2D overlay, `over`; this page's text is a 2D canvas
     * stacked above the GL view, so on a frame that carries `over`
     * primitives the 2D layers are composited into the GL frame first
     * (`ScreenPrimPass.drawLayer`) and their DOM canvases hidden for that
     * frame. A frame without any keeps the plain DOM stack. */
    _drawScreenPrimsOver(presenting) {
      const span = this._screenOver;
      this._screenOver = null;
      const layers = [this.menuOverlay]
        .filter(c => c && !c.hidden && c.width > 0 && c.height > 0);
      let inGl = false;
      /* The field readout's half-black plates, the same way (`half_black`). */
      if (presenting && this._hudPlates && !this._hudPlatesBroken) {
        try {
          if (!this._screenPrims) this._screenPrims = new ScreenPrimPass(this.renderer);
          this._screenPrims.drawHalfBlack(this._hudPlates);
        } catch (e) {
          this._hudPlatesBroken = true;
          try { console.warn('readout plate pass disabled:', e); } catch (_) { /* no console */ }
        }
      }
      /* The reading box's fill blends with the frame under it at 5 bits, which
       * a canvas over that frame cannot: it goes in ahead of the 2D layers. */
      if (presenting && this._dialogFill && !this._dialogFillBroken) {
        try {
          if (!this._screenPrims) this._screenPrims = new ScreenPrimPass(this.renderer);
          this._screenPrims.drawDialogFill(this._dialogFill);
        } catch (e) {
          this._dialogFillBroken = true;
          try { console.warn('dialogue fill pass disabled:', e); } catch (_) { /* no console */ }
        }
      }
      if (span && this._screenPrims && !this._screenPrimBroken) {
        try {
          for (const c of layers) this._screenPrims.drawLayer(c);
          inGl = true;
          this._screenPrims.drawRuns(span[0], span[1]);
        } catch (e) {
          this._screenPrimBroken = true;
          inGl = false;
          try { console.warn('screen-prim pass disabled:', e); } catch (_) { /* no console */ }
        }
      }
      if (inGl !== !!this._layersInGl) {
        this._layersInGl = inGl;
        for (const c of [this.menuOverlay]) {
          if (c) c.style.visibility = inGl ? 'hidden' : '';
        }
      }
    }

    /* Whether a headset is showing the game. */
    _vrShows() { return !!(this.vr && this.vr.isActive()); }

    /* The 2D layer for the headset's panel (`LegaiaVr`'s `panel` hook): the
     * overlay canvas, and in a fight the screen primitives that draw over it
     * (the damage and heal numerals), composed into `_vrPanel` with the
     * background left clear. The full-screen fades and bars of the other
     * modes stay off it: on a panel they are a slab in the air. */
    _drawVrPanel(rt) {
      const fight = !!this._battle;
      const sp = fight ? this._stageScreenPrims(rt) : null;
      this._screenStaged = false;
      const over = sp && sp.split < sp.total ? [sp.split, sp.total] : null;
      /* `_applyTextWash` leaves the canvas alone when the primitives wash it. */
      this._screenOver = over;
      this._drawOverlay();
      this._screenOver = null;
      const ov = this.menuOverlay;
      this._vrPanelShown = !!ov && ov.width > 0 && ov.height > 0 && (this._overlayActive || !!over);
      if (!this._vrPanelShown) return;
      /* The canvas keeps its pixels while the layers paint the same answer. */
      const p = this._vrPanel;
      if (p && !over && !p.over && this._overlayPainted && p.painted === this._overlayPainted) return;
      try {
        this._composeVrPanel(ov, over);
      } catch (e) {
        this._vrPanelShown = false;
        if (!this._vrPanelWarned) { this._vrPanelWarned = true; try { console.warn('VR panel:', e); } catch (_) { /* no console */ } }
      }
    }

    _composeVrPanel(ov, over) {
      const gl = this.renderer.gl;
      if (!this._screenPrims) this._screenPrims = new ScreenPrimPass(this.renderer);
      let p = this._vrPanel;
      if (!p) p = this._vrPanel = { tex: gl.createTexture(), fbo: gl.createFramebuffer(), w: 0, h: 0 };
      gl.activeTexture(gl.TEXTURE0);
      if (p.w !== ov.width || p.h !== ov.height) {
        p.w = ov.width; p.h = ov.height;
        gl.bindTexture(gl.TEXTURE_2D, p.tex);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, p.w, p.h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
        gl.bindFramebuffer(gl.FRAMEBUFFER, p.fbo);
        gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, p.tex, 0);
      }
      gl.bindFramebuffer(gl.FRAMEBUFFER, p.fbo);
      gl.viewport(0, 0, p.w, p.h);
      try {
        gl.clearColor(0, 0, 0, 0);
        gl.clear(gl.COLOR_BUFFER_BIT);
        this._screenPrims.drawLayer(ov);
        if (over) {
          this._screenPrims.keepAlpha = true;
          this._screenPrims.drawRuns(over[0], over[1]);
        }
      } finally {
        this._screenPrims.keepAlpha = false;
        gl.bindFramebuffer(gl.FRAMEBUFFER, null);
        gl.viewport(0, 0, gl.drawingBufferWidth, gl.drawingBufferHeight);
      }
      gl.bindTexture(gl.TEXTURE_2D, p.tex);
      gl.generateMipmap(gl.TEXTURE_2D);
      p.over = !!over;
      p.painted = this._overlayPainted;
    }

    /* One frame of the volumetric ground fog. The engine owns the bank and
     * the toggle (`rt.set_volumetric_fog`, persisted with the options); an
     * empty header is "no bank this frame". The matrix is the one
     * `renderAssembled` just drew with (`buildWorldOrbitVp` hands back
     * `cam.vp` when the engine camera is staged). Guarded against a cached
     * WASM without the exports and a driver that cannot link the pass:
     * either way the page keeps playing without fog for the session. */
    _drawFogVolume(rt) {
      if (this._fogBroken) return;
      if (typeof rt.play_fog_volume_header !== 'function'
          || typeof window.LegaiaFogVolumePass !== 'function') return;
      try {
        const c = this.renderer.canvas;
        const vp = (this.cam && this.cam.yaw != null)
          ? buildWorldOrbitVp(c.width, c.height, this._ext, this.cam)
          : null;
        if (!vp) return;
        if (!this._fogPass) {
          /* Built with the option on, or for a first bank: off is the default,
           * and its program is a quarter second of a new game's load. */
          const on = typeof rt.volumetric_fog !== 'function' || rt.volumetric_fog();
          if (!on && !rt.play_fog_volume_header().length) {
            this._fogDrew = false;
            return;
          }
          this._fogPass = new window.LegaiaFogVolumePass(this.renderer.gl);
        }
        /* A drawn fog lays a smooth term over the frame: PSX mode's 15-bit
         * readout stands down for it, as the window's does. */
        this._fogDrew = this._fogPass.draw(rt, vp, this._battle ? this._battle.scale : 4.0,
          !!this.renderer.lastLogDepth) === true;
      } catch (e) {
        this._fogBroken = true;
        try { console.warn('fog volume pass disabled:', e); } catch (_) { /* no console */ }
        this._passUnavailable('volumetric_fog');
      }
    }

    /* An enhancement pass this browser's driver could not build: it is off
     * for the session, and the player is told once - on the notice line and
     * on the control's own label - rather than left with a ticked box that
     * draws nothing. The native window has no such failure: its wgpu
     * pipelines are built against the adapter it requires. */
    _passUnavailable(id) {
      if (!this._passesUnavailable) this._passesUnavailable = new Set();
      if (this._passesUnavailable.has(id)) return;
      this._passesUnavailable.add(id);
      const name = {
        ssao: 'Ambient occlusion', bloom: 'Bloom', volumetric_fog: 'Ground fog',
        temporal_aa: 'Temporal AA', post_fx: 'Anti-aliasing and sharpening',
        display_filter: 'Display filter',
      }[id] || id;
      const box = {
        ssao: 'play-ssao', bloom: 'play-bloom', volumetric_fog: 'play-ground-fog',
        temporal_aa: 'play-temporal-aa', post_fx: 'play-spatial-aa',
        display_filter: 'play-display-filter',
      }[id];
      if (typeof this._hotkeyNotice === 'function') {
        this._hotkeyNotice(`${name}: not available in this browser`);
      }
      const el = box && document.getElementById(box);
      const label = el && el.closest('label');
      if (label) {
        label.title = `${name} could not start on this browser's graphics driver; it stays off for this visit. `
          + (label.title || '');
        label.classList.add('is-unavailable');
      }
    }

    /* The display filter (an enhancement, off by default - the native
     * renderer's display filter twin): the last pass, over the whole finished
     * picture, HUD and text included, drawn on a canvas of its own over the GL
     * view (webgl-display-filter.js). Runs after the frame is complete - the
     * PSX target presented, every read of the frame (the intro capture, the
     * photo grab, the screenshot key) already made - so nothing reads it.
     * The menu overlay is composited into the GL frame first, unless this
     * frame's screen-prim pass already put it there. Hidden while off, while
     * VR presents, under a movie and in the workbench preview.
     *
     * With the filter off it still runs for a PSX frame shown between two
     * whole scales, where the runtime's block for `off` is the sharp-bilinear
     * magnify: `image-rendering: pixelated` would draw some pixel columns one
     * wider than their neighbours (the window's `present_plan`). */
    _psxFrameBetweenSteps() {
      const c = this.canvas;
      if (!this.psxRender || !c || !c.height) return false;
      const step = c.clientHeight * (window.devicePixelRatio || 1) / c.height;
      return step > 1 && Math.abs(step - Math.round(step)) > 1e-3;
    }
    _drawDisplayFilter(skipDraw) {
      const chosen = !!this.displayFilter && this.displayFilter !== 'off';
      const on = (chosen || this._psxFrameBetweenSteps()) && !this._displayFilterBroken
        && !(this.vr && this.vr.isActive()) && !this._movieCovers()
        && this.canvas && this.canvas.style.visibility !== 'hidden'
        && !document.body.classList.contains('xw-preview');
      if (!on) {
        if (this._displayFilter) this._displayFilter.show(false);
        return;
      }
      if (skipDraw) return;
      const rt = this.rt;
      if (!rt || typeof rt.play_display_filter_uniforms !== 'function'
          || typeof window.LegaiaDisplayFilterPass !== 'function') return;
      try {
        if (!this._displayFilter) {
          this._displayFilter = new window.LegaiaDisplayFilterPass(this.canvas, this.menuOverlay);
        }
        const ov = this.menuOverlay;
        if (!this._layersInGl && ov && !ov.hidden && ov.style.visibility !== 'hidden'
            && ov.width > 0 && ov.height > 0 && !this._screenPrimBroken) {
          /* The filter's canvas covers the overlay's, so the overlay has to be in
           * the frame it reads even where no screen primitive has drawn yet. */
          if (!this._screenPrims) this._screenPrims = new ScreenPrimPass(this.renderer);
          this._screenPrims.drawLayer(ov);
        }
        const ok = this._displayFilter.draw((sw, sh, ow, oh) =>
          rt.play_display_filter_uniforms(sw, sh, ow, oh, false));
        this._displayFilter.show(ok);
      } catch (e) {
        this._displayFilterBroken = true;
        if (this._displayFilter) this._displayFilter.show(false);
        try { console.warn('display filter disabled:', e); } catch (_) { /* no console */ }
        this._passUnavailable('display_filter');
      }
    }

    /* Bloom over the finished 3D frame, at the engine's response for the
     * current mood (`play_bloom_params`). A driver that cannot link the pass
     * disables it for the session; the page keeps playing without it. */
    _drawBloom(rt) {
      if (this._bloomBroken) return;
      if (typeof rt.play_bloom_params !== 'function'
          || typeof window.LegaiaBloomPass !== 'function') return;
      try {
        if (!this._bloomPass) this._bloomPass = new window.LegaiaBloomPass(this.renderer.gl);
        this._bloomPass.draw(rt.play_bloom_params());
      } catch (e) {
        this._bloomBroken = true;
        try { console.warn('bloom pass disabled:', e); } catch (_) { /* no console */ }
        this._passUnavailable('bloom');
      }
    }

    /* Temporal AA over the finished 3D frame, with the engine's packet the
     * scene pass staged (`play_taa_frame`) and the SSAO G-buffer when it
     * ran. A driver that cannot build the pass disables it for the
     * session; the page keeps playing without it. */
    _drawTaa() {
      const r = this.renderer;
      if (r._taaBroken || typeof window.LegaiaTaaPass !== 'function') return;
      try {
        if (!this._taaPass) this._taaPass = new window.LegaiaTaaPass(r.gl);
        this._taaPass.draw(r.lastTaa, r.lastGbuf || null, r.taaTarget || null, r.lastGbufGuard);
      } catch (e) {
        r._taaBroken = true;
        try { console.warn('temporal aa pass disabled:', e); } catch (_) { /* no console */ }
        this._passUnavailable('temporal_aa');
      }
    }

    /* Whether the spatial post chain draws this frame: the engine's packet
     * (`play_post_fx_params`) is empty while every knob is off. */
    _postFxWords(rt) {
      if (this._postFxBroken || typeof rt.play_post_fx_params !== 'function') return null;
      const w = rt.play_post_fx_params();
      return w && w.length >= 12 ? w : null;
    }

    /* The field ripple's row warp (`webgl-field-ripple.js`) while the
     * engine has rows up (`play_field_ripple_rows`); a driver that cannot
     * run it disables it for the session. */
    _drawFieldRipple(rt) {
      if (this._rippleBroken || typeof rt.play_field_ripple_rows !== 'function'
          || typeof window.LegaiaFieldRipplePass !== 'function') return;
      const rows = rt.play_field_ripple_rows();
      if (!rows || rows.length < 224 * 3) return;
      try {
        if (!this._ripplePass) this._ripplePass = new window.LegaiaFieldRipplePass(this.renderer.gl);
        this._ripplePass.draw(rows, !!(this.psxRender && this._psxNativePrims()));
      } catch (e) {
        this._rippleBroken = true;
        try { console.warn('field ripple pass disabled:', e); } catch (_) { /* no console */ }
      }
    }

    /* Anti-aliasing, sharpening and the colour grade over the finished 3D
     * frame. SMAA's lookup tables come from the engine once; a driver that
     * cannot link the passes disables them for the session. */
    _drawPostFx(rt) {
      const words = this._postFxWords(rt);
      if (!words || typeof window.LegaiaPostFxPass !== 'function') return;
      try {
        if (!this._postFxPass) {
          const luts = typeof rt.play_smaa_area_tex === 'function'
            ? { area: rt.play_smaa_area_tex(), search: rt.play_smaa_search_tex() }
            : null;
          this._postFxPass = new window.LegaiaPostFxPass(this.renderer.gl, luts);
        }
        this._postFxPass.draw(words);
      } catch (e) {
        this._postFxBroken = true;
        try { console.warn('post-fx pass disabled:', e); } catch (_) { /* no console */ }
        this._passUnavailable('post_fx');
      }
    }

    /* The renderer's per-frame state words: NCLIP cull, prologue colour
     * grade + depth-cue ramp, the palette-collapse half of the grade, and
     * the overworld curvature. Each is a value the engine decides for the
     * current mode, and each sticks in the renderer until it is set again.
     *
     * Called once a frame ahead of every draw branch - field, battle and the
     * in-world minigame venues - which is where the native window stages the
     * same five (`set_backface_cull`, `set_color_grade`,
     * `set_depth_cue_ramp`, `set_palette_grade`, `set_overworld_curvature`,
     * all before its mode branches). They used to be staged inside the field
     * branch alone, so a battle drew under whatever the last field frame
     * left: the field's NCLIP cull armed on the stage dome (the victory
     * orbit, whose eye leaves the dome, looked straight through a shell the
     * native window draws), and a fight entered from the overworld under
     * the overworld's screen-Y bend. See docs/tooling/host-drift.md. */
    _stageFrameState(rt) {
      /* A headset's eyes are not the game's camera: the terms below that stand
       * for its screen (the overworld's bend, the whole-primitive near reject,
       * the GTE's limits, PSX rasterisation's 320 x 240 grid) are off for them. A near reject in particular took
       * whole ground cells and bodies away from around the viewer. */
      const vr = !!(this.vr && this.vr.isActive());
      /* No GTE draw camera until the field branch stages this frame's
       * (after its view): a frame drawn by any other branch keeps its f32
       * matrices rather than the last field frame's camera. */
      if (this.renderer.setGteCamera) this.renderer.setGteCamera(null, null);
      /* The two opt-in render toggles (PSX rasterisation, dynamic light):
       * page-wide presentation choices, so every branch draws under the
       * checkbox state. Both off unless the player ticked them. */
      if (this.renderer.setPsxMode) this.renderer.setPsxMode(!!this.psxRender && !vr);
      /* PSX mode's camera turns by the GTE's fixed-point matrix. */
      if (typeof rt.play_set_psx_camera === 'function') rt.play_set_psx_camera(!!this.psxRender);
      /* The game's own dither word (field op `4C ED`), under the PSX box. */
      if (this.renderer.setDrawDither && typeof rt.play_draw_dither === 'function') {
        this.renderer.setDrawDither(rt.play_draw_dither());
      }
      /* A draw-mode packet part of the way down a battle frame's table. */
      if (this.renderer.setDitherCut && typeof rt.play_dither_cut_w === 'function') {
        this.renderer.setDitherCut(rt.play_dither_cut_w());
      }
      if (this.renderer.setDynamicLighting) this.renderer.setDynamicLighting(!!this.dynLighting);
      if (this.renderer.setDynShadows) this.renderer.setDynShadows(this.dynShadows !== false);
      /* Log-of-w depth on every branch's perspective frames (webgl-shaders.js
       * LOG_DEPTH_GLSL): the resolution the native float reversed-Z buffer
       * has and a 24-bit one lacks. */
      if (this.renderer.setLogDepth) this.renderer.setLogDepth(true);
      /* Enhanced lighting's per-frame source: the engine's mood, picked
       * point lights and glow quads (`play_lighting_frame`), asked by the
       * renderer against the camera basis of the VP it draws with. */
      this.renderer.lightingProvider = (this.dynLighting
          && typeof rt.play_lighting_frame === 'function')
        ? (r, u) => rt.play_lighting_frame(r[0], r[1], r[2], u[0], u[1], u[2], !!this.debugCamera)
        : null;
      /* Retail GTE NCLIP winding rejection, from the shared engine kernel
       * (`camera_view::nclip_cull_mode`): armed for the whole field pass
       * (retail culls every field mesh's back faces - a sky dome's outer
       * shell, the opdeene prologue shot's near cave wall) and for a
       * cutscene camera on any other non-overworld mode; both-sided for
       * battle, the overworld and the minigame venues. */
      if (this.renderer.setNclipCull && typeof rt.play_render_nclip_mode === 'function') {
        let mode = 0;
        try { mode = rt.play_render_nclip_mode(); } catch (_) { mode = 0; }
        this.renderer.setNclipCull(mode);
      }
      /* Prologue colour grade + gold depth-cue ramp. No-ops on a renderer
       * without the uniforms (cached JS). */
      if (this.renderer.setColorGrade) {
        const g = this._cut && this._cut.grade;
        this.renderer.setColorGrade(g ? g.gold : null, g ? g.strength : 0);
        const c = this._cut && this._cut.cue;
        this.renderer.setDepthCue(c ? c.far : null,
          c ? c.near_z : 0, c ? c.far_z : 0, c ? c.max_ir0 : 0);
      }
      /* The prologue grade's PALETTE-COLLAPSE half: with a prologue grade
       * live, the shaders give the packet words the `4C E6` sepia rewrite
       * and this carries the op-`4C 12` screen tint. The engine composed
       * both arms already - the page just stages what
       * `play_cutscene_state_json` hands back. Without it the tint reached
       * the engine-built field-FX geometry and nothing else, so an ordinary
       * town's scene-entry fade darkened the smoke puffs over a town that
       * never faded. */
      if (this.renderer.setPaletteGrade) {
        const pg = this._cut && this._cut.palette_grade;
        this.renderer.setPaletteGrade(pg ? pg.mul : null, !!(pg && pg.on));
      }
      /* The overworld's per-vertex screen-Y bend (FUN_800271A8's table,
       * applied by retail's overworld prim leaves), scaled for this frame's
       * camera arm by the shared `overworld_curvature::frame_curve_scale`
       * kernel; `0` (flat) off the kingdom overworld. */
      if (this.renderer.setOverworldCurve && typeof rt.play_render_curve_scale === 'function') {
        let scale = 0;
        try { scale = rt.play_render_curve_scale(); } catch (_) { scale = 0; }
        /* The table's build offset in screen rows (World::overworld_curve_bias):
         * -6 once the map display has rebuilt the table, at any scale. */
        let bias = 0;
        if (typeof rt.play_render_curve_bias === 'function') {
          try { bias = rt.play_render_curve_bias(); } catch (_) { bias = 0; }
        }
        /* `overworld_curvature::FLAT_TABLE_SCALE`: no bend, the rest kept. */
        if (vr && scale > 0) scale = 1 + 1 / 4096;
        this.renderer.setOverworldCurve(scale, vr ? 0 : bias);
      }
      /* Retail's per-primitive near reject (camera_view::prim_near_cut): a
       * primitive whose mean corner depth sits near or behind the eye is not
       * drawn, where a per-pixel clip paints it across the frame. Only under
       * the engine's retail camera - never the debug orbit. */
      if (this.renderer.setPrimNear && typeof rt.play_render_prim_near === 'function') {
        let p = null;
        try { p = rt.play_render_prim_near(!this.debugCamera && !vr); } catch (_) { p = null; }
        this.renderer.setPrimNear(p);
      }
      /* The GTE's register limits (camera_frame::gte_saturation), applied
       * by the vertex stage under PSX mode only. */
      if (this.renderer.setGteSat && typeof rt.play_render_gte_sat === 'function') {
        let g = null;
        try { g = rt.play_render_gte_sat(!this.debugCamera && !vr); } catch (_) { g = null; }
        this.renderer.setGteSat(g);
      }
      /* Each ordering-table entry in link order
       * (camera_frame::prim_link_entries): a battle, under PSX mode only. */
      if (this.renderer.setLinkEntries) {
        let on = false;
        if (typeof rt.play_render_link_entries === 'function') {
          try { on = rt.play_render_link_entries(); } catch (_) { on = false; }
        }
        this.renderer.setLinkEntries(on);
        /* Whether the fog sheets and drop-shadow cells carry their place inside
         * their entry (the window's set_overlay_entry_places). */
        let places = false;
        if (typeof rt.play_render_overlay_entry_places === 'function') {
          try { places = rt.play_render_overlay_entry_places(); } catch (_) { places = false; }
        }
        this.renderer.overlayEntryPlaces = !!places;
      }
      /* The field ground's depth rule (field_view_window::field_ground_drop):
       * retail's ordering-table buckets at retail's angles under the PSX
       * look (any distance preset), and otherwise a flat bucketed cell
       * depth-tested as the floor a few units lower, so a face buried under
       * it stays hidden from a swung, tilted or wheeled camera. */
      if (this.renderer.setGroundDrop && typeof rt.play_render_ground_drop === 'function') {
        let d = 0;
        try { d = rt.play_render_ground_drop(!!this.debugCamera); } catch (_) { d = 0; }
        this.renderer.setGroundDrop(d);
      }
    }

    /* The clear colour is part of what a frame looks like, not a renderer
     * preference: retail black, battle included - a roofless stage shell
     * shows black above it. The engine picks it
     * (`battle_stage_clear::scene_clear`, the same selector the native window
     * renders with) and this page only applies it.
     *
     * Called on BOTH draw paths, not only the battle one: the renderer holds
     * the colour until something changes it, so setting it on battle entry
     * alone would leave the field drawing on battle sky for the rest of the
     * session. Guarded against a cached WASM with no such export, which keeps
     * the renderer's default. */
    _applySceneClear(rt) {
      try {
        if (typeof rt.play_scene_clear_color === 'function') {
          const c = rt.play_scene_clear_color();
          if (c && c.length === 4) this.renderer.clearColor = Array.from(c);
        }
      } catch (e) { /* keep the default clear */ }
    }

    /* Battle effect layer: append this frame's FX draws to `draws`.
     *
     * Two engine-composed seams, both from `crates/web-play/play_battle_fx`:
     *
     *  - the effect POOL, as one batched mesh of camera-facing textured quads
     *    (the retail FUN_801E0088 pass-2 billboards, sampling the flame atlas
     *    the battle VRAM carries). The per-billboard tinted outline is a
     *    diagnostic and is OFF unless something calls
     *    `rt.set_battle_fx_outline(true)` - retail draws no such rectangle,
     *    and leaving it on stamped an opaque red-ish box around every effect
     *    sprite in the fight. Its vertices
     *    already carry the FX camera's 4x world scale, so it draws under an
     *    identity model - the basis is derived engine-side from the same
     *    battle VP the page renders with, which is what makes the quads face
     *    the camera that actually draws them.
     *  - the 3D FX MODELS: `etmd.dat` effect meshes and the move-VM
     *    scene-graph parts (summon + battle move-FX), each with a ready model
     *    matrix. Meshes are cached per global-TMD-pool index for the fight.
     *
     * Silent no-op against a cached WASM without the FX exports. */
    /* Field twin of `_battleFxDraws`: same accessors, same billboard mesh
     * id, but the model draws split by source - a global-pool effect model
     * goes through the per-scene FX mesh cache, a scene-pack stager part
     * draws the env mesh the scene already uploaded (uploading the slot on
     * demand when no placement used it). */
    /* The field-FX parts a frame under the GTE draw camera keeps out of the
     * baked stream (`play_field_fx_part_*`): each a mesh in its own frame,
     * drawn through its model, so its clip matrix takes the part's whole
     * registers (`play_gte_draw_matrix`) as the native field-FX pass's
     * `fx_cam * model` draw does. Both sides, as the baked stream draws: a
     * single-sided part's back faces are already gone. */
    _fieldFxPartDraws(rt, draws) {
      if (typeof rt.play_field_fx_part_count !== 'function') return;
      const n = rt.play_field_fx_part_count();
      const r = this.renderer;
      if (n > 1 && r.canMergeFxParts && r.canMergeFxParts() && this._fieldFx) {
        this._fieldFxPartRuns(rt, draws, n);
        return;
      }
      for (let i = 0; i < n; i++) this._fieldFxPartDraw(rt, draws, i);
    }

    /* One part as a draw of its own. */
    _fieldFxPartDraw(rt, draws, i) {
      const r = this.renderer;
      const meshId = FIELD_FX_PART_MESH_BASE + i;
      const stamp = rt.play_field_fx_part_stamp(i);
      if (!stamp) return;
      const key = stamp + (r.dynLighting ? 'n' : '');
      if (r.sceneMeshKey(meshId) === key) {
        r.keepSceneMeshPositions(meshId);
      } else {
        r.uploadSceneMesh(meshId, rt.play_field_fx_part_positions(i), rt.play_field_fx_part_uvs(i),
          rt.play_field_fx_part_cba_tsb(i), rt.play_field_fx_part_indices(i),
          rt.play_field_fx_part_flat_rgba(i), r.dynLighting ? rt.play_field_fx_part_normals(i) : null, key);
      }
      const order = rt.play_field_fx_part_order(i);
      const clip = typeof rt.play_field_fx_part_clip === 'function' ? rt.play_field_fx_part_clip(i) : null;
      draws.push(Object.assign({ meshId, model: Float32Array.from(rt.play_field_fx_part_model(i)),
        noOccl: true, nclip: 0 }, order ? { meanDepth: 1 + order, fxOrder: order } : {},
        clip && clip.length === 16 ? { clip } : {}));
    }

    /* The parts as merged runs: consecutive parts of one vertex count, one
     * link rule and one colour-stream shape go into one mesh, their streams
     * back to back, and draw as one call that takes each part's registers
     * and model off a texture (`stageFxPartRun`'s u_gte_draw 3). The run
     * keeps the parts' order, so their opaque prims and their link ordinals
     * are what the lone draws had; the renderer refuses a run whose blends
     * do not commute (`setFxPartRunWorld`), and its parts then draw alone.
     * Every draw is the same picture: the world map's river mist, 32 parts,
     * drew 0 of 231 frames different with its parts reversed. */
    _fieldFxPartRuns(rt, draws, n) {
      const r = this.renderer;
      const cache = this._fieldFx.partStreams || (this._fieldFx.partStreams = new Map());
      const parts = [];
      for (let i = 0; i < n; i++) {
        const stamp = rt.play_field_fx_part_stamp(i);
        if (!stamp) continue;
        let c = cache.get(i);
        if (!c || c.stamp !== stamp) {
          c = {
            stamp, pos: rt.play_field_fx_part_positions(i), uv: rt.play_field_fx_part_uvs(i),
            ct: rt.play_field_fx_part_cba_tsb(i), idx: rt.play_field_fx_part_indices(i),
            flat: rt.play_field_fx_part_flat_rgba(i),
          };
          cache.set(i, c);
        }
        const verts = (c.pos.length / 3) | 0;
        const order = rt.play_field_fx_part_order(i);
        /* Streams a run can lay back to back: one uv pair, one CBA/TSB pair
         * and no colour or one colour a vertex. */
        const whole = verts > 0 && c.uv.length === verts * 2 && c.ct.length === verts * 2
          && (c.flat.length === 0 || c.flat.length === verts * 4);
        const shape = whole ? verts + ',' + order + ',' + (c.flat.length ? 1 : 0) : null;
        parts.push({ i, c, verts, order, shape, model: rt.play_field_fx_part_model(i) });
      }
      let runIdx = 0;
      for (let a = 0; a < parts.length;) {
        let b = a + 1;
        while (parts[a].shape !== null && b < parts.length && parts[b].shape === parts[a].shape) b++;
        if (b - a < 2 || !this._fieldFxPartRun(draws, parts.slice(a, b), FIELD_FX_PART_RUN_BASE + runIdx++)) {
          for (let k = a; k < b; k++) this._fieldFxPartDraw(rt, draws, parts[k].i);
        }
        a = b;
      }
    }

    /* One run of `_fieldFxPartRuns` as one draw; `false` when the renderer
     * refuses it. */
    _fieldFxPartRun(draws, run, meshId) {
      const r = this.renderer;
      const verts = run[0].verts;
      const count = run.length;
      const key = run.map((p) => p.c.stamp).join(',');
      const models = new Float32Array(count * 16);
      const world = new Float32Array(count * verts * 3);
      for (let k = 0; k < count; k++) {
        const m = run[k].model;
        models.set(m, k * 16);
        const pos = run[k].c.pos;
        for (let v = 0; v < verts; v++) {
          const x = pos[v * 3], y = pos[v * 3 + 1], z = pos[v * 3 + 2];
          const o = (k * verts + v) * 3;
          world[o] = m[0] * x + m[4] * y + m[8] * z + m[12];
          world[o + 1] = m[1] * x + m[5] * y + m[9] * z + m[13];
          world[o + 2] = m[2] * x + m[6] * y + m[10] * z + m[14];
        }
      }
      if (r.sceneMeshKey(meshId) !== key) {
        const cat = (field, Ctor, per) => {
          const out = new Ctor(count * verts * per);
          for (let k = 0; k < count; k++) out.set(run[k].c[field], k * verts * per);
          return out;
        };
        let idxLen = 0;
        for (const p of run) idxLen += p.c.idx.length;
        const idx = new Uint32Array(idxLen);
        let at = 0;
        for (let k = 0; k < count; k++) {
          const src = run[k].c.idx;
          for (let j = 0; j < src.length; j++) idx[at++] = src[j] + k * verts;
        }
        r.uploadSceneMesh(meshId, cat('pos', Float32Array, 3), cat('uv', Uint8Array, 2),
          cat('ct', Uint16Array, 2), idx, run[0].c.flat.length ? cat('flat', Uint8Array, 4) : null, null, key);
      }
      if (!r.setFxPartRunWorld(meshId, world)) return false;
      draws.push(Object.assign({ meshId, model: IDENTITY_MODEL, partModels: models, partVerts: verts,
        noOccl: true, nclip: 0 }, run[0].order ? { meanDepth: 1 + run[0].order, fxOrder: run[0].order } : {}));
      return true;
    }

    _fieldFxDraws(rt, vp, draws) {
      let verts = 0;
      try { verts = rt.play_field_fx_sync(vp); } catch (e) { return; }
      if (verts > 0) {
        uploadFxStream(rt, this.renderer, BATTLE_FX_BILLBOARD_MESH, 'play_battle_fx_');
        /* Both sides: what this mesh bakes - camera-facing billboards, the
         * draw-kind-4 nodes and the field parts with a colour word of their
         * own (opdeene's light cone) - draws under the double-sided word
         * 0x08000000 the prim dispatcher reads as "no NCLIP"; the field
         * pass's back-face cull would otherwise drop the cone (the native
         * window marks the same parts, FxFrame::push_draws). */
        draws.push({ meshId: BATTLE_FX_BILLBOARD_MESH, model: IDENTITY_MODEL, noOccl: true, nclip: 0 });
      }
      this._fxFarDraw(rt, draws, { noOccl: true, nclip: 0 });
      this._fieldFxPartDraws(rt, draws);
      const n = rt.play_battle_fx_model_count();
      if (!n) return;
      const mats = rt.play_battle_fx_model_matrices();
      const cache = this._fieldFx;
      for (let i = 0; i < n; i++) {
        const tmd = rt.play_battle_fx_model_tmd(i);
        const scenePack = (typeof rt.play_battle_fx_model_is_scene_pack === 'function')
          && rt.play_battle_fx_model_is_scene_pack(i);
        let meshId;
        if (scenePack) {
          meshId = FIELD_FX_PACK_MESH_BASE + tmd;
          if (!cache.packMeshes.has(tmd)) {
            let ok = false;
            try {
              rt.field_mesh_posed(tmd, 0);
              const pos = rt.field_mesh_positions();
              const idx = rt.field_mesh_indices();
              if (pos.length && idx.length) {
                const flat = rt.field_mesh_flat_rgba();
                this.renderer.uploadSceneMesh(meshId, pos, rt.field_mesh_uvs(),
                  rt.field_mesh_cba_tsb(), idx, flat.length ? flat : null);
                ok = true;
              }
            } catch (e) { ok = false; }
            cache.packMeshes.set(tmd, ok);
          }
          if (!cache.packMeshes.get(tmd)) continue;
        } else {
          meshId = BATTLE_FX_MODEL_BASE + tmd;
          if (!cache.fxMeshes.has(tmd)) {
            const pos = rt.play_battle_fx_mesh_positions(tmd);
            const idx = rt.play_battle_fx_mesh_indices(tmd);
            cache.fxMeshes.set(tmd, !!(pos.length && idx.length));
            if (pos.length && idx.length) {
              this.renderer.uploadSceneMesh(meshId, pos,
                rt.play_battle_fx_mesh_uvs(tmd), rt.play_battle_fx_mesh_cba_tsb(tmd),
                idx, null);
            }
          }
          if (!cache.fxMeshes.get(tmd)) continue;
        }
        draws.push({ meshId, model: mats.subarray(i * 16, i * 16 + 16), noOccl: true,
          fxOrder: rt.play_battle_fx_model_order(i) });
      }
    }
  });
})();
