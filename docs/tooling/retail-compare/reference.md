# Running, reading and the ratchet

Part of [the retail comparison corpus](../retail-compare.md): the reference for
running the check, reading its report, the baseline it is held to, and the
values it reads from a state. The [hub](../retail-compare.md) explains what the
check measures; this page is for someone running it or changing it.

## Where the code is

| Piece | Lives in | Role |
|---|---|---|
| corpus + channels + ratchet | [`retail_compare.rs`](../../../crates/parity/src/retail_compare.rs) | Enumerate the library, read retail, seed the engine, score |
| battle half | [`retail_compare_battle.rs`](../../../crates/parity/src/retail_compare_battle.rs) | Read the encounter out of a battle state, enter it, score the battle channels |
| script phase | [`retail_compare_script.rs`](../../../crates/parity/src/retail_compare_script.rs) | Read the running field contexts off the actor lists, run the engine to the same script phase |
| frame channel | [`retail_compare_image.rs`](../../../crates/parity/src/retail_compare_image.rs) | Crop retail's frame, render the engine's, the metric |
| `legaia-engine retail-compare` | [`retail_compare_cli.rs`](../../../crates/parity/src/retail_compare_cli.rs) | Human report (markdown + JSON + side-by-side PNGs) |
| PCSX-Redux GPU reader | [`psx_pcsx_redux::gpu`](../../../crates/pcsx-redux/src/gpu.rs) | VRAM + GP1 control log out of a `.sstate` |
| result cache | [`retail_compare_cache.rs`](../../../crates/parity/src/retail_compare_cache.rs) | Reuses a state's result when every input matches |
| driver | [`scripts/ci/retail-compare.py`](../../../scripts/ci/retail-compare.py) | Resolves the gitignored data, builds, runs, blesses / checks |
| ratchet test | [`retail_compare_corpus.rs`](../../../crates/engine-shell/tests/retail_compare_corpus.rs) | Disc-gated; fails on any per-state channel drop |
| baseline | [`retail-compare-baseline.json`](../../../scripts/ci/retail-compare-baseline.json) | Scores and classes only - no pixels, no RAM |

## Running it

```bash
scripts/ci/retail-compare.py --all           # every state's channels, report under captures/retail-compare/
scripts/ci/retail-compare.py --all --images  # + the image channel (needs a display)
scripts/ci/retail-compare.py --all --images --check # assert the baseline
scripts/ci/retail-compare.py --all --images --check --reuse # ... reusing states whose inputs are all the same
scripts/ci/retail-compare.py --all --images --bless # fold a reviewed rise into the baseline
scripts/ci/retail-compare.py --filter town01  # only matching labels (a,b = either)
scripts/ci/retail-compare.py --filter =battle_gaza2_park_0x19  # that label exactly
scripts/ci/retail-compare.py --filter delilas --allow-patched  # keep the patched-disc states a filter selects
scripts/ci/retail-compare.py --all --smoke clean    # smoke tier: clean 3x frames, loose check
scripts/ci/retail-compare.py --all --smoke enhanced # smoke tier: + enhanced lighting
scripts/ci/retail-compare.py --sample 16 --images --check # every sixteenth baselined state
scripts/ci/retail-compare.py --all --images --jobs 12 # more states at once
scripts/ci/retail-compare.py --all --images --fresh # measure every state, reuse nothing

LEGAIA_SAVES_LIBRARY=... LEGAIA_EXTRACTED_DIR=... \
  cargo test -p legaia-engine-shell --profile release-test --test integration retail_compare_corpus:: -- --nocapture
```

The driver builds `legaia-engine` under the `release-test` profile, runs it and
writes the report to `--out` (default `captures/retail-compare/`).

- `--no-build` skips the build. `--bless` does not accept `--no-build`, because a baseline
  has to come from the tree it is committed with.
- The driver looks for the save library and the extracted disc in the worktree and
  then in the main checkout. If either is missing, it prints a `[skip]` line and
  exits 0.
- `LEGAIA_ENGINE_BIN` names another binary to run with `--no-build`.
  [`full-gate.py`](../build-and-test-speed.md#the-full-gate) uses it to run one copy in
  all of its gates, and the audio and coverage drivers read it too.
- States run in parallel (`--jobs`). A state whose inputs all match a previous run is
  taken from a cache under `target/retail-compare-cache/`, which `--fresh` ignores.
  Neither changes a score ([parallel states and the result
  cache](running.md#parallel-states-and-the-result-cache)).

The subcommand is `legaia-engine retail-compare`, which takes `--library`,
`--extracted-root`, `--manifest`, `--out`, `--images`, `--filter`,
`--flags-first`, `--write-baseline` (the driver's `--bless`),
`--check-baseline` (the driver's `--check`), `--render` / `--smoke-check`
(the driver's `--smoke`, [the smoke tier](image.md#the-smoke-tier)), `--looks` / `--drawn`
([its frames drawn beside the accuracy frame](image.md#one-process-three-pictures)), and `--jobs`, `--cache` and
`--progress`, which the driver sets. It builds only with
`engine-shell`'s `oracles` feature, which the driver passes to its own
`cargo build`; a binary built without it names the feature instead of
running ([crate README](../../../crates/engine-shell/README.md#parity-oracles)).

To find out which seeded value put something in the wrong place in the frame, see
[probing the image child's seat](running.md#probing-the-image-childs-seat).

## Reading the report

`report.md` starts with the channel means over the seeded states and the number of
states in each class. Then it lists every seeded state, lowest score first, with the retail
and engine values for each channel and the side-by-side image if the frame was rendered.
The states that could not be seeded are at the end, each with the reason. `report.json` has
the same
rows for scripts.

For each low-scoring state, decide first whether the difference comes from the
comparison (a [seeding gap](../retail-compare.md#the-seeding-model)) or from the engine:

- If the camera channel is at 1 and the image is bad, look at rendering.
- If the camera is far off on a state whose label names a cutscene, the script is at a
  different point.
- If only `bgm` misses on an arrival state, the capture was taken before the new
  scene's field init ran ([arrival
  states](divergence-arrival.md#arrival-states-are-captured-before-the-town-runs)).

These environment variables print more about a battle state:

| Switch | Adds |
|---|---|
| `LEGAIA_RC_CAM_TRACE=1` | to the `camera` detail: the engine's camera phase, live pose and glide target against retail's live pose and tween-table endpoints, the origin-alignment mask, and per combatant both sides' live pair, body pair, heading, clip and monster size class |
| `LEGAIA_RC_POS_TRACE=1` | on stderr, one line per drive tick: the acting seat, the action state, the camera's yaw counter, focus, glide-target focus and yaw, and each of the first four combatants' live pair, body pair, heading, clip and target |
| `LEGAIA_RC_DRIVE_TRACE=1` | on stderr, one line per tick of a replayed cast's run to its gate: the action state, the yaw counter, the close-up accumulator, every heading, the caster's body pair, the glide-target focus and the camera pose |
| `LEGAIA_RC_NPC_EXTRA=1` | on stderr, one `[npc-extra]` line for each placement the engine stands on the map with no retail node for its flat index: the `npcs` channel walks retail's nodes, so an extra is not scored. |
| `LEGAIA_RC_NPC_Y=1` | on stderr, one `[npc-y]` line for each drawn placement whose height stands more than 8 units from retail's, read at retail's `(X, Z)`: the `npcs` channel scores `(X, Z)` alone |
| `LEGAIA_RC_FX_TRACE=1` | on stderr, at the sampled tick: each active combatant's live pair, burn selector `+0x21F` and colour word, then the effect-VM pool (`FUN_801E0080`'s masters and children) with positions in the retail pool's whole units for comparison with the capture's `_DAT_8007BD30` pool |
| `LEGAIA_RC_SEED_TRACE=1` | on stderr, one line per stream the battle search tried (prompt, drive or cast outcome, surprise opening, measured ground drift) and one for the undrift re-run's verdict |
| `LEGAIA_RC_SEED_SCAN=1` | the battle search runs every stream instead of stopping at the first one that reaches the captured phase, so the seed trace lists the outcome of each ([pin search](battle-seeding.md#the-stream-at-the-entry)) |
| `LEGAIA_RC_NO_PINS=1` | drops `BATTLE_RNG_PINS`: each state scores its first reaching list stream |

The camera trace shows which component of a framing misses its endpoint and which
input (a heading, a body pair or a yaw counter) caused it. The position trace shows
how the combatants reached their positions. A run seeded from an
[undrifted](../retail-compare.md#battle-states) capture gives the positions it
was seeded on in its drift, and the capture's own pairs in the trace.

## The ratchet

`scripts/ci/retail-compare-baseline.json` has each state's class, the score of each
measured channel, and (in `pixels`) the
[`exact`](image.md#the-pixel-scores) score of each rendered frame. The
disc-gated test `retail_compare_corpus` runs the corpus again and fails when:

- a channel falls more than `0.0005` (the JSON round-trip slack) below its baseline
- a frame's `exact` falls more than `0.002` (`PIXEL_RATCHET_MARGIN`, `143` pixels)
- a frame that was identical to retail's loses a single pixel
- a baselined channel of a state that was seeded is not measured
- a seedable state fails to seed, or no state is seeded at all

A baselined state that is missing from the local library is skipped, because save
backups are per machine. The image channel is skipped unless the run renders frames
(`LEGAIA_RETAIL_COMPARE_IMAGES=1`, which needs a display). The test needs
`LEGAIA_DISC_BIN`. It finds the library and the extracted disc through
`LEGAIA_SAVES_LIBRARY` / `LEGAIA_EXTRACTED_DIR`, then through the repo-relative
defaults; in a git worktree the data is in the main checkout.

### Accepting new scores

`--bless` writes reviewed rises into the baseline. The new scores are merged into the
existing file:

- A state outside a `--filter`, or one that the run could not seed, keeps its
  baselined channels.
- A run without a display keeps every baselined image score. So does a state whose
  frame could not be produced: the run prints `[frame-failed]`, and a later check
  reports it as `not measured` if the failure repeats.
- For any other seeded state, the channels of the new run replace the old ones. A channel
  that no longer
  applies (a field state re-classed as `world_map` has no `facing`) is removed from
  the file, and later checks don't expect it.

### States made on a patched disc

A state that the manifest tags with a `resident_patch` was made on a patched disc (the
Delilas party swap, shiny Seru, the location rename, the seed-code starting bag). Its
RAM and frame are not retail's. These states stay in the corpus, because several are
the only capture of their scene, but they don't count as retail scores:

- The baseline keeps them in a separate list, `patched_states`, beside `states`.
- The channel means and the mean state score use the retail-disc states only. The
  report has a second channel table for the patched-disc states.
- A drop prints `[patched-drift]` and does not fail the check.
- `--bless` writes each state to the list that its manifest entry calls for. A row found
  in the other list prints `[misfiled]` and is still compared.
- The tools that read the baseline as retail scores (the site's frame-match tile,
  `play-depth.py`) ignore `patched_states`.

Confirm a difference on one of these states against a retail capture before treating
it as an engine defect.

`retail-compare.py --check-split` compares the two lists with the manifest. It needs
neither the disc nor a build, and runs in the Repo Gates job. Every `patched_states`
row must name a scenario with a `resident_patch`, every `states` row one without, and
scenarios that share a backup must agree. The loosening gate reads
`patched_states/<state>/<channel>` under the same `states/...` key. Moving a row
between the lists is therefore not a loosening, and a fall on a patched-disc state
still needs a ledger entry.

**The patched image.** A scenario can also name the image its state was made on
(`resident_disc`, the file name that `legaia-patcher` wrote). The engine then runs on
that image's files, so that both sides draw the same mesh for a swapped fighter.

- The image is looked up by name in the directories that `LEGAIA_PATCHED_DISCS` lists,
  then beside `LEGAIA_DISC_BIN` and one directory up. The name may include a
  subdirectory (`old/legaia_shiny_charm_100.bin`).
- `PROT.DAT`, `CDNAME.TXT` and `SCUS_942.54` are extracted once into
  `resident-discs/` under the report directory.
- The state's report entry says which disc the engine ran.
- If the image is missing, the engine runs on the retail disc. The report says so at the
  top and in the state's entry, `--check` prints `[skip]` with the reason, and
  the state is neither compared with the baseline nor written to it.
- The images are never committed.

**Which image a state was made on.** The resident executable shows it. At every
`SCUS_942.54` byte where a candidate image differs from retail, the state's RAM must have
the candidate's value. Any other difference must fall inside the runtime mask of
the retail-clean states, the same mask that [`patch_taint_audit.py
scan`](../pcsx-redux-automation.md#patched-disc-taint) learns. Builds that share an
executable can't be told apart this way. The three Delilas images share one, so for those
the capture's description says which image was used.

**Shiny Seru states.** The patch calls `rand()` once at battle init for its shiny roll
(`legaia_code_hooks::shiny_seru`), before the formation draws. The engine's equivalent
is the `WorldToggles::shiny_seru` roll, which the [retail-faithful
mode](seeding.md#both-halves-run-retail-faithful) used by both halves
turns off. For these states the run sets `RetailBattle::resident_shiny_seru`: the
headless seed turns the roll back on, and the child gets `LEGAIA_BATTLE_SHINY_SERU=1`.
Both then start the fight at the same stream position as the patched build. No other resident patch in the corpus has an engine switch.

The captures made on the Delilas patch builds are described in the [case
notes](case-notes.md#delilas-captures).

## Names of field states

A field state is scored as the scene that is running, which can differ from the label.
A walked door writes the destination's label to `0x8007050C` with the scene-change
packet. The field init loads the block some frames later and stores its raw CDNAME
define to `0x80084540`. A capture between the two has the new label but still shows the
old scene's frame, camera, player and track. The corpus scores it as the scene given by the
define, and records the label as `pending_scene` in the detail
(`RetailObs::settle_on_loaded_scene`; [the arrival
states](divergence-arrival.md#arrival-states-are-captured-before-the-town-runs)).

Such a state still has the old scene's records. The engine leaves that scene when it
resumes after the gate (the captured script position) and replays the scene change. A still
is sampled at the gate's deadline. A
[walk film](../walk-film.md) starts at the gate if the engine reaches it. If the
engine never reaches the gate, the state is seeded again with the gate at the end
of the settle window, and the film runs from there. Examples are in the [case
notes](case-notes.md#field-states-captured-across-a-door).

## Retail observables

| Observable | Address | Notes |
|---|---|---|
| scene label | `0x8007050C` | CDNAME label, 8 bytes |
| loaded scene | `0x80084540` | raw CDNAME define of the loaded block ([above](../retail-compare.md#the-corpus)) |
| game mode | `0x8007B83C` | the next-mode word the dispatcher reads |
| player `(X, footing, Z)` | `*0x8007C364 + 0x14/0x16/0x18` | `i16`s; the footing is the floor sample under the player |
| camera pitch / yaw | `0x8007B790` / `0x8007B792` | 12-bit angles |
| GTE `H` | `0x8007B6F4` | |
| camera eye | `0x800840B8/BC/C0` | the view builder's translation words |
| camera focus | `0x80089118` / `0x80089120` | the world X / Z the view orbits, stored negated |
| headings | `actor + 0x26` | the player's, and every field-actor-ticked (`FUN_8003BC08`) node's keyed by its flat record `+0x50` ([the facing channel](channels.md#the-facing-channel)) |
| BGM track word | `0x8007BAC8` | written by op `0x35`'s start arms |
| fog-pool gate | `0x8007B854` | written only by op `0x4C` nibble 3 ([field-ambient-fx](../../subsystems/field-ambient-fx.md#mechanism-4---the-ambient-particle-emitter)) |
| visible-tile window | scratchpad `0x1F8003E8..EB` | four signed tile offsets ([encounter](../../formats/encounter.md#the-scratchpad-window-0x1f8003e8eb)); read off the state's scratchpad image, not main RAM |
| party / flags / bag / gold | `0x80084140`, `0x1A18` bytes | the live game-state window |
| displayed frame | VRAM + display registers | [below](../retail-compare.md#the-image-channel) |

The live game-state window is identical to the front of a save block. The save composer
copies these bytes over its buffer
([save-screen](../../subsystems/save-screen.md#which-buffer-the-sum-runs-over)). The
corpus pads it to a block and reads it through
`legaia_save::SaveFile::from_retail_sc_block`, as a memory-card load does. The party, story
flags, 256-slot bag and gold of both sides are therefore in the engine's own format.

A PCSX-Redux state stores its GPU as one protobuf submessage: the `GPUSTAT`
word, a `0x400`-byte log of the last value written to each GP1 command, and
the 1 MiB VRAM. `psx_pcsx_redux::gpu` finds it by shape (a `0x400` and a
`0x100000` member side by side) and reads the display start from `GP1(0x05)` and
the mode from `GP1(0x08)`. A mednafen state stores the same two values as
`DisplayFB_XStart/YStart` and `DisplayMode`, so states from both emulators are cropped by
the same rule.
