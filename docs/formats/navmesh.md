# The RAM window at `0x80108EA4`

Negative finding: this is not a format. The 1700 bytes at `0x80108EA4..0x80109550`, which differ between any two area-load saves, are not a navmesh. They are ordinary main-heap memory, and what sits there depends on what each scene allocated. The page exists so the reading is not re-derived; the game's real collision and region data is listed [below](#what-the-actual-navmesh--pathing-data-is).

## Evidence

Confidence: Confirmed. The heap (`InitHeap` at `0x80091800`, allocator `FUN_8002B468`) links every block through a 12-byte node, so the owner of an address can be read off the node list in a save state:

| State | Block that holds `0x80108EA4` | What it is |
|---|---|---|
| `dolk2_field_door_hop` | `0x800F8FC8`, `0x4055C` bytes | The scene's TMD pack; the window lies in the mesh at `0x80108D90` |
| `map01_field_door_hop` | `0x80108D58`, `0x824` bytes | A small block |
| `map03_field_door_hop` | `0x80108D84`, `0x5F7C` bytes | Another block of a different size |
| `battle_map01_gobu_gobu_strike` | `0x800F8BC4`, `0x64000` bytes | A large battle allocation |

The `80 80 80 7E` quartets and grey triplets that look like GP0 packets are the primitive section of a [TMD](tmd.md). A pointer hunt finds no pointer into the window because pointers go to the start of a block or a mesh, and the window starts inside one. No code names the address as a constant either.

<a id="what-the-actual-navmesh--pathing-data-is"></a>

## Pathing data

Per-scene collision, region and trigger data is not in this RAM window. The systems that carry it:

- General town/field free-movement locomotion + collision is `FUN_801d01b0` (player controller) + `FUN_801cfe4c` (collision), which sample a per-scene walkability tile map through the base pointer `_DAT_1f8003ec` (grid at `+0x4000`, 4 sub-cell wall bits per byte). See [`subsystems/field-locomotion.md`](../subsystems/field-locomotion.md). The collision data is a nibble grid keyed on the player tile.
- A **tile-board grid** (cell `2` = wall) is installed inline in the field-VM event script by op `0x49`, but that drives the puzzle / board minigame mode, not general locomotion (see [`subsystems/tile-board.md`](../subsystems/tile-board.md)).
- Per-scene **region / zone boxes** are 18-byte records at the MAN control block `_DAT_801c6ea4 + 0x4`, queried by player tile via `FUN_801dba20` (bbox in `bytes[1..4]`; `bytes[5..17]` is the region's [camera preset](encounter.md#man-section-3-the-camera-region-table), not pathing data).
- The **encounter-record pointer** lives in actor records at `actor[+0x94]` - see [`subsystems/world-map.md`](../subsystems/world-map/entity-tick.md#encounter-record-installation) for that flow.

## See also

- [`subsystems/field-locomotion.md`](../subsystems/field-locomotion.md) - the real free-movement collision system.
- [Scene bundles](scene-bundles.md) - the scene asset layouts that hold the per-scene grids.
