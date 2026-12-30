# Renderer: the field ground pass

Part of [the renderer](../renderer.md): the two ground emitters, their buckets, the floor's depth test and the object-grid flags.

The per-cell ground plane of a field scene is drawn by the slot-B field
render library **PROT 0900**, which ships the emitter twice as a
**depth-cued / flat pair** differing in one block:

| Body | File offset, size | Packet colour |
|---|---|---|
| `FUN_801F69EC` | `+0x14`, 860 B | through the depth cue: `RGBC` takes the colour word, `IR0` takes `SZ1 >> 3`, `DPCS` at `0x801F6C44`, result out of `RGB2` (`swc2 $22,4($t5)` at `0x801F6C4C`) |
| `FUN_801F6D48` | `+0x370`, 832 B | the raw colour word: `sw $s2,4($t5)` at `0x801F6F88`, no GTE colour op |

Every other instruction matches once the `0x1C` branch-displacement shift is
normalised, and both test `andi $s0,$s5,0x1000` on the cell word at the same
instruction index (`0x801F6AB4` / `0x801F6E10`).

The caller picks one at `0x801F79A0` (`beqz $a0`) on `_DAT_8007BB4C` (loaded at
`0x801F7958`). Non-zero calls `SetFarColor` (`FUN_8005B7D8`, three `ctc2` into GTE
control regs 21/22/23) with the bytes at `0x8007BB48..4A` and then the depth-cued body;
zero selects the flat body. Ordinary field play uses the flat one (the selector reads
zero in a `teien` field-run frame). To read the bodies, run
`disasm-overlay-fn.py extracted/overlays/overlay_summon_render_0900.bin --base 0x801F69D8 --addr 0x801F69EC`
(and `0x801F6D48`).

`FUN_801F6D48(tile_x, tile_z, world_x, world_z)` is frameless and keeps its
state in the scratchpad through one base register `t6 = 0x1F800314`:

| Scratchpad | Role |
|---|---|
| `0x1F8003A0` | packet cursor - bumped `0x28` per emitted `POLY_FT4`, stored back at exit |
| `0x1F8003F4` | ordering-table base; `0x1F8003A4` is its shift |
| `0x1F8003EC` | the per-scene field-env block (the streamed `.MAP`) |
| `0x1F8003E8..EB` | the camera's visible-tile window, four **signed** bytes `x0, z0, x1, z1` |
| `0x1F80035C..7B` | the 16-entry floor-height ladder the corner tiers index |

The window bytes are relative tile offsets, so the double loop runs
`(x1 - x0) x (z1 - z0)` cells around the caller's tile; in `teien` that is
`32 x 48 = 1536` cells per pass. Per cell it reads the object-grid word at
`*(0x1F8003EC) + 0x8000 + (z << 8) + (x << 1)` and then:

- **tests `cell & 0x1000`** (`0x801F6E10`). A cell without that bit branches straight to
  the loop increment and draws nothing;
- takes the four corner tiers from the collision grid at `+0x4000` (`& 0xf`,
  through the height ladder), projects them, and drops the cell when its
  `(x0, z1)` corner sits nearer than `SZ = 0x40` (`SZ3` of the `RTPT`,
  `0x801F6F60..0x801F6F6C`);
- runs no `NCLIP`: past the near clip every cell links, whichever way it faces
  (`0x801F6F6C..0x801F7020`), where the mesh handlers drop back faces. The port's ground
  draw therefore draws both sides (`field_ground::GROUND_NCLIP`) under the field's
  facing cull. A slope falling away from the camera is part of the picture on
  `rikuroa2`'s cliff tops and `conc2`'s rubble;
- indexes the object-record table at the block's base by `cell & 0x1FF`
  (`* 0x20`), taking the tile from record `+0x14`, its tpage from `+0x15`, its
  CLUT from `+0x16`, and OR-ing the semi-transparency bit and ABR `+0x1A - 1` when
  `+0x1A` is non-zero. The tile's high `V` and `U` are `31` past its origin plus the
  signed `+0x1C` / `+0x1D` (`0x801F6EE4..0x801F6F0C`), so a cell can stretch over
  several atlas tiles, as `deene`'s rock face does;
- sorts on `cell & 0x8000`: set, the packet goes in the bucket the farthest of
  its last three corners picks (`(max SZ >> 5) + 2`, the `sub` / `bgez` /
  `move` steps at `0x801F6FA0..0x801F6FD8`; the corner at the cell's own tile,
  `(x0, z0)`, is not compared); clear, it goes in the fixed far bucket
  `(0x3FF6 >> ot_shift) * 4`.

<a id="the-far-bucket-draws-under-everything"></a>

## The far bucket

The far bucket is the last ordering-table slot, which the GPU walks first, so every
other primitive in the frame paints over a far-bucket ground cell, nearer or not. A
depth buffer gives the same result for a **flat** cell but not for a **sloped** one.
Where a cell's corner tiers are a cliff apart, the cell is a near-vertical sheet of
ground texture that retail never shows, because the cliff mesh in front paints over it.
`town01`'s cell `(30, 38)` is an example: three corners on the town floor, one on the
plateau 384 units up.

The port keeps the bit as `WalkHeightfield::far_bucket`
(`legaia_scene_formats::field_objects::CELL_GROUND_DEPTH_SORTED`, field ground only; the
overworld emitter keys every cell on its own corners). The shared kernel
`legaia_engine_scene::field_ground::flat_refs` marks cells in the per-vertex flat-depth
references both hosts upload beside the ground. The ground shaders
(`field_far_bucket_depth` in `engine-render`, `fieldFarBucket` in
`site/js/webgl-shaders.js`) act on the mark:

- **Sloped far-bucket cells** (`x0` / `x1` pair swapped) and **flat** ones
  (`z0` / `z1` pair swapped) have their depth scaled into the thin slice at
  the far end of the range, keeping their own per-pixel order inside it.
- **In a PSX-mode frame, drawn by ordering-table entry,** the marked cells share one
  depth in that slice, and the first one drawn keeps the pixel. `FUN_801F6D48` walks the
  rows upward and the columns upward in each (`0x801F6DE4..0x801F704C`), linking every
  packet ahead of the last, so the GPU paints the first cell on top even where a later
  one is nearer the eye. The grid's mesh is built in that order. `concnow`'s rubble
  shows it: its cells are behind the red floor's and paint over it. Natively each cell's
  depth steps with its place in that walk, since `z / w` of one depth rounds apart at two
  corners; the page writes one depth a fragment and leaves the order to the mesh.

The flat cells need the slice as much as the sloped ones. The subtractive wall-base
shadow strips (CLUT `0x7F84`, tpage `0x5F`, ABR 2) are decals, and their height differs
per scene. `doman`'s are a tenth of a unit above the sunk ground, while those of `conc`,
`conc2`, `conc3`, `concnow` and `urudre2` are authored six units **below** the floor
plane. Retail draws them over the far bucket either way. When a flat cell was only
pushed back by half a percent of its depth, it still hid every `conc` strip from the
blend pass, which tests against the opaque depth without writing it
(`conc_field_card_boot`, the dark band along the back wall). The drawback affects the
one post pass that reads the depth buffer: the volumetric fog's soft edge does not fade
a sheet against a far-bucket floor.

Disc-gated pin: `crates/engine-scene/tests/field_ground_far_bucket_disc.rs`.

<a id="a-sorted-cell-draws-two-buckets-behind-its-farthest-corner"></a>

## Depth of a sorted cell

A cell **with** the sort bit is not depth-tested either. `FUN_801F6D48` takes the
largest `SZ` of three of its corners (the `sub` / `bgez` / `move` steps at
`0x801F6FA0..0x801F6FD8`) and links the packet at `(max SZ >> 5) + 2` (`srl 5` /
`addi 2` / `sll 2` / `addu` at `0x801F6FDC..0x801F6FE8`). The whole cell is therefore at
one depth, two buckets behind its farthest corner, and every primitive whose own bucket
is nearer paints over it.

Field objects bucket on the same scale. In `door_warp_town01_to_map01` (`town0c`, a
mednafen state) the ordering-table slots heading the chains put a rock face (mean corner
`SZ` near `11060`) 27 slots in front of the raised ground cell `(23, 46)` it is sunk
into (farthest corner near `11845`), which is `(11845 >> 5) + 2 - (11060 >> 5)`. The
rock's buried lower faces therefore show over the grass. A depth buffer hides them under
the cell.

The corner at the cell's own tile, `(x0, z0)`, is left out: after the `RTPT`
and the fourth corner's `RTPS` the queue's `SZ1..SZ3` hold the other three, and
those are what the steps compare. Under a camera that puts that corner
farthest, the cell sits nearer than a max of four would put it. The overworld's
emitter (`FUN_801F89B8`) compares all four.

The port gives an unmarked cell (`x0 < x1`, `z0 < z1` in its flat refs) the
depth of that bucket: `field_sorted_cell_depth` in `engine-render`,
`fieldSortedCellDepth` / `fieldSortedCellW` in `site/js/webgl-shaders.js`,
with the field frame's `SZ = 6 * clip.w`
(`legaia_engine_field::camera::CUTSCENE_WORLD_SCALE`). The overworld's
continent cells already draw at their bucket the same way, at `+ 14`
(`overworld_flat_depth`). GPU pin:
`a_sorted_field_cell_draws_flat_two_buckets_behind_its_far_corner`
(`engine-render` `tests/overworld_flat_depth_gpu.rs`).

<a id="off-retails-vantage-the-floor-is-depth-tested-a-few-units-lower"></a>

## Ground depth outside retail's framing

The two buckets are faithful only under retail's camera. They let every primitive
outside the bucket paint over the floor, nearer or not. The scenes have meshes below the
floor plane, of which retail's steep follow camera shows at most slivers at their seams.
A camera swung, tilted toward the horizon or wheeled in sees those faces whole, painted
over the ground:

- `taiku2`: the sky shell's lower half lies under the throne room floor.
  Swung (drag orbit `4.8` from the entry spot), the sky covers most of the
  floor, which shows only in a patch around the player.
- `town01`: a green-brick triangle more than eight units under the path south
  of the garden fence shows on the path (orbit `5.6`, tilt `-0.5`, zoom
  `0.7` by the hut west of Vahn's house).

The buckets are also faithful only beside retail's mesh links. A bucket applies to a
whole primitive: retail links each mesh primitive at its own slot and the floor cell two
slots behind its farthest corner, so a face buried under the floor is either wholly
hidden by the cell or wholly in front of it. PSX mode links the meshes the same way
([the draw order on the field](../renderer-port/link-order.md#the-field-sorts-by-each-primitives-link)).
The clean rasteriser depth-tests a mesh per pixel, so the near edge of a buried face
passes the test against the bucket even where retail's slot puts the whole face behind.

`bylon`'s fan pits are an example. Pack mesh `82` is a box whose top, the grate, lies on
the floor plane and whose walls run 96 units under it. In the dialogue shot at the east
fan room (`P2[7]`, Gala's report), the clean rasteriser drew the pit's inner side walls
over the floor as spikes under the grate's corners, and the grate looked raised off the
floor. PSX mode, like retail, draws it flush.

Both hosts therefore stage a per-frame word through one kernel,
`engine-world-views::field_view_window::field_ground_drop`. It is `None` off the field,
and at retail's angles under PSX rasterisation: `F3` off, and a battle frame, a scripted
shot, or the follow camera with the drag / tilt / zoom knobs at identity, at any
distance preset (`crop_framing` other than `Free`). On any other field frame, every
clean-raster frame included, it is `Some(FREE_VANTAGE_FLOOR_DROP)` (`8` units,
`engine-scene::field_ground`). Under a drop:

- a **flat** far-bucket or sorted cell is depth-tested as the plane `8` units
  below it, along each pixel's own ray (`field_ground::dropped_floor_w`): an
  eye `h` above the floor meets that plane `(h + drop) / h` times as deep, a
  factor constant over the cell, so the corners' depths interpolate exactly.
  The shaders recover the eye from the draw's own matrix (`eye_of_matrix` /
  `eyeOfMatrix`). `conc`'s shadow strips, six units down, still paint over the
  floor; a mesh buried deeper is hidden;
- a **sloped** far-bucket cell is depth-tested as the level plane `8` units
  beyond its corner farthest from the eye (`field_ground::dropped_floor_ref`):
  the ray through each corner meets it `(h + drop) / d` times as deep, `d` the
  corner's distance from the eye's height, and a plane is affine in `1 / w` on
  screen, so the corners' depths again interpolate it exactly. A cell rising a
  cliff's height between tiers (`town01`'s `(30, 38)` by the cave mouth) is
  tested as its foot's floor, so the cliff face recessed behind it still
  paints over it;
- a **sloped** sorted cell keeps its own per-pixel depth.

The near and the far side of a rise often have the same lowest level, so one ray through
both meets one plane and their depths would tie. Each dropped cell therefore keeps
`1/512` of its inverse depth as its own (`FREE_VANTAGE_FLOOR_OWN`): the nearer side is
drawn, and the plane moves by a small fraction of the `8` units.

No far-bucket cell keeps the far slice under a drop. If a sloped cell stayed there while
the flat cells around it took real depth, every flat cell and mesh behind it would draw
over it. `town01`'s plateau cell `(32, 23)`, a 32-unit ramp, showed this. The beach 192
units below it (its flat cell `(35, 17)` and the rock pile on it) appeared through the
ramp as a pale quad with a dark hole beside the player whenever the camera looked past
it toward the sea (player at `(30, 22)`, orbit `2.7`, tilt `-0.5`).

The default `Far` preset keeps the buckets under PSX mode because PSX mode links the
meshes per primitive there too, and a dropped floor does not mix with a linked mesh. The
floor is tested per pixel and the primitive at its one link depth, so the floor is drawn
wherever its pixel is nearer than the primitive's mean. A flat sheet lying on far-bucket
ground then shows the ground over its near half. `town01`'s tide is an example. The tide
strips are placed objects on the beach's far-bucket cells (object words `0x102C` /
`0x103C`, no sort bit), and with a dropped floor they drew as stripes of sand across the
sea, one per strip, as the tide rolled. `jou`'s water did the same. Retail paints the
sea whole over the beach, as the far bucket implies (a PCSX-Redux walk from
`town01_tetsu_topic_prompt` frames the tide edge as one wavy line).

The reverse also applies. A PSX field frame that takes the drop (a swung, tilted or
wheeled camera, `F3`) does not link its meshes, and they depth-test per pixel as a clean
frame's do (`field_view_window::field_prim_link_order_under`, which both hosts read for
`Renderer::set_field_prim_order` and the page's `meanDepth` words). Such a frame also
keeps the clean mode's near shift. Natively that is the `flags.w = -32` word, which no
link word equals (a draw's own word is `-1..=-16`, an entry-linked one below `-64`). On
the page it is the near word marked with bit `16` (`meanDepth` `23`), which no link word
uses.

Natively the word is in the scene-lights block (`Renderer::set_field_ground_drop`,
`ground_drop_param` in the WGSL); the play page stages it as `u_ground_drop`
(`play_render_ground_drop` -> `setGroundDrop`). The retail-compare corpus
frames at retail's vantage under PSX mode, so its frames keep the buckets. Pins:
`the_dropped_floor_depth_agrees_on_both_hosts` (`engine-render`
`tests/vertex_law_parity.rs`), `the_ground_drops_only_off_retail_vantage_on_the_field`,
and the disc-gated `town01_plateau_ground_holds_against_the_beach_at_every_yaw`
(`tests/field_ground_drop_sweep_disc.rs`), which runs the ground around that
spot through the native vertex stage at every yaw of the follow camera and
fails when a cell farther along a pixel's ray wins the pixel.
The play window reproduces a swung view with `LEGAIA_CAPTURE_FIELD_KNOBS=orbit,tilt,zoom`
(and a spot with `LEGAIA_START_TILE=x,z`) on a capture run, and `LEGAIA_DIAG_NO_GROUND_DROP` stages the buckets
from any viewpoint.

<a id="no-draw-channel-is-gated-on-object-grid-bit-0x0800"></a>

## Object-grid bit `0x0800`

Bit `0x0800` marks a **kind-2 tile-trigger** cell (the elevation override `FUN_80017BEC`
stamps as `0x200 << kind`). Retail has no ground channel keyed on it. The search space
is small enough to check completely:

- Of the 84 images with a static base (`SCUS_942.54` plus the 83 mapped
  overlays), only eight contain an instruction form that can reach the
  field-env pointer at scratchpad `0x1F8003EC` - the direct
  `lw rY, 0x3EC(rX)` or the `ori rX, rX, 0x314` + `lw rY, 0xD8(rX)` pair -
  and only PROT 0900 and PROT 0901 are per-cell render passes.
- Each of those two has exactly one `andi rt, rs, 0x800` (`0x801F78B8` in
  0900, `0x801F7244` in 0901), and both read an **object record's** `+0x12`
  flag halfword, not a cell word. Both OR `0x10000000` into the argument of
  `FUN_80043390`.
- The libraries' only per-cell passes are this ground pass (gate `0x1000`)
  and the static-object pass at `0x801F756C` (gate `0x2000`).
- In SCUS the sole consumer of cell bit `0x0800` is the floor sampler
  `FUN_80019278` (`0x8001932C` / `0x80019384`, see
  `ghidra/scripts/funcs/80019278.txt`), which returns a height and emits
  nothing.

A live run confirms the test. In a `teien` field-run frame (`teien_field_run` in
[`scenarios.toml`](../../../scripts/scenarios.toml), probe
`scripts/pcsx-redux/autorun_field_ground_cells.lua`) the pass visits all 1536 window
cells and emits **370** packets: every visited cell with `0x1000` emits, no cell without
it does, and none of the 42 `0x0800`-only cells in the window produces anything. The
scene's live grid has 451 non-zero cells: 400 with `0x1000`, 53 with `0x2000`, 45 with
`0x0800` and no `0x1000`. Those 45 are a solid `6 x 6` block at tiles
`(40..45, 46..51)`, a ten-cell run along `z = 28` and three cells at `z = 6`, which form
a raised platform plus a step (`edteien` has the same shape and the same 400 / 45
split). The port's `build_walk_heightfield` test matches retail's.

<a id="a-decoration-cell-draws-its-meshs-first-object"></a>

## A decoration cell draws its mesh's first object

The decoration pass `FUN_801F7088` makes one draw call per cell. It hands
`FUN_80043390` the object entry at the model's `+0xC` (`addiu s4, v0, 0xC` at
`0x801F7818`, `jal` at `0x801F78CC`) and has no loop over the model's object
count, so any later object of the mesh is never drawn from a cell. A placed
object is an actor, and its draw walks every object.

Few maps have such a cell. `conc3`'s broken fence at cell `(87, 109)` is a mesh
of two halves of which retail shows one.

The port keeps the scene's models whole, since a placed object can share a
mesh with a cell (`conc2`, `retock`). `field_env::lay_cell_meshes` adds a copy cut
to the first object for each mesh a cell needs one for, and
`field_env::draw_first_objects` points the cells at the copies. Expansion maps
are left as they are.

The overworld's sweep `FUN_801F69D8` hands over the same entry (`addiu s5, v0, 0xC` at
`0x801F7178`, `jal` at `0x801F7254`). Some of `map03`'s mountains carry a sheet of
additive haze as their second object, and only the ones placed as landmarks show it.

<a id="a-decoration-cell-with-record-flag-0x800-sorts-at-its-farthest-corner"></a>

## Decoration record flag `0x800`

The object **record's** `0x800` flag is a different bit from the cell's. The decoration
pass `FUN_801F7088` ORs `0x10000000` into the cell's `FUN_80043390` colour word when its
record has it (`andi v0,v0,0x800` / `lui v0,0x1000` / `or a1,a1,v0` at
`0x801F78B8..0x801F78C8`). The dispatcher keeps the word's top byte at scratchpad
`0x1F800043`, and with its bit `0x10` set every primitive handler links the prim at the
largest of its corner `SZ`s instead of the average (`FUN_80045584`: `lbu v1,-0x2D1(t2)`
/ `andi s3,v1,0x10` / `mfc2` of `SZ0..SZ3` and the max at `0x80045670..0x800456E8`, then
`srlv` by the OT shift).

The light-source Gouraud rows are the exception. `FUN_80044434` and
`FUN_800445B0` (group flags `0x14..=0x17`) run `AVSZ` and never read
`0x1F800043`, so their primitives link at the mean in a draw whose other
primitives link at the farthest corner. The flat light-source rows
(`FUN_8004409C`, `FUN_8004423C`) do read it. `urudre3`'s floor grates show the
difference: the bars are such a row, and they paint over the barrels stored
under them. The port marks these packets by their page word
(`psx_blend::tsb_links_at_mean`) on both hosts.

The flagged cells are mostly large slabs: `koin1`'s overhead boards over the
Sol Tower lobby (meshes `96` and `106`, records `0x813` / `0x817`),
`taiku2`'s throne dais and steps (`0x812`), cells in `town01` and `teien`.

The port applies the rule in PSX mode through `DRAW_ORDER_FAR_CORNER`, with the rest of
the field's linking
([renderer-port](../renderer-port/link-order.md#the-field-sorts-by-each-primitives-link)).
