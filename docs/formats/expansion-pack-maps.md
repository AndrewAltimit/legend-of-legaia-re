# Expansion-pack maps (`maps/<id>.toml`)

A pack map is a walkable field scene a modder lays out tile by tile, with no
disc bytes in the pack. It borrows its look from a retail **base scene** - the
scene's texture pages, palettes and geometry pack stay on the player's disc and
are named only by coordinate - and supplies everything that makes it a place:
walls, floor heights, props, NPCs, spawns, exits, trigger zones and
encounter zones.

Schema: [`legaia_expansion_format::map`](../../crates/expansion-format/src/map.rs).
Field image builder: [`legaia_engine_scene::expansion_map`](../../crates/engine-scene/src/expansion_map.rs).
Entry and per-tick step: `SceneHost::enter_expansion_map` in
[`engine-scene-host`](../../crates/engine-scene-host/src/scene_host/expansion_map.rs);
zone and NPC runtime: [`legaia_engine_expansion::map`](../../crates/engine-expansion/src/map.rs);
validation: [`legaia_expansion_format::map_rules`](../../crates/expansion-format/src/map_rules.rs);
the detail layer: [`legaia_expansion_format::map_detail`](../../crates/expansion-format/src/map_detail.rs).
Sample: [`packs/sample/maps/genesis_1f.toml`](../../packs/sample/maps/genesis_1f.toml).

## File layout

| Key | Meaning |
|---|---|
| `name` | Display name. |
| `size` | Optional `[width, height]` in tiles; must match `tiles.rows`. |
| `base` | `scene` (a `DiscRef::Scene`), `geometry` (`"none"` or `"keep"`) and `scenery` (include the base scene's animated props, [Disc animation clips](#disc-animation-clips)). |
| `floor_heights` | Up to 16 tier heights, world units, up positive. If empty, the base scene's heights are used. |
| `tiles` | `origin`, `rows`, `legend` - the painter's grid, below. |
| `props` | Placed meshes from the base scene's geometry pack; a prop with a `top` is standable. |
| `npcs` | Field NPCs wearing a retail placement's model, saying pack lines. |
| `spawns` | Named arrival points; the first is the default. |
| `exits` | Tile rectangles leading to a retail scene or another pack map. |
| `triggers` | Tile rectangles that raise a pack event (battle, dialog, quest). |
| `encounters` | Tile rectangles with a pack encounter table. |
| `entrances` | Tile rectangles in retail field scenes that lead into the map. |
| `bgm` | A `DiscRef::Bgm` (sound-test id). |
| `camera` | `"default"`, `"retail"`, `"far"` or `"farther"` (the follow camera's distance presets). |
| `decor`, `scatter`, `edges` | Decorations: any number of meshes a tile, placed one by one, by seeded brush, or along wall edges ([Decorations](#decorations)). |
| `lighting` | Enhanced-lighting mood and placed lamps ([Lights](#lights)). |
| `materials` | Animated texture words: palette cycling, hue cycling, texel scrolling ([Animated materials](#animated-materials)). |
| `ground_motion` | Living ground: tiles whose floor geometry swells, breathes or ripples, with their own entries in the floor-height table ([Living ground](#living-ground)). |
| `fog` | The retail field fog pool over tile regions ([Fog](#fog)). |
| `decals` | Flat textured floor polygons, one by one or by brush ([Decals](#decals)). |
| `emitters` | Particle emitters ([Particles](#particles)). |
| `terrain` | A sculpted floor in place of the tier grid: heights, ground materials, water, horizon ([Terrain](#terrain)). |
| `surround` | The ground beyond the floor's edge: a drop below it and the faces from the edge down to it, with separate regions for pits and water ([Surround](#surround), [Pits and water](#pits-and-water)). |
| `beams` | Soft shafts of light with dust in them, drawn with enhanced lighting on ([Light beams](#light-beams)). |
| `ceiling` | A ceiling over the floor and the chains hung items hang from ([Ceiling](#ceiling)). |

Every coordinate in a map is a **map-local tile** `[column, row]`, counted
from the first character of the first row: the column increases with world `+X`, the row
with world `+Z`. A rectangle is inclusive, `[col0, row0, col1, row1]`.

## The tile layer

`rows` is a list of strings, one character per tile; `legend` maps each
character to a style. A space is void (no floor, every quarter wall) unless it is in the
legend; a row shorter than the widest is padded with void. These two keys are the
whole tile format, so a 2D painter can read and write it directly: the painter's
palette is the legend and its canvas is the rows.

A style is:

```toml
"#" = { label = "wall", walls = "all" }
"h" = { walls = ["tl", "br"] }          # two of the four quarters
"^" = { height = 1, ground = { kind = "texture", tpage = 28, clut = 32576, tile = 0 } }
"." = { ground = { kind = "base_cell", cell = [8, 11] } }
"d" = { ground = { kind = "mesh", index = 4 } }
"W" = { walls = "all", wall = { kind = "box", height = 160, tpage = 28, clut = 32576, tile = 2 } }
```

- `walls` is `"none"`, `"all"`, or a list of quarters. A tile is four `64 x 64`
  sub-cells: `tl` low X / low Z, `tr` high X / low Z, `bl` low X / high Z, `br`
  high X / high Z - top-left to bottom-right in the painter's view.
- `height` is a tier, an index into `floor_heights`.
- `ground` is what is drawn on the floor: a `texture` (one `32 x 32` cell of the
  `8 x 8` atlas on texture page `tpage` through palette `clut`, all in the base
  scene's VRAM), a `base_cell` (the ground texture of one of the base scene's
  own cells, in its field-grid coordinates), or a `mesh` (a base-pack mesh
  stamped on the tile as a decoration cell). No `ground` draws nothing.
- `wall` is a visible object on the tile ([Visible walls](#visible-walls)). It draws only: collision stays `walls`.

<a id="tiers-are-corner-heights"></a>

### Tiers and corner heights

The retail floor is a grid of vertices. The sampler
`FUN_80019278` reads a tile's tier as the height at its **low-X / low-Z
corner** and interpolates across the cell from the four corner tiles' tiers
([`field-locomotion/collision-grid.md`](../subsystems/field-locomotion/collision-grid.md#floor-height-two-models));
the ground mesh is built the same way. A cell is flat only where its four corners have the
same tier, so a raised block of `N x N` tiles is flat over its first
`(N-1) x (N-1)` cells and slopes down along its high-X and high-Z edges. The player walks
on the surface that is drawn. Void tiles take the tier of a
floor neighbour above or to the left, so the map's edges stay level.

## The base scene

The map is entered as an ordinary field entry of the base scene with a
synthetic field layer laid over it. The base scene's VRAM, geometry pack and sound load
as they would for the retail scene, and the map is drawn with them. Its MAN does not:
no entry script, NPCs, object binds, shops or encounter
table of the base scene's run. With `geometry = "keep"` the base scene's own
placed objects, decoration cells and ground draw under the map (a retail room with new
walls and zones); with `"none"` only the map's own ground
and props draw.

### A kept room's floor

Many retail rooms raise no floor through the tier grid at all (the tower
floors' bases `teien`, `taiku2`, `korb3` and `chitei2` hold tier `0` on every
tile): their stairs, daises and terraces stand on cells flagged `0x800` whose kind-2 trigger records give the step
([`field-locomotion/collision-grid.md`](../subsystems/field-locomotion/collision-grid.md#floor-height-two-models)).
The step is built into the room's own meshes, so walking in a kept room
(`geometry = "keep"`) is correct only with these records. The image keeps them: the base map's kind-2 records whose tile is on the pack map go into
the image's trigger block, the copied cells keep their `0x800` bit (a pack
record written over one keeps it), and the floor sampler steps the player
up the retail stair as it does in the retail room.

The step also raises the objects on the tile. A prop, a decoration, a
scattered mesh and a decal on a flagged tile stand on its tier height plus
the record's step at their own position
(`legaia_engine_scene::expansion_map::KeptFloor`), so `offset[1] = 0` is
the floor the player walks everywhere, on a kept room as on a map of its
own. The workbench's map preview shows the result: its `floor` array is each tile's walk
height at its centre and `kept_steps` lists the room's records.

## The synthetic field image

The engine bakes the tile layer into a `.MAP`-shaped image in the layout of
[`field-map.md`](field-map.md) and seats it on the scene; every `.MAP` reader
(collision grid, floor sampler, placements, decoration cells, ground) parses it
unchanged. The image is the modder's layout in the documented format.

| Region | What the map writes |
|---|---|
| `+0x04000` collision grid | Tile `(c, r)`'s tier in byte `(c, r)`'s low nibble; its wall quarters in byte `(c, r + 1)`'s high nibble. Everything off the map is wall. |
| `+0x00000` object records | One record per distinct ground texture, decoration mesh and prop. |
| `+0x08000` object cells | Each tile's record index; the draw flags are derived by the grid-mark refresh. |
| `+0x10000` trigger block | The four-table header chain: empty, except that a kept room has its base map's kind-2 elevation records ([A kept room's floor](#a-kept-rooms-floor)). |
| `+0x12000` fallback window | Zeros (no `.PCH` triggers). |

The one-row shift of the wall nibble is the wall probe's `+2` Z bias
([`field-locomotion/collision.md`](../subsystems/field-locomotion/collision.md#wall-probes)): the
probe reads a point's wall bits from the grid row below the one with its floor nibble, so a wall painted on tile row `r` is stored in byte row `r + 1`.
For this reason the map keeps one free grid row below it (`origin` row plus height
must stay under 127).

The draw flags are derived from the record flags as on a retail map.
`FUN_80017BEC` mirrors flag bit `0x1` into cell bit `0x1000` (draw the ground heightfield)
and bit `0x2` into `0x2000` (draw the decoration or placed object), and clears flag bit `0x1` when the record's `+0x16` countdown is
zero. On a ground record `+0x16` is the palette word, which is never zero for a
real palette, so a textured tile keeps its flag.

| Record | Flags | Fields |
|---|---|---|
| Ground texture | `0x0001` | `+0x14` atlas cell, `+0x15` tpage, `+0x16` clut |
| Decoration mesh | `0x0012` | `+0x10` pack mesh |
| Wall | `0x0012` (`0x0013` on a textured tile) | `+0x10` wall mesh, the tile's ground texture |
| Prop | `0x0016` (`0x0017` on a textured tile) | `+0x00..+0x0C` offset and rotation, `+0x10` pack mesh, the tile's ground texture |

A cell refers to one record, so a prop's record also has the ground texture of its tile,
and a tile can have at most one prop.

## Props

```toml
[[props]]
mesh = { object = 7 }                       # base geometry pack mesh 7
tile = [2, 2]
offset = [0, 0, 0]                          # world units from the tile centre, y up
rotation = [0.0, 45.0, 0.0]                 # degrees; y is the yaw
scale = 0.75                                # uniform; 1 when left out
solid = true                                # close the ground under the mesh
top = 64                                    # standable: a floor 64 units up
footprint = [128, 128]                      # the top's extent, world units
on = "table"                                # rest on that prop's or decoration's top
hangs = false                               # hung or wall-mounted: not on anything
line = "look_urn"                           # dialog.toml line said when it is examined
```

`mesh` takes four forms ([`PropMesh`](../../crates/expansion-format/src/map.rs)):

| Form | Mesh |
|---|---|
| `{ object = N }` | Mesh `N` of the base scene's geometry pack. |
| `{ scene = "town01", object = N }` | Mesh `N` of any field scene's geometry pack ([Meshes from other scenes](#meshes-from-other-scenes)). |
| `{ tmd = { kind = "tmd", prot = P, index = N } }` | Mesh `N` of the geometry pack in PROT entry `P`, in any scene's block. |
| `{ asset = "models/x.glb", colors = 256 }` | A glTF model in the pack ([Model assets](#model-assets)). |

`scale` is applied to the prop's model matrix after its rotation, like the render scale of
a retail placed object.

`animate` is a list of procedural animators and `light` a light attached to the prop ([Animated props](#animated-props), [Lights](#lights)). A cell refers to one
record. If the cell of the prop's tile already draws a mesh (a kept retail cell, a wall, a
mesh ground), the prop's record is put on the nearest tile within three whose cell draws
none, with an offset that moves the drawing back to
where it was placed (`FieldImage::prop_anchors`); the mesh keeps drawing.
Only with no free tile in reach does the prop replace it, and the entry
logs the tiles that happened to. Its solid tile is always its own.

The prop's record has the ground texture of its anchor tile: the tile style's texture, or,
on a kept map whose style has none, the texture that the cell's retail record already
drew. A prop on a kept floor therefore leaves no hole. The builder never writes records
`1..=3`, so that its record layout stays the same as in all maps built so far. Retail
draws a placed record with these ids like any other. A prop's `offset[1]` is measured from
the floor on which the player walks: its tier, plus in a kept room the retail floor step there
([A kept room's floor](#a-kept-rooms-floor)). `0` stands the mesh's origin
on the floor.

### Solid props

`solid` makes the ground under the mesh impassable. The footprint is the convex
hull, in the floor plane, of the mesh's vertices in the lower half of its
height once rotated and scaled
([`footprint`](../../crates/engine-scene/src/expansion_map/footprint.rs)):
a cottage's walls without its overhanging eaves, or a tree's trunk and lower branches
without its whole canopy. Every `64 x 64` wall sub-cell whose centre is inside the hull is
closed, and so is the prop's own tile. A house at any angle therefore blocks the area
where it is drawn, and the tile layer does not have to repeat its outline. The wall test
looks 47 units ahead of the player, so the player stops just before the walls.

A prop that stands in the player's way - more than a tile and a half across
on an axis, taller than a step, and reaching down to body height - but is
neither `solid` nor standable is logged at entry (`FieldImage::open_large_props`), because
it is probably a building whose `solid` was forgotten. The disc-gated
`expansion_solid_props_disc` test checks this for the sample pack, and walks the player at
each solid prop from every side.

### Examining a prop

A prop with a `line` says that `dialog.toml` line when the player presses the
action button facing it. The test uses the ground the mesh is drawn over (the
footprint of a solid prop, else the prop's tile), up to one tile ahead of the
player (`ActiveMap::examine`). An NPC or a `press` trigger that answers the
press comes first.

### Standable props

A prop with a `top` is a floor box: a flat surface `top` world units up (the
`floor_heights` convention) over its `footprint`, centred on the tile centre
plus `offset`, the whole tile when the footprint is left out. It does not close its tile,
so `solid` is ignored.

Inside the box, the floor sampler (`World::sample_field_floor_height`, the `FUN_80019278`
port, and the matching function for the camera) returns the higher of the grid floor and
the top. The tier grid is untouched: a
top is not a corner height, so it neither slopes into its neighbours nor bends the
ground mesh around it. For that reason it is a separate surface and not a raised tier
([Tiers are corner heights](#tiers-and-corner-heights)).
The prop's mesh is still drawn on the tile's floor. The modder has to choose a `top` that
matches the mesh's visible height.

| Mover | On a standable prop |
|---|---|
| Action movement | Stands, walks across, climbs a rise up to its step height, jumps onto a taller top and lands on it, falls off its edge. |
| The retail walk | Stops at the edge of any top higher than its current one, because the retail walk cannot climb. It can walk off a top. |
| NPC patrols | Follow the sampled floor; choose a route around a top. |

### Resting placement

To put a prop or a `[[decor]]` on another object, use `on = "<id>"` with the id of a prop
or a decoration of the same map. Its lowest point is then on the support's top (a
standable prop's `top`, or else the highest point of the support's mesh), and `offset[1]`
raises it from there. You can therefore put a cup on a table without knowing the height of
the table's mesh. A support can be on another support. The engine resolves it when the map loads, from the meshes'
vertices ([`map_rest::rest_on`](../../crates/expansion-format/src/map_rest.rs)),
and builds and runs the map from the resolved offsets; an `on` naming no item,
or resting an item on itself, is a validation error.

The placement is also checked
([`map_rest::rest_issues`](../../crates/expansion-format/src/map_rest.rs)). An item whose
base is more than `10` units above the highest ground under its footprint must be on the
top of a support that is under its footprint: a prop or
decoration (the floor-plane hull of its mesh, or a standable top's
footprint), or a tile whose whole area is a wall box (a counter, a ledge).
The support is the one that covers the largest part of the item's footprint; if several
cover the same part, it is the one whose top is nearest to the item's base. The item's
origin is not used, because some meshes are not centred on it.
Otherwise it is reported:

| Report | Means |
|---|---|
| floats N units over the ground | Nothing is under it. Use `on`, or mark it `hangs` (a lantern on a chain, a banner on a wall). |
| hovers N units over / sinks N units into the top of X | It is over X but not on its top. An item that is too low is reported only when X covers at least half its footprint, so that rocks that overlap in a pile are not reported. |
| reaches N units past the edge of X | It is on X and extends beyond X's top by more than `12` units. |

The base is the mesh's lowest point, except on a flat card - a picture
drawn on one upright plane, a flame or a sprite tree, whose floor-plane
hull has no area. Its lowest vertex does not show where the picture appears to stand (`rugi`'s torch card, object 15, reaches 64 units below its origin,
under the floor of any tile it is set on), so a card is read from its
origin when it spans the origin, else from its nearer end
([`map_rest::visual_base`](../../crates/expansion-format/src/map_rest.rs)).

Every placement of a `[[scatter]]` mesh and of an `[[edges]]` run is
judged the same way, and each brush mesh or run is reported once, at its
worst placement, with how many placements rest badly
(`scatter[2].meshes[0] ("grass"), 14 placements, the worst floats ...`).
A brush has no `on`. To fix it, change its `y`, or set `hangs = true` on the brush or the
run (for sconces on the walls). Brush placements are checked but cannot be supports.

A mesh's origin is not always its base: a retail mesh can be well above its origin (a
plant pot whose lowest vertex is `91` units up), so the check measures the vertices and
does not use `offset[1]`. That needs
the meshes, so it runs where they are: the engine logs each report when it
prepares the map (`expansion: map '<id>': rest: ...`), the disc-gated
`expansion_rest_sample_disc` test lists the sample pack's, and the
validator warns with a resolver that measures meshes
(`DiscResolver::mesh_shape`, which the workbench's disc catalog implements
off each scene's geometry pack); without one it does not check this. An item or
support whose mesh is not measured (a model asset in the workbench) is not checked either.
[`map_rest::rest_report`](../../crates/expansion-format/src/map_rest.rs) gives the same
information to the editor: each prop's and decoration's resolved height, base and top, and
the surfaces under its footprint, the one with the largest overlap first, each with the
`offset[1]` that puts the item on it.

## NPCs

```toml
[[npcs]]
id = "tower_guide"                              # the quest talk key
model = { kind = "npc", scene = "tower", index = 3 }
tile = [7, 8]
facing = 0                                      # compass sector, 0..8
clip = 2                                        # optional idle clip id
patrol = [[9, 8], [9, 6]]                       # optional loop of tiles
walk_clip = 4                                   # optional clip a patrol leg plays
pause = 90                                      # optional ticks it stands at each stop
line = "tower_guide_hello"                      # a dialog.toml line
shop = "tower_dealer"                           # optional: an items.toml shop or a cards.toml dealer
requires = { quests = ["tower_rumour"] }        # optional: silent until it holds
line_after = "tower_guide_thanks"               # optional: said once `after` holds
after = { bosses = ["cinder_warden"] }
cutscene = "guide_story"                        # optional: played in place of the line
present = { flags = ["cutscene.tower_intro"] }  # optional: off the map until it holds
```

An NPC is not an asset: a retail NPC is one record of its scene's MAN actor
placement list, whose model byte indexes the scene's model pool and whose
clip byte names a record of the scene's ANM bundle
([`anm.md`](anm.md), [`script-vm.md`](../subsystems/script-vm.md)). A pack NPC
borrows one by coordinate, `DiscRef::Npc { scene, index }`, the placement's
partition-1 index (the site's NPC page lists it as the NPC's slot; `0` is
the scene controller). Its model comes from that record; `clip` names its
idle clip, another record of the same bundle (id = record + 1).

If the clips are left out, they come from the placement's own motion stream, if that
installs a default-move record (op `0x17` `[move, anim]`,
`legaia_scene_formats::man_motion::placement_default_move`): the actor stands in `move` and walks in `anim`, so `clip` takes the first and a
patrolling NPC's `walk_clip` the second
(`expansion_map::fill_borrowed_npc_clips`, at entry). The placement's clip
byte is not always the rest clip - Rim Elm's old man (`town01` placement
37) is placed on his walk cycle, which his stream replaces on its first
tick - and a pack map runs no stream, so a borrowed NPC without this marks
time in place and a patrol glides in its idle pose. A placement whose
stream installs nothing keeps its clip byte.
A placement's mesh is its model byte's entry of its scene's model pool and
its clips are records of that scene's ANM bundle. A party member or save
point (model byte `0xF0` and up) is always loaded, in the global pool, in any scene. Townsfolk
of another scene than the base are loaded with the map (`expansion_map::detail::NpcBank`):
each model is added to the map's pool after the base scene's own models, and its textures
are copied into free VRAM like those of a [foreign mesh's](#meshes-from-other-scenes), and the borrowed
scene's ANM bundle stands in for the base scene's
(`npc_catalog::scene_anm_bundle`), so the clip ids a pack writes for them
are that scene's own. A map uses one ANM bundle for all its townsfolk, so they must all
come from the base scene or all from one other scene. With townsfolk from another scene, a
map cannot also keep the base scene's animated props (`base.scenery`). Entry refuses a map
with either combination. The Thornwood's hermit is Rim Elm's old man; its base scene, the
West Voz Forest, has no townsfolk of its own.

At entry the engine reads each NPC's placement off the disc
(`legaia_engine_scene::expansion_map::resolve_map_npcs`) and adds it as an actor placement
of its own, slot `1 + n` for the map's `n`th NPC (`map::npc_slot`). The pack map runs no
MAN, so nothing else uses these slots. From then on, the NPC is handled like a retail field NPC:

| Path | What reads the pack NPC |
|---|---|
| Draw | The live-scene placement list (`npc_catalog::live_scene_placements`, `catalog_live_scene_npcs`) both hosts build their NPC meshes and clips from, posed by the base scene's ANM bundle. |
| Collision | Its anchor in `World::npcs.positions`: the moving-actor box (`FUN_801CFC40`'s branch for moving actors, ±40 units) blocks the player as a village NPC does. |
| Talk | The facing probe (`FUN_801CF9F4`'s port) selects it when the player presses Cross; `World::trigger_field_interact` turns it to the player and passes the talk to the map. |
| Patrol | A loop of scripted walk legs through the motion VM (`World::start_field_npc_motion`): tile, each waypoint, back, each leg cueing `walk_clip` in the same way as a `4C 51` walk starts its move clip. A leg is walked at base step 4 (`PACK_PATROL_SPEED`), the speed of most of `town01`'s wandering townsfolk. In retail the speed comes from the MAN, which a pack map does not run. At each stop the NPC returns to `clip` and waits `pause` ticks (`ActiveMap::patrol_tick`). A leg starts only while no dialogue is open. |

Talking to an NPC raises the quest event `Talked(id)`
(`World::expansion_talked`), so a quest naming the NPC as `giver` or in a
`talk` objective advances, and runs its `line` through the pack dialogue
runner (`World::expansion_say`). If the talk starts or completes a quest, or is a reminder
of one, and the quest has its own line, only that line is shown and the NPC's `line` is
not. There is one box per talk. An NPC with a `shop` opens that counter instead: an
`items.toml` `[[shops]]` id opens the pack item shop (`World::open_item_shop`,
the `shop` trigger's path, [items](expansion-pack-items.md#the-item-screen)),
a `cards.toml` `[[dealers]]` id the dealer's counter
(`World::open_card_dealer`, the `card_dealer` trigger's path); an id that is
both opens the item shop. It says its `line` only when the counter cannot
open.
While its `requires` condition is not met the NPC says nothing and opens no shop (the talk
still counts as `Talked(id)`); once its `after` condition is true it says
`line_after` in place of `line` (`ActiveMap::talk_gated`). An NPC with a
`cutscene` plays that `cutscenes.toml` cutscene in place of its line
([`expansion-pack-cutscenes.md`](expansion-pack-cutscenes.md)). One whose `present`
condition is not met is not on the map for this visit (it is at the off-map position
retail uses for hidden actors, `World::expansion_hide_absent_npcs`), unless a cutscene's
`show` step shows it.

### NPC clip postures

A clip id does not indicate the pose it plays. A placement's ANM bundle can contain
standing idles, gestures, walk cycles and sitting poses, and an NPC with a sitting clip on
an empty tile seems to sit in the air (the `koin1` slot players' own clip is an example). The posture
table
([`legaia_expansion_format::npc_postures`](../../crates/expansion-format/src/npc_postures.rs),
`crates/expansion-format/data/npc_postures.toml`) lists, for each placement of the scenes
it covers, every clip the model can play (bone count equal to the model's object count),
sorted by its measured pose. It contains only disc coordinates and clip ids.

The measurement
([`legaia_web_expansion::npc_posture`](../../crates/web-expansion/src/npc_posture.rs))
applies each clip frame by frame to the placement's mesh, as both hosts draw it, and takes
three measurements from the vertices: the clip's
mean height, how far its lowest point rises above the model's standing
floor, and how far the lower body travels from frame 0. The model's
standing height and floor are the upper quartile over its clips: a bundle also contains
clips made for other rigs with the same bone count, whose origins are at other heights, so the reference is the model's own clips rather
than the actor origin.

A clip made for another rig with the same bone count puts this model's parts at that rig's
joints. The head can then sink into the chest, and the shorter outline passes the `seated`
test, so a height test alone would classify the clip as sitting. Each clip is therefore also checked against the
placement's own clip, the one retail plays on it. The head (the highest object in that
pose) and its nearest object are rigid parts that meet at a joint, so the distance between
their centroids stays nearly the same in every clip made for the rig. A nod or a bow
changes it by about a quarter at most. A clip
that moves them closer or apart by more than 0.3 of it is left out of the
table. Clips made for other rigs measure 0.45 and up. The check covers only the head, so a
clip with a correct head but badly placed limbs, or with the body flat in the floor, still
passes. Clips that look wrong in this way in a front render of the posed model are listed in
`npc_posture::EXCLUDED` and left out of the table: koin1 clip 56 on every
placement (the townsmen lie flat), and the clips with badly placed limbs of
koin1 placements 4 and 14. If in doubt, look at a screenshot of the NPC.

| Pose | Rule |
|---|---|
| `seated` | Lowest point at least 20 units above the model's standing floor, height at most 0.85 of the standing height. |
| `crouched` | Height at most 0.8 of the standing height, not lifted. |
| `walking` | Lower body travels at least 25 units. |
| `standing` | Everything else: idles and upper-body gestures. |

The example `cargo run -p legaia-web-expansion --example npc_postures --
extracted <scene>...` regenerates the table, and a disc-gated test checks
the committed one against the disc. The validator reads it (rows below), and
the workbench's NPC form lists the borrowed placement's clips by pose,
measured from the loaded disc. A pose the table names is the vertices'
shape, not the animator's intent: a placement that is not a figure
(town01's windmill sails) is classed all the same, so the validator skips `scenery` NPCs.

## Visible walls

A legend style's `wall` draws on every tile of that style:

- `{ kind = "box", height, tpage, clut, tile }` - a box the tile's size,
  `height` world units tall, each side and the top textured with one `32 x 32`
  atlas cell of the base scene's VRAM (the three words of a `texture`
  ground). Faces taller than `128` units are made of several faces one above the other.
- `{ kind = "mesh", index }` - the base scene's geometry-pack mesh `index`.

The box is built when the map loads
(`legaia_engine_scene::expansion_map::wall_box_tmd`): the pack contains the five numbers,
and the engine builds the mesh with the Legaia TMD encoder. The
scene's resource build appends each distinct box to the base scene's
geometry pack after the pack's own meshes, so box `k` is pack mesh
`geometry_len + k`, where `geometry_len` is the pack's length as the field
load's descriptor walk registers it
(`scene_resources::field_geometry_pack`). Each wall tile is a decoration cell with that
mesh, and both hosts draw it like any other decoration cell. If a scene's geometry cannot
be listed from its descriptors, the pack length is unknown and no box can be appended. A
box on such a scene is refused at entry.
A tile has one cell mesh, so a style cannot have both a `mesh` ground and a `wall`.

A decoration on a tile at a tier's edge stands on the slope under it, at its
own offset, and one past the tile's edge at the edge's height.

A wall cell draws at the mean of its four corner tiles' floor heights, as
every decoration cell does, so a box on the edge between two floors would leave a gap
above the lower one. The box therefore extends down to its cell's lowest corner
(`wall_box_tmd_from`). For this reason a wall should have the tier of the floor on its
north or west side: tiers are corner heights
([Tiers are corner heights](#tiers-and-corner-heights)), so a wall on
another tier than that floor would tilt the floor's last row up or down
into it, while the wall's own cell can slope unseen under its box. A wall
between a terrace and the lower hall south of it has the terrace's tier and reaches down
to the hall's floor.

## Validation

The validator (`legaia_expansion_format::validate`) checks each map against
the sections it names, with or without a disc:

| Check | Severity |
|---|---|
| `tiles` resolve (legend, sizes, tiers); at most 16 floor tiers | error |
| Every spawn, exit, zone, prop, NPC tile and patrol waypoint is on the grid | error |
| The map has a spawn; spawn, exit, trigger, encounter and prop ids are unique in the map | error |
| NPC ids are unique across the pack | error |
| A trigger's `battle` / `boss` / `dialog` / `toast` / `start_quest` / `card_dealer` / `shop` refers to a defined formation, boss, line, quest, dealer, shop | error |
| A trigger's `challenge` / `mode` names a defined challenge and mode instance; `start = true` on a challenge with no formation | error |
| An NPC's `line`, `line_after` and `shop`, and an exit's `locked_line`, refer to a defined line and an item shop or dealer | error |
| A gate's quests and bosses are defined; no empty pack flag id; `min_level` in `1..=99` | error |
| A `line_after` with no `after` gate; a `locked_line` on an exit with no `requires` | warning |
| An encounter zone's `table` is a `battle.toml` `[[encounters]]` `scene` | error |
| ... whose table has no `steps` (it can never roll on a map) | warning |
| A `talk` trigger's NPC id that no quest gives from or talks to | warning |
| A `toast` line whose first page is longer than 40 characters (one toast row) | warning |
| An exit to another map refers to a map of the pack and one of its spawns | error |
| Facings are sectors `0..8`; a retail exit's tile is on the `128 x 128` grid | error |
| Disc refs: the base scene, retail exit scenes, NPC models, BGM, prop TMDs (range rules, then the disc when one is loaded) | error |
| One prop and one NPC a tile; a style with both a `mesh` ground and a `wall` | error |
| Wall box height `1..=512`; standable footprint `1..=1024` a side | error |
| NPC models from two different scenes (the townsfolk pose from one clip bank; party-member placements excepted) | warning |
| A sitting clip with no decoration or standable prop on the NPC's tile; a patrol `walk_clip` that does not walk; a `clip` the model cannot play ([NPC clip postures](#npc-clip-postures)) | warning |
| A spawn, NPC or waypoint on a void or fully walled tile; an NPC on a prop's tile | warning |
| With a disc: a geometry-pack index (`{ object = N }` props, `mesh` grounds and walls) past the base scene's pack | error |
| Decorations: brushes have meshes and a weight; the map expands within 8192 decorations and 32 a tile; rectangles on the map; scales positive | error |
| Decorations on a placed prop's tile (left out at load) | warning |
| An `on` that matches no prop or decoration of the map, or that puts an item on itself | error |
| With a resolver that measures meshes: an item that floats, is not on its support's top, or extends beyond it ([Resting placement](#resting-placement)) | warning |
| A model asset is in the pack, a glTF 2.0 binary or JSON, `colors` 16 or 256 | error |
| Animator periods at least 1 (a spin may be negative); pulse amount `0..1`; light radius, flicker `0..=1` | error |
| Materials: periods at least 1, palette ranges inside 256 entries | error |
| Ground motion: on a tier-floored map with its own `floor_heights`, characters the legend names, amplitude at most 64, period at least 2, phases `1..=8`, a positive wavelength, enough free entries in the floor-height table | error |
| Ground motion: a character an earlier motion moves; amplitude 0; a walkable floor that moves more than 24 units | warning |
| A `{ scene, object = N }` mesh, with a disc: `N` beyond the end of that scene's pack | error |
| Decals: `tile` / `rect` on the map, `sides` `3..=16`, size `1..=1024`, density `0..=8`; a decal placing nothing | error / warning |
| Emitters: rectangle on the map, at most 512 particles, life at least 1 frame | error |
| Terrain: resolution `1`, `2` or `4`; skirt at most 12; knobs in range; shapes' radii positive and rectangles on the map; a material, cliff or water with no cells; a character two materials paint | error |
| Terrain: a spawn or NPC tile too steep or too deep to stand on; an exit with no open tile | warning |

## Exits, triggers and encounter zones

Zones fire on entry, when the player steps onto a tile of the rectangle from outside it,
like a retail walk-on trigger. Nothing fires while the player stands still, and the spawn
tile does not fire on arrival.

### Exits

- `to = { kind = "retail", scene = { kind = "scene", name = "town01" }, tile = [20, 44], facing = 4 }`
  starts the same named scene change as a door's op `0x3F`. It waits for streaming to
  finish, and the player arrives on that field-grid tile, facing that compass sector. With
  no `tile`, the player arrives where the scene's own doors lead.
- `to = { kind = "map", map = "...", spawn = "..." }` enters another map of the
  same pack at once.

An exit with a `requires` gate leads nowhere while the gate is shut, and
says its optional `locked_line` (a `dialog.toml` line) on each step onto it
instead - as a toast rather than a dialog box with `locked_toast = true`, so
the player learns why without being stopped on every step.

### Triggers

A trigger's `event` refers to content of another pack section. On the tick it fires, the
scene host passes it to that section's runtime:

| `event` | Runs |
|---|---|
| `{ kind = "battle", formation = F }` | `World::start_expansion_battle(F)` - a `battle.toml` formation |
| `{ kind = "boss", boss = B }` | `World::start_expansion_boss(B)` - a `battle.toml` boss |
| `{ kind = "dialog", line = L }` | `World::expansion_say(L)` - a `dialog.toml` line |
| `{ kind = "toast", line = L }` | `World::expansion_toast_line(L)` - line `L`'s first page as one toast row (`boss_script::banner_text`); takes no input, stops nothing |
| `{ kind = "talk", npc = N }` | `World::expansion_talked(N)` - a quest's talk objective |
| `{ kind = "start_quest", quest = Q }` | `World::expansion_start_quest(Q)` |
| `{ kind = "set_flag", flag = X }` | raises pack flag `X` |
| `{ kind = "counter", counter = C, add = 1 }` | adds to pack counter `C` |
| `{ kind = "card_dealer", dealer = D }` | opens the `cards.toml` dealer `D`'s counter (`World::open_card_dealer`; empty = the first dealer) |
| `{ kind = "shop", shop = S }` | opens the `items.toml` shop `S`'s counter (`World::open_item_shop`; empty = the first shop) |
| `{ kind = "challenge", challenge = C, start = false }` | arms the `quests.toml` challenge `C` (`World::expansion_take_challenge`); `start = true` also starts the fight against its formation. A refusal (a party rule already broken) shows as a toast |
| `{ kind = "mode", mode = M }` | enters the `modes.toml` instance `M` (`World::enter_pack_mode`) |
| `{ kind = "rest", cost = 0, save = false }` | a rest point (below) |
| `{ kind = "cutscene", cutscene = C }` | plays the `cutscenes.toml` cutscene `C` (`World::expansion_play_cutscene`) |

A map's `[[enter_cutscenes]]` (`cutscene`, `requires`, `repeat`) plays on
arrival: the first entry whose condition is true and whose cutscene is unseen, or
any with `repeat = true`. A save resumed on the map plays none. While a cutscene runs, the
map's zones and exits do nothing (`ActiveMap::observe`).
| `{ kind = "sound", sound = S }` | plays a retail cue or a pack sound (`World::expansion_play_sound`; [audio](expansion-pack-audio.md#map-sound-triggers)) |

`once = true` fires a trigger once **ever**: firing sets the pack flag
`map.<map id>.<trigger id>` (`map.<map id>.<index>` for a trigger with no id),
which is saved with the pack's progress, and a trigger whose flag is set does not fire on
later visits. Quests can read the flag like any other.

`press = true` is for a trigger that the player examines: walking onto it fires nothing, and the action
button fires it while the player stands on it or faces it from the next tile, straight on
or one compass point to the side
(`ActiveMap::press_gated`, asked by the field interaction probe once no NPC
or prop answers the press, `World::expansion_press_triggers`). Objects (a
brazier, a bell, a notice board) and quest givers that are not NPCs should use it. Use
walk-on triggers for events that must happen when the player arrives. A line that the
player did not ask for is best shown as a `toast`.

`idle = true` marks a `press` trigger as the answer of last resort: it fires only
when nothing else answered the press, so an object whose other triggers are all
gated shut still says something. The first open `idle` trigger on the tile wins.
`idle` without `press` is an error. The validator warns about a tile
where a press can do nothing (every `press` trigger gated or `once`, none
always open), and about an NPC that a `requires` gate leaves without a line.

A trigger with a `requires` gate fires only while the condition is true. A shut trigger
does not fire and does not use up its `once`, so it fires on the first entry after it
opens.

### Rest points

`kind = "rest"` restores every roster member's HP and MP to full
(`World::revive_party_full`, the game-over Retry's restore) for `cost` gold.
If the party has less gold than `cost`, a toast says so and nothing changes. With
`save = true` the save screen follows: the rest makes the same request as a retail save
point's op `0x49` sub-op `1` (`World::record_op49_park`), and each host then opens the
pause menu on the card screen, as it does for a save point in a retail scene. The rule is
in `World::expansion_rest`.

### Gates

Exits, triggers and NPCs take a `requires` table of the quest prerequisite
shape ([`expansion-pack-quests.md`](expansion-pack-quests.md#prerequisites)):
quests done, pack flags set (`flags`) or clear (`flags_clear`), once-only
bosses beaten (`bosses`) or still standing (`bosses_unbeaten`), retail story
flags, a party level. An empty table is always open. A typical use is a boss's challenge
line that should not repeat after the fight is won: put `bosses_unbeaten` on the offer,
and add a second trigger on the same tiles with another line and `bosses`. The scene host
checks each gate with `World::expansion_prerequisites_hold` when the player steps (`ActiveMap::step_gated`).

Props, lamps, beams, particle emitters and ambient sounds take the opposite: a `gone`
table of the same shape. Once it names a condition and that condition is true, the entry is
no longer drawn or heard, and a prop's light goes with it. A keeper's fire that goes out
when the keeper falls is `gone = { bosses = ["cinder_warden"] }`. A prop's collision stays,
so a `gone` prop should stand where nothing else is meant to be walked on.

### Encounter zones

A zone's `table` names a `battle.toml` `[[encounters]]` entry by its `scene`
key - a free string, so a pack map's tables sit beside the retail scenes'
overrides:

```toml
# battle.toml
[[encounters]]
scene = "tower_1f"
steps = [12, 24]
formations = [{ formation = "ogre_pack", weight = 2 }, { formation = "forge_guard", weight = 1 }]
```

On a map, the pack's encounter lookup uses the table of the zone under the player instead
of the scene label. While the player walks inside a zone, the pack's own step counter and
formation choice run, with the same roll as for a retail scene override. Outside every
zone there are no encounters, and the base scene's retail encounters are never used. A
table needs `steps` on a map, because there is no retail rate to use instead.

## Entrances

An entrance is the way into a map from the retail game: a rectangle of
field-grid tiles in a retail scene that enters the map when the player steps
onto it. It lives on the map it leads into.

```toml
[[entrances]]
id = "rim_elm_mist_stair"
scene = { kind = "scene", name = "town01" }
rect = [17, 43, 18, 43]
spawn = "entrance"
requires = { min_level = 30 }
```

| Key | Meaning |
|---|---|
| `id` | Name, for logs. |
| `scene` | The retail scene (`DiscRef::Scene`). |
| `rect` | Inclusive `[x0, z0, x1, z1]` in the scene's `128 x 128` field grid, `0..=127` per axis. |
| `spawn` | The spawn of this map the player arrives at; the first when empty. |
| `requires` | The quest prerequisite shape ([gates](#gates)). Empty is always open. |

Coordinates here are **retail field-grid tiles**, not map-local ones: tile
`x` covers world `x * 128 .. x * 128 + 127`, the same `world >> 7` rounding as in the
retail walk-on trigger dispatcher
([`field-locomotion.md`](../subsystems/field-locomotion.md)). An exit's
arrival `tile` is in the same space, so a map's exit can lead to a tile next to its own
entrance.

An entrance fires like a zone: when the player steps onto its rectangle from outside it
and the condition is true. The player must be walking freely in the field (no pack map, no scene change parked, no dialogue or cutscene holding
the player). At any other time the last tile is not kept, so arriving on an entrance
(through a door, after a battle, after a Load) does not fire it. A shut entrance stays
shut until the player steps off and back on after it opens.
`World::step_expansion_entrance` implements the rule and `SceneHost` enters the map (`scene_host/expansion_entrance.rs`); the kernel is
`legaia_engine_expansion::entrance::EntranceWatch`.

Pick a rectangle the scene's walk reaches and that no retail trigger shares:
a retail door's walk-on tile fires its own record on the same step. The
validator checks the scene coordinate, the tile range, the spawn and the quests in
`requires`. Without the disc it cannot check the scene's walls.

The pause menu's **Travel** page (the Journal, Select on the root list)
enters a pack map the party has been to on this save directly, and also lists a map not
yet visited if its entrance condition is true now; the *Unlock
all Travel maps* cheat (`--cheat-travel`, the play page's Cheats panel) lists
every map, which is the way in for testing a map whose entrance is out of
reach ([`field-menu.md`](../subsystems/field-menu.md#expansion-pack-journal-engine-extension)).

## Saving on a map

A save made on a map writes the map id, the player's world position and
facing as tail record 2 of the pack's expansion block (`LXP1`,
[`expansion-pack-quests.md`](expansion-pack-quests.md#saves)); a save made off
every map writes no such record, so its block is the one it was before. The save's resume
scene is the base scene, so a Load goes there first. `BootSession::resume_save` (used by
the native window's resume and by the browser page's `play_resume_save`) then enters the
map again and puts the player where the save was made. Without the pack active, the game
resumes in the base scene.

## Running a map

```bash
legaia-engine play-window --disc "Legend of Legaia (USA).bin" \
    --expansion packs/sample --map genesis_1f [--spawn dais]
```

`--expansion` takes a pack directory or an `.lxpack` bundle and activates it
through `World::activate_expansion`; with `--resume-save` the save's own map
(if any) is the landing instead of `--map`. Without `--map` the pack is simply
active, for the title's New Game and Continue. The browser play page loads an
`.lxpack` through `LegaiaRuntime::load_expansion` and enters a map through
`enter_expansion_map`, which uses the same `SceneHost::enter_expansion_map`; its scene
build reads the map's ground, walls and props from the same `Scene`
([`browser-host.md`](../subsystems/browser-host.md)). Any scene change (an exit, a scene
picker) leaves the map and removes its layer; a battle fought on the map returns to it. The map's `name` shows as the place-name banner on entry.

### Load time and preparing maps in advance

Most of a map's entry depends only on the disc and the pack: the mesh
library, the synthetic field image (terrain tile meshes and baked decoration
cells are the bulk of it), the NPC and scenery placements, and the base scene's resource
build with the map's layer in place. This takes several hundred milliseconds for an island
map with much terrain on a native release build, and tens of milliseconds for a tower
floor over a kept room. `legaia_engine_scene_host::expansion_preload` does this part
separately and produces a `PreparedMap`, which the entry then installs in the running
world.

`SceneHost` keeps prepared maps in a small least-recently-used cache, limited by count and
by size (a prepared terrain map is tens of MiB, a tower floor one or two). Every entry
adds to it, so a map the player has just left can be entered again quickly. With preloading on (`SceneHost::set_expansion_preload`,
which both play hosts set), entering a map also starts preparing every map
its exits lead to: on a worker thread natively, and on the browser page a few
milliseconds a tick once the player has stood idle on the field for half a second
(the wasm build has no threads). The steps are the mesh library, the
terrain's tile meshes a run of tiles at a time
(`expansion_map::terrain::mesh_library_tiles`), the field image, the
placements and the resource build. Natively the requests start on the frame
after the entry, once the window's own rebuild of the entered map is done. An exit taken while its map is still
preparing waits for that preparation rather than starting another. The
native window also starts its own render build of the map from the entry's,
rather than building the same scene a second time, and its scene upload (any
scene's, retail included) builds the CPU half of each environment mesh, and
the coplanar offsets, occluder set and fog ground source, in parallel - the
same products in the same order as a serial build.

A prepared map is then warmed (`expansion_map::warm::WarmJob`): the
occluders, fog surfaces, coplanar planes and lifts a host derives from the
map's static draws are derived ahead of the entry, on the worker or between
frames, into the content memos described below. A step takes a few meshes, or for the
lifts one range of the plane search's normal keys (`coplanar_draws::LiftJob`), so
none of them holds a frame for long. The library is made in three steps: the base
scene, the ground, and the meshes (`expansion_map::detail::LibraryJob`).
The longest step left is the ground of a large terrain, about 0.1 s. The host's own build finds
them there; one whose draws or VRAM differ misses and derives its own.

The preparation reads only the `ProtIndex` and the pack - no `World` state,
no RNG - and its result is the same as what the entry would build, so an entry from the
cache is bit-identical to one without it
(`crates/engine-scene-host/tests/expansion_map_preload_disc.rs`). Since a
prepared map is a function of the disc, the map's definition and the pack's
assets alone, a new version of the pack - a hot reload - keeps every prepared map whose
definition and assets are unchanged; the rest of the cache goes, as does every
preparation under way. An edit to one map of a pack therefore re-prepares only that
map.
Retail scene entry is untouched.

Several results of a map's preparation and of every scene build would be the same on the
next entry. They are kept and found by their content: a terrain's heights (`MapDef::terrain_field`, which the validator, the
rest checks and the surface read) and its resolved surface
(`MapDef::terrain_surface`, which the mesh library and the field image ask
for), each decoration mesh a bake places (`tmd_ops::BakeCache`), and per mesh the
occluder triangles, fog surfaces and coplanar planes and the coplanar lifts
of the whole draw list (`legaia_engine_scene::mesh_memo`, kept for the last
two builds within a byte budget; what a warming made waits for its first
build instead). Occluders and fog surfaces key on the mesh and the texels and
palettes it samples, so a palette cycling elsewhere, or VRAM a scene before
left behind, does not cost a second derivation. The browser page keeps each static
environment mesh it uploaded under the mesh's content key
(`LegaiaRuntime::field_mesh_key`: the TMD's bytes and the VRAM it samples)
and uses it again in the next scene build.
Each of these returns the same result as a new computation; the play page's
`isles_map_entry_cost` measurement (`crates/web-play`) hashes everything an
Isles map's build makes, before and after a hot reload, and asserts the two
equal.

## Meshes from other scenes

A mesh named from another scene's pack samples that scene's VRAM, which the
map does not load. At entry the engine builds the source scene's field
resources, takes the mesh, and relocates what it samples
([`expansion_map::detail`](../../crates/engine-scene/src/expansion_map/detail.rs)):

1. For every texture page its primitives read, the bounding rectangle of
   their UVs; for every palette, its 16 or 256 entries.
2. Data that is already in the map's VRAM, word for word, is not copied (the system UI
   loaded at boot, a page that two scenes share).
3. The rest are copied into rectangles of free VRAM
   ([`VramAlloc`](../../crates/engine-scene/src/expansion_map/vram_alloc.rs)),
   and the primitives' CLUT, page and UV words are rewritten to the copies.

Free VRAM is what the base scene's build leaves unwritten - every TIM the
scene uploads, the system UI, the effect-texture pool and the field
character atlas the hosts layer with it count as written - minus the
battle transition's capture pages (`320 <= x < 640`) and the dialog font's
page (`(896, 0)`, `64 x 256`). Retail's display buffers (`x < 320`) are free:
the port presents from its own render target. A texture rectangle stays inside one texture page
and a palette starts on a 16-halfword boundary, because a primitive's words cannot address
anything else. All the meshes of one source scene relocate together, so
a page they share is copied once.

The copies are written by the scene's resource build after its own uploads
(`SceneResources::build_targeted_with_options`), so both hosts, and every rebuild of the
map's VRAM (for example after a battle), include them. The base scene's own words are
never overwritten. A map whose foreign meshes do
not fit the free VRAM is refused at entry.

### The mesh catalog

A coordinate does not tell what the mesh is: `{ scene = "town01", object = 47 }` is a bed,
and `object = 48` is the stern of a boat that is open on the side of the wall. Both have
been used as boats by mistake. The mesh catalog
([`legaia_expansion_format::mesh_catalog`](../../crates/expansion-format/src/mesh_catalog.rs),
`crates/expansion-format/data/mesh_catalog.toml`) labels every mesh of the
geometry packs the sample pack borrows from (`town01`, `vell`, `rugi`,
`cave01`, `uru`), one entry per `(scene, object)`:

| Field | Meaning |
|---|---|
| `label` | What the mesh is, in a few words. |
| `kind` | `building`, `plant`, `rock`, `furniture`, `structure`, `light`, `vehicle`, `terrain` or `other`. |
| `size` | The base footprint's width (`X`) and depth (`Z`) and the mesh's height, world units at scale 1, unrotated ([Solid props](#solid-props) measures the same hull). A flat card (a sprite tree, a fern) has no area on the floor, so its size is its bounding box. |
| `solid` | At scale 1 it is large enough to block the player (`Footprint::is_large_obstacle`): use `solid = true`. |
| `tris` | Triangles it draws. |
| `note` | What it looks like and where it can be used: an interior wall open at the back, a black occluder block that is not a prop, a card visible from one side only. |

The numbers are measured from the disc and the labels are written by hand from a contact
sheet: `legaia-engine mesh-catalog --scene <s> --catalog <file>
--sheet-dir <dir>` measures each scene's pack (`legaia_engine_export::mesh_catalog`),
merges the measurements into the file keeping every label already there,
and draws a numbered sheet of the meshes (a red corner marks a `solid` one)
to read new labels from. The sheet draws disc meshes and stays local; the
file holds labels and numbers only. A disc-gated test checks the committed
sizes against the disc. The [posture table](#npc-clip-postures) gives the same kind of
information for the clips of a borrowed NPC.

## Model assets

`{ asset = "path" }` names a glTF 2.0 file under the pack's `assets/` (a
`.glb`, or a `.gltf` with its buffers and PNG textures beside it or in
`data:` URIs). At entry it is converted into the renderer's form
([`expansion_map::gltf`](../../crates/engine-scene/src/expansion_map/gltf.rs)):

| Input | Output |
|---|---|
| The default scene's node tree (`matrix` or TRS) | Baked into the vertices. |
| Triangle primitives: `POSITION`, `TEXCOORD_0`, `indices` | `Ft3` primitives (textured) or `G3` (no texture). |
| A material's `baseColorTexture` (PNG) | Box-filtered to at most `256 x 256`, median-cut to `colors` (16 or 256), written into free VRAM as a 4bpp or 8bpp page with its palette. |
| `baseColorFactor` with no texture | The flat colour of the `G3` primitives. |

One glTF unit is `100` world units (a tile is `128`), `+Y` up; the conversion changes this
to the field's `Y` down and keeps each face's winding. A model can have at most `16384` triangles. Skins, morph targets,
animations, normals and other texture channels are not read; a model
animates through `animate` like any prop.

A model always uses a palette; full colour is not supported. It is therefore shaded like
the rest of the scene (PSX mode snaps and dithers it like the disc's meshes, clean mode
draws the same texels without the snap) and matches the retail textures next to it.

The validator checks the file is in the pack, has the `glTF` version-2
header (or is JSON for `.gltf`), and that `colors` is 16 or 256; the
conversion's own checks run at entry. [`scripts/models/generate_ember_crystal.py`](../../scripts/models/generate_ember_crystal.py)
writes the sample pack's crystal and is a worked example of a model a
modder builds; [`scripts/models/generate_sample_pack_props.py`](../../scripts/models/generate_sample_pack_props.py)
builds the large objects on its floors from prisms, tori and gears with a banded texture
strip.

## Decorations

A tile can have one prop but any number of decorations. Decorations do not block the
player, unless they are marked `solid` (`[[decor]]`, a `[[scatter]]` brush, an `[[edges]]`
run): a solid decoration blocks the area of its mesh, as a solid prop does ([Solid props](#solid-props)) - an orchard, a fence line, a market stall
the player walks round. When the map loads, all decorations of a tile are combined
("baked") with the tile's own cell mesh (if any) into one mesh
([`tmd_ops::bake`](../../crates/engine-scene/src/expansion_map/tmd_ops.rs)). Both hosts
draw it as the tile's ordinary decoration cell. The bake keeps each part's primitive
section byte for byte, including the light-source rows, and only moves its vertices. A
baked cell therefore looks the same as its separate parts.

Three sections paint decorations, and all expand into one list
(`MapDef::decorations`), deterministically: the same file yields the same
decorations on every host, with or without a disc.

```toml
[[decor]]                                   # one at a time
mesh = { scene = "town01", object = 34 }
tile = [1, 9]
offset = [-30, 0, -36]                      # world units, y up
rotation = [0.0, 20.0, 0.0]
scale = 0.7

[[scatter]]                                 # a seeded brush
rect = [1, 1, 13, 11]
on = ".,"                                   # legend chars painted; empty = every floor tile
density = 0.45                              # expected meshes a tile
seed = 1101
jitter = 44                                 # world units off the tile centre
yaw = [0.0, 360.0]
scale = [0.25, 0.45]
tilt = 0.0                                  # degrees off upright, pitch and roll
keep_clear = true                           # skip spawns, exits, NPCs, patrols, props
meshes = [
  { mesh = { scene = "rugi", object = 18 }, weight = 2 },
  { mesh = { object = 27 }, weight = 3, scale = [0.45, 0.7], y = 0 },
]

[[edges]]                                   # along wall edges
mesh = { scene = "rugi", object = 15 }
walls = "#"                                 # chars that count as wall; empty = void / fully walled
on = ""                                     # floor chars; empty = every floor tile
every = 3                                   # every third edge tile...
phase = 0                                   # ...where (col + row + phase) % every == 0
inset = 6                                   # world units from the wall face
y = 120
yaw = 0.0                                   # added to facing into the room
hangs = true                                # mounted on the wall: not on anything
```

What a brush places on a tile depends only on its `seed`, its index and the tile, so
editing one brush never changes the result of another. A brush paints floor tiles. It
paints a walled tile only if that tile's character is in its `on`; a forest can use this
to put trees on the thicket beside a path. An edge copy is
pushed against the walled side and turned to face into the room (a mesh
whose front faces `+Z` needs no `yaw`); a corner tile gets one copy per
walled side.

| Limit | Value |
|---|---|
| Decorations a map | 8192 |
| Decorations a tile | 32 |
| A decorated tile's records | One a tile, out of the map's 508 |

A map decorated on more tiles than it has free records bakes **cells of
`c x c` tiles**: each cell's decorations move onto one anchor tile (offset by
the tile distance, lifted by the floor tiers' difference), the smallest `c`
that fits. The draw is the same; a baked cell is culled with its anchor
tile, so on a very large map a decoration at a cell's far edge can disappear a frame early
at the edge of the view. Decorations on the tile a placed prop's
record anchors on are left out (that record is placed, the bake is a
decoration cell); the validator warns of decorations on a prop's tile.

### Organic placement

Nothing has to sit on the grid:

| Knob | Effect |
|---|---|
| `[[scatter]]` `jitter`, `yaw`, `scale`, `tilt` | Each mesh off its tile centre, turned, scaled and tilted inside the ranges. |
| `[[scatter]]` `cluster = { centre, radius, falloff }` | Density falls from the centre (map-local tiles, the rectangle's centre when left out) as `(1 - d / radius) ^ falloff`: a dense clump, a sparse rim. |
| `[[scatter]]` `clearance = { radius, front, keep }` | The brush thins round the walkable floor ([Clearance](#clearance)): the player and the path stay visible in a forest from the follow camera. |
| `[[edges]]` `jitter`, `yaw_jitter`, `scale_range`, `seed` | Each copy slides along its wall (and a quarter of `jitter` toward the room), turns and scales, seeded per tile. |
| `[[decals]]` brushes | Jitter, yaw range and `size_jitter` per decal. |

### Clearance

A forest scattered on the thicket that walls a path in stands its trees on
the camera's side of the path as well, and from the follow camera - which
stands on a map's `-Z` side (rows shrinking, the top of the painter's
grid) looking toward `+Z` - those
trunks and canopies cover the path and the player. A brush's `clearance` prevents this:

```toml
[[scatter]]
on = "Tt"
clearance = { radius = 0.9, front = 3.5, keep = 0.0 }
```

A tile's reach `e` is its least distance to a walkable tile centre (one
neither void nor fully walled), each axis over the band's half-width on
that side: `front` tiles for a tile on the camera's side of the walkable
one, `radius` tiles to the sides and behind. Up to `e = 1` the brush keeps
`keep` of its density; from there it returns to full density at `e = 1.5`, so the clearing
has a gradual edge
([`clearance_weight`](../../crates/expansion-format/src/map_detail.rs)).
The result still depends only on the file: the clearance only scales the density used with
each tile's own seed. Retail forests have the same layout: the West Voz Forest (`vell`)
has trees on both sides of its path and only low plants on the camera's side.

The camera-occlusion fade (see-through walls) applies to a pack map's
decorations like any field geometry: a decoration cell is a terrain-tile
draw, so the visibility test includes it and the fade applies to it. The fade starts only
when the player is completely hidden. A canopy that half covers the player does not fade,
so the clearance is needed.

### Decals

```toml
[[decals]]
cell = { tpage = 28, clut = 32577, tile = 4 }      # a base-scene atlas cell
cells = [{ tpage = 28, clut = 32577, tile = 5 }]   # more a brush picks from
span = 1                                           # cells a side the texture spans
rect = [1, 1, 6, 5]                                # a brush; or `tile = [c, r]` for one
density = 0.9
seed = 3101
size = [90, 90]
size_jitter = 0.35
sides = 9                                          # 4 = rectangle, 3..=16 a polygon
offset = [0, 2, 0]                                 # lifted off the floor (y up)
jitter = 40
yaw = [0.0, 360.0]
color = [128, 128, 128]                            # modulation; 128 is the texel
semi = false                                       # blend with the floor
```

A decal is a flat textured polygon in the floor plane - a crack, a moss
patch, a stain, a rune - built when the map loads
(`expansion_map::decal_tmd`) and baked into its tile's cell like any decoration, with both
windings so that it is visible from both sides. A rectangle shows the whole span of cells;
a polygon shows the span's inscribed circle. Its texture is in the base scene's VRAM. A
decal can also cover the top of a mesh: the Atrium's pillars have octagonal stone decals
on top. A brush paints a walled tile only when its `on` names that tile's character. With
`density = 1.0`, `jitter = 0` and `offset` at the wall's height, one brush covers the top
of every wall built from a mesh that has no top face.

The Sky Gardens Tower's pillars are an example of why: their top faces are
authored as untextured `G4` primitives with colour `[0, 0, 0]` (the tower's pillars run
up into a dark ceiling, and the retail camera never rises above it), so
from the far camera they read as black discs. That is the mesh, not a
draw fault; a decal over the cap is the fix.

## Animated props

```toml
animate = [
  { kind = "spin", axis = "y", period = 300 },          # a turn every 300 frames; negative turns back
  { kind = "bob", amplitude = 10, period = 150, phase = 0.25 },
  { kind = "sway", axis = "z", degrees = 8.0, period = 90 },
  { kind = "orbit", radius = 70, period = 240 },
  { kind = "pulse", amount = 0.1, period = 60 },
]
```

Each animator is a pure function of `World::frame`
([`legaia_engine_expansion::map_detail::pose`](../../crates/engine-expansion/src/map_detail.rs));
`phase` is a fraction of the period. A prop's animators are applied in list order. Both
hosts read the pose from the placed-draw tables that they already apply in every frame - `World::object_draw_turn_matrices` (turn about
the draw's origin) and `World::object_draw_displacements` (move) - under a
record key of the prop's own (`expansion_map::PROP_RECORD_BASE + n`, past
every retail bind record), which the hosts give the prop's draw from
`SceneOverride::prop_records`. Animation affects only drawing: a solid prop's tile and a
standable top stay at the rest position, and no animation state is saved or replayed.

### Disc animation clips

A prop's mesh is a placed object and plays no clip. A disc-animated object
- a flickering brazier, a turning wheel, a waving banner - is a scene
actor in retail: a MAN placement whose clip the scene's ANM bundle
holds. A pack map can include one in two ways. Both use the field NPC drawing of both
hosts (the base scene's ANM bundle, the hosts' clip players):

- `[[npcs]]` with `scenery = true`: the placement draws and plays its clip
  (or `clip`) on its tile, has no entry in the NPC position table, so nothing collides
  with it and the player cannot talk to it, and needs no line (`World::install_expansion_npcs`). Its
  model comes from the base scene, like that of any pack NPC.
- `base = { ..., scenery = true }`: every placement of the base scene's MAN that has a
  clip but does not talk or lead anywhere is added as scenery at the position in its MAN
  header (`expansion_map::base_scenery`), in placement slots after the map's own
  NPCs. Without this, a kept retail room has no movement, because a pack map does not run
  the MAN. Spawn scripts do not run either, so a prop that a retail script moves stays at
  its header position, facing sector 0.

## Lights

Enhanced lighting (`render-kernels::scene_lighting`, default-on on both
hosts) lights a pack map as it lights a retail scene: from the emitter
primitives of the meshes it draws - an additive flame on a torch from
another scene, baked into a decoration, lights the wall it hangs on - plus
the map's own lights:

```toml
[lighting]
mood = "cave"                               # day, dusk, night, cave; omit for the base scene's
lamps = [{ tile = [7, 6], offset = [0, 140, 0], color = [110, 160, 255], radius = 760, flicker = 0.1, period = 40 }]

[[props]]
light = { color = [255, 150, 70], radius = 560, height = 0, flicker = 0.25, period = 18 }
```

`mood` replaces the base scene's mood while the time of day is `Auto`; a time chosen by
the player (`F8`) takes precedence. A lamp sits at its tile
centre plus `offset` above the floor; a prop's light moves with the animated prop. `flicker` is the depth of an irregular, flame-like change in brightness (`map_detail::flicker_gain`), deterministic per lamp. `breathe`
is the depth of a slow, regular change in brightness every `breathe_period` frames (default
`240`; `map_detail::breathe_gain`): a living glow rather than a flame. Each light starts
at its own point in the cycle, so the lights in a row do not pulse together. A light may carry both; the two strengths
multiply.

```toml
# Rootlight: a shrub over a Genesis root, breathing green.
lamps = [{ tile = [12, 9], offset = [0, 40, 0], color = [120, 255, 150], radius = 360, breathe = 0.6, breathe_period = 260 }]
```

Both hosts read the mood and the lights through the same code
(`engine-screens::field_frame`). In each frame the lights nearest to the player are used,
as in a retail scene.

Each light used in a frame also draws glow sprites (a halo around it and a soft shaft
below), scaled by the mood's glow. The halo of a lamp with `breathe` changes with the
lamp. `halo = false` on a lamp removes the sprites and keeps the light. Use it for a lamp
under water, where the surface would cut the glow along a line, or for one that lights a
wall from a place where nothing burns.

With enhanced lighting off the map renders retail-faithful: baked texel
colours through the depth cue, no light at all. Placed lamps then draw
nothing; a torch's flame is still visible because its glow is in the texture. An
emitter marked `with_lighting = true` ([Particles](#particles)) belongs to the same layer
and also draws nothing.

## Animated materials

```toml
[[materials]]
kind = "cycle"                              # palette cycling
clut = 32576
start = 1
count = 6
period = 8
reverse = false

[[materials]]
kind = "hsv"                                # hue and brightness cycling
clut = 32592
start = 0
count = 16
period = 240
hue = 360.0                                 # degrees a period; 0 pulses brightness only
value = 32                                  # brightness swing

[[materials]]
kind = "tint"                               # a standing recolour, applied once
clut = 32448
start = 0
count = 16
hue = 30.0                                  # degrees turned
value = 0                                   # brightness shift
color = [255, 150, 80]                      # per-channel multiply, 128 = unchanged

[[materials]]
kind = "scroll"                             # texel scrolling
cell = { tpage = 28, clut = 32576, tile = 0 }
dx = 1
dy = 0
period = 8
```

A material rewrites words of the scene's VRAM each frame
(`World::step_expansion_materials`, in the field VRAM step that both hosts already run
before they upload VRAM again), from a copy of the original words. Every primitive that samples them animates: ground tiles, wall
boxes, the base scene's own meshes. `cycle` rotates palette entries
(water, lava, conveyor lights); `hsv` runs the entries through the retail
mode-3 HSV cell kernel (`FUN_80019D50`'s port,
`engine-field::clut_cell_fx::apply_hsv_cell`); `tint` recolours entries once and keeps them: a
static hue turn and brightness shift through the same kernel, then a
per-channel multiply (`psx_tim::tint::tint_bgr555`), so a kept room's textures match the
map's mood; `scroll` rotates an atlas
cell's texels by whole texels, wrapping, at any page depth, for a texture that flows over
fixed geometry; for a floor whose geometry moves, use a [ground motion](#living-ground). The words are in the base scene's VRAM, unless the
material has `from`:

```toml
[[materials]]
kind = "cycle"
from = "rugi"            # the palette's address in rugi's VRAM
clut = 32448
start = 1
count = 8
period = 6
```

`from = "scene"` names the palette or atlas cell in that scene's VRAM, and
the map's load resolves it to the copy it made for a mesh carried in from
that scene (`detail::resolve_materials`, through
`MeshLibrary::relocations`): a palette to its copy's CLUT word, a scrolled
cell to the VRAM rectangle (`rect`) its texels now occupy, clipped to the
copied rectangle. A palette or page that is already in the base scene's VRAM is not copied
and keeps its address. If none of the map's meshes comes from the scene, or if the cell is
outside every copy, a warning is logged and nothing is animated.

## Living ground

```toml
[[ground_motion]]
kind = "swell"          # breathe, swell or ripple
chars = "LlQ"           # the legend characters whose tiles move
amplitude = 10          # world units either side of rest, up positive
period = 150            # frames a cycle
phases = 4              # phase steps: ladder rungs per tier
wavelength = 4.0        # tiles crest to crest (swell, ripple)
angle = 0.0             # the way a swell's crests travel, 0 = +Z, 90 = +X
# centre = [7.5, 6.5]   # a ripple's centre; default the tiles' middle
```

A living floor moves its **geometry**, not its texture. That is how the
retail field animates its own: `jou`'s organic floor, `jouina`'s pulsing
path and `concnow`'s flesh pits use the scene's floor-height table (the ladder). Field-VM
op `4C 90` starts an oscillation in one entry (a rung) at a time
([`script-vm-menuctrl.md`](../subsystems/script-vm-menuctrl.md#nibble-9-floor-height-ladder)).
In every frame the ground drawing looks up the height of each vertex's corner tile in the
current ladder, the decoration drawing raises each decoration cell by it, and the floor
sampler reads it. The drawn surface and the walked surface therefore move together. `jou`'s
entry script starts consecutive rungs with increasing phases, which gives a wave that
travels across the floor. (Its "pulsating flesh"
colour is a palette cycle, the [`hsv`](#animated-materials) material's
kernel; the [VDF morphs](../subsystems/field-ambient-fx.md#the-vdf-vertex-morph-chain)
bend whole meshes, its flesh walls among them.)

A ground motion uses the same mechanism, set per legend character
([`legaia_expansion_format::ground_motion`](../../crates/expansion-format/src/ground_motion.rs)).
The map's own tiers keep their rungs; each motion uses **free rungs** of the sixteen, one
per phase step for every tier on which its characters occur, from the top of the ladder
down, each with the rest height of the tier it stands in for (`MapDef::floor_ladder` fills them). The field image writes
each moving tile's collision nibble as its phase rung, and every tick the
world sets the rungs to rest height plus the wave
(`ActiveMap::ground_motion_ladder`, in `World::tick_field_timer_actors`
beside retail's own rung oscillators). Neither host needs new drawing code: both already
read the heights of the ground and the decoration cells from the current ladder.

| Kind | Phase step of a tile corner |
|---|---|
| `breathe` | One step: every tile rises and falls together. |
| `swell` | The corner's distance along `angle`, in `wavelength`s: crests travel in that direction. |
| `ripple` | The corner's distance from `centre`, in `wavelength`s: rings spread out. |

A step lags the one before it by `period / phases` frames. The wave is the closed form of
retail's rung oscillator `FUN_801DA930`, which accelerates the rung toward its rest height
by a constant step, without damping. The result is a parabolic arc above the rest height
and its mirror image below it, with equal slope where they meet (`ground_motion::parabolic_wave`). It is integer arithmetic, a
pure function of `World::frame`, so the floor moves identically on both hosts and in every
run.

The ground moves as in retail. This has three effects:

- Walk height moves with it. The party stands on the drawn surface and moves with it. A
  walkable floor should move only a little (the validator warns above 24 units).
- The edge tilts: a ground vertex has the height of its corner tile, so a still tile next
  to a moving one slopes toward it over its own width, and no gap opens between them.
- Placed props stand still: a prop's height is set once at spawn, as a
  retail placed object's is; decorations on a moving tile move with it.

A terrain uses its heightfield and not the floor-height table (the ladder), so it cannot
have ground motion. A map that uses its base scene's ladder has no rest heights to move
around. The validator reports an error for both, and also when the ladder has too few free
entries for the phase steps.

Genesis Tower's Atrium dais ripples outward from the Warden's Stone (`ripple`); the Ember
Stair's lava moats, runs and slag trough rise and fall (`swell`). For a texture that flows over fixed geometry (the terrain's water, a
waterfall), use a `scroll` material. Retail's own water works this way (the CLUT-walk table and the render-mode-4 rect
scroller, [`field-ambient-fx.md`](../subsystems/field-ambient-fx.md)).

## Fog

```toml
[fog]
strength = 0.35                             # 0..=1; 1 is the pool's own sheets
color = [225, 235, 255]                     # 255 a channel is the pool's own grey
count = 0                                   # most wisps alive; 0 is the pool's own 24, at most 72
regions = [{ rect = [1, 1, 13, 3], angle = 90.0, spread = 40.0, speed = 18 }]
```

Arms the retail field fog pool over the map
([`field-ambient-fx.md`](../subsystems/field-ambient-fx.md)): each region
becomes a MAN-section-4 region record (`render-kernels::fog_volume::FogRegion`,
its open bounds one tile outside the rectangle), and the ambient particle switch that a
scene's script normally sets is set (`World::arm_expansion_fog`). The wisps are the ones
of the retail fog pool: they drift at `speed` toward `angle` (degrees,
`0` = `+Z`) within `spread`, and both hosts draw them through
`World::fog_render_step`. The fog uses the world's random stream, as in retail, so a map
with fog has different (but still deterministic) rolls from the same map without it.

The sheets are additive and lie over one another, so a small region keeps
all its wisps in the same place and burns out to white bands. `strength` and
`color` scale each wisp's packet colour as it is drawn (`MapFog::shade`) and
leave the drift alone; around `0.3` reads as mist over a dark floor.

## Surround

```toml
[surround]
ground = { tpage = 5, clut = 30720, tile = 0 }      # the drop's floor, one cell a tile
side = { tpage = 11, clut = 32523, tile = 38 }      # the floor edge's face down to it
depth = 448                                         # world units below tier 0
reach = 8                                           # tiles past the map's edges
shade = 72                                          # vertex colour, 128 = the texel as is
backdrop = { tpage = 11, clut = 32523, tile = 38, height = 1152, distance = 2, sides = "esw", shade = 96, fade = 0 }
```

A map with `geometry = "none"` draws nothing past its floor, so a follow
camera standing near the map's edge - an arrival landing beside the low
parapet the camera looks over - frames the clear colour there as a black
void. The surround fills it with a drop: a flat ground `depth` below tier
`0` on every void tile of the map and on every grid tile up to `reach`
past its edges (clipped to the field grid), and, with `side`, a face from
the floor down to the drop along every edge where such a tile borders the
map's floor or walls, so the floor reads as a ledge with depth below it
rather than a sheet hung in nothing. `shade` darkens both the
`texel * colour / 128` way; an [animated material](#animated-materials) on the ground's
cell also animates the drop, for example a lava floor far below a stair.

The renderer draws the tiles in a window around the player, sized for a floor at the
player's height. A drop stays in the picture for longer, so the window grows with the
map's deepest drop (`MapDef::deepest_drop`: the surround's, a region's or the water's): one
tile ahead for every `128` units, and half as many to the sides
(`field_view_window::window_over_drop`).

It is only drawn; nobody can walk on it, because the tiles it covers are walls already (void
tiles and everything off the map). It is added as decoration cells
([`expansion_map::surround`](../../crates/engine-scene/src/expansion_map/surround.rs)): a
cell that already draws something (a kept retail cell, a wall, a decoration) keeps it, and one shared record serves every cell of the
same bordered sides and floor height (a cell is drawn at its corners' mean tier height, so
the mesh contains the rest of the drop). This uses only a few of the map's object records. A terrain draws its own `skirt` instead, and the
validator warns if a terrain map has a surround.

A pack map's ground cells have the depth-sort bit `0x8000` set
([`CELL_GROUND_DEPTH_SORTED`](../../crates/scene-formats/src/field_objects.rs)), unlike
most retail floors. A cell without it goes into the ground pass's
far bucket and draws under every other primitive whatever its depth -
harmless when nothing lies below the floor, but from the follow camera the
drop past the map's far edge projects onto the floor rows in front of that
edge, and a far-bucket floor let the drop and its faces paint over them.
When the floor is sorted by its own depth, it covers what is under it.

The far walls of an interior can end inside the follow camera's view, and a black area is
then visible above them. `backdrop` puts a wall around the drop, `distance` tiles past the
map's rectangle along each of its `sides` (`n` is `-Z`, `e` `+X`, `s` `+Z`,
`w` `-X`), rising from the drop to `height` above tier `0` and facing the
map: the tower's outer wall behind the room's own. The follow camera is on the map's `-Z`
side, so the default `"esw"` leaves that side open and the wall does not block the
camera's view. Its faces draw at `shade` and darken
over their top two fifths to `fade` (`0`, black, by default), so a visible top fades into
the dark instead of ending in a hard line. The faces are part of the surround's cells, one
record for each shape, and are only drawn. The validator holds `height` to `1..=4096`, `distance` to
`1..=reach` and `sides` to those four letters.

## Ceiling

```toml
[ceiling]
height = 2048                                    # world units above tier 0
cell = { tpage = 11, clut = 32517, tile = 27 }   # the underside, one cell a tile
shade = 48
chain = { tpage = 11, clut = 32517, tile = 27, width = 6, shade = 64, items = ["lantern_hall"] }
```

A room built from scratch has no ceiling, so a lantern marked `hangs`
hangs from nothing. `chain` gives every hanging prop and decoration in `items` (or all of
them when `items` is empty) a square shaft `width` units
across from the item's top up to `height`. `hangs` is also used for items on a wall (a
banner, a cog set in a wall), which should not have a chain. Use `items` to leave them
out. The item's top is its mesh's highest vertex
above its origin, scaled; a tilted item's chain starts at its origin. The
chain does not follow a prop's `sway`, which moves a lantern's top by a
few units.

`cell` draws the ceiling: a flat underside over the map's
rectangle at `height`, in pieces of 4 x 4 tiles
([`expansion_map::ceiling`](../../crates/engine-scene/src/expansion_map/ceiling.rs)),
wound to face down. Back faces are not drawn in the field, so the underside is visible
only to a camera below it. The follow camera looks down on a room
from above its walls (the tower floors' eye stands 700 to 1700 units up),
so it never shows the underside and is never blocked by it, at any distance preset; and the camera-occlusion gate leaves out any flat face
seen only from beneath
([`FieldOccluders`](../../crates/engine-scene/src/field_occlusion.rs)), so
a ceiling between the eye and the player does not arm the fade. Usually `height` is above
the camera, so that the chains go up out of the picture, as from a high ceiling.

Both are baked like decorations, on a tile without a placed prop, and are drawn on both
hosts. The validator requires `height` in `1..=4096`, the atlas cells in `0..64` and
`width` in `1..=64`, and reports an error for an `items` id that matches no hanging prop
or decoration.

## Particles

```toml
[[emitters]]
kind = "embers"          # embers, sparkles, dust, leaves, drips, smoke
rect = [3, 4, 3, 4]      # map-local tiles they spawn over
height = [40, 90]        # spawn height above the floor
count = 14               # alive at once (at most 512)
seed = 11
# optional, over the kind's preset:
life = 110
velocity = [0.0, 1.1, 0.0]
spread = [0.4, 0.5, 0.4]
gravity = 0.0
sway = 10.0
size = [10, 4]
color = [255, 150, 60]
color_end = [160, 30, 10]
additive = true
with_lighting = false    # true: drawn only under enhanced lighting
```

Each particle is a camera-facing sprite, drawn in the same field screen-effect step as the
retail fog sheets (`HostView::fog_prims`, which both hosts call), projected by the same
field view (`World::expansion_particle_quads`). Its whole life is a pure
function of the emitter's seed, its index and `World::frame`
(`map_detail::Emitter::particle`): it has no state and uses no random stream, so particles
are the same on both hosts and in every run, and they do not affect a replay.
The kinds are presets of the other fields - embers rise and fade, sparkles
hang and twinkle, dust drifts, leaves fall and sway, drips fall, smoke
swells - any of which the file overrides. An emitter `with_lighting`
belongs to the enhanced-lighting layer (for example the motes around a glowing lamp). When
the host's enhanced-lighting switch is off, the emitter draws nothing
(`HostView::fog_prims`).

The sprites are the engine's own: four `16 x 16` 4bpp shapes (a soft dot, a
spark, a leaf, a drop) drawn at load into free VRAM
(`detail::particle_sheet`) with two grey ramps, one whose entries carry the
STP bit (the glowing kinds and smoke blend additively, ABR 1)
and one without (leaves draw opaque). The packet colour tints them.

## Light beams

```toml
[[beams]]
tile = [30, 22]            # the tile the shaft lands on
offset = [0, 0, 0]         # from the tile centre on its floor, y up
height = 900               # length from the foot up
tilt = 12.0                # degrees from vertical
angle = 200.0              # heading the top leans toward, 0 = +Z, 90 = +X
width = [80, 150]          # at the top, at the foot
color = [255, 236, 190]
intensity = 80             # peak additive brightness, 0..=255
profile = "fall"           # fall (light from above) or rise (a glow from below)
pool = true                # a lit pool on the floor at the foot
breathe = 0.15             # depth of a slow brightness swell
sway = 1.5                 # degrees the lean drifts either way
period = 480               # frames a breath and sway cycle
motes = 10                 # dust motes drifting in the shaft
seed = 3
```

A beam is a soft shaft of light falling through a gap, with dust drifting
in it ([`legaia_expansion_format::map_beams`](../../crates/expansion-format/src/map_beams.rs)).
It is an enhancement, not retail art: both hosts draw it only with enhanced
lighting on (`HostView::beam_prims`, called beside `fog_prims` with each
host's lighting toggle), and with it off no beam is drawn, so the faithful frame is
unchanged.

The shaft is a camera-facing ribbon around its axis, drawn in the field screen-effect
step: a grid of additive (ABR 1) Gouraud quads, with the falloff in the corner colours -
dark at both edges, and along the length the
`profile`: `fall` fades in below the top and softens a little toward the
foot, `rise` is brightest just above the foot, fades in over its
lowest fifth and fades out upward. Each corner has the scene
depth of its axis point, so a wall or a pillar in front
of the beam hides it. A `fall` beam with `pool` draws a soft diamond of light on the floor
around its foot. The motes are the
[particle sheet](#particles)'s soft dot, additive; a map with beams loads
the sheet whether or not it has emitters. A beam costs a few dozen screen
quads and no VRAM of its own, so several on one map cost little.

A beam has no state: the lean, the breath and every mote are pure
functions of the definition and `World::frame` (`BeamDef::shaft`,
`BeamDef::mote`), the same on both hosts and without effect on a replay. A negative
`offset[1]` puts the foot below the floor: with
`profile = "rise"` in a pit it is a glow far below. The follow camera looks into a pit at
an angle, so the near rim hides the deep part below it. A glow is easiest to see with its
foot a few hundred units down, toward the pit's far side, and with a long rising shaft. The validator holds
`height` to `1..=4096`, `width` to `1..=1024`, `tilt` to `0..=60`,
`sway` to `0..=15`, `breathe` to `0..=1`, `period` to at least `30` and
`motes` to at most `64`, and warns of a beam that adds no light and of a
`pool` on a rising glow.

## Pits and water

A void tile inside the map is a wall for every mover and draws the
[surround](#surround)'s drop, so a walkway over a pit is walkway tiles
with void tiles beside them: collision stops the player at the edge and
the walk height is the walkway's own tier. Two fields make the drop look like a pit or
like water:

```toml
[surround]
ground = { tpage = 5, clut = 30720, tile = 0 }
side = { tpage = 11, clut = 32523, tile = 38 }
depth = 448
fade = 20                  # the faces darken to this at the drop

[[surround.regions]]       # void tiles inside rect take this drop instead
rect = [10, 6, 18, 14]
depth = 1600               # below tier 0, 1..=2048
fade = 4
# optional over the surround's own: ground, side, shade
```

`fade` shades the edge faces from `shade` at their top to `fade` at the
drop and draws the drop's ground at it, so a pit's walls go down into the
dark; without it the faces and ground keep the flat `shade` they always
had, byte for byte. A region gives the void tiles inside its rectangle a separate drop. If
a tile is in several regions, the first one applies; a tile in no region has the
surround's drop. One map can therefore have a deep shaft next to a walkway and a shallow
edge elsewhere. A region's records are shared like
the surround's: one per shape.

For water around a jetty or a platform on stilts, use a shallow region: a `depth` a
few dozen units under the boards' tier, a water cell for `ground`
animated by an [animated material](#animated-materials), a wood or stone
`side` for the boards' edge, no `fade`. The boards are floor tiles and the water tiles are
void, so the water is visible around the platform and nobody can walk on it. The validator
requires a region's `depth` in `1..=2048`, its atlas cells in `0..64` and its rectangle on
the map, and warns of a rectangle without a void tile. A terrain map draws no surround; its pits and decks
are in [Walking the terrain](#walking-the-terrain).

## Terrain

```toml
[terrain]
resolution = 4          # vertices a tile side: 1, 2 or 4 (a vertex every 32 units)
smooth = 2              # box-blur passes over the tier base
max_step = 40           # height range a 64 x 64 sub-cell may span and stay walkable
skirt = 8               # tiles of terrain drawn past each edge
seed = 4120
variation = 0.2         # macro brightness noise over the vertex colours
blend = 0.55            # width of the dithered boundary between materials
detail = 4              # sub-quads a side on a material boundary: 1, 2 or 4
detail_reach = 3        # tiles from the walkable floor that boundaries draw in full (0 = all)
sun = [150.0, 42.0]     # baked sun: azimuth, elevation (degrees)
shading = 0.6
shapes = [
  { kind = "ridge", from = [14.0, 9.0], to = [27.0, 6.5], radius = 2.6, height = 30 },
  { kind = "plateau", rect = [40, 18, 41, 33], height = 22, edge = 0.18 },
  { kind = "flatten", at = [9.5, 9.5], radius = 2.6 },          # no height: level to the mean
  { kind = "noise", rect = [1, 5, 62, 24], amplitude = 5, scale = 0.7 },
]
materials = [
  { name = "sand", chars = ".", tint = [134, 130, 122], cells = [{ tpage = 12, clut = 32005, tile = 3 }] },
  { name = "lane", chars = "d", lift = -4, cells = [{ tpage = 12, clut = 32004, tile = 4 }] },
]
cliff = { slope = 0.95, cells = [{ tpage = 12, clut = 32006, tile = 6 }] }
water = { level = -10, cells = [{ tpage = 9, clut = 31880, tile = 56 }], depth = 56, foam = 16, wade = 5, surf = 150 }
sky = { tpage = 10, clut = 31104, radius = 6, span = [-300, 2200], repeat = 4 }
```

In a map with a `[terrain]` table, the floor is a **heightfield** instead of the tier grid ([`legaia_expansion_format::terrain`](../../crates/expansion-format/src/terrain.rs)):
`resolution` vertices a tile side over the whole map plus its `skirt`.
The tiers are its base - each tile's `floor_heights` rung (plus its
material's `lift`, and a per-tile jostle of up to its `roughness`) at the
tile centre, bilinear between centres, blurred `smooth` times - and the
`shapes` sculpt it in order:

| Shape | Effect |
|---|---|
| `raise` | Adds `height` (negative lowers) under a round brush, a cosine falloff to `radius` tiles. |
| `ridge` | `raise` along a segment `from` - `to`: a dune, a ridge, a ditch. |
| `plateau` | Sets the tiles of `rect` to `height`, with a slope `edge` tiles wide around it, `roughness` tiles of noise on the edge line. |
| `ramp` | A straight slope from `height[0]` at `from` to `height[1]` at `to`, `radius` tiles either side. |
| `flatten` | Pulls the ground under a brush toward `height`, or with no `height` toward its mean there (a house pad on a hillside). |
| `smooth` | Blurs the ground under a brush. |
| `noise` | Fractal noise, `amplitude` either way, features `scale` tiles across, over `rect` or the whole map. |
| `stroke` | A brush dragged along `path` (a list of points): `op = "raise"` adds `height`, `"flatten"` pulls toward `height` (or the mean along the path), `"smooth"` blurs, each under a `radius` brush at the polyline's nearest point, scaled by `strength`. What the workbench's 3D sculpt brush writes. |
| `heightmap` | A grayscale PNG under the pack's `assets/` (`image`), stretched over `rect` (or the whole map, image row 0 at the low-Z edge): black is `height[0]`, white `height[1]`. Pulls the ground toward it by `strength`, or with `add = true` adds it. 8- or 16-bit, grey or colour (luminance). |

Positions are map-local tile coordinates as floats (`[2.5, 3.5]` is the
centre of tile `[2, 3]`); heights are world units, up positive. The result depends only on
the pack: the heights are the same on every host, with or without a disc. A `heightmap` reads its image when the pack loads
(`MapDef::resolve_terrain_images`, from `ExpansionPack::from_files`); the
validator errors on an image missing from `assets/` or one that does not
decode.

### Walking the terrain

The floor sampler (`World::sample_field_floor_height`, the `FUN_80019278`
port, and its camera-ladder sibling) answers the terrain's surface on a
terrain map (`ActiveMap::terrain_floor_at`): `Heightfield::sample_world`
interpolates over the triangle the mesh draws there - a quad's corners
`a b / c d` split along `b`-`c`, the PSX quad's two triangles - so the
player stands on the drawn ground to the unit. The map writes every
collision tier `0` and an all-zero ladder (`floor_lut`), so placed props,
decoration cells and the hosts' floor reads stand at the heights the map
gives them: a prop's record carries the surface under it in its `+0x02`
lift, a decoration bakes it into its vertices, NPCs, lamps and emitters
sample the floor at run time. A standable top is still used where it is higher.

Steep ground blocks movement: every `64 x 64` sub-cell whose heights span more
than `max_step` is a wall quarter, and so is one whose centre lies more
than `water.wade` under the water (`MapDef::terrain_walls`, OR-ed into the
style's own quarters) - unless a standable prop's top at or above
`water.level - water.wade` covers that centre: a jetty or a stilt deck
over open water walks, with the water drawn all round it, and the floor
sampler answers the deck's top. The player can walk on a gentle slope, but not on a cliff
face or in deep water. This applies to the retail walk and to action movement. The
validator warns if the terrain encloses a spawn or an NPC, or blocks an exit.

### Drawing the terrain

The terrain is drawn as decoration cells, like other decorations on both hosts
([`expansion_map::terrain`](../../crates/engine-scene/src/expansion_map/terrain.rs)). Each
map tile gets a mesh of its quads (an edge tile also includes the skirt beyond it), baked
with the tile's decorations into its cell, so neither host needs new drawing code. A tile's style draws no flat ground; its `wall`
or `mesh` ground is lifted onto the tile's lowest corner and baked in
too. On a map with more tiles than free records, the cells are grouped as on any decorated
map; if a cell's anchor tile has a placed prop, another of its tiles is the anchor, so the
ground under a prop is still drawn.

| Layer | What draws |
|---|---|
| Ground | `GT3` triangles, each quad textured with its material. |
| Water | A flat textured surface at `water.level` over every quad that goes below it. The surface is opaque and is compared with the ground in the depth buffer, so the shoreline follows the slope and not the quad grid. |
| Foam | An additive band over the shallows, brightest at the waterline. |
| Horizon | `sky`: a ring of wall round the map, `radius` tiles past its half-diagonal, textured with a page of the base scene's VRAM (a retail sky page) repeated round it mirrored. |

Materials: a material paints the tile characters in `chars` with one
of its `cells` (atlas cells of the base scene's VRAM, as a `texture`
ground names them; cells may mix palettes), picked per tile; a tile whose
character no material names paints with its style's `ground` texture. A quad has the
material with the highest weight at its centre (bilinear between the four nearest tile
centres' materials, plus noise of `blend` width), so a boundary is an irregular, dithered
edge about a tile wide rather
than the tile grid's step. Each tile turns and mirrors its cell in one of eight ways
(`rotate`, on by default) to hide repeats.

Soft boundaries: where the weight of the second material is within `soften` (default
`0.3`) of the first's, the triangle also has the second material's cell half-blended over
it (`0.5B + 0.5F`, through an STP copy
of its palette). The overlay uses the ground's own vertices, so it is emitted before the
ground. For two coplanar primitives the earlier one is drawn on top, as with retail's
ordering table, and the hosts' depth-tested drawing of coplanar faces follows the same
rule. The cell index comes from the full 64-bit tile hash on every target, so a map looks
the same in the browser and in the window. A quad
steeper than `cliff.slope` (rise over run) has the cliff material.

Depth: `abyss = { from = -60, to = -700, shade = 0.06 }` darkens
the ground below `from` toward the brightness factor `shade` at `to` and
below (`AbyssDef::factor`, a smoothstep over the vertex colours), so a pit's walls fade into the dark as they go down rather than
holding the brightness of the floor above. For a glow far below, use a `rise`
[light beam](#light-beams) with its foot on the pit's floor.
The validator holds `to` below `from` and `shade` to `0..=1`.

Boundary detail: a quad is `32` units across (at `resolution = 4`), so a material
boundary always has steps of `32` units, for any noise setting.
With `detail = 2` or `4`, a quad whose triangles or corners have different materials is
divided into `detail x detail` sub-quads. Each triangle chooses its material at its own
centroid (`TerrainSurface::fine`), so the boundary has steps of `16` or `8` units. The
sub-quads are on the quad's own two triangles (split like the quad, with heights and
vertex colours interpolated over the triangle that contains them), so the surface, and the floor the player
walks, are unchanged; only boundary quads pay the extra triangles. A
sub-quad samples only a few texels, and the hosts do not draw a primitive whose texels are
all zero words (their test for an unwritten page). If this would happen to any
sub-primitive of a quad in the map's VRAM, the quad is not divided (`MeshLibrary::terrain_vram`).

`detail_reach` limits the area in which boundaries are drawn in full to that many tiles
(Chebyshev distance) from the walkable floor (tiles neither void nor fully walled). For a
skirt quad, the distance beyond the map's edge is added. Outside this area a quad keeps
its own two triangles' materials, with no subdivision and no soft overlay. The ground of a
forest's thicket or of a cliff is seen only from far away and is mostly covered, so a
finer boundary there would not be visible; `0` (the default) draws every boundary in full.

Textures from another scene: a material, the `cliff` or the `water` can use atlas cells
from another retail scene's VRAM with `from = "<scene>"`:

```toml
materials = [
  { name = "moss rock", chars = ",", from = "cave02", cells = [{ tpage = 10, clut = 32580, tile = 40 }] },
]
```

At entry the engine builds that scene's resources and copies each named
cell's `32 x 32` texels into a free atlas-cell slot of a page of the same
depth, and its palette into a free palette row
([`detail::borrow_terrain_cells`](../../crates/engine-scene/src/expansion_map/detail.rs)),
then uses the copies (`MeshLibrary::terrain`); a cell or palette that two materials share
is copied once. It works like the `from` of animated materials. A map whose base scene has
few palettes can use it to get the ones it needs.

Vertex colours make the transitions smoother: each vertex's colour is the
material tints (`tint`, `128` = the texel as is) blended by the same
weights, times a low-frequency brightness noise (`variation`), times the
baked sun (`sun`, `shading`), so a slope that faces away from the sun is darker even with
lighting off. This is how the retail field is shaded (`texel * colour / 128` through the
depth cue, no light source), and both render modes draw it. Enhanced lighting applies to
it as to any field mesh.

The colour of the water goes from `shallow` to `deep` over `depth` units.
Animate its texture with `[[materials]]` (`scroll` or `cycle` on the
water cell). The foam band is the engine's own texture (`terrain::foam_sheet`,
written into free VRAM at load: a `4 x 4` block and one STP palette per
depth band), blended additively, its vertex colour `foam_color` fading to
black away from the line. Its four depth bands get brighter one after the other, deepest
first, every `surf` frames (`terrain::surf_level`, written by
`World::step_expansion_materials`), so a wave seems to move toward the beach.

Decals on a terrain follow its surface: the polygon is cut into pieces about `32` units
across, and each vertex is put on the ground under it (`expansion_map::decal_tmd_draped`), relative to the ground at the decal's
centre where the bake stands it, so a decal on a slope follows the slope.
Off a terrain a decal is one flat polygon, as before.

The sample pack's Isles beach, village, grotto and Thornwood use it.

<a id="how-large-a-map-can-be"></a>

## Map size

One map is one field grid: at most `120 x 120` tiles of `128` world units
(`MAX_MAP_TILES`; the grid is `128` a side and the map keeps a margin row below it). That
is about 15,000 units a side, larger than any retail room. Two limits apply to its
contents: `508` object records (`4..=511`; ground textures,
walls, props and decorated cells share them; when they run out, decorations are combined
into baked cells) and the VRAM the base scene leaves free for
foreign meshes and model textures. A world larger than one grid needs several maps
connected by `exits` with `to = { kind = "map" }`; a map exit enters at
once, with no streaming.

## Gaps
- Terrain: the water surface is flat (its waves are texture and foam
  animation, not vertex motion): the terrain is drawn as baked decoration cells, which
  neither host deforms per frame, so a [ground motion](#living-ground) has no effect on
  it.
- Camera preset on an in-world entry. A map entered through an entrance
  or a Travel pick keeps the follow camera's distance; the map's `camera`
  preset applies on a host's direct entry (`--map`, a pack map row in the
  play page's scene list).
- NPC clips: a patrolling NPC with no `pause` keeps `walk_clip` at the ends of its legs,
  because it starts walking again on the next tick.
