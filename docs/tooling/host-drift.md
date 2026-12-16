# Host drift

The engine runs in three hosts: the native window, the browser play page and the
browser minigames page. If a feature is connected in one host and not in another, a
diff does not show it, because the hosts are in different files. This page describes
the gates that find such differences, the limits of each gate, and where the code
for each shared decision is.

| Host | Crate | Driven by |
|---|---|---|
| native play-window | [`crates/engine-shell`](../../crates/engine-shell/) | wgpu via [`crates/engine-render`](../../crates/engine-render/README.md) |
| browser play page | [`crates/web-play`](../../crates/web-play/README.md) `runtime.rs` + `play_*.rs` | [`site/js/play-app.js`](../../site/js/play-app.js) + the `play-view-*.js` files it names |
| browser minigames page | [`crates/web-minigames`](../../crates/web-minigames/README.md) (`LegaiaMinigames`) | per-minigame modules under `site/js/` |

Both play hosts tick one `engine-session::BootSession`; the minigames page
drives the `World`-free rules engines directly and holds no `World`.

```mermaid
flowchart TD
    F["A feature lands"] --> Q1{"Does each host reach it?"}
    Q1 -->|"tiers 1, 8, 9, 10, 13"| Q2{"Do both feed it the same thing?"}
    Q2 -->|"tiers 2, 3, 4, 5, 12"| Q3{"Does each host run and draw it every frame?"}
    Q3 -->|"tiers 6, 7, 11, 14, 17"| Q4{"Do the two frames match?"}
    Q4 -->|"world state: frame-body trace; pixels and state on the built page: host pair"| OK["Parity"]
    Q1 -.->|"absent on BOTH hosts"| R["no drift gate fails: reach export"]
```

Every tier is a source scan. Each tier answers one question, so a passing suite does not prove that the hosts match. Three checks run
both hosts: the [frame-body trace](#output-level-the-frame-body-trace) and the
[field image](#output-level-the-field-image), each in one process and without
a renderer, and the [host pair](#the-host-pair-run), which
runs the window and the built page and compares what each put on the screen.

| Tier | Question | Declared in | Blind to |
|---|---|---|---|
| 1 reachability | does each `engine-ui` draw builder reach both hosts? | derived | arguments, runtime reach, screens whose kernel is not an `engine-ui` builder |
| 2 paired constants | do two named constants carry one value? | `CONSTANT_PAIRS` | how the value is used, the space it lands in |
| 3 simulation | do two injection sites name the same kernels? | `SIM_PAIRS` | arguments, order, runtime reach |
| 4 trait overrides | does every implementer override the same defaulted hooks? | derived | what the override bodies do |
| 5 input | does a page carry its own keyboard table? | derived over `site/` | - |
| 6 diagnostics | is an additive debug draw default-off on both hosts? | `DIAG_GATES` | un-gated debug draws under another name |
| 7 render kernels | does every surface assembling a draw list name its kernel? | `RENDER_KERNEL_RULES` | arguments, a kernel with no rule |
| 8 ownership | does each host hold the engine type, or only read it? | `OWNED_TYPES` | how the type is driven |
| 9 variant coverage | does each host answer every enum variant? | `ENUM_COVERAGE` | whether the arm draws |
| 10 entry symmetry | is a phase armed only from a debug key? | `HOTKEY_SOURCES` | data a launcher decodes beside the phase |
| 11 frame path | does an early exit skip a kernel the frame still draws? | `FRAME_PATHS`, `[[frame_arm]]` | whether paired kernels do the same work |
| 12 content | do two paired frame kernels reach the same engine calls? | `[[frame_content]]` | arguments, order, guards, std-named calls |
| 13 boot installs | does the page's boot make every `world.install_*` / `set_*` call the native boot makes? | derived, `[[boot_install]]` | tables written as field assignments |
| 14 save routing | does every save / load go through the retail screen's applier? | `SAVE_IO_ROUTES` | the page's save-bar import |
| 15 engine environment | does an engine crate read a switch from the process environment? | `ENV_KERNEL_ROOTS`, `ENV_ALLOWED_*` | an env read in a crate no browser host links |
| 16 page cues | does the minigames page play a cue as decoded PCM instead of keying the live SPU? | `MINIGAME_PAGE_SOURCES`, `BGM_BUFFER_HOST` | whether the id it keys is the right one |
| 17 page state | does the play page keep the GL state and frame order a measured defect left wrong? | `PAGE_STATE_RULES` | any state no row names; the pixels |

Tiers 1-3 and 5-17 live in
[`scripts/ci/check-ui-host-drift.py`](../../scripts/ci/check-ui-host-drift.py)
(`--list` prints the full surface table, `--selftest` the detector controls,
`--quiet` findings only); tier 4 is
[`check-trait-override-symmetry.py`](../../scripts/ci/check-trait-override-symmetry.py).
Waivers are in
[`ui-host-drift-waivers.toml`](../../scripts/ci/ui-host-drift-waivers.toml).
The script is an entry point over the `ui_host_drift` package beside it; which
file holds which table is on [where the rows live](host-drift/gates.md).

Related pages: [`shipped-bundle-freshness.md`](shipped-bundle-freshness.md)
(the bundle a host actually runs), [`port-catalog.md`](port-catalog.md)
(whether a ported function is reached at all),
[`reach-triage.md`](reach-triage.md) (whether a ladder executes it).

The topic pages under `docs/tooling/host-drift/`:

| Page | Covers |
|---|---|
| [Where the rows live and where the gates run](host-drift/gates.md) | The row files each tier reads and the hooks and CI jobs that run them. |
| [Tiers 1 to 6](host-drift/tiers-1-6.md) | Reachability, paired constants, simulation pairs, trait overrides, input tables and diagnostics. |
| [Tier 7, render kernels](host-drift/tier-7.md) | The render-kernel rules, their kinds, `blocked_on` and `exempt`. |
| [Tiers 8 to 17](host-drift/tiers-8-17.md) | Ownership, variant coverage, entry symmetry, the frame path, content, boot installs, save routing, environment reads, minigame cues and page state. |
| [JavaScript gates, export reach and waivers](host-drift/js-gates.md) | The two JavaScript-side gates, page export reach and what a waiver may say. |
| [The frame-body trace](host-drift/frame-body-trace.md) | The world-state trace both hosts write, launch switches against page settings and the presets. |
| [The field image and the host pair run](host-drift/host-pair.md) | The field image check and the host pair run on the built page. |
| [What the host pair run has found](host-drift/host-pair-findings.md) | The differences the host pair run has found and the cross-mesh blend merge. |
| [Pairing frames](host-drift/pairing-frames.md) | What a screenshot adds, native children that die or hang, and frames paired against retail. |
| [Shapes no tier fails on](host-drift/shapes.md) | Different inputs, clocks, missing draws, paper sharing and backwards readings. |
| [Open differences](host-drift/open-differences.md) | The differences between the hosts still open. |
| [Frame loop and clocks](host-drift/decisions-frame-loop.md) | Where the frame loop and clock decisions live. |
| [Hotkeys, controllers, camera and menus](host-drift/decisions-input-menus.md) | Where host hotkeys, controllers, the camera, the title Continue screen, menus, shops and saves live. |
| [Field scene, screen-space primitives and shading](host-drift/decisions-field-render.md) | Where the field scene and actor decisions live, the screen-space PSX primitives and the hosts' shading laws. |
| [Battle, audio and minigames](host-drift/decisions-battle-audio.md) | Where battle, audio and minigame decisions live, and the minigame side-channel step. |

## Where the rows live

- [Host drift: where the rows live and where the gates run](host-drift/gates.md) - the row files each tier reads and the hooks and CI jobs that run them.

## Where the gates run

- [Host drift: where the rows live and where the gates run](host-drift/gates.md) - the row files each tier reads and the hooks and CI jobs that run them.

<a id="tier-1---reachability-does-a-screen-reach-both-hosts"></a>

## Tier 1 - reachability

Checks whether a screen reaches both hosts.

- [Host drift: tiers 1 to 6](host-drift/tiers-1-6.md) - reachability, paired constants, simulation pairs, trait overrides, input tables and diagnostics.

<a id="tier-2---paired-constants-do-paired-values-agree"></a>

## Tier 2 - paired constants

Checks whether paired values agree.

- [Host drift: tiers 1 to 6](host-drift/tiers-1-6.md) - reachability, paired constants, simulation pairs, trait overrides, input tables and diagnostics.

<a id="tier-3---simulation-do-both-hosts-feed-the-same-kernel"></a>

## Tier 3 - simulation

Checks whether both hosts feed the same kernel.

- [Host drift: tiers 1 to 6](host-drift/tiers-1-6.md) - reachability, paired constants, simulation pairs, trait overrides, input tables and diagnostics.

## Tier 4 - trait-override symmetry

- [Host drift: tiers 1 to 6](host-drift/tiers-1-6.md) - reachability, paired constants, simulation pairs, trait overrides, input tables and diagnostics.

<a id="tier-5---input-does-any-page-carry-its-own-keyboard-table"></a>

## Tier 5 - input

Checks whether any page carries its own keyboard table.

- [Host drift: tiers 1 to 6](host-drift/tiers-1-6.md) - reachability, paired constants, simulation pairs, trait overrides, input tables and diagnostics.

<a id="tier-6---diagnostics-is-a-debug-draw-off-on-both-hosts"></a>

## Tier 6 - diagnostics

Checks whether a debug draw is off on both hosts.

- [Host drift: tiers 1 to 6](host-drift/tiers-1-6.md) - reachability, paired constants, simulation pairs, trait overrides, input tables and diagnostics.

<a id="tier-7---render-kernels-same-draw-list-same-kernel-every-surface"></a>

## Tier 7 - render kernels

Checks that every surface draws the same list through the same kernel.

- [Host drift: tier 7, render kernels](host-drift/tier-7.md) - the render-kernel rules, their kinds, `blocked_on` and `exempt`.

<a id="tier-8---ownership-does-the-host-hold-the-engine-type-or-only-read-it"></a>

## Tier 8 - ownership

Checks whether the host holds the engine type or only reads it.

- [Host drift: tiers 8 to 17](host-drift/tiers-8-17.md) - ownership, variant coverage, entry symmetry, the frame path, content, boot installs, save routing, environment reads, minigame cues and page state.

<a id="tier-9---variant-coverage-does-each-host-answer-every-variant"></a>

## Tier 9 - variant coverage

Checks whether each host handles every variant.

- [Host drift: tiers 8 to 17](host-drift/tiers-8-17.md) - ownership, variant coverage, entry symmetry, the frame path, content, boot installs, save routing, environment reads, minigame cues and page state.

<a id="tier-10---entry-symmetry-is-the-phase-armed-only-from-a-debug-key"></a>

## Tier 10 - entry symmetry

Checks whether a phase is started only from a debug key.

- [Host drift: tiers 8 to 17](host-drift/tiers-8-17.md) - ownership, variant coverage, entry symmetry, the frame path, content, boot installs, save routing, environment reads, minigame cues and page state.

<a id="tier-11---frame-path-does-an-early-exit-skip-a-kernel-the-frame-still-draws"></a>

## Tier 11 - frame path

Checks whether an early exit skips a kernel that the frame still draws.

- [Host drift: tiers 8 to 17](host-drift/tiers-8-17.md) - ownership, variant coverage, entry symmetry, the frame path, content, boot installs, save routing, environment reads, minigame cues and page state.

<a id="tier-12---content-do-two-paired-kernels-call-the-same-engine"></a>

## Tier 12 - content

Checks whether two paired kernels call the same engine.

- [Host drift: tiers 8 to 17](host-drift/tiers-8-17.md) - ownership, variant coverage, entry symmetry, the frame path, content, boot installs, save routing, environment reads, minigame cues and page state.

<a id="tier-13---boot-installs-does-the-pages-boot-install-what-the-native-boot-installs"></a>

## Tier 13 - boot installs

Checks whether the page's boot installs what the native boot installs.

- [Host drift: tiers 8 to 17](host-drift/tiers-8-17.md) - ownership, variant coverage, entry symmetry, the frame path, content, boot installs, save routing, environment reads, minigame cues and page state.

<a id="tier-14---save-routing-does-every-save-go-through-the-retail-screen"></a>

## Tier 14 - save routing

Checks whether every save goes through the retail screen.

- [Host drift: tiers 8 to 17](host-drift/tiers-8-17.md) - ownership, variant coverage, entry symmetry, the frame path, content, boot installs, save routing, environment reads, minigame cues and page state.

## Tier 15 - engine environment reads

- [Host drift: tiers 8 to 17](host-drift/tiers-8-17.md) - ownership, variant coverage, entry symmetry, the frame path, content, boot installs, save routing, environment reads, minigame cues and page state.

<a id="tier-16---minigame-cues-key-the-live-spu"></a>

## Tier 16 - minigame cues

Checks that minigame cues key the live SPU.

- [Host drift: tiers 8 to 17](host-drift/tiers-8-17.md) - ownership, variant coverage, entry symmetry, the frame path, content, boot installs, save routing, environment reads, minigame cues and page state.

<a id="tier-17---page-state-the-gl-state-and-frame-order-the-page-owes"></a>

## Tier 17 - page state

Checks the GL state and the frame order that the page has to set.

- [Host drift: tiers 8 to 17](host-drift/tiers-8-17.md) - ownership, variant coverage, entry symmetry, the frame path, content, boot installs, save routing, environment reads, minigame cues and page state.

## Two JavaScript-side gates

- [Host drift: JavaScript gates, export reach and waivers](host-drift/js-gates.md) - the two JavaScript-side gates, page export reach and what a waiver may say.

## Page export reach

- [Host drift: JavaScript gates, export reach and waivers](host-drift/js-gates.md) - the two JavaScript-side gates, page export reach and what a waiver may say.

<a id="what-a-waiver-may-say"></a>

## Waivers

- [Host drift: JavaScript gates, export reach and waivers](host-drift/js-gates.md) - the two JavaScript-side gates, page export reach and what a waiver may say.

## Output level: the frame-body trace

- [Host drift: the frame-body trace](host-drift/frame-body-trace.md) - the world-state trace both hosts write, launch switches against page settings and the presets.

## Output level: the field image

- [Host drift: the field image and the host pair run](host-drift/host-pair.md) - the field image check and the host pair run on the built page.

## The host pair run

- [Host drift: the field image and the host pair run](host-drift/host-pair.md) - the field image check and the host pair run on the built page.
- [Host drift: what the host pair run has found](host-drift/host-pair-findings.md) - the differences the host pair run has found and the cross-mesh blend merge.

<a id="pairing-frames-what-a-screenshot-adds"></a>

## Pairing frames

- [Host drift: pairing frames](host-drift/pairing-frames.md) - what a screenshot adds, native children that die or hang, and frames paired against retail.

<a id="shapes-no-tier-fails-on"></a>

## Differences that no tier finds

- [Host drift: shapes no tier fails on](host-drift/shapes.md) - different inputs, clocks, missing draws, paper sharing and backwards readings.

## Open differences

- [Host drift: open differences](host-drift/open-differences.md) - the differences between the hosts still open.

## Where each shared decision lives

Each shared decision lives in one kernel both hosts call; the pages below list where, area by area.

- [Host drift: frame loop and clocks](host-drift/decisions-frame-loop.md) - where the frame loop and clock decisions live.
- [Host drift: hotkeys, controllers, camera and menus](host-drift/decisions-input-menus.md) - where host hotkeys, controllers, the camera, the title Continue screen, menus, shops and saves live.
- [Host drift: field scene, screen-space primitives and shading](host-drift/decisions-field-render.md) - where the field scene and actor decisions live, the screen-space PSX primitives and the hosts' shading laws.
- [Host drift: battle, audio and minigames](host-drift/decisions-battle-audio.md) - where battle, audio and minigame decisions live, and the minigame side-channel step.

<a id="gaps-absent-from-both-hosts-overworld-curvature-ground-shadow"></a>

## Features missing from both hosts

Examples are the overworld curvature and the ground shadow.

Retail draws missing from **both** hosts fail no tier, because a drift gate
compares two hosts and a symmetric absence is parity. The reach export finds
them. The ones recorded here now draw on both hosts through one kernel each:

| Retail draw | Routine | Port |
|---|---|---|
| overworld curvature | `FUN_800271A8` builds a depth-indexed screen-Y table every overworld consumer adds to `SY` ([`renderer.md`](../subsystems/renderer.md#frame-setup--present)) | `overworld_curvature::frame_curve_scale`; `OVERWORLD_CURVE_WGSL` (`Renderer::set_overworld_curvature`) and `overworldCurve` (`play_render_curve_scale` -> `setOverworldCurve`), both closed-form (`curvature_closed_form`) |
| object-effect clip on a raised `+0x42` | `FUN_8001C204` and `FUN_8002735C` | `World::object_effect_mesh_clip`; the player asks under `ActorTintKey::Player` |
| field drop shadow | `FUN_8001C394` | `render-kernels::drop_shadow` |
| battle ground shadow, default draw-kind-4 arm | `FUN_80028158` | `engine-effects::effect_default_arm` |
| scene-entry fade | `FUN_80024EE4` | `screen_prim::screen_effect_push_prims` |

The port bends every overworld scene draw where retail's four SCUS lit rows
(`8..11`) do not; no overworld TMD on the disc carries a lit-row group, so no
pixel changes. The `/world-overview/` viewer's ocean plane stays flat.
`FUN_800460AC`'s `cop2 0x280030` is `RTPT`, not `NCDS`.

<a id="a-prologue-mesh-set-drawn-black-natively"></a>

**The `opdeene` billboards.** The scene pack's one-quad billboards (pack slots
`4 8 9 10 11 13 16 28`, each a single `FT4` on descriptor row 4) carry disc
colour word `0x80`, which retail's prologue grade rewrites to `(98, 94, 42)`.
`0x80` is also the marker the mesh builder uses for light-source rows, so
anything that treats lit rows apart keys on the builder's per-vertex mask
(`tmd_to_vram_mesh_filtered_lit_vertices`, what `field_lit_mesh` shades)
instead of on the value: a colour-keyed pass over the lit rows drew these
billboards black. Retail holds its own
exactly-black words (`2712` of `18425`) and draws those meshes dark.

## The field readout over the battle transition

Retail draws no party readout over the field-to-battle transition: the intro is
PROT 0979 `field_battle_intro`, a slot-A overlay at `0x801CE818` - the slot the
field overlay (0897), and so `FUN_801D0D38` itself, lives in. The suppress
kernel carries that term (`field_battle_transition_active`) for both hosts.

## Adding coverage

- a screen appears on the surface by existing; wire it on both hosts, or waive it;
- a paired constant joins tier 2 by being added to `CONSTANT_PAIRS`;
- a feature joins tier 3 by being added to `SIM_PAIRS` with its two sites;
- a trait joins tier 4 by having a default method body and two implementers;
- a diagnostic joins tier 6 by being declared in `DIAG_GATES` - an undeclared
  `LEGAIA_DIAG_*` fails the gate;
- a renderer setter that stores frame state is staged in the play page's
  `_stageFrameState`, or classified in `check-js-sticky-frame-state.py`'s
  `BRANCH_OWNED` with its reason;
- a boot install joins tier 13 by being a `world.install_*` / `world.set_*`
  call in the native boot - fold a new table into an engine install both boots
  call rather than a field assignment the tier cannot see;
- a situation joins the frame-body trace as a `Scenario` in
  `host_frame_parity.rs`, run at all three cadences, with an `exercised` check
  that fails when the run never reached it; state the hosts keep outside the
  session joins `host_trace` as a channel.

Each script self-tests its own detectors on every run and refuses to report a
pass when a control fails - a "0 orphans" verdict from a classifier that
matched nothing is not a measurement.
