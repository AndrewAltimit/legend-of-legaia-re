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
([below](#an-ease-out-camera-carries-its-history)) was found by sweeping the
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
| `LEGAIA_RC_SEED_SCAN=1` | the battle search runs every stream instead of stopping at the first that reaches, so the seed trace lists each one's outcome ([pin search](#the-stream-at-the-entry)) |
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
[retail-faithful mode](#both-halves-run-retail-faithful), which turns that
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

**State channels** are measured headlessly. The engine is opened on the
state's scene and seeded through its own card-load path,
`BootSession::resume_save` over the lifted save (seed the story flags;
enter the scene; hydrate party, flags, bag, gold over whatever the entry
reset). Seeding the flags first is retail's order - the card load copies the save block over
the live game-state window before the field init runs - and it is what lets
an entry script or a bind-time prologue read the saved story: `rikuroa`'s
Genesis-tree objects arm their withered morph only while flag `0x142` is
clear. The player is then seated on retail's
`(X, Z)` with the floor-sampled `Y` (`SceneHost::debug_seat_standing` over
`World::debug_seat_player`, the kernel behind `LEGAIA_SEAT`; on a field scene
it is a warp landing and re-centres the region box and the windowed
static-object list on the seat), the zone camera's arrival snap is re-armed,
and the session ticks a fixed settle window with no input.

A state saved while the pad walked the player (`+0x14/+0x18` against the
previous-pass pair `+0x1C/+0x20`, the follow ease's own stationary test)
shows a frame two passes older than its RAM, drawn under a follow camera two
ease steps short of the RAM's. The image child stands one walk step behind
the previous-pass pair and lands the camera taken back two steps of
`FUN_801DB510`'s ease (`walk_rewind`): against the staging target for the
newest step, and against the target recomposed at the previous pass's player
for the older one when recomposing the newest pass reproduces the staging
pose. A mode-4 block aims from the walk-region box centre, so its yaw target
turns as the player walks. The constant walk step and the floor under the
player being its footing are inference; the headless `camera` channel keeps
scoring the compose against the RAM.

The walk is rewound whether or not the camera is still easing. A follow
camera already on its staging pose keeps its live angles and eye, but its
focus is the player, so the frame on screen still stands two walk steps
behind the RAM. `dohaty_field_card_walk` (`-24` X a pass, the camera on its
yaw-`0` target) shows the scene `13` px left of a frame seated on the RAM's
player; the state's two framebuffers and its newest ordering table, rasterised
with `ot-raster.py`, stand `0`, `6` and `13` px apart, one pass each. Seated
two steps back it reads `.994` (from `.725`), and `jou_field_card_walk` `.993`
(from `.894`). A capture whose player stood still on its last pass
(`+0x14/+0x18` equal to `+0x1C/+0x20`) is not rewound even with the pad held,
since nothing in the RAM says how far the pass before it walked, with one
exception. A state saved inside the actor pass has the pair re-latched and the
player's tick still to run, so it reads still over a walking pad.
`tower_field_walk` holds `-X +Z` on the walk clip with the step deltas
`_DAT_8007BDE0` / `E4` up, and its two framebuffers stand `(5, 3)` px apart; a
wall press (`noaru_field_card_walk`) holds the same pad with the deltas down and
both framebuffers on one pose. That state's step comes from the controller's
speed law (`mid_pass_walk_step`). Its camera is not rewound: the player's
tick runs the follow ease at its head and builds the view at its tail, and
neither has run on that pass, so the RAM's eye draws the displayed frame
(`.9656` of the pixels exact on eye Y `609`, `.7800` one ease step back,
`.6057` two).

The snap composes from the state's own camera parameter block
(`0x8007B607..0x8007B627`, `ZoneFollow::arm_arrival_over`; `play-window`
takes it as `LEGAIA_SEAT_CAMERA_BLOCK`) rather than from a tile re-query.
The block holds whichever camera-region record a script or a walk-on loader
last installed, and that is walk history: `kor5`'s `P2[0]` / `P2[1]` are
one-op loaders on the walk-on band at tile X `28` / `26`, and the room's
camera (pitch `700`, `H` `400` against the re-query's `340` / `448`) is the
one the player last crossed into. The composer, the edge clamp and the ease
stay the engine's. The block is taken only when retail's camera has composed
from it - a staging descriptor (`0x801F3580`, the follow ease's, or
`0x801C6EA8`, op `0x45` APPLY's) carries its `H` - because a loader that runs
after the last compose leaves the live camera on the previous block until
the player moves: `kor5_field_card_boot` arrives on `P2[0]`'s tile, so its
block already reads `700` while the camera still shows the `340` shot the
re-query reproduces.

The seat is a player **standing** on the tile, not one crossing onto it: the
walk-on dispatcher's last-tile pair (`FUN_801D1EC4`) is stamped with the seat
tile, because a retail capture of a player stood on a trigger tile holds that
tile in the pair already. Seating without the stamp fired the tile's walk-on
record on the first tick - `kor5_post_43a_checkpoint` stands on `P2[4]`, whose
record walked the player out of the temple. The overworld's portals are
entity auto-engages rather than walk-on records, so on a world map the seat
also holds its tile against them until the player steps off
(`WorldMapState::seat_hold_tile`): a pending-door capture stands on the
portal that already fired, and re-engaging it crossed the door a second time
inside the settle window. BGM starts are recorded by a director on the scene
host's event route.

The seed also hands over the **frame step** retail was running at
(`RetailObs::frame_step`, rebuilt from the frame-time ring at `0x80084098` as
the display lag is; `World::seed_frame_step`, `LEGAIA_SEAT_FRAME_STEP` for the
image child). The step is measured, not installed: `FUN_80016B6C` takes the
longest of its last sixteen frame times and only raises it to the floor
`0x8007B9D8`, so a scene on a floor of `2` runs at `3` wherever a frame costs
more than two fields. Many of the field captures do - `koin1`,
`koin3`, `kor5`, `teien`, `jouine`, the overworld - and the engine, whose tick
is scheduled rather than measured, keeps the floor. That is load history like
the camera block, and it decides which sums a script's `0x4A` wait can hold
([cutscene](../subsystems/cutscene.md#record-pacing---the-60-hz-sub-clock)): a
gate on a wait of `15` is never met on a step of `2`. The seeded step never
goes under the engine's own floor.

The ring stores a frame of `0x2D0` hsyncs or more as the clamp `0x2BC`
(`0x800170A8`), but the step is taken off the raw time there
(`0x800170F8..0x80017104`), so a newest entry reading the clamp is a step-`4`
pass whatever the longest entry says. A scene whose every frame runs long
fills the ring with clamps, which the longest-entry rule alone reads as `3`:
`credits_edstati3_fullscreen_pcsx` and `map01_tree_revival_cutscene` hold
sixteen clamps under scratchpad step bytes `4` / `4`, and a PCSX-Redux film
from the first steps its camera mover `4` a pass. Of the library states whose
newest entry is the clamp, all but one hold step byte `4`. Field and
world-map states take the newest-entry rule (`frame_step`), and every rewind
the step scales moves with it: the tree revival's rings and mist `.926` to
`.961`, the Karisto vignette's walking cranes onto their displayed seat. A
battle state keeps the longest entry, its lag confirmed against the older
ordering table's floor or the pacer's step bytes
([below](#a-drives-frame-is-the-one-the-display-showed)).

On a field or overworld state that holds the scratchpad, the newest-entry
rule is only the fallback: the seed takes the pacer's step byte `0x1F800393`
itself (`RetailObs::seat_step`), for the headless run and for
`LEGAIA_SEAT_FRAME_STEP`, which settles the one clamped state the ring
cannot (`field_walled_collision_pin`, step byte `3`). A battle state keeps
the history's step on both sides. `conc3_ceremony_plaza`, forty-odd actors
at the Conkram ceremony, is one of the clamped rings: seated at `3`, the
ceremony record's walks and flat `35`'s `B8 23 84 0A` turn drifted apart,
and the gate stood the turn nine budget units in where retail's `+0x54`
reads four (`facing` `.962` to `1`).

**The image channel** comes from `play-window`, the real renderer, run as a
child process from a scratch directory under the report, and seeded the same
way: the lifted save is written as a scratch LGSF file whose resume point is
the state's scene, and `play-window --resume-save` lands it through the same
`BootSession::resume_save` the headless side calls. `LEGAIA_SEAT=X,Z` then
seats the player on retail's position, and `--screenshot` captures at a
fixed world tick. Live NPCs are on in both the child and the headless
session: a placement's script runs only while its actor carries the engaged
bit (`+0x10 & 0x100`, raised by a touch), so an idle resume holds the seat
instead of letting a talk body walk the player off it.

A `--scene` door entry is **not** an equivalent seed. It stages the scene
for the free-roam picker (story-twin event flags, the entry BGM pause
dropped) and runs its arrival from the picker's seat, so an entry script
moves the player or points a dialogue shot before the seat applies - a
frame whose headless camera channel is exact would score the arrival
instead of the scene.

What the seeding does **not** carry - each is an instrument limit, not an
engine verdict:

- **Script progress outside a running record.** A state inside a running
  field record is run to that record's phase
  ([below](#mid-script-states)). What the phase gate does not reach - a
  record the engine never gets to, or progress held only in actor state
  (a camera aimed by a script that has since returned) - is the entry
  prologue's, not the retail script's.
- **Actor state.** NPC positions, animation phases, open doors and live
  effects are whatever the engine's own entry produces. One exception is
  seated: a placement retail holds exactly on the decoded target of a
  partition-2 beat's cross-context `MOVE_TO` (`A3 <flat> xb zb`) aimed at
  it. A walk-on beat runs once, and a card load spawns the placement from
  its record head instead, so that tile is the beat's history
  (`retail_compare::scripted_seats`, `World::seed_placement_seat`, the image
  child's `LEGAIA_SEAT_PLACEMENTS`; position only, the heading stays the
  engine's). `kor5_post_43a_checkpoint` was played through `kor5` `P2[3]`,
  whose last `A3 0E 20 5D` stands Old Deez at `(4160, 11968)` where his head
  bytes `20 DC` spawn him at `(4160, 11904)` (`npcs` `.977` to `1`, `image`
  `.986` to `1.000`). A cross-context run-to-tile (`CC <flat> 51 xb zb`) is
  the same teleport onto the same tile decode, so its target is a beat
  literal too: `town0d` `P2[32]`, the Rim Elm revisit arrival, closes with
  `CC 36 51 60 0F 07 42`, Mei on `(12352, 1984)` facing index `7`, where her
  record `P1[21]` seats her on `(12288, 1984)` facing `0`; the heading seat
  below then turns her (`town0d_house_interior` / `town0d_house_free`:
  `npcs` `.983` to `1`, `facing` `.963` to `1`, `image` `.977` to `.993`). The
  engine reaches the seat itself (`engine-scene-host`'s
  `town0d_mei_arrival_seat_disc`). The off-map park literal is seated the same way: a
  placement retail holds on the park seat, whose flat a partition-2 beat
  parks (`A3 <flat> 7F 7F`, or the run-to-tile `CC <flat> 51 7F 7F`), is
  stood on retail's park coordinates with retail's heading, which the beat's
  last walk turned and nothing draws there
  ([the npcs channel](#the-npcs-channel)). The heading is seated also where
  the card load already parks the placement: `garmel` `P2[10]` parks Noa and
  Gala with `CC 1B 51 7F 7F 84 09` / `CC 1C 51 7F 7F 84 10` (compass index
  `4`, `0x800`), and a load past it hides them facing their spawn's `0`
  (`chapter2_garmel_pre_songi`'s flats `27` / `28`). Every later un-park in
  `garmel` is a `4C 51` seat, which writes its own heading.
  A beat's last turn is seated where the card load already stands the
  placement on retail's seat: a heading retail holds that is a compass
  literal a partition-2 beat turns that flat to (a targeted `0x38` CAM_CFG's
  `op0 & 0xF`, or a `4C 51` seat's `depth & 0xF`, through the SCUS
  `0x80073F04` table) is taken over the record's facing
  (`retail_compare::scripted_heading_seats`, `World::seed_placement_heading`,
  the image child's `LEGAIA_SEAT_HEADINGS`). `son` `P2[5]` turns Luctes
  (flat `10`) onto index `3`, `0x600`, with `B8 0A 83 12`, on the tile his
  record `P1[4]` seats him on facing index `7` (`4C 51 92 BD 07 ..`), so a
  state past the beat otherwise scores his record's `0xE00`.
  A placement standing exactly on a tile a beat walks it onto
  (`C7 <flat> xb zb mode`) takes retail's heading the same way: the walk
  turned it along the leg. `kor5` `P2[4]` walks flat `9` onto `(0x99, 0xA8)`
  and `P2[5]` re-seats it there with `A3 09 99 A8`, which does not turn it,
  so `kor5_p2_5_pre_raise` holds the walk's `0x400` where a resume of
  `P2[5]` kept the record's `0xC00` (`facing` `.947` to `1`).
  A compass leg from a beat's seat lands on a literal as well: a beat that
  seats a flat and walks it on with `B7` / `C1 <flat> b0 b1` (ops `0x37` /
  `0x41`) moves it `rate * (b1 & 0x3F)` units (`0x80` / `0x40`) along the
  axes compass index `b0 & 7` names, whatever the speed divisor
  (`retail_compare::compass_leg_delta`). `koin3` `P2[5]` seats Noa (flat
  `75`) with `CC 4B 51 30 66 ..` on `(6208, 13120)` and walks her one tile
  west with `C1 4B 02 42`; the dance lesson runs over the suspended hall, so
  `koin3_disco_king_points_box` holds her on `(6080, 13120)`, where a fresh
  entry parks her off-map. Only a placement whose record head spawns it
  parked takes a leg's landing: one the entry stands on the map walks there
  on its own (`bylon` `P2[14]`, `geremi` `P2[1]`), and a seat would cut that
  walk short. A heading that is the bearing a beat's face-at
  leg (`CC <flat> 85|8E|8F lo hi <target>`) snaps onto between the two
  standing actors is seated too (`retail_compare::face_at_heading`; the walk
  kernel calls `FUN_80019B28` at `0x80037EB4`): the same beat turns the Disco
  King toward Noa and her toward him, `0x12E` and `0x92E` (`npcs` `.917` to
  `1`, `facing` `.938` to `1`, `image` `.696` to `.821`).
  A spawn under flags a probe has since lowered is the last of these. A
  capture made by loading a state inside a scene and clearing story flags
  there keeps every placement where its spawn section stood it under the
  flags as they were, since the spawn ran once at the scene entry. The
  scenario names those flags (`spawned_under_flags`), the corpus spawns the
  scene once with them raised and once as the save holds them, and a
  placement retail holds exactly on the first run's seat and off the
  second's is stood there (`retail_compare::spawn_history_seats`, the same
  `LEGAIA_SEAT_PLACEMENTS`). `bylon_mist_gala_goes_ahead` and
  `bylon_mist_noa_vahn` were made from `bylon_field_door_hop` with `0x2A2` /
  `0x2A6` / `0x2A7` lowered: flat `65` (`P1[30]`) stands on `(15232, 13376)`,
  the `23 76 68` / `41 06 01` arm its record takes with `0x2A7` up, and a
  load with the flag down leaves it on its MAN seat `(14784, 12864)` (`npcs`
  `.975` to `1` on both).
  An entry run under a flag it lowered itself is its sibling. The seed's card
  load replays the scene's entry on the flags the state holds, after the
  entry retail ran had already changed them, so an entry that tests a flag
  and clears it takes the other arm. The scenario names those flags
  (`entered_under_flags`) and the seed's save raises them
  (`RetailObs::seed_save`). `doman`'s `P1[0]` clears `0x57F`, then raises it
  again and clears `0x58C` while the cook's dream marker `0x58C` is up
  ([inn](../subsystems/inn.md#the-dream-hand-off)); `doman_inn_wake_hud`,
  saved after the dream returned, holds `0x57F` up and `0x58C` down, and the
  replay on those flags lowered `0x57F` (`flags` `.998` to `1`).
  A walk-on beat's draw flags are seated too: an object actor whose `+0x74`
  word carries the semi-transparency bit (field-VM `4C D6`) hands its flag
  byte to the image child (`retail_object_draw_flags`,
  `LEGAIA_SEAT_OBJECT_FLAGS`, `World::seed_object_draw_flags`).
  `chitei2_corridor_pillars_lit` stands inside the corridor `P2[0]` brackets,
  its pillars blending ABR 3 (`image` `.815` to `1.000`); its twin
  `chitei2_corridor_pillars_before` stands at the corridor's door, the pillars
  opaque.
  A placement's pitch and roll are seated the same way. The X / Z Euler
  angles `+0x24` / `+0x28` that `FUN_8001ADA4` composes with the heading are
  tweened by the placement's own motion stream (ops `0x15` / `0x16`) and by
  the field VM (`4C 43` / `4C 44`), on clocks that run through the scene's
  text boxes, which the replay pages at its own pace. The seed reads both
  words (`retail_object_tilts`), takes a word that a live ramp-pool slot
  drives back the display lag on the slot's own lerp, and the image child
  stands every placement on them over both writers' copies (`LEGAIA_SEAT_TILTS`,
  `World::seed_placement_tilt`). The party in `juui1` sways on looping
  streams that the gate meets out of phase: the replay drew Vahn rolled
  `-137` and Noa `-251` where retail held them upright, and Gala upright where
  retail's `16 00 00 3C 00` had just begun his `-20` to `0` ramp. With the
  angles seated, `juui1_vortex_tunnel` goes from `image` `.958` to `1.000`
  and `juui1_vortex_entry` from `.970` to `.981`.
  The field menu lock is the same kind of history. A record raises it with
  `2E 1B` into the scratchpad story word `_DAT_1F800394` (`0x0800_0000`),
  which the save does not hold, and the field party HUD `FUN_801D0D38` bails
  while it is up (`0x801D0D98..0x801D0DAC`). `town0e` `P2[5]`, the ending's
  epilogue, raises it at `+0x18` and never lowers it, so
  `town0e_epilogue_vahn_alone`, taken after the record retired, shows no
  readout where a card load past it does. The seed raises the bit when the
  state's word holds it (`RetailObs::menu_lock`, the image child's
  `LEGAIA_SEAT_MENU_LOCK`; `image` `.965` to `1.000`). A state whose word
  lacks it, `keikoku_chest_open` among them, keeps the engine's own HUD.
  A cutscene the scene's system loop spawned is history of the same kind.
  `town0e` `P1[0]` starts the ending's epilogue from its per-frame body:
  `75 F1 07 00` (test the one-shot latch `0x5F1`), `55 F1`, `44 2E`
  (spawn `P2[5]`) and the `21` that ends the pass, at `+0xA1..+0xA9`. The
  record holds the player (`+0x10 & 0x80000`), and the system tick
  `FUN_801DA51C` opens no new pass while it does (`0x801DA794..0x801DA7AC`),
  so retail's system context stands on `+0xAA` for the whole epilogue with
  its loop body never run. A card load over the latched `0x5F1` jumped
  straight into that body and ran it once: its face-at `CC 1E 85 00 00 F8`
  turned flat `30` to `0x87E`, and its ambient-tree arms raised
  `0x6A9..0x6AC`. When retail's system PC sits straight after such an arm
  (`5x <lo> 44 <record> 21`, `retail_compare_script::system_spawn_arm`)
  and the record it spawns is the gate's, the arm's latch is held back with
  the record's own ([`seed_latches`](#the-seeding-model)), so the seed's
  system script spawns the record and parks where retail's does (`facing`
  `.958`..`.992` to `1` and `flags` `.997` to `1` on four epilogue
  captures). A run latch the state does not hold is dropped from that list:
  the straight-line walk passes sets on arms the record jumped over
  (`P2[5]` reaches `+0x8B` past `55 F5` at `+0x89`, the target of the
  Triangle test `42 01 0B` at `+0x81`, by `26 04 00` at `+0x86`).
- **Timing.** Retail's frame is one instant; the engine's is a fixed tick
  after entry. Two kinds of script history are held through the headless
  warm-up instead of being run as game time: the field VM's script-counter
  table (`0x801C6460`, `hold_slot_table`) and, on field and overworld
  states, the BIOS `rand()` seed `0x80009010` (`hold_rand_seed`), so every
  warm-up tick draws the value retail's next draw would. `map03`'s cart
  clock (`P1[0]` `+0x248`) rolls `rand() & 0xFF` against `1` every frame
  once its counter holds `240`, and `minigame_fishing_pcsx` is captured
  with the counter there: a warm-up on a free-running stream rolled it,
  spawned `P2[18]` and flew the cart back (`0x5A3`, `0x467` up, `0x466`
  down) where retail had not rolled yet. The image child holds the counter
  table the same way: the seed hands it over as `LEGAIA_SEAT_SLOT_TABLE`
  (`field_seeds::slot_table_env`), and the window writes it back before
  every tick up to its capture, so a timer the frame's scripts count towards
  stands where retail's stood on both halves of the score. Ambient animation and water CLUT-walk phases cannot be
  phase-aligned. The one phase the channel does align is the field
  party HUD's idle countdown (`_DAT_801F348C`, `FUN_801D0D38`): the settle
  window outlasts the `0x28`-frame near idle, while a card-load state is
  typically caught two or three frames into it, so an unaligned stationary
  seat draws a readout retail's frame is still most of a second short of.
  The countdown is read off the state and handed to the child as
  `LEGAIA_HUD_COUNTDOWN`; the window rearms the HUD until the countdown lands
  on that value at the capture tick
  (`world_map_panel_host::hud_phase_hold`). A state whose countdown has
  expired (`0`) scores the readout on both sides. The overworld runs the same
  HUD on its far idle (`0xA0` frames), longer than the run before the capture,
  so there the running countdown is also clamped to what it may still hold
  (`hud_countdown_cap`); without the clamp no overworld capture drew the
  readout retail's frame shows.

  The palette the mode-3 CLUT-cell cyclers write is aligned too. A cycler
  is a move-VM part (`FUN_80021DF4`, render mode `+0x5A = 3`) whose
  `FUN_80019D50` rewrite of its captured rect reads only its adds
  `+0x90/92/94`, its mode `+0x9E` and its white amount `+0x68`
  ([field-ambient-fx](../subsystems/field-ambient-fx.md)); the state's live
  parts are read off the actor lists (`retail_cell_fx`) and handed to the
  child as `LEGAIA_SEAT_CLUT_FX`, which writes them over the matching rects'
  own values (`AmbientFxState::cell_fx_seed`). The parts' move programs
  still run - only the written cell is the captured one. `jouine`'s flesh
  walls hue-cycle through green, and `cort_evolved_pre_battle` had scored
  its walls by the luck of the phase.

  A battle state hands the child its cyclers the same way, and the battle
  VRAM pass writes a seed over the matching rect of a part the engine runs
  (`World::apply_battle_vram_moves`), never ahead of one: a seed written
  before the part's first armed tick would be re-captured as its source.
  The evolved-Cort arena's flesh palette is one (record `0x80078760` on
  CLUT `(32, 479)`, seated by PROT 0968's hand-back); unseeded, the
  replay's phase drew the flesh near black where the capture's is dark
  red.

  Those adds are the newest frame's, or the next one's where the move
  program re-keys them after the upload, and a strobe record re-keys them
  every frame or two. The frame on screen is two frames older and its own
  uploads are gone, so the seed derives its phase from the part itself
  (`cell_fx_displayed_phase`). The part tick runs in a fixed order - drain
  the wait `+0x54` by `frame step * 8`, integrate `(velocity * frame step * 8) >> 6`
  into each add, upload, and only then enter the move VM, while the wait has
  drained below zero - so the state carries enough to walk back two ticks:

  - **Ticks since the last run.** A program parked on a `WAIT_SET v` holds
    `v << 3` on the tick it ran and `frame step * 8` less on each tick after
    (`cell_fx_idle_ticks`), and a run ending on `WAIT_SET v` follows the one
    before by `(v << 3) / (frame step * 8) + 1` ticks.
  - **A program that sat out the lag.** No op ran inside it, so each add
    moved by its velocity alone (`cell_fx_displayed`): the RAM's less two
    integrations. The white amount `+0x68` steps back by its own rate unless
    it sits on its `0x100` clamp.
  - **Runs inside the lag.** A loop body of the cycler ops alone - `0x2B`
    absolute adds, `0x2D` add, `0x2E` velocities, `0x09` waits, inside a
    never-retiring `0x18` / `0x1A` loop - is undone run by run
    (`cycler_displayed_adds`): an add subtracted, a velocity or an absolute
    set restored from the program's previous op of the kind (a set only on a
    channel no velocity moves), each tick's integration undone with the
    velocity in force on it. Two extension ops are read too
    (`cycler_displayed_adds_flagged`): `0x2F 0x1E`, which adds to one of the
    program's own later operands, is undone on a copy of the program words, so
    a set restores the operand its last run read; and `0x2F 0x13` / `0x14`,
    the system-flag branches, are a no-op when the state's flag
    (`0x80085758`, `FUN_8003CE64`) falls through.
    `koin3`'s laser cell `(32, 507, 48, 1)` runs `2F 1E 1 0x60, 2B h 0 0,
    09 1, 2B 0 0 -256, 09 1, 2F 13 0x4F3 -6`: the hue steps `0x60` a pass
    and the cell goes black between. The RAM and the older buffer both hold
    a black tick, while the frame on screen is lit at the hue one step below
    the record's.

  A cycler that follows another is read off its leader (`slot_cell_displayed`).
  The leader saves its adds into an actor slot on every run (`2F 27 slot`,
  `0x801D42A8`), and a follower's loop loads them back with its own S and V
  scales (`2F 28 slot sy sz`, `0x801D42D8`), an optional `2D` and a `09 0`
  wait. The follower copies the leader's run of its own pass when it ticks
  after the leader, the run before when it ticks ahead of it. `koin3`'s hall
  walls `(128, 508)` carry a quarter of the leader `(16, 507)`'s strobe: V `-13`
  in the RAM of `koin3_disco_king_points_box`, `-50` on its screen.

  A cycler neither rule reads (any other `0x2F` op, a branch its flag takes,
  a counted loop) falls
  back on the nearest record left: the cells as the frame **after** the
  displayed one uploaded them (`retail_older_buffer_cell_rects`, in the
  `LEGAIA_SEAT_VRAM_RECTS` file, written after the engine's cycler output).
  `FUN_80019D50` builds each repacked row as a `[x, y, w, h]` block at the
  packet cursor `*(0x1F8003A0)` (`0x80019DA0..0x80019DD4`) and `LoadImage`s
  it from there (`0x8001A004..0x8001A030`), so each of the two frames a state
  holds keeps its uploads in its own packet buffer (`DAT_8007B728[gp+0x434]`
  for the newest, which VRAM matches, the other for the one before). It is
  one frame off by construction. `LEGAIA_RC_CELL_PHASE=off` seeds the RAM's
  adds and that record for every cycler, the comparison arm.

  No single buffer is right for every cycler, and the derivation is why.
  `koin1`'s spotlight cones (`casino_ticket_counter*`, cell `(16, 507)`) ride
  a triangle wave two ticks a side
  ([field-ambient-fx](../subsystems/field-ambient-fx.md#the-clut-cell-hsv-cycler-the-pulsating-flesh)):
  the newest upload is `v = -12`, the older buffer's `-18`, and the displayed
  framebuffer, two ticks back, is back at `-12` - the walk undoes tick `N`
  (`+6`), the `+2` velocity run, and tick `N - 1` (`-6`). Seeding VRAM's
  newest cells for every cycler lifted the casino but dropped
  `minigame_dance_pcsx` (`0.834` to `0.814`), whose strobes and fades are on
  other phases. Derived per cycler, the casino reads `0.991` / `0.992` to
  `0.997` / `0.996`, the dance hall `0.847`, `baka_fighter_entry_pretransition`
  `0.975` to `0.988` (its hue rows sit out long waits), and the retail
  `rugi_field_card_boot` `0.992` to `0.995`; no field state with a cycler
  drops. The casino, dance and Baka states run on a patched disc, so they
  confirm the harness rule and nothing in the engine.

  `minigame_dance_pcsx` measures all three. Its newest buffer holds the fade
  push at grey `170`, the older one at `141` with the cycler rows right
  behind it, and the displayed framebuffer reads `28` greys (one `3`-vsync
  step of the fade) brighter than the other framebuffer, which the older
  buffer's ordering table draws: the push on screen is `113`. The newest
  frame's cells are black at the spotlight cones' CLUT `(32, 507)` where the
  older frame's are lit. Of its 21 cyclers, 13 reproduce the newest upload
  from the RAM's adds through the engine's kernel; the other eight reproduce
  neither buffer's from them - a re-key after the upload, or a kernel
  difference this measurement does not separate.

  So is the fog pool. Where its sheets have drifted to and how old they
  are is the `rand()` stream's history since the entry, which no seed
  replays; the image child installs the state's own live records (pool
  `_DAT_8007B7E0`, `retail_fog`, `LEGAIA_SEAT_FOG`) on the frame it
  captures (`FogPool::install_snapshot`), and the frame's render step ages,
  drifts and draws them as retail's did. The tick has stepped the engine's
  own pool by then, so the frame's fog draw installs the records and re-runs
  that step over them (`BootSession::seat_field_fog`). With the records installed, the
  overworld mist of `field_walled_collision_pin` matches retail's frame to
  within the metric's noise - the sheet renderer is exact, and the spread
  was only where the pool had put its sheets. The headless seed keeps its
  own pool: its spawns draw the stream the battle half aligns on.

  Both are taken back to the displayed table. The child's step draws each record
  from where it stood before the step, so `retail_fog` rewinds age and drift by
  exactly the passes between the state's pool and the frame on screen: the table
  still in the state's RAM sits one pass behind the pool on a PCSX-Redux state
  and two on a Mednafen one (`FOG_TABLE_PASSES`; rolled back that far, the
  integer fog kernel reproduces that table's packets corner for corner and no
  other roll-back comes close, `fog_table_passes_capture_disc`), and the frame on
  screen is the table before it. The seat had rewound three passes on both,
  one too many on a PCSX-Redux state saved ahead of its frame's walk. A state
  saved after the walk holds a pass more: the pacer `FUN_80016B6C` puts the
  display on the page the previous `DrawOTag` drew and then draws the frame's
  table into the other (`PutDispEnv` at `0x80017230`, `DrawOTag` at
  `0x80017288`), so the screen is the table two frame ends back whenever the
  save fell, and the table the CPU is building (scratchpad `0x1F8003F4`,
  `retail_frame_table`) says which case it is: holding fog sheets, the walk
  has run and the screen stands three passes back; holding none, two
  (`retail_fog_displayed`). `nilboa2_field_door_hop` is the first kind - its
  RAM holds both tables, the pool rolled back one and two passes, its back
  page rasterises the second and its displayed page is the pool three back -
  and reads `.999` (from `.997`); `concnow_field_door_hop` reads `1.000`.
  A sheet the newest table draws over a primitive the screen does not is
  this lag, not a draw-order law: `nilboa2`'s sheet over the cliff triangle
  stands one pass newer than the displayed page. And a sheet stands against the camera's eased vertical offset
  `_DAT_8007BCAC` (`FUN_8003F3FC` at `0x8003F448`), a clock of the footing the
  player walked, which the child seats beside them (`LEGAIA_SEAT_FOG_OFFSET`).
  `concnow_field_door_hop`'s word reads `163` to the engine's `233`: every sheet
  stood about `70` units high, and seated the frame reads `.996` from `.887`.

  The ambient tree's draw-kind-4 sprite-arm sheets are the same case: an
  emitter re-seats itself at a random point and yaw before each spawn
  (`garmel`'s cave mist, [field-ambient-fx](../subsystems/field-ambient-fx.md#a-spawned-sheet-drifts-along-its-spawners-yaw)),
  so the population matches retail's and the placement never does. The
  image child takes the state's live sheets (`retail_sprite_arms`: part tick
  `FUN_80021DF4`, `+0x56 == 4`, the sprite-arm bit `+0x9E & 0x4000`, keyed by their stager
  record `+0x48` less the bundle base `_DAT_8007B8D0`) as
  `LEGAIA_SEAT_SPRITE_ARMS` and seats the engine's sheets of the same
  record on them on the capture frame (`World::install_sprite_arm_snapshot`):
  position, rotation banks, render scale, far colour and depth-cue level,
  and for a keyframe-pose node (`+0x5A == 6`, `map01`'s ridge bank) the
  packed clip entries of its `+0x4C` block, seated as both keyframes of every
  part so the mode-6 tail packs them back unchanged. An emitter that picks
  each sheet's record at random can leave the engine holding none of a record
  retail holds: `kor`'s steam emitter (stager record `0xEEC`) re-seats every
  96 frames and spawns one of eight sheet records, and the state's two drawn
  sheets (`0x12F4`, `0x124E`) were often not live in the child. A record with
  no live sheet is spawned fresh from its stager record and its first slice
  run (`World::spawn_sprite_arm_sheet`), then seated like the others;
  `kor_field_route_walk` reads `.909` (`.862` before), the band of steam
  across the stair rail drawn where retail's frame has it, and the two other
  Sol Tower stair walks `kor3_field_route_walk` / `kor4_field_route_walk`
  `.988` / `.984` (`.954` / `.953`).

  The seat is the displayed frame's, not the RAM's: the state's RAM stands the
  display lag past the frame on screen (`display_lag_vsyncs`, two passes), so
  each sheet's position is taken back along its heading and speed, its
  depth-cue level `+0x78` along its rate `+0x90` (the part tick's motion block
  moves a sheet's level as it moves a ring's, `FUN_80021DF4`
  `0x80022B4C..0x80022B7C`), and a
  keyframe-pose node's packed entries are re-blended from the block's keyframe
  records at the cursor `+0x22` less `+0xD0` a vsync
  (`displayed_pose_entries`; at no lag the re-blend reproduces the block's own
  entries on every pose node of `map01_tree_revival_cutscene`).
  `garmel`'s cave mist fades in at `-26` a vsync: the RAM's level `3939` packs
  colour `4`, and the frame on screen, six vsyncs back at `4095`, draws `0`.
  Seated on the RAM's level, each dithered additive sheet lit the high
  dither cells a step brighter than retail's frame (`garmel_zeto_appears_taunt`
  exact `.866` to `.942`), and the revival's puff sheets over `map01`'s ridge
  stood a pass bright (`map01_tree_revival_cutscene` `.755` to `.914`).

  The other draw-kind-4 parts (no sprite-arm bit) are the default arm's
  rings, walls and crowns. They take the same seat by placement, and also
  their growing channels - the radii `+0xB4` / `+0xB6`, the heights `+0xB8` /
  `+0xBA` and the length `+0xC8` - and their level `+0x78`, each taken back
  the lag along its own rate (`+0xC0..+0xCA`, `+0x90`). Their render scale
  `+0x72` is taken back on its rate `+0x92` the same way
  (`displayed_part_scale`): `juui1_vortex_exit_flash`'s two flash discs grow
  `11` a vsync, `594` in the RAM and `528` on the frame six vsyncs back, and
  seated on the RAM's they drew a tenth wider than retail's (`.981` to
  `1.000`). Their spawns fall on
  the frame clock, and retail's step on a busy frame is not the child's
  steady one: `map01`'s Genesis Tree revival grows a ring of `32` columns
  round each of four points every `81` vsyncs at a steady step, and retail's
  spacing reads `84` to `104` vsyncs, so the ring through the camera stood
  two passes past retail's while the far ones lagged it. Seated, the ring
  bands lie on retail's packets (`.789` to `.835`, and `.926` with the
  ridge's puff sheets taken back too). The engine's own colour word stays.
  `vozz_ozma_hatching_crawl`'s sparkles round Ozma's egg are `rand()` history
  like the mist, and the two the engine had put beside Gala leave the frame;
  `garmel_zeto_appears_rising`'s light bars stand where retail's do, where a
  level seated from RAM without the take-back lit the floor ring brighter
  than the frame shows. A harness seat.

  A state that holds no sheet says so too (`LEGAIA_SEAT_SPRITE_ARMS=none` on
  every field and overworld state), and the install retires every sheet the
  child holds. The child ran the scene from its entry, so an emitter that
  fires on a script clock has spawned on the way: `bubu2`'s entry loop adds
  `2` to slot `1` a frame and, past `30`, subtracts `80` and drops stager
  record `2` at the player (`4C CB 01 02 00`, `4E 00 60 1E ..`, `4C CC 01 50 00`,
  `B4 F8 30 01`), two breath-puff sheets (record `8`) that live about `60`
  vsyncs. `bubu2_field_door_hop` holds slot `1` at `20` and no part at all, and
  the child drew a pale disc in front of Vahn (`.998` to `1.000`).

  A mesh-bearing ambient part that turns is a clock of the same kind. The
  part tick adds its bank rates `+0x80..+0x84` to the render banks every
  pass, so the angle it stands at is time since the scene entry. `noaru`'s
  ice-floor bowl (stager record 40, rate `-8`, `-1` a vsync about Y) reads
  `+0x26 = -241` in `noaru_field_card_walk`, where the image child's own
  settle had turned it half as far, and the floor's texture swung round the
  focus under the pillars (`image` `.629`). Every live part with a non-zero
  rate outside render modes `3` / `5` and the sprite-arm sheets
  (`retail_turning_parts`) goes to the child as `LEGAIA_SEAT_TURNING_PARTS`
  with its banks taken back the display lag (the battle half's
  `displayed_part_halfword`), and its banks are written over the engine's
  part of the same record on the capture frame
  (`World::seat_ambient_part_banks`). The program and its rates stay the
  engine's. Its texture page and CLUT rows are byte-identical to retail's,
  and the rest was the bowl's six screen-sized `POLY_FT4`s (corners up to
  `216` px off screen), whose corners are where the GTE's saturated `IR` and
  `SZ` put them, not a pinhole projection
  ([renderer](../subsystems/renderer.md#the-gtes-register-limits)). With the
  limits applied under PSX mode `noaru_field_card_walk` reads `.907`
  (`.822` before).

  So is the text balloon (`4C E1`, and the place-name banner the MAN
  loader seats through the same handler `FUN_801DA7F0`). A capture under
  two seconds after a door still shows the banner; a card load never raises
  it (the loader's flag `2` is already clear in the save), so the image
  child of `kor3_field_route_walk` drew no `Sol Broadway`. The corpus reads
  the balloon the displayed frame drew (`retail_balloon`): the live node's
  timer `+0x54` taken back three handler increments (the two passes and the
  displayed pass's own: the handler draws with the timer before it adds the
  frame step), or, when the newest balloon was still in its one-pass startup
  there, the predecessor its first pass killed. The owner has unlinked that
  node by the capture, so it is found by its handler word in the actor pool,
  and taken only when exactly one killed node of the same script bank has a
  timer short of its total: `kor4_field_route_walk` holds `Elevator 7F` at
  `5` and shows the killed `Sol Dayschool` at `75`. It goes to the child as
  `LEGAIA_SEAT_BALLOON` (`none` for a frame that drew none) and replaces the
  field's balloon on the capture frame, measured on the spot as the spawner
  measures before the first draw (a seated balloon is unmeasured, and an
  unmeasured one draws its window without its line). The window is widget
  record `3`, the class-0 marble frame, not the dialog box's gradient
  ([place-names](../formats/place-names.md)). With the line and the frame
  `kor3_field_route_walk` reads `.988` and `kor4_field_route_walk` `.984`.

  The Incense wear-off notice goes the same way: a field state whose armed
  entry context `_DAT_8007B450` is the field overlay's notice record
  `0x801F2278` hands the child `LEGAIA_SEAT_INCENSE_NOTICE=1`, which raises
  the notice at seeding (the walk tick that raised it ran before the
  capture). Its window is style `3`, the class-0 frame too.

  The mode-4 VRAM scrollers get the same treatment: their rotation count
  is time since the entry, so the state's live scroller rects (`+0x5A = 4`,
  rect `+0xD0..+0xD6`, `retail_scroll_rects`) go to the child with the
  texels retail's VRAM holds there, through a `LEGAIA_SEAT_VRAM_RECTS` file,
  and are written over the engine's after every field VRAM pass
  (`AmbientFxState::vram_rect_seed`). `korout`'s cloud sea under
  `sol_to_karisto_worldmap` is one. The rects are taken back by the
  display lag first: a scroller whose countdown `+0xC6` drains `step` a
  tick and reloads to its period `+0xC4` fires every `period / step + 1`
  ticks, so the rotations it fired over the last two game frames are
  undone (`scroll_fires_within`, `unrotate_rect`). `jouine`'s two flesh
  columns, period `2` on a step-`3` frame, fire every tick.

  A flipbook's target goes the same way (`retail_flipbook_rects`): a part
  idling in a loop of `MoveImage` copies (op `0x40`) and waits alone. Which strip
  frame the target holds is time since the entry. The displayed frame sampled
  the last copy its own pass made, two ticks before the RAM's, and that copy's
  source still stands in VRAM. `koin3` turns six frames onto `(704, 256)`, one a
  pass.

  A program that switched its rates inside those two frames rolled the
  frame before the switch at the old ones. The dance hall's top drum,
  the scroller on `(640, 0, 8, 256)`, alternates `dy 2` and `dy 0` two
  ticks each (op `0x1E` then a `09 4` wait, `32` units at `24` a tick),
  and the scroll rolls on the tick its op runs. A state taken on the tick
  of the switch (the wait `+0x54` still at its set value) has one lag
  tick at the new rates and one at the other pair of the program's two
  (`scroll_ticks_before_set`, `scroll_previous_rates`). Taken back at the
  current rates for both, the drum stood a roll off on four of the five
  retail dance states: `minigame_dance_retail_ready` reads `.991` where
  it read `.981`, `_judged` `.988` where `.971`, `_go_in` `.993` where
  `.992`. No other state in the library carries such a program on such a
  tick.

  So are the VDF vertex-morph envelopes field actors run off op `0x4B`
  ([field-ambient-fx](../subsystems/field-ambient-fx.md#the-vdf-vertex-morph-chain)).
  Where an envelope stands is time since the arm: `town01`'s shoreline
  objects (`P0[7]` and its siblings, `4B 03 ..`) run a tide whose lanes carry
  the sea up the beach and back, and `town01_tetsu_topic_prompt` caught it
  out, with sand where the engine's settle window had the surf in. Every
  field-actor-ticked node with its envelope up (`+0x10 & 0x1000`) and armed
  lanes (`+0x6C`) goes to the child as `LEGAIA_SEAT_MORPHS` - lane weights
  `+0xA0 + i*2`, done mask `+0x7C`, control word `+0x62` (`retail_morphs`) -
  and is written over the matching morph the engine armed itself on the frame
  it captures (`World::seed_field_morph`, matched by flat index). The weights
  are the displayed frame's, not the RAM's: each lane runs its own ramp back
  over the two-frame lag (`rewind_morph_weights` - the `+0xB8` up-velocity
  while it has not peaked, the `+0xC8` down-velocity while it drains, times
  the frame step). `jouine`'s flesh wall (`cort_evolved_pre_battle`) rises
  `51` / `81` per vsync, and seeded on the RAM's weights it was drawn six
  vsyncs more swollen than the frame on the TV.

  So are the ambient walkers - every placement the facing channel counts as
  `ambient` ([below](#the-facing-channel)). Where a wanderer stands and which
  way it faces is its `rand()` picks since the entry, so the state's seat
  (heading `+0x26`, `retail_walkers`) goes to the child as
  `LEGAIA_SEAT_WALKERS` and stands the walker there on the frame it
  captures, motion channel included (`World::seed_ambient_walker`). The seat
  is the displayed frame's, two game frames older than `+0x14` / `+0x18`:
  the tick iterator `FUN_8002519C` copies `+0x14` to `+0x1C` and `+0x18` to
  `+0x20` before each node's tick (`0x800251D4..0x800251F0`), so the pair is
  where the walker stood when the RAM's tick began, and the seat steps back
  twice by that one tick's move (`walker_displayed_seat`; a still walker
  keeps its place). `rikuroa_pre_caruban`'s Caruban walks `+32` Z a tick:
  seated at the RAM's `9792` it drew about eight pixels right of retail's
  frame, which shows `9728`. Any other placement the RAM catches mid-move
  (`+0x14` / `+0x18` off `+0x1C` / `+0x20`, whatever moved it) takes the
  same step back in the image child, through `LEGAIA_SEAT_PLACEMENTS`
  behind the scripted seats (`retail_displayed_movers`):
  `credits_edstati3_fullscreen_pcsx`'s departing train moves `-8` X a
  frame, and on the RAM's seats it drew a pixel left of the capture
  (`.983` to `1.000`; `juui1_vortex_entry` `.984` to `1.000`). A player a
  script is carrying takes the step too (`retail_carried_player_seat`,
  `LEGAIA_SEAT_CARRIED_PLAYER`, `World::seed_carried_player_seat`): its
  node is engaged (`+0x10 & 0x80000`) and off its pre-tick pair, where a pad
  walk's player is free and has the rewind of its own.
  `rugi_p2_72_flyin_crossing` flies Vahn `32` a frame through the slab his
  raised `+0x42` clips him on; the RAM stands him `64` past its edge, whole,
  and the frame on screen has him on the edge with only his head through
  (`.977` to `.999`). The headless seed stands the
  same walkers - engaged ones too - at the resume tick, before a talk is
  engaged, because the talk snap turns a placement to the bearing from its
  own seat: `town01_npc16_dialogue_first_page`'s `P1[16]` had wandered off
  its `4C 51` tile before the press.

  So is the player's own. A seat stands the player idle, and a capture the pad
  was running holds the run clip mid-stride: `+0x5C = 3`, with the cursor
  wherever the walk left it. The player's node ticks through its own handler,
  so the object-clip list below does not name it. Its party-bank clip word and
  cursor (`retail_player_clip`, taken back the display lag, the `+0x10` bit
  `0x01000000` naming the bank) go to the child as `LEGAIA_SEAT_PLAYER_CLIP` and
  stand the body there on the capture frame (`World::seed_player_clip`):
  `dohaty_field_card_walk` `.994` to `1.000`, `jou_field_card_walk` `.993` to
  `.998`, `kor4_field_route_walk` `.984` to `.994`.

  So are the placed objects' clips. Which frame of a door's swing is up is
  touch history: `door_warp_rim_elm_to_mei_house` and `mei_house_door_pcsx`
  stand in a doorway the player has just pushed open, and a seat that
  stands the player there never touched the door. Every field-actor-ticked
  node with a clip bound gives its record `+0x50`, clip `+0x5C`, cursor
  `+0x68`, control word `+0x62` and step `+0x6A` (`retail_object_clips`,
  `LEGAIA_SEAT_OBJECT_CLIPS`), written over the matching prop's own on the
  frame the child captures (`World::seed_object_prop_clip`). A prop the
  engine holds on another clip is left alone, so the seed never re-binds
  what the engine's own spawn or script chose. A placement's actor takes the
  same word on the per-slot cursor its record's `A2 <id> <clip>` bound (the
  channel whose script id is the record), under the same rule, and every
  cursor is the displayed frame's: the RAM's taken back by the display lag's
  game frames (`rewind_clip_cursor`), wrapping a loop and clamping a
  one-shot. A game frame moves a cursor by the clip's step **times the
  frame step**: the anim tick `FUN_800204F8` multiplies its step by
  `DAT_1F800393` before adding it (`mult a0,v0` at `0x80020660` /
  `0x80020680`), so the lag is `clip step * frame step * 2`
  (`clip_display_lag_units`). `nivora_cutscene_delilas_intro` is the case:
  Noa loops clip `45` while her line is up, from the scene bank's record
  `44` (byte-identical to the clip retail's `+0x4C` points at, so the bank
  is not what parted the frames), and the state holds cursor `48` on a
  step-`2` frame. The clip carries the blend gate with divisor `4`, a step
  of `4`, so the displayed cursor is `48 - 4 * 2 * 2 = 32`, where her arms
  hang; taken back by the step alone (`40`) they were half raised and the
  frame read `0.973`, at `32` it reads `0.995`.

  A one-shot parked on the limit it clamps to (`frames * 16 - 1`, or `0`
  reversed) with the end latch `0x100` up is not taken back. The tick
  clears the latch and raises it again on every pass that finds the cursor
  there, so nothing in the state says how long ago the swing ended, and a
  one-shot spends every tick after its swing on that limit.
  `mei_house_door_pcsx`'s door (`town01` record 1, clip 1, `479` of a
  30-frame clip) shows the end pose's leaf; rewound it drew the leaf
  four frames short.

  So is an ending vignette's photo panel. The vignette record grabs the
  drawn frame into `(512, 0)` (`43 12`) and shows it through the image
  panel (`43 13`, shrunk to a corner by `43 14`), and a capture is usually
  parked in the credits record that runs after it - `ending_panel_corner`
  holds record 13 - so the seed, which resumes the running record, never
  spawns the panel. The state's live panel widget (`retail_panel`, handler
  `FUN_801F849C`) goes to the child as `LEGAIA_SEAT_PANEL`, installed on the
  frame it captures, and the texels it samples ride the
  `LEGAIA_SEAT_VRAM_RECTS` file beside the scroller rects. Its tween is
  seated as the display drew it, two game frames back: the clock `+0x9C`
  gains the frame step each frame and the five channels are linear
  (`FUN_801DE4C8` mode `1`, `0x801F84EC..0x801F8650`), so the lag comes off
  the clock, and a clock it takes past `0` stands on the start rect
  (`rewind_panel`). A PCSX-Redux film of `edson` `P2[0]`'s shrink
  (`43 14 A4 00 70 00 00 07 40 00`, step `3`) puts the displayed left edge
  on the RAM clock less `6` at every frame; `credits_edson_fullscreen_pcsx`
  holds clock `6` under a display that still shows the whole grab, and
  seated on the RAM's clock the panel drew `15` px in (`image` `.606` to
  `1.000`). The second
  page's rect runs to the far edge its quad reaches, not the image's: the
  handler starts that quad at `u + 0x100 + 0xE` and ends it at
  `u + w0 + 0x10` (`0x801F8838..0x801F88B0`), sixteen texels past the
  `320`-wide grab, and the `43 12` split copies source `+0xF0` for `0x60`
  columns to cover them. A seed cut at the image's width left those texels
  unseeded and the panel's right edge drew whatever the engine held there.

  The ending crawl's lines, the credit names beside a vignette's panel, are
  the sprite widget `FUN_801F7A9C` (`43 10`), and a state holding one hands
  the child every live widget's fields (`retail_sprite_seats`,
  `LEGAIA_SEAT_SPRITES`): position `+0x14 / +0x16`, tween start
  `+0x3C / +0x3E`, clock `+0x9C`, colours. Each line stands on the
  displayed frame as the rest of the scene does: a tween in flight takes its
  clock back the display lag and the engine's widget re-derives its place
  from it (`displayed_sprite_seats`). `credits_edlast_casting_pcsx`'s
  `Casting` line holds `+0x16 = 100` at clock `432` of its `832`-frame climb
  from `208`, and its glyphs stand a row lower on the frame, at the climb's
  `428`. Where the two sides hold different counts of live widgets the
  child runs its own on by the record's RAM wait less its context's
  (`LEGAIA_SEAT_SPRITE_WAIT`).

  A `SPRT` samples texel `u + i` at pixel `x + i`, so the widget's quad
  ends on `u + w`, and a `256`-wide crawl line ends on texel `255` with that
  column drawn as its own quad (`screen_fx::frame`, `sprt_spans`). Drawn
  over `u + w - 1`, every name trailed its texels by a pixel right and down
  from the second column and row on, which a run-on of the crawl by two
  frames past the displayed one had hidden on `edlast`. The vignette panels'
  credit names (`credits_edson_panel_pcsx` `.971`, `credits_edstati3_panel_pcsx`
  `.988`, `credits_edteien_panel_pcsx` `.991`) read `1` with it.

  So is the scene's held op-`0x34` grade. It is the history of the record
  that ran it: `urudre1`'s entry script grades `(48, 48, 0)` or
  `(0, 16, 24)` on `0x146` / `0x22E` and spawns the dream opening `P2[0]`
  only while `0x3F5` is set, clearing it, and `P2[0]` grades
  `(0, 16, 24)` over it. A state taken after `P2[0]` ended reloads into the
  entry script's grade. The live tween `_DAT_8007B62C` names (`FUN_801DDC20`'s
  fields: `from` `+0xB8`, `to` `+0xBE`, delay `+0xC4`, hold `+0xC6`, clock
  `+0xC8`, duration `+0xD4`, blend `+0xD2`, kind `+0xD6`) goes to the child as
  `LEGAIA_SEAT_GRADE`, its clock taken back by the display lag, and stands on
  the capture frame where the engine's held target differs
  (`retail_scene_grade`, `World::seat_held_scene_grade`; `urudre1_house_free`
  image `.466` to `.994`). A grade the replay set itself is left on its own
  clock: seated over it, four states whose tween had just landed fell
  (`minigame_dance_pcsx` `.830` to `.786`).

  So are the attached lights' keyframe records. An op `34 1x` light
  (`FUN_801E4470`, [script-vm](../subsystems/script-vm.md#0x34-sub-1-is-an-attached-light))
  steps its keyframe script by the frame step once a drawn frame, so its
  phase is the wall time since the op `34 1x` / `34 2x` that (re)started it,
  and the replay pages its dialogue quicker than the player retail
  recorded: `dream`'s cutscene record restarts the light on flat `8` ahead
  of a box of text, and on the gate the engine's keyframe clock read `20`
  against `dream_noa_lights`' `42`. Each live light (`retail_attached_lights`:
  its parent's flat index, offset `+0x16`, extents `+0x3C` / `+0x3E`,
  colours `+0x74` / `+0x88`, blend `+0x5A`, the script `+0x94` points at, the
  cursor `+0x9E` and clock `+0x9C`, and the from-values `FUN_801E3E00` takes
  on a keyframe's first frame) goes to the child as `LEGAIA_SEAT_LIGHTS` and
  is stood on the engine's light of the same parent on the capture frame,
  re-interpolated the display lag back (`World::seat_attached_light`; a
  light the engine never spawned stays missing). `dream_noa_lights` `.830`
  to `1.000`, `dream_noa_name_dialog` `.736` to `.999`,
  `dream_noa_desperate_dialog` `.379` to `.999`. A harness seat.
  A take-back that lands on the keyframe's first frame, or on the snap the
  frame before it, stands the light on its from-values: that frame captured
  them and drew the light as it stood. `juui1_vortex_tunnel`'s glow over Noa
  fades from green `0x49` to nothing over `67` frames, clock `9` at step `3`,
  so the RAM's `0x43` is two passes past the frame on screen, which still
  draws `0x49`.

  So are the mesh-bearing ambient parts a `rand()` roll placed. `juui1`'s
  vortex shards (stager record `0x3D0`, mesh `6`, two a spawn) each take a
  random roll about the tunnel axis and a random colour word, so a child
  that ran the scene from its entry drew as many shards in other places and
  other hues. Every live part whose stager record names a scene mesh
  (`retail_mesh_parts`: `record[+0]` in `5..0x4000`) goes to the child as
  `LEGAIA_SEAT_MESH_PARTS`, position and banks taken back the display lag,
  and the engine's parts of the same record are seated on them record by
  record - position, banks, colour word and level, cloning a live part where
  retail holds more and retiring the surplus (`World::install_mesh_part_snapshot`).
  A record the engine already holds in retail's number and colour words is
  its program's own work and stays the engine's: `eddoman`'s rising record
  `0x3A0` stands two passes ahead in the RAM, and seated it cost
  `credits_eddoman_fullscreen_pcsx` `.003`. The six `juui1_vortex_*` rows read
  `.942` to `.979` (`.737` to `.821` before). A harness seat.
  A part seated inside the display lag is left out: the displayed frame
  had not drawn it. A record whose program runs straight into one `WAIT`
  and its `HALT` gives each part its age off the wait `+0x54` (`8` a vsync),
  and one that has run no longer than the lag stays out
  (`spawned_inside_lag`). `rugi` `P2[72]`'s fly-in seats a wind streak a
  frame (`WAIT 26`); the two newest in `rugi_p2_72_flyin_crossing` had run
  `4` and `8` vsyncs against a lag of `8`, and seated they drew two streaks
  across the floor that retail's frame does not show (`.866` to `.870`).

  So is the frame's clear colour, the draw environment's `r0 / g0 / b0`
  (`0x8007BF5D..5F`) that op `4C 13` writes and the MAN loader zeroes: the
  state's bytes go to the child as `LEGAIA_SEAT_CLEAR` and are written over
  the engine's on the frame it captures (`retail_clear_rgb`). It is system
  script history. `town01`'s entry loop sets cave brown inside its cliff box
  on any pass the player is free for, and the opening holds the player from
  the install pass on, so `rim_elm_zoom_intro`'s system context is still
  parked on its install-pass PC (`+0x9F`) and the frame clears black; the
  seed's settle window ran the loop before the resume, the engine cleared
  brown, and the semi-transparent sea (`(B + F) / 2`) blended into it.

  So is the overworld curvature table's build offset. Opening the map
  display rebuilds the table under the running frame's `OFY`, which lifts
  every bent overworld draw six rows until the next scene load
  ([renderer](../subsystems/renderer.md#the-overworld-curvature-table-fun_800271a8)),
  and that is pad history: `sebucus_overworld_resident`'s player had opened
  the map, its table's entry `0` reads `-6`, and a seat drawn from the
  fresh load sat six rows under retail's frame. The entry goes to the child
  as `LEGAIA_SEAT_CURVE_BIAS` (`retail_curve_bias`) and is written over
  the engine's offset on the frame it captures.

  So is the dialogue page mark, the two-frame "press" icon at a waiting
  box's rim (`FUN_8002B994` kind 1). Which frame is up is vsyncs since the
  box first waited, sixteen a frame; the state's frame index and timer
  (`0x801C6004` / `0x801C6014`), taken back by the two-frame display lag,
  go to the child as `LEGAIA_SEAT_PAGE_MARK` (`retail_page_mark`) and are
  seated on the frame it captures (`World::seat_page_mark_frame`).

  The hands' and pager triangles' bob is a timer of the same primitive
  (`0x801C6010 + kind*4`, vsyncs since the call arrived where it stands).
  A menu or battle state hands the child the four timers, taken back by the
  display lag, as `LEGAIA_SEAT_CURSOR_TIMERS` (`retail_cursor_timers`), and
  they are seated on the capture frame (`World::seat_pause_cursor_timers`):
  the pause screens' hands and the battle item and magic windows' hand. A
  field state takes them too, for the name entry's hands.

  The play counter `0x80084570` is a clock the drive does not replay either:
  the root window's play time is that word over `60`, and the list kernel's
  page triangles draw while `word & 0x18` is non-zero (`0x80032FC0`). A menu
  or battle state hands the child the word taken back by the display lag as
  `LEGAIA_SEAT_PLAY_CLOCK` (`retail_play_counter`), seated on the capture
  frame (`World::seat_play_clock`).

  The `cort_evolved_pre_battle` walls that still read differently are not
  a scroller's: they sample texture page `(512, 0)` through CLUT
  `(16, 502)` (the state's display list), outside both `jouine` scroller
  rects (`x = 576`), and that CLUT cell has no live cycler on either side.

`--flags-first` is a diagnostic arm for the headless side: hydrate, enter
through `enter_scene_live` directly (no resume landing, no saved seat),
hydrate again. Comparing its report with the default isolates what the
landing itself contributes.

### Both halves run retail-faithful

The image child is `play-window --retail`, whose session switches end in
`WorldToggles::pin_retail` (`SessionSwitches::apply`). The headless seeds
(`run_engine_battle`, the field and menu `run_engine_with`, and the sessions
that only land the save to read the scene's arms or region table) put their
world on the same pin (`retail_compare::pin_seed_retail`) before the save is
landed. Left on the engine defaults, a seed would keep the port's tweaks and
guards on - the shiny roll's battle-entry `rand()` draw, the HP-readout and
hop-landing guards, the Fortress encounter fix, the entry pulse and the flash
slew - and on a retail state the two halves would replay different fights off
one stream: the scored channels from one realisation and the frame from
another. A resident patch keeps what its build implies
([above](#the-ratchet)): the shiny-Seru build's entry draw.

## Mid-script states

A field capture taken while a spawned record runs holds that record's
context on the SCUS actor lists (`_DAT_8007C34C..`, linked through
`+0x00`): the field actor tick `FUN_8003BC08` at `+0x0C`, the engaged bit
`+0x10 & 0x100`, the script base `+0x90` (the record's script start) and
the PC `+0x9E` that the runner `FUN_80039B7C` reads, the flat MAN record
index `+0x50` (`FUN_8003BDE0` stores `N0 + N1 + i`) and the op-`0x4A` wait
accumulator `+0x54`. The cutscene camera mover (tick `FUN_801DC0BC`) on the
same lists gives the shot's progress: `+0x9C` counts up to the duration
`+0x9E`, and `+0x10 & 0x8` marks it landed. The scene system script (tick
`FUN_801DA51C`) and the player are not candidates.

Such a capture is not sampled a fixed window after the entry. The seed runs
the engine until its own context for the record - found by the record's
first 48 bytes, so the partition and the index need no mapping - holds the
retail PC with at least the retail wait and at most the retail glide left,
or has just executed the op retail is parked on (the engine clears some
parks inside one slice that retail holds across frames: a channel flag
already up, a walk already at its tile). A PC the record stands on for one
frame only - a cross-context `A2` / `A3` / `AB` / `AC` / `B1` / `B2` straight
after a `4A` wait, which a completed wait yields onto and the next slice runs
(`script_gate::arrival_frame_pc`) - is met without the glide: waiting out
retail's frames left let the record run on and meet on the visit, after a
slice retail had not run. `conc3_mist_night_free` is parked on `P2[10]`
`+0x18C5` (`A3 24 7F 7F`) with `23` glide frames left; the engine stood
there at `26..24`, a step-`3` frame ahead of its glide, and met at `23` with
`+0x18C5..+0x18DE` run (`facing` `.941` to `1`, `npcs` `.929` to `1`). A
`4A` wait retail holds one frame step short of its target is the record's last
frame on that PC too (`script_gate::last_wait_frame`), and is met without the
glide: `vozz_tree_revival_return` is parked on `P2[17]` `+0x24B` (`4A 46 00`,
count `68` at step `2`) with `56` glide frames left, the engine's glide `20`
frames behind there, and met on the visit the frame after, with the
`A2 09 23` behind the wait run, which binds flat `9`'s clip `35` a frame early.
A text segment is met once the
engine's box has typed its page and waits for the press - the press that
turns the page, or on the last page the press that closes the box - the
frame every such capture shows. Counting only the page-turn wait missed
every capture on a closing page (`garmel`'s Songi taunt), and the run
sampled the settle window instead. A capture caught while the pager still
types (`_DAT_801F2734` in state `0x0B`) is met on the typing row instead:
the same window row (`_DAT_801F3530`) with the reveal counter
`_DAT_801F2748` at least the capture's.
`casino_ticket_counter_dialog` shows "This is the P" with the rest of its
page still to type; met on the page's wait, its frame showed the whole page
and read `0.976`, met on the counter it reads `0.992`.

A capture in any other arm of a page is met on the arm too
(`ScriptGate::pager`): the fresh box's load (`2`), the `0x24` page's load
under the rows the last page left (`5`), a scroll (`0x0C`, `0x0E`, `0x0F`,
with the scroll word `_DAT_801F2738` at least as far) and a page a press
completed (`0x0D`). Each is met on the engine window's mirror arm over the
same row table: retail's `_DAT_801F3540[]` pointers, taken as offsets into
the record, against the window's row leads. A `0x0D` capture is one the
player pressed through while it typed, so the seed presses once the engine's
row has revealed as far as the capture's counter. The engine falls back to
the waiting page when it never stands in the arm.

**A picker on screen.** A prompt that ends on a picker byte waits in `0x19`
like any page, and only the confirm press opens the menu
([`mes.md`](../formats/mes.md#dialog-window-pager---fun_801d84d0)), so a
capture in a slide arm (`0x11` / `0x13` / `0x15` / `0x17`) or an input arm
(`0x12` / `0x14` / `0x16` / `0x18`) shows a menu the player opened. The seed
presses once the prompt's page waits on the gate and meets the slide arm when
the engine's slide count (`PickerSlide::count`) is down to the pager actor's
`+0x54`, the input arm when the menu takes input. The input arm takes the
met tick's own frame, not the displayed one: the slide ended frames before
the capture, so retail's frame shows the box at rest with its hand.
`doman_mrs_usha_quiz_picker_slide` / `_open` (Mrs. Usha's first question)
read `0.831` / `0.769` on the waiting page and `0.997` / `0.998` on the arm.

**A later page of a box.** The dialog SM moves the record's PC onto each
page as the press turns to it: on pager state `3` / `6` / `9` it walks the
shown lines from `+0x9E` and stores the byte after them back in `+0x9E`
(`0x80039BD4..0x80039C68`), `FUN_80038050` steps past the `0x24`, and the
next line loads from that PC (`0x80039FA4..0x8003A000`). The engine pages a
box's `0x24` chain inside one panel and holds its PC on the first page's
lead, so a capture on a later page is met on the panel's current page and
the seed stops paging once it is there. Met on the PC alone, none was:
`concend` `P2[0]` parks on `+0x6E8` and `+0x73E`, `concnow` `P2[13]` on
`+0x969` to `+0xC72`, and each scored the settle-window sample (image
`.20`..`.36`, against `.94`..`.99` met on the page).

**A text gate against a glide.** The replay's drive pages each box as soon
as it can, which retail's recorded player did not, so every clock that ran
through a box - a camera glide, a placement's leg - stands behind the text
in the engine. A text gate caught mid-page (`typing` or another pager arm)
whose retail mover is still in flight is met on the pager alone, and the
capture frame stands the glide on retail's frames left
(`Camera::align_glide_frames_left`): `juui1`'s cutscene record types a line
at `+0x438` with retail's reveal counter at `4` and `196` glide frames left,
where the engine had `264`, and gated on both the box stood fully typed over
a frame that shows none (`juui1_vortex_noa_close` `.666` to `.996`). The
displayed gate adds the `0x48` collapse (pager state `0xA`) to a gate on a
non-text op just past the box, met the same way and past a walking
placement's leg too: `juui1_vortex_gala_box` is parked on `+0x23F`, a `33`
test on flat `8`'s face leg, one collapse call after the press, and gated on
the leg the engine's box had gone `22` ticks before the frame (`.699` to
`.986`). The state channels keep the RAM gate and its legs.

**A glide within the frame step.** Retail's mover credits the whole frame
step at once (`t += DAT_1F800393`, `FUN_801DC0BC`), so its frames left fall
in steps of the step on the same game frame as the record's wait; the
engine's count falls a vsync at a time between them. A gate that also waits
on the record's wait is met with the glide within `step - 1` of retail's, and
the capture aligns it exactly. `juui1_vortex_exit_flash` holds `87` left on
wait `36` at step `3`; gated on the glide alone the engine ran to wait `39`
and the three flying placements stood `48` units past retail's (npcs `.75`
to `1`, image `.942` to `.988`). A gate with no wait keeps the exact test:
there the glide is the clock, and met a vsync early `son_field_door_hop`'s
walkers had not finished the frame.

**A glide that ticked on its arming frame.** The engine's glide count starts
falling on the game frame after the arm, which is retail's rule only when the
arming record was its list's last node. The actor sweep `FUN_8002519C` reads
a node's `next` before it calls the handler (`lw s1,0x0(s1)` at
`0x800251D8`, the `jalr` at `0x800252B4`), and the spawn links the mover at
the tail (`FUN_80020454`), so a mover spawned by the tail record is passed
over until the next frame, while one spawned with another node behind the
record is reached on the same frame and credits the step there. The state
says which: a live mover right behind an engaged record ticked late
(`son_field_door_hop`, `vozz_genesis_tree_songi`), one behind any other node
ticked on time (`map01`'s credits record with the ambient emitter
`FUN_801D6058` spawned after it, `conc3_mist_night_free` with its grade
actor). For the second, a gate with no wait meets the glide on a game frame
the step above retail's frames left (`ScriptGate::glide_lead`):
`credits_rimelm_walkaway_pcsx` position `.971` to `1`,
`ending_vignette_rimelm_walkaway` `.982` to `1`, `conc3_mist_night_free`
facing `.941` and npcs `.929` to `1`, `juui1_vortex_party_flying` image
`.979` to `.999`.

A glide armed while a mover still lives is the engine's to time, not the
state's. `FUN_801DD310` looks the live mover up by its tick word (`jal
0x8003CF04` with `0x801DC0BC` at `0x801DD348`) and re-arms it in place
(`0x801DD39C..0x801DD49C`), so it keeps the node the first spawn gave it,
behind the record contexts, and a record context that re-arms it is walked
ahead of it: the mover credits the step on the arming frame. The engine's
script-side count does the same (`World::armed_glide_frames`), as its camera
mover already did. `dream_noa_purple`'s record re-arms a glide with `331`
frames left to `60` and walks the player beside it; counted from the frame
after, the gate stood the player one step past retail's (position `.984` to
`1`).

**A fresh box behind a collapse.** After the `0x48` collapse the pager
counts `_DAT_801F273C` down from `0x18` with no box drawn, then loads the
next page (state `2`); the row table still holds the page before. A state in
that window carries the count as the pager phase's counter, and the gate is
met on the gate's own page once the engine's box has collapsed and counted
as far (`RowWindow::box_gone`). Met on any page up, `urudre3_zopu_hall`
(parked on Songi's line at `+0x3AD` with `20` of the count left and Zopu's
row `+0x39E` in the table) took its frame on Zopu's box still typing
(`.788`; `.993` on the count).

**A walk-to-tile's wait.** `B3 <t> 0A` tests the halt bit a walk-to-tile
on the same actor (`C7 <t> <x> <z> <mode>`) raised, so the record sits on
that PC for the whole walk. On the player (`0xF8`) the arm halts the record
and seats the op on the record's own `+0x94`; on a placement it halts and
seats the placement. `ScriptGate::tile_walk` carries the target, the tile
and the walker's distance left to it, and the gate is met once the engine's
walker stands as near; a walker that landed on the capture's frame has
dropped its halt bit with the record still on the test, and is met once the
engine's lands too. Three `concend` checkpoints 60 vsyncs apart had all
met on the player's first tick of the walk (position `.175`, `0`, `0`; met
on the walk, `1`), and `concnow` `P2[13]`'s wait on flat `50` at `+0x399`
read image `.34` on the PC alone and `.84` on the walk.

**A landed face leg.** `4C 85` / `8E` / `8F` aimed at a placement arms the
walk kernel's FaceTarget leg on it, and the record's next cross-context op
on that placement waits for the turn. The leg's terminal frame clears the
placement's `0x400` in its actor tick (`FUN_8003774C`, `0x80038004`), after
the record's slice, so a capture can hold the record on that op with the
turn already done. A gate whose op aims at a placement seated on a face leg
with its halt down carries `FACE_LANDED` in `ScriptGate::walk`, met once no
face leg turns that placement in the engine
(`World::npc_face_leg_in_flight`), and the child takes the displayed frame
the lag back from it. `credits_eddoman_fullscreen_pcsx` is parked on
`AC 14 07` behind `CC 14 85 0F 00 15`: on the PC alone flat `20` stood on
the turn's first frame (`0xD5C` against retail's `0x92E`; facing `.8`,
image `.985`), met on the landing both are `1.0` and `.992`.

**A face leg in flight.** With the halt still up, the leg's spent budget
frames `+0x54` (the frame step a tick, the arming frame's included) say how
far the turn has run, and the PC says nothing. `ScriptGate::face` carries the
target and that count; the gate is met once the engine's leg on the target
has spent as many, or landed (`World::npc_face_leg_accum`), and the child
takes the displayed frame the lag back from it. The count is not taken back
instead: a leg younger than the lag was armed after the displayed frame was
built, so the frame predates the record's arrival on the PC.
`conc3_ceremony_mist_monsters` is parked on `B2 40 18` with flat `64` six
frames into `CC 40 85 0F 00 3D` and flat `61` twelve into the
`CC 3D 85 0F 00 40` two passes before it. On the PC alone the engine met it on
flat `64`'s first turn frame and drew flat `61` a pass past the displayed
frame's turn (image `.943`, facing `.998`); met on the turn it
reads `.961` and `1.0`.

A capture with no camera mover on its
lists holds a landed shot (retail frees the mover when its glide ends), so
there the record's context is met on the gate PC only once the engine's glide
has landed too: `name_input_ui` is parked on the opening's `49 03` one op
after a 16-frame glide, and the first tick on that PC is the glide's first
frame. The run has a deadline of 9000 ticks; a gate it never
meets keeps the settle-window sample, and the `script` detail says which
it was.

The frame is gated two game frames earlier than the RAM. The field
double-buffers exactly as the battle does
([below](#replayed-casts)): the display scans out the frame built two
frames before the one the RAM holds, so the image child's gate takes
`2 * step` vsyncs off the retail wait (`parity::retail_compare_script::displayed_script_gate_from_retail`,
the step rebuilt from the frame-duration history). The state channels keep
the RAM's wait. A gate with no wait to take back - one on the player's clip
latch, a text gate mid-page, a walk-to-tile's wait - keeps the RAM's phase,
and the child takes its frame `display_lag` ticks before the tick it meets
it on (`ScriptGate::takes_displayed_frame`, the `.retake` re-run). A box two
pager calls into its first row was not drawn yet, which no reveal counter
taken back names: `concend`'s box openings read `.79`..`.83` on the counter
and `.99`..`1.00` on the retake. `minigame_dance_pcsx` is parked `21` vsyncs into the wait
after `34 01 FF FF FF 1E`, a subtractive white walk-in (`27` vsyncs once a
white blend-`2` target loses its eighth), on a step-`3` frame; gated on the
RAM's wait the engine frame was darkened six vsyncs further than the one
on screen, and on the displayed wait the lit dancers match retail's to a
grey level. `rikuroa_post_caruban`'s Genesis tree, mid-morph six vsyncs into
a wait, had grown past the sapling retail shows. A camera glide in flight is
taken back the same way: the displayed frame had `2 * step` more vsyncs of
glide left (`kor5_post_436_organic`'s closing shot).

The gate is met on the first engine tick whose glide has no more left than
that, which is not the same progress: the mover credits the adaptive
frame-skip factor per logic tick (`t = min(t + DAT_1F800393, d)`,
`FUN_801DC0BC`), so how far a glide has come at a script phase is the
frame-skip history since its beat, and the engine's counter lands a frame
or two past retail's. On the frame it captures, the image child puts the
glide exactly the gate's frames short of its end
(`Camera::align_glide_frames_left`), keeping the engine's own start and end
poses. `kor5_post_436_organic` was one frame
further along an 80-frame linear glide (pitch `600` against retail's `590`,
eye Z `7622` against `7552`); on a tiled floor that one frame cost a quarter
of the image score.

The op-`0x35` sub-op `5` timed release is the same kind of history. The seed
replays the record from an op before the capture's PC, so a release it
re-arms has counted the engine's ticks since, and the dialogue the drive pages
is quicker than the player retail recorded. When the gate meets, the seed
stands the engine's release on the state's cells (`gp+0x808` / `+0x814` /
`+0x81C`): a release retail has spent, its field-BGM source stopped, fires
now; one retail still counts takes its elapsed vsyncs
(`retail_obs::seat_timed_release`). `chapter2_garmel_pre_songi` and
`chapter2_garmel_pre_zeto` are the cases: `P2[12]` runs `9 (2033) · 5 (100)`
and pages a line, and both states hold `2043` stopped behind the pending
commit.

A capture parked on the PC right after a record's `0x3F` scene change is
inside the departing scene's transition hold: the record spins on its
`26 FF FF` tail while the streaming actor (`FUN_8001FD44`) holds the old
scene. The engine retires the record on the tick it executes the `0x3F`, so
that PC is never one it holds; the gate is met once the record's context has
retired into a held transition, and then once the camera glide has no more
left than retail's. `son_arrival_from_doman` is such a capture: `map03`
`P2[13]`, the `son` portal cutscene, stages its shots with op `0x45`
configures (the last a 299-frame glide to pitch `814`, `H` `252`), and the
state is caught on its tail with that glide almost landed - the overworld's
"entry" camera there is that record's, not the zone camera's.

Three drives get the engine there without changing the retail state it
started from:

- **Resume.** A record the card-load entry does not start - its one-shot
  gate flag is already in the save, or its trigger is a walk-on tile the
  seat does not cross - is installed from its first opcode at the settle
  tick, ungated, as the modal timeline (a concurrent context when another
  timeline holds that slot). The record replays its own staging: its
  `MoveTo`s, camera beats and pokes run from the top. It is installed
  earlier when retail's system script says the record took the player
  before the scene's per-frame body ever ran
  ([below](#a-record-that-took-the-player-at-the-install-pass)). The system flags
  the record set in the straight-line run that ends on the gate PC (from
  its last jump, picker or flag test) are cleared first: retail executed
  that run to stand where it was captured, so its latches are already in
  the state, and a replay that tests them takes the other arm. `town0c`
  `P1[21]` sets `0x5C1` at `+0x7A` and tests it at `+0x76`; replayed with it
  up, the record went straight to the Queen Bee fight, past the shot
  `rim_elm_queen_bee_battle` is captured on. Engagement clears the same
  latches. They are also taken out of the save the seed lands
  (`RetailObs::seed_save`), so the scene entry never sees them: the
  record set them after that entry ran. `koin3` `P2[6]` sets `0x59C` two
  ops before the wait `minigame_dance_pcsx` is parked on, and the entry
  `P1[0]` reads that flag as "back from the dance floor" (`+0x178`): seeded
  with it up, the entry cleared it and spawned the judging record `P2[9]`,
  whose dialogue box sat over the frame. They are raised again at the
  settle tick, once the entry has run, so a record the seed never reaches
  still scores retail's flags; raised straight after the landing, an entry
  still running read them anyway. The comparand keeps the latches.
  A record the scene's
  own script **spawns** (op `0x44`) may be scored by the spawning arm rather
  than by itself: `rikuroa`'s `P1[0]` starts `2025` and spawns `44 5C`
  (`P2[50]`, the post-Caruban record) behind its `0x289` test, a marker
  `P2[50]` clears, so a card load takes the entry's other arm. The resume
  replays that arm's op-`0x35` words first
  (`man_field_scripts::walk_spawn_scores`: the last start within eight
  instructions of the `44`, through `World::replay_field_bgm_words`).
  A stop or pause counts as a start, and a start straight after one keeps
  it: `garmel`'s entry returns from the Zeto fight with `35 00 00 02` ahead
  of `44 41` (record 14, Zeto's defeat), and `kor5`'s returns from Gaza's
  with `35 00 00 02`, the park word `35 00 10 01` and `44 2A` (`P2[5]`).
  The park loads nothing, so the score stays stopped; replayed without the
  stop, both resumes sounded the entry's own track over a silent scene
  (`garmel_zeto_defeat_pre_line`, `kor5_p2_5_pre_raise`).
  A start counts only when no branch from elsewhere in the record joins
  between it and the spawn: `koin3`'s entry picks `2055` or `2018` on a box
  test and both arms meet at `+0x16C` ahead of the `0x59B` test that spawns
  `P2[8]`, so the `2018` start six instructions before `44 56` is one arm's,
  not the spawn's. Scored by it, `koin3_disco_king_points_box` replaced the
  `2055` the entry chose with `2018` (`bgm` `0` to `1`).
  A record that runs *after* a spawned record has ended inherits that
  record's music the same way. `vozz`'s entry spawns the Songi aftermath
  `P2[14]` (`44 2A`) behind the fight's marker `0x2B5`; `P2[14]` clears the
  marker, raises `0x2B6` and swaps to `2025` (`35 E9 07 09` at `+0x456`,
  committed at `+0x4C9`), and the Genesis Tree touch `P1[7]` tests `0x2B6`
  (`+0x49`) and starts nothing before its own `2035` (`+0x3DF`). A card load
  over the same flags starts `2004`, so the touch states
  (`vozz_tree_vahn_touch_box`, `_closeup_noa_vahn`, `_rings`) held the wrong
  word. When the gate's record starts no track on its way to the gate PC and
  tests a flag such a spawned record raises, with that flag up and the
  marker down in the save, the seed replays the spawned record's last start
  and the control words after it first
  (`man_field_scripts::walk_marker_scores`).
- **Engagement.** A capture inside a conversation holds the talked-to
  placement's own context, engaged. The engine keeps a placement's idle body
  on a channel and runs a talk on its inline runner, so a record the engine
  finds only on its idle channel is engaged at the settle tick through the
  interaction probe's own dispatch (`World::trigger_field_interact`), on the
  placement whose interaction record carries the capture's head bytes. The
  runner holds its PC on a segment's start while the box is up - the PC
  retail's `+0x9E` holds - and the gate reads it like a timeline. The
  headless seed runs talks on the inline runner as both play hosts do
  (`WorldToggles::use_vm_dialogue`); without it the record never left its
  idle channel and the innkeeper states were sampled with no box on screen.
  A capture past a fight its talk staged is engaged where that fight's talk
  ended: retail's talk and the placement are one context, the talk ends on
  the `21` after the `3E` with the PC past it, and the engagement after the
  fight resumes there (`post_battle_resume`). `v0_1_post_battle_tetsu_town`
  is held on "You did well." at `town01` `P1[10]` `+0x804`, past the
  sparring fight's `3E FF 04` / `21` at `+0x7F7`; opened at the entry, the
  talk only reached that line through the fight, and the frame was sampled
  with no box. The same capture holds the system context on its install park
  (`+0x9F`): the return engaged Tetsu from the install slice (`B1 2E 08`
  behind the `0x23C` test), so the loop never ran a pass. An engagement is
  therefore taken early on the same rule as a resume
  ([below](#a-record-that-took-the-player-at-the-install-pass)) - left to the
  settle tick, the loop selected `0x19D` first.
  A placed object's record is engaged the same way: retail's touched object
  (`FUN_801D5B5C` raises its `+0x10 |= 0x100`) is a partition-0 context like
  a talk, and the engine keeps its idle body on the object-bind channel and
  runs a touch on the inline runner with a prop binding
  (`World::start_prop_interaction`). The seat stands the player where
  retail's stood, so no movement contact posts that touch; a gate the engine
  finds only on an object channel touches the prop whose record carries the
  capture's head bytes. `tower_field_walk` is caught in the lift's `P0[17]`
  at `+0xF4`, the `B3 F8 0A` arrival test after the player's walk onto the
  platform (`C7 F8 1F 0F 02`); left on its channel at `+0x14` the gate was
  never met in the deadline, and touched it is met a few ticks after the
  settle.
- **Paging.** From the settle tick on, while the record sits in a dialog box
  short of the gate PC, `Cross` is pressed every other tick - the presses
  the player made to page the conversation to where it was captured. A
  topic menu on the way is steered rather than confirmed blind: the cursor
  is walked onto the option whose branch target is the last one at or
  before the gate PC and confirmed there, with no press while the menu
  still slides in (one would commit its opening cursor). `Cross` alone took
  option 0 every time, and `v0_1_tetsu_dialogue_accept` looped on Tetsu's
  first topic, short of the spar arm (`town01` `P1[10]`, picker at
  `+0x17F`, third arm `+0x766`) it is captured in. Items the run gives on
  its way to the gate (op `0x39`, the same straight-line run whose flag
  sets are cleared above) are taken back before the replay, which grants
  them again: that arm gives item `119` at `+0x7A6`.

`play-window` takes the same gate as `LEGAIA_SCRIPT_GATE`, with the same
resume and paging, so the image channel frames the phase the state
channels scored; it is handed only when the headless run met the gate.

### A record that took the player at the install pass

The scene system script's context (tick `FUN_801DA51C`) is on the same actor
lists, and its PC `+0x9E` is where the entry script's last pass parked. The
system SM runs no pass while a record holds the player
([script-vm](../subsystems/script-vm.md#engagement-and-the-system-script)),
so in a capture inside a cutscene that PC is the pass the record interrupted.
The opening's records interrupt the first one: `town01`'s system context sits
on `+0x9F` through `rim_elm_zoom_intro`, `vahn_walks_out` and
`name_input_ui`, and `map01`'s on `+0x13F` in `s2_rimelm_town01` - in both the
PC right after the install slice's last `0x21`, with the per-frame loop
(`town01` from `+0xA3`, `map01` from `+0x143`) never entered.

A resume at the settle tick runs that loop sixty times first, with a free
player at the seat, and the loop's first pass selects a region there: it
raised `0x19D` / `0x19E` in `town01` and `0x528` in `map01`, bits no retail
state of the opening holds, and picked the cave-brown clear colour under
`rim_elm_zoom_intro`. So the seed carries the system PC on the gate
(`ScriptGate::system_pc`, the `:s<pc>` tail of `LEGAIA_SCRIPT_GATE`) and
starts the record on the first tick the engine's own system script stands
on it (`ScriptGate::drive_resume`), before the next pass. The record's
latches are then left to the replay rather than raised at the settle tick.

Only an install park is taken early. A park inside the loop - one a later
jump comes back to, `legaia_engine_capture::script_gate::loops_back_to` - is a PC the
engine first stands on the tick *before* its own first pass, and retail's
body has run there: `rikuroa_post_caruban` and the `garmel` captures hold
the selector bit that pass raises, and keep the settle-tick resume.

What the replay exposes is the engine's own record execution, and two
shapes it has shown are worth knowing:

- **Talk bodies a cutscene never engages.** A placement's own script runs
  only while `+0x10 & 0x100` is up, and only a touch raises it; a poke, a
  walk or a placement from a cutscene record leaves it down
  ([`script-vm.md`](../subsystems/script-vm.md#engagement-and-the-system-script)).
  An engine that stepped every placement a record addressed ran their talk
  bodies: `dolk2_market_noa`'s Noa (`P1[2]`) set `0x2FE`, and the `town01`
  opening states picked up `0x20A` / `0x23D` from `P1[10]` / `P1[11]`.
- **Where a record waits on a walk.** A player compass walk (`B7 F8` /
  `C1 F8`) does not park its record: the record runs on and waits at its
  next op on the player. A gate on that next op is met while the leg still
  plays, and an engine that parked on the walk itself met it only after the
  leg, with every beat after the walk late by a leg
  ([below](#ending-vignettes-are-mid-script)).

## Battle states

A battle capture carries its encounter in RAM, all of it resident while the
fight runs ([battle](../subsystems/battle.md)):

| Observable | Address |
|---|---|
| party / monster count | battle context `*0x8007BD24`, `+0x00` / `+0x01` |
| command-flow byte, action-state cursor | context `+0x06` / `+0x07` |
| monster ids | formation cell `0x8007BD0C[0..4]` |
| scripted-fight byte | `ctx[+0x287]` (latched from `0x8007BD60 & 0x80`) |
| present party | `0x8007BD10` (1-based roster ids) |
| combatant HP / max / MP / max | actor table `0x801C9370[slot]`, `+0x14C` / `+0x14E` / `+0x150` / `+0x152` |
| camera | the field's rotation / translation globals; `H` is `256` |

The seed replays the fight from a running field and then places it at the
capture's phase. Each step below exists because leaving it out moves a channel
for a reason that is not a port defect:

| Step | What is taken from the capture | Engine side / knob |
|---|---|---|
| [Enter the fight](#seeding-the-fight) | formation cell, present party, stage variant, keep-object-1 byte | `World::force_encounter`, `LEGAIA_BATTLE_STAGE=variant,keep` |
| [Hold a rolling HP readout](#a-rolling-readout-on-the-displayed-frame) | a prompt capture's party readout `+0x172` and bar-step accumulator `+0x10`, where they stand off the live HP | walked back to the displayed frame and stood on at the capture tick, `LEGAIA_BATTLE_READOUT=slot:word:acc` |
| [Seat the capture's order](#the-seat-order-is-the-captures) | formation cells `0x8007BD0C[0..4]` as battle init left them | `EncounterState::seat_pin`, `LEGAIA_BATTLE_SEATS` |
| [Pin the stream](#the-stream-at-the-entry) | nothing - the capture holds the stream at the capture, not at the entry | `LEGAIA_BATTLE_RNG_SEED`, `BATTLE_RNG_SEEDS`, `EncounterState::rng_hold` |
| [Match the image child](#the-image-child-plays-the-same-fight) | - | `LEGAIA_BATTLE_SETTLE`, `LEGAIA_BATTLE_BARS`, `BootSession::fog_render_tick` |
| [Stand the combatants](#where-the-combatants-stand) | live ground `+0x34` / `+0x38`, heading `+0x46`, tint lanes `+0x04`, a draining blend `+0x0C` | `RetailBattle::seeded_ground`, the `:x:z[:facing][:d<hex>]` tail of `LEGAIA_BATTLE_BARS`, `LEGAIA_SEAT_TINT_BLENDS` |
| [Land the HUD](#hud-glides-the-capture-had-landed) | glide records at `ctx[+0x11B4]` | `LEGAIA_SEAT_HUD_GLIDES_LANDED`, `LEGAIA_SEAT_HUD_GLIDES`, `LEGAIA_SEAT_HUD_CLOSE`, `LEGAIA_SEAT_COMBO_CLOSE` |
| [Take back double pushes](#a-push-the-capture-already-holds) | - (measured from the engine's own replay) | `RetailBattle::undrift`, `ground_residual` |
| [Sit out spent turns](#combatants-that-had-already-acted) | initiative keys `+0x16C` | `RetailBattle::engine_init_keys`, the `:k[<key>]` tail of `LEGAIA_BATTLE_BARS` |
| [Raise the Mystic Shield](#the-mystic-shield-a-capture-already-holds) | the shield word `_DAT_8007BD84` | `World::raise_mystic_shield`, `LEGAIA_BATTLE_MYSTIC_SHIELD=1` |
| [Seat the per-pass parts](#parts-a-module-seats-on-every-pass) | the live parts of every record a module seats on every pass | `SummonScene::install_part_snapshot`, `LEGAIA_SEAT_CAST_PARTS` |
| [Stand the effect billboards](#the-effect-pools-billboards-are-stream-history) | the live effect-pool children `_DAT_8007BD30 + 0x10` | `World::install_effect_child_snapshot`, `LEGAIA_SEAT_EFFECT_CHILDREN` |
| [Land each body's clip](#the-keyframe-each-body-stands-on) | anim node cursor `*(+0x22C) + 0x68`, clip `+0x1D9`, rates `+0x21D` / entry `+0x78` | `World::seat_battle_clip_cursor`, `LEGAIA_SEAT_BATTLE_CLIPS` |
| [Take back landed hits](#hits-already-landed) | this action's damage-number ring pushes `ctx[+0x83C]` / `+0x318`, count `ctx[+0x273]` | `RetailBattle::pre_action_hp` |
| [Hold the last actor's shot](#the-shot-an-earlier-actor-left) | seat `ctx[+0x13]`, its category, target, style `ctx[+0xD]`, depth `ctx[+0x6D0]` | `RetailBattle::prior_framing`, `World::seat_prior_action_framing` |
| [Take back rewards](#rewards-already-granted) | EXP share `gp+0xA04`, stat window, banner element `ctx[+0x26]` | `ungrant_results_rewards`, `ungrant_magic_level_up` |
| [Place the phase](#placing-the-phase) | command-flow byte `ctx[+0x06]`, cursor `ctx[+0x07]`, seat `ctx[+0x13]` | `SeedPlan` |

### A rolling readout on the displayed frame

The bar step `FUN_80047430` moves a quarter of the accumulator `+0x10`,
rounded away from zero, off both the readout `+0x172` and the accumulator
each pass, so `+0x172 - +0x10` stays fixed through a roll and the roll walks
back exactly: each earlier accumulator is the `a` with `a - q(a)` equal to
the later one (of two such, the smaller). The frame on screen is the
double buffer's two passes older than the RAM, and the seat lands ahead of
the capture tick's own pass, which steps the bar once more before the frame
is drawn, so the image child seats the readout three steps back
(`battle_run::displayed_readout`). `battle_menu_rugi_barra_retail` holds
Vahn's readout at `1604` with the accumulator at `-10`; its frame draws
`1595`, the RAM's roll two steps back (`1595, -19` -> `1600, -14` ->
`1604, -10`), where the readout stood on the RAM's words drew `1607`.

### Seeding the fight

The scene is entered through the card-load path and the field settles the same
window a field state does. The fight is entered from a running field, as
retail's was, so the scene's track has started.

- **Formation.** The formation cell is matched against the scene's registered
  MAN rows. A cell no row carries (a fight installed from another table) is
  registered as a formation of its own, carrying the scripted bit, with the
  monster archive's stats for its ids. The bit is read from the byte battle
  setup latched, `ctx[+0x287]`, not from `0x8007BD60 & 0x80` it was latched
  from: the action SM's `0x5A` wipe scans clear that bit at the end of an
  action, so a state saved past the first action reads it clear on a scripted
  fight (115 of 460 library battle states). Read from the bit, a Muscle Dome leg
  entered as an ordinary fight, and its Hyper Art film's camera stood `78` px
  off retail's through the return (`.748`; `.868` on the latched byte)
  ([`FormationCell`](../../crates/engine-capture/src/formation_cell.rs)).
  The bosses and duels are such cells (Cort, Zeto, the Delilas duels at
  `jou`, Zora at `town01`), and so is every showcase fight staged on a scene
  whose rows never held it (the summon captures on `map03`). The image child
  registers the same cell through `play-window --battle cell:[s:]ids`, so
  both sides arm the same formation id with the same monsters.
- **Party.** Retail's present list `0x8007BD10` becomes the engine's active
  party. A guest seat, or a battle-id fight whose init re-seeds the trio, is
  not the save window's field party.
- **Stage.** The stage variant `0x8007BD60 & 0x1F` and battle init's
  keep-object-1 byte `0x8007B64B` are stamped
  (`World::seed_battle_stage_variant` / `seed_battle_backdrop_keep_object_1`;
  `play-window` reads both as `LEGAIA_BATTLE_STAGE=variant,keep`). A battle
  capture's player actor is no longer the field walker whose tile names them,
  so both come from the region reader. The second matters: nilboa's Thunder
  Ravine region keeps the backdrop shell's object 1, the horizon mist ribbon.
  The map id `0x80084540` the variant is added to is stamped too
  (`World::seed_battle_map_define`, the third `LEGAIA_BATTLE_STAGE` field):
  a fight start can point it away from the scene the state stands in, and a
  Muscle Dome leg does - the captures stand in `koin1` with the word at
  `0x4C6`, the arena data file, so the stage is the arena backdrop
  (extraction 1225) and not a `koin1` stream.

`World::force_encounter` then arms the row through the ordinary transition -
the path `play-window --battle` takes, including the scripted carrier's
replayed tutorial arm and the carrier's replayed BGM words
([below](#the-track-word-in-battle)). When the mode flips, the retail
combatants' live HP / MP are written over the engine's, and the session is
placed at the capture's phase.

### The seat order is the capture's

Battle init reorders a two-species formation on an odd `rand()`
(`FUN_80055B6C`, `0x80055C7C..0x80055D2C`: the other species opens in front),
rewriting the formation cells in place, and battle setup draws each seated
body's opening clip phase (`FUN_800513F0`). A capture stands after both: its
cells hold the order as rolled and its anim nodes the phases as they ran on.
An entry that rolled again would seat the other order half the time and score
the roll, not the port (`enemies` `0.000`, `enemy_hp` `0.500` on a two-seat
fight).

- Both sides hand the entry the capture's ids in seat order
  (`legaia_engine_capture::seat_pin`: `EncounterState::seat_pin` on the
  headless seed, `LEGAIA_BATTLE_SEATS=<hex,hex..>` to the image child).
  `World::enter_battle_from_formation` takes the pin: each id is seated on the
  first authored seat of its species, and neither the roll nor the opening
  phases draw. A played fight never sets it.
- The bodies' phases come from the capture instead
  (`LEGAIA_SEAT_BATTLE_CLIPS`, each anim node's cursor).
- The scene's MAN row is matched on the capture's ids as authored, and failing
  that as the rebuild would leave them (`seat_pin::rebuilt_order`), so a
  capture that holds the rolled order still enters through its row.

### The stream at the entry

Retail's RNG state at the instant its fight began is not in the capture. Its
state at the capture is - the BIOS seed word `0x80009010`
([battle-formulas](../subsystems/battle-formulas.md#rng-primitive)) - and the
recurrence steps back exactly, so an entry seed `k` steps before it would
replay retail's own draws if the drive took exactly `k` draws to the phase.
No such seed closes: the engine's draw count from the entry to the phase moves
with the stream it is dealt (`noa_levelup_fight_pre`: `545` to `579` over the
first seeds, `447` where the swing lands early), and stepping the capture's
word back by every `k` from `530` to `580` gave no run that drew exactly `k`.
The engine does not draw what retail drew between the two (the intro hold
alone parts them), so the capture's word names no entry. Left
alone, the engine's would be whatever the field settle happened to draw, so
every channel that rides a draw (a monster's pick and target, the battle
camera, the frame) would move whenever a field-side port changed how many
draws it takes.

- The pinned stream is the stream **as battle init left it**. Init's own
  draws - the species-order roll and each seat's opening clip phase - are
  behind every capture, so the entry takes neither
  ([the seat order](#the-seat-order-is-the-captures)) and the fight's first
  draw is the stream's first.
- A stream whose replay seats a monster the capture does not hold is another
  fight. The gate reads the acting seat alone, so a round ahead of the phase
  that cast Divide or Clone still reaches it, with the twin on the field. The
  search keeps such a run as a fallback while the remaining streams are tried
  (`EngineBattle::seated_monsters` against the capture's seat count), and an
  [undrift](#a-push-the-capture-already-holds) re-run that seats more than the
  first run did is refused: `battle_map01_green_slime_strike`, a lone Green
  Slime, reached its phase with one slime and its re-run, seeded on other
  ground, had the slime divide two rounds earlier (plaque "Green Slime A").
  `LEGAIA_RC_SEED_TRACE=1` prints the count as `seated=`.
- The world stream is set to a fixed seed just before `World::force_encounter`,
  on the headless seed and in the image child alike (`LEGAIA_BATTLE_RNG_SEED`).
- It is held there at the head of every tick of the field-side intro transition
  (`EncounterState::rng_hold`): the field's NPC programs keep drawing until the
  fight is in battle mode. The hold is applied at the head of a tick, so the
  draws of the tick that opens the fight still reach the fight's stream.
- A capture of something a draw decides is still one realisation of the stream.
  The seeds in `BATTLE_RNG_SEEDS` are tried in order, and the first under which
  the fight is still on, its opening reached a prompt, and the drive or replayed
  cast reached the capture's phase is the one scored. A state no seed satisfies
  keeps the first seed's run, `never reached`.
- Which stream that is, is a search result, and so is a state's pin
  (`BATTLE_RNG_PINS`, tried ahead of the list; `LEGAIA_RC_PIN_SEED` stands in
  for it in a sweep, and the report's `stream` detail names the one used).
  A state is pinned only when its first reaching stream frames the phase
  worse than the baseline holds, or its image child never reaches the phase
  and writes no frame; the pin is then the first stream in list order that
  reaches the phase headlessly, gets a frame from the child, and scores the
  camera, then the frame, no worse. A pin whose state scores the same
  unpinned is dropped.
- The pins are re-searched whenever the draws a seed takes before its phase
  change (a world-stream move, a toggle the seed and the child now share).
  `LEGAIA_RC_NO_PINS=1` runs the corpus with the table dropped, which names
  the states that need one; `LEGAIA_RC_SEED_SCAN=1` (with
  `LEGAIA_RC_SEED_TRACE=1`) runs a state's whole list headlessly instead of
  stopping at the first reaching stream, so one run lists every stream that
  reaches and on which tick; each candidate is then run with its frame under
  `LEGAIA_RC_PIN_SEED`, in list order. A headless reach implies the child's
  only while the two halves replay the fight tick for tick
  ([below](#the-image-child-plays-the-same-fight)). When they parted, the
  `korb3` Gaza park states reached the phase headlessly on stream after
  stream whose child ended the fight elsewhere (`phase gate not met`), and
  their pins were the frame-checked streams that happened to survive it;
  with the halves in step, each reaches on its first stream and needs none.
- A capture past the end signal also wants retail's win pose. The results
  sequencer draws it from the stream (`victory_pose_id`), and the results camera
  is that pose's own script (`battle_over_script`). The pose actor's latched
  `+0x1DB` is read (`RetailBattle::win_pose`); a seed that reaches the phase on
  another pose is kept only as the fallback, and the remaining seeds are tried
  for one that draws retail's (`noa_levelup_banner`). When none does, the
  fallback's stream runs again with retail's pose seated over the pick
  (`RetailBattle::pose_seat`, `BattleState::forced_victory_pose`), as retail's
  held-button select stands over it after the pick's two draws: a change of
  frame pacing that finishes the replayed fight on other streams no longer
  turns the shot (`battle_jou_gala_finisher_hold_retail`, whose reaching
  streams all drew `0x11` or `0x12` for Gala's `0x14`: `.994` seated, `.600` without).
- The pose stands on the capture's seat. The results sequencer poses the
  acting slot `ctx[+0x13]` the victory arm left (the member who finished the
  fight), and a drive that seats the capture's beaten monster at the HP it
  reads lets whichever member acts first close the fight: in
  `noa_levelup_banner` that was Gala, whose pose framed another shot
  (`camera` `.995`, `image` `.942`) where retail's Vahn poses. The drive
  seeds the capture's seat as the pose seat (`BattleState::forced_victory_seat`,
  primed by `BattleDrive::prime`), and the state reads `1.000` on both. A
  harness seat: the engine's own pose pick is unchanged.

### The image child plays the same fight

The frame is only evidence about the state the channels scored if the
`play-window` child replays that fight tick for tick. These couplings make that
true:

| Coupling | Why it matters | Mechanism |
|---|---|---|
| Settle before arming | An encounter armed at boot owns the first tick, so the scene's entry scripts never run. On an overworld that leaves the ambient-particle gate clear, and the emitter that draws the stream once a frame never draws | The child settles `SETTLE_TICKS` first (`LEGAIA_BATTLE_SETTLE`) and installs the fight's roster after the settle, since a scripted duel's entry can re-seat the party |
| Fog render step | It is not presentation-only: it writes the live count and depth view the next tick's spawns read, and a spawn draws the stream | The headless seed runs `BootSession::fog_render_tick` after every tick; the child is tick-locked (one tick per redraw) |
| Field VRAM effects | A cross-context CLUT-cell fade (`CC <id> 61 ..` with a frame count) halts the context that issued it until its last row is written, and the fades are stepped from the hosts' VRAM pass | The headless seed runs `BootSession::field_vram_tick` after every field tick, and the child's settle loop does the same |
| Mid-fight bars | A child on full bars has its monster AI pick from a different table | The seeded HP / MP reach the child on the same first battle tick (`LEGAIA_BATTLE_BARS`) |
| The drive's clock | A drive presses on every other tick of its own count. Counted on the window's tick, a prompt that opened on an odd window tick put every press one tick late, and the fight dealt its draws onto other ticks | The child starts its drive where the headless seed does (past the entry sweep, on the first tick the command flow leaves `Idle`), arms the drive's world seed there, counts presses from it, and reads each press before the steer, in the seed's order |
| The compass | The battle camera opens on the field's compass azimuth (`battle_entry_yaw`). A seed whose field camera lacked the play hosts' render bias opened the idle orbit hundreds of units round from the child's, and a menu drive's glide-landed hold parted on it | The headless seed gives its field camera the hosts' bias (`retail_compare::seat_host_camera`) |
| Capture-frame aligns | An align the child applies between ticks is world state the seed never had | The idle orbit's yaw (`LEGAIA_BATTLE_ORBIT_YAW`) is aligned on the captured frame alone, gated or fixed-tick, as the seed aligns it where it samples |

Whether the halves agree is measured, not assumed. With
`LEGAIA_DIAG_TICK_DIGEST=<path>` set, every session tick appends one line
(process, session frame, mode, pad word, stream, action-SM context, field
compass, battle camera, and each combatant's ground, HP and clip cursor),
and the parent and its child, which inherits the variable, write into the
same file. Split on the process and on the frame counter's restarts
(`scripts/ci/tick-digest-diff.py`), a child's lines equal one headless run's
up to the capture, or the first unequal line names the tick and the channel
where they parted. A child that differs on purpose (a menu capture driven
to the displayed surface, `displayed_menu_flow`, rather than the RAM's)
parts where that choice takes effect and nowhere earlier.

A monster strike's child can miss its gate outright. The replay reaches the
striker's turns on its own `rand()` count, so one unit of an earlier walk or
separation nudge can aim each of them at another member than the capture's
`+0x1DD`. A child that exits with "phase gate not met" is run again as a rescue
with `LEGAIA_BATTLE_STRIKE_AIM=1`: from the seed pass to the Attack arm, the
striker's physical turns aim at the capture's target while that member stands
(`BattleDrive::steer`, harness only). Only a missed gate takes it. Aiming every
turn from the start lets an earlier turn than the one retail stands on meet the
gate, which cost `battle_jou_gola_gola_v3_strike`'s camera `1.000` to `.873`. If
the rescue misses too, the child drops to the default step, unaimed and then
aimed.

A later turn than retail's can open the phase as well. The replay runs rounds
the capture's history may not hold, and a party swing in one of them can leave
another monster on its knockdown when the striker's turn comes up again:
`battle_dohaty_nova_v2_strike`'s replay met the gate some `2400` ticks in with
the second Nova off its ground on clip `8`, where the capture's stands idle on
its pair and draws as the near-camera ghost above the striker. So a monster
strike's drive also names the other monster slots the capture holds on clip
`0` (`ActionSteer::idle_bystanders`, the drive's `B<mask>` token,
`RetailBattle::idle_bystanders`), and the gate waits for a turn that finds
each of them idle or down. Both halves read it, so the headless search and
the child miss the same turns and take the same rescue. The party's seats are
not named: a film's party stands on its guard clip from the first prompt
(`LEGAIA_BATTLE_GUARD`), which is never clip `0`.

A monster strike's drive also carries the capture's round, `ctx[+0x28A]`
(`ActionSteer::round`, the drive's `R<round>` token). Past the first round the
phase is met only on a round at least that late, since a replay whose first
round already put the swing on the capture's seat framed the opening
formation (`battle_deene_lapis_strike`). In the first round it is met only
there: a swing in a later round stands on rounds the capture never played.
`battle_garmel_zenoir_strike` is a round-`0` capture whose first reaching stream
met it some `2500` ticks in (`image` `.988`, `camera` `.997`), where a stream
reaching it in the first round reads `1.000` on both. The search tries every
stream with the round held, then again without it when none reaches
(`RetailBattle::round_pin`): `battle_rugi_puera_v2_strike`'s Puera strikes Gala
in the first round on no listed stream (on most it casts there) and keeps a
later round's swing.

The headless search takes the same aim once no stream reached the phase on the
targets the replay picked itself (`RetailBattle::strike_aim_steer`, carried on the
drive as `ActionSteer::strike_aim`), so a strike the replay only ever aims at another
member is scored at all: `battle_balden_verial_strike`'s replay aimed at Gala where
retail's Verial walked to Noa, and `battle_ropeway_curry_devil_strike`'s at Noa
for Vahn.

A party attack has the twin miss. The replay plays the earlier members' swings of the
capture's round again, and a harvest's raised pool kept retail's target standing
where the replay's swings strike it down, so the acting seat's art lands on the next
monster: `jou_gala_heavens_drop_strike_h6`'s Noa killed slot `3`, Gala's Heaven's Drop
struck slot `5`, and its camera read `.850`. A run whose acting seat stands on another
target than the capture's `+0x1DD` is kept only as a fallback, and the streams run
again with the other members on Spirit (`RetailBattle::party_spare`, the drive's
`spare`), the headless twin of the film's re-record. Both Heaven's Drop states then
read `camera` `1.000`.

A prompt capture's child runs past the seed's sample on purpose. The seed
samples sixty ticks after the first prompt (`BATTLE_SETTLE_TICKS`), while
the intro's enemy-name banner is still up; retail's prompt frame is a
surface the player sat on, banner gone, which the child's later fixed tick
(`BATTLE_CAPTURE_TICK` past the prompt) shows. Taken at the seed's own tick, the prompt frames read `0.92`-`0.97` on that banner, against `1.000` at the later tick.

### Where the combatants stand

Retail walks nobody home after an action
([battle-action.md](../subsystems/battle-action.md#where-an-action-leaves-its-combatants)),
so a capture of a running fight stands its combatants wherever earlier rounds
left them: `zora_glare_petrify_pre`'s Zora casts from `(649, -47)`, beside the
party, and the Delilas duels' monsters stand at the party's row. Every framing
case aims at those positions - case 6 on a caster, case 0 on a member, case
9's formation box.

- **Ground.** The first battle tick places every combatant on its captured live
  pair `+0x34` / `+0x38` (`RetailBattle::seeded_ground`, carried as the `:x:z`
  tail of each `LEGAIA_BATTLE_BARS` entry), on every plan but an opening
  capture, which is sampled before any round ran. The acting seat is placed
  too, even on a captured Attack whose pair is a point on the walk the drive
  replays: the walk ends at its target whatever it starts from.
- **A party strike before its first swing.** Seated on its captured pair, a
  party attacker stands where its walk and the strike loop's first commit
  step left it, inside its reach, so state `0x14`'s range poll skips the walk
  and the loop opens frames early. While the first swing has not committed
  (`+0x1D9` still `0`) and the position ring still holds the walk (ring id
  `1`), the seat is the ring's pair on the slot just older than the walk: the
  seed pass `0x0C`, after its recentre (`RetailBattle::approach_start`). The
  walk's arrival then depends on the target's body pair, which its idle sway
  moves by tens of units, so the drive lands the target's idle loop on the
  cursor the ring holds for the pass that entered the seed, once, on the first
  tick the driven seat sits in `0x0C` (`ActionSteer::approach_idle`, token
  `i<seat>/<cursor>`). `battle_rikuroa_party_vahn_chain_open` then replays
  retail's ring to the unit: two walk steps `(-206, -384)` to `(-167, -310)`
  to `(-128, -237)`, and the first commit's step back to `(-128, -258)`
  (`camera` `.855` to `.994`, `image` `.520` to `.840`). Past the first swing
  the captured pair stays: the whole walk replayed under a later capture puts `battle_ropeway_party_vahn_slash_kick_mid` at `.375`, against `.676` with the pair kept.
- **Ground on the displayed frame.** The anim tick keeps a per-actor
  position ring (`+0x4C`, slot 0 the live pair, one slot a battle frame),
  so the pairs the frame on screen drew are in RAM two slots down. On the
  action seed's own pass (`0x14` with the yaw counter still on `0x200`) the
  seed's formation recentre (`jal 0x801EFE44` at `0x801E2D44`) has moved
  every combatant since that frame was built, and the image child stands
  them on the ring's slot instead (`RetailBattle::engine_image_ground_snaps`;
  `super_queue_replace_*` `.938` to `.996`). Elsewhere the RAM's pair
  stands, except for the acting party seat in the strike loop
  (below). A struck monster stood on its body pair (reaction clip
  `2..=5` / `0x0B`, not the acting seat) is the exception. The hit's push
  carries it and its pose centroid holds across the two frames, so it
  stands on the RAM's body pair moved by the ring's delta. That
  capture's Gimard is pushed `+11` a frame, and his body pair `(-2, 492)`
  stands at `(-2, 470)` on the frame on screen (`image` `.814` to `.847`;
  `rim_elm_gimard_victory` `.916` to `.931`).
- **A swing committed between the two frames.** In the strike loop
  (`0x1E..=0x20`) each clip commit polls the range law and steps the acting
  seat's live pair along the bearing to its target in one pass
  (`FUN_8004AD80`, `0x8004BF7C..0x8004C118`). When the ring ids `+0x1FB` or
  the cursor ring `+0x17A` show a commit inside the display lag
  (`RetailBattle::displayed_recommit`), the frame on screen still shows the
  previous swing on the pair before the step. The image child moves the
  acting party seat onto the ring's pair **after** the camera is aligned on
  the RAM's ground (`RetailBattle::engine_image_displayed_seats`,
  `LEGAIA_BATTLE_DISPLAYED_SEAT`), so the framing keeps what the RAM's
  ground arms. `rim_elm_gimard_victory`'s Vahn shows the `0x0F` swing at
  cursor `144` on `(12, -217)`, while the RAM holds the `0x0E` commit on
  `(3, -154)` (`image` `.922` to `.953`). Stood there before the alignment,
  the body moved the framing too (`.870`).
- **A swing that moved the seat inside the lag.** The strike loop and the
  hit move the acting party seat on one swing as well, with no commit in
  the window: the clip-end root step (`FUN_80047430`, `0x80047950` /
  `0x80047A68`) reads the entry's `+0xE`, `0` on the swings and arts these
  captures play, so nothing the replay poses moves the pair. Wherever the
  ring's displayed pair differs from the live one, the image child stands
  the seat there the same way. `battle_ropeway_party_vahn_slash_kick_mid`'s
  Vahn backs off his struck target `(111, -285)` -> `(119, -303)` ->
  `(122, -310)` on one `0x0F` swing (`image` `.975` to `.999`);
  `battle_melee_hit_spark`'s follows Gimard `+5` a frame on Somersault
  (`.959` to `.977`), and `battle_vahn_tri_somersault_super` reads `.987`
  to `.997`.
- **A monster strike that moved inside the lag on the clip it showed.** A
  monster in the strike loop whose displayed clip is the RAM's (no commit
  in the window, not a walk on the clock) but whose live pair the ring
  shows elsewhere stands on the ring's pair the same way
  (`RetailBattle::displayed_monster_strike_seat`).
  `battle_jou_cort_181_strike`'s idle committed on the displayed pass and
  the loop's passes since backed Cort off his target: `(-201, 530)`
  displayed against `(-206, 546)` live (`image` `.870` to `.957`). The
  `10`-unit yaw its child peaked on past the walk back was that body.
- **The struck body.** A hit's push carries its target through its reaction,
  and the ground snap stands it on the body pair, from which the child takes
  the live pair by the centroid of its own pose. A frame of the reaction off
  retail's puts the whole body off with it. The target therefore takes the
  ring's displayed pair as well, after the alignment, in the strike loop and
  in a monster special's `0x2B..=0x2D` (`RetailBattle::displayed_target_seat`).
  `battle_melee_hit_spark` reads `.977` to `.999`, `battle_deene_lapis_strike`
  `.979` to `1.000`, `battle_noaru_slippery_v2_strike` `.986` to `.998`.
- **After-image ghosts on the displayed frame.** The ghost walk
  ([`FUN_80049348`](../subsystems/battle-actor-rendering.md#the-after-image-ghost-walk-fun_80049348))
  re-poses each ghost from the history ring's cursor `+0x17A` and live pair
  `+0x4C` at `step` and `2 * step` slots back, and a replay's ring is its
  own clock: it runs the engine's frame step where the capture's passes ran
  another, so the walk's depths reach other keyframes of the swing. The
  image child seats each party seat's two ghosts from the capture's ring,
  two slots down for the display lag, on the capture frame
  (`RetailBattle::ghost_ring`, `LEGAIA_SEAT_GHOST_RING`,
  `World::seat_battle_ghost_ring`), when the ring holds the clip the body
  plays. `battle_melee_hit_spark`'s Vahn ran step-`3` passes, so his
  displayed ghosts stand at cursors `80` / `56` where the step-`2` replay's
  read `84` / `68` (`image` `.765` to `.783`). A depth whose ring id fails
  the walk's gate is seeded undrawn and closed on the replay's ring
  (`World::close_battle_ghost_ring`): `battle_vahn_tri_somersault_super`'s
  art begins one slot past the walk's first depth, so retail draws one
  ghost where the replay, its art committed earlier on its own clock, drew
  two (`.930` to `.946`). A monster's ring id is
  `record[+0x77] + 0x10`, not a clip, so a monster seat's depths are seated
  where the clip-record ring `+0x234` holds the entry the displayed frame
  shows, resolved through the record's entry array as the displayed clip is.
  `battle_nilboa_gi_delilas_strike`'s walker had cut its live pair back at a
  loop end inside the walk's depths, so retail's two ghosts trail the body by
  pairs the replay's ring, begun on the seat, never held (`.885` to `.929`);
  over the battle states seventeen others rise, Jewel Beam's Orb `.951` to
  `.996` and the Tail Fire Gimards `.984` / `.978` to `.990` / `.987`, and
  none falls.
- **Heading.** On a capture past the end signal each placed combatant takes its
  heading `+0x46` (a `:facing` field after `:x:z`). The attack band's recompute
  stores it every frame of a swing and nothing turns the actor back, so the
  member who struck last stands facing its target, and case 6's battle-over yaw
  is `0x800 - actor[+0x46]`. A capture of a running fight keeps the engine's
  own headings, which its replayed rounds set - except for a combatant whose
  turn the capture holds spent ([below](#combatants-that-had-already-acted)).
  It sits the replayed round out, so nothing restores the heading its earlier
  turn left, and it takes the captured one. The action's target does so only
  until the first strike lands, since the hit turns it onto the attacker
  (`0x801EEC34..0x801EECBC`) and the replay makes that turn itself. The turn
  rides the melee kernel `FUN_801EC3E4`, which the anim tick's hit event calls
  partway into the swing (SCUS `0x800478A0`), not the swing's commit: a capture
  on the action's first swing whose target still idles in the RAM has not been
  turned (`battle_ropeway_party_gala_flying_knee_mid`: Gala on `0x0E` at cursor
  `2`, the Killer Bee on the `2592` its own last turn left; `image` `.539` to
  `.598`).

  The heading moves the approach. The range law `FUN_8004E2F0` measures the
  attacker's live pair against the target's body pair, which is the live pair
  plus the facing-rotated pose centroid. `player_steal_skeleton_pre`'s target
  skeleton stands at `0x900`, turned by its own swing at Vahn a turn earlier.
  Faced at the default `0x800`, its centroid sat a few units nearer and Vahn
  walked one root-motion step past retail's stop. The strike framing (case 7)
  then aimed at a pair `30` units off, and the near-camera ghost pass, which
  measures from the framing's point, left the skeleton solid where retail ghosts
  it: `camera` `.852` to `.976`, `image` `.603` to `.786`. Seeding every
  combatant's heading, the target included after the strike, moves the corpus
  both ways: `rim_elm_gimard_victory`'s Gimard, struck twice, reads `.792` seeded so, `.909` without.

  A [replayed cast](#replayed-casts) runs no earlier round at all: it is
  dispatched at the fight's first prompt. Every heading the cast itself does
  not write is then one nothing restores, so each placed combatant takes its
  captured heading except the caster (the cast's `0x28` recomputes it from
  the target bearing) and the cast's targets (the target byte's seat, or its
  whole side for `8` / `9`). With the rule `theeder_summon_mid_cast` reads `.867` (`.857` without) and `orb_summon_mid_cast` `1.0` (`.995`); it takes
`shiny_refactor_gimard_levelup`'s `camera` down a step while it also seats the cast's target, which the cast has turned.
- **Defeat tint.** A body whose tint state `+0x21C` is the defeat fade takes its
  colour lanes `+0x04` (a `:d<hex>` field). A monster killed earlier has stepped
  them to black and is no longer drawn; without the field a `0`-HP body with
  resting lanes stands in the frame (`noa_levelup_banner`'s results camera sits
  inside the dead Gobu Gobu).
- **A flash still draining.** The cue-group expander `FUN_801E22C8` stamps a
  body's tint blend `+0x0C = 0x2000` beside a non-neutral colour word
  (`0x801E24EC..0x801E24F0`), and once the lanes are home the tint state
  machine drains it `0x20` a vsync. While it is non-zero the tint pass
  `FUN_8004A908` weights the body by it instead of the distance fade
  (`0x8004AA04`), and with neutral lanes that is the body's own colour, so a far
  body draws undimmed. When the flash fired is the replay's own timing, so a
  seat in that phase (`+0x21C == 0`, `+0x04` neutral), party or monster, takes
  its blend, less the display lag's drain (`LEGAIA_SEAT_TINT_BLENDS=slot:blend[:lanes]`,
  `World::seat_battle_tint_blend`). Before that the lanes ease home by `8` a
  vsync under the stamped blend, and a seat still easing takes them taken back
  the same way, over the replay's own ease where its flash fired at another
  time: `battle_menu_rugi_barra_retail`'s Vahn glows yellow at
  `743 / 743 / 280` of a stamp `1023 / 1023 / 0`, and Koru after Gala's
  Lightning Storm holds `0x1A8 / 0x1A8 / 0x357` where the screen, six vsyncs
  back, drew `0x178 / 0x178 / 0x387` (the replay stood at `0x190`;
  `koru_pre_*` `.9196` to `.9988`, a sweep of the lag reading `.9274`, `.9988`
  and `.9470` at `4`, `6` and `8`). Monster seats draining a hit's blend take
  it the same way (`battle_jou_zenoir_v3_strike` `.9119` to `.9996`,
  `koru_*_mid_cast` `.925` to `.975`..`.987`). `taiku_topaz_pre_hyper_heal` holds `0x17C0`
  on all three seats and reads `.991` to `1.0`, `rugi_berserker_3_pre_spore_gas`
  `.994` to `1.0`. On `battle_taiku_topaz_hyper_heal_mid_cast` (`.988` to `.977`)
  retail draws far Vahn with the near-camera ghost's mode bits, which the
  engine's frame does not raise, and undimmed he stands out brighter than the
  dimmed body did. This is a harness seat.
- **A bystander dim still easing.** A clip commit whose header byte `+0x87` is
  set raises the dim arm (`+0x21C = 1`) on every live body but the actor and
  its target (`FUN_8004E13C`), and `FUN_80050120`'s arm 1 eases the lanes
  toward `0x20` a channel at scale `4` under weight `0x1000`: `32` lane units a
  vsync. How long ago that commit ran is the replay's own timing, so a seat in
  the arm takes its lanes walked back the display lag toward the neutral
  `0x200` (`LEGAIA_SEAT_DIM_LANES=slot:blend:lanes`, `World::seat_battle_dim`,
  `ram_read::displayed_dim_lanes`). A walk that reaches neutral exactly puts the
  commit on the lag's edge, where the frame may predate the dim, and seats
  nothing. A walk that runs past it puts the commit after the displayed frame,
  which drew the body undimmed: the seat stands it in the decay arm with its
  lanes home and no blend (`DIM_PREDATES_BLEND`).
  `battle_nilboa_aluru_v2_aluru_cannon_mid_cast` holds its two ghost Alurus at
  `0x180`, four vsyncs of dim, behind a longer lag; the state's older ordering
  table (`ot-soft`, record 1) draws their packets in their own colours
  (`0x808080`, `0x4F794F`, `0x497949`: the green-lit ribbons) where the RAM's
  record 0 draws the dim's flat `0x606060`, which the replay had drawn too.
  Seated undimmed it reads `exact` `.8741` to `.9634` and
  `battle_map01_frog_strike` `.9728` to `.9956`. `battle_ropeway_orb_heal_mid_cast` holds `0xC0` on the three party
  seats and its displayed table ghosts Vahn and Gala in a flat `0x4F`: seated
  seven vsyncs back (`0x1A0`) it reads `exact` `.8850` to `.9917`,
  `battle_cave01_theeder_thunderbolt_mid_cast` `.9649` to `.9999`,
  `battle_dolk_drake_ghost_windhash_mid_cast` `.9909` to `.9993`, and no other
  battle still moves. `LEGAIA_DIAG_S4_NO_DIM_LANES` turns it off.

### HUD glides the capture had landed

The battle HUD's plates rise over sixteen vsyncs from the action seed
(`FUN_801D9BBC`'s records at `ctx[+0x11B4]`; a landed record reads
`total == 0`). A seat placed on its captured ground skips the approach retail
spent that time on, so a drive can reach an attack capture's phase with the
engine's plates still mid-rise while retail's had long since landed
(`battle_gaza2_park_0x19_summon_melee`, `player_steal_skeleton_pre`).

- **All landed.** When every retail record has landed, the image child lands the
  engine's at the capture (`LEGAIA_SEAT_HUD_GLIDES_LANDED`,
  `BattleState::land_battle_hud_glides`).
- **Still in flight.** A record in flight seats its widget instead
  (`LEGAIA_SEAT_HUD_GLIDES`, `World::seat_battle_hud_glide`, the cluster's age
  on the host's HUD). Its target seat (`+0x04` / `+0x06`) names the widget:
  `(16, 12)` the actor plaque, `(16, 192)` the readout bar, another seat on the
  bar's row the target plaque, `x = 168` the combo cluster's anchor. Its
  `elapsed` byte, less the display lag, is how far the displayed frame shows it
  (`FUN_801D9BBC` adds the frame step a pass, so the byte counts vsyncs).
- **Closing.** The Done band's closing glides land off screen: `(16, -26)` the
  actor plaque, `(16, 234)` the bar (or the AP bar beside an AP plate on
  `(328, 172)`), another `x` on row `234` the roster panels
  ([battle-hud](../subsystems/battle-hud.md#action-phase-records)). They
  belong to the action before the capture's, which the replay reached on its
  own history, so the child also names what they carry
  (`LEGAIA_SEAT_HUD_CLOSE`, `World::seat_battle_hud_close`): the finished actor
  `ctx[+0x13]`, still set through the next actor's `0x0A`, and the bar's member
  `ctx[+0x20]`. This is a harness seat. The three `*_pre_*` monster-cast states
  it moves read their bottom rows off it (`noaru_barra_v2_pre_multi_cutter`
  `.884` to `1.0`); the two Slippery states, whose replay ends on the same
  Spirit turn retail's did, gain theirs from the game-side close alone.
- **The combo cluster leaving.** The `0x51` close sends the cluster's anchor
  (record 80) back from `(168, 168)` to `(328, 168)`, and the readout pass
  `FUN_801E805C` draws the cluster off it while `ctx[+0x271]` is non-zero
  (`0x801E88E0..0x801E88E8`): `DAMAGE` on a hit count `ctx[+0x273]` of one,
  `HIT` / `TOTAL` otherwise, over the value `DAT_8007BD14`. The glide outlives
  the action, so the next actor's `0x0A` still shows the label leaving at the
  right edge, and a replay that starts on that actor never counted the hits.
  The child names them (`LEGAIA_SEAT_COMBO_CLOSE=hits:total`) and seats a
  closing cluster on the glide's elapsed. `deene_ironman_pre_jagged_earth`
  reads `.994` to `1.0`, `taiku_thermo_pre_void_accessories` `.992` to `.999`,
  `chitei2_kemaro_v2_pre_lava_breath` `.979` to `.988`. This is a harness
  seat.

**Landed on the frozen pass.** A table that reads every record landed is not
proof the frame on screen shows them landed: the displayed frame is two frame
steps older than the RAM. The stepper retires a record by clearing `total`
alone and never writes the snap's `elapsed`
([battle-hud](../subsystems/battle-hud.md#a-retired-record-keeps-its-last-elapsed)),
so a retired record still names its target, its start and the `elapsed` of
its last in-flight pass. The two ordering tables decide whether that pass is
the older table's: the table being built draws the widget at rest, the older
one draws its sprites displaced by exactly the glide's offset at that
`elapsed` (`total` bounded by the snap rule to `elapsed + 1 ..= elapsed +
step`). A record two or more sprites confirm is seated at that `elapsed` less
one frame step (`landed_glide_pool_seats`), on top of the landed seat.
`delilas_gi_spirit_artifact` reads plaque, AP bar and AP plate retired at `13`;
the older table draws the plaque eight pixels above its seat, the bar eight
below and the plate twenty-three right - thirteen of sixteen - and the frame
on screen shows ten (`0.763` to `0.893`). `battle_noa_miracle_art_combo`'s
plaque and bar are the same case (`0.892` to `0.964`). A record both tables
draw at rest landed before the older table was built and stays landed; the
one capture the tables cannot place is one saved on the pass right after the
landing pass, where the displayed frame still shows the last in-flight
`elapsed` and both tables draw the rest seat.

The yaw counter places that capture for the two widgets the action seed
raises on the Attack arm's pass (`attack_arm_glide_seats`). The seed stores
state `0x14` and the counter's `0x200` rung and raises the readout bar for a
party target on the same pass (`0x801E2F14..0x801E2F44`), the actor plaque
opening beside it; every later pass adds its step to each `elapsed` and
drifts the counter by `(step * 4) / 3` (`0x801E29E4..0x801E2A24`). So in the
approach and strike states (`0x14`, `0x19`, `0x1E`) the counter's distance
from the rung counts the passes since the raise, walked back over the
history's steps, and the frame on screen drew both at the elapsed those
passes less the newest two had built. `battle_nilboa_aluru_v2_strike` reads
the counter at `0x212` (nine step-`2` passes), bar and plaque retired at
`14` with both tables at rest, and the screen shows them six and five pixels
short of their seats (`0.865` to `0.988`).

A cast's seed raises the same pair off the seed's own rung. Every seed clears the
glide table and stores the counter's `0x800` rung in that call's delay slot
(`0x801E2CEC..0x801E2CF8`), and only the Attack arm overwrites it with `0x200`. A
`--watch` film of Gomboo's Steal reads records `0` / `1` cleared and spawned on the
seed pass and retired eighteen vsyncs on in `0x6E`, so
`battle_map01_gomboo_steal_mid_cast`'s counter `0x81C` (seven step-`3` passes) places
the three-pixel shortfall the screen shows on the last in-flight pass. The engine's
replay raises them on its own seed and its frame already draws them on retail's rows.

A Spirit / Item band and the capture-class band time their plaques off the
backdrop weight instead (`spirit_band_glide_seats`). The band's pre-arm (or the
capture route's cast begin) raises the action latch `ctx[+0x243]`, and from
that pass the depth-cue pass `FUN_80050120` adds `step << 6` to the backdrop
pair's `+0x78` while the plaques rise over the same vsyncs:
`battle_jou_vera_v3_heal_mid_cast` holds both plaques in flight at `15` beside
weight `960`, fifteen vsyncs. `battle_deene_garnet_heal_mid_cast` is the case
the tables cannot place: both plaques retired at `13`, both tables drawing them
at rest, weight `0x500` (twenty vsyncs: the `13`, its step-`3` landing pass and
the step-`4` pass the capture froze in). The weight less the display lag is the
rise's age on screen, and a weight on a ceiling seats nothing. The captures it
moves: `battle_deene_garnet_heal_mid_cast` `.941` to `.990`,
`battle_jou_spoon_v3_hyper_heal_mid_cast` `.948` to `.988`,
`battle_bubu2_wailing_bird_power_up_mid_cast` `.940` to `.997`. It is a
harness seat: the replay's own `0x3D` waits out a longer idle than retail's, so
its plaques have landed.

The roster panels a monster's party-wide seed raises (records 6 / `0x4E` / `0x4F`,
seat B row `168` from `234`) open on the actor plaque's pass, so the same seat
times them; inside an action the image child lands a `(x, 168)` seat on the
action's panels glide rather than the round prompt's. The game-code half is the
glide itself ([battle-hud.md](../subsystems/battle-hud.md)):
`battle_nilboa_koru_dead_end_crisis_mid_cast` reads `.933` to `.998`, the panel
nine rows short of its seat on both sides.

A Spirit turn's AP bar and AP plate are seated by value as well as by glide
(`LEGAIA_SEAT_SPIRIT_GAUGE`, `spirit_gauge::retail_spirit_gauge`): the bar's
width off its widget's `+0x0E` (taken back across the display lag while the
band grows it past the AGL seed) and the plate's value off its `+0x10`. A
replay reaches the band with its own sizing
(`delilas_gi_spirit_distortion_v3`: the engine's bar drew some sixty pixels
short of retail's `199`).
The seat holds past the band too: the teardown's mode-`1` close keeps both
records (seats swapped) on the widgets into the next action's `0x0A`, and which
member's Spirit turn closed last is the replay's turn order, not retail's. The
pre-cast stills `chitei2_cort_pre_mystic_circle`,
`nilboa_rock_lizard_pre_earthquake` and `rugi_rogue_pre_rogue_wind` drew
another member's bar (`283` / `263` / `260` against retail's `262` / `282` /
`227`) until the closing widgets were read as well.

A menu capture can be younger than the display lag outright.
`arts_input_start_gala_nail` was saved on the pass that pressed `Command`: the
RAM holds the arts entry `0x50` with every glide record at `elapsed 0` (the
`Auto` / `Command` chips leaving from their rest seats, the directional chips
arriving), while the frame on screen is still the `Auto | Command` prompt at
rest. When the table holds records and each one's `elapsed` is under the
display lag, every glide was spawned after the displayed frame was built, so
the image child drives to the surface before it - the prompt `0x78` under
Select Attack `0` (`RetailBattle::displayed_menu_flow`, `image_drive`) - and
lands its glides. The `phase` channel still scores the RAM's `0x50`.

The second limit: a replayed cast or strike reaches its phase on its own
clock, which the raise does not share:
`nivora_duel_mid_blazing_slash` holds plaque and bar ten vsyncs into the raise
(six on screen), and `battle_melee_hit_spark`'s cluster is twelve vsyncs into
its slide (eight on screen), which leaves it off the right edge.

### An open arts list

An arts-entry capture with the Triangle list open (menu flow `0x50`, list bits
`0x801F4E09 & 0x81 == 0x81`) seats the engine's entry on retail's page
(`_DAT_8007B458 / 5`) and slide counter (`0x801F4E0A`):
`LEGAIA_SEAT_ARTS_LIST=<page>,<slide>`, `BattleState::seat_arts_list`. The drive
reaches the entry but presses no Triangle, so without the seat the frame shows
the list closed. The `arts_list_*` states were played forward from the
`arts_bar_*` ones on the retail disc by
`scripts/pcsx-redux/autorun_arts_list_capture.lua`, pad only.

### A push the capture already holds

A capture inside an action stands its combatants where that action had already
moved them - a target shoved back by its hits, a member knocked down by a
spell. The drive replays the action from that ground, so every push lands twice
(`battle_gimard_tail_fire_a`'s Vahn ends `129` units behind his captured pair,
and the framing that follows him loses Gimard off the frame's edge).

No word in the capture holds the ground the action started from, but the
engine's own replay measures the push:

1. A driven action that reaches its phase is run once more on the same stream
   from `captured - drift` (`RetailBattle::undrift`, any axis moved by at least
   `UNDRIFT_MIN`).
2. The second run is kept when it stands the placed combatants at least
   `UNDRIFT_MIN` nearer their captured pairs than the first
   (`ground_residual`). A few units either way is two replays of one push,
   and a separation push makes that common: `FUN_80050BB8` pushes a pair
   until it stands outside `(r_a + r_b) / 6` wherever it started, so seeding
   the pair back only walks it further off and the residual wanders round
   after round. `battle_bylon_theeder_v2_thunderbolt_mid_cast`'s Theeder and
   Gala read `60`, `58`, `62` and `50` over the rounds, and the last moved
   Gala `35` units, which shifted the prompt framing's box the displayed
   walk starts from (`image` `.948` to `.999`, harness-only).
3. The acting seat's own drift is its approach, whose direction is the heading
   every framing case subtracts, so it is tried under two rules
   (`UndriftActing`). Under the first a seat that walked moves with its
   **target's** drift (the pair keeps the first run's geometry) and a caster
   that stood stays put. Under the second it moves back by its **own** drift
   like everyone else.
4. A replayed push depends on where it starts, so one step back can still
   stand a combatant short. The own-drift rule is re-run on each run's own
   drift (`captured - drift` again) for four rounds and keeps its nearest
   run. A round that lands further off does not end the iteration: the push
   is not monotone in where it starts, and with the attacker's in-range
   back-off `noa_levelup_fight_pre`'s second round lands `396` units further
   off than its first while a later one lands nearest. The own-drift run, like
   the target's-drift one, replaces what stands only when it stands the fight
   at least `UNDRIFT_MIN` nearer.
5. A capture past the end signal is not re-run: the win pose's own travel is not
   a push the capture holds twice.

The second rule is what `rim_elm_gimard_seru_capture_before` / `_after` need:
Vahn ends his swing `108` units off the pair his target's drift names, and
the yaw his heading feeds read `82` off with it.

### A recentre the capture already holds

Every action's seed recentres the formation ([`FUN_801EFE44`](../subsystems/battle-action-helpers.md#fun_801efe44---the-action-seeds-formation-recentre)) on the ground it stood on **before** the action moved anyone. A capture holds only the ground after, and the recentre's result depends on the formation's shape, not on where it starts - so replaying it over the captured shape places the fight where retail never stood, and the undrift passes cannot take it back (`horn_summon_mid_cast`: the stager had walked the party to `z = 400`, and the replayed recentre threw the whole fight back about `600` units).

A seed that places ground therefore holds the seed recentre for the fight (`BattleState::seed_recentre_held`, raised by `apply_bar_seeds`, so the image child holds it too). The make-way step is a push like any other and stays with the undrift.

The same holds for the round start's squash and recentre (`FUN_801D388C`, `World::normalize_battle_formation`): the capture's round began on it before the actions that left the captured ground, and replayed over that ground it boxes a formation the round's strikes have already pulled out of shape. `cort_evolved_card_pre_doomsday` (Gala's strike on Cort, Cort `425` units up the field) stood every combatant about `(-100, +360)` off its captured pair, which no undrift pass can take back since the shift depends on the shape alone. The held recentre covers both.

A driven capture of a strike also replays rounds its history did not, and every walk and push in them carries the formation further off (`battle_chitei2_gilium_strike`'s drive ran four rounds and stood the party up to `2000` units from its pairs).
Retail's own action seeded on the ground the capture holds: state `0x0C` recentres the formation so an Attack's target sits on the origin, and the capture's target reads `(0, 0)`.
So each time the capture's acting seat seeds an action, the engine stands every other combatant back on its captured pair (`BattleState::capture_reseat`, armed by `legaia_engine_capture::bar_seeds::arm_capture_reseat` on both sides; `LEGAIA_BATTLE_RESEAT` for the image child), and the action plays from there.
A melee capture's bystanders already hold state `0x14`'s [make-way step](../subsystems/battle-action-helpers.md#the-make-way-step-state-0x14-and-the-sm-tail), so the replayed step moves them that far again: `battle_map03_moldy_worm_strike`'s three bystanders end a whole step, `(-48, -192)`, past their pairs (the capture's headings `ctx[+0x6E6 + i*2]` all read `0x8A8`, the engine's own, and its countdown `ctx[+0x6D6]` reads `0`).
The ground snap stands them back at the phase, so no frame shows it. Standing them back by the step at the re-seat instead moved no image score, and it changes the drive the image child replays: `battle_noaru_gilium_lv2_strike`, `battle_jou_kemaro_v3_strike` and `battle_korb2_ghost_knight_strike` lost their gates until the child stood them back too, and then a moldy-worm child drew the Acid Slime twice.
The attacker is not stood on its captured pair: that is where its walk ended, and the walk is what the action's yaw counter `ctx[+0x6DA]` clocks (`battle_korb2_medusa_strike` holds `664`, about `75` step-`2` passes past the Attack arm's `0x200` rung, `0x801E2F20`). Stood there it arrives at once, the counter short by the whole walk; left on the replay's ground it walks from wherever earlier rounds put it - `battle_korb2_medusa_strike` came in from behind the party, and the case-7 yaw, `counter - heading`, framed the strike from the far side. The case-7 camera read `0.875` on nine monster-strike states for that reason.

So a monster-melee capture also places the walk's start (`BattleState::capture_approach_yaw`, `RetailBattle::capture_approach_yaw`; `LEGAIA_BATTLE_APPROACH_YAW` for the image child). A monster's counter after the Attack arm has one rung, since the swing-clip re-seed is a party seat's (`FUN_8004E13C`, gated on `ctx[+0x13] < 3`), and it climbs `max(1, 4 * step / 3)` an SM pass. The walk is a straight line: every approach pass re-faces the attacker onto the target's live pair (`0x801E32EC..0x801E3318`), and its root motion runs along that heading. So retail's start lies on the ray from the target's captured pair through the attacker's, as far back of the strike pair as the walk covers in the counter units from `0x202` to the arrival:

| Step | Where | What |
|---|---|---|
| arrival reading | harness | the capture's counter less the passes since the walk ended: the accumulator dates the strike clip the capture sits in (`8 * step` a framing call), plus the arrival pass and the loop's first |
| seed `0x0C` | `World::stand_capture_attacker_off_reach` | stands the attacker on the ray, back by the tag-`1` walk entry's speed (`FUN_80050E2C`'s fallback at `0x801E32B0`; `speed * scale / 8` a vsync) times the counter units to arrival, so the bystanders' make-way at `0x14` reads its path and `0x14`'s in-reach shortcut (`0x801E320C`) cannot skip the walk |
| first walk step | `World::seat_capture_approach_start` | re-seats it on the ray from the counter it walks off, now that the playing clip's speed is known |
| walk phase | `World::seat_capture_walk_phase` | on a capture still on its walk, stands the walk's cursor where it reaches the RAM's on the capture's counter ([the walk phase](#the-walk-phase)) |

Only a walk onto the capture's own target is placed, so the replay's earlier attacks by the same seat walk from where they stood.

#### The walk phase

A capture still on its walk in `0x1E` holds its swing staged behind the walk (`+0x1DC =
3`): the arrival staged idle under bit 0 (`0x801E35BC..0x801E35C8`), the loop its swing
under bit 1 (`0x801E3758`), and a walk entry carrying the `+0x76` lock refuses both cuts
(`0x80047940..0x80047948`), so the walk's natural end commits whatever is staged
(`0x80047B54`). Where the walk's cycle stands at the arrival therefore decides the
swing's pass, and the counter alone does not place it: the replay's walk runs from its
own commit. `battle_map02_mad_ogre_strike`'s replay arrived on its walk's last pass,
committed idle with the arrival and its swing a pass later, before the gate, where
retail's Ogre walks ten more passes with the swing staged. So the first walk step also
stands the walk's cursor where, a pass at a time, it reaches the RAM's node cursor
(`RetailBattle::caster_cursor`) on the pass the counter reaches the capture's
(`CaptureApproach::walk_phase`, the `:yaw:cursor` tail of `LEGAIA_BATTLE_APPROACH_YAW`).
A cycle is whole passes: the re-commit zeroes the cursor (`sh zero,0x68` at
`0x8004B068`), so Mad Ogre's `320`-sixteenth walk at `24` a pass cycles on `336`. A
harness seat.

Three gates keep the drive on the captured swing once the walk is right. A capture still on the walk clip in `0x1E` (`king_frog`, `twin_tomb`, `warhalf`, `warman`) is placed by the counter, not the accumulator (`ActionSteer::walk_clock`).
A walk-clip capture saved on the arrival itself, the cursor `ctx[+0x15]` still `0`, is the exception (`ActionSteer::arrival`): the poll `0x19` has just stored `0x1E` with idle staged, and a one-swing stream's first loop pass stages its byte and leaves for `0x1F` together (`0x801E3734`, `0x801E3998`), so the state lasts one pass. A replay whose walk was shorter arrives with its counter short of retail's and is past the state before the clock is due, so the gate is that pass and the counter is pinned to retail's word there.
Its walk start takes the RAM's counter as the arrival reading: the table on that pass is the approach's case 6, which `0x19` armed on its way out, not case 7's ladder, so `strike_passes_off_table` reads no pass count off it. Read off the ladder, `battle_nilboa_lucifer_strike`'s arrival came out `530`, the replay walked four passes from `z = 600` and reached the gate mid-glide from the earlier actor's framing (`camera` `.845`); retail's position ring `+0x4C` shows a 27-pass walk at `48` units a pass from `z = 1600`, the ring jumping `800` units back from its seat at the clip boundary before it (the cursor ring falls from `112` to `0` on that slot). Seated on the counter `568`, the replay's walk runs to retail's arrival reading and its camera lands on retail's (`camera` `.845` to `1.000`).
A capture on the same arrival pass whose staged idle has already committed (cursor `0`, accumulator `0`, clip `0`) is not a walk-clock capture, but its counter is the walk's last reading too, where the accumulator rule adds the arrival pass and the loop's first (`RetailBattle::arrival_pass`).
On that pass the table was armed before the body moved: the poll's case 6 runs ahead of the pass's anim tick, which cuts the walk clip and steps the attacker back off the arrival, and ahead of the pass's re-face. So the endpoint frames the attacker's position-ring slot `1`, not the RAM's live pair, on the heading the pass before left, which the table names (`counter - yaw`, plus the half turn on style bit 0): `battle_geremi_spikefish_strike`'s table ends on `(-188, 321)`, its ring slot `1`, where the RAM holds `(-219, 417)`.
The headless framing endpoint is read with the attacker seated there (`RetailBattle::arrival_arm_snaps`), then the bodies stand on the RAM's ground.
The arm read the counter the RAM holds (the poll drifts it in its prologue and arms after), and the probe may stand a rung on, so the endpoint takes the difference back (`battle_map01_hornet_strike`: `588` against `584`, `camera` `.993` to `1.000`).
Its focus is the law's arm on that seat outright: carrying the replay's own
endpoint by the snap's move kept wherever the replay's walk ended, which can
stand off retail's ring slot across the walk (`battle_nilboa_lu_delilas_strike`
`-14` where retail's slot reads `0`, and some forty arrival-pass strikes `9` to
`15` units off on one axis); on the law's own arm the live focus is retail's. Placing the walk on the counter alone cost the states whose endpoint the step-back moved furthest (`battle_tunnela_mad_bird_strike` `.996` to `.981`, `battle_geremi_spikefish_strike` `.999` to `.989`); with the arm seat every arrival-pass strike in the corpus reads `camera` `1.000` (`battle_garmel_zeto_strike` `.988` to `1.000`). Case 6 frames the live pair itself, so the seat moves no body pair: seated through the body pair the replay's pose centroid put Gimard's endpoint `43` units off retail's.
The displayed frame of such a capture stands two passes back on the walk, and each of those passes re-armed case 6 on the walker's live pair a ring stride further back: the arm of pass `k` back read ring slot `k + 1` (`arrival_end_shift`).
Walked back against the RAM's endpoint alone, the frame stands short of a camera that was chasing the walk (`battle_map02_lip_kid_strike` draws focus `(255, 687)`, ring slot `1` its endpoint `(83, 224)`); walked back against the walker's slots it draws `(243, 657)`, and the near body that seemed a few pixels off sits on retail's. `image` rises `.890` to `.980` there, `battle_retona_lip_king_strike` `.904` to `1.000`, `battle_map02_death_wings_strike` `.888` to `.993`, `battle_deene_lapis_strike` `.897` to `.961`, `battle_garmel_zeto_strike` `.932` to `.990`; of the arrival-pass strikes only `battle_town01_queen_bee_strike` moves the other way, one block (`.998` to `.997`).
The walk back steps those passes on the frame history's step, so it takes the shift only where the older ordering table's floor confirms that step (`arrival_end_shift_confirmed`). The floor scores each candidate step on its best yaw within `8` units of the walk back's own (`OLDER_TABLE_YAW_SLACK`): the step is how far the walker moved the table, and the yaw's endpoint moves between passes on its own clock (the counter's drift, the re-face), which the one-pass walk back does not model.
Held to the candidate's yaw, those few units outweighed the focus: `battle_cave01_theeder_strike` (history `2`) has an older table that fits the step-`2` walk back (focus z `466`) at `0.73` px on a yaw `4` units short of the RAM's, and `1.27` px on the RAM's yaw, where step `3` read `1.21` and refused the shift.
Confirmed, its two passes walk back against a shift of `56` to focus z `520`, where a sweep of the displayed focus z reads best (`518..=522`); `image` `.974` to `1.000`, `battle_nilboa_lucifer_strike` `.990` to `.999`, `battle_noaru_songi_strike` `.957` to `.962`, and no state falls.
The arrival pass also comes with the walk clip still running: the staged idle has not committed (all three clip-record slots on the walk, `+0x1D9` the walk), the cursor ring still steps along the walk, and the table is still case 6's on ring slot `1`, so the passes back chased the walker the same way. `battle_ropeway_curry_devil_strike` frames `(51, 276)`, slot `1`, with slot `2` at `(64, 347)`; walked back against the RAM's endpoint alone its whole floor and backdrop stand two to five pixels off retail's, the 3D scene shifted against an exact HUD (`image` `.933`), and against the walker's slots it reads `.999`. `battle_balden_verial_strike` rises `.930` to `1.000` and `battle_nilboa_gi_delilas_strike` `.829` to `.885`; no other state moves.
What `battle_nilboa_gi_delilas_strike` parted on next was the stage's nearest stalagmite at the top right, which retail draws about a quarter brighter than the replay did and a few pixels left. It is stage geometry, not an effect part: the state's actor lists hold no live move-VM part (tick `0x80021DF4`), and the pillar's packets in RAM are opaque `GT4`s on tpage `0x0D`, CLUT `0x77C2`. Their vertex colours differ between the state's packet buffers (`0x3C3C3C` / `0x525252` in one, `0x444444` / `0x5D5D5D` in the next), so the shade is the depth cue of the pass the camera sweep stands on.
The whole backdrop, not the pillar alone, read about a fifth darker in the engine (the far wall and the mist too, the floor and bodies equal), and the backdrop pair's `+0x78` weight said why: the state's RAM holds `1472` on both records (latch `ctx[+0x243] = 1`, step `3`), the replay held `1792` at its gate.
The latch is not raised early. The walk clip's commit raises it (`FUN_8004E13C`, `0x8004E2C0`) on the pass that zeroes the close-up accumulator, and both clocks run `step` a pass from there ([the latch](../subsystems/battle-stage-camera.md#near-colour-and-depth-cue)), so retail's `1472` and its accumulator `184` both say `23` vsyncs of walk, and its walk cursor `184` agrees.
The replay walked `28`. The counter climbed `28` units over the walk on both sides, but retail's frame history reads four step-`2` passes and then five step-`3` passes (the walk toward the camera costs `541..563` hsyncs a frame against `360..460` before it), and a step-`3` pass climbs `4` units in three vsyncs.
The replay ran every pass on the default step, so the walk-start seat turned the units into `28` vsyncs of distance and the walk took fourteen passes.
The walk-start seat (`World::seat_capture_approach_start`) now takes the ring's own steps for a walk still on its clip at the capture (`CaptureApproach::ring_steps`): the newest passes whose increments add up to the units left are the walk's, the attacker stands back by their vsyncs, the cursor by their advances, and the passes run on those steps.
The replay then reaches its gate on retail's weight, accumulator, counter and cursor together (`image` `.929` to `.999`, `camera` `1.000` held). A harness seat: the default step pin is the drive's, and what the engine's own frame pricing makes of that walk is the frame-cost model's question.
The counter's reading comes off the tween table, since the accumulator counts from the walk's last loop re-commit and says nothing of the arrival. Case 7 aims `0x700` under the approach's case 6 and re-arms `ceil(gap / 0xC)` every pass, so the increments fall on one ladder (`150`, then by the step) and the table's increment names how many passes have run (`strike_passes_off_table`): `battle_nilboa_warfish_strike` sits on the first at accumulator `288`, `battle_map02_poisonous_worm_strike` on the second at `384`.
The arrival's idle stage rides the `+0x1DC` bit-0 cut, a walk entry carrying the `+0x76` lock refuses it (`0x80047940..0x80047948`), and the walk plays on until its natural end, restarting the accumulator at each loop re-commit (the [commit](../subsystems/battle-action.md#the-locked-walk-at-arrival)); the engine's clip age leaves those re-commits out.
The image child stands such a walker on the displayed frame's ring pair and seats its walk cursor at the displayed frame, as it does a struck body: the walk carries it `speed * scale / 8` a vsync, two game frames of which separate the screen from the RAM (`battle_korb2_warhalf_strike` `image` `.812` to `.824`, `battle_tunnelb_warman_strike` `.759` to `.801`).
Its camera is walked back against the endpoint each earlier pass chased: case 7 focuses the midpoint of the two body pairs, and the pass before the RAM's framed the walker's pair one ring slot further back (`walker_end_shift`, the position ring's slot `2` with the pose at the cursor ring's slot `2`, against slot `1`), so its focus endpoint stood half the walk's step from the RAM's.
The return state `0x20` re-arms the same way on each held pass, and when it arms case 8 (a knocked-down or dying target) the focus is the target's pair alone, so the pass before stood the target's whole step back (`return_target_end_shift`; a film of Gala's Flying Knee holds the endpoint on the target's pair at every return pass).
Case 8 copies the target's held pair into the endpoint, so the endpoint is the pair the RAM's arm read; ring slot `1` stands in for it where it decodes, and where that slot ran into its own loop (its decode blends toward the clip's first frame) a target at rest since names it by the endpoint itself. Both cases build the table on the action shots' divisor (`li a3,0xc` at `0x801D67CC` / `0x801D6EF0`), so the return state walks back on `0xC`, not the largest increment's own estimate. `minigame_muscle_dome_retail_tornado_flame` holds both: Red Piura's slot `1` decodes `781` against an endpoint of `957`, and the estimate read `7`; its displayed focus z stands on `940`, not `931` (exact `.513` to `.992`).
The child, standing the walker on that slot, tests its framing against that endpoint rather than the RAM's (`RetailBattle::displayed_cam_end`), and every focus component takes the walked-back pose (`battle_retona_king_frog_strike` `.928` to `.984`, `battle_tunnelb_warman_strike` `.813` to `.848`, `battle_korb2_warhalf_strike` `.824` to `.846`).
The strike loop's first arm chased another yaw. Case 7 subtracts the heading the pass before wrote, the loop re-faces onto the target's **body** pair and the walk states onto its **live** pair (`0x801E3568..0x801E3588` against `0x801E36F0..0x801E371C`), so where the frame on screen stood one arm into the loop (`walk_heading`), the walk back runs against that endpoint rather than the RAM's, and the body draws on the walk's heading.
A monster whose nearest ring slot is `2` is that case: Warhalf's yaw `795`, where the RAM's endpoint gives `759`, on heading `1836` for the RAM's `1730` (`battle_korb2_warhalf_strike` `image` `.845` to `.971`, `battle_tunnelb_warman_strike` `.848` to `.982`, `battle_map02_mad_ogre_strike` `.984` to `.994`; a yaw sweep of the Warhalf child reads `.729`, `.845`, `.938`, `.785` at `700`, `759`, `800`, `850`). Nearest on slot `3` is a pass later and takes no shift: `12` units of it read `battle_noaru_gilium_lv2_strike` `.904` to `.585`.
A walker the `+0x76` lock keeps on the walk clip is the exception: its loop passes back it off the target a ring step at a time (`battle_geremi_ogre_strike` stands `304`, `317`, `330` off on slots `3`, `2`, `1`), so nearest on slot `3` its displayed frame is still the walk's last pass and takes the shift. A yaw sweep of the Ogre child peaks at `190` where the RAM's endpoint gives `168`; the walk back on the shift lands on `189` (`image` `.878` to `.999`, `battle_vozz_twin_tomb_strike` `.957` to `.997`, `battle_map03_dark_ogre_strike` `.988` to `.999`, `battle_tunnelb_gel_frog_strike` `.991` to `.998`).
So does a walker whose RAM pass has just committed its swing while the clip-record ring (`+0x234`) still holds the walk's record on slots `1..=3`: the displayed frame's pass ran the walk (`battle_map03_moldy_worm_strike`, swing clip `5` on the RAM's pass alone, yaw `1429` to `1438`, `image` `.941` to `.999`). An arrival off the walk clip, its record changed by slot `2`, keeps the RAM's endpoint: Gilium's and `battle_korb2_medusa_strike`'s children peak on it.
A monster strike-clip gate also takes the strike cursor `ctx[+0x15]`: a stream whose AI rolled a longer queue plays the captured clip as a later swing (`battle_noaru_gilium_lv2_strike`, retail's first swing `0x08` against the engine's `0x07` then `0x08`). And a state the engine left past retail's age unreached is not re-run on its last tick: it missed another gate, a different swing.

Case 7 arms (`0x801E36E8`) before the pass re-faces the attacker (`sh v0,0x46(s3)` at `0x801E371C`), so retail's endpoint subtracts the previous pass's heading while the capture holds this pass's. Within `8` units the snapped probe's yaw endpoint is taken as retail's (`ground_snap::strike_heading_target`): `battle_map01_gobu_gobu_strike` probes `2944` against retail's `2941` on the captured words.

A magic band shot lags the other way. `0x2B` arms it once, so its table holds that pass's counter where the probe reads the RAM's, which has drifted since: within the same `8` units its yaw endpoint is taken as retail's too (`battle_garmel_songi_hyper_wave_mid_cast`, endpoint `3121`, probe `3124`, three passes in).

Which steps those passes ran on is the close-up accumulator's to say. Each `0x2B` pass adds `8 * step` of its own step, so the passes since the clip commit sum to `ctx[+0x87C]`. Where they sum to it only on the history entries past the newest, the newest names the pass to come, and the displayed frame is walked back on the older two (`frame_step::magic_band_older_steps`). Songi's capture reads `48` over `3, 2, 2, 2`: walked back two step-`2` passes on the shot's own divisor it stands at yaw `3971`, TR z `5066` (`image` `.779` to `.990`), where two step-`3` passes overshot onto the shot's origin.

A capture one pass younger holds no framing of case 7's at all on its screen. The walk's next pass commits the arrival's idle stage at cursor `0`, its walker step still runs on case 6's table, and only then does its SM pass arm case 7. So a capture on the commit's next cursor (clip-record ring `+0x234` slots `0` and `1` alike, slot `2` the walk) has walked one pass on case 7's table, and the frame two passes back predates it.
Case 7's `0x700` unwrap makes that table's increment large, so walking both passes back along it lands hundreds of units away: `battle_map01_gomboo_strike` stood on yaw `896` where the frame shows about `290`.
The walk back takes the case-7 pass and then steps away from case 6's aim on that walk's last pass (`walk_arm_prior_end`: `counter - heading` with the style's half turn, on the heading stored the pass before; the focus on the walker's live pair, ring slot `2`).
It is a reading of the frame on screen, not a capture fault: these states are as faithful as those a pass older.
A walk the `+0x76` lock keeps running makes no such commit, so there the arrival is the walker's nearest ring slot, and it counts only while one pass back along case 7's table still stands within a table step of case 6's aim (`battle_nilboa_warfish_strike` `2` units off, `.628` to `.992`; `battle_korb2_warhalf_strike`, a pass older, about `566` off, and it keeps the [walk-back above](#battle-states)).

### The ground at the phase

The undrift search gets each combatant within some units of its captured
pair, not onto it, and the framings that look at the combatants read what is
left: case 6 the acting seat's live pair, cases 7 and 8 the body pairs, every
case the heading. The capture holds each combatant's live pair and heading
exactly, so once the drive holds the phase, both the headless channel and the
image child stand them there before the camera is aligned
(`legaia_engine_capture::ground_snap`, `LEGAIA_BATTLE_GROUND_SNAP`; the
ground drift the undrift search reads is measured first). That holds for
menu drives as well as action drives: a menu capture's close-up (case 0) is
yawed `0x8F0 - actor[+0x46]`, and the member's heading is the one an earlier
round's turn left, which the replay never runs. Che in
`delilas_che_hammer_gaps_v3` stands at heading `113`, so his ring framing
reads yaw `2175`, against the `2288` of an unturned member.

- **A gauge that sizes a body is seeded with its bars.** Dohati's size class,
  scale and radius follow his Spirit gauge
  ([battle](../subsystems/battle.md#per-frame-actor-maintenance-fun_8004ce2c)), so
  the bar seed and the re-seat carry the capture's `+0x170` (`:g<gauge>`,
  `RetailBattle::dohati_gauge`) and re-derive them before the action seeds.
  The re-seat lands the gauges at the seed's entry (`BattleActionHost::seed_entry`,
  `World::seed_capture_gauges`), ahead of the framing depth `FUN_801F0348`
  reads off the size byte, not with the bars at the formation recentre that
  follows it: the replay's round raised the gauge to `16`, so
  `battle_dohaty_dohati_strike`'s seed framed on size `26` (TR z `5324`)
  where retail's gauge `8` gave `25` (`5120`; camera `.977` to `1.000`).
- **A reacting monster stands on its body pair.** A body on a reaction clip
  (`2`..`5`, `0x0B`) the replay strikes at another keyframe than retail's
  puts its centroid elsewhere for the same live pair (`rim_elm_gimard_seru_capture_before`'s
  Gimard on its get-up: engine body `(244, 1110)` against retail's
  `(230, 1053)`), so it is moved until its body pair is the captured one. So
  is the acting seat in the strike band `0x1E..=0x20`, whose framing (case
  7) reads body pairs. A party member's reaction is seated on its displayed
  keyframe ([below](#the-keyframe-each-body-stands-on)), which the RAM's body
  pair does not describe, and an actor with no pose has no centroid to move.
- **The framing is the law's on that ground.** The glide in flight was armed
  on the replay's ground. A probe step of a copy of the camera
  (`World::battle_camera_framing_now`) before and after the move says where
  the law arms on each; a component whose glide already heads where the
  pre-move probe does keeps its endpoint, moved by the probe's difference
  (which cancels the probe step's own counter advance), and any other takes
  the post-move probe's. The glide is then aligned onto retail's live pose
  only on the components whose endpoint that framing agrees with
  (`BattleCamera::align_glide_origin_to`), as before, so a framing the law
  gets wrong still reads as one.
- **An aligned frame draws the live pairs.** The body-pair moves serve the
  framing law. Once the image child's alignment has taken retail's live
  pose on every component, the camera no longer reads the engine's bodies,
  so the child stands every combatant back on its captured live pair before
  drawing: retail's draw `FUN_80048A08` poses a body from its live pair, and
  a body moved by the gap between the two poses' centroids draws that far
  off. `battle_vahn_tri_somersault_super` (a counter in the strike band) had
  Vahn `62` units and the reacting monster `76` units off retail's pairs
  (`image` `.843` to `.932`); `rim_elm_gimard_victory` `.840` to `.891`,
  `battle_noa_miracle_art_combo` `.861` to `.892`. A partly aligned camera
  keeps the body-pair ground, which its own framing still reads.
- **Past the end signal** the same holds. The seed stands the bars on the
  capture's closing ground and the replay then runs its one action from there,
  so `battle_results_gimard_retail`'s Vahn walks `875` units past his captured
  `(-33, 126)`. The results framing is `0x800 - actor[+0x46]` on his body pair,
  so the replayed heading and ground were the whole of its camera residual.

### Combatants that had already acted

A capture of a party member's action sits somewhere inside a round, and the
drive replays that round from its prompt. The round's seeder `FUN_801DA780`
gives every living combatant a non-zero initiative key `+0x16C`, and the
action SM's `0x0C` dispatch zeroes the one it takes (`sh zero,0x16c(s3)` at
`0x801E2CDC`), so a living combatant whose key reads `0` has already had its
turn. Replayed with a key, it acts a second time before the capture's seat
does:

- it walks off the ground the seed stood it on, and the framing follows a
  geometry the capture never held;
- it swings at a party the capture holds already hurt by its first swing.
  `player_steal_skeleton_banner`'s lone Vahn stands on `17` of `219` HP behind
  two skeletons whose keys are both spent. Replayed, they kill him on every
  stream but one, and on that one the second skeleton walks `740` units
  before he moves.

So on a pad-driven capture of a **party** seat, every other living combatant
whose key the capture holds spent has its engine key zeroed on the first
battle tick (`RetailBattle::engine_init_keys` over
`RetailBattle::engine_spent_keys`; the `:k` tail of a `LEGAIA_BATTLE_BARS`
entry carries it to the image child, and `apply_bar_seeds` sets `init_key`). The seeder runs at the round start, behind the
opening's passes ([the opening's rand order](../subsystems/battle-stage-camera.md#the-openings-rand-order)), so the
first battle tick lands ahead of it with no key rolled: `apply_bar_seeds` rolls them there
(`World::seed_battle_initiative`) before zeroing the spent ones, and the round start then finds a key live and rolls
none. Zeroed onto unrolled keys instead, every key read spent, the round start rolled them all, and a member that had
already acted struck first: `battle_garmel_party_gala_flying_knee_mid` reached its gate rounds later on another target
on every stream of the list (`camera` `.71`). The capture's seat keeps the key it rolled and the round is its own. Six
captures move, none down:

| State | `camera` | `image` |
|---|---|---|
| `player_steal_skeleton_banner` | `.836` to `.999` | `.238` to `.673` |
| `rim_elm_gimard_victory` | `.874` to `.985` | `.657` to `.791` |
| `super_queue_replace_*` (three) | `.850` to `.968` | `.550` to `.654` |
| `battle_vahn_tri_somersault_super` | `.848` to `1.0` | `.577` to `.711` |

Two limits are measured rather than argued:

- **A monster's action replays the round's remainder.** The turn pick
  `FUN_801DABA4` only takes the running maximum, so the acting monster held
  the round's highest key when it was picked, and the capture's keys are the
  rest of that round: `0` for each combatant that already dispatched, live
  for each still to act. The seed stands every combatant on its captured key
  (a downed one on `0`) and the actor on one above them all
  (`RetailBattle::engine_init_keys`; `:k<key>` in the child env). Left to the
  engine's own roll, `battle_retona_viguro_lv2_thunder_break_mid_cast`'s
  seat `4`, whose swing the captured HP already holds, struck a second time
  ahead of the caster, and `battle_map01_lippian_kiss_of_death_mid_cast`'s
  other two monsters, whose live keys the engine had rolled above the
  caster's, acted first. Under a monster's **cast** a spent party member is
  the exception: the drive commits it Spirit, which moves no bar, and it
  replays its turn ahead of the caster - sat out, the lone Vahn of the three
  `koru_*_mid_cast` captures left the yaw counter some `1650` units off
  retail's (`camera` `1.0` to `.875` on each). Under a strike it commits
  Attack, so it sits out with the spent monsters. The HUD's HP readout is
  the measured win (Viguro's Gala on `875` where the extra swing left
  `846`, `battle_korb2_aluru_strike`'s on `1287`, not `1129`); the frame
  scores barely move and not one way (`image` `.637` to `.611` on Viguro,
  whose difference is the cast's particle placement, `.946` to `.922` on
  Aluru, whose stream and swing frame changed, `.982` to `.996` on
  `battle_rugi_slippery_poisonous_breath_mid_cast`).
- **A live key keeps its key.** A combatant whose key the capture holds
  live ranks behind the acting seat - the turn pick took the seat over it -
  so retail had not run it yet. `battle_melee_hit_spark`'s Gimard holds `26`
  beside Vahn's spent key, yet on every stream the replay's round runs
  Gimard's swing first, whose knockback moves Vahn `159` units before his
  own turn. Sat out, the round runs in retail's order and lands Vahn within
  `19` units of his pair (`50` otherwise), but the frame frames him on
  another heading (`image` `.720` to `.628`) and
  `nivora_duel_pre_plasma_strike` falls `.921` to `.712`, so live keys stay.
- **A revived victim keeps its key.** A victim seeded at `1` HP for the
  replayed kill reads a spent key as well. Sat out, the two
  `rim_elm_gimard_seru_capture_*` drives frame Vahn's last swing some fifty
  yaw units further off (`camera` `.962` to `.932`, `.953` to `.918`).

A monster's Attack is replayed with the party on Spirit when the capture's
round shows the whole party on Spirit (`+0x1DE == 4` on every seat,
`RetailBattle::party_spirit_round`, the drive's `spare`). A seat that could not
command counts as sat out: a Numb or Stone member reads category `0` (Numb
zeroes `+0x1DE` at `0x801EC09C`), as does a fallen one, so
`battle_deroa_iota_v2_strike`'s Spirit pair beside a Numb Noa is such a round;
read as a swing, it struck Iota A down and its additive defeat fade drew a white
body over the cave's mist. Every monster-strike
capture in the library holds such a round with each monster on its full HP:
the party sat the fight out. A drive whose party swings instead strikes down a
monster the capture holds standing - `battle_tunnelb_warman_strike`'s Warman A
and `battle_retona_king_frog_strike`'s second monster sank through the floor in
the replay's fade while retail's idle behind the fight. The replay's rounds
still hand the monsters theirs, and those can land an ailment the capture's
fight never took: `battle_korb2_medusa_strike`'s replayed Medusa petrified
Vahn in an earlier round, so the frame drew him an opaque grey Stone body
where retail's status word reads `0` and its near-camera ghost is a faint
trace. So when the capture's seat seeds its action, the re-seat also strips
every ailment the captured word does not carry
(`BattleState::capture_reseat_bars`) from both halves of the engine's word -
the tracker and the raw bits a cast module wrote, since the HUD gauge and status
element read the whole word (`battle_korb2_ghost_knight_strike`'s replayed Curse
tinted Vahn's readout where retail's reads `0`) - and takes back the HP and MP the
replay's rounds dealt off a combatant standing on both sides, whose bar the HUD
draws (`battle_tower_guardian_strike`'s Vahn read `258` where retail's reads
`498`). Medusa's frame reads `.885` to `.978` with both. The camera's own
history the Spirit rounds leave apart is the focus of a strike framing whose
endpoint moves with a walker: tested against the RAM's endpoint, the child's
framing on the displayed ground missed it by the walker's half step and kept
its own glide's focus (`battle_retona_king_frog_strike`, focus z `541` against
retail's displayed `512`, `image` `.928`). Tested against the displayed pass's
own endpoint ([the walker's camera](#a-recentre-the-capture-already-holds)), it reads `.984`.

### The Mystic Shield a capture already holds

Cort raises his Mystic Shield on an earlier turn (PROT 0940's arm 4), and the
sphere it seats stays on him for the rest of the fight
([cast-module](../subsystems/cast-module.md#the-mystic-shield-effect)). A
capture whose shield word `_DAT_8007BD84` is non-null holds it; the replayed
fight casts no shield before the captured phase. `RetailBattle::mystic_shield`
reads the word and the seed raises the shield on the first battle tick, beside
the bars - the headless seed directly, the image child through
`LEGAIA_BATTLE_MYSTIC_SHIELD=1`. `cort_guilty_cross_mid_cast` and
`cort_mystic_circle_mid_cast` are the two.

The sphere's texture is a page its second part, the render-mode-4 scroller
`0x80078720`, rolls one row at a time, so where the page stands is time since
the shield went up - the earlier turn the replay never runs. Raised on the
first battle tick, the engine's page stood a pure rotation of `212` rows off
retail's on `cort_guilty_cross_mid_cast`, with the CLUT at `(0, 485)`
byte-identical, and the sphere's bands fell where retail's had none. The
image child therefore takes every live battle scroller's rect as the
displayed frame held it, through the same `LEGAIA_SEAT_VRAM_RECTS` file the
field child uses ([the seeding model](#the-seeding-model)), written after the
battle VRAM pass's own rotations (`World::apply_battle_vram_moves`). The two
shield frames read `.772` and `.986` seated so, `.387` and `.630` without;
`gimard_burning_attack`'s fire tunnel, a scroller of PROT 0903's, reads `.786` on the same seed, `.569` without.

### Parts a module seats on every pass

Some module arms seat a record on every pass they run, held or not
(`cast_module_camera::per_pass_spawn_records`: PROT 0962's rays, the
every-pass spawns of 0915, 0931 and 0934). How many of those parts are
live and how old each is follows the frame driver's cadence, and PROT
0962's arm 1 also rolls each ray `rand() % 0x1000` about Z. Neither is a
thing the replay reproduces: `cort_evolved_ultra_charge_mid_cast` holds 33
rays, `128` units of age apart (four vsyncs a pass, an overrun of its
step-`3` history), where the engine's step-`2` cadence holds 47 at `64`, every
one at another angle. The image child therefore takes the state's live parts
of those records (`RetailBattle::cast_parts`: `FUN_80021DF4` nodes, kill bit
`+0x10 & 8` clear, record `+0x48` one of them) as `LEGAIA_SEAT_CAST_PARTS`
and seats each over the replay's part of the same record on the capture
frame (`SummonScene::install_part_snapshot`): position, rotation banks, wait
`+0x54` and the `+0x9C..+0xCC` channel block. A record's surplus parts are
retired and a shortfall clones a live one; no record is invented. The frame reads `.809` seated, `.580` without.

That difference is retail's own history injected into the engine's frame, not
engine parity: the seat hands the engine retail's `rand()` rolls and pass
cadence for these parts, so the score then measures everything **except**
the per-pass spawn pattern - how many rays the engine keeps alive, how far
apart in age, at which angles. The engine's own pattern (47 rays, `64`
apart, its own stream's angles) is what the unseated `.580` scores, and it is a difference this channel does not see once seated; the
[cast-sequence oracle](cast-sequence-oracle.md) without the seat is the
instrument for it.

PROT 0930's sparkles are the same kind of part: its stager seats a volley
of them on every op-`0x20` call its looping record `0x801F857C` makes, each
at a `rand()` spoke, and how many volleys are live is the side-band wait's
length. They are in the seat too (`per_pass_spawn_records`), which holds
`horn_summon_mid_cast` at `1.000`.

Each seeded word is taken back to the displayed frame
(`displayed_part_halfword`): the part tick integrates the render banks, the
position (velocity and heading speed) and, in render modes `2` / `6`, the
channel block at the rate `>> 3` a vsync, and drains the wait by `8`, so the
frame on screen holds each word less [the display lag](#replayed-casts)'s
worth. Seated from the RAM, the sparkles stood a volley's drift further in
(`.967`), and `cort_evolved_ultra_charge_mid_cast`'s rays read `.822` against
`.886` taken back.

The part seeds are taken back over the two passes' **own** steps
(`pass_steps`), not twice the history's step. Ultra Charge's capture holds
sixteen clamped `0x2BC` entries: the largest entry names step `3`, but every
pass whose entry is the clamp ran step `4`
([below](#a-drives-frame-is-the-one-the-display-showed)), and its consecutive
rays stand four vsyncs apart. Taken back six vsyncs the rays read `.894`,
eight `.901`.

A capture saved after the flip with the current table still empty, the
fade linked under the other record (`fade_passes_back` `Some(1)`), takes the
parts back **one** pass, the RAM pass's own step (`cast_part_lag_vsyncs`):
the parts tick with the fade actor, and the newest table drew them at the
RAM's words. `horn_summon_mid_cast`'s newest table draws each sparkle at its
RAM depth-cue level (the middle volley's `0x100` as `0xEFEFEF`, the
youngest's `0xD00` as `0x2F2F2F`, `scripts/mednafen/ot-raster.py`). Taken
back two step-`3` passes each spark stood a pass further out on its
converging path and a pass dimmer in its fade-in, and the frame read `.988`;
one pass back it reads `1.000`.

A part under a depth-cue ramp (rate `+0x90`, `(+0x90 * 8) >> 6` a vsync) is
seeded with its level `+0x78` as well, taken back the same way. Horn's
sparkles open black (op `0x0C`, level `0x1000`) and fade in at `-0x100` a
vsync; a volley born inside the lag reads black on screen, where the seat's
shortfall clone of an older, lit part drew it at full brightness. A level on
the clamp its rate runs toward (`0` fading in, `0x1000` fading out) names no
age and stays the replay's: the post-VM clamp `0x80022BC0..0x80022C1C`
zeroes a level that wrapped below `0` and saturates one past `0x1000`.

The snapshot is otherwise kept to those records. A part seated once runs on
a clock the replay already aligns, and the RAM is one frame-pair ahead of the
displayed frame: seated raw from the RAM, Ultra Charge's camera-locked discs
(`0x801F87F4` / `0x801F884C` / `0x801F88A4`, `992` against the engine's `972`
on their growth channel) drew larger than retail's frame and took the score
down to `.736`. Taken back over the passes' steps they land on the frame on
screen (`.901` to `.918`), so they are in the seat
(`ULTRA_CHARGE_SHOT_DISCS`); the module's rings, seated the same way,
measured no better and stay the replay's.

So are Void Accessories' records (`VOID_RECORDS`), whose star turns `+0x84 = -256`
a step from arm 0: its roll is a clock of the passes since, and the replay's passes
do not fall on the capture's steps.

So are the parts a capture-cell stager seats with `rand()` rolls stored over
the seat (`ROLLED_STAGER_RECORDS`): Call Wave's rays (`0x801F7970`, wait,
lean rate `+0x84`, spread, length and roll each a draw), Final Crisis's
shards (`0x801F7E80`) and the Rogue strikes' rays (`0x801F9008`). Their lean rate rides the seed beside the usual
words. A volley the module has spent reads its length channel `+0xC8` at
`0` with the rate still set; taken back past zero it would draw backwards,
so a growing length channel that rewinds below zero is seated at `0` (it was
restarted inside the lag). `zeto_call_wave_mid_cast` holds two volleys of
eight; seeded, the whole fan lands on retail's rays, the lower half over the
floor that both retail and the port paint first
([battle-stage-camera](../subsystems/battle-stage-camera.md#where-the-grid-sorts)).

A rotation bank `+0x24/+0x26/+0x28` is taken back pass by pass: the motion block
adds `(rate * delta) >> 6` a pass, `delta` the pass's step times the game-speed
byte `8` (`0x800228B8..0x800228F8`), so each pass floors on its own, and the
lag's passes are the history's newest whole ones (`rewound_passes`). The channel
block `+0xB4..+0xBA` / `+0xC8` steps the same way, `(rate * delta) >> 6` a pass
(`0x80021E90..0x80021F98`), and the position `+0x14` / `+0x18` by
`((trig * speed + (vel << 12)) * delta) >> 18`, so they are taken back on the
same passes; over the battle stills that moves five by under `.0004` (Lizard Tail
`.9615` to `.9618`, `rim_elm_gimard_victory` `.9084` to `.9083`). Taken back
at `rate >> 3` a vsync, Call Wave's rays at lean rates `68`, `-114` and `-21`
stood `4`, `6` and `2` units off the displayed roll two step-`4` passes back,
and a ray under a pixel wide breaks into other dashes on so small a turn:
`exact` read `.9916` (`600` pixels on three rays), `.9998` taken back per pass.
The Rogue strikes' rays (`0x801F9008`) turn the same way: Rogue Flame reads `.9907`
from `.9310`, Rogue Thunder `.8980` from `.8008`, Rogue Wind `.9438` from `.8661`,
and no other battle still moves.
The rolls fit that law: the displayed volley's eight rolls less their seat
rolls are two step-`3` and two step-`4` passes of each rate, exactly. The
rays' draws are the stager's own: in the state's RAM the two volleys are forty
consecutive BIOS `rand()` words each, five a ray in the order
`call_wave_stager_spawns` draws them (`0x801F774C..0x801F7840`), the younger
volley ending one draw behind the state's seed word, the older thirty-five
draws before it; the pool hands out descending addresses, so the first ray
seated sits highest. Grade `disassembly` + `capture`.

<a id="big-waves-waves"></a>
So are Big Wave's waves (`0x801F7BF8`, `CALL_WAVE_WAVE_RECORD`), one seated
every five frames by PROT 0946's arm 1: each closes its radii `+0xB4` /
`+0xB6` on the caster at `-16` a vsync and fades its level in at `-64`, so
radii and level are its age. A `--retail-parts` film of the cast from
`noaru_slippery_v2_pre_big_wave` passes through
`battle_noaru_slippery_v2_big_wave_mid_cast`'s instant (frames identical to
the state's screen), and its screen is two passes behind the RAM: the
youngest wave not yet seated, the oldest still at radii `256 / 384`, out
past the screen's corners. The replay's waves stood on its own passes and
drew rays into the top corners where retail's frame has none; seated off
the RAM a lag back the top `60` rows read mae `.13` (`.53`), `image` `.937`
to `.938`. What was left of that still, a cream body near the camera at
`x >= 256` in rows `112..140`, was the camera's walk back, not the body:
the dolly the cast walks moves the eye alone, and the walk back reads it
as the table it is ([a shot that moves the eye alone](#a-shot-that-moves-the-eye-alone)),
`.988`.

**A rate the program switched inside the lag.** A channel is taken back on
its current rate only while the lag stays inside the part's current wait
(`part_rate_history`). The program runs to a `WAIT_SET` (op `0x09`) and parks
its PC `+0x70` past it; the tick drains the wait `+0x54` by `8` a vsync, so
`(set - +0x54) / 8` is how many vsyncs the current rates have run. A longer
lag reaches into the previous wait, on the rates the ops before it set
(`0x1C` the length rate `+0xCA`, `0x0D` / `0x2B` / `0x37` the level rate
`+0x90`, `0x14` the radius and height rates). The vsync a wait runs out on
still integrates on the old rates, so a wait of `n` spans `n / 8 + 1`
vsyncs. The Rogue strikes' rays widen at `+96` for one wait of `248`, then
narrow at `-96` (the ray's width is its length channel: the default arm's
shape `1` fans its three pairs `C8 >> 3` apart). Four of the twenty in
`battle_rugi_rogue_rogue_thunder_mid_cast` stand on the switch pass at
`384`; taken back on `-96` they drew at `480`, two and a half times retail's
beam, where the frame on screen drew `288`. Taken back across the switch, the
three Rogue strikes read `0.871` to `0.976` (Thunder), `0.918` to `0.981`
(Flame) and `0.921` to `0.971` (Wind). A program the walk cannot follow (a
loop, a variable-size op, a PC not past a wait) keeps the single-rate
rewind.

A part spinning on its wait keeps its current rates. The extension VM's
spin-wait-until-flag idiom (`2F 13` / `2F 14` with a delta back onto the
`WAIT_SET` before the PC) stands the part on that wait every pass, so its PC
and its expired `+0x54` read the same however long it has spun, and the
segment before the wait may have ended any number of passes ago. `rugi`
`P2[72]`'s fly-in tube grows its radius `2` a vsync for `72` vsyncs, zeroes its
rates and spins on `2F 13 0B FFFA`: rewound into the growth it drew at radius
`128` where the RAM and retail's frame stand at `144`
(`rugi_p2_72_flyin_crossing` `.871` to `.976`).

A rotation bank loses its fraction once a pass. The part tick steps
`+0x24..+0x28` by `(rate * delta) >> 6` a pass (`level_block`,
`delta = 8 * step`), so a bank rate `+0x80..+0x84` that is not a multiple of
eight turns less than `rate / 8` a vsync, and the seat takes the bank back
pass by pass on the frame step (`ram_read::passes_delta`), not
`(rate >> 3) * lag`. The Rogue rays turn at `+0x84` between `-15` and `15`:
a ray at `6` turns `3` a step-`4` pass, where the per-vsync rewind held it
still, a pixel or two round at the screen's edge (Thunder `.889` to `.947`,
Flame `.931` to `.971`, Wind `.915` to `.948`).

The Rogue strikes' two glows are a clock too. Arm 0 seats the white glow
`0x801F9058` and the element's coloured one once (`ELEMENT_STRIKE_FLUSH_SPARES`),
and each opens its radius `+0xB6` at `+0xC2` a vsync on one long wait, so the
radius is `(set - +0x54) / 8` times the rate. The replay steps them on its
own step-`4` passes, which never stand on retail's wait:
`battle_rugi_rogue_rogue_thunder_mid_cast` holds the blue glow at wait `880`,
radius `290`, and the replay drew its frame from wait `952`, one vsync short
of the displayed frame, a step of blue dimmer across the whole disc. While a
PROT 0964 id (`0xAF..=0xB2`) is acting, the seat takes both glows off the RAM
a display lag back with the rays (Thunder `.801` to `.889`, Wind `.866` to
`.915`; Flame and Element Change unchanged).

### A turning effect part's banks are a clock

The exception is a part seated once that **turns**. The effect-script walk's
table arm (`FUN_801DEA50`) seats its prototypes from the resident battle
overlay (records below the slot-B image) with the caster's facing turned
half a circle, and a prototype with a rate in `+0x80..+0x84` turns by that
rate times the frame step every pass from its seat. Retail seats it on a
whole pass and its first part tick already turns it a whole step; the
replay's per-vsync seat turns it one vsync. The summon invoke clip's ray fan
(record `0x801F5A04`, `-56` a vsync about Y) shows it: with the flash
aligned to the capture's age, the replay's fan stood a vsync further round
than the displayed frame's (`freed_summon_mid_cast` `+0x26` `812` against
retail's `644` RAM, `868` displayed), every ray a few degrees off.

The image child takes those parts' rotation trio as the displayed frame held
it (`RetailBattle::action_fx_parts`: `FUN_80021DF4` nodes, kill bit clear,
record in the battle overlay below `0x801F69D8`, a non-zero bank rate) as
`LEGAIA_SEAT_ACTION_FX_PARTS`, and seats each over the replay's part of the
same record (`World::install_action_fx_part_snapshot`; a table-form part is
tagged with its record's address). Only the banks are seated: the part's
program words may have been rewritten inside the display lag (Swordie's fan
reloads its wait for the fade-out on the captured pass), so the wait, the
PC and the level ramp stay the replay's. Seated, `freed_summon_mid_cast` reads `.954` (`.906` without), `swordie_summon_mid_cast` `.992`
(`.939`) and `shiny_refactor_gimard_precast` (the same fan) `.928` (`.902`). The
fan's angles are this clock, not a `rand()` draw.

A halted part's fields stand a pass nearer the screen. The actor-list walk
`FUN_8002519C` ticks a node only while its halt bit `8` is clear
(`0x800251E8`); the first walk to find it set raises the mark `0x0200_0000`
instead of ticking it (`0x80025298..0x800252A8`), and the next tears the node
down. A marked node was halted inside its own tick a pass before the RAM's,
so its walk back is one pass shorter (`ram_read::node_lag`).
`meta_summon_mid_cast` and `mule_summon_mid_cast` hold the same fan in RAM,
halted at level `0x132C` nine vsyncs into the flash-in's ramp; Meta's is
unmarked and drew its rays at `0xCC8` on the screen, Mule's is marked and drew
`0xFFA`, black. Seated on the RAM's own pass, Mule's rays stood in the frame
(`image` `.986`; `1.000` on the marked node's lag).

At the end of the invoke clip the fan fades out under a depth-cue ramp
(`+0x90 = 0xCC8`, `0x199` a vsync toward its black far colour), and the level
`+0x78` is then a clock too: a fan off zero under the ramp is seated with it,
taken back the display lag (`fan_level_ramping`). A fan its program killed on
the RAM's pass (`+0x10 & 8`) is still seated while the displayed frame drew
it short of black (`fan_fading_through_lag`): the kill test at
`0x80022BB4..0x80022BB8` jumps past the post-VM clamp, so the level reads
past `0x1000`. `meta_summon_mid_cast`'s fan holds `0x132C`; its newest table
drew the rays black at `0xFFA` and the displayed frame at `0xCC8`, where the
replay's own fan stood at `0xFFA` and drew none (`image` `.998` to `1.000`;
`freed_summon_mid_cast`'s fan, mid-fade at `0x996`, `.988` to `.989`).

A growing default-arm node is the same clock on another block. A draw-kind-4
node on the default emitter (`+0x56 == 4`, `+0x9E & 0x6000 == 0`) in render
mode `2` or `6` grows its radii `+0xB4 / +0xB6`, heights `+0xB8 / +0xBA` and
length `+0xC8` off their rates every pass, so those words are seated with the
banks, taken back the display lag, whether or not the node turns
(`is_growing_default_arm`). Tail Fire's floor ring (record `0x801F5EB0`,
seated by `FUN_80050ED4` on the struck body's pair through
`World::spawn_battle_record_posed`, which tags its parts like the table arm)
holds radii `224 / 320` at rates `224 / 320` on `battle_gimard_tail_fire_a`;
the displayed frame drew it at half that, almost wholly behind Vahn's boots,
where the replay's ring, on its own clock, stood a white band around them.

The ring also stands where a stomp seated it, on a walk the replay runs on its
own clock, and its depth cue ramps with its age, so `0x801F5EB0` seats its
position `+0x14..+0x18` and its level `+0x78` taken back the lag
(`is_floor_ring`). `battle_jou_cort_181_strike`'s Cort walks three rings down
his approach. A third ring on its way out (`+0x10` bit 3) is not seated.

A walk's phase at its arrival decides its last stomp. Cort's walk is one
cycle of his 12-keyframe clip in retail, five stomps with the last (gate `13`,
read on the crossing's frame `12`) on the pass he arrives: the arrival's idle,
staged under `+0x1DC` bit 0, is cut in ahead of the natural-end test, so the
walk is not re-committed and the new cycle's gate `1` does not fire
([settled](../reference/re-settled-threads/battle.md#a-walk-that-arrives-on-its-crossing-stomps-once)).
The replay starts its walk where the yaw counter places it, on its own step,
so seated on distance alone its cycle crossed a pass short of the arrival and
stomped gates `13` and `1` together. A capture past its arrival therefore
carries the walk's cursor on the arrival pass, read off the history rings
(`ram_read::arrival_walk_cursor`: Cort's `.., 176, 188`, then the idle at `0`,
so `200`), and the replay's walk is stood on the phase that crosses on its own
arrival pass (`CaptureApproach::arrival_walk`,
`World::seat_capture_arrival_phase`). Cort's replay then holds the capture's
two live rings.

A ring the replay stomped past the capture's count is still retired, as a
guard for walks no seat reaches: the snapshot seats the capture's rings over
the replay's first and marks the rest finished
(`World::install_action_fx_part_snapshot`), only for a capture that holds a
ring at all.

A ring the replay never stomped is seated outright. The seed carries the ring's
scale `+0x72` beside its ground point, and the snapshot seats each ring past the
replay's own count through `World::spawn_battle_record_posed`, runs the seater's
program on it and then pokes the seed's words over it. That is the walk-in a
replay skips: PROT 0962's charge bodies walk Koru in on his run clip, whose
effect script stomps code `0x83` at frames `1`, `5`, `9` and `13`, and a `0x70`
capture stands him on the walked ground, so the replay's walk takes no steps.
The three `koru_*_mid_cast` states hold three of those rings under him, the
flat gold ellipse of nested bands (radii `224`, `448`, `672`, scale `3072`); the
replay drew none of them, and seated they read `image` `.974` to `.997` each.
The engine's own walk stomps the same rings (a cast-sequence film of
`koru_pre_gigaton_press` shows them from arm 2 on), so the gap was the seat's,
not the game's.

The HP-restore cue's pillars are seated outright the same way. `FUN_801E22C8`
seats prototypes `12` / `13` of `0x801F6324` (records `0x801F598C` /
`0x801F59C8`) on each healed seat: a counter-turning pair on library mesh `3`,
whose program (`asset move-disasm file`) turns it `+-1872` about Y, sets the
colour word and two morph lanes, ramps the level to `0` (`+0x90 = -2048`) and
waits `472` before fading out. The pair spawns on the cue actor's rotation blob
`+0x44..+0x4A` with `+0x46 += 0x800` (`0x801E2338..0x801E236C`, `FUN_80050ED4`'s
`a1 = sp+0x18` at `0x801E245C`): a `--retail-parts` film of Garnet's Heal
(`deene_garnet_pre_heal`) reads `+0x26` `4292` / `2420` on `0x40`'s first pass, the
target's facing `1308` turned half a circle and one turn step either way, with `+0x24` /
`+0x28` at `0`. The port spawned the pair at yaw `0`, and every ray stood off retail's
while the round ring hid it; on the cue actor's turned facing (`BattleHostImpl::spawn_cue`)
the heal films read `.999` (Garnet's Heal), `.997` (Topaz's Hyper Heal) and `.998` (Orb's
Heal) on `--retail-steps`, from `.978`, `.972` and `.986`. A capture at the prompt after a heal holds them
on that wait while the replay, which opens on the prompt, spawns none, so the
seed carries them whole: position, banks, wait and channel block, with the
program counter `+0x70`, scale, colour word `+0x74`, level, turn and ramp rates
and counters (`HEAL_CUE_RECORDS`, `HEAL_CUE_PROGRAM_OFFSETS`). The snapshot seats
each past the replay's count through `World::spawn_battle_record_posed` and pokes
the words over it. `battle_menu_rugi_barra_retail` holds four (`pc 25`, wait
`192`) on Vahn and Gala; seated, the engine frame shows them where the HUD's
`1595` is still rolling to `1614`. The ring's width is the first morph lane
`+0xA0`, which grows its up rate `+0xB8` (`91`) a vsync through the whole wait:
a `--retail-parts` film of the cue (`battle_rugi_barra_strike` played on to the
round-end regen) steps it `0x111` a step-`3` pass, so the RAM's `0xC71` stands
two passes ahead of the rings on screen. Seated at the RAM's lane the rings drew
wide (`image` `.954`); the lane now goes in taken back the display lag
(`HEAL_CUE_LANE` through `displayed_morph_halfword`), the rings stand at retail's
width and the still reads `.978`
([settled](../reference/re-settled-threads/rendering-camera.md)).

A battle-burst child is the other case, and its words **are** draws. The
move VM's op `0x17` (`FUN_801F30C4`) seats twelve children on one of two
records (`0x801F5DA4` wide, `0x801F5D0C` narrow), each with a heading, a
spread `+0x3E` and a tail `+0x98` rolled off `rand()`
([battle-action-helpers](../subsystems/battle-action-helpers.md#fun_801f30c4---the-move-vms-battle-escape-op-0x17)).
Every such child is seeded whole, turning or not: position, banks, wait, the
channel block, and the spread, scale `+0x72`, heading `+0x96` and tail,
taken back the display lag like the rest (`is_burst_child`). The engine's
children carry their record as their tag for it. `battle_melee_hit_spark`'s
Somersault holds twelve narrow-arm rays; seeded, they move only a few pixels,
since the displayed frame catches them a vsync after their seat.

### The effect pool's billboards are stream history

The 2D effect pool (`_DAT_8007BD30`, [effect-vm](../subsystems/effect-vm.md))
draws its children where `rand()` put them: a master with the randomized-legs
flag scatters its records, every child rolls its UV mirror bits, and the
burning-body emitter at the tail of `FUN_8004998C` picks a random pose object
and jitters it before it spawns a fire master
([battle-action-helpers](../subsystems/battle-action-helpers.md#the-burning-body-emitter-at-the-tail-of-fun_8004998c)).
No replay re-deals that, so the image child stands the state's own children
in its pool on the capture frame (`RetailBattle::effect_children`,
`LEGAIA_SEAT_EFFECT_CHILDREN`, `World::install_effect_child_snapshot`). Each
child's batch is its anim cursor `+0x1C` less `2 + 6 * frame_cursor`, looked
up in the pack0 pointer table at the pool head's `+0x08`.

The children are the displayed frame's, taken back one walker sweep at a time
(`rewind_effect_child`; the walker sweeps once a vsync): a child whose wait
still holds its frame's whole delay entered that frame on the sweep and steps
back onto the previous one at wait `0`, any other gains `8`, each takes back
one motion step, and a child on its first frame within `8` of its first delay
was seeded inside the window and is dropped. The masters stay the replay's; a
frame draws only children (`effect_children.rs`).

**How far back is the double buffer's phase.** Retail keeps two records at
`0x8007BF30` (`0x74` bytes each, `FUN_8001DAF8`): a display environment, a
draw environment and the ordering table at `+0x70`. The frame-end flip
(`0x800171E4..0x80017288` in `FUN_80016E4C`) puts the current record
(`gp+0x434`), flips the index and hands the GPU the table just built; the
screen shows the buffer the GPU drew the pass before. A state saved while the
CPU still builds its pass has that pass's table under the current record, and
the screen is two passes back. A state saved after the flip has the newest
table under the other record, and the screen is the pass just before it. The
newest table is the one that draws the live children on their current frames
rather than on the frames they drew a pass before. The lag is the displayed
passes' own steps (`pass_steps`), not `display_lag_vsyncs`, whose
`frame_step` reads the clamped history entry `0x2BC` as step `3` on a battle
state where the frame driver stepped `4`.

`gimard_burning_attack` is an after-flip state with a clamped history. A
PCSX-Redux film of the same cast from `gimard_summon_visible`
(`autorun_effect_pool_film.lua`, `effect_pool_film_match.py`) reproduces the
capture's pool exactly at vsync `325` and its displayed frame to an MAE of
`0.2` at `329`. The walker runs four sweeps a pass, and the frame on screen
drew the previous pass's ten children, not those of the pass two back that
six sweeps of rewind had approximated. Seated at the film's own pools, the
previous pass scores `.873`, the RAM's `.805`, two passes back `.806`; the reader lands the previous pass (`.872`, against `.838` on the rewound pass). Two of that pass's
children (slots 8 and 9) retire before the RAM's pass. An after-flip state's
older table is already cleared for the next pass, so no table says when a dead
slot retired; the batch's spawn clock does (`cadence_retired_children`). The
walker's child tick run forward from the seed sweep (frame 0, one decrement
into its first hold) dates every live puff: `19, 15, 11, 7, 3` sweeps, a pair
each, one four-sweep pass apart. The dead pair is the next pass older, `23`,
retired by the RAM's pass and on frame 6 four sweeps back, the far end of the
cloud: seated, `image` `.958` to `.989`. The rule wants evenly stepped live
ages (three at least), no more dead slots on the batch than the oldest live
group, a dead age that has retired, and children that do not move. What
remains on the frame is the creature and camera, which the image gate still
places two passes back - correctly, since its logic words are a pass
further on ([below](#the-double-buffers-phase-is-a-draw-tick-phase)).

A child the walker retired inside the window is the other edge, and it is
still on screen. Retirement zeroes only the slot's frame count: the mirror,
the position and the batch survive, the anim cursor run past the batch end by
the retirement overrun (the frame loop keeps striding while the delay byte it
lands on is zero). The slot does not say when it retired; the older ordering
table does, while it still holds its pass. A dead slot whose frame `k` quad
(atlas rect, CLUT, page, brightness, mirror order) that table holds beyond
what the live children account for there is taken as on frame `k` that pass,
at the longest wait that still retires it within the newest pass, then taken
back to the displayed pass (`retired_children`). `battle_gimard_tail_fire_a`'s
slot 6, a flame puff the older table draws at `x 148..238` with brightness
`18` and the newer one not at all, is the faint haze left of the flame on the
displayed frame (image `.941` to `.962`).

Every billboard the image child draws lands where retail's packet does:
`LEGAIA_DIAG_FX_ALL` prints each quad's screen bounds, and on
`battle_gimard_tail_fire_a` the near puff spans `x 138..241, y 101..203`
against the older table's `138..240, 101..203`.

A readable pool with no live child is seated too, as an empty set
(`RetailBattle::effect_children` is `None` only when the state holds no
pool). A replay that reaches the capture behind retail's clock still carries
children retail's walker has retired. In `rim_elm_gimard_seru_capture_before`
the replayed Gimard is still on its approach clip. That clip's eight dust
puffs drew a glow at its feet, while retail's pool held only the spent master.

The fire clouds are the largest single term on the enemy-attack states: with them
`battle_gimard_tail_fire_a` reads `.925` (`.822` without), `_b` `.897` (`.807`),
`gimard_burning_attack` `.817` (`.786`) and `rim_elm_gimard_victory` `.891` (`.888`).

### The double buffer's phase is a draw-tick phase

The phase reader lives in one place, `retail_compare_battle::display_lag`
(`display_phase`): the newest ordering table, from the effect pool's live
children or from the battle floor under the live camera, set against the
record the frame-end flip has moved to. Only the effect children read it,
because only state the draw tick writes is one pass behind the screen on an
after-flip capture. The render dispatcher runs the tick pass (the actors'
anim ticks, the camera walker, the module ticks, the HUD glides) before the
draw tick, and an after-flip state is saved inside the next pass's draw:
`gimard_burning_attack`'s current table holds 242 packets of the next pass
while its pool still holds the pass the screen follows. So the logic words of
such a capture already belong to the next pass, and they stand two passes
past the displayed frame, as on a capture saved mid-pass.

Routing every consumer through the phase measured that way: over 86 retail
battle states and six field states it moved six images, one up
(`cort_evolved_ultra_charge_mid_cast` `.988` to `.990`) and five down -
`gimard_burning_attack` `.872` to `.712` (its module walk yaw taken back one
pass instead of two), `battle_vahn_tri_somersault_super` `.948` to `.912`,
`cort_evolved_final_crisis_mid_cast` `.997` to `.970`,
`cort_mystic_circle_mid_cast` `.991` to `.970`, `s5_tetsu_battle` `.996` to
`.995`. The last but one moved on the step alone: reading a clamped history
entry as a step-`4` pass for every consumer (the frame driver's own rule for
that pass) lengthened a lag the consumers were measured on at the
history-max step `3`. The routing is reverted; the two-pass law and
`frame_step` stand for every logic consumer.

**The screen fades read their own table.** The fade actor links its
`POLY_F4` (`0x2B`, OT bucket `1`) into the table of the pass it steps for, so
the table holding that quad places the fade whatever the logic words did
(`fade_passes_back`). `palma_summon_mid_cast` and `horn_summon_mid_cast` are
saved with the current table still empty and the other one carrying the
flash-out at the RAM actor's own value (`199`, `197`); their screens are one
5-bit step brighter than that table's raster (`scripts/mednafen/ot-raster.py`),
one pass of a fade draining `2.125` a vsync, where the two-pass law stood the
replay's flash a pass too young. Gating those frames a pass later on the
fade moved their sparks off retail's (`horn` `image` `.985` to `.979`), so
the gate keeps the law and the image child steps only the fades on, by
`display_lag - display_fade_lag` vsyncs, after the gate's own flash
alignment (`LEGAIA_SEAT_FADE_LEAD`, `World::lead_screen_fades`).

### The keyframe each body stands on

A looping clip - every idle stance - is a clock of its own, and the replay
reaches a capture's phase on the pad path's clock, not retail's. A seat that
lands the right phase still draws each body mid-sway at whatever keyframe the
replay left it on; a drive that commits a member's Spirit instead of an Attack
reaches the same surface four ticks sooner and moves every idle by a quarter
of a keyframe (`arts_bar_ideal_noa_fangs`).

`RetailBattle::clip_cursors` reads each pool slot's playing clip `+0x1D9` and
its anim node's cursor `*(+0x22C) + 0x68` (12.4 sixteenths of a keyframe), and
takes the cursor back to the frame on the screen: the display shows the frame
built two game frames before the RAM's (`display_lag_vsyncs`), and each frame
advances the cursor by `(frame step * +0x21D * entry +0x78) >> 1` (`>> 2` for
a Slowed member's idle; `FUN_80047430`, `0x800476D8..0x80047764`). Where the
record ring `+0x234` holds the node's own record back to the displayed slot,
the cursor ring `+0x17A` names that frame's cursor outright
(`ram_read::displayed_clip_cursor`; the anim tick stamps both,
`0x80047E58..0x80048060`). The walk back cannot see two things the ring does:
a natural-end re-commit inside the lag, which zeroes the node cursor and drops
the overshoot (`0x8004B068`), and a state saved inside the draw tick, whose
node word holds a ghost's older ring cursor (`0x8004950C`, restored at
`0x80049568`). A RAM cursor is never below zero - the tick only adds, and the
commit, the set-up's random idle phase (`rand() % frames << 4` at
`0x80051574`) and the loop window store none - so a walked-back cursor below
zero is the arithmetic crossing a commit, never a state of the clip player.
A node cursor off the ring's newest stamp marks a state saved inside the pass
that body's tick or draw is running in: the tick stamps after its commit (`jal
0x8004AD80` at `0x80047A3C` and `0x80047B54`, the stamp at
`0x80047EF8..0x80047F0C`), and the draw tick swaps a ghost's ring cursor into
the node word (above). There the frame on screen shows the cursor a slot nearer.
`battle_jou_gala_finisher_results_retail`'s Gala holds node `0` over ring `36,
24, 12` while Vahn and Noa hold node and ring alike: walked back Gala reads
`-24`, on the ring's displayed slot `12` (`exact` `.8828`), on the slot nearer
`24` (`.9992`), and Vahn and Noa a slot nearer read `.983`. No other battle
still holds such a node. Grade `capture`: which of the two left the node word
is not pinned (`LEGAIA_DIAG_S4_NO_RING_STALE` turns the rule off). The image
child lands each slot on that cursor on the capture frame
(`LEGAIA_SEAT_BATTLE_CLIPS`, `World::seat_battle_clip_cursor`) when it plays
the same clip and the clip loops. Left on the replay's clock: a one-shot,
which started with its action, and - while an action is in flight, ahead of
the Done band `0x50..=0x5A` - the acting seat and its target, whose clips run
with the action the seed has already placed. The capture-class band
`0x6F..=0x71` seats them all the same while they idle (clip `0`): its slot-B
module paces itself on its own countdown and stages no clip on either seat, so
the loop's cursor is time since the loop began. The setup passes `0x0A` / `0x0B`
ahead of the seed have staged nothing yet and count as out of flight
(`rikuroa_caruban_pre_fire_breath`'s Caruban fills the frame: `.675` to `.938`). The summon band's invoke and
freeze (`0x32..=0x34`) are seated the same way: they stage no clip on the
victim before the module's hit, so `gimard_summon_start`'s idling Gobu Gobu
reads its loop's own clock (`.955` to `.979` on the battle-frame cadence,
where the replay's loop phase had drifted two keyframes). `zeto_big_wave_mid_cast`'s
caster idles through PROT 0946's band in a close-up the sway fills, and seated
on retail's cursor the frame reads `.959` against `.520`. Outside the band an
idle seat in flight may have just come off the action's own clip - seating it
cost a block each on `nivora_duel_mid_blazing_slash`,
`player_steal_skeleton_banner` and `vera_summon_mid_cast`. A party target
already on its reaction (`2`, `3`, `4`, `5` or `0x0B`) is seated too, on the
reaction channel it plays: the reaction starts on the hit, which the replay
lands on its own clock, and a knockdown carries the whole body in the two game
frames the display lags the RAM by. `battle_gimard_tail_fire_b`'s Vahn reads
knockdown cursor `72` in the RAM and `56` on the displayed frame; retail's own
RAM-frame ordering table already draws him sprawled (his packets at screen
rows `126..174`) where the frame on screen shows him upright mid-fall. Seated
on `56` the frame reads `.809` against `.782`. A displayed cursor below zero
predates the hit and is left alone. The action's own clips start with the
approach `0x14` stages, so on the seed's own passes - the seed `0x0C`, and an
Attack arm `0x14` whose body has not run (the yaw counter still on the seed's
`0x200` rung) - both bodies still sway on their idle loops and are seated
too (`super_queue_replace_*` `image` `.926` to `.938`). So does a monster
melee's target from the approach `0x14` through the strike loop `0x1E` while
it idles: the hit that stages its reaction has not landed, and nothing else
in the action touches its loop (`battle_korb2_warhalf_strike`'s Vahn, walked
onto at idle cursor `0` on the displayed frame). So does a party strike's
monster target (`battle_ropeway_party_noa_sonic_javelin_open`'s
Orb, whose idle bob stood it a sphere's height off retail's: `.794` to `.854`), past
the first swing's commit too: the attacker stands on its seeded ground, so the
commit's range step onto the target's body pair (`0x8004BF7C..0x8004C118`) no
longer decides where the body is drawn (`battle_ropeway_party_gala_flying_knee_mid`'s
Killer Bee on idle cursor `24`, `.985` to `.992`;
`minigame_muscle_dome_retail_red_piura_vahn_strike` `.988` to `.996`). So does a monster cast's
party target idling through the cast band `0x28..=0x2F`, which stages nothing
on the victim before the hit (`battle_nilboa_aluru_v2_aluru_cannon_mid_cast`'s
Vahn, a close-up, `.874` to `.964`; `battle_deene_ironman_jagged_earth_mid_cast`
`.871` to `.961`, `battle_tower_guardian_windhash_mid_cast` `.930` to `.997`). So does the patient
of a Spirit / Item band action `0x3C..=0x3F` while it idles: `0x3C` stages the caster's
commit clip alone, `0x3D` and `0x3E` wait on that clip, and the first clip the band can
stage on the target is the flight hit's reaction (`+0x1DC |= 4`, `0x801E19D8`)
(`battle_nilboa_amethyst_heal_mid_cast`'s Amethyst A under its twin's Heal, `.984` to
`1.000`; the Spoon Hyper Heal stills rise too). So does the acting monster
idling in the strike loop `0x1E` with its first swing staged: the idle runs
from the end of its walk or close-in.

A monster target is seated on one reaction: the get-up a killed monster
rises on for the absorb, with a Seru staged in `ctx[+0x269]` (the commit's
death arm, `0x8004B688..0x8004B6A0`). Its knockdown started on the replay's
hit too, and the replay's can still be falling where retail's has ended:
`rim_elm_gimard_seru_capture_before` holds Gimard sixteen keyframes into
its get-up (`+0x1D9 = +0x1DA = 4`, `+0x1DC = 4`, the history ring at
`+0x17A` showing the knockdown's last keyframe seventeen frames back) where
the replay's knockdown had two keyframes left. The seat runs the
knockdown's natural end first - the death arm, the fade's arm `2`, the
get-up commit - and then lands the get-up's cursor (`.971` to `.981`, with the fade's additive draw
[restored](../subsystems/battle-actor-rendering.md#how-the-tint-words-reach-the-pixel)). A monster's other reactions stay on the
replay's clock: seated on its knockdown, `rim_elm_gimard_victory` read
`.888` to `.883`.

A seat that moves a body's pair moves what rides on it, and the Mystic Shield's
sphere rides Cort's a pass late. The shield arm copies its seat's trio
`+0x3C..+0x43` in the actor pass (`FUN_8004CE2C`, `0x8004D578..0x8004D5A8`), and
the pose decode `FUN_8004998C` stores that trio only inside the battle draw
`FUN_80048A08`, later in the frame, so every pass draws the sphere on the trio
the pass before decoded. `cort_guilty_cross_mid_cast`'s RAM holds the sphere node's
`+0x14` at `(6, -424, 827)` beside Cort's trio `(4, -423, 829)`. After the seat the
sphere therefore stands on the pair Cort's seated clip held one pass's cursor
advance back (`World::settle_mystic_shield_a_pass_back`); on the seated pair itself
the still drew it a pass ahead of retail's, its scrolled texture smeared across the
frame in rows (`image` `.614` to `.958`; `battle_chitei2_cort_guilty_cross_mid_cast`
`.951` to `.999`, `cort_mystic_circle_mid_cast` `.844` to `.866`).

A downed party member holds entry `8`, the kneel that re-commits itself at
every natural end ([battle-actor-rendering](../subsystems/battle-actor-rendering.md#the-commits-clip-tag-ladder)),
with `+0x1D9 = 8`. The bar seed lands its HP at zero without the fall that
leads there, so the body stood on its idle and the cursor seed, which lands
only on the clip a body plays, never applied: `zora_glare_petrify_pre`'s Noa
stood behind Vahn where retail's kneels. The bar seed now puts a party member
it lands at zero HP on the kneel (`World::seat_downed_kneel`), on the headless
side as in the child, and a clip seed of `8` lands its cursor. The kneel's pose
centroid moves the body pair the framings read: Noa's stands at `(920, -461)`,
retail's `(920, -463)`, where her idle stood at `(803, -313)`. The member also sits out every replayed
round, so the heading its fall left it on is seeded with its ground pair, as
a spent combatant's is (`RetailBattle::seeded_facing`): Noa's kneel faces
`3723`, and drawn along the engine's `0` it spread across the frame.

### Hits already landed

A capture inside an action after its hits holds the victims' HP with those hits
taken. The drive (and a replayed cast) plays the action from its prompt and
deals them again, so a bar seeded with the capture's HP reads every landed hit
twice: `battle_gimard_tail_fire_a` showed Vahn's `154` less a second Tail Fire.

The damage-number ring says which hits are the action's own. The action seed
`0x0C` zeroes its push count `ctx[+0x273]` and cursor `ctx[+0x262]`
(`0x801E2C3C` / `0x801E2C40`), and every push (`FUN_801F44A0`, inlined in the
monster cast tick and the melee kernel) stores the amount at
`ctx[+0x83C + i*4]` and the pool slot at `ctx[+0x318 + i*2]`. So past the seed
entries `0..count` are this action's hits, and the seed adds each back onto
its slot's bar (`RetailBattle::action_hits`, `pre_action_hp`). A push is not
always on the bar yet: the monster cast tick stores the HP beside its push
(`0x801E1960`), but the melee kernel banks each swing in the victim's word
`+0x00` (`0x801EDB40`) and takes the whole bank off `+0x14C` later
(`0x801EEA3C`, zeroed at `0x801EEA74`), so what the bank still holds is not
added back (`battle_vahn_tri_somersault_super`: `242` pushed, `442` banked,
the monster at full HP). Ahead of the
seed (the round states and `0x0C` itself) the ring is the previous action's,
and a count past the ring's eight entries has lost its first hits; both are
left alone. A slot the action left at `0` keeps its HP: reviving a kill is
[`action_victims`](#driving-to-the-phase)' job. The HP channels still score the
seed against the capture, so the snapshot they read is taken with the hits
landed.

The replay deals those hits again on its own stream, and its damage rolls
are not retail's. The amounts move more than the bars: a combo's closing hit
commits the defender's knockdown `+0x1F1` when the string's total passes a
quarter of a survivor's maximum ([battle-action-helpers](../subsystems/battle-action-helpers.md)),
and the knockdown's get-up ends on a root step of hundreds of units.
`noa_levelup_fight_pre`'s Noa totals `19` on Gobu Gobu's `76` - no more than
the quarter, so he flinches and stands - where the replay rolled `21`,
knocked him down and stood the fight 300 units and 74 yaw units off. So a
party melee capture seeds the replay with its hits
(`legaia_engine_capture::melee_hits`, `LEGAIA_BATTLE_MELEE_HITS` for the
image child): the ring's pushes in order, each landing its amount where the
ring still holds it (an amount reads `0` once its number has left the
screen), and the string's total `DAT_8007BD14` - the `TOTAL` the combo
cluster draws, which the melee kernel's HP write stores - which the hit that
lands the total completes (`BattleState::forced_melee_total`). The rolls
still draw, so the stream advances as retail's did. `noa_levelup_fight_pre`
reads `camera` `.970` to `1.000` and `image` `.790` to `.996`.

A party **row-aimed** cast (Theeder's `0x82`, and `0x86` / `0x8D` / any
every-enemy cast) pushes each struck seat on the ring with a `0` amount and
adds the hit to its row's halfword in the value window `0x801F6980` instead
(rows listed at `0x801F6978`, [battle-hud](../subsystems/battle-hud.md)). Where
every push of the action reads `0`, `action_hit_sequence` and `action_hits`
take each listed seat's amount off the window, so the bars are seeded ahead of
the hits and the replay's cast lands retail's amounts: the seed rides an
in-flight cast too (`SeedPlan::Cast`, seeded with `LEGAIA_BATTLE_INFLIGHT` on
both sides), and the module's own roll (`World::summon_module_roll`) or the
fold takes the struck seat's push wherever it sits, the module's push order
(`3 / 5 / 4`) not being the fold's. `theeder_summon_value_rows_rising` read
rows `279 / 274 / 280` against retail's `270 / 270 / 283` and `enemy_hp` `.75`;
seeded, the rows match and `enemy_hp` is `1.0`. A harness seat: the rolls
still draw.

An unknown amount ahead of a known one leaves the known tail its room, and
the last unknown hit ahead of a tail the ring still holds whole takes what
the total leaves after it, so that tail lands its own captured amounts.

A string longer than the ring has wrapped it: push `i` sits in entry
`i mod 8`, the cursor `ctx[+0x262]` folding from the seed's zero, so the
newest eight are read there and each older push is an unknown amount on the
slot its overwriter struck. The count still names the string and the total
still lands. `gaza2_card_pre_neo_star_slash` (nine pushes, Noa's Hyper Art)
replayed `5 HIT` / `TOTAL 507` unseeded against retail's `9 HIT` /
`TOTAL 766`, and `cort_evolved_card_pre_doomsday` (ten) `TOTAL 1897` against
`1978`.

The ring also counts the string. A blocked swing skips the melee kernel's
damage body (`bne s7,zero,0x801EE6D4` at `0x801ECB60`) and with it the push,
so the ring holds one entry per hit that connected, and the block itself is a
`rand()` roll ([battle-formulas](../subsystems/battle-formulas.md#block-roll)).
`battle_melee_hit_spark`'s Vahn queues three swings and Somersault against a
Gimard that can block, and the ring holds three pushes - two expired, then
the art's `15` of `29`: one swing was blocked. A replay that connected all
four handed the third swing the `15` and the art the `2` left of the total,
drew `2` on screen and knocked Gimard `28` units further. A party melee
capture therefore wants a stream whose drive pushes as many party hits as
the ring holds (`EngineBattle::action_pushes`, the engine's
`BattleState::party_melee_pushes` across the drive): a stream that reaches
the phase on another count is kept as the fallback while the rest are tried,
and the first such run is kept when none matches. On the matching stream the
frame draws `15` and Gimard stands on his captured `(-6, 405)`.

The ring's timers also say which pushes the capture's own clip landed: an
entry's timer gains `0x10` a vsync and the close-up accumulator `ctx[+0x87C]`
`8` since the acting clip's commit, so a push under twice the accumulator is
the clip's (`battle_melee_hit_spark`: accumulator `256`, the `15` at `288`,
the two expired pushes at `608`). The seed carries that count with the clip
id (`MeleeHitSeed::own_clip`, `@clip:pushes` on the env form), and a hit from
another clip that reaches those entries takes an unknown amount instead
(`BattleState::forced_melee_own_clip`). So where the image child's stream
connects a swing retail's Gimard blocked, the Somersault still lands its `15`.

A monster's cast (`+0x1DE == 2` on a monster seat) pushes its hits on the
same ring, and its replay seeds them the same way: the cast's hit on the
ring's front slot takes the pushed amount (`World::cast_spell_on_slots`).
`battle_gimard_tail_fire_*` push `16` on Vahn, which the replay rolled as
`14` per vsync and `17` on retail's cadence, and the `DAMAGE` readout and
the HP bar in the frame now read retail's.

### The shot an earlier actor left

A pre-cast capture parks in `0x0A` behind whoever acted before the caster, and
the camera still [frames that actor](../subsystems/battle-stage-camera.md#how-a-frames-camera-is-chosen),
landed. The drive runs a spent party member's Spirit ahead of the caster in its
own key order and sits a spent monster out, so its last actor is often not
retail's and sometimes cannot be. When the seat `ctx[+0x13]` reads a spent key
(`camera_align::prior_framing`; a live key means the prompt's case 9 has framed
since), the steer token `e` stands the camera on the framing law over the
capture's inputs: category, target, style and depth, on the captured ground. The
score still tests the engine's case 6 and case 8: no pose is read from retail
but the orbit's yaw clock. Nothing else writes a heading ahead of the seed, so
every placed combatant takes its captured one (`seeded_facing`).

The child's frame takes one more step. The bits read clear in RAM (the `0x5A`
sweep, and no ghost below state `0x0B`), yet the displayed frame is two passes
older, from the last actor's Done tail, so a monster near the camera draws as a
[near-camera ghost](../subsystems/battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68)
(`World::refresh_prior_action_ghost`). `ropeway_curry_devil_pre_cross_beam` read
`.540` with the Curry Devil solid across the frame and `.883` with it ghosted.

| State | `camera` | `image` |
|---|---|---|
| `kor_ghost_knight_pre_v_windhash` | `.593` to `1.0` | `.254` to `.925` |
| `chitei2_kemaro_v2_pre_lava_breath` | `.638` to `1.0` | `.256` to `.887` |
| `ropeway_curry_devil_pre_cross_beam` | `.655` to `1.0` | `.266` to `.883` |
| `deene_garnet_pre_heal` | `.590` to `1.0` | `.363` to `.932` |
| `rugi_rogue_pre_rogue_wind` | `.564` to `1.0` | `.507` to `.959` |

### Rewards already granted

A capture on the results frame or after it (`SpanGate::Results` / `Exit`) holds
the party past the EXP grant and the level-up applier `FUN_801E9504`. The seed
replays the fight, which grants again, so `RetailObs` takes the grant back first.

| Grant | How the capture shows it | Take-back |
|---|---|---|
| EXP + level-up | every living member holds the share `gp+0xA04`; a levelled member carries its level-up byte `ctx[+0xE + k]` (the level-up window's mask) and a record stat window `+0x11C..+0x12D` apart from the live window it is mirrored into one phase later | `retail_compare_battle::ungrant_results_rewards`: remove the share; on a member with its byte raised, restore the live values and lower the level byte by one (`noa_levelup_banner`) |
| Magic level-up | the summon return's level check `FUN_801E70BC` bumps the cast spell's level byte and stores the banner element `0x65` on `ctx[+0x26]` (`0x801E723C`), which the next action seed clears | `retail_compare_battle::ungrant_magic_level_up`: lower that spell's level on the acting member's record by one, leave its XP so the replayed cast levels it again (`shiny_refactor_gimard_levelup`) |

Without the take-back the replay grants nothing the second time and the engine
frame shows no "level increased" line or banner. The windows alone are no
witness: they part for good on a member the applier never touched, whose live
window carries what the record's never sees.
`battle_jou_noa_finisher_hold_retail`'s Noa, level 99, holds `+0x124 = 398`
against the live `+0x112 = 477` from the fight's opening on, and read off the
windows she went back to 98 for the replay to level again, under a "Noa's level
increased!" line retail's frame never showed.

The drop is the report's own: the drop roll draws `rand()` behind the members'
level-ups (`0x8004F3D8..0x8004F5A0`), on a stream the replay does not share. A
won capture on the results frame or past it reads the report buffer
`ctx + 0xA9` for the drop row's item escape `0xC2 <item>`, or the `G.` it ends on
without one (`RetailBattle::results_drop`), and the drive seeds that outcome
(`ActionSteer::loot`, `BattleState::forced_drop`): the roll still draws. Rolled on
the replay's own stream, `battle_jou_gala_finisher_hold_retail` showed a Healing
Flower row retail's report does not have. With the level-up gate the two
finisher holds read `image` `.841` to `.991` (Gala) and `.861` to `.994` (Noa),
harness only.

### Field script state and surprise openings

- **A parked dialogue.** A settled field carries its script state into the
  fight: in `nilboa` the settle leaves the Nivora duel's dialogue parked on a
  text page when the encounter is forced. Retail cannot show that box over a
  fight - its pager `FUN_801D84D0` lives in the field overlay (PROT 0897, slot
  A), which the battle overlay replaces. The engine matches:
  `World::script_dialog_panel`, which both hosts draw the box from, answers
  `None` in battle mode.
- **Render-coupled clip ends.** A battle clip's end is read off the window's
  pose sampling, so an effect-script spawn can land a few ticks apart between
  the headless seed and the child (the Delilas Spirit band `0x47`). Compare a
  per-tick trace of `World::rng_state` and the action SM from both sides to
  find such a split.
- **Surprise openings.** A seed whose entry rolled a formation advantage
  (`ctx+0x290` / its latch `+0x291`: a back attack or a pre-emptive strike) is
  passed over, except on an opening capture
  (`EngineBattle::surprise_opening`). A capture of a running fight is not its
  opening round, and a surprise opening hands one side a round of swings
  between the HP / MP the seed wrote and the replayed action, which reads as an
  HP miss.
  A scripted back attack (`formation_ambush_scripted`, `FUN_80051D84`'s two override
  arms: monster `0xA7` Lapis anywhere, `0x3D..=0x3F` on maps `0x0C` / `0x15`) is not
  a draw. Retail's fight opened on the same round, every stream takes it, and
  passing them all over scored the first stream at the ambush's prompt. It does
  not count as a surprise; the party instead stands back on its seeded HP and MP
  at the first prompt (`battle_deene_lapis_strike`: Vahn `5420` against the
  capture's `9999`). The capture's initiative keys are a later round's
  remainder, so they stay off the party for that round: the side lockout
  (`FUN_801DA780`, `0x801DAA40`) zeroes the party's keys, and the capture's
  live ones seeded over it gave each member a no-input swing retail's ambush
  never runs (Vahn's took Lapis `144` below the capture's `64800`, `enemy_hp`
  `.750`). Unless the capture stands inside the ambush round, the party's keys
  are seeded `0`.
- **The harvest probe's restores.** A capture whose party maximum the probe raised
  (`LEGAIA_TOUGH=2`, `RetailBattle::party_seat_pool_raised`) carries the probe's HP,
  restored at every round prompt. A drive that runs rounds ahead of the capture's own
  makes the same writes at its round prompts (`ActionSteer::tough`,
  `tough_round_restore`), or the monsters' swings in those rounds stand on the
  capture's party.

A capture can also stand inside the ambush round the entry rolled: a monster on its action
with `ctx[+0x291]` latched and every party key the zero the round's seeder left
(`RetailBattle::in_formation_round`, `battle_deene_lapis_lapis_wave_mid_cast`, whose monster
`0xA7` always ambushes). No prompt comes ahead of that action, so the seed samples the
combatant channels at the sweep's end instead of at a prompt the cast has already passed.

### Placing the phase

The capture's command-flow byte `ctx[+0x06]` picks one of five plans
(`SeedPlan`):

| Retail `ctx[+0x06]` | Plan | What the engine runs |
|---|---|---|
| `0xFD`, `0x00`, `0x0A`, `0x0B`, `0x0C`, `0x14` | opening | nothing past the battle-mode flip; sampled there |
| `0x1E` | prompt | the opening to the first round prompt, then a fixed settle |
| a selection state above `0x1E` | menu | the pad path from the prompt to that surface, on the member cursor `ctx[+0x13]` ([below](#driving-to-the-phase)) |
| `0xFF`, summon band | cast | the capture's cast replayed ([below](#replayed-casts)) |
| `0xFF`, anything else | action | the pad path through rounds until the action SM holds `ctx[+0x07]` on seat `ctx[+0x13]` |

**The entry band** is everything below the round prompt
([battle](../subsystems/battle.md#the-battle-open-flow---ctx0x06-from-the-intro-timer-to-the-first-swing)):

| `ctx[+0x06]` | Meaning |
|---|---|
| `0xFD` | SCUS battle init's own store (`FUN_80055B6C`, `sb v0,0x6(v1)` at `0x80055FA8`), before the overlay's init writes `0x00` |
| `0x0A` / `0x0B` | the intro timer |
| `0x0C` | the boss stage module's baton |
| `0x14` | the one-frame turn setup |

Every value decodes to the engine's `Idle`, so an opening capture is compared
with the engine before its own opening has run, and its frame is taken there
too (`BattleDrive::Opening`): the first battle frame whose monsters are bound,
and for a capture past the intro timer (`0x0C` / `0x14`) the first one whose
enemy-name labels have cleared.

The engine holds every surface of the opening as retail does
([the open's timeline](../subsystems/battle-command-flow.md#the-opens-timeline)):
no round start, prompt or pad until the sweep and the name hold are over, so an
opening capture's flow word reads no prompt either. The sparring fight's caption
hangs off the same round start, and the evolved Cort's arrival holds flow `0x0C`.
The seed waits the hold out before it counts ticks to a capture past the prompt.

**The entry sweep.** An opening capture's `camera` reads the
[battle-entry sweep](../subsystems/battle.md#the-battle-entry-sweep) the SCUS
frame driver runs before the battle tick. The driver's entry counter `gp+0x330`
says how far in each capture is:

| State | `ctx[+0x06]` | `gp+0x330` | Pitch | `TR` |
|---|---|---|---|---|
| `v0_1_battle_loading_tetsu` | `0xFD` | `0x84` | `60` | `(0, 1472, 6912)` |
| `s5_tetsu_battle` | `0x00` | `0xAF` | `16` | `(0, 2010, 3552)` |
| `gaza2_card_battle_init`, `cort_evolved_card_battle_init` | `0x00` | `0x97` | `60` | `(0, 2384, 5696)` |

An opening capture is taken once the engine's own sweep has run as far
(`entry_sweep_reached`; the counter rides the drive as
`opening,<swept>,<counter>`), and a counter of `0xFF` - the sweep over - waits
for the engine's to end. "As far" is the engine pass whose counter lies
nearest retail's, the earlier on a tie: the counter advances by the frame step,
retail's step varies with load, and `s5_tetsu_battle` reads an odd `0xAF` on a
step of `2` that the engine's even counter steps over. Its case-2 glide has run
six passes there (eye Y and Z a third of the way from where the drift left
them, `(10/12)^6`), the engine's pass at `0xAE`. Every other battle capture was taken after the sweep,
since retail's battle tick opens no prompt under it. So the seed waits the
engine's sweep out before it counts the first prompt, the in-flight cast seed
dispatches only at that prompt, past the name hold, and the image child's pad
drive holds until then.

**A round prompt's camera can still be on its far framing's arm.** The
prompt's first frames walk the case-9 table the round's opening armed, from
the close-up the entry sweep (or the arrival module) left: the menu SM leaves
before its state arm, which is what re-arms case 9, while the chips unfold
([battle-hud](../subsystems/battle-hud.md#the-round-prompt-opens-on-a-glide)).
That table is linear - `FUN_801D829C` gives each component `ceil(|gap| /
0xE)` a frame, once - so `gap / inc` on any component still short of its
endpoint is the frames it had left. `gaza2_card_first_menu` reads TR z `6750`
on `7800` at `353` a frame (three frames left) and `cort_evolved_card_first_menu`
TR z `7294` at `255` (two); the displayed frame is the display lag earlier
(`RetailBattle::menu_glide_left`). The engine's own arm stands as far along on
the captured frame (`LEGAIA_SEAT_MENU_GLIDE_LEFT`,
`BattleCamera::align_menu_glide_frames_left`), its yaw left to the orbit. On
the fixed settle tick the engine's arm had landed long before, framing the
whole formation where retail's frame is still behind the leader's back:
`gaza2_card_first_menu` `0.634` to `0.921`, `cort_evolved_card_first_menu`
`0.338` to `0.930`. The headless `camera` channel takes the same seat at the
RAM's own instant, with no display lag (`RetailBattle::menu_glide_left_live`),
since it reads the live pose rather than the frame on screen.

The engine's arm sets out from the pose its own sweep left, so its increments
miss retail's by a few percent (`gaza2_card_first_menu`: TR z `344` a frame
against `353`), and at hundreds of units a frame that is a body's width on a
close-up. The image child therefore stands on retail's own table
(`LEGAIA_SEAT_MENU_GLIDE_POSE`, `displayed_menu_glide_pose`): each walking
component's live word less the lag's increments. A component the table has
landed keeps the engine's walk: pitch reaches `32` at `3` a frame well ahead of
the translation, and the table no longer says when. `gaza2_card_first_menu`
`.944` to `.963`, `cort_evolved_card_first_menu` `.932` to `.944`.

The evolved-Cort prompt's residual does not move with its cycler or scroller
seats: removing `LEGAIA_SEAT_CLUT_FX` or `LEGAIA_SEAT_VRAM_RECTS`, or moving the
hue add anywhere through `0..128`, leaves the frame's score and error as they
were, so the flesh shell's palette is not on that close-up. Nor does the
leader's idle (the frame's party all hold clip `0`; their displayed cursors
are the seated ones, and a keyframe either way scores lower). What is left is
geometry: the arrival column's lower ring a few rows off on the left, and the
floor edge at the lower right three or four rows low, with the camera pose
itself on its optimum (a quarter of one frame's increment in any component scores
lower).

**The arrival's columns date a prompt capture.** A round-prompt capture of the
evolved-Cort fight stands somewhere in the life of PROT 0968's crystal columns
([battle-command-flow](../subsystems/battle-command-flow.md#what-the-two-boss-stage-modules-do-overlays-968--969)),
which outlive the hand-back by their own program. The fixed settle tick cannot
place it: `cort_evolved_card_first_menu` holds the first column early in its
fade, ten vsyncs into the prompt, and `cort_evolved_battle_first_menu` none.
The seed reads the column's depth-cue level `+0x78` less the display lag's
ramp (`+0x90 >> 3` a vsync), or that it has gone (`RetailBattle::arrival_cue`),
and the child takes the frame on the engine's own column at that level, or
once none is live (`LEGAIA_CAPTURE_ARRIVAL=cue:<level>|gone`,
`legaia_engine_capture::arrival_gate::ArrivalGate`).

A drive capture of the same fight stands rounds past the columns, while the
replay reaches its first strike inside their life, so their dimmed shells wash
the frame (`battle_jou_cort_181_strike`, `.504` to `.863`). A drive whose RAM holds no
column retires the replay's on the capture frame (`LEGAIA_SEAT_ARRIVAL_GONE`,
`World::retire_arrival_spawns`).

The frame under the sweep is the one two passes older than the RAM, as
everywhere ([a drive's frame](#a-drives-frame-is-the-one-the-display-showed)),
and the counter is part of what moved: the frame driver adds the frame step
to it every pass. The image child takes an opening at the RAM's counter less
the double buffer's own lag (`displayed_lag_vsyncs`, `RetailBattle::image_drive`):
two passes for the PCSX-Redux boss openings, one for `s5_tetsu_battle`, saved
after the flip. The headless channels read the RAM's own counter. The two
differ most in the
[battle-entry fade](../subsystems/battle-stage-camera.md#the-battle-entry-fade),
which falls `0xFF / 0x14` a vsync: the two PCSX-Redux boss openings hold its
block at `25` and show `102` (step `3`) and `76` (step `2`). The opening
also waits for a monster body only while it is drawable or hidden
(`World::battle_body_hidden`): the stage loader blanks the evolved Cort until
his arrival.

A battle state whose RAM does not describe a seedable fight (the context
pointer not yet resident, counts out of range, an empty cell) is kept with a
`battle not seedable:` reason and counted as a classified limit, not as a
seed failure.

A capture-band capture whose whole frame history ran the default step stands on it
(`RetailBattle::frame_step_seed`): the [arm step table](../subsystems/battle-stage-camera.md#what-the-arm-step-table-is)
is one fight's reading, and `zeto_big_wave_mid_cast` ran arm 5 at `2` where the table reads `4`.

That history is the capture arm's own: sixteen entries are the newest sixteen passes,
and a `0x70` capture its module countdown places (`RetailBattle::arm_counted_capture`)
can sit dozens of passes into its arm. The step it names holds from that arm on
(`LEGAIA_BATTLE_FRAME_STEP_PHASE`, `BattleState::frame_step_seed_phase`), and the
band's opening passes run on the engine's priced step, the party's census left on
(`RetailBattle::replay_prices_party_step`). Retail runs them dear: the CD holds `0x6E` /
`0x6F` read the disc under the whole party's draw, and the arms ahead of the capture's
open on those frames' ring. `kor_shade_pre_fatal_decision`'s recording, whose frame at
the word `424` is `battle_kor_shade_fatal_decision_mid_cast`'s display to the pixel,
costs `503..627` hblanks a frame from `0x6E` to arm 1's fourth pass and runs step `3`
through arm 1's nineteenth; its arm 1 drains the word `512` to `-8` and arm 2 opens on
`1016`. Held to step `2` from `0x70`'s first pass, the replay's camera met the countdown
(a module shot is tweened on it) while its bodies and the backdrop record, ticked on
the frame step from arm 0, stood a pass behind: the still's display matched the replay
one pass nearer the gate (`exact` `.4869`, `.9838` with the gate moved a pass on). On the
recording's own steps the gate is retail's and the still reads `.9838`; on the engine's
priced band it reads the same, and `zeto_call_wave_mid_cast` `.4953` to `.9916`, while
`zeto_big_wave_mid_cast`, whose frame is the camera alone, holds `1.0`.

The seed speaks for the capture arm alone. The child names that arm
(`LEGAIA_DIAG_FRAME_STEP_SEED_ARM`, `BattleState::frame_step_seed_until`), and once the
module leaves it the band's arm tables and the ring price the passes again, while the
state's exit still hands the frame back to the ordinary step. Held over the whole band, a
cast channel that runs on from the gate ran every later arm on the capture arm's step:
`cort_mystic_circle_mid_cast`'s seed is arm 1's `4`, its recording runs arm 3 on step `3`,
and pinned to `4` the replay opened arm 4 two vsyncs early, so every ray cue keyed early
(`cast_core` `.9674`, `.9770` released).

### Battle channels

| Channel | Score |
|---|---|
| `enemies` | fraction of retail monster seats whose id the engine seated in the same order |
| `enemy_hp` / `battle_party` | fraction of equal HP, max HP, MP and max MP fields over the retail combatants; max MP is each seat's own `+0x152` on both sides |
| `phase` | 1 when the engine's command-flow state equals retail's `ctx[+0x06]` decoded to the engine's band - and, for a replayed or driven action, the same action-SM state on the same seat; for a driven menu, the same member |
| `bgm` | retail's track word against the field track the engine will resume ([below](#the-track-word-in-battle)) |

`scene`, `mode` (engine `Battle`), `camera`, `flags`, `inventory` and `image`
keep their field meaning. HP / MP current values are seeded, so their misses
are what the settle window changed; the max values are the real check
(record-derived on the party, archive-derived on the monsters).

Two kinds of state carry fields the battle channels leave **unscored**, with
both values listed in the detail:

- **`resident_patch` states** were made on a patched disc and replay that
  build's executable; their `enemy_hp` / `battle_party` details say so. One
  patch effect is recognised rather than flagged: under a `shiny-seru` resident
  patch, a monster maximum that reads exactly the boost's `x135/100` (truncated)
  over the engine's disc value is the patch's write at battle init. The three
  `shiny_refactor_gimard_*` states hold `133` over the disc's `99` HP and `27`
  over `20` MP. Any other difference on those states still scores.
- **`ram_injected` fields** (`p0.mp_max`) name what a capture probe wrote into a
  combatant **after** battle init. Battle init copies each party record's maxima
  into its actor once (`FUN_80053CB8`), so a record poked later carries the
  probe's value while the actor keeps the copy: `evolved_0x90_midcast` /
  `_0x91_midcast` (`autorun_evolved_cast.lua`) grant `999` MP into Vahn's record
  (`+0x108` / `+0x10A` / `+0x11E`) over an actor whose `+0x152` still reads `27`,
  and the engine, seeded from the record, reads `999`.
- **A party seat's maximum MP off its record** is the fight's own: battle init
  copies the record's `+0x108` into `+0x152` once, and Lapis Wave (`0x801F6D1C`)
  or Fatal Decision moves the seat's alone. A replay seeded past such a cast
  never runs it, so the seed stands the seat on the capture's word
  (`RetailBattle::party_seat_mp_max_off_record`, the bar seed's `mp_max`):
  `battle_deene_lapis_strike` holds `0` on every seat over records of `602`,
  `509` and `660`.

### Driving to the phase

A drive crosses the command band in a few ticks, far under a player's presses, so
what those ticks would have finished is landed under it. That covers the command
surfaces' glides (`release_command_pad_hold`) and the side-band read the round-start
pick raises (`World::land_command_band_sideband_read`): without it the first turn
holds in `0x0B` for the read's time, which no capture shows. Every library
state in action states `0x0A` to `0x0C`, or on flows `0x28` and `0x6E`, reads the
stage `ctx[+0x276]` back at `0`.

A menu or action capture is reached through the engine's own command surfaces
(`BattleDrive`), one press every other tick so each press is an edge. The image
child runs the same drive (`LEGAIA_BATTLE_DRIVE`) and captures the first frame
that holds the phase; a drive the headless side never completed is not imaged.

**What each seat commits.**

| Seat | Commit |
|---|---|
| Members ahead of the capture's seat | a plain Attack: the ring's Left arm, `Auto`, the first target |
| Members ahead of a menu capture's seat that committed Spirit | Spirit (the ring's Down arm), read off each seat's `+0x1DE = 4`: the commit log draws each member's committed command (`delilas_che_hammer_gaps_v3`'s Vahn and Noa) |
| The capture's seat, menu capture | the arm that leads to the captured surface: Left then `Command` for the arts entry `0x50`, Up for the item window `0x3C`, Right for the magic window `0x46` |
| The capture's seat, window target capture | the window's arm, then Down onto the row that holds the seat's `+0x1DF` (the bag item or spell under the cursor) and Cross, which raises the sub-cursor that row's target flags name (`0x5B..0x5E`, `0x64..0x67`, [battle-command-flow](../subsystems/battle-command-flow.md#the-window-target-sub-cursors)) |
| The capture's seat, Attack cursor capture (`0x5A`) | Left then `Auto`, each press after the camera's glide has landed, then Right until the cursor rests on the monster the seat's `+0x1DD` names ([below](#the-attack-cursor-is-paced)) |
| The capture's seat, action capture | the same Attack every round; Spirit when its committed category `+0x1DE` is `4` |
| A monster seat that was casting (`+0x1DE = 2`) | casts the capture's spell id `+0x1DF` on its next turn (`BattleState::forced_monster_cast`, with the capture's already-debited MP credited back), at the seat `+0x1DD` names whatever the record's shape says (Slime Divide's scripted arm stores the caster under an all-allies shape) |
| The party, on such a monster-cast drive | Spirit instead of Attack, so the caster is still standing when its turn comes (Zeto's two mid-cast captures sit in a party that kills him in two swings) |
| Any seat, message box on screen | Cross |

Monster seats are translated from retail's fixed pool slots `3..` onto the
engine's seating straight after the party.

#### The Attack cursor is paced

The cursor's case-1 shot turns the yaw to `0x800 - bearing(target -> focus)`
off the camera's **live** focus (`0x801D5A6C..0x801D5AD0`,
[battle-stage-camera](../subsystems/battle-stage-camera.md)), so the yaw it settles
on depends on how far the ring's close-up had glided when the cursor opened.
The screen walk that records a cursor capture idles between presses and the
close-up has landed on the member; a drive pressing every other tick opened
the cursor with the focus still a few hundred units short, and the shot
stood some `0x700` round. The drive waits out each glide before it presses
toward the cursor - a harness pacing, which no play path reads - and walks the
cursor onto the captured monster (`BattleDrive::Menu`'s `pick`). On a
three-monster rugi fight recorded for the cursor (Barra, Barra, Slippery)
that moved the camera `.875` to `1.000` and the frame `.717` to `.996`; the
Gaza cursor states are unchanged.

**Arts strings.** A party seat whose committed queue `+0x1DF..+0x1EE` holds an
art starter (`0x19` / `0x1A`) entered its turn through `Command`, so its drive
takes `Command` too and confirms the string the arts entry preseeds from the
character record (`FUN_801DA34C`). `Auto` builds a different queue under the
same state byte. Three refinements:

- **Gauge.** When the seat's live gauge `+0x154` stands above its base `+0x156`
  (a Spirit turn the replay does not play extended it), the drive restores it
  before the round. The extension selects the saved string's band and pays for
  its arrows: `player_steal_skeleton_banner`'s five-arrow `0F 0E 19 27 0E 19 27`
  needs the `153` gauge over the `104` base.
- **Entered arrows.** The saved string is not always the turn the player
  entered. `battle_melee_hit_spark`'s Vahn holds `0F 0E 0F 0E` in band A while
  his committed queue `0D 0F 0E 19 27` is Right Up Down Up; a bare confirm would
  strike Up, Down, Somersault, Down and sit in `0x20` on the last Down swing
  where retail plays the Somersault. The drive therefore carries the committed
  queue, reads it back as entered arrows (swings as they stand, each starter +
  art pair as its art's last arrow) and, when neither band holds them, writes
  them into both before the round. A collapsed Hyper Art pair reads as the
  art's whole string (`koru_pre_*`: Gala's `1A 1D` is Lightning Storm's
  `R R U L`; read as its last arrow alone, the replay struck one Arms swing and
  the Done-band frame scored `image` `.352`). A queue the reading cannot
  invert (a Super or Miracle tail) keeps the saved string.
- **Strike cursor.** On a strike-loop age capture whose clip is a dynamic art
  slot (`0x10` / `0x11`) - the clips the swing-clip gate leaves open - the
  strike cursor `ctx[+0x15]` is gated too, since the age alone matches the
  turn's first clip that runs as long (`battle_vahn_tri_somersault_super`'s
  Somersault sits at cursor `5`; the age alone takes the first Down swing at
  `3`).
- **Latched id.** The same captures also gate the acting seat's latched raw
  staged id `+0x1DB`, the byte the anim commit copies before it rewrites an
  id `>= 0x10` to its dynamic slot (`0x8004AEB0..0x8004AEB8`). A starter and
  the art behind it both install into slot `0x11`, and once the strike loop
  has staged the art and hit the terminator the cursor names both:
  `minigame_muscle_dome_retail_skeleton_hyper_arts` holds Vahn on the Hyper
  Art `0x1E` at accumulator `0`, the pass it committed, and on clip and cursor
  alone the drive took the first `0x1F` pass, with the SpecialStarter `0x1A`
  still playing (`image` `.184` to `.642`).
- **Depth.** The commit zeroes the accumulator after its pass's framing ran, so
  the RAM's depth is the art arm's one-frame shot (`FUN_801D71B8`, `a3 = 2`),
  which lands that pass and leaves `ceil(gap / 2)` in the table. The frame on
  screen predates it and stands that gap behind
  (`RetailBattle::displayed_commit_live`): `1945` with step `103` is `2151`, and
  a scan of the frame's depth peaks at `2150`, where the speed lines land too.
- **Label.** That pass is also the one the art-constant arm of the anim
  commit places and opens the art's name label on (`FUN_8004C650`, then
  `FUN_801D8DE8(0x4C, 0)`, `0x8004BB5C..0x8004BC40`), and the displayed
  frame is older than the commit: the frame shows no label. When the
  latched id is the queue's first art constant and the close-up accumulator
  (zeroed by the same commit, `8` a vsync) is younger than the display lag
  (`RetailBattle::move_label_unseen`), the image child closes the engine's
  label on the captured frame (`LEGAIA_SEAT_MOVE_LABEL_UNSEEN`).
- **Camera behind the commit.** The same pass's framing ran ahead of the
  commit, so the RAM's step table still walks the clip before's arm (TR z
  `1945`, where the art's own arm reads `1817`) and no glide of the engine's
  agrees with its endpoints. The capture takes the live pose outright
  (`RetailBattle::camera_behind_commit`, `LEGAIA_SEAT_CAM_BEHIND_COMMIT`,
  `BattleCamera::align_commit_pass`): `image` `.678` to `.706`, `camera`
  `.986` to `1.0`.
- **Speed lines.** The rays behind the banner are a static part, the
  effect-script table arm's code `45` (record `0x801F5628`, library mesh
  `13`; codes `10`, `46` and `47` seat the same fan). Its program never
  moves it, so the RAM's position and banks are every frame's since the
  seat, and the capture seats them (`SPEED_LINE_RECORDS`): the replay had
  seated its fan on its own ground, about eight units and `19` angle units
  off, and every ray stood a few pixels wide of retail's (`image` `.874` to
  `.980`). Vahn's pose is what is left, and the display lag cannot move it:
  the SpecialStarter's event-path cut
  freezes every slot until the art commits
  ([battle-actor-rendering](../subsystems/battle-actor-rendering.md)), so
  the child's frames from tick `460` to `536` of the drive draw one pose, and
  any retake inside that span (`LEGAIA_CAPTURE_DISPLAY_LAG` `3` or `18`)
  lands on it. The gate's own tick `538` is the art's first pass.

**Harvest pacing.** A party-strike capture played by `autorun_battle_harvest.lua`
(scenario topic `harvest`) had its arts target cursor confirmed 24 vsyncs after
the entry's own confirm, about the `0xC`-frame tween of the case-1 shot that
confirm arms (`0x50 -> 0x5A`, `FUN_801D388C(0xC, 0)` at `0x801D20B0`). The drive
confirms on the next tick everywhere else, so on these captures it holds the
cursor until the camera has landed (`ActionSteer::harvest_pacing`,
`CorpusEntry::harvest`): the round's first framing then starts where retail's
did. `battle_ropeway_party_gala_flying_knee_mid` reads `image` `.592` to `.910`,
`camera` `.964` to `.981`; `battle_garmel_party_noa_lizard_tail_mid` `.819` to
`.891`; `battle_garmel_party_vahn_hyper_elbow_mid` takes its `camera` to `.997`
while its frame falls `.834` to `.749`, the focus `30` units off on the image
child's walk back. A state the probe did not play keeps the next-tick confirm:
paced the same way, `battle_vahn_tri_somersault_super` fell `.957` to `.823`.

**The strike loop's framed body.** That focus was not the walk back's. Case 7
re-arms every pass on the midpoint of the attacker's and the target's body pairs,
read ahead of the pass's draw, so the RAM's arm framed the pair the previous
pass's decode left, while a state saved after the draw holds the new decode.
Across a clip commit the two stand far apart: the Hyper Elbow state holds Vahn's
body `(214, -87)` on the art's first keyframe, and the arm read `(156, -48)` on
the clip before, at cursor `120` (the endpoint `(44, -13)` is that pair's midpoint
with the target's `(-68, 24)`). The clip-record ring `+0x234` keeps each pass's
committed entry, so cursor-ring slot `1` decodes on its own clip's stream and its
live pair off the position ring (`framing_body::body_pair_on_ring_slot`). Stood on
the RAM's pair, the image child armed its framing `40` units off retail's endpoint
and the alignment carried that gap into the focus (`(159, -70)` on screen where the
walk back read `(115, -41)`). The capture stands the acting seat on the framed
pair when that pair, and not the RAM's, is the one the endpoint names
(`camera_align::strike_framed_body`): `image` `.749` to `.919`,
`battle_ropeway_party_vahn_slash_kick_mid` `.676` to `.722`,
`battle_jou_party_vahn_chain_late` `.919` to `.961`, four strike `camera` channels
to `1.0`, and no state of the 396 strike and party states lower. The walk back
itself holds: decoded on the ring, the endpoints the two passes behind the RAM's
chased are `(43, -14)` and `(53, -16)`, so the focus target did not follow Vahn's
moving body there, and a forward probe from the state (re-arm, then a step of
`inc * step`) reads the walker the walk back assumes.

**Target.** A party attack capture's target byte `+0x1DD` is the monster the
player picked. The drive walks the target cursor (the command picker's, or the
arts entry's) onto that row before confirming: the strike shots look at the
target, and the picker's default row is whichever monster earlier turns left
first in the ring.

**When the phase is held.**

- A menu phase is held when the engine's flow state equals the capture's and,
  for a per-member surface, the member is the same. It also waits for the battle
  camera's glide to land (`BattleCamera::is_gliding`).
- An action phase is held when the round is executing and the same seat holds
  the same `ctx[+0x07]`.
- A menu surface, once reached, is then held with no input for `MENU_HOLD_TICKS`
  before it is sampled, on both the headless seed and the image child. A retail
  menu capture is a surface the player sat on, so its camera has finished the
  transition that opened it (the case-`0` glide onto the member, or the
  submenu-exit swing back to the far framing on the commit confirm). Sampled on
  the tick the surface opens, `camera` reads the transition's first step.
- The drive gives up after its budget or when the fight ends, and the `phase`
  detail then reads `driven by pad, never reached`.

**What is read where.** A drive plays rounds the retail history did not. A
driven capture's combatant, bag, flag and track channels are read at the first
prompt, before the drive - where the seed placed them - and only `phase` and
`camera` at the phase itself.

A drive that cannot reach a phase is a real finding, not a seeding limit. Two
engine behaviours the drive depends on: a Spirit commit plays the spirit band
`0x46..=0x48` (retail's seed sends category `4` there unconditionally,
`li v0,0x46` at `0x801E2F5C`), and the battle flow byte follows the player into
the item / magic / arts windows
([battle](../subsystems/battle.md#how-the-engine-raises-the-flow-state)).

#### Placing a capture inside a state

Every action-SM state spans frames. The drive reaches each on its first tick,
while a retail capture sits wherever the save was made, so a capture is placed
inside its state by retail's own clocks (`SpanGate`):

| Capture | Gate | Retail words it is placed by |
|---|---|---|
| Any action state | `SpanGate::Age` | close-up accumulator `ctx[+0x87C]` |
| Results sequence (past the end signal) | `SpanGate::Loading` / `Results` / `Exit` | `_DAT_8007BD2C`, `ctx[+0x6CE]`, `gp+0xA54` |
| Done band `0x51` / `0x52` | `SpanGate::DoneHold` | countdown `ctx[+0x6D8]` |
| Capture band `0x6E` / `0x6F` / `0x70` | `SpanGate::CaptureFade`, `BattleDrive::steer` | `ctx[+0x87C]`, `ctx[+0x6D0]`, `ctx[+0x6DA]` |
| `0x00` / `0x0A` / `0x0B` | `SpanGate::Landed` | tween table `ctx[+0x118C]`, seat from `ctx[+0x274]` |
| `0x70` under a directed module | module arm + countdown, or the arm alone (`PHASE_ONLY`) for a body that gates on no module word | `ctx[+0x279]`, [`capture_countdown_va`](../subsystems/cast-module.md#a-capture-class-module-owns-the-camera-in-0x70) |

**The Attack arm's seed pass.** A `0x14` capture with the yaw counter still
on the seed's `0x200` rung is the one pass after the seed, which the rung
names, so its `SpanGate::Age` is met on entry (`accum` `0`). The capture's
`ctx[+0x87C]` there is the acting seat's idle clock, not the action's: the
anim commit zeroes the word at every re-commit of the looping idle
(`0x8004BF50..0x8004BF78`), so it counts from the idle's last wrap, a phase
battle setup drew under a stream a pinned replay does not share. Gated on
the word, the `super_queue_replace_*` drives met `96` only while the engine
restarted the seat's idle at the seed, which retail never does
([settled](../reference/re-settled-threads/battle.md#the-action-sms-idle-request-keeps-a-playing-idle)).

**A caster idling into the capture band.** The image child seats a body
idling in the band `0x6F..=0x71` on the capture's own cursor, since the band
stages no clip on it. The band's entry `0x6E` is seated the same way: a caster
still on its idle there has staged nothing since the seed, and on a pinned
replay its loop's phase is the replay's. `nivora_duel_mid_blazing_slash`'s Gala
goes from `.985` back to `.996` (harness-only).

**A directed body with no module word.** PROT 0962's charge bodies wait on
the caster's cursor, so `capture_countdown_va` names no word for them. Their
`0x70` captures are still held to the capture's arm
(`battle_drive::PHASE_ONLY`), for a body the engine directs only; without it the replay is filmed on the band's first tick. `koru_blade_breath_mid_cast` sits in arm 3, and its `camera` reads `.862` gated, `.763` without.

Past arm 0 the arm alone places the capture a pass early: the arm's clip commit zeroed
the close-up accumulator `ctx[+0x87C]` and every pass's framing call advances it, so the
capture's word says how far into the arm it sits. The gate waits for the engine's
accumulator to reach it. `battle_tunnelc_xain_bloody_horns_mid_cast` reads `16`, one pass
past the walk's commit; taken on the arm's first tick its retake fell on the band's `0x6F`
frame, and `image` read `.719` where the gate's own pass reads `.799`. Arm 0 commits no clip
of its own, so its word counts the band and the arm alone stays its gate.

That later gate stands inside the walk arm's case-6 follow, which re-arms every pass
toward an endpoint the RAM holds; where it set out from is the replay's history. The
headless channel takes retail's live camera there (`RetailBattle::walk_arm_follow_aligned`,
`BattleCamera::align_module_shot`), with the yaw put as far short of the engine's endpoint
as retail's stood from its when the two endpoints agree within the yaw ease band (the
follow heads for `3653` against retail's `3658`): `camera` `.878` to `1.000`. The image
child keeps the displayed pose its `LEGAIA_BATTLE_CAM_ALIGN` seats, since walking the
follow's table back stops on its last re-arm, not on the frame on screen.

**A shot armed past a skipped walk-in.** Those bodies' arms 0 and 1 walk Koru
into reach and frame him through case 6 on every pass; a retail film of the
walk (`koru_pre_thunder_needle`, 36 vsyncs of arm 1) swings that framing onto
yaw `2168`, and arm 2's shot sets out from there. A `0x70` capture stands
Koru on the walked ground, already in reach, so the replay's arms 0 to 2 pass
in a tick or two and its shot would leave from the unturned framing. For
such a capture (`RetailBattle::walk_in_shot_aligned`: a charge body, arm 2 or
later, retail's shot still walking) both channels align the shot onto
retail's pose (`BattleCamera::align_module_shot`; the image child onto the
displayed frame's, walked back along the shot's own table) and the image
child keeps the gate's tick: a display-lag retake would land on `0x70`'s
first tick, ahead of the shot. The three Koru mid-casts read `camera`
`1.000` (`.862`) and `image` `.822` / `.790` / `.789` (`.719` each).

The walk back stops at the shot's origin. Arm 2 builds its table once over
`0xC` frame-step units (`WIND_UP_SHOT_FRAMES`), so a table holding `left`
units to go (`ceil(gap / inc)` on the component that moves furthest a unit)
has walked `0xC - left` since the arm, and the frame before the arm stood on
the walk-in framing the shot set out from. `module_shot_frames` bounds the
walk there for a charge body waiting in arm 3. The Koru mid-casts hold the
table two units in, one step-`2` pass: walked back the lag's two passes their
frames stood yaw `1970`, `198` units round of the shot's `2168` origin, and
read `image` `.943` each at the origin.

<a id="the-module-shots-walk-back"></a>
The walk goes past the origin when the framing the arm cut from was still
walking. Kiss of Death's arm 0 (PROT 0955) builds its shot over `0xC` units
(`li a3,0xc` at `0x801F8808`, builder `jal 0x801D829C` at `0x801F883C`;
`KISS_OF_DEATH_ARM0_SHOT_FRAMES`) out of the magic-capture fade `0x6F`, which
re-arms case 6 on every pass. `battle_map01_lippian_kiss_of_death_mid_cast`
holds the table two units in (pitch `3` a unit with `26` to go, TR z `301`
with `3005`), so the RAM's pass built it and ran at step `2`: the history's
newest entry (`0x2BC`) names the step-`4` pass to come, and a forward film
then moves `4 * inc` a pass. The frame on screen stood one pass further back,
on the fade's framing (`module_shot`, `prior_walks`). That pass walks on the
fade's own case-6 re-arm, which closes a share of its gap each pass: walked
back from the shot's origin it steps `step * ceil(gap / (0xC - step))` away
from the fade's endpoint (`fade_prior_ends`: pitch `0`, TR y `0x500`, TR z the
prescaled `ctx[+0x6D0]` the ramp left, the focus on the caster's live pair).
The yaw walks back on the fade's own endpoint, `ctx[+0x6DA] - facing` with the
counter taken back by the newest pass's drift, or half a turn on for an odd
style (`fade_prior_yaw_end`). The style the fade rolled is not in the RAM (`0x70`
stores `1` over it), but the fade re-armed one endpoint every pass, so the shot's
origin stands within a quarter turn of it and the other candidate lies half a
turn away. The yaw's walk back is as long as its gap is wide, so it is taken
only where the history's two newest passes ran at its rung: on
`battle_map01_lippian_kiss_of_death_mid_cast` (newest entry a clamp, the pass
before it step `2`) the rung's step `3` walks the yaw `20` units past the frame,
and that still keeps the shot's increments (`.999`). `image` reads `.890` at the
origin, `.953` on the shot's increments throughout and `.999` on the fade. Glare's
arm 0 (PROT 0940, `li a3,0xc` at `0x801F6B94`, `GLARE_ARM0_SHOT_FRAMES`) sets out
from the same fade and walks the same way while arm 1 has not yet drained the
module word from its seed: `battle_uru2_nurga_glare_mid_cast` `.957` to `.971` on
the shot's increments, `.999` on the fade's style-`0` yaw (`3634` drawn where the
stand-in stood at `3648`; the backdrop had sat `5` px off).

<a id="a-drifting-arm-walks-back-on-its-drift"></a>
An arm that writes the camera globals itself on every pass walks back on that
drift, not on the table (`displayed_module_drift_live`). Genocidal Cannon's
arm 1 (PROT 0963, `0x801F6C34..0x801F6C8C`) takes `step << 8` off TR z and
`step << 3` off the pitch and adds `step << 4` to TR y every pass, off arm 0's
one-frame cut; the table the RAM holds is that cut, whose increments are its
whole gap, and walked back on them the displayed TR z stood at `-136662`, a
frame of nothing but the HUD. `battle_noaru_songi_genocidal_cannon_mid_cast`
reads `image` `.187` on the table and `.971` on the drift (a harness seat).
The drift is read off the body's camera director on a held pass, and only
where no component it moves sits more than one increment off its endpoint:
Glare's arm 1 (PROT 0940) drifts while arm 0's twelve-frame shot still walks,
and stays on the table.

<a id="a-shot-that-moves-the-eye-alone"></a>
A shot that moves the eye alone walks on the table too. Big Wave's arm 4
(PROT 0946, `wave_camera`) builds a dolly from TR z `z / 2` to `2z` over
`0x100` units with its angles and focus already home, so only the translation
stands off its endpoints while it walks. The walker `FUN_8002149C` adds
`increment * step` to each translation word and stores the endpoint back once
the word passes it in the increment's direction (`0x80021598..0x800215C8`), so a
word short of its endpoint on the increment's side, more than one increment
out, is a table still walking; a drift that moved the eye off a landed table
does not stand there (`module_shot_walking`). Read as a re-armed ease instead,
`battle_noaru_slippery_v2_big_wave_mid_cast` (TR z `4928` on increment `28`
with `4595` to go) drew at `4613`. Its history holds sixteen clamped
entries (`0x2BC`), which the floor would settle, but the stage draws no grid
to confirm against, so a module shot whose history ran one step through the
display lag and the pass before it walks back on that step: two step-`4`
passes, TR z `4704`, where the frame on screen stands (a TR z sweep of the
still reads `.938` at `4613`, `.954` at `4760` and `.988` at `4704`). `image`
`.938` to `.988`; the near body at the frame's right edge, the cream body the
dolly carries in, was this walk back. A harness seat.

Neo Star Slash and Doomsday do gate on module words, which their directors
carry in the countdown the gate reads: PROT 0960's `0x801F8E50` (`scalar *
delta` a pass, the director's own unit) and PROT 0965's `0x801F8370`, which
counts vsyncs and is scaled into it (`capture_countdown_units`). Held to the
arm alone, both captures were filmed on arm 1's first tick, before the
engine's camera had walked arm 0's shot, where retail's word (`96`, `16`)
places the frame most of the way through it: `camera` `.780` to `1.000` for
`gaza2_card_neo_star_slash_mid_cast` and `.734` to `.965` for
`cort_evolved_card_doomsday_mid_cast`.

**How far into the state (`SpanGate::Age`).** The acting actor's clip commit
zeroes `ctx[+0x87C]` and every framing call adds `8 * frame_step`. The drive
takes the first tick in the state whose engine accumulator has run as far; a
state the engine leaves sooner is re-run on the same stream and sampled on its
last tick (`EngineBattle::age_short`). Without the gate a monster's approach
`0x19` or a Spirit band `0x47` scores the glide onto the actor instead of its
framing.

- **Clip gate.** The strike loop `0x1E` commits one clip per queued swing, so an
  age alone names the first swing that runs as long. For a party seat on a swing
  clip the drive also waits for the engine's current clip to equal retail's
  committed clip `+0x1D9` (art clips on their dynamic slot `0x10` / `0x11`,
  which both sides store).
- **Idle clip.** A party seat's idle `0` is not gated - between the approach and
  the first strike retail commits it and the engine holds the walk clip - except
  in the return state `0x20`, whose first hold waits while the attacker's
  `+0x1D9 != 0` (`0x801E54EC`). A capture reading `0` there is past the last
  swing and its accumulator counts from the idle commit; ungated, the sample
  lands inside the last art clip (`player_steal_skeleton_banner`,
  `rim_elm_gimard_seru_capture_before`).

**Three draws the drive aligns to the capture** while the engine holds the
capture's state:

| Draw | Retail word | Roll | Alignment |
|---|---|---|---|
| Framing style | `ctx[+0xD]` | rolled by the action seed; the post-strike cases fork on it | set to retail's. Not inside the capture band: `0x70` pins the style to `1` without re-arming a framing, so a band capture's camera was placed under the rolled style |
| Yaw half-turn | `ctx[+0x6DA]` | a party attacker's first swing-clip commit re-seeds it to `(rand() % 2) * 0x800 + 0x280` (`FUN_8004E13C`); cases 6 to 8 film from the side that coin picks | `BattleCamera::align_action_yaw_half`, from the seat's seed pass to the capture's state; the drift is left to the engine |
| Track coin | `ctx[+0x26D]` | `FUN_8004E13C` stores `rand() % 2` on every clip commit whose header byte `+0x87` is non-zero; it picks the per-art track column and the `0x200` offset in case 8's dead-target yaw | `BattleCamera::align_phase_cursor` |

**Past the end signal.** Once the `0x5A` gate raises `DAT_8007BD71 = 0xFE` the
action SM is no longer stepped: `ctx[+0x07]` reads `0x5A` and `ctx[+0x13]` the
pose actor through the whole results sequence, so the state names a span of
several hundred vsyncs. Such a capture is placed by the sequencer's own words:
the phase word `_DAT_8007BD2C`, the phase halfword `ctx[+0x6CE]` and the results
hold `gp+0xA54`, against `World::battle.victory` on the same pose actor
([battle](../subsystems/battle.md#battle-end-retails-way---the-results-sequencer)).

The Done band is placed the same way. Its continuation `0x52` holds for its
countdown `ctx[+0x6D8]` (`0xB4` frames after an absorb), so a `0x52` capture
waits for the engine's countdown to run down to retail's. The fade-down `0x51`
ticks the same word (the `0x3C` tail timer `0x50` seeds) and is placed by it,
not by the accumulator: in the Done band the accumulator counts from whichever
idle or return commit the acting actor's clip lengths put last, and an engine
whose actor committed nothing since its cast clip reads it far past retail's.

**A monster's capture-class cast mid-load (`SpanGate::CaptureFade`).** The
capture band's `0x6E` and `0x6F` wait on the disc: `0x6E` on the CD-ready poll
`FUN_8003DE7C(1)` (`0x801E4F08`), `0x6F` on `FUN_8003F2B8(1)` (`0x801E5024`)
while the drive seeks the monster's voice file ([audio](../subsystems/audio.md#the-capture-bands-seek)). A seed inside them stands on an idle drive (its
progress is not in RAM), so unheld it crosses both in a tick each. Retail's own words say how long the
reads took:

- every frame of either state calls `FUN_801D5854(ctx[+0x13], 6)`, whose
  prologue adds `8 * frame_step` to `ctx[+0x87C]`;
- `0x6F` ramps `ctx[+0x6D0]` down by `16 * frame_step`, a word `0x70` leaves
  alone;
- the yaw counter `ctx[+0x6DA]` counts from the seed (the seed stores `0x800`,
  the SM's prologue adds about one a frame unless the Battle Camera option is
  Far), where the accumulator counts only from the caster's last clip commit.

The corpus, its in-process seed and its image child alike, keeps PCSX-Redux's short `0x6F` hold,
not the modelled seek (`CastFxState::capture_seek_recorded`): every monster cast's camera row was
measured on it, and on the modelled seek `78` rows fell (`0.83..0.998`). The steer decides the rest. The drive holds the engine's polls busy (`BattleDrive::steer`) until its depth
has come down to retail's (for a capture past `0x6F`, until the pass whose ramp
lands it: `0x6F` ramps before it polls, so retail's exit pass ramped too, and
released a pass late the engine cut every `0x70` shot one ramp step deeper -
`cort_evolved_final_crisis_mid_cast` TR z `26` short on the per-vsync cadence, `77` on
the battle-frame cadence; on that cadence the replay's fixed step can still land
its last ramp up to a pass short of retail's own mixed-step lattice, so the
depth is stood on retail's before arm 0 cuts on it), its accumulator has run as far through `0x6E` as
retail's (less what the `0x6F` frames still to come add), and the yaw counter
agrees. The counter is compared as the releasing pass will leave it: that
pass drifts it in the SM's prologue before its poll, so a hold released on
the counter's current value let `0x6E` out one drift late
(`battle_rugi_berserker_2_spore_gas_mid_cast` read counter `2076` against
retail's `2072`, its case-6 yaw endpoint `4` off and outside the glide
alignment, camera `.940`; released on the pass's value it reads `2072` and
`1.000`, and `battle_map01_gomboo_steal_mid_cast` `.986` to `1.000`). A `0x70`
capture's counter is stood back by its ticks inside the band, which already
counts that pass, and keeps the plain compare. The yaw matters under retail's ease-out camera: the three Delilas
specials (`che_delilas_megaton_press_mid_cast` and its two siblings) sit `34`
frames further into the wait than the accumulator shows, a fifth of a turn of
yaw. Held so, the engine lands where every such capture is framed - pitch `0`,
`TR y = 0x500`, focus on the caster's seat.

The accumulator can also be older than the action. Only a clip commit zeroes
it (`FUN_8004AD80`, `sw zero,0x87c` at `0x8004BF74`), and a monster's
capture-class cast commits none on its way into the band: the seed pass calls
`FUN_801EFE44` and the framing, neither of which stages a clip, and the cast
begin's capture route stores `0x6E` at once. Its accumulator then counts from
the caster's last idle commit or wrap, wherever the idle loop stood when the
action began. The counter does count from the seed's `0x800`, and gains at
least a unit a display frame where the accumulator gains exactly `8`, so a
capture whose accumulator has run more frames than its counter has units
since the seed is one of these (`accum_predates_seed`), and the counter alone
places its hold. `battle_korb2_mage_void_accessories_mid_cast` reads
accumulator `384` (`48` frames) against counter `0x820` (`32` units): gated
on both, the engine held `0x6E` until its own clip age, which leaves the
idle loop's natural-end wraps out, reached retail's reading of it; its counter ran `18` to `24` units
past retail's, and its camera had landed where retail's is still turning
(yaw `1117` against `1257`). The landed camera put the second monster
between the eye and the caster, drawn as the near-camera ghost
([`FUN_8004DC68`](../subsystems/battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68),
mode `3`): a large dark translucent body behind the caster. Retail ghosts
the same slot on that frame (`+0x8 = 0x83000000`), out of its shot.

A `0x70` capture inside a module arm's own shot (a director's `FUN_801D829C`
call, built once: `0x70` arms no framing) is aligned as a summon module's is
(`BattleCamera::align_module_shot`), on both the headless seed and the image
child, when that aligns more of the pose than the glide-origin align, which
compares a chase glide's endpoint and misses a module shot's. Its displayed
frame then walks the RAM's table back on the table's own increments, as a
`0x6F` capture's does, once retail's module has left arm 0 (`ctx[+0x279]`
past `0`) and the table still walks on its angles or focus
(`module_shot_walking`; a drift moves TR alone, so a table home on those has
finished). Walked back on the re-arm's share instead, the Koru captures
(PROT 0962) stood the displayed pose `64` yaw units round of the frame on
screen (`image` `.789` to `.579`).
`battle_map01_lippian_kiss_of_death_mid_cast` (PROT 0955 arm 1, the arm-0
shot one pass in) reads camera `.916` to `1.000`, image `.704` to `.886`;
`zeto_call_wave_mid_cast` (PROT 0946 arm 2, on arm 1's `0x100`-frame pan)
reads `.998` to `.996` on the table's walk.

An arm that builds its shot on **every** pass, ahead of its countdown gate,
is the exception: the table the RAM holds was built on the RAM's own pass, so
each pass before it stood the re-arm's wider share back, as a framing re-armed
every pass does (`capture_shot_rearms_every_pass`: Scythe Wind's arms 3 to 5,
Bloody Horns' 3 to 6, each with its `FUN_801D829C` call ahead of the hold;
[cast-module](../subsystems/cast-module.md#prot-0951-scythe-wind)).
`battle_dohaty_nova_v2_scythe_wind_mid_cast` sits in arm 4 at step `4`, TR z
`2940` with `80` to go at `10` a unit: two passes back on the table's own
increments it stands at `2860`, on the re-arm's share at `2840`, and the image
reads `.860` and `.982`. A scan of the displayed pose along the table puts
the best frame there (`.997` at ten units back, `.860` at eight). Grade
`disassembly` + `capture`.

A word the walk back finds on its endpoint is the one it cannot walk: the newer
pass may have landed it. `battle_tunnelb_nova_scythe_wind_mid_cast` holds arm 4's
focus x on the victim's pin (`-788`) with increment `0` on the RAM's pass, while the
task the pass before armed carries increment `1` toward it, so the word stood off its
endpoint when that pass armed, somewhere in `-784..-787`. Arm 4 itself names it: arm 3
framed the caster's pin (`0x801F89DC`, `-709`) and left with its countdown on zero,
adding `scalar << 7`; arm 4 drains `scalar * step` ahead of each re-arm, so the
countdown's `768` counts eight step-`4` passes, and the focus x walked
`ceil(gap / 0xC) * step` a pass from `-709` stands at `-785` two passes back
(`scythe_wind_arm4_focus_x`). The rest of the pose is the walker tasks' (yaw `350`,
TR z `3085`, focus z `-506`); `image` `.7379` to `.9998`. A sweep of the other
components had read `.8092` at TR z `3095`, focus z `-502`, each of them leaning
against the focus x the endpoint had moved.

`battle_map01_lippian_kiss_of_death_mid_cast` is the open case of the other
kind. Arm 0's twelve-frame shot (TR z `301` a unit, `3005` to go) was built
two units before the RAM, so the display, two passes back, predates the shot
and stands on the table `0x6F` armed before it; the walk back on the shot's
increments carries it six units (`image` `.903`). Scanned along the same line
the frame reads best four units back (`.945`, TR z `5812`, yaw `3670`), one
pass past the shot's origin. The RAM no longer holds the earlier table, and
the newest history entry (`0x2BC`, the clamp) cannot be the step of the pass
that walked two units, so the pass steps are a second unknown. A retail film
of the band's entry across arm 0 would place both.

The band has a third clock the hold does not reach: the backdrop pair's
depth-cue weight, the stage's darkening. `FUN_80050120` ramps the records'
`+0x78` by `step << 6` a pass while `ctx[+0x243]` is up, and the cast begin's
capture route raises it behind the `0x6E` store (`0x801E44FC`), so it counts
from the band's entry. Retail's cast begin waits several passes before that
store where the engine's leaves at once, so with the accumulator and the
counter held to retail's the engine's weight has run further
(`battle_noaru_gilium_lv2_thunder_storm_mid_cast`: retail `0x6C0`, the engine
on the indoor ceiling `0x800`). A capture-band phase stands the weight on the
capture's word (`RetailBattle::capture_band_backdrop_cue`,
`World::seat_battle_backdrop_cue`; `LEGAIA_BATTLE_BACKDROP_CUE` for the image
child). The image child takes the weight the displayed frame drew: `64` a
vsync of the display lag less, since the ramp runs every pass the latch is
up, unless the word sits on a ceiling (`RetailBattle::displayed_backdrop_cue`).
The Spirit / Item band past its pre-arm (`0x3D..=0x40`) seats the word the same way: `0x3C` raises the
latch and `0x3D` waits out the caster's idle, so the weight carries that idle's phase, which a replay does not
reach (`battle_deene_garnet_heal_mid_cast`: retail `0x500`, the replay on `0x800`, `image` `.77` to `.93`).
The yaw counter runs through the same wait with no store of its own, so the band takes retail's word on the seed's
`0x800` rung however far the replay's has drifted (`ActionSteer::rung`; `battle_bubu2_spoon_heal_mid_cast`: retail
`2064`, the replay `2136`, `image` `.70` to `.996`).
The pin holds through the wait `0x3D` too, not only in the capture's own state: the clip commit that ends the
wait zeroes the accumulator an `Age` gate counts, so the replay can meet its gate on the very pass that enters
the capture's state, and the drive stops before steering there (`battle_garmel_vera_v2_heal_mid_cast`: retail
`2060`, the replay's wait `36` passes longer, `camera` `.875` to `1.000`).
That capture's `image` reads `.414` to `.805` on the RAM's word and `.986` on
the displayed one.

A monster's magic band seats the same word: the clip commit raises the latch
(`0x8004E2C0`), so the weight and the ambient base run from there, and a frame
the RAM holds after a clip's first passes drew both a display lag earlier
(`RetailBattle::displayed_ambient_base`, `LEGAIA_BATTLE_AMBIENT_BASE`). This is
what the ice stage's `battle_noaru_*` casts were reading darker than retail.

A monster's Spirit / Item band (a class-0 Heal routed to `0x3C`) seats the ambient
base the same way. State `0x3C` raises the latch (`0x801E3B68`) and `0x3D` holds
until the caster's idle reaches its natural end, so how far the base has dimmed
by the gate is the caster's idle phase at the seed, which the replay's own rounds
decide: a harness seat, not a ramp the engine runs wrong.
`battle_garmel_vera_v2_heal_mid_cast` holds base `0x38` (nine vsyncs of dim, its
backdrop weight `576` agreeing), where the replay, its wait `36` passes longer,
had sat on the floor `0x20` and drew the ground at half retail's brightness
(`image` `.703` to `1.000`).

Every other action capture reads both off the same clocks. While the latch is up
`FUN_80050120` raises the weight `64` and lowers the base `8` a vsync from one
start (`0x80050600..0x80050714`), so a weight short of its ceiling counts the
vsyncs since, and the base must agree with it
(`RetailBattle::displayed_dim_vsyncs`). The displayed frame stood the display lag
less: `battle_jou_vera_v3_heal_mid_cast` holds weight `960` and base `0x20`, and
shows `0x38`. With the latch down the base climbs `2` a vsync
(`0x80050714..0x8005075C`), so the frame on screen was darker (`koru_pre_*`: `0x44`
in RAM, `0x38` on screen). Most of these are one 5-bit step over the ground, which
only the `exact` share sees.

A weight on a ceiling dates nothing, but it still bounds the base: a base on the
floor `0x20` under a weight of at least `64 * (12 + lag)` has sat there since
before the displayed frame, and is seated as read.
`battle_uru2_nurga_heal_mid_cast` holds weight `0x800` over base `0x20`, where the
replay's own dim, two vsyncs short of the floor, drew the ground at `0x30`
(`image` `.5241` to `.6491`).

A capture past the band's start read its counter that many ticks into `0x70`
too, so for a `0x70` gate the hold stands short of retail's counter by the
module ticks the band takes to reach the gate's arm and countdown
(`capture_band_ticks_to_arm`: the capture director's or countdown table's own
walk, run from a default state). Mystic Shield's arm-0 shot
(`cort_mystic_shield_mid_cast`, `34` vsyncs into its `0x40` frames) tweens the
yaw from where `0x6F` left it, so held to the capture's whole counter the
engine opened the shot `42` units further round (yaw `56` against retail's
`14`, camera `.986`); held short, it reads `22` (camera `1.000`, image `.993`
to `.999`). The eight units left are the counter rate, not the shot: the
capture's own tween table (pitch `288` of `0x200` at `8` a vsync, yaw `14`
at `2` a vsync onto `0`) puts retail's arm-0 shot `36` vsyncs in, opening
from yaw `86`. The replay opens from `94` because the hold stands the counter
`35` band ticks short, and retail's counter climbed `43` units over those
vsyncs. The counter gains `4 * step / 3` a pass, more per vsync at steps `3`
and `4` than at `2`, and the band ran part of that span at a higher step
than the replay's `2`.

A walk-in body that stores its own counter rung on arm 0 (PROT 0951 and 0952,
`capture_approach_yaw_base`) leaves no seed clock behind it: past that arm the
word counts the walk from `0x200`. Such a capture gates on neither the counter
nor its half-turn coin (`seed_plan::yaw_counter_reseeded_by`). Read as the seed's
clock, `battle_tunnelc_xain_bloody_horns_mid_cast`'s `514` held the replay's
`0x6E` for some `500` ticks and flipped the coin to `4`, so its band framed
`0x200 - 3000` where retail's framed about `0x800 - 3000`, half a turn round.

The engine's side of the accumulator test is its clip age
(`BattleCamera::clip_age`): the accumulator with a looping clip's natural-end
re-commits left out ([above](#placing-the-phase) for the action
gates, which read the accumulator). A caster that idles through the band restarts
the accumulator at every wrap of its idle, on the engine's own clock, so read
raw the engine's could wrap just as its yaw counter came due:
`zora_glare_petrify_pre`'s `0x6E` waited out a whole idle cycle and reached the
capture fourteen counter units past retail's `0x848`, the yaw fourteen units
round. On the clip age the yaw counter places it to the unit.

A capture taken in `0x6F` also lands the engine's camera step on the tick its
ramp reaches retail's depth. Retail ramps `ctx[+0x6D0]` and arms case 6 on the
new depth in the same pass (`0x801E5014` / `0x801E501C`); the engine ramps a
vsync at a time and steps its camera every frame step on its own phase, so
its gate tick could frame the depth one ramp step behind
(`zora_glare_petrify_pre`: TR z `4633` against `4608`). The drive moves the
camera's step phase onto the landing tick (`BattleCamera::sync_step_phase`).

What a `0x70` capture still reads is the cast module's own shot (Cort's Ultra
Charge pulls out to `TR (0, 3072, 7315)`), which the body's camera director
arms ([cast-module](../subsystems/cast-module.md)); a body with no director
holds the case-6 pose `0x6F` left. A `0x70` capture of a module whose countdown
the engine directs carries the module arm `ctx[+0x279]` and the countdown word;
the phase is held until the engine's module sits in that arm with its word run
down as far, which places the module's shot in flight.

On the battle-frame cadence that word drains `scalar * step` a pass, so the
replay's countdown stands on a lattice of whole passes from the arm's start,
and so does the caster's clip cursor, counted from the same pass. Retail's
frames run the step their own cost sets, and the paging and stream-in that open
the band run long, so a capture can sit half a pass off it:
`cort_guilty_cross_mid_cast` holds arm-1 word `456` and Cort's cursor `142` (rate
`4`), where the replay's step-`2` passes hold `464` / `448` and `140` / `144`.
On the arm's first pass the drive stretches one pass a step longer
(`World::stretch_battle_frame`, settled on the pass after), which moves both
clocks onto retail's; the gate then lands on retail's word, and the display-lag
retake two passes back on retail's displayed frame (`.952` to `.960`, the
per-vsync replay's `.961`).

**Ahead of the seed pass (`SpanGate::Landed`).** `0x00`, `0x0A` and `0x0B` run
before the seed pass copies the next actor into `ctx[+0x13]` from `ctx[+0x274]`
(`0x801E2C50..0x801E2C5C`). A capture there reads the previous actor in
`ctx[+0x13]` - at a round's start, the last ring member - so its seat is
`ctx[+0x274]` instead. `0x0A` waits on the CD (`FUN_8003F2B8(1)`) for as long as
the actor's data takes. A capture whose tween table (`ctx[+0x118C]`) reads every
stepped component at its endpoint has sat there long enough for the far framing
to land: the drive holds the engine's wait until its own glide lands, and the
yaw - which case 9 passes through and nothing in `0x0A` writes - is aligned as
an orbit clock. `evil_medallion_rage_battle` is one.

#### Special captures

| Capture | What the RAM holds | What the drive does |
|---|---|---|
| Taken on the killing blow | a party action in flight whose target already reads `0` HP. Seeded so, the fight ends at the first `0x5A` wipe gate before the swing starts | When no seed reaches it with the HP as read, the search re-runs with each such victim at `1` HP (`RetailBattle::action_victims`); the victim's HP is then read at the phase. The other members commit Spirit (`BattleDrive::Action`'s `spare`), since any swing kills a `1`-HP victim |
| The killing blow's body | a `0`-HP victim is no target, so the auto-target picks the next standing monster | The phase is held only with the acting seat on that target (`ActionSteer::target`); otherwise the search moves on to the `1`-HP re-run |
| A party wipe | a monster's action past the end signal with every seated member at `0` HP; the sequencer frames that monster (`ctx[+0x13]`). Seeded so, the first member to act ends the fight on its own wipe gate, and the results frame the member | The search runs first with the party at `1` HP (`RetailBattle::party_wipe_victims`) and the party on Spirit (`spare`), so the monster's replayed action makes the wipe; the party's HP is read at the phase. A wipe picks no win pose, so the monster's `+0x1DB` is not compared as one. `battle_jou_party_wipe_hold_retail` `phase` `0` to `1`, `image` unscored to `.996` |
| An absorbed Seru | the Done band's banner hold `0x52` carries the absorbed Seru in `ctx[+0x269]`, and the grant already prepended spell `seru + 0x80` to the acting character's list | The drive takes the spell back off that list on its first battle tick (`absorbed`), so the replayed kill's absorb lookup stages the banner instead of leaving `0x51` for `0x5A` |
| A strike past the self-heal gate | a monster Attack on HP `<= max / 3` with the latch `DAT_801C8FE0[i + 4]` clear, which the picker (`0x801EAD38`) answers with a `0x52` heal for ids `0x47`, `0x48`, `0x68`..`0x6A`. A harvest probe cut the HP at the prompt, after the round's setup had picked; live play cannot stand here. | The bars raise the latch (`RetailBattle::heal_gate_passed`, `:v`). Left clear, `battle_map03_heavy_grude_strike` healed on all forty streams and the next strike killed its lone Vahn: `phase` `0` to `1`, `camera` `.604` to `1.0`, `image` `1.0` |
| A landed roll | the steal caption (HUD element `0x5B`) or an absorbed Seru: the outcome of a `rand() % 100` the replay's stream does not share | The drive seeds the outcome (`BattleState::forced_steal` / `forced_absorb`): the roll still draws, and lands. Searched for across streams instead, any change to the swing's own draws (a damage term) decided whether the phase was reachable (`player_steal_skeleton_banner`) |
| A counterattack's HUD | a timed message up (HUD element `0x66`, hold `0x801F6964` non-zero) carries its overlay string and the hold left; a target plaque whose content word is zero carries that too (the strike loop's counter swap clears it) | The drive reaches a counterer's strike loop through the member's own turn, so it raises both when it holds the state (`ActionSteer::message` / `plate_cleared`). The text is read off the engine's own PROT 0898 image (`battle_vahn_tri_somersault_super`) |

#### Monster casts the drive relies on

- **Capture-class specials.** Retail casts a monster's capture-class special
  (Cort's, Zeto's, Dohati's, the Delilas duels') through the capture band
  `0x6E..=0x71`, routed on the spell table's class byte. Every monster pick
  builds that record off the disc table (`World::monster_cast_def`), the seed's
  forced cast included, which is how the Cort and Delilas captures reach `0x6F`
  / `0x70`. Three behaviours sit behind it: Dohati's Chaos Breath arm 3 spends
  the caster's `+0x170` gauge the pick is gated on
  ([cast module](../subsystems/cast-module.md#the-twelve-bodies-the-trampoline-map-names));
  Mystic Circle and Doomsday report done so the band leaves `0x70`; and Cort's
  Mystic Shield halves the party's damage until he is at half HP and keeps his
  Evil Seru Magic shut until then
  ([cast module](../subsystems/cast-module.md#the-fourteen-trampoline-arms-that-are-the-bands-other-tick-bodies)).
  Neither boss fight involved is a scripted loss: no story flag 0 latch precedes
  `dohaty` P2[10]'s `3E FF 0A` (Dohati, monster `0x8A`) or `chitei2` P2[13]'s
  `3E FF 0D` (Cort, `0xB4`).
- **Plain cast clips.** Retail stages a monster cast's clip as the tag-`0x23`
  archive entry its pick walked to (`FUN_801E9FD4`, `sb s2,0x1e0(s4)` at
  `0x801EA540`), not an entry tagged with the spell id. The engine walks the
  same entries, which gives Gimard's Tail Fire its `0x2A` / `0x2B` chain after
  `0x29`
  ([monster animation](../formats/monster-animation.md#action-tags-and-the-0x1ef-reaction-map)).
- **The walk keeps going past its match.** The picker's stores fall through
  to the loop bottom (`0x801EA948`), so every later tag-`0x23` entry matches
  again and the clip is the last one from the `k`-th on
  ([monster animation](../formats/monster-animation.md#a-magic-picks-cast-clip)).
  The Tower Guardian's Windhash (`k = 0`) therefore plays entry `0x0B`, as
  `battle_tower_guardian_windhash_mid_cast` holds (`34 0B 0E FF`), not the
  first entry `0x0A`, whose hit landed on Noa on the first `0x2B` pass while
  retail's frame still shows her unhurt (`image` `.608` to `.748`).

#### Open cases

- **Zeto's waves.** The forced cast is armed but never consumed inside the
  budget - the monster pick that would take it is not reached on Zeto's seat -
  so `0x70` is not reached. Why is open.
- **An Auto pick's queue.** `noa_levelup_fight_pre`'s Noa holds the
  committed queue `0D 0C 0F 0F` over a record band of `0F 0F 0F 0F`: no
  input confirm wrote it back (`FUN_801DA59C`, `0x801D22BC`), so the round
  start's Auto pool arm (`FUN_801F0450`) built it from weighted `rand()`
  picks. Landed on those bytes, the replay strikes three times before Gobu
  Gobu's knockdown (`9`, `19`, `31` accumulated) where retail's frame shows
  `2 HIT`, `TOTAL 19`, and both bodies stand further off retail's ground
  (`image` `.832` to `.759`), so the drive keeps the engine's own picks. Why
  retail's strike loop ends after the second hit is open.
- **A frame older than the surface.** `arts_input_start_gala_nail` sits in
  the arts entry `0x50` with all thirteen HUD glide records at `elapsed`
  `0` against a display lag of six vsyncs: the entry opened on the
  capture's own pass, and the frame on screen is the Auto / Command prompt
  `0x78`, with retail's member close-up already landed. Driven to the
  prompt instead, the engine frames the prompt's target (case `1` on the
  member's `+0x1DD`) rather than the close-up (`image` `.866` to `.255`),
  so the drive keeps the entry's frame until that framing is settled.
- **A stream that reaches on the wrong swing.** `battle_map01_frog_strike` holds
  the queue `06 06 06` at strike cursor `2`, on its first clip `0x06` at
  accumulator `16`. Nothing was spent: the pass after a commit reads the next
  byte, so a first swing past its commit pass reads `2`, and played forward
  under `autorun_melee_string_trace.lua` the state runs all three swings
  (reactions at vsyncs `36`, `108` and `179`). A replay that drew `07 06 ff`
  stops its cursor on `2` under the second swing and meets clip, age and cursor,
  drawn on Vahn's reaction with his HP down (`image` `.866`). The gate now also
  takes the queue under the cursor (`ActionSteer::played`), and a capture no
  stream reaches on those picks runs the strike-stream fallback at any
  accumulator: the frame reads `.946`, HP `178` and no spark.
  What remained was the Lippian left of the Frog, opaque on the displayed buffer
  and absent from the buffer after it. It is the near-camera ghost, not a dim:
  the ghost pass reads the pose one pass behind the one a frame draws under
  ([battle-actor-rendering](../subsystems/battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68)),
  so the displayed frame's bits come from one pass further back than its pose.
  The image child takes them there (`LEGAIA_BATTLE_GHOST_POSE`,
  `displayed_ghost_pose`), and the frame reads `.991`. In the capture band
  `0x6E..=0x71` the child runs the pass on that pose even when its camera took
  only part of retail's: there only the near-camera test sets a bit, and the
  test reads the pose it is handed (`battle_uru2_nurga_glare_mid_cast` `.906`
  to `.948`). A magic-band frame keeps the replay's bits, which its row arm set. A strike on its first
  case-7 arm holds the shown pose instead: the arm's yaw sits `0x700` past its
  endpoint, and the pass before it belongs to the case-6 framing that had all
  but landed there.
  The hit count is not the cause: a
  [`--physical` recording](cast-sequence-oracle.md#a-monsters-physical-attack) of
  the strike folds one HP drop on each side.
- **Seat and timing.** A pick no seed reproduces (a monster's plain strike on a
  given seat) can run out of budget or end the fight first.
- **A fading body retail does not draw.** `player_steal_skeleton_banner` holds
  the killed skeleton in its defeat fade - lanes `0xF0`, node colour
  `0x3C3C3C`, sunk `183` - and the frame's ordering table carries no packet
  for it. Its render node's `+0x42` reads `1`: the defeat sink raises it
  beside the height (`0x800504AC`), and the battle draw clips such a body at
  the stage floor ([renderer](../subsystems/renderer.md#the-disc-does-ship-writers-of-0x42)),
  so a lying body `183` down is wholly under it. Both hosts clip it now; the
  engine's body had also been drawn **raised** by its sink, its height going
  into the placement unflipped.

### Replayed casts

A capture taken inside the summon band is replayed rather than parked. That
means a party seat (`ctx[+0x13]`) on action-SM state `0x32..=0x36` with a spell
id queued at `+0x1DF`, or on the Done band it hands on to (`0x37` / `0x38`,
`0x50..=0x52`) with its category `2` still committed.

**The seed.** The engine is handed that cast (`World::battle.inflight_seed`,
target byte `+0x1DD`), dispatched the moment the first command prompt opens:

- the target byte is the one the seed read, not always the capture's. The magic
  band rewrites a group code in place once one combatant is left on that side:
  `8` becomes the lone member's slot `ctx[+0x24A] - 1` (`0x801E431C`), `9` the
  lone monster `ctx[+0x24B]` (`0x801E42D0`). The seed tests the byte once, and a
  party-wide cast seeded on the slot opens the readout bar, which retail's seed
  on `8` never does. So an all-allies spell whose byte reads the lone member's
  slot is replayed on `8` (`seed_target_code`; `evolved_0x91_midcast`, Holy
  Eyes from a lone Vahn). The `9` arm is replayed as read. A target that resolves
  to the caster itself (its own slot, or a side's code with the caster that side's
  lone survivor) skips the cast begin's facing store (`0x801E4350`), so the replay
  seats the caster's heading from the capture as it does a spent seat's: Holy Eyes'
  Vahn keeps the `34` his last turn left, which the module's yaw subtracts
  (`camera` `.991` to `1.000`);
- the capture's MP charge is credited back, so the band's own debit lands on the
  captured figure;
- the seed carries every combatant's live `+0x34` / `+0x38` pair
  (`InflightCastSeed::ground`, the `;x:z,...` tail of `LEGAIA_BATTLE_INFLIGHT`),
  applied at the dispatch. Retail walks nobody home after an action
  ([battle-action.md](../subsystems/battle-action.md#where-an-action-leaves-its-combatants)),
  so the cast close-up frames wherever earlier actions left the caster. Nothing
  in the summon band itself moves the caster;
- the headless seed seats the creature unrendered
  (`World::seat_summon_creature_unrendered`, from the session's frame tail).
  With no creature seated PROT 0903's walk arm passes on its first tick and folds
  the hit there, so a capture mid-walk (`gimard_burning_attack`, victim still at
  full HP) would read the victim dead.

**The gate.** The session runs to the capture's **phase**, not a fixed settle.
`phase` compares the action-SM state as well, and `play-window` captures on the
same predicate (`LEGAIA_BATTLE_INFLIGHT`, `LEGAIA_CAPTURE_GATE`), stopping its
tick loop the frame it holds. The state byte alone names only a span's first
vsync, so each kind of capture adds the clock that places it inside:

| Capture | Extra clock | `LEGAIA_CAPTURE_GATE` suffix |
|---|---|---|
| Full-screen flash up | the flash's age in vsyncs (`FadeState::age_vsyncs`); for a `0x35` flash-out whose spawn step the sustain word gives, the age past its spawn pass ([below](#the-flash-outs-spawn-pass)) | `:<step>` on the age |
| `0x33`, no flash yet | caster committed clip `9` and close-up accumulator `ctx[+0x87C]` (`BattleCamera::close_up_accum`) reached retail's | `a<acc>` |
| PROT 0903 walk arm (`11`) | yaw base `ctx[+0x6DA]`, which the arm swings `6 * scalar` a vsync from `0x200` and the action SM's prologue drifts beside it ([below](#the-walk-arms-yaw-is-two-clocks)) | `y<yaw>` |
| PROT 0903 countdown arms (`1..=10`) | module countdown word `0x801F7960`, draining `scalar` a vsync (`ModuleCamState::countdown`) | `c<count>` |
| Done band `0x51` / `0x52` | hold countdown `ctx[+0x6D8]` (the pad-driven plan's `DoneHold`): `0x3C` frames, or `0x96` behind a magic level-up banner | `d<timer>` |
| `0x35` / `0x36` under a ported pacing director | module phase byte `ctx[+0x279]` (`PhaseGate::module_phase`) | `m<phase>` |
| On a module's stream-poll arm (`cast_module_camera::stream_poll_arm`: PROT 0910 / 0913 arm 2) | the band's word where the pacer ring still holds its opening, the engine waiting out its own drive's read on the arm (`nova_summon_mid_cast` `exact` `.999`, `.562` on the arm's first tick); else the engine's tick on the arm (`PhaseGate::stream_wait`) | `m<phase>,s` |
| On a module's side-band wait arm (`cast_module_camera::sideband_wait_arm`: PROT 0930 arm 2) | the flash's age, with the engine's arm held busy until it gets there (`PhaseGate::sideband_wait`, `steer`) | `m<phase>,h` |
| `0x35` with the band's opening still in the pacer ring | the passes' own steps since the opening (`PhaseGate::band_steps`), and for the displayed frame the band's word two passes back (`PhaseGate::band_word`) | `b<steps>,w<word>` |
| `0x35` no older than the display lag | neither arm nor wait: the screen still shows the white the band opens on | - |
| `0x33` / `0x34` on the invoke clip | the close-up's yaw less twice its accumulator, aligned within a unit (`PhaseGate::yaw_trail`) | `t<trail>` |

Notes on the rows:

- **Flash.** Retail's flash is a SCUS fade actor (tick word `FUN_80025000` at
  `+0x0C`, not done, kind `1`, id `1`), told apart from a creature's own fades
  by its per-frame delta. Its `+0x7C` block's countdowns give its age:
  `delay0 - delay` in the start delay, `delay0 + duration0 - duration - 1` once
  landed (the landing frame steps both).
- <a id="the-flash-outs-spawn-pass"></a>**The flash-out's spawn pass.** The
  fade actor ticks on the pass that spawns it: the action SM runs inside the
  battle frame driver `FUN_80046A20`, the head node of actor list
  `0x8007C34C`, and `FUN_80024E80` links the fade at that list's tail, which
  the same walk reaches. So the age carries the spawn pass's step, and that
  step is the frame cost's, which the replay's cadence does not reproduce;
  every other clock of the band (the sustain word, the module's camera
  walker, the cast's cues) starts on the pass after. The `0x34` pass arms the
  sustain word `ctx[+0x6D8]` to `0x78` beside the spawn and each `0x35` pass
  drains it by its step, so `age - (0x78 - word)` is the spawn step where it
  reads `1..=4` (a module that reseeds the word leaves something else, and
  the gate keeps the whole age). The gate then compares both sides' ages past
  their own spawn passes. `zenoir_summon_mid_cast` spawned on a step-`1`
  pass, the replay on a step-`2` one: on the whole age the frame stood a pass
  early (`camera` `.98`, the cast channel's voice past its fit window).
- **Accumulator alignment.** Either `0x33` / `0x34` gate also carries
  retail's accumulator as a value to align to, not to wait on (`k<acc>`,
  [below](#an-ease-out-camera-carries-its-history)).
- **Invoke clip.** `0x33` runs until the clip's first effect record fires. The
  clip's commit zeroes the accumulator, which then gains `8` a vsync. The
  framing prologue adds its `8` on the commit frame itself, so the accumulator
  reads `8 * (frames since the commit + 1)`; counting frames instead is one
  vsync late, which on a capture taken on the band's last `0x33` frame is a gate
  never met.
- <a id="the-walk-arms-yaw-is-two-clocks"></a>**The walk arm's yaw is two clocks.** Arm 11 adds
  `6 * step * scalar` to `ctx[+0x6DA]` a pass (`lbu 0x7F` / `lbu 0x69` off
  `0x1F800314`, `0x801F73C8..0x801F7400`), and the action SM's prologue adds
  `max(1, 4 * step / 3)` to the same word on the same pass
  (`0x801E29E4..0x801E2A24`): `197` a step-`4` pass. The gate takes the RAM's
  yaw back over the display lag's passes on both, so it names the engine pass
  the screen shows. `gimard_burning_attack`'s RAM reads `1497`, five passes
  past the `0x200` seat; taken back on the swing alone it named `1113`, eight
  units past the engine's pass at `1103`, and the gate waited a whole pass
  more (`image` `.742` to `.912`).
- **Stream poll.** The arm holds on `FUN_8003F2B8(1)` for as long as the drive
  takes the creature stream's read - four vsyncs in one PCSX-Redux cast, more
  than twenty in `nova_summon_mid_cast`'s Mednafen state - while the engine's
  stream is resident and the arm passes on its first tick. The flash ages on
  through the wait, so its age would place the frame past the arm: on the
  following arm's spawns and camera instead of the wait's frame.
- **Walk arm.** The phase byte only names the arm's entry. An engine walk that
  arrives sooner leaves the arm first, and its exit is then the frame taken.
  The displayed frame's yaw is the RAM's taken back by the display lag; on the
  battle-frame cadence the swing moves a pass at a time, so the lag is the two
  passes' own steps (`display_pass_steps`), not twice the history's:
  `gimard_burning_attack`'s clamped history ran step `4`, and taken back eight
  vsyncs the creature stands on its cloud (`.783` to `.846`).
- **Side-band wait.** PROT 0930's arm 2 waits on the side-band applier
  stage `ctx[+0x276]`, not on the CD poll. The flash and the sparkle volleys
  its looping record keeps seating run on through that wait
  (`horn_summon_mid_cast`: three volleys, the flash 28 vsyncs into the
  sustain), so the flash still places the frame; the replay instead holds the
  engine's arm (`ModuleCamState::sideband_busy`) while it stands on the
  capture's arm. Taken on the arm's first tick the frame read `.121`, and
  left to run on to the flash's age it reached arm 4, whose wisps retail has
  not seated yet.
- **Countdown arms.** `shiny_refactor_gimard_plus35` is arm 9 at countdown
  `928`, some 16 vsyncs into the arm, after the breath has grown. The display
  lag is added back as for the other gates.

**The frame and the RAM are not the same instant.** Retail double-buffers its
packet pools, so while the CPU builds frame `N` the display scans out `N - 2`.
Of the flash's two full-screen `POLY_F4` packets, one carries the block's value
and the other the value one step earlier, and the displayed frame is one step
older than that. A step is the adaptive frame step `*(0x1F800393)` - `2` or `3`
vsyncs through the band, rebuilt from the frame-duration history at `0x80084098`
since the scratchpad is not in a main-RAM image. The flash on screen is
therefore `2 * step` vsyncs younger than the block says (a block at `178` shows
`123`). The RAM channels are sampled on the block's age; the image gate takes
the lag off (`RetailBattle::display_phase_gate`). Scored the other way, a
flash-in ramping by `12.75` a vsync reads as a white-out the retail frame never
shows.

**Who owns the camera.**

| States | Owner | Engine |
|---|---|---|
| `0x33` / `0x34` | the band: a low camera pitched up at the caster (`FUN_801DC0A0` case `0x12`), so the upper, darker half of the backdrop fills the frame. There is no separate darkening pass | `battle_cam_script::summon_cast_framing` |
| `0x35` / `0x36` | the slot-B module, which frames the **creature** (actor slot 7) and paces its arms on its own countdown ([`cast-module.md`](../subsystems/cast-module.md#the-module-owns-the-camera-and-the-bands-length)) | per module, below |

- **Pacing director ported (PROT 0903, 0905, 0908).** The band's length is the
  module's, so the capture is gated on `ctx[+0x279]` too. A walk arm is gated on
  its entry, not on how far the creature has walked, so a mid-walk capture reads
  its `camera` against the framing the walk starts from.
- **Whole-chain director (the summon creatures).** It paces the band like
  the pacing directors above, so the capture is gated on `ctx[+0x279]` too.
- **No director.** The module keeps case 6 on the caster through `0x35` /
  `0x36`, and its capture's `camera` reads that gap. PROT 0913 (Nova), whose
  opening arms wait on the creature's CD read, is the one `0x35` capture of that
  kind left.

Where the creature stands is the formation's: a fight whose engine seats differ
from retail's reads the difference in the creature focus too, since the module
places the creature relative to caster and victim.

Known image differences on a mid-cast frame: the caster's name plate draws over
retail's flash where the engine's flash covers it, and the engine captions the
spell name over the caster.

**The idle orbit.** The orbit's yaw is a clock (`-2 * step` a pass from
whatever azimuth the field left), so an unaligned prompt sample reads the
capture instant, not the scene. When retail's command-flow byte is one the
battle tick's orbit runs on (`0x1E` / `0x32` / `0x6E` / `0xFE`, `FUN_801D0748`
at `0x801D0784..0x801D07A4`) both sides align it, each only while the orbit owns
the yaw (`BattleCamera::align_orbit_yaw`): the headless seed sets its orbit to
retail's yaw before it samples `camera`, and the image child gets the yaw as
`LEGAIA_BATTLE_ORBIT_YAW` and holds its orbit there. It is the camera twin of
the field HUD countdown hold.

**The turning spell shots.** A monster's cast on one of the cast-effect
driver's turning cases (`3`, `5`, `0xE`, `0x10`) aims the yaw a fixed step past
the live one every pass, so its endpoint is the same clock: where the yaw
stands is how far the shot has turned from wherever case 6 left it, which the
replay's own earlier rounds decide. With the shot's pitch on retail's, the
alignment takes retail's live yaw (`BattleCamera::align_glide_origin_to`).

**Guests.** A party whose present list names a seat the save window's roster
does not seat (a guest combatant) reads as a short engine party in
`battle_party`.

**The image** comes from `play-window --resume-save <lifted save> --battle <row>
--party <ids>` with the retail stage variant; a fight no MAN row carries passes
its formation cell instead (`--battle cell:s:b4`). That is the card-load resume the
headless side takes, so the frame's party is retail's (levels, equipment and the
battle meshes assembled from it, the HP / MP the HUD prints) rather than the New
Game template a bare door entry seeds. It is captured a fixed number of ticks
past the fight's first prompt. The evolved-Cort arrival (PROT 0968) holds the
prompt back some two thousand vsync ticks longer than an ordinary opening (its
countdowns drain by the frame step a pass, so one a tick), and the headless
side's opening window runs long enough to wait it out. A battle capture whose
retail frame is a fade is not imaged, and its reason is in the report.

A capture made on a patched disc is imaged like any other, and its `image`
detail names the resident patch. A party-swap build draws its own battle
models, so on the retail disc the Delilas captures' fighter is the patch's
mesh where the engine draws the unpatched member; with the capture's
`resident_disc` found, the engine assembles the same swapped mesh from the
patched player files and that part of the distance is gone.

**A seat the cast already placed.** PROT 0904 (Theeder) seats its creature
once, on arm 4, half a unit short of the victim along the caster's line, and
its sweep then knocks the victims back. A capture past the sweep
(`theeder_summon_value_rows_rising` / `_parked`) holds the victim where the
beam left it, and the position ring (24 passes) does not reach back to the
hit, so a replay seeded on the captured ground seated the creature `380`
units off retail's and framed that. The creature's seat is the history the
capture keeps: slot 7's `+0x34` / `+0x38` and facing `+0x46`. The seed hands
it over whole (`BattleState::summon_seat_seed`, `LEGAIA_SEAT_SUMMON_SEAT`;
the arm-4 seat also reads the caster's ground at that pass, which has moved
on too), and puts the victim back where the seat names it, half a unit along
the seat's facing (`RetailBattle::inflight_ground`), so the replayed knockback
starts where retail's did. Both apply only in `0x35` / `0x36`, where the
module phase byte is the module's.

The seat names one victim, and the sweep knocks back the whole row: each
Gilium on the pass the ray reaches it. Seeded where the capture holds them,
the other two victims were knocked back a second time and lay about `400`
units past retail's (`_parked`: `(-1544, 63)` against `(-1169, -62)`), their
reaction clips on other cursors. Both captures were stepped from
`theeder_summon_mid_cast`, the same cast in `0x33`, ahead of every hit, and
name it as their `cast_ground_source`: the corpus reads that state's grounds
(`RetailObs::seat_cast_ground`, the report's `cast_ground_source` detail) and
the replay stands every combatant on them (`RetailBattle::inflight_ground`).
`theeder_summon_value_rows_rising` reads `.914` to `.999`, `_parked` `.908` to
`.999`. A harness seat.

**The value rows ride their plates' glide.** A row-aimed cast's value window opens each row's
name plate (records `0x60..`) and its value record (`0x5C..`) on one frame (`0x801E8128..`). The
seed lists the plates' glides still in flight; the host takes their elapsed for the rows' glide too (`MultiReadout::age`); on the replay's own clock the rows run two frames younger on `theeder_summon_value_rows_rising` (each value `20` px further from its rest, the first
row left of retail's and the others right). A harness seat: the rising frame reads `.916` for
`.842`. Whether the replay opens the window late against the gate is not measured.

The gate places the frame inside the arm by the module's own clocks: arm 13
(the retract) by the trail count `0x801F91FC` (`PhaseGate::trail_count`, the
`r<n>` suffix) and arm 14 by the settle word `0x801F9204`
(`PhaseGate::module_countdown`, as PROT 0903's arms). With both, `theeder_summon_value_rows_rising` reads `.648` (`.403` without) and `_parked` `.876` (`.614`), the camera retail's exactly. What was left after
that was the victims' ground (above); the retract fan retail's ordering table
holds on the rising frame shows in neither framebuffer.

Both are Mednafen states, and the engine's arm steps for the cast are
PCSX-Redux's (`cast_module_frame_step`: `4` on arms 5 to 14, where the voice
clip's stop watch takes two thirds of PCSX-Redux's CPU) against the `2` and `3`
mednafen ran. The frame step is not what holds the two frames: replayed on a
console's CD response time (`LEGAIA_BATTLE_CD_TIMING=console`, whose arm table
reads `2` there), `rising` reads `.804` and `parked` `.913` against `.842` and `.916`.
The child of a Mednafen state runs Mednafen's own timing
([emulator timing](emulator-timing.md#cd-response-psxcdccpp)), whose recording of this
cast runs arms 5 to 14 at `3`, `1`, `1`, `1`, `2`, `2`, `2`, `2`, `3`, `3`; the two
frames read `.842` and `.916` there too.

The displayed frame's trail count is two above the RAM's. The retract drops the
count by one a pass, so the frame on screen, two passes older, drew two more
fan entries; `display_phase_gate` adds `DISPLAY_LAG_PASSES`
to `trail_count` as it adds the lag to the other clocks. Gated on the RAM's
count, the rising frame's engine stood two passes on, its value rows landed and
the `DAMAGE` word up where retail's first row (`x = 92`, gliding in from the
left) was still `40` short of its rest (`.787` to `.838`). The rows' sides are
the records' own: `0x5C` / `0x5D` spawn right of their rest and `0x5E` / `0x5F`
left of it, which the port's one-sided glide missed (`.838` to `.842`).

A replayed cast is one frame of a cast that runs for hundreds of vsyncs, and
on most summons that frame is the white flash. The
[cast-sequence oracle](cast-sequence-oracle.md) scores the whole cast frame by
frame instead.

### The track word in battle

Retail's track-select word `0x8007BAC8` keeps the **field** track through a
fight: every catalogued battle state holds a field or overworld id there, never
the battle theme, which is started without the op-`0x35` store. The engine
routes its battle swap through the same start event its field scripts use, so
its copy of the word reads the battle theme. The comparand is therefore the
track the engine stashed to resume (`World::audio.field_bgm_resume`), or its
word itself when the fight took no swap (a battle sound set of `-1`).

**The word is script progress.** A scripted boss's event starts its theme with
op `0x35` sub-op `9` just before the fight and selects the battle sound set with
sub-op `7`, and the retail word holds that theme:

| Record | Starts | Selects |
|---|---|---|
| `korb3`'s Gaza record | `2028` | `-1` |
| `jouine`'s Cort record `P2[5]` | `2071` | `8` |

The seed enters the scene fresh and forces the formation without running the
event, so it replays the record's words instead: the last start before the
record's `3E FF <row>`, the control words after it, and the last sound-set
selection (`World::replay_scripted_battle_score`, read off the MAN by
`man_field_scripts::walk_battle_entry_scores`; `play-window --battle` replays
the same words). Each goes through the field VM's own op-`0x35` handler.
The replay stands only where the state says the record ran: every system flag it
raises before the entry op is up (`World::scripted_battle_record_ran`), so a random
roll that lands on a boss's row keeps the field's word.

**A record that starts no track fights under its spawner's.** `nilboa`'s
entry script `P1[0]` keys two arms on each duel-return marker. Its install
slice picks the track (`74 <marker>` to a `35 <id> 01` at `+0x2C..+0x61`), and
its per-frame body consumes the marker and spawns the record that carries the
story on (`74 <marker>` / `64 <marker>` / `44 <flat>` at `+0x4A4..+0x4D1`):

| Marker up at entry | Track | Spawns |
|---|---|---|
| `0x477` | `4096` | `P2[22]`, which enters the Lu duel (row `30`) |
| `0x478` | `4096` | `P2[23]`, which enters the Gi duel (row `31`) |
| `0x479` | `2028` | `P2[24]` |
| `0x47A` | pause | `P2[25]` |
| none | `2054` | nothing |

Each duel record raises the *next* marker immediately before its `3E FF` and
starts no track itself - it only selects a sound set, `-1` for Lu and `4` for
Gi. So the word a duel holds is the `4096` its spawning arm parked on the
return from the duel before it, while the marker the capture holds is the
fight's own. That marker is one of the fight's
[entry latches](#a-pre-fight-flag-runs-the-entrys-post-battle-branch), so the
seed's entry does not see it and takes the no-marker arm (`2054`); landing
with it up would return from the wrong fight (`0x478` picks `4096` by
coincidence, `0x479` picks `2028`).

The replay reads the chain off the disc instead. A record whose run to its
`3E FF` holds no start opens its words with the start its spawner runs under
the flag that guards the spawn (`man_field_scripts::spawn_flag_arm_words`: the
test whose taken target sits within two instructions of the `44`, then the
op-`0x35` run at the taken target of that flag's other test in the same
record). The Lu and Gi duels replay `4096` and then their own sound set, and
`nivora_duel_pre_plasma_strike` and `nivora_duel_mid_blazing_slash` hold
retail's word. See
[audio](../subsystems/audio.md#the-battle-sound-set-picks-the-fights-track).

**What the replay cannot reach** is a word chosen by a beat no flag test ties
to the fight's record: a track an earlier record started that a later one,
reached by a walk or a talk rather than a spawn, fights under.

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
([above](#replayed-casts)): `2 * step` vsyncs, the step rebuilt from the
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
the seed ([above](#the-image-child-plays-the-same-fight)) those are the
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
([the Done arm's pass](#an-ease-out-camera-carries-its-history)); walked that way the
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
  earlier on the fade's framing ([the module shot's walk back](#the-module-shots-walk-back)).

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
([above](#a-record-that-took-the-player-at-the-install-pass)), and the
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

<a id="the-other-framebuffer"></a>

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
([above](#a-record-that-took-the-player-at-the-install-pass)).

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
  ([above](#combatants-that-had-already-acted)): the monster sits the round
  out and both stand on retail's ground.

With all three the endpoints agree (`4063` against `4062`), the glide origin
is aligned ([below](#an-ease-out-camera-carries-its-history)), and the
`camera` channel reads `1.0`. The frame's residual is the pose of the
injected swing and the stage.

### An ease-out camera carries its history

Retail rebuilds its camera tween every frame
([battle](../subsystems/battle.md#battle-camera-exact)), so a capture's camera
words are a framing *plus* the distance still to close, and that distance
depends on where the camera stood before and how long it has been easing.
The capture's step table (`ctx[+0x118C]`) records the endpoint, so the target
is checkable even where the pose is not.

**The glide's origin is aligned, the endpoint is not.** On a capture the pad
drive reached, both sides start the in-flight glide from retail's
live camera for every component whose engine endpoint agrees with the step
table's (`BattleCamera::align_glide_origin`; the headless seed before it
samples `camera`, the image child on the captured phase through
`LEGAIA_BATTLE_CAM_ALIGN`). Angles agree within `2` units, the eye trio within
`2`, the focus within `8` world units. A component whose endpoint disagrees
keeps the engine's own value, so a wrong framing - a yaw base, a focus on the
wrong body - still reads as one; what the alignment removes is the start,
which is the previous framing's leftover (an earlier action's side-and-tilt
coin, the orbit's clock at the commit) and is recorded nowhere in the state.
It is the in-action twin of [the orbit alignment](#battle-states).

The yaw has a second tier, for a framing of the same bodies on ground a few
units off. Its endpoint carries a heading, which a replay lands within a band
of and not on, so an endpoint up to `64` units from the step table's - with
the two focus endpoints within `256` world units, X and Z summed - is still
the same framing. When the two eases then close on their endpoints from
**opposite** sides, the live yaws differ by where each glide set out from:
the engine's is put as far short of its own endpoint as retail's live yaw
stood from its, and the channel reads the endpoints' difference. Eases on the
same side, and an engine glide that has landed, keep the engine's own yaw.
`rim_elm_gimard_victory` is the case: its endpoints stand `24` apart, retail
`27` under its own and the engine `97` over.

That placement is the `camera` channel's. The image child then stands such a
yaw on the displayed one (`BattleCamera::seat_eased_yaw`): drawn at the
engine's endpoint less retail's distance, the frame turns by the endpoints'
difference. A party strike's recover glide re-arms its yaw endpoint on the
striker's walk back every pass (`battle_rikuroa_party_vahn_chain_open`: `592`,
`566`, `537`, `510` on the passes after the state, a PCSX-Redux read of the
step table), so a replay a pass apart lands `28` off, and the bodies the
[near-camera ghost](../subsystems/battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68)
draws beside the eye swing a third of the screen on it (`image` `.840` to
`.885`; `battle_ropeway_party_vahn_slash_kick_mid` `.722` to `.766`).

The focus follows the yaw's phase. A yaw whose endpoint agrees to the unit
takes retail's live value - retail's point in its ease - and a focus
endpoint a few units off (a midpoint of body pairs a replay lands within a
step of) would otherwise draw at another point of the ease than the yaw.
Over the same bodies (the yaw tier's focus band) each such focus component
is put as far short of the engine's endpoint as retail's live focus stood
from its, while the engine glides. `player_steal_skeleton_pre` is the case:
yaw `3239` four passes into its ease onto `2358`, the case-7 focus `110` /
`122` short of an endpoint the engine's lands `16` off, where the engine's
own glide had closed to `20` short (`camera` `.976` to `1.0`, `image` `.786`
to `.929`; `battle_noa_miracle_art_combo`'s displayed frame `.644` to
`.782`). Under a yaw that is itself only within the ease band, the focus
keeps the engine's own: carried there, `rim_elm_gimard_victory` (focus
endpoints `102` apart), `rim_elm_gimard_seru_capture_before` and
`battle_melee_hit_spark` all fell.

The yaw counter `ctx[+0x6DA]` is aligned the same way, as the clock it is.
The action SM's prologue adds `max(1, 4 * frame_step / 3)` to it every pass
(`0x801E29E4..0x801E2A24`), from whichever rung of the per-action ladder the
seed or the swing-clip commit stored
([battle](../subsystems/battle.md#battle-camera-exact)), so its low bits at
a capture count the passes retail spent getting there - its frame-step
history and its CD waits, neither of which a replay shares. While the drive
holds the capture's own state, a counter within `0x3F` of retail's reads
retail's (`BattleDrive::steer`, on the headless seed and the image child
alike). The rungs stand `0x80` apart at the nearest (`0x200` / `0x280`), so
a wrong rung still reads as one. The capture band is left out - its drive
gates on the counter instead. `delilas_gi_spirit_artifact` held its Spirit
clip five passes later than retail's (`27` over the seed's `0x800` against
`22`), which left its yaw endpoint five units off, outside the origin
alignment's tolerance, and the channel read the start of the ease instead
of the framing.

A capture whose whole frame-time ring sat at one step drifted the counter at
that step's rate, `inc(s) / s` a vsync, where the engine's step `2` drifts it
one a vsync. The drive carries that step (`r<step>`, `ActionSteer::drift_step`,
from `RetailBattle::step_run` over all sixteen entries), rescales the drift the
engine's counter has run since its last outright store
(`BattleCamera::action_yaw_drift`, `rescaled_yaw_counter`) and pins retail's word
when the rescaled counter is within the same `0x3F`; the rung stays the engine's.
`koru_pre_*` is the case: Gala's Lightning Storm ran its `362` units from the
`0x200` rung at step `2`, retail's ring reads step `3` throughout (`447..584`
hblanks, over `0x1FF`), and `512 + 362 * 4/3` lands `994` beside retail's `997`
where the engine's own `874` stood `123` off. A Done-band capture (`0x51`) is
pinned from the Done arm `0x50`, since `0x51`'s first pass arms case 8 off the
counter and the gate tick is that pass (`camera` `.973` to `1.0`, `image` `.635`
to `.669`).

The slack guards the rung, so where the rung is known on both sides the pin
does not need it. An Attack's counter climbs from the Attack arm's `0x200`
(`0x801E2F20`), and the only later store is the swing re-seed, which fires
on a party seat's commit of an entry whose `+0x87` byte is `2`
(`FUN_8004E13C`, `0x8004E254..0x8004E2B4`; a monster seat never re-seeds).
When none of the acting seat's entries `0x801C9360[seat][0..0x12]` carries
that byte (`RetailBattle::swing_reseed_entry`), the drive hands the rung
(`n<rung>`, `ActionSteer::rung`), and an engine counter standing on the same
rung (`action_yaw_base - action_yaw_drift`) takes retail's word however far
it has run. `cort_evolved_card_pre_doomsday` is the case: Gala's ten-hit
combo (`0d 0c 0f 19 25 0e 0d 19 20`, no entry with `+0x87 = 2` in RAM) left
retail's counter at `1114`, the engine's at `912` on the same `0x200` rung.
Retail's ring mixes steps `3` and `4` (no `r<step>`), and even a steady
step `3` puts the engine's drift at `1045`, outside the slack: retail's
action ran longer than the replay's as well as at a coarser step. The longer
part is the walk, not the combo. Replayed on PCSX-Redux from
`cort_evolved_card_first_menu` with the capture's own monster-pick run and
`LEGAIA_PRE_TRACE=1` ([cast-sequence oracle](cast-sequence-oracle.md#what-each-side-records)),
the run lands on the capture's words (counter `1114`, Gala at `(-125, -254)`,
Cort at `(170, 375)`), and summed in frame steps every clip of the combo
lasts what the replay's does to within a pass (`0x0C` 69 vsyncs against 66,
the art `0x25` 80 against 78, the closing `0x20` 96 against 96). Retail's
Gala, though, starts at `(-985, -2047)` after state `0x0C`'s recentre and
walks 60 vsyncs (counter `512` to `596`) to her first swing. The replay
stands her near her end-of-combo pair, and she arrives in under ten. That
is the gap: about 400 vsyncs from `0x14` to `0x50` in the replay against
465 in retail. Pinned,
case 8's yaw lands on retail's (`camera` `.903` to `1.0`, `image` `.514` to
`.600`), and `gaza2_card_pre_neo_star_slash` with it (`.886` to `1.0`, `.668`
to `.810`).

So a party Attack captured in its Done band also places the walk's start
(`RetailBattle::party_approach`, through the same `CaptureApproach` a
monster strike uses), once a first run has measured the string: the ticks
from the acting seat's first strike-loop pass `0x1E` to the capture's phase
(`EngineBattle::party_combo_ticks`, a vsync a tick). The counter's span from
the `0x200` rung, turned into vsyncs at the frame-time ring's rate (`inc(s)`
units per `s`-vsync pass over the ring's sixteen passes), less that string,
is the walk; the same stream runs again from its start and is kept when it
still reaches. The walk's ray is the captured end pairs' (the string's
pushes run along it), anchored on the target's re-seated pair, since the
string has pushed the target on from where the walk met it
(`World::capture_approach_anchor`). `cort_evolved_card_pre_doomsday`'s
string measures 394 ticks and the ring's mixed `3` / `4` steps put the walk
at 81 vsyncs against retail's 63 - the ring holds the string's tail, not
the walk's step. A walk under eight vsyncs is left to the replay
(`koru_pre_*`: Lightning Storm's span is its string).

The same capture is the Done arm's own pass: its countdown `ctx[+0x6D8]`
still holds the `0x3C` the arm seeds in the pass that stores `0x51`, with
every HP bar settled, so nothing has stepped it (`done_arm_pass`). That pass
was the first to walk the Done table, so the first pass back is a step of
that table. The pass before it was the return state `0x20`'s exit, and that
pass arms no framing: it stores `0x50` (`0x801E5590`) and jumps to the state
tail at `0x801E5F64` past the case `7` / `8` fork, so the walker task steps the
increments the last held `0x20` pass armed and nothing re-arms them. The
frame on screen is that held pass, one exit-pass step further back along
case 7's table (`done_arm_strike_walk_back`). Case 7's endpoints are not in
the RAM, but every input is: the yaw is case 8's (both bases reduce to
`ctx[+0x6DA] - actor[+0x46] - 0x700`), the depth `prescale(ctx[+0x6D0])`, the
focus the midpoint of the two body pairs. The exit pass moved each component
by the increment `ceil(G / 0xC)` the held pass armed off its gap `G`, and two
walks of it narrowed `G` to the gap the Done arm saw, which pins `G`.

The image child takes the displayed pose when the replay's endpoints agree on
the components the walk back moved
(`BattleCamera::glide_endpoint_matches_walked`). Case 7's pitch is `0` (the
prologue zeroes the pose, `sh zero,0x10(sp)` at `0x801D58B4`, and the case-7
base never writes it) and its `TR.y` is `0x500`, so the walk takes both back
too. Case 8 on an idle monster then holds the live pitch and `TR.y`
(`0x801D6BFC`), and the replay's strike leaves them a few units off retail's
(pitch `-23` retail, `-26` replay): an endpoint that is the live value the arm
found is history, not framing. So a component both tables hold
(`BattleCamera::framing_held_components`: retail's endpoint on its live value,
the engine's on its own pose) passes the test and is seated on the displayed
value whatever the two holds read. `koru_pre_*` (yaw `3445` to `3496` on case
8, then `3595` on case 7; depth `6730` to `5998`; pitch `4073` to `4061`) read
`image` `.735` one pass back, `.906` two with the pitch held, and `.976` with it
walked; `cort_evolved_card_pre_doomsday` (depth `6270` to `5922`) `.820` to
`.996`, and its patched twin `cort_evolved_pre_doomsday` `.743` to `.937`. A
target on its knockdown or get-up (case 8 on the held passes too), a framing
style `2` / `3` and a monster's pull-in keep the one-pass pose.

A retail film of the tail (`koru_strip_forced`, `--monster-pick`, the probe's
pre-trace camera columns, [cast-sequence oracle](cast-sequence-oracle.md#what-each-side-records))
confirms the walk: the held pass reads pitch `4058`, yaw `3598`, TR
`(-113, 1280, 5995)`, focus z `-402`, on a case-7 table `{5, 0}`, `{34, 3292}`,
`{245, 8192}`, and the exit pass `0x50` steps it by three vsyncs of those
increments to the Done arm's origin (`4073`, `3496`, `6730`). Each increment is
`ceil(G / 0xC)` of the gap from the pose a pass before the arm, and
`G - 6 * ceil(G / 12)` takes most values twice, six units of gap apart, so the
walk recovers the increment up to that pair: it takes the smaller (pitch `4061`
for the film's `4058`, depth `5998` for `5995`; TR x on the film's own `-113`).
Seated on the film's pose the frame reads `.988`; the ice crystals and mist band
that stood a few rows high in the engine were the held pitch.

Replayed
casts are left out but for the summon invoke `0x32`: their close-ups and
module shots measured worse aligned (`shiny_refactor_gimard_precast` `.904`
to `.861`, with the camera channel level), so the step table there is not the
whole of what retail framed. The invoke is the exception, below, and so is
a module shot still walking on an arm that polls the creature stream
(`cast_module_camera::creature_poll_arm`, `RetailBattle::module_cam_aligned`):
the shot walks on through retail's read, which the replay's resident stream
never waits on, so the headless seed takes the RAM's pose and the image child
the pose walked back along the shot's own table, built once on the arm
(`vera_summon_mid_cast`, PROT 0905's arm 3: `camera` `.994` to `1.0`,
`image` `.985` to `.996`). Aligned on PROT 0930's side-band wait instead,
`horn_summon_mid_cast` fell `.988` to `.976`. A
correct camera can also cost a frame whose content differs: aligned,
`battle_melee_hit_spark` films the engine's mid-somersault Vahn closer up
(`camera` `.948` to `.990`, `image` `.566` to `.536`). The `super_queue_replace_*`
trio, captured two passes into `0x14`, read pitch `128` at rest in retail's
table - tilted by an earlier action's style - against the engine's `3`; with the variant pinned and the origin aligned the trio's frames read `.547` (`.331` without), the remaining gap the per-art yaw and the approach focus.

The variant needs a pin, not a stamp, to reach a capture that early: the
seed pass `0x0C` rolls `ctx[+0xD]` and hands the action to the state that
arms the framing on the same tick, so a stamp made before the tick is rolled
over and one made after it lands a pass late. The drive sets
`BattleActionCtx::camera_variant_pin` for its seat across the pre-seed states
and the seed itself; the seed stores the pin over its roll after the draws
(the `rand()` stream is unchanged).

Only a capture that stands past its seed holds a roll to pin. One captured
ahead of it (`0x00`, `0x0A`, `0x0B`, or the seed pass `0x0C`) holds the byte
the previous action left, and its seed has not rolled yet, so the drive pins
nothing and the replay keeps its own roll. A frame taken at such a gate is
drawn before the seed either way; what the pin reached is a child that plays
on past its gate, the audio comparison's cast rows. `evil_medallion_rage_battle`
reads `0` at `0x0A`, and a Mednafen RAM film of the state shows retail's seed
rolling `1` (the second of its two draws, `rand() % 4`, the per-pass discard
`0x80046D2C` the first), which the replay draws too once its stream is seated
on the gate's `rand()` word. Pinned to `0`, its Rage string framed half a
turn from retail's camera: the case-6 / case-7 yaw read about `2700` in
`0x1E` against retail's `640`, a monster stood behind the lens where retail
has Noa, and the dispatcher's near reject (`FUN_8001ADA4`, view depth under
`0xA1`) dropped other bodies than retail's. With the roll the replay's view
depths follow each node's `+0x34` within a few hundred units and the near
reject agrees on `36` of `37` sampled `0x1E..0x20` passes; `0x1F`'s frame
steps read `17` frames, `66` vsyncs, `15` at step 4 against retail's `17`,
`65`, `14`.

A monster's strike takes the pin and the stamp on the same terms as a party
member's action; a monster cast does not (its Magic arm stores `0` over the
roll, and stamped across the cast states `battle_map01_lippian_kiss_of_death_mid_cast`
framed `.916` to `.843`). The strike keeps the seed's roll too - Attack makes no store of its
own - and the in-fight arm reads bit 1 as the shot's tilt: across the
26 strike captures retail's pitch is `128` exactly where `ctx[+0xD]` has bit
1 (`battle_korb2_medusa_strike` `3`, `battle_chitei2_kemaro_lv2_strike` `1`).
Pinned for party seats alone, every monster strike framed on the replay's
roll, and half of them stood on the other tilt.

A monster strike captured on the strike loop's first pass (`0x1E` at
accumulator `0`) is also gated on the strike clip. That pass commits the clip
and zeroes the accumulator, so the age alone is met one pass ahead of the
commit, with the engine's attacker still on its idle and the strike framing
not yet armed: `battle_chitei2_kemaro_lv2_strike` reads Kemaro on clip `0x06`
at cursor `-24`. The idle and walk clips (`0` / `1`) are left ungated, since
the engine may hold them under another id.

The clip that gate names is the first byte of the strike stream the picker
drew (`+0x1DF..`, its swing picks as archive entry indices), and a replay on
another stream draws other picks, so the gate held only on a stream whose
picks happened to start on retail's. When no stream reaches the phase, the
search runs the streams again with the attacker's stream stood on the
capture's own from the seed to the approach's end
(`RetailBattle::strike_stream_steer`, `ActionSteer::queue` on a monster
seat); the picks are drawn by then, so no draw moves. It is a fallback, not
the rule: stood on the capture's stream from the start, every strike of that
seat matched the gate and the fight reached the phase rounds earlier, which
moved the strikes a stream already reached both ways
(`battle_korb2_medusa_strike` `.874` to `.953`,
`battle_doman_killer_wolf_strike` `.973` to `.954`).
`battle_tower_guardian_strike` reached its phase on one stream of the list,
which the Guardian's corrected cast clip
([above](#monster-casts-the-drive-relies-on)) took away; it reaches on the
fallback.

<a id="a-delegated-seats-stream"></a>
**A delegated seat's stream.** A party seat the auto-fill leg of `FUN_801F0450` takes (record
`+0xF8 & 0x2000`, status in the `0x380` delegation group: the Evil Medallion's Rage) has its
`+0x1DF..` stream rebuilt at the round's state `0x00` from `rand()` draws the replay does not
share. `evil_medallion_rage_battle` resolved `22 26 25 22 21`, five arts, and the replay's fill
drew `1F 23`, so its strike loop left `0x1E` after two swings and reached the Done band at `+361`
vsyncs where retail's takes `+640`. Frame-stepped, retail's loop paces each byte as the port's
does: stage, commit on clip `0x11`, stage the next. So the action machine was right and the stream
was the replay's. The drive stands the delegated seat on the capture's stream from the round's
fill to the strike loop (`RetailBattle::delegated_stream`, `ActionSteer::queue` on a party seat
whose bit is in `BattleActionCtx::delegated_seats`). Harness-only. With it the engine's band follows
retail's state for state, `6..11` vsyncs early: the seed's `0x0A` lasts `3` vsyncs where retail's
lasts `9`, waiting on the previous action's clips.

<a id="a-swing-staged-behind-the-capture"></a>
A capture whose first swing is staged but not committed (`RetailBattle::strike_swing_pending`: `+0x1D9 <= 1`, the queue running on past the cursor) takes the same fallback. The strike loop tests the terminator at the new cursor on the pass that stages (`0x801E3998..0x801E39AC`), so a replay that rolled one byte leaves `0x1E` on its first pass where retail's two bytes hold it. The search treats that exit as a miss rather than re-running the state on its last tick, which stood ahead of the first case-7 arm.

Whichever stream reaches it, a first-pass gate keeps the RAM's frame, and
there the attacker stands on the strike entry at the commit's cursor `0` - a
clip the frame on screen never showed. The history rings say what it did show: slot
two of the clip-record ring `+0x234` (the committed entry pointer, a word a
battle frame) and of the cursor ring `+0x17A`. On every first-pass monster
strike in the library they read the arrival's idle, committed one pass before
the strike: entry `0` at cursor `0` on the displayed slot, `24` on the next,
the strike entry at `0` on the live one (`battle_noaru_gilium_lv2_strike`'s
Gilium `0`, `0` / `0`, `24` / `8`, `0`). The cursor walk back
([above](#the-keyframe-each-body-stands-on)) cannot see across a commit, so
the image child poses the attacker on the ring's entry and cursor, resolved
through the record's entry array `*(0x801C9348 + (slot - 3) * 4) + 0x4C`, and
stands it on the position ring's displayed pair
(`RetailBattle::engine_image_displayed_clips`, `LEGAIA_SEAT_DISPLAYED_CLIPS`,
`World::seat_displayed_battle_clip`), after the camera is aligned. Posed on
the idle's `24` instead, the Gilium frame reads `.840` against `.902` on its
`0`, which places the screen on slot two. The same seat lands a capture still
on its walk whose replay reached the clock already on the strike
(`battle_map02_mad_ogre_strike`: the engine's Mad Ogre on entry `7` at cursor
`16`, retail's on the walk at `24`), where the cursor seat refuses a clip the
body does not play. And it lands a walked-in charge cast whose image child
keeps the gate's frame (`RetailBattle::walk_in_shot_aligned`): the three Koru
mid-casts hold the wind-up entry (`5` / `6` / `7`) at cursor `0` on the live
slot and the run entry `1` at `136` on the displayed one, the run clip the
walk-in played (`image` `.943` to `.976` each; the walk's floor rings
[seated](#a-turning-effect-parts-banks-are-a-clock) take them to `.997`). The walk itself is the fourth case
(`RetailBattle::walk_arm_follow_aligned`): arm 0 of a walking body queues the
walk clip with the `+0x1DC` bump (PROT 0952 at `0x801F72C4..0x801F72D0`), which
commits it mid-clip on the next anim tick, so a capture one pass into the walk
arm holds the walk on the live slot and the idle on the displayed one, at the
ring's pair. `battle_tunnelc_xain_bloody_horns_mid_cast`'s rings read the idle
at `0` and `(590, 202)` there and the walk `1` at `16` and `(502, 192)` live;
posed on them Xain reads `.845` against `.796` on the replay's idle at `176`.

Past the walk, a monster's capture-band module arm takes the seat with no
commit in the window, as the magic band's accumulator gate does. The retake
runs `2 * frame_step` vsyncs back (`display_lag_vsyncs`), and
on passes the history stores as the clamp `0x2BC` the frame step reads `3`
where the passes ran `4`, so the replay's frame stands short of the screen
while the rings name the keyframe it showed. `cort_evolved_card_doomsday_mid_cast`
holds Cort's clip `7` on a cursor ring of `128, 96, 64`, `32` a pass, which is
`8` a vsync over four-vsync passes; the retake drew `80`, and the ring's `64`
reads `image` `.894` to `.997`. Across the corpus's cast states the seat also
lifts `battle_teien_berserker_stone_circle_mid_cast` (`.945` to `.964`),
`battle_nilboa_neo_grude_power_up_mid_cast` and
`battle_taiku_thermo_void_accessories_mid_cast`, and moves no state down by
more than `.002`. Grade `capture`.

A monster cast's accumulator gate takes the same seat, commit or no commit. The
gate stops where the replay's accumulator reads the RAM's, so its frame carries
the RAM's keyframe, two passes past the screen, and the cursor seat refuses a
one-shot. The pair at the gate is right: `battle_gimard_tail_fire_a` holds
accumulator `432` beside cursor `224` on both sides once the `0x2A` exit pass
adds nothing to the accumulator ([the camera's prologue](../subsystems/battle-action.md)).
Before that fix the replay stood a pass behind retail at that accumulator,
cursor `216`, and so a pass closer to the displayed `208`, which is the whole of
what the `.982` it scored rested on. On the ring's slot the two Tail Fire frames
read `.985` and `.979`, and Gimard's tail lands on retail's.

A monster's Spirit / Item band is the same clock. A class-`0` Heal or Hyper
Heal commits its cast clip at `0x3D` and plays it through `0x3E` on the
gate's accumulator, so the frame carries the RAM's keyframe there too:
`battle_ropeway_orb_heal_mid_cast`'s cursor ring reads `40, 24, 12`, and the
screen shows the Orb on `12`, still facing the camera, where the RAM's `40`
has turned it and raised its arms. Seated on the ring's slot, the band's
captures read `battle_ropeway_orb_heal_mid_cast` `.922` to `.970`,
`battle_balden_orb_v2_hyper_heal_mid_cast` `.935` to `.992` and
`battle_jou_vera_v3_heal_mid_cast` `.939` to `.977`.

The cases that led here, each a start no word records, and what still
separates them where an endpoint is off the engine's
(`battle_noa_miracle_art_combo`'s yaw endpoint stays unaligned: it carries
Noa's heading, and the strike band turns that onto the target's body pair
every pass, so it moves with the phase of both clips):

- **No clock under the Far option.** `battle_noa_miracle_art_combo` is
  captured in a component strike `0x1E` with Battle Camera Far
  (`0x800846C0 = 2`). Its endpoint is the engine's case-7 target to within the two
  combatants' pose phase (TR z `4915` exact; the focus midpoint `33` units
  and the yaw `31` apart, both read off body pairs - at the capture's
  accumulator the engine's swing clip stands about two frames further into
  its lunge than retail's body pair shows), but the yaw counter
  `ctx[+0x6DA]` is frozen at the Attack branch's `0x200` under Far, and the
  accumulator `ctx[+0x87C]` counts only from the component clip's commit. The
  queue itself is no obstacle - the player entered it through the arts input,
  and the drive replays the same entry from the saved command string - but no
  word says how long retail's camera had been easing off the input close-up,
  so the engine's strike still carries part of that close-up's pitch. The
  two eases are as far along - `587` and `589` units short of the endpoint -
  but close on it from opposite sides: retail's step table climbs
  (`+66` a pass, live `1191`), while the engine's starts at `3240`, where the
  commit's case-9 framing left it, and descends (`2360`). The start is the
  seeding limit; the frame reads it as the stage turned some 100 degrees.
- **The frame step.** The walker adds `increment * frame_step` a pass, with
  the step rebuilt each frame from the duration history at `0x80084098`
  (`frame_step`). The summon close-up's `a3 = 3` lands every pass at step `3`
  and trails its target by `14` units at step `2`, and the captures split
  that way: `theeder`, `gizam` and `nighto_summon_mid_cast` were saved on a
  step-`3` frame and read landed, `freed` and `swordie` on step `2` and read
  the lag. The capture's step is recoverable - the frame driver keeps the
  last sixteen frame times in RAM
  ([battle](../subsystems/battle.md#the-battle-frame-step-is-the-frames-own-cost)),
  and the step is their maximum - but only that window of it. A capture in
  `0x33` / `0x34` whose step is not the engine's `2` has the drive install
  it while the engine sits in that state (`RetailBattle::frame_step_seed`,
  `LEGAIA_BATTLE_FRAME_STEP` for the image child): `theeder` `image` `.380`
  to `.538`, `nighto` `.876` to `.984`. The seed stays off pad drives, which
  play every earlier round through the same states - seeded there,
  `battle_vahn_tri_somersault_super`'s drive reached its round 380 ticks
  later (camera `.864` to `.663`). With the camera's tweens kept in display
  frames under any step, a replayed cast in the module states `0x35` /
  `0x36` measured mixed (`gimard_burning_attack` `image` `+.022`, `camera`
  `-.026`), so those stay at the default step too.
- **The close-up's focus is three passes behind the cursor.** Case `0x12`
  focuses on the caster's body pair `+0x3C` / `+0x40`, and the action SM
  ticks before the draw, so a pass frames the pair the previous pass's
  decode (`FUN_8004998C`) left. The displayed frame is two passes behind the
  RAM's cursor, so its framing stood on the pose three passes back: slot `3`
  of the caster's cursor ring `+0x17A`, not the live pair. That holds at
  either save instant. A state saved after the draw holds the live pose's
  pair (`gimard_summon_start`: body pair `(117, -446)` is the decode of
  ring slot `0`, the live focus `(115, -449)` slot `1`'s); one saved
  between the ticks and the draw holds the previous pose's
  (`gizam_summon_mid_cast`: Noa's `(597, -795)` is slot `1`'s while the
  cursor reads `124`). The harness decodes the slot-`3` pose straight from
  the caster's RAM stream (`framing_body`) and the image child stands the
  close-up's focus on it (`LEGAIA_BATTLE_SUMMON_FOCUS`,
  `BattleCamera::align_summon_focus`) wherever the tween lands inside a
  pass: `gizam_summon_mid_cast` `image` `.965` to `1.000`, two or three
  units of focus that drew Noa two pixels right.
- **A re-armed table whose endpoint the pass moved.** The magic-capture fade
  `0x6F` re-arms case 6 on every pass, as the `0x6E` branch does
  (`jal 0x801d5854` with `a1 = 6` at `0x801E501C`), so its displayed frame
  walks back on the re-arm's widening share. The pass first ramps the
  framing depth `ctx[+0x6D0]` down by `16 * step`
  (`0x801E4FFC..0x801E5014`), so the pass before the RAM's chased a TR z
  endpoint `prescale(16 * step)` further out, and the walk-back widens that
  component's gap by it (`capture_fade_end_shift`). Walked back on the
  re-arm's share with a fixed endpoint, `zora_glare_petrify_pre` stood TR z
  at `4910` (`.971`); on the table's own increment, `4883` (`.996`), which
  read as "`0x6F` arms no framing". That walk lands one increment short on
  a capture still closing on its yaw: `battle_map01_gomboo_steal_mid_cast`'s
  yaw (`21` a unit, `183` to go at step `3`) drew `147` units back, where
  the table's walk put it at `126`, the backdrop eight pixels across
  (`image` `.824` to `.916`; `battle_bubu2_wailing_bird_power_up_mid_cast`
  `.927` to `.940`; `zora_glare_petrify_pre` holds `.999`).
  The yaw endpoint walks with the counter's drift as well
  ([above](#a-case-6-framings-yaw-walks-with-the-counter)). And a capture
  that reads `0x70` may be this pass still: once the load is done `0x6F`
  stores `0x70` and module arm `0` in the pass that ramped and re-armed
  (`0x801E5024..0x801E5048`), and every `0x70` pass pins the style
  `ctx[+0xD] = 1` ahead of the module tick (`0x801E50CC`), so arm `0` under
  another style, with the yaw increment the RAM's own pass re-armed, walks
  back as the fade (`capture_fade_exit_pass`).
  `battle_stone_gizam_v2_water_column_mid_cast` is one (style `0`, yaw `15` with
  `130` to go at step `3`): on the fade's walk its ghost pose stands on yaw
  `3912` and TR z `4485` (`3903` / `4572` on a fixed endpoint), and the
  near-camera test leaves the second monster (seat `3`, `1152` from the test
  point against a radius of `1143`) solid as retail draws it, where it had
  ghosted on the edge (`1143`) and drawn too faint to show (`image` `.993` to
  `1.000`). Grade `disassembly`.
- **A park lasts as long as retail sat in it.**
  `battle_gaza2_park_0x19_summon_melee` is a live-caught park: Gaza's
  fallback Move clip dies short of its target and the action holds in `0x19`
  indefinitely. By the save the case-6 tween had long landed (step-table
  increments `1`, the live yaw eight units behind its endpoint) and the yaw
  counter had drifted to `0x9AC`. The engine walks the approach out instead,
  and the drive takes the first `0x19` tick whose accumulator reads retail's
  `72` - nine frames in, while the ease is still closing on the monster's
  seat (pitch `34`, TR z `5017` against `5324`). Under the old linear glide
  the camera had landed by frame twelve, so the frame scored better against
  a pose retail reached only by parking. Reproducing the park would mean
  reproducing the defect that froze it. The framing itself is exact: case 6
  on the state's own inputs (Gaza at `(-785, 39)` facing `1056`, yaw base
  `2476`, depth `3328`) gives the step table's yaw `1420`, TR `(0, 0x500,
  5324)` and focus to the unit
  (`gaza2_park_action_framing_matches_the_retail_step_targets`). What the
  `camera` channel reads is the engine's Gaza still walking - its focus at
  `z = 830` against the parked `39` - and the yaw base's drift.
- **A glide starts where the last one left it.**
  `nivora_duel_mid_blazing_slash` (Gi's cast, state `0x6E`) is part-way
  through case 6's ease onto its target, and the target is the engine's to
  the unit (yaw `0x6DA - facing = 2058 - 2103`, step-table yaw `4051`, TR z
  `4915`). The two eases also stand at the same point - the live TR z reads
  `4368` on both sides. The yaw differs because the ease starts elsewhere: the
  step table's increments put retail's start near `1720`, a shortest arc
  *down* through the wrap to `4051`, while the drive hands `0x6E` the engine's
  `0x0C` framing at `2620`, a shortest arc up. No word in the state records
  the camera before the cast, so the start is a seeding limit. The frame is
  another matter: the display shows the pose two passes short of the RAM's,
  which the image child is aligned to
  ([below](#a-drives-frame-is-the-one-the-display-showed)).
- **A yaw base the settle arm zeroes.** `shiny_refactor_gimard_levelup` is
  held in the Done band's `0x51` after Gimard's breath killed its victim; the
  step table's endpoints are case 6 on the caster (yaw `ctx[+0x6DA] + 0x800 -
  facing`, `TR (0, 0x500, prescale(0x800))`). The walk's swing does not reach
  that word. PROT 0903's arm 12 calls case 8 on the caster every pass
  (`jal 0x801D5854` with `a1 = 8` at `0x801F761C`), and over a dead victim
  whose render word `+0x04` is still fading that is case 8's dead-target arm,
  which stores `0` over `ctx[+0x6DA]` (`sh zero,0x4(t0)` at `0x801D6B1C`). A
  write watch from `shiny_refactor_gimard_plus35` (the same run, arm 9) shows
  the two writers alternating each frame - the prologue's drift, then the
  zero - for the whole settle, so the Done band reads only the drift since
  arm 12 ended (`56` at the capture, 54 vsyncs at step 2). Arm 12 lasts as
  long as that fade: it also halves the victim's animation rate on every pass
  (`+0x21D = scalar >> 1`, past the countdown's `bgtz`), which slows the dead
  victim's knock-back clip, and it waits for the render word to reach zero
  after the clip lands. What the engine still reads differently is the
  caster's facing: the cast re-faces the caster onto the victim's seeded
  position, and the state holds the victim where its knock-back left it, not
  where it stood when the cast began (`4038` retail against `3983`) - a
  seeding limit.
- **A counter is the round's last turn.**
  `battle_vahn_tri_somersault_super` is Vahn's Super Art played as a
  counterattack on a monster's swing. The drive reaches the counterer's
  strike loop through Vahn's own turn, with every spent key sat out, and the
  case-7 two-shot reads retail's yaw `799` and its focus to nine units.
  Played with every key live, the drive waited many rounds for a counter on
  the capture's seat and cursor and took one off another monster on the far
  side of the party. The third monster's key is not spent (`+0x16C` `235`),
  but the turn the round has reached is the second monster's: inside a
  party seat's attack band `ctx[+0x274]` still names the monster whose
  swing the counter answers (`4` here, where a member's own turn reads its
  own seat). Every combatant still holding a live key ranks behind that
  turn and had not acted by the capture, so a counter capture sits out
  every living combatant but the counterer (`RetailBattle::counter_capture`).
  Left with its key, the third monster walked some `600` units off retail's
  ground before Vahn's turn came up (`image` `.880` to `.927`).
- **A ray burst a pass short.** The melee ray burst (table codes `0` /
  `9`, records `0x801F5484` / `0x801F54B4`) grows its morph lane `+0xA0`
  `0x155` a vsync and ramps its depth-cue level `+0x78` `0x100` a vsync, and
  the replay seats it on its own pass: `rim_elm_gimard_victory`'s lane reads
  `0xFFC` in the RAM (`2728` on screen) where the replay's had grown `2387`.
  The image child seats both words taken back over the two-pass lag (the
  part tick writes them, not the draw); a lane on its `0x1000` clamp names
  no age and is left alone, and other morphing parts are left to the replay
  (`image` `.907` to `.916`). The burst also stands where its program put
  it, with no velocity, and its level ramp fades it without moving it, so
  its position `+0x14..+0x18` is the RAM's on every frame it drew: the
  replay seats it on its own strike point, and the image child seats the
  RAM's. `battle_melee_hit_spark`'s burst, level `0x900`
  against a six-vsync lag, stands at `(-5, -330, 368)` where the replay's
  stood at `(-4, -330, 378)` (`image` `.847` to `.876`;
  `battle_gimard_tail_fire_b` `.953` to `.963`). A ramp younger than the
  lag is seated too: `battle_garmel_party_gala_flying_knee_mid`'s began
  three vsyncs before the RAM's pass on a six-vsync lag, and the state's own
  ordering tables (`ot-raster.py`) put its rays where the RAM's position
  does, three pixels left of the replay's point (`.969` to `.987`;
  `battle_garmel_party_noa_lizard_tail_mid` `.979` to `.983`,
  `rim_elm_gimard_victory` unchanged).
- **A combo cluster that landed early.** The cluster's glide record
  retires on the pass that snaps it and keeps its last `elapsed`, so a
  capture saved a pass or more later reads a landed table while its frame
  still shows the slide (`battle_gimard_tail_fire_b`: both packet pools draw
  the `DAMAGE` label at rest on `x = 208`, the frame on `228`). The cluster
  opens the pass after the damage write that pushes the numeral
  (`FUN_801E805C`), so the newest numeral's ring timer `ctx[+0x85C]` clocks
  it: its age less two passes, less the display lag
  (`combo_cluster_timer_seat`; `image` `.938` to `.953`).
- **A numeral that sank instead of rising.** Retail's floating value rises
  `3/2` of its ring timer above the struck actor's display trio
  (`FUN_801DF6B8`, `0x801DF780..0x801DF7B4`), toward `-Y`. The hosts project
  it through their draw matrix, which ends in the Y flip that cancels the
  models' own, and the anchor went in unflipped: the run fell through the
  floor and left by the bottom of the stage, so no engine frame of a landed
  hit carried the figure retail's shows at row `32`
  (`battle_numerals::popup_square`). Its size was off the same way round: the
  square's half-extent is half the ring timer in **view** units, added after
  the camera matrix has scaled the centre, and it went through the 4x stage
  scale with the anchor - at the 24-px cap from its fourth frame, where
  `battle_melee_hit_spark`'s two packet arenas draw one `15` at `18` and
  then `22` px.
- **A numeral aged on the replay's clock.** `battle_melee_hit_spark`'s `15`
  stood about `18` px above retail's. The readout `FUN_801DF6B8` runs once
  a pass in the first body's draw tick, ahead of every pose decode: it
  lifts the numeral by `3/2` of the ring timer before the pass's step
  (`0x801DF784..0x801DF7B4`), steps the timer by `0x10 * step`
  (`0x801DF7B8..0x801DF7C8`) and reads the trio the previous pass's decode
  stored. A PCSX-Redux film of `rim_elm_gimard_victory`
  (`autorun_drawn_pose_film.lua`) shows that order on every pass: flip,
  anim ticks, readout, decodes, with each readout's trio the one the decode
  before it wrote. So a capture saved after its pass's readout drew, on the
  frame on screen, the timer less the display lag and the pass's own step:
  `288 - 16 * (6 + 3) = 144`, age `9`. The replay had landed the hit two
  vsyncs early and aged its popup to `11`, over a trio one of its passes
  newer (Y `-371`); its own age-`9` frame rose over Y `-335` onto retail's
  row. The image child seats the newest popup's age off the ring
  (`popup_age_seat`, `LEGAIA_SEAT_POPUP_AGE`) and nothing else: the
  renderer reads the struck body's trio on every draw, so the anchor is the
  frame's own readout trio. Once the step seed stands the struck reaction
  on retail's displayed cursor (`36`, readout trio Y `-335` off the pass at
  `24`), that trio is retail's: the engine's Gimard at the RAM's cursor
  `60` reads `(-3, -461, 498)` against the RAM's `(-2, -461, 492)`. An
  anchor taken back to the frame the replay's popup was age `9` stood on
  the cursor-`12` trio (Y `-284`) and drew the `15` about nine pixels
  below retail's.
- **A numeral read off retail's own packets.** Both packet arenas hold the
  readout's digit quads (`POLY_FT4`, colour `0x2C808080`, a 24-texel cell
  of glyph row `v = 64`), so the two newest passes' numerals need no model
  at all. The arena linked into the newest ordering table
  (`DisplayPhase::newest`, walked back from the quad's tag links to a
  bucket) is the newer one; cell width does not tell them apart, since the
  24-px cap can shrink a growing square (`battle_gimard_tail_fire_a`: `24`
  px in the older arena, `23` in the newer). A frame one pass back draws
  the older arena's cells; one two passes back steps each corner and the
  extent back by the older pass's own move (`displayed_popup_cells`,
  `LEGAIA_SEAT_POPUP_CELLS`). A newer run on the rest row `32` hides how
  far it rose, so `battle_melee_hit_spark` (`32` against the older `49`)
  keeps the age seat. `battle_gimard_tail_fire_a` `.966` to `.973`,
  `battle_gimard_tail_fire_b` `.961` to `.972`, `rim_elm_gimard_victory`
  level.
- **Every live numeral, cell by cell.** The arenas carry each numeral the
  ring still draws, so a chain's earlier hit resting on the row sits beside
  the newest one still rising. The rest-row test reads each cell against its
  own older cell, not the run against the run:
  `battle_jou_party_vahn_chain_late` draws `346` on row `32` beside `464` at
  `y = 60` / `83`, and a run-wide test read the resting `346` as the rising
  numeral's unknown, dropped both and drew `464` alone off the age seat
  (`.938` to `.944`).
- **Two passes back, the renderer's own law.** A cell at the cap moves with
  the anchor's projection alone and its width with the cut's parity
  (`0x801DF930..0x801DF9C8` trims to `23` or `24` px), so stepping corners
  back cannot say how it moved: the resting `346` stepped to `x = 97`,
  where retail's frame draws it at the older pass's `93`. So a frame two
  passes behind the RAM takes `FUN_801DF6B8`'s layout instead
  (`displayed_popup_law`, `LEGAIA_SEAT_POPUP_LAW`). Each numeral the newest
  arena drew is matched to its ring slot (a live slot by its value, a slot
  the newest draw retired by the leftover run), its timer stood the two
  newest passes' steps back, and its anchor taken as the struck body's
  display trio off the actor's ring slot behind the displayed pass (the
  framing's slot, [above](#a-shot-armed-after-the-displayed-frame)); the
  image child projects it under its own camera, which stands on the
  displayed pass's walked-back pose. `battle_jou_party_vahn_chain_late`
  reads `.967` to `.984`, `battle_garmel_party_vahn_hyper_elbow_mid` `.988`
  to `.999`, `rim_elm_gimard_victory` `.991` to `.992`;
  `battle_gimard_tail_fire_a` `.987` to `.984` and `_b` `.990` to `.988`,
  their single numeral two to three pixels left of retail's on a knockdown
  whose ring trio the projection reads off the engine's camera.
- **A frame step the replay does not run.** `battle_melee_hit_spark`'s
  passes ran step `3` and an action plan runs the default `2`, so the
  step seed (`RetailBattle::frame_step_seed`) also covers an action in
  flight whose newest passes left the default inside the history. The
  capture's own history says where the run began: Vahn's cursor history
  advances `12` a pass for the newest eight passes and `8` before them
  (rate `4`, the art's halving), and the frame history's entries pass
  `0x1FF` for nine. The seed holds the step back until the acting body's
  clip reaches the cursor the run's opening pass read
  (`RetailBattle::step_run_start`, art clip `0x11` at cursor `24`,
  `BattleState::frame_step_seed_from`), which lands Vahn's cursor (`104`)
  and Gimard's reaction cursor (`36`) on retail's displayed frame. A
  history that never left its step is not seeded, nor a run on the base
  clip `0`, which names no swing (`cort_evil_seru_magic_mid_cast`'s
  state-`0x6F` run read `image` `1.000` to `.967`); over the whole state a
  never-left history measured both ways (`battle_noa_miracle_art_combo` step `3`, `.962` to
  `.972`; `battle_vahn_tri_somersault_super` step `4`, `.955` to `.861`).
  The step seed alone read `.887` to `.884`: the struck reaction's ray
  burst (record `0x801F54B4`) drew shorter, because its lane weight is the
  replay's own clock and the table-form parts ticked once a vsync. On the
  battle pass's part tick ([effect-vm](../subsystems/effect-vm.md)) the
  burst seated on the reaction's commit pass reads wait `0x60` and lane
  `0xFFC` on the displayed frame, the clock that leaves the capture's RAM
  at wait `0x30`, level `0x900` and a clamped lane two passes later, and
  the state reads `.908`.
- **A capture-band hold on a step the replay does not run.** The `0x6E`
  branch re-arms case 6 every pass and the walker steps once a pass, so how
  far its glide has closed counts passes, while the hold is placed on vsync
  clocks (the yaw counter, the depth ramp). A `0x6E` / `0x6F` capture whose
  newest passes left the default step has the seed install that step on
  `0x6E` (`RetailBattle::frame_step_seed`).
  `battle_map01_gomboo_steal_mid_cast`'s newest seven passes ran step `3`
  (ring entries `575..585` hsyncs against the lone member's `~490`), and at
  the default `2` the replay's eye stood TR z `4806` against retail's `4717`
  (camera `.991` to `.998`). The seed applies to the replay's own frames; the
  image child stands on the displayed pose either way.
- **A pass to come is no pass of the run.** A replay stands on the party's
  step only when the capture's sixteen-entry history never left it
  (`RetailBattle::replay_keeps_default_step`). A capture saved inside the
  frame's `VSync` wait already holds the newest entry for the pass to come:
  the driver stores the duration (a long frame as the clamp `0x2BC`,
  `0x800170A8`), reads its step into `0x1F800393` and copies it to
  `0x1F800392` only after the wait (`0x80017170..0x800171D8`). Step bytes
  that disagree, the newer naming the newest entry's step, mark that entry
  as no pass the walk ran, and the run is counted from the one before it
  (`ran_step_run`). `battle_ropeway_party_gala_flying_knee_late` holds a
  clamp under bytes `3` / `4` over fifteen step-`3` entries; its cursor
  rings advance `24` a pass, and on the default `2` the replay crossed
  Gala's hit keyframe a pass early, so the struck monster drew its reaction
  at cursor `16` where retail's frame is the commit pass (`image` `.987` to
  `1.000`). Only this test reads it: applied to every reader of the run, it
  moved `battle_map01_lippian_kiss_of_death_mid_cast` `.999` to `.980`.
- **A spell's damage is a draw.** `battle_gimard_tail_fire_a` / `_b` show
  Tail Fire's `16` on retail's Vahn and the engine's `7`: the
  summon-magic roll and the finisher's no-damage floor are `rand()` draws,
  and Vahn holds the Spirit stance in both (the doubled defence and the
  guard halve), so the figure is one realisation of the stream rather than
  a check of the kernel.
- **An effect's life against the flash.** In `meta_summon_mid_cast`
  (`0x34`, the flash-in nine vsyncs into its ramp) retail still draws the
  invoke clip's ray fan (21 `POLY_GT3` on the battle effect page `0x27`,
  CLUT `0x770E`) over the flash. The engine's fan is one table-form action
  scene that spawns on the cue tick, a tick before the flash, and its last
  ray draws at scene frame `29`: the gated frame is frame `30`, one past it.
  Both clocks run in vsyncs (the fade one per tick, the scene's waits drained
  `8` a tick), so the fan's program ends earlier than retail's for a reason
  the capture cannot show; the gate lands one frame after it.
- **The close-up's accumulator is a second clock.** A summon capture in
  `0x33` before the flash is placed by the close-up's accumulator
  `ctx[+0x87C]`; once the flash-in is up the gate is the fade actor's age,
  and the flash is spawned by the invoke clip's first effect record, not at
  an accumulator value. Two things part the engine's accumulator from
  retail's at the gated instant, and neither is the framing law - every such
  capture reads case `0x12`'s target for its own accumulator:

  - *The accumulator at the spawn.* Retail's stands on `248`, `256` or `264`
    when Vahn's flash spawns (`accumulator - 8 * flash age` across the
    step-`2` captures); the engine's vsync-paced clip spawns on `264` every
    time. Retail's passes are two or three vsyncs long frame by frame and
    both clocks move a whole pass at a time, so which of the three a capture
    holds is its frame-step history. Left alone the engine stood `0`, `8` or
    `16` ahead (TR y `+0` / `+16` / `+32`, TR z and yaw in proportion).
  - *The pass boundary.* A capture is the state after a whole pass - the
    accumulator and the camera walker have both just stepped. The engine
    adds `8` every display frame and steps its camera every frame step of
    them, so a gate that holds between two camera steps reads a pose up to
    two frames of accumulator old. On a step-`3` capture, where the
    three-frame tween lands every pass, that is the whole difference
    (`gizam` one frame, `theeder` two).

  Both are aligned once the gate holds (`PhaseGate::accum_align`, the `k`
  suffix of `LEGAIA_CAPTURE_GATE`; `BattleCamera::align_close_up_accum`): the
  close-up is linear in the accumulator and re-armed every pass, so its eased
  pose trails the target by a constant and is carried from the accumulator of
  the last camera step to retail's. The pitch ramp `ctx[+0x26E]` runs beside
  the accumulator until its cap and is carried with it, which is what pitches
  an early `0x33` capture (`theeder`, two frames of ramp short without it).
  The close-up's yaw keeps a constant off its law, a unit more or less by where
  the idle orbit stood at the dispatch, and takes the state's the same way
  (`orb_summon_mid_cast` `exact` `.898` without it, `1.000` with it).
  A gap wider than one three-vsync pass (`24`) is left for the channel to
  read. The image gate takes the display
  lag off the value, as it does off the flash's age. With it the summon
  close-ups read their framing (`freed`, `iota`, `meta`, `orb`, `swordie`
  and `gizam` exact); what the rest still show is the caster's body pair,
  which the focus and the heading are read off.
- **A spell caster close-up walks its accumulator back.** `FUN_801DC0A0`
  cases `7` (`0x801DC6F0`) and `0x13` (`0x801DCDA0`) re-arm the magic band's
  shot on every pass with `TR.z = ctx[+0x87C] + ctx[+0x6D0] * 2 / 3` and a
  one-frame tween, so the walker lands within the pass and the table holds no
  gap for the walk back to undo. The accumulator is the clock: the prologue
  adds `8 * step` a pass, so the displayed frame stood the lag passes' worth
  nearer (`camera_align::spell_close_up_tr_z_back`, only where the RAM's
  TR.z is that law over its own words). The Theeder Thunderbolt film shows the
  dolly at `25` or `26` a step-`2` pass. `battle_cave01_theeder_thunderbolt_mid_cast`
  holds accumulator `64` over depth `3072` (`3379`) and its screen stood on
  `3328`, which is where the near-camera Vahn draws: `image` `.977` to `.998`
  (`nighto_v3_eye_beam` `.996`, `pump_bat_windcutter` `.993` to `1.000`).
- **On the battle-frame cadence the flash is aligned too.** With
  `LEGAIA_BATTLE_FRAME_CADENCE=1` the replay steps its flash with the pass, a
  frame step of vsyncs at a time, so the ages it can stop on are the spawn
  pass's plus whole frames, while retail's own frames vary in length with
  their cost. `mule_summon_mid_cast` shows age `29` where the replay's
  step-`2` passes hold `28` and `30`, and the flash ramps `0xFF / 20` a
  vsync, enough to lift the whole frame out of the image tolerance (`.017`).
  Once the gate holds the flash is re-run from its spawn to the capture's age
  (`PhaseGate::align_fade`, beside the accumulator alignment), and a flash
  more than one step off is left alone. The age reading itself depends on
  the clock: the block's delay keeps its landing overshoot, and the landing
  tick's step is not in RAM. The battle-frame replay takes the capture's
  step (`nighto_summon_mid_cast`, delay `-1`, duration `14`: `24` vsyncs);
  the per-vsync replay keeps the smallest step the overshoot allows (`25`),
  the reading its gates are matched on (`summon_fade_on`).
  The reading counts the spawn pass's step, which the engine's fade now
  takes too (the actor ticks on its spawn pass), so the gate holds one pass
  sooner than it did while the engine's fade ran a pass late. One state
  reads that pass against it: `zenoir_summon_mid_cast`'s camera (the
  module's dolly `178` short, one step-`2` pass). `mule_summon_mid_cast`
  showed the invoke's ray fan still up for a reason of its own: its fan
  was halted a pass before the RAM's ([above](#a-turning-effect-parts-banks-are-a-clock)). On the `battle_kor_spoon_strike`
  Zenoir film the dolly against the flash-out's age matches retail exactly
  (TR z `11238` at age `24`, `10704` at `30`, `8034` at `60` on both sides),
  so the dolly keeps the fade's clock; what one instant cannot say is how
  long its own CD seek held the module, which sets where the dolly stands
  at a given age.
- **A wait lasts as long as the stream took.** `flute_lippian_midcast` and
  `flute_spikefish_midcast` are captured in `0x32`, which runs case 6 on the
  caster every pass (`0x801E4984`) and holds until the summon archive read
  `0x29`'s route arm queued (`jal 0x8003EC70` at `0x801E463C`) is done
  (`FUN_8003DE7C(1)`, `0x801E498C`). That route arm stores the summon
  close-up's depth `ctx[+0x6D0] = 0x600` (`0x801E4604`) and falls through to
  `0x29`'s own case-6 call (`0x801E4748`), so the step table a `0x32`
  capture holds already targets it: TR z `2457` = `prescale(0x600)`, the
  live word `4279` one pass into that ease. The engine's poll is ready at
  once, so its `0x32` lasted the entry tick, a tick its camera did not step
  on - its frame was still the `0x29` chase toward `prescale(0xC00)`. The
  gate (`PhaseGate::camera_pass`) holds the engine's poll busy until its
  camera has run one pass in the state (`PhaseGate::steer`), which lands
  both step-table endpoints on retail's. Neither the accumulator nor the
  yaw counter places the capture further: the accumulator (`96`, the
  engine `184` on entering the state) counts from the caster's last idle
  wrap, and the yaw counter (`0x818`, 24 frames since the seed) is the value
  the engine's reads on entering the state. What the channel still reads
  is the ease's start - retail's pitch `10` and TR y `1250` climb onto the
  target from below, where the engine's come down to it - the camera
  history before the item command, which the capture does not record. The
  image gate takes the displayed frame two game frames older, the pass
  that entered the state, so it leaves the hold off.

  Both sides then start the ease from retail's pose
  (`RetailBattle::cast_glide_aligned`), the in-action alignment applied to
  the one cast state whose camera is an ease rather than a close-up: the
  headless seed from the live pose, which the channel scores, and the image
  child from the **displayed** one, the live pose walked back two game
  frames along the step table (`displayed_cam_live`). Retail's RAM is one
  pass into the ease and the frame on screen older than it, so the RAM's
  pose lands the frame past retail's (`flute_spikefish_midcast` `.910` to
  `.810`) and the displayed one on it.

  One pass into the ease is also one pass since its table was armed: the
  route arm re-arms case 6 on the close-up depth on the pass it stores
  `0x32`, and the pass before it was still the `0x29` chase toward the
  seed's depth (`FUN_801F0348`, `prescale(0xC00) = 4915` here). Walked back
  two passes along the close-up table the eye stood at `5083`, beyond that
  endpoint and further out than the camera ever was: the near-camera Gobu
  Gobu drew smaller than retail's, and the frame read `.937`. The walk-back
  steps onto the earlier table at the pass that would cross its endpoint
  (`summon_route_prior_end`), which puts the eye one pass back and one
  `0x29` step short of `4915` (`4591`) while the yaw, whose endpoint the arm
  left alone, walks both passes: `flute_spikefish_midcast` `.937` to `.991`,
  `flute_lippian_midcast` `.946` to `.994`.
- **An opening sampled after the sweep.** `v0_1_battle_start_tetsu` (flow
  `0x14`, past the intro timer) is taken once the engine's entry sweep and
  then its intro-name hold are over - the order retail runs them in, since
  the battle tick that owns the names starts only after the sweep. The
  camera reads exact on both sides; what moves the frame is Tetsu's idle
  clip, sampled at whatever phase of its loop that elapsed time lands on.
  The capture holds no word that pins the idle phase.
- **An approach that ends a step later.** `player_steal_skeleton_pre` is
  captured in `0x1E` with Vahn on `(-195, -214)`, where his approach ended,
  and the seed stands him there. The range law
  ([battle-action](../subsystems/battle-action.md)) measures his live pair
  against the skeleton's **body** pair and, for a size class of `3` or
  more, against `size << 4` - `352` for the skeleton's `22` (both sides
  read the same class). On the capture's own pose the metric reads `361`
  (Vahn's `+43` reach offset over the `318` to body `(20, 20)`): out of
  range, in a state only an in-range check enters. Retail's check passed
  with the two at least nine units nearer - on another pose of the
  skeleton, or before the separation pass moved them - and the capture
  does not say which. The anim tick does re-test it: `FUN_80047430`'s
  in-range back-off (`0x80047C3C..0x80047D1C`,
  [battle-action](../subsystems/battle-action.md#where-an-action-leaves-its-combatants))
  steps the acting attacker of an Attack back along its facing for as long
  as the range law reads in range, which leaves a strike loop's attacker
  just outside its reach. The replay's Vahn stops `8` units off his
  captured pair with it, `42` without it, and the phase seat
  ([above](#the-ground-at-the-phase)) stands him on it
  ([above](#an-ease-out-camera-carries-its-history)). The second skeleton,
  which stands off the action at `(56, -622)`, is ghosted in retail's frame:
  the near-camera ghost pass measures it `1172` units from its point on the
  view axis, on the radius `dist / 4` itself. The pass reads the camera the
  frame draws, and the image child aligns the glide onto retail's live pose
  after the tick has run the pass on the engine's own, so it re-runs the pass
  on the aligned pose when every component took retail's value
  (`World::refresh_battle_camera_ghost`); run on the unaligned glide the
  skeleton stood solid (`image` `.929` to `.978`).
- **A push a bystander's sway deals.** `theeder_summon_mid_cast` (`0x33`,
  before the flash) seats Vahn and the third Gilium on their captured
  pairs at the dispatch. The separation pass runs on every battle frame
  straight after the action SM (`jal 0x801E295C; jal 0x80051078` in
  `FUN_80046A20`, gated only on the command-flow byte `0xFF` and the
  running battle-end signal), and pushes a pair whose **body** pairs come
  within `(640 + 704) / 6 = 224` along their bearing (`FUN_80050BB8`). At
  the capture retail's pair reads `230`, no push. The replay pushed both
  `16` units apart during the invoke clip because the Gilium's idle sway ran
  on the replay's clock: its body stood some `45` units nearer Vahn than
  retail's sway puts it, under the threshold for two frames. The cast
  replay is therefore run twice: the first run measures how far each
  bystander's idle loop advances between the dispatch and the phase
  (`EngineBattle::idle_advance`), and the second winds each loop back by
  that much from the capture's cursor at the dispatch
  (`RetailBattle::with_inflight_idle`, `InflightCastSeed::idle`, the third
  `;` field of `LEGAIA_BATTLE_INFLIGHT`). Nobody is pushed, every live pair
  is the captured one at the phase, and the bodies land within `6` units of
  retail's (`camera` `.999` to `1.000`). The frame reads `.874` to `.867`:
  what is left is a whole-frame shift of about seven pixels - the summon
  close-up's focus on the displayed frame - and aligned for that shift the
  frame's error falls (mean `11.7` to `11.3`).
- **A pose two frames on.** `battle_noa_miracle_art_combo`'s case-7 focus
  is the midpoint of two body pairs, and at the capture's accumulator
  (`72`, nine vsyncs after the swing clip's commit) retail's Noa reads body
  `(318, -63)`, the pose the engine's clip shows between its sixth and
  seventh tick; the engine's ninth has lunged on to `(252, -67)`. Retail's
  pair is the one its draw stored the pass before
  ([battle-action](../subsystems/battle-action.md#where-an-action-leaves-its-combatants)),
  so the SM reads a pose one pass old, where the port refreshes the pair
  from the newest pose at the head of each tick. One capture does not fix
  the lag to a frame, so the port's refresh stands.
- **An idle loop restarts the accumulator.**
  `player_steal_skeleton_banner` is saved in `0x20` with Vahn back on his
  idle clip, the skeleton dead and the steal caption up. A looping clip's
  natural end re-commits it, and the commit zeroes `ctx[+0x87C]` for the
  acting actor ([battle-action](../subsystems/battle-action.md#the-animation-rate-byte-actor0x21d)),
  so the capture's `176` counts from the idle's last **wrap**, not from its
  first commit: the history ring (`actor[+0x17A]` cursors, one a frame)
  holds Vahn's idle wrapping 22 vsyncs before the save and the idle's
  first commit 58 back, and the skeleton's knockdown ending between them.
  The age alone matches the first cycle, before the knockdown has ended,
  so the drive also waits for the victim's defeat-fade lane (`+0x04`,
  `0xF0` here - 34 vsyncs of fade) and, since the caption is the steal
  roll's outcome, for the caption on a stream whose kill rolled it. The
  death commit itself lands where retail's does. With a Seru staged the
  lane dates nothing: the death arm raises the fade and the get-up then
  plays on the undimmed body, so the lane holds at `0x200` the whole clip.
  `rim_elm_gimard_seru_capture_before` is saved sixteen frames into
  Gimard's get-up (clip `4`) with the lane at `0x200` and Vahn's idle on its
  third cycle, and the lane gate met the first cycle after the knockdown
  ended, a whole idle loop early. Where the capture's lane is still `0x200`
  and the victim plays a clip other than its idle, the drive also waits for
  the engine's victim to reach that clip's displayed cursor
  (`ActionSteer::fading_clip`, `RetailBattle::target_fade_clip`): image
  `.985` to `.998`. An action drive's age is
  the camera's close-up accumulator itself (`BattleCamera::close_up_accum`,
  `ctx[+0x87C]`), which every commit of the acting seat zeroes, a same-id
  re-commit included (`0x8004BF74`): the Spirit band stages its clip at
  `0x46`, and on the Delilas Spirit captures that clip is the id already
  committed, so a clock that skipped re-commits ran on from before the
  action and met the gate 22 to 42 ticks early. The capture band's hold
  keeps the **clip age** (`BattleCamera::clip_age`, the accumulator with
  the loop re-commits left out), below.
- **A drive's stream is a search result, not a measurement.** The phase of
  `battle_gaza2_park_0x19_target_vahn` is Gaza's swing on Vahn, and the
  monster's pick of Vahn is a draw: the seed search keeps the first
  `BATTLE_RNG_SEEDS` stream whose drive reaches it inside the
  `4000`-tick budget (`LEGAIA_RC_SEED_TRACE` lists them). Its `camera` once
  read `0.967` because six streams ran out of budget and the seventh
  (`0x6A09E667`) reached the swing in round one, at `+660`, with Gaza
  `436` units out of its seat at retail's clip age. Since the change that
  gave the round prompt its open-glide pad hold, which the drive releases
  under it, the drive's presses land on other ticks and the first stream
  reaches the swing at `+3803`, after rounds of party swings that pushed Gaza back;
  its approach lands at clip age `352`, short of retail's (the age-short
  re-run), framing a Gaza `800` units along a walk retail's never took -
  retail's is parked on its seat at `(0, 1490)` by the dead Move clip.
  Neither stream frames retail's pose, so the drop to `0.899` (image
  `0.608` to `0.503`) is which stream won, not a camera defect. A seed that
  re-aimed the monster's first swing (the strike twin of the replayed
  cast's target) brought it to `0.924` but cost `battle_gaza2_park_0x19`
  its image, and was not kept.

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
