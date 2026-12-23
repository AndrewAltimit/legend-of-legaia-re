# Field locomotion: the trigger block

Part of [field locomotion](../field-locomotion.md): the `+0x10000` trigger block's four kind sub-tables.

The `.MAP` file's `+0x10000..+0x12000` region is a per-tile trigger block. For kind `k`, the sub-table body offset is the `s16` at `+4k+2`, the record count the `s16` at `+4k+4` (both relative to the block start), and the record stride the byte at `DAT_8007B318 + k`: kinds 0..2 are 4-byte records, kind 3 is 8 (`FUN_801D5AE0`). The four sub-tables tile the block back-to-back in every scene. The generic lookup matches `rec[0] == tile_x && rec[1] == tile_z`.

| Kind | Record | Content |
|---|---|---|
| 0 | `[tile_x][tile_z][dest_x][dest_z]` | **Intra-scene teleport** - a map door. The destination is in half-tiles: `world_x = dest_x*64 + 64`, `world_z = (dest_z + 1)*64`, landing tile `dest >> 1`. See [the timed warp](timed-warp.md). |
| 1 | `[tile_x][tile_z][record][gate]` | **MAN record trigger.** `gate = 1`: walking onto the tile spawns MAN partition-2 record `record`. `gate = 0`: an [object-bind](object-records.md#the-object-bind-which-sweep-owns-the-object-and-its-rest-pose) entry consumed at scene init, never spawned by walking. |
| 2 | `[tile_x][tile_z][coarse: i8][quads: u8]` | **Elevation override** for a ramp / staircase tile ([floor height](collision-grid.md#floor-height-two-models)): `coarse` x `-0x20`, four 2-bit sub-cell steps in `quads` x `-0x10`. |
| 3 | `[x0, z0, x1, z1, type, 0, 0, 0]` | **Region AABB** - the resumable point-in-AABB scan `FUN_80017FBC` (body at `+0x1000E`, count at `+0x10010`). Region types feed the bitmask `_DAT_8007B8F4` and the camera zone query `FUN_801DBA20`. |

The per-tile lookup `FUN_801D5630(kind, x, z)` scans the `+0x10000` block first and **falls back to the `+0x12000` window**. Port: [`field_regions::TileTrigger` / `parse_tile_triggers` / `lookup_tile_trigger`](../../../crates/engine-field/src/field_regions.rs), `IntraSceneTeleport`, `RegionTable`, and [`Scene::field_tile_triggers`](../../../crates/engine-scene/src/scene/scene_ty.rs). See [`cutscene/opening.md`](../cutscene/opening.md#record-spawn-mechanisms-live-probe-pinned) for the opening-chain use.

<a id="the-region-type-mask-is-a-latch"></a>

## Region-type mask

`_DAT_8007B8F4` (bit `n` set when a type-`n` kind-3 box holds a tile) is what field-VM op `0x42` mode 0 tests, and scene system scripts use it as a **room selector**: each pass tests the room bits in turn and installs the first room whose bit is set and whose band flag is clear - its floor ladder (`4C 9E`), view window (`0x46`) and oscillators (`4C 90`). See also [the region selector band](../../tooling/retail-compare/divergence-field.md#the-region-selector-band-and-the-entry-order).

A walk does not rewrite the mask. A five-form reference scan of every code image finds its writers inside three routines only - `FUN_800180EC` (`0x80018114` / `0x80018148`), the zone query `FUN_801DBA20` (`0x801DBA68`) and `FUN_801DE234` (`0x801DE24C`) - reached from:

- the re-centres `FUN_80017DD4` / `FUN_80017EC8`: field init (`0x801D6ECC` / `0x801D6F28`), the warp landing (`0x801D1FE0`), the leader swap (`0x801D2BC0`), the scripted player moves (`0x801DEC9C`, `0x801E1A58`, `0x801E31A8`);
- `FUN_800180EC` from the MAN load (`0x8003B7E4`) and from `[4C 3D]` (`0x801E1118`);
- the zone queries through `FUN_801DE3E0`: the MAN load (`0x8003B800`), `[4C 38]`, `[4C 39]`, `[4C C4]`, the warp landing (`0x801D1FF4`, at the destination halved) and the leader swap;
- the player tick `FUN_801D1344` per frame, only while scratchpad bit 22 is raised (`0x801D17E4..0x801D1830`, at `(coord + 0x40) >> 7`).

So the mask names the room the player last *landed* in.

A retail capture agrees: `conc_field_card_boot` (latched `0x9` in its start building), the player poked into the corridor north of `conc`'s southern hall and walked by pad down column 55 through the whole hall, holds `0x9` on every hall tile (whose boxes give `0x5`), with the floor ladder and tile window unchanged ([`autorun_room_mask_walk.lua`](../../../scripts/pcsx-redux/autorun_room_mask_walk.lua); the port, on the same poke and walk, reads the same three).

The hall's own install (ladder with swaying rungs 1 and 2, window `F6 FA 0A 0A`) therefore runs only from a latch taken inside it - a card load or a battle return there - since no door, arrival or scripted move lands in it.

That matters where two rooms' boxes overlap. `conc`'s southern hall (type 2, tiles `x 45..56`, `z 99..123`) shares its west and east edge columns with type-3 boxes, and those columns are open floor. A mask holding both bits makes the selector install the hall on one pass and its neighbour on the next, for as long as the player stands there: rungs 1..3 jump by 256 / 512 / 1280 units a pass. Retail never builds that mask from a walk, so the port does not refresh the mask per tile (under the free-roam camera, which draws the whole map, every tier of the town would jump with the ladder). Port: `World::requery_region_mask_per_frame`, `World::zone_query_region_mask`; regression `crates/engine-scene-host/tests/conc_room_ladder_latch_disc.rs`.

## The walk-on dispatcher `FUN_801D1EC4`

`FUN_801D1EC4` (PROT 0897, `0x801D1EC4..0x801D2294`) is reached once per frame from the settle's tail. It is one routine with two halves keyed on the warp timer `_DAT_8007B6B0`.

```mermaid
flowchart TD
    E["FUN_801D1EC4"] --> T{"warp timer > 0?"}
    T -- yes --> D["drain timer by vsyncs"]
    D --> Z{"reached 0?"}
    Z -- no --> X["return"]
    Z -- yes --> LAND["landing: seat player, pad hold 0x28,<br/>re-pin camera, run landing tile's kind-1 record"]
    T -- no --> C{"tile = world >> 7<br/>changed?"}
    C -- no --> RP{"re-poll bit set<br/>and player unlocked?"}
    RP -- yes --> K1S["run this tile's kind-1 record"]
    RP -- no --> X
    C -- yes --> F{"cell & 0x600 set<br/>and player unlocked?"}
    F -- no --> ST["store tile, return"]
    F -- yes --> K1["kind-1 arm: gate-1 record spawn"]
    K1 --> K0["kind-0 arm: arm the warp, timer 0x26"]
```

- **Timer idle** (`<= 0`, `0x801D2068..0x801D227C`) - the tile compare. `tile = world >> 7` (the raw shift at `0x801d2068`, not the `(world - 0x40) >> 7` the region refresh uses; the two differ by a half-tile band and a door tile is one tile deep) against the last-tile pair `(_DAT_8007BDC8, _DAT_8007BDCC)`.

  On a new tile it clears the re-poll bit, applies the `cell & 0x600` filter (`0x801d2140`) and the player's movement-lock test - each failure stores the tile and returns - then runs the kind-1 arm (`FUN_801D5630(1, x, z)` -> `FUN_8003BDE0(x, z, rec[2], rec[3])`, ra `0x801D218C`), under `_DAT_8007B6A8` resets the clip base to `2` with the party-bank bit, then the kind-0 arm (`0x801d21c0..0x801d2268`).
- **Landing** (the timer reaching `0`, `0x801D1EEC..0x801D2064`) - in this order: the re-centre `FUN_80017EC8` (`0x801D1FE0`), the zone query `FUN_801DE3E0` at the destination halved (`0x801D1FF4`), the floor sample, the camera snap `FUN_801DB8EC` and focus clamp `FUN_801DAA50` (`0x801D2008` / `0x801D2010`), and only then the landing tile's kind-1 record (`FUN_801D5630` -> `FUN_8003BDE0` at `0x801D2058`). A beat the landing spawns therefore starts on the destination's camera block.

  `dolk2`'s door out of the castle hall lands on the walk-on row of Noa's market beat (P2[11], tiles `(69..=71, 94)`); composed from the hall's block, the beat's closing `45 C0 78 00` glides to the hall's follow shot (pitch `494`, yaw `-630`, `H` `768`) where the market's is pitch `200`, yaw `0`, `H` `520`. The port queues the landing's query and runs it under a scripted shot as well (`Camera::drain_zone_requests_under_script`); a script's own zone arm runs [inside its op](../cutscene/timeline-model.md). Disc-gated: `engine-session/tests/dolk2_door_landing_beat_camera_disc.rs`.
- **Record gates.** `FUN_8003BDE0` checks the record's own C1 / C2 story-flag headers against the bitmap at `DAT_80085758` (C1 = block if ANY set). Flag `7`, which the MAN loader raises on every scene load, shuts the developer walk-on records that list it in C1 ([`cutscene/opening.md`](../cutscene/opening.md#flag-7-the-records-retail-never-spawns)).

<a id="a-crossing-made-under-the-movement-lock-is-consumed"></a>

<a id="a-crossing-made-under-the-movement-lock-is-consumed"></a>

### Crossings under the movement lock

The compare records the new tile before it decides whether to act: both the `cell & 0x600` filter (`0x801D2144`) and the lock test `+0x10 & 0x80000` (`0x801D214C..0x801D2158`) land on `0x801D226C` / `0x801D2270`, which store the tile without a lookup. A crossing made while a cutscene holds the player is spent; when the lock lifts, standing on the tile fires nothing, only a further crossing does. The same exit is reachable in free walking: the walk tick `FUN_801D0B90` sets the lock at `0x801D0D14` on the tick the Incense window reaches zero, after the frame's gate at `0x801D1694` and before the mover and this compare, so a tile entered on that frame is consumed ([field sequence breaks](../../reference/glitches/field-sequence-breaks.md)).

A PCSX-Redux capture on `kor5_field_card_boot` shows it ([`autorun_w7c_kor5_tail.lua`](../../../scripts/pcsx-redux/autorun_w7c_kor5_tail.lua), captures `captures/w7c-0921/kor5_k2` and `kor5_k3a`). `kor5` P2[3]'s cutscene holds `+0x10` at `0x098A2880` (lock set) until well after it latches `0x43A`; a tile poke onto P2[4]'s trigger `(32, 41)` under the lock moves the last-tile pair and never reaches `FUN_801D5630`. From a checkpoint after the lock clears (`+0x10 = 0x09820880`), a poke onto `(32, 40)` then `(32, 41)` dispatches P2[4] (`FUN_8003BDE0(32, 41, 4, 1)`, `ra 0x801D218C`) on the first crossing.

The same captures walk `kor5`'s `0x43A -> 0x436 -> 0x6C4` chain, whose links are the partition-2 C1 / C2 headers plus the `.PCH` walk-on table (P2[3] `(32,43)`, P2[4] `(32,41)`, P2[5] `(21,52)`, P2[8] `(32,86)`):

1. P2[4] latches `0x464` at `+0x1037` and its closing `3E FF 0E` starts a battle (monster `165`; the capture holds its HP at `1`, a synthetic bypass - losing is a game over, master mode `0x16`).
2. Back in the field the scene reloads; P1[0] sees `0x464`, clears it and spawns P2[5] through op `0x44` (`FUN_8003BDE0` from `ra 0x801DF098`).
3. P2[5] sets `0x436` at `+0xD0D` (`54 36`, `FUN_8003CE08` from `ra 0x801E3598`) - 3,336 vsyncs after `0x464` clears (`kor5_post_436_organic`, from `kor5_post_43a_checkpoint`).
4. P2[8] (C1 `{0x6C4}`, C2 `{0x436}`) dispatches on the first crossing of `(32, 86)` and writes `0x6C4` in the same frame (record `+0x75`).

The chain runs with nothing poked but the two trigger tiles and the enemy HP. A probe leg on this chain has to end on the flag: poking `(32, 41)` again after the reload re-dispatches P2[4] over the running P2[5].

<a id="the-same-tile-re-poll"></a>

### The same-tile re-poll

On an unchanged tile the dispatcher re-runs the tile's kind-1 record every game frame while scratchpad `0x1F800394 & 0x80000` is set and the player's lock is clear (`0x801D2090..0x801D20F8`; kind-1 only, without the changed-tile arm's clip reset). A crossing clears the bit first (`0x801D2110..0x801D2120`). The dispatcher runs inside the player's tick, so the record is spawned, stepped and ended within one frame and never holds the player: a PCSX-Redux run along `town01`'s row 19 covers 16 units and steps the walk clip on every game frame with the bit up.

Its only setter is field-VM op `2E 13`, its script clear `2F 13`, and every mode entry clears it. The users are Rim Elm's "stand here and press" beats - `town01` P2[12..14] on tiles `(30..32, 19)` and their `town0b..0e` twins: each record raises the bit, tests the held pad (`42 01 00 05 00`), and on a press clears it and runs its beat.

<a id="a-committed-battle-holds-the-compare"></a>

### Crossings during battle entry

Between a `3E FF` and the fight, the intro overlay (PROT 0979) sits over the field overlay's head, this dispatcher included, so no trigger tile fires in that window.

## Kind-1 gate 1: walk-on record spawn

A gate-1 hit spawns its partition-2 record as a new field-VM context. This is how town exits work - Rim Elm's south-gate tiles reference the record whose script runs the `0x3F` named scene change to `map01` - and how walk-on story beats and the opening-cutscene records launch (`map01` / `town01`: the entry seat lands on the trigger tile and fires the same tick).

<a id="the-gate-bitmap-is-the-system-flag-bank"></a>

### Gate bitmap

`DAT_80085758` is the field VM's `0x50` / `0x60` / `0x70` flag bank, one store shared by the record dispatcher's C1 / C2 test and the VM's flag writes, so a `set` is immediately visible to the next record's gate. It overlaps the saved story-flag window at byte `+0x158` (`0x80085758 - 0x80085600`).

<a id="the-c1-one-shot-latch"></a>

### One-shot records

A beat that should play once `0x50 SET`s the very flag its `C1` lists. The `town01` dinner chain is the canonical example: `P2[4]` (`C1=[550]`, sets `550`), `P2[5]` (`C1=[551]` `C2=[550]`, sets `551`). Two variants: a record with **empty** C1 / C2 is spawned on every crossing and self-manages through an internal `0x70 TEST` / `0x50 SET` on a private flag (`town01` `P2[6]`, flag `558`); and the overworld mist-wall bands (`map01` P2[34..36], `C1=[0x482]`) carry no `set` (their script is an inert `21 26 FE FF` park), staying live until an external story event sets `0x482`.

### Port

`SceneHost::dispatch_walk_on_trigger` is the per-frame tile compare. It ticks the warp first, compares against the host's last-tile mirror, and on a crossing runs the kind-1 arm (`World::install_gated_p2_record`, C1 / C2 checked through `World::p2_gate_flag_set` = `system_flag_test`) then the kind-0 arm. A scene entry or warp arrival marks the compare stale so the arrival tile fires on the first tick. It mirrors the retail rules above:

- A crossing is **consumed** whenever a script owns the player - a cutscene timeline, a dialogue, or a concurrent helper record (`World::script_context_engages_player`). Deferring it instead bounces the player between `rugi`'s two warp pads forever, and lets `taiku` P2[16] (Zora Castle's post-boss cutscene, which walks the player onto P2[15]'s tile `(16, 28)`) re-arm itself.
- The re-poll is `world::WALK_ON_REPOLL_FLAG`, looked up on game frames only (`repoll_due`). A record spawned between two frames would stand unstepped into the next one and hold the player for it, which halves his speed and drops him to the idle pose.
- `World::field_scripts_held_for_battle` holds the compare.
- It runs in field and world-map mode. On the overworld a gate-1 record that is a portal (carries a `0x3F`; `SceneHost::p2_record_is_portal`) is left to the world-map entity SM (`OverworldPortal`), and only non-portal beat records spawn here - the Drake mist-wall bands, whose records are an inert `21 26 FE FF` park.
- The changed-tile arm is the kernel `field_warp_tile::walk_on_crossing` and the same-tile arm `walk_on_repoll`, both held to `FUN_801D1EC4` over every field scene by the [retail kernel differential](../../tooling/retail-kernel-differential.md). The crossing applies the `cell & 0x600` filter to the live object cells. The kind-1 lookup takes the first record on the tile whatever its gate; a gate-`0` record spawns nothing and hides a later one, and any non-zero gate spawns. The clip-base reset under `_DAT_8007B6A8` follows every kind-1 hit, gate `0` included.
- The engine save mirrors the flag bank into the story-flag window and reloads seed it back.

Disc-gated: `crates/engine-scene-host/tests/walk_on_trigger_dispatch_disc.rs` (opening-to-free-roam progression, south-gate exit to `map01`, house-door contact teleport, ambient no-lock, gate-flag save round-trip, `a_repoll_record_reruns_until_the_press`, `a_crossing_under_a_running_helper_is_consumed`).

<a id="how-the-port-runs-a-spawned-record"></a>

### Spawned records in the port

On-disc partition-2 records have **no end opcode**. Retail leaves finished records spinning as parallel contexts; the port's modal cutscene-timeline stepper (`World::step_cutscene_timeline`) recovers a completion point three ways:

- **Choreography wrap.** An `Advance` jumping backward onto an already-executed PC completes the timeline. Records finish in a tight `Nop` + `JmpRel`-to-self park (the fog-config / flag-reset ambients `town01` P2[16] / P2[21] / P2[22]) or loop back to their conversation top as a resident actor-driver (the Mei walk-on beat's op-`0x45` APPLY jump). Real waits (`0x4A` WAIT_FRAMES, flag-test handshakes) `Halt` at their own PC and never trip the rule.
- **Inline dialog boxes.** A record byte with `& 0x7F < 0x20` at the PC is the retail dialog-SM transition (`FUN_80039B7C`), not an opcode. A `0x1F` lead opens a dialog panel over the record bytes and parks the timeline; confirm dismisses the box or commits a picker choice. Stray terminators (`0x00..0x1E`) are consumed.
- **Cross-context targets.** A record's `0x80`-bit ops resolve against both channel families: partition-1 placement contexts (`script id = N0 + placement`, `FUN_8003A1E4`) and `.MAP` object-bind contexts (`script id = flat record index`, `FUN_8003A55C`). The `town01` Mei beat (`P2[4]`) uses both: `CC 46 51 11 1D 00 3C` seats placement 34 (Mei) at the Vahn's-house door tile `(17,29)`, while the `CC 01 ...` ops swing the door object (flat record 1).

  A `4C 51`-family poke seats the target exactly, hide-box `(127,127)` seats included - the beat despawns Mei that way and she stays hidden until the next scene entry re-runs her prologue. An id that matches no channel is skipped by its decoded width; running it against the timeline's own context corrupts the caller. Resolved-channel `4C A0` busy-waits fall through, because engine channel pokes complete synchronously. Disc oracle: `crates/parity/tests/field_npc_entry_positions_disc.rs`.

## Kind-1 gate 0: object binds

A gate-0 trigger is **not** a tile the player steps on. It is the lookup key a `.MAP` *object* uses to find its script. `FUN_8003A55C` walks the object grid at scene init and, for each placed object, looks the kind-1 trigger up at the object's **key tile** (`object_tile + (i8)desc[+0x06], (i8)desc[+0x07]`), then resolves `trigger[2]` as a **flat** MAN record index (`FUN_8003C8F0` with partition base 0 - partitions 0 / 1 / 2 concatenated).

- The record becomes the object's script (`actor+0x90` / `+0x9E`), its trailing header byte the anim id (`actor+0x5C`), and the flat index the actor's script id (`actor+0x50 = trigger[2]`, `sh t3,0x50(s0)` at `0x8003a8c4`) - so a bound object is a resolvable cross-context target through the `FUN_8003C83C` actor-list walk.
- A record whose first opcode is `0x24` / `0x25` gets its prologue pre-run at bind time (the inline `FUN_801DE840` loop, stopping at a `0x21`, a stalled PC, or a dialog byte). That is how the Vahn's-house door carries its `4C 41` rate seed before anything pokes it.
- The touch box is the **object's**, not the trigger tile's: `FUN_801CFC40` centres it at `object_world + (desc[+0x06]*128 + (i8)desc[+0x0E]*16, desc[+0x07]*128 + (i8)desc[+0x0F]*16)`, half-extent `0x40 + 0x10`. Key tiles are routinely inside a wall (Rim Elm's house-door key tile `(38,25)` is one), so binding the box at the trigger tile makes most doors unreachable.
- Record headers differ per partition, so the flat index must be resolved to its partition before the script offset: P0 `[u8 n][n*2 SJIS name][u8 attr]` (`pc0 = 1 + 2n + 1`), P1 `[u8 N][N*2 locals][4-byte placement header]` (`pc0 = 1 + 2N + 4`), P2 name + three condition blocks (`FUN_8003BDE0`).

Port: `man_field_scripts::object_script_bind_objects` -> `field_channels::spawn_object_channels` + `World::seed_object_channels` (poke-target channels, not autonomously stepped; one per bound object, see [below](#one-context-per-object)); `field_regions::parse_map_objects` -> `man_field_scripts::object_walk_touch_binds` -> `World::install_trigger_walk_touch_with_records` (synthetic walk-touch slots from `World::TRIGGER_WALK_TOUCH_SLOT_BASE`); `man_field_scripts::flat_record_span` for the per-partition header. Contact routes through the same `check_field_walk_touch` dispatch as placement touches.

## One context per object

The sweep spawns an actor for **every** bound object, so two objects whose key tiles name one record are two contexts running one script under one script id. 855 of the disc's 2291 bound objects share a record with an earlier one: `kor` binds 31 objects to record 1, `rikuroa` 46 to record 0, `koin1` four door pieces to record 1.

- A shared id answers the first object. The spawn `FUN_80024C88` appends to the actor list at `*0x8007C354` (`FUN_80020454` links the node at the tail) and `FUN_8003C83C` walks it from the head, so a cross-context op (`A3 <id>`, `B1 <id> 03`, `CC <id> 40`, ...) lands on the first object the sweep spawned with that id, never on its siblings. Placements are seated before the sweep, so a flat index at or past `N0` still answers the placement.
- A retired object leaves the walk. `B1 <id> 03` raises bit `0x8` on that actor; `FUN_8002519C` marks it `0x2000000` on its next walk and unlinks it on the one after, so the next `B1 <id> 03` reaches the record's next object. `rikuroa`'s summit beat (`P2[57]`) is written for this: six `B1 00 03` eight frames apart take six of record 0's props away one at a time.
- Each object keeps its own actor words. Seat and seat height are the object's (handed to the spawn `FUN_80024C88`, the rung read at `0x8003A62C..0x8003A64C`), and so are its angles (`0x8003A780..0x8003A7FC`); a move, turn, tint, scale or park reaches the one actor the op resolved.
- A record past the MAN's count still binds. The sweep sums the three partition counts at `MAN +0x22` and, for an index at or past that, keeps the SCUS default record `0x80073EE8` as the script while still writing the index into `+0x50` (`0x8003A774..0x8003A87C`). The default record is zeros, so the context runs nothing but answers its id: `edbalden` binds five objects to records past its 14.

Port: `spawn_object_channels` keys a record's first object by the record and every later one by `field_channels::object_instance_key` (past `0x1000`, from the object's own tile); `World::executing_object` and the object ramp, glide, tint and prop tables carry that key. A retired object channel leaves `field_vm.channels` and its key stays in `World::hidden_object_records`. Both hosts look a bound placed draw's actor state up by its own cell (`field_env::placed_object_keys`, `field_env::placed_object_key_of`); the record-wide tables (motion-stream model swaps, VDF morph meshes) stay keyed by record. Held against the sweep, in order, on every scene by the `object_spawn` retail-exec differential.
