# Host drift: JavaScript gates, export reach and waivers

Part of [host drift](../host-drift.md): the two JavaScript-side gates, page export reach and what a waiver may say.

## Two JavaScript-side gates

No Rust tier reads `site/js/`. Two scripts do, in the pre-commit hook when
`site/` is touched and in CI.

<a id="sticky-renderer-state-staged-on-one-draw-branch"></a>

**Sticky renderer state.**
[`check-js-sticky-frame-state.py`](../../../scripts/ci/check-js-sticky-frame-state.py):
every `TmdRenderer` `set*` method whose body makes no `gl.` call stores a value
the renderer keeps until the next call, and every play-page call of one must
sit in `_stageFrameState` (called ahead of every mode branch) unless the setter
is classified `BRANCH_OWNED` with a reason. The five that motivated it - the
NCLIP cull word, the prologue colour grade, the depth-cue ramp, the palette
collapse and the overworld curvature - were staged in the field branch only, so
a battle entered from the overworld kept the overworld's screen-Y bend and
every battle kept the field's NCLIP cull on the stage dome. The native window
stages all five once a frame ahead of its mode branches.

**Depth space.**
[`check-js-depth-space.py`](../../../scripts/ci/check-js-depth-space.py): every
GLSL fragment source under `site/js/` must write `gl_FragDepth`, unless waived
with the reason its depth never meets the log buffer (the overworld sea
backdrop, which draws first; a replay script no page loads). The page's mesh
program writes `log2(w) / LOG_DEPTH_RANGE` on perspective frames
(`LOG_DEPTH_GLSL`), because WebGL2 cannot select the native float reversed-Z
buffer; a second program drawn into the same buffer with the rasterised
`gl_FragCoord.z` loses nearly every depth test. The enhanced-lighting glow
program did exactly that until it wrote the same log depth.

## Page export reach

Every tier above asks whether the page calls an engine kernel. None asks the
converse: does the page call every export the runtime offers it? An export no
page source names is either a probe a driver reads, a step the page's tick
export already runs, a debug entry, a superseded surface - or a feature the
page never offers. `play_fishing_start` was the last kind: exported, pinned by
a Rust oracle and documented, with no page control calling it, so the page
could reach fishing only by walking to a fishing spot.

[`check-page-export-reach.py`](../../../scripts/ci/check-page-export-reach.py)
lists every method of every `#[wasm_bindgen] impl LegaiaRuntime` block and
requires each to be named by a `site/` source - as a whole word, or built from
a string prefix and a called name, the way `LegaiaFieldActors.api(rt,
'play_npc_')` binds the NPC layer - or to be covered by a row of
[`page-export-reach-waivers.toml`](../../../scripts/ci/page-export-reach-waivers.toml):

| Kind | Means |
|---|---|
| `probe` | a read-only state or diagnostic read an oracle or headless driver takes |
| `tick-internal` | a step `play_frame_ticks` already runs inside its tick order |
| `driver` | a debug entry a headless driver arms ([`site-shell.md`](../site-shell.md#reaching-the-play-pages-battle-screen-headlessly)) |
| `superseded` | an older surface a newer export replaced on the page |
| `both-absent` | a control neither host offers |

A row names exports by glob. A row that matches no export, or one the page now
names, fails the gate, so a waiver cannot outlive the export it excuses. Being
named by a Rust test does not count as reached: that is exactly how the fishing
gap stayed green. The first sweep wired the two real gaps it found -
the picker's Fishing row and a Reset keys button over `pad_bindings_reset`
(natively `legaia-engine config reset`) - and waived the rest. It runs in CI
and the pre-commit hook.

The gate holds the other direction for the play bundle. A page in
[`page-bundles.toml`](../../../scripts/ci/page-bundles.toml) loads a module with no
inspector, patcher or workbench exports, and naming one fails only when a player
reaches that line, or not at all where the page tests for the export first. So no
source such a page loads may name a class or free function only `web-viewer`,
`web-patcher` or `web-expansion` export: its HTML, its `<script src>`s, the template's,
and whatever those import. Comments do not count, and methods need no list, since a
method is reachable only through its class. The rule tests itself on planted text at
each run, so a broken export scan fails rather than reading as a clean page.

## What a waiver may say

Both waiver files are validated for staleness on every run, so they cannot
name work that is done. What no checker validates is the *prose*: a reason
that was true when written outlives the thing it described, and the bucket is
re-derived while the reason is not.

So a waiver must name a **blocking capability** - something that does not
exist yet and would have to, spelled concretely enough to recognise when it
lands. "A `muscle_hud_quad_*` wasm export plus turning the page's blit into a
quad draw" is a blocking capability. "Not wired yet" is undone work. If the
answer is "someone has to type the method body", write the body.

Three rules that follow from rows that went wrong:

- **Re-derive an inherited blocking capability**, especially when two waivers
  share one. Two equip-screen painters were waived on the premise that retail's
  windows `2 / 24 / 25` are *the* Equip screen; [`field-menu.md`](../../subsystems/field-menu.md)
  puts script `0x801E4DC8` on sub-screen `0x14`, the candidate list, which
  opens 24 and 25 on top of four windows already up. One sentence held two rows
  shut.
- **Re-derive a `[[frame_content]]` reason whenever you touch its pair.** The
  gate ratchets the two lists; it cannot check the sentence beside them.
- **A `host_only` reason says where the other host does the same work.** On the
  minigames page that is usually "this kernel hangs off `World`, which the page
  does not hold".
