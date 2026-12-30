# Port renderer: enhanced lighting, occlusion fade, fog and bloom

Part of [the port's wgpu renderer](../renderer-port.md): the lighting, camera-occlusion fade, ground fog and bloom enhancements.

<a id="enhanced-lighting-enhancement-not-retail"></a>

## Enhanced lighting (enhancement)

`Renderer::set_dynamic_lighting(true)` shades the VRAM-mesh and colour-mesh passes under
a staged `LightingMood` (`set_lighting_mood`), adds the staged point lights
(`set_scene_lights`), draws emissive-tagged prims (TSB / blend bit 13) at the mood's
emissive gain, and composites the staged glow sprites (`set_glow_sprites`: additive
halos + light shafts, the `glow_pipeline`). **Off by default in the renderer, and off is
retail**: the field path has no runtime light source (see `psx_light` under [PSX
rendering](psx-rendering.md)), so the
WGSL helper (`dyn_light`) returns the input colour at once when the uniform enable is
zero, and the disabled path is pixel-identical to the faithful render. `play-window`
turns it on from the persisted `enhanced_lighting` option (`I` toggles, `F8` cycles the
time of day, `--no-dynamic-lighting` forces it off).

The shared `legaia_render_kernels::scene_lighting` kernel derives which prims glow, the
light list, the moods, the glow geometry, and the CPU mirror of the shading formula, so
the browser play page lights from the same values. This crate keeps the WGSL version
(`dyn_light` / `scene_point_gain` in `shaders.rs`, checked against the mirror by the
`dyn_light` module's tests) and the wgpu-only part: `scene_lights::light_view_proj` and
the per-light PCF shadow pass (`set_dyn_shadows`, default on; `--no-dyn-shadows` / the
`Y` key). The full model is on [renderer.md](../renderer/enhanced-lighting.md).

<a id="camera-occlusion-fade-enhancement-not-retail"></a>

## Camera-occlusion fade (enhancement)

`Renderer::set_occlusion_fade(true)` plus a per-frame
`Renderer::set_occlusion_focus(clip_pos, feet_clip, strength, proj_scale_y)` dissolve
scene fragments that sit between the camera and the player with a 4x4-Bayer screen-door
dither, so the character shows through walls and roofs. **Off by default in the
renderer, and off is retail**: the disabled path is pixel-identical (the WGSL
`occl_keep` returns 1.0, which no Bayer threshold reaches).

`strength` is the host's eased output of the **visibility gate**
(`engine-scene::field_occlusion`), a 5-point eye-to-player ray-cast against the static
scene. It starts the fade only when the character is completely hidden; a partially
visible character never fades. Only geometry the frame draws counts. The occluder set is
built once per scene from every static draw, and the gate checks the shared
`field_view_window::OccluderGate` for each range: the terrain crop, or for a placed
object the tests its own draw loop makes (not parked at the hide box, live on the
windowed static-object list, through the actor cull at its base position). A wall the
frame does not draw therefore cannot open a hole over the player. The gate's ray-cast is
one-sided (a culled back face, such as a sky panel seen from outside, hides nothing).
The walk ground is in no draw list. The host asks it separately
(`field_view_window::OccluderGate::hiding_draws`), for the hips alone and only when the draws hide the
rest of the body, so a path sunk behind a rim still opens the rim. The ground itself
never dissolves.
When it starts the fade it also names the draws on the eye-to-body segments
(`FieldOccluders::occluding_draws_where`).

A fragment then fades only when all of these are true:

- its draw is environment geometry the gate named (the `set_occlusion_env_draws`
  watermark exempts the player / NPC draws, `set_occlusion_fade_draws` stages the rest
  of the environment solid; both through the `flags[2]` word
  `occlusion_fade::OCCL_WORD_*`);
- it is nearer the camera than the player by more than a small depth margin (16 units,
  so that occluders close to the character still open; actors are protected by the
  watermark instead);
- it is inside a screen-space circle around the player's projected centre and above the
  line through the projected feet (`feet_clip`, `occlusion_fade::lift_factor`), so the
  ground in front of the character and the foot of a wall never dissolve.

The keep probability feathers from 1.0 at the rim to 0.25 at the centre, then blends
toward identity by the strength. It is implemented as a fragment `discard` in the opaque
and semi-blend scene entries, with no extra pipelines and depth writes intact. The focus
is in the per-frame group-2 scene uniform; single-mesh pipelines compile a `return 1.0`
stub, like `scene_point_gain`. The tunables and the CPU mirror are in the
`occlusion_fade` module.

In `play-window` the fade is on by default (`--no-occlusion-fade`, or the `F4` key at
runtime; a function key cannot collide with a pad-bindable letter). The feature works
per fragment and per triangle, to avoid the failure of the site's abandoned per-body
occluder cull (see `docs/subsystems/renderer.md`). The browser play page has the GLSL
version (`occl_keep`/`occl_bayer` in `site/js/webgl-shaders.js`, with the constants
mirrored there; keep them in step with this module).

## Texture-window register

`Renderer::set_texture_window(mask_x, mask_y, off_x, off_y)` maps to GP0(0xE2) "Texture
Window setting": four 5-bit values in 8-pixel steps that clamp / wrap texture-coordinate
sampling to a smaller window inside the texture page. The default, all-zero, is a no-op.
The fragment shader applies the per-pixel
`coord = (coord & ~(mask*8)) | ((offset & mask)*8)` transformation before the
texture-page lookup. Retail Legaia leaves the register at zero almost everywhere; the
API exists mainly so that LoadImage / DMA-to-VRAM trace work can replay the register
state faithfully.

The setting is global: apply it once per frame, before the draws are submitted. The same
register is described with the [VRAM passes](../renderer/vram-passes.md#texture-window-register).

## Battle move streak

The [`afterimage`](../../../crates/render-kernels/src/afterimage.rs) module (wgpu-free, in `legaia-render-kernels`) ports the battle move-FX
streak draw (`FUN_801e1ab0`): `build_afterimage_quad` assembles one
jittered, semi-transparent textured quad (`POLY_FT4`) from four projected
screen corners + the move's trail-texture id, reproducing the per-corner
`rand` wobble, the random brightness band that picks a texture sub-column,
and the exact UV / CLUT / texpage layout. It takes an injected rng (the
retail source is the BIOS `rand`) so the construction is pure and
unit-tested. `screen_overlay::
afterimage_screen_quad` lifts it into a `ScreenPrim` that the
[`screen_overlay`](../../../crates/engine-render/src/screen_overlay.rs) pass links into the screen-space
ordering table and the wgpu renderer draws via `RenderTarget::ScreenOverlay`.

<a id="volumetric-ground-fog-enhancement-not-retail"></a>

## Volumetric ground fog (enhancement)

`Renderer::set_fog_volume` stages one frame's mist bank
(`render-kernels::fog_volume`, simulated by the `World`); `None` draws
nothing and, if the pass was never built, costs nothing. The pass
(`renderer/fog_volume.rs`) draws twelve instanced horizontal sheets over a
48 x 48 quad mesh between the two halves of the scene pass, depth-tested
against the scene and reading its depth for a soft intersection. The browser
play page draws the same frame through `site/js/webgl-fog-volume.js`, a GLSL
transcription. The simulation, the scene styles and the shading recipe are
on [renderer.md](../renderer/ground-fog.md).

**Ground field.** Each field scene has a `FogGround`
(`engine-scene::fog_ground::source_for_scene`, captured at scene load by both hosts over
their static draw lists, and built the first time the raised toggle ticks the bank). It
puts the sheet mesh on the drawn floor and stops it over open air, so a tower top such
as `teien` has no flat bank across the sky around it. Past a rim the mesh continues as a
near-vertical spill curtain close to the wall face, with a third of the bank
(`SPILL_SHARE`). Further out and far below the rim it becomes a faint distant haze layer
(a negative mesh weight) that lies only where nothing drawn stands above it.

The field is built from what is on screen, which can differ from the scene data
(`fog_ground::FogSurfaces`):

- placed objects a script hid or scaled to nothing are left out, and the rest are taken
  at their render scale, as the hosts draw them;
- a prim whose texels are almost all the transparent word (`SURFACE_MIN_OPACITY`) is not
  a surface;
- a semi-transparent prim is floor only where it lies level (a pond, not a mist veil
  hung across a corridor) and is never a wall for the spill.

The actors that part the bank follow the same rule: a field channel that draws nothing
(render scale `0`, the off-map hide box, a flag word that opts out of the drop shadow)
does not part it.

The field also reaches the shader as an RGBA8 texture at binding 3, visible to both
stages (coverage, spill, flow; at most 256 x 256 texels of 64 world units, uploaded only
when its generation changes). It fades the bank across the floor's edge at fragment
resolution. It also breaks the spill into slow, falling tendrils with gaps (a pour mask
along the rim, eroded tendrils, puffs), spread outward so that the curtain has
thickness, with the constants in the frame header (`FOG_SPILL_CONSTANTS`,
`FOG_HAZE_CONSTANTS`). A frame without a field binds one full-coverage texel, which
leaves the bank unmodified. The recipe is on [renderer.md](../renderer/ground-fog.md).

**Battle profile.** `fog_volume::BATTLE_FOG` sets a battle's bank to a third of the
field opacity and an ankle-high depth, so the stage floor stays readable. A
field-to-battle switch eases it in from zero, so it does not appear abruptly.

**Cost.** The field is CPU work at scene load only: one rasterisation of
the static triangles plus two nearest-site sweeps over at most 65,536
cells. Per frame the pass adds one texture sample per sheet fragment and
per vertex (four more on spill vertices and fragments), a handful of noise
evaluations on spill and haze fragments, and nothing on the CPU.

<a id="bloom-enhancement-not-retail"></a>

## Bloom (enhancement)

`Renderer::set_bloom(true)` makes the bright parts of the 3D frame (lamp halos, emissive
props, lit windows, sunlit sky) bleed a soft glow into their surroundings. **Off by
default, and off leaves the frame unchanged**: none of the passes below run and the
scene stays a single pass.

With it on, the scene half of a `RenderTarget::Scene` frame (the 3D draws,
the glow sprites, the volumetric fog) renders into an offscreen target
instead of the presented one, and `renderer/bloom.rs` runs an extract and
four blur passes at a quarter of the surface on each axis, then a composite:

1. **extract** - four bilinear taps cover the 4x4 scene block under one
   bloom texel, each weighted on its own by a soft-knee brightness law (the
   largest channel against a threshold, a quadratic ease across the knee),
   so one bright pixel does not lift its dark neighbours;
2. **blur** - a separable 9-tap Gaussian as five linear taps, horizontal then
   vertical, twice;
3. **composite** - the scene texel plus the glow times the intensity,
   saturating, written to the presented target.

The screen-space layers (the attached-light pools, sprites, text, the
composited ordering-table tail) draw after the composite, so the HUD never
blooms.

The response comes from `legaia_render_kernels::bloom::BloomParams`, keyed on enhanced
lighting's mood. The darker the mood, the lower the threshold and the stronger the glow
(`for_glow` over `LightingMood::glow`), so at night the lamps, halos and the Genesis
Tree glow clearly, while daylight adds only a faint lift on its brightest surfaces. With
enhanced lighting off the daylight response applies. The renderer derives it from its
own staged mood.

The browser play page draws the same passes through `site/js/webgl-bloom.js`:
it blits the finished default framebuffer into a texture (it cannot sample
the framebuffer itself), runs the same extract and blur, and adds the glow
back with an additive blend - the sum the native composite writes - at the
engine's response (`play_bloom_params`). The `bloom_parity` test evaluates
each of the three fragment stages on both hosts through `shader_eval` and
requires them to agree.

**Cost.** One full-resolution composite pass plus five passes over a
sixteenth of the pixels; on the page, one extra resolve blit. Nothing on the
CPU beyond two uniform writes a frame.
