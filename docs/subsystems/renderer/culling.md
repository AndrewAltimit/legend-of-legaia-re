# Renderer: culling and near rejects

Part of [the renderer](../renderer.md): no distance culling, stub meshes, back-face culling and the near rejects.

The port hides nothing that retail would show: no draw-distance heuristic and no LOD.
Outside PSX mode it also skips what cannot reach the picture
([below](#what-the-port-skips-outside-the-picture)). The field draw lists (`field_placement_draws`, `field_terrain_draws`, the ground
heightfield, the posed props, the NPCs) are resolved once at scene load; a town is a few
hundred draws of a few thousand triangles. Only retail's own rules remove geometry:

| Rule | Where | Port |
|---|---|---|
| Visible-tile crop | Retail's render library walks only the `.MAP` cells inside the camera's visible tile window ([encounter.md](../../formats/encounter.md#the-scratchpad-window-0x1f8003e8eb)), clipped to the walk region (`FUN_801F7088` prologue) | `engine-scene::field_view_window`; both hosts gate the terrain draws (`terrain_draw_visible`) and the ground index list on it |
| Actor cull | Placed objects and NPCs | `placed_actor_visible` / `npc_actor_visible` over `World::field_actor_culled_at`; the play page reads the NPC half as `play_npc_culled` |
| Back-face cull | Field pass and battle bodies | [below](#the-field-pass-culls-back-faces) |
| Placed-object near reject | Field actor draw walk | [below](#the-placed-object-near-reject) |
| Per-primitive near reject | Every per-prim handler | [below](#the-per-primitive-near-reject) |
| GPU polygon-size limit | The GPU itself | [the GPU polygon-size limit](limits.md#the-gpu-polygon-size-limit) |

## What the port skips outside the picture

[`renderer::view_cull`](../../../crates/engine-render/src/renderer/view_cull.rs) drops a
mesh from the ambient-occlusion pre-pass and the frame pass when all eight corners of its
box lie outside the same edge of what the pass draws (the pre-pass
[reaches past the picture](../renderer-port/enhancements-filters.md#the-band-past-the-picture)), and does the same for each semi-transparent
primitive, which would otherwise be sorted and drawn on its own. The GPU would clip all of
it, so the pixels are the same either way. On a frame with the overworld's bend, which moves
corners up and down, only the left and right edges and the plane behind the camera are
tested. PSX mode moves corners in its vertex stage, so it submits everything. The shadow
pass has its own test, against each light's view.

A map with many semi-transparent primitives gains the most: the sample expansion pack's
village holds 96,000, of which about a tenth are in the picture.

The play page leaves out the same primitives by the same test (`semiPrimsOff` in
`webgl-tmd.js`) and whole placements by `boxOffScreen`, judged for all its passes against
the pre-pass's wider frame (`cullReach`). It sorts only what is left, and
writes each mesh's sorted indices to the GPU once a frame.

<a id="the-crop-follows-the-framing"></a>

## Visible-tile crop and framing

The tile window is sized for retail's
frustum. Under the play-window's default `CameraDistance::Far` (a preset
alone) the crop and the actor cull walk the window widened to the preset's
scale; under the drag / tilt / zoom knobs or `F3` the map is drawn whole and
the actor cull goes off with the crop
([engine.md](../engine/fidelity.md#the-visible-tile-crop-follows-the-framing)).

With a free player, a camera focus outside the latched region box turns the crop off and the map is
drawn whole. Under a scripted shot, or while a script holds the player, the crop stays on and may
leave nothing to draw, as in retail
([camera before the first shot](../cutscene/timeline-port.md#camera-before-the-first-shot)).

<a id="the-clip-volume-holds-the-whole-scene"></a>

## Clip volume

The clip planes are sized to contain an entire scene from any viewpoint, not to frame
the current view:

- [`window::SCENE_FAR`](../../../crates/engine-render/src/window.rs) = `1e6` for
  every camera. A field map is `128 x 128` tiles of 128 units (about 23 k
  units on the diagonal), and the overworld walk camera composes a 6x world
  scale onto `psx_camera_mvp`, so eye-space depth there runs to about 140 k.
  The far plane costs no depth precision because the renderer runs
  reversed-Z ([coplanar surfaces: retail's ordering model, the port's depth policy](coplanar.md)).
- `window::scene_clip_planes(distance)` gives the orbit-family cameras
  (`orbit_camera_mvp`, `world_map_camera_mvp`, `walk_view_camera_mvp`,
  `cutscene_camera_mvp`) a near plane of `distance * 0.005` clamped into
  `[0.05, 8]`: a few units in front of the lens on any scene-sized framing,
  while the asset-viewer's unit-radius TMD previews keep a sub-unit plane.

Both are pinned by `camera_tests` in `window.rs`: a full-size field map's
corners must project inside the depth range, and the near plane must stay
within a few units of the lens at every framing distance.

An actor slot is not drawn until something spawns it. `World::init_scene_animations`
binds every actor slot `K` to scene TMD `K` ahead of time so a field-VM spawn finds its
mesh; slots nothing spawns stay bound, inactive and at the origin. Retail's scene load
(`FUN_8001E890`) registers the TMDs in the pointer table and allocates no actor for
them, so the port's per-actor pass draws a slot only through `World::actor_slot_drawn`
(bound **and** active). In `uru` the scene pack's sky and cliff geometry surrounds the
origin, so drawing unspawned slots fills the frame.

Some spawned slots have no body either. The MAN loader creates its submode driver and
scene actor from a handler descriptor, and the port's pool hands handler actors out from
the top down, ahead of the pre-bind. On a pack past 62 TMDs (nearly every field scene)
those are slots the pack covers. Retail allocates both through `FUN_80020DE0` with no
model. In the RAM of the retail state `town01_field_card_boot` the scene actor's node
(handler `0x801DBE9C`) has no object table (`+0x44` zero), draw kind `0` at `+0x56`, and
the renderable bit `0x08000000` clear in `+0x10`; only `FUN_80024D78` builds an object
table, and nothing calls it for these.

The pre-bind therefore skips a slot that a handler descriptor filled, and no reader (the
draw, the floor snap `snap_bound_actors_to_floor`, the host trace's bound-actor list)
sees a mesh there. When these slots were bound, they put a stretch of `town01`'s
palisade (TMDs 62 and 63) in front of `P2[4]`'s opening shot, which looks at
`(0, 0, 0)`. The draw gate also gives a handler actor only the model a spawn gave it
(`tmd_ref`). Both cases are pinned by
`crates/engine-scene-host/tests/field_unspawned_actor_draw_disc.rs`.

**The site play page** (`site/js/play-view-frame.js`) applies the same crop and actor
cull and removes nothing visible. It also skips draws that cannot produce a fragment.
Outside PSX mode, a body whose box lies wholly past the left, right, top or bottom of
the clip volume is left out of `renderAssembled`'s passes, at the same draw order. A
posed actor or a morph that neither the camera nor a light can reach is not built until
something can ([browser host](../browser-host.md#settling-a-frames-draws)). The picture
is the same as with every body drawn, and the frame-hash oracle pins that. PSX mode
keeps every draw, because the GTE's register limits can move a far corner from off
screen to on.

A per-body occlusion cull (drop a body the eye-to-player segment pierces) does not work
even in exact segment-vs-AABB form. Placement boxes are axis-aligned over whole terrain
tiles, walls and buildings, so the segment sweeps through a neighbour's box and makes it
blink out. Both hosts handle a wall between lens and player per fragment with the
[camera-occlusion fade](../renderer-port/enhancements-lighting.md#camera-occlusion-fade-enhancement-not-retail).

<a id="a-cutscene-scenes-stub-meshes"></a>

## Stub meshes in cutscene scenes

A scene that only ever plays a cutscene can ship a map whose rooms have nothing to draw.
`taiku2` reuses `taiku`'s whole `.MAP` (the same object grid, terrain cells and
teleports, the save statue at tile `(76, 12)` included), but its own pack (PROT 426)
replaces 78 of the 123 room meshes in `taiku`'s pack with a three-vertex, `32`-unit
stub. The stubs are the rooms its arrival scene never frames. The tower round the save
room is pack slots `48..=51` in `taiku` and stubs in `taiku2`; the throne room where the
scene plays keeps its meshes.

The port draws what is on the disc, so a free roam in `taiku2` shows the rooms' floors
(the ground layer, which comes from the walk grid) with no walls, and `taiku` draws the
same room whole. Retail never shows those rooms in `taiku2`: the scene is a
[pass-through](../engine/picker-arrivals.md#pass-through-scenes), and the scene picker
plays it as one. A retail capture of the save room (`taiku_field_card_walk`, the player
poked onto the `(71, 34)` teleport into it) matches the port's `taiku` frame.

The first dialogue line of the arrival scene pans the camera low past the throne-room
stair block at tile `(48, 20)`, and black slabs cover up to 85% of the lower three
quarters of the frame for about a thousand frames. Retail draws the same slabs. The
block is pack slot 63 (PROT 426 `+0xC0B0`), one object of two groups: four textured
treads (mode `0x3D`) and six untextured flat quads (group mode `0x29`, every colour word
`0x28000000`, flat black) for the block's inner risers and walls. They face the eye on
that pan, are well clear of the near cut, and are not stubs, so nothing rejects them.
`taiku2_field_door_hop` run on PCSX-Redux with no pad input, sampled every 50 frames,
shows the slabs at the same places on the same shots as the port at a 301-tick offset:
the black share of the lower three quarters of the frame runs `0.21 -> 0.84 -> 0.20` in
both, within five points, clean and PSX framing alike.

<a id="the-field-pass-culls-back-faces"></a>

## Back-face culling

Retail rejects the back faces of every field mesh. Each per-prim handler
behind `FUN_80043390` runs `NCLIP` after the `RTPT` and ANDs the signed area
with a mask before the sign test - in the quad handler `FUN_80043768`,
`mfc2 s2,$24` / `and s2,s2,s3` / `blez s2` at `0x80043808..0x80043818` - and
a quad is kept when either of its two triangles faces the eye (the leaves
differ on an [edge-on half](dispatch.md#winding-test)). The dispatcher
loads the mask as `0xFFFFFFFF` and lowers it to `0x7FFFFFFF` (every area
non-negative, so both sides draw) only when its colour argument carries bit
`0x08000000` (`0x80043520..0x80043540`).

A field actor's colour word `actor[+0x74]` starts as `0x00808080` (`FUN_80020DE0` at
`0x80020F3C`), and both placed-object spawners only OR in `0x40000000` or `0x10000000`
(`FUN_8003A55C` at `0x8003A730..0x8003A76C`, the window sweep `FUN_801D7B50` at
`0x801D7D78..0x801D7DB4`), so no placed object is double-sided. A retail
`first_town_interactive` capture agrees: no drawn actor has the bit.

Both hosts read the cull mode from one kernel, `camera_frame::nclip_cull_mode`:

| Pass | Cull |
|---|---|
| Field (`SceneMode::Field`), and a cutscene camera on any other non-overworld mode | back faces culled (mode `2`). Drawn both-sided, a sky dome seen from outside paints its outer shell over the scene (`korout`, `retona`) |
| Dance hall | culled. It is a field-shaped pass: game mode `0x19` is one of the three `FUN_80026CE4` runs the decoration pass `FUN_801F7088` for, and a live dance capture has its placed actors' colour words at `0x40808080` ([`minigame-dance.md`](../minigame-dance.md#the-camera-keyframe-track)) |
| World map | the ground both sides (its continent terrain's winding parity is the world-map pass's); every object draw past it (decorations, landmarks, actors) culled under the field's parity (`camera_frame::world_map_object_nclip`, [world map](../world-map/render-paths.md#per-slot-delta-vs-scus-sibling)) |
| Battle stage | both sides |
| Other minigame venues | both sides, less the far face of a sheet modelled twice in the clean frame (`venue_link::mark_twins`) |
| Battle **bodies** | culled per draw under the field's parity, word `2` (`BattleActorDrawPlan::nclip_mode`; `Renderer::set_draw_nclip` natively, the placement `nclip` on the play page) |
| **Draw-kind-4 nodes** (default-arm and sprite-arm meshes) in battle and the field-shaped passes, and the ground shadows | front faces only when the colour word lacks the double-sided bit (`FxMeshModel::single_sided`; both hosts drop the rest through `effect_draws::retail_front_faces` before upload / bake and draw what is left both-sided) |
| **Mesh parts** (summon and move-FX parts drawing an effect-library mesh) in the same passes | the same, per part (`FxPartModel::single_sided`): the native pass culls the resolved mesh before upload, the play page bakes it culled |

Of the field's draws, only a move-VM part or node can have the bit in its word. The
field FX parts (`World::active_field_fx_part_draws`) pass it on as
`ColourWord::double_sided`. The native window marks such a draw both-sided
(`FxFrame::push_draws`), and the play page drops a single-sided part's back faces before
baking its both-sided effect mesh. `opdeene`'s light cone (`0xC9000000`) is therefore
not dropped by the field pass's cull. The field's draw-kind-4 sheets follow the battle
rule: `kor`'s camera-facing steam sheets have `0xC9000000` and keep both faces on both
hosts. The native field pass's own cull does not judge them by winding, and the play
page does not draw every node both-sided. The overworld and the minigame venues keep
drawing these both-sided.

A draw-kind-4 node is built by its emitter and then goes through the ordinary model draw
(`0x8001B160`), so its packets reach the dispatcher with the node's own colour word too,
and a word without `0x08000000` keeps the winding test. A mesh part goes through the
same model draw and follows the same rule. Two examples:

- Puera's twenty-three crystals (PROT 0922 record `0x801F989C`, effect-library mesh
  `0x19`, word `0xC1000000`, additive) are gouraud triangles in `(0xFF, 0x9F, 0x9F)` to
  `(0xFF, 0x60, 0x60)` over the grey `(112, 112, 112)` texel of the `(960, 496)` patch.
  Drawn both-sided, each crystal added its far wall over its near one and saturated to
  white. With the back faces dropped it is pink, as in retail.
- Neo Star Slash's arm-5 caster cylinder (PROT 0960 record `0x801F8D44`, word
  `0xC1000000`) is a textured radius-`0x800` wall. Drawn both-sided, its far wall adds a
  second orange layer over the whole arm-6 frame.

The ribbon emitter `FUN_801CFA48` joins the same model draw as the other two
(`0x8001B120`, then `0x8001B160`), so the node's word decides for it too. All five ribbon
records on the disc have `0xC9000000` and keep both sides
(`effect_ribbon_carriers_real.rs`).

Battle bodies go through the same dispatcher with their render node's colour word, which
never has the double-sided bit. On an opaque body the depth test hides the far side
anyway. On a semi-transparent one (the near-camera ghost, a defeat fade) both sides add,
and an unculled body draws about twice retail's brightness.

## The placed-object near reject

Retail has no near-plane clip on the per-prim path; for placed objects the
field actor draw walk drops the whole object first. `FUN_8001ADA4` runs
`MVMVA` on each drawn actor's world position (`cop2 0x480012` at
`0x8001AE20`) into `+0x2C..+0x34`, then dispatches on the draw kind `+0x56`
through the jump table at `0x8001042C`. The placed static object's arm, kind
`5` at `0x8001B1A8`, skips the draw when the render scale `+0x72` is
non-zero, the view depth `+0x34` is below `0xA0` (`slti v0,v0,0xa0` at
`0x8001B1C0`) and `+0x52` does not carry `0x20`. The kind-`1` and kind-`2`
arms test the same depth against `0xA1`.

An object whose origin is within 160 view units of the eye, or behind it, is therefore
not drawn, where a per-pixel near clip would draw its inside. The Thunder Ravine walk-in
(`nilboa`, the Delilas intro) puts its cutscene camera inside an additive mist shell
(placement at `(11840, 0, 13784)`), and in retail that actor is at view depth `-423`.

The view units are retail's. The field base matrix `DAT_8007BF10` folds a `6x` world
scale into the rotation, so `+0x34` is six times the depth of the port's `1x` camera,
and the reject reaches about 27 world units in front of the eye, not 160. `vozz`'s
Genesis Tree close-up (`vozz_tree_closeup_noa_vahn`) distinguishes the two readings. The
shot's eye is inside the clearing's sky shell (placement at `(13248, -480, 13248)`, pack
mesh `46`, a ring of night-sky quads), whose actor reads `+0x34 = 344` in the state's
RAM while the port's clip `w` is `57.4`. Retail draws the two shell quads in shot
(ordering-table packets at depth `508` / `591`, tpage `0x9A`, CLUT `0x7E80`). When the
port compared in `1x` units it rejected the shell and drew the sky black. Grade
`capture`.

The `+0x52 & 0x20` exemption comes from the `.MAP` object record: `FUN_80020F88` copies
the record's `+0x12 & 0x3E8` into `+0x52` (`0x80021004..0x80021010`) for an actor with
`+0x10 & 0x8000`, which every placed object has (the copy under `+0x10 & 0x100000` masks
with `0x380` instead and drops the bit). The port stores it as
`EnvDraw::near_reject_exempt` (record `+0x12 & 0x20`, placed objects only), and both
hosts pass it through `field_env::placed_draw_near_culled` (the native window via each
placed draw's `CellKey`, the play page by the draw's `placeIdx`). `edkorout`'s two sky
shells at `(8512, 8000)` have it. In the credits' window shot their origin is beside the
eye, and a retail film of that shot shows the sky through the window (`+0x52 = 0x20` on
both in its RAM), not the black a near reject would leave.

The draw-kind-`4` case makes the same test after its emitter has built the node's
geometry (`0x8001B160..0x8001B1DC`). A node on render mode `6` (`+0x5A`) is skipped
under view depth `0xA1`, any other with a non-zero `+0x72` under `0xA0`, unless `+0x52`
has `0x20`. The depth is that of the world position under the camera
(`0x8001AE0C..0x8001AE34`), not that of the draw's camera-relative placement.

The depth is measured only for a node whose `+0x10` has `0x80` (`0x8001AE00`); any other
stores `+0x34 = 0x7D0` (`0x8001AE40`) and always draws. Move-VM op `0x15` clears the bit
with a `+0x52` that sets `0x400`, so a camera-relative node (`+0x52 & 0x780`) is never
skipped. Gimard's camera-locked fans read `0x00044800` beside `+0x52 = 0x780` in a
`--retail-parts` recording; judged by their camera-space origin they would be dropped
(Gimard's film reads `.985`).

A cast's ring, fan or tube whose origin the camera passes is therefore dropped whole, in
battle as on the field. Nova's whirlwind wall (PROT 0913, records `0x801F87F0` /
`0x801F8790`, a cloud-textured tube) is an example: a `--retail-parts` recording reads
the wall's `+0x34` falling through `129` and on to `-1089` as arm 16's camera rises up
the tube, and a RAM image of that arm has no packet of it. Both hosts drop such a node
from the shared draw-kind-`4` list (`effect_ribbon::node_near_reject_depth`, tested in
`effect_draws::effect_model_draws` on the node origin's `SZ`). Grade `disassembly` +
`capture`.

Both hosts call `field_env::placed_origin_near_culled` (through
`placed_draw_near_culled` where the draw is known) for each placed draw with the
origin's clip `w` under the frame's camera. The callers are the native placed, colour
and posed-prop passes, and the play page's placed draws through the
`field_placed_near_culled` export. The test runs only from **retail's vantage**
(`engine-world-views::field_view_window::retail_vantage`): `F3` off, and a battle frame,
a scripted shot (the cutscene camera reads none of the user's knobs), or the follow
camera at `CameraDistance::Retail` with the drag / tilt / zoom knobs at identity.

The rule judges a whole object by its origin, which is a fair proxy for the object's
extent only inside retail's frustum. A follow camera swung, tilted toward the horizon or
wheeled in close puts a large ground slab's origin beside or behind the lens while most
of the slab is in shot, and the reject then removes all of it. `town01`'s floor lost
slab-sized chunks as the camera swung (standing at `(3360, 5824)`, orbit `5.5`, tilt
`-0.5`, zoom `0.7` on the play page, the slab in the foreground drops; it returns with
only the reject lifted). Outside retail's vantage the object therefore draws, and the
[per-primitive near reject](#the-per-primitive-near-reject), which stays active, trims
the primitives at the lens. On the same swung views that rule keeps a rock or trunk the
lens has entered from painting across the frame, and it drops no floor there.

## The per-primitive near reject

The per-prim handlers have a finer test. After `AVSZ3` / `AVSZ4` each reads `OTZ` back
and drops the primitive when it is below the scratch halfword `0x1F80037E` (kind 13,
`FUN_80043768`: `mfc2 s2,$7` / `sub s1,s2,t4` / `bltz s1` at `0x80043868..0x80043874`;
kind 15 at `0x80043D6C`). The dispatcher loads that floor into `t4` per group
(`lhu t4,0x6A(t2)` at `0x8004359C`, `t2 = 0x1F800314`) and stages `ZSF3 = 0x555 >> s` /
`ZSF4 = 0x400 >> s` from the ordering-table shift byte `0x1F8003A4`
(`0x80043568..0x8004357C`), so `OTZ` is the mean corner `SZ` shifted by `s`.

The scene init writes the floor as `0x10` (`FUN_8001D424` at `0x8001D4E8`,
`FUN_8001DCF8` at `0x8001DD5C`), and the catalogued PCSX-Redux states have `s = 3` on
the field and `s = 2` in battle. A field primitive whose mean `SZ` is under 128, or a
battle one under 64, is therefore not drawn. The field camera folds a 6x world scale
into its rotation ([the field view matrix](view-matrix.md)), so a field `SZ` is six
times the port's `w` ([the register limits](limits.md#the-gtes-register-limits) measure
it), and the cut drops primitives within about `21` units of the eye. `SZ` saturates at
`0`, so a corner behind the eye pulls the mean toward zero rather than below it. As an
example, the evolved-Cort approach in `jouine` puts the camera against a root-wall body
that a per-pixel clip would stretch across the frame.

Both hosts reproduce the cut in their mesh vertex stage through one kernel,
`legaia_render_kernels::prim_near_reject`. Every vertex carries its primitive's
corners (a split quad's two triangles share one record; a vertex two
primitives weld is never rejected); the stage computes the same integer
`OTZ` from the draw's matrix and parks a rejected primitive's corners outside
the clip volume. `camera_frame::prim_near_cut` picks the shift per pass -
field and battle only, never under the debug orbit. The battle floor takes no such cut
([a tile behind the eye](../battle-stage-camera/background.md#a-tile-behind-the-eye)). The native renderer
stages it with `Renderer::set_prim_near_reject`, the play page with
`TmdRenderer.setPrimNear`.

An actor that draws ten buckets nearer (`+0x10 & 0x80800000`) has a higher floor on the
field. `FUN_8001ADA4` lowers the ordering-table base by `0x28` for its draw
(`0x8001B204..0x8001B21C`), and the leaf links at `base + (OTZ & 0xFFFC)`
(`0x80043D74..0x80043D78`). `0x28` is in bytes, ten four-byte entries. (The battle body
draw reads bit `0x800000` the other way and links [twenty entries
farther](../renderer-port/link-order.md#an-arts-ghost-links-farther).) A field primitive under `OTZ = 0x28` goes into a slot in front
of the table's first. The packet is built, and `DrawOTag` never reaches it. The Muscle
Dome's arena shows this. The ring's fence has the bit, and on the winner's shot one of
its panels is beside the lens at `OTZ = 25`. The RAM image has that packet at slot
`0x800A3030` while the table starts at `0x800A3040`, and the recording shows no fence
there. The port applies the floor `prim_near_reject::NEAR_BASE_OTZ` to such a draw on
both hosts, in every mode. Grade `disassembly` + `capture`. The battle table was not
read for the same case, so battle draws keep the leaf's own floor.

Each corner's depth floors to an integer within `1/64` of a unit
(`prim_near_reject::SZ_FLOAT_SLACK`, the same constant in the WGSL and GLSL).
Retail's `SZ` is an integer the GTE computes from integer inputs; the port's
is a float composed through the camera's matrices and carries a few
thousandths of error. Puera's arm-12 glow ring is locked in view space at
`SZ = 64`, its mean `OTZ` in battle exactly the floor `0x10`: floored
without the slack, a corner at `63.999` would drop the whole ring on about
one frame in ten.
