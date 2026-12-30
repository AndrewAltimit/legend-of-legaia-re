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

<a id="tier-1---reachability-does-a-screen-reach-both-hosts"></a>
<a id="tier-1---reachability"></a>
<a id="tier-2---paired-constants-do-paired-values-agree"></a>
<a id="tier-2---paired-constants"></a>
<a id="tier-3---simulation-do-both-hosts-feed-the-same-kernel"></a>
<a id="tier-3---simulation"></a>
<a id="tier-4---trait-override-symmetry"></a>
<a id="tier-5---input-does-any-page-carry-its-own-keyboard-table"></a>
<a id="tier-5---input"></a>
<a id="tier-6---diagnostics-is-a-debug-draw-off-on-both-hosts"></a>
<a id="tier-6---diagnostics"></a>
<a id="tier-7---render-kernels-same-draw-list-same-kernel-every-surface"></a>
<a id="tier-7---render-kernels"></a>
<a id="tier-8---ownership-does-the-host-hold-the-engine-type-or-only-read-it"></a>
<a id="tier-8---ownership"></a>
<a id="tier-9---variant-coverage-does-each-host-answer-every-variant"></a>
<a id="tier-9---variant-coverage"></a>
<a id="tier-10---entry-symmetry-is-the-phase-armed-only-from-a-debug-key"></a>
<a id="tier-10---entry-symmetry"></a>
<a id="tier-11---frame-path-does-an-early-exit-skip-a-kernel-the-frame-still-draws"></a>
<a id="tier-11---frame-path"></a>
<a id="tier-12---content-do-two-paired-kernels-call-the-same-engine"></a>
<a id="tier-12---content"></a>
<a id="tier-13---boot-installs-does-the-pages-boot-install-what-the-native-boot-installs"></a>
<a id="tier-13---boot-installs"></a>
<a id="tier-14---save-routing-does-every-save-go-through-the-retail-screen"></a>
<a id="tier-14---save-routing"></a>
<a id="tier-15---engine-environment-reads"></a>
<a id="tier-16---minigame-cues-key-the-live-spu"></a>
<a id="tier-16---minigame-cues"></a>
<a id="tier-17---page-state-the-gl-state-and-frame-order-the-page-owes"></a>
<a id="tier-17---page-state"></a>

## The tiers

Most of the checks are *tiers*: numbered scans of the source code. Each tier
reads the code of the hosts and looks for one kind of mismatch. The figure
groups them by the question they help to answer.

```mermaid
flowchart TD
    F["A feature is added"] --> Q1{"Does each host reach it?"}
    Q1 -->|"tiers 1, 8, 9, 10, 13"| Q2{"Do both feed it the same thing?"}
    Q2 -->|"tiers 2, 3, 4, 5, 12"| Q3{"Does each host run and draw it every frame?"}
    Q3 -->|"tiers 6, 7, 11, 14, 17"| Q4{"Do the two frames match?"}
    Q4 -->|"world state: frame-body trace; pixels and state on the built page: host pair"| OK["Parity"]
    Q1 -.->|"absent on both hosts"| R["no drift gate fails: reach export"]
```

A tier does not run the engine, and each one answers a single question, so a
passing suite does not prove that the hosts match. The checks under [Runs of both
hosts](#runs-of-both-hosts) cover part of what the tiers cannot see.

| Tier | Question | Declared in | Does not check |
|---|---|---|---|
| 1 reachability | does each `engine-ui` draw builder reach both hosts? | derived | arguments, runtime reach, screens whose kernel is not an `engine-ui` builder |
| 2 paired constants | do two named constants carry one value? | `CONSTANT_PAIRS` | how the value is used, the space it lands in |
| 3 simulation | do two injection sites name the same kernels? | `SIM_PAIRS` | arguments, order, runtime reach |
| 4 trait overrides | does every implementer override the same defaulted hooks? | derived | what the override bodies do |
| 5 input | does a page carry its own keyboard table? | derived over `site/` | - |
| 6 diagnostics | is an additive debug draw default-off on both hosts? | `DIAG_GATES` | un-gated debug draws under another name |
| 7 render kernels | does every surface assembling a draw list name its kernel? | `RENDER_KERNEL_RULES` | arguments, a kernel with no rule |
| 8 ownership | does each host create the engine type, or only read it? | `OWNED_TYPES` | how the type is driven |
| 9 variant coverage | does each host answer every enum variant? | `ENUM_COVERAGE` | whether the arm draws |
| 10 entry symmetry | can a phase be started only with a debug key? | `HOTKEY_SOURCES` | data a launcher decodes beside the phase |
| 11 frame path | does an early exit skip a kernel the frame still draws? | `FRAME_PATHS`, `[[frame_arm]]` | whether paired kernels do the same work |
| 12 content | do two paired frame kernels reach the same engine calls? | `[[frame_content]]` | arguments, order, guards, std-named calls |
| 13 boot installs | does the page's boot make every `world.install_*` / `set_*` call the native boot makes? | derived, `[[boot_install]]` | tables written as field assignments |
| 14 save routing | does every save / load go through the retail screen's applier? | `SAVE_IO_ROUTES` | the page's save-bar import |
| 15 engine environment | does an engine crate read a switch from the process environment? | `ENV_KERNEL_ROOTS`, `ENV_ALLOWED_*` | an env read in a crate no browser host links |
| 16 page cues | does the minigames page play a cue as decoded PCM instead of keying the live SPU? | `MINIGAME_PAGE_SOURCES`, `BGM_BUFFER_HOST` | whether the id it keys is the right one |
| 17 page state | does the play page keep the GL state and frame order that earlier defects had wrong? | `PAGE_STATE_RULES` | any state no row names; the pixels |

Tiers 1-3 and 5-17 live in
[`scripts/ci/check-ui-host-drift.py`](../../scripts/ci/check-ui-host-drift.py)
(`--list` prints the full surface table, `--selftest` the detector controls,
`--quiet` findings only); tier 4 is
[`check-trait-override-symmetry.py`](../../scripts/ci/check-trait-override-symmetry.py).
Waivers are in
[`ui-host-drift-waivers.toml`](../../scripts/ci/ui-host-drift-waivers.toml).
The script is an entry point over the `ui_host_drift` package beside it; which
file holds which table is on [where the rows live](host-drift/gates.md).

<a id="output-level-the-frame-body-trace"></a>
<a id="output-level-the-field-image"></a>
<a id="the-host-pair-run"></a>
<a id="pairing-frames-what-a-screenshot-adds"></a>
<a id="pairing-frames"></a>

## Runs of both hosts

Four checks run both hosts and compare the result.

| Check | Compares | How it runs |
|---|---|---|
| [Frame-body trace](host-drift/frame-body-trace.md) | World state, frame by frame | Both hosts in one process, without a renderer |
| [Field image](host-drift/host-pair.md) | The field's VRAM image, row by row | Both hosts in one process, without a renderer |
| [Host pair](host-drift/host-pair.md) | World state and the pictures drawn | The native window and the built page, on one pad script |
| [Films of the page](cast-sequence-oracle/page-film.md) | A recorded cast's pictures, pixel by pixel at 320x240 | The window's game, lent to the page for each frame |

The host pair needs a disc, a built page and a display, so it is not a CI gate.
[Page sound](host-drift/page-sound.md) records the page's audio output while the page runs by
itself, which the host pair run does not cover.

The host pair run's results are on [what the host pair run has found](host-drift/host-pair-findings.md),
and [pairing frames](host-drift/pairing-frames.md) covers screenshots.

<a id="two-javascript-side-gates"></a>
<a id="page-export-reach"></a>
<a id="what-a-waiver-may-say"></a>
<a id="waivers"></a>

## Topic pages

Related pages: [`shipped-bundle-freshness.md`](shipped-bundle-freshness.md)
(the bundle a host actually runs), [`port-catalog.md`](port-catalog.md)
(whether a ported function is reached at all),
[`reach-triage.md`](reach-triage.md) (whether a ladder executes it).

The pages under `docs/tooling/host-drift/`:

| Page | Covers |
|---|---|
| [Files, and where the gates run](host-drift/gates.md) | The row files each tier reads and the hooks and CI jobs that run them. |
| [Tiers 1 to 6](host-drift/tiers-1-6.md) | Reachability, paired constants, simulation pairs, trait overrides, input tables and diagnostics. |
| [Tier 7, render kernels](host-drift/tier-7.md) | The render-kernel rules, their kinds, `blocked_on` and `exempt`. |
| [Tiers 8 to 17](host-drift/tiers-8-17.md) | Ownership, variant coverage, entry symmetry, the frame path, content, boot installs, save routing, environment reads, minigame cues and page state. |
| [JavaScript gates, export reach and waivers](host-drift/js-gates.md) | The two JavaScript-side gates, page export reach and what a waiver may say. |
| [The frame-body trace](host-drift/frame-body-trace.md) | The world-state trace both hosts write, launch switches against page settings and the presets. |
| [The field image and the host pair run](host-drift/host-pair.md) | The field image check and the host pair run on the built page. |
| [Page sound](host-drift/page-sound.md) | Recordings of the live page's audio output, against the blocks it was handed and the native mix. |
| [What the host pair run has found](host-drift/host-pair-findings.md) | The differences the host pair run has found and the cross-mesh blend merge. |
| [Pairing frames](host-drift/pairing-frames.md) | What a screenshot adds, native children that die or hang, and frames paired against retail. |

<a id="shapes-no-tier-fails-on"></a>

## Differences that no tier finds

Some differences pass every tier: two hosts that feed one decision different
inputs, a step that one host runs per redraw and the other per tick, or a draw
that one host never makes. [Shapes no tier fails on](host-drift/shapes.md)
describes the kinds that have occurred.

## Open differences

[Open differences](host-drift/open-differences.md) lists the differences between
the hosts that are not resolved.

## Shared decisions

When both hosts need the same decision, the code is one function in an engine
crate that both call. These pages list the functions by area.

| Page | Area |
|---|---|
| [Frame loop and clocks](host-drift/decisions-frame-loop.md) | Frame loop and clock decisions |
| [Hotkeys, controllers, camera and menus](host-drift/decisions-input-menus.md) | Host hotkeys, controllers, the camera, the title Continue screen, menus, shops and saves |
| [Field scene, screen-space primitives and shading](host-drift/decisions-field-render.md) | The field scene and its actors, the screen-space PSX primitives and the hosts' shading laws |
| [Battle, audio and minigames](host-drift/decisions-battle-audio.md) | Battle, audio and minigames, and the minigame side-channel step |

<a id="gaps-absent-from-both-hosts-overworld-curvature-ground-shadow"></a>

## Features missing from both hosts

A retail feature that is missing from both hosts does not fail a tier, because the tiers compare
the hosts with each other and not with retail. The [reach export](port-catalog.md) finds such a
feature. Both hosts draw each of the following, through a shared function:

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

### The `opdeene` billboards

The scene pack's one-quad billboards (pack slots
`4 8 9 10 11 13 16 28`, each a single `FT4` on descriptor row 4) carry disc
colour word `0x80`, which retail's prologue grade rewrites to `(98, 94, 42)`.
`0x80` is also the marker the mesh builder uses for light-source rows, so
anything that treats lit rows apart keys on the builder's per-vertex mask
(`tmd_to_vram_mesh_filtered_lit_vertices`, what `field_lit_mesh` shades)
instead of on the value: a colour-keyed pass over the lit rows drew these
billboards black. Retail holds its own
exactly-black words (`2712` of `18425`) and draws those meshes dark.

## The field readout over the battle transition

Retail draws no party readout over the field-to-battle transition. The intro is PROT 0979
`field_battle_intro`, a slot-A overlay at `0x801CE818`, which replaces the field overlay (0897)
and with it `FUN_801D0D38`, the routine that draws the readout. The function that hides the
readout tests for this (`field_battle_transition_active`) on both hosts.

## Adding coverage

- a new screen is found automatically (tier 1); connect it on both hosts, or waive it;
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

Each script tests its own detectors on every run and does not report a pass when
one of those tests fails, because a detector that matches nothing also reports
zero findings.
