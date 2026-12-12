# Retail comparison corpus

A corpus-wide oracle: for every retail save state in the library that the
engine can be put into, seed the engine into the same situation, let it
settle, and score what it shows against what retail showed - per channel,
per state, with a ratcheted summary. It is the breadth sibling of the
single-subsystem oracles (`field_camera_zone_oracle`,
`retail_frame_oracles`, `vram-oracle`, `audio-trace`): those pin one
mechanism exactly, this one asks how far the whole port is from retail at
every captured moment, and ranks the moments by how far.

Nothing here runs an emulator. A save state's RAM holds every retail
observable the corpus compares, and its VRAM holds the frame on the TV - the
display registers say which rectangle - so retail's side is read offline, the
way `mednafen-state vram-dump --display-crop` reads it.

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

A state the engine cannot be seeded into stays in the report with its reason.
Start with [Running it](#running-it) and [Reading the report](#reading-the-report);
the sections after them define the model the scores come from.

**A still cannot see a cast.** The corpus scores one frame per state, and a cast runs
for hundreds of vsyncs, so a high image score on a `*_mid_cast` state says that frame
is close and nothing about the order, timing or length of the cast around it: an arm
that runs late, a record seated all at once and a missing camera arm can all sit in
frames no state holds. On most summons the state's one instant is the white flash,
which the metric cannot see under. Before treating a cast as matched, record it with
the [cast-sequence oracle](cast-sequence-oracle.md).

## Contents

- [Running it](#running-it)
  - [Parallel states and the result cache](#parallel-states-and-the-result-cache)
- [Reading the report](#reading-the-report)
- [The ratchet](#the-ratchet)
- [The corpus](#the-corpus)
- [Retail observables](#retail-observables)
- [The seeding model](#the-seeding-model)
- [Mid-script states](#mid-script-states)
- [Battle states](#battle-states)
- [Menu states](#menu-states)
- [Movie states](#movie-states)
- [Channels](#channels)
- [The image channel](#the-image-channel)
- [Divergence shapes](#divergence-shapes)
- [See also](#see-also)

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

The driver builds `legaia-engine` under the `release-test` profile first
(`--no-build` skips that, and `--bless` refuses it: a baseline comes from the
tree it is committed with), writes the report to `--out` (default
`captures/retail-compare/`), and exits 0 with a `[skip]` line when the
library or the extracted disc is missing; it looks for both in the worktree
and then in the main checkout.
`LEGAIA_ENGINE_BIN` names another binary to run with `--no-build`, which is how
[`full-gate.py`](build-and-test-speed.md#the-full-gate) holds one copy across its
gates; the audio and coverage drivers read it too.

Two things make it fast, and neither moves a score
([below](#parallel-states-and-the-result-cache)): states run in parallel
(`--jobs`), and a state whose inputs all match a previous run is reused from a
cache under `target/retail-compare-cache/` (`--fresh` ignores it).

The subcommand is `legaia-engine retail-compare`, which takes `--library`,
`--extracted-root`, `--manifest`, `--out`, `--images`, `--filter`,
`--flags-first`, `--write-baseline` (the driver's `--bless`),
`--check-baseline` (the driver's `--check`), `--render` / `--smoke-check`
(the driver's `--smoke`, [below](#the-smoke-tier)), and `--jobs`, `--cache` and
`--progress`, which the driver sets for you. It builds only with
`engine-shell`'s `oracles` feature, which the driver passes to its own
`cargo build`; a binary built without it names the feature instead of
running ([crate README](../../crates/engine-shell/README.md#parity-oracles)).

### Parallel states and the result cache

**`--jobs`.** A state's seed is its own engine session and its image child its
own process, so states run side by side on worker threads, default half the
cores up to 8 from the driver and 1 from the subcommand. Most of a child's wall
clock is the Vulkan driver coming up and scene load, which is why this scales
to about a dozen children. `report.json` is the same at any count: reports come
back in corpus order, the files a state writes are named for its label, states
sharing a label run in turn, and the resident-disc extraction takes a lock.
`timings.json` beside the report holds each state's wall clock, and `--progress`
prints it as states finish. The disc-gated ratchet test reads `LEGAIA_RC_JOBS`.

The window children overlap on the display, which does not matter: the capture
is an offscreen draw and the tick lock paces them. A child runs with
`LEGAIA_CAPTURE_NO_PRESENT=1`, so its window stays blank: the frames before the
capture build the same scene description but skip the window draw, since the
capture and the recorder each draw their own frame from that description and
`Renderer::render` leaves nothing a later frame samples. A cast module on the
battle band is the exception: its wash frames build on the frames before them, so
those frames still draw. To watch a kept child by hand, drop that variable from
its `.cmd.sh`.

**The result cache.** One state's report and side-by-side PNG, under a key
hashing everything the result is a function of
([`retail_compare_cache.rs`](../../crates/parity/src/retail_compare_cache.rs)):
the binary's bytes, the disc, the state file, its memory card, its manifest row,
the frame mode and every `LEGAIA_*` / `WGPU_*` variable. A rebuild is a new
binary and so misses everything; the cache pays for re-running a wider
`--filter`, resuming an interrupted run, and looking at a report again. What the
key leaves out is the GPU driver. A state whose image child failed or whose seed
failed is not stored. The newest three generations are kept.

`--bless`, `--check` and a `--smoke` run's own frames always measure (the accuracy run a smoke run compares against may reuse the cache): the driver never hands them
the cache, and the subcommand refuses `--cache` beside a baseline flag. Use
`--fresh` for a re-measure, for instance to see whether a score is a flake.

### Probing the image child's seat

Three variables expose what a battle state hands its `play-window` child.
`LEGAIA_RC_CHILD_ENV=1` prints the seat variables (a field or overworld state's
child prints its own), `LEGAIA_RC_CHILD_CMD=1` the
whole command line (enough to re-run the child by hand from its work
directory), and `LEGAIA_RC_ENV_OVERRIDE="K=V;K=V"` replaces seat variables after
the seat is computed, an empty value removing one. Entries split on newlines,
and on a `;` only where an assignment (`NAME=`) follows it, so a seat value that
is itself a `;`-joined list (`LEGAIA_SEAT_DANCE_PROPS`) passes whole. A sweep of one value under
`--fresh --filter =<label>` says which seat moves a frame before any seat code
changes; the Done-arm camera walk back
([an ease-out camera carries its history](retail-compare/battle-camera-ease.md)) was found by sweeping the
displayed yaw this way. The override is a probe only: the cache keys on every
`LEGAIA_*` variable, so an override run never feeds a normal one.

`LEGAIA_CAPTURE_GATE_LATE=<ticks>` through the override takes a gated frame
that many world ticks after its gate first opens, every seed and drive still
running (a display-lag retake counts back from the later tick). It asks
whether a residual is the frame's phase or a draw the engine lacks. The Flying
Knee stills answer it both ways: `battle_garmel_party_gala_flying_knee_mid`
reads `.969` on its gate and `.976` two ticks (one pass) later, the body's pose
closer to retail's, while `battle_ropeway_party_gala_flying_knee_mid` holds
`.990` and falls to `.942` from three ticks, and `_late` falls from `.874` to
`.818` from two. The frames hold no weapon-trail band, move-FX streak, ribbon
or near-camera ghost: dropping each pass leaves all three scores unchanged. What remained on the garmel still was its hit-spark rays: the melee ray burst (record `0x801F5484`, `+0x52` clear, so the dispatcher folds it into the full camera and no camera-relative prefix applies), drawn on the replay's strike point three pixels right of retail's until the image child seated the burst's RAM position ([a ray burst a pass short](#battle-states)).

## Reading the report

`report.md` opens with the channel means over the seeded states and the
class counts, then lists every seeded state **worst first**, each channel
with both sides' values and, when the frame ran, the side-by-side image.
The unseeded states close it, each with its reason. `report.json` carries
the same rows for scripts.

The worst states are the product. For each, decide first whether the
divergence is the instrument's - a [seeding gap](#the-seeding-model) - or
the engine's: a camera channel at 1 with a bad image is a rendering
question; a camera channel far off on a state whose label names a cutscene
is script progress; a `bgm` miss on an arrival state is capture timing
([below](#arrival-states-are-captured-before-the-town-runs)).

Environment switches that open up a battle state's channels:

| Switch | Adds |
|---|---|
| `LEGAIA_RC_CAM_TRACE=1` | to the `camera` detail: the engine's camera phase, live pose and glide target against retail's live pose and tween-table endpoints, the origin-alignment mask, and per combatant both sides' live pair, body pair, heading, clip and monster size class |
| `LEGAIA_RC_POS_TRACE=1` | on stderr, one line per drive tick: the acting seat, the action state, the camera's yaw counter, focus, glide-target focus and yaw, and each of the first four combatants' live pair, body pair, heading, clip and target |
| `LEGAIA_RC_DRIVE_TRACE=1` | on stderr, one line per tick of a replayed cast's run to its gate: the action state, the yaw counter, the close-up accumulator, every heading, the caster's body pair, the glide-target focus and the camera pose |
| `LEGAIA_RC_NPC_EXTRA=1` | on stderr, one `[npc-extra]` line for each placement the engine stands on the map with no retail node for its flat index: the `npcs` channel walks retail's nodes, so an extra is scored nowhere. What remains is a record retail ran earlier in the visit (`chapter2_garmel_pre_songi`: `P2[12]` / `P2[14]` retire slots 13..26) |
| `LEGAIA_RC_NPC_Y=1` | on stderr, one `[npc-y]` line for each drawn placement whose height stands more than 8 units from retail's, read at retail's `(X, Z)`: the `npcs` channel scores `(X, Z)` alone |
| `LEGAIA_RC_FX_TRACE=1` | on stderr, at the sampled tick: each active combatant's live pair, burn selector `+0x21F` and colour word, then the effect-VM pool (`FUN_801E0080`'s masters and children) with positions in the retail pool's whole units - the engine half of a side-by-side against the capture's `_DAT_8007BD30` pool |
| `LEGAIA_RC_SEED_TRACE=1` | on stderr, one line per stream the battle search tried (prompt, drive or cast outcome, surprise opening, measured ground drift) and one for the undrift re-run's verdict |
| `LEGAIA_RC_SEED_SCAN=1` | the battle search runs every stream instead of stopping at the first that reaches, so the seed trace lists each one's outcome ([pin search](retail-compare/battle-seeding.md#the-stream-at-the-entry)) |
| `LEGAIA_RC_NO_PINS=1` | drops `BATTLE_RNG_PINS`: each state scores its first reaching list stream |

The first says which component of a framing misses its endpoint and which
input put it there - a heading, a body pair, a yaw counter; the second
replays how the combatants got where they stand. A run seeded from an
[undrifted](#battle-states) capture names the ground it was seeded on in
its drift, and the capture's own pairs in the trace.

## The ratchet

`scripts/ci/retail-compare-baseline.json` holds, per state label, each
measured channel's score, plus every state's class, plus (in `pixels`) each
scored frame's [`exact`](#the-pixel-scores). The test
`retail_compare_corpus` re-runs the corpus and fails when any state's
channel falls more than `0.0005` (the JSON round-trip slack) below its
baselined score, when a frame's `exact` falls more than `0.002`
(`PIXEL_RATCHET_MARGIN`, `143` pixels) below its own, when a frame that was
identical to retail's loses a single pixel, when a baselined channel of a state the run did seed goes
unmeasured, when a seedable state fails to seed, or when no state is seeded
at all. A rise is allowed and is folded in
by a reviewed `--bless`. A bless merges into the existing file: a state
outside a `--filter`, or one the run could not seed, keeps its baselined
channels, a run without a display keeps each state's baselined image
score, and so does a state whose frame could not be produced (the run prints
`[frame-failed]`, and a later check still reports it `not measured` if the
failure repeats). A state the run did seed otherwise takes the run's channel set, so a
channel that no longer applies to it (a field state re-classed `world_map`
has no `facing`) leaves the file rather than failing every later check as
`not measured`. A baselined state missing from the local library is
skipped (backups are per-machine), and the image channel is skipped unless
the run renders frames (`LEGAIA_RETAIL_COMPARE_IMAGES=1`, which needs a
display).

A state the manifest tags with a `resident_patch` was made on a patched
disc, so it replays a modified executable and its RAM and frame are not
retail's: it is a mod state (the Delilas party swap, shiny-Seru, the location
rename, the seed-code starting bag), and `resident_patch` is the manifest's
one non-retail marker. Those states stay in the corpus - several are the only
capture of their scene - but the baseline files them in a list of their own,
`patched_states`, beside the retail list `states`, and they sit outside both
the headline and the ratchet: the channel means and the mean state score are
taken over the retail-disc states, the patched-disc states get a channel
table of their own in the report, and a drop on one prints as
`[patched-drift]` for review instead of failing the check. A bless files each
state under the list its manifest entry names, and a row found under the
other list prints as `[misfiled]` (it is still compared, by its own entry).
A difference on a patched-disc state is a lead to confirm against a retail
capture, not a measured engine defect, and nothing that reads the baseline as
the retail scores (the site's frame-match tile, `play-depth.py`) takes
`patched_states` in.

`retail-compare.py --check-split` holds the two lists to the manifest with
neither the disc nor a build, and runs in the Repo Gates job: every
`patched_states` row must name a scenario with a `resident_patch`, every
`states` row one without, and the scenarios sharing one backup must agree.
The loosening gate reads `patched_states/<state>/<channel>` under the same
`states/...` key, so moving a row between the lists is no loosening and a
fall on a patched-disc state still needs its ledger entry.

A patched-disc scenario that also names the image it was made on
(`resident_disc`, the file name `legaia-patcher` wrote) runs the engine on
that image's own files, so a party-swap capture's fighter is the same mesh on
both sides. The image is looked up by name in the directories
`LEGAIA_PATCHED_DISCS` lists, else beside `LEGAIA_DISC_BIN` and one directory
up; its `PROT.DAT`, `CDNAME.TXT` and `SCUS_942.54` are extracted once under
the report directory (`resident-discs/`). The name may carry a subdirectory
(`old/legaia_shiny_charm_100.bin`). Each such state's report entry names the
disc the engine ran. An image missing from the machine falls back to the
retail disc: the report flags the state at its head and in its entry, and the
ratchet neither compares it against the baseline (cut on its own image) nor
writes it into one - `--check` prints it as `[skip]` with the reason. The
images are never committed.

A `shiny-seru` state also replays that build's battle-entry draw. The patch's
setup routine calls `rand()` once at battle init for its shiny roll
(`legaia_code_hooks::shiny_seru`), ahead of the formation draws, and the
engine's twin is the `WorldToggles::shiny_seru` roll. Both halves run the
[retail-faithful mode](retail-compare/seeding.md#both-halves-run-retail-faithful), which turns that
roll off, so the run sets `RetailBattle::resident_shiny_seru`: the headless
seed turns the roll back on and the child gets `LEGAIA_BATTLE_SHINY_SERU=1`,
and both sides deal the fight off the same stream position the build did.
Without it the child replays `shiny_refactor_gimard_levelup`'s Gimard cast
one draw short, and its frame shows the cast's hit counter where retail shows
the magic level-up notice. No other resident patch in the corpus has an
engine switch behind it, so every other state runs the pin unchanged.

Which image a state was made on is read off its resident executable: every
`SCUS_942.54` byte where a candidate image differs from retail must hold the
candidate's value in the state's RAM, and what else differs must fall inside
the runtime mask of the retail-clean states (the same mask
[`patch_taint_audit.py scan`](pcsx-redux-automation.md#patched-disc-taint)
learns). The executable cannot tell builds apart that share it - the three
Delilas images do - and there the capture's own description names the image.

The Delilas captures record defects of the patcher builds they were made on
(the welded hammer slab and its stray texels, Gi's detached fist), and on
their own images the engine draws those defects too. Pointing
`LEGAIA_PATCHED_DISCS` at a directory holding a fresh `legaia-patcher` build
under the capture's image name renders the same battle instant on the
current patch instead - a check of the mod, not a score: the retail frame
still shows the old build.

The test is disc-gated (`LEGAIA_DISC_BIN`) and finds the library and the
extracted disc through `LEGAIA_SAVES_LIBRARY` / `LEGAIA_EXTRACTED_DIR`
before the repo-relative defaults - in a git worktree the data lives in the
main checkout.

## The corpus

Every `[[scenarios]]` block in [`scripts/scenarios.toml`](../../scripts/scenarios.toml)
whose `backup_fingerprint` resolves to a file under `saves/library/mednafen/`
or `saves/library/pcsx-redux/` is one corpus state; a backup several
scenarios name is walked once, under the first label. The scenarios with a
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

Unseeded states stay in the report with their reason, so the summary counts
what the instrument cannot reach instead of dropping it. A minigame the
retail state shows *inside* a field-run frame (the casino floor, the dance
hall before the song) is a `field` state and is scored as the field it is.

A field-run state is named by the scene it is **running**, which is not
always the label. A walked door writes the destination label to `0x8007050C`
with the scene-change packet, frames before the field init loads the block
and stores its raw CDNAME define to `0x80084540`. A capture in that window
shows the outgoing scene - its frame, camera, player and track - under the
incoming label, so the corpus scores it as the scene the define names and
records the label as `pending_scene` in the detail
(`RetailObs::settle_on_loaded_scene`;
[the arrival states](#arrival-states-are-captured-before-the-town-runs)).
Such a state holds the outgoing scene's records, which the engine leaves
with the change the gate's resume replays. A still keeps the deadline. Under
a [walk film](walk-film.md) a gate the engine meets films from its gate as
any other (`s2_rimelm_town01` and `son_arrival_from_doman` meet theirs on
the outgoing world map, deep into its cutscene), while one it never meets
is seeded again with the gate ending at the settle window, where the film
runs on from: `doman_arrival_from_korb2` holds map03's flat `49` on its
idle `26` at `+0x2E`, a record the engine's map03 never runs as a context,
so the seed ran to the deadline and no film ever started behind it.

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
| headings | `actor + 0x26` | the player's, and every field-actor-ticked (`FUN_8003BC08`) node's keyed by its flat record `+0x50` ([below](#the-facing-channel)) |
| BGM track word | `0x8007BAC8` | written by op `0x35`'s start arms |
| fog-pool gate | `0x8007B854` | written only by op `0x4C` nibble 3 ([field-ambient-fx](../subsystems/field-ambient-fx.md#mechanism-4---the-ambient-particle-emitter)) |
| visible-tile window | scratchpad `0x1F8003E8..EB` | four signed tile offsets ([encounter](../formats/encounter.md#the-scratchpad-window-0x1f8003e8eb)); read off the state's scratchpad image, not main RAM |
| party / flags / bag / gold | `0x80084140`, `0x1A18` bytes | the live game-state window |
| displayed frame | VRAM + display registers | [below](#the-image-channel) |

The live game-state window is byte for byte the front of a save block - the
save composer copies exactly these bytes over its buffer
([save-screen](../subsystems/save-screen.md#which-buffer-the-sum-runs-over)) -
so the corpus pads it to a block and lifts it through
`legaia_save::SaveFile::from_retail_sc_block`, the same parse a memory-card
load goes through. Party, story flags, the 256-slot bag and gold therefore
come out in the engine's own schema on both sides.

A PCSX-Redux state carries its GPU as one protobuf submessage: the `GPUSTAT`
word, a `0x400`-byte log of the last value written to each GP1 command, and
the 1 MiB VRAM. `psx_pcsx_redux::gpu` finds it by shape (a `0x400` and a
`0x100000` member side by side) and reads the display start off `GP1(0x05)`
and the mode off `GP1(0x08)` - the same pair a mednafen state stores as
`DisplayFB_XStart/YStart` and `DisplayMode` - so both emulators crop the
displayed frame by one rule.

## The seeding model

Seeding puts the engine into the situation a capture holds before anything is
scored: the save is resumed through the engine's own card-load path (story
flags first, then the scene entry, then party, flags, bag and gold), the player
is seated on retail's `(X, Z)`, the camera's arrival snap is re-armed from the
state's own camera block, the frame step retail ran at is handed over, and the
session settles. The image child is seeded the same way through
`play-window --resume-save`. What the seed cannot carry stays an instrument
limit, and each piece of history it copies from the capture instead is listed
with its reason.

- [The seeding model](retail-compare/seeding.md) - how a field, overworld or menu state is put back into the engine before anything is scored.
- [Seeding: timing and phase alignment](retail-compare/seeding-timing.md) - the clocks and phases the seed holds or takes back so both halves score the same instant.

## Mid-script states

A field capture taken while a spawned script record runs is not sampled a
fixed window after the entry: the seed reads where that record stood off the
actor lists and runs the engine until its own copy stands in the same place.

- [Mid-script states](retail-compare/mid-script.md) - field captures taken while a spawned record runs, and the gate that runs the engine to the same phase.

## Battle states

A battle capture carries its encounter in RAM. The seed enters the same fight
from a running field on the same random stream, stands the combatants and the
HUD where the capture holds them, and drives the engine to the capture's
action-state phase. Each step exists because leaving it out moves a channel for
a reason that is not a port defect.

- [Battle states: entering the fight](retail-compare/battle-seeding.md) - what a battle capture holds, and how the seed enters the same fight on the same stream.
- [Battle states: where the combatants stand](retail-compare/battle-standing.md) - ground, heading, tint and the HUD glides a battle capture had already landed.
- [Battle states: pushes, recentres and walks](retail-compare/battle-walks.md) - the arts list, double pushes, recentres, the walk phase, spent turns and the Mystic Shield.
- [Battle states: effect parts and billboards](retail-compare/battle-effects.md) - module parts seated every pass, turning effect banks, effect-pool billboards and the double buffer's phase.
- [Battle states: clips, hits, shots and rewards](retail-compare/battle-history.md) - the keyframe each body stands on, landed hits, the previous actor's shot, granted rewards and field script state.
- [Battle states: placing the phase](retail-compare/battle-phase.md) - the seed plans keyed on the command-flow byte, and the battle-only channels.
- [Battle states: driving to the phase](retail-compare/battle-drive.md) - the pad drive that brings the engine to a capture's action-state phase.
- [Battle states: placing a capture inside a state](retail-compare/battle-drive-capture.md) - the clocks that place a capture inside one action state, special captures and the open cases.
- [Battle states: replayed casts and the track word](retail-compare/battle-casts.md) - summon-band captures replayed rather than parked, and the BGM track word in battle.
- [Battle states: an ease-out camera carries its history](retail-compare/battle-camera-ease.md) - the battle camera's eased tween, its yaw counter and the pins that align a capture's glide.
- [Battle states: ease-out camera cases](retail-compare/battle-camera-ease-cases.md) - the worked captures behind the ease-out camera rules, each a start no word records.

## Menu states

A menu-class capture (mode `0x17`) names its screen in the menu overlay's
sub-screen word `DAT_801E46A4` ([save-screen](../subsystems/save-screen.md#sub-screen-function-pointer-table)).
The pause menu's screens are the root rows' routes - Items `0x05`, Magic
`0x0E`, Equip `0x12`, Status `0x15`, Options `0x17`, Load `0x18`, Save
`0x19` - plus the Equip row's two later steps, the slot browse `0x13` and the
candidate list `0x14` (`0x12` itself is Equip's character picker). Those are
seeded: the field seed runs (card-load resume, seat, settle), then the pause
menu is driven through its own pad path - `Start`, `Down` onto the row,
`Cross`; one more `Cross` past the character picker for `0x13`, and for
`0x14` a `Down` past Best Equipment and a `Cross` into the first slot's
candidates, one edge every `MENU_PRESS_GAP` ticks (fourteen: a screen change holds the pad
for thirteen, [`field-menu.md`](../subsystems/field-menu.md#the-window-slide-input-lock)). The headless side
presses them into `BootSession`'s menu; the image side hands the same edges to
`play-window` as a `--pad-script` after the card-load resume.

The `menu` channel is 1 when the engine's menu holds the same sub-screen
(`0x01` on the root list, the open row's id; the engine's Equip screen reads
as `0x12` in its character picker, `0x13` on its slot list and `0x14` on its
candidates). `mode` wants the engine in `Menu`; the field channels keep their
meaning, since the menu opens over the seated field.

A capture with the word clear is the title / boot family. Its screen is the
title overlay's sub-mode word `0x801F0204`
([`engine-title::title_overlay`](../../crates/engine-title/src/title_overlay.rs)):
`0x10` the live title menu with its row counter `_DAT_8007B820`, `0x14` the
`SLOT 1` / `SLOT 2` pill row CONTINUE opens, `0x0B` the Continue grid
([below](#card-screens)). Those three are seeded the way the grid is - the
child boots its own front end (`--boot-ui`) and the first edges of
`TITLE_CONTINUE_PRESSES` drive it there (`title_screen_drive`: the menu on
NEW GAME at tick `750`, on CONTINUE at `810`, the pill row at `890`) - and
score the image channel only. A scenario that names a `memory_card` mounts it
even short of the grid: no card contents show there, but the port's title
greys CONTINUE on a rack with no save (a port guard retail does not have), so
the drive onto CONTINUE needs one. `0x15` is a committed pill (the card read):
the drive picks the committed port off `_DAT_8007B834`, commits at tick `940`
and captures the card screen's own frame count since the commit
(`_DAT_801EF124`) later, with the scenario's card in port 2 (`--card`) when
the capture committed `SLOT 2`. The engine runs retail's card check
([save-screen](../subsystems/save-screen.md#the-card-check-under-now-checking)),
so a capture caught mid-check (`load_slot2_grid`, the check's 235th frame)
shows the grid of `USED` cells and the empty panel under the dialog. Any other title sub-mode (the launch fade
`0x16` a card-boot capture is caught in) is kept with a `menu not seedable:`
reason and counted as a classified limit.

The casino prize exchange (`0x20`) is entered by script and no root row routes to
it, so the seed arms it the way the counter's op `49 07 00` does
(`LEGAIA_SEAT_PRIZE`, `World::try_arm_prize_exchange`) in place of a pad drive.

A gold shop's screens (`0x1A..=0x1F`) are armed the same way, from the op `49 00`
record the state's entry-context pointer `_DAT_8007B450` names
(`LEGAIA_SEAT_SHOP`, `World::try_arm_field_shop`), and the press path past the root
window follows the sub-screen id: a state saved on a buy list's first row replays.

Past a row's confirm, the path reads the state: `0x06` and `0x07` press through the
Items command window, `0x0F` past the Magic caster picker, the apply screens
`0x09..=0x0D` and a quantity `0x1D` walk the list to the row the state confirmed
(`_DAT_8007BB88`: a bag slot, a spell id, a stock item id), `0x10` and `0x11` find the
spell in the caster's learned list, and on `0x15` the party
cursor `DAT_801E46C4`, the page cursor `DAT_801E46C0` and the step word
`DAT_801E46AC` say how far Down, how far Right, and whether the page's list is open.

A pause-menu capture keeps the field's camera words (`0x8007B790`, `0x800840B8..`,
the focus pair) where the field left them, but not the follow ease's staging
descriptor `0x801F3580`: the menu overlay loads over the field overlay's window
(`0x801CE000` up to `0x801F3xxx` differ between a walk state and a menu opened
from it, and the descriptor reads zero), so a menu state's own RAM has only the live
pose to score against. The ease runs only on a frame the player moved, so a menu
opened over a player standing mid-ease holds that ease's pose, and the pose it was
heading for is the descriptor of the capture the menu was opened from. A scenario
names that capture as its `staging_source`; the corpus reads the source's
descriptor and takes it as the menu state's staging pose when the source stands on
the menu state's live pose and player position (`RetailObs::seat_source_staging`;
the report's `staging_source` detail says which). The six `menu_*_kor_retail`
captures open the menu over `kor_field_route_walk`'s frozen ease: retail's live yaw
`1702` and eye Y `681` on both, the walk state's descriptor yaw `1605` and eye Y
`768`, which is the engine's compose to the unit ([below](#the-staging-descriptor)).
They read `camera` `1.000` on it, against `.949` on the live pose alone.

The map display (game mode `0x0D`) classes as a menu: a settled overworld field,
then `L1`. It scores no `camera`: the survey camera is staged on the frame, not on
the follow camera's globals that channel reads.

### Card screens

A Load / Save screen on its grid shows a memory card, so it is seeded only
when its scenario names the card it was captured with (`memory_card`, a file
under `saves/library/cards/`). The card screen's sub-mode word `0x801F0204`
says the grid is up (`0x0B`; the pill row reads `0x14`,
[save-screen](../subsystems/save-screen.md#loadsave-dispatch-fun_801dd35c)).
Both sides mount a copy of the card in port 1, the `SLOT 1` pill: the headless
session's save rack is built from it, and the image child gets it as
`memcard1.mcr` in a scratch `--save-dir`.

- **Pause-menu grid** (sub-screen `0x18` / `0x19`). The pause-menu drive
  takes one more `Cross` on the pill row and waits out the card read
  (`CARD_READ_SETTLE_TICKS`). Retail's save-allow word `_DAT_8007B6A8` is
  landed on the engine's scene bit (`LEGAIA_SEAT_SAVE_ALLOWED` for the
  child), so a state captured with it raised - an overworld, or a probe's
  named `ram_poked` - opens the Save row as retail did.
- **Title Continue grid** (sub-screen clear). There is no field to seed: the
  child boots its own front end (`--boot-ui`) and is driven to the grid by a
  fixed pad script (`TITLE_CONTINUE_PRESSES`, captured at
  `TITLE_CONTINUE_CAPTURE_TICK`). The state scores the image channels only.

Both add `card_panel`: the fraction of pixels of the info panel
(`CARD_INFO_PANEL`, `x 8..312`, `y 128..224`) within `24` of retail's on
every channel. It is a pixel test because the panel is 2D and drawn 1:1, so
a numeral in the wrong ink or a glyph a row off moves it where the `8 x 8`
block test does not. Like `image`, a run without a display leaves it
unmeasured. The states are `load_grid_endgame_card` and
`save_grid_endgame_card_conc`, both on the library card
`playthrough-endgame-7saves.mcr`.

What a like-for-like menu frame shows is the engine's. The Status and Equip character lists are the present
party (`DAT_80084594` over `0x80084598`,
`field_menu_dispatch::status_snapshots` and `EquipScreenModel::party_row`), not
every roster record - the New Game template seeds all four records, so a
roster walk listed Noa, Gala and Terra beside a Vahn still travelling alone.
Each row's name is the record's own `+0x2A7` display name
(`PartyState::roster_names`), so a save with a renamed hero shows
that name, as retail does.

## Movie states

An STR movie (modes `0x1A` / `0x1B`) has nothing to seed: the frame on screen is
the file's, whatever the story. A movie-class state scores the image channel
alone, in [`movie_run.rs`](../../crates/parity/src/retail_compare/movie_run.rs).
Retail's frame reads 24-bit when the dispatch slot's `+0x04` colour flag says so.
The engine's is the frame the stream word `DAT_801CAD90` names, through
`psx_mdec`, centred in the 240-line display; the word runs ahead of the buffer
on screen (`3` frames at most, the best taken and named in the detail). A tie
on `within` goes to the smaller `mae`: on a low-detail fade every candidate
scores `1.000`, and the earliest of them is a step of the fade brighter than
the frame retail showed (`movie_mv2_t900_retail`). A PCSX-Redux capture is decoded
with that emulator's MDEC arithmetic (`psx_mdec::set_pcsx_arithmetic`: a fixed-point
AAN transform, the pixel rounded once), and both movie stills then match it on
every 24-bit byte.
[`autorun_movie_state.lua`](../../scripts/pcsx-redux/autorun_movie_state.lua) makes
these states with op `4C E2`'s two stores.

## Minigame states

A minigame-class capture (mode `0x19`) names its minigame by the door warp's
sub-id `_DAT_8007BA34` (field-VM op `0x3E`, stored at `0x801E07B8`); the
scene label stays the departure scene's. The seed lands the save there and
takes the same warp (`World::request_minigame_warp`), and the image child
does it through `play-window --key-script` (the slot machine's `Ctrl+O`). Scored:
`mode`, `scene`, `minigame` and `image` (`retail_compare::minigame_run`).

Only a phase the warp itself reaches is seeded:

- **Slot machine at rest** (reel state word `DAT_801D3C84 = 1`) on a door
  entry: the battle-return flag `_DAT_8007B8B8` is up and the balance
  `DAT_801D4114` still equals the coin bank, which the init `FUN_801CEC94`
  assigns it from. A flag-clear launch carries the init's 70-coin dev
  balance; a balance off the bank is a played machine.
- The slot machine runs in the 640-wide video mode (its init sets `0x280`).
  The PSX-mode child draws the same display, `640 x 240`
  ([`renderer-port.md`](../subsystems/renderer-port.md#the-native-target)),
  and `exact`, `step` and `moved` compare the two displays pixel for pixel in
  their 15-bit words (`Frame::from_vram_display_hires`,
  `Frame::from_engine_capture`, `retail_compare_image::pixel_view`): a
  still's pixel count is `640 x 224` (`ImageScore::pixels`) and its
  side-by-side PNG is three 640-wide panels. The block `within` and `mae`
  read the pairs' means on the 320-wide frame, a separate number that never
  feeds the pixel channels or the register.
- The boot logo pass (`READ`, mode `0x11`: `publisher_logos`) runs the
  640x480 interlaced display (`FUN_8001DAF8(0x400)`). There is no world to
  seed: the child boots its own front end (`--boot-ui`,
  `corpus_run::logos_run`) and is taken at `LOGOS_CAPTURE_TICK`, inside the
  SCEA logo's hold, every frame of which is one picture. In PSX mode the child
  draws the pass on its own `640 x 480` target
  ([`boot.md`](../subsystems/boot.md#the-logo-sequencer)), and the pixel channels
  compare the whole display, `640 x 480` pixels; the block channels read its
  top 448 rows halved to the 320x224 frame.

The strips are not history: the LCG starts on a literal, so the machine the warp
builds stands on retail's symbols, and the frame needs no seat. It reads `1.000`
(from `.922`) once the machine discards the init's four draws.

- **The fishing venue's idle shore** (state word `DAT_801D926C = 0xC`). The
  venue loads its own block over the scene word, so the seed lands on the
  departure scene the mode-24 init backed up (`_DAT_8007BAC4`). State `0xB`, the
  fade in front of it, still shows what stood before: `minigame_fishing_retail_ready`
  is parked there on the rod and water of an earlier cast, and stays unseeded.
  The pond's swell is a clock of the frames since the venue opened, so the child
  takes its angle (`LEGAIA_DIAG_FISHING_SWELL`): `0x801D9118` less three passes'
  steps, the display lag's two and the one `FUN_801D03B0` adds after it stores.
- **The fishing hub's screens**: the help pages (`0x65` / `0x66`, hub row 1),
  the tackle list (`0x6E`, row 2) and the prize exchange's list, quantity
  picker and confirm (`0x78..=0x7A`, row 3), read off the hub menu's cursor
  `0x801D912C`. They are pad history with no `rand()` in it. The seed replays
  the pad from the idle shore, on the headless session and as the image
  child's `--pad-script`: Triangle opens the hub, Down to the row, Cross; a
  Cross to help page 1; Down from the equipped lure `_DAT_80084450` to the
  tackle cursor `0x801D90DC`; on the prize list, Up from its entry row (`5`) to
  the capture's cursor `0x801D90A8`, Cross and Right to its quantity
  `0x801D90B0`, Cross and Up to its confirm row `0x801D90B4`. The `minigame`
  channel adds the screen and those words.
- **The Baka Fighter's player select** (cabinet state `0x0B`): Start on the
  attract card, then Right to the capture's cursor `DAT_801DBF70` once the
  lineup takes the pad. The lineup's one `rand()` lands in a focus id no
  fighter carries, so the screen does not depend on it. The `minigame` channel
  adds the state and the cursor. The lineup's idle clips are the frame's
  clock - nothing else counts the lineup's age - so the seed reads each
  fighter's clip cursor `+0x68` and step `+0x6A` (found by its seat and idle
  clip, `baka_lineup`) and the replay takes its frame where its own lineup
  (`baka_fighter::lineup_idle_frame`) stands a game frame short of them, the
  displayed frame's lag. The two select states read `.974` to `1.000` and
  `.980` to `.998`: the fixed settle had caught the fighters mid-idle at
  other poses.
- **The slot machine's cash-out picker and rules pages** (`0x32`, `0x35`,
  `0x36`) on a machine never played (balance still the bank's): Triangle opens
  the picker, Down to its cursor `DAT_801D4110`; row 2's Cross fades into the
  rules, and a Cross once faded in turns to the payout chart. The `minigame`
  channel adds the picker's row.
- **The dance's count-in** (`DAT_801D5334` in `3..=5`), sampled at the capture's
  own banner counter `DAT_801D5158` or `GO!` accumulator `DAT_801D515C`.
- **The dance's play loop on a floor the pad never reached** (`DAT_801D5334 = 0xA`
  with the human's score `DAT_801D53CC`, latch `DAT_801D548C` and miss counter
  `DAT_801D568C` all zero), run hands-off from the count-in to the capture's song
  timer `DAT_801D5820` less the display lag's game frames (`30` a frame). The
  [minigame film](minigame-film.md) pairs every rival and camera word of a
  hands-off song, so the floor the seed reaches is the capture's; a floor the pad
  reached stays unseeded.
- **The contest hub's first visit** (arm byte `DAT_801D1A78` in `0..=5` or
  `0x15`), sampled at the capture's level `0x801D1A84` or hold `0x801D1A70`.
- **The Baka Fighter's title card** (cabinet state `DAT_801DBF44 = 1`), sampled at the capture's card clock `DAT_801DBE94`: the card's whole picture is a function of that clock, and a state word alone stands the engine on the fade-in.

A dance frame stands the display lag behind the RAM, so the gate takes the banner counter and the `GO!` accumulator back two game frames. The accumulator moves `dt * 2` a frame (`0x801CFC08` / `0x801CFC5C`), twice the counter's step, and the emit draws it doubled again as the brightness `acc * 2`: a gate that took the brightness back by the counter's lag stood one frame short, and `GO!` read one step dim on `minigame_dance_retail_go_out` and one step bright on `_go_in`.

The hall's light show is palette work on a clock of game frames, whose lengths the capture measured and the engine's fixed tick does not, and its base palettes are the walked-in field's last paint ([dance](../subsystems/minigame-dance.md#the-halls-palettes-are-the-fields-last-paint)). So a dance state's image child takes three seats, none of which changes the game:

- `LEGAIA_SEAT_CELL_SOURCES`: the palettes the cyclers captured (`retail_cell_sources`, `+0xAC` inline under `0x11` texels wide, else the heap buffer `+0xA8`), written into the hall's VRAM ahead of the tree's first pass.
- `LEGAIA_SEAT_CLUT_FX`: each cycler's adds as the displayed frame painted them. The leader is walked back through its strobe loop and each follower stands on the leader's adds at the pass of its last copy (`dance_cell_displayed`), so the floor's every-other-pass rows land a run behind the walls' on some frames.
- `LEGAIA_SEAT_VRAM_RECTS`: the strip scroller's texels.

The hall's animated props (its beams, fixtures and curtain) are clip actors on the same clock of game frames, so the child also takes `LEGAIA_SEAT_DANCE_PROPS`: each clip's `+0x68` cursor off the state, walked back the display lag's passes (`HallProps::seat_passes_back`). The engine animates them whatever the seat; the seat only stands them on the capture's phase, as the marker seat does the tiles'.

The seed takes the warp at tick `20`, ahead of the talk `koin1`'s sign-up counter
opens at tick `31` on a player the save leaves standing there; retail's warp is
the last op of the record that seated him.

What stays unseeded, and what each needs:

- **A decided spin** (`minigame_slot_machine_retail_spin_decided`, state
  `4`): the reel stops and feature rolls are `rand()` history after entry.
  The spin itself replays: from the at-rest state's LCG and `rand` words and
  the recording's press train the engine lands every one of the capture's
  words on its vsync ([slot machine](../subsystems/minigame-slot-machine.md#engine-port)).
  Seeding the image means carrying those two words and the train into the
  image child, or writing the reel positions `DAT_801D3CC0..` and the
  stopped-reel count over the engine machine's.
- **A played phase**: a Baka Fighter round (pad input and the AI's `rand()`
  picks), a cast's flight and bite rolls, the human's chart presses, the hub's legs.

## Channels

Each channel scores in `[0, 1]`; a state's score is the mean of its
measured channels.

| Channel | Score |
|---|---|
| `scene` | 1 when the engine landed in retail's scene |
| `mode` | 1 when the engine's mode is `Field` (field class) / `WorldMap` (overworld class) / `Battle` (battle class) |
| `position` | player `(X, Z)` after settling: 1 within 4 units, linear to 0 at 256 |
| `footing` | engine floor sample at retail's `(X, Z)` vs retail's footing: 1 within 2, 0 at 128 (field and overworld classes; not scored while a script holds retail's player height, [below](#a-script-held-height-is-not-a-footing)) |
| `camera` | mean of eight parts: pitch and yaw (1 within 16, 0 at 256, wrapped), `H` (1 within 4, 0 at 128), each eye word and each focus word (1 within 16, 0 at 1024); against the live pose or, on a field state, the [staging descriptor](#the-staging-descriptor), whichever the engine stands nearer |
| `facing` | field class only: mean over the player and every placement standing on its retail seat, each heading 1 within 32, 0 at 512, wrapped ([below](#the-facing-channel)) |
| `npcs` | field class only: mean over every placement retail draws or parks that no ambient stream walks: 0 when one side parks it on the off-map seat and the other draws it, exact coordinates when both park it, else its `(X, Z)` distance, 1 within 8, 0 at 128 ([below](#the-npcs-channel)) |
| `bgm` | 1 when the engine's track-select word (`SceneHost::bgm_track_word`, the park sentinel `0x1000` included) equals retail's; the detail marks a held track on either side ([below](#a-held-track)) |
| `fog_gate` | 1 when the engine's fog-pool gate equals retail's |
| `view_window` | field class only: fraction of the four visible-tile window bytes equal to the zone camera's, or to the form the decoration pass clips them to at the engine's focus - a capture can land inside the pass ([encounter](../formats/encounter.md#the-window-is-not-cleared-with-the-scene)) |
| `party` | fraction of equal fields over retail's roster: HP / MP current and max, level, the eight equipment bytes |
| `flags` | 1 - differing bits / bits set on either side, over the whole story-flag bitmap |
| `inventory` | fraction of non-empty bag slots equal, slot for slot, plus gold |
| `enemies` / `enemy_hp` / `battle_party` / `phase` | battle states only ([above](#battle-states)) |
| `menu` | menu states only: 1 when the engine's pause menu holds retail's sub-screen ([above](#menu-states)) |
| `minigame` | minigame states only: fraction of the session's words equal - the slot machine's state word and balance, the coin bank, and on a fishing exchange screen its screen, cursor, quantity and confirm row ([above](#minigame-states)) |
| `card_panel` | card-screen states only: fraction of the info panel's pixels within tolerance ([above](#card-screens)) |
| `image` | fraction of `8 x 8` blocks within tolerance ([below](#the-image-channel)) |

`party` and `inventory` are seeded straight from the retail window, so on
their own they check the seeding and whatever the settle window changes (an
entry script that grants or takes an item, a heal). `flags` does the same
for the flag bank: its misses are bits the engine's entry scripts wrote
during the settle window, or bits the save round trip does not carry.

### The facing channel

Retail's heading is `+0x26` on every actor node; the engine keeps the
player's as `render_26` and each placement's in `World::npcs.headings`, both
a half-turn from retail's space (`engine = retail + 0x800`; a placement with
no entry is the spawn default, retail `0`). This channel and the
[npcs channel](#the-npcs-channel) read those stored records, never the draw
accessors the smooth field actors interpolate (`World::field_npc_drawn_pose`),
and the seed and the image child both run under `WorldToggles::pin_retail`,
which turns `smooth_actors` off. The player is scored only while retail's
heading still equals the arrival facing `_DAT_80073EFC` the entry script's
`4C 3A` gave it (a card load zeroes it, so every card-boot state is scored);
once the pad has turned the player the heading is walk history, which the
seat replays like the position (as the arrival facing, so an entry script's
`4C 3A` in the settle window hands over the same heading) and the channel does
not score. The image child takes retail's heading whichever way it was turned,
as `LEGAIA_SEAT_HEADING`. A non-zero
arrival facing is a door's, which the card-load seed zeroes, so the seed
seats it before settling. A retail node is matched to its
placement by the flat record index `+0x50` (`N0 + slot`, `FUN_8003A1E4`), and
is scored only when the engine holds that placement within 96 units of
retail's position - a placement in the wrong place is the position's miss,
not the heading's - and not on the off-map park seat, where nothing is drawn.
A placement no script or walk has surfaced a position for stands on its MAN seat
and is not scored, since a story-history park of an undrawn marker or a captured talk
reads as a miss there; `LEGAIA_RC_FACING_DUMP` lists those as `facing-seated` lines, and
across the field corpus only two non-ambient rows there part from retail.
The detail lists every heading more than a sixteenth turn off with both
values, and tags the party-bank placements (`+0x10 & 0x01000000`). Set
`LEGAIA_RC_FACING_DUMP` to print every matched pair.

A placement the ambient motion VM is turning is not scored either
(`retail_ambient_heading`): its node runs `FUN_80038158` (`+0x10 & 0x80`, no
script or pursue context holding it under `+0x500`), and the stream variant
its PC sits in (`*(+0x80) + *(+0x84)`) carries a heading op - a directional
or home-relative step, a ramp `0x04` / `0x0D`, or the wander `0x18` - before
its loop-back. Its `+0x26` is where the stream stood at the capture instant:
a `0x04` ramp loop's phase is ticks since the entry (`cave01`'s Piura sway
between `0` and `0x800` on a 66-tick cycle, caught `24` ticks into a leg),
and a wanderer's compass point is the `rand()` stream's pick, held through
the next wait. Neither is replayed by the seed, so the heading is walk
history exactly as the player's is. The detail counts them as `ambient`; a
state whose only placements are ambient walkers measures no facing.

The channel measures whichever leg wrote the heading - an entry pose, a
cutscene face-at or rotate, a talk snap - so a remaining miss is a leg the
engine wrote differently or not at all. The phase gate
samples on the first frame the engine's record reaches retail's PC, which is
not always the frame retail is on: a record that sits on an op waiting for a
turn to land compares the engine's turn mid-ramp against retail's landed one.
`new_game_cutscene_intro_a` is held on `opdeene` `P2[18]` `+0x6F6`
(`B3 05 0A`, the wait on flat 5's compass walk `C1 05 00 C4`) behind flat 8's
40-vsync `B8 08 86 28`, and the capture itself says how long retail has sat
there: flat 5's walk cursor `+0x54` reads `54` of its `128`, with the turn
long landed. The gate aligns the two on the shot instead - the record's
4800-vsync camera glide, `939` vsyncs in on both sides - so the channel is
only as good as the record's pace against its own shot. A per-vsync capture of
the record (`scripts/pcsx-redux/autorun_opdeene_pacing.lua`) has retail reach
the walk `888` vsyncs after the glide starts, fifty-one before the capture
instant, so the 40-vsync turn has been landed for about ten.

An engine that credits a `0x4A` wait one unit per vsync reaches the walk at
`925` and is sampled fifteen vsyncs into the turn. Nothing in the record is
missing there: every wait between the glide's start and the walk holds up to
two vsyncs longer than retail's, because retail credits the three-vsync game
frame that reaches the op as well
([cutscene](../subsystems/cutscene.md#record-pacing---the-60-hz-sub-clock)).
With the wait sum moved on the game-frame grid the engine's record stands on
retail's vsync at every wait up to the last vignette (`+0x67A`, `675` vsyncs
into the glide on both sides), reaches the walk at `896`, and the turn has
landed when the gate samples it. The eight vsyncs left are the end-latch spins
on flat 5 (`AD 05 08` after clips `8`, `9` and `8` reversed: `27`, `57` and
`27` vsyncs in retail, `30`, `60` and `29` in the engine), which the actor's
clip tick paces rather than the wait.

### The npcs channel

The facing channel only scores a placement within 96 units of its retail
seat, so a placement standing in the wrong place, or one the engine draws
while retail has it parked on the off-map seat (`16320, 16320`, or half a
tile short of it on an axis, where a spawn section's `41` step after the
park seat leaves it), was scored nowhere. This channel scores where each
placement stands, matched by the same flat index, with ambient walkers left
out for the same reason as there. The detail lists every miss with both
positions and which side parks it.

The park window only classifies a node as parked. A placement both sides park
still scores its exact coordinates: 1 on retail's, 0 anywhere else. A park
seat is a script literal, and the spawn section's `41` step after it is a
whole step, so retail RAM carries no sub-step spread there - across the
field and world-map corpus every parked pair the engine holds sits on
retail's exact coordinates. A one-step miss is therefore a placement
difference (`town01` `P1[36]` without its spawn section's `41 00 01` leg
parks at `(16320, 16320)` against retail's `(16320, 16256)`), which the window
alone would have scored as a match.

Its misses fall into three shapes:

- **A record that ran on other flags.** A placement's record places it at
  scene entry from the story flags of that moment (`town01` `P1[33]`: a
  `4C 51` per flag arm, none for the parked case). The seed enters the scene
  with the capture's flags, which can be later ones. The flags channel reads
  the bitmap now, not at entry, so it cannot see this.
- **A cutscene that ran earlier in the visit and parked its cast.** The
  beat's latch is up in the save, so a card load never runs it again, and
  the cast's own records spawn them over the flags it raised.
  `town01_tetsu_topic_prompt` is caught in Tetsu's talk (`P1[10]`, flat
  `46`), not in the beat: `P2[4]` sets `0x226` as its first op (`+0x12`) and
  ends by parking flats `70` / `69` with `CC 46 51 7F 7F` / `CC 45 51 7F 7F`
  (`+0x6F7` / `+0x6FE`), and with `0x226` up and `0x227` down `P1[33]`'s
  arm at `+0x45` stands them at tile `(98, 13)`. In
  `nivora_cutscene_delilas_intro` (parked in `nilboa` `P2[3]`) Gala (flat
  50, `P1[24]`) holds `+0x94` on `P2[0]` `+0x5D8`, his compass walk in the
  first-visit cutscene `P2[0]` - gated on, and setting, system flag `0x47C` -
  which ends by parking him (`A3 32 7F 7F`, `+0x990`); the seed enters with
  `0x47C` already set, so `P2[0]` never runs and he stands on his header
  tile `(0x50, 0x64)`. The two pushable blocks (flats 39 / 40, `P1[13]` /
  `P1[14]`, model 116) sit on the park seat with `+0x8C` / `+0x8D` at
  `7F 7F` and their records looping at the `0x457` test; with `0x457` set
  their own prologue moves them to the pushed tiles. The record that parks
  both and lays the bridge tiles under them is `P2[26]` (global record
  `0x68`: `A3 27 7F 7F`, `A3 28 7F 7F`, then `4C 83` fills and `4C 70` /
  `4C 71` wall paints), a **walk-on** record: six kind-1 records in
  `nilboa`'s `.PCH` sidecar ([scene-v12-table](../formats/scene-v12-table.md);
  extraction `0636`, filed under `jou` by the +2 label shift) name `b2 =
  0x1A` on tiles `(46, 63..=65)` and `(54, 62..=64)`, the two ends of the
  pushed-block bridge, which retail's player crossed on the way to Thunder
  Ravine. No op-`0x44` site in `nilboa` names `0x68`. All of these are seated
  ([`scripted_seats`](#the-seeding-model)'s park arm), and both states read
  `npcs` `1.000`. The walk-on's wall paints are not: the seed's grid keeps
  the unbridged walls. Retail's `P1[0]` region bit is `0x52C` (box
  `[26, 0 .. 126, 87]`) although the player stands at tile row `114`, in
  `0x52B`'s box `[16, 88 .. 126, 126]`: retail's last region pass ran before
  the cutscene walked the player in, and the seed's settle ran one after
  ([the band is held](#the-band-is-held)).
- **A cutscene's closing placement.** A placement can stand 64 units (half
  a tile) off the tile its spawn decodes (`(b & 0x7F) * 0x80 + 0x40`,
  `+ 0x80` instead with bit 7, `0x8003A330..0x8003A384`) for two reasons. Most are
  the spawn section's own `0x41` compass walk, which the engine plays out
  as retail does ([script-vm](../subsystems/script-vm.md)): `dolk` flats
  47 / 48, `dolk2` flat 56, the ropeway shopkeepers 46 / 50 and `izumi`
  flat 6 all stand on retail's position. The rest are a script's doing.
  `town0c` flat 59 in `rim_elm_queen_bee_battle` is caught mid-way along
  `P1[21]`'s `C1 3B 02 46` leg, which the gate now carries
  ([below](#a-capture-held-behind-a-walking-placement-gates-on-the-leg)), and
  `dolk2` flat 70 in `dolk2_market_noa` stands where `P2[7]`'s audience beat
  left it (its `+0x94` is that record's `CC 46 85 14 00 F8` face-at), a
  cutscene that ran earlier in the visit. `kor5` flat 14 (Old Deez) is the readable case:
  the cutscene `P2[3]` walks him off and puts him back with `A3 0E 20 5D` (`+0x115E`, tile `(32, 93)` =
  `(4160, 11968)`), not on his spawn byte `0xDC` (`11904`), then latches
  `0x43A` (`+0x14CB`). A later entry, retail's or the engine's, runs no
  `P2[3]` and spawns him on `0xDC`; the two `kor5` states were captured in the
  visit the cutscene ran in. `kor5_field_card_boot`, before it, scores him
  exact. The engine reaches both seats: `engine-scene-host`'s
  `kor5_old_deez_seat_disc` enters `kor5` on `0xDC`, plays `P2[3]` and lands
  him on `(4160, 11968)` with `0x43A` set.

## The image channel

Retail's drawing area is `320 x 224` at draw offset `(0, 4)` / `(0, 244)`,
and the display scans out from the same origin
([renderer](../subsystems/renderer.md#the-screen-the-gte-projects-onto-is-320x224-not-320x240)),
so the compared frame is the top `224` rows of the display crop - the rows
below are never drawn. A state whose display is not `320` wide is not
scored; every seeded corpus state's is. The port keeps a
`320 x 240` logical screen whose row `y` is retail's draw row `y` (the
`OFY = 114` bias puts the GTE origin on the same row in both).

The channel is the accuracy metric, so the child draws the frame the way the
GPU does: `--retail --psx-render`, PSX mode on the
[native target](../subsystems/renderer-port.md#the-native-target) - every
pass at the display's own `320 x 240`, with retail's vertex snap, fill rule,
texel rounding and dither. Its capture is the native frame, compared pixel
for pixel with the crop. A state made in PCSX-Redux is the one exception to
the console's rules: that emulator's software GPU takes the texel without the
console's half-texel bias, [walks a flat-shaded quad along its outline](../subsystems/renderer-port.md#the-native-target)
instead of splitting it, starts and ends a row's span on a slanted edge a
pixel further left, and dithers on its own table
([below](#a-pcsx-redux-frame-keeps-what-the-console-floors)), so its child runs with
`LEGAIA_PSX_CAPTURE_RASTER=pcsx-redux` (`PsxTexelRule::PcsxRedux`) and the
score measures the engine, not the capture's rasteriser. A Mednafen capture
matches the console's rule. Any other render mode is a capture at an integer
scale `s` of the stage (engine row `s * y` is retail row `y`), whose top
`224 * s` rows are box-filtered down by `s`; those modes are the
[smoke tier](#the-smoke-tier), never the score.

Four numbers per state:

- `within` - the fraction of `8 x 8` blocks whose mean colour is within
  `24` of retail's on every channel. This is the `image` score;
- `exact` - the fraction of pixels identical to retail's, compared as the 15-bit
  words the framebuffer holds;
- `step` - the fraction of pixels within one 5-bit step on every channel;
- `mae` - mean absolute error per channel per pixel, 8-bit units.

**An `image` of `1.000` is not an identical frame.** It says that no block of the
picture is visibly the wrong colour. A block test moves on wrong camera,
missing or extra geometry, wrong CLUTs and wrong overlays, which is what it is
for: ranking states by what a player would notice. It does not move on a
texture sampled a texel off, an edge a pixel out or a limb a pass early, and a
frame can score `1.000` with half its pixels different. `exact` is the number
that says identical ([below](#the-pixel-scores)). A retail frame whose mean luma is below `8` - a fade - is not scored:
a dark engine frame would match it and say nothing about the scene.

The engine frame comes from `play-window` run as a child in a scratch
directory whose options file pins `camera_distance = "retail"`. The window's
interactive default frames the field further out than retail, and a frame
compared at that distance scores the zoom rather than the scene.

Every presentation enhancement the window defaults on is turned off in the
child: enhanced lighting, the volumetric ground fog, the camera-occlusion
fade (it dissolves the walls around a hidden player that retail draws
opaque), the scene-entry VDF pulse, and the photosensitivity slew on the
ambient CLUT cyclers (`reduce_flashing = false` in the options file).

A `--screenshot` child is tick-locked - exactly one world tick per redraw,
whatever the wall clock did - because the draw pass feeds the simulation (the
fog step above). A wall-paced capture ran fogged scenes on a stream that
moved with machine load, which is what made image runs load-sensitive.

The report writes `retail | engine | |diff|` side by side for every scored
state. **Those PNGs are retail pixels**; the report directory must stay
gitignored (`captures/` is).

### The pixel scores

`exact` and `step` ask the stricter question, and for them the floor is zero
loss. A save state holds the ordering table and the frame, so retail's own
packets can be drawn again under the rules of the GPU that drew them. Where the
state still holds the displayed frame's table, that raster reproduces the
frame to the last pixel on both emulators (`karisto_overworld_resident` on
Mednafen, `map03_field_door_hop` on PCSX-Redux). So there is no rasteriser noise
to forgive, and a pixel that differs is one of two things:

- **the engine's**: a vertex, a texel, a colour or a draw retail did not have;
- **the seat's**: the state is drawn a pass early or late, so a walking NPC, a
  scrolling fog sheet or a clip stands on another frame. Most battle states
  hold a later table than the frame on screen, and there this share cannot be
  told from the first by the state alone.

The two emulators need their own rules, since each departs from the other by
more than a pixel of noise:

| | Console (Mednafen) | PCSX-Redux software GPU |
|---|---|---|
| Interpolated colour | rounded (starts half a unit up) | truncated |
| Interpolated texel | rounded | truncated, at the pixel centre along the row |
| Gradients | 12-bit quotients, truncated, stepped from one corner | 16.16 down the left edge, then along the row |
| Flat textured quad | two triangles | one polygon walked along its outline |
| Dither table | `-4..3` | `0..7` |
| What dithers | Gouraud and texture-blended polygons | Gouraud polygons only |
| A textured semi-transparent foreground | dithered to 5 bits, then blended | blended in 8 bits, then dithered |

The report's table gives both scores per class and emulator. Read the two
together: a high `step` under a low `exact` is colour arithmetic or a light
level one unit off; a low `step` is texels or geometry out of place.

`moved` divides the second: the pixels past one step whose retail colour stands
on a neighbouring engine pixel. So a still's loss splits as a film's does, into
colour arithmetic (`step - exact`), placement (`moved`) and the rest
(`ImageScore::loss_split`), and the report's table sums the three in pixels. Which
of those pixels has a known cause is kept in
[the register of pixel reasons](pixel-reasons.md).

A reading order for a low `exact`: the third panel of the side-by-side PNG. A
difference along outlines is a vertex a pixel off, speckle inside one polygon is
a texel or colour rule, a flat region is a level or a blend, a doubled figure is
the seat's pass. `ot-raster.py --rule console` or `--rule pcsx` then draws
retail's packets alone, to say which side of the difference is the engine's.

### The smoke tier

The clean rasteriser at the window's `3x` stage, and the enhancements over
it, are not what retail draws, so they never feed the score or the ratchet.
They are still drawn by every player, so a run in either mode guards them
against a break outright - a black frame, a pass that stopped drawing, a
misplaced stage:

```bash
scripts/ci/retail-compare.py --smoke clean      # --retail
scripts/ci/retail-compare.py --smoke enhanced   # --retail --dynamic-lighting
```

The driver runs the image corpus in accuracy mode, or takes a finished run with
`--smoke-reference`, then runs it again with `legaia-engine retail-compare
--render <mode> --smoke-check <baseline> --smoke-reference <accuracy run>` and
writes its report to `captures/retail-compare-smoke-<mode>/`.

The frames are measured against the **same engine's accuracy frame**, not
retail's. These modes are meant to differ from retail, and closeness to retail
is the wrong question: an even brightness grade fails nearly every pixel of the
image channel while the frame looks fine, and a state's own accuracy gap has
nothing to do with the mode. A frame reads as broken when any of these holds
(`SmokeFrame::broken`):

- `3%` of its pixels moved `96` or more in luma;
- `2%` of its pixels turned lit (luma `64` and up) where the accuracy frame is
  black (luma `8` and under), the shape of a halo outside the view;
- its mean luma moved `45` or more either way.

The same run fails a state it seeded that scored no frame. A white-pixel share
is deliberately not one of the measures: a summon's flash is white in every
mode, and a hair of grade tips it over a threshold. The thresholds sit between
the frames reviewed by eye as fine and enhanced lighting's emitter-brightness
defect (normalised emitter colour lit the whole scene), which the check catches
on the worst of its scenes: `rugi` and `conc` on big change, the dance hall on
light from black, the Baka Fighter scenes on big change. Scenes that defect
touched more mildly (`koin4`, `korb2`, `keikoku`) stay under them, so the tier
catches a flood and not a mild over-brightness.

The clean and enhanced frames do not run the console's polygon-size limit:
they skip an oversize primitive only when the projection garbles one of its
corners or PCSX-Redux's limit rejects it
([renderer](../subsystems/renderer.md#the-gpu-polygon-size-limit)).
A primitive the console skips and a PCSX-Redux capture draws, such as the
Genesis Tree burst's long rays in `vozz_tree_burst`, is drawn by both the
smoke frame and that state's accuracy frame.

It never writes or checks the ratchet: `--render` with `--bless` / `--check` is
refused. Patched-disc states are left out, as they are of the ratchet.

### A box on screen while the record runs on

`retock_innkeeper_talk_open` shows the innkeeper's question box with no
picker, while the talk (`retock` `P1[26]`) is parked on `AD F8 08` at
`+0xAC`, past the Yes branch's player ops, and the pager word
`_DAT_801F2734` reads `4`. State `4` is not a free box: it is the idle state
a `0x24` dispatch leaves, which keeps the rows and goes on drawing them, and
the stay offer's picker continues on `0x24`
([mes](../formats/mes.md#post-page-dispatch-state-0x19)). The engine keeps the dismissed box up until the next line loads, as retail does, and the frame reads `0.994`;
dropped on the commit, the panel would leave the frame at the same PC with no box at all.

### Native frames show what the box filter hid

At the native size a one-pixel feature counts at full strength in its block,
where a `3x` capture box-filtered down spread it over a third of one, so a
residual the clean child scored as a match can fail a block. Two such cases
are timing and effect content, not rasterisation:

- `cort_guilty_cross_mid_cast`: Guilty Cross's sphere draws three pixels
  narrow on its right edge, which is the sphere and camera three ticks after
  the frame retail shows. Taken at `LEGAIA_DIAG_CAPTURE_TICK` three ticks
  before the drive's frame, the edge matches retail's to the pixel and the
  frame scores `0.988` (`0.965` / `0.988` / `0.974` / `0.947` at twelve / nine
  / six / three ticks before the gate tick). It is not a display-lag law: retaking
  every arm-gated capture-band state one pass further back costs the rest
  (`zeto_big_wave_mid_cast` `1.000` to `0.451`,
  `cort_evolved_ultra_charge_mid_cast` `0.997` to `0.966`,
  `cort_mystic_shield_mid_cast` `0.999` to `0.983`). It is this state's own
  clock: at the gate tick the engine's camera already stands two vsyncs of
  arm 1's TR z drift past the RAM's (glide target `3428` against `3420`). The
  drift is not early; arm 0's shot lands early. Arm 1 drifts TR z `4 * step`
  and drains its word `scalar * step` on every pass (`0x801F6CC4..0x801F6D0C`),
  so the two stay locked, and the drift only stays put once the shot has
  landed (the walker stores TR z back on its endpoint until then). Retail's
  tween table holds the shot's TR z increment at `33` (endpoint `3276`), so
  retail's arm 0 started the shot under `4333`. The replay's `0x6F` pull-in
  hands arm 0 TR z `4333`, so its increment is `34` and it lands one pass
  sooner against the drift: at word `760` where retail's lands at `744`.
  Re-running the replay's walk with retail's increment of `33` lands it on
  `744`, so the whole residual is the `0x6F` pose arm 0 starts from, not
  arm 1's own clocks.
- `zeto_call_wave_mid_cast`: the engine draws one Call Wave ray horizontal
  across the left of the frame where retail has none; the failing blocks are
  that ray's.

### A black band across the top is a readback race

An engine frame whose top rows came back pure black - up to fifteen rows,
the lower edge stepping every 32 columns, every other pixel byte-identical
to a clean run of the same state - is a GPU readback race, not a frame the
scene drew: the step is the GPU's tile width, and the same child re-run
never reproduces it. It showed on a few runs in ten under heavy machine
load, and two consecutive readbacks can carry the same band, so agreement
alone does not catch it: `palma_summon_mid_cast` and `jedo_summon_mid_cast`,
both white flash frames, swung `0.036` between runs on one black stage row
across the forty top blocks. The band's texels are `(0, 0, 0, 0)`, and every
pass a frame encodes writes alpha `1`, so a texel with alpha below `0xFF` is
one the frame never wrote. `Renderer::capture_rgba` waits for the frame's own
submission before it encodes the copy, and every capture the window takes
(the single shot, the sweep, the cast-sequence recorder) goes through
`Renderer::capture_rgba_settled`: it re-reads until an opaque readback is
reproduced byte for byte by the next one. The frame is also cropped from the stage rect the window drew
into (`pause_menu::stage_transform`), not from the capture's origin, so a
surface the window manager resized off `960 x 720` still compares the
picture.

### One binary, one frame

The pixel ratchet's margin is not for noise between runs, which is nil on one
machine. It covers another GPU's float rounding, which can move a vertex that
lands on a pixel boundary and with it one polygon's edge.

A gated child is tick-locked and every seed is an environment variable, so
two runs of one binary on one state produce the same PNG byte for byte. When
they do not, the split is found in three reads, cheapest first: the child's
`capture at tick` line (the same tick rules out the gate), the draw census's
CPU VRAM (`LEGAIA_DIAG_DRAWS`; identical VRAM rules out every texel and CLUT
clock), then the census's per-triangle file for one family
(`LEGAIA_DIAG_DRAW_TRIS`), which says whether the mesh-space corners or only
their screen positions moved. `cort_evolved_pre_battle` drifted `1000` to
`1008` scored blocks that way with identical mesh corners: one placed draw's
translation moved a unit, because the coplanar draw-lift pass
(`legaia_engine_scene::coplanar_draws`) ranked a mesh's planes in hash-map
iteration order, which is per process. The planes come out in key order now.

### Comparing a frame draw by draw

A block score says where a frame differs, not which draw makes it differ.
The retail side of a per-draw comparison needs no emulator: a state's RAM
holds the frame's packets on its ordering tables
(`mednafen-state display-list --json`, `scripts/mednafen/display-list.py`
for a PCSX-Redux state), each with its CLUT, tpage, screen corners and
colour. The engine side is the draw census (`legaia_engine_system::draw_census`):
with `LEGAIA_DIAG_DRAWS=<path>` set, `play-window` keeps a census beside every
uploaded field mesh (scene meshes, the lit-row and morph copies, the ground
crop) and writes each frame's textured draws, folded through the draw's own
view-projection, as one JSON line per texture family `(CLUT, tpage & 0x1FF)`:
on-stage triangle count, how many of those wind clockwise and how many are
semi-transparent, clip-space depth range, screen bounds and mean colour word
(the VDF morph rebuilds are counted as drawn, not as authored), with the CPU
VRAM the pass samples beside it
(`<path>.vram`). Add the variable to a child's `cmd.sh`
(`LEGAIA_RC_CHILD_LOG=1`) and run

```
scripts/ci/draw-family-diff.py RETAIL.json ENGINE.jsonl
```

which prints the families one side draws and the other does not, or whose
count or colour parts. The census counts triangles before the shader's
winding test, so a family whose engine count is about twice retail's, split
between the windings, is one retail's `NCLIP` halves. Player, NPC and effect
meshes are not in the census. With `LEGAIA_DIAG_DRAW_TRIS=<clut hex>` beside
it, the child also writes that family's triangles one per line
(`<path>.tris`: draw index, screen corners, clip `w`, mesh-space corners), the per-packet level
to match against the display list's corners when a family's count parts.

#### A battle frame primitive by primitive

The draw census leaves the battle's draws out; a battle residual usually lives
one level below a family anyway, in where one primitive lands or which bucket
it links at. With `LEGAIA_DIAG_BATTLE_PRIMS=<path>` set, `play-window` keeps
the CPU copy of every upload (`Renderer::set_keep_cpu_meshes`) and writes each
battle frame as one JSON line per primitive (`legaia_engine_system::prim_census`):
every mesh draw of the frame (the backdrop, tagged `stage`; the ground grid,
bodies and ghosts, `scene`; effect parts and pool billboards, `fx`) through its
own view-projection and NCLIP word, a split quad folded back into one
four-corner packet, then every screen primitive (weapon-trail bands, ribbons,
the Theeder fan). A line gives the packet kind (`GT4s` is a semi-transparent
Gouraud textured quad), CLUT, tpage, screen corners, first colour, the draw and
primitive index, and the entry it links at: `AVSZ3` / `AVSZ4` put a battle
primitive at its corners' mean `SZ / 16`, which the census takes as clip `w`
(each corner saturated at `0`), with the draw's `DRAW_ORDER_*` word beside it
for a draw linked by another rule. The first line is the tick. The variable
reaches the child from the parent's environment, so a run is

```
LEGAIA_RC_CHILD_LOG=1 LEGAIA_DIAG_BATTLE_PRIMS=/tmp/f.jsonl \
    scripts/ci/retail-compare.py --images --filter =LABEL --jobs 1
scripts/ci/battle-prim-diff.py STATE.sstate /tmp/f.jsonl --list
```

and a kept `cmd.sh` re-runs with the variable on its line. The script walks
both double-buffer records of the state's RAM (`0x8007BF30`, the walk
`ot-raster.py` draws) and keeps the one more of whose packets pair. Packets
pair inside a family (`(CLUT, tpage)`, or kind and ABR for an untextured one)
by nearest corners, after the frame's median offset; per family the report
gives both counts, the pairs' offset and bucket difference, and the packets
missing (retail only), extra (engine only) or moved past `--moved` pixels, each
with its draw and primitive index.

The state's two tables are the RAM's frame and the one before it, not the
frame on screen: a drive's displayed frame is `2 * step` vsyncs older
([below](#a-drives-frame-is-the-one-the-display-showed)), and neither table
holds it any more. So the census is read against the tables on the engine's
own copies of those frames - the kept `cmd.sh` with `LEGAIA_DIAG_CAPTURE_TICK`
moved `step` and `2 * step` ticks past the capture tick. On those frames the
census's bucket is retail's to the entry. On `battle_rugi_rogue_element_change_mid_cast`
the two frames match the two tables cone for cone, which is what put the
still's residual in the cones' yaw clock
([cast-module](../subsystems/cast-module.md#prot-0964-element-change-rogue-wind--thunder--flame)).

A battle frame's residual is read against the state the child captured, not
the one the headless seed scored. `LEGAIA_DIAG_CAPTURE_STATE=1` in a kept
`cmd.sh` prints it on the screenshot frame: the action state, the
`ctx[+0x243]` marker, the stage ambient and backdrop cue, each roster
member's equipment, each actor's seat, heading, mode word and tint, and every
live effect sprite. `LEGAIA_DIAG_CAPTURE_VRAM=<path>` beside it writes the
battle VRAM for a byte comparison against `mednafen-state vram-dump
--out-bin`, and `LEGAIA_DIAG_FX_ALL=1` prints every effect sprite's projected
screen centre and quad bounds each frame, the engine side of the display
list's effect packets.

### The frames either side of a gated capture

A gated child captures one frame, and a draw the retail frame shows may be
missing from it or only early or late. The child logs the tick it captured on
(`capture at tick N`), and `LEGAIA_DIAG_CAPTURE_TICK=<tick>` beside a kept
`cmd.sh` takes the frame at that world tick instead of on the gate, with
every seed and drive still running. A strip of such frames around `N` is what
showed Tail Fire's hit rays forty ticks ahead of the gate - the fold on the
wrong edge, not a missing effect
([battle-action](../subsystems/battle-action.md#a-monsters-cast-lands-from-its-homing-flight)).

### A drive's frame is the one the display showed

A battle drive stops on the first engine tick that holds the RAM's phase,
but the frame on retail's screen is two game frames older than the RAM
([replayed casts](retail-compare/battle-casts.md#replayed-casts)): `2 * step` vsyncs, the step rebuilt from the
frame-duration history (`display_lag_vsyncs`). Two things are taken back by
that lag, each where the corpus measures it better
(`RetailBattle::display_retake`, `RetailBattle::displayed_camera`).

**The frame.** The parent hands the child the lag
(`LEGAIA_CAPTURE_DISPLAY_LAG`). The child notes the first tick of its current
run in the drive's state; when the gate holds and that run already held `lag`
ticks back, it names the earlier tick beside its frame (`<shot>.retake`), and
the parent runs the child again with `LEGAIA_DIAG_CAPTURE_TICK` set to it.
The child is tick-locked, so the re-run walks the same frames. A party seat's
clip-age gate and every capture-band hold take it, and a monster's
magic-band clip age takes it where the gate shows another shot
([below](#a-shot-armed-after-the-displayed-frame)). A load-window capture takes
it too (`SpanGate::Loading`, [the victory camera](../subsystems/battle-round-loop.md#the-victory-camera)). A results frame opened
inside the lag (`SpanGate::Results` with its hold `gp+0xA54` under the lag,
`RetailBattle::results_opened_inside_lag`) takes it across the entry: the RAM
has opened the report or loss window and dismissed the HUD, while the screen
still shows the frame before, the party HUD up and the target plaque over it.
`battle_jou_party_wipe_results_retail` (hold `3`, lag `6`) reads `.638` to
`.755` on that retake alone. Three more pieces hold these frames:

- **The state is the sequencer's phase.** Past the end signal the drive's
  "in its state" test (`BattleDrive::in_action_state`) asks for the gate's
  sequencer phase (`SpanGate::phase_kind_held`), not the target the seat's last
  action left, so the retake counts back across the results entry and stands
  the camera on the displayed pose there. The win also writes its pose seat
  into the acting slot, as retail's victory arm does (`ctx[+0x13]`, a seeded
  seat included). `battle_jou_gala_finisher_results_retail` had kept the
  gate's own frame, the report window half raised.
- **The hold counts the results pass.** Retail's results frame zeroes
  `gp+0xA54` and adds its own pass's step (`0x8004F738..0x8004F76C`), where the
  engine opens at `0` and counts a vsync a tick, so the gate meets retail's
  hold `h` at the engine's `h - step` (`RetailBattle::engine_span_gate`).
- **The walk back stops at the results table's origin**
  (`camera_align::results_passes_back`): the framing before the results stood
  still. The win's RAM still holds the load window's stand-off, the wipe's one
  pass along the results table, each read off its one capture.

With the label the Done band's list wipe removes
([settled](../reference/re-settled-threads/battle.md#threads)), the wipe reads
`1.000` and the Gala finisher `.623` to `.976` (`camera` `.955` to `.976`:
the engine's opening tick has already stepped the results table once). The
rest keep the gate's own frame:

| Gate | Why it keeps the RAM's frame |
|---|---|
| under `lag` ticks into its state | the displayed frame belongs to the state before, which the drive reaches on its own clock; taken back across the entry the `super_queue_*` captures read `0.327` against `0.654` at the gate |
| a monster's clip age, the same shot | Tail Fire's hit rays run on the engine's own clock ([above](#the-frames-either-side-of-a-gated-capture)); retaken, both `battle_gimard_tail_fire_*` frames read lower, and the monster strikes split both ways (`battle_jouind_gilium_lv3_strike` `.953` retaken against `.850`, `battle_vozz_gizam_strike` `.921` against `.964`) |
| `Landed` | retail sat on the CD wait with its glide long landed, and the engine's gate is the tick its own glide lands: the frames before it are mid-glide (`evil_medallion_rage_battle` `0.395` retaken against `0.913`) |
| `DoneHold` | the Done band's captures part on where the replay left the bodies (`noa_levelup_fight_pre` reads lower retaken) |

A retake that lands on the state's first pass is taken. The frame driver flips the state byte ahead of the node ticks in the same pass, so that pass draws the state's own clip, its keyframe 0 where the pass committed it ([battle-actor-rendering](../subsystems/battle-actor-rendering.md#the-commits-clip-tag-ladder)). The rule that kept the gate's frame there was read off a replay whose idle commit drew the walk's advanced pose: a party seat's first strike-loop pass (`battle_garmel_party_noa_lizard_tail_open`) read `.615` retaken against `.940` at the gate. With the idle commit drawing keyframe 0 the same retake reads `1.000`, `battle_jou_party_noa_dragon_fangs_super_open` `.970` to `.999`, and no battle state reads lower.

The retake is counted in the child's ticks, and with the child in step with
the seed ([the image child plays the same fight](retail-compare/battle-seeding.md#the-image-child-plays-the-same-fight)) those are the
seed's ticks: the gate tick is the one the seed sampled, and the retake is
`lag` ticks before it. `battle_melee_hit_spark` (frame step `3`, lag `6`)
gates on child tick `536`, the seed's last, and retakes at `530`; a sweep of
the capture tick over `526..536` draws one frame per three-tick pass, and the
pass at `530..532` scores best (`0.893`, against `0.812` a pass earlier and
`0.768` a pass later). The `0.908` this state read before the halves were in
step was the frame of another fight: the child pressed one tick late from
its first press, its world left the seed's within thirty ticks, and it gated
two ticks later on a different realisation.

**The camera.** A camera still closing on its framing draws the displayed
frame well short of the RAM's pose, and the ease is fastest at its start.
The walker `FUN_8002149C` steps each component by `increment * frame_step`
a pass and the re-arm sets `ceil((gap + frame_step * increment) / 0xC)`
([battle-stage-camera](../subsystems/battle-stage-camera.md#the-tween-is-an-ease-out)),
so the pass before stood one step back and each earlier one
`gap / (0xC - frame_step)` further again (`displayed_cam_live`, the divisor
read off the table's largest increment). That read is held to the divisors
whose `ceil(before / d)` is the increment the table holds, since a rounded
quotient can name one the walker could not have used:
`battle_map03_speed_wolf_terror_scream_mid_cast`'s yaw stood `217` off on
increment `19` at step `3`, only `0xC` stores `19` there, and the rounded `11`
walked the oldest pass back `3 * 28` where retail's frame stands `3 * 25` back
(`image` `.985` to `1.000`). `battle_map02_wolf_terror_scream_mid_cast`, the
same move, stands past that walk back: its frame reads best `6` yaw units
further round, as if the pass before chased an endpoint `10` to `22` units
further than the counter's drift puts it. The walker tasks name it (yaw
`3464`, the eye and focus a pass further back too: `.986` to `1.000`;
[the walker tasks](#the-walker-tasks-name-the-root)). The child aligns its glide to that pose rather than the RAM's. On `nivora_duel_mid_blazing_slash` the case-6
yaw still has `589` to go: two passes back the camera stands some `250`
units round, the far ice crystals swing across the screen while the two
duellists hold still, and the frame read `0.611` against retail's with the
crystals `70` to `90` px off. Every action drive but a `DoneHold` takes the
displayed pose, also where its frame stays at the RAM's instant, and so does
every command-menu drive, whose close-up is usually still easing in
(`cort_evolved_battle_first_menu` `.947` to `.988`, `koru_strip_forced`
`.904` to `.945`, `evil_medallion_rage_battle` `.972` to `.992`, the four
`overworld_battle_bg_angle_*` frames to `.999`-`1.000`; no menu capture
fell). The idle orbit that owns the yaw on the round prompt is the same
clock: the battle tick takes `yaw -= step * 2` a pass (`0x801D07B8..0x801D07CC`),
and the child seats it the two passes back, each on its own step
(`display_pass_steps`). At the default step that is eight units
(`v0_1_battle_command_menu` `.976` to `1.000`); the PCSX-Redux boss prompts run
at step `3`, twelve units, where a fixed eight left the close-up on the
leader's back a few pixels round (`gaza2_card_first_menu` `.969` to `.995`,
`cort_evolved_card_first_menu` `.958` to `.986`). A landed pre-seed capture
(flow `0xFF`, action `0x0A`) sits in the wait arm, whose yaw store forks on the
round's turns-begun counter `0x801F69D0` (`0x801E2B9C`,
[battle-stage-camera](../subsystems/battle-stage-camera.md#how-a-frames-camera-is-chosen)).
Behind an earlier turn the arm drifts the yaw forward by the counter's `4 * step / 3`
a pass, so the displayed frame stood that much short of the RAM's, each pass on its
own step (`RetailBattle::display_wait_yaw_back`): `noaru_songi_pre_genocidal_cannon`
`.986` to `.994`, `noaru_slippery_v2_pre_poisonous_breath` `.993` to `.998`. On the
round's first turn every pass orbits `-2 * step`, and the pass that began the
round orbits twice. That pass opens in the commit confirm (`ctx[+6] = 0x6E`), so
the battle tick `FUN_801D0748` orbits it (`0x801D0784..0x801D07CC`, on the flow
byte read before the menu SM commits), and the commit stores flow `0xFF`, so the
frame driver runs the action SM in the same frame (`0x80047048`), whose prologue
orbits state `0x00` again (`0x801E2A3C..0x801E2A6C`) before the arm zeroes the
yaw counter and stores `0x0A`. The counter dates that pass: every `0x0A` pass
after it adds the prologue's drift, so a counter of zero means the RAM's own pass
began the round. `rikuroa_caruban_pre_fire_breath` (counter `0`, step `2`) stood
twelve units round of the RAM's yaw on screen, not eight: `.954` to `.994`;
`nilboa_koru_pre_dead_end_crisis` `.982` to `.999`, `taiku_topaz_pre_hyper_heal`
`.979` to `.990`. Under the `Far` option the prologue skips its drift and its
orbit. The engine's camera does not double the opening pass: its action SM
enters `0x00` for every actor's arm, not once a round, so the edge it sees is not
the round's.

Neither rule holds while the last action's framing still walks the yaw. A tween
table whose yaw record has an increment and a gap is `FUN_8002149C`'s to move, so
the displayed yaw is where the table walks back to (`RetailBattle::open_yaw_walk`).
The arm's own turn stood one or two units off it, which `image` does not see:
`teien_berserker_pre_spore_gas` goes from `.804` of its pixels identical to `.997`.

**A component that landed on the RAM's pass.** The magic band's framings
(`0x29..0x2E`, `FUN_801DC0A0` case `0xA` and its group shot) re-arm the table
every pass, so a component already on its endpoint is armed increment `0`. One
whose increment is still set on a zero gap therefore reached its endpoint on
the RAM's own pass, and stood short of it on the displayed frame: its gap
before that pass lay in `(inc - 1) * d + 1 ..= min(step * inc, inc * d)`, and
the walk-back takes the middle of that range, then the re-arm's share as
usual (`landed_first_pass`). Over the retail films' magic and strike bands no
set increment on a zero gap had landed earlier than that pass, and the middle
lands within a unit or two of the recording. On
`battle_balden_devil_pump_multi_cutter_mid_cast` the pitch reads `64` on
increment `1`; its recording stood at `59` two passes back, which is where the
walk lands, and the frame reads `.950` to `.985` (`battle_noaru_barra_v2_multi_cutter_mid_cast`
`.972` to `1.000`; no battle state falls). It is held to the magic band and to
a table some other component still walks: a turning shot lands its yaw inside
every pass with the rest idle, and the module states keep a once-built table's
increments after landing. The strike band read mixed (`battle_cave01_theeder_strike`
up, `battle_noa_miracle_art_combo` and `battle_melee_hit_spark` down), so it
stays out.

**The oldest pass's two roots.** Undoing a re-armed pass undoes `inc = ceil(g /
d)` with `step * inc` taken out of the gap, and the gap `w` the pass left admits
every `inc` in `ceil(w / (d - step)) ..= floor((w + d - 1) / (d - step))`. On the
oldest pass of a two-pass walk that range often holds two, each an exact
predecessor, and nothing the table holds parts them: the older ordering table
fits the pose one pass back, the tween table holds only the RAM's pass, and no
floor packet of the displayed frame survives in either primitive pool. The
actor pool does ([below](#the-walker-tasks-name-the-root)), and the pick
here stands only where its tasks do not chain.
`battle_rugi_caruban_2_fire_breath_mid_cast`'s yaw admits `3562` (the walk's
lower root) or `3565`, its pitch `22` or `19`. The image child replays the cast
forward anyway, so it picks: the parent hands it the upper root and the RAM's
pose (`LEGAIA_BATTLE_CAM_ALIGN_ALT`, `displayed_cam_live_alt`), and the child
carries its own pose of two passes before the gate by the gap between the RAM's
pose and its own at the gate, and takes for the pitch and the yaw the root that
lands on, where the gate gap is within `8` units, the carried pose within `4` of
a root and a unit nearer the upper (`pick_displayed_roots`). The eye and the
focus keep the lower root: their roots part by a unit or two, and picked this
way they read lower on two stills and higher on none. Both Caruban stills rise
(`.940` to `.994`, `.951` to `.995`, the yaw `3565`); of the nineteen
magic-band stills that carry a second root, no other moves.
`battle_jou_orb_v3_grand_beam_mid_cast`'s replay carries its yaw to `68`
against roots `47` / `44`, and keeps the lower.

No guard on the replay's landing parts the eye's and the focus's roots. Over
the twenty-one magic-band stills that carry a second root they part by two or
three units, inside what a replay lands on. Where the gate gap is zero the
carried pose names the upper root twice, `battle_jou_orb_v3_grand_beam_mid_cast`'s
TR z and `battle_rikuroa_caruban_fire_breath_mid_cast`'s TR y, and both read
lower on it (`.998` to `.997`, `.999` to `.998`). The one still that reads higher
on its upper eye and focus roots, `battle_nilboa_aluru_v2_aluru_cannon_mid_cast`
(`.982` to `.985`), has its replay land on the lower focus x exactly. Taking
every upper root instead costs the two Caruban stills `.02` each.

<a id="the-walker-tasks-name-the-root"></a>
**The walker tasks name the root.** The pool keeps the passes the tween table
forgets. Every arm spawns a fresh walker task and halts the last: the builder
`FUN_801D829C` hands its table to `FUN_80021248` (`jal` at `0x801D84A8`), which
sets the halt bit on the task `gp+0x750` names (`0x80021278..0x8002128C`),
spawns a new one off the template at `0x8007071C` and copies the table's twenty
halfwords to its `+0x80` and the table pointer to `+0x4C`. For the three
angles it stores the remaining arc `|end - live|` (the short way) at `+0x24`,
and it signs every increment by its direction (`0x80021318..0x8002144C`). The
walker `FUN_8002149C` takes `|inc * step|` off an angle's arc each pass and
lands the angle once the arc goes negative (`0x800214C0..0x80021534`). The
actor-list walk `FUN_8002519C` marks a halted node `0x0200_0000` and tears it
down the next pass, and the allocator `FUN_80020454` touches only the link
words, so a dead task's table and arcs stay in its slot (pool base
`0x8007C5AC`, stride `0xD8`) until the slot is handed out again.

So a task's angle stood at `end - sign * arc` when it last ran, and
`step * |inc|` further back before that pass. Chained from the live task (the
unmarked one holding the RAM's table), the pass before ran the dead task whose
angles stand where the live one set out from, at the step that makes them meet,
and its increments step the eye and the focus back one more pass
(`walker_tasks::displayed_raw_pose`). An angle a pass landed only bounds the
task before it (within one step of the endpoint); where that leaves several
steps the frame history's is taken, and of several tasks the one armed on the
same divisor. The oldest pass's task may have lost its predecessor to a reused
slot; its angles then come off its own arc on the history's step, whether or
not that pass re-armed it, which covers the Done arm's held pass (case 7's
stale increments). Where the chain holds it names the displayed
pose outright: the roots, the endpoint shifts and drifts, and the image child's
root pick stand aside. `LEGAIA_DIAG_S12_NO_WALKER_TASKS` turns it off.

An eye or focus word a pass landed on its endpoint leaves the chain nothing to
walk it back by, but the tasks' own arms still bound it. Each task was armed on
the builder's `ceil(|gap| / d)` over the halfwords (`lh` / `subu` / `divu`,
`0x801D8438..0x801D8474`) and walked `increment * vsyncs` on, onto its endpoint
once it passed it (`FUN_8002149C`, `0x8002156C..0x80021664`). The pin
(`walker_tasks::pinned_word`) takes the one displayed value from which every
chained task, so armed and so walked, leaves the RAM's word, and from which the
oldest task could have set out on some walk the chain allows; where several
values fit, the word stays open. The arcs alone leave the divisor a range
(Scythe Wind's arm 3 chain: `10..=15`), over which nothing pins, so the pins
read only the arm's own divisor, the builder's `0xC` where the shot is a
capture module's re-armed every pass. The words pin all together or not at all:
a pose with some words on the displayed pass and the rest on the RAM's
endpoints is neither pass's. `battle_jou_nova_v3_scythe_wind_mid_cast`'s TR z
(tasks `-1`, `-8`, `-17` toward `2816`, `2764`, `2713`) pins at `2849`, but its
focus words (`-1`, `-1`, `0`) stay open, `1..=4` off their endpoints, and TR z
pinned beside the focus left on its endpoint reads `.650` against the endpoints'
`.732`; so that still keeps every word on its endpoint. A recording of the
cast from its pre-cast state, which reaches the state's walker tasks and
`rand()` seed word on the same pass, holds the displayed focus `4` off on each
axis (`(-346, 421)` stored), and `battle_jou_orb_v3_grand_beam_mid_cast`'s
open focus z, which the arms bound to `-818..=-816`, at `-818`: the far end of
the range both times, and a forward walk from the oldest task left in the pool
reaches each value of the range alike, so the RAM alone does not pin either.
A scenario's `displayed_source` names such a state of the same run on the
displayed pass; where its angles and every word the chain names agree, the
chain's open words come off it (`walker_tasks::fill_from_displayed_source`):
`battle_jou_orb_v3_grand_beam_mid_cast` `.7187` to `.9997` and
`battle_jou_nova_v3_scythe_wind_mid_cast` `.7323` to `.9994` (`exact`), no
other battle still moved.

Where no arm's divisor is known, the arms still bound an open word to a range,
and the frame stands on the endpoint of the task that walked the displayed
pass wherever that range admits it (all the open words or none;
`walker_tasks::stand_open_words_on_endpoint`). A word whose increment is a
small gap's share lands inside the pass that task walks.
`chitei2_kemaro_v2_pre_lava_breath`'s focus x, walked `-1` toward `-296`,
`-297` and `-299` by case 8's tasks, is admitted on `-296..=-293` and stands
on `-296` (`image` `.681` to `1.000`). Over the battle stills it names eleven
frames and moves no other: `battle_kor_gaza_166_strike` `.752` to `.998`,
`battle_jou_puera_v3_strike` `.838` to `.997`, `battle_melee_hit_spark` `.767`
to `.921`, `balden_orb_v2_pre_jewel_beam` `.894` to `1.000`,
`deene_ironman_pre_jagged_earth` `.899` to `1.000`,
`rim_elm_gimard_seru_capture_after` `.922` to `1.000`,
`battle_jou_vera_v3_strike`, `taiku_thermo_pre_void_accessories`,
`battle_jou_gala_finisher_hold_retail` and
`battle_garmel_songi_hyper_wave_mid_cast` each by `.05` to `.08`. Grade
`capture`: the RAM bounds the word, the stills pick the endpoint.
`LEGAIA_DIAG_S4_NO_OPEN_WORD_ENDPOINT` turns it off. Open words the arms do
not admit there keep the walk back's value.

A word the live task landed on its own pass (armed off its endpoint, and the
RAM on the endpoint)
inside the lag is open in another way: it walked `step * |increment|` a pass
until its last, which the endpoint cut short, and the RAM keeps only the
endpoint, so the chain admits one value a unit apart for each place the
landing pass could have set out from. Where the endpoint rule leaves such
words open, each stands on the middle of its admitted run (all of them or
none, each run odd; `walker_tasks::stand_open_words_mid_range`).
`battle_deroa_jette_shadow_break_mid_cast`'s focus x, walked `+1` a vsync at
step 3 toward `-665` and admitted on `-671..=-669`, stands on `-670`: the
still reads `exact` `.7261` to `1.0000`. A run of the same fight resumed from
`battle_deroa_jette_strike` ([capture coverage](capture-coverage.md#filling-the-worklist))
reaches Shadow Break on the same `rand()` seed word with its yaw one unit off,
and its own still behaves the same way: `.7619` on the chain, `1.0000` with its
displayed-pass state as `displayed_source`, which holds `-670` in RAM. The
yaw-15 fit the still once read (`.8541`) leaned the camera to stand in for
the focus. `battle_map03_speed_wolf_terror_scream_mid_cast`'s focus z
(`53..=55`) stands on `54` (`.8065` to `.9995`). Over the battle stills it
moves nineteen, all up (among them `battle_jouind_gilium_lv3_thunder_storm_mid_cast`
`.816` to `.990`, `battle_map02_high_gomboo_steal_mid_cast` `.829` to `.977`,
`cort_evil_seru_magic_mid_cast` `.799` to `.940`, `battle_deene_lapis_strike`
`.916` to `.999`). A word an older task landed keeps its value, whether the
live task then held it (increment `0`) or walked it on: the middle there loses
as often as it wins (`battle_stone_zenoir_v2_strike`'s TR z reads `.9904` on
the endpoint and `.9721` on the middle,
`battle_balden_devil_pump_multi_cutter_mid_cast` the other way;
`battle_doman_killer_wolf_terror_scream_mid_cast`'s TR z, landed on `4838` by
the task before the live one, reads `.9930` on the walk back's `4838`, `.9902`
on the middle `4836` and `.9991` on `4837`). The middle is a best guess and
not a law: the two `displayed_source` states hold the far end of their
ranges. Grade `capture`. `LEGAIA_DIAG_S4_NO_MID_RANGE` turns it off.

The chain lands on every value a sweep or a film pinned:
`battle_kor_shade_strike` yaw `2548` (the walk back read `2539`, a sweep
`2547..2549`), `battle_vozz_mushrin_strike` `700`, `battle_dohaty_dohati_strike`
`2620`, `battle_noaru_slippery_v2_strike` `708`, `battle_geremi_ogre_strike`
`189`, `battle_cave01_theeder_strike` focus z `-520`, and the filmed held pass of
`koru_pre_*` to the unit (pitch `4058`, yaw `3598`, TR `(-113, 1280, 5995)`,
focus z `-402`), where the walk back's lower root missed pitch and depth by
three. On `battle_rugi_caruban_2_fire_breath_mid_cast` it names the walk's own
roots (yaw `3562`, pitch `22`), not the replay's pick, and reads `.960` to
`1.000`.

Over the battle states it names a pose on most re-armed framings and moves the
image on about a hundred: `battle_bubu2_spoon_white_shield_mid_cast` `.956` to
`1.000` (TR z `410` nearer the endpoint than the capture band's walk back), `battle_kor_shade_strike` `.973` to `.998`,
`battle_map02_wolf_terror_scream_mid_cast` `.986` to `1.000`, `koru_pre_*`
`.991` to `1.000`, `battle_vozz_mushrin_strike` `.986` to `.992`, net about
`+.4`. The frame's mean error falls on nearly every moved still. Two stills
lose pixels within tolerance while their mean error falls:
`battle_deene_ironman_jagged_earth_mid_cast` (`.999` to `.983`, mean error `8.9`
to `8.2`) and `battle_deene_lapis_strike` (`.987` to `.978`, `8.6` to `5.7`);
on both the backdrop lands and the residue left is on the bodies, which the
walk back's camera had been covering. Grade `disassembly` for the tasks and
the walker, `capture` for the sweeps and the film it meets.

**A results table the walker has not stepped.** A win's results frame arms its
table at the tail of its own pass (`0x8004FC80..0x8004FC90`), and a state saved
inside that pass, before the walker ran, holds the live task's whole gap as its
arc: the live words are where the pass before left them, so the walk back along
the results table stops at none (`results_passes_back`) and the display stands
one walk further back, on the task the results arm halted. That task is the
dead one whose angles sit on the RAM's and whose moving words sit on its
endpoints; its predecessor is the one task whose angles stand inside its walk,
and a word the predecessor held at increment `0` stood on its endpoint
(`walker_tasks::displayed_raw_pose_unwalked`). On
`battle_jou_gala_finisher_results_retail` the load window's case-8 stand-off
tasks land the yaw on `3100` and then `3101` (the counter's drift moves the
stand-off's endpoint), the focus on `(681, -117)` and then `(679, -119)`, and
the results table's arc is its whole `369`: the frame stands on yaw `3100` with
that focus, `image` `.570` to `.883`. Grade `disassembly` for the tasks,
`capture` for the still.

**Each pass on its own step.** The two passes the walk-back undoes need not
share a step. The frame driver stores a duration of `0x2D0` hsyncs or more in
the history as the `0x2BC` clamp but takes the step off the raw duration
(`0x800170A8`, `0x800170F8..0x80017104`), so a pass whose own entry reads the
clamp stepped `4` while the history's largest entry names `3` (`pass_steps`;
the history's write cursor is `gp+0x440`). The floor confirms it: the battle
grid's `POLY_GT4` corners sit on a fixed `0x100`-unit lattice, so a pose is
scored by how far each drawn corner lies from the lattice projected under it
(`camera_pool::older_table_step`). The table being built fits the RAM's pose
to under a pixel, and on `delilas_gi_spirit_artifact`, `gimard_burning_attack`
and `nivora_duel_pre_megaton_press` the older table fits the one-pass
walk-back at step `4` and not at `3`. Where the history's per-pass steps
differ from the largest entry's and the older table confirms the newest, the
child walks each pass back on its own step, with the re-arm divisor taken as
the shots' `0xC` wherever every moving component admits it (a small
increment pins it loosely off its own gap). Otherwise the walk-back keeps the
single step. The three Delilas Spirit captures rose with it (`0.893` to
`0.949`, `0.779` to `0.891`, `0.909` to `0.958`), their backdrop four to five
pixels closer.

**The step bytes confirm a clamp too.** The frame driver stores the step it
read off the newest entry in `0x1F800393` and copies it to `0x1F800392` only
after the frame's `VSync` (`0x80017170..0x800171D8`), so where the state holds
the scratchpad and both bytes read the `4` a clamp names, the newest entry was
a long frame, not a raw `700`, and the passes take their own steps whatever the
floor says (`frame_step::with_step_bytes`, read around the battle observables
in `read_retail`). The floor is the weaker witness on such histories: on the
library's clamped battle states under bytes `4` / `4` it fits `1`, `2` or `3`
about as often as `4`. Bytes that disagree name a state saved inside that
`VSync` wait, whose newest entry is the pass to come, and the pass the RAM
holds ran the step the wait byte `0x1F800392` still reads: where the history
less the newest entry reads that byte, the two passes on screen take its two
newest steps. `battle_map01_lippian_kiss_of_death_mid_cast` (bytes `2` / `4`,
one clamp) shows it: its record-0 ground grid stands one step-`2` pass of
the module shot behind the RAM's pose, and on step-`2` passes the displayed
camera reads exact `.564` to `.9998` (on the rung's `3` it stood yaw `2` and
TR z `55` off).
`battle_jou_party_vahn_chain_late` walks back two step-`4` passes this way,
yaw `3203` where the history's rung put `3198` (`image` `.944` to `.957`);
`battle_tunnelb_nova_scythe_wind_mid_cast` `.985` to `.992`,
`battle_jou_nova_v3_scythe_wind_mid_cast` `.992` to `.996`.

The retake behind a monster's action takes the bytes' step too
(`retake_lag_vsyncs`, `RetailBattle::display_lag`: the replay's retake
`LEGAIA_CAPTURE_DISPLAY_LAG`, the displayed phase gate, the dimmed ambient
base). Split consumer by consumer on the clamped states, that lag is the only
reader that moves a monster cast:
`battle_noaru_songi_genocidal_cannon_mid_cast` `.973` to `1.000` and
`battle_jou_aluru_v3_aluru_cannon_mid_cast` `.938` to `.950` (ambient base
`112` to `128`) on a retake of eight vsyncs. The stored frame step, the popup, spirit and
HUD-glide lags, the fade lags and the camera's own step readers move nothing
above `.002` either way. Where the bodies' rings name the passes, the lag is
theirs ([below](#the-bodies-name-the-passes)).

The battle half still keeps the history's rung in `frame_step` itself, and
not for want of a step: everything else that reads it measured both ways.
Taking the bytes' `4` there lifts monster casts
(`battle_noaru_songi_genocidal_cannon_mid_cast` `.973` to `1.000`,
`battle_jou_aluru_v3_aluru_cannon_mid_cast` `.938` to `.950`, the stage
ambient base `112` to `128`) and drops party strikes, whose hit-spark parts
walk back by the display lag (`battle_vahn_tri_somersault_super` `.977` to
`.969`, `battle_jou_cort_181_strike` `.963` to `.961`). The rule
that once parted `nivora_duel_pre_megaton_press` (`1.000` to `.958`) moved no
pass step: its passes are step `4` both ways, but the walk-back takes the
shots' divisor `0xC` only for steps that differ from `frame_step`'s rung, and
with the rung at `4` it fell back on the largest increment's estimate, `7`
for a yaw increment of `2` with `5` to go, walking the yaw back `28` where
retail's frame stands `16` back.

The confirmed steps (`display_pass_steps`) also take back the idle clip
cursors pass by pass and seat the retired glides. The glides still in flight
and the slot-B part seeds take the history's per-pass steps unconfirmed
(`pass_steps`): a glide record steps by its pass's own step, and
`zeto_call_wave_mid_cast`'s message bar shows it - elapsed `11` in the RAM,
`7` in the older table (the bar's frame top at `y = 208`), `3` on screen
(`y = 219`), where twice the history's step-`3` word would seat `5`.

<a id="the-bodies-name-the-passes"></a>

**The bodies name the passes.** The anim tick keeps each body's cursor in a ring
of one slot a pass (`+0x17A`), and a pass moves it `(step * speed * rate) >> 1`
(the entry's `+0x78`, the body's `+0x21D`). Slot `k` less slot `k + 1` is
therefore the step of that pass, whatever the duration history says: it stores
a step-`4` pass as the clamp `0x2BC`, under the `3` rung. In a battle the display lag in vsyncs
(`display_lag_vsyncs`) is the sum of the two newest (`body_ring_steps`), and two
of the history's step where no ring answers: a slot that changed clip, wrapped
or stood still says nothing, and bodies that disagree leave it to the history.
`battle_menu_rugi_barra_retail` reads `3` off the history and `4`, `4` off all
six bodies; its heal pillars and rings stand on the screen's at eight vsyncs.
Grade `disassembly` + `capture`. An older table that fits a large
step is not proof of the step either: `nivora_duel_pre_plasma_strike` and
`rim_elm_gimard_seru_capture_before` have unclamped histories of step `2`, yet
their floor fits the one-pass walk-back best at `4`, so the table moved more
than its increment says on those passes.

A cast's module shot is not held back by the walk-back but by its framing.
`gimard_burning_attack`'s floor follows its tween table (the older table
fits a step-`4` walk-back to `0.73` px against `3.34` px for the live pose),
yet aligning the child to the displayed pose changes nothing: the replay's
camera arms a different endpoint (yaw `3137` against retail's ease toward
`3582`), and `align_glide_origin` takes retail's live value only on
components whose endpoints agree.

The endpoints the alignment tests against are the RAM's, the gate tick's.
On a retaken frame the framing the engine's camera arms is two game frames
older and can stand a step short of them: case 6 on a caster drifts with the
yaw counter (`+max(1, 4 * frame_step / 3)` a pass) and with a `0x6F` depth
ramp. Tested on the retake tick, those components read as a different
framing and kept the engine's own pose. So the first run writes the framing
its camera armed on the gate tick into the `<shot>.retake` note beside the
tick, the parent hands it to the re-run (`LEGAIA_BATTLE_CAM_GATE_TARGET`),
and a pitch, yaw or eye component the retake's own framing misses but the
gate's meets is tested on the gate's (`retake_align_target`); the retake
then draws the displayed pose. The focus keeps the retake's framing: it is a
midpoint of the body pairs the retake draws, not a clock, and tested on the
gate's it framed `battle_vahn_tri_somersault_super` off its bodies. `zora_glare_petrify_pre` is the
case: at the retake its framing reads yaw `2914` and TR z `4761` against the
RAM's `2919` / `4608`, so yaw and depth stayed on the engine's `2913` /
`4865` where retail's display shows `2897` / `4910`. Vahn stands a few
hundred units in front of the focus, and those 16 yaw units moved him some
20 px across the frame while the backdrop held still (`image` `.763` to
`.971`).

A `DoneHold` takes it only where the engine's glide heads for retail's
framing on every component (`BattleCamera::glide_endpoint_matches`,
`LEGAIA_BATTLE_CAM_ALIGN_DISPLAYED`): the glide then walks retail's own step
table, so the displayed pose is one it passes through. Where a pushed target
moves the endpoint, the walk back mixes the displayed instant in the agreeing
components with the engine's own in the rest, and the RAM's pose stays.
`zora_glare_petrify_post` (case 6 on the caster, every endpoint exact) reads
`.862` on the RAM's pose and `.996` on the displayed one: the near
petrified Vahn swings across the frame's edge between the two.
`noa_levelup_fight_pre`'s case 8 frames a target the replay pushed elsewhere
and keeps the RAM's pose.

The walk back stops at the pass that armed the table: before it the camera
walked the previous framing's table, which the RAM no longer holds
(`tween_passes_back`). The action seed `0x0C` arms case 6 on the yaw
counter's `0x800` rung (`jal 0x801D5854` at `0x801E2D50`), then stores state
`0x14` and the `0x200` rung (`0x801E2F20`). Every later pass drifts the
counter in the prologue before `0x14` re-arms, so a capture reading `0x14`
with the counter still on `0x200` is the walker pass right after the seed's
arm. The `super_queue_replace_*` captures are that pass: yaw `3205` walking to
`4062`, the `0x800` rung's endpoint. Walked back both passes along the seed's
table the eye stood at depth `1965`, closer than any pose the seed's ease
passed through; one pass back it stands at `2457`, and the frames read `.656`
to `.744`.

<a id="a-walk-in-body-across-arm-0"></a>

A walk-in body's walk that began inside the display lag crosses two such
arms. The walk-in bodies store the yaw counter's `0x200` rung on arm 0 and
frame case 6 there on a style arm 0 rolls (`ctx[+0xD] = rand() % 4`), where
every later `0x70` pass stores `1` and frames half a turn round
([cast-module](../subsystems/cast-module.md#capture-walk-in-bodies)). A
capture whose counter stands within a rung of `0x200` is one pass past arm 0,
so its frame on screen was drawn on the band entry's table: the walk back
undoes the RAM's pass exactly, then runs on along the half-turned table where
arm 0's may have framed the other side. `tunnelc_xain_pre_bloody_horns`'s film
shows it. The pass its twin still holds (yaw `2991`, counter `514`) re-armed
toward `3661`, arm 0's pass (counter `512`) toward `1612` (style `0`, `0x200`
less the heading `2996`), and the frame on screen stood at `3105` on the
`0x6F` table, where the module's once-built walk back read `2719`.

That frame is the re-arm law's across arm 0. Arm 0 (`0x801F71D0..0x801F72E8`)
turns the caster onto the victim's body pair and arms case 6 on the caster's
pair before the pass's root motion moves it, so its endpoint is the caster's
ring slot `2`, the yaw `0x200` less the heading off that slot, and the style's
pitch and TR y. Undoing the RAM's pass on its own increments and arm 0's on
`ceil(gap / 0xC)` to those endpoints lands on the film's `3105` exactly, once
per style arm 0 may have rolled (`camera_align::walk_entry_poses`). The RAM does
not say which style, and the half turn or the `0x80` of pitch part the four
by far more than the replay misses by, so the image child, which keeps its own
replay set out from retail's cast start (below), stands on the candidate
nearest its own pose, the ghost bits read on it as well
(`RetailBattle::walk_entry_displayed`, `LEGAIA_BATTLE_CAM_WALK_ENTRY`,
`camera_align::pick_walk_entry`). The twin's own pose reads pitch `16`, yaw
`3095`, so arm 0 rolled a tilted style there (pitch `12`, TR y `1250`), and the
replay's focus stood `76` units of x short of the walk back's, which is where
Xain stood off retail's in its frame.

**The cast's own start.** A mid-cast RAM does not hold the camera its cast set
out from, and the band entry's ease (`0x28` to `0x6F`, re-armed every pass on
`ceil(gap / 0xC)`) still carries that start a dozen passes on. A harvest run
with `LEGAIA_SAVE_PRE` keeps the same run's state at the acting seat's `0x0A`,
and the mid-cast scenario names it as its `cast_start_source`. The corpus reads
that state's camera (`RetailObs::seat_cast_start`, the report's
`cast_start_source` detail), and the image child stands its camera on it the
first tick the caster sits in `0x0A` (`LEGAIA_BATTLE_CAM_START`). From
`tunnelc_xain_pre_bloody_horns` the engine's cast film holds retail's camera to
the unit through `0x6E`, `0x6F` and the walk's first passes, and
`battle_tunnelc_xain_bloody_horns_2_mid_cast` reads `.766` to `.935`. The other
paired stills (the enemy corpus's `*_pre_*` states beside their mid-casts)
stand on the walk back's pose at the gate, so the seat moves none of them.
The same harvest's Bull Charge pair (`tunnelc_xain_pre_bull_charge`) films to
the unit through `0x6E`, `0x6F` and the capture band's first arms and names its
source (`battle_tunnelc_xain_bull_charge_2_mid_cast` `1.000`). Its Terio Punch
pair's film parts at `0x6E` on the frame step (the engine runs a step-`3` pass
where retail runs `2`), so `battle_tunnelc_xain_terio_punch_2_mid_cast` (`.998`)
names none.

A recording is not byte-repeatable
([PCSX-Redux](pcsx-redux-automation.md#a-recording-is-not-byte-repeatable-at-any-speed)),
so a still with no pre-cast state of its own run cannot be given its own. A
near twin can stand in. `battle_tunnelc_xain_bloody_horns_mid_cast` is an
earlier harvest of the same fight, and its RAM stands where the twin's does:
every combatant within `10` units of `battle_tunnelc_xain_bloody_horns_2_mid_cast`'s
ground and the camera within `5` yaw units (`2986` against `2991`). It names
`tunnelc_xain_pre_bloody_horns` as its `cast_start_source` too. Set out from the
seed's camera its band entry eased onto yaw `3056` against retail's about `3100`
and the still kept the walk back (`.854`); set out from the twin's cast start it
kept its own replay's pose and read `.913`, Noa solid there: she stood `4` units
outside the pass's radius on the replay's focus, and `69` inside it on the walk
back's, where retail's frame ghosts her
([battle-actor-rendering](../subsystems/battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68)).
On the walk back across arm 0 both stills read `1.000` (`.926` before on the twin),
each on a plain or a tilted even style. The twin's cast start is a stand-in for
the earlier still's own history, a harness seat; the pose is the RAM's.

#### A caster's heading on a cast on itself

The cast begin skips its facing store for a self target (`beq v0,t2` at `0x801E4350`), so a monster casting on itself keeps the heading its last turn left, and a module frames from it. The seed stands the caster on the capture's (`RetailBattle::seeded_facing`): `battle_nilboa_neo_grude_power_up_mid_cast` holds heading `0` on the Power Up shot's yaw `0x800 - facing`, where the replay stands at `2048` and frames the half-turn.

#### A caster held on its ground through the cast

A monster's magic cast spawns its effects from its clip's effect script at
the caster's live pair, rotated by its heading, and nothing in the magic band
moves a monster caster. The image child therefore stands the acting monster
on the capture's ground from cast begin `0x28` through the pre-cast wait
`0x29` (`ground_snap::hold_cast_caster`), not only at the captured phase: the
replay's earlier rounds can leave it elsewhere, and its effects then spawn off
retail's (`battle_retona_viguro_lv2_thunder_break_mid_cast` seeded Thunder
Break's two masters from `(-509, 1099)` against retail's caster at
`(-434, 874)`). Only the capture's own caster is held, and only on a
capture of a monster's magic cast: the snap is that capture's ground, and
held through every monster cast of the replayed fight it moved a strike
capture's fight off the headless seed's, so the strike never reached its
phase (`battle_rugi_barra_strike`). `battle_rugi_slippery_poisonous_breath_mid_cast`
read `.966` to `.982`.

#### A monster's strike stands on the walked-back pose

The image child's alignment takes retail's live pose only on the components
whose endpoint the replay's framing agrees with. In a monster's strike loop the
replay's case 7 reads the body pairs a pass newer than the arm that built
retail's table, so the focus disagrees by a few steps and stays the engine's:
`battle_korb2_aluru_strike`'s endpoint `(54, 60)` is the midpoint on the
attacker's body at `(131, 146)`, and the RAM's body reads `(176, 173)`. `0x1E` arms case 7 on
every pass, so the walk back along the table is retail's own pose, and the
child stands on it (`RetailBattle::stand_on_displayed_pose`,
`LEGAIA_BATTLE_CAM_STAND_DISPLAYED`). The camera channel still reads the law.
It is not a general rule: over every other battle state the same stand loses
(`cort_evolved_final_crisis_mid_cast` `1.000` to `.344`,
`battle_rugi_barra_windcutter_mid_cast` `.861` to `.543`), because a shot armed
once holds a table that does not describe the passes behind it.

#### A party strike stands on the walked-back pose too

`0x1E` arms case 7 on every pass whoever strikes, so a party seat's strike-loop
capture stands on the walked-back pose as a monster's does. Aligned onto
agreeing endpoints instead, the image measured the seat: a party strike's
attacker turns onto the target as the swing carries it round, and the replay's
glide set out from its own history, so `battle_jou_party_gala_chain_mid` drew
its frame at yaw `2897` where retail's frame stood at `2972`. Retail films of
the strike (`cast-sequence.py --physical --retail-only` from the matching
`_open` or `_mid` state, which replays to the later capture exactly) put the
displayed frame two passes back: seated on the film's own pose there,
`battle_jou_party_gala_chain_mid` reads `image` `.992`,
`battle_garmel_party_noa_lizard_tail_mid` `.996` and
`battle_ropeway_party_gala_flying_knee_late` `.985`; seated one pass back,
`.821`, `.788` and `.818`.

The walk back chases the endpoint each earlier pass armed, and in a party strike
both halves of it move (`walker_end_shift`'s party arm, `party_strike_end_shift`):

- **Focus.** Case 7 focuses the midpoint of the attacker's and the target's body
  pairs. The swing's root motion carries the one and the hits knock back the
  other, so each pass's midpoint comes off both actors' rings (position slot,
  cursor slot and clip record, decoded as `framing_body` does). Gala's chain
  endpoint z stood `19`, `-10`, `-36` on the RAM's arm and the two before it.
- **Yaw.** Case 7's yaw is `ctx[+0x6DA] + 0x900 - heading`, half a turn on for
  an odd style `ctx[+0xD]`, armed before the pass re-faces the attacker. The
  heading the RAM's arm read is therefore the table's own (Gala `129` under a
  stored `157`), and the one before it is rebuilt from the rings as the bearing
  from the attacker's live pair onto the target's body pair, on whichever slot
  pairing rebuilds both of those headings. Across a target clip commit inside
  those slots the rebuild is not trusted (a hit reaction re-faces the target, and
  the rings keep no heading): the pass takes the counter's drift alone.
- **A gap that changes side.** An endpoint that turned past the pose (the
  attacker crossing the yaw it frames) was chased from the other side; the walk
  back then steps the other way rather than stopping.

The headless camera channel reads the same fact: where the snap stands the
attacker on the heading its pass stored, the strike's turn as the RAM states it
(`RetailBattle::strike_arm_turn`) is taken back off the probe's yaw
(`ground_snap::strike_heading_target`), so the channel reads the counter and the
law rather than an eight-unit slack (`battle_jou_party_gala_chain_mid` `camera`
`.979` to `1.000`, `battle_ropeway_party_gala_flying_knee_mid` `.981` to
`1.000`).

What the RAM cannot recover is the heading on the pass a target's hit
reaction re-faced it: the rings keep no heading, so the target's ring slot from
before the re-face decodes turned by the new one. An earlier state of the same
strike still holds the old heading, and the scenario names it as its
`strike_source`; the walk back decodes that slot on the source's heading where
the source holds the target on the same clip record
(`retail_compare_battle::with_earlier_headings`). From
`battle_ropeway_party_gala_flying_knee_mid` the late capture's slot-`3` target
pose decodes to `(28, -21)`, the retail film's, where the RAM's heading put it at
`(24, -14)`, and the walk back lands on yaw `2149` (`2143` before; retail's frame
stood at `2152`). The last three units were the attacker's side of the same
store: of the ring pairings that rebuild both the heading the RAM's pass stored
and the one its arm read, the walk back took the first within the slack, `(0,
1)`, `2` off each, which reads `819` two passes back. The arm's heading is the
table's own and exact, where the stored one depends on where in the pass the
state was cut, so a pairing is ranked on the arm's heading first: `(1, 1)`
rebuilds the arm's `807` exactly (the store `4` off) and reads the film's
`822`. On it the walk back lands on `2152`, `image` `.877` to `.985`, and
`battle_garmel_party_noa_lizard_tail_mid` reads `.983` to `.988`. The pairing is named by hand
where a film confirms it: a target can turn between two states without a clip
commit, and from `battle_garmel_party_noa_lizard_tail_open` the
`battle_garmel_party_noa_lizard_tail_mid` walk back turns `73` units and reads
`.983` to `.879`. Nor does it settle the pass steps where the history and the
floor disagree (`battle_jou_party_vahn_chain_late`: steps read `3, 3`, the film
ran `4, 3`, yaw `3198` against `3206`).

#### A shot whose endpoint walks with the clip

The magic band's case `0xA` re-arms on the anim cursor, so its yaw endpoint moved
on the passes the table no longer holds. `clip_clock_end_shift` reads that move
off the cursor ring when the RAM's endpoint fits the case's law, and the walk back
runs against it (`displayed_cam_live_steps`'s `end_shift`). This is a read of the
capture and changes no game state.

#### A case-6 framing's yaw walks with the counter

The states that arm case 6 before anything else on every pass (`0x14..=0x19`, `0x32`, `0x37`, `0x3C..=0x40`, `0x46`, `0x47`; `0x3E` at `0x801E3E14`) aim the yaw at `ctx[+0x6DA] - facing`, half a turn on for an odd style, and the action SM's prologue drifts that counter `step * 4 / 3` (at least `1`) on every pass ahead of the arm (`0x801E29E4..0x801E2A24`, skipped under camera option `2`).
So each pass back chased an endpoint its successor's drift short of the RAM's, and the walk back runs against those drifts pass by pass (`case6_counter_yaw_drift`), wherever the RAM's yaw endpoint is that law over the seat or its target.

`battle_taiku_topaz_hyper_heal_mid_cast` is the knife edge it settles: the RAM arms `4042` on counter `2093` at step `4`, so the passes behind it chased `4037` and `4033`, and the ghost pose lands on yaw `3878` (`3869` on the RAM's endpoint). The near-camera test there puts Vahn `1293` from the test point against a radius of `1299`, where the RAM's endpoint left him `1300` out, one unit past it, and retail draws him as the ghost (`image` `.974` to `1.000`). Grade `disassembly`.

The strike loop `0x1E` re-arms case 7 every pass (`li a1,0x7` at `0x801E36EC`) on the same counter, yaw `ctx[+0x6DA] + 0x900 - heading`, so a monster's strike walks back against the drift as well. The arm reads the heading the pass before stored and the pass then re-faces the attacker (`0x801E371C`), so the RAM's heading stands a few units off the one the endpoint subtracted (`0..=5` on the library's first swings; the law is accepted within `8`).

On a first swing the sweep onto the two-shot is still fast, and the drift decides which of the oldest pass's two exact roots the frame stood on: `battle_dohaty_dohati_strike` walks back to yaw `2620` where the RAM's endpoint alone gave `2617`, and a sweep of the displayed yaw scores best on `2620` (`image` `.992` to `.997`; `battle_noaru_slippery_v2_strike` `705` to `708`, `.982` to `.984`).

Over the battle states twenty stills rise and six fall by at most `.003` (`battle_korb2_kemaro_strike`, `battle_retockin_skull_knight_strike`), net `+.036`.

A walker whose turn `walk_heading` reads, and a party seat (`party_strike_end_shift`), carry the drift in their own shift and are left to it. Grade `disassembly` for the law, `capture` for the roots.

The turn on top of the drift is left out on a monster seat, because the rings do not rebuild it. The re-face is the same store for either side: `0x801E36F0..0x801E371C` bears from the target's body pair onto the attacker's live pair, `+ 0x800`, on every pass of `0x1E`, and the approach poll's (`0x801E3568..0x801E3588`) from the target's live pair. On the library's first monster swings the rings rebuild the two headings the RAM holds (the arm's, off the table, and the stored one) to within two units on slots `2` and `1`.
Taken one slot further for the heading the oldest pass's arm read, neither law predicts the yaw the displayed frame stands on. A sweep of that pass's endpoint shift reads best on `-16..-8` for `battle_vozz_mushrin_strike`, where the body-pair rebuild gives `+30` and the live-pair one `+62`. It reads best on `-12..-8` for `battle_stone_zenoir_v2_strike` (`+4` / `+30`), and on `0..8` for `battle_map02_wolf_strike` (`+0` / `+39`).
Slot `3` there is the walk's record, stood up to `92` units from slot `2`, so it is not the live pair the arrival pass bore from. Applied as a party seat's turn is, the rebuild costs the strike set `.16` net (`battle_vozz_mushrin_strike` `.986` to `.901`). Grade `disassembly` for the store, `capture` for the sweeps.

The two rows that read lowest disagree on which pass turned. `battle_kor_shade_strike` (a second swing, `ctx[+0x15] = 2`) walks back to yaw `2539` and a sweep reads `1.000` on `2547..2549`: on the walker's re-arm that is an endpoint `25..30` lower on the pass before the RAM's, a heading near `2190` read where the RAM's arm read `2165`. The body-pair store over every ring slot reads `2157..2165` and the live-pair one `2181..2185`, which lands on the two roots `2545` / `2548`. `battle_vozz_mushrin_strike` wants no turn on that arm: its sweep reads best on the upper root of the RAM's own heading. No single law over the rings fits both.
The walker tasks name both frames without the heading: `battle_kor_shade_strike`'s pass before the RAM's ran a task that left the yaw at `2098` and set out from `2548`, and `battle_vozz_mushrin_strike`'s set out from `700` ([the walker tasks](#the-walker-tasks-name-the-root); `.973` to `.998`, `.986` to `.992`).
Grade `capture`.

The body's own heading follows the same two laws. A capture on the strike loop's first passes, its stream cursor `ctx[+0x15]` still `0`, shows a frame two passes back whose clip-record slot can still hold the monster's walk entry: that pass ran the approach, which bears off the target's **live** pair, and the RAM's heading is the loop's, off its **body** pair.
The image child stands the attacker on the approach's bearing over position-ring slot `3` there (`ram_read::displayed_walk_heading`, the displayed seat's facing). `battle_noaru_songi_strike`'s Songi holds `2269` off Gala's body pair `(9, -33)` and drew `2298` off his live pair `(0, 0)` (`image` `.963` to `.997`);
`battle_garmel_vera_v2_strike` `.985` to `1.000`, `battle_garmel_zeto_strike` and `battle_jou_mad_golem_forced_strike` `.990` to `1.000`, `battle_map02_death_wings_strike` `.994` to `1.000`. A later swing's walk entry is the strike's own (Frog's hop, `ctx[+0x15] = 2`) and keeps the RAM's heading. Grade `disassembly` for the laws, `capture` for the slot.

A module cast that walks its caster in has the same two laws a pass earlier.
The cast-begin store faces the caster on its target's **live** pair
(`0x801E4334..0x801E43A4`), and the walking arms re-face it every pass on the
target's **body** pair ahead of their step (PROT 0952's arms 0 and 1,
`0x801F7240..0x801F7260` and `0x801F735C..0x801F7380`). A capture saved
two passes into the walk shows the frame before arm 0's first pass, the
caster still on its starting pair: the position ring's displayed slot and the
one before it hold one pair and the live slot another. There the image child
stands the caster on the cast-begin bearing over the displayed slot
(`ram_read::displayed_cast_begin_heading`). A PCSX-Redux write watch from
`tunnelc_xain_pre_bloody_horns` reads the order: `0x801E43A4` stores `3010`
(Xain at `(594, 202)`, Gala live at `(-766, 71)`), arm 0 stores `2996` twenty
vsyncs later and steps him to `(550, 196)`, and arm 1 holds `2996..3006` along
the walk. Grade `disassembly` for the laws, `capture` for the order.

The strike loop re-arms case 7 on the walker's re-arm law every pass, as the magic band re-arms case `0xA`, so its oldest pass carries the second root to the image child too (`displayed_cam_live_alt`), and the child takes it only where its own forward replay lands there (`pick_displayed_roots`). A seated strike replay rarely walks retail's sweep: `battle_vozz_mushrin_strike`'s upper root is yaw `700`, where a sweep reads best, but its replay's gate stands `33` units off the RAM's and names neither root, and `battle_stone_zenoir_v2_strike`'s (`705`) lands three hundred units off both.
`battle_nilboa_aluru_v2_strike` takes the upper pitch (`24` to `26`, `image` `.991` to `.994`), and no other state moves. Where the walker tasks chain, they name the root and no second root goes to the child.

#### A shot that re-aims every pass

The alignment takes only the components whose endpoint the replay's framing agrees
with, which suits a shot armed once. A shot re-armed every pass reads its inputs on
its own clock, so it agrees on nothing and the child would keep the replay's pose.
The strike loop (a monster's or a party seat's) and Scythe Wind's arms `3..=5` stand on the walked-back pose
outright instead (`RetailBattle::stand_on_displayed_pose`,
`LEGAIA_BATTLE_CAM_STAND_DISPLAYED`).

Terror Scream's arms `1..=4` stand there too. Each drifts the live camera every
pass, straight into the eye words and past the table's endpoint, so no endpoint
the replay's framing agrees on names them: arm 1 drifts pitch, TR y and TR z
for Terror Face (`0x7F`) and pitch, yaw and TR y for the other casters, and arms
2 to 4 drift TR z (`+= 2 * step * scalar` into `0x800840C0`,
`0x801F7C0C..0x801F7C4C`, PROT 0955;
[cast-module](../subsystems/cast-module.md#prot-0955-terror-scream)).
`battle_taiku_terror_face_terror_scream_mid_cast` reads `.609` on the agreeing
components and `.9999` on the displayed pose.

So does a walk-in body's capture whose displayed pass the walker tasks still
name (`RetailBattle::walk_entry_chained`). Its walk began inside the display
lag ([a walk-in body](#a-walk-in-body-across-arm-0)), and the chain walks back across
the table the band entry left, which the RAM's own table no longer holds, so
the frame stands on the chained pose rather than on the replay's own
(`LEGAIA_BATTLE_CAM_OWN_DISPLAYED` stays off). `battle_tunnelc_xain_bloody_horns_mid_cast`
reads `.764` on the replay's pose and `.916` on the chain's (yaw `3100`, TR z
`5030`), its twin `_2` `.792` and `.914`.

#### A capture-band retake counts from the RAM's pass

A monster's capture on the capture band's module tick (`0x70`) gates on the
module's countdown (`SpanGate::CaptureFade`), which can open a pass after the
replay pass whose parts are the RAM's: `battle_nilboa_neo_grude_power_up_mid_cast`'s
emitter `0x801F81B8` and its three rings `0x801F81D0` read waits `88` / `24`,
`120`, `216` in the RAM and on child ticks `989..992`, and the countdown's
gate opens on `992`, where the next pass has run. Counted back from the gate
the retake lands a pass too new. The parent hands the child the RAM's live
module parts as `(record, wait)` (`RetailBattle::part_ages`,
`LEGAIA_CAPTURE_PART_AGES`); the child notes the latest run of ticks its own
parts held that multiset, and when the gate opens on that run or within a
pass past it, counts the lag back from the run's first tick (`image` `.904` to
`.996`). A harness seat. A capture whose parts never hold the RAM's multiset
keeps the gate tick (`cort_evolved_ultra_charge_mid_cast`, whose rings the
replay stands on its own clock).

The same captures' image step: a monster's `0x70` capture past arm 0, with
the module's parts live and fifteen or sixteen newest passes on one other
step, runs the image child on that step (`RetailBattle::image_frame_step_seed`).
With the [mid-walk seat](../subsystems/move-vm.md#a-part-seated-during-the-walk)
a part takes its first tick on its seat's own pass, and on the child's default
step `2` that pass is half of retail's: Ultra Charge's rings stood `16` off
the RAM's wait phase until the child ran retail's `4` (`image` `.988` to
`.997`). The headless seed keeps the default, since its camera read `.998`
seeded; an arm-0 capture keeps it too, where seeded twenty frames parted on
the camera.

#### A shot armed after the displayed frame

The magic band's shot arms on the first `0x2B` pass
([battle-action](../subsystems/battle-action.md#the-cast-effect-drivers-camera-script)),
so a monster's cast captured two passes into `0x2B` displays the case-6
framing the shot replaced, and the gate's case 7 or `0xE` is a different
framing, not a later reading of the same one. The child's first run checks
when its camera armed the shot it stands on
(`BattleCamera::spell_shot_armed_at`). On a monster's magic-band clip age
(`RetailBattle::retake_on_shot_only`, `LEGAIA_CAPTURE_RETAKE_SHOT`) it
retakes when that shot was armed after the retake's tick, and the state rule
does not refuse the tick: two passes back from a step-`4` capture is the
commit pass itself, which reads `0x2A`.

The drive runs the capture's own step through `0x2A` and `0x2B`
(`RetailBattle::frame_step_seed`), since the gate is an accumulator: on the
engine's default step, accumulator `48` lands a pass later than retail's three
step-`3` passes, the clip's cursor reads `32` for retail's `36`, and two
passes back is already on the shot.

The step can rise inside `0x2B`. A pass runs on the step the frames before it
left in the ring ([the frame step](../subsystems/battle-stage-camera.md#a-pass-runs-on-the-step-the-frames-before-it-left)),
so the first `0x2B` pass, which draws the breath and arms the shot, runs on the
`0x29` frames' step and only the passes after it pay for it. Caruban's Fire
Breath on a full party (`battle_rugi_caruban_2_` / `_3_fire_breath_mid_cast`)
holds accumulator `64` over steps `2`, `3`, `3`: its ring reads `553`, `550`,
then `451` and older entries near `450`. The seed waits until the accumulator
has counted the passes before the run (`RetailBattle::step_run_accum_hold`,
`BattleState::frame_step_seed_after_accum`, `LEGAIA_BATTLE_FRAME_STEP_AFTER_ACCUM`),
and the display lag takes the pass behind the run at the ordinary step
(`drive_display_lag`). Seated over all three passes, the replay reached `72`
on a `24` lattice, its displayed frame stood a pass too far into the shot, and
the camera yaw read `3521` for retail's `3493` (`image` `.654` / `.687`, camera
`.994`; with the hold `.929` / `.938`, camera `1.000`). This is a harness seat:
the step is retail's measured one, and the engine's own cost table does not
price the breath. The hold is self-checking: it is taken only when the
history's per-pass gains add up to the capture's accumulator exactly, and only
when the passes before the run ran at the replay's ordinary step, which is the
step the replay counts them on (`battle_deene_ironman_jagged_earth_mid_cast`
runs three step-`3` passes ahead of its step-`4` run, and keeps the whole-state
seed).

What the retake frames depends on the shot. A shot still walking (the group
breaths' six-frame case 9) leaves retail's table in the RAM, so the retake
stands on the pose walked back along it (`BattleCamera::stand_on_pose`). A
one-frame shot lands on its arming pass and keeps nothing of the framing before
it, so the frame on screen is the case-6 walk, stated below.

**The case-6 walk under a one-frame shot.** On the second `0x2B` pass
(accumulator `2 * 8 * step`) the display shows the `0x2A` terminator pass. Its
pose is law from what the RAM still holds
(`RetailBattle::retake_stale_walk_pose`):

- **The passes** come off the frame history: the seed `0x0C`, `0x28`, then
  `0x29` draining the `0x14` timer that `0x28` stores (`0x801E43C4`) by each
  pass's step to the pass that reads negative, then the terminator
  (`case6_walk_passes`). That is fourteen passes at step `2`, ten at step `3`.
- **Each armed pass** moves `ceil(gap / 0xC) * step`. The terminator arms nothing
  and walks on the increment before it (`case6_walk`). Over the recordings
  `retona_viguro_v2_pre_thunder_break` and
  `noaru_slippery_v2_pre_poisonous_breath` this lands on the terminator row's
  pitch, TR y, TR z and focus exactly, and the engine's live walk reads the same
  row by row, so these frames measured the instrument and not the game.
- **The ends** are case 6's: pitch `0`, TR y `0x500`, TR z the prescaled
  `ctx[+0x6D0]`, focus the caster.
- **The start** is the earlier actor's framing, or the prompt's far framing on a
  round's first actor (`walk_start`).

**The terminator pass in the RAM.** A capture on `0x2B` at accumulator `0`
holds the terminator pass itself: it stored `0x2B` and armed nothing, so the
RAM's tween table is the one the `0x2A` pass before it armed, and both passes of
the display lag moved `increment * step` on it rather than the widening share a
re-armed walk takes (`chain_terminator_pass`, walked by
`displayed_module_cam_live`). The table says so: its largest increment is not
what a re-arm on the RAM's pass stores and is what one a pass earlier stores.
`battle_garmel_zenoir_fire_claw_mid_cast` holds yaw `3311` on increment `12`
with `70` to go at step `3` (a re-arm there would store `9`); its frame draws at
yaw `3239`, TR z `5493`, where the re-arm walk had put `3209` / `5448`
(`image` `.797` to `.995`). The camera channel reads the RAM's pose and was
`1.000` throughout.

One pass into `0x2B` the display is older again: it stands on `0x29`'s exit, an
armed pass, with the terminator still to come (`case6_walk_passes`'s
`shot_passes`). `battle_kor_gaza_166_astral_wave_mid_cast` is that case, and its
ring reads step `3` under a newest `4`, so the walk comes off the ring and not
off the newest step. Its earlier actor is party seat `1`'s Spirit on style `2`
(pitch `0x80`, TR y `0x400`): the plain start leaves the walk at pitch `0`, and
the frame reads the whole 3D layer a pixel left and two up of the engine's with
the HUD in place (`.937`); off the style-`2` start the walk lands on pitch `9`,
TR y `1262` and the frame reads `.985` at yaw `438`. The shift is not the
screen offset: the state's GTE holds `OFX = 160`, `OFY = 114`, and nothing but
`SetGeomOffset` writes them (no `ctc2` to registers `24` / `25` in any
overlay or PROT entry).

Three inputs are not in the RAM. `FUN_801DABA4` picks the highest key among ties
by `rand()` and zeroes spent keys, so it leaves no battle order behind; the
earlier action's style byte `ctx[+0xD]` has been overwritten; and the seed arms
yaw on the caster's old heading, which `0x28` has since replaced. The law takes
the last party member to act on a Spirit (`gauge_actor`), the plain style and a
caster at home; a turning shot's yaw stays law (`retake_turning_yaw`). Where the
style or the heading matters, the walker tasks carry it: every capture that once
needed a style or yaw read off its own frame chains them, and stands on the pose
they name (below), so no capture carries a fitted pin.

**The walker tasks settle the walk.** Where the tasks the pool still holds chain back
across the display lag ([the walker tasks](#the-walker-tasks-name-the-root)), they name
the displayed pose outright, and the case-6 walk and its start stand aside, as
they do under a turning shot (`retake_stale_walk_pose` returns the chained pose). The
inferred walk stood a few units off it: `battle_retona_viguro_lv2_thunder_break_mid_cast`
at pitch `2`, TR y `1270`, TR z `5226` against the chain's `5`, `1257`, `5187` (`image`
`.3217` to `.9966`), and `battle_kor_gaza_166_astral_wave_mid_cast` at pitch `9`, TR z
`5153`, focus `(48, 686)` against `6`, `5171`, `(43, 696)` (`.5714` to `.9997`). Over the
two hundred cast stills nine rise and none falls, the others among them Moldy Breath
(`battle_jou_slippery_v3_moldy_breath_mid_cast` `.4781` to `.9996`), Windcutter on Barra and
Boogie Pump (`.557` and `.5085` to `.999`) and `battle_vozz_viguro_thunder_break_mid_cast`
(`.7595` to `.9838`).

A turning case `0xE` shot leaves the framing it replaced in its own yaw: the
case aims the live yaw `step * 4` on every pass (`0x801DCB18`), and the
accumulator counts its passes, so the RAM's yaw walks back onto the case-6 yaw
(`RetailBattle::retake_turning_yaw`, `LEGAIA_CAPTURE_RETAKE_YAW`). Retail's own
recording of Aluru Cannon reads `629` on the pass before the shot and `645` on
its first. On a step-`4` capture the display is one pass older again, a case-6
step off that yaw.

Such a capture is also one the RAM can walk the whole way back
(`RetailBattle::retake_turning_pose`, `LEGAIA_CAPTURE_RETAKE_POSE`). The shot
closes every component in one frame, so the tween table's steps name the pose
of the terminator pass before it, and that pass armed nothing: it walked on the
increment of the pass before it, the one the display shows, which armed case 6
at `ceil(gap / 0xC)` and walked in the same pass. Both moves share one
increment, which is the older gap's, so the gap inverts (`stale_pass_gap`).
Retail's recording walks TR z `4772`, `4808`, `4856` to `4915` on steps `3` and
`4`. Yaw's endpoint is the counter less the prologue's drift since that pass,
minus the facing. `recent_pass_steps` reads the capture inside the frame
driver's wait, past the pass's own bookkeeping, so its slot `k` is the step of
the pass `k - 1` back: Aluru Cannon's ring reads `4, 4, 4, 3`, and step `3` is
the armed pass's, as the recording shows and as the pose's score peaks.

The table's steps are unsigned. Pitch and TR y take the sign nearer case 6's
endpoint. The focus takes the bearing of the earlier actor this round that best
fits the two focus steps, since case 6 walks off the framing of the action
before; that sign is inference. A round's first action walks off the far
framing and keeps the yaw-only retake.

TR z is read, not inferred. Case 6 reaches the shot's depth from whichever
side the earlier framing left it, and the older ordering table drew the pass
before the shot, so its floor quads say which: each sign's pass-before pose is
scored against them (`camera_pool::older_ground_quads`, the same floor fit
that confirms an arrival walk back's step), and the walk comes from below where no floor table names that pass
(`RetailBattle::turning_tr_z_sign`). The two Aluru Cannon captures part on it.
`battle_korb2_aluru_cannon_mid_cast`'s walk comes up from a party Spirit's
depth, its older floor standing at TR z `4836` under the shot's `4915`.
`battle_jou_aluru_v3_aluru_cannon_mid_cast`'s comes down from a far framing:
TR z `5036`, focus `(-578, 793)`, every corner of that floor within a pixel.
Walked back from below, its frame stood about `450` units of eye depth too
near the caster, the floor's texture fell on other pixels everywhere, and the
frame read `.948`; from above it reads `.993`.

The walker tasks settle both captures without a root
([the walker tasks](#the-walker-tasks-name-the-root)), and the retake returns
their pose where they chain. The RAM's table is a cut (every increment the
whole gap, `d = 1`), so it set out from where the case-6 task left the camera:
korb2's yaw `3825` on increment `18`. That task walked seven vsyncs from where
the task before it left the yaw (`3699`): `ceil(210 / 0xC) = 18` fits no
other sum, so it walked the pass that armed it and the `0x2A` terminator pass
after it, which arms nothing (`0x801E4774..0x801E479C`). Which of the two ran
step `4` (both history entries read `0x2BC`, the clamp or a raw `700`) the
case-6 endpoint says: the task armed on `3909`, and the counter less the
caster's heading now reads `3919`, two drifts of `5`, so the terminator pass
was step `4` and the displayed frame stands at yaw `3753`, focus x `496`
(`.983` to `1.000`). On jou the same walk lands on yaw `15` (`.993` to
`1.000`). Grade `disassembly` for the walk, `capture` for the drift.

A monster's capture-band gate within the lag of the band's entry retakes the
same way (`RetailBattle::retake_across_band_entry`,
`LEGAIA_CAPTURE_RETAKE_ENTRY`): its displayed frame is the pass before the
first arm spawned its parts. `battle_map01_lippian_kiss_of_death_mid_cast`'s
gate frame draws PROT 0955's shell parts around the caster, and retail's screen
holds none of them.

## Divergence shapes

Shapes the corpus separates, each with what it indicates:

| Shape | Indicates |
|---|---|
| engine frame far closer to the state's **other** framebuffer than to the displayed one (`koru_pre_*`, `cort_evolved_card_pre_doomsday`) | the capture instant: the engine drew retail's next pass and the RAM does not say what the screen's pass was ([below](#the-other-framebuffer)) |
| retail `3` to `6` luma brighter on a PCSX-Redux state, evenly over the frame and with a stronger `4 x 4` pattern (`gimard_burning_attack`) | that emulator's dither on Gouraud polygons, which the image child reproduces; a residual of this shape is a polygon the child reads as the wrong kind ([below](#a-pcsx-redux-frame-keeps-what-the-console-floors)) |
| camera exact, frame smeared by stretched texture planes or one flat colour | a mesh retail does not draw there: a sky dome's back faces ([NCLIP](../subsystems/renderer.md#the-field-pass-culls-back-faces)), a never-spawned actor slot at the origin, a prop at the wrong [render scale](../subsystems/renderer.md#field-static-object-placement-town01), or a window-owned prop outside the region box |
| engine frame black where retail shows a floor or backdrop, every other channel exact (`noaru_field_card_walk`) | a mesh-bearing ambient part seated off its anchor: noaru's ice floor rides the camera focus through move-VM ext `0x24` ([move-vm-overlay-ext](../subsystems/move-vm-overlay-ext.md#world-position-lerp-0x24--0x2a-and-box-gates-0x06--0x07)) |
| retail frame black beyond a rectangle, the engine's filled | the visible-tile window (op `0x46`); the port draws the whole scene |
| an idle status panel in the engine frame only | the engine's panel placement, or its suppress / rearm gates, against retail's - the countdown's phase is aligned |
| effect missing in the engine frame (save-point crystals, spell glows) | an actor or effect the fresh entry does not spawn, or one the port does not draw |
| camera and dialogue off together, `script` detail says the gate was not met | a record the phase gate could not bring the engine to ([above](#mid-script-states)) |
| flags `+sys` bits only the engine has, on a gated state | a placement the record poked ran its talk body in the engine ([above](#mid-script-states)) |
| flags `+sys` / `-sys` one bit apart inside `0x19B..0x1AA` | the entry script's one-hot region selector, re-evaluated at the seat ([below](#the-region-selector-band-and-the-entry-order)) |
| `view_window` at `0` beside that selector pair | the same pass: each selector arm applies its own op `0x46` window, which the band hold lands with the bit ([below](#the-region-selector-band-and-the-entry-order)) |
| a room or selector bit down in the engine only, the system script's PC never moving off its loop head | the system context halted, or a record holding the player from the landing: a pre-fight flag ([below](#a-pre-fight-flag-runs-the-entrys-post-battle-branch)), or a halt nothing clears |
| `fog_gate` and flag `0x01F` up in the engine only (`rikuroa_post_genesis_tree`) | script progress a card load undoes; the seed lowers what the entry head raised and retail holds down ([below](#a-flag-the-entry-raises-on-every-load)) |
| retail's camera focus thousands of units off its player (`kor5_post_43a_checkpoint`: player Z `5312`, focus Z `11840`) | a focus left behind - a probe poke, or a script carrying a movement-locked player; the seed lands retail's focus ([below](#a-poked-player-keeps-the-arrival-focus)) |
| a town label over the overworld's `H`, word `2000` and fog gate | a door caught before the town's field init ran; scored as the overworld `0x80084540` names ([below](#arrival-states-are-captured-before-the-town-runs)) |
| retail word held by a flag the entry script already consumed (`garmel`'s `0x196`) | script progress: the track was started by a beat that has since cleared its trigger flag, so a card load would not restart it |
| camera depth and position off on an ending vignette (`ending_vignette_rimelm_walkaway`) | the credits walk against the camera glide: a frame of residue left ([below](#ending-vignettes-are-mid-script)) |
| camera eye X / Y a few units off retail's on a scripted glide whose law lands every other axis exactly (`urudre2_dark_floor` `(0, -5)`, `conc3_ceremony_mist_monsters` `(12, -13)`) | the screen shake (`_DAT_8007B630 != 0`): the RAM eye carries that frame's jitter pair (scene control block `*(0x801C6EA4)` `+0x18` / `+0x1C`, two `rand()` draws), and the displayed frame is the pass before, whose pair the RAM no longer holds |
| camera eye X / Y a few units off retail's on a settled scripted shot, the shake at rest (`conc3_ceremony_noa_box` `(2, -4)`) | the pair live when the shot snapped: the player tick's `FUN_801D9D30` takes it back out of eye X / Y on its next frame, so the shot stands that far off the script's eye for as long as it holds. It is `rand()` history; the image child stands a scripted shot with no glide in flight on the RAM's eye X / Y and pair (`LEGAIA_SEAT_SHAKE`), `.4919` to `.9978` |
| a translucent near-camera body brighter or wider in the engine frame (`theeder_summon_mid_cast`, `nivora_duel_pre_megaton_press`) | the near-camera ghost (`0x8300_0000`, bank 2, `B + F/4`) a frame or two off the displayed one, not a blend defect ([below](#a-near-camera-ghost-is-checked-against-retails-own-packets)) |

### The other framebuffer

A state holds two finished pictures: the buffer on screen, and the one the GPU
drew last. `scripts/ci/retail-compare-buffers.py --report DIR` scores a report's
engine frames against both, offline. The test separates what the single-frame
score cannot: a frame near the undisplayed buffer drew retail's next pass
correctly, so the distance to the displayed one measures the instant the state
was saved, and a frame far from both measures the engine.

| State | Displayed | Other | Buffers apart |
|---|---|---|---|
| `koru_pre_blade_breath`, `_thunder_needle`, `_gigaton_press` | `.740` | `.983` | `.735` |
| `cort_evolved_card_pre_doomsday` | `.820` | `.995` | `.818` |

These four are Done arm passes (`done_arm_pass`), and the scores are the
child's frame when it walked the pose one pass back along the Done table: it
drew the undisplayed buffer, which is that pass. The screen is a pass older
still, on the strike band's case-7 table, and the two buffers stand as far
apart as the engine stood from the screen, which is what a swing of the
framing between two passes looks like. The RAM holds no case-7 endpoint, but
its inputs are there, and the return state's exit pass re-arms nothing, so
the step back is that table's last increment
([the Done arm's pass](retail-compare/battle-camera-ease.md)); walked that way the
four read `.904` / `.996` against the displayed buffer.

Two things are left on the `koru_pre_*` frame, and neither is the camera's
law. The backdrop pair's weight falls through the lag: Lightning Storm's latch
`ctx[+0x243]` is down in the Done band, so the depth-cue pass takes `step << 6`
off the weight each pass (`0x800506C4..0x80050714`), and the screen, two
step-`3` passes back, drew `1280` where the RAM holds `896`. The child seats
the weight the displayed frame drew (`RetailBattle::displayed_backdrop_cue`,
`64` a vsync of the two lagging passes added back), and a sweep of the weight
peaks there (`704` / `896` / `1088` / `1280` / `1472` read `.953` / `.976` /
`.985` / `.991` / `.988`); the three stills read `.991`.

The rest is which root the case-7 walk takes. Of the two increments
`G - 6 * ceil(G / 12)` admits, the walk takes the smaller; on the upper root
for pitch, yaw, depth and focus z the stills read `1.000` (mean error `10.3`
to `4.7`), and the film's held pass (pitch `4058` on the table `{5, 0}`, depth
`5995`) is that root, while its TR x `-113` is the lower one.
`cort_evolved_card_pre_doomsday` reads best on the lower root of every
component (`1.000`, mean error `3.2`, against `.996` / `6.9` on the upper). The
held pass's gap is set by every case-7 pass before it, which the tween table
does not keep; the held pass's walker task does. Chained back from the Done
arm's task, its arcs name the film's pose to the unit on `koru_pre_*` and the
lower roots on `cort_evolved_card_pre_doomsday`, and all four read `1.000`
([the walker tasks](#the-walker-tasks-name-the-root)).

A frame near neither buffer is not cleared by this test, and a seat the child
already took back reads closer to the displayed one by construction, so only a
large margin in the other buffer's favour carries weight.

A body can also stand on a clip the RAM no longer names. On
`urudre2_dark_floor` the hooded figure (flat `37`, clip `19`, RAM cursor `96`
at step `8` on a step-`4` frame, seated at the displayed `32`) shows as a
closed dark dome on the screen, while the other buffer, and the state's next
two ordering tables rasterised from RAM dumped at each `DrawOTag`
(`0x80058704`), show it tall with its hood open on a light inner face - the
pose the port draws at cursors `32`, `96` and `128`, the last two matching
those tables. Noa crumples between the screen and the other buffer too. No
cursor of clip `19` gives the screen's dome, so the figure took the clip
inside the display lag; the actor keeps no earlier clip (`+0x5E` is `19`
too), and the residue is the seat, not face culling, link order or shading.
The gate's record (flat `55`) binds both bodies in one pass - `A2 25 13`
(the figure, clip `19`, off clip `20`) and `A2 28 0C` (Noa, clip `12`) -
and parks at PC `2893` on `AD 28 08`, Noa's end latch.

The bind pass draws a bound clip two steps in. The `A2` arm calls the clip
driver itself (`jal 0x800204F8` at `0x801DEAB4`), which rebinds, zeroes the
cursor and steps it once; the bound actor's own tick (`FUN_800204F8` from
`0x8003BDCC`) steps it again, and the pose read (`0x8001BAC0` in
`FUN_8001B964`) comes after both. An exec-breakpoint probe run on from the
state shows it on every bind it meets (`A2 25 14`, `A2 25 15`, `A2 2C 36`,
`A2 23 25`): cursor `0` at the arm, `32` after its call, `64` after the
tick, posed at `64` and linked into that pass's table. The engine's bind
already takes both steps (`World::bind_npc_scene_clip`).

So the RAM's `96` is one pass past the bind, not three. The state is saved
just before the frame-end `DrawOTag` (the probe's first hit after the load
is the `DrawOTag`, and the next table poses the RAM's `96`); the other
buffer holds the bind pass's table and the screen the pass before it, both
bodies still on their previous clips. The gate meets the record's PC on the
bind pass, a pass after the displayed one. Gated on Noa's latch cursor
([above](#a-capture-parked-on-an-end-latch-gates-on-the-clip-cursor)), the
engine meets it a pass after the bind and the frame is taken the lag back,
on the displayed pass: `.999`, as `LEGAIA_DIAG_CAPTURE_TICK` four ticks
before the old gate read.

### A PCSX-Redux frame keeps what the console floors

The console adds a `-4..3` offset to a Gouraud polygon's 8-bit channel and floors
it to 5 bits, losing half a step on the mean. PCSX-Redux's software GPU rounds
the low three bits up against a `0..7` threshold instead, and blends a
Gouraud-textured foreground at full precision before it does
(`src/gpu/soft/soft.cc`: `getTextureTransColShadeXDither`, `applyDither`), so
nothing is lost, and each stacked layer widens the gap. Rasterising the state's
own ordering table under each rule (`ot-raster.py`'s walker, with the rule
swapped) places the capture:

| State | Emulator | Buffer's luma | Console rule | Redux rule |
|---|---|---|---|---|
| `gimard_burning_attack` | PCSX-Redux | `60.9` | `56.0` | `61.2` |
| `battle_noaru_gilium_lv2_strike` | PCSX-Redux | `91.0` | `86.5` | `91.0` |
| `koru_pre_blade_breath` | PCSX-Redux | `33.3` | `31.1` | `33.4` |
| `minigame_muscle_dome_retail_skeleton_hyper_arts` | PCSX-Redux | `47.5` | `43.3` | `46.7` |
| `battle_rugi_rogue_element_change_mid_cast` | PCSX-Redux | `55.3` | `48.1` | `55.5` |
| `battle_tunnelb_nova_scythe_wind_mid_cast` | PCSX-Redux | `32.3` | `29.7` | `32.4` |
| `battle_gimard_tail_fire_a` | Mednafen | `46.4` | `45.1` | `47.9` |
| `battle_melee_hit_spark` | Mednafen | `48.5` | `47.2` | `50.1` |

So the gap is the capture emulator's and the engine sits on the console's side:
Burning Attack's frame at luma `55`, under the tunnel's two stacked layers, is
no missing light. Element Change is the extreme case: up to eight additive ray
fans (draw kind 4, mode `0x201`, colour word `0xC9000000`) stack over the floor,
and the fans' mean colour reads `(165, 94, 39)` in the buffer, `(145, 75, 30)`
under the console rule, `(162, 93, 39)` under the emulator's, and `(150, 77, 32)`
in the engine. Each fan's builder output matches retail's scratch block byte for
byte, and its level, radius, rotation and dispatcher calls (`primcall.csv`) match
the engine's frame for frame, so the film's arm-1 residue is this rule.
Across the field states, retail less engine luma read `-1.6`
on Mednafen and `+1.7` on PCSX-Redux. The Mednafen half was the engine's: its
texture blend took the texel at its display expansion `t5 * 255 / 31` where
the GPU multiplies `t5 * 8` ([shading](../subsystems/shading.md#step-4-the-colour-word---why-raw-textures-look-darker-or-brighter)),
and with the blend at the GPU's precision the Mednafen field states read
`-0.5`.

<a id="the-dance-halls-top-band"></a>
The dance hall sits on the same frame driver, so `ot-raster.py` reads its
tables too. On `minigame_dance_retail_go_out` the three score panels read luma
`92.2` in the capture, `92.1` rasterised under the emulator's rule and `87.8`
under the console's, and the engine's panels match the capture to the pixel:
the "top band brighter" reading was this rule, which the child already carries.
Of the still's `2465` pixels off by more than `32`, `1020` sit in the top `60`
rows, none in the panels, all on the stage lamps' beams over the sign, with a
mean luma offset of `0.6`: beam edges, not light. The rest are the dancers'
outlines.

The beams' vertices are retail's on the pass a table keeps. They are the
`POLY_GT4` semi-transparent packets on CLUTs `0x7EC2..0x7EC4` (the hall's clip
`2`), and the state's older table holds them on the clip's frame `18`, a pass
before the RAM's cursor `312`. Seated on that cursor, the engine's beams cover
the table's beams rasterised alone on `7420` of their `7807` pixels in the
stage's middle, with `334` of their own outside them, all on the dither fringe.
The clip does not blend (its record's byte `+1` bit 0 is clear in RAM), so retail
floors the cursor to the frame, as `PropAnim::pose_key` does. The displayed frame
is frame `16`, two passes back, and no table in the state holds it; a run
from `minigame_dance_retail_ready` that keeps every vsync's state holds it on
the vsync before it is drawn, and its raster reads `4.1` against the displayed
buffer. The beams light on every other displayed frame: the hall's cyclers
alternate their palette cells between a lit ramp and `0x8000` black once a
pass, ahead of that pass's beams, so the state's VRAM holds the next table's
palette.

The top band was draw order, not beam edges. Set packet by packet against the
displayed pass's table (the `vsync-81` state of the run, record `1`, read with
`ot-raster.py --list` beside the engine's `LEGAIA_DIAG_DANCE_TRIS` dump), the
engine's beams stand on the table's corners: `79` of its `96` distinct beam
corners exactly, five a pixel off (`y` `+1`, the projection's rounding). The
table links the beams (buckets `456` and `435`) nearer than the stage sign's
letter quads (CLUT `0x7E82`, buckets `444..499`), so the beams draw over the
sign; per-pixel depth cut each beam where the sign stands in front of its far
end, and `462` of the still's `901` pixels off by more than `32` sat in that
band. The hall is drawn by the field path (the decoration pass under game mode
`0x19`, its props through `FUN_80043390`), so PSX mode links its primitives as
the field's (`camera_frame::prim_link_order` takes `SceneMode::Dance`).

Linked by the mean alone, the dancers' drop shadows lost to the floor under
them. On `minigame_dance_retail_dancing`'s table the blob cells (CLUT `0x7F86`)
link at buckets `285..302` and the floor quad under the middle dancer (`0x7E80`)
at `321`, deeper than its corners' mean puts it: the floor's records carry flag
`0x800` (`EnvDraw::far_corner_order`), which links a cell at its farthest
corner (`FUN_80045194`), and the blob's slot (`(sum SZ + 0xA0) >> 4 >> 2`)
reads the engine's own `SZ` to the slot. So the hall bakes in two halves by
that flag and draws the second at its farthest corner, as the field pass
does per draw; a prop takes its own record's flag. Every retail dance still
then reads `1.000` within tolerance but `dancing` (`.989`), and its exact
share rises over the per-pixel frame: `ready` `.958` to `.960`, `dancing`
`.958` to `.959`, `judged` `.982` to `.985`, `go_in` `.969` to `.972`,
`go_out` `.933` to `.949`. One beam on the go-out table's buckets `423..425`
stands in another pose than the port's (whose copy lands off screen), unlit
on this pass, so it costs that still nothing.

The play page draws the hall as one mesh: under the PSX look its draw takes
the link word (`TmdRenderer.singlePrimLink`), and the hall's farthest-corner
records, which the page's bake puts last
(`play_mg_dance_env_far_vertex_start`), draw as a run of their own under the
far-corner word (`singleFarRange`). Its semi-transparent pass keys every
primitive at its mean.

The image child carries the emulator's rule on a PCSX-Redux state, beside the
texel rule (`PsxTexelRule::PcsxRedux`, `psx_params.w = 2`):

- a Gouraud polygon dithers on the `0..7` table (`psx_dither`);
- a Gouraud semi-transparent textured polygon hands the blend its foreground
  rounded on the same table (`psx_blend_foreground_pcsx`): the emulator adds
  the 8-bit modulate to the 8-bit background and dithers the sum, so each
  stacked layer keeps the half step the console floors. `jagaroom`'s tall
  curtains are additive layers three deep, and Big Wave's water sheet is two
  (`B / 2 + F / 2` and `B + F / 4`); both read `5` to `15` levels darker in
  the engine before this rule and match after it;
- a flat-shaded textured polygon is cut to 5 bits with no dither, as that
  emulator's `getTextureTransColShade` draws it. The test is the packet
  colour's screen derivative (zero across a flat polygon), which alone also
  takes a Gouraud polygon whose corners agree for a flat one. So the packet
  kind rides the vertex: a TMD group whose packet shape is Gouraud carries
  `TSB_GOURAUD_BIT` (`legaia_tmd::mesh::prim_tsb_word`), as the draw-time
  Gouraud packets do, and dithers whatever its corners hold. A body drawn
  through handler bank 2 drops the tag again (`battle_body_blend::apply_flat_bank`):
  the near-camera ghost and the after-images, whose leaves write flat
  packets. Most textured
  groups hold one grey on every corner, a battle body's among them: a retail
  ordering table of PROT 0934's creature links nothing but `POLY_GT3`
  packets on its eight CLUTs. Without the tag the frame's `4 x 4` dither
  response on the lone-caster Aluru film stood at `.76`, `.31` and `1.52` of
  the table's on arms 7, 10 and 11 against retail's `.95`, `.50` and `1.69`;
  with it the three read `.94`, `.50` and `1.70`. Over the summon, mid-cast
  and field-route states the PCSX-Redux mean absolute error goes from `8.02`
  to `7.92` with the block score level (`.941`), no state moving by more
  than `.009`; `kor_field_route_walk` reads `12.3` to `12.0`.

Over the field states the PCSX-Redux bias moved from `-2.3` to `-0.3` and the
mean absolute error from `5.7` to `4.2`; the block score moves on a few dozen
states, `jagaroom_field_door_hop` `.982` to `.997` the largest field gain, none
lower by more than `.004`.

### A near-camera ghost is checked against retail's own packets

A body the near-camera ghost pass `FUN_8004DC68` flags draws its whole mesh
`B + F/4` through the dispatcher's bank 2
([battle-actor-rendering](../subsystems/battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68)).
Its packets are in the state's ordering tables (tpage `0x75`, ABR `3`, flat
`POLY_FT3` / `POLY_FT4`), so its contribution can be recomputed offline:
rasterise each packet over the state's VRAM texels and CLUT, modulate by the
packet colour, add a quarter. That is the yardstick for the engine's ghost,
measured as its frame less the same frame with the ghost's colours zeroed.

- `nivora_duel_pre_megaton_press` (Che, word `0x87808080`, weight `0xC8`,
  packet colours `89` and `128`): the packets add a mean `(9.3, 6.7, 4.9)`
  over the pixels they cover, the engine `(9.1, 6.7, 4.7)`. The draw inputs
  agree as well - the colour word, the baked vertex colours, the ABE / ABR
  on every TSB, and the texture page and CLUT rows byte for byte. Both
  retail framebuffers (the displayed one at VRAM `y = 244` and the one
  being built at `y = 4`) show a fainter ghost than retail's own packets
  predict, which is open; seated on the captured heading `1933` (the replay
  leaves Che on `2048`) the frame rises `.893` to `.899`.
- `theeder_summon_mid_cast`: the yellow blade at the bottom right is the
  third Gilium's leg (word `0x87FF2020`, the Venom tint under the ghost
  mode). Retail draws the same blade in the frame it is building (VRAM
  `y = 4`), and the displayed frame two passes older (`y = 244`) does not
  have it in view yet. A sweep of a leg past the frame edge in two passes
  is the residual, not the ghost's colour.
- `battle_map01_lippian_kiss_of_death_mid_cast`: the near Lippian ghosts
  whole on retail too. A PCSX-Redux film of the state shows the frame one
  pass newer than the displayed one, and that frame is the state's older
  ordering table rasterised (mean error `4.3`): every packet of the body is
  there, its green stem included. The stem is faint on the film where the
  raster draws it: over the stem the film adds `(2, 3.5)` to red / green
  where the raster adds `(4, 8)`, and over the lips `(12, 0)` against
  `(18, 6)`. That emulator's software GPU quarters the 5-bit texel before
  modulating it on its `B + F/4` path (`((t >> 2) * m) >> 7`,
  `getTextureTransColShade` in `gpu/soft/soft.cc`), so a texel channel
  under `4` adds nothing whatever its colour. The dark stem drops out and
  the red lips keep a trace, which is the open faintness above: the ghost's
  faintness is the blend's arithmetic, not its pose or facing. That arithmetic
  is the emulator's, not the console's: the GPU blends the **modulated**
  texel, `min(B + (F >> 2), 31)` with `F = (t5 * c8) >> 7` (nocash PSX-SPX,
  "GPU - Texture Color / Blending"; [the 5-bit table](../subsystems/renderer.md)),
  so the port's game path keeps the console's rule and the PCSX-Redux texel
  rule stays an instrument of the image child alone
  (`PsxTexelRule::PcsxRedux`, already on for a PCSX-Redux state). Most of the
  still's frame-wide residue was the camera instead: arm 0 built its `0xC`-frame
  shot on the RAM's own pass, at step `2`, and the frame on screen stood a pass
  earlier on the fade's framing ([the module shot's walk back](retail-compare/battle-drive-capture.md#the-module-shots-walk-back)).

### Which pose names a strike capture's ghost bits

The ghost bits are a function of the camera pose, so the image child
re-derives them on retail's pose rather than keeping the ones its own glide
left. With every pose component aligned it reads the ghost pose (one pass
older than the displayed frame, `RetailBattle::displayed_ghost_pose`); in the
capture band it reads that pose whatever the alignment took.

Where the walker tasks name the displayed pose
([the walker tasks](#the-walker-tasks-name-the-root)), the ghost pose is their
chain walked one pass further, not the RAM's tween table walked one pass past
the displayed pose: under a follow re-armed every pass that table names a pose
the camera never stood on. `battle_tunnelc_xain_bloody_horns_mid_cast`'s table
walk reads yaw `2578`, where Noa clears the radius and draws solid; the chain
reads `3090`, ten units off the displayed `3100`, where she ghosts as retail
draws her (`image` exact `.916` to `.946`, the `_2` twin `.914` to `.947`).
`battle_jou_party_noa_super_tempest_open` reads `.957` to `.997`: the chain's
pass ghosts Vahn, standing beside the camera, where the table walk drew him
solid across the right of the frame.

The strike band `0x1E..=0x20` runs no row arm either, so a partly aligned
strike frame re-derives its bits on the displayed pose
(`LEGAIA_BATTLE_CAM_ALIGN`'s live half) instead of keeping the replay's:
`battle_garmel_party_noa_lizard_tail_mid`'s replay ghosted Vahn, `1624` units
from the test point against a radius of `1228` on retail's pose, where
retail's frame draws him solid (`image` `.902` to `.911`;
`battle_ropeway_party_gala_flying_knee_mid` `.910` to `.928`).

A party seat's first swing (`ctx[+0x15] == 1`) dates its strike loop on the
accumulator `ctx[+0x87C]`, which climbs `8 * step` a pass from the commit
that opened it. A ghost pose walked back further than that stands on a pass
before case 7 armed, so it holds the displayed pose:
`battle_ropeway_party_noa_sonic_javelin_open` (accumulator `48`) ghosted Vahn
`17` units inside the radius on the further walk, where the displayed pose
clears him by `43` and retail draws him solid (`.854` to `.861`).

### Bystanders the make-way step is still moving

A melee's bystanders step out of the attacker's lane for as long as the countdown
`ctx[+0x6D6]` lasts: the action SM's shared tail (`0x801E6824..0x801E6934`) moves every
pool slot but the pass's attacker and its target along its make-way heading each pass
([the make-way step](../subsystems/battle-action-helpers.md#the-make-way-step-state-0x14-and-the-sm-tail)).
A capture taken in the first passes of a short walk-in holds them still on the move, and
the frame on screen drew them two ring slots back. Beside the camera that is a long way:
`battle_rikuroa_party_vahn_chain_open`'s second monster, whose ghosted wing panels are the
purple band, steps `(14, -8)` a pass, and `battle_ropeway_party_noa_sonic_javelin_open`'s
Gala `(18, 14)`, his ghost the translucent figure across the left of the frame.

So while the countdown is above zero the image child stands each bystander whose ring
moved on the displayed frame's pair (`RetailBattle::engine_image_displayed_bystanders`,
`LEGAIA_BATTLE_DISPLAYED_BYSTANDERS`), after every ghost bit is derived. The bits stay the
RAM ground's: the pass that drew the frame on screen derived its bits on poses a pass older
still, and on the RAM's ground the engine's test agrees with the RAM's own bits (Noa's
capture: Vahn clear, Gala `0x83000000`), where on the displayed ground it ghosts Vahn,
whom retail draws solid. `battle_rikuroa_party_vahn_chain_open` `image` `.882` to `.986`,
`battle_ropeway_party_noa_sonic_javelin_open` `.875` to `.988`,
`battle_cave01_blue_piura_strike` `.991` to `1.000`; no battle state falls. A film runs on
from the RAM's ground, so `cast-sequence.py` drops the seat. A harness seat.

### A rung's phase is time since the install

Op `4C 90` sets a rung of the floor ladder swinging (`FUN_801DA930`), and nothing
damps it, so where it stands at a capture is how long the scene has run. `concnow`'s
four rungs swing `22` units in antiphase: the party's floor reads anywhere from
`-213` to `-235` for the same `(X, Z)`, and its ground differs at every corner. The
state's own oscillators are written over the engine's
([`retail_floor_bobs`](../../crates/parity/src/retail_compare/seeds.rs),
`World::seed_floor_ladder`) at the headless sample, and on the capture frame taken
back by the display lag (`LEGAIA_SEAT_FLOOR_BOBS`). `concnow_field_door_hop_settled`
`image` `.658` to `.948`, `footing` `.96` to `1`.

### A glide's start pose is history

`concnow_field_door_hop` is caught `9` of `120` frames into the `45 07` glide before
`P2[13]`'s `WaitFrames`, and that glide sets out from the live globals, so its start
pose is how long the walks before it took. The script gate resumes the record from its
start with the player already on his retail tile, so those walks end at once and the
ease set out from an earlier pose (`pitch` `169` against `237`).

The state records the start: the mover's `+0x90` block holds `(start, end)` per axis.
`RetailScripts::glide_pairs` carries it, and on a met gate both sides stand the mover on
it (`Camera::seat_glide_pairs`, the image child's `LEGAIA_SEAT_GLIDE_PAIRS`) with
retail's progress, the headless sample on the RAM's and the child on the displayed
pass's. It takes only when the block's ends are the engine's own: a wrong endpoint is a
wrong shot and goes on reading as one. `concnow_field_door_hop` `camera` `.752` to `1`,
`image` `.49` to `.888`; `kor5_post_436_organic` `camera` `.993` to `1`.

### A scripted shot draws the globals

`taiku2_field_door_hop` opens on a `45 07` snap and a `600`-frame `45 07` glide in one
slice. The `camera` channel read `1` while the frame sat `25` px off, because the
channel reads the globals and the hosts drew through a second glide of their own, armed
by comparing staged targets when a host first looked. That glide saw only the merged
end pose, and the shot stood on it from its first frame. A fit of the state's
`POLY_FT4` corners against the sky mesh (`LEGAIA_DIAG_DRAW_TRIS`) named the two
rotations: `(71, -919)` in retail, `(60, -940)` in the engine. Both hosts now draw the
globals (`frame_step::scripted_view`).

The same record walks the sky dome, a placed object, with `C1 14 84 4A`. That arm is
now live on an object target, and an object's leg spends the frame step once a game
frame: at step `1` the `64 * s / 128` step truncates to nothing, at step `2` it moves
one unit, which is `2135` in the state from the `A3 14 10 0F` seat at `1984`. `image`
`.530` to `.996`.

### A script-held height is not a footing

Op `0x4C` nibble-4 sub-2 ramps an actor's `+0x8E` and, while the actor's
`+0x10 & 0x20000000` is up, writes `world_y = -value` over whatever the floor
says. `cort_evolved_approach_cutscene` is caught inside `jouind P2[4]` after
`CC F8 42 5D 02 0A 00` lifted Vahn to `Y = -605`, on tiles whose floor tier is
`0` - the floor under him is `0` in both games. The corpus reads the bit and
`+0x8E` off the state and leaves `footing` unscored for such a state, with
the held height in the detail, because the channel measures the floor model
and retail's `Y` there is not a floor reading.

### The region selector band and the entry order

A field entry script typically carries a one-hot **region selector** in
`0x19B..0x1AA`: its init clears the band, and each pass of its per-frame body
walks op `0x42` mode 0 over the region-type mask `_DAT_8007B8F4` and, on a
region whose bit is not yet the selected one, clears the band, sets that
region's bit and re-applies its view window (op `0x46`) and camera region.
The bit therefore records the mask the system loop last read - a latch of
where the player last landed, not of the tile underfoot
([field-locomotion](../subsystems/field-locomotion.md#the-region-type-mask-is-a-latch)) -
and the system SM `FUN_801DA51C` runs no pass while a
record holds the player ([script-vm](../subsystems/script-vm.md#engagement-and-the-system-script)).

`cort_evolved_approach_cutscene` holds `0x19F` while `jouind P2[4]` has Vahn
on region type 3, where the body would select `0x19E`: retail chose `0x19F` at
the arrival tile and has sat out every pass since. The engine's seed enters,
hydrates and seats before its first tick, and the entry script's install
slice runs at the head of that tick
([script-vm](../subsystems/script-vm.md#engagement-and-the-system-script)) -
after the seat - so the band is cleared and re-selected at the seat. Retail
runs the install slice in the load frame (`FUN_8003AB2C`, to the first
executed `0x21`), over the arrival seat. Running it inside the engine's scene
entry instead reads the seat before a host's staging has run: a card load
hydrates the save after the landing and lands the save's band bits over the
slice's clears, and the live loop arms the field mode after it, so the
selector arms never re-ran: every state whose view window a selector arm
owns lost it. The
seed lands the save's bit back over the band once the settle has run
([below](#the-band-is-held)), with the window of the arm that bit names. The opening legs are pre-run already, and there the run
stops where retail's does (`World::pre_run_entry_script`), so the two
`opdeene` states carry retail's selector through the seed.

The `view_window` channel follows the bit, because each selector arm ends on
its own op `0x46`. `jouind`'s entry `P1[0]` carries nine of them:

| Region type | Selector | Arm | Window |
|---|---|---|---|
| `2` | `0x19D` | `+0x1C1` | `46 24 F4 FA 06 0A` = `(-12, -6, 6, 10)` |
| `3` | `0x19E` | `+0x214` | `46 24 F6 FA 0A 0D` = `(-10, -6, 10, 13)` |
| `4` | `0x19F` | `+0x267` | `46 24 F9 F9 08 27` = `(-7, -7, 8, 39)` |

`cort_evolved_approach_cutscene` holds `(-7, -7, 8, 39)`, the window of the
`0x19F` arm retail took at the arrival tile, where the settle's `0x19E` arm at
the seat writes `(-10, -6, 10, 13)`, all four bytes apart. It is the same one
pass as the bit, so the hold lands the window with it
([below](#the-band-is-held)).

The band need not be keyed on the region type. `nilboa` and `garmel` select
a room bit in `0x528..0x52E` by `CD F8` tile boxes instead, tested in a fixed
order, and a record that carries the player out of the box the loop last
selected leaves the same residue: `nivora_cutscene_delilas_intro` and
`koru_strip_forced` hold `0x52C` (box `[26,0..126,87]`) with the player at
tile `(112, 114)`, inside the box of `0x52B` the seed selects there, and
`chapter2_garmel_pre_zeto` holds `0x529` and `0x19E` with the player on a
tile no box covers.

<a id="the-band-is-held"></a>

Neither the walk-on tile nor the state's position snapshot recovers that
pass. The cutscene `nivora` stands in is `P2[3]`, whose `.PCH` walk-on tiles
`(103, 112)` and `(117, 115)` both lie in `0x52B`'s box, and so do the
fallback tiles of `P2[20]`, the record ahead of the Koru fight (`(99, 109)`,
`(100, 109)`; its primary tile `(8, 27)` is `0x528`'s). The save window's
snapshot `(6388, 9748)` (tile `(49, 75)`) is in `0x52C`'s box, but it is the
last mode hand-over's, not the last pass's. So the seeds hold the band
instead (`hold_selector_bands`): the bands are read off the scene's own
bytecode, any run of four or more consecutive system-flag clears followed by
the set of one of them, and once the settle has run - at the record's
resume tick on a mid-script state, before the forced entry on a battle
state - each band bit is landed back on the save's. The settle is seeding,
not game time, as the battle seed's hold of the script counters at
`0x801C6460` already says. The selector arm the settle took still ran. Its op `0x46` is undone with
the bit: where the save's bit is one the settle did not raise, the zone
camera takes the long-form window that bit's own arm applies after its set
(`held_selector_window`, read off the same bytecode as the bands), so
`cort_evolved_approach_cutscene` reads `view_window` `1.000` (from `0`). No
other field state's channels move. A band arm's camera region is not held.
The eight `nilboa` states read `flags` `1.000` (from `.997`), and so do
`nivora_duel_mid_blazing_slash`, `chapter2_garmel_pre_zeto` and
`cort_evolved_approach_cutscene`.

A flag the loop's player box test writes as its arm is the same seat
artefact (`hold_box_arm_flags`). `conc3`'s loop raises `0x6DE` as the
outside arm of `CD F8 0A 0E 33 48` at `+0xAC` and nothing in the scene lowers
it, so the settle's passes at the seat raised it under
`conc3_ceremony_lab`, whose cutscene holds the player in the lab at tile
`(86, 59)` with retail's system context waiting on the pass start `+0xAC`
and the bit down. The arm is the first `Set` / `Clear` on either side of
each `CD F8` test (`box_arm_flags`), landed back on the save's with the
bands; `conc3_ceremony_lab` reads `flags` `1.000` (from `.999`).

The same pass picks the frame's clear colour. `town01`'s entry loop sets
`4C 13` to the cave brown `(60, 40, 20)` while the player stands in its
tile box `[0, 0 .. 44, 55]` and black elsewhere
([script-vm-menuctrl](../subsystems/script-vm-menuctrl.md#0x4c-nibble-1-sub-3---the-field-clear-colour)).
`rim_elm_zoom_intro` holds black with the player at `(3456, 5632)`, inside
that box, because the opening record took the player before the loop ran a
pass at all. A seed that runs the loop at the seat picks brown, which shows
through the semi-transparent sea, so the opening states start their record
at the install pass
([a record that took the player at the install pass](retail-compare/mid-script.md#a-record-that-took-the-player-at-the-install-pass)), and the
selector bit and the colour stay down as retail's do.

### A pre-fight flag runs the entry's post-battle branch

A scripted fight's pending flag is still up in a capture of the fight. In
`town01` and `town0b` that flag is what the entry script tests for the
*return* from the fight: `town01`'s `P1[0]` init at `+0x91` tests `0x23C`,
clears it and runs `B1 2E 08`, engaging Tetsu's placement for the post-fight
scene; `town0b`'s per-frame loop does the same for `0x30C` .. `0x30E`
(`B1 2B 08` .. `B1 2D 08` at `+0x417..+0x43B`). Retail never ran that branch
before the fight - it raised the flag in the talk that staged it, after the
entry had run. A seed that lands the save with the flag up runs the branch:
it clears the flag, and the engaged placement holds the system loop as
retail's does on a real return
([script-vm](../subsystems/script-vm.md)), so no later pass re-selects the
region band the init cleared (`0x19D` in `town01`, `0x528` in `town0b`), and
the field camera the fight inherits its entry yaw from stays where the seat
left it. Retail's own return agrees: `v0_1_post_battle_tetsu_town` holds
`0x19D` down.

The seed therefore holds the fight's **entry latches** back from the
landing and raises them once the field has settled, where retail's record
raised them (`retail_compare_battle::entry_latches`,
`RetailBattle::entry_latches`; the image child lands the same save and
raises them after its own settle, `LEGAIA_BATTLE_LATCHES`). The latches are
read off the disc, not chosen: every system-flag `SET` inside the
battle-entry window of the `3E FF <row>` that names the capture's formation
row (`man_field_scripts::walk_battle_entry_arms`), where the capture's save
holds the flag. `town01`'s sparring record reads `50 19 · 50 00 · 52 3C ·
3E FF 04`, so the five Tetsu states (`s5_tetsu_battle`, `v0_1_battle_*`)
land without `0x23C` and carry both bits through the seed. The comparand
keeps the latches.

Both battle forms of the entry op are arms. The handler sends `op0 == 0xFF`
and `op0 < 100` down one arm and reads only the row byte (`FUN_801DE840`,
`0x801E06FC..0x801E074C`), and `town0b`'s Gimard fight is entered in the second
form: the three talk records `P1[7]` / `P1[8]` / `P1[9]` read `53 0C` /
`53 0D` / `53 0E` then `3E 00 02`, and the arrival cutscene `P2[26]` reads
`53 0B`, `3E 00 02`. Held back, the pending flag no longer engages the
post-fight placement at the landing, the loop runs its pass, and
`rim_elm_gimard_seru_capture_*` and `shiny_refactor_gimard_*` carry `0x30C` /
`0x30E`, the room bit `0x528` and the selector through the seed.

A SET straight after the entry op is an arm as well. The op leaves through the
plain `PC + 3` exit (`0x801E00B8`), and the record runs on into its next
instructions before the fight opens: `garmel`'s Songi beat `P2[11]` reads
`3E FF 08 · 51 96`, the scene's only SET of `0x196`, and both captures of the
fight hold `0x196`. That flag is the entry script's return arm (`P1[0]` tests
it, clears it and spawns `P2[13]`, which re-stages the companions and raises
`0x10` / `0x11`), so a landing with it up ran the return: the engine lost
`0x196` and the room bit `0x52A` and gained `0x10` / `0x11`. The walk takes each
consecutive SET after the op, up to the first instruction of another kind
(`BattleEntryArm::after_entry`), and `battle_garmel_songi_strike` and
`_hyper_wave_mid_cast` read `flags` `1.0` against `.983`.

A CLEAR inside the window is the lowering half (`BattleEntryArm::clears`). The
seed lowers each such flag after the settle where the capture holds it down
(`RetailBattle::entry_lowers`; the image child reads `LEGAIA_BATTLE_LOWERS`).
`jouine`'s Cort cutscene `P2[5]` raises `0x645` as it opens and reads
`55 15 · 66 45 · 3E FF 15` at its end. With `0x515` held back, the landing's
`P1[0]` takes its `0x512` arm and spawns the cutscene again, which raises
`0x645` before the forced entry. With the seed's lowering every evolved-Cort battle state reads
`flags` `1.0`; without it, `+sys 0x645`.

A fight the system script spawned also stops the settle. `town0b`'s entry
body reads `73 07 05 00 · 44 79 · 21` at `+0x44E`: on the pass that finds
`0x307` down it spawns `P2[26]`, the Gimard raid, and yields. The raid raises
`0x307` as its first op and takes the player, so the system SM runs no
further pass, and a battle capture's system node - off the lists the fight
unlinked, but still in the actor pool `0x8007C370`
(`RetailScripts::pooled_system_pc`) - sits on `+0x455` for the whole raid
and fight. The region selector at `+0x4D3` never ran: the capture holds the
room bit `0x528` (selected earlier in that pass) and nothing in
`0x19B..0x1AA`. A seed that lands with `0x307` up skips the spawn, runs the
whole pass and raises `0x19D` there. When retail's system PC follows a
`[7x <guard> -> pc] [44 <flat>] [21]` whose record enters the capture's row
and raises the guard itself (`retail_compare_battle::SpawnPark`), the guard
joins the latches and the settle ends on the tick the engine's system
script parks on the same PC (`RetailBattle::entry_park`; the image child
reads `LEGAIA_BATTLE_SETTLE_PARK`). `battle_melee_hit_spark` and both
`battle_gimard_tail_fire_*` states read `flags` `1.0` against `.963`.

The fight's entry writes flags of its own. The field entity SM's entry tail
(`FUN_801DA51C`, `0x801DA6C4..0x801DA6EC`) raises system flags `0` and `3`
while flag `0x13` is up and lowers the victory latch `0x35`
([script-vm](../subsystems/script-vm.md#the-entity-sms-battle-entry-flags)). Flag `3` is what
a scene entry reads on the return: `cave01`'s install slice spawns Terra's
after-battle record on it (`70 03` at `P1[0]` `+0x77`), and that record clears
it. A capture of the fight holds it for *this* fight, so it is an entry latch
like the others - `terra_party_battle` landed with it up, ran Terra's comment
inside the settle window and entered the fight with the system loop parked
behind the box (`0x528` down). Two more rules follow from the same tail:

- **A battle-id fight never ran it.** The boss casts captured in `jou` were
  entered by a development launcher (battle-id word `0x8007B7FC` non-zero), not
  by the field entity, and hold the victory latch of an earlier fight right
  through theirs. The seed's forced entry is the field's, so on such a capture
  the three flags the tail wrote go back to the capture's own
  (`RetailBattle::battle_id`, `BATTLE_ENTRY_TAIL_FLAGS`).
- **Nor did a Muscle Dome leg.** The arena's fight start (`FUN_801D1510`,
  battle-init map id `0x4C6`) enters the leg, so a later leg's capture holds
  the victory latch the leg before it raised, and the tail flags go back to
  the capture's here as well (`RetailBattle::dome_leg`). The leg has no
  formation row to key arms on; its latches are the flags the reception's
  course pick raises on its way through the dome door instead
  (`man_field_scripts::walk_minigame_door_flag_sets`). `koin1`'s `P1[9]` arms
  each read `55 09`, a course flag, then `3E 69`, and the entry script reads
  `0x509` as the return from the dome (`75 09` · `65 09` at `+0x181`), so a
  landing with it up ran the return and cleared it. The leg captures read
  `flags` `1.0` against `.996`.
- **The victory latch is read at the phase.** The results sequencer raises
  `0x35` on the results frame (`FUN_8004E568`, `0x8004EECC`). Flags are
  otherwise read at the first prompt, before the drive; on a drive that
  reached its phase this one bit is read there, as a victim's HP is
  (`noa_levelup_banner`).

What a latch cannot hold back is a loop the fight's record parked. The three
captures of the arrival fight (`battle_gimard_tail_fire_a` / `_b`,
`battle_melee_hit_spark`) hold no selector bit at all: `town0b`'s first pass
set `0x528`, reached `44 79` at `+0x452` (flag `0x307` still down), spawned
`P2[26]` and yielded, and the record held the player from there to its
`3E 00 02` - the pass never reached the selector at `+0x4D3`. The seed lands
with `0x307` up, so its pass skips the spawn, runs on and selects `0x19D`.
Holding `0x307` back would replay the whole cutscene inside the settle window.
A capture whose formation cell matches no registered row has no row to key
the arms on.

A flag the record raised long before its entry op is a latch as well, read
outside the window. `korb3`'s Gaza record `P2[2]` sets `0x41D` as its first op
(`+0x1E`) and enters row `15` at `+0x115E`, a whole cutscene later, and the
entry script reads `0x41D` up with `0x41E` down as the return: it sets `0x41E`
and spawns `P2[3]`, which sets `0x511` and holds the player, so a landing with
`0x41D` up never selected `0x528`. What separates it from `town0b`'s `0x307`,
which sits in the same position and whose absence replays the arrival cutscene,
is who starts the record: `town0b`'s entry spawns `P2[26]` while `0x307` is
down (`73 07` · `44 79` at `+0x44E`), and nothing in `korb3`'s entry spawns
the Gaza record. So every flag whose last write ahead of the entry op is a
SET, in a record the scene-entry script does not spawn, is held back with the
window arms (`man_field_scripts::walk_battle_record_flag_sets`), and the
`gaza2` battle captures read `flags` `1.0` against `.995`.

### A fight entered without a position snapshot

The save window's position snapshot (`0x80084568` / `0x8008456C`) is written
by the mode-change prologue `FUN_80016230` only when the field run is the mode
handing over (`lh v1,0x494(gp)`, `bne v1,v0` against `3` at
`0x800163E0..0x800163E8`). The boss states made from a debug start (`cort_*`,
`zora_glare_petrify_*`: eleven system flags set, in `town01`) hold `(0, 0)`
there, so a card load of the window seats `town01`'s default arrival, whose
region the entry loop reads as `0x19D`. The captures hold `0x19F`, the loop's
type-4 arm (`42 00 04` at `+0x15E`, set at `+0x1F6`).

The region is recoverable where the spot is not. The region-type mask
`_DAT_8007B8F4` is a latch - rebuilt where the player last landed, not on each
tile crossing ([field-locomotion](../subsystems/field-locomotion.md#the-region-type-mask-is-a-latch)) -
and a fight leaves it as the field left it: on every battle capture that does hold a snapshot,
the scene's `.MAP` region table rebuilds the captured mask at the snapshot's
tile. The
seven snapshot-less states read `0x11` - a type-0 box inside the type-4 east
half of the village - while their entry operand `(3776, 11712)` is a tile of
mask `0x09`. So the player last landed in the east half before the fight, and the seed stands
it on the tile nearest the entry operand whose regions rebuild the captured
mask (`RetailObs::seat_battle_on_region`; the report's `seat` detail names the
tile). That is the region the player last landed in, not the position: nothing in
the state records the latter, and nothing a battle channel reads depends on
it.

### A flag the entry raises on every load

`rikuroa`'s entry script raises the fog gate and sets flag `0x01F` on every
load (`4C 30`, `50 1F` at `P1[0]` `+0x47`); the Genesis Tree beat `P2[54]`
lowers both (`4C 31`, `60 1F` at `+0x1FC`). `rikuroa_post_genesis_tree` was
taken after that beat in the same visit, so retail holds both down, and no
record is running. A card load of that save runs the entry script again and
raises both, which is what the engine's seed does: the divergence is history
the save does not carry. Nothing in the save can derive it. The raise stands
on the entry record's straight-line head, ahead of its first branch; the
beat is the scene's only other `4C 30` / `4C 31` and its only flag-`0x1F` writer,
and `P1[0]` spawns it (`44 60` at `+0xF7`) only while system flag `0x2C9` is
up, which the beat clears as its first op. The gate word `0x8007B854` sits
outside the save window at `0x80084140`, so a load of the post-beat save has
the flag down, skips the beat and keeps the raise.

The seed lowers that raise again once its settle has run
(`hold_undone_entry_raises` in
[`save_flags.rs`](../../crates/parity/src/retail_compare/save_flags.rs)), as
it holds the region-selector band ([above](#the-band-is-held)). It walks the
entry record from its first opcode to its first branch, wait or halt, takes
the system flags that head sets and whether it issues `4C 30`, and lowers a
flag only where retail's bitmap holds it down and the scene's bytecode clears
it outside the head, and the gate only where retail's word is `0` and the
scene carries a `4C 31`. A raise nothing in the scene undoes stays up, so an
engine that never lowered a flag retail's script did still scores the miss.

The Genesis tree in `rikuroa_post_caruban` is the same history from the other
side. The tree's three objects (`P0[2..4]`) arm their withered vertex morph
in the bind prologue only while flag `0x142` is clear, and retail ran those
prologues on the scene's re-entry after the Caruban fight, before the
re-entry's `P2[50]` set the flag: the state holds every lane at `0x1000` with `0x142` up.
A card load of that save seats the objects with the flag already set, so the
engine draws the full tree where retail's frame shows the withered one.

### A view-window zone flag the battle seat raises

`battle_gimard_tail_fire_a` / `_b` and `battle_melee_hit_spark` read `flags`
`.963` on one bit, `+sys 0x19D`. It is not story state. Flags `0x19B..0x1AA`
are a one-hot view-window selector: `town0b`'s system script `P1[0]` lowers the
whole band on entry (`+0x18..`), then each pass of its zone loop tests the
player's tile box and, on a zone change, lowers the band again, raises the
zone's flag (`51 9D` at `+0x553`, `51 9E` at `+0x580`, `51 9F` at `+0x5AD`) and
installs that zone's tile window (op `0x46`). The same toggles open the system
script of nearly every town (`--system-flag-census` lists 436 sites for
`0x19D`). The three captures hold the band all clear: the fight began before
the loop ran a pass. The image child resumes the save in `town0b`, whose loop
raises the zone the seat stands in before `--battle` enters the fight.
`rim_elm_gimard_victory`, a later visit, holds `0x19D` up on both sides. The
divergence is the path into the fight, not a battle defect.

### A dark wall is a lit row, not a missing one

`cave01_attached_light`'s right-hand cave wall is darker in retail, which in a
side-by-side reads as the wall starting about 60 px further left. It does not:
read against the retail panel's own origin, both walls start at the same column
and every wall cell is drawn in both games. The difference is brightness.

The cave's rock columns (packs 29 and 37) are **light-source rows** - group
flags `0x11`, dispatch kind 8, `NCCS` - so retail shades each face through the
GTE light against its normal. Under the scene-load light (back colour
`0x202020`) the right wall, whose faces turn from the light, falls to an eighth
of its texel and the left wall rises past neutral. Drawing the lit rows at the
neutral `0x80` paints both walls at their raw texel
([`renderer.md`](../subsystems/renderer.md#the-light-source-rows)).

### A floor follower stands on the floor where it stands

A placed object whose bind raised the floor-follow class bit (`31 11`) takes
its height from the floor under its actor on every tick it is in view
([renderer](../subsystems/renderer.md#field-static-object-placement-town01)),
and a script that walks the actor off its `.MAP` seat carries it onto the
floor at its new place. `town01`'s record 8, the cliff-top sky strip
(pack 25), is seated at `(3648, 32)`, where the floor reads `16`, and stands
at `(5312, 4032)` in `rim_elm_zoom_intro`, where retail holds it at `-256`.
Drawn on the seat's floor plus the script's displacement, the strip sat
about `270` units low, and the sky behind the cliff rim read as a scripted
camera caught mid-move. The displacement of a floor follower is the floor's
rise between seat and stand (`World::object_draw_displacements`); the frame
scores `0.981` to `1.000`.

The tell is in the per-draw comparison
([above](#comparing-a-frame-draw-by-draw)): one draw's corners sit a constant
view-space height off retail's packets while every other draw of the same
texture family lands exactly.

### A translucent wall drawn from both sides

A frame whose translucent surfaces read uniformly brighter than retail, every
band by the same margin, is a semi-transparent prim blended twice
(`cort_evolved_pre_battle`'s flesh walls). Retail's prim leaves apply `NCLIP` to
a semi prim exactly as to an opaque one, so its packets for the strand overlays
all carry one winding. The field pass culls back faces by a fragment test
(`set_backface_cull`), and the textured and untextured semi-transparency passes
re-draw the semi prims through their own fragment entries; both blend entries
discard the same winding the opaque entry does. The browser page runs one
fragment program for both passes.

When comparing such a family draw by draw, mind the packet length. The strand
mesh carries two groups (32 `FT3`, flags `0x0020`; 100 `FT4`, flags `0x0022`),
and a `POLY_FT3` packet has **seven** payload words (colour, then three `xy` /
`uv` pairs; the field leaf `FUN_80044C14` tags it `0x07`). A display-list walker
that accepts it at six drops every `FT3` in the list - this state's own list
holds 172. Decoded at seven the family matches triangle for triangle: retail
`55`, the port `54` front-facing of `128`.

### Stacked shells the coplanar pass lifts

The same state's strand shell also draws about seven pixels above retail's.
`jouine`'s room is five placed objects on one origin: records `0`, `2`, `3`
(twice) and `14` all stand at `(3136, 0, 3136)` with `+0x16 = 0`, and in the RAM they
share one view translation (`+0x2C..+0x34`), so retail draws every shell from
the same point. The port's cross-draw coplanar pass
(`legaia_engine_scene::coplanar_draws`) finds the strand shell (record `14`,
model `1`) coplanar with the wall shells on every facet family, lifts it a
rank along each family's normal, and sums the lifts: each lift points up
(`lift_dir`), so around a closed ring the horizontal parts cancel and the
vertical ones add, to `(-2.0, -15.9, -1.9)` world units. A translation cannot
separate two concentric shells on every facet at once, so the sum only moves
the image. With the lifts off this frame reads `0.909` against `0.905`, the
rest of the residual being sampling: the wall vertices match retail's packets
to about a pixel. Separating stacked shells by depth rather than by moving
them is renderer work on both hosts, and the pass is unchanged.

### One glide frame ahead, or a few frames into an arrival

These field states miss retail for timing the seed does not replay, not for
a compose the port gets wrong:

- `kor5_post_436_organic` holds its camera mid-glide: the state's mover
  (`FUN_801DC0BC` on the actor lists) is `69` frames into an `80`-frame
  linear glide whose pair block runs pitch `-100 -> 700`, yaw `-780 -> 0`,
  eye Z `2740 -> 8320`, `H` `448 -> 400`. Retail reads `590 / -108 / 407`,
  eye Z `7552` - exactly the pairs at `69 / 80`. The frame-skip history that
  put retail's counter on `69` does not replay, so both sides stand the glide
  on retail's progress ([below](#a-glides-start-pose-is-history)).
- `retona_field_card_boot` was caught a few frames into the card load's
  arrival: the op `4C 12` word `0x8007BCB8..BA` reads `27` (mid-ramp), and
  the fog pool holds 27 particles whose ages are all under half of the
  `0x400` brightness ramp. The particles' colour is
  `grey * tint * brightness >> 15`, so retail's sheets are nearly black; the
  port, past its settle, drew them at full strength over the cave's holes.
  The same frame shows the scene geometry at full brightness while the word
  reads `27`, so the word is not a multiply on the whole field frame there.
  The image child seats the tint the frame on screen lit its sheets with
  (`retail_fog_tint`, `LEGAIA_SEAT_FOG_TINT`): each byte ramps through its
  own slot of the ramp pool `0x801C66A0`, so a byte still ramping is taken
  back the two frame steps between the newest frame and the screen
  (`retona` `27 -> 38`, `.9386` to `.9906`; `concnow_field_door_hop`, ramping
  `0x80 -> 90`, `105 -> 106`).
- `keikoku_chest_open` shows the party HP readout over a chest whose record
  is already running: the chest actor (`P1`, `+0x50 = 19`) is engaged
  (`+0x10 & 0x100`), stepping (`+0x9C = 0`) and parked on its lid's end-latch
  wait `2D 08` at `+0x2F`. The player object (`*0x8007C364`) holds `+0x10 =
  0x090A0880`, the engaged bit **set** (`keikoku_chest_pre` holds
  `0x09020880`, clear), while the countdown `_DAT_801F348C` still reads `0`,
  where a rearm under Field HP Display Immediate stores `0x28`
  (`0x801D0E24..0x801D0E2C`). The order of the actor lists explains it, not a
  display lag: `FUN_801D0D38` runs inside the player's tick `FUN_801D1344`
  (`0x801D1660`), and the player node sits on `_DAT_8007C34C`, the first list
  `FUN_80016444` walks (`0x800165A4`), ahead of `_DAT_8007C354`, whose
  `FUN_8003BC08` steps the runner that raises the bit (`0x8003BD34`). On the
  frame a record first engages the player the routine still sees the bit
  clear and draws. Both hosts ask the rearm term one frame late
  (`FieldPartyHud::rearm_term`), and the suppress kernel does not hide the
  readout on a conversation or interaction record by itself - retail hides it
  under one only through that rearm. The capture is script-gated, so the
  image child cannot phase-align the countdown to a tick (its `capture_tick`
  is only the gate's deadline); a gated capture whose retail countdown reads
  `0` pins the engine's at `0` instead.

### A poked player keeps the arrival focus

Retail writes the camera focus `0x80089118` / `0x80089120` on two legs only:
the snap, and the follow ease `FUN_801DB510` on a frame it runs **and** the
player moved. The ease's stationary test (`0x801DB578..0x801DB5A4`) compares
the player's position with its previous-position pair `+0x1C` / `+0x20` and
branches past the pin leg `0x801DB820`; and the player tick `FUN_801D1344`
does not call the ease at all while the player is movement-locked
(`+0x10 & 0x80000`, the branch at `0x801D17DC` - only the shake
`FUN_801D9D30` runs), unless scratchpad `0x1F800394 & 0x10000` lets it
through. A player that moves without an eased frame leaves the focus
behind:

- `retock_innkeeper_talk_open` and `retock_inn_stay_prompt` were captured by
  warping into the inn at `(15168, 1280)` and then **poking** the player to
  `(14816, 1728)` (`LEGAIA_POKE_POS`); the states hold the position and its
  previous pair equal, so the focus stays at the arrival tile (`-15168`,
  `-1280` stored).
- `kor5_post_43a_checkpoint` was poked onto `(32, 41)`; the focus Z reads
  `11840` (tile `92`, near the room's south end the route started from).
- `baka_fighter_entry_pretransition` is the organic shape: the sit script
  carries the movement-locked player from X `2854` onto the chair at `2752`,
  and the focus X stays `2854`.

The engine follows the same rule (`ZoneFollow`'s gate in
`Camera::zone_follow_tick`), but the seat is an arrival and its snap pins the
focus on the seat. So the corpus reads retail's focus pair whenever it is not
`-player` (`RetailObs::seat_focus`) and seats it with the position: the
headless seed arms it on the zone camera (`ZoneFollow::seat_focus_after_snap`)
and the image child takes it as `LEGAIA_SEAT_FOCUS`, and in both the snap
lands it after its clamp. The ease then leaves it until the player moves, so
the `camera` channel and the frame both look where retail's looked. A menu over
a field carries the same history: the Retock `shop_*_retock_retail` captures poke
the player beside the merchant, so their focus stays where the door left it. It is
history the seat cannot replay, exactly as the camera parameter block is -
what the channel still scores is the pose the engine composes around it.

The same gate leaves the **rest** of the pose half-eased.
`town01_npc16_dialogue_first_page` was poked to `(3456, 3072)` and stepped
154 units down to Z `2918` before the talk locked the player, so its follow ease ran
for only those frames: the state holds eye `(-87, 1117, 11202)` where the
engine's snap composes `(-87, 1444, 11224)` at the same seat, pitch, yaw and
`H`. A PCSX-Redux run from the state confirms the engine's target: with the
talk open the globals never move (the lock), and once it closes a three-frame
step eases eye Y `1117 -> 1158 -> 1194 -> 1226`, each step about an eighth of
a gap that closes near `1450`. The eye is ease history like the focus, not a
compose the engine got wrong.

The ease's stationary test (`0x801DB578..0x801DB5A4`) covers the whole
compose-and-ease, not only the focus pin, so a player that stops walking
leaves the eye wherever the last moving frame put it. `keikoku_chest_pre` and
`_open` stand at the chest with eye Y `673` against the `732` the seat's snap
composes. The image child therefore lands retail's eye translation after its
snap too (`RetailObs::seat_eye`, `LEGAIA_SEAT_EYE`,
`ZoneFollow::seat_eye_after_snap`), and the engine's ease carries on from it
the next frame the player moves. The two chest frames read `.958` to `.994`
and `.966` to `.998`. The headless `camera` channel keeps the snap's eye and
scores it against the staging descriptor ([below](#the-staging-descriptor)).

Pitch, yaw and `H` sit on the same descriptor list and the same moved-frame
legs, so they freeze with the eye. `rimelm_wall_press_left` walked a mode-1
yaw sweep left into a wall: its staging descriptor reads yaw `233`, which the
engine composes to the unit, and the live yaw `220`, where the last moving
frame left it. The image child lands retail's three angles after its snap as
well (`RetailObs::seat_angles`, `LEGAIA_SEAT_ANGLES`,
`ZoneFollow::seat_angles_after_snap`); the frame reads `.979` to `1.000`.
The `camera` channel's yaw tolerance absorbs a 13-unit miss, which is why it
read `1.000` against a frame that did not.

<a id="the-staging-descriptor"></a>

The staging descriptor `0x801F3580` holds the pose the ease is heading for,
and it settles which side a remaining `camera` miss is on. In
`drake_castle_to_worldmap` it reads eye Z `16784` against the live `16687`,
and in `doman_arrival_from_korb2` (walked by tile pokes) pitch `444` and eye
`(-86, 495, 11061)` against the live `474` / `(-86, 408, 11042)`; both players
hold their previous-position pair equal to the position. The engine composes
`drake_castle_to_worldmap`'s descriptor to the unit and `doman_arrival_from_korb2`'s
pitch exactly, with its eye `28` / `8` off the descriptor where the live pose
is `87` / `19` off it, so the bulk of both misses is the frozen ease, not the
compose.

The walking captures settle the same way, all of their residue on the ease
side. The engine's seat composes the descriptor to the unit in every one:

| State | Descriptor (= engine) | Retail live |
|---|---|---|
| `kor_field_route_walk` | yaw `1605`, eye Y `768` | yaw `1702`, eye Y `681` |
| `kor3_field_route_walk` | yaw `621`, eye Y `1152` | yaw `511`, eye Y `1292` |
| `kor4_field_route_walk` | yaw `816`, eye Y `1152` | yaw `731`, eye Y `1163` |
| `tower_field_walk` | eye `(-135, 714, 17303)` | eye `(-135, 609, 17284)` |
| `deene_field_card_walk` | eye `(-76, -1894, 9770)` | eye `(-76, -1837, 9769)` |
| `retockin_field_route_walk` | eye `(-124, 2040, 15897)` | eye `(-124, 1999, 15895)` |

The live pose is history no seat replays, and scoring the seat's compose
against it would read as a camera defect that is not there. So the `camera`
channel takes the nearer of retail's two poses (`RetailObs::camera_staging`):
the live globals, which a script's shot owns and the engine lands on, or the
staging descriptor, which the follow compose answers for. A pose that misses
both still scores its miss, and the detail names the pose it was scored on. The
image child seats the live pose, taken back two ease steps for a player who
moved on its last pass ([the seeding model](#the-seeding-model),
`walk_rewind`).

A PCSX-Redux state holds both framebuffers, and the one not on display is the
pass between the RAM and the frame on screen. `kor_field_route_walk` displays
the buffer at VRAM `y 240`; the one at `y 0`, scored the same way, reads `.998`
against the engine seated on the rewind's **first** step alone - yaw `1735`,
eye `(0, 652, 4768)`, the player on the previous-pass pair `(1656, 3730)` - where
the displayed buffer reads `.817` against it. So the one-step law holds to the
unit on a stair walk, and what the displayed frame still misses (`.912` on the
two-step seat) sits in the second step: a pose one ease step past the first
(`1769`, `622`) does not reach the fit the open thread names
([open threads](../reference/open-rev-eng-threads.md)). Dump both buffers with
`pcsxr-state vram` and crop each at its own display origin.

<a id="the-walk-rewind-and-the-ordering-tables"></a>

The ordering tables do not reach the displayed frame either. Of the two
double-buffer records at `0x8007BF30`, record `1` holds a full table (`771`
packets) whose raster (`ot-raster.py`) is the buffer at `y 4`, the pass
between, and record `0` - the one that drew the displayed buffer - is already
cleared for the next pass (`16` packets). What the frames do show is the
shape of the miss. Tile by tile, the displayed buffer stands `(8..12, -4..-10)`
px from the `y 4` one, the vertical part growing toward the near floor at
the lower left: parallax, so the camera moved between the two passes, not
only turned. Both later passes hold eye Z `4768` and `H` `256`, the block's
own constants (mode `4`, `B60A` `0`), so no follow-ease step on either side
of the staging pose reaches the fit's farther eye. The rewind's candidates
score `.912` (the previous pass's target recomposed on its footing), `.927`
(recomposed on the newest pass's floor) and `.928` (both steps against the
staging pose). The walk continued from the state (`walk_film.csv`, pad held)
shows the footing trailing the floor: the staging eye Y sits on the floor's
tier (`768`, `1024`, `1152`) from the first pass on it, while the footing
conforms `24` a pass behind. But recomposing on the newest floor puts `kor3_field_route_walk` at `.916`, against `.991`: its footing descends `32` a
pass (`-192` to `-160`), and its frame stands on the older target's eye Y
`1280`, which the footing gives.

<a id="the-walk-film-before-the-save"></a>

A film of the passes **before** the save settles it. The route that made the
state is deterministic under PCSX-Redux: `korb2_field_card_boot` walked by
`autorun_walk_route.lua` (korb2's door-`0` tile, then kor toward the
elevator, the random fights on the harvester's hand) reaches the scene
checkpoint on the same vsync `8557` with the same RAM, and
`LEGAIA_FILM_SCENE=kor` films every pass before it. The displayed frame is
the RAM's pose of the pass two back, exactly: the image child seated on that
pass's row - player `(1680, -32, 3730)` heading `1024`, yaw `1770`, eye
`(0, 611, 4768)` - reads `1.000`.

| Pass | Player `(X, footing, Z)` | Yaw / eye Y | Staging yaw / eye Y |
|---|---|---|---|
| displayed | `(1680, -32, 3730)` | `1770` / `611` | `1670` / `640` |
| between | `(1656, -56, 3730)` | `1736` / `651` | `1641` / `768` |
| RAM | `(1638, -64, 3748)` | `1702` / `681` | `1605` / `768` |

Two inferences of the rewind miss it. The previous pass's target is composed
on the composer's floor, not on the footing: `FUN_801DAB90` samples
`FUN_80019278` through the MAN-header ladder
(`World::sample_field_floor_height_static`), and under the pass-between player
that floor is already on the `768` tier while the footing still reads `-56`.
The rewind takes that floor from the engine's seat (`EngineObs::walk_floors`, `RetailObs::reseat_walk_rewind_on_floors`),
which reads `.923` on the state against `.913` without and moves no other walking state. The rest is
the seat: the player stepped `(-18, +18)` on the RAM's pass after `(-24, 0)`,
so a constant step stands the displayed player at `(1674, 3712)`, `18` units
off. No copy of `(1680, 3730)` exists anywhere in main RAM, but the step is
not history: the pad held one way all along. The player's tick remaps the
held word in place (`jal 0x800467E8` on `&_DAT_8007B850` at `0x801D03E4`),
runs it through the wall-slide resolver `FUN_80046494` at the player's own
position (`0x801D03EC`) and steps and turns along the mask it returns
(`andi s3, s0, 0xF000` at `0x801D04B4`). The state's held word reads `0x8000`
(Left); the stair rail widened it to Left + Up on the RAM's pass only, a
diagonal of the cardinal `24` less its quarter. So the older step is the one
the resolver answers at its own start (`WalkHistory::older_step`, over the
engine's collision through `EngineObs::walk_older_step`): tried on the newest
step's mask first, then on the held mask unwidened, at the controller's
cardinal step, and only where the resolver reproduces the newest step at the
previous pass's player. On `kor_field_route_walk` it answers `(-24, 0)`, the
seat lands on the film's `(1680, 3730)` and `image` reads `.997` (`.922`); no
other walking capture in the corpus moves.

A seat is not the last snap of the settle window. The entry script runs its
first pass on the ticks after the seat
([below](#the-region-selector-band-and-the-entry-order)), and in `town01` and
`town0c` the region selector's arm ends on `4C 39` (query, footing conform,
snap and focus clamp), two ticks after the seat composed the same pose on the
same spot - which put the composed eye back over the one the seat had landed.
Retail ran that pass when the player arrived, before the walk that left the
eye where the state holds it. So the zone camera
keeps what a seat landed, with the pose its snap composed (`SeatHold`), while
the player stands on the seat, and re-lands it on any later snap of the same
pose there. `town01_npc16_dialogue_first_page` read `0.939` to `1.000`,
`v0_1_pre_battle_tetsu` `0.972` to `1.000`, and the two Mei house doors
`0.971` / `0.982` to `1.000`; the card-boot states that snap again move a few
thousandths each.

The hold keys on the player's footing as well as the spot, and a seat stands
the player before the footing conforms. `deene_field_card_walk` is seated at
`Y = -160` and stands on `512` a tick later; its seat snap composed at the
first height (pitch `340`), the region selector's `4C 39` re-snapped at the
second (pitch `424`, eye `(-76, -1894, 9770)`, the state's own staging
descriptor), and a hold keyed on `-160` would no longer match, drawing the frame under the composed eye rather than retail's live `-1837`: three pixels high. The footing settling under an unmoved player moves the hold
to the settled height and the pose composed there (`SeatHold`, in
`ZoneFollow`'s snap epilogue), so the re-snap re-lands the seat.

### Arrival states are captured before the town runs

`s2_rimelm_town01`, `doman_arrival_from_korb2` and `son_arrival_from_doman`
carry the town's scene label and field mode, but every other observable is
still the overworld's: GTE `H = 368` (the value every `world_map`-class state
holds, and no other `field`-class state), BGM word `2000`, the fog gate raised,
and an overworld footing. `son`'s scripts write no fog gate at all, and
`FUN_8003AEB0` clears the gate on every scene load that is not a warp return
(`sw zero,-0x47ac(v0)` at `0x8003B690`, behind the `_DAT_8007B8B8 != 2` test
at `0x8003B510`), so a `son` whose loader had run could not hold it raised.
The loaded-scene define settles it: `0x80084540` still reads `map01` (`85`)
or `map03` (`391`) in all three. The corpus therefore scores them as the
overworld ([above](#the-corpus)), where the word, the gate and the camera
agree. Scored under the label, every one of those channels would compare the
overworld against the town.

`s2_rimelm_town01` also holds none of `0x526..0x531`, the band `map01`'s
per-frame body owns (each pass clears `0x527..0x52E` and sets `0x528` while
the player stands in the map). Its install slice clears the band
(`+0x36..+0x44`) and the opening's walk record takes the player before the
body runs once - the system context is parked on `+0x13F` - so the band stays
down for the whole walk to the door. The seed starts that record at the
install pass for the same reason
([a record that took the player at the install pass](retail-compare/mid-script.md#a-record-that-took-the-player-at-the-install-pass)).

### A held track

The word says which track a script selected, not whether it sounds. Retail's
field slot `0x8007052C` is attached and audible only while the playing word
`0x8007B708` is raised (the replay primitive `FUN_80026478` sets it; the stop,
pause and timed-release arms clear it) and the slot's `SsSeqSetVol` word
`+0x6` is non-zero (`FUN_8002657C`, zeroed by the same arms). The engine's
side is its director's last control op after its last start. The `bgm`
detail marks either side `(held)`; the score stays on the word, because
every held-versus-sounding split in the corpus is script progress - a
timeline pause (`rim_elm_zoom_intro`, `rikuroa_pre_caruban`), a minigame's
own stop (`minigame_dance_pcsx`), a swap in flight - which the seed cannot
resume.

A swap in flight is the shape the word misreads most. Op `0x35` sub-op `9`
stores the new id at once, but the old track keeps the slot until the script's
sub-op `0xA` commit ([audio](../subsystems/audio.md#the-track-swap-handshake-fun_800243f0--op-0x35-sub-op-0xa)):
`chapter2_garmel_pre_songi` and `_pre_zeto` hold `_DAT_8007B750 = 0x9`
(start pending, load settled), the word naming `2033` / `2052` while the
loaded barrier `0x8007BA9C` still names `2043` and the slot is silent. The
same limit covers a flag the running script wrote after the entry read it:
`koin1`'s slot-machine record (`P1[56]`) raises `0x4B8` before its warp, and
the entry parks the track (`0x1000`) when that flag is up, so a fresh entry
over `minigame_slot_machine_pcsx`'s flags parks where retail's earlier entry
started `2018`.

### Ending vignettes are mid-script

`ending_vignette_rimelm_walkaway` is `map01` inside the credits: retail reads
pitch / yaw / eye depth `416 / 75 / 10389`, the engine `370 / 0 / 6400` after
the settle. The engine's camera is not wrong, it is early. The seed enters
`map01` and seats the player, and the credits script starts over: one tick in
it moves Vahn to the start of the path and snaps the eye depth to `6400`
(op `0x45`, slot 5 alone); about sixty ticks later a glide beat pulls the
camera back and round (slots 0, 1, 3..8). Traced per tick, the engine's
globals reach `416 / 77 / 10477` near tick 190 of that walk - within two
angle units and a hundred depth units of the retail state.

Retail is parked on the record's `B8 F8 82 08` rotate at `+0x97` with the
player still walking the compass leg `C1 F8 03 C4` at `+0x93` (the player's
`+0x94`), and the camera mover 123 of 780 frames into its glide. That is
the compass-walk arm's own shape: it seats the leg on the player and returns
past the op, and the `B8 F8` waits in the dispatcher prologue until the leg
lands. The `45 0B` glide after `+0x6E` likewise starts with the `+0x6E` leg,
not after it. The engine plays the walk the same way. Its legs once
stepped one unit a vsync and freed the next op on the vsync after a landing,
which put Vahn about a dozen vsyncs ahead of the glide over the record's five
walks and turns; on the game-frame grid
([cutscene](../subsystems/cutscene.md#record-pacing---the-60-hz-sub-clock))
the gated state stands `8` units from retail's player.

The frame matches once the overworld scales about the right point. The
credits walk holds the focus `(12091, 3449)` about a hundred units off the
player `(12194, 3550)`, and retail's 6x overworld scale, carried by the
rotation matrix, scales the world about the focus; the port scaled it about
the player, which slid the whole frame about 25 px sideways at that depth
with every camera word on retail's
([world-map](../subsystems/world-map.md#walk-view-camera-retail-model-ram-pinned)).

The same record re-skins Rim Elm's landmark: `CC 08 50 20 00` puts record 8
on model `32`, the village the frame's foreground shows. The engine had run
the op without drawing it - the swap landed on no table a host read, and the
landmark's context sat on its key tile two tiles north of the object, so the
record's own `A3 08 60 17` read as a move - and drew the `.MAP` slot's mesh
in its place ([world-map](../subsystems/world-map.md#placed-actors-and-the-mesh-resolver)).

The `credits_*_pcsx` rows are the same vignettes captured on PCSX-Redux,
played on from the ending's Rim Elm. Its south gate band (`town0e` `P2[6]`)
carries the hero out only once the Village Elder, who stands in the gate
opening (`P1[24]`, seated there by its spawn prologue's `4C 51 97 AF`),
has had his talk paged to its end; a walk onto the band before
that stops at `(24, 47)` against him.

### The dance-hall state is inside the contest-entry cutscene

`minigame_dance_pcsx` is `koin3` with the qualifier request (story flag
`0x134`) raised, captured on the frame the hall starts loading the dance. Its
NPCs stand where `koin3`'s partition-2 record 6 walks them: a run of
cross-context `4C 51` NPC-run ops (from MAN offset `0x3ACF`) moves the player
to tile `(46, 101)`, Gala to `(49, 101)`, the Disco King to `(6144, 12672)` and
Mary to `(5760, 13120)` - every one of those positions is the retail
actor's own - and four of the floor dancers the headers place are gone from
the state's actor list. The engine seeds a fresh
scene entry, so it draws the placement headers (the Disco King front and
centre at `(6144, 13248)`, the four dancers present) and the frame reads as
"dancers placed wrong". It is script progress, not placement; the retail
frame is also partway into the load fade.

Record 6 sets `0x59C` just before the wait the state is parked on, and the
entry script reads that flag as the return from the dance floor. A card load
over the captured flags would spawn the judging record `P2[9]` ("Now for the
judges' decision.") and hold its box over the darkened scene, so the seed
lands the save without the record's own latches
([above](#mid-script-states)). The push itself is drawn
under any box, the order retail's ordering table gives a kind-2/8 push
(`FUN_80024EE4` links at bucket `a0`, the MES glyphs at bucket 1 -
[cutscene](../subsystems/cutscene.md)), and is framed at the displayed wait.

What still parts the frames is the stage. The back wall's three poster
panels are a video wall: `koin3`'s motion streams on `P0[5..=8]` cycle each
panel's mesh with op `0x0E` ([motion-vm](../subsystems/motion-vm.md#op-0x0e---the-model-swap)),
and the state holds the centre panel on a model whose nine cells tile one
large image of Mary. The engine runs those streams, and the image child seeds
each record's captured model (`retail_object_models`,
`LEGAIA_SEAT_OBJECT_MODELS`) on the frame it captures - the displayed frame's
model, not the RAM's. A swap runs without a yield and the `0x05` wait after it
adds the frame step to its cursor `+0x8B` on the swap's own tick, so a cursor
spent back over the recent steps in two ticks or fewer dates a swap newer than
the frame on screen, which still shows the swap before it. A wait that runs
out clears the cursor, steps over itself and yields ahead of the next swap
(`0x800388AC..0x800388C0`), so a cursor of `0` past a `0x05` dates the swap by
the whole wait. Two of the panels swap every six vsyncs, two passes at step `3`,
so they are caught there on both Disco King states: `koin3_disco_king_talk_open`
reads `.991` to `1.000`, and `koin3_disco_king_points_box` `.983` to `.998` with the
walls' strobe above. The hall's beams are not part of it: they are placed
objects on clip `2`, all on one cursor, and stand on retail's frame. The dance floor's
palette cells are on the strobe the photosensitivity section describes
([field-ambient-fx](../subsystems/field-ambient-fx.md#photosensitivity-guard)),
re-keyed every game tick.

The floor itself is drawn on both sides - every floor packet of the state's
display list has an engine triangle in the same family, place and colour. What
blacks it out in the port is the load fade: record 6's colour tween pushes a
full-screen `POLY_F4` under ABR `2` (`B - F`), and the push in the state's own
display list is grey `141`, linked after every scene packet. That list is the
one the GPU drew into the **back** buffer: VRAM's draw buffer holds a frame
whose floor the subtract has taken to black, while the displayed buffer is an
older frame under a lighter push, with the floor still green. The lag is the
usual two game frames, measured off the tween itself: the walk-in actor
(`_DAT_8007B62C`) reads clock `+0xC8 = 21` of a `27`-vsync ramp on a step-`3`
frame, so the tick the RAM holds built a push of clock `18` (grey `170`); the
draw buffer's list is the frame before (clock `15`, grey `141`), and the
displayed buffer's floor, read against the draw buffer's, sits under a push
of about `117..125` - clock `12`, one more frame back.

The engine draws that push too, and two things had to hold for it. The hall
sits on a frame-step floor of `2` and retail runs it at `3`, so on the engine's
own cadence the displayed wait of `15` is not a sum the record ever holds: it
gated a vsync late, on `16`. The seed hands the engine the capture's measured
step ([above](#the-seeding-model)), and the gate is met on `15` (`21` on the
RAM's side). And the tween is ticked in the frame its op ran - the state holds
its clock and the wait's sum on the same `21` - where the engine's actor pass,
which runs ahead of its script pass, first ticked it a frame later and drew
every scripted fade one frame light. With both, the dancers' colours sit within
a few levels of retail's (`(26, 20, 7)` against `(23, 18, 7)` over the centre
pair) where the late gate read them darker and the late tween eight levels
brighter.

What still parts the frames is not the fade. The engine's floor is black under
a push retail's floor is still green under, so its cells are darker before the
subtract: the strobe's phase.
Retail's own two buffers - one game frame apart - agree on only `0.80` of
the blocks: the floor's palette strobe and the laser beams (the CLUT-cell
cycler on `(32, 507)`) that are on in the displayed frame and off in the
drawn one. The beams' cycler is walked back to the displayed frame
([above](#the-seeding-model), `cycler_displayed_adds_flagged`). The floor's
rows follow the leader, whose strobe the seed walks only as far as the RAM's
pass allows, and what is left is that frame-to-frame strobe, a capture
limit.

The phase gate resumes record 6 and replays that staging, which puts the
camera exactly on retail's shot and the player on retail's `(5952, 12992)`.
An engine that stepped the placements the record pokes left the player at
`(6208, 13120)`; no poke engages a placement, so none runs.

### A capture parked on an end latch gates on the clip cursor

`minigame_baka_pcsx` is `koin1` with the player's talk to the Baka Fighter
cabinet (flat `64`) parked on `AD F8 08` at `+0x41`, the spin on the end latch
of the sit-down clip the record poked just before (`B8 F8 84 17`, `B3 F8 0A`,
`AC F8 08`). The state says how far that clip has run: the player holds clip
`4`, fifteen frames at three cursor units a vsync, on cursor `219` of `239` -
seven vsyncs short of the latch - and the frame on screen shows him seated
with his back to the camera.

A gate on the PC alone is met on the first tick the engine's record stands
on the `AD`, where the clip has only begun, and the engine frame caught Vahn
swinging a leg over the stool. So a gate parked on `AD F8 08` carries the
player's clip cursor `+0x68` (`ScriptGate::latch`) and is met once the
engine's player clip (`World::player_script_clip_cursor`) has run as far.
That is the RAM's cursor, and a latch has no wait to take the display lag
off, so the image child takes its frame the lag's ticks earlier (the battle
drives' retake, `LEGAIA_CAPTURE_DISPLAY_LAG`, counted from the tick the
engine started replaying the record). `minigame_baka_pcsx` reads `0.965`
and `minigame_slot_machine_pcsx` `0.993` (from `0.961` / `0.990`); the
remaining blocks are the floor emblem's palette cycle.

A spin on another actor's end latch (`AD <t> 08`, `t` a placement or an
object) gates the same way: the gate carries the target, its clip `+0x5C` and
its cursor `+0x68` (`ScriptGate::clip_latch`), and is met once the engine's
clip on that target (`World::npc_clip_for_target`) is the same and has run
as far. The clip seat stands the cursor back on the displayed frame once the
gate holds, so the gate keeps the latch from the tick it is first reached
while the target stays on that clip. This is what dates a bind the record
made inside the display lag ([below](#the-other-framebuffer)):
`urudre2_dark_floor` reads `.999` (from `.974`).

### A capture held behind a walking placement gates on the leg

A compass walk on a placement (`B7` / `C1 <id> b0 b1`) does not park its
record: the arm seats the op on the target's `+0x94`, raises its `0x400` and
returns past the op, and the dispatcher prologue (`0x801DE90C..0x801DE944`)
then returns the record's next cross-context op on that actor at its own PC
until the walk kernel lands the leg. A capture parked on that op says
nothing about the leg through its PC; the target's spent units `+0x54` do.
`rim_elm_queen_bee_battle` is parked on `town0c` `P1[21]`'s `C1 3B 02 41`
with flat 59 eight units into the `C1 3B 02 46` leg before it (`64` world
units west of the leg's start), and a gate on the PC alone met it on the
leg's first tick, with Nene still on her start tile.

So a gate on a cross-context op whose target node carries the halt bit with
a compass walk seated carries the target byte and that cursor
(`ScriptGate::walk`, the `:w<id>.<units>` tail of `LEGAIA_SCRIPT_GATE`), and
is met once the engine's leg on the same placement
(`World::npc_compass_walk_accum`) has spent as many - or has landed. A leg
spends one unit a vsync, so the image child's gate takes the display lag's
vsyncs off. The `npcs` channel reads `0.973` to `1.000` on that state.

The same capture shape exposed an engine defect on the frame grid's other
side. A turn (`B8 <id> <dir> <budget>`) raises the same `0x400` on its NPC
for the ramp, so the op after it on that actor waits too; the timeline
honoured that for a turn armed on an earlier tick but not for one armed in
the same slice. `edteien` `P2[1]` (`ending_vignette_fullscreen`) runs
`B8 0A 82 0C` then `C1 0A 02 CB`: the engine started flat 10's walk with the
turn, twelve vsyncs ahead of retail's, and the state caught it `28` units
further along. With the hold, every placement of that state stands on
retail's position.

### An attack-face capture frames the shot the state before it armed

The three `super_queue_replace_*` states are one base capture with a
RAM-injected action queue, so they carry the same camera words: `ctx[7]` is
`0x14`, `ctx[+0xD] = 3`, `DAT_8007BD71 = 0xFF`, eye `(0, 972, 2867)` at pitch
`0x80`, yaw `3205`. The seed `0x0C` stores the `0x800` rung over the yaw
counter (`0x801E2CF8`), arms case 6 (`jal 0x801D5854` with `a1 = 6` at
`0x801E2D50`), and only then stores state `0x14` (`0x801E2F18`) and the
`0x200` rung (`0x801E2F20`). The capture reads `0x14` with the counter still
on `0x200`, so `0x14`'s body has not run: the camera is the walker's pass
after the seed's arm, closing on that arm's endpoint, yaw `4062` =
`0x800 + 0x800 - actor[+0x46]` (the capture's tween table `ctx[+0x118C]`).

Three things put the engine on the same pass:

- **The seed's own shot.** On the per-vsync SM the seed's pass and the
  `0x14` store land on one tick, and the camera framed the live state. So the
  seed's shot never reached the camera, and the engine glided toward
  `0x14`'s `0x200`-rung endpoint (`2561`). The camera now frames the seed's
  pass as the seed's on both cadences (`World::battle_camera_state`).
- **The acting seat's heading.** The case-6 arm subtracts the attacker's
  `+0x46`, which `0x14` recomputes from the target bearing
  (`0x801E3078..0x801E3088`). Before that store, the heading is the one
  Vahn's last turn left (`34`), which the replayed prompt does not restore,
  so the seed stands the seat on it (`RetailBattle::seeded_facing`). A
  Spirit turn (category `4`) writes no heading at all, so the seed keeps the
  acting seat's through its band and its Done tail too
  (`nivora_duel_pre_megaton_press`: Gala at `3980`, which the Done band's
  case 6 subtracts from the yaw counter).
- **The turn order.** The capture is round `0` (`ctx[+0x28A] = 0`) with
  both initiative keys `+0x16C` spent, so Gobu Gobu had already dispatched.
  A replayed swing walks Gobu Gobu about `250` units on and pushes Vahn `164`
  back, so the spent key is seeded
  ([combatants that had already acted](retail-compare/battle-walks.md#combatants-that-had-already-acted)): the monster sits the round
  out and both stand on retail's ground.

With all three the endpoints agree (`4063` against `4062`), the glide origin
is aligned ([an ease-out camera carries its history](retail-compare/battle-camera-ease.md)), and the
`camera` channel reads `1.0`. The frame's residual is the pose of the
injected swing and the stage.

## See also

- [capture-coverage](capture-coverage.md) - the corpus's denominator taken
  from the disc: which scenes, monsters, enemy attacks, casts and screens a
  retail state shows, and the ranked worklist of the rest.
- [cast-sequence-oracle](cast-sequence-oracle.md) - one cast recorded on both
  sides and scored frame by frame, paired on the action-SM clock; the answer
  to a cast whose only state is a white-flash frame.
- [recomp-differential](recomp-differential.md) - the frame-tagged
  differential against the static recomp.
- [host-drift](host-drift.md) - the three-host parity gates.
- [mednafen-automation](mednafen-automation.md) and
  [pcsx-redux-automation](pcsx-redux-automation.md) - how the library states
  are captured and catalogued.
