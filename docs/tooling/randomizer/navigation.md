# Randomizer: navigation

Part of [the randomizer / disc patcher](../randomizer.md): scene doors, house doors, map doors and location names.

## Doors (scene transitions)

`--doors shuffle|random` changes where the exits between scenes lead. The retail disc has
445 such exits in 86 scenes, and 221 of them, in 55 scenes, are shuffled. The overworld scenes
(`map01`/`map02`/`map03`) are the hubs.

A scene leads to another through the field-VM `0x3F` named-scene-change op, which holds its
destination inline: `[i16 index] [u8 name_len][name][entry_x][entry_z][dir]`. These ops are
partition-2 MAN records, addressed at runtime through the partition-2 record-offset table: the
controller sets the VM bytecode base to `man_base + data_region + partition2[slot]` and runs the
record ([MAN relocation](../../formats/man-relocation.md), confirmed by a dispatch trace on the
emulator).

### Which doors are shuffled

Some `0x3F` ops are not doors that the player walks through, and those keep their destination
(`door::DoorSiteClass`; `legaia-patcher doors` prints each site's class):

- **No walk trigger.** A real door's record is started by a `.MAP` kind-1 gate-1 tile trigger
  (`[tile_x, tile_z, record, gate]`, retail `FUN_801D1EC4` → `FUN_8003BDE0`), looked up in the
  primary trigger block (`+0x10000`) and in the `+0x12000` fallback window (the first sectors of
  the next PROT entry; retail scans both). A site whose record no such trigger references is
  started by a script: an event warp, or the Retock wall gates' scripted passages. Shuffling one
  would send a cutscene to a random place, and would give some door the cutscene's destination, so
  walking through it would start the cutscene again.
- **An overworld endpoint.** A site whose home scene or destination is an overworld hub stays as
  it is, in both directions. Most of the hubs' own records are story and arrival scripts. The
  Drake hub's Genesis-Tree-revival return to Rim Elm, for example (`dest town0b`, entry
  `(0x7f,0x7f)`, "keep position"), runs on arrival at the world map; shuffled, it would send the
  player to one arbitrary town on every arrival.
- **Outside partition 2.** The few `0x3F` ops in P0/P1 are always part of a script.

Excluded records stay byte-identical (checked per seed and per coupling by
`door_exclusions_real`), and the report and manifest give the `excluded_script` /
`excluded_world_map` counts.

The destination moves as one unit (scene, entry tile and facing), so a door always leads to a
valid position. Its name has a variable length, so `apply::randomize_doors` is the only randomizer
that resizes an asset: it rewrites the op through the relocation engine, recompresses the MAN and
rewrites the descriptor's decompressed-size word.

### Coupling

`--door-coupling` sets whether a door leads back:

- **`coupled`** (default) pairs doors in both directions. For a pair `A` and `B`, `A` leads to
  where `B` is reached from and the reverse, so turning around returns the player to where they
  came from. Only connections with equal door counts in each direction and destination names of
  the same length are paired, so the decompressed MAN size does not change and no scene can
  overflow, including the hubs. A door without such a partner (a dead end, a one-way story warp,
  or a connection with unequal directions) keeps its original destination and is reported as
  `unpaired`. `door_patch_real` checks over the whole graph that no new one-way connection
  appears.
- **`decoupled`** reassigns every door independently. `shuffle` permutes the existing destinations
  and `random` draws from the global pool. Going back through the destination's own doors may not
  return the player. Any door can take a destination of any name length.

In `decoupled` mode, a scene whose rebuilt MAN does not fit its space on the disc is skipped,
keeps its original doors and is reported. This affects `kor`, `kor3` and `kor4`, with forty shuffled
doors each, and on some seeds a few small scenes. In `coupled` mode, if a recompressed MAN did not fit, every connection
in the same cycle would be reverted together, in both the new and the original pairing.

## House doors (intra-town)

`--house-doors shuffle` changes which interior a house door leads to, within the same town.
Entering a house does not change scene. The field VM runs a `MOVE_TO` that moves the player to an
interior tile of the same scene; the writer is `FUN_801de840` `case 0x23`, found with
`probe.step.find_writer` ([pcsx-redux-automation.md](../pcsx-redux-automation.md)). Towns whose
interiors are separate scenes, such as `retock` → `retockin`, use `0x3F` scene-change doors and
belong to the [door randomizer](#doors-scene-transitions). The option has no `random` mode,
because a random tile could be off the map. It also runs the [map-door
pass](#map-doors-map-kind-0-intra-scene-teleports), since most house exits are of that kind.

A door warp is recognised by its structure:

- **Op.** The plain `0x23 xb zb` moves the actor that executes it, and NPC, prop and cutscene
  scripts use it to position things. A door uses the cross-context form `0xA3 0xF8 xb zb`: opcode
  `0x23 | 0x80` sent to the system/player script channel `0xF8`, which moves the player to the
  tile (`tile = byte & 0x7F`).
- **Record.** The ops are in the scene MAN's partition-0 interaction records, whose header is
  `[u8 n][n*2 SJIS name][u8 attr]` (partition 1's is `[n][n*2][4-byte header]`).
- **Name.** The SJIS name marks the pair: fullwidth `ＩＮ`/`ＯＵＴ`, sometimes with a digit (the Ratayu
  inn has one `ＩＮ` and three numbered `ＯＵＴ`s), the kanji 入口/出口 for entrance and exit (the Sol city
  gates), or a trailing `Ａ`/`Ｂ` (the tower elevators).

The entry to Mei's house in `town01`, confirmed at runtime, is `0xA3 0xF8 0x61 0x36` (interior
tile `(97, 54)`) in a record named `…ＩＮ`.

`legaia_patcher::house_door::SceneHouseDoors` lists these warps (the walk skips inline `0x1F`
dialogue, like the chest walk). The shuffle works per scene and per class: `ＩＮ` targets (interior
tiles) are exchanged among the scene's entry warps and `ＯＵＴ` targets (exterior doorsteps) among
its exit warps. Every target is a tile that the scene's doors already use, every exit still leads
outside, so interiors cannot form a closed loop, and plain `MOVE_TO`s are not changed. Each edit
swaps a 2-byte operand and recompresses the MAN in place. The retail disc has 56 classified warps
(27 entries and 29 exits) in 12 scenes. A few partition-0 story warps without a class, such as the
`town01` intro's "inside the house" move, are detected and left alone.

A door record is shuffled only if it has a single player warp with a real target. A door-named
record with several is a scripted ride. The tower's elevator-2 pair (`エレ２Ａ`/ `エレ２Ｂ`) is an
elevator with several stops: its records branch between floor tiles and place `(0, 0)` sync moves
between `WaitFrames` ops, so exchanging those targets would break the ride and could put the
player at the map corner. These warps are counted as `unclassified` in the audit. The scene's
seven single-warp elevator pairs stay in the pool.

The read-only `house-doors` command lists the warps per scene. Three tests cover the feature:

| Test | What it checks |
|---|---|
| `house_door_classifier_real` (disc) | the per-scene ＩＮ/ＯＵＴ census, the `0xA3 0xF8` signature of every site, and the captured Mei's-house entry |
| `house_door_patch_real` (disc) | per-scene, per-class target multisets off a patched image, EDC/ECC validity, the same result per seed |
| `house_door_randomizer_runtime_e2e` (engine) | the patched op, run through the real field VM, puts the player on the patched tile (the baseline is the captured Mei's-house position) |

## Map doors (`.MAP` kind-0 intra-scene teleports)

Most house exits are a third kind of door, stored in map data and not in a script. The per-scene
`.MAP` file's trigger block (`+0x10000`) has a kind-0 sub-table of
`[tile_x][tile_z][dest_x][dest_z]` records, and stepping onto the trigger tile moves the player
directly. Vahn's house in Rim Elm, for example, is entered through a script door and left through
the kind-0 record at the tile just inside the doorway.

This is the largest group of doors on the disc: 2319 records inside the `.MAP` files' own
`0x12000` footprints, in 72 scenes (`nilboa2` alone has 128). Destinations are in half-tiles:
`world = (dest_x*64 + 64, (dest_z+1)*64)`. The retail code is `FUN_801D1EC4` at `0x801d21c0` →
`FUN_801D5630`; the engine's is `SceneHost::dispatch_intra_scene_teleport` over
`legaia_engine_field::field_regions::IntraSceneTeleport`.

`--house-doors shuffle` also shuffles these (`legaia_patcher::map_door`, applied by
`apply::randomize_map_doors` inside `randomize_house_doors`, in the browser as well). A `.MAP` is
not compressed, so each edit writes 2 bytes in place. The trigger tiles do not move.

The records have no ＩＮ/ＯＵＴ name, so the pass checks that the player can still reach everything:

1. The walkable surface is the object grid's authored floor (`+0x8000`) minus the collision grid's
   wall bits (`+0x4000`), the same two samplers that the engine's spawn resolver uses. It is
   divided into 4-connected components.
2. Each record is a directed edge from the component that its trigger tile touches to the
   component that its destination is in.
3. The pass permutes the scene's destinations and accepts the result only if everything reachable
   in retail stays reachable and no new one-way trap leads out of the largest component. It
   retries a bounded number of times, deterministically, and leaves the scene as it was if no
   permutation passes.

Records with an endpoint that cannot be placed on the base grid stay as they are, because
story-gated collision opens some areas only at runtime. So do records past the `.MAP`'s own
footprint, since the `+0x12000` fallback window is the next PROT entry's sectors. The set of
destinations does not change, so the player always lands on a retail landing spot.

The manifest lists each changed teleport as
`map_door = "scene#entry tile (x,z): dest (a,b) -> (c,d)"`. The read-only `map-doors` command
lists the records with their component class. `map_door_patch_real` (disc-gated) checks the
destination multisets, reachability derived again from the patched bytes, EDC/ECC validity and
determinism. `map_door_randomizer_runtime_e2e` drives the patched bytes through the engine's
kind-0 dispatch and checks where the player lands (the baseline is the runtime-confirmed doorstep
of Vahn's house).

## Location names

`--rename-location TARGET=NAME` renames a place everywhere the game shows it. A place name is
shown in three places, and each reads its own copy off the disc. The layouts and consumers are on
[`place-names.md`](../../formats/place-names.md):

| Site | Display | Carrier |
|---|---|---|
| 1 | quick-travel / Door-of-Wind destination list | `SCUS_942.54` `0x80073B18`, 16 fixed `0x20`-byte cells |
| 2 | the label drawn over the world map at the place's map position | the 29-record location table trailing every kingdom MAN |
| 3 | the banner on entering the scene (and the save-screen location row) | that scene MAN's section-2 display name |

`TARGET` is a landmark cell index or the place's current name. The 14 places with a world-map
label but no quick-travel cell (Hunter's Spring, Snowdrift Cave, Sol Tower, Mt. Letona, ...) can
only be addressed by name. Matching is exact: renaming `Conkram` leaves `Conkram (Past)` alone,
and renaming the `Sol` cell does not change the `Sol Tower` scenes. `legaia-patcher locations`
lists all three sites. In the browser patcher the editor lists every target with its current name,
and the raw list under Manual value edits takes one `target=name` per line.

Names are ASCII and at most 23 characters, the limit of site 2's 24-byte name field minus its NUL.
Sites 1 and 2 are same-size overwrites. Site 3 is not padded (`strlen + 1`), so a longer name
resizes the section, re-packs that scene's MAN and rewrites its descriptor size word. Run the
option after a language pack, whose dialog edits are keyed by byte offsets into the same buffers;
this is also where the door randomizer runs.

The `location_name_real` and `place_names_real` disc oracles check that the SCUS names decode at
their coordinates (idx 3/4 are the element caves at `0x64378`/`0x64398`), that the three kingdom
MANs hold one identical 29-record table, and that `town01`'s section 2 is `"Rim Elm"` at
`strlen + 1` bytes. A two-place rename changes 1 landmark cell, 6 world-map records and 20 banners
in 23 bundles and nothing else, keeps every sector EDC/ECC-valid and changes nothing when
re-applied. A name that is too long, not ASCII or out of range is refused without a write. The
banner and world-map halves are also verified at runtime on a patched disc under PCSX-Redux
(`autorun_location_banner_source.lua`): the entry banner draws the new name, and the live table
that the label pass reads holds it too.
