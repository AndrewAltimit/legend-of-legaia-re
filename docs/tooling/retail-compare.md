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
the pages listed under [Contents](#contents) define the model the scores come from.

**A still cannot see a cast.** The corpus scores one frame per state, and a cast runs
for hundreds of vsyncs, so a high image score on a `*_mid_cast` state says that frame
is close and nothing about the order, timing or length of the cast around it: an arm
that runs late, a record seated all at once and a missing camera arm can all sit in
frames no state holds. On most summons the state's one instant is the white flash,
which the metric cannot see under. Before treating a cast as matched, record it with
the [cast-sequence oracle](cast-sequence-oracle.md).

## Contents

This page holds the operator's half: [running it](#running-it) (with
[parallel states and the result cache](#parallel-states-and-the-result-cache)
and [probing the image child's seat](#probing-the-image-childs-seat)),
[reading the report](#reading-the-report), [the ratchet](#the-ratchet),
[the corpus](#the-corpus) and the [retail observables](#retail-observables) it
reads. The model the scores come from is on its own pages, one topic each; the
stubs further down route to them by section.

| Page | Covers |
|---|---|
| [The seeding model](retail-compare/seeding.md) | How a field, overworld or menu state is put back into the engine before anything is scored |
| [Seeding: timing and phase alignment](retail-compare/seeding-timing.md) | The clocks and phases the seed holds or takes back so both halves score the same instant |
| [Mid-script states](retail-compare/mid-script.md) | Field captures taken while a spawned record runs, and the gate that runs the engine to the same phase |
| [Battle states: entering the fight](retail-compare/battle-seeding.md) | What a battle capture holds, and how the seed enters the same fight on the same stream |
| [Battle states: where the combatants stand](retail-compare/battle-standing.md) | Ground, heading, tint and the HUD glides a battle capture had already landed |
| [Battle states: pushes, recentres and walks](retail-compare/battle-walks.md) | The arts list, double pushes, recentres, the walk phase, spent turns and the Mystic Shield |
| [Battle states: effect parts and billboards](retail-compare/battle-effects.md) | Module parts seated every pass, turning effect banks, effect-pool billboards and the double buffer's phase |
| [Battle states: clips, hits, shots and rewards](retail-compare/battle-history.md) | The keyframe each body stands on, landed hits, the previous actor's shot, granted rewards and field script state |
| [Battle states: placing the phase](retail-compare/battle-phase.md) | The seed plans keyed on the command-flow byte, and the battle-only channels |
| [Battle states: driving to the phase](retail-compare/battle-drive.md) | The pad drive that brings the engine to a capture's action-state phase |
| [Battle states: placing a capture inside a state](retail-compare/battle-drive-capture.md) | The clocks that place a capture inside one action state, special captures and the open cases |
| [Battle states: replayed casts and the track word](retail-compare/battle-casts.md) | Summon-band captures replayed rather than parked, and the BGM track word in battle |
| [Battle states: an ease-out camera carries its history](retail-compare/battle-camera-ease.md) | The battle camera's eased tween, its yaw counter and the pins that align a capture's glide |
| [Battle states: ease-out camera cases](retail-compare/battle-camera-ease-cases.md) | The worked captures behind the ease-out camera rules, each a start no word records |
| [Menu, movie and minigame states](retail-compare/other-states.md) | Menu-class, STR movie and minigame captures |
| [Channels](retail-compare/channels.md) | Every scored channel's rule, including the facing and npcs channels |
| [The image channel](retail-compare/image.md) | How retail's displayed frame and the engine's frame are made comparable, and the pixel scores |
| [A drive's frame is the one the display showed](retail-compare/displayed-frame.md) | The display-lag retake of a battle drive: which pose, camera and step the image child draws |
| [The displayed frame: casters, strikes and shots](retail-compare/displayed-frame-shots.md) | Per-case rules for casters, strikes and camera shots on the displayed frame |
| [Divergence shapes](retail-compare/divergence.md) | The shapes a low score takes and what each indicates, with the framebuffer and ghost cases |
| [Divergence shapes: field scripts, flags and geometry](retail-compare/divergence-field.md) | Field divergences from script history, entry flags and wall / floor geometry |
| [Divergence shapes: arrivals, tracks and cutscene captures](retail-compare/divergence-arrival.md) | Field divergences from glide timing, arrival focus, held tracks and mid-cutscene captures |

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
([arrival states are captured before the town runs](retail-compare/divergence-arrival.md#arrival-states-are-captured-before-the-town-runs)).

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
[the arrival states](retail-compare/divergence-arrival.md#arrival-states-are-captured-before-the-town-runs)).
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

A low score has a shape, and the shape says where to look: the engine drew
retail's other framebuffer, an emulator's dither, a mesh retail does not draw,
script history a card load undoes, or a clock the seed does not replay.

- [Divergence shapes](retail-compare/divergence.md) - the shapes a low score takes and what each indicates, with the framebuffer and ghost cases.
- [Divergence shapes: field scripts, flags and geometry](retail-compare/divergence-field.md) - field divergences from script history, entry flags and wall / floor geometry.
- [Divergence shapes: arrivals, tracks and cutscene captures](retail-compare/divergence-arrival.md) - field divergences from glide timing, arrival focus, held tracks and mid-cutscene captures.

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
