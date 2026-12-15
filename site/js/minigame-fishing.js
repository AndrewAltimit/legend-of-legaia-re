/* Fishing - the retail presentation layer.
 *
 * Everything simulated here is the game's own machinery, decoded from the
 * visitor's disc at runtime by `LegaiaMinigames`
 * (crates/web-minigames/src/fishing_web.rs + fishing_scene_web.rs):
 *
 *   - the RULES are the ported retail loop (engine-fishing::fishing): the
 *     casting-power oscillator, the per-frame band roll and its cutoffs, the
 *     four reel-cadence gesture templates read out of the overlay rodata
 *     (a match stores its template id AS the cast band and fires the
 *     "Good!" splash), the strike-credit roll, the venue-hardwired band-4
 *     gate behind each pond's rarest fish, the spawn-table species lookup
 *     (lure row x band column), the tension tug-of-war and the catch
 *     scoring into the persistent point pool;
 *   - the 3D STAGE is the fishing venue's own field scene (the `other1`
 *     bundle: the pond, pier and shore props assembled through the shared
 *     field-scene kernel) with the party's real field bodies on the shore
 *     where the overlay's setup seats them (engine-core
 *     fishing_venue::party_placements: the lead playing his party-bank
 *     idle, the other two their venue-bank clips), framed through the
 *     venue camera the same kernel composes (venue_camera_view);
 *   - the HUD layout is the ported overlay draw list
 *     (engine-ui::fishing): the persistent best/points rows, the catch
 *     readouts, the depth/tension/power gauge bars with the retail fill
 *     arithmetic and colour ramps, and the five banner animators on their
 *     traced slide/hold/fade ramps.
 *
 * The HUD's sprite half (plates, digits, gauge caps, banners) is the
 * overlay's own sprite table cut from the venue's HUD page, rasterised by
 * the engine; without it, glyph ids fall back to labelled text.
 * The LURE sits where the session's lure is (`lure_pos`, the engine's lure
 * actor through its flight, in-water move, sink and the fish's swim).
 * Approximated (the page's note says so): the lure is drawn as a 2D bobber
 * at that point's projection, and each effect part as a placeholder mark at the seat the engine
 * gives it (the catch bursts come from the shared shore-actor step,
 * `fishing_venue::tick_venue_actors`). The ambient ripples are the overlay's
 * own ring parts, run through the move VM by the same step and drawn as
 * the engine projects them. The LINE is the
 * engine's: `fishing_line_json` hands back retail's packet (the rod end is the rod actor's projected tip, the pair is
 * clipped by the ported FUN_801D56E4, the Gouraud end colours are the
 * packet's) given the session's lure, on the water plane, as the fish end.
 */
window.MgFishing = (function () {
  'use strict';

  const SCALE = 2;                    /* retail 320x240 -> 640x480 canvas */
  const A2R = (Math.PI * 2) / 4096;   /* PSX angle units -> radians */

  /* Labels for the undecoded HUD glyph ids (the one non-retail asset - the
   * fishing sprite page - substituted by text; ids from engine-ui::fishing). */
  const GLYPH_LABEL = {
    0x1a: 'BEST',   0x1c: 'POINTS',
    0x0b: 'LINE',   0x10: 'm',
    0x0a: 'CAST',   0x0e: 'POWER %',
    0x08: 'DEPTH',  0x09: 'TENSION',
    /* banner glyphs (the slide/hold/fade ramps are the traced ones) */
    0x07: 'HIT!!',  0x0d: 'GET!!',  0x19: 'MISS',  0x0c: '—',
    0x416: 'Good!', 0x816: '',      /* splash pair draws as one label */
  };
  const CAPTION_TEXT = {
    lure0: 'Light Lure', lure1: 'Normal Lure', lure2: 'Heavy Lure',
    lures_left: 'Lures', lure_suffix: 'left',
  };

  function create(api, canvas, glCanvas) {
    const g = canvas.getContext('2d');
    g.imageSmoothingEnabled = false;

    let scene = null;      /* the 3D stage (null = flat fallback) */
    let splashT = 0;       /* splash burst frames left */

    /* ------------- the 3D stage ------------- */

    /* The shore party and its camera are retail's own: the overlay's setup
     * spawns three actors on the venue's anchor tile (the lead, the second
     * member 0x60 to his right, the third 0x60 to his left and 0x40 nearer
     * the camera), and frames them through the venue camera - behind the
     * party, looking with them across the water. The seats come from
     * `fishing_party_json` (engine-core fishing_venue::party_placements) and
     * the frame from `fishing_venue_vp`: the venue's scripted camera, which
     * dollies out over the water on the cast, holds the in-water view through
     * the fight and turns to the catch close-up and showcase. Retail gives the
     * player no camera control in the fishing mode, so neither does the page:
     * there is no drag, wheel or double-click on the stage. */
    function facingOf(anchor) {
      return [-Math.sin(anchor.yaw || 0), -Math.cos(anchor.yaw || 0)];
    }

    /* Re-seat the party + camera for a venue (also the initial framing). */
    function applyVenue(venue) {
      const b = scene;
      if (!b) return;
      b.venue = venue;
      /* The sky backdrop follows the venue camera (FUN_801D24EC's strip,
       * engine-core fishing_scene::sky_mesh). */
      if (b.skyBase >= 0 && api.fishing_sky_positions) {
        const sp = api.fishing_sky_positions(venue);
        if (sp.length) {
          b.base.set(sp, b.skyBase * 3);
          b.out.set(sp, b.skyBase * 3);
          b.renderer.updatePositions(b.out);
        }
      }
      let seats = [];
      try { seats = JSON.parse(api.fishing_party_json(venue)) || []; } catch (_) { seats = []; }
      for (let i = 0; i < b.members.length; i++) {
        const s = seats[i];
        if (!s) continue;
        b.members[i].anchor = { x: s.x, y: s.y, z: s.z, yaw: s.facing * A2R };
        b.members[i].rate = s.rate || 16;
        b.members[i].step = s.step || b.members[i].rate;
      }
      const lead = b.members.length ? b.members[0].anchor : { x: 0, y: 0, z: 0, yaw: 0 };
      b.anchor = Object.assign({}, lead);
      const [fx, fz] = facingOf(b.anchor);
      b.defCam = { yaw: -lead.yaw, pitch: 0.22, distance: 0.55 };
      b.cam = Object.assign({}, b.defCam);
      b.center = [
        b.anchor.x + fx * 700,
        b.anchor.y - 350,
        b.anchor.z + fz * 700,
      ];
    }

    function build3D() {
      if (!glCanvas || !window.TmdRenderer) return null;
      if (!api.fishing_scene_ready || !api.fishing_scene_ready()) return null;
      const info = JSON.parse(api.fishing_scene_info_json());
      if (!info) return null;

      const env = {
        pos: api.fishing_scene_positions(),
        uvs: api.fishing_scene_uvs(),
        ct: api.fishing_scene_cba_tsb(),
        idx: api.fishing_scene_indices(),
        flat: api.fishing_scene_flat_rgba(),
      };
      if (!env.pos.length) return null;

      /* The shore party, lead first: each member's body + the clip it plays
       * (the lead his party-bank idle, the other two their venue-bank clips). */
      const count = api.fishing_party_count ? api.fishing_party_count() : 0;
      const bodies = [];
      for (let m = 0; m < count; m++) {
        const dims = api.fishing_player_idle_dims(m);
        bodies.push({
          pos: api.fishing_player_positions(m),
          uvs: api.fishing_player_uvs(m),
          ct: api.fishing_player_cba_tsb(m),
          idx: api.fishing_player_indices(m),
          oid: api.fishing_player_object_ids(m),
          flat: api.fishing_player_flat_rgba(m),
          clip: (dims[0] && dims[1])
            ? { frames: api.fishing_player_idle_frames(m), parts: dims[0], frameCount: dims[1] }
            : null,
        });
      }

      /* Combined buffer: [member verts...][env verts]; only the member spans
       * are re-posed per frame. */
      let pCount = 0;
      for (const bd of bodies) pCount += bd.pos.length / 3;
      const eCount = env.pos.length / 3;
      /* The sky backdrop: retail's screen-space strip as world-space
       * stand-ins behind the whole venue (engine-core fishing_scene). */
      const sky = api.fishing_sky_positions ? {
        pos: api.fishing_sky_positions(0),
        uvs: api.fishing_sky_uvs(),
        ct: api.fishing_sky_cba_tsb(),
        flat: api.fishing_sky_flat_rgba(),
        idx: api.fishing_sky_indices(),
      } : null;
      const sCount = sky && sky.pos.length ? sky.pos.length / 3 : 0;
      /* The landed fish: the venue's ten catch bodies (engine
       * fishing_catch::CatchBodies), re-posed every frame - the landed
       * species lifted through the close-up or hung on the plate, the rest
       * collapsed onto one point. */
      const fish = api.fishing_catch_positions ? {
        pos: api.fishing_catch_positions(),
        uvs: api.fishing_catch_uvs(),
        ct: api.fishing_catch_cba_tsb(),
        flat: api.fishing_catch_flat_rgba(),
        idx: api.fishing_catch_indices(),
      } : null;
      const fCount = fish && fish.pos.length ? fish.pos.length / 3 : 0;
      const total = pCount + eCount + sCount + fCount;
      const pos = new Float32Array(total * 3);
      const uvs = new Uint8Array(total * 2);
      const ct = new Uint16Array(total * 2);
      const flat = new Uint8Array(total * 4);
      const idxArr = [];
      const members = [];
      let base = 0;
      for (const bd of bodies) {
        const n = bd.pos.length / 3;
        pos.set(bd.pos, base * 3);
        uvs.set(bd.uvs, base * 2);
        ct.set(bd.ct, base * 2);
        flat.set(bd.flat, base * 4);
        for (const ix of bd.idx) idxArr.push(ix + base);
        members.push({ base, count: n, oid: bd.oid, clip: bd.clip, cursor: 0,
                       rate: 16, anchor: { x: 0, y: 0, z: 0, yaw: 0 } });
        base += n;
      }
      pos.set(env.pos, pCount * 3);
      uvs.set(env.uvs, pCount * 2);
      ct.set(env.ct, pCount * 2);
      if (env.flat.length) flat.set(env.flat, pCount * 4);
      else flat.fill(255, pCount * 4);
      for (const ix of env.idx) idxArr.push(ix + pCount);
      const skyBase = sCount ? pCount + eCount : -1;
      if (sCount) {
        pos.set(sky.pos, skyBase * 3);
        uvs.set(sky.uvs, skyBase * 2);
        ct.set(sky.ct, skyBase * 2);
        flat.set(sky.flat, skyBase * 4);
        for (const ix of sky.idx) idxArr.push(ix + skyBase);
      }
      const catchBase = fCount ? pCount + eCount + sCount : -1;
      if (fCount) {
        pos.set(fish.pos, catchBase * 3);
        uvs.set(fish.uvs, catchBase * 2);
        ct.set(fish.ct, catchBase * 2);
        flat.set(fish.flat, catchBase * 4);
        for (const ix of fish.idx) idxArr.push(ix + catchBase);
      }
      const idx = new Uint32Array(idxArr);

      const renderer = new window.TmdRenderer(glCanvas);
      renderer.uploadVram(api.fishing_scene_vram());
      renderer.uploadMesh(pos, uvs, ct, idx, flat);
      /* The venue's water sheets / glow props are ABE prims; draw them
       * additively instead of as opaque slabs (same as the dance hall). */
      renderer.semiTwoPass = true;

      const [lo, hi] = info.aabb;
      const spanX = hi[0] - lo[0], spanZ = hi[2] - lo[2];
      const radius = Math.max(spanX, spanZ) * 0.28;
      const scene_ = {
        renderer,
        base: pos.slice(),
        out: pos,
        members,
        skyBase,
        catchBase,
        /* The walk ground's first vertex in `out`: the span the pond swell
         * re-heights each frame (engine fishing_scene::swell_ground_positions). */
        groundBase: (api.fishing_scene_ground_base && api.fishing_scene_ground_positions
          && api.fishing_scene_ground_base() >= 0)
          ? pCount + api.fishing_scene_ground_base() : -1,
        anchor: { x: 0, y: 0, z: 0, yaw: 0 },
        venue: -1,
        aabb: info.aabb,
        defCam: { yaw: 0, pitch: 0.22, distance: 0.55 },
        cam: { yaw: 0, pitch: 0.22, distance: 0.55 },
        center: [0, 0, 0],
        radius,
        fov: 0.8,
        vp: null,
      };
      return scene_;
    }

    function loadAssets() {
      try {
        /* The stage opens on Buma's bake (venue 0). */
        if (api.fishing_scene_select_venue) api.fishing_scene_select_venue(0);
        scene = build3D();
        if (scene) applyVenue(0);
      } catch (e) {
        console.warn('MgFishing: 3D stage unavailable -', e);
        scene = null;
      }
      return !!(api.fishing_pond_ready && api.fishing_pond_ready());
    }

    /* The venue camera's view-projection for this canvas (null on a build
     * without the export, which falls back to the seat framing). */
    function engineVp() {
      const b = scene;
      if (!b || !api.fishing_venue_vp) return null;
      const c = glCanvas;
      const vp = api.fishing_venue_vp(b.venue < 0 ? 0 : b.venue,
                                      c.width / Math.max(c.height, 1));
      return vp && vp.length === 16 ? Float32Array.from(vp) : null;
    }

    /* Pose each member at its seat with its clip, then render. */
    function render3D(st) {
      const b = scene;
      if (!b) return;
      let posed = false;
      /* The clips step in the actor tick (engine fishing_scene::FishingSurface):
       * once a venue game frame, by the gated step times that frame's step,
       * wrapping to 0 at the clip's last sixteenth. Before the pond runs a
       * venue frame, one vsync a redraw. */
      const steps = [];
      const count = api.fishing_venue_frame_count ? api.fishing_venue_frame_count() : 0;
      if (count > 0) {
        const seen = b.framesSeen;
        if (seen !== undefined && seen <= count) {
          for (let n = seen; n < count; n++) steps.push(api.fishing_venue_frame_step(n) || 1);
        }
        b.framesSeen = count;
      } else {
        b.framesSeen = undefined;
        steps.push(1);
      }
      for (const m of b.members) {
        if (!m.clip || !m.oid) continue;
        const c = m.clip;
        for (const s of steps) {
          m.cursor += (m.step || m.rate) * s;
          if (m.cursor >= c.frameCount * 16 - 1) m.cursor = 0;
        }
        const frame = Math.min(m.cursor >> 4, c.frameCount - 1);
        poseWorld(b.out, b.base, m.oid, c, frame, m.anchor, m.base);
        posed = true;
      }
      /* The pond swell: the water cells ride the venue's live floor ladder. */
      if (b.groundBase >= 0) {
        const g = api.fishing_scene_ground_positions();
        if (g.length) {
          b.out.set(g, b.groundBase * 3);
          posed = true;
        }
      }
      /* The sky strip follows the scripted camera (FUN_801D24EC re-projects
       * it every frame), so it is re-seated with the view. */
      if (b.skyBase >= 0 && api.fishing_sky_positions) {
        const sp = api.fishing_sky_positions(b.venue < 0 ? 0 : b.venue);
        if (sp.length) {
          b.out.set(sp, b.skyBase * 3);
          posed = true;
        }
      }
      if (b.catchBase >= 0) {
        const fp = api.fishing_catch_positions();
        if (fp.length) {
          b.out.set(fp, b.catchBase * 3);
          posed = true;
        }
      }
      if (posed) b.renderer.updatePositions(b.out);
      b.vp = engineVp();
      b.renderer.mvpOverride = b.vp;
      /* The engine projection and the fallback seat framing share one parity
       * (neither mirrors the model), so one front-face winding serves both. */
      b.renderer.render(b.cam.yaw, b.cam.pitch, b.cam.distance,
                        0, 0, b.center, b.radius, b.fov);
      b.renderer.mvpOverride = null;
    }

    /* Project a world-space point through the same MVP the 3D pass uses;
     * returns [x, y, visible] in HUD-canvas pixels. */
    function project(p) {
      const b = scene;
      if (!b) return null;
      const m = b.vp || buildMvp(b.cam.yaw, b.cam.pitch, b.cam.distance, 0, 0,
                         b.center, b.radius, canvas.width, canvas.height, b.fov);
      const x = p[0], y = p[1], z = p[2];
      const cx = m[0] * x + m[4] * y + m[8] * z + m[12];
      const cy = m[1] * x + m[5] * y + m[9] * z + m[13];
      const cw = m[3] * x + m[7] * y + m[11] * z + m[15];
      if (cw <= 0.0001) return null;
      return [
        (cx / cw + 1) / 2 * canvas.width,
        (1 - (cy / cw + 1) / 2) * canvas.height,
        true,
      ];
    }

    /* The lure's world point: the session's own lure (`lure_pos`, the
     * tracked point 0x801D9184..0x801D9188 the lure tick's tail leaves -
     * the flight, the in-water move 0x801D2C3C..0x801D2DC8, the sink and
     * the hooked fish's swim all land there), in the raw retail world
     * coordinates the stage is drawn in. `surface` zeroes the height, as
     * the line's fish end does (`sh zero,0x3a(sp)` at 0x801D3A90). A
     * stale bundle without the field gets no lure. */
    function lureWorld(st, surface) {
      const p = st && st.lure_pos;
      if (!scene || !p || p.length !== 3) return null;
      return [p[0], surface ? 0 : p[1], p[2]];
    }

    /* ------------- events from the session ------------- */

    function onEvents(events, st) {
      for (const e of events) {
        if (e.e === 'splash') {
          splashT = 40;
        } else if (e.e === 'hooked') {
          splashT = 24;
        }
      }
    }

    /* ------------- HUD drawing ------------- */

    function hudText(text, x, y, opts) {
      if (!text) return;
      opts = opts || {};
      g.save();
      g.font = (opts.bold ? 'bold ' : '') + (opts.px || 8) * SCALE + 'px monospace';
      g.textBaseline = 'middle';
      g.textAlign = opts.align || 'left';
      const a = (opts.b === undefined ? 128 : opts.b) / 128;
      g.fillStyle = opts.color || ('rgba(255,255,255,' + Math.min(1, a) + ')');
      if (opts.shadow !== false) {
        g.save();
        g.fillStyle = 'rgba(0,0,0,0.6)';
        g.fillText(text, x * SCALE + 1, y * SCALE + 1);
        g.restore();
      }
      g.fillText(text, x * SCALE, y * SCALE);
      g.restore();
    }

    /* The HUD's sprite half - plates, digits, gauge caps, banners - cut
     * from the overlay's own sprite table out of the venue's HUD page and
     * rasterised by the engine (engine-ui::fishing::sprite, the builder the play
     * hosts draw on their GPUs). Available when the table and the pond
     * decoded; the text stand-ins below then step aside. */
    let spriteCanvas = null;
    function hudSpritesReady() {
      try {
        return typeof api.fishing_hud_sprites_ready === 'function'
          && api.fishing_hud_sprites_ready();
      } catch (e) { return false; }
    }
    function drawHudSprites() {
      const W = canvas.width, H = canvas.height;
      let px;
      try { px = api.fishing_hud_rgba(W, H); } catch (e) { return; }
      if (!px || px.length !== W * H * 4) return;
      if (!spriteCanvas) spriteCanvas = document.createElement('canvas');
      if (spriteCanvas.width !== W || spriteCanvas.height !== H) {
        spriteCanvas.width = W;
        spriteCanvas.height = H;
      }
      const sg = spriteCanvas.getContext('2d');
      sg.putImageData(new ImageData(new Uint8ClampedArray(px.buffer, px.byteOffset, px.length), W, H), 0, 0);
      g.drawImage(spriteCanvas, 0, 0);
    }

    /* Draw one item of the ported HUD draw list (retail 320x240 coords).
     * `sprites`: the sprite half is drawn from the HUD page, so glyphs,
     * digits and bar frames have no text stand-in. */
    function drawHudItem(it, sprites) {
      if (sprites && (it.t === 'digit' || it.t === 'glyph')) return;
      if (it.t === 'digit') {
        /* `big`: the large digit style (16 px cells) the landed catch's
         * points draw in. */
        hudText(String(it.d), it.x, it.y, { b: it.b, bold: true, px: it.big ? 14 : 8 });
      } else if (it.t === 'count') {
        hudText(String(it.d), it.x, it.y, { b: it.b });
      } else if (it.t === 'cap') {
        const txt = (typeof it.txt === 'string') ? it.txt : (CAPTION_TEXT[it.k] || '');
        hudText(txt, it.x, it.y, { color: '#cfe0ef' });
      } else if (it.t === 'glyph') {
        const label = GLYPH_LABEL[it.id];
        if (label === undefined) return;
        const banner = it.layer === 0;
        hudText(label, it.x, it.y, {
          b: it.b,
          bold: banner,
          px: banner ? 14 : 8,
          align: banner ? 'center' : 'left',
          color: banner ? '#ffd77a' : '#9fb6c9',
        });
      } else if (it.t === 'bar') {
        const rgb = 'rgb(' + it.rgb[0] + ',' + it.rgb[1] + ',' + it.rgb[2] + ')';
        g.save();
        if (it.axis === 'h') {
          const w = (it.end_x - it.x) * SCALE, h = 8 * SCALE;
          if (!sprites) {
            g.fillStyle = 'rgba(0,0,0,0.55)';
            g.fillRect(it.x * SCALE, it.y * SCALE, w, h);
            g.strokeStyle = 'rgba(255,255,255,0.5)';
            g.strokeRect(it.x * SCALE + 0.5, it.y * SCALE + 0.5, w, h);
          }
          /* With the sprite pass up, the fill is its prim (drawn over the
           * frame, at retail's rect); this only fills the text fallback. */
          if (!sprites) {
            g.fillStyle = rgb;
            g.fillRect((it.x + 4) * SCALE, (it.y + 1) * SCALE,
                       Math.max(0, it.fill) * SCALE, h - 2 * SCALE);
          }
        } else {
          const h = (it.end_y - it.y) * SCALE, w = 8 * SCALE;
          if (!sprites) {
            g.fillStyle = 'rgba(0,0,0,0.55)';
            g.fillRect(it.x * SCALE, it.y * SCALE, w, h);
            g.strokeStyle = 'rgba(255,255,255,0.5)';
            g.strokeRect(it.x * SCALE + 0.5, it.y * SCALE + 0.5, w, h);
          }
          /* The power bar fills UPWARD from the bottom cap. */
          const fh = Math.max(0, it.fill) * SCALE;
          if (!sprites) {
            g.fillStyle = rgb;
            g.fillRect((it.x + 1) * SCALE, it.y * SCALE + h - 4 - fh,
                       w - 2 * SCALE, fh);
          }
        }
        g.restore();
      }
    }

    /* The projected line / lure / fish overlay. */
    function drawWaterOverlay(st) {
      if (!scene || !st || !st.live) return;
      const active = st.phase === 'flight' || st.phase === 'waiting'
        || st.phase === 'hooked';
      const lw = active ? lureWorld(st, false) : null;
      const lp = lw ? project(lw) : null;
      /* The line's fish end is the lure on the water plane. */
      const ls = active ? lureWorld(st, true) : null;
      const lsp = ls ? project(ls) : null;

      /* The line: retail's LINE_G2 packet from the engine, in 320x240
       * screen space - fish end = the session's lure on the water plane
       * through this page's camera, rod end = the
       * rod actor's projected tip, clipped by the ported clipper. One call a
       * frame (the engine latches the rod's yaw toward the fish off it). */
      /* The rod: the engine's rod model (the rod actor's pose, culled and
       * bucketed the way retail's primitive handlers do), faces in draw
       * order in 320x240 screen space. Faces in a farther bucket than the
       * line fill before it, the rest after (the rod's packets are the
       * earlier AddPrims, so a shared bucket draws the line first). */
      const rsx = canvas.width / 320, rsy = canvas.height / 240;
      let rodFaces = [];
      if (api.fishing_rod_json) {
        try { rodFaces = JSON.parse(api.fishing_rod_json()) || []; }
        catch (_) { rodFaces = []; }
      }
      const fillRod = (keep) => {
        for (const f of rodFaces) {
          if (!keep(f)) continue;
          const c = f.rgb;
          /* Canvas has no per-vertex colour: fill with the corner mean,
           * which is the flat colour for the rod's F3 / F4 faces. */
          const r = (c[0] + c[3] + c[6] + c[9]) >> 2;
          const gg = (c[1] + c[4] + c[7] + c[10]) >> 2;
          const b = (c[2] + c[5] + c[8] + c[11]) >> 2;
          const p = f.xy;
          g.save();
          g.fillStyle = 'rgb(' + r + ',' + gg + ',' + b + ')';
          g.beginPath();
          /* PSX quad order is (v0, v1, v2) + (v1, v2, v3): the outline is
           * v0 -> v1 -> v3 -> v2. */
          g.moveTo(p[0] * rsx, p[1] * rsy);
          g.lineTo(p[2] * rsx, p[3] * rsy);
          g.lineTo(p[6] * rsx, p[7] * rsy);
          g.lineTo(p[4] * rsx, p[5] * rsy);
          g.closePath();
          g.fill();
          g.restore();
        }
      };
      let lineOt = -1;
      if (api.fishing_line_json) {
        const sx = canvas.width / 320, sy = canvas.height / 240;
        let line = null;
        try {
          line = JSON.parse(api.fishing_line_json(
            lsp ? Math.floor(lsp[0] / sx) : 0, lsp ? Math.floor(lsp[1] / sy) : 0, !!lsp));
        } catch (_) { line = null; }
        if (line) lineOt = line.ot | 0;
        fillRod((f) => line && f.ot > lineOt);
        if (line) {
          const rgb = (c) => 'rgb(' + c[0] + ',' + c[1] + ',' + c[2] + ')';
          const ax = (line.fish[0] + 0.5) * sx, ay = (line.fish[1] + 0.5) * sy;
          const bx = (line.rod[0] + 0.5) * sx, by = (line.rod[1] + 0.5) * sy;
          const grad = g.createLinearGradient(ax, ay, bx, by);
          grad.addColorStop(0, rgb(line.fish_rgb));
          grad.addColorStop(1, rgb(line.rod_rgb));
          g.save();
          g.strokeStyle = grad;
          g.lineWidth = sx;
          g.beginPath();
          g.moveTo(ax, ay);
          g.lineTo(bx, by);
          g.stroke();
          g.restore();
        }
      }
      fillRod((f) => lineOt < 0 || f.ot <= lineOt);

      /* The result plate's line: from the top of the frame down to the
       * landed fish's tie vertex (FUN_801D5298's 0x50 packet). */
      if (api.fishing_catch_line_json) {
        let pl = null;
        try { pl = JSON.parse(api.fishing_catch_line_json()); } catch (_) { pl = null; }
        if (pl) {
          const sx = canvas.width / 320, sy = canvas.height / 240;
          const rgb = (c) => 'rgb(' + c[0] + ',' + c[1] + ',' + c[2] + ')';
          const ax = (pl.top[0] + 0.5) * sx, ay = pl.top[1] * sy;
          const bx = (pl.tie[0] + 0.5) * sx, by = (pl.tie[1] + 0.5) * sy;
          const grad = g.createLinearGradient(ax, ay, bx, by);
          grad.addColorStop(0, rgb(pl.top_rgb));
          grad.addColorStop(1, rgb(pl.tie_rgb));
          g.save();
          g.strokeStyle = grad;
          g.lineWidth = sx;
          g.beginPath();
          g.moveTo(ax, ay);
          g.lineTo(bx, by);
          g.stroke();
          g.restore();
        }
      }

      /* The bobber floats where the line meets the water once the lure is
       * under it (retail's Y is down: a positive height is below the
       * surface), and rides the lure itself while it flies. */
      const bp = lw && lw[1] > 0 ? lsp : lp;
      if (bp) {
        g.save();

        /* The bobber. */
        const bob = Math.sin(performance.now() / 300) * 2;
        g.fillStyle = st.phase === 'hooked' ? '#ff5f4a' : '#ffd0d0';
        g.beginPath();
        g.arc(bp[0], bp[1] + bob, 4, 0, Math.PI * 2);
        g.fill();
        g.fillStyle = '#f5f5f5';
        g.beginPath();
        g.arc(bp[0], bp[1] + bob - 3, 2.2, 0, Math.PI * 2);
        g.fill();

        /* The hooked fish: a shadow on the lure it rides - the session's
         * lure point, which carries the fish's swim and the sink. */
        if (st.phase === 'hooked' && lp) {
          const wig = Math.sin(performance.now() / 90) * 4;
          g.fillStyle = 'rgba(10,30,45,0.55)';
          g.beginPath();
          g.ellipse(lp[0] + wig, lp[1], 16, 5, 0, 0, Math.PI * 2);
          g.fill();
        }

        /* Splash burst frames. */
        if (splashT > 0) {
          splashT--;
          g.strokeStyle = 'rgba(255,255,255,' + (splashT / 40) + ')';
          g.lineWidth = 2;
          for (let i = 0; i < 3; i++) {
            const a = (i / 3) * Math.PI * 2 + splashT / 6;
            g.beginPath();
            g.moveTo(bp[0], bp[1]);
            g.lineTo(bp[0] + Math.cos(a) * (12 + (40 - splashT)),
                     bp[1] - Math.abs(Math.sin(a)) * (10 + (40 - splashT) / 2));
            g.stroke();
          }
        }

        g.restore();
      }
    }

    /* Placeholder letterform per effect-part sprite id. The ids and the
     * table are the engine's (legaia_engine_minigames::minigame_fx); the overlay's
     * own sprite page is not staged on this page, so a part draws as its
     * glyph the same way it does on the other two hosts. */
    const FX_GLYPH = { 11: 'GOOD!', 22: '*', 256: '~', 258: '*' };

    /* The minigame effect-part pool's live parts, in retail 320x240 coords.
     * The pool is shared with the play page and the native window; this page
     * keeps its own instance because it drives the session types directly
     * and holds no World. */
    function drawFxParts(parts) {
      if (!parts || !parts.length) return;
      for (const p of parts) {
        const glyph = FX_GLYPH[p.sprite] || '+';
        hudText(glyph, p.x, p.y, {
          color: 'rgba(255,255,204,' + Math.max(0, Math.min(1, p.fade / 255)) + ')',
          bold: true,
          align: 'center',
        });
      }
    }

    /* The lead's ambient ripples: the overlay's own ripple part records run
     * through the move VM, each a procedural ring (`fishing_ripples_json`,
     * already projected through the venue camera). Canvas has no Gouraud
     * fill, so each triangle takes its corners' mean packet colour;
     * semi-transparent packets add (the ring's texel is a system-page patch
     * this page does not stage - the fill colour is the modulation word). */
    let partsCanvas = null;
    function drawRipples() {
      /* The parts textured out of the pond's VRAM, added over the frame: the
       * pond is on the WebGL canvas below, so it is first copied under this
       * canvas's pixels. */
      if (api.fishing_ripples_rgba) {
        const PW = 320, PH = 240;
        let px = null;
        try { px = api.fishing_ripples_rgba(PW, PH); } catch (_) { px = null; }
        if (px && px.length === PW * PH * 4) {
          if (!partsCanvas) {
            partsCanvas = document.createElement('canvas');
            partsCanvas.width = PW;
            partsCanvas.height = PH;
          }
          partsCanvas.getContext('2d').putImageData(
            new ImageData(new Uint8ClampedArray(px.buffer, px.byteOffset, px.length), PW, PH), 0, 0);
          g.save();
          if (scene && glCanvas) {
            g.globalCompositeOperation = 'destination-over';
            g.drawImage(glCanvas, 0, 0, canvas.width, canvas.height);
          }
          g.globalCompositeOperation = 'lighter';
          g.imageSmoothingEnabled = false;
          g.drawImage(partsCanvas, 0, 0, canvas.width, canvas.height);
          g.restore();
        }
        return;
      }
      if (!api.fishing_ripples_json) return;
      let tris = [];
      try { tris = JSON.parse(api.fishing_ripples_json()) || []; }
      catch (_) { tris = []; }
      if (!tris.length) return;
      g.save();
      for (const t of tris) {
        const c = t.c;
        const r = Math.min(255, (c[0] + c[3] + c[6]) * 2 / 3) | 0;
        const gg = Math.min(255, (c[1] + c[4] + c[7]) * 2 / 3) | 0;
        const b = Math.min(255, (c[2] + c[5] + c[8]) * 2 / 3) | 0;
        g.globalCompositeOperation = t.semi ? 'lighter' : 'source-over';
        g.fillStyle = 'rgb(' + r + ',' + gg + ',' + b + ')';
        g.beginPath();
        g.moveTo(t.p[0] * SCALE, t.p[1] * SCALE);
        g.lineTo(t.p[2] * SCALE, t.p[3] * SCALE);
        g.lineTo(t.p[4] * SCALE, t.p[5] * SCALE);
        g.closePath();
        g.fill();
      }
      g.restore();
    }

    /* The catch white-out (FUN_801D4948's two FUN_801D7964 fades): each
     * live quad adds its colour over the pond and the HUD sprites, under the
     * text, as the play hosts' GPU pass blends it. The pond is on the WebGL
     * canvas below, so it is first copied under this canvas's own pixels;
     * a frame with no flash leaves both canvases as they are. */
    function drawCatchFlash() {
      if (!api.fishing_catch_flash_json) return;
      let quads = [];
      try { quads = JSON.parse(api.fishing_catch_flash_json()) || []; }
      catch (_) { quads = []; }
      if (!quads.length) return;
      const W = canvas.width, H = canvas.height;
      g.save();
      if (scene && glCanvas) {
        g.globalCompositeOperation = 'destination-over';
        g.drawImage(glCanvas, 0, 0, W, H);
      }
      for (const q of quads) {
        /* ABR 1 is B + F; the white-out uses no other rate. */
        g.globalCompositeOperation = q[3] === 1 ? 'lighter' : 'source-over';
        g.fillStyle = 'rgb(' + q[0] + ',' + q[1] + ',' + q[2] + ')';
        g.fillRect(0, 0, W, H);
      }
      g.restore();
    }

    /* The shore's fade-in on a return to it (retail states 10 / 0xB, the
     * driver tail's subtractive wash `FUN_80024EE4(1, 2, level * 0x010101)`):
     * the level comes off the pond and the HUD together, since retail links
     * the HUD after the wash and so draws it underneath. The pond is on the
     * WebGL canvas below, so it is first copied under this canvas's pixels,
     * as the catch white-out does; a frame with no fade leaves both alone. */
    function drawShoreFade() {
      if (!api.fishing_shore_fade_level) return;
      const level = api.fishing_shore_fade_level() | 0;
      if (level <= 0) return;
      const W = canvas.width, H = canvas.height;
      g.save();
      if (scene && glCanvas) {
        g.globalCompositeOperation = 'destination-over';
        g.drawImage(glCanvas, 0, 0, W, H);
      }
      g.globalCompositeOperation = 'source-over';
      if (level >= 255) {
        g.fillStyle = '#000';
        g.fillRect(0, 0, W, H);
      } else {
        /* B - F, saturated: no canvas blend mode subtracts. */
        const img = g.getImageData(0, 0, W, H);
        const px = img.data;
        for (let i = 0; i < px.length; i += 4) {
          px[i] = px[i] > level ? px[i] - level : 0;
          px[i + 1] = px[i + 1] > level ? px[i + 1] - level : 0;
          px[i + 2] = px[i + 2] > level ? px[i + 2] - level : 0;
          px[i + 3] = 255;
        }
        g.putImageData(img, 0, 0);
      }
      g.restore();
    }

    /* One full frame: 3D pass below, HUD + overlay above. `hud` is the
     * ported draw-item list for this frame (already JSON-parsed) and `fx` the
     * effect pool's parts. */
    function draw(st, hud, fx) {
      const W = canvas.width, H = canvas.height;
      if (scene) {
        if (st && st.live && st.venue !== scene.venue) {
          /* Each venue stands only the placed props its floor pass spawns
           * (the box latched at its anchor tile - engine venue_floor), so a
           * venue switch swaps the baked map and the stage is rebuilt. */
          if (api.fishing_scene_select_venue && api.fishing_scene_select_venue(st.venue)) {
            try { scene = build3D() || scene; } catch (e) { console.warn('MgFishing:', e); }
          }
          applyVenue(st.venue);
        }
        render3D(st);
        g.clearRect(0, 0, W, H);
      } else {
        /* No WebGL / scene: flat water backdrop, and the page's note says
         * the venue didn't decode. */
        const grad = g.createLinearGradient(0, 0, 0, H);
        grad.addColorStop(0, '#123a55');
        grad.addColorStop(1, '#0a2033');
        g.fillStyle = grad;
        g.fillRect(0, 0, W, H);
      }
      drawRipples();
      drawWaterOverlay(st);
      const sprites = !!hud && hudSpritesReady();
      if (sprites) drawHudSprites();
      drawCatchFlash();
      if (hud) for (const it of hud) drawHudItem(it, sprites);
      drawFxParts(fx);
      drawShoreFade();
      drawHub();
    }

    /* The venue hub (Triangle / Select at the shore): the engine lays the
     * menu rows, help pages and tackle list out in retail 320x240 space
     * (engine-core fishing_hub, the layout the play page and the native
     * window draw too) and hands back the disc's own text. */
    function drawHub() {
      if (!api.fishing_hub_json) return;
      let hub = null;
      try { hub = JSON.parse(api.fishing_hub_json()); } catch (_) { hub = null; }
      if (!hub || !hub.open) return;
      g.save();
      g.fillStyle = 'rgba(0,0,0,0.55)';
      g.fillRect(0, 0, canvas.width, canvas.height);
      g.restore();
      for (const l of hub.lines) {
        hudText(l.t, l.x, l.y + 6, { color: l.m ? '#ffd95a' : undefined });
      }
    }

    return {
      loadAssets, draw, onEvents,
      sceneOk() { return !!scene; },
      camInfo() {
        return scene
          ? { cam: Object.assign({}, scene.cam), center: scene.center.slice(),
              radius: scene.radius, anchor: Object.assign({}, scene.anchor),
              engineCamera: !!scene.vp,
              party: scene.members.map((m) => Object.assign({}, m.anchor)) }
          : null;
      },
    };
  }

  /* Pose one member's span of `base` (combined buffer, the member's verts
   * at [first, first + oid.length)) through its clip at `frame`, then
   * translate the figure to its shore seat `anchor` (+ yaw about Y). Same
   * per-object composition as the dance / baka posers (R . v + T per bone,
   * world transform on top). */
  function poseWorld(out, base, oids, clip, frame, anchor, first) {
    const pc = clip.parts, f = clip.frames;
    const ff = ((frame % clip.frameCount) + clip.frameCount) % clip.frameCount;
    const sin = new Float32Array(pc * 3), cos = new Float32Array(pc * 3);
    const tr = new Float32Array(pc * 3);
    for (let p = 0; p < pc; p++) {
      const o = (ff * pc + p) * 6;
      for (let k = 0; k < 3; k++) {
        const a = f[o + 3 + k] * A2R;
        sin[p * 3 + k] = Math.sin(a);
        cos[p * 3 + k] = Math.cos(a);
        tr[p * 3 + k] = f[o + k];
      }
    }
    const wy = anchor.yaw || 0;
    const wsin = Math.sin(wy), wcos = Math.cos(wy);
    const n = oids.length;
    const v0 = first || 0;
    for (let v = 0; v < n; v++) {
      const vi = (v0 + v) * 3;
      const o = oids[v];
      let x = base[vi], y = base[vi + 1], z = base[vi + 2];
      if (o < pc) {
        const sx = sin[o * 3], cxx = cos[o * 3];
        const sy = sin[o * 3 + 1], cyy = cos[o * 3 + 1];
        const sz = sin[o * 3 + 2], czz = cos[o * 3 + 2];
        let ny = y * cxx - z * sx, nz = y * sx + z * cxx; y = ny; z = nz;
        let nx = x * cyy + z * sy; nz = -x * sy + z * cyy; x = nx; z = nz;
        nx = x * czz - y * sz; ny = x * sz + y * czz; x = nx; y = ny;
        x += tr[o * 3]; y += tr[o * 3 + 1]; z += tr[o * 3 + 2];
      }
      const rx = x * wcos + z * wsin;
      const rz = -x * wsin + z * wcos;
      out[vi] = rx + anchor.x;
      out[vi + 1] = y + (anchor.y || 0);
      out[vi + 2] = rz + anchor.z;
    }
  }

  return { create };
})();
