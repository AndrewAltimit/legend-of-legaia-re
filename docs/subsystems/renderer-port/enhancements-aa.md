# Port renderer: anti-aliasing, upscaling and spatial post-processing

Part of [the port's wgpu renderer](../renderer-port.md): temporal AA, DLSS, SMAA / FXAA, sharpening and the colour grade.

<a id="temporal-anti-aliasing-and-upscaling-enhancement-not-retail"></a>

## Temporal anti-aliasing and upscaling (enhancement)

`Renderer::set_temporal_aa(TemporalAa::Taa)` accumulates the 3D half of the frame over
time. Each frame is drawn with its projection moved by a different sub-pixel offset, and
a resolve blends it into a history reprojected through the camera, so edges, fences,
railings and foliage stop crawling. **Off by default, and off leaves the frame
unchanged**: no jitter is staged (the clip matrices are not even multiplied by an
identity) and no target or pass is built. PSX mode never runs it, because its vertex
snap and dither are part of retail's picture, and neither does any frame that is not a
`RenderTarget::Scene`. `play-window` and the play page take it from the persisted
`temporal_aa` option (`Insert` cycles off / TAA / DLSS, `--temporal-aa`, the launcher's
and the `F12` panel's *Temporal AA* row, the page's selector); `--retail` and *No
enhancements* pin it off, and a scripted capture draws without it unless the flag names
it.

**Position in the frame.** The 3D draws, the SSAO apply, the blend pass, the glow
sprites, the volumetric fog and the bloom composite are all drawn to an offscreen
target. The resolve then writes the spatial chain's input (or, with the chain off, the
presented target). Every screen-space layer (the attached-light pools, sprites, text,
the composited ordering-table tail) draws after it, so the HUD never ghosts. A later
spatial pass works on the resolved colour.

**Internal resolution (TAAU).** The frame target is still the one the
resolution machinery picks (`RenderScale`, the native target): the temporal
pass never changes what the HUD or the window draw at. The upscale quality
(`OptionsState::temporal_aa_quality`, `--temporal-aa-quality`) draws the 3D
half in an *internal rect*, the shown scene rect scaled about the target's
origin by `UpscaleQuality::ratio` (DLSS's ladder: 1, 1/1.5, 1/1.72, 1/2,
1/3), inside the same target-sized colour and depth textures; the G-buffer and
the ambient-occlusion targets are only as large as that rect. The
pixel-space terms the scene shaders derive from the target size (the
screen-centred pool, the occlusion-fade focus) scale with it. At Native the
internal rect is the shown one and the pass is plain TAA.

**De-jittered texture sampling.** The textures are point-sampled, have no mips and are
magnified several times over. If the jitter changed which texel each pixel reads, the
history would converge on a box-filtered texture: hard texel detail averaged away, the
frame visibly softer than with no anti-aliasing. The textured scene entries (`fs_main`,
the blend pass, the SSAO pre-pass) therefore take their texel at the *unjittered* pixel
(`taa_dejittered` in `shaders/vram_mesh.rs`).

The jitter `j` (pixels, `+y` down, staged in the per-frame scene-lights block as
`taa_jitter`) moved the geometry by `j`, so the attributes the unjittered frame has at a
pixel are the jittered frame's at `p + j`. The UV, and the corner weights with which the
texel rule and the texture filters bound the primitive, both step to
`v + dpdx(v) * j.x + dpdy(v) * j.y` before any page or window wrapping and before the
filter. A pixel then reads the same texel every frame, while the coverage (the
geometry's edges) still moves with the jitter and is anti-aliased.

With the temporal pass off the word is zero and the entries take the fragment untouched;
the single-mesh pipelines, never jittered, have a zero stub. On the page this is the
`u_taa_jitter` uniform in `site/js/webgl-shaders.js` (its `dFdy` runs a row up, so the
row term flips), and `texture_filter_parity` checks both hosts' `taa_unjittered` against
the unjittered triangle's attributes.

**The passes** (`renderer/temporal_aa.rs`):

1. **prep** - only for an upscaler backend, at the internal size: the colour
   copied out of the internal rect, the motion vectors and an inverted depth;
2. **resolve** - at the shown rect, straight from the scene target and the
   G-buffer: the current frame's colour - at Native
   the pixel itself, whose texel is already the unjittered one; below Native
   a Gaussian-weighted 3x3 gather of the internal pixels around each shown
   pixel (accounting for the jitter: the pixel centre `c` shows the scene
   point `c - jitter`) - the history through
   a five-tap Catmull-Rom at the reprojected position, clipped to the 3x3
   neighbourhood's YCoCg variance box (`CLIP_GAMMA` standard deviations,
   bounded by its min/max), and blended with a luminance-weighted share of
   the current frame that grows from `ALPHA_MIN` to `ALPHA_MAX` with the
   pixel's motion; when upsampling, a shown pixel no internal sample landed
   near leans further on the history. Written to the presented target and
   the next history (ping-pong `Rgba16Float`).

Motion vectors are the camera's. The SSAO pre-pass G-buffer's `w` (linear view depth;
run alone when SSAO itself is off) and the unjittered pixel give the world point through
the current camera with its `z` row replaced
(`legaia_render_kernels::temporal_aa::reproject_basis`). The draw-order depth
adjustments move clip `z` and never `w`, so the hardware depth would misplace the field
ground. The previous camera gives the point's old position on screen.
With SSAO on the G-buffer is wider than the picture
([the band](enhancements-filters.md#the-band-past-the-picture)), and the read is offset by
the band (`TaaUniforms.hist.w`, `u_hist.w`). A pixel takes the motion of the nearest
surface among the five internal pixels about it. While the camera stands still every
vector is zero, so the resolve reads no depth, a frame without SSAO skips the pre-pass, and
the history is read at one texel instead of five.

A moving actor's own motion is not in the vectors, because per-draw previous transforms
would need a velocity attachment on every scene pipeline. Its pixels therefore depend on
the neighbourhood clip, which shows as a faint softening on a fast-moving body, not a
trail. Semi-transparent prims take the motion of what is behind them. The camera is the
one the hosts stage for SSAO (`set_ssao_camera`); a minigame venue stages none, and its
frames resolve with zero motion.

**The history is dropped** (the resolve takes the current gather alone) on a
camera cut (`camera_cut`: the view axis turned past 25 degrees or the zoom
changed past 15 percent), a changed target, rect, ratio or backend, a frame
that ran no temporal pass, a changed scene (`set_temporal_scene`, which the
hosts key on the mode and the scene name), and `reset_temporal_history`. The
bookkeeping is `TemporalTracker`, shared with the page.

**Upscaler backends.** `Dlss` hands the prep pass's outputs (colour, inverted depth,
motion, jitter, reset, render and output size) to a `TemporalUpscaler` in place of the
resolve, and blits its output onto the shown rect. A backend implements that trait, so
the TAA code never names a vendor type. Where no backend is built in or it fails to
start, `Dlss` resolves with TAA and the settings rows say why
(`legaia_engine_render::dlss_unavailable_reason`).

The one backend today is NVIDIA DLSS Super Resolution (`renderer/dlss.rs`, the
default-off `dlss` feature over `dlss_wgpu`). On a `dlss` build the window opens its
device through `dlss_wgpu` (a Vulkan instance and device with NGX's extensions, on an
NVIDIA adapter) and starts NGX, falling back to the ordinary device when a step fails.
The feature is created with `LowResolutionMotionVectors | InvertedDepth`. The motion is
scaled from render-rect UV to render pixels, the render size is the engine's ladder kept
inside the range NGX accepts for the mode (Native maps to DLAA), and the jitter is
passed as the offset by which the projection moved the geometry. NGX keeps its own
history; the renderer only blits its output onto the shown rect. Building, the SDK and
the runtime library:
[engine-shell README](../../../crates/engine-shell/README.md#dlss-builds).

The browser play page implements the same pass in `site/js/webgl-taa.js` (DLSS is
native-only). Below Native the engine's packet names the internal size
(`temporal_aa::internal_size` over the canvas), and the 3D passes draw into a target of
that size (`TaaTarget`). While it is active, the passes' `null` framebuffer resolves to
it and the drawing buffer reads as its size, as the PSX target redirects a PSX frame.
The scene, the SSAO pre-pass, the fog and the bloom therefore take the internal size
without a change of their own. The resolve copies the scene out, ends the target and
upsamples to the canvas; the screen primitives, the post chain and the HUD then draw at
the canvas size.

The scene pass jitters its view-projection by the engine's packet (`play_taa_frame`),
and the SSAO pre-pass fills the G-buffer (a G-buffer-only packet word when SSAO is off).
After the fog and bloom the pass blits the frame, resolves into a
half-float history and copies it back. GL's rows run bottom-up; the page's texel helpers
flip them so the shared functions work in top-down pixels, and the scene pass hands the
textured fragment the packet's jitter for its de-jittered texel. The `taa_parity` test
evaluates `taa_resolve` and `taa_motion` on both hosts through `shader_eval`, with the
page's mocks flipped, and the native motion against the kernel.

**Cost.** One resolve pass at the shown size (nine colour and five depth texel
loads, five bilinear history taps per pixel), plus the SSAO pre-pass when SSAO is off;
below Native the 3D half itself draws `ratio^2` of the pixels. The resolve costs the same
at every step, so a step saves graphics time against temporal AA *off* only where the
3D half costs more than the resolve. A small, unlit room can be too cheap for the first
steps to save anything ([measuring it](../../tooling/frame-bench.md#native)).

<a id="spatial-post-processing-enhancement-not-retail"></a>

## Spatial post-processing (enhancement)

`Renderer::set_post_fx` takes three knobs that filter the resolved 3D frame: spatial
anti-aliasing (`SpatialAa`: off, FXAA, SMAA), contrast-adaptive sharpening (`0..=100`
percent) and a colour-grade preset (`ColorGrade`: off, vivid, warm, cool, CRT gamma).
**With every knob off the frame is unchanged**: `post_fx_scene_target` stages nothing,
no target is built and the scene stays a single pass. A GPU test
(`tests/post_fx_gpu.rs`) checks this. Every knob also defaults off in the persisted
options on both play hosts, because the point-sampled picture looks sharpest without
anti-aliasing. PSX mode never runs the anti-aliasing (`PostFx::under_psx`; it never runs
temporal AA either), `--retail` and `pin_retail` force all three off, and a scripted
capture draws without anti-aliasing unless `--spatial-aa` names a mode.

With any knob on, the scene half of a `RenderTarget::Scene` frame is drawn to the
chain's offscreen input: the 3D draws, the glow sprites, the volumetric fog, bloom's
composite when bloom is on and the temporal resolve when temporal AA is on.
`renderer/post_fx.rs` then takes it to the presented target:

1. **anti-aliasing** - FXAA after the 3.11 "quality" variant (preset 29 step
   lengths, sub-pixel weight 0.5, so the game's magnified textures stay
   crisp), one pass; or SMAA 1x at the reference HIGH preset, three passes:
   luma edge detection into an `RG8` target, blend weights (the diagonal
   and orthogonal line searches, corner rounding) into an `RGBA8` target,
   and neighbourhood blending;
2. **sharpening** - AMD FidelityFX RCAS: a five-tap cross whose negative
   lobe is capped so the result cannot leave the cross's range, damped where
   the cross reads as noise; the strength maps to RCAS's `exp2(-stops)`
   weight (`rcas_sharpness`, 2 stops at the first notch to 0 at 100%);
3. **colour grade** - `GradeParams`: a display exponent (CRT gamma is
   `2.5 / 2.2`), a white-balance gain normalised to keep a grey's luma
   (warm, cool), vibrance and saturation about the pixel's luma, and a
   smoothstep contrast curve blended in (vivid).

Sharpening and the grade share the closing pass; with neither on, the
anti-aliasing pass writes the presented target itself. Under a render scale
the chain runs on the frame target, before the magnify to the window. The
screen-space layers draw afterwards, so the HUD and text are never filtered.

SMAA reads two lookup tables, the area texture (160 x 560, `RG8`) and the
search texture (64 x 16, `R8`). `legaia_render_kernels::post_fx` generates
them from ports of the reference repository's `AreaTex.py` and `SearchTex.py`
(MIT) instead of embedding them; only the area texture's 1x subsample slice
is filled. With `SMAA_REFERENCE_DIR` naming a directory holding the
reference `AreaTex.h` and `SearchTex.h`, a test compares both byte for byte.

The browser play page draws the same passes through `site/js/webgl-post-fx.js`, after
bloom and before the screen-prim layer. It blits the finished default framebuffer into a
texture, as bloom does, and takes the settings packet (`play_post_fx_params`) and the
two lookup tables (`play_smaa_area_tex`, `play_smaa_search_tex`) from the engine. The
`post_fx_parity` test evaluates all five fragment stages on both hosts through
`shader_eval` over every pixel of a synthetic frame, with SMAA's second and third passes
over the edges and weights the native pass before them produced, and requires them to
agree. Under PSX mode the chain turns off the 15-bit readout and the frame persistence,
as bloom does.

**Cost.** FXAA: one full-resolution pass of up to 33 taps on an edge pixel
and 5 elsewhere. SMAA: three full-resolution passes; the weight pass walks
up to 16 steps each way on edge pixels only. The closing pass: 5 taps. Each
adds one full-resolution copy target on the native host (two with both
anti-aliasing and a closing pass, plus SMAA's edge and weight targets); the
page adds one resolve blit.
