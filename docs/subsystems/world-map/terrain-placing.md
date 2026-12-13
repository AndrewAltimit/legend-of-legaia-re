# World map: placing the continent terrain

Part of [the world map subsystem](../world-map.md): the heightfield ground, the decoration sweep, the sky band and the window.

## The ground is a heightfield

`FUN_80019278` (SCUS) is the bilinear **ground-height sampler**. From an
entity's XZ (`actor+0x14/+0x18`) it reads the object-grid cell (`+0x8000`;
tests the `0x1000` walk bit and the `0x1800` mask, sets the actor's
`0x800000` off-map flag), then the 2x2 floor-nibble block at `+0x4000`
(`grid[0],[1],[0x80],[0x81]`, each `& 0xF`) and bilinearly interpolates the
four corner LUT values (`DAT_1F80035C[nibble]`) by the sub-tile position
(`pos & 0x7F`), `>> 0xE`. So the `+0x4000` grid is terrain elevation and the
continent is a smooth surface. The live `map01` grid has 15389 `0x1000`
cells; for 97% of the walk grid the record's `+0x10` is 0.

The two cell bits are independent: a river cell is ground without a mesh, an
enterable-mountain cell is a mesh without ground.

## The decoration sweep `FUN_801F69D8`

`FUN_801F69D8` (PROT 0901) is the per-cell mesh emitter and the sole caller of
`FUN_80043390` for cells. It is reached every frame in modes `3`, `0xD` and
`0x19`: `FUN_80016444` -> `FUN_8001D058` -> `FUN_80026CE4`, whose body
(`0x80026E50..0x80026E98`) picks `FUN_801F69D8` when the world-map selector
`_DAT_8007BA90` is set (`jal` at `0x80026E84`; the word reads `1` on `map01`
and `0` in `town01`) and the field sibling `FUN_801F7088` (PROT 0900)
otherwise.

Per cell:

- **Gate**: `cell & 0x2000` only (`andi v0,v1,0x2000` at `0x801F6ECC`). The
  walk bit is never tested.
- **Record**: grid base + `(cell & 0x1FF) * 0x20`. Records with the placed
  flag (`+0x12` bit `0x4`, tested at `0x801F6EE8`) are **skipped** - they
  belong to the actor placer.
- **Mesh**: `record[+0x10]` plus the per-scene base, into the drawable-pointer
  table. There is no `+0x10 == 0` test and no flag-`0x2` test, so the two
  retail cells whose record has `+0x10 = 0` under the draw bit (Drake
  `(98, 66)`, Sebucus `(60, 49)`, both `0x0813` props) stamp pack slot 0.
- **Rotation**: flags `0x380` drop the camera rotation on the matching axis
  (`0x801F706C..0x801F70FC`; no kingdom record uses it). The record's
  `+0x08/+0x0A/+0x0C` angles apply when nonzero.
- **Height**: the **flat mean of the four corner tiles' LUT heights** - the
  `+0x4000` bytes at `+0`, `+1`, `+0x80`, `+0x81`, each `& 0xF` through the
  scratchpad LUT, summed and divided by 4 rounding toward zero
  (`if (sum < 0) sum += 3; sum >>= 2`; `0x801F6FC8..0x801F7040`) - plus the
  record's `+0x02` `y_off`. That is the bilinear surface at the tile centre,
  so a tier-edge cell lands mid-slope where its mesh's baked ramp expects it.

The walk view's decoration counts are Drake 298, Sebucus 242, Karisto 218
cells (the kingdom walk `.MAP`s carry 304 / 275 / 243 `0x2000` cells in all).
They are the
crossed-quad billboard trees (one tree mesh stamped from dozens of cells), the
mountain groups, small props, and the **big enterable mountains**, whose cells
carry `0x2000` with no `0x1000` because the mesh replaces the ground (Drake
record 412, mesh 23, cell `(39, 80)`; Karisto's cull-radius-8..10 records
444 / 445 / 447 / 462 / 463 / 473). A `0x1000`-gated sweep loses exactly
those. The `0x0011` riverbank / system family (record 408 in every kingdom
walk `.MAP`: `+0x10 = 4`) stays out because its cells never carry `0x2000`.

The field sibling `FUN_801F7088` (PROT 0900, the town static-object pass,
body `0x801F7668..0x801F76E0`) is instruction-identical over this cell kernel.
Sampling only the cell's own nibble instead of the corner mean snaps edge
cells a whole tier and shears a terraced town (Vidna / `balden`). Port:
`legaia_scene_formats::field_objects` carries the corner block on each terrain
`Placement`, `engine-scene::field_env` applies the mean, and
`parse_walk_decorations` is the sweep.

After the cell loop the routine sets the far colour and calls the ground
emitter ([ground texturing](ground-texturing.md#ground-texturing)); before it, the sky band.
(`0x801F5748` is not a terrain routine: in a continent-walk RAM image that
address is data, and the `0x801F76xx` range aliases across overlays.)

## Sky band `FUN_801F73E4`

`FUN_801F73E4` (608 bytes, PROT 0901,
`overlay_world_map_top_ext_wm_ext_dispatcher_caller_helper_801f73e4.txt`) is
the overworld sky band. `FUN_801F69D8` calls it first, unconditionally (`jal`
at `0x801F6A18`), and it links into the farthest OT bucket
(`*0x1F8003F4 + *0x1F8003A6 * 4 - 8`), so terrain draws over it.

- **Placement.** It saves the yaw word `_DAT_8007B792`, zeroes it and rebuilds
  the view (`FUN_800172C0`), loads `TR` with the raw eye trio `0x800840B8`
  (`FUN_8003D1EC`), and `RTPS`es `(0, 0, 10000)` (`FUN_8003D368`). Under the
  6x base matrix that vector's eye-space image is
  `TR + 60000 * (0, -sin pitch, cos pitch)`, so `sy` is the camera's horizon
  row; the band's top edge is `sy + 16`.
- **Scroll.** `x0 = ((sx + _DAT_80089118 / 64 + yaw) & 0xFF) - 0xFF`: the
  negated player X over 64 (rounded toward zero) plus the saved yaw, wrapped
  to one 256-pixel period. Sprite `n` of five sits at `x0 + 128 n`.
- **Sprites.** Five `SPRT`s (command `0x64`), 128x128, alternating the two
  tiles of the 8bpp page `(512, 256)` (draw-mode tpage `0x98`,
  `FUN_80059010`, called with `dfe = 0`, `dtd = 0` at `0x801F75BC..0x801F75E0`)
  with CLUT `0x7A80`; the texture is the kingdom bundle's
  256-colour TIM. Each is clipped against the left and top screen edges by
  moving its `u` / `v` origin. The right-edge arm computes
  `w = 128 - (x - 320)`, which **widens** the last sprite; the draw area crops
  the overhang.
- **Colour.** `0x808080`, or `0x404040` once system flag `0x14C` is set
  (`FUN_8003CE64`).
- **Dither.** That draw-mode packet is the first the GPU reads, in the farthest
  bucket, and it clears the dither bit. Nothing behind it raises the bit again, so
  the whole overworld frame draws undithered: every overworld still in the library
  shows it, and the map display too. Port: `World::frame_dither`.
- It restores the yaw word and rebuilds the view before returning.

Both resident overworld states' packets reproduce at `OFY = 114` (Sebucus:
band top `-60`, sprites at `x = 0 / 41 / 169 / 297`). The band is mostly
hidden at the walk camera's pitch and shows where the visible-tile window or
the coast leaves the top of the frame open.

Port: `legaia_render_kernels::world_map_sky` (the packets),
`legaia_engine_world_views::world_map_sky` (the gate both hosts call), and
`legaia_render_kernels::screen_prim::sky_band_prims`, which depth-tests each quad
at the far plane so it lands only where the scene drew nothing. A sprite on the
second tile reads down to the page's last row, so its `v + h` is `256`, one past
a `u8` corner. One quad held at `255` squeezed its rows into one texel fewer and
every row but the first read a texel short of retail's
(`map01_tree_revival_cutscene`'s middle sprite, `v = 167` over `89` rows), so
such a sprite goes out as two quads: its rows but the last ending on texel row
`255`, and the last row on `255` alone.
`engine_screens::screen_layers::compose_screen_prims` puts the band first in
the under-text list, so the party HUD draws over it.

## The window bounds the ground and the landmarks

The terrain sweep's prologue (`FUN_801F69D8`, `0x801F6B8C..0x801F6D90`)
computes the first cell from the focus and the visible tile window
`0x1F8003E8..EB` and clamps the window against the region box exactly as the
field pass does, then hands the ground emitter `FUN_801F89B8` the clamped
first cell itself (`0x801F732C..0x801F733C`; the field's emitters take the row
before it). The emitter walks `EA - E8` columns by `EB - E9` rows of that
window (do-`while` loops, `0x801F8E64..0x801F8E8C`) and has no far cull, so
the window's far edge is where the continent stops. The landmarks are field
actors, and their tick's visibility cull `FUN_801D79E8` drops one outside the
window widened by its record's radius, as it drops a town's placed objects.

On `sebucus_overworld_resident` the window is `(-18, -12, 18, 32)` around
tile `(59, 24)`, and `map02`'s wall and causeway stamps at rows `58..84` lie
past it. Drawn regardless, they rose over the horizon behind Jeremi's
mountains as a bright line along the top of the frame, where retail shows the
sky band.

Port: `engine-scene::field_view_window::overworld_view_cells` (the rectangle,
`GroundEmitter::Overworld` for the first row) and
`engine-world-views::field_view_window::ground_view_cells_under`, which both
play hosts crop the ground by and run the landmark cull against
(`placed_actor_visible`). A wider or pulled-back view grows the window's sides
and near edge but never its far edge.

The window is the one `map01`'s scene system script sets (`46 24 EE F4 12 20`).
Retail's return from a fight reloads the scene and runs that script again; the
port keeps the script's state across the fight, so the battle-return camera
reset keeps the window it already holds
(`Camera::reset_globals_for_battle_return`) rather than re-stamping the field
default, whose far edge sits ten rows ahead. The map display (game mode `0x0D`)
frames the continent from its own overhead camera, and nothing is cropped
while it is up.

The decorations are no actors, and the sweep reaches each one through the
same window: its decoration loop (`0x801F6E28..0x801F6F38`) is the field
pass's, one column left and three rows up of the first cell over the
pre-clamp extents plus ten, inside the region box (`R1 - 1` above), on a
`0x2000` cell whose record lacks the placed flag, and inside the window
widened by the record's `+0x1E` radius. Both hosts gate them by
`ViewCells::decoration_visible`. Pins: `crates/retail-exec/tests/view_window.rs`
runs `FUN_801F89B8`, and the whole sweep `FUN_801F69D8` with its draws and
emitter hooked, off the disc against the gates.

## What the port draws

- **Ground**: `Scene::walk_heightfield` ->
  `legaia_scene_formats::field_objects::build_ground_heightfield` emits one quad per
  cell (on the overworld every cell with a terrain record; in a field scene
  the `0x1000` cells), each corner's Y from the `+0x4000` nibble grid through
  the floor LUT. The baked corner height is `-lut[nibble]`, already the world
  height the placement transforms carry, so the hosts draw the heightfield
  **without** the mesh Y-flip the pack meshes get. `map01` / `02` / `03` build
  heightfields of more than 10k quads.
- **Walk decorations**: `Scene::walk_decoration_placements`, appended to the
  walk render in `resolve_world_map_terrain_draws`.
- **Placed landmarks**: `Scene::walk_object_placements` /
  `Scene::field_object_placements` -> `resolve_field_placement_draws`.
- **Overview terrain**: `Scene::field_terrain_tiles` ->
  `resolve_world_map_terrain_draws`, the `0x2000` cells of the *within-block*
  `.MAP` with mesh from `+0x10`
  (`legaia_scene_formats::field_objects::parse_terrain_tiles`). That entry is the next
  scene's map, not the kingdom's (for `map01` it is `garmel`'s, 970 visible
  cells), and it targets the overview pack; against the 40-mesh walk pool the
  high indices resolve to no mesh.

All resolve through `resolve_placement_draws`: each tile draws the pack mesh
at `(col*0x80 + x_off, floor_height + y_off, row*0x80 + z_off)`, Y-flipped, in
the shared player / entity world frame. Positions match live actor positions
from a mode-`0x0D` save state.
