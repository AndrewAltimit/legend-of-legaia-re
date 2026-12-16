# World map: case notes

Part of [the world map subsystem](../world-map.md): what single records, places and recordings
show about the rules on the topic pages. The [chapter-1 hub](hub-sweep.md) has a page of its own.
The site's [case-notes page](../../../site/_content/subsystems/world-map-case-notes.html)
describes some of the same cases for a general reader.

## Entrances and signs

### Fishing signboards

The fishing signboards are talk-to records that end in a minigame warp, and they are drawn as
placed actors beside their pools while the actor cull `FUN_801D79E8` keeps `+0x10` bit 1 down, as
the carts and the floating castle are. The rule is in [talking with the action
button](entity-tick.md#talk-to-the-action-button). `map03` `P1[19]`, from its interaction cursor:

| Step | Ops | Effect |
|---|---|---|
| Frozen lake | `73 78 ..` | System flag `0x378` clear: a two-line refusal, then the talk ends. Set: on to the tackle checks. |
| Rod | `4C DC A0..A2` | Party holds no rod `0xA0..0xA2` (bag or equipment): a refusal. |
| Lure | `4C DC 9D..9F` | No lure `0x9D..0x9F`: a refusal. |
| Prompt | `1F ..`, `2A` | The fishing-spot line and a two-row picker. The second row ends the talk. |
| Fade | `34 01 FF FF FF 28`, `4A 30` | A white screen fade, then a 48-frame wait. |
| Warp | `3E 64` | Mode-24 door warp, `sub_id 0` (fishing). |

`map02` `P1[7]` is the same record without the frozen-lake gate. Each refusal ends on a jump back
to the interaction entry, so the next press asks again. Pins:
`world_map_fishing_signboard_runs_its_record_into_fishing` and
`world_map_fishing_signboard_refuses_frozen_lake_and_no_rod`
(`crates/engine-session/tests/world_map_live.rs`).

### Bio Castle door

Once story flag `0x3BA` is up, `map01` rebuilds Rim Elm's site as the fused castle. `town0d`
`P2[31]` raises the flag before `MV4.STR`, whose hand-off enters `jou`. Four disc records do the
work:

| Record | Effect with `0x3BA` set |
|---|---|
| `P1[0]` `0x00A2..0x00C1` | Four `4C 7x` paints: tiles `(94..98, 25)`, `(95..97, 24..27)`, `(97, 23)` walled, `(96, 27)` cleared |
| `P0[8]` (key tile `(96, 21)`) | `23 60 19` moves Rim Elm's landmark to tile `(96, 25)`; `4C 50 1E` swaps it to the castle |
| `P2[0]` (trigger `(96, 24)`) | The Rim Elm gate to `town0c` parks shut |
| `P2[37]` (trigger `(95, 23)`) | Raises flag `2` and changes to `jou`; with the flag clear it parks |

With the flag clear, `P1[0]` paints Rim Elm's gate instead (`0x00C4..0x00DF`, a block over
`(95..97, 23..24)` with quarter cells cleared).

The paint arm is `FUN_801DE840` case 7 (`0x801E1C64..0x801E1E9C`): rows run `[z0 + 1, z1 + 2)` and
columns `[x0, x1 + 1)`, which the biased wall read (`FUN_801D56C4`, row `(z >> 7) + 1`) brings
back onto the operand tiles - see `ghidra/scripts/funcs/overlay_cutscene_dialogue_801de840.txt`.

**Approach.** The door opens only from the west. The door tile is the castle's north-west corner:
the cliffs of row 22 close its north, the painted body its south and east, and `(96, 23)` beside
it is a pocket. Every way back onto the map puts the party on `(94, 23)`, the tile west of the
door: the `jou` exit (`P2[6]`), the Door of Light's region triple in every `jou*` room, and the
Door of Wind's Rim Elm row, which `jou` moves from record 0 (`(96, 25)`, flag `0x20`) to record 1
(`(94, 23)`, flag `0x33`) by clearing the one flag and raising the other.

**Measurement.** Retail and the port end these walks at the same places. A PCSX-Redux run of
[`autorun_bio_castle_entrance.lua`](../../../scripts/pcsx-redux/autorun_bio_castle_entrance.lua)
leaves `jouind_field_card_boot` by tile pokes onto `map01`, dumps the live grid (identical to the
port's over tiles `x 86..104`, `z 15..31`), then pad-walks from poked seats:

| Seat | Pad | Retail and port |
|---|---|---|
| `(90, 23)` | Right | Enter `jou` |
| `(91, 27)` | Down+Right | Enter `jou` |
| `(99, 23)` | Left | Rest at `(12590, 3008)` |
| `(99, 24)` | Left | Rest at `(12590, 3136)` |
| `(98, 27)` | Down+Left | Rest at `(12590, 3374)` |
| `(93, 28)` | Down+Right | Rest at `(12114, 3374)` |
| `(95, 28)` | Down | Wall-slides round the west side to tile `(93, 23)` |

Down is world `-Z` under the fixed overworld camera. The positions hold with the leading-edge wall
probes both play hosts run; under the candidate-centre test the east walk stops `44` units deeper.

**Approach cue in the port.** A party arriving from the south or the east meets a wall with no
visible way round to the door. The enhancement `WorldToggles::bio_castle_approach` (on by default,
off under `--retail` / `--no-bio-castle-approach`) lets a press into the castle cross the door:
`World::bio_castle_approach_cue`, run from the overworld auto-engage, engages the door's `P2[37]`
portal when a leading-edge wall probe of the held direction falls on a wall sub-cell of one of the
painted body tiles, from outside them. The grid is only read, so the castle stays solid, and the
crossing, its flag writes and the `(0x17, 0x16)` arrival in `jou` are the door's. With the cue on,
the Down walk from `(95, 28)` and the Left walk from `(99, 23)` enter; with it off, the seven
walks above end where retail's do. Pin: `crates/engine-session/tests/bio_castle_entrance_disc.rs`.

## Recorded movement

### Flight over Rim Elm

Retail's aerial view of Rim Elm is three camera ops in `map01`'s opening record `P2[38]`. The
first snaps to the high aerial shot (pitch `735`, H `368`, eye trio `(-1268, -3756, 18784)`, focus
`(12162, ?, 3510)`). A `45 0B .. apply 900` op then descends to pitch `355` / eye trio
`(412, -2336, 12384)` in mode 2, a quadratic ease-out on every component. A per-frame RAM capture
of the live camera globals confirms it. Pin: `engine-scene-host/tests/map01_flyin_camera.rs`. The
rule is in [cutscene camera](walking.md#cutscene-camera).
