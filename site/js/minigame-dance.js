/* Noa's dance - the hall as the engine draws it, off the visitor's disc.
 *
 * One WebGL canvas carries the whole picture:
 *   - the 3D floor: the dance hall itself (the hall scene's environment
 *     meshes under its .MAP placement, `dance_env_*`, with the floor's
 *     step-marker tiles, `dance_marker_*`), and the run's cast, posed by the
 *     run's own clip driver (`engine-minigame-scenes::dance_cast_scene`
 *     through `dance_scene_*`), under the hall's camera track;
 *   - over it, the hall's screen layer (`dance_prims_stage`, drawn by
 *     js/minigame-prims.js): the score boxes, groove gauge and beat track,
 *     READY and GO!, the rating banners with their stars, and the song end's
 *     3 2 1 FINISH!.
 * The native window and the play page draw the same lists. The page's 2D
 * canvas on top carries the how-to's lesson text only.
 *
 * The sounds are the overlay's own cues and stings, keyed into the page's
 * live SPU as the rules engine raises them; the song is the disc's SEQ + VAB
 * rendered through the from-scratch SPU.
 *
 * The two rivals are simulated: retail feeds them the same chart through the
 * same judge and award routine the player's presses take (FUN_801d1358 ->
 * FUN_801d4040 -> FUN_801d1af4).
 */
window.MgDance = (function () {
  'use strict';

  function create(api, canvas, glCanvas) {
    const g = canvas.getContext('2d');

    let body = null;         /* the 3D floor (null = no art or no WebGL) */
    let prims = null;        /* the screen layer over it */
    let sfxIds = null;
    let bgmInfo = null;
    let intro = null;        /* the count-in: {songSeconds, bgm} or null */
    let songSecs = 45;       /* the run's song length, for a lesson's restart */
    let finished = false;

    /* Decode everything once after a disc lands. Returns false when the art
     * pack or the widget table did not decode (the caller says so). */
    function loadAssets() {
      if (!api.dance_art_ready()) return false;
      sfxIds = null;
      const cues = JSON.parse(api.dance_sfx_json());
      if (cues.length) sfxIds = JSON.parse(api.dance_sfx_cue_ids());
      bgmInfo = JSON.parse(api.dance_bgm_ready_json());
      try {
        body = buildEngineScene(-1, null);
        if (body) prims = new window.MinigamePrims(body.renderer);
      } catch (e) {
        console.warn('dance hall view failed:', e);
        body = null;
      }
      return !!body;
    }

    /* ------------- the 3D floor ------------- */

    /* The floor's bodies off the engine's cast surface
     * (`engine-core::dance_cast_scene` through `dance_scene_*`) - the kernel
     * the native window and the play page pose the run's cast with, off the
     * run's own clip driver (`dance_body_clips_tick`), into which the judge
     * binds every move. The page used to pose its own cast here: its own clip
     * cursors, its own pick of which move a press or a rival's beat plays.
     * `gen < 0` (no run yet) builds the hall alone; a new generation (another
     * mode's cast) rebuilds the combined buffers, keeping the renderer and
     * the camera. */
    function buildEngineScene(gen, prev) {
      if (!glCanvas || !window.TmdRenderer) return null;
      const cast = gen >= 0 ? {
        pos: api.dance_scene_positions(), uvs: api.dance_scene_uvs(),
        ct: api.dance_scene_cba_tsb(), idx: api.dance_scene_indices(),
        flat: api.dance_scene_flat_rgba(),
      } : null;
      let env = null;
      if (api.dance_env_positions) {
        const ep = api.dance_env_positions();
        if (ep.length) {
          env = { pos: ep, uvs: api.dance_env_uvs(), ct: api.dance_env_cba_tsb(),
                  idx: api.dance_env_indices(), flat: api.dance_env_flat_rgba() };
        }
      }
      let markers = null;
      if (api.dance_marker_tiles && api.dance_marker_tiles() > 0) {
        const mp = api.dance_marker_positions();
        if (mp.length) {
          markers = { pos: mp, uvs: api.dance_marker_uvs(), ct: api.dance_marker_cba_tsb(),
                      idx: api.dance_marker_indices(), flat: api.dance_marker_flat_rgba() };
        }
      }
      if (!env && !cast) return null;
      const parts = [cast, env, markers];
      let total = 0;
      const bases = parts.map(q => { const b0 = total; if (q) total += q.pos.length / 3; return b0; });
      const pos = new Float32Array(total * 3);
      const uvs = new Uint8Array(total * 2);
      const ct = new Uint16Array(total * 2);
      const flat = new Uint8Array(total * 4);
      const idxArr = [];
      const ends = [];
      parts.forEach((q, i) => {
        if (q) {
          const vb = bases[i];
          pos.set(q.pos, vb * 3);
          uvs.set(q.uvs, vb * 2);
          ct.set(q.ct, vb * 2);
          flat.set(q.flat, vb * 4);
          for (const ix of q.idx) idxArr.push(ix + vb);
        }
        ends.push(idxArr.length);
      });
      const idx = new Uint32Array(idxArr);
      const renderer = (prev && prev.renderer) || new window.TmdRenderer(glCanvas);
      renderer.clearColor = [0, 0, 0, 1];
      renderer.uploadVram(api.dance_body_vram());
      renderer.uploadMesh(pos, uvs, ct, idx, flat);
      if (env) {
        renderer.cullBackfaces = true;
        renderer.cullFrontFace = 'cw';
        renderer.semiTwoPass = true;
      }
      const defCam = { yaw: Math.PI, pitch: 0.24, distance: 2.7 };
      const scene = {
        engine: true, castGen: gen, renderer,
        markerBase: markers ? bases[2] : -1,
        fullIdx: idx, castIdxLen: ends[0], envIdxEnd: ends[1], envBase: bases[1],
        envIdxKey: null,
        out: pos, env: !!env, defCam,
        cam: prev ? prev.cam : Object.assign({}, defCam),
        center: [0, -400, 0], radius: 900, fov: 0.85,
      };
      if (!prev) {
        /* One set of orbit listeners, over whichever engine scene is live. */
        attachOrbit({
          get cam() { return body ? body.cam : scene.cam; },
          set cam(v) { if (body) body.cam = v; },
          get defCam() { return defCam; },
        });
      }
      return scene;
    }

    /* Pose the floor and draw it with its screen layer. */
    function bodyRender() {
      /* The faces the run re-stamped this frame, into the cast's VRAM
       * (the kernel both play hosts stamp their hall's VRAM with). */
      const v = api.dance_face_vram_step();
      if (v.length) body.renderer.uploadVram(v);
      const gen = api.dance_scene_frame();
      if (gen !== body.castGen) body = buildEngineScene(gen, body) || body;
      const b = body;
      if (gen >= 0) b.out.set(api.dance_scene_positions(), 0);
      if (b.markerBase >= 0) {
        const mp = api.dance_marker_step(1);
        if (mp.length) b.out.set(mp, b.markerBase * 3);
      }
      /* The smoke columns turn with the hall's own camera. */
      if (b.env && api.dance_env_turned_positions) {
        const t = api.dance_env_turned_positions();
        for (let i = 0; i + 2 <= t.length;) {
          const n = t[i + 1] * 3;
          b.out.set(t.subarray(i + 2, i + 2 + n), (b.envBase + t[i]) * 3);
          i += 2 + n;
        }
      }
      b.renderer.updatePositions(b.out);
      renderBody(b);
      prims.draw(api, api.dance_prims_stage());
    }

    /* Draw the posed buffer. Until the visitor orbits, the hall frames
     * through the dance entry's own camera (`dance_venue_vp`: the pose
     * FUN_801CEF54 stages, from the engine kernel the native window draws
     * with); a drag or a wheel hands the frame to the orbit, and dblclick
     * gives it back. */
    /* Under the engine camera the hall draws only the triangles the PSX
     * GPU would: a polygon spanning more than 1023 x 511 screen pixels is
     * refused whole, which is what keeps the stage-entrance curtain out of
     * the camera track's far poses (the kernel is the native window's,
     * `dance_venue::psx_gpu_visible_indices`). The curtain is an animated
     * prop, so it sits in the marker block, which is cut the same way
     * (`dance_marker_visible_indices`). The orbit view draws it all. */
    function indexKey(a) {
      let h = 0x811c9dc5 ^ a.length;
      for (let i = 0; i < a.length; i++) h = Math.imul(h ^ a[i], 0x01000193);
      return a.length + ':' + (h >>> 0);
    }

    function setHallIndices(b, engineCamera) {
      if (!b.env || !api.dance_env_visible_indices) return;
      const vis = engineCamera ? api.dance_env_visible_indices() : null;
      const mvis = vis && b.markerBase >= 0 && api.dance_marker_visible_indices
        ? api.dance_marker_visible_indices() : null;
      const key = vis ? indexKey(vis) + '/' + (mvis ? indexKey(mvis) : '-') : 'full';
      if (key === b.envIdxKey) return;
      b.envIdxKey = key;
      if (!vis) { b.renderer.updateIndices(b.fullIdx); return; }
      const tail = mvis ? mvis.length : b.fullIdx.length - b.envIdxEnd;
      const out = new Uint32Array(b.castIdxLen + vis.length + tail);
      out.set(b.fullIdx.subarray(0, b.castIdxLen), 0);
      for (let i = 0; i < vis.length; i++) out[b.castIdxLen + i] = vis[i] + b.envBase;
      const at = b.castIdxLen + vis.length;
      if (mvis) {
        for (let i = 0; i < mvis.length; i++) out[at + i] = mvis[i] + b.markerBase;
      } else {
        out.set(b.fullIdx.subarray(b.envIdxEnd), at);
      }
      b.renderer.updateIndices(out);
    }

    function renderBody(b) {
      const c = b.renderer.canvas;
      const vp = (!b.cam.orbit && b.env && api.dance_venue_vp)
        ? api.dance_venue_vp(c.width / Math.max(c.height, 1)) : null;
      b.renderer.mvpOverride = vp && vp.length === 16 ? Float32Array.from(vp) : null;
      setHallIndices(b, !!b.renderer.mvpOverride);
      /* The engine projection and the orbit framing share one parity (neither
       * mirrors the model), so one front-face winding serves both. */
      b.renderer.render(b.cam.yaw, b.cam.pitch, b.cam.distance,
                        0, 0, b.center, b.radius, b.fov);
      b.renderer.mvpOverride = null;
    }

    /* Drag-to-orbit on the gl canvas (the HUD canvas over it is
     * pointer-events:none, so drags reach here); dblclick re-frames. */
    function attachOrbit(scene) {
      const c = glCanvas;
      let drag = false, lx = 0, ly = 0;
      c.addEventListener('pointerdown', (e) => {
        drag = true; lx = e.clientX; ly = e.clientY;
        c.setPointerCapture(e.pointerId);
      });
      c.addEventListener('pointerup', (e) => {
        drag = false; try { c.releasePointerCapture(e.pointerId); } catch (_) { /* */ }
      });
      c.addEventListener('pointermove', (e) => {
        if (!drag) return;
        scene.cam.orbit = true;
        scene.cam.yaw -= (e.clientX - lx) * 0.006;
        scene.cam.pitch = Math.max(-1.0, Math.min(1.0,
          scene.cam.pitch - (e.clientY - ly) * 0.006));
        lx = e.clientX; ly = e.clientY;
      });
      c.addEventListener('dblclick', () => {
        scene.cam = Object.assign({}, scene.defCam);
      });
      c.addEventListener('wheel', (e) => {
        e.preventDefault();
        scene.cam.orbit = true;
        scene.cam.distance = Math.max(1.0, Math.min(6,
          scene.cam.distance * (e.deltaY > 0 ? 1.1 : 0.9)));
      }, { passive: false });
    }

    /* ---------------- sound ---------------- */

    /* The BGM plays on the page's one AudioContext (js/audio-toggle.js), the
     * one the live SPU's cues and stings key into too (js/minigame-bgm.js
     * `MgSpu`); null while muted or before the visitor's first gesture. */
    function bgmContext() {
      /* Page-level sound gate (js/audio-toggle.js). */
      if (window.LegaiaSound && !LegaiaSound.isSoundOn()) return null;
      return window.LegaiaSound && LegaiaSound.context ? LegaiaSound.context() : null;
    }

    /* A cue by its retail id. */
    function playId(id) {
      if (window.MgSpu) MgSpu.cue(api, id);
    }

    /* `fixed` null is the tier-2 site's `rand() % 3`. */
    function playSting(fixed) {
      if (window.MgSpu) MgSpu.sting(api, fixed == null ? (Math.random() * 3) | 0 : fixed);
    }

    /* The disco jukebox track the dance plays. The dance overlay itself loads
     * one of two mode-selected tracks (extraction 1048/1054); the page can
     * swap in any Sol-disco-floor track from the same bank via setBgmTrack().
     * The bank map is piecewise - extraction = 988 + sound-test slot in this
     * range, not 990 + slot - so those two are slots 60/66 ("Sol disco final"
     * 1 and 2) = global BGM 2060/2066. This value is only the fallback for a
     * WASM surface with no dance_jukebox_json; normally the page selects the
     * jukebox's first row. Default = overlay track A. */
    let bgmTrack = (typeof api.minigame_bgm_id === 'function' && api.minigame_bgm_id('dance') > 0)
      ? api.minigame_bgm_id('dance') : 0;
    let bgmSrc = null;

    /* Render + start the selected BGM as a seamless loop (SEQ+VAB through the
     * from-scratch SPU, one true loop period repeated). Rendering ~40 s of SPU
     * output blocks for a moment, so the caller shows a status line first and
     * calls this from a timeout. */
    function startBgm(seconds) {
      stopBgm();
      const ctx = bgmContext();
      if (!ctx || !window.MgBgm2 || !bgmTrack) return false;
      const entry = MgBgm2.render(api, ctx, bgmTrack, Math.min(seconds || 45, 45));
      if (!entry) return false;
      bgmSrc = MgBgm2.start(ctx, entry);
      return !!bgmSrc;
    }

    function stopBgm() {
      if (bgmSrc) { try { bgmSrc.stop(); } catch (e) { /* done */ } bgmSrc = null; }
    }

    /* Pick the jukebox track (a global BGM id from dance_jukebox_json). If the
     * dance is already sounding, swap to it immediately. */
    function setBgmTrack(bgm) {
      bgm = bgm | 0;
      if (bgm === bgmTrack) return;
      bgmTrack = bgm;
      if (bgmSrc) startBgm(45);
    }

    /* Muting mid-song also stops the already-started BGM buffer (one-shot
     * cues are short enough to just let ring). */
    if (window.LegaiaSound) {
      LegaiaSound.onChange((on) => { if (!on) stopBgm(); });
    }

    /* ---- events from the rules engine ---- */

    /* What the press just judged sounds like - the engine's port of
     * FUN_801d1af4's dancer-0 arm: a miss cue, a closed chain's random
     * sting, a landed groovy move's fixed sting plus its tier cue. */
    function playAwardSounds() {
      if (typeof api.dance_take_award_sounds !== 'function') return;
      let sounds;
      try { sounds = JSON.parse(api.dance_take_award_sounds()); }
      catch (e) { return; }
      for (const s of sounds) {
        if (s.cue != null) playId(s.cue);
        else if ('sting' in s) playSting(s.sting);
      }
    }

    function startRun(songSeconds) {
      finished = false;
      songSecs = songSeconds;
      /* The engine's count-in (`dance::CountIn`): READY, then GO!, with the
       * intro and run-start cues, and the song only once it clears (retail
       * starts it in FUN_801cf470 state 6). */
      intro = { songSeconds, bgm: false };
    }

    function stopRun() {
      stopBgm();
      intro = null;
    }

    /* One full frame. `st` may be null before the first run. */
    function draw(st) {
      g.clearRect(0, 0, canvas.width, canvas.height);
      /* The count-in, one vsync per drawn frame. */
      const c = api.dance_countin_step();
      /* The lesson sends the hall back to its count-in between exercises. */
      if (!intro && c[0]) intro = { songSeconds: songSecs, bgm: !!bgmSrc };
      if (intro) {
        if (c[6]) playId(c[6]);
        /* State 6 opens the song (c[8]); the lead-in then holds the beat
         * clock until done (c[7]). */
        if ((c[8] || c[7] || !c[0]) && !intro.bgm) {
          startBgm(intro.songSeconds);
          intro.bgm = true;
        }
        if (c[7] || !c[0]) intro = null;
      }
      for (const id of api.dance_take_finish_cues()) playId(id);
      if (st && st.over && !finished) {
        finished = true;
        stopBgm();
      }
      if (body) bodyRender();
    }

    return {
      loadAssets, startRun, stopRun, draw, setBgmTrack, playId,
      /* What the press just judged: its sounds; the layer draws the rest. */
      onPress: playAwardSounds,
      get introGate() { return intro !== null; },
      sfxCount() { return sfxIds ? Object.keys(sfxIds).length : 0; },
      bgmOk() { return !!(bgmInfo && bgmInfo.ok); },
      bodyOk() { return !!body; },
      hallOk() { return !!(body && body.env); },
      /* Camera inspection/override (headless verification + tuning). */
      camInfo() {
        return body
          ? { cam: Object.assign({}, body.cam), center: body.center.slice(), radius: body.radius }
          : null;
      },
      setCam(c) { if (body && c) Object.assign(body.cam, c); },
      stopAll() { stopBgm(); },
    };
  }

  return { create };
})();
