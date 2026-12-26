# World map: placements and scene destinations

Part of [the world map subsystem](../world-map.md): the records that place actors on a map, how
their kind and destinations are read from their scripts, the trip between Rim Elm, the overworld
and the first cave, and the story flags of chapter 1.

<a id="entity--actor-placement-table"></a>

## Actor placement records

A scene's on-map entities come from its **MAN partition-1 actor-placement records**.
`FUN_8003A1E4` decodes them, called by the scene-init routine `FUN_8003AEB0` over records `1..N1`;
record `0` is the scene-entry controller, the [system script](../field-locomotion.md). The port is
[`ManFile::actor_placements`](../../../crates/scene-formats/src/man_section.rs) /
[`Scene::field_actor_placements`](../../../crates/engine-scene/src/scene.rs). Each record is:

```
[u8 local_count N][N x 2 bytes locals][u8 model][u8 anim_id][u8 tile_x][u8 tile_z][field-VM script...]
```

- **model** `< 0xF0` indexes the kingdom-TMD pool from `DAT_8007B6F8`;
  `>= 0xF0` selects a special model from `_DAT_8007B824` (the lead-actor /
  party slot) and sets the actor's `0x1000000` flag.
- **anim_id** (installed into actor `+0x5C`) is the clip: scene-bundle ANM
  record index + 1, `0` = none
  ([placement-header resolution](../script-vm/man-format.md#placement-header-model--animation-resolution)).
- **tile_x / tile_z**: bits 0-6 are the 128-unit tile column / row; bit 7
  shifts the spawn a half-tile. World position is
  `(b & 0x7F) * 128 + (bit7 ? 128 : 64)`.
- The **script** starts at `record + 1 + 2N + 4` with the record base as its buffer; the actor's
  encounter record (`+0x94`) is initialised to `-1` and set later by that script.

`town01` places 52 actors, and `map01` / `map02` / `map03` place 8 / 7 / 19. Several of the latter
are parked at tile `(127, 127)`, preloaded models the script repositions.

<a id="classifying-the-entity-kind-from-its-script"></a>

### Entity kinds

Retail has no "entity kind" field; what a placed actor does depends on its script.
[`classify_placements`](../../../crates/engine-field/src/man_field_scripts.rs) linearly
disassembles each placement's interaction script and derives a kind from its opcodes:

- a **genuine warp** (the *base* `0x3E` with `op0` in `100..=106`) -> a
  **minigame door** carrying the mode-24 `sub_id = op0 - 100`. The sub-id
  selects a code overlay (PROT `0x4d + sub_id`), not a scene
  ([`asset-loader.md`](../asset-loader.md#warp-opcode--minigame-door-warp-flow-sub_id));
- an inline `0x1F`-lead dialog-text block or a scripted-battle install
  (`0x3E` with `op0 < 100`) and no warp -> an **NPC**;
- none of those -> **Plain** (a moving / model-only actor, e.g. the lead-actor
  slot).

The walk is an over-approximating linear disassembly, so it can lose synchronisation inside
embedded message / SJIS text and read a `0x3E` whose next byte is `>= 100`. Every such false hit
on the disc carries the `0x80` cross-context prefix and an out-of-range `op0` (175 / 179 / 200),
so the gate `!extended && op0 in 100..=106`
([`classify_placement`](../../../crates/engine-field/src/man_field_scripts.rs)) rejects it.
Examples are `geremi` (a talk NPC, `op0 = 200`) and `other7` (`op0 = 175 / 179`).

`town01` classifies 14 NPCs / 38 plain. Across the disc **12** genuine door placements exist:

| Scene | Placement | Sub-id |
|---|---|---|
| `koin1` | `P1[9]` / `P1[51..53]` / `P1[54..56]` | 5 / 4 / 3 |
| `koin3` | `P1[16]` | 6 |
| `balden` and `balden2` | `P1[24]` | 3 |
| `map02` / `map03` (one fishing signboard each) | `P1[7]` / `P1[19]` | 0 |

Pins: `world_map_portal_classification_disc.rs` (id range), `placement_interact_disc.rs` (per-door
interaction records).

`SceneHost::enter_world_map_scene` seeds these through
`World::install_world_map_entities_at`: each door / NPC placement installs a
matching [`WorldMapEntityConfig`](../../../crates/engine-core/src/world.rs) with
its spawn position; Plain placements are skipped.

### Scene destinations

The overworld enters towns through `0x3F` named scene-change ops; no partition-1 NPC does it. The
op carries the destination scene **name** inline (`[0x3F][i16 index][u8
name_len][name][entry_x][entry_z][dir]`) and passes it to the scene-change packet `FUN_8001FD44`,
so destinations can be read from the disc bytes.

[`man_field_scripts::scene_destinations`](../../../crates/engine-field/src/man_field_scripts.rs)
walks the partition-1 records, decodes the `0x3F` ops, and keeps each whose inline name is a clean
CDNAME label, which rejects false hits from text. On `map01` it recovers `town01`, `town0b`,
`town0c`, `dolk`, `dolk2`, `rikuroa`, `cave01`, `vell`, `vozz`, `suimon`, `keikoku`, `jou`. Pin:
`scene_destinations_disc.rs`. The partition-1 scan misses doors carried only by `P2` records
(`jouinb`'s `jouina` return door); the `P2` walker and the portal-site join see them.

### Port of scene changes

`SceneHost` caches the table on every scene load (`load_scene` -> `refresh_scene_destinations`)
and exposes `SceneHost::scene_destinations()` plus a `SceneDestinationResolver`
(`SceneHost::destination_resolver()`). The `0x3F` op's `i16 index` is a story / entry id in its
own space (observed past `u8` range, e.g. `630`), so the resolver keys on `i16`. It is separate
from the `u8`-keyed [`MapIdResolver`](../../../crates/engine-scene/src/scene/resolvers.rs), which
serves the `0x3E` door-warp's selectors `0..=6`.

The field-VM executor runs `0x3F` as a live named scene change. It decodes the name and calls
`host.scene_transition_named`, and `SceneHost::tick` drains
`World::pending_named_scene_transition` to load the scene (world map or field, by
`is_world_map_scene`), ahead of the `0x3E` map-id path.

<a id="the-drake-round-trip-rim-elm---map01---cave01"></a>

## Rim Elm, the overworld and the first cave

The two directions of a trip use **different mechanisms**. Field to overworld is the walk-on tile
trigger -> `P2` record -> `0x3F` path (`SceneHost::dispatch_walk_on_trigger`); overworld to field
is the entity SM's `OverworldPortal`. `engine-scene-host/tests/scene_round_trip_disc.rs` asserts
every row below end to end.

| From | Trigger tile(s) | P2 record | To | Arrival tile | `dir` |
|---|---|---|---|---|---|
| `town01` / `town0b` / `town0c` | (24..26, 46) | `P2[0]` | `map01` | (96, 25) | 4 |
| `map01` | (96, 24) | `P2[0]` | `town0c` | (25, 45) | 0 |
| `map01` | (37, 110) | `P2[5]` | `cave01` | (93, 97) | 4 |
| `cave01` | (93..94, 96) | `P2[1]` | `map01` | (37, 109) | 0 |

Each arrival tile is authored one tile clear of the reciprocal trigger, so a return never fires
the entrance again at once.

`world = tile * 128 + 0x40` is exact for `0x3F` entry bytes: in the `door_warp_town01_to_map01`
capture the retail player is at world `(3264, 5824)` in `town0c`, which is
`seat_player_at_tile(25, 45)`.

The field walk uses world axes (`decode_field_direction`), and the overworld walk is
camera-relative. From the arrival tile, the player reaches the overworld entrance at
`(96, 24)` by holding Right.

### Rim Elm's south gate

The south gate is closed on a fresh New Game by walls written into the collision grid,
and a story flag opens it. The record with the **collision delta** (the script ops that
repaint the grid) differs per Rim Elm variant. `town0c` has the sequence twice: in its
entry script `P1[0]` and in `P0[20]`, the gate object's own record (bound by the `.MAP`
gate-0 kind-1 trigger at tile `(23, 43)`, run by the scene-init bind prologue
`FUN_8003A55C`). **`town01` has it only in `P0[20]`**, so a port has to apply nibble-7
deltas from object records too.

The record first clears the approach band (three `0x4C` nibble-7 sub-0 paints), then branches on
system flags `327` and `321`:

| `327` | `321` | Effect |
|---|---|---|
| clear | any | Both branches are skipped and the base map's wall remains. |
| set | clear | Blocks the band again (`sub-1` `x=23..29 z=44..45` and similar paints). |
| set | set | Opens the gate: `sub-1 x=26..27 z=45..46`, `sub-0 x=24..25 z=45..46` (the opening), `sub-1 x=21..22 z=45..45` (the side wall). |

Only the last branch clears grid row 47 cols 24-25, the cells that block the walk. The
resulting grid is byte-identical to the retail live grid in the
`door_warp_town01_to_map01` capture's `*(_DAT_1F8003EC) + 0x4000` region. The paints
disassemble correctly only with the nibble-7 per-sub widths
([`script-vm.md`](../script-vm.md)).

<a id="chapter-1-story-flag-writers"></a>

## Chapter-1 story flags

Two sweeps find every script that writes a story flag. `man-scripts --system-flag-census` walks
the field-VM ops `0x50/0x60/0x70` across every carrier per scene (bundle plus the streaming
variant MANs). The second motion VM `FUN_80038158` writes the same bank (op `7` sets, op `8`
clears, flag = `operand[1] | operand[2] << 8`; carrier = MAN tail-section 1,
[`motion-vm.md`](../motion-vm.md)), and `--motion-flag-census` sweeps it. A flag in neither census
would have to be set by a direct call to the SET helper `FUN_8003CE08` from overlay code.

- **`549` (`0x225`)** marks the `town01` opening as played. `town01` `P2[3]` sets it
  itself, with a `52 25` at body `+0x3`. The same record is gated on that flag by its C1
  condition, so it runs once. No motion-VM op-7 site sets the flag. See
  [re-settled-threads.md](../../reference/re-settled-threads.md).
- **`0x142`** marks the Caruban fight and switches `dolk` to `dolk2`. A plain field-VM
  `51 42` in the rikuroa streaming-carrier MAN (extraction 157), record `P2[50]` (C1 =
  `0x142` itself), sets it, and dolk2's carrier `P1[0]` sets it again on entry. Rikuroa
  `P1[10..12]`, dolk2 `P1[1]` and dolk `P1[26]` also contain the op, as entries of a
  developer flag menu
  ([script-vm.md](../script-vm/flag-bank.md#shipped-scene-scripts-carry-developer-flag-setting-menus)).
  A capture caught the write live (`ra 0x801E3598`, the dispatcher's `0x5x` SET
  handler).

  In the engine the records run as on retail. Approaching the rikuroa boss-stager placement
  `P1[3]` runs the record (`World::install_boss_stagers_from_man` / `run_boss_stager_record`; park
  gate = `0x142`), whose `52 89` sets the transient marker `0x289` and whose `3E FF 11` enters the
  fight. The post-battle field return runs `P1[0]` again, whose `72 89` test arm spawns `P2[50]`,
  which sets `0x142` (and `62 89` clears the marker). Oracle:
  `engine-scene-host/tests/organic_beat_records_disc.rs`.
- **`0x482`** (Drake mist walls): **nothing sets it.** No script carries a clean set. The apparent
  `54 82` / `64 82` sites are text bytes, full-width SJIS digits and an `EXIT` label table,
  flagged by the census decode-coherence check in `man_variant_carrier_census_disc.rs`. A byte
  write-watch across the whole post-Zeto sequence sees it never change
  ([re-settled-threads.md](../../reference/re-settled-threads/field/story-flags.md#spine-flag-0x482-drake-mist-wall-writer)).
  The `map01` `P2[34..36]` C1 block therefore never takes effect, and the engine leaves the gate
  as authored.
