# Randomizer: navigation

Part of [the randomizer / disc patcher](../randomizer.md): scene doors, house doors, map doors and location names.

## Doors (scene transitions)

A field scene reaches another scene through the field-VM **`0x3F`
named-scene-change op**, which carries its destination inline: `[i16 index]
[u8 name_len][name][entry_x][entry_z][dir]`. These ops are **partition-2 MAN
records**, addressed at runtime through the partition-2 record-offset table (the
controller sets the VM bytecode base to `man_base + data_region +
partition2[slot]` and runs the record - pinned by a PCSX-Redux dispatch trace;
see [MAN relocation](../../formats/man-relocation.md)). On the retail disc there are
160 doors across 48 scenes; the overworld scenes (`map01`/`map02`/`map03`) are
the hubs.

**Not every `0x3F` site is a walk-through door**, so the shuffle pool is gated
(`door::DoorSiteClass`; `legaia-patcher doors` prints each site's class):

- **Walk-trigger evidence.** A genuine door's partition-2 record is spawned by
  a `.MAP` **kind-1 gate-1** tile trigger (`[tile_x, tile_z, record, gate]`,
  retail `FUN_801D1EC4` → `FUN_8003BDE0`), looked up in the primary trigger
  block (`+0x10000`) and the `+0x12000` fallback window (the sibling PROT
  entry's first sectors - retail scans both). A site whose carrying record no
  gate-1 trigger references is **script/cutscene-invoked** (event warps, the
  Retock wall gates' scripted passages) and stays vanilla: shuffling one hands
  a cutscene a random destination *and* gives a random door the cutscene's
  descriptor - walking through that door re-enters the cutscene.
- **World-map endpoints.** Any site whose home scene *or* destination is a
  kingdom-overworld hub stays vanilla, in both directions of every
  town↔overworld connection. The hubs' own records are dominated by
  story/arrival scripts - e.g. the Drake hub's Genesis-Tree-revival return to
  Rim Elm (`dest town0b`, entry `(0x7f,0x7f)` "keep position"), which runs at
  world-map arrival under story state; shuffled, it replays on every overworld
  arrival and warps the player to one arbitrary town.
- Non-partition-2 sites (the handful of P0/P1 `0x3F` ops) are script
  choreography by construction and stay vanilla.

Excluded records come through byte-identical (asserted per seed and per
coupling by `door_exclusions_real`); the report + manifest carry the
`excluded_script` / `excluded_world_map` counts.

Because the destination name is variable length, `apply::randomize_doors` is the
only randomizer that **resizes** an asset: it rewrites the `0x3F` op through the
relocation engine, recompresses the MAN, and rewrites the descriptor's
decompressed-size word. The whole destination descriptor (scene + entry tile +
facing) moves as one unit, so a re-pointed door always lands you somewhere valid.

`--door-coupling` picks the connectivity:

- **`coupled` (bidirectional, default)** re-pairs doors into two-way connections
  via a random involution over the sites - for matched doors `A` and `B`, `A` is
  sent to where `B` is reached from and vice versa, so walking through a door and
  turning around returns you the way you came. To guarantee that this never
  half-applies, coupled mode restricts itself to **length-preserving** swaps: it
  re-pairs only *balanced* connections (equal door counts in each direction)
  whose destination names match in length, so the decompressed MAN size is
  unchanged and **no scene - including the un-growable overworld hubs - can
  overflow**. The result introduces zero new one-way edges (a whole-graph
  symmetry invariant, asserted by `door_patch_real`). Doors with no
  length-compatible reverse partner (dead-end / one-way story warps, or doors
  orphaned by an unequal-direction connection) are left at their original
  destination - never given a one-way reassignment - and reported as `unpaired`.
- **`decoupled` (one-way)** reassigns every door's destination independently
  (`shuffle` permutes the existing destinations, `random` draws from the global
  pool), so going back through the destination's own doors is not guaranteed to
  return you. This is the variable-length path: a destination of any name length
  can land in any door.

In **decoupled** mode a scene whose rebuilt MAN can't grow within its on-disc
footprint (the big overworld hubs, whose next asset sits flush after the MAN) is
**skipped** - it keeps its original doors - and reported, rather than relocating
the whole bundle. (Coupled mode is same-size, so this doesn't arise; should a
recompress ever overflow anyway, the revert is a transitive closure over both
the new and original pairings, so a whole connection cycle reverts together
rather than half-applying.)

## House doors (intra-town)

Entering a house/interior within a town is **not** a scene change - it's an
**intra-scene reposition**: the field VM runs a `MOVE_TO` that teleports the
player to an interior sub-area tile in the *same* scene (pinned at the
instruction level by `probe.step.find_writer`; the writer is `FUN_801de840`
`case 0x23` - see [pcsx-redux-automation.md](../pcsx-redux-automation.md)).

**The door warp has a clean structural signature.** A house-door reposition is
not a plain `0x23 xb zb` (that form moves the *executing actor* - it's how NPC
/ prop / cutscene scripts position things). It is the **cross-context form
`0xA3 0xF8 xb zb`**: opcode `0x23 | 0x80` dispatched into the system/player
script channel `0xF8`, i.e. "make the *player* MOVE_TO this tile"
(`tile = byte & 0x7F`). These ops live in the scene MAN's **partition-0
interaction records** - whose header is `[u8 n][n*2 SJIS name][u8 attr]`, *not*
partition 1's `[n][n*2][4-byte header]` shape - and the records carry an
explicit door-pairing convention in their SJIS names: fullwidth `ＩＮ`/`ＯＵＴ`
(optionally digit-suffixed - the Ratayu inn is one `ＩＮ` with three numbered
`ＯＵＴ`s), the 入口/出口 entrance/exit kanji (the Sol city gates), or trailing
`Ａ`/`Ｂ` endpoint letters (the tower elevators). The runtime-pinned Mei's-house
entry (`town01`) is exactly the `0xA3 0xF8 0x61 0x36` (interior tile `(97, 54)`)
in the record named `…ＩＮ`.

`legaia_patcher::house_door::SceneHouseDoors` enumerates these classified door
warps (the record walk skips inline-dialogue `0x1F` segments, the same
ground-truthed rule as the chest walk) and `--house-doors shuffle` does a
**per-scene, class-preserving shuffle**: `ＩＮ`-class targets (interior landing
tiles) permute among the scene's entry warps, `ＯＵＴ`-class targets (exterior
doorsteps) among its exit warps. Every target stays a tile the scene's door
system already uses, NPC / prop / cutscene positions never move (plain
actor-context `MOVE_TO`s are untouched), and every exit still lands outside -
no interior-to-interior cycle (no softlock) is constructible. Each edit is a
same-size 2-byte operand swap recompressed in place (no relocation). On retail:
56 classified door warps (27 entries + 29 exits) across 12 scenes; a handful of
class-less partition-0 story warps (e.g. the town01 intro "inside the house"
reposition) are detected but deliberately left vanilla.

**Shuffle eligibility = exactly one player warp per door record, with a real
target.** A door-named record carrying *several* player warps is riding
choreography, not a door endpoint: the tower's elevator-2 pair (`エレ２Ａ`/
`エレ２Ｂ`) is a multi-stop elevator whose records branch between floor tiles
and interleave `(0, 0)` sync repositions between `WaitFrames` ops - permuting
those mid-sequence targets would corrupt the ride (and could land the player at
the map corner). Those warps are counted in the audit (`unclassified`) and left
vanilla; the scene's seven single-warp elevator endpoint pairs stay in the
shuffle pool.

The feature is opt-in and `shuffle`-only (a `random` draw would place the
player off-map), and the same `--house-doors` option also runs the
[map-door pass](#map-doors-map-kind-0-intra-scene-teleports) - the `.MAP`
kind-0 teleports most house *exits* belong to. The read-only `house-doors`
listing shows the population per scene. The disc-gated `house_door_classifier_real` test pins the per-scene
ＩＮ/ＯＵＴ census, the `0xA3 0xF8` signature of every site, and the captured
Mei's-house anchor; `house_door_patch_real` round-trips the shuffle off a
patched image and asserts the per-scene, per-class target multisets, EDC/ECC
validity, and seed determinism; and the engine-side
`house_door_randomizer_runtime_e2e` drives the patched warp op through the real
field VM, asserting the runtime lands on the patched interior tile (baseline =
the live-captured Mei's-house world coords).

Towns whose interiors are separate scenes (e.g. `retock` → `retockin`) reach
them through `0x3F` scene-change doors - those are the [door
randomizer](#doors-scene-transitions)'s population, not this one's.

## Map doors (`.MAP` kind-0 intra-scene teleports)

The third door class lives entirely in **map data**, not in any script: the
per-scene `.MAP` file's trigger block (`+0x10000`) carries a **kind-0
sub-table** of `[tile_x][tile_z][dest_x][dest_z]` records - crossing onto the
trigger tile repositions the player outright, with no object, no MAN record
and no name (retail arm `FUN_801D1EC4` at `0x801d21c0` → `FUN_801D5630`; the
engine dispatch is `SceneHost::dispatch_intra_scene_teleport` over
`legaia_engine_field::field_regions::IntraSceneTeleport`). **Most house exits
are this class** - Vahn's house in Rim Elm is entered through a script door
and left through the kind-0 record at the tile just inside the doorway - and
it is by far the largest door population on the disc: 2319 records inside the
`.MAP` files' own `0x12000` footprints, across 72 scenes (`nilboa2` alone
carries 128). Destinations are in half-tiles: the landing is
`world = (dest_x*64 + 64, (dest_z+1)*64)`.

`--house-doors shuffle` drives this pass too (`legaia_patcher::map_door`,
applied by `apply::randomize_map_doors` inside `randomize_house_doors` -
which is also how the browser patcher exposes it). Each edit is a **same-size
2-byte in-place write** into the raw `.MAP` sectors - the `.MAP` is not
compressed, so there is no repack and no relocation, and the trigger tiles
never move.

Kind-0 records carry no ＩＮ/ＯＵＴ name to classify by, so the softlock
policy is **reachability verification** over the scene's own walk geometry.
The walkable surface (the object grid's authored walk-visible floor at
`+0x8000` minus the collision grid's wall bits at `+0x4000` - the same two
samplers the engine's spawn resolver flood-fills) partitions into 4-connected
components; every record is a directed edge from the component(s) its trigger
tile touches to the component its destination lands in. The shuffle permutes
the destinations of the scene's attributable records, then accepts the
permutation only if the resulting component graph (walking free within a
component, teleports as edges) **preserves every retail reachability pair**
and **creates no new one-way trap** from the scene's main (largest)
component; it retries deterministically up to a bounded attempt budget and
keeps the scene vanilla when nothing verifies. Records whose endpoint can't
be attributed on the base grid (story-gated collision paints open some areas
only at runtime) stay vanilla, as does anything parked past the `.MAP`'s own
footprint (the `+0x12000` fallback window is the next PROT entry's sectors).
Because the permutation preserves the destination multiset outright, every
landing stays a retail landing spot and every component that received a
landing still receives one.

The run manifest gets one `map_door = "scene#entry tile (x,z): dest (a,b) ->
(c,d)"` spoiler line per rewired teleport. The read-only `map-doors`
subcommand lists the population with each record's walk-component class. The
disc-gated `map_door_patch_real` test round-trips the shuffle off a patched
image (destination multisets, the reachability oracle re-derived from the
patched bytes, EDC/ECC validity, seed determinism), and the engine-side
`map_door_randomizer_runtime_e2e` drives the patched bytes through the
engine's kind-0 dispatch kernels, asserting the player is seated at the
rewired destination (baseline = the runtime-pinned Vahn's-house doorstep
seat).

## Location names

A place name is shown in **three** places and each reads its own copy off the
disc, so renaming a town means editing three carriers - the well-known
`SCUS_942.54` table alone leaves the world map and the entry banner saying the
old name. The three, their byte layouts and their consumers are on
[`place-names.md`](../../formats/place-names.md):

| Site | Display | Carrier |
|---|---|---|
| 1 | quick-travel / Door-of-Wind destination list | `SCUS_942.54` `0x80073B18`, 16 fixed `0x20`-byte cells |
| 2 | the label drawn over the world map at the place's map position | the 29-record location table trailing every kingdom MAN |
| 3 | the banner on entering the scene (and the save-screen location row) | that scene MAN's section-2 display name |

`--rename-location TARGET=NAME` rewrites all three. `TARGET` is either a
landmark cell index or the place's **current name** - the latter is how the 13
places with a world-map label but no quick-travel cell (Hunter's Spring,
Snowdrift Cave, Sol Tower, Mt. Letona, ...) are addressable. Matching is exact,
so renaming `Conkram` leaves `Conkram (Past)` alone and renaming the `Sol` cell
does not touch the `Sol Tower` scenes. `legaia-patcher locations` lists all
three sites. In the browser patcher the same editor lists every target with its
current name, and the raw list under **Manual value edits** takes one
`target=name` per line.

Names are ASCII, up to **23** characters - the tightest of the three carriers
(site 2's 24-byte name field minus its NUL). Sites 1 and 2 are same-size
overwrites; site 3 is not padded (`strlen + 1`), so a longer name resizes the
section, which re-packs that scene MAN and rewrites its descriptor size word.
Since that moves MAN bytes, run this in the same slot as the door randomizer -
**after** a language pack, whose dialog edits are keyed by byte offsets into the
same buffers.

> Verified by the `location_name_real` + `place_names_real` disc oracles: the
> pinned SCUS names decode at their coordinates (idx 3/4 = the element caves at
> `0x64378`/`0x64398`), the three kingdom MANs carry one identical 29-record
> table, `town01`'s section 2 is `"Rim Elm"` at exactly `strlen + 1` bytes, a
> two-place rename lands 1 landmark cell + 6 world-map records + 20 banners
> across 23 bundles, near-miss names and every unrelated banner are untouched,
> every sector stays EDC/ECC-valid, re-applying is a no-op, and an
> oversized / non-ASCII / out-of-range name is refused without a write. The
> banner and world-map halves are additionally runtime-verified on a patched
> disc under PCSX-Redux (`autorun_location_banner_source.lua`): the on-entry
> draw arrives with the new name, and the live table the label pass walks
> carries it too.
