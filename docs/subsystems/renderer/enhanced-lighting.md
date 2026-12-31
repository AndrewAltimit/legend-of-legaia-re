# Renderer: enhanced lighting

Part of [the renderer](../renderer.md): the enhanced lighting knob.

`Renderer::set_dynamic_lighting` is the switch for all of the enhanced lighting, staged
into `MeshUniforms.light_dir[3]`. **Off is retail**: the disabled path returns the baked
colour before reading any lighting state. The renderer defaults off; `play-window` and
the browser play page turn it on from the persisted `OptionsState::enhanced_lighting`
option (default on).

Both hosts light from `legaia_render_kernels::scene_lighting`
(`crates/render-kernels`): the light list, the emissive set, the mood and the
glow sprites are derived there, and the two shader twins (`dyn_light` in
`shaders.rs`, its GLSL copy in `site/js/webgl-shaders.js`) are mirrored on
the CPU by `scene_lighting::shade`.

<a id="the-mood"></a>

## Mood

A frame is lit under one `LightingMood`, picked by `TimeOfDay::mood`. It sets the
ambient floor, the key light's colour and direction, the screen-pool weight, the lamp
strength, the emissive gain and the glow strength. `auto` (the default) follows the
scene: daylight outdoors, a dim neutral mood for the enclosed scenes listed in
`ENCLOSED_SCENE_PREFIXES`. `day` / `dusk` / `night` force a preset (`F8` in
`play-window`, the page's selector; persisted as `OptionsState::lighting_time_of_day`).
The shading formula is:

```text
base = ambient + (DIFFUSE * |N.L| + pool_w * pool(frag)) * key
gain = min(min(base, MAX_GAIN) + point_gain, TOTAL_MAX_GAIN)
out  = baked * gain                                  (ordinary prims)
out  = baked * emissive_gain                         (emissive)
```

`|N.L|` reads the smoothed per-vertex normals (a screen-space-derivative facet normal
for the normal-less colour-mesh prims). It takes the absolute value (`abs`) because the
winding of the game's prims is mixed. The daylight mood is tuned to be close to the
baked brightness on average. Night drops the ambient to a blue moonlight, so the lamps
provide most of the light. The ambient word is part of the per-frame scene-lights block,
not `MeshUniforms`, which stays one 256-byte dynamic-offset slot; the single-mesh
pipelines' stub reads the daylight mood.

## Emissive surfaces

A prim that glows draws at the emissive gain and ignores the mood's darkening, so a lamp
stays lit at night. It ignores the point lights too. A point light is derived from these
prims and is inside them, so adding it would light a glow with itself; a save crystal's
column turned white that way. The tag is bit 13 of the per-vertex TSB word (textured
prims) or blend word (untextured). No retail word uses these bits, and every decode
masks them out. `scene_lighting::tag_emissive_*` sets the tag on every mesh build,
including each per-frame rebuild (clip re-pose, op-`0x4B` morph, VDF terrain morph,
posed props). Two rules set it:

- **The blend rule** uses the blend mode the artists chose. It selects a
  semi-transparent prim in the PSX additive mode (ABR 1, `B + F`), or a semi-transparent
  prim whose baked colour is bright (`EMIT_MIN_BRIGHT`) and warm (red above blue by
  `EMIT_MIN_WARMTH`, which excludes water, glass and grey sky sheets). One corner that
  passes is enough: a shaft fades across its quads, and the two halves of a quad start
  on different corners.
- **The curated table** (`EMISSIVE_MESHES`) lists objects that should glow but have no
  blend mode that says so, keyed by a content signature of the model (object counts +
  parsed vertices, stable across scan slices, model-bank copies and morphs). It lists
  the Genesis Tree in its two models; an entry tags every prim or only its green-drawn
  prims (`CuratedTexels`). The disc-gated
  `crates/web-viewer/tests/scene_lighting_real.rs` pins every entry.

## Lit windows

A glazed window is an opaque prim on a wall tile, painted in
daylight, so neither rule finds it, and blue texels alone also match sky
sheets, water and slate. The windows are curated by **art**: `LIT_WINDOWS`
lists each glazed-window rectangle of a town atlas as its CLUT word, texture
page, UV rectangle and an FNV-1a hash of the rectangle's decoded texels
(`window_art_hash`) - coordinates and a hash, no disc bytes. A textured prim
whose UVs sit inside an entry's rectangle on the same CLUT and page, with
VRAM hashing to the entry's key, is tagged with TSB bit 12 (`WINDOW_BIT`).
The content key makes the table scene-independent: Rim Elm's story revisits
load the same art and match without entries of their own. The table covers
Rim Elm's two glazed arts and Vidna's four (two outdoor, two interior).

The shader lights only the **glass** of a tagged prim, per texel:

```text
glass = (texel.b - texel.r >= WINDOW_GLASS_MIN_BLUE && texel.b >= texel.g)
     || max(texel) <= WINDOW_GLASS_BLACK_MAX
pane  = WINDOW_RGB * (WINDOW_FLOOR + (1 - WINDOW_FLOOR) * texel.b)
out   = glass ? mix(lit, pane, window_glow) : lit
```

The art paints panes as saturated blue or as near-black voids; frames,
mullions, shutters and walls are greys, wood and plaster that fail both
tests, as do the grey lower panes some art paints. `window_glow` is a mood
field (0 by day and in the enclosed mood, 0.6 at dusk, 1 at night), staged as
the scene-lights block's `params.w` natively and as the fourth mood word of
the page's lighting packet; the single-mesh pipelines' stub reads 0. The CPU
mirror is `scene_lighting::shade_window`. Windows cast no point light: the
light list is derived once per scene, while the glow depends on the time of
day.

## Point lights

Candles, lamps and the glowing tree are that same emissive geometry, so the lights are
derived from it.

- **Samples.** Each glowing triangle small enough to be a prop (`EMIT_MAX_TRI_AREA`) is
  a sample at its centroid, coloured by its modulation word and as bright as that word's
  largest channel. When there is VRAM to read, the sample uses the triangle's own mean
  texel through its CLUT times the modulation instead, so a green glow casts green and a
  faint additive sheet casts faintly. A curated mesh adds one strong sample at the
  centre of its glowing prims.
- **Colour.** The hue and the brightness cluster by weighted mean, and a light's colour
  is the one times the other. An additive prim is not always a lamp: `conc`'s floor
  patches of window light draw at about a fifth of full brightness and `keikoku`'s mist
  sheets under a tenth, and at full strength each overexposed the surfaces around it.
- **Position.** Samples are instanced into world space by each host's own draw list (the
  `.MAP` placement + terrain layers through `placement_model`, the MAN scene-actor props
  at their spawn anchor) and clustered greedily (`CLUSTER_MERGE_DIST`; clusters wider
  than `CLUSTER_MAX_EXTENT` are dropped as sheets). A light is placed `LIGHT_LIFT` above
  its geometry so it pools onto the floor.
- **Props with a clip.** A prop's set is read from its mesh posed on the first frame of
  its clip (`field_anim::record_frame_pose`), the pose the window draws before the clip
  player runs. Unposed, a clip prop's parts are all at its origin, so a lamp its clip
  lifts onto a post or a roof would light the ground under it. The set follows the
  actor's live anchor every frame (`World::field_npc_live_anchor`).
- **Selection.** The `MAX_SCENE_LIGHTS` (8) lights nearest the player shade each frame,
  scaled by the mood's lamp strength; attenuation is `(1 - (d/r)^2)^2` with a
  half-Lambert wrap. In a scene with more lamps than that, a lamp dims over the last
  `LIGHT_FADE` (256) units before the place of the nearest lamp left out, so it is dark
  when it leaves the set and takes no pool, shadow or halo away in one frame. The fade
  covers at most `LIGHT_FADE_SHARE` (0.6) of the way from the nearest lamp, which keeps
  its full light.

## Shadows

`Renderer::set_dyn_shadows` renders one depth layer per picked light into an 8-layer
`Depth32Float` array (512x512) from a downward cone (`scene_lights::light_view_proj`,
near plane clipping out the emitter itself), and the scene shaders take a 3x3 PCF
comparison. Casters render opaque (cutout texels shadow solid), and the cone is a spot
approximation: geometry above the light attenuates but is never shadowed. With the
sub-toggle off the lamps keep shading unshadowed (each light's `color.w = 0`, no shadow
pass). The browser page draws the same shadows into its own depth array.

The window recovers each draw's model from its MVP (`view_proj^-1 * mvp`) for both the
shading and the shadow pass (`scene_lights::ModelRecovery`), in double precision. In
single precision the result moves by a unit or two from frame to frame as the camera
walks, because the depth row of a perspective is its `w` row less the near plane. That is
enough to take a face the lamp sees edge-on in and out of its own shadow: the tree in Rim
Elm's basin, whose lamp stands inside its trunk, blinked while the player walked round it.
The page has the model matrices themselves and recovers nothing.

## Glow sprites (used in place of bloom)

Around each picked light the host draws an additive camera-facing halo and a soft
vertical shaft falling from it (`scene_lighting::glow_sprites` / `glow_vertices`; radial
`(1 - r^2)^2` and `(1 - x^2)^2 * (1 - y)` falloffs, `glow_falloff` is the CPU mirror).
They are depth-tested against the scene with depth writes off, so a wall in front hides
the halo. Their strength is the mood's `glow`: faint at noon, full at night. At retail
framing a lamp on a cell outside the visible-tile crop keeps shading the cells that draw
but has no sprites (`field_frame::field_glow_lights`, both hosts), because its geometry
is not drawn and its halo would float over the clear colour. A light that comes mostly
from a sheet has no sprites either (`mark_sheets`): glowing triangles joined corner to
corner past `CLUSTER_MAX_EXTENT` two ways are one curtain or one fall of water, not a
row of lamps. `jagaroom`'s curtains drew a row of pink discs in the dark above the
walkway. The light still shades what stands beside it, and a beam, long one way only,
keeps its glow. A glow pass costs one small vertex upload and one draw.

<a id="camera-occlusion-fade-see-through-walls-opt-in-enhancement"></a>

The camera-occlusion fade is described with [the port's
renderer](../renderer-port/enhancements-lighting.md#camera-occlusion-fade-enhancement-not-retail).
