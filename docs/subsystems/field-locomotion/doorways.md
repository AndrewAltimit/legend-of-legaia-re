# Field locomotion: intra-scene doorways

Part of [field locomotion](../field-locomotion.md): the walk-touch teleport family: move-op forms, the arrival bracket, prop-door rides and the port.

Walking into a town house is **not** a scene change. The scene name buffers (`0x8007050C` / `0x80084548`) are unchanged across the warp: the interior is a sub-area of the *same* 128x128 collision grid, parked in an otherwise unused corner of it, and the door repositions the player.

There are two door mechanisms, and one house can use one of each.

| | Script door | Map door |
|---|---|---|
| Carrier | a `.MAP` object whose key tile resolves a gate-0 kind-1 trigger to a MAN record | a `.MAP` kind-0 trigger record on a plain tile |
| Fires on | touching the **object's** contact box | crossing onto the tile |
| Effect | the record's script teleports the player channel | [timed warp](timed-warp.md) to the record's destination |
| Story-gated | yes - the record is a script with flag branches | no |
| Disc census | 114 `0x23` + 67 `4C 51` + 207 `0x47` player-move ops in trigger-bound MAN records | **2330 records across 73 scenes**, 2319 across 72 inside the `.MAP`'s own `0x12000` footprint (`nilboa2` alone carries 128) |

Map doors are the larger class and are where most house *exits* live. A MAN-only census cannot see them, because there is nothing in the MAN to see; an engine that dispatches only MAN doors lets the player into most interiors and never back out.

## The three player-move op forms

A door record repositions the player by addressing the **player system channel** `0xF8` from another context. Three ops do it:

```text
A3 F8 <xb> <zb>                 ; op 0x23 | 0x80  MOVE_TO      - instant teleport
CC F8 51 <xb> <zb> <depth> <mv> ; op 0x4C nibble-5 sub-1       - teleport + move anim
C7 F8 <xb> <zb> <mode>          ; op 0x47 | 0x80  walk-to-tile - animated glide
```

- The `0xF8` prefix is the whole discriminator between a door and an NPC's self-placement: a plain `0x23` moves the *executing* actor, and the disc carries hundreds of those.
- World coords are `(b & 0x7F) * 0x80 + 0x40` (+`0x40` more when bit 7 is set).
- `0x23` and the `4C 51` form are teleports; `0x47` is an animated walk, used by a landing choreography to step the player away from the door.
- The `4C 51` form's `depth & 0xF` is its own facing index. Otherwise the arrival facing comes from a preceding `B8 F8 <dir> 00` (op `0x38 | 0x80` CAM_CFG, simple path `op1 & 0x7F == 0`), which copies the SCUS compass LUT entry `0x80073F04 + (op0 & 0xF) * 2` into the player's `+0x26`. Retail authors IN records with LUT index 4 (into the room) and OUT records with index 0 (back into the street).

Census tool: `cargo run -p legaia-engine-core --example scan_door_triggers` (no args = every CDNAME scene, with a per-class count).

<a id="the-record-is-a-branch-not-a-constant"></a>

## Conditional door records

A door record is a **script**: the same key tile runs different arms depending on story flags. `town01`'s 主人公の家の中 ("inside the protagonist's house") is three arms deep - a `0x7x` TEST chain over flags `0x226` / `0x227` selecting between a plain teleport and a `0x44` SPAWN_RECORD of the in-house dinner beat. Taking a record's first teleport unconditionally fires the wrong arm for every story-gated door.

The engine resolves the arm at **contact time**, against live flags, by walking the record from its script start with the VM's real branch semantics (`SysFlag.Test` jumps when the flag is **set**; `JmpRel` follows; a revisited PC is the trailing idle park): `man_field_scripts::resolve_walk_touch_event`.

- The first player teleport it reaches is the door's landing.
- A `0x44` SPAWN_RECORD it reaches instead makes the touch spawn that record (`WalkTouchEvent::SpawnRecord`) - a door that leads into a cutscene.
- A walk that reaches the idle park with neither moves nobody; the contact only runs the record. `tower`'s rapid lift (P0[4] / P0[5]) needs this: its first op tests the switch flag `0x1C6`; clear, the arm types "Out of service" and loops; set, it parks the player on tile (0, 0) for the ride (`A3 F8 00 00`) before the arrival `MoveTo`.
- The record's *structural* decode (its first teleport regardless of branch) stands in only when the record cannot be walked at all (`man_field_scripts::resolve_walk_touch_arm` tells the two apart).
- A move the record takes back is not a landing. `chitei2`'s Rapid Transport switches (P0[32..34]) store the player's spot in actor `0x39` (`CC 39 37`), move the player to (44, 47) to watch the car (`A3 F8 2C 2F`), and end with `CC F8 E3 39`, the [`4C E3` position copy](../script-vm-menuctrl.md#4c-e3-position-copy-teleport) run in the player's context. Both decodes skip a player move that such a copy follows.

## The arrival bracket

A lift ride lands the player on the partner lift's platform, and the riding record brackets that arrival: a cross-context `B1 <obj> 00` sets bit 0 of the partner's `+0x10` (the `flags & 3` filter, so it neither blocks nor posts a touch) before the scripted walk-off (`A2 F8 02`), and `B2 <obj> 00` clears it after. `tower` P0[2] brackets P0[3] this way, as does every lift pair of the tower. Without the bracket the first step off the landing re-fires the partner and rides straight back.

A bracketed record also moves the player more than once (onto tile (0, 0) while the car travels; on the rapid lift, through each floor of a camera tour). Its landing is the last player `MoveTo` before the `B1`, so the resolver keeps walking a bracketed record to that point.

Not every ride brackets. `balden`'s elevator cars (P0[7] / P0[14]) run the player to the partner car with `CC F8 51` and walk it out through the partner's door with `A2 F8 01` / `A2 F8 02`, with no `B1` at all; retail's walk-off carries the player off the box before the record lets go.

### Port

A lift or door whose object has a prop in `FieldPropState::bank` (every `tower` lift, `balden`'s cars, `rayman`'s gondola) rides on its own record: contact posts the touch to the prop and the prop runner executes the whole record - the door swing, the walk in, the jump, the partner door, the walk out ([Prop-door rides](#prop-door-rides)). The bracket is then the record's own `B1` / `B2`, landing on the partner prop's `+0x10`, which the touch dispatch and the collision probes read live.

A door with no prop takes the decoded `MoveTo` at contact, so the engine keeps the bracket's effect for it: `World::arm_arrival_bracket` reads the partners off the teleporting record (`man_field_scripts::record_exempted_objects`) into `FieldPropState::arrival_exempt`, together with every other bind whose contact box holds the landing (the unbracketed car's case). The touch dispatch and the prop collision probe skip them, and an entry clears once no probe point of the player reaches its contact box - never while the ride's own record is still running. For a landing the walls seal on every side, `World::sealed_arrival_walk_off` carries the player through the platform to the first open spot past it. Disc-gated: `crates/engine-shell/tests/tower_lift_arrival_disc.rs`.

## Prop-door rides

`tower`'s floor lifts show the whole shape. P0[2] is the lift at `(9, 76)`, paired with P0[3] at `(8, 48)` one floor away; every other pair (P0[6]/[7] to P0[16]/[17]) is the same record with the partner id, the walk tiles and the landing changed. On contact the record runs:

1. its own door open - `2C 07`, `2C 01`, `2B 03` on its own clip word, `31 00` to drop its collision, then the `2C 08` / `2D 08` end-latch spin;
2. the walk in - `C7 F8 <door tile> 02`, parked until the player lands;
3. its own door shut (`2B 07`, `32 00`), the player hidden (`CC F8 40`, scale 0), a fade and a glide;
4. the jump - `A3 F8 x z` beside the partner door;
5. the partner door open - the same words aimed at the partner object, `AC <id> 07`, `AC <id> 01`, `AB <id> 03`, `B1 <id> 00`, `AC <id> 08` / `AD <id> 08`;
6. the walk out, the partner door shut (`B2 <id> 00`).

`FUN_8003C83C` resolves each `<id>` to the actor whose `+0x50` holds it, and a bound object's `+0x50` is its flat record index (`FUN_8003A55C`), so step 5 lands on the partner door. The prop runner (`World::step_prop_interaction`) steps those actor-word ops (`2B`..`2D`, `31`..`33`, `4C 35` / `36` / `41`) on a context seeded from the target prop and writes the words back (`World::cross_context_object_prop`).

Two shortcuts would hide both doors: applying the record's decoded `MoveTo` on the first contact frame puts the player on the far floor before the near door moves, and stepping the partner ops on the record's own context leaves the partner door still and swings the near door a second time, out of view. The walk-touch dispatch takes neither and leaves every object door's record to the runner (an interact-gated object, such as `nilboa` P0[6]'s lever, waits for the confirm press instead).

The same cross-object ops sit in `bylon` / `edbylon`, `chitei2`, `jiji`, `korb3`, `suimon`, `taiku`, `rayman` and `balden` records. Disc-gated: `crates/engine-scene-host/tests/tower_elevator_doors_disc.rs` rides every `tower` lift and asserts the near door opens before the jump and the landing door opens after it.

## Pairing, geometry and landings

- **Pairing convention.** Doorway records pair by their fullwidth SJIS record name: `...ＩＮ` / `...ＯＵＴ` (digit-suffixed when an inn has several exits), 入口 / 出口 for gates, Ａ / Ｂ for elevator endpoints. The ＯＵＴ record is the return trip, a door in its own right bound by its own object. An exit may own several objects (a wide doorway). The naming is a convention, not the mechanism: an exit can also live in **partition 2**, reached through a gate-0 record's SPAWN_RECORD arm.
- **Geometry.** The contact box is the object's ([gate 0](trigger-block.md#kind-1-gate-0-object-binds)), half-extent `0x50`. Each landing is placed clear of the paired door's contact box, so an arrival cannot re-fire the door it came through - the ping-pong is authored out in the data, not guarded in code.
- **Landing records.** The tile a door lands on frequently carries a gate-1 trigger of its own - サウンド内 / サウンド外 ("sound inside / outside") ambience switches, 閉扉 ("closed door"), or a story beat. These spawn as ordinary partition-2 records on arrival.

## Rim Elm

`town01` / `town0b` / `town0c` are three story states that share one partition-0 table and one `.MAP` trigger table. Two complete object-bound doorway pairs - 恋人ＩＮ / 恋人ＯＵＴ (Mei's house) and 木ＩＮ / 木ＯＵＴ (the tree) - plus 主人公の家の中, Vahn's own house, which is the **mixed** case:

- **In** = a script door. The P0 record's arms: flag `0x226` clear -> `A3 F8` teleport to interior tile `(97,10)`; `0x226` set and `0x227` clear -> SPAWN_RECORD the in-house beat (`town01` P2[5], which seats the player with the `4C 51` form and later walks him with `0x47`); both set -> teleport. The door object is recessed: the collision grid walls its contact box on three sides, leaving one walkable channel due north.
- **Out** = a map door. The kind-0 record at interior tile `(97,9)`, one tile back toward the doorway, lands the player at half-tile `(72,46)` = world `(4672, 3008)` = tile `(36,23)`, the doorstep. No story flag gates it.

There is no ＯＵＴ record for Vahn's house in the MAN; a byte-scan of partition 0 for `A3 F8` sees "an ＩＮ with no ＯＵＴ", which is the map door, not a one-way story warp.

## Engine port of the doors

`man_field_scripts::object_walk_touch_binds` joins the `.MAP` object layer to the trigger table and the flat MAN record space. The binds install in `SceneHost::enter_field_scene`, keyed at each object's contact centre with the record index alongside. Every bound object, posed or not, is a prop-bank entry, and `World::check_field_walk_touch` hands its contact to the prop runner, which plays the record from its parked cursor ([Prop-door rides](#prop-door-rides)).

That is retail's whole contact: the touch post `FUN_801D5B5C` raises the actor's `+0x10 |= 0x100` (`0x801D5BB0..0x801D5BBC`) beside the engagement bookkeeping, and that bit is what the dialog SM `FUN_80039B7C` gates the actor's context on.

Nothing is decoded ahead of the run, so a doorway marker plays its own sequence: `town01` P0[32] washes white (`34 01 FF FF FF 30`), waits `4A 30` / `4A 0C`, sets the camera, jumps with `A3 F8 19 1B`, re-centres, and fades back in under the time-of-day tint its `71 46` / `72 2E` tests pick; a story-gated door reaches its own `44` spawn.

The interior sits at its own elevation on the shared grid; the field host's player arm resamples the floor at the landing. Map doors run through the tile-crossing dispatch: `Scene::field_intra_scene_teleports` caches the kind-0 tables at scene load.

Disc-gated: `crates/engine-scene-host/tests/rim_elm_door_roundtrip_disc.rs` (both members of each script-door pair install with their decoded target and facing in all three Rim Elm scenes, the pairs are reciprocal and cannot re-fire, and the locomotion walks each doorway in and back out); `vahn_house_roundtrip_disc.rs` (pad-walk in through the script door and out through the map door, no story flags); `walk_on_trigger_dispatch_disc.rs`.

The disc-wide audit is `crates/engine-shell/tests/door_return_audit_disc.rs`. It enumerates both door classes in every town and field scene (a map door only on a tile whose cell carries the `0x600` trigger bits), pairs a door with the door its landing faces when that one leads back to the first door's doorstep, and walks each pair in and back out on the straight pad line, once under the 8-way decode and once under the free-angle stick.

A leg that reaches the door's contact with no carry and no record is a miss and fails. A leg that stops short is listed with what held it: a door prop that stays shut on a new game's flags, a confirm-gated one, a record holding the pad, or a ledge hop, whose flight crosses the tile under the movement lock and so [spends the crossing](trigger-block.md#a-crossing-made-under-the-movement-lock-is-consumed). `LEGAIA_DIAG_DOOR_AUDIT_SCENE` narrows it to named scenes and `LEGAIA_DIAG_DOOR_AUDIT_MAP=x,z` prints the wall sub-cells, door centres and landings round a spot.
