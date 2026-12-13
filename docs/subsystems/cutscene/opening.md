# Cutscene: the in-engine 3D opening

Part of [cutscenes](../cutscene.md): the five-scene New Game chain, how its records spawn and the `opdeene` timeline record.

Not every cutscene is an STR movie. The New Game opening - the "Genesis tree" prologue with the
*"…the Seru."* narration - is a chain of **field scenes running in game mode `0x03` (field
RUN)**, rendered in 3D by the engine. `MV1.STR` is the title-attract movie, not this sequence
(see [`boot.md`](../boot.md#the-opening-scene-chain--the-fun_801d1344-intro-skip)).

Each scene runs one **timeline record**: a field-VM script in MAN partition 2 that stages camera
shots, pokes actors, spawns narration and ends by changing scene. The rest of this section is
the record format, how it is spawned and paced, and how the port executes it.

```mermaid
flowchart LR
    A["opdeene<br/>creation crawl"] -->|"0x3F SceneChange"| B["opstati<br/>Seru crawls"]
    B --> C["opurud<br/>Mist crawls"]
    C --> D["map01<br/>fly-in + title card"]
    D -->|"tile 0x1D, 0x5B"| E["town01<br/>pan, name entry, walk-out"]
    A -.->|"Select held after GFLAG 26:<br/>intro skip"| E
```

## The five-scene chain

NEW GAME boots **`opdeene`** (CDNAME/PROT #748) and the opening chains through **five scenes
with zero input** (pinned by a PCSX-Redux cold-boot pixel capture; disc-gated oracle
`crates/engine-scene-host/tests/opening_full_chain_e2e.rs`):

| Scene | Content | Opening record + how it spawns |
|---|---|---|
| `opdeene` | Creation-myth crawl (14 + 8 pages) over the Genesis-tree vignettes | timeline P2[18], spawned by op `0x44` (`44 23`) in the P1[0] entry system script; ends with a `0x3F` SceneChange to `opstati` |
| `opstati` | Seru-intro crawls (3 + 6 pages) | P2[0], op `0x44` (`44 21`); chains to `opurud` |
| `opurud` | Mist-story crawls (4 + 3 + 5 pages) | P2[9], op `0x44` (`44 32`); chains to `map01` |
| `map01` | World-map fly-in: static "twilight of humanity" title card + a 5-page crawl over an aerial approach of Rim Elm | P2[38], spawned by the **walk-on tile trigger** at the arrival tile; scene-changes into `town01` at tile `(0x1D, 0x5B)` |
| `town01` | Establishing pan → **name entry** → Vahn's walk-out (the walk-out is post-confirm) | P2[3], walk-on tile trigger; C1 gate lists flag `0x225` (one-shot) |

The natural chain needs no input. A held Select at any time after `opdeene`'s timeline arms
`GFLAG 26` (near the record's top) fires the `FUN_801D1344` `town01` scene-change packet - the
**intro skip**, not a hand-off gate. See
[`boot.md`](../boot.md#the-opening-scene-chain--the-fun_801d1344-intro-skip).

## Record spawn mechanisms (live-probe-pinned)

An exec-breakpoint on the record dispatcher `FUN_8003BDE0` across the whole opening fires
**exactly five times** - one opening record per scene, via two mechanisms:

- **Field-VM op `0x44` SPAWN_RECORD** (`opdeene` / `opstati` / `opurud`). The scene's P1[0]
  entry system script runs `[44, global_index]`; the dispatcher (`FUN_801DE840` case `0x44`,
  call site ra `0x801DF098`) hands it to `FUN_8003BDE0` with the gate forced to 1. The operand
  is a **global** record index, re-based into partition 2 by subtracting the partition-0/1
  record counts (`- N0 - N1`). See
  [`script-vm/opcodes-spawn-state.md`](../script-vm/opcodes-spawn-state.md#0x44-0x4f-record-spawn--camera--render--state--move-block).
  Engine: `legaia_engine_vm` decodes it as `SpawnRecord` and the host installs the record
  ([`FieldActorSpawnHost::spawn_scene_record`](../../../crates/engine-vm/src/field/host/actor_spawn.rs) →
  [`World::install_spawned_record`](../../../crates/engine-core/src/world/narration.rs)).
- **Walk-on tile trigger** (`map01` / `town01`). The per-frame tile trigger `FUN_801D1EC4` →
  `FUN_801D5630(1, x, z)` → `FUN_8003BDE0(x, z, rec[2], rec[3])` (ra `0x801D218C`): kind-1
  records `[tile_x][tile_z][p2_record][gate]` in the scene `.MAP`'s `+0x10000` trigger block
  (and its `+0x12000` fallback window - see
  [`field-locomotion/trigger-block.md`](../field-locomotion/trigger-block.md)).
  The scene-entry seat lands *on* the trigger tile, and the stale last-tile compare fires the
  same tick, so an arrival spawns the opening record immediately. Past the arrival the compare
  is the player tick's: retail calls `FUN_801D1EC4` only from the settle `FUN_801D1BA0`
  (`0x801D1D80`), once a game frame and ahead of the tick's follow ease (`0x801D1834`), so a
  crossing spawns its record on a frame, and that frame still eases on the lock the tick read
  before its pad step (the walk-on frame's pin in `korb3` `P2[2]`). The pass reads the player
  where the tick left him, before any record slice: `garmel` `P2[0]`'s record moves Vahn from its
  first slice, and retail's focus holds the tick's `z` (`8000`) under the new zone's pitch while
  he stands at `8016`. A snap arm in the record's first slice composes after that pass and is the
  frame that shows: in `tunnelc` `P2[5]` the tick's settle leaves Vahn at `y` `-24` and the ease
  composes there (eye Y `569`), then the record's `[4C 39]` stores the floor `-608` into `+0x16`
  (`0x801E10B8`) and snaps on it (eye Y `3671`), a store-and-entry breakpoint film of the player
  words, the eye and the tick's entries (`autorun_field_walk_film.lua`'s `LEGAIA_WRITES`). The port
  routes a slice's snap before its follow pass, so the pass stands down on a frame a snap already
  wrote. A glide in the first slice seeds its pairs from the eased globals (`FUN_801DD310` reads
  the live pose), so the port runs the spawn frame's ease as the slice's first camera beat routes
  (`Camera::ease_ahead_of_spawn_slice`): `town0e` `P2[6]` opens on a `45` glide, and retail's
  spawn frame shows the focus on the player under the composer's pitch `470` and yaw `0` before
  the glide's first step leaves from there. `gate = 1` spawns the P2
  record; `gate = 0` records are object-binds consumed at scene init (`FUN_8003A55C`) and never
  spawn. Engine:
  [`field_regions::TileTrigger` / `parse_tile_triggers` / `lookup_tile_trigger`](../../../crates/engine-field/src/field_regions.rs),
  [`Scene::field_tile_triggers`](../../../crates/engine-scene/src/scene/scene_ty.rs), `SceneHost`'s
  `spawn_arrival_trigger_record`.

Before spawning, `FUN_8003BDE0` checks the P2 record's **C1/C2 story-flag gates** against the
bitmap at `DAT_80085758` (`bit = byte[flag >> 3] & (0x80 >> (flag & 7))`): **C1 blocks the spawn
if ANY listed flag is set** - the one-shot mechanism (`town01` P2[3] lists `0x225`, set once the
opening has played) - and **C2 requires ALL listed flags set**. Engine mirror:
[`World::p2_record_gates_pass`](../../../crates/engine-core/src/world/narration.rs) over
[`man_field_scripts::partition2_record_gates`](../../../crates/engine-field/src/man_field_scripts/partitions.rs).

### The entry script's install slice runs before an arrival record

The MAN loader runs the scene's system script once before the first actor-list pass:
`FUN_8003AEB0` calls the install `FUN_8003AB2C` (`jal` at `0x8003BAD8`), which drives the
dispatcher `FUN_801DE840` itself (`jal` at `0x8003AD4C`). An arrival record is spawned later,
by the player tick's tile compare, so on the arrival frame the entry script's first ops land
before the record's. The engine installs the record at scene entry and opens its first tick
with the install slice, ahead of the record contexts
(`World::step_install_slice_ahead_of_records`, all three field-run arms); the tick's own system
pass then runs as the script's second.

Where the load is held (the retail-faithful mode), the slice runs inside the hold instead, and the
first tick runs only the second pass (`World::run_install_slice_in_load`). The field init's poller
loop (`0x801D72D4..0x801D7320`) reads the track the slice named and then the side-band bank, `55`
vsyncs each, so the new scene's music opens `55` vsyncs ahead of its first frame, under the last of
the black. The slice's cues, camera words and effects wait for that frame, since nothing drains
them in game mode `2`.

The order is visible in `town01`. `P1[0]` sets the walking tile window `46 24 F6 FA 08 0E`
(`(-10, -6, 8, 14)`), and the opening record `P2[3]` then sets `46 24 EF F3 0A 1F`
(`(-17, -13, 10, 31)`), the window the `rim_elm_zoom_intro` capture holds through the
establishing pan. With the record stepped first, the walking window stood for the whole pan,
and the [crop and the actor cull](../engine/fidelity.md#the-crop-and-the-cull-hold-under-a-scripted-shot)
hid most of Rim Elm while the camera closed on Vahn's house. Pinned by
`crates/engine-session/tests/town01_opening_view_window_disc.rs`.

### Flag 7: the records retail never spawns

The MAN installer `FUN_8003AEB0` opens every scene load by raising system flag `7`, before it
reads the MAN (`lbu v0,0x1618(v1)` / `ori v0,v0,0x1` / `sb v0,0x1618(v1)` at
`0x8003AEEC..0x8003AEF8`, `v1 = 0x80084140`: byte `0x80085758`, bit `0x01`). No shipped script
clears it - the disc-wide field-VM walk finds only `0x7x` tests and `0x5x` sets of it - so from
the first scene of a New Game on it is always up: the `s1_newgame_field` capture (`opdeene`) and
every later retail state read it set.

A C1 list naming flag `7` therefore shuts its record for good. Over a hundred partition-2 records
across the disc carry one, and they are developer leftovers: `town01` / `town0c`'s
`サウンド外` / `サウンド内` ("sound outside / inside") are a bare `Greetings.` box on walk-on tiles
south of the Genesis Tree clearing, and the `izumi` / `vozz` / `conc` / `rikuroa` / `geremi`
records named `Ｐ`, `Ｑ`, `Ｒ`... are camera and seat test points. An engine that skips the
loader's write runs all of them. Engine:
[`World::man_load_entry_flags`](../../../crates/engine-core/src/world/narration.rs), called from
`SceneHost::load_scene` and again after a card load re-applies the save's flag bank; disc test
[`man_load_flag7_dev_records_disc.rs`](../../../crates/engine-scene-host/tests/man_load_flag7_dev_records_disc.rs).
The loader's next writes (flag `0x16` cleared, then raised under the boot latch `DAT_8007B71C`)
are not modelled.

## The `opdeene` timeline record

`opdeene`'s timeline record (partition 2, record 18; record start at MAN offset `0xA47`) is a
field-VM script that interleaves:

- camera staging - op `0x45` `Camera Configure` (a 23-byte payload block) and op `0x46`
  `ViewWindow` (the camera visible-tile-window setter,
  [`encounter.md`](../../formats/encounter.md#the-scratchpad-window-0x1f8003e8eb));
- actors - op `0x23` `MoveTo` and op `0x34` `Effect` spawns;
- the intro-skip arm - op `0x2E` `GFLAG_SET 26` (`2E 1A` at `0xA5E`);
- **inline narration text** (below);
- the terminal `0x3F` SceneChange to `opstati`.
