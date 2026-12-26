# Renderer: volumetric ground fog

Part of [the renderer](../renderer.md): the volumetric ground fog knob.

Retail's only fog is the `fog_set` puff pool
([field fog sheets](vram-passes.md#field-fog-sheets-fun_8003f348)): additive billboards
that drift on fixed per-region headings and ignore every actor. The port adds a low mist
bank on top of it in the scenes that look misty or dark, and the characters part the
mist as they walk. None of this is in retail, and it never changes the puff pool.

**Simulation**
([`render-kernels::fog_volume`](../../../crates/render-kernels/src/fog_volume.rs),
`World::tick_fog_volume`). A 64 x 64 disturbance grid, recentred on the player in
whole-cell steps, stores a density multiplier (`1.0` = undisturbed bank) and a 2D
velocity per cell. Everything outside reads as undisturbed, so a recentre scrolls the
field instead of restarting it. Once per sim tick, after every actor has moved:

1. each mover carves the density around its feet (harder with a full stride,
   a slow pocket standing still) and hands the cells its stride plus an
   outward shove;
2. the grid is advected semi-Lagrangian through that velocity plus the
   scene's drift, diffused, damped, and refilled toward the undisturbed
   bank.

A wake opens behind a walker and closes over several seconds. The movers are
the drop-shadow population - the player and every placed field channel with
a position - and every active body in battle. The step uses only `f32` basic
operations and `sqrt`, so it is deterministic across hosts and tied to the
tick, never the frame rate. Unit tests pin the determinism, the wake, the
refill, the teleport rule and the recentre.

<a id="which-scenes"></a>

## Scenes with fog

Some scenes have a tuned style, chosen by CDNAME label, because their own art looks
misty or dark: `town0b` (Rim Elm under the Mist), `dolk`, `vell`, `vozz` and `keikoku`.
Any other field scene whose retail fog pool is live (gate `_DAT_8007B854` raised with an
enabled section-4 region) gets a default style. Following the live pool keeps the bank
out of places where the story has lifted the Mist: the region enables are rewritten from
the area's Mist-lift flag at every entry, so a thawed town such as `bubu1` has no bank
once its flag is set
([field ambient fx](../field-ambient-fx.md#the-fog-pool-spawner-records-render-pass)). A
battle keeps the style of the field scene it was entered from and runs its own grid in
raw battle-stage units, centred on the arena. A new scene label starts a new bank; a
style eases in and out over about a second and a half.

<a id="where-in-a-scene-outdoors-only"></a>

## Placement within a scene

A town's house rooms and a castle's
halls are walk areas of the same scene map, and a door is an intra-scene
warp to one
([encounter.md](../../formats/encounter.md#the-window-is-not-cleared-with-the-scene)),
so a scene-level choice cannot keep the bank out of them. Two rules do:

- **The fog-region table**, retail's own spawn test for the puff pool. A sheet-mesh
  vertex shows the bank only where the first region whose open box contains its tile is
  enabled (`fog_volume::region_weight`; the spawner's test at `0x801D6320..0x801D63B8`),
  folded into the vertex's floor weight. `town0b`'s one region covers the Rim Elm
  streets and none of the rooms beside them. Several scenes put boxes keyed on flag
  `0x007` ahead of an area-wide region, which cut holes in it once that flag is set. A
  script that rewrites the enables re-samples the sheet.
- **Door-reached areas** (`fog_volume::InteriorTracker`), for scenes whose table has one
  region over the whole map (`dolk`'s halls and rooms). The bank labels the 4-connected
  open-floor areas the collision grid leaves. The area the player is first seen in is
  open ground. Walking into another area keeps the current class (a stair without floor
  bits splits one street in two). A warp into an unclassified area makes it an interior
  when it is room-sized (at most 800 sub-cells), open ground otherwise. In an interior
  the scene raises no bank, the door's cut drops it at once, and a fight opened there
  inherits none; walking back out eases it in again.

The second rule does not apply to retail's own pool: in `dolk` it spawns in the halls
and rooms as freely as on the plaza.

## Drawing

The frame (`World::fog_volume_frame`) contains the density grid as bytes, the sheet
mesh's floor heights (a 48 x 48 quad grid sampled from the live walk-ground floor,
re-sent only when it moves), the colour (folded with the scripted screen tint, so the
fog fades to black with the picture), the opacity, the accumulated drift and the
soft-intersection distance. Both hosts draw it as twelve instanced horizontal sheets
packed toward the floor (quadratic spacing), alpha-blended, writing no depth. The pass
runs after every 3D draw and before the screen-primitive layer and the HUD. A fragment's
opacity is the product of:

- **structure** - three domain-warped value-noise octaves, each drifting at
  its own rate, plus a slow bank octave, gated through a smoothstep into
  bright crests and clear gaps;
- **height** - each crest has a soft top and a steep profile under it, so
  the bank is thick at the ankles and gone by the knees;
- **disturbance** - the density grid (bilinear), where the wakes show;
- **soft intersection** - the sheet fades over a view-depth span as it nears
  the scene surface behind it. The stored depth is turned back into view
  depth through the frame matrix's own mapping `ndc = A + B / w`, read off
  its third and fourth rows;
- **slope and rim** - a sheet draped down a cliff fades by its screen-space
  normal, and a radial fade hides the sheet mesh's rim.

## Floors only

The sheet mesh follows the walk-ground floor, so where the
floor steps between two tiers a sheet would stand up as a fin. Each mesh
vertex carries a floor weight that falls to zero when it steps more than
`FLOOR_STEP_HI` to any neighbour (`FogVolume::ground_weight`). The world map,
the boot UI, the minigame venues and a VR session draw no bank.

<a id="on-the-drawn-ground-spilling-off-its-rims"></a>

## Fog height and ground edges

The walk grid covers the whole `0x80 x 0x80` tile map, so on its own it cannot say where
the floor ends. `teien` (the Sky Gardens, a tower top ringed by open sky) reads as one
floor out to the map's edge, and a bank based on the grid alone lies flat across the
empty air. Each field scene therefore has a **ground coverage field**
([`fog_volume::FogGround`](../../../crates/render-kernels/src/fog_volume/ground.rs),
built at scene load by
[`engine-scene::fog_ground`](../../../crates/engine-scene/src/fog_ground.rs), which both
play hosts call over the same static draw lists their occluder set uses):

- **Rasterised from what is drawn.** Every static terrain and placement triangle
  (including the blended and cutout prims the occluder set drops) and every
  walk-heightfield triangle facing within about 50 degrees of level writes its height at
  each 64-unit cell centre it covers. A surface more than `ROOF_CLEARANCE` above the
  walk floor under it is a roof, hedge top or canopy: solid, but not floor. The highest
  of the remaining surfaces is used.
- **Open air is found from the border.** The solid cells are closed by one cell, so that
  a seam does not count as a crack, and then the empty cells are flood-filled from the
  field's border. Enclosed pockets (a hedge maze's tops, a roof, a pit) stay covered at
  the nearest floor's height, so the bank continues through them and the scene's own
  depth hides it there. Only the open air outside the floor is uncovered.
- **Distances.** A two-pass nearest-site sweep gives each cell its signed
  distance to the edge and, off the floor, the floor cell it is nearest.

The sheet mesh lies on the field's floor height where there is one, so the bank follows
terraces the walk grid does not author.

- **Spill.** Past a rim, within `SPILL_REACH`, a vertex takes its rim's height lowered
  by `spill_drop` at `spill_weight` (thinning to nothing at the reach). It is exempt
  from the floor-step test and uses its rim's fog region. The reach is short against
  `SPILL_DEPTH`, so past a slight bow over the lip the curtain falls almost straight
  down, close to the wall face.
- **Haze.** Further out, to `HAZE_REACH`, a vertex lies `HAZE_DEPTH` below its rim at
  `haze_weight`, which is nothing next to the rim and thickest at `HAZE_PEAK`. It is
  zero wherever something drawn stands above that plane, so the haze never lies on a
  lower roof or slope. Past the field's edge it continues off the nearest border cell's
  rim. The mesh stores a haze vertex as a **negative** weight, so the shaders can tell
  the two apart.

The field is also uploaded once per scene as a small RGBA8 texture (`FogGround::texels`:
coverage, spill, flow), and the shaders use it to fade the bank across `EDGE_SOFT`
either side of the edge at fragment resolution. On the spill they draw falling fog
rather than a sheet, from `fog_volume::FOG_SPILL_CONSTANTS`:

- **Pour mask.** A low-frequency noise along the rim (the coordinate across the flow
  direction, the texture's distance gradient) decides which stretches pour and which
  barely do. It changes in place and does not scroll.
- **Tendrils.** Noise narrow along the rim and long down the fall, swaying
  slowly, thresholded higher the further it has fallen so the tendrils part
  and thin; a high-frequency erosion term near the threshold rags their
  edges, and a second noise breaks them into falling puffs.
- **Smoothing along a diagonal rim.** The flow direction is the gradient of the field's
  edge distance. That distance comes from cell centres, so it steps once per cell along
  a rim diagonal to the grid. The field smooths it about the rim (three box passes)
  before the shaders or the sheet mesh read it. Without the smoothing the curtain
  pinches into a row of V's, one per cell step.
- **Speed.** The fall coordinate scrolls one noise cell per `SPILL_FLOW_TICKS`; the
  second octave and the puffs move at their own rates, so the pattern changes as it
  falls.
- **Thickness.** The vertex stage spreads the sheets outward down the curtain
  (`FOG_SPILL_CONSTANTS[3]` world units) instead of stacking them upward, and a sheet
  seen edge-on fades by its facing to the eye (the eye recovered from the matrix), so a
  curtain seen from the side is not a stack of bright lines.

The haze draws as broad, soft banks (`FOG_HAZE_CONSTANTS`): a stack several times the
bank's height, thickest mid-stack, drifting slower than the bank, at a faint gain. A
frame without a field (battle, or a host that built none) binds one full-coverage texel,
has no haze vertex, and draws only the bank.

<a id="reading-scene-depth-differs-per-host"></a>

## Reading scene depth

The native renderer splits its
scene pass around a fog pass that attaches the depth target read-only and
samples it as a texture (the target carries `TEXTURE_BINDING` and is stored
only on frames with a bank); the pass is `renderer/fog_volume.rs` (WGSL,
built lazily on the first staged frame). The page cannot sample its default
framebuffer's depth, so it blits it into a depth texture each frame (the
format is probed once; a driver that refuses the copy draws without the
fade), and on frames drawn with log-of-w depth the sheets write and test
that encoding. Its pass is `site/js/webgl-fog-volume.js`, a GLSL
transcription that reads its numbers from the frame header
(`fog_volume::FogSpace::shader_constants`, `FogSpace::soft_distance`).

**A battle uses a thin, low profile** (`fog_volume::BATTLE_FOG`, the one parameter set
both hosts read through `FogSpace` and the frame header). It has a third of the field
style's opacity at the field's sheet gain, and a bank no deeper in stage units than the
style's field height. The fighters are about 2.5 times taller in stage units, so the
bank is an ankle-high haze that leaves the stage floor readable. The noise scales still
follow the arena's size. A change of space restarts the bank from zero strength, so the
field-to-battle cut (and the way back) eases the new profile in over the style fade
instead of jumping from one density to the other.

<a id="brightness-follows-the-scene"></a>

## Brightness

The style's colour keeps its hue but is dimmed until its luma is at most
`FOG_LUMA_FLOOR + FOG_LUMA_OVER_SCENE * L`, where `L` is the scene's measured luminance
(`fog_volume::scene_luminance`): every textured triangle's texel at its UV centroid,
through its CLUT, times its baked colour word over `128`, averaged by world area.
`SceneHost` takes the field measurement, once per scene label. The battle measurement is
taken over the stage shell when the battle starts, by the session step both hosts run
(`engine-session::battle_stage::stage_battle_world` over `fog_volume::stage_luminance`,
pinned by a `SIM_PAIRS` row), and is scaled by the live battle ambient, so a summon
close-up dims the bank with the stage. The floor keeps a night bank readable as a
moonlit haze.
