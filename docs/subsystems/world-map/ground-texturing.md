# World map: ground texturing and water

Part of [the world map subsystem](../world-map.md): how each ground tile picks its texture and
colour, how the water animates, and two debug overlays of the port.

## Ground texturing

The walk view's ground is a field of **`POLY_FT4` (cmd `0x2C`) textured quads, one `32x32`-texel
quad per cell** in a window around the player, drawn row by row. The emitter is `FUN_801F89B8`
(PROT 0901), `jal`'d from `0x801F733C` at the end of `FUN_801F69D8`. It links each cell at OT
bucket `(max corner SZ >> 5) + 14` of `*0x1F8003F4` (`0x801F8DC8..0x801F8E20`), the table the fog
sheets link into
([`field-ambient-fx.md`](../field-ambient-fx.md#closing-the-draw-order-flat-per-primitive-terrain-depth)).

### Which cells are drawn

On the overworld every cell of the window is drawn, with its record taken from
`cell & 0x1FF` (`0x801F8BA0`). Unlike PROT 0900's pair of field emitters, this emitter
does not test the `0x1000` bit. The port selects overworld ground cells by the same rule
(`GroundCellGate::TerrainRecord`, chosen by `Scene::walk_heightfield` for the three
`mapNN` scenes and by the world-overview viewer). This adds the cells that lack the bit
but whose record has a terrain page: two on `map01`, one each on `map02` and `map03`. A
cell whose record has no terrain page would texture from VRAM page `(0, 0)`, the display
area; the port skips those (`map01`'s zero-word border row and a handful of decoration
cells per kingdom).

In a town the object grid decides. In a Rim Elm field capture every on-screen `0x1000`
cell has a ground quad, no on-screen `objcell == 0` cell has one, and all quads use
their record's `+0x14` / `+0x15` / `+0x16`. A floor cell with no object record has no
ground quad in retail; its surface is an **env mesh** (the pack meshes the `+0x10`
records place over it). A port that selects ground cells from the collision grid emits
quads retail never draws; they sample empty atlas space and are discarded. A missing
mesh over such cells shows as the clear colour; see the mesh-id rule in
[`field-locomotion/engine-port.md`](../field-locomotion/engine-port.md#environment-geometry).

### Texture selection

Each cell's texture comes from its object record:

| record byte | meaning |
|---|---|
| `+0x14` | `8×8` atlas **tile** index (`u = (id % 8) × 32`, `v = (id / 8) × 32`); `0..63` |
| `+0x15` | PSX **`tpage`** word - the terrain VRAM page (= terrain type) |
| `+0x16..+0x18` | PSX **`clut`** (CBA) word (`r[0x16] | r[0x17] << 8`) |

Observed `+0x15` pages: `0x1A` fb `(640, 256)` **grass**, `0x0C` fb
`(768, 0)` **mountain / rock** (a full `8x8` atlas), `0x1B` / `0x1C` fb
`(704 / 768, 256)` **water**, `0x0B` fb `(704, 0)` **forest / coastal**, with
a family of CLUTs per page in VRAM rows `495..509`. Grass cells use `+0x14`
values in the top-left `3x3` block of the atlas.

The rule is verified against the retail prim pool
(`scripts/ghidra-analysis/analyze-walk-ground-tiles.py --verify-rule`). Aligning a quad run's tile
sequence to the walk `.MAP`'s `+0x14` grid matches exactly, and on the aligned cells tile / page /
clut equal the record's bytes for 100% of cells across mountain and coast captures.

Within each cell's rect, **U runs along +X / col**, and **V is flipped relative to +Z / row**: the
low-Z corner takes the tile's bottom texel row. `(c, r) -> (u_lo, v_hi)`,
`(c, r+1) -> (u_lo, v_lo)` for about 96-100% of cells on every terrain page (the rest is
projection edge noise). Baking V the other way mirrors every tile in place, which breaks
directional transition tiles (coastline sand, ridge faces).

The port's `build_walk_heightfield` bakes the per-cell tile UV (`+0x14`) into
`WalkHeightfield::uvs` and the per-cell `[clut, tpage]` (`+0x15` / `+0x16`) into
`WalkHeightfield::cba_tsb`, so one ground mesh samples all pages. `GROUND_ATLAS_TPAGE` / `_CLUT`
remain as the grass fallback for cells whose record carries no terrain run. Pin:
`crates/engine-scene/tests/field_ground_surface_disc.rs`.

### Distance haze on the ground

Far ground fades toward a fixed colour one past white. The emitter loads the colour word at
scratch `0x1F800398` into `RGBC`, sets `IR0 = max(SZ1 - 0x5000, 0) >> 3` from the depth of the
corner `(x1, z0)` (the first vertex of the column step's second `RTPT`, `0x801F8BA8`), runs `DPCS`
(`0x801F8D7C..0x801F8DBC`) and stores the result. The colour is `128 + ((SZ1 - 0x5000) >> 8)` on
the neutral base, saturating at `SZ1 = 0xCF00`.

- **Far colour.** The caller sets it in code: `FUN_801F69D8` calls
  `SetFarColor(0x100, 0x100, 0x100)` (`FUN_8005B7D8`, `jal` at `0x801F729C`, three `ctc2` of the
  arguments `<< 4`) after the decoration loop.
- **Base colour.** `FUN_80026CE4` rewrites the word at `0x1F800398` every frame from `0x8007B7B0`
  under command byte `0x2C` (`0x80026D38..0x80026D60`). Every catalogued overworld state holds
  `0x808080`, and no scene script carries the field-VM write to it (`4C 10`).

A PCSX-Redux capture on `karisto_sol_pre_encounter`
(`scripts/pcsx-redux/autorun_overworld_ground_far_colour.lua`) reads
`RFC = GFC = BFC = 0x1000` and `RGBC = 0x2C808080` at every hit, and the
`DPCS` arithmetic reproduces every logged packet colour from its `SZ1`. On
`keikoku_chest_preload` the grass ground packets hold `0x808080` up to bucket
676 and climb to about `0x9F9F9F` by bucket 950 (a bucket keys the farthest
corner while `IR0` reads `(x1, z0)`, so bucket fits read low).

Port: `engine-field::overworld_ground_cue` holds the arithmetic and the capture
rows; the mesh vertex stages apply it per cell from the flat-depth corner
references (`overworld_ground_cue` in `engine-render`'s VRAM-mesh WGSL,
`overworldGroundCue` in the play page's GLSL).

### Distance haze on decorations

Every prim of a decoration fades toward `0xD0` by one value computed from its origin, while the
ground under it fades by its own corner. Before each `jal 0x80043390` (`0x801F7254`) the sweep
loads the object's composed translation into `TR` (`0x801F71E0..0x801F71F4`) and forms the
dispatcher's arguments:

- The third argument comes from its `TRZ` (`s1 + 0x40`):
  `IR0 = min(max(TRZ - 0x5000, 0) >> 3, 0x1000)` (`0x801F7200..0x801F7220`).
- The second is `0x00D0D0D0` (`0x801F7218..0x801F7254`), raised to `0x40D0D0D0` when the record's
  `+0x1E` byte is set and OR-ed with `0x10000000` when its `+0x12` carries `0x800`
  (`0x801F7224..0x801F7250`).

`FUN_80043390` turns a non-zero third argument into the far colour (the low three bytes `<< 4`,
`& 0xFFFE`, into `RFC/GFC/BFC` at `0x800434B0..0x800434D0`) and stores the argument at scratch
`0x1F800038`. On the overworld path it indexes the PROT 0901 table `0x801F8968` by kind alone,
never adding the bank (`0x800435E8..0x80043600`), and the 0901 handlers load that word into `IR0`
right before their `DPCS` (kind 13: `lwc2 IR0, -0x2dc(t2)` at `0x801F7A44`, `dpcs` at
`0x801F7A50`). All eight leaves (`0x801F7644..0x801F8690`) run that load.

A near object (`TRZ <= 0x5007`) passes `IR0 = 0` and the dispatcher skips the far-colour setup.
The `+0x1E` / `+0x800` bits raise `a1`'s top byte, which makes the dispatcher OR `1` into `a2`
(`0x800433C0..0x800433CC`). That is under one colour step, and it is not modelled. Placed
landmarks are not drawn by this sweep and take no cue from it.

Port: `engine-field::overworld_ground_cue::decoration_draw_cue` turns the draw
origin's clip `w` (times the frame's `clip.w`-to-`SZ` factor) into a far
colour and `IR0`; each host stages it as a per-draw constant on the
decoration draws only - the native window from `world_map_deco_start`, the
play page from `field_decoration_start` (`overworldDecorationCue` in
`site/js/webgl-tmd.js`). Off the overworld's own cameras the factor is `0`.
`LEGAIA_DIAG_NO_DECO_CUE` drops it on the native window.

### Shared texture page

The mountain page is also used by battle characters, so a port must not upload both. `0x0C` = fb
`(768, 0)` is also where a scene block's battle-side character pages land: two `64 x 256` pages at
`(768, 0)` and `(832, 0)` carried by a `scene_tmd_stream` entry of the block. A VRAM pre-pass that
sweeps a whole CDNAME block for TIMs uploads them after the scene's own atlas, and the ground then
samples character texels (Jeremi renders a grid of grey tiles, Mt. Dhini a vine pattern). The
source and the build rule are on
[`pochi.md`](../../formats/pochi.md#the-stale-scratch-hazard-belongs-to-the-next-entry);
regression `crates/engine-scene/tests/field_ground_texture_pages_disc.rs`.

<a id="the-slot-5-clut-walk-table"></a>

## Water and CLUT animation

### CLUT-walk table

Retail animates the water by rewriting its palette every few game ticks. The water tile is a 4bpp
texture at fb `(768, 256)` whose CLUT row is at fb `(0, 506)` (CBA `0x7E80`), and seven more
shoreline / terrain shimmer cells are rewritten with it. The operands come from the kingdom
bundle's **slot 5** (the type-byte `0x06` slot of PROT 0086 / 0245 / 0392): an LZS-compressed
516-byte **CLUT-walk animation table**, byte-identical across the three kingdoms. Format (parser
`legaia_scene_formats::clut_walk`):

```text
[u32 count = 8][u32 entry_offsets[8]]
per entry:  [u8 kind = 1][u8 nframes][u16 cumulative_size][u16 dest_x][u16 dest_y]
per frame:  [u8 0][u8 hold_vsyncs][u16 0][u16 src_x][u16 src_y]
```

At scene load the asset-type dispatcher `FUN_8001F05C` case 6 installs the decoded table at
`DAT_8007B7C8`. Field init `FUN_801D6704` spawns one actor per entry via `FUN_80024CFC`, each with
its own accumulator (actor `+0x68`, set to `100` so every entry's first copy fires on the first
game tick, and all eight share one epoch).

`FUN_8001ADA4` **case `0xB`** steps each actor. `acc += dt` per game tick (`dt` = the frame-step
byte `DAT_1F800393` that `FUN_80016B6C` rewrites; overworld `3`, towns `2`), and on
`acc >= hold_vsyncs` it emits a libgpu `MoveImage` of `RECT{src_x, src_y, 16, 1}` onto
`(dest_x, dest_y)`, **resets `acc` to zero** (live traces show constant intervals), and advances
the frame index with wrap-around. The real interval is `ceil(hold / dt) * dt` vsyncs.

| Dest cell | Frames | Hold | Source |
|---|---|---|---|
| `(0, 506)` ocean head | 18 | 8 | row 505, `x = 0..208` in 16-px steps with a 128/144 ping-pong x3 mid-cycle; every 9 vsyncs at `dt = 3`, cycle 162 vsyncs |
| `(0, 508)` | 4 | 6 | row 504 |
| `(16, 508)` | 4 | 8 | row 504 |
| `(16, 506)` | 7 | 48 then 12 | row 503 |
| `(32, 506)` | 7 | 10 | row 502 |
| `(32, 509)` | 4 | 20 | row 501 (`x = 0, 16, 32, 16`) |
| `(32, 508)` | 4 | 6 | row 498 (the script-faded park cells) |
| `(48, 500)` | 4 | 6 | row 498, `x = 160..208` |

The cycle is live-verified on all three kingdoms
(`crates/parity/tests/world_map_ocean_clut_live.rs`); `clut_walk_real`
pins the entry set against all three bundles. A ten-state `map01` capture
census agrees: every animating column falls inside a destination cell, and
row 507, which no entry targets, is static. Row 508's `[32..47] == [0..15]`
mirror on `map01` is strip content, not a second writer.

### Source palettes in VRAM

The source palettes are stored in VRAM rows 498 / 499 / 501..505, loaded as raw CLUT-block records
in the bundle's slot-0 TIM_LIST (`[u32, u32]` prefix + a bare TIM CLUT block, no TIM magic;
`clut_walk::park_strips` locates them). `map01` ships the full six-record set plus TIM CLUTs for
rows 500 / 501 / 508. **`map02` / `map03` ship only rows `{501, 503, 505}`** and keep rows 498 /
499 / 502 / 504 from the Drake upload. `map01` is always the first world map, and the resident
Sebucus / Karisto captures hold `map01`'s bytes on those rows.

### Port of the CLUT walk

`legaia_engine_scene::clut_walk_anim::ClutWalkAnim` is the one stepper both hosts and the
field-scene viewer run. `install` resolves the table (the kingdom's slot 5 on an overworld, the
scene bundle's type-6 table on a field scene), loads the source rows, and adds the Drake rows the
scene's own bundle lacks. All eight entries run as independent accumulators with the retail
semantics, and each fire is a CPU-VRAM 16x1 `move_image` and re-upload.

The walkers step in retail's draw walk, once per drawn frame by that frame's step. The
world counts one step for each frame it draws (`World::clock_clut_walk`, and
`World::pace_map_display` under the map display), and each play host collects the
counted steps with `World::take_clut_walk_steps`. The sea therefore stops when no frames
are drawn, and keeps moving under the
[map display](map-display.md#what-moves-under-the-display).

A single-cell ocean-head cycle (`legaia_scene_formats::ocean`) is the fallback for a bundle
without a parseable slot 5, which no retail bundle is. The VRAM parity oracle excludes the
destination cells for world-map scenes (`vram_oracle::WORLD_MAP_CLUT_CYCLE_CELLS`).

<a id="script-driven-clut-fades"></a>

### Palette fades from scripts

Scripts can also fade single palette cells, with the MAN op `4C 61`. Two field-overlay handlers
emit these fades:

- **`FUN_801E4C58`**, the field-VM `0x4C` n6 sub-`0x61` emitter. With the `+0xD` frame count zero
  it is a one-shot 16x1 CLUT-cell write whose coordinates are script operands (source `(x, y)` at
  instruction `+5`/`+7`, destination at `+9`/`+0xB`, read via the misaligned-u16 helper
  `FUN_8003CE9C`). Non-zero source-y enqueues a `MoveImage` cell copy; zero source-y replicates
  the `+5` halfword as a flat BGR555 colour across all 16 entries and `LoadImage`s it. A non-zero
  `+0xD` spawns the cross-fade actor (descriptor `DAT_801F2918`).
- **`FUN_801E4794`**, the multi-frame **cross-fade** (installed via the `[0xFFFF0000][handler]`
  descriptor records at `0x801F291C+`). It captures two 16-colour cells (`StoreImage` of `+1`/`+3`
  and `+5`/`+7`), precomputes per-entry per-channel deltas `(B - A) / frames` (`+0xD`),
  accumulates `delta * dt` each game tick (`dt` = `0x1F800393`), and `LoadImage`s the repacked
  cell to `+9`/`+0xB`. `+0xD` is therefore in **vsyncs**. On `counter >= frames` it `MoveImage`s
  cell B (or flat-fills) onto the destination, frees the scratch, and clears the spawning script
  context's halt bit (`*(ctx+0x94)+0x10 &= ~0x400`).

Port: `legaia_engine_field::clut_fx` (arithmetic) + `World::step_clut_fx` (the
VRAM driver), fed by the `spawn_clut_cell_fx` field-VM host hook.

`map01`'s field MAN holds exactly eight `4C 61` ops, all on row 498: four
one-shots (`frames = 0`) copying cell `(112, 499)` onto `(0/16/32/48, 498)`,
and four cross-fades (`frames = 0x80` = 128 vsyncs) fading those cells back
toward `(112, 499)` (`man_field_scripts::scene_clut_cell_fx`, pin
`map01_clut_fx_disc`).

A third CLUT-fade actor is in the same band: **`FUN_801E4D8C`**
(`overlay_world_map_top_801e4d8c.txt`), a fade from one palette row toward a target colour.

1. Its first tick `LoadImage`s one 16x1 CLUT row, decodes each BGR555 entry into three
   8-bit-scaled channel bytes, and precomputes an endpoint:
   `end = base + ((target - base) * frac >> 12)` (`frac`, the target bytes and the duration are
   the data record at actor `+0x90`, read via `FUN_8003CE9C`).
2. Every tick `acc += DAT_1F800393` and, while `acc < duration`, each entry interpolates
   `base + (end - base) * acc / duration` per channel and `StoreImage`s the row.
3. On `acc >= duration` it repacks from the endpoint bytes, frees the scratch and sets flag bit
   `0x8`.

The port keeps two retail quirks: the endpoint uses a **logical** shift over a possibly-negative
product, and the per-tick term an **unsigned** `divu`. Port (arithmetic):
`legaia_engine_field::clut_fade_actor::ClutBlendFade`.

Both families end in the statically-linked libgpu (`MoveImage` `FUN_80058490`, which patches the
static 5-word GP0 packet template at `0x80078DFC`; `LoadImage` `FUN_800583C8`; `StoreImage`
`FUN_8005842C`). The walk operands are slot-5 data and the fade operands are MAN script operands,
so no `y = 506/508/509` rect constant exists in any code image.

<a id="rendering-the-placed-entities"></a>

## Entity markers (debug)

The port can draw a **marker** over each overworld entity for debugging. The landmarks,
decorations and scene actors themselves are drawn as meshes, as in retail.

[`world_map_markers::world_map_entity_markers`](../../../crates/engine-world-views/src/world_map_markers.rs)
returns one `WorldMapEntityMarker { world_pos, kind }` per installed entity
with a position (`WorldMapEntityKind`: Portal / Npc / EncounterZone); the
marker `y` is the player's current plane.
[`world_map_player_marker`](../../../crates/engine-world-views/src/world_map_markers.rs)
returns the player's position and heading.

One kernel draws them for both hosts,
[`engine-world-views::world_map_markers`](../../../crates/engine-world-views/src/world_map_markers.rs).
Each entity is a kind-coded upright post plus a base cross (portals cyan,
NPCs green, encounter zones red); the player is a taller white-yellow post
with a facing tick, drawn only while the party leader's mesh is missing. The
kernel projects every segment through the resolved frame's
`camera_frame::frame_vp` and emits one-pixel-wide quads on the 320x240 display
for the shared screen-primitive pass (`screen_prim::world_map_marker_prim`).

The entity markers are off by default (`WorldToggles::overworld_marker_overlay`;
`LEGAIA_WORLD_MAP_MARKERS=1` on the native window), because retail draws nothing over a town
entrance. The player's stand-in marker does not depend on the toggle.

Under the walk camera each marker quad stores the scene depth of its corners
(`MarkerQuad::depth`, sampled `DEPTH_PULL` units toward the eye), and both hosts
depth-test it against the terrain. `screen_prim::FLAG_DEPTH_TESTED` marks the vertex.
The native overlay maps its depth through the scene pass's reversed-Z remap, and the
page writes it to `gl_Position.z`. The overworld fog sheets use the same flag. The
top-view debug camera draws markers over everything.

<a id="slot-4-inspection-overlay"></a>

## Slot-4 paths (debug)

The kingdom bundle's slot 4 is the scene's **actor animation bank**, an asset-type-`0x05` ANM
container whose 8-byte entries are per-(frame, object) rigid transforms
([`world-map-overlay.md`](../../formats/world-map-overlay.md)). It carries no geometry. It is
decoded onto `SceneResources::world_map_slot4` for every `SceneLoadKind::WorldMap` scene.

With `LEGAIA_WORLDMAP_SLOT4=1`, `play-window` draws
`legaia_scene_formats::world_map_overlay::translation_path_segments`, one polyline per (clip,
part) through the decoded 12-bit translations, as a debug line list about the world origin (the
paths are object-local). `wireframe_segments_3d` plots raw `i16` field pairs straddling the
entries' packed nibble boundaries. It is a byte-diffing aid and not geometry, and the web-viewer's
`slot4_wireframe_{lines,points,bounds}` exports serve the same inspection role.
