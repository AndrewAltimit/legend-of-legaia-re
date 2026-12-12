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
(the driver's `--smoke`, [the smoke tier](retail-compare/image.md#the-smoke-tier)), and `--jobs`, `--cache` and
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
scored frame's [`exact`](retail-compare/image.md#the-pixel-scores). The test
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
| headings | `actor + 0x26` | the player's, and every field-actor-ticked (`FUN_8003BC08`) node's keyed by its flat record `+0x50` ([the facing channel](retail-compare/channels.md#the-facing-channel)) |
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
sub-screen word `DAT_801E46A4`: a pause-menu screen is reached through the pad,
a script-entered screen is armed the way its script arms it, and a capture with
the word clear is the title screen's.

- [Menu, movie and minigame states](retail-compare/other-states.md) - menu-class, STR movie and minigame captures.

## Movie states

An STR movie (modes `0x1A` / `0x1B`) has nothing to seed, so a movie-class state
scores the image channel alone against the frame the stream word names.

- [Menu, movie and minigame states](retail-compare/other-states.md) - menu-class, STR movie and minigame captures.

## Minigame states

A minigame-class capture (mode `0x19`) names its minigame by the door warp's
sub-id; the seed lands the departure scene and takes the same warp, and only a
phase the warp or a fixed pad sequence reaches is seeded.

- [Menu, movie and minigame states](retail-compare/other-states.md) - menu-class, STR movie and minigame captures.

## Channels

Each channel scores in `[0, 1]` and a state's score is the mean of its measured
channels; a distance scores `1` inside a tolerance and falls linearly to `0` at
a cut-off.

- [Channels](retail-compare/channels.md) - every scored channel's rule, including the facing and npcs channels.

## The image channel

The image channel compares the frame retail had on screen with the frame the
engine draws for the same state. It is the corpus's accuracy metric, so most of
what follows makes the two frames comparable: the same rows, the same
rasteriser rules, the same instant.

- [The image channel](retail-compare/image.md) - how retail's displayed frame and the engine's frame are made comparable, and the pixel scores.
- [A drive's frame is the one the display showed](retail-compare/displayed-frame.md) - the display-lag retake of a battle drive: which pose, camera and step the image child draws.
- [The displayed frame: casters, strikes and shots](retail-compare/displayed-frame-shots.md) - per-case rules for casters, strikes and camera shots on the displayed frame.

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
([the walker tasks](retail-compare/displayed-frame.md#the-walker-tasks-name-the-root)).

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
([the walker tasks](retail-compare/displayed-frame.md#the-walker-tasks-name-the-root)), the ghost pose is their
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
([comparing a frame draw by draw](retail-compare/image.md#comparing-a-frame-draw-by-draw)): one draw's corners sit a constant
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
