# Retail comparison corpus

This check compares the engine with a library of save states from the original game
(*retail*). For each state, the engine is put in the same situation and left to
settle. Then the frame and the values it holds are scored against retail's, per
state and per *channel* (one compared aspect, such as the camera or the music). The
scores are held to a baseline that may only rise.

Other checks test one mechanism exactly (`field_camera_zone_oracle`,
`retail_frame_oracles`, `vram-oracle`, `audio-trace`). This one covers the whole port
at every captured moment, and lists the states with the lowest scores first.

No emulator runs during the comparison. A save state's RAM holds every value that is
compared, and its VRAM holds the displayed frame, so retail's side is read offline, the
way `mednafen-state vram-dump --display-crop` reads it. The engine's side is a real
session, loaded through the port's own memory-card path and run forward.

| Piece | Lives in | Role |
|---|---|---|
| corpus + channels + ratchet | [`retail_compare.rs`](../../crates/parity/src/retail_compare.rs) | Enumerate the library, read retail, seed the engine, score |
| battle half | [`retail_compare_battle.rs`](../../crates/parity/src/retail_compare_battle.rs) | Read the encounter out of a battle state, enter it, score the battle channels |
| script phase | [`retail_compare_script.rs`](../../crates/parity/src/retail_compare_script.rs) | Read the running field contexts off the actor lists, run the engine to the same script phase |
| frame channel | [`retail_compare_image.rs`](../../crates/parity/src/retail_compare_image.rs) | Crop retail's frame, render the engine's, the metric |
| `legaia-engine retail-compare` | [`retail_compare_cli.rs`](../../crates/parity/src/retail_compare_cli.rs) | Human report (markdown + JSON + side-by-side PNGs) |
| PCSX-Redux GPU reader | [`psx_pcsx_redux::gpu`](../../crates/pcsx-redux/src/gpu.rs) | VRAM + GP1 control log out of a `.sstate` |
| result cache | [`retail_compare_cache.rs`](../../crates/parity/src/retail_compare_cache.rs) | Reuses a state's result when every input matches |
| driver | [`scripts/ci/retail-compare.py`](../../scripts/ci/retail-compare.py) | Resolves the gitignored data, builds, runs, blesses / checks |
| ratchet test | [`retail_compare_corpus.rs`](../../crates/engine-shell/tests/retail_compare_corpus.rs) | Disc-gated; fails on any per-state channel drop |
| baseline | [`retail-compare-baseline.json`](../../scripts/ci/retail-compare-baseline.json) | Scores and classes only - no pixels, no RAM |

## How it works

```mermaid
flowchart LR
    state["library save state"] --> ram["retail RAM: observables"]
    state --> vram["retail VRAM: displayed frame"]
    ram --> seed["seed the engine into the same situation"]
    seed --> settle["tick until settled"]
    settle --> chan["score each channel in 0..1"]
    vram --> chan
    chan --> report["report.md / report.json, worst state first"]
    chan --> ratchet["ratchet against the baseline JSON"]
```

To *seed* a state is to put the engine into the captured situation. A state that
cannot be seeded stays in the report with the reason.

**Limits.** A save state is one frame. A cast (a spell, a summon or a monster's
special) runs for hundreds of vsyncs, so a high image score on a `*_mid_cast` state
says nothing about the order, timing or length of the rest of the cast. On most
summons the captured frame is the white flash, which hides everything under it.
Before treating a cast as matched, record it with the [cast-sequence
oracle](cast-sequence-oracle.md).

## Contents

This page covers how to use the check: [running it](#running-it), [reading the
report](#reading-the-report), [the ratchet](#the-ratchet), [the
corpus](#the-corpus) and the [values read from retail](#retail-observables). The
sections after those summarise how each kind of state is seeded and scored, and link
to the pages with the details:

- [The seeding model](#the-seeding-model)
- [Mid-script states](#mid-script-states)
- [Battle states](#battle-states)
- [Menu](#menu-states), [movie](#movie-states) and [minigame](#minigame-states) states
- [Channels](#channels)
- [The image channel](#the-image-channel)
- [Divergence shapes](#divergence-shapes), a lookup from the kind of low score to its
  usual cause

## Running it

```bash
scripts/ci/retail-compare.py                  # state channels, report under captures/retail-compare/
scripts/ci/retail-compare.py --images         # + the image channel (needs a display)
scripts/ci/retail-compare.py --images --check # assert the baseline
scripts/ci/retail-compare.py --images --bless # fold a reviewed rise into the baseline
scripts/ci/retail-compare.py --filter town01  # only matching labels (a,b = either)
scripts/ci/retail-compare.py --filter =battle_gaza2_park_0x19  # that label exactly
scripts/ci/retail-compare.py --smoke clean    # smoke tier: clean 3x frames, loose check
scripts/ci/retail-compare.py --smoke enhanced # smoke tier: + enhanced lighting
scripts/ci/retail-compare.py --images --jobs 12 # more states at once
scripts/ci/retail-compare.py --images --fresh # measure every state, reuse nothing

LEGAIA_SAVES_LIBRARY=... LEGAIA_EXTRACTED_DIR=... \
  cargo test -p legaia-engine-shell --profile release-test --test integration retail_compare_corpus:: -- --nocapture
```

The driver builds `legaia-engine` under the `release-test` profile, runs it and
writes the report to `--out` (default `captures/retail-compare/`).

- `--no-build` skips the build. `--bless` refuses `--no-build`, because a baseline
  has to come from the tree it is committed with.
- The driver looks for the save library and the extracted disc in the worktree and
  then in the main checkout. If either is missing, it prints a `[skip]` line and
  exits 0.
- `LEGAIA_ENGINE_BIN` names another binary to run with `--no-build`.
  [`full-gate.py`](build-and-test-speed.md#the-full-gate) uses it to run one copy in
  all of its gates, and the audio and coverage drivers read it too.
- States run in parallel (`--jobs`). A state whose inputs all match a previous run is
  taken from a cache under `target/retail-compare-cache/`, which `--fresh` ignores.
  Neither changes a score ([parallel states and the result
  cache](retail-compare/running.md#parallel-states-and-the-result-cache)).

The subcommand is `legaia-engine retail-compare`, which takes `--library`,
`--extracted-root`, `--manifest`, `--out`, `--images`, `--filter`,
`--flags-first`, `--write-baseline` (the driver's `--bless`),
`--check-baseline` (the driver's `--check`), `--render` / `--smoke-check`
(the driver's `--smoke`, [the smoke tier](retail-compare/image.md#the-smoke-tier)), and `--jobs`, `--cache` and
`--progress`, which the driver sets. It builds only with
`engine-shell`'s `oracles` feature, which the driver passes to its own
`cargo build`; a binary built without it names the feature instead of
running ([crate README](../../crates/engine-shell/README.md#parity-oracles)).

To find out which seeded value put something in the wrong place in the frame, see
[probing the image child's seat](retail-compare/running.md#probing-the-image-childs-seat).

## Reading the report

`report.md` starts with the channel means over the seeded states and the number of
states in each class. Then it lists every seeded state, lowest score first, with both
sides' values for each channel and the side-by-side image if the frame was rendered.
The unseeded states are at the end, each with its reason. `report.json` has the same
rows for scripts.

For each low-scoring state, decide first whether the difference comes from the
comparison (a [seeding gap](#the-seeding-model)) or from the engine:

- If the camera channel is at 1 and the image is bad, look at rendering.
- If the camera is far off on a state whose label names a cutscene, the script is at a
  different point.
- If only `bgm` misses on an arrival state, the capture was taken before the new
  scene's field init ran ([arrival
  states](retail-compare/divergence-arrival.md#arrival-states-are-captured-before-the-town-runs)).

These environment variables print more about a battle state:

| Switch | Adds |
|---|---|
| `LEGAIA_RC_CAM_TRACE=1` | to the `camera` detail: the engine's camera phase, live pose and glide target against retail's live pose and tween-table endpoints, the origin-alignment mask, and per combatant both sides' live pair, body pair, heading, clip and monster size class |
| `LEGAIA_RC_POS_TRACE=1` | on stderr, one line per drive tick: the acting seat, the action state, the camera's yaw counter, focus, glide-target focus and yaw, and each of the first four combatants' live pair, body pair, heading, clip and target |
| `LEGAIA_RC_DRIVE_TRACE=1` | on stderr, one line per tick of a replayed cast's run to its gate: the action state, the yaw counter, the close-up accumulator, every heading, the caster's body pair, the glide-target focus and the camera pose |
| `LEGAIA_RC_NPC_EXTRA=1` | on stderr, one `[npc-extra]` line for each placement the engine stands on the map with no retail node for its flat index: the `npcs` channel walks retail's nodes, so an extra is not scored. The remaining cases are a record retail ran earlier in the visit (`chapter2_garmel_pre_songi`: `P2[12]` / `P2[14]` retire slots 13..26) |
| `LEGAIA_RC_NPC_Y=1` | on stderr, one `[npc-y]` line for each drawn placement whose height stands more than 8 units from retail's, read at retail's `(X, Z)`: the `npcs` channel scores `(X, Z)` alone |
| `LEGAIA_RC_FX_TRACE=1` | on stderr, at the sampled tick: each active combatant's live pair, burn selector `+0x21F` and colour word, then the effect-VM pool (`FUN_801E0080`'s masters and children) with positions in the retail pool's whole units for comparison with the capture's `_DAT_8007BD30` pool |
| `LEGAIA_RC_SEED_TRACE=1` | on stderr, one line per stream the battle search tried (prompt, drive or cast outcome, surprise opening, measured ground drift) and one for the undrift re-run's verdict |
| `LEGAIA_RC_SEED_SCAN=1` | the battle search runs every stream instead of stopping at the first that reaches, so the seed trace lists each one's outcome ([pin search](retail-compare/battle-seeding.md#the-stream-at-the-entry)) |
| `LEGAIA_RC_NO_PINS=1` | drops `BATTLE_RNG_PINS`: each state scores its first reaching list stream |

The camera trace shows which component of a framing misses its endpoint and which
input (a heading, a body pair or a yaw counter) caused it. The position trace shows
how the combatants reached their positions. A run seeded from an
[undrifted](#battle-states) capture names the ground it was seeded on in its drift,
and the capture's own pairs in the trace.

## The ratchet

`scripts/ci/retail-compare-baseline.json` holds each state's class, the score of each
measured channel, and (in `pixels`) the
[`exact`](retail-compare/image.md#the-pixel-scores) score of each rendered frame. The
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

`--bless` writes reviewed rises into the baseline. It merges into the existing file:

- A state outside a `--filter`, or one that the run could not seed, keeps its
  baselined channels.
- A run without a display keeps every baselined image score. So does a state whose
  frame could not be produced: the run prints `[frame-failed]`, and a later check
  reports it as `not measured` if the failure repeats.
- Any other seeded state takes the channels of the new run. A channel that no longer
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
- `--bless` files each state under the list that its manifest entry names. A row found
  in the other list prints `[misfiled]` and is still compared.
- The readers that take the baseline as retail scores (the site's frame-match tile,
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
- The state's report entry names the disc that the engine ran.
- If the image is missing, the engine runs on the retail disc. The report says so at
  its head and in the state's entry, `--check` prints `[skip]` with the reason, and
  the state is neither compared with the baseline nor written to it.
- The images are never committed.

**Which image a state was made on.** The resident executable shows it. At every
`SCUS_942.54` byte where a candidate image differs from retail, the state's RAM must
hold the candidate's value. Any other difference must fall inside the runtime mask of
the retail-clean states, the same mask that [`patch_taint_audit.py
scan`](pcsx-redux-automation.md#patched-disc-taint) learns. Builds that share an
executable can't be told apart this way. The three Delilas images do, so there the
capture's description names the image.

**Shiny Seru states.** The patch calls `rand()` once at battle init for its shiny roll
(`legaia_code_hooks::shiny_seru`), before the formation draws. The engine's equivalent
is the `WorldToggles::shiny_seru` roll, which the [retail-faithful
mode](retail-compare/seeding.md#both-halves-run-retail-faithful) used by both halves
turns off. For these states the run sets `RetailBattle::resident_shiny_seru`: the
headless seed turns the roll back on, and the child gets `LEGAIA_BATTLE_SHINY_SERU=1`.
Both then start the fight at the same stream position as the patched build. Without
it, the child replays `shiny_refactor_gimard_levelup`'s Gimard cast one draw short,
and its frame shows the cast's hit counter where retail shows the magic level-up
notice. No other resident patch in the corpus has an engine switch.

**Delilas captures.** These record defects of the patcher builds they were made on
(the welded hammer slab and its stray texels, Gi's detached fist). On those images the
engine draws the same defects. To see the same battle on the current patch, put a new
`legaia-patcher` build in a directory under the capture's image name and point
`LEGAIA_PATCHED_DISCS` at it. The result checks the mod and is not a score, because
the retail frame still shows the old build.

## The corpus

Every `[[scenarios]]` block in [`scripts/scenarios.toml`](../../scripts/scenarios.toml)
whose `backup_fingerprint` resolves to a file under `saves/library/mednafen/`
or `saves/library/pcsx-redux/` is one corpus state; a backup that several
scenarios name is used once, under the first label. The scenarios with a
`resident_patch` are corpus states too, scored and filed under
`patched_states` ([above](#the-ratchet) for how they are kept apart). Each
state is classed by the game-mode word and the scene label:

| Class | Retail condition | Seeded |
|---|---|---|
| `field` | mode `0x03`, a non-overworld scene, a plausible player pointer | yes |
| `world_map` | mode `0x03` on a kingdom overworld (`mapNN`) | yes |
| `field_init` | mode `0x02`, the scene mid-load | no |
| `battle` | mode `0x14` / `0x15` | yes ([below](#battle-states)) |
| `menu` | mode `0x17` (title, save screens, the pause menu) | the pause-menu screens and the title front end ([below](#menu-states)) |
| `minigame` | mode `0x19` | the slot machine at rest on a door entry ([below](#minigame-states)) |
| `cutscene` | mode `0x1A` / `0x1B` (STR playback) | the movie frame, image only ([below](#movie-states)) |
| `other` | anything else | no |

Unseeded states stay in the report with their reason, so its summary also shows what
the check does not reach. A minigame that retail shows inside a field-run frame (the
casino floor, the dance hall before the song) is a `field` state and is scored as one.

### Names of field states

A field state is scored as the scene that is running, which can differ from the label.
A walked door writes the destination's label to `0x8007050C` with the scene-change
packet. The field init loads the block some frames later and stores its raw CDNAME
define to `0x80084540`. A capture between the two has the new label but still shows the
old scene's frame, camera, player and track. The corpus scores it as the scene that the
define names, and records the label as `pending_scene` in the detail
(`RetailObs::settle_on_loaded_scene`; [the arrival
states](retail-compare/divergence-arrival.md#arrival-states-are-captured-before-the-town-runs)).

Such a state holds the old scene's records. The engine leaves that scene when the
gate's resume replays the scene change. A still samples at the gate's deadline. A [walk
film](walk-film.md) starts at the gate if the engine reaches it, as
`s2_rimelm_town01` and `son_arrival_from_doman` do on the outgoing world map, deep into
its cutscene. If the engine never reaches the gate, the state is seeded again with the
gate at the end of the settle window, and the film runs from there. An example is
`doman_arrival_from_korb2`: it holds map03's flat `49` on its idle `26` at `+0x2E`, a
record that the engine's map03 never runs as a context.

## Retail observables

| Observable | Address | Notes |
|---|---|---|
| scene label | `0x8007050C` | CDNAME label, 8 bytes |
| loaded scene | `0x80084540` | raw CDNAME define of the loaded block ([above](#the-corpus)) |
| game mode | `0x8007B83C` | the next-mode word the dispatcher reads |
| player `(X, footing, Z)` | `*0x8007C364 + 0x14/0x16/0x18` | `i16`s; the footing is the floor sample under the player |
| camera pitch / yaw | `0x8007B790` / `0x8007B792` | 12-bit angles |
| GTE `H` | `0x8007B6F4` | |
| camera eye | `0x800840B8/BC/C0` | the view builder's translation words |
| camera focus | `0x80089118` / `0x80089120` | the world X / Z the view orbits, stored negated |
| headings | `actor + 0x26` | the player's, and every field-actor-ticked (`FUN_8003BC08`) node's keyed by its flat record `+0x50` ([the facing channel](retail-compare/channels.md#the-facing-channel)) |
| BGM track word | `0x8007BAC8` | written by op `0x35`'s start arms |
| fog-pool gate | `0x8007B854` | written only by op `0x4C` nibble 3 ([field-ambient-fx](../subsystems/field-ambient-fx.md#mechanism-4---the-ambient-particle-emitter)) |
| visible-tile window | scratchpad `0x1F8003E8..EB` | four signed tile offsets ([encounter](../formats/encounter.md#the-scratchpad-window-0x1f8003e8eb)); read off the state's scratchpad image, not main RAM |
| party / flags / bag / gold | `0x80084140`, `0x1A18` bytes | the live game-state window |
| displayed frame | VRAM + display registers | [below](#the-image-channel) |

The live game-state window is the front of a save block, byte for byte: the save
composer copies these bytes over its buffer
([save-screen](../subsystems/save-screen.md#which-buffer-the-sum-runs-over)). The
corpus pads it to a block and reads it through
`legaia_save::SaveFile::from_retail_sc_block`, as a memory-card load does. Both
sides therefore have party, story flags, the 256-slot bag and gold in the
engine's own format.

A PCSX-Redux state carries its GPU as one protobuf submessage: the `GPUSTAT`
word, a `0x400`-byte log of the last value written to each GP1 command, and
the 1 MiB VRAM. `psx_pcsx_redux::gpu` finds it by shape (a `0x400` and a
`0x100000` member side by side) and reads the display start off `GP1(0x05)`
and the mode off `GP1(0x08)`. A mednafen state stores the same two values as
`DisplayFB_XStart/YStart` and `DisplayMode`, so states from both emulators are
cropped by one rule.

## The seeding model

A state is seeded in these steps:

1. The save is loaded through the engine's card-load path: story flags, then the
   scene entry, then party, flags, bag and gold.
2. The player is placed on retail's `(X, Z)`.
3. The camera's arrival snap is re-armed from the state's own camera block.
4. The engine is given the frame step that retail was running at.
5. The session runs until it settles.

The *image child*, the `play-window --resume-save` process that renders the engine's
frame, is seeded the same way. A save does not hold everything that happened before the
capture. Some of that history is copied from the capture, and each copied value is
listed with its reason. The rest is a limit of the check.

- [The seeding model](retail-compare/seeding.md) - how a field, overworld or menu state is put back into the engine before anything is scored.
- [Seeding: timing and phase alignment](retail-compare/seeding-timing.md) - the clocks and phases copied from a state's RAM, with the display lag taken off, so that both halves score the same moment.

## Mid-script states

A field capture taken while a spawned script record runs is not sampled a
fixed time after the scene entry. The seed reads the record's position from the
actor lists and runs the engine until its own copy is at the same position.

- [Mid-script states](retail-compare/mid-script.md) - field captures taken while a script record runs, and the gate that brings the engine to the same point.

## Battle states

A battle capture holds its whole encounter in RAM. The seed starts the same fight
from a running field with the same random stream, places the combatants and the
HUD where the capture has them, and presses buttons until the engine reaches the
capture's action state. Without any one of these steps, a channel would score low
for a reason that is not a port defect.

- [Battle states: entering the fight](retail-compare/battle-seeding.md) - what a battle capture holds, and how the engine enters the same fight on a fixed random stream.
- [Battle states: where the combatants stand](retail-compare/battle-standing.md) - positions, headings, colours and HUD glides copied from the capture.
- [Battle states: pushes, recentres and walks](retail-compare/battle-walks.md) - pushes, recentring, the attacker's walk, turn order, the open arts list and the Mystic Shield.
- [Battle states: effect parts and billboards](retail-compare/battle-effects.md) - effect parts, billboards and fades that depend on earlier passes or random draws.
- [Battle states: clips, hits, shots and rewards](retail-compare/battle-history.md) - clips, landed hits, the previous actor's shot, granted rewards and field script state.
- [Battle states: placing the phase](retail-compare/battle-phase.md) - how the seed decides where in the fight the capture was saved, and the battle-only channels.
- [Battle states: driving to the phase](retail-compare/battle-drive.md) - the presses that play the engine to the moment of the save.
- [Battle states: placing a capture inside a state](retail-compare/battle-drive-capture.md) - the clocks that place a capture inside one action state, captures that need special handling, and the open cases.
- [Battle states: replayed casts and the track word](retail-compare/battle-casts.md) - captures inside a summon, reached by replaying the cast, and the BGM track word in battle.
- [Battle states: an ease-out camera carries its history](retail-compare/battle-camera-ease.md) - the battle camera's eased tween, its yaw counter and the pins that align a capture's glide.
- [Battle states: ease-out camera cases](retail-compare/battle-camera-ease-cases.md) - the worked captures behind the ease-out camera rules, each a start no word records.

## Menu states

A menu capture (mode `0x17`) stores its screen in the menu overlay's sub-screen
word `DAT_801E46A4`. A pause-menu screen is reached with pad input, and a screen
that a script opens is opened the way the script does it. If the word is clear,
the capture is of the title screen.

- [Menu, movie and minigame states](retail-compare/other-states.md) - how menu, movie and minigame captures are seeded and scored.

## Movie states

An STR movie (modes `0x1A` / `0x1B`) has nothing to seed. Only the image channel
is scored, against the movie frame that the stream word names.

- [Menu, movie and minigame states](retail-compare/other-states.md) - how menu, movie and minigame captures are seeded and scored.

## Minigame states

A minigame capture (mode `0x19`) identifies its minigame by the door warp's
sub-id. The seed loads the scene that the player left and takes the same warp.
Only a phase that the warp or a fixed pad sequence reaches can be seeded.

- [Menu, movie and minigame states](retail-compare/other-states.md) - how menu, movie and minigame captures are seeded and scored.

## Channels

Each channel scores in `[0, 1]` and a state's score is the mean of its measured
channels; a distance scores `1` inside a tolerance and falls linearly to `0` at
a cut-off.

- [Channels](retail-compare/channels.md) - every scored channel's rule, including the facing and npcs channels.

## The image channel

The image channel compares the frame retail had on screen with the frame the
engine draws for the same state. For the score to measure accuracy, the two frames
must cover the same rows, follow the same rasteriser rules and show the same
instant. The pages below describe how each of these is arranged.

- [The image channel](retail-compare/image.md) - how retail's displayed frame and the engine's frame are made comparable, and the pixel scores.
- [A drive's frame is the one the display showed](retail-compare/displayed-frame.md) - the display-lag retake of a battle drive: which pose, camera and step the image child draws.
- [The displayed frame: what the RAM proves](retail-compare/displayed-frame-floor.md) - the older table's floor, once-built tables, the striker's heading and stale rings.
- [The displayed frame: casters, strikes and shots](retail-compare/displayed-frame-shots.md) - per-case rules for casters, strikes and camera shots on the displayed frame.

## Divergence shapes

Low scores fall into a small number of kinds, and each kind has a usual cause.
Examples are a frame that matches retail's other framebuffer, an emulator's dither, a
mesh that retail does not draw, script history that a card load undoes, and a
clock that the seed does not replay.

- [Divergence shapes](retail-compare/divergence.md) - the shapes a low score takes and what each indicates, with the framebuffer and ghost cases.
- [Divergence shapes: field scripts, flags and geometry](retail-compare/divergence-field.md) - field divergences from script history, entry flags and wall / floor geometry.
- [Divergence shapes: arrivals, tracks and cutscene captures](retail-compare/divergence-arrival.md) - field divergences from glide timing, arrival focus, held tracks and mid-cutscene captures.

## See also

- [capture-coverage](capture-coverage.md) - how much of the disc's content the
  corpus covers: which scenes, monsters, enemy attacks, casts and screens a
  retail state shows, and the ranked worklist of the rest.
- [cast-sequence-oracle](cast-sequence-oracle.md) - one cast recorded on both
  sides and scored frame by frame, paired on the action state machine's
  clock.
- [recomp-differential](recomp-differential.md) - the frame-tagged
  differential against the static recomp.
- [host-drift](host-drift.md) - the three-host parity gates.
- [mednafen-automation](mednafen-automation.md) and
  [pcsx-redux-automation](pcsx-redux-automation.md) - how the library states
  are captured and catalogued.
