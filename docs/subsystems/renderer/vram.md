# Renderer: VRAM emulation in the port

Part of [the renderer](../renderer.md): the targeted VRAM upload and the engine-side shared blocks.

`crates/engine-render` emulates a 1024x512 R16Uint VRAM page so the per-prim CBA / TSB
selectors and the 4 / 8 / 15bpp + CLUT decode run in a fragment shader, as on the
console. What a draw reads out of that page is the subject of
[`shading.md`](../shading.md); this section describes how the page is filled.

CLUT data is spread across PROT entries: many meshes reference CLUT rows that are in
different entries from their TMD. Engine scene loads resolve that from the disc with no
hand-supplied directory. `SceneResources::build_targeted` walks the scene's own entries
plus the shared and boot-resident blocks
([below](#engine-side-targeted-upload--shared-blocks)). The asset-viewer's
`--vram-extra-dir` is a viewer flag for browsing extracted `tim_scan/` dirs not tied to
a CDNAME scene; `engine-core` never reads it
([`asset-loader.md`](../asset-loader.md#clut-data-scattering)).

## Targeted VRAM upload

A single PROT entry can contain hundreds of TIMs. Uploading all of them overwrites
regions another mesh references as its CLUT row, and the paletted decode then reads
image pixels as palette entries, which looks like rainbow noise.

The asset viewer and the `tmd` CLI go through
`legaia_tmd::vram_targeted::build_vram_targeted`. For every TIM the image
block and the CLUT block are decided **independently** against the
prim-target rectangles of the current TMD, so a TIM can contribute one
block, both, or neither.

`psx_tim::vram::Vram::prim_texture_status` then classifies each prim's
`(cba, tsb, uv)` lookup as `Ok` / `MissingClut` / `MissingTexturePage`. The
viewer drops bad prims at mesh-build time; the CLI can say why. The same
filter runs in engine scene loads through
`ResolvedTmd::build_filtered_vram_mesh`.

A page is missing when **no upload wrote it**, never because it reads zero. A 4bpp word of `0x0000` is four index-0 texels, drawn in palette entry 0, and some scene textures keep a plain patch of them: `nilboa`'s sky dome colours the panels beside its clouds from one. `Vram` keeps a written bit per cell for this test (`region_written`).

<a id="a-clut-rows-width-says-nothing-about-a-prim"></a>

### CLUT row width

The status enum keeps a `ClutDepthMismatch` variant (and the diagnostics keep its
`depth_mm` / `DEPTH MISMATCH` column), but nothing produces it and the count is always
zero. The width of a CLUT row does not show whether a prim's palette is valid. A 4bpp
`CBA` addresses 64 distinct 16-entry palettes on a row (`(cba & 0x3F) * 16` spans
`0..=1008`; 8bpp has four 256-entry palettes), so a densely packed row can legitimately
be populated across all 1024 pixels, and the GPU reads only the entries at the prim's
own `CBA`. `MissingClut`, which reads exactly that window, is the correct test. Some
scenes do pack rows that densely: every primitive of `town0b`'s placed house at tile
`(37, 42)` samples row 491.
`crates/engine-scene-host/tests/scene_clut_row_packing_disc.rs` asserts both that the
house keeps its prims and that the row is packed past 256 pixels.

## Engine-side targeted upload + shared blocks

`SceneResources::build_targeted` is the engine-side mirror of the targeted
path. It parses every TMD in a scene, collects the union of all prim-target
rectangles (CLUT rows + texture-page UV bounding boxes), then walks every TIM
and decides per block whether to write it. The TIM scan covers raw entry
bytes and any LZS-decompressed sections (`legaia_container_formats::tim_scan::scan_entry`),
so bundles that pack their TIMs inside an LZS container need no fallback.
`SceneHost::enter_field_scene` calls it with the field shared blocks by
default; `SceneResources::build` / `build_with_shared` remain for tests and
unfiltered diagnostic uploads.

### Upload order

Later writes replace earlier ones, so the layers are uploaded in retail's
boot-then-scene order:

1. **The boot-resident system-UI bundle** - `prot::timpack` at raw PROT TOC
   entry 0 (CDNAME `init_data`). `legaia_ui_formats::system_ui_bundle` parses raw
   TOC entries 0/1 (20 + 1 members, including six bare
   `(960, 456..462, 256, 1)` row-patch members that overlay the atlas image)
   with the flat-strip CLUT semantics of the per-TIM uploader
   `FUN_800198E0`. Only raw entry 0 is uploaded
   (`upload_boot_resident_to_vram`): raw entry 1 is the GAME OVER overlay's page
   ([`boot.md`](../boot.md#the-loader-fun_801cecd0)). Row layout:
   [`npc-palette.md`](../../formats/npc-palette.md#boot-resident-strip-band-rows-510511).
2. **The shared CDNAME blocks**
   [`FIELD_SHARED_BLOCKS`](../../../crates/engine-scene/src/scene_resources.rs)
   (`init_data` + `player_data`) - what retail keeps resident across field
   transitions.
3. **The scene's own TIMs**, in two passes
   (`build_vram_targeted_from_buffers`): first every useful **image** block
   (overlaps a mesh's texture-page region and does not overlap another
   mesh's CLUT row), then every useful **CLUT** block (overlaps a mesh's CLUT
   row), unconditionally.

The collision policy is only the image-then-CLUT order. PSX games routinely place
palette rows on the bottom of texture pages, so a CLUT row that overlaps another mesh's
UV rectangle is normal: `town01`'s character TMDs have a 256-pixel palette at `y = 479`
inside a scene mesh's texture-page rectangle, and suppressing CLUT uploads on such an
overlap drops 388 prims as `MissingClut`.

<a id="where-the-players-data-comes-from"></a>

### Source of the player's data

`player_data` (PROT 876) is a streaming file (VAB + an empty `TIM_LIST` + a SEQ trailer)
and contains neither the character meshes nor their textures. Both come from
**PROT 0874**: §0 is the 5-TMD character mesh pack that populates `DAT_8007C018[0..4]`,
and §2 is the field-character texture pack whose entries 1/2/3 are the Vahn / Noa / Gala
atlas pages at texpage `(832, 256)` with per-character CLUTs on row 478. They do not
come from PROT 876 at `fb=(768, 0)` with CLUT `(0, 500)`. See
[`character-mesh.md` § Textures (field form)](../../formats/character-mesh.md#textures-field-form)
and [`world-map-overlay.md` § Disc-side source of
`[0..4]`](../../formats/world-map-overlay.md#disc-side-source-of-04).

<a id="render-set-vs-parity-set"></a>

### Render set and parity set

The targeted upload writes only the texture
bytes the current meshes sample, which keeps the prim filter and the uploaded
set consistent. The retail field loader DMAs **every** scene TIM. The VRAM
parity oracle reproduces live VRAM, so `BuildOptions { upload_all_tims: true }`
switches `build_targeted` to `build_vram_full_layered`: every parseable
collected TIM is written to its header destination - images first as
sequential DMA, then CLUTs with merge-zeros to preserve the row-479 palette
split. On `town01` that takes oracle coverage from about 4% (targeted) to
about 38% of the runtime texture region, with engine-only texels falling
from about 11.5k to about 250. The flag defaults `false`.

<a id="kingdom-overworlds-overwrite-clut-zeros"></a>

### CLUT zeros on the overworlds

An overworld's slot-0 atlas is a known, ordered DMA list, and retail's `LoadImage`
replaces every word of each CLUT block, transparent zeros included. After the merge pass
the build re-writes the atlas's CLUT blocks in pack order, so the last write stays.
Under merge-zeros alone a boot-resident `init_data` row survives beneath a kingdom
CLUT's entry 0: on `map03` the row-484 slot at `x = 240` (the trees' base quads) keeps
`0x8023`, an opaque near-black, where retail has `0x0000`. Both hosts build the
overworld VRAM through this kernel. Test:
`engine-core/tests/world_map_kingdom_clut_overwrite.rs`.

<a id="the-merge-stops-at-the-shared-block-layer"></a>

### Extent of the CLUT merge

The shared blocks' TIMs (`init_data`) are uploaded before the scene's own and represent
content resident before the scene loads, so the build hands them to
`build_vram_targeted_layered` / `build_vram_full_layered` as a lower layer. A scene CLUT
block replaces every lower-layer word it covers, `0x0000` entries included, as
`LoadImage` does. Scene CLUT blocks still merge among themselves, and a zero never
overwrites a cell the scene layer already owns.

The split keeps `init_data`'s 256-wide row-484 CLUT from surviving under the scene
palettes' transparent entries. Merged, `tower`'s foliage CLUTs at `(192, 484)` and
`(208, 484)` would keep `0x8023` and draw the vine and grass cutouts on dark-brown
cards. The row-484 case covers about thirty field scenes (`town01`, `cave01`, `tunnelb`,
`rayman`, `nilboa`, `bylon` among them, and row 485 on `dolk` / `ropeway`). On the four
with a retail state in the library (`town01`, `dolk2`, `tunnelb`, `cave01`) every word
the split changes equals retail's VRAM. Both hosts build field VRAM through this kernel.
Test: `engine-core/tests/scene_clut_over_shared_layer.rs`.

<a id="the-merge-is-one-rects-race-not-a-rows"></a>

### CLUT merge per rectangle

The merge resolves one conflict that collecting every TIM creates: one palette rect
written by several TIMs. A 16-colour palette laid inside another scene TIM's wider CLUT
block is a palette of its own, and `LoadImage` writes it whole, its transparent entry 0
included. Only a zero of the same rect, or of a slot the later block leaves empty, keeps
the earlier word. `retockin` (Ratayu) uploads an 8bpp TIM whose 256-entry CLUT covers
`(64..320, 485)` with `0x8021` at `x = 80`, then the plants' 4bpp TIM with its palette
at `(80, 485)`, entry 0 `0x0000`. Retail's VRAM has the zero (a row-wide merge would
draw the fronds' cutouts as near-black wedges). Test: `legaia_tmd::vram_targeted`'s
`a_palette_inside_another_scene_block_lands_its_zero`.

### Field static-object placement (town01)

The field static-object table (`FUN_8003A55C`, `legaia_scene_formats::field_objects`)
places 46 environment-pack meshes in `town01`. **45 draw** on the
VRAM-textured path and **1** (pack 31 / obj 315) is untextured and draws on
the colour pipeline; no placement drops for a missing CLUT. Pinned by
`field_object_placement_disc::town01_dropped_placements_split_untextured_vs_missing_clut`.
The rules below hold for every scene.

**The mesh id is the placement record's `+0x10` field** (retail
`FUN_80020F88`), not its position in the pack. The formula `pack = obj_idx - 5` is
wrong: it maps obj 114 to the untextured pack 109, but the record resolves it to the
textured pack 84, and the live battle-scene actor list shows pack 84. The
retail binding pass - both refresh arms, the kind table, the `0x9C`-byte
render-node allocation and the mesh-chain follow-through - is under
[`FUN_80020F88`](../../reference/functions/renderer.md#80020f88) and ported as
`legaia_engine_scene::actor_bind`, which has a unit test of the index rule on
the obj-114 case.

<a id="untextured-props-take-the-colour-pipeline"></a>

#### Untextured props

The VRAM-textured builder skips a prop whose prims have no UVs.
`legaia_tmd::mesh::tmd_to_color_mesh`
builds a `ColorMesh` from those prims (the per-prim colour block: F4 / G3 /
G4 layouts, the `00 01 03 02` quad winding remap, no per-prim normal - see
[`tmd.md`](../../formats/tmd.md#per-prim-color--texture-block)), and the
renderer's vertex-colour pipeline draws them (`scene_color_mesh_pipeline`,
`Renderer::upload_color_mesh`, `Scene::color_draws`) with no VRAM lookup. A
mixed mesh renders both halves at the same placement: the colour mesh is
built unconditionally and is disjoint from the VRAM mesh, because
`tmd_to_color_mesh` skips textured groups.

<a id="some-env-prims-sample-the-boot-resident-page-not-a-scene-tim"></a>

#### Primitives that use the boot-resident page

Pack 74 /
obj 347's four prims sample texture page `(960, 256)` + CLUT `(64, 510)`.
The atlas TIM at `PROT.DAT[0x11218]` supplies the page and, through the
flat-strip upload, the 256-entry strip on row 510; CBA `(64, 510)` selects
strip entries 64..79. The pattern recurs: `rikuroa` env slots 50/51/63 beside
`town01` slots 21/26/74, all CBA `(64,510)` / tpage `(960,256)` 4bpp. Their
UVs sample a small constant mid-grey texel patch (u `0..2`, v `240..242`,
VRAM rows 496..498 of the page) - a way to draw a flat colour through the
textured pipeline. The system-UI bundle is the bottom layer of the upload order
for this reason. The web-viewer full-map path and the VRAM oracles use the same
source, and `vram_oracle_e1` stays byte-exact on
the static masks (the atlas rows that differ at runtime are the pack's own
row patches).

<a id="a-placed-object-draws-at-its-actors-render-scale"></a>

#### Render scale of a placed object

A bound placement is
an actor, and the per-actor draw composes `actor[+0x72]` into the model
matrix whenever it is not `0x1000`: `FUN_8001ADA4` case 5 reads it at
`0x8001B240` (`lhu v1,0x72(s0)` / `li v0,0x1000` / `beq v1,v0`) and otherwise
stores it three times into the scale vector at `0x1F800348` and calls
`ScaleMatrix` (`jal 0x8005B4E8` at `0x8001B288`) on the actor's rotation. The
bind record's spawn prologue sets the word, so the `.MAP` record alone does
not say how big an object draws. `town01`'s horizon backdrop is an example:
pack 85, a `17920 x 9600` plane placed at `(3264, 6744)` behind
partition-0 record 26, draws at `0x400` (a quarter), which is the actor's value
in a retail `first_town_interactive` capture. The port reads the scale
off the object-bind channels once the prologues have run
(`World::object_render_scales`), and both hosts fold it in after the
rotation through `field_env::placed_render_scales`; a zero scale is left to the
check for objects hidden by the story. The scale is baked with the scene's draw
lists, so a script that ramps it mid-scene is not followed. Pinned by
`crates/engine-scene-host/tests/field_object_render_scale_disc.rs`.

<a id="a-placed-object-draws-at-its-actors-angles"></a>

#### Rotation of a placed object

The scene-init sweep copies
the record's `+0x08 / +0x0A / +0x0C` into the actor's `+0x24 / +0x26 / +0x28`
(`FUN_8003A55C`), and case 5 composes those actor words, so a script that
turns the object turns the drawn mesh. Op `0x38`'s simple path writes the
compass entry into the executing context's own `+0x26`, for any kind of actor.
`town0c`'s two exit rocks (partition-0 records 20 / 21) are an example. Once
system flag `0x141` is set, their bind prologues run `38 83 00` / `38 87 00`
and place them at tiles `(22, 46)` / `(27, 45)`. In a retail state their yaw is
then `0x600` / `0xE00`, where the `.MAP` has `320` / `4000`.
The port seeds each object-bind context's angles from its
object (`man_field_scripts::object_script_bind_objects`), lets op `0x38` and
`4C 48` move them, and both hosts turn a placed draw about its origin by the
difference (`World::object_draw_turn_matrices`,
`field_env::turn_placed_model`) before the scripted displacement
(`World::object_draw_displacements`) - one composition,
`field_env::live_placed_model`, which the play page reaches through
`field_placement_live_models`.

<a id="a-placed-object-can-lose-its-map-lift"></a>

#### Height of a placed object

The scene-init sweep places a bound object at `lut[nibble] + y_off`
(`FUN_8003A55C`, `0x8003A640`), but the
field actor tick `FUN_8003BC08` rewrites `+0x16` with the floor sample under
the actor (`FUN_80019278`, `jal` at `0x8003BC98`) on every tick on which the
visibility cull keeps it in view, `+0x10 & 0x20200` is set and `0x20000000` is
clear. A bind prologue sets that class bit with `31 11`
(`CFlag.Set` bit 17). `rikuroa`'s `P0[0]` does, and it binds most of the
summit's props, the sky panorama among them: pack 37 has `y_off = 2080`, and
its actor is at the `-480` floor tier in every retail capture. Both hosts
re-seat such draws through `field_env::follow_floor_placed_draws` over
`World::object_floor_follow_records` when they bake the placed layer. The
sample is taken at the actor's current position and not at its `.MAP` position.
When a script moves such an object, it goes to the floor height at its new
place, so its per-frame displacement is the difference in floor height between
the two
(`World::object_draw_displacements`). `town01`'s record 8 starts on a floor at
`16` and is on one at `-256` during the opening.

<a id="the-tick-samples-the-live-ladder"></a>

#### Floor-height ladder changes

`FUN_80019278` reads the ladder of floor heights at `0x1F80035C`, so when a script
installs a new ladder after the scene has loaded (`4C 9E`,
[script-vm-menuctrl.md](../script-vm-menuctrl.md#nibble-9-floor-height-ladder)), an
object that follows the floor moves with the floor under it. The bake therefore always
takes its sample through the ladder the bound objects were spawned against
(`World::sample_field_floor_height_spawned`, the MAN header's), whenever the host builds
the layer. The follower's per-frame displacement is the remaining difference: the floor
under the actor now, through the live ladder, less the floor under its starting position
through the spawn one.

`rikuroa`'s summit is an example. Its system script installs rung 8 at `-920` (header
`-256`) when the player enters the zone the cave out of `rikuroa2` opens onto. In the
capture of that arrival the cliff with the cave mouth (record `P0[0]`'s object at
`(8768, 4800)`, pack 37) is at `-920`, the player at `-1688` on the kind-2 tile in front
of it, and the two summit chests at `-1912` / `-2296`. With a cliff baked at the floor
height of scene setup, the cliff was at `-256`, and the player and both chests were
drawn `664` units above the ledge. Disc-gated:
`crates/engine-scene-host/tests/rikuroa_summit_ladder_disc.rs`.

<a id="a-scripted-height-is-absolute-not-a-lift"></a>

#### Scripted height

The same sweep stores the starting height `ladder[nibble] + y_off` in the actor's
`+0x16` (`0x8003A62C..0x8003A64C`), so every later write to `+0x16` replaces it. There
are two such writes. Op `4C 42` stores its immediate mirror (`world_y = -value`). The
actor tick, for an actor with `+0x10 & 0x20000000`, stores `-(+0x8E)` ahead of both
floor cases (`0x8003BC50..0x8003BC64`). It leaves such an object at `Y = 0` when its
script never writes `+0x8E`, because the bind clears the slot (`0x8003A8D4`).

The port sets each object-bind context's starting Y from its own object
(`man_field_scripts::object_script_bind_objects`), and
`World::object_draw_displacements` reports the actor's Y **less that starting height**,
since both hosts add the displacement to a draw that already includes it. `suimon`'s
water is an example. Partition-0 records 5..9 raise `31 1D` and set `+0x8E` to
`260..338`, so the sheet under the sluice and the channel upstream of it run inside the
ditch, between the bed (rung 4, `-128`) and the banks (rung 12, `-384`). When the value
was added to the starting height of `-320`, the channel was drawn level with the gate's
lintel.

The same rule moves the fixed-height objects of `concnow` (records 13 / 17 / 37), `jou`
(7 / 8), `deroa` (5), `jagaroom` (18), `taiku` (19) and `station` (31); `chitei2`'s
boulder and `doman`'s record 5 have a starting height of zero and do not move.
Disc-gated: `crates/engine-scene-host/tests/object_seat_height_disc.rs`.

### CLUT-trace + VRAM-oracle diagnostics

Every tool here works straight off `PROT.DAT` + `CDNAME.TXT` (extracted root
or in-place disc image), with no pre-extracted `tim_scan/` tree.

| Command | Reports |
|---|---|
| `legaia-engine info --scene <name> --tmd-stats` | Per-TMD `kept / miss_clut / depth_mm / miss_page` counts |
| `legaia-engine info ... --vram-png` / `--vram-bin` | The engine VRAM as a 1024x512 PNG / raw BGR555 blob |
| `legaia-engine info ... --runtime-vram <bin>` | Per-region pixel coverage against a runtime dump (`mednafen-state vram-dump --out-bin`); `--vram-diff-png` writes the colour-coded diff |
| `legaia-engine clut-trace --scene <name> --disc <bin> [--runtime-vram <bin>]` | Every dropping `MissingClut` prim grouped by `(cba, depth)`, with the PROT entries whose TIM CLUT block covers each missing row |
| `legaia-engine vram-oracle --scene <name> --disc <bin> --runtime-vram <bin> [--diff-png <path>] [--tiles]` | Per-band overlap counts between rebuilt engine VRAM and the runtime dump, plus an optional 64x64-tile breakdown |

- **Diff colours:** greyscale = exact match, blue = both non-zero but
  different, red = runtime-only, green = engine-only.
- **`clut-trace` coverage is by rectangle containment**, because a 256-wide row packs 16
  distinct 16-entry palettes and a CBA's 16-pixel slot is inside a wider supplier block.
  With `--runtime-vram`, "row absent from engine but present at runtime" is an engine
  loader gap. "Absent from runtime too" means the mesh references a CLUT nothing
  uploads, which points to a parser issue or a sub-pack the loader does not walk.
- **The oracle picks its load kind** through `oracle_load_kind`, mirroring
  the live `enter_field_scene` choice: world-map scenes (`map\d\d`) build
  with `SceneLoadKind::WorldMap` so the kingdom bundle's slot-0 terrain atlas
  (opaque to the generic TIM scanner) lands in VRAM. Without it the
  grass / water terrain pages read as a phantom gap
  (`world_map_vram_alignment.rs`).

Standalone-file tools:

- `tmd prims <PATH> --vram-dir extracted/tim_scan/<entry>` simulates the
  targeted upload and adds a per-prim verdict trailer (`-> Ok` /
  `-> MISSING CLUT (row N)` / `-> MISSING TEXTURE PAGE (tpage 0xNN)`).
- `tmd vram-dump <PATH> -o vram.png [--vram-dir ...] [--annotate]` exports
  the post-upload software VRAM as a 1024x512 PNG with optional red CLUT-row
  and green texture-page outlines.
- `asset-viewer tmd <PATH> --no-textures` (alias `--flat-shaded`) suppresses
  the VRAM path and renders bare geometry - for inspecting silhouettes when
  a standalone TMD's palette rows are not among the TIMs supplied.
