# Field free-movement locomotion

Walking around a town, dungeon or the overworld is one routine: **`FUN_801d01b0`** in the field overlay (PROT 0897, loaded at `0x801CE818`). Each frame it reads the held pad, rotates it into a camera-relative direction, moves the player a fixed distance in 2-unit sub-steps with a collision test per axis, and sets the facing angle. A second routine, `FUN_801d1ba0`, then settles the player's height and starts ledge hops, and a third, `FUN_801D1EC4`, starts the trigger attached to the tile the player stands on.

This page covers that controller, the collision grid and the rest of the per-scene `.MAP` data it reads (walls, floor heights, tile triggers, placed objects), the door mechanisms built on those triggers, and how NPCs face and glide. The [tile-board grid mode](tile-board.md), a puzzle / board minigame in the same overlay, has its own page. The file layout of the `.MAP` itself is on [`field-map.md`](../formats/field-map.md).

The port runs all of it: `World::step_field_locomotion` in `engine-core` against the same per-scene grid, shared by the native window and the browser play page. Where the port differs from retail on purpose, the section says so.

Static analysis does not find the controller: the field overlay only exists in RAM, so there is no static call site. It is pinned by a runtime write-watchpoint on the player position (`scripts/pcsx-redux/autorun_player_pos_watch.lua`), which fires at the four `sh` stores `0x801D0684 / 06E4 / 0744 / 07B4` (player Z+- / X+-), all inside the 1964-byte `FUN_801d01b0`.

<a id="at-a-glance"></a>

## Summary

| Routine | Image | Job |
|---|---|---|
| `FUN_801D1344` | field 0897 | The player's per-tick handler (the field frame pump). Gates and calls the controller. |
| `FUN_801d01b0` | field 0897 | Pad controller: buttons, base step, direction, speed, 2-unit stepping, touch dispatch. |
| `func_0x800467e8` | SCUS | Rotates the held pad by the authored octant `gp+0x2D8` into a camera-relative mask. |
| `FUN_80046494` | SCUS | Wall-slide resolver: returns the direction mask, widened along a wall when blocked. |
| `FUN_801cfe4c` | field 0897 | Per-axis collision: three wall probes on the leading edge plus three actor probes. |
| `FUN_801cfc40` / `FUN_801cf9f4` / `FUN_801cf754` | field 0897 | Actor box test / facing interact probe / per-frame collision candidate list. |
| `FUN_801D56C4` | field 0897 | Single-point walkability probe (the slide resolver's sampler). |
| `FUN_80019278` | SCUS | Floor-height sampler (two height models). |
| `FUN_801d1ba0` / `FUN_801d1878` / `FUN_801d2404` | field 0897 | Vertical settle and clip pick / ledge-hop classifier / hop-arc setup. |
| `FUN_801D1EC4` | field 0897 | Walk-on trigger dispatch and the timed kind-0 warp. |
| `FUN_801d5b5c` | field 0897 | Touch event post (engages the player, resumes the touched actor's script). |
| `FUN_8003AEB0` / `FUN_8003a55c` / `FUN_8003A1E4` | SCUS | Scene-entry map init / placed-object spawn sweep / partition-1 placement seater. |
| `FUN_801D6704` | field 0897 | Per-scene initializer: seats the player and installs the view window. |

```mermaid
flowchart TD
    T["FUN_801D1344 player tick"] --> G{"engaged bit, 0x400 lock,<br/>warp timer or pad hold?"}
    G -- yes --> S
    G -- no --> C["FUN_801D01B0"]
    C --> H["buttons: action, menu"]
    H --> B["base step: 5, 8, 0xC or 0x18"]
    B --> R["camera remap of held pad<br/>FUN_800467E8"]
    R --> W["wall-slide resolve<br/>FUN_80046494"]
    W --> F["clip base, heading +0x26"]
    F --> SP["budget = (base * +0x72 >> 12) * vsyncs"]
    SP --> L{"budget left?"}
    L -- yes --> P["each held axis: FUN_801CFE4C,<br/>commit 2 units if clear"]
    P --> TD["touch and interact dispatch"]
    TD --> L
    L -- no --> S["FUN_801D1BA0: height glide, ledge hop,<br/>clip pick, FUN_801D1EC4 tile triggers"]
```

## Contents

The topic pages under `docs/subsystems/field-locomotion/`:

| Page | Covers |
|---|---|
| [The frame denomination law](field-locomotion/frame-law.md) | Retail's two clocks, the player tick's legs, cadence invariance, when the game sees a press and walk speed. |
| [Per-frame flow](field-locomotion/per-frame-flow.md) | Base-step selection, motion-derived animation, party members in story beats, the wall slide and the authored pad octant. |
| [The clip base and the settle tail](field-locomotion/clip-base-settle.md) | How the walk clip's base and its settle tail are chosen. |
| [Collision probes and touch dispatch](field-locomotion/collision.md) | `FUN_801cfe4c`'s wall and actor probes and the touch and interact dispatch. |
| [The port's collision model](field-locomotion/collision-engine-model.md) | How the port models the probes. |
| [Vertical settle and the ledge hop](field-locomotion/settle-hop.md) | The step-delta globals, settle and trigger, the hop probe, the scripted hop arc and their port. |
| [Smooth field actors and action movement](field-locomotion/enhancements.md) | The two port enhancements to field movement. |
| [The collision grid](field-locomotion/collision-grid.md) | The collision byte, the object-grid cell word, the two floor-height models and the field-buffer load chain. |
| [The trigger block](field-locomotion/trigger-block.md) | The `+0x10000` trigger block's four kind sub-tables. |
| [The timed kind-0 warp](field-locomotion/timed-warp.md) | The kind-0 trigger's timed warp. |
| [Object records, the bind and the door swing](field-locomotion/object-records.md) | The object-record format, which sweep owns an object and how a bind script drives a door's clip. |
| [Spawn position on scene entry](field-locomotion/spawn.md) | Who writes the spawn word, what the initializer does with it and the port's cold seat. |
| [Intra-scene doorways](field-locomotion/doorways.md) | The walk-touch teleport family: move-op forms, the arrival bracket, prop-door rides and the port. |
| [Placement opcodes and the scripted-scene actor](field-locomotion/scripted-actor.md) | The field-VM placement and motion ops, `FUN_801d4a60`'s programs and the travel arts. |
| [NPC facing and glide speed](field-locomotion/npcs.md) | How NPCs face on spawn and while live, and how fast they glide. |
| [The engine port](field-locomotion/engine-port.md) | The port's grid, shared controller, geometry, entry script, encounters, input locks and the movement compass. |

<a id="the-frame-denomination-law"></a>

## Speed and frame rate

Retail runs the player tick on game frames and prices distance in vsyncs; the port runs one tick per vsync.

- [Field locomotion: the frame denomination law](field-locomotion/frame-law.md) - retail's two clocks, the player tick's legs, cadence invariance, when the game sees a press and walk speed.

## Player actor fields used

The player actor pointer is the global `_DAT_8007c364` (the field-scene control block `0x8007c348` `+0x1C`).

| Offset | Meaning |
|---|---|
| `+0x10` | flags. `0x80000` = movement disabled / engaged (encounter pending, cutscene, talk). `0x1000000` = clip comes from the **party** locomotion bank (tested by the clip selector `FUN_800204F8` at `0x8002053C`). `0x200000` = raised for the flight of a ledge hop and by the Riremito travel art. On any actor, bits `0` / `1` are the collision and touch kill switch. |
| `+0x14` | world X (`s16`) |
| `+0x16` | **footing** - the height of the floor the actor stands on (`s16`), glided toward the floor sample by [`FUN_801d1ba0`](field-locomotion/settle-hop.md#fun_801d1ba0---settle-then-trigger). Not an angle; see [the Y field](field-locomotion/npcs.md#0x16-is-the-actors-y-and-no-consumer-reads-it-as-a-tilt). |
| `+0x18` | world Z (`s16`) |
| `+0x24` / `+0x26` / `+0x28` | rotation triple (pitch, **yaw**, roll), PSX angle units. `+0x26` is the heading, set from the pad direction. |
| `+0x5c` | clip id - `1`-based record in the bank the `0x1000000` bit selects; `+0x5e` is the bound id |
| `+0x62` | anim control word (hold / clamp / reverse / end / restart - see [the door swing](field-locomotion/object-records.md#the-door-swing-how-a-bind-script-drives-the-clip)) |
| `+0x68` / `+0x6a` | clip frame cursor (1/16-frame units) / cursor step |
| `+0x72` | per-actor speed multiplier (fixed-point, `>> 12`); also the draw scale, `0` = not drawn |
| `+0x94` | encounter-record pointer (see [encounter format](../formats/encounter.md)) |
| `+0x98` | interaction-target / collision-partner actor pointer |

World coordinates are plain `s16` at 1-unit resolution; one collision tile is `0x80` (128) units. Runtime heading values: `0` = Z-, `0x400` = X-, `0x800` = Z+, `0xC00` = X+ (from the pad-to-facing writes at `0x801d04b8..0x801d0548`). The engine's `render_26` convention stores `0` = Z+, so `engine = (retail + 0x800) & 0xFFF`, with no axis mirror.

Probe trap - read position as 16-bit. `+0x14`, `+0x16` and `+0x18` are adjacent `s16` fields. A 32-bit read of `+0x14` folds the footing into the X high half and reads height changes as position drift. See the [S4 grid-BFS capture](../tooling/playthrough-coverage.md#s4-captured-the-grid-bfs-door-nav-walks-out-of-vahns-house).

## Per-frame flow

Each tick: buttons, base step, camera remap, wall slide, clip base, then 2-unit steps while the speed budget lasts.

- [Field locomotion: per-frame flow](field-locomotion/per-frame-flow.md) - base-step selection, motion-derived animation, party members in story beats, the wall slide and the authored pad octant.
- [Field locomotion: the clip base and the settle tail](field-locomotion/clip-base-settle.md) - how the walk clip's base and its settle tail are chosen.

## Collision - `FUN_801cfe4c`

Per axis, three wall probes on the leading edge plus three actor probes decide whether the next 2 units are clear.

- [Field locomotion: collision probes and touch dispatch](field-locomotion/collision.md) - `FUN_801cfe4c`'s wall and actor probes and the touch and interact dispatch.
- [Field locomotion: the port's collision model](field-locomotion/collision-engine-model.md) - how the port models the probes.

## Vertical settle + ledge hop - `FUN_801d1ba0` / `FUN_801d1878`

After the move, `FUN_801d1ba0` glides the height, picks the clip and fires tile triggers; `FUN_801d1878` classifies a ledge hop.

- [Field locomotion: vertical settle and the ledge hop](field-locomotion/settle-hop.md) - the step-delta globals, settle and trigger, the hop probe, the scripted hop arc and their port.

## Smooth field actors (enhancement)

A port enhancement: field actors drawn between game frames.

- [Field locomotion: smooth field actors and action movement](field-locomotion/enhancements.md) - the two port enhancements to field movement.

## Action movement (enhancement)

A port enhancement: analogue free movement with its own kernel.

- [Field locomotion: smooth field actors and action movement](field-locomotion/enhancements.md) - the two port enhancements to field movement.

<a id="where-the-collision-grid-comes-from"></a>

## Source of the collision grid

The grid is the scene `.MAP`: a collision byte per cell, an object-grid word, a trigger block at `+0x10000` and the object records.

- [Field locomotion: the collision grid](field-locomotion/collision-grid.md) - the collision byte, the object-grid cell word, the two floor-height models and the field-buffer load chain.
- [Field locomotion: the trigger block](field-locomotion/trigger-block.md) - the `+0x10000` trigger block's four kind sub-tables.
- [Field locomotion: the timed kind-0 warp](field-locomotion/timed-warp.md) - the kind-0 trigger's timed warp.
- [Field locomotion: object records, the bind and the door swing](field-locomotion/object-records.md) - the object-record format, which sweep owns an object and how a bind script drives a door's clip.

## Spawn position on scene entry

Where the player stands when a scene loads.

- [Field locomotion: spawn position on scene entry](field-locomotion/spawn.md) - who writes the spawn word, what the initializer does with it and the port's cold seat.

<a id="intra-scene-doorways---the-walk-touch-teleport-family"></a>

## Doorways

Doorways inside one scene are walk-touch records that teleport the player.

- [Field locomotion: intra-scene doorways](field-locomotion/doorways.md) - the walk-touch teleport family: move-op forms, the arrival bracket, prop-door rides and the port.

## Field-VM actor-placement + motion opcodes

The field-VM ops that place and move actors.

- [Field locomotion: placement opcodes and the scripted-scene actor](field-locomotion/scripted-actor.md) - the field-VM placement and motion ops, `FUN_801d4a60`'s programs and the travel arts.

## The scripted-scene actor - `FUN_801d4a60`

`FUN_801d4a60` runs a scripted-scene actor's program, selected by `+0x50`.

- [Field locomotion: placement opcodes and the scripted-scene actor](field-locomotion/scripted-actor.md) - the field-VM placement and motion ops, `FUN_801d4a60`'s programs and the travel arts.

<a id="the-submode-return-state---a-parked-word-nothing-reads"></a>

## The submode return state

Opening a field sub-screen parks a state. The op-`0x49` enter does it twice, in two copies of one idiom in the field overlay, both reaching the scene struct through the pointer at `0x801C6EA4`:

| site | what it does |
|---|---|
| `0x801F13F4` | `scene[+0x2E] = -1` |
| `0x801F1400` | `scene[+0x40] = s4[+0x50]` - park the **pre-enter** handler slot |
| `0x801F140C` | `s4[+0x50] = 7` - install the submode **return** state |
| `0x801F148C` | `scene[+0x40] = s4[+0x50]` - park again, now the `7` |
| `0x801F14AC` | `s4[+0x50] = table[b]`, the op-`0x49` sub-op's own slot |

The second copy is taken only when the install pointer `_DAT_8007B450` is live and its sub-op's table byte (`0x801F33A4 + b`) is not `-1`, so the word ends up holding either the pre-enter slot or the constant `7`.

**Nothing reads it.** Two independent checks:

- *Disassembly.* The idiom (a `+0x2E` stamp followed by a `+0x40` store on the same base) appears twenty-two times in the field overlay under the loosest reading (base-register agnostic, any adjacency window from four to thirty-two instructions), and is the only way `+0x40` is touched through that pointer. A sweep of `SCUS_942.54` and every extracted overlay image for a load off a register holding `*(0x801C6EA4)` finds zero reads of `+0x40` in any width. Every disp-`0x40` load left in the image is off `$sp` or an unrelated record.
- *Capture.* A two-byte read watch on the live `scene + 0x2E` and `scene + 0x40` across a field-to-minigame transition ([`autorun_field_submode_park.lua`](../../scripts/pcsx-redux/autorun_field_submode_park.lua)): while the pointer still named the scene struct - 212 vsyncs - neither word was read. Later hits belong to other consumers of the same address, because the scene buffer is recycled into a GPU working buffer at the transition (writers `0x8001A664` and `0x8001A8C8`; then `lw s4, 0x20(a1)` at `0x80043F74`, `0x80044054` and `0x800455E8` in GTE vertex walks, and the VRAM DMA loop at `0x80059DE4`).

The return is carried by the driver's own `+0x50` handler slot. The port (`crates/engine-field/src/field_submode.rs`) collapses enter and return into one step and keeps no `scene[+0x40]`, dropping a store retail never consumes.

## NPC initial facing

How an NPC faces when placed.

- [Field locomotion: NPC facing and glide speed](field-locomotion/npcs.md) - how NPCs face on spawn and while live, and how fast they glide.

## NPC dynamic facing

How a live NPC turns: snap or ramp, and which writer wins.

- [Field locomotion: NPC facing and glide speed](field-locomotion/npcs.md) - how NPCs face on spawn and while live, and how fast they glide.

## NPC glide speed

How fast an NPC glides between tiles.

- [Field locomotion: NPC facing and glide speed](field-locomotion/npcs.md) - how NPCs face on spawn and while live, and how fast they glide.

## Engine port

How the port runs locomotion on both hosts.

- [Field locomotion: the engine port](field-locomotion/engine-port.md) - the port's grid, shared controller, geometry, entry script, encounters, input locks and the movement compass.

<a id="open"></a>

## Parts the port does not model yet

- **Touch counters.** The `FUN_801d5b5c` post kernel's `+0x2A` / `_DAT_801c6ea4+0xA` counters, which let overlapping touches keep the engaged flag raised until every one is dismissed, are not modelled. The engaged flag, the parked-script resume and the facing save / restore (`World::npcs.facing_save` / `World::release_talk_facing`; [`motion-vm.md`](motion-vm.md#talk-time-facing-is-not-this-vm)) are.
- **NPC walk clips.** A script-walked scene NPC glides in its current pose; see [motion-derived animation](field-locomotion/per-frame-flow.md#motion-derived-locomotion-animation).
- **Static facing fallback.** A placement whose prologue the entry pre-run does not execute takes the fall-through leg's facing, so a later-chapter branch's facing is not selected for it.
- A prop that seats itself still draws where it stood. The hosts hide a placed object by its bind record ([`World::hidden_object_records`](../../crates/engine-core/src/world/narration/field_channels.rs)), and one record binds many placements; the per-placement seat moves the collider only. `vozz`'s cut thickets are walkable and still drawn.
- **Travel-art part stages** are counted, not drawn ([the travel arts in the engine](field-locomotion/scripted-actor.md#the-travel-arts-in-the-engine)).
- More open questions: [`open-rev-eng-threads.md`](../reference/open-rev-eng-threads.md).

## Provenance

- Controller `FUN_801d01b0`, position writes `0x801D0684 / 06E4 / 0744 / 07B4` - `ghidra/scripts/funcs/overlay_0897_801d0684.txt`; the touch / interact dispatch body (`0x801d07c0..0x801d08dc`) in `overlay_cutscene_dialogue_801d01b0.txt` (the `overlay_0897` copy is garbled in this region). Runtime pin: `scripts/pcsx-redux/autorun_player_pos_watch.lua` (write-watchpoint on `*(0x8007c364) + 0x14/0x18`).
- Collision `FUN_801cfe4c`, actor probe `FUN_801cfc40`, interaction `FUN_801cf9f4` - `overlay_0897_801cfe4c.txt`, `overlay_0897_door_801cfc40.txt`, `overlay_0897_801cf9f4.txt`. Candidate-list builder `FUN_801cf754` - `overlay_0897_door2_801cf754.txt`. Touch-post side-band `FUN_8003d038` (`DAT_80073F1C`) - `8003d038.txt`; its motion-VM consumer at `0x8003882C` inside `80038158.txt`.
- Pad remap `func_0x800467e8`, slide resolver `FUN_80046494` - `800467e8.txt` / `80046494.txt`.
- Scene-entry map init `FUN_8003aeb0` (height LUT fill, cell `0x400` OR, player-actor setup) - `8003aeb0.txt`. Object spawn iterator `FUN_8003a55c` - `8003a55c.txt`.
- Floor sampler `FUN_80019278` (both height models) - `80019278.txt`. Its kind-table lookups `FUN_801D5630` / `FUN_801D5AE0` - `overlay_cutscene_mapview_801d5630.txt`, `overlay_0896_801d5ae0.txt`.
- Hop-arc controller: `overlay_0897_door_raw_801d2298_801d2600.txt` and `overlay_0897_door_801d2404.txt` (the base-correct contiguous dumps; the short standalone `801d2404.txt` / `801d2298.txt` are wrong-base fragments, and the bare-named `801d5c08` / `801d5d60` dumps are wrong-image imports).
- `FUN_801d1878` (file `0x3060`), `FUN_801d1ba0` (`0x3388`), `FUN_801d2404` (`0x3BEC`), `FUN_801d5c08` (`0x73F0`), `FUN_801e45bc` (`0x15DA4`) and the three template records (`0x23A64` / `0x23A7C` / `0x23A94`) read directly out of the extracted `overlay_field_0897.bin` at slot-A base `0x801CE818` (`scripts/ghidra-analysis/disasm-overlay-fn.py --base 0x801CE818`).

## See also

[Field/event VM](script-vm.md) · [Motion VMs](motion-vm.md) · [World map](world-map.md) · [Tile board](tile-board.md) · [Field map file](../formats/field-map.md) · [Scene bundles](../formats/scene-bundles.md) · [Scene v12 table](../formats/scene-v12-table.md) · [Encounter + camera regions](../formats/encounter.md)
