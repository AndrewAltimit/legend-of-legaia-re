# Host drift: JavaScript gates, export reach and waivers

Part of [host drift](../host-drift.md): the two JavaScript-side gates, page export reach and what a waiver may say.

## Two JavaScript-side gates

The Rust tiers do not read `site/js/`. Two scripts do, in CI and in the pre-commit hook when
`site/` is touched.

<a id="sticky-renderer-state-staged-on-one-draw-branch"></a>

### Renderer state set in one draw mode

[`check-js-sticky-frame-state.py`](../../../scripts/ci/check-js-sticky-frame-state.py) looks at
every `TmdRenderer` `set*` method whose body makes no `gl.` call, since such a method stores a
value that the renderer keeps until the next call. Every call of one on the play page must be in
`_stageFrameState`, which runs before any mode branch, unless the setter is listed in
`BRANCH_OWNED` with a reason. The native window also stages this state once per frame before its
mode branches.

The gate was added after five such values (the NCLIP cull word, the prologue colour grade, the
depth-cue ramp, the palette collapse and the overworld curvature) were set in the field branch
only. A battle entered from the overworld kept the overworld's screen-Y bend, and every battle
kept the field's NCLIP cull on the stage dome.

### Depth values

[`check-js-depth-space.py`](../../../scripts/ci/check-js-depth-space.py) requires every GLSL
fragment source under `site/js/` to write `gl_FragDepth`, unless it is waived with the reason that
its depth is never compared with the log buffer (the overworld sea backdrop, which draws first; a
replay script that no page loads). On perspective frames the page's mesh program writes
`log2(w) / LOG_DEPTH_RANGE` (`LOG_DEPTH_GLSL`), because WebGL2 cannot select the native float
reversed-Z buffer. A second program that writes the rasterised `gl_FragCoord.z` into the same
buffer loses nearly every depth test, as the enhanced-lighting glow program did before it wrote
the log depth.

## Page export reach

The tiers ask whether the page calls an engine function. This gate asks the reverse: whether the
page calls every export that the runtime offers. An export that no page source names may be a
probe that a driver reads, a step that the page's tick already runs, a debug entry or a replaced
function, but it may also be a feature that the page never offers. `play_fishing_start` was one:
it was exported, tested and documented, and no control on the page called it, so the page could
reach fishing only by walking to a fishing spot.

[`check-page-export-reach.py`](../../../scripts/ci/check-page-export-reach.py) lists every method
of every `#[wasm_bindgen] impl LegaiaRuntime` block. Each must be named by a `site/` source,
either as a whole word or built from a string prefix and a called name (as
`LegaiaFieldActors.api(rt, 'play_npc_')` binds the NPC layer), or be covered by a row of
[`page-export-reach-waivers.toml`](../../../scripts/ci/page-export-reach-waivers.toml):

| Kind | Means |
|---|---|
| `probe` | a read-only state or diagnostic read an oracle or headless driver takes |
| `tick-internal` | a step `play_frame_ticks` already runs inside its tick order |
| `driver` | a debug entry a headless driver arms ([`site-shell.md`](../site-shell.md#reaching-the-play-pages-battle-screen-headlessly)) |
| `superseded` | an older surface a newer export replaced on the page |
| `both-absent` | a control neither host offers |

A row names exports by glob. A row that matches no export, or one that the page now names, fails
the gate, so a waiver cannot outlive its export. An export named by a Rust test does not count as
reached. The gate runs in CI and in the pre-commit hook. The picker's Fishing row and the Reset
keys button over `pad_bindings_reset` (natively `legaia-engine config reset`) were added because
of it.

The gate also checks the play bundle the other way round. A page in
[`page-bundles.toml`](../../../scripts/ci/page-bundles.toml) loads a module without the inspector,
patcher or workbench exports, and naming one of those fails only when a player reaches that line,
or never if the page tests for the export first. No source that such a page loads (its HTML, its
`<script src>`s, the template's, and whatever those import) may therefore name a class or free
function that only `web-viewer`, `web-patcher` or `web-expansion` exports. Comments do not count.
Methods need no list, since a method is reachable only through its class. The rule tests itself on
planted text at each run.

## What a waiver may say

Both waiver files are checked on every run for rows that are no longer needed. The reason written
in a row is not checked, and it can go out of date.

A waiver must therefore name what blocks the work: something that does not exist yet, described
precisely enough to recognise when it does. "A `muscle_hud_quad_*` wasm export plus turning the
page's blit into a quad draw" is such a reason. "Not wired yet" is not; it only says that the work
is undone.

When editing a row:

- Check an inherited reason again, especially when two waivers share it. Two equip-screen painters
  were waived because retail's windows `2 / 24 / 25` were taken to be the whole Equip screen.
  [`field-menu.md`](../../subsystems/field-menu.md) puts script `0x801E4DC8` on sub-screen `0x14`,
  the candidate list, which opens 24 and 25 on top of four windows that are already open, so
  neither waiver was valid.
- Check a `[[frame_content]]` reason whenever you change its pair. The gate checks the two lists
  and not the text beside them.
- A `host_only` reason says where the other host does the same work. On the minigames page this is
  usually "this kernel hangs off `World`, which the page does not hold".
