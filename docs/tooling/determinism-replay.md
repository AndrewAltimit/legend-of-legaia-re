# Engine determinism + scripted-input replay

The engine can record the pad input of each frame to a `.toml` file and play it back.
The same file always gives a bit-identical state trace. A test that needs no disc
checks this, so a change that makes the engine non-deterministic fails CI.

Three pieces:

| Component | Lives in | Role |
|---|---|---|
| `j-replay-v1` schema | [`legaia_engine_shell::replay`](../../crates/engine-shell/src/replay.rs) | TOML format + parser/writer/validator |
| Determinism gate | [`crates/engine-shell/tests/determinism_j2.rs`](../../crates/engine-shell/tests/determinism_j2.rs) | Disc-free cargo-test; runs in CI |
| `legaia-engine replay` / `record` | [`crates/engine-shell/src/app/cli.rs`](../../crates/engine-shell/src/app/cli.rs) | Headless playback + interactive capture (flag definitions) |

## File format (`j-replay-v1`)

```toml
[meta]
schema = "j-replay-v1"
scenario = "title_attract"        # optional; resolves into scripts/scenarios.toml
rng_seed = 0xDEADC0DE              # initial RNG seed (battle_formulas PsyQ PRNG)
frames = 600                       # total frame count

# Pad-mask transitions. Sparse: only frames where the bitmask changes
# are stored. The dense per-frame stream has length `frames + 1` and
# is reconstructed by `ReplayFile::expand_pad_stream` - the mask in
# slot N is the mask in force on frame N.
[[event]]
frame = 0
pad = 0x0000

[[event]]
frame = 42
pad = 0x4000                       # Cross pressed

[[event]]
frame = 44
pad = 0x0000                       # released

# Optional regression fixture. Each row constrains the recorded
# engine trace at a specific frame; the comparison is by `frame`
# value, not slice index. `active_scene = None` means don't-care.
[[expected]]
frame = 0
scene_mode = "Title"

[[expected]]
frame = 600
scene_mode = "Field"
active_scene = "town01"
```

Pad bits match
[`legaia_engine_system::input::PadButton::mask`](../../crates/engine-system/src/input.rs):
Cross = `0x4000`, Circle = `0x2000`, Up = `0x0010`, Down = `0x0040`,
Left = `0x0080`, Right = `0x0020`, etc. Stored as a plain `u16` so the
on-disk wire form stays byte-readable.

### Compact pad runs

A replay with many transitions carries them as a `[pad_runs]` table instead
of `[[event]]` rows. A soak run changes the pad almost every frame, so one
row per transition costs four lines a frame. Each token is `delta:mask`:
`delta` is the decimal frame count since the previous transition (the first
token's is its frame) and `mask` the pad bitmask in hex without a prefix.
Sixteen tokens make a line:

```toml
[pad_runs]
runs = [
    "0:4000 1:0 1:2000 1:0 40:10 2:0",   # Cross, release, Circle, release, Up from 43, release
]
```

The tokens are the `[[event]]` rows one for one, so both forms parse to the
same `ReplayFile::events` and a file round-trips byte-identically. A file
carries one form, never both. Writers emit runs above
`replay::PAD_RUNS_FROM` events and keep rows for a short or hand-written
replay; `legaia-engine replay-compact <files>` rewrites existing files. It
keeps each file's leading `#` header, and it checks that each rewrite
expands to the same per-frame pad stream before writing.

`ReplayFile::validate` rejects schema mismatches, out-of-order events or
switches, and frame indices past `meta.frames` at parse time. Writers MUST
emit events and switches in frame-ascending order; readers don't sort.

### Session switches

Some session changes reach the simulation without being pad input: a host
key that opens the expansion mode seat, the action-movement switch, the
expansion pack the session runs. A sparse `[[switch]]` array carries them.
A switch at frame `N` is applied before frame `N` ticks, the frame its pad
event would take effect on; several on one frame apply in file order.

```toml
[[switch]]
frame = 0
set = "pack"
id = "sample"
hash = "3f1c...e0"                 # pack_content_hash, 64 hex digits

[[switch]]
frame = 0
set = "action_movement"
on = true

[[switch]]
frame = 240
set = "mode"
id = "builtin-golf"
```

| `set` | Fields | Applies |
|---|---|---|
| `action_movement` | `on` | `WorldToggles::action_movement` |
| `pack` | `id`, `hash` | the pack with that id and content hash becomes the active pack |
| `no_pack` | - | `World::deactivate_expansion` |
| `mode_picker` | - | `World::open_pack_mode_picker` |
| `mode` | `id` | `World::enter_pack_mode` |
| `leave_mode` | - | `World::exit_pack_mode` (also closes a card screen) |
| `card_menu` | - | `World::open_card_menu` |
| `battle` | `formation` | `World::start_expansion_battle` |
| `map` | `map`, `spawn` | `SceneHost::enter_expansion_map` (a scene host only) |
| `run_rules` | `rules` (a table: `mode`, `difficulty`, optional `custom` / `party` / `start` / `ng_plus` / `ironman` / `randomizer`) | `World::run_rules` ([run-rules](../subsystems/run-rules.md#saves-and-replays)); a value row the recorder notes on every change |

The `hash` is `replay::pack_content_hash`: SHA-256 over the pack's canonical
file tree (`ExpansionPack::to_files`), each file as its path, a NUL, its
length and its bytes. A pack read from its directory and from its `.lxpack`
bundle hash the same, and any edit to its content moves the hash. A replay
names a pack only by that pair; the driver resolves it against the packs it
was handed (`replay::PackShelf`) and refuses a pack of the right id whose
content differs, since the recording would not reproduce on it.

The value-setting rows (`action_movement`, `pack`, `no_pack`) are idempotent:
applying one that already holds changes nothing, and re-applying the active
pack does not re-activate it. That lets a recorder note them by watching the
state. The entry rows open something, so a recorder writes them where the
host makes the call.

`replay::apply_switch` applies one row to a `ReplaySeat`: a bare `World`, or
a `SceneHost`, which also enters pack maps and merges a pack's base monsters
on activation. Every switch field is optional in the schema and skipped when
empty, so a file written before switches existed parses to the same events
and serialises back byte for byte.

## Subcommands

### `legaia-engine replay`

Drives a synthetic `World` from a replay file and emits the per-frame
mode trace as JSONL (the same shape as `legaia-engine mode-trace`):

```
legaia-engine replay --input my.replay.toml [--out trace.jsonl] [--strict]
```

Every argument is a flag - `--input` is not positional - and `--out`
defaults to `-` (stdout), so the trace pipes without a temporary file.
`--pack <dir or .lxpack>` (repeatable) supplies the packs the replay's `pack`
switches may activate.

The synthetic driver mirrors the determinism-gate harness: `World::new`
+ an 8-slot actor pool, RNG seeded from `meta.rng_seed`, ticked once
per replay frame. Each frame applies its switches, then its pad, then
ticks. No disc required; a `map` switch needs a scene host and fails here.

`--strict` exits non-zero on the first divergence between the recorded
trace and the file's `[[expected]]` fixture. Without it, divergence is
printed to stderr but the command succeeds.

### `legaia-engine record`

Thin wrapper over `play-window` with a pad-capture hook armed:

```
legaia-engine record --out my.replay.toml --disc "Legend of Legaia (USA).bin" \
    [--scene town01] [--scenario LABEL] [--rng-seed 0xDEADC0DE]
```

Assets come from `--extracted-root` (default `extracted`) unless `--disc`
points at a `.bin`, which supersedes it. The bracketed values above are the
defaults. `--no-audio`, `--world-map` and `--save-dir` behave as they do on
`play-window`, which is the host this wraps.

Every keyboard transition that changes the pad mask is appended to a
`RecordLog` hanging off `PlayWindowApp`. Escape, window-close, and
event-loop drop all flush a `j-replay-v1` file to the configured
output - a mid-session close still produces a usable replay. Auto-repeat
deduplication collapses a stream of identical-mask press events to a
single `PadEvent`.

The file's `meta.frames` reflects the actual recorded duration
(highest `session.frames` observed during the run), so playback of the
captured file replays exactly as long as the human session was.

The recorder also writes `[[switch]]` rows. Before every tick it watches
the world's action-movement switch and its active pack (id and content
hash) and records a row when either moves, whatever moved it - a key, the
options screen, the launch flags. The backquote key's mode picker and leave,
and the backslash key's card menu, record their rows where the key handler
makes the call.

**Interactive-toggle caveat.** Beyond the switches above, `j-replay-v1`
captures the pad stream only - the play-window's interactive camera/movement
toggles (camera distance preset, left-mouse drag-orbit / drag-tilt, wheel
zoom, the precise-movement toggle) are not recorded. The defaults are safe: the
distance preset, orbit, tilt and zoom are pure render framing (no
simulation effect - only the orbit reaches the compass), and replays run with
`precise_movement` off (the retail-faithful quantised remap), matching
the engine-core defaults. The play hosts default precise movement on, so
`record` pins it off for the session; a session that turns it back on with
`R` (or records a non-zero drag-orbit compass) is not replay-stable. The
[cast speed controls](../subsystems/cast-module.md#cast-speed-controls) are
safe to record under: they change how many ticks a redraw runs, and the pad
stream is keyed on ticks.

## Determinism gate

[`crates/engine-shell/tests/determinism_j2.rs`](../../crates/engine-shell/tests/determinism_j2.rs)
is the load-bearing regression check. It drives a synthetic `World`
twice through the same `ReplayFile` and asserts the per-frame state
trace bytes are bit-identical between runs.

The state digest covers:

- `frame` - wall-clock counter from `World::frame`
- `scene_mode` - matches `ModeTraceFrame::scene_mode`
- `pad` - the mask in effect on this frame (from the dense replay stream)
- `rng_state` - PsyQ PRNG running state, the single most important
  drift signal
- `money`, `party_hp_total`, `dialog_active` - structural gameplay state

Three companion tests double-lock the gate's coverage: a different pad
stream produces a different trace (input dimension is observed), a
different RNG seed produces a different trace (seed dimension is
observed), and an `[[expected]]` fixture round-trips through
`ReplayFile::diff` so the regression-comparison side stays honest.

Runs in CI without `LEGAIA_DISC_BIN`.

### Expansion replays

[`crates/engine-shell/tests/expansion_replay.rs`](../../crates/engine-shell/tests/expansion_replay.rs)
holds replays whose switches carry the expansion layer, each run twice and
required to give a bit-identical trace (frame, mode, RNG, purses, party HP,
the active pack, the action-movement switch, the player's position, the
seated monsters, the mode seat's stage and its session `state_hash`, the
mode view, the pack map). Every replay goes through its TOML text before it
runs, and each has a control that must move the trace.

| Replay | Seat | Control |
|---|---|---|
| a three-wave pack formation fought to victory | synthetic `World` | another RNG seed |
| [`builtin_poker_hand`](../../scripts/replays/expansion/builtin_poker_hand.replay.toml): the built-in table, hands folded until the fifth is dealt | synthetic `World` | another RNG seed |
| [`builtin_golf_hole`](../../scripts/replays/expansion/builtin_golf_hole.replay.toml): the picker opened, golf picked, the first hole played out | synthetic `World` | the switches removed |
| a walk into the Genesis Tower map with action-movement jumps (it reaches the arena's encounter zone) | `SceneHost` over the disc | the action-movement switch removed |

The battle and both mode replays are disc-free; the map walk is disc-gated.
A pack content edit moves its hash, so the two pack replays build their
`pack` rows from the pack in hand rather than from a committed file. A
replay that names a pack whose content moved is refused by name (the
`a_replay_refuses_a_pack_whose_content_moved` case).

## Composition with the other oracles

The replay format is a peer to the existing parity gates:

- [`vram_oracle_e1`](../../crates/parity/tests/vram_oracle_e1.rs)
  compares engine VRAM against retail mednafen captures (byte-exact in
  the texpage region).
- [`mode_trace_e3`](../../crates/parity/tests/mode_trace_e3.rs)
  compares engine `(scene_mode, active_scene)` per frame against retail
  snapshots.
- `determinism_j2` compares engine traces against *themselves*, no
  retail capture required - the disc-free side of the parity stack.

Recorded replays bind a scenario label in their `meta.scenario` field,
so a captured session can be paired back to its retail starting state
via [`scripts/scenarios.toml`](../../scripts/scenarios.toml). Future
work pairs `record` + `replay` with E1/E3 to produce identical engine
traces from canonical inputs.

The [`v0_1_playthrough`](../../crates/engine-shell/tests/v0_1_playthrough.rs)
oracle composes these: a disc-free determinism gate plus a disc-gated
convergence gate. Its engine driver is
`mode_trace_oracle::build_engine_mode_trace_field_live`, which calls
[`BootSession::enter_field_live`] so the engine drives a cold boot into
the scenario's field scene (run record 0, install the encounter table,
arm the live loop) instead of sitting in `Title`. Phase 1 asserts the
engine reaches `Field`, the replay `[[expected]]` Field rows hold, the
retail mode-trace converges, and an SC round-trip on the post-Field world
is byte-identical. The Battle leg follows: a New Game cold boot reaches
`SceneMode::Battle` for the opening Rim Elm training fight and converges on
the retail anchors that bracket the transition (the derivation is the
"Scripted Tetsu encounter → Battle" row in
[`re-settled-threads.md`](../reference/re-settled-threads/battle/scripts.md#scripted-tetsu-encounter--battle-v01-oracle-battle-leg)).

<a id="critical-path-replay-the-game-denominated-sibling"></a>

## Critical-path replay

[`crates/engine-shell/tests/critical_path_replay.rs`](../../crates/engine-shell/tests/critical_path_replay.rs)
drives the chapter-1 spine with the **pad** as the only actuator and scores
how far it gets, against a ratcheted baseline in
[`scripts/replays/critical_path_baseline.toml`](../../scripts/replays/critical_path_baseline.toml).

It exists because every other progression oracle is denominated in the disc.
`chapter1_spine_oracle` proves the same legs, but moves the player with
`seat_player_at_tile` - its `walk_onto_tile` helper is a teleport pair that
synthesises the tile crossing, and `chapter1_spine.toml` says as much: the
pad rows "document the traversal" while the diff "drives the transitions by
seating the player on the trigger tiles". That is correct for asking *does
the scene graph connect*, and structurally blind to locomotion speed and
heading, the collision probe, the walkability grid, and the camera-relative
pad remap. Nothing is seated here.

Waypoints come from a BFS over the walkability grid whose edges are certified
by `field_dir_blocked` - the same probe the locomotion step runs. Two
constraints fix the lattice pitch, and both are tighter than "one wall bit":
the probe reaches only ~47 units ahead of the source, so an edge longer than
that is not covered by its own certificate; and a tile centre is `128t + 64`,
so the pitch must divide 64 or the planner can never stand on a doorway's
centreline, where the probe's laterally-spread points then read a one-tile
opening as sealed. Both failure modes were observed before the pitch settled
at 32.

The goal is best-effort by design: a scene exit is a door, and a door tile
reads as a wall (`seat_player_at_tile` documents this), so the planner routes
to the closest reachable node and the follower presses from there. A leg
succeeds on the transition firing, not on arrival.

A stall reports the tile, the world position, the next waypoint, and both
wall arms (`field_dir_blocked` and `field_actor_dir_blocked`) separately -
"the player stopped here" and "the engine says every useful direction is a
wall" are different findings and the bare tile cannot tell them apart. The
first run's stall is written up as
[Rim Elm's south gate](../reference/re-settled-threads/field/movement-doors.md#rim-elms-south-gate);
it found a defect every seated oracle is blind to, and its first two diagnoses were both wrong. A stall report therefore has to describe itself, rather than a bare failure.

<a id="hazards-and-the-difference-between-occupying-and-entering"></a>

### Trigger tiles

On top of the walls the planner routes around **hazard tiles**: tiles the grid
calls walkable and stepping onto ends the leg somewhere else - another scene's
overworld portal, or the door a dungeon leg arrived through. They are keyed in
the dispatch frame (`world >> 7`), which is the frame the walk-on dispatch
compares in.

A hazard is unsafe to **enter**, never unsafe to *occupy*, and conflating the
two seals scenes that are wide open. Retail's dispatcher fires on a tile
*change*, so a step that stays inside one tile fires nothing - while a planner
that tests only the destination tile refuses every step out of a tile it starts
inside. A dungeon arrival is seated on the door it came in through, i.e. inside
a hazard, so that planner reports the whole interior unreachable. The fix is to
compare source and destination tiles, not to shrink the hazard set.

Measured on `keikoku` (`engine-shell/examples/keikoku_reach_probe`, which runs
this per mouth and needs no ladder), from the `(58, 24)` arrival:

| sub-cells reached | avoid set |
|---|---|
| 400,001 | nothing - capped; the grid's `& 0x7F` wrap makes the set endless |
| 1 | trigger tiles within 12, seat tile included |
| 1,114 | the same, seat tile dropped (89 tiles: one chamber) |
| 25,939 | the arrival record's band, and only that |

The four mouths behave identically, which is what rules the arrival seat and
the mouth choice out as causes. Both middle rows are seals in their own right:
the self-block, and a radius that cannot tell a door from the corridor onward.

<a id="scoring-a-dungeon-leg-the-door-not-the-event"></a>

### Scoring a dungeon leg

Every `keikoku` exit returns to `map01`, so `Transitioned("map01")` cannot tell
a traverse from a step back out of the entrance - the shape the rung's first
draft passed on, aiming 47 tiles away, walking two and reporting a clean
transition. What separates them is on the disc: the scene's `.MAP` gate-1
triggers joined to their partition-2 records give four scene-change records,
each returning to its **own** `map01` tile, so the arrival coordinate names the
door. Leaving by a different record is a condition a backed-out leg cannot
meet, and `LEGAIA_CPR_RUNG5_BACKOUT=1` re-aims the leg at its own entrance to
demonstrate that the rung then reads unclear.

Grouping by record also separates three populations a tile radius cannot:
those four doors, the four single-tile arrival beats, and a 27-tile shared beat
record across the chambers' inner doorways. A radius filter hazards the
corridor onward and aims at a beat band.

<a id="a-scripted-sequence-may-be-waiting-for-the-player"></a>

### Scripted sequences that wait for the player

Legs hand the frame to `drain_scripted` while a cutscene or dialogue owns
input. A neutral pad drains a sequence that runs on its own clock; it does
**not** drain one that pages, because a narration page waits on a confirm. Held
neutral, `keikoku`'s record 7 - a story cutscene one-shot-latched on system
flag `0x2BB` - never advances, and the leg reports an engine hang at the band's
first tile. The drain pulses Cross (press 2, release 14) rather than holding
it, because the advance is edge-triggered and a held button pages once.

The pad-inversion arithmetic, the door-identity clause and the baseline parser
are covered by disc-free unit tests, so the file stays non-vacuous in CI where
the ladder skips.

<a id="scene-frontier-ladder-the-breadth-denominated-sibling"></a>

## Scene-frontier ladder

[`crates/parity/tests/chapter1_frontier_ladder.rs`](../../crates/parity/tests/chapter1_frontier_ladder.rs)
asks the other question. The critical-path ladder walks one route well and
reports one number; this one enumerates the whole chapter-1 reachable scene
set and gives every member a verdict, against a ratcheted baseline in
[`scripts/replays/chapter1_frontier_baseline.toml`](../../scripts/replays/chapter1_frontier_baseline.toml).
A route visits five scenes and is silent about the other twenty-two, so
"the engine cannot get past the Ravine" and "no fixture drives past the
Ravine" read identically until something scores the scenes one at a time.

The scene set is the BFS closure of `town01` over each scene's own decoded
`0x3F` destinations, stopped at the **kingdom boundary** - a destination that
is another kingdom's overworld is recorded and not expanded, since `map02` /
`map03` have their own spine oracles. The Drake kingdom's only handoff is
`jiji -> map02`, and the ladder pins that edge. Two limits are structural: the
closure is a reachability partition rather than a narrative one, and it is a
closure over `0x3F` only, so scenes reached by the sibling `0x3E` door warp
(which carries a scene-*type* selector rather than a name) are outside it.

Six rungs per scene, ordered and cumulative: the assets resolve, the MAN
parses, `SceneHost` enters it, the entry script settles and hands control
back, pad-only input displaces the player, an exit record fires and lands in
the scene it names. A scene whose script leaves on its own is marked
not-applicable on the last two rather than failed. Failures are
self-describing in the same spirit as the critical-path stalls: a script park
reports `(pc, opcode)` off the live field VM, a locomotion stall reports the
tile.

<a id="two-guards-that-changed-what-the-numbers-mean"></a>

### Guards against false results

**"Control released" needs a third clause.** The critical-path ladder's
predicate is "no cutscene timeline and no dialogue owning input". A
first-visit record is neither - it is a helper context - so that predicate
returns while `izumi`'s spring choreography is still moving the player. The
frontier ladder waits for the spawned records too.

**Shared state between scenes.** The rungs run in closure order inside one host, and anything a rung
leaves set is still set for every rung after it. When the ledge-hop steering
lock leaked across a scene change, every scene downstream of `tower` reported
the flag with zero driven tiles - a result that reads as a per-scene property
and is a property of the ordering. The tell is the shape: a *contiguous run*
of rungs failing identically, starting at one scene, is a latch, not
twenty-eight scenes. Confirm it by re-probing one of the later rungs from a
fresh host; if it walks normally alone, the ladder is measuring its own
residue. Fix the leak - do not add a per-rung reset that hides it, because the
same residue is what a real regression would look like.

**A locomotion rung needs a released-pad control.** Without one, "the player
walked" and "a script moved the player" are the same measurement. Each scene's
driven probe is scored against a released-pad run of the same length from the
same state, and when the driven run fails to beat its control the scene is
probed once more as a *revisit* (flag banks left latched), which separates
"the engine cannot walk here" from "this scene's first-visit script owns the
player". `izumi` is the case: 30 tiles driven, 30 tiles with the pad released,
4 tiles on the revisit.

<a id="where-the-frontier-stops-and-what-stops-it"></a>

### Where the frontier stops

Every scene in the closure loads, enters and settles. The remaining stops are
all about **doors**, and Part D separates the shapes by running three decoders
over the same MAN: a clean per-partition fall-through walk (what a door *op*
looks like), the recovering destination-table pass (what a door *entry* looks
like), and the ladder's own `.MAP` gate-1 trigger → partition-2 record →
`0x3F` join (what a door the player can *walk onto* looks like).

Ordinary interiors have all three, and so do `uru` and the three dream rooms.
`urudre1` / `urudre2` / `urudre3` once had the destination-table pass alone,
because each of their exits sits `0x2DC` / `0x124C` / `0x2034` bytes into a
partition-2 record behind kilobytes of inline `0x1F` text the clean walk could
not cross; with a text segment decoded as one stride of the stream
([`script-vm/man-format.md`](../subsystems/script-vm/man-format.md#text-segments-and-pickers-are-strides-of-the-stream))
the walk reaches the same `0x3F` the table names. `jouine` has none of the
three, because its exit is not a named scene change at all but the FMV
hand-off `4C E2 08`.

Part E answers the question the decoders cannot: it steps onto **every** gate-1
tile the five carry - the `.MAP` table and the `.PCH` sidecar both - and all
five leave, each for the destination the disc names (`uru` → `map03`, `urudre1`
and `urudre3` → `uru`, `urudre2` → `map01`, `jouine` → FMV 8 → `town0e`
through `cutscene::fmv_post_play_handoff`). Three of the ladder's own caps had
to go first, none of them a property of the disc: the tile sweep stopped at 48
deduplicated tiles while `uru`'s exit band is at positions 63..66 of its own
118; the post-step budget was 24 ticks while `urudre1`'s record alone waits
240 + 60 + 60 frames before its `0x3F`; and watching only for a scene change
could never see an FMV tail.

`urudre2` was the last to fall, and what held it was a **field-VM** defect
rather than a cap. Its only gate-1 record is the 4703-byte King Nebular dream
whose `0x3F` → `map01` is its tail, and about `0x670` bytes before that tail
the record carries `45 C0 00 00` - a camera APPLY. The port read op `0x45`
sub-`0xC0` as an absolute jump to its operand `s16`; retail's arm is a
four-byte fall-through and the `s16` is the apply trigger, so a trigger of zero
restarted the record from byte 0 and the conversation replayed forever. With
the arm corrected the room leaves like the other four. See
[`script-vm/opcodes-actor-ctrl.md`](../subsystems/script-vm/opcodes-actor-ctrl.md#0x45-camera-arm-widths); layout and
the live `uru` pin:
[`world-map.md`](../subsystems/world-map/hub-sweep.md#uru-mais-and-jouine-exits-carried-by-the-pch-sidecar).

## See also

- [`docs/subsystems/engine.md`](../subsystems/engine.md) - the from-scratch engine the record/replay loop drives.
- [`docs/subsystems/script-vm.md`](../subsystems/script-vm.md) - the field/event VM whose pad-driven state the trace captures.
- [`full-game-ladder.md`](full-game-ladder.md) - the segmented New Game to credits ladder, seeded from retail card saves and states along the story spine.
