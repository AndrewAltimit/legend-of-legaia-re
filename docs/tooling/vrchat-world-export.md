# VRChat / Unity world export

`legaia-engine export-glb` exports any CDNAME field, town or world-map scene
as textured `.glb` files plus a JSON manifest, sized and organised for
building the scene as a (private) VRChat world - or for any other glTF
consumer (Blender, Godot, three.js). The Unity-side kit and the end-to-end
guide live in
[`scripts/vrchat-world/`](../../scripts/vrchat-world/README.md).

**The output is Sony-derived asset data** decoded from the user's own disc:
it stays on your computer, is gitignored (`glb-export/`) and is never
redistributed, like `extracted/`.

## Invocation

```bash
legaia-engine export-glb --scene town01 --out glb-export       # one scene
legaia-engine export-glb --all-scenes --out glb-export         # everything
legaia-engine export-glb --items --out glb-export              # every equipment item
legaia-engine export-glb --party --out glb-export              # Vahn, Noa, Gala field forms
```

Reads `extracted/` (default) or `--disc <image.bin>`. Flags: `--scale` (glTF
meters per PSX world unit, default 1/128 - one 128-unit walk tile = 1 m; at
1/64, a 2 m tile, the world looks too large in a headset, because retail's
field proportions are generous. Equipment-item glbs are always in raw PSX
units, and the Unity builder scales them when it places them),
`--include-sky` (keep the sky-backdrop shells the site viewers hide),
`--no-npcs`, `--no-props`, `--items` (the equipment export below -
standalone or combined with scenes), `--party` (the party's field forms
below, also standalone). `--all-scenes` skips cutscene labels, reports what
each scene produced, and continues after a failure.

## What one scene exports

```
glb-export/town01/
├── town01.glb        the assembled world (+ baked morph animation, below)
├── npcs/*.glb        one animated glb per catalogued MAN placement
├── props/*.glb       animated placed props (windmills, doors)
├── music/bgm_*.wav   the scene's entry BGM as a seamless loop
└── manifest.json     transforms + labels + conventions tying it together
```

The export uses the same kernels as the browser viewers, so it looks like
the scenes on those pages:

- **World glb** - `engine-world-views::scene_staging::assemble_field_scene`
  (the field-scene page's build): ground heightfield (with the shared
  `GROUND_SINK`, minus the steep triangles of sloped far-bucket cells - see
  `field_ground::flat_refs`; in retail the ordering table draws them under
  the cliff that hides them, and a glb has no ordering table. A triangle
  that rises more than a cell's 128-unit run is a stray sheet, not a ramp.
  The filter works per triangle, because in such a cell often one half is
  vertical and the other half is real, flat floor), terrain tiles, and
  placed objects with coplanar lifts applied, each instanced at its resolved
  `.MAP` transform. Placements whose object bind names a clip are posed at
  **frame 0** (the native play-window's static bake). Sky shells are dropped
  by the site's `isSkyMesh` heuristic unless `--include-sky`. Baking is
  `legaia_actor_formats::scene_gltf`: one VRAM-derived RGBA atlas, NEAREST
  samplers, packet colours on `COLOR_0` (sRGB-linearized so a
  linear-colour-space importer - glTFast under VRChat's mandated Linear
  setting included - reproduces retail's display-space `texel * colour/128`
  product; a project left in Gamma colour space will render these models
  darker than intended), PSX word-0 transparency as MASK cutout. ABE
  semi-transparent prims split into one `BLEND` material **per PSX ABR blend
  rate**, named `legaia_semi_abr<N>` (0 = `B/2 + F/2`, 1 = `B + F` additive,
  2 = `B - F`, 3 = `B + F/4`): core glTF can only express alpha blending, so
  the alpha only approximates the rate (0.5, or 0.25 for rate 3). An
  importer has to use the material **name** to restore the real blend state.
  The Unity kit maps rates 1/2/3 to its additive shader, because an additive
  light shaft drawn with alpha blending looks like a grey film instead of a
  glow. Rate 0 is the same as alpha blending. The blended queue writes no
  depth, which also prevents z-fighting between retail's coincident water
  scroll layers in engines with a depth buffer. The character, NPC, prop,
  party and monster `.glb`s split their ABE prims the same way
  (`gltf_color::semi_material`), so a slime's shell is see-through over the
  ball inside.
- **NPC glbs** - `engine-scene::npc_catalog` (the MAN partition-1 placement
  walk shared with the NPC browser page) + `legaia_actor_formats::character_gltf`:
  the scene TMD with its spawn clip first and every other
  bone-count-matching scene-ANM record baked as a named glTF animation
  (`record_N`). Spawn transforms live in the manifest, not the file.
- **Animated-prop glbs** - each distinct `(env mesh, bind clip)` placement
  pair whose clip has more than one frame, exported object-local with the
  clip, plus every placement transform in the manifest. The world glb also
  contains each of them, standing still at frame 0, so using the animated
  files is optional.
- **Baked ambient vertex morphs** - when the scene arms the engine's
  scene-entry VDF pulse (`engine-field::vdf_pulse` - opt-in per scene: the
  jou family and Rim Elm's shoreline), the world glb has one glTF **morph
  target** per envelope lane on the affected meshes (Unity blendshapes,
  named `vdf_lane_<n>` via `extras.targetNames`) plus a looping `vdf_pulse`
  weights animation sampled over one envelope period (fingerprint-detected,
  ~3 s for town01). The waves move in and out in any glTF player. In scenes
  where retail itself arms the morph, the export adds none, as in the play
  hosts.
- **Scene music** - the MAN's first op-`0x35` sub-1 BGM start, rendered
  through the engine SPU + sequencer (`render_bgm_loop_region`) to
  `music/bgm_<id>.wav`. Only the detected loop region is written, so a
  looping `AudioSource` repeats it without a gap. The manifest `music` block
  has the id, curated title, sample rate and loop length.

## `--items`: every equipment item

`--items` walks the four player battle files (`data\battle\PLAYER1..4`,
extraction PROT 863..866) and exports **every equippable record** - all
four characters' weapons, Ra-Seru, armour, headgear and footwear - into
`<out>/items/<character>/`, two files per record plus `items/manifest.json`:

- `*_alone.glb` - the item cut out by itself with its grip repaired
  ([`equip_isolate`](../formats/character-mesh.md) + `equip_repair`), for
  use as a separate object (a VRC Pickup, a Blender prop);
- `*_with_limb.glb` - the exact cut by palette, together with the limb it is
  attached to.

Both contain the character's battle action bank and the weapon's spliced
direction swings as named clips, so the item moves as it does in the
character's hand. The code is the same as for the equipment viewer on the
site's characters page
(`legaia_actor_formats::battle_char_assembly::loadout`). The manifest
repeats each record's tags (`class`, `complete`, `isolation_mode`,
`curated`, `grip_bridges`), which show whether a cut was made by a heuristic
or by hand. Display names and section labels come from `SCUS_942.54` if it
can be read; without it, the ids are used. Item glbs are in **raw PSX
units**, like the site's character downloads, while the scene NPC / prop
glbs have the export scale on their root.

## `--party`: the party's field forms

`--party` exports Vahn, Noa and Gala **as they walk the towns**: the PROT
0874 §0 field mesh of each active-party slot (retail's 10-live-group cap
applied, no equipment swap - the groups on the disc already have the look of
a new game, and the swap would remove Vahn's head -
[`character-mesh.md`](../formats/character-mesh.md)), textured from the §2
field pages, with the character's own 7-clip locomotion bank
([`anm.md`](../formats/anm.md)) baked as named takes: `Idle` first (frame 0
= the rest pose), `Walk` second, the unpinned rest as `Locomotion N`. Files
land as `<out>/party/npcs/<vahn|noa|gala>.glb` with the export scale on
their root node, like a scene's villager glbs, and `party/manifest.json` has
an `npcs[]` roster in the same format as a scene manifest (`model_index` =
the pack slot, `label` and `name` = the character, `clips`, plus `walk_clip`
naming the walk take) so a tool that can add villagers from other scenes can
add these too. For example, the Unity kit's `add_npcs` rule with `{"scene":
"party", "model": 1}` adds Noa to a town. The site's field-form download on
the characters page uses the same kernel (`web-viewer::character`).

## Manifest

`manifest.json` contains the scale and axis conventions (under
`conventions`), a suggested `spawn` (component-wise median of the placed
objects, which is the centre of the village and not of the map grid),
composition `stats`, and the following entries:

- `npcs[]` - file, kind (`talk` / `door` / `prop`), the dialog first line as
  a label, position (floor height via the retail sampler
  `World::sample_field_floor_height`), clip names, `conditional` (parked
  off-map until a script places it), `model_index` / `anim_id`. The position
  is **not** the raw placement-header tile: retail's installer pre-runs each
  record's spawn prologue, and a prologue that branches on a flag can move
  the actor before the first frame is drawn. The catalog follows the branch
  that a new game takes (`man_field_scripts::placement_spawn_relocation`).
  With only the header tile, such an actor would stand on top of another one
  (town01's running kids have the same tiles as the standing kids), and dev
  records that retail parks off-map would be drawn. The resulting roster is
  checked against the actor list of a capture from a new game;
- `doors[]` - portal placements with their field-VM target map;
- `animated_props[]` - file, clip frame count, a per-prop `cyclic` flag that
  says whether the clip **runs all the time** in retail. It comes from the
  placement's bind record
  (`legaia_engine_scene::field_env::prop_spawn_free_runs`). Every actor
  starts with looping playback flags. For a door, the spawn pass stops the
  clip (`0x4C 0x35` reset-hold), and retail advances it only while the bind
  script runs, so a builder should play it once when the player comes near.
  For the windmill, the spawn pass leaves the flags alone, and the anim tick
  turns the sails all the time. If there is no bind record, the flag is
  derived from the shape of the keyframes. That test alone would be wrong
  for the windmill: its 0..179-degree spin does not end where frame 0
  starts, and it looks like a continuous loop only because the four blades
  are alike. Each instance also has its position and rotation and two door
  tags: `is_door` (the instance stands on a doorway-teleport trigger; retail
  puts a door placement on its own doorway tile, so its clip is the door's
  swing and should play when the player comes near, not loop; the tag covers
  both kinds of teleport, because a match by script tile would miss every
  map door) and `near_portal` (the instance stands on a scene-exit band, as
  a gate does). The door tags find exterior doors, and `cyclic` finds the
  clips that play once and are not near a teleport;
- `teleports[]` - retail's **intra-scene doorways**, of both kinds
  ([`field-locomotion.md`](../subsystems/field-locomotion.md) § intra-scene
  doorways): the `.MAP` kind-0 map-door table and the object walk-touch
  script doors (arm-resolved against the cold-entry flag state). Each entry
  is a trigger box (position + `half_extents` - one collision tile wide for
  a map door, the retail `0x50` contact half-extent plus a capsule allowance
  for a script door; the vertical span covers the min..max floor sampled
  around the contact, because retail's check is 2D, ignores height and
  treats the player as a point. An exact box would fail where the contact
  tile has a different floor layer than the ground in front of it, or where
  the passage to a recessed door is narrower than a player capsule), a
  floor-sampled destination, and `facing_dir` (the authored arrival facing
  as a unit XZ direction, `null` = keep the walked-in facing). Moving the
  player when they walk into the box is what retail does too: a house
  interior is an unused corner of the same map;
- `scene_portals[]` - gate-1 walk-on portal sites whose partition-2 record
  runs a `0x3F` named scene change (town exits / overworld entrances):
  trigger box, `target_scene`, the arrival `entry_xz` in the **target**
  scene's export frame, `facing_dir`, and the story-flag `conditional`
  alternative when the record branches. A build with several scenes uses
  these for teleports between scenes;
- `music` - the rendered BGM loop (`file`, `bgm_id`, curated `title`,
  `sample_rate`, `loop_seconds`, `seamless_loop`);
- `world_anim` - present when the world glb contains the baked `vdf_pulse`
  morph clip (name + loop length).

Transforms are in the **export frame**: a PSX point `(x, y, z)` exports as
`(x, -y, -z)`, a 180-degree turn about X with determinant +1, already
multiplied by `scale`. PSX is X right, Y down, Z into the screen, which is
right-handed, and glTF is right-handed with Y up, so the conversion is a
single rotation and a raw glb has the game's own layout. A glTF viewer whose
camera is at the position of retail's camera, with the same direction, draws
the same picture as retail.

The world glb, the NPC and prop files (root node `Rx(180)`, `scale` baked on
it, `conventions.npc_prop_units: "scaled"`) and every number in the manifest
use this frame, so a placement needs no mirror to compensate. The vertices
are baked in it, and the props and NPCs are converted by their root node.
Rotations include all three authored placement angles: each world-glb
instance node and each manifest prop instance (`rotation_xyzw`) holds the
record's `Rx * Ry * Rz` composition (`EnvDraw::rotate`, the kernel the play
hosts place with) conjugated into the frame, so a pitched or rolled record
(a leaning plank, a tilted sign, a video wall) keeps its tilt. A consumer
applies `position`, then `rotation_xyzw`, to a prop file, which puts it in
the same place as its still copy in the world file. The legacy
`rot_y_radians` is the same rotation's yaw alone, a plain rotation about +Y,
exact only for a record with no pitch or roll. It is the authored retail yaw
with the opposite sign, because Z is reversed in the export frame.
`facing_dir` and `entry_xz` are `[x, z]` pairs in the same frame.

The baker takes [`SceneInstance`](../../crates/actor-formats/src/scene_gltf.rs)
in the site pages' **render frame** (world Y negated, nothing else) and maps it
over in one place (`scene_gltf::render_to_export_position` /
`render_to_export_rotation`), which is why the page downloads, the Explorer's
model export and `export-glb` agree. `glb_export::export_translation` and
`export_rotation` are the same maps for the manifest.

`conventions.world_frame: "psx_rx180"` marks this frame. A manifest without it
is an older export whose world glb was the mirror image of the game, `(x, -y,
z)`, with NPC and prop files in the frame above. The Unity kit still builds
those as they always built; see [its frame note](../../scripts/vrchat-world/README.md#the-kits-frame).

### Winding

`SceneMesh::indices` keep retail's order, and a field mesh's front face runs
clockwise on the Y-down screen (the positive `NCLIP` retail's handlers keep,
[`renderer.md`](../subsystems/renderer/culling.md#the-field-pass-culls-back-faces)).
glTF's front face runs counter-clockwise and a rotation leaves on-screen
order alone, so the bake reverses every triangle. A viewer that culls by
winding then shows the same faces as retail. With glTF's rule, town01 from
three retail cameras looks the same as the double-sided render.

The walk-ground heightfield has no retail order, because the engine
generates it. Its builder winds the triangles opposite to the disc meshes,
so with the raw `hf.indices` every ground triangle would face down, and the
export would have mixed winding. `world.rs` reverses it the way
`field_ground::render_indices` does, and the page exports read
`*_ground_render_indices`. By surface area, 95% of town01's faces point up
and 99.8% of map01's.

The faces that still point down were authored that way and are correct. TMD
prims have no double-sided flag and no normal. Which side is visible depends
on the winding and on a colour word bit (`0x08000000`) that no placed object
sets. A face wound downward is an underside or an interior surface that
retail never draws from above, and a wall that retail shows from both sides
is two prims over one vertex triple (`mark_double_sided_pairs`). Materials
are nevertheless `doubleSided: true`. Retail's camera never goes behind a
building, but a VR player can, and without the back faces they would see
through the walls. There is no `NORMAL` stream; a tool that needs one can
derive it from the winding.

<a id="the-landmark-test"></a>

### Landmark test

To check that an export is not mirrored, compare pictures. Counting the
reflections in a shader chain (`u_pair_front` in `site/js/webgl-shaders.js`)
gave wrong answers in both directions.

Take a retail field state whose picture is clearly different from its mirror
image: `town01_field_card_boot` (the cave mouth is on the left) or
`town01_tetsu_topic_prompt` (the rock is on the left, the shrine on the
right of the wall). Its `retail-compare` report line has the camera: pitch,
yaw, `H`, the eye trio and the focus. The eye sits at `focus - R^T * (trio /
6)`, with `R = Rx(pitch) * Ry(yaw)` and the field's 6x base matrix
([`renderer.md`](../subsystems/renderer.md#the-field-view-matrix-where-tr-comes-from)),
and the view direction is `R`'s third row. Put both through the frame map,
take the up vector as `-Y` of `R`, and render the raw glb with a standard
look-at (`right = forward x up`), the camera any glTF viewer builds. Nothing
in this set-up can hide a mirrored file. Compare the picture with retail's
frame and with its left-right flip. The export must be closer to the
unflipped frame; a mirrored file would be closer to the flipped one.

## Verification

The handedness is tested without disc bytes in
`crates/engine-export/src/glb_export/handedness_tests.rs` and `scene_gltf`'s
own tests: a synthetic pitched, rolled and yawed record's world vertices
match `EnvDraw::rotate` through the frame map; the prop file placed with the
manifest's numbers gives the same points without any mirror; the bake's
determinant is +1; a triangle retail's `NCLIP` keeps is front-facing by
glTF's rule.

Disc-gated oracle `crates/engine-export/tests/glb_export_real.rs`: assembles
town01, bakes all three kinds of file, validates every glb container (magic,
length, JSON chunk), asserts the sky filter, the bind-resolve that feeds the
prop split, clip counts against manifest cross-references, both kinds of
doorway teleport plus the map01 gate portal, the door tagging, the shoreline
morph targets + `vdf_pulse` animation, the ground's up-facing winding, and
every animated prop instance against its still copy in the world file.
Skip-passes without `LEGAIA_DISC_BIN`.

<a id="faithful-vs-approximated"></a>

## Accuracy

Geometry, textures, packet-colour shading, placement transforms, floor
heights, the walk surface, the doorway trigger/landing data, the shoreline
morph deltas and the BGM render come from retail-parity kernels. The rest
differs from the game, because the export is static:

- NPCs loop a clip instead of running their field-VM scripts.
- Animated props other than doors run all the time instead of waiting for a
  script.
- A door opens when the player comes near (the kit's `LegaiaDoor`) and does
  not play the full sequence of the door record.
- The *arming* of the morph follows the engine's scene-entry pulse
  enhancement, not a retail cue.
- Script doors use the story flags of a new game.

The manifest's `kind` / `dialog` fields can be used to add more (dialog
lines from the MES corpus, shop counters).

The kit's builder also has optional enhancements. Its **realism** foldout
has lit vertex-colour materials with generated normals + a sun, a day/night
cycle, sky + fog, procedural grass, black interior-room shells with window
light, texture smoothing, synthesized ambience and wandering villagers.
There is also an **equipment rack** placer, which puts the `--items` export
near the spawn as grabbable pickups. All realism features are on by default.
With all of them off, the build has retail's shading. They use no game data
and are documented in
[`scripts/vrchat-world/README.md`](../../scripts/vrchat-world/README.md#optional-realism-enhancements).

The same builder can also add furniture that is common in VRChat worlds: a
mirror (off by default, local, auto-off), a synced video TV over the SDK's
AVPro + Unity players, a card table with sittable stools and a 52-card
pickup deck (hold'em by day, a five-card "poker night" run by a villager
after dusk, blackjack), and posters on the town's own walls from a settings
list. All of it is built from primitives, generated textures and SDK
components. A slot list can add any prefab asset that is already installed
in the project (the SDK's pen system, QvPen, ProTV, a community deck). The
guide and a list of community prefabs with their licences:
[`scripts/vrchat-world/README.md`](../../scripts/vrchat-world/README.md#common-prefabs).

Hand-tuned corrections a specific scene needs (delete a generated object,
keep listed NPCs from wandering, drop an NPC, override the spawn, aim the
VRC scene descriptor at the spawn marker) live in a per-scene kit file,
`Assets/LegaiaWorld/Settings/<scene>.settings.json`. It contains only tuning
data and no game content, and is documented in
[`scripts/vrchat-world/README.md`](../../scripts/vrchat-world/README.md#per-scene-settings).

## The playable slot machine

The kit also builds the casino slot minigame as a cabinet in the world. It
uses separate files, not the output of `export-glb`: `asset slot-art`
decodes the slot overlay (PROT 0975) and the art pack (PROT 1200) into PNGs
and a manifest with the payout table, the disc's scene-geometry tables and
the retail projection constants
([`extraction.md`](extraction.md#sub-asset-extraction-asset)). An editor
menu puts the whole retail screen (reel drums calculated for each frame,
glass furniture, dot-matrix marquee, paytable) onto a cabinet mesh's screen
face, using the retail software projection. An UdonSharp port of the
engine's rules kernel
([`minigame-slot-machine.md`](../subsystems/minigame-slot-machine.md)) runs
the machine. It is checked against a rules-parity fixture in the repository,
which is generated by
`crates/engine-minigames/tests/slot_verify_fixture.rs`. You have to provide
the cabinet mesh yourself (any model with a flat screen face works; without
one, the screen is placed by hand and fallback buttons are generated). The
guide, with notes on what is faithful and what is approximated:
[`scripts/vrchat-world/README.md`](../../scripts/vrchat-world/README.md#the-casino-slot-machine).
