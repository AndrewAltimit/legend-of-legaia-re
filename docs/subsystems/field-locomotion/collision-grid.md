# Field locomotion: the collision grid

Part of [field locomotion](../field-locomotion.md): the collision byte, the object-grid cell word, the two floor-height models and the field-buffer load chain.

`_DAT_1f8003ec` (scratchpad `0x1F8003EC`) is the base of the **per-scene field buffer**. It is the scene's `DATA\FIELD\<scene>.MAP` file read straight off the disc, plus the head of the next PROT entry:

| Offset from base | Content | Filled by |
|---|---|---|
| `+0x0000` | [object records](object-records.md#object-record-format-0x0000-0x20-byte-stride) (`0x20`-byte stride; up to 512) | `.MAP`; the runtime copy is mutated |
| `+0x4000` | **collision + floor grid** - 1 byte/tile, `0x80`-byte rows | `.MAP` base; field-VM `0x4C` nibble-7 paints add story-conditional deltas |
| `+0x8000` | **object grid** - one `u16` [cell word](#object-grid-cell-word) per tile, `0x100`-byte rows | `.MAP`; derived bits refreshed by `FUN_8003aeb0` / `FUN_80017bec` |
| `+0x10000` | [**trigger block**](trigger-block.md) - shared header + four kind sub-tables | `.MAP` |
| `+0x12000` | the scene's [`.PCH` walk-on trigger sidecar](../../formats/scene-v12-table.md) (zero-filled when the scene has none) - the trigger lookup's **fallback window**, same header shape as `+0x10000` | the next PROT entry's first sectors |
| `+0x12800` | `efect.dat` (`= _DAT_8007b8d0`) | scene asset loader |

There is no "field-pack" in this buffer: the scene's texture pack lives in its own PROT entry ([`field-pack.md`](../../formats/field-pack.md)).

## Collision byte: walls + floor height

```text
 bit   7    6    5    4  |  3    2    1    0
     +----+----+----+----+-------------------+
     | q3 | q2 | q1 | q0 |  floor tier 0..15 |
     +----+----+----+----+-------------------+
       wall sub-cells       index into the 16-entry
       (1 = wall)           s16 height LUT at 0x1F80035C

 quadrant q = (z_cell & 1) << 1 | (x_cell & 1)     one tile = 128 units, one sub-cell = 64
     q0 = even-X / even-Z      q1 = odd-X / even-Z
     q2 = even-X / odd-Z       q3 = odd-X / odd-Z
```

- **High nibble - walls.** The quadrant expression is a **shift amount**; the sampled bit is `1 << quad`, so the masks are `1`, `2`, `4`, `8` in the order above (`overlay_0897_801cfe4c.txt`, `0x801CFF80..0x801CFFB8`, whose four arms load `v1` with `1`, `2`, `4`, `8` off the two parity tests). The cell derivation carries the [`+2` / `ceil-1` bias](collision.md#wall-probes).
- Both `& 0x7F` index masks are load-bearing. The 47-instruction probe `FUN_801D56C4` computes `(x_cell/2 & 0x7F) + (z_cell/2 & 0x7F) * 0x80`. Retail spells the row term `((z_cell + sign) << 6) & 0x3f80` (`0x801D5710..0x801D571C`), so the index never leaves the `0x4000`-byte grid and a Z past the last row **wraps** onto a real row. Dropping the row mask runs off the buffer from `z >= 0x3F80`, and a port that answers "no wall" there opens a corridor along the far edge of every scene. Port: [`World::field_tile_is_wall`](../../../crates/engine-core/src/world/field_movement/collision_grid.rs).
- Low nibble - floor tier. A 4-bit index into the 16-entry `s16` height LUT at scratchpad `0x1f80035c` (`= 0x1f800314 + 0x48`), filled at scene entry by `FUN_8003aeb0` from the MAN asset header (`_DAT_8007b898 + 2`, 16 negated `short`s). The spawn iterator `FUN_8003a55c` adds `LUT[byte & 0xf]` to each placed object's Y. It is indexed with **plain floor** cells (no bias): `FUN_80019278` forms `s0 = *(0x1f8003ec) + (row>>1)*0x80 + 0x4000 + (col>>1)` at `0x80019354..0x8001938c`, then `andi v0, v0, 0xf` before the `sll 1` LUT index at `0x800193dc..0x800193f4`.

A sweep that reads the whole byte as a wall mask calls every raised tile a wall.

### Story-conditional wall deltas

Field-VM op `0x4C` (MENU_CTRL) outer nibble 7 (`[4C, 0x7s, b1, b2, b3, b4 (, mask)]`) paints the high-nibble wall bits over a tile rectangle: `col` in `[b1, b3+1)`, `row` in `[b2+1, b4+2)` - the row range carries a `+1` bias the column range does not. These are grid rows. The wall probe reads a tile's wall bits from the grid row below it, so the bias cancels and the tiles blocked are rows `b2..=b4`.

Sub-op `s` = `0` clear-walkable / `1` block-all (6-byte ops) / `2` clear-mask / `3` set-mask (7-byte ops with a mask byte). The handler is at `0x801e1c64`, entry `[7]` of the `0x4C` outer-nibble jump table at `0x801CEE60` - an intra-function label inside `FUN_801de840`. Scripts gate these behind system-flag tests; see [`script-vm/opcodes-spawn-state.md`](../script-vm/opcodes-spawn-state.md#0x4c-menu_ctrl---outer-nibble-dispatch).

## Object-grid cell word

Each tile's `u16` at `+0x8000 + tile_z*0x100 + tile_x*2`:

| Bits | Meaning | Writer |
|---|---|---|
| `0x01FF` | index into the `+0x0000` object-record table - which object occupies the tile | `.MAP` |
| `0x0200` | a kind-0 (teleport) trigger names this tile | `FUN_80017bec` (`0x200 << kind`) |
| `0x0400` | a kind-1 trigger names this tile. On a placed object's **footprint-anchor** tile it means "the init sweep owns this object" (port `CELL_BIND_OWNED`) | on-disc `.MAP`; `FUN_8003aeb0` ORs it from the `+0x12000` window's kind-1 records; `FUN_80017bec` |
| `0x0800` | a kind-2 record names this tile: the floor sampler takes the [elevation-override model](#floor-height-two-models) (port `CELL_ELEVATION_OVERRIDE`) | `FUN_80017bec` |
| `0x1000` | walk-view draw gate (port `CELL_WALK_VISIBLE`) | `FUN_80017bec`, mirrored from the owning descriptor's flags bit 0 |
| `0x2000` | overhead-view draw gate (port `CELL_VISIBLE`) | `FUN_80017bec`, from descriptor flags bit 1 |
| `0x4000` | terrain slow - the tile flag the controller halves speed on (a collision byte has no such bit) | `.MAP` |
| `0x8000` | per-tile depth-sort flag on the ground quad (port `CELL_GROUND_DEPTH_SORTED`) | `.MAP` |

The grid-prep refresh **`FUN_80017bec`** (called from `FUN_801D6704`) is the one writer of the derived bits: it decays flags bit 0 of any object descriptor whose `+0x16` countdown reached zero, mirrors each cell's owning-descriptor flags bits 0 / 1 into `0x1000` / `0x2000`, and stamps `0x200 << kind` on every tile named by the kind-0 / 1 / 2 sub-tables. That is where the walk-on dispatch's `cell & 0x600` fast gate and the `0x800` marker come from. Port: `legaia_engine_field::field_regions::refresh_object_grid_marks` (derived from the static-recomp instruction stream; the Ghidra dump for this function carries no disassembly).

`FUN_8003aeb0` is the field / town scene-entry map init (it carries `town_mode` / `baria_mode` debug strings). It ORs `0x400` in from the fallback window's kind-1 records (offset / count at `+0x12006` / `+0x12008`, 4-byte records, `0x8003AFA8..0x8003B018`). The on-disc `.MAP` does not carry those bits: `town01`'s south-gate tile `(25, 46)`, a `.PCH` record, reads `0xB069` on the disc and `0xB469` in the `town01_field_card_boot` capture. Over the disc's field scenes the stamp marks 2317 cells the `.MAP` and `FUN_80017bec` leave clear, and without it the walk-on dispatch's cell filter would refuse every `.PCH` record. Port: `legaia_engine_field::field_regions::stamp_fallback_walk_on_cells`, run after the grid-mark refresh at scene entry.

The `0x8000` bit belongs to the renderer: PROT 0900's ground pass buckets the tile by its own farthest projected Z when the bit is set and drops it into a fixed far bucket when clear (`0x801F6F94` / `0x801F6FEC`). In `teien` 297 of 451 non-zero cells carry it. No draw channel reads cell bit `0x0800`. See [`renderer.md`](../renderer.md#the-field-ground-pass-two-emitters-one-gate).

<a id="floor-height-two-models"></a>

## Floor height

`FUN_80019278` is the runtime floor sampler: given `(x, z)` it returns the ground height. It picks between **two** models per tile on cell bit `0x800`:

| Cell `0x800` | Model |
|---|---|
| clear | **Bilinear nibble surface.** The four corner tiles' tiers (`grid[0], [1], [0x80], [0x81]`) through the LUT, weighted by the sub-tile position (`x & 0x7F`, `z & 0x7F`) and `>> 14`. All four corners equal short-circuits to the LUT value. Flat ground and gentle terrain; this is what makes the world-map continent a heightfield ([`world-map.md`](../world-map.md)). |
| set | **Elevation override.** The **flat mean** of the four corner tiers (`sum >> 2`) plus the delta from the tile's kind-2 trigger record: `rec[2] * -0x20` (whole-tile step) + `((rec[3] >> shift) & 3) * -0x10` (per-sub-cell step, `shift = ((x>>6) & 1) * 2 + ((z>>6) & 1) * 4`). No interpolation. A flagged tile with no record keeps just the mean. |

<a id="ramps-and-staircases-are-the-second-model-only"></a>

### Ramps and staircases

A ramp tile's nibble carries no useful elevation - Rim Elm's two shore ramps sit on nibble-`0` tiles and hold their whole elevation in kind-2 records, whose two step fields (`-32` per whole-tile count, `-16` per 64-unit sub-cell) make a 128-unit tile a staircase. Interpolating a ramp's nibbles reads it as sea level: an actor walking off the plateau drops the full tier at the lip and travels under the stair mesh. The kind-2 record replaces the bilinear branch; it is not a fast path over it.

### Port

`World::sample_field_floor_height(world_x, world_z)` carries both branches over the per-scene LUT (`World::terrain.floor_height_lut`), the collision grid, the cell words (`World::terrain.object_cells`) and the parsed kind-2 records (`World::terrain.elevation_overrides`, parsed by `engine-field::field_elevation`), all installed at field entry.

With `World::locomotion.follow_terrain_height` and `World::locomotion.vertical_settle` set (both on in the browser play page and in `play-window`; `play-window --flat-y` opts out) the player's `world_y` glides onto the sample at `12` units a vsync, retail's settle. The snap flag alone lands it on each committed step. Scene entry samples the floor once the same way - the entry operand lands the player at `y = 0`, and a card load at a raised save point would otherwise draw the player inside the ground. Field NPCs and props are floor-snapped through the same sampler.

## Field-buffer load chain

The base grid is **streamed from disc**, not script-authored. `FUN_8001f7c0(dest, scene_name, field_record)` fills the field buffer at `dest`:

```mermaid
sequenceDiagram
    participant L as FUN_8001F7C0 scene loader
    participant T as FUN_8003E8A8 TOC seek
    participant R as FUN_8003E800 / FUN_8003F128
    participant P as FUN_8003EF14 sector poller
    participant D as FUN_8005D9A0 CD DMA
    L->>T: field record index
    T-->>L: CdlLOC from the PROT TOC start LBA
    L->>R: read 0x28 sectors to dest
    R->>P: CdlSetloc and data-ready callback
    loop one 2048-byte sector per ready IRQ
        P->>D: via FUN_8005C2C4
        D-->>P: sector stored and cursor advanced 0x800
    end
```

- *Retail* (`_DAT_8007b8c2 != 0`): `FUN_8003e8a8(field_record, 1)` sets the `CdlLOC` at `0x8007bc5c` from the in-RAM PROT TOC (`target_sector = CdPosToInt(base_loc@0x8007bc50) + toc[field_record + 2]`); `FUN_8003e800(dest, 0x28, 1)` issues a 40-sector (`0x14000`-byte) read. That contiguous read is what pulls the next PROT entry's head into `+0x12000`.
- *Dev* (`_DAT_8007b8c2 == 0`): builds `DATA\FIELD\<scene>.MAP` and opens it by name via `FUN_8003e6bc` / `FUN_800608f0` - the latter is `break 0x103`, a dev-station host trap, so this arm cannot run on retail hardware.
- Shared core: `FUN_8003e800` -> `FUN_8003f128` (copies dest / count into `gp+0x940` / `gp+0x968`, issues `CdControl(CdlSetloc)`, registers the data-ready callback) -> `FUN_8003EF14` -> `FUN_8005C2C4` -> `FUN_8005D9A0` (DMA store at `0x8005DA50`). The cursor at `gp + 0x940` is `0x8007BC58`. The same entry serves other clients (`FUN_8003e104`, the `monster_snd` pack loader). See [`boot.md`](../boot.md).

A write-watchpoint on the live grid across a Drake-Castle to Drake-world-map transition confirms it: one bulk writer (the DMA), the grid going 2093 -> 6805 wall tiles while only **6** nibble-7 CPU-store writes fire. Base collision is a load step; the nibble-7 ops are conditional deltas layered on by the scene's scripts, which run multi-context at load (`FUN_8003aeb0` -> the MAN system-script runner `FUN_8003ab2c`, whose `0xFB` system context is the delta painter).
