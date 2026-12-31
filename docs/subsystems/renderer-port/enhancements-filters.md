# Port renderer: display filter, texture filtering and SSAO

Part of [the port's wgpu renderer](../renderer-port.md): the CRT / scanline / LCD display filter, texture filtering and screen-space ambient occlusion.

<a id="display-filter-enhancement-not-retail"></a>

## Display filter (enhancement)

`Renderer::set_display_filter` picks the last pass over the whole presented frame (the
3D, the screen layers, the HUD and the text alike), which magnifies the finished picture
onto the window (`legaia_engine_camera::display_filter::DisplayFilter`). **Off by
default, and off leaves the present unchanged**: `display_filter::present_plan` sends an
unfiltered frame straight to the surface or through the native target's
nearest-neighbour blit, and no filter pipeline is built. The one exception is a native
frame that fits the window between two whole scales, which presents through the
sharp-bilinear pass ([fitting the window](native-target.md#fitting-the-window)).

- **Sharp bilinear** holds each stage pixel's centre inside the pixel and
  blends to the neighbour over the last half window pixel either side, so a
  picture stretched to a non-integer scale neither shimmers nor shows blocks
  of uneven width. At a whole-step scale it is the nearest-neighbour magnify
  byte for byte (`display_filter_gpu`).
- **Scanlines** draws a beam across each line: a Gaussian per channel whose width
  follows the channel's brightness (`0.22` to `0.36` of a line). It has unit area so a
  flat field keeps its brightness, is summed with the neighbouring line's tail, and is
  computed in linear light (`2.2` gamma in and out). The beam is averaged over two
  points of each window pixel's height so a non-integer pixels-per-line count does not
  beat against the window rows.
- **CRT** is that beam at full strength plus a three-pixel aperture-grille
  mask (the two dimmed stripes' loss given back to the lit one), a barrel
  curvature of `1/32` across and `1/24` down at the corners, rounded corners
  with a one-pixel anti-aliased edge, a vignette and a mild glow from four
  taps a line and a half out. It is written for this port in the spirit of
  the public-domain `crt-lottes`; no shader source is transcribed.
- **LCD** draws the stage pixel grid as one-window-pixel dark gaps over the
  sharp-bilinear picture, the cells' light raised by the gaps' mean loss
  (`lcd_gain`) so the picture keeps its brightness.

<a id="the-line-grid"></a>

### Line grid

Every filter uses the display's 240 lines. A frame drawn at 240 lines (PSX mode's native
target, the *Native* render scale) is that grid, and the beam reconstructs each line
from its own texel row. A taller frame (the window's own size, a `2x`..`4x` render
scale) sits under a virtual 240-line grid: each window pixel keeps its full-resolution
colour and the beam profile modulates it, so text and geometry keep their resolution. A
480-line grid was the alternative. It looks like a fine texture instead of a
television's lines, and it falls to 2.25 window pixels a line at 1080 lines, where a
beam moirés. The columns the mask and the LCD grid use are the lines at the frame's
aspect (`320` at 4:3, `427` at 16:9).

On a small picture the structure fades rather than aliases: the beam is at
full strength from `2.75` window pixels a line and gone at `1.5`, the LCD
grid likewise by its cells' size, and the CRT mask reaches its strength at a
`960`-line picture from none at `480`, which keeps the HUD readable in a
small window (`legaia_render_kernels::display_filter`).

<a id="where-it-sits"></a>

### Position in the frame

On the native target the filter replaces the blit and fills the window at the frame's
aspect (`filtered_present_rect`); under *Pixel-exact scaling* it keeps whole steps. A
full-resolution frame draws into a window-sized offscreen target, which the filter then
copies onto the window. Widescreen needs no special handling: the picture rect is the
frame's, and a pillarboxed 4:3 view keeps its bars inside the filtered picture. PSX
mode's 15-bit scanout is applied to each tap the filter reads.

Only `Renderer::render` presents through it. `capture_rgba`, the `Print Screen` shot,
the framebuffer grab, the battle-intro capture and the retail-compare readback all
encode the frame into their own target and read it unfiltered. A screenshot is therefore
the game's frame at the size it was drawn, and the comparison image channel scores the
unfiltered native image. `--retail` and `pin_retail` pin the filter off.

The browser play page draws the same pass through
`site/js/webgl-display-filter.js` on a canvas of its own, laid over the GL
canvas and the menu overlay at the screen's pixel size. After the frame is
complete (the PSX target presented, every read of the frame made) the menu
overlay is composited into the GL frame and the GL canvas is uploaded as the
filter's texture; the page's screenshot skips the filter's canvas. The uniform
block is the engine's (`play_display_filter_uniforms`), and the
`display_filter_parity` test evaluates the fragment stage on both hosts
through `shader_eval` over every filter, a PSX-mode frame and a
full-resolution widescreen one.

**Cost.** One full-window pass: Sharp bilinear and LCD take one texture tap a
pixel, Scanlines four, CRT eight. A full-resolution frame adds one
window-sized colour target. Nothing on the CPU beyond one uniform write a
frame.

<a id="texture-filtering-enhancement-not-retail"></a>

## Texture filtering (enhancement)

Retail's GPU takes one texel per pixel, the one under the UV, out of a CLUT-indexed VRAM
page. Colour `0x0000` is transparent, and the STP bit routes a semi-transparent prim's
texel to the blend equation. `Renderer::set_texture_filter`
(`legaia_engine_camera::texture_filter::TextureFilter`) offers the filters PlayStation
emulators do. **Nearest is the default, and nearest leaves the frame unchanged**: the
filter's code is in bits 5..6 of the `tex_window` component, clear of the window's 5-bit
mask, so a nearest draw stages the unfiltered word bit for bit and the shader runs the
unfiltered texel arithmetic. PSX mode always stages nearest, so the native target and
`retail-compare` never filter.

The filters live in `shaders/texture_filter.rs`, appended to the VRAM-mesh
shader; the opaque pass, the blend pass and the SSAO pre-pass all take their
texel through `sample_prim_texel`, so the three agree on coverage.

- Taps resolve through the CLUT first. A texel is a palette index, so
  each tap is decoded to its BGR555 word before anything is blended.
- Taps stay in the primitive's rectangle. The corner UVs are not available to the
  fragment, but the UV and the corner weights (`prim_bary`) are both affine over the
  triangle, so their screen gradients give the three corner UVs back (`prim_uv_limits`).
  Taps clamp to that rectangle, the far bound one short of the largest corner (the texel
  the rasteriser stops before), so an atlas neighbour never bleeds in. An axis that
  spans a whole power-of-two tile (8 to 256 texels, from a multiple of its size) is a
  repeating surface, such as the ground's cells, and wraps over the tile instead. A
  vertex with no primitive record reads the open page.
- **Classes instead of alpha.** Each tap is transparent, opaque, or semi-transparent
  (STP set on a prim whose STP texels the blend pass draws). The filter picks the class
  with the most weight and blends only its taps, renormalised. A cutout edge then
  follows the smooth 50% contour of its coverage with no dark fringe from the
  transparent black. The opaque and blend passes split a prim on the same contour, so no
  fragment draws twice or is missed.

**Bilinear** blends the four texels around the sample. **xBR** is Hyllian's
level-1 rule per fragment: in the quarter of the texel toward its nearest
corner, an edge running across that corner (weighted colour distances along
the two diagonals over twelve taps) cuts the corner off along a 45-degree
line, anti-aliased over the fragment's texel footprint. Flat areas stay as
crisp as nearest; staircase edges, cutout edges included, become clean
diagonals. A JINC2 filter is not offered: its 16 taps are 32 VRAM reads per
fragment, and its negative lobes ring on the 15-bit palettes.

The 2D layers (text, menu sprites, the screen-primitive overlay) draw through their own
shaders and are never filtered: retail's fonts and windows are pixel art laid on the
display grid, and text stays crisp.

Bilinear draws some polygon borders as faint straight lines, such as Rim Elm's ground
cells and the battle cliff's panels. The rectangle's clamp does not cause them: widening
it to the aligned power-of-two tile around the polygon moves no visible pixel there. The
neighbouring polygons map discontinuous texture (Rim Elm's ground cells jump in both `U`
and `V` across the border; the cliff crosses an edge of its texture that does not tile),
and nearest draws the same step, hidden in the texture's noise. A texture filter reads
only the fragment's own polygon, so it cannot blend across them. The clamp stays at the
polygon, which keeps the full protection against atlas neighbours.

The browser play page has the same functions in `webgl-shaders.js` (`u_tex_filter`,
staged by `setTextureFilter`, nearest under PSX rasterisation). `texture_filter_parity`
evaluates the rectangle read, the bilinear and the xBR samples on both hosts through
`shader_eval` over triangles with known corners, and checks that every native VRAM read
stays inside the rectangle. `shading_law_parity` runs the whole fragment stage under
both filters.

**Cost.** Bilinear reads up to eight VRAM words per fragment, xBR up to 24;
uncapped on a GB10 over Rim Elm at a 1440x1080 view, bilinear adds about
half a millisecond of frame time and xBR about one.

<a id="screen-space-ambient-occlusion-enhancement-not-retail"></a>

## Screen-space ambient occlusion (enhancement)

`Renderer::set_ssao(true)` plus a per-frame `Renderer::set_ssao_camera` (the scene's
world-to-clip) darkens opaque scene geometry where other geometry closes over it: the
foot of a wall, the floor under a table or an eave, the ground at a character's feet.
With enhanced lighting on it also adds the contact shadows below. **Off by default in
the renderer, and off leaves the frame unchanged**: no pass is encoded, no pipeline is
built, and the scene shaders' own sources have no SSAO code. `play-window` and the play
page turn it on from the persisted `ssao` option (`Home` toggles on both hosts, the
page's "Ambient occlusion" box, `--no-ssao` forces it off; `--retail` and *No
enhancements* pin it off, so every retail-compare tier and every replay renders without
it). Retail has no ambient term to occlude, because the field path draws baked colour
words with no light source, so the AO multiplies the finished opaque colour.

The renderer is not deferred. Shading stays forward, and the small G-buffer pre-pass
exists only to feed the screen-space pass:

1. **pre-pass** (`renderer/ssao.rs`) - the scene's textured and untextured draws again,
   under the same uniform slots and the same `vs_main` as the main pass, into two
   targets: the view-space normal (`Rgba16Float`) and the linear view depth (`R32Float`,
   clip `w`). With the same vertex entry and the same depth test, the same fragment is kept
   at every pixel. The fragment entries (`fs_ssao_prepass`) repeat the opaque entries'
   discards (effect clip, NCLIP, double-sided copies, the occlusion fade's screen door,
   transparent texels and the STP texels a semi prim defers), so the G-buffer covers
   exactly the opaque fragments the frame shows. The depth stands apart because the AO
   pass reads many pixels far apart and needs only their depth, and the normals are half
   floats because the pre-pass writes every pixel of the picture. The page's scene shader
   writes the same depth target beside a full word of normal and depth. The
   G-buffer is wider than the picture on every side, so the pre-pass has a depth buffer of
   its own ([the band](#the-band-past-the-picture)).
2. **AO** - per pixel, twelve samples on a golden-angle spiral rotated by
   interleaved gradient noise. It also writes the G-buffer word of the pixel each texel
   stands for into a target of the AO's size, which the blur and the upsample read. The
   samples are scored with the Alchemy estimator and faded to zero at
   the world radius, so a far wall does not put a halo around a silhouette in front of
   it.
3. **blur** - one horizontal and one vertical pass, each tap weighted by a
   Gaussian, the relative depth difference and the normals' agreement, so the
   noise smooths without bleeding across a silhouette or a crease.
4. **apply** - a full-screen triangle inside the main pass right after the
   opaque draws, blending `framebuffer * ao`. The semi-transparency blend
   pass, the glow sprites, the fog, the bloom and every screen-space layer
   draw after it, so water, glass, halos, sprites, effects and the HUD never
   darken; pixels the pre-pass left empty (sky, backdrops, the letterbox)
   take `1`.

<a id="the-band-past-the-picture"></a>

**The band past the picture.** The AO samples and the contact march read the G-buffer up
to `MAX_RADIUS_FRAC` (7%) of the picture's height away. With nothing past the edge to
read, the shade under an eave or at a wall's foot disappears as soon as the roof or the
wall leaves the picture, and flickers along the border as the camera moves. The pre-pass
therefore draws a band of `ssao::guard_px` pixels round the picture: its vertex entry
scales the corners into the wider viewport as its last step (`ssao_widen`;
`u_gbuf_guard` on the page), and its fragments count their position from the picture's
corner, so the picture's own pixels keep their places and their discards. The AO, the blur
and the apply cover the picture alone. Temporal AA with SSAO off has no use for the band
and runs the pre-pass at the picture's size on the main depth target.

**Characters receive none.** On a character mesh the estimator reads the mesh's own
folds (an arm against the torso, a chin over the neck) as crevices and paints shadows
across faces, so actor draws take no AO.

The pre-pass identifies an actor's draw by the draw watermark the occlusion fade already
reads (`Renderer::set_occlusion_env_draws`, `MeshUniforms.flags[2] == 0`). Actors are
the player, NPCs, tile actors and spawned meshes on the field and on expansion maps, the
leader on the world map, and every body after the stage in battle. The battle stage is
the backdrop shell, the ground grid and the backdrop's slot-1 ribbon, so the floor under
a fighter takes the same AO a field floor does. The play window restarts the watermark
each frame at "all environment" and lowers it where each mode's actors begin.

An actor fragment writes its depth with a zero normal (`ssao_is_actor`), so it still
occludes: the ground under a character's feet keeps its contact shading and contact
shadow. The AO pass leaves the actor's own pixels at `1`, the blur and the
half-resolution upsample give its texels no weight (the ground beside a foot averages
only ground), and the apply leaves its pixels untouched. Static world geometry and props
keep their AO. The browser page marks the same draws by its `noOccl` placements
(`u_occl_allow == 0`).

**Where it runs.** SSAO runs on the field, expansion maps, the world map and in battle,
whose frames are drawn through the scene camera with that actor split. A minigame venue
draws its own frame instead: the Baka duel, the Muscle Dome and the fishing pond under
cameras of their own, the dance hall as one baked mesh with its dancers in it, the slot
machine as screen primitives. None of them marks actor draws, so the pass would shade
fighters and dancers as walls and reconstruct view space through the wrong camera. Both
hosts call `legaia_engine_session::ssao_scope::ssao_applies` before staging the camera,
and stage none there.

**Normals.** The TMDs author normals only on their lit rows, so every fragment takes the
flat face normal: the cross product of the screen derivatives of its reconstructed view
position, turned toward the camera. This low-polygon geometry is flat-faced, so flat
normals suit it, and they cost no vertex data. Retail's draw-order adjustments (the
far-bucket and sorted-cell depths) move only clip `z`, so the reconstruction from clip
`w` sees true geometry.

**Resolution.** AO runs at full resolution up to a 540-row target, which
includes the native `320 x 240` frame: a half-resolution texel there would
span two stage pixels, and PSX mode's snapped edges walking across it read
as shimmer. Larger targets run AO and the blur at half resolution on each
axis and upsample with a joint-bilateral blend (bilinear weights times the
blur's depth and normal terms). The size that counts is the whole picture's,
also where temporal AA draws the 3D smaller, so a lower upscale quality never
costs more AO. The AO is applied after the PSX dither, so in
PSX mode it is a smooth term over the 15-bit frame.

**Contact shadows.** These are part of the AO term, under the same toggle. While
enhanced lighting is on, each AO texel also marches eight steps toward the mood's key
light (`LightingMood::key_dir`) through the same G-buffer, up to 72 world units, and
darkens where the ray passes up to 56 units behind nearer geometry. The result is the
short shadow a character, a crate or an eave casts where it meets the ground, which a
mood light without a shadow map cannot draw. A hit fades with distance along the ray, so
the shadow is a soft-ended sliver, not a cast silhouette. A face turned from the light
takes none, because the baked shading already darkens it, and the strength scales with
the key light's luminance.

The march multiplies into the AO texel before the blur, so the blur that smooths the
AO's noise smooths the march's per-pixel jitter too, and there is no extra pass or
target. One knob covers both because they are one term over one pre-pass, applied by one
multiply; a separate toggle would add a key and a row and save nothing.

The key light is aimed through `contact_light`, which needs to know the frame the staged
camera takes points in. Every camera the window stages takes retail's Y-down points
(`renderer::ssao::contact_key_light`): the field, world-map, scripted and `F3` cameras
include the world flip, and a battle's includes the stage model's. The page's field
matrix is for a Y-up frame and its battle's for a Y-down one, so the page passes the
kernel the frame it has (`ssao_frame_packet`). With enhanced lighting off the strength
word is zero and the march does not run.

**On the browser page** the pass is `site/js/webgl-ssao.js`, driven from the scene pass
(`renderAssembled` in `webgl-tmd-assembled-scene.js`). The opaque draws run a second
time, through the scene program itself with its `u_gbuf` switch on, into an `RGBA32F`
G-buffer with its own depth buffer. The vertex stage and every discard are therefore the
program's own, and every colour exit of `main()` writes the G-buffer word instead
(`emit`, `gbuf_word` in `webgl-shaders.js`). Then the AO, blur and apply passes run,
before the scene's blend pass.

The numbers come from the engine (`LegaiaRuntime::play_ssao_frame`: view scale,
`shader_words`, `contact_light`, with a battle camera composed with the stage model as
the native window stages it). The GLSL helpers transcribe the WGSL ones name for name,
and `ssao_parity` evaluates both texts against `legaia_render_kernels::ssao`. GL's
window `y` runs up, which the page's `ssao_view_pos` and `view_to_px` absorb. The noise,
the half-resolution grid and the sample rounding are not symmetric under a vertical
flip, so the page counts those from the top row as the window does (`flip_row`). The
pass needs `EXT_color_buffer_float`; it turns off for the session on a driver without
that extension, and on one that cannot link the program. It does not run in a WebXR
session, whose eyes draw into their own framebuffer.

For tuning, `LEGAIA_SSAO_VIEW=1` in `play-window` draws the AO term alone in place of
the opaque colour.

**Cost.** One extra draw of the opaque scene into the G-buffer, then three full-screen
passes over the AO target (the AO pass reading twelve samples plus eight march steps per
texel); the frame profiler records their encoding as `ssao`. The pass does not affect
the simulation.
