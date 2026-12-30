/* play-minigames.js - the four in-world minigames on the play page.
 *
 * Classic script (no module syntax - docs/tooling/site-shell.md). Exposes
 * `window.LegaiaPlayMinigames = { frame(rt, view, skipDraw) -> bool, ... }`;
 * `frame` returns true when a minigame owned the 3D frame, so `_frame` skips
 * its field / battle branches.
 *
 * Everything drawn here is decoded off the visitor's own disc by the engine
 * (`crates/web-play/src/play_minigame*.rs`), through the same presentation
 * bundle the standalone minigames page uses; the 3D renderers below are the
 * standalone page's (`minigame-muscle.js` / `minigame-baka.js` /
 * `minigame-dance.js` scene builders) re-pointed at the play runtime's
 * `play_mg_*` exports, and the slot machine is the engine's own screen-prim
 * frame. The rules
 * run in the engine off the pad word the page already routes - this file
 * reads state and draws; it binds no key.
 *
 * Layers: the 3D games draw through the page's own TmdRenderer (its
 * single-mesh `uploadMesh` / `render` path, the field's assembled scene
 * meshes untouched underneath); the dome's hub screens draw through the
 * page's screen-primitive pass over a VRAM texture of their own
 * (`drawHub`, called by the frame after its screen primitives), between the
 * GL scene and the page's text overlay.
 *
 * The engine's status rows (`minigame_status`, the port's own readout of the
 * rules state plus the key hints - not retail chrome) are not in any draw
 * list. They arrive as strings (`play_mg_caption_json`) and go to the caption
 * strip under the canvas (`captionSync`): the play page draws the games' own
 * chrome over its text layer, as the native window does, and a row in the
 * frame would be covered by it. */
(function () {
  'use strict';

  const S = {
    game: null,        /* 'slot' | 'muscle' | 'baka' | 'dance' | null */
    gen: -1,
    slotVram: false,   /* the slot art pack is the renderer's VRAM */
    scene: null,       /* the live 3D scene for muscle / baka / dance */
    savedFlags: null,  /* TmdRenderer flags to restore on exit */
    hub: null,         /* { renderer, tex, key, pass }: the hub's VRAM + pass */
    prize: null,       /* the fishing prize-exchange panel */
  };

  function parse(fn) {
    try { return JSON.parse(fn()); } catch (e) { return null; }
  }

  function clearGl(view) {
    const r = view.renderer;
    if (!r || !r.gl) return;
    const gl = r.gl;
    gl.viewport(0, 0, gl.drawingBufferWidth, gl.drawingBufferHeight);
    gl.clearColor(0, 0, 0, 1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
  }

  /* shared helper: site/js/site-util.js */
  const poseInto = window.LegaiaUtil.poseClipInto;

  /* Half-extent + height of a rest pose (camera framing / spacing). */
  function poseExtent(f, clip) {
    const out = new Float32Array(f.pos);
    poseInto(out, f.pos, f.oid, clip, 0, 0, 0, 0, 0);
    let lo = Infinity, hi = -Infinity, top = 0;
    for (let i = 0; i < out.length; i += 3) {
      if (out[i] < lo) lo = out[i];
      if (out[i] > hi) hi = out[i];
      if (-out[i + 1] > top) top = -out[i + 1];
    }
    return { half: (hi - lo) / 2 || 200, height: top || 400 };
  }

  /* Concatenate `parts` ([{pos,uvs,ct,flat,idx}]) into one vertex set. */
  function concatBuffers(parts) {
    let n = 0;
    const bases = [];
    for (const p of parts) { bases.push(n); n += p.pos.length / 3; }
    const pos = new Float32Array(n * 3);
    const uvs = new Uint8Array(n * 2);
    const ct = new Uint16Array(n * 2);
    const flat = new Uint8Array(n * 4);
    /* Zeros where a part brings no ground cells. */
    const ground = parts.some((p) => p.ground && p.ground.length) ? new Float32Array(n * 8) : null;
    /* Zeros where a part brings no normals: the face's own. */
    const nrm = parts.some((p) => p.nrm && p.nrm.length) ? new Float32Array(n * 3) : null;
    const idx = [];
    parts.forEach((p, i) => {
      const b = bases[i];
      pos.set(p.pos, b * 3);
      uvs.set(p.uvs, b * 2);
      ct.set(p.ct, b * 2);
      if (nrm && p.nrm && p.nrm.length === p.pos.length) nrm.set(p.nrm, b * 3);
      if (ground && p.ground && p.ground.length === p.pos.length / 3 * 8) ground.set(p.ground, b * 8);
      if (p.flat && p.flat.length) flat.set(p.flat, b * 4);
      else for (let k = 0; k < p.pos.length / 3; k++) flat.set([128, 128, 128, 255], (b + k) * 4);
      for (const ix of p.idx) idx.push(ix + b);
    });
    return { pos, uvs, ct, flat, nrm, ground, idx: new Uint32Array(idx), bases };
  }

  /* Take over the page renderer for a 3D minigame: remember its flags,
   * upload the game's VRAM + combined mesh. */
  function takeRenderer(view, vram, buf, flags) {
    const r = view.renderer;
    if (!r) return false;
    if (!S.savedFlags) {
      S.savedFlags = {
        cullBackfaces: r.cullBackfaces, cullFrontFace: r.cullFrontFace,
        semiTwoPass: r.semiTwoPass, singlePrimLink: r.singlePrimLink,
        singleFaceNormals: r.singleFaceNormals,
      };
    }
    r.cullBackfaces = !!(flags && flags.cullBackfaces);
    if (flags && flags.cullFrontFace) r.cullFrontFace = flags.cullFrontFace;
    r.semiTwoPass = !!(flags && flags.semiTwoPass);
    r.singlePrimLink = !!(flags && flags.primLink);
    /* Lit by the face, as the window's venue meshes (zero normals) are. */
    r.singleFaceNormals = true;
    r.singleNormals = buf.nrm || null;
    r.singleFarRange = null;
    r.singleDraws = null;
    r.singleOrderPositions = null;
    if (vram && vram.length) r.uploadVram(vram);
    r.uploadMesh(buf.pos, buf.uvs, buf.ct, buf.idx, buf.flat, buf.ground);
    return true;
  }

  function releaseRenderer(rt, view) {
    const r = view.renderer;
    if (r && S.savedFlags) {
      r.cullBackfaces = S.savedFlags.cullBackfaces;
      r.cullFrontFace = S.savedFlags.cullFrontFace;
      r.semiTwoPass = S.savedFlags.semiTwoPass;
      r.singlePrimLink = !!S.savedFlags.singlePrimLink;
      r.singleFaceNormals = !!S.savedFlags.singleFaceNormals;
      r.singleNormals = null;
      r.singleFarRange = null;
        r.singleDraws = null;
      r.singleOrderPositions = null;
    }
    S.savedFlags = null;
    /* Drop the single-mesh buffer so a stale minigame mesh can never draw
     * through the inspector path again. */
    if (r && r.uploadMesh) {
      try {
        r.uploadMesh(new Float32Array(0), new Uint8Array(0), new Uint16Array(0),
          new Uint32Array(0), null);
      } catch (e) { /* nothing to drop */ }
    }
    if (r && typeof rt.field_vram_bytes === 'function') {
      try { r.uploadVram(rt.field_vram_bytes()); } catch (e) { /* keep going */ }
    }
  }

  /* The frame's GTE draw camera under PSX mode (`play_render_gte_camera`,
   * the venue's camera in the GTE's words): the dance hall's, the pond's and the
   * Baka duel's one draw then takes the whole registers the native window's
   * `active_gte_camera` stages for them. `window.__psxGteCamera = false`
   * keeps the f32 matrix. The field branch clears it every frame. */
  function stageGteCamera(rt, view) {
    const r = view.renderer;
    if (!r || !r.setGteCamera || window.__psxGteCamera === false) return;
    if (typeof rt.play_render_gte_camera !== 'function' || typeof rt.play_gte_draw_matrix !== 'function') return;
    let words = null;
    try { words = rt.play_render_gte_camera(true); } catch (_) { words = null; }
    const on = !!(words && words.length === 8);
    r.setGteCamera(on ? words : null, on ? (mvp, cell) => rt.play_gte_draw_matrix(mvp, cell) : null);
  }

  function renderScene(view, sc) {
    const r = view.renderer;
    if (!r) return;
    r.updatePositions(sc.out);
    /* The record path's world-space twin, which the blend pass keys over. */
    r.singleOrderPositions = sc.worldPos || null;
    /* A scene carrying an engine view-projection (the dance hall's entry
     * camera) draws through it instead of the orbit framing. */
    r.mvpOverride = sc.vp && sc.vp.length === 16 ? Float32Array.from(sc.vp) : null;
    /* The engine projection and the orbit framing share one parity (neither
     * mirrors the model), so one front-face winding serves both. */
    r.render(sc.cam.yaw, sc.cam.pitch, sc.cam.distance, 0, 0, sc.center, sc.radius, sc.fov);
    r.mvpOverride = null;
  }

  /* ================================================================== */
  /* Slot machine. The engine draws the whole frame - cabinet mesh, reels,
   * furniture, dot matrix, coin HUD and paylines - through the shared
   * `engine-ui::slot_cabinet` builder into the page's screen-prim pass, the same
   * primitive list the native window draws, sampling the machine's art pack.
   * This file only puts that art pack up as the renderer's VRAM for the
   * visit (the teardown hands the field's back) and clears the 3D view. A
   * disc whose resident set does not decode draws the engine's status rows
   * over a cleared view instead; there is no second, hand-composed machine. */

  function slotFrame(rt, view, skipDraw) {
    const st = parse(() => rt.play_mg_slot_state_json());
    if (!st || !st.live) return;
    const ready = typeof rt.play_mg_slot_cabinet_ready === 'function' && rt.play_mg_slot_cabinet_ready();
    const r = view.renderer;
    if (ready && r && !S.slotVram) {
      try { r.uploadVram(rt.play_mg_slot_vram()); S.slotVram = true; } catch (e) { /* keep going */ }
    }
    if (!skipDraw) clearGl(view);
  }

  /* ================================================================== */
  /* Muscle Dome: arena backdrop + ground grid, the lead's assembled battle
   * form and the ladder's monster, posed from their own clip banks. */

  /* The dome's 3D surface is the engine's (MuscleDomeSurface::frame, the
   * call the native window makes too): the seat, the choreography, the pose
   * and the camera. The page uploads the buffers on a generation change and
   * the posed positions every frame. */
  function muscleUpload(rt, view, gen) {
    const pos = rt.play_mg_muscle_scene_positions();
    if (!pos.length) return null;
    const buf = {
      pos,
      uvs: rt.play_mg_muscle_scene_uvs(),
      ct: rt.play_mg_muscle_scene_cba_tsb(),
      flat: rt.play_mg_muscle_scene_flat_rgba(),
      idx: rt.play_mg_muscle_scene_indices(),
    };
    /* The arena's lamp glow is semi-transparent (ABE) prims. */
    if (!takeRenderer(view, rt.play_mg_muscle_scene_vram(), buf, { semiTwoPass: true })) return null;
    return { kind: 'muscle', gen };
  }

  function muscleBuild(rt, view) {
    if (typeof rt.play_mg_muscle_scene_frame !== 'function') return null;
    const gen = rt.play_mg_muscle_scene_frame();
    return gen < 0 ? null : muscleUpload(rt, view, gen);
  }

  function muscleFrame(rt, view, skipDraw) {
    const gen = typeof rt.play_mg_muscle_scene_frame === 'function'
      ? rt.play_mg_muscle_scene_frame() : -1;
    if (gen >= 0 && (!S.scene || S.scene.gen !== gen)) S.scene = muscleUpload(rt, view, gen);
    if (skipDraw) return;
    const r = view.renderer;
    if (gen < 0 || !S.scene || !r) {
      clearGl(view);
    } else {
      r.updatePositions(rt.play_mg_muscle_scene_positions());
      const c = r.canvas;
      const vp = rt.play_mg_muscle_scene_vp(c.width / Math.max(c.height, 1));
      r.mvpOverride = vp.length === 16 ? Float32Array.from(vp) : null;
      r.render(0, 0, 1, 0, 0, [0, 0, 0], 1);
      r.mvpOverride = null;
    }
    /* The hub screens (intro card / ROUND banner) over the arena are
     * `drawHub`'s, after the frame's screen primitives. */
  }

  /* ================================================================== */
  /* Fishing: the pond scene (`other1`) with the party on its shore seats,
   * framed by the venue camera - the engine's FishingSurface, the kernel
   * the native window draws too. The HUD, rod and line ride play_fishing's
   * own passes over it. */
  function fishingUpload(rt, view, gen) {
    const pos = rt.play_mg_fishing_scene_positions();
    if (!pos.length) return null;
    const buf = {
      pos,
      uvs: rt.play_mg_fishing_scene_uvs(),
      ct: rt.play_mg_fishing_scene_cba_tsb(),
      flat: rt.play_mg_fishing_scene_flat_rgba(),
      idx: rt.play_mg_fishing_scene_indices(),
      /* PSX mode draws the pond's ground cells at their buckets, as the
       * native window uploads them (`FishingSurface::ground_refs`): a ring
       * on the water links in front of the cell under it. */
      ground: (view.renderer && view.renderer.psxMode
        && typeof rt.play_mg_fishing_scene_ground_refs === 'function')
        ? rt.play_mg_fishing_scene_ground_refs() : null,
    };
    /* The pond's water sheets are semi-transparent (ABE) prims. Under PSX
     * mode the venue draws by link, as the native window's prim_link_order
     * does for SceneMode::Fishing: the water covers the lake bed's row whole,
     * where per-pixel depth let the bed through. */
    if (!takeRenderer(view, rt.play_mg_fishing_scene_vram(), buf,
      { semiTwoPass: true, primLink: true })) return null;
    return { kind: 'fishing', gen, buf, ripples: 0, psx: !!view.renderer.psxMode,
      runs: linkRuns(rt, 'play_mg_fishing_scene_link_runs'), ringRuns: null };
  }

  /* The lead's ambient ripples: the overlay's own ripple parts, each a
   * procedural ring (`play_mg_fishing_ripple_*`, raw world space like the
   * pond), drawn in the pond's own pass and camera - the single-mesh path
   * has one buffer, so a frame with live rings uploads pond + rings as one
   * mesh, and the frame they retire re-uploads the bare pond. The native
   * window draws the same parts through its effect pass. Returns the
   * positions to draw this frame. */
  function fishingRipples(rt, r, sc, pondPos) {
    const n = typeof rt.play_mg_fishing_ripple_vertex_count === 'function'
      ? rt.play_mg_fishing_ripple_vertex_count() : 0;
    if (!n) {
      if (sc.ripples) {
        const b = sc.buf;
        r.uploadMesh(b.pos, b.uvs, b.ct, b.idx, b.flat, b.ground);
        sc.ripples = 0;
      }
      return pondPos;
    }
    const cat = (A, B, T) => { const o = new T(A.length + B.length); o.set(A); o.set(B, A.length); return o; };
    const b = sc.buf;
    const base = pondPos.length / 3;
    const ridx = rt.play_mg_fishing_ripple_indices();
    const idx = new Uint32Array(b.idx.length + ridx.length);
    idx.set(b.idx);
    for (let i = 0; i < ridx.length; i++) idx[b.idx.length + i] = ridx[i] + base;
    const pos = cat(pondPos, rt.play_mg_fishing_ripple_positions(), Float32Array);
    r.uploadMesh(pos,
      cat(b.uvs, rt.play_mg_fishing_ripple_uvs(), Uint8Array),
      cat(b.ct, rt.play_mg_fishing_ripple_cba_tsb(), Uint16Array),
      idx,
      cat(b.flat, rt.play_mg_fishing_ripple_flat_rgba(), Uint8Array),
      /* The rings are no ground cell: zeros past the pond's refs. */
      b.ground && b.ground.length ? cat(b.ground, new Float32Array(n * 8), Float32Array) : null);
    sc.ripples = n;
    sc.ringRuns = (linkRuns(rt, 'play_mg_fishing_ripple_link_runs') || [])
      .map((run) => Object.assign(run, { start: run.start + b.idx.length }));
    return pos;
  }

  /* The pond's link runs, with the live rings' behind them. A clean frame
   * draws the pond whole and the rings under the clean near shift: they lie
   * on the water plane, and per-pixel depth lets the swell cover them. */
  function fishingRuns(sc, psx) {
    if (!sc.ripples) return psx ? sc.runs : null;
    if (psx) return sc.runs ? sc.runs.concat(sc.ringRuns) : null;
    const pond = { start: 0, count: sc.buf.idx.length, psx: IDENTITY_MODEL, clean: IDENTITY_MODEL,
      cell: false, word: 0 };
    return [pond].concat(sc.ringRuns.map((run) => Object.assign({}, run, { cleanWord: 5 })));
  }

  function fishingFrame(rt, view, skipDraw) {
    const gen = typeof rt.play_mg_fishing_scene_frame === 'function'
      ? rt.play_mg_fishing_scene_frame() : -1;
    /* A PSX toggle re-uploads: the ground refs ride PSX mode only. */
    if (gen >= 0 && (!S.scene || S.scene.gen !== gen
        || S.scene.psx !== !!(view.renderer && view.renderer.psxMode))) {
      S.scene = fishingUpload(rt, view, gen);
    }
    if (skipDraw) return;
    const r = view.renderer;
    if (gen < 0 || !S.scene || !r) {
      clearGl(view);
      return;
    }
    const pondPos = rt.play_mg_fishing_scene_positions();
    /* The swell moves the ground's corners, and a cell links at the corners
     * it is drawn at: the refs go up with the positions. */
    const b = S.scene.buf;
    if (b.ground) b.ground = rt.play_mg_fishing_scene_ground_refs();
    const pos = fishingRipples(rt, r, S.scene, pondPos);
    if (pos === pondPos) {
      r.updatePositions(pondPos);
      if (b.ground && r.updateGroundRefs) r.updateGroundRefs(b.ground);
    }
    r.singleDraws = fishingRuns(S.scene, r.psxMode);
    const c = r.canvas;
    const vp = rt.play_mg_fishing_scene_vp(c.width / Math.max(c.height, 1));
    r.mvpOverride = vp.length === 16 ? Float32Array.from(vp) : null;
    stageGteCamera(rt, view);
    /* The venue camera and the orbit framing share one parity (neither
     * mirrors the model), so one front-face winding serves both. */
    r.render(0, 0, 1, 0, 0, [0, 0, 0], 1);
    r.mvpOverride = null;
  }

  /* The PROT 0977 hub screens (intro strip, title, course and ROUND cards,
   * the INTERVAL tally, the ringside still): the engine's own draws
   * (`minigame_hud::muscle_hub_sprites`, the decomposition the native window
   * draws) as screen primitives (`hub_sprite_prims`), through the page's
   * screen-primitive pass - the rasteriser every other screen layer takes -
   * over a VRAM texture of the hub's own (`ringside_backdrop::hub_vram`: the
   * arena's textures take the page and CLUT rows the hub names). Called by
   * the frame after its screen primitives and before its text layer, which
   * is where the hub sits on the native window. No 2D canvas, no second
   * rasteriser: a 2D-canvas blit resampled the scaled wall tiles off the
   * GPU's texel rule and drew the course card's text lighter. */
  function drawHub(rt, view) {
    if (!rt || typeof rt.play_mg_muscle_hub_prims_stage !== 'function') return;
    const n = rt.play_mg_muscle_hub_prims_stage() | 0;
    if (n <= 0) return;
    const r = view.renderer;
    const Pass = window.LegaiaScreenPrimPass;
    if (!r || !r.gl || !Pass) return;
    const key = rt.play_mg_muscle_hub_vram_key() | 0;
    if (key < 0) return;
    const gl = r.gl;
    if (!S.hub || S.hub.renderer !== r) {
      const tex = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texStorage2D(gl.TEXTURE_2D, 1, gl.R16UI, 1024, 512);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      S.hub = { renderer: r, tex, key: -1, pass: new Pass(r, tex) };
    }
    const hub = S.hub;
    if (hub.key !== key) {
      const bytes = rt.play_mg_muscle_hub_vram();
      if (bytes.byteLength !== 1024 * 512 * 2) return;
      gl.bindTexture(gl.TEXTURE_2D, hub.tex);
      gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 1024, 512, gl.RED_INTEGER, gl.UNSIGNED_SHORT,
        new Uint16Array(bytes.buffer, bytes.byteOffset, bytes.byteLength >> 1));
      hub.key = key;
    }
    const runs = rt.play_mg_muscle_hub_prim_runs();
    hub.pass.psxNative = view._psxNativePrims();
    hub.pass.upload(view._psxScreenVertices(rt.play_mg_muscle_hub_prim_vertex_bytes()),
      rt.play_mg_muscle_hub_prim_indices(), runs, null);
    hub.pass.drawRuns(0, (runs.length / 3) | 0);
  }

  /* ================================================================== */
  /* Baka Fighter: the engine's duel surface (`engine-minigame-scenes::baka_duel_scene`
   * through the `play_mg_baka_scene_*` exports) - the fighters posed by the
   * duel's own clip clocks, the special's afterimage ghosts, the four arena
   * walls and the floor grid, drawn under the arena camera's ready
   * view-projection. The native window uploads the same buffers and draws
   * them with the same matrix; nothing is posed or framed here. */

  /* Where each stretch of a venue mesh's index list links under PSX mode
   * (`engine-minigame-scenes::venue_link`, the native window's `VenuePart`
   * draws), as `singleDraws` placements under the identity: the link word
   * (`1` mean, `2` farthest corner, `3` ten buckets nearer), the table's deep
   * end, and the cull of a run retail draws one face of. Null on a cached
   * bundle without the export. */
  function linkRuns(rt, name) {
    if (typeof rt[name] !== 'function') return null;
    const w = rt[name]();
    const out = [];
    for (let i = 0; i + 2 < w.length; i += 3) {
      const at = w[i + 2] & 3;
      out.push({ start: w[i], count: w[i + 1], psx: IDENTITY_MODEL, clean: IDENTITY_MODEL, cell: false,
        word: [1, 3, 1, 2][at], deep: at === 2, culled: !(w[i + 2] & 4) });
    }
    return out.length ? out : null;
  }

  function bakaUpload(rt, view, gen) {
    const pos = rt.play_mg_baka_scene_positions();
    if (!pos.length) return null;
    const buf = {
      pos,
      uvs: rt.play_mg_baka_scene_uvs(),
      ct: rt.play_mg_baka_scene_cba_tsb(),
      flat: rt.play_mg_baka_scene_flat_rgba(),
      idx: rt.play_mg_baka_scene_indices(),
    };
    /* The arena's lamp glow is semi-transparent (ABE) prims: the two-pass
     * draw keeps them from painting opaque. */
    const runs = linkRuns(rt, 'play_mg_baka_scene_link_runs');
    if (!takeRenderer(view, rt.play_mg_baka_scene_vram(), buf, { semiTwoPass: true, primLink: !!runs })) return null;
    return { kind: 'baka', gen, runs, attrGen: bakaAttrGen(rt) };
  }

  /* The scene's attribute generation: the impact effect's flip-book cells
   * and fades rewrite UVs / CBA-TSB / colours between VRAM generations. */
  function bakaAttrGen(rt) {
    return typeof rt.play_mg_baka_scene_attr_generation === 'function'
      ? rt.play_mg_baka_scene_attr_generation() : 0;
  }

  function bakaBuild(rt, view) {
    if (typeof rt.play_mg_baka_scene_frame !== 'function') return null;
    const gen = rt.play_mg_baka_scene_frame();
    return gen < 0 ? null : bakaUpload(rt, view, gen);
  }

  function bakaFrame(rt, view, skipDraw) {
    if (typeof rt.play_mg_baka_scene_frame !== 'function') {
      if (!skipDraw) clearGl(view);
      return;
    }
    const gen = rt.play_mg_baka_scene_frame();
    if (gen < 0) {
      if (!skipDraw) clearGl(view);
      return;
    }
    /* A new generation is a new seated opponent: re-read the static
     * buffers and the duel VRAM. */
    if (!S.scene || S.scene.gen !== gen) S.scene = bakaUpload(rt, view, gen);
    if (skipDraw) return;
    const r = view.renderer;
    if (!S.scene || !r) {
      clearGl(view);
      return;
    }
    const ag = bakaAttrGen(rt);
    if (S.scene.attrGen !== ag) {
      /* Same buffers, new attributes: re-upload the mesh, keep the VRAM. */
      r.uploadMesh(rt.play_mg_baka_scene_positions(), rt.play_mg_baka_scene_uvs(),
        rt.play_mg_baka_scene_cba_tsb(), rt.play_mg_baka_scene_indices(),
        rt.play_mg_baka_scene_flat_rgba());
      S.scene.attrGen = ag;
    }
    r.updatePositions(rt.play_mg_baka_scene_positions());
    const c = r.canvas;
    r.singleDraws = r.psxMode ? S.scene.runs : null;
    const vp = rt.play_mg_baka_scene_vp(c.width / Math.max(c.height, 1));
    r.mvpOverride = vp.length === 16 ? Float32Array.from(vp) : null;
    stageGteCamera(rt, view);
    r.render(0, 0, 1, 0, 0, [0, 0, 0], 1);
    r.mvpOverride = null;
  }

  /* ================================================================== */
  /* Dance: the run's own floor over the baked `other7` hall. The bodies are
   * the engine's cast surface (`engine-core::dance_cast_scene` through the
   * `play_mg_dance_scene_*` exports) - the same kernel the native window
   * poses them with - so the cast follows the run's mode (qualifier, finals,
   * the how-to's Disco King, free play's six) and the page never picks one. */

  function danceBuild(rt, view, gen) {
    if (!rt.play_mg_dance_body_ready || !rt.play_mg_dance_body_ready()) return null;
    if (gen < 0) return null;
    if (window.__psxDanceBaked !== true && typeof rt.play_mg_dance_env_records === 'function'
        && typeof rt.play_mg_dance_origin === 'function'
        && typeof rt.play_mg_dance_venue_vp_world === 'function') {
      const sc = danceBuildRecords(rt, view, gen);
      if (sc) return sc;
    }
    const cast = {
      pos: rt.play_mg_dance_scene_positions(), uvs: rt.play_mg_dance_scene_uvs(),
      ct: rt.play_mg_dance_scene_cba_tsb(), idx: rt.play_mg_dance_scene_indices(),
      flat: rt.play_mg_dance_scene_flat_rgba(),
    };
    if (!cast.pos.length) return null;
    let env = null;
    const ep = rt.play_mg_dance_env_positions();
    if (ep.length) {
      env = { pos: ep, uvs: rt.play_mg_dance_env_uvs(), ct: rt.play_mg_dance_env_cba_tsb(),
        idx: rt.play_mg_dance_env_indices(), flat: danceFlat(rt, view, 'env'), nrm: danceNormals(rt, 'env') };
    }
    let markers = null;
    if (rt.play_mg_dance_marker_tiles() > 0) {
      const mp = rt.play_mg_dance_marker_positions();
      if (mp.length) {
        markers = { pos: mp, uvs: rt.play_mg_dance_marker_uvs(), ct: rt.play_mg_dance_marker_cba_tsb(),
          idx: rt.play_mg_dance_marker_indices(), flat: danceFlat(rt, view, 'marker'), nrm: danceNormals(rt, 'marker') };
      }
    }
    const parts = [cast];
    if (env) parts.push(env);
    if (markers) parts.push(markers);
    const buf = concatBuffers(parts);
    /* Raw world coordinates, as the native window draws the hall (`mvp:
     * cam`): the bake comes re-based on the human dancer's spawn, and the
     * page adds it back and frames through the world camera
     * (`play_mg_dance_venue_vp_world`). Under PSX mode's GTE draw camera the
     * one draw then takes the camera's own registers; in the re-based frame
     * the camera translation floored apart from the window's. */
    const origin = typeof rt.play_mg_dance_origin === 'function'
      && typeof rt.play_mg_dance_venue_vp_world === 'function' ? rt.play_mg_dance_origin() : null;
    const world = origin && origin.length === 3 ? origin : null;
    if (world) addOrigin(buf.pos, 0, buf.pos.length, world);
    const sc = {
      kind: 'dance', gen, world,
      markerBase: markers ? buf.bases[1 + (env ? 1 : 0)] : -1,
      /* Where the hall's triangles sit in the combined index list, so each
       * frame can draw only the ones the PSX GPU would (hallIndices). */
      hall: env ? {
        full: buf.idx, castLen: cast.idx.length,
        end: cast.idx.length + env.idx.length, base: buf.bases[1], key: null,
        /* The hall's farthest-corner records, baked last (the engine's
         * `play_mg_dance_env_far_vertex_start`, env-local). */
        farV: typeof rt.play_mg_dance_env_far_vertex_start === 'function'
          ? rt.play_mg_dance_env_far_vertex_start() : -1,
      } : null,
      out: buf.pos,
      /* Orbit fallback only - the engine camera frames the hall (`vp`). */
      cam: { yaw: Math.PI, pitch: 0.24, distance: 2.7 },
      center: [0, -400, 0], radius: 900, fov: 0.85,
    };
    /* The hall goes through the field's per-prim leaves (`FUN_80043390`), so
     * under PSX mode it draws by link (`singlePrimLink`), as the native
     * window's prim_link_order does for SceneMode::Dance;
     * `window.__psxDanceLink = false` keeps per-pixel depth (a probe). */
    const flags = env ? { cullBackfaces: true, cullFrontFace: 'cw', semiTwoPass: true,
      primLink: window.__psxDanceLink !== false } : {};
    if (!takeRenderer(view, rt.play_mg_dance_body_vram(), buf, flags)) return null;
    return sc;
  }

  /* The hall one placement per record, as the native window draws it
   * (`VenueHallRecord`, `VenuePlace`): each record's object-local corners
   * (`play_mg_dance_env_local_positions`, the marker block's
   * `play_mg_dance_marker_local_positions`) under its own model matrix
   * (`play_mg_dance_env_records` / `play_mg_dance_marker_records`, the
   * shared `dance_venue::VenueDraw::placement`), so under PSX mode's GTE
   * draw camera each record takes its own whole registers - the decoration
   * cell's (`FUN_801F7088`) or the placed object's (`FUN_8001ADA4`) - where
   * a bake in world space folded their floors into one f32 point. The
   * bodies stay one draw in raw world space under the identity, drawn after
   * the hall as the window draws them. `window.__psxDanceBaked = true` keeps
   * the world-space bake (a probe). */
  function danceRecords(words, base) {
    const out = [];
    for (let i = 0; i + 36 <= words.length; i += 36) {
      out.push({
        first: (words[i] | 0) + base, count: words[i + 1] | 0,
        word: words[i + 2] ? 2 : 1, cell: !!words[i + 3],
        psx: Float32Array.from(words.subarray(i + 4, i + 20)),
        clean: Float32Array.from(words.subarray(i + 20, i + 36)),
      });
    }
    return out;
  }

  /* The hall's packet colours (`which`: env or marker). PSX mode takes a raised
   * record's through retail's weight-1 cue, as the native window's venue bake
   * does (`VenueShade::psx`); a cached WASM without the export keeps the clean
   * colours. */
  function danceFlat(rt, view, which) {
    const psx = !!(view.renderer && view.renderer.psxMode);
    if (which === 'env') {
      return psx && rt.play_mg_dance_env_flat_rgba_cued
        ? rt.play_mg_dance_env_flat_rgba_cued() : rt.play_mg_dance_env_flat_rgba();
    }
    return psx && rt.play_mg_dance_marker_flat_rgba_cued
      ? rt.play_mg_dance_marker_flat_rgba_cued() : rt.play_mg_dance_marker_flat_rgba();
  }

  /* The hall's own normals (`which`: env or marker); none on a cached WASM
   * without the export, and the faces light it. */
  function danceNormals(rt, which) {
    if (typeof rt.play_mg_dance_env_normals !== 'function') return null;
    return which === 'env' ? rt.play_mg_dance_env_normals() : rt.play_mg_dance_marker_normals();
  }

  function danceBuildRecords(rt, view, gen) {
    const origin = rt.play_mg_dance_origin();
    if (!origin || origin.length !== 3) return null;
    const cast = {
      pos: rt.play_mg_dance_scene_positions(), uvs: rt.play_mg_dance_scene_uvs(),
      ct: rt.play_mg_dance_scene_cba_tsb(), idx: rt.play_mg_dance_scene_indices(),
      flat: rt.play_mg_dance_scene_flat_rgba(),
    };
    if (!cast.pos.length) return null;
    const ep = rt.play_mg_dance_env_local_positions();
    const ew = rt.play_mg_dance_env_positions();
    if (!ep.length || ep.length !== ew.length) return null;
    const env = { pos: ep, uvs: rt.play_mg_dance_env_uvs(), ct: rt.play_mg_dance_env_cba_tsb(),
      idx: rt.play_mg_dance_env_indices(), flat: danceFlat(rt, view, 'env'), nrm: danceNormals(rt, 'env'),
      /* PSX mode seats the walk ground's cells on their emitter's registers,
       * as the native window does (`VenueHallRecord::ground_refs`). */
      ground: (view.renderer && view.renderer.psxMode
        && typeof rt.play_mg_dance_env_ground_refs === 'function')
        ? rt.play_mg_dance_env_ground_refs() : null };
    let markers = null;
    let markerWorld = null;
    if (rt.play_mg_dance_marker_tiles() > 0) {
      markerWorld = rt.play_mg_dance_marker_positions();
      const mp = rt.play_mg_dance_marker_local_positions();
      if (mp.length && mp.length === markerWorld.length) {
        markers = { pos: mp, uvs: rt.play_mg_dance_marker_uvs(), ct: rt.play_mg_dance_marker_cba_tsb(),
          idx: rt.play_mg_dance_marker_indices(), flat: danceFlat(rt, view, 'marker'), nrm: danceNormals(rt, 'marker') };
      }
    }
    const parts = [cast, env];
    if (markers) parts.push(markers);
    const buf = concatBuffers(parts);
    const castLen = cast.idx.length;
    const envBase = buf.bases[1];
    const markerBase = markers ? buf.bases[2] : -1;
    /* The bodies in raw world space, the records local. */
    addOrigin(buf.pos, 0, cast.pos.length, origin);
    /* The same vertices in world space, which the blend pass keys over. */
    const world = new Float32Array(buf.pos.length);
    world.set(buf.pos.subarray(0, cast.pos.length), 0);
    world.set(ew, envBase * 3);
    addOrigin(world, envBase * 3, envBase * 3 + ew.length, origin);
    if (markers) {
      world.set(markerWorld, markerBase * 3);
      addOrigin(world, markerBase * 3, markerBase * 3 + markerWorld.length, origin);
    }
    const envRecs = danceRecords(rt.play_mg_dance_env_records(), 0);
    const markerRecs = markers ? danceRecords(rt.play_mg_dance_marker_records(), 0) : [];
    const owner = (recs, n) => {
      const of = new Int32Array(n).fill(-1);
      recs.forEach((r, k) => { for (let v = r.first; v < r.first + r.count && v < n; v++) of[v] = k; });
      return of;
    };
    const sc = {
      kind: 'dance', gen, world: origin, worldPos: world,
      markerBase,
      hall: {
        records: true, full: buf.idx, castLen, key: null, flat: buf.flat,
        envBase, envIdx: env.idx, envRecs, envOwner: owner(envRecs, ep.length / 3),
        markerIdx: markers ? markers.idx : null, markerRecs,
        markerOwner: markers ? owner(markerRecs, markers.pos.length / 3) : null,
      },
      out: buf.pos,
      cam: { yaw: Math.PI, pitch: 0.24, distance: 2.7 },
      center: [0, -400, 0], radius: 900, fov: 0.85,
    };
    const flags = { cullBackfaces: true, cullFrontFace: 'cw', semiTwoPass: true,
      primLink: window.__psxDanceLink !== false };
    if (!takeRenderer(view, rt.play_mg_dance_body_vram(), buf, flags)) return null;
    return sc;
  }

  /* This frame's index list and placements for the record path: each
   * record's kept triangles (the span cut, `play_mg_dance_env_visible_indices`
   * / `play_mg_dance_marker_visible_indices`) as one run under its own
   * placement, the hall's records in the window's draw order, then the
   * marker block's, then the bodies under the identity - every textured
   * run first, then every untextured one. */
  function recordIndices(rt, view, sc) {
    const hall = sc.hall;
    const r = view.renderer;
    if (!r || !r.updateIndices) return;
    const live = sc.vp && sc.vp.length === 16;
    /* The smoke columns turn with the camera: this frame's placements, into
     * the arrays the draws hold. */
    if (live && typeof rt.play_mg_dance_env_turned_records === 'function') {
      const t = rt.play_mg_dance_env_turned_records();
      for (let i = 0; i + 33 <= t.length; i += 33) {
        const rec = hall.envRecs[t[i] | 0];
        if (!rec) continue;
        rec.psx.set(t.subarray(i + 1, i + 17));
        rec.clean.set(t.subarray(i + 17, i + 33));
      }
    }
    let vis = null, mvis = null, key = 'full';
    if (live && typeof rt.play_mg_dance_visible_serial === 'function') {
      /* The engine keeps this frame's subsets and moves a serial when they
       * change: the arrays cross only then. */
      key = 'serial:' + rt.play_mg_dance_visible_serial() + (r.psxMode ? ':psx' : '');
      if (key === hall.key) return;
      vis = rt.play_mg_dance_visible_env_kept();
      mvis = hall.markerIdx ? rt.play_mg_dance_visible_marker_kept() : null;
    } else if (live) {
      vis = rt.play_mg_dance_env_visible_indices();
      mvis = hall.markerIdx ? rt.play_mg_dance_marker_visible_indices() : null;
      key = `${vis.length}:${hallIndexKey(vis)}:${mvis ? mvis.length + ':' + hallIndexKey(mvis) : '-'}${r.psxMode ? ':psx' : ''}`;
    }
    if (key === hall.key) return;
    hall.key = key;
    const entries = !!(r.psxMode && r.linkEntries && r.singlePrimLink);
    const envIdx = vis || hall.envIdx;
    const mIdx = hall.markerIdx ? (mvis || hall.markerIdx) : new Uint32Array(0);
    const out = new Uint32Array(envIdx.length + mIdx.length + hall.castLen);
    const draws = [];
    let w = 0;
    /* The window draws each record's textured half in its textured list
     * and its untextured half in its colour list, and links every
     * textured draw ahead of every colour draw (`Renderer::link_bases`
     * with no ranks staged): so all the textured runs - the hall's records,
     * the marker block's, the bodies' - then all the untextured ones, in
     * the same record order. A triangle's half is its first vertex's flag
     * (alpha under 128 = untextured, as `semiPrimOrder` splits them). */
    const flat = hall.flat;
    const untex = (v) => !!(flat && flat.length && flat[v * 4 + 3] < 128);
    const emit = (idx, recs, owner, base, textured) => {
      const counts = new Uint32Array(recs.length);
      for (let i = 0; i + 2 < idx.length; i += 3) {
        const k = owner[idx[i]];
        if (k >= 0 && untex(idx[i] + base) !== textured) counts[k] += 3;
      }
      const at = new Uint32Array(recs.length);
      for (let k = 0; k < recs.length; k++) {
        at[k] = w;
        if (counts[k]) draws.push({ start: w, count: counts[k], psx: recs[k].psx, clean: recs[k].clean,
          cell: recs[k].cell, word: recs[k].word });
        w += counts[k];
      }
      for (let i = 0; i + 2 < idx.length; i += 3) {
        const k = owner[idx[i]];
        if (k < 0 || untex(idx[i] + base) === textured) continue;
        const o = at[k];
        out[o] = idx[i] + base; out[o + 1] = idx[i + 1] + base; out[o + 2] = idx[i + 2] + base;
        at[k] = o + 3;
      }
    };
    const castIdx = hall.full.subarray(0, hall.castLen);
    if (entries) {
      /* A frame drawn by entry links the bodies first, each as its model's
       * walk emits it, then the actors (the marker block), then the hall's
       * cells, a record's textured half ahead of its untextured one. */
      out.set(castIdx, 0);
      w = castIdx.length;
      draws.push({ start: 0, count: w, psx: IDENTITY_MODEL, clean: IDENTITY_MODEL, cell: false, word: 1 });
      const each = (idx, recs, owner, base) => {
        const runs = [];
        recs.forEach((rec, k) => { runs[k] = [[], []]; });
        for (let i = 0; i + 2 < idx.length; i += 3) {
          const k = owner[idx[i]];
          if (k >= 0) runs[k][untex(idx[i] + base) ? 1 : 0].push(i);
        }
        recs.forEach((rec, k) => {
          const from = w;
          for (const i of runs[k][0].concat(runs[k][1])) {
            out[w++] = idx[i] + base; out[w++] = idx[i + 1] + base; out[w++] = idx[i + 2] + base;
          }
          if (w > from) draws.push({ start: from, count: w - from, psx: rec.psx, clean: rec.clean, cell: rec.cell, word: rec.word });
        });
      };
      if (hall.markerIdx) each(mIdx, hall.markerRecs, hall.markerOwner, sc.markerBase);
      each(envIdx, hall.envRecs, hall.envOwner, hall.envBase);
    } else {
      for (const textured of [true, false]) {
        emit(envIdx, hall.envRecs, hall.envOwner, hall.envBase, textured);
        if (hall.markerIdx) emit(mIdx, hall.markerRecs, hall.markerOwner, sc.markerBase, textured);
        const from = w;
        for (let i = 0; i + 2 < castIdx.length; i += 3) {
          if (untex(castIdx[i]) === textured) continue;
          out[w++] = castIdx[i]; out[w++] = castIdx[i + 1]; out[w++] = castIdx[i + 2];
        }
        if (w > from) draws.push({ start: from, count: w - from, psx: IDENTITY_MODEL, clean: IDENTITY_MODEL, cell: false, word: 1 });
      }
    }
    r.singleFarRange = null;
    r.singleDraws = draws;
    r.updateIndices(w === out.length ? out : out.subarray(0, w));
  }

  const IDENTITY_MODEL = new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);

  /* `o` added to every vertex of `pos[from..to)` (`[x, y, z]` triples). */
  function addOrigin(pos, from, to, o) {
    for (let i = from; i < to; i += 3) {
      pos[i] += o[0]; pos[i + 1] += o[1]; pos[i + 2] += o[2];
    }
  }

  /* The hall under the engine camera draws only the triangles the PSX GPU
   * would: one spanning more than 1023 x 511 screen pixels is refused whole.
   * The marker block is cut the same way: it carries the animated hall
   * props, and the stage-entrance curtain among them spans the whole frame
   * from behind on the camera track's far poses, which retail's GPU refuses
   * and the native window cuts. The subsets are the engine's
   * (`play_mg_dance_env_visible_indices`, `play_mg_dance_marker_visible_indices`,
   * the `dance_venue::psx_gpu_visible_indices` kernel the native window cuts
   * its hall, tiles and props with); swapped in only when they change. */
  function hallIndexKey(a) {
    let h = 0x811c9dc5 ^ a.length;
    for (let i = 0; i < a.length; i++) h = Math.imul(h ^ a[i], 0x01000193);
    return h >>> 0;
  }

  function hallIndices(rt, view, sc) {
    if (sc.hall && sc.hall.records) {
      recordIndices(rt, view, sc);
      return;
    }
    const hall = sc.hall;
    const r = view.renderer;
    if (!hall || !r || !r.updateIndices
      || typeof rt.play_mg_dance_env_visible_indices !== 'function') return;
    const vis = sc.vp && sc.vp.length === 16 ? rt.play_mg_dance_env_visible_indices() : null;
    const mvis = vis && sc.markerBase >= 0 && typeof rt.play_mg_dance_marker_visible_indices === 'function'
      ? rt.play_mg_dance_marker_visible_indices() : null;
    const key = vis ? `${vis.length}:${hallIndexKey(vis)}:${mvis ? mvis.length + ':' + hallIndexKey(mvis) : '-'}` : 'full';
    if (key === hall.key) return;
    hall.key = key;
    const envIdx = vis || hall.full.subarray(hall.castLen, hall.end).map(i => i - hall.base);
    const tail = mvis ? mvis.length : hall.full.length - hall.end;
    const out = new Uint32Array(hall.castLen + envIdx.length + tail);
    out.set(hall.full.subarray(0, hall.castLen), 0);
    /* The hall's mean-linked triangles, then its farthest-corner ones (a
     * triangle belongs to the record its first vertex does), whose run the
     * renderer draws under link word 2 (`singleFarRange`). */
    let w = hall.castLen;
    const farV = hall.farV >= 0 ? hall.farV : Infinity;
    for (let i = 0; i < envIdx.length; i += 3) {
      if (envIdx[i] >= farV) continue;
      out[w++] = envIdx[i] + hall.base; out[w++] = envIdx[i + 1] + hall.base; out[w++] = envIdx[i + 2] + hall.base;
    }
    const farStart = w;
    for (let i = 0; i < envIdx.length; i += 3) {
      if (envIdx[i] < farV) continue;
      out[w++] = envIdx[i] + hall.base; out[w++] = envIdx[i + 1] + hall.base; out[w++] = envIdx[i + 2] + hall.base;
    }
    r.singleFarRange = w > farStart ? [farStart, w - farStart] : null;
    const at = hall.castLen + envIdx.length;
    if (mvis) {
      for (let i = 0; i < mvis.length; i++) out[at + i] = mvis[i] + sc.markerBase;
    } else {
      out.set(hall.full.subarray(hall.end), at);
    }
    r.updateIndices(out);
  }

  /* Pose this frame through the engine surface and build on first sight. */
  function danceSceneFrame(rt, view) {
    /* PSX mode places the bodies where the GTE puts them (the native
     * window's placement); `window.__psxFloatDance = true` keeps the f32
     * pose, the native `LEGAIA_DIAG_FLOAT_DANCE` probe. */
    if (view && view.psxRender && !window.__psxFloatDance
        && typeof rt.play_mg_dance_scene_frame_placed === 'function') {
      return rt.play_mg_dance_scene_frame_placed(true);
    }
    return typeof rt.play_mg_dance_scene_frame === 'function'
      ? rt.play_mg_dance_scene_frame() : -1;
  }

  /* PSX mode's animated props (the light beams and their fixtures): each
   * corner through its object's own GTE registers, already in world space, so
   * its record draws under the identity - the native window's
   * `VenueDraw::posed_gte` pose. A new scene is built when the mode changes, so
   * a record never has to take its placement back. */
  function dancePropsThroughGte(rt, sc) {
    if (typeof rt.play_mg_dance_props_through_gte !== 'function') return;
    const w = rt.play_mg_dance_props_through_gte();
    for (let i = 0; i + 3 <= w.length;) {
      const rec = sc.hall.markerRecs[w[i] | 0];
      const first = w[i + 1] | 0, count = w[i + 2] | 0;
      i += 3;
      if (rec) {
        sc.out.set(w.subarray(i, i + count * 3), (sc.markerBase + first) * 3);
        rec.psx.set(IDENTITY_MODEL);
      }
      i += count * 3;
    }
  }

  function danceFrame(rt, view, skipDraw) {
    let sc = S.scene;
    const gen = danceSceneFrame(rt, view);
    /* A new generation is a new cast (another mode's floor), and PSX mode
     * stages the hall's colours its own way (danceFlat): rebuild. */
    const psx = !!(view.renderer && view.renderer.psxMode);
    if (gen >= 0 && (!sc || sc.gen !== gen || sc.psxFlat !== psx)) {
      sc = danceBuild(rt, view, gen);
      if (sc) sc.psxFlat = psx;
      S.scene = sc;
    }
    if (sc && gen >= 0) {
      const cp = rt.play_mg_dance_scene_positions();
      sc.out.set(cp, 0);
      if (sc.world) addOrigin(sc.out, 0, cp.length, sc.world);
      if (sc.worldPos) {
        /* The record path: the bodies in world space in both buffers, the
         * marker block local in the drawn one and placed in the keyed one. */
        sc.worldPos.set(sc.out.subarray(0, cp.length), 0);
        if (sc.markerBase >= 0) {
          const mw = rt.play_mg_dance_marker_step(1);
          const ml = rt.play_mg_dance_marker_local_positions();
          if (mw.length && ml.length === mw.length) {
            sc.out.set(ml, sc.markerBase * 3);
            sc.worldPos.set(mw, sc.markerBase * 3);
            addOrigin(sc.worldPos, sc.markerBase * 3, sc.markerBase * 3 + mw.length, sc.world);
            if (psx) dancePropsThroughGte(rt, sc);
          }
        }
      } else if (sc.markerBase >= 0) {
        const mp = rt.play_mg_dance_marker_step(1);
        if (mp.length) {
          sc.out.set(mp, sc.markerBase * 3);
          if (sc.world) addOrigin(sc.out, sc.markerBase * 3, sc.markerBase * 3 + mp.length, sc.world);
        }
      }
    }
    /* The hall's ambient tree repaints its palettes and strips every frame. */
    if (typeof rt.play_mg_dance_ambient_step_rows === 'function' && view.renderer) {
      /* Only the rows the tree wrote, where the texture still holds the
       * hall's image; else the whole image, as a view of the engine's own
       * (no megabyte copied onto the JS heap per frame). */
      const rows = rt.play_mg_dance_ambient_step_rows();
      const r = view.renderer;
      if (rows.length === 2 && !(r.uploadVramRows
        && r.uploadVramRows(rt.play_mg_dance_ambient_rows_view(rows[0], rows[1]), rows[0], 'dance'))) {
        r.uploadVram(rt.play_mg_dance_ambient_rows_view(0, 512), 'dance');
      }
    } else if (typeof rt.play_mg_dance_ambient_step === 'function' && view.renderer) {
      const vram = rt.play_mg_dance_ambient_step();
      if (vram.length) view.renderer.uploadVram(vram);
    }
    if (skipDraw) return;
    /* The hall frames through the dance entry's own camera (FUN_801CEF54's
     * staged pose, from the engine kernel the native window draws with). */
    if (sc && typeof rt.play_mg_dance_venue_vp === 'function' && view.renderer) {
      const c = view.renderer.canvas;
      const aspect = c.width / Math.max(c.height, 1);
      sc.vp = sc.world ? rt.play_mg_dance_venue_vp_world(aspect) : rt.play_mg_dance_venue_vp(aspect);
    }
    if (sc) hallIndices(rt, view, sc);
    if (sc && sc.vp && sc.vp.length === 16) stageGteCamera(rt, view);
    if (sc) renderScene(view, sc); else clearGl(view);
  }

  /* ================================================================== */
  /* Fishing prize exchange. The sub-screen is ENGINE state
   * (`World::minigames.fishing_exchange`) the HUD compose draws on the
   * canvas every frame it is open - the same screen the native window draws
   * - and this click panel is only its input surface: the button toggles it
   * through the shared input kernel (`play_fishing_exchange_input`), the
   * venue tabs switch its page, and a row's Trade button puts the cursor on
   * it and confirms it (`play_fishing_prize_buy`), which opens the quantity
   * picker as the pad does. The picker's and the confirm's buttons are the
   * same kernel's keys (left / right, confirm, cancel, up), so a buy is the
   * confirm's Yes on this page as on the pad. Retail reaches the exchange
   * through the hub menu's row; the page offers it as a button beside the
   * frame too. */

  function ensurePrizePanel(view) {
    if (S.prize) return S.prize;
    const ov = view.menuOverlay;
    if (!ov || !ov.parentNode) return null;
    const wrap = ov.parentNode;
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.id = 'play-fishing-prizes-btn';
    btn.textContent = 'Prize exchange';
    /* Bottom-left: the top-right corner is the fishing HUD's own lure
     * counter (`Left: N`), which a corner button there covered. */
    btn.style.cssText = 'position:absolute;bottom:8px;left:8px;z-index:3;font:600 12px/1 system-ui,sans-serif;'
      + 'padding:6px 10px;border-radius:6px;border:1px solid #6c7a90;background:#1b2230;color:#e8ecf3;'
      + 'cursor:pointer;display:none;';
    const panel = document.createElement('div');
    panel.id = 'play-fishing-prizes';
    panel.style.cssText = 'position:absolute;bottom:40px;left:8px;z-index:3;width:300px;max-height:70%;overflow:auto;'
      + 'font:12px/1.4 system-ui,sans-serif;background:rgba(12,16,24,0.94);color:#e8ecf3;'
      + 'border:1px solid #6c7a90;border-radius:8px;padding:10px;display:none;';
    wrap.appendChild(btn);
    wrap.appendChild(panel);
    const p = { btn, panel, open: false, venue: 0, rt: null, dialog: '' };
    btn.addEventListener('click', () => {
      /* Toggle the engine's sub-screen; the panel follows it (prizeFrame). */
      if (p.rt && typeof p.rt.play_fishing_exchange_input === 'function') {
        try { p.rt.play_fishing_exchange_input(0); } catch (e) { /* refused */ }
        syncPrizeOpen(p);
      } else {
        p.open = !p.open;
      }
      renderPrizePanel(p);
    });
    S.prize = p;
    return p;
  }

  /* Mirror the engine's open / venue state into the panel. Returns true when
   * it changed (the panel then re-renders). A bundle predating the export
   * keeps the panel's own flag. */
  function syncPrizeOpen(p) {
    const rt = p.rt;
    if (!rt || typeof rt.play_fishing_exchange_state_json !== 'function') return false;
    const st = parse(() => rt.play_fishing_exchange_state_json());
    if (!st) return false;
    const open = !!st.open;
    const venue = open ? (st.venue | 0) : p.venue;
    /* The picker's and the confirm's words, so a pad press on the canvas
     * re-renders the panel's controls too. */
    const dialog = open ? [st.screen, st.row, st.qty, st.max, st.cost, st.yes].join(',') : '';
    const changed = open !== p.open || venue !== p.venue || dialog !== p.dialog;
    p.open = open;
    p.venue = venue;
    p.dialog = dialog;
    p.state = st;
    return changed;
  }

  /* One key of the exchange's screens through the shared kernel. */
  function prizeKey(p, code) {
    if (!p.rt || typeof p.rt.play_fishing_exchange_input !== 'function') return;
    try { p.rt.play_fishing_exchange_input(code); } catch (e) { /* refused */ }
    syncPrizeOpen(p);
    renderPrizePanel(p);
  }

  function renderPrizePanel(p) {
    const rt = p.rt;
    p.panel.style.display = p.open ? 'block' : 'none';
    if (!p.open || !rt) return;
    const data = parse(() => rt.play_fishing_prizes_json(p.venue));
    const h = [];
    const tab = (v, label) => `<button type="button" data-venue="${v}" style="margin-right:6px;padding:3px 8px;`
      + `border-radius:4px;border:1px solid #6c7a90;background:${p.venue === v ? '#3a4d6e' : '#1b2230'};`
      + `color:#e8ecf3;cursor:pointer">${label}</button>`;
    h.push('<div style="margin-bottom:6px">' + tab(0, 'Buma') + tab(1, 'Vidna')
      + '<button type="button" data-close="1" style="float:right;padding:3px 8px;border-radius:4px;'
      + 'border:1px solid #6c7a90;background:#1b2230;color:#e8ecf3;cursor:pointer">Close</button></div>');
    const st = p.state || {};
    const btnCss = 'padding:2px 8px;border-radius:4px;border:1px solid #6c7a90;background:#1b2230;'
      + 'color:#e8ecf3;cursor:pointer;margin-right:6px';
    if (data && (st.screen === 'quantity' || st.screen === 'confirm')) {
      const r = data.rows[st.row | 0] || { name: '?' };
      h.push(`<div style="margin-bottom:6px"><b>${r.name}</b>: ${st.qty} of ${st.max}, `
        + `${st.cost} points</div>`);
      if (st.screen === 'quantity') {
        h.push(`<button type="button" data-key="5" style="${btnCss}">-</button>`
          + `<button type="button" data-key="6" style="${btnCss}">+</button>`
          + `<button type="button" data-key="4" style="${btnCss}">Trade</button>`
          + `<button type="button" data-key="7" style="${btnCss}">Back</button>`);
      } else {
        h.push('<div style="margin-bottom:6px">Are you sure?</div>'
          + `<button type="button" data-yes="1" style="${btnCss}">Yes</button>`
          + `<button type="button" data-key="7" style="${btnCss}">No</button>`);
      }
    } else if (!data) {
      h.push('<div>The exchange pages could not be read from this disc.</div>');
    } else {
      h.push(`<div style="margin-bottom:6px"><b>${data.points}</b> points</div>`);
      h.push('<table style="width:100%;border-collapse:collapse">');
      data.rows.forEach((r, i) => {
        const tag = r.one_time ? (r.available ? 'one-time' : 'sold / n/a') : 'each';
        h.push(`<tr style="opacity:${r.available ? 1 : 0.5}"><td style="padding:2px 4px">${r.name}</td>`
          + `<td style="padding:2px 4px;text-align:right">${r.price} pts</td>`
          + `<td style="padding:2px 4px">${tag} (own ${r.owned})</td>`
          + `<td style="padding:2px 4px"><button type="button" data-buy="${i}" ${r.available ? '' : 'disabled'} `
          + 'style="padding:2px 8px;border-radius:4px;border:1px solid #6c7a90;background:#1b2230;color:#e8ecf3;'
          + 'cursor:pointer">Trade</button></td></tr>');
      });
      h.push('</table>');
    }
    p.panel.innerHTML = h.join('');
    p.panel.querySelectorAll('button[data-venue]').forEach(b => b.addEventListener('click', () => {
      const want = +b.dataset.venue;
      if (want !== p.venue && typeof rt.play_fishing_exchange_input === 'function') {
        try { rt.play_fishing_exchange_input(3); } catch (e) { /* refused */ }
        syncPrizeOpen(p);
      } else {
        p.venue = want;
      }
      renderPrizePanel(p);
    }));
    p.panel.querySelectorAll('button[data-buy]').forEach(b => b.addEventListener('click', () => {
      try { rt.play_fishing_prize_buy(p.venue, +b.dataset.buy); } catch (e) { /* refused */ }
      syncPrizeOpen(p);
      renderPrizePanel(p);
    }));
    p.panel.querySelectorAll('button[data-key]').forEach(b => b.addEventListener('click', () => {
      prizeKey(p, +b.dataset.key);
    }));
    const yes = p.panel.querySelector('button[data-yes]');
    if (yes) yes.addEventListener('click', () => {
      /* The confirm opens on No: Up to Yes, then confirm. */
      if (!(p.state && p.state.yes)) {
        try { rt.play_fishing_exchange_input(1); } catch (e) { /* refused */ }
      }
      prizeKey(p, 4);
    });
    const close = p.panel.querySelector('button[data-close]');
    if (close) close.addEventListener('click', () => {
      if (typeof rt.play_fishing_exchange_input === 'function') {
        try { rt.play_fishing_exchange_input(0); } catch (e) { /* refused */ }
        syncPrizeOpen(p);
      } else {
        p.open = false;
      }
      renderPrizePanel(p);
    });
  }

  function prizeFrame(rt, view) {
    if (typeof rt.play_fishing_active !== 'function' || typeof rt.play_fishing_prizes_json !== 'function') return;
    const p = ensurePrizePanel(view);
    if (!p) return;
    p.rt = rt;
    let active = false;
    try { active = !!rt.play_fishing_active(); } catch (e) { active = false; }
    p.btn.style.display = active ? 'block' : 'none';
    if (!active && p.open) { p.open = false; renderPrizePanel(p); return; }
    if (syncPrizeOpen(p)) renderPrizePanel(p);
  }

  /* ================================================================== */
  /* Status caption. The engine's minigame status rows (`minigame_status` -
   * the port's readout of the rules state and the key hints, not retail
   * chrome) are exported as strings (`play_mg_caption_json`): the game, and
   * its rows in reading order, each a `kind` ("readout" | "hint") and its
   * clauses. They are shown in the strip under the canvas, where they wrap,
   * and are never drawn in the frame - the games' chrome draws over this
   * page's text layer and would cover them. The strip rides the fullscreen
   * presentation (it sits inside the fullscreened element, under the
   * picture).
   *
   * The strip is hidden outside a minigame. Inside one it keeps its place
   * even on a frame with no rows, so the controls under it do not jump each
   * time a phase puts rows up or takes them down. */
  const CAP = { el: null, shown: null };

  function captionSync(rt) {
    if (!CAP.el) CAP.el = document.getElementById('play-mg-caption');
    const el = CAP.el;
    if (!el || typeof rt.play_mg_caption_json !== 'function') return;
    let json;
    try { json = rt.play_mg_caption_json(); } catch (e) { return; }
    if (json === CAP.shown) return;
    CAP.shown = json;
    let cap = null;
    try { cap = JSON.parse(json); } catch (e) { cap = null; }
    const rows = (cap && cap.game && cap.rows) || [];
    el.hidden = !(cap && cap.game);
    el.classList.toggle('is-empty', !rows.length);
    el.textContent = '';
    for (const r of rows) {
      const line = document.createElement('div');
      line.className = 'play-mg-line' + (r.kind === 'readout' ? ' is-bright' : '');
      for (const clause of r.clauses) {
        const span = document.createElement('span');
        span.textContent = clause;
        line.appendChild(span);
      }
      el.appendChild(line);
    }
  }

  /* ================================================================== */

  function teardown(rt, view) {
    /* The hall's ambient tree comes off the world on the first call outside a
     * dance: the field's own tree, its stagers and the frame step go back. Past
     * the last danceFrame nothing else asks. */
    if (S.game === 'dance' && typeof rt.play_mg_dance_ambient_step === 'function') {
      rt.play_mg_dance_ambient_step();
    }
    if (S.game && (S.game !== 'slot' || S.slotVram)) releaseRenderer(rt, view);
    S.slotVram = false;
    S.game = null;
    S.gen = -1;
    S.scene = null;
  }

  function build(rt, view, info) {
    S.game = info.game;
    S.gen = info.gen;
    S.scene = null;
    if (info.game === 'slot') return;
    /* The pond builds off the scene host's own disc index, not the art. */
    if (info.game === 'fishing') return;
    if (!info.art) return;
    try {
      if (info.game === 'muscle') S.scene = muscleBuild(rt, view);
      else if (info.game === 'baka') S.scene = bakaBuild(rt, view);
      else if (info.game === 'dance') S.scene = danceBuild(rt, view, danceSceneFrame(rt, view));
    } catch (e) {
      try { console.warn('play-minigames: scene build failed', e); } catch (_) { /* no console */ }
      S.scene = null;
    }
  }

  /* One frame. Returns true when a minigame owns the 3D view. */
  function frame(rt, view, skipDraw) {
    if (!rt || !view || typeof rt.play_mg_game_json !== 'function') return false;
    prizeFrame(rt, view);
    captionSync(rt);
    const info = parse(() => rt.play_mg_game_json());
    if (!info || !info.game) {
      if (S.game) teardown(rt, view);
      if (typeof rt.play_mg_take_vram_restore === 'function' && rt.play_mg_take_vram_restore()
          && view.renderer && typeof rt.field_vram_bytes === 'function') {
        try { view.renderer.uploadVram(rt.field_vram_bytes()); } catch (e) { /* keep going */ }
      }
      return false;
    }
    if (info.game !== S.game || info.gen !== S.gen) {
      if (S.game) teardown(rt, view);
      build(rt, view, info);
    }
    if (view.renderer) view.renderer.keepTwins = !!rt.retail_mode();
    try {
      if (info.game === 'slot') slotFrame(rt, view, skipDraw);
      else if (info.game === 'muscle') muscleFrame(rt, view, skipDraw);
      else if (info.game === 'baka') bakaFrame(rt, view, skipDraw);
      else if (info.game === 'dance') danceFrame(rt, view, skipDraw);
      else if (info.game === 'fishing') fishingFrame(rt, view, skipDraw);
    } catch (e) {
      try { console.warn('play-minigames: frame failed', e); } catch (_) { /* no console */ }
      if (!skipDraw) clearGl(view);
    }
    return true;
  }

  window.LegaiaPlayMinigames = {
    frame,
    /* The dome's hub screens, after the frame's screen primitives. */
    drawHub,
    /* Which game owns the view (`null` outside one). */
    active: () => S.game,
    /* The fishing prize-exchange panel, for a page control that wants to
     * open it directly. */
    openPrizes(rt, view) {
      const p = ensurePrizePanel(view);
      if (!p) return;
      p.rt = rt; p.open = true; renderPrizePanel(p);
    },
  };
})();
