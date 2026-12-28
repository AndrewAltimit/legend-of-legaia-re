"""Tier 17 rows: GL state and frame order the play page's JavaScript owes.

The Rust tiers cannot see the page's GL state, and the page's frame is one
function over one context. Each row names a thing a real defect left wrong,
found by `scripts/ci/host-pair.mjs`, in the one file that has to hold it.

Analysis: `ui_host_drift.tiers.page_state`.
"""

from ui_host_drift.roots import REPO

# `kind` is one of:
#
# - `contains`: `source` must appear in `path`.
# - `before`: `source` must appear in `path`, ahead of the first `then`.
PAGE_STATE_RULES = [
    {
        "what": "the screens before a game starts take the view's shape",
        "path": REPO / "site/_content/play.html",
        "kind": "contains",
        "source": "frontShape = window.legaiaFrontEndShape(runtime, canvas, menuCanvas,",
        "why": "the Aspect row reached only a running view, so the logos, the title, "
        "the Continue and the rules screens stood on a 4:3 canvas whatever it said, "
        "and the canvas changed shape as the game started",
    },
    {
        "what": "a movie keeps its 4:3 picture in a wider view",
        "path": REPO / "site/js/play-fmv.js",
        "kind": "contains",
        "source": "cv.style.objectFit = 'contain';",
        "why": "the overlay canvas spans the view and stretched the movie across it",
    },
    {
        "what": "a stopped view hands the overlay canvas back to the DOM stack",
        "path": REPO / "site/js/play-app.js",
        "kind": "contains",
        "source": "if (this.menuOverlay) this.menuOverlay.style.visibility = '';",
        "why": "a frame carrying `over` screen primitives composites the 2D layer "
        "into GL and hides its canvas, and a party wipe's held black is such a "
        "frame: the title the wipe lands on painted a hidden canvas, black for "
        "as long as it stood",
    },
    {
        "what": "the frame a party wipe quits on draws nothing after the hand-over",
        "path": REPO / "site/js/play-view-frame.js",
        "kind": "contains",
        "source": "if (handedOver) return false;",
        "why": "the quit arrives inside the frame's ticks, and the draw that "
        "followed composited the layers into GL once more and hid the canvas "
        "the title was about to paint",
    },
    {
        "what": "the title a party wipe lands on paints in the frame the hold resolved on",
        "path": REPO / "site/_content/play.html",
        "kind": "contains",
        "source": "if (afterWipe) frame();",
        "why": "the first paint waited for the next animation frame, so the page "
        "showed the held black on the frame the window draws the title under "
        "its full white wash",
    },
    {
        "what": "the title a party wipe lands on starts no publisher logos",
        "path": REPO / "site/_content/play.html",
        "kind": "contains",
        "source": "runBootTitle(onTitleOutcome, { afterWipe: true });",
        "why": "the logo stage replaces the front end the engine has just opened "
        "on its menu rows under the entry wash, so the page played the three "
        "logos and then the boot's own Press Start title, with no wash",
    },
    {
        "what": "the renderer hands the winding back with the cull",
        "path": REPO / "site/js/webgl-tmd.js",
        "kind": "contains",
        "source": "gl.frontFace(gl.CCW);",
        "why": "the scene pass reads gl_FrontFacing for retail's NCLIP and states "
        "no winding of its own, so a `cullFrontFace: 'cw'` left behind by the "
        "dance hall draws the field with its ground gone for the session",
    },
    {
        "what": "the page declares the intro readback ahead of the frame's ticks",
        "path": REPO / "site/js/play-view-frame.js",
        "kind": "before",
        "source": "rt.play_set_intro_readback(",
        "then": "window.LegaiaPlayMinigames.frame(",
        "why": "the engine leaves the transition layer off the arming frame only "
        "for a host that declared the readback, so a fight armed on the first "
        "frame reads its own strips back as the field",
    },
    {
        "what": "the screen primitives on the PSX canvas draw upside down into a copy",
        "path": REPO / "site/js/play-app.js",
        "kind": "contains",
        "source": "const flipped = this.psxNative && window.__psxFlipPrims !== false && this.flip.begin();",
        "why": "the canvas's framebuffer runs bottom-up, so the fill rule gave a "
        "corner's row tie to the row under the GPU's and a slanted edge's pixels "
        "to the other triangle: the battle intro's shards in hairlines, the slot "
        "machine's dot matrix a row off (`cast_cannon` tick 81 2.2% of a frame)",
    },
    {
        "what": "the scene pass on the PSX native canvas draws upside down into a copy",
        "path": REPO / "site/js/play-app.js",
        "kind": "contains",
        "source": "this.renderer.sceneFlip = this._sceneFlip;",
        "why": "the same bottom-up fill rule on the 3D pass: a slanted edge through "
        "pixel centres gave its tie pixels to the other side, a cast's rotated "
        "shards in hairlines (`cast` ticks 890-915, up to 1.22% of a frame, "
        "0.00-0.01% flipped)",
    },
    {
        "what": "leaving a dance takes the hall's ambient tree off the world",
        "path": REPO / "site/js/play-minigames.js",
        "kind": "before",
        "source": "rt.play_mg_dance_ambient_step();",
        "then": "releaseRenderer(rt, view);\n    S.slotVram",
        "why": "past the last dance frame nothing else asks, and the field keeps "
        "the hall's tree, stagers and frame step",
    },
    {
        "what": "the field frame stages each draw's link word after its last draw",
        "path": REPO / "site/js/play-view-frame.js",
        "kind": "before",
        "source": "this._fieldFxDraws(rt, fieldVp, draws);",
        "then": "this._stageFieldPrimOrder(rt, draws);",
        "why": "a draw appended after the staging keeps per-pixel depth in PSX "
        "mode where the window links it: rugi's landing tunnel, a script-spawned "
        "actor, blended its rings over an NPC the window draws in front of them, "
        "and no field effect model took its far-corner word",
    },
    {
        "what": "a pause-menu tick composes the frame's screen layers",
        "path": REPO / "crates/web-play/src/runtime/frame_ticks.rs",
        "kind": "before",
        "source": "self.rebuild_screen_geom();",
        "then": "TickOwner::PauseMenuSpawned =>",
        "why": "no world tick composes them on such a frame, and stale layers "
        "lose the wipe on the frame the menu closes: a flash of the lit field "
        "the window, which composes at the draw, does not show",
    },
    {
        "what": "the scene program reads zeros for a mesh's absent ground refs",
        "path": REPO / "site/js/webgl-tmd-frame-state.js",
        "kind": "contains",
        "source": "[this.locGroundRefXz, 0, 0, 0, 0], [this.locGroundRefY, 0, 0, 0, 0],",
        "why": "a disabled attribute reads the context's value, (0, 0, 0, 1) by "
        "default, and the vertex stage keys 'not a ground cell' on zeros: no "
        "mesh took its link depth, so PSX mode's per-primitive sort was inert "
        "and the sea covered town01's beach off retail's vantage",
    },
    {
        "what": "the scene blend pass blends a mesh's semi prims far to near",
        "path": REPO / "site/js/webgl-tmd-assembled-scene.js",
        "kind": "contains",
        "source": "orderSemiPrims(o, m.cpuIndices, m.cpuPositions,",
        "why": "the window blends every semi prim by its centroid depth whatever "
        "its mode; blended a mode at a time, the baked FX stream drew Genocidal "
        "Cannon's subtractive ground shadow over the additive rings drawn first, "
        "which the window draws over it (`cast_cannon` tick 1121, 1.7% of a frame)",
    },
    {
        "what": "the scene blend pass orders overlapping meshes' semi prims as one list",
        "path": REPO / "site/js/webgl-tmd-assembled-scene.js",
        "kind": "contains",
        "source": "const { ids, n } = this._semiEntries(group, vp);",
        "why": "the window keys every semi prim of every draw into one list and "
        "blends it far to near; mesh by mesh, a subtractive prim of one mesh and "
        "an additive prim of another over the same pixels landed in the page's "
        "placement order, whichever was nearer",
    },
    {
        "what": "a frame the pooled key sort does not take orders its blends by the compare",
        "path": REPO / "site/js/webgl-tmd-blend-pool.js",
        "kind": "contains",
        "source": "at = this._orderSemiGroup(group, vp);",
        "why": "the pool's digit sort holds whole depth keys up to its range; a "
        "PSX-mode frame's link keys and any key past the range need the full "
        "order, and without the fall-back those prims would draw unordered",
    },
    {
        "what": "the scene blend pass orders average-mode prims among themselves",
        "path": REPO / "site/js/webgl-tmd-assembled-scene.js",
        "kind": "contains",
        "source": "return both === SEMI_ADD || both === SEMI_SUB;",
        "why": "the window's one list orders two overlapping mode-0 prims far to "
        "near like any other pair, and `(B + F) / 2` is not commutative; left in "
        "placement order, two average prims over one pixel landed in whichever "
        "order the page listed their meshes or its tail held them",
    },
    {
        "what": "a scene mesh takes the per-frame order exactly when two of its prims do not commute",
        "path": REPO / "site/js/webgl-tmd-assembled-scene.js",
        "kind": "contains",
        "source": "if (bits === SEMI_ADD || bits === SEMI_SUB || (bits === SEMI_AVG && avgPrims < 2)) return null;",
        "why": "a one-mode mesh kept its tail order, which for mode 0 is not the "
        "window's far-to-near order (a battle body under an average whole-mesh "
        "blend); keyed, it still draws as one run. A mesh of adds alone keeps "
        "its runs: they commute, so ordering them only cost draws",
    },
    {
        "what": "the opaque pass hands a depth tie to the first-drawn primitive",
        "path": REPO / "site/js/webgl-tmd-assembled-scene.js",
        "kind": "before",
        "source": "gl.depthFunc(gl.LESS);",
        "then": "drawOpaque();",
        "why": "the window's opaque pipelines test strictly (reversed-Z "
        "`Greater`); at LEQUAL the last of two coincident primitives won, so "
        "Genocidal Cannon's four overlapping octagon nodes, one baked stream "
        "on the page, showed another quadrant of their page than the window's "
        "(`cast_cannon` 20% of a frame off)",
    },
    {
        "what": "a screen primitive that cannot draw upside down takes the tie nudge",
        "path": REPO / "site/js/play-app.js",
        "kind": "contains",
        "source": "if (this.psxNative && !flipped) gl.uniform2f(this.locTie, PSX_TIE_NDC_Y, PSX_TIE_FLAT_NDC_Y);",
        "why": "without the copy a flat edge still owes the window's row: a "
        "textured primitive a 64th of a row up, an untextured one an eighth, "
        "which is coarser than SwiftShader's sub-pixel grid",
    },
    {
        "what": "the dome hub draws through the screen-primitive pass",
        "path": REPO / "site/js/play-minigames.js",
        "kind": "contains",
        "source": "hub.pass.drawRuns(0, (runs.length / 3) | 0);",
        "why": "a 2D-canvas blit of the hub quads resampled the stretched wall "
        "tiles off the GPU's texel rule (the wall a column left from x = 288) "
        "and drew the course card's text lighter: 3.55% of every hub frame "
        "off the window, on SwiftShader and a real GPU alike",
    },
    {
        "what": "the dome hub draws over the screen primitives, under the text",
        "path": REPO / "site/js/play-view-frame.js",
        "kind": "before",
        "source": "if (!skipDraw) this._drawScreenPrims(rt);",
        "then": "window.LegaiaPlayMinigames.drawHub(rt, this);",
        "why": "the hub's layer sat over the GL frame and under the page's "
        "text, the window's order; drawn inside the minigame frame it would "
        "go under the screen primitives, and on a field frame under the scene",
    },
    {
        "what": "every frame stages the game's dither word on the renderer",
        "path": REPO / "site/js/play-view-frame.js",
        "kind": "contains",
        "source": "this.renderer.setDrawDither(rt.play_draw_dither());",
        "why": "field op `4C ED` and a battle's colour wash clear the word "
        "(`World::frame_dither`), which the window hands its renderer on every "
        "redraw; a page that stops asking dithers those frames in PSX mode "
        "while the window does not",
    },
    {
        "what": "the dither word gates the dither lane of the PSX uniform",
        "path": REPO / "site/js/webgl-tmd-frame-state.js",
        "kind": "contains",
        "source": "on && this.drawDither !== false ? 1 : 0",
        "why": "the word reaches the shader only through `u_psx.w`, the lane "
        "the window's `psx_snap_params` clears; staged and never read, the "
        "page would dither every PSX-mode frame",
    },
    {
        "what": "PSX mode's frame is read out as the 15-bit framebuffer",
        "path": REPO / "site/js/play-app.js",
        "kind": "contains",
        "source": "this._psxTarget.present(!this.ssao && !this.bloom && !this._fogDrew && !this._postFxWords(this.rt));",
        "why": "the window presents and captures PSX mode through `fs_scanout15` "
        "unless SSAO, bloom, the spatial post chain or a drawn fog lays a "
        "smooth term over it "
        "(`Renderer::scanout_15bit`); a page copying the raw frame shows a "
        "blended pixel's low bits, up to seven levels off the window's",
    },
    {
        "what": "a drawn fog stands the 15-bit readout down",
        "path": REPO / "site/js/play-view-frame.js",
        "kind": "contains",
        "source": "this._fogDrew = this._fogPass.draw(",
        "why": "the window keys its readout on the fog having drawn "
        "(`fog_volume_active`), not on its option; a page that never learns "
        "the fog drew truncates the fog's smooth term to 5 bits",
    },
]
